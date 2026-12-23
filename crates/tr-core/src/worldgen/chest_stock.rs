//! The gen-time chest-stocking seam (S1-A-4): the vanilla stocks every world
//! chest **inline with its placement** — `WorldGen.AddBuriedChest`
//! (`WorldGen.cs:36287-36291` wrapper, `:36293-37984` body) rolls `genRand`
//! at the call site, interleaved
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
/// dispatch (the `flag*` arms of `:36305-36622`), resolved by [`context_at`]'s
/// probes the way the C# computes them from the world state at `(i, k)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChestCtx {
    /// `flag4` — the jungle family. The C# is the ARGUMENT test
    /// `(chestTileType == 21 && chestStyle == 10) || mainItemInChest in
    /// {211, 212, 213, 753}` (`WorldGen.cs:36505`), NOT a jungle-grass probe;
    /// [`stock_placed_chest`] resolves it from the site's arguments (the
    /// `(467, 11)`/dual-dungeon disjuncts ride the seed-flavour lanes the port
    /// does not model), while [`context_at`]'s `near(60)` read remains the
    /// positional stand-in the legacy `tr-app` shims still call.
    pub jungle: bool,
    /// `flag6` — the living-tree family (wall 244 at the anchor,
    /// `:36550-36565`).
    pub living_tree: bool,
    /// The pyramid probe (walls 187/34 — the shape-level port's sandstone
    /// 187 and the faithful `Pyramid` chamber's sandstone-brick wall 34,
    /// W4-c33; the C#'s own `flag11` is the 848/857/934 main-item test
    /// `:36588-36591`, which the pre-set main carries). Note wall 187 also
    /// reads as `desert` — the C#'s `IsUndergroundDesert` (`:36171-36197`)
    /// accepts 187 or 216, so both probes fire on the sandstone shell exactly
    /// as the two C# arms can.
    pub pyramid: bool,
    /// `flag3`'s underground-desert half — the C#'s `IsUndergroundDesert`
    /// probe (`WorldGen.cs:36171-36197`): `y >= worldSurface`, `x` inside the
    /// 15 %..85 % band, `!(remix && y > rockLayer)`, then wall **187 or 216**
    /// (the hardened sand and the sandstone shells) in the ±15 window, not
    /// 216 alone.
    pub desert: bool,
    /// `GenVars.desertHiveHigh`/`desertHiveLow` (`WorldBuilding/GenVars.cs`,
    /// narrowed by `UpdateDesertHiveBounds` `WorldGen.cs:11015-11024`) — the
    /// `flag20` hive-depth split (`:36457`). Read off the world the desert pass
    /// published them on (B7/F4).
    pub desert_hive_high: i32,
    pub desert_hive_low: i32,
    /// The mahogany probe (wall 63 — the C#'s 467-style-10 wall family).
    pub mahogany: bool,
    /// `flag2`'s tile-probe half — the ice floor tiles `:36480-36504` inside
    /// the C# depth window (`num7 >= worldSurface + 25`, `num7 <= maxTilesY -
    /// 205`). The two RESOLVED style disjuncts of the same gate (`21:11` /
    /// `467:24`, which fire regardless of `num10`) and the `flag21` notTheBees
    /// beach-band disjunct (`:36465-36479`) are applied at the stocking site
    /// (`chest_gen::stock_chest`, B8): `flag21` rides [`ChestCtx::flag2`] from
    /// the placement core, and the `num10 == 0` gate is the hook's
    /// `main_item == 0`.
    pub ice: bool,
    /// The RESOLVED C# `flag2` (`:36480-36504`) returned by the placement core
    /// (`add_buried_chest`) — the ice arm including the `flag21` notTheBees
    /// beach-band disjunct (`:36465-36479`). `context_at` leaves it `false`
    /// (it is per-site placement state, not a positional probe); the placement
    /// path fills it from `BuriedChestPlace::flag2`.
    pub flag2: bool,
    /// The granite probe (walls 164/401).
    pub granite: bool,
    /// The idol probe (walls 464/241).
    pub idol: bool,
    /// The dungeon family (`Main.wallDungeon` at the anchor,
    /// `IsDungeon`'s probe).
    pub dungeon: bool,
    /// The RESOLVED PRE-retype C# `flag12` (`:36592-36594`:
    /// `chestTileType == 21 && (num9 == 13 || num10 in {159, 65, 158, 2219})`)
    /// returned by the placement core (`BuriedChestPlace::flag12`): the remix
    /// corrupt retype writes kind 467/style 3 AFTER the flag is set
    /// (`:36608-36609`), so the 467 tail can still read it. `context_at`
    /// leaves it `false` (a direct 467/style-3 event gets no flag12, c4855-c4858).
    pub flag12: bool,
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

/// The anchor's depth band (`AddBuriedChest`'s four arms, `:36643`/`:36919`/
/// `:37219`/`:37578`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Surface,
    Mid,
    Deep,
    Deepest,
}

/// `AddBuriedChest`'s band pads: the surface arm's `worldSurface + 25` and
/// the deep arm's `maxTilesY - 250` margins (`:36480`, `:36638-36643`,
/// `:36919`, `:37219`).
pub const SURFACE_BAND_PAD: i32 = 25;
pub const DEEP_BAND_PAD: i32 = 250;

/// The remix surface boundary (`WorldGen.cs:36641`):
/// `(rockLayer + (maxTilesY - 350) * 2) / 3` — a remix world's surface band
/// starts BELOW that line instead of above `worldSurface + 25`.
pub fn remix_surface_boundary(rock_layer: f64, height: i32) -> f64 {
    (rock_layer + ((height - 350) * 2) as f64) / 3.0
}

/// The classic band chain — kept as the entry point for the callers that do
/// not thread the remix flag; it is [`band_for_remix`] with `remix = false`.
pub fn band_for(y: i32, world_surface: f64, rock_layer: f64, height: i32) -> Band {
    band_for_remix(y, world_surface, rock_layer, height, false, -1)
}

/// The ungated band pre-filter with the `remixWorldGen` arms (`:36641`,
/// `:36919`, `:37219`): depth-only, so its `Surface` is returned for every
/// `y` at/above the depth line WITHOUT the C# arm-1 gate
/// `(flag23 && (flag | flag6)) | flag11`. The stocking hook overrides it
/// through [`band_for_remix_gated`], which applies the gate and the full
/// else-if chain; non-`Surface` answers here already match the C# arms.
/// On a remix world the surface/depths are inverted: `Surface` when
/// `num7 >= (rockLayer + (maxTilesY - 350) * 2) / 3.0`, `Mid` when
/// `num7 > rockLayer && num7 < maxTilesY - 250`, `Deep` when
/// `num7 < maxTilesY - 250 || chestStyle == 7 || chestStyle == 14`, else
/// `Deepest`. The classic chain is unchanged.
pub fn band_for_remix(
    y: i32,
    world_surface: f64,
    rock_layer: f64,
    height: i32,
    remix: bool,
    chest_style: i32,
) -> Band {
    let flag23 = if remix {
        (y as f64) >= remix_surface_boundary(rock_layer, height)
    } else {
        (y as f64) < world_surface + SURFACE_BAND_PAD as f64
    };
    band_for_remix_gated(y, rock_layer, height, remix, chest_style, flag23)
}

/// The exact C# band chain (`WorldGen.cs:36638-36643`, `:36919`, `:37219`,
/// `:37578`) with the arm-1 gate applied: `surface_arm` is the C#
/// `(flag23 && (flag | flag6)) | flag11` boolean (computed by the stocking
/// hook from `plain_wood`/`living_tree`/`flag11`). When it is false a chest
/// at/above the surface depth line falls through to the Mid / Deep / Deepest
/// arms instead of the depth-only `Surface` of [`band_for_remix`].
pub fn band_for_remix_gated(
    y: i32,
    rock_layer: f64,
    height: i32,
    remix: bool,
    chest_style: i32,
    surface_arm: bool,
) -> Band {
    let num7 = y as f64;
    if surface_arm {
        Band::Surface
    } else if (!remix && num7 < rock_layer)
        || (remix && num7 > rock_layer && num7 < height as f64 - DEEP_BAND_PAD as f64)
    {
        Band::Mid
    } else if num7 < height as f64 - DEEP_BAND_PAD as f64
        || (remix && (chest_style == 7 || chest_style == 14))
    {
        Band::Deep
    } else {
        Band::Deepest
    }
}

/// `WorldGen.IsUndergroundDesert` (`WorldGen.cs:36171-36197`): the surface /
/// 15-85 % x-band / remix rock-layer gates, then the ±15 wall-187/216 probe.
/// The port's `desert` probe used to be the ±2 `wall_near` read with no
/// gates (c3234 / a19-019).
fn is_underground_desert(world: &World, x: i32, y: i32) -> bool {
    if (y as f64) < world.world_surface {
        return false;
    }
    if (x as f64) < world.width as f64 * 0.15 || (x as f64) > world.width as f64 * 0.85 {
        return false;
    }
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) && (y as f64) > world.rock_layer {
        return false;
    }
    for i in x - 15..=x + 15 {
        for j in y - 15..=y + 15 {
            if world.tile(i, j).is_some_and(|t| t.wall == 187 || t.wall == 216) {
                return true;
            }
        }
    }
    false
}

/// The family flags at the anchor's FLOOR cell `(x, y)` (the C#'s
/// `(i, num7)` probes) — the port of `AddBuriedChest`'s world-state checks.
/// `y` is the floor row (`num7`), not the chest's top-left (which is
/// `num7 - 2`); the ice family reads the exact floor tile (A7-14).
/// `flag13` (`:36575-36578`) is NOT a probe here: it is the argument test
/// `chestTileType == 21 && num9 == 16` (the Lihzahrd/temple family), resolved
/// by the stocking hook (`chest_gen.rs` reads `chest_style == 16`).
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
    ChestCtx {
        jungle: near(60),
        // `:36550-36565` (flag6): the exact anchor wall `Main.tile[i-1,
        // num7-1].wall == 244`.
        living_tree: world
            .tile(x - 1, y - 1)
            .is_some_and(|t| t.wall == 244),
        pyramid: wall_near(187) || wall_near(34),
        // `:36171-36197` (`IsUndergroundDesert`): wall 187 OR 216 inside the
        // surface / 15-85 % x-band / remix rock-layer gates, ±15 window.
        desert: is_underground_desert(world, x, y),
        desert_hive_high: world.desert_hive_high,
        desert_hive_low: world.desert_hive_low,
        mahogany: wall_near(63),
        // `:36480` (flag2): the exact anchor floor tile, inside the C#'s
        // depth window (`num7 >= worldSurface + 25 && num7 <= maxTilesY - 205`).
        // Without the window a surface snow chest (floor 147 above the
        // `worldSurface + 25` line) wrongly read as the ice family (F1).
        // This is the tile disjunct only; the `flag21` notTheBees disjunct
        // (`:36465-36479`) is per-site placement state carried in `flag2`.
        ice: (y as f64) >= world.world_surface + SURFACE_BAND_PAD as f64
            && y <= world.height - 205
            && world
                .tile(x, y)
                .is_some_and(|t| t.active() && matches!(t.kind, 147 | 161 | 162 | 197)),
        flag2: false,
        granite: wall_near(164) || wall_near(401),
        idol: wall_near(464) || wall_near(241),
        // `WorldGen.IsDungeon` (`WorldGen.cs:36199-36213`): the EXACT anchor
        // cell's wall, guarded by `y >= Main.worldSurface` — no ±2 window.
        dungeon: (y as f64) >= world.world_surface
            && world
                .tile(x, y)
                .is_some_and(|t| crate::scene::is_dungeon_wall(t.wall)),
        flag12: false,
    }
}

/// `WorldGen.cs:36505` (`flag4`): the jungle family is the site's ARGUMENT
/// test — `(chestTileType == 21 && (chestStyle == 10 || ((chestStyle == 8 ||
/// chestStyle == 29) && dualDungeons) || (chestStyle == 29 && flag18))) ||
/// ((chestTileType == 467 && chestStyle == 11) && flag18) ||
/// mainItemInChest in {211, 212, 213, 753}` — never a jungle-grass probe.
/// `flag18 = notTheBeesWorld && tenthAnniversaryWorld` (`:36433`).
pub fn jungle_family(
    chest_tile_type: u16,
    chest_style: i32,
    main_item: u16,
    dual_dungeons: bool,
    flag18: bool,
) -> bool {
    (chest_tile_type == 21
        && (chest_style == 10
            || ((chest_style == 8 || chest_style == 29) && dual_dungeons)
            || ((chest_style == 29) & flag18)))
        || ((chest_tile_type == 467 && chest_style == 11) & flag18)
        || matches!(main_item, 211 | 212 | 213 | 753)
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
    /// `chestStyle` — the C#'s per-site ARGUMENT (the jungle shrines' 10,
    /// the pyramid's 1, the hell houses' 12, the sky houses' 13/2, the
    /// spider caves' 15, the scatter's -1). The C# conditions that read the
    /// parameter verbatim (`:36435`, `:36439`, `:36480`, `:36505`, `:36531`,
    /// `:37219`) use this field; the stocking rows and gates that read the
    /// RESOLVED `num9` (`:36542-36613`) use [`Self::resolved_style`].
    pub chest_style: i32,
    /// The C# RESOLVED `num9` (`:36383-36397` + the errorWorld/dispatch
    /// swaps): `BuriedChestPlace::style` on the burial path, the site's style
    /// on the direct sites. The C# stocking gates at `:36542-36613` read
    /// this value, not the raw `chestStyle` argument above.
    pub resolved_style: i32,
    /// The chest tile kind (21 the wooden chest, 467 the mahogany pair).
    pub chest_tile_type: u16,
    /// `mainItemInChest` — the C#'s pre-set main item (the jungle/sky/
    /// pyramid/hell callers roll it before the call; 0 = none).
    pub main_item: u16,
    /// `notNearOtherChests` — the 30-tile exclusion some callers pass.
    pub not_near_other_chests: bool,
    /// `num7 > maxTilesY - 205` — the hell band's gate (`:36223`).
    pub hell: bool,
    /// `flag`'s plain-wood disjunct (`WorldGen.cs:36435-36438`:
    /// `chestTileType == 21 && (chestStyle == 0 || (chestStyle == -1 &&
    /// num9 == 0))`), i.e. the `(flag23 && (flag | flag6)) | flag11` input at
    /// `:36643`. `Some` when the caller holds the placement-resolved value
    /// (`buried_chest.rs`'s `BuriedChestPlace::plain_wood`); `None` lets the
    /// stocking derive the argument-only approximation.
    pub plain_wood: Option<bool>,
    /// The anchor's resolved family flags ([`context_at`]). `jungle` is
    /// re-resolved from the site's arguments ([`jungle_family`]) inside
    /// [`stock_placed_chest`], because the C# `flag4` is an argument test.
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
    /// `getGoodWorldGen` / `Main.getGoodWorld` — the world's For the Worthy
    /// flag (`SeedFlags::FOR_THE_WORTHY`, stamped into `world.seeds`): the
    /// `AddBuriedChest` getGoodWorld `if (getGoodWorldGen && genRand.Next(num)
    /// == 0) num10 = 52;` overrides (`WorldGen.cs:36460`/`:36500`/`:36526`/
    /// `:36537`/`:36545`/`:36561`/`:36570`) and the flag9 tail 5515 (`:37830`).
    pub get_good: bool,
    /// `tenthAnniversaryWorldGen` — the tenth-anniversary world
    /// (`SeedFlags::TENTH_ANNIVERSARY`): trips the getGood override
    /// denominator (`num = 15`, `if (tenthAnniversaryWorldGen) num *= 3`,
    /// `WorldGen.cs:36300-36304`).
    pub anniversary: bool,
    /// `SecretSeed.rainbowStuff.Enabled` (`MicroSeedFlags::RAINBOW_STUFF`):
    /// the rainbow glowstick 5643 (`GenerateRainbowGlowsticks` also trips on
    /// `tenthAnniversaryWorldGen`, `WorldGen.cs:439-449`), the rainbow
    /// flare 5379 rows (`:37057-37066`/`:37355-37364`) and the rainbow
    /// locked-chest 1260 row (`:37949-37954`).
    pub rainbow: bool,
    /// `Main.vampireSeed` (`MicroSeedFlags::VAMPIRISM`): the deep torch row's
    /// extra gate / doubled stack (`:37540-37547`), the deep weapon arm's
    /// 1800/900 reroll (`:37368-37380`), the 5597 row (`:37955-37957`) and
    /// the monster voice else-if (`:37963-37966`).
    pub vampire: bool,
    /// `Main.notTheBeesWorld` (`SeedFlags::NOT_THE_BEES`): the `flag18`
    /// half (`flag18 = notTheBeesWorld && tenthAnniversaryWorld`, `:36433`)
    /// that arms the `(21, 29)`/`(467, 11)` jungle-family disjuncts.
    pub not_the_bees: bool,
    /// `SecretSeed.dualDungeons.Enabled` (`MicroSeedFlags::DUAL_DUNGEONS`):
    /// the `(21, 8)`/`(21, 29)` jungle-family disjunct (`:36505`).
    pub dual_dungeons: bool,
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

/// The tenth-anniversary chest good-prefix sweep hook
/// (`WorldGen.ImproveAllChestContents`, `WorldGen.cs:24547-24550`,
/// `:24987-25051`): the item/prefix metadata lives in tr-app, so the app hands
/// this callback to the generation entry;
/// `finish_seeds::finish_tenth_anniversary_world` calls it on the FinalCleanup
/// `genRand` stream at the C# position when `!getGoodWorldGen`
/// (`!FOR_THE_WORTHY`).
pub type ChestPrefixSweepHook<'a> =
    dyn FnMut(&mut [crate::save::ChestRecord], &mut dyn WorldGenRand) + 'a;

/// The one call every chest placement site makes after a successful
/// `place_chest`: resolve the anchor's context and band (the C#'s
/// `AddBuriedChest` world-state probes), hand the event to the hook, and
/// write the rolled rows into `World.chests`. Without a hook (the tr-core
/// tests' `generate` path) only the empty anchor record is pushed — no
/// stocking draws, and `World.chests` still matches the placement count.
///
/// The `flag` half (`WorldGen.cs:36435-36438`) is derived from the
/// site's ARGUMENTS here; callers that hold the resolved flag
/// (`buried_chest.rs`'s `BuriedChestPlace::plain_wood`) use
/// [`stock_placed_chest_plain`] instead. The pre-`PlaceChest` family draws
/// (desert/ice `SelectRandom`, the getGood `Next(num)` overrides at
/// `:36460`/`:36500`/`:36526`/`:36537`/`:36545`/`:36561`/`:36570`, the 939
/// override) run in `buried_chest.rs` on every placement attempt and the
/// resolved `main_item` rides `ChestSiteEvent`; the hook consumes it.
pub fn stock_placed_chest(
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
    stock_placed_chest_plain(
        world,
        hook,
        rng,
        x,
        y,
        chest_style,
        chest_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        None,
    );
}

/// [`stock_placed_chest`] with the resolved plain-wood loot gate carried in
/// (`None` = derive it from the `chest_style` argument, the pre-existing
/// approximation). `a02-BC1-5`.
pub fn stock_placed_chest_plain(
    world: &mut World,
    hook: Option<&mut ChestStockHook<'_>>,
    rng: &mut impl WorldGenRand,
    x: i32,
    y: i32,
    chest_style: i32,
    resolved_style: i32,
    chest_tile_type: u16,
    main_item: u16,
    not_near_other_chests: bool,
    plain_wood: Option<bool>,
) {
    stock_placed_chest_plain_flag12(
        world,
        hook,
        rng,
        x,
        y,
        chest_style,
        resolved_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        plain_wood,
        false,
    );
}

/// [`stock_placed_chest_plain`] with the placement core's resolved PRE-retype
/// `flag12` carried in (`WorldGen.cs:36592-36594`): the remix corrupt retype
/// (`:36608-36609`) writes kind 467/style 3 AFTER the flag is set, so the
/// stocking hook cannot re-derive it from the post-retype pair (c4855-c4858).
#[allow(clippy::too_many_arguments)]
pub fn stock_placed_chest_plain_flag12(
    world: &mut World,
    hook: Option<&mut ChestStockHook<'_>>,
    rng: &mut impl WorldGenRand,
    x: i32,
    y: i32,
    chest_style: i32,
    resolved_style: i32,
    chest_tile_type: u16,
    main_item: u16,
    not_near_other_chests: bool,
    plain_wood: Option<bool>,
    flag12: bool,
) {
    stock_placed_chest_inner(
        world,
        hook,
        rng,
        x,
        y,
        chest_style,
        resolved_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        plain_wood,
        flag12,
        None,
    );
}

/// [`stock_placed_chest_plain_flag12`] with the placement core's RESOLVED C#
/// `flag2` (`WorldGen.cs:36480-36504`, incl. the `flag21` notTheBees
/// beach-band disjunct `:36465-36479`) carried in via [`ChestCtx::flag2`]
/// (`buried_chest.rs`'s `BuriedChestPlace::flag2`, without an intra-doc link
/// because that crate-internal type is not visible to rustdoc here).
#[allow(clippy::too_many_arguments)]
pub fn stock_placed_chest_resolved(
    world: &mut World,
    hook: Option<&mut ChestStockHook<'_>>,
    rng: &mut impl WorldGenRand,
    x: i32,
    y: i32,
    chest_style: i32,
    resolved_style: i32,
    chest_tile_type: u16,
    main_item: u16,
    not_near_other_chests: bool,
    plain_wood: Option<bool>,
    flag12: bool,
    flag2: bool,
) {
    stock_placed_chest_inner(
        world,
        hook,
        rng,
        x,
        y,
        chest_style,
        resolved_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        plain_wood,
        flag12,
        Some(flag2),
    );
}

#[allow(clippy::too_many_arguments)]
fn stock_placed_chest_inner(
    world: &mut World,
    hook: Option<&mut ChestStockHook<'_>>,
    rng: &mut impl WorldGenRand,
    x: i32,
    y: i32,
    chest_style: i32,
    resolved_style: i32,
    chest_tile_type: u16,
    main_item: u16,
    not_near_other_chests: bool,
    plain_wood: Option<bool>,
    flag12: bool,
    flag2: Option<bool>,
) {
    let Some(hook) = hook else {
        // a02-FS1-3: vanilla records one `Main.chest` entry per successful
        // placement (`Chest.FindEmptyChest`/`PlaceChest`) whether or not a
        // stocking hook exists; keep the anchor here (empty slots, so the
        // `item[1].stack != 0` add-on gates stay closed) so `World.chests.len()`
        // always equals the C# placement count (the Finish* add-on loops draw
        // `Next(15)`+`Next(30)` / `Next(10)` per entry).
        world.chests.push(crate::save::ChestRecord {
            x,
            y,
            name: String::new(),
            slots: Vec::new(),
            max_items: 40,
        });
        return;
    };
    // A7-9: every C# threshold (`:36222`/`:36803`/`:37162`, the hell gate,
    // the lava-line gate, the desert hive-depth test) compares the FLOOR row
    // `num7`; `y` here is the chest's top-left, two rows above it.
    let floor_y = y + 2;
    let mut ctx = context_at(world, x + 1, floor_y);
    ctx.flag12 = flag12;
    if let Some(f2) = flag2 {
        ctx.flag2 = f2;
    }
    // `:36505` (flag4) is the site's ARGUMENT test — the jungle family is
    // `(chestTileType == 21 && (chestStyle == 10 || ((chestStyle == 8 ||
    // chestStyle == 29) && dualDungeons) || (chestStyle == 29 && flag18))) ||
    // ((chestTileType == 467 && chestStyle == 11) && flag18) ||
    // mainItemInChest in {211, 212, 213, 753}`, not a jungle-grass probe.
    // `flag18 = notTheBeesWorld && tenthAnniversaryWorld` (`:36433`).
    let flag18 = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
        && world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    ctx.jungle = jungle_family(
        chest_tile_type,
        chest_style,
        main_item,
        dual_dungeons,
        flag18,
    );
    let hell = floor_y > world.height - 205;
    // `:36641`/`:36919`/`:37219`: the remix arms invert the surface/deep bands
    // and add the style-7/14 deep disjunct (the raw `chestStyle` argument).
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let band = band_for_remix(
        floor_y,
        world.world_surface,
        world.rock_layer,
        world.height,
        remix,
        chest_style,
    );
    let ev = ChestSiteEvent {
        x,
        y: floor_y,
        chest_style,
        resolved_style,
        chest_tile_type,
        main_item,
        not_near_other_chests,
        hell,
        plain_wood,
        ctx,
        band,
        world_surface: world.world_surface,
        rock_layer: world.rock_layer,
        height: world.height,
        lava_line: world.lava_line,
        silver_is_tungsten: world.ore_tiers.silver == 168,
        ore_tiers: world.ore_tiers,
        get_good: world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY),
        anniversary: world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY),
        rainbow: world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::RAINBOW_STUFF),
        vampire: world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::VAMPIRISM),
        not_the_bees: world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES),
        dual_dungeons,
    };
    let rows = hook(&ev, rng);
    world.chests.push(crate::save::ChestRecord {
        x,
        y,
        name: String::new(),
        slots: rows,
        max_items: 40,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_band_chain_is_unchanged() {
        // worldSurface 200, rockLayer 400, maxTilesY 1200.
        assert_eq!(band_for(210, 200.0, 400.0, 1200), Band::Surface);
        assert_eq!(band_for(224, 200.0, 400.0, 1200), Band::Surface);
        assert_eq!(band_for(225, 200.0, 400.0, 1200), Band::Mid);
        assert_eq!(band_for(400, 200.0, 400.0, 1200), Band::Deep);
        assert_eq!(band_for(949, 200.0, 400.0, 1200), Band::Deep);
        assert_eq!(band_for(950, 200.0, 400.0, 1200), Band::Deepest);
        // the classic entry point is the remix chain with `remix = false`.
        assert_eq!(
            band_for(600, 200.0, 400.0, 1200),
            band_for_remix(600, 200.0, 400.0, 1200, false, -1)
        );
    }

    #[test]
    fn the_remix_bands_invert_the_surface_and_deep_arms() {
        // `:36641`: (rockLayer + (maxTilesY - 350) * 2) / 3.
        assert_eq!(remix_surface_boundary(1180.0, 1200), 2880.0 / 3.0);
        // `:36919` — the Mid arm is `num7 > rockLayer && num7 < maxTilesY - 250`,
        // reachable only while the boundary sits above the rock layer.
        assert_eq!(remix_surface_boundary(200.0, 1200), 1900.0 / 3.0);
        assert_eq!(band_for_remix(600, 200.0, 200.0, 1200, true, -1), Band::Mid);
        // A rock layer near the floor leaves a `[maxTilesY-250, boundary)` window:
        let (surface, rock, height) = (200.0, 1180.0, 1200);
        // at/above the boundary is the Surface arm ONLY when the arm-1 gate
        // `(flag23 && (flag | flag6)) | flag11` holds (`:36643`); without it
        // the chest falls through the Mid/Deep arms to Deepest (`:36919`,
        // `:37219`, `:37578`). The ungated `band_for_remix` remains the
        // depth-only pre-filter.
        assert_eq!(
            band_for_remix_gated(960, rock, height, true, -1, false),
            Band::Deepest
        );
        assert_eq!(
            band_for_remix_gated(960, rock, height, true, -1, true),
            Band::Surface
        );
        // The full chain with the gate false: Mid only inside the remix
        // `num7 > rockLayer && num7 < maxTilesY - 250` window, Deep below
        // the bedrock line (or style 7/14), else Deepest.
        assert_eq!(
            band_for_remix_gated(600, 200.0, 1200, true, -1, false),
            Band::Mid
        );
        assert_eq!(
            band_for_remix_gated(100, rock, height, true, -1, false),
            Band::Deep
        );
        assert_eq!(
            band_for_remix_gated(980, 400.0, 1200, true, 17, false),
            Band::Deepest
        );
        // below the bedrock line (`num7 < maxTilesY - 250`) is Deep.
        assert_eq!(band_for_remix(100, surface, rock, height, true, -1), Band::Deep);
        // the window itself is Deepest, unless `:37219`'s style disjunct fires.
        assert_eq!(band_for_remix(955, surface, rock, height, true, -1), Band::Deepest);
        assert_eq!(band_for_remix(955, surface, rock, height, true, 7), Band::Deep);
        assert_eq!(band_for_remix(955, surface, rock, height, true, 14), Band::Deep);
        assert_eq!(band_for_remix(955, surface, rock, height, true, 12), Band::Deepest);
    }

    #[test]
    fn flag4_is_the_site_argument_test_not_a_grass_probe() {
        // `WorldGen.cs:36505`: `(chestTileType == 21 && (chestStyle == 10 ||
        // ((chestStyle == 8 || chestStyle == 29) && dualDungeons) ||
        // ((chestStyle == 29) & flag18))) || ((chestTileType == 467 &&
        // chestStyle == 11) & flag18) || num10 == 211 || num10 == 212 ||
        // num10 == 213 || num10 == 753`.
        assert!(jungle_family(21, 10, 0, false, false), "the style-10 wooden chest");
        for main in [211u16, 212, 213, 753] {
            assert!(jungle_family(21, 0, main, false, false), "preset jungle main {main}");
            assert!(jungle_family(21, 10, main, false, false), "both arms at once");
        }
        assert!(!jungle_family(21, 0, 0, false, false), "a plain chest is not flag4");
        // `:36505` dualDungeons disjunct: styles 8/29 on kind 21.
        assert!(jungle_family(21, 8, 0, true, false), "dual-dungeon style 8");
        assert!(jungle_family(21, 29, 0, true, false), "dual-dungeon style 29");
        assert!(!jungle_family(21, 8, 0, false, false), "style 8 needs dualDungeons");
        // `:36505`/`:36433` flag18 (notTheBees && tenthAnniversary) disjuncts.
        assert!(jungle_family(21, 29, 0, false, true), "flag18 style-29 wood");
        assert!(jungle_family(467, 11, 0, false, true), "flag18 467/11 mahogany");
        assert!(!jungle_family(467, 11, 0, false, false), "467/11 needs flag18");
        assert!(!jungle_family(467, 10, 0, false, false), "the kind-21 gate");
        // the pyramid mains (flag11) are not the jungle family.
        assert!(!jungle_family(21, 1, 848, false, false));
    }

    #[test]
    fn the_desert_probe_is_the_full_underground_desert_scan() {
        // `WorldGen.cs:36171-36197`: y >= worldSurface, x in the 15..85 %
        // band, !(remix && y > rockLayer), then the ±15 wall 187/216 probe
        // (c3234 / a19-019 — the old ±2 `wall_near` read with no gates).
        let base = || {
            let mut w = World::new("desert".into(), 200, 400);
            w.world_surface = 100.0;
            w.rock_layer = 200.0;
            w
        };
        // Wall 187 at offset (+10, +10): outside the old ±2 window, inside
        // the C#'s ±15 probe.
        let mut w = base();
        let idx = w.index(110, 160);
        w.tiles[idx].wall = 187;
        assert!(context_at(&w, 100, 150).desert, "±15 probe reads wall 187");
        // Wall 216 on the +15 edge reads; offset 16 is outside the probe.
        let mut w = base();
        let idx = w.index(115, 165);
        w.tiles[idx].wall = 216;
        assert!(context_at(&w, 100, 150).desert, "±15 edge reads wall 216");
        let mut w = base();
        let idx = w.index(116, 150);
        w.tiles[idx].wall = 216;
        assert!(
            !context_at(&w, 100, 150).desert,
            "offset 16 is outside the ±15 probe"
        );
        // `:36173` — above worldSurface the probe refuses.
        let mut w = base();
        let idx = w.index(100, 50);
        w.tiles[idx].wall = 187;
        assert!(!context_at(&w, 100, 50).desert, "y < worldSurface refuses");
        // `:36177` — x outside the 15..85 % band (30..170 on 200 wide).
        let mut w = base();
        let idx = w.index(20, 150);
        w.tiles[idx].wall = 216;
        assert!(!context_at(&w, 20, 150).desert, "x < 15 % refuses");
        let mut w = base();
        let idx = w.index(180, 150);
        w.tiles[idx].wall = 216;
        assert!(!context_at(&w, 180, 150).desert, "x > 85 % refuses");
        // `:36181` — remix refuses below the rock layer, reads above it.
        let mut w = base();
        w.seeds.insert(crate::seeds::SeedFlags::REMIX);
        let idx = w.index(100, 250);
        w.tiles[idx].wall = 216;
        assert!(
            !context_at(&w, 100, 250).desert,
            "remix y > rockLayer refuses"
        );
        let mut w = base();
        w.seeds.insert(crate::seeds::SeedFlags::REMIX);
        let idx = w.index(100, 150);
        w.tiles[idx].wall = 187;
        assert!(context_at(&w, 100, 150).desert, "remix y <= rockLayer reads");
    }
}
