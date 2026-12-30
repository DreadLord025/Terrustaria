//! The world-chest entity, its store operations and its open/close +
//! locking interaction (M3-CHEST-UI phases 1-2): `Main.chest`'s entity, the
//! statics over it and the `Player.cs` chest branch, ported from
//! `decompiled/Terraria` (1.4.6.2).
//!
//! Shape: the C# store operations are statics over `Main.chest`
//! (`Main.cs:1734`, `new Chest[8000]`) — the port keeps that shape with
//! free functions over the app's `App.world_chests: Vec<WorldChest>` (the
//! field's frozen `Vec` + element shape come from the existing
//! `world_sim/editing.rs` break-refusal closure and its stocked-chest test,
//! which pin `craft::WorldChest`'s `{ tile, slots }` core; `craft.rs`
//! re-exports the moved type — the `.wld` phase added the name/maxItems fold
//! on top of it). The slot encoding is indexed with implicit air:
//! `slots[i]` is chest slot `i`, airs beyond `slots.len()` are implicit
//! ([`EMPTY_SLOT`]), and there are no trailing airs — except the browsed
//! chest, whose 40-slot window [`open_chest`] materializes (the C#
//! `Chest.item[]` shape the transfer free-slot walks scan; the craft drain's
//! tail fold re-tidies it on a full drain). The right-click path only looks
//! the entry up (`Chest.FindChest`, `Player.cs:33541-33548`: a miss consumes
//! the click and opens nothing — no create-on-miss); the entry is owned by
//! the placement / load / net-apply paths (`Chest.AfterPlacement_Hook`).
//!
//! Out of this phase: the panel (phase 3), slot clicks (phase 4), rename +
//! the `Main.editChest` flush arm of the open path (phase 5), contents-drop
//! on break, banks (M3-STORE-1), worldgen loot (M5-CHEST-gen). The `.wld`
//! persistence (`WorldFile.SaveChests:1632` / `LoadChests:2754`) landed with
//! M6-SAVE-1 phase 3: the entity now owns its `name`/`maxItems`
//! ([`WorldChest`]) and [`from_wld`]/[`to_wld`] are the app-side seam the
//! world-file wiring (phase 7) calls.

use glam::Vec2;

use crate::app::App;
use crate::app::flow::KeyboardTail;
use crate::bank::can_stack;
use crate::item::{EMPTY_SLOT, HOTBAR, INV, ItemSlot};
use crate::player;
use crate::registry;
use crate::ui::keyboard::{self, Context, Request};
use tr_core::{TILE_PX, World};
use tr_core::tile_entities::{TeData, TeItem, TeKind};
use tr_core::wld::sections::{WldChest, WldChestSlot};

/// `Main.maxChests` (`Main.cs:1116`), the array size (`Main.cs:1734`) and the
/// scan bound baked into `Chest.FindEmptyChest` (`Chest.cs:518`).
pub(crate) const MAX_CHESTS: usize = 8000;

/// `Chest.DefaultMaxItems` (`Chest.cs:58`). A chest carries the default until
/// a `.wld` record says otherwise (`Chest.Resize`, `Chest.cs:114-126`, runs in
/// `LoadChests:2772-2773`).
pub(crate) const DEFAULT_MAX_ITEMS: u32 = 40;

/// `ItemID.Sets.ItemsThatShouldNotBeInInventory` (`ID/ItemID.cs:70`) —
/// `CreateBoolSet(false, 58, 184, 1734, 1735, 1867, 1868, 3453, 3454, 3455,
/// 4143, 5013, 6135, 6136)`. A slot holding one of these is air on both sides
/// of the file: never written (`SaveChests:1684-1687`) and dropped on load
/// (`Item.FixAgainstExploit`, `Item.cs:41680-41695`). Hand-transcribed like
/// `prefix.rs:114-122`'s denial list — the set is not in the generated tables.
const BANNED_IN_INVENTORY: &[u16] = &[
    58, 184, 1734, 1735, 1867, 1868, 3453, 3454, 3455, 4143, 5013, 6135, 6136,
];

/// `ItemID.Sets.ItemsThatShouldNotBeInInventory` (`ID/ItemID.cs:70`) — the
/// public predicate the hopper-range scan reads (`Wiring.IsHopperInRangeOf`
/// `Wiring.cs:2612`). W4-g15 lane 5.
pub(crate) fn banned_in_inventory(kind: u16) -> bool {
    BANNED_IN_INVENTORY.contains(&kind)
}

/// `Main.tileContainer` (`Main.cs:10362-10366`): the tile kinds whose 2×2 a
/// chest anchor stands on. `SaveChests:1635-1668`'s pre-pass destroys every
/// chest whose four anchor cells are not active tiles from this set.
fn is_tile_container(kind: u16) -> bool {
    matches!(kind, 21 | 467 | 88 | 470 | 475)
}

/// One world chest: the `Main.chest[]` entity (`Chest.cs:68-88`). The port's
/// chest UI/storage owns filling it (`M3-CHEST-UI`) and the `.wld` section
/// persists it (`WorldFile.SaveChests:1632` / `LoadChests:2754`).
#[derive(Clone, Debug, Default)]
pub(crate) struct WorldChest {
    /// The chest tile's top-left `(x, y)` (`Chest.x`/`Chest.y`).
    pub(crate) tile: (i32, i32),
    /// The C# `Chest.item[]` entries as full [`ItemSlot`]s (the M3-CHEST-INT
    /// upgrade — prefixes survive deposits and take-backs, `Item.cs:504`'s
    /// `Item.prefix` field), at most [`max_items`](Self::max_items) real ones;
    /// indexed with implicit air — see the module doc.
    pub(crate) slots: Vec<ItemSlot>,
    /// `Chest.name` (`Chest.cs:82`): the panel's name line and the rename
    /// submit's write target. Folded in from the `App.chest_names` side map by
    /// M6-SAVE-1 phase 3 — the entity owns its name from the file
    /// (`LoadChests:2768`), and the C#'s null default reads as the empty
    /// string.
    pub(crate) name: String,
    /// `Chest.maxItems` (`Chest.cs:62`): the per-chest slot
    /// count from the file's `i32` (`SaveChests:1680`, `LoadChests:2771-2772`), the
    /// default [`DEFAULT_MAX_ITEMS`] everywhere else. `slots.len()` is the max
    /// for a loaded chest; `Resize` semantics stay `Chest.cs:114-126`.
    pub(crate) max_items: usize,
    /// `Chest.frameCounter` (`Chest.cs:78`): the open/close animation's
    /// 0..10 counter, advanced once per world step by [`update_chest_frames`]
    /// (`Chest.UpdateChestFrames`, `Chest.cs:3617-3696`; the call site
    /// `Main.cs:18090`). `Default` 0 — the C# field's zero init.
    pub(crate) frame_counter: i32,
    /// `Chest.frame` (`Chest.cs:80`): the draw frame the chest rewrite reads
    /// (`TileDrawing.cs:4309-4320`; the keep-one selection is
    /// `tr-render/src/chest_frames.rs::chest_frame_adjust`, the W4-d58 move
    /// wired by `draw_tiles` via `chest_draw_frame` — W4-f16 dedupe)
    /// — 0 closed, 1 half-open, 2 open.
    pub(crate) frame: i32,
    /// `Chest.eatingAnimationTime` (`Chest.cs:82`): the hopper/vacuum eat
    /// animation's hold (`AskForChestToEatItem`, `Chest.cs:3571-3581`). No
    /// producer is ported (the `ParticleOrchestrator` ItemTransfer particle,
    /// `ParticleOrchestrator.cs:2683` — the particles task); the field and
    /// the counter's floor ride verbatim so the animator is whole.
    pub(crate) eating_animation_time: i32,
    /// `Chest._chestsByCoords` side effect (`Chest.cs:128-136`,
    /// `WorldFile.LoadChests:2815-2830`): removing a duplicate-position chest
    /// runs `_chestsByCoords.Remove(new Point(chest.x, chest.y))` on the
    /// duplicate's coords — the key `Chest.Assign` (`Chest.cs:108-112`)
    /// attached to the SURVIVING first chest — and the dictionary is never
    /// rebuilt. The survivor stays a live `Main.chest[]` slot (saved,
    /// index-addressable) but `Chest.FindChest`/`CanDestroyChest`/
    /// `DestroyChest` (`Chest.cs:509-516`, `:605-641`) miss it like a null
    /// slot. The port's linear [`find_chest`] plays the dictionary; this flag
    /// stands in for the deleted key. `false` everywhere a chest is created
    /// (`Chest.Assign` re-adds the key).
    pub(crate) unfindable: bool,
    /// `Item.favorited` of the C# `Chest.item[]` entries: the port's
    /// [`ItemSlot`] carries no flag (inventory favorites live positionally in
    /// `App.favorite_slots`), so a chest keeps a parallel per-slot bit. A
    /// shift deposit clones the source item (`ChestUI.cs:1245/:1269` —
    /// `Item.Clone` keeps `favorited`), a shift take reads it for the forward
    /// empty-slot scan (`Player.cs:39764-39783`), and an airing write clears
    /// it (`SetDefaults(0)`, `Item.cs:41237`).
    pub(crate) favorites: Vec<bool>,
    /// `_chestsByCoords` stale-key aliases (`Chest.Assign`, `Chest.cs:108-112`):
    /// when an explicit-id `CreateChest` overwrites a live slot at different
    /// coords, the old coords key still maps to the old chest object whose
    /// `index` is the overwritten slot, so `Chest.FindChest` (`Chest.cs:509-516`)
    /// keeps returning this index for the old coords. Empty for normal chests.
    pub(crate) stale_coords: Vec<(i32, i32)>,
}

/// The removed-slot marker: `Main.chest[i] == null`'s stand-in inside the
/// frozen flat `Vec<WorldChest>` (`Chest.RemoveChest`, `Chest.cs:128-136`,
/// nulls the array slot). Unreachable as a world coordinate, so no live
/// lookup can match it.
const REMOVED_TILE: (i32, i32) = (i32::MIN, i32::MIN);

/// `Main.chest[i]`'s removed (null) slot: the net arms materialise an array
/// slot with it before the `69` body fills the tile in.
pub(crate) const fn removed_tile() -> (i32, i32) {
    REMOVED_TILE
}

/// A materialised-but-not-yet-placed array slot: distinct from
/// [`removed_tile`] (so writes land) and unreachable by [`find_chest`] (so no
/// lookup matches it). The `33`/`69` arms assign the real tile.
pub(crate) const fn unplaced_tile() -> (i32, i32) {
    (i32::MIN, i32::MIN + 1)
}

/// Whether `chest` is a removed (null) slot.
fn is_removed(chest: &WorldChest) -> bool {
    chest.tile == REMOVED_TILE
}

impl WorldChest {
    /// `Chest.IsEmpty` (`Chest.cs:162-172`): every slot within `maxItems` is
    /// air. The predicate is `Item.IsAir` (`Item.cs:379-389`: type 0, or a
    /// non-positive stack), so a `kind > 0, count == 0` slot is air too. The
    /// port's implicit airs beyond `slots.len()` are air by construction, so
    /// the scan covers the whole chest.
    pub(crate) fn is_empty(&self) -> bool {
        self.slots.iter().all(ItemSlot::is_air)
    }
}

/// `Chest.FindChest` (`Chest.cs:509-516`, 1.4.6.2): the store index registered
/// in `_chestsByCoords`, or `None` for the C# `-1`. The C#'s O(1) dictionary
/// becomes a linear scan (code-shape-free; at most [`MAX_CHESTS`] entries on a
/// cold path); a removed slot (null `Main.chest[]` entry) and a survivor whose
/// own tile key was deleted by a duplicate's `RemoveChest` ([`WorldChest::
/// unfindable`]) both miss, like the C# map's absent key. A10-0049: `unfindable`
/// hides only that own tile key; stale alias keys pointing at the same slot
/// keep resolving (the C# dictionary removes one key at a time).
pub(crate) fn find_chest(chests: &[WorldChest], x: i32, y: i32) -> Option<usize> {
    if let Some(i) = chests
        .iter()
        .position(|c| !is_removed(c) && !c.unfindable && c.tile == (x, y))
    {
        return Some(i);
    }
    // Stale `_chestsByCoords` keys an explicit-id overwrite left pointing at
    // the overwritten slot (`Assign`, `Chest.cs:108-112`).
    chests
        .iter()
        .position(|c| !is_removed(c) && c.stale_coords.contains(&(x, y)))
}

/// W4-d58: the draw-side `_chestPositions` lookup
/// (`TileDrawing.cs:4319-4335` + `:4342-4362`). The anchor key steps
/// left/up off the 36 px grid (`tr_render::chest_anchor`, `:4324-4331`),
/// the `FindChest` result is cached per draw in `positions` (the C# dict,
/// cleared each draw by `ClearLegacyCachedDraws`, `:6736` — the port
/// hands a fresh map per `draw_tiles` call), and the answer is the chest's
/// lid `frame` (`Chest.cs:86`) or `None` for the `-1` miss. Read-only over
/// the store: the draw side never rolls RNG and never writes sim state —
/// the frame is produced by [`update_chest_frames`] on the world step.
pub(crate) fn chest_draw_frame(
    chests: &[WorldChest],
    positions: &mut std::collections::HashMap<(i32, i32), Option<i32>>,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
) -> Option<i32> {
    let key = tr_render::chest_anchor(x, y, frame_x, frame_y);
    *positions
        .entry(key)
        .or_insert_with(|| find_chest(chests, key.0, key.1).map(|i| chests[i].frame))
}

/// W4-d58 G6 key input: a hash of every live chest's anchor + lid frame —
/// the values [`chest_draw_frame`] feeds the chest rewrite inside the
/// cached world range. FNV-1a over the raw `i32` little-endian bytes (the
/// `TileAnimator::anim_key` convention): deterministic, order-sensitive,
/// no RNG. Coords ride along so a lazily-created or moved entry changes
/// the key even while every frame is 0; removed (null) slots are skipped
/// like the C#'s null array entries.
pub(crate) fn chest_frame_key(chests: &[WorldChest]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut feed = |v: i32| {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for c in chests.iter().filter(|c| !is_removed(c)) {
        feed(c.tile.0);
        feed(c.tile.1);
        feed(c.frame);
    }
    h
}

/// `Chest.FindEmptyChest` (`Chest.cs:522-541`): the first null slot index, or
/// `None` for the C# `-1` — either because a chest already exists at the
/// coords (`Chest.cs:529-533`, the collision rule) or because the store is
/// full ([`MAX_CHESTS`]). Removed slots are null and are reused first.
pub(crate) fn find_empty_chest(chests: &[WorldChest], x: i32, y: i32) -> Option<usize> {
    // `Chest.FindEmptyChest` (`Chest.cs:522-541`) walks the `Main.chest`
    // ARRAY for the coordinate collision — not the `_chestsByCoords`
    // dictionary `Chest.FindChest` reads — so a duplicate-load survivor whose
    // dictionary key was removed still blocks the coordinate.
    if chests.iter().any(|c| !is_removed(c) && c.tile == (x, y)) {
        return None;
    }
    match chests.iter().position(is_removed) {
        Some(i) => Some(i),
        None if chests.len() < MAX_CHESTS => Some(chests.len()),
        None => None,
    }
}

/// `Chest.CreateChest` (`Chest.cs:590-604`) + `CreateWorldChest`/`Assign`
/// (`Chest.cs:104-119`): claim the first empty slot for the coords and store
/// the fresh (empty) chest. The C# `-1` failure (coords taken, store full —
/// `Chest.cs:595-597`) is caller-visible through [`find_empty_chest`]'s
/// `None`; this is the second step of the find-first sequence the store
/// callers use (`find` → `Some` → open, `None` → create). The open path
/// ([`try_open_chest_at_cursor`]) takes [`try_create_chest`] directly and
/// treats its `None` as the C# `-1` (consume, no open); the remaining callers
/// are find-first by construction, so a failure here is a caller-contract
/// violation and panics with the invariant (the house `expect` pattern,
/// `craft.rs:443`).
pub(crate) fn create_chest(chests: &mut Vec<WorldChest>, x: i32, y: i32) -> usize {
    try_create_chest(chests, x, y).expect(
        "create_chest follows a find-first miss; a taken coord or full store \
         is the C# -1 path (Chest.cs:595-597)",
    )
}

/// `Chest.CreateChest(X, Y, id = -1)` (`Chest.cs:590-607`) with the C# `-1`
/// failure kept caller-visible: `FindEmptyChest` misses (coords taken or the
/// store full, `Chest.cs:595-597`) → `None`. The host's `34 ChestUpdates`
/// place arm reads the `-1` to send the refusal relay (`MessageBuffer.cs:
/// 2004-2011`); [`create_chest`] is the find-first-miss contract that panics
/// on the same path. `CreateWorldChest` fills with empty instances
/// (`Chest.cs:107-109`) — the port's empty slot list, air implied beyond it.
pub(crate) fn try_create_chest(chests: &mut Vec<WorldChest>, x: i32, y: i32) -> Option<usize> {
    let idx = find_empty_chest(chests, x, y)?;
    let fresh = WorldChest {
        tile: (x, y),
        slots: Vec::new(),
        name: String::new(),
        max_items: DEFAULT_MAX_ITEMS as usize,
        ..Default::default()
    };
    if idx == chests.len() {
        chests.push(fresh);
    } else {
        chests[idx] = fresh;
    }
    // A10-0049: `Chest.Assign` (`Chest.cs:108-112`) writes
    // `_chestsByCoords[(x, y)] = newChest`, rebinding the key: any stale alias
    // for (x, y) another chest carried is overwritten.
    for (j, c) in chests.iter_mut().enumerate() {
        if j != idx && !is_removed(c) {
            c.stale_coords.retain(|&k| k != (x, y));
        }
    }
    Some(idx)
}

/// `Chest.FindEmptyChest` as the `HookCheckIfCanPlace` gate for tile 21/88/467
/// (`TileObjectData.cs:3202/:3465/:3475`, `bad_return -1`, `processedCoordinates
/// true`): `TileObject.CanPlace` calls the hook with the raw cursor/anchor cell
/// `(x, y)` (`TileObject.cs:728`), NOT the origin-adjusted top-left, so the
/// store answers `FindEmptyChest(x, y)` at those same coordinates (A10-0048).
/// The `World`-only hook signature cannot see `App.world_chests`; the app
/// placement seams call this before writing any tile so a full/taken store
/// refuses like C# `CanPlace`.
pub(crate) fn placement_free(
    chests: &[WorldChest],
    _kind: u16,
    _style: i32,
    x: i32,
    y: i32,
) -> bool {
    find_empty_chest(chests, x, y).is_some()
}

/// `WorldGen.GetItemDrop_Chests(style, secondType)` (`WorldGen.cs:41989`):
/// the item a refused chest placement drops back. `secondType` selects the
/// 467 family (the `3884` base), else the 21 family (the `48` base). The
/// table is `tr_core::edit::item_drop_chests` - the ONE port, shared with
/// the `CheckChest` break drop.
pub(crate) fn get_item_drop_chests(style: i32, second_type: bool) -> u16 {
    tr_core::edit::item_drop_chests(style, second_type)
}

/// `WorldGen.GetItemDrop_Dressers(style)` (`WorldGen.cs:50376-50558`): the item
/// a refused dresser placement drops back. Styles 1..=3 are `646 + style`,
/// 5..=15 are `2386 + style - 5`, the rest the C#'s nested switch; an unlisted
/// style keeps the `334` base.
pub(crate) fn get_item_drop_dressers(style: i32) -> u16 {
    if (1..=3).contains(&style) {
        return (646 + style) as u16;
    }
    match style {
        4 => 918,
        5..=15 => (2386 + style - 5) as u16,
        16 => 2529,
        17 => 2545,
        18 => 2562,
        19 => 2577,
        20 => 2637,
        21 => 2638,
        22 => 2639,
        23 => 2640,
        24 => 2816,
        25 => 3132,
        26 => 3134,
        27 => 3133,
        28 => 3911,
        29 => 3912,
        30 => 3913,
        31 => 3914,
        32 => 3934,
        33 => 3968,
        34 => 4148,
        35 => 4169,
        36 => 4190,
        37 => 4211,
        38 => 4301,
        39 => 4569,
        40 => 5151,
        41 => 5172,
        42 => 5193,
        43 => 5551,
        44 => 5604,
        45 => 5692,
        46 => 5715,
        47 => 5741,
        48 => 5766,
        49 => 5787,
        50 => 5808,
        51 => 5829,
        52 => 5848,
        53 => 5868,
        54 => 5888,
        55 => 5908,
        56 => 5942,
        57 => 5965,
        58 => 5985,
        59 => 6008,
        60 => 6031,
        61 => 6054,
        62 => 6077,
        63 => 6099,
        64 => 6121,
        _ => 334,
    }
}

/// `Chest.RemoveChest` (`Chest.cs:128-136`): the slot becomes null. Index
/// stable — the C# array slot is nulled, not compacted, so held indices
/// (`Player.chest`) stay valid.
pub(crate) fn remove_chest(chests: &mut Vec<WorldChest>, idx: usize) {
    let Some(slot) = chests.get_mut(idx) else {
        return;
    };
    if is_removed(slot) {
        return;
    }
    // `Chest.RemoveChest` (`Chest.cs:128-136`): `_chestsByCoords.Remove(
    // new Point(chest.x, chest.y))` deletes the removed chest's tile key from
    // the dictionary — whichever chest/alias currently carries that coord key
    // loses the lookup too (A10-0049).
    let tile = slot.tile;
    *slot = WorldChest {
        tile: REMOVED_TILE,
        slots: Vec::new(),
        name: String::new(),
        max_items: DEFAULT_MAX_ITEMS as usize,
        ..Default::default()
    };
    for (j, c) in chests.iter_mut().enumerate() {
        if j != idx && !is_removed(c) {
            c.stale_coords.retain(|&k| k != tile);
            if c.tile == tile {
                c.unfindable = true;
            }
        }
    }
}

/// `WorldGen.GetCampfireItemDrop(style)` (`WorldGen.cs:50560-50595`): the
/// campfire item the `ReplaceTile` large-object drop reads
/// (`KillTile_GetItemDrops` `:63983-63985`, `frameX / 54`). W4-g48.
pub(crate) fn campfire_item_drop(style: i32) -> u16 {
    match style {
        0 => 966,
        1..=5 => (3046 + style - 1) as u16,
        6 => 3723,
        7 => 3724,
        8..=13 => (4689 + style - 8) as u16,
        14 => 5299,
        15 => 5357,
        _ => 966,
    }
}

/// `WorldGen.GetItemDrop_Dressers(style)` (`WorldGen.cs:50376-50558`): the
/// dresser item a refused placement drops. The table itself is the ONE port,
/// [`get_item_drop_dressers`] (netglue.rs/registry.rs read it); this name is
/// kept because net_apply.rs's destroy arm calls it — it forwards so the two
/// cannot drift (the chest table's `tr_core::edit::item_drop_chests` shape).
/// The third copy in `world_sim/cursor_item_icon.rs` now delegates here too.
pub(crate) fn item_drop_dressers(style: i32) -> u16 {
    get_item_drop_dressers(style)
}

/// `WorldGen.PlaceChestDirect(x, y, type, style, id)` (`WorldGen.cs:58436-
/// 58469`): the client's `34` apply — `Chest.CreateChest(x, y-1, id)` then the
/// 2x2 tile write (frameX = 36*style + 18*dx, frameY = 18*dy, halfBrick off).
/// The C# writes the tiles unconditionally (no placement gate — the host
/// already validated). `id` is the host's store index.
pub(crate) fn place_chest_direct(
    app: &mut App,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    id: i32,
) {
    create_chest_at(app, x, y - 1, id);
    for dx in 0..2 {
        for dy in -1..=0 {
            if let Some(t) = app.world.tile_mut(x + dx, y + dy) {
                t.kind = kind;
                t.frame_x = (36 * style + 18 * dx) as i16;
                t.frame_y = (18 * (dy + 1)) as i16;
                t.flags |= tr_core::tile::FLAG_ACTIVE;
                t.flags &= !tr_core::tile::FLAG_HALF_BRICK;
            }
        }
    }
}

/// `WorldGen.PlaceDresserDirect(x, y, type, style, id)` (`WorldGen.cs:58471-
/// 58509`): the 3x2 dresser write (frameX = 54*style + 18*dx, dx -1..1).
pub(crate) fn place_dresser_direct(
    app: &mut App,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    id: i32,
) {
    create_chest_at(app, x - 1, y - 1, id);
    let base = 54 * style;
    for dx in -1..=1 {
        for dy in -1..=0 {
            if let Some(t) = app.world.tile_mut(x + dx, y + dy) {
                t.kind = kind;
                t.frame_x = (base + 18 * (dx + 1)) as i16;
                t.frame_y = (18 * (dy + 1)) as i16;
                t.flags |= tr_core::tile::FLAG_ACTIVE;
                // `WorldGen.cs:58471-58509` never calls `halfBrick(false)`
                // (only `PlaceChestDirect` does, `:58453`), so a dresser
                // placed over a half brick keeps that flag.
            }
        }
    }
}

/// `Chest.CreateChest(X, Y, id)` (`Chest.cs:586-603`) with an explicit index:
/// the client's `34` apply materialises the host's store slot at the coords.
/// `id == -1` is the find-first path (the host's `PlaceChest`); a taken coord
/// or a full store is the C# `-1` (no write).
fn create_chest_at(app: &mut App, x: i32, y: i32, id: i32) {
    let idx = if id >= 0 {
        id as usize
    } else {
        match find_empty_chest(&app.world_chests, x, y) {
            Some(i) => i,
            None => return,
        }
    };
    if idx >= MAX_CHESTS {
        return;
    }
    while app.world_chests.len() <= idx {
        // The gap slots are the C# `new Chest[8000]`'s nulls (`Main.cs:1734`):
        // padding with the removed tombstone (rather than a live
        // `unplaced_tile` entry) makes `to_wld` and `update_chest_frames` skip
        // them and lets `find_empty_chest` reuse them, exactly like a null
        // array slot.
        app.world_chests.push(WorldChest {
            tile: REMOVED_TILE,
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
    }
    let max = DEFAULT_MAX_ITEMS as usize;
    // c4651: an explicit-id overwrite replaces a live `Main.chest[idx]` object
    // but `Chest.Assign` (`Chest.cs:108-112`) only writes the NEW coords key;
    // the old key keeps pointing at the old chest object whose `index` is `idx`.
    let prev = app.world_chests.get(idx).cloned();
    let mut fresh = WorldChest {
        tile: (x, y),
        slots: vec![crate::item::EMPTY_SLOT; max],
        name: String::new(),
        max_items: max,
        ..Default::default()
    };
    if let Some(p) = prev {
        if !is_removed(&p) {
            // A10-0049: the old object's stale keys still map to its `index`
            // == idx, so they ride the slot; its own tile key is an alias only
            // while that key was still attached to it (not stolen/unfindable).
            fresh.stale_coords = p.stale_coords.clone();
            if !p.unfindable && p.tile != (x, y) {
                fresh.stale_coords.push(p.tile);
            }
        }
    }
    // `_chestsByCoords[(x, y)] = newChest` rebinds (x, y) to the fresh chest.
    fresh.stale_coords.retain(|&k| k != (x, y));
    app.world_chests[idx] = fresh;
    // c4649: `_chestsByCoords[(x, y)] = newChest` rebinds the key, so any other
    // live chest at the same coords loses the lookup (`FindChest` returns only
    // the newly assigned index). A10-0049: stale aliases naming (x, y) on any
    // other chest are overwritten by the same rebind.
    for (j, c) in app.world_chests.iter_mut().enumerate() {
        if j != idx && !is_removed(c) {
            c.stale_coords.retain(|&k| k != (x, y));
            if c.tile == (x, y) {
                c.unfindable = true;
            }
        }
    }
}

/// `Chest.DestroyChestDirect(X, Y, id)` (`Chest.cs:647-668`): the client's
/// `34` destroy apply — remove the store slot ONLY when its coords match,
/// closing the local open index silently (`:659-662`).
pub(crate) fn destroy_chest_direct(app: &mut App, x: i32, y: i32, id: i32) {
    if id < 0 || id as usize >= MAX_CHESTS {
        return;
    }
    let idx = id as usize;
    let matches = app
        .world_chests
        .get(idx)
        .is_some_and(|c| !is_removed(c) && c.tile == (x, y));
    if matches {
        remove_chest(&mut app.world_chests, idx);
        if let Some(p) = app.player.as_mut() {
            if p.chest == id {
                p.chest = crate::bank::CHEST_CLOSED;
            }
        }
    }
}

/// The chest's slots at `idx` — the plan contract's
/// `get(idx) -> Option<&[ItemSlot]>` over `Chest.item[]`
/// (`Chest.cs:74-78`). `None` for an out-of-range index; a removed slot
/// reads as absent.
pub(crate) fn chest_slots(chests: &[WorldChest], idx: usize) -> Option<&[ItemSlot]> {
    chests
        .get(idx)
        .filter(|c| !is_removed(c))
        .map(|c| c.slots.as_slice())
}

/// Mutable [`chest_slots`] — the plan contract's `get_mut`
/// (`Chest.cs:74-78`).
pub(crate) fn chest_slots_mut(chests: &mut [WorldChest], idx: usize) -> Option<&mut [ItemSlot]> {
    chests
        .get_mut(idx)
        .filter(|c| !is_removed(c))
        .map(|c| c.slots.as_mut_slice())
}

/// `Chest.IsLocked` (`Chest.cs:297-312`): the locked-frame decode. A missing
/// tile reads locked (the C# null-tile branch, `Chest.cs:299-302`); tile 21
/// (`TileID.Containers`) is locked in the six inclusive `frameX` ranges; tile
/// 467 (`TileID.Containers2`) iff `frameX / 36 == 13` (style 13). The decode
/// reads `type`/`frameX` without an activity check, as in the C#.
pub(crate) fn is_locked(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    let fx = t.frame_x;
    if t.kind == 21 {
        return (72..=106).contains(&fx)
            || (144..=178).contains(&fx)
            || (828..=1006).contains(&fx)
            || (1296..=1330).contains(&fx)
            || (1368..=1402).contains(&fx)
            || (1440..=1474).contains(&fx);
    }
    if t.kind == 467 {
        return fx / 36 == 13;
    }
    false
}

/// `Chest.IsLockedOrInUse` (`Chest.cs:174-185`): true when any player is
/// browsing the chest (`IsPlayerInChest`, `Chest.cs:267-277`) or the tile is
/// locked. The bank early-false (`bankChest` → false, `:176-184`) needs no
/// port arm: the banks are `Player.banks` slot arrays (M3-STORE-1 landed),
/// never `WorldChest` entries, so they never reach this fn — the early false
/// is vacuous (S1-P-i43, the stale M3-STORE-1 note retired).
/// Single-player wrapper over [`is_locked_or_in_use_any`]: the C# 255-player
/// loop (`IsPlayerInChest`) is the occupied-chest set, the local player's
/// `Player.chest` plus every remote peer's synced `PlayerNet.chest`
/// (`App::open_chest_indices`). An absent or removed slot is neither locked
/// nor in use (the C# instance method can only run on a found chest).
pub(crate) fn is_locked_or_in_use(
    chests: &[WorldChest],
    world: &World,
    idx: usize,
    open_player_chest: i32,
) -> bool {
    is_locked_or_in_use_any(chests, world, idx, &[open_player_chest])
}

/// The multi-player [`is_locked_or_in_use`]: `chest` is in use when ANY entry
/// of `open_chests` (every active player's `Player.chest`, c4652) names it —
/// the C# `for (int j = 0; j < 255; j++) if (Main.player[j].chest == i)`
/// (`IsPlayerInChest`, `Chest.cs:267-277`).
pub(crate) fn is_locked_or_in_use_any(
    chests: &[WorldChest],
    world: &World,
    idx: usize,
    open_chests: &[i32],
) -> bool {
    let Some(chest) = chests.get(idx).filter(|c| !is_removed(c)) else {
        return false;
    };
    if open_chests.contains(&(idx as i32)) {
        return true;
    }
    is_locked(world, chest.tile.0, chest.tile.1)
}

/// `Chest.UsingChest` (`Chest.cs:494-507`): the first active player browsing
/// chest `i`, or `-1`. Single-player wrapper over [`using_chest_any`] — the
/// C# player index collapses to this bool.
pub(crate) fn using_chest(chests: &[WorldChest], idx: usize, open_player_chest: i32) -> bool {
    using_chest_any(chests, idx, &[open_player_chest])
}

/// The multi-player [`using_chest`]: the 255-player scan (`Main.player[j].active
/// && Main.player[j].chest == i`, `Chest.cs:494-507`) over the occupied-chest
/// set (c4652).
pub(crate) fn using_chest_any(chests: &[WorldChest], idx: usize, open_chests: &[i32]) -> bool {
    chests.get(idx).is_some_and(|c| !is_removed(c)) && open_chests.contains(&(idx as i32))
}

/// `Chest.GetCurrentlyOpenChests` (`Chest.cs:279-290`): every active player's
/// open world-chest index (`chest > -1`), in player order. Single-player
/// wrapper over [`currently_open_chests_any`]; the banks (`-2..-5`) are
/// excluded exactly like the C#'s `> -1` gate.
pub(crate) fn currently_open_chests(open_player_chest: i32) -> Vec<usize> {
    currently_open_chests_any(&[open_player_chest])
}

/// The multi-player [`currently_open_chests`] (`Chest.cs:279-290`'s 255-player
/// scan, c4652): every `> -1` index of the occupied-chest set in order.
pub(crate) fn currently_open_chests_any(open_chests: &[i32]) -> Vec<usize> {
    open_chests
        .iter()
        .filter(|&&i| i > -1)
        .map(|&i| i as usize)
        .collect()
}

/// `Chest.UpdateChestFrames` (`Chest.cs:3617-3696`), the open/close lid
/// animation the world step runs once per tick (`Main.cs:18090`, after
/// `UpdateWorld_ServerOrClient` and before `_ambientWindSys.Update`). Every
/// live chest's `frameCounter` steps +1 while a player browses it, −1
/// otherwise (`:3649-3661`), floored at `eatingAnimationTime` then 0 and
/// capped at 10 (`:3670-3681`); the draw frame is 0 at counter 0, 2 at
/// counter 10, 1 between (`:3682-3693`). c1881: the in-use set is every
/// active player's open chest (`:3632-3648`) — the local player's
/// `open_container()` plus every remote peer's synced `PlayerNet.chest` —
/// passed in as `open_chests`; the removed slots are the C# null continue.
/// The eat-animation sound (`:3662-3665`, `PlaySound(7)` at
/// `eatingAnimationTime == 9 && frame == 1`) and the timer's decrement
/// (`:3666-3669`) ride verbatim. No producer sets the timer yet
/// (`AskForChestToEatItem`'s particle caller is unported), so both are
/// dormant but exact. Returns the chest indices whose `frame` hit 1 with
/// the eat timer at 9 this tick so the caller plays the cue (the audio
/// borrow stays out of the store walk).
pub(crate) fn update_chest_frames(chests: &mut [WorldChest], open_chests: &[i32]) -> Vec<usize> {
    let mut eat_cues = Vec::new();
    for (j, chest) in chests.iter_mut().enumerate() {
        if is_removed(chest) {
            continue; // `:3618` — the null slot
        }
        // `:3649-3661` — in use counts up, idle counts down.
        if open_chests.contains(&(j as i32)) {
            chest.frame_counter += 1;
        } else {
            chest.frame_counter -= 1;
        }
        // `:3662-3665` — the eat chime fires BEFORE the timer decrements.
        if chest.eating_animation_time == 9 && chest.frame == 1 {
            eat_cues.push(j);
        }
        // `:3666-3669` — the eat timer decays.
        if chest.eating_animation_time > 0 {
            chest.eating_animation_time -= 1;
        }
        // `:3670-3681` — the floor at the eat timer, then 0, then the 10 cap.
        if chest.frame_counter < chest.eating_animation_time {
            chest.frame_counter = chest.eating_animation_time;
        }
        if chest.frame_counter < 0 {
            chest.frame_counter = 0;
        }
        if chest.frame_counter > 10 {
            chest.frame_counter = 10;
        }
        // `:3682-3693` — the draw frame from the counter.
        chest.frame = if chest.frame_counter == 0 {
            0
        } else if chest.frame_counter == 10 {
            2
        } else {
            1
        };
    }
    eat_cues
}

// --- `.wld` persistence (M6-SAVE-1 phase 3) ---------------------------------
//
// `WorldFile.SaveChests:1632` (write) / `LoadChests:2754` (read), plus every
// fix-up the C# applies — the duplicate-position and tail passes
// (`LoadChests:2815-2834`), the pre-115 `FixDresserChests:3305`, the
// `Chest.FixLoadedData:3698` item chain (`Item.FixAgainstExploit`,
// `Item.cs:41680-41695`) and the save-side pre-pass that destroys chests with
// dead anchors (`SaveChests:1635-1668`). The plain wire records are
// `tr_core::wld::sections::{WldChest, WldChestSlot}` — the codec's both halves
// live there (`wld/sections/chests.rs`); this is the app-side seam the
// world-file wiring calls.

/// `LoadChests:2763-2814`: the file's records become the store entries, in
/// file order and index-stable (a dropped chest is a tombstone, not a
/// compaction — the C# array slot is nulled, `Chest.RemoveChest:128-136`, and
/// `Player.chest` holds the index). The tail clear (`:2831-2834`) is a no-op
/// here: the port's store is built fresh from the file, so nothing beyond the
/// loaded count exists. The item-level fix-ups run last, exactly as the C#
/// runs them in `LoadWorld_LastMinuteFixes` → `FixAgainstExploits:1887`
/// *after* every section has read.
///
/// The plain wrapper runs on a fresh seed-0 `Main.rand` stream (the `.plr`
/// reader's convention); production callers holding the live `Main.rand` pass
/// it through [`from_wld_with_rng`].
pub fn from_wld(records: &[WldChest]) -> Vec<WorldChest> {
    let mut rng = tr_core::UnifiedRandom::new(0);
    from_wld_with_rng(records, &mut rng)
}

/// [`from_wld`] with the load-time `Main.rand` stream: `LoadChests` runs
/// outside `WorldGen.isGeneratingOrLoadingWorld` (`WorldFile.cs:749` sets it
/// true only AFTER `LoadWorld_Version2` returns), so `Item.Prefix(byte)`'s
/// `unifiedRandom` is `Main.rand` (`Item.cs:522`) = the app's
/// `NamedRngs::global`.
pub fn from_wld_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    records: &[WldChest],
    rng: &mut T,
) -> Vec<WorldChest> {
    let mut chests = from_wld_v1_with_rng(records, rng);
    drop_duplicate_positions(&mut chests);
    fix_loaded_data(&mut chests);
    chests
}

/// A09-0251 — `LoadWorld_Version1_Old_BeforeRelease88` (`WorldFile.cs:3890-
/// 3930`): the pre-88 loader builds the 1000 `Chest.CreateWorldChest(l, x, y)`
/// records inline and never runs `LoadChests` (no duplicate `(x, y)` removal,
/// `:2815-2830`), `FixDresserChests` (`:2835-2838`) or `LoadWorld_LastMinute-
/// Fixes` → `FixAgainstExploits` (`:1877`, Version2 only). The raw stack /
/// kind / prefix of the file survive as read; only `Item.Prefix(byte)`
/// (`:3926`) pays its RNG re-roll on the load-time stream.
///
/// A09-0250 — because every record runs `Chest.CreateWorldChest(l, x, y)`,
/// two records at one `(x, y)` both stay in `Main.chest`, and the later
/// `Chest.Assign` (`Chest.cs:108-112`) leaves `_chestsByCoords[(x,y)]`
/// pointing at the LAST chest (`Chest.FindChest`). The earlier same-tile
/// copies are marked [`WorldChest::unfindable`] so [`find_chest`] resolves to
/// the last one, like the overwritten dictionary key.
pub fn from_wld_v1_with_rng<T: crate::prefix::PrefixRandom + ?Sized>(
    records: &[WldChest],
    rng: &mut T,
) -> Vec<WorldChest> {
    let mut chests: Vec<WorldChest> = records
        .iter()
        .map(|r| WorldChest {
            tile: (r.x, r.y),
            slots: slots_from_wld(&r.slots, r.max_items.max(0) as usize, &mut *rng),
            name: r.name.clone(),
            max_items: r.max_items.max(0) as usize,
            ..Default::default()
        })
        .collect();
    let mut last_at: std::collections::HashMap<(i32, i32), usize> =
        std::collections::HashMap::new();
    for (i, c) in chests.iter().enumerate() {
        last_at.insert(c.tile, i);
    }
    for (i, c) in chests.iter_mut().enumerate() {
        if last_at.get(&c.tile).is_some_and(|&last| last != i) {
            c.unfindable = true;
        }
    }
    chests
}

/// `chest.Resize(num3)` + `FillWithEmptyInstances` (`Chest.cs:114-126`,
/// `:152-159`): the loaded slot list is `maxItems` long, the C# array shape —
/// the implicit-air tail is materialized on load, and the free-slot walks the
/// generic transfers run see the same 40 (or per-chest N) entries.
fn slots_from_wld<T: crate::prefix::PrefixRandom + ?Sized>(
    records: &[WldChestSlot],
    max_items: usize,
    rng: &mut T,
) -> Vec<ItemSlot> {
    let mut slots: Vec<ItemSlot> = Vec::with_capacity(max_items);
    for rec in records.iter().take(max_items) {
        slots.push(slot_from_wld(rec, &mut *rng));
    }
    slots.resize(max_items, EMPTY_SLOT);
    slots
}

/// `LoadChests:2754-2771`'s item build: a stored record is
/// `item.netDefaults(type); item.stack = num6; item.Prefix(prefix)`. The
/// type-range guard of `SetDefaults` (`Item.cs:40861-40864`: a type at or past
/// `ItemID.Count` turns to air) runs here, as does `netDefaults`'s negative-id
/// switch (`Item.cs:1208-1361`: the legacy ids −1..−48 map to their real items
/// via [`registry::net_default`]). A negative id with no switch arm never
/// calls `SetDefaults`, so the fresh `new Item()` keeps `maxStack == 0`
/// (`Item.cs:156`); the stack written afterwards (`WorldFile.cs:2794`/`:2801`)
/// is clamped to 0 by `FixAgainstExploit:41687-41690` — the slot ends as air
/// (c4666). A non-negative type-0 slot went through `SetDefaults(0)` instead
/// (`maxStack` 9999), so it KEEPS the loaded stack and re-saves as
/// `(stack, type 0, prefix)` (`SaveChests:1693-1698`;
/// `FixAgainstExploit:41687-41690` clamps it to maxStack 9999, never to air);
/// `Item.Prefix` refuses prefixes on type 0 (`Item.cs:509-512`), so the prefix
/// stays 0 (a20-104). A record with `stack <= 0` is the bare air record.
///
/// `Item.Prefix(reader.ReadByte())` (`Item.cs:498-613`) runs on the stored
/// byte: `0` and non-prefixable kinds keep 0 (`:505-512`); an in-table prefix
/// whose `TryGetPrefixStatMultipliersForItem` (`:558`, `:1058-1074`) is a
/// stat no-op for this kind (e.g. Keen (3) on the Wooden Sword 24: damage 7 →
/// `Math.Round(7 * 1.05) == 7`) is rejected and re-rolled through the
/// `Next(4) → 0` / `RollAPrefix` loop (`:535-568`) on the load-time RNG
/// ([`crate::prefix::apply_loaded_prefix`] → `roll_prefix`), c4656-c4664; the
/// out-of-table reset of [`fix_against_exploit`] still runs afterwards.
fn slot_from_wld<T: crate::prefix::PrefixRandom + ?Sized>(
    rec: &WldChestSlot,
    rng: &mut T,
) -> ItemSlot {
    if rec.stack <= 0 {
        return EMPTY_SLOT; // bare `i16 0` — `new Item()` (type 0, stack 0)
    }
    let kind = if rec.kind < 0 {
        // `Item.netDefaults` negative switch (`Item.cs:1208-1361`): any
        // negative without a case leaves the fresh `new Item()` (type 0,
        // `maxStack == 0` — no `SetDefaults` ran), so `FixAgainstExploit`
        // (`Item.cs:41687-41690`) clamps the written stack to 0: air (c4666).
        let mapped = i16::try_from(rec.kind).map_or(0, registry::net_default);
        if mapped == 0 {
            return EMPTY_SLOT;
        }
        mapped
    } else {
        // `SetDefaults` folds `type >= ItemID.Count` to 0 (`Item.cs:40861-
        // 40864`); the generated registry is contiguous 0..ITEMS.len(), so a
        // missing row is the out-of-range fold too. A10-0010: the `SetDefaults`
        // epilogue also `TurnToAir()`s `ItemID.Sets.Deprecated` ids
        // (`Item.cs:41112-41115`), so those fold to air 0 as well (the
        // generated row keeps its own id but carries the air values).
        // A10-0029: the same epilogue re-points 226→227 (`Item.cs:3747-3749`)
        // and 1803-1807→1533-1537 (`:41107-41110`).
        u16::try_from(rec.kind)
            .ok()
            .filter(|k| {
                registry::get(*k).is_some() && !crate::item_sorting::DEPRECATED_ITEMS.contains(k)
            })
            .map(crate::itemdata::canonical_type)
            .unwrap_or(0)
    };
    ItemSlot {
        kind,
        name: registry::name(kind),
        count: rec.stack as u32,
        // `Item.Prefix(byte)` (`Item.cs:498-613`): `0`/non-prefixable kinds
        // keep 0 (`:505-512`); a rejected no-op prefix re-rolls here.
        prefix: u16::from(crate::prefix::apply_loaded_prefix(kind, rec.prefix, &mut *rng)),
    }
}

/// `LoadChests:2815-2830`: the duplicate `(x, y)` removal. The C# walks `l`
/// ascending, keeps the FIRST chest at a position and removes every later one
/// (`Chest.RemoveChest(l)`) — so the survivor is the earliest record, not the
/// last as a naive dedup would pick. `RemoveChest` (`Chest.cs:128-136`) also
/// runs `_chestsByCoords.Remove(new Point(chest.x, chest.y))`; the duplicate's
/// coords are the survivor's, so the key `Chest.Assign` (`Chest.cs:108-112`)
/// attached to the survivor is deleted and the dictionary is never rebuilt:
/// `Chest.FindChest` (`Chest.cs:509-516`) misses the survivor ([`WorldChest::
/// unfindable`]).
fn drop_duplicate_positions(chests: &mut Vec<WorldChest>) {
    let mut kept: Vec<((i32, i32), usize)> = Vec::new();
    for i in 0..chests.len() {
        if is_removed(&chests[i]) {
            continue;
        }
        let at = chests[i].tile;
        if let Some(first) = kept.iter().find(|&&(t, _)| t == at).map(|&(_, i)| i) {
            remove_chest(chests, i); // `LoadChests:2789`
            chests[first].unfindable = true; // `Chest.RemoveChest:128-136`
        } else {
            kept.push((at, i)); // `LoadChests:2793`
        }
    }
}

/// `Chest.FixLoadedData:3698-3705` over every chest's slots, in the C#'s
/// order: an out-of-range or banned item becomes air, an over-stack is clamped
/// to `maxStack`, an unrollable prefix is reset — `Item.FixAgainstExploit`
/// (`Item.cs:41680-41695`), one decision per item in that order.
pub(crate) fn fix_loaded_data(chests: &mut [WorldChest]) {
    for chest in chests.iter_mut().filter(|c| !is_removed(c)) {
        for slot in &mut chest.slots {
            fix_against_exploit(slot);
        }
    }
}

/// `Item.FixAgainstExploit` (`Item.cs:41680-41695`) for one slot: the banned
/// check first (it returns — an air item skips the stack/prefix arms), then
/// the stack clamp, then the prefix reset.
fn fix_against_exploit(slot: &mut ItemSlot) {
    if registry::get(slot.kind).is_none() || BANNED_IN_INVENTORY.contains(&slot.kind) {
        *slot = EMPTY_SLOT;
        return;
    }
    let max = registry::max_stack(slot.kind);
    if slot.count > max {
        slot.count = max;
    }
    if slot.prefix != 0 && !can_roll_prefix(slot.kind, slot.prefix) {
        slot.prefix = 0;
    }
}

/// `Item.CanRollPrefix` (`Item.cs:620-635`): the prefix must be in the kind's
/// own rollable table (`Item.GetRollablePrefixes`, `Item.cs:1101-1137` — the
/// port's `prefix::rollable_prefixes`).
fn can_roll_prefix(kind: u16, prefix: u16) -> bool {
    crate::prefix::rollable_prefixes(kind).is_some_and(|set| set.contains(&prefix))
}

/// `Item.FixAgainstExploit` (`Item.cs:41680-41695`) for one *tile-entity* slot
/// (`TeItem`: an item frame's/weapon rack's/food platter's held item, a hat
/// rack or display doll slot). The same one-decision-per-item order as
/// [`fix_against_exploit`], but the item tables (`registry::max_stack`,
/// `prefix::rollable_prefixes`) live in `tr-app` — tr-core's
/// `TileEntities::on_world_loaded` can only run the banned arm, so the clamp
/// and the prefix reset are this app-side seam. Air (the tr-core `None`) and
/// an unregistered kind short-circuit like the C#'s `TurnToAir` + `return`.
pub(crate) fn fix_against_exploit_te(slot: &mut Option<TeItem>) {
    if let Some(item) = slot.as_mut() {
        // A10-0010: `ReadExtraData`'s `item.netDefaults(type)` (`Item.cs:1358-
        // 1361`) runs the `SetDefaults` epilogue, which `TurnToAir()`s a
        // deprecated type (`Item.cs:41112-41115`): type 0, prefix 0, and the
        // stack read after it stays (`FixAgainstExploit` keeps a type-0 stack
        // inside `maxStack` 9999).
        if crate::item_sorting::DEPRECATED_ITEMS.contains(&item.kind) {
            item.kind = 0;
            item.prefix = 0;
        }
    }
    let dead = slot
        .as_ref()
        .is_some_and(|item| registry::get(item.kind).is_none() || banned_in_inventory(item.kind));
    if dead {
        *slot = None; // `TurnToAir(); return;`
        return;
    }
    let Some(item) = slot.as_mut() else {
        return;
    };
    // A09-0174: `Item.stack` is an `int` and `ReadExtraData` reads the wire
    // `short` signed (`TEItemFrame.cs:52`), so a negative stack (-1 stored as
    // 0xFFFF in the `u16` field) is never `> maxStack` and stays negative/air
    // (`Item.IsAir`, `Item.cs:379-389`) instead of clamping to `maxStack`.
    let max = registry::max_stack(item.kind).min(u32::from(u16::MAX));
    if i32::from(item.stack as i16) > max as i32 {
        item.stack = max as u16; // `if (stack > maxStack) { stack = maxStack; }`
    }
    if item.prefix != 0 && !can_roll_prefix(item.kind, u16::from(item.prefix)) {
        item.prefix = 0; // `ResetPrefix()`
    }
}

/// `WorldFile.ConvertOldTileEntities`'s old weapons-rack arm
/// (`WorldFile.cs:1137-1164`) -> `TEWeaponsRack.TryPlacing`
/// (`TEWeaponsRack.cs:136-153`): `item.SetDefaults(type)`, `item.Prefix(prefix)`,
/// `item.stack = 1`. The tr-core parser rewrites the 3x3, places the entity and
/// records the raw `(x, y, item_type, prefix)` in `LoadedWorld::old_rack_items`;
/// the item tables (`registry::net_default` + `prefix::roll_prefix`) and the
/// load-time `Main.rand` stream live here, so this seam completes the item:
/// negative types fold through `Item.netDefaults` (-1 -> 3521), `Item.Prefix`
/// validates/re-rolls the raw `int` prefix (including the `-1..-4` modes and
/// C#'s `(byte)rolledPrefix` truncation, `Item.cs:498-613`), and the stack is
/// the explicit `1` (`TEWeaponsRack.cs:151`).
pub(crate) fn apply_old_rack_items<T: crate::prefix::PrefixRandom + ?Sized>(
    world: &mut World,
    items: &[(i16, i16, i32, i32)],
    rng: &mut T,
) {
    for &(x, y, item_type, prefix) in items {
        let kind = if item_type < 0 {
            i16::try_from(item_type).map_or(0, registry::net_default)
        } else {
            // A10-0010: `TEWeaponsRack.TryPlacing`'s `SetDefaults(type)`
            // (`TEWeaponsRack.cs:149`) ends in `TurnToAir()` for deprecated ids
            // (`Item.cs:41112-41115`), so they fold to air 0 here too.
            // A10-0029: `SetDefaults` also re-points 226→227 and 1803-1807→1533-1537
            // (`Item.cs:3747-3749`, `:41107-41110`).
            u16::try_from(item_type)
                .ok()
                .filter(|k| {
                    registry::get(*k).is_some()
                        && !crate::item_sorting::DEPRECATED_ITEMS.contains(k)
                })
                .map(crate::itemdata::canonical_type)
                .unwrap_or(0)
        };
        let prefix = if kind == 0 {
            0
        } else {
            crate::prefix::roll_prefix(kind, prefix, &mut *rng) as u8
        };
        // `TileEntityType<TEWeaponsRack>.Place(x, y)` (`WorldFile.cs:1160`):
        // the parser placed the entity, but `apply_loaded` rebuilds the TE
        // books from the section records alone, so re-place it when the load
        // path runs after that rebuild.
        let occupied = world.tile_entities.get_at(x, y).map(|e| e.kind);
        match occupied {
            Some(TeKind::WeaponsRack) => {}
            Some(_) => continue,
            None => {
                world.tile_entities.place_unchecked(TeKind::WeaponsRack, x, y);
            }
        }
        let Some(entity) = world.tile_entities.get_at_mut(x, y) else {
            continue;
        };
        entity.data = TeData::Item(Some(TeItem {
            kind,
            prefix,
            stack: 1,
        }));
    }
}

/// `TELeashedEntityAnchorWithItem.OnWorldLoaded` (`TELeashedEntityAnchorWithItem.cs:38-45`),
/// the `FitsItem` re-check `LoadTileEntities` runs over `ByID`
/// (`WorldFile.cs:3415-3418`): a kite anchor keeps only
/// `ItemID.Sets.IsAKite` ids, a critter anchor only items whose
/// `ContentSamples.ItemsByType[t].makeNPC > 0`; any other type is cleared
/// to 0. The leashed-entity respawn half (`RespawnLeashedEntity`) is
/// M7-TE-2 and is not run here.
pub(crate) fn on_world_loaded_anchors(world: &mut World) {
    // `ItemID.Sets.IsAKite` (`ID/ItemID.cs`): the 24 kite item ids.
    const IS_A_KITE: [i32; 24] = [
        4367, 4368, 4369, 4370, 4371, 4379, 4610, 4611, 4612, 4613, 4648, 4649, 4650, 4651, 4669,
        4670, 4671, 4674, 4675, 4676, 4677, 4681, 4683, 4684,
    ];
    let ids: Vec<u32> = world.tile_entities.live_entities().map(|e| e.id).collect();
    for id in ids {
        let Some(entity) = world.tile_entities.by_id_mut(id) else {
            continue;
        };
        let kind = entity.kind;
        if let TeData::Anchor(item_type) = &mut entity.data {
            let fits = match kind {
                TeKind::KiteAnchor => IS_A_KITE.contains(item_type),
                TeKind::CritterAnchor => registry::make_npc(*item_type as u16) > 0,
                _ => true,
            };
            if !fits {
                *item_type = 0;
            }
        }
    }
}

/// `LoadWorld_LastMinuteFixes` → `FixAgainstExploits` (`WorldFile.cs:1877-1902`)
/// over the tile entities' `IFixLoadedData` holders: every held slot runs
/// [`fix_against_exploit_te`]. The match arm set is
/// [`tr_core::tile_entities::TileEntities::on_world_loaded`]'s twin
/// (`TEItemFrame`/`TEWeaponsRack`/`TEFoodPlatter`/`TEDeadCellsDisplayJar` are
/// all `TeData::Item`; `TEHatRack` → `HatRack`; `TEDisplayDoll` →
/// `DisplayDoll`), so the two passes together are the C# loop. Call it once
/// after `tr_core::wld::sections::tile_entities::apply_loaded` in the app's
/// load path (`crates/tr-app/src/app/mod.rs`, `load_world`).
pub(crate) fn fix_loaded_tile_entities(world: &mut World) {
    // `by_id` is tr-core-private; `live_entities` hands out the ids, and
    // tombstoned id slots carry `TeData::None` (no arm matches).
    let ids: Vec<u32> = world.tile_entities.live_entities().map(|e| e.id).collect();
    for id in ids {
        let Some(entity) = world.tile_entities.by_id_mut(id) else {
            continue;
        };
        match &mut entity.data {
            TeData::Item(slot) => fix_against_exploit_te(slot),
            TeData::HatRack(items, dyes) => {
                for slot in items.iter_mut().chain(dyes.iter_mut()) {
                    fix_against_exploit_te(slot);
                }
            }
            TeData::DisplayDoll {
                equip, dye, misc, ..
            } => {
                for slot in equip.iter_mut().chain(dye.iter_mut()) {
                    fix_against_exploit_te(slot);
                }
                fix_against_exploit_te(misc);
            }
            _ => {}
        }
    }
}

/// `FixDresserChests:3305-3318`, run by `LoadChests:2837` when the file's
/// version is below 115: every dresser anchor (tile 88 at a `frameX % 54 == 0`
/// / `frameY % 36 == 0` corner) gets a chest through
/// `Chest.CreateChest(i, j)` (`Chest.cs:590-604`) — which refuses a taken
/// anchor and a full store with the C# `-1`. The caller gates the version.
pub fn fix_dresser_chests(chests: &mut Vec<WorldChest>, world: &World) {
    for x in 0..world.width {
        for y in 0..world.height {
            let Some(t) = world.tile(x, y) else { continue };
            if !t.active() || t.kind != 88 {
                continue;
            }
            if t.frame_x % 54 != 0 || t.frame_y % 36 != 0 {
                continue;
            }
            // `Chest.CreateChest` → `FindEmptyChest` (`Chest.cs:522-541`):
            // a taken anchor or a full store is the C# `-1`, silently skipped.
            let Some(i) = find_empty_chest(chests, x, y) else {
                continue;
            };
            create_chest(chests, x, y);
            // `CreateWorldChest`'s `FillWithEmptyInstances` (`Chest.cs:107-109`,
            // `:157-164`): the created chest carries `maxItems` real entries,
            // not the open path's lazy empty list.
            if let Some(chest) = chests.get_mut(i) {
                let max = chest.max_items;
                chest.slots.resize(max, EMPTY_SLOT);
            }
        }
    }
}

/// `SaveChests:1609-1642`'s pre-pass: a chest whose four anchor cells are not
/// all active `tileContainer` tiles is destroyed *before* the write — the C#
/// mutates `Main.chest` here, and the section then writes only the survivors.
/// The port does the same to its store (the tombstone keeps the C#'s index
/// stability); [`to_wld`] skips the tombstoned, so the chests really are
/// dropped from the file.
pub fn destroy_invalid_anchors(chests: &mut Vec<WorldChest>, world: &World) {
    for i in 0..chests.len() {
        if is_removed(&chests[i]) {
            continue;
        }
        let (x, y) = chests[i].tile;
        let mut dead = false;
        'anchors: for dx in 0..=1 {
            for dy in 0..=1 {
                // `j < 0 || k < 0 || j >= maxTilesX || k >= maxTilesY`
                // (`:1621`) — the port's tile probe covers both bounds.
                let Some(t) = world.tile(x + dx, y + dy) else {
                    dead = true;
                    break 'anchors;
                };
                if !t.active() || !is_tile_container(t.kind) {
                    dead = true;
                    break 'anchors;
                }
            }
        }
        if dead {
            remove_chest(chests, i); // `Chest.RemoveChest(i)` (`:1636`)
        }
    }
}

/// `SaveChests:1644-1673`: the store entries become the section's wire list.
/// Tombstones are skipped (the C# `chest == null` continue), each slot writes
/// the bare `i16 0` for air and `(stack, type, prefix)` otherwise, and every
/// chest writes exactly `maxItems` records — the port's implicit airs are
/// materialized for the file (`SaveChests:1655`'s `l < maxItems` loop).
pub fn to_wld(chests: &[WorldChest]) -> Vec<WldChest> {
    chests
        .iter()
        .filter(|c| !is_removed(c))
        .map(|c| WldChest {
            x: c.tile.0,
            y: c.tile.1,
            name: c.name.clone(),
            max_items: c.max_items as i32,
            slots: (0..c.max_items)
                .map(|i| slot_to_wld(c.slots.get(i).copied().unwrap_or(EMPTY_SLOT)))
                .collect(),
        })
        .collect()
}

/// `SaveChests:1657-1672`: an air slot is the bare `i16 0`; a stored item
/// writes its stack first and — because the stack is positive — the
/// `(type, prefix)` pair. The stack is the C#'s `(short)item.stack` cast, so a
/// count above `i16::MAX` wraps exactly as the C# unchecked cast does (no
/// legit store reaches it: `maxStack` caps at 9999).
fn slot_to_wld(slot: ItemSlot) -> WldChestSlot {
    // `SaveChests:1684-1698` — a null slot OR an
    // `ItemsThatShouldNotBeInInventory` kind writes the bare `i16 0`
    // (`ItemID.Sets.ItemsThatShouldNotBeInInventory`, the same
    // [`banned_in_inventory`] set the loader's `FixAgainstExploit` drops).
    // There is NO `type == 0` term: a type-0 slot with a positive stack still
    // writes `stack` + `(type 0, prefix)` (`:1693-1698`, a20-104), so only the
    // stack-0 air is the bare `i16 0`.
    if slot.count == 0 || banned_in_inventory(slot.kind) {
        return WldChestSlot::default();
    }
    WldChestSlot {
        stack: slot.count as i16,
        kind: slot.kind as i32,
        prefix: slot.prefix as u8,
    }
}

// --- Panel name defaulting (M3-CHEST-UI phase 3) ----------------------------
//
// `ChestUI.DrawName`'s tile-style chain (`ChestUI.cs:124-140`). The vanilla
// strings ride the `LegacyChestType.*` / `LegacyChestType2.*` /
// `LegacyDresserType.*` localization rows (`lang::chest_type`/`chest_type2`/
// `dresser_type`, the shipped `Terraria.Localization.Content.*.Legacy.json`
// under `decompiled/` — S1-P-i43 retired the "not on disk" claim). The
// generated item table is the FALLBACK for a manager without loaded
// resources (the headless default) — the item placing `(tile, place_style)`
// carries the same en-US string minus the localization's punctuation (the
// "Dead Man's Chest" apostrophe lives in `ItemName.DeadMansChest`,
// `en-US.Items.json:4232`, NOT in the `ItemID` identifier split). The `.wld`
// load path takes its names from the file (`LoadChests:2735`) instead.

/// The chest's default name from the tile at the panel's origin
/// (`ChestUI.cs:124-140`): tile 21 → `Lang.chestType[frameX / 36]`, tile 467
/// style 4 → `Lang.GetItemNameValue(3988)`, tile 467 →
/// `Lang.chestType2[frameX / 36]`, tile 88 → `Lang.dresserType[frameX / 54]`.
/// The live localization rows first (the `{ItemName.*}` copy commands
/// expand through the manager); [`chest_type_name`] is the resource-less
/// fallback. An empty string when the style has no name (styles that cannot
/// occur through placement).
pub(crate) fn default_chest_name(kind: u16, frame_x: i16) -> String {
    if kind == 21 {
        // `Lang.cs:503-506`: `chestType[52..]` aliases `chestType[0]`.
        let style = frame_x as i32 / 36;
        let style = if style >= 52 { 0 } else { style };
        let key = format!("LegacyChestType.{style}");
        if crate::lang::exists(&key) {
            return crate::lang::chest_type(style as usize);
        }
        return chest_type_name(style, 21);
    }
    if kind == 467 {
        // `ChestUI.cs:129-131`: the Dead Man's Chest is style 4 —
        // `Lang.GetItemNameValue(3988)` ("Dead Man's Chest", the apostrophe
        // the generated identifier split drops).
        let style = frame_x as i32 / 36;
        if style == 4 {
            return crate::lang::item_name(3988);
        }
        let key = format!("LegacyChestType2.{style}");
        if crate::lang::exists(&key) {
            return crate::lang::chest_type2(style as usize);
        }
        return chest_type_name(style, 467);
    }
    if kind == 88 {
        let style = frame_x as i32 / 54;
        let key = format!("LegacyDresserType.{style}");
        if crate::lang::exists(&key) {
            return crate::lang::dresser_type(style as usize);
        }
        return chest_type_name(style, 88);
    }
    String::new()
}

/// The `LegacyChestType.{style}` / `LegacyChestType2.{style}` /
/// `LegacyDresserType.{style}` string for a `(tile, style)`: the vanilla name
/// of the item that places it. Tile 21's non-placeable locked frames render
/// the vanilla `Locked <twin>` pattern — `Chest.Lock` shifts the style by +1
/// (frameX +36) or +5 (frameX +180, the biome chests 18-22), `Chest.cs:449-464`,
/// and the localization table names those frames "Locked <chest>" (styles
/// 2/4 are the pinned "Locked Gold/Shadow Chest").
fn chest_type_name(style: i32, kind: u16) -> String {
    let find = |place_style: i32| {
        crate::itemdata::ITEMS
            .iter()
            .find(|d| d.tile == Some(kind) && d.place_style == place_style)
            .map(|d| d.name)
    };
    // `Lang.cs:503-506`: `chestType[52..]` aliases `chestType[0]` (the table
    // is 54 entries for a style space that stops at 53).
    let style = if kind == 21 && style >= 52 { 0 } else { style };
    if let Some(name) = find(style) {
        return name.to_string();
    }
    let twin = match (kind, style) {
        (21, 2) | (21, 4) | (21, 36) | (21, 38) | (21, 40) => Some(style - 1),
        (21, 23..=27) => Some(style - 5),
        _ => None,
    };
    twin.and_then(find)
        .map(|name| format!("Locked {name}"))
        .unwrap_or_default()
}

// --- Open/close + locking interaction (M3-CHEST-UI phase 2) ----------------
//
// The `Player.cs` chest branch (1.4.6.2 line numbers; the older citations in
// the S1-P-i43 notes below are 1.4.5.8 offsets): the right-click open path
// (`TileInteractionsUse`, `Player.cs:33370-33575`), `Player.OpenChest`
// (`:33825-33846`) and the per-tick range close
// (`HandleBeingInChestRange`, `:31303-31385` + the hitbox table
// `:31387-31412`), plus `Chest.Lock`/`Chest.Unlock` (`Chest.cs:342-492`).
// S1-P-i43 landed the rigged-chest wire trip (`:33233`/:33253-33258),
// `Main.stackSplit = 600` (`:33117`/:33232), the void-bag key fallback
// (`:33200-33221`) and the `editedChestName` client flush
// (`:33097-33101`/:32883-32887). The bank tiles 29/97/463/491 ride
// editing.rs's `BankOpen` arm (M3-STORE-1). The net `52 LockAndUnlock`
// key-walk sends (`:33195-33198`/:33216-33219) ride
// [`try_open_chest_at_cursor`] under the Client role. Also landed here: the
// `:33557` 600-tick dead-man's-chest death window (the client ask and the
// SP/rigged arms both arm it) and the `HandleSpecialEvent(16)` band, which
// [`toggle_open`] fires for every container kind that reaches the shared
// `num77 != -1` open arm (`Player.cs:33557-33564`, the basic chests 21/467
// and the banks 29/97/463/491; the C# dresser arm at `:33176-33251` has no
// such band); `NotifyProgressionEvent(19/20)` rides `unlock_progression`.

/// `TileID.Sets.BasicChest` (`TileID.cs:570`) — the world-chest tiles the
/// open/lock paths serve. The bank families (29/97/463/491) ride the
/// editing.rs `BankOpen` arm (M3-STORE-1), never this decode.
fn is_basic_chest(kind: u16) -> bool {
    kind == 21 || kind == 467
}

/// The 2×2 chest's top-left tile from a clicked cell
/// (`Player.cs:33062-33066`): the frame's sheet column reduced mod 2 (the
/// `for (num74 = frameX / 18; num74 > 1; num74 -= 2)` loop) and the row from
/// `frameY / 18`. `None` unless the cell is an active `BasicChest` tile (the
/// C# interaction chain only runs on active tiles, `:32035-32041`).
fn chest_origin(world: &World, x: i32, y: i32) -> Option<(i32, i32)> {
    let t = world.tile(x, y)?;
    if !t.active() || !is_basic_chest(t.kind) {
        return None;
    }
    let mut col = t.frame_x / 18;
    while col > 1 {
        col -= 2;
    }
    Some((x - col as i32, y - (t.frame_y / 18) as i32))
}

/// The locked chest's key item id (`Player.cs:33457-33493`) — frame-derived,
/// not style-table-derived: 327 (golden key) default, 329 (shadow key) for
/// `frameX` 144-178, `1533 + (style - 23)` (the biome keys) for 828-1006 and
/// 4714 (temple key) for tile 467 style 13.
fn locked_key_id(world: &World, x: i32, y: i32) -> u16 {
    let Some(t) = world.tile(x, y) else {
        return 327;
    };
    let fx = t.frame_x;
    let mut key = 327u16;
    if t.kind == 21 {
        if (144..=178).contains(&fx) {
            key = 329; // `:33464-33467`
        }
        if (828..=1006).contains(&fx) {
            // `:33468-33479` — the style column: `frameX / 18` halved down
            // (`num78`/`num79`), the key ids 1533-1537.
            let mut col = fx / 18;
            let mut style = 0i16;
            while col >= 2 {
                col -= 2;
                style += 1;
            }
            key = (1533 + (style - 23)) as u16;
        }
    } else if t.kind == 467 && fx / 36 == 13 {
        key = 4714; // `:33481-33489`
    }
    key
}

/// `Chest.Unlock` (`Chest.cs:342-421`): shift the locked frames off the 2×2
/// (`-36`, or `-180` for the Plantera-gated styles 23-27; `-36` for tile 467
/// style 13, also gated — `Chest.cs:372`/:393). Any missing tile of the 2×2
/// refuses (`:344-347`); an unsupported style refuses (`default`/`else`).
/// `plant_boss` is `NPC.downedPlantBoss` — the open path passes
/// `World.downed_plant_boss` (tr-core/world.rs:207, S1-P-i43 retired the
/// recorded `true` fallback). The frames only: the sound (22,
/// `Chest.cs:404`), the progression (`:361`/:378/:399) and the 4-per-tile
/// dust (`:414-417`) are the caller's — the click path fires them itself and
/// the net callers use [`unlock_chest_and_notify`], which plays both under
/// the message-time bare `Main.rand` stream. Returns whether the unlock
/// happened — an unknown tile kind shifts by 0 and answers true (the C#
/// outer switch has no `default`).
pub(crate) fn unlock_chest(world: &mut World, x: i32, y: i32, plant_boss: bool) -> bool {
    for &(dx, dy) in &[(0, 0), (1, 0), (0, 1), (1, 1)] {
        if world.tile(x + dx, y + dy).is_none() {
            return false;
        }
    }
    // `Chest.cs:348-403` — the style table (`num2 = frameX / 36`).
    let (kind, style) = {
        let t = world.tile(x, y).expect("the origin tile was just checked");
        (t.kind, t.frame_x / 36)
    };
    let shift = match kind {
        21 => match style {
            2 | 4 | 36 | 38 | 40 => 36,
            23..=27 => {
                if !plant_boss {
                    return false; // `Chest.cs:372-375`
                }
                180
            }
            _ => return false, // `Chest.cs:386-387`
        },
        467 => {
            if style != 13 {
                return false; // `Chest.cs:391,402`
            }
            if !plant_boss {
                return false; // `Chest.cs:393-396`
            }
            36
        }
        // `Chest.cs:353-403` — the outer switch has no `default`: a tile kind
        // other than 21/467 leaves `num` at 0, so the shift is a no-op and
        // the call still answers true (the sound/loop run either way).
        _ => 0,
    };
    // `Chest.cs:404-421` — every 2×2 tile of the chest's type shifts.
    shift_chest_frames(world, x, y, kind, -shift);
    true
}

/// `Chest.Lock` (`Chest.cs:424-492`): the mirror shift (`+36`, or `+180` for
/// the Plantera-gated styles 18-22; tile 467 style 12 → 13, gated —
/// `Chest.cs:450`/:468). Its player-side caller (the lock-item use arm,
/// `Player.cs:42002-42062` `PlaceThing_LockChest`, called from `PlaceThing`
/// `:39982`) is the `editing.rs` tile-use path; the function is ported +
/// tested for the DW-2.5 table.
/// An unknown tile kind shifts by 0 and answers true (the C# outer switch
/// has no `default`); the net callers fire the 467-style-12 progression
/// through [`lock_chest_and_notify`].
pub(crate) fn lock_chest(world: &mut World, x: i32, y: i32, plant_boss: bool) -> bool {
    for &(dx, dy) in &[(0, 0), (1, 0), (0, 1), (1, 1)] {
        if world.tile(x + dx, y + dy).is_none() {
            return false;
        }
    }
    // `Chest.cs:434-477` — the style table.
    let (kind, style) = {
        let t = world.tile(x, y).expect("the origin tile was just checked");
        (t.kind, t.frame_x / 36)
    };
    let shift = match kind {
        21 => match style {
            1 | 3 | 35 | 37 | 39 => 36,
            18..=22 => {
                if !plant_boss {
                    return false; // `Chest.cs:450-453`
                }
                180
            }
            _ => return false, // `Chest.cs:461-462`
        },
        467 => {
            if style != 12 {
                return false; // `Chest.cs:476`
            }
            if !plant_boss {
                return false; // `Chest.cs:468-471`
            }
            36
        }
        // `Chest.cs:434-477` — the outer switch has no `default`: an unknown
        // tile kind shifts by 0 and still answers true.
        _ => 0,
    };
    // `Chest.cs:479-490` — every 2×2 tile of the chest's type shifts.
    shift_chest_frames(world, x, y, kind, shift);
    true
}

/// `Player.PlaceThing_LockChest` (`Player.cs:42002-42062`): the Chest Lock
/// (item 5328) use arm, called from `PlaceThing` (`:39982`) between the
/// extractinator (`:39981`) and the tile/wall routes (`:39985-39986`). The
/// caller owns the `ItemTimeIsZero && itemAnimation > 0 && controlUseItem`
/// gate and the reach gate (`IsInTileInteractionRange(Simple, item.tileBoost
/// + blockRange)`); this checks the item, the active container (`IsAContainer`
/// is {21, 467, 88} and 88 is excluded — the remaining 21/467 are the basic
/// chests), the `frameX / 36` style gate, decodes the anchor, runs `Chest.Lock`
/// (sound 22 included, `Chest.cs:478`), spends one lock and sends the client
/// `52` action 3. Returns whether the lock happened. (c4670)
pub(crate) fn place_thing_lock_chest(app: &mut App, tx: i32, ty: i32) -> bool {
    let held = app.inventory[app.selected];
    if held.kind != 5328 || held.count == 0 {
        return false;
    }
    let Some(tile) = app.world.tile(tx, ty).copied() else {
        return false;
    };
    if !tile.active() || !is_basic_chest(tile.kind) {
        return false;
    }
    let style = tile.frame_x / 36;
    match tile.kind {
        21 => {
            if !matches!(style, 1 | 3 | 18..=22 | 35 | 37 | 39) {
                return false; // `:42016-42031`
            }
        }
        467 => {
            if style != 12 {
                return false; // `:42034-42037`
            }
        }
        _ => return false,
    }
    // Anchor decode (`:42044-42049`): the frame column halved down, row from
    // `frameY / 18`.
    let mut col = tile.frame_x / 18;
    while col > 1 {
        col -= 2;
    }
    let ox = tx - col as i32;
    let oy = ty - (tile.frame_y / 18) as i32;
    let downed_plant = app.world.downed_plant_boss;
    let progression = lock_progression(tile.kind, style);
    if !lock_chest(&mut app.world, ox, oy, downed_plant) {
        return false;
    }
    // `Chest.cs:473` — `Chest.Lock` fires the progression event itself, so
    // the local Lock item path credits BIG_BOOTY just like the net 52 arm.
    if let Some(id) = progression {
        let _ = app.notify_progression_net(id);
    }
    // `:42052-42056` — spend one lock; an emptied slot becomes `new Item()`.
    let slot = &mut app.inventory[app.selected];
    slot.count = slot.count.saturating_sub(1);
    if slot.count == 0 {
        *slot = EMPTY_SLOT;
    }
    // `Chest.cs:478` — `Chest.Lock` plays sound 22 at the chest origin.
    app.audio
        .play_single_voice("Unlock", ox as f32 * 16.0, oy as f32 * 16.0);
    // `:42057-42060` — `if (Main.netMode == 1) NetMessage.SendData(52, ...,
    // 3f, num2, num3)`.
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::LockAndUnlock(crate::net::LockAndUnlock {
            action: 3,
            x: ox as i16,
            y: oy as i16,
        }));
    }
    true
}

/// The progression event `Chest.Unlock` fires for this style
/// (`Chest.cs:361` the Golden Chest's 19, `:378` the Plantera-gated styles'
/// 20, `:399` the Lihzahrd chest's 20). The frame table above answers the
/// unlock; the progression ids sit in the same two arms there.
fn unlock_progression(kind: u16, style: i16) -> Option<u32> {
    match (kind, style) {
        (21, 2) => Some(19),
        (21, 23..=27) => Some(20),
        (467, 13) => Some(20),
        _ => None,
    }
}

/// The progression event `Chest.Lock` fires for this style
/// (`Chest.cs:473` — the 467 style-12 Lihzahrd arm is Lock's only
/// `NotifyProgressionEvent`; the 21 arms have none).
fn lock_progression(kind: u16, style: i16) -> Option<u32> {
    match (kind, style) {
        (467, 12) => Some(20),
        _ => None,
    }
}

/// [`unlock_chest`] plus the effects `Chest.Unlock` runs after the frame
/// shift (`Chest.cs:399` progression, `:404` `SoundEngine.PlaySound(22, X * 16,
/// Y * 16)`, `:414-417` the 4-per-tile dust). The bare function stays
/// `&mut World` for the click path (which reads the pre-shift style and fires the id through its
/// own loop) and the tests; the net `52` apply callers have no click path of
/// their own, so they take this wrapper — the pre-shift style is read before
/// the frames move, and the event fires only when the unlock actually ran
/// (the Plantera-gate refusals return false before the C# event).
/// A09-0143: [`unlock_chest_and_notify`] with the dispatch server role
/// (`Some(server)` inside `host_event`, where `app.net` is swapped to `Off`):
/// the progression `98` then fans out through `server` instead of firing the
/// host's local listener (`AchievementsHelper.cs:227-236`).
pub(crate) fn unlock_chest_and_notify_on(
    app: &mut App,
    x: i32,
    y: i32,
    plant_boss: bool,
    server: Option<&crate::net::Server>,
) -> bool {
    let progression = app
        .world
        .tile(x, y)
        .and_then(|t| unlock_progression(t.kind, t.frame_x / 36));
    let unlocked = unlock_chest(&mut app.world, x, y, plant_boss);
    if unlocked {
        if let Some(id) = progression {
            let _ = app.notify_progression_net_on(server, id);
        }
        // `Chest.cs:404` — `SoundEngine.PlaySound(22, X * 16, Y * 16)`.
        app.audio
            .play_single_voice("Unlock", x as f32 * 16.0, y as f32 * 16.0);
        // `Chest.cs:414-417` — 4 dusts per matched 2×2 tile on the
        // message-time bare `Main.rand` stream (c3024/c3025).
        unlock_dust(app, x, y, true);
    }
    unlocked
}

pub(crate) fn unlock_chest_and_notify(app: &mut App, x: i32, y: i32, plant_boss: bool) -> bool {
    unlock_chest_and_notify_on(app, x, y, plant_boss, None)
}

/// [`lock_chest`] plus `Chest.Lock`'s progression event and cue
/// (`Chest.cs:473`/`:478`) — the net `52` apply callers' wrapper, the
/// [`unlock_chest_and_notify`] twin.
pub(crate) fn lock_chest_and_notify(app: &mut App, x: i32, y: i32, plant_boss: bool) -> bool {
    lock_chest_and_notify_on(app, x, y, plant_boss, None)
}

/// A09-0143: the [`lock_chest_and_notify`] twin of
/// [`unlock_chest_and_notify_on`].
pub(crate) fn lock_chest_and_notify_on(
    app: &mut App,
    x: i32,
    y: i32,
    plant_boss: bool,
    server: Option<&crate::net::Server>,
) -> bool {
    let progression = app
        .world
        .tile(x, y)
        .and_then(|t| lock_progression(t.kind, t.frame_x / 36));
    let locked = lock_chest(&mut app.world, x, y, plant_boss);
    if locked {
        if let Some(id) = progression {
            let _ = app.notify_progression_net_on(server, id);
        }
        // `Chest.cs:478` — `SoundEngine.PlaySound(22, X * 16, Y * 16)` (Lock
        // has no dust loop).
        app.audio
            .play_single_voice("Unlock", x as f32 * 16.0, y as f32 * 16.0);
    }
    locked
}

/// W4-f6 wiring — `Chest.Unlock`'s 4-per-tile dust (`Chest.cs:414-417`,
/// site 416): the unlock click runs inside `Player.ItemCheck` →
/// `TileInteractionsUse` (`Player.cs:33496`/:33522), under the
/// `UpdatePlayers` swap (`Main.cs:17754`) — NOT the bare global the staged
/// doc guessed. The match flags read the PRE-shift frames (the C# reads
/// `tileSafely2.type == type2` inside the same loop that shifts). ZERO
/// explicit rand — only the pool internals roll.
fn unlock_dust(app: &mut App, ox: i32, oy: i32, net_global: bool) {
    let Some(origin) = app.world.tile(ox, oy) else {
        return;
    };
    let kind = origin.kind;
    let matched = [
        app.world.tile(ox, oy).is_some_and(|t| t.kind == kind),
        app.world.tile(ox, oy + 1).is_some_and(|t| t.kind == kind),
        app.world.tile(ox + 1, oy).is_some_and(|t| t.kind == kind),
        app.world.tile(ox + 1, oy + 1).is_some_and(|t| t.kind == kind),
    ];
    let ctx = app.spawn_ctx();
    // The click path runs under the `UpdatePlayers` swap; the net `52`
    // handler replays `Chest.Unlock` outside every swap (bare `Main.rand`).
    let rng = if net_global {
        app.rngs.global()
    } else {
        app.rngs.stream(crate::app::RngKey::UpdatePlayers)
    };
    crate::world_dust::chest_unlock_dust(
        (ox, oy),
        matched,
        rng,
        &mut app.dust,
        &ctx,
        &app.world,
    );
}

/// The shared `Unlock`/`Lock` frame pass (`Chest.cs:405-421`/:479-490): the
/// shift applies to every 2×2 tile whose type matches the chest's.
fn shift_chest_frames(world: &mut World, x: i32, y: i32, kind: u16, shift: i16) {
    for dx in 0..=1 {
        for dy in 0..=1 {
            if let Some(t) = world.tile_mut(x + dx, y + dy) {
                if t.kind == kind {
                    t.frame_x += shift;
                }
            }
        }
    }
}

/// `Player.OpenChest` (`Player.cs:33825-33846`): the index, the crafting
/// panel close (`NewCraftingUI.Close(quiet: true)` `:33836`), the inventory
/// open (`Main.playerInventory = true` `:33837`) and the tile origin — set
/// for the banks too (`:33844-33845`), or the per-tick range close would
/// probe a stale tile. The `ItemSlot.SetGlowForChest` half NOW LANDS below
/// (W4-g56 void-chain item 5, `ui/glow.rs` — research/274 §4 keep-one); the
/// input-navigator arms stay unported UI state (`:33838-33843`).
///
/// The browsed chest's 40-slot window materializes on open: the C#
/// `Chest.item[]` is 40 real entries for every chest (`Chest.cs:107-109`,
/// `Chest.CreateWorldChest` fills them), and the generic `bank.rs` transfers
/// walk all 40 free slots (`ChestUI.cs:1262-1287`'s `item2[j].stack == 0`,
/// `:1115-1147`'s refill) — a scan the implicit-air `Vec` tail hides when it
/// is not stored. Never-opened store entries stay empty, so the lazy-store
/// memory shape (the plan's "`Vec<ItemSlot>` implicit-air kept" decision)
/// only grows to the C#'s own per-chest shape for chests the player opens.
fn open_chest(app: &mut App, x: i32, y: i32, new_chest: i32) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    p.chest = new_chest;
    p.chest_x = x;
    p.chest_y = y;
    app.crafting_open = false;
    app.inventory_open = true;
    if new_chest >= 0 {
        if let Some(c) = app.world_chests.get_mut(new_chest as usize) {
            // `Chest.item[]` is `maxItems` real entries (`Chest.cs:107-109`) —
            // the generic `bank.rs` transfers walk them all; the chest's own
            // count is the file's per-chest one.
            c.slots.resize(c.max_items, EMPTY_SLOT);
        }
    }
    // W4-g56 — `ItemSlot.SetGlowForChest(currentContainer)` (`Player.cs:33508-
    // 33515`): the open clears the chest glow arrays (and grows them to the
    // container's `maxItems`). The `CoinSlot.ForceSlotState(j, 3, ...)` half
    // (`ItemSlot.cs:488-491`) resets the coin-cell ranks for the open window.
    let max_items = if new_chest >= 0 {
        app.world_chests
            .get(new_chest as usize)
            .map_or(crate::chest::DEFAULT_MAX_ITEMS as usize, |c| c.max_items)
    } else {
        crate::bank::BANK_SLOTS
    };
    app.slot_glow.set_glow_for_chest(max_items);
    for j in 0..max_items {
        let (kind, count) = if new_chest >= 0 {
            app.world_chests
                .get(new_chest as usize)
                .and_then(|c| c.slots.get(j))
                .map_or((0, 0), |s| (s.kind, s.count))
        } else {
            app.player
                .as_ref()
                .and_then(|p| crate::bank::bank_for_chest(new_chest).map(|bi| p.banks[bi][j]))
                .map_or((0, 0), |s| (s.kind, s.count))
        };
        app.coin_slot.force_slot_state(j as i32, 3, kind, count);
    }
}

/// `Player.cs:33230-33252` — the open toggle shared by every container kind
/// (the bank tiles land here from editing.rs's `BankOpen` arm, the world
/// chests from [`try_open_chest_at_cursor`]): the same index closes (sound
/// 11), a fresh open plays 10 (the `frameX 36..72` gold-chest style-1 special
/// event 16 arm `:33243-33246` fires I_AM_LOOT's `Peek`), a re-open with
/// another container already open plays 12. `Main.stackSplit = 600`
/// (`:33232`) arms the transfer cooldown for EVERY resolved container,
/// close included (S1-P-i43 — the C# sets it before the three-way branch).
/// Returns the legacy sound id (the `SoundEngine.PlaySound` argument) so
/// the caller plays it and the tests pin it.
pub(crate) fn toggle_open(app: &mut App, x: i32, y: i32, new_chest: i32) -> u32 {
    let Some(current) = app.player.as_ref().map(|p| p.chest) else {
        return 0; // no player — no container state (the front screens park the routes)
    };
    // W4-g56 — the tile-vault open's `disableVoidBag` guard (`Player.cs:33134-
    // 33139`): `case 4: if (this.disableVoidBag < 0) num76 = -5;` — a locked
    // vault slot leaves `num76 = -1`, so the shared open block (`:33230`)
    // never runs (no stackSplit, no toggle, no cue). The net-slot lock is
    // MP-only (`Player.disable_void_bag`); SP keeps −1 and always opens.
    if new_chest == -5 && app.player.as_ref().is_some_and(|p| p.disable_void_bag >= 0) {
        return 0;
    }
    app.stack_split = 600; // `:33232` — `Main.stackSplit = 600`, before the branch
    if new_chest == current {
        if let Some(p) = app.player.as_mut() {
            p.chest = -1; // `:33236` — `chestX/Y` stay
        }
        return 11; // `:33237`
    }
    let was_closed = current == -1; // `:33239`
    open_chest(app, x, y, new_chest);
    if was_closed {
        // `Player.cs:33557-33564`: the shared `num77 != -1` open arm reaches
        // every container kind (basic chests 21/467 and the banks
        // 29/97/463/491, `:33370-33400`) and fires
        // `AchievementsHelper.HandleSpecialEvent(16)` when the origin's
        // frameX is in 36..72, which completes I_AM_LOOT's `Peek` flag
        // (`AchievementsHelper.cs:346-348`). The dresser (tile 88) is the
        // prior arm (`:33176-33251`), never this block (c4677).
        if app.world.tile(x, y).is_some_and(|t| {
            t.kind != 88 && (36..72).contains(&i32::from(t.frame_x))
        }) {
            // W4-c36: the row-targeted `GetCondition("I_AM_LOOT", "Peek")
            // .Complete()` (`AchievementsHelper.cs:346-348`) — the broadcast
            // form would also close any future "Peek" row.
            let _ = app.achievements.complete_condition("I_AM_LOOT", "Peek");
        }
        10 // `:33242`
    } else {
        12 // `:33251`
    }
}

/// The container-tile origin decode the C# runs ahead of the shared open
/// block (`Player.cs:33060-33079`): the frame's sheet column reduced mod 2
/// and the row from `frameY / 18` — `chest_origin`'s loop — plus the 463/491
/// adjustment (`frameX != 36 ? +1 : -1`, `y += 2`) that lands on the 3×4
/// bbox anchor the hitbox table expects (`:31103-31105`). editing.rs's
/// `BankOpen` arm feeds the pair to [`toggle_open`] (the C# passes the same
/// `num74/num75` to `OpenChest`, `:33241`/:33249).
pub(crate) fn bank_open_origin(world: &World, x: i32, y: i32) -> (i32, i32) {
    let Some(t) = world.tile(x, y) else {
        return (x, y);
    };
    let mut col = t.frame_x / 18;
    while col > 1 {
        col -= 2;
    }
    let mut ox = x - col as i32;
    let mut oy = y - (t.frame_y / 18) as i32;
    if t.kind == 463 || t.kind == 491 {
        ox += if t.frame_x != 36 { 1 } else { -1 };
        oy += 2;
    }
    (ox, oy)
}

pub(crate) fn play_menu_sound(app: &mut App, legacy_id: u32) {
    // `SoundID.MenuOpen/MenuClose/MenuTick = 10/11/12` (`SoundID.cs:42/44/46`),
    // played without a position in the C# (`:33242`/:33237/:33251). W4-d79 —
    // cases 10/11/12 (`LegacySoundPlayer.cs:750-782`) are the draw-free
    // single-voice pool: each Stop()s the old instance + re-creates (`:751-
    // 777`); the int overload draws no NextFloat. Case 12's
    // `FocusHelper.AllowInputProcessing` gate (`:771`) folds to true (the
    // standing D12 focus deviation).
    let cue = match legacy_id {
        10 => "Menu_Open",
        11 => "Menu_Close",
        12 => "Menu_Tick",
        _ => return,
    };
    app.audio.play_menu(cue);
}

/// `Player.IsInTileInteractionRange(tX, tY, TileReachCheckSettings.Simple)`
/// (`Player.cs:32320-32324`): the clicked tile inside the `Simple` region
/// (`TileReachCheckSettings.GetTileRegion`, `TileReachCheckSettings.cs:53-62`
/// — the live `Player.tileRangeX/Y` through
/// [`player::Player::tile_interaction_reach`], clamped at
/// `TileReachLimit = 20`) tested inclusively like `Collision.InTileBounds`
/// (`Collision.cs:3776`). The `LookForTileInteractions` gate
/// (`Player.cs:32257-32265`) wraps every `TileInteractionsUse` arm — the
/// chest and dresser opens below included — so an out-of-range click falls
/// through unconsumed.
fn in_tile_interaction_range(app: &App, tx: i32, ty: i32) -> bool {
    let Some(p) = app.player.as_ref() else {
        return false;
    };
    tile_in_simple_reach(p, tx, ty)
}

/// The `Simple`-region box test shared by the interaction gate and
/// [`in_interaction_range_to_multi_tile_hitbox`]'s clamped tile point.
fn tile_in_simple_reach(p: &player::Player, tx: i32, ty: i32) -> bool {
    let (reach_x, reach_y) = p.tile_interaction_reach();
    let lx = (p.x / 16.0) as i32 - reach_x;
    let hx = ((p.x + p.width) / 16.0).ceil() as i32 - 1 + reach_x;
    let ly = (p.y / 16.0) as i32 - reach_y;
    let hy = ((p.y + p.height) / 16.0).ceil() as i32 - 1 + reach_y;
    (lx..=hx).contains(&tx) && (ly..=hy).contains(&ty)
}

/// The right-click open path (`Player.cs:33370-33575`), the editing.rs
/// interception's callee — mirrors `try_open_shop_at_cursor`'s contract:
/// `true` consumes the click. Every active `BasicChest` tile inside
/// `Simple` reach consumes (`flag2`/`Main.mouseRightRelease = false`,
/// `:33058-33059`), even a locked one the key arm can't open; an out-of-reach
/// click is not consumed (`LookForTileInteractions`, `:32257`).
pub(crate) fn try_open_chest_at_cursor(app: &mut App, world_pos: Vec2) -> bool {
    let x = (world_pos.x / TILE_PX).floor() as i32;
    let y = (world_pos.y / TILE_PX).floor() as i32;
    // `LookForTileInteractions` (`Player.cs:32257-32265`): the
    // `TileInteractionsUse` chest arm (`:33370+`) runs only when the target
    // tile is inside `IsInTileInteractionRange(Simple)`.
    if !in_tile_interaction_range(app, x, y) {
        return false;
    }
    let Some((ox, oy)) = chest_origin(&app.world, x, y) else {
        return false;
    };
    // `:33087-33090` — `CloseSign`/`SetTalkNPC(-1)`/`npcChatCornerItem = 0`/
    // `npcChatText = ""`: the port's dialog + shop close
    // (`Main.SetNPCShopIndex(-1)`'s equivalent) plus the talk-NPC latch and
    // the chat text (S1-P-i43 — the C# clears the chatter before opening;
    // `npcChatCornerItem` has no port field). W4-e10: `CloseSign()` runs
    // with its DEFAULT quiet=false — an open sign plays the `:33537` cue.
    crate::signs::close_sign(app, false); // `:33087`
    app.close_shop();
    app.set_talk_npc(None); // `:33088` - `SetTalkNPC(-1)`
    app.npc_chat_text.clear(); // `:33090` — `Main.npcChatText = ""`
    // `:33091-33096` — a chest-tile click while the rename editor is live
    // flushes it: sound 12, `editChest = false`, `npcChatText = ""`. The
    // port's modal keyboard parks the world routes, so production never
    // reaches this with an open editor — the arm is the overlay shape's
    // revive point (the phase-5 discovery, Gap #6).
    if app.chest_editing() {
        play_menu_sound(app, 12);
        app.front = None;
    }
    // `:33097-33101` — the pending rename flush (the MP client's `33` send
    // with the name, S1-P-i43).
    flush_edited_chest_name(app);
    // `:33142-33228` — the single-player default arm (`num73 == 0` for the
    // `BasicChest` tiles): `flag14` marks a locked-chest click, which blocks
    // the `FindChest` at `:33223-33226`, so the click is consumed without
    // opening — the chest opens on the next click.
    let locked = is_locked(&app.world, ox, oy); // `:33143`
    if locked {
        let key = locked_key_id(&app.world, ox, oy);
        // `:33175` — `flag16`: the shadow key (329) unlocks without
        // consuming; every other key decrements.
        let consumes = key != 329;
        // The `Chest.Unlock` progression ids (`Chest.cs:361`/:378/:399) fire
        // after the key walk: the walk holds a mutable borrow of `app`'s
        // inventory, so the `98` broadcast waits for the loop to end.
        let mut unlocked_progression: Option<u32> = None;
        // `:33457-33493` / `:33494` — the key scan over the C# array
        // `inventory[0..=58]`: the port's inventory grid (0-49), the coins
        // (50-53), the ammo (54-57) and the cursor slot 58 (`Main.mouseItem`,
        // mirrored as `app.mouse_item`; `inv.rs:89-100`). The trash slot
        // (`app.equip.trash` = `Player.trashItem`) is NOT part of the scan.
        // The equipment rows are outside it too. The loop keeps scanning
        // after a success, but `Chest.Unlock` answers false once the chest
        // is unlocked — exactly one key is consumed.
        // `flag15` (`:33174`/`:33182`): whether the inventory scan unlocked
        // the chest — the void-bag fallback's gate (`:33200`).
        let mut unlocked_by_inventory = false;
        let mut inventory_unlock_dust = false;
        // `:33113-33116`/`:33534-33537`: whether a key unlocked — the single
        // `52 LockAndUnlock` send below. The C# sends inside the walk, but
        // `Chest.Unlock` answers false on the second key, so exactly one
        // unlock (and one send) ever happens.
        let mut unlocked_any = false;
        for (slot, is_cursor) in app
            .inventory
            .iter_mut()
            .map(|s| (s, false))
            .chain(app.equip.coins.iter_mut().map(|s| (s, false)))
            .chain(app.equip.ammo.iter_mut().map(|s| (s, false)))
            .chain(std::iter::once((&mut app.mouse_item, true)))
        {
            if slot.kind != key || slot.count == 0 {
                continue;
            }
            // The Plantera gate reads the world flag (`NPC.downedPlantBoss`,
            // `Chest.cs:376`/:397 — S1-P-i43: the recorded `true` fallback is
            // retired). The style is read before the call: `Unlock` shifts
            // the frames, so afterwards the locked style is gone.
            // `Chest.Unlock` fires the progression id inside the same arms
            // that answer the shift (`Chest.cs:366`/:383/:404).
            let progression = app
                .world
                .tile(ox, oy)
                .and_then(|t| unlock_progression(t.kind, t.frame_x / 36));
            let downed_plant = app.world.downed_plant_boss;
            if !unlock_chest(&mut app.world, ox, oy, downed_plant) {
                continue;
            }
            unlocked_by_inventory = true; // `:33182` — `flag15 = true`
            unlocked_any = true;
            if let Some(id) = progression {
                unlocked_progression = Some(id);
            }
            // `:409` — `SoundEngine.PlaySound(22, X * 16, Y * 16)`: the
            // `SoundID.Unlock` cue (`SoundID.cs:66`), banked as "Unlock".
            // W4-d79 — case 22 (`LegacySoundPlayer.cs:937-946`) is the
            // single-voice pool: the old unlock is Stop()ed + re-created
            // (`:938-942`), draw-free. The int overload draws no NextFloat.
            app.audio.play_single_voice(
                "Unlock",
                ox as f32 * 16.0,
                oy as f32 * 16.0,
            );
            // `:418-421` — the 4-per-tile dust (W4-f6 wiring, site 420).
            inventory_unlock_dust = true;
            if consumes {
                // `:33183-33189` — the consumed key's stack decrements; an
                // emptied slot turns to air.
                slot.count -= 1;
                if slot.count == 0 {
                    *slot = EMPTY_SLOT;
                    if is_cursor {
                        // C# `:33508-33510` clones the aired `inventory[58]`
                        // (`new Item()`, `favorited = false`) back into
                        // `Main.mouseItem`; the port's cursor slot was
                        // decremented in place, so its favorite bit clears.
                        app.mouse_favorited = false;
                    }
                }
            }
        }
        if inventory_unlock_dust {
            // `:418-421` — the 4-per-tile dust (W4-f6 wiring, site 420),
            // deferred past the inventory borrow.
            unlock_dust(app, ox, oy, false);
        }
        // `:33200-33221` — the void-bag fallback: no inventory key unlocked
        // the chest (`!flag15`) and the player carries the Void Bag 4131
        // (`useVoidBag`, `Player.cs:23341-23351` — the C# scans
        // `inventory[0..58]`, the port's grid + coin/ammo rows; the cursor
        // slot 58 is outside the scan). The bank4 walk mirrors the
        // inventory one: the key decrements unless it is the shadow key
        // (`:33208`), the emptied slot turns to air.
        if !unlocked_by_inventory && use_void_bag(app) {
            let downed_plant = app.world.downed_plant_boss;
            let mut void_unlock_dust = false;
            let Some(p) = app.player.as_mut() else {
                return true;
            };
            for slot in p.banks[3].iter_mut() {
                if slot.kind != key || slot.count == 0 {
                    continue;
                }
                let progression = app
                    .world
                    .tile(ox, oy)
                    .and_then(|t| unlock_progression(t.kind, t.frame_x / 36));
                if !unlock_chest(&mut app.world, ox, oy, downed_plant) {
                    continue;
                }
                if let Some(id) = progression {
                    unlocked_progression = Some(id);
                }
                unlocked_any = true;
                app.audio.play_single_voice(
                    "Unlock",
                    ox as f32 * 16.0,
                    oy as f32 * 16.0,
                );
                // `:418-421` — the 4-per-tile dust (W4-f6 wiring, site 420).
                void_unlock_dust = true;
                if consumes {
                    slot.count -= 1; // `:33210-33214`
                    if slot.count == 0 {
                        *slot = EMPTY_SLOT;
                    }
                }
            }
            if void_unlock_dust {
                // Deferred past the bank borrow.
                unlock_dust(app, ox, oy, false);
            }
        }
        // `:33113-33116`/`:33534-33537` — the MP client reports a successful
        // unlock to the host (`52 LockAndUnlock`, action 1 = `Chest.Unlock`,
        // `net.rs:2998-3009`). Deferred past the inventory/bank borrows: one
        // key unlocks, so one send.
        if unlocked_any {
            if let crate::app::NetRole::Client(client) = &app.net {
                client.send(&crate::net::C2s::LockAndUnlock(crate::net::LockAndUnlock {
                    action: 1,
                    x: ox as i16,
                    y: oy as i16,
                }));
            }
        }
        if let Some(id) = unlocked_progression {
            let _ = app.notify_progression_net(id);
        }
    }
    if !locked {
        // `:33541-33548` — `if (!flag14) num77 = Chest.FindChest(num75, num76);`
        // then `if (num77 != -1) { ... }`: the right-click path only LOOKS the
        // chest up; a miss (no store entry) skips the whole open block, so the
        // click is consumed with no open and no `Chest.CreateChest` (c4679/c4680).
        // `:33103-33119` — in MP the client asks the host with `31
        // RequestChestOpen`; a re-click on the open chest closes locally.
        if let crate::app::NetRole::Client(client) = &app.net {
            let (cur, cx, cy) = app
                .player
                .as_ref()
                .map_or((-1, 0, 0), |p| (p.chest, p.chest_x, p.chest_y));
            if cx == ox && cy == oy && cur != -1 {
                if let Some(p) = app.player.as_mut() {
                    p.chest = -1; // `:33107`
                }
                play_menu_sound(app, 11); // `:33108`
            } else {
                // W4-c36 — `:33112-33115`: the client's open request arms
                // the rigged-chest death window before the `31` send.
                if crate::app::netglue::is_rigged(&app.world, ox, oy) {
                    if let Some(p) = app.player.as_mut() {
                        p.deadmans_chest_death_frames = 600;
                    }
                }
                client.send(&crate::net::C2s::ChestOpenRequest(
                    crate::net::ChestOpenRequest {
                        x: ox as i16,
                        y: oy as i16,
                    },
                )); // `:33116`
                app.stack_split = 600; // `:33117` — after the 31 send (S1-P-i43)
            }
            return true;
        }
        // `:33543` — `num77 = Chest.FindChest(num75, num76)`: a miss is the
        // `num77 == -1` path (`:33548`) — the click is consumed with no open
        // (no `CreateChest` here; entries come from placement/load/net-apply).
        let Some(new_chest) = find_chest(&app.world_chests, ox, oy) else {
            return true;
        };
        // `:33230-33252` — the open toggle (`Main.stackSplit = 600` `:33232`
        // rides inside `toggle_open`, S1-P-i43).
        let sound = toggle_open(app, ox, oy, new_chest as i32);
        play_menu_sound(app, sound);
        // `:33233`/`:33253-33258` — the rigged Dead Man's Chest
        // (`WorldGen.IsChestRigged`, `WorldGen.cs:36162-36169`: tile 467,
        // `frameX / 36 == 4`) trips `Wiring.HitSwitch` at the CLICKED cell
        // (`myX, myY`, not the origin) and announces `59` — after the
        // open/close branch, on every resolved container (S1-P-i43).
        // W4-c36: the 600-tick death-achievement window (`:33257`) arms on
        // the trip; `KillMe`'s test fires DIE_TO_DEAD_MANS_CHEST (`death.rs`).
        if crate::app::netglue::is_rigged(&app.world, ox, oy) {
            // The §8.1 stamp: the rigged trip can shift a wired door family.
            crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
            app.wiring.hit_switch(&mut app.world, x, y);
            // W4-c36 — `:33257`: the 600-tick death-achievement window arms
            // on the trip; `KillMe`'s test (`:38826-38828`) fires
            // DIE_TO_DEAD_MANS_CHEST while it runs (`death.rs`).
            if let Some(p) = app.player.as_mut() {
                p.deadmans_chest_death_frames = 600;
            }
            // The Mech-28 click the trip queues (`Wiring.cs:339`) rides the
            // `UpdatePlayers` stream — the tile use runs in
            // `Player.ItemCheck` (`Main.cs:17754`), the doors.rs precedent.
            for (px, py) in app.wiring.take_switch_clicks() {
                app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-c42 — the rigged chest's wired door cues (same stream).
            for (open, px, py) in app.wiring.take_door_cues() {
                app.audio.play_door_sound(
                    open,
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // The §8.2 echoes: SP discards (the netMode-0 return).
            for (n, x, y, d) in app.wiring.take_door_echoes() {
                app.send_door_toggle(n as u8, x, y, d);
            }
            app.send_hit_switch(x, y); // `:33256`
            app.world_key = None;
        }
    }
    true
}

/// The dresser (tile 88) TOP-row storage open (`Player.cs:33176-33252`): the
/// right-click on a dresser's top row (`frameY == 0`) opens the chest at the
/// 3×2 anchor (`num50 = myX - frameX / 18 % 3`, `num51 = myY - frameY / 18`,
/// `:33179-33182`) through the SAME shared open block the world chests use
/// (`:33220-33238` — `stackSplit = 600`, sounds 10/11/12), but with NO
/// create-on-miss: `Chest.FindChest` (`:32905`) and the `num52 != -1` gate
/// (`:32906`) mean a dresser without a store entry consumes the click without
/// opening (the entry is created at placement, `Chest.AfterPlacement_Hook`).
/// The bottom row (`frameY != 0`) is the wardrobe/clothes window
/// (`:32927-32937`): the storage window closes (`playerInventory = false`,
/// `chest = -1`, the talk/chat clears) and the click is consumed; the clothes
/// window itself is unported (the `OpenClothesWindow` state has no port
/// surface). S1-P-i43.
pub(crate) fn try_open_dresser_at_cursor(app: &mut App, world_pos: Vec2) -> bool {
    let x = (world_pos.x / TILE_PX).floor() as i32;
    let y = (world_pos.y / TILE_PX).floor() as i32;
    // The same `LookForTileInteractions` reach gate (`Player.cs:32257`) —
    // the dresser arm (`:33176-33252`) sits inside `TileInteractionsUse`.
    if !in_tile_interaction_range(app, x, y) {
        return false;
    }
    let Some(t) = app.world.tile(x, y) else {
        return false;
    };
    if !t.active() || t.kind != 88 {
        return false;
    }
    let (frame_x, frame_y) = (t.frame_x, t.frame_y);
    // `:32869` — only the top row opens storage; the bottom row is the
    // clothes window.
    if frame_y != 0 {
        // `:32927-32937` — the bottom-row branch: it closes the storage
        // window (`Main.playerInventory = false`, `chest = -1`, the talk/chat
        // clears) and opens the unported clothes window
        // (`Main.OpenClothesWindow`, no port surface). `flag2 = true` at
        // `:32866` consumes the click. `Main.interactedDresserTopLeftX/Y`
        // (`:32934-32935`) have no port field — the clothes window is their
        // only consumer.
        if let Some(p) = app.player.as_mut() {
            p.chest = -1; // `:32930`
        }
        app.inventory_open = false; // `:32929`
        app.set_talk_npc(None); // `:32931`
        app.npc_chat_text.clear(); // `:32933`
        return true; // `:32866`
    }
    // `:32867-32868` — the 3×2 anchor decode.
    let ox = x - i32::from(frame_x) / 18 % 3;
    let oy = y - i32::from(frame_y) / 18;
    // `:32871-32876` — the prologue: `CancelClothesWindow(quiet)` (no port
    // clothes window), the sign/talk/chat clears (the world route's
    // mapping). W4-e10: `CloseSign()` `:32873` is the default quiet=false.
    crate::signs::close_sign(app, false); // `:32873`
    app.close_shop();
    app.set_talk_npc(None); // `:32874` - `SetTalkNPC(-1)`
    app.npc_chat_text.clear(); // `:32876` — `npcChatText = ""`
    // `:32877-32882` — the rename-editor flush (the modal keyboard parks the
    // world routes, the chest path's Gap #6 revive point).
    if app.chest_editing() {
        play_menu_sound(app, 12);
        app.front = None;
    }
    // `:32883-32887` — the pending rename flush (the chest path's `:33097`
    // twin, S1-P-i43).
    flush_edited_chest_name(app);
    // `:32888-32899` — in MP the client asks the host with `31` (the chest
    // path's `:33103-33119` twin); a re-click on the open dresser closes
    // locally. `stackSplit = 600` arms after the send (`:32897`).
    if let crate::app::NetRole::Client(client) = &app.net {
        let (cur, cx, cy) = app
            .player
            .as_ref()
            .map_or((-1, 0, 0), |p| (p.chest, p.chest_x, p.chest_y));
        if cx == ox && cy == oy && cur != -1 {
            if let Some(p) = app.player.as_mut() {
                p.chest = -1; // `:32891`
            }
            play_menu_sound(app, 11); // `:32892`
        } else {
            client.send(&crate::net::C2s::ChestOpenRequest(
                crate::net::ChestOpenRequest {
                    x: ox as i16,
                    y: oy as i16,
                },
            )); // `:32896`
            app.stack_split = 600; // `:32897`
        }
        return true;
    }
    // `:32903-32904` — the single-player branch clears the projectile
    // trackers before `FindChest` (`piggyBankProjTracker.Clear()` /
    // `voidLensChest.Clear()`). Only the Void Lens tracker has a port field
    // (`Player.void_lens_chest`); the piggy tracker has no consumer here.
    if let Some(p) = app.player.as_mut() {
        p.void_lens_chest.clear(); // `:32904`
    }
    // `:32905-32906` — `FindChest` with NO create-on-miss: a dresser without
    // a store entry consumes the click without opening.
    let Some(idx) = find_chest(&app.world_chests, ox, oy) else {
        return true;
    };
    // `:32908-32923` — the shared open block (`toggle_open` arms
    // `stackSplit = 600` and returns the 10/11/12 cue).
    let sound = toggle_open(app, ox, oy, idx as i32);
    play_menu_sound(app, sound);
    true
}

/// `Player.HandleBeingInChestRange` (`Player.cs:31015-31097`) — the per-tick
/// close for every open container (the unified `Player.chest` covers the
/// world chests and the banks): out of the container's multi-tile-hitbox
/// interaction range or a dead origin tile force-closes with sound 11
/// (`:31078-31090`). The void-lens tracker arm (`:31051-31073`, W4-g56
/// `void_lens::tick_tracker`) runs first and its `flag` return
/// (`:31074-31077`) skips the tile probe while the lens open is live; the
/// piggy-trough arm (`:31028-31050`) stays out (no remote piggy open).
/// Runs for alive players only (the C# call site sits after the dead
/// branch's return, `:24752`/:25290) — the `update_player` hook inherits
/// that gating.
pub(crate) fn tick_open(app: &mut App) {
    tick_open_at(app, None);
}

/// c26693 — the C# calls `HandleBeingInChestRange` BEFORE the movement block
/// (`Player.cs:25470` vs `:26873`), so `update_player` hands the pre-movement
/// center here instead of the post-move `p.center()`.
pub(crate) fn tick_open_at(app: &mut App, pre_move_center: Option<(f32, f32)>) {
    // W4-g56 — `HandleBeingInChestRange`'s void-lens arm
    // (`Player.cs:31051-31073`): the tracked lens's death/range close runs
    // AHEAD of the tile-range close below (the C# `flag` return at
    // `:31074-31077` skips the multi-tile-hitbox probe while a bank
    // projectile tracker is live). The Item130 cue plays here.
    let lens_sound = crate::void_lens::tick_tracker(app);
    if lens_sound != 0 {
        // `:31056`/`:31068` — `SoundID.Item130` = LegacySoundStyle(2, 130), 2D:
        // the case-2 façade (GetRandomPitch NextFloat, gate, `Next(-6, 7)` on
        // the `UpdatePlayers` stream — `HandleBeingInChestRange` runs inside
        // `Player.Update`). AUDIT-4 c3892/c3893.
        app.audio.play_npc_item_cue(
            130,
            -1.0,
            -1.0,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
    }
    let tracked_open = app
        .player
        .as_ref()
        .is_some_and(|p| p.chest == -5 && p.void_lens_chest != crate::void_lens::LensTracker::default());
    if let Some(p) = app.player.as_ref() {
        if p.chest != -1 && !tracked_open {
            let (chest_x, chest_y) = (p.chest_x, p.chest_y);
            // Both probes read the world only; the close below mutates the
            // player after the borrow ends.
            let in_range = in_interaction_range_to_multi_tile_hitbox(
                &app.world,
                p,
                chest_x,
                chest_y,
                pre_move_center,
            );
            let origin_active = app.world.tile(chest_x, chest_y).is_some_and(|t| t.active());
            // `:31078-31085` — the range close plays sound 11; `:31086-31090` —
            // a dead tile force-closes too (the `Main.cs:41820-41823`
            // stale-chest equivalent rides this check).
            if !in_range || !origin_active {
                let id = force_close(app);
                play_menu_sound(app, id); // `:31080`/:31088 — `PlaySound(11)`
            }
        }
    }
    // W4-c28 SWAP: the close-transition `33` send is owned by the client
    // cadence's clone-compare (`net_player_sync`'s `chest_close_flush`,
    // `Main.TrySyncingMyPlayer` `Main.cs:17575-17593`) — the C# sends it
    // THERE, not in `HandleBeingInChestRange` (`Player.cs:31015-31097` has
    // no SendData). The old S1-P-i43 per-tick flush here would double-send
    // with the cadence arm; it is removed. The `prev_synced_chest` snapshot
    // still updates every tick — the open-click flush's name-source
    // fallback reads it.
    if let Some(p) = app.player.as_mut() {
        p.prev_synced_chest = p.chest;
    }
    // The `ChestChangeEvents` open/close edges + the `lastChest` latch are
    // owned by [`chest_change_events`] (the `Player.cs:25384` call runs after
    // this `:25290` `HandleBeingInChestRange`, so the latch lands once, after
    // both edge probes) — not duplicated here.
}

/// `:31080-31090` — the force close: `chest = -1`. Returns the legacy sound
/// id (11 — `SoundEngine.PlaySound(11)`, played by the caller) so the tests
/// pin it.
fn force_close(app: &mut App) -> u32 {
    if let Some(p) = app.player.as_mut() {
        p.chest = -1;
    }
    11
}

/// W4-g61 wiring — `Player.ChestChangeEvents` (`Player.cs:28994-29013`, called
/// from `Player.Update` `:25565`): the close edge (`chest == -1 && lastChest >=
/// 0 && Main.chest[lastChest] != null`) runs `NPC.BigMimicSummonCheck` on the
/// just-closed chest (the key-summon); the open edge (`lastChest != chest &&
/// chest >= 0 && Main.chest[chest] != null`) runs `Projectile.GasTrapCheck`
/// (`Projectile.cs:41928-41978`, the gas-trap item 5346) + the glow clear.
/// `lastChest` latches to `chest` at the end. The `netMode != 1` gate folds to
/// the SP/host path (the client never runs it). The port runs this at the
/// player-tick tail beside `tick_open` (the C# call sits inside `Player.Update`,
/// after the movement/hurt block — the per-tick container probe).
pub(crate) fn chest_change_events(app: &mut App) {
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        return; // `Main.netMode != 1` (`Player.cs:28996`)
    }
    let (chest, last_chest) = app
        .player
        .as_ref()
        .map_or((-1, -1), |p| (p.chest, p.last_chest));
    // `:28998-29003`: the close edge — the just-closed chest's coords. The
    // coords copy out before the summon (the `world_chests` borrow must end
    // before `big_mimic_summon_check`'s whole-app `&mut`).
    let close_coords = if chest == -1 && last_chest >= 0 {
        app.world_chests
            .get(last_chest as usize)
            .filter(|c| !is_removed(c))
            .map(|c| c.tile)
    } else {
        None
    };
    if let Some((x, y)) = close_coords {
        big_mimic_summon_check(app, x, y);
    }
    // `:29004-29010`: the open edge — `lastChest != chest && chest >= 0 &&
    // Main.chest[chest] != null`. `Projectile.GasTrapCheck(x2, y2, this)`
    // (`:29008`) runs BEFORE `ItemSlot.forceClearGlowsOnChest = true` (`:29009`)
    // — the chest coords are `Main.chest[chest].x/y`. The `Main.chest[chest] !=
    // null` guard keeps a missing/removed slot from arming the glow clear.
    if chest != last_chest
        && chest >= 0
        && app
            .world_chests
            .get(chest as usize)
            .is_some_and(|c| !is_removed(c))
    {
        if let Some((x2, y2)) = app.world_chests.get(chest as usize).map(|c| c.tile) {
            gas_trap_check(app, x2, y2);
        }
        app.slot_glow.force_clear_chest = true;
    }
    if let Some(p) = app.player.as_mut() {
        p.last_chest = p.chest; // `:29011`
    }
}

/// `Projectile.GasTrapCheck` (`Projectile.cs:41928-41978`): on the chest-open
/// edge, scan the chest's slots for the first Gas Trap item (5346); when found,
/// [`use_gas_trap_in_chest`] consumes it and the gas-trap projectile (`Type
/// 1007`, damage 10, knockback 0, owner `Main.myPlayer`) spawns at
/// `(x*16 + num2, y*16 + num3 - 8)` where `num2`/`num3` are the TileObjectData
/// width offsets (`ceil(Width / 2) * 16`, +8 when that half is odd — the C#
/// reads `tileData.Width` for BOTH num5 and num6, `:41951-41952`). `netMode ==
/// 1` refuses (`:41930-41933`, the caller already folds the client gate).
/// Returns whether a trap fired.
fn gas_trap_check(app: &mut App, x: i32, y: i32) -> bool {
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        return false; // `:41930-41933`
    }
    let Some(idx) = find_chest(&app.world_chests, x, y) else {
        return false; // `:41934-41938`
    };
    let max_items = app.world_chests[idx].max_items;
    let (cx, cy) = app.world_chests[idx].tile;
    let mut num2: i32 = 16; // `:41940`
    let mut num3: i32 = 16; // `:41941`
    let mut flag = false;
    for i in 0..max_items {
        // `:41945`: `ushort num4 = Main.tile[chest.x, chest.y].type;` — re-read
        // every slot iteration (the C# keeps it inside the loop).
        if let Some(t) = app.world.tile(cx, cy) {
            let kind = t.kind;
            if tr_core::tileobject::custom_place(kind, 0) {
                if let Some(def) = tr_core::tileobject::def_for_tile(kind)
                    .and_then(|d| tr_core::tileobject::get_tile_data(d, 0, 0))
                {
                    let num5 = (def.width as f32 / 2.0).ceil() as i32; // `:41951`
                    let num6 = (def.width as f32 / 2.0).ceil() as i32; // `:41952` (Width again)
                    num2 = num5 * 16;
                    num3 = num6 * 16;
                    if num5 % 2 != 0 {
                        num2 += 8; // `:41955-41958`
                    }
                    if num6 % 2 != 0 {
                        num3 += 8; // `:41959-41962`
                    }
                }
            }
        }
        // `:41965` — `chest.item[i] != null && chest.item[i].type == 5346`.
        let slot = chest_slot(&app.world_chests, idx, i).unwrap_or(EMPTY_SLOT);
        if slot.kind == 5346 {
            use_gas_trap_in_chest(app, idx, i, num2, num3);
            flag = true; // `:41968`
            break; // `:41969`
        }
    }
    if flag {
        num3 -= 8; // `:41974`
        // `:41975` — `NewProjectile(position: (x*16 + num2, y*16 + num3),
        // velocity: Zero, Type: 1007, Damage: 10, KnockBack: 0f, Owner:
        // Main.myPlayer)`. The port's owner 0 is the local player (the C#
        // `Main.myPlayer`). `NewProjectile` stores the top-left corner
        // (`Projectile.cs:10943-10944` subtracts half the box), while the
        // port pool takes the position as-is, so subtract half the post-scale
        // 55x55 box (the bow_launch.rs convention).
        let (half_w, half_h) = crate::projectile::proj_data(crate::projectile::GAS_TRAP)
            .map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        let _ = app.projectiles.spawn_with_data_owned(
            crate::projectile::GAS_TRAP,
            0,
            (x * 16 + num2) as f32 - half_w,
            (y * 16 + num3) as f32 - half_h,
            0.0,
            0.0,
            10,
            0.0,
            0.0,
            0.0,
        );
    }
    flag
}

/// `Projectile.UseGasTrapInChest` (`Projectile.cs:41755-41818`): consumes one
/// Gas Trap (5346) at `gas_trap_index`. A Used Gas Trap (5356) stack below its
/// max is topped up (`flag`); otherwise the emptied trap slot becomes a 5356
/// (or air when one was topped up), the first air slot homes the spare 5356,
/// and a chest with no room drops one 5356 on the floor at
/// `(x*16 + gas_offset_x, y*16 + gas_offset_y)` (`Item.NewItem(center: …)`).
/// Every changed slot sends `32 SyncChestItem` when `Main.netMode != 0`
/// (`app.send_chest_item` — Host broadcasts; Off is a no-op).
fn use_gas_trap_in_chest(
    app: &mut App,
    chest_index: usize,
    gas_trap_index: usize,
    gas_offset_x: i32,
    gas_offset_y: i32,
) {
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        return; // `:41757-41760`
    }
    let max_items = app.world_chests.get(chest_index).map_or(0, |c| c.max_items);
    let used_gas_trap = |count: u32| ItemSlot {
        kind: 5356,
        name: registry::name(5356),
        count,
        prefix: 0,
    };
    let mut flag = false; // `:41761`
    let mut num: Option<usize> = None; // `:41762` (first air slot)
    for i in 0..max_items {
        let slot = chest_slot(&app.world_chests, chest_index, i).unwrap_or(EMPTY_SLOT);
        if slot.kind == 0 || slot.count == 0 {
            // `:41770-41776` — `item.IsAir` → remember the first air slot.
            if num.is_none() {
                num = Some(i);
            }
        } else if slot.kind == 5356 && slot.count < registry::max_stack(5356) {
            // `:41777-41786` — top up a non-full Used Gas Trap stack.
            flag = true;
            set_chest_slot(
                &mut app.world_chests,
                chest_index,
                i,
                ItemSlot {
                    count: slot.count + 1,
                    ..slot
                },
            );
            app.send_chest_item(chest_index as i32, i); // `:41781-41784` SendData(32)
            break;
        }
    }
    // `:41788-41800` — `theChest.item[gasTrapIndex].stack--`; an emptied slot
    // turns to air when a 5356 was topped up, else becomes a 5356.
    let mut trap = chest_slot(&app.world_chests, chest_index, gas_trap_index).unwrap_or(EMPTY_SLOT);
    trap.count = trap.count.saturating_sub(1);
    if trap.count == 0 {
        if flag {
            trap = EMPTY_SLOT; // `:41793` TurnToAir()
        } else {
            flag = true;
            trap = used_gas_trap(1); // `:41798` SetDefaults(5356)
        }
    }
    set_chest_slot(&mut app.world_chests, chest_index, gas_trap_index, trap);
    app.send_chest_item(chest_index as i32, gas_trap_index); // `:41801-41804` SendData(32)
    if !flag {
        if let Some(n) = num {
            // `:41805-41813` — home the spare 5356 in the first air slot.
            flag = true;
            set_chest_slot(&mut app.world_chests, chest_index, n, used_gas_trap(1));
            app.send_chest_item(chest_index as i32, n); // `:41809-41812` SendData(32)
        }
    }
    if !flag {
        // `:41814-41817` — the overfull chest drops one 5356 at the centre
        // `(theChest.x*16 + gasOffsetX, theChest.y*16 + gasOffsetY)`
        // (`Item.NewItem(center: …, source: EntitySource_OverfullChest, type: 5356)`).
        let (cx, cy) = app
            .world_chests
            .get(chest_index)
            .map_or((0, 0), |c| c.tile);
        let centre = Vec2::new(
            (cx * 16 + gas_offset_x) as f32,
            (cy * 16 + gas_offset_y) as f32,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        crate::world_sim::items::spawn_item_drop_centre(
            &mut app.items,
            rng,
            5356,
            1,
            centre,
        );
    }
}

/// W4-g61 wiring — `NPC.BigMimicSummonCheck` (`NPC.cs:77517-77605`): a chest
/// holding EXACTLY one key (3092 Light / 3091 Night) and nothing else, closed
/// in hardmode, summons the biome mimic. The scan (`:77534-77551`) counts the
/// key stacks vs the other-item count over the `BasicChest` tile (21/467, the
/// gold styles 5-6 excluded); `num4 == 0 && num2 + num3 == 1` (`:77552`) fires:
/// clear the slots, `Chest.DestroyChest` (empty now → removes), `ClearTile` the
/// 2×2, then `NewNPC` at `(x*16+16, y*16+32)` (the bottom-center anchor) with
/// kind 475 (Light) / 473 corrupt / 474 crimson (`WorldGen.crimson` — LIVE,
/// the g69 `World.crimson` field), and `BigMimicSpawnSmoke` (`:77602`). On
/// `NetRole::Host` the server arms are relayed (`c4688/c4689`): the `34` chest
/// destroy (`number2` 1, or 5 for tile 467; `:78544`), the `SendTileSquare(-1,
/// x, y, 3)` (`:78545`), the `23` NPC spawn (`:78554`) and the smoke as the
/// `51` kind-4 fan-out (`:78449-78453` — the host draws no local dust/gore).
/// ROSTER ACTIVATION (W4-g61 final): the big-mimic kinds 473-476 LANDED on
/// `task/W4-d40-npc-kinds-421-490` (`4860cd88b`, batch 9 — own bestiary
/// entries 473/474/475/476), and `kind_from_net_id` resolves them (the gate
/// below reads the bestiary ENTRIES table): the NPC + smoke arms spawn on
/// every arm.
/// Returns whether the summon fired (the C# always returns false — the
/// port's bool is the test seam).
pub(crate) fn big_mimic_summon_check(app: &mut App, x: i32, y: i32) -> bool {
    // `:77519-77522`: `netMode == 1 || !hardMode` refuses.
    if matches!(app.net, crate::app::NetRole::Client(_)) || !app.world.hard_mode {
        return false;
    }
    // `:77523-77527`: `Chest.FindChest(x, y)`.
    let Some(idx) = find_chest(&app.world_chests, x, y) else {
        return false;
    };
    // `:77531-77533`: the chest's tile kind + the gold style band.
    let (cx, cy) = app.world_chests[idx].tile;
    let Some(tile) = app.world.tile(cx, cy) else {
        return false;
    };
    let tile_kind = tile.kind;
    let style = tile.frame_x / 36;
    // `:77536`: `BasicChest[num5] && (num5 != 21 || num6 < 5 || num6 > 6)`.
    if !is_basic_chest(tile_kind) || (tile_kind == 21 && (5..=6).contains(&style)) {
        return false;
    }
    // `:77534-77551`: the scan — the key stacks vs the other-item count.
    let mut light = 0u32; // num2: the 3092 Light Key stacks
    let mut night = 0u32; // num3: the 3091 Night Key stacks
    let mut other = 0u32; // num4: the other-item count
    let max_items = app.world_chests[idx].max_items;
    for i in 0..max_items {
        let slot = app.world_chests[idx]
            .slots
            .get(i)
            .copied()
            .unwrap_or(EMPTY_SLOT);
        if slot.kind > 0 {
            if slot.kind == 3092 {
                light += slot.count;
            } else if slot.kind == 3091 {
                night += slot.count;
            } else {
                other += 1;
            }
        }
    }
    // `:77552`: exactly one key, nothing else.
    if other != 0 || light + night != 1 {
        return false;
    }
    // `:77558-77593`: the BasicChest body — the 2×2 top-left decode, the slot
    // clear, `DestroyChest` (empty now → removes the store entry), `ClearTile`
    // the 2×2; the `34` + `SendTileSquare` relays run on Host below.
    let mut bx = x;
    let mut by = y;
    // The frame values copy out before the second probe (the `t` borrow of
    // app.world must end before the re-read at the shifted cell).
    let anchor_frame = app
        .world
        .tile(bx, by)
        .filter(|t| is_basic_chest(t.kind))
        .map(|t| (t.frame_x, t.frame_y));
    if let Some((fx, _fy)) = anchor_frame {
        if fx % 36 != 0 {
            bx -= 1;
        }
        // `:77564`: the frameY probe reads the (possibly x-shifted) cell.
        if app.world.tile(bx, by).is_some_and(|t| t.frame_y % 36 != 0) {
            by -= 1;
        }
    }
    // `:77569-77574`: clear the ORIGINAL chest's slots (`Main.chest[num]`).
    if let Some(c) = app.world_chests.get_mut(idx) {
        for s in c.slots.iter_mut() {
            *s = EMPTY_SLOT;
        }
    }
    // `:78521` — `int number = Chest.FindChest(x, y)` (the decoded anchor): the
    // `34` relay's fifth short. `:78539-78543` — `number2 = 1`, or 5 when the
    // tile is the 467 piggy-bank chest. Both read BEFORE the store removal /
    // the tile clear (the relays carry the pre-clear state).
    let relay_chest = find_chest(&app.world_chests, bx, by)
        .map(|i| i as i16)
        .unwrap_or(-1);
    let relay_action: u8 = if app.world.tile(bx, by).is_some_and(|t| t.kind == 467) {
        5
    } else {
        1
    };
    // `:77575`: `Chest.DestroyChest(bx, by)` — the chest is empty now, so it
    // removes the store entry at the decoded coords (the same chest).
    if let Some(destroy_idx) = find_chest(&app.world_chests, bx, by) {
        remove_chest(&mut app.world_chests, destroy_idx);
        // `Chest.cs:640-643`: the open player's chest index closes.
        if let Some(p) = app.player.as_mut() {
            if p.chest == destroy_idx as i32 {
                p.chest = -1;
            }
        }
    }
    // `:77576-77585`: `ClearTile` the 2×2 BasicChest body.
    for k in bx..=bx + 1 {
        for l in by..=by + 1 {
            if let Some(t) = app.world.tile_mut(k, l) {
                if is_basic_chest(t.kind) {
                    // `Tile.ClearTile` (`Tile.cs:123-128`): ClearSlope (slope 0,
                    // halfBrick false) + active(false) + inActive(false).
                    t.set_slope(0);
                    t.flags &= !(tr_core::tile::FLAG_ACTIVE
                        | tr_core::tile::FLAG_HALF_BRICK
                        | tr_core::tile::FLAG_INACTIVE);
                }
            }
        }
    }
    // `:77594-77598`: the kind — `num7 = 475` (Light Key); the Night Key
    // (`num3 == 1`) picks `!WorldGen.crimson ? 473 : 474`. W4-g61 final:
    // the constants-off stand-in RETIRED — `World.crimson` is LIVE (the
    // g69 field, `WorldGen.cs:4158`, set at generation from
    // `GenOptions.crimson`; the field/ctor/worldgen hunks are g69's
    // verbatim shape at `20d0380f` — the merger dedupes to ONE). The
    // shop.rs/loot.rs `crimson_world` folds keep their own lanes' rows.
    let crimson = app.world.crimson; // `WorldGen.crimson` (`:77597`)
    let kind_id: i32 = if light == 1 {
        475
    } else if crimson {
        474
    } else {
        473
    };
    // `:77599-77602`: `NewNPC` at the bottom-center anchor `(x*16+16, y*16+32)`,
    // then `BigMimicSpawnSmoke`. The d40 kind rows (473-476, `4860cd88b`) are
    // landed, so `kind_from_net_id` (the bestiary-ENTRY read) resolves every
    // arm; the `else` is the unreachable guard.
    // c4690 — `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`):
    // `if (Main.getGoodWorld && Main.rand.Next(3) != 0)` — one `Next(3)` on
    // the `UpdatePlayers` stream (the ChestChangeEvents swap) per NewNPC,
    // BEFORE `BigMimicSpawnSmoke`'s draws. Kinds 473-475 are not remapped
    // (`:81733-81740` rewrites only 46/62) but the draw still runs.
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_max(3);
    }
    let Some((kind, _slime)) = crate::npc::kind_from_net_id(kind_id) else {
        return true; // defensive: an unrostered kind leaves the chest cleared
    };
    let (w, h) = kind.size();
    let spawn_x = (bx * 16 + 16) as f32 - w * 0.5;
    let spawn_y = (by * 16 + 32) as f32 - h;
    let mut npc = crate::npc::Npc::new(kind, spawn_x, spawn_y, 1, 0.0);
    npc.hp = npc.max_hp;
    // `NewNPC`'s `timeLeft = (int)(activeTime * 1.25)` (`NPC.cs:80772`).
    npc.despawn_timer = (750.0 * 1.25) as i32;
    npc.net_update = true;
    app.npcs.push(npc);
    let npc_slot = app.npcs.len() - 1;
    // c4688/c4689 — the `:78544-78554` server relays. On the host (`netMode
    // == 2`) C# sends `SendData(34, -1, -1, null, number2, x, y, 0f, number)`
    // (the chest destroy: action 1, or 5 for the 467 piggy-bank chest) + the
    // centred `SendTileSquare(-1, x, y, 3)` (origin (x-1, y-1), 3×3,
    // `NetMessage.cs:2781-2785`), then the `23` NPC spawn (`:78554`).
    if let crate::app::NetRole::Host(server) = &app.net {
        server.broadcast(&crate::net::S2c::ChestUpdates(crate::net::ChestUpdates {
            action: relay_action,
            x: bx as i16,
            y: by as i16,
            style: 0,
            chest: relay_chest,
        }));
    }
    if matches!(app.net, crate::app::NetRole::Host(_)) {
        app.send_tile_square_echo(bx - 1, by - 1, 3, 3);
        // `:78554` — `NetMessage.SendData(23, -1, -1, null, num8)`: the new
        // NPC's spawn body, sent now (the cadence's first sighting alone
        // would land after the `51` below, and the client's kind-4 arm
        // resolves the slot through `net_npcs`).
        app.send_npc_spawn_broadcast(npc_slot);
    }
    // `:77602`: `BigMimicSpawnSmoke` (`NPC.cs:78447-78468`). On the server
    // (`netMode == 2`) the C# sends `51` with `(whoAmI, 4)` and RETURNS
    // without drawing (`:78449-78453`); the burst runs on every client's
    // `MessageBuffer.cs:2586-2588` arm (`S2c::MiscDataSync` kind 4, handled in
    // `app/netglue.rs`), including the listen-host local client (A09-0102):
    // the loopback `51` draws on the bare `Main.rand` stream. Only single-player
    // runs the local 20× type-54 smoke + 3×2 gore-99 grid (`:78454-78467`), on
    // the `UpdatePlayers` stream (the summon runs inside `Player.Update`'s
    // `ChestChangeEvents`, `Main.cs:17754`).
    if matches!(app.net, crate::app::NetRole::Host(_)) {
        if let crate::app::NetRole::Host(server) = &app.net {
            server.broadcast(&crate::net::S2c::MiscDataSync(crate::net::MiscDataSync {
                player_id: npc_slot as u8,
                kind: 4,
            }));
        }
        app.big_mimic_smoke_slot(npc_slot);
    } else {
        let ctx = app.spawn_ctx();
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let mut env = crate::npc_spawn_visuals::SpawnVisualsEnv {
            world: &app.world,
            dust: &mut app.dust,
            dust_ctx: &ctx,
            gore: &mut app.gore,
            rng,
            play_sound: &mut |_, _, _, _, _| {},
        };
        crate::npc_spawn_visuals::big_mimic_spawn_smoke(
            &mut env,
            Vec2::new(spawn_x, spawn_y),
            w as i32,
            h as i32,
        );
    }
    true
}

/// The per-tile hitbox rect (`Player.cs:31101-31118`), in world px, at the
/// container origin: the 463/491 row (3×4 at −1/−2 tiles), the
/// `BasicChest`/97 row (2×2), the 88 dresser row (3×2) and the 29 piggy row
/// (2×1). An unmatched kind answers `Rectangle.Empty` — `(0, 0, 0, 0)`
/// (`:31100`).
fn multi_tile_hitbox_px_rect(kind: u16, x: i32, y: i32) -> (i32, i32, i32, i32) {
    if kind == 463 || kind == 491 {
        return (x * 16 - 16, y * 16 - 32, 48, 64); // `:31103-31105`
    }
    if is_basic_chest(kind) || kind == 97 {
        return (x * 16, y * 16, 32, 32); // `:31107-31109`
    }
    if kind == 88 {
        return (x * 16, y * 16, 48, 32); // `:31110-31112`
    }
    if kind == 29 {
        return (x * 16, y * 16, 32, 16); // `:31115-31117`
    }
    (0, 0, 0, 0)
}

/// `Player.IsInInteractionRangeToMultiTileHitbox` (`Player.cs:31099-31124`):
/// the tile kind's rect at the container origin, deflated by
/// `Inflate(-1, -1)` (`:31119`), the player's center clamped in
/// (`Utils.ClosestPointInRect`, `Utils.cs:1581-1595`), the `(int)`-truncated
/// tile point (`ToTileCoordinates`) tested against the
/// `TileReachCheckSettings.Simple` bounds
/// (`DataStructures/TileReachCheckSettings.cs:45-54/:81-85` — the live
/// `Player.tileRangeX/Y` statics under the 20 cap, not the bare 5/3
/// defaults: the journey power, the Extendo Grip family and the equipped
/// Toolbox all widen them, S1-P-i43; `Collision.InTileBounds`,
/// `Collision.cs:3776`, inclusive).
fn in_interaction_range_to_multi_tile_hitbox(
    world: &World,
    p: &player::Player,
    chest_x: i32,
    chest_y: i32,
    center_override: Option<(f32, f32)>,
) -> bool {
    let kind = world.tile(chest_x, chest_y).map_or(0, |t| t.kind);
    let (rx, ry, rw, rh) = multi_tile_hitbox_px_rect(kind, chest_x, chest_y);
    // `r.Inflate(-1, -1)` (`:31119`) — X += 1, Y += 1, W -= 2, H -= 2 (the
    // Empty rect degenerates to an inverted (1, 1, -2, -2)).
    let (rx, ry, rw, rh) = (rx + 1, ry + 1, rw - 2, rh - 2);
    let (left, top) = (rx as f32, ry as f32);
    let (right, bottom) = ((rx + rw) as f32, (ry + rh) as f32);
    let (center_x, center_y) = center_override.unwrap_or_else(|| p.center());
    // `ClosestPointInRect`'s two sequential ifs (`Utils.cs:1583-1592`) —
    // `f32::clamp` would panic on the Empty rect's inverted bounds; the
    // chain answers (-1, -1) there, exactly like the C#.
    let mut px = center_x;
    if px < left {
        px = left;
    }
    if px > right {
        px = right;
    }
    let mut py = center_y;
    if py < top {
        py = top;
    }
    if py > bottom {
        py = bottom;
    }
    // `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)vec.X >> 4` —
    // truncate the float to int toward zero first, then arithmetic shift.
    let tx = (px as i32) >> 4;
    let ty = (py as i32) >> 4;
    // `IsInTileInteractionRange` (`Player.cs:32320-32324`) over the Simple
    // region (`TileReachCheckSettings.cs:45-62`) — the live statics through
    // `tile_interaction_reach` (the journey/accessory/Toolbox grants and the
    // 20 cap, S1-P-i43), not the frozen 5/3 defaults.
    tile_in_simple_reach(p, tx, ty)
}

// --- Slot interactions (M3-CHEST-UI phase 4) --------------------------------
//
// The chest-side click helpers: the shift transfers (`ItemSlot.OverrideLeftClick`
// cursor 8/9, `ItemSlot.cs:800-850`), `ChestUI.TryPlacingInChest`
// (`ChestUI.cs:1201-1281`) and the favorite context tables (`ItemSlot.cs:
// 386-394`). The per-slot click dispatch itself lives in `app/clicks.rs`
// (`handle_chest_clicks`); the right-click stack-split's timing state is
// `Main.stackSplit`'s cluster (`Main.cs:1693-1697`), ticked by `app/frame.rs`.
// Out: the bank containers (M3-STORE-1 — `GetCurrentContainer`'s chest < -1
// arms and the bank-only `IsBlockedFromTransferIntoChest`, `ChestUI.cs:
// 1283-1294`), the net messages 32/38 (`:1239`/`:1250`/`:1275`, `ItemSlot.cs:808`),
// `DoCoins`' roll-over (`Player.cs:39635-39651`) landed with S1-P-i50
// (`item.rs::do_coins`, wired at the transfer tails). The cursor-override
// texture draw landed W4-e19 (`ui::cursor::draw_override`).

/// Reads chest slot `slot` of the store entry `idx` with the implicit-air
/// encoding (decision #4): positions beyond `slots.len()` answer
/// [`EMPTY_SLOT`], the C#'s air `Chest.item[i]` entries. `None` for a
/// missing/removed entry.
pub(crate) fn chest_slot(chests: &[WorldChest], idx: usize, slot: usize) -> Option<ItemSlot> {
    chest_slots(chests, idx).map(|slots| slots.get(slot).copied().unwrap_or(EMPTY_SLOT))
}

/// Writes chest slot `slot` of the entry `idx`, extending with airs first when
/// the position is past the stored length (decision #4). The written value is
/// normalized to air — the C#'s `SetDefaults(0)` / `new Item()` writes
/// (`ItemSlot.cs:976-979`, `ChestUI.cs:1246/:1270`) — so the store never holds
/// a half-air slot, and a real item's `name` is derived from the registry at
/// write (the store's items are registry-named like the C#'s `SetDefaults`
/// entries). `false` for a missing/removed entry.
pub(crate) fn set_chest_slot(
    chests: &mut [WorldChest],
    idx: usize,
    slot: usize,
    value: ItemSlot,
) -> bool {
    let Some(chest) = chests.get_mut(idx).filter(|c| !is_removed(c)) else {
        return false;
    };
    let value = if value.kind == 0 || value.count == 0 {
        EMPTY_SLOT
    } else {
        ItemSlot {
            name: registry::name(value.kind),
            ..value
        }
    };
    if slot >= chest.max_items {
        // `Chest.cs:114-126`: the C# `item[]` array is fixed at `maxItems`;
        // an out-of-range slot write is ignored, never grown (a14-g16-10).
        return false;
    }
    let prev_kind = chest.slots.get(slot).map_or(0, |s| s.kind);
    if slot >= chest.slots.len() {
        chest.slots.resize(slot + 1, EMPTY_SLOT);
    }
    chest.slots[slot] = value;
    // `SetDefaults(0)` clears `Item.favorited` (`Item.cs:41237`): an airing
    // write or a different-kind write drops the bit; a same-kind merge keeps
    // it. A deposit preserving the source's favorite sets it after this call.
    if value.kind == 0 || prev_kind != value.kind {
        if let Some(f) = chest.favorites.get_mut(slot) {
            *f = false;
        }
    }
    true
}

/// Reads chest slot `slot`'s `Item.favorited` bit (see
/// [`WorldChest::favorites`]).
pub(crate) fn chest_favorite(chests: &[WorldChest], idx: usize, slot: usize) -> bool {
    chests
        .get(idx)
        .and_then(|c| c.favorites.get(slot))
        .copied()
        .unwrap_or(false)
}

/// Writes chest slot `slot`'s `Item.favorited` bit.
pub(crate) fn set_chest_favorite(chests: &mut [WorldChest], idx: usize, slot: usize, favorited: bool) {
    let Some(chest) = chests.get_mut(idx).filter(|c| !is_removed(c)) else {
        return;
    };
    if slot >= chest.max_items {
        return;
    }
    if slot >= chest.favorites.len() {
        if !favorited {
            return;
        }
        chest.favorites.resize(slot + 1, false);
    }
    chest.favorites[slot] = favorited;
}

/// `ItemSlot.canFavoriteAt` (`ItemSlot.cs:386-394`): only the inventory
/// contexts 0/1/2/32 can toggle favorite — a chest slot (3) cannot, so the
/// cursor-3 favorite arm never fires on it (a chest stack can still carry the
/// `favorited` flag cloned in by a shift deposit; see [`WorldChest::favorites`]).
pub(crate) fn can_favorite_at(context: i32) -> bool {
    matches!(context, 0 | 1 | 2 | 32)
}

/// `ItemSlot.canShareAt` (`ItemSlot.cs:400-436`): the contexts whose
/// Alt/FavoriteKey hover with the chat open lights `cursorOverride = 2`
/// (`ItemSlot.cs:611-615`) and appends the item tag (`:737-743`). The port's
/// live contexts are the inventory grid (0), coins/ammo (1/2), chest (3),
/// banks (4..12/32), the equip cells (15/16 and the 17-20 misc-equipment
/// rows), the trash (22), the shop (23-27), the dresser/social cells and
/// the loadout/shoe rows (29/30/33-35/38/39/41-43) — the full C# set.
pub(crate) fn can_share_at(context: i32) -> bool {
    matches!(
        context,
        0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 15 | 16 | 17 | 18 | 19 | 20
            | 22
            | 23
            | 24
            | 25
            | 26
            | 27
            | 29
            | 30
            | 32
            | 33
            | 34
            | 35
            | 38
            | 39
            | 41
            | 42
            | 43
    )
}

/// `ItemSlot.retainFavoriteOnMoveAt` (`ItemSlot.cs:390-394`): the contexts
/// whose `MouseItemSwap` keeps the favorite flag (`:1255-1263` — every other
/// context clears it on both sides). Context 3 (chest ↔ inventory) is not in
/// the table, so moving an item out of a chest clears `favorited`. The port
/// tracks favorites positionally (`App.favorite_slots`, app/mod.rs:308-310)
/// rather than on the `ItemSlot` (item.rs:130-139), so the clear is a
/// positional index removal on the ctx-3 swap path — that removal (and the
/// stale `clicks.rs:83-85` "no favorite field yet" note) is the remaining
/// cross-file half. This predicate is the table it reads
/// (also the favorited-frame draw gate, ui/slot.rs:102).
pub(crate) fn retain_favorite_on_move_at(context: i32) -> bool {
    matches!(context, 0 | 1 | 2 | 32 | 5)
}

/// `Player.useVoidBag` (`Player.cs:23341-23351`): the player carries the
/// Void Bag 4131 anywhere in `inventory[0..58]` — the grid plus the coin
/// (50-53) and ammo (54-57) rows; the trash slot 58 is outside the scan
/// (`for i < 58`). The locked-chest key fallback's gate (`:33200`).
pub(crate) fn use_void_bag(app: &App) -> bool {
    app.inventory
        .iter()
        .chain(app.equip.coins.iter())
        .chain(app.equip.ammo.iter())
        .any(|s| s.count > 0 && s.kind == 4131)
}

/// `Player.ItemSpace(item).CanTakeItem` (`Player.cs:39542-39586`,
/// S1-P-i47) for the shift-out cursor: the full predicate — the
/// `IsAPickup` bypass, the grid scan with the favorited one-per-inventory
/// guard (`CanItemSlotAcceptPickup`, `:39609-39624`), the `ammo > 0`
/// FillAmmo arm (`:39564-39572`), the ungated ammo merge scan
/// (`:39574-39580`) and the Cofveve void scan (`:39581-39584`).
/// `prefix` is the item's own prefix (`Item.prefix`): `CanItemSlotAcceptPickup`
/// only merges into a slot with the SAME prefix (`slot.prefix == prefix`,
/// item.rs:657), so an unprefixed probe under-reports room for a prefixed
/// source. [`inventory_has_room_for`] is the kind-only wrapper.
/// S1-P-i43's coin half (`:39552-39563`): a coin's `ItemSpace` scans the
/// coin rows too (pInv 50-53), so a free coin row answers true even with
/// a full grid.
pub(crate) fn inventory_has_room_for_prefixed(app: &App, kind: u16, prefix: u16) -> bool {
    if kind == 0 {
        return false;
    }
    let vault_enabled = app.player.as_ref().is_some_and(|p| p.void_vault_enabled);
    let vault = app.player.as_ref().map(|p| &p.banks[3]);
    // `ItemSpaceStatus.CanTakeItemToPersonalInventory` (`Player.cs:246-256`):
    // `CanTakeItem && !ItemIsGoingToVoidVault` — a vault-only fit is not
    // personal-inventory room.
    let space = crate::item::item_space(
        &app.inventory,
        &app.equip.ammo,
        kind,
        prefix,
        |idx| app.is_favorite(idx),
        if vault_enabled { vault } else { None },
        |i| app.player.as_ref().is_some_and(|p| p.vault_favorites[i]),
    );
    if space.can_take && !space.to_void_vault {
        return true;
    }
    // `:39163-39167` — a coin's scan covers the coin rows too (pInv 50-53).
    // Boolean-equivalent post-check: `item_space` already admitted the grid
    // arm; only the coin-row half can still answer true here.
    let max = registry::max_stack(kind);
    registry::is_coin(kind)
        && app
            .equip
            .coins
            .iter()
            .any(|s| s.count == 0 || (s.kind == kind && s.count < max))
}

/// Kind-only [`inventory_has_room_for_prefixed`] probe (prefix 0). The live
/// shift-out cursor passes the real `item.prefix` (chest.rs:2360-2363,
/// `app/clicks.rs`'s equip-unequip arm), so this wrapper is the test/unit
/// convenience form only.
pub(crate) fn inventory_has_room_for(app: &App, kind: u16) -> bool {
    inventory_has_room_for_prefixed(app, kind, 0)
}

/// `ChestUI.TryPlacingInChest` (`ChestUI.cs:1201-1281`) — the shift-in
/// transfer from inventory `slot` into the open chest: a stack-merge pass
/// over every partial same-kind chest slot, then the whole remainder into the
/// first empty slot. The return mirrors the C#'s `flag2`: only the
/// `just_check` branches set it (`:1226-1230`/:1263-1267), so the real pass
/// always answers false — its only caller ignores the value
/// (`ItemSlot.cs:846`) — and mutates without playing a cue for the probe.
/// The bank containers (`chest < -1`) are M3-STORE-1;
/// `IsBlockedFromTransferIntoChest` (`ChestUI.cs:1283-1294`) is a bank-only rule —
/// noted for STORE-1.
/// The source slot of a `TryPlacingInChest` walk. The C# reads and writes
/// through the `inv[slot]` reference of one `Player.inventory[0..58]` array; the
/// port keeps the 10x5 grid in `App.inventory` and the coin (ctx 1) / ammo
/// (ctx 2) rows in `App.equip` (`inv.rs:27-28`), so the placer takes the
/// reference shape instead of a bare index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// `Player.inventory[0..49]`.
    Inv(usize),
    /// `Player.inventory[50..53]`.
    Coin(usize),
    /// `Player.inventory[54..57]`.
    Ammo(usize),
}

impl Source {
    fn read(self, app: &App) -> ItemSlot {
        match self {
            Source::Inv(i) => app.inventory.get(i).copied().unwrap_or(EMPTY_SLOT),
            Source::Coin(k) => app.equip.coins.get(k).copied().unwrap_or(EMPTY_SLOT),
            Source::Ammo(k) => app.equip.ammo.get(k).copied().unwrap_or(EMPTY_SLOT),
        }
    }

    fn write(self, app: &mut App, item: ItemSlot) {
        match self {
            Source::Inv(i) => {
                if let Some(s) = app.inventory.get_mut(i) {
                    *s = item;
                }
            }
            Source::Coin(k) => {
                if let Some(s) = app.equip.coins.get_mut(k) {
                    *s = item;
                }
            }
            Source::Ammo(k) => {
                if let Some(s) = app.equip.ammo.get_mut(k) {
                    *s = item;
                }
            }
        }
    }

    /// The `App.favorite_slots` key (vanilla inventory index) of the source.
    fn favorite_index(self) -> usize {
        match self {
            Source::Inv(i) => i,
            Source::Coin(k) => crate::inv::coin_slot_index(k),
            Source::Ammo(k) => crate::inv::ammo_slot_index(k),
        }
    }
}

pub(crate) fn try_placing_in_chest(app: &mut App, slot: usize, just_check: bool) -> bool {
    try_placing_from(app, Source::Inv(slot), just_check)
}

/// [`try_placing_in_chest`] over any [`Source`] — the ctx-1/ctx-2 shift arms
/// (`ItemSlot.cs:680-686` passes the context to `TryPlacingInChest`, which
/// reads that context's array).
pub(crate) fn try_placing_from(app: &mut App, from: Source, just_check: bool) -> bool {
    // `GetCurrentContainer` (`Player.cs:33812-33823`): `chest -2..-5` map to
    // bank..bank4 and `TryPlacingInChest` (`ChestUI.cs:1201-1211`) walks that
    // container too; `IsBlockedFromTransferIntoChest` (`:1283-1294`) refuses a
    // favorited Piggy Bank (3213) into bank and a favorited Void Bag
    // (4131/5325) into bank4.
    if let Some(bi) = app
        .player
        .as_ref()
        .and_then(|p| crate::bank::bank_for_chest(p.chest))
    {
        let mut item = from.read(app);
        // `ChestUI.TryPlacingInChest` (`ChestUI.cs:1201-1281`) has no stack
        // gate on the source: a zero-count phantom (`kind > 0, count == 0`)
        // still rides the merge pass (`maxStack > 1`, `stack < maxStack`).
        if item.kind == 0 {
            return false;
        }
        let favorited = app.is_favorite(from.favorite_index());
        if favorited && ((item.kind == 3213 && bi == 0) || (matches!(item.kind, 4131 | 5325) && bi == 3)) {
            return false;
        }
        let max_items = crate::bank::BANK_SLOTS;
        let max = registry::max_stack(item.kind);
        let mut placeable = false;
        let mut filled_bank_slot: Option<usize> = None;
        {
            let Some(player) = app.player.as_mut() else {
                return false;
            };
            let bank = &mut player.banks[bi];
            // The merge pass (`ChestUI.cs:1213-1253`) — stackable kinds only.
            if max > 1 {
                for i in 0..max_items {
                    let s = bank[i];
                    // `ChestUI.cs:1217`: `stack >= maxStack || !CanStack` — an
                    // occupied slot is `type > 0`; a zero-count phantom merges.
                    if s.kind == 0 || s.count >= registry::max_stack(s.kind) || !can_stack(&item, &s) {
                        continue;
                    }
                    let slot_max = registry::max_stack(s.kind);
                    let mut num = item.count;
                    if item.count + s.count > slot_max {
                        num = slot_max - s.count;
                    }
                    if just_check {
                        placeable = placeable || num > 0; // `:1226-1230`
                        break;
                    }
                    bank[i] = ItemSlot {
                        count: s.count + num,
                        ..s
                    };
                    app.audio
                        .play_grab_sound(-1.0, -1.0, app.rngs.global());
                    item.count -= num;
                    if item.count == 0 {
                        item = EMPTY_SLOT;
                        break;
                    }
                }
            }
            // The empty-slot pass (`ChestUI.cs:1254-1279`).
            if item.count > 0 {
                for j in 0..max_items {
                    if bank[j].count != 0 {
                        continue;
                    }
                    if just_check {
                        placeable = true;
                        break;
                    }
                    app.audio
                        .play_grab_sound(-1.0, -1.0, app.rngs.global());
                    bank[j] = item;
                    filled_bank_slot = Some(j);
                    item = EMPTY_SLOT;
                    break;
                }
            }
        }
        if !just_check {
            // `item2[j] = item.Clone()` (`ChestUI.cs:1269`) keeps
            // `Item.favorited`; the vault's star lives in the parallel
            // `vault_favorites` row, so mirror the source bit there.
            if bi == 3 {
                if let Some(j) = filled_bank_slot {
                    if let Some(p) = app.player.as_mut() {
                        p.vault_favorites[j] = favorited;
                    }
                }
            }
            from.write(app, item);
            if item.count == 0 {
                // `SetDefaults(0)` on a fully moved stack clears the source's
                // `Item.favorited` (`Item.cs:41237`); a partial remainder keeps it.
                let fi = from.favorite_index();
                app.favorite_slots.retain(|&f| f != fi);
            }
        }
        return placeable;
    }
    let chest = match app.player.as_ref() {
        Some(p) if p.chest >= 0 => p.chest as usize,
        _ => return false, // `GetCurrentContainer`'s world-chest arm (`:1213`)
    };
    // The C# `Item item = inv[slot]` is a reference: every mutation below
    // (`item.stack -= num`, the final `SetDefaults(0)`) writes through to
    // `inv[slot]` — the port's copy + write-back replicates that, keeping
    // kind, name AND prefix on the drained remainder (the M3-CHEST-INT
    // deposit-prefix fix).
    let mut item = from.read(app);
    // As in the bank arm: C# has no stack gate on the source; a zero-count
    // phantom still merges (`ChestUI.cs:1217`) and is cleared (`SetDefaults(0)`).
    if item.kind == 0 {
        return false; // an air item never merges and never fills (`item.maxStack` 0)
    }
    let favorited = app.is_favorite(from.favorite_index());
    let max = registry::max_stack(item.kind);
    let mut placeable = false;
    // `Chest.item.Length` is the chest's own `maxItems` (`ChestUI.cs:1215`'s
    // `for (int i = 0; i < Main.chest[chest].maxItems; i++)`) — the file's
    // per-chest count, the default 40 for every port-created chest.
    let max_items = app
        .world_chests
        .get(chest)
        .filter(|c| !is_removed(c))
        .map_or(0, |c| c.max_items);
    // W4-c28: the pre-pass snapshot for the deposit's `32` diff.
    let before: Vec<ItemSlot> = (0..max_items)
        .map(|i| chest_slot(&app.world_chests, chest, i).unwrap_or(EMPTY_SLOT))
        .collect();
    // The merge pass (`ChestUI.cs:1213-1253`) — stackable kinds only.
    if max > 1 {
        for i in 0..max_items {
            let Some(s) = chest_slot(&app.world_chests, chest, i) else {
                break;
            };
            // `:1217` — a full slot (an air slot's maxStack 0 fails
            // `stack >= maxStack`) or one `Item.CanStack` refuses (alien
            // kind OR different prefix, `Item.cs:49865-49871`) skips. The
            // occupied gate is `type > 0`: a zero-count phantom merges.
            if s.kind == 0 || s.count >= registry::max_stack(s.kind) || !can_stack(&item, &s) {
                continue;
            }
            let slot_max = registry::max_stack(s.kind);
            // `:1221-1225` — the amount, capped by the slot's room.
            let mut num = item.count;
            if item.count + s.count > slot_max {
                num = slot_max - s.count;
            }
            if just_check {
                placeable = placeable || num > 0; // `:1226-1230`
                break;
            }
            // `:1231-1233` — the merge, sound 7. (The `:1243-1247`
            // `item2[i].type == 0` re-clone arm is dead behind the `:1217`
            // skip: a non-skipped slot already stacks with the item.)
            // `num == 0` only for a zero-count phantom source; the C#
            // `item2[i].stack += 0` leaves the destination slot untouched, so
            // skip the normalized `set_chest_slot` write (it would turn the
            // phantom destination into air).
            if num > 0 {
                set_chest_slot(
                    &mut app.world_chests,
                    chest,
                    i,
                    ItemSlot {
                        count: s.count + num,
                        ..s
                    },
                );
            }
            // W4-d79 — `SoundEngine.PlaySound(7)` (`ChestUI.cs:1233`): the
            // UNPOSITIONED int overload, one case-7 `Next(-10, 11) * 0.01`
            // pitch draw (`LegacySoundPlayer.cs:725`) + the Grab single-voice
            // Stop/re-create (`:718-722`). The deposit runs from the
            // shift-click handler OUTSIDE every SwapRandom block, so the draw
            // rides the bare-`Main.rand` stand-in (`rngs.global()`, the
            // S1-P-i43 transfer-cue convention).
            app.audio
                .play_grab_sound(-1.0, -1.0, app.rngs.global());
            item.count -= num;
            if item.count == 0 {
                item = EMPTY_SLOT; // `:1234-1236` — `item.SetDefaults(0)`
                break;
            }
        }
    }
    // The empty-slot pass (`ChestUI.cs:1254-1279`) — one slot takes the whole
    // remainder.
    if item.count > 0 {
        for j in 0..max_items {
            let Some(s) = chest_slot(&app.world_chests, chest, j) else {
                break;
            };
            if s.count != 0 {
                continue; // `:1259`
            }
            if just_check {
                placeable = true; // `:1263-1267`
                break;
            }
            // W4-d79 — `SoundEngine.PlaySound(7)` (`ChestUI.cs:1268`): the
            // unpositioned case-7 pitch draw + Grab pool, on the bare stream
            // (the merge-pass peer above).
            app.audio
                .play_grab_sound(-1.0, -1.0, app.rngs.global());
            set_chest_slot(&mut app.world_chests, chest, j, item); // `:1269-1270` — the whole clone
            if favorited {
                // `item2[j] = item.Clone()` (`:1269`) is a MemberwiseClone: the
                // deposited stack keeps `Item.favorited`.
                set_chest_favorite(&mut app.world_chests, chest, j, true);
            }
            item = EMPTY_SLOT; // `:1270` — `SetDefaults(0)` (write-through)
            break;
        }
    }
    if !just_check {
        // The drained slot's remainder — air when fully moved
        // (`:1246`/:1270's `SetDefaults(0)` write-through).
        from.write(app, item);
        if item.count == 0 {
            // `SetDefaults(0)` on a fully moved stack clears the source's
            // `Item.favorited` (`Item.cs:41237`); a partial remainder keeps it.
            let fi = from.favorite_index();
            app.favorite_slots.retain(|&f| f != fi);
        }
        // W4-c28: the ctx-1/2 shift-deposit's `32` per filled chest slot
        // (`ChestUI.cs:1239`/`:1250`/`:1275` — the merge + empty-slot passes).
        // The port diffs the whole pass against the pre-pass snapshot.
        app.send_chest_item_diff(chest as i32, &before);
    }
    placeable
}

/// The shift-out transfer of one chest slot into the player's inventory —
/// the cursor-8 arm of `ItemSlot.OverrideLeftClick` (`ItemSlot.cs:800-812`):
/// `inv[slot] = player.GetItem(inv[slot], QuickTransferFromSlot)`.
/// `GetItemSettings.QuickTransferFromSlot` (`GetItemSettings.cs:58`) is
/// NoText-only. The remainder stays in the chest slot. The
/// `FitsAmmoSlot`/`FillAmmo` pre-pass (`Player.cs:39734-39741`) runs before
/// the grid walk (ammo goes to the 4 ammo rows first); the void vault
/// (`:39784-39787`) stays out; `DoCoins` (`:39635-39651`) landed
/// with S1-P-i50 (immediate per-fill calls, the retry fix — not a deferred
/// sweep).
pub(crate) fn quick_transfer_from_slot(app: &mut App, chest_slot_idx: usize) {
    let chest_idx = match app.player.as_ref() {
        Some(p) if p.chest >= 0 => p.chest as usize,
        _ => return,
    };
    let Some(src) = chest_slot(&app.world_chests, chest_idx, chest_slot_idx) else {
        return;
    };
    // `ItemSlot.cs:800-812`: `inv[slot] = player.GetItem(inv[slot], ...)` runs
    // for any non-air `Item`, including a zero-count phantom (`kind > 0,
    // count == 0`); only air (`type == 0`) is a no-op.
    if src.kind == 0 {
        return;
    }
    // The chest stack's `Item.favorited` (a shift deposit clones it into the
    // chest, `ChestUI.cs:1269`): it drives the forward empty-slot pass and the
    // favorited flag of the destination slot (`Player.cs:39764-39783`,
    // `:39951`).
    let favorited = chest_favorite(&app.world_chests, chest_idx, chest_slot_idx);
    let remainder = quick_transfer_into_player(app, src, favorited);
    if remainder.kind > 0 && remainder.count == 0 {
        // An unplaced phantom returns verbatim; `set_chest_slot` normalizes
        // half-air writes to air, so write it in place without normalization.
        if let Some(c) = app.world_chests.get_mut(chest_idx) {
            if !is_removed(c) && chest_slot_idx < c.max_items {
                if chest_slot_idx >= c.slots.len() {
                    c.slots.resize(chest_slot_idx + 1, EMPTY_SLOT);
                }
                c.slots[chest_slot_idx] = remainder;
            }
        }
    } else {
        set_chest_slot(&mut app.world_chests, chest_idx, chest_slot_idx, remainder);
    }
}

/// The cursor-8 shift-take of a bank cell (contexts 4/32, `ItemSlot.cs:772-784`):
/// `inv[slot] = player.GetItem(inv[slot], QuickTransferFromSlot)` over the open
/// bank (`GetCurrentContainer`, `Player.cs:33812-33823`) — the bank cell is the
/// source, the remainder stays in it; the vault's favourite clears when the cell
/// empties (`ItemSlot.cs:2152`'s `!item.IsAir && item.favorited`).
pub(crate) fn quick_transfer_from_bank(app: &mut App, bi: usize, bank_slot_idx: usize) {
    let Some(src) = app
        .player
        .as_ref()
        .and_then(|p| p.banks.get(bi))
        .and_then(|b| b.get(bank_slot_idx))
        .copied()
    else {
        return;
    };
    // As in the world-chest arm: a zero-count phantom cell is still an item
    // for `Player.GetItem` (`ItemSlot.cs:772-784`).
    if src.kind == 0 {
        return;
    }
    // `ItemSlot.cs:772-784` passes the bank cell's `Item` (favorited included)
    // to `Player.GetItem`: a starred bank4 cell (ctx 32, `canFavoriteAt[32]`)
    // scans the empty slots forward and keeps the star on the destination
    // (`Player.cs:39764-39773`, `:39951`).
    let favorited = bi == 3
        && app
            .player
            .as_ref()
            .is_some_and(|p| p.vault_favorites[bank_slot_idx]);
    let remainder = quick_transfer_into_player(app, src, favorited);
    // A consumed item comes back as `EMPTY_SLOT` (`kind == 0`); an unplaced
    // zero-count phantom (`kind > 0, count == 0`) stays in the cell.
    let remainder = if remainder.kind == 0 {
        EMPTY_SLOT
    } else {
        remainder
    };
    if let Some(p) = app.player.as_mut() {
        p.banks[bi][bank_slot_idx] = remainder;
        if bi == 3 && remainder.kind == 0 {
            p.vault_favorites[bank_slot_idx] = false;
        }
    }
}

/// `Player.GetItem(item, QuickTransferFromSlot)` (`Player.cs:39719-39789`) and
/// its fill helpers — shared by the world-chest and bank cursor-8 arms; returns
/// the unplaced remainder (`ItemSlot { count: remainder, ..src }`). `favorited`
/// is the source stack's `Item.favorited` (the chest slot's parallel bit):
/// it flips the empty-slot scan forward (`:39764-39773`) and marks the
/// destination slot favorited on an empty fill (`:39951`).
fn quick_transfer_into_player(app: &mut App, src: ItemSlot, favorited: bool) -> ItemSlot {
    /// `GetItem_FillIntoOccupiedSlot`'s merge step (`Player.cs:39875-39914`):
    /// as much of `remainder` as a partial slot accepts — the accept gate is
    /// `CanItemSlotAcceptPickup` (`Player.cs:39609-39624`): the favorited
    /// one-per-inventory refusal (`:39615-39618`) plus `Item.CanStack` (same
    /// kind AND same prefix, `Item.cs:49865-49871`).
    fn merge_into(
        s: &mut ItemSlot,
        item: &ItemSlot,
        favorited: bool,
        remainder: &mut u32,
    ) -> bool {
        if favorited && crate::item::only_need_one_in_inventory(s.kind) {
            return false; // `:39615-39618` — a favorited single-copy slot refuses
        }
        let max = registry::max_stack(item.kind);
        // `:39877` gates on the DESTINATION's `type > 0`, not its stack: a
        // zero-count phantom destination (`kind > 0, count == 0`) is a merge
        // target when `stack < maxStack` and `CanStack` accepts.
        if s.kind > 0 && can_stack(s, item) && s.count < max {
            let moved = (max - s.count).min(*remainder);
            s.count += moved;
            *remainder -= moved;
            true
        } else {
            false
        }
    }

    /// `GetItem_FillEmptyInventorySlot` (`Player.cs:39941-39968`): one empty
    /// slot takes the whole remainder — `inventory[i] = returnItem` clones
    /// the whole item, prefix included. The gate is the destination's `type !=
    /// 0` (`:39943`), not its stack: a zero-count phantom is not an empty slot.
    fn fill_empty(s: &mut ItemSlot, item: &ItemSlot, remainder: &mut u32) -> bool {
        if s.kind == 0 {
            *s = ItemSlot {
                count: *remainder,
                ..*item
            };
            *remainder = 0;
            true
        } else {
            false
        }
    }

    let is_coin = registry::is_coin(src.kind); // `Item.IsACoin` (`Item.cs:373-383`)
    let mut remainder = src.count;
    // `live` mirrors the C# `Item` still being an item: `false` once GetItem
    // returned a fresh air `new Item()` (fully merged/filled), `true` while a
    // remainder or an unplaced zero-count phantom (`kind > 0, count == 0`)
    // still rides the passes.
    let mut live = src.kind > 0;
    // S1-E-21f — the fill chimes are `PlaySound(IsACoin ? 38 : 7)`
    // (`Player.cs:39881`/`:39949`) through the case-7/case-38 maths. The
    // chest transfer runs from the CLICK handler, outside every SwapRandom
    // block — the bare-`Main.rand` stand-in (the wave-C net-strike
    // precedent), snapshotted before the field borrows below.
    let mut pickup_rng = std::mem::replace(app.rngs.global(), tr_core::UnifiedRandom::default());
    let App {
        inventory,
        equip,
        audio,
        favorite_slots,
        achievements,
        ..
    } = app;
    // `Player.cs:39734-39741` — the `FitsAmmoSlot`/`FillAmmo` pre-pass: an
    // ammo-fitting item merges into the 4 ammo rows (partial same-kind slots
    // first, then the first EMPTY row when `CanFillEmptyAmmoSlot`) before
    // the grid walk. Each accepted fill is one case-7 chime (`:39663`/
    // `:39710`); a fully consumed stack leaves the chest slot air.
    if crate::item::fits_ammo_slot(src.kind) {
        let max = registry::max_stack(src.kind);
        let mut consumed_in_ammo = false;
        for slot in equip.ammo.iter_mut() {
            if slot.kind == 0 || slot.count >= max || !can_stack(slot, &src) {
                continue; // `:39657` — `type <= 0 || stack >= maxStack`
            }
            audio.play_pickup_sound(false, &mut pickup_rng); // `:39663`
            let room = max - slot.count;
            if remainder <= room {
                slot.count += remainder;
                remainder = 0;
                consumed_in_ammo = true;
                break; // `:39678` — `new Item`
            }
            slot.count = max;
            remainder -= room;
        }
        if !consumed_in_ammo
            && (remainder > 0 || src.count == 0)
            && crate::item::can_fill_empty_ammo_slot(src.kind)
        {
            if let Some(j) = equip.ammo.iter().position(|s| s.kind == 0) {
                equip.ammo[j] = ItemSlot {
                    count: remainder,
                    ..src
                }; // `:39700`
                remainder = 0;
                if favorited && !favorite_slots.contains(&crate::inv::ammo_slot_index(j)) {
                    // `inventory[j] = newItem` (`:39700`) carries `favorited`.
                    favorite_slots.push(crate::inv::ammo_slot_index(j));
                }
                audio.play_pickup_sound(false, &mut pickup_rng); // `:39710`
                consumed_in_ammo = true;
            }
        }
        // `:39737-39740`: after FillAmmo, `type == 0 || stack == 0` returns a
        // fresh `new Item()` — a placed stack or a zero-count phantom is spent.
        if consumed_in_ammo || remainder == 0 {
            live = false;
        }
    }
    // The occupied-slot pass (`Player.cs:39742-39753`): coins start at the C#
    // coin slots 50-53 (the `num2 = -4` arm, `:39729-39733`), then the grid.
    // `:39881` — `IsACoin ? 38 : 7` per accepted slot. S1-P-i50 retry: coins
    // walk the carry view in C# index order with `DoCoins` IMMEDIATELY per
    // fill (`:39893`/`:39909`) — a conversion can merge-and-air a coin row
    // the later empty pass then refills, so the deferred sweep changed slot
    // placement.
    if is_coin {
        let mut slots = crate::item::carry_slots_mut(inventory, &mut equip.coins, None);
        let n = slots.len(); // INV + COINS = 54
        // Occupied pass, C# `i = -4..50`: coin rows 50-53, then grid 0-49.
        if live {
            for i in (crate::item::INV..n).chain(0..crate::item::INV) {
                if merge_into(
                    &mut slots[i],
                    &src,
                    favorite_slots.contains(&i),
                    &mut remainder,
                ) {
                    audio.play_pickup_sound(true, &mut pickup_rng); // `:39881`
                    // `AchievementsHelper.NotifyItemPickup` (`Player.cs:39895`/`:39900`)
                    let _ = achievements
                        .notify(crate::achievements::CondKind::ItemPickup(src.kind));
                    crate::item::do_coins_fav(&mut slots, i, Some(&mut *favorite_slots)); // `:39893`/`:39909`
                    if remainder == 0 {
                        live = false;
                        break;
                    }
                }
            }
        }
        // Empty pass: favorited coins scan FORWARD 0..54 (`Player.cs:39764-39772`),
        // otherwise DESCENDING 53..0 (`:39774-39783`); the `!isACoin` gate
        // (`:39754`) skips the hotbar-first empty pass for coins.
        if live {
            for step in 0..n {
                let i = if favorited { step } else { n - 1 - step };
                if fill_empty(&mut slots[i], &src, &mut remainder) {
                    audio.play_pickup_sound(true, &mut pickup_rng); // `:39949`
                    // `NotifyItemPickup` (`Player.cs:39961`)
                    let _ = achievements
                        .notify(crate::achievements::CondKind::ItemPickup(src.kind));
                    if favorited && !favorite_slots.contains(&i) {
                        // `inventory[i] = returnItem` (`:39951`) keeps `favorited`.
                        favorite_slots.push(i);
                    }
                    crate::item::do_coins_fav(&mut slots, i, Some(&mut *favorite_slots)); // `:39959`
                    live = false;
                    break;
                }
            }
        }
    } else {
        if live {
            for (i, s) in inventory[..INV].iter_mut().enumerate() {
                if merge_into(s, &src, favorite_slots.contains(&i), &mut remainder) {
                    audio.play_pickup_sound(false, &mut pickup_rng); // `:39881`
                    // `NotifyItemPickup` (`Player.cs:39895`/`:39900`)
                    let _ = achievements
                        .notify(crate::achievements::CondKind::ItemPickup(src.kind));
                    if remainder == 0 {
                        live = false;
                        break;
                    }
                }
            }
        }
        // The empty-slot passes (`Player.cs:39754-39783`): the hotbar-first
        // arm for usable kinds (`!isACoin && newItem.useStyle != 0`, `:39754-39763`),
        // then favorited items scan FORWARD (`:39764-39773`) and the rest
        // REVERSE (`:39774-39783`). `favorited` is the chest stack's bit
        // (`ChestUI.cs:1269`'s `item.Clone()` keeps `Item.favorited`, and a
        // chest slot is not ctx 3's canFavoriteAt — the flag arrives with the
        // deposited item, not a chest-slot toggle).
        if live && crate::item::use_style(src.kind) != 0 {
            for i in 0..HOTBAR {
                if fill_empty(&mut inventory[i], &src, &mut remainder) {
                    audio.play_pickup_sound(false, &mut pickup_rng); // `:39949`
                    // `NotifyItemPickup` (`Player.cs:39961`)
                    let _ = achievements
                        .notify(crate::achievements::CondKind::ItemPickup(src.kind));
                    if favorited && !favorite_slots.contains(&i) {
                        // `inventory[i] = returnItem` (`:39951`) keeps `favorited`.
                        favorite_slots.push(i);
                    }
                    live = false;
                    break;
                }
            }
        }
        if live {
            for step in 0..INV {
                let i = if favorited { step } else { INV - 1 - step };
                if fill_empty(&mut inventory[i], &src, &mut remainder) {
                    audio.play_pickup_sound(false, &mut pickup_rng); // `:39949`
                    // `NotifyItemPickup` (`Player.cs:39961`)
                    let _ = achievements
                        .notify(crate::achievements::CondKind::ItemPickup(src.kind));
                    if favorited && !favorite_slots.contains(&i) {
                        // `inventory[i] = returnItem` (`:39951`) keeps `favorited`.
                        favorite_slots.push(i);
                    }
                    live = false;
                    break;
                }
            }
        }
    }
    // Return the bare stream with its draws consumed (the snapshot pattern) —
    // after the field borrows end.
    *app.rngs.global() = pickup_rng;
    // The unplaced remainder stays in the source slot (its prefix rides along;
    // an empty remainder normalises to air in the caller). A consumed item
    // (including a zero-count phantom merged/filled) is air; an unplaced
    // phantom still rides back as `src`.
    if live {
        ItemSlot {
            count: remainder,
            ..src
        }
    } else {
        EMPTY_SLOT
    }
}

// --- Rename flow (M3-CHEST-UI phase 5) ---------------------------------------
//
// `ChestUI.RenameChest`/`RenameChestSubmit`/`RenameChestCancel`
// (`ChestUI.cs:827-869`) + `IngameFancyUI.OpenVirtualKeyboard(2)`
// (`IngameFancyUI.cs:86-129`). The port's keyboard is the front-end screen:
// the rename opens `FrontScreen::Keyboard` mid-game with the
// `KeyboardTail::ChestRename` session whose submit/cancel tails land here.
// Shape deviations (phase-5 discovery Gaps #1/#2/#6): the keyboard parks the
// world routes, so `Main.editChest` is exactly "the rename session is open"
// and the panel hides while it is; IME/`blockKey`/`clrInput` have no port
// route. The name store is the `WorldChest` entity itself — the M6-SAVE-1
// phase-3 fold retired the `App.chest_names` side map (the `.wld` round-trip
// needs the name on the chest, `SaveChests:1653`).

/// `Chest.MaxNameLength` (`Chest.cs:64`) — also the `UIVirtualKeyboard` ctor's
/// `maxLength` default the chest context opens with (`:159`).
pub(crate) const CHEST_MAX_NAME_LENGTH: usize = 20;

/// The stored `Chest.name` (`Chest.cs:82`) at the store index — the panel's
/// name line (`ChestUI.cs:115-122`), the rename prefill and the rename
/// submit's write target. A negative index (no container open) or a removed
/// slot reads as the empty name.
pub(crate) fn chest_name(app: &App, idx: i32) -> &str {
    stored_name(&app.world_chests, idx)
}

/// [`chest_name`]'s store-scoped form: the borrow stays field-scoped at the
/// frame's draw site (`app/frame.rs` builds the panel bundle while borrowing
/// disjoint `App` fields). A negative index (no container open) or a removed
/// slot reads as the empty name.
pub(crate) fn stored_name(chests: &[WorldChest], idx: i32) -> &str {
    if idx < 0 {
        return "";
    }
    chests
        .get(idx as usize)
        .filter(|c| !is_removed(c))
        .map_or("", |c| c.name.as_str())
}

/// `Chest.maxItems` (`Chest.cs:78`) of the entry at `idx` — the panel's and
/// the scroll's window size (`ChestUI.cs:376-377`). The default
/// [`DEFAULT_MAX_ITEMS`] for a closed container, an out-of-range index or a
/// removed slot (the C# `Main.chest[idx].maxItems` never runs on a null).
pub(crate) fn chest_max_items(chests: &[WorldChest], idx: i32) -> u32 {
    if idx < 0 {
        return DEFAULT_MAX_ITEMS;
    }
    chests
        .get(idx as usize)
        .filter(|c| !is_removed(c))
        .map_or(DEFAULT_MAX_ITEMS, |c| c.max_items as u32)
}

/// `ChestUI.RenameChest` (`ChestUI.cs:827-838`): the rename button's dispatch
/// — open the keyboard while no editor is live, submit the live text
/// otherwise.
pub(crate) fn rename_button_click(app: &mut App) {
    if !app.chest_editing() {
        open_rename(app);
    } else {
        let text = app.chest_edit_text().to_string();
        rename_submit(app, &text);
    }
}

/// `IngameFancyUI.OpenVirtualKeyboard(2)` (`IngameFancyUI.cs:86-129`): sound
/// 12, the prefill (the stored name, else the tile default at the open
/// chest's origin) and the ctx-2 keyboard (`UI.EnterNewName`, the ctor
/// defaults `allowEmpty: false, maxLength: 20` — 20 is also
/// [`CHEST_MAX_NAME_LENGTH`], `Chest.cs:64`). `chest < 0` no-ops (`false`):
/// the C# would index `Main.chest[-1]`, unreachable in vanilla because the
/// rename button only draws with a chest open — the port answers calmly
/// (DW-5.4). The unified `Player.chest` makes the guard exclude the banks
/// too — correct per `ChestUI.cs:198`'s bank hide rule + `:844-848`
/// (M3-CHEST-INT). `CanDisplay(2)` is unconditionally true
/// (`UIVirtualKeyboard.cs:1022-1029`); `Main.clrInput` (`:128`) has no port
/// route (the front screen parks the world input routes).
pub(crate) fn open_rename(app: &mut App) -> bool {
    let (chest, chest_x, chest_y) = match app.player.as_ref() {
        Some(p) if p.chest >= 0 => (p.chest, p.chest_x, p.chest_y),
        _ => return false, // the DW-5.4 guard (`ChestUI.cs:844-848`'s calm arm)
    };
    app.audio.play_menu("Menu_Tick"); // `:90` — `SoundEngine.PlaySound(12)`
    // `:103-119` — the tile-default decode at the open chest's origin. The C#
    // assigns `Main.defaultChestName` ONLY inside the tile.type 21 / 467 / 88
    // branches; any other kind leaves the previous value untouched.
    let default_name = app
        .world
        .tile(chest_x, chest_y)
        .filter(|t| matches!(t.kind, 21 | 467 | 88))
        .map(|t| default_chest_name(t.kind, t.frame_x));
    if let Some(name) = &default_name {
        app.chest_default_name = name.clone();
    }
    // `:102-123` — `npcChatText = chest.name`; an empty name falls to
    // `Main.defaultChestName` (the just-assigned or stale value), which
    // becomes the keyboard's starting text.
    let initial = {
        let stored = chest_name(app, chest);
        if stored.is_empty() {
            app.chest_default_name.clone()
        } else {
            stored.to_string()
        }
    };
    // `:124` — `Main.editChest = true`; `:133-156` — the ctx-2 keyboard onto
    // `Main.InGameUI` with the submit/cancel closures
    // (`ChestUI.RenameChestSubmit`/`RenameChestCancel` + `Close`).
    app.open_keyboard_with_tail(
        Request {
            label: crate::ui::keyboard::enter_new_name(),
            initial,
            allow_empty: false,
            max_length: CHEST_MAX_NAME_LENGTH,
            context: Context::Chest,
        },
        None,
        KeyboardTail::ChestRename,
    );
    true
}

/// `ChestUI.RenameChestSubmit` (`ChestUI.cs:840-861`) + the submit closure's
/// `IngameFancyUI.Close(quiet: true)` (`IngameFancyUI.cs:148-156`): sound 12,
/// the editor closes, then the chest<0 no-op (:844-848), the
/// default-name-to-empty rule (:849-852) and the write-if-different
/// (:853-860 — the MP client latches `editedChestName`, the
/// [`flush_edited_chest_name`] seam, S1-P-i43). `text` is the live
/// keyboard text — `Main.npcChatText`'s per-tick sync
/// (`UIVirtualKeyboard.cs:1061-1067`); the C# submit closure ignores its
/// trimmed argument (`:363`), so the untrimmed text is what lands.
pub(crate) fn rename_submit(app: &mut App, text: &str) -> u32 {
    app.audio.play_menu("Menu_Tick"); // `:842`
    app.front = None; // `Main.editChest = false` (:843) + `Close(quiet: true)`
    let chest = match app.player.as_ref() {
        Some(p) if p.chest >= 0 => p.chest,
        _ => return 12, // `:844-848`
    };
    let mut name = text.to_string();
    if name == app.chest_default_name {
        name = String::new(); // `:849-852`
    }
    // `:853-860` — the write-if-different guard, onto the entity's own field
    // (the retired `App.chest_names` side map's target). The MP client latches
    // `editedChestName` on the write (`:855-859`) — the next `33` send carries
    // the name (`flush_edited_chest_name`, S1-P-i43).
    let mut wrote = false;
    if let Some(entry) = app
        .world_chests
        .get_mut(chest as usize)
        .filter(|c| !is_removed(c))
    {
        if entry.name != name {
            entry.name = name;
            wrote = true;
        }
    }
    if wrote && matches!(app.net, crate::app::NetRole::Client(_)) {
        if let Some(p) = app.player.as_mut() {
            p.edited_chest_name = true; // `:858` — netMode 1 only
        }
    }
    12
}

/// `NetMessage.cs:887-919` case 33's name byte + text, shared by the two
/// `SendData(33)` arms of the pending rename: a live source chest (the
/// `number2 == 1f` arm, `Main.cs:17862`/`:17581`, open-click
/// `Player.cs:33199`/`:33413`) writes the UTF-16 code-unit count
/// `text5.Length` cast to `byte` (`:901` — mod 256) — an empty or >-20 byte
/// turns into the 255 refusal byte (`:902-905`) with no text, else `1..=20`
/// carries the text (`:906-909`);
/// a missing/null source (`Main.cs:17864-17867` else arm: `SendData(33, ...,
/// null, ..., number2 = 0f)`) writes the nameless `name_len == 0`. Returns
/// `(name_len, name)`.
fn chest_flush_name(chests: &[WorldChest], name_src: i32) -> (u8, String) {
    let src = if name_src >= 0 {
        chests.get(name_src as usize).filter(|c| !is_removed(c))
    } else {
        None
    };
    let Some(src) = src else {
        return (0, String::new()); // `Main.cs:17866` — nameless 33 (`num14 = 0`)
    };
    let name = src.name.clone();
    // `NetMessage.cs:901`: `num14 = (byte)text5.Length` — .NET's
    // `string.Length` is UTF-16 code units (an astral char counts 2), and the
    // unchecked byte cast truncates mod 256 BEFORE the `:902` 0/>20 gate.
    let len = (name.encode_utf16().count() & 0xFF) as u8;
    if len == 0 || len > 20 {
        (255, String::new()) // `NetMessage.cs:902-905` — the 255 refusal byte
    } else {
        (len, name) // `NetMessage.cs:906-909`
    }
}

/// The `editedChestName` client flush (`Player.cs:33197-33201`, the dresser
/// twin `:33411-33415`; `Main.TrySyncingMyPlayer`'s close-transition send
/// `Main.cs:17856-17874` is the same seam): a pending rename rides the NEXT
/// `33 SyncPlayerChest` — the CURRENT open index with the stored name
/// (`NetMessage.SendData(33, ..., NetworkText.FromLiteral(name), chest, 1f)`,
/// the `number2 == 1f` name arm `NetMessage.cs:887-919`: length 1..=20 writes
/// the text, an empty or too-long name writes the 255 refusal byte; a null
/// source chest is the nameless `number2 == 0f` 33, `Main.cs:17864-17867`).
/// The flag clears on the send. Client-only (`Main.netMode == 1`); the host and
/// single player never latch it. S1-P-i43.
pub(crate) fn flush_edited_chest_name(app: &mut App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if !p.edited_chest_name {
        return;
    }
    let chest = p.chest;
    // The name source: the open-click sites read `Main.chest[this.chest]`
    // (the still-open chest); the close-transition site reads
    // `Main.chest[player.chest]` — the LAST-SYNCED index (`Main.cs:17581`),
    // the chest the rename landed on before the close.
    let name_src = if chest >= 0 { chest } else { p.prev_synced_chest };
    let (name_len, name) = chest_flush_name(&app.world_chests, name_src);
    // The writer's coords (`NetMessage.cs` case 33): `number > -1` reads the
    // chest's tile, else 0/0.
    let (cx, cy) = if chest > -1 { (p.chest_x, p.chest_y) } else { (0, 0) };
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::PlayerChest(crate::net::PlayerChest {
            chest: chest as i16,
            x: cx as i16,
            y: cy as i16,
            name_len,
            name,
        }));
    }
    if let Some(p) = app.player.as_mut() {
        p.edited_chest_name = false; // `Player.cs:33200`
    }
}

/// `ChestUI.RenameChestCancel` (`ChestUI.cs:859-865`): sound 12, the editor
/// closes without writing (`editChest = false`, `npcChatText = ""` — the live
/// keyboard sync parks the typed name in `App.npc_chat_text`, so the cancel
/// must clear it). The port's modal shape closes the keyboard screen with the
/// edit — the C# panel-cancel (ID 6) leaves the keyboard open (recorded
/// deviation). `Main.blockKey` (`:864`) has no port route.
pub(crate) fn rename_cancel(app: &mut App) -> u32 {
    app.audio.play_menu("Menu_Tick"); // `:861`
    app.front = None;
    app.npc_chat_text.clear(); // `:863` — `Main.npcChatText = string.Empty`
    12
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemSlot;
    use crate::player::Player;

    fn world() -> World {
        World::new("t".into(), 120, 120)
    }

    fn set_tile(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].frame_x = frame_x;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
    }

    /// W4-g52 — the `34` refusal drop tables (`WorldGen.cs:41989-42274`
    /// `GetItemDrop_Chests` / `:50376-50558` `GetItemDrop_Dressers`): the
    /// C#'s switch arms verbatim, the base for unlisted
    /// styles, and the `secondType` family split.
    #[test]
    fn w4_g52_the_chest_refusal_drop_tables_match_the_csharp() {
        // GetItemDrop_Chests — the 21 family (secondType false), base 48.
        assert_eq!(get_item_drop_chests(0, false), 48);
        assert_eq!(get_item_drop_chests(1, false), 306);
        assert_eq!(get_item_drop_chests(2, false), 306);
        assert_eq!(get_item_drop_chests(5, false), 343);
        assert_eq!(get_item_drop_chests(18, false), 1528);
        assert_eq!(get_item_drop_chests(23, false), 1528);
        assert_eq!(get_item_drop_chests(51, false), 3181);
        assert_eq!(get_item_drop_chests(99, false), 48, "unlisted keeps the base");
        // The 467 family (secondType true), base 3884.
        assert_eq!(get_item_drop_chests(0, true), 3884);
        assert_eq!(get_item_drop_chests(1, true), 3885);
        assert_eq!(get_item_drop_chests(12, true), 4712);
        assert_eq!(get_item_drop_chests(13, true), 4712);
        assert_eq!(get_item_drop_chests(37, true), 6118);
        assert_eq!(get_item_drop_chests(99, true), 3884);
        // GetItemDrop_Dressers — base 334, the 1..=3 and 5..=15 ranges.
        assert_eq!(get_item_drop_dressers(0), 334);
        assert_eq!(get_item_drop_dressers(1), 647);
        assert_eq!(get_item_drop_dressers(3), 649);
        assert_eq!(get_item_drop_dressers(4), 918);
        assert_eq!(get_item_drop_dressers(5), 2386);
        assert_eq!(get_item_drop_dressers(15), 2396);
        assert_eq!(get_item_drop_dressers(16), 2529);
        assert_eq!(get_item_drop_dressers(64), 6121);
        assert_eq!(get_item_drop_dressers(99), 334, "unlisted keeps the base");
    }

    /// W4-g52 — `try_create_chest` keeps the C# `-1` caller-visible
    /// (`Chest.cs:595-597`): a taken coord or a full store refuses, where
    /// `create_chest` panics on the same path.
    #[test]
    fn w4_g52_try_create_chest_refuses_a_taken_coord() {
        let mut chests: Vec<WorldChest> = Vec::new();
        assert_eq!(try_create_chest(&mut chests, 10, 18), Some(0));
        // The same coord is taken — FindEmptyChest misses (`Chest.cs:529-533`).
        assert_eq!(try_create_chest(&mut chests, 10, 18), None);
        // A fresh coord claims the next slot.
        assert_eq!(try_create_chest(&mut chests, 30, 40), Some(1));
    }

    /// c29295 — the `Chest.FindEmptyChest` can-place hook (`TileObjectData.cs:
    /// 3202/:3465/:3475`, `processedCoordinates: true`) is called by
    /// `TileObject.CanPlace` with the raw cursor cell `(x, y)`
    /// (`TileObject.cs:728`), so it asks the store at those anchor coordinates,
    /// not at the origin-adjusted top-left (A10-0048).
    #[test]
    fn c29295_placement_free_checks_anchor_coords_and_refuses_taken_coords() {
        let mut chests: Vec<WorldChest> = Vec::new();
        // Chest 21 origin (0,1): clicked/anchor cell (10,19).
        assert!(placement_free(&chests, 21, 0, 10, 19));
        create_chest(&mut chests, 10, 19);
        assert!(!placement_free(&chests, 21, 0, 10, 19));
        assert!(placement_free(&chests, 21, 0, 30, 20));
        // Dresser 88: anchor cell (20,20) is the hook coordinate.
        create_chest(&mut chests, 20, 20);
        assert!(!placement_free(&chests, 88, 0, 20, 20));
        assert!(placement_free(&chests, 88, 0, 20, 19));
    }

    /// A10-0048 — `HookCheckIfCanPlace` (`Chest.FindEmptyChest`) compared the
    /// anchor cell `(x, y)` in C# (`TileObject.cs:728`): a top-left record
    /// (10,18) does not block the anchor (10,19) hook call, a record at the
    /// anchor does; `TileObjectData.cs:3463-3465` tile 21 origin (0,1).
    #[test]
    fn a10_0048_placement_free_uses_the_anchor_cell_not_top_left() {
        let mut chests: Vec<WorldChest> = Vec::new();
        create_chest(&mut chests, 10, 18);
        assert!(placement_free(&chests, 21, 0, 10, 19));
        assert!(!placement_free(&chests, 21, 0, 10, 18));
        // The un-framed 467 shares the same origin (0,1).
        assert!(placement_free(&chests, 467, 0, 10, 19));
        assert!(!placement_free(&chests, 467, 0, 10, 18));
        // 88 origin (1,1): top-left (20,20) does not block anchor (21,21).
        create_chest(&mut chests, 20, 20);
        assert!(placement_free(&chests, 88, 0, 21, 21));
        assert!(!placement_free(&chests, 88, 0, 20, 20));
    }

    /// DW-1.1 — `CreateChest`/`FindChest`/`FindEmptyChest`/`RemoveChest`
    /// (`Chest.cs:513-541`, `:590-604`, `:132-141`): the store cycle with the
    /// coord-collision `-1` rule and the first-null-slot reuse.
    #[test]
    fn store_create_find_find_empty_is_empty_remove_cycles() {
        let mut chests: Vec<WorldChest> = Vec::new();
        // Create claims the first null slot (`Chest.cs:522-541`).
        let a = create_chest(&mut chests, 10, 18);
        assert_eq!(a, 0);
        assert_eq!(chests[a].tile, (10, 18));
        assert!(
            chests[a].slots.is_empty(),
            "a fresh chest is empty instances (Chest.cs:107-109)"
        );
        // `FindChest` answers the coords, misses elsewhere (`Chest.cs:513-520`).
        assert_eq!(find_chest(&chests, 10, 18), Some(0));
        assert_eq!(find_chest(&chests, 11, 18), None);
        // A second chest takes the next slot.
        assert_eq!(create_chest(&mut chests, 30, 40), 1);
        // The collision rule (`Chest.cs:529-533`): any chest at the coords
        // refuses the empty-slot search with `-1` — the C# `None`.
        assert_eq!(find_empty_chest(&chests, 10, 18), None);
        assert_eq!(find_empty_chest(&chests, 30, 40), None);
        // Free coords hand out the append slot.
        assert_eq!(find_empty_chest(&chests, 50, 50), Some(2));
        // `RemoveChest` nulls the slot; `FindChest` misses it, the slot reads
        // as absent, and the next empty-slot search reuses the index
        // (`Chest.cs:524-536` first-null rule).
        remove_chest(&mut chests, 0);
        assert_eq!(find_chest(&chests, 10, 18), None);
        assert_eq!(chest_slots(&chests, 0), None);
        assert_eq!(find_empty_chest(&chests, 90, 90), Some(0));
        // `CreateChest` after the removal reclaims slot 0; held indices of
        // the other slots never shift (`Chest.cs:132-141` nulls in place).
        assert_eq!(create_chest(&mut chests, 90, 90), 0);
        assert_eq!(chests[0].tile, (90, 90));
        assert_eq!(chests[1].tile, (30, 40));
    }

    /// DW-1.1 — `Chest.IsEmpty` (`Chest.cs:166-176`) and the empty-entry ≡
    /// absent rule: an emptied entry answers like an absent one for the
    /// break refusal (the `editing.rs` closure's `stack > 0` scan) while
    /// `FindChest` still finds it — the chest exists, it is just empty.
    #[test]
    fn is_empty_and_empty_entry_equivalence() {
        let mut chests: Vec<WorldChest> = Vec::new();
        let idx = create_chest(&mut chests, 10, 18);
        assert!(chests[idx].is_empty());
        chests[idx].slots = vec![slot(9, 6)];
        assert!(!chests[idx].is_empty());
        // A drained slot is air in place (`Item.IsAir`: type 0 and stack 0),
        // not a removed entry.
        chests[idx].slots = vec![EMPTY_SLOT, slot(619, 4)];
        assert!(!chests[idx].is_empty());
        chests[idx].slots = vec![EMPTY_SLOT, EMPTY_SLOT];
        assert!(chests[idx].is_empty());
        assert_eq!(
            find_chest(&chests, 10, 18),
            Some(idx),
            "an empty entry is not a removed slot"
        );
    }

    /// DW-1.1 — the contract's `get`/`get_mut` (`chest_slots`/
    /// `chest_slots_mut`): the slot slice at an index, `None` for
    /// out-of-range and removed slots, `get_mut` writing through.
    #[test]
    fn chest_slots_on_removed_and_out_of_range() {
        let mut chests: Vec<WorldChest> = Vec::new();
        let idx = create_chest(&mut chests, 10, 18);
        chests[idx].slots = vec![slot(9, 6), EMPTY_SLOT, slot(619, 4)];
        assert_eq!(
            chest_slots(&chests, idx),
            Some(&[slot(9, 6), EMPTY_SLOT, slot(619, 4)][..])
        );
        assert_eq!(chest_slots(&chests, 5), None);
        remove_chest(&mut chests, idx);
        assert_eq!(chest_slots(&chests, idx), None);
        let other = create_chest(&mut chests, 40, 40);
        // The reuse claimed the tombstone's slot; a fresh chest is empty
        // until a slot is stocked (phase 4's placement grows the list).
        chests[other].slots = vec![slot(9, 6)];
        if let Some(slots) = chest_slots_mut(&mut chests, other) {
            slots[0] = slot(48, 1);
        }
        assert_eq!(chests[other].slots[0], slot(48, 1));
    }

    /// DW-1.1 — `Main.maxChests` (`Main.cs:1033`) bounds the store: the 8000th
    /// chest takes the last slot and the next create hits the C# `-1` path
    /// (`Chest.cs:524` scans `i < 8000`). `create_chest` panics on the
    /// caller-contract violation (its doc).
    #[test]
    #[should_panic(expected = "create_chest follows a find-first miss")]
    fn create_chest_refuses_the_8000th_chest() {
        let mut chests: Vec<WorldChest> = Vec::new();
        for i in 0..MAX_CHESTS {
            let x = (i % 1000) as i32;
            let y = 1000 + (i / 1000) as i32;
            assert_eq!(create_chest(&mut chests, x, y), i);
        }
        assert_eq!(
            find_empty_chest(&chests, 5000, 5000),
            None,
            "the store is full"
        );
        create_chest(&mut chests, 5000, 5000);
    }

    /// DW-1.2 — `Chest.IsLocked` (`Chest.cs:301-313`): every locked `frameX`
    /// range pinned at both boundaries, tile 467 style 13, the null-tile
    /// branch, and the no-active-check reading.
    #[test]
    fn is_locked_frame_boundaries_match_chest_cs() {
        let mut w = world();
        // Tile 21 (`TileID.Containers`): the six inclusive ranges — one probe
        // cell per range so the boundaries cannot mask each other.
        let ranges = [
            (72, 106),
            (144, 178),
            (828, 1006),
            (1296, 1330),
            (1368, 1402),
            (1440, 1474),
        ];
        for (n, &(lo, hi)) in ranges.iter().enumerate() {
            let x = 4 + n as i32 * 2;
            set_tile(&mut w, x, 10, 21, (lo - 1) as i16);
            assert!(!is_locked(&w, x, 10), "frameX {lo}-1 unlocks");
            set_tile(&mut w, x, 10, 21, lo as i16);
            assert!(is_locked(&w, x, 10), "frameX {lo} locks");
            set_tile(&mut w, x, 10, 21, hi as i16);
            assert!(is_locked(&w, x, 10), "frameX {hi} locks");
            set_tile(&mut w, x, 10, 21, (hi + 1) as i16);
            assert!(!is_locked(&w, x, 10), "frameX {hi}+1 unlocks");
        }
        // Tile 467 (`TileID.Containers2`): locked iff `frameX / 36 == 13`
        // (styles 0..12 and 14+ are plain chests).
        set_tile(&mut w, 4, 20, 467, 467);
        assert!(!is_locked(&w, 4, 20), "467/36 == 12 unlocks");
        set_tile(&mut w, 4, 20, 467, 468);
        assert!(is_locked(&w, 4, 20), "468/36 == 13 locks");
        set_tile(&mut w, 4, 20, 467, 503);
        assert!(is_locked(&w, 4, 20), "503/36 == 13 locks");
        set_tile(&mut w, 4, 20, 467, 504);
        assert!(!is_locked(&w, 4, 20), "504/36 == 14 unlocks");
        // A non-container tile is never locked; an unframed tile 21
        // (`frameX -1`, the "must be computed" sentinel) is unlocked.
        set_tile(&mut w, 4, 30, 1, 90);
        assert!(!is_locked(&w, 4, 30), "stone is not a chest");
        set_tile(&mut w, 6, 30, 21, -1);
        assert!(!is_locked(&w, 6, 30), "frameX -1 unlocks");
        // The C# null-tile branch (`Chest.cs:303-305`): a missing tile reads
        // locked. And the decode ignores activity, as the C# does.
        assert!(is_locked(&w, 119, 120), "out of bounds ≡ null tile");
        set_tile(&mut w, 8, 30, 21, 90);
        let i = w.index(8, 30);
        w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
        assert!(is_locked(&w, 8, 30), "an inactive locked frame still locks");
    }

    /// DW-1.3 — `Chest.IsLockedOrInUse` (`Chest.cs:178-188`): the in-use
    /// player wins before the lock decode; the bank early-false is vacuous
    /// (the banks are `Player.banks`, never store entries — S1-P-i43);
    /// absent/removed slots are neither.
    #[test]
    fn is_locked_or_in_use_matches_chest_cs() {
        let mut w = world();
        set_tile(&mut w, 10, 18, 21, 0); // unlocked chest tile
        set_tile(&mut w, 30, 40, 21, 90); // locked chest tile
        let mut chests: Vec<WorldChest> = Vec::new();
        let open = create_chest(&mut chests, 10, 18);
        let locked = create_chest(&mut chests, 30, 40);
        // Idle player: the lock decode decides.
        assert!(!is_locked_or_in_use(&chests, &w, open, -1));
        assert!(
            is_locked_or_in_use(&chests, &w, locked, -1),
            "frameX 90 locks"
        );
        // `IsPlayerInChest` (`Chest.cs:267-274`): any browsing player puts it
        // in use — even an unlocked chest.
        assert!(is_locked_or_in_use(&chests, &w, open, open as i32));
        assert!(is_locked_or_in_use(&chests, &w, locked, locked as i32));
        // A removed or out-of-range slot is neither locked nor in use.
        remove_chest(&mut chests, open);
        assert!(!is_locked_or_in_use(&chests, &w, open, -1));
        assert!(!is_locked_or_in_use(&chests, &w, 9, -1));
    }

    /// `Chest.UsingChest` (`Chest.cs:498-509`) — the single-player reading:
    /// true iff the slot exists (not removed) and the player browses it.
    #[test]
    fn using_chest_follows_the_single_player_reading() {
        let mut chests: Vec<WorldChest> = Vec::new();
        let idx = create_chest(&mut chests, 10, 18);
        assert!(using_chest(&chests, idx, idx as i32));
        assert!(!using_chest(&chests, idx, -1), "no chest open");
        assert!(
            !using_chest(&chests, idx, idx as i32 + 1),
            "another chest open"
        );
        remove_chest(&mut chests, idx);
        assert!(
            !using_chest(&chests, idx, idx as i32),
            "a null slot is unusable"
        );
    }

    #[test]
    fn default_chest_name_matches_the_chestui_chain() {
        // `ChestUI.cs:124-140` — the tile-style default the panel shows while
        // the stored name is empty. The live localization rows first
        // (S1-P-i43 — the shipped Legacy JSON IS on disk), the generated item
        // names as the resource-less fallback. The lang lock pins the
        // manager state against the parallel reload tests.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(default_chest_name(21, 0), "Chest"); // style 0
        assert_eq!(default_chest_name(21, 36), "Gold Chest"); // style 1
        // The locked twins: `Chest.Lock` shifts +36 (`Chest.cs:449-453`).
        assert_eq!(default_chest_name(21, 72), "Locked Gold Chest");
        assert_eq!(default_chest_name(21, 144), "Locked Shadow Chest");
        // The biome chests shift +180 → styles 23-27 (`Chest.cs:454-458`).
        assert_eq!(default_chest_name(21, 828), "Locked Jungle Chest");
        // `Lang.cs:503-506`: styles 52+ alias style 0.
        assert_eq!(default_chest_name(21, 1908), "Chest");
        // Tile 467: style 4 is the Dead Man's Chest (`ChestUI.cs:129-131`) —
        // `Lang.GetItemNameValue(3988)` carries the apostrophe
        // (`en-US.Items.json:4232` "Dead Man's Chest"); the generated
        // identifier split ("Dead Mans Chest") is only the fallback.
        assert_eq!(default_chest_name(467, 144), "Dead Man's Chest");
        assert_eq!(default_chest_name(467, 180), "Solar Chest");
        // Tile 88 dressers read frameX / 54 (`:137-139`).
        assert_eq!(default_chest_name(88, 0), "Dresser");
        assert_eq!(default_chest_name(88, 54), "Ebonwood Dresser");
        // A style with no placing item still names through the localization
        // row — style 13 of tile 467 is `LegacyChestType2.13` = "Locked
        // {$ItemName.DungeonDesertChest}" → "Locked Desert Chest".
        assert_eq!(default_chest_name(467, 468), "Locked Desert Chest");
        // The resource-less fallback keeps the generated names: the v30
        // itemdata regen carries the localization spelling (`Dead Man's
        // Chest`) for the twin rule.
        assert_eq!(chest_type_name(0, 21), "Chest");
        assert_eq!(chest_type_name(2, 21), "Locked Gold Chest");
        assert_eq!(chest_type_name(4, 467), "Dead Man's Chest");
        assert_eq!(chest_type_name(13, 467), "");
    }

    // --- Phase 2: the open/close + locking interaction -----------------------

    /// A phase-1 tile probe with the frame's row set — the 2×2 placement
    /// needs both axes (the origin decode reads `frameY / 18`).
    fn set_chest_tile(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].frame_x = frame_x;
        w.tiles[i].frame_y = frame_y;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
    }

    /// A full 2×2 chest: the left column carries `origin_frame_x`, the right
    /// column `+18` (the 18 px sheet pitch); the bottom row is `frameY` 18.
    /// The kind is marked frame-important, like every real placement path
    /// (`WorldGen.PlaceChest` → `TileObjectData`'s `frame_important`, mirrored
    /// into `World.frame_important` by `edit::place`); a bare `World::new`
    /// leaves the table empty and `framing` would re-frame the chest as a
    /// block on the first wire wake.
    fn place_chest(w: &mut World, x: i32, y: i32, kind: u16, origin_frame_x: i16) {
        let k = kind as usize;
        if w.frame_important.len() <= k {
            w.frame_important.resize(k + 1, false);
        }
        w.frame_important[k] = true;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_chest_tile(
                w,
                x + dx,
                y + dy,
                kind,
                origin_frame_x + if dx == 1 { 18 } else { 0 },
                if dy == 1 { 18 } else { 0 },
            );
        }
    }

    /// A headless `App` over `w` with a spawned player (the `mining_app`
    /// shape, editing.rs:2559-2562).
    fn interact_app(w: World) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app
    }

    /// The tile center's world position (the editing.rs cursor px → tile
    /// round-trip: `(px / TILE_PX).floor()`).
    fn click(x: i32, y: i32) -> Vec2 {
        Vec2::new(x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0)
    }

    /// Stand the player on tile `(x, y)` before exercising the right-click
    /// open path — `LookForTileInteractions` gates the chest/dresser arms on
    /// `IsInTileInteractionRange(Simple)` (`Player.cs:32257`) and the
    /// spawned test player sits at the world spawn (60, 30).
    fn stand_at(app: &mut App, x: i32, y: i32) {
        let p = app.player.as_mut().unwrap();
        p.x = x as f32 * 16.0;
        p.y = y as f32 * 16.0;
    }

    /// [`try_open_chest_at_cursor`] with the player standing on the clicked
    /// tile (the in-reach witness form for the existing open tests). The
    /// store entry is created the way the C# placement path does
    /// (`Chest.AfterPlacement_Hook` → `Chest.CreateChest`): the right-click
    /// path is a pure `Chest.FindChest` miss→no-open now (c4679/c4680), and
    /// the tests' `place_chest` helper only writes tiles.
    fn open_chest_at(app: &mut App, x: i32, y: i32) -> bool {
        if let Some((ox, oy)) = chest_origin(&app.world, x, y) {
            if find_chest(&app.world_chests, ox, oy).is_none() {
                create_chest(&mut app.world_chests, ox, oy);
            }
        }
        stand_at(app, x, y);
        try_open_chest_at_cursor(app, click(x, y))
    }

    /// [`try_open_dresser_at_cursor`] with the player standing on the
    /// clicked tile.
    fn open_dresser_at(app: &mut App, x: i32, y: i32) -> bool {
        stand_at(app, x, y);
        try_open_dresser_at_cursor(app, click(x, y))
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    /// A prefixed fixture slot (the M3-PREFIX rolled-prefix shape).
    fn prefixed_slot(kind: u16, count: u32, prefix: u16) -> ItemSlot {
        ItemSlot {
            name: registry::name(kind),
            prefix,
            ..slot(kind, count)
        }
    }

    /// A headless app whose open chest (index 0, tile origin (10, 18)) holds
    /// `slots` — the shift-transfer helpers' fixture (the `chest_app` shape
    /// from clicks.rs's tests, minus the screen geometry they need).
    fn transfer_app(slots: Vec<ItemSlot>) -> App {
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            slots,
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        let p = app.player.as_mut().unwrap();
        p.chest = 0;
        p.chest_x = 10;
        p.chest_y = 18;
        app
    }

    /// DW-2.1 — the open/close cycle (`Player.cs:33370-33577`
    /// `TileInteractionsUse` BasicChest block + `OpenChest` `:33825-33846`):
    /// the click sets `chest/chest_x/chest_y` and opens the inventory, the
    /// same chest's click closes (`chest = -1` — the C# keeps `chestX/Y`,
    /// `:33552-33556`), and the toggle's sound ids are the C# 10 (fresh open
    /// `:33560`) / 11 (close `:33555`) / 12 (re-open with another chest open
    /// `:33569`). The store entry exists from placement/load; the click only
    /// looks it up (`Chest.FindChest`, `:33543`).
    #[test]
    fn dw_2_1_open_close_cycle_sets_chest_state_and_sounds() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        place_chest(&mut w, 30, 40, 21, 0);
        let mut app = interact_app(w);
        app.crafting_open = true;
        // The placement/load entry (`Chest.AfterPlacement_Hook` / `from_wld`);
        // the right-click path never creates one (c4679/c4680).
        assert_eq!(create_chest(&mut app.world_chests, 10, 18), 0);

        // The open click through the public path: state + the existing entry.
        assert!(open_chest_at(&mut app, 10, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
        assert_eq!(
            (
                app.player.as_ref().unwrap().chest_x,
                app.player.as_ref().unwrap().chest_y
            ),
            (10, 18)
        );
        assert!(app.inventory_open, "`Main.playerInventory = true` (OpenChest :33837)");
        assert!(!app.crafting_open, "`NewCraftingUI.Close` (:33836)");
        assert_eq!(
            find_chest(&app.world_chests, 10, 18),
            Some(0),
            "the pre-registered entry is reused (no create-on-miss)"
        );
        assert!(app.world_chests[0].is_empty(), "a fresh entry is empty");

        // The toggle's sound ids, driven through the same helper the click
        // path uses (`:33548-33570`).
        assert_eq!(toggle_open(&mut app, 10, 18, 0), 11, "same chest closes");
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the close resets `chest`"
        );
        assert_eq!(
            (
                app.player.as_ref().unwrap().chest_x,
                app.player.as_ref().unwrap().chest_y
            ),
            (10, 18),
            "the C# keeps chestX/Y on close (:33552-33556)"
        );
        // A fresh open with nothing open plays 10 (`:33557-33560`).
        let b = create_chest(&mut app.world_chests, 30, 40);
        assert_eq!(toggle_open(&mut app, 30, 40, b as i32), 10);
        assert_eq!(app.player.as_ref().unwrap().chest, b as i32);
        // Opening another chest while one is open plays 12 (`:33566-33569`).
        assert_eq!(toggle_open(&mut app, 10, 18, 0), 12);
        assert_eq!(app.player.as_ref().unwrap().chest, 0);

        // c4720 — a chest tile with no store entry: `FindChest == -1` skips the
        // `if (num77 != -1)` block (`Player.cs:33543`/`:33548`) — the click is
        // consumed, nothing opens and no entry is created.
        let mut w2 = world();
        place_chest(&mut w2, 20, 20, 21, 0);
        let mut miss = interact_app(w2);
        stand_at(&mut miss, 20, 20);
        assert!(try_open_chest_at_cursor(&mut miss, click(20, 20)), "consumed");
        assert_eq!(miss.player.as_ref().unwrap().chest, -1, "no open on a miss");
        assert!(!miss.inventory_open, "no inventory open on a miss");
        assert!(miss.world_chests.is_empty(), "no create-on-miss");
    }

    /// The gold-chest style-1 frame band (`Player.cs:33561-33564`,
    /// `AchievementsHelper.cs:346-348`) completes I_AM_LOOT's `Peek` flag on a
    /// fresh open. frameX 36..72 is the plain Gold Chest (`default_chest_name
    /// (21, 36) == "Gold Chest"`); the locked style-2 frame starts at 72 and
    /// the Shadow chest is style 4 (frameX 144-178).
    #[test]
    fn opening_a_gold_chest_frame_fires_i_am_loot_peek() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 36); // style 1: frameX 36..72
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(app
            .achievements
            .list
            .iter()
            .any(|a| a.name == "I_AM_LOOT" && a.completed));
    }

    /// DW-2.2 - the per-tick close (`HandleBeingInChestRange`,
    /// `Player.cs:31303-31385`): out of the `Simple` reach of the chest's
    /// hitbox, or a dead tile at the origin, force-closes with sound 11 —
    /// the close is the tick's job, not an open-time guard.
    #[test]
    fn dw_2_2_tick_close_forces_close_out_of_range_or_dead_tile() {
        let mut w = world();
        place_chest(&mut w, 10, 10, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);

        // In range (the player's center clamps into the chest's deflated
        // rect inside the ±5/±3 bounds): stays open and plays no close cue.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 150.0;
            p.y = 150.0;
        }
        let cues = app.audio.played_cues().len();
        tick_open(&mut app);
        assert_eq!(app.player.as_ref().unwrap().chest, 0, "in range stays open");
        assert_eq!(
            app.audio.played_cues().len(),
            cues,
            "in range plays no cue"
        );

        // Out of range: the force close (`Player.cs:31366-31373`, sound 11 =
        // legacy `Menu_Close` through `play_menu_sound`).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 480.0;
            p.y = 150.0;
        }
        let cues = app.audio.played_cues().len();
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "out of range force-closes"
        );
        assert_eq!(
            app.audio.played_cues()[cues..].to_vec(),
            vec!["Menu_Close".to_string()],
            "the out-of-range close plays legacy 11 (Menu_Close) once"
        );

        // Re-open, then kill the tile: the dead-tile arm (`Player.cs:31374-31378`).
        assert!(open_chest_at(&mut app, 10, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 150.0;
            p.y = 150.0;
        }
        let i = app.world.index(10, 10);
        app.world.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
        let cues = app.audio.played_cues().len();
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "a dead tile force-closes"
        );
        assert_eq!(
            app.audio.played_cues()[cues..].to_vec(),
            vec!["Menu_Close".to_string()],
            "the dead-tile close plays legacy 11 (Menu_Close) once"
        );

        // Nothing open: the tick is a no-op (`Player.cs:31305` guard).
        tick_open(&mut app);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
    }

    /// DW-1.2 — the per-tile hitbox table (`Player.cs:31387-31412`): every
    /// container family's rect at the origin, in world px, before the
    /// `Inflate(-1, -1)` deflation (`:31407` — X += 1, Y += 1, W −= 2, H −= 2
    /// inside [`in_interaction_range_to_multi_tile_hitbox`]; the deflate is
    /// observable at the right/bottom clamp edge at tile granularity — see
    /// the boundary test below — so the undeformed rect values are pinned
    /// here directly). The bank rows are the M3-CHEST-INT addition — the
    /// banks share the world chest's per-tick close now.
    #[test]
    fn test_DW_1_2_hitbox_rect_table_matches_the_csharp() {
        // 463/491 (`:31391-31394`) — 3×4 at −1/−2 tiles.
        assert_eq!(multi_tile_hitbox_px_rect(463, 10, 20), (144, 288, 48, 64));
        assert_eq!(multi_tile_hitbox_px_rect(491, 10, 20), (144, 288, 48, 64));
        // The `BasicChest` set {21, 467} (`TileID.cs:570`) + the 97 safe
        // (`:31395-31398`) — 2×2.
        assert_eq!(multi_tile_hitbox_px_rect(21, 10, 10), (160, 160, 32, 32));
        assert_eq!(multi_tile_hitbox_px_rect(467, 10, 10), (160, 160, 32, 32));
        assert_eq!(multi_tile_hitbox_px_rect(97, 10, 10), (160, 160, 32, 32));
        // The 88 dresser (`:31399-31402`) — 3×2.
        assert_eq!(multi_tile_hitbox_px_rect(88, 10, 10), (160, 160, 48, 32));
        // The 29 piggy (`:31403-31406`) — 2×1.
        assert_eq!(multi_tile_hitbox_px_rect(29, 10, 19), (160, 304, 32, 16));
        // An unmatched kind answers `Rectangle.Empty` (`:31389`).
        assert_eq!(multi_tile_hitbox_px_rect(0, 10, 10), (0, 0, 0, 0));
    }

    /// DW-1.2 — the bank tile (29) rides the per-tick close
    /// (`HandleBeingInChestRange`, `Player.cs:31303-31385`): the piggy's 2×1
    /// rect (`:31403-31406`, deflated to 30×14) keeps the open bank in reach
    /// below it and force-closes out of reach above — the bank auto-close
    /// the port never had (M3-CHEST-INT). The close plays legacy sound 11
    /// (`Menu_Close`, `Player.cs:31370`).
    #[test]
    fn test_DW_1_2_tick_open_range_closes_bank_out_of_range() {
        let mut w = world();
        // A piggy bank 2×1 at (10, 19) — frame columns 0/18.
        set_tile(&mut w, 10, 19, 29, 0);
        set_tile(&mut w, 11, 19, 29, 18);
        let mut app = interact_app(w);
        // The bank opens through the shared toggle (the editing.rs arm's
        // callee) — `chest`/`chestX`/`chestY` land on the player.
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 10);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -2);
        assert_eq!((p.chest_x, p.chest_y), (10, 19));

        // In range: just below the piggy, the center clamps into the deflated
        // rect (Bottom 319 px → tile 19) inside the ±5/±3 bounds — stays open.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 166.0; // center x 176 — inside [161, 191]
            p.y = 320.0; // center y 341 — clamps to the rect's bottom
        }
        let cues = app.audio.played_cues().len();
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -2,
            "in range stays open"
        );
        assert_eq!(app.audio.played_cues().len(), cues, "in range plays no cue");

        // Out of range: far above, the clamp still lands on tile 19 but the
        // reach's hy is 18 — the close (`Player.cs:31366-31373`, sound 11).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 166.0;
            p.y = 200.0;
        }
        let cues = app.audio.played_cues().len();
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "out of range closes"
        );
        assert_eq!(
            app.audio.played_cues()[cues..].to_vec(),
            vec!["Menu_Close".to_string()],
            "the close plays legacy 11 (Menu_Close) once"
        );
    }

    /// DW-1.2 — the bank's dead-tile close (`Player.cs:31374-31378`): a
    /// deactivated origin tile force-closes the open bank, same as the world
    /// chests.
    #[test]
    fn test_DW_1_2_tick_open_bank_dead_tile_closes() {
        let mut w = world();
        set_tile(&mut w, 10, 19, 29, 0);
        set_tile(&mut w, 11, 19, 29, 18);
        let mut app = interact_app(w);
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 10);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 166.0;
            p.y = 320.0;
        }
        let i = app.world.index(10, 19);
        app.world.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "a dead tile force-closes"
        );
    }

    /// DW-1.2 — the inflate(−1)/closest-point boundary (`Player.cs:31407-31411`):
    /// the reach test runs on the CLAMPED point (`Utils.ClosestPointInRect`,
    /// `Utils.cs:1581-1595`) and the `Simple` bounds are inclusive
    /// (`Collision.InTileBounds`, `Collision.cs:3776`) over the `ceil`-derived
    /// edges (`TileReachCheckSettings.cs:51-53`) — one px across the edge
    /// flips the answer. The `Inflate(-1, -1)` deflate (`:31407`) moves the
    /// chest (10, 10) rect's Right/Bottom to 191 px (`:31397` 160+32, deflated
    /// to 191 vs 192 undeformed), which `(int)x >> 4` maps to tile 11 vs 12:
    /// the right/bottom clamp probes below pin it at tile granularity.
    #[test]
    fn test_DW_1_2_inflate_closest_point_boundary_at_the_reach_edge() {
        let mut w = world();
        place_chest(&mut w, 10, 10, 21, 0);
        let mut app = interact_app(w);
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);

        // The X edge, far left: the center clamps to the rect's Left (161 px
        // → tile 10); hx = ceil((x + 20)/16) − 1 + 5 decides. px 61 →
        // ceil(81/16) = 6 → hx 10 ≥ 10: in bounds, stays open.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 61.0;
            p.y = 150.0; // center y 171 — inside the rect's [161, 191]
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            0,
            "the boundary px stays in reach"
        );

        // px 60 → ceil(80/16) = 5 → hx 9 < 10: the same clamp point is out of
        // the reach — the close.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 60.0;
            p.y = 150.0;
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "one px past the reach closes"
        );

        // Re-open for the Y edge, above the chest: the clamp lands on tile 10
        // (Top 161), hy = ceil((y + 42)/16) − 1 + 3 — y 71 keeps it (hy 10),
        // y 70 closes (hy 9). The re-open is fresh (the chest was closed) —
        // sound 10.
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 166.0; // center x 176 — no X clamp
            p.y = 71.0;
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            0,
            "the boundary py stays in reach"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.y = 70.0;
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "one px past the vertical reach closes"
        );

        // The deflate is observable at the right/bottom clamp edges: the
        // 191 px Right/Bottom maps to tile 11; the undeformed 192 px would map
        // to tile 12, which the same probe keeps in reach. Re-open (fresh, 10).
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 271.0; // lx = 16 - 5 = 11 → clamped tx 11 stays in reach
            p.y = 150.0;
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            0,
            "the deflated right edge clamps to tile 11 and stays in reach"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.x = 272.0; // lx = 17 - 5 = 12 → tx 11 < 12 closes
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "one px past the right clamp closes (191 px deflate, not 192)"
        );

        // Bottom edge: y 239 keeps it (ly = 11), y 240 closes (ly = 12).
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 166.0;
            p.y = 239.0; // center y 260 clamps to 191 → ty 11; ly = 11
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            0,
            "the deflated bottom edge clamps to tile 11 and stays in reach"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.y = 240.0; // ly = 15 - 3 = 12 → ty 11 < 12 closes
        }
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "one px past the bottom clamp closes (191 px deflate, not 192)"
        );
    }

    /// DW-1.3 — the shared block's sound ids for the bank values
    /// (`Player.cs:33548-33570`): a fresh bank open plays 10 (`:33557-33560`),
    /// the same bank's re-click closes with 11 (`:33552-33556`), opening
    /// another bank while one is open plays 12 (`:33566-33570`). The ids are
    /// `toggle_open`'s returned legacy ids — the callers play them through
    /// `play_menu_sound`'s 10/11/12 → Menu_Open/Menu_Close/Menu_Tick mapping
    /// (the world-chest values ride the same contract, the dw_2_1 pin).
    #[test]
    fn test_DW_1_3_toggle_open_returns_the_shared_block_sound_ids() {
        let mut app = interact_app(world());
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 10, "fresh bank open");
        assert_eq!(app.player.as_ref().unwrap().chest, -2);
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 11, "re-click closes");
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_eq!(toggle_open(&mut app, 20, 19, -3), 10, "fresh again");
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 12, "the switch");
        assert_eq!(app.player.as_ref().unwrap().chest, -2);
    }

    /// W4-g56 — the tile-vault open's `disableVoidBag` guard (`Player.cs:33134-
    /// 33139`): a locked vault slot leaves `num76 = -1`, so the shared open
    /// block never runs — `toggle_open(-5)` answers 0 (no cue), the chest stays
    /// closed, no stackSplit. The other banks (−2..−4) ignore the lock. The
    /// slot-5 echo clear re-opens the vault. MP-only; the witness arms the lock
    /// directly (the quick-stack producer is unported).
    #[test]
    fn w4_g56_the_tile_vault_open_refuses_while_the_slot_is_locked() {
        let mut app = interact_app(world());
        app.player.as_mut().unwrap().lock_net_slot(0);
        assert_eq!(toggle_open(&mut app, 10, 19, -5), 0, "the locked vault refuses");
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "stays closed");
        assert_eq!(app.stack_split, 0, "no stackSplit on the refused open");
        // The other banks ignore the vault lock.
        assert_eq!(toggle_open(&mut app, 10, 19, -2), 10, "the piggy opens");
        assert_eq!(app.player.as_ref().unwrap().chest, -2);
        // The echo clears the lock; the vault opens — with the piggy still
        // open this is the SWITCH arm, sound 12 (`Player.cs:33566-33570`).
        app.player.as_mut().unwrap().clear_void_bag_lock_on_echo(0);
        assert_eq!(toggle_open(&mut app, 10, 19, -5), 12, "the cleared lock opens (the switch)");
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
    }

    /// DW-1.4 — the one open-container field carries the full C# index space
    /// (`Player.chest`, `Player.cs:2876`): −1 closed, −2..−5 the banks (the
    /// `bank_for_chest` resolver order), ≥ 0 the `App.world_chests` store
    /// index. Every step replaces the previous value — there is no second
    /// field (`App.chest` is gone; the compile is the witness, the suite the
    /// reader sweep).
    #[test]
    fn test_DW_1_4_unified_field_carries_the_full_index_space() {
        let mut app = interact_app(world());
        let chest_of = |app: &App| app.player.as_ref().unwrap().chest;
        assert_eq!(chest_of(&app), -1, "closed");
        // The world chests (>= 0).
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        assert_eq!(chest_of(&app), 0);
        // The banks in the resolver order (−2..−5 → banks[0..4]).
        for (i, idx) in [-2, -3, -4, -5].iter().enumerate() {
            assert_eq!(toggle_open(&mut app, 10, 10, *idx), 12, "switch to {idx}");
            assert_eq!(chest_of(&app), *idx);
            assert_eq!(crate::bank::bank_for_chest(*idx), Some(i));
        }
        // Back to a world chest, then closed.
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 12);
        assert_eq!(chest_of(&app), 0);
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 11);
        assert_eq!(chest_of(&app), -1);
    }

    /// DW-2.3 — the locked chest's click chain (`Player.cs:33456-33517`):
    /// the locked click consumes without opening (`flag14` blocks the
    /// `FindChest`), the right key unlocks and is consumed, and the chest
    /// opens on the next click.
    #[test]
    fn dw_2_3_locked_chest_click_consumes_key_unlocks_then_opens() {
        let mut w = world();
        place_chest(&mut w, 20, 10, 21, 72); // style 2 — the golden key 327
        let mut app = interact_app(w);

        // Locked, no key: the click is consumed, nothing opens; the
        // placement-registered entry stays untouched.
        assert!(open_chest_at(&mut app, 20, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_eq!(find_chest(&app.world_chests, 20, 10), Some(0));
        assert!(app.world_chests[0].is_empty(), "the locked click fills nothing");
        assert!(is_locked(&app.world, 20, 10), "still locked");

        // The right key: the unlock fires, the click is still consumed (no
        // open this click), and the key's stack decrements.
        app.inventory[0] = slot(327, 2);
        assert!(open_chest_at(&mut app, 20, 10));
        assert_eq!(app.world.tile(20, 10).unwrap().frame_x, 36, "72 - 36");
        assert_eq!(app.world.tile(21, 10).unwrap().frame_x, 54, "90 - 36");
        assert_eq!(app.inventory[0].count, 1, "the key is consumed");
        assert!(!is_locked(&app.world, 20, 10));
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the unlock consumes the click"
        );
        assert_eq!(find_chest(&app.world_chests, 20, 10), Some(0));
        assert!(app.world_chests[0].is_empty(), "the unlock opens nothing yet");

        // The next click opens (`:33541-33544` runs `FindChest` now).
        assert!(open_chest_at(&mut app, 20, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
        assert_eq!(
            (
                app.player.as_ref().unwrap().chest_x,
                app.player.as_ref().unwrap().chest_y
            ),
            (20, 10)
        );
    }

    /// DW-2.3 — the shadow key (329) unlocks without consuming
    /// (`flag16 = num78 != 329`, `Player.cs:33493`).
    #[test]
    fn dw_2_3_shadow_key_unlock_does_not_consume() {
        let mut w = world();
        place_chest(&mut w, 40, 10, 21, 144); // style 4 — the shadow key 329
        let mut app = interact_app(w);
        app.inventory[0] = slot(329, 5);
        assert!(open_chest_at(&mut app, 40, 10));
        assert_eq!(app.world.tile(40, 10).unwrap().frame_x, 108, "144 - 36");
        assert!(!is_locked(&app.world, 40, 10));
        assert_eq!(app.inventory[0].count, 5, "the shadow key is not consumed");
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the click is still consumed"
        );
        // And the unlocked chest opens on the next click.
        assert!(open_chest_at(&mut app, 40, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
    }

    /// S1-E-18b — `Chest.Unlock` fires the chest achievements inside the same
    /// arms that answer the frame shift: the Golden Chest's style 2 gives
    /// progression 19 (`Chest.cs:361`, DUNGEON_HEIST's second condition) and
    /// the Plantera-gated styles 23-27 / the Lihzahrd 467-13 give 20
    /// (`:378`/:399, BIG_BOOTY). The other unlockable styles fire neither.
    #[test]
    fn s1_e_18b_unlock_fires_the_chest_achievements() {
        let mut w = world();
        place_chest(&mut w, 20, 10, 21, 72); // style 2 — progression 19
        let mut app = interact_app(w);
        app.inventory[0] = slot(327, 1);
        let before = app.audio.played_count();
        assert!(open_chest_at(&mut app, 20, 10));
        assert!(!is_locked(&app.world, 20, 10), "the chest unlocked");
        assert_eq!(
            app.audio.played_count() - before,
            1,
            "`Chest.cs:404`'s `PlaySound(22)` - the Unlock cue, once"
        );
        assert!(progression(&app, 19), "DUNGEON_HEIST's chest arm");
        assert!(!progression(&app, 20), "the Golden Chest is not BIG_BOOTY");

        // Style 4 (shadow key) also shifts but fires neither id.
        let mut w = world();
        place_chest(&mut w, 40, 10, 21, 144);
        let mut app = interact_app(w);
        app.inventory[0] = slot(329, 1);
        assert!(open_chest_at(&mut app, 40, 10));
        assert!(!progression(&app, 19) && !progression(&app, 20));

        // The Plantera-gated style 23 → progression 20. `Chest.Unlock`
        // (`Chest.cs:372`) REFUSES while `!NPC.downedPlantBoss` — the i43
        // gate fix retired the old `true` fallback, so the fixture arms
        // the world flag (gate V4 witness fix; the pre-i43 test relied on
        // the WRONG always-true gate).
        let mut w = world();
        w.downed_plant_boss = true;
        place_chest(&mut w, 60, 10, 21, 828);
        let mut app = interact_app(w);
        app.inventory[0] = slot(1533, 1);
        assert!(open_chest_at(&mut app, 60, 10));
        assert!(progression(&app, 20), "BIG_BOOTY's Plantera-gated arm");

        // A refused unlock never credits anything and leaves the chest
        // locked: the same style 23 with the Plantera flag OFF holds the
        // biome key, stays locked and fires neither id (`Chest.Unlock`
        // answers false at `Chest.cs:372-375`).
        let mut w = world();
        place_chest(&mut w, 80, 10, 21, 828);
        let mut app = interact_app(w);
        app.inventory[0] = slot(1533, 1);
        assert!(open_chest_at(&mut app, 80, 10));
        assert!(is_locked(&app.world, 80, 10), "the gate refused the unlock");
        assert_eq!(app.inventory[0].count, 1, "the key is not consumed");
        assert!(!progression(&app, 19) && !progression(&app, 20));
    }

    /// S1-E-18b — `Chest.Lock`'s only progression arm is the tile-467
    /// style-12 Lihzahrd chest (`Chest.cs:466-476`: style 12 with
    /// `NPC.downedPlantBoss` → `NotifyProgressionEvent(20)` at `:473`); the
    /// plain tile-21 lock arms and a refused gate credit neither 19 nor 20.
    #[test]
    fn s1_e_18b_lock_fires_progression_20_for_the_lihzahrd_arm() {
        // Tile 467 style 12 (frameX 432), gated on Plantera: the lock runs,
        // shifts +36 (432 -> 468) and credits event 20 only.
        let mut w = world();
        w.downed_plant_boss = true;
        place_chest(&mut w, 20, 10, 467, 432);
        let mut app = interact_app(w);
        assert!(lock_chest_and_notify(&mut app, 20, 10, true));
        assert_eq!(app.world.tile(20, 10).unwrap().frame_x, 468, "432 + 36");
        assert!(progression(&app, 20), "BIG_BOOTY's Lihzahrd lock arm");
        assert!(!progression(&app, 19), "Chest.Lock never credits DUNGEON_HEIST");

        // The Plantera gate refuses: no shift, no credit (`Chest.cs:468-471`).
        let mut w = world();
        place_chest(&mut w, 20, 10, 467, 432);
        let mut app = interact_app(w);
        assert!(!lock_chest_and_notify(&mut app, 20, 10, false));
        assert_eq!(app.world.tile(20, 10).unwrap().frame_x, 432);
        assert!(!progression(&app, 19) && !progression(&app, 20));

        // A plain tile-21 style-1 lock (frameX 36 -> 72) fires no event.
        let mut w = world();
        place_chest(&mut w, 30, 10, 21, 36);
        let mut app = interact_app(w);
        assert!(lock_chest_and_notify(&mut app, 30, 10, true));
        assert_eq!(app.world.tile(30, 10).unwrap().frame_x, 72, "36 + 36");
        assert!(!progression(&app, 19) && !progression(&app, 20));
    }

    /// C0231 — `Chest.cs:473`: the local Chest Lock item path
    /// (`place_thing_lock_chest`) runs `Chest.Lock` itself, so the
    /// Lihzahrd 467/style-12 lock must fire progression event 20 locally and
    /// a refused Plantera gate must fire nothing.
    #[test]
    fn a5_c0231_local_lock_chest_fires_progression_20() {
        let mut w = world();
        w.downed_plant_boss = true;
        place_chest(&mut w, 20, 10, 467, 432); // style 12
        let mut app = interact_app(w);
        app.inventory[0] = slot(5328, 1);
        assert!(place_thing_lock_chest(&mut app, 20, 10));
        assert_eq!(app.world.tile(20, 10).unwrap().frame_x, 468, "432 + 36");
        assert!(progression(&app, 20), "BIG_BOOTY's Lihzahrd lock arm");
        assert!(!progression(&app, 19), "Chest.Lock never credits DUNGEON_HEIST");

        let mut w = world();
        place_chest(&mut w, 20, 10, 467, 432);
        let mut app = interact_app(w);
        app.inventory[0] = slot(5328, 1);
        assert!(!place_thing_lock_chest(&mut app, 20, 10));
        assert_eq!(app.world.tile(20, 10).unwrap().frame_x, 432, "gate refuses");
        assert!(!progression(&app, 19) && !progression(&app, 20));
    }

    /// Whether the `PROGRESSION_EVENT_<id>` condition (the C# condition's
    /// `Name`, `AchievementCondition.Name`) is completed on any row. The
    /// Golden Chest's event closes DUNGEON_HEIST's second condition
    /// (`AchievementInitializer.cs:67-70`) and the Lihzahrd one closes
    /// BIG_BOOTY (`:121-123`).
    fn progression(app: &App, id: u32) -> bool {
        let key = format!("PROGRESSION_EVENT_{id}");
        app.achievements
            .list
            .iter()
            .flat_map(|a| a.conditions.iter())
            .any(|c| c.name == key && c.completed)
    }

    /// DW-2.3 — the key scan covers the C# `inventory[0..=58]` array only
    /// (`Player.cs:33494`): the port's coins (50-53) are searched, the
    /// equipment rows are not, and exactly one key is consumed per click
    /// (`Chest.Unlock` answers false once the chest is unlocked).
    #[test]
    fn dw_2_3_key_search_covers_the_59_array_slots_only() {
        let mut w = world();
        place_chest(&mut w, 60, 10, 21, 72);
        let mut app = interact_app(w);
        // An equipment row (outside 0..58): not searched — the chest stays
        // locked and the key is untouched.
        app.equip.armor[0] = slot(327, 1);
        assert!(open_chest_at(&mut app, 60, 10));
        assert!(
            is_locked(&app.world, 60, 10),
            "the armor row is not scanned"
        );
        assert_eq!(app.equip.armor[0].count, 1);

        // A coin slot (C# array index 50-53): searched.
        app.equip.coins[0] = slot(327, 3);
        assert!(open_chest_at(&mut app, 60, 10));
        assert!(!is_locked(&app.world, 60, 10));
        assert_eq!(app.equip.coins[0].count, 2, "one key consumed");
    }

    /// DW-2.3 — exactly one key per click: the loop keeps scanning after a
    /// success, but the chest is unlocked, so the second matching slot
    /// survives (`Player.cs:33494-33497`'s `Chest.Unlock` continue arm).
    #[test]
    fn dw_2_3_exactly_one_key_is_consumed_per_click() {
        let mut w = world();
        place_chest(&mut w, 20, 40, 21, 72);
        let mut app = interact_app(w);
        app.inventory[0] = slot(327, 1);
        app.inventory[1] = slot(327, 1);
        assert!(open_chest_at(&mut app, 20, 40));
        assert_eq!(app.inventory[0].count, 0, "the first key is consumed");
        assert_eq!(app.inventory[0].kind, 0, "the emptied slot is air");
        assert_eq!(app.inventory[1].count, 1, "the second is not");
    }

    /// C0021 — `Player.cs:33494-33512`: the key scan covers `inventory[0..=58]`
    /// (slot 58 is the `Main.mouseItem` mirror, `Player.cs:5125`), never
    /// `Player.trashItem` (`app.equip.trash`). A key on the cursor unlocks
    /// the chest and decrements in place; a key in the trash slot does not
    /// unlock, is not consumed, and never overwrites the cursor stack.
    #[test]
    fn a5_c0021_cursor_key_unlocks_and_trash_key_does_not() {
        // A key on the cursor (`Main.mouseItem`) opens the locked chest.
        let mut w = world();
        place_chest(&mut w, 60, 40, 21, 72);
        let mut app = interact_app(w);
        app.mouse_item = slot(327, 2);
        app.mouse_favorited = true;
        assert!(open_chest_at(&mut app, 60, 40));
        assert!(!is_locked(&app.world, 60, 40), "the cursor key unlocked it");
        assert_eq!(app.mouse_item.kind, 327);
        assert_eq!(app.mouse_item.count, 1, "one cursor key consumed");
        assert!(app.mouse_favorited, "a surviving stack keeps its favorite");

        // Consuming the LAST cursor key: `inventory[58] = new Item()` cloned
        // back into `Main.mouseItem` (`Player.cs:33503-33510`) leaves the
        // cursor air with `favorited = false`.
        let mut w = world();
        place_chest(&mut w, 60, 40, 21, 72);
        let mut app = interact_app(w);
        app.mouse_item = slot(327, 1);
        app.mouse_favorited = true;
        assert!(open_chest_at(&mut app, 60, 40));
        assert!(!is_locked(&app.world, 60, 40));
        assert_eq!(app.mouse_item, EMPTY_SLOT, "the emptied cursor is air");
        assert!(!app.mouse_favorited, "the aired cursor carries no favorite");

        // A key in the trash slot (`Player.trashItem`) is outside the scan:
        // it does not unlock, is not consumed, and does not touch the cursor.
        let mut w = world();
        place_chest(&mut w, 60, 40, 21, 72);
        let mut app = interact_app(w);
        app.equip.trash = slot(327, 2);
        app.mouse_item = slot(1, 5);
        assert!(open_chest_at(&mut app, 60, 40));
        assert!(is_locked(&app.world, 60, 40), "trash key does not unlock");
        assert_eq!(app.equip.trash, slot(327, 2), "the trash key is untouched");
        assert_eq!(app.mouse_item, slot(1, 5), "the cursor stack is untouched");
    }

    /// DW-2.4 — the key-id derivation at the frame boundaries
    /// (`Player.cs:33460-33491`): 327 default, 329 in 144-178, 1533-1537
    /// in 828-1006 (style = the halved `frameX / 18`), 4714 for tile 467
    /// style 13.
    #[test]
    fn dw_2_4_key_id_derivation_at_frame_boundaries() {
        let mut w = world();
        let cases: [(i32, u16, i16, u16); 13] = [
            (4, 21, 143, 327),
            (6, 21, 144, 329),
            (8, 21, 177, 329),
            (10, 21, 178, 329),
            (12, 21, 179, 327),
            (14, 21, 827, 327),
            (16, 21, 828, 1533),
            (18, 21, 1006, 1537),
            (20, 21, 1007, 327),
            (22, 467, 467, 327),  // style 12
            (24, 467, 468, 4714), // style 13
            (26, 467, 503, 4714), // style 13's last frame
            (28, 467, 504, 327),  // style 14
        ];
        for &(x, kind, frame_x, key) in &cases {
            set_tile(&mut w, x, 90, kind, frame_x);
            assert_eq!(
                locked_key_id(&w, x, 90),
                key,
                "tile {kind} frameX {frame_x} derives key {key}"
            );
        }
    }

    /// DW-2.5 — `Chest.Unlock`/`Chest.Lock`'s frame tables
    /// (`Chest.cs:342-492`): −36/+36 for the plain styles, ∓180 for the
    /// Plantera-gated ones, the 2×2 shifts as a whole, the unsupported
    /// styles refuse, and the gate reads `World.downed_plant_boss`
    /// (tr-core world.rs:390, the live `NPC.downedPlantBoss` player):
    /// [`unlock_chest`]/[`lock_chest`] take that bool from the caller, which
    /// reads the world flag.
    #[test]
    fn dw_2_5_lock_unlock_shift_frames_per_style_with_the_plant_boss_gate() {
        let mut w = world();
        // Unlock: (style, origin frameX, shift, gated). The plain rows run
        // ungated; the gated rows are probed both ways below.
        let unlock_cases = [
            (10, 2i16, 72, 36),
            (20, 4, 144, 36),
            (30, 23, 828, 180),
            (40, 36, 1296, 36),
            (50, 38, 1368, 36),
            (60, 40, 1440, 36),
        ];
        for (x, style, frame_x, shift) in unlock_cases {
            place_chest(&mut w, x, 10, 21, frame_x);
            if style == 23 {
                // The Plantera gate (`Chest.cs:372-375`): refused, frames
                // unchanged.
                assert!(!unlock_chest(&mut w, x, 10, false), "style 23 gates");
                assert_eq!(w.tile(x, 10).unwrap().frame_x, frame_x);
            }
            assert!(unlock_chest(&mut w, x, 10, true), "style {style} unlocks");
            assert_eq!(w.tile(x, 10).unwrap().frame_x, frame_x - shift);
            assert_eq!(
                w.tile(x + 1, 10).unwrap().frame_x,
                frame_x + 18 - shift,
                "the right column shifts too"
            );
            assert!(!is_locked(&w, x, 10));
        }
        // An unsupported style refuses (the `default` arm, `Chest.cs:386-387`).
        place_chest(&mut w, 70, 10, 21, 0);
        assert!(!unlock_chest(&mut w, 70, 10, true));

        // Lock: the mirror table (`Chest.cs:436-476`).
        let lock_cases = [
            (10, 1i16, 36, 36),
            (20, 3, 108, 36),
            (30, 18, 648, 180),
            (40, 35, 1260, 36),
            (50, 37, 1332, 36),
            (60, 39, 1404, 36),
        ];
        for (x, style, frame_x, shift) in lock_cases {
            place_chest(&mut w, x, 40, 21, frame_x);
            if style == 18 {
                assert!(!lock_chest(&mut w, x, 40, false), "style 18 gates");
                assert_eq!(w.tile(x, 40).unwrap().frame_x, frame_x);
            }
            assert!(lock_chest(&mut w, x, 40, true), "style {style} locks");
            assert_eq!(w.tile(x, 40).unwrap().frame_x, frame_x + shift);
            assert!(is_locked(&w, x, 40), "the locked frame decodes locked");
        }
        place_chest(&mut w, 70, 40, 21, 72); // already locked — unsupported
        assert!(!lock_chest(&mut w, 70, 40, true));

        // Tile 467: unlock style 13 → 12, lock style 12 → 13, both gated
        // (`Chest.cs:391-402`/:466-476).
        place_chest(&mut w, 10, 70, 467, 468);
        assert!(!unlock_chest(&mut w, 10, 70, false), "467-13 gates");
        assert!(unlock_chest(&mut w, 10, 70, true));
        assert_eq!(w.tile(10, 70).unwrap().frame_x, 432, "468 - 36");
        assert!(lock_chest(&mut w, 10, 70, true));
        assert_eq!(w.tile(10, 70).unwrap().frame_x, 468, "432 + 36");

        // The round trip restores the frame.
        place_chest(&mut w, 40, 70, 21, 36);
        assert!(lock_chest(&mut w, 40, 70, true));
        assert_eq!(w.tile(40, 70).unwrap().frame_x, 72);
        assert!(unlock_chest(&mut w, 40, 70, true));
        assert_eq!(w.tile(40, 70).unwrap().frame_x, 36);
    }

    /// The origin decode (`Player.cs:33376-33380`): a click on any of the
    /// four cells resolves the same 2×2 origin — here the bottom-right.
    #[test]
    fn a_chest_click_on_any_of_the_four_cells_opens_the_same_chest() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 11, 19));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
        assert_eq!(
            (
                app.player.as_ref().unwrap().chest_x,
                app.player.as_ref().unwrap().chest_y
            ),
            (10, 18),
            "the bottom-right cell"
        );
        // The same chest's origin-cell click closes it (the same index).
        assert!(open_chest_at(&mut app, 10, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
    }

    /// `TileID.Sets.BasicChest` (`ID/TileID.cs:315`) gates the open path: tile
    /// 341 (`LivingDemonFire`, `ID/TileID.cs:1119` — the craft/cull scans'
    /// former wrong second entry, fixed by i46 / W4-a2) is not a
    /// `BasicChest`, and an inactive chest tile never reaches the
    /// interaction chain (`Player.cs:32332-32335`).
    #[test]
    fn non_basic_chest_and_inactive_tiles_are_not_openable() {
        let mut w = world();
        set_tile(&mut w, 10, 10, 341, 0);
        set_tile(&mut w, 20, 10, 21, 0);
        let mut app = interact_app(w);
        assert!(!open_chest_at(&mut app, 10, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        let i = app.world.index(20, 10);
        app.world.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
        assert!(!open_chest_at(&mut app, 20, 10));
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
    }

    /// `Chest.Unlock`/`Chest.Lock` refuse a 2×2 with a missing tile
    /// (`Chest.cs:344-347`/:426-429) — the C# null-tile check maps to the
    /// port's bounds check (`world.tile` is `None` out of bounds, the
    /// phase-1 mapping).
    #[test]
    fn unlock_and_lock_refuse_a_missing_2x2_tile() {
        let mut w = world();
        // The right column of this 2×2 hangs off the world edge.
        set_chest_tile(&mut w, 119, 10, 21, 72, 0);
        set_chest_tile(&mut w, 119, 11, 21, 72, 18);
        assert!(!unlock_chest(&mut w, 119, 10, true));
        assert!(!lock_chest(&mut w, 119, 10, true));
        assert_eq!(w.tile(119, 10).unwrap().frame_x, 72, "unchanged");
    }

    // --- Phase 4: the slot-interaction helpers -------------------------------

    /// DW-4.4 — `ItemSlot.canFavoriteAt` (`UI/ItemSlot.cs:358-361`): only the
    /// inventory contexts 0/1/2/32 can favorite — a chest slot (3) can never
    /// carry the flag, so the cursor-3 favorite arm never fires on it.
    #[test]
    fn dw_4_4_can_favorite_at_excludes_chest_context() {
        assert!(can_favorite_at(0));
        assert!(can_favorite_at(1));
        assert!(can_favorite_at(2));
        assert!(can_favorite_at(32));
        assert!(!can_favorite_at(3), "chest slots cannot be favorited");
        assert!(!can_favorite_at(5));
        assert!(!can_favorite_at(13));
    }

    /// DW-4.4 — `ItemSlot.retainFavoriteOnMoveAt`
    /// (`UI/ItemSlot.cs:362-366`): moving out of a chest (3) clears the
    /// favorite (`MouseItemSwap`, `UI/ItemSlot.cs:1227-1235`). The port
    /// tracks favorites positionally in `App.favorite_slots` (not on
    /// `ItemSlot`): the ctx-4/32 prune is tested in `clicks.rs`
    /// (`the_ctx4_bank_move_clears_the_stale_favorite`), and the ctx-3 chest
    /// swap prunes an emptied inventory cell's stale index in
    /// `clicks.rs:9602-9624` (mirroring `MouseItemSwap`'s both-sides clear).
    #[test]
    fn dw_4_4_retain_favorite_on_move_excludes_chest_context() {
        for ctx in [0, 1, 2, 32, 5] {
            assert!(retain_favorite_on_move_at(ctx), "ctx {ctx} retains");
        }
        assert!(
            !retain_favorite_on_move_at(3),
            "a chest move clears the favorite"
        );
        assert!(!retain_favorite_on_move_at(4));
    }

    /// DW-2.2 — the implicit-air slot helpers (decision #4, ported from the
    /// tuple versions onto `ItemSlot`): reads past the stored length answer
    /// air, writes extend with airs first and normalize half-air values to
    /// air, real items carry the registry name derived at write, and a
    /// removed/missing entry refuses.
    #[test]
    fn test_DW_2_2_implicit_air_normalisation_holds_on_item_slots() {
        let mut chests: Vec<WorldChest> = Vec::new();
        let idx = create_chest(&mut chests, 10, 18);
        assert_eq!(
            chest_slot(&chests, idx, 5),
            Some(EMPTY_SLOT),
            "beyond len is air"
        );
        assert!(set_chest_slot(&mut chests, idx, 35, slot(9, 3)));
        assert_eq!(chests[idx].slots.len(), 36, "extended with airs first");
        assert_eq!(
            chests[idx].slots[34], EMPTY_SLOT,
            "the extension filled air"
        );
        assert_eq!(chest_slot(&chests, idx, 35), Some(slot(9, 3)));
        // The registry name is derived at write — even a nameless write
        // stores the item's name (the plan's `name` from `registry::name`).
        assert!(set_chest_slot(
            &mut chests,
            idx,
            35,
            ItemSlot {
                kind: 9,
                name: "",
                count: 3,
                prefix: 0
            }
        ));
        assert_eq!(chests[idx].slots[35].name, "Wood");
        // Half-air values normalize to air (the `SetDefaults(0)` writes).
        assert!(set_chest_slot(
            &mut chests,
            idx,
            35,
            ItemSlot {
                count: 0,
                ..slot(9, 3)
            }
        ));
        assert_eq!(chest_slot(&chests, idx, 35), Some(EMPTY_SLOT));
        assert!(set_chest_slot(
            &mut chests,
            idx,
            36,
            ItemSlot {
                kind: 0,
                ..slot(9, 3)
            }
        ));
        assert_eq!(chest_slot(&chests, idx, 36), Some(EMPTY_SLOT));
        // The prefix survives a partial drain and dies with the air write —
        // a normalized half-air slot carries nothing.
        assert!(set_chest_slot(&mut chests, idx, 35, prefixed_slot(9, 3, 2)));
        assert_eq!(chest_slot(&chests, idx, 35), Some(prefixed_slot(9, 3, 2)));
        assert!(set_chest_slot(
            &mut chests,
            idx,
            35,
            ItemSlot {
                count: 0,
                ..prefixed_slot(9, 3, 2)
            }
        ));
        assert_eq!(chest_slot(&chests, idx, 35), Some(EMPTY_SLOT));
        assert!(chests[idx].is_empty(), "the writes left pure air");
        // A removed or out-of-range entry refuses both directions.
        remove_chest(&mut chests, idx);
        assert_eq!(chest_slot(&chests, idx, 0), None);
        assert!(!set_chest_slot(&mut chests, idx, 0, slot(9, 1)));
        assert_eq!(chest_slot(&chests, 9, 0), None);
    }

    /// DW-2.1 — the deposit-prefix-loss bug's regression test: depositing a
    /// prefixed item into a world chest and taking it back preserves the
    /// prefix end-to-end (the tuple store dropped it at every move — the
    /// fabricated views wrote `prefix: 0`; the C# moves whole `Item`s).
    #[test]
    fn test_DW_2_1_prefix_survives_a_world_chest_round_trip() {
        let mut app = transfer_app(vec![]);
        // The shift-in deposit (`TryPlacingInChest`): a prefixed stack parks
        // in the first empty chest slot with its prefix.
        app.inventory[3] = prefixed_slot(9, 40, 2);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0),
            Some(prefixed_slot(9, 40, 2)),
            "the deposit kept the prefix"
        );
        assert_eq!(
            app.inventory[3].kind, 0,
            "the inventory slot drained to air"
        );
        // The shift-out take (`GetItem`'s `FillEmptyInventorySlot` —
        // `inventory[i] = returnItem`): the prefix rides back into the
        // inventory.
        quick_transfer_from_slot(&mut app, 0);
        assert!(
            app.inventory
                .iter()
                .any(|s| s.kind == 9 && s.prefix == 2 && s.count == 40),
            "the take-back carried the prefix into the inventory"
        );
        assert!(app.world_chests[0].is_empty(), "the chest drained");
    }

    /// DW-2.1 (dirty) — a partial merge keeps the prefix on the inventory
    /// remainder: the C# mutates `inv[slot]` in place (`Item item =
    /// inv[slot]` is a reference, `ChestUI.cs:1214`), so the un-moved tail
    /// returns with its prefix. The chest must be FULL for a remainder to
    /// survive — the empty-slot pass (`:1262-1287`) reads the implicit airs
    /// as deposit targets too (`item2[j].stack == 0`), so a roomy chest
    /// always absorbs it.
    #[test]
    fn test_DW_2_1_partial_merge_keeps_the_prefix_on_the_remainder() {
        // 39 full stacks + one partial: the merge soaks 9 into it and, with
        // no empty slot left, the inventory remainder keeps its prefix.
        let mut slots = vec![prefixed_slot(9, 9999, 2); 39];
        slots.push(prefixed_slot(9, 9990, 2));
        let mut app = transfer_app(slots);
        app.inventory[3] = prefixed_slot(9, 20, 2);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.world_chests[0].slots.len(), 40, "nothing new deposited");
        assert_eq!(
            app.world_chests[0].slots[39].count, 9999,
            "the merge filled the partial"
        );
        assert_eq!(app.inventory[3].prefix, 2, "the remainder kept its prefix");
        assert_eq!(app.inventory[3].count, 11);
    }

    /// DW-2.1 (dirty, Test Plan) — prefixed + unprefixed same-kind stacks
    /// stay separate: `Item.CanStack` (`Item.cs:42057-42064`) requires the
    /// type AND the prefix, so neither transfer ever blends them.
    #[test]
    fn test_DW_2_1_prefixed_and_unprefixed_same_kind_stacks_stay_separate() {
        // The unprefixed chest stack does not absorb a prefixed deposit —
        // the deposit parks in the first empty slot instead.
        let mut app = transfer_app(vec![slot(9, 10)]);
        app.inventory[3] = prefixed_slot(9, 20, 2);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            app.world_chests[0].slots[0],
            slot(9, 10),
            "no cross-prefix merge"
        );
        assert_eq!(app.world_chests[0].slots[1], prefixed_slot(9, 20, 2));
        assert_eq!(app.inventory[3].kind, 0, "the deposit moved whole");
        // And the reverse: a prefixed chest stack does not absorb an
        // unprefixed deposit.
        let mut app = transfer_app(vec![prefixed_slot(9, 10, 2)]);
        app.inventory[3] = slot(9, 20);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.world_chests[0].slots[0], prefixed_slot(9, 10, 2));
        assert_eq!(app.world_chests[0].slots[1], slot(9, 20));
    }

    /// DW-2.1 (dirty) — `quick_transfer_from_slot`'s merge gate is CanStack
    /// too (`CanItemSlotAcceptPickup`, `Player.cs:39609`): a prefixed chest
    /// stack never soaks into an unprefixed partial inventory stack; a
    /// same-prefix partial does.
    #[test]
    fn test_DW_2_1_quick_transfer_refuses_a_cross_prefix_merge() {
        let mut app = transfer_app(vec![prefixed_slot(9, 100, 2)]);
        app.inventory[5] = slot(9, 10); // unprefixed partial — refuses
        quick_transfer_from_slot(&mut app, 0);
        assert_eq!(
            app.inventory[5].count, 10,
            "the unprefixed partial did not soak the prefixed stack"
        );
        assert!(
            app.inventory
                .iter()
                .any(|s| s.kind == 9 && s.prefix == 2 && s.count == 100),
            "the whole prefixed stack parked on an empty slot"
        );
        assert!(app.world_chests[0].is_empty());
        // Same prefix: the partial soaks the whole stack.
        let mut app = transfer_app(vec![prefixed_slot(9, 100, 2)]);
        app.inventory[5] = prefixed_slot(9, 10, 2);
        quick_transfer_from_slot(&mut app, 0);
        assert_eq!(
            app.inventory[5].count, 110,
            "the same-prefix partial soaked it"
        );
        assert!(app.world_chests[0].is_empty());
    }

    /// A08-0046 — the cursor-8 void-vault shift-take (`ItemSlot.cs:772-784`,
    /// `Player.cs:39764-39773`/`:39951`): a starred bank4 stack scans the empty
    /// slots forward and keeps its star on the destination; an unstarred vault
    /// stack scans backward with no star (and nothing is left on the bank cell).
    #[test]
    fn a08_0046_vault_shift_take_keeps_favorite_and_scans_forward() {
        // Gel (23): max_stack 9999, useStyle 0 (no hotbar-first arm), not ammo.
        let mut app = transfer_app(vec![]);
        for s in app.inventory.iter_mut() {
            *s = EMPTY_SLOT;
        }
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(23, 5);
            p.vault_favorites[0] = true;
        }
        quick_transfer_from_bank(&mut app, 3, 0);
        assert_eq!(app.inventory[0], slot(23, 5), "starred: first forward empty slot");
        assert!(app.favorite_slots.contains(&0), "the star moved with the stack");
        assert!(app.player.as_ref().unwrap().banks[3][0].is_air());
        assert!(
            !app.player.as_ref().unwrap().vault_favorites[0],
            "emptied cell clears its star"
        );

        let mut app = transfer_app(vec![]);
        for s in app.inventory.iter_mut() {
            *s = EMPTY_SLOT;
        }
        app.player.as_mut().unwrap().banks[3][0] = slot(23, 5);
        quick_transfer_from_bank(&mut app, 3, 0);
        assert_eq!(app.inventory[49], slot(23, 5), "unstarred: last empty slot");
        assert!(
            !app.favorite_slots.contains(&49),
            "no star on an unstarred take"
        );
    }

    /// C0737/C0738 — `Player.cs:39877` (`GetItem_FillIntoOccupiedSlot` gates
    /// on the destination's `type > 0 && stack < maxStack`) and `:39943`
    /// (`GetItem_FillEmptyInventorySlot` returns false for `type != 0`): a
    /// zero-count phantom destination (`kind > 0, count == 0`) is a merge
    /// target and never an empty fill; a phantom source still rides
    /// `Player.GetItem` (`ItemSlot.cs:800-812`).
    #[test]
    fn a5_c0737_get_item_treats_zero_count_phantom_as_occupied() {
        // Different-kind source cannot overwrite a phantom destination as an
        // "empty" slot; with every other inventory slot occupied it stays put.
        let mut app = transfer_app(vec![slot(12, 5)]);
        for s in app.inventory.iter_mut() {
            *s = slot(23, 10);
        }
        app.inventory[0] = slot(9, 0);
        quick_transfer_from_slot(&mut app, 0);
        assert_eq!(
            app.inventory[0],
            slot(9, 0),
            "a zero-count phantom is occupied for GetItem_FillEmptyInventorySlot"
        );
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0).unwrap(),
            slot(12, 5),
            "the unmatched source stays in the chest"
        );

        // Phantom source: dropped `src.count == 0` early-out — it merges 0
        // into a matching occupied slot and is consumed (air), not ignored.
        let mut app = transfer_app(vec![slot(9, 0)]);
        for s in app.inventory.iter_mut() {
            *s = EMPTY_SLOT;
        }
        app.inventory[3] = slot(9, 10);
        quick_transfer_from_slot(&mut app, 0);
        assert_eq!(
            app.inventory[3],
            slot(9, 10),
            "the phantom merged 0 into the matching occupied slot"
        );
        assert!(
            chest_slot(&app.world_chests, 0, 0).unwrap().is_air(),
            "GetItem consumed the phantom source"
        );

        // The bank cursor-8 arm shares the helpers: a phantom bank cell also
        // merges 0 and clears instead of being skipped.
        let mut app = transfer_app(vec![]);
        for s in app.inventory.iter_mut() {
            *s = slot(23, 10);
        }
        app.inventory[2] = slot(9, 10);
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(9, 0);
            p.vault_favorites[0] = true;
        }
        quick_transfer_from_bank(&mut app, 3, 0);
        assert_eq!(
            app.inventory[2],
            slot(9, 10),
            "the bank phantom merged 0 into the matching slot"
        );
        assert!(
            app.player.as_ref().unwrap().banks[3][0].is_air(),
            "the bank phantom cell was consumed"
        );
        assert!(
            !app.player.as_ref().unwrap().vault_favorites[0],
            "the consumed cell clears its star"
        );
    }

    /// C0738 — `ChestUI.cs:1217`: the merge pass gates on `stack >= maxStack
    /// || !Item.CanStack` (occupied is `type > 0`), so a zero-count phantom
    /// chest slot is a merge target, and `ChestUI.cs:1201-1281` has no
    /// `stack > 0` source gate: a phantom source merges 0 and `SetDefaults(0)`
    /// clears it.
    #[test]
    fn a5_c0738_try_placing_chest_treats_phantom_as_occupied() {
        // Phantom source merges 0 into the matching chest slot and drains to
        // air (old `item.count == 0` early-out left it in the inventory).
        let mut app = transfer_app(vec![slot(9, 5)]);
        for s in app.inventory.iter_mut() {
            *s = slot(23, 10);
        }
        app.inventory[3] = slot(9, 0);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0).unwrap(),
            slot(9, 5),
            "the destination stack gained 0"
        );
        assert_eq!(
            app.inventory[3], EMPTY_SLOT,
            "the phantom source drained to air like SetDefaults(0)"
        );

        // Phantom chest destination merges a matching stack into the occupied
        // slot (not the empty-slot path), preserving the slot's occupied state.
        let mut app = transfer_app(vec![slot(9, 0)]);
        app.inventory[3] = slot(9, 5);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0).unwrap(),
            slot(9, 5),
            "the phantom destination merged 5"
        );
        assert_eq!(app.inventory[3], EMPTY_SLOT, "the source drained");

        // An incompatible source skips the merge, then `:1259` still lets the
        // stack==0 empty pass overwrite the phantom (C# gates that pass on
        // `stack != 0`, not on type).
        let mut app = transfer_app(vec![slot(9, 0)]);
        app.inventory[3] = slot(12, 5);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0).unwrap(),
            slot(12, 5),
            "the stack!=0 empty pass takes the first phantom slot"
        );
        assert_eq!(app.inventory[3], EMPTY_SLOT, "the source drained");
    }

    /// C0233 — `ChestUI.cs:1269`: `item2[j] = item.Clone()` keeps
    /// `Item.favorited`, so a starred inventory stack shift-deposited into
    /// the open Void Vault (bank4) must carry its star into
    /// `vault_favorites[j]` (the port's parallel star row).
    #[test]
    fn a5_c0233_vault_deposit_keeps_the_favorite_bit() {
        let mut app = transfer_app(vec![]);
        app.player.as_mut().unwrap().chest = -5; // bank4 = Void Vault
        app.inventory[3] = slot(23, 5);
        app.favorite_slots.push(3);
        assert!(!try_placing_from(&mut app, Source::Inv(3), false));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[3][0], slot(23, 5), "the stack landed in bank4[0]");
        assert!(p.vault_favorites[0], "the star followed the Clone into the vault");
        assert_eq!(app.inventory[3], EMPTY_SLOT, "the source drained");
        assert!(
            !app.favorite_slots.contains(&3),
            "SetDefaults(0) cleared the emptied source's star"
        );

        // An unstarred deposit leaves the vault cell unstarred.
        let mut app = transfer_app(vec![]);
        app.player.as_mut().unwrap().chest = -5;
        app.inventory[3] = slot(23, 5);
        assert!(!try_placing_from(&mut app, Source::Inv(3), false));
        assert!(!app.player.as_ref().unwrap().vault_favorites[0]);
    }

    /// DW-2.3 — the plan contract: `bank::loot_all` takes a `WorldChest`
    /// directly (`fn(&mut world_chest.slots, ...)`, no bridge) — the drain,
    /// the coin-row routing and the overflow-stays rule all hold against the
    /// store's `ItemSlot` slots.
    #[test]
    fn test_DW_2_3_loot_all_runs_against_a_world_chest() {
        let mut chest = WorldChest {
            tile: (10, 18),
            slots: vec![
                slot(9, 500),            // the wood stack → the pickup
                slot(71, 50),            // the copper coins → the coin rows
                prefixed_slot(48, 7, 3), // the prefixed item → stays (no room)
            ],
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        };
        let mut inventory: [ItemSlot; INV] = std::array::from_fn(|_| slot(3, 9999));
        inventory[40] = slot(9, 400); // the wood partial soaks the stack
        let mut coins = [slot(71, 10), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = tr_core::UnifiedRandom::new(0);
        crate::bank::loot_all(&mut chest.slots, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        // The wood drained into the partial (the 9999 cap takes all 500).
        assert!(inventory.iter().any(|s| s.kind == 9 && s.count == 900));
        assert_eq!(chest.slots[0], EMPTY_SLOT, "the wood drained");
        // The coins consolidated into the coin rows.
        assert_eq!(coins[0].count, 60);
        assert_eq!(chest.slots[1], EMPTY_SLOT, "the coins drained");
        // The prefixed item: no pickup slot accepts it — the overflow STAYS
        // in the chest with its prefix (`GetItem`'s returned remainder).
        assert_eq!(
            chest.slots[2],
            prefixed_slot(48, 7, 3),
            "the overflow stayed with its prefix"
        );
    }

    /// The plan contract's other half: `deposit_all`/`quick_stack`/`restock`
    /// take `&mut world_chest.slots` directly — no bridge, no tuple adapter
    /// (the `**Produces:**` seam Phase 3's dispatch calls through). The
    /// container is the transfer configuration [`open_chest`] guarantees —
    /// the browsed chest's 40-slot window materialized, exactly the C#'s
    /// `Chest.item[]` (`Chest.cs:107-109`) the free-slot walks scan.
    #[test]
    fn the_other_bank_transfers_take_a_world_chest_directly() {
        let mut chest = WorldChest {
            tile: (10, 18),
            slots: Vec::new(),
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        };
        chest.slots.resize(DEFAULT_MAX_ITEMS as usize, EMPTY_SLOT);
        chest.slots[0] = slot(9, 500);
        let mut inventory: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        inventory[5] = slot(9, 50); // the hotbar partial — restock's demand
        inventory[20] = slot(9, 100);
        inventory[21] = slot(3, 10);
        let fav = |_: usize| false;
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = tr_core::UnifiedRandom::new(0);
        // `quick_stack` merges only the types the chest already holds
        // (wood — the stone and the hotbar row stay put).
        crate::bank::quick_stack(&mut chest.slots, &mut inventory, &mut [EMPTY_SLOT; 4], &fav, &mut audio, &mut rng);
        assert_eq!(chest.slots[0].count, 600, "quick_stack merged the wood");
        assert_eq!(inventory[20].count, 0);
        assert_eq!(inventory[21].count, 10, "the stone is not a target type");
        // `deposit_all` parks the stone on the first free slot
        // (`ChestUI.cs:579-655`'s walk) and leaves the hotbar alone.
        crate::bank::deposit_all(&mut chest.slots, &mut inventory, &fav, &mut audio, &mut rng);
        assert_eq!(chest.slots[1], slot(3, 10), "deposit_all parked the stone");
        assert_eq!(inventory[21].count, 0);
        assert_eq!(inventory[5].count, 50, "the hotbar is not a deposit source");
        // `restock` fills the hotbar partial from the unprefixed chest stack
        // (the prefix-0 supply gate reads the chest's real prefixes now).
        assert!(
            crate::bank::restock(&mut chest.slots, &mut inventory, &mut ammo, &fav, &mut audio, &mut rng),
            "restock filled the partial"
        );
        assert_eq!(inventory[5].count, 650);
        assert_eq!(chest.slots[0].count, 0, "the wood drained");
    }

    /// The transfer window's guarantee: opening a chest materializes its
    /// 40-slot tail (`Chest.cs:107-109`'s shape — the free-slot walks the
    /// `bank.rs` transfers run need it), a fresh open grows the lazy entry
    /// to the C# per-chest shape, and a never-opened entry stays empty.
    #[test]
    fn open_chest_materializes_the_browsed_transfer_window() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, 0);
        assert_eq!(
            app.world_chests[0].slots.len(),
            DEFAULT_MAX_ITEMS as usize,
            "the browsed chest's 40-slot window is materialized"
        );
        assert!(
            app.world_chests[0]
                .slots
                .iter()
                .all(|s| s.kind == 0 && s.count == 0),
            "the materialized tail is air"
        );
        // The store keeps the window after the close (`Chest.item[]` stays
        // materialized in the C# too).
        assert_eq!(toggle_open(&mut app, 10, 18, 0), 11);
        assert_eq!(app.world_chests[0].slots.len(), DEFAULT_MAX_ITEMS as usize);
        // A stocked slot survives the resize.
        app.world_chests[0].slots[5] = slot(9, 4);
        assert_eq!(toggle_open(&mut app, 10, 18, 0), 10, "re-open");
        assert_eq!(app.world_chests[0].slots[5], slot(9, 4));
        // A never-opened entry stays lazy (the memory shape the plan pins).
        create_chest(&mut app.world_chests, 30, 40);
        assert_eq!(
            app.world_chests[1].slots.len(),
            0,
            "no open, no materialization"
        );
    }

    // --- Phase 5: the rename flow ----------------------------------------

    /// DW-5.1 — the submit writes the store name and the second submit with
    /// the unchanged text re-writes nothing (`UI/ChestUI.cs:849-856`'s
    /// write-if-different guard). The submitted text is the keyboard
    /// session's live text (`Main.npcChatText`'s sync,
    /// `GameContent/UI/States/UIVirtualKeyboard.cs:1165-1171`).
    #[test]
    fn dw_5_1_submit_sets_the_store_name() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(open_rename(&mut app), "the editor opens");
        // Type through the live session (the on-screen/physical path).
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            keyboard::write_str(&mut s.state, "Custom");
        }
        assert_eq!(rename_submit(&mut app, "Custom"), 12, "`:838` — sound 12");
        assert_eq!(chest_name(&app, 0), "Custom");
        assert!(!app.chest_editing(), "the editor closed (`:839` + `Close`)");
        // The unchanged-name submit skips the write (`:849-856`) — the
        // entity's field stays the same object.
        assert_eq!(rename_submit(&mut app, "Custom"), 12);
        assert_eq!(
            chest_name(&app, 0),
            "Custom",
            "no rewrite for the same name"
        );
    }

    /// DW-5.1 — the empty-if-default rule (`UI/ChestUI.cs:845-848`): a submit
    /// whose text equals `Main.defaultChestName` stores "" — on an unnamed
    /// chest the equal write is skipped, on a renamed chest it clears.
    #[test]
    fn dw_5_1_submit_the_default_name_writes_empty() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        // The unnamed chest prefills the default; submitting it untouched
        // writes nothing ("" == "" after the default-name rule).
        assert!(open_rename(&mut app));
        assert_eq!(app.chest_default_name, "Chest");
        let default = app.chest_default_name.clone();
        assert_eq!(rename_submit(&mut app, &default), 12);
        assert_eq!(
            chest_name(&app, 0),
            "",
            "the default-name submit on an unnamed chest stores nothing"
        );
        // A renamed chest submitting the default string clears to "".
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            keyboard::write_str(&mut s.state, "Custom");
        }
        rename_submit(&mut app, "Custom");
        assert_eq!(chest_name(&app, 0), "Custom");
        assert!(
            open_rename(&mut app),
            "the editor reopens with the stored name"
        );
        assert_eq!(rename_submit(&mut app, "Chest"), 12);
        assert_eq!(
            chest_name(&app, 0),
            "",
            "the default-name submit cleared the stored name (:845-848)"
        );
    }

    /// DW-5.1 (dirty) — the 20-character cap (`Chest.cs:64`'s
    /// `MaxNameLength` = the ctx-2 ctor's `maxLength`,
    /// `GameContent/UI/States/UIVirtualKeyboard.cs:186`) lives in the
    /// keyboard session: the 21st+ characters never land and the submit
    /// stores exactly the capped 20.
    #[test]
    fn dw_5_1_twenty_char_cap_caps_the_session_text() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(open_rename(&mut app));
        let long_name = "0123456789ABCDEFGHIJKLM";
        let session_text;
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear(); // the user cleared the prefill before typing
            keyboard::write_str(&mut s.state, long_name);
            assert_eq!(s.state.text.len(), 20, "`SetTextMaxLength(20)` caps");
            session_text = s.state.text.clone();
        } else {
            unreachable!("the rename keyboard is live");
        }
        rename_submit(&mut app, &session_text);
        assert_eq!(chest_name(&app, 0), &long_name[..20]);
    }

    /// DW-5.2 — the cancel closes the editor without writing and plays 12
    /// (`UI/ChestUI.cs:859-865`).
    #[test]
    fn dw_5_2_cancel_closes_editing_without_writing_sound_12() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            keyboard::write_str(&mut s.state, "Old");
        }
        assert_eq!(rename_submit(&mut app, "Old"), 12);
        // Re-open (prefills "Old"), edit, cancel.
        assert!(open_rename(&mut app));
        assert_eq!(app.chest_edit_text(), "Old", "the prefill read the store");
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            keyboard::write_str(&mut s.state, "New");
        }
        assert_eq!(rename_cancel(&mut app), 12, "`:861` — sound 12");
        assert!(!app.chest_editing(), "the editor closed");
        assert_eq!(chest_name(&app, 0), "Old", "the cancel never wrote");
    }

    /// DW-5.3 — the ctx-2 keyboard prefills from the chest: the stored name,
    /// or the tile default for an unnamed one, with the `UI/IngameFancyUI.cs:
    /// 100-124` request shape (`UI.EnterNewName`, `allowEmpty: false`,
    /// `maxLength: 20`, context 2).
    #[test]
    fn dw_5_3_keyboard_context_2_prefills_from_the_chest() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        // The unnamed chest prefills the tile default.
        assert!(open_rename(&mut app));
        {
            let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_ref() else {
                panic!("the rename keyboard is live");
            };
            assert_eq!(s.request.label, crate::ui::keyboard::enter_new_name());
            assert_eq!(s.request.initial, "Chest", "the tile default prefills");
            assert_eq!(s.state.text, "Chest");
            assert_eq!(s.request.allow_empty, false, "the ctor default (:186-194)");
            assert_eq!(
                s.request.max_length, 20,
                "the ctor default == MaxNameLength"
            );
            assert_eq!(s.request.context, Context::Chest);
            assert_eq!(s.tail, KeyboardTail::ChestRename);
            assert!(s.back.is_none(), "the chest tail returns to gameplay");
        }
        assert!(app.menu.is_none(), "the single-mode invariant holds");
        rename_cancel(&mut app);
        // A stored name prefills over the default.
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            keyboard::write_str(&mut s.state, "Custom");
        }
        rename_submit(&mut app, "Custom");
        assert!(open_rename(&mut app));
        let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_ref() else {
            panic!("the rename keyboard is live");
        };
        assert_eq!(s.state.text, "Custom", "the stored name prefills");
    }

    /// DW-5.3 — Enter routes to the submit tail (the name lands, the
    /// keyboard closes into gameplay) and Escape to the cancel tail (no
    /// write), through the real App routes (`keyboard_enter`/
    /// `keyboard_cancel` — the front-screen key path, flow.rs).
    #[test]
    fn dw_5_3_enter_and_escape_route_to_submit_and_cancel() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            keyboard::write_str(&mut s.state, "Named");
        }
        // Enter (`Main.inputTextEnter`'s chest arm, `UIVirtualKeyboard.cs:
        // 834-839` → `RenameChestSubmit`): the chest text is always valid
        // (`TextIsValidForSubmit`'s `_editingChest` gate).
        app.keyboard_enter();
        assert!(!app.chest_editing(), "Enter closed the editor");
        assert_eq!(app.front, None, "back into gameplay");
        assert_eq!(chest_name(&app, 0), "Named");
        // Escape (`Main.inputTextEscape` → `TryEscapingMenu` → `Cancel()`,
        // `:848`/:881-900 → `RenameChestCancel`).
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            keyboard::write_str(&mut s.state, "Other");
        }
        app.keyboard_cancel();
        assert!(!app.chest_editing(), "Escape closed the editor");
        assert_eq!(app.front, None);
        assert_eq!(chest_name(&app, 0), "Named", "Escape never writes");
    }

    /// DW-5.4 — the rename click no-ops without an open chest: `open_rename`
    /// refuses (`false`, no session — the C# would index `Main.chest[-1]`,
    /// unreachable because the button only draws with a chest), and the
    /// click on the button's anchor consumes nothing.
    #[test]
    fn dw_5_4_rename_click_no_ops_without_an_open_chest() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert!(!open_rename(&mut app), "chest < 0 refuses");
        assert!(app.front.is_none(), "no keyboard opened");
        assert_eq!(chest_name(&app, 0), "", "nothing stored");
        // The dirty click: the button's anchor with no chest open.
        app.inventory_open = true;
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new(510.0, 428.0); // the ID-5 row
        assert!(!app.handle_chest_clicks(), "the click falls through");
        assert!(app.front.is_none());
        assert!(
            app.ui_left_press,
            "the press rides on to the crafting/inventory handlers"
        );
    }

    /// `UI/ChestUI.cs:823-834` — `ChestUI.RenameChest`'s dispatch:
    /// not editing → the keyboard opens; editing → the live text submits.
    #[test]
    fn rename_button_click_opens_or_submits() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        // Not editing: the keyboard opens (`:826-833`).
        rename_button_click(&mut app);
        assert!(app.chest_editing(), "the keyboard opened");
        // Editing: the live text submits (`:831-832` → `RenameChestSubmit`).
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            keyboard::write_str(&mut s.state, "Clicked");
        }
        rename_button_click(&mut app);
        assert!(!app.chest_editing());
        assert_eq!(chest_name(&app, 0), "Clicked");
    }

    /// `Player.cs:33405-33415` — a chest-tile click while the editor is live
    /// flushes it (sound 12, editor closed, nothing written) before the open
    /// toggle runs.
    #[test]
    fn the_open_path_flushes_a_live_rename_editor() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        place_chest(&mut w, 30, 40, 21, 0);
        let mut app = interact_app(w);
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(open_rename(&mut app));
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            keyboard::write_str(&mut s.state, "Flushed");
        }
        // The same chest's tile click: the flush, then the open toggle
        // closes the chest (sound 12 flush → 11 close).
        assert!(open_chest_at(&mut app, 10, 18));
        assert!(!app.chest_editing(), "the flush cleared the editor");
        assert!(app.front.is_none());
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the toggle-close followed the flush"
        );
        assert_eq!(
            chest_name(&app, 0),
            "",
            "the flush never writes (`npcChatText = \"\"`)"
        );
    }

    // --- Phase 3: the `.wld` persistence (M6-SAVE-1) -------------------------

    use tr_core::wld::sections::{WldChest, WldChestSlot};

    fn wld_slot(kind: i32, stack: i16, prefix: u8) -> WldChestSlot {
        WldChestSlot {
            stack,
            kind,
            prefix,
        }
    }

    /// A wire record in the C# array shape: exactly `max` slot records.
    fn wld_chest(x: i32, y: i32, name: &str, max: usize, slots: Vec<WldChestSlot>) -> WldChest {
        let mut padded = slots;
        padded.resize(max, WldChestSlot::default());
        WldChest {
            x,
            y,
            name: name.into(),
            max_items: max as i32,
            slots: padded,
        }
    }

    /// A dresser anchor tile: kind 88 at a `frameX % 54 == 0` / `frameY % 36 == 0`
    /// corner (`WorldFile.cs:3305-3318`).
    fn set_dresser(w: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i].kind = 88;
        w.tiles[i].frame_x = frame_x;
        w.tiles[i].frame_y = frame_y;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
    }

    /// DW-3.1 — the entity/file seam: `from_wld(records)` then
    /// `to_wld(entities)` round-trips the wire list (the byte-level codec
    /// tests pin from the other side); the only load-time rewrite is
    /// `Item.Prefix`'s rejection/re-roll of a stored no-op prefix (below).
    #[test]
    fn test_DW_3_1_from_wld_to_wld_round_trips_the_entity_store() {
        let records = vec![
            wld_chest(10, 18, "", 4, vec![wld_slot(9, 6, 0)]),
            wld_chest(30, 40, "Vault", 3, vec![wld_slot(24, 4, 3)]),
            wld_chest(50, 60, "", 40, vec![wld_slot(8, 1, 0)]),
        ];
        let chests = from_wld(&records);
        assert_eq!(chests.len(), 3);
        // The entity's own fields: the name and the per-chest max come from
        // the file (`LoadChests:2765-2774`).
        assert_eq!(chests[1].name, "Vault");
        assert_eq!(chests[1].max_items, 3);
        // `slots.len()` is the max — the materialized `Chest.item[]`.
        assert_eq!(chests[0].slots.len(), 4);
        assert_eq!(chests[0].slots[0], slot(9, 6));
        assert_eq!(chests[0].slots[1], EMPTY_SLOT);
        assert_eq!(chests[2].slots.len(), 40);
        // `LoadChests:2795` runs `Item.Prefix(3)`: Keen (3) is a stat no-op
        // on the Wooden Sword (24) (`Item.cs:1058`), so it is rejected and
        // re-rolled on the load stream (`from_wld`'s seed-0 `Main.rand`):
        // Next(4) = 2, RollAPrefix -> rollable[32] = 48.
        assert_eq!(chests[1].slots[0], prefixed_slot(24, 4, 48));
        assert_eq!(
            to_wld(&chests),
            vec![
                wld_chest(10, 18, "", 4, vec![wld_slot(9, 6, 0)]),
                wld_chest(30, 40, "Vault", 3, vec![wld_slot(24, 4, 48)]),
                wld_chest(50, 60, "", 40, vec![wld_slot(8, 1, 0)]),
            ],
            "entities re-encode byte-equal"
        );
    }

    /// DW-3.2 — the duplicate-`(x, y)` removal (`LoadChests:2815-2830`): the
    /// walk goes ascending and keeps the FIRST record at a position, so the
    /// earliest chest survives and every later one is tombstoned in place
    /// (index-stable — a held `Player.chest` still points at it).
    #[test]
    fn test_DW_3_2_duplicate_positions_drop_ascending() {
        let records = vec![
            wld_chest(10, 18, "First", 2, vec![wld_slot(9, 1, 0)]),
            wld_chest(30, 40, "", 2, vec![]),
            wld_chest(10, 18, "Second", 2, vec![wld_slot(9, 2, 0)]),
            wld_chest(30, 40, "", 2, vec![]),
            wld_chest(50, 60, "", 2, vec![wld_slot(9, 3, 0)]),
        ];
        let chests = from_wld(&records);
        assert_eq!(chests.len(), 5, "the C# array keeps its slots");
        assert_eq!(chests[0].name, "First", "the first record survives");
        assert_eq!(chests[1].name, "", "the first of the (30,40) pair survives");
        assert_eq!(
            chests[2].tile, REMOVED_TILE,
            "the later duplicate is removed"
        );
        assert_eq!(chests[3].tile, REMOVED_TILE);
        assert_eq!(chests[4].tile, (50, 60));
        // A removed slot reads as absent (`Chest.RemoveChest:128-136`).
        assert_eq!(chest_slots(&chests, 2), None);
        // c0541 — the survivor is still a live `Main.chest[]` slot...
        assert_eq!(chest_slots(&chests, 0).map(|s| s.len()), Some(2));
        // ...but `Chest.RemoveChest(l)` (`Chest.cs:128-136`) removed the
        // `_chestsByCoords` key `Chest.Assign` (`:108-112`) attached to it, so
        // `Chest.FindChest` (`:509-516`) misses the duplicated coords; the
        // unique coords still resolve.
        assert_eq!(find_chest(&chests, 10, 18), None);
        assert_eq!(find_chest(&chests, 30, 40), None);
        assert_eq!(find_chest(&chests, 50, 60), Some(4));
        // The store still round-trips only the survivors.
        assert_eq!(to_wld(&chests).len(), 3);
    }

    /// c0541 — `LoadChests:2815-2830` + `Chest.RemoveChest:128-136`: the
    /// duplicate removal deletes the `_chestsByCoords` entry keyed by the
    /// duplicated coords (the SURVIVOR's `Assign` entry), so `FindChest` misses
    /// the survivor while `Main.chest` keeps it. `Chest.FindEmptyChest:522-541`
    /// still scans the array (the coords stay blocked), and `SaveChests` still
    /// writes the survivor; a fresh load rebuilds the dictionary.
    #[test]
    fn c0541_duplicate_removal_drops_the_survivor_from_the_coords_index() {
        let records = vec![
            wld_chest(10, 18, "First", 2, vec![wld_slot(9, 1, 0)]),
            wld_chest(10, 18, "Second", 2, vec![wld_slot(9, 2, 0)]),
        ];
        let chests = from_wld(&records);
        assert_eq!(chests.len(), 2);
        assert_eq!(chests[0].name, "First");
        assert!(
            chests[0].unfindable,
            "the survivor's dictionary key was deleted"
        );
        assert_eq!(chests[1].tile, REMOVED_TILE);
        assert_eq!(find_chest(&chests, 10, 18), None);
        assert_eq!(find_empty_chest(&chests, 10, 18), None, "FindEmptyChest scans Main.chest");
        assert_eq!(
            to_wld(&chests),
            vec![wld_chest(10, 18, "First", 2, vec![wld_slot(9, 1, 0)])],
            "Main.chest[0] is non-null: SaveChests writes it"
        );
        let reloaded = from_wld(&to_wld(&chests));
        assert_eq!(
            find_chest(&reloaded, 10, 18),
            Some(0),
            "the re-saved single record re-assigns the dictionary entry"
        );
    }

    /// A09-0250 — the pre-release-88 loader (`WorldFile.cs:3890-3930`) calls
    /// `Chest.CreateWorldChest(l, x, y)` for every record (no
    /// `LoadChests:2815-2830` duplicate pass): both chests at one `(x, y)` stay
    /// in `Main.chest`, and the later `Chest.Assign` (`Chest.cs:108-112`)
    /// leaves `FindChest` pointing at the LAST chest.
    #[test]
    fn a09_0250_old_wld_duplicate_chests_resolve_to_last() {
        let records = vec![
            wld_chest(10, 18, "First", 2, vec![wld_slot(9, 1, 0)]),
            wld_chest(10, 18, "Second", 2, vec![wld_slot(9, 2, 0)]),
            wld_chest(10, 18, "Third", 2, vec![wld_slot(9, 3, 0)]),
            wld_chest(50, 60, "", 2, vec![wld_slot(9, 4, 0)]),
        ];
        let mut rng = tr_core::UnifiedRandom::new(0);
        let chests = from_wld_v1_with_rng(&records, &mut rng);
        assert_eq!(chests.len(), 4, "no duplicate chest is removed or tombstoned");
        assert_eq!(chests[0].name, "First");
        assert_eq!(chests[2].name, "Third");
        assert_eq!(
            find_chest(&chests, 10, 18),
            Some(2),
            "Chest.Assign leaves _chestsByCoords[(10,18)] on the last chest"
        );
        assert_eq!(find_chest(&chests, 50, 60), Some(3));
        assert!(
            chests[0].unfindable && chests[1].unfindable && !chests[2].unfindable,
            "only the earlier same-tile copies lose their own tile lookup"
        );
        // `Chest.RemoveChest` deletes the shared coords key (`Chest.cs:128-136`):
        // after removing either an earlier copy or the last chest the lookup misses.
        let mut after_first = chests.clone();
        remove_chest(&mut after_first, 0);
        assert_eq!(find_chest(&after_first, 10, 18), None);
        let mut after_last = chests.clone();
        remove_chest(&mut after_last, 2);
        assert_eq!(find_chest(&after_last, 10, 18), None);
        // Every record stays live and is saved (`SaveChests` writes Main.chest).
        assert_eq!(to_wld(&chests).len(), 4);
    }

    /// DW-3.2 — `Chest.FixLoadedData:3698-3705` → `Item.FixAgainstExploit:41680-41695`
    /// in the C# order: banned -> air (the stack/prefix arms are skipped),
    /// stack clamp to `maxStack`, unrollable prefix reset. One item per rule,
    /// plus the all-three hostile item whose outcome proves the order.
    #[test]
    fn test_DW_3_2_fix_loaded_data_runs_banned_then_stack_then_prefix() {
        let records = vec![wld_chest(
            10,
            18,
            "",
            4,
            vec![
                wld_slot(58, 99, 7),   // banned (ID/ItemID.cs:70) + oversized + prefixed
                wld_slot(71, 999, 0),  // copper coins past their maxStack (100)
                wld_slot(9, 5, 1),      // wood carries no rollable prefix
                wld_slot(24, 4, 3),     // Keen (3) is a no-op on the Wooden Sword: re-rolled (`Item.Prefix`)
            ],
        )];
        let chests = from_wld(&records);
        let slots = &chests[0].slots;
        assert_eq!(slots[0], EMPTY_SLOT, "banned wins — the item is air");
        assert_eq!(
            slots[1].count,
            registry::max_stack(71),
            "the stack clamps to maxStack (999 -> 100)"
        );
        assert_eq!(slots[2].prefix, 0, "an unrollable prefix resets");
        assert_eq!(slots[2].count, 5, "the prefix reset keeps the stack");
        assert_eq!(
            slots[3],
            prefixed_slot(24, 4, 48),
            "Keen (3) is a stat no-op on item 24: Item.Prefix rejects it and re-rolls to 48 (seed-0 stream)"
        );
    }

    /// A09-0251 — `LoadWorld_Version1_Old_BeforeRelease88` (`WorldFile.cs:3890-
    /// 3930`) reads the pre-88 chests raw: no `FixAgainstExploit` (banned item
    /// kept, over-stack kept), no `LoadChests` duplicate removal and no
    /// pre-115 dresser pass; only `Item.Prefix(byte)` still re-rolls on the
    /// load stream (`:3926`).
    #[test]
    fn a09_0251_from_wld_v1_keeps_raw_stack_banned_and_duplicates() {
        let records = vec![
            wld_chest(
                10,
                18,
                "",
                4,
                vec![
                    wld_slot(58, 99, 0), // banned in inventory — kept raw (count 99)
                    wld_slot(71, 999, 0), // over maxStack 100 — kept raw
                    wld_slot(24, 4, 3),  // Keen no-op on Wooden Sword — still re-rolled
                ],
            ),
            wld_chest(10, 18, "Dup", 1, vec![wld_slot(9, 1, 0)]),
        ];
        let chests = from_wld_v1_with_rng(&records, &mut tr_core::UnifiedRandom::new(0));
        assert_eq!(chests.len(), 2);
        assert_eq!(
            chests[0].slots[0],
            ItemSlot {
                kind: 58,
                name: registry::name(58),
                count: 99,
                prefix: 0,
            },
            "banned item is not turned to air on the old loader"
        );
        assert_eq!(chests[0].slots[1].count, 999, "over-stack is not clamped");
        assert_eq!(
            chests[0].slots[2],
            prefixed_slot(24, 4, 48),
            "Item.Prefix still re-rolls a rejected prefix"
        );
        assert_eq!(chests[1].tile, (10, 18), "duplicate kept, not tombstoned");
        assert_eq!(chests[0].tile, (10, 18), "the first record stays live too");
        assert!(
            !chests[1].slots.is_empty(),
            "no LoadChests duplicate removal on the old loader"
        );
    }

    /// DW-3.2 / a20-104 — `SetDefaults`'s type-range fold (`Item.cs:40861-
    /// 40864`: `if (type >= ItemID.Count) type = 0;` then `:40875-40878`
    /// `if (type == 0) stack = 0;`), followed by `LoadChests:2793-2795`'s
    /// `item.stack = num6` AFTER `netDefaults`. The slot is type 0 (air by
    /// `Item.IsAir`) but KEEPS the loaded stack and `SaveChests:1693-1698`
    /// writes `(stack, type 0, prefix)` — not the bare `i16 0`.
    #[test]
    fn test_DW_3_2_an_out_of_range_item_drops_to_air() {
        let records = vec![wld_chest(10, 18, "", 2, vec![wld_slot(999_999, 5, 0)])];
        let chests = from_wld(&records);
        let s = chests[0].slots[0];
        assert_eq!(s.kind, 0, "`type >= ItemID.Count` folds to 0");
        assert_eq!(s.count, 5, "`item.stack = num6` lands after the fold");
        assert_eq!(s.prefix, 0, "`Item.Prefix` refuses on type 0");
        assert!(s.is_air(), "type 0 is air (`Item.IsAir`)");
        // The re-save keeps the positive stack + (type 0, prefix) pair.
        assert_eq!(
            to_wld(&chests),
            vec![wld_chest(10, 18, "", 2, vec![wld_slot(0, 5, 0)])],
            "SaveChests writes stack + type 0 + prefix (`:1693-1698`)"
        );
    }

    /// A10-0010 — `LoadChests:2793`'s `item.netDefaults(type)` runs the
    /// `SetDefaults` epilogue (`Item.cs:41112-41115`), which `TurnToAir()`s
    /// `ItemID.Sets.Deprecated` ids; the stack written after it stays (type 0,
    /// prefix 0). Same fold for the old-rack `SetDefaults(type)`
    /// (`TEWeaponsRack.cs:149`) and the TE `ReadExtraData` load triple.
    #[test]
    fn a10_0010_deprecated_items_fold_to_air_on_chest_and_te_loads() {
        // .wld chest: deprecated Vortex Chainsaw 2773 -> air 0, stack kept.
        let records = vec![wld_chest(
            10,
            18,
            "",
            3,
            vec![wld_slot(2773, 5, 7), wld_slot(24, 2, 0), wld_slot(6171, 1, 0)],
        )];
        let chests = from_wld(&records);
        let s = chests[0].slots[0];
        assert_eq!((s.kind, s.count, s.prefix), (0, 5, 0), "deprecated 2773 -> air");
        assert!(s.is_air());
        assert_eq!(chests[0].slots[1], slot(24, 2), "live item untouched");
        assert_eq!(
            (chests[0].slots[2].kind, chests[0].slots[2].count),
            (0, 1),
            "deprecated Bejeweled Staff 6171 -> air"
        );
        assert_eq!(
            to_wld(&chests),
            vec![wld_chest(
                10,
                18,
                "",
                3,
                vec![wld_slot(0, 5, 0), wld_slot(24, 2, 0), wld_slot(0, 1, 0)]
            )],
            "re-save writes type 0 with the loaded stack"
        );

        // Old weapon rack (`ConvertOldTileEntities` -> TEWeaponsRack.TryPlacing):
        // deprecated 2773 -> type 0 stack 1; live 24 stays a weapon-rack item.
        let mut w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        apply_old_rack_items(&mut w, &[(10, 18, 2773, 0), (12, 18, 24, 0)], &mut rng);
        assert_eq!(
            w.tile_entities.get_at(10, 18).map(|e| e.data.clone()),
            Some(TeData::Item(Some(TeItem { kind: 0, prefix: 0, stack: 1 }))),
            "old rack deprecated id folds to air 0 (`TEWeaponsRack.cs:149`)"
        );
        assert_eq!(
            w.tile_entities.get_at(12, 18).map(|e| e.data.clone()),
            Some(TeData::Item(Some(TeItem { kind: 24, prefix: 0, stack: 1 }))),
            "old rack live item stays"
        );

        // TE ReadExtraData-style triple: type 0, prefix 0, stack kept.
        let mut te = Some(TeItem { kind: 4010, prefix: 12, stack: 3 });
        fix_against_exploit_te(&mut te);
        assert_eq!(te, Some(TeItem { kind: 0, prefix: 0, stack: 3 }));
    }

    /// A09-0174 — `TEItemFrame.ReadExtraData` reads the stack as a signed
    /// `short` (`TEItemFrame.cs:52`) into `int Item.stack`, so `-1` stays `-1`
    /// and `FixAgainstExploit`'s `stack > maxStack` arm (`Item.cs:41687-41690`)
    /// leaves it untouched: the item stays air (`Item.IsAir`, `Item.cs:379-389`)
    /// and re-saves as `(short)-1` instead of clamping to `maxStack`.
    #[test]
    fn a09_0174_negative_te_stack_stays_air_through_fix_against_exploit() {
        let mut te = Some(TeItem { kind: 71, prefix: 0, stack: u16::MAX }); // (short)-1
        fix_against_exploit_te(&mut te);
        assert_eq!(
            te,
            Some(TeItem { kind: 71, prefix: 0, stack: u16::MAX }),
            "`-1 > maxStack(71)=100` is false, the negative stack is kept"
        );
        assert!(te.unwrap().is_air(), "stack -1 is air");
        let mut w = tr_core::binio::Writer::new();
        te.unwrap().write(&mut w);
        let bytes = w.into_inner();
        assert_eq!(&bytes[3..5], &[0xFF, 0xFF], "WriteExtraData writes (short)-1");

        // A positive over-stack still clamps to maxStack (Copper Coin 71 -> 100).
        let mut over = Some(TeItem { kind: 71, prefix: 0, stack: 999 });
        fix_against_exploit_te(&mut over);
        assert_eq!(over, Some(TeItem { kind: 71, prefix: 0, stack: 100 }));
    }

    /// A10-0029 — `LoadChests`'s `item.netDefaults(type)` (`WorldFile.cs:3916`)
    /// and the old-rack `SetDefaults(type)` (`TEWeaponsRack.cs:149`) run the
    /// `SetDefaults` redirects: 226 → 227 (`Item.cs:3747-3749`) and
    /// 1803-1807 → 1533-1537 (`:41107-41110`).
    #[test]
    fn a10_0029_chest_and_old_rack_loads_canonicalize_redirects() {
        let records = vec![wld_chest(
            10,
            18,
            "",
            4,
            vec![wld_slot(226, 5, 0), wld_slot(1803, 1, 0), wld_slot(1807, 1, 0)],
        )];
        let chests = from_wld(&records);
        let slots = &chests[0].slots;
        assert_eq!((slots[0].kind, slots[0].count), (227, 5), "226 -> 227, stack kept");
        assert_eq!(slots[0].name, registry::name(227));
        assert_eq!(slots[1].kind, 1533, "1803 -> 1533");
        assert_eq!(slots[2].kind, 1537, "1807 -> 1537");

        // Old weapon rack (`ConvertOldTileEntities` -> TEWeaponsRack.TryPlacing):
        let mut w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        apply_old_rack_items(&mut w, &[(10, 18, 1803, 0), (12, 18, 226, 0)], &mut rng);
        assert_eq!(
            w.tile_entities.get_at(10, 18).map(|e| e.data.clone()),
            Some(TeData::Item(Some(TeItem { kind: 1533, prefix: 0, stack: 1 }))),
            "old rack 1803 -> 1533"
        );
        assert_eq!(
            w.tile_entities.get_at(12, 18).map(|e| e.data.clone()),
            Some(TeData::Item(Some(TeItem { kind: 227, prefix: 0, stack: 1 }))),
            "old rack 226 -> 227"
        );
    }

    /// DW-3.2 — the legacy negative-stack record (`LoadChests:2797-2801`):
    /// the type and prefix are read and the stack becomes 1, which the
    /// app-side store keeps as a one-count item. A pre-294 stream, where the
    /// shape is the legacy one.
    #[test]
    fn test_DW_3_2_a_legacy_negative_stack_becomes_a_one_count_item() {
        // The section bytes: one chest, a shared slot count of 1, one record
        // whose stack is negative — the `i16 -5` + `(type, prefix)` shape.
        let mut b = tr_core::binio::Writer::new();
        b.i16(1); // chest count
        b.i16(1); // the shared slot count (`LoadChests:2758-2761`)
        b.i32(10);
        b.i32(18);
        b.cs_string("");
        b.i16(-5);
        b.i32(24); // Wooden Sword — a prefixable kind
        b.u8(3);
        let bytes = b.into_inner();
        let mut r = tr_core::binio::Reader::new(&bytes);
        let records =
            tr_core::wld::sections::chests::read(&mut r, 293).expect("the legacy record reads");
        assert_eq!(records[0].slots[0].stack, 1, "`item.stack = 1`");
        // `item.Prefix(3)` on the Wooden Sword (24) rejects the no-op Keen
        // and re-rolls on the seed-0 load stream -> 48.
        assert_eq!(from_wld(&records)[0].slots[0], prefixed_slot(24, 1, 48));
    }

    /// DW-3.3 — the save pre-pass (`SaveChests:1635-1668`): a chest whose four
    /// anchor cells are not all active `tileContainer` tiles is destroyed, and
    /// `to_wld` then drops it — the write-time mutation is observable in the
    /// file. One probe cell per way an anchor dies.
    #[test]
    fn test_DW_3_3_the_pre_pass_destroys_chests_with_dead_anchors() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0); // a live 2x2 anchor
        // An active, non-`tileContainer` 2x2 (stone, kind 1) under the second
        // chest, so its anchor dies through `!Main.tileContainer[tile.type]`
        // alone (`:1653`) rather than through the inert-air arm.
        for dx in 0..2 {
            for dy in 0..2 {
                set_tile(&mut w, 30 + dx, 40 + dy, 1, 0);
            }
        }
        let mut chests = vec![
            chest_at(10, 18, "Kept"),
            chest_at(30, 40, "NotAContainer"),
            chest_at(50, 60, "GoneTile"),
            chest_at(2000, 2000, "OutOfBounds"),
            chest_at(70, 70, "OneBadCorner"),
        ];
        // Only the non-anchor cell (71, 71) is retyped: the per-cell
        // `Main.tileContainer` check (`WorldFile.cs:1643-1659`) kills it.
        place_chest(&mut w, 70, 70, 21, 0);
        set_tile(&mut w, 71, 71, 1, 0);
        destroy_invalid_anchors(&mut chests, &w);
        assert_eq!(chests[0].tile, (10, 18), "a live anchor survives");
        assert_eq!(chests[1].tile, REMOVED_TILE, "a non-container anchor dies");
        assert_eq!(chests[2].tile, REMOVED_TILE, "a missing anchor dies");
        assert_eq!(
            chests[3].tile, REMOVED_TILE,
            "an anchor past the world bounds dies"
        );
        assert_eq!(
            chests[4].tile, REMOVED_TILE,
            "one non-container corner cell kills the chest"
        );
        let written = to_wld(&chests);
        assert_eq!(written.len(), 1, "the destroyed chests are dropped on save");
        assert_eq!(written[0].name, "Kept");
    }

    /// The `chest_app` fixture's chest shape with a name.
    fn chest_at(x: i32, y: i32, name: &str) -> WorldChest {
        WorldChest {
            tile: (x, y),
            slots: Vec::new(),
            name: name.into(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }
    }

    /// The port's implicit-air encoding meets the file's `maxItems` records:
    /// a chest whose stored slots stop early still writes (and reads back)
    /// every air the C# `for l < maxItems` loop emits.
    #[test]
    fn test_DW_3_3_implicit_trailing_airs_are_materialized_on_both_sides() {
        let mut chests = vec![chest_at(10, 18, "")];
        chests[0].slots.push(slot(9, 6));
        let written = to_wld(&chests);
        assert_eq!(written[0].slots.len(), 40, "40 air records pad the file");
        assert_eq!(written[0].slots[1].stack, 0);
        let back = from_wld(&written);
        assert_eq!(back[0].slots.len(), 40);
        assert_eq!(back[0].slots[0], slot(9, 6));
        assert_eq!(back[0].slots[39], EMPTY_SLOT);
    }

    /// DW-3.4 — the `< 115` stream (`LoadChests:2835-2838`): the dresser fix-up
    /// scans the tiles and creates a chest per anchor through
    /// `Chest.CreateChest` — refusing a taken anchor and a full store with the
    /// C# `-1`.
    #[test]
    fn test_DW_3_4_dresser_anchors_create_chests_below_115() {
        let mut w = world();
        set_dresser(&mut w, 10, 18, 0, 0); // an anchor: 0 % 54 == 0, 0 % 36 == 0
        set_dresser(&mut w, 30, 40, 54, 36); // the next anchor frame
        set_dresser(&mut w, 50, 60, 18, 0); // not a corner — no chest
        set_dresser(&mut w, 70, 80, 0, 0); // an anchor that already owns a chest
        let records = vec![wld_chest(70, 80, "Taken", 2, vec![])];
        let mut chests = from_wld(&records);
        fix_dresser_chests(&mut chests, &w);
        let mut anchors: Vec<(i32, i32)> = chests
            .iter()
            .filter(|c| !is_removed(c))
            .map(|c| c.tile)
            .collect();
        anchors.sort_unstable();
        assert_eq!(
            anchors,
            vec![(10, 18), (30, 40), (70, 80)],
            "both free anchors get a chest; the taken one is refused"
        );
        let made = find_chest(&chests, 10, 18).expect("the dresser chest exists");
        assert_eq!(
            chest_name_at(&chests, made),
            "",
            "`CreateWorldChest`'s empty name"
        );
        assert_eq!(chests[made].slots.len(), 40, "the C# default maxItems");
        // The fix-up is the caller's version gate: nothing else creates a chest.
        assert_eq!(from_wld(&records).len(), 1, "no fix-up on the modern path");
    }

    /// [`stored_name`]'s index form for the tests.
    fn chest_name_at(chests: &[WorldChest], idx: usize) -> &str {
        stored_name(chests, idx as i32)
    }

    /// DW-3.4 — the whole `.wld` cycle from the app side: the file's chests
    /// become the store through the loader (`LoadWorld_Version2:1781`'s read),
    /// which is what displaces the `chest_gen` re-roll.
    #[test]
    fn test_DW_3_4_a_wld_file_loads_its_chests_into_the_store() {
        let world = World::new("W".into(), 120, 120);
        let store = tr_core::wld::sections::SectionData {
            chests: vec![
                wld_chest(10, 18, "Stash", 2, vec![wld_slot(9, 6, 0)]),
                wld_chest(30, 40, "", 2, vec![]),
            ],
            ..Default::default()
        };
        let buf = tr_core::wld::to_bytes(&world, &store, 1).expect("writes");
        let table = tr_core::wld::SectionTable::open(&buf).expect("opens");
        let loaded = tr_core::wld::load_sections(&table).expect("walks");
        let chests = from_wld(&loaded.chests);
        assert_eq!(chests.len(), 2);
        assert_eq!(chests[0].name, "Stash");
        assert_eq!(chests[0].slots[0], slot(9, 6));
        assert_eq!(chests[1].tile, (30, 40));
    }

    /// DW-3.5 — the golden rule's citations on the ported blocks.
    #[test]
    fn test_DW_3_5_the_citations_are_present() {
        let here = include_str!("chest.rs");
        for anchor in [
            "WorldFile.SaveChests:1632",
            "WorldFile.LoadChests:2754",
            "SaveChests:1635-1668",
            "LoadChests:2815-2830",
            "FixDresserChests:3305",
            "Item.cs:41680-41695",
            "Chest.cs:3698",
            "ItemID.cs:70",
            "Main.cs:10362-10366",
        ] {
            assert!(here.contains(anchor), "missing anchor {anchor}");
        }
        let codec = include_str!("../../tr-core/src/wld/sections/chests.rs");
        // The codec's header carries the corrected 1.4.6.2 line numbers:
        // `//! Section 4 (pointer 3): chests — `WorldFile.SaveChests:1632` (write) /
        //  `//! `WorldFile.LoadChests:2754` (read).` They match
        // `decompiled/Terraria/IO/WorldFile.cs`, where `public static int
        // SaveChests(BinaryWriter writer)` is at 1632 and `public static void
        // LoadChests(BinaryReader reader)` is at 2754.
        assert!(
            codec.contains("WorldFile.SaveChests:1632"),
            "codec write anchor"
        );
        assert!(
            codec.contains("WorldFile.LoadChests:2754"),
            "codec read anchor"
        );
    }

    /// S1-E-21f — the chest transfer's chimes (`Player.cs:39834`/`:39881`/`:39924`/`:39949`,
    /// `IsACoin ? 38 : 7`) play through the case-7/38 maths on the
    /// bare-`Main.rand` stand-in (the click handler runs outside every
    /// SwapRandom block — the wave-C net-strike precedent); the stage
    /// streams stay pristine.
    #[test]
    fn s1_e_21f_the_chest_transfer_chimes_ride_the_bare_stream() {
        // A non-coin take: one Grab chime, one Next(-10, 11) draw.
        let mut app = transfer_app(vec![slot(9, 40)]);
        let before = app.audio.played_count();
        let bare_before = app.rngs.global().clone();
        let streams_before: Vec<_> = crate::app::RngKey::ALL
            .iter()
            .map(|k| app.rngs.stream(*k).clone())
            .collect();
        quick_transfer_from_slot(&mut app, 0);
        assert_eq!(app.audio.played_count(), before + 1, "the Grab chime, once");
        let mut witness = bare_before.clone();
        let _ = witness.next_range(-10, 11);
        assert_eq!(*app.rngs.global(), witness, "one case-7 pitch draw");
        for (k, before) in crate::app::RngKey::ALL.iter().zip(streams_before) {
            assert_eq!(
                *app.rngs.stream(*k),
                before,
                "{} stayed pristine",
                k.name()
            );
        }
        // A coin take: the case-38 two draws (slot, then pitch).
        let mut app = transfer_app(vec![slot(71, 40)]);
        let bare_before = app.rngs.global().clone();
        quick_transfer_from_slot(&mut app, 0);
        let mut witness = bare_before.clone();
        let _ = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        assert_eq!(*app.rngs.global(), witness, "the case-38 slot+pitch draws");
    }

    // --- S1-P-i43: the chest-USE census fixes --------------------------------

    /// S1-P-i43 — `Chest.UpdateChestFrames` (`Chest.cs:3617-3696`): the
    /// browsed chest's counter climbs to the 10 cap (frame 2), an idle
    /// chest's decays to 0 (frame 0), the 1..9 band reads frame 1, and a
    /// removed slot is skipped (`:3623`'s null continue).
    #[test]
    fn s1_p_i43_update_chest_frames_climbs_while_open_and_decays_when_closed() {
        let mut chests = vec![chest_at(10, 18, "A"), chest_at(30, 40, "B")];
        chests[1].frame_counter = 10;
        chests[1].frame = 2;
        // Chest 0 open: 10 ticks reach the cap, frame 2 (`:3686-3688`).
        for _ in 0..10 {
            update_chest_frames(&mut chests, &[0]);
        }
        assert_eq!(chests[0].frame_counter, 10);
        assert_eq!(chests[0].frame, 2, "the fully open lid");
        // The idle chest 1 decayed to 0 in the same ticks (`:3660`).
        assert_eq!(chests[1].frame_counter, 0);
        assert_eq!(chests[1].frame, 0, "the closed lid");
        // The cap holds (`:3678-3680`): another open tick stays at 10.
        update_chest_frames(&mut chests, &[0]);
        assert_eq!(chests[0].frame_counter, 10);
        // One close tick: 9 → frame 1 (`:3660`).
        update_chest_frames(&mut chests, &[]);
        assert_eq!(chests[0].frame_counter, 9);
        assert_eq!(chests[0].frame, 1, "the half-open band");
        // The floor at 0 (`:3674-3677`): nine more idle ticks, never below.
        for _ in 0..20 {
            update_chest_frames(&mut chests, &[]);
        }
        assert_eq!(chests[0].frame_counter, 0);
        assert_eq!(chests[0].frame, 0);
        // A removed slot never animates (`:3623`).
        remove_chest(&mut chests, 1);
        chests[1].frame_counter = 5;
        update_chest_frames(&mut chests, &[1]);
        assert_eq!(chests[1].frame_counter, 5, "the null slot is skipped");
    }

    /// S1-P-i43 — the eat-animation arm (`Chest.cs:3662-3673`): the chime
    /// fires at `eatingAnimationTime == 9 && frame == 1` BEFORE the timer
    /// decrements, and the counter floors at the timer (`:3670-3673`).
    #[test]
    fn s1_p_i43_the_eat_timer_floors_the_counter_and_reports_the_chime() {
        let mut chests = vec![chest_at(10, 18, "E")];
        chests[0].eating_animation_time = 10;
        chests[0].frame = 1;
        // Tick 1: timer 10 → 9, counter floors at 9, frame 1 — no cue yet
        // (the check reads the PRE-decrement timer, 10).
        let cues = update_chest_frames(&mut chests, &[]);
        assert!(cues.is_empty(), "timer 10 is not the chime tick");
        assert_eq!(chests[0].eating_animation_time, 9);
        assert_eq!(chests[0].frame_counter, 9, "the floor at the timer");
        assert_eq!(chests[0].frame, 1);
        // Tick 2: the check reads timer 9 + frame 1 — the cue fires, then
        // the timer decays to 8 and the counter floors at 8.
        let cues = update_chest_frames(&mut chests, &[]);
        assert_eq!(cues, vec![0], "the :3662-3665 chime");
        assert_eq!(chests[0].eating_animation_time, 8);
        assert_eq!(chests[0].frame_counter, 8);
    }

    /// c1881 — `Chest.cs:3632-3648`: every active player's open chest is in
    /// use, not only the local player's. A remote peer's synced chest index
    /// climbs its `frameCounter`/`frame` like the local one while both are
    /// in the open set; an idle chest outside the set still decays.
    #[test]
    fn c1881_every_players_open_chest_animates() {
        let mut chests = vec![
            chest_at(10, 18, "A"),
            chest_at(30, 40, "B"),
            chest_at(50, 60, "C"),
        ];
        for _ in 0..10 {
            update_chest_frames(&mut chests, &[0, 1]);
        }
        assert_eq!(chests[0].frame_counter, 10, "the local player's chest (0)");
        assert_eq!(chests[0].frame, 2);
        assert_eq!(chests[1].frame_counter, 10, "the remote peer's chest (1)");
        assert_eq!(chests[1].frame, 2);
        assert_eq!(chests[2].frame_counter, 0, "the idle chest (2) stays shut");
        assert_eq!(chests[2].frame, 0);
    }

    // --- W4-d58: the draw-side frame-state witnesses --------------------------

    /// W4-d58 — `chest_draw_frame` (`TileDrawing.cs:4319-4362`): all four
    /// sub-cells of the 2×2 chest resolve through the ONE anchor key, the
    /// `FindChest` miss answers `None`, and the per-draw cache holds one
    /// entry per anchor (`_chestPositions`, `:4332-4335`). The lookup is
    /// read-only — the store is untouched (no sim state, no RNG).
    #[test]
    fn w4_d58_chest_draw_frame_walks_the_anchor_grid_and_caches() {
        let mut chests = vec![chest_at(10, 18, "A")];
        chests[0].frame = 1;
        let before = format!("{chests:?}");
        let mut positions = std::collections::HashMap::new();
        // The four sub-cells: (fx, fy) in {0,18}² — the anchor steps back
        // to (10, 18) for each (`chest_anchor`, :4324-4331).
        for (x, y, fx, fy) in [
            (10, 18, 0, 0),
            (11, 18, 18, 0),
            (10, 19, 0, 18),
            (11, 19, 18, 18),
        ] {
            assert_eq!(
                chest_draw_frame(&chests, &mut positions, x, y, fx, fy),
                Some(1),
                "sub-cell ({x},{y}) reads the lid frame"
            );
        }
        assert_eq!(positions.len(), 1, "one cache entry per anchor");
        // A chest-less anchor: the -1 miss (:4334), cached too.
        assert_eq!(chest_draw_frame(&chests, &mut positions, 30, 40, 0, 0), None);
        assert_eq!(positions.len(), 2);
        assert_eq!(format!("{chests:?}"), before, "the draw lookup writes nothing");
    }

    /// W4-d58 frame-state witness: the i43 animator's whole open/close walk
    /// (`Chest.cs:3617-3696`) reaches the draw selection — tick 0 closed
    /// (+0), ticks 1..9 half-open (+38), tick 10 open (+76), and the close
    /// walk replays the bands in reverse. The selection is
    /// `tr_render::chest_frame_adjust` over the live `WorldChest.frame`.
    #[test]
    fn w4_d58_the_lid_states_reach_the_draw_selection() {
        let mut chests = vec![chest_at(10, 18, "A")];
        let mut positions = std::collections::HashMap::new();
        let row = |chests: &[WorldChest], positions: &mut std::collections::HashMap<
            (i32, i32),
            Option<i32>,
        >| {
            // A fresh cache per draw (ClearLegacyCachedDraws, :6613-6615).
            positions.clear();
            let lid = chest_draw_frame(chests, positions, 10, 18, 0, 0);
            tr_render::chest_frame_adjust(21, 0, 0, 16, 16, lid).add_fr_y
        };
        assert_eq!(row(&chests, &mut positions), 0, "tick 0: closed");
        for tick in 1..=10 {
            update_chest_frames(&mut chests, &[0]);
            let want = if tick == 10 { 76 } else { 38 };
            assert_eq!(row(&chests, &mut positions), want, "open tick {tick}");
        }
        for tick in 1..=10 {
            update_chest_frames(&mut chests, &[]);
            let want = if tick == 10 { 0 } else { 38 };
            assert_eq!(row(&chests, &mut positions), want, "close tick {tick}");
        }
    }

    /// W4-d58 — `chest_frame_key`: deterministic (no RNG), tracks the lid
    /// frame and the anchor, and skips removed (null) slots like the C#
    /// array walk. Two identical stores hash equal; a lid tick or a moved
    /// anchor changes the hash.
    #[test]
    fn w4_d58_chest_frame_key_is_deterministic_and_tracks_the_lid() {
        let mut chests = vec![chest_at(10, 18, "A"), chest_at(30, 40, "B")];
        let k0 = chest_frame_key(&chests);
        assert_eq!(k0, chest_frame_key(&chests.clone()), "no RNG, same state");
        update_chest_frames(&mut chests, &[0]);
        let k1 = chest_frame_key(&chests);
        assert_ne!(k0, k1, "the lid tick rides the key");
        assert_eq!(k1, chest_frame_key(&chests), "a still store hashes equal");
        // The anchor rides too (a lazily-created entry changes the pixels).
        chests[1].tile = (31, 40);
        assert_ne!(k1, chest_frame_key(&chests));
        // A removed slot drops out of the hash entirely.
        let k2 = chest_frame_key(&chests);
        remove_chest(&mut chests, 1);
        let solo = vec![chests[0].clone()];
        assert_eq!(chest_frame_key(&chests), chest_frame_key(&solo));
        assert_ne!(k2, chest_frame_key(&chests));
    }

    /// S1-P-i43 — `Chest.GetCurrentlyOpenChests` (`Chest.cs:279-290`): the
    /// `> -1` gate admits world chests only; the banks and -1 answer empty.
    #[test]
    fn s1_p_i43_currently_open_chests_excludes_the_banks() {
        assert_eq!(currently_open_chests(-1), Vec::<usize>::new());
        for bank in [-2, -3, -4, -5] {
            assert!(currently_open_chests(bank).is_empty(), "bank {bank}");
        }
        assert_eq!(currently_open_chests(0), vec![0]);
        assert_eq!(currently_open_chests(7), vec![7]);
    }

    /// S1-P-i43 — `Main.stackSplit = 600` (`Player.cs:33550`): every resolved
    /// container arms the transfer cooldown — the fresh open, the switch
    /// AND the same-index close (the C# sets it before the three-way
    /// branch).
    #[test]
    fn s1_p_i43_toggle_open_arms_the_600_split_cooldown_on_every_arm() {
        let mut app = interact_app(world());
        app.stack_split = 0;
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        assert_eq!(app.stack_split, 600, "the fresh open (:33550)");
        app.stack_split = 0;
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 11);
        assert_eq!(app.stack_split, 600, "the close arms it too");
        app.stack_split = 0;
        assert_eq!(toggle_open(&mut app, 20, 20, -2), 10);
        assert_eq!(app.stack_split, 600, "the bank open");
        app.stack_split = 0;
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 12);
        assert_eq!(app.stack_split, 600, "the switch");
    }

    /// S1-P-i43 — the open prologue (`Player.cs:33402-33404`): the chest
    /// click clears the talk-NPC latch and the chat text (`SetTalkNPC(-1)`,
    /// `npcChatText = ""`), not just the shop.
    #[test]
    fn s1_p_i43_the_open_click_clears_the_talk_npc_and_chat_text() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        app.talk_npc = Some(0);
        app.npc_chat_text = "Hello, traveller!".into();
        assert!(open_chest_at(&mut app, 10, 18));
        assert_eq!(app.talk_npc, None, "`SetTalkNPC(-1)` (:33402)");
        assert!(app.npc_chat_text.is_empty(), "`npcChatText = \"\"` (:33404)");
    }

    /// S1-P-i43 — the Plantera gate reads `World.downed_plant_boss`
    /// (`Chest.cs:372-375`/:393-396): a biome key in the inventory does NOT
    /// unlock a pre-Plantera biome chest, and is not consumed; post-Plantera
    /// it unlocks and decrements.
    #[test]
    fn s1_p_i43_the_biome_key_unlock_reads_the_world_plantera_flag() {
        let mut w = world();
        place_chest(&mut w, 20, 40, 21, 828); // the locked Jungle Chest (style 23)
        let mut app = interact_app(w);
        app.inventory[0] = slot(1533, 1); // the Jungle Key
        app.world.downed_plant_boss = false;
        assert!(open_chest_at(&mut app, 20, 40));
        assert!(is_locked(&app.world, 20, 40), "pre-Plantera: still locked");
        assert_eq!(app.inventory[0].count, 1, "the key is not consumed");
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "no open");
        app.world.downed_plant_boss = true;
        assert!(open_chest_at(&mut app, 20, 40));
        assert!(!is_locked(&app.world, 20, 40), "post-Plantera: unlocked");
        assert_eq!(app.inventory[0].count, 0, "the key consumed");
    }

    /// S1-P-i43 — the void-bag key fallback (`Player.cs:33518-33539`): with
    /// no inventory key but the Void Bag 4131 carried, the bank4 walk
    /// unlocks and consumes the key; without the bag the fallback never
    /// runs (`useVoidBag`, `:23341-23351`).
    #[test]
    fn s1_p_i43_the_void_bag_holds_the_fallback_key() {
        let mut w = world();
        place_chest(&mut w, 20, 40, 21, 72); // the locked Gold Chest
        let mut app = interact_app(w);
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(327, 2); // the golden key in the void vault
        }
        // No Void Bag: the fallback refuses (`!flag15 && useVoidBag()`).
        assert!(open_chest_at(&mut app, 20, 40));
        assert!(is_locked(&app.world, 20, 40), "no bag: still locked");
        assert_eq!(app.player.as_ref().unwrap().banks[3][0].count, 2);
        // The bag in the grid arms the fallback: unlock + decrement.
        app.inventory[5] = slot(4131, 1);
        assert!(open_chest_at(&mut app, 20, 40));
        assert!(!is_locked(&app.world, 20, 40), "the vault key unlocked it");
        assert_eq!(
            app.player.as_ref().unwrap().banks[3][0].count, 1,
            "the vault key decrements (:33528)"
        );
        assert_eq!(app.inventory[5].count, 1, "the bag itself is untouched");
    }

    /// S1-P-i43 — `useVoidBag`'s scan (`Player.cs:23343`'s `i < 58`): the
    /// grid and the coin/ammo rows count, the trash slot 58 does not.
    #[test]
    fn s1_p_i43_use_void_bag_scans_0_to_57_not_the_trash() {
        let mut app = interact_app(world());
        assert!(!use_void_bag(&app));
        app.equip.trash = slot(4131, 1);
        assert!(!use_void_bag(&app), "slot 58 is outside the scan");
        app.equip.ammo[3] = slot(4131, 1);
        assert!(use_void_bag(&app), "slot 57 is inside");
    }

    /// S1-P-i43 — the rigged Dead Man's Chest (`Player.cs:33551`/:33571-33576,
    /// `WorldGen.IsChestRigged` `WorldGen.cs:36162-36169`): opening a 467
    /// style-4 chest trips `Wiring.HitSwitch` at the CLICKED cell — the
    /// 467-4 arm's 2×2 wire trip (`Wiring.cs:317-330`) reaches a wired lamp
    /// beside the chest and swaps it. A plain chest trips nothing.
    #[test]
    fn s1_p_i43_the_rigged_chest_trips_the_wiring_on_open() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 467, 144); // style 4 — the Dead Man's Chest
        // The wire trip's `SquareTileFrame` reaches the chest cell, so the
        // chest needs the solid support `CheckChest` demands under both
        // columns (`WorldGen.cs:57950-57958`) — the same floor a real world
        // carries; without it the (now-ported) 467 check destroys it.
        for x in 10..=11 {
            set_tile(&mut w, x, 20, 1, 0);
        }
        // A wire over the chest's 2×2 runs to an unlit wire lamp (421) at
        // (12, 18): the trip's flood swaps it to 422 (`Wiring.cs:1013-1026`).
        for x in 10..=12 {
            w.wires.set(x, 18, tr_core::wiring::WireColor::Red, true);
        }
        set_tile(&mut w, 12, 18, 421, 0);
        let mut app = interact_app(w);
        // Click the bottom-right cell (11, 19): the trip's corner decode
        // (`corner_from_frame`) lands on the origin (10, 18) either way.
        assert!(open_chest_at(&mut app, 11, 19));
        assert_eq!(app.player.as_ref().unwrap().chest, 0, "the chest opened");
        assert_eq!(
            app.world.tile(12, 18).unwrap().kind, 422,
            "the rigged trip lit the wired lamp (:33573)"
        );
        // The same click again closes it — and trips again (`flag17` is
        // read before the branch, `:33551`): the lamp swaps back.
        assert!(open_chest_at(&mut app, 11, 19));
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "the close");
        assert_eq!(app.world.tile(12, 18).unwrap().kind, 421, "the second trip");
        // A plain chest never trips: the same wired lamp stays unlit.
        let mut w2 = world();
        place_chest(&mut w2, 10, 18, 21, 0);
        for x in 10..=12 {
            w2.wires.set(x, 18, tr_core::wiring::WireColor::Red, true);
        }
        set_tile(&mut w2, 12, 18, 421, 0);
        let mut app2 = interact_app(w2);
        assert!(open_chest_at(&mut app2, 10, 18));
        assert_eq!(app2.world.tile(12, 18).unwrap().kind, 421, "no trip");
    }

    /// S1-P-i43 — the range close reads the LIVE `Player.tileRangeX/Y`
    /// statics (`TileReachCheckSettings.GetRanges`,
    /// `TileReachCheckSettings.cs:20-34`), not the frozen 5/3 defaults: the
    /// Extendo Grip's +3/+2 (`Player.cs:13128-13129`) keeps a chest open
    /// that the bare reach would close.
    #[test]
    fn s1_p_i43_the_range_close_honours_the_tile_range_accessories() {
        let mut w = world();
        place_chest(&mut w, 10, 10, 21, 0);
        let mut app = interact_app(w);
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        // px 30: hx = ceil((30+20)/16) − 1 + reach_x = 3 + reach_x.
        // The clamp point is tile 10; the bare reach 5 gives hx 8 < 10
        // (close), the Extendo Grip's 8 gives hx 11 (open).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 30.0;
            p.y = 150.0; // center y 171 — inside the rect's [161, 191]
        }
        tick_open(&mut app);
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "bare reach closes");
        // Re-open with the Extendo Grip equipped (accessory slot 3). The
        // origin tile is still active (the range close never kills it), so
        // the fresh open plays 10.
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        app.player.as_mut().unwrap().equipped[3] = 2215;
        tick_open(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().chest, 0,
            "the +3 X reach keeps it open (:13128)"
        );
        // The equipped Toolbox's +1/+1 (`:15054-15058`) alone is not enough
        // here (hx 9 < 10) — the same probe closes with only the Toolbox.
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 11);
        assert_eq!(toggle_open(&mut app, 10, 10, 0), 10);
        app.player.as_mut().unwrap().equipped[3] = 1923;
        tick_open(&mut app);
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "the Toolbox alone");
    }

    /// S1-P-i43 — the coin half of `ItemSpace` (`Player.cs:39542-39556`): a
    /// coin's shift-out cursor lights when a COIN ROW has room, even with
    /// the grid full (`num = 54` covers pInv 50-53).
    #[test]
    fn s1_p_i43_item_space_counts_the_coin_rows_for_coins() {
        let mut app = interact_app(world());
        for s in app.inventory.iter_mut() {
            *s = slot(3, 9999); // the grid is full of stone
        }
        for s in app.equip.coins.iter_mut() {
            *s = slot(71, 100); // every coin row full of copper
        }
        assert!(!inventory_has_room_for(&app, 9), "wood has no room");
        assert!(!inventory_has_room_for(&app, 71), "no coin room yet");
        app.equip.coins[0] = slot(71, 50); // a partial copper row
        assert!(inventory_has_room_for(&app, 71), "the partial coin row");
        app.equip.coins[0] = slot(71, 100); // full again
        app.equip.coins[1] = EMPTY_SLOT; // an empty coin row
        assert!(inventory_has_room_for(&app, 71), "the empty coin row");
        // A non-coin kind never reads the coin rows.
        assert!(!inventory_has_room_for(&app, 9));
    }

    /// S1-P-i43 — the dresser TOP-row storage open (`Player.cs:33176-33252`):
    /// a right-click on the top row (`frameY == 0`) opens the chest at the 3×2
    /// anchor through the shared block (sounds 10/11/12), with NO create-on-miss
    /// (`FindChest` + the `num52 != -1` gate). The bottom row is the clothes
    /// window (out of scope — the click falls through).
    #[test]
    fn s1_p_i43_the_dresser_top_row_opens_its_chest_without_creating() {
        let mut w = world();
        // A 3×2 dresser at (10, 18): the top row frameY 0, the bottom 18;
        // the three columns frameX 0/18/36.
        for dx in 0..3 {
            set_chest_tile(&mut w, 10 + dx, 18, 88, (dx * 18) as i16, 0);
            set_chest_tile(&mut w, 10 + dx, 19, 88, (dx * 18) as i16, 18);
        }
        let mut app = interact_app(w);
        // No store entry: the click is consumed but nothing opens (the
        // `num52 != -1` gate, :33220 — no create-on-miss).
        assert!(open_dresser_at(&mut app, 11, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "no entry: no open");
        assert!(app.world_chests.is_empty(), "no create-on-miss");
        // A store entry at the anchor: the top-row click opens it (sound 10).
        let idx = create_chest(&mut app.world_chests, 10, 18);
        assert!(open_dresser_at(&mut app, 12, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, idx as i32, "the dresser opened");
        assert_eq!((app.player.as_ref().unwrap().chest_x, app.player.as_ref().unwrap().chest_y), (10, 18));
        assert!(app.inventory_open, "OpenChest opened the inventory");
        // The re-click closes (sound 11, the shared block).
        assert!(open_dresser_at(&mut app, 10, 18));
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "the re-click closes");
        // The BOTTOM row (frameY 18) is the clothes window: `flag2 = true`
        // (`:33178`) consumes the click and the branch closes the storage
        // window (`:33242-33250`); the clothes window itself is unported.
        assert!(open_dresser_at(&mut app, 11, 19));
        assert!(!app.inventory_open, "the bottom row closes the inventory");
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
    }

    // ---- W4-g61 wiring — the key-summon (NPC.BigMimicSummonCheck) ----

    /// A hardmode app with a 2×2 BasicChest at (10, 18) holding `slots`, the
    /// player's `last_chest` pointed at it and `chest == -1` (the close edge).
    fn summon_app(slots: Vec<ItemSlot>) -> App {
        let mut w = world();
        w.hard_mode = true;
        // The 2×2 chest body on the 18-px sheet pitch (`NPC.cs:78513`:
        // `frameX % 36 != 0 → x--` means a style's right cell is +18, the
        // same 18-px step `place_chest` writes): frameX 0/18 (col 0/1),
        // frameY 0/18 (row 0/1).
        for dx in 0..2 {
            for dy in 0..2 {
                set_tile(&mut w, 10 + dx, 18 + dy, 21, (dx * 18) as i16);
                let i = w.index(10 + dx, 18 + dy);
                w.tiles[i].frame_y = (dy * 18) as i16;
            }
        }
        let mut app = interact_app(w);
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            slots,
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        let p = app.player.as_mut().unwrap();
        p.chest = -1;
        p.last_chest = 0;
        app
    }

    /// `NPC.cs:78470` — exactly one Light Key (3092) and nothing else fires the
    /// summon: the chest clears + the 2×2 body clears, the store entry removes,
    /// and the kind 475 (BigMimicHallow) NPC spawns (`NPC.cs:78552-78555`).
    #[test]
    fn w4_g61_the_light_key_summon_clears_the_chest() {
        let mut app = summon_app(vec![slot(3092, 1)]);
        chest_change_events(&mut app);
        // The store entry removed (`Chest.DestroyChest`, empty now).
        assert!(
            find_chest(&app.world_chests, 10, 18).is_none(),
            "the chest removed"
        );
        // The 2×2 body cleared (`Tile.ClearTile`).
        for dx in 0..2 {
            for dy in 0..2 {
                assert!(
                    !app.world.tile(10 + dx, 18 + dy).unwrap().active(),
                    "the body cell ({dx},{dy}) cleared"
                );
            }
        }
        // The kind 475 (BigMimicHallow) row landed with the d40 roster
        // (`NPC.cs:78547-78551` / `4860cd88b`): the summon now spawns it.
        assert_eq!(app.npcs.len(), 1, "the big mimic spawned");
        assert_eq!(
            app.npcs[0].kind,
            crate::npc::NpcKind::BigMimicHallow,
            "the Light Key summons the Hallowed mimic (475)"
        );
        // `lastChest` latched to the closed chest (-1).
        assert_eq!(app.player.as_ref().unwrap().last_chest, -1);
    }

    /// `NPC.cs:78470` — a key PLUS another item refuses (num4 != 0): the chest
    /// stays, nothing clears.
    #[test]
    fn w4_g61_the_key_plus_other_item_refuses() {
        let mut app = summon_app(vec![slot(3092, 1), slot(2, 5)]);
        chest_change_events(&mut app);
        assert!(
            find_chest(&app.world_chests, 10, 18).is_some(),
            "the chest stays"
        );
        assert!(app.world.tile(10, 18).unwrap().active(), "the body stays");
    }

    /// `NPC.cs:78470` — two keys refuse (num2 + num3 == 2 != 1).
    #[test]
    fn w4_g61_the_two_keys_refuse() {
        let mut app = summon_app(vec![slot(3092, 1), slot(3091, 1)]);
        chest_change_events(&mut app);
        assert!(find_chest(&app.world_chests, 10, 18).is_some());
    }

    /// `NPC.cs:78472` — pre-hardmode refuses.
    #[test]
    fn w4_g61_the_pre_hardmode_refuses() {
        let mut app = summon_app(vec![slot(3092, 1)]);
        app.world.hard_mode = false;
        chest_change_events(&mut app);
        assert!(find_chest(&app.world_chests, 10, 18).is_some());
    }

    /// `NPC.cs:78489` — the gold chest styles 5-6 are excluded from BasicChest.
    #[test]
    fn w4_g61_the_gold_chest_style_refuses() {
        let mut app = summon_app(vec![slot(3092, 1)]);
        // Style 5: frameX = 5 * 36 = 180 on the anchor cell.
        let i = app.world.index(10, 18);
        app.world.tiles[i].frame_x = 180;
        chest_change_events(&mut app);
        assert!(find_chest(&app.world_chests, 10, 18).is_some());
    }

    /// `NPC.cs:78547-78551` — the Night Key (3091) on a CORRUPTION world
    /// (`World.crimson == false`, the ctor default) picks the corrupt kind
    /// 473. The chest clears and the corrupt big mimic spawns (`:78552-78555`).
    #[test]
    fn w4_g61_the_night_key_summon_clears_the_chest() {
        let mut app = summon_app(vec![slot(3091, 1)]);
        chest_change_events(&mut app);
        assert!(find_chest(&app.world_chests, 10, 18).is_none());
        assert!(!app.world.tile(10, 18).unwrap().active());
    }

    /// `NPC.cs:78550` — `num7 = !WorldGen.crimson ? 473 : 474`: on a CRIMSON
    /// world the Night Key picks 474. W4-g61 final: the constants-off
    /// stand-in retired — the pick reads the LIVE `World.crimson` (the g69
    /// field, `20d0380f` shape). Both arms clear the chest identically (the
    /// kind decision is AFTER the clear) and both spawn their big mimic
    /// (`:78552-78555`). The witness pins the world-flag read: flipping
    /// `crimson` flips the resolved kind (473 vs 474) and the spawn smoke
    /// draws the `UpdatePlayers` stream.
    #[test]
    fn w4_g61_the_crimson_night_key_clears_and_reads_the_world_evil() {
        let mut app = summon_app(vec![slot(3091, 1)]);
        app.world.crimson = true; // the g69 field (GenOptions.crimson)
        let before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        chest_change_events(&mut app);
        assert!(find_chest(&app.world_chests, 10, 18).is_none());
        assert!(!app.world.tile(10, 18).unwrap().active());
        // The 474 row landed with the d40 roster: the crimson arm summons the
        // crimson mimic (`NPC.cs:78547-78551`).
        assert_eq!(app.npcs.len(), 1, "the crimson big mimic spawned");
        assert_eq!(app.npcs[0].kind, crate::npc::NpcKind::BigMimicCrimson);
        // `:78555` — `BigMimicSpawnSmoke` draws the `UpdatePlayers` stream
        // (the 20× dust-54 + 3×2 gore-99 burst), so the summon is NOT
        // draw-free; the old "refusal draws nothing" premise died with the
        // d40 kind merge (the refusal now spawns).
        assert_ne!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            before,
            "the spawn smoke draws the UpdatePlayers stream"
        );
        // The Light Key ignores the evil flag (`num7 = 475` first).
        let mut hallow = summon_app(vec![slot(3092, 1)]);
        hallow.world.crimson = true;
        chest_change_events(&mut hallow);
        assert!(find_chest(&hallow.world_chests, 10, 18).is_none());
        assert_eq!(hallow.npcs.len(), 1);
        assert_eq!(
            hallow.npcs[0].kind,
            crate::npc::NpcKind::BigMimicHallow,
            "the Light Key is 475 regardless of the crimson flag"
        );
    }

    // --- AUDIT 3 / F029 -----------------------------------------------------

    /// c0544 — `LookForTileInteractions` gates every `TileInteractionsUse`
    /// arm on `IsInTileInteractionRange(Simple)` (`Player.cs:32257-32265`;
    /// `TileReachCheckSettings.cs:16-20`: multiplier 1, limit 20): an
    /// out-of-reach chest or dresser click is not consumed and opens nothing.
    #[test]
    fn f029_out_of_reach_chest_and_dresser_clicks_are_refused() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        for dx in 0..3 {
            set_chest_tile(&mut w, 30 + dx, 10, 88, (dx * 18) as i16, 0);
            set_chest_tile(&mut w, 30 + dx, 11, 88, (dx * 18) as i16, 18);
        }
        let mut app = interact_app(w);
        create_chest(&mut app.world_chests, 10, 18);
        create_chest(&mut app.world_chests, 30, 10);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 60.0 * 16.0;
            p.y = 30.0 * 16.0;
        }
        assert!(!try_open_chest_at_cursor(&mut app, click(10, 18)));
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "no open");
        assert!(!app.inventory_open, "the click opened nothing");
        assert!(!try_open_dresser_at_cursor(&mut app, click(31, 10)));
        assert_eq!(app.player.as_ref().unwrap().chest, -1, "no dresser open");
        assert!(!app.inventory_open);

        // The live reach widens with the Extendo Grip (+3/+2,
        // `Player.cs:13128-13129`): px 30 is outside the bare X reach (hx 8
        // < 10) and inside the gripped reach (hx 11).
        let mut w2 = world();
        place_chest(&mut w2, 10, 10, 21, 0);
        let mut app2 = interact_app(w2);
        // c4720 — the fixture registers the placement entry (the click is a
        // pure `Chest.FindChest` lookup now).
        create_chest(&mut app2.world_chests, 10, 10);
        {
            let p = app2.player.as_mut().unwrap();
            p.x = 30.0;
            p.y = 150.0;
        }
        assert!(!try_open_chest_at_cursor(&mut app2, click(10, 10)));
        app2.player.as_mut().unwrap().equipped[3] = 2215;
        assert!(try_open_chest_at_cursor(&mut app2, click(10, 10)));
        assert_eq!(app2.player.as_ref().unwrap().chest, 0, "the gripped open");
    }

    /// c0547 — the merge pass that drains the source stack resets the item
    /// to air (`ChestUI.cs:1234-1236`: `item.SetDefaults(0)`), not a
    /// kind>0/count=0 ghost.
    #[test]
    fn f029_merge_drain_resets_the_source_slot_to_air() {
        let mut app = transfer_app(vec![slot(9, 9990)]);
        app.inventory[3] = slot(9, 5);
        assert!(!try_placing_in_chest(&mut app, 3, false));
        assert_eq!(
            app.inventory[3], EMPTY_SLOT,
            "the drained source is air, not a ghost"
        );
        assert_eq!(app.world_chests[0].slots[0].count, 9995, "the merge moved 5");
    }

    /// c0546 — `CanTakeItemToPersonalInventory` (`Player.cs:246-256`):
    /// `CanTakeItem && !ItemIsGoingToVoidVault`. A full personal inventory
    /// with only a free void-vault slot is NOT room.
    #[test]
    fn f029_vault_only_room_is_not_personal_inventory_room() {
        let mut app = transfer_app(vec![]);
        for s in app.inventory.iter_mut() {
            *s = slot(2, 9999);
        }
        for s in app.equip.ammo.iter_mut() {
            *s = slot(2, 9999);
        }
        {
            let p = app.player.as_mut().unwrap();
            p.void_vault_enabled = true;
            p.banks[3] = [EMPTY_SLOT; 40];
        }
        assert!(
            !inventory_has_room_for(&app, 9),
            "a void-vault-only fit is not personal room"
        );
        app.inventory[0] = EMPTY_SLOT;
        assert!(
            inventory_has_room_for(&app, 9),
            "a free grid slot is personal room"
        );
    }

    /// c0548 — the quick transfer fires `AchievementsHelper.NotifyItemPickup`
    /// at every accepted fill (`Player.cs:39895`/`:39900`/`:39961`), so a
    /// taken wood stack completes TIMBER (`ItemPickupCondition.cs:47-57`).
    #[test]
    fn f029_quick_transfer_fires_item_pickup_achievement() {
        // Empty-slot fill.
        let mut app = transfer_app(vec![slot(619, 10)]);
        quick_transfer_from_slot(&mut app, 0);
        assert!(
            app.achievements
                .list
                .iter()
                .any(|a| a.name == "TIMBER" && a.completed),
            "the empty fill notifies the item pickup"
        );
        // Occupied-slot merge.
        let mut app = transfer_app(vec![slot(619, 10)]);
        app.inventory[5] = slot(619, 9990);
        quick_transfer_from_slot(&mut app, 0);
        assert!(app.inventory[5].count == 9999);
        assert!(
            app.achievements
                .list
                .iter()
                .any(|a| a.name == "TIMBER" && a.completed),
            "the merge fill notifies the item pickup"
        );
    }

    /// c0542 / a20-104, c4666 — `Item.netDefaults` maps legacy negative ids
    /// −1..−48 to their real items (`Item.cs:1208-1361`); anything else has no
    /// switch arm, never runs `SetDefaults`, and stays the fresh `new Item()`
    /// whose `maxStack` is 0, so `FixAgainstExploit` (`Item.cs:41687-41690`)
    /// clamps the written stack to 0 — the slot is air, stack 0.
    #[test]
    fn f029_negative_wld_kinds_map_through_net_defaults() {
        let records = vec![wld_chest(
            10,
            18,
            "",
            4,
            vec![
                wld_slot(-1, 5, 0),  // -1 -> 3521 (Gold Pickaxe)
                wld_slot(-48, 2, 0), // -48 -> 3480 (Platinum Bow)
                wld_slot(-49, 2, 0), // outside the table -> fresh type-0 item
            ],
        )];
        let chests = from_wld(&records);
        let slots = &chests[0].slots;
        assert_eq!(slots[0].kind, 3521);
        assert_eq!(slots[0].count, 5);
        assert_eq!(slots[1].kind, 3480);
        assert_eq!(slots[1].count, 2);
        assert_eq!(slots[2], EMPTY_SLOT);
        assert_eq!(
            slots[2].count, 0,
            "a fresh un-SetDefaults'd Item has maxStack 0 (c4666)"
        );
        assert!(slots[2].is_air(), "type 0 is air (`Item.IsAir`)");
        assert_eq!(
            to_wld(&chests)[0].slots[2],
            wld_slot(0, 0, 0),
            "the clamped slot re-saves as the bare i16 0 (`SaveChests:1693-1698`)"
        );
    }

    /// c0545 — `Player.ChestChangeEvents` (`Player.cs:29004-29010`): the open
    /// edge is gated on `Main.chest[chest] != null` before it arms
    /// `ItemSlot.forceClearGlowsOnChest`; a removed slot is the C# null, while
    /// `lastChest = chest` (`:29011`) still latches.
    #[test]
    fn c0545_open_edge_requires_a_live_chest_slot() {
        // No store entry at the open index: the guard holds.
        let mut app = interact_app(world());
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        assert!(
            !app.slot_glow.force_clear_chest,
            "a null Main.chest[0] never arms the glow clear"
        );
        assert_eq!(
            app.player.as_ref().unwrap().last_chest,
            0,
            "lastChest latches outside the edge"
        );

        // A removed (tombstone) slot is the C# null.
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: REMOVED_TILE,
            ..Default::default()
        });
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        assert!(
            !app.slot_glow.force_clear_chest,
            "a removed slot is guarded like Main.chest[chest] == null"
        );

        // A live chest at the open index arms it.
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            ..Default::default()
        });
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        assert!(
            app.slot_glow.force_clear_chest,
            "the live chest open edge arms forceClearGlowsOnChest"
        );
        assert_eq!(app.player.as_ref().unwrap().last_chest, 0);
    }

    /// c4679/c4680 — `Player.cs:33541-33548`: the right-click chest path only
    /// runs `Chest.FindChest` (`if (!flag14) num77 = Chest.FindChest(num75,
    /// num76)`); a miss (`num77 == -1`) skips the whole open block — the click
    /// is consumed, nothing opens, and no store entry is created (no
    /// `Chest.CreateChest` in the interaction path).
    #[test]
    fn c4679_right_click_chest_tile_without_store_entry_opens_nothing() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        stand_at(&mut app, 10, 18);
        assert!(
            try_open_chest_at_cursor(&mut app, click(10, 18)),
            "the click is consumed (`flag2` loop, `num77 == -1` returns)"
        );
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "num77 == -1: no open"
        );
        assert!(
            app.world_chests.is_empty(),
            "no create-on-miss: C# never calls CreateChest here"
        );
        assert!(!app.inventory_open, "no inventory open");
    }

    /// c4684/c4685/c4686 — the `ChestChangeEvents` open edge runs
    /// `Projectile.GasTrapCheck` (`Player.cs:29008`; `Projectile.cs:41928-41978`):
    /// a Gas Trap (5346) in the opened chest is consumed by `UseGasTrapInChest`
    /// (`Projectile.cs:41755-41818` — the slot becomes a Used Gas Trap 5356) and
    /// the gas-trap projectile 1007 (damage 10, owner 0 = `Main.myPlayer`) spawns
    /// at `(x*16 + 24, y*16 + 16)`: the 2×2 chest's TileObjectData width 2 →
    /// `ceil(2/2) = 1` (odd) → `num2 = num3 = 16 + 8 = 24`, then `num3 -= 8`.
    #[test]
    fn c4684_open_edge_consumes_the_gas_trap_and_spawns_the_gas_projectile() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            slots: vec![slot(5346, 1)],
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        assert_eq!(
            chest_slot(&app.world_chests, 0, 0).unwrap().kind,
            5356,
            "the gas trap 5346 is consumed -> the used gas trap 5356"
        );
        let proj = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == crate::projectile::GAS_TRAP)
            .expect("the gas-trap projectile 1007 spawned");
        assert_eq!(proj.damage, 10, "Damage: 10 (`Projectile.cs:41975`)");
        assert_eq!(
            (proj.pos.x, proj.pos.y),
            (
                (10 * 16 + 24) as f32 - 27.5,
                (18 * 16 + 16) as f32 - 27.5
            ),
            "NewProjectile subtracts half the 55x55 box from (x*16+num2, y*16+num3-8)"
        );
        assert!(app.slot_glow.force_clear_chest, "the glow clear still arms");
    }

    /// C0232 — `Projectile.cs:10943-10944`: `NewProjectile(position:)` stores
    /// the TOP-LEFT corner `(X - width*0.5, Y - height*0.5)`. The Gas Trap
    /// projectile 1007's 55x55 box must therefore be centred on the vanilla
    /// spawn point `(x*16 + num2, y*16 + num3 - 8)` rather than starting there.
    #[test]
    fn a5_c0232_gas_trap_spawns_centred_on_the_chest_pivot() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            slots: vec![slot(5346, 1)],
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        let proj = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == crate::projectile::GAS_TRAP)
            .expect("the gas-trap projectile 1007 spawned");
        let (pw, ph) = crate::projectile::proj_data(crate::projectile::GAS_TRAP)
            .map_or((0.0, 0.0), |d| (d.w, d.h));
        assert_eq!((pw, ph), (55.0, 55.0), "1007's post-scale 55x55 box");
        let centre = (proj.pos.x + pw * 0.5, proj.pos.y + ph * 0.5);
        // 2x2 chest: num2 = num3 = 24 (odd half +8), num3 -= 8 -> 16.
        assert_eq!(centre, ((10 * 16 + 24) as f32, (18 * 16 + 16) as f32));
    }

    /// c4684 — `UseGasTrapInChest`'s top-up arm (`Projectile.cs:41777-41786`):
    /// a non-full Used Gas Trap (5356) stack is incremented instead of homing the
    /// spare, and the emptied 5346 slot turns to air (`TurnToAir`, `:41793`).
    #[test]
    fn c4684_gas_trap_tops_up_a_used_trap_stack_and_airs_the_trap_slot() {
        let mut w = world();
        place_chest(&mut w, 10, 18, 21, 0);
        let mut app = interact_app(w);
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            slots: vec![slot(5346, 1), slot(5356, 3)],
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        {
            let p = app.player.as_mut().unwrap();
            p.chest = 0;
            p.last_chest = -1;
        }
        chest_change_events(&mut app);
        assert_eq!(chest_slot(&app.world_chests, 0, 0).unwrap(), EMPTY_SLOT, "TurnToAir");
        assert_eq!(
            chest_slot(&app.world_chests, 0, 1).unwrap().count,
            4,
            "the 5356 stack was topped up (3 + 1)"
        );
    }

    /// c4690 — `NPC.NewNPC`'s For-the-Worthy `Main.rand.Next(3)`
    /// (`NPC.cs:81731-81741`) runs per NewNPC on the `UpdatePlayers` stream
    /// BEFORE `BigMimicSpawnSmoke`'s draws: a FOR_THE_WORTHY summon's
    /// post-stream equals a non-FTW world's stream advanced by one `next_max(3)`
    /// before the same smoke burst.
    #[test]
    fn c4690_ftw_summon_consumes_the_new_npc_roll_before_the_smoke() {
        let mut app_ftw = summon_app(vec![slot(3092, 1)]);
        let mut app_plain = summon_app(vec![slot(3092, 1)]);
        let mut app_shifted = summon_app(vec![slot(3092, 1)]);
        // Same starting UpdatePlayers stream for all three.
        let start = app_plain
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        *app_ftw.rngs.stream(crate::app::RngKey::UpdatePlayers) = start.clone();
        let mut advanced = start;
        let _ = advanced.next_max(3);
        *app_shifted.rngs.stream(crate::app::RngKey::UpdatePlayers) = advanced;
        app_ftw.world.seeds |= tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        chest_change_events(&mut app_ftw);
        chest_change_events(&mut app_plain);
        chest_change_events(&mut app_shifted);
        assert_eq!(app_ftw.npcs.len(), 1, "the FTW summon still spawns");
        let got_ftw = app_ftw
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let got_plain = app_plain
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let got_shifted = app_shifted
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        assert_ne!(
            got_ftw, got_plain,
            "the FTW world draws one Next(3) the plain world does not"
        );
        assert_eq!(
            got_ftw, got_shifted,
            "the FTW roll is exactly one Next(3) before the smoke draws"
        );
    }

    /// c0549 — `flush_edited_chest_name`'s `33` name byte follows
    /// `NetMessage.cs:901`: `num14 = (byte)text5.Length` — .NET `string.Length`
    /// counts UTF-16 code units (an astral char is 2), so 10 emoji = 20 units
    /// pass and 11 = 22 refuse with 255; an existing chest with the empty name
    /// is the 255 refusal (`:902-905`); a missing/removed source is the
    /// nameless `name_len == 0` (`Main.cs:17864-17867` else arm, `number2 = 0f`).
    #[test]
    fn c0549_flush_name_uses_utf16_length_and_nameless_null_arm() {
        let mut chests = vec![
            WorldChest {
                tile: (10, 18),
                name: "😀".into(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (30, 40),
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: REMOVED_TILE,
                name: "Dead".into(),
                ..Default::default()
            },
        ];
        // One Rust char, two UTF-16 code units (`string.Length == 2`).
        assert_eq!(chests[0].name.chars().count(), 1);
        assert_eq!(chest_flush_name(&chests, 0), (2, "😀".to_string()));
        // An existing chest with the empty name keeps the 255 refusal.
        assert_eq!(chest_flush_name(&chests, 1), (255, String::new()));
        // Missing / removed / negative source: the nameless 33, not 255.
        assert_eq!(chest_flush_name(&chests, 2), (0, String::new()));
        assert_eq!(chest_flush_name(&chests, 7), (0, String::new()));
        assert_eq!(chest_flush_name(&chests, -1), (0, String::new()));
        // 20 UTF-16 units fit; 21 refuse.
        chests[1].name = "a".repeat(20);
        assert_eq!(chest_flush_name(&chests, 1), (20, "a".repeat(20)));
        chests[1].name = "a".repeat(21);
        assert_eq!(chest_flush_name(&chests, 1), (255, String::new()));
        // 10 astral chars = 20 UTF-16 units (accepted), 11 = 22 (refused).
        chests[1].name = "😀".repeat(10);
        assert_eq!(chest_flush_name(&chests, 1), (20, "😀".repeat(10)));
        chests[1].name = "😀".repeat(11);
        assert_eq!(
            chest_flush_name(&chests, 1),
            (255, String::new()),
            "22 UTF-16 units refuse even though chars() == 11"
        );
        // `NetMessage.cs:901` `num14 = (byte)text5.Length` wraps mod 256
        // BEFORE the `:902` gate: 257 units read as byte 1 (text sent), 256 as 0.
        chests[1].name = "a".repeat(257);
        assert_eq!(
            chest_flush_name(&chests, 1),
            (1, "a".repeat(257)),
            "257 UTF-16 units wrap to byte length 1 and keep the text"
        );
        chests[1].name = "a".repeat(256);
        assert_eq!(
            chest_flush_name(&chests, 1),
            (255, String::new()),
            "256 UTF-16 units wrap to byte 0 and refuse"
        );
    }

    /// c4649 - `Chest.Assign` (`Chest.cs:108-112`): an explicit-id `34` place
    /// rebinds `_chestsByCoords[(x, y)]` to the new chest, so an older live
    /// chest at the same coords stops being the `FindChest` answer.
    #[test]
    fn c4649_explicit_id_place_rebinds_the_coords_lookup() {
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            ..Default::default()
        });
        place_chest_direct(&mut app, 10, 19, 21, 0, 1);
        assert_eq!(app.world_chests[1].tile, (10, 18));
        assert!(
            app.world_chests[0].unfindable,
            "the older duplicate loses the coords key"
        );
        assert_eq!(find_chest(&app.world_chests, 10, 18), Some(1));
    }

    /// c4651 - an explicit-id overwrite at NEW coords leaves the old coords key
    /// pointing at the overwritten slot's index (`Chest.Assign`,
    /// `Chest.cs:108-112`): `FindChest(old)` still answers that index.
    #[test]
    fn c4651_explicit_id_overwrite_keeps_the_stale_coords_alias() {
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            ..Default::default()
        });
        place_chest_direct(&mut app, 30, 40, 21, 0, 0);
        assert_eq!(app.world_chests[0].tile, (30, 39));
        assert_eq!(find_chest(&app.world_chests, 30, 39), Some(0));
        assert_eq!(
            find_chest(&app.world_chests, 10, 18),
            Some(0),
            "the stale old-coords key keeps the overwritten slot's index"
        );
    }

    /// A10-0049 — `_chestsByCoords` per-key semantics (`Chest.cs:108-136`):
    /// `Assign` rebinds key `(x,y)` (clearing old stale aliases for it), a
    /// removed chest deletes its tile key (from whichever chest/alias carries
    /// it), and `unfindable` hides only the chest's own tile key while its
    /// stale aliases keep resolving.
    #[test]
    fn a10_0049_stale_coords_alias_rebinds_on_assign_and_survives_unfindable() {
        // (1) Rebind K then remove the new chest: the old stale alias for K
        // must not resurface (C# FindChest(K) == -1).
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            ..Default::default()
        });
        place_chest_direct(&mut app, 30, 40, 21, 0, 0); // slot 0 -> (30,39), alias (10,18)
        assert_eq!(find_chest(&app.world_chests, 10, 18), Some(0));
        place_chest_direct(&mut app, 10, 19, 21, 0, 1); // explicit id 1 at (10,18)
        assert_eq!(find_chest(&app.world_chests, 10, 18), Some(1));
        assert!(
            !app.world_chests[0].stale_coords.contains(&(10, 18)),
            "Assign rebinds (10,18): slot 0 loses the stale alias"
        );
        remove_chest(&mut app.world_chests, 1);
        assert_eq!(
            find_chest(&app.world_chests, 10, 18),
            None,
            "RemoveChest deletes key (10,18); the stale alias must not resurrect slot 0"
        );

        // (2) A chest that lost its own tile key (`unfindable`) keeps its
        // stale alias; RemoveChest deletes the key named by the removed tile.
        let mut app = interact_app(world());
        app.world_chests.push(WorldChest {
            tile: (10, 18),
            ..Default::default()
        });
        place_chest_direct(&mut app, 30, 40, 21, 0, 0); // slot 0 -> (30,39), alias (10,18)
        place_chest_direct(&mut app, 30, 40, 21, 0, 1); // slot 1 steals key (30,39)
        assert_eq!(find_chest(&app.world_chests, 30, 39), Some(1));
        assert!(app.world_chests[0].unfindable);
        assert_eq!(
            find_chest(&app.world_chests, 10, 18),
            Some(0),
            "the stale key (10,18) still maps to slot 0"
        );
        remove_chest(&mut app.world_chests, 0); // removes key (30,39) the removed chest names
        assert_eq!(find_chest(&app.world_chests, 30, 39), None);
        assert_eq!(find_chest(&app.world_chests, 10, 18), None);
    }

    /// c4652 - the occupied-chest set: a chest browsed by ANY player counts as
    /// in use/locked (`IsLockedOrInUse`, `Chest.cs:174-185`; `IsPlayerInChest`,
    /// `:267-277`) and `GetCurrentlyOpenChests` (`:279-290`) lists every open
    /// index, excluding the banks.
    #[test]
    fn c4652_occupied_set_covers_every_players_open_chest() {
        let mut w = world();
        set_tile(&mut w, 10, 18, 21, 0);
        let mut chests: Vec<WorldChest> = Vec::new();
        let idx = create_chest(&mut chests, 10, 18);
        let others = [99, idx as i32];
        assert!(is_locked_or_in_use_any(&chests, &w, idx, &others));
        assert!(using_chest_any(&chests, idx, &others));
        assert_eq!(currently_open_chests_any(&others), vec![99, idx]);
        let idle = [99, -1, -2];
        assert!(!is_locked_or_in_use_any(&chests, &w, idx, &idle));
        assert!(!using_chest_any(&chests, idx, &idle));
        assert_eq!(currently_open_chests_any(&idle), vec![99]);
    }
}
