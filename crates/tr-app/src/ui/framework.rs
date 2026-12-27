//! The `UIElement` hit order (`Terraria/UI/UIElement.cs:330-358`) — the
//! back-to-front child walk every screen's click table performs, ported once as
//! pure code over a flat element list.
//!
//! Screen-model ruling (plan §"Chosen Approach"): this is the **flat** case. The
//! C#'s recursion (`:347`, the hit child is walked again) is a no-op on the
//! port's screens — each screen's hit table is one flat list of rects — so the
//! recursion is not modelled and the flatten must preserve the C#'s *append*
//! order (`DrawChildren`'s `:164-170` draws in order; `GetElementAt` walks it
//! backwards, so the last-appended child wins a click). The declared-but-never-set
//! `PassThroughMouseInteraction` (`:45`, read at `:339`) has no port: no screen
//! relies on it in 1.4.5.8, so the first hit always wins.
//!
//! The **event bubble** (`UIElement.cs:420-552`) *is* modelled: every `On*`
//! handler in the C# raises its own delegate and then recurses into `Parent`
//! (`:426-429`, `:438-441`, …), and [`bubble_chain`] reproduces that walk over
//! the flat table's `parent` links. The leaf control therefore reaches its
//! container's handlers — the `UICharacterListItem`/`UIWorldListItem` button
//! rows bubbling to the card panel (`UICharacterListItem.cs:71-121`). Ancestor
//! `IsMouseHovering` is that same walk: `MouseOver` sets the flag and then
//! recurses (`:516-527`), so a hovered leaf makes every member of the chain
//! hovered.
//!
//! `IgnoresMouseInteraction` (`:43`) is modelled per element: the C#'s two
//! behavioural users (`UIWorldGenDebug.cs:851` disabled buttons, `:1322` the global
//! hide) are debug-screen territory, but the decorative users (labels inside
//! composite buttons, icon overlays — 50 sites under `GameContent/UI/`) are the
//! ported screens' shapes, so the flag is a first-class field here.

use super::in_rect_i32;

/// One clickable rect with the identity the pointer machine compares
/// (`UserInterface.InputPointerCache` holds element references; the port's ids are
/// the `u32` assigned here).
///
/// `UIElement.IgnoresMouseInteraction` (`UIElement.cs:43`): when set the element is
/// invisible to `GetElementAt` but still drawn — the decorative/child overlays the
/// C# marks this way (`UIBestiaryEntryIcon.cs:24`, `GroupOptionButton.cs:179`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    /// The element's outer rect (`GetDimensions`, `UIElement.cs:391-394`).
    pub rect: [f32; 4],
    /// The identity the pointer machine's `LastDown`/`LastClicked` compare.
    pub id: u32,
    /// `IgnoresMouseInteraction` (`UIElement.cs:43`).
    pub ignores_mouse: bool,
    /// `UIElement.Parent` (`UIElement.cs:89`) — the ancestor a raised event
    /// bubbles to (`:426-429`). `None` is the C#'s `Parent == null` (a root or
    /// a flat element), where the recursion stops.
    pub parent: Option<u32>,
    /// The view rect of the ancestor `UIList` this element sits in — the list's
    /// inner dimensions (`UIElement.GetViewCullingArea`, `:365-368`, which
    /// `UIInnerList` overrides to `Parent.GetDimensions().ToRectangle()`,
    /// `UIList.cs:34-37`).
    ///
    /// It bounds the element twice, exactly as the C# does:
    /// * **hit** — `GetElementAt` only descends into a child whose ancestors
    ///   contain the point (`:333-347`), so a row scrolled past the list's bottom
    ///   edge is unreachable;
    /// * **pixels** — the same rect is the `OverflowHidden` scissor
    ///   (`:226-241`, `ClipStack`), so a row straddling the edge is half-painted.
    ///
    /// `None` is an element outside a list (a screen's root-level buttons).
    pub viewport: Option<[f32; 4]>,
}

impl Element {
    /// A plain clickable element (`IgnoresMouseInteraction == false`, no
    /// parent — the flat rows the screens have always used).
    pub fn hit(rect: [f32; 4], id: u32) -> Self {
        Self {
            rect,
            id,
            ignores_mouse: false,
            parent: None,
            viewport: None,
        }
    }

    /// A child of the element `parent` (`UIElement.Parent`) — the four
    /// `UICharacterListItem`/`UIWorldListItem` buttons under their card panel
    /// (`UICharacterListItem.cs:71-121`), so a click on one bubbles to the card.
    pub fn child(rect: [f32; 4], id: u32, parent: u32) -> Self {
        Self {
            rect,
            id,
            ignores_mouse: false,
            parent: Some(parent),
            viewport: None,
        }
    }

    /// [`Element::hit`] inside a `UIList`'s viewport (`Element.viewport`).
    pub fn row(rect: [f32; 4], id: u32, viewport: [f32; 4]) -> Self {
        Self {
            rect,
            id,
            ignores_mouse: false,
            parent: None,
            viewport: Some(viewport),
        }
    }

    /// [`Element::child`] inside a `UIList`'s viewport.
    pub fn row_child(rect: [f32; 4], id: u32, parent: u32, viewport: [f32; 4]) -> Self {
        Self {
            rect,
            id,
            ignores_mouse: false,
            parent: Some(parent),
            viewport: Some(viewport),
        }
    }

    /// `UIElement.ContainsPoint` (`:360-363`) — the int-truncated
    /// `Rectangle.Contains` (`_dimensions.ToRectangle()` + `(int)mouse`),
    /// inclusive left/top and exclusive right/bottom edges.
    pub fn contains_point(&self, point: glam::Vec2) -> bool {
        in_rect_i32(point, self.rect)
    }

    /// Whether `GetElementAt` can reach this element at `point`: the element's
    /// own rect and its list's viewport must both contain it (the ancestor
    /// containment `:333-347` performs on the way down).
    pub fn hit_at(&self, point: glam::Vec2) -> bool {
        self.contains_point(point)
            && self
                .viewport
                .is_none_or(|view| in_rect_i32(point, view))
    }
}

/// `UIElement.GetElementAt` (`UIElement.cs:330-358`), the flat case: the children
/// are walked **back to front** (`for (num = Elements.Count - 1; num >= 0; num--)`,
/// `:333`), an `IgnoresMouseInteraction` element and its whole subtree are skipped
/// (`:336`: the C# never enters the ignored child, so its descendants are
/// unreachable), and the first hit wins — the C#'s `break` on
/// `!PassThroughMouseInteraction` (`:339-341`), which every element satisfies
/// because the flag is never set.
///
/// The C# recursion (`:347`) descends only through a child that contains the
/// point, and each level re-tests its own `ContainsPoint` (`:353-357`), so a row out
/// of its list's view is unreachable however large its rect — [`Element::hit_at`]
/// carries that ancestor test for a flat table.
///
/// Returns the winning element's id, exactly the object reference the C# returns
/// (`pointer.InputPointerCache.LastDown`/`LastClicked` compare it).
pub fn get_element_at(elements: &[Element], point: glam::Vec2) -> Option<u32> {
    for element in elements.iter().rev() {
        if element.ignores_mouse || has_ignored_ancestor(elements, element) {
            continue;
        }
        if element.hit_at(point) {
            return Some(element.id);
        }
    }
    None
}

/// `UIElement.GetElementAt` (`UIElement.cs:336`) skips an
/// `IgnoresMouseInteraction` child before recursing (`:347`), so the flag hides
/// the element's whole subtree. In the flat table that is the `parent` chain:
/// a descendant of an ignored element is unreachable. The walk is bounded by
/// `elements.len()` (a dangling or cyclic `parent` link just stops it, as in
/// [`bubble_chain`]).
fn has_ignored_ancestor(elements: &[Element], element: &Element) -> bool {
    let mut current = element.parent;
    for _ in 0..elements.len() {
        let Some(parent) = current else {
            return false;
        };
        let Some(parent_element) = elements.iter().find(|e| e.id == parent) else {
            return false;
        };
        if parent_element.ignores_mouse {
            return true;
        }
        current = parent_element.parent;
    }
    false
}

/// `UIElement`'s child→parent event bubble (`UIElement.cs:420-552`): each `On*`
/// handler raises its own delegate and then, while `Parent != null`, recurses
/// into the parent (`:426-429`'s `this.Parent.LeftMouseDown(evt)`, `:438-441`
/// `LeftMouseUp`, `:450-453` `LeftClick`, `:462-465` `LeftDoubleClick`,
/// `:474-477`/`:486-489`/`:498-501` the right button, `:523-526` `MouseOver`,
/// `:536-539` `MouseOut`, `:548-551` `ScrollWheel`). This returns the ordered id
/// chain the event is raised on — `hit` first, then each ancestor up to the
/// root — so a caller can run the leaf handler and then the container handlers
/// the C# would have reached.
///
/// The walk is bounded by `elements.len()` and stops on a parent id that is not
/// in `elements` or on a repeat: the C# cannot loop (a `Parent` reference always
/// points at a live element), but a malformed flat table must not hang.
pub fn bubble_chain(elements: &[Element], hit: u32) -> Vec<u32> {
    let mut chain = vec![hit];
    let mut current = hit;
    for _ in 0..elements.len() {
        let Some(parent) = elements
            .iter()
            .find(|e| e.id == current)
            .and_then(|e| e.parent)
        else {
            break;
        };
        // A `Parent` reference always points at a live element in the C#; a
        // flat table can dangle or cycle, so require the parent to exist and be
        // new before stepping.
        if chain.contains(&parent) || !elements.iter().any(|e| e.id == parent) {
            break;
        }
        chain.push(parent);
        current = parent;
    }
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    use glam::Vec2;

    const NEW: u32 = 1;
    const BACK: u32 = 2;
    const CARD_0: u32 = 3;

    #[test]
    fn dw_2_1_back_to_front_the_last_appended_element_wins() {
        // `UIElement.cs:333-341`: the reverse walk means the *last* child in the
        // list takes the click wherever two rects overlap — the C#'s `break` on
        // the first hit.
        let overlapping = [Element::hit([0.0, 0.0, 100.0, 100.0], CARD_0), Element::hit(
            [0.0, 0.0, 100.0, 100.0],
            BACK,
        )];
        assert_eq!(get_element_at(&overlapping, Vec2::new(50.0, 50.0)), Some(BACK));
        // Empty and a miss.
        assert_eq!(get_element_at(&[], Vec2::new(10.0, 10.0)), None);
        assert_eq!(get_element_at(&overlapping, Vec2::new(150.0, 10.0)), None);
    }

    #[test]
    fn dw_2_1_ignores_mouse_is_invisible_to_the_hit_but_still_addressable() {
        // `:336` — the element is skipped, so the element behind it takes the click.
        let elements = [
            Element::hit([0.0, 0.0, 100.0, 100.0], CARD_0),
            Element {
                rect: [0.0, 0.0, 100.0, 100.0],
                id: NEW,
                ignores_mouse: true,
                parent: None,
                viewport: None,
            },
        ];
        assert_eq!(get_element_at(&elements, Vec2::new(50.0, 50.0)), Some(CARD_0));
        // An `Ignores`-only list has no hit at all (`:349-351`'s tail, reached
        // through the flat flavour: nothing left to return).
        assert_eq!(
            get_element_at(
                &[Element {
                    rect: [0.0, 0.0, 100.0, 100.0],
                    id: NEW,
                    ignores_mouse: true,
                    parent: None,
                    viewport: None,
                }],
                Vec2::new(50.0, 50.0)
            ),
            None
        );
    }

    #[test]
    fn a08_0327_ignored_element_hides_its_whole_subtree() {
        // `UIElement.cs:336-347`: the C# never enters an `IgnoresMouseInteraction`
        // child, so its descendants cannot be hit either.
        let panel = Element {
            ignores_mouse: true,
            ..Element::hit([0.0, 0.0, 100.0, 100.0], 10)
        };
        let button = Element::child([0.0, 0.0, 100.0, 100.0], 11, 10);
        let label = Element::child([10.0, 10.0, 20.0, 20.0], 12, 11);
        let behind = Element::hit([0.0, 0.0, 100.0, 100.0], 13);
        let table = [behind, panel, button, label];
        assert_eq!(get_element_at(&table, Vec2::new(50.0, 50.0)), Some(13));
        assert_eq!(get_element_at(&table, Vec2::new(15.0, 15.0)), Some(13));
        // Without the ignored ancestor the child and grandchild stay clickable.
        let live = [
            Element::hit([0.0, 0.0, 100.0, 100.0], 10),
            Element::child([0.0, 0.0, 100.0, 100.0], 11, 10),
            Element::child([10.0, 10.0, 20.0, 20.0], 12, 11),
        ];
        assert_eq!(get_element_at(&live, Vec2::new(15.0, 15.0)), Some(12));
        // A malformed parent cycle terminates instead of hanging.
        let cyclic = [
            Element::child([0.0, 0.0, 100.0, 100.0], 20, 21),
            Element::child([0.0, 0.0, 100.0, 100.0], 21, 20),
        ];
        assert_eq!(get_element_at(&cyclic, Vec2::new(50.0, 50.0)), Some(21));
    }

    #[test]
    fn dw_2_1_a_zero_sized_rect_is_never_a_hit() {
        // `Rectangle.Contains` on a degenerate rect: the inclusive left/top still
        // matches the corner, the exclusive right/bottom does not — so a
        // zero-width/height rect can only be hit at no point.
        let zero_w = Element::hit([10.0, 20.0, 0.0, 50.0], NEW);
        assert!(!zero_w.contains_point(Vec2::new(10.0, 40.0)));
        let zero_h = Element::hit([10.0, 20.0, 50.0, 0.0], BACK);
        assert!(!zero_h.contains_point(Vec2::new(20.0, 20.0)));
    }

    #[test]
    fn dw_2_1_the_edges_follow_rectangle_contains() {
        // `in_rect`'s contract, asserted through the element: inclusive left/top,
        // exclusive right/bottom.
        let e = Element::hit([10.0, 20.0, 40.0, 60.0], NEW);
        assert!(e.contains_point(Vec2::new(10.0, 20.0)));
        assert!(e.contains_point(Vec2::new(49.9, 79.9)));
        assert!(!e.contains_point(Vec2::new(50.0, 40.0)));
        assert!(!e.contains_point(Vec2::new(30.0, 80.0)));
    }

    /// `UIElement.ContainsPoint` is `_dimensions.ToRectangle().Contains(
    /// Point((int)mouse))` (`UIElement.cs:360-363`, `CalculatedStyle.cs:17`):
    /// every component truncates to int before the compare.
    #[test]
    fn w5_contains_point_truncates_the_rect_and_the_pointer() {
        let e = Element::hit([10.2, 20.7, 40.4, 60.9], NEW);
        // Rect becomes (10, 20, 40, 60) → 10..50 × 20..80; 49.9/79.9 → 49/79.
        assert!(e.contains_point(Vec2::new(49.9, 79.9)));
        assert!(!e.contains_point(Vec2::new(50.0, 30.0)));
        // 9.9 truncates to 9, left of the truncated x=10.
        assert!(!e.contains_point(Vec2::new(9.9, 30.0)));
    }

    #[test]
    fn dw_2_1_a_row_outside_its_list_viewport_is_unreachable() {
        // `GetElementAt` descends only through a child whose ancestors contain
        // the point (`UIElement.cs:333-347`) — the `UIList`'s inner rect is that
        // bound (`UIInnerList.ContainsPoint` is `true`, but the list itself is
        // the contain-test at the level above, and `GetViewCullingArea`
        // (`UIList.cs:34-37`) is the same rect).
        let list = [100.0, 100.0, 200.0, 50.0]; // 100..300 x 100..150
        let table = [
            // A row straddling the bottom edge: top 140, 96 tall.
            Element::row([100.0, 140.0, 200.0, 96.0], 1, list),
            // A row fully past it: top 200.
            Element::row([100.0, 200.0, 200.0, 96.0], 2, list),
            // A root-level button outside any list.
            Element::hit([400.0, 100.0, 50.0, 20.0], 3),
        ];
        // Inside the list, above the edge: the straddling row is hit.
        assert_eq!(get_element_at(&table, Vec2::new(150.0, 145.0)), Some(1));
        // Below the edge (inside the phantom row's rect but past the viewport).
        assert_eq!(get_element_at(&table, Vec2::new(150.0, 160.0)), None);
        // The root-level button is not bounded by any viewport.
        assert_eq!(get_element_at(&table, Vec2::new(420.0, 110.0)), Some(3));
        // `hit_at` says the same thing directly.
        assert!(table[0].hit_at(Vec2::new(150.0, 145.0)));
        assert!(!table[0].hit_at(Vec2::new(150.0, 160.0)));
        assert!(!table[1].hit_at(Vec2::new(150.0, 210.0)));
    }

    #[test]
    fn the_event_bubble_is_the_hit_element_then_its_ancestors() {
        // `UIElement.cs:420-430` etc.: each `On*` raises its own delegate and
        // then recurses into `Parent` while `Parent != null`.
        let table = [
            Element::hit([0.0, 0.0, 400.0, 400.0], 1), // the card panel (a root)
            Element::child([10.0, 10.0, 20.0, 20.0], 2, 1), // a button under the card
            Element::child([40.0, 10.0, 20.0, 20.0], 3, 2), // a label under the button
        ];
        // A leaf button's event reaches its panel and beyond (`:426-429`).
        assert_eq!(bubble_chain(&table, 3), vec![3, 2, 1]);
        assert_eq!(bubble_chain(&table, 2), vec![2, 1]);
        // A flat element (no parent) raises only on itself (`:426`'s false arm).
        assert_eq!(bubble_chain(&table, 1), vec![1]);
        // The same chain *is* the ancestor-`IsMouseHovering` set: `MouseOver`
        // sets the flag then recurses (`:516-527`), so hovering 3 hovers 2 and 1.
        assert!(bubble_chain(&table, 3).contains(&1));
    }

    #[test]
    fn the_event_bubble_stops_at_a_missing_parent_and_cannot_cycle() {
        // A parent id absent from the table: the C# cannot produce this (a
        // `Parent` reference is never stale), but the walk must not dangle.
        let dangling = [Element::child([0.0, 0.0, 10.0, 10.0], 7, 999)];
        assert_eq!(bubble_chain(&dangling, 7), vec![7]);
        // A malformed cycle must terminate.
        let cyclic = [
            Element::child([0.0, 0.0, 10.0, 10.0], 4, 5),
            Element::child([0.0, 0.0, 10.0, 10.0], 5, 4),
        ];
        assert_eq!(bubble_chain(&cyclic, 4), vec![4, 5]);
    }

    #[test]
    fn dw_2_3_a_double_click_needs_the_same_element_both_times() {
        // The pointer machine's element identity feeds `InputPointerCache.
        // LastClicked` (`UserInterface.cs:236`): a second press on a *different*
        // id is a plain press, never a double-click.
        let mut machine = crate::ui::pointer::PointerState::default();
        use crate::ui::pointer::{PointerButton, PointerEvent};
        let press = |m: &mut crate::ui::pointer::PointerState, t, id| {
            m.press(t, PointerButton::Left, Some(id))
        };
        let release = |m: &mut crate::ui::pointer::PointerState, t, id| {
            m.release(t, PointerButton::Left, Some(id))
        };
        // Click card 0.
        assert_eq!(press(&mut machine, 1000.0, CARD_0), Some(PointerEvent::Down));
        assert_eq!(release(&mut machine, 1050.0, CARD_0), Some(PointerEvent::Click));
        // A press on a *different* element inside the window is a plain
        // MouseDown — and, per `:236`, it does not clear `LastClicked`, but it
        // *does* move `LastTimeDown` forward (`:241`), so the window is measured
        // from the most recent press of either element.
        assert_eq!(press(&mut machine, 1200.0, BACK), Some(PointerEvent::Down));
        // Release outside BACK (the pointer is over card 0): the bare MouseUp,
        // not a click — `LastClicked` stays card 0 and `LastTimeDown` stays the
        // 1200 press, so the 550 ms window below is measured from it
        // (`UserInterface.cs:236/:241/:250-255`; a second press without this
        // release is a no-op edge).
        assert_eq!(release(&mut machine, 1250.0, CARD_0), Some(PointerEvent::Up));
        // 550 ms past that press: outside the window, card 0 is a MouseDown.
        assert_eq!(press(&mut machine, 1750.0, CARD_0), Some(PointerEvent::Down));
        // A fresh click then a same-element press inside the window doubles.
        assert_eq!(release(&mut machine, 1800.0, CARD_0), Some(PointerEvent::Click));
        assert_eq!(press(&mut machine, 1900.0, CARD_0), Some(PointerEvent::DoubleClick));
    }
}
