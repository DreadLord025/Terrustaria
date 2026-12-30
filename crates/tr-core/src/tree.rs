//! Tree composition data (`TileDrawing.DrawTrees`) and the tree family
//! queries the kill cascade needs (`WorldGen.GetTreeType`,
//! `WorldGen.GetTreeBottom`, `WorldGen.TreeTypeDropsAcorns`).
//!
//! A tree is a column of tile id 5. The trunk sheet uses a **22 px** frame grid and
//! draws 20x20 sprites (art is inset 2 px), unlike the 18/16 px block tilesets. The
//! leafy canopy and branches are not tiles at all: the top and the side tiles are
//! transparent *markers* whose frames trigger `Tree_Tops_*` / `Tree_Branches_*`
//! sprites, positioned relative to the marker tile.

use crate::world::World;

pub const TREE: u16 = 5;
/// Frame stride of `Tiles_5.png` and the other tree trunk sheets.
pub const TRUNK_GRID: i32 = 22;
/// Trunk sprite size in the sheet and on screen.
pub const TRUNK_SIZE: f32 = 20.0;

/// Tile ids that `TileDrawing.DrawTrees` handles as trees.
pub fn is_tree(kind: u16) -> bool {
    matches!(kind, 5 | 583..=589 | 596 | 616 | 634)
}

/// `TileID.Sets.IsATreeTrunk` (`TileID.cs:161`): the trunk kinds the tree
/// walks count as "still a tree" — 5, 72 (the ash trunk) and the variant
/// kinds 583-589/596/616/634. `is_tree` is the *drawing* set (no 72); this is
/// the C#'s kill-side set.
pub fn is_tree_trunk(kind: u16) -> bool {
    matches!(kind, 5 | 72 | 583..=589 | 596 | 616 | 634)
}

/// `WorldGen.TreeTypes` — the biome family a tree belongs to. The C# enum
/// (`WorldGen.cs`, `TreeTypes`) names the same members.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreeType {
    None,
    Forest,
    Corrupt,
    Mushroom,
    Crimson,
    Jungle,
    Snow,
    Hallowed,
    Palm,
    PalmCorrupt,
    PalmCrimson,
    PalmHallowed,
    Ash,
}

/// `WorldGen.GetTreeType(int tileType)` (`WorldGen.cs:63701-63736`): the
/// ground tile under a tree names its family.
pub fn tree_type_of(kind: u16) -> TreeType {
    match kind {
        2 | 477 => TreeType::Forest,
        23 | 661 => TreeType::Corrupt,
        70 => TreeType::Mushroom,
        199 | 662 => TreeType::Crimson,
        60 => TreeType::Jungle,
        147 => TreeType::Snow,
        109 | 492 => TreeType::Hallowed,
        53 => TreeType::Palm,
        112 => TreeType::PalmCorrupt,
        234 => TreeType::PalmCrimson,
        116 => TreeType::PalmHallowed,
        633 => TreeType::Ash,
        _ => TreeType::None,
    }
}

/// `WorldGen.TreeTypeDropsAcorns` (`WorldGen.cs:63738-63745`): every family
/// but the mushroom, the jungle and "none" drops acorns.
pub fn tree_type_drops_acorns(tree_type: TreeType) -> bool {
    !matches!(
        tree_type,
        TreeType::None | TreeType::Mushroom | TreeType::Jungle
    )
}

/// The wood item of a family — `KillTile_GetTreeDrops`'s switch
/// (`WorldGen.cs:66826-66898`). The mushroom arm is RNG-gated in the C#
/// (`genRand.Next(2) == 0 ? 183 : 0`, `:66878-66887`): the `Next(2)` roll
/// lives in the caller's drop ladder, so this table returns only the 183
/// arm; the forest keeps the default Wood (9).
pub fn wood_item_for(tree_type: TreeType) -> u16 {
    match tree_type {
        TreeType::Ash => 5215,
        TreeType::Corrupt => 619,
        TreeType::Crimson => 911,
        TreeType::Jungle => 620,
        TreeType::Hallowed => 621,
        TreeType::Snow => 2503,
        TreeType::Mushroom => 183,
        _ => 9,
    }
}

/// `WorldGen.GetTreeBottom` (`WorldGen.cs:64064-64110`): the trunk column's
/// ground cell. The palm walks down over the empty and palm cells; the other
/// trees shift one column by their marker frame and then walk down over the
/// trunk cells.
pub fn tree_bottom(world: &World, x: i32, y: i32) -> (i32, i32) {
    let mut bx = x;
    let mut by = y;
    // `Framing.GetTileSafely` (`Framing.cs:426-439`) returns a default
    // (type 0, inactive) Tile out of world: no palm branch, `num = num2 = 0`
    // (no column shift), and the downward walk still runs (C1098).
    if let Some(cell) = world.tile(x, y) {
        if cell.kind == 323 {
            // The palm: `while (y < maxTilesY - 1 && (!tile.active() || tile.type == 323))`.
            while by < world.height as i32 - 1 {
                let cont = match world.tile(bx, by) {
                    None => true,
                    Some(t) => !t.active() || t.kind == 323,
                };
                if !cont {
                    break;
                }
                by += 1;
            }
            return (bx, by);
        }
        // The marker frame picks the trunk column: `frameX / 22` and `frameY / 22`.
        let num = i32::from(cell.frame_x) / 22;
        let num2 = i32::from(cell.frame_y) / 22;
        if num == 3 && num2 <= 2 {
            bx += 1;
        } else if num == 4 && (3..=5).contains(&num2) {
            bx -= 1;
        } else if num == 1 && (6..=8).contains(&num2) {
            bx -= 1;
        } else if num == 2 && (6..=8).contains(&num2) {
            bx += 1;
        } else if num == 2 && num2 >= 9 {
            bx += 1;
        } else if num == 3 && num2 >= 9 {
            bx -= 1;
        }
    }
    // The walk down over the trunk cells.
    while by < world.height as i32 - 1 {
        let cont = match world.tile(bx, by) {
            None => true,
            Some(t) => !t.active() || is_tree_trunk(t.kind),
        };
        if !cont {
            break;
        }
        by += 1;
    }
    (bx, by)
}

/// `WorldGen.GetTreeTypeAndTreeBottom` (`WorldGen.cs:63681-63692`): the
/// family's ground-derived type plus the trunk column's ground cell.
pub fn tree_type_and_bottom(world: &World, x: i32, y: i32) -> (TreeType, i32, i32) {
    let (bx, by) = tree_bottom(world, x, y);
    let tree_type = match world.tile(bx, by) {
        Some(t) if t.active() => tree_type_of(t.kind),
        _ => TreeType::None,
    };
    (tree_type, bx, by)
}

/// `TileFrameImportant`'s tree dispatch (`WorldGen.cs:87470-87505`): the
/// forest tree 5 runs `CheckTree`, the variant kinds run
/// `CheckTreeWithSettings` with their ground test, and the palm 323 runs
/// `CheckPalmTree`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreeVariant {
    /// Tile 5 — `WorldGen.CheckTree` (`WorldGen.cs:55124-55259`).
    Forest,
    /// Tiles 583-589 — `CheckTreeWithSettings` + `GemTreeGroundTest`.
    Gem,
    /// Tiles 596/616 — `CheckTreeWithSettings` + `VanityTreeGroundTest`.
    Vanity,
    /// Tile 634 — `CheckTreeWithSettings` + `AshTreeGroundTest`.
    Ash,
    /// Tile 323 — `WorldGen.CheckPalmTree` (`WorldGen.cs:54900-54954`).
    Palm,
}

impl TreeVariant {
    /// The variant of a tree tile kind, or `None` for a non-tree kind.
    pub fn of(kind: u16) -> Option<TreeVariant> {
        match kind {
            5 => Some(TreeVariant::Forest),
            583..=589 => Some(TreeVariant::Gem),
            596 | 616 => Some(TreeVariant::Vanity),
            634 => Some(TreeVariant::Ash),
            323 => Some(TreeVariant::Palm),
            _ => None,
        }
    }

    /// The ground type the check compares against. The forest tree folds the
    /// grass family onto plain dirt (`WorldGen.cs:55165-55200`); the variants
    /// read the raw ground kind.
    pub fn ground_type(self, ground: i32) -> i32 {
        match self {
            TreeVariant::Forest => match ground {
                23 | 661 | 477 | 60 | 70 | 109 | 147 | 199 | 662 | 492 => 2,
                _ => ground,
            },
            _ => ground,
        }
    }

    /// Whether the ground below the tree supports it — the `flag` of
    /// `CheckTreeWithSettings` (`WorldGen.cs:54956`).
    ///
    /// The forest tree's own test is the folded dirt: `num4 == 2`
    /// (`WorldGen.cs:55165-55200`). The variants use their own ground test:
    /// `GemTreeGroundTest` (`:30606`), `VanityTreeGroundTest` (`:30619`) and
    /// `AshTreeGroundTest` (`:30632`).
    pub fn ground_valid(self, ground: i32) -> bool {
        match self {
            TreeVariant::Forest => self.ground_type(ground) == 2,
            TreeVariant::Gem => {
                ground >= 0
                    && (crate::tiledata::SET_CONVERSION_STONE.has(ground as u16)
                        || crate::tiledata::SET_CONVERSION_MOSS.has(ground as u16))
            }
            TreeVariant::Vanity => {
                ground >= 0
                    && crate::tiledata::SET_GRASS.has(ground as u16)
                    && ground != 23
                    && ground != 199
            }
            TreeVariant::Ash => ground == 633,
            TreeVariant::Palm => false,
        }
    }
}

/// Transparent marker part stored in a tree tile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreePart {
    /// `frameX = 22`, `frameY >= 198`: canopy anchor.
    Top,
    /// `frameX = 44`: marker one tile left of the trunk; branch extends left.
    BranchLeft,
    /// `frameX = 66`: marker one tile right of the trunk; branch extends right.
    BranchRight,
}

impl TreePart {
    #[inline]
    pub fn marker(frame_x: i16, frame_y: i16) -> Option<TreePart> {
        if frame_y < 198 {
            return None;
        }
        match frame_x {
            22 => Some(TreePart::Top),
            44 => Some(TreePart::BranchLeft),
            66 => Some(TreePart::BranchRight),
            _ => None,
        }
    }

    /// Offset from this marker to the trunk column (`WorldGen.GetTreeBiome`).
    #[inline]
    pub fn trunk_offset(self) -> i32 {
        match self {
            TreePart::Top => 0,
            TreePart::BranchLeft => 1,
            TreePart::BranchRight => -1,
        }
    }
}

/// `WorldGen.GetTreeFrame`: frameY 198/220/242 pick the top/branch variant.
#[inline]
pub fn tree_frame(frame_y: i16) -> usize {
    match frame_y {
        220 => 1,
        242 => 2,
        _ => 0,
    }
}

/// Biome variant table of `TileDrawing.GetTreeVariant`
/// (TileDrawing.cs:1798-1828) applied to a GROUND kind, kind-only: the
/// jungle's surface/underground split needs the ground row and lives in
/// [`crate::drawdata::tree_variant`] (and the foliage probe
/// `GetCommonTreeFoliageData`, WorldGen.cs:63555-63570). -1 = forest.
#[inline]
pub fn biome(kind: u16) -> i32 {
    match kind {
        23 | 661 => 0,  // corruption
        60 => 1,        // jungle (surface)
        109 | 492 => 2, // hallow
        147 => 3,       // snow
        199 | 662 => 4, // crimson
        70 => 6,        // glowing mushroom
        _ => -1,        // forest
    }
}

/// Texture set used for canopy and branch sprites.
#[derive(Clone, Copy, Debug)]
pub struct Foliage {
    /// `Tree_Tops_{style}` / `Tree_Branches_{style}`.
    pub style: usize,
    /// Width/height of one canopy frame (`topTextureFrameWidth/Height`).
    pub top_w: f32,
    pub top_h: f32,
    /// `treeFrame`: 0..3, indexes canopies and branch rows.
    pub frame: usize,
}

impl Foliage {
    /// Chooses the kind-only texture set from the ground tile the tree grows on.
    /// The world-dependent overrides — the forest region styles
    /// (`TreeTops.GetTreeStyle(0..3)`), the jungle surface/underground split, the
    /// snow variants and the hallow style — are layered on top by
    /// [`Foliage::for_ground_at`]; this table's forest default is style 0.
    pub fn for_ground(kind: u16, ground_kind: u16, frame_y: i16) -> Option<Self> {
        let frame = tree_frame(frame_y);
        match TreeVariant::of(kind) {
            Some(variant @ (TreeVariant::Gem | TreeVariant::Vanity | TreeVariant::Ash)) => {
                // The foliage probes test the raw ground tables, not the grow
                // test: `GetVanityTreeFoliageData` scans `Conversion.Grass`
                // (`WorldGen.cs:63430`) without `VanityTreeGroundTest`'s
                // 23/199 exclusion (`:30619-30630`).
                let ground_ok = match variant {
                    TreeVariant::Vanity => crate::tiledata::SET_GRASS.has(ground_kind),
                    _ => variant.ground_valid(ground_kind as i32),
                };
                if !ground_ok {
                    return None;
                }
                return Some(match variant {
                    TreeVariant::Gem => Self {
                        style: 22 + (kind - 583) as usize,
                        top_w: 116.0,
                        top_h: 96.0,
                        frame,
                    },
                    TreeVariant::Vanity => Self {
                        style: if kind == 596 { 29 } else { 30 },
                        top_w: 118.0,
                        top_h: 96.0,
                        frame,
                    },
                    _ => Self {
                        style: 31,
                        top_w: 116.0,
                        top_h: 96.0,
                        frame,
                    },
                });
            }
            _ => {}
        }
        Some(match biome(ground_kind) {
            1 => Self {
                style: 2,
                top_w: 114.0,
                top_h: 96.0,
                frame,
            },
            2 => Self {
                style: 3,
                top_w: 80.0,
                top_h: 140.0,
                frame,
            },
            3 => Self {
                style: 4,
                top_w: 80.0,
                top_h: 80.0,
                frame,
            },
            4 => Self {
                style: 5,
                top_w: 80.0,
                top_h: 80.0,
                frame,
            },
            6 => Self {
                style: 14,
                top_w: 80.0,
                top_h: 80.0,
                frame,
            },
            0 => Self {
                style: 1,
                top_w: 80.0,
                top_h: 80.0,
                frame,
            },
            _ => Self {
                style: 0,
                top_w: 80.0,
                top_h: 80.0,
                frame,
            },
        })
    }

    /// `WorldGen.GetCommonTreeFoliageData` (`WorldGen.cs:63496-63651`): the
    /// world-dependent overrides on top of [`Foliage::for_ground`]'s kind table —
    /// the forest region styles (`TreeTops.GetTreeStyle(0..3)` at
    /// `:63517-63542`), the jungle surface/underground split
    /// (`TreeTops.GetTreeStyle(5)` at `:63559-63569`), the snow
    /// `TreeTops.GetTreeStyle(6)` variants (`:63571-63604`) and the hallow
    /// `GetHollowTreeFoliageStyle` style/frame (`:63605-63646`). `marker_x` is
    /// the canopy/branch marker column (the C# `i` of the `i % 3` / `i % 6` /
    /// `i % 10` bumps), `trunk_x` the trunk column the C# `num = i + xoffset`
    /// uses for the forest region pick, and `ground_y` the walked ground row
    /// (`floorY`, for the jungle `floorY > Main.worldSurface` test).
    /// The gem/vanity/ash tables have no world-dependent arm.
    pub fn for_ground_at(
        world: &World,
        marker_x: i32,
        trunk_x: i32,
        ground_y: i32,
        kind: u16,
        ground_kind: u16,
        frame_y: i16,
    ) -> Option<Self> {
        let mut f = Self::for_ground(kind, ground_kind, frame_y)?;
        if matches!(
            TreeVariant::of(kind),
            Some(TreeVariant::Gem | TreeVariant::Vanity | TreeVariant::Ash)
        ) {
            return Some(f);
        }
        match ground_kind {
            // `:63517-63542` — forest: the trunk column picks one of the four
            // `TreeTops` regions (`Main.treeX[0..2]`); the style value 0 stays
            // sheet 0, 5 is sheet 10, every other value is `5 + style`.
            2 | 477 => {
                let region = if trunk_x <= world.tree_x[0] {
                    0
                } else if trunk_x <= world.tree_x[1] {
                    1
                } else if trunk_x > world.tree_x[2] {
                    3
                } else {
                    2
                };
                let num4 = world.tree_tops[region];
                f.style = match num4 {
                    0 => 0,
                    5 => 10,
                    _ => (5 + num4) as usize,
                };
            }
            // `:63555-63570` — jungle: surface style 2 (114 px), style 11 when
            // `TreeTops(5) == 1`, and style 13 (116 px) underground (last wins).
            60 => {
                if world.tree_tops[5] == 1 {
                    f.style = 11;
                    f.top_w = 116.0;
                }
                if ground_y as f64 > world.world_surface {
                    f.style = 13;
                    f.top_w = 116.0;
                }
            }
            // `:63571-63604` — snow: `TreeTops(6)` picks 12 (18 for `i % 10 == 0`)
            // or the 16/17 sheet pair by parity and the world's left/right half.
            147 => {
                let num2 = world.tree_tops[6];
                if num2 == 0 {
                    f.style = 12;
                    if marker_x.rem_euclid(10) == 0 {
                        f.style = 18;
                    }
                }
                if matches!(num2, 2 | 3 | 32 | 4 | 42 | 5 | 7) {
                    f.style = if num2 % 2 == 0 {
                        if marker_x < world.width / 2 { 16 } else { 17 }
                    } else if marker_x > world.width / 2 {
                        16
                    } else {
                        17
                    };
                }
            }
            // `:63605-63646` — hallow: `GetHollowTreeFoliageStyle` (19 → 120 px,
            // 20 → style 20) plus the marker-column `treeFrame` bump.
            109 | 492 => {
                let hollow = hollow_tree_foliage_style(world);
                f.style = hollow as usize;
                if hollow == 19 {
                    f.top_w = 120.0;
                }
                let bump: usize = if hollow == 20 {
                    match marker_x.rem_euclid(6) {
                        1 => 3,
                        2 => 6,
                        3 => 9,
                        4 => 12,
                        5 => 15,
                        _ => 0,
                    }
                } else {
                    match marker_x.rem_euclid(3) {
                        1 => 3,
                        2 => 6,
                        _ => 0,
                    }
                };
                f.frame += bump;
            }
            _ => {}
        }
        Some(f)
    }
}

/// Finds the ground tile below a tree marker and returns its foliage data.
/// Mirrors the `WorldGen.Get*TreeFoliageData` downward search (100 tiles):
/// `GetCommonTreeFoliageData` for the forest and `GetGemTreeFoliageData` /
/// `GetVanityTreeFoliageData` / `GetAshTreeFoliageData` for the variants,
/// plus the world-dependent overrides of [`Foliage::for_ground_at`].
pub fn foliage_at(
    world: &World,
    x: i32,
    y: i32,
    part: TreePart,
    frame_y: i16,
    kind: u16,
) -> Option<Foliage> {
    let tx = x + part.trunk_offset();
    if let Some(variant) = TreeVariant::of(kind) {
        for dy in 0..100 {
            let Some(t) = world.tile(tx, y + dy) else {
                break;
            };
            // The foliage probes inspect only `tile.type` (no `active()` gate)
            // and use the raw ground tests: `GetVanityTreeFoliageData` scans
            // `Conversion.Grass[tile.type]` (`WorldGen.cs:63430`) without the
            // grow test's 23/199 exclusion (`VanityTreeGroundTest`,
            // `:30619-30630`); the gem/ash probes match `ground_valid`
            // (`:63465`, `:63406`).
            let ground_ok = match variant {
                TreeVariant::Vanity => crate::tiledata::SET_GRASS.has(t.kind),
                _ => variant.ground_valid(t.kind as i32),
            };
            if ground_ok {
                return Foliage::for_ground_at(world, x, tx, y + dy, kind, t.kind, frame_y);
            }
        }
        return None;
    }
    for dy in 0..100 {
        let Some(t) = world.tile(tx, y + dy) else {
            return None;
        };
        // `GetCommonTreeFoliageData` switches on the cell's raw `type`
        // (`WorldGen.cs:63512-63548`, no `active()` gate) and only the ten
        // ground families return true; anything else (a herb, a torch, a
        // foreign trunk) falls through to the next cell.
        if is_common_ground(t.kind) {
            return Foliage::for_ground_at(world, x, tx, y + dy, kind, t.kind, frame_y);
        }
    }
    // `return false` (`WorldGen.cs:63650`): no ground within 100 cells, no canopy.
    None
}

/// `GetCommonTreeFoliageData`'s ground switch (`WorldGen.cs:63512-63548`):
/// only these kinds end the downward walk; every other cell falls through.
#[inline]
pub fn is_common_ground(kind: u16) -> bool {
    matches!(
        kind,
        2 | 477 | 23 | 661 | 70 | 199 | 662 | 60 | 147 | 109 | 492
    )
}

/// Biome section of the trunk sheet (`Tiles_5.png`), the `GetTileDrawData`
/// case-5 rewrite `tileFrameX += 176 * (GetTreeBiome(x, y, fx, fy) + 1)`
/// (TileDrawing.cs:4696-4703). The probe shifts the column by the
/// trunk/branch marker frame and walks down cells of the START kind
/// (`GetTreeBiome`, TileDrawing.cs:1755-1796); forest trees (-1) keep the
/// first 176 px section (offset 0). The variant trunks (583-589/596/616/634)
/// have their own sheets and no shift (TileDrawing.cs:4704-4716).
pub fn trunk_sheet_offset_at(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
) -> i32 {
    if kind != TREE {
        return 0;
    }
    crate::drawdata::tree_frame_x_offset(world, x, y, frame_x, frame_y)
}

/// `WorldGen.GetHollowTreeFoliageStyle` (`WorldGen.cs:63653-63666`): the
/// hallowBG switch — 4 → 19, 2/3 → 20, default 3. The port's worlds carry
/// the `hallow_bg_style` byte (the `.wld` setBG(4) slot).
///
/// The C# warms `WorldGen.TreeTops.GetTreeStyle(7)` before the switch and
/// discards the result (`:63655`); the port has no `TreeTops` style cache
/// (it reads `world.tree_tops[*]` directly), so the warm-up has no state to
/// touch and is intentionally omitted.
pub fn hollow_tree_foliage_style(world: &World) -> i32 {
    match world.hallow_bg_style {
        4 => 19,
        2 | 3 => 20,
        _ => 3,
    }
}

/// `WorldGen.GetTreeLeaf` (`WorldGen.cs:29685-29900`): the leaf-gore style
/// of a tree's top marker over its ground tile. Returns
/// `(treeFrame, passStyle)`; `passStyle == -1` = no leaf family. The
/// hallowed arm bumps `treeHeight` by 5 (`:29896`) — the caller's `ref`
/// write, returned as the third element. The `render::foliage`
/// `tree_leaf_pass_style` twin delegates here for the ambient leaves, so
/// both hallow arms (style 3/19 `917 + …` and style 20 `1113 + …`) have a
/// single implementation.
pub fn tree_leaf(
    world: &World,
    x: i32,
    top_kind: u16,
    top_frame_x: i16,
    top_frame_y: i16,
    ground_kind: u16,
) -> (i32, i32, i32) {
    let mut tree_frame = 0;
    let mut pass_style = -1;
    // `:29689-29710` — the branch/top frame pick (both arms identical).
    if matches!(top_frame_x, 22 | 44 | 66) {
        if top_frame_y == 220 {
            tree_frame = 1;
        } else if top_frame_y == 242 {
            tree_frame = 2;
        }
    }
    // `:29711-29735` — the vanity/gem/ash top-kind overrides.
    match top_kind {
        596 => pass_style = 1248,
        616 => pass_style = 1257,
        634 => pass_style = 1278,
        583..=589 => pass_style = 1249 + (top_kind as i32 - 583),
        _ => {}
    }
    if pass_style > -1 {
        return (tree_frame, pass_style, 0);
    }
    // `:29736-29899` — the ground-kind table.
    let mut height_add = 0;
    match ground_kind {
        2 | 477 => pass_style = 910,
        60 => pass_style = 914,
        70 => pass_style = 912,
        23 | 112 => pass_style = 915,
        199 | 234 => pass_style = 916,
        53 => pass_style = 911,
        116 => pass_style = 919,
        147 => pass_style = 913,
        633 => pass_style = 1278,
        109 | 492 => {
            // `:29768-29897` — the hallowed tables.
            let num = 917;
            if hollow_tree_foliage_style(world) != 20 {
                if x % 3 == 1 {
                    tree_frame += 3;
                }
                if x % 3 == 2 {
                    tree_frame += 6;
                }
                let styles = [2, 1, 7, 4, 5, 6, 3, 8, 0];
                pass_style = styles.get(tree_frame as usize).copied().unwrap_or(0);
            } else {
                let num2 = 196;
                match x % 6 {
                    1 => tree_frame += 3,
                    2 => tree_frame += 6,
                    3 => tree_frame += 9,
                    4 => tree_frame += 12,
                    5 => tree_frame += 15,
                    _ => {}
                }
                let styles = [0, 0, 0, 1, 2, 1, 3, 4, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8];
                pass_style = num2 + styles.get(tree_frame as usize).copied().unwrap_or(0);
            }
            pass_style += num;
            height_add = 5;
        }
        _ => {}
    }
    (tree_frame, pass_style, height_add)
}

/// `WorldGen.TreeGrowFXCheck` (`WorldGen.cs:29646-29683`): the height/style
/// scan over a grown tree's trunk column. Returns
/// `Some((height, pass_style))` when the FX should fire (`treeHeight > 0 &&
/// passStyle > 0`), `None` otherwise. The netMode-2 SendData arm drops
/// (single-player port); the caller runs `TreeGrowFX` with the pair.
/// RNG-free — every gate reads tiles only.
pub fn tree_grow_fx_check(world: &World, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut tree_height = 1;
    let mut top: Option<(u16, i16, i16)> = None;
    // `:29651-29660` — the upward walk over the GetsCheckedForLeaves cells.
    for num in 1..100 {
        let Some(t) = world.tile(x, y - num) else { break };
        if !t.active() || !crate::tiledata::SET_GETS_CHECKED_FOR_LEAVES.has(t.kind) {
            break;
        }
        top = Some((t.kind, t.frame_x, t.frame_y));
        tree_height += 1;
    }
    // `:29661-29671` — the downward walk (max 4 cells), then GetTreeLeaf.
    let mut pass_style = -1;
    for i in 1..5 {
        let Some(t) = world.tile(x, y + i) else { break };
        if t.active() && crate::tiledata::SET_GETS_CHECKED_FOR_LEAVES.has(t.kind) {
            tree_height += 1;
            continue;
        }
        if let Some((top_kind, fx, fy)) = top {
            let (_, style, height_add) = tree_leaf(world, x, top_kind, fx, fy, t.kind);
            tree_height += height_add;
            pass_style = style;
        }
        break;
    }
    // `:29672-29682`.
    if tree_height > 0 && pass_style > 0 {
        Some((tree_height, pass_style))
    } else {
        None
    }
}

/// `WorldGen.PlayerLOS` (`WorldGen.cs:70199-70214`): the 16×16 tile rect
/// intersects the player's 1.2×sWidth/sHeight screen box (the
/// `NPC.sWidth/sHeight` 1920/1200 constants). `players` is the roster
/// snapshot `(active, x, y, width, height)` per slot — the single-player
/// port passes one. RNG-free.
pub fn player_los(x: i32, y: i32, players: &[(bool, f32, f32, f32, f32)]) -> bool {
    // `NPC.sWidth`/`sHeight` (`NPC.cs:6798-6800`).
    let (s_width, s_height) = (1920.0f64, 1200.0f64);
    let rx = x * 16;
    let ry = y * 16;
    for &(active, px, py, w, h) in players {
        if !active {
            continue;
        }
        // The C#'s double-then-int truncation (`:70206`).
        let bx = (px as f64 + w as f64 * 0.5 - s_width * 0.6) as i32;
        let by = (py as f64 + h as f64 * 0.5 - s_height * 0.6) as i32;
        let bw = (s_width * 1.2) as i32;
        let bh = (s_height * 1.2) as i32;
        // XNA `Rectangle.Intersects`: strict overlap on both axes.
        if rx < bx + bw && rx + 16 > bx && ry < by + bh && ry + 16 > by {
            return true;
        }
    }
    false
}

/// `WorldGen.IsTileALeafyTreeTop` (`WorldGen.cs:29976-29995`): the palm
/// canopy (323, frameX >= 88) or a top marker (frameX 22, frameY 198-242)
/// of a GetsCheckedForLeaves kind.
pub fn is_tile_a_leafy_tree_top(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else { return false };
    if !t.active() || !crate::tiledata::SET_GETS_CHECKED_FOR_LEAVES.has(t.kind) {
        return false;
    }
    if t.kind == 323 && t.frame_x >= 88 {
        return true;
    }
    t.frame_x == 22 && (198..=242).contains(&t.frame_y)
}

/// `Collision.SolidTiles(startX, endX, startY, endY)` (`Collision.cs:
/// 3468-3501`): the bounds refusals (start < 0, endX >= width, endY >=
/// height - 40 → true), then the inclusive scan for an active,
/// non-actuated, solid, non-solid-top cell. A null tile answers false for
/// the WHOLE call (`Collision.cs:3490-3493` returns immediately, it does
/// not skip to the next cell — C4-3).
pub fn solid_tiles(world: &World, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> bool {
    if start_x < 0 || end_x >= world.width || start_y < 0 || end_y >= world.height - 40 {
        return true;
    }
    for i in start_x..=end_x {
        for j in start_y..=end_y {
            let Some(t) = world.tile(i, j) else { return false };
            if t.active()
                && !t.inactive()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.ShakeTree`'s resolved shake site (`WorldGen.cs:63763-63788`):
/// the family, the trunk column's ground cell (`bottom_x`), the walked
/// leafy-top row (`bottom_y`) and the ORIGINAL ground row (`ground_row`,
/// the C# `num` of `:63764`). The loot ladder (`:63789-64031`) and the FX
/// tail (`:64032-64046`) both read this site — the dedupe/walk runs ONCE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeTreeSite {
    pub tree_type: TreeType,
    pub bottom_x: i32,
    /// The walked leafy-top row (the C# `bottomY` after `:63779-63784`).
    pub bottom_y: i32,
    /// The original ground row (the C# `num`, `:63764`).
    pub ground_row: i32,
}

/// `WorldGen.ShakeTree`'s dedupe/walk slice (`WorldGen.cs:63759-63788`):
/// the 500-shake cap, the `GetTreeTypeAndTreeBottom` family probe, the
/// per-day dedupe + record, the `IsShakeable` trunk walk up to the leafy
/// top, then the `IsTileALeafyTreeTop` + `SolidTiles` refusal. Returns the
/// resolved [`ShakeTreeSite`] (the loot ladder + FX tail share it), or
/// `None` on any refusal. RNG-free.
pub fn shake_tree_resolve(world: &mut World, i: i32, j: i32) -> Option<ShakeTreeSite> {
    // `:63759-63762` — the 500-shake cap (`maxTreeShakes`, `:4311`).
    if world.tree_shakes.len() >= 500 {
        return None;
    }
    // `:63763-63768` — the family + the ground cell. `num` keeps the
    // ORIGINAL ground row (`:63764`) — the FX tail's GetTreeLeaf reads
    // it as the ground tile (`:64035`).
    let (tree_type, bottom_x, mut bottom_y) = tree_type_and_bottom(world, i, j);
    let ground_row = bottom_y;
    if tree_type == TreeType::None {
        return None;
    }
    // `:63769-63775` — the per-day dedupe.
    if world.tree_shakes.contains(&(bottom_x, bottom_y)) {
        return None;
    }
    // `:63776-63778` — the record.
    world.tree_shakes.push((bottom_x, bottom_y));
    // `:63779-63784` — the trunk walk up to the leafy top.
    bottom_y -= 1;
    while bottom_y > 10
        && world
            .tile(bottom_x, bottom_y)
            .is_some_and(|t| t.active() && crate::tiledata::SET_IS_SHAKEABLE.has(t.kind))
    {
        bottom_y -= 1;
    }
    bottom_y += 1;
    // `:63785-63788` — the leafy-top + the 5x5 solid refusal.
    if !is_tile_a_leafy_tree_top(world, bottom_x, bottom_y)
        || solid_tiles(world, bottom_x - 2, bottom_x + 2, bottom_y - 2, bottom_y + 2)
    {
        return None;
    }
    Some(ShakeTreeSite { tree_type, bottom_x, bottom_y, ground_row })
}

/// `WorldGen.ShakeTree`'s FX tail (`WorldGen.cs:64032-64046`): the
/// `GetTreeLeaf` probe (the TOP tile is the walked leafy cell, the GROUND
/// tile is the original ground row) → `TreeGrowFX(bottomX, bottomY, 1,
/// passStyle, hitTree: true)`. Returns the FX request
/// `Some((bottom_x, bottom_y, pass_style))` — the app runs the gore burst
/// on its stream. RNG-free (the loot ladder's draws never move it).
pub fn shake_tree_fx_at(world: &World, site: &ShakeTreeSite) -> Option<(i32, i32, i32)> {
    let Some(top) = world.tile(site.bottom_x, site.bottom_y).copied() else {
        return None;
    };
    let Some(ground) = world.tile(site.bottom_x, site.ground_row).copied() else {
        return None;
    };
    let (_, pass_style, _height_add) = tree_leaf(
        world,
        site.bottom_x,
        top.kind,
        top.frame_x,
        top.frame_y,
        ground.kind,
    );
    // `:64036` — `passStyle != -1` fires the FX (the C# height arg is 1).
    if pass_style != -1 {
        Some((site.bottom_x, site.bottom_y, pass_style))
    } else {
        None
    }
}

/// `WorldGen.ShakeTree` (`WorldGen.cs:63757-64047`)'s FX slice: the
/// dedupe/walk ([`shake_tree_resolve`]) then the FX tail
/// ([`shake_tree_fx_at`]). The loot ladder (`:63789-64031`) runs BETWEEN
/// them in the C# — the app's axe fail tick resolves the site once, runs
/// the loot ladder (`world_sim::editing::shake_loot`), then this FX tail.
/// This combined entry keeps the FX-only callers/tests whole.
pub fn shake_tree_fx(world: &mut World, i: i32, j: i32) -> Option<(i32, i32, i32)> {
    let site = shake_tree_resolve(world, i, j)?;
    shake_tree_fx_at(world, &site)
}

/// `WorldGen.IsPalmOasisTree` (`WorldGen.cs:27483-27490`): a palm column
/// on the inland strip (`380 <= x <= maxTilesX - 380`; `beachDistance` = 380,
/// `:4058`) is an oasis tree; palms in the two 380-tile beach margins return
/// false — the shake's palm critter/acorn arms refuse it.
pub fn is_palm_oasis_tree(x: i32, max_tiles_x: i32) -> bool {
    // `WorldGen.beachDistance` (`WorldGen.cs:4058`).
    const BEACH_DISTANCE: i32 = 380;
    if x >= BEACH_DISTANCE {
        return x <= max_tiles_x - BEACH_DISTANCE;
    }
    false
}

/// `WorldGen.ConvertTreeAndGround_Branches(x, y, newType)`
/// (`WorldGen.cs:55608-55619`, W4-f25 helper C7): the left neighbour that is
/// a branch/root marker pointing RIGHT (+1, its trunk is this column) and
/// the right neighbour pointing LEFT (-1) re-type to the new tree kind.
fn convert_tree_and_ground_branches(world: &mut World, x: i32, y: i32, new_type: u16) {
    // `:55611-55614` — the left cell's +1 markers.
    if is_tile_a_tree_branch(world, x - 1, y) == Some(1)
        || is_tile_a_tree_root(world, x - 1, y) == Some(1)
    {
        if let Some(t) = world.tile_mut(x - 1, y) {
            t.kind = new_type;
        }
    }
    // `:55615-55618` — the right cell's -1 markers.
    if is_tile_a_tree_branch(world, x + 1, y) == Some(-1)
        || is_tile_a_tree_root(world, x + 1, y) == Some(-1)
    {
        if let Some(t) = world.tile_mut(x + 1, y) {
            t.kind = new_type;
        }
    }
}

/// `WorldGen.KillTile(x, y)` inside [`convert_tree_and_ground`]
/// (`:55486`/`:55503`/`:55507`): the `TileKill` record (the port's only
/// carrier for the drops / tree events / sounds / FX the C# executes inline)
/// goes to the caller's growth sink at the kill point; `None` keeps the pure
/// world walk (worldgen / tests).
fn kill_tree_cell_with_sink(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    x: i32,
    y: i32,
    sink: &mut Option<&mut dyn crate::growth::GrowthSink>,
) {
    if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
        if let Some(sink) = sink.as_deref_mut() {
            sink.kill(world, rng, kill);
        }
    }
}

/// `WorldGen.ConvertTreeAndGround(x, y, newFloorType, oldTreeType,
/// newTreeType)` (`WorldGen.cs:55456-55606`, W4-f25 helper C7): the tree
/// standing on the converted ground cell re-types to the new tree family
/// (the 596/616 vanity → 5/323 and 5 ↔ 323 conversions of
/// `TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`
/// `:55356-55454`). `rng` is the caller's `WorldGen.genRand` stream (the
/// g39 explicit-stream precedent) — the frame rolls draw in C# order.
/// WIRED: BOTH peers route the `!flag` switch through this helper —
/// `spread::try_kill_invalid_tree_above` (the Convert/clentaminator path, which
/// passes the active `frame_rng`; only its `_legacy` wrapper uses a
/// seed-derived stand-in) and the growth-tick copy
/// `growth::trees::kill_invalid_tree_above` (its `!flag` switch at
/// `growth/trees.rs:691-737` reaches the same cross-conversion arms), so the
/// growth copy is NOT kill-only. The two copies are duplicated — a candidate
/// for de-dup per the "extract a shared helper" rule.
/// The `NetMessage.SendTileSquare` tail (`:55605`) is MP-only.
/// `sink` receives the three `KillTile` records (`:55486`/`:55503`/`:55507`)
/// at the kill point (the growth pass resolves the drops/FX inline).
pub fn convert_tree_and_ground(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    x: i32,
    y: i32,
    new_floor_type: u16,
    old_tree_type: u16,
    new_tree_type: u16,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) {
    // `:55458-55461` — InWorld(5).
    if x < 5 || y < 5 || x >= world.width - 5 || y >= world.height - 5 {
        return;
    }
    // `:55462-55466` — the ground cell below must be active (the final
    // `tile.type = newFloorType` write targets it).
    if !world.tile(x, y + 1).is_some_and(|t| t.active()) {
        return;
    }
    // `:55467-55483` — the trunk-height walk: num counts down from 100,
    // num2 counts the trunk cells above. The C#'s branch test inside the
    // loop reads the FIXED `y - 1` cell (`:55478`), not `y - 1 - num2` —
    // the quirk kept verbatim.
    let mut num = 100;
    let mut num2 = 1;
    while num > 0 {
        num -= 1;
        let py = y - 1 - num2;
        if py < 5 || py >= world.height - 5 || x < 5 || x >= world.width - 5 {
            break;
        }
        let Some(tile2) = world.tile(x, py) else {
            break;
        };
        if !tile2.active()
            || (tile2.kind != 323 && !is_tree_trunk(tile2.kind))
            || is_tile_a_tree_branch(world, x, y - 1).is_some()
        {
            break;
        }
        num2 += 1;
    }
    // `:55484-55492` — a branch/root marker at the base dies instead.
    if is_tile_a_tree_branch(world, x, y).is_some() || is_tile_a_tree_root(world, x, y).is_some() {
        kill_tree_cell_with_sink(world, rng, x, y, &mut sink);
        return;
    }
    // `:55493-55511` — converting INTO a palm: the side branch/root markers
    // pointing at this column die along the whole height.
    if new_tree_type == 323 {
        for i in 0..=num2 {
            if world.tile(x, y - i).is_some_and(|t| t.active()) {
                // C4-1 — `WorldGen.KillTile` at `:55503`/`:55507` draws on the
                // LIVE `genRand`, not a seed-fresh stream (`kill_tile_legacy`
                // seeds `UnifiedRandom::new(world.seed)`, which desynchronised
                // the trunk's own lottery frames). The caller's `rng` IS that
                // live stream.
                if is_tile_a_tree_branch(world, x - 1, y - i) == Some(1)
                    || is_tile_a_tree_root(world, x - 1, y - i) == Some(1)
                {
                    kill_tree_cell_with_sink(world, rng, x - 1, y - i, &mut sink);
                }
                if is_tile_a_tree_branch(world, x + 1, y - i) == Some(-1)
                    || is_tile_a_tree_root(world, x + 1, y - i) == Some(-1)
                {
                    kill_tree_cell_with_sink(world, rng, x + 1, y - i, &mut sink);
                }
            }
        }
    }
    // `:55512-55603` — the column re-type: the base (j == 0), the top
    // (j == num2) and the middle cells each carry their own frame rolls.
    for j in 0..=num2 {
        if !world.tile(x, y - j).is_some_and(|t| t.active()) {
            continue;
        }
        if let Some(t) = world.tile_mut(x, y - j) {
            t.kind = new_tree_type;
        }
        if j == 0 {
            // `:55522-55545` — the base cell.
            match new_tree_type {
                5 | 596 | 616 => {
                    if old_tree_type == 323 {
                        if let Some(t) = world.tile_mut(x, y - j) {
                            t.frame_x = 0;
                            t.frame_y = (22 * rng.next_range(0, 3)) as i16;
                        }
                    } else {
                        convert_tree_and_ground_branches(world, x, y - j, new_tree_type);
                    }
                }
                323 => {
                    if let Some(t) = world.tile_mut(x, y - j) {
                        t.frame_x = 66;
                        t.frame_y = 0;
                    }
                }
                _ => {}
            }
            continue;
        }
        if j == num2 {
            // `:55546-55569` — the top cell.
            match new_tree_type {
                5 | 596 | 616 => {
                    if old_tree_type == 323 {
                        if let Some(t) = world.tile_mut(x, y - j) {
                            t.frame_x = 22;
                            t.frame_y = (22 * rng.next_range(9, 12)) as i16;
                        }
                    } else {
                        convert_tree_and_ground_branches(world, x, y - j, new_tree_type);
                    }
                }
                323 => {
                    if let Some(t) = world.tile_mut(x, y - j) {
                        t.frame_x = (22 * rng.next_range(4, 7)) as i16;
                        t.frame_y = 0;
                    }
                }
                _ => {}
            }
            continue;
        }
        // `:55570-55602` — the middle cells: the palm-origin branch lottery
        // (Next(2) gate, then the second Next(2), then the frame row).
        match new_tree_type {
            5 | 596 | 616 => {
                if old_tree_type == 323 {
                    if rng.next_max(2) == 0 {
                        let row = rng.next_range(3, 6);
                        if let Some(t) = world.tile_mut(x, y - j) {
                            t.frame_x = 44;
                            t.frame_y = (22 * row) as i16;
                        }
                    } else if rng.next_max(2) == 0 {
                        let row = rng.next_range(0, 6);
                        if let Some(t) = world.tile_mut(x, y - j) {
                            t.frame_x = 22;
                            t.frame_y = (22 * row) as i16;
                        }
                    } else {
                        let row = rng.next_range(0, 6);
                        if let Some(t) = world.tile_mut(x, y - j) {
                            t.frame_x = 0;
                            t.frame_y = (22 * row) as i16;
                        }
                    }
                } else {
                    convert_tree_and_ground_branches(world, x, y - j, new_tree_type);
                }
            }
            323 => {
                let col = rng.next_range(0, 3);
                if let Some(t) = world.tile_mut(x, y - j) {
                    t.frame_x = (22 * col) as i16;
                    t.frame_y = 0;
                }
            }
            _ => {}
        }
    }
    // `:55604` — the ground cell takes the new floor type.
    if let Some(t) = world.tile_mut(x, y + 1) {
        t.kind = new_floor_type;
    }
}

/// `WorldGen.IsTileATreeBranch(x, y, out offsetToTrunk)`
/// (`WorldGen.cs:30019-30042`, W4-f25 helper C6): the cell is a trunk-kind
/// tile (NOT the palm 323) whose marker frame is a BRANCH — frameX 44 at
/// frameY 198/220/242 or frameX 66 at frameY 0/22/44 reads offset +1 (the
/// trunk sits one column right); frameX 66 at frameY 198/220/242 or frameX
/// 88 at frameY 66/88/110 reads offset -1. `None` = not a branch (the C#'s
/// false + offset 0). WIRED through C7 `convert_tree_and_ground` (the
/// trunk-height walk + the side-marker arms); ConsideredSolidTileForAnchor
/// `:53903` (unported) is the other C# caller.
pub fn is_tile_a_tree_branch(world: &World, x: i32, y: i32) -> Option<i32> {
    // `:30022-30025` — InWorld(2).
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    // `:30026-30030` — null / inactive / palm / non-trunk refuse.
    let t = world.tile(x, y)?;
    if !t.active() || t.kind == 323 || !is_tree_trunk(t.kind) {
        return None;
    }
    // `:30031-30035` — the +1 markers.
    if (t.frame_x == 44 && matches!(t.frame_y, 198 | 220 | 242))
        || (t.frame_x == 66 && matches!(t.frame_y, 0 | 22 | 44))
    {
        return Some(1);
    }
    // `:30036-30040` — the -1 markers.
    if (t.frame_x == 66 && matches!(t.frame_y, 198 | 220 | 242))
        || (t.frame_x == 88 && matches!(t.frame_y, 66 | 88 | 110))
    {
        return Some(-1);
    }
    None
}

/// `WorldGen.IsTileATreeRoot(x, y, out offsetToTrunk)`
/// (`WorldGen.cs:30044-30067`, W4-f25 helper C6): the same trunk-kind gate,
/// the ROOT markers — frameX 44 at frameY 132/154/176 reads offset +1,
/// frameX 22 at the same rows reads offset -1. UNWIRED (C7's consumer).
pub fn is_tile_a_tree_root(world: &World, x: i32, y: i32) -> Option<i32> {
    // `:30047-30050` — InWorld(2).
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    // `:30051-30055`.
    let t = world.tile(x, y)?;
    if !t.active() || t.kind == 323 || !is_tree_trunk(t.kind) {
        return None;
    }
    // `:30056-30060` — the +1 root markers.
    if t.frame_x == 44 && matches!(t.frame_y, 132 | 154 | 176) {
        return Some(1);
    }
    // `:30061-30065` — the -1 root markers.
    if t.frame_x == 22 && matches!(t.frame_y, 132 | 154 | 176) {
        return Some(-1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- W4-g17 wiring: the TreeGrowFXCheck / ShakeTree FX ports ----

    use crate::tile::Tile;

    /// A height-`h` forest tree at x=10 on dirt ground (row 20), the
    /// canopy marker (22, 198) on top — the `edit::kill` tree_world shape.
    fn fx_tree(h: i32) -> World {
        let mut w = World::new("fx".into(), 64, 64);
        for x in 8..14 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile { kind: 2, flags: crate::tile::FLAG_ACTIVE, ..Default::default() };
        }
        for dy in 0..h {
            let i = w.index(10, 19 - dy);
            let (fx, fy) = if dy == h - 1 { (22, 198) } else { (0, 0) };
            w.tiles[i] = Tile {
                kind: 5,
                frame_x: fx,
                frame_y: fy,
                flags: crate::tile::FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// `WorldGen.cs:29646-29683` — the check scans the trunk column up
    /// from the base, counts the GetsCheckedForLeaves cells, and the
    /// ground tile under the base names the leaf family (dirt → 910).
    #[test]
    fn w4_g17_the_tree_grow_fx_check_resolves_height_and_style() {
        let w = fx_tree(5);
        // The check cell is the sapling's old base row (the growth call
        // passes the sapling cell; the trunk grew upward from it).
        let got = tree_grow_fx_check(&w, 10, 19);
        assert_eq!(got, Some((5, 910)), "height 5, the forest leaf 910");
        // No tree → no FX.
        let empty = World::new("e".into(), 64, 64);
        assert_eq!(tree_grow_fx_check(&empty, 10, 19), None);
    }

    /// `WorldGen.cs:29711-29735` — the vanity/gem/ash top-kind overrides
    /// outrank the ground table; the hallowed ground adds 5 to the height.
    #[test]
    fn w4_g17_the_tree_leaf_overrides_and_hallow_height() {
        let w = World::new("t".into(), 64, 64);
        // The ash top 634 → 1278 regardless of ground.
        assert_eq!(tree_leaf(&w, 3, 634, 22, 198, 2).1, 1278);
        // The gem top 583 → 1249.
        assert_eq!(tree_leaf(&w, 3, 583, 22, 198, 1).1, 1249);
        // The hallowed ground 109: style 917+ and height +5.
        let (frame, style, add) = tree_leaf(&w, 3, 5, 22, 198, 109);
        assert_eq!(add, 5);
        assert!((917..=925).contains(&style), "style {style}");
        assert_eq!(frame, 0);
        // x % 3 == 1 bumps the frame by 3 (the style table's row).
        let (frame1, style1, _) = tree_leaf(&w, 4, 5, 22, 198, 109);
        assert_eq!(frame1, 3);
        assert_ne!(style1, style);
    }

    /// `WorldGen.cs:63757-63788` + `:64032-64046` — the shake records the
    /// ground cell (row 20), dedupes per day, and the FX tail resolves the
    /// walked leafy top's style (hitTree: true, height 1). The trunk walk
    /// (`:63779-63784`) climbs from the ground to the canopy marker (row
    /// 15 for the height-5 fx_tree), so the FX fires at the LEAFY TOP row,
    /// not the ground row (the C# `bottomY` after the walk).
    #[test]
    fn w4_g17_the_shake_fx_records_and_dedupes() {
        let mut w = fx_tree(5);
        let first = shake_tree_fx(&mut w, 10, 17);
        assert_eq!(first, Some((10, 15, 910)), "the leafy-top cell + the forest leaf");
        assert_eq!(w.tree_shakes, vec![(10, 20)], "the dedupe records the GROUND cell");
        // The same tree shakes once per day.
        assert_eq!(shake_tree_fx(&mut w, 10, 15), None);
        // The dawn reset clears the book.
        w.tree_shakes.clear();
        assert!(shake_tree_fx(&mut w, 10, 17).is_some());
    }

    /// W4-g17 wiring wave 2 — the resolve/FX split: `shake_tree_resolve`
    /// returns the site (family + ground cell + leafy top + original ground
    /// row), `shake_tree_fx_at` resolves the FX from it without re-recording
    /// the shake. The combined `shake_tree_fx` matches the split.
    #[test]
    fn w4_g17_the_shake_resolve_fx_split() {
        let mut w = fx_tree(5);
        let site = shake_tree_resolve(&mut w, 10, 17).expect("the tree shakes");
        assert_eq!(site.tree_type, TreeType::Forest);
        assert_eq!(site.bottom_x, 10);
        assert_eq!(site.ground_row, 20, "the original ground row (the C# num)");
        // The leafy top: the trunk walks up from row 19 to the canopy marker.
        assert_eq!(site.bottom_y, 15, "the walked leafy-top row");
        assert_eq!(w.tree_shakes, vec![(10, 20)]);
        // The FX tail reads the site without re-recording.
        let fx = shake_tree_fx_at(&w, &site);
        assert_eq!(fx, Some((10, 15, 910)));
        assert_eq!(w.tree_shakes, vec![(10, 20)], "the FX tail records nothing");
        // The dedupe: a second resolve refuses.
        assert!(shake_tree_resolve(&mut w, 10, 17).is_none());
    }

    /// `WorldGen.cs:27483-27490` — `IsPalmOasisTree`: a palm column on the
    /// inland strip (380 <= x <= maxTilesX - 380; beachDistance 380) is an
    /// oasis tree; palms in the two beach margins are not.
    #[test]
    fn w4_g17_the_palm_oasis_tree_beach_margins() {
        // A 4000-wide world: the margins are [0, 380) and (3620, 4000].
        assert!(!is_palm_oasis_tree(100, 4000), "the left beach is not oasis");
        assert!(!is_palm_oasis_tree(3700, 4000), "the right beach is not oasis");
        assert!(is_palm_oasis_tree(2000, 4000), "the interior is oasis");
        assert!(is_palm_oasis_tree(380, 4000), "the left margin edge is oasis");
        assert!(is_palm_oasis_tree(3620, 4000), "the right margin edge is oasis");
    }

    /// `WorldGen.cs:70199-70214` — the LOS box is the 1.2×screen rect
    /// centred on the player; a far cell refuses.
    #[test]
    fn w4_g17_the_player_los_box() {
        let players = [(true, 1000.0f32, 1000.0f32, 20.0f32, 42.0f32)];
        // The player's own cell is on screen.
        assert!(player_los(62, 62, &players));
        // 200 tiles away is off screen.
        assert!(!player_los(262, 62, &players));
        // No players → no LOS.
        assert!(!player_los(62, 62, &[]));
    }

    #[test]
    fn markers_and_frames_match_vanilla() {
        assert_eq!(TreePart::marker(22, 198), Some(TreePart::Top));
        assert_eq!(TreePart::marker(44, 220), Some(TreePart::BranchLeft));
        assert_eq!(TreePart::marker(66, 242), Some(TreePart::BranchRight));
        assert_eq!(TreePart::marker(22, 176), None);
        assert_eq!(tree_frame(220), 1);
        assert_eq!(tree_frame(242), 2);
        assert_eq!(tree_frame(198), 0);
    }

    #[test]
    fn forest_uses_first_sheet_section() {
        assert_eq!(biome(2), -1);
        assert_eq!(biome(147), 3);
        assert_eq!(Foliage::for_ground(5, 2, 198).unwrap().style, 0);
        assert_eq!(Foliage::for_ground(5, 60, 198).unwrap().top_h, 96.0);
    }

    // ---- S1-F-9 wave A: the case-5 trunk sheet probe (GetTreeBiome) ----

    use crate::tile::FLAG_ACTIVE;

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        let mut t = crate::tile::Tile::default();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        w.tiles[i] = t;
    }

    /// A15-149/A15-150 (`WorldGen.cs:63430-63440`, `:63512-63548`): the
    /// foliage probes test the raw ground tables (vanity accepts the 23/199
    /// grass kinds the grow test excludes) and read `tile.type` regardless of
    /// `active()`.
    #[test]
    fn foliage_probe_reads_raw_ground_and_ignores_active() {
        let mut w = World::new("t".into(), 64, 64);
        // Vanity 596 over corruption grass 23: `for_ground` accepts it even
        // though `VanityTreeGroundTest` (`:30619-30630`) rejects 23.
        put(&mut w, 20, 12, 23);
        let f = foliage_at(&w, 20, 10, TreePart::Top, 198, 596).expect("vanity over 23");
        assert_eq!((f.style, f.top_w, f.top_h), (29, 118.0, 96.0));
        // Crimson 199 is the same, style 30 for 616.
        put(&mut w, 20, 12, 199);
        let f = foliage_at(&w, 20, 10, TreePart::Top, 198, 616).expect("vanity over 199");
        assert_eq!(f.style, 30);
        // The grow test keeps the 23/199 exclusion.
        assert!(!TreeVariant::Vanity.ground_valid(23));
        assert!(!TreeVariant::Vanity.ground_valid(199));
        assert!(TreeVariant::Vanity.ground_valid(2));
        // An inactive ground tile still stops the walk (the C# probes only
        // read `tile.type`).
        let i = w.index(20, 12);
        w.tiles[i] = crate::tile::Tile { kind: 2, ..Default::default() };
        assert!(!w.tiles[i].active());
        let common = foliage_at(&w, 20, 10, TreePart::Top, 198, 5).expect("inactive ground");
        assert_eq!(common.style, 0);
    }

    #[test]
    fn trunk_probe_walks_the_start_kind_and_shifts_by_marker() {
        // Three trunk columns x=19/20/21, y=10..13, on snow/corrupt/crimson
        // ground. GetTreeBiome shifts the probe column by the marker frame
        // `(TileDrawing.cs:1760-1794)` and then walks down cells of the START
        // kind (kind 5 here).
        let mut w = World::new("t".into(), 64, 64);
        for x in 19..=21 {
            for y in 10..14 {
                put(&mut w, x, y, 5);
            }
        }
        put(&mut w, 19, 14, 147); // snow
        put(&mut w, 20, 14, 23); // corruption
        put(&mut w, 21, 14, 199); // crimson
        // Straight trunk cell (frame 0,0): walks down x=20 -> variant 0.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 0, 0), 176 * 1);
        // Branch-right marker (66, >=198): column x-1 -> snow -> variant 3.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 66, 242), 176 * 4);
        // Branch-left marker (44, >=198): column x+1 -> crimson -> variant 4.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 44, 220), 176 * 5);
        // Trunk-region shifts: (66, fy<=45) -> x+1; (88, 66..110) -> x-1.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 66, 44), 176 * 5);
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 88, 66), 176 * 4);
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 88, 110), 176 * 4);
        // Band 132..197: (22) -> x-1, (44) -> x+1.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 22, 132), 176 * 4);
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 44, 176), 176 * 5);
        // Outside every shift window the column stays put.
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 66, 66), 176 * 1);
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 88, 132), 176 * 1);
        // The variant trunks keep their own sheets — no shift
        // (TileDrawing.cs:4704-4716).
        for kind in [583u16, 584, 585, 586, 587, 588, 589, 596, 616, 634] {
            assert_eq!(trunk_sheet_offset_at(&w, 20, 10, kind, 0, 0), 0);
        }
    }

    #[test]
    fn trunk_probe_stops_at_a_foreign_kind_not_at_any_non_tree() {
        // GetTreeBiome walks while type == START type (TileDrawing.cs:1792):
        // a foreign active tile mid-column stops the walk and IS the ground.
        let mut w = World::new("t".into(), 64, 64);
        put(&mut w, 20, 10, 5);
        put(&mut w, 20, 11, 60); // jungle mid-column: the C# stops here
        put(&mut w, 20, 12, 5);
        put(&mut w, 20, 13, 23);
        w.world_surface = 30.0;
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 0, 0), 176 * 2);
        // An inactive cell also stops the walk and classifies -1 (forest).
        let mut w = World::new("t".into(), 64, 64);
        put(&mut w, 20, 10, 5);
        let mut t = crate::tile::Tile::default();
        t.kind = 23;
        let i = w.index(20, 11);
        w.tiles[i] = t; // inactive corruption
        assert_eq!(trunk_sheet_offset_at(&w, 20, 10, 5, 0, 0), 0);
    }

    // W4-f25 helper C6 — IsTileATreeBranch / IsTileATreeRoot
    // (`WorldGen.cs:30019-30067`). WRITTEN NOT RUN (code-only round).

    #[test]
    fn w4_f25_c6_the_branch_markers_and_offsets() {
        let mut w = World::new("t".into(), 64, 64);
        // The +1 markers (`:30031-30035`).
        for (fx, fy) in [(44i16, 198i16), (44, 220), (44, 242), (66, 0), (66, 22), (66, 44)] {
            put(&mut w, 20, 10, 5);
            let i = w.index(20, 10);
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
            assert_eq!(is_tile_a_tree_branch(&w, 20, 10), Some(1), "{fx},{fy}");
        }
        // The -1 markers (`:30036-30040`).
        for (fx, fy) in [(66i16, 198i16), (66, 220), (66, 242), (88, 66), (88, 88), (88, 110)] {
            let i = w.index(20, 10);
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
            assert_eq!(is_tile_a_tree_branch(&w, 20, 10), Some(-1), "{fx},{fy}");
        }
        // A plain trunk frame is not a branch; the palm 323 never is.
        let i = w.index(20, 10);
        w.tiles[i].frame_x = 0;
        w.tiles[i].frame_y = 0;
        assert_eq!(is_tile_a_tree_branch(&w, 20, 10), None);
        put(&mut w, 21, 10, 323);
        let i = w.index(21, 10);
        w.tiles[i].frame_x = 66;
        w.tiles[i].frame_y = 0;
        assert_eq!(is_tile_a_tree_branch(&w, 21, 10), None, "the palm refuses");
        // The variant trunk kinds count (IsATreeTrunk).
        put(&mut w, 22, 10, 596);
        let i = w.index(22, 10);
        w.tiles[i].frame_x = 44;
        w.tiles[i].frame_y = 198;
        assert_eq!(is_tile_a_tree_branch(&w, 22, 10), Some(1));
        // The InWorld(2) border band refuses.
        put(&mut w, 1, 10, 5);
        let i = w.index(1, 10);
        w.tiles[i].frame_x = 44;
        w.tiles[i].frame_y = 198;
        assert_eq!(is_tile_a_tree_branch(&w, 1, 10), None);
    }

    #[test]
    fn w4_f25_c6_the_root_markers_and_offsets() {
        let mut w = World::new("t".into(), 64, 64);
        for fy in [132i16, 154, 176] {
            put(&mut w, 20, 10, 5);
            let i = w.index(20, 10);
            w.tiles[i].frame_x = 44;
            w.tiles[i].frame_y = fy;
            assert_eq!(is_tile_a_tree_root(&w, 20, 10), Some(1), "44,{fy}");
            w.tiles[i].frame_x = 22;
            assert_eq!(is_tile_a_tree_root(&w, 20, 10), Some(-1), "22,{fy}");
            // A branch marker is not a root.
            w.tiles[i].frame_x = 44;
            w.tiles[i].frame_y = 198;
            assert_eq!(is_tile_a_tree_root(&w, 20, 10), None);
        }
        // Inactive refuses.
        put(&mut w, 21, 10, 5);
        let i = w.index(21, 10);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        w.tiles[i].frame_x = 44;
        w.tiles[i].frame_y = 132;
        assert_eq!(is_tile_a_tree_root(&w, 21, 10), None);
    }

    // W4-f25 helper C7 — ConvertTreeAndGround (`WorldGen.cs:55456-55619`).
    // WRITTEN NOT RUN (code-only round).

    #[test]
    fn w4_f25_c7_the_forest_to_palm_conversion() {
        let mut w = World::new("t".into(), 64, 64);
        // A 3-tall trunk column y=18..20 over grass ground y=21.
        for y in 18..=20 {
            put(&mut w, 30, y, 5);
        }
        put(&mut w, 30, 21, 2);
        let mut rng = crate::UnifiedRandom::new(7);
        convert_tree_and_ground(&mut w, &mut rng, 30, 20, 53, 5, 323, None);
        // The walk: y-2=18 is a trunk (num2 → 2), y-3=17 inactive breaks.
        // The base takes frameX 66 / frameY 0 (`:55539-55542`).
        let base = w.tile(30, 20).unwrap();
        assert_eq!(base.kind, 323);
        assert_eq!((base.frame_x, base.frame_y), (66, 0));
        // The middle cell's column roll Next(0,3) (`:55599`).
        let mid = w.tile(30, 19).unwrap();
        assert_eq!(mid.kind, 323);
        assert!(matches!(mid.frame_x, 0 | 22 | 44) && mid.frame_y == 0);
        // The top's Next(4,7) (`:55564`).
        let top = w.tile(30, 18).unwrap();
        assert_eq!(top.kind, 323);
        assert!(matches!(top.frame_x, 88 | 110 | 132) && top.frame_y == 0);
        // The ground cell takes the new floor (`:55604`).
        assert_eq!(w.tile(30, 21).unwrap().kind, 53);
    }

    #[test]
    fn w4_f25_c7_the_palm_to_forest_frame_lottery() {
        let mut w = World::new("t".into(), 64, 64);
        for y in 17..=20 {
            put(&mut w, 30, y, 323);
        }
        put(&mut w, 30, 21, 53);
        let mut rng = crate::UnifiedRandom::new(11);
        convert_tree_and_ground(&mut w, &mut rng, 30, 20, 2, 323, 5, None);
        // The base: frameX 0, frameY 22*Next(0,3) (`:55531-55532`).
        let base = w.tile(30, 20).unwrap();
        assert_eq!(base.kind, 5);
        assert_eq!(base.frame_x, 0);
        assert!(matches!(base.frame_y, 0 | 22 | 44));
        // The top: frameX 22, frameY 22*Next(9,12) (`:55555-55556`).
        let top = w.tile(30, 17).unwrap();
        assert_eq!(top.kind, 5);
        assert_eq!(top.frame_x, 22);
        assert!(matches!(top.frame_y, 198 | 220 | 242));
        // The middle cells: the branch lottery rows (`:55577-55591`).
        for y in [18, 19] {
            let t = w.tile(30, y).unwrap();
            assert_eq!(t.kind, 5);
            assert!(matches!(t.frame_x, 0 | 22 | 44));
            assert!(t.frame_y % 22 == 0 && (0..6).contains(&(t.frame_y / 22)));
        }
        assert_eq!(w.tile(30, 21).unwrap().kind, 2);
    }

    #[test]
    fn w4_f25_c7_the_vanity_branch_retype_and_the_base_marker_kill() {
        let mut w = World::new("t".into(), 64, 64);
        for y in 18..=20 {
            put(&mut w, 30, y, 5);
        }
        put(&mut w, 30, 21, 2);
        // Side markers pointing at the trunk column: left +1 (44@198),
        // right -1 (88@66) at the middle row.
        put(&mut w, 29, 19, 5);
        let i = w.index(29, 19);
        w.tiles[i].frame_x = 44;
        w.tiles[i].frame_y = 198;
        put(&mut w, 31, 19, 5);
        let i = w.index(31, 19);
        w.tiles[i].frame_x = 88;
        w.tiles[i].frame_y = 66;
        let mut rng = crate::UnifiedRandom::new(3);
        // old != 323: the _Branches path, RNG-free.
        convert_tree_and_ground(&mut w, &mut rng, 30, 20, 109, 5, 596, None);
        assert_eq!(w.tile(29, 19).unwrap().kind, 596, "the left marker retypes");
        assert_eq!(w.tile(31, 19).unwrap().kind, 596, "the right marker retypes");
        assert_eq!(w.tile(30, 20).unwrap().kind, 596);
        assert_eq!(w.tile(30, 21).unwrap().kind, 109);
        // A base cell that IS a branch marker dies instead (`:55484-55492`).
        let mut w2 = World::new("t".into(), 64, 64);
        put(&mut w2, 30, 20, 5);
        let i = w2.index(30, 20);
        w2.tiles[i].frame_x = 44;
        w2.tiles[i].frame_y = 198;
        put(&mut w2, 30, 21, 2);
        convert_tree_and_ground(&mut w2, &mut rng, 30, 20, 53, 5, 323, None);
        assert!(
            !w2.tile(30, 20).unwrap().active(),
            "the marker base is killed"
        );
        assert_eq!(w2.tile(30, 21).unwrap().kind, 2, "no ground write on the kill arm");
    }

    /// C1098 / `WorldGen.cs:64064-64110` + `Framing.cs:426-439`:
    /// `GetTreeBottom` reads `GetTileSafely`, whose out-of-world answer is a
    /// default inactive Tile: no early return, the downward walk still runs.
    #[test]
    fn a5_c1098_tree_bottom_oob_start_walks_down_like_get_tile_safely() {
        let mut w = World::new("t".into(), 64, 64);
        for x in 0..64 {
            put(&mut w, x, 30, 2);
        }
        // y < 0, x in world: walks down to the ground row (family resolves).
        assert_eq!(tree_bottom(&w, 10, -3), (10, 30));
        // x out of world: every cell is GetTileSafely's default inactive, so
        // the walk ends at maxTilesY - 1.
        assert_eq!(tree_bottom(&w, 100, 5), (100, 63));
        assert_eq!(tree_bottom(&w, -2, 5), (-2, 63));
        // In-world marker shift still applies before the walk.
        put(&mut w, 20, 25, 5);
        let i = w.index(20, 25);
        w.tiles[i].frame_x = 66; // num = 3, num2 = 0 -> bx = 21
        assert_eq!(tree_bottom(&w, 20, 25), (21, 30));
    }
}
