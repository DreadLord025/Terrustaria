//! The gen-time chest-stocking seam (S1-A-4): the vanilla stocks every world
//! chest **inline with its placement** — `WorldGen.AddBuriedChest`
//! (`WorldGen.cs:35871-37580`) rolls `genRand` at the call site, interleaved
//! with every other worldgen consumer, and the family flags (`flag2`/`flag3`/
//! `flag4`/`flag6`/`flag8`/`flag13`) are world-state probes at the anchor.
//!
//! The port's load-time re-roll (`tr-app`'s `chest_gen.rs` scan) moved here:
//! each chest placement site resolves the anchor's context (`context_at` —
//! the same positional probes the C# computes inside `AddBuriedChest`) and
//! the depth band, then hands a [`ChestSiteEvent`] to the stocking hook. The
//! hook itself lives in `tr-app` (it carries the loot tables and the prefix
//! engine — the app-side port of `AddBuriedChest`'s stocking block) and draws
//! through [`WorldGenRand`], the pass's own stream, so the chest draws
//! interleave with the placing pass's tile draws exactly as the C#'s
//! interleave with `genRand` (the pass-granularity stand-in — the port's
//! per-pass streams are the `WorldGenerator.cs:497` model, recorded in
//! ANALYSIS "World chest loot (S1-A-4)").
//!
//! The RNG-order contract (S1-A-10) entry for the chest loot: stream = the
//! placing pass's stream (`srng` for every chest-placing pass), draw order =
//! the site's own draws (jitter, main-item rolls) then the hook's row/prefix
//! draws, once per successful placement.

use crate::rng::Xorshift64;
use crate::world::World;

/// The anchor's family flags — the port of `AddBuriedChest`'s positional
/// dispatch (the `flag*` arms of `:36010-36205`), resolved by [`context_at`]'s
/// probes the way the C# computes them from the world state at `(i, k)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChestCtx {
    /// `flag4` — the jungle family (`chestStyle == 10`, `:36089`).
    pub jungle: bool,
    /// `flag6` — the living-tree family (wall 244 at the anchor,
    /// `:36135-36144`).
    pub living_tree: bool,
    /// The pyramid probe (walls 187/34 — the shape-level port's sandstone
    /// 187 and the faithful `Pyramid` chamber's sandstone-brick wall 34,
    /// W4-c33; the C#'s own `flag11` is the 848/857/934 main-item test
    /// `:36172-36175`, which the pre-set main carries). Note wall 187 also
    /// reads as `desert` — the C#'s `IsUndergroundDesert` (`:35774`) accepts
    /// 187 or 216, so both probes fire on the sandstone shell exactly as the
    /// two C# arms can.
    pub pyramid: bool,
    /// `flag3`'s underground-desert half — the C#'s `IsUndergroundDesert`
    /// probe (`WorldGen.cs:35774`) reads wall **187 or 216** (the hardened
    /// sand and the sandstone shells), not 216 alone.
    pub desert: bool,
    /// `GenVars.desertHiveHigh`/`desertHiveLow` (`WorldGen.cs:11147-11148`,
    /// narrowed by `UpdateDesertHiveBounds` `:10991-10997`) — the `flag20`
    /// hive-depth split (`:36041`). Read off the world the desert pass
    /// published them on (B7/F4).
    pub desert_hive_high: i32,
    pub desert_hive_low: i32,
    /// The mahogany probe (wall 63 — the C#'s 467-style-10 wall family).
    pub mahogany: bool,
    /// `flag2`'s tile-probe half — the ice floor tiles `:36064-36088` inside
    /// the C# depth window. The two RESOLVED style disjuncts of the same gate
    /// (`21:11` / `467:24`, which fire regardless of `num10`) are applied at
    /// the stocking site (`chest_gen::stock_chest`, B8) because they key on
    /// the site's chest style, not the world.
    pub ice: bool,
    /// The granite probe (walls 164/401).
    pub granite: bool,
    /// The idol probe (walls 464/241).
    pub idol: bool,
    /// The dungeon family (`Main.wallDungeon` at the anchor,
    /// `IsDungeon`'s probe).
    pub dungeon: bool,
    /// The sky probe (wall 73 the cloud disc / wall 82 the disc-wall house
    /// interior — the skyware house family, W4-g44's verbatim IslandHouse).
    /// W4-c33d: the stocking's flag12 is style/main based, this probe is a
    /// POSITIONAL read and gates no loot row.
    pub sky: bool,
    /// `flag13` — the water family (the underwater chest probe).
    pub water: bool,
}

impl ChestCtx {
    /// The port's merged wood family — the pre-existing approximation arms
    /// (the pottery and the 2198 rows) ran on one flag before the flag4 /
    /// flag6 split; they keep the combined gate so their behaviour is
    /// unchanged.
    pub fn wood_family(&self) -> bool {
        self.jungle || self.living_tree
    }
}

/// The anchor's depth band (`AddBuriedChest`'s four arms, `:36222`/`:36503`/
/// `:36803`/`:37162`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Surface,
    Mid,
    Deep,
    Deepest,
}

/// `AddBuriedChest`'s band pads: the surface arm's `worldSurface + 25` and
/// the deep arm's `maxTilesY - 250` margins (`:36222`'s `num7` gates).
pub const SURFACE_BAND_PAD: i32 = 25;
pub const DEEP_BAND_PAD: i32 = 250;

pub fn band_for(y: i32, world_surface: f64, rock_layer: f64, height: i32) -> Band {
    let num7 = y as f64;
    if num7 < world_surface + SURFACE_BAND_PAD as f64 {
        Band::Surface
    } else if num7 < rock_layer {
        Band::Mid
    } else if num7 < height as f64 - DEEP_BAND_PAD as f64 {
        Band::Deep
    } else {
        Band::Deepest
    }
}

/// The family flags at the anchor's FLOOR cell `(x, y)` (the C#'s
/// `(i, num7)` probes) — the port of `AddBuriedChest`'s world-state checks.
/// `y` is the floor row (`num7`), not the chest's top-left (which is
/// `num7 - 2`); the ice family reads the exact floor tile (A7-14).
pub fn context_at(world: &World, x: i32, y: i32) -> ChestCtx {
    let near = |wx: u16| {
        (-2..=2).any(|dx| {
            (-2..=0).any(|dy| {
                world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.active() && t.kind == wx)
            })
        })
    };
    let wall_near = |wx: u16| {
        (-2..=2).any(|dx| {
            (-2..=0).any(|dy| {
                world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.wall == wx)
            })
        })
    };
    let wall_near_where = |pred: &dyn Fn(u16) -> bool| {
        (-2..=2).any(|dx| {
            (-2..=0).any(|dy| {
                world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| pred(t.wall))
            })
        })
    };
    let dungeon_wall = |wx: u16| crate::scene::is_dungeon_wall(wx);
    ChestCtx {
        jungle: near(60),
        // `:36134-36150` (flag6): the exact anchor wall `Main.tile[i-1,
        // num7-1].wall == 244`.
        living_tree: world
            .tile(x - 1, y - 1)
            .is_some_and(|t| t.wall == 244),
        pyramid: wall_near(187) || wall_near(34),
        // `:35774` (`IsUndergroundDesert`): wall 187 OR 216, not 216 alone.
        desert: wall_near(187) || wall_near(216),
        desert_hive_high: world.desert_hive_high,
        desert_hive_low: world.desert_hive_low,
        mahogany: wall_near(63),
        // `:36064` (flag2): the exact anchor floor tile, inside the C#'s
        // depth window (`num7 >= worldSurface + 25 && num7 <= maxTilesY - 205`).
        // Without the window a surface snow chest (floor 147 above the
        // `worldSurface + 25` line) wrongly read as the ice family (F1).
        ice: (y as f64) >= world.world_surface + SURFACE_BAND_PAD as f64
            && y <= world.height - 205
            && world
                .tile(x, y)
                .is_some_and(|t| t.active() && matches!(t.kind, 147 | 161 | 162 | 197)),
        granite: wall_near(164) || wall_near(401),
        idol: wall_near(464) || wall_near(241),
        dungeon: wall_near_where(&dungeon_wall),
        // W4-g44: the verbatim IslandHouse interior is the disc wall 82
        // (`WorldGen.cs:79222`); the cloud disc flood keeps wall 73. Both
        // read as the positional sky probe. W4-c33d: the probe no longer
        // gates any loot row — the stocking's flag12 is the style/main
        // test (`:36176`), computed in `chest_gen.rs::stock_chest`.
        sky: wall_near(73) || wall_near(82),
        water: near(4869) || wall_near(24),
    }
}

/// One chest placement's stocking request — everything the C#'s
/// `AddBuriedChest(i, j, mainItemInChest, notNearOtherChests, chestStyle, …)`
/// call site knows, plus the world-state reads the stocking block makes.
#[derive(Clone, Copy, Debug)]
pub struct ChestSiteEvent {
    /// The chest's anchor (left) cell — the placement site's `(i, j)`.
    pub x: i32,
    /// The FLOOR row `num7` the C# thresholds compare (A7-9); the chest's
    /// top-left is two rows above.
    pub y: i32,
    /// `chestStyle` — the C#'s per-site argument (the jungle shrines' 10,
    /// the pyramid's 1, the hell houses' 12, the sky houses' 13/2, the
    /// spider caves' 15, the scatter's -1). The stocking's style rows read
    /// it verbatim.
    pub chest_style: i32,
    /// The chest tile kind (21 the wooden chest, 467 the mahogany pair).
    pub chest_tile_type: u16,
    /// `mainItemInChest` — the C#'s pre-set main item (the jungle/sky/
    /// pyramid/hell callers roll it before the call; 0 = none).
    pub main_item: u16,
    /// `notNearOtherChests` — the 30-tile exclusion some callers pass.
    pub not_near_other_chests: bool,
    /// `num7 > maxTilesY - 205` — the hell band's gate (`:36223`).
    pub hell: bool,
    /// The anchor's resolved family flags ([`context_at`]).
    pub ctx: ChestCtx,
    /// The anchor's depth band ([`band_for`]).
    pub band: Band,
    /// The band inputs the stocking's deeper arms read (the C#'s
    /// `Main.worldSurface` / `Main.rockLayer` / `Main.maxTilesY`).
    pub world_surface: f64,
    pub rock_layer: f64,
    pub height: i32,
    /// `GenVars.lavaLine` (`TerrainPass.cs:211-236`) — the deep band's
    /// lava-charm gate `flag24` (`WorldGen.cs:36882/:36892`). The site
    /// threads the pipeline's drawn value; the load-time/test shims fall
    /// back to the vanilla mid-world estimate (the documented residual).
    pub lava_line: i32,
    /// `SavedOreTiers.Silver == 168` (`WorldGen.cs:37246`) — the deepest
    /// band's bullet row picks the TungstenBullet 4915 over the
    /// SilverBullet 278 on a tungsten world.
    pub silver_is_tungsten: bool,
    /// The world's rolled ore tiers (`WorldGen.Reset` `:11266-11297`) —
    /// the bar rows read the tier-aware `GenVars.*Bar` ids through it.
    pub ore_tiers: crate::ores::SavedOreTiers,
}

/// The pass's stream, as the stocking sees it — the C#'s `genRand` draws
/// (`Next(max)`, `Next(min, max)`) narrowed to the two shapes the stocking
/// block and the prefix engine use. Implemented by the port's pass stream
/// ([`super::noise::PassRng`], the `WorldGenerator.cs:497` per-pass stand-in) and by
/// [`UnifiedRandom`] — whose impl is the C#'s own `Next` semantics, so the
/// Reset-window draws (the hell-chest shuffle, `WorldGen.cs:11246-11258`)
/// ride the vanilla algorithm exactly.
pub trait WorldGenRand {
    /// `UnifiedRandom.Next(max)` — `[0, max)`.
    fn next(&mut self, max: i32) -> i32;
    /// `UnifiedRandom.Next(min, max)` — `[min, max)`.
    fn range(&mut self, lo: i32, hi: i32) -> i32;
}

impl WorldGenRand for Xorshift64 {
    fn next(&mut self, max: i32) -> i32 {
        if max <= 0 {
            return 0;
        }
        self.range(0, max)
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        Xorshift64::range(self, lo, hi)
    }
}

impl WorldGenRand for super::noise::PassRng {
    fn next(&mut self, max: i32) -> i32 {
        self.0.next_max(max)
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        self.0.next_range(lo, hi)
    }
}

impl WorldGenRand for crate::UnifiedRandom {
    fn next(&mut self, max: i32) -> i32 {
        self.next_max(max)
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        self.next_range(lo, hi)
    }
}

/// The stocking hook — the tr-app port of `AddBuriedChest`'s stocking block.
/// Returns the rolled rows (the chest's slots, in order); the placement site
/// writes them into `World.chests` as the chest's record. Sites take
/// `Option<&mut ChestStockHook>` (a reborrow of `Streams`'s slot).
pub type ChestStockHook<'a> =
    dyn FnMut(&ChestSiteEvent, &mut dyn WorldGenRand) -> Vec<crate::save::ChestItem> + 'a;

/// The one call every chest placement site makes after a successful
/// `place_chest`: resolve the anchor's context and band (the C#'s
/// `AddBuriedChest` world-state probes), hand the event to the hook, and
/// write the rolled rows into `World.chests`. Without a hook (the tr-core
/// tests' `generate` path) the chest stays unstocked — no record, no draws.
pub(crate) fn stock_placed_chest(
    world: &mut World,
    hook: Option<&mut ChestStockHook<'_>>,
    rng: &mut impl WorldGenRand,
    x: i32,
    y: i32,
    chest_style: i32,
    chest_tile_type: u16,
    main_item: u16,
    not_near_other_chests: bool,
) {
    let Some(hook) = hook else {
        return;
    };
    // A7-9: every C# threshold (`:36222`/`:36803`/`:37162`, the hell gate,
    // the lava-line gate, the desert hive-depth test) compares the FLOOR row
    // `num7`; `y` here is the chest's top-left, two rows above it.
    let floor_y = y + 2;
    let ctx = context_at(world, x + 1, floor_y);
    let hell = floor_y > world.height - 205;
    let band = band_for(floor_y, world.world_surface, world.rock_layer, world.height);
    let ev = ChestSiteEvent {
        x,
        y: floor_y,
        chest_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        hell,
        ctx,
        band,
        world_surface: world.world_surface,
        rock_layer: world.rock_layer,
        height: world.height,
        lava_line: world.lava_line,
        silver_is_tungsten: world.ore_tiers.silver == 168,
        ore_tiers: world.ore_tiers,
    };
    let rows = hook(&ev, rng);
    world.chests.push(crate::save::ChestRecord {
        x,
        y,
        name: String::new(),
        slots: rows,
    });
}
