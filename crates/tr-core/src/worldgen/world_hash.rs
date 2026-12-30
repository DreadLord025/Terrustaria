//! The worldgen world hash — the port of the `WorldGenerator.HashWorld`
//! *algorithm* (`WorldBuilding/WorldGenerator.cs:519-551`), the fingerprint
//! vanilla records into `GenPassResult.Hash` under its worldgen-debug flag and
//! compares across snapshot runs (`CheckLatestPassResultAgainstManifest`).
//! In this port it is test-only: every call site is a `#[cfg(test)]` tripwire —
//! the per-pass hash recording (`WorldGenerator.cs:122-202`) is not ported.
//!
//! The fold structure is verbatim: per column, XOR the tile hashes and mix
//! with `h = rotl13(h) * 5 + 3864292196` (vanilla's mix — despite the shape NOT
//! the FNV-1a constants: 5 and 0xE654_6B64 are neither FNV's prime 16777619 nor
//! its 2166136261 offset basis — unchecked u32 arithmetic), then the same mix
//! across the column hashes.
//! The per-tile field mix is the port's own: C# hashes the three words
//! `TileSnapshot.TileStruct.From` packs (`_i0 ^ _i1 ^ _i2`,
//! `Utilities/TileSnapshot.cs:127-130`), and the port's 12-byte `Tile` has a different
//! bit layout, so reproducing that exact number is the S1-A-7 layout-parity
//! task, not this one. What matters is that every field those three words
//! cover is folded: the packed `Tile` fields (kind, wall, frame_x, frame_y,
//! liquid, flags, meta, wall_frame) *plus* the side-table state the words
//! also carry — wall paint, the four wire colours and the coating bits
//! (`Utilities/TileSnapshot.cs:58-62`) from `World::extras`/`World::wires`. The fold
//! deliberately also includes `wall_frame` and the frames of non-frame-
//! important tiles, which `TileStruct.From` normalises away, so autotiling/
//! framing changes move the tripwire too.
//!
//! Two distinct pins live here:
//! * **the algorithm** — `mix` (`*5 + 3864292196`), the per-tile `*31` field
//!   mix and the `rotl13` fold order — is frozen by
//!   `the_mix_constants_are_frozen_by_a_fixed_input` over a fixed synthetic
//!   grid (derived independently, not from this code). It only moves if the
//!   hash *itself* changes.
//! * **the generator output** — `SEED42_512` / `DEFAULT_WORLD` — is a
//!   regression tripwire for the port's **own** pipeline: a faithful worldgen
//!   change moves it by design and the constant is re-pinned. It is *not* a
//!   proof of C# parity (the per-tile mix is the port's own, so the number is
//!   not comparable to vanilla's `HashWorld`); that proof is S1-A-7.

use crate::tile::Tile;
use crate::wiring::WireColor;
use crate::world::World;

/// Vanilla's mix constants (`num4 * 5 + 3864292196u`,
/// `WorldGenerator.cs:536` and the same mix at `:547`) — NOT the FNV-1a
/// prime/offset basis.
const MIX_STEP: u32 = 5;
const MIX_BIAS: u32 = 3864292196;

#[inline]
fn mix(h: u32) -> u32 {
    h.wrapping_mul(MIX_STEP).wrapping_add(MIX_BIAS)
}

/// The per-tile field mix — every stored `Tile` field, folded in a fixed
/// order. The `*31` carry fold is NOT injective (adjacent fields collide:
/// `kind +1` / `wall -31`, and likewise for every later pair), which is
/// accepted: the `the_hash_covers_every_tile_field` witness, not
/// injectivity, is the coverage guard. Vanilla has no comparable per-cell
/// reference — its term is `_i0 ^ _i1 ^ _i2`
/// (`Utilities/TileSnapshot.cs:129`) — so this mix is the port's own.
#[inline]
fn tile_hash(t: &Tile) -> u32 {
    let mut h = t.kind as u32;
    h = h.wrapping_mul(31).wrapping_add(t.wall as u32);
    h = h.wrapping_mul(31).wrapping_add(t.frame_x as u32);
    h = h.wrapping_mul(31).wrapping_add(t.frame_y as u32);
    h = h.wrapping_mul(31).wrapping_add(t.liquid as u32);
    h = h.wrapping_mul(31).wrapping_add(t.flags as u32);
    h = h.wrapping_mul(31).wrapping_add(t.meta as u32);
    h.wrapping_mul(31).wrapping_add(t.wall_frame as u32)
}

/// The per-tile side-table contribution — the `Utilities/TileSnapshot.cs:58-62` state the
/// packed [`Tile`] cannot carry: wall paint and the coating bits in
/// [`World::extras`], and the four wire colours in [`World::wires`]. Vanilla
/// packs all of it into the three hashed words (`_bTileHeader & 0x1F` wall
/// paint, `_bTileHeader & 0x80` wire4, `_bTileHeader3 & 0xE0` coatings,
/// `_sTileHeader` red/blue/green wires). Folded as a separate XOR term so a
/// world with no side-table state keeps the frozen `tile_hash` pins.
#[inline]
fn side_table_hash(world: &World, idx: usize, x: i32, y: i32) -> u32 {
    let wire_bits = u32::from(world.wires.get(x, y, WireColor::Red))
        | (u32::from(world.wires.get(x, y, WireColor::Blue)) << 1)
        | (u32::from(world.wires.get(x, y, WireColor::Green)) << 2)
        | (u32::from(world.wires.get(x, y, WireColor::Yellow)) << 3);
    u32::from(world.extras_at(idx)) | (wire_bits << 8)
}

/// `WorldGenerator.HashWorld` over the port's tile storage (row-major
/// `tiles[y * width + x]`; the fold is still column-major like the C#).
pub(crate) fn world_hash(world: &World) -> u32 {
    let (width, height) = (world.width, world.height);
    let mut hash: u32 = 0;
    for x in 0..width {
        let mut line: u32 = 0;
        for y in 0..height {
            let idx = (y * width + x) as usize;
            // C# `num3 ^= TileStruct.From(tile[i, j]).GetHashCode()` — the
            // side-table state rides the same per-cell XOR.
            line ^= tile_hash(&world.tiles[idx]) ^ side_table_hash(world, idx, x, y);
            line = (line << 13) | (line >> 19);
            line = mix(line);
        }
        hash ^= line;
        hash = (hash << 13) | (hash >> 19);
        hash = mix(hash);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_FULLBRIGHT, FLAG_LIQUID_LAVA};
    use crate::worldgen::GenOptions;

    /// The constants captured from the PRE-scaffold `generate()` output
    /// (the straight-line body, before it was rewired through
    /// `pipeline::run`) — they are the byte-identity proof: the scaffold
    /// must reproduce them exactly, across two runs each. Re-pinned for
    /// M5-ORES-1: the ore step now runs the faithful `OresAndShinies`
    /// TileRunner pass (ANALYSIS "OresAndShinies fidelity (M5-ORES-1)"),
    /// which changes every world on every seed by design. Re-pinned again
    /// for M5-BIOME phase 3: the faithful `JunglePass` replaces the
    /// shape-level band (and leaves the shared `rng` stream), `Mud Caves To
    /// Grass` and `Dirt To Mud` join as their own steps, and the wall-arm /
    /// slope-fix TileRunner semantics landed. Re-pinned for M5-BIOME
    /// phase 4: the faithful `CorruptionAndCrimson` replaces the shape-level
    /// evil band, moves to the vanilla slot between `ores and gems` and
    /// `liquids` (its own `pass_rng("Corruption")` stream), and the
    /// frame-important 26/31 boot statics landed — every world on every
    /// seed changes by design (the ANALYSIS section lands in Phase 7).
    /// Re-pinned for M5-BIOME-2: the three micro-biome passes land — the
    /// faithful `GlowingMushroomPatches` (`ShroomPatch` walk + the
    /// `SpreadGrass(59, 70)` sweep + the tidy sweep) on its own
    /// `pass_rng("GlowingMushroomPatches")` stream, the marble slab caves
    /// (`MarbleBiome` port) on `pass_rng("Marble")` and the granite pressure
    /// simulation (`GraniteBiome` port) on `pass_rng("Granite")`, and the
    /// granite step moves after the cave carve (the vanilla order — its
    /// CanPlace gate needs the pre-carved caves). Every world on every seed
    /// changes by design (the ANALYSIS section lands with the branch).
    /// Re-pinned for the M5-DUNGEON entrance-hall precalculation
    /// (`MakeDungeon_GenerateNextEntranceHall_Precalculated`): the brick
    /// shell now rides ±(strength+4) around the surface entrance, so every
    /// world with a dungeon changes — `SEED42_512` included (the entrance
    /// tower's shell above the shaft).
    /// `SEED42_512` is UNCHANGED by the phase-4 move: on a 512-wide world
    /// the evil pass runs nothing (the sub-vanilla width gate skips it —
    /// vanilla's centre draw `Next(500, maxTilesX - 500)` throws there) and
    /// the old shape pass drew nothing either (its spans collapsed).
    /// Re-pinned for the batch-review RNG-order fixes: the tunnel
    /// side-branch direction now maps `Next(2) == 0` to +2 and the
    /// finishing gem tail draws `type:` first (`JunglePass.cs:156-160`,
    /// `:254` — named arguments evaluate in source order) — the same draw
    /// counts with different outcomes, so every world shifts again.
    /// Re-pinned for M5-BIOME phase 5: the faithful jungle detail passes
    /// land — `UndergroundJungleTrees` on its own
    /// `pass_rng("Jungle Trees")` stream (tile-5 trees replace the kind-6
    /// canopy; the later `drng` consumers shift along that stream — the
    /// accepted world change), `Wet Jungle` and `Muds Walls In Jungle`
    /// join at their vanilla slots, the plants pass takes its faithful
    /// jungle arms plus the `JunglePlantsPart2` detritus sweep, and
    /// `GenVars.jungle_min_x/max_x` gain their writer — every world on
    /// every seed changes by design (the ANALYSIS section lands in
    /// Phase 7).
    /// Re-pinned for M5-BIOME phase 6: the temple placement becomes the
    /// faithful `LihzahrdTemple` search (`WorldGen.cs:15834-15926`) on its
    /// own `pass_rng("Jungle Temple")` stream — the temple relocates to the
    /// search's bury point (the sub-vanilla worlds take the C# fallback via
    /// the height valve), the shared `srng` stream loses the pass's draws
    /// (the later `srng` consumers shift — the accepted world change), the
    /// shell publishes `GenVars.temple`, and 137/237 join the frame-
    /// important boot statics — every world on every seed changes by
    /// design (the ANALYSIS section lands in Phase 7).
    /// Re-pinned for M5-OCEAN phase 1: the vanilla beach geometry lands —
    /// `GenVars.leftBeachEnd`/`rightBeachStart` drawn at the head of the
    /// terrain step from the `Beaches` stream (`WorldGen.cs:11415-11440`:
    /// `Next(300,340)`, the fixed-Right dungeon side adds 40 left / 20
    /// right), the compact t²·30 edge ramp retires for the vanilla flat
    /// shelf at sea level, and `SurfaceMap.beach` splits into the two
    /// anchors (the living-tree anchors, the jungle/dungeon spans, the
    /// edge flood and the sand-top rule all ride the new values — every
    /// world on every seed changes by design).
    /// Re-pinned for M5-OCEAN phase 2: the ocean sand/water family lands —
    /// the faithful `Ocean Sand` (`WorldGen.cs:11580`) after the spans
    /// planner, `Beaches` (`:14888`) and `Gravitating Sand` (`:15138`)
    /// between `dungeon` and `ocean caves` (the carve itself: air/water/
    /// sand prism, `TuneOceanDepth`'s seafloor curve, the wall wipe, the
    /// shell anchors), the compact edge flood and fill sand-top rule
    /// retire — every world on every seed changes by design.
    /// Re-pinned for M5-OCEAN phase 3: the shape-level ocean-cave
    /// placeholder retires for the faithful `WorldGen.oceanCave` walker
    /// (`WorldGen.cs:76452-76713` — the shrinking ellipse, the sentinel-264
    /// carve marker, the stalactite columns, the water shafts) on its own
    /// `pass_rng("Create Ocean Caves")` stream (was `streams.drng` — the
    /// accepted world change, the later `drng` consumers shift) — every
    /// world on every seed changes by design.
    /// Re-pinned for M5-OCEAN phase 4: the late water/sand passes land —
    /// `Remove Water From Sand` (`WorldGen.cs:16211`) and `Shell Piles`
    /// (`:16266`) before `slopes` (vanilla `:16211`/`:16266` → Smooth World
    /// `:16419`), and the `Water Plants` seaweed arm (`:21973`) after the
    /// vegetation family (its per-pass stream) — the shell blobs retype the
    /// shore sand, the inland water clears, the seaweed grows — every world
    /// on every seed changes by design.
    /// Re-pinned for M5-TEMPLE phase 3: `templePart2` lands
    /// (`WorldGen.cs:34464-34658` — the dart traps with their wire runs, the
    /// buried chests, the statues, the workbench/table/chair furniture and
    /// the painting) plus the `LihzahrdAltar` re-write (`:21943`) — every
    /// world on every seed changes by design. These are the final M5-TEMPLE
    /// pins.
    /// Re-pinned for M5-STRUCT-5 over the M5-TEMPLE pins: the cave decorations
    /// land — the spider caves (`Spread.Spider`'s wall 62 over the cave
    /// pockets, with the pots/piles/stalactite decor), the gem caves (the gem
    /// walls 48-53 and the rim conversion), the moss (the cave walls 54-58,
    /// the neon-moss biomes, the scatters) and the `Webs And Honey` cobweb
    /// pass — every world on every seed changes by design.
    // M5-DUNGEON (2026-11-09): the pipeline's `Dungeon` step moved from the
    // retired shape-level approximation to the faithful
    // crawler (`worldgen/dungeon.rs::generate_dungeon`), so the generated
    // worlds carry the crawler's halls/rooms instead of the corridor
    // approximation.
    // Re-pinned by M5-BIOME-2's second slice: the honey patches ride the
    // hive pass (`WorldGen.cs:15946-15968`), so every world with a hive
    // gains its `Next(5)` pockets. The determinism half of both tests
    // (a == b) still guards the stream.
    // Re-pinned by M5-DUNGEON's banner pass (`DungeonGlobalBanners`,
    // `DungeonCrawler.cs:503`): `200 * maxTilesX / 4200` banners (tile 91, three
    // rows each) in the colour's `bannerStyles` 10..15, so every dungeon moves.
    // Re-pinned by M5-DUNGEON's trap pass (`DungeonGlobalTraps`,
    // `DungeonCrawler.cs:497`): dart traps with their pressure plates and wire
    // runs, so every dungeon's hash moves once more. (The 512-wide test world
    // sits under its own surface line, so only the stream moved here; the
    // full-size worlds do place traps.)
    // Re-pinned by M5-DUNGEON's wall-variant pass (`DungeonGlobalWallVariants`,
    // `DungeonCrawler.cs:483`): five rounds of disc-seeded flood fills repaint
    // the dungeon's base brick wall with the colour's painted variants
    // (94/95, 98/99, 96/97), so every dungeon's walls move again.
    // Re-pinned by M5-DUNGEON's light pass (`DungeonGlobalLights`, the
    // `:0.94` step): lanterns, chandeliers and the wired switch each light
    // carries, plus the three lantern style rolls, so every dungeon's hash
    // moves again.
    // >>> cc526b1 (Merge branch 'M5-DUNGEON-lights': DungeonGlobalLights + the restored spike pass)
    // Re-pinned by BUG-25 (`worldgen/mini_biomes.rs` `pass_cave_houses`): the
    // cave houses carry the `WoodHouseBuilder.cs:12-13` constants now — the
    // `TileType` 30 (`WoodBlock`) frame and the `WallType` 27 (`Planked`)
    // interior walls — instead of the Sunflower tile 27 frame and the pink
    // dungeon wall 9 interior, so every world's tile/wall fields move.
    // Re-pinned again by S1-A-3 (framing variants): the full-world framing
    // passes now roll a `genRand.Next(0, 3)` variant per framed tile and store
    // it (`WorldGen.cs:81705-81709` / `Framing.cs:376-404`) instead of the
    // position hash, so every merge-variant/large-frame tile's frame_x/frame_y
    // changes — every hash moves. (The `variants` field itself is not hashed;
    // the frame pixels are.) Values measured on the merged tree (BUG-25 +
    // S1-A-3 together).
    // Re-pinned by S1-K-2 wave A (`worldgen/mini_biomes.rs`
    // `pass_mahogany_trees`): the Micro Biomes pass's `MahoganyTreeBiome`
    // block (`WorldGen.cs:21105-21123`) lands — the living mahogany trees
    // (383/384, wall 78) grow in the jungle's mud caverns on the fresh
    // `pass_rng("Micro Biomes")` stream. The 512-wide pin is UNCHANGED:
    // the sub-vanilla guard skips the placement block there (the C#'s
    // `Next(worldSurface + 50, maxTilesY - 500)` band collapses), and the
    // framing's 383/384 merge arms (`WorldGen.cs:82077-82082`) only fire
    // on the new kinds.
    // Re-pinned at the merge gate for fix/vines-destroy-walls: the Vines
    // pass write is now the C#'s field-only form (`WorldGen.cs:20246-20251`
    // — active/type/ClearSlope), so generated vine cells KEEP their
    // wall/wall_frame/liquid/paint instead of zeroing them. The RNG draw
    // order is unchanged (the write draws nothing) — the a == b determinism
    // asserts stayed green on the failing gate run; only the pinned values
    // moved. Old -> new: 2673964944 -> 124297949 (measured on the merged
    // tree, gate log TR-LD-gate-vines.log).
    // S1-K-2 wave B (code-only): `pass_mining_explosives` lands after the
    // sword shrines — the pin stays UNCHANGED for the same reason: the
    // `RandomWorldPoint(rockLayer, 380, 200, 380)` x-band
    // `Next(380, maxTilesX - 380)` is empty on a 512-wide world (the C#
    // throws there; the port's width guard skips the block before any
    // draw). The 141/411 frame-important boot bits are inert without the
    // kinds. The DEFAULT_WORLD re-pin is deferred to the gate (below).
    // S1-P-i33 (code-only): the wall-framing mask fix (see DEFAULT_WORLD
    // below) moves this pin too — glass & co. beside a wall change the
    // generated `wall_frame`. Stale-by-design; the gate re-pins it.
    // W4-d109 (code-only, the save half of S1-A-3): the `.trwld` v18 tail
    // persists `World::variants` and the framing passes reuse them on a save
    // load. This pin is UNCHANGED by that change: `generate()` runs only the
    // pipeline steps and never frames (framing is the app-side post-pipeline
    // seam), and `variants` is not a hashed `Tile` field — the pin hashes an
    // un-framed world. (The S1-P-i33 deferred re-pin above still stands.)
    // W4-f25 (2026-11-20, code-only): the `Settle Liquids` pass
    // (`WorldGen.cs:16132-16210`, `settle_liquids.rs::settle_liquids`) lands
    // immediately before `remove water` — the first real liquid-simulation
    // pass. On a 512-wide world the Lakes/ocean water now drops, fans and
    // levels through `QuickWater`/`SettleWaterAt` + the 10-round quickSettle
    // loop, and the water-line lava retype fires below `GenVars.waterLine`,
    // so the liquid fields move BY DESIGN. The pass draws NO RNG (the
    // kill_tile drops ride deterministic position seeds), so every other
    // step's stream is untouched. The re-pin is DEFERRED to the merge gate
    // (no compiler on this branch); the a == b determinism assert stays.
    // W4-g42 (2026-11-21, code-only): the glowing-mushroom biome lane moves
    // this pin BY DESIGN — the `GlowingMushroomPatches` verbatim deltas
    // (the double cluster bound, the ShroomPatch first-ring activation guard
    // + the py advance + the vy one-off, the underground-desert veto) change
    // the mud/grass tiles, and the plants-pass mushroom arm now grows the
    // tile-5 giant trees (the triple `GrowTree` retry) instead of the
    // shape-level 71 write. The 512-wide world runs 1 cluster (512/700 →
    // ceil 1) whose patches + trees land. The re-pin is DEFERRED to the
    // merge gate (no compiler on this branch); the `a == b` determinism
    // half stays untouched.
    // W4-c31 (2026-11-21, code-only): the faithful hive rewrite
    // (`worldgen/hive.rs` — `HiveBiome.cs:11-383` + the `Beehives`
    // `WorldGen.cs:15927-15976` and `BeeLarvaInBeehives` `:20868-20900`
    // passes) replaces the shape-level dome. The pass keeps the shared
    // `srng` stream but its DRAW SCHEDULE differs from the dome's (the
    // tunnel chains' per-cell dither rolls, the honey-fall walks, the
    // RandomWorldPoint origins vs the dome's jungle-span picks), so every
    // downstream srng consumer re-rolls and the hive/larva tiles change.
    // BOTH pins move BY DESIGN even on the 512 world (the count roll
    // `1 + Next(0, 0)` = 1 hive still runs; the sub-vanilla band guard
    // only skips when `maxY - 300 <= (surface+rock)>>1`, which a 512×512
    // world's shallow layers can clear). Stale-by-design; the gate
    // re-pins. The `a == b` determinism assertion stays green — the pass
    // is a pure function of (world, stream), no ambient state.
    // W4-c31 jungle residuals (2026-11-21, code-only): the faithful
    // `JungleShrines` rewrite (`worldgen/structures.rs`,
    // `WorldGen.cs:15977-16131`) replaces the shape-level hut. The pass
    // moves OFF the shared `srng` onto its own fresh
    // `pass_rng("Jungle Chests")` slot, so every downstream `srng` consumer
    // (the chests, altars, pyramids, pots, cave houses, mini-biomes) re-rolls
    // along the stream, and the shrine tiles themselves change (the
    // `GenVars.jungleHut` material, the proximity veto, the torch/floor/
    // pillars/roof sweeps). The Reset stand-in also draws `jungle_hut`
    // (`Next(5)`) AFTER `crimson_left`, shifting the Reset-stream tail.
    // BOTH pins move BY DESIGN. On the 512 world the shrine y band
    // `[(surface+rock)/2, maxY-400)` collapses (the sub-vanilla valve skips
    // the pass), but the `srng` schedule shift + the Reset `jungle_hut` draw
    // still move the downstream tiles. Stale-by-design; the gate re-pins.
    // The `a == b` determinism assertion stays green — the pass is a pure
    // function of (world, stream), no ambient state.
    // W4-g44 (2026-11-21, code-only): the verbatim FloatingIslands +
    // FloatingIslandHouses passes land (`worldgen/islands.rs` — the count
    // `(int)(width * 0.0008)` + the skyLakes tail-lake cadence, the
    // column-scan y-band, the sunplate-202/disc-wall-82 houses on their
    // own `pass_rng` slots). On a 512-wide world the pass still runs
    // (num = 0, skyLakes = 1 — one lake attempt; the column scan's
    // sub-vanilla valve may skip it), and the shared `drng` loses the old
    // islands' draws — but every remaining `drng` consumer runs EARLIER,
    // so the 512 pin moves only if the lake disc places. Stale-by-design
    // either way; the gate re-pins it. The `a == b` determinism asserts
    // stay green (no new entropy source — the passes are seed-keyed).
    // W4-g43 (2026-11-21, code-only): the temple residuals round moves this
    // pin BY DESIGN — the painting's Place3x3Wall frames (the 3×3 walled
    // write, style 88 → 864-900/108-144), the trap/plate/altar/furniture
    // SquareTileFrame tails (the support-check cascade can pop an
    // unsupported object), the unconditional trap colour draw (the stream
    // shifts wherever a plate cell re-uses a wire) and the plate pre-Clears
    // all change the generated temple tiles. The re-pin is DEFERRED to the
    // merge gate (no compiler on the branch); the a == b determinism
    // asserts and the w4_g43 whole-world witness guard the streams, and the
    // measured value rides that test's log for the gate's re-derivation.
    // W4-g41 (code-only): the egg-sac validator + the new decor arms (see
    // DEFAULT_WORLD below) move this pin too — the 512 world's spider caves
    // restyle/pop sacs and the framer keeps the 165 frames. Stale-by-design;
    // the gate re-pins it.
    // W4-g41 follow-up (code-only): the NOT-THE-BEES host (`not_the_bees.rs`)
    // is flag-gated on NOT_THE_BEES — a classic 512 world never enters it, so
    // this pin is UNCHANGED by the host port (the egg-sac deferral above
    // stands). Census: `docs/research/94-not-the-bees-host-census.md`.
    // W4-g41 finish gaps (2026-11-21, code-only): `finish_no_traps.rs`
    // (`WorldGen.cs:25986-26224`) and `finish_remix.rs` (`:26350-26770`)
    // land at `step_seed_finish`'s C# slots (`:22423-22426` FIRST /
    // `:22444-22447` after FTW). BOTH are flag-gated (NO_TRAPS / REMIX) -
    // a classic 512 world enters neither and draws nothing, so this pin
    // is UNCHANGED by the two hosts (the egg-sac deferral above stands).
    // The hosts draw on fresh `pass_rng("FinishNoTraps")` /
    // `("FinishRemixWorld")` streams; the a == b witnesses are written
    // NOT run. Census: `docs/research/95-finish-no-traps-remix-census.md`.
    // W4-g40 (code-only): the marble/granite residual places nothing on a
    // 512-wide world (both Count draws truncate to 0), so the residual
    // itself leaves this pin unchanged; the P0 hive-rising stalactite arm
    // may move it via the spider-cave decor — the gate re-pins or confirms
    // (see the DEFAULT_WORLD note). The entrance residual (research 222,
    // renumbered from 94)
    // CAN fire on the 512 world (the 36-wide desert band's entrance
    // fraction) — its Blotches ledger may move this pin too; same gate.
    // W4-g40 hive-smooth (research 248, renumbered 246-248 at merge): the PostPlacementEffect walk adds
    // slope/half-brick states inside the hive — RNG-free, but the tile
    // bytes move, so this pin is stale-by-design too when the hive fires.
    // W4-d103 pass 19 (2026-11-20, code-only): the `Oasis` pass
    // (`WorldGen.cs:16243-16265` + `PlaceOasis` `:10707-10932`) lands on a
    // fresh `pass_rng("Oasis")` stream between `remove water` and
    // `shell piles`, and the `Cactus, Palm Trees, & Coral` oasis block
    // (`:21326-21363`) wakes over the new `GenVars.numOasis` ledger.
    // This pin is UNCHANGED by design: the pass's sub-vanilla width guard
    // (`Next(680, maxTilesX - 680)` needs > 1360 wide) skips before any
    // draw on the 512-wide world, and the oasis block draws nothing with
    // `numOasis == 0`. The DEFAULT_WORLD re-pin below is deferred to the
    // merge gate (no compiler on this branch); the a == b determinism
    // asserts stay in place.
    // W4-d103 pass 20 (2026-11-20, code-only): the `Waterfalls` pass
    // (`WorldGen.cs:16610-16666`) lands on a fresh `pass_rng("Waterfalls")`
    // stream after `living trees`. Unlike the Oasis width guard, the two
    // sweeps run at EVERY width (the 20-tile margin only), so this pin is
    // stale-by-design IF the 512 fixture carries a qualifying liquid edge
    // (a solid cell with air on both sides beside liquid, or a half-brick
    // shore) — unmeasured, no compiler on this branch. The gate re-pins
    // whichever pin moved; the a == b determinism asserts stay in place
    // (the pass draws only its own fresh stream).
    // W4-d103 pass 21 (2026-11-20, code-only): the `Wall Variety` pass
    // (`WorldGen.cs:16697-16754`) lands on a fresh `pass_rng("Wall Variety")`
    // stream after `waterfalls`. The count is `(int)(300 * 512*512/5040000)`
    // = 15 placements; the point band `Next(surface, 512-190)` is non-empty
    // on the 512 fixture, so the pass RUNS there — whether a qualifying
    // stone-floor pocket (>50 cells, drained, clean) exists is unmeasured
    // (no compiler on this branch). Stale-by-design if one does; the gate
    // re-pins. a == b stays (the pass draws only its own fresh stream).
    // W4-d103 pass 22 (2026-11-20, code-only): the `Life Crystals` pass
    // (`WorldGen.cs:16755-16852`) lands on a fresh `pass_rng("Life Crystals")`
    // stream after `wall variety`. The classic y band needs height − 300
    // above `(2*surface + rockLayer)/3` — on the 512-tall fixture the band
    // is narrow but non-empty IF the surface sits low enough; the size
    // guard skips before any draw otherwise. Unmeasured (no compiler on
    // this branch); stale-by-design if crystals place. a == b stays.
    // W4-d103 pass 23 (2026-11-20, code-only): the `Statues` pass
    // (`WorldGen.cs:16853-16970`) lands on a fresh `pass_rng("Statues")`
    // stream after `life crystals`. The count is
    // `(int)(73*2 * 512/4200)` = 17 on the 512 fixture; the size guard
    // needs height − 300 above the y-band floor — 512 − 300 = 212, so the
    // pass runs IF the band floor sits below 212 (unmeasured). The new
    // 105/349/135 frame-important boot bits are inert without the kinds.
    // Stale-by-design if statues place; the gate re-pins. a == b stays.
    // W4-d103 pass 24 (2026-11-20, code-only): the `Surface Chests` pass
    // (`WorldGen.cs:17130-17210`) lands on a fresh `pass_rng("Surface
    // Chests")` stream after `statues`, through the faithful AddBuriedChest
    // core (the Reset hell-chest shuffle now draws 5 words on the Reset
    // stream — the crimson roll's stream tail moves, but no executed pass
    // reads the Reset stream after Reset, so the tiles are untouched by
    // the shuffle alone). The size guard needs > 600 wide — the 512
    // fixture skips before any draw, so this pin is UNCHANGED by the pass
    // itself. a == b stays.
    // W4-d103 pass 25 (2026-11-20, code-only): the `Water Chests` pass
    // (`WorldGen.cs:17245-17355`) lands on a fresh `pass_rng("Water
    // Chests")` stream after `surface chests`. The size guard needs
    // UnderworldLayer (512−200=312) > 50 and the surface below it — the
    // 512 fixture PASSES the guard, and the scatter's unbounded water
    // re-draw spins on a waterless world. The fixture carries ocean water
    // (the Beaches carve), so the pass runs; whether a style-17 chest
    // lands is unmeasured (no compiler on this branch). Stale-by-design
    // if one does; the gate re-pins. a == b stays.
    // W4-d103 pass 26 (2026-11-20, code-only): the `Cave Walls` pass
    // (`WorldGen.cs:17711-17839`) lands on a fresh `pass_rng("Cave Walls")`
    // stream after `water chests`. The size guard needs > 400 wide — the
    // 512 fixture PASSES it (512 > 400), and the y band (512−220=292)
    // sits above the (surface+rock)/2 floor, so the pass runs; whether a
    // counted pocket qualifies is unmeasured (no compiler on this branch).
    // Stale-by-design if walls paint; the gate re-pins. a == b stays.
    // W4-d103 pass 27 (2026-11-20, code-only): the `Floating Island Houses`
    // pass (`WorldGen.cs:17859-17874` + IslandHouse `:79203-79484`) lands
    // on a fresh `pass_rng("Floating Island Houses")` stream after `cave
    // walls`, and the islands pass now DEFERS its house build to this slot
    // (the vanilla ledger split — the inline shape-level plank box is
    // retired for the faithful sunplate house). The 512 fixture's islands
    // pass skips (the sky band is too thin), so the ledger is empty and
    // this pin is UNCHANGED by the split itself. a == b stays.
    // W4-d103 tail P2/P3/P4 (2026-11-21, code-only): the hardmode transform
    // rewrite (the initializeHardMode head draws + the dungeon-side bias +
    // the remix band + GERunner verbatim) runs only on the hardmode switch
    // / the start_in_hardmode micro-seed — no classic pipeline step calls
    // it. This pin is UNCHANGED. a == b stays.
    // W4-d103 tail P8/P11/P13 (2026-11-21, code-only): the hardUpdateWorld
    // rewrite (the hardModeWorldUpdates gate, the chlorophyte arms, the
    // verbatim infection loops) is RUNTIME-only — `UpdateWorld` runs on the
    // fixed-step growth tick, never inside the generation pipeline. This
    // pin is UNCHANGED. a == b stays.
    // W4-d103 tail P9 (2026-11-21, code-only): the underground moss arm
    // (`UpdateWorld_UndergroundTile`'s `:73699-73755` branch) is RUNTIME-only
    // — the growth tick, not the pipeline. This pin is UNCHANGED. a == b
    // stays.
    // W4-d106 R1 (2026-11-20, code-only): the `Grass Wall` pass
    // (`WorldGen.cs:19589-19684` + `Spread.Wall2` `:3416-3524` +
    // `countDirtTiles` `:9637-9681`) lands between `living trees` and
    // `trees` on a fresh `pass_rng("Grass Wall")` stream. The pin is
    // EXPECTED UNCHANGED: the compact terrain's grass tops carry wall 0
    // (walls start at `top + 3`, `terrain.rs:343`) and no earlier executed
    // pass writes wall 63, so neither the seed-cell test (`:19604`) nor
    // the flower speckle (`:19658`) fires — the pass draws its `Next(4)`
    // lattice on its own isolated stream and writes nothing. If a
    // grass-with-wall cell does exist on some seed, the pin moves BY
    // DESIGN; the re-pin is DEFERRED to the merge gate (no compiler on
    // this branch). The a == b determinism asserts stay in place.
    // W4-d106 R2 (2026-11-21, code-only): the `Settle Liquids Again` pass
    // (`WorldGen.cs:21246-21309`) lands before `cacti` — the shared
    // `QuickWater`/`WaterCheck`/quick-settle machinery drains the liquids
    // the late passes disturbed. It draws NO RNG (the settle engine is
    // deterministic over the tile state), so no other step's stream moves;
    // the pin moves BY DESIGN wherever a liquid cell settles/re-types/
    // merges (the lake, the ocean shelves, the lava puddles, the honey).
    // Re-pin DEFERRED to the merge gate; a == b stays green.
    // W4-d106 R3 (2026-11-21, code-only): the `Tile Cleanup` pass
    // (`WorldGen.cs:21520-21942`) lands between `cacti` and `lihzahrd altar`
    // on a fresh `pass_rng("Tile Cleanup")` stream — the whole-world slope
    // clear, the half-brick conversions, the water-death kills, the drip
    // placement and the object frame normalisation all move tile bytes BY
    // DESIGN. The pass draws only its own stream, so no other step's ledger
    // shifts; a == b stays green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R4 (2026-11-21, code-only): the `Stalac` pass
    // (`WorldGen.cs:22038-22120`) lands after `water plants` on a fresh
    // name-seeded `UnifiedRandom` (`pass_unified() (Stalac)`) — the gem-tree
    // scatter (583-589) and the stalactite/stalagmite placement move tile
    // bytes BY DESIGN. The pass draws only its own stream; a == b stays
    // green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R5 (2026-11-21, code-only): the `Remove Broken Traps` pass
    // (`WorldGen.cs:22121-22140`) lands after `stalac` — the wire-network
    // BFS strips broken trap circuits (the dungeon/temple/mining-explosives
    // wires), moving tile + wire bytes BY DESIGN. Draws no RNG; a == b
    // stays green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R6 (2026-11-21, code-only): the `Final Cleanup` pass
    // (`WorldGen.cs:22141-22490`) lands between `remove broken traps` and
    // `world tail` — the wall-hole fill, the sand-family fall columns, the
    // boulder normalisation, the dungeon-wall/minecart liquid strips, the
    // painting wall inheritance and the poo-668 scatter move tile bytes BY
    // DESIGN, and the final `Liquid.LiquidCheck` merge sweep re-types/merges
    // liquid cells. The classic body draws only the poo scatter's fresh
    // `pass_rng("Final Cleanup")` stream (the sweep is RNG-free), so no other
    // step's ledger shifts; a == b stays green. The seed `Finish*` arms are
    // flag-gated (a classic world skips them). Re-pin DEFERRED to the merge
    // gate. On the 512-wide pin world the poo scatter's `Next(50, w-50)` /
    // `Next(50, h-200)` ranges stay valid (512 > 250), so the scatter runs.
    // W4-g36 A1 (code-only): the Shimmer pass (`WorldGen.cs:15267-15320`,
    // `shimmer.rs::pass_shimmer`) lands between `ocean caves` and
    // `fragile ice`. This pin is UNCHANGED by this pass alone: the
    // sub-vanilla width guard skips the pass before any draw on a
    // 512-wide world (the x-band `Next(200, (int)(0.11*512))` is empty —
    // the C# throws there; the `pass_mining_explosives` width-guard
    // precedent). The DEFAULT_WORLD re-pin is deferred to the gate.
    // W4-g36 A2 (code-only): the Clean Up Dirt pass
    // (`WorldGen.cs:15246-15359`, `micro_finish.rs::pass_clean_up_dirt`)
    // lands after `shimmer` — the two surface sweeps strip the exposed
    // dirt walls (2/40/64/86) above the surface on EVERY world, so this
    // pin moves BY DESIGN; deferred to the gate.
    // W4-g36 A3 (code-only): the Dirt Rock Wall Runner pass
    // (`WorldGen.cs:15461-15475` + `DirtyRockRunner` `:77145-77210`,
    // `micro_finish.rs::pass_dirt_rock_wall_runner`) lands after
    // `clean up dirt` — the per-column walkers convert wall 2 → 59 on
    // every world with surface dirt walls, so this pin moves BY DESIGN;
    // deferred to the gate.
    // W4-g36 A4 (code-only): the Wood Tree Walls pass
    // (`WorldGen.cs:15717-15749`, `living_trees.rs::wood_tree_walls`)
    // lands after `living trees` — the wall-244 fill behind the living
    // wood crosses moves this pin BY DESIGN (RNG-free, no ledger shift);
    // deferred to the gate.
    // W4-g36 A6 (code-only): the Wall Variety pass
    // (`WorldGen.cs:16697-16754`, `micro_finish.rs::pass_wall_variety`)
    // lands after `slopes` — the cave-wall variety fill (196/204/208/212
    // families) moves this pin BY DESIGN on every world with air pockets;
    // deferred to the gate.
    // W4-g36 A7 (code-only): the Life Crystals pass
    // (`WorldGen.cs:16755-16852`, `structures.rs::pass_life_crystals`)
    // lands after `wall variety` — the 2×2 hearts move this pin BY DESIGN
    // (the y-band `(worldSurface*2 + rockLayer)/3 .. height-300` does not
    // collapse on the 512 world, so the pass runs and seats crystals);
    // deferred to the gate. The sub-vanilla guard only fires when the
    // band genuinely collapses (a deeper surface/rock layer).
    // W4-g36 gap-fill (code-only): the ShimmerCleanUp arm
    // (`shimmer.rs::shimmer_clean_up`, the Final Cleanup `:22472` tail) is
    // UNWIRED — no executed step calls it, so this pin stays UNCHANGED. The
    // merger composes it into g37's Final Cleanup; the 512 world's Shimmer
    // pass takes the sub-vanilla width guard (no shimmer placed →
    // `shimmer_position` None → the arm's zero-sentinel early return), so even
    // wired the arm is a no-op on the 512 pin. a == b untouched.
    // W4-g37 B1 (code-only): the Statues pass (`WorldGen.cs:16853-16970`,
    // `passes_b.rs::pass_statues`) lands before `cave houses`. On a 512-wide
    // world the whole x band sits inside the ±380 `oceanDepths` beach margin
    // (`x < 380 || x > 132` covers every roll), so all 17 candidates are
    // rejected and no statue places — this pin is UNCHANGED by B1 alone (the
    // isolated `pass_rng("Statues")` stream shifts no other ledger). The
    // DEFAULT_WORLD pin below moves BY DESIGN; deferred to the gate. The
    // a == b halves stay untouched.
    // W4-g37 B2 (code-only): the Surface Chests pass
    // (`WorldGen.cs:17130-17210`, `passes_b.rs::pass_surface_chests`) lands
    // after `cave houses` — the count `(int)(512*0.005) = 2` surface chests
    // place on their own `pass_rng("Surface Chests")` stream (the y band sits
    // above the oceanLevel line, so oceanDepths never re-rolls them), moving
    // this pin BY DESIGN; deferred to the gate. The a == b halves stay
    // untouched.
    // W4-g37 B3 (code-only): the Water Chests pass
    // (`WorldGen.cs:17245-17355`, `passes_b.rs::pass_water_chests`) lands
    // after `surface chests` — the ocean-cave treasure chests + the 9-wide
    // water scatter place on their own stream, moving this pin BY DESIGN;
    // deferred. (The 512-world's ocean-cave treasure count may be 0, but the
    // scatter still runs.) a == b untouched.
    // W4-g37 B4 (code-only): the Cave Walls pass
    // (`WorldGen.cs:17711-17839`, `passes_b.rs::pass_cave_walls`) lands after
    // the temple family — the enclosed-space + jungle wall fills repaint the
    // cave walls on their own stream, moving this pin BY DESIGN; deferred.
    // a == b untouched.
    // W4-g37 B5 (code-only): the Floating Island Houses pass
    // (`WorldGen.cs:17859-17874`, `passes_b.rs::pass_floating_island_houses`)
    // now builds the recorded island sites (the FloatingIslands pass no longer
    // builds houses inline) — the sunplate shells + skyware interiors + chests
    // move this pin BY DESIGN; deferred. a == b untouched.
    // W4-g37 B6 (code-only): the Quick Cleanup pass
    // (`WorldGen.cs:17875-17995`, `passes_b.rs::pass_quick_cleanup`) lands
    // after the island houses — the ocean/desert/slope sweep retypes + clears
    // tiles on its own stream (the sand-column fill draws Next(4,7)), moving
    // this pin BY DESIGN; deferred. a == b untouched.
    // W4-g37 B7 (code-only): the Hellforge pass
    // (`WorldGen.cs:18187-18236`, `passes_b.rs::pass_hellforge`) lands after
    // `pots` — the width/200 hellforges place on the hell-fort walls on their
    // own stream, moving this pin BY DESIGN; deferred. a == b untouched.
    // W4-g37 B8 (code-only): the Spreading Grass pass
    // (`WorldGen.cs:18237-18446`, `passes_b.rs::pass_spreading_grass`) lands
    // after `hellforge` — the surface mud/ore conversion + grass spread retype
    // tiles (no RNG draw), moving this pin BY DESIGN; deferred. a == b
    // untouched.
    // W4-g37 B9 (code-only): the Surface Ore and Stone pass
    // (`WorldGen.cs:18447-18512`, `passes_b.rs::pass_surface_ore_and_stone`)
    // lands after `spreading grass` — the surface ore veins + stone blobs
    // place on their own stream, moving this pin BY DESIGN; deferred. a == b
    // untouched.
    // W4-g37 gap-fill (code-only): the Final Cleanup pass
    // (`WorldGen.cs:22141-22490`, `final_cleanup.rs::pass_final_cleanup`)
    // lands after `water plants` — the whole-map sweep runs on the 512 world
    // too (the wall-hole fill, the sand hardening, the dungeon liquid resets
    // are tile-state arms), so this pin moves BY DESIGN; deferred to the
    // gate. Only the 668 dirt-throw scatter is width-guarded out (the
    // `Next(50, maxX-50)` band collapses at 512). a == b untouched.
    // W4-g38 C2 (2026-11-21, code-only): the `Traps` pass
    // (`WorldGen.cs:18657-18787` + `placeTrap` `:8922-9513` + `PlaceSandTrap`
    // `:35463-35739`) lands after `fallen log` on a fresh `pass_rng("Traps")`
    // stream. The pin is EXPECTED UNCHANGED: on the 512-wide world the trap
    // x band `[200, width−200)` = `[200, 312)` is live, BUT the classic
    // trap count is `width * 0.05 = 25` and every attempt's floor walk /
    // headroom scan rejects on the compact 512 terrain (the same reason the
    // dungeon trap pass places none there) — and the sand-trap band
    // `[0.15w, 0.85w)` needs wall 187 the 512 world's desert never paints.
    // If a trap does place on some seed, the pin moves BY DESIGN; re-pin
    // DEFERRED to the merge gate. a == b stays green (own fresh stream).
    // W4-g38 C3 (2026-11-21, code-only): the `Piles` pass
    // (`WorldGen.cs:18788-19459` + `PlaceSmallPile` `:46815-46873` + the
    // `Place3x2`/`PlaceTile` 186/187 slices) lands after `traps` on a fresh
    // `pass_rng("Piles")` stream. This pin MOVES BY DESIGN: the pile point
    // band `[25, width−25)` is LIVE on the 512-wide world (unlike C1/C2's
    // collapsed bands) — the seven ladders place 185/186/187 piles on its
    // cave floors and surface. Re-pin DEFERRED to the merge gate (no
    // compiler on this branch); a == b stays green (own fresh stream).
    // W4-g38 C4 (2026-11-21, code-only): the `Spawn Point` pass
    // (`WorldGen.cs:19460-19588`) lands after `piles` on a fresh
    // `pass_rng("Spawn Point")` stream, replacing the compact spawn the
    // world tail computed. This pin is EXPECTED UNCHANGED: on a classic
    // world the pass writes ONLY `Main.spawnTileX/Y` (the port's
    // `world.spawn_x/spawn_y`) — no tiles — and the world hash covers tile
    // fields only. The sole worldgen spawn consumer (`micro_finish`'s
    // actually-no-traps spike rings) is gated behind ≥4 secret seeds, so a
    // classic world's tiles are untouched. The pass draws only its own
    // fresh stream. a == b stays green. (Secret-seed worlds that DO consume
    // the spawn — noSurface force-clear, the ≥4-secret spike rings — move
    // by design; no pin covers them.)
    // W4-g38 C5 (2026-11-21, code-only): the `Guide` pass
    // (`SpawnStarterNPCs`, `WorldGen.cs:19685-19897`) lands after
    // `spawn point`. This pin is EXPECTED UNCHANGED: the pass writes only
    // the starter-NPC roster (`world.gen_npcs`, not hashed) + the owned
    // rescue flags — no tiles, no RNG draws. a == b stays green.
    // W4-g38 C6 (2026-11-21, code-only): the `Sunflowers` pass
    // (`SunflowersPart2`, `WorldGen.cs:19898-19939` + `PlaceSunflower`
    // `:53636-53686`) lands after `guide` on a fresh
    // `pass_rng("Sunflowers")` stream. This pin MOVES BY DESIGN: the span
    // band is live on the 512-wide world (the centre roll spans the full
    // width) — the 2×4 tile-27 sunflowers plant on its grass seats.
    // Re-pin DEFERRED to the merge gate; a == b stays green.
    // W4-g38 C7 (2026-11-21, code-only): the `Herbs` pass (`AlchemyHerbs`,
    // `WorldGen.cs:19964-19980` + `PlantAlch` `:45901-45938` +
    // `PlaceSuitableHerbHere` `:45940-45970` + `PlaceAlch` `:45380-45479`)
    // lands after `sunflowers` on a fresh `pass_rng("Herbs")` stream. This
    // pin MOVES BY DESIGN: the 1.7w ladder is live on the 512-wide world
    // (the x band `[20, 492)` spans the width) — the stage-0 tile-82 herbs
    // plant on their soils. Re-pin DEFERRED to the merge gate; a == b
    // stays green.
    // W4-g38 C8 (2026-11-21, code-only): the `Dye Plants` pass
    // (`DyePlants`, `WorldGen.cs:19981-19994` + `plantDye` `:71286-71455` +
    // `PlaceDye` `:53988-54064` + `MatureTheHerbPlants` `:45748-45775` +
    // `GrowGlowTulips` `:45622-45650` + `PlaceChilletEggs` `:45652-45678`)
    // lands after `herbs` on a fresh `pass_rng("Dye Plants")` stream. This
    // pin MOVES BY DESIGN: on the 512×512 world the w plantDye attempts
    // roll the live [100, 412) × [100, 312) band (the 95-margin entry
    // admits j ≤ 417), the maturity sweep rolls over every cell, and the
    // glow-tulip/chillet budget loops run their y bands ([worldSurface,
    // 312) / [rockLayer, 312)) — the tile-227 dye, the 82-84 stage rolls
    // and the 656/752 objects move the hash. Re-pin DEFERRED to the merge
    // gate; a == b stays green.
    // W4-c33 pass 2 (code-only): the faithful `Pyramids` rewrite moves this
    // pin too — the pass now consumes the published pyr anchors on its own
    // `pass_rng("Pyramids")` stream (was `srng`: the later srng consumers —
    // pots, beehives, cave houses — shift), and the 151 hull replaces the
    // shape-level 480 wherever an anchor passes the sand-column gate.
    // Stale-by-design; the gate re-pins it (a == b stays).
    // W4-c33 pass 3 (code-only; MERGE KEEP-ONE matrix-88 §2.9: the pass
    // body is d103's water_chests.rs — the c33 pass_underwater_chests copy
    // dropped, the d103 slot after `surface chests` stands): its own stream
    // draws nothing from the
    // shared ledgers, but the placed style-17 chests retype water cells
    // (and the trySlope flatten touches the floor slopes), so this pin
    // moves by design wherever the scatter finds water. Stale-by-design;
    // the gate re-pins it (a == b stays).
    // W4-c33 pass 4 (code-only): the Water Plants j-loop (the lily/cattail/
    // bamboo arms) joins ahead of the seaweed walk on the SAME
    // `pass_rng("Water Plants")` stream — the deferred draws now interleave
    // with the seaweed rolls (the documented d103 deferral closes), and the
    // 518/519/571 plants retype surface water cells. Stale-by-design; the
    // gate re-pins it (a == b stays).
    // W4-d104 pass 28 (2026-11-20, code-only): the `Floating Island
    // Houses` pass (`WorldGen.cs:17985-18000` + `IslandHouse`
    // `:79203-79484`) lands — the compact islands pass's inline plank box
    // retires for the faithful sunplate house at the vanilla slot, on the
    // fresh `pass_rng("Floating Island Houses")` stream. Any world whose
    // islands placed moves BY DESIGN (the house tiles/walls/frames swap);
    // a 512-wide world's island band collapses (the sky-band guard), so
    // this pin is UNCHANGED by the pass itself — the sibling lanes' pins
    // still re-measure at the gate. The a == b determinism halves stay
    // untouched.
    // W4-d104 pass 29 (2026-11-21, code-only): the `Quick Cleanup` pass
    // (`WorldGen.cs:18001-18121`) lands after Floating Island Houses — the
    // full-world tidy sweep (the ocean lava→water swap, the beach sand
    // drip on the fresh `pass_rng("Quick Cleanup")` stream, the
    // sandstone-wall retypes/liquid arms, the surface-sand wall
    // inheritance, the slope/half-brick clear family under the
    // 137/130-non-solid window). On a 512-wide world the beach band
    // (`x < 380 || x > width - 380`) covers the whole sweep width, so the
    // drip's draws and the slope clears move this pin BY DESIGN too —
    // stale, the gate re-pins. The a == b halves stay untouched.
    // W4-d104 pass 30 (2026-11-21, code-only): the `Hellforge` pass
    // (`WorldGen.cs:18315-18365`) lands — `maxTilesX / 200` forges retry
    // onto the hell-house wall columns on the fresh `pass_rng("Hellforge")`
    // stream. On a 512-wide world the count is 2 and the compact hell
    // forts' wall-14 columns can host a forge, so this pin moves BY
    // DESIGN too — stale, the gate re-pins. The a == b halves stay
    // untouched.
    // W4-d104 pass 30 graft (2026-11-21, code-only, research/86 §6.2):
    // the bare `place_3x2` write becomes the full `PlaceTile(77)` route
    // (the g37 B7 body grafted into this lane's correctly-ordered pass —
    // the entry gate, the inactive-seat Clear arm, the
    // ResetsHalfBrickPlacementAttempt reset, the two SquareTileFrame
    // calls). The retry DRAW SCHEDULE is unchanged (the route draws no
    // RNG); the tile bytes can move where a seat carried residue or a
    // refused placement resets halfBrick/frames. This pin was ALREADY
    // stale-by-design from the pass landing — the graft folds into the
    // same deferred re-pin. The a == b halves stay untouched.
    // W4-d104 pass 31 (2026-11-21, code-only): the `Spreading Grass`
    // classic arm (`WorldGen.cs:18237-18351`) lands — the surface biome
    // retypes + the first-surface grass spread move the surface cells of
    // every world (the 512 included). No RNG draw (the classic arm is
    // draw-free), so only the tiles move. Stale-by-design; the gate
    // re-pins. The a == b halves stay untouched.
    // W4-d104 pass 31 fix (2026-11-21, code-only, research/86 §6.1): the
    // sweep-2 call flips `repeat:false` → `repeat:true` — the LIVE
    // `:18334` call takes the C# default (`:75146`); the ported
    // `repeat:false` was the dead `:18339` catch arm. The 3×3 recursion
    // now fires, so MORE surface cells grass (the whole first-surface
    // dirt run above worldSurface, not one cell per column). Still NO
    // RNG draw — no pinned grass-spread draws exist to re-derive; this
    // pin was ALREADY stale-by-design and folds into the same deferred
    // re-pin. The a == b halves stay untouched.
    // W4-d104 pass 32 (2026-11-21, code-only): the `Surface Ore and
    // Stone` pass (`WorldGen.cs:18576-18641` + `OrePatch` `:10579-10705`
    // + `StonePatch` `:10242-10324`) lands — the ore/stone patch scatters
    // on the fresh `pass_rng("Surface Ore and Stone")` stream. The
    // 512-wide pin is UNCHANGED by this pass: the sub-vanilla width guard
    // skips before any draw (the stone count `Next(1, width*7/4200)`
    // throws there; the C# never generates a ≤600-wide world). The
    // a == b halves stay untouched.
    // W4-d104 pass 33 (2026-11-21, code-only): the `Place Fallen Log`
    // pass (`WorldGen.cs:18513-18655`) lands — the 488 logs on the fresh
    // `pass_rng("Place Fallen Log")` stream. The 512-wide pin is
    // UNCHANGED: the ≤800 width guard skips before any draw (the C#
    // column draw `Next(400, width-400)` throws there). The a == b
    // halves stay untouched.
    // W4-d104 pass 34 (2026-11-21, code-only): the `Traps` pass
    // (`WorldGen.cs:18657-18786` + `placeTrap` `:8922-9513` +
    // `PlaceSandTrap` `:35463-35735`) lands — the dart/boulder/explosive/
    // geyser traps + the desert sand traps on the fresh
    // `pass_rng("Traps")` stream. The 512-wide pin is UNCHANGED: the
    // ≤400 width guard skips before any draw (the C# column draw
    // `Next(200, width-200)` throws there). The a == b halves stay
    // untouched.
    // W4-d104 pass 35 (2026-11-21, code-only): the `Piles` pass
    // (`WorldGen.cs:18788-19458`) lands — the seven decor scatters on the
    // fresh `pass_rng("Piles")` stream. The 512-wide pin MOVES by design
    // (the column band `Next(25, 487)` is live there) — stale, the gate
    // re-pins. The a == b halves stay untouched.
    // W4-d104 pass 36 (2026-11-21, code-only): the `Spawn Point` pass
    // (`WorldGen.cs:19460-19587`) lands — the spawn search replaces the
    // compact tail anchor. The spawn fields are NOT hashed (the tile
    // fold only), and the search draws on its own stream, so this pin is
    // UNCHANGED by the pass. The a == b halves stay untouched.
    // W4-d108 (M5-SEED temple branches, code-only): the drunk/FTW ×3 +
    // remix ×2 room-count chain (`WorldGen.cs:33439-33450`), the drunk
    // spike budget ×1.5 + second rows (`:34065-34207`) and the remix
    // placement-search/fallback arms (`:15853-15922`) are ALL flag-gated —
    // the classic pinned worlds draw and write NOTHING new, so this pin
    // is UNCHANGED by the branch (the `a == b` determinism asserts in both
    // pin tests still guard the streams; the seeded worlds' hashes are
    // unpinned until the gate generates them). `PaintTheTemple` itself
    // already landed with M5-SEED-1 (`finish_seeds.rs`) and only fires
    // under the anniversary flag — likewise inert here.
    // W4-d101 pass 1 (2026-11-20, code-only): the `Sand Patches` pass
    // (`WorldGen.cs:11723-11753`, `passes1.rs::pass_sand_patches`) lands on
    // its own `pass_rng("Sand Patches")` stream — on a 512-wide world
    // `(512 * 0.013) as i32 = 6` sand-53 blobs scatter through the
    // surface-to-rock band, so this pin moves BY DESIGN. The re-pin is
    // DEFERRED to the merge gate (no compiler on this branch); the a == b
    // determinism assert stays in place.
    // W4-d101 pass 2 (code-only): `Mount Caves` (`WorldGen.cs:11784-11857`,
    // `passes1.rs::pass_mount_caves`) raises `(512 * 0.001) as i32 = 0`
    // mountains on a 512-wide world — the count truncates to zero, so this
    // pass draws NOTHING and the pin does not move from it (the pass-1
    // re-pin above still stands).
    // W4-d101 pass 3 (code-only): `Dirt Wall Backgrounds`
    // (`WorldGen.cs:11858-11895`) re-paints the surface band's walls (the
    // snow-40 arm over the eastern-third snow skin, the per-column stop
    // walk) — this pin moves BY DESIGN; deferred to the gate.
    // W4-d101 pass 4 (code-only): `Clay` (`WorldGen.cs:11959-12007`) —
    // `512*512*2E-05 = 5` + `*5E-05 = 13` + 5 clay blobs plus the tidy
    // sweep move this pin BY DESIGN; deferred to the gate.
    // W4-d101 pass 5 (code-only): `Small Holes` (`:12008-12066`) — 393
    // paired diggers on the 512² world; deferred to the gate.
    // W4-d101 pass 6 (code-only): `Dirt Layer Caves` (`:12067-12106`) — 7
    // long worms on the 512² world; deferred to the gate.
    // W4-d101 pass 7 (code-only): `Rock Layer Caves` (`:12107-12161`) — 34
    // deep worms on the 512² world; deferred to the gate.
    // W4-d101 pass 8 (code-only): `Generate Ice Biome` (`:12354-12464`) —
    // the snow walk retypes the eastern band (the Reset origin draws land
    // in [0.6, 0.75]·width) and its fringe drip reaches below the lava
    // line; deferred to the gate.
    // W4-d101 pass 9 (code-only): the marble/granite step split is
    // RNG-NEUTRAL — same call order, same per-pass streams, no new tiles —
    // so this pin does not move from it (only the progress weight sum
    // gains the Granite slot's own weight, which draws nothing).
    // W4-d102 pass 1 (2026-11-20, code-only): the Silt pass
    // (`WorldGen.cs:13143-13181`, `worldgen/passes2.rs::pass_silt`) lands
    // between `dirt to mud` and `ash blobs` on its own `pass_rng("Silt")`
    // stream — the two kind-123 TileRunner loops run on EVERY world
    // (0.0001·area big blobs + 0.0005·area small ones over
    // rockLayerHigh..maxTilesY), so this pin moves BY DESIGN. The re-pin is
    // DEFERRED to the merge gate (no compiler on this branch); the a == b
    // determinism assert stays in place.
    // W4-d102 pass 2 (code-only): the Webs pass
    // (`WorldGen.cs:13607-13644`, `passes2.rs::pass_webs`) lands between
    // `ores and gems` and `evil` — the 0.0006·area cobweb runners grow on
    // every world with cave pockets (the port's carved caves qualify), so
    // this pin moves BY DESIGN too; deferred to the merge gate.
    // W4-d102 pass 3 (code-only): the Slush sweep
    // (`WorldGen.cs:14697-14752`, `passes2.rs::pass_slush`) lands between
    // `liquids` and `dungeon` — a pure retype over the GenVars snow rect,
    // which is EMPTY (snowTop == snowBottom == 0) until d101's Generate
    // Ice Biome producer lands, so this pin is UNCHANGED by this pass
    // alone (the silt/ice kinds it would retype do not occur in the empty
    // rect; the sweep draws nothing).
    // W4-d102 pass 4 (code-only): the Mountain Caves openings
    // (`WorldGen.cs:14873-14887` + CaveOpenater `:80085-80166` + Cavinator
    // `:79984-80083`, `passes2.rs::pass_mountain_caves`) land between
    // `constant lava layer` and `beaches` — a no-op while
    // `GenVars.numMCaves == 0` (d101's Mount Caves producer not yet on
    // this branch), so this pin is UNCHANGED by this pass alone; the
    // merged tree re-pins once the anchors exist.
    // W4-d102 pass 5 (code-only): the Gems pass
    // (`WorldGen.cs:15050-15137`, `passes2.rs::pass_gems`) lands between
    // `gravitating sand` and `ocean caves` — the six gem-kind runner bands
    // vein stone on every world and the sand-edge slide shuffles the
    // shore columns, so this pin moves BY DESIGN; deferred to the gate.
    // W4-d102 pass 6 (code-only): the Shimmer pass
    // (`WorldGen.cs:15267-15320` + ShimmerMakeBiome `:35248-35452`,
    // `worldgen/shimmer.rs`) lands after `ocean caves` — UNCHANGED by this
    // pass alone on the 512-wide world: the sub-vanilla valve (the x band
    // `Next(200, 0.2·512)` collapses) skips the pass BEFORE any draw, so
    // neither the tiles nor the stream move. The full-size worlds gain the
    // shimmer pool (DEFAULT_WORLD below); the merged tree re-pins.
    // W4-d102 pass 7 (code-only): the Clean Up Dirt pass
    // (`WorldGen.cs:15246-15359`, `passes2.rs::pass_clean_up_dirt`) lands
    // after `shimmer` — the two wall-scrub sweeps clear the dirt-wall
    // band the terrain/Dirt-Wall-Backgrounds model leaves in the surface
    // rows (the ±1 unconditional neighbour arms reach the shallower
    // columns beside every first-active row), so this pin moves BY
    // DESIGN; deferred to the gate. The noSurface arm replaces the scrub
    // with the top-100/101 fill (a classic world reads no flag).
    // W4-d102 pass 8 (code-only): the Dirt Rock Wall Runner pass
    // (`WorldGen.cs:15461-15475` + DirtyRockRunner `:77145-77210`,
    // `passes2.rs::pass_dirt_rock_wall_runner`) lands after `pyramids` —
    // one candidate per column retypes wall-2 blobs to 59 in the surface
    // band on every world ≥20 wide (the 512 world qualifies), so this pin
    // moves BY DESIGN; deferred to the gate.
    // W4-d102 pass 9 (code-only): the Wood Tree Walls sweep
    // (`WorldGen.cs:15717-15749`, `living_trees.rs::wood_tree_walls`)
    // lands after `living trees` — draws nothing; wall 244 fills the
    // living-wood 191 interiors wherever the Living Trees step planted
    // them (the 512 world's count roll can rescue one tree). If a tree
    // exists this pin moves BY DESIGN; deferred to the gate.
    // W4-d104 pass 28 (2026-11-20, code-only): the `Floating Island
    // Houses` pass (`WorldGen.cs:17985-18000` + `IslandHouse`
    // `:79203-79484`) lands — the compact islands pass's inline plank box
    // retires for the faithful sunplate house at the vanilla slot, on the
    // fresh `pass_rng("Floating Island Houses")` stream. Any world whose
    // islands placed moves BY DESIGN (the house tiles/walls/frames swap);
    // a 512-wide world's island band collapses (the sky-band guard), so
    // this pin is UNCHANGED by the pass itself — the sibling lanes' pins
    // still re-measure at the gate. The a == b determinism halves stay
    // untouched.
    // W4-d104 pass 29 (2026-11-21, code-only): the `Quick Cleanup` pass
    // (`WorldGen.cs:18001-18121`) lands after Floating Island Houses — the
    // full-world tidy sweep (the ocean lava→water swap, the beach sand
    // drip on the fresh `pass_rng("Quick Cleanup")` stream, the
    // sandstone-wall retypes/liquid arms, the surface-sand wall
    // inheritance, the slope/half-brick clear family under the
    // 137/130-non-solid window). On a 512-wide world the beach band
    // (`x < 380 || x > width - 380`) covers the whole sweep width, so the
    // drip's draws and the slope clears move this pin BY DESIGN too —
    // stale, the gate re-pins. The a == b halves stay untouched.
    // W4-d104 pass 30 (2026-11-21, code-only): the `Hellforge` pass
    // (`WorldGen.cs:18315-18365`) lands — `maxTilesX / 200` forges retry
    // onto the hell-house wall columns on the fresh `pass_rng("Hellforge")`
    // stream. On a 512-wide world the count is 2 and the compact hell
    // forts' wall-14 columns can host a forge, so this pin moves BY
    // DESIGN too — stale, the gate re-pins. The a == b halves stay
    // untouched.
    // W4-d104 pass 30 graft (2026-11-21, code-only, research/86 §6.2):
    // the bare `place_3x2` write becomes the full `PlaceTile(77)` route
    // (the g37 B7 body grafted into this lane's correctly-ordered pass —
    // the entry gate, the inactive-seat Clear arm, the
    // ResetsHalfBrickPlacementAttempt reset, the two SquareTileFrame
    // calls). The retry DRAW SCHEDULE is unchanged (the route draws no
    // RNG); the tile bytes can move where a seat carried residue or a
    // refused placement resets halfBrick/frames. This pin was ALREADY
    // stale-by-design from the pass landing — the graft folds into the
    // same deferred re-pin. The a == b halves stay untouched.
    // W4-d104 pass 31 (2026-11-21, code-only): the `Spreading Grass`
    // classic arm (`WorldGen.cs:18237-18351`) lands — the surface biome
    // retypes + the first-surface grass spread move the surface cells of
    // every world (the 512 included). No RNG draw (the classic arm is
    // draw-free), so only the tiles move. Stale-by-design; the gate
    // re-pins. The a == b halves stay untouched.
    // W4-d104 pass 31 fix (2026-11-21, code-only, research/86 §6.1): the
    // sweep-2 call flips `repeat:false` → `repeat:true` — the LIVE
    // `:18334` call takes the C# default (`:75146`); the ported
    // `repeat:false` was the dead `:18339` catch arm. The 3×3 recursion
    // now fires, so MORE surface cells grass (the whole first-surface
    // dirt run above worldSurface, not one cell per column). Still NO
    // RNG draw — no pinned grass-spread draws exist to re-derive; this
    // pin was ALREADY stale-by-design and folds into the same deferred
    // re-pin. The a == b halves stay untouched.
    // W4-d104 pass 32 (2026-11-21, code-only): the `Surface Ore and
    // Stone` pass (`WorldGen.cs:18576-18641` + `OrePatch` `:10579-10705`
    // + `StonePatch` `:10242-10324`) lands — the ore/stone patch scatters
    // on the fresh `pass_rng("Surface Ore and Stone")` stream. The
    // 512-wide pin is UNCHANGED by this pass: the sub-vanilla width guard
    // skips before any draw (the stone count `Next(1, width*7/4200)`
    // throws there; the C# never generates a ≤600-wide world). The
    // a == b halves stay untouched.
    // W4-d104 pass 33 (2026-11-21, code-only): the `Place Fallen Log`
    // pass (`WorldGen.cs:18513-18655`) lands — the 488 logs on the fresh
    // `pass_rng("Place Fallen Log")` stream. The 512-wide pin is
    // UNCHANGED: the ≤800 width guard skips before any draw (the C#
    // column draw `Next(400, width-400)` throws there). The a == b
    // halves stay untouched.
    // W4-d104 pass 34 (2026-11-21, code-only): the `Traps` pass
    // (`WorldGen.cs:18657-18786` + `placeTrap` `:8922-9513` +
    // `PlaceSandTrap` `:35463-35735`) lands — the dart/boulder/explosive/
    // geyser traps + the desert sand traps on the fresh
    // `pass_rng("Traps")` stream. The 512-wide pin is UNCHANGED: the
    // ≤400 width guard skips before any draw (the C# column draw
    // `Next(200, width-200)` throws there). The a == b halves stay
    // untouched.
    // W4-d104 pass 35 (2026-11-21, code-only): the `Piles` pass
    // (`WorldGen.cs:18788-19458`) lands — the seven decor scatters on the
    // fresh `pass_rng("Piles")` stream. The 512-wide pin MOVES by design
    // (the column band `Next(25, 487)` is live there) — stale, the gate
    // re-pins. The a == b halves stay untouched.
    // W4-d104 pass 36 (2026-11-21, code-only): the `Spawn Point` pass
    // (`WorldGen.cs:19460-19587`) lands — the spawn search replaces the
    // compact tail anchor. The spawn fields are NOT hashed (the tile
    // fold only), and the search draws on its own stream, so this pin is
    // UNCHANGED by the pass. The a == b halves stay untouched.
    // W4-c29 (code-only): the dead-man's-chest block lands BEFORE the
    // thin ice — the pin stays UNCHANGED: `generate()` carries no
    // chest-stock hook, so `world.chests` is empty, the candidate scan
    // finds nothing and the block draws only the DeadManChests config
    // roll on its own fresh `pass_rng("Micro Biomes")` copy (no tile
    // writes, no other step's ledger shifts). The 138 frame-important
    // boot bit is inert without the kind.
    // W4-c29 gem-moss fidelity (2026-11-21, code-only): `Spread.Gem`'s
    // duplicate-visit redraw + the 178 anchor gate/frame-row draw, the
    // `neonMossBiome` clamp fixes and the moss arm A/F changes all ride
    // the EXISTING `pass_rng("Gem Caves")` / `pass_rng("Moss")` slots —
    // no new stream, but the draw COUNTS and the painted tiles change, so
    // this pin moves BY DESIGN on any world whose gem/moss passes place
    // content. The 512 world's gem-cave band (`rockLayer+30 .. height-230`)
    // and moss bands collapse on the compact terrain, so the placement may
    // be nil — but the neon-moss arm A runs on every world (`width/2100`
    // rounds to 0 on 512, so arm A is skipped there too). Whether the pin
    // moves depends on the 512 terrain's pockets; the re-pin is DEFERRED
    // to the gate (no compiler on this branch). The a==b halves stay green.
    // W4-d105 lane 5 (2026-11-20, code-only): the classic unexecuted passes
    // #37-45 land one per commit — Guide (the gen-time starter-NPC ledger,
    // `WorldGen.cs:19685-19897`), Sunflowers (`:19898`), Herbs (`:19964`),
    // Dye Plants (`:19981`), Flowers (`:20447`), Mushrooms (`:20599`),
    // Random Gems (`:20729`), Moss Grass (`:20769`) and Larva (`:20868`).
    // Each draws from its own `pass_rng("<vanilla name>")` stream (no other
    // step's ledger shifts), but the tile writes move every world's hash BY
    // DESIGN. The re-pins are DEFERRED to the merge gate (no compiler on
    // this branch); the `a == b` determinism halves stay untouched. The
    // Guide pass writes no tiles (the NPC ledger is not hashed), so its
    // commit alone moves neither pin. #38 Sunflowers writes tile 27 on the
    // grass tops (the band attempts + the PlaceSunflower style draws), so
    // both pins move by design from that commit on. #39 Herbs plants tile
    // 82 (the PlantAlch attempts, `WorldGen.cs:45901-45938`) — both pins
    // move again by design. #40 Dye Plants writes tile 227 (the plantDye
    // attempts), matures the herbs (82 → 83 → 84) and plants the glow
    // tulips 656 + the chillet eggs 752 (`WorldGen.cs:19981-19994` +
    // `:71286-71455` / `:45748-45775` / `:45622-45678`) — both pins move
    // again by design. #41 Flowers recolours the grass tufts to the patch
    // styles (3 → 73) and plants the bare-top flowers
    // (`WorldGen.cs:20447-20598`) — both pins move again by design.
    // #42 Mushrooms turns the grass tufts / sunflowers into mushrooms
    // (frameX 144) and the glowing mushrooms tall (frameX 270)
    // (`WorldGen.cs:20599-20696`) — both pins move again by design.
    // #43 Random Gems scatters the exposed gems 178 (the weighted Next(12)
    // styles + the Next(3) frame_y) and the marble/granite diamond patches
    // (`WorldGen.cs:20729-20768`) — both pins move again by design.
    // #44 Moss Grass grows the long moss 184 on the free neighbours of
    // every moss tile (`WorldGen.cs:20769-20812`) — both pins move again
    // by design. #45 Larva moves the larva placement out of the hive pass
    // into its own slot (the 3×4 clear + the Place3x3-231 writes,
    // `WorldGen.cs:20868-20900`) — the hive-pass larva tiles now land later
    // (after the muds-walls scan), so both pins move again by design.
    // W4-g71 FINAL keep-one (code-only): the cave-bg block now draws on the
    // shared `streams.rng` ahead of the moon `Next(9)` (g72's landed seat,
    // `cave_bg.rs`, the C# `:11339`→`:11341` order). The 512-wide world takes
    // arm C (512 ≠ 4200/6400): 3 band draws + 4 style draws + rejection draws
    // + the ice/hell/jungle tail; the moon/hell VALUES shift by design. The
    // TILE hash is UNCHANGED: the tail is the LAST `streams.rng` consumer
    // (the seed-finish steps draw on their own `pass_rng` streams) and the
    // block writes no tiles — the tree + surface rolls ride isolated slots.
    // W4-d108 (M5-SEED temple branches, code-only): the drunk/FTW ×3 +
    // remix ×2 room-count chain (`WorldGen.cs:33439-33450`), the drunk
    // spike budget ×1.5 + second rows (`:34065-34207`) and the remix
    // placement-search/fallback arms (`:15853-15922`) are ALL flag-gated —
    // the classic pinned worlds draw and write NOTHING new, so this pin
    // is UNCHANGED by the branch (the `a == b` determinism asserts in both
    // pin tests still guard the streams; the seeded worlds' hashes are
    // unpinned until the gate generates them). `PaintTheTemple` itself
    // already landed with M5-SEED-1 (`finish_seeds.rs`) and only fires
    // under the anniversary flag — likewise inert here.
    // W4-d109 (code-only, the save half of S1-A-3): the `.trwld` v18 tail
    // persists `World::variants` and the framing passes reuse them on a save
    // load. This pin is UNCHANGED by that change: `generate()` runs only the
    // pipeline steps and never frames (framing is the app-side post-pipeline
    // seam), and `variants` is not a hashed `Tile` field — the pin hashes an
    // un-framed world. (The S1-P-i33 deferred re-pin above still stands.)
    // >>> MERGE-GATE RE-PIN (2026-11-25): same union-pipeline contract as
    // DEFAULT_WORLD -- the 23 folded vanilla passes run on the 512-wide world
    // too and move its tiles by design. Re-measured on the merged tree after
    // the `pass_piles` sub-vanilla fix: `ZONE_MARGIN = 380` makes the 512-wide
    // re-roll `x < 380 || x > width - 380` always true (an infinite spin); the
    // new guard `inland = world.width > beach * 2` skips it on sub-vanilla
    // widths without changing any normal-width output. The SAME sub-vanilla
    // re-roll guard lands in the traps pass (`while world.width > beach * 2`).
    // The test now completes in ~26 s and yields 2052593210 (deterministic:
    // `a == b` holds). NOTE the earlier 3085106525 measurement predated the
    // traps guard, which changes 512 traps placement and moved this pin.
    // W4-c31 hive rewrite + terrain-surface publish (2026-11-26, merge
    // repair): the pipeline now runs the faithful `hive.rs` Beehives pass
    // (honey cubes / dents / 86 walls) instead of the retired shape-level
    // dome, `TerrainFill` publishes `Main.worldSurface`/`rockLayer` at the
    // terrain slot (the later passes no longer read `World::new`'s
    // `height/4` placeholder), `mayan_trap` spends the unconditional colour
    // draw (`WorldGen.cs:8466` / `:8538`), and `cave_walls` treats wall 0 as
    // unwalled. Each is a fidelity fix that moves tile bytes BY DESIGN;
    // re-measured on the repaired tree (the test's `a == b` half holds).
    // ... plus the sub-vanilla `pass_moss`/`pass_spider_caves`/`pass_gem_caves`
    // guards (the deep bands collapse once the real `rockLayer` is published;
    // the C# `Next` throws there, so the passes skip whole).
    // Re-pinned 2026-11-29: the plant frame-important boot bits
    // (`pipeline::boot_statics`, Main.cs:7380/7633/7660/7675-7687/7710-7711)
    // keep the worldgen plant frames instead of the load-time block reframe,
    // so the stored frame fields (and this tripwire) move by design.
    // Re-pinned 2026-11-30: the Spreading Grass + Planting Trees water gates
    // (underwater surface dirt stays dirt, no underwater tree) move the
    // generated tile stream by design.
    // A1-1 (vanilla RNG model, rework): the pipeline now runs the C#'s OWN
    // Knuth subtractive `UnifiedRandom` for every pass, re-seeded from the raw
    // world seed (`WorldGenerator.cs:499`: `Main.rand = new UnifiedRandom(
    // _seed)` before each pass; `_seed` is the C# `int`, `:388`). This
    // replaces both the old `Rng(seed ^ fnv1a64(name))` name mix and the three
    // shared xorshift streams (`rng`/`drng`/`srng`), and replaces the
    // intermediate xorshift stand-in entirely. Every pass starts the identical
    // seed-keyed C# sequence; the Reset fragments share one Reset stream and
    // FinalCleanup threads one stream. Every generated world changes by design.
    // Old -> new: 3430045981 -> 3613081019 (measured on this branch; the
    // `a == b` determinism half below proves the stream is still a pure
    // function of the seed).
    // b4 A4-1 (2026-12-03): UNCHANGED, but not because the count is zero —
    // `living_tree_count`'s first draw really is 0 and the `Next(2)` rescue
    // gives `count = 1` (`WorldGen.cs:15486-15489`). The single anchor still
    // never grows: on a 512-wide world `plant_living_trees` swaps the inverted
    // beach anchors to `x ∈ [152, 380]`, while the `num = 200` exclusion band
    // (`half = 256`) rejects every `x ∈ (56, 456)` — so `grow_living_tree`,
    // and the new width draws, never run.
    // b-tiles-p1a (2026-12-04): re-pinned. The B1-1 pre-merge block /
    // B1-2 variant-3 / B3 support fixes change the post-generation reframe
    // (`pipeline.rs` calls framing at worldgen end), so both pins moved:
    // SEED42_512 3613081019 -> 3055080160, DEFAULT_WORLD 263777136 ->
    // 2622780948 (measured on integration before the a-seeds merge).
    // a-seeds-p1 (A5-3/A6-6): the generation-time `world.seed` is now the
    // real seed instead of `World::new`'s 0, so every seed-keyed pass (the
    // desert hive `DesertHive.cs:226`, the granite stalactites
    // `GraniteBiome.cs:298`, the final `LiquidCheck` `WorldGen.cs:22480`)
    // runs with the actual seed; the Gems → GravitatingSand order swap
    // (A6-6) also moves the sand. Re-measured on the merged tree:
    // 3055080160 -> 1570385628 (overall 3613081019 -> 1570385628).
    // w2-pipeline-order (2026-12-06, code-only): A6-8 reorders the block to
    // Silt → Shinies → Webs → Underworld (`WorldGen.cs:13143`/`:13182`/
    // `:13607`/`:13645`) and A6-7 moves Wood Tree Walls to immediately after
    // Living Trees. Underworld now runs after Shinies/Webs (its ash wash and
    // hellstone see the ore veins) and the wood-wall sweep runs before the
    // cave-wall retextures — both move every full-size pin BY DESIGN. The
    // A10-6 `start_in_hardmode` stream fix (no classic pin) and the A1-5 remix
    // lava-line override (remix only) are flag-scoped. Re-pin DEFERRED to the
    // gate (no compiler here).
    // w2/w3 pipeline-order + dungeon + liquid rounds (2026-12-06, the
    // c23215919 merge gate): A6-8 reorders Silt → Shinies → Webs → Underworld
    // and A6-7 moves Wood Tree Walls after Living Trees (every full-size world
    // moves BY DESIGN), the dungeon furniture/paintings rounds write the
    // entrance/start row cells, and the c-liquids passes re-settle the cells
    // they touch. Re-measured on this tree (a == b in the same run, and the
    // dedicated `test_two_identical_seeds_generate_identical_worlds` witness is
    // green): 4252023261 -> 1712898788.
    // wave9 re-pin (2026-12-11): the drip kinds 373/374/375/461/709 are now
    // `frame_important` at generation (B19, `Main.cs:9777-9782`), so the 512
    // world's drip cells keep their single-cell (0,0) frame instead of being
    // block-autotiled. Measured on the merged fix2 tree.
    // 2026-12-13 merge-gate re-pin (the dirty audit fix-batch, C#-faithful):
    // the rounds landed on top of the wave9 pin and move every generated
    // world's tile bytes by design. The concrete movers, each re-checked
    // against the decompile: `step_terrain_fill` now replays TerrainPass's
    // whole draw schedule before the water/lava pair (`TerrainPass.cs:63`
    // `num3 *= (double)GenBase._random.Next(90, 110) * 0.005;`, `:214` the
    // `Next(-100, 20)` rock-layer offset, the per-column walk `:88-205`); the
    // Underworld tail now ends with `AddHellHouses()` on the SAME Underworld
    // stream (`WorldGen.cs:13904`, the builder draws `:32460-32478`) instead
    // of a fresh-stream step after `beehives`, so hell-fort bytes and the
    // stream tail move wherever the forts place; the Dunes head now rolls
    // `DungeonCrawler.SetupDungeonGenVarVariables(..., genRand)`
    // (`WorldGen.cs:11553`), so the dungeon layout changes (the 512 world
    // carries a dungeon); and the new `FinalSeedCleanup()` sweep
    // (`WorldGen.cs:679`, the type map `:697-718`, `ResetToType` `:725`)
    // re-seats unsupported falling cells at the pipeline end on every world.
    // The failure was the pin assert ONLY: the `assert_eq!(a, b)` determinism
    // half passed in the same run, and two independent full runs (the
    // 22:35 and 22:55 workspace runs) measured the same value.
    // Old -> new: 2776704658 -> 3439261134.
    // 2026-12-14 test-repair re-pin (final round, measured on this revision):
    // the generator legitimately moved again — the merged round adds the
    // `Smooth World` slot (`pass_smooth_world`, vanilla `:15546`), the
    // `step_evil` cave drow (`step_mud_caves`, the mud-cave pass at
    // `WorldGen.cs:12466`-adjacent slot), the dungeon-side re-seat, the
    // `cattail` / `spikes` decor writes and the other passes from the same
    // batch. Every generated world's tiles move BY DESIGN, so this
    // generator-output tripwire moves with them. Measured by running THIS
    // test on the current tree: the `assert_eq!(a, b)` determinism half
    // passed in the same run and the pin assert failed with the new value
    // only. Old -> new: 3439261134 -> 1011882219. (SUPERSEDED by the
    // 2026-12-23 audit-4 re-pin note at the end of this block: the current
    // pin is 1065938588.)
    // Fix6 re-pin (2026-12-27, measured on the fix6 tree): the audit-wave
    // worldgen fixes (terrain, framing/RNG streams, dungeon entrances,
    // desert/ocean/micro-biome passes, seed/save defaults) move the tiles BY
    // DESIGN; the determinism half held and only the pin moved.
    // Old -> new: 3482888671 -> 3875898281.
    const SEED42_512: u32 = 3577349903;
    // Re-pinned by WORLDGEN-CAVES (task/worldgen-caves): the `Surface Caves`
    // pass (`WorldGen.cs:12162-12270`, groups 1-4) now digs its
    // surface-opening tunnels before `Shinies`, so the default world's
    // tiles move downstream of the carve. Measured on this branch. (The
    // 512 world's pin survives: its single small runner lands in the beach
    // zone the `Beaches` pass re-shapes anyway, and the final bytes match.)
    // Re-pinned by S1-K-2 wave A: the mahogany trees (above) — the new
    // 383/384 tiles and wall-78 interiors move the hash directly, and the
    // downstream tile-dependent passes (the vines on the mud, the slopes,
    // the tree/flora placement) legitimately re-roll around them.
    // Measured on this branch (the synced a23d87e5 base).
    // S1-K-2 wave B (2026-11-19, code-only): `pass_mining_explosives`
    // (`MiningExplosivesBiome.cs:10-83` + `WorldGen.cs:21061-21101`) lands
    // on a fresh `pass_rng("Micro Biomes")` copy — on a DEFAULT-sized world
    // the wired ore traps (the tier-ore veins, the 141/411 pair, the red
    // wires) move this pin BY DESIGN. The re-pin is DEFERRED: no compiler
    // may run on this branch, so the new value cannot be measured; the
    // gate re-pins it. The `fix/vines-destroy-walls` branch (b95bfc60)
    // also moves the worldgen pins (stale-by-design) — both branches re-pin
    // at the gate, sequentially. `SEED42_512` below is UNCHANGED: the
    // explosives block's `Next(380, maxTilesX - 380)` beach band collapses
    // on a 512-wide world (the C# throws; the port's sub-vanilla width
    // guard skips the block), and the 141/411 boot-static bits only matter
    // when those kinds exist.
    // Re-pinned at the merge gate for fix/vines-destroy-walls (see the
    // SEED42_512 note above): vine cells keep their wall fields, so the
    // default world's hash moves too. Old -> new: 143177146 -> 311316399
    // (measured on the merged tree, a == b determinism stayed green).
    // The S1-K-2 wave B re-pin ran sequentially AFTER the vines re-pin at
    // the merge gate: measured on the merged tree (vines + mining
    // explosives + thin ice), a == b determinism stayed green on the
    // failing run and SEED42_512 stayed UNCHANGED (the width-guard proof
    // held). Old -> new: 311316399 -> 3647283075 (gate log
    // TR-LD-gate-k2b.log).
    // S1-P-i33 (2026-11-20, code-only): the wall-framing mask fix
    // (`Framing.WallFrame`'s neighbour test, `Framing.cs:345-376` — an active
    // `TruncatesWalls` tile 54/328/459/748 now joins the mask, and an
    // echo-coated invisible wall drops out) changes the generated
    // `wall_frame` cells wherever glass & co. sit beside a wall. BOTH pins
    // move BY DESIGN; the re-pin is DEFERRED to the merge gate (no compiler
    // on this branch). The `a == b` determinism assertion stays green — the
    // mask is a pure function of the tile/wall state, no RNG draw added.
    // W4-a2 / P0-3 (2026-11-20, code-only): the chest tile-kind audit
    // (`chest_gen::CHEST_KINDS` [21,341] -> [21,467], `TileID.cs:570`) moves
    // NEITHER pin: every worldgen chest placement already writes kind 21
    // (`structures::place_chest`, the C#'s `chestTileType 0 -> 21` default,
    // `WorldGen.cs:35880-35882`) — no site ever placed 341, the fixes touch
    // the load-cull set / test plants / the cave-house exclusion probe
    // (21-only -> BasicChest {21,467}, a no-op while no gen pass writes 467)
    // only. No tile byte and no RNG draw changed; ANALYSIS "Chest tile-kind
    // audit (W4-a2 / P0-3)".
    // W4-c30 (2026-11-21, code-only): the dual-dungeons dither snake
    // (`worldgen/dither_snake.rs`, the `Dual Dungeons Dither Snake` step at
    // the vanilla `:14755` slot) lands behind the `dualDungeons` micro-seed
    // registration gate (`WorldGen.cs:14753`). BOTH classic pins are
    // UNCHANGED by construction: the gate keeps the step out of a classic
    // world entirely — no tiles, no draws, no progress weight — and the
    // pass draws only from its own fresh `pass_rng("Dual Dungeons Dither
    // Snake")` stream, so no existing stream shifts. The dual-world
    // determinism witness (a == b over `world_hash` + the tile grid) is
    // `pipeline.rs`'s
    // `w4_c30_a_dual_dungeons_world_paints_the_snakes_deterministically`
    // (written NOT run — code-only mode; the gate runs it).
    // W4-c32 (2026-11-20, code-only): the dungeon biome style tables land
    // (`worldgen/dungeon_styles.rs` — DungeonGenerationStyles.cs's
    // Snow/Desert/Crimson/Hallow statics + Crystal, GetCurrentDungeonStyle,
    // GetStyleForTile/GetStyleForWall). UNWIRED data tables + pure lookups:
    // no pipeline step consumes them, no RNG draw is added and no tile is
    // written, so BOTH pins are UNCHANGED and the a == b determinism
    // assertions stay green (the S1-K-2 wave B constants-off class). The
    // wiring round (the dual-dungeon list arms + the per-style feature
    // passes) re-pins when it lands.
    // W4-c32-convert (2026-11-21, code-only): the convert-tables family
    // SEAL (research/315, chain 281→315 per registry 150 §9) — tests + docs
    // only (3 table-pin witnesses in
    // dungeon_styles.rs; the BiomeDungeonRoom bodies use
    // DungeonUtils.ChangeTileType NOT WorldGen.Convert, f25's Convert
    // 15/16/18/19 cells stay zero-call-site UNWIRED on f25, g42's
    // Convert(3) closes at four sites). No game-logic change: BOTH pins
    // UNCHANGED, a == b untouched.
    // W4-d109 (code-only): the `.trwld` v18 variants persistence leaves this
    // pin UNCHANGED for the same reason as SEED42_512 above — `generate()`
    // never frames and `variants` is unhashed. The i33 deferred re-pin stands.
    // W4-f25 (code-only): the `Settle Liquids` pass (see SEED42_512 above)
    // settles the default world's lakes/ocean water and retypes the
    // below-water-line falls to lava, so this pin moves BY DESIGN too —
    // deferred to the gate with the SEED42_512 note. No RNG draw added.
    // W4-f25 helper round (2026-11-21, code-only): the missing-WorldGen-helper
    // ports (`spread::tile_is_exposed_to_air` etc., the `12g-f25-worldgen-
    // helpers.md` ledger C1-C8) are UNWIRED — no executed step calls them,
    // so BOTH pins are untouched by that round (the g39 H1-H15 precedent).
    // The CLOSEOUT's ConvertSkyIslands is gen-time but anniversary-only (see
    // the DEFAULT_WORLD note) — this pin is untouched by it too.
    // W4-f25 WIRING phase (code-only): the C3/C4 spray cells land at the
    // Clentaminator/holy-water/SpreadGrass consumers, the C7 tree conversion
    // at `try_kill_invalid_tree_above`, the C8 moss colour pick at
    // `edit/kill.rs::check_long_moss` — all RUNTIME seams (no executed
    // worldgen step calls them), so both pins stay unchanged. The 184 boot
    // static is a `frame_important` flag, not a hashed tile field. C5 stays
    // unwired (d103 P8 owns the hardUpdateWorld chlorophyte arms).
    // W4-f25 CLOSEOUT (2026-11-21, code-only): ConvertSkyIslands lands at the
    // FinishTenthAnniversaryWorld call (`finish_seeds.rs::convert_sky_islands`)
    // — a GEN-TIME seam, but the anniversary pass only runs on the
    // tenthAnniversary seed; neither pinned world (SEED42_512 / DEFAULT_WORLD)
    // sets it, so both pins stay unchanged. The solution-spray rows
    // (146-149/1015-1017) and the Convert 15/16/18/19 dungeon-biome cells are
    // runtime / unwired respectively — no executed classic step calls them.
    // W4-f25 g46 LIQUID-UNION (2026-11-21, code-only): the SettleWaterAt
    // dungeon re-type now reads the ORIGIN cell's wall (Liquid.cs:152/:188 —
    // the pre-fix copy read the landing cell's, a real deviation research/70
    // step 6 flagged). This moves the gen output wherever an origin/landing
    // wall pair differs inside the potential bounds — BOTH pins are already
    // stale-by-design from the Settle Liquids landing; the RE-DERIVE at the
    // g46-union gate covers this fix too (the union's real DelWater drain +
    // swap-remove buffer move them further). The gen-side edit_kills drain
    // choice is DISCARD (no worldgen loot side channel, the C# gen-time
    // noItem gate :63546-63549) — recorded in 12g per 70's witness table.
    // The f25e/g42e seal rounds are comment/witness-only — no pin effect.
    // W4-g42 (2026-11-21, code-only): the glowing-mushroom biome lane moves
    // this pin BY DESIGN (see SEED42_512 above) — the default 4200-wide
    // world runs 6 clusters, the verbatim ShroomPatch + the plants-pass
    // giant trees change every mushroom patch's tiles, and the
    // `DoSurfaceIsMushrooms` seed arm (flag-gated, classic draws nothing)
    // leaves the classic world's stream untouched. The re-pin is DEFERRED
    // to the merge gate; the `a == b` determinism half stays untouched.
    // W4-c31 (2026-11-21, code-only): the faithful hive rewrite (see the
    // SEED42_512 note above) moves this pin too — the tunnel-carved hives,
    // the honey-fall cubes/dents, the larva stands and the 231 Place3x3
    // frames replace the dome's tiles, and the srng schedule shift
    // re-rolls every downstream pass. Stale-by-design; the gate re-pins
    // it sequentially after the S1-P-i33 mask re-pin. `a == b` stays green.
    // W4-c31 jungle residuals (2026-11-21, code-only): the faithful
    // `JungleShrines` rewrite (see the SEED42_512 note above) moves this pin
    // too — on a DEFAULT-sized world the shrine y band is live, so the
    // faithful huts (the `jungleHut` material shells, the carved interiors,
    // the torches, the mud pillars, the roof rows) replace the shape-level
    // boxes, and the `srng` schedule shift re-rolls every downstream pass.
    // Stale-by-design; the gate re-pins. `a == b` stays green.
    // W4-g44 (2026-11-21, code-only): the verbatim island passes move this
    // pin BY DESIGN on every default-sized world — the discs relocate (the
    // count 3+1 vs the old 4, the column-scan y-band + the surfaceLow
    // clamp), the lakes re-cadence to the tail, and the houses retype
    // planks-9 → sunplate-202 with the disc-wall-82 interiors, the door,
    // the windows and the furniture. The re-pin is DEFERRED to the merge
    // gate (no compiler on this branch); `a == b` stays green (the
    // `pass_rng("Floating Islands")` / `("Floating Island Houses")` slots
    // are seed-keyed, no new entropy).
    // W4-g43 (2026-11-21, code-only): the temple residuals round (see the
    // SEED42_512 note above) moves this pin too — the DEFAULT-sized world
    // carries a full temple, so the painting frames, the SquareTileFrame
    // tails and the trap draw-order shift all land here. Re-pin DEFERRED to
    // the merge gate; a == b stays green (the changes are deterministic).
    // W4-g41 (2026-11-21, code-only): the spider-cave egg-sac validator
    // (`spider_gem_moss.rs::check_stalactite`, `WorldGen.cs:38996-39175`)
    // pops unsupported sacs and restyles mismatched ones (the chain's
    // `Next(3)*18` draw, `:38665`), the missing stalactite arms place new
    // tiles, the pile boulder-seat veto removes piles, and the
    // `frame_important[165]` boot static keeps the stored frames through the
    // framer — so classic worlds change BY DESIGN. BOTH pins move; the
    // re-pin is DEFERRED to the merge gate (no compiler on this branch, the
    // S1-K-2 wave B precedent). The `a == b` determinism witnesses are
    // written NOT run. Census: `docs/research/93-spider-cave-census.md`.
    // W4-g41 follow-up (2026-11-21, code-only): the NOT-THE-BEES host
    // (`not_the_bees.rs`, `WorldGen.cs:25107-25360` + `:25388-25797`) lands at
    // `step_seed_finish`'s C# slot (`:22435-22439`) and WIRES the egg-sac
    // task's `spider_wall_remover` at the two FTW+NTB search loops
    // (`:25409-25434`). BOTH functions are flag-gated on NOT_THE_BEES (and
    // skyblock), so a classic world never enters them and draws nothing —
    // the two pins are UNCHANGED by this task (the egg-sac re-pin deferral
    // above stands as-is). The host's draws ride fresh `pass_rng("NotTheBees")`
    // / `pass_rng("FinishNotTheBees")` streams; the `a == b` determinism
    // witnesses (incl. a full-pipeline NTB+FTW world) are written NOT run.
    // Census: `docs/research/94-not-the-bees-host-census.md`.
    // W4-g41 finish gaps (2026-11-21, code-only): the FinishNoTraps +
    // FinishRemixWorld hosts (`finish_no_traps.rs` / `finish_remix.rs`,
    // `WorldGen.cs:25986-26224` / `:26350-26770`) are flag-gated on
    // NO_TRAPS / REMIX - a classic DEFAULT world never enters them and
    // draws nothing, so this pin is UNCHANGED by the two hosts (the
    // egg-sac re-pin deferral above stands as-is). d107 co-lane claim
    // check: the remix host was explicitly deferred by d107's pushed
    // ANALYSIS, the no-traps claims are micro-seed side only - both
    // hosts unclaimed/taken. The a == b witnesses (full-pipeline
    // NO_TRAPS and REMIX worlds) are written NOT run. Census:
    // `docs/research/95-finish-no-traps-remix-census.md`.
    // W4-g40 (2026-11-21, code-only): the marble/granite residual port
    // (`biomes.rs::pass_marble/pass_granite` — the seven SlabStates +
    // SmoothSlope masks, ResetToType, the corrected Sets.Ore literal, the
    // PlaceTight Next(4) arms and the Tile.SmoothSlope cascade on the Marble
    // stream; ShouldUseLava on GenVars.lavaLine, the resistance<0.01 clear
    // arm, the SolidTile cleanup census and the FastRandom PlaceDecorations
    // on the Granite side) moves DEFAULT_WORLD BY DESIGN — every marble and
    // granite chamber changes shape/walls/decor, and the new PlaceTight
    // draws shift the Marble pass's own stream tail (isolated — no other
    // pass's ledger moves). The re-pin is DEFERRED to the merge gate (no
    // compiler on this branch); `a == b` stays green (the witnesses in
    // `biomes.rs` pin the per-function ledgers and the end-to-end replay).
    // SEED42_512: the marble/granite Count draws truncate to 0 on a 512-wide
    // world (WorldArea 512*512/5040000 → (4*x) as int = 0; WorldWidth
    // 512/4200 → 0), so both passes place nothing there — unchanged by the
    // residual itself. The P0 stalactite-table additions (the hive RISING
    // arm, `WorldGen.cs:38543-38552`, previously missing) can move the pin
    // if a spider-cave hive seat exists on the 512 world; unmeasurable
    // code-only, so the gate re-pins or confirms it.
    // W4-g40 entrance residual (2026-11-21, code-only, research 222 —
    // renumbered from 94 per the d54 research/150 registry): the
    // four underground-desert entrances now run the faithful Blotches
    // draws + SetTile/ClearTile/Smooth chains (`desert_entrances.rs`), and
    // the entrance gate reads the JSON 0.5 with the anniversary/extraLiquid
    // halves (`DesertBiome.cs:23`). BOTH pins may move BY DESIGN: the 512
    // world's desert band is 36 tiles wide and its entrance fraction can
    // fire (the Blotches ledger then shifts the Full Desert stream tail —
    // isolated, no other pass's stream moves); the default world's
    // entrances change shape/walls wherever the roll fires. The re-pin is
    // DEFERRED to the merge gate (no compiler on this branch); `a == b`
    // stays green (the `desert_entrances.rs` witnesses pin the Blotches
    // ledger replay + the per-kind end-to-end replay, `desert.rs` pins the
    // anniversary stream separation).
    // W4-g40 hive-smooth slice (2026-11-21, code-only, research 248 - renumbered 246-248 at merge): the
    // DesertHive PostPlacementEffect.Smooth map + the post-carve
    // Tile.SmoothSlope(applyToNeighbors:false) walk (DesertHive.cs:210-221)
    // land on the biomes::tile_smooth_slope_one seam. RNG-FREE (no Rng or
    // FastRandom draw added or moved — the carve's ledgers are untouched),
    // but the hive's shell edges gain slope/half-brick states, so
    // DEFAULT_WORLD moves BY DESIGN wherever the hive fires; SEED42_512
    // moves iff its desert band seats a hive. Re-pin DEFERRED to the merge
    // gate; a==b kept (the three desert.rs hive-smooth witnesses pin the
    // map's arm-exactness, the slope delta and the RNG-neutral replay).
    // W4-d103 pass 19 (code-only): the Oasis basins (the water carve, the
    // sand rim, the bridge speckle) plus the awakened cacti-pass oasis
    // block (palms/sea oats/oasis plants over each basin) move this pin BY
    // DESIGN on the 4200-wide default world. The re-pin is DEFERRED to the
    // merge gate (no compiler on this branch); a == b stays green — the
    // pass draws only its own fresh stream.
    // W4-d103 pass 20 (code-only): the Waterfalls half-brick sweeps (the
    // liquid-edge pounds + the half-brick shore arms, the `tileSolid[191]`
    // window over the living wood) move this pin BY DESIGN on the
    // 4200-wide default world — the lake/ocean/cave liquid edges qualify.
    // The re-pin is DEFERRED to the merge gate (no compiler on this
    // branch); a == b stays green — the pass draws only its own fresh
    // stream, and the half-brick flag rides the existing tile hash mix.
    // W4-d103 pass 21 (code-only): the Wall Variety pocket retexture (the
    // 196-215 unsafe-wall families over the drained >50-cell cave pockets,
    // `(int)(300 * 4200*1200/5040000)` = 300 placements on the default
    // world) moves this pin BY DESIGN — the cave fields qualify. The
    // re-pin is DEFERRED to the merge gate (no compiler on this branch);
    // a == b stays green — the pass draws only its own fresh stream, and
    // the wall field rides the hash mix.
    // W4-d103 pass 22 (code-only): the Life Crystals pass (100 heart
    // crystals on the 4200x1200 default, the 2×2 tile-12 writes with their
    // 18 px frames + the flattened supports) moves this pin BY DESIGN.
    // The re-pin is DEFERRED to the merge gate (no compiler on this
    // branch); a == b stays green — the pass draws only its own fresh
    // stream.
    // W4-d103 pass 23 (code-only): the Statues pass (146 statues on the
    // 4200-wide default, the 3×2 tile-105/349 writes + the four wired
    // pressure-plate traps) moves this pin BY DESIGN. The re-pin is
    // DEFERRED to the merge gate (no compiler on this branch); a == b
    // stays green — the pass draws only its own fresh stream (the wires
    // are a side table, not hashed).
    // W4-d103 pass 24 (code-only): the Surface Chests pass (21 chests on
    // the 4200-wide default, the AddBuriedChest core's 2×2 tile-21 writes
    // + the living-tree style-12 arm) moves this pin BY DESIGN. The re-pin
    // is DEFERRED to the merge gate (no compiler on this branch); a == b
    // stays green — the pass draws only its own fresh stream.
    // W4-d103 pass 25 (code-only): the Water Chests pass (the ocean-cave
    // treasure anchors + 18 scatter chests on the 4200-wide default, the
    // style-17 water chests through the AddBuriedChest core) moves this
    // pin BY DESIGN. The re-pin is DEFERRED to the merge gate (no compiler
    // on this branch); a == b stays green — the pass draws only its own
    // fresh stream.
    // W4-d103 pass 26 (code-only): the Cave Walls pass (168 pocket
    // retextures + 84 jungle-wall conversions on the 4200-wide default,
    // the Spread.Wall/Wall2 floods) moves this pin BY DESIGN. The re-pin
    // is DEFERRED to the merge gate (no compiler on this branch); a == b
    // stays green — the pass draws only its own fresh stream.
    // W4-d103 pass 27 (code-only): the Floating Island Houses pass (the
    // faithful sunplate-202 houses over the island ledger — the door, the
    // skyware chest, the fountain, the table/chairs, the banners) replaces
    // the islands pass's inline shape-level plank box, moving this pin BY
    // DESIGN on the 4200-wide default. The re-pin is DEFERRED to the merge
    // gate (no compiler on this branch); a == b stays green — the pass
    // draws only its own fresh stream.
    // W4-d103 tail P2/P3/P4 (2026-11-21, code-only): the hardmode transform
    // (`initializeHardMode` head + remix band + the verbatim GERunner) is a
    // POST-pipeline runtime function — no executed step calls it on a
    // classic world, so this pin is UNCHANGED by the rewrite. The
    // `start_in_hardmode` micro-seed world changes by design (it has no
    // pin). `World.dungeon_x/y` became owned state (the dungeon step
    // publishes the anchor); neither field is hashed. a == b stays.
    // W4-d103 tail P8/P11/P13 (2026-11-21, code-only): hardUpdateWorld +
    // its gates are RUNTIME-only (the fixed-step growth tick) — no
    // executed pipeline step calls them, classic or seeded. This pin is
    // UNCHANGED. a == b stays.
    // W4-d103 tail P9 (2026-11-21, code-only): the underground moss arm is
    // RUNTIME-only (the growth tick). This pin is UNCHANGED. a == b stays.
    // W4-d106 R1 (code-only): the Grass Wall pass (see SEED42_512 above) —
    // expected UNCHANGED for the same wall-0-grass-top reason on the
    // 4200-wide default world; any grass-with-wall seed cell would move it
    // BY DESIGN. Re-pin DEFERRED to the merge gate; a == b stays green
    // (the pass draws only its own fresh stream).
    // W4-d106 R2 (code-only): `Settle Liquids Again` (see SEED42_512 above)
    // — the settle engine re-types/drops/merges liquid cells across the
    // lake, ocean shelves and lava puddles, so this pin moves BY DESIGN.
    // No RNG draw is added (the engine is deterministic over tile state),
    // so a == b stays green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R3 (code-only): `Tile Cleanup` (see SEED42_512 above) — the
    // slope clear / drip placement / object normalisation move this pin BY
    // DESIGN on the fresh `pass_rng("Tile Cleanup")` stream; a == b stays
    // green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R4 (code-only): `Stalac` (see SEED42_512 above) — the gem
    // trees + speleothems move this pin BY DESIGN on the fresh
    // `pass_unified() (Stalac)` stream; a == b stays green. Re-pin DEFERRED
    // to the merge gate.
    // W4-d106 R5 (code-only): `Remove Broken Traps` (see SEED42_512 above)
    // — the broken-circuit strip moves this pin BY DESIGN (no RNG draw);
    // a == b stays green. Re-pin DEFERRED to the merge gate.
    // W4-d106 R6 (code-only): `Final Cleanup` (see SEED42_512 above) — the
    // wall-hole fill, the sand fall columns, the boulder/liquid/painting
    // sweeps, the poo scatter and the final LiquidCheck merge sweep move
    // this pin BY DESIGN on the fresh `pass_rng("Final Cleanup")` stream;
    // a == b stays green. Re-pin DEFERRED to the merge gate.
    // W4-g36 A1 (code-only): the Shimmer pass (see SEED42_512 above) carves
    // the aether biome on every DEFAULT-sized world — the stone shell, the
    // shimmer pool, the gem trees and the two openings move this pin BY
    // DESIGN; the re-pin is deferred to the gate. The pass draws only its
    // own `pass_rng("Shimmer")` stream, so no other step's ledger shifts.
    // W4-g36 A2 (code-only): the Clean Up Dirt pass (see SEED42_512 above)
    // strips the exposed surface dirt walls on every world — this pin
    // moves BY DESIGN too; deferred. Own `pass_rng("Clean Up Dirt")`
    // stream; the `a == b` halves stay untouched.
    // W4-g36 A3 (code-only): the Dirt Rock Wall Runner pass (see
    // SEED42_512 above) — the wall 2 → 59 conversions move this pin BY
    // DESIGN; deferred. Own `pass_rng("Dirt Rock Wall Runner")` stream.
    // W4-g36 A4 (code-only): the Wood Tree Walls pass (see SEED42_512
    // above) — the wall-244 fill moves this pin BY DESIGN; deferred.
    // RNG-free; the `a == b` halves stay untouched.
    // W4-g36 A6 (code-only): the Wall Variety pass (see SEED42_512 above)
    // — the cave-wall fill moves this pin BY DESIGN; deferred. Own
    // `pass_rng("Wall Variety")` stream; the shimmer-safety re-roll reads
    // the A1 centre (a cross-pass GenVars read, no shared-stream draw).
    // W4-g36 A7 (code-only): the Life Crystals pass (see SEED42_512 above)
    // — the 2×2 hearts (and the errorWorld/noSurface mana stars) move this
    // pin BY DESIGN; deferred. Own `pass_rng("Life Crystals")` stream.
    // W4-g36 gap-fill: the ShimmerCleanUp arm
    // (`WorldGen.cs:35109-35216`, `shimmer.rs::shimmer_clean_up`) — the Final
    // Cleanup pass's `:22670` shimmer tail, deferred back to g36 by g37's
    // Final Cleanup port (`4ced188f9`). COMPOSED: `pipeline.rs` calls
    // `shimmer::shimmer_clean_up` from `step_seed_finish` at the vanilla
    // `:22670` slot (after the tenth-anniversary paint tail, before the
    // `LiquidCheck` merge sweep) on the shared `pass_rng("Final Cleanup")`
    // stream, so it moves the pins BY DESIGN (the inner-disc cleanse, the
    // outer-ellipse wall clear + Convert-0, the pool refill, the anniversary
    // Shimmerator flood, the tree-under-shimmer kill) — deferred to the gate.
    // Own draws ride the caller's `pass_rng("Final Cleanup")` stream (the two
    // NextDouble jitter rolls per outer-sweep cell); a == b untouched (the
    // W:7 witnesses replay it).
    // W4-g37 B1 (code-only): the Statues pass (see SEED42_512 above) places
    // its 73-style cycle on the default 4200-wide world — the statue bodies,
    // the four trap plates and their red wires move this pin BY DESIGN;
    // deferred to the gate.
    // W4-g37 B2 (code-only): the Surface Chests pass (see SEED42_512 above)
    // places its ~21 surface chests + the AddBuriedChest floor scans on the
    // default world — this pin moves BY DESIGN; deferred to the gate.
    // W4-g37 B3 (code-only): the Water Chests pass (see SEED42_512 above) —
    // the treasure + scatter chests move this pin BY DESIGN; deferred.
    // W4-g37 B4 (code-only): the Cave Walls pass (see SEED42_512 above) — the
    // wall fills move this pin BY DESIGN; deferred.
    // W4-g37 B5 (code-only): the Floating Island Houses pass (see SEED42_512
    // above) — the island houses move this pin BY DESIGN; deferred.
    // W4-g37 B6 (code-only): the Quick Cleanup pass (see SEED42_512 above) —
    // the cleanup sweep moves this pin BY DESIGN; deferred.
    // W4-g37 B7 (code-only): the Hellforge pass (see SEED42_512 above) — the
    // hellforges move this pin BY DESIGN; deferred.
    // W4-g37 B8 (code-only): the Spreading Grass pass (see SEED42_512 above) —
    // the surface conversion moves this pin BY DESIGN; deferred.
    // W4-g37 B9 (code-only): the Surface Ore and Stone pass (see SEED42_512
    // above) — the ore veins + stone blobs move this pin BY DESIGN; deferred.
    // W4-g37 gap-fill (code-only): the Final Cleanup pass
    // (`WorldGen.cs:22141-22490`, `final_cleanup.rs::pass_final_cleanup`)
    // lands after `water plants` — the wall-hole fill, the falling-sand
    // hardening, the boulder re-seats, the dungeon-wall liquid resets and the
    // 668 dirt throws move this pin BY DESIGN; deferred to the gate. The
    // dirt-throw scatter's `Next(50, maxX-50)` band collapses on the 512
    // world (the sub-vanilla guard skips it), but the sweep arms still run
    // there — SEED42_512 moves too, deferred. a == b untouched (the scatter
    // rides its own `pass_rng("Final Cleanup")` stream).
    // W4-g38 C2 (2026-11-21, code-only): the Traps pass (see SEED42_512
    // above) — on the 4200-wide default world the `width * 0.05` = 210
    // trap attempts place dart/boulder/explosive/geyser traps on the cave
    // floors (the 135 plates, 137 darts, 138-family boulders, 141
    // explosives, 443 geysers + the red wires), and the `width * 0.003` =
    // 13 sand-trap attempts carve the underground-desert chambers — this
    // pin moves BY DESIGN. The pass draws only its own fresh stream; the
    // downstream tile-dependent passes legitimately re-roll around the
    // new traps. Re-pin DEFERRED to the merge gate; a == b stays green.
    // W4-g38 C3 (2026-11-21, code-only): the Piles pass (see SEED42_512
    // above) — on the 4200-wide default world the seven ladders (0.06w cave
    // piles, 0.01w hell piles, 0.03w + 0.0035w surface/house 3×2 piles,
    // 0.6w + 0.02w + 0.15w small-pile scatters) place the 185/186/187 piles
    // across the surface and caves — this pin moves BY DESIGN. The pass
    // draws only its own fresh stream. Re-pin DEFERRED to the merge gate;
    // a == b stays green.
    // W4-g38 C4 (2026-11-21, code-only): the Spawn Point pass (see
    // SEED42_512 above) — on the classic default world the pass writes only
    // the spawn coordinates, no tiles, so this pin is EXPECTED UNCHANGED
    // (the world hash covers tile fields only; the spawn is not hashed).
    // The compact height-map anchor the world tail used retired into the
    // faithful pass. a == b stays green (own fresh stream).
    // W4-g38 C5 (2026-11-21, code-only): the Guide pass (see SEED42_512
    // above) — the roster + flags are not hashed and the pass draws
    // nothing, so this pin is EXPECTED UNCHANGED. a == b stays green.
    // W4-g38 C6 (2026-11-21, code-only): the Sunflowers pass (see
    // SEED42_512 above) — on the 4200-wide default world the `width *
    // 0.002` = 9 span attempts plant the 2×4 tile-27 sunflowers on the
    // surface grass — this pin moves BY DESIGN. The pass draws only its
    // own fresh stream. Re-pin DEFERRED to the merge gate; a == b stays
    // green.
    // W4-g38 C7 (2026-11-21, code-only): the Herbs pass (see SEED42_512
    // above) — on the 4200-wide default world the `width * 1.7` = 7140
    // PlantAlch attempts plant the stage-0 tile-82 herbs on the grass /
    // mud / jungle / sand / ash / snow soils (the deep + surface + full
    // y ladders, the ±15 count box) — this pin moves BY DESIGN. The pass
    // draws only its own fresh stream. Re-pin DEFERRED to the merge gate;
    // a == b stays green.
    // W4-g38 C8 (2026-11-21, code-only): the Dye Plants pass (see
    // SEED42_512 above) — on the 4200-wide default world the 4200 plantDye
    // attempts plant the tile-227 dye family (styles 0-7), the maturity
    // sweep advances the herb stages (82 → 83 → 84 + the deep-mud plants),
    // and the budget loops place the 2 glow tulips (656) + the 6 chillet
    // eggs (752) — this pin moves BY DESIGN. The pass draws only its own
    // fresh stream. Re-pin DEFERRED to the merge gate; a == b stays green.
    // W4-c33 pass 2 (2026-11-20, code-only): the faithful `Pyramids`
    // rewrite (`WorldGen.cs:15360-15460` + `Pyramid` `:27669-27971`) —
    // the anchor loop over `GenVars.PyrX/PyrY/numPyr` (the Dunes/Ocean
    // Sand producers), the 151 sandstone-brick hull with the wall-34
    // sweep, the entrance shaft, the zig-zag tunnel with the chamber
    // (the Pharaoh chest via the shared `AddBuriedChest` half, the 185
    // piles, the four 91 banners, the 28 pot row) and the post-chamber
    // surface tunnel — on its own `pass_rng("Pyramids")` stream, moved
    // to the vanilla slot after `ocean caves`. The pyramid tiles/walls
    // move directly, the srng tail shifts, and the downstream
    // tile-dependent passes re-roll around the new hulls. Stale-by-
    // design; the re-pin is DEFERRED to the merge gate (no compiler on
    // this branch). The a == b determinism halves stay untouched.
    // W4-c33 pass 3 (2026-11-21, code-only; MERGE KEEP-ONE matrix-88 §2.9:
    // d103's water_chests.rs owns the pass — the c33 copy dropped, the
    // slot note stands): `UnderwaterChests` / "Water
    // Chests" (`WorldGen.cs:17245-17355`) lands — the ocean-cave treasure
    // loop (the NextFromList main, the widening jitter box, the liquid>250
    // gate) + the 9·width/4200 scatter (the Next(10) 863 override, the
    // 186/4404/277/187 cycle, the two 10000-cap water hunts, the beach-band
    // trySlope) through the shared `AddBuriedChest` half (style 17), on its
    // own `pass_rng("Water Chests")` stream at the vanilla slot after
    // `chests`. The style-17 chests + the flattened floor slopes move the
    // water cells directly; the flag5 loot pair (4425/4460) joins the
    // stocking hook. Stale-by-design; the re-pin is DEFERRED to the merge
    // gate. The a == b halves stay untouched.
    // W4-c33 pass 4 (2026-11-21, code-only): the lily/cattail/bamboo arms
    // of `LilypadsCattailsBambooAndSeaweed` (`WorldGen.cs:21988-22017` +
    // `PlaceLilyPad` `:59086-59200`, `PlaceCatTail` `:58629-58742`,
    // `GrowCatTail` `:58974-59084`, `PlaceBamboo` `:58391-58445`) join
    // `ocean.rs::water_plants` ahead of the seaweed walk — the d103
    // deferral closes, the deferred draws join the same stream in vanilla
    // order, the 518/519/571 plants grow on the surface waters (the 571
    // frame-important boot bit lands). Stale-by-design; the re-pin is
    // DEFERRED to the merge gate. The a == b halves stay untouched.
    // W4-d101 pass 1 (code-only): the Sand Patches blobs (54 on a 4200-wide
    // world) retype the surface-to-rock band, so this pin moves BY DESIGN
    // too — deferred to the gate with the SEED42_512 note above.
    // W4-d101 pass 2 (code-only): Mount Caves raises 4 dirt mountains on a
    // 4200-wide world (`Mountinater`, the climbing circle) — this pin moves
    // BY DESIGN too; deferred to the gate.
    // W4-d101 pass 3 (code-only): the Dirt Wall Backgrounds sweep moves the
    // surface-band wall fields — deferred to the gate.
    // W4-d101 pass 4 (code-only): the Clay bands (100 + 252 + 100 blobs on
    // the default size) + the tidy sweep — deferred to the gate.
    // W4-d101 pass 5 (code-only): Small Holes' 7560 paired diggers carve
    // the underground — deferred to the gate.
    // W4-d101 pass 6 (code-only): Dirt Layer Caves' 151 long worms —
    // deferred to the gate.
    // W4-d101 pass 7 (code-only): Rock Layer Caves' 655 deep worms —
    // deferred to the gate.
    // W4-d101 pass 8 (code-only): the Generate Ice Biome walk retypes the
    // snow band's dirt/stone/clay/sand into 147/161 (+ wall 40) — a large
    // deliberate move; deferred to the gate.
    // W4-d101 pass 9: the marble/granite row split is RNG-neutral (above).
    // W4-d102 pass 1 (code-only): the Silt pass (see SEED42_512 above)
    // retypes stone to silt 123 across the rock layer on every world —
    // this pin moves BY DESIGN too; deferred to the merge gate.
    // W4-d102 pass 2 (code-only): the Webs pass (see SEED42_512 above) —
    // the cobweb 51 tiles move this pin BY DESIGN; deferred to the gate.
    // W4-d102 pass 3 (code-only): the Slush sweep (see SEED42_512 above)
    // is a no-op on the empty snow rect — UNCHANGED by this pass alone.
    // W4-d102 pass 4 (code-only): the Mountain Caves openings (see
    // SEED42_512 above) are a no-op while numMCaves == 0 — UNCHANGED by
    // this pass alone.
    // W4-d102 pass 5 (code-only): the Gems pass (see SEED42_512 above) —
    // the gem veins + sand slide move this pin BY DESIGN; deferred.
    // W4-d102 pass 6 (code-only): the Shimmer pass (see SEED42_512 above)
    // carves the shimmer pool + stone shell on every full-size world (the
    // 4200-wide default qualifies; only the sub-vanilla widths skip) —
    // this pin moves BY DESIGN; deferred to the gate.
    // W4-d102 pass 7 (code-only): the Clean Up Dirt pass (see SEED42_512
    // above) scrubs the surface dirt-wall band on every world — this pin
    // moves BY DESIGN; deferred to the gate.
    // W4-d102 pass 8 (code-only): the Dirt Rock Wall Runner pass (see
    // SEED42_512 above) retypes the wall-2 blobs to 59 — this pin moves
    // BY DESIGN; deferred to the gate.
    // W4-d102 pass 9 (code-only): the Wood Tree Walls sweep (see
    // SEED42_512 above) walls the living-tree interiors on the full-size
    // worlds — this pin moves BY DESIGN; deferred to the gate.
    // W4-d104 pass 28 (2026-11-20, code-only): the faithful `Floating
    // Island Houses` pass (above) moves this pin BY DESIGN — the default
    // 4200-wide world's 3-4 islands swap their plank-box houses for the
    // sunplate shells/interiors/furniture, and the house draws move off
    // the shared `drng` (the islands pass was its last consumer, so no
    // other step's ledger shifts). The re-pin is DEFERRED to the merge
    // gate (no compiler on this branch); the a == b determinism halves
    // stay untouched.
    // W4-d104 pass 29 (2026-11-21, code-only): the `Quick Cleanup` sweep
    // (above) moves this pin BY DESIGN — the slope/half-brick clears and
    // the wall retypes fire across the default world, and the beach sand
    // drip draws on the pass's own stream. Re-pin DEFERRED to the merge
    // gate; the a == b halves stay untouched.
    // W4-d104 pass 30 (2026-11-21, code-only): the `Hellforge` pass
    // (above) moves this pin BY DESIGN — the default world's 21 forge
    // retries place 77 forges in the hell houses. Re-pin DEFERRED to the
    // merge gate; the a == b halves stay untouched.
    // W4-d104 pass 30 graft (2026-11-21, code-only, research/86 §6.2):
    // the full PlaceTile-77 route (above) replaces the bare Place3x2 —
    // draw-schedule unchanged, tile bytes may move on residue seats /
    // refused-placement resets. Folds into the SAME deferred re-pin;
    // the a == b halves stay untouched.
    // W4-d104 pass 31 (2026-11-21, code-only): the `Spreading Grass`
    // classic arm (above) moves this pin BY DESIGN — the surface retypes
    // and the first-surface grass land across the default world. No RNG
    // draw; re-pin DEFERRED to the merge gate; the a == b halves stay
    // untouched.
    // W4-d104 pass 31 fix (2026-11-21, code-only, research/86 §6.1): the
    // repeat:true flip (above) fires the 3×3 recursion — more surface
    // cells grass, still zero draws. Folds into the SAME deferred
    // re-pin; the a == b halves stay untouched.
    // W4-d104 pass 32 (2026-11-21, code-only): the `Surface Ore and
    // Stone` pass (above) moves this pin BY DESIGN — the default world's
    // ore veins + stone blobs land on the surface band. Re-pin DEFERRED
    // to the merge gate; the a == b halves stay untouched.
    // W4-d104 pass 33 (2026-11-21, code-only): the `Place Fallen Log`
    // pass (above) moves this pin BY DESIGN — the default world's 1-3
    // fallen logs (488) land on the grass surface. Re-pin DEFERRED to
    // the merge gate; the a == b halves stay untouched.
    // W4-d104 pass 34 (2026-11-21, code-only): the `Traps` pass (above)
    // moves this pin BY DESIGN — the default world's ~210 traps + ~12
    // sand traps land underground. Re-pin DEFERRED to the merge gate;
    // the a == b halves stay untouched.
    // W4-d104 pass 35 (2026-11-21, code-only): the `Piles` pass (above)
    // moves this pin BY DESIGN — the default world's ~2500 pile decor
    // cells land across the seven scatters. Re-pin DEFERRED to the merge
    // gate; the a == b halves stay untouched.
    // W4-d104 pass 36 (2026-11-21, code-only): the `Spawn Point` pass
    // (above) leaves this pin UNCHANGED — the spawn fields are not
    // hashed and the search draws on its own stream. The a == b halves
    // stay untouched.
    // W4-c29 (2026-11-21, code-only): the dead-man's-chest block
    // (`DeadMansChestBiome.cs:10-625` + `WorldGen.cs:20916-20938`) draws
    // only the DeadManChests config roll on the no-hook path (empty
    // `world.chests` → no candidates → no tile writes), on its own fresh
    // `pass_rng("Micro Biomes")` copy — this pin is UNCHANGED by W4-c29.
    // The stocked tr-app path traps gold chests by design (the 467
    // retype, the 137/138/141 traps, the red wires); that moves the
    // APP-side world, not this tr-core pin. The S1-P-i33 deferral above
    // still stands; the gate re-pins sequentially.
    // W4-c29 gem-moss fidelity (2026-11-21, code-only): the gem/moss
    // fidelity fixes (the `Spread.Gem` duplicate-visit redraw, the 178
    // anchor gate + `Next(3)*18` frame-row draw, the `neonMossBiome`
    // clamp/step/loop fixes, the moss arm A reject ledger + dungeon
    // exclusion, the arm F live column-major `Main.tileMoss` sweep) change
    // the gem-cave and moss-pass tiles and draw counts on the DEFAULT
    // 4200x1200 world — arm A places `4200/2100 = 2` neon biomes and the
    // gem/moss cave passes find pockets, so this pin moves BY DESIGN. The
    // re-pin is DEFERRED to the merge gate (no compiler on this branch);
    // the `a == b` determinism halves stay green. The 178/184
    // frame-important boot bits (`Main.cs:7413-7414`) keep the stored gem
    // frames through the load-time framer.
    // W4-g72 lane 3 (2026-11-21, code-only): the cave block lands in the
    // world tail ahead of the moon roll (see SEED42_512 above). The DEFAULT
    // world (4200 wide) takes ARM A: 1 band draw + 2 style draws + the
    // style[1] rejection loop + the ice/hell/jungle tail — the shared-rng
    // tail advances by 6+ draws before the moon `Next(9)`. No tile-writing
    // step draws after the tail (the seed-finish steps ride `pass_rng`), so
    // the tile hash is expected UNCHANGED here too; if the gate measures a
    // shift, re-pin (stale-by-design, after the S1-P-i33 mask fix re-pin).
    // `a == b` stays green (both runs draw identically).
    // W4-d108 (M5-SEED temple branches, code-only): UNCHANGED for the same
    // reason as SEED42_512 above — every new arm sits behind a seed flag
    // the default world does not carry (the room-count multipliers, the
    // drunk spike rows, the remix search/fallback; `a == b` stays the
    // guard). The pre-existing S1-P-i33 staleness note still applies at
    // the gate.
    // W4-d109 (code-only): the `.trwld` v18 variants persistence leaves this
    // pin UNCHANGED for the same reason as SEED42_512 above — `generate()`
    // never frames and `variants` is unhashed. The i33 deferred re-pin stands.
    // >>> MERGE-GATE RE-PIN (2026-11-25): the union pipeline's 23 folded
    // vanilla passes (Oasis, Waterfalls, Wall Variety, Life Crystals, Statues,
    // Surface/Water Chests, Cave Walls, Wood Tree Walls, Quick Cleanup,
    // Hellforge, Spreading Grass, Surface Ore and Stone, Place Fallen Log,
    // Traps, Piles, Spawn Point, Grass Wall, Mount/Mountain Caves, Gems,
    // Clean Up Dirt, Dirt Rock Wall Runner, Silt/Webs) now run on the default
    // world and move its tile bytes by design. Re-measured on the merged tree
    // (two `generate()` calls agree - the test's `a == b` half proves it). The
    // classic special-seed gates are untouched; this is the deferred re-pin
    // flagged at `world_hash.rs:354` ("DEFAULT_WORLD re-pin ... deferred to
    // the merge gate").
    // Merge repair (2026-11-26): the faithful `hive.rs` pass, the terrain
    // `worldSurface` publish, the unconditional temple trap colour draw and
    // the cave-wall wall-0 adaptation move the tile bytes by design (see the
    // SEED42_512 note above). Re-measured on the repaired tree; `a == b`.
    // Re-pinned 2026-11-29 for the same plant frame-important fix (see the
    // SEED42_512 note above): the generated plant frame fields are now the
    // C#-faithful ones, so this generator-output tripwire moves by design.
    // A1-1 (vanilla RNG model, rework): see the SEED42_512 A1-1 note above —
    // every pass now runs the C# Knuth `UnifiedRandom(seed)`; the Reset
    // fragments share one Reset stream and FinalCleanup threads one stream.
    // Old -> new: 2059662516 -> 2251680203 (measured on this branch; the
    // `a == b` half below proves determinism).
    // b4 A4-1 (2026-12-03): `living_tree_trunk_edges` now spends the C# width
    // ledger (two `Next(2,3)` base draws before the taper, the patch pair
    // after it), so every full-size world's living trees — and every
    // downstream tile write — move BY DESIGN. `SEED42_512` stays UNCHANGED:
    // the 512-wide world's inverted beach anchors all land inside the
    // exclusion band, so no `grow_living_tree` runs and the new draws never
    // fire there (see the SEED42_512 note above). Old -> new DEFAULT_WORLD:
    // 2251680203 -> 263777136 (measured on this branch; the a == b half below
    // proves determinism).
    // b-tiles-p1a (2026-12-04): re-pinned 263777136 -> 2622780948 for the
    // same framing move (see the SEED42_512 note above).
    // a-seeds-p1 (A5-3/A6-6): the generation-time `world.seed` is live (the
    // desert-hive/granite/final-cleanup seed-keyed passes) and the Gems →
    // GravitatingSand order swap moves the sand — see the SEED42_512 note
    // above. Re-measured on the merged tree: 2622780948 -> 3467974830
    // (overall 263777136 -> 3467974830).
    // w2/w3 (2026-12-06, c23215919 merge gate): the same worldgen rounds as
    // the `SEED42_512` note — the A6-8/A6-7 order moves every full-size
    // world, the dungeon furniture/painting writes and the c-liquids settle
    // move this one too. Re-measured (a == b): 1697155197 -> 2542833179.
    // wave8 re-pin (2026-12-11): the spider/gem/moss large-pile `Place3x2`
    // rewrite (c0244, `tr-core/worldgen/spider_gem_moss.rs`) changes the
    // generated tiles on a full-size world. Re-measured on the merged wave8
    // tree; `SEED42_512` above is untouched (the 512 world has no such pile).
    // Same 2026-12-13 merge-gate re-pin as the `SEED42_512` note above: the
    // TerrainPass draw-schedule replay, the `AddHellHouses()` Underworld tail,
    // the Dunes dungeon-setup roll and the `FinalSeedCleanup()` sweep change
    // the full-size world's tiles too (its hell forts and dungeon definitely
    // place). The determinism half held in the same run, and two independent
    // runs measured the same value. Old -> new: 1812934526 -> 3427507758.
    // 2026-12-14 test-repair re-pin (final round, measured on this revision):
    // same movers as the `SEED42_512` note above (`pass_smooth_world`,
    // `step_mud_caves`, the dungeon-side re-seat, `cattail`/`spikes`, ...).
    // The full-size world definitely places the new decor and the dungeon,
    // so its tile bytes move BY DESIGN. Measured by running THIS test on the
    // current tree: `a == b` held in the same run, only the pin assert moved.
    // Old -> new: 3427507758 -> 4055068289. (SUPERSEDED by the 2026-12-23
    // audit-4 re-pin note at the end of this block: the current pin is
    // 1899784966.)
    // Fix6 re-pin (2026-12-27, measured on the fix6 tree): same movers as the
    // `SEED42_512` note above; the determinism half held.
    // Old -> new: 1176358359 -> 1561004084.
    // Fix7 re-pin (2026-12-28, measured on the fix7 tree): the audit-5 C0151
    // baseline-wall adaptation (`mini_biomes.rs`: `dead_mans_good_spot`
    // `strict_wall = false`, `spike_count_tiles` treats pre-laid walls 1/2/187/216
    // as wall 0, `place_campsite` writes over baseline walls) changes which
    // micro-biome candidates pass and the shared Micro Biomes stream; the
    // determinism half held in the same run. SEED42_512 (512x512) is unchanged.
    // Old -> new: 1561004084 -> 4076777542.
    const DEFAULT_WORLD: u32 = 2836255105;
    // Audit-4 p01105 (code-only): the deterministically flattened near-spawn
    // lake shelf is gone from `terrain.rs::surface_height_map_impl` (69
    // columns at spawn+150 written to one level; C# `TerrainPass.cs` has no
    // such shelf and the Lakes pass `pass_lakes`/`SonOfLakinater` rolls its
    // own sites). BOTH classic pins move BY DESIGN; the re-pin is DEFERRED to
    // the merge gate (no compiler on this branch). The `a == b` determinism
    // halves stay untouched — the terrain height map draws no RNG.
    // Audit-4 p01160 (code-only): the surface row is truncated like C#
    // `FillColumn`'s `(int)worldSurface` (c31904, was `.round()`) and the baked
    // desert band west of spawn (dune shaping + sand/hardened-sand/sandstone
    // tiles + fixed 216/187 wall bands, c31901) is gone — `TerrainPass` has
    // neither. BOTH classic pins move BY DESIGN again; the re-pin is DEFERRED
    // to the merge gate.
    // W4-d107 (2026-11-20, code-only): the special-seed branches land in
    // `caves.rs` (the drunk ore tier re-rolls + evil split + sky-band gate +
    // remix band table, `WorldGen.cs:13189-13602`; the SurfaceCaves noSurface
    // gate + remix triple, `:12164`/`:12170-12175`) and the dualDungeons
    // pruning name fix (`pipeline.rs` — `IceBiome` is "Generate Ice Biome",
    // `GenPassNameID.cs:239`, NOT "Ice" `:280`). BOTH CLASSIC PINS STAY:
    // every new draw is flag-gated and every pruning change needs the
    // dualDungeons micro-seed — a classic world runs the byte-identical
    // ledger. The AFFECTED SEEDS' hashes move by design and are pinned as
    // a==b witnesses instead of constants (no compiler on this branch):
    // `w4_d107_*` in `caves.rs` (drunk/remix/noSurface/surfaceIsInSpace pass
    // level) and `w4_d107_the_affected_seeds_are_deterministic` in
    // `worldgen/mod.rs` (whole-world a==b per affected seed + dualDungeons).
    // If a later gate measures per-seed constants, pin them there; the
    // classic constants above must NOT move for this task.
    // Re-pinned by S1-A-4 (the gen-time chest stocking): the chest sites draw
    // on their pass's stream now — the shrines' jungle item + `Next(2)`
    // x-jitter (`WorldGen.cs:10170-10196`/`:17220`), the pyramid's main-item
    // double roll (`:27853-27873`) and the hell house's `832`/`4281` roll
    // (`:29292-29297`) — and every chest writes its resolved `num9` style
    // into the frames (`:35978-35988`), so the srng tail and the chest tiles
    // move. Values re-measured on the merged tree (S1-A-3's pins + S1-A-4).
    // >>> cc526b1 (Merge branch 'M5-DUNGEON-lights': DungeonGlobalLights + the restored spike pass)
    // W4-f24 (2026-11-21, code-only): lane B ports the gated Dual Dungeons
    // Dither Snake pass's geometry — `snake_math.rs` (the f64 Vector2D +
    // Utils.Remap/Lerp/GetLerpValue/RotatedBy/SafeNormalize, ReLogic
    // `Vector2D.cs` + `Utils.cs:107/:315/:350/:730/:1686/:1846`) and
    // `dungeon_bounds.rs` (`DungeonBounds.cs:8-337`, the clamped hitbox
    // rectangle). UNWIRED: pure math/geometry, no pipeline step consumes
    // them yet — no RNG draw added, no tile written. BOTH CLASSIC PINS STAY
    // and the a == b determinism halves are untouched. The gated step (B6)
    // will draw only under `MicroSeedFlags::DUAL_DUNGEONS`, so a classic
    // world keeps the byte-identical ledger; the affected seed's hash moves
    // by design and rides an a == b witness (written NOT run).
    // W4-f24 B2: `dungeon_control_line.rs` ports `DungeonControlLine`
    // (`DungeonControlLine.cs:9-285`) — CanPaint's tangent/normal blend,
    // the Bayer style-transition + edge dither (the NextFloat/Next(3)/
    // Next(2)/Next(4) rarity rolls), Paint's brick+wall+unbreakable-tier
    // stamp, IsSelfIntersecting/AdjustTangents, IsInsideBorder and
    // GetPotentialRoomPosition. Still UNWIRED (B6 lands the gated step) —
    // no classic draw, both pins stay, a == b untouched.
    // W4-f24 B3: `dither_snake.rs` ports `DitherSnake`
    // (`DitherSnake.cs:10-199`) — Add/closest/GetLineContaining (depth-3
    // walk), GetPositionAlongSnake, the 12-point circle border tests
    // (ExtraBuffer 1/cos(π/6)), GetRoomPositionInsideBorder (the ×0.8
    // shrink + Top/Center/Bottom classification), SetTangents, the 100-sweep
    // AdjustTangentsToPreventSelfIntersection, and the PlotLine border walk
    // (Utils.cs:2233-2292 early-exit). Still UNWIRED — both pins stay.
    // W4-f24 B4: `dither_snake.rs` gains the `DitherSnakePass` body
    // (`DitherSnakePass.cs:22-133`) — CalculateDungeonDitherSnake (the
    // serpentine grid, the two NextDouble radius walks, the row-end curve
    // back, the dungeon-side end caps + self-intersection sweep),
    // GenerateDungeonDitherSnake (paint each line into the outer hitbox) and
    // ApplyPass's two-dungeon loop. Still UNWIRED (B5 publishes the producer
    // GenVars, B6 lands the gated step) — both pins stay, a == b untouched.
    // W4-f24 B5: `dungeon_genvars.rs` ports the producer chain —
    // SetupDungeonGenVarVariables's colour roll + drunk wall re-roll
    // (DungeonCrawler.cs:56-108), CreatePotentialDungeonBounds
    // (DungeonUtils.cs:2067-2087), the dual style quads (:111-128) with the
    // paint fields of the four statics c32 deferred (Cavern/Corruption/
    // Jungle/Temple) + Snow/Desert/Hallow + the GetCurrentDungeonStyle
    // wrapper (DungeonGenerationStyles.cs:95-135). The setup draws only
    // under DUAL_DUNGEONS (B6 wires it) — both classic pins stay.
    // W4-f24 B6: the gated step lands — `pipeline.rs` gains the
    // `dither snake` row (vanilla "Dual Dungeons Dither Snake",
    // WorldGen.cs:14755) between liquids and dungeon, the Dunes-pass dual
    // setup (:11520-11525, flag-gated) publishing GenVars.dual_dungeons, and
    // step_dither_snake (the NormalizedDistanceSafeFromDither :11465 +
    // both dungeons' calculate/paint). BOTH CLASSIC PINS STAY: the setup
    // and the step body are gated behind MicroSeedFlags::DUAL_DUNGEONS, so a
    // classic world runs the byte-identical ledger (the step is a no-op).
    // The dual seed's hash moves by design and rides the a == b witness
    // `w4_f24_the_dither_snake_is_gated_and_deterministic` (written NOT run).
    // W4-f24 A1: `skyblock.rs` ports the Skyblock statics + gate census
    // (WorldGen.cs:3063-3281) — the 75-name denyAllGeneration table + the
    // 22-name denySomeGeneration table (the AddPasses body census mapped to
    // VANILLA_CHAIN names), denySomeGeneration/denyFloatingIslands/
    // spawnSolidifier/spawnShimmerPool, and the SkyblockState ScanTiles/
    // Calculate ledger. pass_disabled_by_special_seeds gains the classic
    // SeedFlags arm (the skyblock pruning). STILL no classic draw — the
    // tables fire only under SeedFlags::SKYBLOCK; both pins stay.
    // W4-f24 A2: `skyblock.rs` gains SkyblockIsland (WorldGen.cs:22818-23556)
    // — the proximity veto, the 14-style palette, the two drifting ellipsoid
    // blobs + stalactite drip + tidy sweep, the style-1 shimmer pool, the
    // wall backing, the solidifier/monolith/music-box objects (the tileobject
    // registry seam + SwitchMonolith/SwitchMB), the cloud puffs + grass
    // fringe, the LandmassData ledger. STILL UNWIRED (A4 lands the gated
    // step) — both classic pins stay, a == b untouched.
    // W4-f24 A3: `seed_tails.rs` ports the skyblock generator's tail helpers
    // — DoPooEverywhere (WorldGen.cs:2962-2989), DoErrorWorldShuffleBlocks
    // (:1082-1269 + GetRandomBlock :1072 + SwapTiles :1271 +
    // errorWorldAdjustment :317), DoAdditionalChangesAroundSpawnIfNeeded
    // (:25210 + PlaceTorchesAroundSpawn :25263 + RemoveSpecificTilesUnderSpawn
    // :25227). STILL UNWIRED (A4 lands the gated step) — both pins stay.
    // W4-f24 A4: the gated Skyblock step lands — `skyblock.rs` gains
    // GenerateSkyBlockWorld (WorldGen.cs:22526-22816: the tile clear, the
    // spawn-centre seed bands, the spawn/team/shimmer islands, the flag2
    // per-seed island loop, the spawn-surface find, the extraLivingTrees
    // tree, the poo/error-world tails, the spawn-tail torches), the
    // pipeline `skyblock` row (after plan biome spans, before dunes) +
    // step_skyblock, and the GenVars landmass/spawn-randomized/dungeon-anchor
    // fields. BOTH CLASSIC PINS STAY: the generator + the A1 denyAll/denySome
    // pruning fire only under SeedFlags::SKYBLOCK; a classic world runs the
    // byte-identical ledger. The skyblock seed's hash moves by design and
    // rides `w4_f24_the_skyblock_world_is_gated_and_deterministic` (NOT run).
    // LANE A COMPLETE — both gated passes (Skyblock + Dither Snake) landed.
    // W4-g39 (2026-11-20, code-only): the shared WorldGen placement wrappers
    // (`place_helpers.rs` — Place1x2/Place2x1/… the 12j census) land UNWIRED:
    // no executed step calls them until their consumer passes (the pending
    // d10x/g37 lanes) land, so BOTH pins stay UNCHANGED by this lane. The
    // a == b determinism halves are untouched.
    //
    // a3 B3-1/2/4 (2026-12-02): `CheckChest`'s integrity scan compared the RAW
    // per-cell frames `(frameX, frameY) == (dx*18, dy*18)` instead of the C#
    // `frameX / 18 % 2 == dx` reduction (`WorldGen.cs:57947-57954`), so any
    // STYLED chest (style >= 1, `frameX = style*36 + col*18`) that a worldgen
    // reframe touched was declared broken and destroyed with its 2x3 kill
    // cascade. The faithful decode (plus the 467 `BasicChest` dispatch,
    // `TileID.cs:570`) leaves those chests standing, so the cleanup/reframe
    // passes now keep one more box in each world: one style-6 chest at
    // (272,374) in the 512/seed-42 world and two (style 6) at (3893,1079) +
    // (1554,1101) in the default world, together with the surrounding
    // cascade frames/plants that the erroneous destruction used to churn.
    // Verified by reverting ONLY the `check_chest` decode: both old pins come
    // back byte-exactly (the TE arms and the `stocked_chests` snapshot are
    // inert at generation time — worldgen creates no tile entities and the
    // chest store is empty; the 467 arm has no 467 cells in these seeds).
    // Re-pinned: SEED42_512 1332016755 -> 3430045981, DEFAULT_WORLD
    // 1812501322 -> 2059662516.

    // a-dungeon-p1 (2026-12-03): the A2 dungeon rewrite — `HallSeed` now wraps
    // the exact Knuth `UnifiedRandom` and every hall/room re-seeds from
    // `genRand.Next()`, the `LegacyDungeonHall`/`LegacyDungeonRoom` walks,
    // the setup order and the doors/platforms/chests/bookshelves tail replace
    // the old splitmix/static-rect approximation, so every dungeon moves.
    // The same round fixes the temple walk (A2-21/A2-22: `num3` flips the
    // current direction and `num19` resets per room), which moves the default
    // world's temple but not the 512/seed-42 world (no temple there).
    // Re-pinned on the b4-merged base: SEED42_512 3613081019 -> 2711645576,
    // DEFAULT_WORLD 263777136 -> 1248998849. The final `integration` sync
    // (b-tiles-p1a framing + the j-render/f3 rounds) moved both once more:
    // SEED42_512 -> 2302476051, DEFAULT_WORLD -> 1429533305. The review round
    // (reversal guard + unslanted stop vector + room liquid/fluff + chandelier
    // colour + the 25-tile light/trap/banner inflate) moved them to
    // SEED42_512 -> 2131104971, DEFAULT_WORLD -> 399631484.
    // a-trees-p1 (2026-12-05): the A4/A7/A8 tree+beach round — the living
    // trees now use the C# anchor scan (dirt-only, `380..width-380`), the
    // faithful trunk/branch/canopy/hollow/tunnel ledgers and the extra
    // canopy family; the hive chains restart from the chain origin; the
    // campsite/spike/sword/honey micro-biomes use the real Circle/Slime/
    // Mound/Blotches RNG; the skyblock crystal sparsity and the Gem/Moss
    // seed gates land; the ocean cave burns the extra `Next(55,95)`; the
    // palm `|| true` lean, the oasis bottom row, the shell `Next(3)` and the
    // water-chest extraLiquid second draw move the beaches. Values measured
    // on THIS branch (a == b held): SEED42_512 2329568026 -> 3042787596,
    // DEFAULT_WORLD 3726299946 -> 428517880.
    // Review round P1 (same branch): `TerrainPass` now leaves the surface as
    // DIRT and `Spreading Grass` (after Living Trees) applies grass — so the
    // strict `type==0` anchor finds its sites; the palm lean uses the exact
    // short-circuit chain; fixed `left/right` feed the roots/hollow/passage.
    // Re-measured (a == b): SEED42_512 3042787596 -> 4053511048,
    // DEFAULT_WORLD 428517880 -> 4008940021.
    // a-trees-tail (2026-12-06, code-only): the living-tree leaf piles
    // (`Next(30)` per canopy column + the 187/185 next(15) bottom chain), the
    // `GrowLivingTreePassageRoom` furniture/chest ledger, the gem-cave
    // remix/tenth arms and the chest-stock floor-band/ice/style-16 fixes
    // move DEFAULT_WORLD again. The coding-only rule forbids running the
    // generator, so the numeric re-pin is DEFERRED TO THE GATE; the constants
    // below are intentionally STALE. SEED42_512 is expected to stay (its
    // inverted beach anchors grow no living tree; the chest-stock probe is
    // `None` on the `generate` path). Old -> gate-measured:
    // SEED42_512 4050308930 -> (measure), DEFAULT_WORLD 3149357656 -> (measure).
    // integration gate (2026-12-06): the merged output also moves with the C#
    // living-tree anchor site scan (50×50 cloud/spider-wall veto at
    // `WorldGen.cs:15566-15596`) and the cave-house `Down(200)` solid-origin
    // search (`HouseUtils.cs:92`); measured here (a == b):
    // SEED42_512 = 4252023261, DEFAULT_WORLD = 1697155197.
    // w7-worldgen gate (2026-12-06): the integration merges that landed after
    // that ledger moved the generator again — w5-dungeon-core (D1/D2),
    // w5-ores, w5-chest-order, w5-light-window and w6-ws-editing. Re-pinned
    // on THIS branch, a == b held for both worlds (the hash tests' first
    // assert passes; only the tripwire constant moved):
    // SEED42_512 1712898788 -> 2545402293,
    // DEFAULT_WORLD 2542833179 -> 1301549305.
    // W5-c1305 (2026-12-09, code-only): the fold now also hashes the state
    // vanilla's `TileStruct` three words carry but the packed 12-byte `Tile`
    // cannot — wall paint and the coating bits (`World::extras`) and the four
    // wire colours (`World::wires`) — via a zero-neutral XOR term
    // (`side_table_hash`), so the frozen `tile_hash` pins and a side-table-
    // free synthetic grid are unchanged. Every generated world paints or wires
    // cells (the Dither Snake wall paint, the dungeon/temple trap wire runs),
    // so BOTH generator-output pins move BY DESIGN. The numeric re-pin is
    // DEFERRED to the merge gate (no compiler on this branch); the `a == b`
    // determinism halves stay untouched.
    // GATE-E (2026-12-09, gate re-pin): measured on the wave5-merged tree
    // (a == b held for both worlds; only the tripwire constant moved). Two
    // independent movers stack here: (1) W5-c1305's side-table fold above
    // (wall paint + wire colours now hashed), and (2) the reviewed wave5
    // generator clusters — the c0354 RocksInDirt/DirtInRocks/Underworld/
    // OresAndShinies reseat, c0371 desert/chest split, c0438 dungeon loot,
    // c0581 cleanup, c0625 meteor, c0635 mini-biomes/chest-grid, c0681
    // not-the-bees, c0896 passes2, c1119 seed tails, c1126 settle liquids,
    // c1162 spider/gem/moss, c1170 starter NPCs, c1171 statues, c1188 temple
    // residuals and c1269 water chests — plus the gate's `place_door`
    // row fix (`temple.rs:1201`, C# `WorldGen.cs:31784-31805`) and the
    // dungeon-entrance `OverrideSteps` fix (`dungeon.rs:3006`,
    // `DungeonCrawler.cs:520-553`). Re-pinned:
    // SEED42_512 2545402293 -> 3422696943,
    // DEFAULT_WORLD 1301549305 -> 602988684.
    // GATE-MAHOGANY (2026-12-09, gate fix-forward): the Micro Biomes family
    // (`WorldGen.cs:20901-21245` — dead man's chests, thin ice, campsites,
    // sword shrines, mining explosives, mahogany) moves from the port's early
    // grouped slot to the vanilla slot immediately before Settle Liquids
    // Part 2 (`:21246`), so the Cave Walls sweep (`:17711`) runs first and no
    // longer wipes the mahogany wall-78 interiors. Both generated worlds move
    // BY DESIGN: the micro-biome terrain and the dead-man's-chest trapify
    // pass now see the post-cave-walls/post-vegetation world state. Measured
    // a == b twice (the in-test double generate + a repeat run):
    // SEED42_512 3422696943 -> 1734584670,
    // DEFAULT_WORLD 602988684 -> 575994316.
    // 2026-12-20 re-pin (commit 143a94ef3, the audit-3 merge test-repair:
    // 188 failing tests repaired on the merged tree): that batch moved the
    // worldgen output again, so BOTH pinned constants were re-measured and
    // set to their current values — SEED42_512 -> 2639310795 and
    // DEFAULT_WORLD -> 3426488749 (the two `const`s above). This entry
    // supersedes every logged value before it (latest: SEED42_512
    // 1734584670 / DEFAULT_WORLD 575994316 at GATE-MAHOGANY; the
    // 2026-12-14 note directly above the SEED42_512 constant is the
    // 1011882219 step superseded here).
    // 2026-12-23 audit-4 re-pin (FIXES/_tests_run1.log, the audit-4 test
    // run on the current tree): the audit-4 worldgen fidelity fixes
    // (p01105 terrain lake-shelf removal, p01160 FillColumn truncation +
    // baked desert-band removal, and the other merged worldgen movers)
    // moved both generated worlds BY DESIGN. The `assert_eq!(a, b)`
    // determinism halves passed in the same run (the failure was the pin
    // assert only: 1981839122 vs 2639310795 and 3485188697 vs 3426488749);
    // the hash algorithm itself is unchanged. New pins:
    // SEED42_512 -> 1981839122, DEFAULT_WORLD -> 3485188697. This entry
    // supersedes every logged value before it.
    // 2026-12-23 round-2 re-pin (FIXES/failing_by_lead/lead-10-r2.txt, the
    // central run on the merged audit-4 tree): the wave's C#-faithful fixes
    // landed after the audit-4 pin measurement and moved both generated
    // worlds BY DESIGN — the liquid-merge `ReplaceTile` path (F438 c3081,
    // `liquid.rs`), plus the worldgen/biome/settle-liquids pass fixes
    // (`biomes.rs`, `biome_detail.rs`, `settle_liquids.rs`, `surface.rs`,
    // `micro_finish.rs`, `pipeline.rs`, `meteor.rs`, `edit/place.rs`). None
    // is a hash-algorithm change: both `assert_eq!(a, b)` determinism halves
    // passed in the same run (the failure was the pin assert only:
    // 1065938588 vs 1981839122 and 1899784966 vs 3485188697). New pins:
    // SEED42_512 -> 1065938588, DEFAULT_WORLD -> 1899784966. This entry
    // supersedes every logged value before it.
    // 2026-12-26 fix5 re-pin (the audit-5/6/10 HIGH wave, cargo nextest -p
    // tr-core): the worldgen fidelity fixes moved both generated worlds BY
    // DESIGN — A06-0018 faithful TerrainPass walk (`terrain.rs`), the A06
    // framing/RNG-stream fixes (pass-rng wall reframes, shared ladder/dust
    // streams), A06-0005 GenVars.worldSurface hole band, A06-0014/0017
    // bamboo/teleporter writes, A06-0013 mining explosives rock layer and the
    // A10-0006 chest main_item hooks. The `assert_eq!(a, b)` determinism halves
    // passed in the same run (the failure was the pin assert only:
    // 3482888671 vs 1065938588 and 1176358359 vs 1899784966); the hash
    // algorithm itself is unchanged. New pins:
    // SEED42_512 -> 3482888671, DEFAULT_WORLD -> 1176358359. This entry
    // supersedes every logged value before it.
    #[test]
    fn the_512_seed_42_world_hashes_to_the_pinned_constant() {
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let a = world_hash(&crate::worldgen::generate(&opts));
        let b = world_hash(&crate::worldgen::generate(&opts));
        assert_eq!(a, b);
        assert_eq!(a, SEED42_512);
    }

    #[test]
    fn the_default_world_hashes_to_the_pinned_constant() {
        let opts = GenOptions::default();
        let a = world_hash(&crate::worldgen::generate(&opts));
        let b = world_hash(&crate::worldgen::generate(&opts));
        assert_eq!(a, b);
        assert_eq!(a, DEFAULT_WORLD);
    }

    /// The **frozen** hash: `mix` (`*5 + 3864292196`), the per-tile `*31` field
    /// mix and the column/whole-world `rotl13` order, pinned against a fixed
    /// synthetic grid. Unlike `SEED42_512`/`DEFAULT_WORLD` (generator-output
    /// tripwires that move on *every* worldgen fidelity change), these constants
    /// change only if the hash algorithm itself changes. The pin re-implements
    /// *this file's documented algorithm* (the `*31` per-tile field fold plus
    /// the `rotl13`/mix world fold), whose world-fold shape matches
    /// `WorldGenerator.HashWorld` (`WorldGenerator.cs:519-551`); the per-tile
    /// numbers are NOT the C# `HashWorld` fold (which hashes
    /// `_i0 ^ _i1 ^ _i2`, `Utilities/TileSnapshot.cs:129`).
    ///
    /// `grid[i]`, row-major `i = y * 4 + x` (`W = 4`, `H = 3`), is:
    /// `kind = (i*3+1)%7`, `wall = (i*5+2)%4`, `frame_x = (i*7)%9`,
    /// `frame_y = (i*11)%10`, `liquid = (i*13)%200`, `flags = (i*17)%256`,
    /// `meta = (i*19)%256`, `wall_frame = (i*23)%256`.
    fn frozen_grid() -> World {
        let mut w = World::new("golden".into(), 4, 3);
        for i in 0..(4 * 3) {
            let t = &mut w.tiles[i];
            t.kind = ((i * 3 + 1) % 7) as u16;
            t.wall = ((i * 5 + 2) % 4) as u16;
            t.frame_x = ((i * 7) % 9) as i16;
            t.frame_y = ((i * 11) % 10) as i16;
            t.liquid = ((i * 13) % 200) as u8;
            t.flags = ((i * 17) % 256) as u8;
            t.meta = ((i * 19) % 256) as u8;
            t.wall_frame = ((i * 23) % 256) as u8;
        }
        w
    }

    #[test]
    fn the_mix_constants_are_frozen_by_a_fixed_input() {
        let w = frozen_grid();
        assert_eq!(world_hash(&w), 2634455973, "the world fold");
        assert_eq!(tile_hash(&w.tiles[0]), 3517817697, "tile 0");
        assert_eq!(tile_hash(&w.tiles[1]), 1245549601, "tile 1");
        assert_eq!(tile_hash(&w.tiles[11]), 2902946927, "tile 11");
    }

    #[test]
    fn the_hash_covers_every_tile_field() {
        let mut w = World::new("t".into(), 8, 8);
        let base = world_hash(&w);
        w.tiles[0].kind = 5;
        assert_ne!(world_hash(&w), base, "kind");
        w.tiles[0].kind = 0;
        w.tiles[0].wall = 3;
        assert_ne!(world_hash(&w), base, "wall");
        w.tiles[0].wall = 0;
        w.tiles[0].frame_x = 4;
        assert_ne!(world_hash(&w), base, "frame_x");
        w.tiles[0].frame_x = 0;
        w.tiles[0].frame_y = 2;
        assert_ne!(world_hash(&w), base, "frame_y");
        w.tiles[0].frame_y = 0;
        w.tiles[0].liquid = 9;
        assert_ne!(world_hash(&w), base, "liquid");
        w.tiles[0].liquid = 0;
        // `flags` must carry more than FLAG_ACTIVE: fullbright plus a liquid-kind
        // bit, neither of which sets the active bit.
        w.tiles[0].flags = FLAG_FULLBRIGHT | FLAG_LIQUID_LAVA;
        assert_ne!(world_hash(&w), base, "flags");
        w.tiles[0].flags = 0;
        // Both halves of the `meta` pack (`slope | paint << 3`): slope alone,
        // paint alone, then a byte with both set.
        w.tiles[0].set_slope(2);
        assert_ne!(world_hash(&w), base, "slope");
        w.tiles[0].set_slope(0);
        w.tiles[0].set_paint(3);
        assert_ne!(world_hash(&w), base, "paint");
        w.tiles[0].set_paint(0);
        w.tiles[0].meta = 0b1_0101;
        assert_ne!(world_hash(&w), base, "meta");
        w.tiles[0].meta = 0;
        w.tiles[0].wall_frame = 11;
        assert_ne!(world_hash(&w), base, "wall_frame");
        w.tiles[0].wall_frame = 0;
        // Side-table state the packed `Tile` cannot carry: wall paint/coating
        // bits in `extras`, wire colours in `wires`.
        w.set_extras_at(0, 0x21);
        assert_ne!(world_hash(&w), base, "extras");
        w.set_extras_at(0, 0x00);
        w.wires.set(0, 0, WireColor::Red, true);
        assert_ne!(world_hash(&w), base, "wire");
        w.wires.set(0, 0, WireColor::Red, false);
        assert_eq!(world_hash(&w), base);
    }
}
