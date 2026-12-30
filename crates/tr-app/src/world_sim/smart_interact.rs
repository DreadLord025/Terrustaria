//! The smart-interact tile-targeting lookup — `Player.SmartInteractLookup`
//! (`Player.cs:17475-17499`) + `SmartInteractSystem.RunQuery`
//! (`GameContent/ObjectInteractions/SmartInteractSystem.cs:31-61`) + the
//! `TileSmartInteractCandidateProvider`
//! (`TileSmartInteractCandidateProvider.cs:63-480`), the feed of
//! `Main.SmartInteractTileCoords`/`…Selected` (`Main.cs:2217-2219`) that
//! `render/tile_outlines.rs`'s highlight-area gate reads.
//!
//! W4-g86 wiring seam 1. The landed smart-cursor lane
//! (`tr_core::smart_cursor`, `SmartCursorHelper.SmartCursorLookup`) is the
//! TOOL lookup (`Main.SmartCursorX/Y` re-point); this module is the OTHER
//! half of the `Player.cs:25627-25628` pair — the interactable-object scan
//! that fills the outline lists. It runs right after the smart-cursor
//! re-point in `world_sim/editing.rs` (the port's `Player.Update` seam).
//!
//! ## Census (what feeds vs what outlines)
//!
//! `FillPotentialTargetTiles` (`:359-480`) admits: campfires (215),
//! `Recipe.TileUsedInRecipes` (the recipe stations incl. the altar 26 and
//! the `TileCountsAs`-inherited 77/133/134/302/304/355/699/17/96),
//! `CountsAsWaterForCrafting` (172/207), the 57-id literal switch
//! (`:385-444`) and the six conditional ids (chairs 15 / toilets 497 within
//! 40 px of the player's feet, LihzahrdAltar 237 with item 1293,
//! SnowballLauncher 212 with item 949, Sundial 356 / Moondial 663 off
//! cooldown). `ProvideCandidate` (`:76-357`) then sizes each target through
//! the big type switch (`:115-289`), anchors it at its top-left cell and
//! fills the point lists. Every one of the 95 `HasOutlines` ids
//! (`TileID.cs:277`) has BOTH a feed arm and a size arm — the census found
//! no orphan outline tile; the five sized-but-not-outlined ids (14 Tables,
//! 469 Tables2, 491 VoidVault, 573 TatteredWoodSign, 597 TeleportationPylon)
//! feed the interact machinery but draw no outline (491/597 have their own
//! selection glow in `render/pylons.rs`).
//!
//! ## The provider chain + the vote (re-verified with all providers live)
//!
//! `SmartInteractSystem.RunQuery` (`SmartInteractSystem.cs:31-61`) runs the
//! providers in PRIORITY order — Potion-of-Return, Projectile, NPC, Tile
//! (`:15-18`) — collects every candidate, BREAKS the loop on a
//! `DistanceFromCursor == 0f` candidate (`:46-49`), then votes with a
//! STRICT `>` (`:55`): the FIRST (highest-priority) candidate wins ties.
//! The earlier "the tile candidate always wins" note held only while the
//! other three providers were unported. With them live:
//! * a zero-distance potion/proj/NPC win short-circuits the chain BEFORE
//!   the tile provider runs — the outline lists stay EMPTY that tick;
//! * a non-zero NPC/proj/potion win still lets the tile provider fill the
//!   lists, but the winner's `WinCandidacy` never sets the interaction
//!   rect (it stays −1 from `ClearSelfAndPrepareForCheck`), so
//!   `InSmartCursorHighlightArea`'s rect gate refuses every cell — the
//!   outlines are suppressed exactly as in the C#.
//!
//! ## Deliberate state (documented in ANALYSIS "The smart-interact feed")
//!
//! * The Potion-of-Return provider ports the gate hitbox + the vote, and the
//!   RETURN-leg interaction (`PotionOfReturnGateInteractionChecker` →
//!   `DoPotionOfReturnReturnToOriginalUsePosition`, `Teleport` style 8 + `65`)
//!   is [`try_interact_potion_gate`] (A09-0036), wired into the sim's
//!   right-press chain because the port has no in-world gate renderer. The
//!   projectile provider's interactable kinds (the flying
//!   piggy bank 525, the void lens 734, Chester 960, the Palworld/ClayPot
//!   minions) have no ported spawners yet, so its list is empty in
//!   practice — the scan is live and faithful either way. Grappling hooks
//!   are NOT interactable (`Projectile.IsInteractable`'s 10-id switch,
//!   `Projectile.cs:80583-80601`, has no hook id).
//! * Gamepad arms PARKED (no gamepad UI in the port):
//!   `UILinkPointNavigator.InUse` / `PlayerInput.UsingGamepad &&
//!   Main.HoveringOverAnNPC` (`Player.cs:17478-17481`'s selected-clear),
//!   `ShowGamepadHints` (`:17482`'s gate + `:17490`'s
//!   `DemandOnlyZeroDistanceTargets`), the tile provider's strict
//!   zero-distance arm (`TileSmartInteractCandidateProvider.cs:339-347`,
//!   `num3/num4` fed by `flag3` `:303-307`) and its
//!   `SmartInteractShowingFake` win (`:44-47`), the NPC/proj providers'
//!   `DemandOnlyZeroDistanceTargets && !flag` refusals
//!   (`NPCSmartInteractCandidateProvider.cs:67-70`,
//!   `ProjectileSmartInteractCandidateProvider.cs:68-71`). With the
//!   gamepad state false the lookup gates on `Main.SmartCursorIsUsed`
//!   alone (the runtime `smart_cursor_used`) and every provider runs its
//!   full-interaction arm.
//! * `Main.hideUI` is `App::hide_ui` (`app/mod.rs:1331`, the F11 toggle):
//!   `InSmartCursorHighlightArea` refuses while it is set (`Main.cs:4161`),
//!   and the outline/pylon passes pass it through (`frame/draw.rs`).
//! * `Main.DrawSmartInteract` (`Main.cs:47900-47931`, the aimed-cell
//!   MagicPixel marker) has NO call site anywhere in the 1.4.5.8
//!   decompile — dead code, deliberately not ported.
//! * RNG census: ZERO draws — the whole scan is integer/float maths.

use crate::app::App;
use tr_core::smart_cursor::in_tile_bounds;
use tr_core::tiledata as td;
use tr_core::World;

/// `Main.SmartInteractTileCoords`/`…Selected` + the interaction rect + the
/// genuine/fake flags (`Main.cs:2217-2227`, `ClearSmartInteract`
/// `:49392-49400`). The lists keep insertion order (the C# `List<Point>`);
/// membership is order-irrelevant, duplicates never enter (`:321`).
#[derive(Default)]
pub(crate) struct SmartInteractState {
    /// `Main.SmartInteractTileCoords` (`Main.cs:2217`).
    pub coords: Vec<(i32, i32)>,
    /// `Main.SmartInteractTileCoordsSelected` (`Main.cs:2219`).
    pub selected: Vec<(i32, i32)>,
    /// `Main.TileInteractionLX/LY/HX/HY` (`Main.cs:2221-2227`), −1 when
    /// nothing won (`ClearSelfAndPrepareForCheck` `:67-70`).
    pub lx: i32,
    pub ly: i32,
    pub hx: i32,
    pub hy: i32,
    /// `Main.SmartInteractX/Y` (`WinCandidacy` `:42-43`), −1 idle.
    pub aimed_x: i32,
    pub aimed_y: i32,
    /// `Main.SmartInteractShowingGenuine/Fake` (`:44-51`).
    pub showing_genuine: bool,
    pub showing_fake: bool,
    /// `Main.CurrentFrameFlags.HadAnActiveInteractableProjectile`
    /// (`Main.cs:101`): raised by the 525/734/960 AI arms
    /// (`Projectile.cs:33623`/`:53055`/`:59159`) during the projectile pass,
    /// cleared at `UpdateWorld_Projectiles`' head (`Main.cs:18280`) and read
    /// by the NEXT player tick (`Player.cs:23308`). Written by
    /// `world_sim/projectiles.rs::update_projectiles` (A05-0163).
    pub had_active_interactable_projectile: bool,
    /// `Main.SmartInteractNPC` (`Main.cs:2211`, the NPC provider's
    /// `WinCandidacy`, `NPCSmartInteractCandidateProvider.cs:16`): the
    /// winning town NPC's index (the port's `Vec<Npc>` index — the C#
    /// `Main.npc` slot), −1 idle.
    pub npc: i32,
    /// `Main.SmartInteractProj` (`Main.cs:2213`,
    /// `ProjectileSmartInteractCandidateProvider.cs:16`): the winning
    /// interactable projectile's pool slot, −1 idle.
    pub proj: i32,
    /// `Main.SmartInteractPotionOfReturn` (`Main.cs:2215`,
    /// `PotionOfReturnSmartInteractCandidateProvider.cs:13`).
    pub potion_of_return: bool,
    /// `Main.SmartCursorShowing` (`Main.cs:2197`): set true by
    /// `SmartCursorHelper.SmartCursorLookup` when a tool step claims a cell
    /// (`SmartCursorHelper.cs:161`), cleared at the lookup's head (`:63`).
    /// The tool-target feed for `Main.DrawSmartCursor`.
    pub smart_cursor_showing: bool,
    /// `Main.SmartCursorX/Y` (`Main.cs:2199-2201`): the lookup's claimed cell
    /// (`SmartCursorHelper.cs:159-160`), valid while
    /// [`Self::smart_cursor_showing`].
    pub smart_cursor_x: i32,
    pub smart_cursor_y: i32,
}

impl SmartInteractState {
    /// `Main.ClearSmartInteract` (`Main.cs:49392-49400`) — the flags, the
    /// NPC/proj picks and both lists. The interaction rect is NOT cleared
    /// here (the C# clears it in `ClearSelfAndPrepareForCheck` /
    /// `DrawCursor` only); `SmartInteractPotionOfReturn` is NOT cleared
    /// here either (only the potion provider's clear touches it, `:25-28`).
    pub fn clear_smart_interact(&mut self) {
        self.showing_genuine = false;
        self.showing_fake = false;
        self.npc = -1;
        self.proj = -1;
        self.coords.clear();
        self.selected.clear();
    }

    /// `TileSmartInteractCandidateProvider.ClearSelfAndPrepareForCheck`
    /// (`:63-74`) + the other providers' clears folded into the one
    /// `RunQuery.Clear` call (`SmartInteractSystem.cs:22-29`): the aimed
    /// cell + the rect to −1, both lists empty, the potion flag false
    /// (`PotionOfReturnSmartInteractCandidateProvider.cs:25-28`). The
    /// NPC/proj picks are already −1 from `ClearSmartInteract`.
    fn clear_self_and_prepare(&mut self) {
        self.aimed_x = -1;
        self.aimed_y = -1;
        self.lx = -1;
        self.hx = -1;
        self.ly = -1;
        self.hy = -1;
        self.potion_of_return = false;
        self.coords.clear();
        self.selected.clear();
    }
}

/// `ProvideCandidate`'s size switch (`TileSmartInteractCandidateProvider.cs:115-289`):
/// `(width, height, frameY-stride padding)` in tiles; the padding `num11`
/// defaults to 2 and the stride is `18 * height + padding` (`:300`).
/// `None` = the type has no arm (`num7 == 0 || num8 == 0` skip, `:295`).
/// The campfire override (`:290-294`) forces (3, 2) with the default 2.
pub(crate) fn interact_tile_size(kind: u16) -> Option<(i32, i32, i32)> {
    // `:290-294` — the campfire set override (215, `TileID.cs:407`) runs
    // BEFORE the zero-check (`:295`): 215 has no switch arm, the override
    // is what sizes it.
    if td::SET_CAMPFIRES.has(kind) {
        return Some((3, 2, 2));
    }
    let (w, h, pad) = match kind {
        136 | 144 | 494 => (1, 1, 0),
        216 | 338 => (1, 2, 2),
        15 | 497 => (1, 2, 4),
        10 => (1, 3, 0),
        388 | 389 => (1, 5, 2),
        16 | 18 | 29 | 134 | 387 => (2, 1, 2),
        21 | 55 | 85 | 94 | 96 | 97 | 125 | 132 | 172 | 287 | 335 | 386 | 411 | 425 | 441
        | 467 | 468 | 573 | 621 | 622 => (2, 2, 2),
        79 | 139 | 510 | 511 => (2, 2, 0),
        11 | 356 | 410 | 470 | 480 | 509 | 657 | 658 | 663 | 720 | 721 | 725 => (2, 3, 0),
        207 => (2, 4, 0),
        104 => (2, 5, 2),
        88 => (3, 1, 0),
        14 | 17 | 26 | 77 | 86 | 89 | 114 | 133 | 217 | 218 | 237 | 377 | 469 => (3, 2, 2),
        106 | 220 | 228 | 243 | 247 | 283 | 300 | 301 | 302 | 303 | 304 | 305 | 306 | 307
        | 308 | 355 | 412 | 499 => (3, 3, 2),
        354 | 455 | 491 | 733 => (3, 3, 0),
        487 => (4, 2, 0),
        212 => (4, 3, 2),
        209 => (4, 3, 0),
        101 | 102 | 463 | 475 | 597 => (3, 4, 2),
        699 => (4, 4, 2),
        464 => (5, 4, 2),
        _ => return None,
    };
    Some((w, h, pad))
}

/// `Entity.Hitbox` (`Entity.cs:171-176`): `new Rectangle((int)position.X,
/// (int)position.Y, width, height)` — the top-left truncated to int pixels
/// (`(int)` truncates toward zero, the same as Rust `as i32`).
fn hitbox_origin(x: f32, y: f32) -> (f32, f32) {
    ((x as i32) as f32, (y as i32) as f32)
}

/// `Utils.ClosestPointInRect` (`Utils.cs:1645-1665`): the point clamped
/// into the rect `[x, x+w] × [y, y+h]` (the Right/Bottom edges are
/// INCLUSIVE — `Rectangle.Right = X + Width`).
fn closest_point_in_rect(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32) -> (f32, f32) {
    let cx = if px < x {
        x
    } else if px > x + w {
        x + w
    } else {
        px
    };
    let cy = if py < y {
        y
    } else if py > y + h {
        y + h
    } else {
        py
    };
    (cx, cy)
}

/// `Rectangle.Distance(Vector2)` (`Utils.cs:1548-1583`): 0 when the point
/// is inside (`FloatIntersect`, `:998-1005`), the axis gap when it shares
/// the rect's X or Y span, else the corner `Vector2.Distance`. The rect
/// is `(x, y, w, h)` with the inclusive Right/Bottom edges.
fn rect_distance(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32) -> f32 {
    let (right, bottom) = (x + w, y + h);
    // `FloatIntersect` — the point is a 0×0 rect.
    if !(x > px || y > py || right < px || bottom < py) {
        return 0.0;
    }
    if px >= x && px <= right {
        return if py < y { y - py } else { py - bottom };
    }
    if py >= y && py <= bottom {
        return if px < x { x - px } else { px - right };
    }
    let (cx, cy) = if px < x {
        if py < y { (x, y) } else { (x, bottom) }
    } else if py < y {
        (right, y)
    } else {
        (right, bottom)
    };
    ((cx - px).powi(2) + (cy - py).powi(2)).sqrt()
}

/// `TileReachCheckSettings.Simple.GetTileRegion`
/// (`DataStructures/TileReachCheckSettings.cs:53-62`, TB = 0): the CURRENT
/// `Player.tileRangeX/Y` capped at the 20-tile `TileReachLimit`
/// (`:16-20` Simple, `:28-51` GetRanges), the truncation/ceil tile box.
/// Returns `(lx, ly, hx, hy)`.
pub(crate) fn simple_tile_region(p: &crate::player::Player) -> (i32, i32, i32, i32) {
    let rx = (p.tile_range_x() as i32).min(tr_core::smart_cursor::SIMPLE_TILE_REACH_LIMIT);
    let ry = (p.tile_range_y() as i32).min(tr_core::smart_cursor::SIMPLE_TILE_REACH_LIMIT);
    let lx = (p.x / 16.0) as i32 - rx;
    let hx = ((p.x + p.width) / 16.0).ceil() as i32 - 1 + rx;
    let ly = (p.y / 16.0) as i32 - ry;
    let hy = ((p.y + p.height) / 16.0).ceil() as i32 - 1 + ry;
    (lx, ly, hx, hy)
}

/// One provider's candidate (`ISmartInteractCandidate`): the distance
/// that ranks it in `RunQuery`'s vote + the `WinCandidacy` payload. The
/// four C# `ReusableCandidate` classes fold into this enum.
enum Candidate {
    /// `PotionOfReturnSmartInteractCandidateProvider.ReusableCandidate`.
    PotionOfReturn { dist: f32 },
    /// `ProjectileSmartInteractCandidateProvider.ReusableCandidate`.
    Projectile { dist: f32, slot: i32 },
    /// `NPCSmartInteractCandidateProvider.ReusableCandidate`.
    Npc { dist: f32, index: i32 },
    /// `TileSmartInteractCandidateProvider.ReusableCandidate` — the rect
    /// is ALREADY padded ±10 by `Reuse` (`:352` passes `settings.LX-10`
    /// …), `WinCandidacy` (`:52-55`) subtracts/adds 10 AGAIN (the C#
    /// double-pad, kept verbatim).
    Tile { dist: f32, ax: i32, ay: i32, lx: i32, ly: i32, hx: i32, hy: i32 },
}

impl Candidate {
    /// `ISmartInteractCandidate.DistanceFromCursor`.
    fn distance(&self) -> f32 {
        match *self {
            Candidate::PotionOfReturn { dist }
            | Candidate::Projectile { dist, .. }
            | Candidate::Npc { dist, .. }
            | Candidate::Tile { dist, .. } => dist,
        }
    }

    /// `ISmartInteractCandidate.WinCandidacy` — the per-provider writes.
    fn win(self, state: &mut SmartInteractState) {
        match self {
            // `PotionOfReturnSmartInteractCandidateProvider.cs:11-15`.
            Candidate::PotionOfReturn { .. } => {
                state.potion_of_return = true;
                state.showing_genuine = true;
            }
            // `ProjectileSmartInteractCandidateProvider.cs:14-18`.
            Candidate::Projectile { slot, .. } => {
                state.proj = slot;
                state.showing_genuine = true;
            }
            // `NPCSmartInteractCandidateProvider.cs:14-18`.
            Candidate::Npc { index, .. } => {
                state.npc = index;
                state.showing_genuine = true;
            }
            // `TileSmartInteractCandidateProvider.cs:40-56` — the
            // strict/fake arm is the parked gamepad zero-distance win.
            Candidate::Tile { ax, ay, lx, ly, hx, hy, .. } => {
                state.aimed_x = ax;
                state.aimed_y = ay;
                state.showing_genuine = true;
                state.lx = lx - 10;
                state.ly = ly - 10;
                state.hx = hx + 10;
                state.hy = hy + 10;
            }
        }
    }
}

/// `PotionOfReturnHelper.TryGetGateHitbox` (`PotionOfReturnHelper.cs:7-17`):
/// the home position + (0, −21) centred 24×40 rect
/// (`Utils.CenteredRectangle`, `Utils.cs:961-964` — the `(int)` truncation).
/// `None` when no comeback point is recorded.
fn potion_gate_hitbox(p: &crate::player::Player) -> Option<(f32, f32, f32, f32)> {
    let (hx, hy) = p.potion_of_return_home_position?;
    Some(((hx - 12.0) as i32 as f32, (hy - 21.0 - 20.0) as i32 as f32, 24.0, 40.0))
}

/// `PotionOfReturnSmartInteractCandidateProvider.ProvideCandidate`
/// (`:30-47`): the gate hitbox's closest point to the mouse, its distance
/// and its tile — refused when the tile leaves the scan region. Runs
/// regardless of `FullInteraction` (the C# has no such gate here).
fn provide_potion_candidate(
    p: &crate::player::Player,
    mouse: (f32, f32),
    lx: i32,
    ly: i32,
    hx: i32,
    hy: i32,
) -> Option<Candidate> {
    let (x, y, w, h) = potion_gate_hitbox(p)?;
    let (cx, cy) = closest_point_in_rect(x, y, w, h, mouse.0, mouse.1);
    let dist = ((cx - mouse.0).powi(2) + (cy - mouse.1).powi(2)).sqrt();
    // `:39-42` — `vector.ToTileCoordinates()` (`Utils.cs:1891-1894`).
    let (tx, ty) = ((cx as i32) >> 4, (cy as i32) >> 4);
    if tx < lx || tx > hx || ty < ly || ty > hy {
        return None;
    }
    Some(Candidate::PotionOfReturn { dist })
}

/// `PotionOfReturnGateInteractionChecker` (`PotionOfReturnGateInteractionChecker.cs:7-31`)
/// + the `ReturnGatePlayerRenderer.DrawReturnGateInWorld` call
/// (`ReturnGatePlayerRenderer.cs:38-59`): the return gate's hover effect and
/// right-press interaction (`AHoverInteractionChecker.AttemptInteraction`,
/// `AHoverInteractionChecker.cs:16-68`). The C# runs this from the local
/// player's draw pass; the port has no in-world gate renderer, so it runs in
/// the sim's right-press chain (`editing.rs::item_use_arms`, the
/// `try_petting` draw→sim deviation). Returns true when the fresh press was
/// consumed (`PerformInteraction` → `DoPotionOfReturnReturnToOriginalUsePosition`);
/// hover-only ticks refresh `no_throw` / the 4870 cursor icon and return false.
pub(crate) fn try_interact_potion_gate(
    app: &mut App,
    mouse: (f32, f32),
    press_edge: bool,
) -> bool {
    let Some(p) = app.player.as_ref() else {
        return false;
    };
    // `PotionOfReturnHelper.TryGetGateHitbox` (`:7-17`) — `:41-44` of the
    // renderer returns early with no home position.
    let Some((gx, gy, gw, gh)) = potion_gate_hitbox(p) else {
        return false;
    };
    // `:18-22` — the hitbox's closest point to `player.Center`, tiled, inside
    // `IsInTileInteractionRange(point.X, point.Y, Simple)` (the live region).
    let (pcx, pcy) = p.center();
    let (cx, cy) = closest_point_in_rect(gx, gy, gw, gh, pcx, pcy);
    let (tx, ty) = ((cx as i32) >> 4, (cy as i32) >> 4);
    let (lx, ly, hx, hy) = simple_tile_region(p);
    if !in_tile_bounds(tx, ty, lx, ly, hx, hy) {
        return false;
    }
    // `:23-24` — `Hitbox.Contains(v.ToPoint())` (`Main.MouseWorld`; `ToPoint`
    // truncates to int, XNA `Contains` is half-open on Right/Bottom).
    let (mx, my) = (mouse.0 as i32, mouse.1 as i32);
    let (gxi, gyi) = (gx as i32, gy as i32);
    let hover = mx >= gxi && mx < gxi + gw as i32 && my >= gyi && my < gyi + gh as i32;
    // `:25-31` — `AttemptOverridingHoverStatus` returns true while
    // `Main.SmartInteractPotionOfReturn` (`PotionOfReturnGateInteractionChecker.cs:9-12`);
    // `flag2 &= !player.lastMouseInterface`.
    let selectable = (hover || app.smart_interact.potion_of_return) && !app.last_mouse_interface;
    if !selectable {
        return false;
    }
    // `:42-45` — `DoHoverEffect` only when the cursor is inside the hitbox:
    // `noThrow = 2`, `cursorItemIconEnabled = true`, `cursorItemIconID = 4870`.
    if hover {
        app.no_throw = 2;
        app.cursor_item_icon_enabled = true;
        app.cursor_item_icon_id = 4870;
        if let Some(p) = app.player.as_mut() {
            p.cursor_item_icon_enabled = true;
        }
    }
    // `:50-51` — `ShouldBlockInteraction` = `BlockInteractionWithProjectiles != 0`;
    // `Main.mouseRight && Main.mouseRightRelease`.
    if !press_edge || app.block_interaction_with_projectiles != 0 {
        return false;
    }
    // `:53-57` — consume the press (`mouseRightRelease = false`,
    // `tileInteractAttempted/tileInteractionHappened = true`,
    // `releaseUseTile = false`) then `PerformInteraction`.
    app.drop_right_edge = false;
    app.ui_right_release_latch = false;
    app.place_released = false;
    if let Some(p) = app.player.as_mut() {
        p.tile_interaction_happened = true;
    }
    crate::recall_teleport::do_potion_of_return_return_to_original_use_position(app);
    true
}

/// `Player.UpdateNearbyInteractableProjectilesList` (`Player.cs:23304-23321`)
/// + `IsProjectileInteractableAndInInteractionRange` (`:23323-23339`): the
/// per-tick interactable-projectile list the projectile provider reads
/// (`GetListOfProjectilesToInteractWithHack`, `:32203-32206`).
/// `CurrentFrameFlags.HadAnActiveInteractableProjectile` is raised by
/// exactly three AI arms — aiStyle 97's flying piggy bank 525
/// (`Projectile.cs:33623`, the only `aiStyle = 97` kind, `:5993-5997`),
/// `AI_154_VoidLens` 734 (`:53055`) and `AI_026`'s Chester 960 arm
/// (`:59157-59161`) — and reset at the projectile pass head
/// (`Main.cs:18280`). A05-0163: the flag is stored on
/// [`SmartInteractState::had_active_interactable_projectile`] by
/// `world_sim/projectiles.rs::update_projectiles` (the projectile pass runs
/// after the player pass, so the next player tick sees the previous pass's
/// flag, not a live-pool rescan). The Palworld/ClayPot minions ARE
/// `IsInteractable` (`:80583-80601`) but raise no flag — the C# quirk the
/// stored flag keeps.
fn update_interactable_projectiles(app: &App) -> Vec<i32> {
    let mut out = Vec::new();
    if !app.smart_interact.had_active_interactable_projectile {
        return out;
    }
    let Some(p) = app.player.as_ref() else { return out };
    let (pcx, pcy) = p.center();
    let (lx, ly, hx, hy) = simple_tile_region(p);
    for (i, q) in app.projectiles.slots().iter().enumerate() {
        if !q.active || !projectile_is_interactable(q.kind) {
            continue;
        }
        // `:23333` — the hitbox's closest point to the player
        // centre, tiled, gated by the Simple reach region (UNCLAMPED —
        // `IsInTileInteractionRange` `:32320-32324` reads GetTileRegion
        // directly, not the lookup's 10-tile-clamped settings).
        let (qx, qy) = hitbox_origin(q.pos.x, q.pos.y);
        let (cx, cy) = closest_point_in_rect(qx, qy, q.w, q.h, pcx, pcy);
        let (tx, ty) = ((cx as i32) >> 4, (cy as i32) >> 4);
        if in_tile_bounds(tx, ty, lx, ly, hx, hy) {
            out.push(i as i32);
        }
    }
    out
}

/// `Projectile.IsInteractable` (`Projectile.cs:80583-80601`): the 10-id
/// switch — FlyingPiggyBank 525, VoidLens 734, ChesterPet 960, the
/// Palworld minions 1093/1094/1098/1112/1113/1123 and ClayPotMinion 1118
/// (`ProjectileID.cs:1502`/`:1920`/`:2372`/`:2688`). NO grappling
/// hook id — hooks are not smart-interact candidates.
fn projectile_is_interactable(kind: u16) -> bool {
    matches!(kind, 525 | 734 | 960 | 1093 | 1094 | 1098 | 1112 | 1113 | 1118 | 1123)
}

/// `ProjectileSmartInteractCandidateProvider.ProvideCandidate` (`:34-79`):
/// the closest interactable projectile to the mouse over the prebuilt
/// list; a zero-distance hit breaks the scan (`:59-65`). The
/// `DemandOnlyZeroDistanceTargets && !flag` refusal (`:68-71`) is the
/// parked gamepad arm. `FullInteraction` is true (mouse mode).
fn provide_projectile_candidate(app: &App, mouse: (f32, f32), list: &[i32]) -> Option<Candidate> {
    let mut best: Option<(i32, f32)> = None;
    for &slot in list {
        let Some(q) = app.projectiles.slots().get(slot as usize) else { continue };
        if !q.active {
            continue;
        }
        let (qx, qy) = hitbox_origin(q.pos.x, q.pos.y);
        let d = rect_distance(qx, qy, q.w, q.h, mouse.0, mouse.1);
        // `:54` — the strict `>` re-read of the stored best: FIRST wins ties.
        if best.is_none_or(|(_, bd)| bd > d) {
            best = Some((slot, d));
        }
        if d == 0.0 {
            best = Some((slot, 0.0));
            break;
        }
    }
    best.map(|(slot, dist)| Candidate::Projectile { dist, slot })
}

/// `NPCSmartInteractCandidateProvider.ProvideCandidate` (`:34-78`): the
/// closest town NPC whose hitbox intersects the Simple WORLD region
/// (`DataStructures/TileReachCheckSettings.cs:70-79` — the tile region ×16 with the
/// +15 Right/Bottom corrections, UNCLAMPED); a zero-distance hit breaks
/// the scan (`:58-64`). The `!flag` gamepad refusal (`:67-70`) is parked.
/// `FullInteraction` is true (mouse mode, `Player.cs:17491`).
fn provide_npc_candidate(app: &App, mouse: (f32, f32)) -> Option<Candidate> {
    let p = app.player.as_ref()?;
    let (tlx, tly, thx, thy) = simple_tile_region(p);
    // `GetWorldRegion` (`:62-71`): `Rectangle(LX*16, LY*16, HX*16+15 -
    // LX*16, HY*16+15 - LY*16)`.
    let (rx, ry) = (tlx as f32 * 16.0, tly as f32 * 16.0);
    let (rw, rh) = ((thx - tlx) as f32 * 16.0 + 15.0, (thy - tly) as f32 * 16.0 + 15.0);
    let mut best: Option<(i32, f32)> = None;
    for (i, n) in app.npcs.iter().enumerate() {
        // `:50` — `active && townNPC && Hitbox.Intersects(worldRegion)`.
        // The port's `hp > 0` is `active`; `is_town_resident` is the
        // `npc.townNPC` set (`npc/data.rs:923-954`). The `!flag` term is
        // always true before the zero-distance break.
        if n.hp <= 0 || !n.kind.is_town_resident() {
            continue;
        }
        let (w, h) = n.size();
        let (nx, ny) = hitbox_origin(n.x, n.y);
        // `Rectangle.Intersects` — the half-open overlap test (the C#
        // `nPC.Hitbox` truncates `position` to int, `Entity.cs:171-176`).
        if !(nx < rx + rw && nx + w > rx && ny < ry + rh && ny + h > ry) {
            continue;
        }
        let d = rect_distance(nx, ny, w, h, mouse.0, mouse.1);
        // `:53` — strict `>`: FIRST wins ties.
        if best.is_none_or(|(_, bd)| bd > d) {
            best = Some((i as i32, d));
        }
        if d == 0.0 {
            best = Some((i as i32, 0.0));
            break;
        }
    }
    best.map(|(index, dist)| Candidate::Npc { dist, index })
}

/// `Recipe.TileUsedInRecipes` (`Recipe.cs:62`, the `bool[TileID.Count]`
/// filled once by `SetupRecipes` / `UpdateInheritedTilesUsedInRecipes`,
/// `:593-607`): the precomputed O(1) table over the 3603-recipe station
/// table + the `TileCountsAs` inheritance. Built once on first use; the
/// per-tick reach-box scan must never re-scan `RECIPES` per tile (C0143).
fn used_in_recipes_table() -> &'static [bool] {
    static TABLE: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = vec![false; td::TILE_COUNT];
        for r in crate::craft::RECIPES {
            for &station in r.stations {
                if let Some(slot) = table.get_mut(station as usize) {
                    *slot = true;
                }
            }
        }
        // `UpdateInheritedTilesUsedInRecipes` (`Recipe.cs:593-602`): the
        // least fixed point of `TileUsedInRecipeInherited` over the
        // `TileCountsAs` pairs (`TileCountsAs` chains are acyclic).
        let mut changed = true;
        while changed {
            changed = false;
            for &(child, parent) in crate::craft::TILE_COUNTS_AS {
                if table.get(parent as usize).copied().unwrap_or(false) {
                    if let Some(slot) = table.get_mut(child as usize) {
                        if !*slot {
                            *slot = true;
                            changed = true;
                        }
                    }
                }
            }
        }
        table
    })
}

/// O(1) `Recipe.TileUsedInRecipes[kind]` lookup (`TileSmartInteractCandidateProvider.cs:375`).
/// `pub(crate)` so the crafting-side callers of the linear scan can share it.
#[inline]
pub(crate) fn used_in_recipes(kind: u16) -> bool {
    used_in_recipes_table().get(kind as usize).copied().unwrap_or(false)
}

/// `FillPotentialTargetTiles` (`:359-480`): the row-major scan of the reach
/// rect collecting every interactable target cell. `has_1293`/`has_949`
/// are the player's `HasItem` reads (`Player.cs:56621-56631`), `snapping`
/// the `IsWithinSnappngRangeToTile(i, j, 40)` predicate
/// (`Player.cs:17466-17473`).
fn fill_potential_target_tiles(
    world: &World,
    lx: i32,
    ly: i32,
    hx: i32,
    hy: i32,
    has_1293: bool,
    has_949: bool,
    snapping: impl Fn(i32, i32) -> bool,
    fast_forward_dawn: bool,
    fast_forward_dusk: bool,
    sundial_cooldown: i32,
    moondial_cooldown: i32,
    is_mp_client: bool,
    targets: &mut Vec<(i32, i32)>,
) {
    for i in lx..=hx {
        for j in ly..=hy {
            let Some(tile) = world.tile(i, j) else { continue };
            if !tile.active() {
                continue;
            }
            let kind = tile.kind;
            if td::SET_CAMPFIRES.has(kind) {
                targets.push((i, j));
                continue;
            }
            if used_in_recipes(kind) {
                targets.push((i, j));
                continue;
            }
            if td::SET_COUNTS_AS_WATER_FOR_CRAFTING.has(kind) {
                targets.push((i, j));
                continue;
            }
            match kind {
                10 | 11 | 21 | 29 | 55 | 79 | 85 | 88 | 89 | 97 | 102 | 104 | 125 | 132
                | 136 | 139 | 144 | 207 | 209 | 216 | 287 | 335 | 338 | 354 | 377 | 386
                | 387 | 388 | 389 | 410 | 411 | 425 | 441 | 455 | 463 | 464 | 467 | 468
                | 470 | 475 | 480 | 487 | 491 | 494 | 509 | 510 | 511 | 573 | 597 | 621
                | 657 | 658 | 699 | 720 | 721 | 725 | 733 => targets.push((i, j)),
                15 | 497 => {
                    if snapping(i, j) {
                        targets.push((i, j));
                    }
                }
                237 => {
                    if has_1293 {
                        targets.push((i, j));
                    }
                }
                212 => {
                    if has_949 {
                        targets.push((i, j));
                    }
                }
                356 => {
                    if !fast_forward_dawn && (is_mp_client || sundial_cooldown == 0) {
                        targets.push((i, j));
                    }
                }
                663 => {
                    if !fast_forward_dusk && (is_mp_client || moondial_cooldown == 0) {
                        targets.push((i, j));
                    }
                }
                _ => {}
            }
        }
    }
}

/// `TileSmartInteractCandidateProvider.ProvideCandidate` (`:76-357`) with
/// `FullInteraction = true` and `DemandOnlyZeroDistanceTargets = false`
/// (the mouse-mode `SmartInteractLookup` settings, `Player.cs:17490-17491`).
/// Fills the lists on `state` and returns the winning candidate — the
/// genuine arm (`:349-355`): the winner's 16 px cell rect distance
/// (`Utils.ClosestPointInRect` + `Vector2.Distance`, `Utils.cs:1645-1665`)
/// and the ALREADY ±10-padded rect (`Reuse` `:352` passes `settings.LX-10`
/// …; `WinCandidacy` `:52-55` pads AGAIN — the C# double-pad, kept).
#[allow(clippy::too_many_arguments)]
fn provide_tile_candidate(
    world: &World,
    state: &mut SmartInteractState,
    mouse: (f32, f32),
    lx: i32,
    ly: i32,
    hx: i32,
    hy: i32,
    targets: &[(i32, i32)],
) -> Option<Candidate> {
    // `:79` — `settings.mousevec.ToTileCoordinates()` (`Utils.cs:1891-1894`:
    // `(int)v >> 4`, the truncation-then-arithmetic-shift).
    let point = ((mouse.0 as i32) >> 4, (mouse.1 as i32) >> 4);
    // `:81-103` — the closest-target vote: tile centre `*16 + 8`, the
    // `num5 == -1f || num6 <= num5` sentinel (LATER targets win ties), then
    // the reach-rect gate on the winner.
    let mut num = -1;
    let mut num2 = -1;
    if !targets.is_empty() {
        let mut best_d = -1.0f32;
        let mut best = targets[0];
        for &(tx, ty) in targets {
            let cx = tx as f32 * 16.0 + 8.0;
            let cy = ty as f32 * 16.0 + 8.0;
            let d = ((cx - mouse.0).powi(2) + (cy - mouse.1).powi(2)).sqrt();
            if best_d == -1.0 || d <= best_d {
                best_d = d;
                best = (tx, ty);
            }
        }
        if in_tile_bounds(best.0, best.1, lx, ly, hx, hy) {
            num = best.0;
            num2 = best.1;
        }
    }
    // `:104-338` — the per-target size/anchor walk filling the lists.
    let mut flag = false; // a selected object was already found (`:104`)
    for &(tx, ty) in targets {
        let Some(tile) = world.tile(tx, ty) else { continue };
        let Some((w, h, pad)) = interact_tile_size(tile.kind) else {
            continue; // `:295-298`
        };
        // `:299-300` — the top-left anchor: the frame modulo the object's
        // pixel stride, back to tiles.
        let ax = tx - (tile.frame_x as i32) % (18 * w) / 18;
        let ay = ty - (tile.frame_y as i32) % (18 * h + pad) / 18;
        // `:301-302` — the winner inside this object (`flag2`) and the
        // mouse tile inside it (`flag3`). `flag3` feeds only the
        // zero-distance candidate (`num3/num4`, `:303-307`) — the gamepad
        // `DemandOnlyZeroDistanceTargets` arm, unported (module docs).
        let mut flag2 = in_tile_bounds(num, num2, ax, ay, ax + w - 1, ay + h - 1);
        let _flag3 = in_tile_bounds(point.0, point.1, ax, ay, ax + w - 1, ay + h - 1);
        // `:308-311` — `FullInteraction` is true, so no `flag2 &= flag3`.
        // `:312-315` — only the FIRST selected object keeps its selection.
        if flag {
            flag2 = false;
        }
        // `:316-333` — the cell fill: dedup against the coords list; the
        // selected list only for the winning object, the coords list for
        // every object (FullInteraction).
        for k in ax..ax + w {
            for l in ay..ay + h {
                let p = (k, l);
                if !state.coords.contains(&p) {
                    if flag2 {
                        state.selected.push(p);
                    }
                    state.coords.push(p);
                }
            }
        }
        // `:334-337` — `if (!flag & flag2) flag = true`.
        if !flag && flag2 {
            flag = true;
        }
    }
    // `:339-348` — DemandOnlyZeroDistanceTargets is false (mouse mode).
    // `:349-356` — the genuine candidate: the winner's 16 px cell rect
    // distance + the ±10-padded rect (`Reuse` `:352`).
    if num != -1 && num2 != -1 {
        let dist = rect_distance(num as f32 * 16.0, num2 as f32 * 16.0, 16.0, 16.0, mouse.0, mouse.1);
        Some(Candidate::Tile {
            dist,
            ax: num,
            ay: num2,
            lx: lx - 10,
            ly: ly - 10,
            hx: hx + 10,
            hy: hy + 10,
        })
    } else {
        None
    }
}

/// `Utils.Clamp(value, 10, maxTiles - 10)` (`Utils.cs:223-234`, the
/// `Player.cs:17505-17508` edge clamps): the C# generic clamp compares against
/// the max FIRST and the min second, so a degenerate world (`maxTiles < 20`,
/// e.g. the 8×8 fixtures or a crafted `.trwld`) returns the max edge instead
/// of panicking like `Ord::clamp` does when `min > max`. C0613.
fn clamp_tile_margin(v: i32, max_tiles: i32) -> i32 {
    let max = max_tiles - 10;
    if v > max {
        max
    } else if v < 10 {
        10
    } else {
        v
    }
}

/// `Player.SmartInteractLookup` (`Player.cs:17475-17499`) +
/// `SmartInteractLookup_PrepareCommonlyUsedInfo` (`:17501-17509`) +
/// `SmartInteractSystem.RunQuery` (`SmartInteractSystem.cs:31-61`) with the
/// full four-provider chain (Potion → Projectile → NPC → Tile). `mouse` is
/// `Main.MouseWorld` (no gravity flip in the port), `tile_target` the
/// CURRENT `Player.tileTargetX/Y` (post-smart-cursor re-point — the block
/// provider reads it, `BlockBecauseYouAreOverAnImportantTile.cs:9-10`).
pub(crate) fn smart_interact_lookup(
    app: &mut App,
    mouse: (f32, f32),
    tile_target: (i32, i32),
) {
    // The enabled probe needs `&App`; hoisted above the `state` borrow.
    let smart_enabled = crate::world_sim::smart_cursor::enabled(app);
    let state = &mut app.smart_interact;
    // `:17477` — ClearSmartInteract first, every tick.
    state.clear_smart_interact();
    // `:17478-17481` — the gamepad/navigator selected-clear: no port state.
    // `:17482-17486` — `(!ShowGamepadHints && !SmartCursorIsUsed) ||
    // !mouseItem.IsAir`: the port has no gamepad hints, so the gate is the
    // runtime smart-cursor flag + an empty cursor stack.
    let mouse_item_air = app.mouse_item.kind == 0 || app.mouse_item.count == 0;
    if !smart_enabled || !mouse_item_air {
        state.clear_self_and_prepare();
        return;
    }
    let Some(player) = app.player.as_ref() else {
        state.clear_self_and_prepare();
        return;
    };
    // `:17503-17508` — the Simple reach region + the 10-tile world clamps.
    // The region reads the CURRENT `Player.tileRangeX/Y`
    // (`TileReachCheckSettings.GetRanges`, `DataStructures/TileReachCheckSettings.cs:28-51`
    // — the journey/accessory range the port's `tile_range_x/y()` carry,
    // the `craft::tile_reach` convention); the boost is 0 (no `TB` argument
    // at this call site, `Player.cs:17504`).
    let reach_x =
        (player.tile_range_x() as i32).min(tr_core::smart_cursor::SIMPLE_TILE_REACH_LIMIT);
    let reach_y =
        (player.tile_range_y() as i32).min(tr_core::smart_cursor::SIMPLE_TILE_REACH_LIMIT);
    let px = (player.x / 16.0) as i32;
    let py = (player.y / 16.0) as i32;
    let hx0 = ((player.x + player.width) / 16.0).ceil() as i32 - 1;
    let hy0 = ((player.y + player.height) / 16.0).ceil() as i32 - 1;
    let (lx, ly, hx, hy) = (px - reach_x, py - reach_y, hx0 + reach_x, hy0 + reach_y);
    let (w, h) = (app.world.width, app.world.height);
    let lx = clamp_tile_margin(lx, w);
    let hx = clamp_tile_margin(hx, w);
    let ly = clamp_tile_margin(ly, h);
    let hy = clamp_tile_margin(hy, h);
    // `RunQuery`'s Clear (`SmartInteractSystem.cs:33` → the provider's
    // `ClearSelfAndPrepareForCheck`, `:63-74`).
    state.clear_self_and_prepare();
    // `BlockBecauseYouAreOverAnImportantTile` (`:7-25`): InWorld fluff 10
    // on the tile target + the DisableSmartInteract set.
    let (ttx, tty) = tile_target;
    if ttx < 10 || ttx >= w - 10 || tty < 10 || tty >= h - 10 {
        return;
    }
    if app
        .world
        .tile(ttx, tty)
        .is_some_and(|t| t.active() && td::SET_DISABLE_SMART_INTERACT.has(t.kind))
    {
        return;
    }
    // The provider's inputs: `HasItem` over all 58 vanilla slots — the 50
    // main grid + the four coin slots (50..53) + the four ammo slots
    // (54..57, `EquipSlots::coins`/`ammo`), `Player.cs:56621-56631` —
    // Snowball 949 is ammo (`Item.cs:10506`), so it sits in the ammo row.
    // The snapping predicate and the dial cooldowns follow.
    let has = |kind: u16| {
        app.inventory
            .iter()
            .chain(app.equip.coins.iter())
            .chain(app.equip.ammo.iter())
            .any(|s| s.kind == kind && s.count > 0)
    };
    let has_1293 = has(1293);
    let has_949 = has(949);
    let (pcx, _) = player.center();
    let (_, pbottom) = player.bottom();
    let snapping = |i: i32, j: i32| {
        let dx = i as f32 * 16.0 + 8.0 - pcx;
        let dy = j as f32 * 16.0 + 8.0 - (pbottom - 16.0);
        (dx * dx + dy * dy).sqrt() <= 40.0
    };
    let mut targets = Vec::new();
    fill_potential_target_tiles(
        &app.world,
        lx,
        ly,
        hx,
        hy,
        has_1293,
        has_949,
        snapping,
        app.world.fast_forward_to_dawn,
        app.world.fast_forward_to_dusk,
        i32::from(app.world.sundial_cooldown),
        i32::from(app.world.moondial_cooldown),
        app.is_client(), // `Main.netMode == 1` (`NetRole::Client` ⇒ 1, `bug_net.rs:1104-1114`).
        &mut targets,
    );
    // `RunQuery` (`SmartInteractSystem.cs:31-61`) — the provider chain in
    // priority order (Potion → Projectile → NPC → Tile, `:15-18`). A
    // provider returning NO candidate does not stop the chain (`:43`'s
    // `if`); only a ZERO-distance candidate breaks it (`:46-49`). The
    // vote is the strict `>` (`:52-59`, FIRST wins ties), then the
    // winner's `WinCandidacy` (`:60`).
    let interactable = update_interactable_projectiles(app);
    let player = app.player.as_ref().expect("checked above");
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut zero_break = false;
    // 1. `PotionOfReturnSmartInteractCandidateProvider`.
    if let Some(c) = provide_potion_candidate(player, mouse, lx, ly, hx, hy) {
        zero_break = c.distance() == 0.0;
        candidates.push(c);
    }
    // 2. `ProjectileSmartInteractCandidateProvider`.
    if !zero_break {
        if let Some(c) = provide_projectile_candidate(app, mouse, &interactable) {
            zero_break = c.distance() == 0.0;
            candidates.push(c);
        }
    }
    // 3. `NPCSmartInteractCandidateProvider`.
    if !zero_break {
        if let Some(c) = provide_npc_candidate(app, mouse) {
            zero_break = c.distance() == 0.0;
            candidates.push(c);
        }
    }
    // 4. `TileSmartInteractCandidateProvider` — fills the outline lists
    //    even when it loses the vote (the C# runs it before the vote).
    if !zero_break {
        let state = &mut app.smart_interact;
        if let Some(c) =
            provide_tile_candidate(&app.world, state, mouse, lx, ly, hx, hy, &targets)
        {
            candidates.push(c);
        }
    }
    // The vote: `smartInteractCandidate == null || current.Distance >
    // candidate.Distance` — the first candidate wins ties.
    let mut winner: Option<Candidate> = None;
    for c in candidates {
        if winner.as_ref().is_none_or(|w| w.distance() > c.distance()) {
            winner = Some(c);
        }
    }
    if let Some(c) = winner {
        c.win(&mut app.smart_interact);
    }
}

#[cfg(test)]
mod w4_g86_feed_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A 120x120 world, the player at tile (35, 40), a 3x2 altar (26) with
    /// its top-left at (40, 38) — every cell framed like `Framing` would.
    fn altar_app() -> App {
        let mut w = World::new("w".into(), 120, 120);
        w.frame_important = vec![false; td::TILE_COUNT];
        for dx in 0..3 {
            for dy in 0..2 {
                let i = w.index(40 + dx, 38 + dy);
                w.tiles[i] = Tile {
                    kind: 26,
                    frame_x: (dx * 18) as i16,
                    frame_y: (dy * 18) as i16,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 35.0 * 16.0;
        player.y = 40.0 * 16.0;
        app.player = Some(player);
        app.smart_cursor_used = true;
        app
    }

    /// The altar's six cells all enter the coords list; the mouse over the
    /// object selects all six; the interaction rect is the reach ± 10.
    #[test]
    fn w4_g86_the_altar_fills_six_cells_and_selects_under_the_mouse() {
        let mut app = altar_app();
        // The mouse at the altar's centre cell (41, 38).
        let mouse = (41.0 * 16.0 + 8.0, 38.0 * 16.0 + 8.0);
        smart_interact_lookup(&mut app, mouse, (41, 38));
        let s = &app.smart_interact;
        assert_eq!(s.coords.len(), 6, "the 3x2 altar's cells");
        for dx in 0..3 {
            for dy in 0..2 {
                assert!(s.coords.contains(&(40 + dx, 38 + dy)));
                assert!(s.selected.contains(&(40 + dx, 38 + dy)));
            }
        }
        assert!(s.showing_genuine);
        assert_eq!((s.aimed_x, s.aimed_y), (41, 38));
        // The reach rect around (35, 40): x 30..41 (width 20 → ceil col 36),
        // y 37..45 (height 42 → ceil((640+42)/16)-1 = 42, +3). The C# pads
        // TWICE: `Reuse` (`:352`) passes `settings.LX-10`… and
        // `WinCandidacy` (`:52-55`) subtracts/adds 10 AGAIN — so the final
        // rect is the reach ± 20 (the earlier single-provider port folded
        // the double-pad to one; the faithful chain restores it).
        assert_eq!((s.lx, s.ly, s.hx, s.hy), (10, 17, 61, 65));
    }

    /// The mouse OFF the altar: the NEAREST target still wins and selects
    /// (`flag2` tests the winning target's object, `:301`, not the mouse —
    /// `FullInteraction` skips the `flag2 &= flag3` gate, `:308-311`), so
    /// the altar's cells enter BOTH lists; the aimed cell is the nearest
    /// target cell, not the mouse tile.
    #[test]
    fn w4_g86_the_off_object_mouse_still_selects_the_nearest_object() {
        let mut app = altar_app();
        let mouse = (35.0 * 16.0 + 8.0, 39.0 * 16.0 + 8.0);
        smart_interact_lookup(&mut app, mouse, (35, 39));
        let s = &app.smart_interact;
        assert_eq!(s.coords.len(), 6);
        assert_eq!(s.selected.len(), 6, "the nearest object keeps its selection");
        assert!(s.showing_genuine);
        // The nearest target to (568, 632): (40, 39) centre (648, 632), d=80.
        assert_eq!((s.aimed_x, s.aimed_y), (40, 39));
    }

    /// The runtime smart-cursor flag off / a loaded cursor stack: the
    /// lists clear and stay empty (`Player.cs:17482-17486`).
    #[test]
    fn w4_g86_the_gates_clear_the_lists() {
        let mut app = altar_app();
        app.smart_cursor_used = false;
        smart_interact_lookup(&mut app, (656.0, 616.0), (41, 38));
        assert!(app.smart_interact.coords.is_empty());
        assert_eq!(app.smart_interact.lx, -1, "the rect resets to -1");
        let mut app = altar_app();
        app.mouse_item = crate::item::ItemSlot { kind: 1, name: "x", count: 1, prefix: 0 };
        smart_interact_lookup(&mut app, (656.0, 616.0), (41, 38));
        assert!(app.smart_interact.coords.is_empty(), "mouseItem not air");
    }

    /// C0613 — `Utils.Clamp(LX, 10, Main.maxTilesX - 10)` (`Utils.cs:223-234`)
    /// tests max first, so a degenerate `<20`-tile world never panics (unlike
    /// `Ord::clamp` with `min > max`); the smart-interact lookup must survive
    /// the 8×8 fixture world.
    #[test]
    fn a5_c0613_tiny_world_clamp_matches_utils_clamp_and_does_not_panic() {
        // Utils.Clamp order: max = -2 is tested before min = 10.
        assert_eq!(clamp_tile_margin(0, 8), -2);
        assert_eq!(clamp_tile_margin(20, 8), -2);
        assert_eq!(clamp_tile_margin(-5, 8), 10);
        // Normal worlds behave as before.
        assert_eq!(clamp_tile_margin(5, 120), 10);
        assert_eq!(clamp_tile_margin(15, 120), 15);
        assert_eq!(clamp_tile_margin(200, 120), 110);

        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("tiny".into(), 8, 8);
        let mut player = Player::spawn(&app.world);
        player.x = 16.0;
        player.y = 16.0;
        app.player = Some(player);
        app.smart_cursor_used = true;
        smart_interact_lookup(&mut app, (8.0, 8.0), (1, 1));
        assert_eq!(
            app.smart_interact.lx, -1,
            "the out-of-margin tile target returns without panicking"
        );
    }

    /// The block provider: a DisableSmartInteract tile under the tile
    /// target refuses the whole query (`BlockBecauseYouAreOverAnImportantTile`).
    #[test]
    fn w4_g86_the_important_tile_block_refuses_the_query() {
        let mut app = altar_app();
        // A torch (4) at the target cell — in DisableSmartInteract
        // (`TileID.cs:207`).
        let i = app.world.index(35, 39);
        app.world.tiles[i] = Tile { kind: 4, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        smart_interact_lookup(&mut app, (656.0, 616.0), (35, 39));
        assert!(app.smart_interact.coords.is_empty());
        assert!(!app.smart_interact.showing_genuine);
    }

    /// The size switch's spot rows (`:115-289`): the altar (3,2,2), the
    /// chest (2,2,2), the door (1,3,0), the campfire override (3,2,2), the
    /// work bench (2,1,2) and the unswitched kind's None.
    #[test]
    fn w4_g86_the_size_switch_rows_match_the_csharp() {
        assert_eq!(interact_tile_size(26), Some((3, 2, 2)));
        assert_eq!(interact_tile_size(21), Some((2, 2, 2)));
        assert_eq!(interact_tile_size(10), Some((1, 3, 0)));
        assert_eq!(interact_tile_size(215), Some((3, 2, 2)));
        assert_eq!(interact_tile_size(18), Some((2, 1, 2)));
        assert_eq!(interact_tile_size(15), Some((1, 2, 4)));
        assert_eq!(interact_tile_size(464), Some((5, 4, 2)));
        assert_eq!(interact_tile_size(0), None);
        assert_eq!(interact_tile_size(695), None, "the replica never feeds");
    }

    /// Every HasOutlines id has a size arm (the census: no orphan outline
    /// tile) and the five sized-but-not-outlined ids stay out of the set.
    #[test]
    fn w4_g86_every_has_outlines_tile_has_a_size_arm() {
        for kind in 0..td::TILE_COUNT as u16 {
            if td::SET_HAS_OUTLINES.has(kind) {
                assert!(
                    interact_tile_size(kind).is_some(),
                    "HasOutlines {kind} has no feed size arm"
                );
            }
        }
        for kind in [14u16, 469, 491, 573, 597] {
            assert!(interact_tile_size(kind).is_some());
            assert!(!td::SET_HAS_OUTLINES.has(kind));
        }
    }

    // ---- the provider chain (the vote re-verified with NPC/proj/potion) ----

    /// A Guide (18×40) at world pixels `(x, y)`, hp full.
    fn guide_at(app: &mut App, x: f32, y: f32) {
        let mut g = crate::npc::Npc::new(crate::npc::NpcKind::Guide, x, y, 1, 0.0);
        g.hp = g.max_hp;
        app.npcs.push(g);
    }

    /// `Rectangle.Distance` (`Utils.cs:1548-1583`): inside → 0, the axis
    /// gap when the point shares a span, the corner distance otherwise.
    #[test]
    fn w4_g86_rect_distance_matches_the_utils_math() {
        // Inside (inclusive edges).
        assert_eq!(rect_distance(100.0, 100.0, 20.0, 20.0, 110.0, 110.0), 0.0);
        assert_eq!(rect_distance(100.0, 100.0, 20.0, 20.0, 120.0, 120.0), 0.0);
        // Below the rect, within its X span: the Y gap.
        assert_eq!(rect_distance(100.0, 100.0, 20.0, 20.0, 110.0, 150.0), 30.0);
        // Right of the rect, within its Y span: the X gap.
        assert_eq!(rect_distance(100.0, 100.0, 20.0, 20.0, 150.0, 110.0), 30.0);
        // The bottom-right corner: sqrt(30² + 30²).
        let d = rect_distance(100.0, 100.0, 20.0, 20.0, 150.0, 150.0);
        assert!((d - (1800.0f32).sqrt()).abs() < 1e-4);
    }

    /// The NPC provider wins the vote when it is closer than the tile:
    /// `SmartInteractNPC` is set, the interaction rect stays −1 (the NPC
    /// `WinCandidacy` never sets it), so the outlines are suppressed even
    /// though the tile provider filled the lists.
    #[test]
    fn w4_g86_the_closer_npc_wins_and_suppresses_the_outline_rect() {
        let mut app = altar_app();
        // The Guide right under the mouse (altar centre 664, 616): its
        // hitbox contains the mouse → distance 0 → the zero-break runs
        // BEFORE the tile provider, so the lists stay EMPTY.
        guide_at(&mut app, 656.0, 600.0);
        let mouse = (664.0, 616.0);
        smart_interact_lookup(&mut app, mouse, (41, 38));
        let s = &app.smart_interact;
        assert_eq!(s.npc, 0, "the NPC provider's WinCandidacy");
        assert!(s.showing_genuine);
        assert!(s.coords.is_empty(), "the zero-distance NPC breaks before the tile provider");
        assert_eq!((s.lx, s.ly, s.hx, s.hy), (-1, -1, -1, -1), "the NPC win never sets the rect");
    }

    /// A NON-zero-distance NPC win still lets the tile provider fill the
    /// lists (the C# runs it before the vote), but the NPC wins the vote
    /// and the rect stays −1 — the outline gate refuses every cell.
    #[test]
    fn w4_g86_the_nonzero_npc_win_fills_lists_but_keeps_the_rect_minus_one() {
        let mut app = altar_app();
        // The Guide near the player but its box OFF the mouse: mouse
        // (600, 610) is right of the Guide box (568..586, 600..640) → NPC
        // distance 14 (the X gap). The nearest altar target to the mouse
        // is cell (40,38) centre (648,616); its 16 px cell rect (640,608)
        // gives the tile distance 40 (the X gap 640-600). 14 < 40 → the
        // NPC wins the vote, but the tile provider still ran (non-zero
        // NPC, no break) and filled the six altar cells.
        guide_at(&mut app, 568.0, 600.0);
        let mouse = (600.0, 610.0);
        smart_interact_lookup(&mut app, mouse, (37, 38));
        let s = &app.smart_interact;
        assert_eq!(s.npc, 0, "the NPC is closer than the altar");
        assert!(s.showing_genuine);
        assert_eq!(s.coords.len(), 6, "the tile provider still fills the lists");
        assert_eq!((s.lx, s.ly, s.hx, s.hy), (-1, -1, -1, -1), "the NPC win keeps the rect −1");
    }

    /// The tile wins when it is closer than the NPC: the aimed cell + the
    /// double-padded rect land, `SmartInteractNPC` stays −1.
    #[test]
    fn w4_g86_the_closer_tile_wins_over_the_npc() {
        let mut app = altar_app();
        // The Guide far from the mouse (which sits on the altar centre).
        guide_at(&mut app, 568.0, 600.0);
        let mouse = (664.0, 616.0); // on altar cell (41,38) → tile distance 0
        smart_interact_lookup(&mut app, mouse, (41, 38));
        let s = &app.smart_interact;
        assert_eq!(s.npc, -1, "the tile wins");
        assert_eq!((s.aimed_x, s.aimed_y), (41, 38));
        assert_eq!(s.coords.len(), 6);
        assert_eq!((s.lx, s.ly, s.hx, s.hy), (10, 17, 61, 65), "the double-padded rect");
    }

    /// The potion provider: a recorded comeback point puts a 24×40 gate
    /// at home + (0,−21); the mouse inside it → distance 0 → the potion
    /// wins the zero-break before the tile provider.
    #[test]
    fn w4_g86_the_potion_gate_wins_when_the_mouse_is_inside() {
        let mut app = altar_app();
        // Home at the altar centre (664, 616): gate centre (664, 595),
        // rect (652, 575, 24, 40). The mouse (664, 616) is BELOW the gate
        // (bottom 615) by 1 → distance 1, not zero. Put the mouse inside.
        if let Some(p) = app.player.as_mut() {
            p.potion_of_return_home_position = Some((664.0, 616.0));
        }
        let mouse = (664.0, 595.0); // gate centre → distance 0
        smart_interact_lookup(&mut app, mouse, (41, 37));
        let s = &app.smart_interact;
        assert!(s.potion_of_return, "the potion provider's WinCandidacy");
        assert!(s.showing_genuine);
        assert!(s.coords.is_empty(), "the zero-distance potion breaks before the tile provider");
        assert_eq!(s.npc, -1);
        assert_eq!(s.proj, -1);
    }

    /// `Projectile.IsInteractable`'s 10-id switch (`Projectile.cs:80583`):
    /// the piggy bank / void lens / Chester / Palworld / ClayPot minions
    /// are interactable; a grappling hook (aiStyle 7) and a plain arrow
    /// are NOT.
    #[test]
    fn w4_g86_the_interactable_projectile_set_matches_the_switch() {
        for kind in [525u16, 734, 960, 1093, 1094, 1098, 1112, 1113, 1118, 1123] {
            assert!(projectile_is_interactable(kind), "{kind} is interactable");
        }
        // 13/14 are the grappling-hook family, 1/2 the arrows — none is
        // in the 10-id switch.
        for kind in [1u16, 2, 13, 14, 526, 733, 961, 1119] {
            assert!(!projectile_is_interactable(kind), "{kind} is not interactable");
        }
    }

    /// F221 c2907 — `Entity.Hitbox` (`Entity.cs:171-176`) truncates
    /// `position` to int pixels: `new Rectangle((int)position.X,
    /// (int)position.Y, width, height)`. Both the NPC and projectile
    /// providers must measure from that int rect (a fractional position
    /// must not turn an inside-the-hitbox mouse into a non-zero distance).
    #[test]
    fn f221_c2907_npc_and_projectile_hitboxes_truncate_positions() {
        // NPC: the Guide at (568.9, 600.9) has C# Hitbox (568, 600, 18, 40);
        // the mouse (568, 602) is INSIDE it → distance 0 → the zero-break
        // suppresses the tile provider's lists.
        let mut app = altar_app();
        guide_at(&mut app, 568.9, 600.9);
        smart_interact_lookup(&mut app, (568.0, 602.0), (35, 37));
        let s = &app.smart_interact;
        assert_eq!(s.npc, 0, "the Guide's truncated hitbox contains the mouse");
        assert!(
            s.coords.is_empty(),
            "distance 0 breaks before the tile provider (float pos would give 0.9)"
        );

        // Projectile: the 525 FlyingPiggyBank (30×24) at (568.9, 600.9) has
        // C# Hitbox (568, 600, 30, 24) → distance 0 to the same mouse.
        let mut app = altar_app();
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(525, 0, 568.9, 600.9, 0.0, 0.0, 0, 0.0, -1.0, 0.0)
            .expect("the piggy bank spawns");
        // A05-0163: the list reads the flag raised by the previous projectile
        // pass (`Main.cs:18280` / `Player.cs:23308`); this fixture spawns the
        // slot directly, so stamp that pass's flag here.
        app.smart_interact.had_active_interactable_projectile = true;
        let list = update_interactable_projectiles(&app);
        assert!(list.contains(&(slot as i32)), "the projectile is in the reach list");
        let cand = provide_projectile_candidate(&app, (568.0, 602.0), &[slot as i32])
            .expect("the projectile candidate");
        assert_eq!(cand.distance(), 0.0, "the truncated hitbox contains the mouse");
    }

    /// F221 c2909 — `TileReachCheckSettings.GetTileRegion`
    /// (`TileReachCheckSettings.cs:59`) computes HX from the LIVE
    /// `player.width` (`ceil((position.X + width) / 16) - 1 + x`), not the
    /// 20 px `player::WIDTH` constant; the lookup's own region (`:705`)
    /// follows the same live width.
    #[test]
    fn f221_c2909_tile_region_and_lookup_use_live_player_width() {
        let mut probe = Player::spawn(&World::new("w".into(), 120, 120));
        probe.x = 35.0 * 16.0;
        probe.y = 40.0 * 16.0;
        probe.width = 20.0;
        let wide = simple_tile_region(&probe);
        probe.width = 8.0;
        let narrow = simple_tile_region(&probe);
        assert_eq!(
            wide.2,
            narrow.2 + 1,
            "HX shrinks by one tile when player.width goes 20 → 8"
        );
        assert_eq!((wide.0, wide.1, wide.3), (narrow.0, narrow.1, narrow.3));

        // The lookup path (the duplicated hx0 at `:705`): the same 8 px
        // player at the altar scans HX 40 → the doubled ±10 pad gives 60
        // (the 20 px default twin in `w4_g86` gives 61).
        let mut app = altar_app();
        app.player.as_mut().expect("player").width = 8.0;
        smart_interact_lookup(
            &mut app,
            (40.0 * 16.0 + 8.0, 38.0 * 16.0 + 8.0),
            (40, 38),
        );
        let s = &app.smart_interact;
        assert!(s.showing_genuine, "the altar tile wins");
        assert_eq!(
            (s.lx, s.ly, s.hx, s.hy),
            (10, 17, 60, 65),
            "the lookup region right edge follows the live width"
        );
    }

    /// `HasItem` scans all 58 vanilla slots (`Player.cs:56621-56631`): a
    /// Snowball (949, an ammo item — `itemdata.rs` `ammo: 949`) held only in
    /// the ammo row still offers the Snowball Launcher (212) target
    /// (`TileSmartInteractCandidateProvider.cs:459-463`).
    #[test]
    fn has_item_scans_the_ammo_row_for_the_snowball_launcher() {
        let mut app = altar_app();
        let i = app.world.index(37, 41);
        app.world.tiles[i] = Tile { kind: 212, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let mouse = (41.0 * 16.0 + 8.0, 38.0 * 16.0 + 8.0);
        smart_interact_lookup(&mut app, mouse, (41, 38));
        assert!(
            !app.smart_interact.coords.contains(&(37, 41)),
            "no 949 in any slot → tile 212 is not a target"
        );
        app.equip.ammo[0] =
            crate::item::ItemSlot { kind: 949, name: "Snowball", count: 1, prefix: 0 };
        smart_interact_lookup(&mut app, mouse, (41, 38));
        assert!(
            app.smart_interact.coords.contains(&(37, 41)),
            "ammo-row Snowball 949 feeds the 212 target"
        );
    }

    /// `FillPotentialTargetTiles`'s Sundial (356)/Moondial (663) arms
    /// (`TileSmartInteractCandidateProvider.cs:465-476`): a client
    /// (`Main.netMode == 1`) targets them regardless of the dial cooldown;
    /// singleplayer needs cooldown 0.
    #[test]
    fn dial_targets_ignore_cooldown_for_a_mp_client() {
        let mut world = World::new("w".into(), 120, 120);
        world.frame_important = vec![false; td::TILE_COUNT];
        for (k, tx) in [(356u16, 36), (663u16, 38)] {
            let i = world.index(tx, 40);
            world.tiles[i] = Tile { kind: k, ..Default::default() };
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut targets = Vec::new();
        fill_potential_target_tiles(
            &world, 35, 39, 39, 41, false, false, |_, _| false, false, false, 5, 5, true,
            &mut targets,
        );
        assert!(targets.contains(&(36, 40)), "client targets the Sundial");
        assert!(targets.contains(&(38, 40)), "client targets the Moondial");
        targets.clear();
        fill_potential_target_tiles(
            &world, 35, 39, 39, 41, false, false, |_, _| false, false, false, 5, 5, false,
            &mut targets,
        );
        assert!(targets.is_empty(), "singleplayer with a nonzero cooldown refuses both dials");
    }

    /// A09-0036 — `PotionOfReturnGateInteractionChecker` +
    /// `Player.DoPotionOfReturnReturnToOriginalUsePosition`
    /// (`Player.cs:37859-37870`): the cursor inside the 24×40 gate hitbox
    /// shows the 4870 cursor icon / noThrow 2; a fresh right press consumes the
    /// click, teleports to `original + Size * (-0.5, -1)` with style 8 and
    /// clears both comeback positions.
    #[test]
    fn a09_0036_potion_gate_hover_and_press_teleports_back() {
        let mut app = altar_app();
        app.block_interaction_with_projectiles = 0;
        // Recorded comeback point: use bottom (410, 542) of a 20×42 box at
        // (400, 500); home (664, 616) → gate rect (652, 575, 24, 40).
        let original_bottom = (410.0, 542.0);
        {
            let p = app.player.as_mut().unwrap();
            p.potion_of_return_original_use_position = Some(original_bottom);
            p.potion_of_return_home_position = Some((664.0, 616.0));
        }
        let mouse = (664.0, 595.0); // gate centre
        // Hover-only tick: icon + noThrow, nothing consumed.
        assert!(!try_interact_potion_gate(&mut app, mouse, false));
        assert_eq!(app.no_throw, 2, "noThrow = 2 (`:18`)");
        assert_eq!(app.cursor_item_icon_id, 4870, "cursorItemIconID = 4870 (`:20`)");
        assert!(app.cursor_item_icon_enabled);
        assert_eq!(
            app.player.as_ref().unwrap().potion_of_return_original_use_position,
            Some(original_bottom),
            "hover does not consume the comeback point"
        );
        // Fresh right press: consumed, teleported to original + Size*(-0.5,-1).
        app.drop_right_edge = true;
        assert!(try_interact_potion_gate(&mut app, mouse, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (400.0, 500.0), "original box top-left restored");
        assert_eq!(p.potion_of_return_original_use_position, None);
        assert_eq!(p.potion_of_return_home_position, None);
        assert_eq!(p.teleport_style_id, 8, "Teleport(newPos, 8)");
        assert!(p.tile_interaction_happened);
        assert!(!app.drop_right_edge, "the press is consumed (`mouseRightRelease = false`)");
        // No comeback point left → hover/press are inert.
        assert!(!try_interact_potion_gate(&mut app, mouse, true));
    }

    /// A09-0036 — the gate interaction gates mirror
    /// `AHoverInteractionChecker.AttemptInteraction` (`:18-58`): the
    /// `Main.SmartInteractPotionOfReturn` override makes the gate selectable
    /// with the cursor outside the hitbox; `lastMouseInterface` and
    /// `BlockInteractionWithProjectiles != 0` refuse; a gate out of the Simple
    /// tile range is NotSelectable.
    #[test]
    fn a09_0036_potion_gate_override_and_refusals() {
        let mut app = altar_app();
        app.block_interaction_with_projectiles = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.potion_of_return_original_use_position = Some((410.0, 542.0));
            p.potion_of_return_home_position = Some((664.0, 616.0));
        }
        let outside = (100.0, 100.0); // not inside the gate hitbox
        // Cursor outside and no smart-interact override → not selectable.
        assert!(!try_interact_potion_gate(&mut app, outside, true));
        assert_eq!(app.no_throw, 0, "no hover effect outside the hitbox");
        // `lastMouseInterface` refuses even with the smart-interact override.
        app.smart_interact.potion_of_return = true;
        app.last_mouse_interface = true;
        assert!(!try_interact_potion_gate(&mut app, outside, true));
        app.last_mouse_interface = false;
        // `BlockInteractionWithProjectiles != 0` blocks the interaction.
        app.block_interaction_with_projectiles = 1;
        assert!(!try_interact_potion_gate(&mut app, outside, true));
        app.block_interaction_with_projectiles = 0;
        // Out of the Simple tile range: the gate's closest point to the player
        // centre is tile (40, 38); a player at tile (5, 5) cannot reach it.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 5.0 * 16.0;
            p.y = 5.0 * 16.0;
        }
        assert!(
            !try_interact_potion_gate(&mut app, (664.0, 595.0), true),
            "out of the Simple interaction range"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.x = 35.0 * 16.0;
            p.y = 40.0 * 16.0;
        }
        // The override fires with the cursor outside the hitbox, no hover icon.
        app.smart_interact.potion_of_return = true;
        app.no_throw = 0;
        assert!(try_interact_potion_gate(&mut app, outside, true));
        assert_eq!(app.no_throw, 0, "no DoHoverEffect when the cursor is outside");
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (400.0, 500.0), "teleported via the override");
        assert_eq!(p.potion_of_return_original_use_position, None);
    }

    /// A05-0163 — `CurrentFrameFlags.HadAnActiveInteractableProjectile`
    /// (`Main.cs:18280`, `Player.cs:23308`): the flag is raised by the
    /// projectile pass (the 525/734/960 AI arms) and read by the next player
    /// tick; a slot spawned between passes is not listed until the pass runs,
    /// and a dead slot clears the flag on the next pass.
    #[test]
    fn a05_0163_interactable_projectile_flag_is_raised_by_the_projectile_pass() {
        let mut app = altar_app();
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(525, 0, 568.9, 600.9, 0.0, 0.0, 0, 0.0, -1.0, 0.0)
            .expect("the piggy bank spawns");
        assert!(
            !app.smart_interact.had_active_interactable_projectile,
            "no projectile pass has run yet"
        );
        assert!(
            update_interactable_projectiles(&app).is_empty(),
            "the flag is still clear before the pass"
        );
        crate::world_sim::projectiles::update_projectiles(&mut app, 1.0 / 60.0);
        assert!(
            app.smart_interact.had_active_interactable_projectile,
            "the pass raised the flag for the live 525"
        );
        let list = update_interactable_projectiles(&app);
        assert!(list.contains(&(slot as i32)), "the next player tick sees it");
        // Kill the slot: the next pass clears the flag.
        app.projectiles.slots_mut()[slot].active = false;
        crate::world_sim::projectiles::update_projectiles(&mut app, 1.0 / 60.0);
        assert!(
            !app.smart_interact.had_active_interactable_projectile,
            "no live 525/734/960 after the pass -> flag clear"
        );
        assert!(update_interactable_projectiles(&app).is_empty());
    }

    /// A05-0165 — `Player.LookForTileInteractions` (`Player.cs:32223-32229`)
    /// repoints smartInteractX/Y to `Main.SmartInteractX/Y` when
    /// `SmartInteractShowingGenuine && SmartInteractNPC == -1 &&
    /// SmartInteractProj == -1`; `TileInteractionsMouseOver` (`:33907-33912`)
    /// then returns unless that cell equals `tileTargetX/Y`. The hover arms
    /// must not write the cursor icon when the aimed cell differs from the
    /// tile target (the container/dresser long-distance arms keep `(tx, ty)`).
    #[test]
    fn a05_0165_hover_arms_are_gated_by_the_smart_interact_aimed_cell() {
        // Aimed == tile target: the altar (26) hover arm writes icon 6135.
        let mut app = altar_app();
        app.smart_interact.showing_genuine = true;
        app.smart_interact.npc = -1;
        app.smart_interact.proj = -1;
        app.smart_interact.aimed_x = 41;
        app.smart_interact.aimed_y = 38;
        crate::world_sim::editing::look_for_tile_interactions(&mut app, 41, 38);
        assert!(app.cursor_item_icon_enabled, "aimed cell == tile target -> icon");
        assert_eq!(app.cursor_item_icon_id, 6135);
        assert_eq!(app.no_throw, 2);

        // Aimed != tile target: `TileInteractionsMouseOver` returns early.
        let mut app = altar_app();
        app.smart_interact.showing_genuine = true;
        app.smart_interact.npc = -1;
        app.smart_interact.proj = -1;
        app.smart_interact.aimed_x = 40;
        app.smart_interact.aimed_y = 38;
        app.no_throw = 0;
        crate::world_sim::editing::look_for_tile_interactions(&mut app, 41, 38);
        assert!(
            !app.cursor_item_icon_enabled,
            "aimed cell != tile target -> no hover icon"
        );
        assert_eq!(app.no_throw, 0);

        // An NPC winner does not substitute smartInteractX/Y (stays tileTarget).
        let mut app = altar_app();
        app.smart_interact.showing_genuine = true;
        app.smart_interact.npc = 0;
        app.smart_interact.proj = -1;
        app.smart_interact.aimed_x = 40;
        app.smart_interact.aimed_y = 38;
        app.no_throw = 0;
        crate::world_sim::editing::look_for_tile_interactions(&mut app, 41, 38);
        assert!(app.cursor_item_icon_enabled, "NPC win does not substitute");
        assert_eq!(app.cursor_item_icon_id, 6135);
        assert_eq!(app.no_throw, 2);
    }

    /// C0143 — `Recipe.TileUsedInRecipes` (`Recipe.cs:62`, `:593-607`): the
    /// reach-box scan reads a precomputed O(1) table instead of linearly
    /// scanning the 3603 `RECIPES` per active tile. The table must equal the
    /// recipe/inheritance set for every tile kind, be built once, and the
    /// production scan must not call the per-tile recipe scan.
    #[test]
    fn a5_c0143_used_in_recipes_is_o1_table() {
        let table = used_in_recipes_table();
        assert_eq!(table.len(), td::TILE_COUNT, "one slot per TileID.Count");
        for kind in 0..td::TILE_COUNT as u16 {
            assert_eq!(
                used_in_recipes(kind),
                crate::craft::tile_used_in_recipes(kind),
                "used_in_recipes({kind}) diverged from craft::tile_used_in_recipes"
            );
        }
        // Spot checks: the altar (26) is a recipe station; dirt (0) is not;
        // 77 is not a station directly but inherits 17 → 215.
        assert!(used_in_recipes(26), "altar is a recipe station");
        assert!(!used_in_recipes(0), "dirt is not a recipe station");
        assert!(used_in_recipes(77), "77 inherits via TileCountsAs");
        // OnceLock: the same allocation is returned every call.
        let a = used_in_recipes_table().as_ptr();
        let b = used_in_recipes_table().as_ptr();
        assert_eq!(a, b, "the table is built once and reused");
        // Source guard: the production half never calls the linear scan.
        let src = include_str!("smart_interact.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            !prod.contains("craft::tile_used_in_recipes"),
            "the per-tick scan must use used_in_recipes(), not the 3603-recipe linear scan"
        );
    }
}
