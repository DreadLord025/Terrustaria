//! `DungeonBounds` (`GameContent/Generation/Dungeon/DungeonBounds.cs:8-353`)
//! — the clamped, hitbox-cached rectangle the dual-dungeon dither snake
//! paints into and the potential-dungeon bounds queries read.
//!
//! W4-f24 lane B (the gated `Dual Dungeons Dither Snake` pass,
//! `WorldGen.cs:14755`). The C# clamps every bound setter to the world
//! margins (`Left`/`Right` to `[10, maxTilesX-10]`, `Top`/`Bottom` to
//! `[10, maxTilesY-10]`, `:53-99`) and caches a `Rectangle` hitbox on
//! `SetBounds`/`CalculateHitbox` (`:265-272/:326-338`); `Hitbox` returns
//! `Rectangle.Empty` until a hitbox exists (`:21-31`). The port carries the
//! world size on the struct (the C# reads the `Main.maxTilesX/Y` statics)
//! and keeps the `Option<Rect>` hitbox so the "no hitbox yet" arms
//! (`Contains`/`ContainsWithFluff`/`Intersects`, `:149-200`) stay faithful.
//!
//! Only the members the snake family + `CreatePotentialDungeonBounds` /
//! `InAnyPotentialDungeonBounds` call are ported; the line-intersection
//! helpers (`IntersectsWithLineThreePointCheck`, `:202-233`) and
//! `RandomPointInBounds` (`:103-106`) have no consumer in this lane and
//! stay out (cited skip).
//!
//! Wired (B6 landed): pure geometry, no RNG draw, no tile write — both
//! classic world-hash pins stay; the `a == b` halves are untouched.

use super::snake_math::clamp_i;

/// `Microsoft.Xna.Framework.Rectangle` — the integer hitbox the bounds
/// cache. XNA's `Right = X + Width`, `Bottom = Y + Height` (exclusive);
/// `Contains` is `Left <= x < Right && Top <= y < Bottom`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const EMPTY: Rect = Rect { x: 0, y: 0, width: 0, height: 0 };

    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rect { x, y, width, height }
    }

    pub fn left(&self) -> i32 {
        self.x
    }
    pub fn top(&self) -> i32 {
        self.y
    }
    pub fn right(&self) -> i32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    /// `Rectangle.Contains(int, int)` — the half-open XNA test.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }

    /// `Rectangle.Union` (`DungeonControlLine.Paint(Rectangle)` builds the
    /// per-line paint box from two 1×1 rects, `DungeonControlLine.cs:223`).
    pub fn union(a: Rect, b: Rect) -> Rect {
        let left = a.left().min(b.left());
        let top = a.top().min(b.top());
        let right = a.right().max(b.right());
        let bottom = a.bottom().max(b.bottom());
        Rect::new(left, top, right - left, bottom - top)
    }

    /// `Rectangle.Intersect` — XNA's exact early-out: `<=` at the edges
    /// (touching rects give `Empty`), but a zero-area rect strictly inside
    /// the other keeps its degenerate overlap (`Rect::new(left, top, 0, h)`,
    /// which is not `Rect::EMPTY`).
    pub fn intersect(a: Rect, b: Rect) -> Rect {
        if a.right() <= b.left()
            || b.right() <= a.left()
            || a.bottom() <= b.top()
            || b.bottom() <= a.top()
        {
            return Rect::EMPTY;
        }
        let left = a.left().max(b.left());
        let top = a.top().max(b.top());
        let right = a.right().min(b.right());
        let bottom = a.bottom().min(b.bottom());
        Rect::new(left, top, right - left, bottom - top)
    }

    /// `Rectangle.Intersects` — XNA's strict-edge AABB test: no requirement
    /// that either rect has non-zero width/height (`value.X < X + Width &&
    /// X < value.X + value.Width && value.Y < Y + Height && Y < value.Y +
    /// value.Height`).
    pub fn intersects(a: Rect, b: Rect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    /// `Rectangle.Inflate(int, int)` — grow by the amount on every side;
    /// XNA clamps a negative resulting width/height to 0.
    pub fn inflate(&self, h: i32, v: i32) -> Rect {
        Rect::new(
            self.x - h,
            self.y - v,
            (self.width + 2 * h).max(0),
            (self.height + 2 * v).max(0),
        )
    }
}

/// `DungeonBounds` (`DungeonBounds.cs:8-353`). `max_x`/`max_y` are the
/// `Main.maxTilesX/Y` the C# setters clamp against.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DungeonBounds {
    max_x: i32,
    max_y: i32,
    bounds_left: i32,
    bounds_right: i32,
    bounds_top: i32,
    bounds_bottom: i32,
    hitbox: Option<Rect>,
}

impl DungeonBounds {
    /// `new DungeonBounds()` — the C# field initialisers are all zero and
    /// `_hitbox` is null (`DungeonBounds.cs:11-19`).
    pub fn new(max_x: i32, max_y: i32) -> Self {
        DungeonBounds {
            max_x,
            max_y,
            bounds_left: 0,
            bounds_right: 0,
            bounds_top: 0,
            bounds_bottom: 0,
            hitbox: None,
        }
    }

    /// `DungeonBounds.Hitbox` (`:21-31`) — `Rectangle.Empty` until set.
    pub fn hitbox(&self) -> Rect {
        self.hitbox.unwrap_or(Rect::EMPTY)
    }

    /// `DungeonBounds.HasHitbox()` (`:235-238`).
    pub fn has_hitbox(&self) -> bool {
        self.hitbox.is_some()
    }

    /// `X`/`Y`/`Width`/`Height` (`:33-39`).
    pub fn x(&self) -> i32 {
        self.bounds_left
    }
    pub fn y(&self) -> i32 {
        self.bounds_top
    }
    pub fn width(&self) -> i32 {
        self.bounds_right - self.bounds_left
    }
    pub fn height(&self) -> i32 {
        self.bounds_bottom - self.bounds_top
    }

    /// `Left`/`Right`/`Top`/`Bottom` getters (`:53-99`).
    pub fn left(&self) -> i32 {
        self.bounds_left
    }
    pub fn right(&self) -> i32 {
        self.bounds_right
    }
    pub fn top(&self) -> i32 {
        self.bounds_top
    }
    pub fn bottom(&self) -> i32 {
        self.bounds_bottom
    }

    /// `Left` setter (`:59-62`) — clamp to `[10, maxTilesX-10]`.
    pub fn set_left(&mut self, v: i32) {
        self.bounds_left = clamp_i(v, 10, self.max_x - 10);
    }
    /// `Right` setter (`:71-74`).
    pub fn set_right(&mut self, v: i32) {
        self.bounds_right = clamp_i(v, 10, self.max_x - 10);
    }
    /// `Top` setter (`:83-86`) — clamp to `[10, maxTilesY-10]`.
    pub fn set_top(&mut self, v: i32) {
        self.bounds_top = clamp_i(v, 10, self.max_y - 10);
    }
    /// `Bottom` setter (`:95-98`).
    pub fn set_bottom(&mut self, v: i32) {
        self.bounds_bottom = clamp_i(v, 10, self.max_y - 10);
    }

    /// `SetBounds(int, int, int, int)` (`:265-272`) — the C# sets Left,
    /// Right, Top, Bottom in that order, then `CalculateHitbox`.
    pub fn set_bounds(&mut self, min_x: i32, min_y: i32, max_x: i32, max_y: i32) {
        self.set_left(min_x);
        self.set_right(max_x);
        self.set_top(min_y);
        self.set_bottom(max_y);
        self.calculate_hitbox();
    }

    /// `CalculateHitbox()` (`:326-338`) — the degenerate-width/height
    /// bumps (`Right <= Left -> Left+1`, `Bottom <= Top -> Top+1`) run
    /// BEFORE the hitbox is built, and they mutate the stored bounds. The
    /// C# writes `this.Right`/`this.Bottom`, i.e. through the clamping
    /// setters, so at the world margin the bump is clamped back (width 0).
    pub fn calculate_hitbox(&mut self) -> Rect {
        if self.bounds_right <= self.bounds_left {
            self.set_right(self.bounds_left + 1);
        }
        if self.bounds_bottom <= self.bounds_top {
            self.set_bottom(self.bounds_top + 1);
        }
        let r = Rect::new(self.x(), self.y(), self.width(), self.height());
        self.hitbox = Some(r);
        r
    }

    /// `Inflate(int)` (`:108-111`) — `SetBounds(Left-a, Top-a, Right+a,
    /// Bottom+a)` (re-clamps + rebuilds the hitbox).
    pub fn inflate(&mut self, amount: i32) {
        let (l, t, r, b) = (self.left(), self.top(), self.right(), self.bottom());
        self.set_bounds(l - amount, t - amount, r + amount, b + amount);
    }

    /// `Contains(int, int)` (`:175-182`) — false until a hitbox exists.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        match self.hitbox {
            Some(h) => h.contains(x, y),
            None => false,
        }
    }

    /// `DungeonBounds.Intersects(Rectangle)` (`:193-200`) — false until a
    /// hitbox exists, then XNA `Rectangle.Intersects` ([`Rect::intersects`]);
    /// a zero-width clamped hitbox still intersects a rect it lies inside.
    pub fn intersects(&self, rect: Rect) -> bool {
        match self.hitbox {
            Some(h) => Rect::intersects(h, rect),
            None => false,
        }
    }

    /// `ContainsWithFluff(int, int, int)` (`:149-161`) — fluff 0 delegates
    /// to `Contains`; otherwise the hitbox is inflated by the fluff.
    pub fn contains_with_fluff(&self, x: i32, y: i32, fluff: i32) -> bool {
        if fluff == 0 {
            return self.contains(x, y);
        }
        match self.hitbox {
            Some(h) => h.inflate(fluff, fluff).contains(x, y),
            None => false,
        }
    }

    /// `Reset()` (`:340-347`) — null the hitbox and reset the bounds. The
    /// C# assigns `this.Left = 0; …` through the clamping setters, so all
    /// four become 10 (the `[10, max-10]` clamp); the hitbox stays `None`.
    pub fn reset(&mut self) {
        self.hitbox = None;
        self.set_left(0);
        self.set_right(0);
        self.set_top(0);
        self.set_bottom(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bound setters clamp to the world margins and `CalculateHitbox`
    /// bumps a degenerate rect (`DungeonBounds.cs:53-99/:326-338`).
    #[test]
    fn w4_f24_bounds_clamp_and_hitbox_bump() {
        let mut b = DungeonBounds::new(4200, 1200);
        // Out-of-range setters clamp to [10, max-10].
        b.set_left(-50);
        b.set_right(99999);
        b.set_top(-5);
        b.set_bottom(99999);
        assert_eq!((b.left(), b.right(), b.top(), b.bottom()), (10, 4190, 10, 1190));
        // No hitbox until SetBounds/CalculateHitbox.
        assert!(!b.has_hitbox());
        assert_eq!(b.hitbox(), Rect::EMPTY);
        assert!(!b.contains(100, 100));
        b.set_bounds(100, 200, 300, 400);
        assert!(b.has_hitbox());
        assert_eq!(b.hitbox(), Rect::new(100, 200, 200, 200));
        assert!(b.contains(100, 200));
        assert!(!b.contains(300, 400)); // half-open right/bottom
        // Degenerate width/height bump to +1 (CalculateHitbox :328-335).
        let mut d = DungeonBounds::new(4200, 1200);
        d.set_bounds(100, 200, 100, 200);
        assert_eq!(d.right(), 101);
        assert_eq!(d.bottom(), 201);
        assert_eq!(d.hitbox(), Rect::new(100, 200, 1, 1));
    }

    /// `ContainsWithFluff` inflates the hitbox; fluff 0 delegates to
    /// `Contains` (`DungeonBounds.cs:149-161`).
    #[test]
    fn w4_f24_contains_with_fluff_inflates() {
        let mut b = DungeonBounds::new(4200, 1200);
        b.set_bounds(100, 100, 200, 200);
        assert!(b.contains_with_fluff(150, 150, 0));
        assert!(!b.contains_with_fluff(205, 150, 0));
        assert!(b.contains_with_fluff(205, 150, 10));
        assert!(!b.contains_with_fluff(215, 150, 10));
        // A bounds with no hitbox never contains, even with fluff.
        let empty = DungeonBounds::new(4200, 1200);
        assert!(!empty.contains_with_fluff(150, 150, 10));
    }

    /// `Rect.Union`/`Intersect`/`Inflate` — the paint-box maths
    /// (`DungeonControlLine.cs:223-225`).
    #[test]
    fn w4_f24_rect_union_intersect_inflate() {
        let a = Rect::new(0, 0, 1, 1);
        let b = Rect::new(10, 10, 1, 1);
        let u = Rect::union(a, b);
        assert_eq!(u, Rect::new(0, 0, 11, 11));
        let inflated = u.inflate(5, 5);
        assert_eq!(inflated, Rect::new(-5, -5, 21, 21));
        let clip = Rect::new(2, 2, 4, 4);
        assert_eq!(Rect::intersect(inflated, clip), clip);
        // Disjoint -> Empty.
        assert_eq!(Rect::intersect(a, b), Rect::EMPTY);
    }

    /// XNA `Rectangle.Intersects` has no positive-area requirement, so a
    /// zero-width hitbox strictly inside a rect still overlaps it — the case
    /// the old `Rect::intersect(..) != Rect::EMPTY` substitute lost (the
    /// caller now uses `DungeonBounds::intersects`). `DungeonBounds.Intersects`
    /// checks the hitbox exists (`DungeonBounds.cs:193-200`).
    #[test]
    fn c3254_xna_intersects_accepts_zero_area_rects() {
        let outer = Rect::new(100, 200, 50, 50);
        let zero_w = Rect::new(120, 210, 0, 10);
        let zero_h = Rect::new(110, 220, 10, 0);
        assert!(Rect::intersects(outer, zero_w));
        assert!(Rect::intersects(zero_w, outer));
        assert!(Rect::intersects(outer, zero_h));
        // Shared edge is not an overlap (strict `<` on both sides).
        assert!(!Rect::intersects(outer, Rect::new(150, 200, 10, 10)));
        // XNA `Intersect` keeps a zero-area overlap strictly inside `outer`.
        assert_eq!(Rect::intersect(outer, zero_w), Rect::new(120, 210, 0, 10));
        assert_eq!(Rect::intersect(outer, zero_h), Rect::new(110, 220, 10, 0));
        // Touching edges early-out to `Empty` (XNA `<=`), like `Intersects`.
        assert_eq!(Rect::intersect(outer, Rect::new(150, 200, 10, 10)), Rect::EMPTY);
        // A clamped degenerate hitbox (width 0 at the world margin: `Left =
        // max-10` makes `CalculateHitbox`'s `Right = Left+1` clamp back,
        // `:53-99`/`:326-338`) still intersects its containing rect.
        let mut d = DungeonBounds::new(4200, 1200);
        d.set_left(4190);
        d.set_right(4190);
        d.set_top(200);
        d.set_bottom(300);
        d.calculate_hitbox();
        assert_eq!(d.right(), 4190);
        assert_eq!(d.hitbox().width, 0, "left == max-10 clamp keeps width 0");
        assert!(d.intersects(Rect::new(4180, 190, 20, 30)));
        assert!(!d.intersects(Rect::new(4190, 190, 20, 30)), "x=4190 is the right edge");
        // No hitbox -> false even for an overlapping rect.
        let none = DungeonBounds::new(4200, 1200);
        assert!(!none.intersects(outer));
    }
}
