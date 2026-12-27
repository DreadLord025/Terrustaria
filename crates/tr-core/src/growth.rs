//! The world-growth ticks — `WorldGen.UpdateWorld` (`WorldGen.cs:72263-72396`),
//! `GrowAlch` (`:46218`) and the crystal-shard arm of `hardUpdateWorld`
//! (`:70367-70408`).
//!
//! Source map (line numbers into `decompiled/Terraria/`):
//! - the rate (`GetWorldUpdateRate` `:72824-72832`): `min(dayRate, 24)`, 0
//!   when the time freezes; `dayRate` = the time rate ×5 when every player
//!   sleeps (`Main.cs:6210-6220`)
//! - the loops (`:72320-72396`): the overground
//!   `maxX·maxY · 3e-5 · rate` (×1.5 while `Main.IsItRaining`), the
//!   underground `maxX·maxY · 1.5e-5 · rate`; each overground pick rolls the
//!   alch-seed gate `Next(num7·100) == 0 → skip` with
//!   `num7 = Lerp(151, 151·2.8, clamp(maxTilesX/4200 − 1, 0, 1))`
//!   (`:72334-72341`)
//! - `UpdateWorld_OvergroundTile` (`:72834+`): the port's slice is the herb
//!   branch (`TileID.Sets.tileAlch` = {82, 83, 84} → `GrowAlch`); the other
//!   arms (the trees, the cacti, the shells, the bamboo) land with their
//!   follow-ups
//! - `GrowAlch` (`:46218`): the herb lifecycle — the mature 84
//!   blooms into 83 by the day/night/rain/depth cue (the frameX stages
//!   0/18/36/72/90/108), the 83 flashes stage frames, the sprout 82 matures;
//!   the liquid kill keeps only the matching stage
//! - the crystal shards (`hardUpdateWorld` `:70367-70408`): the
//!   `CanGrowCrystalShards` stones {117, 116, 164, 402, 403} below the rock
//!   layer roll `Next(5)`, pick a 4-dir neighbour, need it empty, keep the
//!   density `< 2` per radius-6 box and place tile 129 with the style
//!   `Next(18)` (the big shard `18 + Next(6)` at 1/50)
//!
//! Deviations (ANALYSIS "Growth ticks (M7-GROWTH-1)"): the vines/moss and
//! the biome spread = M5-SPREAD-2's follow-up; the NetMessage sides are MP
//! scope. C2-16: the `isThereAWorldSurface` gate and the not-the-bees/remix
//! loop shapes (`:72320-72396`) are ported, with `grow_grass_underground`
//! riding the `World` field like `AllowedToSpreadInfections`.
//!
//! M5-SPREAD-1 adds the tree + cactus arms: the sapling dispatch (`:73237-
//! 73243` — the kind-20 sapling at `Next(20)`, the default arm → `GrowTree`),
//! `IsTileTypeFitForTree` (`:29997-30018`), `GrowTree`'s gates + the frame
//! table (`:30069-30561`, the same shape the worldgen `plant_trees` ports),
//! and `GrowCactus` (`:57129-57350`: the water-box abort
//! `cactusWaterWidth=50/Height=25/Limit=25` `:4216-4220`, the sand arm's
//! ≤3-cactus + >10-sand gates, the tall-arm's 11-height budget + the
//! `Next(11,13)` cap, the three-way fork/lean/highten rolls).

use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
use crate::UnifiedRandom;
use crate::world::World;

mod decorations;
mod grass;
mod herbs;
// W4-g42 dispatcher follow-up: the OVERWORLD `UpdateWorld_GrassGrowth` arms
// (`WorldGen.cs:75101-75700`), the jungle-plant helpers (`:48245-48411`,
// `:73984-74008`) and the UNDERGROUND tail switch (`:75246-75339`) +
// the runtime `PlaceCatTail` (`:59221-59336`).
mod jungle;
mod overworld;
// W4-c31 jungle residuals: the Plantera bulb event placement
// (`WorldGen.cs:74948-75099`) — the all-mechs-defeated hook. The placement
// helper it calls is the g42 keeper `jungle::place_jungle_plant` (the c31
// `jungle_plants.rs` duplicate DROPPED per the g42 GROWTH SEAL DUP-RECONCILE,
// research/300; the two call sites carry the extra `inherit_paint: false`).
pub mod plantera;
mod pumpkins;
mod trees;
mod underground_tail;

// W4-c31 jungle residuals: the Plantera bulb event placement
// (`WorldGen.cs:74948-75099`) — the all-mechs-defeated hook.
pub use plantera::generate_plantera_bulb_on_all_mechs_defeated;

// S1-K-3: the tree family lives in `growth/trees.rs`; the public seams
// stay on `growth` (verbatim move, behaviour frozen).
pub use trees::{
    attempt_grow_tree_from_sapling, attempt_grow_tree_from_sapling_ext, empty_tile_check,
    grow_palm_tree, grow_shroom, grow_tree, grow_tree_profile_from_item,
    grow_tree_with_settings, grown_tree_tile_square, is_common_sapling, is_tile_type_fit_for_tree,
    try_growing_tree_by_type, try_growing_tree_by_type_ext, GrowTreeSettings, GroundTestKind,
    WallTestKind, COMMON_SAPLINGS, TREE_SOILS,
};

// S1-K-3b: the grass/spread family lives in `growth/grass.rs`; the public
// seams stay on `growth` (verbatim move, behaviour frozen).
/// `world_gore_a::tree_grow_fx` requests on the `UpdateWorldGen` stream.
/// Restored from the g17 wiring commit 9bb6f316f:919-931 (the growth/grass.rs
/// FX seam kept its parameters but the type declarations were lost in the
/// union).
#[derive(Clone, Copy, Debug, Default)]
pub struct GrowthFxCtx<'a> {
    pub players: &'a [(bool, f32, f32, f32, f32)],
}

/// The FX requests one `update_world` call collected (pick order).
pub type TreeFxRequests = Vec<(i32, i32)>;

pub use grass::{
    spread_desert_walls, spread_grass, spread_grass_bubble, spread_grass_bubble_rng,
    spread_grass_rng, spread_grass_walls, update_world_grass_growth,
};
pub(crate) use grass::convert_wall_by_case;
// W4-f25 C4: the type-7 spray cell's `:55465` union pre-gate seams.
pub(crate) use grass::{conversion_hardened_sand_walls_contains, conversion_snow_walls_contains};
// W4-f25 closeout: the Convert 16/18 wall-union seams (the dungeon-biome cells).
pub(crate) use grass::{conversion_dirt_walls_contains, conversion_new_wall_set};
pub(crate) use grass::{
    conversion_ice_walls_contains, conversion_sandstone_walls_contains,
    conversion_stone_walls_contains,
};
use grass::{grow_moss_arm, grow_moss_arm_underground, SPREAD_UNDERGROUND};
// W4-d106 R1: the Grass Wall pass's `SpreadGrass` write kills an invalid
// tree above the converted cell (`WorldGen.cs:75222` → `:54802-54902`) —
// the same helper the growth-tick slice uses (S1-K-3 seam).
pub(crate) use trees::kill_invalid_tree_above;
pub(crate) use trees::ALLOWS_PLANTS_TO_GROW;

// S1-K-3: the decorations family lives in `growth/decorations.rs`; the public
// seams stay on `growth` (verbatim move, behaviour frozen).
pub use decorations::{check_cat_tail, grow_cat_tail, grow_check_seaweed, place_dye, plant_dye};
pub(crate) use decorations::place_underwater_plant_runtime;
// A06-0043 — the full `SquareTileFrame` → `TileFrame` dispatcher (Check*
// arms, incl. `PlantCheck`), shared with the Convert arms in `spread.rs`.
pub(crate) use decorations::square_tile_frame_runtime;

/// `WorldGen.PlaceCatTail` (`WorldGen.cs:59221-59335`) on the caller's live
/// `genRand` stream — the `PlaceTile` 519 arm and the 71 mushroom-grass arm.
pub(crate) fn place_cat_tail_runtime(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> (i32, i32) {
    underground_tail::place_cat_tail_with_rng(world, x, y, rng, None)
}

/// `WorldGen.PlaceJunglePlant` (`WorldGen.cs:48245-48410`) on the caller's
/// live `genRand` stream — the `PlaceTile` 236/238/702 arms (`WorldGen.cs:60601-60609`).
pub(crate) fn place_jungle_plant_runtime(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style_x: i32,
    style_y: i32,
    inherit_paint: bool,
    rng: &mut UnifiedRandom,
) {
    jungle::place_jungle_plant(world, x, y, kind, style_x, style_y, inherit_paint, rng);
}
use decorations::{grow_web, plant_dye_sink, try_growing_abigails_flower};

// S1-K-3d: the herbs family lives in `growth/herbs.rs`; the public seams
// stay on `growth` (verbatim move, behaviour frozen).
pub use herbs::{
    alch_seed_skips, grow_alch, is_alchemy_plant_harvestable,
    is_harvestable_herb_with_seed, plant_alch, WeatherCtx, TILE_ALCH,
};


// S1-K-3e: the pumpkin family lives in `growth/pumpkins.rs`; the public
// seams stay on `growth` (verbatim move, behaviour frozen).
pub use pumpkins::{grow_pumpkin, halloween_pumpkins, place_pumpkin};
pub use overworld::is_fit_to_place_flower_in;
// place_219: the `WorldGen.PlaceTile` flower arm (`WorldGen.cs:60104-60178`)
// is the shared growth write; `edit::place` delegates its 3/24/110/201/637
// arm here so the `genRand` chain lives in one place.
pub(crate) use overworld::place_flower_tile;


/// `TileID.Sets.CanGrowCrystalShards` (`TileID.cs:345`).
pub const CAN_GROW_CRYSTAL_SHARDS: [u16; 5] = [117, 116, 164, 402, 403];

/// The `WorldGen.TrySpawningTownNPC` walker seam (W4-d119 escalation 1): the
/// two growth walkers' inactive-tile arms (`WorldGen.cs:73303` overground /
/// `:74628` underground) call `TrySpawningTownNPC`, which in the C# runs
/// `SpawnTownNPC` INLINE. The port's walkers are pure tr-core world fns with
/// no NPC store, so the gate's verdict rides out as a spawn-request intent:
/// the walker pushes `(x, y)` onto [`TownSpawnWalker::requests`] and the app
/// drains the queue at the `UpdateWorldGen` slot, running the full
/// `crate::town_spawn::spawn_town_npc` there (the wiring statue-spawns
/// `take_statue_spawns` event-queue precedent). `None` keeps a pure world
/// walk NPC-free (every tr-core growth test passes `None`).
pub struct TownSpawnWalker<'a> {
    /// `Main.invasionType` (`:75703`).
    pub invasion_type: i32,
    /// `Main.eclipse` (`:75703`).
    pub eclipse: bool,
    /// `WorldGen.npcSpawnDelay` (`:4142`) — the `++` counter, reset on fire.
    pub npc_spawn_delay: &'a mut i32,
    /// `WorldGen.npcSpawnPeriod` (`:4144`) — `20 * GetWorldUpdateRate()`,
    /// re-armed every `UpdateWorld` head (`:72317`).
    pub npc_spawn_period: i32,
    /// The shared spawn-request queue the app drains (one `(x, y)` per fire).
    pub requests: &'a mut Vec<(i32, i32)>,
}

/// The growth pass's inline side-effect sink (audit c25114-c25118):
/// `WorldGen.UpdateWorld` resolves every `KillTile` drop and every
/// `TrySpawningTownNPC` → `SpawnTownNPC` INLINE inside the tile loops
/// (`WorldGen.cs:72862`/`:73303`/`:74062`/`:74376`/`:74628`). The pure
/// tr-core walker owns no item/NPC store, so each site hands the record to
/// this sink together with the live world and `genRand` stream: the app
/// resolves it at that point (inline on the `UpdateWorldGen` stream). The
/// `Vec<TileKill>` impl keeps the old record-queue for the pure-world tests
/// (`town_spawn` returns false there, leaving the request on
/// [`TownSpawnWalker::requests`] for the caller's drain).
pub trait GrowthSink {
    fn kill(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        kill: crate::edit::TileKill,
    );
    /// Returns true when the `(x, y)` spawn request was consumed inline;
    /// false leaves it queued on [`TownSpawnWalker::requests`].
    fn town_spawn(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        x: i32,
        y: i32,
    ) -> bool;

    /// `TreeGrowFXCheck(x, y)` on a runtime sapling grow (`WorldGen.cs:73661-
    /// 73664`, `:29672-29682`): `netMode == 0` plays `TreeGrowFX` inline and
    /// `netMode == 2` sends `SendData(112)` kind 1. The default drops the
    /// pure-world request (no FX store).
    fn tree_grow_fx(&mut self, _world: &mut World, _rng: &mut UnifiedRandom, _x: i32, _y: i32) {}

    /// `NetMessage.SendTileSquare(-1, x, y, w, h)` on a successful runtime
    /// tree grow (`WorldGen.cs:30551-30554` GrowTree, `:31145-31148`
    /// GrowTreeWithSettings, `:27479` GrowPalmTree): the app relays the `20`
    /// on the host (`netMode == 2`); SP/client are no-ops. Resolved at the
    /// grow point with the live world + `UpdateWorldGen` stream (the square
    /// body reads the live tiles). The default drops the pure-world request.
    fn tile_square(
        &mut self,
        _world: &mut World,
        _rng: &mut UnifiedRandom,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
    ) {
    }
}

impl GrowthSink for Vec<crate::edit::TileKill> {
    fn kill(
        &mut self,
        _world: &mut World,
        _rng: &mut UnifiedRandom,
        kill: crate::edit::TileKill,
    ) {
        self.push(kill);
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
}

/// The `Option<&mut Vec<TileKill>>` record-queue as a [`GrowthSink`] (the
/// tests' `Some(&mut kills)` coercion site).
pub fn kill_queue_sink(queue: &mut Vec<crate::edit::TileKill>) -> &mut dyn GrowthSink {
    queue
}

/// Reborrow an optional trait-object sink for a nested call (the
/// `Option<&mut dyn GrowthSink>` analogue of `Option<&mut Vec<_>>::as_deref_mut`).
fn reborrow_sink<'a, 'b: 'a>(
    sink: &'a mut Option<&'b mut (dyn GrowthSink + 'b)>,
) -> Option<&'a mut (dyn GrowthSink + 'a)> {
    match sink {
        Some(inner) => Some(&mut **inner),
        None => None,
    }
}

/// `WorldGen.SquareTileFrame` at a growth write tail (`WorldGen.cs:59033`
/// PlaceBamboo, `:57219`/`:57282`/`:57309`/`:57320`/`:57331`/`:57343`
/// GrowCactus, `:59333` PlaceCatTail): the runtime `square_tile_frame_gen`
/// body, but the accumulated `TileKill` record (the nested `Check*` → `KillTile`
/// drops/events/liquid wakes, e.g. `CheckBamboo` `:59048`/`CheckCatTail`
/// `:59483`/`CheckCactus`) goes to the caller's growth-kill sink instead of
/// being discarded (A05-0098).
pub(super) fn square_tile_frame_growth(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    sink: &mut Option<&mut dyn GrowthSink>,
) {
    let kill = crate::edit::square_tile_frame_record(world, x, y, rng);
    if !kill.is_blank() {
        if let Some(s) = sink.as_mut() {
            s.kill(world, rng, kill);
        }
    }
}

/// [`try_spawning_town_npc`] with the inline sink: when the gate fires, the
/// accepted `(x, y)` goes to `sink.town_spawn` at the C# call point
/// (`WorldGen.cs:73303`/`:74628`); a sink that declines leaves it on the
/// walker's request queue for the caller's drain.
fn try_spawning_town_npc_inline(
    world: &mut World,
    x: i32,
    y: i32,
    ts: Option<&mut TownSpawnWalker<'_>>,
    sink: Option<&mut dyn GrowthSink>,
    rng: &mut UnifiedRandom,
) {
    let Some(ts) = ts else {
        return;
    };
    let before = ts.requests.len();
    try_spawning_town_npc(world, x, y, &mut *ts, rng);
    if ts.requests.len() <= before {
        return;
    }
    let Some(sink) = sink else {
        return;
    };
    let Some(&(rx, ry)) = ts.requests.last() else {
        return;
    };
    if sink.town_spawn(world, rng, rx, ry) {
        ts.requests.pop();
    }
}

/// `WorldGen.TrySpawningTownNPC` (`WorldGen.cs:75701-75714`), gate half.
/// Verbatim: `Main.invasionType <= 0 && !Main.eclipse &&
/// ++WorldGen.npcSpawnDelay >= WorldGen.npcSpawnPeriod` (`:75703`), the
/// counter resets on fire (`:75705`), and the ONE `Main.rand.Next(4)` draw
/// only when the picked tile's wall is 34 (`:75706` short-circuit - a
/// non-34 wall draws NOTHING). On fire the `(x, y)` intent is queued; the
/// `tileSolid[379]` window + `SpawnTownNPC` (`:75708-75711`) are the app
/// drain's (the generated `TILE_SOLID` base table already carries 379).
pub fn try_spawning_town_npc(
    world: &World,
    x: i32,
    y: i32,
    ts: &mut TownSpawnWalker<'_>,
    rng: &mut UnifiedRandom,
) {
    // `:75703`: the invasion/eclipse guard BEFORE the counter increment.
    if ts.invasion_type > 0 || ts.eclipse {
        return;
    }
    *ts.npc_spawn_delay += 1;
    if *ts.npc_spawn_delay < ts.npc_spawn_period {
        return;
    }
    *ts.npc_spawn_delay = 0;
    // `:75706`: `Main.tile[x, y].wall != 34 || Main.rand.Next(4) == 0`.
    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    if wall != 34 || rng.next_max(4) == 0 {
        ts.requests.push((x, y));
    }
}

/// `GetWorldUpdateRate` (`WorldGen.cs:72824-72832`): `min(dayRate, 24)`,
/// 0 while the time freezes.
pub fn world_update_rate(day_rate: i32, freeze_time: bool) -> i32 {
    if freeze_time {
        return 0;
    }
    day_rate.min(24)
}

/// `WorldGen.GrowCactus` (:57129-57350). The water box
/// (`cactusWaterWidth=50/Height=25/Limit=25`, :4216-4220) aborts; the
/// sand arm plants a fresh cactus (the neighbours clear, ≤3 cacti in the
/// i±6 × j-3..j+1 box, >10 sand in it); the cactus arm grows the stack by
/// one with the 11-height budget and the `Next(11,13)` cap (the fork/lean
/// arms ride the same rolls).
pub fn grow_cactus(world: &mut World, i: i32, j: i32, rng: &mut UnifiedRandom) {
    grow_cactus_sink(world, i, j, rng, None);
}

/// [`grow_cactus`] with the growth-kill sink threaded (A05-0098): the six
/// `SquareTileFrame` tails (`:57219`/`:57282`/`:57309`/`:57320`/`:57331`/
/// `:57343`) hand their `Check*` kill records to the caller's sink.
fn grow_cactus_sink(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn GrowthSink>,
) {
    if j <= 0 {
        return;
    }
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    // C2-9 — every cactus write copies paint/coating from this source cell
    // (`CopyPaintAndCoating(tile)` at `:57214/:57281/:57308/:57319/:57330/:57342`).
    let src_idx = world.index(i, j);
    // `:57139` — `!tile.nactive() || halfBrick() || (!isGeneratingOrLoadingWorld
    // && slope() != 0) || (type != 80 && !Conversion.Sand[type]) ||
    // tile2.liquid > 0`. The runtime growth pass is never generating, so the
    // slope gate always applies (the worldgen cactus pass keeps its own
    // isGeneratingOrLoadingWorld arm). `Conversion.Sand` = {53, 112, 116, 234}
    // (`TileID.cs:92`).
    if !tile.active() || tile.inactive() || tile.half_brick() || tile.slope() != 0 {
        return;
    }
    let is_sand = crate::tiledata::SET_CONVERSION_SAND.has(tile.kind);
    if tile.kind != 80 && !is_sand {
        return;
    }
    if world.tile(i, j - 1).is_some_and(|t| t.liquid > 0) {
        return;
    }
    // The water box abort (:57144-57154): k in [i-50, i+50), l in [j-25, j+25)
    // (EXCLUSIVE high), the InWorld guard, `num3 / 255 > cactusWaterLimit(25)`.
    // The remix-world below-surface exemption (`!remixWorld || !(j >
    // worldSurface)`) waives the abort for remix seeds below the surface
    // (B17).
    let mut num3 = 0u32;
    for k in (i - 50)..(i + 50) {
        for l in (j - 25)..(j + 25) {
            if let Some(t) = world.tile(k, l) {
                num3 += t.liquid as u32;
            }
        }
    }
    let remix_below_surface =
        world.seeds.contains(crate::seeds::SeedFlags::REMIX) && (j as f64) > world.world_surface;
    if !remix_below_surface && num3 / 255 > 25 {
        return;
    }
    if is_sand {
        // The sand arm (:57158-57220): the three neighbours above must be
        // clear, the i±6 × j-3..j+1 box scan gates (≤3 cacti, >10 sand), then
        // the plant into the cell ABOVE (`tile2`, `:57138`).
        if world.tile(i, j - 1).is_some_and(|t| t.active())
            || world.tile(i - 1, j - 1).is_some_and(|t| t.active())
            || world.tile(i + 1, j - 1).is_some_and(|t| t.active())
        {
            return;
        }
        let mut num4 = 0;
        let mut num5 = 0;
        for m in (i - 6)..=(i + 6) {
            for n in (j - 3)..=(j + 1) {
                // `:57170` — `InWorld(m, n, 5)`: the 5-tile margin.
                if m < 5 || n < 5 || m >= world.width - 5 || n >= world.height - 5 {
                    continue;
                }
                let Some(t) = world.tile(m, n) else { continue };
                if !t.active() {
                    continue;
                }
                if t.kind == 80 {
                    num4 += 1;
                    // `:57180-57185` — the 4th cactus aborts immediately.
                    if num4 >= 4 {
                        return;
                    }
                }
                if crate::tiledata::SET_CONVERSION_SAND.has(t.kind) {
                    num5 += 1;
                    // `:57188-57194` — the 11th sand breaks the inner loop.
                    if num5 > 10 {
                        break;
                    }
                }
            }
            // `:57201-57204` — the outer break once the sand count exceeds 10.
            if num5 > 10 {
                break;
            }
        }
        // `:57206` — the plant gate: >10 sand in the box.
        if num5 > 10 {
            // `:57212-57219` — `tile2.active(true); tile2.type = 80;
            // CopyPaintAndCoating(tile); SquareTileFrame(...)`; the cell's
            // wall/liquid/slope survive (B7), and `frame_important[80]` is not
            // a C# census entry (B8). The paint/coating rides from the sand
            // cell below. The isGenerating slope(0) Next(2) arm (`:57208`) is
            // worldgen-only — the runtime pass skips it.
            let di = world.index(i, j - 1);
            world.tiles[di].kind = 80;
            world.tiles[di].flags |= FLAG_ACTIVE;
            copy_paint_and_coating(world, di, src_idx);
            // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57219`, num=i,
            // num2=j) — the 3×3 reframe around the new cactus cell on the
            // caller's genRand stream (`rng`).
            square_tile_frame_growth(world, i, j - 1, rng, &mut sink);
        }
        return;
    }
    // The cactus arm (:57228-57270): the stack walk DOWN from the top with the
    // lean corrections, the height/budget, the ±2-column density cap, and the
    // fork — the side shoots (left/right) and the tip.
    if world.tile(i, j).is_none_or(|t| t.kind != 80) {
        return;
    }
    let mut num = i;
    let mut num2 = j;
    while world
        .tile(num, num2)
        .is_some_and(|t| t.active() && t.kind == 80)
    {
        num2 += 1;
        if !world
            .tile(num, num2)
            .is_some_and(|t| t.active() && t.kind == 80)
        {
            if world
                .tile(num - 1, num2)
                .is_some_and(|t| t.active() && t.kind == 80)
                && world
                    .tile(num - 1, num2 - 1)
                    .is_some_and(|t| t.active() && t.kind == 80)
                && num >= i
            {
                num -= 1;
            }
            if world
                .tile(num + 1, num2)
                .is_some_and(|t| t.active() && t.kind == 80)
                && world
                    .tile(num + 1, num2 - 1)
                    .is_some_and(|t| t.active() && t.kind == 80)
                && num <= i
            {
                num += 1;
            }
        }
    }
    let num6 = num2 - 1 - j;
    let num7 = i - num;
    num = i - num7;
    num2 = j;
    let num8 = 11 - num6;
    let mut num9 = 0;
    for num10 in (num - 2)..=(num + 2) {
        for num11 in (num2 - num8)..=(num2 + num6) {
            if let Some(t) = world.tile(num10, num11) {
                if t.active() && t.kind == 80 {
                    num9 += 1;
                }
            }
        }
    }
    // `:57260-57267` — the drunk world takes `Next(11, 20)`, every other world
    // `Next(11, 13)` (B17).
    if world.seeds.contains(crate::seeds::SeedFlags::DRUNK) {
        if num9 >= rng.next_range(11, 20) {
            return;
        }
    } else if num9 >= rng.next_range(11, 13) {
        return;
    }
    num = i;
    num2 = j;
    if num7 != 0 {
        // The lean arm (:57338-57348): a free cell above with the neighbour
        // shoot standing — the cactus leans into it.
        if !world.tile(num, num2 - 1).is_some_and(|t| t.active())
            && !world.tile(num, num2 - 2).is_some_and(|t| t.active())
            && !world.tile(num + num7, num2 - 1).is_some_and(|t| t.active())
            && world
                .tile(num - num7, num2 - 1)
                .is_some_and(|t| t.active() && t.kind == 80)
        {
            let idx = world.index(num, num2 - 1);
            // `:57338-57344` — merge the active bit + type onto the existing
            // cell (wall/liquid/slope survive), not a whole-`Tile` replace (B7).
            world.tiles[idx].kind = 80;
            world.tiles[idx].flags |= FLAG_ACTIVE;
            copy_paint_and_coating(world, idx, src_idx);
            // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57343`).
            square_tile_frame_growth(world, num, num2 - 1, rng, &mut sink);
        }
        return;
    }
    if num6 == 0 {
        if world.tile(num, num2 - 1).is_none_or(|t| !t.active()) {
            let idx = world.index(num, num2 - 1);
            // `:57277-57282` — merge the active bit + type (B7).
            world.tiles[idx].kind = 80;
            world.tiles[idx].flags |= FLAG_ACTIVE;
            copy_paint_and_coating(world, idx, src_idx);
            // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57282`).
            square_tile_frame_growth(world, num, num2 - 1, rng, &mut sink);
        }
        return;
    }
    // The fork arms (:57273-57336): the side shoots and the tip.
    let mut flag = false;
    let mut flag2 = false;
    if world
        .tile(num, num2 - 1)
        .is_some_and(|t| t.active() && t.kind == 80)
    {
        if !world.tile(num - 1, num2).is_some_and(|t| t.active())
            && !world.tile(num - 2, num2 + 1).is_some_and(|t| t.active())
            && !world.tile(num - 1, num2 - 1).is_some_and(|t| t.active())
            && !world.tile(num - 1, num2 + 1).is_some_and(|t| t.active())
            && !world.tile(num - 2, num2).is_some_and(|t| t.active())
        {
            flag = true;
        }
        if !world.tile(num + 1, num2).is_some_and(|t| t.active())
            && !world.tile(num + 2, num2 + 1).is_some_and(|t| t.active())
            && !world.tile(num + 1, num2 - 1).is_some_and(|t| t.active())
            && !world.tile(num + 1, num2 + 1).is_some_and(|t| t.active())
            && !world.tile(num + 2, num2).is_some_and(|t| t.active())
        {
            flag2 = true;
        }
    }
    let num12 = rng.next_max(3);
    if num12 == 0 && flag {
        let idx = world.index(num - 1, num2);
        // `:57305-57309` — merge the active bit + type (B7).
        world.tiles[idx].kind = 80;
        world.tiles[idx].flags |= FLAG_ACTIVE;
        copy_paint_and_coating(world, idx, src_idx);
        // `WorldGen.SquareTileFrame(num - 1, num2)` (`:57309`).
        square_tile_frame_growth(world, num - 1, num2, rng, &mut sink);
    } else if num12 == 1 && flag2 {
        let idx = world.index(num + 1, num2);
        // `:57316-57320` — merge the active bit + type (B7).
        world.tiles[idx].kind = 80;
        world.tiles[idx].flags |= FLAG_ACTIVE;
        copy_paint_and_coating(world, idx, src_idx);
        // `WorldGen.SquareTileFrame(num + 1, num2)` (`:57320`).
        square_tile_frame_growth(world, num + 1, num2, rng, &mut sink);
    } else if num6 < rng.next_range(2, 8)
        && world
            .tile(num - 1, num2 - 1)
            .is_none_or(|t| !t.active() || t.kind != 80)
        && world
            .tile(num + 1, num2 - 1)
            .is_none_or(|t| !t.active() || t.kind != 80)
        && world.tile(num, num2 - 1).is_none_or(|t| !t.active())
    {
        let idx = world.index(num, num2 - 1);
        // `:57326-57331` — merge the active bit + type (B7).
        world.tiles[idx].kind = 80;
        world.tiles[idx].flags |= FLAG_ACTIVE;
        copy_paint_and_coating(world, idx, src_idx);
        // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57331`).
        square_tile_frame_growth(world, num, num2 - 1, rng, &mut sink);
    }
}

/// `WorldGen.SolidTile` (`:70872-70893`) — the growth module's own copy of the
/// tile-only solidity test (the shared `worldgen` module is crate-private).
fn growth_solid(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        Some(t) => {
            t.active()
                && (t.kind as usize) < crate::tiledata::TILE_COUNT
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
                && !t.half_brick()
                && t.slope() == 0
                && !t.inactive()
        }
        // C# `SolidTile(i, j)` (`WorldGen.cs:70872-70893`): an in-world NULL
        // Tile returns true, an OUT-OF-RANGE index throws into the `catch` and
        // returns FALSE. The port's dense array has no in-world null, so
        // `None` (the out-of-world cell only) maps to false — the indexed
        // arm (M/G2-3; the sibling `edit::solid_tile` agrees).
        None => false,
    }
}

/// `WorldGen.GetWaterDepth` (`:58945-58963`): the liquid column above the
/// floor under `(x, y)` — the solid walk down, then the liquid count back up.
fn water_depth(world: &World, x: i32, y: i32) -> i32 {
    let mut num = y;
    while !growth_solid(world, x, num) {
        num += 1;
        if num > world.height - 1 {
            return 0;
        }
    }
    num -= 1;
    let mut num2 = num;
    while world.tile(x, num2).is_some_and(|t| t.liquid > 0)
        && !growth_solid(world, x, num2)
    {
        num2 -= 1;
    }
    num - num2
}

/// `WorldGen.CountGrowingPlantTiles` (`:58965-58979`): the tiles of `kind` in
/// the `[x-range, x+range] × [y-range*3, y+range*3]` box.
fn count_growing_plant_tiles(world: &World, x: i32, y: i32, range: i32, kind: u16) -> i32 {
    let mut num = 0;
    for i in (x - range)..=(x + range) {
        for j in (y - range * 3)..=(y + range * 3) {
            if world.tile(i, j).is_some_and(|t| t.active() && t.kind == kind) {
                num += 1;
            }
        }
    }
    num
}

/// `Tile.CopyPaintAndCoating(other)` (`Tile.cs:867-872`): copies the block
/// paint colour plus the block Glow (fullbright) and Echo bits — NOT the
/// source's slope and NOT the source's WALL paint/coatings. The port's packed
/// `meta` keeps slope in its low three bits, so `set_paint` preserves the
/// freshly written tile's own slope; the destination's wall fields stay put
/// (the old whole-`extras` copy leaked the source's wall paint and wall
/// coatings and never copied the Glow bit — B13). `dst`/`src` are world
/// indices.
pub(crate) fn copy_paint_and_coating(world: &mut World, dst: usize, src: usize) {
    let paint = world.tiles[src].paint();
    let glow = world.tiles[src].fullbright_block();
    let echo = world.extras_at(src) & 0x20 != 0;
    world.tiles[dst].set_paint(paint);
    if glow {
        world.tiles[dst].flags |= FLAG_FULLBRIGHT;
    } else {
        world.tiles[dst].flags &= !FLAG_FULLBRIGHT;
    }
    let wall_and_coating = world.extras_at(dst);
    world.set_extras_at(
        dst,
        if echo {
            wall_and_coating | 0x20
        } else {
            wall_and_coating & !0x20
        },
    );
}

/// `WorldGen.PlaceBamboo` (`:58981-59037`): one bamboo stalk on the jungle
/// grass / bamboo under `(x, y)` — the wall/surface guard, the water-depth
/// window (2..5), the density gates and the write. Returns whether a stalk
/// landed.
pub(crate) fn place_bamboo(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) -> bool {
    place_bamboo_sink(world, x, y, rng, None)
}

/// [`place_bamboo`] with the growth-kill sink threaded (A05-0098): the
/// `PlaceBamboo` tail `SquareTileFrame(x, y)` (`:59033`) hands its `CheckBamboo`
/// kill record to the caller's sink instead of discarding the drops.
fn place_bamboo_sink(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn GrowthSink>,
) -> bool {
    let min_depth = 2;
    let max_depth = 5;
    let num3 = rng.next_range(1, 21);
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    if tile.wall > 0 && (y as f64) <= world.world_surface {
        return false;
    }
    if tile.active() && tile.kind == 314 {
        return false;
    }
    let below = world.tile(x, y + 1).map(|t| (t.active(), t.kind));
    let Some((below_active, below_kind)) = below else {
        return false;
    };
    if below_active && matches!(below_kind, 571 | 60) {
        let depth = water_depth(world, x, y);
        if depth < min_depth || depth > max_depth {
            return false;
        }
        let mut num4 = count_growing_plant_tiles(world, x, y, 5, 571);
        let mut i = 1;
        if below_kind == 571 {
            loop {
                // `:59007-59009`: `for (; !SolidTile(x, y + i); i++)`. The
                // walk is bounded by the world height (with `SolidTile`
                // mapping an out-of-world index to false the C# would spin;
                // M/G2-3).
                if y + i >= world.height || growth_solid(world, x, y + i) {
                    break;
                }
                i += 1;
            }
            if i + num4 / rng.next_range(1, 21) > num3 {
                return false;
            }
        } else {
            num4 += 25;
        }
        if num4 + i * 2 > rng.next_range(40, 61) {
            return false;
        }
        // `:59024-59033` — `cache = tile2.BlockColorAndCoating()` (tile2 =
        // the cell BELOW), then `frameX = 0; frameY = 0; slope(0);
        // halfBrick(false); UseBlockColors(cache); SquareTileFrame(x, y)`
        // (C2-10). The old port kept the stale frames/half-brick and copied
        // no paint.
        let color = grass::block_color_at(world, x, y + 1);
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 571;
            // `active(active: true)` MERGES the active bit (`:59026`) — the old
            // whole-byte assignment wiped the actuator / inactive / wire /
            // liquid bits on the target (B16).
            t.flags |= FLAG_ACTIVE;
            t.flags &= !FLAG_HALF_BRICK;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_slope(0);
        }
        grass::use_block_colors(world, x, y, color);
        square_tile_frame_growth(world, x, y, rng, &mut sink);
        return true;
    }
    false
}

/// `TileID.Sets.IsVine` (`TileID.cs:531`) — the vine kinds the density count
/// reads.
const IS_VINE: &[u16] = &[52, 382, 62, 115, 205, 528, 636, 638];

/// `Main.tileDungeon` (`Main.cs:8278-8283`) — the six dungeon bricks the
/// runtime dungeon-origin recovery probes look for.
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// The `Main.dungeonX/dungeonY` runtime-recovery probe (B10): when the entrance
/// anchor is still unknown and this cell is a dungeon brick whose three rows
/// above (`j-3..=j-1`, `i-1..=i+1`) are all non-solid (`SolidTile3`), publish
/// the anchor. The caller passes the world-surface / rock-layer row gate. The
/// C# sentinel is `-1` (`< 0`); the port's is `0` (`world.rs`), hence `> 0`.
fn try_discover_dungeon_origin(world: &mut World, i: i32, j: i32) {
    if world.dungeon_x > 0 && world.dungeon_y > 0 {
        return;
    }
    let kind = match world.tile(i, j) {
        Some(t) => t.kind,
        None => return,
    };
    if !TILE_DUNGEON.contains(&kind) {
        return;
    }
    let mut open = true;
    for x in (i - 1)..=(i + 1) {
        for y in (j - 3)..=(j - 1) {
            if crate::stray::solid_tile3(world, x, y) {
                open = false;
            }
        }
    }
    if open {
        world.dungeon_x = i;
        world.dungeon_y = j;
    }
}

/// `Collision.CanHitLine`'s blocking test for one cell (`Collision.cs:696`,
/// `:740`, `:768`): `!inActive() && active() && tileSolid[type] &&
/// !tileSolidTop[type]`. Out-of-world (`None`) counts as blocking because the
/// C# null arm returns `false` from the whole walk.
fn can_hit_cell_blocks(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        Some(t) => {
            t.active()
                && !t.inactive()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        }
        // C# `Main.tile[...] == null` returns `false` from `CanHitLine`; treat
        // the missing cell as blocking so the walk bails the same way.
        None => true,
    }
}

/// `Collision.CanHitLine` (`Collision.cs:590-780`) for the two 1×1 boxes the
/// vine walker passes (`:46024-46058`): the box centres are the tile coords
/// (`:592-595`). This is the C# DDA — a 3-cell perpendicular band per step
/// (`:674-717` vertical moves, `:718-761` horizontal) — not a single-cell
/// walk, and it ignores actuated tiles (B12).
fn can_hit_line(world: &World, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    // `:596-627` — clamp the two box centres into `Main.tile`'s bounds. Mirror
    // the C# `<= 1` / `>= max` order (not `i32::clamp`, which would panic when a
    // tiny test world has `height - 40 < 1`).
    let mut num = x1;
    if num <= 1 {
        num = 1;
    }
    if num >= world.width {
        num = world.width - 1;
    }
    let mut num2 = y1;
    if num2 <= 1 {
        num2 = 1;
    }
    if num2 >= world.height - 40 {
        num2 = world.height - 40;
    }
    let mut num3 = x2;
    if num3 <= 1 {
        num3 = 1;
    }
    if num3 >= world.width {
        num3 = world.width - 1;
    }
    let mut num4 = y2;
    if num4 <= 1 {
        num4 = 1;
    }
    if num4 >= world.height - 40 {
        num4 = world.height - 40;
    }
    let num5 = (num - num3).abs() as f32;
    let num6 = (num2 - num4).abs() as f32;
    if num5 == 0.0 && num6 == 0.0 {
        return true;
    }
    // `:628-654` — the per-axis step ratios.
    let (num7, num8) = if num5 == 0.0 || num6 == 0.0 {
        (
            if num5 == 0.0 { 0.0 } else { 1.0 },
            if num6 == 0.0 { 0.0 } else { 1.0 },
        )
    } else if num5 > num6 {
        (num5 / num6, 1.0)
    } else {
        (1.0, num6 / num5)
    };
    let mut num9 = 0.0f32;
    let mut num10 = 0.0f32;
    let mut num11 = if num2 < num4 { 2 } else { 1 };
    let mut num12 = num5 as i32;
    let mut num13 = num6 as i32;
    let num14 = (num3 - num).signum();
    let num15 = (num4 - num2).signum();
    let mut flag = false;
    let mut flag2 = false;
    loop {
        match num11 {
            2 => {
                num9 += num7;
                let num17 = num9 as i32;
                num9 -= num17 as f32;
                for _ in 0..num17 {
                    if can_hit_cell_blocks(world, num, num2 - 1)
                        || can_hit_cell_blocks(world, num, num2)
                        || can_hit_cell_blocks(world, num, num2 + 1)
                    {
                        return false;
                    }
                    if num12 == 0 && num13 == 0 {
                        flag = true;
                        break;
                    }
                    num += num14;
                    num12 -= 1;
                    if num12 == 0 && num13 == 0 && num17 == 1 {
                        flag2 = true;
                    }
                }
                if num13 != 0 {
                    num11 = 1;
                }
            }
            _ => {
                num10 += num8;
                let num16 = num10 as i32;
                num10 -= num16 as f32;
                for _ in 0..num16 {
                    if can_hit_cell_blocks(world, num - 1, num2)
                        || can_hit_cell_blocks(world, num, num2)
                        || can_hit_cell_blocks(world, num + 1, num2)
                    {
                        return false;
                    }
                    if num12 == 0 && num13 == 0 {
                        flag = true;
                        break;
                    }
                    num2 += num15;
                    num13 -= 1;
                    if num12 == 0 && num13 == 0 && num16 == 1 {
                        flag2 = true;
                    }
                }
                if num12 != 0 {
                    num11 = 2;
                }
            }
        }
        // `:763-771` — the cell the walk is on.
        if can_hit_cell_blocks(world, num, num2) {
            return false;
        }
        if flag || flag2 {
            return true;
        }
    }
}

/// `WorldGen.GrowMoreVines` (`:46024-46058`): the vine-density cap around
/// `(x, y)` — the ±4/±6/±10 box's vine count, the LOS-weighted accumulation
/// below the source and the 60 budget (÷5 on the mushroom vine 528).
/// W4-g83d vine-retire keep-one: `pub(crate)` for `vine_growth`'s delegate
/// (its former self-contained re-port retired — contract §10.3).
pub(crate) fn grow_more_vines(world: &World, x: i32, y: i32) -> bool {
    if x < 30 || y < 30 || x >= world.width - 30 || y >= world.height - 30 {
        return false;
    }
    let (lo_x, lo_y, hi_y, mut num4) = (4, 6, 10, 60);
    if world.tile(x, y).is_some_and(|t| t.kind == 528) {
        num4 /= 5;
    }
    let mut num5 = 0;
    for i in (x - lo_x)..=(x + lo_x) {
        for j in (y - lo_y)..=(y + hi_y) {
            // C# `TileID.Sets.IsVine[Main.tile[i, j].type]` (`:46043`) — the
            // TYPE membership only; the active bit is not read (inactive
            // vine-type cells still count toward the density budget).
            if world.tile(i, j).is_some_and(|t| IS_VINE.contains(&t.kind)) {
                num5 += 1;
                if j > y && can_hit_line(world, x, y, i, j) {
                    let weight = if world.tile(i, j).is_some_and(|t| t.kind == 528) {
                        20
                    } else {
                        2
                    };
                    num5 += (j - y) * weight;
                }
                if num5 > num4 {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
pub(crate) static VINE_ARM_CALLS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// `UpdateWorld_UndergroundTile`'s vine arms (`:74131-74623`): the jungle,
/// mushroom, corrupt, crimson and ash families grow their vine one row below
/// at the vanilla odds (the 1/5 jungle arm, the 70/7 odds for the rest,
/// 7 when the tile is already the vine kind), behind the free-below gate, the
/// 10-row look-up through the family grass and `GrowMoreVines`' density.
///
/// C2-4 — the C# gates are AND-chains, so the draw order is part of the
/// behaviour: the 60/62 arm evaluates `Next(5)` and `GrowMoreVines` BEFORE
/// the free-below read, while every other family evaluates `GrowMoreVines`
/// first and the 70/7 odds only after the free-below gate. The free-below
/// gate is `!active() && !anyLava()` — water does not block the vine and is
/// kept on the write. The write copies paint/coating and re-frames.
///
/// Returns `true` when the C# arm's own `else if` condition HELD (the whole
/// `&&` chain up to `GrowMoreVines`, short-circuit order included): the
/// dispatcher's chain then stops there. `false` means the chain falls through
/// to the next stage — for 60/62 that is the `Next(80)` 444 arm (`:74323`).
pub(crate) fn grow_vine_arm(world: &mut World, i: i32, j: i32, rng: &mut UnifiedRandom) -> bool {
    // C2-2 witness: count the arm invocations per pick (test-only seam).
    #[cfg(test)]
    VINE_ARM_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some((active, kind)) = world.tile(i, j).map(|t| (t.active(), t.kind)) else {
        return false;
    };
    // C2-4/GR2-2: NO source-slope gate. The C# `else if` chain has none; the
    // source's own `bottomSlope` only aborts the 10-row look-up AFTER the
    // family draws (`:74138-74142`), so the draws must happen either way.
    if !active {
        return false;
    }
    // `(grass, vine, gated)` per family (`:74131-74623`); `gated` marks the
    // 60/62 arm whose `Next(5)` sits in the `&&` chain BEFORE GrowMoreVines.
    let (grass, vine, gated) = match kind {
        60 | 62 => (60, 62, true),
        633 | 638 => (633, 638, false),
        70 | 528 => (70, 528, false),
        661 | 636 => (661, 636, false),
        662 | 205 => (662, 205, false),
        _ => return false,
    };
    // The C# `else if` condition itself (short-circuit: the 60/62 arm draws
    // `Next(5)` BEFORE `GrowMoreVines`, every other family calls
    // `GrowMoreVines` first). `false` = the chain continues to the NEXT
    // `else if` (`:74323` for a 62 pick).
    let gate = if gated {
        // `:74131`: `(type==60||type==62) && genRand.Next(5)==0 && GrowMoreVines`
        if rng.next_max(5) != 0 {
            return false;
        }
        grow_more_vines(world, i, j)
    } else {
        // `:74163`/`:74203`/...: `(family) && GrowMoreVines` first.
        grow_more_vines(world, i, j)
    };
    if !gate {
        return false;
    }
    // `!tile[i, j+1].active() && !tile[i, j+1].anyLava()` (`:74133` etc.):
    // lava only. Water does NOT block the vine (the C# keeps it untouched).
    let below_ok = world.tile(i, j + 1).is_some_and(|t| {
        !t.active()
            && !(t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
    });
    if !below_ok {
        return true;
    }
    if !gated {
        // `:74167-74172`/`:74207-74212`: the per-family odds sit INSIDE the
        // gate; 7 when the source is already the vine kind (638/528/636/205).
        let odds = if kind == vine { 7 } else { 70 };
        if rng.next_max(odds) != 0 {
            return true;
        }
    }
    // The 10-row look-up: the family grass below (a bottom slope aborts).
    let mut flag = false;
    let mut n = j;
    while n > j - 10 {
        let t = world.tile(i, n);
        if t.is_some_and(|t| t.bottom_slope()) {
            flag = false;
            break;
        }
        if t.is_some_and(|t| t.active() && t.kind == grass && !t.bottom_slope()) {
            flag = true;
            break;
        }
        n -= 1;
    }
    if !flag {
        return true;
    }
    // `CopyPaintAndCoating(source)` copies the block paint/Glow/Echo only —
    // not the source's slope and not its wall paint (B13).
    let si = world.index(i, j);
    if let Some(t) = world.tile_mut(i, j + 1) {
        t.kind = vine;
        t.flags |= FLAG_ACTIVE;
    }
    let di = world.index(i, j + 1);
    if gated {
        // `:74154-74155`: `SquareTileFrame` BEFORE `CopyPaintAndCoating`.
        crate::edit::square_tile_frame_default(world, i, j + 1, rng);
        copy_paint_and_coating(world, di, si);
    } else {
        // `:74193-74194` (and the 70/528, 661/636, 662/205 twins):
        // `CopyPaintAndCoating` BEFORE `SquareTileFrame`.
        copy_paint_and_coating(world, di, si);
        crate::edit::square_tile_frame_default(world, i, j + 1, rng);
    }
    // W4-g83 contract §2: the port-only `frame_important[vine] = true` write
    // is DROPPED at wiring — no C# `Main.tileFrameImportant` write exists for
    // the 8 vine kinds (`Main.cs` census); the flag mis-routed placed vines
    // away from `reframe_area`'s cosmetic pass and the `CheckVines` dispatch
    // now admits them through the explicit `is_vine` gate exception.
    true
}

/// `AnchorValid(tile, AnchorType.SolidTile)` (`WorldGen.cs:52378`) — the
/// 444 arm's anchor probe: an `nactive` solid block that is not a solid-top,
/// not `tileNoAttach` (`Main.tileNoAttach` -> [`crate::torch::no_attach_pub`])
/// and a full block (the slope/half-brick test stands in for
/// `blockType() == 0`).
fn anchor_solid_tile(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !crate::torch::no_attach_pub(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    })
}

/// `WorldGen.CountNearBlocksTypes(i, j, 20, 1, 444) > 0` (`:70320-70360`) for
/// the single kind 444: the active 444 cells in the clamped ±`radius` box.
fn count_near_444(world: &World, i: i32, j: i32, radius: i32) -> i32 {
    let x0 = (i - radius).clamp(0, world.width - 1);
    let x1 = (i + radius).clamp(0, world.width - 1);
    let y0 = (j - radius).clamp(0, world.height - 1);
    let y1 = (j + radius).clamp(0, world.height - 1);
    let mut count = 0;
    for x in x0..=x1 {
        for y in y0..=y1 {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 444) {
                count += 1;
            }
        }
    }
    count
}

/// `UpdateWorld_UndergroundTile`'s jungle-vine 444 arm
/// (`WorldGen.cs:74323-74395`) — the `else if` stage the port lacked: a
/// 60/62 pick whose 1/5 + `GrowMoreVines` condition failed draws
/// `genRand.Next(80)` and, on a hit outside a player's line of sight, writes
/// the 2×2 vine body 444 on the anchor row above.
///
/// The `!PlayerLOS(i, j)` half (`:70199-70214`, the player-box intersection)
/// is evaluated by the caller (`underground_nactive_arms`) through
/// [`crate::tree::player_los`] on the `players` roster threaded from
/// [`update_world_underground_tile_ts`] (`&[]` = the historical no-LOS
/// default). Each `KillTile(m, n)` sweep record rides the caller's `kills`
/// queue (C# `KillTile(m, n)` default `noItem: false`, `:74376`).
fn grow_jungle_vines_444(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn GrowthSink>,
) {
    // `:74326-74330`: the anchor row — `j` for the 62 body, one lower for 60.
    let mut num15 = j;
    if world.tile(i, j).is_some_and(|t| t.kind == 60) {
        num15 += 1;
    }
    // `:74325-74361`: the two-column box clear (anchor + 2×2 body).
    let mut flag6 = true;
    for k in i..i + 2 {
        let num16 = num15 - 1;
        if !anchor_solid_tile(world, k, num16)
            || world.tile(k, num16).is_some_and(|t| t.bottom_slope())
        {
            flag6 = false;
        }
        if world
            .tile(k, num16)
            .is_some_and(|t| t.liquid > 0 || crate::edit::wall_house(t.wall))
        {
            flag6 = false;
        }
        if !flag6 {
            break;
        }
        for l in num15..num15 + 2 {
            // `:74348`: `(active && (!tileCut || type == 444)) || anyLava`.
            let blocked = world.tile(k, l).is_some_and(|t| {
                (t.active()
                    && (!crate::tileobject::tile_cut(t.kind) || t.kind == 444))
                    || (t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
            });
            if blocked {
                flag6 = false;
                break;
            }
        }
        if !flag6 {
            break;
        }
    }
    // `:74362-74365`: an existing 444 body within the ±20 box vetoes.
    if flag6 && count_near_444(world, i, j, 20) > 0 {
        flag6 = false;
    }
    if !flag6 {
        return;
    }
    // `:74368-74379`: the slope/half-brick clear on the anchor row and the
    // `KillTile(m, n)` sweep across the 2×2 body (default drops — the records
    // ride the caller's growth-kill queue).
    for m in i..i + 2 {
        if let Some(t) = world.tile_mut(m, num15 - 1) {
            t.set_slope(0);
            t.flags &= !FLAG_HALF_BRICK;
        }
        for n in num15..num15 + 2 {
            if world.tile(m, n).is_some_and(|t| t.active()) {
                if let Some(kill) = crate::edit::kill_tile(world, m, n, false, rng) {
                    if let Some(sink) = kills.as_mut() {
                        sink.kill(world, rng, kill);
                    }
                }
            }
        }
    }
    // `:74380-74389`: the 2×2 write with the `(n-i)*18` / `(n-num15)*18`
    // frames.
    for x in i..i + 2 {
        for y in num15..num15 + 2 {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = 444;
                t.frame_x = ((x - i) * 18) as i16;
                t.frame_y = ((y - num15) * 18) as i16;
            }
        }
    }
}

/// `WorldGen.CountNearBlocksTypes(i, j, 20, 1, 485) > 0` (`:70320-70360`)
/// for the single kind 485: the cap-1 scan returns on the first active 485
/// in the ±`radius` clamped box.
fn count_near_485(world: &World, i: i32, j: i32, radius: i32) -> i32 {
    let x0 = (i - radius).clamp(0, world.width - 1);
    let x1 = (i + radius).clamp(0, world.width - 1);
    let y0 = (j - radius).clamp(0, world.height - 1);
    let y1 = (j + radius).clamp(0, world.height - 1);
    for x in x0..=x1 {
        for y in y0..=y1 {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 485) {
                return 1;
            }
        }
    }
    0
}

/// `UpdateWorld_UndergroundTile`'s 396 (sandstone) arm body
/// (`WorldGen.cs:74396-74477`): the `Next(80)` roll and the `!PlayerLOS` gate
/// short-circuit in the caller; this body runs the 2-column anchor/upper-body
/// guard, the ±20 485 count, the 3-cell free column check, the `Next(4)` style
/// + the 1/100 751 promotion (`style = 0`), the `PlaceTile(i, j - 1, 485|751,
/// mute: true, forced: false, -1, style)` write, and the 3×2
/// `CopyPaintAndCoating` sweep from the 396 source.
///
/// `485` places through `edit::place_object` (the C# `PlaceObject` arm,
/// `:60319-60322` and the desert.rs precedent). `751`'s `PlaceTile` arm is
/// `Place2x2` (`:60792-60794`), which checks/writes the 2×2 box at columns
/// `i-1..i`, rows `j-2..j-1` with support at `(i-1..i, j)`; it routes through
/// [`crate::worldgen::place_2x2`] with the `SquareTileFrame(i, j - 1)` tail
/// (`:60858`), after both genRand rolls have already been consumed.
fn grow_sandstone_485_arm(world: &mut World, i: i32, j: i32, rng: &mut UnifiedRandom) {
    let mut flag7 = true;
    let num19 = j - 1;
    for k in i..i + 2 {
        let num21 = num19 + 1;
        if !anchor_solid_tile(world, k, num21)
            || world.tile(k, num21).is_some_and(|t| t.top_slope())
        {
            flag7 = false;
        }
        if world
            .tile(k, num21)
            .is_some_and(|t| t.liquid > 0 || crate::edit::wall_house(t.wall))
        {
            flag7 = false;
        }
        if !flag7 {
            break;
        }
        for l in (num19 - 2)..num19 {
            let blocked = world.tile(k, l).is_some_and(|t| {
                (t.active() && (!crate::tileobject::tile_cut(t.kind) || t.kind == 485))
                    || (t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
            });
            if blocked {
                flag7 = false;
            }
            if !flag7 {
                break;
            }
        }
        if !flag7 {
            break;
        }
    }
    if flag7 && count_near_485(world, i, j, 20) > 0 {
        flag7 = false;
    }
    if !flag7 {
        return;
    }
    let mut flag8 = true;
    for num23 in [-1i32, -2, -3] {
        if world.tile(i, j + num23).is_some_and(|t| t.active()) {
            flag8 = false;
            break;
        }
    }
    if !flag8 {
        return;
    }
    let mut num24: u16 = 485;
    let mut style = rng.next_max(4);
    if rng.next_max(100) == 0 {
        num24 = 751;
        style = 0;
    }
    if num24 == 751 {
        // `:60792-60794` — `PlaceTile(i, j - 1, 751)` routes to `Place2x2`.
        crate::worldgen::place_2x2(world, i, j - 1, 751, 0);
    } else {
        // A06-0046 — `PlaceObject` draws its CanPlace roll and Place's
        // KillTile/SlopeTile records on the active `Main.rand` (`rng`).
        let _ = crate::edit::place_object_with_landed_rng(
            world, i, j - 1, 485, style, -1, -1, rng,
        );
    }
    if world
        .tile(i, j - 1)
        .is_some_and(|t| t.active() && t.kind == num24)
    {
        // `:60858` — the `PlaceTile` common tail `SquareTileFrame(i, j - 1)`:
        // for 485 `PlaceObject` already ran its own frame (`:51967`), so this
        // is the SECOND call (A05-0097); for 751 `Place2x2` never frames and
        // this is the only call.
        let _ = crate::edit::square_tile_frame_default(world, i, j - 1, rng);
        let si = world.index(i, j);
        for num25 in 0..3 {
            for num26 in [0i32, -1] {
                let (x, y) = (i + num25, j - 1 + num26);
                if world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == num24)
                {
                    let di = world.index(x, y);
                    copy_paint_and_coating(world, di, si);
                }
            }
        }
    }
}

/// `WorldGen.GrowSpike` (:45919-46023): the thorn bushes on the evil/jungle
/// grass. The 4-neighbour density gate, the Next(4) directional walk, the
/// landing cell empty with <=2 spike neighbours and a spike within the
/// diamond radius 7 standing on the land type, then the plant.
pub fn grow_spike(
    world: &mut World,
    i: i32,
    j: i32,
    spike_type: u16,
    land_type: u16,
    rng: &mut UnifiedRandom,
) {
    // The "converted grass" map (`:45922-45929`): 23 ↔ 661 and 199 ↔ 662;
    // any other `landType` leaves the C# `-1` — no second id matches. The
    // port carries `u16::MAX` as that sentinel (0 would collide with dirt).
    let converted: u16 = match land_type {
        23 => 661,
        199 => 662,
        _ => u16::MAX,
    };
    let spike_neighbours = |x: i32, y: i32| -> i32 {
        [(1i32, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter(|&&(dx, dy)| {
                world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.active() && t.kind == spike_type)
            })
            .count() as i32
    };
    let Some(t) = world.tile(i, j) else {
        return;
    };
    let num4 = spike_neighbours(i, j);
    if num4 >= 3 && t.kind != land_type && t.kind != converted {
        return;
    }
    let (num2, num3) = match rng.next_max(4) {
        0 => (i, j - 1),
        1 => (i, j + 1),
        2 => (i - 1, j),
        _ => (i + 1, j),
    };
    if world.tile(num2, num3).is_some_and(|t| t.active()) {
        return;
    }
    if spike_neighbours(num2, num3) >= 2 {
        return;
    }
    let num5 = 7;
    let mut flag = false;
    'outer: for k in (num2 - num5)..(num2 + num5) {
        for l in (num3 - num5)..(num3 + num5) {
            if (k - num2).abs() * 2 + (l - num3).abs() < 9
                && world.tile(k, l).is_some_and(|t| {
                    t.active() && (t.kind == land_type || t.kind == converted)
                })
                && world
                    .tile(k, l - 1)
                    .is_some_and(|t| t.active() && t.kind == spike_type && t.liquid == 0)
            {
                flag = true;
                break 'outer;
            }
        }
    }
    if !flag {
        return;
    }
    // `Main.tile[..].type = spikeType; active(active: true)` (`:46013-46014`)
    // — the C# writes the kind and the active bit on the EXISTING tile, so
    // the frame/liquid survive; the port's whole-Tile replacement zeroed
    // them (M5-SPREAD-2c).
    if let Some(t) = world.tile_mut(num2, num3) {
        t.kind = spike_type;
        t.flags |= FLAG_ACTIVE;
    }
    // `CopyPaintAndCoating(Main.tile[i, j])` (`:46015`) — the block
    // paint/Glow/Echo rides from the seed tile; the destination's slope and
    // wall fields are kept (the old whole-`meta` copy also cloned the source
    // slope — B13).
    let si = world.index(i, j);
    let di = world.index(num2, num3);
    copy_paint_and_coating(world, di, si);
    // `WorldGen.SquareTileFrame` (`:46016`) — on the caller's ACTIVE genRand
    // stream (W4-g83 contract §2: the growth tick's UpdateWorldGen stream;
    // the framing dispatch's seaweed tip re-rolls draw it).
    crate::edit::square_tile_frame_gen(world, num2, num3, rng);
    // No `frame_important[32]/[352]` write: C#'s `Main.tileFrameImportant`
    // census never marks thorns (`Main.cs:7366-7730`), and the write made the
    // kind frame-important world-wide for the session (B8). The port's
    // `square_tile_frame` already special-cases the spike/vine kinds.
}

fn overworld_mushroom_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
) {
    // `:74271`: the entry guard binds the overworld switch too.
    if !overworld::in_world_10(world, i, j) {
        return;
    }
    // `if (!Main.tile[i, j].inActive())` (`:75536`).
    if !world.tile(i, j).is_some_and(|t| t.inactive()) {
        // The plant-71 roll (`:75540-75551`): the free cell above, Next(10).
        if !world.tile(i, min_j).is_some_and(|t| t.active()) && rng.next_max(10) == 0 {
            // `PlaceTile(i, minJ, 71, mute: true)`'s prologue
            // `Clear(Tile | TilePaint | Slope)` (`:60070-60073`): the target
            // is inactive, so the stale kind/frames/paint/Glow/Echo/slope/
            // half-brick are wiped BEFORE the arm's support gate — a refused
            // placement still clears (A05-0173; wall, liquid and wiring
            // survive).
            if let Some(t) = world.tile_mut(i, min_j) {
                t.kind = 0;
                t.frame_x = 0;
                t.frame_y = 0;
                t.set_paint(0);
                t.set_slope(0);
                t.flags &= !(FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
            }
            world.set_invisible_block(i, min_j, false);
            // The below-gate (active, flat, type 70) then
            // `frameX = Next(5) * 18` (`:60248-60276`).
            let below_ok = min_j + 1 < world.height
                && world.tile(i, min_j + 1).is_some_and(|t| {
                    t.active() && t.slope() == 0 && !t.half_brick() && t.kind == 70
                });
            if below_ok {
                // `:60253-60256` — `if (j > Main.worldSurface) point =
                // PlaceCatTail(i, j);`: below the surface the cattail climb is
                // tried FIRST (no draw); only an out-of-world point falls
                // through to the `Next(5)*18` mushroom write (G/G3-3).
                let mut point = (-1i32, -1i32);
                if (min_j as f64) > world.world_surface {
                    point = underground_tail::place_cat_tail_with_rng(
                        world, i, min_j, rng, reborrow_sink(&mut sink),
                    );
                }
                let in_world_point = point.0 >= 0
                    && point.1 >= 0
                    && point.0 < world.width
                    && point.1 < world.height;
                if !in_world_point {
                    let fx = (rng.next_max(5) * 18) as i16;
                    let di = world.index(i, min_j);
                    // `:60271-60273` — the Clear above already reset the
                    // target; the arm writes active/type/frameX.
                    let t = &mut world.tiles[di];
                    t.flags |= FLAG_ACTIVE;
                    t.flags &= !FLAG_HALF_BRICK;
                    t.kind = 71;
                    t.frame_x = fx;
                    t.frame_y = 0;
                    t.set_slope(0);
                }
                // `PlaceTile`'s active tail (`:60852-60858`): whenever
                // `(i, min_j)` is active after the arm — the 71 written above
                // OR the 519 `PlaceCatTail` can land on the same cell — it
                // runs `SquareTileFrame(i, min_j)` (71 → PlantCheck
                // `:86743-86751`; 519 → CheckCatTail) BEFORE the growth-level
                // paint copy (`:75545`) — audit 4 c28111 / A05-0095.
                if world.tile(i, min_j).is_some_and(|t| t.active()) {
                    let _ = crate::edit::square_tile_frame_default(world, i, min_j, rng);
                }
                if world.tile(i, min_j).is_some_and(|t| t.active()) {
                    // `CopyPaintAndCoating(Main.tile[i, j])` (`:75545`).
                    let si = world.index(i, j);
                    let di = world.index(i, min_j);
                    copy_paint_and_coating(world, di, si);
                }
                // `Main.tileFrameImportant[71]` is a boot static (`Main.cs:7380`)
                // — the C# growth arm never writes it (F5); the port's
                // `boot_statics` already marks 71.
            }
        }
        // The tree roll (`:75552-75559`): Next(300), then `PlayerLOS(i, j)`
        // and `TryGrowingTreeByType(5, i, j)` (non-short-circuit `&`: the grow
        // runs regardless of LOS; the gate only suppresses
        // `TreeGrowFXCheck(i, j - 1)`).
        if rng.next_max(300) == 0
            && crate::growth::trees::try_growing_tree_by_type_runtime(world, 5, i, j, rng)
        {
            // `if (Main.netMode == 2) NetMessage.SendTileSquare(-1, i - 1,
            // j - num2, 3, num2)` (`:30551-30554`).
            if let Some((sx, sy, sw, sh)) = trees::grown_tree_tile_square(world, i, j) {
                if let Some(sink) = sink.as_deref_mut() {
                    sink.tile_square(world, rng, sx, sy, sw, sh);
                }
            }
            // `TreeGrowFXCheck(i, j - 1)` (`:75557`, A05-0174).
            if crate::tree::player_los(i, j, players)
                && crate::tree::tree_grow_fx_check(world, i, j - 1).is_some()
            {
                if let Some(sink) = sink.as_deref_mut() {
                    sink.tree_grow_fx(world, rng, i, j - 1);
                }
            }
        }
    }
    // The 3×3 mud→mushroom-grass scan (`:75561-75582`). `color5` is the
    // growth cell's colour cache (`:75562`); the converted cell takes it and
    // re-frames (`:75572`, the SECOND SquareTileFrame after the `:76056` one
    // inside `SpreadGrass`). `flag11` latches the host broadcast (`:75578`).
    let color = grass::block_color_at(world, i, j);
    let mut flag11 = false;
    for num23 in min_i..max_i {
        for num24 in min_j..max_j {
            if (i != num23 || j != num24)
                && world
                    .tile(num23, num24)
                    .is_some_and(|t| t.active() && t.kind == 59)
            {
                grass::spread_grass_colored(world, num23, num24, 59, 70, color, rng, reborrow_sink(&mut sink));
                // `:75570-75574`: caller-side reframe + flag latch (A05-0014).
                if world.tile(num23, num24).is_some_and(|t| t.kind == 70) {
                    decorations::square_tile_frame_runtime(
                        world, num23, num24, true, rng, reborrow_sink(&mut sink),
                    );
                    flag11 = true;
                }
            }
        }
    }
    // `:75578-75581`: `if ((Main.netMode == 2) & flag11)
    // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, origin (i - 1,
    // j - 1); the sink relays it on the host only.
    if flag11 {
        if let Some(sink) = reborrow_sink(&mut sink) {
            sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
        }
    }
}

pub fn update_world_overground_tile(
    world: &mut World,
    x: i32,
    y: i32,
    day_time: bool,
    raining: bool,
    max_raining: f32,
    wind_speed: f32,
    rng: &mut UnifiedRandom,
) {
    // The standalone entry keeps the historical always-spread default and
    // assumes the life fruit's NPC may be alive (`A03-P1-1`/`A03-GR3-4`: the
    // two real seam values are threaded by `update_world_ts`).
    update_world_overground_tile_ts(
        world, x, y, day_time, raining, max_raining, wind_speed, true, true, rng, None, None,
    )
}

/// [`update_world_overground_tile`] with the `TrySpawningTownNPC` walker seam
/// (W4-d119 escalation 1): `ts` carries the gate's statics + the shared
/// spawn-request queue. `None` keeps the pure world walk (the landed
/// behaviour — every tr-core test passes `None`).
///
/// `allowed_to_spread` is `WorldGen.AllowedToSpreadInfections`
/// (`WorldGen.cs:70462`): the `hardUpdateWorld` gate reads it on EVERY pick,
/// the journey `StopBiomeSpreadPower` included (`A03-P1-1`).
/// `life_fruit_alive` is `NPC.AnyNPCs(262)`, the 655 kill gate
/// (`:72860`, `A03-GR3-4`; tile 655 = `TileID.PlanteraThorns`,
/// `TileID.cs:1747`, NPC 262 = `NPCID.Plantera`, `NPCID.cs:11595`).
#[allow(clippy::too_many_arguments)]
pub fn update_world_overground_tile_ts(
    world: &mut World,
    x: i32,
    y: i32,
    day_time: bool,
    raining: bool,
    max_raining: f32,
    wind_speed: f32,
    allowed_to_spread: bool,
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    ts: Option<&mut TownSpawnWalker<'_>>,
    kills: Option<&mut dyn GrowthSink>,
) {
    update_world_overground_tile_ts_players(
        world, x, y, day_time, raining, max_raining, wind_speed, allowed_to_spread,
        life_fruit_alive, rng, ts, kills, &[], 0,
    );
}

/// [`update_world_overground_tile_ts`] with the `PlayerLOS` roster and
/// `Main.netMode` threaded for the runtime sapling arms' `PlayerLOS ->
/// TreeGrowFXCheck` tail (`WorldGen.cs:73661-73664`) and `netMode == 1`
/// refusal (`:73619-73622`). `&[]` / `0` is the historical single-player
/// default.
#[allow(clippy::too_many_arguments)]
pub fn update_world_overground_tile_ts_players(
    world: &mut World,
    x: i32,
    y: i32,
    day_time: bool,
    raining: bool,
    max_raining: f32,
    wind_speed: f32,
    allowed_to_spread: bool,
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    mut ts: Option<&mut TownSpawnWalker<'_>>,
    // The growth-kill loot seam (C1-2's root): every growth-path `KillTile`
    // returns a `TileKill`; the caller-owned sink resolves its drops inline
    // at the C# kill point on the `UpdateWorldGen` stream (audit c25115).
    // `None` keeps the pure world walk (every tr-core test passes `None`).
    mut kills: Option<&mut dyn GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
    net_mode: u8,
) {
    // The clamped window (`:72836-72855`, fdedf9776:710-721): the C# clamps
    // the +/-1 box to the 10-tile margin BEFORE any arm.
    let min_i = (x - 1).max(10);
    let max_i = (x + 2).min(world.width - 10);
    let min_j = (y - 1).max(10);
    let max_j = (y + 2).min(world.height - 10);
    // ---- Pre-`nactive` chain (`:72860-72962`) ----
    // `:72860-72867`: `if (Main.tile[i, j].type == 655 && !NPC.AnyNPCs(262))`
    // — a NON-`else` `if`: the thorns are killed (default drops, queued
    // like every other growth kill) and the 85/alch/beach chain below still
    // runs on the re-read cell. The NPC presence is the caller's seam
    // (`life_fruit_alive`; tr-core owns no NPC store) — the old port parked
    // the whole arm (`A03-GR3-4`).
    if world.tile(x, y).is_some_and(|t| t.kind == 655) && !life_fruit_alive {
        if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    }
    let Some((active, inactive, kind)) =
        world.tile(x, y).map(|t| (t.active(), t.inactive(), t.kind))
    else {
        return;
    };
    if kind == 85 {
        // `:72868-72871`: the tombstone `TryGrowingAbigailsFlower`.
        try_growing_abigails_flower(world, x, y, rng, reborrow_sink(&mut kills));
    } else if TILE_ALCH.contains(&kind) {
        // `:72872-72875`: `GrowAlch`; the walk continues (the tile is
        // `nactive`, so the nactive block below still runs — the C#
        // `else if` only gates the pre-chain against the beach arm).
        // The drowned-herb `KillTile` record goes into the growth-kill sink
        // (C# `KillTile(x, y)` drops with `noItem = false`).
        if let Some(kill) = grow_alch(world, x, y, day_time, raining, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    } else if !active {
        // `:72876-72950`: the beach shell pile. `grow_shell_pile_outcome`
        // carries the `j < worldSurface+10` / beach-x / inactive gates itself,
        // so a non-beach cell draws nothing. An existing 324 above the sand
        // makes the C# `return` abort the whole tile update (F6).
        if grow_shell_pile_outcome(world, x, y, wind_speed, max_raining, raining, rng)
            == ShellPile::AbortTile
        {
            return;
        }
    }
    // `:72951`/`:72959`: the C# re-reads `Main.tile[i, j].type` live; the
    // beach shell arm above may have written 81/324 on this cell (c3037).
    let kind = world.tile(x, y).map(|t| t.kind).unwrap_or(kind);
    // `:72951-72958`: the sakura/willow sapling or its grown tile standing on
    // evil grass is killed (the TYPE-only below-gate — an actuated evil grass
    // still kills). C# does NOT return; a killed cell is inactive below.
    if matches!(kind, 595 | 615 | 596 | 616)
        && world
            .tile(x, y + 1)
            .is_some_and(|t| matches!(t.kind, 199 | 23))
    {
        // `WorldGen.KillTile(i, j)` (`:72951-72953`, default `noItem = false`):
        // the drop record must reach the caller's queue (the C1-2 loot seam);
        // flipping only the active bit lost the drop and the kill side effects
        // (F7).
        if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    }
    // `:72959-72962`: the bamboo arm — the bamboo 571 or the jungle grass 60
    // with liquid above, at `Next(5)`, when the cell above is free and — for
    // the jungle grass — at `Next(30)`.
    let above_kind = world.tile(x, y - 1).map(|t| (t.active(), t.kind, t.liquid));
    let bamboo = match above_kind {
        Some((_, _, liquid)) if kind == 60 && liquid > 0 => true,
        Some(_) if kind == 571 => true,
        _ => false,
    };
    if bamboo && rng.next_max(5) == 0 {
        let above_free = world
            .tile(x, y - 1)
            .is_some_and(|t| !t.active() || matches!(t.kind, 61 | 74 | 518));
        // `:72959` — the `Next(30)` is only evaluated after the "above is
        // free" clause passes (C# short-circuit); drawing it first consumed an
        // extra roll on an occupied cell (B4).
        if above_free && (kind != 60 || rng.next_max(30) == 0) {
            place_bamboo_sink(world, x, y - 1, rng, reborrow_sink(&mut kills));
        }
    }

    // Re-read after the pre-arms (`:72963` reads the live type/active).
    let kind_now = world.tile(x, y).map(|t| t.kind).unwrap_or(0);
    let active_now = world.tile(x, y).is_some_and(|t| t.active());
    let liquid_now = world.tile(x, y).map(|t| t.liquid).unwrap_or(0);

    // `:72963-73020`: the 518/519 / liquid>32 / nactive if-else chain.
    if kind_now == 518 {
        // `:72965-72972`: the lily-pad self-check. Kill when the cell dried,
        // when the water is deep and the cell above is solid, or when the
        // cell above is a wet active tile; else `CheckLilyPad`.
        let solid_above = crate::edit::solid_tile(world, x, y - 1);
        let above = world.tile(x, y - 1).copied().unwrap_or_default();
        if liquid_now == 0
            || (liquid_now / 16 >= 9 && solid_above)
            || (above.liquid > 0 && above.active())
        {
            // `WorldGen.KillTile(i, j)` (`:72967`, default `noItem = false`):
            // the record must reach the caller's queue like every other
            // growth kill (`A03-GR3-1` — the "no loot queue" note was stale).
            if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                if let Some(sink) = kills.as_mut() {
                    sink.kill(world, rng, kill);
                }
            }
        } else {
            // `WorldGen.CheckLilyPad` (`:59800-59907` / the `:72975` call):
            // the raw-table solid closure is the C# `tileSolid`/`solidTop`
            // walk. Its own `KillTile` records ride the same sink.
            if let Some(kill) = crate::edit::check_lily_pad(
                world,
                x,
                y,
                |k| crate::tiledata::TILE_SOLID.has(k),
                rng,
            ) {
                if let Some(sink) = kills.as_mut() {
                    sink.kill(world, rng, kill);
                }
            }
        }
    } else if kind_now == 519 {
        // `:72978-72985`: `CheckCatTail`, then (still active) a `Next(8)`
        // roll runs one `GrowCatTail` step and a second validity sweep.
        check_cat_tail(world, x, y, rng, reborrow_sink(&mut kills));
        if world.tile(x, y).is_some_and(|t| t.active()) && rng.next_max(8) == 0 {
            grow_cat_tail(world, x, y, rng, reborrow_sink(&mut kills));
            check_cat_tail(world, x, y, rng, reborrow_sink(&mut kills));
        }
    } else if liquid_now > 32 {
        // `:72987-73020`: the liquid arm.
        if active_now {
            if crate::tiledata::SET_SLOWLY_DIES_IN_WATER.has(kind_now) {
                // `:72991-72997`: the water-death `WorldGen.KillTile(i, j)`
                // (default `noItem = false`) — the record goes to the caller's
                // sink at the kill point (the C1-2 loot seam).
                if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                    if let Some(sink) = kills.as_mut() {
                        sink.kill(world, rng, kill);
                    }
                }
            } else if kind_now == 60 {
                // `:72999-73002`: `UpdateWorld_GrassGrowth(underground: false)`.
                overworld::overworld_jungle_growth(
                    world, x, y, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills), players,
                );
            } else if kind_now == 226 {
                overworld::overworld_jungle_plant_growth(world, x, y, min_j, rng, reborrow_sink(&mut kills));
            }
        } else if rng.next_max(600) == 0 {
            // `:73004-73010`: `PlaceTile(i, j, 518)` → `PlaceLilyPad`
            // (`:59631-59638`, `:59086-59200`): the depth/wall/density
            // validation, the `Next(2)`+style frame rolls and the pad on the
            // water-surface cell (not the pick cell).
            let _ = crate::worldgen::place_lily_pad(world, x, y, rng);
        } else if rng.next_max(600) == 0 {
            // `:73012-73019`: `PlaceTile(i, j, 519)` → `PlaceCatTail`
            // (`:59221-59336`): the column/depth/wall validation and the
            // stalk on the ground cell.
            let _ = underground_tail::place_cat_tail_with_rng(
                world, x, y, rng, reborrow_sink(&mut kills),
            );
        }
    } else if active_now && !inactive {
        // ---- The `nactive` block (`:73021-73296`) ----
        // `:73023`: the hard-mode infection arm (`hardUpdateWorld`). The
        // journey `AllowedToSpreadInfections` gates it on every surface pick
        // (`:70462`, `A03-P1-1`) — the old literal `true` ignored the power.
        crate::spread::hard_update_world_gated(
            world,
            x,
            y,
            hard_mode_world_updates(world),
            world.downed_plant_boss,
            allowed_to_spread,
            rng,
        );
        // `:73024-73031`: the dye-plant head — one `Main.rand.Next(3000)` on
        // every `nactive` pick, the exotic arm at `Next(15000)`.
        if rng.next_max(3000) == 0 {
            plant_dye_sink(world, x, y, false, rng, reborrow_sink(&mut kills));
        } else if world.hard_mode
            && ((x as f64) < world.width as f64 * 0.4 || (x as f64) > world.width as f64 * 0.6)
            && rng.next_max(15000) == 0
        {
            plant_dye_sink(world, x, y, true, rng, reborrow_sink(&mut kills));
        }
        // C# re-reads `Main.tile[i, j].type` live after `hardUpdateWorld` and
        // `plantDye` (`:73032`, `:73039`, `:73046`, `:73094`, `:73105`,
        // `:73142`, `:73149`, `:73160`): the infection spread can convert the
        // picked cell itself (offset (0,0) is drawn, `:70472-70473`), so the
        // pre-`nactive` snapshot is stale — shadow it with the live kind
        // (audit 4 c28114/c28116).
        let kind_now = world.tile(x, y).map(|t| t.kind).unwrap_or(kind_now);
        // `:73032-73276`: the type chain (an `else if` ladder).
        if kind_now == 80 {
            // `:73032-73038`.
            if rng.next_max(15) == 0 {
                grow_cactus_sink(world, x, y, rng, reborrow_sink(&mut kills));
            }
        } else if kind_now == 529 {
            // `:73039-73045`: the sea-oat water check + `Next(20)`. The
            // `KillTile(x, y)` inside CheckSeaOat rides `rng` and the caller's
            // kill queue (`:58922`).
            if check_sea_oat_runtime(world, x, y, rng, reborrow_sink(&mut kills))
                && rng.next_max(20) == 0
            {
                grow_sea_oat_runtime(world, x, y);
            }
        } else if crate::tiledata::SET_CONVERSION_SAND.has(kind_now) {
            // The Conversion.Sand arm (:73046-73093).
            let num3 = (y - 1).max(10);
            if world.tile(x, num3).is_some_and(|t| !t.active()) {
                if rng.next_max(25) == 0 {
                    place_oasis_plant_runtime(
                        world,
                        x,
                        num3,
                        530,
                        rng,
                        reborrow_sink(&mut kills),
                    );
                }
                if rng.next_max(20) != 0 || !plant_sea_oat_runtime(world, x, num3, rng) {
                    if x < OCEAN_DISTANCE || x > world.width - OCEAN_DISTANCE {
                        if rng.next_max(500) == 0 {
                            let num9 = 7;
                            let num10 = 6;
                            let mut num11 = 0;
                            for n in (x - num9)..=(x + num9) {
                                for m in (num3 - num9)..=(num3 + num9) {
                                    if world
                                        .tile(n, m)
                                        .is_some_and(|t| t.active() && t.kind == 81)
                                    {
                                        num11 += 1;
                                    }
                                }
                            }
                            let full_water = (0..5).all(|d| {
                                world
                                    .tile(x, num3 - d)
                                    .is_some_and(|t| t.liquid == u8::MAX)
                            });
                            if num11 < num10 && full_water {
                                let above_free =
                                    world.tile(x, num3 - 1).is_some_and(|t| !t.active());
                                let below_ok = world.tile(x, num3 + 1).is_some_and(|t| {
                                    t.active()
                                        && crate::tiledata::TILE_SOLID.has(t.kind)
                                        && t.slope() == 0
                                        && !t.half_brick()
                                });
                                if above_free && below_ok {
                                    // `PlaceTile(i, num3, 81, mute: true)`
                                    // (`:73079`): the 81 arm draws
                                    // `frameX = 26 * genRand.Next(6)` and
                                    // writes active/type (`:60813-60817`),
                                    // then `SquareTileFrame` runs. The old
                                    // hand write pinned frameX to 0 and drew
                                    // nothing (`A03-GR4-1`).
                                    let fx = (26 * rng.next_max(6)) as i16;
                                    // `PlaceTile`'s prologue `Clear(Tile |
                                    // TilePaint | Slope)` on the inactive target
                                    // (`:60070-60073`): resets the stale slope/
                                    // half-brick/frameY AND the block paint/Glow/
                                    // Echo coating (`Tile.cs:744-790`,
                                    // `:904-909`), then `case 81` sets frameX/
                                    // active/type (`:60813-60817`).
                                    if let Some(t) = world.tile_mut(x, num3) {
                                        t.flags |= FLAG_ACTIVE;
                                        t.flags &= !FLAG_HALF_BRICK;
                                        t.kind = 81;
                                        t.frame_x = fx;
                                        t.frame_y = 0;
                                        t.set_slope(0);
                                        t.set_paint(0);
                                        t.flags &= !FLAG_FULLBRIGHT;
                                    }
                                    world.set_invisible_block(x, num3, false);
                                    // `WorldGen.SquareTileFrame(i, num3)`
                                    // (`:60858`) — the 3×3 reframe runs on the
                                    // active `genRand` (`Main.rand`, `:4349`),
                                    // not the fresh-seed legacy stream.
                                    crate::edit::square_tile_frame_default(
                                        world, x, num3, rng,
                                    );
                                }
                            }
                        }
                    } else if x > BEACH_DISTANCE + 20
                        && x < world.width - BEACH_DISTANCE - 20
                        && rng.next_max(300) == 0
                    {
                        grow_cactus_sink(world, x, y, rng, reborrow_sink(&mut kills));
                    }
                }
            }
        } else if kind_now == 530 {
            // `:73094-73104`: the oasis plant kills itself on a failed check.
            // C# `WorldGen.KillTile(i, j)` (default `noItem = false`) — the
            // record goes to the caller's sink at the kill point.
            if !oasis_plant_water_check(world, x, y, true) {
                if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                    if let Some(sink) = kills.as_mut() {
                        sink.kill(world, rng, kill);
                    }
                }
            }
        } else if matches!(kind_now, 147 | 161 | 163 | 164 | 200) {
            // `:73105-73141`: the tight ice/snow plants.
            if rng.next_max(10) == 0
                && !world.tile(x, y + 1).is_some_and(|t| t.active())
                && !world.tile(x, y + 2).is_some_and(|t| t.active())
            {
                let mut num15 = 0;
                for num16 in (x - 3)..(x + 4) {
                    for row in [y, y + 1, y + 2, y + 3] {
                        if world
                            .tile(num16, row)
                            .is_some_and(|t| t.active() && t.kind == 165)
                        {
                            num15 += 1;
                        }
                    }
                }
                if num15 < 2 {
                    crate::worldgen::place_tight(world, rng, x, y + 1, false);
                    crate::edit::square_tile_frame_default(world, x, y + 1, rng);
                }
            }
        } else if kind_now == 254 {
            // `:73142-73148`: the pumpkin growth behind `Next((frameX+10)/10)`.
            let frame_x = world.tile(x, y).map(|t| t.frame_x).unwrap_or(0) as i32;
            let denom = ((frame_x + 10) / 10).max(1);
            if rng.next_max(denom) == 0 {
                grow_pumpkin(world, x, y);
            }
        } else if matches!(kind_now, 78 | 380 | 579) {
            // `:73149-73159`: the free cell above takes `PlaceTile(i, num3, 3)`
            // (`:60104-60178`): `IsFitToPlaceFlowerIn` (the pot is directly
            // below, so the 78/380/579 planter arm), the `NextFromList` style
            // (+`Next(3)` multiples) and `frameX = style*18`.
            let above = (y - 1).max(10);
            if !world.tile(x, above).is_some_and(|t| t.active()) && rng.next_max(2) == 0 {
                overworld::place_flower_tile_sink(world, x, above, 3, rng, reborrow_sink(&mut kills));
                // `:60852-60858` — `PlaceTile`'s active tail
                // `SquareTileFrame(i, num3)` (A05-0096), then the host
                // `SendTileSquare(-1, i, num3)` (`:73154-73157`).
                if world.tile(x, above).is_some_and(|t| t.active()) {
                    decorations::square_tile_frame_runtime(
                        world, x, above, true, rng, reborrow_sink(&mut kills),
                    );
                    if let Some(sink) = reborrow_sink(&mut kills) {
                        sink.tile_square(world, rng, x, above, 1, 1);
                    }
                }
            }
        }
        // The grass-growth pass (`:73160-73175`) — `TileID.Sets.SpreadOverground`.
        let grass_pass = matches!(
            kind_now,
            2 | 23 | 199 | 60 | 70 | 109 | 226 | 633 | 661 | 662 | 32 | 352 | 477 | 492
        );
        if grass_pass {
            let allowed = world.allowed_to_spread_infections;
            match kind_now {
                70 => overworld_mushroom_growth(
                    world, x, y, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills), players,
                ),
                60 => {
                    overworld::overworld_jungle_growth(
                        world, x, y, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills), players,
                    )
                }
                226 => overworld::overworld_jungle_plant_growth(world, x, y, min_j, rng, reborrow_sink(&mut kills)),
                633 => overworld::overworld_ash_growth(
                    world, x, y, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills),
                ),
                _ => overworld::overworld_grass_growth(
                    world, x, y, min_i, max_i, min_j, max_j, allowed, rng, reborrow_sink(&mut kills),
                ),
            }
            // The thorn arms (`:73163-73174`): C# re-reads the live type after
            // `UpdateWorld_GrassGrowth` (`:73163`) before the `Next(3)` roll
            // (audit 4 c28116).
            let type_now = world.tile(x, y).map(|t| t.kind).unwrap_or(kind_now);
            if (type_now == 32 || type_now == 352) && rng.next_max(3) == 0 {
                if type_now == 32 {
                    grow_spike(world, x, y, 32, 23, rng);
                } else {
                    grow_spike(world, x, y, 352, 199, rng);
                }
            }
        }
        // The moss arm (`:73176-73236`) — after the grass pass.
        if crate::tiledata::TILE_MOSS.has(kind_now)
            || crate::tiledata::SET_TILE_MOSS_BRICK.has(kind_now)
        {
            grow_moss_arm(world, x, y, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills));
        }
        // The sapling arms (`:73237-73257`): `AttemptToGrowTreeFromSapling`
        // runs its `flag && PlayerLOS(x, y)` -> `TreeGrowFXCheck(x, y)` tail
        // (`WorldGen.cs:73661-73664`) through the FX entry + growth sink.
        let mut sapling_fx: Vec<(i32, i32)> = Vec::new();
        let mut sapling_grew = false;
        if kind_now == 20 && rng.next_max(20) == 0 {
            sapling_grew |= trees::attempt_grow_tree_from_sapling_fx(
                world, x, y, false, 0, false, net_mode, players, &mut sapling_fx, rng,
            );
        }
        if (kind_now == 595 || kind_now == 615) && rng.next_max(5) == 0 {
            sapling_grew |= trees::attempt_grow_tree_from_sapling_fx(
                world, x, y, false, 0, false, net_mode, players, &mut sapling_fx, rng,
            );
        }
        // The grow bodies' `if (Main.netMode == 2) SendTileSquare(-1, …)`
        // tail (`WorldGen.cs:30551-30554` / `:31145-31148` / `:27479`), sent
        // BEFORE the `TreeGrowFXCheck` follow-up (`:73661-73664`).
        if sapling_grew {
            if let Some((sx, sy, sw, sh)) = trees::grown_tree_tile_square(world, x, y) {
                if let Some(sink) = reborrow_sink(&mut kills) {
                    sink.tile_square(world, rng, sx, sy, sw, sh);
                }
            }
        }
        if let Some(sink) = reborrow_sink(&mut kills) {
            for (fx_x, fx_y) in sapling_fx {
                sink.tree_grow_fx(world, rng, fx_x, fx_y);
            }
        }
        // `:73258-73268`: the plain grass 3 blooms into the plant 73.
        if kind_now == 3 && rng.next_max(20) == 0 {
            if world.tile(x, y).map(|t| t.frame_x).unwrap_or(0) != 144 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 73;
                }
            }
        }
        // `:73269-73276`: the hallowed grass 110 blooms into 113.
        if kind_now == 110 && rng.next_max(20) == 0 {
            if world.tile(x, y).map(|t| t.frame_x).unwrap_or(0) < 144 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 113;
                }
            }
        }
        // `:73277-73295` — the runtime dungeon-origin recovery (B10).
        if (y as f64) < world.world_surface {
            try_discover_dungeon_origin(world, x, y);
        }
    } else {
        // `:73297-73304`: the inactive/actuated `else` — the web arm (wall 62,
        // dry) then `TrySpawningTownNPC`. The C# calls the walker for BOTH
        // arms (an actuated pick too), not just the inactive one (C2-17).
        if world.tile(x, y).is_some_and(|t| t.wall == 62 && t.liquid == 0) {
            grow_web(world, x, y, rng, reborrow_sink(&mut kills));
        }
        try_spawning_town_npc_inline(
            world,
            x,
            y,
            ts.as_deref_mut(),
            reborrow_sink(&mut kills),
            rng,
        );
    }
    // `:73305-73309`: the infection wall arms run for EVERY pick (C2-6).
    if world.allowed_to_spread_infections {
        spread_grass_walls(world, 3, x, y, rng, reborrow_sink(&mut kills));
        spread_desert_walls(world, 3, x, y, rng, reborrow_sink(&mut kills));
    }
    // `:73310-73610`: the overground vine chain — `nactive`-only, on the live
    // cell (a prior arm may have killed or replaced it).
    if world.tile(x, y).is_some_and(|t| t.active() && !t.inactive()) {
        crate::vine_growth::grow_overground_vines(world, x, y, rng);
    }
    // `:72804-72807` — the Don't-Starve watering tail (X-C2-3). The C#
    // short-circuits, so `Next(200)` is consumed for every pick on a
    // non-remix Don't-Starve world, BEFORE the `maxRaining >= 0.2` test.
    if !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE)
    {
        let roll = rng.next_max(200) as f32;
        if roll < 100.0 * max_raining && max_raining >= 0.2 {
            dont_starve_try_watering_tile(
                world,
                x,
                y,
                wind_speed,
                rng,
                reborrow_sink(&mut kills),
            );
        }
    }
}

/// `WorldGen.DontStarveTryWateringTile` (`WorldGen.cs:73734-73745`): a
/// water-dying object that the rain reaches (not sheltered), is not wired and
/// is not a toggleable light is killed (default drop).
fn dont_starve_try_watering_tile(
    world: &mut World,
    x: i32,
    y: i32,
    wind_speed: f32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn GrowthSink>,
) {
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    // `:72930` — `tile.active() && TileObjectData.CheckWaterDeath(tile)`.
    if !t.active() || !crate::tileobject::check_water_death(&t) {
        return;
    }
    // `:72930` — `!WorldGen.IsSafeFromRain(x, y)`.
    if crate::rain_line::is_safe_from_rain(world, x, y, wind_speed) {
        return;
    }
    // `:72930` — `!WorldGen.HasAnyWireNearby(x, y, 0)`.
    if has_any_wire_nearby(world, x, y, 0) {
        return;
    }
    // `:72930` — `!WorldGen.TryToggleLight(x, y, false, skipWires: false)`:
    // a torch/campfire is switched off instead of killed. The campfire
    // validation kills mismatched cells (`WorldGen.cs:38330` `KillTile`, default
    // drops); forward those drops through the growth-kill sink instead of
    // discarding the local Vec (audit 4 c28120/c28121).
    let mut drops = Vec::new();
    if crate::wiring::try_toggle_light(world, x, y, Some(false), None, &mut drops, rng) {
        if !drops.is_empty() {
            if let Some(sink) = kills.as_mut() {
                let kill = crate::edit::TileKill {
                    object_drops: drops,
                    ..Default::default()
                };
                sink.kill(world, rng, kill);
            }
        }
        return;
    }
    // `:72932` — `WorldGen.KillTile(x, y)` (default `noItem = false`): the
    // record goes to the caller's sink at the kill point (C1-2's loot seam).
    if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
        if let Some(sink) = kills.as_mut() {
            sink.kill(world, rng, kill);
        }
    }
}

/// `WorldGen.HasAnyWireNearby` (`WorldGen.cs:72940-72958`): any of the four
/// wire channels in the clamped `boxSpread` square.
fn has_any_wire_nearby(world: &World, source_x: i32, source_y: i32, box_spread: i32) -> bool {
    use crate::wiring::WireColor;
    let min_x = (source_x - box_spread).clamp(0, world.width - 1);
    let max_x = (source_x + box_spread).clamp(0, world.width - 1);
    let min_y = (source_y - box_spread).clamp(0, world.height - 1);
    let max_y = (source_y + box_spread).clamp(0, world.height - 1);
    for i in min_x..=max_x {
        for j in min_y..=max_y {
            if world.wires.get(i, j, WireColor::Red)
                || world.wires.get(i, j, WireColor::Blue)
                || world.wires.get(i, j, WireColor::Green)
                || world.wires.get(i, j, WireColor::Yellow)
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.ValidAnchorForMultiDirectionalTile` (`WorldGen.cs:60894-60909`)
/// — the 129/149 shard frame gate's per-direction probe, read exactly like
/// `worldgen/spider_gem_moss.rs:1196` (direction 0 = the cell ABOVE via
/// `SolidTileAllowTopSlope`, 1 = below, 2 = left, 3 = right). Local copy: the
/// spider-gem twin is module-private, promoting it is a cross-file edit.
fn valid_anchor_for_multi_directional_tile(
    world: &World,
    x: i32,
    y: i32,
    direction: i32,
) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if crate::tiledata::SET_BOULDERS.has(t.kind) || t.kind == 10 {
        return false;
    }
    match direction {
        0 => crate::edit::solid_tile_allow_top_slope(world, x, y),
        1 => crate::edit::solid_tile_allow_bottom_slope(world, x, y),
        2 => crate::edit::solid_tile_allow_left_slope(world, x, y),
        3 => crate::edit::solid_tile_allow_right_slope(world, x, y),
        _ => false,
    }
}

/// `WorldGen.CheckAndAdjustMultiDirectionalTile` (`WorldGen.cs:60911-60963`):
/// the four anchor captures (above → `num2`, below → `num`, left → `num3`,
/// right → `num4`), then the priority below(0) → left(2) → right(3) →
/// above(1), each requiring the captured kind to be solid and NOT solid-top.
/// `None` = no anchor (`PlaceTile`'s 129 arm then places NOTHING).
fn check_and_adjust_multi_directional_tile(world: &World, x: i32, y: i32) -> Option<i32> {
    // `InWorld(i, j, 2)`.
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    let capture = |ax: i32, ay: i32, dir: i32| -> i32 {
        if valid_anchor_for_multi_directional_tile(world, ax, ay, dir) {
            world.tile(ax, ay).map(|t| t.kind as i32).unwrap_or(-1)
        } else {
            -1
        }
    };
    let above = capture(x, y - 1, 0);
    let below = capture(x, y + 1, 1);
    let left = capture(x - 1, y, 2);
    let right = capture(x + 1, y, 3);
    let solid_not_top = |kind: i32| {
        kind >= 0
            && crate::tiledata::TILE_SOLID.has(kind as u16)
            && !crate::tiledata::TILE_SOLID_TOP.has(kind as u16)
    };
    if solid_not_top(below) {
        return Some(0);
    }
    if solid_not_top(left) {
        return Some(2);
    }
    if solid_not_top(right) {
        return Some(3);
    }
    if solid_not_top(above) {
        return Some(1);
    }
    None
}

/// The crystal-shard PLACEMENT body of `hardUpdateWorld`
/// (`WorldGen.cs:70367-70408`): the 4-dir neighbour must be empty, the
/// radius-6 density stays under 2, the style `Next(18)` (the big shard
/// `18 + Next(6)` at 1/50). The HEAD gates (the shard-stone kind, the
/// rock-layer/remix depth, the `Next(5)` roll) live at the
/// `hard_update_world` call site (`:70367`) — the C# short-circuits them
/// into the arm's condition; this fn assumes they passed.
///
/// The write is `PlaceTile(i, j, 129, ..., style)` (`:70405`): the prologue
/// clears the inactive target, the 129 arm runs
/// `CheckAndAdjustMultiDirectionalTile` FIRST (`:60911-60963`, placing
/// nothing when no anchor qualifies) and `SquareTileFrame` maps the anchor
/// direction to the frame row 0/18/54/36 (`:86571-86599`).
pub fn grow_crystal_shards(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    let Some(t) = world.tile(x, y) else {
        return;
    };
    if !t.active() || !CAN_GROW_CRYSTAL_SHARDS.contains(&t.kind) {
        return;
    }
    // `:70367-70384`: the 4-dir pick — 0 left, 1 right, 2/3 down (the C#'s
    // `default: num3 = ((num != 0) ? 1 : -1)` resolves to +1 for both —
    // the shards never grow upward).
    let (dx, dy) = match rng.next_max(4) {
        0 => (-1, 0),
        1 => (1, 0),
        _ => (0, 1),
    };
    let (nx, ny) = (x + dx, y + dy);
    if world.tile(nx, ny).is_some_and(|t| t.active()) {
        return;
    }
    // `:70386-70398`: the radius-6 density scan for the existing shards
    // (tile 129).
    let mut count = 0;
    for k in (x - 6)..=(x + 6) {
        for l in (y - 6)..=(y + 6) {
            if world
                .tile(k, l)
                .is_some_and(|t| t.active() && t.kind == 129)
            {
                count += 1;
            }
        }
    }
    if count >= 2 {
        return;
    }
    // `:70400-70403`: the style — the big shards 18..=23 at 1/50.
    let mut style = rng.next_max(18);
    if rng.next_max(50) == 0 {
        style = 18 + rng.next_max(6);
    }
    // `PlaceTile(..., 129)`'s 129 arm gate (`:60277-60287`): no qualifying
    // anchor neighbour = the shard is NOT placed (no draws).
    let Some(direction) = check_and_adjust_multi_directional_tile(world, nx, ny) else {
        return;
    };
    // `TileFrame`'s 129/149 arm (`:86579-86594`): the anchor direction picks
    // the frame row (below 0, above 18, left 54, right 36).
    let frame_y = match direction {
        0 => 0i16,
        1 => 18,
        2 => 54,
        _ => 36,
    };
    // `PlaceTile`'s prologue `Clear(Tile | TilePaint | Slope)` on the
    // inactive target, then active/type/frameX (`:60813-60817`): the Clear's
    // `ClearBlockPaintAndCoating` (`Tile.cs:904-909`) resets the paint AND the
    // Glow/Echo coating — `fullbrightBlock(false)` + `invisibleBlock(false)`
    // (audit 4 c28124/c28125; same clear as the 81 arm above).
    if let Some(t) = world.tile_mut(nx, ny) {
        t.flags |= FLAG_ACTIVE;
        t.flags &= !FLAG_HALF_BRICK;
        t.kind = 129;
        t.frame_x = (style * 18) as i16;
        t.frame_y = frame_y;
        t.set_slope(0);
        t.set_paint(0);
        t.flags &= !FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(nx, ny, false);
    // `PlaceTile`'s 129 arm calls `SquareTileFrame(i, j)` (`:60285`, and the
    // active tail `:60858` calls it again — the second pass re-derives the
    // same row, idempotent here): the 3×3 `TileFrame` walk runs the 129/149
    // `CheckAndAdjustMultiDirectionalTile` arm (`:86571-86600`) and reframes
    // the 8 neighbours, which the hand write skipped (audit 4 c28123).
    let _ = crate::edit::square_tile_frame_default(world, nx, ny, rng);
}

/// `UpdateWorld`'s growth loops (`:72320-72394`): the overground
/// `3e-5 · rate` picks (×1.5 raining) with the alch-seed gate, then the
/// underground `1.5e-5 · rate` picks (the port's slice runs the same herb
/// pass — the underground arms are GROWTH-2). Returns the picks made (the
/// diagnostics).
pub fn update_world(
    world: &mut World,
    day_rate: i32,
    raining: bool,
    freeze_time: bool,
    // `WorldGen.AllowedToSpreadInfections` (`WorldGen.cs:72270-72275`): true
    // unless the journey `StopBiomeSpreadPower` is enabled. The underground
    // dispatcher's infection rows and wall arms read it.
    allowed_to_spread: bool,
    day_time: bool,
    max_raining: f32,
    wind_speed: f32,
    rng: &mut UnifiedRandom,
) -> u32 {
    update_world_ts(
        world, day_rate, raining, freeze_time, allowed_to_spread, day_time,
        max_raining, wind_speed, rng, None, None,
    )
}

/// [`update_world`] with the `TrySpawningTownNPC` walker seam (W4-d119
/// escalation 1): `ts` threads the gate's statics + the shared spawn-request
/// queue through both pick loops. `None` keeps the pure world walk.
///
/// A03-A1-4: this single-`raining` entry is the COMPAT wrapper — it feeds the
/// one flag to both C# readers (`Main.raining` for the Don't-Starve fill and
/// `Main.IsItRaining` for the ×1.5 pick budget). [`update_world_ts_split`]
/// carries the two apart; the app must switch to it (`app.rain.is_raining()`
/// vs `app.rain.is_it_raining()`). It also assumes a live life-fruit NPC
/// (`life_fruit_alive = true`, the historical "never kill 655" behaviour).
#[allow(clippy::too_many_arguments)]
pub fn update_world_ts(
    world: &mut World,
    day_rate: i32,
    raining: bool,
    freeze_time: bool,
    allowed_to_spread: bool,
    day_time: bool,
    max_raining: f32,
    wind_speed: f32,
    rng: &mut UnifiedRandom,
    ts: Option<&mut TownSpawnWalker<'_>>,
    kills: Option<&mut dyn GrowthSink>,
) -> u32 {
    update_world_ts_split(
        world,
        day_rate,
        raining,
        raining,
        freeze_time,
        allowed_to_spread,
        day_time,
        max_raining,
        wind_speed,
        true,
        rng,
        ts,
        kills,
    )
}

/// [`update_world_ts`] with the two weather flags split (A03-A1-4) and the
/// life-fruit NPC predicate (A03-GR3-4) — the C# reads
/// `Main.IsItRaining` (`cloudAlpha > 0f`, `Main.cs:2796`) for the overground
/// ×1.5 budget (`WorldGen.cs:72330`) and `Main.raining` (the event toggle)
/// for the Don't-Starve/FTW rain fill (`:72344`). One flag cannot serve both.
///
/// `players` is empty here: the historical no-LOS default (`PlayerLOS`
/// returns false, so the 444/396 underground arms always run their body).
/// A caller holding the player-box roster `(active, x, y, width, height)`
/// calls [`update_world_ts_split_players`] to evaluate
/// [`crate::tree::player_los`] (`WorldGen.PlayerLOS`, `:70199-70214`).
#[allow(clippy::too_many_arguments)]
pub fn update_world_ts_split(
    world: &mut World,
    day_rate: i32,
    raining: bool,
    is_it_raining: bool,
    freeze_time: bool,
    allowed_to_spread: bool,
    day_time: bool,
    max_raining: f32,
    wind_speed: f32,
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    ts: Option<&mut TownSpawnWalker<'_>>,
    kills: Option<&mut dyn GrowthSink>,
) -> u32 {
    update_world_ts_split_players(
        world,
        day_rate,
        raining,
        is_it_raining,
        freeze_time,
        allowed_to_spread,
        day_time,
        max_raining,
        wind_speed,
        life_fruit_alive,
        rng,
        ts,
        kills,
        &[],
        0,
    )
}

/// [`update_world_ts_split`] with the `PlayerLOS` roster and `Main.netMode`
/// threaded into the dispatchers (`players` = `(active, x, y, width, height)`
/// per player slot, the `Main.player[i]` snapshot `tree::player_los` reads;
/// `net_mode` is `Main.netMode`, the runtime sapling arms' `netMode == 1`
/// refusal `WorldGen.cs:73619-73622`).
/// `WorldGen.UpdateWorld_UndergroundTile`'s 444/396 arms gate on
/// `!PlayerLOS(i, j)` (`WorldGen.cs:74323`/`:74396`).
#[allow(clippy::too_many_arguments)]
pub fn update_world_ts_split_players(
    world: &mut World,
    day_rate: i32,
    // `Main.raining` — the rain EVENT (`:72344`).
    raining: bool,
    // `Main.IsItRaining` — `cloudAlpha > 0` (`:72330`).
    is_it_raining: bool,
    freeze_time: bool,
    allowed_to_spread: bool,
    day_time: bool,
    max_raining: f32,
    wind_speed: f32,
    // `NPC.AnyNPCs(262)` — the 655 life-fruit kill gate (`:72860`).
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    mut ts: Option<&mut TownSpawnWalker<'_>>,
    mut kills: Option<&mut dyn GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
    net_mode: u8,
) -> u32 {
    let rate = world_update_rate(day_rate, freeze_time);
    if rate == 0 {
        return 0;
    }
    // `WorldGen.UpdateWorld`'s head (`:72269`) derives the hardmode-update
    // flag once (`hardMode || (remix && getGood && !anniversary)`); the
    // port's dispatchers re-derive it per pick from the same world state
    // (`hard_mode_world_updates`) — the flags cannot change mid-tick, so
    // the reads agree. Pre-hardmode classic worlds skip the infection arms.
    // `WorldGen.UpdateWorld`'s setup (`:72270`, `:72276`): the infection
    // spread flag comes in from the caller (`AllowedToSpreadInfections`, set
    // from the journey `StopBiomeSpreadPower`) and the wall-arm box radius is
    // the constant 3. The flag rides the World field so the overworld grass
    // arm (no flag parameter of its own) reads the same value.
    world.allowed_to_spread_infections = allowed_to_spread;
    let wall_dist = 3;
    let mut picks = 0u32;
    let area = world.width as f64 * world.height as f64;
    // `WorldGen.cs:72309-72312`: the C# mults are float32 products
    // (`3E-05f * (float)worldUpdateRate`, ...) widened to double; computing
    // them in f64 flips the `ceil(bound)` pick counts at certain rates
    // (4200×1200, rate 5: float32 755.99998 → 756 picks, f64 756.0000000000001
    // → 757; underground 378 vs 379).
    let rate_f = rate as f32;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let not_the_bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    // `:72320` — `Main.isThereAWorldSurface` = `worldSurface > 50` (Main.cs:2788).
    // Without a real surface layer the C# skips the whole overground loop.
    if world.world_surface > 50.0 {
        // `:72324-72329` — the not-the-bees shape doubles the pick count and
        // walks down to the rock layer, raising `growGrassUnderground` so
        // `SpreadGrass` may convert dirt below the surface line.
        let mut over_mult = (3e-5f32 * rate_f) as f64;
        let mut max_y = world.world_surface as i32 - 1;
        if !remix && not_the_bees {
            over_mult = (6e-5f32 * rate_f) as f64;
            max_y = world.rock_layer as i32 - 1;
            world.grow_grass_underground = true;
        }
        let mut overground_count = area * over_mult;
        // `:72330`: `if (Main.IsItRaining) num5 *= 1.5;` — the CLOUD-alpha
        // flag, not the rain event (A03-A1-4).
        if is_it_raining {
            overground_count *= 1.5;
        }
        // `:72336` — the C# loop is `for (int i = 0; (double)i < num5; i++)`, so a
        // non-integer bound runs `ceil(bound)` picks. `as i32` would truncate
        // (floor) and drop one pick per tick (F1/B1).
        for _ in 0..overground_count.ceil() as i32 {
            // `:72336-72342`: the alch-seed gate calls `PlantAlch()` and then
            // CONTINUES the iteration — it never skips the pick or the tile
            // update (the old `continue` dropped the herb sprinkle, both picks
            // and the tile walk, desynchronising the stream on every hit).
            if alch_seed_skips(world, rng) {
                plant_alch(world, rng);
            }
            let x = rng.next_range(10, world.width - 10);
            let y = rng.next_range(10, max_y);
            // `:72344-72369` — the Don't-Starve + For-the-Worthy rain fill.
            // The `Main.rand.Next(300000)` is drawn only once the whole guard
            // set passes (C# short-circuit), then a dry pocket near the surface
            // takes `Next(127, 255)` water (`liquidType(0)` + `TileFrame`).
            if world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE)
                && world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
                && !remix
                && x > BEACH_DISTANCE
                && x < world.width - BEACH_DISTANCE
                && world.tile(x, y).is_some_and(|t| t.wall == 0)
                && raining
            {
                let roll = rng.next_max(300000) as f32;
                if roll < 100.0 * max_raining {
                    let surface = world.world_surface;
                    let lo = 50;
                    let hi = surface as i32 - 50;
                    // The C# `Next(50, (int)worldSurface - 50)` throws when
                    // `hi < lo`; skip that degenerate world rather than panic.
                    if hi >= lo {
                        let mut j = rng.next_range(lo, hi);
                        while !crate::stray::solid_tile3(world, x, j)
                            && world.tile(x, j).is_some_and(|t| t.liquid == 0)
                            && (j as f64) < surface
                        {
                            j += 1;
                        }
                        if (j as f64) < surface {
                            if crate::stray::solid_tile3(world, x, j)
                                || world.tile(x, j).is_some_and(|t| t.liquid == 255)
                            {
                                j -= 1;
                            }
                            let below_ok = world.tile(x, j + 1).is_some_and(|t| {
                                !crate::tiledata::SET_IS_DESERT_BIOME_SAND.has(t.kind)
                                    && t.kind != 112
                                    && t.kind != 234
                                    && t.kind != 147
                                    && t.kind != 161
                                    && (t.liquid == 0
                                        || t.liquid_kind() == crate::tile::LiquidKind::Water)
                            });
                            if below_ok
                                && !crate::stray::solid_tile3(world, x, j)
                                && world.tile(x, j).is_some_and(|t| t.liquid < 255)
                            {
                                let cur = world.tile(x, j).map(|t| t.liquid).unwrap_or(0) as i32;
                                let mut num10 = cur + rng.next_range(127, 255);
                                if num10 > 255 {
                                    num10 = 255;
                                }
                                if let Some(t) = world.tile_mut(x, j) {
                                    t.liquid = num10 as u8;
                                    t.set_liquid_kind(crate::tile::LiquidKind::Water);
                                }
                                // `:72366` — the single-cell `WorldGen.TileFrame(num8, j)`
                                // (tiles only, stored variants; no `SquareTileFrame`/wall pass).
                                let _ = crate::framing::reframe_tiles_rect(world, x, j, x, j);
                            }
                        }
                    }
                }
            }
            update_world_overground_tile_ts_players(
                world,
                x,
                y,
                day_time,
                raining,
                max_raining,
                wind_speed,
                allowed_to_spread,
                life_fruit_alive,
                rng,
                ts.as_deref_mut(),
                reborrow_sink(&mut kills),
                players,
                net_mode,
            );
            picks += 1;
        }
    }
    // `:72373` — cleared after the overground pass.
    world.grow_grass_underground = false;
    let underground_count = area * ((1.5e-5f32 * rate_f) as f64);
    if remix {
        // `:72374-72385` — the remix shape runs BOTH dispatchers per pick with
        // `growGrassUnderground` raised (2.5e-5f32 · rate picks).
        let remix_count = area * ((2.5e-5f32 * rate_f) as f64);
        // `:72376` — `k < area*num4` runs `ceil` picks, not `floor`.
        for _ in 0..remix_count.ceil() as i32 {
            let x = rng.next_range(10, world.width - 10);
            let y = rng.next_range(world.world_surface as i32 - 1, world.height - 20);
            world.grow_grass_underground = true;
            update_world_underground_tile_ts_net(
                world,
                x,
                y,
                wall_dist,
                allowed_to_spread,
                day_time,
                raining,
                life_fruit_alive,
                rng,
                ts.as_deref_mut(),
                reborrow_sink(&mut kills),
                players,
                net_mode,
            );
            update_world_overground_tile_ts_players(
                world,
                x,
                y,
                day_time,
                raining,
                max_raining,
                wind_speed,
                allowed_to_spread,
                life_fruit_alive,
                rng,
                ts.as_deref_mut(),
                reborrow_sink(&mut kills),
                players,
                net_mode,
            );
            world.grow_grass_underground = false;
            picks += 1;
        }
    } else {
        // `:72388` — `l < area*num3` runs `ceil` picks, not `floor`.
        for _ in 0..underground_count.ceil() as i32 {
            let x = rng.next_range(10, world.width - 10);
            let y = rng.next_range(world.world_surface as i32 - 1, world.height - 20);
            // The underground dispatcher (`UpdateWorld_UndergroundTile`
            // `:74034-75100`) replaces the overground parity call; the dye/
            // net arms inside it park (ANALYSIS).
            update_world_underground_tile_ts_net(
                world,
                x,
                y,
                wall_dist,
                allowed_to_spread,
                day_time,
                raining,
                life_fruit_alive,
                rng,
                ts.as_deref_mut(),
                reborrow_sink(&mut kills),
                players,
                net_mode,
            );
            picks += 1;
        }
    }
    picks
}

/// `WorldGen.hardModeWorldUpdates` (`WorldGen.cs:72269`): the
/// `UpdateWorld` head derives it once per tick — `Main.hardMode ||
/// (Main.remixWorld && Main.getGoodWorld && !Main.tenthAnniversaryWorld)`.
/// The `hardUpdateWorld` gate (`:70362`) reads it.
pub fn hard_mode_world_updates(world: &World) -> bool {
    world.hard_mode
        || (world.seeds.contains(crate::seeds::SeedFlags::REMIX)
            && world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
            && !world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY))
}

/// `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`) — the shell arm's
/// beach margins (the runtime cattail's sand gate reads it too, `:59293`).
pub(crate) const BEACH_DISTANCE: i32 = 380;
/// `WorldGen.oceanDistance` = 250 (`WorldGen.cs:4056`) — the runtime sand
/// arm's coral band (`:73060`).
const OCEAN_DISTANCE: i32 = 250;

// ---- W4-g40 desert chain: the runtime desert-surface growth arm ----------
// `UpdateWorld_OvergroundTile`'s `Conversion.Sand` branch
// (`WorldGen.cs:73046-73093`) + the sea-oat (`:73039-73045`) and oasis-plant
// (`:73094-73104`) arms. The C# calls the shared `WorldGen.PlaceOasisPlant` /
// `PlantSeaOat` / `GrowSeaOat` / `CheckSeaOat` statics on `genRand`
// (`UnifiedRandom`); the worldgen pass's ocean.rs copies draw the xorshift
// `Rng` instead, so the runtime arm carries its own `UnifiedRandom` versions
// here (the RNG-type split — the two consumers cannot share one helper).

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) — the indexed
/// probe the water checks read: active, solid, non-solidTop, non-halfBrick,
/// slopeless. Out-of-world cells are not solid.
fn growth_solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && !t.inactive()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `WorldGen.SolidTileAllowBottomSlope(i, j)` (`WorldGen.cs:70928-70950`) —
/// the sea-oat ground probe: active, solid or solidTop, non-halfBrick, top
/// not sloped. Out-of-world / null cells count as solid (the vanilla quirk).
fn growth_solid_tile_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && (crate::tiledata::TILE_SOLID.has(t.kind)
            || crate::tiledata::TILE_SOLID_TOP.has(t.kind))
        // `(!topSlope() || (Platforms[type] && PlatformProperTopFrame(frameX)))`
        // (`WorldGen.cs:70941`) — a properly-framed platform with a top slope
        // still counts solid (B6/F9).
        && (!t.top_slope()
            || (crate::tiledata::SET_PLATFORMS.has(t.kind)
                && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.OasisPlantWaterCheck(x, y, boost)` (`WorldGen.cs:47971-48001`):
/// the 45/20 water sum (boost widens to 49/23), the `x <= beachDistance`
/// column-skip quirk (the beach columns count no water and fail by
/// construction), `num4 / 255 >= 20`.
fn oasis_plant_water_check(world: &World, x: i32, y: i32, boost: bool) -> bool {
    let (num, num2) = if boost { (49, 23) } else { (45, 20) };
    let num3 = 20u32;
    let mut num4 = 0u32;
    for i in (x - num)..=(x + num) {
        // `:47984` — the skip is on the CENTRE x, not the loop i (the C#
        // quirk: a beach-centred plant counts no water at all).
        if x <= BEACH_DISTANCE || x >= world.width - BEACH_DISTANCE {
            continue;
        }
        for j in (y - num2)..=(y + num2) {
            if world.tile(i, j).is_some_and(|t| !growth_solid_tile(world, i, j)) {
                if let Some(t) = world.tile(i, j) {
                    num4 += t.liquid as u32;
                }
            }
        }
    }
    num4 / 255 >= num3
}

/// `WorldGen.SeaOatWaterCheck(x, y)` (`WorldGen.cs:58842-58886`): the water
/// sum with the beach band's widened 65/25 box and INVERTED verdict — inland
/// needs ≥20 water units, the beach band needs <20 (the `flag` return).
pub(crate) fn sea_oat_water_check(world: &World, x: i32, y: i32) -> bool {
    let (mut num, mut num2) = (45i32, 20i32);
    let num3 = 20u32;
    let beach = x <= BEACH_DISTANCE || x >= world.width - BEACH_DISTANCE;
    if beach {
        num = 65;
        num2 += 5;
    }
    let mut num6 = 0u32;
    for i in (x - num)..=(x + num) {
        for j in (y - num2)..=(y + num2) {
            if let Some(t) = world.tile(i, j) {
                if !growth_solid_tile(world, i, j) && t.liquid > 0 {
                    num6 += t.liquid as u32;
                }
            }
        }
    }
    if num6 / 255 >= num3 {
        return !beach;
    }
    beach
}

/// `WorldGen.PlaceOasisPlant(X, Y, type)` (`WorldGen.cs:48003-48078`) over
/// the runtime `genRand` (`UnifiedRandom`): the `Next(9)` frame column FIRST
/// (before the bounds gate), the 3×2 occupancy scan (the sea-oat 529 cells
/// are allowed), the sand-floor + water-check gates, the `KillTile(noItem)`
/// strip across the box, then the 3×2 frame write (`54*style` column,
/// `36*0` row). The runtime caller passes type 530.
fn place_oasis_plant_runtime(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn GrowthSink>,
) {
    let num = rng.next_max(9); // `:48005` — the draw precedes the bounds gate.
    let num2 = 0i32;
    // `:48007` — the bounds gate (beachDistance margins, 5-tile y margin).
    if x < BEACH_DISTANCE || x > world.width - BEACH_DISTANCE || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 1)..=(x + 1) {
        for j in (y - 1)..=y {
            if let Some(t) = world.tile(i, j) {
                if t.active() && t.kind != 529 {
                    flag = false;
                }
                if t.liquid > 0 {
                    flag = false;
                }
            }
        }
        // `:48033` — the floor below must be solid sand.
        if !growth_solid_tile(world, i, y + 1)
            || !world.tile(i, y + 1).is_some_and(|t| crate::tiledata::SET_CONVERSION_SAND.has(t.kind))
        {
            flag = false;
        }
    }
    if !flag || !oasis_plant_water_check(world, x, y, false) {
        return;
    }
    // `:48042-48051` — the KillTile(noItem) strip across the 3×2 box
    // (`KillTile(k, l, fail: false, effectOnly: false, noItem: true)`, `:48048`):
    // the active genRand stream and the caller's sink (`C1-2` seam).
    for k in (x - 1)..=(x + 1) {
        for l in (y - 1)..=y {
            if world.tile(k, l).is_some_and(|t| t.active()) {
                if let Some(kill) = crate::edit::kill_tile(world, k, l, true, rng) {
                    if let Some(sink) = kills.as_mut() {
                        sink.kill(world, rng, kill);
                    }
                }
            }
        }
    }
    // `:48052-48077` — the 3×2 frame write.
    let num3 = (54 * num) as i16;
    let num4 = (36 * num2) as i16;
    for dx in 0..3 {
        for dy in 0..2 {
            let cx = x - 1 + dx;
            let cy = y - 1 + dy;
            if let Some(t) = world.tile_mut(cx, cy) {
                t.flags |= FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = num3 + (dx * 18) as i16;
                t.frame_y = num4 + (dy * 18) as i16;
            }
        }
    }
}

/// `WorldGen.PlantSeaOat(x, y)` (`WorldGen.cs:58888-58916`) over the runtime
/// `genRand`: the wall/active/liquid refusals, the solid-sand floor below
/// (`SolidTileAllowBottomSlope` + `Conversion.Sand`), the water check, then
/// the 529 write with `Next(5)*18` frameX. Returns whether it planted.
pub(crate) fn plant_sea_oat_runtime(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) -> bool {
    // `:58890` — the cell refusals + the floor probe.
    let here = world.tile(x, y);
    if here.is_some_and(|t| t.wall > 0 || t.active() || t.liquid > 0) {
        return false;
    }
    if !growth_solid_tile_allow_bottom_slope(world, x, y + 1)
        || !world.tile(x, y + 1).is_some_and(|t| crate::tiledata::SET_CONVERSION_SAND.has(t.kind))
    {
        return false;
    }
    if !sea_oat_water_check(world, x, y) {
        return false;
    }
    // `:58902-58908` — the block colour cache comes from the sand BELOW
    // before the write; the vanilla oat inherits its paint/Glow/Echo (F8).
    let color = grass::block_color_at(world, x, y + 1);
    // `:58903-58909` — the write (slope 0, halfBrick false, 529, Next(5)*18).
    let frame_x = (rng.next_max(5) * 18) as i16;
    if let Some(t) = world.tile_mut(x, y) {
        t.flags |= FLAG_ACTIVE;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
        t.kind = 529;
        t.frame_x = frame_x;
        t.frame_y = 0;
    }
    grass::use_block_colors(world, x, y, color);
    true
}

/// `WorldGen.GrowSeaOat(x, y)` (`WorldGen.cs:58932-58943`): the frameX
/// advances by 90 while below 180 (the 3-stage growth). Returns false (the
/// C# return value, unused by the caller).
fn grow_sea_oat_runtime(world: &mut World, x: i32, y: i32) -> bool {
    if let Some(t) = world.tile_mut(x, y) {
        if t.frame_x < 180 {
            t.frame_x += 90;
        }
    }
    false
}

/// `WorldGen.CheckSeaOat(x, y)` (`WorldGen.cs:58918-58930`): the water check
/// kills the oat when it fails (`KillTile(x, y)` default `noItem: false`,
/// `:58922` — on the active genRand stream, record queued). Returns whether
/// the oat survives.
fn check_sea_oat_runtime(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn GrowthSink>,
) -> bool {
    if !sea_oat_water_check(world, x, y) {
        if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
        return false;
    }
    true
}

/// `WorldGen.RollRandomSeaShellStyle` (`WorldGen.cs:45608-45624`) over the
/// growth pass's `UnifiedRandom` (the C# `genRand`): the 5 seashell styles on
/// tile 324 — `Next(2)`, then `Next(10)==0 → 2`, `Next(10)==0 → 3`,
/// `Next(50)==0 → 4` (nested `if`s, so the later rolls re-roll earlier).
fn roll_sea_shell_style(rng: &mut UnifiedRandom) -> i32 {
    let mut result = rng.next_range(0, 2);
    if rng.next_max(10) == 0 {
        result = 2;
    }
    if rng.next_max(10) == 0 {
        result = 3;
    }
    if rng.next_max(50) == 0 {
        result = 4;
    }
    result
}

/// The beach-shells arm's three outcomes. `AbortTile` mirrors the C# `return`
/// from the whole `UpdateWorld_OvergroundTile` when a 324 already stands on
/// the target cell (`WorldGen.cs:72898-72901` — F6).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShellPile {
    NotPlaced,
    Placed,
    AbortTile,
}

/// The beach-shells arm of `UpdateWorld_OvergroundTile`
/// (`WorldGen.cs:72876-72949`): a dry empty cell in the beach margin under
/// the surface grows a shell pile — the calmer and drier the weather the
/// higher the odds (`num5 = 3000 - |wind| · 1250 - maxRaining · 1250`, floor
/// 300), then the sand scan, the pile-count cap `Next(2, 5)` with the
/// ±`Next(8, 11)` box check and the coral (81, on deep water) / seashell
/// (324, the rolled style) write.
fn grow_shell_pile_outcome(
    world: &mut World,
    i: i32,
    j: i32,
    wind_speed: f32,
    max_raining: f32,
    raining: bool,
    rng: &mut UnifiedRandom,
) -> ShellPile {
    let surface = world.world_surface;
    let width = world.width;
    // The gate: an inactive cell under the surface inside the beach margins
    // (`:72876`).
    if !((j as f64) < surface + 10.0) {
        return ShellPile::NotPlaced;
    }
    if !(i < BEACH_DISTANCE || i > width - BEACH_DISTANCE) {
        return ShellPile::NotPlaced;
    }
    if world.tile(i, j).is_some_and(|t| t.active()) {
        return ShellPile::NotPlaced;
    }
    // The odds (`:72878-72888`).
    let mut num5 = 3000 - (wind_speed.abs() * 1250.0) as i32;
    if raining {
        num5 -= (1250.0 * max_raining) as i32;
    }
    if num5 < 300 {
        num5 = 300;
    }
    if rng.next_max(num5.max(1)) != 0 {
        return ShellPile::NotPlaced;
    }
    // The sand scan (`:72890-72894`): down to the first solid within 15 rows.
    let mut k = j;
    while (k as f64) < surface + 10.0 && !world.tile(i, k).is_some_and(|t| t.active()) && k - j < 15
    {
        k += 1;
    }
    let sand_ok = world
        .tile(i, k)
        .is_some_and(|t| t.active() && t.kind == 53)
        && crate::edit::solid_tile_allow_bottom_slope(world, i, k);
    if !sand_ok {
        return ShellPile::NotPlaced;
    }
    // `:72895-72897` — snapshot the sand cell, then step ONTO the cell above:
    // every later read (the 324 check, the density box, the liquid depth) and
    // the write use the cell ABOVE the sand, not the sand row itself (C2-8).
    let sand = k;
    k -= 1;
    let sand_idx = world.index(i, sand);
    // The pile above the sand (`:72898-72901`): an existing 324 makes the C#
    // `return` exit the WHOLE `UpdateWorld_OvergroundTile`, not just this
    // helper (F6).
    if world.tile(i, k).is_some_and(|t| t.active() && t.kind == 324) {
        return ShellPile::AbortTile;
    }
    // The density cap and the box count (`:72902-72915`).
    let num6 = rng.next_range(2, 5);
    let num7 = rng.next_range(8, 11);
    let mut num8 = 0;
    for l in (i - num7)..=(i + num7) {
        for m in (k - num7)..=(k + num7) {
            if world.tile(l, m).is_some_and(|t| t.active() && matches!(t.kind, 324 | 81)) {
                num8 += 1;
            }
        }
    }
    if num8 >= num6 {
        return ShellPile::NotPlaced;
    }
    // The coral on the deep water, the seashell otherwise (`:72917-72946`).
    let coral = rng.next_max(2) == 0 && world.tile(i, k).is_some_and(|t| t.liquid >= 230);
    if coral {
        // `PlaceTile(i, k, 81, mute: true)`'s 81 gate (`:60038-60045`): the
        // cell above must be inactive and the cell below an active flat,
        // non-half-brick solid. The gate precedes `Next(6)` (`:60813-60814`).
        let gate_ok = world.tile(i, k - 1).is_none_or(|t| !t.active())
            && world.tile(i, k + 1).is_some_and(|t| {
                t.active()
                    && crate::tiledata::TILE_SOLID.has(t.kind)
                    && !t.half_brick()
                    && t.slope() == 0
            });
        if !gate_ok {
            return ShellPile::NotPlaced;
        }
        // `:72919-72925` + `:60813-60817`: `frameX = 26 * Next(6)`, then the
        // active/type write.
        let frame_x = (26 * rng.next_max(6)) as i16;
        let idx = world.index(i, k);
        if let Some(t) = world.tile_mut(i, k) {
            // `PlaceTile`'s prologue `Clear(Tile | TilePaint | Slope)` on the
            // inactive target (`:60070-60073`), then `case 81`.
            t.flags |= crate::tile::FLAG_ACTIVE;
            t.flags &= !FLAG_HALF_BRICK;
            t.kind = 81;
            t.frame_x = frame_x;
            t.frame_y = 0;
            t.set_slope(0);
        }
        // `:72919` + `:60858` — `PlaceTile`'s tail runs `SquareTileFrame(i, k)`
        // before the caller's `CopyPaintAndCoating`.
        let _ = crate::edit::square_tile_frame_default(world, i, k, rng);
        // `:72924` — `CopyPaintAndCoating(other)` with `other` = the sand.
        copy_paint_and_coating(world, idx, sand_idx);
        return ShellPile::Placed;
    }
    // `:72934` — `RollRandomSeaShellStyle()` is evaluated at the call site
    // BEFORE `PlaceTile`, so its draws precede the 324 gate.
    let style = roll_sea_shell_style(rng);
    // `Place1x1(324)`'s gate (`:45642-45650`): `SolidTile2(x, y + 1) ||
    // (tile2.nactive() && Main.tileTable[tile2.type])`. The gate precedes the
    // `Next(3)` frame roll.
    let gate_ok = crate::edit::solid_tile2(world, i, k + 1)
        || world.tile(i, k + 1).is_some_and(|t| {
            crate::tileobject::nactive(t) && crate::tileobject::is_tile_table(t.kind)
        });
    if !gate_ok {
        return ShellPile::NotPlaced;
    }
    // `Place1x1` (`:45644-45650`): `frameX = 22 * Next(3)`, `frameY = 22 * style`.
    let frame_x = (22 * rng.next_max(3)) as i16;
    let idx = world.index(i, k);
    if let Some(t) = world.tile_mut(i, k) {
        // `PlaceTile`'s prologue `Clear(Tile | TilePaint | Slope)` on the
        // inactive target (`:60070-60073`).
        t.flags |= crate::tile::FLAG_ACTIVE;
        t.flags &= !FLAG_HALF_BRICK;
        t.kind = 324;
        t.frame_x = frame_x;
        t.frame_y = (22 * style) as i16;
        t.set_slope(0);
    }
    // `:72934` + `:60736` — the 324 arm's own `SquareTileFrame(i, k)`
    // before the caller's `CopyPaintAndCoating`.
    let _ = crate::edit::square_tile_frame_default(world, i, k, rng);
    // `:60852-60858` — the common `PlaceTile` tail `SquareTileFrame(i, k)`:
    // for 324 this is the SECOND call (A05-0097); 81 has only the tail.
    let _ = crate::edit::square_tile_frame_default(world, i, k, rng);
    // `:72939` — `CopyPaintAndCoating(other)` with `other` = the sand.
    copy_paint_and_coating(world, idx, sand_idx);
    ShellPile::Placed
}

/// [`grow_shell_pile_outcome`] with the historical `bool` contract (whether a
/// pile landed) for the unit fixtures and outside callers.
pub fn grow_shell_pile(
    world: &mut World,
    i: i32,
    j: i32,
    wind_speed: f32,
    max_raining: f32,
    raining: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    grow_shell_pile_outcome(world, i, j, wind_speed, max_raining, raining, rng) == ShellPile::Placed
}

#[cfg(test)]
pub(crate) mod test_fixtures {
    use super::*;
    use crate::tile::Tile;

    pub(crate) fn world() -> World {
        let mut w = World::new("t".into(), 4200, 400);
        w.rock_layer = 160.0;
        w
    }

    pub(crate) fn put(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// W4-d119 escalation 1 — `WorldGen.TrySpawningTownNPC`
    /// (`WorldGen.cs:75701-75714`): the delay counter gates the queue push;
    /// the ONE `Next(4)` draw fires only on a wall-34 tile (the short-circuit);
    /// the invasion/eclipse guards skip before the counter increment.
    #[test]
    fn the_walker_gate_counts_and_draws_only_on_wall_34() {
        let mut w = World::new("t".into(), 200, 200);
        // A wall-34 cell and a wall-0 cell, both inactive (the walker arms).
        let i34 = w.index(100, 100);
        w.tiles[i34].wall = 34;
        let mut delay = 0;
        let mut requests: Vec<(i32, i32)> = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let pristine = rng.clone();
        // 19 sub-period calls on the wall-0 cell: no push, no draw.
        for _ in 0..19 {
            let mut ts = TownSpawnWalker {
                invasion_type: 0,
                eclipse: false,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            try_spawning_town_npc(&w, 101, 100, &mut ts, &mut rng);
        }
        assert!(requests.is_empty());
        assert_eq!(rng, pristine, "a non-34 wall draws nothing");
        // The 20th fires with no draw (wall 0).
        {
            let mut ts = TownSpawnWalker {
                invasion_type: 0,
                eclipse: false,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            try_spawning_town_npc(&w, 101, 100, &mut ts, &mut rng);
        }
        assert_eq!(requests, vec![(101, 100)]);
        assert_eq!(delay, 0, "the counter reset");
        assert_eq!(rng, pristine);
        requests.clear();
        // Wall 34 draws the Next(4) on the fire tick.
        for _ in 0..19 {
            let mut ts = TownSpawnWalker {
                invasion_type: 0,
                eclipse: false,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            try_spawning_town_npc(&w, 100, 100, &mut ts, &mut rng);
        }
        {
            let mut ts = TownSpawnWalker {
                invasion_type: 0,
                eclipse: false,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            try_spawning_town_npc(&w, 100, 100, &mut ts, &mut rng);
        }
        let mut twin = UnifiedRandom::new(7);
        let _ = twin.next_max(4);
        assert_eq!(rng, twin, "exactly one Next(4) on the wall-34 fire");
        // The invasion/eclipse guards skip before the counter.
        let before = delay;
        for (inv, ecl) in [(1, false), (0, true)] {
            let mut ts = TownSpawnWalker {
                invasion_type: inv,
                eclipse: ecl,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            try_spawning_town_npc(&w, 101, 100, &mut ts, &mut rng);
        }
        assert_eq!(delay, before);
    }

    /// The underground vine arms (`:74131-74322`): the jungle grass with the
    /// vine below it grows the vine one row down at the 1/5 arm, behind the
    /// free-below gate, the 10-row look-up and `GrowMoreVines`' density.
    #[test]
    fn the_vine_arms_grow_below_their_grass() {
        // A jungle-grass column 30..32 with the free cell below (33), far
        // enough from the world edges for GrowMoreVines' InWorld(30).
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 100.0;
        for y in 30..=32 {
            let i = w.index(100, y);
            w.tiles[i] = crate::tile::Tile {
                kind: 60,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut grew = 0;
        let mut runs = 0;
        for seed in 1u64..600 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_vine_arm(&mut w, 100, 32, &mut rng);
            runs += 1;
            grew += w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 62)
                .count();
        }
        assert!(grew > 0, "the jungle arm grows the vine 62 ({grew} over {runs})");

        // The control: a second gated 1/5 grass case. The call targets the
        // kind-60 cell at y=33 (the 62 sits ABOVE it at y=32), so
        // `grow_vine_arm` maps (60, 62, gated=true) and draws `Next(5)` —
        // the gated `(60|62) && Next(5)==0` arm of `WorldGen.cs:74131`, not
        // a 70-odds family arm.
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 100.0;
        for (y, kind) in [(30, 60), (31, 60), (32, 62), (33, 60)] {
            let i = w.index(100, y);
            w.tiles[i] = crate::tile::Tile {
                kind,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut grew2 = 0;
        for seed in 1u64..600 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_vine_arm(&mut w, 100, 33, &mut rng);
            // A03-GR5-2: the fixture ships a 62 at (100, 32), so counting the
            // whole world made this assertion vacuous. The observable is the
            // arm's OWN write one row below the source (100, 34).
            grew2 += u32::from(
                w.tile(100, 34)
                    .is_some_and(|t| t.active() && t.kind == 62),
            );
        }
        assert!(
            grew2 > 0,
            "the gated 1/5 arm grows the vine 62 below the source ({grew2})"
        );

        // The 70-odds family arm (`WorldGen.cs:74203-74239`): a mushroom
        // grass 70 with a free cell below draws `Next(70)` and grows the
        // mushroom vine 528.
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 100.0;
        for y in 30..=33 {
            let i = w.index(100, y);
            w.tiles[i] = crate::tile::Tile {
                kind: 70,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut grew3 = 0;
        for seed in 1u64..2000 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_vine_arm(&mut w, 100, 33, &mut rng);
            grew3 += u32::from(
                w.tile(100, 34)
                    .is_some_and(|t| t.active() && t.kind == 528),
            );
        }
        assert!(grew3 > 0, "the 70-odds arm grows the mushroom vine 528 ({grew3})");
    }

    /// fix/vines-destroy-walls: the runtime vine arm (`WorldGen.cs:74151-
    /// 74155` — `type = 62`, `active(true)`, `SquareTileFrame`,
    /// `CopyPaintAndCoating`) writes the tile fields only; the cell's
    /// `wall`/`wallFrame` are separate fields the arm never touches, so a
    /// vine growing into a walled mini-cave cell keeps the wall behind it.
    #[test]
    fn the_vine_arm_preserves_the_wall_and_wall_frame() {
        let mut base = World::new("t".into(), 200, 200);
        base.world_surface = 100.0;
        for y in 30..=32 {
            let i = base.index(100, y);
            base.tiles[i].kind = 60;
            base.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The free cell below carries the natural dirt wall + its autotile
        // frame (the mini-cave pocket the user reported).
        let below = base.index(100, 33);
        base.tiles[below].wall = 2; // WallID.DirtUnsafe
        base.tiles[below].set_wall_frame(5, 2);
        // A03-GR5-6: the C# write sets type/active + `SquareTileFrame` +
        // `CopyPaintAndCoating` only — the liquid is never read or cleared.
        // Seed the cell wet so the assertion below can actually prove that.
        base.tiles[below].liquid = 200;
        let mut grew = 0;
        for seed in 1u64..600 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_vine_arm(&mut w, 100, 32, &mut rng);
            let t = w.tile(100, 33).unwrap();
            if t.active() && t.kind == 62 {
                grew += 1;
                assert_eq!(t.wall, 2, "the grown vine keeps the dirt wall");
                assert_eq!(
                    (t.wall_col(), t.wall_row()),
                    (5, 2),
                    "the grown vine keeps the wall autotile frame"
                );
                assert_eq!(
                    t.liquid, 200,
                    "the arm keeps the cell's water (C# writes type/active only)"
                );
            } else {
                // No growth: the cell is untouched, wall included.
                assert_eq!(t.wall, 2);
                assert_eq!((t.wall_col(), t.wall_row()), (5, 2));
            }
        }
        assert!(grew > 0, "the arm grew at least one vine ({grew})");
    }

    /// The bamboo arm (`:72959-72962` + `PlaceBamboo` `:58981-59037`): a
    /// bamboo 571 with a free cell above grows a stalk at the vanilla gates —
    /// the wall/surface refusal, the water-depth window (2..5), the density
    /// caps and the write.
    #[test]
    fn the_bamboo_arm_grows_a_stalk_over_the_water() {
        // A pool of water over a floor: the bamboo 571 on the floor with a
        // water column 3 deep and the free cell above it.
        let mut w = World::new("t".into(), 60, 80);
        w.world_surface = 40.0;
        // The floor at y = 60.
        for x in 0..60 {
            let i = w.index(x, 60);
            w.tiles[i] = crate::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The water column y = 57..59 and the bamboo at y = 56.
        for x in 0..60 {
            for y in 57..=59 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
            let i = w.index(30, 56);
            w.tiles[i] = crate::tile::Tile {
                kind: 571,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // Sweep seeds: the arm's Next(5)/Next(30) gates and PlaceBamboo's
        // own rolls land across enough streams.
        let mut grew = 0;
        let mut runs = 0;
        for seed in 1u64..600 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 30, 56, true, false, 0.0, 0.0, &mut rng);
            runs += 1;
            // The fixture's own 571 at (30, 56) is EXCLUDED: the observable is
            // the stalk the arm places in the free cell above it
            // (`A03-GR5-1` — the old whole-world count was >=1 on every seed).
            grew += u32::from(
                w.tile(30, 55)
                    .is_some_and(|t| t.active() && t.kind == 571),
            );
        }
        assert!(grew > 0, "the bamboo arm grows a stalk ({grew} over {runs} picks)");
    }

    /// The vanity-KillTile arm (`:72951-72958`): a sakura/willow sapling or
    /// its grown tile standing on the evil grass is killed, not left rooted.
    #[test]
    fn the_vanity_saplings_die_on_the_evil_grass() {
        // The arm runs on a 595/615 sapling (or its grown tile) standing on the
        // corruption/crimson grass (`:72951-72958`) UNCONDITIONALLY: it sits
        // before the liquid/nactive if-else chain and draws no RNG before the
        // kill, so every stream kills the sapling.
        let build = |soil: u16| {
            let mut w = World::new("t".into(), 40, 60);
            w.world_surface = 40.0;
            let i = w.index(10, 30);
            w.tiles[i] = crate::tile::Tile {
                kind: soil,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            let i = w.index(10, 29);
            w.tiles[i] = crate::tile::Tile {
                kind: 595,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w
        };
        for k in 0..64u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut w = build(23);
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 10, 29, true, false, 0.0, 0.0, &mut rng);
            assert!(
                !w.tile(10, 29).is_some_and(|t| t.active()),
                "the sapling on the evil grass is killed on every stream (seed {seed})"
            );
        }

        // The control: on plain grass it survives the arm on every stream.
        for k in 0..64u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut w = build(2);
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 10, 29, true, false, 0.0, 0.0, &mut rng);
            assert!(
                w.tile(10, 29).is_some_and(|t| t.active()),
                "the sapling on the plain grass survives"
            );
        }
    }

    use crate::tile::Tile;

    fn world() -> World {
        let mut w = World::new("t".into(), 4200, 400);
        w.rock_layer = 160.0;
        w
    }

    /// Sets a cell's wall (the wall-arm tests' natural/evil walls).
    pub(super) fn set_wall(w: &mut World, x: i32, y: i32, wall: u16) {
        let i = w.index(x, y);
        w.tiles[i].wall = wall;
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_rate_caps_and_freezes() {
        // `:72824-72832`: `min(dayRate, 24)`, the freeze → 0.
        assert_eq!(world_update_rate(1, false), 1);
        assert_eq!(world_update_rate(30, false), 24);
        assert_eq!(world_update_rate(30, true), 0);
    }

    #[test]
    fn the_shards_grow_sparse_and_big_rarely() {
        let mut w = world();
        // The stone below the rock layer with an air pocket BELOW (the
        // shards grow down/sideways only).
        for x in 100..120 {
            for y in 200..210 {
                if !(x == 110 && y == 206) {
                    put(&mut w, x, y, 117, 0);
                }
            }
        }
        let mut rng = UnifiedRandom::new(4);
        // A03-GR5-5: the old fixture held exactly ONE free cell, so the
        // density assert below could never fail and the 1/50 big-shard style
        // was never observed.
        // (1) the cap: two existing 129 cells inside the source's radius-6
        // box refuse the placement on every pick (the C# `num4 < 2`).
        put(&mut w, 109, 206, 129, 0);
        put(&mut w, 111, 206, 129, 0);
        for _ in 0..200 {
            grow_crystal_shards(&mut w, 110, 205, &mut rng);
        }
        assert!(
            w.tile(110, 206).is_none_or(|t| !(t.active() && t.kind == 129)),
            "the density cap refuses a 3rd shard"
        );

        // (2) the sparse growth + the big-shard style: one free cell below the
        // stone source; the successful shard is re-cleared each round so the
        // style roll keeps being reached.
        let mut w = world();
        for x in 100..120 {
            for y in 200..210 {
                if !(x == 110 && y == 206) {
                    put(&mut w, x, y, 117, 0);
                }
            }
        }
        let mut rng = UnifiedRandom::new(4);
        let mut small = false;
        let mut big = false;
        for _ in 0..40_000 {
            if let Some(t) = w.tile_mut(110, 206) {
                t.kind = 0;
                t.flags &= !FLAG_ACTIVE;
            }
            grow_crystal_shards(&mut w, 110, 205, &mut rng);
            if let Some(t) = w.tile(110, 206) {
                if t.active() && t.kind == 129 {
                    if t.frame_x as i32 >= 18 * 18 {
                        big = true;
                    } else {
                        small = true;
                    }
                }
            }
            if small && big {
                break;
            }
        }
        assert!(small, "the small shards land");
        assert!(big, "the 1/50 big shard lands (frameX >= 324)");
    }

    /// c28124/c28125 — `PlaceTile`'s `Clear(Tile | TilePaint | Slope)` on the
    /// inactive 129 target resets the Glow (`fullbrightBlock`) and Echo
    /// (`invisibleBlock`) coating too, not only the paint colour
    /// (`Tile.cs:904-909`).
    #[test]
    fn c28124_the_shard_write_clears_glow_and_echo_coating() {
        let mut w = world();
        for x in 100..120 {
            for y in 200..210 {
                if !(x == 110 && y == 206) {
                    put(&mut w, x, y, 117, 0);
                }
            }
        }
        // Stale paint + Glow + Echo coating on the inactive target.
        if let Some(t) = w.tile_mut(110, 206) {
            t.flags |= FLAG_FULLBRIGHT;
            t.set_paint(7);
        }
        w.set_invisible_block(110, 206, true);
        let mut rng = UnifiedRandom::new(4);
        let mut landed = false;
        for _ in 0..40_000 {
            grow_crystal_shards(&mut w, 110, 205, &mut rng);
            if w.tile(110, 206).is_some_and(|t| t.active() && t.kind == 129) {
                landed = true;
                break;
            }
        }
        assert!(landed, "the shard lands on the empty cell");
        let t = w.tile(110, 206).unwrap();
        assert!(!t.fullbright_block(), "the Clear resets the Glow coating");
        assert!(!w.invisible_block(110, 206), "the Clear resets the Echo coating");
        assert_eq!(t.paint(), 0, "the Clear resets the paint colour");
    }

    #[test]
    fn the_underground_dispatcher_runs_the_passed_arms() {
        // `UpdateWorld_UndergroundTile`'s ported arms (`:74034-75098`): the
        // alch plant grows, the grass family converts (underground), the lily
        // becomes 74, the grass growth re-runs the spikes and the cattail runs
        // its validity/growth pair. The dye/seaweed arms are in the `nactive`
        // body, the web/town-NPC walk is the inactive/actuated else arm; the
        // 655 kill rides the `_ts` `life_fruit_alive` seam (the standalone
        // wrapper passes `false`, i.e. no Plantera alive); the 444/396 arms
        // follow the spread chain
        // (`grow_jungle_vines_444` / `grow_sandstone_485_arm`).
        // The lily conversion: a lily (61) at Next(3)==0 over a non-226 tile
        // converts to 74.
        let mut w = world();
        put(&mut w, 100, 200, 61, 0);
        let mut grew = false;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 100, 200, 3, true, true, false, &mut rng);
            if w.tile(100, 200).is_some_and(|t| t.kind == 74) {
                grew = true;
                break;
            }
        }
        assert!(grew, "the lily converts to 74 on some stream");

        // The grass family: the jungle grass 60 converts its MUD neighbour 59
        // to 60 in the underground direction (`A03-GR5-3` — the old fixture
        // put an already-active dirt at the assert cell and the C# never
        // converts a dirt 0 neighbour; grass.rs's 60 arm maps soil 59 -> 60).
        let mut w2 = world();
        put(&mut w2, 100, 200, 59, 0);
        put(&mut w2, 100, 201, 60, 0);
        put(&mut w2, 99, 201, 60, 0);
        let mut converted = false;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w2, 100, 201, 3, true, true, false, &mut rng);
            if w2.tile(100, 200).is_some_and(|t| t.kind == 60) {
                converted = true;
                break;
            }
        }
        assert!(converted, "the grass arm converts the mud 59 underground");
    }

    /// W4-d103 POST FINAL item 1: the OVERGROUND dispatcher's hardUpdateWorld
    /// call-site is LIVE (`WorldGen.cs:73021-73023` — the `else if (nactive())`
    /// arm calls `hardUpdateWorld(i, j)` on every active overground pick). The
    /// port's `update_world_overground_tile` runs `hard_update_world_gated`
    /// ahead of the type arms (`growth.rs:722`); in hardmode an ebonstone 25
    /// source corrupts the grass box around it, pre-hardmode the
    /// `hardModeWorldUpdates` gate (`:70362`/`:72269`) freezes it. This pins
    /// the WIRING (the dispatcher reaches the infection arm), not just the
    /// ported body.
    #[test]
    fn w4_d103_post_the_overground_dispatcher_runs_hard_update_world() {
        let build = || {
            let mut w = world();
            // The ±3 pick box (`spread_loop`) filled with grass 2, the
            // ebonstone 25 source at the centre. Every non-centre pick is a
            // convertible grass, so the infection arm fires on the first
            // non-centre draw.
            for x in 1997..=2003 {
                for y in 47..=53 {
                    put(&mut w, x, y, 2, 0);
                }
            }
            put(&mut w, 2000, 50, 25, 0);
            w
        };
        let any_corrupt = |w: &World| {
            (1997..=2003).any(|x| (47..=53).any(|y| w.tile(x, y).is_some_and(|t| t.kind == 23)))
        };
        // Hardmode: the dispatcher's hard_update arm corrupts the box.
        let mut w = build();
        w.hard_mode = true;
        let mut rng = UnifiedRandom::new(11);
        for _ in 0..100 {
            update_world_overground_tile(&mut w, 2000, 50, true, false, 0.0, 0.0, &mut rng);
        }
        assert!(any_corrupt(&w), "the overground dispatcher's hardUpdateWorld arm spreads");
        // Pre-hardmode control: the gate freezes the infection (the box stays
        // grass on every pick — the dispatcher's other arms never convert it).
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(11);
        for _ in 0..100 {
            update_world_overground_tile(&mut w2, 2000, 50, true, false, 0.0, 0.0, &mut rng2);
        }
        assert!(!any_corrupt(&w2), "the pre-hardmode gate freezes the overground arm");
    }

    /// W4-d103 POST FINAL item 1: the UNDERGROUND dispatcher's hardUpdateWorld
    /// call-site is LIVE (`WorldGen.cs:74072-74074` - the `else if (nactive())`
    /// arm). The port's `update_world_underground_tile` runs
    /// `hard_update_world_gated` on every active pick (`growth.rs:1733`); the
    /// same ebonstone/grass box corrupts in hardmode and freezes pre-hardmode.
    #[test]
    fn w4_d103_post_the_underground_dispatcher_runs_hard_update_world() {
        let build = || {
            let mut w = world();
            for x in 1997..=2003 {
                for y in 197..=203 {
                    put(&mut w, x, y, 2, 0);
                }
            }
            put(&mut w, 2000, 200, 25, 0);
            w
        };
        let any_corrupt = |w: &World| {
            (1997..=2003).any(|x| (197..=203).any(|y| w.tile(x, y).is_some_and(|t| t.kind == 23)))
        };
        let mut w = build();
        w.hard_mode = true;
        let mut rng = UnifiedRandom::new(12);
        for _ in 0..100 {
            update_world_underground_tile(&mut w, 2000, 200, 3, true, true, false, &mut rng);
        }
        assert!(any_corrupt(&w), "the underground dispatcher's hardUpdateWorld arm spreads");
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(12);
        for _ in 0..100 {
            update_world_underground_tile(&mut w2, 2000, 200, 3, true, true, false, &mut rng2);
        }
        assert!(!any_corrupt(&w2), "the pre-hardmode gate freezes the underground arm");
    }

    #[test]
    fn the_beach_shells_arm_places_the_pile() {
        // The beach-shells arm (`:72876-72949`): a dry empty beach cell under
        // the surface grows a seashell (324) behind the calm/dry odds — the
        // gate first, then the wind/rain-adjusted `num5` roll, the sand scan,
        // the density cap and the write. With the odds at their easiest
        // (calm, dry: `num5 = 3000`) the 1-in-3000 roll still needs luck, so
        // the test seeds a hit through a tight loop and checks the contract.
        let mut w = world();
        w.world_surface = 100.0;
        // The beach margin: a sand floor at y = 101 near the world edge.
        for dx in -30i32..=30 {
            let i = w.index(5 + dx.max(0) as i32, 101);
            w.tiles[i] = crate::tile::Tile {
                kind: 53,
                flags: crate::tile::FLAG_ACTIVE,
                ..Default::default()
            };
        }
        // The pick sits above the sand, inside the margin (i < 380). The
        // search window is a fixture, not a constant: a 1-in-3000 first draw
        // needs ~21 hits' worth of seeds to be stable (the UnifiedRandom
        // re-pin widened it from the FastRandom-era 4096).
        let grew = (1..65536u64).any(|seed| {
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_shell_pile(&mut w, 5, 100, 0.0, 0.0, false, &mut rng)
        });
        assert!(grew, "a calm dry day grows a shell pile on the beach");
        let pile = w.tile(5, 100).is_some_and(|t| t.active() && t.kind == 324)
            || w.tile(5, 100)
                .is_some_and(|t| t.active() && t.kind == 81);
        assert!(pile, "the pile is a seashell or a coral");

        // A03-GR6-7 (a): the seashell 324 style and the wet coral 81 arm
        // (`:72917-72946`). On a DRY cell the coral condition
        // `Main.tile[i, k].liquid >= 230` is false, so every successful roll
        // takes the else arm: a 324 with the rolled style
        // (`RollRandomSeaShellStyle` + `Place1x1`'s `frameX = 22 * Next(3)`).
        let build = |liquid: u8| {
            let mut w = world();
            w.world_surface = 100.0;
            for dx in -30i32..=30 {
                let i = w.index(5 + dx.max(0) as i32, 101);
                w.tiles[i] = crate::tile::Tile {
                    kind: 53,
                    flags: crate::tile::FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            let i = w.index(5, 100);
            w.tiles[i].liquid = liquid;
            w
        };
        let mut w324 = build(0);
        let mut shell = None;
        for seed in 1..65536u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if grow_shell_pile(&mut w324, 5, 100, 0.0, 0.0, false, &mut rng) {
                let t = w324.tile(5, 100).copied().expect("the pile");
                assert_eq!(t.kind, 324, "a dry cell takes the 324 else arm (liquid < 230)");
                shell = Some(t);
                break;
            }
        }
        let shell = shell.expect("some seed hits the 1/3000 roll and writes 324");
        assert_eq!(shell.kind, 324, "the seashell fallback");
        assert_eq!(shell.frame_x % 22, 0, "Place1x1's 22 * Next(3) frameX");
        assert!(shell.frame_x < 66, "frameX stays inside the 3 columns");
        assert_eq!(shell.frame_y % 22, 0, "the rolled style rides frameY");
        assert!(shell.frame_y < 110, "the 5 seashell styles (0..=4)");

        // A WET cell (`liquid = 255 >= 230` at `(5, 100)`, solid sand below)
        // reaches the coral arm: `Next(2) == 0` places 81, a miss writes 324.
        let wet = build(255);
        let mut saw_coral = false;
        let mut saw_shell = false;
        for seed in 1..65536u64 {
            let mut w = wet.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            if grow_shell_pile(&mut w, 5, 100, 0.0, 0.0, false, &mut rng) {
                match w.tile(5, 100).map(|t| t.kind) {
                    Some(81) => saw_coral = true,
                    Some(324) => saw_shell = true,
                    other => panic!("unexpected pile kind {other:?}"),
                }
                if saw_coral && saw_shell {
                    break;
                }
            }
        }
        assert!(saw_coral, "a wet cell with Next(2) == 0 places the coral 81");
        assert!(
            saw_shell,
            "a wet cell that misses the coral roll writes the seashell 324"
        );

        // A03-GR6-7 (b): the `num8 < num6` density gate (`:72902-72915`): a
        // crowded ±Num(8, 11) box (12 shells, past the max `Next(2, 5)` cap)
        // refuses the pile. The odds gate (`Next(3000)`) precedes the box
        // count, so drive seeds that already pass `Next(3000) == 0` (a blind
        // seed sweep would miss the density gate ~25% of the time).
        let mut crowded = build(0);
        for &sx in &[3i32, 4, 6, 7] {
            for &sy in &[98i32, 99, 101] {
                put(&mut crowded, sx, sy, 324, 0);
            }
        }
        let mut crowded_seeds = 0;
        for seed in 0..200_000i32 {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(3000) != 0 {
                continue;
            }
            let mut w = crowded.clone();
            let mut rng = UnifiedRandom::new(seed);
            assert!(
                !grow_shell_pile(&mut w, 5, 100, 0.0, 0.0, false, &mut rng),
                "a crowded ±Next(8,11) box refuses the pile (seed {seed})"
            );
            crowded_seeds += 1;
            if crowded_seeds == 4 {
                break;
            }
        }
        assert_eq!(crowded_seeds, 4, "found seeds that pass the Next(3000) odds gate");
    }

    #[test]
    fn the_beach_shells_arm_refuses_the_gates() {
        // A03-GR5-10: the weather sentence is dropped from this doc — the test
        // only drives calm/dry (`wind 0`, `rain false`); the `num5` storm
        // clamp (`:72878-72887`) is not exercised here.
        let mut w = world();
        w.world_surface = 100.0;
        // Sand under the INLAND probe too, so the refusal is the margin gate
        // (`i < BEACH_DISTANCE || i > width - BEACH_DISTANCE`, `:72876`) and
        // not the missing sand below.
        for dx in -30i32..=30 {
            let i = w.index(2000 + dx.max(0) as i32, 101);
            w.tiles[i] = crate::tile::Tile {
                kind: 53,
                flags: crate::tile::FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let mut rng = UnifiedRandom::new(3);
        let pristine = rng.clone();
        // Mid-world (outside the beach margins) never grows and draws no RNG:
        // the margin gate precedes the `Next(num5)` odds roll (`:72876-72888`).
        assert!(
            !grow_shell_pile(&mut w, 2000, 100, 0.0, 0.0, false, &mut rng),
            "the inland cell is refused"
        );
        assert_eq!(
            rng, pristine,
            "the margin gate refuses before the Next(3000) odds draw"
        );
        // The beach cell with no sand under it (the floor is stone). The
        // `Next(3000)` odds gate precedes the sand scan (`:72888-72894`), so
        // drive seeds that pass the odds roll (a blind 255-seed sweep has a
        // ~92% chance of never reaching the sand check).
        let mut w2 = world();
        w2.world_surface = 100.0;
        for dx in -30i32..=30 {
            let i = w2.index(5 + dx.max(0) as i32, 101);
            w2.tiles[i] = crate::tile::Tile {
                kind: 1,
                flags: crate::tile::FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let mut stone_seeds = 0;
        for seed in 0..200_000i32 {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(3000) != 0 {
                continue;
            }
            let mut rng2 = UnifiedRandom::new(seed);
            assert!(
                !grow_shell_pile(&mut w2, 5, 100, 0.0, 0.0, false, &mut rng2),
                "no sand under the cell yet the pile grew (seed {seed})"
            );
            stone_seeds += 1;
            if stone_seeds == 4 {
                break;
            }
        }
        assert_eq!(stone_seeds, 4, "found seeds that pass the Next(3000) odds gate");
    }

    /// The cactus arm's fork (`:57273-57336`): a standing column forks into
    /// the side shoots (the left/right clearance checks behind `Next(3)`) or
    /// the tip (`num6 < Next(2,8)` with the diagonals clear), and the lean
    /// arm (`:57338-57348`) fills the free cell when the column leans.
    ///
    /// A03-GR5-4: the flags read `tile[num, j - 1]` — the cell ABOVE the
    /// ARGUMENT cell (`:57292`), not the column top. The old fixture put `j`
    /// at the column's top (air above), so both flags were always false and
    /// the side shoots were never exercised.
    #[test]
    fn the_cactus_forks_into_the_side_shoots_and_the_tip() {
        // A sand field with a carved pocket: the column at y 29..=30 plus the
        // shoot cell the flags read at y = 28 (num6 = 1).
        let mut base = World::new("t".into(), 60, 80);
        base.world_surface = 40.0;
        for x in 0..60 {
            for y in 30..80 {
                let i = base.index(x, y);
                base.tiles[i] = crate::tile::Tile {
                    kind: 53,
                    ..Default::default()
                };
                base.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The air pocket around the column so both 5-cell clearance checks
        // pass: y 28..=30 over x 28..=32 (the floor stays at y = 31).
        for x in 28..=32 {
            for y in 28..=30 {
                let i = base.index(x, y);
                base.tiles[i] = crate::tile::Tile::default();
            }
        }
        // The column (j = 29 is the argument; 30 is the stack bottom) and the
        // shoot cell ABOVE the argument (`tile[30, 28]`).
        for y in 28..=30 {
            let i = base.index(30, y);
            base.tiles[i] = crate::tile::Tile {
                kind: 80,
                ..Default::default()
            };
            base.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut left = 0;
        let mut right = 0;
        let mut runs = 0;
        for seed in 1u64..800 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            // j = 29: the walk runs down to the non-80 row 31, num6 = 1.
            grow_cactus(&mut w, 30, 29, &mut rng);
            runs += 1;
            // The side shoots at (29, 29) / (31, 29) (`Next(3)` arm 0/1).
            if w.tile(29, 29).is_some_and(|t| t.active() && t.kind == 80) {
                left += 1;
            }
            if w.tile(31, 29).is_some_and(|t| t.active() && t.kind == 80) {
                right += 1;
            }
        }
        assert!(left > 0, "the column forks LEFT ({left} over {runs} picks)");
        assert!(right > 0, "the column forks RIGHT ({right} over {runs} picks)");

        // The tip arm: the same column with the cell ABOVE the argument
        // (`(30, 28)`) INACTIVE and the diagonals `(29, 28)`/`(31, 28)` clear —
        // the old fixture made `(30, 28)` an active 80, so the C# guard
        // `!Main.tile[num, num2 - 1].active()` (`:57326`) was always false and
        // the `num6 < Next(2, 8)` tip branch was unreachable.
        let mut tip_base = World::new("t".into(), 60, 80);
        tip_base.world_surface = 40.0;
        for x in 0..60 {
            for y in 30..80 {
                let i = tip_base.index(x, y);
                tip_base.tiles[i] = crate::tile::Tile {
                    kind: 53,
                    ..Default::default()
                };
                tip_base.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 28..=32 {
            for y in 28..=30 {
                let i = tip_base.index(x, y);
                tip_base.tiles[i] = crate::tile::Tile::default();
            }
        }
        // The column (j = 29 is the argument; 30 is the stack bottom); the
        // shoot cell above the argument stays inactive.
        for y in 29..=30 {
            let i = tip_base.index(30, y);
            tip_base.tiles[i] = crate::tile::Tile {
                kind: 80,
                ..Default::default()
            };
            tip_base.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut tips = 0;
        for seed in 1u64..200 {
            let mut w = tip_base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_cactus(&mut w, 30, 29, &mut rng);
            if w.tile(30, 28).is_some_and(|t| t.active() && t.kind == 80) {
                tips += 1;
            }
            assert!(
                !w.tile(29, 29).is_some_and(|t| t.active() && t.kind == 80),
                "no left shoot without an 80 above the argument"
            );
            assert!(
                !w.tile(31, 29).is_some_and(|t| t.active() && t.kind == 80),
                "no right shoot without an 80 above the argument"
            );
        }
        assert!(tips > 0, "the tip arm writes an 80 at (30, 28) ({tips} seeds)");
    }

    #[test]
    fn test_spread_1_cactus_plants_on_sand_with_the_box_gates() {
        // `GrowCactus` (:57158-57220): the sand arm needs the neighbours
        // above clear, <=3 cacti in the i±6 box and >10 sand in it.
        let mut w = world();
        for dx in -8..=8 {
            put(&mut w, 100 + dx, 200, 53, 0); // the sand floor
        }
        let mut rng = UnifiedRandom::new(7);
        grow_cactus(&mut w, 100, 200, &mut rng);
        assert!(w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 80), "the cactus planted");
        // A cactus crowding (4 in the box) refuses. The `:57180-57185`
        // 4th-cactus abort and the `:57188-57194` sand-count break stop the m-walk at the 11th sand column
        // (m = 104 in this 17-wide floor row), so the four cacti must sit
        // LEFT of that break to be counted (the +5 probe is never reached).
        let mut w = world();
        for dx in -8..=8 {
            put(&mut w, 100 + dx, 200, 53, 0);
        }
        for dx in [-3i32, -4, -5, -6] {
            put(&mut w, 100 + dx, 199, 80, 0); // 4 existing cacti
        }
        let mut rng = UnifiedRandom::new(7);
        grow_cactus(&mut w, 100, 200, &mut rng);
        assert!(w.tile(100, 199).is_none_or(|t| !t.active() || t.kind != 80), "the crowd gate");
    }

    // ---- W4-g40 desert chain: the runtime desert-surface growth arm --------

    #[test]
    fn the_sand_arm_grows_the_inland_cactus_at_next_300() {
        // `WorldGen.cs:73087-73090` — inland sand (x > beachDistance+20) with
        // the cell above free rolls Next(300) → GrowCactus. The oasis/sea-oat
        // rolls (Next(25)/Next(20)) precede it; a seed that misses both and
        // hits the 300 plants the cactus. The world is 4200 wide, x=2000 is
        // inland (380+20 < 2000 < 4200-380-20).
        let mut w = world();
        w.world_surface = 250.0;
        for dx in -8..=8 {
            put(&mut w, 2000 + dx, 200, 53, 0);
        }
        // Find a seed whose Next(25)!=0, Next(20)!=0, Next(300)==0 in order.
        let mut planted = false;
        for seed in 0..4000i32 {
            let mut w = world();
            w.world_surface = 250.0;
            for dx in -8..=8 {
                put(&mut w, 2000 + dx, 200, 53, 0);
            }
            let mut rng = UnifiedRandom::new(seed);
            update_world_overground_tile(&mut w, 2000, 200, true, false, 0.0, 0.0, &mut rng);
            if w.tile(2000, 199).is_some_and(|t| t.active() && t.kind == 80) {
                planted = true;
                break;
            }
        }
        assert!(planted, "some seed plants the inland cactus through the sand arm");
    }

    #[test]
    fn the_sea_oat_arm_advances_the_frame_and_checks_water() {
        // `WorldGen.cs:73039-73045` — the 529 oat: CheckSeaOat (water) then
        // Next(20)==0 → GrowSeaOat (frameX += 90 while < 180). An inland oat
        // with no water nearby fails CheckSeaOat and is killed.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 2000, 200, 53, 0); // the sand floor
        put(&mut w, 2000, 199, 529, 0); // the oat, frameX 0
        // No water inland → CheckSeaOat kills it.
        let mut rng = UnifiedRandom::new(7);
        update_world_overground_tile(&mut w, 2000, 199, true, false, 0.0, 0.0, &mut rng);
        assert!(w.tile(2000, 199).is_none_or(|t| !t.active()), "the dry inland oat dies");

        // A03-GR5-9: the WET half — an inland water band inside
        // `SeaOatWaterCheck`'s 45/20 box (x 1955..2045, y 179..219) passes the
        // check, and the `Next(20)` step then advances the frame 0 → 90 → 180
        // and stops there (`:58932-58943`). 123 full cells >> the 20-unit floor.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 2000, 200, 53, 0);
        put(&mut w, 2000, 199, 529, 0);
        for x in 1980..2021 {
            for y in 180..183 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let mut rng = UnifiedRandom::new(7);
        let mut saw90 = false;
        let mut saw180 = false;
        for _ in 0..2000 {
            update_world_overground_tile(&mut w, 2000, 199, true, false, 0.0, 0.0, &mut rng);
            let t = w.tile(2000, 199).expect("the oat cell");
            assert!(
                t.active() && t.kind == 529,
                "the wet oat survives CheckSeaOat"
            );
            assert!(t.frame_x <= 180, "GrowSeaOat stops at 180 (never 270)");
            if t.frame_x == 90 {
                saw90 = true;
            }
            if t.frame_x == 180 {
                saw180 = true;
            }
        }
        assert!(saw90, "the Next(20) step advances frameX to 90");
        assert!(saw180, "the second step reaches 180");
    }

    #[test]
    fn the_oasis_plant_arm_kills_on_failed_boosted_water_check() {
        // `WorldGen.cs:73094-73104` — the 530 plant kills itself when
        // OasisPlantWaterCheck(boost:true) fails. An inland plant with no
        // water dies.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 2000, 200, 53, 0);
        put(&mut w, 2000, 199, 530, 0);
        let mut rng = UnifiedRandom::new(7);
        update_world_overground_tile(&mut w, 2000, 199, true, false, 0.0, 0.0, &mut rng);
        assert!(w.tile(2000, 199).is_none_or(|t| !t.active()), "the dry oasis plant dies");
    }

    #[test]
    fn the_grow_cactus_sand_arm_copies_paint() {
        // `WorldGen.cs:57214-57219` — the new cactus cell copies the sand
        // cell's paint/coating and runs SquareTileFrame. The port writes the
        // paint (meta) from the source sand cell. A03-GR5-11: the old name
        // claimed the reframe, but the frame effect is not asserted here (the
        // `SquareTileFrame` call rides the write, `growth.rs` sand arm).
        let mut w = world();
        for dx in -8..=8 {
            put(&mut w, 100 + dx, 200, 53, 0);
        }
        // Paint the seed sand cell.
        let si = w.index(100, 200);
        w.tiles[si].set_paint(5);
        let mut rng = UnifiedRandom::new(7);
        grow_cactus(&mut w, 100, 200, &mut rng);
        let cactus = w.tile(100, 199).expect("the cactus");
        assert!(cactus.active() && cactus.kind == 80);
        assert_eq!(cactus.paint(), 5, "the paint rides from the sand cell");
    }

    #[test]
    fn test_spread_2_grass_grows_over_dirt_and_the_spikes_grow() {
        // `UpdateWorld_GrassGrowth` (WorldGen.cs:75101+): the 3x3 scan converts the
        // dirt neighbours to grass; the flower-27 exclusion; the spike arms
        // grow on the matching grass with the density gates. The scan half
        // rides the UNDERGROUND slice (kind 2 is no longer in its table —
        // W4-g42 D1); the overworld kind-2 dirt spread is
        // `overworld::overworld_grass_growth` (the :74644 arm).
        let mut w = world();
        w.world_surface = 250.0; // the surface below the cells
        put(&mut w, 100, 200, 2, 0); // the grass seed cell
        put(&mut w, 101, 200, 0, 0); // the dirt neighbour
        let mut rng = UnifiedRandom::new(7);
        overworld::overworld_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, None);
        assert!(
            w.tile(101, 200).is_some_and(|t| t.kind == 2),
            "the dirt converted to grass"
        );
        // The spike: the THORN tile itself is the updated cell (the C#
        // `:74104-74114` arm triggers on 32/352, not on the grass) — the
        // diamond needs the land grass with a standing thorn above it.
        let mut w = world();
        w.world_surface = 250.0; // the surface below the cells
        put(&mut w, 100, 201, 199, 0); // the land type below the thorn
        put(&mut w, 101, 201, 199, 0);
        put(&mut w, 100, 200, 352, 0); // the thorn being updated
        put(&mut w, 100, 199, 352, 0); // the standing thorn over the land
        let mut rng = UnifiedRandom::new(7);
        let mut grew = false;
        for tick in 0..200 {
            update_world_overground_tile(&mut w, 100, 200, true, false, 0.0, 0.0, &mut rng);
            // The walk lands at a free neighbour of the thorn; the world's
            // 352 count is the observable.
            let n352 = w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 352)
                .count();
            if n352 > 2 {
                grew = true;
                break;
            }
        }
        assert!(grew, "the thorn grew eventually");
    }


    #[test]
    fn the_driver_picks_at_the_verbatim_rates() {
        // 4200×400 tiles at rate 1: the overground 3e-5·tiles = 50 picks,
        // ×1.5 raining = 75; the underground 1.5e-5·tiles = 25.
        // The C# loops are `for (i; (double)i < count; i++)`
        // (`WorldGen.cs:72336/72376/72388`), so a fractional bound takes
        // `ceil(bound)` picks: 50.4→51, 75.6→76, 25.2→26 (c0531 F1).
        let mut w = world();
        let mut rng = UnifiedRandom::new(9);
        let picks = update_world(&mut w, 1, false, false, true, true, 0.0, 0.0, &mut rng);
        assert_eq!(picks, 51 + 26);
        let picks = update_world(&mut w, 1, true, false, true, true, 0.0, 0.0, &mut rng);
        assert_eq!(picks, 76 + 26);
        // The frozen time picks nothing.
        let picks = update_world(&mut w, 1, false, true, true, true, 0.0, 0.0, &mut rng);
        assert_eq!(picks, 0);
        // The spread-stop flag changes no pick budget — `WorldGen.UpdateWorld`
        // only hands `AllowedToSpreadInfections` to the tile arms
        // (`:71502-71507`).
        let picks = update_world(&mut w, 1, false, false, false, true, 0.0, 0.0, &mut rng);
        assert_eq!(picks, 51 + 26);
    }

    /// W4-g83 wiring witness (contract §3): the overground vine chain rides
    /// the END of `update_world_overground_tile` (the C# `:73310`
    /// `if (tile.nactive())` block after the grass/moss arms) — a dirt pick
    /// with a free cell below grows the plain vine 52 through the DISPATCHER
    /// (the plain arm's `Next(1)` always fires), on the caller's stream.
    #[test]
    fn w4_g83_the_overground_dispatcher_grows_the_vine_tail() {
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 200, 2, 0); // the dirt pick, free cell below
        let mut rng = UnifiedRandom::new(7);
        update_world_overground_tile(&mut w, 100, 200, true, false, 0.0, 0.0, &mut rng);
        assert!(
            w.tile(100, 201).is_some_and(|t| t.active() && t.kind == 52),
            "the vine chain ran at the fn tail"
        );
        // The grown vine carries NO port-only frame-important flag (the
        // write is dropped at wiring — C# never marks the 8 kinds).
        assert!(
            !w.frame_important.get(52).copied().unwrap_or(false),
            "vine 52 is not frame-important (Main.cs census)"
        );
    }

    /// W4-g83 SELF-CONSISTENCY pin (contract §3, seam 5): the overground vine
    /// write's draws ride the CALLER's stream — the dispatcher's tail adds
    /// EXACTLY the vine arm's draws, no new stream and no reseed. The twin
    /// drives the same ported functions by hand on a fresh same-seed stream;
    /// equal `UnifiedRandom` state proves the port's OWN call schedule is
    /// unchanged. A03-GR5-7: this is NOT a C#-order witness (the twin replays
    /// the port's own `plant_dye`/`grow_overground_vines`, so a wrong draw
    /// order inside them cannot be seen here) — hence the retitle.
    #[test]
    fn w4_g83_the_vine_write_matches_the_manual_twin() {
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 199, 2, 0); // the dirt support above
        put(&mut w, 100, 200, 52, 0); // the vine pick, free cell below
        let mut rng = UnifiedRandom::new(11);
        update_world_overground_tile(&mut w, 100, 200, true, false, 0.0, 0.0, &mut rng);
        // The twin: the dye head draws Next(3000) (plant_dye on a 52 cell
        // draws nothing — no matching arm), then the vine chain.
        let mut twin = UnifiedRandom::new(11);
        let mut tw = world();
        tw.world_surface = 250.0;
        put(&mut tw, 100, 199, 2, 0);
        put(&mut tw, 100, 200, 52, 0);
        if twin.next_max(3000) == 0 {
            crate::growth::plant_dye(&mut tw, 100, 200, false, &mut twin);
        }
        crate::vine_growth::grow_overground_vines(&mut tw, 100, 200, &mut twin);
        assert_eq!(rng, twin, "the vine write consumed exactly the UpdateWorldGen prefix");
        assert_eq!(w.tiles, tw.tiles, "the same vine landed");
    }

    /// W4-g83 wiring witness (contract §3): the jungle-thorn arm rides the
    /// UNDERGROUND dispatcher right after `grow_vine_arm` (`:74478-74481`,
    /// `GrowSpike(69, 60)` NO roll) — a 69 pick with the diamond's standing
    /// thorn grows a new 69; the dead overground-69 arm is deleted (an
    /// overground 69 pick never fires it: 69 is not a `grass_pass` member).
    #[test]
    fn w4_g83_the_jungle_thorn_rides_the_underground_dispatcher() {
        let mut w = world();
        w.world_surface = 100.0;
        // The diamond seed: a 69 standing on the jungle grass 60 within the
        // radius-7 walk of the pick (100, 200).
        put(&mut w, 100, 200, 69, 0);
        put(&mut w, 103, 201, 60, 0);
        put(&mut w, 103, 200, 69, 0);
        let mut grew = false;
        for seed in 1u64..200 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 100, 200, 3, true, true, false, &mut rng);
            let n69 = w.tiles.iter().filter(|t| t.active() && t.kind == 69).count();
            if n69 > 2 {
                grew = true;
                break;
            }
        }
        assert!(grew, "the underground thorn arm grew a third 69");
        // The overground dispatcher does NOT fire the 69 arm (deleted).
        let mut w2 = world();
        w2.world_surface = 250.0;
        put(&mut w2, 100, 200, 69, 0);
        put(&mut w2, 103, 201, 60, 0);
        put(&mut w2, 103, 200, 69, 0);
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..50 {
            update_world_overground_tile(&mut w2, 100, 200, true, false, 0.0, 0.0, &mut rng);
        }
        let n69 = w2.tiles.iter().filter(|t| t.active() && t.kind == 69).count();
        assert_eq!(n69, 2, "the dead overground-69 arm stays dead");
    }

    // ==== c-world-p1: C2-1 / C2-2 / C2-3 / C2-5 / C2-6 ======================

    /// A shelf world for the overground arms: `width`-wide, a REAL surface
    /// (`worldSurface > 50`, so C2-16's `isThereAWorldSurface` gate opens the
    /// overground loop), one active dirt shelf row at 61 (air above). The
    /// floor sits below the surface band so `PlantAlch` always reaches it.
    fn shelf_world(width: i32) -> World {
        let mut w = World::new("c2".into(), width, 81);
        w.world_surface = 60.0;
        w.rock_layer = 40.0;
        for x in 0..width {
            let i = w.index(x, 61);
            w.tiles[i] = Tile {
                kind: 0,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// C2-1 (`WorldGen.cs:72336-72342`): the alch-seed gate calls `PlantAlch()`
    /// and then CONTINUES — the pick and the tile update still run. The old
    /// `continue` skipped both, so a gate-firing seed produced zero picks and
    /// no herb.
    ///
    /// A03-GR6-8: the gate's `Main.rand.Next(num7 * 100)` and the picks'
    /// `genRand` draws share ONE stream in the C# too — inside
    /// `using (Main.SwapRandom("UpdateWorldGen"))` the `WorldGen.genRand`
    /// property returns `Main.rand` (`WorldGen.cs:4349`, `Main.cs:18082`), so
    /// the single `UnifiedRandom` this test drives is faithful, not a
    /// port-only unification.
    #[test]
    fn c2_1_the_alch_gate_plants_and_still_runs_the_pick() {
        let w = shelf_world(41);
        let mut found = false;
        for seed in 0..200_000i32 {
            let mut probe = UnifiedRandom::new(seed);
            if !alch_seed_skips(&w, &mut probe) {
                continue;
            }
            let mut w2 = w.clone();
            let mut rng = UnifiedRandom::new(seed);
            let picks = update_world(&mut w2, 24, false, false, true, true, 0.0, 0.0, &mut rng);
            let area = w2.width as f64 * w2.height as f64;
            // The C# pick loops take `ceil` of a fractional bound
            // (`WorldGen.cs:72336/72376/72388`, c0531 F1); the multipliers are
            // float32 products (`3E-05f * (float)rate`, `:72309`) widened to
            // double (`:72322`).
            let m1 = (3e-5f32 * 24.0f32) as f64;
            let m3 = (1.5e-5f32 * 24.0f32) as f64;
            let expected = (area * m1).ceil() as u32 + (area * m3).ceil() as u32;
            assert_eq!(picks, expected, "the gate must not skip the pick (seed {seed})");
            assert!(
                w2.tiles.iter().any(|t| t.active() && t.kind == 82),
                "PlantAlch planted a herb on the shelf (seed {seed})"
            );
            found = true;
            break;
        }
        assert!(found, "some seed fires the alch gate");
    }

    /// C2-2 (`WorldGen.cs:74131-74322`): the PRE-wall vine arm runs at most
    /// ONCE per pick (the duplicate unconditional call is deleted).
    ///
    /// A03-GR6-4: the old title claimed "the arm runs at most ONCE per pick",
    /// which contradicts the C# — a 62 pick also reaches the INDEPENDENT
    /// post-wall arm (`:74651-74688`, `vine_growth::
    /// grow_underground_post_wall_vines`), which the counter below does not
    /// see. This witness covers the pre-wall call only.
    #[test]
    fn c2_2_the_pre_wall_vine_arm_runs_at_most_once_per_pick() {
        let mut w = world();
        w.world_surface = 100.0;
        put(&mut w, 100, 199, 60, 0); // the jungle grass above
        put(&mut w, 100, 200, 62, 0); // the vine-family pick (air below)
        super::VINE_ARM_CALLS.store(0, std::sync::atomic::Ordering::Relaxed);
        let mut rng = UnifiedRandom::new(5);
        update_world_underground_tile(&mut w, 100, 200, 3, true, true, false, &mut rng);
        assert_eq!(
            super::VINE_ARM_CALLS.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "the PRE-wall vine arm runs exactly once per pick"
        );
    }

    /// C2-3 (`WorldGen.cs:74727-74768`): the post-wall second chain - a 70
    /// mushroom pick (SpreadUnderground, so the pre-wall vine arm never fires)
    /// grows a 528 vine below at the `Next(70)` odds.
    #[test]
    fn c2_3_the_post_wall_chain_grows_an_underground_vine() {
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 100, 200, 70, 0);
        let mut grew = false;
        for seed in 1u64..4000 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 100, 200, 3, true, true, false, &mut rng);
            if w.tile(100, 201)
                .is_some_and(|t| t.active() && t.kind == 528)
            {
                grew = true;
                break;
            }
        }
        assert!(grew, "the post-wall 70 -> 528 arm grew a vine");
    }

    /// C2-5 (`WorldGen.cs:72960-73105`): the overground arms that were absent
    /// — the `liquid > 32` lily/cattail (inactive), the 147 family's
    /// `PlaceTight`, the 78/380/579 above-PlaceTile(3), and the 3 -> 73 /
    /// 110 -> 113 bloom conversions.
    #[test]
    fn c2_5_the_overground_liquid_tight_leaf_and_bloom_arms() {
        // (1) liquid > 32 on an inactive water cell: the two Next(600) draws
        // run `PlaceLilyPad` (pad on the water-surface cell) or `PlaceCatTail`
        // (stalk on the ground cell). The column is valid for BOTH: a 6-deep
        // water column over grass 2 (lily depth 3..12, cattail depth 2..7).
        let mut base = World::new("liquid".into(), 1000, 200);
        base.world_surface = 50.0;
        base.rock_layer = 80.0;
        for y in 100..=105 {
            let i = base.index(500, y);
            base.tiles[i].liquid = 255;
        }
        let floor = base.index(500, 106);
        base.tiles[floor] = Tile {
            kind: 2,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        base.compute_column_surface();
        base.compute_chunks();
        let mut saw_lily = false;
        let mut saw_stalk = false;
        for seed in 0..5000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 500, 103, true, false, 0.0, 0.0, &mut rng);
            if w.tile(500, 100).map(|t| t.kind) == Some(518) {
                saw_lily = true;
            }
            if w.tile(500, 105).map(|t| t.kind) == Some(519) {
                saw_stalk = true;
            }
            if saw_lily && saw_stalk {
                break;
            }
        }
        assert!(saw_lily, "the liquid>32 arm placed a lily pad 518 on the surface");
        assert!(
            saw_stalk,
            "the liquid>32 arm placed a cattail 519 on the ground cell"
        );

        // (2) 147 -> PlaceTight (165 on the free cell below).
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 500, 200, 147, 0);
        let mut tight = false;
        for seed in 0..4000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 500, 200, true, false, 0.0, 0.0, &mut rng);
            if w.tile(500, 201)
                .is_some_and(|t| t.active() && t.kind == 165)
            {
                tight = true;
                break;
            }
        }
        assert!(tight, "the 147 arm placed a tight stalactite");

        // (3) 78 -> PlaceTile(3) one row above. The planter box needs a solid
        // support below: the tail SquareTileFrame runs CheckOnTable1x1 on the
        // 78 ring cell (`WorldGen.cs:43972-43980`), which kills a floating 78
        // (and then PlantCheck kills the grass above it).
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 500, 200, 78, 0);
        put(&mut base, 500, 201, 1, 0);
        let mut leaf = false;
        for seed in 0..20u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 500, 200, true, false, 0.0, 0.0, &mut rng);
            if w.tile(500, 199).is_some_and(|t| t.active() && t.kind == 3) {
                leaf = true;
                break;
            }
        }
        assert!(leaf, "the 78 arm placed grass 3 above");

        // (4) 3 -> 73 and (5) 110 -> 113 (Next(20) blooms).
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 500, 200, 3, 0);
        let mut bloom73 = false;
        for seed in 0..200u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 500, 200, true, false, 0.0, 0.0, &mut rng);
            if w.tile(500, 200).is_some_and(|t| t.kind == 73) {
                bloom73 = true;
                break;
            }
        }
        assert!(bloom73, "the tile-3 arm bloomed into 73");

        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 500, 200, 110, 0);
        let mut bloom113 = false;
        for seed in 0..200u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 500, 200, true, false, 0.0, 0.0, &mut rng);
            if w.tile(500, 200).is_some_and(|t| t.kind == 113) {
                bloom113 = true;
                break;
            }
        }
        assert!(bloom113, "the tile-110 arm bloomed into 113");
    }

    /// C2-6 (`WorldGen.cs:74630-74634` / `:73305-73309`): the infection wall
    /// arms run for EVERY pick, including an AIR cell with an evil wall. The
    /// old port reached them only on the nactive/actuated paths, so an air
    /// pick never spread.
    #[test]
    fn c2_6_the_wall_arms_run_for_air_picks() {
        fn fixture() -> World {
            let mut w = World::new("walls".into(), 120, 120);
            w.world_surface = 30.0;
            // A wall field around the pick.
            for x in 96..110 {
                for y in 60..70 {
                    set_wall(&mut w, x, y, 63);
                }
            }
            // The corruption source tile inside the wallDist box.
            put(&mut w, 104, 65, 23, 0);
            // The air pick: corruption wall, no tile.
            set_wall(&mut w, 102, 65, 69);
            w
        }
        // Underground: the air pick's wall arms convert a NEIGHBOUR (the pick
        // cell itself carries the corruption wall 69 and must be excluded —
        // otherwise the predicate is satisfied before any arm runs).
        let converted = |w: &World| {
            (96..110).any(|x| {
                (60..70).any(|y| {
                    (x, y) != (102, 65)
                        && w.tile(x, y).is_some_and(|t| t.wall != 63)
                })
            })
        };
        let mut converted_by_arm = false;
        for seed in 0..200u64 {
            let mut w = fixture();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 102, 65, 3, true, true, false, &mut rng);
            assert_eq!(w.tile(102, 65).map(|t| t.wall), Some(69), "the pick wall is untouched");
            if converted(&w) {
                converted_by_arm = true;
                break;
            }
        }
        assert!(
            converted_by_arm,
            "the underground air pick spread the evil wall to a neighbour"
        );

        // Overground: same fixture, the overground dispatcher.
        let mut converted_by_arm = false;
        for seed in 0..200u64 {
            let mut w = fixture();
            w.allowed_to_spread_infections = true;
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 102, 65, true, false, 0.0, 0.0, &mut rng);
            assert_eq!(w.tile(102, 65).map(|t| t.wall), Some(69), "the pick wall is untouched");
            if converted(&w) {
                converted_by_arm = true;
                break;
            }
        }
        assert!(
            converted_by_arm,
            "the overground air pick spread the evil wall to a neighbour"
        );
    }

    /// C2-4(a)/(b) (`WorldGen.cs:74131-74133`): the free-below gate is
    /// `!active() && !anyLava()`. Water below does NOT refuse the vine and is
    /// KEPT on the write (the old port required `liquid == 0` and zeroed it).
    #[test]
    fn c2_4_the_vine_arm_permits_water_below_and_keeps_it() {
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 100, 200, 60, 0);
        let si = base.index(100, 200);
        base.tiles[si].set_paint(7);
        let bi = base.index(100, 201);
        base.tiles[bi].liquid = 200;
        let mut grew = false;
        for seed in 0..20_000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_vine_arm(&mut w, 100, 200, &mut rng);
            let below = w.tile(100, 201).copied().unwrap();
            if below.active() && below.kind == 62 {
                assert_eq!(below.liquid, 200, "the water is kept (C# writes type/active only)");
                assert_eq!(below.paint(), 7, "CopyPaintAndCoating from the source cell");
                grew = true;
                break;
            }
        }
        assert!(grew, "the 60 -> 62 arm grew into the water");
    }

    /// C2-4(a) (`WorldGen.cs:74131`): the 60/62 arm's `Next(5)` is evaluated
    /// BEFORE the free-below gate, so a blocked-below pick has already spent
    /// the odds draw. The old port checked `below` first and spent nothing.
    #[test]
    fn c2_4_the_60_arm_spends_the_odds_before_the_below_gate() {
        let mut w = world();
        put(&mut w, 100, 200, 60, 0);
        put(&mut w, 100, 201, 1, 0); // a solid below blocks the write
        let mut chosen = None;
        for seed in 0..20_000u64 {
            let mut probe = UnifiedRandom::new(seed as i32);
            if probe.next_max(5) == 0 {
                chosen = Some((seed, probe.next()));
                break;
            }
        }
        let (seed, expected_next) = chosen.expect("a seed with Next(5) == 0 exists");
        let mut rng = UnifiedRandom::new(seed as i32);
        grow_vine_arm(&mut w, 100, 200, &mut rng);
        // Exactly the `Next(5)` was spent; the next value is the one the probe
        // sees after its own `Next(5)`.
        assert_eq!(rng.next(), expected_next, "the odds draw precedes the below gate");
        assert!(
            w.tile(100, 201).is_some_and(|t| t.kind == 1),
            "the blocked cell is untouched"
        );
    }

    /// C2-4(d) (`WorldGen.cs:46024-46058`, IsVine count at `:46043`): `GrowMoreVines` counts
    /// `TileID.Sets.IsVine[type]` — the active bit is not consulted.
    #[test]
    fn c2_4_grow_more_vines_counts_inactive_vine_types() {
        let mut w = world();
        // A 60 source (budget 60) and 61 INACTIVE vine-type cells in its box.
        put(&mut w, 2000, 200, 60, 0);
        let mut placed = 0;
        for x in 1996..=2004 {
            for y in 194..=210 {
                if placed == 61 {
                    break;
                }
                if (x, y) == (2000, 200) {
                    continue;
                }
                let idx = w.index(x, y);
                w.tiles[idx] = crate::tile::Tile {
                    kind: 62,
                    ..Default::default()
                };
                placed += 1;
            }
        }
        assert_eq!(placed, 61);
        assert!(
            !grow_more_vines(&w, 2000, 200),
            "61 inactive vine cells exceed the 60 budget"
        );
    }

    /// The underground 147 twin (`WorldGen.cs:74482-74518`): the five tight
    /// ice/snow plant kinds place `PlaceTight(i, j+1)` at `Next(10)`.
    #[test]
    fn c2_5_the_underground_147_twin_places_the_tight_plant() {
        let mut base = world();
        base.world_surface = 100.0;
        put(&mut base, 500, 200, 147, 0);
        let mut tight = false;
        for seed in 0..20_000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 500, 200, 3, true, true, false, &mut rng);
            if w.tile(500, 201)
                .is_some_and(|t| t.active() && t.kind == 165)
            {
                tight = true;
                break;
            }
        }
        assert!(tight, "the underground 147 arm placed a tight stalactite");
    }

    /// C1-2's growth half (`WorldGen.cs:72987-72998` SlowlyDies / `:73094-73103` oasis-530): the SlowlyDies and
    /// oasis-530 `KillTile` calls return loot records the caller must resolve.
    #[test]
    fn c1_2_the_growth_kills_queue_their_loot() {
        // SlowlyDies: a kind-3 grass submerged deeper than 32 units.
        let mut w = world();
        put(&mut w, 100, 200, 3, 0);
        let i = w.index(100, 200);
        w.tiles[i].liquid = 33;
        let mut kills = Vec::new();
        let mut rng = UnifiedRandom::new(3);
        update_world_overground_tile_ts(
            &mut w,
            100,
            200,
            true,
            false,
            0.0,
            0.0,
            true,
            true,
            &mut rng,
            None,
            Some(kill_queue_sink(&mut kills)),
        );
        assert!(!kills.is_empty(), "the SlowlyDies kill queued its record");

        // The oasis 530 fails its boosted water check on a dry cell.
        let mut w = world();
        put(&mut w, 500, 200, 530, 0);
        let mut kills = Vec::new();
        let mut rng = UnifiedRandom::new(3);
        update_world_overground_tile_ts(
            &mut w,
            500,
            200,
            true,
            false,
            0.0,
            0.0,
            true,
            true,
            &mut rng,
            None,
            Some(kill_queue_sink(&mut kills)),
        );
        assert!(!kills.is_empty(), "the 530 kill queued its record");
    }

    /// C2-9 (`WorldGen.cs:57281` — `CopyPaintAndCoating(tile)`): every cactus
    /// write copies the source cell's paint AND coating (Glow/Echo). The tip
    /// arm (`num6 == 0`) writes one cell above the single source cactus.
    ///
    /// A03-GR6-2: the old slope assertion was vacuous (the entry gate rejects
    /// sloped sources, so 0 -> 0 could not detect a clone). The coating bits
    /// `CopyPaintAndCoating` really carries are asserted instead.
    #[test]
    fn c2_9_the_cactus_writes_inherit_paint() {
        let mut w = world();
        w.world_surface = 100.0;
        put(&mut w, 100, 200, 80, 0);
        // Sand base: GrowCactus's SquareTileFrame runs CheckCactus, which kills
        // a cactus whose stack base is not on sand (:54139) — the real cactus
        // sits on a sand floor.
        put(&mut w, 100, 201, 53, 0);
        let i = w.index(100, 200);
        w.tiles[i].set_paint(7);
        w.tiles[i].flags |= FLAG_FULLBRIGHT;
        let extras = w.extras_at(i);
        w.set_extras_at(i, extras | 0x20);
        let mut rng = UnifiedRandom::new(3);
        grow_cactus(&mut w, 100, 200, &mut rng);
        let tip = w.tile(100, 199).copied().expect("the cactus tip cell");
        assert!(tip.active() && tip.kind == 80, "the tip landed");
        assert_eq!(tip.paint(), 7, "CopyPaintAndCoating from the source cactus");
        let ti = w.index(100, 199);
        assert!(tip.fullbright_block(), "the block Glow bit rides the copy");
        assert_eq!(w.extras_at(ti) & 0x20, 0x20, "the Echo bit rides the copy");
    }

    /// C2-10 (`WorldGen.cs:59024-59033`): `PlaceBamboo` copies the BELOW
    /// cell's `BlockColorAndCoating`, resets `frameX/frameY`, clears the
    /// half-brick and re-frames.
    ///
    /// The fixture must mark 571 frame-important: `World::new` starts with an
    /// EMPTY `frame_important` table (the generated-world `boot_statics` seeds
    /// it — `worldgen/pipeline.rs:6294` — and a `.wld` import carries the full
    /// table), and `place_bamboo`'s `SquareTileFrame` tail (the port's
    /// `edit::square_tile_frame_default` = the 3x3 `Check*` dispatch + the
    /// `after_edit` cosmetic reframe) then treats the frame-important bamboo
    /// 571 as an ordinary block and overwrites the reset frames with a block
    /// frame (`198, 54`). The C# keeps 571 out of `TileFrameCosmetic` —
    /// `Main.cs:7524`: `tileFrameImportant[571] = true;` — so `TileFrame`
    /// routes it to `CheckBamboo` (`WorldGen.cs:86486-86488`), which leaves
    /// `frameY = 0` and, with `frameX` already reset to 0 by `PlaceBamboo`
    /// (`:59028-59029`), keeps `frameX = 0` (`:59069-59105`).
    #[test]
    fn c2_10_place_bamboo_resets_frames_and_copies_the_below_colour() {
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[571] = true;
        w.world_surface = 100.0;
        // The jungle-grass ground below with a paint colour and a stale target
        // (stale frames, half-brick AND a non-zero slope so the resets are
        // observable — A03-GR6-1).
        put(&mut w, 100, 201, 60, 0);
        let bi = w.index(100, 201);
        w.tiles[bi].set_paint(7);
        let i = w.index(100, 200);
        w.tiles[i] = crate::tile::Tile {
            kind: 3,
            frame_x: 111,
            frame_y: 222,
            flags: FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK,
            ..Default::default()
        };
        w.tiles[i].set_slope(2);
        // GetWaterDepth walks DOWN from the target to the grass ground (y=201)
        // and then counts the water column ABOVE that ground: two wet rows on
        // and just above the target satisfy the 2..=5 window.
        for y in [199, 200] {
            let wi = w.index(100, y);
            w.tiles[wi].liquid = 255;
        }
        let mut rng = UnifiedRandom::new(3);
        assert!(place_bamboo(&mut w, 100, 200, &mut rng), "the stalk placed");
        let t = w.tile(100, 200).copied().expect("the bamboo cell");
        assert_eq!(t.kind, 571);
        assert!(!t.half_brick(), "halfBrick(false)");
        assert_eq!(t.slope(), 0, "slope(0) — the stale source slope is reset");
        assert_eq!(
            (t.frame_x, t.frame_y),
            (0, 0),
            "frameX = 0 / frameY = 0 (`:59028-59029` — A03-GR6-1)"
        );
        assert_eq!(t.paint(), 7, "BlockColorAndCoating from the cell below");
    }

    /// A05-0098 — `place_bamboo_sink`'s `SquareTileFrame(x, y)` tail
    /// (`WorldGen.cs:59033`) hands its `Check*` kill record to the growth sink:
    /// an unsupported 227 in the 3×3 ring (`CheckDye`
    /// `WorldGen.cs:86753-86755`) must reach the sink instead of being
    /// discarded.
    #[test]
    fn a05_0098_place_bamboo_flushes_check_kill_to_sink() {
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[571] = true;
        w.frame_important[227] = true;
        w.world_surface = 100.0;
        put(&mut w, 100, 201, 60, 0);
        put(&mut w, 100, 200, 3, 0);
        for y in [199, 200] {
            let wi = w.index(100, y);
            w.tiles[wi].liquid = 255;
        }
        // Unsupported dye plant in the ring: no solid floor below (101,201
        // empty) -> CheckDye kills it during the 3×3 walk.
        put(&mut w, 101, 200, 227, 170);
        let mut rng = UnifiedRandom::new(3);
        let mut kills: Vec<crate::edit::TileKill> = Vec::new();
        assert!(
            place_bamboo_sink(&mut w, 100, 200, &mut rng, Some(kill_queue_sink(&mut kills))),
            "the stalk placed"
        );
        assert!(
            !w.tile(101, 200).is_some_and(|t| t.active() && t.kind == 227),
            "CheckDye killed the unsupported 227 ring neighbour"
        );
        assert!(
            kills.iter().any(|k| k
                .cell_kills
                .iter()
                .any(|c| c.x == 101 && c.y == 200 && c.kind == 227)),
            "the CheckDye kill record reached the growth sink: {kills:?}"
        );
    }

    /// C2-8 (`WorldGen.cs:72896-72946`): after the sand scan the C# steps
    /// `k--` onto the cell ABOVE the sand before the 324 check, the density
    /// box, the liquid depth and the write, and copies the sand's paint.
    #[test]
    fn c2_8_the_shell_pile_writes_above_the_sand_with_the_sand_paint() {
        let mut base = world();
        base.world_surface = 100.0;
        // The sand row the scan stops on, with a paint colour.
        put(&mut base, 100, 90, 53, 0);
        let si = base.index(100, 90);
        base.tiles[si].set_paint(5);
        // Deep water at the row ABOVE the sand — the coral depth probe.
        let wi = base.index(100, 89);
        base.tiles[wi].liquid = 255;
        base.mark_chunk(100, 89);
        let mut placed = None;
        for seed in 0..80_000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_shell_pile(&mut w, 100, 80, 0.0, 0.0, false, &mut rng);
            if w
                .tile(100, 89)
                .is_some_and(|t| t.active() && t.kind == 81)
            {
                placed = Some(w);
                break;
            }
        }
        let w = placed.expect("a seed with the 1/3000 odds hit and the 1/2 coral roll");
        let coral = w.tile(100, 89).copied().unwrap();
        assert_eq!(coral.kind, 81, "the coral is on the cell ABOVE the sand");
        assert_eq!(coral.paint(), 5, "CopyPaintAndCoating(other = sand)");
        assert_eq!(
            w.tile(100, 90).map(|t| t.kind),
            Some(53),
            "the sand row itself is untouched"
        );
    }

    /// C2-16 (`WorldGen.cs:72320`): the overground loop is gated on
    /// `Main.isThereAWorldSurface` (`worldSurface > 50`). With no surface the
    /// tick only runs the underground loop.
    #[test]
    fn c2_16_a_missing_surface_skips_the_overground_loop() {
        let mut w = world();
        w.world_surface = 40.0; // `isThereAWorldSurface` false
        let mut rng = UnifiedRandom::new(1);
        let picks = update_world(&mut w, 24, false, false, true, true, 0.0, 0.0, &mut rng);
        // The underground loop's C# bound is `(double)i < count`, i.e.
        // `ceil(area * (1.5E-05f * (float)rate))` picks (`WorldGen.cs:72388`,
        // c0531 F1); the multiplier is a float32 product (`:72311`) widened to
        // double.
        let expected =
            ((w.width as f64 * w.height as f64) * ((1.5e-5f32 * 24.0f32) as f64)).ceil() as u32;
        assert_eq!(picks, expected, "only the underground loop ran");
        assert!(!w.grow_grass_underground, "the flag is cleared after the loop");
    }

    /// C2-17 (`WorldGen.cs:74622-74629`): the `else` arm runs the town-NPC
    /// walker for an ACTUATED pick too (the old port ran it only for the
    /// inactive arm).
    #[test]
    fn c2_17_an_actuated_pick_runs_the_town_npc_walker() {
        let mut w = world();
        w.world_surface = 100.0;
        let i = w.index(100, 200);
        w.tiles[i].flags = FLAG_ACTIVE | crate::tile::FLAG_INACTIVE;
        let mut delay = 19;
        let mut requests: Vec<(i32, i32)> = Vec::new();
        let mut rng = UnifiedRandom::new(3);
        {
            let mut ts = TownSpawnWalker {
                invasion_type: 0,
                eclipse: false,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            update_world_overground_tile_ts(
                &mut w,
                100,
                200,
                true,
                false,
                0.0,
                0.0,
                true,
                true,
                &mut rng,
                Some(&mut ts),
                None,
            );
        }
        assert_eq!(delay, 0, "the actuated pick incremented the counter to fire");
        assert_eq!(requests, vec![(100, 200)], "the town-NPC intent queued");
    }

    /// X-C2-3 — `DontStarveTryWateringTile` (`WorldGen.cs:73734`): an
    /// exposed water-death object with no wire and no toggleable light is
    /// killed; a roof or a wire spares it.
    #[test]
    fn x_c2_3_the_watering_tail_kills_only_exposed_unwired_objects() {
        fn build(w: &mut World) {
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.compute_chunks();
        }
        // Exposed kind 51 (the global CheckWaterDeath table) -> killed.
        let mut w = World::new("dst".into(), 200, 200);
        build(&mut w);
        let i = w.index(100, 100);
        w.tiles[i] = crate::tile::Tile {
            kind: 51,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        dont_starve_try_watering_tile(&mut w, 100, 100, 0.0, &mut UnifiedRandom::new(1), None);
        assert!(!w.tile(100, 100).unwrap().active(), "the exposed object is killed");

        // A solid roof above the cast shelters it.
        let mut w = World::new("dst".into(), 200, 200);
        build(&mut w);
        let r = w.index(100, 50);
        w.tiles[r] = crate::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[r].flags |= FLAG_ACTIVE;
        let i = w.index(100, 100);
        w.tiles[i] = crate::tile::Tile {
            kind: 51,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        dont_starve_try_watering_tile(&mut w, 100, 100, 0.0, &mut UnifiedRandom::new(1), None);
        assert!(w.tile(100, 100).unwrap().active(), "the roof shelters it");

        // A wire at the cell spares it.
        let mut w = World::new("dst".into(), 200, 200);
        build(&mut w);
        let i = w.index(100, 100);
        w.tiles[i] = crate::tile::Tile {
            kind: 51,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(100, 100, crate::wiring::WireColor::Red, true);
        dont_starve_try_watering_tile(&mut w, 100, 100, 0.0, &mut UnifiedRandom::new(1), None);
        assert!(w.tile(100, 100).unwrap().active(), "the wire spares it");
    }

    /// c3042 — `UpdateWorld_UndergroundTile`'s 655 kill head
    /// (`WorldGen.cs:74060-74067`): `if (type == 655 && !NPC.AnyNPCs(262))
    /// KillTile(i, j);` — the Plantera thorns die (default drops, queued as a
    /// `KillTile` record) when the NPC is absent, and survive while it lives.
    #[test]
    fn c3042_the_underground_dispatcher_kills_655_when_plantera_is_dead() {
        let mut w = world();
        put(&mut w, 100, 200, 655, 0);
        let mut rng = UnifiedRandom::new(7);
        let mut kills = Vec::new();
        update_world_underground_tile_ts(
            &mut w,
            100,
            200,
            3,
            true,
            true,
            false,
            false,
            &mut rng,
            None,
            Some(kill_queue_sink(&mut kills)),
            &[],
        );
        assert!(
            !w.tile(100, 200).is_some_and(|t| t.active()),
            "the 655 thorns are killed without Plantera"
        );
        assert!(!kills.is_empty(), "the KillTile record is queued");

        let mut w2 = world();
        put(&mut w2, 100, 200, 655, 0);
        let mut rng = UnifiedRandom::new(7);
        update_world_underground_tile_ts(
            &mut w2,
            100,
            200,
            3,
            true,
            true,
            false,
            true,
            &mut rng,
            None,
            None,
            &[],
        );
        assert!(
            w2.tile(100, 200).is_some_and(|t| t.active() && t.kind == 655),
            "the thorns survive while Plantera lives"
        );
    }

    /// c3039 — `WorldGen.cs:72309-72312`: the pick-budget multipliers are
    /// float32 products (`3E-05f * (float)worldUpdateRate`, ...) widened to
    /// double. At 2100×600, rate 5 the float32 products give 189 overground
    /// picks (f64: 1260000·3e-5·5 = 189.00000000000003 → 190) plus 95
    /// underground = 284; the old f64 math ran 285.
    #[test]
    fn c3039_pick_budgets_use_the_csharp_float32_products() {
        let mut w = World::new("t".into(), 2100, 600);
        w.world_surface = 150.0;
        w.rock_layer = 300.0;
        let mut rng = UnifiedRandom::new(9);
        let picks = update_world(&mut w, 5, false, false, true, true, 0.0, 0.0, &mut rng);
        assert_eq!(picks, 189 + 95, "float32 products give 189 over + 95 under");
    }

    /// c3036/c3043 — `UpdateWorld_UndergroundTile`'s 444 arm
    /// (`WorldGen.cs:74323-74395`): the `Next(80)` draw is followed by the
    /// `!PlayerLOS(i, j)` gate (`:70199-70214`, short-circuit order), the 2×2
    /// `KillTile` sweep (`:74376`) queues its records, and the body writes the
    /// 444 cells.
    #[test]
    fn c3036_the_444_arm_gates_on_player_los_and_queues_its_kills() {
        let build = || {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 100.0;
            put(&mut w, 100, 99, 1, 0); // solid anchors above the pick cell
            put(&mut w, 101, 99, 1, 0);
            put(&mut w, 100, 100, 62, 0); // the jungle-vine pick
            w
        };
        let mut hit = None;
        for seed in 0..4000i32 {
            let mut w = build();
            let mut rng = UnifiedRandom::new(seed);
            let mut kills = Vec::new();
            update_world_underground_tile_ts(
                &mut w,
                100,
                100,
                3,
                false,
                true,
                false,
                true,
                &mut rng,
                None,
                Some(kill_queue_sink(&mut kills)),
                &[],
            );
            if w.tile(101, 101).is_some_and(|t| t.active() && t.kind == 444) {
                hit = Some((seed, w, kills));
                break;
            }
        }
        let (seed, w, kills) = hit.expect("some seed hits Next(80)==0 and writes the 444 body");
        assert_eq!(w.tile(100, 100).map(|t| t.kind), Some(444));
        assert!(
            kills.iter().any(|k| k.kind == 62),
            "the 2×2 KillTile sweep queued the pick cell's record"
        );
        // The same stream with a player box covering (100, 100): the Next(80)
        // draw is still consumed, the LOS gate suppresses the write and no
        // kill sweep runs.
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(seed);
        let mut kills2 = Vec::new();
        let players = [(true, 1600.0f32, 1600.0f32, 32.0f32, 48.0f32)];
        update_world_underground_tile_ts(
            &mut w2,
            100,
            100,
            3,
            false,
            true,
            false,
            true,
            &mut rng2,
            None,
            Some(kill_queue_sink(&mut kills2)),
            &players,
        );
        assert!(
            w2.tile(101, 101).is_none_or(|t| !(t.active() && t.kind == 444)),
            "PlayerLOS blocks the 444 body"
        );
        assert!(kills2.is_empty(), "no kill sweep ran while the player watches");
        assert!(w2.tile(100, 100).is_some_and(|t| t.active() && t.kind == 62));
    }

    /// c3040 — the sea-oat and oasis growth kills
    /// (`WorldGen.cs:58922` `CheckSeaOat`, `:48048` `PlaceOasisPlant`) run
    /// `KillTile` on the caller's genRand stream and queue their records; the
    /// old `kill_tile_legacy` reseeded from `world.seed` and dropped the record.
    #[test]
    fn c3040_sea_oat_and_oasis_kills_use_the_caller_stream_and_queue() {
        // CheckSeaOat: a dry inland 529 is killed; the record is queued.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 2000, 200, 529, 0);
        let mut rng = UnifiedRandom::new(7);
        let mut kills = Vec::new();
        update_world_overground_tile_ts(
            &mut w,
            2000,
            200,
            true,
            false,
            0.0,
            0.0,
            true,
            true,
            &mut rng,
            None,
            Some(kill_queue_sink(&mut kills)),
        );
        assert!(!w.tile(2000, 200).is_some_and(|t| t.active()), "the dry oat dies");
        assert!(
            kills.iter().any(|k| k.kind == 529),
            "CheckSeaOat's KillTile queued its record"
        );

        // PlaceOasisPlant: the 3×2 529 strip is killed (noItem) and the 530
        // body is written; the water check passes through a water band.
        let mut w = world();
        w.world_surface = 250.0;
        for x in 980..=1020 {
            if let Some(t) = w.tile_mut(x, 90) {
                t.liquid = 255;
                t.set_liquid_kind(crate::tile::LiquidKind::Water);
            }
        }
        for x in 999..=1001 {
            put(&mut w, x, 101, 53, 0);
        }
        put(&mut w, 999, 100, 529, 0);
        put(&mut w, 1000, 100, 529, 0);
        put(&mut w, 1001, 100, 529, 0);
        put(&mut w, 1000, 99, 529, 0);
        let mut rng = UnifiedRandom::new(11);
        let mut kills = Vec::new();
        place_oasis_plant_runtime(
            &mut w,
            1000,
            100,
            530,
            &mut rng,
            Some(kill_queue_sink(&mut kills)),
        );
        assert!(
            w.tile(1000, 100).is_some_and(|t| t.active() && t.kind == 530),
            "the 530 body was written"
        );
        assert!(
            kills.iter().any(|k| k.kind == 529),
            "PlaceOasisPlant's noItem KillTile queued its records"
        );
    }

    /// c3034 — `GrowCactus`'s `SquareTileFrame` tail (`WorldGen.cs:57219`)
    /// rides the caller's genRand stream instead of the legacy seed-RNG
    /// (`legacy_gen_rng(world)`): a 549 in the 3×3 reframe with a 549 below
    /// re-rolls its tip column (`CheckUnderwaterPlant`, `Next(7, 13)`) on `rng`.
    #[test]
    fn c3034_the_cactus_reframe_tail_draws_the_caller_genrand() {
        let mut w = world();
        w.world_surface = 250.0;
        for x in 92..=108 {
            put(&mut w, x, 200, 53, 0); // the sand row
        }
        // 549 at (101, 200) with water above and its stalk below at (101, 201)
        // so CheckUnderwaterPlant takes the below_same Next(7, 13) re-roll.
        for y in 198..=200 {
            let i = w.index(101, y);
            w.tiles[i].liquid = 255;
        }
        let i549 = w.index(101, 200);
        w.tiles[i549].kind = 549;
        w.tiles[i549].flags |= FLAG_ACTIVE;
        put(&mut w, 101, 201, 549, 0);
        let mut rng = UnifiedRandom::new(5);
        let before = rng.clone();
        grow_cactus(&mut w, 100, 200, &mut rng);
        assert!(
            w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 80),
            "the cactus planted"
        );
        assert_ne!(rng, before, "the tail's 549 tip re-roll advanced the caller rng");
        let fx = w.tile(101, 200).map(|t| t.frame_x).unwrap_or(0);
        assert!(
            (7..=12).contains(&(fx / 18)),
            "CheckUnderwaterPlant re-rolled frameX on the caller stream (got {fx})"
        );
    }

    /// c3044 — `UpdateWorld_UndergroundTile`'s 396 sandstone arm
    /// (`WorldGen.cs:74396-74477`): every 396 pick draws `genRand.Next(80)`
    /// after the type gate and BEFORE the `!PlayerLOS(i, j)` read; a hit
    /// outside a player's line of sight runs the 485/751 placement body.
    #[test]
    fn c3044_the_sandstone_396_arm_draws_next_80_and_places_485() {
        // A bare 396 source: no anchors/upper guard -> only the dye head's
        // Next(2500) and the 396 arm's Next(80) ride the stream.
        let bare = || {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 100.0;
            put(&mut w, 100, 100, 396, 0);
            w
        };
        let mut w = bare();
        let mut rng = UnifiedRandom::new(7);
        update_world_underground_tile_ts(
            &mut w,
            100,
            100,
            3,
            false,
            true,
            false,
            true,
            &mut rng,
            None,
            None,
            &[],
        );
        let mut twin = UnifiedRandom::new(7);
        let _ = twin.next_max(2500);
        let _ = twin.next_max(80);
        assert_eq!(rng, twin, "the 396 pick consumed exactly the Next(80) roll");

        // Full 485 host: two solid 396 anchors at (i..i+2, j), the free upper
        // column and a painted source cell.
        let host = || {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 100.0;
            put(&mut w, 100, 100, 396, 0);
            put(&mut w, 101, 100, 396, 0);
            let si = w.index(100, 100);
            w.tiles[si].set_paint(3);
            w
        };
        let mut hit = None;
        for seed in 0..4000i32 {
            let mut w = host();
            let mut rng = UnifiedRandom::new(seed);
            update_world_underground_tile_ts(
                &mut w,
                100,
                100,
                3,
                false,
                true,
                false,
                true,
                &mut rng,
                None,
                None,
                &[],
            );
            if w.tile(100, 99).is_some_and(|t| t.active() && t.kind == 485) {
                hit = Some((seed, w));
                break;
            }
        }
        let (seed, w) = hit.expect("some seed hits Next(80)==0 and places the 485");
        assert_eq!(
            w.tile(100, 99).map(|t| t.paint()),
            Some(3),
            "CopyPaintAndCoating rides from the 396 source"
        );
        // The same seed with a player box covering the pick: Next(80) is still
        // drawn, the LOS gate blocks the placement.
        let mut w2 = host();
        let mut rng2 = UnifiedRandom::new(seed);
        let players = [(true, 1600.0f32, 1600.0f32, 32.0f32, 48.0f32)];
        update_world_underground_tile_ts(
            &mut w2,
            100,
            100,
            3,
            false,
            true,
            false,
            true,
            &mut rng2,
            None,
            None,
            &players,
        );
        assert!(
            !w2.tile(100, 99).is_some_and(|t| t.active() && t.kind == 485),
            "PlayerLOS blocks the 396 placement body"
        );
    }

    /// c3035 — `AnchorValid(SolidTile)`'s `!Main.tileNoAttach[type]` clause
    /// (`WorldGen.cs:52378`): 387 is `tileSolid` (`Main.cs:8658`) and
    /// `tileNoAttach` (`Main.cs:8660`), so it is refused while plain stone
    /// anchors.
    #[test]
    fn c3035_anchor_solid_tile_refuses_tile_no_attach() {
        let mut w = World::new("t".into(), 200, 200);
        put(&mut w, 100, 100, 1, 0);
        put(&mut w, 101, 100, 387, 0);
        assert!(anchor_solid_tile(&w, 100, 100), "plain solid stone anchors");
        assert!(
            !anchor_solid_tile(&w, 101, 100),
            "tileNoAttach 387 is refused even though tileSolid"
        );
        w.tile_mut(100, 100).unwrap().set_slope(1);
        assert!(
            !anchor_solid_tile(&w, 100, 100),
            "a sloped solid is not blockType 0"
        );
    }

    /// c3037 — after the beach shell arm the kill/bamboo arms read the LIVE
    /// `Main.tile[i, j].type` (`WorldGen.cs:72951`, `:72959`), not the type
    /// cached before the arm: a stale 571 must not consume a `Next(5)` (and a
    /// `PlaceBamboo` roll) once the shell has replaced the cell.
    #[test]
    fn c3037_shell_arm_stale_kind_does_not_feed_the_bamboo_arm() {
        let build = |stale: u16| {
            let mut w = world();
            w.world_surface = 100.0;
            put(&mut w, 5, 101, 53, 0); // the sand the scan stops on
            // The pick cell is inactive with a stale kind and no liquid.
            let i = w.index(5, 100);
            w.tiles[i] = Tile {
                kind: stale,
                ..Default::default()
            };
            w
        };
        let seed = (0..200_000i32)
            .find(|&seed| {
                let mut probe = UnifiedRandom::new(seed);
                probe.next_max(3000) == 0
            })
            .expect("a seed hits the 1/3000 shell-pile roll");
        let mut stale = build(571);
        let mut stale_rng = UnifiedRandom::new(seed);
        update_world_overground_tile(&mut stale, 5, 100, true, false, 0.0, 0.0, &mut stale_rng);
        let mut control = build(0);
        let mut control_rng = UnifiedRandom::new(seed);
        update_world_overground_tile(&mut control, 5, 100, true, false, 0.0, 0.0, &mut control_rng);
        assert!(
            stale
                .tile(5, 100)
                .is_some_and(|t| t.active() && matches!(t.kind, 81 | 324)),
            "the shell arm placed on the pick cell"
        );
        assert_eq!(
            stale_rng, control_rng,
            "live type is 81/324 in both: no stale 571 Next(5)/PlaceBamboo draw"
        );
        assert!(
            !stale.tile(5, 99).is_some_and(|t| t.active()),
            "no bamboo stalk above the new shell"
        );
    }

    /// c3038 — the sand arm's 81 placement reframes through the active
    /// `genRand` (`WorldGen.cs:60858` -> `SquareTileFrame`, `:4349`) and
    /// clears the block paint/Glow/Echo on the inactive target (`:60070-60073`
    /// `Clear(Tile | TilePaint | Slope)`).
    #[test]
    fn c3038_sand_arm_81_resets_coating_and_reframes_on_genrand() {
        let build = |with_plants: bool| {
            let mut w = world();
            w.world_surface = 250.0;
            // Pick cell: active sand (Conversion.Sand) at (100, 200).
            put(&mut w, 100, 200, 53, 0);
            // Target (100, 199): inactive, stale paint + Glow + Echo, deep
            // water for the 5-cell full-water gate (the placement clears the
            // coating, the water stays).
            let ti = w.index(100, 199);
            w.tiles[ti] = Tile {
                kind: 0,
                ..Default::default()
            };
            w.tiles[ti].set_paint(7);
            w.tiles[ti].flags |= FLAG_FULLBRIGHT;
            w.tiles[ti].liquid = 255;
            w.set_invisible_block(100, 199, true);
            for y in 195..=199 {
                w.tile_mut(100, y).unwrap().liquid = 255;
            }
            // Shared 549 support column at x = 101; only the two 549 cells
            // differ between the hit and control fixtures.
            for y in 196..=199 {
                w.tile_mut(101, y).unwrap().liquid = 255;
            }
            put(&mut w, 101, 200, 53, 0);
            if with_plants {
                // Two stacked 549s in the reframe 3×3: (101, 198) hits the
                // below-same arm Next(7,13) and (101, 199) the above-same arm
                // Next(1,8) (`WorldGen.cs:59193`, `:59204`).
                for y in 198..=199 {
                    let i = w.index(101, y);
                    w.tiles[i] = Tile {
                        kind: 549,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
                for y in 196..=199 {
                    w.tile_mut(101, y).unwrap().liquid = 255;
                }
            }
            w
        };
        // The dispatcher draws before the sand arm: dye Next(3000), then the
        // arm's Next(25), Next(20), Next(500) and Next(6). Pick a seed with
        // Next(3000)!=0, Next(25)!=0 and Next(500)==0.
        let mut seed = None;
        for s in 0..200_000i32 {
            let mut probe = UnifiedRandom::new(s);
            if probe.next_max(3000) == 0 {
                continue;
            }
            if probe.next_max(25) == 0 {
                continue;
            }
            let _ = probe.next_max(20);
            if probe.next_max(500) == 0 {
                seed = Some(s);
                break;
            }
        }
        let seed = seed.expect("a seed hits the 1/500 coral roll after Next(3000)/Next(25)");
        let mut hit = build(true);
        let mut hit_rng = UnifiedRandom::new(seed);
        update_world_overground_tile(&mut hit, 100, 200, true, false, 0.0, 0.0, &mut hit_rng);
        assert!(
            hit.tile(100, 199).is_some_and(|t| t.active() && t.kind == 81),
            "the sand arm placed the coral at y-1"
        );
        let coral = hit.tile(100, 199).copied().unwrap();
        assert_eq!(coral.paint(), 0, "Clear(TilePaint) resets the block paint");
        assert!(
            !coral.fullbright_block(),
            "Clear(TilePaint) resets the Glow bit"
        );
        assert!(
            !hit.invisible_block(100, 199),
            "Clear(TilePaint) resets the Echo bit"
        );
        // The control strips the 549 neighbours: its stream differs from the
        // hit only by the two CheckUnderwaterPlant re-rolls.
        let mut control = build(false);
        let mut control_rng = UnifiedRandom::new(seed);
        update_world_overground_tile(
            &mut control,
            100,
            200,
            true,
            false,
            0.0,
            0.0,
            &mut control_rng,
        );
        assert!(
            control
                .tile(100, 199)
                .is_some_and(|t| t.active() && t.kind == 81),
            "the control also places the coral"
        );
        let mut twin = control_rng;
        let _ = twin.next_range(7, 13);
        let _ = twin.next_range(1, 8);
        assert_eq!(
            hit_rng, twin,
            "SquareTileFrame's 549 re-rolls drew the caller's genRand"
        );
        let below_fx = hit.tile(101, 198).map(|t| t.frame_x).unwrap_or(0);
        let above_fx = hit.tile(101, 199).map(|t| t.frame_x).unwrap_or(0);
        assert!(
            (7..=12).contains(&(below_fx / 18)),
            "the 549's below-same re-roll Next(7,13) landed (got {below_fx})"
        );
        assert!(
            (1..=7).contains(&(above_fx / 18)),
            "the 549's above-same re-roll Next(1,8) landed (got {above_fx})"
        );
    }

    /// c3041 — the shell-pile writes repeat `PlaceTile(81)`'s support gate
    /// (`WorldGen.cs:60038-60045`) and `Place1x1(324)`'s `SolidTile2`/table
    /// gate (`:45642-45650`); `Next(6)`/`Next(3)` are drawn only after the
    /// gate, while `RollRandomSeaShellStyle()` still draws at the call site
    /// before the 324 gate (`:72919-72934`).
    #[test]
    fn c3041_shell_pile_gates_refuse_and_keep_the_csharp_rng_order() {
        // (a) coral 81: an occupied cell above refuses the write.
        let coral_world = |above_active: bool, liquid: u8| {
            let mut w = world();
            w.world_surface = 100.0;
            put(&mut w, 5, 101, 53, 0);
            let ti = w.index(5, 100);
            w.tiles[ti].liquid = liquid;
            if above_active {
                put(&mut w, 5, 99, 1, 0);
            }
            w
        };
        // A seed whose draws land on the coral branch:
        // Next(3000)==0, Next(2,5), Next(8,11), Next(2)==0.
        let coral_seed = (0..300_000i32)
            .find(|&seed| {
                let mut probe = UnifiedRandom::new(seed);
                probe.next_max(3000) == 0
                    && {
                        let _ = probe.next_range(2, 5);
                        let _ = probe.next_range(8, 11);
                        probe.next_max(2) == 0
                    }
            })
            .expect("a seed takes the coral branch");
        let mut blocked = coral_world(true, 255);
        let mut rng = UnifiedRandom::new(coral_seed);
        assert!(!grow_shell_pile(
            &mut blocked,
            5,
            100,
            0.0,
            0.0,
            false,
            &mut rng
        ));
        assert!(
            !blocked.tile(5, 100).is_some_and(|t| t.active()),
            "an active cell above refuses the 81 placement"
        );
        let mut twin = UnifiedRandom::new(coral_seed);
        let _ = twin.next_max(3000);
        let _ = twin.next_range(2, 5);
        let _ = twin.next_range(8, 11);
        let _ = twin.next_max(2);
        assert_eq!(
            rng, twin,
            "the refused 81 gate draws no Next(6) (coral Next(2) consumed)"
        );
        // The same seed with the cell above free places the coral.
        let mut open = coral_world(false, 255);
        let mut rng2 = UnifiedRandom::new(coral_seed);
        assert!(grow_shell_pile(
            &mut open,
            5,
            100,
            0.0,
            0.0,
            false,
            &mut rng2
        ));
        assert!(
            open.tile(5, 100)
                .is_some_and(|t| t.active() && t.kind == 81),
            "the open coral gate places 81"
        );

        // (b) 324: a bottom-sloped sand (slope 3) passes
        // SolidTileAllowBottomSlope (`!topSlope`, `:70928-70950`) but fails
        // SolidTile2's `slope() == 0` (`:71261`); the style roll still draws
        // before the gate and the refused gate draws no Next(3).
        let mut sloped = world();
        sloped.world_surface = 100.0;
        put(&mut sloped, 5, 101, 53, 0);
        sloped.tile_mut(5, 101).unwrap().set_slope(3);
        let seed = (0..100_000i32)
            .find(|&seed| {
                let mut probe = UnifiedRandom::new(seed);
                probe.next_max(3000) == 0
            })
            .expect("a seed hits the 1/3000 shell-pile roll");
        let mut rng3 = UnifiedRandom::new(seed);
        assert!(
            !grow_shell_pile(&mut sloped, 5, 100, 0.0, 0.0, false, &mut rng3),
            "the sloped sand fails the 324 SolidTile2 gate"
        );
        assert!(!sloped.tile(5, 100).is_some_and(|t| t.active()));
        let mut twin3 = UnifiedRandom::new(seed);
        let _ = twin3.next_max(3000);
        let _ = twin3.next_range(2, 5);
        let _ = twin3.next_range(8, 11);
        let _ = twin3.next_max(2);
        let _ = roll_sea_shell_style(&mut twin3);
        assert_eq!(
            rng3, twin3,
            "the 324 style roll precedes the gate; Next(3) follows it"
        );
    }

    /// c28168/c28170/c28171 — the underground kind-70 mushroom-grass arm
    /// (`WorldGen.cs:75334-75337`) must evaluate `PlayerLOS(i, j)` on the REAL
    /// player roster and forward `TreeGrowFXCheck(i, j - 1)` into the
    /// caller-owned growth sink (the old `GrowthFxCtx::default()` / throwaway
    /// `Vec::new()` dropped every request).
    #[test]
    fn c28168_the_underground_mushroom_grass_tree_fx_reaches_the_sink() {
        struct FxRecorder(Vec<(i32, i32)>);
        impl GrowthSink for FxRecorder {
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
            fn tree_grow_fx(
                &mut self,
                _world: &mut World,
                _rng: &mut UnifiedRandom,
                x: i32,
                y: i32,
            ) {
                self.0.push((x, y));
            }
        }
        let build = || {
            let mut w = world();
            w.world_surface = 100.0;
            for dx in -2i32..=2 {
                put(&mut w, 100 + dx, 200, 70, 0);
            }
            w
        };
        // A player standing on the mushroom grass: `player_los(100, 200)` holds.
        let players = [(true, 1600.0f32, 3200.0f32, 32.0f32, 48.0f32)];
        let mut hit: Option<i32> = None;
        for seed in 1i32..3000 {
            let mut w = build();
            let mut rng = UnifiedRandom::new(seed);
            let mut rec = FxRecorder(Vec::new());
            update_world_underground_tile_ts(
                &mut w,
                100,
                200,
                3,
                true,
                true,
                false,
                true,
                &mut rng,
                None,
                Some(&mut rec as &mut dyn GrowthSink),
                &players,
            );
            let grew = w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 5);
            if grew {
                assert_eq!(
                    rec.0,
                    vec![(100, 199)],
                    "seed {seed}: the kind-70 tree grow queues TreeGrowFXCheck(i, j - 1)"
                );
                hit = Some(seed);
                break;
            }
            assert!(rec.0.is_empty(), "seed {seed}: no FX without a grown tree");
        }
        let seed = hit.expect("some seed grows the underground mushroom-grass tree");
        // The same seed with no player: the tree still grows, the FX is absent.
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(seed);
        let mut rec2 = FxRecorder(Vec::new());
        update_world_underground_tile_ts(
            &mut w2,
            100,
            200,
            3,
            true,
            true,
            false,
            true,
            &mut rng2,
            None,
            Some(&mut rec2 as &mut dyn GrowthSink),
            &[],
        );
        assert!(
            w2.tile(100, 199).is_some_and(|t| t.active() && t.kind == 5),
            "the tree grows without a player in LOS"
        );
        assert!(rec2.0.is_empty(), "no FX without PlayerLOS");
    }

    /// A05-0014 — the surface mushroom-grass arm (`WorldGen.cs:75561-75581`)
    /// caller-side re-frames every mud cell it turned into mushroom grass
    /// (the SECOND `SquareTileFrame`, after the one inside `SpreadGrass`) on
    /// the active genRand stream and latches the host
    /// `SendTileSquare(-1, i, j, 3)` broadcast (3×3, origin `(i - 1, j - 1)`).
    #[test]
    fn a05_0014_mushroom_conversion_reframes_and_broadcasts() {
        struct SquareRecorder(Vec<(i32, i32, i32, i32)>);
        impl GrowthSink for SquareRecorder {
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
        let build = || {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 100.0;
            // The growth cell (100, 100), an active mushroom grass above it
            // (100, 99 — skips the plant-71 roll) and the mud cell (101, 100).
            for &(x, y, kind) in &[(100, 100, 70u16), (100, 99, 70), (101, 100, 59)] {
                let idx = w.index(x, y);
                w.tiles[idx] = crate::tile::Tile {
                    kind,
                    ..Default::default()
                };
                w.tiles[idx].flags |= FLAG_ACTIVE;
            }
            w
        };
        let (gx, gy) = (100, 100);
        let (cx, cy) = (101, 100);
        // A seed whose first draw (the `Next(300)` tree roll) misses.
        let seed = (1..500i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                p.next_max(300) != 0
            })
            .expect("a seed with a missed tree roll");
        let mut w = build();
        let color = grass::block_color_at(&w, gx, gy);
        let mut rng = UnifiedRandom::new(seed);
        let mut rec = SquareRecorder(Vec::new());
        overworld_mushroom_growth(
            &mut w,
            gx,
            gy,
            gx - 1,
            gx + 2,
            gy - 1,
            gy + 2,
            &mut rng,
            Some(&mut rec as &mut dyn GrowthSink),
            &[],
        );
        assert_eq!(
            w.tile(cx, cy).map(|t| t.kind),
            Some(70),
            "mud 59 converted to mushroom grass 70"
        );
        // C# order: SpreadGrass (internal frame + its own `SendTileSquare(-1,
        // cx, cy, 3)` at `:76062`, A05-0099) -> caller's extra
        // `SquareTileFrame(101, 100)` -> `flag11` broadcast.
        let mut rng_expected = UnifiedRandom::new(seed);
        let _ = rng_expected.next_max(300);
        let mut w_expected = build();
        grass::spread_grass_colored(
            &mut w_expected,
            cx,
            cy,
            59,
            70,
            color,
            &mut rng_expected,
            None,
        );
        decorations::square_tile_frame_runtime(&mut w_expected, cx, cy, true, &mut rng_expected, None);
        assert_eq!(
            rng, rng_expected,
            "the caller-side SquareTileFrame draws from the active genRand stream"
        );
        assert_eq!(
            rec.0,
            vec![(cx - 1, cy - 1, 3, 3), (gx - 1, gy - 1, 3, 3)],
            "SpreadGrass's own 3x3 relay (:76062) then flag11's broadcast (:75580)"
        );
    }

    /// A05-0095 — over mushroom grass 70 with water above (`min_j >
    /// worldSurface`), `PlaceCatTail` lands the 519 on the SAME `(i, min_j)`
    /// cell. C# still runs `PlaceTile`'s active tail `SquareTileFrame(i,
    /// min_j)` (`:60858`) and the caller's `CopyPaintAndCoating` (`:75545`):
    /// the second `SquareTileFrame` runs `CheckCatTail` again, drawing a
    /// second `Next(4)` when the water at `(i, min_j)` is below 127
    /// (`:59444`).
    #[test]
    fn a05_0095_mushroom_cattail_same_cell_runs_tail_frame() {
        let build = || {
            let mut w = world();
            w.world_surface = 50.0;
            // Growth cell (100, 100): mushroom grass 70, painted + Glow + Echo.
            let g = w.index(100, 100);
            w.tiles[g] = Tile {
                kind: 70,
                ..Default::default()
            };
            w.tiles[g].flags |= FLAG_ACTIVE;
            w.tiles[g].set_paint(5);
            w.tiles[g].flags |= FLAG_FULLBRIGHT;
            w.set_invisible_block(100, 100, true);
            // Shallow water column above: (100, 99) = 100, (100, 98) = 255,
            // (100, 97) dry. The topmost liquid cell is (100, 98) and the
            // ground 70 at (100, 100) is two below -> PlaceCatTail writes the
            // 519 at (100, 99) = min_j.
            w.tile_mut(100, 99).unwrap().liquid = 100;
            w.tile_mut(100, 98).unwrap().liquid = 255;
            w
        };
        let seed = (1..200_000i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                p.next_max(10) == 0
                    && p.next_max(4) != 0
                    && p.next_max(4) != 0
                    && p.next_max(300) != 0
            })
            .expect("a seed with Next(10)=0 and two surviving CheckCatTail Next(4)");
        let mut w = build();
        let mut rng = UnifiedRandom::new(seed);
        overworld_mushroom_growth(&mut w, 100, 100, 99, 102, 99, 102, &mut rng, None, &[]);
        let t = w.tile(100, 99).copied().expect("in world");
        assert!(
            t.active() && t.kind == 519,
            "the cattail takes the same cell (got kind {})",
            t.kind
        );
        assert_eq!(
            t.paint(),
            5,
            "CopyPaintAndCoating(Main.tile[i, j]) copies the grass paint onto the 519"
        );
        assert!(t.fullbright_block(), "Glow rides the copy");
        assert!(w.invisible_block(100, 99), "Echo rides the copy");
        // C# draw order: Next(10), PlaceCatTail's own SquareTileFrame
        // CheckCatTail Next(4), the PlaceTile tail SquareTileFrame CheckCatTail
        // Next(4), then the tree roll Next(300).
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_max(10), 0);
        assert_ne!(witness.next_max(4), 0);
        assert_ne!(witness.next_max(4), 0);
        assert_ne!(witness.next_max(300), 0);
        assert_eq!(
            rng, witness,
            "A05-0095: the tail SquareTileFrame draws its CheckCatTail Next(4)"
        );
    }

    /// A05-0096 — a flower 3 grown above a planter box (78/380/579) runs
    /// `PlaceTile`'s active tail `SquareTileFrame(i, num3)` (`:60858`) and the
    /// host `SendTileSquare(-1, i, num3)` (`:73154-73157`).
    #[test]
    fn a05_0096_pot_flower_runs_tail_frame_and_tile_square_relay() {
        struct SquareRecorder(Vec<(i32, i32, i32, i32)>);
        impl GrowthSink for SquareRecorder {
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
        let build = || {
            let mut w = world();
            w.world_surface = 250.0;
            put(&mut w, 100, 201, 1, 0); // solid support under the planter box
            put(&mut w, 100, 200, 78, 0); // planter box
            w
        };
        let seed = (0..200_000i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                p.next_max(3000) != 0 && p.next_max(2) == 0
            })
            .expect("a seed with a missed dye roll and a hit Next(2)");
        let mut w = build();
        let mut rng = UnifiedRandom::new(seed);
        let mut rec = SquareRecorder(Vec::new());
        update_world_overground_tile_ts_players(
            &mut w,
            100,
            200,
            true,
            false,
            0.0,
            0.0,
            true,
            true,
            &mut rng,
            None,
            Some(&mut rec as &mut dyn GrowthSink),
            &[],
            0,
        );
        assert!(
            w.tile(100, 199)
                .is_some_and(|t| t.active() && t.kind == 3),
            "the planter arm placed the flower 3 above the pot"
        );
        assert_eq!(
            rec.0,
            vec![(100, 199, 1, 1)],
            "A05-0096: host SendTileSquare(-1, i, num3) after the tail SquareTileFrame"
        );
    }

    /// A05-0097 (324) — `PlaceTile(324)` runs the arm's own `SquareTileFrame`
    /// (`:60736`) AND the common tail `SquareTileFrame` (`:60858`). A 519
    /// neighbour with shallow water in the 3x3 ring makes each pass draw a
    /// `CheckCatTail` `Next(4)` (`:59444`), so the tail pass is observable.
    #[test]
    fn a05_0097_shell_324_runs_second_square_frame_tail() {
        let build = || {
            let mut w = world();
            w.world_surface = 100.0;
            put(&mut w, 100, 101, 53, 0); // sand under the seashell
            put(&mut w, 99, 101, 53, 0); // sand ground for the 519 neighbour
            let ni = w.index(99, 100);
            w.tiles[ni] = Tile {
                kind: 519,
                frame_x: 0,
                frame_y: 18,
                ..Default::default()
            };
            w.tiles[ni].flags |= FLAG_ACTIVE;
            w.tiles[ni].liquid = 100;
            // Boot statics: `Main.tileFrameImportant[519/324/485]` are true
            // (`Main.cs:7655`/`:9993`/`:7678`); the Check* dispatch reads the
            // per-world mirror (`edit/kill.rs`).
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[519] = true;
            w.frame_important[324] = true;
            w.frame_important[485] = true;
            w
        };
        let seed = (0..200_000i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                if p.next_max(3000) != 0 {
                    return false;
                }
                let _ = p.next_range(2, 5);
                let _ = p.next_range(8, 11);
                let _ = p.next_max(2);
                let _ = p.next_range(0, 2);
                let _ = p.next_max(10);
                let _ = p.next_max(10);
                let _ = p.next_max(50);
                let _ = p.next_max(3);
                p.next_max(4) != 0 && p.next_max(4) != 0
            })
            .expect("a seed where both ring 519 CheckCatTail rolls survive");
        let mut w = build();
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            grow_shell_pile(&mut w, 100, 100, 0.0, 0.0, false, &mut rng),
            "the beach cell grows the 324"
        );
        assert!(
            w.tile(100, 100).is_some_and(|t| t.active() && t.kind == 324),
            "the seashell 324 took the cell"
        );
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_max(3000), 0);
        let _ = witness.next_range(2, 5);
        let _ = witness.next_range(8, 11);
        let _ = witness.next_max(2);
        let _ = witness.next_range(0, 2);
        let _ = witness.next_max(10);
        let _ = witness.next_max(10);
        let _ = witness.next_max(50);
        let _ = witness.next_max(3);
        assert_ne!(witness.next_max(4), 0);
        assert_ne!(witness.next_max(4), 0);
        assert_eq!(
            rng, witness,
            "A05-0097: the common PlaceTile tail SquareTileFrame runs a second CheckCatTail pass"
        );
    }

    /// A05-0097 (485) — `PlaceObject(485)` runs its own `SquareTileFrame`
    /// (`:51967`) AND `PlaceTile`'s common tail runs a second one (`:60858`).
    /// A 519 neighbour with shallow water in the 3x3 ring draws one
    /// `CheckCatTail` `Next(4)` (`:59444`) from the tail pass; without the
    /// tail pass the stream stops after `CanPlace`'s `Next(4)`.
    #[test]
    fn a05_0097_sandstone_485_runs_second_square_frame_tail() {
        let build = || {
            let mut w = World::new("t".into(), 200, 200);
            w.world_surface = 100.0;
            put(&mut w, 100, 100, 396, 0);
            put(&mut w, 101, 100, 396, 0);
            put(&mut w, 99, 100, 53, 0); // sand ground for the 519 neighbour
            let ni = w.index(99, 99);
            w.tiles[ni] = Tile {
                kind: 519,
                frame_x: 0,
                frame_y: 18,
                ..Default::default()
            };
            w.tiles[ni].flags |= FLAG_ACTIVE;
            w.tiles[ni].liquid = 100;
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[519] = true;
            w.frame_important[324] = true;
            w.frame_important[485] = true;
            w
        };
        let seed = (0..200_000i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                let _ = p.next_max(4);
                if p.next_max(100) == 0 {
                    return false;
                }
                let _ = p.next_max(4);
                p.next_max(4) != 0
            })
            .expect("a seed that keeps 485 and survives the ring CheckCatTail");
        let mut w = build();
        let mut rng = UnifiedRandom::new(seed);
        grow_sandstone_485_arm(&mut w, 100, 100, &mut rng);
        assert!(
            w.tile(100, 99).is_some_and(|t| t.active() && t.kind == 485),
            "the 485 landed on (100, 99)"
        );
        let mut witness = UnifiedRandom::new(seed);
        let _ = witness.next_max(4);
        assert_ne!(witness.next_max(100), 0);
        let _ = witness.next_max(4);
        assert_ne!(witness.next_max(4), 0);
        assert_eq!(
            rng, witness,
            "A05-0097: the 485 tail SquareTileFrame runs CheckCatTail on the ring 519"
        );
    }

    /// A05-0173 — `PlaceTile(i, minJ, 71)`'s prologue `Clear(Tile | TilePaint
    /// | Slope)` (`:60070-60073`) runs on the inactive target BEFORE the 71
    /// below-gate (`:60250`): a refused placement still wipes the stale
    /// kind/frames/paint/Glow/Echo/slope/half-brick (wall and liquid survive).
    #[test]
    fn a05_0173_mushroom_71_refused_placement_still_clears_target() {
        let build = || {
            let mut w = world();
            w.world_surface = 50.0;
            // Growth cell (100, 100): mushroom grass 70 with a slope -> the
            // 71 below-gate (`slope() == 0`) refuses.
            let g = w.index(100, 100);
            w.tiles[g] = Tile {
                kind: 70,
                ..Default::default()
            };
            w.tiles[g].flags |= FLAG_ACTIVE;
            w.tiles[g].set_slope(1);
            // Target (100, 99): inactive with stale tile/paint/coating/slope.
            let ti = w.index(100, 99);
            w.tiles[ti] = Tile {
                kind: 5,
                frame_x: 7,
                frame_y: 9,
                ..Default::default()
            };
            w.tiles[ti].set_paint(3);
            w.tiles[ti].set_slope(2);
            w.tiles[ti].flags |= FLAG_FULLBRIGHT | FLAG_HALF_BRICK;
            w.set_invisible_block(100, 99, true);
            w
        };
        let seed = (1..50_000i32)
            .find(|&s| {
                let mut p = UnifiedRandom::new(s);
                p.next_max(10) == 0 && p.next_max(300) != 0
            })
            .expect("a seed with Next(10)=0 and a missed tree roll");
        let mut w = build();
        let mut rng = UnifiedRandom::new(seed);
        overworld_mushroom_growth(&mut w, 100, 100, 99, 102, 99, 102, &mut rng, None, &[]);
        let t = w.tile(100, 99).copied().expect("in world");
        assert!(!t.active(), "the refused 71 leaves the cell inactive");
        assert_eq!(t.kind, 0, "Clear(Tile) zeroes the stale kind");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "Clear(Tile) zeroes the frames");
        assert_eq!(t.paint(), 0, "Clear(TilePaint) clears the paint");
        assert_eq!(t.slope(), 0, "Clear(Slope) clears the slope");
        assert!(!t.half_brick(), "Clear(Slope) clears the half-brick");
        assert!(!t.fullbright_block(), "Clear(TilePaint) clears Glow");
        assert!(!w.invisible_block(100, 99), "Clear(TilePaint) clears Echo");
    }

    /// A05-0174 — the surface mushroom-grass arm (`WorldGen.cs:75552-75559`)
    /// runs `TreeGrowFXCheck(i, j - 1)` into the growth sink when the tree
    /// grows and `PlayerLOS(i, j)` holds; without LOS the tree still grows.
    #[test]
    fn a05_0174_overworld_mushroom_tree_fx_reaches_sink() {
        struct FxRecorder(Vec<(i32, i32)>);
        impl GrowthSink for FxRecorder {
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
            fn tree_grow_fx(
                &mut self,
                _world: &mut World,
                _rng: &mut UnifiedRandom,
                x: i32,
                y: i32,
            ) {
                self.0.push((x, y));
            }
        }
        let build = || {
            let mut w = world();
            w.world_surface = 50.0;
            for dx in -2i32..=2 {
                put(&mut w, 100 + dx, 100, 70, 0);
            }
            w
        };
        // A player standing on the mushroom grass: `player_los(100, 100)` holds.
        let players = [(true, 1600.0f32, 1600.0f32, 32.0f32, 48.0f32)];
        let mut hit: Option<i32> = None;
        for seed in 1i32..50_000 {
            let mut w = build();
            let mut rng = UnifiedRandom::new(seed);
            let mut rec = FxRecorder(Vec::new());
            overworld_mushroom_growth(
                &mut w,
                100,
                100,
                99,
                102,
                99,
                102,
                &mut rng,
                Some(&mut rec as &mut dyn GrowthSink),
                &players,
            );
            let grew = w.tile(100, 99).is_some_and(|t| t.active() && t.kind == 5);
            if grew {
                assert_eq!(
                    rec.0,
                    vec![(100, 99)],
                    "seed {seed}: the kind-70 tree grow queues TreeGrowFXCheck(i, j - 1)"
                );
                hit = Some(seed);
                break;
            }
            assert!(rec.0.is_empty(), "seed {seed}: no FX without a grown tree");
        }
        let seed = hit.expect("some seed grows the surface mushroom-grass tree");
        // The same seed with no player: the tree still grows, the FX is absent.
        let mut w2 = build();
        let mut rng2 = UnifiedRandom::new(seed);
        let mut rec2 = FxRecorder(Vec::new());
        overworld_mushroom_growth(
            &mut w2,
            100,
            100,
            99,
            102,
            99,
            102,
            &mut rng2,
            Some(&mut rec2 as &mut dyn GrowthSink),
            &[],
        );
        assert!(
            w2.tile(100, 99).is_some_and(|t| t.active() && t.kind == 5),
            "the tree grows without a player in LOS"
        );
        assert!(rec2.0.is_empty(), "no FX without PlayerLOS");
    }
}

/// `WorldGen.UpdateWorld_UndergroundTile` (`WorldGen.cs:74034-75100`): the
/// underground growth dispatcher — the clamps, the alch/hard-mode arms, the
/// grass growth (underground) + the spike arms, the moss arm (no `NextDouble`
/// gate), the lily conversion, the five vine families and, behind
/// `allowed_to_spread`, the wall arms.
///
/// Parked (documented in ANALYSIS): the net sides and the C#'s dual
/// `genRand`/`Main.rand` streams (the port's per-consumer stream carries every
/// draw). The jungle-vine 444 arm (`:74323-74395`,
/// [`grow_jungle_vines_444`]) and the sandstone 396 arm (`:74396-74477`,
/// [`grow_sandstone_485_arm`]) ARE ported behind the `genRand.Next(80)` draw
/// and the `!PlayerLOS` gate (`players`; `&[]` = the historical no-LOS
/// default). `TrySpawningTownNPC` rides the [`TownSpawnWalker`] seam (`_ts`
/// variant, W4-d119 escalation 1). The 655 life-fruit kill (`:74060-74067`)
/// rides the `life_fruit_alive` (`NPC.AnyNPCs(262)`) and `kills` seams of the
/// `_ts` entry; the standalone wrapper passes `life_fruit_alive = false` (no
/// Plantera alive — tr-core owns no NPC store), matching `!NPC.AnyNPCs(262)`.
pub fn update_world_underground_tile(
    world: &mut World,
    i: i32,
    j: i32,
    wall_dist: i32,
    allowed_to_spread: bool,
    day_time: bool,
    raining: bool,
    rng: &mut UnifiedRandom,
) {
    update_world_underground_tile_ts(
        world, i, j, wall_dist, allowed_to_spread, day_time, raining, false, rng, None, None, &[],
    )
}

/// [`update_world_underground_tile`] with the `TrySpawningTownNPC` walker seam
/// (W4-d119 escalation 1). `None` keeps the pure world walk.
/// `life_fruit_alive` is `NPC.AnyNPCs(262)` — the 655 Plantera-thorns kill gate
/// (`WorldGen.cs:74060`) — and `kills` is the growth-kill loot queue (the C#
/// `KillTile(i, j)` runs inline; `None` discards the record like the other
/// standalone wrappers). `players` is the `PlayerLOS` roster
/// `(active, x, y, width, height)` (`tree::player_los`); `&[]` keeps the
/// historical no-LOS default.
#[allow(clippy::too_many_arguments)]
pub fn update_world_underground_tile_ts(
    world: &mut World,
    i: i32,
    j: i32,
    wall_dist: i32,
    allowed_to_spread: bool,
    day_time: bool,
    raining: bool,
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    ts: Option<&mut TownSpawnWalker<'_>>,
    kills: Option<&mut dyn GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
) {
    update_world_underground_tile_ts_net(
        world, i, j, wall_dist, allowed_to_spread, day_time, raining, life_fruit_alive,
        rng, ts, kills, players, 0,
    );
}

/// [`update_world_underground_tile_ts`] with `Main.netMode` threaded for the
/// runtime sapling arms' `netMode == 1` refusal (`WorldGen.cs:73619-73622`).
#[allow(clippy::too_many_arguments)]
pub fn update_world_underground_tile_ts_net(
    world: &mut World,
    i: i32,
    j: i32,
    wall_dist: i32,
    allowed_to_spread: bool,
    day_time: bool,
    raining: bool,
    life_fruit_alive: bool,
    rng: &mut UnifiedRandom,
    mut ts: Option<&mut TownSpawnWalker<'_>>,
    mut kills: Option<&mut dyn GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
    net_mode: u8,
) {
    // The clamped box (`WorldGen.cs:74036-74055`).
    let min_i = (i - 1).max(10);
    let max_i = (i + 2).min(world.width - 10);
    let min_j = (j - 1).max(10);
    let max_j = (j + 2).min(world.height - 10);
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    let kind = tile.kind;
    // `:74060-74067`: `if (Main.tile[i, j].type == 655 && !NPC.AnyNPCs(262)) { KillTile(i, j); ... }`
    // — the Plantera-thorns kill (default drops, queued like every other
    // growth kill). The cell is re-read afterwards, like the C# reads the live
    // `tileAlch`/`nactive()` below.
    if kind == 655 && !life_fruit_alive {
        if let Some(kill) = crate::edit::kill_tile(world, i, j, false, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    }
    let Some(tile) = world.tile(i, j) else {
        return;
    };
    let (kind, active, actuated) = (tile.kind, tile.active(), tile.inactive());
    // `:74068-74071`: the alch arm is the if-chain head; it does NOT consume
    // the pick — the C# then runs the wall arms for every path (C2-6).
    if TILE_ALCH.contains(&kind) {
        // The drowned-herb `KillTile` record goes into the growth-kill sink
        // (C# `KillTile(x, y)` drops with `noItem = false`).
        if let Some(kill) = grow_alch(world, i, j, day_time, raining, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    } else if !active {
        // The `else` arm (`:74622-74628`): the web, then the town-NPC gate.
        // The C# runs ONLY these two here — it never calls `hardUpdateWorld` on
        // an inactive cell (that call belongs to the `nactive` branch), so the
        // old extra call consumed the hard mode draws on every air pick (F2).
        // The dye/seaweed/444/396 arms belong to the `nactive` branch below;
        // this inactive/actuated `else` arm runs only the web and town-NPC walk.
        if world.tile(i, j).is_some_and(|t| t.wall == 62 && t.liquid == 0) {
            grow_web(world, i, j, rng, reborrow_sink(&mut kills));
        }
        try_spawning_town_npc_inline(
            world,
            i,
            j,
            ts.as_deref_mut(),
            reborrow_sink(&mut kills),
            rng,
        );
    } else if actuated {
        // `:74072`'s `nactive()` gate: an ACTUATED tile skips the growth
        // chain — the else arm (`:74622-74629`) runs the web AND the town-NPC
        // walker (C2-17: the C# calls it for every non-nactive pick).
        if world.tile(i, j).is_some_and(|t| t.wall == 62 && t.liquid == 0) {
            grow_web(world, i, j, rng, reborrow_sink(&mut kills));
        }
        try_spawning_town_npc_inline(
            world,
            i,
            j,
            ts.as_deref_mut(),
            reborrow_sink(&mut kills),
            rng,
        );
    } else {
        underground_nactive_arms(
            world,
            i,
            j,
            allowed_to_spread,
            kind,
            min_i,
            max_i,
            min_j,
            max_j,
            rng,
            players,
            net_mode,
            reborrow_sink(&mut kills),
        );
        // `:74602-74620` — the no-surface dungeon-origin recovery (B10).
        // `!Main.isThereAWorldSurface` = `worldSurface <= 50` (Main.cs:2788).
        if world.world_surface <= 50.0 && (j as f64) < world.rock_layer {
            try_discover_dungeon_origin(world, i, j);
        }
    }
    // C2-6 / `:74630-74634`: the infection wall arms sit OUTSIDE the whole
    // alch/nactive if-else and run for EVERY pick (alch, air, actuated and
    // active alike). `SpreadGrassWalls` gates on the pick cell's own wall, so
    // an AIR cell with an ebonstone/pearlstone wall spreads.
    if allowed_to_spread {
        spread_grass_walls(world, wall_dist, i, j, rng, reborrow_sink(&mut kills));
        spread_desert_walls(world, wall_dist, i, j, rng, reborrow_sink(&mut kills));
    }
    // `:74651`: the post-wall vine chain is `nactive`-only. Re-read the
    // cell (an alch grow or a web write may have changed it).
    if !world.tile(i, j).is_some_and(|t| t.active() && !t.inactive()) {
        return;
    }
    crate::vine_growth::grow_underground_post_wall_vines(world, i, j, rng);
}

/// `UpdateWorld_UndergroundTile`'s `nactive()` body (`:74072-74621`): the
/// dye head, the cattail/seaweed arms, the grass family + spikes, the lily
/// conversion, the vine families and the sapling arms. Split out of the
/// dispatcher so the alch/inactive/actuated paths reach the wall arms
/// (W4-g42 GROWTH FINAL) without duplicating the chain.
fn underground_nactive_arms(
    world: &mut World,
    i: i32,
    j: i32,
    allowed_to_spread: bool,
    kind: u16,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    rng: &mut UnifiedRandom,
    players: &[(bool, f32, f32, f32, f32)],
    net_mode: u8,
    mut kills: Option<&mut dyn GrowthSink>,
) {
    // `:74072-74074`: the hard-mode infection arm on every ACTIVE pick (the
    // `hardModeWorldUpdates` gate inside reads the `:71501` derivation).
    crate::spread::hard_update_world_gated(
        world,
        i,
        j,
        hard_mode_world_updates(world),
        world.downed_plant_boss,
        allowed_to_spread,
        rng,
    );
    // `:74075-74082`: the dye-plant head — `Main.rand.Next(2500)` on every
    // `nactive` pick, the exotic arm at `Next(10000)` in hardmode.
    if rng.next_max(2500) == 0 {
        plant_dye_sink(world, i, j, false, rng, reborrow_sink(&mut kills));
    } else if world.hard_mode && rng.next_max(10000) == 0 {
        plant_dye_sink(world, i, j, true, rng, reborrow_sink(&mut kills));
    }
    // `:74083`: the C# reads `Main.tile[i, j].type` LIVE before every arm —
    // `hardUpdateWorld` (whose +-3 picks include (0,0)) and `plantDye` can
    // Convert the picked cell itself (c28156/c28158). The overground twin does
    // the same (c3037).
    let mut kind = world.tile(i, j).map(|t| t.kind).unwrap_or(kind);
    // `:74083-74091`: the cattail arm — the validity sweep, then (on
    // `genRand.Next(2) == 0`, the cell still live) one growth step and a
    // second validity sweep. The sweep's `KillTile(x, i)` records ride the
    // caller's queue (`:59483`).
    if kind == 519 {
        check_cat_tail(world, i, j, rng, reborrow_sink(&mut kills));
        if world.tile(i, j).is_some_and(|t| t.active()) && rng.next_max(2) == 0 {
            grow_cat_tail(world, i, j, rng, reborrow_sink(&mut kills));
            check_cat_tail(world, i, j, rng, reborrow_sink(&mut kills));
        }
    }
    // `:74092-74098`: live re-read before the seaweed arms (the 519 sweep may
    // have killed/changed the cell). A 549 sweeps (and grows) every pick,
    // a 53 sand cell with a flat top and a free cell above rolls `Next(20)`.
    // The C#'s `else if` keeps the sand roll out of the 549 path and the
    // `&&` chain draws only after the tile gates pass.
    kind = world.tile(i, j).map(|t| t.kind).unwrap_or(kind);
    if kind == 549 {
        grow_check_seaweed(world, i, j, rng, reborrow_sink(&mut kills));
    } else if kind == 53
        && world.tile(i, j).is_some_and(|t| !t.top_slope() && !t.half_brick())
        && !world.tile(i, j - 1).is_some_and(|t| t.active())
        && rng.next_max(20) == 0
    {
        grow_check_seaweed(world, i, j, rng, reborrow_sink(&mut kills));
    }
    // The moss arm (`:74519-74576`): the `else if (tileMoss || tileMossBrick)`
    // branch — NO `NextDouble` gate (unlike the overground twin), the box
    // conversion + the 184 spray. The C# does NOT return here (the wall arms
    // `:74630` run after the chain), so the port falls through too; the moss
    // kinds match none of the later return-guards (the grass family, the lily,
    // the vine arm). The 444/396 arms follow the spread chain below.
    kind = world.tile(i, j).map(|t| t.kind).unwrap_or(kind);
    if crate::tiledata::TILE_MOSS.has(kind) || crate::tiledata::SET_TILE_MOSS_BRICK.has(kind) {
        grow_moss_arm_underground(world, i, j, min_i, max_i, min_j, max_j, rng, reborrow_sink(&mut kills));
    }
    // The grass family + the spikes (`:74100-74115`). The C# `else if`
    // chain does NOT return — the walk continues to the sapling arms
    // (`:74577-74601`) and the wall arms (`:74630-74634`) below (W4-g42
    // dispatcher follow-up D4: the old `return` here skipped them).
    kind = world.tile(i, j).map(|t| t.kind).unwrap_or(kind);
    if SPREAD_UNDERGROUND.contains(&kind) {
        // c28168/c28171: the kind-70 mushroom-grass arm (`WorldGen.cs:75334-
        // 75337`) evaluates `PlayerLOS(i, j)` on the REAL roster and queues
        // `TreeGrowFXCheck(i, j - 1)` into the caller-owned growth sink — the
        // old `GrowthFxCtx::default()` / throwaway `Vec::new()` dropped it.
        let mut grass_fx: Vec<(i32, i32)> = Vec::new();
        update_world_grass_growth(
            world,
            i,
            j,
            min_i,
            max_i,
            min_j,
            max_j,
            allowed_to_spread,
            rng,
            &GrowthFxCtx { players },
            &mut grass_fx,
            reborrow_sink(&mut kills),
        );
        if let Some(sink) = reborrow_sink(&mut kills) {
            for (fx_x, fx_y) in grass_fx {
                sink.tree_grow_fx(world, rng, fx_x, fx_y);
            }
        }
        // `:74103`: the C# re-reads `Main.tile[i, j].type` into `type` AFTER
        // `UpdateWorld_GrassGrowth` (it can replace the picked cell) and rolls
        // the 32/352 spike on that live value (c28156).
        let after = world.tile(i, j).map(|t| t.kind).unwrap_or(kind);
        if matches!(after, 32 | 352) && rng.next_max(3) == 0 {
            if after == 32 {
                grow_spike(world, i, j, 32, 23, rng);
            } else {
                grow_spike(world, i, j, 352, 199, rng);
            }
        }
    } else if kind == 61 && rng.next_max(3) == 0 {
        // The lily → 74 conversion (`:74116-74130`) - an else-if arm, no
        // return (the C# walks on to the wall arms).
        if world.tile(i, j + 1).map(|t| t.kind).unwrap_or(0) != 226 {
            let frame_x = world.tile(i, j).map(|t| t.frame_x).unwrap_or(0);
            if frame_x < 144 {
                if rng.next_max(4) == 0 {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.frame_x = (162 + rng.next_range(0, 8) * 18) as i16;
                    }
                }
                if let Some(t) = world.tile_mut(i, j) {
                    t.kind = 74;
                }
            }
        }
    } else if matches!(kind, 60 | 62 | 633 | 638 | 70 | 528 | 661 | 636 | 662 | 205) {
        // The five vine families (`:74131-74322`) — the port's one-fn arm (an
        // else-if arm; the 60/70/633/661/662 grasses never reach it, the
        // grass arm above took them). The jungle-thorn kind-69 arm (`:74480`)
        // runs after the chain (it is disjoint from every arm kind).
        let gate = grow_vine_arm(world, i, j, rng);
        // `:74323` — the SAME else-if chain's next stage:
        // `else if ((type == 60 || type == 62) && genRand.Next(80) == 0 &&
        // !PlayerLOS(i, j))`. The draw runs for EVERY 60/62 pick whose 1/5 +
        // GrowMoreVines condition failed, and a hit writes the 2×2 jungle
        // vine body 444 (`A03-V2-2`/`A03-GR2-1`; the stream was missing this
        // draw, desynchronising every later genRand reader). The `Next(80)`
        // precedes the `!PlayerLOS` read (C# `&&` short-circuit, c3036).
        if !gate
            && matches!(kind, 60 | 62)
            && rng.next_max(80) == 0
            && !crate::tree::player_los(i, j, players)
        {
            grow_jungle_vines_444(world, i, j, rng, reborrow_sink(&mut kills));
        }
    } else if kind == 396
        && rng.next_max(80) == 0
        && !crate::tree::player_los(i, j, players)
    {
        // `:74396` — the sandstone 396 arm in the same else-if chain: the
        // `Next(80)` draw happens for EVERY 396 pick (the old parked arm
        // skipped it and drifted the genRand stream, c3044); a hit outside a
        // player's line of sight runs the 485/751 placement body.
        grow_sandstone_485_arm(world, i, j, rng);
    }
    // The five vine families (`:74131-74322`) — the port's one-fn arm. C2-2:
    // the PRE-wall arm runs at most ONCE per pick (the duplicate
    // unconditional call the audit found is deleted; the post-wall second
    // chain `:74635-74768` is its own pass in the dispatcher,
    // `vine_growth::grow_underground_post_wall_vines`). The 396 arm
    // (`:74396-74477`) is the `else if` above.
    // W4-g83 (contract §3): the jungle-thorn arm (`:74478-74481`) — a 69
    // tile runs `GrowSpike(69, 60)` with NO roll, right after the vine
    // families and BEFORE the wall block. Faithful despite the C# `else if`:
    // 69 is disjoint from every earlier arm's kind set and the fn self-gates
    // on `kind == 69`. Same caller stream (UpdateWorldGen).
    crate::vine_growth::grow_underground_jungle_thorn(world, i, j, rng);
    // The tight ice/snow plants (`:74482-74518`) — the UNDERGROUND twin of
    // the overground 147 arm (`:73105-73140`). C# quote:
    // `else if (type == 147 || 161 || 163 || 164 || 200) { if (Main.rand.Next(10)
    // == 0 && !tile[i,j+1].active() && !tile[i,j+2].active()) { count 165 over
    // i-3..i+3 × j..j+3; if (num29 < 2) { PlaceTight(i, j+1); SquareTileFrame(i, j+1); } } }`.
    // The C# `else if` chain means no earlier family kind reaches it (the
    // kinds are disjoint from every preceding arm); a flat guard is exact.
    if matches!(kind, 147 | 161 | 163 | 164 | 200)
        && rng.next_max(10) == 0
        && !world.tile(i, j + 1).is_some_and(|t| t.active())
        && !world.tile(i, j + 2).is_some_and(|t| t.active())
    {
        let mut num15 = 0;
        for x in (i - 3)..(i + 4) {
            for row in [j, j + 1, j + 2, j + 3] {
                if world
                    .tile(x, row)
                    .is_some_and(|t| t.active() && t.kind == 165)
                {
                    num15 += 1;
                }
            }
        }
        if num15 < 2 {
            crate::worldgen::place_tight(world, rng, i, j + 1, false);
            crate::edit::square_tile_frame_default(world, i, j + 1, rng);
        }
    }
    // The underground sapling arms (`:74577-74601`): the 20/590/595/615
    // saplings at `Next(5)`, `AttemptToGrowTreeFromSapling(underground:
    // true)` — the gem sapling 590's runtime growth the port lacked
    // (W4-g42 dispatcher follow-up D5). The C# arms are else-ifs of the
    // big chain; none of these kinds is a grass/vine/lily/thorn, so the
    // flat kind tests are observation-equivalent. The FX entry runs the
    // `flag && PlayerLOS(x, y)` -> `TreeGrowFXCheck(x, y)` tail
    // (`WorldGen.cs:73661-73664`) through the growth sink.
    if matches!(kind, 20 | 590 | 595 | 615) && rng.next_max(5) == 0 {
        let mut sapling_fx: Vec<(i32, i32)> = Vec::new();
        let _ = trees::attempt_grow_tree_from_sapling_fx(
            world, i, j, true, 0, false, net_mode, players, &mut sapling_fx, rng,
        );
        if let Some(sink) = reborrow_sink(&mut kills) {
            for (fx_x, fx_y) in sapling_fx {
                sink.tree_grow_fx(world, rng, fx_x, fx_y);
            }
        }
    }
}



