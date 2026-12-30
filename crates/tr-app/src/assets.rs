//! Terraria asset loading: real game textures extracted from `.xnb` to PNG.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use rayon::prelude::*;
use tr_core::World;
use tr_render::{AtlasImage, SheetLayout};

pub fn usage(world: &World) -> (BTreeSet<u16>, BTreeSet<u16>) {
    let mut tiles = BTreeSet::new();
    let mut walls = BTreeSet::new();
    for t in &world.tiles {
        // Tile id 0 is dirt, not air; only the active flag distinguishes air.
        if t.active() {
            tiles.insert(t.kind);
        }
        if t.wall != 0 {
            walls.insert(t.wall);
        }
    }
    (tiles, walls)
}

pub fn image_name_for_tile(kind: u16) -> String {
    format!("Tiles_{kind}")
}

pub fn image_name_for_wall(wall: u16) -> String {
    format!("Wall_{wall}")
}

/// Collects the `<prefix><id>.xnb` ids present in the content `Images` dir,
/// sorted ascending so the atlas layout is reproducible. `keep` filters ids out.
/// Non-matching files (`Tiles_*` &c.) and non-numeric suffixes are ignored; a
/// missing dir yields an empty list. `read_dir` cannot yield two entries with the
/// same name, so the list is duplicate-free by construction (no `dedup` pass).
fn enumerate_prefixed_ids(
    images_dir: &Path,
    prefix: &str,
    keep: impl Fn(u16) -> bool,
) -> Vec<u16> {
    let Ok(entries) = std::fs::read_dir(images_dir) else {
        return Vec::new();
    };
    let mut ids: Vec<u16> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let id = name.strip_prefix(prefix)?.strip_suffix(".xnb")?;
            let id = id.parse::<u16>().ok()?;
            keep(id).then_some(id)
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// Every `Item_<id>.xnb` present in the content `Images` dir, sorted ascending
/// (see [`enumerate_prefixed_ids`]).
fn enumerate_item_icon_ids(images_dir: &Path) -> Vec<u16> {
    enumerate_prefixed_ids(images_dir, "Item_", |_| true)
}

/// `ItemID.Sets.TextureCopyLoad` (`ItemID.cs:1094`), transcribed verbatim in
/// source order: each `(id, source)` pair means `TextureAssets.Item[id] =
/// TextureAssets.Item[source]` (`AssetInitializer.cs:420-424`) — the alias id
/// borrows the source item's sprite instead of loading its own
/// `Images/Item_<id>` file. The `-1` in the C# set is the "load the file"
/// sentinel and is represented here by a missing pair. `3705`/`3706` name
/// `3665`, which itself aliases `48`; [`resolve_texture_copy_load`] walks the
/// chain to the file-backed id exactly like the C# ascending fill does.
const TEXTURE_COPY_LOAD: &[(u16, u16)] = &[
    (3665, 48),
    (3666, 306),
    (3667, 328),
    (3668, 625),
    (3669, 626),
    (3670, 627),
    (3671, 680),
    (3672, 681),
    (3673, 831),
    (3674, 838),
    (3675, 914),
    (3676, 952),
    (3677, 1142),
    (3678, 1298),
    (3679, 1528),
    (3680, 1529),
    (3681, 1530),
    (3682, 1531),
    (3683, 1532),
    (3684, 2230),
    (3685, 2249),
    (3686, 2250),
    (3687, 2526),
    (3688, 2544),
    (3689, 2559),
    (3690, 2574),
    (3691, 2612),
    (3692, 2613),
    (3693, 2614),
    (3694, 2615),
    (3695, 2616),
    (3696, 2617),
    (3697, 2618),
    (3698, 2619),
    (3699, 2620),
    (3700, 2748),
    (3701, 2814),
    (3703, 3125),
    (3702, 3180),
    (3704, 3181),
    (3705, 3665),
    (3706, 3665),
    (4713, 4712),
    (5167, 5156),
    (5188, 5177),
    (5209, 5198),
    (5567, 5556),
    (5620, 5609),
    (5708, 5697),
    (5731, 5720),
    (5754, 5745),
    (5776, 5763),
    (5797, 5784),
    (5818, 5805),
    (5839, 5826),
    (5857, 5846),
    (5878, 5865),
    (5897, 5886),
    (5918, 5905),
    (5952, 5939),
    (5974, 5962),
    (5995, 5982),
    (6018, 6005),
    (6041, 6028),
    (6064, 6051),
    (6087, 6074),
    (6131, 6118),
];

/// The `TextureCopyLoad` source for an aliased item id, or `None` when the id
/// loads its own `Images/Item_<id>` file (the C# `-1` case).
fn texture_copy_load_source(id: u16) -> Option<u16> {
    TEXTURE_COPY_LOAD
        .iter()
        .find(|&&(copy, _)| copy == id)
        .map(|&(_, source)| source)
}

/// Walks `TextureCopyLoad` aliases to the id whose file actually exists.
/// `3705`/`3706` -> `3665` -> `48` (`ItemID.cs:1094`); the C# fills the
/// texture array in ascending id order, so by the time an alias is assigned its
/// source is already the file-backed sprite, not another alias.
fn resolve_texture_copy_load(id: u16) -> u16 {
    let mut resolved = id;
    // Bounded by the table length so a malformed cycle cannot loop forever.
    for _ in 0..TEXTURE_COPY_LOAD.len() {
        match texture_copy_load_source(resolved) {
            Some(next) => resolved = next,
            None => break,
        }
    }
    resolved
}

/// Applies `TextureCopyLoad` to the file-backed `Item_<id>` rect map: every
/// alias id receives its resolved source's rect (`AssetInitializer.cs:420-424`).
/// An alias file that happens to exist is overridden — the C# `if/else` never
/// loads the alias's own file when `TextureCopyLoad[i] != -1`.
fn apply_texture_copy_load(icons: &mut HashMap<u16, tr_render::SheetRect>) {
    for &(id, _) in TEXTURE_COPY_LOAD {
        let resolved = resolve_texture_copy_load(id);
        if let Some(rect) = icons.get(&resolved).copied() {
            icons.insert(id, rect);
        }
    }
}

/// The `Images/Buff_<id>.xnb` icon ids (`enumerate_item_icon_ids`'s shape).
fn enumerate_buff_icon_ids(images_dir: &Path) -> Vec<u16> {
    enumerate_prefixed_ids(images_dir, "Buff_", |_| true)
}

/// The `Images/Gore_<id>.xnb` sheet ids (`enumerate_item_icon_ids`'s shape) —
/// `AssetInitializer.cs:438-441` fills `TextureAssets.Gore[l]` with
/// `Images/Gore_<l>` for the whole range. The two ambient leaf gores
/// (910/911) are excluded: they already ride `STATIC_SHEET_NAMES` at their
/// fixed slot, so a second decode would double-pack them.
fn enumerate_gore_sheet_ids(images_dir: &Path) -> Vec<u16> {
    enumerate_prefixed_ids(images_dir, "Gore_", |id| id != 910 && id != 911)
}

/// The `Images/ItemFlame_<id>.xnb` held-item flame sheets (`AssetInitializer.cs:
/// 450-453`, `TextureAssets.ItemFlame[0..Count]`): A09-0163. Enumerated like
/// the item/buff/gore ids — a missing file just leaves that id's overlay off.
fn enumerate_item_flame_ids(images_dir: &Path) -> Vec<u16> {
    enumerate_prefixed_ids(images_dir, "ItemFlame_", |_| true)
}

/// The two halves of the atlas content: the world-derived sheets (the tile and
/// wall sheets this world's usage scan asked for) and the world-independent
/// ones (backgrounds, NPCs, items, UI, …).
///
/// The split exists so a world swap can re-decode only the small world half and
/// re-pack the previous static half: the static sheets are the bulk of the
/// decode time (a full boot decode measured ~1.4 s with the retail content) and
/// none of them depend on the world. Concatenating `world ++ static` reproduces
/// the pre-split list's order exactly, so the atlas layout — and every UV — is
/// unchanged.
pub type WorldSheets = (Vec<AtlasImage>, Vec<AtlasImage>);

/// Every sheet the atlas needs for `world`, as `(world_half, static_half)` —
/// concatenate the two in that order to get the pre-split list.
pub fn load_world_images(
    dir: &Path,
    world: &World,
    tiles: &BTreeSet<u16>,
    walls: &BTreeSet<u16>,
) -> Result<WorldSheets> {
    Ok((
        load_world_sheets(dir, world, tiles, walls)?,
        load_static_sheets(dir),
    ))
}

/// The world-dependent half of [`load_world_images`]: the tile and wall sheets
/// the usage scan asked for, the surface-background layer sheets of this
/// world's own styles, plus the dirt fallback.
pub fn load_world_sheets(
    dir: &Path,
    world: &World,
    tiles: &BTreeSet<u16>,
    walls: &BTreeSet<u16>,
) -> Result<Vec<AtlasImage>> {
    let mut images = Vec::new();
    let mut missing = Vec::new();

    // C5: decode sheets on Rayon's pool. `par_iter().collect()` keeps iterator
    // order, so the atlas layout (and every UV) stays bit-identical to the
    // sequential loader.
    let tile_images: Vec<(u16, Result<AtlasImage>)> = tiles
        .par_iter()
        .map(|&kind| {
            (
                kind,
                load_png(dir, &image_name_for_tile(kind), SheetLayout::Tile),
            )
        })
        .collect();
    for (kind, result) in tile_images {
        match result {
            Ok(img) => images.push(img),
            Err(_) => missing.push(image_name_for_tile(kind)),
        }
    }

    let wall_images: Vec<(u16, Result<AtlasImage>)> = walls
        .par_iter()
        .map(|&wall| {
            (
                wall,
                load_png(dir, &image_name_for_wall(wall), SheetLayout::Wall),
            )
        })
        .collect();
    for (wall, result) in wall_images {
        match result {
            Ok(img) => images.push(img),
            Err(_) => missing.push(image_name_for_wall(wall)),
        }
    }

    // The surface-background layer sheets of *this* world's own style variants
    // (`Main.corruptBG`/`jungleBG`/`snowBG`/`hallowBG`/`crimsonBG`/`desertBG`/
    // `oceanBG`/`mushroomBG`, filled by `WorldGen.setBG`). They belong in the
    // world half: which `Background_<id>` files exist depends on the world's
    // rolled styles, and the whole variant set is ~300 MB — every world packs
    // only its own eight styles. `-1` is a layer the C# never draws, so no
    // sheet is packed for it.
    let mut bg_ids = world_bg_sheet_ids(world);
    // The per-biome underground backdrop pages (`Main.cs:55274-55470`): the
    // cave style is picked per frame from `caveBackStyle`/the zone metrics, so
    // the whole 22-case table's possible sheets ride along (they are tiny
    // tiled strips). Kept out of `world_bg_sheet_ids` so the budget guard's
    // surface-only twin stays unchanged.
    bg_ids.extend(underground_bg_sheet_ids());
    // W4-g70: the four forest sets' own sheets (`SetForestBGSet` ids — tree
    // lines AND hills). The animated hill families (94/114-116, 180-183) and
    // the far-row swaps (168-170) are packed whole so the update-side
    // animation can swap ids without a re-pack; the 173 tree line's four
    // draw-time frames (251..254, `Main.cs:63054-63061`) ride along too.
    for n in 0..4 {
        let (mnt, tree) = world.forest_bg(n);
        bg_ids.extend(mnt.into_iter().chain(tree).filter(|&id| id >= 0));
        if mnt[1] == 94 {
            bg_ids.extend([114, 115, 116, 168, 169, 170]);
        }
        if (180..=183).contains(&mnt[1]) {
            bg_ids.extend([181, 182, 183]);
        }
        if tree[0] == 173 {
            bg_ids.extend([251, 252, 253, 254]);
        }
    }
    bg_ids.sort_unstable();
    bg_ids.dedup();
    let bg_images: Vec<(i32, Result<AtlasImage>)> = bg_ids
        .par_iter()
        .filter(|&&id| {
            // a19-assets-enum-3 — the slot-0 default world re-rolls ten
            // `Background_<id>` sheets that `STATIC_SHEET_NAMES` already
            // packs (7/8/20/21/28/35..39 and the 50..52 tree lines). Decode
            // them once, in the static half: `Atlas::build_ref` keeps the
            // first occurrence per name, so the world copies were decoded and
            // then dropped.
            !static_bg_sheet_ids().contains(&id)
        })
        .map(|&id| {
            (
                id,
                load_png(dir, &format!("Background_{id}"), SheetLayout::Raw),
            )
        })
        .collect();
    for (id, result) in bg_images {
        match result {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing background texture Background_{id}"),
        }
    }

    // J5-13: the hell parallax stack's five sheets for this world's rolled
    // `setBG(9)` style (`WorldGen.cs:7557-7583`, `setBG` at `:7163`). They live
    // under `Images/Backgrounds/Underworld <id>`; the style maps to the five ids.
    // The sheets are large (style 1's pair is 2048-wide) but the multi-page
    // atlas packs them; `make_sky_assets` resolves the same five names.
    let underworld_ids =
        crate::render::underworld_bg::underworld_bg_set(world.underworld_bg_style as i32);
    let underworld_images: Vec<Result<AtlasImage>> = underworld_ids
        .par_iter()
        .map(|&id| {
            load_png(
                dir,
                &format!("Backgrounds/Underworld {id}"),
                SheetLayout::Raw,
            )
        })
        .collect();
    for (id, result) in underworld_ids.iter().zip(underworld_images) {
        match result {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing underworld background texture {id}"),
        }
    }

    // J5-3/J5-4: the horizon / fog sheets `NextHorizonRenderer.LoadTextures`
    // (`NextHorizonRenderer.cs:37-64`) and the fog tile (`Main.cs:61282-61298`) read. They ride the WORLD
    // half (not `STATIC_SHEET_NAMES`) so the 8192-px bg budget guard's
    // `bg ++ static ++ font` trial baseline is unchanged.
    const HORIZON_SHEET_NAMES: &[&str] = &[
        "Misc/Sunrise/Sunrise_Blue",
        "Misc/Sunrise/Sunrise_Violet",
        "Misc/Sunrise/Sunrise_Yellow",
        "Misc/Sunrise/Sunrise_Aluminum",
        "Misc/Sunset/Sunset_Blue",
        "Misc/Sunset/Sunset_Dark",
        "Misc/Sunset/Sunset_Pink",
        "Misc/Sunset/Sunset_Red",
        "Misc/Sunflare/colorgradient",
        "Misc/Sunflare/colorgradientdither",
        "Background_49",
    ];
    let horizon_images: Vec<Result<AtlasImage>> = HORIZON_SHEET_NAMES
        .par_iter()
        .map(|name| load_png(dir, name, SheetLayout::Raw))
        .collect();
    for (name, result) in HORIZON_SHEET_NAMES.iter().zip(horizon_images) {
        match result {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing horizon/fog sheet {name}"),
        }
    }

    // Fallback sheet so unknown ids still render something instead of vanishing.
    if !images.iter().any(|i| i.name == "Tiles_0") {
        if let Ok(img) = load_png(dir, "Tiles_0", SheetLayout::Tile) {
            images.push(img);
        }
    }

    if !missing.is_empty() {
        log::warn!(
            "{} world sheets have no matching texture (first 10: {:?})",
            missing.len(),
            &missing[..missing.len().min(10)]
        );
    }

    Ok(images)
}

/// The numeric ids of the `Background_<id>` rows in [`STATIC_SHEET_NAMES`],
/// parsed once so the world-sheet filter tests membership without allocating a
/// `String` per id or linearly scanning the whole static list.
fn static_bg_sheet_ids() -> &'static BTreeSet<i32> {
    static IDS: OnceLock<BTreeSet<i32>> = OnceLock::new();
    IDS.get_or_init(|| {
        STATIC_SHEET_NAMES
            .iter()
            .filter_map(|name| name.strip_prefix("Background_")?.parse().ok())
            .collect()
    })
}

/// The sorted, deduped `Background_<id>` sheet ids the world's own surface
/// styles ask for (`load_world_sheets`'s bg half). The eight biome variants +
/// the desert variant rows + the snow mountains + the ocean id; `-1` layers
/// (the C# never draws them) are dropped. Extracted so the atlas budget guard
/// ([`fit_bg_styles_to_atlas`]) can recompute the set after a style revert.
pub(crate) fn world_bg_sheet_ids(world: &World) -> Vec<i32> {
    BgStyleBytes::from_world(world).sheet_ids()
}

/// The per-biome underground `Background_<id>` pages the 22-case style table
/// (`Main.DrawBackground_UpdateBackgroundStyles`, `Main.cs:55274-55470`; see
/// `render::bg_styles::background_style_sheets`) can select: the ice sets
/// (32/33/34/40, 117..120, 160..167), the glowshroom/cavern sets (62..89),
/// the hell transition rows and the 146..156 jungle rows (128..=167), the
/// deep-cavern evil/snow rock variants (188..=206) and the beach pairs
/// (290..=297). The classic ids 1/2/3/4/6 and 125..127 / 185..187 already
/// ride `STATIC_SHEET_NAMES`; `assets::load_world_sheets` packs this table in
/// the world half. Not part of [`world_bg_sheet_ids`]: the budget guard's
/// `BgStyleBytes::sheet_ids` twin must stay surface-only.
pub(crate) fn underground_bg_sheet_ids() -> Vec<i32> {
    let mut ids: Vec<i32> = vec![
        32, 33, 34, 40, // style 1 iceBackStyle 0 (40/33/34/32) + styles 15..17
        62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83,
        84, 85, 86, 87, 88, 89, // styles 2..9 + 12..17 slot 0..2
        117, 118, 119, 120, 121, 122, 123, 124, // iceBackStyle 1/3 + style 10
        160, 161, 162, 163, 164, 165, 166, 167, // iceBackStyle 1/2/3 slots 0/2
    ];
    ids.extend(128..=167); // hell transition rows (128+hell etc.) + jungle 146..156
    ids.extend(188..=206); // styles 12..17 rock variants (worldID % n)
    ids.extend(290..=297); // styles 18..21 (beach pairs)
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The eight biome style bytes the atlas budget guard reverts (the `setBG`
/// 1..8 slots, in slot order). A lightweight snapshot — the guard trials
/// reverts on this copy, never the whole `World` (the tile grid is megabytes).
#[derive(Clone, Copy)]
pub(crate) struct BgStyleBytes {
    pub corrupt: u8,
    pub jungle: u8,
    pub snow: u8,
    pub hallow: u8,
    pub crimson: u8,
    pub desert: u8,
    pub ocean: u8,
    pub mushroom: u8,
}

impl BgStyleBytes {
    /// Snapshot the world's eight biome style bytes (the runtime render
    /// styles: a slot the atlas-overflow guard reverted for packing reads 0,
    /// while the persisted `*_bg_style` fields stay untouched).
    pub(crate) fn from_world(world: &World) -> Self {
        Self {
            corrupt: world.surface_bg_style(1),
            jungle: world.surface_bg_style(2),
            snow: world.surface_bg_style(3),
            hallow: world.surface_bg_style(4),
            crimson: world.surface_bg_style(5),
            desert: world.surface_bg_style(6),
            ocean: world.surface_bg_style(7),
            mushroom: world.surface_bg_style(8),
        }
    }

    /// The sorted, deduped bg sheet ids for these style bytes (the same set
    /// `world_bg_sheet_ids` computes from a `World`).
    fn sheet_ids(&self) -> Vec<i32> {
        let desert = tr_core::world::desert_bg_set(self.desert as i32);
        let mut ids: Vec<i32> = [
            tr_core::world::surface_bg_texture_ids(1, self.corrupt as i32)
                .unwrap_or([-1; 3]),
            tr_core::world::surface_bg_texture_ids(2, self.jungle as i32)
                .unwrap_or([-1; 3]),
            tr_core::world::surface_bg_texture_ids(3, self.snow as i32)
                .unwrap_or([-1; 3]),
            tr_core::world::surface_bg_texture_ids(4, self.hallow as i32)
                .unwrap_or([-1; 3]),
            tr_core::world::surface_bg_texture_ids(5, self.crimson as i32)
                .unwrap_or([-1; 3]),
            desert[0],
            desert[1],
            desert[2],
            desert[3],
            tr_core::world::surface_bg_texture_ids(8, self.mushroom as i32)
                .unwrap_or([-1; 3]),
        ]
        .into_iter()
        .flatten()
        .chain(tr_core::world::snow_mountain_texture_ids(self.snow as i32))
        .chain([tr_core::world::ocean_bg_texture_id(self.ocean as i32)])
        .filter(|&id| id >= 0)
        .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Revert one `setBG` slot (1..8) to slot-0.
    fn revert(&mut self, slot: i32) {
        match slot {
            1 => self.corrupt = 0,
            2 => self.jungle = 0,
            3 => self.snow = 0,
            4 => self.hallow = 0,
            5 => self.crimson = 0,
            6 => self.desert = 0,
            7 => self.ocean = 0,
            8 => self.mushroom = 0,
            _ => {}
        }
    }
}

/// The eight biome style slots the atlas budget guard can revert to slot-0,
/// in a FIXED order (the C# `setBG` slot order 1..8). The forest tree sets
/// (0/10/11/12) and the underworld (9) are NOT reverted here — g70/g72 own
/// their draw sides and their sheets are not in the surface-bg world half.
const BG_BUDGET_SLOTS: [i32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

/// The atlas budget guard (W4-g71 wiring): a rolled non-default surface style
/// can push the world-half `Background_<id>` sheets past the 8192 px strict-GPU
/// bound (the style-0 baseline packs ~7847 px; non-default styles add 336–1503
/// px, measured — research/92 §2). Rather than overflow, revert the offending
/// biome styles to slot-0 (the classic look) until the set fits.
///
/// Deterministic + greedy: try the full rolled set first; if it overflows,
/// revert the slots one at a time in `BG_BUDGET_SLOTS` order, recomputing the
/// sheet set after each, until the packed height fits. Returns the list of
/// reverted `setBG` slots (empty when the rolled set already fits, and also
/// empty when even the all-slot-0 set still overflows — the static/world half
/// alone is over budget, so a revert cannot help; keeping the world's look is
/// the lossless choice, the caller logs the overflow). The caller
/// applies the reverts to the render lookups only (`World::revert_surface_bg_for_atlas`,
/// never the persisted style bytes) and rebuilds the atlas — the same
/// revert-then-repack the C# avoids by drawing surface bgs outside the tile
/// atlas (the S1-G-13 background-target family, the long-term fix).
///
/// `pack_height` is the skyline packer's height for a candidate bg-id set
/// (the caller closes over the static half + the real packer). Pure over its
/// inputs — no RNG, no global state.
pub(crate) fn fit_bg_styles_to_atlas(
    styles: BgStyleBytes,
    mut pack_height: impl FnMut(&[i32]) -> u32,
    max_height: u32,
) -> Vec<i32> {
    let mut reverted = Vec::new();
    let mut trial = styles;
    if pack_height(&trial.sheet_ids()) <= max_height {
        return reverted;
    }
    let mut fits = false;
    for slot in BG_BUDGET_SLOTS {
        trial.revert(slot);
        reverted.push(slot);
        if pack_height(&trial.sheet_ids()) <= max_height {
            fits = true;
            break;
        }
    }
    // The guard only makes sense when the overflow is the *rolled bg set's*
    // contribution. If even the all-slot-0 set overflows, the static/world-
    // half input alone is already over the budget (the full armor texture
    // family pushes it past 8192 on this content; the multi-page repack is
    // research/113), and reverting the world's biomes cannot buy a pixel
    // back. Keep the rolled styles and let the caller log the overflow: the
    // C# has no such revert (surface bgs draw outside the tile atlas,
    // S1-G-13), so stripping every biome's look would be a pure visual loss.
    if !fits {
        return Vec::new();
    }
    reverted
}

/// Review N1: the budget guard's FIXED world-half sheet set — every world
/// sheet EXCEPT the rolled `Background_<id>` style sheets. Those are supplied
/// per trial by [`fit_bg_styles_to_atlas`]'s `bg_ids`, so excluding the rolled
/// copies lets a revert actually SHRINK the pack. (Keeping them made the trial
/// `rolled ∪ reverted`; `packed_height` dedups by name and keeps the first
/// occurrence, so the removed sheets still counted and `fits` was never true.)
///
/// The new J5 horizon/fog (`Misc/...`, `Background_49`) and the
/// `Backgrounds/Underworld <id>` sheets stay fixed — they are not part of the
/// revert set.
pub(crate) fn bg_guard_fixed_sheets<'a>(
    world_half: &'a [AtlasImage],
    rolled_bg_ids: &[i32],
) -> Vec<&'a AtlasImage> {
    let rolled: std::collections::HashSet<String> = rolled_bg_ids
        .iter()
        .map(|id| format!("Background_{id}"))
        .collect();
    world_half
        .iter()
        .filter(|img| !rolled.contains(&img.name))
        .collect()
}

/// `Images/Misc/MoonExplosion/*` sheet names, in the order
/// [`Lookups::moon_explosion`] indexes them (`MoonlordDeathDrama.cs:231-242`).
const MOON_EXPLOSION_SHEETS: [&str; 5] = [
    "Misc/MoonExplosion/Spine",
    "Misc/MoonExplosion/Shoulder",
    "Misc/MoonExplosion/Torso",
    "Misc/MoonExplosion/Head",
    "Misc/MoonExplosion/Explosion",
];

/// `Images/Misc/Sunflare/Lens/*` sheet names, in the order
/// [`Lookups::sunflare_lens`] indexes them (`NextHorizonRenderer.cs:57-62`):
/// the blurry point, the sharp point, the bokeh (`Flare1`), the spectra
/// (`Flare2`).
const SUNFLARE_LENS_SHEETS: [&str; 4] = [
    "Misc/Sunflare/Lens/PointBlurry",
    "Misc/Sunflare/Lens/PointSharp",
    "Misc/Sunflare/Lens/Flare1",
    "Misc/Sunflare/Lens/Flare2",
];

/// Every whole-image sheet the static half of the atlas packs, in a fixed
/// order. Exposed so the renderer's tests can assert that a sheet a draw arm
/// asks `sky_tex` for is actually in here — the M4-NPC-3v bug was exactly that
/// (`NPC_396-429`/`518` were missing and every lunar kind drew nothing).
/// The world-card icon variants `AWorldListItem.GetSeedIcon` (`AWorldListItem.cs:
/// 187-200`) can request, K5-10. The full cross-product the C# builds from
/// `Icon` + optional `Hallow` + evil (`Corruption`/`Crimson`) + seed suffix:
/// the plain four, the Drunk pair, the two Zenith (Everything) sheets, the
/// twenty-four base-`Icon`/`Hallow`-evil variants for the six special seeds
/// and the Skyblock sheet. The port name drops the C# `Images/` root. Packed
/// as the world-select's `ui_world_icon` cycling set (`Lookups::world_icons`).
pub(crate) const WORLD_ICON_SHEETS: &[&str] = &[
    // The plain seed (`GetSeedIcon("")`, evilVariants + hardmodeVariants).
    "UI/IconCrimson",
    "UI/IconCorruption",
    "UI/IconHallowCrimson",
    "UI/IconHallowCorruption",
    // Zenith (`GetSeedIcon("Everything", hardmodeVariants: true,
    // evilVariants: false)`) — the animated sheet is the draw arm; these are
    // the static fallback the port cycles.
    "UI/IconEverything",
    "UI/IconHallowEverything",
    // The Zenith animated sheet (`GetIconElement`, `AWorldListItem.cs:175`):
    // `Images/UI/IconEverythingAnimated`, 7x16 cells drawn by `UpdateGlitchAnimation`.
    "UI/IconEverythingAnimated",
    // Drunk (`CorruptionCrimson`, hardmodeVariants true, evilVariants false).
    "UI/IconCorruptionCrimson",
    "UI/IconHallowCorruptionCrimson",
    // The six special seeds, each with both evil + hardmode variants.
    "UI/IconCorruptionFTW",
    "UI/IconCrimsonFTW",
    "UI/IconHallowCorruptionFTW",
    "UI/IconHallowCrimsonFTW",
    "UI/IconCorruptionNotTheBees",
    "UI/IconCrimsonNotTheBees",
    "UI/IconHallowCorruptionNotTheBees",
    "UI/IconHallowCrimsonNotTheBees",
    "UI/IconCorruptionAnniversary",
    "UI/IconCrimsonAnniversary",
    "UI/IconHallowCorruptionAnniversary",
    "UI/IconHallowCrimsonAnniversary",
    "UI/IconCorruptionDontStarve",
    "UI/IconCrimsonDontStarve",
    "UI/IconHallowCorruptionDontStarve",
    "UI/IconHallowCrimsonDontStarve",
    "UI/IconCorruptionRemix",
    "UI/IconCrimsonRemix",
    "UI/IconHallowCorruptionRemix",
    "UI/IconHallowCrimsonRemix",
    "UI/IconCorruptionTraps",
    "UI/IconCrimsonTraps",
    "UI/IconHallowCorruptionTraps",
    "UI/IconHallowCrimsonTraps",
    // Skyblock (`GetSeedIcon("Skyblock", hardmodeVariants: false,
    // evilVariants: false)`).
    "UI/IconSkyblock",
];

pub(crate) const STATIC_SHEET_NAMES: &[&str] = &[
        // `WallDrawing.cs:184-196`: the blend-outline strip texture.
        "Wall_Outline",
        "Background_0",
        // Underground: `Background_1` is the surface transition row, `Background_2`
        // the tiled dirt backdrop (`_drawBackground_backTexture[0]/[1]`).
        "Background_1",
        "Background_2",
        // Rock layer / hell (`DrawBackground_DrawRockLayer`/`_DrawMagmaLayer`):
        // `Background_3` rock bands, `Background_4` the rock-transition row the dirt
        // sheet ends with, `Background_6` the magma transition band
        // (`_drawBackground_backTexture[2]/[3]/[4]`); `125+hellBackStyle` is the
        // animated magma field (three 96 px frames) and `185+hellBackStyle` the hell
        // floor row (`Main.cs:55458-55470`). `Black_Tile` fills the underworld box.
        "Background_3",
        "Background_4",
        "Background_6",
        "Background_125",
        "Background_126",
        "Background_127",
        "Background_185",
        "Background_186",
        "Background_187",
        "Black_Tile",
        // Surface-background layer sets: forest mountains 7/8, snow mountains 35/36,
        // forest tree lines 50..52 and snow tree lines 37..39.
        "Background_7",
        "Background_8",
        "Background_35",
        "Background_36",
        "Background_37",
        "Background_38",
        "Background_39",
        "Background_50",
        "Background_51",
        "Background_52",
        "Background_28",
        "Background_21",
        "Background_20",
        // Desert mountain layers behind the dunes (`DrawSurfaceBG_BackMountainsStep1/2`).
        "Background_23",
        "Background_22",
        "Background_26",
        "Background_27",
        // `Main.cloudBG = new int[2] { 112, 113 }` (`Main.cs:634`): the two
        // storm cloud banks (`Main.cs:61045-61113`) - not the desert dunes.
        "Background_112",
        "Background_113",
        // J5-5/6: the world-independent far-mountain rows `DrawSurfaceBG`
        // asks for — the hallow "holy tiles" pair (`Main.cs:61156-61162`) and
        // the corruption/crimson/hallow-3 Step1/2 rows (`Main.cs:61531,
        // 61537, 61555, 61587, 61593, 61610, 61616`). Requested by
        // `render/sky.rs:954-963`; before J5-5/6 these ids were never packed
        // and every optional handle stayed `None`.
        "Background_18",
        "Background_19",
        "Background_24",
        "Background_25",
        "Background_42",
        "Background_246",
        "Background_247",
        "Sun",
        // `DrawSunAndMoon`'s event suns (`Main.cs:64645-64654`): Sun3 the
        // eclipse sun, Sun2 the Sunglasses head (head == 12) sun; Extra_280
        // the sunglasses overlay (`:64665`). W4-g70 lane 8.
        "Sun2",
        "Sun3",
        "Extra_280",
        // S1-G-1e wiring (a16-st1-1): `DrawSpecialTilesLegacy`'s two legacy
        // arms read `TextureAssets.SunOrb` (`TileDrawing.cs:8065`, the 237
        // Lihzahrd orb) and `TextureAssets.Extra[202]` (`:8160`, the 620
        // butterfly cage). Both register from `CacheSpecialDraws_Part1`
        // (`:4280-4287`) and draw at the tile pass tail (`:741`).
        "SunOrb",
        "Extra_202",
        // The event moons (`Main.cs:64681-64689`): the drunk seed's Smiley,
        // the Pumpkin Moon and the Frost Moon sheets (50x400 phase rows like
        // Moon_0..8; Smiley is one frame).
        "Moon_Smiley",
        "Moon_Pumpkin",
        "Moon_Snow",
        // `NextHorizonRenderer.DrawSun`'s flare sheets
        // (`NextHorizonRenderer.cs:179-183`,
        // `Images/Misc/Sunflare/flare1/flare2`).
        "Misc/Sunflare/flare1",
        "Misc/Sunflare/flare2",
        "Moon_0",
        "Moon_1",
        "Moon_2",
        "Moon_3",
        "Moon_4",
        "Moon_5",
        "Moon_6",
        "Moon_7",
        "Moon_8",
        "Star_0",
        "Star_1",
        "Star_2",
        "Star_3",
        // W4-f39: the SlimeSky's falling-slime sheets
        // (`SlimeSky.OnLoad`, `SlimeSky.cs:79-83` —
        // `Images/Misc/Sky_Slime_1..4`; 1/2 the common pair, 3 the 1/30
        // variant, 4 the 1/60 rare). Measured against the strict-GPU
        // bound with tools/atlas_sim.js: full gore+mount+font set
        // 8119 px → 8139 px with the four sheets (14x96, 14x120, 24x152,
        // 36x152) — fits 8192.
        "Misc/Sky_Slime_1",
        "Misc/Sky_Slime_2",
        "Misc/Sky_Slime_3",
        "Misc/Sky_Slime_4",
        // The ambient-sky creature sheets (`Images/Backgrounds/Ambience/*`, the
        // textures `Main.Assets.Request`ed by the `AmbientSky` entity classes).
        // `BoneSerpant.xnb` is skipped: `AmbientSky.Spawn` has no BoneSerpent
        // case and the entity class never sets a texture (`AmbientSky.cs:1054`).
        "Backgrounds/Ambience/ButterflySwarm1",
        "Backgrounds/Ambience/ButterflySwarm2",
        "Backgrounds/Ambience/LostKite",
        "Backgrounds/Ambience/Pegasus",
        "Backgrounds/Ambience/Vulture",
        "Backgrounds/Ambience/PixiePosse1",
        "Backgrounds/Ambience/PixiePosse2",
        "Backgrounds/Ambience/BirdsVShape",
        "Backgrounds/Ambience/Seagull",
        "Backgrounds/Ambience/Gastropod",
        "Backgrounds/Ambience/SlimeBalloons",
        "Backgrounds/Ambience/HellBat1",
        "Backgrounds/Ambience/HellBat2",
        "Backgrounds/Ambience/Bat1",
        "Backgrounds/Ambience/Bat2",
        "Backgrounds/Ambience/Bat3",
        "Backgrounds/Ambience/Wyvern",
        "Backgrounds/Ambience/FlyingShip",
        "Backgrounds/Ambience/AirBalloons_Large",
        "Backgrounds/Ambience/AirBalloons_Small",
        "Backgrounds/Ambience/EOC",
        "Backgrounds/Ambience/EOS1",
        "Backgrounds/Ambience/EOS2",
        "Backgrounds/Ambience/EOS3",
        "Backgrounds/Ambience/Crimera1",
        "Backgrounds/Ambience/Crimera2",
        "Backgrounds/Ambience/Crimera3",
        "Backgrounds/Ambience/Meteor",
        // The ambient leaf gores the generated world's trees can shed
        // (`WorldGen.GetTreeLeaf`: forest grass 910, palm sand 911).
        "Gore_910",
        "Gore_911",
        "Player_0_0",
        "Player_0_1",
        "Player_0_2",
        "Player_0_3",
        "Player_0_6",
        "Player_0_7",
        // `Players[skinVar, 9]` = `PlayerTextureID.ArmHand`: the front hand
        // drawn under `missingHand` (`PlayerDrawLayers.cs:3651` body frame /
        // `:3735` composite front-arm frame).
        "Player_0_9",
        // The arm-stack sheets the composite skin draws (`Players[skinVar, 5]`
        // the under-skin torso `PlayerDrawLayers.cs:1348`, `Players[skinVar, 8]`
        // the under-shirt sleeve `:1357`/`:3702`, `Players[skinVar, 13]` the
        // shirt sleeve `:1359`/`:3703`); `make_player_assets` requests all
        // three (entities.rs `make_player_assets`).
        "Player_0_5",
        "Player_0_8",
        "Player_0_13",
        "Player_0_10",
        "Player_0_11",
        "Player_0_12",
        "Player_Hair_1",
        // `TextureAssets.PlayerHairAlt` (`Player_HairAlt_1`): the alternate
        // hair strip (`PlayerDrawLayers.cs:210-214`).
        "Player_HairAlt_1",
        // W5-player-visual — the `UseNormalLayers` sheets the extra layers
        // read (`PlayerDrawLayers.cs:222-2601`, `:2912-4091`): the carpet,
        // stool, debuff/aura glow masks, pulley, solar shields, ice barrier,
        // frozen/webbed wraps, the Eyebrella cloud (`Projectile_238`) and the
        // eyelid strip (`Players[skinVar, 15]`).
        "Player_0_15",
        "FlyingCarpet",
        "PlayerPulley",
        "Frozen",
        "IceBarrier",
        "Projectile_238",
        // `TextureAssets.Projectile[861]`: the `drawingFootball` carried
        // sprite (`PlayerDrawLayers.cs:1429-1437`).
        "Projectile_861",
        "Extra_31",
        "Extra_32",
        "Extra_61",
        "Extra_62",
        "Extra_63",
        "Extra_67",
        // A07-0099 - `TextureAssets.Extra[279]` (`Images/Extra_279`):
        // `DrawPlayer_ChippysHeadband` (face slot 23, `PlayerDrawLayers.cs:2692`).
        "Extra_279",
        "Extra_74",
        "Extra_102",
        "Extra_152",
        "Glow_25",
        "Glow_217",
        "Glow_310",
        // `TextureAssets.Gem[j]` (`AssetInitializer.cs:760-763`) — the CTG
        // orbiting large-gem icons (`DrawPlayer_36_CTG`, `:3928-4005`).
        "Gem_0",
        "Gem_1",
        "Gem_2",
        "Gem_3",
        "Gem_4",
        "Gem_5",
        "Gem_6",
        // W4-c46 — `TextureAssets.Ghost` (`Images/Ghost`,
        // `AssetInitializer.cs:623`): the hardcore ghost's 4-row sheet
        // (`LegacyPlayerRenderer.DrawGhost`, `:514-524`).
        "Ghost",
        // The mount sheets of the M2-MOUNT-1 ground set (`MountData`
        // back/front textures, `Mount.cs:696-2567`): the named `Mount_*`
        // sheets plus the `Extra_*` files the C# binds through
        // `TextureAssets.Extra[...]` (horses 161-163, pogo 164, WoF goat
        // 169, Queen Slime 204) and Rudolph's three-part strip.
        "Rudolph_0",
        "Rudolph_1",
        "Rudolph_2",
        "Mount_Bunny",
        "Mount_Slime",
        "Mount_Scutlix",
        "Mount_ScutlixEyes",
        "Mount_ScutlixEyeGlow",
        "Mount_Unicorn",
        "Mount_Basilisk",
        "Extra_161",
        "Extra_162",
        "Extra_163",
        "Extra_164",
        "Extra_169",
        "Extra_204",
        // BUG-08: the invasion progress bar's icon sheets (`TextureAssets.Extra`
        // rows, each 32x32): frost moon 8, pumpkin moon 12, Old One's Army 79,
        // martians 10, pirates 11, frost legion 7, goblins 9 (`Main.cs:49071-49115`).
        // The Moon Lord parts' dedicated draw blocks (`Main.cs:24701-24960`):
        // the core's torso halves (13) + inner core (16), the hand's base plate
        // (17) and the eye sprite both the hand and the free eye share (19).
        "Extra_13",
        "Extra_16",
        "Extra_17",
        "Extra_19",
        // I7-10/I7-11/I7-12 — the King Slime's trapped ninja (`Ninja`,
        // `Main.cs:22940-22959`), the Queen Slime's wing strip
        // (`Extra_185`, `Main.cs:22481-22510`) and the Moon Lord arm
        // chains/head connectors (`Extra_14/15/18/25/26/29`,
        // `Main.cs:24706-24885`).
        "Ninja",
        "Extra_185",
        // A07-0053: the Queen Slime's jelly (Extra_186) and crown (Extra_177)
        // overlays (`Main.cs:24116`/`:24213`).
        "Extra_186",
        "Extra_177",
        "Extra_14",
        "Extra_15",
        "Extra_18",
        "Extra_25",
        "Extra_26",
        "Extra_29",
        "Extra_7",
        "Extra_8",
        "Extra_9",
        "Extra_10",
        "Extra_11",
        "Extra_12",
        "Extra_79",
        // The M2-MOUNT-2 hover/flyer set (`Mount.cs:1163-2532`): Pigron, the
        // Bee + its wing strip, the UFO + its glow, the Drill's three parts,
        // CuteFishron, Witch Broom (Extra_113), Pirate Ship (166), Dark Mage
        // Book (170), Lava Shark (172), Bat (274), Pixie (290/291).
        "Mount_Pigron",
        "Mount_Bee",
        "Mount_BeeWings",
        "Mount_UFO",
        "Mount_UFOGlow",
        "Mount_DrillRing",
        "Mount_DrillSeat",
        "Mount_DrillDiode",
        // S1-L-8b: the glow strips the mount rows now name (data-only until
        // the glow draw pass lands). The Drill's three `DrillMount[3..5]`
        // (`Mount.cs:1323`/`:1327`/`:1329`, `AssetInitializer.cs:754-756`).
        "Mount_Glow_DrillRing",
        "Mount_Glow_DrillSeat",
        "Mount_Glow_DrillDiode",
        "Mount_CuteFishron1",
        "Mount_CuteFishron2",
        "Extra_113",
        "Extra_166",
        "Extra_170",
        "Extra_172",
        "Extra_274",
        "Extra_290",
        "Extra_291",
        // W4-g55: the loadout-button sheet (`TextureAssets.Extra[259]`,
        // `Main.DrawLoadoutButtons:41950`) — a 3x3 grid (frameX = idle/active/
        // hover, frameY = the loadout index).
        "Extra_259",
        // W4-g55: the loadout-share corner badges (`ItemSlot.cs:2733-2746`):
        // Extra_310..312 = "this live item is shared FROM loadout 1/2/3"
        // (`num18 = CurrentLoadoutIndex`), Extra_313..315 = "this air slot is
        // filled BY a shared item from loadout 1/2/3" (`num16 =
        // sharedFromLoadout`). Single-frame sheets drawn at the slot corner.
        "Extra_310",
        "Extra_311",
        "Extra_312",
        "Extra_313",
        "Extra_314",
        "Extra_315",
        // S1-L-8b: the `TextureAssets.GlowMask` strips the mount rows name —
        // SpookyWood 283 (`Mount.cs:1980`), WoF goat 284 (`:2095`), LavaShark
        // 285 (`:2187`), Bat 370 (`:2474`). They load as `Images/Glow_{id}`
        // (`AssetInitializer.cs:657-660`). Data-only until the glow draw pass.
        "Glow_283",
        "Glow_284",
        "Glow_285",
        "Glow_370",
        // The minecart rows and their `Mount.SetAsMinecart` cosmetic variants
        // (`Mount.cs:912-1110`): the base cart, the mech body + glow, wood and
        // fish cart textures, then the `Extra_*` strip per variant. S1-L-8b:
        // the names are the actual content files (`AssetInitializer.cs:740-746`)
        // — the old `MinecartMechMount*`/`MinecartWoodMount`/`Mount_FishMinecart`/
        // `Mount_DesertMinecart` spellings matched no `.xnb`.
        "Mount_Minecart",
        "Mount_MinecartMech",
        "Mount_MinecartMechGlow",
        "Mount_MinecartWood",
        "Mount_MinecartMineCarp",
        "Mount_MinecartDesert",
        "Extra_108",
        "Extra_109",
        "Extra_110",
        "Extra_111",
        "Extra_112",
        "Extra_115",
        "Extra_116",
        "Extra_117",
        "Extra_118",
        "Extra_119",
        "Extra_120",
        "Extra_121",
        "Extra_122",
        "Extra_123",
        "Extra_124",
        "Extra_125",
        "Extra_126",
        "Extra_127",
        "Extra_128",
        // A09-0171 — `TextureAssets.Extra[130]` (`Images/Extra_130`,
        // `AssetInitializer.cs:668-671`): the 13-frame biome icon strip drawn
        // by `CaptureInterface.DrawWaterChoices` (`CaptureInterface.cs:764-780`).
        "Extra_130",
        // S1-L-8b — the non-row overlay sheets `Mount.Draw`'s switch draws:
        // Pirate Minecart 35's 8-frame ExtraFrame overlay `Extra[142]`
        // (`Mount.cs:5964`), Coffin 38's `Extra[151]` (`:5984`), Slime 50's
        // `Extra[205]`/`[206]`/`[207]` (`:6010`, `:6020`, `:5917`) and the
        // Witch Broom 23 trinket `Extra[114]` (`:6069`).
        "Extra_114",
        "Extra_142",
        "Extra_151",
        "Extra_205",
        "Extra_206",
        "Extra_207",
        "Extra_150",
        "Extra_155",
        "Extra_165",
        "Extra_246",
        "Extra_251",
        // S1-L-8b: the S1-L-9 land-mount rows' sheets were never packed — the
        // Turtle (`Mount.cs:1112-1162`), GolfCart 17 (`:1694-1739`, Extra_97
        // + its Extra_96 back extra, `:1733-1734`), Flamingo 37 (`:1796-1841`, Extra_149),
        // SpookyWood 45 (`:1940-1985`, Extra_167), Santank 46 (`:1987-2039`,
        // Extra_168 body + tracks), Wolf 52 (`:2246-2308`, Extra_253/254),
        // Velociraptor 54 (`:2310-2360`, Extra_271/272), Rat 55
        // (`:2362-2415`, Extra_273) and the Chillemts 62-65
        // (`SetAsChillet` `:2670-2745`, Extra_301/302). Same silent-nothing
        // failure mode as M4-NPC-3v: the row names a sheet the atlas lacks.
        "Mount_Turtle",
        "Extra_96",
        "Extra_97",
        "Extra_149",
        "Extra_167",
        "Extra_168",
        "Extra_253",
        "Extra_254",
        "Extra_271",
        "Extra_272",
        "Extra_273",
        "Extra_301",
        "Extra_302",
        // S1-E-16 screen effects: `Extra_49` is the `ScreenObstruction` border
        // diamond (`ScreenObstruction.cs:53`), `Extra_98` the paladin-shield
        // boundary arc (`Main.cs:57248`) and `FlameRing` the inferno halo
        // (`Main.cs:64321`).
        "Extra_49",
        "Extra_98",
        "FlameRing",
        // W4-d13: the 650 Suspicious Looking Tentacle's spelunker-pointer
        // sprite (`TextureAssets.Extra[66]`, `Main.cs:34878`) — the draw
        // arm behind the pet's generic sprite (`:34879`).
        "Extra_66",
        // W4-d16 — the kite tail sheets (`Main.DrawKite`, `Main.cs:38135`/
        // `:38138-38313`): the stock `Extra[103]` plus the per-kind arms
        // (104 wyvern, 132/133/135-140/144-148).
        "Extra_103",
        "Extra_104",
        "Extra_132",
        "Extra_133",
        "Extra_135",
        "Extra_136",
        "Extra_137",
        "Extra_138",
        "Extra_139",
        "Extra_140",
        "Extra_144",
        "Extra_145",
        "Extra_146",
        "Extra_147",
        "Extra_148",
        // S1-G-1 wave D: the pylon crystal (`TextureAssets.Extra[181]`,
        // `TileDrawing.cs:8842`), the master-trophy relic (`Extra[198]`,
        // `:8796`) and the void lens's selection mask (`Extra[93]`,
        // `VoidLensHelper.cs:101`). The lens sprite itself is
        // `Projectile_734`, packed by `load_static_sheets`' projectile loop.
        "Extra_181",
        "Extra_198",
        "Extra_93",
        // W4-g84 follow-up: the MultiTileVines pass — the 660 shimmerfly jar's
        // `Extra[260]` white + HSL glow pair (`TileDrawing.cs:9706/:9714`) and
        // the 592 suspended brazier's `GlowMask[294]` (`:9636`).
        "Extra_260",
        // W4-f50 deviation 3: `TextureAssets.Beetle` = `Images/BeetleOrb`
        // (`AssetInitializer.cs:883`), the Beetle orb's 3-frame wing sheet
        // (`DrawPlayer_37_BeetleBuff`, `PlayerDrawLayers.cs:4007-4031`).
        "BeetleOrb",
        // W4-c39: the lantern-night sky (`LanternSky.cs:79`,
        // `TextureAssets.Extra[134]`) and the birthday-party balloons
        // (`PartySky.cs:88`, `Extra[69..71]`) + the town-NPC party hats
        // (`Main.DrawNPCExtras`, `Main.cs:27609`, `Extra[72]`).
        "Extra_134",
        "Extra_69",
        "Extra_70",
        "Extra_71",
        "Extra_72",
        // M419 (A08-0306/A08-0307): `TextureAssets.Extra[250]` is the Diva
        // Slime (681) overlay (`Main.DrawNPCExtras`, `Main.cs:27878-27880`)
        // and `TextureAssets.Extra[263]` the shimmer Mechanic's headgear
        // (`Main.DrawNPCDirect`, `Main.cs:23586-23589`).
        "Extra_250",
        "Extra_263",
        // W4-g12 doc-sweep: the glowing-mushroom-tree cap
        // (`TextureAssets.ShroomCap`, `AssetInitializer.cs:837` —
        // `Images/Shroom_Tops`, the 3-frame 62x42 strip
        // `TileDrawing.cs:994-1006` draws over a type-72 trunk top).
        "Shroom_Tops",
        // W4-g12 doc-sweep: the coin spin strips (`TextureAssets.Coin[0..3]`,
        // `AssetInitializer.cs:674` — `Images/Coin_<i>`, 1x8 frames,
        // `CoinSlot.DrawItemCoin` `CoinSlot.cs:254-258`).
        "Coin_0",
        "Coin_1",
        "Coin_2",
        "Coin_3",
        // Armor sheets: the whole `ArmorHead`/`ArmorBodyComposite`/`ArmorLeg`
        // families are enumerated in `load_static_sheets` (the `AssetInitializer.cs:
        // 466-489` slot array — file number == armor slot), not hand-listed here.
        // W4-d115 wiring round — the Acc_Neck layer family
        // (`TextureAssets.AccNeck[n]` = `Images/Acc_Neck_{n}`,
        // `AssetInitializer.cs:526-529`; `ArmorIDs.Neck.Count` = 15,
        // `ArmorIDs.cs:2325`). Index 0 has no file (the empty slot —
        // `DrawPlayer_20_NeckAcc` gates `neck > 0`, `DataStructures/PlayerDrawLayers.cs:
        // 2083-2085`); 1..14 are the fourteen neck accessories (the Cross
        // Necklace 554 rides slot 2, `Item.cs:6891`). The layer draws the
        // body frame at the torso anchor (`DataStructures/PlayerDrawLayers.cs:2087`).
        "Acc_Neck_1",
        "Acc_Neck_2",
        "Acc_Neck_3",
        "Acc_Neck_4",
        "Acc_Neck_5",
        "Acc_Neck_6",
        "Acc_Neck_7",
        "Acc_Neck_8",
        "Acc_Neck_9",
        "Acc_Neck_10",
        "Acc_Neck_11",
        "Acc_Neck_12",
        "Acc_Neck_13",
        "Acc_Neck_14",
        // The visible shield strips (`AssetInitializer.cs:522-525`,
        // `TextureAssets.AccShield[slot]` = `Images/Acc_Shield_{slot}`,
        // slots 1..12; `DrawPlayer_25_Shield`, PlayerDrawLayers.cs:2954).
        "Acc_Shield_1",
        "Acc_Shield_2",
        "Acc_Shield_3",
        "Acc_Shield_4",
        "Acc_Shield_5",
        "Acc_Shield_6",
        "Acc_Shield_7",
        "Acc_Shield_8",
        "Acc_Shield_9",
        "Acc_Shield_10",
        "Acc_Shield_11",
        "Acc_Shield_12",
        // The beard slots (`TextureAssets.AccBeard`, `ArmorIDs.Beard.Count`
        // = 5, `AssetInitializer.cs:538-541`; files 1..4, index 0 empty). No
        // draw arm consumes them yet, but the port carries the slot data
        // (`id_tables.rs`'s `ARMOR_BEARD`), so the atlas must agree.
        "Acc_Beard_1", "Acc_Beard_2", "Acc_Beard_3", "Acc_Beard_4",
        // The slot-driven accessory families (F6-23): `Images/Acc_Back_{n}`,
        // `Acc_Waist_{n}`, `Acc_Face_{n}`, `Acc_HandsOff_{n}`,
        // `Acc_HandsOn_{n}`, `Acc_Shoes_{n}`, `Acc_Balloon_{n}`,
        // `Acc_Front_{n}` (ArmorIDs.*.Count bounds each table).
        //
        // Retail ships only the plain `Images/Acc_HandsOff_1..13` and
        // `Images/Acc_HandsOn_1..21` sheets (`AssetInitializer.cs:490-505`
        // loads those arrays from `Images/Acc_*`); the higher ArmorIDs slots
        // exist solely as the 360x224 composites under `Images/Accessories`
        // (`:498-505`), which are not this atlas's plain-slot sheets. The
        // plain draw path already resolves `None` past 13/21, so the array
        // count must not enumerate them here (B18).
        "Acc_Back_1", "Acc_Back_2", "Acc_Back_3", "Acc_Back_4", "Acc_Back_5",
        "Acc_Back_6", "Acc_Back_7", "Acc_Back_8", "Acc_Back_9", "Acc_Back_10",
        "Acc_Back_11", "Acc_Back_12", "Acc_Back_13", "Acc_Back_14", "Acc_Back_15",
        "Acc_Back_16", "Acc_Back_17", "Acc_Back_18", "Acc_Back_19", "Acc_Back_20",
        "Acc_Back_21", "Acc_Back_22", "Acc_Back_23", "Acc_Back_24", "Acc_Back_25",
        "Acc_Back_26", "Acc_Back_27", "Acc_Back_28", "Acc_Back_29", "Acc_Back_30",
        "Acc_Back_31", "Acc_Back_32", "Acc_Back_33", "Acc_Back_34", "Acc_Back_35",
        "Acc_Back_36", "Acc_Back_37", "Acc_Back_38", "Acc_Back_39", "Acc_Back_40",
        "Acc_Back_41",
        "Acc_Waist_1", "Acc_Waist_2", "Acc_Waist_3", "Acc_Waist_4", "Acc_Waist_5",
        "Acc_Waist_6", "Acc_Waist_7", "Acc_Waist_8", "Acc_Waist_9", "Acc_Waist_10",
        "Acc_Waist_11", "Acc_Waist_12", "Acc_Waist_13", "Acc_Waist_14", "Acc_Waist_15",
        "Acc_Waist_16", "Acc_Waist_17",
        "Acc_Face_1", "Acc_Face_2", "Acc_Face_3", "Acc_Face_4", "Acc_Face_5",
        "Acc_Face_6", "Acc_Face_7", "Acc_Face_8", "Acc_Face_9", "Acc_Face_10",
        "Acc_Face_11", "Acc_Face_12", "Acc_Face_13", "Acc_Face_14", "Acc_Face_15",
        "Acc_Face_16", "Acc_Face_17", "Acc_Face_18", "Acc_Face_19", "Acc_Face_20",
        "Acc_Face_21", "Acc_Face_22", "Acc_Face_23",
        "Acc_HandsOff_1", "Acc_HandsOff_2", "Acc_HandsOff_3", "Acc_HandsOff_4",
        "Acc_HandsOff_5", "Acc_HandsOff_6", "Acc_HandsOff_7", "Acc_HandsOff_8",
        "Acc_HandsOff_9", "Acc_HandsOff_10", "Acc_HandsOff_11", "Acc_HandsOff_12",
        "Acc_HandsOff_13",
        "Acc_HandsOn_1", "Acc_HandsOn_2", "Acc_HandsOn_3", "Acc_HandsOn_4",
        "Acc_HandsOn_5", "Acc_HandsOn_6", "Acc_HandsOn_7", "Acc_HandsOn_8",
        "Acc_HandsOn_9", "Acc_HandsOn_10", "Acc_HandsOn_11", "Acc_HandsOn_12",
        "Acc_HandsOn_13", "Acc_HandsOn_14", "Acc_HandsOn_15", "Acc_HandsOn_16",
        "Acc_HandsOn_17", "Acc_HandsOn_18", "Acc_HandsOn_19", "Acc_HandsOn_20",
        "Acc_HandsOn_21",
        // The composite hand-accessory families (`AssetInitializer.cs:498-505`:
        // `Images/Accessories/Acc_HandsOn_`/`Acc_HandsOff_`). They live in the
        // `Accessories/` subdir, so the atlas name carries that prefix — the
        // plain `Acc_HandsOn_1..21` above are a DIFFERENT family (the legacy
        // walking sheets) and would collide without it.
        "Accessories/Acc_HandsOff_1", "Accessories/Acc_HandsOff_2",
        "Accessories/Acc_HandsOff_3", "Accessories/Acc_HandsOff_4",
        "Accessories/Acc_HandsOff_5", "Accessories/Acc_HandsOff_6",
        "Accessories/Acc_HandsOff_7", "Accessories/Acc_HandsOff_8",
        "Accessories/Acc_HandsOff_9", "Accessories/Acc_HandsOff_10",
        "Accessories/Acc_HandsOff_11", "Accessories/Acc_HandsOff_12",
        "Accessories/Acc_HandsOff_13", "Accessories/Acc_HandsOff_14",
        "Accessories/Acc_HandsOff_15", "Accessories/Acc_HandsOff_16",
        "Accessories/Acc_HandsOff_17", "Accessories/Acc_HandsOff_18",
        "Accessories/Acc_HandsOn_1", "Accessories/Acc_HandsOn_2",
        "Accessories/Acc_HandsOn_3", "Accessories/Acc_HandsOn_4",
        "Accessories/Acc_HandsOn_5", "Accessories/Acc_HandsOn_6",
        "Accessories/Acc_HandsOn_7", "Accessories/Acc_HandsOn_8",
        "Accessories/Acc_HandsOn_9", "Accessories/Acc_HandsOn_10",
        "Accessories/Acc_HandsOn_11", "Accessories/Acc_HandsOn_12",
        "Accessories/Acc_HandsOn_13", "Accessories/Acc_HandsOn_14",
        "Accessories/Acc_HandsOn_15", "Accessories/Acc_HandsOn_16",
        "Accessories/Acc_HandsOn_17", "Accessories/Acc_HandsOn_18",
        "Accessories/Acc_HandsOn_19", "Accessories/Acc_HandsOn_20",
        "Accessories/Acc_HandsOn_21", "Accessories/Acc_HandsOn_22",
        "Accessories/Acc_HandsOn_23", "Accessories/Acc_HandsOn_24",
        "Accessories/Acc_HandsOn_25", "Accessories/Acc_HandsOn_26",
        "Accessories/Acc_HandsOn_27", "Accessories/Acc_HandsOn_28",
        "Accessories/Acc_HandsOn_29", "Accessories/Acc_HandsOn_30",
        "Accessories/Acc_HandsOn_31", "Accessories/Acc_HandsOn_32",
        "Acc_Shoes_1", "Acc_Shoes_2", "Acc_Shoes_3", "Acc_Shoes_4", "Acc_Shoes_5",
        "Acc_Shoes_6", "Acc_Shoes_7", "Acc_Shoes_8", "Acc_Shoes_9", "Acc_Shoes_10",
        "Acc_Shoes_11", "Acc_Shoes_12", "Acc_Shoes_13", "Acc_Shoes_14", "Acc_Shoes_15",
        "Acc_Shoes_16", "Acc_Shoes_17", "Acc_Shoes_18", "Acc_Shoes_19", "Acc_Shoes_20",
        "Acc_Shoes_21", "Acc_Shoes_22", "Acc_Shoes_23", "Acc_Shoes_24", "Acc_Shoes_25",
        "Acc_Shoes_26", "Acc_Shoes_27", "Acc_Shoes_28", "Acc_Shoes_29", "Acc_Shoes_30",
        "Acc_Balloon_1", "Acc_Balloon_2", "Acc_Balloon_3", "Acc_Balloon_4",
        "Acc_Balloon_5", "Acc_Balloon_6", "Acc_Balloon_7", "Acc_Balloon_8",
        "Acc_Balloon_9", "Acc_Balloon_10", "Acc_Balloon_11", "Acc_Balloon_12",
        "Acc_Balloon_13", "Acc_Balloon_14", "Acc_Balloon_15", "Acc_Balloon_16",
        "Acc_Balloon_17", "Acc_Balloon_18", "Acc_Balloon_19",
        "Acc_Front_1", "Acc_Front_2", "Acc_Front_3", "Acc_Front_4", "Acc_Front_5",
        "Acc_Front_6", "Acc_Front_7", "Acc_Front_8", "Acc_Front_9", "Acc_Front_10",
        "Acc_Front_11", "Acc_Front_12", "Acc_Front_13", "Acc_Front_14", "Acc_Front_15",
        "Acc_Front_16", "Acc_Front_17",
        "NPC_1",
        "NPC_22",
        "NPC_21",
        "NPC_44",
        "NPC_49",
        "NPC_6",
        "NPC_42",
        "NPC_23",
        "NPC_29",
        "NPC_45",
        "NPC_32",
        "NPC_24",
        // The Desert Djinn (S1-E-5) — the 16-frame NPC_533 strip.
        "NPC_533",
        // W4-g5 — the two casters' own sheets (NPC_172 3-frame, NPC_693
        // 3-frame; `Main.npcFrameCount[172/693]` = 3, `Main.cs:67082`).
        "NPC_172",
        "NPC_693",
        "NPC_30",
        "NPC_25",
        "NPC_33",
        "NPC_55",
        "NPC_58",
        "NPC_65",
        // W4-e21 — the bunny statue's pair: the 7-row NPC_46/NPC_540 strips
        // (`Main.npcFrameCount[46/540]` = 7, `Main.cs:67088`/`:67138`).
        "NPC_46",
        "NPC_540",
        "NPC_7",
        "NPC_17",
        "NPC_20",
        "NPC_18",
        "NPC_19",
        "NPC_38",
        "NPC_227",
        "NPC_228",
        "NPC_54",
        "NPC_4",
        "NPC_222",
        "NPC_35",
        "NPC_113",
        "NPC_134",
        // W4-d127 — `Main.DrawWoF`'s sheets (`Main.cs:39440`/`:39534`):
        // `TextureAssets.Wof` (the 190x420 body strip, three 140-px mouth
        // rows), `Chain12` (the 16x28 rope/tongue link) and `Chain4` (the
        // rope's source-rect width, also 16x28).
        "WallOfFlesh",
        "Chain12",
        "Chain4",
        // `TextureAssets.Chain` (`Images/Chain`): the grappling hooks'
        // aiStyle-7 chain link (`Main.DrawProj`'s aiStyle-7 arm,
        // `Main.cs:29941-29971`). The Dual Hook arms use `Chain8` (type 73,
        // `Main.cs:29149-29179`) and `Chain9` cropped to the `Chain8` rect
        // (type 74, `Main.cs:29191-29221`), so both sheets are packed too.
        "Chain",
        "Chain8",
        "Chain9",
        // fix12-boss-draw: the Plantera hook/tentacle chains
        // (`TextureAssets.Chain26`/`Chain27`, `Main.cs:22408`/`:22441`)
        // — 24x16 and 16x16 link strips.
        "Chain26",
        "Chain27",
        // c19924 — the aiStyle-13 vine-chain links (`Main.cs:23065-23082`):
        // `TextureAssets.Chain5` (56 Snatcher), `Chain14` (175 Angry Trapper),
        // `Chain24` (259 Fungi Bulb), `Chain25` (260 Giant Fungi Bulb); the
        // default `Chain4` is packed above.
        "Chain5",
        "Chain14",
        "Chain24",
        "Chain25",
        // A07-0071 — the Clinger's (101) dedicated chain pair (`Main.cs:22977-
        // 23018`): `TextureAssets.Chain10`/`Chain11` (alternating links, source
        // rect `(0, 0, Chain10.Width(), height)`, origin Chain10.Size()/2).
        "Chain10",
        "Chain11",
        // A07-0069 — the Golem fists' (247/248, aiStyle 47) `Chain21` links
        // back to the Golem body (`Main.cs:23179-23218`).
        "Chain21",
        // fix7 C0467 — display-doll chain sheets (`Main.cs:29785-30346`).
        "Chain18",
        "Chain22",
        "Chain23",
        "Chain40",
        // A09-0162 — the hook / chain-projectile sheets of `Main.DrawProj`'s
        // per-type chain arms (`Main.cs:29103-29971`; loaded by
        // `AssetInitializer.cs:884-942`): the Ivy Whip 32 (`Chain5`, packed
        // above), Web Slinger 165 (`Chain15`), Spear Trap 186 (`Chain17`),
        // Skeletron Hand 256 (`Chain20`), Bat/Christmas/Candy Cane/Wood hooks
        // 315/332/331/322 (`Chain28..Chain31`), Fish/Slime/Track/Anchor hooks
        // 372/396/403/383 (`Chain33..Chain35` + default `Chain33`), Flairon
        // 404/1058 (`Chain37`), Anti-Gravity hook 446 (`Extra_3`), the 1.4.4
        // quartet 486..489 (`Chains_0..3`), Lunar Hooks 646..649
        // (`Chains_8..11` + glow `Chains_12..15`), Static Hook 652
        // (`Chains_16`), Amber/Squirrel/Queen Slime 753/865/935
        // (`Extra_95`/`Extra_154`/`Extra_208`) and the Gem Hooks 230..235
        // (`GemChain_1..6`).
        "Chain15",
        "Chain17",
        "Chain20",
        "Chain28",
        "Chain29",
        "Chain30",
        "Chain31",
        "Chain32",
        "Chain33",
        "Chain34",
        "Chain35",
        "Chain36",
        "Chain37",
        "GemChain_1",
        "GemChain_2",
        "GemChain_3",
        "GemChain_4",
        "GemChain_5",
        "GemChain_6",
        "Extra_3",
        "Extra_95",
        "Extra_154",
        "Extra_208",
        "Chains_0",
        "Chains_1",
        "Chains_2",
        "Chains_3",
        "Chains_8",
        "Chains_9",
        "Chains_10",
        "Chains_11",
        "Chains_12",
        "Chains_13",
        "Chains_14",
        "Chains_15",
        "Chains_16",
        // c19932 — `TextureAssets.AntLion` (`Images/AntlionBody`,
        // `AssetInitializer.cs:809`): the Antlion's (69) jaw layer
        // (`Main.cs:23423-23426`).
        "AntlionBody",
        // A07-0065 — `TextureAssets.SpikeBase` (`Images/Spike_Base`,
        // `AssetInitializer.cs:810`, 16x16): the Spike Ball's (70) chain cap
        // (`Main.cs:23322`). `TextureAssets.Chain` (the 12x12 link) is
        // already packed above.
        "Spike_Base",
        // A07-0063 — `TextureAssets.Chaos` (`Images/Chaos`,
        // `AssetInitializer.cs:873`, 38x720 — the NPC_120 sheet shape): the
        // Chaos Elemental's (120) oldPos shimmer trail (`Main.cs:26236`).
        "Chaos",
        // A07-0204 — `TextureAssets.Confuse` (`Images/Confuse`): the rotating
        // "?" icon over a confused NPC (`Main.cs:26907-26910`).
        "Confuse",
        // c19926/c19931 — the afterglow block's sheets (`Main.cs:23609-24001`):
        // `Extra[59]` (Blood Nautilus ai[0]==3 ring), `Extra[76]` (Tumbleweed
        // overlay), `Extra[129]` (Blood Nautilus body overlay).
        // A07-0198 — `Extra[80]` (`Images/Extra_80`, 1x4 strip): the DD2
        // skeletons' (566/567) rune overlay (`Main.cs:23956-23997`).
        "Extra_59",
        "Extra_76",
        "Extra_129",
        "Extra_80",
        // The Destroyer's segments + the Probe (S1-D-3-wire-destroyer).
        "NPC_135",
        "NPC_136",
        "NPC_139",
        "NPC_127",
        "NPC_125",
        "NPC_126",
        "NPC_262",
        // The Plantera minions (S1-D-3-wire-plantera-minions): one sheet
        // per kind, packed for `PLANTERA_MINION_SHEETS`' npc_sheets rows.
        "NPC_261",
        "NPC_263",
        "NPC_264",
        "NPC_265",
        "NPC_266",
        "NPC_267",
        "NPC_26",
        "NPC_27",
        "NPC_28",
        "NPC_111",
        "NPC_245",
        "NPC_246",
        "NPC_247",
        "NPC_249",
        "NPC_668",
        "NPC_36",
        "NPC_114",
        "NPC_128",
        "NPC_129",
        "NPC_130",
        "NPC_131",
        "NPC_105",
        "NPC_107",
        "NPC_8",
        "NPC_9",
        "NPC_10",
        "NPC_11",
        "NPC_12",
        "NPC_13",
        "NPC_14",
        "NPC_15",
        "NPC_51",
        "NPC_60",
        "NPC_66",
        "NPC_2",
        "NPC_3",
        "NPC_50",
        "NPC_368",
        // The Martian Madness family (M4-NPC-3i) — one sheet PER kind:
        // the ground group's 381/382/383/385/386/389, the walker 520, the
        // probe 399, the drone 388, the Scutlix pair 390/391 and the
        // saucer family 392/393/394/395. The bestiary and the renderers
        // already asked for them by name; they were never packed, so
        // `sky_tex`'s lookup returned None and every martian drew nothing
        // (and the bestiary icon showed a blank cell). The Dutchman's
        // 491/492 ride the same mount machine and were missing too.
        "NPC_381",
        "NPC_382",
        "NPC_383",
        // The bubble 384 + the Tesla Turret 387 (S1-F-13d): the Officer's
        // shield overlay (`Main.cs:25773-25777` draws NPC_384 from the 383
        // arm) and the turret's own 2-frame strip.
        "NPC_384",
        "NPC_387",
        "NPC_385",
        "NPC_386",
        "NPC_388",
        "NPC_389",
        "NPC_390",
        "NPC_391",
        "NPC_392",
        "NPC_393",
        "NPC_394",
        "NPC_395",
        "NPC_399",
        // The Moon Lord's parts + the four lunar pillars' mobs (M4-NPC-3t/3u):
        // every one of these draws from its OWN `TextureAssets.Npc[id]` sheet,
        // and NONE of them was in this list — the `npc_sheets` map that
        // `NpcAssets` builds from the atlas came back empty at runtime, so the
        // whole family (and the M4-NPC-3v parts' extras) drew nothing at all.
        "NPC_396",
        "NPC_397",
        "NPC_398",
        "NPC_400",
        "NPC_401",
        "NPC_402",
        "NPC_403",
        "NPC_404",
        "NPC_405",
        "NPC_406",
        "NPC_407",
        "NPC_408",
        "NPC_409",
        "NPC_410",
        "NPC_411",
        "NPC_412",
        "NPC_413",
        "NPC_414",
        "NPC_415",
        "NPC_416",
        "NPC_417",
        "NPC_418",
        "NPC_419",
        "NPC_420",
        "NPC_421",
        "NPC_422",
        "NPC_423",
        "NPC_424",
        "NPC_425",
        "NPC_426",
        "NPC_427",
        "NPC_428",
        "NPC_429",
        "NPC_518",
        "NPC_520",
        "NPC_491",
        "NPC_492",
        // The four Lunar pillars (`Main.cs:24159-24263`'s dedicated tower
        // arm) — one sheet PER kind, and they were never packed: every
        // tower drew nothing at all until this row (and the shared-field
        // art meant the Nebula/Solar pillars showed the Stardust sheet).
        "NPC_493",
        "NPC_507",
        "NPC_517",
        // `NPC_422` (the Vortex pillar) is already packed with the vortex
        // family above — the duplicate this block used to carry is gone (the
        // `the_packing_list_has_no_duplicate_sheets` audit).
        // The Prime family's glow masks (`Main.cs:25585-25642`):
        // `Bone_Eyes` over the head, `Bone_Laser` over the laser limb —
        // both ride the body's own frame rect, so they must be packed
        // alongside NPC_127/131.
        "Bone_Eyes",
        "Bone_Laser",
        // fix12-boss-draw: the Prime limbs' arm bones
        // (`TextureAssets.BoneArm2` = `Images/Arm_Bone_2`, the
        // `aiStyle 33..36` chain draw, `Main.cs:23247`) — 26x98.
        "Arm_Bone_2",
        // W4-c6 style-59 - the Pumpking blade's two-link arm chain
        // (`TextureAssets.PumpkingArm`, `Main.cs:22693`): drawn from the
        // blade toward its carrier, one full-sheet quad per link.
        "PumpkingArm",
        // The Pumpking's own overlays: the five-row cloak strip
        // (`TextureAssets.PumpkingCloak`, `Main.cs:23085-23091`) and the
        // white face + nine jitter ghosts (`TextureAssets.PumpkingFace`,
        // `Main.cs:26254-26262`).
        "PumpkingCloak",
        "PumpkingFace",
        // Audit 4 c19914 — `TextureAssets.SantaTank` (`Images/SantaTank`): the
        // Santa-NK1's below-half-HP body replacement (`Main.cs:25853-25856`).
        "SantaTank",
        // The Destroyer segments' and the Probe's glow strips
        // (`TextureAssets.Dest[0..2]` = `Images/Dest1..3`,
        // `AssetInitializer.cs:699-701`; `TextureAssets.Probe` =
        // `Images/Probe`, `:879`) drawn by `Main.cs:26155-26166`.
        "Dest1",
        "Dest2",
        "Dest3",
        "Probe",
        // The towers' per-pillar glow masks (`Main.cs:24177-24233`): each
        // pillar's arm draws four ghost copies of its own sheet at the
        // velocity-rotated offsets.
        "Glow_132",
        "Glow_143",
        "Glow_149",
        "Glow_162",
        "NPC_369",
        "NPC_376",
        "NPC_108",
        "NPC_106",
        "NPC_124",
        "NPC_123",
        "NPC_353",
        "NPC_354",
        "NPC_441",
        "NPC_588",
        "NPC_589",
        "NPC_633",
        "NPC_663",
        "NPC_207",
        "NPC_208",
        "Rain",
        "Dust",
        "Projectile_3",
        // The yoyo string (`Main.DrawProjDirect`'s FishingLine slice,
        // `Main.cs:28044`) and the yoyo/counterweight sprites
        // (`DefaultToYoyo` rows 534/541-555/562-564/603/999 + the
        // counterweights 556-561/1079) — the M4-PROJ-4c draw path.
        "FishingLine",
        "Projectile_534",
        "Projectile_541",
        "Projectile_542",
        "Projectile_543",
        "Projectile_544",
        "Projectile_545",
        "Projectile_546",
        "Projectile_547",
        "Projectile_548",
        "Projectile_549",
        "Projectile_550",
        "Projectile_551",
        "Projectile_552",
        "Projectile_553",
        "Projectile_554",
        "Projectile_555",
        "Projectile_562",
        "Projectile_563",
        "Projectile_564",
        "Projectile_603",
        "Projectile_999",
        "Projectile_556",
        "Projectile_557",
        "Projectile_558",
        "Projectile_559",
        "Projectile_560",
        "Projectile_561",
        "Projectile_1079",
        // M4-PROJ-6b Phase 6: the followup caster families' sheets the
        // frame-sliced draw keys on (`Lookups.proj_sheets`), plus the gem
        // bolt's 6-frame sheet the trail pass slices (`Main.projFrames[34]`,
        // `Main.cs:8454`).
        "Projectile_34",
        "Projectile_114",
        "Projectile_115",
        "Projectile_116",
        "Projectile_132",
        "Projectile_156",
        "Projectile_157",
        "Projectile_173",
        "Projectile_206",
        "Projectile_293",
        "Projectile_297",
        "Projectile_356",
        "Projectile_409",
        "Projectile_617",
        "Projectile_618",
        "Projectile_632",
        "Projectile_633",
        "Projectile_634",
        "Projectile_635",
        "Logo",
        "Inventory_Back",
        "Inventory_Back2",
        // W4-g56 — `ItemSlot.cs:2130-2137`: the favorited void-vault slot
        // (context 32) swaps to `Inventory_Back19`.
        "Inventory_Back19",
        // K1-23/K1-5: the blocked-slot pulse (`ItemSlot.cs:2368`) and the
        // carried-item highlight (`:2397`).
        "Inventory_Back21",
        "Inventory_Back22",
        // K1-13: `TextureAssets.Cd` loads `Images/CoolDown` (`ItemSlot.cs:
        // 2717-2732`).
        "CoolDown",
        "Inventory_Back5",
        "Inventory_Back9",
        "Inventory_Back14",
        // `ItemSlot.cs:2210-2216`: the closed hotbar's white frame for
        // `slot == Player.selectedItemState.Hotbar`.
        "Inventory_Back20",
        // `ItemSlot.cs:2130-2132`: the gold frame a *favorited* stack draws
        // (`Main.OurFavoriteColor` is only the tooltip tint).
        "Inventory_Back10",
        // K7-12: `ItemSlot.cs:2138-2144` — the new-and-shiny duplication cell.
        "Inventory_Back15",
        // `Main.DrawNPCHousesInUI`'s empty housing cell (`:42080`) and the head
        // sheets it fills them with — one per town NPC the port ships
        // (`NPC.TypeToDefaultHeadIndex`, `NPC.cs:7510-7553`).
        "Inventory_Back11",
        // `TextureAssets.NpcHead[0..NPCHeadID.Count]` (`AssetInitializer.cs:711-714`):
        // the full town-head range. The housing page and the map's town-head
        // overlay (`Main.DrawNPCHeadFriendly`, `Main.cs:56553`) both index it by
        // the vanilla head id; the shimmer variants (54-80) and the pet heads
        // (27-53) ride the same array, so pack the whole set.
        "NPC_Head_0",
        "NPC_Head_1",
        "NPC_Head_2",
        "NPC_Head_3",
        "NPC_Head_4",
        "NPC_Head_5",
        "NPC_Head_6",
        "NPC_Head_7",
        "NPC_Head_8",
        "NPC_Head_9",
        "NPC_Head_10",
        "NPC_Head_11",
        "NPC_Head_12",
        "NPC_Head_13",
        "NPC_Head_14",
        "NPC_Head_15",
        "NPC_Head_16",
        "NPC_Head_17",
        "NPC_Head_18",
        "NPC_Head_19",
        "NPC_Head_20",
        "NPC_Head_21",
        "NPC_Head_22",
        "NPC_Head_23",
        "NPC_Head_24",
        "NPC_Head_25",
        "NPC_Head_26",
        "NPC_Head_27",
        "NPC_Head_28",
        "NPC_Head_29",
        "NPC_Head_30",
        "NPC_Head_31",
        "NPC_Head_32",
        "NPC_Head_33",
        "NPC_Head_34",
        "NPC_Head_35",
        "NPC_Head_36",
        "NPC_Head_37",
        "NPC_Head_38",
        "NPC_Head_39",
        "NPC_Head_40",
        "NPC_Head_41",
        "NPC_Head_42",
        "NPC_Head_43",
        "NPC_Head_44",
        "NPC_Head_45",
        "NPC_Head_46",
        "NPC_Head_47",
        "NPC_Head_48",
        "NPC_Head_49",
        "NPC_Head_50",
        "NPC_Head_51",
        "NPC_Head_52",
        "NPC_Head_53",
        "NPC_Head_54",
        "NPC_Head_55",
        "NPC_Head_56",
        "NPC_Head_57",
        "NPC_Head_58",
        "NPC_Head_59",
        "NPC_Head_60",
        "NPC_Head_61",
        "NPC_Head_62",
        "NPC_Head_63",
        "NPC_Head_64",
        "NPC_Head_65",
        "NPC_Head_66",
        "NPC_Head_67",
        "NPC_Head_68",
        "NPC_Head_69",
        "NPC_Head_70",
        "NPC_Head_71",
        "NPC_Head_72",
        "NPC_Head_73",
        "NPC_Head_74",
        "NPC_Head_75",
        "NPC_Head_76",
        "NPC_Head_77",
        "NPC_Head_78",
        "NPC_Head_79",
        "NPC_Head_80",
        // `TextureAssets.NpcHeadBoss[0..40]` (`AssetInitializer.cs:715-718`):
        // the boss-head overlay sheets (`Main.DrawNPCHeadBoss`,
        // `Main.cs:56562`), indexed by `GetBossHeadTextureIndex`
        // (`NPCID.Sets.BossHeadTextures`, `NPCID.cs:4867`).
        "NPC_Head_Boss_0",
        "NPC_Head_Boss_1",
        "NPC_Head_Boss_2",
        "NPC_Head_Boss_3",
        "NPC_Head_Boss_4",
        "NPC_Head_Boss_5",
        "NPC_Head_Boss_6",
        "NPC_Head_Boss_7",
        "NPC_Head_Boss_8",
        "NPC_Head_Boss_9",
        "NPC_Head_Boss_10",
        "NPC_Head_Boss_11",
        "NPC_Head_Boss_12",
        "NPC_Head_Boss_13",
        "NPC_Head_Boss_14",
        "NPC_Head_Boss_15",
        "NPC_Head_Boss_16",
        "NPC_Head_Boss_17",
        "NPC_Head_Boss_18",
        "NPC_Head_Boss_19",
        "NPC_Head_Boss_20",
        "NPC_Head_Boss_21",
        "NPC_Head_Boss_22",
        "NPC_Head_Boss_23",
        "NPC_Head_Boss_24",
        "NPC_Head_Boss_25",
        "NPC_Head_Boss_26",
        "NPC_Head_Boss_27",
        "NPC_Head_Boss_28",
        "NPC_Head_Boss_29",
        "NPC_Head_Boss_30",
        "NPC_Head_Boss_31",
        "NPC_Head_Boss_32",
        "NPC_Head_Boss_33",
        "NPC_Head_Boss_34",
        "NPC_Head_Boss_35",
        "NPC_Head_Boss_36",
        "NPC_Head_Boss_37",
        "NPC_Head_Boss_38",
        "NPC_Head_Boss_39",
        "Heart",
        // `TextureAssets.Heart2` (`AssetInitializer.cs`): the gold Life-Fruit
        // hearts beyond the 400 base max (`ClassicPlayerResourcesDisplaySet.
        // DrawLife`, `:112-119`).
        "Heart2",
        // A08-0017 — `PlayerResourceSetsManager.LoadContent`
        // (`PlayerResourceSetsManager.cs:47-52`): the `FancyClassic` (12) and
        // `HorizontalBars` (8) resource-set pieces
        // (`FancyClassicPlayerResourcesDisplaySet.cs:91-103`,
        // `HorizontalBarsPlayerResourcesDisplaySet.cs:73-81`). Keyed into
        // `Lookups::resource_sets` by these exact names.
        "UI/PlayerResourceSets/FancyClassic/Heart_Left",
        "UI/PlayerResourceSets/FancyClassic/Heart_Middle",
        "UI/PlayerResourceSets/FancyClassic/Heart_Right",
        "UI/PlayerResourceSets/FancyClassic/Heart_Right_Fancy",
        "UI/PlayerResourceSets/FancyClassic/Heart_Fill",
        "UI/PlayerResourceSets/FancyClassic/Heart_Fill_B",
        "UI/PlayerResourceSets/FancyClassic/Heart_Single_Fancy",
        "UI/PlayerResourceSets/FancyClassic/Star_A",
        "UI/PlayerResourceSets/FancyClassic/Star_B",
        "UI/PlayerResourceSets/FancyClassic/Star_C",
        "UI/PlayerResourceSets/FancyClassic/Star_Single",
        "UI/PlayerResourceSets/FancyClassic/Star_Fill",
        "UI/PlayerResourceSets/HorizontalBars/HP_Fill",
        "UI/PlayerResourceSets/HorizontalBars/HP_Fill_Honey",
        "UI/PlayerResourceSets/HorizontalBars/MP_Fill",
        "UI/PlayerResourceSets/HorizontalBars/Panel_Left",
        "UI/PlayerResourceSets/HorizontalBars/HP_Panel_Middle",
        "UI/PlayerResourceSets/HorizontalBars/HP_Panel_Right",
        "UI/PlayerResourceSets/HorizontalBars/MP_Panel_Middle",
        "UI/PlayerResourceSets/HorizontalBars/MP_Panel_Right",
        "Bubble",
        // `TextureAssets.Flame` (`AssetInitializer.cs:801`): the lava-budget
        // meter's flame (`Main.DrawInterface_Resources_Breath`, `Main.cs:43511`).
        "Flame",
        // `TextureAssets.Hb1`/`Hb2` (`AssetInitializer.cs:709-710`): the
        // ordinary NPC health bar's fill and depleted strips
        // (`Main.DrawHealthBar`, `Main.cs:22328-22418`).
        "HealthBar1",
        "HealthBar2",
        "UI/UI_BossBar",
        // `TextureAssets.BlackTile` also fills the underworld box (the
        // first occurrence above wins the dedup); the pylon network lines
        // stretch it (`TeleportPylonsMapLayer.DrawLine`,
        // `TeleportPylonsMapLayer.cs:18-28`).
        // `Images/UI/UI_quickicon1`: the town-NPC map head's "new dialogue"
        // notification bubble (`Utils.DrawNotificationIcon`, `Utils.cs:444`).
        "UI/UI_quickicon1",
        // The map overlay layers (`Main.cs:66551`'s `Main.MapIcons`): the
        // spawn/bed markers, the ping animation and the layer Extras
        // (`TextureAssets.Extra[n] = Images/Extra_n`, AssetInitializer.cs:668-671).
        "UI/SpawnPoint",
        "UI/SpawnBed",
        "UI/MapPing",
        "Extra_182",
        "Extra_282",
        "Extra_299",
        "Extra_305",
        // `TextureAssets.Extra[255]/[256]` — the super-cart on/off ticks
        // (`Main.cs:41260-41264`, W4-g21 batch 2 host 59).
        "Extra_255",
        "Extra_256",
        // `TextureAssets.Extra[257]`: the Rubblemaker's placement-size marker
        // (`UI/ItemSlot.cs:2544-2570`, a 3x1 strip; frame 2 small, 1 medium,
        // 0 large).
        "Extra_257",
        // `TextureAssets.Extra[258]`: the "unsafe" badge over trap-signed
        // items (`UI/ItemSlot.cs:2947-2953`).
        "Extra_258",
        // `TextureAssets.Extra[304]`: the C# force-loads it at
        // `UI/ItemSlot.cs:2958` (`.Frame()` result discarded) before drawing
        // the loadout-share notification, which itself is
        // `Images/UI/UI_quickicon1` (`Utils.DrawNotificationIcon`,
        // `Utils.cs:444`; the `ui_quickicon1` lookup).
        "Extra_304",
        // `TextureAssets.Extra[308]`: the 4-row marker shared-loadout items
        // 6168/6169/6193/6194 draw (`UI/ItemSlot.cs:2564-2600`,
        // `Frame(1, 4, 0, row)` with the row's height decremented).
        "Extra_308",
        // S1-W4-g81 residuals: the builder-toggle column's sheets —
        // `TextureAssets.InfoIcon[13]` the hover ring (`Main.cs:47566`),
        // `blockReplaceIcon[0]` (`UI/BlockReplace_0`, `AssetInitializer.cs:782`)
        // and `Extra[211]` the torch-swap icon (`Main.cs:42573`).
        "UI/InfoIcon_13",
        "UI/BlockReplace_0",
        "Extra_211",
        "UI/Cursor_0",
        "UI/Cursor_1",
        // `TextureAssets.Cursors[2]` — the chat-share grab cursor
        // (`UI/ItemSlot.cs:583-586` sets `cursorOverride = 2` while
        // `Main.drawingPlayerChat` and `canShareAt[context]`; drawn by the
        // `case 2` arm of `Main.cs:46435-46476`, `:46453`).
        "UI/Cursor_2",
        // The cursor-override sheets (`Main.cs:46435-46476`): 3 favourite,
        // 6 trash, 7 unequip/backpack, 8 from-chest, 9 to-chest, 10 sell
        // (`ItemSlot.cs:213-218`'s AlternateClickAction ids). W4-e19.
        "UI/Cursor_3",
        // A07-0032 — `TextureAssets.Cursors[4/5]`: the capture edge cursors
        // (`Utils.DrawCursorSingle(..., 4/5)` from `CaptureInterface.cs:195,
        // 237, 261, 266, 307, 331`; `AssetInitializer.cs` Cursors[4/5]).
        "UI/Cursor_4",
        "UI/Cursor_5",
        "UI/Cursor_6",
        "UI/Cursor_7",
        "UI/Cursor_8",
        "UI/Cursor_9",
        "UI/Cursor_10",
        // The Main.DrawMap icon passes (W4-e17): the death marker
        // (`TextureAssets.MapDeath`, `AssetInitializer.cs:643`) and the
        // Potion-of-Return portals + golf marker (`DrawMiscMapIcons`,
        // `Main.cs:56466-56539`). The boss-head set rides the
        // `NPC_Head_Boss_0..39` block above (a8b02614).
        "MapDeath",
        "Extra_173",
        "Extra_175",
        "Extra_176",
        // `TextureAssets.Cursors[11]` — the thick-cursor border ring
        // (`Main.DrawThickCursor`, `Main.cs:49402-49473`, `num = 11` at
        // `:49425-49426`; `AssetInitializer.cs:803-806`).
        "UI/Cursor_11",
        // `TextureAssets.Cursors[12]` — the smart-cursor thick border ring
        // (`num = 11 + smart.ToInt()`, `Main.cs:49425-49426`).
        "UI/Cursor_12",
        // `TextureAssets.Cursors[13]` — the gamepad smart-select ring
        // (`Main.cs:49371-49373`, `:49454`).
        "UI/Cursor_13",
        // `TextureAssets.Cursors[15]` - the gamepad link-point cursor the
        // world-load screen chases along the lemniscate (`UIWorldLoad.cs:122-127`,
        // drawn `Main.cs:49378-49379`, `:49463-49465`).
        "UI/Cursor_15",
        // `TextureAssets.Cursors[17]` — the gamepad smart-select pointer
        // (`Main.cs:49364-49366`).
        "UI/Cursor_17",
        "Mana",
        "Inventory_Back13",
        // P2 inventory panels: coins/ammo/misc/trash backgrounds, page tabs and
        // the PVP icon (`Main.DrawInventory`, `ItemSlot.Draw`).
        "Inventory_Back3",
        "Inventory_Back4",
        "Inventory_Back6",
        "Inventory_Back7",
        // `ItemSlot.cs:2174-2180`: equipment / display-doll frame (23/24/26/38/39).
        "Inventory_Back8",
        "Inventory_Back12",
        "Trash",
        // `TextureAssets.Cd` (`Images/CoolDown`) already rides the K1-13 row
        // above (`ItemSlot.cs:2717-2727`, G4-9); the schema audit wants one row.
        "Extra_54",
        "Extra_58",
        // `Inventory_Tick_On`/`Inventory_Tick_Off` — the accessory
        // visible/hidden ticks (`Main.cs:41436-41460`,
        // `TextureAssets.InventoryTickOn/Off`).
        "Inventory_Tick_On",
        "Inventory_Tick_Off",
        // `UI/ChestStack_0..3` — the quick-stack-all button's 4 frames
        // (`Main.cs:41838-41867`, `TextureAssets.ChestStack`,
        // `AssetInitializer.cs:548-551`); `UI/Sort_0..1` — the sort-inventory
        // button's idle/hover frames (`Main.cs:41891`, `TextureAssets.InventorySort`,
        // `AssetInitializer.cs:580-583`). W4-g21 batch 3 hosts 62/63/64.
        "UI/ChestStack_0",
        "UI/ChestStack_1",
        "UI/ChestStack_2",
        "UI/ChestStack_3",
        "UI/Sort_0",
        "UI/Sort_1",
        // `UI/House_Banner` — the world housing banner (`Main.cs:40783`,
        // `TextureAssets.HouseBanner`, `AssetInitializer.cs:568`, W4-g21
        // batch 4 host 53).
        "UI/House_Banner",
        // A07-0031 — the golf HUD sheets (`AssetInitializer.cs:947-953`,
        // `DrawInterface_Resources_GolfPower` `Main.cs:44660-44691` and
        // `DrawInterface_GolfBallIndicator` `:44693-44729`).
        "UI/GolfSwingBarPanel",
        "UI/GolfSwingBarFill",
        "UI/GolfBall_Arrow",
        "UI/GolfBall_Arrow_Shadow",
        // C0716 - `TextureAssets.GolfBallOutline` (`Images/Misc/GolfBallOutline`,
        // `AssetInitializer.cs:954`): the resting golf ball's aim outline.
        "Misc/GolfBallOutline",
        // W4-g21 batch 5 hosts 71/72/73 — the hotbar-lock icon
        // (`TextureAssets.HbLock[0/1]`, `AssetInitializer.cs:780-781`), the
        // block-replacement icon (`TextureAssets.blockReplaceIcon[0]`,
        // `:782`) and the torch-biome-swap icon (`TextureAssets.Extra[211]`,
        // the `ExtrasID.Count` loop `:668-671`).
        "Lock_0",
        "Lock_1",
        "UI/DisplaySlots_0",
        "UI/DisplaySlots_1",
        "UI/DisplaySlots_2",
        "UI/DisplaySlots_3",
        "UI/DisplaySlots_4",
        "UI/DisplaySlots_5",
        "UI/DisplaySlots_6",
        "UI/DisplaySlots_7",
        "UI/DisplaySlots_8",
        "UI/DisplaySlots_9",
        "UI/DisplaySlots_10",
        "UI/PVP_0",
        "UI/PVP_1",
        // `UI/PVP_2`: the hover ring behind a hovered team cell
        // (`Main.cs:42771-42773`, `TextureAssets.Pvp[2]`).
        "UI/PVP_2",
        // P3 modern crafting panel (`NewCraftingUI`): the `Inventory_Back18` craft
        // slot, the cyan panel 9-slice, the separator, the scrollbar, the craft
        // icon/toggles and the filter strip's icons.
        "Inventory_Back18",
        // W4-f23 wiring: `Inventory_Back24` — the selected-recipe grid overlay
        // (`ItemSlot.cs:2371-2374`, context 41 + DrawSelectionHighlightForGridSlot).
        "Inventory_Back24",
        "UI/PanelBackground",
        "UI/PanelBorder",
        // The manage-controls tab icon pairs + their selection borders
        // (`UIManageControls.cs:127-130`).
        "UI/Settings_Inputs",
        "UI/Settings_Inputs_Border",
        "UI/Settings_Inputs_2",
        "UI/Settings_Inputs_2_Border",
        // The keybind-row strip (`Utils.DrawSettingsPanel`, `Utils.cs:2602-2605`)
        // and the on/off switch (`UIKeybindingToggleListItem.cs:23`).
        "UI/Settings_Panel",
        "UI/Settings_Toggle",
        "UI/CharCreation/Separator1",
        "UI/Scrollbar2",
        "UI/ScrollbarInner",
        // W4-e23 remainder: the bestiary info page's Blue-theme scrollbar
        // track (`UIScrollbar.cs:61` — the default `ColorTheme.Blue`).
        "UI/Scrollbar",
        "UI/Craft",
        "UI/Craft_Toggle_0",
        "UI/Craft_Toggle_1",
        "UI/Craft_Toggle_2",
        "UI/Craft_Toggle_3",
        "UI/Craft_Toggle_4",
        "UI/Craft_Toggle_5",
        "UI/ChestCraft_0",
        "UI/ChestCraft_1",
        "UI/ChestCraft_2",
        "UI/ChestCraft_3",
        "UI/Creative/Infinite_Icons",
        "UI/Creative/Infinite_Tabs_B_2",
        // The Journey menu (W4-c24): the powers-menu toggle button + hover
        // border (`CreativeUI.cs:77-78`), the power-strip icons
        // (`CreativePowersHelper.GetIconImage:103`) and the research window's
        // slot plate / piston strip / cog trio (`UICreativeInfiniteItemsDisplay
        // .cs:219-230`, `:320-322`).
        "UI/Creative/Journey_Toggle",
        "UI/Creative/Journey_Toggle_MouseOver",
        "UI/Creative/Infinite_Powers",
        "UI/Creative/Infinite_Tabs_B",
        "UI/Creative/Research_Slots",
        "UI/Creative/Research_FramedPistons",
        "UI/Creative/Research_GearA",
        "UI/Creative/Research_GearB",
        "UI/Creative/Research_GearC",
        // The piston spark (`UICreativeInfiniteItemsDisplay.cs:219`) and the
        // BLUE search magnifier (`UIWrappedSearchBar.cs:97` — the duplication
        // window keeps the Blue theme).
        "UI/Creative/Research_Spark",
        "UI/Bestiary/Button_Search",
        "Text_Back",
        // `TextureAssets.TextGlyph[0]` (`AssetInitializer.cs:584-586`,
        // `Images/UI/Glyphs_0`): the `25 x 3` controller-glyph frame grid the
        // chat `[g:N]` snippet draws (`GlyphTagHandler.cs:140-141`).
        "UI/Glyphs_0",
        // W4-f28: the yoyo tooltip's OneDropLogo (`TextureAssets.OneDropLogo`,
        // `AssetInitializer.cs:615` — `Images/OneDropLogo`): the 5-copy
        // shadow + tinted logo the tooltip draws over the yoyo row's " "
        // placeholder (`Main.cs:20834`).
        "OneDropLogo",
        // S1-E-10b: the town-chatter bubble (`TextureAssets.Chat`,
        // `Main.DrawNPCChatBubble` `Main.cs:43158`) and the dialogue
        // panel's back splices (`TextureAssets.ChatBack`,
        // `NPCChatPanel.cs:71-72`; `AssetInitializer.cs:868-870`).
        "Chat",
        "Chat_Back",
        // W4-f22: the placed-sign bubble (`TextureAssets.Chat2`,
        // `Main.DrawInterface_19_SignTileBubble` `Main.cs:45739-45760`;
        // `AssetInitializer.cs:869`).
        "Chat2",
        // W4-g58: the shop happiness icon strip (`TextureAssets.NPCHappiness`,
        // `Main.cs:41792-41796` — `Images/UI/NPCHappiness`, 4 frames).
        "UI/NPCHappiness",
        // W4-g58 retire: the chat-portrait backdrop
        // (`TextureAssets.NpcPortraitBackground`,
        // `AssetInitializer.cs:955` — `Images/TownNPCs/Portraits/
        // Portrait_Window`). The per-NPC portrait sheets pack in
        // `load_static_sheets` through
        // `ui::chat_portrait_data::packed_sheet_names` (the provider
        // table's expansion — `NPCID.cs:216-391`).
        "TownNPCs/Portraits/Portrait_Window",
        // The emote sheet (`TextureAssets.Extra[48]`, `EmoteButton.cs:24`:
        // `Images/Extra_48`). The shop happiness strip is `UI/NPCHappiness`
        // above (`Main.cs:41792-41796`) — a different sheet.
        "Extra_48",
        // The emote wheel's per-cell border (`EmoteButton._textureBorder`,
        // `EmoteButton.cs:25`: `Images/UI/EmoteBubbleBorder`, 36x30) — the
        // hover highlight tints it `Main.OurFavoriteColor`.
        "UI/EmoteBubbleBorder",
        // The two inventory button sheets (`Main.DrawInventory`'s
        // `DrawBestiaryIcon`/`DrawEmoteBubblesButton`, `Main.cs:41012-41013`),
        // both horizontal 2-frame strips.
        "UI/Bestiary",
        "UI/Emotes",
        // The reforge button's idle/hover sheets (`TextureAssets.Reforge[0/1]`,
        // `AssetInitializer.cs:596-599`; drawn at `Main.cs:41642-41647`, W4-g57).
        "UI/Reforge_0",
        "UI/Reforge_1",
        "UI/Bestiary/Slot_Back",
        "UI/Bestiary/Slot_Front",
        "UI/Bestiary/Slot_Overlay",
        "UI/Bestiary/Slot_Selection",
        "UI/Bestiary/Icon_Locked",
        "UI/Bestiary/Portrait_Front",
        "UI/Bestiary/Button_Back",
        // W4-e23: the bestiary screen's paging/filter/sort buttons + the
        // option-grid icon sheets (`UIBestiaryTest.cs:222-299`,
        // `UIBestiaryFilteringOptionsGrid.cs:134-143`,
        // `NPCPortraitInfoElement.cs:118-142`). Measured atlas cost:
        // 8119 -> 8142 px (tools/atlas_sim.js skyline, under the 8192 bound).
        "UI/Bestiary/Button_Forward",
        "UI/Bestiary/Button_Border",
        "UI/Bestiary/Button_Filtering",
        "UI/Bestiary/Button_Sorting",
        "UI/Bestiary/Button_Wide_Border",
        // W4-f23: the worldgen-debug pass-list icons —
        // `GenPassElement.PassIconEntry.FromBestiaryIcon` frames this 16×5
        // sheet (`UIWorldGenDebug.cs:178-189`, `Icon_Tags_Shadow`).
        "UI/Bestiary/Icon_Tags_Shadow",
        "UI/Bestiary/Icon_Rank_Light",
        "UI/Bestiary/Icon_Rank_Dim",
        "UI/Bestiary/Stat_Panel",
        "UI/Bestiary/Stat_HP",
        "UI/Bestiary/Stat_Attack",
        "UI/Bestiary/Stat_Defense",
        "UI/Bestiary/Stat_Knockback",
        "UI/Bestiary/Stat_Copper",
        // W4-e23 remainders: the coin row's other three denominations
        // (`NPCStatsReportInfoElement.cs:179-198`).
        "UI/Bestiary/Stat_Platinum",
        "UI/Bestiary/Stat_Gold",
        "UI/Bestiary/Stat_Silver",
        // The dedicated single-frame bestiary portraits — the
        // `CustomTexturePath` rows of `NPCID.Sets.NPCBestiaryDrawOffset`
        // (`UnlockableNPCEntryIcon.cs:74-81` requests them by path). One
        // whole-image sheet per entry id, loaded in `load_static_sheets`.
        "UI/Bestiary/NPCs/NPC_7",
        "UI/Bestiary/NPCs/NPC_10",
        "UI/Bestiary/NPCs/NPC_13",
        "UI/Bestiary/NPCs/NPC_39",
        "UI/Bestiary/NPCs/NPC_87",
        "UI/Bestiary/NPCs/NPC_95",
        "UI/Bestiary/NPCs/NPC_98",
        "UI/Bestiary/NPCs/NPC_113",
        "UI/Bestiary/NPCs/NPC_115",
        "UI/Bestiary/NPCs/NPC_117",
        "UI/Bestiary/NPCs/NPC_127",
        "UI/Bestiary/NPCs/NPC_134",
        "UI/Bestiary/NPCs/NPC_245",
        "UI/Bestiary/NPCs/NPC_259",
        "UI/Bestiary/NPCs/NPC_260",
        "UI/Bestiary/NPCs/NPC_395",
        "UI/Bestiary/NPCs/NPC_398",
        "UI/Bestiary/NPCs/NPC_402",
        "UI/Bestiary/NPCs/NPC_412",
        "UI/Bestiary/NPCs/NPC_454",
        "UI/Bestiary/NPCs/NPC_491",
        "UI/Bestiary/NPCs/NPC_510",
        "UI/Bestiary/NPCs/NPC_513",
        "UI/Bestiary/NPCs/NPC_594",
        "UI/Bestiary/NPCs/NPC_621",
        "UI/Bestiary/Button_Search_2",
        "UI/Bestiary/Button_Search_Border",
        "UI/SearchCancel",
        // A08-0020: the F5 `UIWorldGenDebug` pass-row snapshot button
        // (`UIWorldGenDebug.cs:472-515`: `ButtonBacking` base + `Camera_4` /
        // `Camera_7` icons, `UIWorldGenDebug.cs:488-495`).
        "UI/ButtonBacking",
        "UI/Camera_4",
        "UI/Camera_7",
        // A09-0172 — `TextureAssets.Camera[0..8]` (`Images/UI/Camera_0..7`,
        // `AssetInitializer.cs:600-603`): the capture toolbar glyphs
        // (`CaptureInterface.cs:1216-1242`); `Camera_4`/`Camera_7` already
        // ride the A08-0020 row above.
        "UI/Camera_0",
        "UI/Camera_1",
        "UI/Camera_2",
        "UI/Camera_3",
        "UI/Camera_5",
        "UI/Camera_6",
        // The achievements menu (`UIAchievementsMenu.cs`): the 8-per-row
        // 64 px icon sheet (the locked copy rides +528 px), the icon border,
        // the name/description inner-panel splices (the `_Large` bottom for
        // `largeForOtherLanguages = true`) and the four category frames.
        "UI/Achievements",
        "UI/Achievement_Borders",
        // A08-0016 — `AchievementAdvisor.LoadContent`'s two hover frames
        // (`UI/AchievementAdvisor.cs:42-43`): the fat 80x80 overlay for the
        // small card and the thin 74x74 one for the large card.
        "UI/Achievement_Borders_MouseHover",
        "UI/Achievement_Borders_MouseHoverThin",
        "UI/Achievement_InnerPanelTop",
        "UI/Achievement_InnerPanelBottom",
        "UI/Achievement_InnerPanelBottom_Large",
        "UI/Achievement_Categories",
        // P4 minimap chrome (`MinimapFrameTemplate.cs:30-35`) — 9 styles x 4 sheets.
        "UI/Minimap/Default/MinimapFrame",
        "UI/Minimap/Default/MinimapButton_Reset",
        "UI/Minimap/Default/MinimapButton_ZoomIn",
        "UI/Minimap/Default/MinimapButton_ZoomOut",
        "UI/Minimap/Golden/MinimapFrame",
        "UI/Minimap/Golden/MinimapButton_Reset",
        "UI/Minimap/Golden/MinimapButton_ZoomIn",
        "UI/Minimap/Golden/MinimapButton_ZoomOut",
        "UI/Minimap/Remix/MinimapFrame",
        "UI/Minimap/Remix/MinimapButton_Reset",
        "UI/Minimap/Remix/MinimapButton_ZoomIn",
        "UI/Minimap/Remix/MinimapButton_ZoomOut",
        "UI/Minimap/Sticks/MinimapFrame",
        "UI/Minimap/Sticks/MinimapButton_Reset",
        "UI/Minimap/Sticks/MinimapButton_ZoomIn",
        "UI/Minimap/Sticks/MinimapButton_ZoomOut",
        "UI/Minimap/StoneGold/MinimapFrame",
        "UI/Minimap/StoneGold/MinimapButton_Reset",
        "UI/Minimap/StoneGold/MinimapButton_ZoomIn",
        "UI/Minimap/StoneGold/MinimapButton_ZoomOut",
        "UI/Minimap/TwigLeaf/MinimapFrame",
        "UI/Minimap/TwigLeaf/MinimapButton_Reset",
        "UI/Minimap/TwigLeaf/MinimapButton_ZoomIn",
        "UI/Minimap/TwigLeaf/MinimapButton_ZoomOut",
        "UI/Minimap/Leaf/MinimapFrame",
        "UI/Minimap/Leaf/MinimapButton_Reset",
        "UI/Minimap/Leaf/MinimapButton_ZoomIn",
        "UI/Minimap/Leaf/MinimapButton_ZoomOut",
        "UI/Minimap/Retro/MinimapFrame",
        "UI/Minimap/Retro/MinimapButton_Reset",
        "UI/Minimap/Retro/MinimapButton_ZoomIn",
        "UI/Minimap/Retro/MinimapButton_ZoomOut",
        "UI/Minimap/Valkyrie/MinimapFrame",
        "UI/Minimap/Valkyrie/MinimapButton_Reset",
        "UI/Minimap/Valkyrie/MinimapButton_ZoomIn",
        "UI/Minimap/Valkyrie/MinimapButton_ZoomOut",
        // P4 map-style icon row (`AssetInitializer.cs:691-694`).
        "Map_0",
        "Map_1",
        "Map_2",
        "Map_3",
        "Map_4",
        "Map_5",
        "Map_6",
        "Map_7",
        // The wooden scroll frame behind the fullscreen map (`TextureAssets.Map`,
        // 928x248; `Main.cs:55434-55485`).
        "Map",
        // The biome backdrops behind the fullscreen map: `TextureAssets.MapBGs[i]
        // = "Images/MapBG" + (i + 1)` (`AssetInitializer.cs:646-649`). The
        // indices `map_bg_index` (`map.rs:506-609`) can select are all listed
        // here (dungeon 4, glowshroom 19/20, the evil/hallow surface +
        // underground + ice + desert rows, jungle 8/12, snow 3/11, beach 10,
        // desert 9/14, blood moon 25, graveyard 26); the bestiary-only rows
        // follow below.
        "MapBG1",  // 0  surface default (forest)
        "MapBG2",  // 1  underground forest
        "MapBG3",  // 2  deepest layer
        "MapBG4",  // 3  snow (underground)
        "MapBG10", // 9  desert (surface)
        "MapBG11", // 10 beach
        "MapBG12", // 11 snow (surface)
        "MapBG14", // 13 Lihzahrd brick wall (WallID 87)
        "MapBG15", // 14 desert (underground)
        "MapBG16", // 15 Hive wall (WallID 86/108)
        "MapBG17", // 16 Granite wall (WallID 180/184)
        "MapBG18", // 17 Marble wall (WallID 178/183)
        "MapBG19", // 18 Spider wall (WallID 62/263)
        "MapBG32", // 31 rock layer
        "MapBG33", // 32 space
        // W4-e23 remainder: the bestiary portrait backdrops — the
        // `CommonTags.SpawnConditions` `backgroundImagePath` rows
        // (`BestiaryDatabaseNPCsPopulator.cs:32-246`, drawn by
        // `UIBestiaryNPCEntryPortrait.cs:30-41`); several of these are also
        // reachable from `map_bg_index` (`map.rs:506-609`).
        "MapBG5",  // dungeon
        "MapBG6",  // corruption
        "MapBG7",  // crimson
        "MapBG8",  // hallow
        "MapBG9",  // jungle
        "MapBG13", // underground jungle
        "MapBG20", // surface mushroom
        "MapBG21", // underground mushroom
        "MapBG22", // underground hallow
        "MapBG23", // underground corruption
        "MapBG24", // underground crimson
        "MapBG26", // blood moon
        "MapBG27", // graveyard
        "MapBG28", // nebula pillar
        "MapBG29", // solar pillar
        "MapBG30", // vortex pillar
        "MapBG31", // stardust pillar
        "MapBG34", // corrupt ice
        "MapBG35", // crimson ice
        "MapBG36", // hallow ice
        "MapBG37", // corrupt desert
        "MapBG38", // crimson desert
        "MapBG39", // hallow desert
        "MapBG40", // corrupt underground desert
        "MapBG41", // crimson underground desert
        "MapBG42", // hallow underground desert
        // W4-e23 final phase: the portrait's decorative overlays — the
        // `Visuals.*` + `Events.Sandstorm` overlay ctor paths
        // (`BestiaryDatabaseNPCsPopulator.cs:112`/`:291-322`, drawn by
        // `UIBestiaryNPCEntryPortrait.cs:42-55`).
        "MapBGOverlay1", // sandstorm
        "MapBGOverlay2", // rain
        "MapBGOverlay3", // sun
        "MapBGOverlay4", // moon
        "MapBGOverlay5", // eclipse sun
        "MapBGOverlay6", // blizzard
        "MapBGOverlay7", // meteor
        "MapBGOverlay8", // pumpkin moon
        "MapBGOverlay9", // frost moon
        // P5 settings sliders (`AssetInitializer.cs:650-654`): the
        // `IngameOptions.DrawValueBar` chrome and the `Main.DrawMenu` HSL colour
        // sliders. `ColorHighlight` is `Images/UI/Slider_Highlight`, NOT
        // `Images/ColorHighlight` (`AssetInitializer.cs:654`).
        "Hue",
        "ColorBar",
        "ColorBlip",
        "ColorSlider",
        "UI/Slider_Highlight",
        // A08-0013 — the Stylist hair-window chrome (`Main.DrawHairWindow`,
        // `Main.cs:44856-45293`; `AssetInitializer.cs:611-614`, `:863`):
        // `HairStyleBack` (534x198 panel), `ScrollLeftButton`/`ScrollRightButton`
        // = `Images/RecLeft`/`RecRight` (16x16 arrows).
        "HairStyleBack",
        "RecLeft",
        "RecRight",
        // `Images/UI/TitleLinkButtons` (`Main.TitleLinks`,
        // `LinkButtonsInitializer.cs:26`): the 8x2 title-screen social buttons
        // (`Main.DrawSocialMediaButtons`, `Main.cs:53465-53474`).
        "UI/TitleLinkButtons",
        // P6 front-end (`UICharacterListItem.cs:52-60`, `UIWorldListItem.cs:210-221`,
        // `UICharacter.cs:45`, `AWorldListItem.cs:199`, `UICharacterCreation.cs`,
        // `UIWorldCreation.cs`, `UIVirtualKeyboard.cs:171-172`). Includes
        // `PreviewDifficultyExpert2` — the fourth bunny slot the Lookups table
        // carries (the plan's whitelist list omits it; `UIWorldCreationPreview.cs:53`).
        "UI/ButtonPlay",
        "UI/ButtonRename",
        "UI/ButtonDelete",
        "UI/ButtonSeed",
        "UI/ButtonFavoriteActive",
        "UI/ButtonFavoriteInactive",
        "UI/ButtonCloudActive",
        "UI/ButtonCloudInactive",
        "UI/Divider",
        // W4-d85 FINAL: the issue-report indicator's button pair
        // (`IssueReportsIndicator.cs:41-42`).
        "UI/Workshop/IssueButton",
        "UI/Workshop/IssueButton_Outline",
        "UI/InnerPanelBackground",
        "UI/PlayerBackground",
        "UI/IconCrimson",
        "UI/IconCompletion",
        "UI/IconMixedSeed",
        "UI/IconPlayedBefore",
        "UI/IconNewlyGenerated",
        // S1-E-17: the loading screen's bar frames (`UIGenProgressBar.cs:34-37`).
        "UI/WorldGen/Outer_Corrupt",
        "UI/WorldGen/Outer_Crimson",
        "UI/WorldGen/Outer_Random",
        "UI/WorldGen/Outer_Lower",
        // P6 front-end: the character-creation panel chrome (CharCreation).
        "UI/CharCreation/CategoryPanel",
        "UI/CharCreation/CategoryPanelBorder",
        "UI/CharCreation/CategoryPanelHighlight",
        "UI/CharCreation/PanelGrayscale",
        "UI/CharCreation/SmallPanel",
        "UI/CharCreation/SmallPanelBorder",
        "UI/CharCreation/CharInfo",
        "UI/CharCreation/HairStyle_Hair",
        "UI/CharCreation/HairStyle_Arrow",
        "UI/CharCreation/ColorHair",
        "UI/CharCreation/ColorEye",
        "UI/CharCreation/ColorEyeBack",
        "UI/CharCreation/ColorSkin",
        "UI/CharCreation/ColorShirt",
        "UI/CharCreation/ColorUndershirt",
        "UI/CharCreation/ColorPants",
        "UI/CharCreation/ColorShoes",
        "UI/CharCreation/Copy",
        "UI/CharCreation/Paste",
        "UI/CharCreation/Randomize",
        "UI/CharCreation/ClothStyleMale",
        "UI/CharCreation/ClothStyleFemale",
        "UI/CharCreation/Voice",
        "UI/CharCreation/ColorCharacter",
        // W4-e10 — the voice prev/next buttons + their hover outline
        // (`UICharacterCreation.cs:450-451`), 64x64 `Frame(2,2)` sheets.
        "UI/TexturePackButtons",
        "UI/TexturePackButtonsOutline",
        "UI/WorldCreation/PreviewBorder",
        "UI/WorldCreation/IconRandomName",
        "UI/WorldCreation/IconRandomSeed",
        "UI/WorldCreation/IconSizeSmall",
        "UI/WorldCreation/IconSizeMedium",
        "UI/WorldCreation/IconSizeLarge",
        "UI/WorldCreation/IconDifficultyCreative",
        "UI/WorldCreation/IconDifficultyNormal",
        "UI/WorldCreation/IconDifficultyExpert",
        "UI/WorldCreation/IconDifficultyMaster",
        "UI/WorldCreation/IconEvilRandom",
        "UI/WorldCreation/IconEvilCorruption",
        "UI/WorldCreation/IconEvilCrimson",
        "UI/WorldCreation/PreviewDifficultyNormal1",
        "UI/WorldCreation/PreviewDifficultyExpert1",
        "UI/WorldCreation/PreviewDifficultyMaster1",
        "UI/WorldCreation/PreviewDifficultyNormal2",
        "UI/WorldCreation/PreviewDifficultyCreative2",
        "UI/WorldCreation/PreviewDifficultyExpert2",
        "UI/WorldCreation/PreviewDifficultyMaster2",
        "UI/WorldCreation/PreviewEvilRandom",
        "UI/WorldCreation/PreviewEvilCorruption",
        "UI/WorldCreation/PreviewEvilCrimson",
        "UI/WorldCreation/PreviewSizeSmall",
        "UI/WorldCreation/PreviewSizeMedium",
        "UI/WorldCreation/PreviewSizeLarge",
        // W4-d85: the Advanced tab's seed-option icons
        // (`AWorldGenerationOption.cs:61` — `Images/UI/WorldCreation/{KeyName}`)
        // and the secret-seed button's icon (`UIWorldCreationAdvanced.cs:182`).
        "UI/WorldCreation/Seed_Normal",
        "UI/WorldCreation/Seed_NotTheBees",
        "UI/WorldCreation/Seed_Drunk",
        "UI/WorldCreation/Seed_Celebration",
        "UI/WorldCreation/Seed_TheConstant",
        "UI/WorldCreation/Seed_ForTheWorthy",
        "UI/WorldCreation/Seed_NoTraps",
        "UI/WorldCreation/Seed_Remix",
        "UI/WorldCreation/Seed_Everything",
        "UI/WorldCreation/Seed_Skyblock",
        "UI/WorldCreation/Seed_Secret",
        "UI/VK_Shift",
        "UI/VK_Backspace",
        // W4-d84: the Workshop/ResourcePack cluster (`UIWorkshopHub.cs:122/136/
        // 150/164`, `UIResourcePackSelectionMenu.cs:136/187`,
        // `UIResourcePack.cs` icon fallback, `UIWorkshopPublish*ListItem.cs:78`).
        "UI/Workshop/HubResourcepacks",
        "UI/Workshop/HubWorlds",
        "UI/Workshop/HubPublishResourcepacks",
        "UI/Workshop/HubPublishWorlds",
        "UI/Workshop/Publish",
        // W4-d86: the publish-info form's list/preview/publicity sheets
        // (`AWorkshopPublishInfoState.cs:147/157/316/383`,
        // `GroupOptionButton.cs:126-128`). K9-6.
        "UI/Workshop/ListBackground",
        "UI/Workshop/DefaultPreviewImage",
        "UI/Workshop/PublicityPublic",
        "UI/Workshop/PublicityFriendsOnly",
        "UI/Workshop/PublicityPrivate",
        // `TextureAssets.Extra[243]` — the Steam-workshop badge
        // (`UIWorkshopImportWorldListItem.cs:63/:168`, `UIResourcePack.cs:104`).
        "Extra_243",
        "UI/DefaultResourcePackIcon",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_133",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_143",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_144",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_145",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_553",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_555",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_561",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_552",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_554",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_566",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_564",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_551",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_568",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_558",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_574",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_565",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_569",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_570",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_572",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_576",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_550",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_548",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_212",
        // fix15 H36 — the pirate family's own sheets (the v1 drew the
        // Deckhand's NPC_212 art for all four non-captains; `NPCID.cs:11495-
        // 11503`): 213 the PirateCorsair, 214 the PirateDeadeye, 215 the
        // PirateCrossbower (216 the PirateCaptain keeps its own row below).
        "NPC_213",
        "NPC_214",
        "NPC_215",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_216",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_471",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_5",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_115",
        // Found by the M4-NPC-3v sheet-packing guard: a draw arm asked the atlas
        // for this sheet and it was never packed (a silent no-draw).
        "NPC_117",
        // S1-D-3ff wave A — the 24 LOW-id kinds' sheets, one per kind,
        // keyed by the vanilla net id in `NpcAssets::npc_sheets`
        // (`render/entities.rs`'s WAVE_A_SHEETS).
        "NPC_16",
        "NPC_52",
        "NPC_53",
        "NPC_59",
        "NPC_71",
        "NPC_81",
        "NPC_132",
        "NPC_138",
        "NPC_147",
        "NPC_161",
        "NPC_183",
        "NPC_184",
        "NPC_186",
        "NPC_187",
        "NPC_188",
        "NPC_189",
        "NPC_190",
        "NPC_191",
        "NPC_192",
        "NPC_193",
        "NPC_194",
        "NPC_200",
        "NPC_223",
        "NPC_225",
        // S1-D-3 W-9 fishron wiring — the boss + its three hazards' sheets
        // (`render/entities.rs`'s FISHRON_SHEETS), keyed by the vanilla
        // net id in `NpcAssets::npc_sheets`.
        "NPC_370",
        "NPC_371",
        "NPC_372",
        "NPC_373",
        // S1-D-3z — the five holiday zombies' sheets, one per kind, keyed by
        // the vanilla net id in `NpcAssets::npc_sheets`
        // (`render/entities.rs`'s HOLIDAY_ZOMBIE_SHEETS).
        "NPC_319",
        "NPC_320",
        "NPC_321",
        "NPC_331",
        "NPC_332",
        // S1-D-3z — the blood-moon pair's sheets (`render/entities.rs`'s
        // BLOOD_MOON_SHEETS): 489 the Blood Zombie, 490 the Drippler.
        "NPC_489",
        "NPC_490",
        // W4-c4 - the style-44 swimmers' sheets (STYLE44_SHEETS): 509
        // the Giant Antlion Swarmer, 581 the Antlion Swarmer, 587 the
        // Wandering Eye Fish. E8 merge: NPC_224 rides d37's row above.
        "NPC_509",
        "NPC_581",
        "NPC_587",
        // W4-c4 — the style-16 swimmers' sheets (`render/entities.rs`'s
        // STYLE16_SHEETS): 57 the Corrupt Goldfish, 157 the Arapaima, 241
        // the Blood Feeder, 465 the Vicious Goldfish, 592 the Gold
        // Goldfish, 607 the Pupfish, 615 the Dolphin, 688 the Pufferfish.
        // Skyline-measured headroom (tools/_w4c4_headroom.js): the eight
        // sheets lift the main set 7757 → 7762 px and the full gore+font
        // set 8143 → 8150 px — both under 8192. The Orca's NPC_692
        // (136×992) overflows the full set (8226) — atlas-deferred (the
        // wyvern precedent).
        // E8 merge: NPC_57/NPC_241 ride d34/d37's rows above; NPC_688
        // lands with d43 (the sheet census survives, research/144/148).
        "NPC_157",
        "NPC_465",
        "NPC_592",
        "NPC_607",
        "NPC_615",
        // W4-d41 — the cavern crawdads'/shellies' sheets
        // (`render/entities.rs`'s CAVERN_SHEETS), keyed by the vanilla
        // net id in `NpcAssets::npc_sheets`.
        "NPC_494",
        "NPC_495",
        "NPC_496",
        "NPC_497",
        // W4-d41 — the nine salamander colours (CAVERN_SHEETS).
        "NPC_498",
        "NPC_499",
        "NPC_500",
        "NPC_501",
        "NPC_502",
        "NPC_503",
        "NPC_504",
        "NPC_505",
        "NPC_506",
        // W4-d41 — the desert antlions + the Dune Splicer chain
        // (DESERT_SHEETS).
        "NPC_508",
        "NPC_510",
        "NPC_511",
        "NPC_512",
        // W4-d41 — the Tomb Crawler chain + the solar fragments
        // (TOMB_SOLAR_SHEETS).
        "NPC_513",
        "NPC_514",
        "NPC_515",
        "NPC_516",
        "NPC_519",
        // W4-d41 — the ancient orbs + the desert ghouls
        // (ANCIENT_GHOUL_SHEETS).
        "NPC_522",
        "NPC_523",
        "NPC_524",
        "NPC_525",
        "NPC_526",
        // W4-d41 — the hallowed ghoul + the lamias + the sand poachers
        // (LAMIA_SCORPION_SHEETS).
        "NPC_527",
        "NPC_528",
        "NPC_529",
        "NPC_530",
        "NPC_531",
        // W4-d41 — the basilisk + the tortured soul + the slimes + the
        // bride (BASILISK_SOUL_SHEETS).
        "NPC_532",
        "NPC_534",
        "NPC_535",
        "NPC_536",
        "NPC_537",
        // W4-d41 — the critters + the tumbler (CRITTER_TUMBLER_SHEETS).
        "NPC_538",
        "NPC_539",
        "NPC_546",
        // The Pumpkin Moon wave family's sheets (`S1-F-13b` Phase 2): one per
        // kind — the Scarecrows (305-314) and the six named kinds
        // (315/325/326/327/329/330) — keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`'s PUMPKIN_SHEETS).
        "NPC_305",
        "NPC_306",
        "NPC_307",
        "NPC_308",
        "NPC_309",
        "NPC_310",
        "NPC_311",
        "NPC_312",
        "NPC_313",
        "NPC_314",
        "NPC_315",
        "NPC_325",
        "NPC_326",
        "NPC_327",
        // W4-c6 style-59 wiring: the Pumpking blade's own sheet
        // (`PUMPKING_BLADE_SHEET` — the draw arm asks `npc_sheet(328)`).
        "NPC_328",
        "NPC_329",
        "NPC_330",
        // The Frost Moon wave family's sheets (`S1-F-13c` slice A): one per
        // kind — the Zombie Elf trio (338-340), the Present Mimic (341),
        // the Gingerbread Man (342), the Yeti (343) and the Everscream
        // (344) — keyed by the vanilla net id in `NpcAssets::npc_sheets`
        // (`render/entities.rs`'s SNOW_SHEETS).
        "NPC_338",
        "NPC_339",
        "NPC_340",
        "NPC_341",
        "NPC_342",
        "NPC_343",
        "NPC_344",
        // The Frost Moon wave family (`S1-F-13c` slice B — `FROST_SHEETS`).
        "NPC_345",
        "NPC_346",
        "NPC_347",
        "NPC_348",
        "NPC_349",
        "NPC_350",
        "NPC_351",
        "NPC_352",
        // The Queen Bee's volley minions (S1-D-3 W-3 — `BEE_SHEETS`).
        "NPC_210",
        "NPC_211",
        // The small-kinds wiring wave (S1-D-3-wire-smallkinds): the four
        // wired kinds' own sheets, keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`'s SMALL_KIND_SHEETS).
        "NPC_72",
        "NPC_250",
        "NPC_288",
        // W4-d34 kinds 1-70 coverage wave (phase 1).
        "NPC_31",
        "NPC_34",
        "NPC_37",
        "NPC_43",
        // W4-d34 kinds 1-70 coverage wave (phase 2).
        "NPC_39",
        "NPC_40",
        "NPC_41",
        "NPC_47",
        "NPC_48",
        // W4-d34 kinds 1-70 coverage wave (phase 3).
        "NPC_56",
        "NPC_57",
        "NPC_61",
        "NPC_62",
        "NPC_63",
        // W4-d34 kinds 1-70 coverage wave (phase 4; merge-side: NPC_64/69/70
        // dropped with the g8-owned dups — 367 §1).
        "NPC_67",
        "NPC_68",
        // W4-d38 b7 — the kinds' own sheets.
        "NPC_333",
        "NPC_334",
        "NPC_335",
        "NPC_336",
        "NPC_337",
        // W4-d38 b6 — the kinds' own sheets.
        "NPC_318",
        "NPC_322",
        "NPC_323",
        "NPC_324",
        // W4-d38 b5 — the kinds' own sheets.
        "NPC_302",
        "NPC_303",
        "NPC_304",
        "NPC_316",
        "NPC_317",
        // W4-d38 b4 — the kinds' own sheets.
        "NPC_297",
        "NPC_298",
        "NPC_299",
        "NPC_300",
        "NPC_301",
        // W4-d38 b3 — the kinds' own sheets.
        "NPC_292",
        "NPC_293",
        "NPC_294",
        "NPC_295",
        "NPC_296",
        // W4-d38 b2 — the kinds' own sheets.
        "NPC_286",
        "NPC_287",
        "NPC_289",
        "NPC_290",
        "NPC_291",
        // W4-d38 b1 — the kinds' own sheets.
        "NPC_281",
        "NPC_282",
        "NPC_283",
        "NPC_284",
        "NPC_285",
        // W4-d37 — the NPCID 211-280 band's own sheets, keyed by the vanilla
        // net id in `NpcAssets::npc_sheets` (`render/entities.rs`'s
        // D37_SHEETS). The three Hide=true bestiary folds (230/236/239) still
        // pack their own draw sheet.
        "NPC_217",
        "NPC_218",
        "NPC_219",
        "NPC_220",
        "NPC_221",
        "NPC_224",
        "NPC_226",
        "NPC_229",
        "NPC_230",
        "NPC_231",
        "NPC_232",
        "NPC_233",
        "NPC_234",
        "NPC_235",
        "NPC_236",
        "NPC_237",
        "NPC_238",
        "NPC_239",
        "NPC_240",
        "NPC_241",
        "NPC_242",
        "NPC_243",
        "NPC_244",
        "NPC_251",
        "NPC_252",
        "NPC_253",
        "NPC_254",
        "NPC_255",
        "NPC_256",
        "NPC_257",
        "NPC_258",
        "NPC_259",
        "NPC_260",
        "NPC_268",
        "NPC_269",
        "NPC_270",
        "NPC_271",
        "NPC_272",
        "NPC_273",
        "NPC_274",
        "NPC_275",
        "NPC_276",
        "NPC_277",
        "NPC_278",
        "NPC_279",
        "NPC_280",
        // W4-d40 sheets phase — the 421-490 band's packed kinds
        // (`render/entities.rs`'s D40_SHEETS). The wave's other 20 sheets
        // (440/449/450/451/452/453/460/461/466/467/468/473/474/475/476/
        // 477/479/480/481/483) now all ride the multi-page atlas: the 14
        // bestiary-gap rows further down pack 453/460/461/466/467/468/473/
        // 474/475/477/479/480/481/483, and the six still missing
        // (440/449/450/451/452/476) ride the AUDIT 4 block below (the
        // multi-page atlas lifts the old 8192-px bound, so the d35
        // ATLAS-REPACK deferral no longer applies).
        "NPC_430",
        "NPC_431",
        "NPC_432",
        "NPC_433",
        "NPC_434",
        "NPC_435",
        "NPC_436",
        "NPC_437",
        "NPC_438",
        // fix15 H34 — the Lunatic Cultist's OWN sheet (NPCID.CultistBoss
        // 439; the v1 stood the boss on NPC_422's Vortex-pillar art).
        "NPC_439",
        "NPC_442",
        "NPC_443",
        "NPC_444",
        "NPC_445",
        "NPC_446",
        "NPC_447",
        "NPC_448",
        // W4-d9 wiring (the d40 dragon rows): the Phantasm Dragon's chain
        // + the 521 squidhead's own sheets, keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`'s
        // CULTIST_DRAGON_SHEETS).
        "NPC_454",
        "NPC_455",
        "NPC_456",
        "NPC_457",
        "NPC_458",
        "NPC_459",
        "NPC_462",
        "NPC_463",
        "NPC_464",
        // (merge-side: NPC_465 dropped with d40's CrimsonGoldfish dup port —
        // c4's kept impl packs its own sheet at the small-lanes splice.)
        "NPC_469",
        "NPC_470",
        "NPC_472",
        "NPC_478",
        "NPC_482",
        // W4-c10 — the waterfowl family's own sheets (`WATERFOWL_SHEETS`).
        "NPC_362",
        "NPC_363",
        "NPC_364",
        "NPC_365",
        "NPC_602",
        "NPC_603",
        "NPC_608",
        "NPC_609",
        // E8 merge: the c10 12-critter sheet tail dropped (d40/c8's rows above).
        // W4-c8 - the crawling-critter family's own sheets
        // (`CRAWLER_SHEETS`), keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`). E8 merge: the
        // 448/484-487 dups ride d40's D40_SHEETS rows above.
        "NPC_357",
        "NPC_374",
        "NPC_375",
        "NPC_488",
        // W4-d35 sheets phase — the 21 packed kinds of the 71-140 wave
        // (`render/entities.rs`'s D35_SHEETS). The wave's other 12 sheets
        // (79/80/84/85/86/103/104/109/110/120/122/140) stay DEFERRED: the
        // id-order greedy over the real .xnb dims (tools/_d35_idorder.js,
        // the c4 LZX harness) packs these 21 at 8188 px main / 8188 px
        // boot-font — 4 px under the 8192 strict-GPU bound; every skipped
        // sheet would overflow (the smallest, NPC_103, +8/+14 px). The
        // in-flight sibling branches' pushed additions already overflow
        // the bound on their own (union 8530 px, tools/_d35_headroom.js)
        // — the atlas-repack wave owns that reconciliation.
        "NPC_73",
        "NPC_74",
        "NPC_75",
        "NPC_77",
        "NPC_78",
        "NPC_82",
        "NPC_83",
        "NPC_93",
        "NPC_94",
        "NPC_95",
        "NPC_96",
        "NPC_97",
        "NPC_98",
        "NPC_99",
        "NPC_100",
        "NPC_101",
        "NPC_102",
        "NPC_112",
        "NPC_116",
        "NPC_121",
        "NPC_137",
        // W4-c3: the WaterBoltMimic's own sheet (the 34/289 rows are
        // d34/d38's above - E8 drop; STYLE10_SHEETS keeps only NPC_694).
        // W4-d33 — the dragonfly sheets (`DRAGONFLY_SHEETS`).
        "NPC_595",
        "NPC_596",
        "NPC_597",
        "NPC_598",
        "NPC_599",
        "NPC_600",
        "NPC_601",
        // W4-d33 wiring — the fairy critters' + the windy balloon's
        // sheets (`FAIRY_BALLOON_SHEETS`). d42 batch-2/3's rows,
        // constants-copy (keep-one d37c-E3).
        "NPC_583",
        "NPC_584",
        "NPC_585",
        "NPC_594",
        "NPC_694",
        // W4-c7 — the firefly family's own sheets (`FIREFLY_SHEETS`).
        "NPC_355",
        "NPC_358",
        "NPC_654",
        "NPC_677",
        "NPC_606",
        // The snail wall-crawler family + its shimmer target (W4-c9):
        // one sheet per kind, keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`'s SNAIL_SHEETS).
        // E8 merge: NPC_677 is c7's row above; the 5 gold sheets ride
        // d40's D40_SHEETS rows above (the dup drops).
        "NPC_359",
        "NPC_360",
        "NPC_655",
        "NPC_484",
        "NPC_485",
        "NPC_486",
        "NPC_487",
        // AUDIT 4 c3807 — the remaining retail `Images/NPC_<id>` sheets the
        // multi-page atlas now admits (C# `AssetInitializer.cs:430-433` loads
        // every `Images/NPC_<id>`): 440 the Cultist Boss Clone, 449-452 the
        // Bone Throwing Skeletons, 476 the Jungle Mimic, 88-92 the Wyvern
        // segments, 579/591/593/622/623 the folded draw sheets, plus the
        // vanilla placeholder slots 76/146/547 (NPCID.None2/None3/DD2AttackerTest).
        "NPC_76",
        "NPC_88",
        "NPC_89",
        "NPC_90",
        "NPC_91",
        "NPC_92",
        "NPC_146",
        "NPC_440",
        "NPC_449",
        "NPC_450",
        "NPC_451",
        "NPC_452",
        "NPC_476",
        "NPC_547",
        "NPC_579",
        "NPC_591",
        "NPC_593",
        "NPC_622",
        "NPC_623",
    // W4-d23 — the man-eater / spit-flare / aiStyle-14 flyer families'
    // own draw sheets (the already-packed siblings ride d34/d37/d40's
    // rows above).
    "NPC_175",
    "NPC_666",
    "NPC_150",
    "NPC_151",
    "NPC_152",
    "NPC_156",
    "NPC_158",
    "NPC_159",
    "NPC_634",
    "NPC_660",
        // W4-d125 sheets phase: the Empress + the Lacewing's own sheets
        // (`D125_SHEETS`). REAL .xnb dims 166x352 / 24x72 (the pinned LZX
        // harness, tools/_d125_sheets_measure.js): both pack SOLO on this
        // branch's base at skyline 8116 px main / 8117 px boot-font (76/75
        // px headroom under the 8192 strict-GPU bound, verify() + double-run
        // determinism). The sibling-union overflow is the atlas-repack
        // wave's (research/113 on task/W4-d35-npc-kinds-71-140).
        "NPC_636",
        "NPC_661",
        // W4-d125 draw phase: the HallowBoss arm's halo ring (Extra_188,
        // 166x174). The five sibling overlay strips were originally
        // deferred to the repack wave; the multi-page atlas (fix15 H35's
        // Extra_159/187) admits the rest too: Extra_157 (195x1221, the
        // shader body copy, 11 rows), Extra_158/160 (174x1204, the
        // left/right arm chains, 7 rows) — J4-1/J4-3.
        "Extra_188",
        // fix15 H35 — the Empress's wing/aura strips the DrawNPCDirect_HallowBoss
        // arm draws (`Main.cs:27083-27251`: Extra[159]/[158]/[160]/[157] at
        // `:27089-27094`, Extra[187] at `:27192`/`:27239`): Extra_159 (11-frame
        // 195x1221 wings) and Extra_187 (8-frame 178x1488 phase-2 wings). The
        // multi-page atlas packs both without the old 8192 headroom squeeze.
        "Extra_159",
        "Extra_187",
        // J4-1/J4-3 — the arm chains and the shader-pass body copy.
        "Extra_157",
        "Extra_158",
        "Extra_160",
        // W4-g8 lane 1 batch 1 — the d22-d33 machines' kinds' own sheets
        // (`render/entities.rs`'s KIND_WIRE_1_SHEETS), keyed by the vanilla
        // net id in `NpcAssets::npc_sheets`.
        "NPC_64",
        "NPC_69",
        "NPC_70",
        "NPC_84",
        "NPC_85",
        // W4-g8 lane 1 batch 2 — the d22-d33 machines' kinds' own sheets
        // (`render/entities.rs`'s KIND_WIRE_2_SHEETS).
        "NPC_103",
        "NPC_122",
        "NPC_164",
        "NPC_165",
        "NPC_169",
        "NPC_174",
        "NPC_177",
        "NPC_179",
        "NPC_182",
        "NPC_195",
        "NPC_196",
        // W4-g82 — the rope coils' trailing-chain sheets (`Main.DrawProjDirect`):
        // `Main.cs:29222-29273` — proj 171 draws `TextureAssets.Chain16`
        // (`:29271`); `:29274-29334` — proj 475 draws `Chain38`/`Chain39`
        // (`:29326`/`:29330`); `:29335-29394` — proj 505/506 draw
        // `TextureAssets.Chains[4..7]` (`:29385-29391`). The sheets load as
        // `Images/Chain16` (`AssetInitializer.cs:905`), `Images/Chain38/39`
        // (`:927-928`) and `Images/Chains_<i>` (`:884-887`).
        "Chain16",
        "Chain38",
        "Chain39",
        "Chains_4",
        "Chains_5",
        "Chains_6",
        "Chains_7",
        // W4-f42 — the sandstorm debris + desert family's sheets, keyed by
        // the vanilla net id in `NpcAssets::npc_sheets`
        // (`render/entities.rs`'s DESERT_SHEETS).
        "NPC_79",
        "NPC_630",
        "NPC_80",
        "NPC_580",
        "NPC_521",
        // W4-d39 (research/125) — the Butterfly's own sheet, keyed by
        // the vanilla net id in `NpcAssets::npc_sheets`
        // (`render/entities.rs`'s CRITTER_SHEETS); the scorpion pair +
        // the grasshopper likewise.
        "NPC_356",
        "NPC_366",
        "NPC_367",
        // W4-f18 batch 2 — the critters' own sheets (the Duck2 363 draws
        // its own NPC_363 even though its bestiary credit folds onto 362).
        "NPC_361",
        // W4-f18 batch 4 — the kinds' own sheets (the folded
        // CultistArcherWhite 380 draws its own art).
        "NPC_377",
        "NPC_378",
        "NPC_379",
        "NPC_380",
        // W4-e26 — the luck critter sheets (`LUCK_CRITTER_SHEETS`, E8
        // keep-one: the Duck's NPC_362 dropped to c10).
        "NPC_604",
        "NPC_605",
        // W4-g10 lane 3 — the town pets' own sheets, keyed by the vanilla
        // net id in `NpcAssets::npc_sheets` (`render/entities.rs`'s
        // TOWN_PET_SHEETS).
        "NPC_637",
        "NPC_638",
        "NPC_656",
        "NPC_670",
        "NPC_678",
        "NPC_695",
        "NPC_696",
        "NPC_689",
        "NPC_690",
        "NPC_691",
        "NPC_692",
        "NPC_684",
        "NPC_685",
        "NPC_686",
        "NPC_687",
        "NPC_688",
        "NPC_679",
        "NPC_680",
        "NPC_681",
        "NPC_682",
        "NPC_683",
        // Doc-sweep lane 36 — the ShimmerSlime's 2-frame strip (the
        // d35 atlas-repack wave owns the packing reconciliation; a
        // missing file keeps the draw arm's None fallback).
        "NPC_676",
        // The Shimmerfly (W4-c9's sheet, adopted by W4-g62 with the kind
        // rowing): its own strip, keyed by the vanilla net id in
        // `NpcAssets::npc_sheets` (`render/entities.rs`'s SNAIL_SHEETS).
        // The snail trio's sheets stay c9's (the merge dedupes).
        "NPC_674",
        "NPC_675",
        "NPC_669",
        "NPC_671",
        "NPC_672",
        "NPC_673",
        "NPC_662",
        "NPC_664",
        "NPC_665",
        "NPC_667",
        "NPC_657",
        "NPC_658",
        "NPC_659",
        "NPC_652",
        "NPC_653",
        "NPC_647",
        "NPC_648",
        "NPC_649",
        "NPC_650",
        "NPC_651",
        "NPC_642",
        "NPC_643",
        "NPC_644",
        "NPC_645",
        "NPC_646",
        "NPC_639",
        "NPC_640",
        "NPC_641",
        "NPC_631",
        "NPC_632",
        "NPC_635",
        // W4-d36 census batch 0 (the repack wave packs the union —
        // research/108 §5's 8192 overflow note).
        "NPC_141",
        "NPC_148",
        "NPC_149",
        "NPC_153",
        "NPC_154",
        // W4-d36 E4 — the Wolf's own strip.
        "NPC_155",
        // W4-d36 E4b - Frankenstein's own strip.
        "NPC_162",
        // W4-d36 E4 batch 2 — the remaining fighters' own strips (163 is
        // the draw sheet; the bestiary fold row samples NPC_238, the wall
        // crawler's credit art — `ContentSamples.cs:1022`).
        "NPC_163",
        "NPC_166",
        "NPC_167",
        // W4-d36 hover batch.
        "NPC_173",
        "NPC_176",
        "NPC_205",
        // W4-d36 E4 batch 3 — the five kinds' own strips (168 the Corrupt
        // Penguin, 170/171/180 the pigron trio, 181 the Face Monster).
        "NPC_168",
        "NPC_170",
        "NPC_171",
        "NPC_180",
        "NPC_181",
        // W4-d36 E4 batch 4 — the four kinds' own strips (185 the Snow
        // Flinx, 197 the Armored Viking, 198 the Lihzahrd, 199 the Lihzahrd
        // Crawler — the 199 draw sheet stays its own under the 198 credit
        // fold, the BlackRecluse 163 precedent).
        "NPC_185",
        "NPC_197",
        "NPC_198",
        "NPC_199",
        // W4-d36 E4 batch 5 — the SEAL batch's five own strips (201/202/
        // 203 the bone trio, 204 the Spiked Jungle Slime, 206 the Icy
        // Merman — all own credits, no folds).
        "NPC_201",
        "NPC_202",
        "NPC_203",
        "NPC_204",
        "NPC_206",
        // W4-d11 DOC-SWEEP — the BloodSquid's own sheet
        // (`render/entities.rs`'s SMALL_KIND_SHEETS 619 row).
        "NPC_619",
        // l8-assets L8-5 — the Old One's Army tier-2/3 family and lane
        // portal portrait strips (plus the Truffle's NPC_118). They are
        // bestiary-table rows (`BESTIARY_NPC_SHEET_IDS`) but were never in
        // the static pack list, so `atlas.sheet` answered `None` and the
        // portrait drew blank. The C# `AssetInitializer.cs:430-433` loads
        // `Images/NPC_<id>` for the bestiary's `TextureAssets.Npc[id]`.
        "NPC_118",
        "NPC_549",
        "NPC_556",
        "NPC_557",
        "NPC_559",
        "NPC_560",
        "NPC_562",
        "NPC_563",
        "NPC_567",
        "NPC_571",
        "NPC_573",
        "NPC_575",
        "NPC_577",
        // S1/bestiary-portrait-gap (a19-assets-bestiary-lookups-1) — the
        // portrait strips for the bestiary slots appended to
        // `BESTIARY_NPC_SHEET_IDS` above whose `Images/NPC_<id>` file was not
        // packed yet (`BestiaryDatabaseNPCsPopulator.cs:765-800`: every
        // non-Hide NPC has bestiary art; `AssetInitializer.cs:430-433` loads
        // `Images/NPC_<id>` for the bestiary icon).
        "NPC_86",
        "NPC_87",
        "NPC_104",
        "NPC_109",
        "NPC_110",
        "NPC_120",
        "NPC_140",
        "NPC_142",
        "NPC_160",
        "NPC_178",
        "NPC_209",
        "NPC_453",
        "NPC_460",
        "NPC_461",
        "NPC_466",
        "NPC_467",
        "NPC_468",
        "NPC_473",
        "NPC_474",
        "NPC_475",
        "NPC_477",
        "NPC_479",
        "NPC_480",
        "NPC_481",
        "NPC_483",
        "NPC_541",
        "NPC_542",
        "NPC_543",
        "NPC_544",
        "NPC_545",
        "NPC_578",
        "NPC_582",
        "NPC_586",
        "NPC_590",
        "NPC_610",
        "NPC_611",
        "NPC_612",
        "NPC_613",
        "NPC_614",
        "NPC_616",
        "NPC_617",
        "NPC_618",
        "NPC_620",
        "NPC_621",
        "NPC_624",
        "NPC_625",
        "NPC_626",
        "NPC_627",
        "NPC_628",
        "NPC_629",
        // AUDIT 3 follow-ups — sheets the NPC pass already asks for through
        // `npc_tex_if_packed` and the player-layer follow-ups; appended last
        // so the earlier slots keep their indexes.
        // `TextureAssets.WraithEye` (`Images/Wraith_Eyes`, AssetInitializer.cs:627).
        "Wraith_Eyes",
        // A07-0073 — `TextureAssets.ReaperEye` (`Images/Reaper_Eyes`,
        // AssetInitializer.cs:642): the Reaper's eye overlay + 19 trail copies
        // (`Main.cs:26306-26313`).
        "Reaper_Eyes",
        // A07-0074 — `TextureAssets.Golem[1..3]` (`Images/GolemLights1..3`,
        // AssetInitializer.cs:943-946) and `TextureAssets.Extra[106]`/`[107]`
        // (`Images/Extra_106`/`Extra_107`): the Golem family's additive
        // face/eye overlays (`Main.cs:26314-26356`).
        "GolemLights1",
        "GolemLights2",
        "GolemLights3",
        "Extra_106",
        "Extra_107",
        // `TextureAssets.EyeLaser` (`Images/Eye_Laser`, AssetInitializer.cs:874).
        "Eye_Laser",
        // `TextureAssets.EyeLaserSmall` (`Images/Eye_Laser_Small`,
        // AssetInitializer.cs:933): the Retanimini (proj 387) overlay.
        "Eye_Laser_Small",
        // `TextureAssets.BoneArm` / `BoneArm3` (`Images/Arm_Bone`, `Arm_Bone_3`,
        // AssetInitializer.cs:934, :938).
        "Arm_Bone",
        "Arm_Bone_3",
        // `TextureAssets.Npc[119]` / `Npc[248]` (the NPC loop,
        // AssetInitializer.cs:430-433).
        "NPC_119",
        "NPC_248",
        // `TextureAssets.Extra[153]`, `Extra[261]`, `Extra[289]` (the ExtrasID
        // loop, AssetInitializer.cs:668-671).
        "Extra_153",
        "Extra_261",
        "Extra_289",
        // `TextureAssets.Extra[30]`: the Lunatic Cultist's oldPos trail / ring
        // (`Main.cs:25072-25141`).
        "Extra_30",
        // `TextureAssets.GlowMask[239]`: the Eternia Crystal's glow mask
        // (`Main.cs:24553-24563`); also in `GLOW_SHEET_NAMES` (atlas dedups).
        "Glow_239",
        // `TextureAssets.Logo2` (`Images/Logo2`, AssetInitializer.cs:788).
        "Logo2",
        // `TextureAssets.Logo5`/`Logo6` (`Images/Logo5`/`Logo6`): the 1/200
        // `boulderLogo` menu title (`Main.cs:49728-49731`).
        "Logo5",
        "Logo6",
        // `TextureAssets.Extra[89]` (`Images/Extra_89`) — the DD2 Wither
        // Beasts' (568/569) materialise circle (`Main.cs:23937`).
        "Extra_89",
        // `TextureAssets.GlowMask[224]` (`Images/Glow_224`) — the DD2 Wither
        // Beasts' (568/569) glow mask (`Main.cs:23911-23924`); also in
        // `GLOW_SHEET_NAMES`, the atlas dedups by first occurrence.
        "Glow_224",
        // `TextureAssets.Extra[40..45]` (`Images/Extra_40..45`) — the Flying
        // Dutchman's (491) flags/sails/rigging overlays (`Main.cs:25215-25248`,
        // audit 4 c19881/c19882).
        "Extra_40",
        "Extra_41",
        "Extra_42",
        "Extra_43",
        "Extra_44",
        "Extra_45",
        // `TextureAssets.Extra[212]`/`Extra[213]` and `TextureAssets.BackPack`
        // (`Images/BackPack_1..9`, `AssetInitializer.cs:719-721`): the
        // `DrawPlayer_08_Backpacks` full-set and secret backpacks
        // (`PlayerDrawLayers.cs:444-566`).
        "Extra_212",
        "Extra_213",
        "BackPack_1",
        "BackPack_2",
        "BackPack_3",
        "BackPack_4",
        "BackPack_5",
        "BackPack_6",
        "BackPack_7",
        "BackPack_8",
        "BackPack_9",
];



/// `PlayerDataInitializer.LoadVariant`'s own-file piece lists, by variant
/// (`Initializers/PlayerDataInitializer.cs:43-141`). A variant only ships the
/// pieces that differ from the variant it copies ([`PLAYER_VARIANT_PARENT`]);
/// the rest resolve through `CopyVariant` (`:35-41`). The C# then overwrites
/// nine of variants 10/11's parts with piece 2 (`:115-124`, `:131-140`); the
/// effective piece list below models that alias step for variant 10 by
/// listing those parts as owned — only `Player_10_2` is packed, and the alias
/// names resolve to its rect at lookup time
/// ([`PLAYER_DISPLAY_DOLL_ALIAS_PARTS`],
/// `ui::char_creation::player_part_sheet_name`) — and
/// variant 11 resolves the same parts through its parent 10 (`CopyVariant(11,
/// 10)`, `:129`), i.e. `Players[11, p] = Players[10, 2]` (`:132-140`), before
/// its own `LoadVariant(11, {3,5,7,9,10})` (`:130`).
pub(crate) const PLAYER_VARIANT_PIECES: [&[u8]; 12] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15], // 0 StarterMale (`:45-49`)
    &[4, 6, 8, 11, 12, 13],                               // 1 StickerMale (`:56`)
    &[4, 6, 8, 11, 12, 13],                               // 2 GangsterMale (`:62`)
    &[4, 6, 8, 11, 12, 13, 14],                           // 3 CoatMale (`:68`)
    &[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],               // 4 StarterFemale (`:80-84`)
    &[4, 6, 8, 11, 12, 13],                               // 5 StickerFemale (`:90`)
    &[4, 6, 8, 11, 12, 13],                               // 6 GangsterFemale (`:96`)
    &[4, 6, 8, 11, 12, 13, 14],                           // 7 CoatFemale (`:102`)
    &[4, 6, 8, 11, 12, 13, 14],                           // 8 DressMale (`:74`)
    &[4, 6, 8, 11, 12, 13],                               // 9 DressFemale (`:108`)
    // 10 DisplayDollMale: `LoadVariant`'s `{0,2,3,5,7,9,10}` (`:114`) plus the
    // alias parts `{1,4,6,8,11,12,13,15}` that `:115-124` rebinds to
    // `Players[10, 2]`.
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15],
    &[3, 5, 7, 9, 10], // 11 DisplayDollFemale (`:130`; the rest copy 10, `:129`)
];

/// Parts overwritten with `TextureAssets.Players[10, 2]` for the display-doll
/// variants (`Initializers/PlayerDataInitializer.cs:115-124` for variant 10
/// and `:132-140` for variant 11, which reads the same `Players[10, 2]`
/// asset). C# aliases the ONE asset across those slots; the atlas therefore
/// packs only `Player_10_2` ([2] is the target file itself) and the resolver
/// maps the other alias names to its rect
/// (`ui::char_creation::player_part_sheet_name`).
pub(crate) const PLAYER_DISPLAY_DOLL_ALIAS_PARTS: [u8; 9] = [1, 2, 4, 6, 8, 11, 12, 13, 15];

/// `PlayerDataInitializer.CopyVariant(to, from)`'s parent per variant
/// (`Initializers/PlayerDataInitializer.cs:55-129`). Variant 0 is the root and
/// owns every piece the character-creation screen reads.
pub(crate) const PLAYER_VARIANT_PARENT: [u8; 12] = [0, 0, 0, 0, 0, 4, 4, 4, 0, 4, 0, 10];

/// `TextureAssets.PlayerHair.Length` (`GameContent/TextureAssets.cs:588`):
/// 228 entries, index `i` = `Images/Player_Hair_{i+1}`
/// (`Initializers/AssetInitializer.cs:458-461`).
pub(crate) const PLAYER_HAIR_SHEETS: usize = 228;

/// The world-independent half of [`load_world_images`]: the backgrounds, the
/// player/NPC/armor/mount/projectile sheets, every item icon and the tile-side
/// overlays. Reused as-is across a world swap (the content dir is fixed for a
/// process, so the decoded pixels cannot go stale).
pub fn load_static_sheets(dir: &Path) -> Vec<AtlasImage> {
    let mut images = Vec::new();

    // Whole-image sheets used by the sky/background pass.
    for name in STATIC_SHEET_NAMES {
        match load_png(dir, name, SheetLayout::Raw) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing background texture {name}"),
        }
    }
    // K5-10 — the world-card icon cycling set (`AWorldListItem.GetIcons`). The
    // plain `UI/IconCrimson` already rides `STATIC_SHEET_NAMES`; the map dedups
    // by name, but skip the second decode anyway.
    for name in WORLD_ICON_SHEETS {
        if STATIC_SHEET_NAMES.contains(name) {
            continue;
        }
        match load_png(dir, name, SheetLayout::Raw) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing world icon texture {name}"),
        }
    }
    // `PlayerDataInitializer.Load` (`Initializers/PlayerDataInitializer.cs:10-25`):
    // every skin variant's own sheets. The C# requests them eagerly
    // (`AsyncLoad`, `:31`), and the character-creation Style tab draws each
    // `_validClothStyles` variant, so packing only `Player_0_*` left every
    // non-base style blank. A missing file is inherited through
    // `CopyVariant`; the draw resolves the source via
    // `ui::char_creation::player_texture_source`.
    for (variant, pieces) in PLAYER_VARIANT_PIECES.iter().enumerate() {
        for &part in pieces.iter() {
            let name = format!("Player_{variant}_{part}");
            // Variant 0's drawn pieces already ride `STATIC_SHEET_NAMES`; the
            // atlas dedups by name, so skip the duplicate decode.
            if STATIC_SHEET_NAMES.contains(&name.as_str()) {
                continue;
            }
            if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
                images.push(img);
            }
        }
    }
    // `LoadDisplayDollMale`/`LoadDisplayDollFemale`'s alias step
    // (`Initializers/PlayerDataInitializer.cs:115-124`, `:131-140`):
    // `TextureAssets.Players[10, p] = Players[10, 2]` (and `[11, p]` uses the
    // same `Players[10, 2]` asset). C# shares ONE `Asset<Texture2D>` across
    // those nine slots, so the atlas packs only the real file `Player_10_2`;
    // the alias names resolve to its rect at lookup time
    // (`ui::char_creation::player_part_sheet_name`, no pixel copies).
    // `TextureAssets.PlayerHair` (`GameContent/TextureAssets.cs:588`,
    // `Initializers/AssetInitializer.cs:458-461`): the 228 hairstyle strips,
    // file `index + 1`. The creation hair grid builds one
    // `UIHairStyleButton` per available style (`UICharacterCreation.cs:291-302`)
    // and each cell draws `TextureAssets.PlayerHair[HairStyleId]` through
    // `DrawPlayerHead` -> `DrawPlayer_07_JustHair`
    // (`DataStructures/PlayerDrawHeadLayers.cs:383-395`). The C# loads a hair
    // on first draw (`Main.LoadHair`, `Main.cs:60795`); the port's immutable
    // single-page atlas packs the whole set up front.
    for i in 1..PLAYER_HAIR_SHEETS {
        let name = format!("Player_Hair_{}", i + 1);
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // `TextureAssets.PlayerHairAlt` (`Images/Player_HairAlt_{i+1}`): the ALT
    // strips `DrawPlayer_21_Head` reads for ANY `hatHair` style (`:2162-
    // 2167`), plus the back-hair ALT arm (`:210-214`). The whole 228-style
    // set is packed (the C# loads it on first draw, `Main.LoadHair`).
    // `Player_HairAlt_1` is already in `STATIC_SHEET_NAMES` (the static set's
    // row above), so start at 1 like the Hair loop: a duplicate decode would be
    // dropped by `Atlas::build`'s first-occurrence dedup anyway.
    for i in 1..PLAYER_HAIR_SHEETS {
        let name = format!("Player_HairAlt_{}", i + 1);
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // `TextureAssets.Wings[id]` (`Images/Wings_{id}`, `Main.LoadWings`):
    // `ArmorIDs.Wing.Count = 52`, retail files 1..=51.
    for id in 1..crate::render::player_layers::WING_SHEETS {
        let name = format!("Wings_{id}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // The wing layer's `GlowMask` overlays (`Images/Glow_{id}`).
    // A09-0329 — skip sheets that STATIC_SHEET_NAMES or GLOW_SHEET_NAMES
    // already decode (`Glow_7` is in both the wing list and GLOW_SHEET_NAMES;
    // the atlas dedup otherwise only drops the duplicate after a second
    // XNB decode).
    for &id in crate::render::player_layers::WING_GLOW_IDS.iter() {
        let name = format!("Glow_{id}");
        if STATIC_SHEET_NAMES.contains(&name.as_str()) || GLOW_SHEET_NAMES.contains(&name.as_str()) {
            continue;
        }
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // The armor/accessory `GlowMask` overlays (`PlayerDrawSet.legsGlowMask`,
    // the ChickenBonesRobe coat glow, the held-item glows, the Shimmer Cloak).
    // A09-0329 — 22 of these ids also ride GLOW_SHEET_NAMES (they are looked up
    // by name in `Lookups::glow_sheets`), so skip them here and let the glow
    // loop below decode each sheet once.
    for &id in crate::render::player_layers::PLAYER_GLOW_IDS.iter() {
        let name = format!("Glow_{id}");
        if STATIC_SHEET_NAMES.contains(&name.as_str()) || GLOW_SHEET_NAMES.contains(&name.as_str()) {
            continue;
        }
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // `TextureAssets.Extra[73]`/`[278]` — the Moon Lord legs and the legs-60
    // second sprite (`PlayerDrawLayers.cs:1504`/`:1549`), plus the Floating
    // Tube `Extra[105]` and body-71 `Extra[277]`/`Extra[275]` companions
    // (`:1273`, `:1355`, `:3754`). `Extra[38]` is the Ghost Wings overlay
    // (`:719-722`) and `Flames[8]` (`Images/Flame_8`) the style-23 wing
    // overlay (`:1010-1017`).
    for name in [
        "Extra_73", "Extra_143", "Extra_141", "Extra_77", "Extra_90", "Extra_214", "Extra_284", "Extra_300",
        "Extra_276", "Extra_100", "JackHat", "Extra_278", "Extra_105", "Extra_277", "Extra_275",
        "Extra_38", "Flame_8", "Extra_64", "Extra_92", "Extra_174",
        // Style-22 Flame Wings trail's `Extra[171]` overlay
        // (`PlayerDrawLayers.cs:677/695`) and the style-44
        // `PlayerRainbowWings` overlay (`:1026-1034`). The `ItemFlame_1866`
        // trail sheet rides the `ItemFlame_<id>` enumeration below.
        "Extra_171",
    ] {
        if let Ok(img) = load_png(dir, name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // The armor texture arrays (`Initializers/AssetInitializer.cs:466-489`):
    // `TextureAssets.ArmorHead/ ArmorBodyComposite / ArmorLeg` are indexed by
    // the vanilla armor slot itself, and the file number equals the slot —
    // `Armor_Head_{slot}`, `Armor_Legs_{slot}` and the 1.4.4+ body composite
    // `Armor/Armor_{slot}` (the 9x4 torso + shoulders + arms grid,
    // `PlayerDrawSet.cs:2247`). The C# registers every slot `DoNotLoad` and
    // resolves on first draw (`Main.LoadArmor`, `Main.cs:60786-60840`); the
    // port's immutable atlas packs the whole family up front (the eager
    // superset precedent of the items/gore/portraits). Slot 0 has no retail
    // file — the Familiar set's slot-0 pieces inherit through the texture
    // array's null entry exactly like the C# `AssetRepository` miss. A missing
    // file (some cosmetic slots) simply leaves that slot's draw skipped.
    for slot in 1..crate::id_tables::ARMOR_HEAD_COUNT {
        let name = format!("Armor_Head_{slot}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    for slot in 1..crate::id_tables::ARMOR_LEGS_COUNT {
        let name = format!("Armor_Legs_{slot}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    for slot in 1..crate::id_tables::ARMOR_BODY_COUNT {
        let name = format!("Armor/Armor_{slot}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // `AssetInitializer.cs:470-477`: the legacy (non-composite) torso arrays
    // `TextureAssets.ArmorBody` / `FemaleBody` (`Images/Armor_Body_{n}` /
    // `Images/Female_Body_{n}`) — only the `UsesNewFramingCode`-false body
    // slots (107..=164) draw them (`PlayerDrawLayers.cs:1928-1946`). Retail
    // 1.4.6.2 ships no files for those slots, so the loads miss and the
    // slots stay the null asset (the same no-draw as the C#).
    for slot in 1..crate::id_tables::ARMOR_BODY_COUNT {
        if crate::id_tables::body_uses_new_framing(slot as i16) {
            continue;
        }
        for prefix in ["Armor_Body", "Female_Body"] {
            let name = format!("{prefix}_{slot}");
            if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
                images.push(img);
            }
        }
    }
    // W4-g58 retire: the chat-portrait sheets (`NPCID.Sets.NPCPortraits`,
    // `NPCID.cs:216-391`). The C# requests each lazily on first draw
    // (`BasicNPCPortrait.GetDrawData`, `NPCID.cs:77-80`); the port packs
    // the ported roster's stems + `_shimmer` twins + the Zoologist `b`
    // pair up front (the eager static-pack precedent, E-4b) — a missing
    // file just leaves that portrait undrawn (the texture null-gate,
    // `NPCID.cs:81-86`).
    for stem in crate::ui::chat_portrait_data::packed_sheet_names() {
        let name = format!("TownNPCs/Portraits/{stem}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    // The projectile sprites (`TextureAssets.Projectile[type]`, the
    // `"Images/Projectile_" + type` initializer): the `Main.DrawProj` frame
    // source. Packed for every kind `proj_data` carries — the extra decode is
    // ~180 small sheets and a missing file keeps the shuriken fallback.
    for kind in crate::projectile::spawnable_kinds() {
        let name = format!("Projectile_{kind}");
        match load_png(dir, &name, SheetLayout::Raw) {
            Ok(img) => images.push(img),
            Err(_) => { /* the shuriken fallback covers it */ }
        }
    }
    // S1-G-1 wave D: the void lens draws `TextureAssets.Projectile[734]`
    // (`VoidLensHelper.cs:79-80`) even though the projectile itself is
    // unspawnable — pack its sheet outside `spawnable_kinds`.
    if !crate::projectile::spawnable_kinds().contains(&734) {
        if let Ok(img) = load_png(dir, "Projectile_734", SheetLayout::Raw) {
            images.push(img);
        }
    }

    // Every item icon the content carries: `AssetInitializer.cs:418-429` fills
    // `TextureAssets.Item[i]` with `Images/Item_<i>` for the whole `ItemID`
    // range, so the loader enumerates the files instead of a hand-list — an id
    // whose file is absent simply never registers and its draw code falls
    // through the coin/wall/tile fallbacks (the `item.rs` drop draw). Sorted
    // ids keep the atlas layout reproducible: `Atlas::build`'s stable skyline
    // sort breaks size ties by input order. C5: decoded on Rayon's pool,
    // `par_iter().collect()` keeps iterator order.
    //
    // The `TextureCopyLoad` aliases (`ItemID.cs:1094`) are excluded here — the
    // C# `if/else` copies the source texture and never loads the alias's own
    // file (`AssetInitializer.cs:420-428`), even where one exists on disk; the
    // alias rects are added by `apply_texture_copy_load` in `Lookups::build`.
    let item_ids: Vec<u16> = enumerate_item_icon_ids(dir)
        .into_iter()
        .filter(|&id| texture_copy_load_source(id).is_none())
        .collect();
    let item_images: Vec<(u16, Result<AtlasImage>)> = item_ids
        .par_iter()
        .map(|&id| (id, load_png(dir, &format!("Item_{id}"), SheetLayout::Raw)))
        .collect();
    let mut failed_items = Vec::new();
    for (id, result) in item_images {
        match result {
            Ok(img) => images.push(img),
            Err(_) => failed_items.push(id),
        }
    }

    // W4-d122: the coin spin sheets (`TextureAssets.Coin[0..3]`,
    // `Images/Coin_0..3`, `AssetInitializer.cs:674`) — the savings draw's
    // `CoinSlot.DrawItemCoin` source (`CoinSlot.cs:254-258`), one 8-frame
    // vertical strip per denomination. They already ride
    // `STATIC_SHEET_NAMES` (the `Coin_0`..`Coin_3` rows, packed by the static
    // loop above), so there is no second decode here; a missing file falls
    // back to the static `Item_71..74` icon (`coin_anim_uv`).
    // The buff icons (`TextureAssets.Buff[type]`, `Images/Buff_<id>`): the
    // `Main.DrawBuffIcon` source (`Main.cs:43310`). Enumerated like the
    // items — a missing file just leaves that id's icon unpicked.
    let buff_ids = enumerate_buff_icon_ids(dir);
    let buff_images: Vec<(u16, Result<AtlasImage>)> = buff_ids
        .par_iter()
        .map(|&id| (id, load_png(dir, &format!("Buff_{id}"), SheetLayout::Raw)))
        .collect();
    for (id, result) in buff_images {
        if let Ok(img) = result {
            images.push(img);
        }
    }
    // The gore sheets (`TextureAssets.Gore[type]`, `Images/Gore_<id>`,
    // `AssetInitializer.cs:438-441`): the `Main.DrawGore` source
    // (`Main.cs:21873-21907`). The C# `LoadGore` requests them lazily
    // (`Main.cs:59100-59106`); the port packs the whole ~0.7 MB set up front
    // like the items — a missing file just leaves that type undrawn.
    let gore_ids = enumerate_gore_sheet_ids(dir);
    let gore_images: Vec<(u16, Result<AtlasImage>)> = gore_ids
        .par_iter()
        .map(|&id| (id, load_png(dir, &format!("Gore_{id}"), SheetLayout::Raw)))
        .collect();
    for (id, result) in gore_images {
        if let Ok(img) = result {
            images.push(img);
        }
    }
    // A09-0163 — the held-item flame overlays (`TextureAssets.ItemFlame`,
    // `Images/ItemFlame_<id>.xnb`, `AssetInitializer.cs:450-453`; C# loads them
    // lazily via `Main.LoadItemFlames`, `Main.cs:60770-60782`): the port packs
    // every shipped `ItemFlame_<id>` up front like the buff/gore sets, and
    // `entities::make_player_assets` indexes them into `PlayerAssets::item_flames`.
    // Includes `ItemFlame_1866`, whose style-22 wing trail also reads it.
    let item_flame_ids = enumerate_item_flame_ids(dir);
    let item_flame_images: Vec<(u16, Result<AtlasImage>)> = item_flame_ids
        .par_iter()
        .map(|&id| (id, load_png(dir, &format!("ItemFlame_{id}"), SheetLayout::Raw)))
        .collect();
    for (_id, result) in item_flame_images {
        if let Ok(img) = result {
            images.push(img);
        }
    }
    if !failed_items.is_empty() {
        log::warn!(
            "{} item icons failed to decode (first 10: {:?})",
            failed_items.len(),
            &failed_items[..failed_items.len().min(10)]
        );
    }

    // Tree canopies and branches are separate free-form textures (`Tree_Tops_*`,
    // `Tree_Branches_*`); the trunk itself lives in `Tiles_5.png`.
    for style in 0..32 {
        for prefix in ["Tree_Tops_", "Tree_Branches_"] {
            let name = format!("{prefix}{style}");
            if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
                images.push(img);
            }
        }
    }

    // Sky clouds (`Cloud_0`..`Cloud_41`), drawn as a parallax layer.
    for i in 0..42 {
        let name = format!("Cloud_{i}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }

    // Liquid surfaces: `Images/Misc/water_0..14` (water styles, lava, honey,
    // shimmer). 48x1360 each: 3 columns of 16 px and 17 animation blocks of 80 px.
    for i in 0..15 {
        let name = format!("water_{i}");
        if let Ok(img) = load_misc_png(dir, &name) {
            images.push(img);
        }
    }

    // `MoonlordDeathDrama`'s parts + blast (`MoonlordDeathDrama.cs:231-242`):
    // `Images/Misc/MoonExplosion/{Spine,Shoulder,Torso,Head,Explosion}`. The
    // list is the SAME const the `Lookups::moon_explosion` map indexes, so the
    // load loop and the reader cannot drift apart.
    for name in MOON_EXPLOSION_SHEETS {
        let short = name
            .strip_prefix("Misc/MoonExplosion/")
            .expect("MOON_EXPLOSION_SHEETS carries the Misc/ prefix");
        match load_misc_png(dir, &format!("MoonExplosion/{short}")) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing {name}"),
        }
    }

    // W4-d70: the lens-flare elements (`NextHorizonRenderer.LoadTextures`,
    // `NextHorizonRenderer.cs:36-66`): `Images/Misc/Sunflare/Lens/{PointBlurry,
    // PointSharp,Flare1,Flare2}` — the bokeh/spectra/point sheets the sunrise
    // and sunset flare chains draw. The gradient/dither/flare1/flare2 sheets
    // the same loader requests feed the horizon gradient (unported), so only
    // the four Lens elements are packed here.
    for name in SUNFLARE_LENS_SHEETS {
        let short = name
            .strip_prefix("Misc/Sunflare/Lens/")
            .expect("SUNFLARE_LENS_SHEETS carries the Misc/ prefix");
        match load_misc_png(dir, &format!("Sunflare/Lens/{short}")) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing {name}"),
        }
    }

    // `DrawTile_LiquidBehindTile`: `Liquid_*` is the 16 px partial strip and
    // `LiquidSlope_*` the four diagonal masks drawn behind blocks that stand in
    // liquid.
    for i in 0..15 {
        for prefix in ["Liquid_", "LiquidSlope_"] {
            let name = format!("{prefix}{i}");
            if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
                images.push(img);
            }
        }
    }

    // `WaterfallManager.waterfallTexture[0..27]`: the common sheet is 512x40
    // (sixteen 32x40 frames), the rain/dust variants are 144x18 (eight 18x18
    // frames) and the shimmer/disco companion sheets are 512x124.
    for i in 0..tr_core::waterfall::MAX_TYPES {
        let name = format!("Waterfall_{i}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }

    // `TextureAssets.Flames` (`AssetInitializer.cs:687-690`): the tile-flame
    // overlays `DrawSingleTile_Flames` draws over torches and furniture.
    for i in 0..18u16 {
        let name = format!("Flame_{i}");
        match load_png(dir, &name, SheetLayout::Raw) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing flame sheet {name}"),
        }
    }

    // `DrawWires`'s overlays (`Main.cs:58218+`): `TextureAssets.WireNew` is
    // the four-colour wire sheet (16 px mask columns × the 18 px colour rows)
    // and `TextureAssets.Actuator` the actuator plate drawn on every
    // actuator-carrying tile.
    // `TextureAssets.TileCrack` (`Images/TileCracks`, the mining-progress
    // crack overlay — `Main.DrawTileCracks`, `Main.cs:61533-61626`,
    // S1-G-1 wave C): the 16 px crack cells on the 18 px grid.
    // `TextureAssets.Wire` (`Images/Wires`, `AssetInitializer.cs:703`) is the
    // item-icon TrapSigned badge sheet (`UI/ItemSlot.cs:2945`), distinct from
    // the world-overlay `WireNew` above.
    for name in ["Wires", "WiresNew", "Actuator", "TileCracks"] {
        if let Ok(img) = load_png(dir, name, SheetLayout::Raw) {
            images.push(img);
        }
    }

    // S1-W4-g81 residuals: the wiring-UI sheets. `TextureAssets.WireUi[0..12]`
    // loads as `Images/UI/Wires_<i>` (`AssetInitializer.cs:604-607`) — the
    // multicolor wrench's radial petals (`WiresUI.WiresRadial`,
    // `WiresUI.cs:266-281`/`:438-453`) and the kite ghost's actuator stamp
    // (`WireUi[11]`, `Main.cs:31665+`); `TextureAssets.BuilderAcc` is
    // `Images/UI/BuilderIcons` (`:608`) — the cursor-area channel badges
    // (`WiresUI.cs:531-535`) and the builder-toggle column
    // (`Main.DrawBuilderAccToggles`, `Main.cs:47384`).
    for i in 0..12u16 {
        let name = format!("UI/Wires_{i}");
        if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
            images.push(img);
        }
    }
    if let Ok(img) = load_png(dir, "UI/BuilderIcons", SheetLayout::Raw) {
        images.push(img);
    }
    // `TextureAssets.SmartCursorArrow` (`AssetInitializer.cs:557`, `Images/
    // UI/SmartCursorArrow`): the locked-direction smart-cursor arrow sheet
    // (`Main.cs:47889-47895`, `Frame(8, 1, num2)` — eight 16-px frames).
    if let Ok(img) = load_png(dir, "UI/SmartCursorArrow", SheetLayout::Raw) {
        images.push(img);
    }
    // `TextureAssets.HighlightMask[type]` (`AssetInitializer.cs:661-667`):
    // the smart-cursor selection-outline sheets, one per `HasOutlines` id
    // (`TileID.cs:551`, 95 ids), loaded from `Images/Misc/TileOutlines/
    // Tiles_<id>` — W4-g86 seam 2, the atlas feed of
    // `render/tile_outlines.rs`. The C# loads exactly the set members; the
    // two extra files in the dir (Tiles_14/Tiles_469) are NOT in the set
    // and stay unpacked. A missing file leaves that id's outline undrawn
    // (the `r.uv` None arm), the item-icon convention.
    for kind in 0..tr_core::tiledata::TILE_COUNT as u16 {
        if tr_core::tiledata::SET_HAS_OUTLINES.has(kind) {
            let name = format!("Misc/TileOutlines/Tiles_{kind}");
            if let Ok(img) = load_png(dir, &name, SheetLayout::Raw) {
                images.push(img);
            }
        }
    }

    // The tile-side glow sheets of `DrawSingleTile_Flames`
    // (`TileDrawing.cs:2684-2825`, `:3463-3491`): `TextureAssets.GlowMask`
    // loads as `Images/Glow_{id}` (`AssetInitializer.cs:657-660`) and the
    // named single sheets keep their own names. A09-0329 — names that already
    // rode STATIC_SHEET_NAMES (25 rows: Glow_132/143/149/162/224/239, the
    // Chain4/5/10/11/14/24/25 chain rows, Extra_76/129/157/158/159/160/177/186,
    // Eye_Laser, Probe, PumpkingCloak, PumpkingFace) are still listed in
    // GLOW_SHEET_NAMES so `Lookups::glow_sheets` resolves them by name, but
    // are not decoded a second time here (atlas dedup only runs after decode).
    for name in GLOW_SHEET_NAMES {
        if STATIC_SHEET_NAMES.contains(name) {
            continue;
        }
        match load_png(dir, name, SheetLayout::Raw) {
            Ok(img) => images.push(img),
            Err(_) => log::warn!("missing glow sheet {name}"),
        }
    }

    images
}

/// `Content` directory bundled with the project (the retail `.xnb` files copied into
/// `assets/Content`), set once at startup by `main`. The game reads them at runtime with
/// the original XNB readers; there is no pre-extracted fallback.
///
/// The root is the ONLY global: `Images` is derived from the `dir` each caller
/// passes to `load_png`/`load_static_sheets`, so two concurrent
/// `set_content_dir` callers cannot interleave into a mixed content/images pair
/// and no per-sheet `Images/` stat is needed (a19-assets-budget-load-9/-12).
pub fn set_content_dir(dir: PathBuf) {
    let _ = CONTENT_DIR.set(dir);
}

static CONTENT_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The bundled `Content` directory, if it was found at startup.
pub fn content_dir() -> Option<&'static Path> {
    CONTENT_DIR.get().map(|p| p.as_path())
}

/// Decodes one sheet straight from the game's `.xnb` (the original pipeline).
///
/// `images_dir` is the SAME path the callers enumerate for the id lists, so the
/// listing and the pixels share one source of truth — no process-global fallback
/// that could silently read a different pack (a19-assets-enum-5 / -budget-load-8).
fn load_sheet(images_dir: &Path, name: &str, layout: SheetLayout) -> Result<AtlasImage> {
    let path = images_dir.join(format!("{name}.xnb"));
    let img =
        tr_content::load_texture(&path).with_context(|| format!("decoding {}", path.display()))?;
    Ok(AtlasImage {
        name: name.to_string(),
        width: img.width,
        height: img.height,
        rgba: img.pixels,
        layout,
    })
}

pub fn load_png(dir: &Path, name: &str, layout: SheetLayout) -> Result<AtlasImage> {
    load_sheet(dir, name, layout)
}

fn load_misc_png(dir: &Path, name: &str) -> Result<AtlasImage> {
    load_sheet(dir, &format!("Misc/{name}"), SheetLayout::Raw)
}

/// One glyph of a ReLogic `DynamicSpriteFont`, in screen pixels.
#[derive(Clone, Copy, Debug)]
pub struct FontGlyph {
    /// uv inside the font array layer: the glyph's source rect mapped
    /// edge-to-edge (page origin + src / 8192), like XNA — A07-0135 removed
    /// the former half-texel inset.
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
    /// `SpriteCharacterData.Padding`: the full `Rectangle` (x, y, width,
    /// height) in screen pixels — [0..2] is the draw offset inside the line
    /// box, `pad[3]` the `Padding.Height` floor `MeasureString` takes
    /// (`DynamicSpriteFont.cs:311`, `zero.Y = Math.Max(zero.Y, Padding.Height)`).
    pub pad: [f32; 4],
    /// `Kerning`: (left bearing, advance - z, z).
    pub kerning: [f32; 3],
    /// 1-based layer into the font texture array (`FontAtlas::rects`); the
    /// instance field feeds the shader's texture selector.
    pub layer: u32,
}

/// A decoded `DynamicSpriteFont` bound to the font texture array
/// (`DynamicSpriteFont.DrawString` walks these metrics exactly).
#[derive(Clone, Debug, Default)]
pub struct UiFont {
    pub glyphs: HashMap<char, FontGlyph>,
    pub line_spacing: f32,
    pub spacing: f32,
    pub fallback: char,
}

impl UiFont {
    pub fn glyph(&self, c: char) -> Option<&FontGlyph> {
        self.glyphs
            .get(&c)
            .or_else(|| self.glyphs.get(&self.fallback))
    }
}

/// The decoded retail fonts (`AssetInitializer.cs:112-116` requests the same
/// five) plus the packed BC2 page array they upload into. `atlas` is `None`
/// only when every font failed to decode (PNG-only fallback).
pub struct LoadedFonts {
    pub atlas: Option<tr_render::FontAtlas>,
    /// `Fonts/Mouse_Text` for UI labels and item names (`FontAssets.MouseText`).
    pub ui: Option<UiFont>,
    /// `Fonts/Item_Stack` for stack counts and slot numbers (`FontAssets.ItemStack`).
    pub item: Option<UiFont>,
    /// `Fonts/Death_Text`: the menu items (`FontAssets.DeathText`).
    pub death: Option<UiFont>,
    /// `Fonts/Combat_Text`/`Combat_Crit`: damage numbers (`FontAssets.CombatText`).
    pub combat_text: Option<UiFont>,
    pub combat_crit: Option<UiFont>,
}

impl LoadedFonts {
    /// The glyph tables alone, without the BC2 page array — cheap to clone
    /// relative to a decode (the world swap re-derives `Lookups` from these on
    /// every load, and re-decoding ~38 636 glyphs costs ~1–2 s).
    pub fn tables(&self) -> FontTables {
        FontTables {
            ui: self.ui.clone(),
            item: self.item.clone(),
            death: self.death.clone(),
            combat_text: self.combat_text.clone(),
            combat_crit: self.combat_crit.clone(),
        }
    }
}

/// The world-independent glyph tables [`LoadedFonts`] carries, cached on the App
/// so a world swap does not re-decode the five retail fonts (the other ~1–2 s of
/// a load, measured with the retail content).
#[derive(Clone, Default)]
pub struct FontTables {
    pub ui: Option<UiFont>,
    pub item: Option<UiFont>,
    pub death: Option<UiFont>,
    pub combat_text: Option<UiFont>,
    pub combat_crit: Option<UiFont>,
}

/// The font array's layer edge (`font_atlas::FontAtlas`'s `LAYER_SIZE`).
const FONT_LAYER_SIZE: f32 = 8192.0;

/// Decodes the five retail fonts and packs their pages into the BC2 font
/// texture array. Every 1.4.5.8 font ships ~160 pages / 38 636 glyphs (Latin,
/// Cyrillic, Greek, CJK, Kana, full Hangul), so this is where the localized
/// strings become renderable text.
pub fn load_fonts() -> LoadedFonts {
    let names = [
        "Mouse_Text",
        "Item_Stack",
        "Death_Text",
        "Combat_Text",
        "Combat_Crit",
    ];
    let Some(fonts_dir) = content_dir().map(|p| p.join("Fonts")) else {
        log::warn!("no Content/Fonts directory; text falls back to the bitmap font");
        return LoadedFonts {
            atlas: None,
            ui: None,
            item: None,
            death: None,
            combat_text: None,
            combat_crit: None,
        };
    };

    // One slot per name (the C# keeps five independent `FontAssets` slots —
    // `AssetInitializer.cs:112-116`), so a failed decode leaves that slot empty
    // instead of shifting every later font up by one.
    let mut decoded: Vec<Option<tr_content::DynamicSpriteFont>> =
        Vec::with_capacity(names.len());
    for name in names {
        let path = fonts_dir.join(format!("{name}.xnb"));
        match tr_content::load_font(&path) {
            Ok(font) => {
                log::info!(
                    "font {name}: {} pages, {} glyphs, line spacing {}",
                    font.pages.len(),
                    font.pages.iter().map(|p| p.glyphs.len()).sum::<usize>(),
                    font.line_spacing
                );
                decoded.push(Some(font));
            }
            Err(e) => {
                log::warn!("font {name}: {e:#}");
                decoded.push(None);
            }
        }
    }
    if decoded.iter().all(Option::is_none) {
        return LoadedFonts {
            atlas: None,
            ui: None,
            item: None,
            death: None,
            combat_text: None,
            combat_crit: None,
        };
    }

    // Concatenate the pages in the font order above (`FontAtlas::build`
    // sorts for packing but returns rects in input order), then bind each
    // font's glyphs to its pages' rects.
    let mut pages = Vec::new();
    for font in decoded.iter_mut().flatten() {
        for pg in &mut font.pages {
            pages.push(tr_render::FontPageData {
                width: pg.width,
                height: pg.height,
                // a19-assets-fonts-tex-20 — MOVE the compressed page instead of
                // cloning it: `decoded` is a local and `build_ui_font` only reads
                // the glyph metrics, so the ~110 MB of BC2 payloads need not be
                // duplicated while the atlas is being built.
                blocks: std::mem::take(&mut pg.mip0),
            });
        }
    }
    let font_atlas = tr_render::FontAtlas::build(pages);
    let mut rect_cursor = 0usize;
    let mut slots: [Option<UiFont>; 5] = [None, None, None, None, None];
    for (i, font) in decoded.iter().enumerate() {
        let Some(font) = font else { continue };
        slots[i] = build_ui_font(&font_atlas, font, rect_cursor);
        rect_cursor += font.pages.len();
    }
    let [ui, item, death, combat_text, combat_crit] = slots;
    LoadedFonts {
        // No packed layer (every page skipped) means there is no texture array
        // to upload: treat it as "no atlas" so a 0-layer wgpu texture is never
        // created.
        atlas: (!font_atlas.layers.is_empty()).then_some(font_atlas),
        ui,
        item,
        death,
        combat_text,
        combat_crit,
    }
}

/// Binds a decoded font to the font array page rects: every glyph's uv comes
/// from its page's `PageRect` (`rect_cursor` = the font's first page index in
/// the concatenated page list).
pub fn build_ui_font(
    font_atlas: &tr_render::FontAtlas,
    font: &tr_content::DynamicSpriteFont,
    rect_cursor: usize,
) -> Option<UiFont> {
    let mut out = UiFont {
        line_spacing: font.line_spacing as f32,
        spacing: font.spacing,
        fallback: font.default_char,
        glyphs: HashMap::new(),
    };
    for (page, pg) in font.pages.iter().enumerate() {
        let rect = *font_atlas.rects.get(rect_cursor + page)?;
        // `layer == 0` is the skipped-page placeholder (no array layer): leave
        // the page's glyphs unbound instead of sampling array layer 0 at the
        // raw page offset.
        if rect.layer == 0 {
            continue;
        }
        for g in &pg.glyphs {
            let [sx, sy, w, h] = g.src;
            let u0 = rect.uv[0] + sx as f32 / FONT_LAYER_SIZE;
            let v0 = rect.uv[1] + sy as f32 / FONT_LAYER_SIZE;
            // A07-0135: edge-to-edge source rect, like XNA's SpriteBatch glyph
            // quads — no half-texel inset (it compressed the glyph's UV span).
            out.glyphs.insert(
                g.ch,
                FontGlyph {
                    uv: [
                        u0,
                        v0,
                        u0 + w as f32 / FONT_LAYER_SIZE,
                        v0 + h as f32 / FONT_LAYER_SIZE,
                    ],
                    w: w as f32,
                    h: h as f32,
                    pad: [
                        g.pad[0] as f32,
                        g.pad[1] as f32,
                        g.pad[2] as f32,
                        g.pad[3] as f32,
                    ],
                    kerning: g.kerning,
                    layer: rect.layer,
                },
            );
        }
    }
    // A09-0390: a font whose pages were all skipped by `FontAtlas` (non-BC2
    // surfaces such as Color/Dxt1) has no drawable glyph. Report the slot as
    // missing so callers fall back to the bitmap font instead of drawing
    // nothing (`DynamicSpriteFontReader` reads any XNA surface in C#).
    (!out.glyphs.is_empty()).then_some(out)
}

/// One resolved frame: atlas UV plus whether it fully covers its 16x16 cell.
#[derive(Clone, Copy, Debug)]
pub struct FrameTex {
    pub uv: [f32; 4],
    pub opaque: bool,
}

/// The named sheets looked up by texture name: the `DrawSingleTile_Flames`
/// branches (`TextureAssets.GlowMask[id]`, `AssetInitializer.cs:657-660`)
/// plus the Acorn Slingshot's `Extra_285` held sprite (ExtrasID loop,
/// `AssetInitializer.cs:668-671`).
const GLOW_SHEET_NAMES: &[&str] = &[
    // `TextureAssets.Extra[285]` — the Acorn Slingshot's held sprite
    // (`PlayerDrawLayers.cs:3072-3076`), resolved through the keyed
    // `glow_sheets` map by `Lookups::glow_frame_uv`.
    "Extra_285",
    // fix7 C0930 — SolarCorite 418 rings (`TextureAssets.Extra[55]`).
    "Extra_55",
    // `TextureAssets.GlowMask` ids the flame/glow branches use
    // (`TileDrawing.cs:2686-2825`, `:3463-3491`).
    "Glow_131",
    "Glow_291",
    "Glow_293",
    // W4-g84 follow-up: the 592 suspended brazier's glowmask
    // (`TileDrawing.cs:9437`, `TextureAssets.GlowMask[294]`).
    "Glow_294",
    "Glow_295",
    "Glow_296",
    "Glow_297",
    "Glow_298",
    "Glow_299",
    "Glow_300",
    "Glow_325",
    // The shimmer-vine glowmask (`GetTileDrawData` case 638,
    // `TileDrawing.cs:6080-6084`) — the vine strip pass draws it over the
    // segment (`DrawVineStrip`, `:9125-9128`, S1-G-1).
    "Glow_327",
    "Glow_334",
    "Glow_335",
    // The animated 347 wall's glitter overlay (`WallDrawing.cs:150-154`,
    // `TextureAssets.GlowMask[361]`).
    "Glow_361",
    // The ash-tree (634) nature glowmask pair (`TileDrawing.cs:8150-8153`,
    // `:8198-8201`, `:8246-8249`, `GlowMask[316]/[317]`).
    "Glow_316",
    "Glow_317",
    // W4-g35 entity glow consumers: the NPC `Main.DrawNPC` arms
    // (`npc_glow.rs` census, `Main.cs:23406-26297`), the projectile
    // `proj.glowMask` overlay (`Main.cs:34855-34942`, the
    // `set_defaults_glow_mask` slice) and the item-slot glow
    // (`ItemSlot.cs:2891-2929` + the world drop `Main.cs:38740-38775`,
    // the `itemdata.rs` glow_mask column). The pillar ghosts' 132/143/
    // 149/162 already ride STATIC_SHEET_NAMES; the flame set above and
    // f15's TILE-DRAW-2 45 stay disjoint from this list.
    "Glow_2",   // VortexChainsaw 427 (Projectile.cs:5019-5024)
    "Glow_3",   // VortexDrill 428 (:4995)
    "Glow_5",   // VortexPickaxe item 2776
    "Glow_7",   // NebulaChainsaw 429 (:5002)
    "Glow_8",   // NebulaDrill 430 (:5009)
    "Glow_10",  // NebulaPickaxe item 2781
    "Glow_11",  // MartianOfficer 383 (Main.cs:25772)
    "Glow_24",  // BrainScrambler 381 rider frame (Main.cs:26442 — the Extra[0] twin, A02-0072)
    "Extra_0",  // BrainScrambler 381 rider frame sheet (Main.cs:26441, A02-0072)
    "Glow_20",  // VortexChainsaw item 2773 (Item.cs:26504)
    "Glow_21",  // VortexDrill item 2774
    "Glow_22",  // VortexHamaxe item 2778 (:26574)
    "Glow_23",  // NebulaDrill item 2779
    "Glow_26",  // VortexHelmet item 2757
    "Glow_27",  // VortexBreastplate item 2758
    "Glow_28",  // NebulaHelmet item 2760
    "Glow_29",  // NebulaBreastplate item 2761
    "Glow_30",  // NebulaLeggings item 2762
    "Glow_31",  // MartianEngineer 386 (Main.cs:25959)
    "Glow_32",  // MartianTurret 387 (:25971)
    "Glow_33",  // MartianDrone 388 (:25975)
    "Glow_34",  // GigaZapper 389 (:25979)
    "Glow_35",  // A09-0164 — LaserMachinegun 439 doll preview overlay (Main.cs:32956-32959)
    "Glow_36",  // ElectrosphereLauncher item 2796
    "Glow_38",  // Xenopopper item 2797
    "Glow_39",  // LaserDrill item 2798
    "Glow_45",  // MartianUniformTorso item 2807
    "Glow_46",  // MartianUniformHelmet item 2806
    "Glow_47",  // LaserMachinegun item 2795
    "Glow_48",  // MartianSaucer 392 (Main.cs:24601)
    "Glow_49",  // MartianSaucerCore 395 (:24605)
    "Glow_50",  // MartianSaucerCannon 394 (:24609)
    "Glow_93",  // MartianConduitPlating item 2860
    "Glow_98",  // MartianHairDye item 2863
    "Glow_99",  // MartianArmorDye item 2864
    "Glow_100", // MartianProbe 399 body (Main.cs:25103)
    "Glow_101", // MartianProbe 399 Extra[20] twin (:25678, A02-0071)
    "Extra_20", // MartianProbe 399 status indicator sheet (:25673, A02-0071)
    "Glow_102", // ChargedBlasterCannon item 2882
    "Glow_103", // ChlorophyteDye item 2883
    "Glow_104", // PixieDye item 2879
    "Glow_105", // WispDye item 2878
    "Glow_106", // InfernalWispDye item 2885
    "Glow_107", // UnicornWispDye item 2884
    "Glow_129", // LavaLamp item 3253
    "Glow_133", // StardustWormHead 402 trail (Main.cs:24306, parity pick)
    "Glow_134", // StardustWormHead 402 trail alternate
    "Glow_135", // StardustWormHead 402 head (:24312)
    "Glow_136", // StardustSoldier 411 (Main.cs:26109)
    "Glow_137", // StardustSpiderSmall 410 (:26115)
    "Glow_138", // StardustSpiderBig 409 (:26112)
    "Glow_139", // StardustJellyfishBig 407 (:26118)
    "Glow_141", // StardustCellBig 405 (:26121)
    "Glow_142", // StardustCellSmall 406 (:26124)
    "Glow_144", // NebulaSoldier 424 (:26127)
    "Glow_145", // NebulaBeast 423 (:26130)
    "Glow_146", // NebulaHeadcrab 421 (:25381/:26133)
    "Glow_147", // NebulaBrain 420 (:26136)
    "Glow_150", // VortexRifleman 425 (:26141)
    "Glow_151", // VortexSoldier 429 (:26148)
    "Glow_152", // VortexHornet 427 (:23409)
    "Glow_153", // VortexHornetQueen 426 (:23412)
    "Glow_154", // SolarSolenian 419 (:25152/:26193)
    "Glow_155", // SolarDrakomire 415 (:26184)
    "Glow_156", // SolarDrakomireRider 416 (:25638)
    "Glow_157", // SolarCrawltipedeHead 412 (:26176, 157+type-412)
    "Glow_158", // SolarCrawltipedeBody 413
    "Glow_159", // SolarCrawltipedeTail 414
    "Glow_160", // SolarSroller 417 (:26213)
    "Glow_161", // SolarCorite 418 (:26152)
    "Glow_163", // SolarSpearman 518 (:26234)
    "Glow_164", // MartianWalker 520 body (:26523)
    "Glow_165", // MartianWalker 520 cannon (:26542)
    "Extra_56", // MartianWalker 520 cannon (:26541)
    "Extra_78", // DrawElderEye (:22731; DD2LanePortal 549 :24650)
    "Glow_172", // DesertDjinn 533 (:26275)
    "Glow_175", // StardustChainsaw item 3463 (Item.cs:31064)
    "Glow_176", // StardustDrill item 3464
    "Glow_178", // StardustPickaxe item 3466
    "Glow_179", // StardustChainsaw 610 (Projectile.cs:5028)
    "Glow_180", // StardustDrill 609 (:5035)
    "Glow_191", // VortexBeater item 3475
    "Glow_192", // A09-0164 — VortexBeater 615 doll preview overlay (Main.cs:32967-32970)
    "Glow_194", // NebulaArcanum item 3476
    "Glow_196", // LunarHamaxeVortex item 3523
    "Glow_197", // LunarHamaxeNebula item 3524
    "Glow_198", // LunarHamaxeStardust item 3525
    "Glow_200", // Phantasm item 3540
    "Glow_207", // NebulaBlaze item 3542
    "Glow_216", // SandElemental 541 (Main.cs:23425, ring + centre)
    "Glow_218", // SpiritFlame item 3779
    "Glow_224", // DD2WitherBeast 568/569 (Main.cs:23452, gate localAI[3]>=60)
    "Glow_225", // DD2DarkMage 564/565 (Main.cs:23941, gate Opacity>0)
    "Glow_226", // DD2Betsy 551 (Main.cs:23596)
    "Glow_227", // DD2SquireBetsySword item 3827
    "Glow_233", // MonkStaffT3 item 3858 (the :2913 3-row rect)
    "Glow_234", // DD2BetsyBow item 3859
    "Glow_238", // ApprenticeStaffT3 item 3870
    "Glow_239", // DD2EterniaCrystal 548 (Main.cs:24039, gate alpha<255)
    "Glow_244", // DefendersForge item 3813
    "Glow_253", // Everscream 344 (Main.cs:26243)
    "Glow_254", // SantaNK1 346 (:26250)
    "Glow_255", // HeadlessHorseman 315 (:26260)
    // Audit 4 p01665 — the remaining NPC_GLOW_RECORDS body overlays the generic
    // pass draws (`npc_glow.rs` `body_glow_plan`): the Truffle/Cyborg town
    // variants 166/167/350/351/352, the gem critter masks 286/287, the
    // Lavafly/HellButterfly 290/288, the CultistTablet/ShadowFlameApparition
    // 109/108/110 and the desert ghouls 169/170/171 (`Main.cs:25511-26892`).
    "Glow_166",
    "Glow_167",
    "Glow_350",
    "Glow_351",
    "Glow_352",
    "Glow_286",
    "Glow_287",
    "Glow_288",
    "Glow_290",
    "Glow_108",
    "Glow_109",
    "Glow_110",
    "Glow_169",
    "Glow_170",
    "Glow_171",
    "Glow_257", // JackOLantern projectile 312 (`Projectile.cs:4089` glowMask 257, `:4055`)
    "Glow_318", // glow bobber 987 (Projectile.cs:9432) + item 5140
    "Glow_319", // 988 / 5141
    "Glow_320", // 989 / 5142
    "Glow_321", // 990 / 5143
    "Glow_322", // 991 / 5144
    "Glow_323", // 992 / 5145
    "Glow_324", // 993 / 5146
    "Glow_328", // LightsBane item 46
    "Glow_355", // DeadCellsFlint item 5462
    "Glow_360", // FireImp 24 (Main.cs:25563)
    "Glow_372", // RainbowPhaseblade 1101 (Projectile.cs:10019) + item 5670
    "Glow_373", // RainbowPhasesaber 1102 (:10035) + item 5671
    "Glow_374", // TrueCopperShortsword item 5669
    "Glow_379", // PalworldTrustyCattiva item 6148
    "Glow_380", // PalworldTrustyFoxsparks item 6149
    "Glow_381", // PalworldTrustyChillet item 6150
    "Glow_382", // PalworldTrustyChilletIgnis item 6151
    "Glow_383", // PalworldTrustyDigtoise item 6174
    // TILE-DRAW-2 glow bind (W4-f15): every `TextureAssets.GlowMask` id the
    // SECOND `GetTileDrawData` switch picks (`TileDrawing.cs:6049-6507`,
    // `drawdata_cases_a::glow_switch`), consumed by `render/tile_glow.rs`.
    "Glow_51",
    "Glow_52",
    "Glow_53",
    "Glow_54",
    "Glow_55",
    "Glow_56",
    "Glow_57",
    "Glow_58",
    "Glow_59",
    "Glow_60",
    "Glow_61",
    "Glow_62",
    "Glow_63",
    "Glow_64",
    "Glow_65",
    "Glow_66",
    "Glow_67",
    "Glow_68",
    "Glow_69",
    "Glow_88",
    "Glow_112",
    "Glow_113",
    "Glow_114",
    "Glow_115",
    "Glow_116",
    "Glow_117",
    "Glow_118",
    "Glow_119",
    "Glow_120",
    "Glow_121",
    "Glow_122",
    "Glow_123",
    "Glow_124",
    "Glow_125",
    "Glow_127",
    "Glow_202",
    "Glow_243",
    "Glow_267",
    "Glow_268",
    "Glow_269",
    "Glow_270",
    "Glow_289",
    "Glow_315",
    "Glow_329",
    "Glow_330",
    // J1-2: the `Main.tileGlowMask` draw block's sheets (`TileDrawing.cs:
    // 1178-1340`). Every id the 37-row table (`tr_core::glowmask`) can pick
    // is loaded here; before this block the whole draw arm had no sheet bound.
    "Glow_94",  // 350 MartianConduitPlating
    "Glow_111", // 370 MeteoriteBrick
    "Glow_126", // 381 LavaMoss
    "Glow_130", // 390 LavaLamp
    "Glow_201",     // 410 LunarMonolith
    // 429/445 (masks 214) swap `drawTexture` back to the painted TILE sheet
    // (`TileDrawing.cs:1253-1257`), so `Glow_214` is never sampled.
    "Glow_215",     // 209 Cannon portal
    "Glow_258", // 517 LavaMossBrick
    "Glow_336", // 687 LavaMossBlock
    "Glow_259", // 534 KryptonMoss
    "Glow_260", // 535 KryptonMossBrick
    "Glow_338", // 689 KryptonMossBlock
    "Glow_261", // 536 XenonMoss
    "Glow_262", // 537 XenonMossBrick
    "Glow_339", // 690 XenonMossBlock
    "Glow_263", // 539 ArgonMoss
    "Glow_264", // 540 ArgonMossBrick
    "Glow_337", // 688 ArgonMossBlock
    "Glow_311", // 625 VioletMoss
    "Glow_312", // 626 VioletMossBrick
    "Glow_340", // 691 VioletMossBlock
    "Glow_313", // 627 RainbowMoss (disco)
    "Glow_314", // 628 RainbowMossBrick (disco)
    "Glow_341", // 692 RainbowMossBlock (disco)
    "Glow_326", // 633 AshGrass
    "Glow_348", // 659 ShimmerBlock
    "Glow_349", // 667 ShimmerBrick
    "Glow_359", // 708 Shimmerfall
    "Glow_353", // 699 DeadCellsPotionStation
    "Glow_362", // 717 LavaCloud
    "Glow_265", // 509 VoidMonolith
    "Glow_333", // 658 ShimmerMonolith
    "Glow_368", // 720 CRTMonolith
    "Glow_369", // 721 RetroMonolith
    "Glow_371", // 725 NoirMonolith
    // The named single-sheet textures.
    // Audit 4 c19915 — `TextureAssets.Firefly`/`Lightningbug` (`Images/
    // Firefly.xnb`/`LightningBug.xnb`): the Firefly (355) / Lightning Bug
    // (358) glow twin drawn after the body (`Main.cs:26282-26289`).
    "Firefly",
    "LightningBug",
    "GlowSnail",
    "FireflyJar",
    "LightningBugJar",
    "XmasLight",
    "Timer",
    "SunAltar",
    "jellyfishBowl1",
    "jellyfishBowl2",
    "jellyfishBowl3",
    // `TextureAssets.CageTop[style]` — the critter-cage caps the cage-lid arm
    // draws (`TileDrawing.cs:1667-1672`, `LookupCageTopDrawTexture :1494-1505`,
    // `render/tiles.rs`'s `glow_uv("CageTop_<style>")`). The C# array is five
    // entries (`TextureAssets.cs:434`, `AssetInitializer.cs:821-824`) and the
    // `CritterCageLidStyle` table only holds 0..4.
    "CageTop_0",
    "CageTop_1",
    "CageTop_2",
    "CageTop_3",
    "CageTop_4",
    // A08-0095/A08-0096/A08-0097/A08-0099 — the bestiary icon's dedicated
    // DrawNPCDirect arms read these Extra sheets through Lookups::glow_sheets:
    // Tumbleweed 546 Extra[76] and Blood Nautilus 618 Extra[129], Betsy 551
    // wings Extra[82]/[81], Queen Slime 657 blob/crown Extra[186]/[177], and
    // the Empress of Light 636 HallowBoss strips Extra[159]/[157]/[158]/[160]
    // (the last four also ride STATIC_SHEET_NAMES; the atlas dedups by first
    // occurrence). Extra_157/158/159/160 are 195x1221 / 174x1204 strips.
    "Extra_76",
    "Extra_129",
    "Extra_82",
    "Extra_81",
    "Extra_186",
    "Extra_177",
    "Extra_159",
    "Extra_157",
    "Extra_158",
    "Extra_160",
    // A08-0102 — the Lunar pillars' GlowMask[132/143/149/162] (`Main.cs:24690-
    // 24729`); already packed via STATIC_SHEET_NAMES, listed here so
    // `Lookups::glow_sheets` resolves them by name (atlas dedups).
    "Glow_132",
    "Glow_143",
    "Glow_149",
    "Glow_162",
    // A08-0103 — Martian Probe 399's energy-bar sheet Extra[27] (`Main.cs:25667`).
    "Extra_27",
    // A08-0104 — the stalk-chain pre-pass (`Main.cs:22977-23084`): Chain10/11
    // (101 Clinger) and Chain4/5/14/24/25 (aiStyle 13); already packed via
    // STATIC_SHEET_NAMES, listed here so `Lookups::glow_sheets` resolves them.
    "Chain4",
    "Chain5",
    "Chain14",
    "Chain24",
    "Chain25",
    "Chain10",
    "Chain11",
    // A08-0105/A08-0106 — the bestiary icon's post-body overlay arms
    // (`Main.cs:23085-23092`, `:26143-26543`, `:26664-26894`): the named
    // `TextureAssets` sheets the icon dummy draws through `Lookups::glow_sheets`.
    // PumpkingCloak/PumpkingFace/Eye_Laser/Probe already ride
    // STATIC_SHEET_NAMES (atlas dedups); TreeFace/IceQueen/Extra_1/Extra_39
    // are packed by this list's own loop.
    "PumpkingCloak",
    "PumpkingFace",
    "TreeFace",
    "IceQueen",
    "Eye_Laser",
    "Eye_Laser_Small",
    "Probe",
    "Extra_1",
    "Extra_39",
    // A07-0239 — the display-doll flail preview's chain sheets
    // (`Main.DrawProj_FlailChains`, `Main.cs:36272-36350`, `render/te_furniture.rs`
    // `glow_frame_uv(flail_chain_sheet(kind))`): the per-type defaults plus the
    // Chain Guillotines 948 ramp Chain43 → Chain42 → Chain41.
    "Chain2",
    "Chain3",
    "Chain6",
    "Chain7",
    "Chain13",
    "Chain19",
    "Chain41",
    "Chain42",
    "Chain43",
    // A07-0122 — `TextureAssets.XmasTree[0..4]` (`TextureAssets.cs:176`,
    // `AssetInitializer.cs:679-681`: `Images\Xmas_0`..`Xmas_4` — the sheet
    // names are `Xmas_<i>`, not `XmasTree_<i>`): the five 64x128 Christmas-tree
    // ornament sheets `TileDrawing.DrawXmasTree` draws for kind 171
    // (`TileDrawing.cs:3696-3796`; `render/tiles.rs` `push_xmas_tree`).
    "Xmas_0",
    "Xmas_1",
    "Xmas_2",
    "Xmas_3",
    "Xmas_4",
];

/// The invasion progress bar's icon sheets in the order
/// `TextureAssets.Extra[7], [8], [9], [10], [11], [12], [79]`
/// (`Main.cs:49071-49115`): frost legion, frost moon, goblins/pirate/etc.,
/// martians, pirates, pumpkin moon, Old One's Army.
pub(crate) const INVASION_ICON_EXTRAS: [&str; 7] = [
    "Extra_7",
    "Extra_8",
    "Extra_9",
    "Extra_10",
    "Extra_11",
    "Extra_12",
    "Extra_79",
];

/// The ambient-sky creature sheets with their `SpriteFrame(1, rows)` row
/// counts (`AmbientSky.cs`, one entry per `Main.Assets.Request`).
const AMBIENCE_SHEETS: &[(&str, u32)] = &[
    ("Backgrounds/Ambience/ButterflySwarm1", 17),
    ("Backgrounds/Ambience/ButterflySwarm2", 19),
    ("Backgrounds/Ambience/LostKite", 42),
    ("Backgrounds/Ambience/Pegasus", 11),
    ("Backgrounds/Ambience/Vulture", 10),
    ("Backgrounds/Ambience/PixiePosse1", 25),
    ("Backgrounds/Ambience/PixiePosse2", 25),
    ("Backgrounds/Ambience/BirdsVShape", 4),
    ("Backgrounds/Ambience/Seagull", 9),
    ("Backgrounds/Ambience/Gastropod", 1),
    ("Backgrounds/Ambience/SlimeBalloons", 7),
    ("Backgrounds/Ambience/HellBat1", 10),
    ("Backgrounds/Ambience/HellBat2", 10),
    ("Backgrounds/Ambience/Bat1", 10),
    ("Backgrounds/Ambience/Bat2", 10),
    ("Backgrounds/Ambience/Bat3", 10),
    ("Backgrounds/Ambience/Wyvern", 5),
    ("Backgrounds/Ambience/FlyingShip", 4),
    ("Backgrounds/Ambience/AirBalloons_Large", 5),
    ("Backgrounds/Ambience/AirBalloons_Small", 5),
    ("Backgrounds/Ambience/EOC", 3),
    ("Backgrounds/Ambience/EOS1", 4),
    ("Backgrounds/Ambience/EOS2", 4),
    ("Backgrounds/Ambience/EOS3", 4),
    ("Backgrounds/Ambience/Crimera1", 3),
    ("Backgrounds/Ambience/Crimera2", 3),
    ("Backgrounds/Ambience/Crimera3", 3),
    ("Backgrounds/Ambience/Meteor", 4),
];

/// Texture information for one tile type present in the world.
#[derive(Clone, Debug)]
pub struct TypeTex {
    pub sheet: String,
    /// UV rectangle of the "plain" 16x16 frame (fallback / no frame stored).
    pub plain_uv: [f32; 4],
    pub plain_opaque: bool,
    /// Dense 18 px frame grid: index `(fy / 18) * cols + fx / 18`.
    pub cols: u32,
    pub rows: u32,
    pub frames: Vec<FrameTex>,
}

/// Texture information for one wall type present in the world.
#[derive(Clone, Debug)]
pub struct WallTex {
    pub sheet: String,
    /// The wall sheet rect, for the animated `+ Main.wallFrame[wall] * 180`
    /// source rows (`WallDrawing.cs:119-126`).
    pub rect: tr_render::SheetRect,
    /// `Framing.wallFrameLookup` cells: `row * 13 + col`. Each entry is the 32x32
    /// sprite `WallDrawing.DrawWalls` draws 8 px up/left of the cell.
    /// `None` when the sheet has no such cell.
    pub frames: Vec<Option<FrameTex>>,
}

/// Wall autotile table dimensions (columns 0..=12, rows 0..=6). The
/// `wallFrameLookup` cells fill 13 columns × 7 rows: the fourth cell of every
/// mask (variant 3, the large-frame walls) sits at source row 5 or 6
/// (`Framing.cs:119-138`, `Tile.wallFrameY` is `(bTileHeader3 & 7) * 36`,
/// `Tile.cs:486`), so a 5-row table can never draw it.
pub const WALL_COLS: usize = 13;
pub const WALL_ROWS: usize = 7;

/// Tree canopy + branch sheets for one foliage style.
#[derive(Clone, Copy, Debug)]
pub struct FoliageTex {
    pub top: tr_render::SheetRect,
    pub branch: tr_render::SheetRect,
}

/// One cloud texture, already reduced to what the sky pass needs.
#[derive(Clone, Copy, Debug)]
pub struct CloudTex {
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
}

/// One `Images/Backgrounds/Ambience/*` creature sheet: the full-sheet UV plus
/// the 1×N row count the `SpriteFrame(1, rows)` grid addresses top-down.
#[derive(Clone, Copy)]
pub struct AmbienceTex {
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
    /// `SpriteFrame.RowCount`.
    pub frames: u32,
}

/// The bestiary NPC sheet slots in `bestiary_npc_sheets`'s exact order
/// (the vanilla net ids): the 537 positive `bestiary_roster::ENTRIES` ids.
/// The C# registers a bestiary entry only for non-Hide NPCs
/// (`BestiaryDatabaseNPCsPopulator.cs:765-800`; `GetExclusions` drops every
/// `NPCBestiaryDrawOffset` `Hide = true` id), so a Hide id (8/9/112/363/365/
/// 516/666/685-696 …) has no card and no slot here (c3822/c3823). The ui
/// derives a portrait's sheet index from the entry's `net_id` through
/// `Lookups::bestiary_sheet_index` instead of a hand-maintained table — that
/// table had drifted twice (the martian sheets' insert shifted the
/// tower/shards rows again).
// The earlier 613-entry superset appended the 76 Hide ids plus the
// portrait-gap tail; the Hide ids are dropped and the remaining rows keep
// their relative order (the 172-slot portrait-gap tail is still here).
pub const BESTIARY_NPC_SHEET_IDS: [u16; 537] = [
        1, 2, 133, 3, 50, 22, 21, 44, 49, 51,
        60, 66, 6, 42, 23, 29, 45, 32, 24, 55,
        58, 65, 7, 17, 10, 13, 20, 18, 19, 38,
        227, 228, 54, 4, 222, 35, 5, 113, 115, 143,
        144, 145, 383, 520, 212, 216, 117, 134, 127, 125,
        126, 262, 266, 267, 26, 27, 28, 111, 471, 107,
        245, 668, 399, 388, 381, 382, 390, 391, 395, 491,
        554, 557, 563, 567, 551, 550, 422, 493, 507, 517,
        406, 407, 423, 425, 429, 426, 427, 420, 421, 409,
        411, 415, 416, 417, 418, 412, 402, 518, 419, 424,
        428, 405, 398, 368, 369, 108, 124, 353, 441, 588,
        633, 663, 207, 208,
        // The Old One's Army's tier-2/3 families (M4-EVENT-19), appended
        // after the lane gate so the earlier slots keep their indexes (549/
        // 558/559/570/572/574/576 are Hide=true, no card).
        560, 565, 569, 571, 573, 575, 577,
        // The Desert Djinn (S1-E-5) — appended last so the earlier slots
        // keep their indexes.
        533,
        // The Queen Bee's volley minions (S1-D-3 W-3) — appended last so
        210, 211,
        // The Tesla Turret (S1-F-13d) — appended last for the same reason.
        387,
        // The small-kinds wiring wave (S1-D-3-wire-smallkinds) - appended
        // last so the earlier slots keep their indexes (72 is Hide).
        250, 288,
        // W4-d34 kinds 1-70 coverage wave (phase 1) — appended last so the
        // earlier slots keep their indexes.
        31, 34, 37, 43, 46,
        // W4-d34 kinds 1-70 coverage wave (phase 2) — appended last.
        39, 47, 48,
        // W4-d34 kinds 1-70 coverage wave (phase 3) — appended last.
        56, 57, 61, 62, 63,
        // W4-d34 kinds 1-70 coverage wave (phase 4) — appended last
        // (merge-side: 64/69/70 dropped with the g8-owned dups — 367 §1).
        67, 68,
        // W4-d38 crossnote — the wave's 35 packed kinds' portrait slots
        // (research/108 §5's d38 half of the gap close), appended last so
        // the earlier slots keep their indexes; ENTRIES order (b7..b1).
        333, 334, 335, 336, 337, 318, 322, 323, 324,
        302, 303, 304, 316, 317, 297, 298, 299, 300, 301,
        292, 293, 294, 295, 296, 286, 287, 289, 290, 291,
        281, 282, 283, 284, 285,
        // W4-d37 — the NPCID 211-280 band's own bestiary sheets (the 43
        // visible kinds; the three Hide=true folds 230/236/239 ride their
        // twin's credit and have no own slot). Appended last so the earlier
        // slots keep their indexes.
        217, 218, 219, 220, 221, 224, 226, 229,
        231, 232, 233, 234, 235, 237, 238, 240,
        241, 242, 243, 244, 251, 252, 253, 254,
        255, 256, 257, 258, 259, 260, 268, 269,
        270, 271, 272, 273, 274, 275, 276, 277,
        278, 279, 280,
        // W4-d40 sheets phase — the 22 packed own-entry kinds' portrait
        // sheets, appended last so the earlier slots keep their indexes.
        // The Hide-fold kinds (430-436/449-452/455-459/478/488) are NOT
        // here: their entries fold onto the head (or have no entry), whose
        // own rows above carry the portrait; their DRAW sheets ride
        // D40_SHEETS (the texture_net_id vanilla rows). Of the 16 deferred
        // own-entry kinds (440/453/460/461/466/467/468/473-477/479/480/
        // 481/483), 453/460/461/466/467/468/473/474/475/477/479/480/481/483
        // are in fact present — appended by the bestiary-portrait-gap tail at
        // the bottom (465 too, the CrimsonGoldfish dup d40 dropped); only 440
        // and 476 stay deferred: their sheets are unpacked, the portrait
        // rests the SetDefaults box (entry_sheet returns None).
        438, 442, 443, 444, 445, 446, 447, 448, 454,
        462, 463, 464, 469, 470, 472, 482, 484, 485,
        486, 487,
        // W4-d35 sheets phase — the 16 visible packed kinds' portrait slots,
        // appended last so the earlier slots keep their indexes.
        // The Hide kinds 96/97/99/100/112 are NOT here: their entries fold
        // onto the head (95/98/94), whose own rows above carry the
        // portrait; their DRAW sheets ride D35_SHEETS (the texture_net_id
        // vanilla rows).
        73, 74, 75, 77, 78, 82, 83, 93, 94, 95,
        98, 101, 102, 116, 121, 137,
        // W4-c3 - appended last so the earlier slots keep their indexes
        // (the 34/289 dups dropped per E8; d34/d38's slots above own them).
        694,
        // W4-c8 - the crawling-critter family, appended last for the same
        // reason. The digger 375 is Hide=true (no grid card of its own -
        // it folds onto the TruffleWorm); the 448/484-487 dups dropped
        // (d40's slots above own them) - 3 new slots.
        357, 374, 606,
        // The snail family (W4-c9) - appended last for the same reason
        // (the 677 + 5 gold dups dropped - c7/d40's slots above).
        359, 360, 655,
        // W4-c10 — the waterfowl family's four visible sheets (the Hide
        // folds 363/365/603/609 have no card), appended last in
        // `bestiary_npc_sheets`'s exact order.
        362, 364, 602, 608,
        // E8 merge: the c10 12-critter slot tail dropped (d40/c8's slots above).
        // W4-d33 — the dragonfly family's TWO visible bestiary cards: the
        // Red 599 "Dragonfly" (the five Hide=true colours fold onto it,
        // `ContentSamples.cs:1029-1033`) + the Gold 601 "Gold Dragonfly".
        // Appended last for the same reason.
        599, 601,
        // W4-d33 wiring — the three fairy critters' OWN visible cards
        // (583/584/585, no Hide rows — `NPCID.cs:9716-9739`). The windy
        // balloon 594 takes its own sheet slot below like every NPC (the C#
        // NPC loop at `AssetInitializer.cs:430-433` loads `Images/NPC_594`),
        // but its bestiary card draws the CustomTexturePath portrait first
        // (`bestiary_custom_portraits`; `NPCID.cs:9801-9808`,
        // `UnlockableNPCEntryIcon.cs:74-81,197-200`) — the same precedence as
        // the 7/10/13 custom rows (`NPCID.cs:5873-5883`, `:5897-5907`,
        // `:5921-5931`).
        // Appended last for the same reason. d42 batch-2/3's rows,
        // constants-copy (keep-one d37c-E3).
        583, 584, 585,
        // W4-g5 — the two casters' bestiary sheets (172/693), appended last
        // so the earlier slots keep their indexes.
        172, 693,
        // W4-e26 — the luck critters (E8 keep-one: the Duck 362 dropped
        // to c10), appended last for the same reason.
        361, 604, 605,
        // W4-d9 wiring (the d40 dragon rows): the Phantasm Dragon's head
        // + the 521 squidhead's own bestiary entries — appended last so
        // the earlier slots keep their indexes. The segments fold onto
        // the head's credit (no own slots).
        521,
        // W4-e21 — the Party Bunny (540) portrait slot, appended last so the
        // earlier slots keep their indexes (46 is d34's phase-1 slot above).
        540,
        // W4-g10 lane 3 — the town pets (637/638/656/670/678-684),
        // appended last so the earlier slots keep their indexes.
        637, 638, 656, 670, 678, 679, 680, 681, 682, 683,
        // W4-g10 lane 3 batch 2 — the copper slime.
        684,
        // W4-d11 DOC-SWEEP — the BloodSquid, appended last for the same
        // reason.
        619,
        // W4-c10 roster tail — the twelve critters' sheets, appended
        // last for the same reason.
        // The man-eater family (W4-d23) — appended last so the earlier
        // slots keep their indexes.
        175,
        // The aiStyle-14 flyer family (W4-d23) — appended last so the
        // earlier slots keep their indexes (158 is Hide=true, no card).
        150, 151, 152, 156, 159, 634, 660,
        // W4-f18 first-20 port — batch 1's critters, appended last so the
        // earlier slots keep their indexes.
        355, 356, 358,
        // W4-f18 batch 2 — the GlowingSnail/Frog/duck walkers' entries
        // (the Duck2 363 folds onto 362, so it has no slot of its own).
        // W4-f18 batch 3 — the scorpion pair + the TruffleWorm's entries
        // (the DuckWhite2 365 folds onto 364, the TruffleWormDigger 375
        // onto 374 — neither has a slot of its own).
        366, 367,
        // W4-f18 batch 4 — the entry-bearing kinds (the CultistArcherWhite
        // 380 folds onto 379, so it has no slot of its own).
        377, 378, 379,
        // W4-f42 — the sandstorm debris + desert family (appended last so
        // the earlier slots keep their indexes).
        546, 69, 79, 630, 80, 580, 581,
    636,
    661,
    64,
    84,
    85,
    103,
    122,
    165,
    169,
    174,
    177,
    179,
    182,
    195,
    196,
    677,
    631,
    632,
    635,
    639,
    640,
    641,
    642,
    643,
    644,
    645,
    646,
    647,
    648,
    649,
    650,
    651,
    652,
    653,
    654,
    657,
    658,
    659,
    664,
    669,
    671,
    672,
    673,
    674,
    675,
    676,
    687,
    688,
    690,
    691,
    692,
    // fix15 H34 follow-up — the Lunatic Cultist's OWN bestiary card
    // (`NPCID.CultistBoss` 439; the old row rested on NPC_422's Vortex
    // tower art). Appended last so every earlier slot keeps its index; the
    // parallel `bestiary_npc_sheets` insert sits at the same slot.
    439,
    // S1/bestiary-portrait-gap (a19-assets-bestiary-lookups-1) — the 172
    // positive `bestiary_roster::ENTRIES` net ids that had no slot here, so
    // `entry_sheet` returned `None` and the card drew no portrait. The C#
    // registers an entry for every non-Hide NPC
    // (`BestiaryDatabaseNPCsPopulator.cs:765-800`), so a slot must exist for
    // each. Appended last so every earlier slot keeps its index; the parallel
    // `bestiary_npc_sheets` vec derives from this table in order.
    16, 52, 53, 59, 71, 81, 86, 87, 104, 109,
    110, 120, 132, 138, 139, 140, 141, 142, 147, 148,
    149, 153, 154, 155, 157, 160, 161, 162, 166, 167,
    168, 170, 171, 173, 176, 178, 180, 181, 183, 184,
    185, 186, 187, 188, 189, 190, 191, 192, 193, 194,
    197, 198, 200, 201, 202, 203, 204, 205, 206, 209,
    213, 214, 215, 223, 225, 305, 306, 307, 308, 309,
    310, 311, 312, 313, 314, 315, 319, 320, 321, 325,
    326, 327, 329, 330, 331, 332, 338, 339, 340, 341,
    342, 343, 344, 345, 346, 347, 349, 350, 351, 352,
    370, 372, 385, 386, 389, 453, 460, 461, 465, 466,
    467, 468, 473, 474, 475, 477, 479, 480, 481, 483,
    489, 490, 494, 496, 499, 508, 509, 510, 513, 524,
    525, 526, 527, 528, 529, 531, 532, 534, 536, 537,
    538, 539, 541, 542, 543, 544, 545, 578, 582, 586,
    587, 590, 592, 594, 607, 610, 611, 612, 613, 614,
    615, 616, 617, 618, 620, 621, 624, 625, 626, 627,
    628, 629,
];

/// Precomputed texture information for every type present in the world.
#[derive(Default)]
pub struct Lookups {
    /// Dense per-type tables: one slot per `TileID`, `None` if the sheet is absent.
    pub tiles: Vec<Option<TypeTex>>,
    /// C0226 (AUDIT-5) — the pre-resolved sheet rect for each `tiles` slot
    /// (`TextureAssets.Tile[type].Value`, the ready texture reference the C#
    /// `TileDrawing` draw holds). `rect_uv` reads this instead of hashing the
    /// sheet name per cell (`Atlas::sheet(&TypeTex.sheet)`).
    pub tile_rects: Vec<Option<tr_render::SheetRect>>,
    pub walls: Vec<Option<WallTex>>,
    /// l8-assets L8-3 — tile/wall ids whose first draw found no packed sheet.
    /// The draw pass records them; [`crate::app::App::ensure_world_sheets`]
    /// re-scans the world's usage and repacks the world half before the next
    /// frame. This is the port's stand-in for the C# `LoadTiles(type)` /
    /// `LoadWall(wall)` request that happens inline at first draw
    /// (`TileDrawing.cs:531-533`, `WallDrawing.cs:118`).
    pub missing_tiles: std::collections::BTreeSet<u16>,
    pub missing_walls: std::collections::BTreeSet<u16>,
    /// `Tree_Tops_*` / `Tree_Branches_*` per foliage style.
    pub foliage: Vec<Option<FoliageTex>>,
    /// `Cloud_0`..`Cloud_41`.
    pub clouds: Vec<Option<CloudTex>>,
    /// The `Images/Backgrounds/Ambience/*` creature sheets, keyed by the
    /// `Main.Assets.Request` name (`AmbientSky.cs`).
    pub ambience: HashMap<&'static str, AmbienceTex>,
    /// W4-f39: the SlimeSky's four sheets (`Misc/Sky_Slime_1..4`) as
    /// atlas UV quads — the sandwich draw reads them beside the ambience
    /// entities (`render::bg::draw_sandwich_band`).
    pub slime_sky_sheets: [Option<crate::render::BgTex>; 4],
    /// `Misc/water_0..14` sheets (water styles, lava, honey, shimmer).
    pub liquids: Vec<Option<tr_render::SheetRect>>,
    /// `LiquidSlope_0..14`: 4 diagonal masks (18 px stride) drawn behind slopes.
    pub liquid_slopes: Vec<Option<tr_render::SheetRect>>,
    /// `Liquid_0..14`: 16 px partial strips (18 px stride) drawn behind blocks.
    pub liquid_parts: Vec<Option<tr_render::SheetRect>>,
    /// `Waterfall_0..27` (`WaterfallManager.waterfallTexture`).
    pub waterfalls: [Option<tr_render::SheetRect>; tr_core::waterfall::MAX_TYPES],
    /// `TextureAssets.Flames` (`Images/Flame_0..17`, `AssetInitializer.cs:687-690`).
    pub flames: [Option<tr_render::SheetRect>; 18],
    /// The named sheets keyed by C# texture name (`Images/Glow_{id}` and the
    /// other named single sheets, incl. the held-item `Extra_285`).
    pub glow_sheets: HashMap<&'static str, tr_render::SheetRect>,
    /// `Rain.png`: 2x40 drop frames at 4 px strides.
    pub rain: Option<tr_render::SheetRect>,
    /// `Dust.png`: 10 px cells, 8 px frames.
    pub dust: Option<tr_render::SheetRect>,
    /// `Projectile_3.png`: the 22x22 shuriken frame (the fallback sprite for
    /// kinds whose own sheet is absent).
    pub shuriken: Option<tr_render::SheetRect>,
    /// `TextureAssets.Projectile[type]` — one packed sheet per kind
    /// [`crate::projectile::spawnable_kinds`] reports (absent when the file is
    /// missing).
    pub proj_sheets: std::collections::HashMap<u16, tr_render::SheetRect>,
    /// M4-PROJ-4c: `FishingLine.png` — the 12-px-wide string slice
    /// (`Main.DrawProjDirect`, `Main.cs:28044`).
    pub fishing_line: Option<tr_render::SheetRect>,
    /// W4-g82: the rope coils' trailing-chain sheets, keyed by the C#
    /// texture name (`Chain16`/`Chain38`/`Chain39`/`Chains_4..7`,
    /// `Main.cs:29271`/`:29326`/`:29330`/`:29391` and `:29812-29822`).
    pub coil_chains: HashMap<&'static str, tr_render::SheetRect>,
    /// M4-PROJ-4c: the yoyo and counterweight sprite sheets, keyed by the
    /// projectile id (`Projectile_<id>` naming, the `AssetInitializer.cs:436`
    /// convention the `item_icons` scan uses).
    pub yoyo_sprites: std::collections::HashMap<u16, tr_render::SheetRect>,
    /// `TextureAssets.Gore[type]` — one packed sheet per gore id whose
    /// `Images/Gore_<id>` file exists (`AssetInitializer.cs:438-441`), the
    /// `Main.DrawGore` source (`Main.cs:21873-21907`). Includes the leaf
    /// gores 910/911 (packed via `STATIC_SHEET_NAMES`) and every other
    /// leaf style (914 &c.) — W4-g68 draws all leaf gores through this map.
    pub gore_sheets: std::collections::HashMap<u16, tr_render::SheetRect>,
    /// `Item_71..74`: copper/silver/gold/platinum coin sprites — the
    /// INVENTORY icons; the revenge map markers draw [`Self::coin_anim`].
    pub coins: [Option<tr_render::SheetRect>; 4],
    /// W4-d122: `TextureAssets.Coin[0..3]` (`Images/Coin_0..3`,
    /// `AssetInitializer.cs:674`) — the 8-frame vertical spin strips
    /// `CoinSlot.DrawItemCoin` reads (`CoinSlot.cs:254-258`'s
    /// `Frame(1, 8, 0, coinFrame)`); the savings draw's coin icons.
    pub coin_anim: [Option<tr_render::SheetRect>; 4],
    /// Vanilla HUD textures (`Images/Inventory_Back`, `Heart`, ...).
    pub ui_back: Option<tr_render::SheetRect>,
    /// `Inventory_Back14`: the yellow frame of the selected hotbar slot.
    pub ui_back_sel: Option<tr_render::SheetRect>,
    /// `Inventory_Back20`: the white frame of the closed hotbar's
    /// `selectedItemState.Hotbar` cell (`ItemSlot.cs:2210-2216`).
    pub ui_back20: Option<tr_render::SheetRect>,
    /// `Inventory_Back9`: the hotbar row frame inside the open inventory.
    pub ui_back_hotbar: Option<tr_render::SheetRect>,
    /// `Inventory_Back10`: the gold frame a favorited stack draws
    /// (`ItemSlot.cs:2130-2132`).
    pub ui_back10: Option<tr_render::SheetRect>,
    /// `Inventory_Back11`: the empty cell of the housing page
    /// (`Main.cs:43172`).
    pub ui_back11: Option<tr_render::SheetRect>,
    /// `Inventory_Back15`: the new-and-shiny frame
    /// (`ItemSlot.cs:2138-2144`, the duplication grid's override).
    pub ui_back15: Option<tr_render::SheetRect>,
    /// `TextureAssets.NpcHead[head]`, indexed by the vanilla head id
    /// (`NPCHeadID`): the town heads the housing page draws. Absent entries are
    /// heads the port ships no NPC for.
    pub npc_heads: Vec<Option<tr_render::SheetRect>>,
    /// `TextureAssets.MapDeath` (`AssetInitializer.cs:643`): the player
    /// death marker (`Main.DrawPlayerDeathMarker`, `Main.cs:56446-56464`)
    /// and the revenge marker's fallback sheet (`CoinLossRevengeSystem.cs:285`).
    pub map_death: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[173/175/176]` — `DrawMiscMapIcons`'
    /// Potion-of-Return exit/home portals + the golf marker
    /// (`Main.cs:56473-56539`).
    pub extra_173: Option<tr_render::SheetRect>,
    pub extra_175: Option<tr_render::SheetRect>,
    pub extra_176: Option<tr_render::SheetRect>,
    /// `TextureAssets.NpcHeadBoss[0..40]` (`AssetInitializer.cs:715-718`):
    /// the boss-head overlay sheets, indexed by `GetBossHeadTextureIndex`
    /// (`NPCID.Sets.BossHeadTextures`, `NPCID.cs:4867`). Absent entries are
    /// heads whose sheet file the atlas never packed.
    pub npc_boss_heads: Vec<Option<tr_render::SheetRect>>,
    /// `TextureAssets.BlackTile` (`Images/Black_Tile`): the white tintable
    /// square the pylon network lines stretch (`TeleportPylonsMapLayer.cs:18`).
    pub black_tile: Option<tr_render::SheetRect>,
    /// `Images/UI/UI_quickicon1`: the town-NPC map head's notification bubble
    /// (`Utils.DrawNotificationIcon`, `Utils.cs:444`).
    pub ui_quickicon1: Option<tr_render::SheetRect>,
    /// `Item_<id>` sprites for the HUD/inventory icons, keyed by `ItemID`.
    pub item_icons: HashMap<u16, tr_render::SheetRect>,
    /// The map overlay icons (`Main.MapIcons`' layers, `Main.cs:66551`).
    pub map_spawn: Option<tr_render::SheetRect>,
    pub map_spawn_bed: Option<tr_render::SheetRect>,
    pub map_ping: Option<tr_render::SheetRect>,
    pub extra_182: Option<tr_render::SheetRect>,
    pub extra_282: Option<tr_render::SheetRect>,
    pub extra_299: Option<tr_render::SheetRect>,
    /// W4-f40: `TextureAssets.Extra[134]` (`LanternSky.cs:79`) — the lantern
    /// night's background lantern sheet (3 variants across, one row).
    pub lantern_sky: Option<tr_render::SheetRect>,
    pub extra_305: Option<tr_render::SheetRect>,
    /// `Extra_255`/`Extra_256`: the super-cart on/off ticks
    /// (`Main.cs:41260-41264`, W4-g21 batch 2 host 59).
    pub extra_255: Option<tr_render::SheetRect>,
    pub extra_256: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[257]`: the Rubblemaker's 3x1 placement-size
    /// overlay strip (`UI/ItemSlot.cs:2543-2562`).
    pub extra_257: Option<tr_render::SheetRect>,
    /// `TextureAssets.Wire` (`Images/Wires`, `Initializers/AssetInitializer.cs:703`):
    /// the TrapSigned badge draws its `(4, 58, 8, 8)` cell
    /// (`UI/ItemSlot.cs:2945`); origin `(4, 4)`, scale `finalDrawScale * num`.
    pub wire: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[258]`: the "unsafe" indicator badge
    /// (`UI/ItemSlot.cs:2947-2953`, `value2.Frame()` = whole sheet).
    pub extra_258: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[308]`: the 4-row shared-loadout marker
    /// (`UI/ItemSlot.cs:2564-2600`, `Frame(1, 4, 0, row)` with
    /// `rectangle.Height--` before the draw).
    pub extra_308: Option<tr_render::SheetRect>,
    /// `Images/UI/InfoIcon_13` (`TextureAssets.InfoIcon[13]`): the
    /// builder-toggle column's hover ring (`Main.cs:47566`). S1-W4-g81.
    pub info_icon_13: Option<tr_render::SheetRect>,
    /// `Images/UI/BlockReplace_0` (`TextureAssets.blockReplaceIcon[0]`,
    /// `AssetInitializer.cs:782`): the block-replacer toggle's 3-frame
    /// sheet (`Main.cs:42533-42534`). S1-W4-g81.
    pub block_replace_0: Option<tr_render::SheetRect>,
    /// `Images/Extra_211` (`TextureAssets.Extra[211]`): the torch-biome
    /// swap toggle's 4-frame sheet (`Main.cs:42573-42574`). S1-W4-g81.
    pub extra_211: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[259]`: the loadout-button sheet
    /// (`Main.DrawLoadoutButtons`, `Main.cs:43033`) — `Frame(3, 3, frameX, i)`,
    /// frameX 0 idle / 1 active / 2 hover-overlay, frameY the loadout index.
    pub extra_259: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[310..=315]`: the loadout-share corner badges
    /// (`ItemSlot.cs:2733-2746`). Index 0..2 = the live-item badges
    /// (`Clamp(310 + CurrentLoadoutIndex, 310, 312)`), index 3..5 = the
    /// shared-ghost badges (`Clamp(313 + sharedFromLoadout, 313, 315)`).
    pub loadout_share_badges: [Option<tr_render::SheetRect>; 6],
    /// `TextureAssets.Extra[49]`: the `ScreenObstruction` border
    /// (`ScreenObstruction.cs:53`).
    pub extra_49: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[98]`: the paladin-shield boundary arc
    /// (`Main.cs:57248`) — loaded for S1-E-16, the draw is gated on
    /// `Player.hasPaladinShield` (unported).
    pub extra_98: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[69..71]`: the birthday-party balloon sheets
    /// (`PartySky.cs:88`), each a 3x3 grid.
    pub extra_balloons: [Option<tr_render::SheetRect>; 3],
    /// `TextureAssets.Extra[72]`: the town-NPC party-hat strip
    /// (`Main.DrawNPCExtras`, `Main.cs:27609`), 20 frames across.
    pub extra_72: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[250]`: the Diva Slime (681) overlay
    /// (`Main.DrawNPCExtras`, `Main.cs:27878-27880`). A08-0306.
    pub extra_250: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[263]`: the shimmer Mechanic's headgear sheet
    /// (`Main.DrawNPCDirect`, `Main.cs:23586-23589`). A08-0307.
    pub extra_263: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[66]`: the 650 tentacle pet's spelunker-pointer
    /// sprite (`Main.cs:34878`) — W4-d13's draw arm consumes it.
    pub extra_66: Option<tr_render::SheetRect>,
    /// W4-d16 — the kite tail sheets (`TextureAssets.Extra[id]`,
    /// `Main.DrawKite` `Main.cs:38135`/`:38138-38313`), keyed by the Extra
    /// id (103/104/132/133/135-140/144-148).
    pub kite_tails: HashMap<u16, tr_render::SheetRect>,
    /// `TextureAssets.FlameRing`: the inferno halo (`Main.cs:64321`), 400×1200
    /// (3 rings of 400×400) — the draw is gated on `Player.inferno`.
    pub flame_ring: Option<tr_render::SheetRect>,
    /// `Images/Misc/MoonExplosion/{Spine,Shoulder,Torso,Head,Explosion}`
    /// (`MoonlordDeathDrama.cs:231-242`).
    pub moon_explosion: [Option<tr_render::SheetRect>; 5],
    /// `Images/Misc/Sunflare/Lens/{PointBlurry,PointSharp,Flare1,Flare2}`
    /// (`NextHorizonRenderer.LoadTextures`, `NextHorizonRenderer.cs:57-62`):
    /// the lens-flare elements — `[0]` the blurry point, `[1]` the sharp
    /// point, `[2]` the bokeh (`Flare1`), `[3]` the spectra (`Flare2`).
    pub sunflare_lens: [Option<tr_render::SheetRect>; 4],
    /// `TextureAssets.Buff[type]` (`Images/Buff_<id>`): the buff bar's icons
    /// (`Main.DrawBuffIcon`, `Main.cs:44452`).
    pub buff_icons: HashMap<u16, tr_render::SheetRect>,
    /// `Fonts/Mouse_Text` for UI labels and item names.
    pub ui_font: Option<UiFont>,
    /// `Fonts/Item_Stack` for stack counts and slot numbers.
    pub item_font: Option<UiFont>,
    /// `Fonts/Death_Text`: the menu items (`FontAssets.DeathText`).
    pub death_font: Option<UiFont>,
    /// `Fonts/Combat_Text`/`Combat_Crit`: the damage-number fonts
    /// (`FontAssets.CombatText`, drawn by [`crate::combat_text::draw`]).
    pub combat_text_font: Option<UiFont>,
    pub combat_crit_font: Option<UiFont>,
    /// `Logo` (menu title) as UV plus native size.
    pub logo: Option<([f32; 4], f32, f32)>,
    /// `Logo2` (`TextureAssets.Logo2`, `Main.cs:49736`): the night half of the
    /// menu logo crossfade (`color3 = color * LogoB/255`, `:49718`), as UV
    /// plus native size.
    pub logo2: Option<([f32; 4], f32, f32)>,
    /// `Logo5` / `Logo6` (`TextureAssets.Logo5`/`Logo6`, `Main.cs:49728-49731`):
    /// the 1/200 `boulderLogo` art swap, same UV + native-size shape as `logo`.
    pub logo5: Option<([f32; 4], f32, f32)>,
    pub logo6: Option<([f32; 4], f32, f32)>,
    pub ui_heart: Option<tr_render::SheetRect>,
    /// `TextureAssets.Heart2` (`Images/Heart2`): the gold hearts drawn for
    /// every Life-Fruit heart (`ClassicPlayerResourcesDisplaySet.cs:112-119`).
    pub ui_heart2: Option<tr_render::SheetRect>,
    pub ui_bubble: Option<tr_render::SheetRect>,
    /// `TextureAssets.Flame` (`Images/Flame`, `AssetInitializer.cs:801`): the
    /// lava-budget meter's flame (`Main.DrawInterface_Resources_Breath`,
    /// `Main.cs:43511`), 22x22 like the Bubble.
    pub ui_flame: Option<tr_render::SheetRect>,
    /// `TextureAssets.Hb1` (`Images/HealthBar1`): the health bar's filled
    /// strip (`Main.cs:22328-22418`, `DrawHealthBar`).
    pub ui_health_bar1: Option<tr_render::SheetRect>,
    /// `TextureAssets.Hb2` (`Images/HealthBar2`): the depleted strip
    /// (`Main.cs:22328-22418`, `DrawHealthBar`).
    pub ui_health_bar2: Option<tr_render::SheetRect>,
    pub ui_boss_bar: Option<tr_render::SheetRect>,
    /// `NPC_Head_Boss_7` — the boss-bar icon (`CommonBossBigProgressBar.cs:34`).
    /// King Slime (NPC 50) is head index 7 in `BossHeadTextures`
    /// (`NPCID.cs:4867`: `... 50, 7, ...`), which is the head sheet
    /// `GetBossHeadTextureIndex` resolves for it (`NPC.cs:7557-7585`).
    pub ui_boss_head: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_0` / `Cursor_1`: the vanilla mouse cursor
    /// (`Main.DrawCursor`; `[0]` normal, `[1]` smart). `[2]` is
    /// `TextureAssets.Cursors[2]`, the chat-share grab cursor the click code
    /// selects with `cursorOverride = 2` (`UI/ItemSlot.cs:583-586`).
    pub cursor: [Option<tr_render::SheetRect>; 3],
    /// `Images/UI/Cursor_{3,6,7,8,9,10}`: the cursor-override sheets
    /// (`Main.cs:46435-46476`), indexed by the position in `[3,6,7,8,9,10]`
    /// (the 4/5 gap collapsed) — see [`Lookups::cursor_override`]. W4-e19.
    pub cursor_overrides: [Option<tr_render::SheetRect>; 6],
    /// A07-0032 — `TextureAssets.Cursors[4]` / `[5]`: the capture
    /// edge-selection cursors (`CaptureInterface.DrawCursors`, `:195-331`).
    pub cursor_capture: [Option<tr_render::SheetRect>; 2],
    /// `Images/UI/Wires_0..11` (`TextureAssets.WireUi`,
    /// `AssetInitializer.cs:604-607`): the wiring radial's petals/glyphs and
    /// the kite ghost's actuator stamp (`[11]`). S1-W4-g81 residuals.
    pub wire_ui: [Option<tr_render::SheetRect>; 12],
    /// `Images/UI/BuilderIcons` (`TextureAssets.BuilderAcc`,
    /// `AssetInitializer.cs:608`): the cursor-area channel badges + the
    /// builder-toggle column. S1-W4-g81 residuals.
    pub builder_acc: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_11` (`TextureAssets.Cursors[11]`): the thick-cursor
    /// border ring (`Main.DrawThickCursor`, `Main.cs:49402-49473`, `num = 11`
    /// at `:49425-49426`).
    pub cursor_thick: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_12` (`TextureAssets.Cursors[12]`): the smart-cursor
    /// thick border ring (`num = 11 + smart.ToInt()`, `Main.cs:49425-49426`).
    pub cursor_thick_smart: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_15` (`TextureAssets.Cursors[15]`): the gamepad
    /// link-point cursor (`Main.DrawCursor`, `Main.cs:49378-49379`) and the
    /// gamepad `DrawThickCursor` ring (`:49463-49465`).
    pub cursor_gamepad: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_13` (`TextureAssets.Cursors[13]`): the gamepad
    /// smart-select ring (`Main.cs:49371-49373`, `:49454`).
    pub cursor_gamepad_smart: Option<tr_render::SheetRect>,
    /// `Images/UI/Cursor_17` (`TextureAssets.Cursors[17]`): the gamepad
    /// smart-select pointer (`Main.cs:49364-49366`).
    pub cursor_gamepad_smart_select: Option<tr_render::SheetRect>,
    /// `Images/Mana`: the mana stars (`ClassicPlayerResourcesDisplaySet.DrawMana`).
    pub ui_mana: Option<tr_render::SheetRect>,
    /// A08-0017 — the `Images/UI/PlayerResourceSets/{FancyClassic,HorizontalBars}`
    /// sheets (12 + 8), keyed by atlas name
    /// (`FancyClassicPlayerResourcesDisplaySet.cs:91-103`,
    /// `HorizontalBarsPlayerResourcesDisplaySet.cs:73-81`). Read by
    /// `ui::resources` for the non-classic health/mana styles; a missing
    /// sheet leaves that set undrawn.
    pub resource_sets: HashMap<String, tr_render::SheetRect>,
    /// `Inventory_Back13`: the tooltip panel 9-slice (`Utils.DrawInvBG`).
    pub ui_inv_bg13: Option<tr_render::SheetRect>,
    /// `Images/OneDropLogo` (`TextureAssets.OneDropLogo`,
    /// `AssetInitializer.cs:615`): the yoyo tooltip's logo — the 5-copy
    /// shadow + tinted draw over the yoyo row's " " placeholder
    /// (`Main.cs:20834`).
    pub one_drop_logo: Option<tr_render::SheetRect>,
    /// `Inventory_Back3`: misc-equip slot frame (`ItemSlot.cs:2280`).
    pub ui_back3: Option<tr_render::SheetRect>,
    /// `Inventory_Back4`: reforge/guide/crafting slot frame (`ItemSlot.cs:2286`).
    pub ui_back4: Option<tr_render::SheetRect>,
    /// `Inventory_Back5`: the world-chest slot frame (`ItemSlot.cs:2215-2221`).
    pub ui_back5: Option<tr_render::SheetRect>,
    /// `Inventory_Back2`: the bank / void-vault slot frame (`ItemSlot.cs:
    /// 2218-2221` — contexts 4 AND 32, W4-g56).
    pub ui_back2: Option<tr_render::SheetRect>,
    /// `Inventory_Back19`: the favorited void-vault slot frame
    /// (`ItemSlot.cs:2130-2137` — context 32's favorite swap, W4-g56).
    pub ui_back19: Option<tr_render::SheetRect>,
    /// `Inventory_Back6`: shop slot frame (`ItemSlot.cs:2292`).
    pub ui_back6: Option<tr_render::SheetRect>,
    /// `Inventory_Back7`: the trash slot frame (`ItemSlot.cs:2206-2208`)
    /// and context 28's frame (`:2156-2160`).
    pub ui_back7: Option<tr_render::SheetRect>,
    /// `Inventory_Back8`: the equipment / display-doll slot frame
    /// (contexts 23/24/26/38/39, `ItemSlot.cs:2174-2180`).
    pub ui_back8: Option<tr_render::SheetRect>,
    /// `Inventory_Back12`: misc-dye slot frame (`ItemSlot.cs:2186-2190`).
    pub ui_back12: Option<tr_render::SheetRect>,
    /// `Trash`: the trash-can glyph (`TextureAssets.Trash`).
    pub ui_trash: Option<tr_render::SheetRect>,
    /// `TextureAssets.Cd` (`Images/CoolDown`): the cooldown ring overlay
    /// (`ItemSlot.cs:2717-2727`, G4-9).
    pub ui_cd: Option<tr_render::SheetRect>,
    /// A09-0171 — `TextureAssets.Extra[130]` (`Images/Extra_130`): the
    /// 13-frame 18-px biome icon strip (`CaptureInterface.DrawWaterChoices`,
    /// `CaptureInterface.cs:764-780`), frame `num` at `(num * 18, 0, 16, 16)`.
    pub extra_130: Option<tr_render::SheetRect>,
    /// `Extra_54`: the empty-equipment slot glyphs (`TextureAssets.Extra[54]`,
    /// `ItemSlot.cs:2477`).
    pub ui_equip_glyph: Option<tr_render::SheetRect>,
    /// `UI/DisplaySlots_0..10`: the equipment page tabs (`DrawPageIcons`,
    /// `Main.cs:42787`).
    pub page_icons: [Option<tr_render::SheetRect>; 11],
    /// `UI/PVP_0`/`PVP_1`/`PVP_2`: the PVP toggle, the team icons and the
    /// hover highlight (`Main.cs:42654`: `TextureAssets.Pvp[0]/[1]/[2]`).
    pub pvp: [Option<tr_render::SheetRect>; 3],
    /// `Extra_58`: the defence shield (`DrawDefenseCounter`, `Main.cs:42148`).
    pub ui_defense_shield: Option<tr_render::SheetRect>,
    /// `Inventory_Tick_On` / `Inventory_Tick_Off` — the little eye toggles at
    /// the right of every accessory row (`Main.cs:42311-42318`/`:42518-42521`;
    /// loaded at `AssetInitializer.cs:865-866`).
    pub ui_tick_on: Option<tr_render::SheetRect>,
    pub ui_tick_off: Option<tr_render::SheetRect>,
    /// `UI/ChestStack_0..3`: the quick-stack-all button's frames
    /// (`Main.cs:42965`, W4-g21 batch 3 host 62).
    pub chest_stack: [Option<tr_render::SheetRect>; 4],
    /// `UI/Sort_0..1`: the sort-inventory button's idle/hover frames
    /// (`Main.cs:42989`, W4-g21 batch 3 host 64).
    pub inventory_sort: [Option<tr_render::SheetRect>; 2],
    /// `UI/House_Banner`: the world housing banner (`Main.cs:40783`,
    /// W4-g21 batch 4 host 53).
    pub house_banner: Option<tr_render::SheetRect>,
    /// A07-0031 — `TextureAssets.GolfSwingBarPanel` / `GolfSwingBarFill`
    /// (`Images/UI/GolfSwingBarPanel|GolfSwingBarFill`, `AssetInitializer.cs:
    /// 947-948`): the golf swing power bar (`Main.cs:44687-44688`).
    pub golf_swing_bar_panel: Option<tr_render::SheetRect>,
    pub golf_swing_bar_fill: Option<tr_render::SheetRect>,
    /// A07-0031 — `TextureAssets.GolfBallArrow` / `GolfBallArrowShadow`
    /// (`Images/UI/GolfBall_Arrow|GolfBall_Arrow_Shadow`, `:952-953`): the
    /// resting-ball indicator (`Main.cs:44713-44727`).
    pub golf_ball_arrow: Option<tr_render::SheetRect>,
    pub golf_ball_arrow_shadow: Option<tr_render::SheetRect>,
    /// C0225: `TextureAssets.EyeLaserSmall` (`Images/Eye_Laser_Small`,
    /// `AssetInitializer.cs:933`): the Retanimini (projectile 387) eye overlay.
    pub eye_laser_small: Option<tr_render::SheetRect>,
    /// C0716: `TextureAssets.GolfBallOutline` (`Images/Misc/GolfBallOutline`,
    /// `AssetInitializer.cs:954`): the resting golf ball aim outline.
    pub golf_ball_outline: Option<tr_render::SheetRect>,
    /// `Images/Lock_0`/`Lock_1` (`TextureAssets.HbLock[0/1]`,
    /// `AssetInitializer.cs:780-781`): the hotbar-lock icon's locked/unlocked
    /// frames (`Main.DrawHotbarLockIcon`, `Main.cs:42488`, W4-g21 batch 5
    /// host 71). Index 0 = locked, 1 = unlocked.
    pub hb_lock: [Option<tr_render::SheetRect>; 2],
    /// `Images/UI/BlockReplace_0` (`TextureAssets.blockReplaceIcon[0]`,
    /// `AssetInitializer.cs:782`): the block-replacement icon's 3-frame
    /// strip (`Main.DrawBlockReplacementIcon`, `Main.cs:42533`, W4-g21
    /// batch 5 host 72).
    pub block_replace: Option<tr_render::SheetRect>,
    /// `Images/Extra_211` (`TextureAssets.Extra[211]`): the torch-biome-swap
    /// icon's 4-frame strip (`Main.DrawTorchBiomeSwapIcon`, `Main.cs:42573`,
    /// W4-g21 batch 5 host 73).
    pub torch_biome: Option<tr_render::SheetRect>,
    /// `Inventory_Back18`: the crafting-recipe slot frame (`ItemSlot.cs:2272`).
    pub ui_back18: Option<tr_render::SheetRect>,
    /// `Inventory_Back24`: the selected-recipe grid overlay (`ItemSlot.cs:2371-2374`).
    pub ui_back24: Option<tr_render::SheetRect>,
    /// `Inventory_Back21`: the blocked-slot pulse frame (K1-23, `:2368`).
    pub ui_back21: Option<tr_render::SheetRect>,
    /// `Inventory_Back22`: the carried-item highlight frame (K1-5, `:2397`).
    pub ui_back22: Option<tr_render::SheetRect>,
    /// `UI/PanelBackground`: the panel background 9-slice (`UIPanel.cs:30`).
    pub ui_panel_bg: Option<tr_render::SheetRect>,
    /// `UI/PanelBorder`: the panel border 9-slice (`UIPanel.cs:26`).
    pub ui_panel_border: Option<tr_render::SheetRect>,
    /// `UI/Settings_Inputs`: the keyboard/gamepad tab pair, 2x2 frames
    /// (`UIManageControls.cs:127`/`:143-160`).
    pub ui_settings_inputs: Option<tr_render::SheetRect>,
    /// `UI/Settings_Inputs_Border`: the selection border over the tab pair
    /// (`UIManageControls.cs:128`/`:161-176`).
    pub ui_settings_inputs_border: Option<tr_render::SheetRect>,
    /// `UI/Settings_Inputs_2`: the gameplay/menu tab pair, 2x2 frames
    /// (`UIManageControls.cs:129`/`:177-194`).
    pub ui_settings_inputs_2: Option<tr_render::SheetRect>,
    /// `UI/Settings_Inputs_2_Border`: the selection border over the vs pair
    /// (`UIManageControls.cs:130`/`:195-210`).
    pub ui_settings_inputs_2_border: Option<tr_render::SheetRect>,
    /// `UI/Settings_Panel`: the keybind-row strip (`Utils.DrawSettingsPanel`,
    /// `Utils.cs:2764` → `DrawPanel(SettingsPanel, 2, 0)`).
    pub ui_settings_panel: Option<tr_render::SheetRect>,
    /// `UI/Settings_Toggle`: the two-frame on/off switch
    /// (`UIKeybindingToggleListItem.cs:23`).
    pub ui_settings_toggle: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/Separator1`: the horizontal separator (`UIHorizontalSeparator.cs:21`).
    pub ui_separator: Option<tr_render::SheetRect>,
    /// `UI/Scrollbar2`: the cyan scrollbar track (`UIScrollbar.cs:64`).
    pub ui_scrollbar: Option<tr_render::SheetRect>,
    /// `UI/Scrollbar`: the Blue-theme scrollbar track — the `UIScrollbar`
    /// ctor default (`UIScrollbar.cs:61`), the bestiary info page's bar
    /// (`UIBestiaryEntryInfoPage.cs:47`). W4-e23 remainder.
    pub ui_scrollbar_blue: Option<tr_render::SheetRect>,
    /// `UI/ScrollbarInner`: the scrollbar handle (`UIScrollbar.cs:67`).
    pub ui_scrollbar_inner: Option<tr_render::SheetRect>,
    /// `UI/Craft`: the detail-area craft icon (`NewCraftingUI.cs:460`).
    pub ui_craft_icon: Option<tr_render::SheetRect>,
    /// `UI/Craft_Toggle_0..5`: the grid-toggle button (`CraftingUI.cs:290`).
    pub craft_toggles: [Option<tr_render::SheetRect>; 6],
    /// `UI/ChestCraft_0..3`: the nearby-chests toggle (`CraftingUI.cs:341`).
    pub chest_craft: [Option<tr_render::SheetRect>; 4],
    /// `UI/Creative/Infinite_Icons`: the filter-strip icons (`ItemFilters.cs`).
    pub ui_infinite_icons: Option<tr_render::SheetRect>,
    /// `UI/Creative/Infinite_Tabs_B_2`: the filter-strip button frames.
    pub ui_infinite_tabs_b2: Option<tr_render::SheetRect>,
    /// `UI/Creative/Journey_Toggle`: the powers-menu toggle button
    /// (`CreativeUI.cs:77`).
    pub ui_journey_toggle: Option<tr_render::SheetRect>,
    /// `UI/Creative/Journey_Toggle_MouseOver`: its hover border
    /// (`CreativeUI.cs:78`).
    pub ui_journey_toggle_hover: Option<tr_render::SheetRect>,
    /// `UI/Creative/Infinite_Powers`: the 21x1 power-icon strip
    /// (`CreativePowersHelper.cs:90-104`).
    pub ui_infinite_powers: Option<tr_render::SheetRect>,
    /// `UI/Creative/Infinite_Tabs_B`: the BLUE filter-strip frames
    /// (`UICreativeItemsInfiniteFilteringOptions.cs:46` — the duplication
    /// window keeps the default Blue theme, unlike crafting's Cyan).
    pub ui_infinite_tabs_b: Option<tr_render::SheetRect>,
    /// `UI/Creative/Research_Slots`: the research window's slot plate
    /// (`UICreativeInfiniteItemsDisplay.cs:221`).
    pub ui_research_slots: Option<tr_render::SheetRect>,
    /// `UI/Creative/Research_FramedPistons`: the 1x9 piston frame strip
    /// (`UICreativeInfiniteItemsDisplay.cs:229-230`).
    pub ui_research_pistons: Option<tr_render::SheetRect>,
    /// `UI/Creative/Research_GearA/B/C`: the research cogs, big → small
    /// (`UICreativeInfiniteItemsDisplay.cs:320-322`).
    pub ui_research_gears: [Option<tr_render::SheetRect>; 3],
    /// `UI/Creative/Research_Spark`: the piston particle
    /// (`UICreativeInfiniteItemsDisplay.cs:219`).
    pub ui_research_spark: Option<tr_render::SheetRect>,
    /// `UI/Bestiary/Button_Search`: the BLUE-theme search magnifier
    /// (`UIWrappedSearchBar.cs:97` — the duplication window's search bar).
    pub ui_search_icon_blue: Option<tr_render::SheetRect>,
    /// `UI/Bestiary/Button_Search_2`: the search-bar icon button
    /// (`UIWrappedSearchBar.cs:100`).
    pub ui_search_icon: Option<tr_render::SheetRect>,
    /// `UI/Bestiary/Button_Search_Border`: the hovered search-bar border.
    pub ui_search_border: Option<tr_render::SheetRect>,
    /// `Images/UI/Bestiary`: the 2-frame inventory button
    /// (`DrawBestiaryIcon`, `Main.cs:43599`).
    pub ui_bestiary_button: Option<tr_render::SheetRect>,
    /// `Images/UI/Emotes` (`TextureAssets.EmoteMenuButton`,
    /// `AssetInitializer.cs:618`): the emote bubbles button's 2-frame sheet
    /// (`DrawEmoteBubblesButton`, `Main.cs:43543`). The button had a hitbox
    /// and a click handler but no sprite until §14 because the sheet was
    /// never packed.
    pub ui_emote_button: Option<tr_render::SheetRect>,
    /// `Images/UI/Reforge_0`/`Reforge_1` (`TextureAssets.Reforge[0/1]`,
    /// `AssetInitializer.cs:596-599`): the reforge menu's hammer button —
    /// `[0]` idle, `[1]` hovered (`Main.cs:41642-41647`, W4-g57).
    pub ui_reforge: [Option<tr_render::SheetRect>; 2],
    /// The bestiary card stack (`UIBestiaryEntryButton.cs:40-86`): the cell
    /// back, the hover frame, the 60 %-white overlay, the front border and
    /// the locked portrait.
    pub ui_bestiary_slot_back: Option<tr_render::SheetRect>,
    pub ui_bestiary_slot_selection: Option<tr_render::SheetRect>,
    pub ui_bestiary_slot_overlay: Option<tr_render::SheetRect>,
    pub ui_bestiary_slot_front: Option<tr_render::SheetRect>,
    pub ui_bestiary_locked: Option<tr_render::SheetRect>,
    /// W4-e23: the bestiary screen's paging buttons — the 28x28
    /// `Button_Back`/`Button_Forward` pair + the shared `Button_Border`
    /// hover frame (`UIBestiaryTest.AddBackAndForwardButtons`, `:220-255`).
    pub ui_bestiary_page_back: Option<tr_render::SheetRect>,
    pub ui_bestiary_page_forward: Option<tr_render::SheetRect>,
    pub ui_bestiary_page_border: Option<tr_render::SheetRect>,
    /// W4-e23: the 114x28 filter/sort toggle buttons + their shared wide
    /// hover border (`AddSortAndFilterButtons`, `:257-300`).
    pub ui_bestiary_filter_button: Option<tr_render::SheetRect>,
    pub ui_bestiary_sort_button: Option<tr_render::SheetRect>,
    pub ui_bestiary_wide_border: Option<tr_render::SheetRect>,
    /// W4-e23: the 480x150 16x5 tag-icon sheet
    /// (`FilterProviderInfoElement.GetFilterImage`, `:31-39`), the 14x14
    /// rarity stars (`NPCPortraitInfoElement.CreateStarsContainer`,
    /// `:129-142`) and the 31x31 stat/tag panel splice
    /// (`FilterProviderInfoElement.ProvideUIElement`, `:65`).
    pub ui_bestiary_tag_icons: Option<tr_render::SheetRect>,
    pub ui_bestiary_star_light: Option<tr_render::SheetRect>,
    pub ui_bestiary_star_dim: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_panel: Option<tr_render::SheetRect>,
    /// `UI/Bestiary/Portrait_Front`: the info page's portrait backdrop.
    pub ui_bestiary_portrait: Option<tr_render::SheetRect>,
    /// The dedicated single-frame portraits — the `CustomTexturePath` rows
    /// of `NPCID.Sets.NPCBestiaryDrawOffset` (`UnlockableNPCEntryIcon.cs:74-81`),
    /// keyed by vanilla net id (`UI/Bestiary/NPCs/NPC_<id>`).
    pub bestiary_custom_portraits: std::collections::HashMap<i32, tr_render::SheetRect>,
    /// W4-e23 remainder: the biome portrait backdrops — the `MapBG*` sheets
    /// the `CommonTags.SpawnConditions` background providers reference
    /// (`BestiaryDatabaseNPCsPopulator.cs:32-246`), keyed by bare sheet name
    /// (`MapBG1` etc.). The info-page portrait draws the preference-picked
    /// one (`UIBestiaryNPCEntryPortrait.cs:30-41`).
    pub bestiary_backdrops: std::collections::HashMap<&'static str, tr_render::SheetRect>,
    /// The info page's stat icons (`UIBestiaryInfoItemLine`'s
    /// `Stat_HP`/`Stat_Attack`/`Stat_Defense`/`Stat_Knockback`/
    /// `Stat_Copper` sheets).
    pub ui_bestiary_stat_hp: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_attack: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_defense: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_knockback: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_copper: Option<tr_render::SheetRect>,
    /// W4-e23 remainders: the coin row's other three denominations
    /// (`NPCStatsReportInfoElement.cs:179-193`).
    pub ui_bestiary_stat_platinum: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_gold: Option<tr_render::SheetRect>,
    pub ui_bestiary_stat_silver: Option<tr_render::SheetRect>,
    /// The bestiary NPC portrait sheets, parallel to
    /// [`BESTIARY_NPC_SHEET_IDS`] slot for slot: entry `i` is the packed
    /// `NPC_<BESTIARY_NPC_SHEET_IDS[i]>` strip, or `None` when that id's file
    /// was not packed. Derived from the table at build time so the two can
    /// never drift (l8-assets L8-2).
    pub bestiary_npc_sheets: Vec<Option<tr_render::SheetRect>>,
    /// The `NPC_<net_id>` draw sheets (`TextureAssets.Npc[type]`, the sheet
    /// `NPC.SetFrameSize` sizes the frame from, `NPC.cs:17830`), keyed by
    /// vanilla net id. Unlike [`Self::bestiary_npc_sheets`] this carries the
    /// `Hide = true` draw sheets too (e.g. 261/384/595): the live NPC hover
    /// box reads it directly (`ui::world_hover::npc_sprite_cell`).
    pub npc_draw_sheets: std::collections::HashMap<u16, tr_render::SheetRect>,
    /// `UI/SearchCancel`: the search-bar cancel button (`UIWrappedSearchBar.cs:145`).
    pub ui_search_cancel: Option<tr_render::SheetRect>,
    /// `UI/ButtonBacking`, `UI/Camera_4`, `UI/Camera_7`: the F5
    /// `UIWorldGenDebug` pass-row snapshot button (`UIWorldGenDebug.cs:472-515`)
    /// — the button base and its two icon states (A08-0020).
    pub ui_button_backing: Option<tr_render::SheetRect>,
    pub ui_camera_4: Option<tr_render::SheetRect>,
    pub ui_camera_7: Option<tr_render::SheetRect>,
    /// A09-0172 — `TextureAssets.Camera[0..8]` (`Images/UI/Camera_0..7`,
    /// `AssetInitializer.cs:600-603`): the capture toolbar glyphs
    /// (`CaptureInterface.cs:1216-1242`).
    pub capture_camera: [Option<tr_render::SheetRect>; 8],
    /// `UI/Achievements`: the 8-per-row 64 px icons (index
    /// `RegisterIconIndex`), the locked column at +528 px
    /// (`UIAchievementListItem._iconFrameLocked`).
    pub ach_icons: Option<tr_render::SheetRect>,
    /// `UI/Achievement_Borders`: the icon's frame, drawn 4 px out on both axes.
    pub ach_borders: Option<tr_render::SheetRect>,
    /// A08-0016 — `UI/Achievement_Borders_MouseHover`: the advisor's
    /// small-card (`scale <= 0.5`) hover frame, drawn 8 px out on both axes
    /// (`UI/AchievementAdvisor.cs:150-156,163`).
    pub ach_borders_hover_fat: Option<tr_render::SheetRect>,
    /// A08-0016 — `UI/Achievement_Borders_MouseHoverThin`: the advisor's
    /// large-card (`scale > 0.5`) hover frame, drawn 5 px out
    /// (`UI/AchievementAdvisor.cs:152-156,163`).
    pub ach_borders_hover_thin: Option<tr_render::SheetRect>,
    /// `UI/Achievement_InnerPanelTop`: the 2/2/2 px splices behind the name.
    pub ach_inner_top: Option<tr_render::SheetRect>,
    /// `UI/Achievement_InnerPanelBottom`: the 6/7/6 px splices behind the
    /// description (the large variant wins while `_large`).
    pub ach_inner_bottom: Option<tr_render::SheetRect>,
    /// `UI/Achievement_InnerPanelBottom_Large`.
    pub ach_inner_bottom_large: Option<tr_render::SheetRect>,
    /// `UI/Achievement_Categories`: the four 32 px category frames at a
    /// 34 px stride, off row 0 / on row 34.
    pub ach_categories: Option<tr_render::SheetRect>,
    /// `Images/Text_Back`: the chat input strip (`Main.cs:40947-40976`).
    pub ui_text_back: Option<tr_render::SheetRect>,
    /// `Images/UI/Glyphs_0` (`TextureAssets.TextGlyph[0]`,
    /// `AssetInitializer.cs:584-586`): the `25 x 3` chat glyph grid
    /// (`GlyphTagHandler.cs:140-141`).
    pub ui_glyph_sheet: Option<tr_render::SheetRect>,
    /// `Images/Chat` (`TextureAssets.Chat`, `AssetInitializer.cs:868`):
    /// the town-NPC hover bubble (`Main.DrawNPCChatBubble`,
    /// `Main.cs:43135-43161`).
    pub ui_chat_bubble: Option<tr_render::SheetRect>,
    /// `Images/Chat_Back` (`TextureAssets.ChatBack`,
    /// `AssetInitializer.cs:870`): the dialogue panel's top/bottom
    /// splices (`NPCChatPanel.cs:71-72`).
    pub ui_chat_back: Option<tr_render::SheetRect>,
    /// `Images/Chat2` (`TextureAssets.Chat2`, `AssetInitializer.cs:869`):
    /// the placed-sign bubble (`Main.DrawInterface_19_SignTileBubble`,
    /// `Main.cs:45739-45760`). W4-f22.
    pub ui_sign_bubble: Option<tr_render::SheetRect>,
    /// `Images/UI/NPCHappiness` (`TextureAssets.NPCHappiness`,
    /// `Main.cs:41792`): the shop happiness icon strip — 4 horizontal
    /// frames, the band rides `currentShoppingSettings.PriceAdjustment`
    /// (`:41794`).
    pub ui_npc_happiness: Option<tr_render::SheetRect>,
    /// `Images/TownNPCs/Portraits/Portrait_Window`
    /// (`TextureAssets.NpcPortraitBackground`, `AssetInitializer.cs:955`):
    /// the chat portrait's backdrop (`Main.DrawNPCPortrait`,
    /// `Main.cs:40338`/`:40373`).
    pub npc_portrait_background: Option<tr_render::SheetRect>,
    /// The per-NPC chat-portrait sheets (`NPCID.Sets.NPCPortraits`,
    /// `NPCID.cs:216-391`) keyed by sheet name (`Portrait_Merchant`,
    /// `Portrait_Merchant_shimmer`, … — `ui::chat_portrait` resolves the
    /// provider's name). The Detailed arm draws them (`Main.cs:40377`).
    pub chat_portraits: std::collections::HashMap<String, tr_render::SheetRect>,
    /// `Images/Extra_48`: the emote sheet (`EmoteBubble.Draw`, `:209`).
    pub ui_emote_sheet: Option<tr_render::SheetRect>,
    /// `Images/UI/EmoteBubbleBorder`: the emote wheel cell's 36x30 border
    /// (`EmoteButton._textureBorder`, `EmoteButton.cs:25`) — black idle,
    /// `Main.OurFavoriteColor` hovered (`DrawSelf`, `:62-69`).
    pub ui_emote_border: Option<tr_render::SheetRect>,
    /// `Images/Hue`: the hue gradient row of the colour menus (`Main.cs:51141`).
    pub ui_hue: Option<tr_render::SheetRect>,
    /// `Images/ColorBar`: the value-bar / sat-lum-alpha track
    /// (`IngameOptions.cs:1539`), 178x16.
    pub ui_color_bar: Option<tr_render::SheetRect>,
    /// `Images/ColorBlip`: the 2x8 gradient segment (`IngameOptions.cs:1552`).
    pub ui_color_blip: Option<tr_render::SheetRect>,
    /// `Images/ColorSlider`: the 11x25 slider knob (`IngameOptions.cs:1566`).
    pub ui_color_slider: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[7,8,9,10,11,12,79]` — the invasion progress bar's
    /// icon sheets, indexed by [`INVASION_ICON_EXTRAS`] (`Main.cs:49071-49115`).
    pub invasion_icons: [Option<tr_render::SheetRect>; 7],
    /// `Images/UI/Slider_Highlight`: the hover overlay — `TextureAssets.ColorHighlight`
    /// (`AssetInitializer.cs:654`; NOT `Images/ColorHighlight`), 178x16.
    pub ui_slider_highlight: Option<tr_render::SheetRect>,
    /// A08-0013 — `Images/HairStyleBack`: the Stylist hair window's panel
    /// (`TextureAssets.HairStyleBack`, `AssetInitializer.cs:863`), 534x198.
    pub hair_style_back: Option<tr_render::SheetRect>,
    /// A08-0013 — `Images/RecLeft`: `TextureAssets.ScrollLeftButton`
    /// (`AssetInitializer.cs:613`), 16x16 — the hair grid's left arrow.
    pub rec_left: Option<tr_render::SheetRect>,
    /// A08-0013 — `Images/RecRight`: `TextureAssets.ScrollRightButton`
    /// (`AssetInitializer.cs:614`), 16x16 — the hair grid's right arrow.
    pub rec_right: Option<tr_render::SheetRect>,
    /// `Images/UI/TitleLinkButtons` (`Main.TitleLinks`,
    /// `LinkButtonsInitializer.cs:13-40`): the 8x2 title-screen social-button
    /// sheet of `Main.DrawSocialMediaButtons` (`Main.cs:53465-53474`).
    pub ui_title_link_buttons: Option<tr_render::SheetRect>,
    // --- P6 front-end sheets (the character/world select + creation screens) ---
    /// P6 card buttons (`UICharacterListItem.cs:52-60`): Play,
    /// FavoriteActive, FavoriteInactive, Rename, Delete, 22x22 each. The
    /// cloud pair is loaded separately for completeness but unused:
    /// `SocialAPI.Cloud == null` (plan §J.2).
    ///
    /// Index 5 is the world card's seed button (`UI/ButtonSeed`,
    /// `UIWorldListItem.cs:126-136` — the `uIImageButton4` the C# creates only
    /// when `_data.WorldGeneratorVersion != 0L`). It is APPENDED rather than
    /// placed in its C# row position (after the favourite, before rename) so
    /// the five established `ui::cards::button_sheet` indices keep their
    /// sheets; drawing it is the caller's `WorldGeneratorVersion` gate.
    pub card_buttons: [Option<tr_render::SheetRect>; 6],
    /// `UI/ButtonCloudActive` / `ButtonCloudInactive` (unused — no cloud saves).
    pub card_cloud: [Option<tr_render::SheetRect>; 2],
    /// `UI/Divider` 8x4 (`UICharacterListItem.cs:52`).
    pub ui_divider: Option<tr_render::SheetRect>,
    /// `UI/Workshop/IssueButton` (`IssueReportsIndicator.cs:41`) — the
    /// menu-tail issue-report button (W4-d85 FINAL).
    pub ui_issue_button: Option<tr_render::SheetRect>,
    /// `UI/Workshop/IssueButton_Outline` (`IssueReportsIndicator.cs:42`) —
    /// the hover outline over the button.
    pub ui_issue_button_outline: Option<tr_render::SheetRect>,
    /// `UI/InnerPanelBackground` 24x27 — the card info panels (`:53`, `DrawPanel`
    /// `:310-315` splices it 8/8/8/8).
    pub ui_inner_panel: Option<tr_render::SheetRect>,
    /// `UI/PlayerBackground` 59x58 — the card preview backdrop (`UICharacter.cs:45`).
    pub ui_player_background: Option<tr_render::SheetRect>,
    /// `UI/IconCrimson` 60x58 - the plain world-card icon (`AWorldListItem.cs:199`).
    pub ui_world_icon: Option<tr_render::SheetRect>,
    /// K5-10 — every world-card icon variant `GetSeedIcon` can build
    /// (`AWorldListItem.cs:187-200`), keyed by the port sheet name
    /// (`UI/Icon...`; `world_select::seed_icon_name` drops the `Images/`
    /// root before the lookup). `UICyclingImage` walks these by timer.
    pub world_icons: std::collections::HashMap<String, tr_render::SheetRect>,
    /// `UI/IconCompletion` 64x70 (`UIWorldListItem.cs:73`; unused — no Moon Lord data).
    pub ui_icon_completion: Option<tr_render::SheetRect>,
    /// `UI/IconMixedSeed` 22x18 (`:85`; unused — no mixed-seed data).
    pub ui_icon_mixed_seed: Option<tr_render::SheetRect>,
    /// `UI/IconPlayedBefore` 25x28 (`:220`).
    pub ui_icon_played_before: Option<tr_render::SheetRect>,
    /// `UI/IconNewlyGenerated` 24x28 (`:221`; unused — fresh entries only).
    pub ui_icon_newly_generated: Option<tr_render::SheetRect>,
    /// S1-E-17: the loading bar's outer frames — `UIGenProgressBar.cs:34-37`
    /// requests `Images/UI/WorldGen/Outer_{Corrupt,Crimson,Random,Lower}`.
    /// Index order: 0 Corrupt, 1 Crimson, 2 Random, 3 Lower.
    pub worldgen_outer: [Option<tr_render::SheetRect>; 4],
    /// `UI/Bestiary/Icon_Tags_Shadow` 416×130 (16×5 cells of 26 px) — the
    /// worldgen-debug pass-list icons (`UIWorldGenDebug.cs:184-196`,
    /// `GenPassElement.PassIconEntry.FromBestiaryIcon`). W4-f23 closeout 1.
    pub ui_bestiary_tags_shadow: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/CategoryPanel` 44x44 (`UIColoredImageButton.cs:41`).
    pub cc_panel: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/CategoryPanelBorder` 44x44 (`UIColoredImageButton.cs:52`).
    pub cc_panel_border: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/CategoryPanelHighlight` 36x36 (`UIColoredImageButton.cs:45`).
    pub cc_panel_highlight: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/PanelGrayscale` 44x44 (`GroupOptionButton.cs:126`,
    /// `UIDifficultyButton.cs:34`).
    pub cc_panel_gray: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/SmallPanel` 32x32 (`UIColoredImageButton.cs:37`).
    pub cc_small_panel: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/SmallPanelBorder` 32x32 (`UIColoredImageButton.cs:48`).
    pub cc_small_panel_border: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/CharInfo` 30x30 (`UICharacterCreation.cs:765`).
    pub cc_char_info: Option<tr_render::SheetRect>,
    /// W4-d84: the four Workshop-hub button icons
    /// (`UIWorkshopHub.cs:122/136/150/164`): HubWorlds (import),
    /// HubResourcepacks (use), HubPublishWorlds, HubPublishResourcepacks —
    /// the `MakeFancyButton` grid's order (top-left, top-right, bottom-left,
    /// bottom-right).
    pub workshop_hub_icons: [Option<tr_render::SheetRect>; 4],
    /// `UI/Workshop/Publish` (`UIIconTextButton`'s icon,
    /// `UIWorkshopPublishResourcePackListItem.cs:78`).
    pub workshop_publish_icon: Option<tr_render::SheetRect>,
    /// `TextureAssets.Extra[243]` — the Steam-workshop badge the import rows
    /// draw top-right (`UIWorkshopImportWorldListItem.cs:63/:168`).
    pub workshop_icon: Option<tr_render::SheetRect>,
    /// `UI/Workshop/ListBackground` — the publish-info form's `UISlicedImage`
    /// list backing (`AWorkshopPublishInfoState.cs:316-321`, slice 4). K9-6.
    pub workshop_list_background: Option<tr_render::SheetRect>,
    /// `UI/Workshop/DefaultPreviewImage` — the preview plate's default image
    /// (`AWorkshopPublishInfoState.cs:147`). K9-6.
    pub workshop_default_preview: Option<tr_render::SheetRect>,
    /// `UI/Workshop/PublicityPublic` / `FriendsOnly` / `Private` — the three
    /// publicity radio icons (`AWorkshopPublishInfoState.cs:383`, array
    /// order Public, FriendsOnly, Private). K9-6.
    pub workshop_publicity_icons: [Option<tr_render::SheetRect>; 3],
    /// `UI/TexturePackButtons` — the 2x2 toggle/order button frames
    /// (`UIResourcePackSelectionMenu.cs:136-137`, `:187-188`).
    pub texture_pack_buttons: Option<tr_render::SheetRect>,
    /// `UI/DefaultResourcePackIcon` — the atlas fallback icon
    /// (`ResourcePack.CreateIcon`, `IO/ResourcePack.cs:103-111`).
    pub default_pack_icon: Option<tr_render::SheetRect>,
    /// Each directory pack's decoded `icon.png` (`ResourcePackIcon/<folder>`,
    /// packed by `resource_pack::icon_images`). K9-13.
    pub pack_icons: std::collections::HashMap<String, tr_render::SheetRect>,
    /// `UI/CharCreation/HairStyle_Hair` 30x30 (`UICharacterCreation.cs:760`).
    pub cc_hair_style: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/HairStyle_Arrow` 30x30 (`UICharacterCreation.cs:762`).
    pub cc_hair_arrow: Option<tr_render::SheetRect>,
    /// The colour-picker icons 30x30 (`UICharacterCreation.cs:735-742`):
    /// ColorHair, ColorEye, ColorEyeBack, ColorSkin, ColorShirt,
    /// ColorUndershirt, ColorPants, ColorShoes.
    pub cc_colors: [Option<tr_render::SheetRect>; 8],
    /// The middle-texture buttons 20x20 (`UICharacterCreation.cs:406-429`
    /// categories bar, `:1006-1031` HSL menu): Copy, Paste, Randomize.
    pub cc_copy_paste_random: [Option<tr_render::SheetRect>; 3],
    /// `UI/CharCreation/ClothStyleMale` / `ClothStyleFemale` 34x36
    /// (`UICharacterCreation.cs:743,1289`).
    pub cc_cloth_styles: [Option<tr_render::SheetRect>; 2],
    /// `UI/CharCreation/Voice` 26x32 (`:482`).
    pub cc_voice: Option<tr_render::SheetRect>,
    /// W4-e10 — `UI/TexturePackButtons` / `TexturePackButtonsOutline` 64x64
    /// (`:450-451`): the voice prev/next `Frame(2,2,0,1)`/`(1,1)` buttons and
    /// their hover outline.
    pub cc_voice_arrows: Option<tr_render::SheetRect>,
    pub cc_voice_arrows_outline: Option<tr_render::SheetRect>,
    /// `UI/CharCreation/ColorCharacter` 26x238 — the Clothing category's
    /// 7-frame body stack, one 26x34 frame per layer
    /// (`UICharacterCreation.cs:747-759`).
    pub cc_color_character: Option<tr_render::SheetRect>,
    /// A08-0293 — `TextureAssets.Players[variant, part]` pre-resolved once per
    /// atlas (the `CopyVariant` chain + display-doll alias,
    /// `Initializers/PlayerDataInitializer.cs:27-41,115-140`). The creation
    /// previews index this table like the C# static arrays instead of
    /// re-running `format!("Player_{v}_{p}")` + hash lookups every frame.
    pub player_sheets: Vec<[Option<crate::render::BgTex>; 16]>,
    /// A08-0293 — `TextureAssets.PlayerHair[style]` (`Images/Player_Hair_{style+1}`,
    /// `Initializers/AssetInitializer.cs:155-158`), one entry per style.
    pub player_hair_sheets: Vec<Option<crate::render::BgTex>>,
    /// A08-0293 — `TextureAssets.PlayerHairAlt[style]` (`Player_HairAlt_{style+1}`).
    pub player_hair_alt_sheets: Vec<Option<crate::render::BgTex>>,
    /// `UI/WorldCreation/PreviewBorder` 84x84 (`UIWorldCreationPreview.cs:46`).
    pub wc_preview_border: Option<tr_render::SheetRect>,
    /// `UI/WorldCreation/IconRandomName` / `IconRandomSeed` 38x38
    /// (`UIWorldCreation.cs:223,250`).
    pub wc_icons: [Option<tr_render::SheetRect>; 2],
    /// `IconSizeSmall/Medium/Large` 32x32 (`:384`).
    pub wc_size_icons: [Option<tr_render::SheetRect>; 3],
    /// `IconDifficultyCreative/Normal/Expert/Master` 32x32 (`:433`).
    pub wc_difficulty_icons: [Option<tr_render::SheetRect>; 4],
    /// `IconEvilRandom/Corruption/Crimson` 32x32 (`:478`).
    pub wc_evil_icons: [Option<tr_render::SheetRect>; 3],
    /// `PreviewDifficultyNormal1/Expert1/Master1` 76x76 (`UIWorldCreationPreview.cs:48-50`).
    pub wc_preview_bg: [Option<tr_render::SheetRect>; 3],
    /// The bunny overlay 76x76 (`:51-54`): Normal2, Creative2, Expert2, Master2.
    pub wc_preview_bunny: [Option<tr_render::SheetRect>; 4],
    /// `PreviewEvilRandom/Corruption/Crimson` 76x76 (`:55-59`).
    pub wc_preview_evil: [Option<tr_render::SheetRect>; 3],
    /// `PreviewSizeSmall/Medium/Large` 76x76 (`:60-62`).
    pub wc_preview_size: [Option<tr_render::SheetRect>; 3],
    /// W4-d85: the Advanced tab's seed-option icons, in the
    /// `WorldGenerationOptions` registration order
    /// (`AWorldGenerationOption.cs:61`, `UIWorldCreationAdvanced.cs:241-250`).
    pub wc_seed_icons: [Option<tr_render::SheetRect>; 10],
    /// `UI/WorldCreation/Seed_Secret` — the secret-seed button's icon
    /// (`UIWorldCreationAdvanced.cs:182`).
    pub wc_seed_secret: Option<tr_render::SheetRect>,
    /// `UI/VK_Shift` 26x26 (`UIVirtualKeyboard.cs:171`).
    pub vk_shift: Option<tr_render::SheetRect>,
    /// `UI/VK_Backspace` 54x26 (`UIVirtualKeyboard.cs:172`).
    pub vk_backspace: Option<tr_render::SheetRect>,
    /// `UI/Minimap/<style>/MinimapFrame` per `ui::minimap::FRAME_STYLES`
    /// (`MinimapFrameTemplate.cs:30`), indexed by style.
    pub minimap_frames: [Option<tr_render::SheetRect>; 9],
    /// `UI/Minimap/<style>/MinimapButton_{ZoomIn,ZoomOut,Reset}` (`:33-35`), the
    /// index order of `MinimapFrame.cs:189-191` (`BUTTON_*`).
    pub minimap_buttons: [[Option<tr_render::SheetRect>; 3]; 9],
    /// `Images/Map_0..7` (`AssetInitializer.cs:691-694`).
    pub map_icons: [Option<tr_render::SheetRect>; 8],
    /// Frames that do not sit on the 18 px grid (furniture and other important
    /// tiles). Populated lazily; bounded by the number of distinct visible frames.
    pub frame_cache: HashMap<(u16, i16, i16), FrameTex>,
    pub atlas_size: (u32, u32),
}

/// `NPCID.FromNetId`'s 65-entry `NetIdMap` (`ID/NPCID.cs:10451-10460`):
/// index `-id - 1` for a negative `net_id` (the slime/legacy net ids).
const NET_ID_MAP: [u16; 65] = [
    81, 81, 1, 1, 1, 1, 1, 1, 1, 1,
    6, 6, 31, 31, 77, 42, 42, 176, 176, 176,
    176, 173, 173, 183, 183, 3, 3, 132, 132, 186,
    186, 187, 187, 188, 188, 189, 189, 190, 191, 192,
    193, 194, 2, 200, 200, 21, 21, 201, 201, 202,
    202, 203, 203, 223, 223, 231, 231, 232, 232, 233,
    233, 234, 234, 235, 235,
];

impl Lookups {
    /// The cursor-override sheet for a `Main.cursorOverride` id
    /// (`Main.cs:46435-46476`): 2 the chat-share grab cursor
    /// (`UI/ItemSlot.cs:583-586`), 3 favourite, 6 trash, 7 unequip/backpack,
    /// 8 from-chest, 9 to-chest, 10 sell. Ids 4/5 are not override ids;
    /// anything else answers `None`. W4-e19.
    pub fn cursor_override(&self, id: i32) -> Option<tr_render::SheetRect> {
        // Id 2 is the raw `TextureAssets.Cursors[2]` slot, not one of the
        // collapsed override rows below.
        if id == 2 {
            return self.cursor[2];
        }
        let slot = match id {
            3 => 0,
            6 => 1,
            7 => 2,
            8 => 3,
            9 => 4,
            10 => 5,
            _ => return None,
        };
        self.cursor_overrides[slot]
    }

    /// The bestiary NPC sheet's slot in `bestiary_npc_sheets` for a vanilla
    /// net id — `BESTIARY_NPC_SHEET_IDS` is the parallel order table (the
    /// ui's portraits derive their sheet from the entry's `net_id` this
    /// way instead of a hand-maintained index table).
    pub fn bestiary_sheet_index(&self, net_id: u16) -> Option<usize> {
        // `NPCID.FromNetId` (`ID/NPCID.cs:12478-12485`, the 65-entry
        // `NetIdMap` at `:10451-10460`): `if (id < 0) return NetIdMap[-id - 1]`.
        // `entry_sheet` passes `entry.net_id as u16`, so unwind that
        // two's-complement here for every id in -65..=-1 (`0xFFBF..=0xFFFF`).
        let net_id = if net_id >= 0xFFBF {
            NET_ID_MAP[(0xFFFFu16 - net_id) as usize]
        } else {
            net_id
        };
        let slot = BESTIARY_NPC_SHEET_IDS.iter().position(|&id| id == net_id)?;
        self.bestiary_npc_sheets.get(slot).and_then(|s| s.as_ref().map(|_| slot))
    }

    /// The biome portrait backdrop sheet for a bare `MapBG*` name (the
    /// `portrait_backdrop` pick's output). W4-e23 remainder.
    pub fn map_bg_sheet(&self, name: &str) -> Option<&tr_render::SheetRect> {
        self.bestiary_backdrops.get(name)
    }

    pub fn build(
        atlas: &tr_render::Atlas,
        tile_names: impl Iterator<Item = (u16, String)>,
        wall_names: impl Iterator<Item = (u16, String)>,
        ui_font: Option<UiFont>,
        item_font: Option<UiFont>,
        death_font: Option<UiFont>,
        combat_text_font: Option<UiFont>,
        combat_crit_font: Option<UiFont>,
    ) -> Self {
        // A08-0293 — one-time `BgTex` resolver for the pre-cached player/hair
        // sheet tables (same uv/w/h arithmetic as `ui::char_creation::sheet_tex`).
        let bg_tex = |name: &str| -> Option<crate::render::BgTex> {
            atlas.sheet(name).map(|r| crate::render::BgTex {
                uv: [
                    r.x as f32 / atlas.width as f32,
                    r.y as f32 / atlas.height as f32,
                    (r.x + r.width) as f32 / atlas.width as f32,
                    (r.y + r.height) as f32 / atlas.height as f32,
                ],
                w: r.width as f32,
                h: r.height as f32,
            })
        };
        let mut me = Self {
            tiles: vec![None; tr_core::tiledata::TILE_COUNT],
            tile_rects: vec![None; tr_core::tiledata::TILE_COUNT],
            walls: vec![None; tr_core::tiledata::WALL_COUNT],
            foliage: vec![None; 32],
            clouds: vec![None; 42],
            liquids: vec![None; 15],
            liquid_slopes: vec![None; 15],
            liquid_parts: vec![None; 15],
            waterfalls: [None; tr_core::waterfall::MAX_TYPES],
            flames: std::array::from_fn(|i| atlas.sheet(&format!("Flame_{i}")).copied()),
            glow_sheets: GLOW_SHEET_NAMES
                .iter()
                .filter_map(|n| atlas.sheet(n).map(|r| (*n, *r)))
                .collect(),
            ambience: HashMap::new(),
            slime_sky_sheets: std::array::from_fn(|i| {
                atlas
                    .sheet(&format!("Misc/Sky_Slime_{}", i + 1))
                    .map(|r| crate::render::BgTex {
                        uv: [
                            r.x as f32 / atlas.width as f32,
                            r.y as f32 / atlas.height as f32,
                            (r.x + r.width) as f32 / atlas.width as f32,
                            (r.y + r.height) as f32 / atlas.height as f32,
                        ],
                        w: r.width as f32,
                        h: r.height as f32,
                    })
            }),
            frame_cache: HashMap::new(),
            missing_tiles: std::collections::BTreeSet::new(),
            missing_walls: std::collections::BTreeSet::new(),
            rain: atlas.sheet("Rain").copied(),
            dust: atlas.sheet("Dust").copied(),
            shuriken: atlas.sheet("Projectile_3").copied(),
            fishing_line: atlas.sheet("FishingLine").copied(),
            // W4-g82 — the coil chain sheets (the `glow_sheets` keyed-name
            // precedent); a missing file leaves the link undrawn, like
            // the C#'s lazy load never resolving.
            coil_chains: ["Chain16", "Chain38", "Chain39", "Chains_4", "Chains_5", "Chains_6", "Chains_7"]
                .iter()
                .filter_map(|n| atlas.sheet(n).map(|r| (*n, *r)))
                .collect(),
            // The same prefix scan as `item_icons` — an id whose texture
            // file never made the atlas simply stays absent.
            yoyo_sprites: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    let id = name.strip_prefix("Projectile_")?.parse::<u16>().ok()?;
                    if crate::yoyo_string::is_yoyo_sprite(id) {
                        Some((id, *rect))
                    } else {
                        None
                    }
                })
                .collect(),
            // `TextureAssets.Projectile[type]` for every kind the port spawns
            // (`ProjectileID`'s table, `spawnable_kinds`): an id whose texture
            // file never made the atlas simply stays absent, like `item_icons`
            // — the shuriken stand-in covers it.
            proj_sheets: crate::projectile::spawnable_kinds()
                .into_iter()
                .filter_map(|k| {
                    atlas
                        .sheet(&format!("Projectile_{k}"))
                        .copied()
                        .map(|r| (k, r))
                })
                .collect(),
            // Every `Gore_<id>` sheet that made it into the atlas, keyed by
            // the parsed id (`AssetInitializer.cs:438-441` names them
            // `Images/Gore_<l>`) — the same prefix scan as `item_icons`; an
            // id without a texture file never registers, so `DrawGore`
            // skips it like the lazy `LoadGore` never resolving.
            gore_sheets: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    let id = name.strip_prefix("Gore_")?.parse::<u16>().ok()?;
                    Some((id, *rect))
                })
                .collect(),
            coins: [71, 72, 73, 74].map(|i| atlas.sheet(&format!("Item_{i}")).copied()),
            // W4-f29 fix F4: the revenge markers' 1x8 animation strips.
            coin_anim: [0, 1, 2, 3].map(|i| atlas.sheet(&format!("Coin_{i}")).copied()),
            ui_back: atlas.sheet("Inventory_Back").copied(),
            ui_back_sel: atlas.sheet("Inventory_Back14").copied(),
            ui_back20: atlas.sheet("Inventory_Back20").copied(),
            ui_back_hotbar: atlas.sheet("Inventory_Back9").copied(),
            ui_back10: atlas.sheet("Inventory_Back10").copied(),
            ui_back11: atlas.sheet("Inventory_Back11").copied(),
            ui_back15: atlas.sheet("Inventory_Back15").copied(),
            npc_heads: (0..crate::ui::housing::HEAD_COUNT)
                .map(|h| atlas.sheet(&format!("NPC_Head_{h}")).copied())
                .collect(),
            map_death: atlas.sheet("MapDeath").copied(),
            extra_173: atlas.sheet("Extra_173").copied(),
            extra_175: atlas.sheet("Extra_175").copied(),
            extra_176: atlas.sheet("Extra_176").copied(),
            npc_boss_heads: (0..40)
                .map(|h| atlas.sheet(&format!("NPC_Head_Boss_{h}")).copied())
                .collect(),
            black_tile: atlas.sheet("Black_Tile").copied(),
            ui_quickicon1: atlas.sheet("UI/UI_quickicon1").copied(),
            ui_font,
            item_font,
            death_font,
            combat_text_font,
            combat_crit_font,
            logo: atlas.sheet("Logo").map(|r| {
                (
                    uv_rect(r, (atlas.width, atlas.height), 0, 0, r.width, r.height),
                    r.width as f32,
                    r.height as f32,
                )
            }),
            logo2: atlas.sheet("Logo2").map(|r| {
                (
                    uv_rect(r, (atlas.width, atlas.height), 0, 0, r.width, r.height),
                    r.width as f32,
                    r.height as f32,
                )
            }),
            logo5: atlas.sheet("Logo5").map(|r| {
                (
                    uv_rect(r, (atlas.width, atlas.height), 0, 0, r.width, r.height),
                    r.width as f32,
                    r.height as f32,
                )
            }),
            logo6: atlas.sheet("Logo6").map(|r| {
                (
                    uv_rect(r, (atlas.width, atlas.height), 0, 0, r.width, r.height),
                    r.width as f32,
                    r.height as f32,
                )
            }),
            // Every `Item_<id>` sheet that made it into the atlas, keyed by the
            // parsed id (`AssetInitializer.cs:427` names them
            // `Images/Item_<i>`), plus the `TextureCopyLoad` aliases resolved
            // to their source rect (`AssetInitializer.cs:420-424`). An id
            // without a texture file stays absent unless it aliases one, so the
            // draw code's coin/wall/tile fallbacks (`item.rs`) stay reachable;
            // the map content is iteration-order independent, so building it
            // from the sheets HashMap keeps runs reproducible.
            item_icons: {
                let mut icons: HashMap<u16, tr_render::SheetRect> = atlas
                    .sheets
                    .iter()
                    .filter_map(|(name, rect)| {
                        Some((name.strip_prefix("Item_")?.parse::<u16>().ok()?, *rect))
                    })
                    .collect();
                apply_texture_copy_load(&mut icons);
                icons
            },
            buff_icons: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    Some((name.strip_prefix("Buff_")?.parse::<u16>().ok()?, *rect))
                })
                .collect(),
            map_spawn: atlas.sheet("UI/SpawnPoint").copied(),
            map_spawn_bed: atlas.sheet("UI/SpawnBed").copied(),
            map_ping: atlas.sheet("UI/MapPing").copied(),
            extra_182: atlas.sheet("Extra_182").copied(),
            extra_282: atlas.sheet("Extra_282").copied(),
            extra_299: atlas.sheet("Extra_299").copied(),
            lantern_sky: atlas.sheet("Extra_134").copied(),
            extra_305: atlas.sheet("Extra_305").copied(),
            extra_255: atlas.sheet("Extra_255").copied(),
            extra_256: atlas.sheet("Extra_256").copied(),
            extra_257: atlas.sheet("Extra_257").copied(),
            wire: atlas.sheet("Wires").copied(),
            extra_258: atlas.sheet("Extra_258").copied(),
            extra_308: atlas.sheet("Extra_308").copied(),
            info_icon_13: atlas.sheet("UI/InfoIcon_13").copied(),
            block_replace_0: atlas.sheet("UI/BlockReplace_0").copied(),
            extra_211: atlas.sheet("Extra_211").copied(),
            extra_259: atlas.sheet("Extra_259").copied(),
            loadout_share_badges: std::array::from_fn(|i| {
                atlas.sheet(&format!("Extra_{}", 310 + i)).copied()
            }),
            extra_49: atlas.sheet("Extra_49").copied(),
            extra_98: atlas.sheet("Extra_98").copied(),
            extra_balloons: [69, 70, 71].map(|i| atlas.sheet(&format!("Extra_{i}")).copied()),
            extra_72: atlas.sheet("Extra_72").copied(),
            extra_250: atlas.sheet("Extra_250").copied(),
            extra_263: atlas.sheet("Extra_263").copied(),
            extra_66: atlas.sheet("Extra_66").copied(),
            kite_tails: [103u16, 104, 132, 133, 135, 136, 137, 138, 139, 140, 144, 145, 146, 147, 148]
                .iter()
                .filter_map(|&id| atlas.sheet(&format!("Extra_{id}")).map(|r| (id, *r)))
                .collect(),
            flame_ring: atlas.sheet("FlameRing").copied(),
            moon_explosion: MOON_EXPLOSION_SHEETS.map(|name| atlas.sheet(name).copied()),
            sunflare_lens: SUNFLARE_LENS_SHEETS.map(|name| atlas.sheet(name).copied()),
            ui_heart: atlas.sheet("Heart").copied(),
            ui_heart2: atlas.sheet("Heart2").copied(),
            ui_bubble: atlas.sheet("Bubble").copied(),
            ui_flame: atlas.sheet("Flame").copied(),
            ui_health_bar1: atlas.sheet("HealthBar1").copied(),
            ui_health_bar2: atlas.sheet("HealthBar2").copied(),
            ui_boss_bar: atlas.sheet("UI/UI_BossBar").copied(),
            ui_boss_head: atlas.sheet("NPC_Head_Boss_7").copied(),
            cursor: [0, 1, 2].map(|i| atlas.sheet(&format!("UI/Cursor_{i}")).copied()),
            cursor_overrides: [3, 6, 7, 8, 9, 10]
                .map(|i| atlas.sheet(&format!("UI/Cursor_{i}")).copied()),
            wire_ui: std::array::from_fn(|i| atlas.sheet(&format!("UI/Wires_{i}")).copied()),
            builder_acc: atlas.sheet("UI/BuilderIcons").copied(),
            cursor_thick: atlas.sheet("UI/Cursor_11").copied(),
            cursor_thick_smart: atlas.sheet("UI/Cursor_12").copied(),
            cursor_gamepad: atlas.sheet("UI/Cursor_15").copied(),
            cursor_gamepad_smart: atlas.sheet("UI/Cursor_13").copied(),
            cursor_gamepad_smart_select: atlas.sheet("UI/Cursor_17").copied(),
            ui_mana: atlas.sheet("Mana").copied(),
            // A08-0017 — every packed `UI/PlayerResourceSets/...` sheet
            // (`FancyClassic` + `HorizontalBars`), the same prefix scan as
            // `item_icons`/`buff_icons`.
            resource_sets: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    name.strip_prefix("UI/PlayerResourceSets/")
                        .map(|_| (name.clone(), *rect))
                })
                .collect(),
            ui_inv_bg13: atlas.sheet("Inventory_Back13").copied(),
            one_drop_logo: atlas.sheet("OneDropLogo").copied(),
            ui_back3: atlas.sheet("Inventory_Back3").copied(),
            ui_back4: atlas.sheet("Inventory_Back4").copied(),
            ui_back5: atlas.sheet("Inventory_Back5").copied(),
            ui_back2: atlas.sheet("Inventory_Back2").copied(),
            ui_back19: atlas.sheet("Inventory_Back19").copied(),
            ui_back6: atlas.sheet("Inventory_Back6").copied(),
            ui_back7: atlas.sheet("Inventory_Back7").copied(),
            ui_back8: atlas.sheet("Inventory_Back8").copied(),
            ui_back12: atlas.sheet("Inventory_Back12").copied(),
            ui_trash: atlas.sheet("Trash").copied(),
            ui_cd: atlas.sheet("CoolDown").copied(),
            extra_130: atlas.sheet("Extra_130").copied(),
            ui_equip_glyph: atlas.sheet("Extra_54").copied(),
            ui_defense_shield: atlas.sheet("Extra_58").copied(),
            ui_tick_on: atlas.sheet("Inventory_Tick_On").copied(),
            ui_tick_off: atlas.sheet("Inventory_Tick_Off").copied(),
            chest_stack: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/ChestStack_{i}")).copied()
            }),
            inventory_sort: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/Sort_{i}")).copied()
            }),
            house_banner: atlas.sheet("UI/House_Banner").copied(),
            golf_swing_bar_panel: atlas.sheet("UI/GolfSwingBarPanel").copied(),
            golf_swing_bar_fill: atlas.sheet("UI/GolfSwingBarFill").copied(),
            golf_ball_arrow: atlas.sheet("UI/GolfBall_Arrow").copied(),
            golf_ball_arrow_shadow: atlas.sheet("UI/GolfBall_Arrow_Shadow").copied(),
            eye_laser_small: atlas.sheet("Eye_Laser_Small").copied(),
            golf_ball_outline: atlas.sheet("Misc/GolfBallOutline").copied(),
            cursor_capture: [4, 5].map(|i| atlas.sheet(&format!("UI/Cursor_{i}")).copied()),
            hb_lock: [0, 1].map(|i| atlas.sheet(&format!("Lock_{i}")).copied()),
            block_replace: atlas.sheet("UI/BlockReplace_0").copied(),
            torch_biome: atlas.sheet("Extra_211").copied(),
            ui_back18: atlas.sheet("Inventory_Back18").copied(),
            ui_back24: atlas.sheet("Inventory_Back24").copied(),
            ui_back21: atlas.sheet("Inventory_Back21").copied(),
            ui_back22: atlas.sheet("Inventory_Back22").copied(),
            ui_panel_bg: atlas.sheet("UI/PanelBackground").copied(),
            ui_panel_border: atlas.sheet("UI/PanelBorder").copied(),
            ui_settings_inputs: atlas.sheet("UI/Settings_Inputs").copied(),
            ui_settings_inputs_border: atlas.sheet("UI/Settings_Inputs_Border").copied(),
            ui_settings_inputs_2: atlas.sheet("UI/Settings_Inputs_2").copied(),
            ui_settings_inputs_2_border: atlas.sheet("UI/Settings_Inputs_2_Border").copied(),
            ui_settings_panel: atlas.sheet("UI/Settings_Panel").copied(),
            ui_settings_toggle: atlas.sheet("UI/Settings_Toggle").copied(),
            ui_separator: atlas.sheet("UI/CharCreation/Separator1").copied(),
            ui_scrollbar: atlas.sheet("UI/Scrollbar2").copied(),
            ui_scrollbar_blue: atlas.sheet("UI/Scrollbar").copied(),
            ui_scrollbar_inner: atlas.sheet("UI/ScrollbarInner").copied(),
            ui_craft_icon: atlas.sheet("UI/Craft").copied(),
            craft_toggles: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/Craft_Toggle_{i}")).copied()
            }),
            chest_craft: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/ChestCraft_{i}")).copied()
            }),
            ui_infinite_icons: atlas.sheet("UI/Creative/Infinite_Icons").copied(),
            ui_infinite_tabs_b2: atlas.sheet("UI/Creative/Infinite_Tabs_B_2").copied(),
            ui_journey_toggle: atlas.sheet("UI/Creative/Journey_Toggle").copied(),
            ui_journey_toggle_hover: atlas.sheet("UI/Creative/Journey_Toggle_MouseOver").copied(),
            ui_infinite_powers: atlas.sheet("UI/Creative/Infinite_Powers").copied(),
            ui_infinite_tabs_b: atlas.sheet("UI/Creative/Infinite_Tabs_B").copied(),
            ui_research_slots: atlas.sheet("UI/Creative/Research_Slots").copied(),
            ui_research_pistons: atlas.sheet("UI/Creative/Research_FramedPistons").copied(),
            ui_research_gears: [
                atlas.sheet("UI/Creative/Research_GearA").copied(),
                atlas.sheet("UI/Creative/Research_GearB").copied(),
                atlas.sheet("UI/Creative/Research_GearC").copied(),
            ],
            ui_research_spark: atlas.sheet("UI/Creative/Research_Spark").copied(),
            ui_bestiary_button: atlas.sheet("UI/Bestiary").copied(),
            ui_emote_button: atlas.sheet("UI/Emotes").copied(),
            ui_reforge: [
                atlas.sheet("UI/Reforge_0").copied(),
                atlas.sheet("UI/Reforge_1").copied(),
            ],
            ui_bestiary_slot_back: atlas.sheet("UI/Bestiary/Slot_Back").copied(),
            ui_bestiary_slot_selection: atlas.sheet("UI/Bestiary/Slot_Selection").copied(),
            ui_bestiary_slot_overlay: atlas.sheet("UI/Bestiary/Slot_Overlay").copied(),
            ui_bestiary_slot_front: atlas.sheet("UI/Bestiary/Slot_Front").copied(),
            ui_bestiary_locked: atlas.sheet("UI/Bestiary/Icon_Locked").copied(),
            ui_bestiary_page_back: atlas.sheet("UI/Bestiary/Button_Back").copied(),
            ui_bestiary_page_forward: atlas.sheet("UI/Bestiary/Button_Forward").copied(),
            ui_bestiary_page_border: atlas.sheet("UI/Bestiary/Button_Border").copied(),
            ui_bestiary_filter_button: atlas.sheet("UI/Bestiary/Button_Filtering").copied(),
            ui_bestiary_sort_button: atlas.sheet("UI/Bestiary/Button_Sorting").copied(),
            ui_bestiary_wide_border: atlas.sheet("UI/Bestiary/Button_Wide_Border").copied(),
            ui_bestiary_tag_icons: atlas.sheet("UI/Bestiary/Icon_Tags_Shadow").copied(),
            ui_bestiary_star_light: atlas.sheet("UI/Bestiary/Icon_Rank_Light").copied(),
            ui_bestiary_star_dim: atlas.sheet("UI/Bestiary/Icon_Rank_Dim").copied(),
            ui_bestiary_stat_panel: atlas.sheet("UI/Bestiary/Stat_Panel").copied(),
            ui_search_icon_blue: atlas.sheet("UI/Bestiary/Button_Search").copied(),
            ui_bestiary_portrait: atlas.sheet("UI/Bestiary/Portrait_Front").copied(),
            // `UnlockableNPCEntryIcon.cs:74-81`: the `CustomTexturePath`
            // assets, one single-frame portrait per id (the 25 rows the
            // `NPCBestiaryDrawOffset` dictionaries carry).
            bestiary_custom_portraits: [
                7, 10, 13, 39, 87, 95, 98, 113, 115, 117, 127, 134, 245, 259, 260, 395, 398,
                402, 412, 454, 491, 510, 513, 594, 621,
            ]
            .iter()
            .filter_map(|&id| {
                atlas
                    .sheet(&format!("UI/Bestiary/NPCs/NPC_{id}"))
                    .copied()
                    .map(|s| (id, s))
            })
            .collect(),
            bestiary_backdrops: crate::bestiary_tags::TAGS
                .iter()
                .filter_map(|t| t.bg)
                .chain(crate::bestiary_tags::TAGS.iter().filter_map(|t| t.overlay))
                .chain(std::iter::once("MapBG1")) // the Moon Lord provider
                .filter_map(|name| atlas.sheet(name).copied().map(|s| (name, s)))
                .collect(),
            ui_bestiary_stat_hp: atlas.sheet("UI/Bestiary/Stat_HP").copied(),
            ui_bestiary_stat_attack: atlas.sheet("UI/Bestiary/Stat_Attack").copied(),
            ui_bestiary_stat_defense: atlas.sheet("UI/Bestiary/Stat_Defense").copied(),
            ui_bestiary_stat_knockback: atlas.sheet("UI/Bestiary/Stat_Knockback").copied(),
            ui_bestiary_stat_copper: atlas.sheet("UI/Bestiary/Stat_Copper").copied(),
            ui_bestiary_stat_platinum: atlas.sheet("UI/Bestiary/Stat_Platinum").copied(),
            ui_bestiary_stat_gold: atlas.sheet("UI/Bestiary/Stat_Gold").copied(),
            ui_bestiary_stat_silver: atlas.sheet("UI/Bestiary/Stat_Silver").copied(),
            // l8-assets L8-2 - the portrait vec derives from the table, in order.
            // The old hand-appended 563-entry literal drifted from the 441-slot
            // order at index 293 (`NPC_599` vs 484), so every row after it sampled
            // a foreign sheet. Deriving the vec from `BESTIARY_NPC_SHEET_IDS` makes
            // that impossible; a table id with no packed sheet stays `None` (the
            // known portrait backlog), like the C# `DoNotLoad` image before its
            // lazy request (`TileDrawing.cs:531`, `WallDrawing.cs:118`).
            bestiary_npc_sheets: BESTIARY_NPC_SHEET_IDS
                .iter()
                .map(|&id| atlas.sheet(&format!("NPC_{id}")).copied())
                .collect(),
            // Every packed `NPC_<id>` draw sheet, keyed by the vanilla net id
            // (the same prefix scan as `gore_sheets`/`item_icons`). `NPC_Head`
            // names do not parse as u16 and stay out.
            npc_draw_sheets: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    let id = name.strip_prefix("NPC_")?.parse::<u16>().ok()?;
                    Some((id, *rect))
                })
                .collect(),


            ui_search_icon: atlas.sheet("UI/Bestiary/Button_Search_2").copied(),
            ui_search_border: atlas.sheet("UI/Bestiary/Button_Search_Border").copied(),
            ui_search_cancel: atlas.sheet("UI/SearchCancel").copied(),
            ui_button_backing: atlas.sheet("UI/ButtonBacking").copied(),
            ui_camera_4: atlas.sheet("UI/Camera_4").copied(),
            ui_camera_7: atlas.sheet("UI/Camera_7").copied(),
            capture_camera: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/Camera_{i}")).copied()
            }),
            ach_icons: atlas.sheet("UI/Achievements").copied(),
            ach_borders: atlas.sheet("UI/Achievement_Borders").copied(),
            ach_borders_hover_fat: atlas.sheet("UI/Achievement_Borders_MouseHover").copied(),
            ach_borders_hover_thin: atlas
                .sheet("UI/Achievement_Borders_MouseHoverThin")
                .copied(),
            ach_inner_top: atlas.sheet("UI/Achievement_InnerPanelTop").copied(),
            ach_inner_bottom: atlas.sheet("UI/Achievement_InnerPanelBottom").copied(),
            ach_inner_bottom_large: atlas.sheet("UI/Achievement_InnerPanelBottom_Large").copied(),
            ach_categories: atlas.sheet("UI/Achievement_Categories").copied(),
            ui_text_back: atlas.sheet("Text_Back").copied(),
            ui_glyph_sheet: atlas.sheet("UI/Glyphs_0").copied(),
            ui_chat_bubble: atlas.sheet("Chat").copied(),
            ui_chat_back: atlas.sheet("Chat_Back").copied(),
            ui_sign_bubble: atlas.sheet("Chat2").copied(),
            ui_npc_happiness: atlas.sheet("UI/NPCHappiness").copied(),
            npc_portrait_background: atlas.sheet("TownNPCs/Portraits/Portrait_Window").copied(),
            chat_portraits: crate::ui::chat_portrait_data::packed_sheet_names()
                .into_iter()
                .filter_map(|name| {
                    atlas
                        .sheet(&format!("TownNPCs/Portraits/{name}"))
                        .copied()
                        .map(|s| (name, s))
                })
                .collect(),
            ui_emote_sheet: atlas.sheet("Extra_48").copied(),
            ui_emote_border: atlas.sheet("UI/EmoteBubbleBorder").copied(),
            ui_hue: atlas.sheet("Hue").copied(),
            ui_color_bar: atlas.sheet("ColorBar").copied(),
            ui_color_blip: atlas.sheet("ColorBlip").copied(),
            ui_color_slider: atlas.sheet("ColorSlider").copied(),
            invasion_icons: INVASION_ICON_EXTRAS.map(|n| atlas.sheet(n).copied()),
            ui_slider_highlight: atlas.sheet("UI/Slider_Highlight").copied(),
            hair_style_back: atlas.sheet("HairStyleBack").copied(),
            rec_left: atlas.sheet("RecLeft").copied(),
            rec_right: atlas.sheet("RecRight").copied(),
            ui_title_link_buttons: atlas.sheet("UI/TitleLinkButtons").copied(),
            // P6 card buttons (`UICharacterListItem.cs:52-60` — cloud sheets
            // loaded for completeness but unused: SocialAPI.Cloud is null, plan §J.2).
            // Index 5 = `UI/ButtonSeed` (`UIWorldListItem.cs:126-136`); see the
            // field doc for why it is appended instead of row-ordered.
            card_buttons: [
                "UI/ButtonPlay",
                "UI/ButtonFavoriteActive",
                "UI/ButtonFavoriteInactive",
                "UI/ButtonRename",
                "UI/ButtonDelete",
                "UI/ButtonSeed",
            ]
            .map(|n| atlas.sheet(n).copied()),
            card_cloud: ["UI/ButtonCloudActive", "UI/ButtonCloudInactive"]
                .map(|n| atlas.sheet(n).copied()),
            ui_divider: atlas.sheet("UI/Divider").copied(),
            ui_issue_button: atlas.sheet("UI/Workshop/IssueButton").copied(),
            ui_issue_button_outline: atlas.sheet("UI/Workshop/IssueButton_Outline").copied(),
            ui_inner_panel: atlas.sheet("UI/InnerPanelBackground").copied(),
            ui_player_background: atlas.sheet("UI/PlayerBackground").copied(),
            ui_world_icon: atlas.sheet("UI/IconCrimson").copied(),
            world_icons: WORLD_ICON_SHEETS
                .iter()
                .filter_map(|n| atlas.sheet(n).map(|s| ((*n).to_string(), *s)))
                .collect(),
            ui_icon_completion: atlas.sheet("UI/IconCompletion").copied(),
            ui_icon_mixed_seed: atlas.sheet("UI/IconMixedSeed").copied(),
            ui_icon_played_before: atlas.sheet("UI/IconPlayedBefore").copied(),
            ui_icon_newly_generated: atlas.sheet("UI/IconNewlyGenerated").copied(),
            worldgen_outer: [
                atlas.sheet("UI/WorldGen/Outer_Corrupt").copied(),
                atlas.sheet("UI/WorldGen/Outer_Crimson").copied(),
                atlas.sheet("UI/WorldGen/Outer_Random").copied(),
                atlas.sheet("UI/WorldGen/Outer_Lower").copied(),
            ],
            ui_bestiary_tags_shadow: atlas.sheet("UI/Bestiary/Icon_Tags_Shadow").copied(),
            cc_panel: atlas.sheet("UI/CharCreation/CategoryPanel").copied(),
            cc_panel_border: atlas.sheet("UI/CharCreation/CategoryPanelBorder").copied(),
            cc_panel_highlight: atlas
                .sheet("UI/CharCreation/CategoryPanelHighlight")
                .copied(),
            cc_panel_gray: atlas.sheet("UI/CharCreation/PanelGrayscale").copied(),
            cc_small_panel: atlas.sheet("UI/CharCreation/SmallPanel").copied(),
            cc_small_panel_border: atlas.sheet("UI/CharCreation/SmallPanelBorder").copied(),
            cc_char_info: atlas.sheet("UI/CharCreation/CharInfo").copied(),
            workshop_hub_icons: [
                "UI/Workshop/HubWorlds",
                "UI/Workshop/HubResourcepacks",
                "UI/Workshop/HubPublishWorlds",
                "UI/Workshop/HubPublishResourcepacks",
            ]
            .map(|n| atlas.sheet(n).copied()),
            workshop_publish_icon: atlas.sheet("UI/Workshop/Publish").copied(),
            workshop_icon: atlas.sheet("Extra_243").copied(),
            workshop_list_background: atlas
                .sheet("UI/Workshop/ListBackground")
                .copied(),
            workshop_default_preview: atlas
                .sheet("UI/Workshop/DefaultPreviewImage")
                .copied(),
            workshop_publicity_icons: [
                "UI/Workshop/PublicityPublic",
                "UI/Workshop/PublicityFriendsOnly",
                "UI/Workshop/PublicityPrivate",
            ]
            .map(|n| atlas.sheet(n).copied()),
            texture_pack_buttons: atlas.sheet("UI/TexturePackButtons").copied(),
            default_pack_icon: atlas.sheet("UI/DefaultResourcePackIcon").copied(),
            pack_icons: atlas
                .sheets
                .iter()
                .filter_map(|(name, rect)| {
                    name.strip_prefix("ResourcePackIcon/")
                        .map(|folder| (folder.to_string(), *rect))
                })
                .collect(),
            cc_hair_style: atlas.sheet("UI/CharCreation/HairStyle_Hair").copied(),
            cc_hair_arrow: atlas.sheet("UI/CharCreation/HairStyle_Arrow").copied(),
            cc_colors: [
                "UI/CharCreation/ColorHair",
                "UI/CharCreation/ColorEye",
                "UI/CharCreation/ColorEyeBack",
                "UI/CharCreation/ColorSkin",
                "UI/CharCreation/ColorShirt",
                "UI/CharCreation/ColorUndershirt",
                "UI/CharCreation/ColorPants",
                "UI/CharCreation/ColorShoes",
            ]
            .map(|n| atlas.sheet(n).copied()),
            cc_copy_paste_random: [
                "UI/CharCreation/Copy",
                "UI/CharCreation/Paste",
                "UI/CharCreation/Randomize",
            ]
            .map(|n| atlas.sheet(n).copied()),
            cc_cloth_styles: [
                "UI/CharCreation/ClothStyleMale",
                "UI/CharCreation/ClothStyleFemale",
            ]
            .map(|n| atlas.sheet(n).copied()),
            cc_voice: atlas.sheet("UI/CharCreation/Voice").copied(),
            cc_voice_arrows: atlas.sheet("UI/TexturePackButtons").copied(),
            cc_voice_arrows_outline: atlas.sheet("UI/TexturePackButtonsOutline").copied(),
            cc_color_character: atlas.sheet("UI/CharCreation/ColorCharacter").copied(),
            player_sheets: (0..12u8)
                .map(|v| {
                    std::array::from_fn(|part: usize| {
                        bg_tex(&crate::ui::char_creation::player_part_sheet_name(
                            v, part as u8,
                        ))
                    })
                })
                .collect(),
            player_hair_sheets: (0..PLAYER_HAIR_SHEETS)
                .map(|i| bg_tex(&format!("Player_Hair_{}", i + 1)))
                .collect(),
            player_hair_alt_sheets: (0..PLAYER_HAIR_SHEETS)
                .map(|i| bg_tex(&format!("Player_HairAlt_{}", i + 1)))
                .collect(),
            wc_preview_border: atlas.sheet("UI/WorldCreation/PreviewBorder").copied(),
            wc_icons: [
                "UI/WorldCreation/IconRandomName",
                "UI/WorldCreation/IconRandomSeed",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_size_icons: [
                "UI/WorldCreation/IconSizeSmall",
                "UI/WorldCreation/IconSizeMedium",
                "UI/WorldCreation/IconSizeLarge",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_difficulty_icons: [
                "UI/WorldCreation/IconDifficultyCreative",
                "UI/WorldCreation/IconDifficultyNormal",
                "UI/WorldCreation/IconDifficultyExpert",
                "UI/WorldCreation/IconDifficultyMaster",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_evil_icons: [
                "UI/WorldCreation/IconEvilRandom",
                "UI/WorldCreation/IconEvilCorruption",
                "UI/WorldCreation/IconEvilCrimson",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_preview_bg: [
                "UI/WorldCreation/PreviewDifficultyNormal1",
                "UI/WorldCreation/PreviewDifficultyExpert1",
                "UI/WorldCreation/PreviewDifficultyMaster1",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_preview_bunny: [
                "UI/WorldCreation/PreviewDifficultyNormal2",
                "UI/WorldCreation/PreviewDifficultyCreative2",
                "UI/WorldCreation/PreviewDifficultyExpert2",
                "UI/WorldCreation/PreviewDifficultyMaster2",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_preview_evil: [
                "UI/WorldCreation/PreviewEvilRandom",
                "UI/WorldCreation/PreviewEvilCorruption",
                "UI/WorldCreation/PreviewEvilCrimson",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_preview_size: [
                "UI/WorldCreation/PreviewSizeSmall",
                "UI/WorldCreation/PreviewSizeMedium",
                "UI/WorldCreation/PreviewSizeLarge",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_seed_icons: [
                "UI/WorldCreation/Seed_Normal",
                "UI/WorldCreation/Seed_NotTheBees",
                "UI/WorldCreation/Seed_Drunk",
                "UI/WorldCreation/Seed_Celebration",
                "UI/WorldCreation/Seed_TheConstant",
                "UI/WorldCreation/Seed_ForTheWorthy",
                "UI/WorldCreation/Seed_NoTraps",
                "UI/WorldCreation/Seed_Remix",
                "UI/WorldCreation/Seed_Everything",
                "UI/WorldCreation/Seed_Skyblock",
            ]
            .map(|n| atlas.sheet(n).copied()),
            wc_seed_secret: atlas.sheet("UI/WorldCreation/Seed_Secret").copied(),
            vk_shift: atlas.sheet("UI/VK_Shift").copied(),
            vk_backspace: atlas.sheet("UI/VK_Backspace").copied(),
            minimap_frames: std::array::from_fn(|i| {
                atlas
                    .sheet(&format!(
                        "UI/Minimap/{}/MinimapFrame",
                        crate::ui::minimap::FRAME_STYLES[i].name
                    ))
                    .copied()
            }),
            minimap_buttons: std::array::from_fn(|s| {
                let name = crate::ui::minimap::FRAME_STYLES[s].name;
                [
                    crate::ui::minimap::BUTTON_ZOOM_IN,
                    crate::ui::minimap::BUTTON_ZOOM_OUT,
                    crate::ui::minimap::BUTTON_RESET,
                ]
                .map(|b| {
                    atlas
                        .sheet(&format!(
                            "UI/Minimap/{}/MinimapButton_{}",
                            name,
                            ["ZoomIn", "ZoomOut", "Reset"][b]
                        ))
                        .copied()
                })
            }),
            map_icons: std::array::from_fn(|i| atlas.sheet(&format!("Map_{i}")).copied()),
            page_icons: std::array::from_fn(|i| {
                atlas.sheet(&format!("UI/DisplaySlots_{i}")).copied()
            }),
            pvp: [0, 1, 2].map(|i| atlas.sheet(&format!("UI/PVP_{i}")).copied()),
            atlas_size: (atlas.width, atlas.height),
        };
        for (kind, name) in tile_names {
            let Some(rect) = atlas.sheet(&name) else {
                continue;
            };
            // `atlas.rs::build_ref` stores `SheetRect.width = copy_w`, which the
            // defensive oversize-sheet fallback can shrink below the decoded
            // image width; the stored `plain_frame` is still in *image*
            // coordinates, so clamp it to the copied rect or `uv_of` samples
            // past the sheet (a19-assets-build-2).
            let plain = (
                rect.plain_frame.0.min(rect.width.saturating_sub(16) as i16),
                rect.plain_frame.1.min(rect.height.saturating_sub(16) as i16),
            );
            let plain_uv = uv_of(atlas, rect, &name, plain.0, plain.1);
            let plain_opaque = atlas.frame_is_opaque(rect, plain.0, plain.1);
            let cols = rect.width / 18;
            let rows = rect.height / 18;
            let mut frames = Vec::with_capacity((cols * rows) as usize);
            for fy in 0..rows {
                for fx in 0..cols {
                    let px = (fx * 18) as i16;
                    let py = (fy * 18) as i16;
                    frames.push(FrameTex {
                        uv: uv_of(atlas, rect, &name, px, py),
                        opaque: atlas.frame_is_opaque(rect, px, py),
                    });
                }
            }
            if let Some(slot) = me.tiles.get_mut(kind as usize) {
                *slot = Some(TypeTex {
                    sheet: name,
                    plain_uv,
                    plain_opaque,
                    cols,
                    rows,
                    frames,
                });
            }
            // C0226: cache the sheet rect beside the type so per-cell draws
            // do not hash the sheet name through `atlas.sheet(&str)`.
            if let Some(slot) = me.tile_rects.get_mut(kind as usize) {
                *slot = Some(*rect);
            }
        }
        for (wall, name) in wall_names {
            let Some(rect) = atlas.sheet(&name) else {
                continue;
            };
            let mut frames = Vec::with_capacity(WALL_COLS * WALL_ROWS);
            for row in 0..WALL_ROWS {
                for col in 0..WALL_COLS {
                    // `WallDrawing.DrawWalls`: a 32x32 source at the 36 px cell origin,
                    // drawn 8 px up/left of the cell so neighbouring walls join.
                    let fx = col as i16 * 36;
                    let fy = row as i16 * 36;
                    if fx as u32 + 32 > rect.width || fy as u32 + 32 > rect.height {
                        frames.push(None);
                    } else {
                        frames.push(Some(FrameTex {
                            uv: uv_of_size(atlas, rect, &name, fx, fy, 32, 32),
                            opaque: atlas.rect_is_opaque(rect, fx as u32, fy as u32, 32, 32),
                        }));
                    }
                }
            }
            if let Some(slot) = me.walls.get_mut(wall as usize) {
                *slot = Some(WallTex {
                    sheet: name,
                    rect: *rect,
                    frames,
                });
            }
        }
        for style in 0..me.foliage.len() {
            let top = atlas.sheet(&format!("Tree_Tops_{style}"));
            let branch = atlas.sheet(&format!("Tree_Branches_{style}"));
            if let (Some(top), Some(branch)) = (top, branch) {
                me.foliage[style] = Some(FoliageTex {
                    top: *top,
                    branch: *branch,
                });
            }
        }
        for i in 0..me.clouds.len() {
            if let Some(rect) = atlas.sheet(&format!("Cloud_{i}")) {
                me.clouds[i] = Some(CloudTex {
                    uv: uv_rect(rect, me.atlas_size, 0, 0, rect.width, rect.height),
                    w: rect.width as f32,
                    h: rect.height as f32,
                });
            }
        }
        // The ambient-sky creature sheets (`AmbientSky.cs`'s requested
        // textures); keyed by the request name.
        for (name, frames) in AMBIENCE_SHEETS {
            if let Some(rect) = atlas.sheet(name) {
                me.ambience.insert(
                    name,
                    AmbienceTex {
                        uv: uv_rect(rect, me.atlas_size, 0, 0, rect.width, rect.height),
                        w: rect.width as f32,
                        h: rect.height as f32,
                        frames: *frames,
                    },
                );
            }
        }
        for i in 0..me.liquids.len() {
            if let Some(rect) = atlas.sheet(&format!("LiquidSlope_{i}")) {
                me.liquid_slopes[i] = Some(*rect);
            }
            if let Some(rect) = atlas.sheet(&format!("Liquid_{i}")) {
                me.liquid_parts[i] = Some(*rect);
            }
            if let Some(rect) = atlas.sheet(&format!("Misc/water_{i}")) {
                me.liquids[i] = Some(*rect);
            }
        }
        for i in 0..me.waterfalls.len() {
            if let Some(rect) = atlas.sheet(&format!("Waterfall_{i}")) {
                me.waterfalls[i] = Some(*rect);
            }
        }
        me
    }

    /// UV of one 2x40 raindrop frame (`DrawRain`: `frame.X = type * 4`).
    pub fn rain_uv(&self, kind: u8) -> Option<[f32; 4]> {
        let rect = self.rain.as_ref()?;
        let x = kind as i32 * 4;
        if x + 2 > rect.width as i32 {
            return None;
        }
        Some(uv_rect(rect, self.atlas_size, x, 0, 2, 40))
    }

    /// UV of a coin item sprite (0 copper .. 3 platinum).
    pub fn coin_uv(&self, kind: usize) -> Option<[f32; 4]> {
        let rect = self.coins.get(kind)?.as_ref()?;
        Some(uv_rect(
            rect,
            self.atlas_size,
            0,
            0,
            rect.width,
            rect.height,
        ))
    }

    /// One WORLD frame of the coin strip: `_coinOnWorldAnimation` is a
    /// `DrawAnimationVertical(6, 8)` (`Main.cs:1744`), so its `GetFrame`
    /// trims 2 px off the frame height (`DrawAnimationVertical.cs:60-66`) —
    /// unlike the UI `CoinSlot.DrawItemCoin` frame (`coin_anim_uv`).
    pub fn coin_anim_world_uv(
        &self,
        kind: usize,
        frame: i32,
    ) -> Option<([f32; 4], f32, f32)> {
        let rect = self.coin_anim.get(kind)?.as_ref()?;
        let fh = rect.height / 8;
        let h = fh.saturating_sub(2);
        if fh == 0 || frame < 0 || frame >= 8 {
            return None;
        }
        Some((
            uv_rect(
                rect,
                self.atlas_size,
                0,
                frame * fh as i32,
                rect.width,
                h,
            ),
            rect.width as f32,
            h as f32,
        ))
    }

    /// W4-d122: one spin frame of a coin strip — `CoinSlot.DrawItemCoin`'s
    /// `TextureAssets.Coin[coinType - 71].Value.Frame(1, 8, 0, coinFrame)`
    /// (`CoinSlot.cs:254-258`). Returns the UV + the frame's pixel size;
    /// the static `Item_71..74` icon stands in when the strip is absent
    /// (frame 0's whole sheet — the no-animation fallback).
    pub fn coin_anim_uv(&self, kind: usize, frame: i32) -> Option<([f32; 4], f32, f32)> {
        if let Some(rect) = self.coin_anim.get(kind).and_then(|s| s.as_ref()) {
            let fh = rect.height / 8;
            if fh == 0 || frame < 0 || frame >= 8 {
                return None;
            }
            return Some((
                uv_rect(rect, self.atlas_size, 0, frame * fh as i32, rect.width, fh),
                rect.width as f32,
                fh as f32,
            ));
        }
        let rect = self.coins.get(kind)?.as_ref()?;
        Some((
            uv_rect(rect, self.atlas_size, 0, 0, rect.width, rect.height),
            rect.width as f32,
            rect.height as f32,
        ))
    }

    /// The party-hat strip's `column` cell (`Extra_72`, 20 columns × 1 row,
    /// `Main.DrawNPCExtras` `Main.cs:27599`/`:27609-27628`): the UV quad plus the cell's
    /// native size. The 2-px trim (`Width -= 2; Height -= 2`) is the caller's
    /// (the hat draw's `cell`), so this returns the FULL cell.
    pub fn party_hat_cell(&self, column: u32) -> Option<([f32; 4], [f32; 2])> {
        let rect = self.extra_72.as_ref()?;
        let cell_w = rect.width / 20;
        let x = column * cell_w;
        if x + cell_w > rect.width {
            return None;
        }
        Some((
            uv_rect(rect, self.atlas_size, x as i32, 0, cell_w, rect.height),
            [cell_w as f32, rect.height as f32],
        ))
    }

    /// UV and frame size of a projectile sprite - `Main.DrawProjDirect`'s
    /// `num160 = TextureAssets.Projectile[proj.type].Height() / projFrames[proj.type]`
    /// and `y10 = num160 * proj.frame` (`Main.cs:30888-30890`; the matching
    /// `Frame(1, projFrames[proj.type], 0, proj.frame)` form at `:32788`): the
    /// sheet sliced into `frames` equal rows, raw integer division and raw
    /// `frame` (no 1-px floor, no frame-index clamp — a sheet shorter than its
    /// frame count yields a 0-px-tall row and answers `None`). `None` also when
    /// the kind's sheet is not packed (the shuriken fallback covers it).
    pub fn proj_frame(&self, kind: u16, frame: u32) -> Option<([f32; 4], f32, f32)> {
        let rect = self.proj_sheets.get(&kind)?;
        // `proj_frames` defaults to 1 (`Main.cs:8725-8728`), so it is never 0.
        let frames = crate::projectile::proj_frames(kind);
        let h = rect.height / frames;
        if h == 0 {
            // C# draws a 0-px-tall source rect (nothing); the port answers None.
            return None;
        }
        Some((
            uv_rect(rect, self.atlas_size, 0, (frame * h) as i32, rect.width, h),
            rect.width as f32,
            h as f32,
        ))
    }

    /// One cell of `TextureAssets.Extra[257]`'s 3x1 Rubblemaker strip
    /// (`UI/ItemSlot.cs:2543-2562`): `Frame(3, 1, frame)` cuts the width in
    /// three. `frame` is 2 for the small marker (5324), 1 medium (5329),
    /// 0 large (5330). Returns `(uv, cell_w, cell_h)`.
    pub fn extra_257_frame(&self, frame: u32) -> Option<([f32; 4], f32, f32)> {
        let rect = self.extra_257.as_ref()?;
        let cell_w = rect.width / 3;
        if cell_w == 0 || frame >= 3 {
            return None;
        }
        Some((
            uv_rect(
                rect,
                self.atlas_size,
                (frame * cell_w) as i32,
                0,
                cell_w,
                rect.height,
            ),
            cell_w as f32,
            rect.height as f32,
        ))
    }

    /// UV and pixel size of one `Extra_308` row — the shared-loadout marker
    /// (`UI/ItemSlot.cs:2564-2603`): `Frame(1, 4, 0, row)` with the row height
    /// decremented by 1 before the draw (`rectangle.Height--`), while the
    /// origin keeps the FULL row size. Returns `(uv, row_w, full_row_h)`; the
    /// caller draws `row_h - 1` tall.
    pub fn extra_308_frame(&self, row: u32) -> Option<([f32; 4], f32, f32)> {
        let rect = self.extra_308.as_ref()?;
        let row_h = rect.height / 4;
        if row_h == 0 || row >= 4 {
            return None;
        }
        Some((
            uv_rect(
                rect,
                self.atlas_size,
                0,
                (row * row_h) as i32,
                rect.width,
                row_h.saturating_sub(1),
            ),
            rect.width as f32,
            row_h as f32,
        ))
    }

    /// UV of the shuriken projectile/item sprite.
    pub fn shuriken_uv(&self) -> Option<[f32; 4]> {
        let rect = self.shuriken.as_ref()?;
        Some(uv_rect(
            rect,
            self.atlas_size,
            0,
            0,
            rect.width,
            rect.height,
        ))
    }

    /// UV of a representative wall cell, used as the inventory/drop icon.
    pub fn wall_icon_uv(&self, wall: u16) -> Option<[f32; 4]> {
        let tex = self.walls.get(wall as usize)?.as_ref()?;
        // Row 2, column 6 is an interior cell without exposed edges. Frames hold the
        // full 32x32 wall sprite; the icon is its central 16x16.
        let idx = 2 * WALL_COLS + 6;
        let uv = tex.frames.get(idx).and_then(|f| f.as_ref())?.uv;
        let du = (uv[2] - uv[0]) * 0.25;
        let dv = (uv[3] - uv[1]) * 0.25;
        Some([uv[0] + du, uv[1] + dv, uv[2] - du, uv[3] - dv])
    }

    /// UV of an 8x8 `Dust.png` cell.
    pub fn dust_uv(&self, sx: i32, sy: i32, w: u32, h: u32) -> Option<[f32; 4]> {
        let rect = self.dust.as_ref()?;
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// UV of a 16x16 source cell inside `Misc/water_{index}`. The sheet is a
    /// vertical strip of 80 px animation blocks, 3 cells wide.
    pub fn liquid_uv(&self, index: usize, sx: i32, sy: i32, w: u32, h: u32) -> Option<[f32; 4]> {
        let rect = self.liquids.get(index)?.as_ref()?;
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// UV of a `WaterfallManager` source rectangle inside `Waterfall_{texture}`.
    pub fn waterfall_uv(&self, texture: usize, source: [i32; 4]) -> Option<[f32; 4]> {
        let rect = self.waterfalls.get(texture)?.as_ref()?;
        if source[2] <= 0 || source[3] <= 0 {
            return None;
        }
        Some(uv_rect(
            rect,
            self.atlas_size,
            source[0],
            source[1],
            source[2] as u32,
            source[3] as u32,
        ))
    }

    /// UV of a source rectangle inside `Images/Flame_{sheet}` — the tile-flame
    /// sheets share the tile's own frame coordinates
    /// (`TextureAssets.Flames`, `TileDrawing.cs:2745` and peers).
    pub fn flame_uv(&self, sheet: usize, sx: i32, sy: i32, w: u32, h: u32) -> Option<[f32; 4]> {
        let rect = self.flames.get(sheet)?.as_ref()?;
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// UV of a pixel rect inside a named glow sheet (`Images/Glow_{id}` or one
    /// of the named single sheets the `DrawSingleTile_Flames` branches use).
    pub fn glow_uv(&self, name: &str, sx: i32, sy: i32, w: u32, h: u32) -> Option<[f32; 4]> {
        let rect = self.glow_sheets.get(name)?;
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// UV of a whole keyed sheet plus its pixel size (the `value.Frame()`
    /// draws, e.g. the teleporter pulse on `Glow_334`, the Acorn Slingshot's
    /// `Extra_285`).
    pub fn glow_frame_uv(&self, name: &str) -> Option<([f32; 4], f32, f32)> {
        let rect = self.glow_sheets.get(name)?;
        Some((
            uv_rect(rect, self.atlas_size, 0, 0, rect.width, rect.height),
            rect.width as f32,
            rect.height as f32,
        ))
    }

    /// W4-g82 — UV of a whole coil-chain sheet plus its pixel size (the
    /// `DrawProjDirect` chain links draw the FULL sheet,
    /// `Main.cs:29271`/`:29326`/`:29330`/`:29391`'s `Rectangle(0, 0, W, H)` —
    /// the `glow_frame_uv` shape over [`Self::coil_chains`]).
    pub fn coil_chain_uv(&self, name: &str) -> Option<([f32; 4], f32, f32)> {
        let rect = self.coil_chains.get(name)?;
        Some((
            uv_rect(rect, self.atlas_size, 0, 0, rect.width, rect.height),
            rect.width as f32,
            rect.height as f32,
        ))
    }

    /// UV of a partial `Liquid_*` strip (16 px tall, 18 px frame stride).
    pub fn liquid_part_uv(
        &self,
        index: usize,
        sx: i32,
        sy: i32,
        w: u32,
        h: u32,
    ) -> Option<[f32; 4]> {
        let rect = self.liquid_parts.get(index)?.as_ref()?;
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// UV of one source rectangle inside a health-bar sheet (`Hb1`/`Hb2`,
    /// `Images/HealthBar1|2`), the `DrawHealthBar` slices (`Main.cs:22328-22418`).
    pub fn health_bar_uv(
        &self,
        rect: &tr_render::SheetRect,
        sx: i32,
        sy: i32,
        w: u32,
        h: u32,
    ) -> [f32; 4] {
        uv_rect(rect, self.atlas_size, sx, sy, w, h)
    }

    /// UV of a whole HUD sheet.
    pub fn hud_uv(&self, rect: Option<&tr_render::SheetRect>) -> Option<[f32; 4]> {
        let rect = rect?;
        Some(uv_rect(
            rect,
            self.atlas_size,
            0,
            0,
            rect.width,
            rect.height,
        ))
    }

    /// UV and native size of the original `Item_<id>` sprite for a slot kind
    /// (`ItemSlot.Draw` uses the item's own texture at inventory scale).
    pub fn item_icon(&self, id: u16) -> Option<([f32; 4], f32, f32)> {
        let rect = self.item_icons.get(&id)?;
        Some((
            uv_rect(rect, self.atlas_size, 0, 0, rect.width, rect.height),
            rect.width as f32,
            rect.height as f32,
        ))
    }

    /// One vertical `DrawAnimationVertical` frame of `Item_<id>`
    /// (`Utils.Frame(1, rows, 0, frame_y)` — integer division — with the
    /// `height -= 2` trim, `DrawAnimationVertical.cs:60-66`). Returns
    /// `(uv, frame_w, frame_h)`. G1-6's world-drop animation.
    pub fn item_icon_frame(
        &self,
        id: u16,
        frame_y: i32,
        rows: i32,
        trim: i32,
    ) -> Option<([f32; 4], f32, f32)> {
        let rect = self.item_icons.get(&id)?;
        if rows <= 0 || frame_y < 0 {
            return None;
        }
        let fw = rect.width;
        let fh = rect.height / rows as u32;
        let h = fh.saturating_sub(trim.max(0) as u32);
        let sy = (frame_y as u32).saturating_mul(fh);
        Some((
            uv_rect(rect, self.atlas_size, 0, sy as i32, fw, h),
            fw as f32,
            h as f32,
        ))
    }

    /// UV of one `UI_BossBar` row: `Frame(1, 6, 0, row)` (`verticalFrames = 6`,
    /// `BigProgressBarHelper.cs:31-32`), so the row pitch is the sheet height / 6
    /// (`Utils.Frame`, `Utils.cs:1383-1385`), not a hard-coded 58 px.
    pub fn boss_bar_uv(&self, row: u32, sx: u32, sy: u32, w: u32, h: u32) -> Option<[f32; 4]> {
        let rect = self.ui_boss_bar.as_ref()?;
        if row >= 6 {
            return None;
        }
        let row_h = rect.height / 6;
        let fy = row.checked_mul(row_h)?.checked_add(sy)?;
        let fy = i32::try_from(fy).ok()?;
        Some(uv_rect(
            rect,
            self.atlas_size,
            sx as i32,
            fy,
            w,
            h,
        ))
    }

    /// UV rectangle covering a whole raw (non-tiled) sheet, e.g. the sky gradient.
    pub fn sheet_uv(atlas: &tr_render::Atlas, name: &str) -> Option<[f32; 4]> {
        let rect = atlas.sheet(name)?;
        Some([
            rect.x as f32 / atlas.width as f32,
            rect.y as f32 / atlas.height as f32,
            (rect.x + rect.width) as f32 / atlas.width as f32,
            (rect.y + rect.height) as f32 / atlas.height as f32,
        ])
    }

    /// Texture for a tile frame. Non-important tiles almost always sit on the 18 px
    /// grid and hit the dense table; free-form important frames use a small cache.
    pub fn frame_tex(
        &mut self,
        atlas: &tr_render::Atlas,
        kind: u16,
        fx: i16,
        fy: i16,
    ) -> Option<FrameTex> {
        let tt = self.tiles.get(kind as usize)?.as_ref()?;
        if fx >= 0 && fy >= 0 && fx % 18 == 0 && fy % 18 == 0 {
            let cx = (fx / 18) as u32;
            let cy = (fy / 18) as u32;
            if cx < tt.cols && cy < tt.rows {
                return tt.frames.get((cy * tt.cols + cx) as usize).copied();
            }
        }
        if let Some(f) = self.frame_cache.get(&(kind, fx, fy)) {
            return Some(*f);
        }
        let rect = atlas.sheet(&tt.sheet)?;
        let frame = FrameTex {
            uv: uv_of(atlas, rect, &tt.sheet, fx, fy),
            opaque: atlas.frame_is_opaque(rect, fx, fy),
        };
        // a19-assets-uv-2 — `uv_of_size` clamped an out-of-rect frame; do not
        // persist the clamped UV for the session, so a later lookup of the
        // same key re-derives it instead of pinning the degraded rect.
        if fx.max(0) as u32 + 16 <= rect.width && fy.max(0) as u32 + 16 <= rect.height {
            self.frame_cache.insert((kind, fx, fy), frame);
        }
        Some(frame)
    }

    /// Fallback texture for a tile type (plain interior frame).
    pub fn plain_tex(&self, kind: u16) -> Option<FrameTex> {
        let tt = self.tiles.get(kind as usize)?.as_ref()?;
        Some(FrameTex {
            uv: tt.plain_uv,
            opaque: tt.plain_opaque,
        })
    }

    /// UV of any source rectangle inside a tile type's sheet. Tree trunks are 20x20
    /// sprites on a 22 px grid, so they cannot use the 16x16 block-frame table.
    pub fn rect_uv(
        &self,
        _atlas: &tr_render::Atlas,
        kind: u16,
        fx: i16,
        fy: i16,
        w: u32,
        h: u32,
    ) -> Option<FrameTex> {
        let _tt = self.tiles.get(kind as usize)?.as_ref()?;
        // C0226 (AUDIT-5): C# `DrawSingleTile` draws through the ready
        // `TextureAssets.Tile[type].Value` reference, never a per-cell sheet
        // lookup by name. Use the rect cached at `Lookups::build`.
        let rect = self.tile_rects.get(kind as usize)?.as_ref()?;
        let uv = uv_rect(rect, self.atlas_size, fx as i32, fy as i32, w, h);
        // C0020 (AUDIT-5): C# `DrawSingleTile` only builds the source
        // `Rectangle(tileFrameX + addFrX, tileFrameY + addFrY, tileWidth,
        // tileHeight - halfBrickHeight)` (`TileDrawing.cs:1016`) — no pixel
        // scan. `FrameTex.opaque` has no reader, so the UV-only result keeps
        // `opaque: false` without walking the frame's pixels on every call.
        Some(FrameTex { uv, opaque: false })
    }

    /// UV rectangle of a canopy (`top = true`) or branch sprite for a foliage style.
    pub fn foliage_uv(
        &self,
        style: usize,
        top: bool,
        sx: i32,
        sy: i32,
        w: u32,
        h: u32,
    ) -> Option<[f32; 4]> {
        let f = self.foliage.get(style)?.as_ref()?;
        let rect = if top { &f.top } else { &f.branch };
        Some(uv_rect(rect, self.atlas_size, sx, sy, w, h))
    }

    /// Texture for a wall autotile cell.
    ///
    /// Wall sheets use a 36 px cell stride; the 32x32 sprite is drawn 8 px
    /// up/left of the 16 px cell (`WallDrawing.cs:76,152`), and cells are
    /// addressed by column/row rather than by pixel offset (`Framing.wallFrameLookup`).
    pub fn wall_tex(&self, wall: u16, col: u8, row: u8, frame: i32) -> Option<FrameTex> {
        let wt = self.walls.get(wall as usize)?.as_ref()?;
        if col as usize >= WALL_COLS || row as usize >= WALL_ROWS {
            return None;
        }
        if frame == 0 {
            return wt.frames[row as usize * WALL_COLS + col as usize];
        }
        // `WallDrawing.cs:121`: `sourceRectangle.Y = tile.wallFrameY() +
        // Main.wallFrame[wall] * 180`. Animated sheets stack the 5-row 180 px
        // cell block; anything past the sheet returns None. The offset is
        // computed in i32 (an i16 `frame * 180` would overflow at |frame| >= 182
        // before the guards below could run).
        let fx = col as i32 * 36;
        let fy = (row as i32 * 36).saturating_add(frame.saturating_mul(180));
        if fy < 0 || fx + 32 > wt.rect.width as i32 || fy + 32 > wt.rect.height as i32 {
            return None;
        }
        Some(FrameTex {
            uv: uv_rect(&wt.rect, self.atlas_size, fx, fy, 32, 32),
            opaque: false,
        })
    }
}

fn uv_of(
    atlas: &tr_render::Atlas,
    rect: &tr_render::SheetRect,
    name: &str,
    fx: i16,
    fy: i16,
) -> [f32; 4] {
    uv_of_size(atlas, rect, name, fx, fy, 16, 16)
}

fn uv_of_size(
    atlas: &tr_render::Atlas,
    rect: &tr_render::SheetRect,
    name: &str,
    fx: i16,
    fy: i16,
    w: u32,
    h: u32,
) -> [f32; 4] {
    let sx = fx.max(0) as u32;
    let sy = fy.max(0) as u32;
    if sx + w > rect.width || sy + h > rect.height {
        log::warn!(
            "sheet {name}: frame ({fx},{fy}) outside rect {}x{}",
            rect.width,
            rect.height
        );
    }
    // a19-assets-uv-2 — return the clamped source rect, not the out-of-rect
    // one: an out-of-sheet frame would otherwise sample the neighbouring
    // packed sprite through the shared atlas (`uv_rect` does the same).
    let w = w.min(rect.width.saturating_sub(sx));
    let h = h.min(rect.height.saturating_sub(sy));
    let x0 = rect.x as f32 + sx as f32;
    let y0 = rect.y as f32 + sy as f32;
    [
        x0 / atlas.width as f32,
        y0 / atlas.height as f32,
        (x0 + w as f32) / atlas.width as f32,
        (y0 + h as f32) / atlas.height as f32,
    ]
}

pub(crate) fn uv_rect(
    rect: &tr_render::SheetRect,
    atlas_size: (u32, u32),
    sx: i32,
    sy: i32,
    w: u32,
    h: u32,
) -> [f32; 4] {
    let (aw, ah) = (atlas_size.0 as f32, atlas_size.1 as f32);
    // a19-assets-uv-1 — `Utils.Frame` (`Utils.cs:1381-1386`) returns an
    // unclamped source rect on a per-sheet Texture2D, where XNA's PointClamp
    // saturates at the texture edge. Every sheet here shares one atlas sampled
    // with `ClampToEdge` (`tr-render/src/sprite.rs:628-629`), so an oversize or
    // negative-offset rect would read the neighbouring packed sprite instead.
    // Clamp the source rect to the sheet before converting to UVs.
    let sx = sx.max(0) as u32;
    let sy = sy.max(0) as u32;
    let w = w.min(rect.width.saturating_sub(sx));
    let h = h.min(rect.height.saturating_sub(sy));
    let x0 = rect.x as f32 + sx as f32;
    let y0 = rect.y as f32 + sy as f32;
    [x0 / aw, y0 / ah, (x0 + w as f32) / aw, (y0 + h as f32) / ah]
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    use super::*;
    use std::collections::BTreeSet;
    use std::sync::OnceLock;

    fn raw_image(name: &str, w: u32, h: u32) -> tr_render::AtlasImage {
        tr_render::AtlasImage {
            name: name.to_string(),
            width: w,
            height: h,
            rgba: vec![0; (w * h * 4) as usize],
            layout: tr_render::SheetLayout::Raw,
        }
    }

    /// A02-0071/A02-0072 — the keyed glow sheet list carries the extra NPC
    /// glow layers and the two rider/indicator sheets (`Main.cs:25673-25678`,
    /// `26366-26443`): Extra_0 (BrainScrambler 381), Extra_20 (MartianProbe
    /// 399), Glow_101, Glow_108 and the Cyborg 209 party variant Glow_351.
    /// A08-0105/A08-0106 — the bestiary icon's named overlay sheets resolve
    /// through `Lookups::glow_sheets` (the packing list carries them).
    #[test]
    fn a08_0105_glow_sheet_names_cover_bestiary_overlays() {
        for name in [
            "PumpkingCloak",
            "PumpkingFace",
            "TreeFace",
            "IceQueen",
            "Eye_Laser",
            "Probe",
            "Extra_0",
            "Extra_1",
            "Extra_39",
            "Extra_56",
            "Glow_165",
        ] {
            assert!(GLOW_SHEET_NAMES.contains(&name), "missing {name}");
        }
    }

    #[test]
    fn a02_0071_glow_sheet_names_cover_the_extra_npc_layers() {
        for name in [
            "Extra_0", "Extra_20", "Glow_24", "Glow_101", "Glow_108", "Glow_109", "Glow_133",
            "Glow_134", "Glow_135", "Glow_225", "Glow_226", "Glow_350", "Glow_351", "Glow_352",
        ] {
            assert!(GLOW_SHEET_NAMES.contains(&name), "missing {name}");
        }
    }

    /// A08-0102/A08-0103/A08-0104 — the bestiary dedicated-arm sheets the
    /// `Lookups::glow_sheets` map resolves: the pillar GlowMasks, Extra_27,
    /// the probe Glow_100/Glow_101/Extra_20 and the stalk-chain links.
    #[test]
    fn a08_0102_0104_glow_sheet_names_cover_the_bestiary_arms() {
        for name in [
            "Glow_132", "Glow_143", "Glow_149", "Glow_162", "Extra_27", "Glow_100",
            "Glow_101", "Extra_20", "Chain4", "Chain5", "Chain14", "Chain24", "Chain25",
            "Chain10", "Chain11",
        ] {
            assert!(GLOW_SHEET_NAMES.contains(&name), "missing {name}");
        }
    }

    /// A09-0164 — the doll/held-projectile preview's LaserMachinegun 439 and
    /// VortexBeater 615 glow overlays (`Main.cs:32956-32970`,
    /// `render/te_furniture.rs` `glow_uv("Glow_35"/"Glow_192")`): both sheets
    /// must be packed and resolve through `Lookups::glow_sheets`.
    #[test]
    fn a09_0164_glow_sheet_names_include_doll_preview_overlays() {
        for name in ["Glow_35", "Glow_192"] {
            assert!(GLOW_SHEET_NAMES.contains(&name), "missing {name}");
        }
    }

    /// A07-0122 — `TextureAssets.XmasTree[0..4]` (`TextureAssets.cs:176`,
    /// `AssetInitializer.cs:679-681`) load `Images/Xmas_0`..`Xmas_4`; all five
    /// must be in `GLOW_SHEET_NAMES` so `Lookups::glow_uv("Xmas_<i>", ..)`
    /// resolves the `DrawXmasTree` parts (`render/tiles.rs` `push_xmas_tree`).
    #[test]
    fn a07_0122_xmas_tree_sheets_are_packed_by_name() {
        for i in 0..5 {
            let name = format!("Xmas_{i}");
            assert!(GLOW_SHEET_NAMES.contains(&name.as_str()), "missing {name}");
        }
    }

    /// A07-0239 — the doll preview's flail-chain sheets
    /// (`Main.DrawProj_FlailChains`, `Main.cs:36272-36350`,
    /// `render/te_furniture.rs` `glow_frame_uv(flail_chain_sheet(kind))`):
    /// every per-type sheet and the 948 ramp Chain43/Chain42/Chain41 must be
    /// packed and resolve through `Lookups::glow_sheets`.
    #[test]
    fn a07_0239_glow_sheet_names_include_flail_chain_sheets() {
        for name in [
            "Chain2", "Chain3", "Chain6", "Chain7", "Chain13", "Chain19", "Chain41",
            "Chain42", "Chain43",
        ] {
            assert!(GLOW_SHEET_NAMES.contains(&name), "missing {name}");
            assert!(!STATIC_SHEET_NAMES.contains(&name), "duplicate {name}");
        }
    }

    /// A09-0162 — the hook/chain projectile sheets `Main.DrawProj`'s per-type
    /// chain arms draw (`Main.cs:29103-29971`, `AssetInitializer.cs:884-942`)
    /// are packed into the static atlas half.
    #[test]
    fn a09_0162_static_sheet_names_include_hook_chain_sheets() {
        for name in [
            "Chain15", "Chain17", "Chain20", "Chain28", "Chain29", "Chain30", "Chain31",
            "Chain32", "Chain33", "Chain34", "Chain35", "Chain36", "Chain37", "GemChain_1",
            "GemChain_2", "GemChain_3", "GemChain_4", "GemChain_5", "GemChain_6", "Extra_3",
            "Extra_95", "Extra_154", "Extra_208", "Chains_0", "Chains_1", "Chains_2",
            "Chains_3", "Chains_8", "Chains_9", "Chains_10", "Chains_11", "Chains_12",
            "Chains_13", "Chains_14", "Chains_15", "Chains_16",
        ] {
            assert!(STATIC_SHEET_NAMES.contains(&name), "missing {name}");
        }
    }

    /// A09-0163 — `ItemFlame_<id>` sheets are enumerated by prefix (every
    /// shipped `ItemFlame_*.xnb` is packed): sorted ascending, non-`ItemFlame_`
    /// / non-numeric ignored, and `ItemFlame_1866` is no longer double-listed
    /// in the explicit extra sheet list.
    #[test]
    fn a09_0163_item_flame_enumeration_sorted() {
        let dir = std::env::temp_dir().join(format!("tr_item_flame_enum_{}", std::process::id()));
        let images = dir.join("Images");
        std::fs::create_dir_all(&images).unwrap();
        for name in [
            "ItemFlame_105.xnb",
            "ItemFlame_8.xnb",
            "ItemFlame_1866.xnb",
            "ItemFlame_3045.xnb",
            "ItemFlame_1866.xnb.bak",
            "Item_3.xnb",
            "ItemFlame_x.xnb",
        ] {
            std::fs::write(images.join(name), b"x").unwrap();
        }
        assert_eq!(
            enumerate_item_flame_ids(&images),
            vec![8, 105, 1866, 3045],
            "sorted ascending, non-ItemFlame/non-numeric ignored"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A09-0329 — the glow decode loops skip names that other lists already
    /// decode (PLAYER_GLOW_IDS / WING_GLOW_IDS vs GLOW_SHEET_NAMES, and
    /// GLOW_SHEET_NAMES vs STATIC_SHEET_NAMES), so the atlas dedup is not the
    /// first place duplicates are dropped.
    #[test]
    fn a09_0329_glow_decode_loops_skip_known_duplicates() {
        let glow_id = |name: &str| -> Option<u16> {
            name.strip_prefix("Glow_")?.parse::<u16>().ok()
        };
        let in_glow = |id: u16| GLOW_SHEET_NAMES.iter().any(|n| glow_id(n) == Some(id));
        // The overlaps the skip guards cover are non-empty (otherwise the
        // guards would be dead code).
        assert!(crate::render::player_layers::PLAYER_GLOW_IDS
            .iter()
            .any(|&id| in_glow(id)));
        // WING_GLOW_IDS and GLOW_SHEET_NAMES are currently disjoint; the skip
        // guard in the wing decode loop is still pinned in source.
        let src = include_str!("assets.rs");
        let wing_at = src
            .find("for &id in crate::render::player_layers::WING_GLOW_IDS.iter() {")
            .expect("wing glow loop");
        let wing = &src[wing_at..];
        let wing = &wing[..wing.find("if let Ok(img)").expect("wing decode")];
        assert!(
            wing.contains(
                "STATIC_SHEET_NAMES.contains(&name.as_str()) || GLOW_SHEET_NAMES.contains(&name.as_str())"
            ),
            "wing glow loop skips names decoded by the other lists"
        );
        assert!(GLOW_SHEET_NAMES
            .iter()
            .any(|n| STATIC_SHEET_NAMES.contains(n)));
    }

    /// The retail content pack is **optional and user-local** (`AGENTS.md`
    /// §Assets: `assets/Content` is "derived from the user's own retail copy";
    /// `build.rs:12` likewise treats `Logo.xnb` as optional and the loader's
    /// `load_png` arms skip missing sheets). A checkout that carries only the
    /// `Logo.xnb` stub must therefore *skip* the content-wide tests, not fail
    /// them — an absent optional asset is never a packing regression.
    ///
    /// The probe is the same fact the inventory tests assert: content carries
    /// `Item_*.xnb` files. Zero of them is the stub junction; a real pack that
    /// lost a sheet still fails those tests (the invariants below stay exactly
    /// as strict once the pack is present).
    fn retail_content_dir() -> Option<PathBuf> {
        let content = crate::app::find_content_dir()?;
        let images = content.join("Images");
        (!enumerate_item_icon_ids(&images).is_empty()).then_some(content)
    }

    /// Early-return a content-wide test when the optional retail pack is
    /// absent (see [`retail_content_dir`]). The reason is printed so a skipped
    /// run is visible with `--nocapture`.
    macro_rules! require_retail_content {
        () => {
            if retail_content_dir().is_none() {
                eprintln!(
                    "skip: retail assets/Content is absent (the user-local pack; \
                     see AGENTS.md §Assets)"
                );
                return;
            }
        };
    }

    // ---- W4-g71 wiring: the atlas budget guard ----

    #[test]
    fn w4_g71_bg_budget_guard_no_revert_when_the_set_fits() {
        // A style-0 world (the classic baseline) fits — the guard returns no
        // reverts. The pack_height closure is a stand-in that always fits.
        let w = tr_core::world::World::new("t".into(), 64, 64);
        let styles = BgStyleBytes::from_world(&w);
        let reverted = fit_bg_styles_to_atlas(styles, |_| 7847, 8192);
        assert!(reverted.is_empty(), "the baseline fits, no revert");
    }

    #[test]
    fn w4_g71_bg_budget_guard_reverts_in_slot_order_until_fit() {
        // A world with every biome style non-default. The stand-in packer is a
        // step model: it reports overflow (8400) for the first three trials
        // (the rolled set + the first two reverts) then fits (7900) — so the
        // guard must revert exactly slots 1, 2, 3 in order and stop. This pins
        // the greedy prefix behaviour without depending on real sheet dims.
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        w.corrupt_bg_style = 4;
        w.jungle_bg_style = 6;
        w.snow_bg_style = 7;
        w.hallow_bg_style = 5;
        w.crimson_bg_style = 6;
        w.desert_bg_style = 51;
        w.ocean_bg_style = 5;
        w.mushroom_bg_style = 4;
        let styles = BgStyleBytes::from_world(&w);
        let calls = std::cell::Cell::new(0u32);
        let reverted = fit_bg_styles_to_atlas(
            styles,
            |_| {
                let n = calls.get();
                calls.set(n + 1);
                if n < 3 { 8400 } else { 7900 }
            },
            8192,
        );
        assert_eq!(reverted, vec![1, 2, 3], "greedy prefix, stops at first fit");
        assert_eq!(calls.get(), 4, "initial trial + three revert trials");
    }

    #[test]
    fn w4_g71_bg_budget_guard_leaves_the_styles_when_even_slot_0_overflows() {
        // If even the all-slot-0 set overflows the model, the overflow is not
        // the rolled bg set's contribution: the static/world half is already
        // over budget (the full armor family on the real content). Reverting
        // the biomes cannot help, so the guard keeps the rolled styles and the
        // caller logs the overflow (the C# long-term fix is S1-G-13).
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        w.corrupt_bg_style = 4;
        let styles = BgStyleBytes::from_world(&w);
        let reverted = fit_bg_styles_to_atlas(styles, |_| 9000, 8192);
        assert!(reverted.is_empty(), "a revert that cannot fit must not strip the biomes");
    }

    #[test]
    fn w4_g71_bg_budget_guard_sheet_ids_match_the_world() {
        // BgStyleBytes::sheet_ids reproduces world_bg_sheet_ids for the same
        // styles (the guard trials the same set the loader packs).
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        w.snow_bg_style = 7;
        w.desert_bg_style = 4;
        w.ocean_bg_style = 5;
        let from_world = world_bg_sheet_ids(&w);
        let from_bytes = BgStyleBytes::from_world(&w).sheet_ids();
        assert_eq!(from_world, from_bytes);
    }

    #[test]
    fn c2372_atlas_revert_mask_leaves_the_persisted_styles_intact() {
        // The guard's revert is render-only: the persisted style byte stays,
        // the getters/from_world read the slot-0 reverted ids (c2372).
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        w.corrupt_bg_style = 4;
        w.hallow_bg_style = 5;
        let rolled = w.corrupt_bg();
        w.revert_surface_bg_for_atlas(&[1]);
        assert_eq!(w.corrupt_bg_style, 4, "persisted style byte untouched");
        assert_eq!(w.surface_bg_style(1), 0, "render lookup reverted to slot-0");
        assert_eq!(
            w.corrupt_bg(),
            tr_core::world::surface_bg_texture_ids(1, 0).unwrap()
        );
        assert_ne!(w.corrupt_bg(), rolled);
        assert_eq!(w.surface_bg_style(4), 5, "other slots untouched");
        assert_eq!(BgStyleBytes::from_world(&w).corrupt, 0);
        assert_eq!(BgStyleBytes::from_world(&w).hallow, 5);
        let mut saved = w.clone();
        saved.bg_atlas_revert = 0;
        assert_eq!(saved.surface_bg_style(1), 4, "a fresh load sees the saved style");
    }

    /// Review N1: the budget guard's trial must not union the rolled bg set
    /// with the reverted one (dedupe keeps the rolled copy, so the height would
    /// never drop and the revert branch would be dead). Dropping the rolled
    /// names from the fixed world half lets a revert shrink the pack.
    #[test]
    fn n1_the_guard_trial_shrinks_after_a_revert() {
        let world_half = vec![
            // The rolled pair is TALLER than every fixed sheet, so its removal
            // lowers the skyline height (a 8192-wide page packs them side by
            // side, only height matters).
            raw_image("Background_8", 256, 2000),
            raw_image("Background_35", 256, 1900),
            raw_image("Background_50", 256, 200), // forest set: fixed
            raw_image("Background_49", 48, 1300), // fog: fixed
            raw_image("Misc/Sunrise/Sunrise_Blue", 256, 1024),
            raw_image("Tiles_0", 288, 270),
        ];
        let rolled = vec![8, 35];
        let fixed = bg_guard_fixed_sheets(&world_half, &rolled);
        let names: Vec<&str> = fixed.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names.len(), 4, "only the non-rolled world sheets stay: {names:?}");
        assert!(!names.contains(&"Background_8"));
        assert!(!names.contains(&"Background_35"));
        assert!(names.contains(&"Background_50"));
        assert!(names.contains(&"Background_49"));
        assert!(names.contains(&"Misc/Sunrise/Sunrise_Blue"));

        let with = |extra: Vec<tr_render::AtlasImage>| {
            let mut trial: Vec<tr_render::AtlasImage> =
                fixed.iter().map(|i| (*i).clone()).collect();
            trial.extend(extra);
            trial
        };
        let rolled_trial = with(vec![
            raw_image("Background_8", 256, 2000),
            raw_image("Background_35", 256, 1900),
        ]);
        let reverted_trial = with(vec![raw_image("Background_7", 128, 96)]);
        let h_rolled = tr_render::Atlas::packed_height(&rolled_trial, 8192);
        let h_reverted = tr_render::Atlas::packed_height(&reverted_trial, 8192);
        assert!(
            h_reverted < h_rolled,
            "a revert must shrink the pack: {h_rolled} -> {h_reverted}"
        );
    }

    /// a19-assets-tests-1-2 — the budget tests only observe the returned slot
    /// list, so a swapped `revert` arm (`3 => self.hallow = 0`) would pass
    /// unnoticed. Revert one slot at a time and assert exactly the matching
    /// style byte drops to slot-0 while every other byte is untouched (the
    /// `WorldGen.setBG` slot order 1..8, `WorldGen.cs:7163-7556`).
    #[test]
    fn w4_g71_bg_budget_guard_revert_maps_slot_to_its_style_byte() {
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        w.corrupt_bg_style = 4;
        w.jungle_bg_style = 6;
        w.snow_bg_style = 7;
        w.hallow_bg_style = 5;
        w.crimson_bg_style = 6;
        w.desert_bg_style = 51;
        w.ocean_bg_style = 5;
        w.mushroom_bg_style = 4;
        let base = BgStyleBytes::from_world(&w);
        let fields = |b: &BgStyleBytes| {
            [
                b.corrupt, b.jungle, b.snow, b.hallow, b.crimson, b.desert, b.ocean, b.mushroom,
            ]
        };
        for slot in 1..=8usize {
            let mut trial = BgStyleBytes::from_world(&w);
            trial.revert(slot as i32);
            let mut want = fields(&base);
            want[slot - 1] = 0;
            assert_eq!(
                fields(&trial),
                want,
                "revert({slot}) must zero only that slot's style byte"
            );
        }
        // Slot 0 / out-of-range are no-ops (the guard only passes 1..=8).
        let mut trial = BgStyleBytes::from_world(&w);
        trial.revert(0);
        trial.revert(9);
        assert_eq!(fields(&trial), fields(&base));
    }

    #[test]
    fn w4_g71_packed_height_matches_build_ref() {
        // The cheap height probe returns the tallest PAGE LAYER (B05: NOT the
        // virtual `page_rows * page_height` grid, which is `atlas.height`), so
        // the contract it must satisfy is `packed_height == atlas.page_height`.
        let imgs = vec![
            raw_image("a", 100, 200),
            raw_image("b", 300, 150),
            raw_image("c", 50, 400),
            raw_image("a", 100, 200), // duplicate name — deduped
        ];
        let atlas = tr_render::Atlas::build(imgs.clone(), 8192);
        assert_eq!(
            tr_render::Atlas::packed_height(&imgs, 8192),
            atlas.page_height
        );
        assert_eq!(atlas.height, atlas.page_rows * atlas.page_height);
    }

    /// a19-assets-build-7 — a multi-page fixture pins the difference the old
    /// assertion could not see: the probe is the LAYER height while
    /// `atlas.height` is the virtual grid height.
    #[test]
    fn packed_height_is_the_layer_not_the_grid_height() {
        // Six 32x32 sheets (plus the auto `__white`) cannot share a 64 px page,
        // so the build opens several pages: cols/rows > 1.
        let imgs: Vec<_> = (0..6)
            .map(|i| raw_image(&format!("p{i}"), 32, 32))
            .collect();
        let atlas = tr_render::Atlas::build(imgs.clone(), 64);
        assert!(
            atlas.page_rows > 1 && atlas.page_count > 1,
            "fixture must span pages: {} pages, {} rows",
            atlas.page_count,
            atlas.page_rows
        );
        assert_eq!(tr_render::Atlas::packed_height(&imgs, 64), atlas.page_height);
        assert_eq!(atlas.height, atlas.page_rows * atlas.page_height);
        assert!(atlas.height > atlas.page_height, "grid is taller than one layer");
    }

    /// The real content atlas + Lookups, built once per process. Decodes every
    /// `Item_*.xnb` the junction carries (~6500 sheets), exactly like startup.
    fn content_lookups() -> &'static (tr_render::Atlas, Lookups) {
        static CACHE: OnceLock<Box<(tr_render::Atlas, Lookups)>> = OnceLock::new();
        CACHE.get_or_init(|| {
            let content = crate::app::find_content_dir()
                .expect("assets/Content not found: the asset tests need the game content junction");
            set_content_dir(content.clone());
            let images_dir = content.join("Images");
            let tiles = BTreeSet::new();
            let walls = BTreeSet::new();
            let (mut images, static_sheets) =
                load_world_images(&images_dir, &World::new("t".into(), 8, 8), &tiles, &walls)
                    .expect("world image decode");
            images.extend(static_sheets);
            let atlas = tr_render::Atlas::build(images, 8192);
            let lookups = Lookups::build(
                &atlas,
                std::iter::empty(),
                std::iter::empty(),
                None,
                None,
                None,
                None,
                None,
            );
            Box::new((atlas, lookups))
        })
    }

    /// Two directories holding the same `Item_*` files, created in opposite
    /// orders, must enumerate identically: `read_dir` order is
    /// filesystem-dependent and must not leak into the atlas layout.
    #[test]
    fn test_DW_4_1_enumeration_sorted_ascending() {
        let dir = std::env::temp_dir().join(format!("tr_item_enum_{}", std::process::id()));
        let images = dir.join("Images");
        std::fs::create_dir_all(&images).unwrap();
        for name in [
            "Item_20.xnb",
            "Item_2.xnb",
            "Item_5.xnb",
            "Tiles_0.xnb",
            "Item_x.xnb",
        ] {
            std::fs::write(images.join(name), b"x").unwrap();
        }
        // Read_dir order is filesystem-dependent; the enumeration must not leak
        // it into the atlas (the plan's determinism edge case).
        let ids = enumerate_item_icon_ids(&images);
        assert_eq!(
            ids,
            vec![2, 5, 20],
            "sorted ascending, non-Item/non-numeric ignored"
        );
        // Same names, reverse creation order: the sorted output must not change.
        let rev = std::env::temp_dir().join(format!("tr_item_enum_rev_{}", std::process::id()));
        let rev_images = rev.join("Images");
        std::fs::create_dir_all(&rev_images).unwrap();
        for name in [
            "Item_x.xnb",
            "Tiles_0.xnb",
            "Item_20.xnb",
            "Item_5.xnb",
            "Item_2.xnb",
        ] {
            std::fs::write(rev_images.join(name), b"x").unwrap();
        }
        assert_eq!(enumerate_item_icon_ids(&rev_images), ids, "read order independent");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&rev).unwrap();
    }

    #[test]
    fn enumeration_missing_dir_yields_empty_list() {
        let dir = std::env::temp_dir().join(format!("tr_item_enum_absent_{}", std::process::id()));
        assert_eq!(enumerate_item_icon_ids(&dir), Vec::<u16>::new());
    }

    /// W4-f12 SEAL item 1 — the buff-icon enumeration is the atlas pack's
    /// source (`enumerate_buff_icon_ids` → `Lookups.buff_icons`, the
    /// `draw_buffs`/`DrawBuffIcon` reader, `Main.cs:44452-44460`): sorted,
    /// non-`Buff_`/non-numeric ignored — the `test_DW_4_1` shape
    /// for the `Buff_` prefix (`AssetInitializer.cs:723-726` loads one
    /// `Images/Buff_<id>` per id; no frame metadata exists).
    #[test]
    fn w4_f12_seal_buff_icon_enumeration_sorted() {
        let dir = std::env::temp_dir().join(format!("tr_buff_enum_{}", std::process::id()));
        let images = dir.join("Images");
        std::fs::create_dir_all(&images).unwrap();
        for name in [
            "Buff_20.xnb",
            "Buff_2.xnb",
            "Buff_5.xnb",
            "Buff_5.xnb.bak",
            "Item_3.xnb",
            "Buff_x.xnb",
        ] {
            std::fs::write(images.join(name), b"x").unwrap();
        }
        assert_eq!(
            enumerate_buff_icon_ids(&images),
            vec![2, 5, 20],
            "sorted ascending, non-Buff/non-numeric ignored"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// W4-f12 SEAL item 1 — the LANDED 400: the content junction carries
    /// exactly the ids 1..=400 (`BuffID.cs:971-973`, `RedLightning = 400`,
    /// `Count` = 401), and the atlas pack resolves every one. All 400 sheets
    /// are STATIC single-frame (`DrawBuffIcon` :44460 draws the full sheet — the
    /// closeout animation census retired the icon-cycle premise); the
    /// 270-id UpdateBuffs set-diff is EMPTY (`tools/w4_f12_closeout_sweep.py`,
    /// re-run at seal time). Written not run (code-only).
    #[test]
    fn w4_f12_seal_buff_icons_enumerate_the_full_400() {
        require_retail_content!();
        let content = crate::app::find_content_dir()
            .expect("assets/Content not found: the asset tests need the game content junction");
        let ids = enumerate_buff_icon_ids(&content.join("Images"));
        assert_eq!(ids, (1u16..=400).collect::<Vec<_>>(), "the full BuffID range");
        let (_, lookups) = content_lookups();
        for id in 1u16..=400 {
            assert!(lookups.buff_icons.contains_key(&id), "icon {id} packs");
        }
    }

    #[test]
    fn test_DW_4_3_fallback_lookups_survive_without_item_sheets() {
        // An atlas carrying only the fallback sheets: `item_icons` must hold
        // exactly the Item_ sheets it has, a file-less id must miss (so the
        // `Item::draw` icon fallback chain, `item.rs:2718-2760`, proceeds), and
        // the coin/shuriken/tile fallback lookups the chain ends at must still
        // resolve.
        let images = vec![
            raw_image("Item_2", 16, 16),
            raw_image("Item_71", 16, 16),
            raw_image("Projectile_3", 22, 22),
            raw_image("Tiles_0", 18, 18),
        ];
        let atlas = tr_render::Atlas::build(images, 8192);
        let lookups = Lookups::build(
            &atlas,
            [(0u16, "Tiles_0".to_string())].into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        assert_eq!(lookups.item_icons.len(), 2, "Item_2 and Item_71 only");
        assert!(lookups.item_icon(2).is_some());
        assert!(
            lookups.item_icon(3).is_none(),
            "id without a sheet misses so the fallback chain engages"
        );
        assert!(
            lookups.coin_uv(0).is_some(),
            "Item_71 feeds the coin fallback"
        );
        assert!(
            lookups.shuriken_uv().is_some(),
            "Projectile_3 feeds the shuriken fallback"
        );
        // a19-assets-tests-2-13 — `coin_anim` is unset (no `Coin_<i>` sheet),
        // so `coin_anim_uv` falls back to the static `Item_71` icon as one
        // whole-sheet frame, while the world animation (which needs the spin
        // strip) returns `None`.
        let (fb_uv, fb_w, fb_h) = lookups.coin_anim_uv(0, 0).expect("Item_71 coin fallback");
        let item = atlas.sheet("Item_71").expect("Item_71 packs");
        assert_eq!(fb_w, item.width as f32, "fallback frame is the whole icon");
        assert_eq!(fb_h, item.height as f32);
        assert!(fb_uv.iter().all(|c| (0.0..=1.0).contains(c)));
        assert!(
            lookups.coin_anim_world_uv(0, 0).is_none(),
            "no spin strip -> no world coin animation"
        );
        assert!(
            lookups.plain_tex(0).is_some(),
            "Tiles_0 feeds the tile fallback"
        );
    }

    /// l8-assets L8-2 — the portrait vec and the slot table are one source.
    /// The old hand-appended literal drifted from `BESTIARY_NPC_SHEET_IDS` at
    /// slot 293 (`NPC_599` vs 484), so every later row drew a foreign sheet.
    /// Build a trial atlas carrying every table id's `NPC_<id>` and assert the
    /// vec follows the table slot for slot (this test fails on the old drift).
    #[test]
    fn l8_2_the_bestiary_sheet_vec_follows_the_table() {
        // a19-assets-tests-1-8 — INDEPENDENT pins: the vector is derived from the
        // table by construction, so without these a hand literal re-drift (the
        // historical slot-293 bug) or an accidental table edit is invisible.
        assert_eq!(BESTIARY_NPC_SHEET_IDS.len(), 537, "537 positive bestiary roster slots");
        assert_eq!(BESTIARY_NPC_SHEET_IDS[0], 1, "slot 0 is NPC 1");
        assert_eq!(BESTIARY_NPC_SHEET_IDS[98], 419, "the net-419 card");
        assert_eq!(BESTIARY_NPC_SHEET_IDS[364], 439, "the Lunatic Cultist card");
        assert_eq!(*BESTIARY_NPC_SHEET_IDS.last().unwrap(), 629, "the appended tail");
        let images: Vec<tr_render::AtlasImage> = BESTIARY_NPC_SHEET_IDS
            .iter()
            .map(|&id| raw_image(&format!("NPC_{id}"), 40, 56))
            .collect();
        let atlas = tr_render::Atlas::build(images, 8192);
        let lookups = Lookups::build(
            &atlas,
            std::iter::empty(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        assert_eq!(
            lookups.bestiary_npc_sheets.len(),
            BESTIARY_NPC_SHEET_IDS.len(),
            "the vec must carry exactly one slot per table id"
        );
        for (slot, &id) in BESTIARY_NPC_SHEET_IDS.iter().enumerate() {
            let want = atlas
                .sheet(&format!("NPC_{id}"))
                .unwrap_or_else(|| panic!("NPC_{id} missing from the trial atlas"));
            let got = lookups.bestiary_npc_sheets[slot]
                .as_ref()
                .map(|s| (s.x, s.y, s.width, s.height));
            assert_eq!(
                got,
                Some((want.x, want.y, want.width, want.height)),
                "slot {slot} must be the table's NPC_{id}"
            );
            assert_eq!(
                lookups.bestiary_sheet_index(id),
                Some(slot),
                "net {id} must resolve back to its table slot"
            );
        }
    }

    /// a19-assets-bestiary-lookups-1 — every positive `bestiary_roster::ENTRIES`
    /// net id must have a `BESTIARY_NPC_SHEET_IDS` slot (the C# registers an
    /// entry for every non-Hide NPC,
    /// `BestiaryDatabaseNPCsPopulator.cs:765-800`), and its `NPC_<id>` strip
    /// must be in the static pack list, so `entry_sheet` does not return
    /// `None` and the card renders no portrait.
    #[test]
    fn every_bestiary_entry_net_id_has_a_sheet_slot() {
        for entry in crate::bestiary_roster::ENTRIES {
            if entry.net_id < 1 {
                continue;
            }
            let id = entry.net_id as u16;
            assert!(
                BESTIARY_NPC_SHEET_IDS.contains(&id),
                "bestiary entry net {} ({}) has no BESTIARY_NPC_SHEET_IDS slot",
                entry.net_id,
                entry.name
            );
            let name = format!("NPC_{id}");
            assert!(
                STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} is a bestiary entry but never packed"
            );
        }
    }

    /// c3822/c3823 — the sheet table is the positive `bestiary_roster::ENTRIES`
    /// set only: every `NPCBestiaryDrawOffset` `Hide = true` id (8/9/112/363/
    /// 365/516/666/685-696 …) is excluded by C# `GetExclusions` and has no
    /// slot (`BestiaryDatabaseNPCsPopulator.cs:765-800`). c3828/c3829 — all 65
    /// `NPCID.FromNetId` `NetIdMap` entries unwind to a positive sheet id.
    #[test]
    fn bestiary_sheet_ids_are_the_positive_roster_only() {
        let roster: Vec<u16> = crate::bestiary_roster::ENTRIES
            .iter()
            .filter(|e| e.net_id > 0)
            .map(|e| e.net_id as u16)
            .collect();
        assert_eq!(BESTIARY_NPC_SHEET_IDS.len(), roster.len());
        for &id in BESTIARY_NPC_SHEET_IDS.iter() {
            assert!(
                roster.contains(&id),
                "net {id} is Hide or not a bestiary entry"
            );
        }
        for hide in [8u16, 9, 112, 363, 365, 516, 666, 685, 696] {
            assert!(
                !BESTIARY_NPC_SHEET_IDS.contains(&hide),
                "Hide id {hide} has no card and no sheet slot"
            );
        }
        let mut lk = Lookups::default();
        lk.bestiary_npc_sheets = BESTIARY_NPC_SHEET_IDS
            .iter()
            .map(|_| {
                Some(tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width: 22,
                    height: 448,
                    plain_frame: (0, 0),
                })
            })
            .collect();
        // `NPCID.FromNetId` maps -11 (Little Eater) -> 6, -16 (Crimera) -> 42,
        // -65 -> 235; the old 10-value match returned None for all of these.
        assert_eq!(
            lk.bestiary_sheet_index((-11i32) as u16),
            lk.bestiary_sheet_index(6)
        );
        assert_eq!(
            lk.bestiary_sheet_index((-16i32) as u16),
            lk.bestiary_sheet_index(42)
        );
        assert!(lk.bestiary_sheet_index((-16i32) as u16).is_some());
        for (i, &base) in NET_ID_MAP.iter().enumerate() {
            let neg = 0xFFFFu16 - i as u16;
            assert_eq!(
                lk.bestiary_sheet_index(neg),
                lk.bestiary_sheet_index(base),
                "net -{} must unwind to {base}",
                i + 1
            );
        }
    }

    /// l8-assets L8-5 — every bestiary portrait strip the table names must
    /// also be in the static pack list; otherwise `atlas.sheet` returns
    /// `None` and the card draws no portrait. The 13 unpacked rows were the
    /// Old One's Army tier-2/3 set plus NPC_118.
    #[test]
    fn l8_5_the_unpacked_bestiary_strips_are_named_by_the_static_set() {
        for id in [
            118u16, 549, 556, 557, 559, 560, 562, 563, 567, 571, 573, 575, 577,
        ] {
            let name = format!("NPC_{id}");
            assert!(
                STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} is a bestiary table row but never packed"
            );
        }
    }

    /// The world-swap fast path splits the sheet list in two (`world ++ static`)
    /// so the static half can be cached across swaps. The concatenation must be
    /// the pre-split list, in order — `Atlas::build`'s skyline sort breaks size ties
    /// by input order, so a reordering would move every UV.
    #[test]
    fn test_the_world_and_static_split_concatenates_to_the_full_list() {
        require_retail_content!();
        let content = crate::app::find_content_dir().unwrap();
        // Seed the content dir exactly like startup does (`load_png` decodes
        // through the `images_dir` it is handed, but the font/other accessors
        // still read the process-global content root).
        set_content_dir(content.clone());
        let images_dir = content.join("Images");
        let tiles: BTreeSet<u16> = [1u16, 2, 30].into_iter().collect();
        let walls: BTreeSet<u16> = [1u16, 4].into_iter().collect();

        let (world_half, static_half) =
            load_world_images(&images_dir, &World::new("t".into(), 8, 8), &tiles, &walls).unwrap();
        let joined: Vec<String> = world_half
            .iter()
            .chain(static_half.iter())
            .map(|i| i.name.clone())
            .collect();

        // a19-assets-enum-8 / -tests-1-4 — INDEPENDENT order pins, not a re-run
        // of the same two loaders (the old assertion compared the functions to
        // themselves and could not see a reordering). Every section of both
        // halves is pinned so a reordering after the old 5-name head / boundary
        // also fails.
        let world_names: Vec<&str> = world_half.iter().map(|i| i.name.as_str()).collect();
        let static_names: Vec<&str> = static_half.iter().map(|i| i.name.as_str()).collect();
        let head = ["Tiles_1", "Tiles_2", "Tiles_30", "Wall_1", "Wall_4"];
        assert_eq!(
            &world_names[..5],
            head.as_slice(),
            "the world half's literal head (BTreeSet order: tiles, then walls)"
        );
        // The `Background_<id>` block ascends (`bg_ids.sort_unstable`).
        let bg_block: Vec<i32> = world_names[5..]
            .iter()
            .copied()
            .take_while(|n| {
                n.strip_prefix("Background_")
                    .is_some_and(|s| s.parse::<i32>().is_ok())
            })
            .filter_map(|n| n.strip_prefix("Background_")?.parse::<i32>().ok())
            .collect();
        assert!(!bg_block.is_empty(), "the world half carries its bg block");
        assert!(
            bg_block.windows(2).all(|w| w[0] < w[1]),
            "Background_<id> ascends: {bg_block:?}"
        );
        // Underworld stack (style 0 → layers 0..4), the literal horizon list
        // (`load_world_sheets`' `HORIZON_SHEET_NAMES`) and the Tiles_0 fallback.
        let world_tail: &[&str] = &[
            "Backgrounds/Underworld 0",
            "Backgrounds/Underworld 1",
            "Backgrounds/Underworld 2",
            "Backgrounds/Underworld 3",
            "Backgrounds/Underworld 4",
            "Misc/Sunrise/Sunrise_Blue",
            "Misc/Sunrise/Sunrise_Violet",
            "Misc/Sunrise/Sunrise_Yellow",
            "Misc/Sunrise/Sunrise_Aluminum",
            "Misc/Sunset/Sunset_Blue",
            "Misc/Sunset/Sunset_Dark",
            "Misc/Sunset/Sunset_Pink",
            "Misc/Sunset/Sunset_Red",
            "Misc/Sunflare/colorgradient",
            "Misc/Sunflare/colorgradientdither",
            "Background_49",
            "Tiles_0",
        ];
        assert_eq!(
            &world_names[world_names.len() - world_tail.len()..],
            world_tail,
            "the world half ends with the Underworld + horizon sheets + Tiles_0 fallback"
        );
        assert!(
            joined.len() > world_half.len(),
            "the static half is non-empty"
        );
        assert_eq!(
            joined[world_half.len()],
            STATIC_SHEET_NAMES[0],
            "the world half ends where the static half's first hand-maintained row starts"
        );
        assert_eq!(joined.len(), world_half.len() + static_half.len());
        // The static half's head follows `STATIC_SHEET_NAMES`'s literal order...
        let mut last_pos = 0usize;
        for n in static_names
            .iter()
            .copied()
            .take_while(|n| STATIC_SHEET_NAMES.contains(n))
        {
            let pos = STATIC_SHEET_NAMES.iter().position(|s| *s == n).unwrap();
            assert!(pos >= last_pos, "STATIC_SHEET_NAMES order at {n}");
            last_pos = pos;
        }
        // ...its `Item_<id>` icons ascend, and its tail follows `GLOW_SHEET_NAMES`.
        let item_ids: Vec<u32> = static_names
            .iter()
            .filter_map(|n| {
                n.strip_prefix("Item_")
                    .and_then(|s| s.parse::<u32>().ok())
            })
            .collect();
        assert!(item_ids.len() > 1000, "the pack carries the item icons");
        assert!(
            item_ids.windows(2).all(|w| w[0] < w[1]),
            "Item_<id> ascends: first inversion {:?}",
            item_ids.windows(2).find(|w| w[0] >= w[1])
        );
        let glow_tail: Vec<&str> = static_names
            .iter()
            .rev()
            .copied()
            .take_while(|n| GLOW_SHEET_NAMES.contains(n))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        assert!(
            !glow_tail.is_empty(),
            "the static half ends with the glow sheets"
        );
        let mut last_glow = 0usize;
        for n in &glow_tail {
            let pos = GLOW_SHEET_NAMES.iter().position(|s| s == n).unwrap();
            assert!(pos >= last_glow, "GLOW_SHEET_NAMES order at {n}");
            last_glow = pos;
        }
        assert!(
            !world_half.iter().any(|i| i.name.starts_with("Item_")),
            "item icons are content-wide, not world sheets"
        );
        // The world half holds only this world's sheets (plus the Tiles_0
        // fallback); the static half carries the content-wide ones.
        assert!(
            world_half.len() < static_half.len(),
            "{} world vs {} static",
            world_half.len(),
            static_half.len()
        );
        assert!(static_half.iter().any(|i| i.name.starts_with("Item_")));
    }

    /// The world-swap fast path: the second build reuses the decoded static half
    /// and the font tables, so only the world's own sheets are re-decoded. Pinned
    /// here because a regression (a fresh `App::new` dropping the caches) would
    /// bring the multi-second Play freeze back.
    #[test]
    fn test_the_second_atlas_build_reuses_the_static_half() {
        require_retail_content!();
        let content = crate::app::find_content_dir().unwrap();
        set_content_dir(content.clone());
        let images_dir = content.join("Images");
        let mut world = tr_core::world::World::new("bench".into(), 64, 64);

        let mut cache = None;
        let mut fonts = None;
        let t0 = std::time::Instant::now();
        let first =
            crate::app::build_atlas_reusing_static(&mut world, &images_dir, &mut cache, &mut fonts);
        let first_ms = t0.elapsed().as_millis();
        assert!(first.is_ok(), "boot build");
        assert!(cache.is_some(), "the boot build caches the static half");
        assert!(fonts.is_some(), "the boot build caches the font tables");
        // a19-assets-tests-1-1 — pin the reuse observably. `build_atlas_inner`
        // moves the cached static `Vec<AtlasImage>` into `images` and drains it
        // back into the cache, so on reuse the first sheet's name buffer keeps
        // its address. A regression that re-decodes the static half builds a
        // fresh Vec (load_static_sheets) and the pointer changes.
        let static_head_ptr = cache.as_ref().unwrap()[0].name.as_ptr();

        // Hash and drop the first page set BEFORE the swap build: each atlas is
        // ~617 MB, and `content_lookups` may hold the cached one too, so three
        // alive at once can OOM parallel test threads. Comparing digests keeps
        // the "same pixels" check without holding both.
        let (a, _, _, sa) = first.unwrap();
        let a_len = a.pixels.len();
        let a_hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            a.pixels.hash(&mut h);
            h.finish()
        };
        drop(a);

        let t1 = std::time::Instant::now();
        let second =
            crate::app::build_atlas_reusing_static(&mut world, &images_dir, &mut cache, &mut fonts);
        let second_ms = t1.elapsed().as_millis();
        assert!(second.is_ok(), "swap build");
        assert!(cache.is_some(), "the swap keeps the cache for the next one");
        assert!(fonts.is_some(), "and the font tables");
        assert_eq!(
            static_head_ptr,
            cache.as_ref().unwrap()[0].name.as_ptr(),
            "the swap build must reuse the cached static half, not re-decode it"
        );

        // Same atlas either way — the swap must not change what is drawn.
        let (b, _, _, sb) = second.unwrap();
        let b_hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            b.pixels.hash(&mut h);
            h.finish()
        };
        assert_eq!(sa, sb, "identical atlas stats");
        assert_eq!(b.pixels.len(), a_len, "identical atlas pixel count");
        assert_eq!(b_hash, a_hash, "identical atlas pixels");

        // Timing is informational only: a warm page cache or a loaded CI box
        // makes the ratio meaningless (the old `second_ms * 2 < first_ms`
        // assert was flaky without any regression).
        eprintln!("static-half reuse: {first_ms} ms then {second_ms} ms");
    }

    /// The `TextureCopyLoad` table itself (`ItemID.cs:1094`): every alias walks
    /// to a file-backed id, the known chain resolves, and the pair count matches
    /// the C# set. Pure — no retail content needed.
    #[test]
    fn texture_copy_load_table_resolves_to_file_backed_ids() {
        assert_eq!(
            TEXTURE_COPY_LOAD.len(),
            67,
            "ItemID.cs:1094 declares 67 copy-load aliases"
        );
        // a19-assets-tests-1-9 — pinned expectations, not the tautological
        // `resolve(id) == resolve(source)` (that equality is guaranteed by
        // `resolve`'s definition, so it could never fail).
        for &(id, want) in &[
            (3665u16, 48u16),
            (3705, 48),
            (3706, 48),
            (4713, 4712),
            (6131, 6118),
        ] {
            assert_eq!(resolve_texture_copy_load(id), want, "alias {id}");
        }
        // Every row terminates on a file-backed id (the cycle guard).
        for &(id, _) in TEXTURE_COPY_LOAD {
            assert!(
                texture_copy_load_source(resolve_texture_copy_load(id)).is_none(),
                "alias {id} terminates on a file-backed id, not a cycle"
            );
        }
        // The `3705`/`3706` -> `3665` -> `48` chain the ascending C# fill uses.
        assert_eq!(resolve_texture_copy_load(3705), 48);
        assert_eq!(resolve_texture_copy_load(3706), 48);
        assert_eq!(resolve_texture_copy_load(3665), 48);
        assert_eq!(resolve_texture_copy_load(48), 48);
    }

    #[test]
    fn test_DW_4_1_item_icons_cover_enumerated_content_files() {
        require_retail_content!();
        let (atlas, lookups) = content_lookups();
        let content = crate::app::find_content_dir().unwrap();
        let enumerated: BTreeSet<u16> = enumerate_item_icon_ids(&content.join("Images"))
            .into_iter()
            .collect();
        assert!(!enumerated.is_empty(), "content carries Item_*.xnb files");
        let registered: BTreeSet<u16> = lookups.item_icons.keys().copied().collect();
        // Every file-backed id registers, and every `TextureCopyLoad` alias
        // registers through its resolved source — together those are the whole
        // key set (`AssetInitializer.cs:418-429`). The five aliases that also
        // ship a file (4713/5167/5188/5209/5708) are counted once.
        let aliases: BTreeSet<u16> = TEXTURE_COPY_LOAD.iter().map(|&(id, _)| id).collect();
        let expected: BTreeSet<u16> = enumerated.union(&aliases).copied().collect();
        assert_eq!(
            registered.len(),
            expected.len(),
            "one icon per file plus every copy-load alias (atlas {}x{})",
            atlas.width,
            atlas.height
        );
        assert_eq!(
            registered, expected,
            "item_icons == Item_ files ∪ TextureCopyLoad aliases"
        );
        for &(id, _) in TEXTURE_COPY_LOAD {
            let resolved = resolve_texture_copy_load(id);
            assert_eq!(
                lookups.item_icon(id),
                lookups.item_icon(resolved),
                "alias {id} copies its source ({resolved})"
            );
        }
    }

    /// M4-PROJ-6b: the projectile sprites — every kind `proj_data` carries
    /// packs its `Projectile_{id}` sheet, and [`Lookups::proj_frame`] slices it
    /// into the `Main.projFrames[type]` rows (`Main.cs:8725-9013`), returning
    /// the frame's own pixel size so the draw no longer falls back to the
    /// 16 px shuriken quad.
    #[test]
    fn m4_proj_6b_proj_sheets_pack_and_slice_by_proj_frames() {
        require_retail_content!();
        let (_, lookups) = content_lookups();
        // The real set: every `proj_data` row (the C# `Projectile_<id>` load
        // covers the animated followup kinds too, `AssetInitializer.cs:434-437`).
        // A `> 100` floor let most missing sheets pass, so require them all.
        let kinds = crate::projectile::spawnable_kinds();
        let mut packed = 0;
        let mut multi_frame = 0usize;
        for &kind in &kinds {
            let Some(sheet) = lookups.proj_sheets.get(&kind) else {
                continue;
            };
            let rect = *sheet;
            packed += 1;
            let frames = crate::projectile::proj_frames(kind);
            // C# `Main.cs:30888-30890`: `num160 = Height() / projFrames[type]`
            // is plain integer division — 0 for a sheet shorter than its frame
            // count (the local pack carries 2x2 stubs) — and `y10 = num160 *
            // proj.frame` is never clamped to the last row.
            let h_px = rect.height / frames;
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            if h_px == 0 {
                // C# draws a zero-height source rect: nothing visible for any
                // frame. The port answers `None` for every frame of the strip.
                for k in 0..=frames {
                    assert!(
                        lookups.proj_frame(kind, k).is_none(),
                        "kind {kind} frame {k}: {}-px sheet under {frames} frames \
                         has a 0-px C# frame (nothing drawn)",
                        rect.height
                    );
                }
                continue;
            }
            if frames > 1 {
                multi_frame += 1;
            }
            // `Main.DrawProjDirect` (called from `Main.DrawProj` at
            // `Main.cs:28581`) slices frame k at `num160 * proj.frame`
            // (`Main.cs:30888-30890`): assert the vertical UV offset of
            // every row, its width and that it stays inside the sheet —
            // not just the returned height.
            for k in 0..frames {
                let (uv, fw, fh) = lookups
                    .proj_frame(kind, k)
                    .unwrap_or_else(|| panic!("kind {kind}: frame {k} must resolve"));
                assert_eq!(fw, rect.width as f32, "kind {kind} frame {k} width");
                assert_eq!(fh, h_px as f32, "kind {kind} frame {k} height");
                let y0 = rect.y + k * h_px;
                assert!(
                    (uv[1] * ah - y0 as f32).abs() <= 0.01,
                    "kind {kind} frame {k}: uv[1] at {} px must be the \
                     `num160 * proj.frame` row offset ({y0} px, Main.cs:30889)",
                    uv[1] * ah
                );
                assert!(
                    (uv[0] * aw - rect.x as f32).abs() <= 0.01
                        && (uv[2] * aw - (rect.x + rect.width) as f32).abs() <= 0.01,
                    "kind {kind} frame {k}: horizontal uv spans the sheet"
                );
                assert!(
                    (uv[3] * ah - (y0 + h_px) as f32).abs() <= 0.01,
                    "kind {kind} frame {k}: uv[3] at {} px must end one \
                     frame row past uv[1]",
                    uv[3] * ah
                );
                assert!(
                    uv[3] * ah <= (rect.y + rect.height) as f32 + 0.01,
                    "kind {kind} frame {k}: uv[3] at {} px leaves the sheet \
                     bottom {} px",
                    uv[3] * ah,
                    rect.y + rect.height
                );
            }
            // A frame index past the table is NOT clamped to the last row:
            // C# computes `y10 = num160 * proj.frame` raw (`Main.cs:30889`), so
            // frame `frames` starts one frame height past the last row (`uv_rect`
            // saturates only the source height at the sheet bottom).
            let (uv, _, fh) = lookups
                .proj_frame(kind, frames)
                .unwrap_or_else(|| panic!("kind {kind}: frame {frames} must resolve"));
            assert_eq!(fh, h_px as f32, "kind {kind}: frame {frames} height");
            let y_oob = rect.y + frames * h_px;
            assert!(
                (uv[1] * ah - y_oob as f32).abs() <= 0.01,
                "kind {kind}: frame {frames} must start at raw num160*frame = \
                 {y_oob} px, not the clamped last row ({})",
                rect.y + (frames - 1) * h_px
            );
        }
        assert!(
            multi_frame > 0,
            "at least one packed sheet must exercise the k > 0 row offsets"
        );
        assert_eq!(
            packed,
            kinds.len(),
            "every spawnable kind must pack its Projectile_<id> sheet"
        );
        // The multi-frame table itself: the C# rows the port's ids reach.
        assert_eq!(crate::projectile::proj_frames(34), 6);
        assert_eq!(crate::projectile::proj_frames(645), 7);
        assert_eq!(crate::projectile::proj_frames(0), 1, "the default row");
        // The fallback seam: a kind with no packed sheet answers `None`. The
        // shuriken (3) now carries a `proj_data` row (the projectile-ai task's
        // `Projectile.cs:826-836` port), so its own sheet packs like every
        // other row's and the 16 px stand-in is no longer the path for it.
        assert!(
            lookups.proj_frame(3, 0).is_some(),
            "the shuriken's sheet packs"
        );
        assert!(lookups.shuriken_uv().is_some(), "the fallback sprite stays");
        assert!(lookups.proj_frame(65_000, 0).is_none());
    }

    #[test]
    fn test_DW_4_3_copy_load_alias_resolves_to_source() {
        require_retail_content!();
        let (_, lookups) = content_lookups();
        // 3665 opens the C# `TextureCopyLoad` block (`ItemID.cs:1094`) and has
        // no `Item_3665.xnb` in content; the port now copies its source (48)
        // like `AssetInitializer.cs:420-424`, so the icon registers.
        assert_eq!(
            lookups.item_icon(3665),
            lookups.item_icon(48),
            "3665 borrows Item_48's sprite"
        );
        assert!(
            lookups.item_icon(3665).is_some(),
            "a fileless copy-load id draws its source"
        );
        // A file that exists on disk but is still a copy-load alias draws the
        // source, not itself — the C# `if/else` never loads the alias's file.
        assert_eq!(
            lookups.item_icon(4713),
            lookups.item_icon(4712),
            "4713 copies 4712 despite Item_4713.xnb existing"
        );
        // The transitive chain: 3705 -> 3665 -> 48.
        assert_eq!(
            lookups.item_icon(3705),
            lookups.item_icon(48),
            "3705 resolves through 3665 to 48"
        );
        assert!(
            lookups.item_icon(2).is_some(),
            "dirt block (textured) registers"
        );
        // The former allow-list ids survive the swap.
        for id in [71, 74, 89, 593] {
            assert!(lookups.item_icon(id).is_some(), "Item_{id} registered");
        }
        // All 67 copy-load ids now resolve.
        for &(id, _) in TEXTURE_COPY_LOAD {
            assert!(
                lookups.item_icon(id).is_some(),
                "copy-load id {id} registers"
            );
        }
        assert!(
            lookups
                .item_icons
                .values()
                .all(|r| r.width > 0 && r.height > 0),
            "every registered rect is sane"
        );
    }

    #[test]
    fn the_favorite_slot_sheet_packs() {
        // `ItemSlot.cs:2130-2132`: the gold frame a favorited stack swaps in. The
        // sheet used to be absent from the pack list, so the draw code tinted
        // the default background instead (`slot::favorited_slot_tint`).
        require_retail_content!();
        let (_, lookups) = content_lookups();
        let rect = lookups
            .ui_back10
            .expect("Inventory_Back10 must reach the atlas");
        assert_eq!((rect.width, rect.height), (52, 52), "the step-1 sheet");
        assert!(lookups.ui_back.is_some(), "the default sheet stays too");
    }

    #[test]
    fn the_housing_page_sheets_pack() {
        // `Main.cs:43172-43189`: an `Inventory_Back11` cell per town NPC plus
        // the head sheet centred in it. The guide head (1) is the sheet the
        // page draws for the port's most common town NPC.
        require_retail_content!();
        let (_, lookups) = content_lookups();
        let cell = lookups
            .ui_back11
            .expect("Inventory_Back11 must reach the atlas");
        assert_eq!((cell.width, cell.height), (52, 52), "the step-1 cell");
        let guide = lookups.npc_heads[1].expect("NPC_Head_1 must reach the atlas");
        // The shipped content pack's heads are 24x22 (a texture pack may swap
        // them); anything up to 36 px draws 1:1 and the rest shrinks
        // (`housing.rs::head_rect`).
        assert!(guide.width > 0 && guide.height > 0, "a real head sheet");
        assert!(guide.width < 52 && guide.height < 52, "it fits the cell");
        assert_eq!(lookups.npc_heads.len(), crate::ui::housing::HEAD_COUNT);
        // Every head the ported town kinds resolve to is packed: none of them
        // may draw an empty cell (`housing::head_of` → `type_to_head_index`).
        for kind in [
            crate::npc::NpcKind::Guide,
            crate::npc::NpcKind::Merchant,
            crate::npc::NpcKind::Nurse,
            crate::npc::NpcKind::Dryad,
            crate::npc::NpcKind::Painter,
            crate::npc::NpcKind::Princess,
        ] {
            let head = crate::ui::housing::head_of(kind).expect("a head index");
            assert!(
                lookups.npc_heads[head].is_some(),
                "{kind:?} wants NPC_Head_{head}"
            );
        }
        // The retail pack carries `NPC_Head_0` (the C# loop starts at 0), so
        // the slot may be Some; no town kind resolves to it
        // (`housing::head_of` covers the ported roster above).
        let _ = lookups.npc_heads[0];
    }

    /// W4-d85 FINAL — the issue-report indicator's button pair reaches the
    /// atlas (`IssueReportsIndicator.cs:41-42`'s two `Main.Assets.Request`
    /// names); the draw reads the sheet's own size (`value.Frame()`), so the
    /// pin is presence + non-zero, not a hand-copied dimension.
    #[test]
    fn the_issue_indicator_button_pair_packs() {
        require_retail_content!();
        let (_, lookups) = content_lookups();
        let button = lookups
            .ui_issue_button
            .expect("UI/Workshop/IssueButton must reach the atlas");
        let outline = lookups
            .ui_issue_button_outline
            .expect("UI/Workshop/IssueButton_Outline must reach the atlas");
        assert!(button.width > 0 && button.height > 0, "a real button sheet");
        assert!(outline.width > 0 && outline.height > 0, "a real outline sheet");
    }
    /// W4-e17 — the map head-overlay sheets pack: the full town-head range
    /// (the shimmer variants 54-80 the profiles resolve to), the 40 boss
    /// heads, the pylon line's BlackTile and the notification quickicon.
    #[test]
    fn w4_e17_the_map_head_overlay_sheets_pack() {
        require_retail_content!();
        let (_, lookups) = content_lookups();
        // a19-assets-tests-2-10 — content asserts over the FULL ranges instead of
        // `len()` (guaranteed by the `(0..40)` builder) and hand-picked samples.
        assert_eq!(lookups.npc_boss_heads.len(), 40);
        for head in 0..40 {
            assert!(
                lookups.npc_boss_heads[head].is_some(),
                "NPC_Head_Boss_{head} must reach the atlas"
            );
        }
        // The full town-head range (0..=80, the shimmer variants included).
        assert_eq!(lookups.npc_heads.len(), crate::ui::housing::HEAD_COUNT);
        for head in 0..crate::ui::housing::HEAD_COUNT {
            assert!(
                lookups.npc_heads[head].is_some(),
                "NPC_Head_{head} must reach the atlas"
            );
        }
        assert!(lookups.black_tile.is_some(), "Black_Tile for the pylon lines");
        assert!(lookups.ui_quickicon1.is_some(), "the notification quickicon");
        // W4-f29 fix F4 (research/140 §5): the revenge markers' Coin_0..3
        // animation strips pack, each an 8-row strip (`value.Frame(1, 8)`,
        // `CoinLossRevengeSystem.cs:287`).
        for (i, sheet) in lookups.coin_anim.iter().enumerate() {
            let sheet = sheet.unwrap_or_else(|| panic!("Coin_{i}"));
            assert_eq!(sheet.height % 8, 0, "Coin_{i} is an 8-row strip");
        }
        // The death marker + the misc portals/golf ring (f29's pack rows).
        assert!(lookups.map_death.is_some(), "MapDeath");
        assert!(lookups.extra_173.is_some(), "the exit portal");
        assert!(lookups.extra_175.is_some(), "the home portal");
        assert!(lookups.extra_176.is_some(), "the golf ring");
        // The town heads the map draws beyond the housing page's set are part of
        // the full 0..=80 range asserted above (f29's pack rows).
    }

    /// a19-assets-tests-2-9 — the name claimed the sheets arrive through the
    /// enumeration while the body only repeated the `DW_4_3` fallback asserts.
    /// Tie both fallbacks to the enumerated ids / packed names here.
    #[test]
    fn coin_and_shuriken_fallbacks_resolve_from_enumerated_sheets() {
        require_retail_content!();
        let (atlas, lookups) = content_lookups();
        let content = crate::app::find_content_dir().unwrap();
        let images = content.join("Images");
        let enumerated = enumerate_item_icon_ids(&images);
        // The coin strips are Item_71..74, which the directory scan must yield.
        for coin in [71u16, 72, 73, 74] {
            assert!(
                enumerated.contains(&coin),
                "Item_{coin} must come from enumerate_item_icon_ids"
            );
            assert!(
                lookups.item_icons.contains_key(&coin),
                "Item_{coin} must be packed"
            );
        }
        // The shuriken is Projectile_3 (the projectile scan packs it).
        assert!(
            images.join("Projectile_3.xnb").exists(),
            "the content junction ships Projectile_3.xnb"
        );
        assert!(atlas.sheet("Projectile_3").is_some(), "Projectile_3 packs");
        assert!(lookups.coin_uv(0).is_some());
        assert!(lookups.shuriken_uv().is_some());
    }

    /// W4-g58 D5: the coin SPIN strips (`TextureAssets.Coin[0..3]`,
    /// `AssetInitializer.cs:672-675`) pack and slice into 8 vertical frames
    /// (`CoinSlot.DrawItemCoin`, `CoinSlot.cs:254-258`: `Frame(1, 8, 0,
    /// coinFrame)`. The shop savings pile draws these through `coin_anim` /
    /// `coin_anim_uv`. A09-0330: the dead strip duplicate (only exercised
    /// here, and without the 0..8 frame guard) is deleted; `coin_anim_uv` is
    /// the single implementation.
    #[test]
    fn the_coin_spin_strips_pack_and_slice_eight_frames() {
        require_retail_content!();
        let (_, lookups) = content_lookups();
        for kind in 0..4usize {
            let rect = lookups.coin_anim[kind].expect("Coin_{kind} packs");
            // Each frame is width × height/8; frame 0 and frame 7 stay
            // inside the sheet and differ in V.
            let (uv0, w0, h0) = lookups.coin_anim_uv(kind, 0).expect("frame 0");
            let (uv7, w7, h7) = lookups.coin_anim_uv(kind, 7).expect("frame 7");
            assert_eq!(w0, rect.width as f32);
            assert_eq!(h0, (rect.height / 8) as f32);
            assert_eq!((w0, h0), (w7, h7));
            assert!(uv7[1] > uv0[1], "frame 7 sits below frame 0");
            assert!(uv7[3] <= (rect.y + rect.height) as f32 / lookups.atlas_size.1 as f32 + 1e-6);
            // a19-assets-tests-2-13 — the WORLD animation
            // (`_coinOnWorldAnimation` = `DrawAnimationVertical(6, 8)`,
            // `Main.cs:1744`) trims 2 px off the frame height, unlike the UI
            // `coin_anim_uv` above; frames 8 / -1 are out of range.
            let (wuv0, ww0, wh0) =
                lookups.coin_anim_world_uv(kind, 0).expect("world frame 0");
            let (wuv7, ww7, wh7) =
                lookups.coin_anim_world_uv(kind, 7).expect("world frame 7");
            assert_eq!(ww0, rect.width as f32);
            assert_eq!(wh0, (rect.height / 8) as f32 - 2.0);
            assert_eq!((ww0, wh0), (ww7, wh7));
            assert!(wuv7[1] > wuv0[1], "world frame 7 sits below frame 0");
            assert!(lookups.coin_anim_world_uv(kind, 8).is_none());
            assert!(lookups.coin_anim_world_uv(kind, -1).is_none());
        }
    }

    /// A09-0330: source-scan witness that the dead coin strip duplicate
    /// (only called from tests, missing the 0..8 frame guard) stays deleted
    /// and `coin_anim_uv` remains the single strip slicer.
    #[test]
    fn a09_0330_coin_strip_duplicate_stays_deleted() {
        let src = include_str!("assets.rs");
        assert!(!src.contains(concat!("pub fn ", "coin_strip", "_frame(")));
        assert!(!src.contains(concat!("pub coin_", "strips:")));
        assert!(!src.contains(concat!("lookups.coin_", "strips")));
        assert!(src.contains("pub fn coin_anim_uv("));
        assert!(src.contains("frame < 0 || frame >= 8"));
    }

    /// The shop happiness icon (`TextureAssets.NPCHappiness`,
    /// `Main.cs:42886`) packs as a horizontal 4-frame strip —
    /// `value5.Frame(4, 1, band)` (`Main.cs:42889`) quarters the width with
    /// INTEGER division (`Utils.cs:1381-1386`: `tex.Width / horizontalFrames`).
    /// a19-assets-tests-2-6: the old `width % 4 == 0` accepted an 8-column
    /// sheet; call the production band helper
    /// (`ui/shop_happiness.rs::npc_happiness_uv`) for all four bands and
    /// compare its uv with the C# `Frame(4, 1, band)` rects.
    #[test]
    fn the_npc_happiness_sheet_packs_as_a_four_frame_strip() {
        require_retail_content!();
        let (atlas, lookups) = content_lookups();
        let sheet = lookups
            .ui_npc_happiness
            .expect("UI/NPCHappiness must pack for the shop chrome");
        assert!(sheet.width > 0 && sheet.height > 0);
        let fw = sheet.width / 4;
        assert!(fw > 0, "a 4-column strip needs at least 4 px of width");
        let (aw, ah) = (atlas.width as f32, atlas.height as f32);
        for band in 0..4usize {
            let uv =
                crate::ui::shop_happiness::npc_happiness_uv(&sheet, lookups.atlas_size, band);
            // `Utils.Frame(4, 1, band)` (`Utils.cs:1383-1385`): integer
            // `width / 4` columns anchored at the sheet's atlas rect, full height.
            let x0 = sheet.x + band as u32 * fw;
            let want = [
                x0 as f32 / aw,
                sheet.y as f32 / ah,
                (x0 + fw) as f32 / aw,
                (sheet.y + sheet.height) as f32 / ah,
            ];
            for i in 0..4 {
                assert!(
                    (uv[i] - want[i]).abs() < 1e-6,
                    "band {band}: uv[{i}] = {} must be the C# Frame(4, 1, {band}) component {}",
                    uv[i],
                    want[i]
                );
            }
            assert!(uv[2] <= 1.0 && uv[3] <= 1.0, "band {band} stays in the atlas");
        }
    }

    #[test]
    fn the_two_inventory_button_sheets_pack_as_two_frame_strips() {
        // §14: both button sheets must reach the atlas (the emote bubbles
        // button was invisible because `Images/UI/Emotes` was never packed)
        // and both are 2-frame strips — `DrawBestiaryIcon` and
        // `DrawEmoteBubblesButton` slice them with
        // `value.Frame(2, 1, flag ? 1 : 0)` (`Main.cs:43599`, `:43543`) and
        // crop the source rect by 2 px (`rectangle2.Width/Height -= 2`).
        require_retail_content!();
        let (_atlas, lookups) = content_lookups();
        let bestiary = lookups
            .ui_bestiary_button
            .expect("UI/Bestiary must pack for the bestiary button");
        let emote = lookups
            .ui_emote_button
            .expect("UI/Emotes must pack for the emote button");
        // Do not pin the retail 64x30/64x32 sizes: the draw only reads
        // `Frame(2, 1, …)`, so a texture pack with another sheet size is
        // still correct. C# has no `width > height` requirement — a square
        // 64x64 sheet is two 32x64 columns and is valid.
        let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
        let button_rect = [500.0f32, 300.0, 30.0, 30.0];
        for (name, sheet) in [("UI/Bestiary", bestiary), ("UI/Emotes", emote)] {
            assert!(sheet.width > 0 && sheet.height > 0, "{name} has a size");
            // `Frame(2, 1, flag)` (`Utils.cs:1383-1385`) halves the width with
            // integer division; `rectangle2.Width/Height -= 2` then needs room
            // for a positive frame.
            let fw = sheet.width / 2;
            assert!(
                fw > 2 && sheet.height > 2,
                "{name} ({}x{}): two {fw}-px frames fit the 2 px inset",
                sheet.width,
                sheet.height
            );
            // Drive the production helper for both frames (`hover = flag`) and
            // pin its uv against the C# `Frame(2, 1, frameX)` rect cropped by
            // 2 px on the right/bottom (`Main.cs:43543-43545`, `:43599-43601`).
            for (hover, frame_x) in [(false, 0u32), (true, 1u32)] {
                let uv = crate::ui::bestiary::two_frame_button_uv(
                    &sheet,
                    lookups.atlas_size,
                    hover,
                );
                let x0 = sheet.x + frame_x * fw;
                let want = [
                    x0 as f32 / aw,
                    sheet.y as f32 / ah,
                    (x0 + fw - 2) as f32 / aw,
                    (sheet.y + sheet.height - 2) as f32 / ah,
                ];
                for i in 0..4 {
                    assert!(
                        (uv[i] - want[i]).abs() < 1e-6,
                        "{name} hover={hover}: uv[{i}] = {} must be the C# \
                         Frame(2, 1, {frame_x}) - 2 px component {}",
                        uv[i],
                        want[i]
                    );
                }
            }
            // The destination is the cropped frame (`fw - 2` x `height - 2`)
            // centred in the button rect — not scaled down (`two_frame_dst`).
            let dst = crate::ui::bestiary::two_frame_dst(&sheet, button_rect);
            let (want_w, want_h) = (fw as f32 - 2.0, sheet.height as f32 - 2.0);
            assert!((dst[2] - want_w).abs() < 1e-3, "{name}: cropped width");
            assert!((dst[3] - want_h).abs() < 1e-3, "{name}: cropped height");
            assert!(
                ((dst[0] + dst[2] * 0.5) - (button_rect[0] + button_rect[2] * 0.5)).abs() < 1e-3,
                "{name}: centred horizontally in the button rect"
            );
            assert!(
                ((dst[1] + dst[3] * 0.5) - (button_rect[1] + button_rect[3] * 0.5)).abs() < 1e-3,
                "{name}: centred vertically in the button rect"
            );
        }
    }

    #[test]
    fn item_icon_uvs_are_normalized_and_atlas_fits() {
        require_retail_content!();
        let (atlas, lookups) = content_lookups();
        // `Atlas::build_ref` sizes the page through `effective_max_width`
        // (`tr-render/src/atlas.rs:17-76`): `TR_ATLAS_MAX_WIDTH` overrides
        // the caller's bound (clamped 64..=16384, may lower it), but a known
        // device `max_texture_dimension_2d` caps both the pin and the caller's
        // 8192 floor (A07-0129; capped at 16384) — the page is never raised
        // above the device limit. The
        // strict-GPU bound is the PAGE
        // layer (`page_width`/`page_height`), not the virtual page grid
        // (`width`/`height` = cols*page_width, rows*page_height; `atlas.rs:221-238`)
        // — the same check the gore test below makes.
        assert!(
            atlas.page_width <= 16384 && atlas.page_height <= 16384,
            "page {}x{} must fit the 16384 page bound",
            atlas.page_width,
            atlas.page_height
        );
        // a19-assets-tests-2-7 — the five sample icons must all resolve (the old
        // loop silently `continue`d, so a pack missing every one of them asserted
        // nothing), and the uv is pinned against the atlas rect rather than a
        // bare 0..=1 range that `uv_rect` always satisfies.
        let mut resolved = 0usize;
        for id in [2u16, 42, 71, 3664, 6195] {
            let (uv, w, h) = lookups
                .item_icon(id)
                .unwrap_or_else(|| panic!("Item_{id} must resolve from the retail pack"));
            let rect = lookups
                .item_icons
                .get(&id)
                .copied()
                .unwrap_or_else(|| panic!("Item_{id} must be in the item_icons map"));
            assert!(rect.width > 0 && rect.height > 0, "Item_{id} has a pixel size");
            assert_eq!((w, h), (rect.width as f32, rect.height as f32));
            // The uv quad is the rect scaled by the atlas denominator.
            assert!((uv[0] - rect.x as f32 / atlas.width as f32).abs() < 1e-6);
            assert!((uv[1] - rect.y as f32 / atlas.height as f32).abs() < 1e-6);
            resolved += 1;
        }
        assert_eq!(resolved, 5, "all five sample item icons resolve");
    }

    /// Bug 29 — the armor texture arrays pack on their vanilla slots.
    /// `AssetInitializer.cs:466-489` indexes `TextureAssets.ArmorHead/
    /// ArmorBodyComposite/ArmorLeg` by the `ArmorIDs.*` slot, the file number
    /// equal to the slot. The old pack list carried only slots 1-4, so an
    /// equipped Ebonwood set (head 53 / body 33 / legs 32) suppressed the
    /// hair/shirt/pants and then had no sheet to draw — the naked-player bug.
    /// This pins every retail slot the draw resolves against the file set
    /// (the old `len() == Head/Body/Legs.Count` asserts only restated the
    /// constant that sized the arrays).
    #[test]
    fn the_full_armor_texture_arrays_pack_on_their_slots() {
        require_retail_content!();
        let (atlas, _) = content_lookups();
        let a = crate::render::entities::make_player_assets(atlas);
        for slot in [1usize, 4, 53, 101, 156, 195] {
            assert!(
                a.armor_head.get(slot).copied().flatten().is_some(),
                "Armor_Head_{slot} must resolve (slot == file number)"
            );
        }
        for slot in [1usize, 33] {
            assert!(
                a.armor_body.get(slot).copied().flatten().is_some(),
                "Armor/Armor_{slot} must resolve (slot == file number)"
            );
        }
        for slot in [1usize, 32] {
            assert!(
                a.armor_legs.get(slot).copied().flatten().is_some(),
                "Armor_Legs_{slot} must resolve (slot == file number)"
            );
        }
        // a19-assets-tests-2-10 — the old three `len() == *_COUNT` asserts compared
        // each array with the very constant that sized it. The independent oracle
        // is the retail file set: a slot must resolve exactly when its
        // `Images/<prefix><slot>.xnb` file exists.
        let content = crate::app::find_content_dir().unwrap();
        let images = content.join("Images");
        let scan = |dir: &std::path::Path, prefix: &str| -> BTreeSet<usize> {
            std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter_map(|n| {
                    n.strip_prefix(prefix)?
                        .strip_suffix(".xnb")?
                        .parse::<usize>()
                        .ok()
                })
                .collect()
        };
        let head_files = scan(&images, "Armor_Head_");
        let body_files = scan(&images.join("Armor"), "Armor_");
        let leg_files = scan(&images, "Armor_Legs_");
        let head_slots: BTreeSet<usize> = a
            .armor_head
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, _)| i)
            .collect();
        // Slot 0 has no retail file (the C# null slot), so allow it on one side.
        assert!(
            head_files.difference(&head_slots).next().is_none(),
            "every Armor_Head file resolves"
        );
        assert!(
            head_slots.difference(&head_files).all(|&s| s == 0),
            "no head slot resolves without a file (only slot 0)"
        );
        assert_eq!(
            a.armor_body
                .iter()
                .enumerate()
                .filter(|(_, s)| s.is_some())
                .map(|(i, _)| i)
                .collect::<BTreeSet<_>>(),
            body_files,
            "body slots == Armor/Armor_<n>.xnb files"
        );
        assert_eq!(
            a.armor_legs
                .iter()
                .enumerate()
                .filter(|(_, s)| s.is_some())
                .map(|(i, _)| i)
                .collect::<BTreeSet<_>>(),
            leg_files,
            "leg slots == Armor_Legs_<n>.xnb files"
        );
    }

    /// W4-f28 — the yoyo tooltip's OneDropLogo packs
    /// (`TextureAssets.OneDropLogo`, `AssetInitializer.cs:615`): the sheet
    /// the 5-copy shadow + tinted draw reads (`Main.cs:20834`).
    #[test]
    fn w4_f28_the_one_drop_logo_packs() {
        assert!(
            STATIC_SHEET_NAMES.contains(&"OneDropLogo"),
            "the static half must name the sheet"
        );
        require_retail_content!();
        let (_, lookups) = content_lookups();
        let sheet = lookups
            .one_drop_logo
            .expect("Images/OneDropLogo must pack for the yoyo tooltip");
        assert!(sheet.width > 0 && sheet.height > 0, "the logo has a size");
    }

    /// P2-K3 — the manage-controls retail sheets: the settings-panel strip
    /// (`Utils.DrawSettingsPanel` / `DrawSettings2Panel` → `DrawPanel`, with
    /// `TextureAssets.SettingsPanel` drawn at `Utils.cs:2764-2779` and loaded
    /// as `Images/UI/Settings_Panel` at `AssetInitializer.cs:677`) and the
    /// `Settings_Toggle` switch (`UIKeybindingToggleListItem.cs:23`). Both draw
    /// arms silently no-op on a `None` sheet, so a missing pack entry is
    /// invisible in code review and blanks the rows at runtime (the M4-NPC-3v
    /// class).
    #[test]
    fn p2_k3_the_settings_sheets_pack_and_resolve() {
        for name in ["UI/Settings_Panel", "UI/Settings_Toggle"] {
            assert!(
                STATIC_SHEET_NAMES.contains(&name),
                "{name} is drawn by the manage-controls rows but never packed"
            );
        }
        require_retail_content!();
        let (_, lookups) = content_lookups();
        let panel = lookups
            .ui_settings_panel
            .expect("Images/UI/Settings_Panel must pack for the keybind rows");
        assert!(panel.width > 0 && panel.height > 0, "the strip has a size");
        let toggle = lookups
            .ui_settings_toggle
            .expect("Images/UI/Settings_Toggle must pack for the toggle rows");
        assert!(
            toggle.width > 2 && toggle.height > 0,
            "the switch has two frames"
        );
    }
    /// W4-g82 — the coil chain sheets the draw arm asks `coil_chain_uv`
    /// for must be packed AND resolve (the `every_sheet_a_draw_arm_asks_
    /// for_is_packed` audit's coil half — the M4-NPC-3v silent-nothing
    /// bug class). The retail content carries all seven files.
    #[test]
    fn w4_g82_the_coil_chain_sheets_pack_and_resolve() {
        // The pack-list half is content-independent: a chain sheet missing
        // from `STATIC_SHEET_NAMES` is a bug even without the retail pack.
        for kind in [171u16, 475, 505, 506] {
            for name in crate::projectile_rope_coil::coil_chain_sheets(kind) {
                assert!(
                    STATIC_SHEET_NAMES.contains(name),
                    "{name} is asked for by the coil {kind} chain but never packed"
                );
            }
        }
        // The atlas half needs the user-local pack (AGENTS.md §Assets).
        require_retail_content!();
        let (_, lookups) = content_lookups();
        for kind in [171u16, 475, 505, 506] {
            for name in crate::projectile_rope_coil::coil_chain_sheets(kind) {
                let (uv, w, h) = lookups
                    .coil_chain_uv(name)
                    .unwrap_or_else(|| panic!("{name} must resolve from the atlas"));
                assert!(uv.iter().all(|c| (0.0..=1.0).contains(c)), "{name} uv {uv:?}");
                assert!(w > 0.0 && h > 0.0, "{name} has a size");
            }
        }
    }

    /// B18 — every name in [`STATIC_SHEET_NAMES`] must decode from the retail
    /// pack. The list is hand-maintained, so a slot count copied from
    /// `ArmorIDs.*.Count` where retail only ships plain/composite subsets (the
    /// old `Acc_HandsOff_14..18` / `Acc_HandsOn_22..32`) silently logs a
    /// missing sheet on every boot; this pins the set to real files.
    #[test]
    fn every_static_sheet_name_packs() {
        require_retail_content!();
        let content = crate::app::find_content_dir()
            .expect("assets/Content not found: the asset tests need the game content junction");
        set_content_dir(content.clone());
        let images_dir = content.join("Images");
        for name in STATIC_SHEET_NAMES {
            let img = load_png(&images_dir, name, SheetLayout::Raw).unwrap_or_else(|e| {
                panic!("STATIC_SHEET_NAMES entry {name} does not pack: {e:#}")
            });
            assert!(img.width > 0 && img.height > 0, "{name} has a pixel size");
        }
        // a19-assets-sheet-tables-2-12 — also run the production loop, not just
        // the per-file decode: `load_static_sheets` assembles the static half
        // (with its WORLD_ICON/`STATIC_SHEET_NAMES` skip logic), so the packed
        // list must carry every `STATIC_SHEET_NAMES` row.
        let packed = load_static_sheets(&images_dir);
        // Own the names and drop the pixels immediately: the static half is
        // the bulk of the ~600 MB full decode and other tests hold a cached
        // atlas of their own.
        let packed_names: std::collections::HashSet<String> =
            packed.iter().map(|img| img.name.clone()).collect();
        drop(packed);
        for name in STATIC_SHEET_NAMES {
            assert!(
                packed_names.contains(*name),
                "load_static_sheets dropped STATIC_SHEET_NAMES entry {name}"
            );
        }
        // a19-assets-budget-load-7 — the Lookups consts are the ONLY source for
        // their draw arms; assert the load loop really packs each of them (the
        // ambience rows ride `STATIC_SHEET_NAMES`, the moon/sunflare rows their
        // own `load_static_sheets` loops).
        for (name, _) in AMBIENCE_SHEETS {
            assert!(packed_names.contains(*name), "ambience sheet {name} not packed");
        }
        for name in MOON_EXPLOSION_SHEETS {
            assert!(packed_names.contains(name), "moon-explosion sheet {name} not packed");
        }
        for name in SUNFLARE_LENS_SHEETS {
            assert!(packed_names.contains(name), "sunflare-lens sheet {name} not packed");
        }
        for name in WORLD_ICON_SHEETS {
            assert!(packed_names.contains(*name), "world-icon sheet {name} not packed");
        }
        // c0436 (AUDIT a01-051) — the display-doll alias step
        // (`Players[10, p] = Players[10, 2]`, `PlayerDataInitializer.cs:115-124`)
        // shares the ONE `Player_10_2` sheet: the atlas packs only that file
        // (no 8 pixel copies per alias) and the resolver
        // (`ui::char_creation::player_part_sheet_name`) maps the alias names to
        // its rect.
        assert!(
            packed_names.contains("Player_10_2"),
            "the display-doll alias target Player_10_2 not packed"
        );
        for part in PLAYER_DISPLAY_DOLL_ALIAS_PARTS {
            let name = format!("Player_10_{part}");
            assert_eq!(
                crate::ui::char_creation::player_part_sheet_name(10, part),
                "Player_10_2",
                "v10 part {part} resolves to the shared Player_10_2 sheet"
            );
            assert_eq!(
                crate::ui::char_creation::player_part_sheet_name(11, part),
                "Player_10_2",
                "v11 part {part} resolves to the shared Player_10_2 sheet"
            );
            if part != 2 {
                assert!(
                    !packed_names.contains(&name),
                    "alias sheet {name} must not be packed as a pixel copy"
                );
            }
        }
    }

    /// AUDIT 3 follow-ups — the sheet rows the NPC pass already asks for by
    /// name (`npc_tex_if_packed`: WraithEye, EyeLaser, BoneArm/BoneArm3,
    /// NPC_119/248, Extra_289) plus the Extra_153/Extra_261 player-layer rows
    /// and Logo2 stay in the static pack list.
    #[test]
    fn followup_sheets_ride_the_static_list() {
        for name in [
            "Wraith_Eyes",
            "Eye_Laser",
            "Arm_Bone",
            "Arm_Bone_3",
            "NPC_119",
            "NPC_248",
            "Extra_153",
            "Extra_261",
            "Extra_289",
            "Logo2",
        ] {
            assert!(
                STATIC_SHEET_NAMES.contains(&name),
                "{name} is asked for by the draw arms but never packed"
            );
        }
    }

    /// a19-assets-budget-load-7 (content-independent half) — the lookup consts
    /// must stay wired to whatever packs them. `AMBIENCE_SHEETS` resolves
    /// through `STATIC_SHEET_NAMES`, so dropping a row from the hand-maintained
    /// static list would blank that arm with no warn and no other test.
    ///
    /// `WORLD_ICON_SHEETS` does NOT resolve through the static list:
    /// `load_static_sheets` packs it with its own loop
    /// (`crates/tr-app/src/assets.rs:3123-3131`, which skips the names already
    /// in `STATIC_SHEET_NAMES`). The only world icon that MUST ride the static
    /// list is the plain `UI/IconCrimson` — the sheet `Lookups::ui_world_icon`
    /// binds directly (`assets.rs:5607`). Packing of the whole cycling set is
    /// proven end to end by the content half,
    /// [`every_static_sheet_name_packs`]. What is content-independent here is
    /// the list's shape: the C# builds every name from the `"Images/UI/Icon"`
    /// prefix (`AWorldListItem.GetSeedIcon`, `AWorldListItem.cs:187-200`) and
    /// the list feeds a cycling image, so the namespace and
    /// duplicate-freeness are pinned.
    #[test]
    fn lookup_const_sheets_ride_the_static_list() {
        for (name, _) in AMBIENCE_SHEETS {
            assert!(
                STATIC_SHEET_NAMES.contains(name),
                "AMBIENCE_SHEETS key {name} is missing from STATIC_SHEET_NAMES"
            );
        }
        // The direct `ui_world_icon` binding reads `UI/IconCrimson` from the
        // static half; the rest of the cycling set is packed by the dedicated
        // `WORLD_ICON_SHEETS` loop.
        assert!(
            WORLD_ICON_SHEETS.contains(&"UI/IconCrimson"),
            "the cycling list lost the plain icon the static binding draws"
        );
        assert!(
            STATIC_SHEET_NAMES.contains(&"UI/IconCrimson"),
            "UI/IconCrimson is bound by Lookups::ui_world_icon but never packed"
        );
        let mut seen = std::collections::HashSet::new();
        for name in WORLD_ICON_SHEETS {
            assert!(
                name.starts_with("UI/Icon"),
                "WORLD_ICON_SHEETS key {name} is not an Images/UI/Icon sheet"
            );
            assert!(
                seen.insert(*name),
                "WORLD_ICON_SHEETS repeats {name} in its cycling order"
            );
        }
        // The moon/sunflare families are packed by their own `load_static_sheets`
        // loops, which now iterate these very consts (compile-time coupling);
        // `every_static_sheet_name_packs` proves the pack end to end.
        for name in MOON_EXPLOSION_SHEETS {
            assert!(name.starts_with("Misc/MoonExplosion/"), "{name}");
        }
        for name in SUNFLARE_LENS_SHEETS {
            assert!(name.starts_with("Misc/Sunflare/Lens/"), "{name}");
        }
    }

    /// S1-G-12b: the FULL sheet set `load_world_images` packs — the world
    /// half plus `load_static_sheets`, which already enumerates
    /// `Images/Gore_<id>` through `enumerate_gore_sheet_ids` and rides the 25
    /// L-8b mount/glow rows in `STATIC_SHEET_NAMES`. Earlier this test
    /// re-implemented both lists inline (a copy of the production set).
    ///
    /// The full armor texture arrays make this a multi-page atlas; B05: the
    /// strict-GPU bound is the tallest PAGE LAYER (`page_height`), 16384 px,
    /// not the virtual `page_rows * page_height` grid.
    ///
    /// UV correctness for every sheet is proven by
    /// `tr_render::atlas::tests::skyline_copies_every_sheet_to_its_rect`;
    /// this test pins the height bound on the real dims.
    #[test]
    fn the_full_gore_and_mount_sheet_set_fits_the_strict_gpu_bound() {
        require_retail_content!();
        let content = crate::app::find_content_dir()
            .expect("assets/Content not found: the asset tests need the game content junction");
        set_content_dir(content.clone());
        let images_dir = content.join("Images");
        let tiles = BTreeSet::new();
        let walls = BTreeSet::new();
        let (mut images, static_sheets) =
            load_world_images(&images_dir, &World::new("t".into(), 8, 8), &tiles, &walls)
                .expect("world image decode");
        images.extend(static_sheets);

        let atlas = tr_render::Atlas::build(images, 8192);
        assert!(
            atlas.page_width <= 16384 && atlas.page_height <= 16384,
            "the full gore+mount set packs page {}x{}; the 16384 page bound",
            atlas.page_width,
            atlas.page_height
        );
        // Independent oracle: scan `Images/Gore_<n>.xnb` directly instead of
        // re-calling the loader's own `enumerate_gore_sheet_ids` (that helper
        // filters 910/911 itself, so asserting its output only restated it).
        // C# loads `Gore_0..1406` (`AssetInitializer.cs:438-441`); on the retail
        // pack 910/911 exist and ride `STATIC_SHEET_NAMES`, every other file
        // rides the enumeration, so the packed atlas must cover the whole set.
        let gore_files: BTreeSet<u16> = std::fs::read_dir(&images_dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|n| {
                n.strip_prefix("Gore_")?
                    .strip_suffix(".xnb")?
                    .parse::<u16>()
                    .ok()
            })
            .collect();
        assert!(
            gore_files.len() > 1400,
            "the retail gore file set (~1404 sheets), got {}",
            gore_files.len()
        );
        let gore_packed: BTreeSet<u16> = atlas
            .sheets
            .keys()
            .filter_map(|n| n.strip_prefix("Gore_")?.parse::<u16>().ok())
            .collect();
        assert_eq!(
            gore_packed, gore_files,
            "the packed gore sheets equal the Images/Gore_<n>.xnb file set"
        );
        // Gore_910/Gore_911 are inside the C# range and resolve through the
        // atlas via `STATIC_SHEET_NAMES`, not through the filter.
        for id in [910u16, 911] {
            if images_dir.join(format!("Gore_{id}.xnb")).exists() {
                assert!(
                    atlas.sheet(&format!("Gore_{id}")).is_some(),
                    "Gore_{id} must resolve from the atlas"
                );
            }
        }
    }

    // ---- a19-assets-fonts-tex-21 / A07-0135: build_ui_font maps glyph uv edge-to-edge ----

    /// A synthetic two-page font packed through the real [`tr_render::FontAtlas`]
    /// pins [`build_ui_font`]'s uv maths: each glyph's uv box is its page origin
    /// plus the glyph's page-pixel rect scaled by the 8192 px layer, edge-to-edge
    /// (A07-0135: the former half-texel inset compressed the glyph UV span; the
    /// shader no longer insets either), and every page keeps its own 1-based
    /// layer (`PageRect.layer`, `font_atlas.rs:50-58`).
    #[test]
    fn a19_fonts_tex_21_build_ui_font_maps_the_glyph_box_edge_to_edge() {
        // Two 4096x4096 pages cannot share one 8192 layer: the guard block
        // makes the second wrap to a shelf row that overflows, so it starts a
        // new layer (`font_atlas.rs` `wraps_rows_then_layers` pins 1 then 2).
        let page = || tr_render::FontPageData {
            width: 4096,
            height: 4096,
            blocks: vec![0u8; 4096 * 4096],
        };
        let font_atlas = tr_render::FontAtlas::build(vec![page(), page()]);

        let glyph_a = tr_content::Glyph {
            ch: 'A',
            src: [8, 12, 20, 24],
            pad: [1, 2, 5, 6],
            kerning: [1.5, 0.0, 20.0],
        };
        let glyph_b = tr_content::Glyph {
            ch: 'B',
            src: [4, 4, 16, 16],
            pad: [0; 4],
            kerning: [0.0; 3],
        };
        let font_page = |glyph| tr_content::FontPage {
            format: tr_content::font::SURFACE_DXT3,
            width: 4096,
            height: 4096,
            mip0: Vec::new(),
            glyphs: vec![glyph],
        };
        let font = tr_content::DynamicSpriteFont {
            spacing: 0.5,
            line_spacing: 30,
            default_char: '*',
            pages: vec![font_page(glyph_a), font_page(glyph_b)],
        };

        let ui = build_ui_font(&font_atlas, &font, 0).expect("two pages, two page rects");
        assert_eq!(ui.line_spacing, 30.0);
        assert_eq!(ui.spacing, 0.5);
        assert_eq!(ui.fallback, '*');

        for (ch, src, rect_index) in [
            ('A', [8i32, 12, 20, 24], 0usize),
            ('B', [4, 4, 16, 16], 1),
        ] {
            let rect = font_atlas.rects[rect_index];
            let g = ui.glyph(ch).expect("glyph bound to its page rect");
            let [sx, sy, w, h] = src;
            let u0 = rect.uv[0] + sx as f32 / FONT_LAYER_SIZE;
            let v0 = rect.uv[1] + sy as f32 / FONT_LAYER_SIZE;
            assert_eq!(
                g.uv,
                [
                    u0,
                    v0,
                    u0 + w as f32 / FONT_LAYER_SIZE,
                    v0 + h as f32 / FONT_LAYER_SIZE,
                ],
                "glyph {ch}: uv box = page origin + src/8192 edge-to-edge"
            );
            assert_eq!((g.w, g.h), (w as f32, h as f32), "glyph {ch}: pixel size");
            assert_eq!(g.layer, rect.layer, "glyph {ch}: page layer");
        }
        assert_eq!(ui.glyph('A').unwrap().pad, [1.0, 2.0, 5.0, 6.0]);

        // Two pages keep distinct 1-based instance layers (0 is the main atlas;
        // `push_font_glyph` maps them with `FONT_LAYER | layer - 1`).
        let layer_a = ui.glyph('A').unwrap().layer;
        let layer_b = ui.glyph('B').unwrap().layer;
        assert_ne!(layer_a, layer_b, "two pages must not collapse onto one layer");
        assert_eq!((layer_a, layer_b), (1, 2));
    }

    /// A09-0390: the parser accepts SurfaceFormat.Color/Dxt1 pages, which
    /// `FontAtlas` skips (it packs BC2 only). When that leaves a font with no
    /// bound glyph, `build_ui_font` must return None so the UI falls back to
    /// the bitmap font instead of holding a `Some` with an empty glyph map.
    #[test]
    fn a09_0390_build_ui_font_rejects_a_font_with_no_packed_pages() {
        let font_atlas = tr_render::FontAtlas::build(vec![tr_render::FontPageData {
            width: 64,
            height: 64,
            blocks: vec![0u8; 64 * 64 * 4], // RGBA32, not BC2
        }]);
        assert!(font_atlas.layers.is_empty(), "RGBA32 page skipped");
        let font = tr_content::DynamicSpriteFont {
            spacing: 0.5,
            line_spacing: 29,
            default_char: '*',
            pages: vec![tr_content::FontPage {
                format: 0, // SurfaceFormat.Color
                width: 64,
                height: 64,
                mip0: Vec::new(),
                glyphs: vec![tr_content::Glyph {
                    ch: 'A',
                    src: [0, 0, 8, 8],
                    pad: [0; 4],
                    kerning: [0.0; 3],
                }],
            }],
        };
        assert!(
            build_ui_font(&font_atlas, &font, 0).is_none(),
            "all pages skipped => missing slot, bitmap fallback"
        );
    }

    /// a19-assets-tests-1-6 — [`LoadedFonts::tables`] is the world-swap cache,
    /// so its CONTENT must survive the projection; the old coverage was a bare
    /// `fonts.is_some()` after each build.
    #[test]
    fn tables_carries_the_glyph_tables_across_the_world_swap() {
        let glyph = |_ch: char| FontGlyph {
            uv: [0.0; 4],
            w: 8.0,
            h: 12.0,
            pad: [0.0; 4],
            kerning: [0.0; 3],
            layer: 1,
        };
        let mut ui = UiFont {
            fallback: '?',
            line_spacing: 30.0,
            spacing: 0.5,
            glyphs: HashMap::new(),
        };
        ui.glyphs.insert('A', glyph('A'));
        ui.glyphs.insert('?', glyph('?'));
        let loaded = LoadedFonts {
            atlas: None,
            ui: Some(ui),
            item: None,
            death: None,
            combat_text: None,
            combat_crit: None,
        };
        let tables = loaded.tables();
        let ui = tables.ui.as_ref().expect("the ui slot survives the projection");
        assert_eq!(ui.glyphs.len(), 2, "both glyphs carry over");
        assert_eq!(ui.line_spacing, 30.0);
        assert_eq!(ui.spacing, 0.5);
        assert_eq!(ui.glyph('A').map(|g| (g.w, g.h)), Some((8.0, 12.0)));
        // A char the font does not carry resolves through the default glyph.
        assert_eq!(ui.glyph('Z').map(|g| g.h), Some(12.0));
        assert!(tables.item.is_none() && tables.death.is_none());
        assert!(tables.combat_text.is_none() && tables.combat_crit.is_none());
    }

    /// c0436 (AUDIT a01-051) — `PlayerDataInitializer.LoadDisplayDollMale`/
    /// `LoadDisplayDollFemale` (`PlayerDataInitializer.cs:111-141`): after
    /// `LoadVariant`, the parts `{1,2,4,6,8,11,12,13,15}` are rebound to
    /// `TextureAssets.Players[10, 2]` (variant 11 reads the same asset,
    /// `:131`), and the resolver therefore must not fall back to variant 0.
    #[test]
    fn display_doll_variants_alias_the_nine_parts_to_piece_two() {
        assert_eq!(PLAYER_DISPLAY_DOLL_ALIAS_PARTS, [1, 2, 4, 6, 8, 11, 12, 13, 15]);
        for part in PLAYER_DISPLAY_DOLL_ALIAS_PARTS {
            assert_eq!(
                crate::ui::char_creation::player_texture_source(10, part),
                10,
                "v10 part {part} resolves to the `Player_10_{part}` alias of piece 2"
            );
            assert_eq!(
                crate::ui::char_creation::player_texture_source(11, part),
                10,
                "v11 part {part} resolves to `Players[10, 2]`"
            );
        }
        // Variant 10's own sheets (`LoadVariant(10, {0,2,3,5,7,9,10})`).
        for part in [0u8, 2, 3, 5, 7, 9, 10] {
            assert_eq!(crate::ui::char_creation::player_texture_source(10, part), 10);
        }
        // Variant 11's own sheets (`LoadVariant(11, {3,5,7,9,10})`).
        for part in [3u8, 5, 7, 9, 10] {
            assert_eq!(crate::ui::char_creation::player_texture_source(11, part), 11);
        }
        // Part 14 is not aliased (it stays the inherited base empty slot).
        assert_eq!(crate::ui::char_creation::player_texture_source(10, 14), 0);
        assert_eq!(crate::ui::char_creation::player_texture_source(11, 14), 0);
    }

    /// C0020 (AUDIT-5): `Lookups::rect_uv` must not run `Atlas::rect_is_opaque`
    /// per call — `FrameTex.opaque` has no reader and C# `DrawSingleTile`
    /// (`TileDrawing.cs:1016`) only builds the source rectangle. The pixel scan
    /// used to run for every non-16x16/addFr tile each frame through
    /// `resolve_tile_frame`.
    #[test]
    fn a5_c0020_rect_uv_skips_opaque_scan() {
        let src = include_str!("assets.rs").replace("\r\n", "\n");
        let start = src
            .find("    pub fn rect_uv(")
            .expect("Lookups::rect_uv must exist");
        let rest = &src[start..];
        let end = rest.find("\n    }\n").expect("rect_uv body end");
        let body = &rest[..end];
        assert!(
            !body.contains(".rect_is_opaque(") && !body.contains(".frame_is_opaque("),
            "rect_uv must not pixel-scan the atlas per call: {body}"
        );
        assert!(body.contains("opaque: false"));
    }

    /// C0226 (AUDIT-5): `Lookups::rect_uv` reads the sheet rect cached at
    /// `Lookups::build` (`tile_rects`) instead of hashing the sheet name
    /// through `Atlas::sheet` on every non-16x16 / addFr tile cell.
    #[test]
    fn a5_c0226_rect_uv_uses_precomputed_sheet_rect() {
        let atlas = tr_render::Atlas::build(vec![raw_image("Tiles_80", 270, 252)], 8192);
        let mut lookups = Lookups::build(
            &atlas,
            [(80u16, "Tiles_80".to_string())].into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let rect = *atlas.sheet("Tiles_80").expect("Tiles_80 sheet");
        let cached = lookups.tile_rects[80].expect("tile rect cached at build");
        assert_eq!(
            (cached.x, cached.y, cached.width, cached.height),
            (rect.x, rect.y, rect.width, rect.height)
        );
        let before = lookups.rect_uv(&atlas, 80, 18, 36, 20, 20).expect("rect_uv");
        // Poisoning the sheet name must not change the answer: the hot path
        // no longer looks the sheet up by name.
        lookups.tiles[80].as_mut().unwrap().sheet = "Missing_Sheet".into();
        let after = lookups.rect_uv(&atlas, 80, 18, 36, 20, 20).expect("cached rect_uv");
        assert_eq!(before.uv, after.uv);
        assert_eq!(
            before.uv,
            uv_rect(&rect, lookups.atlas_size, 18, 36, 20, 20)
        );
        let src = include_str!("assets.rs").replace("\r\n", "\n");
        let start = src.find("    pub fn rect_uv(").expect("Lookups::rect_uv");
        let rest = &src[start..];
        let end = rest.find("\n    }\n").expect("rect_uv body end");
        assert!(
            !rest[..end].contains("atlas.sheet("),
            "rect_uv must use the cached SheetRect, not a per-call sheet-name lookup"
        );
    }

    /// C0225 (AUDIT-5): `Images/Eye_Laser_Small` (`TextureAssets.EyeLaserSmall`,
    /// `AssetInitializer.cs:933`) must be packed and bound for the Retanimini
    /// (projectile 387) overlay. Packing + `Lookups` field live here; the draw
    /// arm is CROSS_FILE in `projectile.rs` (`DrawProjDirect`).
    #[test]
    fn a5_c0225_eye_laser_small_packed_and_bound() {
        assert!(
            STATIC_SHEET_NAMES.contains(&"Eye_Laser_Small"),
            "Eye_Laser_Small must be in the static pack list"
        );
        assert!(
            GLOW_SHEET_NAMES.contains(&"Eye_Laser_Small"),
            "Eye_Laser_Small must resolve through glow_sheets"
        );
        let src = include_str!("assets.rs").replace("\r\n", "\n");
        assert!(src.contains("pub eye_laser_small: Option<tr_render::SheetRect>"));
        assert!(src.contains("eye_laser_small: atlas.sheet(\"Eye_Laser_Small\").copied()"));
    }

    /// C0716 (AUDIT-5): `Images/Misc/GolfBallOutline`
    /// (`TextureAssets.GolfBallOutline`, `AssetInitializer.cs:954`) must be
    /// packed and bound for the resting golf ball's aim outline. Packing +
    /// `Lookups` field live here; the draw arm is CROSS_FILE in
    /// `projectile.rs` (`DrawProjDirect`).
    #[test]
    fn a5_c0716_golf_ball_outline_packed_and_bound() {
        assert!(
            STATIC_SHEET_NAMES.contains(&"Misc/GolfBallOutline"),
            "Misc/GolfBallOutline must be in the static pack list"
        );
        let src = include_str!("assets.rs").replace("\r\n", "\n");
        assert!(src.contains("pub golf_ball_outline: Option<tr_render::SheetRect>"));
        assert!(src.contains(
            "golf_ball_outline: atlas.sheet(\"Misc/GolfBallOutline\").copied()"
        ));
    }
}

