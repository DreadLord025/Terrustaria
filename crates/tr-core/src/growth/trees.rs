//! The tree-growth family of the world-growth ticks (S1-K-3 split out of
//! `growth.rs`; behaviour frozen - verbatim move). `WorldGen.GrowTree`
//! (`:30069-30560`), `AttemptToGrowTreeFromSapling` (`:73617-73732`), the
//! `GrowTreeSettings` profiles (`:3749-3859`) + `TryGrowingTreeByType`
//! (`:30645-30688`) / `GrowTreeWithSettings` (`:30690-31150`),
//! `GrowPalmTree` (`:27391-27481`) and the tree-invalidity kill
//! (`:55356-55454`). The public seams stay re-exported from `growth`.

use crate::tile::FLAG_ACTIVE;
use crate::UnifiedRandom;
use crate::world::World;
use crate::worldgen::chest_stock::WorldGenRand;

/// The `UnifiedRandom.Next(max)` / `Next(min, max)` method names the tree
/// bodies were written against, bridged onto [`WorldGenRand`]'s `next` /
/// `range` so the generic ports compile unchanged for both the runtime
/// `UnifiedRandom` and the worldgen xorshift `Rng` (W4-g42 G5). The blanket
/// impl shadows nothing — `UnifiedRandom`'s inherent methods win for a
/// concrete receiver, and both compute the identical `[0, max)` /
/// `[min, max)` draw.
trait TreeRandExt: WorldGenRand {
    fn next_max(&mut self, max: i32) -> i32 {
        self.next(max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.range(min, max)
    }
}
impl<R: WorldGenRand + ?Sized> TreeRandExt for R {}

/// `UpdateWorld_OvergroundTile`'s port slice (`:72834+`): the herb branch.
/// The other arms (the trees, the cacti, the beach shells, the bamboo) land
/// with M7-GROWTH-2.
/// `WorldGen.IsTileTypeFitForTree` (`:29997-30017`).
pub const TREE_SOILS: [u16; 12] = [2, 23, 60, 70, 109, 147, 199, 477, 492, 633, 661, 662];

pub fn is_tile_type_fit_for_tree(kind: u16) -> bool {
    TREE_SOILS.contains(&kind)
}

/// `TileID.Sets.CommonSapling` (`TileID.cs:173`): the sapling tiles — the
/// ash-tree sapling 20, the gem saplings 590, the sakura 595 and the
/// willow 615. `EmptyTileCheck`'s `ignoreID` arm and the smart-cursor
/// seed steps' proximity gates read it.
pub const COMMON_SAPLINGS: [u16; 4] = [20, 590, 595, 615];

/// Membership in [`COMMON_SAPLINGS`] (`TileID.Sets.CommonSapling`,
/// `TileID.cs:173`).
pub fn is_common_sapling(kind: u16) -> bool {
    COMMON_SAPLINGS.contains(&kind)
}

/// `WorldGen.GemTreeGroundTest` (`WorldGen.cs:30606-30617`): the stone or
/// moss conversion tiles — the gem trees' ground. The C#'s arrays are
/// length `TileID.Count`, so a `u16` id is always in range and its
/// `tileType < 0` guard is vacuous in the port.
fn gem_tree_ground_test(kind: u16) -> bool {
    crate::tiledata::SET_CONVERSION_STONE.has(kind) || crate::tiledata::SET_CONVERSION_MOSS.has(kind)
}

/// `WorldGen.VanityTreeGroundTest` (`WorldGen.cs:30619-30630`): the grass
/// conversion tiles minus the corruption/crimson pair (23/199).
fn vanity_tree_ground_test(kind: u16) -> bool {
    crate::tiledata::SET_GRASS.has(kind) && kind != 23 && kind != 199
}

/// `WorldGen.AshTreeGroundTest` (`WorldGen.cs:30632-30643`): ash grass only.
fn ash_tree_ground_test(kind: u16) -> bool {
    kind == 633
}

/// `WorldGen.GemTreeWallTest` (`WorldGen.cs:30571-30604`): the default
/// plant-wall set OR the gem trees' extra stone/dirt wall family — the gem
/// profiles' `WallTest` delegate (`:3754` etc.). The vanity/ash profiles ride
/// `DefaultTreeWallTest` (`:3831`/`:3853`). Hand-transcribed (the generated
/// tables carry neither wall set).
fn gem_tree_wall_test(wall: u16) -> bool {
    ALLOWS_PLANTS_TO_GROW.contains(&wall)
        || matches!(
            wall,
            2 | 54 | 55 | 56 | 57 | 58 | 59 | 61 | 185 | 196 | 197 | 198 | 199 | 208 | 209 | 210
                | 211 | 212 | 213 | 214 | 215
        )
}

/// The C#'s `GrowTreeSettings.WallTest` delegates (`WorldGen.cs:30562-30604`):
/// `DefaultTreeWallTest` for the vanity/ash profiles, `GemTreeWallTest` for
/// the seven gem profiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallTestKind {
    /// `WorldGen.DefaultTreeWallTest` (`:30562-30569`).
    Default,
    /// `WorldGen.GemTreeWallTest` (`:30571-30604`).
    Gem,
}

impl WallTestKind {
    /// The delegate's call (the C#'s `profile.WallTest(wallType)`).
    pub fn test(&self, wall: u16) -> bool {
        match self {
            WallTestKind::Default => ALLOWS_PLANTS_TO_GROW.contains(&wall),
            WallTestKind::Gem => gem_tree_wall_test(wall),
        }
    }
}

/// `WorldGen.GrowTreeSettings` (`WorldGen.cs:3743`'s struct): one
/// gem/vanity/ash tree profile. The C#'s `GroundTest`/`WallTest` delegates
/// are the port's [`GroundTestKind`]; the wall arm stays out — no
/// smart-cursor step reads it (the C#'s other callers do).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GrowTreeSettings {
    /// `GroundTest` — the delegate the C# stores per profile.
    pub ground: GroundTestKind,
    /// `WallTest` — the delegate the C# stores per profile (W4-g42 tail:
    /// the gem profiles carry `GemTreeWallTest`, the old port ran the
    /// default set for every profile).
    pub wall: WallTestKind,
    /// `TreeTileType` — the tree-top tile the profile grows.
    pub tree_tile_type: u16,
    /// `TreeHeightMin`.
    pub tree_height_min: i32,
    /// `TreeHeightMax`.
    pub tree_height_max: i32,
    /// `TreeTopPaddingNeeded`.
    pub tree_top_padding_needed: i32,
    /// `SaplingTileType` — the profile's sapling (`EmptyTileCheck`'s
    /// ignore id and the proximity gate's set).
    pub sapling_tile_type: u16,
}

/// The C#'s `GrowTreeSettings.Profiles`' `GroundTest` delegates
/// (`WorldGen.cs:30606-30643`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GroundTestKind {
    /// `WorldGen.GemTreeGroundTest`.
    Gem,
    /// `WorldGen.VanityTreeGroundTest`.
    Vanity,
    /// `WorldGen.AshTreeGroundTest`.
    Ash,
}

impl GroundTestKind {
    /// The delegate's call (the C#'s `profile.GroundTest(tileType)`).
    pub fn test(&self, kind: u16) -> bool {
        match self {
            GroundTestKind::Gem => gem_tree_ground_test(kind),
            GroundTestKind::Vanity => vanity_tree_ground_test(kind),
            GroundTestKind::Ash => ash_tree_ground_test(kind),
        }
    }
}

impl GrowTreeSettings {
    /// The C#'s `Profiles` static table (`WorldGen.cs:3749-3859`): every
    /// gem tree shares the heights 12/7, the padding 4 and the sapling 590;
    /// the sakura's sapling is 595, the willow's 615 and the ash's 20.
    /// `Profiles.GemTree_Ruby` (`WorldGen.cs:3751`).
    pub const GEM_TREE_RUBY: GrowTreeSettings = GrowTreeSettings {
        ground: GroundTestKind::Gem,
        wall: WallTestKind::Gem,
        tree_tile_type: 587,
        tree_height_min: 7,
        tree_height_max: 12,
        tree_top_padding_needed: 4,
        sapling_tile_type: 590,
    };
    /// `Profiles.GemTree_Diamond` (`WorldGen.cs:3762`).
    pub const GEM_TREE_DIAMOND: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 588, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.GemTree_Topaz` (`WorldGen.cs:3773`).
    pub const GEM_TREE_TOPAZ: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 583, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.GemTree_Amethyst` (`WorldGen.cs:3784`).
    pub const GEM_TREE_AMETHYST: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 584, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.GemTree_Sapphire` (`WorldGen.cs:3795`).
    pub const GEM_TREE_SAPPHIRE: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 585, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.GemTree_Emerald` (`WorldGen.cs:3806`).
    pub const GEM_TREE_EMERALD: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 586, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.GemTree_Amber` (`WorldGen.cs:3817`).
    pub const GEM_TREE_AMBER: GrowTreeSettings =
        GrowTreeSettings { tree_tile_type: 589, ..GrowTreeSettings::GEM_TREE_RUBY };
    /// `Profiles.VanityTree_Sakura` (`WorldGen.cs:3828`).
    pub const VANITY_TREE_SAKURA: GrowTreeSettings = GrowTreeSettings {
        ground: GroundTestKind::Vanity,
        wall: WallTestKind::Default,
        tree_tile_type: 596,
        tree_height_min: 7,
        tree_height_max: 12,
        tree_top_padding_needed: 4,
        sapling_tile_type: 595,
    };
    /// `Profiles.VanityTree_Willow` (`WorldGen.cs:3839`).
    pub const VANITY_TREE_WILLOW: GrowTreeSettings = GrowTreeSettings {
        ground: GroundTestKind::Vanity,
        wall: WallTestKind::Default,
        tree_tile_type: 616,
        tree_height_min: 7,
        tree_height_max: 12,
        tree_top_padding_needed: 4,
        sapling_tile_type: 615,
    };
    /// `Profiles.Tree_Ash` (`WorldGen.cs:3850`).
    pub const TREE_ASH: GrowTreeSettings = GrowTreeSettings {
        ground: GroundTestKind::Ash,
        wall: WallTestKind::Default,
        tree_tile_type: 634,
        tree_height_min: 7,
        tree_height_max: 12,
        tree_top_padding_needed: 4,
        sapling_tile_type: 20,
    };
}

/// `WorldGen.GrowTreeSettings.Profiles.TryGetFromItemId`
/// (`WorldGen.cs:3861-3896`): the seed items that carry a profile — the
/// seven gem seeds 4851-4857, the willow 4907 and the sakura 4871. (The
/// ash profile's only entry is `TryGetFromTreeId`'s tree tile 634 — the
/// C# has no ash SEED item, so no item id reaches it here.)
pub fn grow_tree_profile_from_item(item: u16) -> Option<GrowTreeSettings> {
    match item {
        4857 => Some(GrowTreeSettings::GEM_TREE_AMBER),
        4852 => Some(GrowTreeSettings::GEM_TREE_AMETHYST),
        4856 => Some(GrowTreeSettings::GEM_TREE_DIAMOND),
        4854 => Some(GrowTreeSettings::GEM_TREE_EMERALD),
        4855 => Some(GrowTreeSettings::GEM_TREE_RUBY),
        4853 => Some(GrowTreeSettings::GEM_TREE_SAPPHIRE),
        4851 => Some(GrowTreeSettings::GEM_TREE_TOPAZ),
        4907 => Some(GrowTreeSettings::VANITY_TREE_WILLOW),
        4871 => Some(GrowTreeSettings::VANITY_TREE_SAKURA),
        _ => None,
    }
}

/// `WorldGen.EmptyTileCheck(startX, endX, startY, endY, ignoreID = 20)`
/// (`:31756-31844`), the full port (W4-g42 G5): bounds fail first; per tile
/// only active cells matter; `ignoreID −1` (None) rejects everything,
/// `11`/`71` tolerate only that kind, and a `CommonSapling` ignore-id
/// (`TileID.cs:173` — {20, 590, 595, 615}) tolerates the sapling set plus the
/// hardcoded plant list (`:31812-31838`). A non-sapling ignore-id other than
/// 11/71 leaves `flag` false and the body falls through per tile — the
/// decompile's own (lax) shape, ported verbatim (the `biome_detail`
/// `empty_tile_check` twin; the old trees.rs slice only exempted the sapling
/// set, missing the 11/71 arms `grow_shroom` needs).
pub fn empty_tile_check(
    world: &World,
    start_x: i32,
    end_x: i32,
    start_y: i32,
    end_y: i32,
    ignore_id: Option<u16>,
) -> bool {
    if start_x < 0 || end_x >= world.width as i32 || start_y < 0 || end_y >= world.height as i32 {
        return false;
    }
    // `flag = ignoreID != -1 && CommonSapling[ignoreID]` (`:31774-31778`).
    let flag = ignore_id.is_some_and(is_common_sapling);
    for x in start_x..=end_x {
        for y in start_y..=end_y {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            match ignore_id {
                None => return false,
                Some(11) | Some(71) => {
                    if t.kind != ignore_id.unwrap() {
                        return false;
                    }
                    continue;
                }
                _ => {}
            }
            if flag && !is_common_sapling(t.kind) {
                // The plant exemption switch (`:31812-31838`).
                if matches!(
                    t.kind,
                    3 | 24 | 32 | 61 | 62 | 69 | 71 | 73 | 74 | 82 | 83 | 84 | 110 | 113 | 184
                        | 201 | 233 | 352 | 485 | 529 | 530 | 637 | 655
                ) {
                    continue;
                }
                return false;
            }
        }
    }
    true
}

/// `WorldGen.AttemptToGrowTreeFromSapling` (:73617-73732)'s port slice: the
/// kind-20 sapling's default arm → `GrowTree` (the gem/ash/vanity saplings
/// 595/615/590+ and the palm-arm styles ride the settings profiles — the
/// port's surface gen spawns the common saplings only). Every caller of this
/// port is the runtime growth tick, so the dispatched bodies run with
/// `generating = false` (their tenthAnniversary paint rolls fire).
pub fn attempt_grow_tree_from_sapling(
    world: &mut World,
    x: i32,
    y: i32,
    underground: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    // The C# defaults (`treeHeightAddon = 0`, `ignoreWalls = false`).
    attempt_grow_tree_from_sapling_ext(world, x, y, underground, 0, false, rng)
}

/// The `AttemptToGrowTreeFromSapling(..., treeHeightAddon, ignoreWalls)`
/// overload (`WorldGen.cs:73617`): the fertilizer cloud's call passes the
/// +15 addon and `ignoreWalls: true` (`Projectile.cs:24425/24427`), so both
/// args thread down to the height roll and the wall gate (a07-powder-01-2).
/// This is the single-player (`Main.netMode == 0`) shape; the `netMode == 1`
/// refusal and the `PlayerLOS` → `TreeGrowFXCheck` tail (`:73619-73622`,
/// `:73661-73664`) ride [`attempt_grow_tree_from_sapling_fx`].
pub fn attempt_grow_tree_from_sapling_ext(
    world: &mut World,
    x: i32,
    y: i32,
    underground: bool,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    // `InWorld(x, y, 2)` (`:72813-72816`).
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if !t.active() {
        return false;
    }
    // The `frameX / 54` style the sapling carries (`TileObject`'s sapling
    // styles — the ash/gem/palm families).
    let style = t.frame_x.max(0) / 54;
    // The kind-20 switch (`:73635-73659`): the style-10 sapling is the ash
    // tree; the styles 6-9 are the palms; the default arm is the vanilla
    // `GrowTree`. Both non-ash arms carry the underground gate
    // (`underground && !notTheBeesWorld && !remixWorld` → false).
    let bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    match t.kind {
        20 => {
            if style == 10 {
                // `:73640-73642` — `flag = TryGrowingTreeByType(634, …);
                // return flag` (the result rides the grow, not a flat true).
                try_growing_tree_by_type_phase(world, 634, x, y, tree_height_addon, ignore_walls, rng, false)
            } else if (6..=9).contains(&style) {
                // `:73643-73652`.
                if underground && !bees && !remix {
                    return false;
                }
                try_growing_tree_by_type_phase(world, 323, x, y, tree_height_addon, ignore_walls, rng, false)
            } else {
                // `:73653-73659` — the default arm's underground gate was
                // missing the bees/remix exemption in the old port.
                if underground && !bees && !remix {
                    return false;
                }
                try_growing_tree_by_type_phase(world, 5, x, y, tree_height_addon, ignore_walls, rng, false)
            }
        }
        // The sakura (`:73666-73678`) and willow (`:73679-73691`) saplings.
        595 => try_growing_tree_by_type_phase(world, 596, x, y, tree_height_addon, ignore_walls, rng, false),
        615 => try_growing_tree_by_type_phase(world, 616, x, y, tree_height_addon, ignore_walls, rng, false),
        // The gem saplings (`:73692-73728`): underground only, the profile
        // by the style.
        590 => {
            if !underground {
                return false;
            }
            // `:73697-73722` — `num2 = 587` BEFORE the switch; styles 0-6
            // remap, any style ≥ 7 keeps the 587 default (the old port's
            // catch-all sent it to the amber 589).
            let tree = match style {
                0 => 583,
                1 => 584,
                2 => 585,
                3 => 586,
                4 => 587,
                5 => 588,
                6 => 589,
                _ => 587,
            };
            try_growing_tree_by_type_phase(world, tree, x, y, tree_height_addon, ignore_walls, rng, false)
        }
        _ => false,
    }
}

/// `WorldGen.AttemptToGrowTreeFromSapling` (`WorldGen.cs:73617-73732`) with the
/// `Main.netMode` gate and the `flag && PlayerLOS(x, y)` → `TreeGrowFXCheck(x, y)`
/// tail:
/// - `:73619-73622` — `if (Main.netMode == 1) return false;` (no world read,
///   no draw);
/// - `:73661-73664` (and the 595/615/590 twins `:73674-73677`, `:73687-73690`,
///   `:73724-73727`) — on a successful grow, `if (flag && PlayerLOS(x, y))`
///   short-circuits to `TreeGrowFXCheck(x, y)`. The port queues the FX request
///   `(x, y)` when `tree::player_los` holds and `tree::tree_grow_fx_check`
///   resolves a style, for both non-client modes: the caller's growth sink
///   plays `world_gore_a::tree_grow_fx` under `netMode == 0` and broadcasts
///   the `SendData(112)` kind-1 packet (`:29674-29677`) under `netMode == 2`.
///
/// `players` is the `(active, x, y, width, height)` roster
/// [`crate::tree::player_los`] reads. The single-player wrappers
/// [`attempt_grow_tree_from_sapling`] / [`attempt_grow_tree_from_sapling_ext`]
/// keep `net_mode = 0`, `players = &[]`, no FX sink; the runtime growth ticks
/// (`growth.rs`'s sapling arms) call this entry instead.
#[allow(clippy::too_many_arguments)]
pub(super) fn attempt_grow_tree_from_sapling_fx(
    world: &mut World,
    x: i32,
    y: i32,
    underground: bool,
    tree_height_addon: i32,
    ignore_walls: bool,
    net_mode: u8,
    players: &[(bool, f32, f32, f32, f32)],
    fx: &mut Vec<(i32, i32)>,
    rng: &mut UnifiedRandom,
) -> bool {
    // `:73619-73622` — the MP-client refusal runs before `InWorld` and the
    // switch (no `genRand` draw).
    if net_mode == 1 {
        return false;
    }
    let grew = attempt_grow_tree_from_sapling_ext(
        world,
        x,
        y,
        underground,
        tree_height_addon,
        ignore_walls,
        rng,
    );
    // `:73661-73664` — `if (flag && PlayerLOS(x, y)) { TreeGrowFXCheck(x, y); }`.
    // `&&` short-circuit: LOS is read only on success; `TreeGrowFXCheck`
    // broadcasts `SendData(112)` kind 1 under `netMode == 2` and plays the
    // local `TreeGrowFX` under `netMode == 0` (`:29672-29682`), so the
    // request queues for both non-client modes.
    if grew
        && net_mode != 1
        && crate::tree::player_los(x, y, players)
        && crate::tree::tree_grow_fx_check(world, x, y).is_some()
    {
        fx.push((x, y));
    }
    grew
}

/// The trunk/branch/fork field write (`Main.tile[x, y].active(true); .type =
/// 5; .UseBlockColors(cache); .frameX = …; .frameY = …`): a field mutation,
/// not a replace — the wall/liquid behind the tree survive, as in vanilla
/// (the `biome_detail::place_tree_tile` precedent). The bounds guard is
/// defensive (the C# indexes the padded tile array).
fn put_tree_tile(world: &mut World, x: i32, y: i32, fx: i16, fy: i16, paint: u8, src: usize) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    let idx = world.index(x, y);
    // `UseBlockColors(cache)` (`:30739` and the branch siblings): the ground's
    // Glow/Echo coating rides the write; `set_paint` below then applies the
    // cache's colour (the tenthAnniversary roll when it fired).
    super::copy_paint_and_coating(world, idx, src);
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = 5;
    t.set_paint(paint);
    t.frame_x = fx;
    t.frame_y = fy;
}

/// The grown tree's `TileColorCache.Color` (`GrowTree` `:30085-30089`,
/// `GrowTreeWithSettings` `:30715-30719`, `GrowPalmTree` `:27408-27412`): the
/// ground's paint, replaced by the tenthAnniversary re-roll
/// `genRand.Next(1, 13)` when the world is not generating and the caller's
/// seed gate holds. One draw in that case, none otherwise — the caller places
/// the call where the C# draws (before its height roll).
fn tree_paint<R: WorldGenRand>(ground_paint: u8, rng: &mut R, generating: bool, tenth: bool) -> u8 {
    if !generating && tenth {
        (1 + rng.next_max(12)) as u8
    } else {
        ground_paint
    }
}

/// `WorldGen.GrowTree` (`:30069-30560`), verbatim (W4-g42 G5): the sapling
/// stack walk, the liquid gate (`!notTheBees`), the ground checks (nactive,
/// flat, soil, the wall arm `ignoreWalls || DefaultTreeWallTest` OR'd with
/// the remix/bees/wall-0 disjunction, a tree-fitting neighbour), the height
/// roll (+ the errorWorld/extraLivingTrees seed arms), the clearance (the
/// tile-70 split-box variant `:30106-30109` then the full box), then the
/// STREAMING trunk loop (top→bottom, `num4 = Next(3)` BEFORE `num5 =
/// Next(10)`, both drawn even on the forced-0 end rows, the branch else-arms
/// with their second `Next(3)`), the neighbour-driven base/forks and the top
/// `Next(13)` canopy gate. Generic over [`WorldGenRand`] so the worldgen
/// plants pass draws it on the port's xorshift `Rng` / worldgen
/// `UnifiedRandom` — the same draw sequence either way.
///
/// `treeHeightAddon`/`ignoreWalls` default to 0/false (every port caller
/// passes the defaults — the `grow_tree_with_settings` precedent). This
/// wrapper is the WORLDGEN phase (`generating = true`, `isGeneratingOrLoadingWorld`
/// up): the tenthAnniversary paint roll (`:30085-30089`) is gated on
/// `!isGeneratingOrLoadingWorld`, so the runtime growth ticks must enter
/// through [`grow_tree_runtime`] (`generating = false`) instead (otherwise the
/// paint is the ground's `BlockColorAndCoating`). `RangeFrame` (`:30550`) now
/// runs at the tail through [`reframe_tree_span`]; the `frame_important[5]`
/// boot bit is set first so the tree cells keep their explicit frames.
pub fn grow_tree<R: WorldGenRand>(world: &mut World, i: i32, y: i32, rng: &mut R) -> bool {
    // The worldgen plants pass (`isGeneratingOrLoadingWorld`); the C# default
    // args (`treeHeightAddon = 0`, `ignoreWalls = false`).
    grow_tree_phase(world, i, y, 0, false, rng, true)
}

/// The runtime-phase [`grow_tree`] entry: `generating = false` mirrors
/// `WorldGen.isGeneratingOrLoadingWorld` being down in the runtime growth
/// ticks (`WorldGen.cs:75334`/`:75555`/`:75600` call `TryGrowingTreeByType`
/// outside worldgen), so the tenthAnniversary repaint
/// `if (Main.tenthAnniversaryWorld && !isGeneratingOrLoadingWorld && …)
/// cache.Color = (byte)genRand.Next(1, 13);` (`WorldGen.cs:30086-30089`) fires
/// and its `Next(1, 13)` draw stays on the caller's live `Main.rand` stream.
pub(super) fn grow_tree_runtime(
    world: &mut World,
    i: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    grow_tree_phase(world, i, y, 0, false, rng, false)
}

/// The phase-aware [`grow_tree`]: `generating` mirrors
/// `WorldGen.isGeneratingOrLoadingWorld`; only the runtime growth reaches it
/// with `false` (the sapling dispatcher and its callers). `tree_height_addon`
/// and `ignore_walls` are the `GrowTree(..., treeHeightAddon, ignoreWalls)`
/// overload (`WorldGen.cs:30069`).
fn grow_tree_phase<R: WorldGenRand>(
    world: &mut World,
    i: i32,
    y: i32,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut R,
    generating: bool,
) -> bool {
    let not_the_bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    // The sapling stack walk (:29769).
    let mut j = y;
    while world.tile(i, j).is_some_and(|t| t.active() && t.kind == 20) {
        j += 1;
    }
    // The liquid gate (:29772-29776) — `&& !WorldGen.notTheBees`.
    if !not_the_bees {
        for dx in [-1i32, 0, 1] {
            if world.tile(i + dx, j - 1).is_some_and(|t| t.liquid > 0) {
                return false;
            }
        }
    }
    // The ground tile (:29778): nactive, flat.
    let Some(ground) = world.tile(i, j) else {
        return false;
    };
    if !ground.active() || ground.inactive() || ground.half_brick() || ground.slope() != 0 {
        return false;
    }
    let ground_kind = ground.kind;
    // The wall arm (:29779-29780): `flag = ignoreWalls ||
    // DefaultTreeWallTest(wall)`; the gate is `soil && (((remix && j >
    // surface) || notTheBees || wall == 0) | flag) && neighbour`.
    let above_wall = world.tile(i, j - 1).map_or(0, |t| t.wall);
    let flag = ignore_walls || ALLOWS_PLANTS_TO_GROW.contains(&above_wall); // `:30081`
    let wall_ok = (remix && (j as f64) > world.world_surface) || not_the_bees || above_wall == 0 || flag;
    if !is_tile_type_fit_for_tree(ground_kind) || !wall_ok {
        return false;
    }
    let neighbour_soil = [-1i32, 1].iter().any(|&dx| {
        world
            .tile(i + dx, j)
            .is_some_and(|t| t.active() && is_tile_type_fit_for_tree(t.kind))
    });
    if !neighbour_soil {
        return false;
    }
    // `TileColorCache cache = Main.tile[i, j].BlockColorAndCoating()` and the
    // tenthAnniversary colour roll right after it (`:30085-30089`) — inside
    // the gate block, before the height roll, and only at runtime.
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && ((!not_the_bees && !world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE)) || remix);
    let paint = tree_paint(ground.paint(), rng, generating, tenth);
    // The `UseBlockColors(cache)` source cell (the ground the cache came from).
    let src = world.index(i, j);
    // The height roll (:29788-29795): `Next(5,17) + addon`, the errorWorld
    // re-roll and the extraLivingTrees bonus (both flag-gated; a classic
    // world draws neither).
    let mut num2 = rng.range(5, 17) + tree_height_addon;
    let micro = world.micro_seeds;
    // `errorWorld.Enabled && genRand.Next(adj) == 0` (`:30092-30095`) — a
    // MISS of the re-roll still falls through to the extraLivingTrees arm
    // (`:30096-30099`), it does not skip the whole chain. The draws keep
    // their order: the adjustment roll first, then the Next(0, 11) bonus.
    let mut error_reroll = false;
    if micro.contains(crate::seeds::MicroSeedFlags::ERROR_WORLD) {
        let active = crate::seeds::active_secret_seed_count(micro);
        // `Variations.errorWorldAdjustment(3.0)` (`:329-336`).
        let adj = if active < 1 { 4 } else { (3.0 * ((active + 3) / 4) as f64) as i32 };
        error_reroll = rng.next(adj) == 0;
    }
    if error_reroll {
        num2 = rng.range(2, 101);
    } else if micro.contains(crate::seeds::MicroSeedFlags::EXTRA_LIVING_TREES) {
        num2 += rng.range(0, 11);
    }
    let mut num3 = num2 + 4;
    if ground_kind == 60 {
        num3 += 5;
    }
    // The clearance (:29802-29810): the tile-70 split-box variant, then the
    // full box (both evaluated — EmptyTileCheck draws nothing).
    let mut flag2 = false;
    if ground_kind == 70
        && empty_tile_check(world, i - 2, i + 2, j - num3, j - 3, Some(20))
        && empty_tile_check(world, i - 1, i + 1, j - 2, j - 1, Some(20))
    {
        flag2 = true;
    }
    if empty_tile_check(world, i - 2, i + 2, j - num3, j - 1, Some(20)) {
        flag2 = true;
    }
    if !flag2 {
        return false;
    }
    // `flag3 = remix && j < worldSurface` (:29813) — the branch-frame variant.
    let flag3 = remix && (j as f64) < world.world_surface;
    let mut flag4 = false; // left branch last row
    let mut flag5 = false; // right branch last row
    // The streaming trunk loop (:29815-30077): k = j-num2 (top) ..< j.
    for k in (j - num2)..j {
        let mut num4 = rng.next(3);
        let mut num5 = rng.next(10);
        if k == j - 1 || k == j - num2 {
            num5 = 0;
        }
        while ((num5 == 5 || num5 == 7) && flag4) || ((num5 == 6 || num5 == 7) && flag5) {
            num5 = rng.next(10);
        }
        flag4 = num5 == 5 || num5 == 7;
        flag5 = num5 == 6 || num5 == 7;
        let dy = num4 as i16 * 22;
        let (fx, fy) = match num5 {
            1 => (0, 66 + dy),
            2 => (22, dy),
            3 => (44, 66 + dy),
            4 => (22, 66 + dy),
            5 => (88, dy),
            6 => (66, 66 + dy),
            7 => (110, 66 + dy),
            _ => (0, dy),
        };
        put_tree_tile(world, i, k, fx, fy, paint, src);
        // The left branch (:29981-30021).
        if num5 == 5 || num5 == 7 {
            let num4 = rng.next(3) as i16;
            if rng.next(3) < 2 && !flag3 {
                put_tree_tile(world, i - 1, k, 44, 198 + num4 * 22, paint, src);
            } else {
                put_tree_tile(world, i - 1, k, 66, num4 * 22, paint, src);
            }
        }
        // The right branch (:30022-30077).
        if num5 == 6 || num5 == 7 {
            let num4 = rng.next(3) as i16;
            if rng.next(3) < 2 && !flag3 {
                put_tree_tile(world, i + 1, k, 66, 198 + num4 * 22, paint, src);
            } else {
                put_tree_tile(world, i + 1, k, 88, 66 + num4 * 22, paint, src);
            }
        }
    }
    // The base/fork orientation (:30078-30110): `num6 = Next(3)` remapped by
    // the flat tree-soil neighbours (IsTileTypeFitForTree, all 12 soils).
    let mut num6 = rng.next(3);
    let soil_at = |dx: i32| {
        world.tile(i + dx, j).is_some_and(|t| {
            t.active() && !t.inactive() && !t.half_brick() && t.slope() == 0 && is_tile_type_fit_for_tree(t.kind)
        })
    };
    let flag6 = soil_at(-1);
    let flag7 = soil_at(1);
    if !flag6 {
        if num6 == 0 { num6 = 2; }
        if num6 == 1 { num6 = 3; }
    }
    if !flag7 {
        if num6 == 0 { num6 = 1; }
        if num6 == 2 { num6 = 3; }
    }
    if flag6 && !flag7 { num6 = 2; }
    if flag7 && !flag6 { num6 = 1; }
    // The forks (:30111-30156) — unconditional writes (the C# overwrites).
    if num6 == 0 || num6 == 1 {
        let num4 = rng.next(3) as i16;
        put_tree_tile(world, i + 1, j - 1, 22, 132 + num4 * 22, paint, src);
    }
    if num6 == 0 || num6 == 2 {
        let num4 = rng.next(3) as i16;
        put_tree_tile(world, i - 1, j - 1, 44, 132 + num4 * 22, paint, src);
    }
    // The base row frame (:30157-30200).
    let num4 = rng.next(3) as i16;
    match num6 {
        0 => put_tree_tile(world, i, j - 1, 88, 132 + num4 * 22, paint, src),
        1 => put_tree_tile(world, i, j - 1, 0, 132 + num4 * 22, paint, src),
        2 => put_tree_tile(world, i, j - 1, 66, 132 + num4 * 22, paint, src),
        _ => {} // num6 3: no soil neighbour — the base keeps its trunk frame
    }
    // The top-row rewrite (:30201-30240): `Next(13) != 0 && !flag3` keeps the
    // canopy marker (frameX 22), else the plain trunk art (frameX 0).
    let canopy = rng.next(13) != 0 && !flag3;
    let num4 = rng.next(3) as i16;
    put_tree_tile(world, i, j - num2, if canopy { 22 } else { 0 }, 198 + num4 * 22, paint, src);
    // The frame-important boot bit for the grown tree kind MUST be set before
    // the reframe below (a non-important tree cell would have its explicit
    // frame recomputed by `TileFrame`).
    if world.frame_important.len() <= 5 {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[5] = true;
    // `RangeFrame(i - 2, j - num2 - 1, i + 2, j + 1)` (`WorldGen.cs:30550`):
    // the exact one-beyond rectangle `[j - num2 - 2, j + 2] × [i - 3, i + 3]`.
    reframe_tree_span(world, i, j - num2 - 2, j + 2);
    true
}

/// `WorldGen.RangeFrame(startX, startY, endX, endY)` (`WorldGen.cs:81909-81922`)
/// over the trunk rectangle: the C# walks `i = startX - 1 ..= endX + 1`
/// (x-outer) and `j = startY - 1 ..= endY + 1` (y-inner) calling
/// `TileFrame(i, j)` + `Framing.WallFrame(i, j)` with `resetFrame: false`.
/// The callers pass `startX = cx - 2`, `endX = cx + 2`, so the exact rectangle
/// is `cx - 3 ..= cx + 3` × `top ..= bottom` (`top`/`bottom` are the already
/// widened `startY - 1` / `endY + 1`). [`crate::framing::reframe_rect`] walks
/// that exact rectangle in the same x-outer/y-inner order (`reset` false: no
/// variant rolls). The old radius-3 square tiling over-covered the top by 3
/// rows and missed the bottom rows when `bottom - top` was 4/5 mod 6
/// (c3058). Tree tiles are `frame_important`, so their explicit frames are
/// preserved; only the surrounding ground/walls refresh.
fn reframe_tree_span(world: &mut World, cx: i32, top: i32, bottom: i32) {
    if bottom < top {
        return;
    }
    crate::framing::reframe_rect(world, cx - 3, top, cx + 3, bottom, false);
}

/// Rebuilds the `NetMessage.SendTileSquare(-1, …)` tail the C# grow bodies
/// send when `Main.netMode == 2`: `GrowTree` `WorldGen.cs:30551-30554`
/// `SendTileSquare(-1, i - 1, j - num2, 3, num2)`, the `GrowTreeWithSettings`
/// twin `:31145-31148` `(-1, checkedX - 1, num - num3, 3, num3)` and the
/// `GrowPalmTree` 1-wide tail `:27479` `(-1, i, num - num3, 1, num3)`. The
/// phase bodies return only the bool, so the caller recovers the rectangle
/// from the grown column: `y` is the cell the grow entry was handed (the
/// soil row for the grass arms, the sapling row for
/// `AttemptToGrowTreeFromSapling` — every sapling/trunk row is now the tree
/// kind). Returns `None` when no grown trunk stands there (a refused grow or
/// a non-tree cell).
pub fn grown_tree_tile_square(world: &World, i: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    let kind = [y - 1, y].into_iter().find_map(|row| {
        let t = world.tile(i, row)?;
        (t.active() && matches!(t.kind, 5 | 323 | 596 | 616 | 634 | 583..=589))
            .then_some(t.kind)
    })?;
    let seed_row = [y - 1, y].into_iter().find(|&row| {
        world
            .tile(i, row)
            .is_some_and(|t| t.active() && t.kind == kind)
    })?;
    let mut top = seed_row;
    while world
        .tile(i, top - 1)
        .is_some_and(|t| t.active() && t.kind == kind)
    {
        top -= 1;
    }
    let mut bottom = seed_row + 1;
    while world
        .tile(i, bottom)
        .is_some_and(|t| t.active() && t.kind == kind)
    {
        bottom += 1;
    }
    let height = bottom - top;
    if height <= 0 {
        return None;
    }
    // The palm tail is the 1-wide column at `x = i`; the GrowTree /
    // GrowTreeWithSettings tails are the 3-wide `x - 1` square.
    if kind == 323 {
        Some((i, top, 1, height))
    } else {
        Some((i - 1, top, 3, height))
    }
}

/// `WorldGen.GrowTreeSettings.Profiles.TryGetFromTreeId` (`:3898-3917`): the
/// tree tile kind to its profile (the gem trees 583-589, the sakura 596, the
/// willow 616, the ash 634).
fn profile_for_tree(kind: u16) -> Option<GrowTreeSettings> {
    Some(match kind {
        // `TryGetFromTreeId` (`:3897-3917`) — the per-kind gem profile (the
        // ground/wall delegates are shared, but the tree tile differs; the
        // old port returned RUBY for all seven).
        589 => GrowTreeSettings::GEM_TREE_AMBER,
        584 => GrowTreeSettings::GEM_TREE_AMETHYST,
        588 => GrowTreeSettings::GEM_TREE_DIAMOND,
        586 => GrowTreeSettings::GEM_TREE_EMERALD,
        587 => GrowTreeSettings::GEM_TREE_RUBY,
        585 => GrowTreeSettings::GEM_TREE_SAPPHIRE,
        583 => GrowTreeSettings::GEM_TREE_TOPAZ,
        596 => GrowTreeSettings::VANITY_TREE_SAKURA,
        616 => GrowTreeSettings::VANITY_TREE_WILLOW,
        634 => GrowTreeSettings::TREE_ASH,
        _ => return None,
    })
}

/// `WorldGen.TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`
/// (`:55356-55454`): the tree standing on the spread cell is re-grounded or
/// killed when the new floor type fails the tree's ground test — a forest
/// tree 5 survives only a grass/jungle/snow/mushroom ground, a palm 323 only
/// sand, and the profile trees their `GroundTest`'s kind.
///
/// The `!flag` switch (`:55398-55452`) runs the C7 `ConvertTreeAndGround`
/// cross-conversion arms (596/616 → 5/323 on a grass/sand floor, 5 → 323 on
/// sand, 323 → 5 on grass) and otherwise `KillTile`. The frame rolls and the
/// kill cascade draw from the caller's `genRand` stream (`rng`), like the
/// sibling `spread::try_kill_invalid_tree_above`; the worldgen entry points
/// that carry no live stream pass a seed-derived stand-in.
pub(crate) fn kill_invalid_tree_above(
    world: &mut World,
    i: i32,
    j: i32,
    new_floor: u16,
    rng: &mut crate::UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    if new_floor as usize >= crate::tiledata::TILE_COUNT {
        return;
    }
    // `InWorld(i, j, 2)` (`:55362`): reject within two tiles of any edge.
    if i < 2 || j < 2 || i >= world.width - 2 || j >= world.height - 2 {
        return;
    }
    let Some(t) = world.tile(i, j) else {
        return;
    };
    if !t.active() {
        return;
    }
    let Some(above) = world.tile(i, j - 1) else {
        return;
    };
    if !above.active() {
        return;
    }
    let tree_kind = above.kind;
    // `WorldGen.IsTreeType` (`:87887-87894`) is `TileID.Sets.IsATreeTrunk`
    // (`TileID.cs:487`), which includes the giant-mushroom trunk 72 — the
    // drawing set `is_tree` omits 72 (`tree.rs:20-22`).
    if !crate::tree::is_tree_trunk(tree_kind) && tree_kind != 323 {
        return;
    }
    // The C#'s `Conversion.Grass` (2/23/199/109/477/492) + `JungleGrass`
    // (60/661/662) + `Snow` (147) + `MushroomGrass` (70) sets — the port's
    // `SET_GRASS` is the first; the rest are the literal members (no port
    // sets carry them). `Sand` is the conversion-sand set.
    let grass_side = crate::tiledata::SET_GRASS.has(new_floor)
        || matches!(new_floor, 60 | 661 | 662 | 147 | 70);
    let sand_side = crate::tiledata::SET_CONVERSION_SAND.has(new_floor);
    let mut ground_ok = match tree_kind {
        5 => grass_side,
        323 => sand_side,
        _ => true,
    };
    if let Some(profile) = profile_for_tree(tree_kind) {
        ground_ok = profile.ground.test(new_floor);
    }
    if !ground_ok {
        // The `!flag` switch (`:55398-55452`): the cross-conversion arms, else
        // the plain kill, both drawing from the caller's stream.
        let new_tree: Option<u16> = match tree_kind {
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
            // `default:` (`:55402-55408`).
            _ => None,
        };
        if let Some(new_tree) = new_tree {
            crate::tree::convert_tree_and_ground(
                world,
                rng,
                i,
                j - 1,
                new_floor,
                tree_kind,
                new_tree,
                sink,
            );
        } else if let Some(kill) = crate::edit::kill_tile(world, i, j - 1, false, rng) {
            // `:55403` — the plain `KillTile` arm's record goes to the growth
            // sink at the kill point (the C# resolves its drops/FX inline).
            if let Some(sink) = sink.as_deref_mut() {
                sink.kill(world, rng, kill);
            }
        }
    }
}

/// `WallID.Sets.AllowsPlantsToGrow` (`WallID.cs:97`): the wall set
/// `DefaultTreeWallTest` (`WorldGen.cs:30562-30567`) reads — the vanity and
/// ash profiles' `WallTest`. Hand-transcribed (the generated tables carry
/// neither set). The overworld flower arm reads it too (`:60140`).
pub(super) fn allows_plants_to_grow(wall: u16) -> bool {
    ALLOWS_PLANTS_TO_GROW.contains(&wall)
}

pub(crate) const ALLOWS_PLANTS_TO_GROW: [u16; 27] = [
    0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317, 63, 64, 65, 66, 67, 68, 69, 81, 70,
    264, 268, 265, 74, 80,
];

/// `WorldGen.TryGrowingTreeByType` (`WorldGen.cs:30645-30688`): the
/// tree-tile → profile dispatch. The kind-5 arm is `GrowTree` (`:30650-
/// 30652`, W4-g42 G5 — the mushroom-grass trees the plants pass grows), the
/// kind-323 palm rides `grow_palm_tree`, the rest the settings profiles.
/// Generic over [`WorldGenRand`] so the worldgen plants pass dispatches on
/// the port's xorshift `Rng` / worldgen `UnifiedRandom`.
///
/// This wrapper is the WORLDGEN phase (`generating = true`); the runtime
/// growth ticks enter through [`try_growing_tree_by_type_runtime`]
/// (`generating = false`) so `GrowTree`'s tenthAnniversary paint roll fires.
pub fn try_growing_tree_by_type<R: WorldGenRand>(
    world: &mut World,
    tree_tile_type: u16,
    x: i32,
    y: i32,
    rng: &mut R,
) -> bool {
    // The worldgen plants pass (`isGeneratingOrLoadingWorld`).
    try_growing_tree_by_type_phase(world, tree_tile_type, x, y, 0, false, rng, true)
}

/// `WorldGen.TryGrowingTreeByType(type, x, y, treeHeightAddon, ignoreWalls)`
/// (`WorldGen.cs:30645-30688`) with an explicit `ignore_walls` — the
/// `DomeDungeonEntrance.DomeEntrance_TreeOnPillar` call (`ignoreWalls: true`,
/// `DomeDungeonEntrance.cs:558-562`). Worldgen phase (`generating = true`),
/// same as [`try_growing_tree_by_type`].
pub fn try_growing_tree_by_type_ext<R: WorldGenRand>(
    world: &mut World,
    tree_tile_type: u16,
    x: i32,
    y: i32,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut R,
) -> bool {
    try_growing_tree_by_type_phase(
        world,
        tree_tile_type,
        x,
        y,
        tree_height_addon,
        ignore_walls,
        rng,
        true,
    )
}

/// The runtime-phase [`try_growing_tree_by_type`] entry (`generating = false`):
/// the C# runtime tree rolls `genRand.Next(300) == 0 && TryGrowingTreeByType(5,
/// i, j)` (`WorldGen.cs:75334`, `:75555`) run with `isGeneratingOrLoadingWorld`
/// down, so `GrowTree`'s tenthAnniversary repaint and its `Next(1, 13)` draw
/// (`WorldGen.cs:30086-30089`) fire on the caller's live `Main.rand` stream.
pub(super) fn try_growing_tree_by_type_runtime(
    world: &mut World,
    tree_tile_type: u16,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    try_growing_tree_by_type_phase(world, tree_tile_type, x, y, 0, false, rng, false)
}

/// The phase-aware [`try_growing_tree_by_type`]: `generating` rides down into
/// the growth bodies so the tenthAnniversary paint roll only fires at runtime
/// (`!WorldGen.isGeneratingOrLoadingWorld`).
fn try_growing_tree_by_type_phase<R: WorldGenRand>(
    world: &mut World,
    tree_tile_type: u16,
    x: i32,
    y: i32,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut R,
    generating: bool,
) -> bool {
    let profile = match tree_tile_type {
        // `case 5: result = GrowTree(...)` (`:30650-30652`).
        5 => {
            return grow_tree_phase(world, x, y, tree_height_addon, ignore_walls, rng, generating)
        }
        587 => GrowTreeSettings::GEM_TREE_RUBY,
        588 => GrowTreeSettings::GEM_TREE_DIAMOND,
        583 => GrowTreeSettings::GEM_TREE_TOPAZ,
        584 => GrowTreeSettings::GEM_TREE_AMETHYST,
        589 => GrowTreeSettings::GEM_TREE_AMBER,
        586 => GrowTreeSettings::GEM_TREE_EMERALD,
        585 => GrowTreeSettings::GEM_TREE_SAPPHIRE,
        596 => GrowTreeSettings::VANITY_TREE_SAKURA,
        616 => GrowTreeSettings::VANITY_TREE_WILLOW,
        634 => GrowTreeSettings::TREE_ASH,
        // The palms ride their own port (`grow_palm_tree` below), not a
        // settings profile — the kind-20 styles 6-9 arm's target.
        323 => {
            return grow_palm_tree_phase(world, x, y, tree_height_addon, ignore_walls, rng, generating);
        }
        _ => return false,
    };
    grow_tree_with_settings_phase(
        world,
        x,
        y,
        profile,
        tree_height_addon,
        ignore_walls,
        rng,
        generating,
    )
}

/// `WorldGen.GrowTreeWithSettings` (`WorldGen.cs:30690-31150`): the
/// settings-driven tree grow — the sapling-stack walk, the liquid/ground/
/// wall gates, the height roll, the trunk frame table (the `num5` branch
/// shapes with the `num4` column pick, the left/right branch arms), the
/// side-ground caps and the top cap, closing with `RangeFrame`. The
/// `TreeHeightAddon`/`ignoreWalls` thread into the height roll and the wall
/// gate (`:30690`);
/// the errorWorld height arm (`:30722-30725`) and the profile `WallTest`
/// delegates are verbatim (W4-g42 tail). The tenthAnniversary paint roll
/// (`:30715-30719`) runs only for the runtime callers that reach
/// [`grow_tree_with_settings_phase`] with `generating = false`, and only for
/// the sakura/willow profiles (596/616).
pub fn grow_tree_with_settings<R: WorldGenRand>(
    world: &mut World,
    checked_x: i32,
    checked_y: i32,
    settings: GrowTreeSettings,
    rng: &mut R,
) -> bool {
    // The worldgen plants pass (`isGeneratingOrLoadingWorld`); the C# default
    // args.
    grow_tree_with_settings_phase(world, checked_x, checked_y, settings, 0, false, rng, true)
}

/// The phase-aware [`grow_tree_with_settings`] (`generating` =
/// `WorldGen.isGeneratingOrLoadingWorld`). `tree_height_addon`/`ignore_walls`
/// are `GrowTreeWithSettings(..., treeHeightAddon, ignoreWalls)` (`:30690`).
fn grow_tree_with_settings_phase<R: WorldGenRand>(
    world: &mut World,
    checked_x: i32,
    checked_y: i32,
    settings: GrowTreeSettings,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut R,
    generating: bool,
) -> bool {
    // The sapling stack walk (`:30692-30695`).
    let mut num = checked_y;
    while world.tile(checked_x, checked_y).is_some_and(|t| t.active())
        && world
            .tile(checked_x, num)
            .is_some_and(|t| t.kind == settings.sapling_tile_type)
    {
        num += 1;
    }
    // The liquid gate (`:30697-30700`): the three cells above the ground.
    for dx in [-1i32, 0, 1] {
        if world
            .tile(checked_x + dx, num - 1)
            .is_some_and(|t| t.liquid != 0)
        {
            return false;
        }
    }
    // The ground tile (`:30701-30705`): `nactive()` (the active bit set, the
    // inActive bit clear), unsloped, no half-brick.
    let ground = match world.tile(checked_x, num) {
        Some(t) if t.active() && !t.inactive() && !t.half_brick() && t.slope() == 0 => t,
        _ => return false,
    };
    // The wall test (`:30706-30710`) — the profile's `WallTest` delegate
    // (`GemTreeWallTest` for the gem profiles, `DefaultTreeWallTest` for the
    // vanity/ash ones; W4-g42 tail — the old port ran the default set for
    // every profile, refusing gem saplings against the stone-wall family).
    let wall_ok = ignore_walls
        || world
            .tile(checked_x, num - 1)
            .is_some_and(|t| settings.wall.test(t.wall));
    if !settings.ground.test(ground.kind) || !wall_ok {
        return false;
    }
    // The side grounds (`:30711-30714`): at least one must be tree soil.
    let side_soil = |dx: i32| {
        world
            .tile(checked_x + dx, num)
            .is_some_and(|t| t.active() && settings.ground.test(t.kind))
    };
    if !side_soil(-1) && !side_soil(1) {
        return false;
    }
    // `BlockColorAndCoating` (`:30715`): the ground's paint rides onto every
    // written tile. The tenthAnniversary colour roll (`:30715-30719`) is
    // seed-gated, runtime-only (`!isGeneratingOrLoadingWorld`) and limited to
    // the sakura/willow profiles.
    let tenth = (settings.tree_tile_type == 596 || settings.tree_tile_type == 616)
        && world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && ((!world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
            && !world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE))
            || world.seeds.contains(crate::seeds::SeedFlags::REMIX));
    let paint = tree_paint(ground.paint(), rng, generating, tenth);
    // The `BlockColorAndCoating` source cell (`:30715`).
    let src = world.index(checked_x, num);
    // The height roll (`:30720-30725`): `Next(min, max+1) + addon`, then the
    // errorWorld re-roll — `Next(errorWorldAdjustment(2.0)) == 0` picks
    // `Next(3, 15)` below the surface line or `Next(3, 50)` above it
    // (W4-g42 tail; the addon is the fertilizer call's `treeHeightAddon`).
    let mut num3 = rng.next_range(settings.tree_height_min, settings.tree_height_max + 1)
        + tree_height_addon;
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        let active = crate::seeds::active_secret_seed_count(world.micro_seeds);
        // `Variations.errorWorldAdjustment(2.0)` (`WorldGen.cs:329-336`).
        let adj = if active < 1 { 4 } else { (2.0 * ((active + 3) / 4) as f64) as i32 };
        if rng.next(adj) == 0 {
            num3 = if (checked_y as f64) < world.world_surface {
                rng.next_range(3, 50)
            } else {
                rng.next_range(3, 15)
            };
        }
    }
    // The clear box (`:30726-30730`).
    if !empty_tile_check(
        world,
        checked_x - 2,
        checked_x + 2,
        num - (num3 + settings.tree_top_padding_needed),
        num - 1,
        Some(20),
    ) {
        return false;
    }
    // The trunk loop (`:30734-30988`).
    let mut left_branch = false;
    let mut right_branch = false;
    for i in num - num3..num {
        let num4 = rng.next_max(3);
        let mut num5 = rng.next_max(10);
        if i == num - 1 || i == num - num3 {
            num5 = 0;
        }
        // The re-roll guard (`:30746-30749`): a shape that repeats the same
        // side re-rolls until it picks another.
        while (num5 == 5 || num5 == 7) && left_branch || (num5 == 6 || num5 == 7) && right_branch {
            num5 = rng.next_max(10);
        }
        left_branch = num5 == 5 || num5 == 7;
        right_branch = num5 == 6 || num5 == 7;
        // The trunk cell's frames (`:30760-30896`): the shape table.
        let (fx, fy) = match num5 {
            1 => (0, 66 + 22 * num4),
            2 => (22, 22 * num4),
            3 => (44, 66 + 22 * num4),
            4 => (22, 66 + 22 * num4),
            5 => (88, 22 * num4),
            6 => (66, 66 + 22 * num4),
            7 => (110, 66 + 22 * num4),
            _ => (0, 22 * num4),
        };
        let idx = world.index(checked_x, i);
        super::copy_paint_and_coating(world, idx, src);
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.kind = settings.tree_tile_type;
        t.set_paint(paint);
        t.frame_x = fx as i16;
        t.frame_y = fy as i16;
        // The left branch arm (`:30899-30942`).
        if left_branch {
            let num4 = rng.next_max(3);
            let (fx, fy) = if rng.next_max(3) < 2 {
                (44, 198 + 22 * num4)
            } else {
                (66, 22 * num4)
            };
            let idx = world.index(checked_x - 1, i);
            super::copy_paint_and_coating(world, idx, src);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = settings.tree_tile_type;
            t.set_paint(paint);
            t.frame_x = fx as i16;
            t.frame_y = fy as i16;
        }
        // The right branch arm (`:30947-30987`).
        if right_branch {
            let num4 = rng.next_max(3);
            let (fx, fy) = if rng.next_max(3) < 2 {
                (66, 198 + 22 * num4)
            } else {
                (88, 66 + 22 * num4)
            };
            let idx = world.index(checked_x + 1, i);
            super::copy_paint_and_coating(world, idx, src);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = settings.tree_tile_type;
            t.set_paint(paint);
            t.frame_x = fx as i16;
            t.frame_y = fy as i16;
        }
    }
    // The side grounds (`:30991-31006`): `nactive()` + flat + tree-soil —
    // the ACTIVE neighbours seed the side caps (W4-g42 tail: the old port
    // read `!t.active()`, the inverted polarity, so the caps landed on the
    // wrong side of the roll).
    let side_ground = |dx: i32| {
        world.tile(checked_x + dx, num).is_some_and(|t| {
            t.active() && !t.inactive() && !t.half_brick() && t.slope() == 0 && is_tile_type_fit_for_tree(t.kind)
        })
    };
    let mut flag4 = side_ground(-1);
    let mut flag5 = side_ground(1);
    if rng.next_max(3) == 0 {
        flag4 = false;
    }
    if rng.next_max(3) == 0 {
        flag5 = false;
    }
    // The side caps (`:31007-31050`).
    if flag5 {
        let num4 = rng.next_max(3);
        write_tree_frame(world, checked_x + 1, num - 1, settings.tree_tile_type, paint, 22, 132 + 22 * num4, src);
    }
    if flag4 {
        let num4 = rng.next_max(3);
        write_tree_frame(world, checked_x - 1, num - 1, settings.tree_tile_type, paint, 44, 132 + 22 * num4, src);
    }
    // The centre cap (`:31052-31105`).
    let num4 = rng.next_max(3);
    let (fx, fy) = if flag4 && flag5 {
        (88, 132 + 22 * num4)
    } else if flag4 {
        (0, 132 + 22 * num4)
    } else if flag5 {
        (66, 132 + 22 * num4)
    } else {
        (0, 132 + 22 * num4) // the vanilla else-if chain leaves the cell untouched — the port writes nothing
    };
    if flag4 || flag5 {
        write_tree_frame(world, checked_x, num - 1, settings.tree_tile_type, paint, fx, fy, src);
    }
    // The top cap (`:31106-31143`): the `Next(13)` gate draws FIRST, then the
    // taken branch's `Next(3)` column pick (W4-g42 tail: the old port drew
    // the column before the gate — one draw of the wrong modulus early).
    let canopy = rng.next_max(13) != 0;
    let num4 = rng.next_max(3);
    let (fx, fy) = if canopy {
        (22, 198 + 22 * num4)
    } else {
        (0, 198 + 22 * num4)
    };
    write_tree_frame(world, checked_x, num - num3, settings.tree_tile_type, paint, fx, fy, src);
    // The frame-important boot bit for the grown tree kind (the `grow_tree`
    // precedent — the runtime kill cascade / framer must recognise the tile).
    if world.frame_important.len() <= settings.tree_tile_type as usize {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[settings.tree_tile_type as usize] = true;
    // `RangeFrame(checkedX - 2, num - num3 - 1, checkedX + 2, num + 1)`
    // (`WorldGen.cs:31144`) — the exact trunk rectangle
    // `[num - num3 - 2, num + 2] × [checked_x - 3, checked_x + 3]`
    // (reset false, no draw).
    reframe_tree_span(world, checked_x, num - num3 - 2, num + 2);
    true
}

/// One tree cell's write — `UseBlockColors(cache)` + the frame pair.
fn write_tree_frame(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    paint: u8,
    fx: i32,
    fy: i32,
    src: usize,
) {
    let idx = world.index(x, y);
    // `UseBlockColors(cache)` (`:30904`/`:30950`/`:31011`/`:31033`): the
    // cache colour below plus the ground's Glow/Echo coating.
    super::copy_paint_and_coating(world, idx, src);
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = kind;
    t.set_paint(paint);
    t.frame_x = fx as i16;
    t.frame_y = fy as i16;
}

/// `WorldGen.GrowPalmTree` (`WorldGen.cs:27391-27481`) — the palm trunk on
/// tile 323 (the kind-20 styles 6-9 sapling arm's target). The twin port
/// `worldgen::ocean::grow_palm_tree` rides the worldgen `Rng` stream
/// (`oceancave`/`AddTrees`); the growth pass rides its own `UnifiedRandom`
/// (the C# `genRand`), so the arm is ported locally here (the
/// `growth::spread_grass` / `evil::spread_grass` precedent) — same maths,
/// same frame table.
///
/// `treeHeightAddon`/`ignoreWalls` thread into the height roll, the clear box
/// and the wall gate (`:27428/27437/27419`); `RangeFrame` runs at the tail
/// through [`reframe_tree_span`] and the `NetMessage` closing arm is MP's job
/// (the `grow_tree` convention). The lean walk's `num5 != num4`
/// gate (`:27462`) is verbatim (W4-g42 tail). The tenthAnniversary paint roll
/// (`:27408-27412`) draws BEFORE the ground gate (`:27415-27418`), so a palm
/// refused on an invalid ground still burns its `Next(1, 13)` draw (c3059);
/// it runs only for the runtime callers that reach [`grow_palm_tree_phase`]
/// with `generating = false`.
pub fn grow_palm_tree<R: WorldGenRand>(world: &mut World, i: i32, y: i32, rng: &mut R) -> bool {
    // The worldgen plants pass (`isGeneratingOrLoadingWorld`); the C# default
    // args.
    grow_palm_tree_phase(world, i, y, 0, false, rng, true)
}

/// The phase-aware [`grow_palm_tree`] (`generating` =
/// `WorldGen.isGeneratingOrLoadingWorld`). `tree_height_addon`/`ignore_walls`
/// are `GrowPalmTree(..., treeHeightAddon, ignoreWalls)` (`:27391`).
fn grow_palm_tree_phase<R: WorldGenRand>(
    world: &mut World,
    i: i32,
    y: i32,
    tree_height_addon: i32,
    ignore_walls: bool,
    rng: &mut R,
    generating: bool,
) -> bool {
    if i < 0 || y < 0 || i >= world.width || y >= world.height {
        return false;
    }
    let mut num = y;
    // The 20-walk (`:27124-27129`).
    while world
        .tile(i, num)
        .is_some_and(|t| t.active() && t.kind == 20)
    {
        num += 1;
        if world.tile(i, num).is_none() {
            return false;
        }
    }
    let Some(ground) = world.tile(i, num) else {
        return false;
    };
    // `TileColorCache cache = Main.tile[i, num].BlockColorAndCoating()` and the
    // tenthAnniversary colour roll (`:27408-27412`) run BEFORE the ground gate
    // (`:27413-27418` `if (!tile.active() || tile.halfBrick() || tile.slope() != 0)
    // return false;`): runtime-only (`!isGeneratingOrLoadingWorld`), with no
    // seed gate beyond the flag, so a failed palm still burns the
    // `Next(1, 13)` draw (c3059).
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let paint = tree_paint(ground.paint(), rng, generating, tenth);
    if !ground.active() || ground.half_brick() || ground.slope() != 0 {
        return false;
    }
    // The `BlockColorAndCoating` source cell (`:27408`).
    let src = world.index(i, num);
    // The wall test + the liquid gate (`:27142-27146`); `ignoreWalls ||
    // DefaultTreeWallTest` (`:27419`).
    let wall_ok = ignore_walls
        || world
            .tile(i, num - 1)
            .is_some_and(|t| ALLOWS_PLANTS_TO_GROW.contains(&t.wall));
    if world.tile(i, num - 1).is_some_and(|t| t.liquid != 0) || !wall_ok {
        return false;
    }
    // The sand ground (`:27147-27149`).
    if !matches!(ground.kind, 53 | 234 | 116 | 112) {
        return false;
    }
    // The clear boxes (`:27150-27157`).
    if !empty_tile_check(world, i, i, num - 2, num - 1, Some(20)) {
        return false;
    }
    let num2 = 20 + tree_height_addon;
    if !empty_tile_check(world, i - 1, i + 1, num - num2, num - 3, Some(20)) {
        return false;
    }
    // The height roll and the lean (`:27158-27159`).
    let num3 = rng.next_range(10, 21) + tree_height_addon;
    let num4 = rng.next_range(-8, 9) * 2;
    let mut num5: i16 = 0;
    for j in 0..num3 {
        if j == 0 {
            // The base (`:27168-27176`): the 66-column, the straight frameY.
            let idx = world.index(i, num - 1);
            super::copy_paint_and_coating(world, idx, src);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = 323;
            t.set_paint(paint);
            t.frame_x = 66;
            t.frame_y = 0;
            continue;
        }
        if j == num3 - 1 {
            // The top (`:27177-27185`): the 22·Next(4, 7) column.
            let fx = 22 * rng.next_range(4, 7);
            let idx = world.index(i, num - 1 - j);
            super::copy_paint_and_coating(world, idx, src);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = 323;
            t.set_paint(paint);
            t.frame_x = fx as i16;
            t.frame_y = num5;
            continue;
        }
        // The middle (`:27185-27198`): the lean advance first, then the
        // 22·Next(0, 3) column — the vanilla draw order. The whole lean walk
        // sits behind `num5 != num4` (`:27185`, W4-g42 tail — the old port
        // omitted the gate, so a palm that reached its target lean kept
        // drawing the Next(13)/Next(9)/Next(5) rolls every middle row).
        if num5 != num4 as i16 {
            // The lean walk (`:27187-27192`): the decompiled guard is an
            // always-true chain (`… || true`), so the advance fires whenever
            // the fraction `j / num3` is at or above 0.25 — the `Next(13)` /
            // `Next(9)` / `Next(5)` draws stay in their short-circuit order
            // (they advance while the branch's rolls happen in vanilla).
            let num6 = j as f64 / num3 as f64;
            if num6 >= 0.25 {
                let mut done = false;
                if num6 < 0.5 && rng.next_max(13) == 0 {
                    done = true;
                }
                if !done && num6 < 0.7 && rng.next_max(9) == 0 {
                    done = true;
                }
                if !done && !(num6 < 0.95) {
                    done = true;
                }
                if !done && rng.next_max(5) != 0 {
                    done = true;
                }
                // the trailing `|| true` — the group is always true.
                num5 += (num4.signum() * 2) as i16;
            }
        }
            let fx = 22 * rng.next_range(0, 3);
            let idx = world.index(i, num - 1 - j);
            super::copy_paint_and_coating(world, idx, src);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = 323;
            t.set_paint(paint);
            t.frame_x = fx as i16;
            t.frame_y = num5;
        }
    // The frame-important boot bit for the palm kind MUST be set before the
    // reframe below (`Main.tileFrameImportant[323] = true`, `Main.cs:8010` —
    // the `grow_tree`/`grow_tree_with_settings` precedent). Vanilla honours
    // the static from boot, so `TileFrame` returns at the `tileFrameImportant`
    // gate (`WorldGen.cs:82862-82868`) and the explicit palm frames survive
    // the `RangeFrame`; a bare `World::new` world carries no boot mirror
    // (`worldgen::pipeline::boot_statics` / the `.wld` load fill it), so
    // without the bit `reframe_tree_span` autotiles the just-written trunk.
    if world.frame_important.len() <= 323 {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[323] = true;
    // `RangeFrame(i - 2, num - num3 - 1, i + 2, num + 1)` (`:27478`): the
    // closing reframe every other grow performs (the C# loop's own
    // x-3..=x+3 / y=(num-num3-2)..=(num+2) rectangle).
    reframe_tree_span(world, i, num - num3 - 2, num + 2);
    true
}

/// `WorldGen.GrowShroom` (`WorldGen.cs:31604-31666`), verbatim (W4-g42 G5):
/// the giant glowing-mushroom tree — tile-72 trunk on the 18 px grid, the
/// `Next(4, 11)` height, the three-cell lava gate (the C# reads `i-1` TWICE
/// — the middle-cell check is a decompile typo, kept), the mushroom-grass
/// ground + both-side-70 + wall-0 gate, the two `EmptyTileCheck(…, 71)`
/// boxes, the gen-time `Next(3) != 0` slope flatten, then the trunk column
/// (`Next(3)` frameY per cell) and the cap (`Next(3)` frameY at frameX 36).
///
/// Census fact (research/12j-g42): `GrowShroom` has ZERO callers in the whole
/// decompile — a dead-code vanilla helper in 1.4.5.8. The gen-time mushroom
/// "trees" are tile-5 trunks on grass 70 (`grow_tree`); tile 72 arises from
/// the runtime framer (`TileFrame case 72`, `:85837-85874`). Ported verbatim
/// and wired into nothing (the faithful state); the witnesses pin its draws.
/// `isGeneratingOrLoadingWorld` is true at the port's worldgen call sites;
/// the runtime path (no caller today) would pass false — the parameter keeps
/// the C# shape. `RangeFrame` runs at the tail through [`reframe_tree_span`];
/// the `NetMessage` close arm is MP-only.
pub fn grow_shroom<R: WorldGenRand>(
    world: &mut World,
    i: i32,
    y: i32,
    rng: &mut R,
    generating: bool,
) -> bool {
    // The lava gate (`:31303-31306`) — `anyLava()` on (i-1, y-1) twice and
    // (i+1, y-1); the middle cell is never read (the decompile typo).
    let lava_at = |dx: i32| {
        world
            .tile(i + dx, y - 1)
            .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
    };
    if lava_at(-1) || lava_at(-1) || lava_at(1) {
        return false;
    }
    // The ground gate (`:31307`): nactive 70, wall-0 above, both sides
    // active 70, the two 71-ignore clear boxes.
    let ground_ok = world.tile(i, y).is_some_and(|t| {
        t.active() && !t.inactive() && t.kind == 70
    });
    let wall0 = world.tile(i, y - 1).is_some_and(|t| t.wall == 0);
    let side70 = |dx: i32| {
        world.tile(i + dx, y).is_some_and(|t| t.active() && t.kind == 70)
    };
    if !ground_ok
        || !wall0
        || !side70(-1)
        || !side70(1)
        || !empty_tile_check(world, i - 2, i + 2, y - 13, y - 3, Some(71))
        || !empty_tile_check(world, i - 1, i + 1, y - 3, y - 1, Some(71))
    {
        return false;
    }
    // The gen-time slope flatten (`:31309-31313`): `Next(3) != 0` clears the
    // ground's half-brick/slope (the draw happens only when generating).
    if generating && rng.next(3) != 0 {
        if let Some(t) = world.tile_mut(i, y) {
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.set_slope(0);
        }
    }
    // The flat re-check (`:31314`).
    if world.tile(i, y).is_some_and(|t| t.half_brick() || t.slope() != 0) {
        return false;
    }
    // The trunk (`:31316-31338`): `num = Next(4, 11)`, j = y-num ..< y.
    let num = rng.range(4, 11);
    for j in (y - num)..y {
        let num2 = rng.next(3);
        let fy = (num2 * 18) as i16;
        if i < 0 || j < 0 || i >= world.width || j >= world.height {
            continue;
        }
        let idx = world.index(i, j);
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.kind = 72;
        t.frame_x = 0;
        t.frame_y = fy;
    }
    // The cap (`:31339-31353`): frameX 36, frameY = Next(3) * 18.
    let num3 = rng.next(3);
    let cap_y = y - num;
    if i >= 0 && cap_y >= 0 && i < world.width && cap_y < world.height {
        let idx = world.index(i, cap_y);
        let t = &mut world.tiles[idx];
        t.frame_x = 36;
        t.frame_y = (num3 * 18) as i16;
    }
    // The frame-important boot bit (`Main.tileFrameImportant[72]`, the
    // `grow_tree`/`grow_palm_tree` precedent) MUST precede the reframe so the
    // explicit trunk frames survive the `TileFrame` walk (a bare `World::new`
    // world carries no boot mirror).
    if world.frame_important.len() <= 72 {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[72] = true;
    // `RangeFrame(i - 2, y - num - 1, i + 2, y + 1)` (`WorldGen.cs:31657`):
    // the exact rectangle `[y - num - 2, y + 2] × [i - 3, i + 3]` (c3060).
    reframe_tree_span(world, i, y - num - 2, y + 2);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::test_fixtures::{put, world};

    #[test]
    fn test_spread_1_sapling_grows_a_tree_with_the_gates() {
        // `GrowTree` (:30069-30560): the sapling stack walk, the liquid
        // gate, the soil + neighbour checks, the clear box, then the trunk
        // plants over the sapling.
        let mut w = world();
        put(&mut w, 100, 200, 2, 0); // the grass
        put(&mut w, 101, 200, 2, 0); // the neighbour soil
        put(&mut w, 100, 199, 20, 0); // the sapling
        let mut rng = UnifiedRandom::new(7);
        assert!(attempt_grow_tree_from_sapling(&mut w, 100, 199, false, &mut rng));
        assert!(w.tile(100, 199).is_some_and(|t| t.kind == 5), "the trunk over the sapling");
        let trunk = (0..20).filter(|&dy| {
            w.tile(100, 199 - dy).is_some_and(|t| t.active() && t.kind == 5)
        }).count();
        assert!(trunk >= 5, "the trunk height in the Next(5,17) band: {trunk}");
        // The liquid gate: a flooded neighbour refuses.
        let mut w = world();
        put(&mut w, 100, 200, 2, 0);
        put(&mut w, 101, 200, 2, 0);
        put(&mut w, 100, 199, 20, 0);
        let i = w.index(101, 199);
        w.tiles[i].liquid = 255;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(7);
        assert!(!attempt_grow_tree_from_sapling(&mut w, 100, 199, false, &mut rng));
    }

    #[test]
    fn the_palm_sapling_grows_the_leaning_trunk() {
        // `AttemptToGrowTreeFromSapling`'s style-6-9 arm (`:73643-73652`) →
        // `TryGrowingTreeByType(323)` → `GrowPalmTree` (`:27391-27481`): the
        // sand ground, the 10-20 height roll, the base 66-column, the top
        // 22·Next(4,7) column and the lean walk's frameY offsets.
        let mut w = world();
        for dx in -3i32..=3 {
            put(&mut w, 100 + dx, 220, 53, 0);
        }
        put(&mut w, 100, 219, 20, 6 * 54); // the style-6 sapling frame
        let mut rng = UnifiedRandom::new(11);
        let grew = attempt_grow_tree_from_sapling(&mut w, 100, 219, false, &mut rng);
        assert!(grew, "the palm sapling grows on sand");
        assert!(
            w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 323 && t.frame_x == 66),
            "the base wrote the 66-column palm"
        );
        let trunk: Vec<(i16, i16)> = (195..=219)
            .filter(|&row| w.tile(100, row).is_some_and(|t| t.active() && t.kind == 323))
            .map(|row| {
                let t = w.tile(100, row).unwrap();
                (t.frame_x, t.frame_y)
            })
            .collect();
        assert!(
            (10..=20).contains(&trunk.len()),
            "the trunk spans the height roll ({})",
            trunk.len()
        );
        let top = trunk[0];
        assert!(matches!(top.0, 88 | 110 | 132), "the top column {top:?}");
        // The lean walk (`:27438-27476`): `num4 = Next(-8, 9) * 2`, then
        // `num5 += sign(num4) * 2` per segment. Re-derive the target from a
        // fresh oracle: `attempt_grow_tree_from_sapling` passes addon 0 and
        // the tenthAnniversary paint roll draws nothing (no seed), so the
        // first two draws ARE the height then the lean.
        let mut oracle = UnifiedRandom::new(11);
        let _height = oracle.next_range(10, 21);
        let lean = oracle.next_range(-8, 9) * 2;
        let base = *trunk.last().unwrap();
        assert_eq!(base.1, 0, "the base frameY is the walk's start");
        assert!(
            trunk.iter().all(|(_, fy)| *fy % 2 == 0 && (-16..=16).contains(fy)),
            "every frameY is an even ±16 lean: {trunk:?}"
        );
        // The base (the last cell) writes frameY 0, so the per-segment check
        // covers the trunk above it only.
        for pair in trunk[..trunk.len() - 1].windows(2) {
            assert!(
                (pair[1].1 - pair[0].1).abs() <= 2,
                "the lean advances at most ±2 per segment: {pair:?}"
            );
        }
        if lean != 0 {
            assert!(
                trunk.iter().any(|(_, fy)| *fy != 0),
                "the lean walk moved (target {lean})"
            );
            assert_eq!(top.1.signum(), lean.signum() as i16, "the lean direction");
        } else {
            assert!(trunk.iter().all(|(_, fy)| *fy == 0), "a zero lean holds 0");
        }
    }

    #[test]
    fn the_palm_sapling_refuses_the_wrong_ground() {
        // A sapling over non-sand ground never grows a palm (the ground
        // test at `:27424-27427`).
        let mut w = world();
        for dx in -3i32..=3 {
            put(&mut w, 100 + dx, 220, 2, 0); // forest grass, not sand
        }
        put(&mut w, 100, 219, 20, 6 * 54);
        let mut rng = UnifiedRandom::new(11);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w, 100, 219, false, &mut rng),
            "the non-sand ground refuses the palm"
        );
    }

    #[test]
    fn the_sakura_sapling_grows_the_vanity_tree() {
        // `AttemptToGrowTreeFromSapling`'s 595 arm (`:73666-73678`) →
        // `GrowTreeWithSettings` with the Sakura profile (`:3828`): the
        // trunk grows the tree tile 596 with the profile's frame table,
        // gated by the ground test (the Conversion.Grass set minus the
        // 23/199 pair), the wall test, the side soil, the clear box and
        // the height roll.
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 210, 2, 0); // the forest grass
        }
        put(&mut w, 100, 209, 595, 0); // the sapling stack's top
        let mut rng = UnifiedRandom::new(11);
        let grew = attempt_grow_tree_from_sapling(&mut w, 100, 209, false, &mut rng);
        assert!(grew, "the sakura grows (the gates pass)");
        assert!(
            w.tile(100, 209).is_some_and(|t| t.active() && t.kind == 596),
            "the trunk wrote the sakura tile 596"
        );
        // The trunk spans the 7-12 height roll upward from the ground row.
        let trunk = (195..=210)
            .filter(|&row| w.tile(100, row).is_some_and(|t| t.active() && t.kind == 596))
            .count();
        assert!((7..=12).contains(&trunk), "the trunk spans the height roll ({trunk})");
    }

    #[test]
    fn the_sapling_gates_refuse_the_wrong_ground() {
        // A sapling on non-soil ground never grows (the ground test).
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 210, 1, 0); // plain dirt — not in TREE_SOILS
        }
        put(&mut w, 100, 209, 615, 0); // the willow sapling
        let mut rng = UnifiedRandom::new(11);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w, 100, 209, false, &mut rng),
            "the non-soil ground refuses"
        );
        // A blocked clear box (a tile inside the height window) refuses too.
        // The ground is FOREST GRASS 2 on purpose: the willow's vanity ground
        // test (`Conversion.Grass` minus 23/199) accepts it, so the refusal
        // below has to come from `EmptyTileCheck` (`:30727`). With the jungle
        // grass 60 the old case used, the ground test already refused and the
        // box was never read (the case duplicated the dirt-1 one above).
        let mut w2 = world();
        for dx in -2i32..=2 {
            put(&mut w2, 100 + dx, 210, 2, 0);
        }
        put(&mut w2, 100, 209, 615, 0);
        put(&mut w2, 100, 205, 1, 0); // the blocker inside the box
        let mut rng2 = UnifiedRandom::new(11);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w2, 100, 209, false, &mut rng2),
            "the occupied clear box refuses"
        );
        // The jungle-grass 60 row is the GROUND-TEST negative instead: it is
        // not in `VanityTreeGroundTest` (`:30619-30630`), so the willow
        // refuses it with a fully clear box.
        let mut w3 = world();
        for dx in -2i32..=2 {
            put(&mut w3, 100 + dx, 210, 60, 0);
        }
        put(&mut w3, 100, 209, 615, 0);
        let mut rng3 = UnifiedRandom::new(11);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w3, 100, 209, false, &mut rng3),
            "the jungle-grass 60 ground fails the willow's vanity ground test"
        );
    }

    /// F056 / a15-100 (`WorldGen.cs:30086-30089`): the runtime tree roll runs
    /// with `isGeneratingOrLoadingWorld` down, so `GrowTree`'s tenthAnniversary
    /// repaint draws `genRand.Next(1, 13)` before the height roll, while the
    /// public worldgen wrappers keep `generating = true` (no repaint draw).
    #[test]
    fn runtime_growth_entries_fire_the_tenth_anniversary_paint_roll() {
        let seed = 7i32;
        let mut oracle = UnifiedRandom::new(seed);
        let expected_paint = (1 + oracle.next_max(12)) as u8;
        // The direct runtime entry (`growth.rs`/`grass.rs` tree arms).
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 200, 2, 0);
        }
        put(&mut w, 100, 199, 20, 0);
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            grow_tree_runtime(&mut w, 100, 199, &mut rng),
            "the runtime grow_tree entry grows the tree"
        );
        assert_eq!(
            w.tile(100, 199).map(|t| t.paint()),
            Some(expected_paint),
            "the runtime entry took the tenthAnniversary repaint draw"
        );
        // The dispatch runtime entry (`Next(300)`/`Next(500)`/`Next(250)`
        // rolls call `TryGrowingTreeByType(5, …)`).
        let mut w2 = world();
        w2.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        for dx in -2i32..=2 {
            put(&mut w2, 100 + dx, 200, 2, 0);
        }
        put(&mut w2, 100, 199, 20, 0);
        let mut rng2 = UnifiedRandom::new(seed);
        assert!(
            try_growing_tree_by_type_runtime(&mut w2, 5, 100, 199, &mut rng2),
            "the runtime dispatch entry grows the tree"
        );
        assert_eq!(
            w2.tile(100, 199).map(|t| t.paint()),
            Some(expected_paint),
            "the runtime dispatch entry took the tenthAnniversary repaint draw"
        );
        // The worldgen wrapper keeps `generating = true`: the paint stays the
        // ground's (0) and no repaint draw is spent.
        let mut w3 = world();
        w3.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        for dx in -2i32..=2 {
            put(&mut w3, 100 + dx, 200, 2, 0);
        }
        put(&mut w3, 100, 199, 20, 0);
        let mut rng3 = UnifiedRandom::new(seed);
        assert!(
            grow_tree(&mut w3, 100, 199, &mut rng3),
            "the worldgen wrapper still grows the tree"
        );
        assert_eq!(
            w3.tile(100, 199).map(|t| t.paint()),
            Some(0),
            "the worldgen wrapper skips the runtime-only repaint"
        );
    }

    /// W4-g42 G5: `TryGrowingTreeByType(5)` dispatches to `GrowTree`
    /// (`:30650-30652`) — the case the old port lacked (it returned false).
    /// A sapling on forest grass grows a tile-5 trunk through the dispatch.
    #[test]
    fn w4_g42_try_growing_tree_by_type_5_grows_the_vanilla_tree() {
        let mut w = world();
        put(&mut w, 100, 200, 2, 0); // the grass
        put(&mut w, 101, 200, 2, 0); // the neighbour soil
        put(&mut w, 100, 199, 20, 0); // the sapling
        let mut rng = UnifiedRandom::new(7);
        assert!(
            try_growing_tree_by_type(&mut w, 5, 100, 199, &mut rng),
            "the case-5 arm grows the tree"
        );
        assert!(
            w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 5),
            "the trunk over the sapling"
        );
        // The worldgen xorshift stream drives the same dispatch (the generic
        // seam the plants pass uses).
        let mut w2 = world();
        put(&mut w2, 100, 200, 2, 0);
        put(&mut w2, 101, 200, 2, 0);
        put(&mut w2, 100, 199, 20, 0);
        let mut xrng = crate::rng::Xorshift64(0x5EED);
        assert!(
            try_growing_tree_by_type(&mut w2, 5, 100, 199, &mut xrng),
            "the xorshift stream grows the tree too"
        );
    }

    /// W4-g42 G5: the tile-70 split-box clearance (`:30106-30113`) — a
    /// mushroom-grass ground with a blocker in the `j-2..j-1` strip's wide
    /// columns but a clear narrow strip + upper box still grows (the 70
    /// variant), where a forest grass with the same blocker refuses.
    #[test]
    fn w4_g42_the_mushroom_grass_split_box_clearance() {
        // The blocker at (i+2, j-2): inside the FULL box (i±2, j-num3..j-1)
        // but OUTSIDE the 70 variant's upper box (ends j-3) and narrow strip
        // (i±1). The 70 ground passes via the variant; grass 2 fails the full
        // box and has no variant.
        let grow_with = |ground: u16| -> bool {
            let mut w = world();
            for dx in -2i32..=2 {
                put(&mut w, 100 + dx, 200, ground, 0);
            }
            put(&mut w, 100, 199, 20, 0); // the sapling
            put(&mut w, 102, 198, 1, 0); // the blocker at (i+2, j-2)
            let mut rng = UnifiedRandom::new(7);
            grow_tree(&mut w, 100, 199, &mut rng)
        };
        assert!(grow_with(70), "the 70 split-box variant clears");
        assert!(!grow_with(2), "the forest grass full box refuses");
    }

    /// W4-g42 G5: `GrowShroom` (`:31604-31666`) - the tile-72 trunk on the
    /// 18 px grid, the `Next(4,11)` height, the cap at frameX 36. The gates:
    /// both-side-70 + wall-0 + the 71-ignore clear boxes.
    #[test]
    fn w4_g42_grow_shroom_grows_the_giant_mushroom() {
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 200, 70, 0); // the mushroom-grass ground row
        }
        let mut rng = UnifiedRandom::new(7);
        assert!(
            grow_shroom(&mut w, 100, 200, &mut rng, true),
            "the shroom grows on the 70 ground"
        );
        // The trunk: tile 72, frameX 0, frameY ∈ {0,18,36}, height 4..10.
        let trunk: Vec<(i16, i16)> = (185..200)
            .filter(|&row| w.tile(100, row).is_some_and(|t| t.active() && t.kind == 72))
            .map(|row| {
                let t = w.tile(100, row).unwrap();
                (t.frame_x, t.frame_y)
            })
            .collect();
        assert!((4..=10).contains(&trunk.len()), "the Next(4,11) height ({})", trunk.len());
        // The cap is the topmost trunk cell rewritten to frameX 36.
        let cap_row = 200 - trunk.len() as i32;
        let cap = w.tile(100, cap_row).unwrap();
        assert_eq!(cap.frame_x, 36, "the cap column");
        assert!(matches!(cap.frame_y, 0 | 18 | 36), "the cap frameY");
        // The cells below the cap keep frameX 0 and a valid frameY.
        for &(fx, fy) in trunk.iter().skip(1) {
            assert_eq!(fx, 0, "the trunk column");
            assert!(matches!(fy, 0 | 18 | 36), "the trunk frameY");
        }
    }

    /// W4-g42 G5: `GrowShroom`'s gates — a non-70 ground, a missing side-70,
    /// a wall above, or lava in the gate cells all refuse (no draws past the
    /// gate). The lava gate reads (i-1, y-1) TWICE (the decompile typo).
    #[test]
    fn w4_g42_grow_shroom_gates_refuse() {
        // Non-70 ground.
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 200, 2, 0);
        }
        let mut rng = UnifiedRandom::new(7);
        assert!(!grow_shroom(&mut w, 100, 200, &mut rng, true), "the grass ground refuses");
        // A missing side-70 (the right NEIGHBOUR i+1 is dirt; i+2 is not
        // read by the gate).
        let mut w2 = world();
        for dx in -2i32..=1 {
            put(&mut w2, 100 + dx, 200, 70, 0);
        }
        put(&mut w2, 101, 200, 2, 0);
        let mut rng2 = UnifiedRandom::new(7);
        assert!(!grow_shroom(&mut w2, 100, 200, &mut rng2, true), "the missing side-70 refuses");
        // Lava in the (i-1, y-1) gate cell.
        let mut w3 = world();
        for dx in -2i32..=2 {
            put(&mut w3, 100 + dx, 200, 70, 0);
        }
        let i = w3.index(99, 199);
        w3.tiles[i].liquid = 255;
        w3.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
        let mut rng3 = UnifiedRandom::new(7);
        assert!(!grow_shroom(&mut w3, 100, 200, &mut rng3, true), "the lava gate refuses");
        // A wall above the ground cell (`:31610`'s `tile[i, y-1].wall == 0`):
        // the gate's negative case — a port that dropped the wall test would
        // stay green without this fixture.
        let mut w4 = world();
        for dx in -2i32..=2 {
            put(&mut w4, 100 + dx, 200, 70, 0);
        }
        let wi = w4.index(100, 199);
        w4.tiles[wi].wall = 1;
        let mut rng4 = UnifiedRandom::new(7);
        assert!(!grow_shroom(&mut w4, 100, 200, &mut rng4, true), "the wall above refuses");
    }

    /// W4-g42 G5: the `EmptyTileCheck` 71-ignore arm tolerates 71-cells and
    /// rejects others (`:31756-31844`, the 71 arm `:31800-31808`); the
    /// sapling-ignore plant exemption (`:31810-31840`)
    /// tolerates the hardcoded plant list (`:31812-31838`).
    #[test]
    fn w4_g42_empty_tile_check_ignore_arms() {
        let mut w = world();
        // A 71-cell inside the box: the 71-ignore passes, the 20-ignore
        // (sapling) also passes via the plant exemption (71 is in the list).
        put(&mut w, 100, 190, 71, 0);
        assert!(empty_tile_check(&w, 99, 101, 189, 191, Some(71)), "71-ignore tolerates 71");
        assert!(empty_tile_check(&w, 99, 101, 189, 191, Some(20)), "the plant exemption tolerates 71");
        // A stone cell: both refuse.
        put(&mut w, 100, 190, 1, 0);
        assert!(!empty_tile_check(&w, 99, 101, 189, 191, Some(71)), "71-ignore rejects stone");
        assert!(!empty_tile_check(&w, 99, 101, 189, 191, Some(20)), "the sapling-ignore rejects stone");
        // The None (-1) ignore rejects everything active.
        assert!(!empty_tile_check(&w, 99, 101, 189, 191, None), "the -1 ignore rejects");
    }

    /// W4-g42 tail T1: the gem profiles' `WallTest` is `GemTreeWallTest`
    /// (`:30571-30604`, profile `WallTest` `:3754`), not the default set — a gem sapling with the
    /// dirt wall 2 behind it (in the gem set, NOT in `AllowsPlantsToGrow`)
    /// grows; a wall in neither set refuses. The old port ran the default set
    /// for every profile and refused the gem sapling against wall 2.
    #[test]
    fn w4_g42_tail_gem_wall_test_accepts_the_stone_wall_family() {
        let grow_with_wall = |wall: u16| -> bool {
            let mut w = world();
            for dx in -2i32..=2 {
                put(&mut w, 100 + dx, 210, 1, 0); // the stone ground (gem soil)
            }
            put(&mut w, 100, 209, 590, 0); // the gem sapling, style 0 (topaz)
            let i = w.index(100, 209);
            w.tiles[i].wall = wall; // the wall behind the tree (num-1)
            let mut rng = UnifiedRandom::new(7);
            attempt_grow_tree_from_sapling(&mut w, 100, 209, true, &mut rng)
        };
        assert!(grow_with_wall(2), "the dirt wall 2 is in GemTreeWallTest");
        assert!(grow_with_wall(54), "the stone wall 54 is in GemTreeWallTest");
        assert!(!grow_with_wall(1), "a wall in neither set refuses");
    }

    /// W4-g42 tail T10: the gem sapling's style switch (`:73692-73728`) keeps
    /// `num2 = 587` (ruby) for any style ≥ 7 — the old port's catch-all sent it
    /// to the amber 589. Style 6 → 589 (amber), style 7 → 587 (ruby).
    #[test]
    fn w4_g42_tail_gem_sapling_style_default_keeps_ruby() {
        let trunk_kind = |style: i16| -> u16 {
            let mut w = world();
            for dx in -2i32..=2 {
                put(&mut w, 100 + dx, 210, 1, 0);
            }
            put(&mut w, 100, 209, 590, style * 54);
            let mut rng = UnifiedRandom::new(7);
            attempt_grow_tree_from_sapling(&mut w, 100, 209, true, &mut rng);
            // The trunk base over the sapling carries the grown tree kind.
            w.tile(100, 209).map(|t| t.kind).unwrap_or(0)
        };
        assert_eq!(trunk_kind(6), 589, "style 6 → amber");
        assert_eq!(trunk_kind(7), 587, "style 7 keeps the ruby default");
        assert_eq!(trunk_kind(9), 587, "style 9 keeps the ruby default");
    }

    /// W4-g42 tail T8: the style-10 ash sapling arm returns the grow RESULT
    /// (`:73640-73642`, `return flag` at `:73665`), not a flat true — on ash grass 633 it
    /// grows the ash tree 634 and returns true; on a non-ash ground it returns
    /// false (the old port returned true regardless).
    #[test]
    fn w4_g42_tail_ash_sapling_returns_the_grow_result() {
        // Ash grass 633 ground → grows 634, returns true.
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 210, 633, 0);
        }
        put(&mut w, 100, 209, 20, 10 * 54); // the style-10 ash sapling
        let mut rng = UnifiedRandom::new(7);
        assert!(
            attempt_grow_tree_from_sapling(&mut w, 100, 209, false, &mut rng),
            "the ash sapling grows on ash grass"
        );
        assert!(w.tile(100, 209).is_some_and(|t| t.kind == 634), "the ash tree 634");
        // A non-ash ground (forest grass) → the ash ground test refuses, false.
        let mut w2 = world();
        for dx in -2i32..=2 {
            put(&mut w2, 100 + dx, 210, 2, 0);
        }
        put(&mut w2, 100, 209, 20, 10 * 54);
        let mut rng2 = UnifiedRandom::new(7);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w2, 100, 209, false, &mut rng2),
            "the ash sapling on forest grass returns false (not flat true)"
        );
    }

    /// W4-g42 tail T2/T3/T6: a gem sapling on stone with ACTIVE stone
    /// neighbours grows the gem tree (the side-soil neighbour gate reads raw
    /// `active()`, `:30711`; the ground gate reads `nactive()`, `:30702`) and
    /// the booted `tileFrameImportant` mirror stays equal to the static table.
    #[test]
    fn w4_g42_tail_gem_tree_grows_and_boots_frame_important() {
        let mut w = world();
        // A loaded / generated world mirrors the static `Main.tileFrameImportant`
        // table (`wld/mod.rs:479-480`, `:1082-1083`); snapshot the mirror so the
        // grow must leave the static truth untouched (C# grows never write it).
        w.frame_important = (0..crate::tiledata::TILE_COUNT)
            .map(|kind| crate::tileobject::frame_important(kind as u16))
            .collect();
        let important_before = w.frame_important.clone();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 210, 1, 0); // active stone ground + neighbours
        }
        put(&mut w, 100, 209, 590, 4 * 54); // style 4 → ruby 587
        let mut rng = UnifiedRandom::new(7);
        assert!(
            attempt_grow_tree_from_sapling(&mut w, 100, 209, true, &mut rng),
            "the gem sapling grows on active stone"
        );
        assert!(w.tile(100, 209).is_some_and(|t| t.kind == 587), "the ruby tree 587");
        // The C# truth is the static table (`tileFrameImportant[583-589] =
        // true`, `Main.cs:8046-8052`; 596/616/634 at `:8057/8060/8061`), which
        // `wld/mod.rs:479-480` / `:1082-1083` mirror into the world. C# grows
        // never write `tileFrameImportant`, so pin the mirror unchanged by the
        // grow and equal to the registry. The set is `TileID.Sets.IsATreeTrunk`
        // (583-589/596/616/634).
        assert_eq!(
            w.frame_important, important_before,
            "growth leaves the static tileFrameImportant mirror unchanged"
        );
        for kind in [583u16, 584, 585, 586, 587, 588, 589, 596, 616, 634] {
            assert_eq!(
                w.frame_important.get(kind as usize).copied().unwrap_or(false),
                crate::tileobject::frame_important(kind),
                "the world mirror equals the registry tileFrameImportant[{kind}]"
            );
        }
        // An actuated (inactive) ground refuses (`nactive()` is false).
        let mut w2 = world();
        for dx in -2i32..=2 {
            put(&mut w2, 100 + dx, 210, 1, 0);
        }
        let gi = w2.index(100, 210);
        w2.tiles[gi].flags |= crate::tile::FLAG_INACTIVE;
        put(&mut w2, 100, 209, 590, 4 * 54);
        let mut rng2 = UnifiedRandom::new(7);
        assert!(
            !attempt_grow_tree_from_sapling(&mut w2, 100, 209, true, &mut rng2),
            "the actuated ground refuses (nactive is false)"
        );
        // Actuated (inactive) side-soil neighbours still pass the neighbour gate
        // (`active()`, `:30711`), unlike the nactive() ground gate; the later
        // side-cap flags read nactive() (`:30991`) and simply drop false.
        let mut w3 = world();
        for dx in -2i32..=2 {
            put(&mut w3, 100 + dx, 210, 1, 0);
        }
        for nx in [99, 101] {
            let ni = w3.index(nx, 210);
            w3.tiles[ni].flags |= crate::tile::FLAG_INACTIVE;
        }
        put(&mut w3, 100, 209, 590, 4 * 54);
        let mut rng3 = UnifiedRandom::new(7);
        assert!(
            attempt_grow_tree_from_sapling(&mut w3, 100, 209, true, &mut rng3),
            "actuated side-soil neighbours pass the active() neighbour gate"
        );
    }

    /// F359 c3056 / a15-102 (`WorldGen.cs:73619-73622`, `:73661-73664`): the
    /// `AttemptToGrowTreeFromSapling` net-mode gate and the
    /// `flag && PlayerLOS(x, y)` → `TreeGrowFXCheck(x, y)` tail. `netMode == 1`
    /// (MP client) refuses before any world read/draw; `netMode == 0` and
    /// `netMode == 2` queue the FX request when a player is in LOS and
    /// `tree_grow_fx_check` resolves a style (the sink plays the local FX or
    /// sends the 112 packet); no player / an off-screen player queue nothing.
    #[test]
    fn c3056_attempt_grow_tree_from_sapling_fx_gates_client_and_queues_los_fx() {
        let sapling_world = || {
            let mut w = world();
            put(&mut w, 100, 200, 2, 0); // the grass
            put(&mut w, 101, 200, 2, 0); // the neighbour soil
            put(&mut w, 100, 199, 20, 0); // the sapling
            w
        };
        // A player box containing tile (100, 199): rx 1600..1616, ry 3184..3200
        // inside bx 458..2762, by 2501..3941 (`NPC.sWidth/sHeight` 1920/1200).
        let near: [(bool, f32, f32, f32, f32); 1] = [(true, 1600.0, 3200.0, 20.0, 42.0)];
        // The `tree::player_los` far fixture: tile (100, 199) is off screen.
        let far: [(bool, f32, f32, f32, f32); 1] = [(true, 1000.0, 1000.0, 20.0, 42.0)];
        // `if (Main.netMode == 1) return false;` (`:73619-73622`): no grow,
        // no FX, no draw.
        let mut w = sapling_world();
        let mut rng = UnifiedRandom::new(7);
        let mut oracle = UnifiedRandom::new(7);
        let mut fx = Vec::new();
        assert!(
            !attempt_grow_tree_from_sapling_fx(
                &mut w, 100, 199, false, 0, false, 1, &near, &mut fx, &mut rng,
            ),
            "a MP client never grows the sapling"
        );
        assert!(fx.is_empty(), "no FX request on the client");
        assert!(
            w.tile(100, 199).is_some_and(|t| t.kind == 20 && t.active()),
            "the sapling stays untouched on the client"
        );
        assert_eq!(
            rng.next_max(1_000_000),
            oracle.next_max(1_000_000),
            "the netMode == 1 refusal draws nothing"
        );
        // `netMode == 0` with no player in LOS: the grow succeeds, no FX.
        let mut w = sapling_world();
        let mut rng = UnifiedRandom::new(7);
        let mut fx = Vec::new();
        assert!(
            attempt_grow_tree_from_sapling_fx(
                &mut w, 100, 199, false, 0, false, 0, &[], &mut fx, &mut rng,
            ),
            "the single-player grow succeeds"
        );
        assert!(fx.is_empty(), "PlayerLOS is false with an empty roster");
        // `netMode == 0` with an off-screen player: still no LOS → no FX.
        let mut w = sapling_world();
        let mut rng = UnifiedRandom::new(7);
        let mut fx = Vec::new();
        assert!(attempt_grow_tree_from_sapling_fx(
            &mut w, 100, 199, false, 0, false, 0, &far, &mut fx, &mut rng,
        ));
        assert!(fx.is_empty(), "PlayerLOS refuses an off-screen player");
        // `netMode == 2` (server): the grow succeeds and the request queues
        // for the sink's `SendData(112)` kind-1 broadcast (`:29674-29677`).
        let mut w = sapling_world();
        let mut rng = UnifiedRandom::new(7);
        let mut fx = Vec::new();
        assert!(attempt_grow_tree_from_sapling_fx(
            &mut w, 100, 199, false, 0, false, 2, &near, &mut fx, &mut rng,
        ));
        assert_eq!(fx, vec![(100, 199)], "the server queues the SendData(112) FX request");
        // `netMode == 0` with a player in LOS: the grow succeeds and the FX
        // request `(x, y)` is queued (the trunk base 199, forest leaf 910).
        let mut w = sapling_world();
        let mut rng = UnifiedRandom::new(7);
        let mut fx = Vec::new();
        assert!(attempt_grow_tree_from_sapling_fx(
            &mut w, 100, 199, false, 0, false, 0, &near, &mut fx, &mut rng,
        ));
        assert!(
            crate::tree::tree_grow_fx_check(&w, 100, 199).is_some(),
            "the grown tree resolves a TreeGrowFXCheck style"
        );
        assert_eq!(fx, vec![(100, 199)], "the LOS FX request is (x, y)");
    }

    /// F359 c3058 / a15-101 (`WorldGen.cs:81909-81922`): `RangeFrame` walks
    /// `i = startX - 1 ..= endX + 1` (x-outer) and `j = startY - 1 ..= endY + 1`
    /// (y-inner) with `resetFrame: false`. The helper must cover the EXACT
    /// rectangle `[top, bottom] × [cx - 3, cx + 3]` — no 3-row overshoot above
    /// `top` and no missed bottom rows when `bottom - top` is 4/5 mod 6.
    #[test]
    fn c3058_reframe_tree_span_covers_the_exact_range_frame_rectangle() {
        let stale = |w: &mut World, x: i32, y: i32| {
            let idx = w.index(x, y);
            w.tiles[idx].set_paint(7);
            w.tiles[idx].set_slope(1);
        };
        let is_cleared = |w: &World, x: i32, y: i32| {
            w.tile(x, y).is_some_and(|t| t.paint() == 0 && t.slope() == 0)
        };
        // GrowTree with num2 = 6: top = j - num2 - 2 = 92, bottom = j + 2 = 102
        // (D = 10 ≡ 4 mod 6 — the old radius-3 tiling stopped at row 101 and
        // reached 3 rows above `top`, rows 89-91).
        let mut w = world();
        for row in [89, 91, 92, 101, 102, 103] {
            stale(&mut w, 100, row);
        }
        stale(&mut w, 97, 92); // cx - 3: inside the widened x range
        stale(&mut w, 96, 92); // cx - 4: outside
        stale(&mut w, 103, 92); // cx + 3: inside
        stale(&mut w, 104, 92); // cx + 4: outside
        reframe_tree_span(&mut w, 100, 92, 102);
        assert!(is_cleared(&w, 100, 92), "the top row is covered");
        assert!(is_cleared(&w, 100, 102), "the bottom row j + 2 is covered");
        assert!(is_cleared(&w, 100, 101), "the inner bottom row is covered");
        assert!(is_cleared(&w, 97, 92), "x = cx - 3 is covered");
        assert!(is_cleared(&w, 103, 92), "x = cx + 3 is covered");
        assert!(!is_cleared(&w, 100, 91), "the row above top is not over-covered");
        assert!(!is_cleared(&w, 100, 89), "no 3-row overshoot above top");
        assert!(!is_cleared(&w, 100, 103), "the row below bottom is untouched");
        assert!(!is_cleared(&w, 96, 92), "x = cx - 4 is untouched");
        assert!(!is_cleared(&w, 104, 92), "x = cx + 4 is untouched");
        // GrowTree with num2 = 7: top = 80, bottom = 91 (D = 11 ≡ 5 mod 6 —
        // the old tiling missed both bottom - 1 and bottom).
        let mut w2 = world();
        for row in [79, 80, 90, 91, 92] {
            stale(&mut w2, 100, row);
        }
        reframe_tree_span(&mut w2, 100, 80, 91);
        assert!(is_cleared(&w2, 100, 80), "num2 = 7: top covered");
        assert!(is_cleared(&w2, 100, 90), "num2 = 7: bottom - 1 covered");
        assert!(is_cleared(&w2, 100, 91), "num2 = 7: bottom covered");
        assert!(!is_cleared(&w2, 100, 79), "num2 = 7: row above top untouched");
        assert!(!is_cleared(&w2, 100, 92), "num2 = 7: row below bottom untouched");
    }

    /// F359 c3059 / a15-103 (`WorldGen.cs:27408-27418`): `GrowPalmTree` draws
    /// `cache.Color = (byte)genRand.Next(1, 13)` BEFORE the ground gate
    /// (`if (!tile.active() || tile.halfBrick() || tile.slope() != 0) return false;`),
    /// so an invalid ground still spends the draw; the runtime repaint then
    /// paints the grown trunk.
    #[test]
    fn c3059_palm_tenth_anniversary_roll_draws_before_the_ground_gate() {
        let seed = 11i32;
        // Invalid ground (inactive sand cell): the ground gate refuses AFTER
        // the `Next(1, 13)` repaint draw was spent.
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        put(&mut w, 100, 219, 20, 6 * 54);
        put(&mut w, 100, 220, 53, 0);
        let gi = w.index(100, 220);
        w.tiles[gi].flags &= !FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            !grow_palm_tree_phase(&mut w, 100, 219, 0, false, &mut rng, false),
            "the inactive ground refuses the palm"
        );
        let mut oracle = UnifiedRandom::new(seed);
        let _ = oracle.next_max(12);
        assert_eq!(
            rng.next_max(1_000_000_000),
            oracle.next_max(1_000_000_000),
            "the ground-gate refusal still burned exactly the repaint draw"
        );
        assert_eq!(
            rng.next_double().to_bits(),
            oracle.next_double().to_bits(),
            "the streams stay aligned after the repaint draw"
        );
        // The worldgen phase (`generating = true`) never rolls the repaint:
        // the same invalid-ground call spends nothing.
        let mut w_gen = world();
        w_gen.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        put(&mut w_gen, 100, 219, 20, 6 * 54);
        put(&mut w_gen, 100, 220, 53, 0);
        let gi = w_gen.index(100, 220);
        w_gen.tiles[gi].flags &= !FLAG_ACTIVE;
        let mut rng_gen = UnifiedRandom::new(seed);
        let mut oracle_gen = UnifiedRandom::new(seed);
        assert!(!grow_palm_tree_phase(&mut w_gen, 100, 219, 0, false, &mut rng_gen, true));
        assert_eq!(
            rng_gen.next_max(1_000_000_000),
            oracle_gen.next_max(1_000_000_000),
            "generating = true skips the repaint draw"
        );
        // Valid sand + runtime: the repaint value is `1 + Next(12)` on the trunk.
        let mut w2 = world();
        w2.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        for dx in -3i32..=3 {
            put(&mut w2, 100 + dx, 220, 53, 0);
        }
        put(&mut w2, 100, 219, 20, 6 * 54);
        let mut rng2 = UnifiedRandom::new(seed);
        let mut oracle2 = UnifiedRandom::new(seed);
        let expected_paint = (1 + oracle2.next_max(12)) as u8;
        assert!(grow_palm_tree_phase(&mut w2, 100, 219, 0, false, &mut rng2, false));
        assert_eq!(
            w2.tile(100, 219).map(|t| t.paint()),
            Some(expected_paint),
            "the runtime palm paints the tenthAnniversary roll"
        );
    }

    /// F359 c3060 / a15-104 (`WorldGen.cs:31657`): `GrowShroom` closes with
    /// `RangeFrame(i - 2, y - num - 1, i + 2, y + 1)` — the exact rectangle
    /// `[y - num - 2, y + 2] × [i - 3, i + 3]` (`:81909-81922` widens ±1); the
    /// stale ring cells inside it are re-framed and the trunk frames survive
    /// the frame-important gate.
    #[test]
    fn c3060_grow_shroom_reframes_the_range_frame_rectangle() {
        let mut w = world();
        for dx in -2i32..=2 {
            put(&mut w, 100 + dx, 200, 70, 0);
        }
        let stale = |w: &mut World, x: i32, y: i32| {
            let idx = w.index(x, y);
            w.tiles[idx].set_paint(9);
            w.tiles[idx].set_slope(1);
        };
        // The i ± 3 columns sit outside both clear boxes (`i - 2 ..= i + 2`)
        // and inside the RangeFrame rectangle; row 199 is within
        // `[y - num - 2, y + 2]` for every num in 4..=10.
        stale(&mut w, 97, 199); // x = i - 3: inside
        stale(&mut w, 103, 200); // x = i + 3: inside
        stale(&mut w, 96, 199); // x = i - 4: outside
        stale(&mut w, 100, 203); // y = y + 3: below the rectangle
        let mut rng = UnifiedRandom::new(7);
        assert!(grow_shroom(&mut w, 100, 200, &mut rng, true));
        let is_cleared = |w: &World, x: i32, y: i32| {
            w.tile(x, y).is_some_and(|t| t.paint() == 0 && t.slope() == 0)
        };
        assert!(is_cleared(&w, 97, 199), "the i - 3 column inside RangeFrame is reframed");
        assert!(is_cleared(&w, 103, 200), "the i + 3 column inside RangeFrame is reframed");
        assert!(!is_cleared(&w, 96, 199), "the i - 4 column stays stale");
        assert!(!is_cleared(&w, 100, 203), "the row below y + 2 stays stale");
        let trunk: Vec<(i16, i16)> = (185..200)
            .filter(|&row| w.tile(100, row).is_some_and(|t| t.active() && t.kind == 72))
            .map(|row| {
                let t = w.tile(100, row).unwrap();
                (t.frame_x, t.frame_y)
            })
            .collect();
        assert!((4..=10).contains(&trunk.len()), "the Next(4, 11) height ({})", trunk.len());
        let cap = w.tile(100, 200 - trunk.len() as i32).unwrap();
        assert_eq!(cap.frame_x, 36, "the cap keeps its explicit frameX after the RangeFrame");
        assert!(trunk.iter().skip(1).all(|&(fx, _)| fx == 0), "the trunk keeps frameX 0 after the RangeFrame");
    }
}
