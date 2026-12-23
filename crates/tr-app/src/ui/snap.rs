//! Snap points — the gamepad-navigation anchors of the retained UI
//! (`Terraria/UI/SnapPoint.cs` + `UIElement.SetSnapPoint`/`GetSnapPoint`/
//! `GetSnapPoints`, `UIElement.cs:128-149,277-289`).
//!
//! Screen-model ruling: same flat-table shape as `framework.rs` — the C#'s
//! `_snapPoint` field is an `Option<SnapPoint>` the caller stores per element id,
//! and `GetSnapPoints`'s tree walk (`:277-289`, self first then each child in
//! append order) is a pre-order walk over the flat table's `parent` links
//! (`framework::Element.parent`), which preserves the C# order because the flat
//! table preserves `Elements`' append order (`DrawChildren` `:160-166`).
//! The C# method is an **instance** one — it returns the subtree of the element
//! it is called on, not the whole forest — so the port takes that element's id
//! as `root` ([`get_snap_points`]); the whole-forest flatten is the separate
//! [`get_snap_points_all`].
//!
//! No gamepad consumer exists yet (`UILinkPointNavigator` is unported — research
//! 18 deviation 10); this is the anchor maths + collection order the navigator
//! will read, ported faithfully and pinned by hand-computed tests.

use std::collections::HashMap;

/// `Terraria/UI/SnapPoint.cs:7-39` — a named, id-tagged anchor on an element.
/// `Calculate` (`:27-31`) places it at
/// `dimensions.Position() + offset + anchor * (dimensions.Width, dimensions.Height)`
/// where `dimensions` is the element's `GetDimensions()` rect — the
/// margin-shrunk `_dimensions` box `uistate::resolve`/`resolve_with_margins`
/// return, NOT the inner (padded) rect.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapPoint {
    /// `SnapPoint.Name` (`SnapPoint.cs:9`).
    pub name: String,
    /// `SnapPoint.Id` (`:15`) — the navigator's global link id.
    pub id: i32,
    /// `_anchor` (`:11`) — fractions of the element's size, default (0.5, 0.5).
    pub anchor: [f32; 2],
    /// `_offset` (`:13`) — pixels added after the anchor, default (0, 0).
    pub offset: [f32; 2],
    /// `Position` (`:17`) — set by [`SnapPoint::calculate`].
    pub position: [f32; 2],
}

impl SnapPoint {
    /// `UIElement.SetSnapPoint` (`UIElement.cs:128-139`): the nullable
    /// `anchor`/`offset` parameters default to `new Vector2(0.5f)` and
    /// `Vector2.Zero` (`:130-137`) before the ctor (`SnapPoint.cs:19-25`).
    pub fn set(name: &str, id: i32, anchor: Option<[f32; 2]>, offset: Option<[f32; 2]>) -> Self {
        Self {
            name: name.to_string(),
            id,
            anchor: anchor.unwrap_or([0.5, 0.5]),
            offset: offset.unwrap_or([0.0, 0.0]),
            position: [0.0, 0.0],
        }
    }

    /// `SnapPoint.Calculate` (`SnapPoint.cs:27-31`) — `rect` is the element's
    /// `GetDimensions()` `(x, y, w, h)`. The addition order matches the C#
    /// expression: `Position() + _offset + _anchor * size`.
    pub fn calculate(&mut self, rect: [f32; 4]) {
        self.position = [
            rect[0] + self.offset[0] + self.anchor[0] * rect[2],
            rect[1] + self.offset[1] + self.anchor[1] * rect[3],
        ];
    }

    /// `SnapPoint.ThisIsAHackThatChangesTheSnapPointsInfo` (`SnapPoint.cs:33-38`)
    /// — re-anchors an existing point in place (the C# keeps `Name`).
    pub fn change_info(&mut self, anchor: [f32; 2], offset: [f32; 2], id: i32) {
        self.anchor = anchor;
        self.offset = offset;
        self.id = id;
    }
}

/// `UIElement.GetSnapPoint` (`UIElement.cs:141-149`): when a point is set it is
/// **recalculated on read** (`:146`), then returned; `None` when unset.
pub fn get_snap_point(point: &mut Option<SnapPoint>, rect: [f32; 4]) -> Option<&SnapPoint> {
    if let Some(p) = point.as_mut() {
        p.calculate(rect);
    }
    point.as_ref()
}

/// `UIElement.GetSnapPoints` (`UIElement.cs:277-289`) over the flat element
/// table, called on the element `root` — the C# method is an instance one
/// (`this`), so it returns *that* element's subtree, not the forest: the own
/// point first (`:280-283`), then each child's list in append order
/// (`:284-287`). The walk is pre-order DFS, so the result is exactly the C#'s
/// depth-first flatten of the subtree.
///
/// `rects` maps element id → `GetDimensions()` rect (an id absent from `rects`
/// falls back to that element's own `Element.rect`, the same outer box);
/// `points` maps element id → its `_snapPoint`.
pub fn get_snap_points(
    elements: &[super::framework::Element],
    root: u32,
    points: &[(u32, SnapPoint)],
    rects: &[(u32, [f32; 4])],
) -> Vec<SnapPoint> {
    let index = SnapIndex::new(elements, points, rects);
    let mut out = Vec::new();
    index.walk(root, &mut Vec::new(), &mut out);
    out
}

/// The whole-forest form of [`get_snap_points`]: every root of the flat table in
/// table order. Roots are `parent == None` rows plus the orphans — an element
/// whose `parent` id is not in the table, which no walk can reach. The C# cannot
/// have one (a `Parent` reference always points at a live element); a flat table
/// can, and dropping such a row would silently lose its snap point and subtree,
/// so it roots its own subtree exactly as `framework::bubble_chain` stops on the
/// same hazard (`framework.rs:185`).
pub fn get_snap_points_all(
    elements: &[super::framework::Element],
    points: &[(u32, SnapPoint)],
    rects: &[(u32, [f32; 4])],
) -> Vec<SnapPoint> {
    let index = SnapIndex::new(elements, points, rects);
    let mut out = Vec::new();
    let mut visited = Vec::new();
    for root in &index.roots {
        index.walk(*root, &mut visited, &mut out);
    }
    // A self-parent or parent cycle has no root; emit it in table order so a
    // malformed table cannot silently drop its rows.
    for element in elements {
        index.walk(element.id, &mut visited, &mut out);
    }
    out
}

/// The per-call index the walk reads: id → its point, its resolved rect and its
/// children in table (append) order, plus the table's roots. Built once in
/// `elements` order, so a duplicate id resolves first-wins and the child order
/// stays the C# `Elements` append order — the walk itself is then O(1) per node
/// instead of a fresh `iter().find` per node (a flat table is O(n) per lookup).
struct SnapIndex<'a> {
    points: HashMap<u32, &'a SnapPoint>,
    rects: HashMap<u32, [f32; 4]>,
    own_rects: HashMap<u32, [f32; 4]>,
    children: HashMap<u32, Vec<u32>>,
    roots: Vec<u32>,
}

impl<'a> SnapIndex<'a> {
    fn new(
        elements: &'a [super::framework::Element],
        points: &'a [(u32, SnapPoint)],
        rects: &[(u32, [f32; 4])],
    ) -> Self {
        let mut points_by_id: HashMap<u32, &'a SnapPoint> = HashMap::new();
        for (id, point) in points {
            points_by_id.entry(*id).or_insert(point);
        }
        let mut rects_by_id: HashMap<u32, [f32; 4]> = HashMap::new();
        for (id, rect) in rects {
            rects_by_id.entry(*id).or_insert(*rect);
        }
        let mut own_rects: HashMap<u32, [f32; 4]> = HashMap::new();
        for element in elements {
            own_rects.entry(element.id).or_insert(element.rect);
        }
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut roots = Vec::new();
        for element in elements {
            match element.parent {
                // `Parent != null` and the row is live: a child, in table order.
                Some(parent) if own_rects.contains_key(&parent) => {
                    children.entry(parent).or_default().push(element.id);
                }
                // `Parent == null` (a root), or a dangling parent id: unreachable
                // by any descendant walk, so it roots its own subtree.
                _ => roots.push(element.id),
            }
        }
        Self {
            points: points_by_id,
            rects: rects_by_id,
            own_rects,
            children,
            roots,
        }
    }

    /// `:280-283` — this element's point. `GetSnapPoint` (`:146`) always
    /// recalculates against the element's `GetDimensions()` rect: `rects`
    /// may override with a freshly-resolved layout, otherwise the element's
    /// own outer rect is that same `GetDimensions()` box (`Element.rect`).
    /// A point is only emitted once it has been calculated — pushing the
    /// clone without one would leak a stale `position` (default 0,0).
    fn walk(&self, id: u32, visited: &mut Vec<u32>, out: &mut Vec<SnapPoint>) {
        // C# walks the real `Elements` tree (cycles impossible); a flat table
        // can name a self-parent or cycle, so never re-enter an id (mirrors
        // `framework::bubble_chain`).
        if visited.contains(&id) {
            return;
        }
        visited.push(id);
        if let Some(point) = self.points.get(&id) {
            let rect = self
                .rects
                .get(&id)
                .copied()
                .or_else(|| self.own_rects.get(&id).copied());
            if let Some(rect) = rect {
                let mut point = (*point).clone();
                point.calculate(rect);
                out.push(point);
            }
        }
        // `:284-287` — the children in append order, each recursed.
        if let Some(children) = self.children.get(&id) {
            for child in children {
                self.walk(*child, visited, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::framework::Element;

    #[test]
    fn snap_calculate_is_position_plus_offset_plus_anchor_times_size() {
        // Hand-computed `SnapPoint.cs:30`: rect (100, 200, 80, 40),
        // anchor (0.25, 0.75), offset (3, -5):
        // x = 100 + 3 + 0.25*80 = 123; y = 200 + (-5) + 0.75*40 = 225.
        let mut p = SnapPoint::set("test", 7, Some([0.25, 0.75]), Some([3.0, -5.0]));
        p.calculate([100.0, 200.0, 80.0, 40.0]);
        assert_eq!(p.position, [123.0, 225.0]);
    }

    #[test]
    fn set_snap_point_defaults_to_the_centre_with_no_offset() {
        // `UIElement.cs:130-137`: null anchor -> (0.5, 0.5), null offset -> 0.
        let mut p = SnapPoint::set("centre", 1, None, None);
        assert_eq!(p.anchor, [0.5, 0.5]);
        assert_eq!(p.offset, [0.0, 0.0]);
        p.calculate([10.0, 20.0, 100.0, 50.0]);
        assert_eq!(p.position, [60.0, 45.0]);
    }

    #[test]
    fn get_snap_point_recalculates_on_read_and_is_none_when_unset() {
        // `UIElement.cs:141-149`: the read calculates against the CURRENT rect.
        let mut slot = Some(SnapPoint::set("btn", 2, None, None));
        let p = get_snap_point(&mut slot, [0.0, 0.0, 10.0, 10.0]).unwrap();
        assert_eq!(p.position, [5.0, 5.0]);
        let p = get_snap_point(&mut slot, [20.0, 0.0, 10.0, 10.0]).unwrap();
        assert_eq!(p.position, [25.0, 5.0]);
        let mut none: Option<SnapPoint> = None;
        assert!(get_snap_point(&mut none, [0.0; 4]).is_none());
    }

    #[test]
    fn get_snap_points_is_self_then_children_in_append_order() {
        // `UIElement.cs:277-289`: root point, then child 2's subtree, then
        // child 3 — depth-first, append order, elements without points skipped.
        let elements = [
            Element::hit([0.0, 0.0, 400.0, 400.0], 1),
            Element::child([0.0, 0.0, 100.0, 100.0], 2, 1),
            Element::child([0.0, 0.0, 100.0, 100.0], 3, 1),
            Element::child([0.0, 0.0, 10.0, 10.0], 4, 2),
        ];
        let points = vec![
            (1, SnapPoint::set("root", 10, None, None)),
            (4, SnapPoint::set("leaf", 40, None, None)),
            (3, SnapPoint::set("second", 30, None, None)),
        ];
        let rects = vec![
            (1, [0.0, 0.0, 400.0, 400.0]),
            (3, [100.0, 0.0, 100.0, 100.0]),
            (4, [10.0, 10.0, 10.0, 10.0]),
        ];
        let list = get_snap_points(&elements, 1, &points, &rects);
        assert_eq!(
            list.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![10, 40, 30]
        );
        // Each point was recalculated against its own rect (`:146`).
        assert_eq!(list[0].position, [200.0, 200.0]);
        assert_eq!(list[1].position, [15.0, 15.0]);
        assert_eq!(list[2].position, [150.0, 50.0]);
        // The whole-forest form of a well-formed table is that same flatten.
        let all = get_snap_points_all(&elements, &points, &rects);
        assert_eq!(
            all.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![10, 40, 30]
        );
    }

    #[test]
    fn get_snap_points_returns_only_the_subtree_it_is_called_on() {
        // `UIElement.cs:277-289` is an instance method: called on child 2 it
        // returns child 2's own point then its child 4 — not the root's point
        // and not sibling 3's.
        let elements = [
            Element::hit([0.0, 0.0, 400.0, 400.0], 1),
            Element::child([0.0, 0.0, 100.0, 100.0], 2, 1),
            Element::child([0.0, 0.0, 100.0, 100.0], 3, 1),
            Element::child([0.0, 0.0, 10.0, 10.0], 4, 2),
        ];
        let points = vec![
            (1, SnapPoint::set("root", 10, None, None)),
            (2, SnapPoint::set("card", 20, None, None)),
            (3, SnapPoint::set("second", 30, None, None)),
            (4, SnapPoint::set("leaf", 40, None, None)),
        ];
        let list = get_snap_points(&elements, 2, &points, &[]);
        assert_eq!(list.iter().map(|p| p.id).collect::<Vec<_>>(), vec![20, 40]);
        // A leaf is a one-element list; the forest form still sees every root.
        let leaf = get_snap_points(&elements, 4, &points, &[]);
        assert_eq!(leaf.iter().map(|p| p.id).collect::<Vec<_>>(), vec![40]);
        let all = get_snap_points_all(&elements, &points, &[]);
        assert_eq!(
            all.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![10, 20, 40, 30]
        );
    }

    #[test]
    fn an_element_with_a_dangling_parent_keeps_its_subtree() {
        // Not a C# shape — a `Parent` reference is always live there — but a
        // flat table can name an absent parent id. Such a row is reachable
        // neither from a `None` root nor from the (absent) parent, so the
        // forest walk must root it (`framework.rs:185` guards the same hazard);
        // before, it and its subtree were dropped silently.
        let elements = [
            Element::hit([0.0, 0.0, 400.0, 400.0], 1),
            Element::child([0.0, 0.0, 10.0, 10.0], 5, 9),
            Element::child([0.0, 0.0, 10.0, 10.0], 6, 5),
        ];
        let points = vec![
            (1, SnapPoint::set("root", 10, None, None)),
            (5, SnapPoint::set("orphan", 50, None, None)),
            (6, SnapPoint::set("orphan-leaf", 60, None, None)),
        ];
        let all = get_snap_points_all(&elements, &points, &[]);
        assert_eq!(
            all.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![10, 50, 60]
        );
        // Walking the real root still returns only the real root's subtree.
        let list = get_snap_points(&elements, 1, &points, &[]);
        assert_eq!(list.iter().map(|p| p.id).collect::<Vec<_>>(), vec![10]);
    }

    #[test]
    fn cyclic_parent_links_terminate_and_keep_their_points() {
        // A flat table can name a self-parent or a 2-cycle; C# `Parent`/`Elements`
        // is a tree and cannot. The walk mirrors `framework::bubble_chain`
        // (`framework.rs:185`): no infinite recursion, and a rootless cycle is
        // still emitted in table order instead of being dropped.
        let elements = [
            Element::child([0.0, 0.0, 10.0, 10.0], 2, 2),
            Element::child([0.0, 0.0, 10.0, 10.0], 3, 4),
            Element::child([0.0, 0.0, 10.0, 10.0], 4, 3),
        ];
        let points = vec![
            (2, SnapPoint::set("self", 20, None, None)),
            (3, SnapPoint::set("a", 30, None, None)),
            (4, SnapPoint::set("b", 40, None, None)),
        ];
        let self_walk = get_snap_points(&elements, 2, &points, &[]);
        assert_eq!(self_walk.iter().map(|p| p.id).collect::<Vec<_>>(), vec![20]);
        let cycle_walk = get_snap_points(&elements, 3, &points, &[]);
        assert_eq!(
            cycle_walk.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![30, 40]
        );
        let all = get_snap_points_all(&elements, &points, &[]);
        assert_eq!(
            all.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![20, 30, 40]
        );
    }

    #[test]
    fn the_hack_reanchors_in_place_and_keeps_the_name() {
        // `SnapPoint.cs:33-38`.
        let mut p = SnapPoint::set("keep", 1, None, None);
        p.change_info([1.0, 0.0], [2.0, 2.0], 99);
        assert_eq!(p.name, "keep");
        assert_eq!(p.id, 99);
        p.calculate([0.0, 0.0, 10.0, 10.0]);
        assert_eq!(p.position, [12.0, 2.0]);
    }
}
