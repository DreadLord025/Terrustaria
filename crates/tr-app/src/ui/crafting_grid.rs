//! The crafting recipe grid's nested element classes — W4-f23 (census lane 4,
//! research/18e): `NewCraftingUI.RecipeEntry` (`GameContent/UI/NewCraftingUI.cs:24-40`)
//! and `NewCraftingUI.ItemGrid : UIDynamicItemCollection<RecipeEntry>` (`:42-77`).
//! The d81-d83 census enumerated `Elements/` files only; this nested
//! `UIElement` subclass (the in-game crafting grid) was in no lane's rows.
//! `ui/crafting.rs` ports the panel chrome + `recipe_cell` geometry (the
//! `UIDynamicItemCollection` half, d82 row 30's `item_collection` module on
//! that lane); this ports the *entry state + DrawSlot machine* the geometry
//! feeds. `DisabledSlotColor` (`:228`) and `IsGridPoint` (`:760-767`)
//! ride along — they are the class's own statics.
//!
//! Immediate-mode ruling (research/18): pure state/geometry helpers; the
//! `ItemSlot.Draw` call itself stays the renderer's (`ui::slot`, context 41).
//! Gamepad arms are ported as data (gamepad unported — research/18 dev. 10).
//!
//! Wiring census (W4-f23 wiring pass): `ui/crafting.rs`'s live grid loop
//! drives [`draw_slot`] per cell (the mouse arm: `using_gamepad = false`,
//! `current_point = 0`), [`slot_hovering`] gates the hover, [`slot_tint`]
//! tints the icon, and `grid_selection_highlight` draws the
//! `Inventory_Back24` overlay (`ItemSlot.cs:2355-2358`). The gamepad half
//! (`is_grid_point`, `gamepad_selected_highlight`) stays parked data.
#![allow(dead_code)] // the parked gamepad half (is_grid_point + the shortcut)

use super::color;

/// `NewCraftingUI.DisabledSlotColor` (`NewCraftingUI.cs:228`, inline field):
/// `new Color(160, 160, 160, 255)` — the tint an
/// unavailable recipe's slot draws with (`:75`, `:569`).
pub const DISABLED_SLOT_COLOR: [u8; 4] = [160, 160, 160, 255];

/// `RecipeEntry` (`NewCraftingUI.cs:24-40`): the raw recipe index plus the
/// two -1-initialised list positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeEntry {
    /// `public readonly int index` (`:26`) — the `Main.recipe` index.
    pub index: usize,
    /// `availableIndex = -1` (`:28`) — position in `Main.availableRecipe`,
    /// -1 while the recipe's requirements are unmet.
    pub available_index: i32,
    /// `gridIndex = -1` (`:30`) — position in the shown grid list.
    pub grid_index: i32,
}

impl RecipeEntry {
    /// The ctor (`:36-39`): index set, both list positions -1.
    pub fn new(index: usize) -> Self {
        Self {
            index,
            available_index: -1,
            grid_index: -1,
        }
    }

    /// `Available => availableIndex >= 0` (`:32`).
    pub fn available(&self) -> bool {
        self.available_index >= 0
    }

    /// `Recipe => Main.recipe[this.index]` (`:34`) — the port's recipe table.
    pub(crate) fn recipe(&self) -> &'static crate::craft::Recipe {
        &crate::craft::RECIPES[self.index]
    }
}

/// `UpdateContents`'s `recipeEntry.availableIndex = i` (`NewCraftingUI.cs:616`):
/// `i` walks `Main.availableRecipe` — the RAW available list — so a shown
/// entry's `availableIndex` is its position in that raw list, NOT its grid
/// position. With a filter tab active the two diverge (`:596-617`: the
/// `gridIndex` counts `_filteredRecipes`, the `availableIndex` counts
/// `availableRecipe`), and `Main.focusRecipe` rides the raw position
/// (`HandleCraftSlot` `:514`, `UpdateContents` `:628`). A recipe absent from
/// the raw list keeps the ctor's -1 (`:598`) — `Available` false.
pub fn available_position(available: &[usize], recipe: usize) -> i32 {
    available
        .iter()
        .position(|&r| r == recipe)
        .map_or(-1, |p| p as i32)
}

/// `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:589-634`): the persistent
/// `_recipes` / `_filteredRecipes` lists. All entries reset to
/// `availableIndex = -1`, then every raw `Main.availableRecipe[i]` creates its
/// entry on first sight (appended in first-seen order), adds it to the shown
/// list when `fits` says FitsFilter passed at creation, and stamps
/// `availableIndex = i`. Entries whose ingredients lapse stay in the lists as
/// unavailable (`available_index == -1`, grey DisabledSlotColor) until the
/// caller clears both on ResetRecipes. `new_fits` gives the FitsFilter verdict
/// for each recipe in `raw` not yet in `recipes`.
pub fn update_contents(
    recipes: &mut Vec<RecipeEntry>,
    filtered: &mut Vec<usize>,
    raw: &[usize],
    new_fits: &[(usize, bool)],
) {
    // C0528: `_recipeListLookup[num]` (`NewCraftingUI.cs:604-605`) is an O(1)
    // recipe-index → entry-position lookup. `recipes` persists across calls,
    // so index it once per call instead of scanning it for every `raw` item
    // (the old `recipes.iter().position` was O(R·A) each frame).
    let mut lookup: std::collections::HashMap<usize, usize> =
        std::collections::HashMap::with_capacity(recipes.len() + raw.len());
    for (pos, e) in recipes.iter().enumerate() {
        lookup.insert(e.index, pos);
    }
    // First verdict per recipe wins, matching the old `new_fits.iter().find`.
    let mut fits: std::collections::HashMap<usize, bool> =
        std::collections::HashMap::with_capacity(new_fits.len());
    for &(idx, fit) in new_fits {
        fits.entry(idx).or_insert(fit);
    }
    for e in recipes.iter_mut() {
        e.available_index = -1;
    }
    for (i, &r) in raw.iter().enumerate() {
        let pos = match lookup.get(&r).copied() {
            Some(p) => p,
            None => {
                let p = recipes.len();
                recipes.push(RecipeEntry::new(r));
                lookup.insert(r, p);
                if fits.get(&r).copied().unwrap_or(false) {
                    // C0980: `recipeEntry.gridIndex = _filteredRecipes.Count`
                    // (`NewCraftingUI.cs:612`) — the shown-list index at
                    // insertion; non-fitting entries keep the ctor's -1.
                    recipes[p].grid_index = filtered.len() as i32;
                    filtered.push(r);
                }
                p
            }
        };
        recipes[pos].available_index = i as i32;
    }
}

/// `NewCraftingUI.IsGridPoint` (`:760-767`): the grid's gamepad link-point
/// window is `[20100, 21000)` — `point >= 20100 && point < 21000`.
pub fn is_grid_point(point: i32) -> bool {
    point >= 20100 && point < 21000
}

/// `ItemGrid.DrawSlot`'s observable outputs (`NewCraftingUI.cs:56-76`), in
/// the C#'s write order: the two highlight statics, then the hover latch,
/// then the `ItemSlot.Draw` tint. The draw call itself is context 41 at the
/// hitbox's `TopLeft()` (`:59`, `:75`; the base walk passes it,
/// `UIDynamicItemCollection.cs:53`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotDraw {
    /// `ItemSlot.DrawSelectionHighlightForGridSlot` (`:62`/`:67`) — the
    /// context-41 `InventoryBack24` overlay gate (`ItemSlot.cs:2355-2358`).
    pub grid_selection_highlight: bool,
    /// `UILinkPointNavigator.Shortcuts.ItemSlotShouldHighlightAsSelected`
    /// (`:63`/`:68`) — gamepad-only, unported consumer, kept as data.
    pub gamepad_selected_highlight: bool,
    /// `hovering` (`:70-74`): the parent's `_hoveredEntry = entry` +
    /// `HandleCraftSlot(entry, 41)` fire only on this edge.
    pub hovered: bool,
    /// The `ItemSlot.Draw` tint (`:75`): `entry.Available ? Color.White :
    /// DisabledSlotColor`.
    pub tint: [u8; 4],
}

/// The base walk's hover gate (`UIDynamicItemCollection.cs:53`):
/// `base.IsMouseHovering && itemSlotHitbox.Contains(value) &&
/// !PlayerInput.IgnoreMouseInterface`, where `value` is
/// `UserInterface.ActiveInstance.MousePosition.ToPoint()` — the mouse
/// truncated to ints, `Rectangle.Contains` inclusive-left/exclusive-right.
pub fn slot_hovering(
    element_hovering: bool,
    hitbox: [i32; 4],
    mouse: [f32; 2],
    ignore_mouse_interface: bool,
) -> bool {
    let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
    element_hovering
        && mx >= hitbox[0]
        && mx < hitbox[0] + hitbox[2]
        && my >= hitbox[1]
        && my < hitbox[1] + hitbox[3]
        && !ignore_mouse_interface
}

/// `ItemGrid.DrawSlot` (`NewCraftingUI.cs:56-76`). `selected_recipe_index`
/// is the parent's `_selectedRecipeIndex` (`:198`, `int?` — `None` is null,
/// which never equals an entry index, `:67`); `using_gamepad` +
/// `current_point` drive the `:60` arm (`PlayerInput.UsingGamepad &&
/// IsGridPoint(UILinkPointNavigator.CurrentPoint)`).
pub fn draw_slot(
    entry: &RecipeEntry,
    selected_recipe_index: Option<usize>,
    using_gamepad: bool,
    current_point: i32,
    hovering: bool,
) -> SlotDraw {
    // `int context = 41` (`:59`) is constant — the caller's draw context.
    let (grid_selection_highlight, gamepad_selected_highlight) =
        if using_gamepad && is_grid_point(current_point) {
            // `:62-63`: the grid overlay off, the gamepad shortcut rides hover.
            (false, hovering)
        } else {
            // `:67-68`: the overlay marks the selected recipe; shortcut off.
            (selected_recipe_index == Some(entry.index), false)
        };
    SlotDraw {
        grid_selection_highlight,
        gamepad_selected_highlight,
        hovered: hovering, // `:70-74`
        tint: if entry.available() {
            [255, 255, 255, 255] // `Color.White` (`:75`)
        } else {
            DISABLED_SLOT_COLOR
        },
    }
}

/// The draw tint as the renderer's `[f32; 4]` (`ItemSlot.Draw`'s `drawColor`).
pub fn slot_tint(entry: &RecipeEntry) -> [f32; 4] {
    color::tint(if entry.available() {
        [255, 255, 255, 255]
    } else {
        DISABLED_SLOT_COLOR
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ctor + `Available` (`NewCraftingUI.cs:24-40`): both positions
    /// start -1, `Available` is the `availableIndex >= 0` gate.
    #[test]
    fn entries_start_unavailable_until_placed() {
        let e = RecipeEntry::new(7);
        assert_eq!(e.available_index, -1);
        assert_eq!(e.grid_index, -1);
        assert!(!e.available());
        let mut placed = e;
        placed.available_index = 0;
        assert!(placed.available(), "index 0 is available (`>= 0`)");
        assert_eq!(placed.recipe().create, crate::craft::RECIPES[7].create);
    }

    /// `IsGridPoint` (`:760-767`): the half-open `[20100, 21000)` window.
    #[test]
    fn the_grid_point_window_is_half_open() {
        assert!(!is_grid_point(20099));
        assert!(is_grid_point(20100));
        assert!(is_grid_point(20999));
        assert!(!is_grid_point(21000));
        assert!(!is_grid_point(0));
    }

    /// `DrawSlot`'s two arms (`:60-69`) + the tint pick (`:75`): mouse mode
    /// marks the selected recipe on the grid overlay, gamepad mode moves the
    /// highlight to the hover-driven shortcut; unavailable recipes grey to
    /// (160,160,160,255).
    #[test]
    fn draw_slot_swaps_the_highlight_by_input_mode() {
        let mut e = RecipeEntry::new(3);
        e.available_index = 2;
        // Mouse arm: selected -> overlay on, shortcut off.
        let d = draw_slot(&e, Some(3), false, 20150, false);
        assert!(d.grid_selection_highlight);
        assert!(!d.gamepad_selected_highlight);
        assert_eq!(d.tint, [255, 255, 255, 255]);
        // Not selected (or null selection) -> overlay off.
        assert!(!draw_slot(&e, Some(4), false, 0, false).grid_selection_highlight);
        assert!(!draw_slot(&e, None, false, 0, false).grid_selection_highlight);
        // Gamepad arm inside the window: overlay OFF even when selected,
        // shortcut = hovering (`:62-63`).
        let g = draw_slot(&e, Some(3), true, 20150, true);
        assert!(!g.grid_selection_highlight);
        assert!(g.gamepad_selected_highlight);
        assert!(g.hovered);
        // Gamepad outside the window falls back to the mouse arm (`:60`).
        assert!(draw_slot(&e, Some(3), true, 21000, false).grid_selection_highlight);
        // Unavailable: the DisabledSlotColor grey, alpha 255 (`:228`).
        let u = RecipeEntry::new(3);
        assert_eq!(
            draw_slot(&u, None, false, 0, false).tint,
            [160, 160, 160, 255]
        );
        assert_eq!(
            slot_tint(&u),
            [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 1.0]
        );
    }

    /// The base walk's hover gate (`UIDynamicItemCollection.cs:53`): all
    /// three conjuncts, int-truncated mouse, exclusive right/bottom edges.
    #[test]
    fn hovering_needs_element_hover_containment_and_mouse_interface() {
        let hb = [100, 200, 44, 44];
        assert!(slot_hovering(true, hb, [100.9, 200.9], false));
        assert!(slot_hovering(true, hb, [143.9, 243.9], false));
        assert!(
            !slot_hovering(true, hb, [144.0, 220.0], false),
            "right edge excluded"
        );
        assert!(
            !slot_hovering(true, hb, [120.0, 244.0], false),
            "bottom edge excluded"
        );
        assert!(!slot_hovering(false, hb, [120.0, 220.0], false));
        assert!(
            !slot_hovering(true, hb, [120.0, 220.0], true),
            "IgnoreMouseInterface"
        );
    }

    /// W4-f23 deviation fix: `availableIndex = i` (`NewCraftingUI.cs:616`)
    /// counts the RAW `Main.availableRecipe` list, not the shown grid — with
    /// a filter active the two diverge (`:596-617`), and `Main.focusRecipe`
    /// rides the raw position (`HandleCraftSlot` `:514`, `:628`).
    #[test]
    fn available_position_counts_the_raw_list_not_the_grid() {
        // Raw availableRecipe = [7, 3, 12, 5]; a filter shows only [3, 5].
        let raw = [7usize, 3, 12, 5];
        let shown = [3usize, 5];
        // The shown entries' availableIndex values are their RAW positions.
        assert_eq!(available_position(&raw, shown[0]), 1, "not grid index 0");
        assert_eq!(available_position(&raw, shown[1]), 3, "not grid index 1");
        // Every raw entry maps to its own position (`:596-616`'s loop).
        for (i, &r) in raw.iter().enumerate() {
            assert_eq!(available_position(&raw, r), i as i32);
        }
        // A recipe outside the raw list keeps the ctor's -1 (`:598`) —
        // `Available` false, the DisabledSlotColor arm.
        assert_eq!(available_position(&raw, 99), -1);
        let mut e = RecipeEntry::new(99);
        e.available_index = available_position(&raw, 99);
        assert!(!e.available());
        assert_eq!(
            slot_tint(&e),
            [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 1.0]
        );
    }

    /// C0528 (`NewCraftingUI.cs:604-605`): `UpdateContents` resolves each raw
    /// recipe through the `_recipeListLookup[num]` index instead of a linear
    /// `recipes.iter().position` scan per element (O(R·A) per frame).
    #[test]
    fn a5_c0528_update_contents_uses_lookup_table() {
        let prod = include_str!("crafting_grid.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let body_at = prod
            .find("pub fn update_contents(")
            .expect("update_contents present");
        let body = &prod[body_at..];
        let body: String = body
            .lines()
            .take_while(|line| *line != "}")
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !body.contains("recipes.iter().position(|e| e.index == r)"),
            "no per-raw linear scan over recipes"
        );
        assert!(
            body.contains("lookup.get(&r)"),
            "uses the index → position lookup"
        );
        assert!(
            body.contains("fits.get(&r)"),
            "new_fits lookup is O(1) too"
        );

        // Behavioural parity: persistent entries stay (as unavailable when
        // lapsed), new entries append in first-seen order, only fits-true
        // new entries join `filtered`, duplicate raw entries restamp.
        let mut recipes = Vec::new();
        let mut filtered = Vec::new();
        update_contents(
            &mut recipes,
            &mut filtered,
            &[7, 3, 12, 5],
            &[(7, true), (3, false), (12, true), (5, true)],
        );
        assert_eq!(
            recipes.iter().map(|e| (e.index, e.available_index)).collect::<Vec<_>>(),
            vec![(7, 0), (3, 1), (12, 2), (5, 3)]
        );
        assert_eq!(filtered, vec![7, 12, 5]);

        // Second call: 12 and 5 lapse (stay, -1), 7/3 restamp, 99 is new.
        // Duplicate verdict rows keep the first verdict (false → not shown).
        update_contents(
            &mut recipes,
            &mut filtered,
            &[3, 7, 99, 7],
            &[(99, false), (99, true)],
        );
        assert_eq!(
            recipes.iter().map(|e| (e.index, e.available_index, e.available())).collect::<Vec<_>>(),
            vec![
                (7, 3, true),
                (3, 0, true),
                (12, -1, false),
                (5, -1, false),
                (99, 2, true),
            ]
        );
        assert_eq!(filtered, vec![7, 12, 5], "99's first verdict is false");

        // A later call marks 99 newly fitted and appends it to the grid list.
        update_contents(&mut recipes, &mut filtered, &[99], &[]);
        assert_eq!(filtered, vec![7, 12, 5], "no new entry, no new filter add");
        assert_eq!(recipes[4].available_index, 0);
        assert_eq!(recipes[0].available_index, -1);
    }

    /// C0980 — `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:610-614`)
    /// stamps `recipeEntry.gridIndex = _filteredRecipes.Count` when a newly
    /// seen recipe passes FitsFilter and joins the shown list; entries that
    /// do not fit keep the `RecipeEntry` ctor's -1 (`:30`).
    #[test]
    fn a5_c0980_update_contents_stamps_grid_index_on_filtered_insert() {
        let mut recipes = Vec::new();
        let mut filtered = Vec::new();
        update_contents(
            &mut recipes,
            &mut filtered,
            &[7, 3, 12, 5],
            &[(7, true), (3, false), (12, true), (5, true)],
        );
        assert_eq!(
            recipes
                .iter()
                .map(|e| (e.index, e.grid_index))
                .collect::<Vec<_>>(),
            vec![(7, 0), (3, -1), (12, 1), (5, 2)],
            "filtered inserts stamp grid_index; non-fitting keep -1"
        );
        assert_eq!(filtered, vec![7, 12, 5]);

        // Existing entries keep their original grid_index across updates; a
        // newly fitting entry takes the current filtered length.
        update_contents(&mut recipes, &mut filtered, &[99, 7], &[(99, true)]);
        assert_eq!(
            recipes.iter().find(|e| e.index == 99).unwrap().grid_index,
            3,
            "gridIndex = _filteredRecipes.Count before the append"
        );
        assert_eq!(
            recipes.iter().find(|e| e.index == 7).unwrap().grid_index,
            0
        );
        assert_eq!(
            recipes.iter().find(|e| e.index == 3).unwrap().grid_index,
            -1,
            "an entry that never fitted stays -1"
        );
        assert_eq!(filtered, vec![7, 12, 5, 99]);
    }
}
