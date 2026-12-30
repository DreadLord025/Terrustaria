//! W4-g56 — the Void Bag's projectile half: the Void Lens (734) open/close
//! interaction and the `voidLensChest` tracker.
//!
//! C# pieces ported here:
//! * `Main.TryInteractingWithVoidLens` (`Main.cs:38703-38775`) — the
//!   draw-time hover/right-click gate `DrawProjDirect`'s type-734 arm calls
//!   (`:28632`): in-range + hitbox-hover → the cursor-icon/`noThrow` arm;
//!   the right press toggles `Player.chest = -5` (the void vault) with
//!   `SoundID.Item130`, `Main.stackSplit = 600` and the tracker latch.
//! * `Player.HandleBeingInChestRange`'s void-lens arm
//!   (`Player.cs:31303-31385`) — the per-tick close: a dead/absent tracked
//!   lens or an out-of-range hitbox point force-closes with Item130; the
//!   `chest != -5` / `chest == -1` clears (`:31311-31314`/`:31380-31384`).
//! * `TrackedProjectileReference` (`DataStructures/
//!   TrackedProjectileReference.cs:5-71`) + `ProjectileKey`
//!   (`DataStructures/ProjectileKey.cs:16-31`) — the (spawner, index,
//!   generation) key the tracker latches; the port packs the same bits.
//!
//! Out (recorded): the smart-cursor arms (`Main.SmartCursorIsUsed` /
//! `SmartInteractProj` — unported, so selection mode 2 never fires), the
//! gamepad arms (`PlayerInput.UsingGamepad`), and the
//! `tileInteractAttempted/Happened`/`releaseUseTile` writes (the port's
//! press-edge consume is `drop_right_edge`, the pre-tick press latch).
//! `noThrow = 2` and the Void Bag cursor icon (`cursorItemIconEnabled =
//! true`, `cursorItemIconID = 4131`, `Main.cs:38729-38731`) are ported, as
//! is `ItemSlot.SetGlowForChest` (`Main.cs:38752-38756`) through
//! `slot_glow.set_glow_for_chest`.

use glam::Vec2;
use tr_core::TILE_PX;

use crate::app::App;
use crate::projectile::{Projectile, VOID_LENS};

/// `ProjectileKey.Pack` (`ProjectileKey.cs:27-32`):
/// `(spawner & 0xFF) | ((index & 0x3FF) << 8) | ((generation & 0x3FFF) << 18)`.
pub(crate) fn pack_key(spawner: u8, index: usize, generation: u16) -> i32 {
    ((spawner as u32 & 0xFF)
        | ((index as u32 & 0x3FF) << 8)
        | ((generation as u32 & 0x3FFF) << 18)) as i32
}

/// `ProjectileKey`'s unpack (`ProjectileKey.cs:16-20`).
pub(crate) fn unpack_key(key: i32) -> (u8, usize, u16) {
    let bits = key as u32;
    (
        (bits & 0xFF) as u8,
        ((bits >> 8) & 0x3FF) as usize,
        ((bits >> 18) & 0x3FFF) as u16,
    )
}

/// `TrackedProjectileReference` (`TrackedProjectileReference.cs:5-20`):
/// the default (key 0, type 0) is "not tracking" — `Clear()` writes it.
/// The port keeps the struct on `Player` (`voidLensChest`,
/// `Player.cs:2858`); `net.rs::TrackedProjectileRef` is the wire mirror.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LensTracker {
    pub key: i32,
    pub kind: i16,
}

impl LensTracker {
    /// `Set(proj)` (`:11-15`): copies `proj.key` — the projectile's own
    /// packed spawner (`owner` in the port, `net::projectile_key`'s
    /// layout), slot and generation — rather than unconditionally using the
    /// local client id, so a remote-spawned lens keeps its own spawner.
    pub fn set(&mut self, index: usize, p: &Projectile) {
        self.key = pack_key(p.owner, index, p.generation);
        self.kind = p.kind as i16;
    }

    /// `Clear()` (`:17-20`) — `this = default`.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// `Key.TryGetActive(734, out proj)` (`ProjectileKey.cs:91-108`) — the
    /// lookup resolves `keyToIndex[Spawner, Index]` and then compares the
    /// FULL key (`Projectile.TryLookup`, `Projectile.cs:635-644`, the
    /// `proj.key == key` test at `:638`) before the active/type check.
    /// The port resolves the slot directly and compares all three packed
    /// parts: `owner` is the key's spawner (`net::projectile_key` packs
    /// `(owner, slot, generation)`), so a stale key for a slot now owned by
    /// another player fails the spawner byte too. Returns the slot index.
    pub fn try_get_active(&self, pool: &crate::projectile::ProjectilePool) -> Option<usize> {
        if *self == Self::default() {
            return None;
        }
        let (spawner, index, generation) = unpack_key(self.key);
        let p = pool.slots().get(index)?;
        // `ProjectileKey.TryGetActive` compares packed keys: the key's
        // generation is the 14-bit field (`ProjectileKey.cs:20`, `:31`), so
        // compare the masked slot generation (c23684).
        (p.active
            && p.owner == spawner
            && (p.generation & 0x3FFF) == generation
            && p.kind == VOID_LENS
            && crate::net::projectile_key(p.owner, index, p.generation) == self.key)
            .then_some(index)
    }
}

/// `Player.IsProjectileInteractableAndInInteractionRange`
/// (`Player.cs:23323-23339`) for the lens: active + `IsInteractable`
/// (`Projectile.cs:80583-80601` — 734 is in the set) + the hitbox's closest
/// point to the player centre, tile-truncated, inside the Simple reach
/// region (`IsInTileInteractionRange`, `Player.cs:32320-32324` -> the live
/// `TileReachCheckSettings.GetTileRegion`, `TileReachCheckSettings.cs:53-62`,
/// whose `HX` reads `player.width` live at `:59` — the same bounds
/// `chest.rs`'s range close reads).
pub(crate) fn lens_in_interaction_range(p: &crate::player::Player, proj: &Projectile) -> bool {
    if !proj.active || proj.kind != VOID_LENS {
        return false;
    }
    let (cx, cy) = p.center();
    // `Utils.ClosestPointInRect` (`Utils.cs:1645-1665`) — the two
    // sequential clamps (the chest.rs range-close precedent).
    let px = cx.clamp(proj.pos.x, proj.pos.x + proj.w);
    let py = cy.clamp(proj.pos.y, proj.pos.y + proj.h);
    // `Player.cs:23333` `ClosestPointInRect(...).ToTileCoordinates()`:
    // `Utils.cs:1891-1894` is `(int)v.X >> 4` (truncate then arithmetic
    // shift), not `(v / 16.0) as i32` (c23685/c23686).
    let tx = (px as i32) >> 4;
    let ty = (py as i32) >> 4;
    let (reach_x, reach_y) = p.tile_interaction_reach();
    let lx = (p.x / TILE_PX) as i32 - reach_x;
    let hx = ((p.x + p.width) / TILE_PX).ceil() as i32 - 1 + reach_x;
    let ly = (p.y / TILE_PX) as i32 - reach_y;
    let hy = ((p.y + p.height) / TILE_PX).ceil() as i32 - 1 + reach_y;
    (lx..=hx).contains(&tx) && (ly..=hy).contains(&ty)
}

/// The world-space mouse point `TryInteractingWithVoidLens`
/// (`Main.cs:38716-38717`) reads: `MouseScreen` is scaled by `1 / RenderZoom`
/// and truncated to ints in `PlayerInput.SetZoom_MouseInWorld`
/// (`GameInput/PlayerInput.cs:2563-2577`), with `RenderZoom =
/// ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2)` (`Main.cs:63694-63704`), then
/// the hitbox test's `v.ToPoint()` truncates again after `screenPosition`.
/// `ui::world_hover::mouse_world_point` is that exact two-step truncation;
/// the old inline `app.zoom` division ignored `ForcedMinimumZoom` (c2642).
fn lens_mouse_world(app: &App, screen: Vec2) -> Vec2 {
    crate::ui::world_hover::mouse_world_point(
        app.mouse_pos,
        app.camera,
        app.render_zoom(screen),
        screen,
        app.player.as_ref().map_or(1.0, |p| p.grav_dir),
    )
}

/// `Main.TryInteractingWithVoidLens` (`Main.cs:38703-38775`) — the
/// draw-time interaction gate. Returns the selection mode (0 none / 1
/// hoverable-but-not-hovered — the smart-cursor arm's answer the port
/// never draws / 2 selected, unported). The right-press toggle fires
/// HERE, exactly like the C# (the draw call is the interaction site).
///
/// `mouse_interface` is `Player.lastMouseInterface` (`Player.cs:1438`,
/// latched at `Main.cs:63515` — LAST frame's `mouseInterface`); the port
/// snapshots it on the App at the interface-draw tail.
pub(crate) fn try_interacting(app: &mut App, index: usize) -> u8 {
    // `:38705-38708` — `gamePaused || gameMenu` refuses. The port's world
    // draw only runs in-world (`frame.rs:443`'s menu/front gate covers
    // gameMenu); the pause flag is live.
    if app.game_paused {
        return 0;
    }
    let Some(p) = app.player.as_ref() else {
        return 0;
    };
    // No dead-player gate: `TryInteractingWithVoidLens` (`Main.cs:38703`)
    // tests only `gamePaused || gameMenu`, the range probe and the hover —
    // the C# opens the vault even while the death screen is up.
    let proj = app.projectiles.slots()[index].clone();
    if !lens_in_interaction_range(p, &proj) {
        return 0; // `:38712-38715`
    }
    // `:38716-38717` — `ReverseGravitySupport(MouseScreen) + screenPosition`
    // (the gravDir −1 mirror has no port) → the world mouse point; the
    // hitbox `Contains` is the `(int)`-truncated point test.
    let (sw, sh) = app.screen_size();
    let world_mouse = lens_mouse_world(app, Vec2::new(sw, sh));
    let mx = world_mouse.x as i32;
    let my = world_mouse.y as i32;
    // Entity.Hitbox is `new Rectangle((int)pos.X, (int)pos.Y, w, h)`:
    // Rectangle.Contains uses Right = (int)pos.X + w (truncate BEFORE adding
    // the integer width), not `(int)(pos.X + w)` (c23687).
    let hovered = mx >= proj.pos.x as i32
        && mx < proj.pos.x as i32 + proj.w as i32
        && my >= proj.pos.y as i32
        && my < proj.pos.y as i32 + proj.h as i32;
    // `:38718-38725` — `(flag2 || SmartInteractProj == whoAmI) &
    // !lastMouseInterface`; the smart-cursor half is unported (false).
    if !hovered || app.last_mouse_interface {
        return 0;
    }
    // `:38726-38732` — `HasInteractableObjectThatIsNotATile` (no port
    // state), `noThrow = 2`, `cursorItemIconEnabled = true` and
    // `cursorItemIconID = 4131` (the Void Bag icon). The App mirror carries
    // the ID override for layer 40; the Player field is the layer-40 gate
    // (`interact_icon::draw` reads `p.cursor_item_icon_enabled`).
    app.no_throw = 2;
    app.cursor_item_icon_enabled = true;
    app.cursor_item_icon_id = 4131;
    if let Some(p) = app.player.as_mut() {
        p.cursor_item_icon_enabled = true;
    }
    // `:38737-38765` — the right press (`Main.mouseRight &&
    // Main.mouseRightRelease && Player.BlockInteractionWithProjectiles == 0`;
    // the counter starts 3 at `Player.cs:3008` and decrements at
    // `Main.cs:17124-17127`, ported as `app.block_interaction_with_projectiles`).
    // `place_prev_down` is refreshed inside the sim tick
    // (editing.rs), so at this draw-time read it already equals `place_down`
    // and `!place_prev_down` was always false — the press never reached the
    // toggle (F1). Read `drop_right_edge` instead: the players phase latches
    // the same pre-tick press edge (`Main.mouseRight && Main.mouseRightRelease`
    // outside every UI slot, frame/world.rs) BEFORE the sim overwrites
    // `place_prev_down`.
    if app.drop_right_edge && app.block_interaction_with_projectiles == 0 {
        // The press is consumed (`mouseRightRelease = false`, `:38739`);
        // clearing the latch also keeps the toggle from repeating on the
        // extra draw frames that share one step interval.
        app.drop_right_edge = false;
        let chest = app.player.as_ref().map_or(-1, |p| p.chest);
        if chest == -5 {
            // `:38743-38747` — the re-click closes, Item130.
            if let Some(p) = app.player.as_mut() {
                p.chest = -1;
            }
            // `Main.cs:38743-38747` — `SoundEngine.PlaySound(SoundID.Item130)`:
            // LegacySoundStyle(2, 130) 2D — case-2 façade on the bare
            // `Main.rand` stand-in (the draw-time interaction handler runs
            // outside every swap). AUDIT-4 c3892/c3893.
            app.audio
                .play_npc_item_cue(130, -1.0, -1.0, app.rngs.global());
        } else {
            // `:38748-38764` — `disableVoidBag < 0`: the net-slot lock refuses
            // the open (W4-g56 — the flag is ported now, MP-only; SP keeps −1
            // and always opens). stackSplit 600, chest −5, the tracker latch,
            // the tile point off the lens CENTRE, the talk/shop clears, the
            // inventory open, Item130.
            let locked = app
                .player
                .as_ref()
                .is_some_and(|p| p.disable_void_bag >= 0);
            if locked {
                return 0; // `:38748` — the `else if` falls through, no open
            }
            app.stack_split = 600; // `:38750`
            let (pcx, pcy) = (proj.pos.x + proj.w * 0.5, proj.pos.y + proj.h * 0.5);
            // `proj.Center.ToTileCoordinates()` (`Main.cs:38711`,
            // `Utils.cs:1891-1894`): `(int)v.X >> 4` (c23686).
            let tx = (pcx as i32) >> 4;
            let ty = (pcy as i32) >> 4;
            app.close_shop(); // `Main.cs:38761` — `SetNPCShopIndex(0)`
            app.set_talk_npc(None); // `:38760` — `SetTalkNPC(-1)` (resets shopping settings)
            app.npc_chat_text.clear();
            // c23689 — the C# void-lens open branch (`Main.cs:38748-38764`)
            // never calls `NewCraftingUI.Close` (it does not go through
            // `Player.OpenChest`), so `crafting_open` is left as is.
            app.inventory_open = true; // `:38762`
            if let Some(p) = app.player.as_mut() {
                p.chest = -5; // `:38751`
                p.chest_x = tx; // `:38758-38759`
                p.chest_y = ty;
                p.void_lens_chest.set(index, &proj); // `:38757`
            }
            // W4-g56 — `ItemSlot.SetGlowForChest(currentContainer)` (`Main.cs:
            // 38752-38756`): the lens open clears the vault glow arrays (the
            // bank4 40-slot window) and resets the coin-cell ranks, the same
            // call `OpenChest` makes (`Player.cs:33833`).
            app.slot_glow.set_glow_for_chest(crate::bank::BANK_SLOTS);
            for j in 0..crate::bank::BANK_SLOTS {
                let (kind, count) = app
                    .player
                    .as_ref()
                    .map_or((0, 0), |p| (p.banks[3][j].kind, p.banks[3][j].count));
                app.coin_slot.force_slot_state(j as i32, 3, kind, count);
            }
            app.audio
                .play_npc_item_cue(130, -1.0, -1.0, app.rngs.global()); // `Main.cs:38763` — `SoundID.Item130` (2D, case-2 façade)
        }
    }
    // `:38766-38774` — the smart-cursor tail: mode 2 only under the
    // unported smart cursor / gamepad; the mouse path answers 0.
    0
}

/// W4-g56 — `Main.HoveringAnInteractable`'s lens half (`Main.cs:3071-3081`:
/// `HoveringOverAnNPC || SmartInteractShowingGenuine ||
/// HasInteractableObjectThatIsNotATile`; the NPC/smart-cursor halves have no
/// port state). `TryInteractingWithVoidLens` sets the non-tile flag when an
/// in-range lens is hovered with `!lastMouseInterface` (`:38718-38726`); the
/// held-item right-click swap gate (`Player.cs:31822`'s `!mouseRightRelease
/// || !HoveringAnInteractable`) reads it so a press over a lens opens the
/// vault instead of flipping the held bag. This probe re-derives the same
/// hover condition without the side effects (the draw pass owns those).
pub(crate) fn hovering_lens(app: &App) -> bool {
    if app.game_paused || app.last_mouse_interface {
        return false;
    }
    let Some(p) = app.player.as_ref() else {
        return false;
    };
    // No dead-player gate: `Main.HoveringAnInteractable` (`Main.cs:3071-3081`)
    // has none, so a hovering dead player still answers (F5).
    let (sw, sh) = app.screen_size();
    let world_mouse = lens_mouse_world(app, Vec2::new(sw, sh));
    let mx = world_mouse.x as i32;
    let my = world_mouse.y as i32;
    for proj in app.projectiles.slots() {
        if !proj.active || proj.kind != VOID_LENS {
            continue;
        }
        if !lens_in_interaction_range(p, proj) {
            continue;
        }
        let hovered = mx >= proj.pos.x as i32
            && mx < proj.pos.x as i32 + proj.w as i32
            && my >= proj.pos.y as i32
            && my < proj.pos.y as i32 + proj.h as i32;
        if hovered {
            return true;
        }
    }
    false
}

/// The per-frame draw-side pass: run `try_interacting` for every active
/// lens slot (the C# calls it once per lens inside `DrawProjDirect`),
/// storing the selection modes for the draw loop. Runs at the draw head,
/// before the field destructure.
pub(crate) fn update_selection(app: &mut App) {
    app.void_lens_selection.clear();
    let n = app.projectiles.slots().len();
    app.void_lens_selection.resize(n, 0);
    for i in 0..n {
        if app.projectiles.slots()[i].active && app.projectiles.slots()[i].kind == VOID_LENS {
            let mode = try_interacting(app, i);
            app.void_lens_selection[i] = mode;
        }
    }
}

/// `Player.HandleBeingInChestRange`'s void-lens half
/// (`Player.cs:31311-31314` + `:31339-31361` + `:31380-31384`), called from
/// `chest::tick_open` ahead of the tile-range close. Returns the legacy
/// sound id to play (130 = Item130, 0 = none) — the caller plays it, the
/// `force_close` precedent.
pub(crate) fn tick_tracker(app: &mut App) -> u32 {
    let Some(p) = app.player.as_ref() else {
        return 0;
    };
    if p.chest == -1 {
        // `:31380-31384` — both trackers clear while closed.
        if let Some(p) = app.player.as_mut() {
            p.void_lens_chest.clear();
        }
        return 0;
    }
    if p.chest != -5 {
        // `:31311-31314` — another container owns the open state.
        if let Some(p) = app.player.as_mut() {
            p.void_lens_chest.clear();
        }
        return 0;
    }
    let tracker = p.void_lens_chest;
    if tracker == LensTracker::default() {
        return 0;
    }
    // `:31342-31346` — the tracked lens died: Item130 + close. `voidLensChest`
    // is NOT cleared here: the C# Clear runs on the next tick's `chest == -1`
    // branch (`:31380-31384`, c23690-c23692).
    let Some(index) = tracker.try_get_active(&app.projectiles) else {
        if let Some(p) = app.player.as_mut() {
            p.chest = -1;
        }
        return 130;
    };
    // `:31349-31351` — the hitbox's closest point to the player centre
    // re-seeds chestX/Y every tick.
    let proj = &app.projectiles.slots()[index];
    let (cx, cy) = app.player.as_ref().unwrap().center();
    let px = cx.clamp(proj.pos.x, proj.pos.x + proj.w);
    let py = cy.clamp(proj.pos.y, proj.pos.y + proj.h);
    let tx = (px / TILE_PX) as i32;
    let ty = (py / TILE_PX) as i32;
    if let Some(p) = app.player.as_mut() {
        p.chest_x = tx;
        p.chest_y = ty;
    }
    // `:31352-31359` — the Simple reach test on that point.
    let in_range = {
        let p = app.player.as_ref().unwrap();
        let (reach_x, reach_y) = p.tile_interaction_reach();
        let lx = (p.x / TILE_PX) as i32 - reach_x;
        let hx = ((p.x + p.width) / TILE_PX).ceil() as i32 - 1 + reach_x;
        let ly = (p.y / TILE_PX) as i32 - reach_y;
        let hy = ((p.y + p.height) / TILE_PX).ceil() as i32 - 1 + reach_y;
        (lx..=hx).contains(&tx) && (ly..=hy).contains(&ty)
    };
    if !in_range {
        // Only `chest = -1` here; the tracker clears next tick via the
        // `chest == -1` branch (`Player.cs:31380-31384`, c23690-c23692).
        if let Some(p) = app.player.as_mut() {
            p.chest = -1;
        }
        return 130;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;

    fn lens_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 200, 200);
        app.player = Some(Player::spawn(&app.world));
        // `Player.BlockInteractionWithProjectiles` starts at 3
        // (`Player.cs:3008`) and decrements while the right button is
        // released (`Main.cs:17124-17127`); the tests exercise the settled
        // (== 0) toggle gate, and the dedicated gate test arms it.
        app.block_interaction_with_projectiles = 0;
        app
    }

    /// Spawn a lens whose CENTRE sits at `(cx, cy)` world px.
    fn spawn_lens(app: &mut App, cx: f32, cy: f32) -> usize {
        app.projectiles
            .spawn_with_data_ai_owned(VOID_LENS, 0, cx - 15.0, cy - 12.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("a free slot")
    }

    /// Point the mouse at a world position (the camera-relative screen
    /// mapping `try_interacting` inverts, through the render zoom).
    fn aim(app: &mut App, world: Vec2) {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let rz = app.render_zoom(screen);
        app.mouse_pos = (world - app.camera) * rz + screen * 0.5;
    }

    /// c2642 — `Main.TryInteractingWithVoidLens` (`Main.cs:38716-38717`)
    /// reads `MouseWorld` through `PlayerInput.SetZoom_MouseInWorld`
    /// (`GameInput/PlayerInput.cs:2563-2577`): `RenderZoom = ForcedMinimumZoom *
    /// Clamp(GameZoomTarget, 1, 2)` (`Main.cs:63694-63704`), not the bare
    /// `GameZoomTarget` `app.zoom`. At 2560×1440 the forced floor is 4/3.
    #[test]
    fn c2642_the_lens_hover_uses_render_zoom_and_csharp_truncation() {
        let mut app = lens_app();
        app.camera = Vec2::new(100.0, 200.0);
        app.zoom = 1.0;
        // 2560x1440: ForcedMinimumZoom = max(2560/1920, 1440/1200) = 4/3.
        let screen = Vec2::new(2560.0, 1440.0);
        app.mouse_pos = Vec2::new(1380.0, 820.0); // +100 px from centre
        let world = lens_mouse_world(&app, screen);
        // RenderZoom = 1/128-snapped ForcedMinimumZoom (`SpriteViewMatrix.cs:149`):
        // round(4/3 * 128) / 128 = 171/128 = 1.3359375 (not 4/3 bare, c2222).
        // offset 100 / (171/128) = 74.85 -> screen 1280 + 74.85 = 1354.85 -> int
        // 1354 -> 100 + (1354 - 1280) = 174 (and 274); unsnapped 4/3 gives
        // (175, 275), bare app.zoom gives (200, 300).
        assert!(
            (world.x - 174.0).abs() < 1e-4 && (world.y - 274.0).abs() < 1e-4,
            "{world:?}"
        );
        assert_ne!(world, Vec2::new(200.0, 300.0), "bare app.zoom is not RenderZoom");
        // The zoom-space truncation: 1 px off-centre / (171/128) = 0.748 -> 0.
        app.mouse_pos = Vec2::new(1281.0, 721.0);
        assert_eq!(lens_mouse_world(&app, screen), Vec2::new(100.0, 200.0));
    }

    /// `ProjectileKey.Pack`/unpack (`ProjectileKey.cs:16-31`): the bit
    /// layout round-trips, the generation mask is 14 bits.
    #[test]
    fn w4_g56_the_key_pack_matches_the_csharp_layout() {
        let key = pack_key(7, 300, 0x1234);
        assert_eq!(key as u32, 7 | (300 << 8) | (0x1234 << 18));
        assert_eq!(unpack_key(key), (7, 300, 0x1234));
        // The masks truncate: index 10 bits, generation 14.
        assert_eq!(unpack_key(pack_key(0, 0x7FF, 0x7FFF)), (0, 0x3FF, 0x3FFF));
    }

    /// `TryInteractingWithVoidLens` (`Main.cs:38737-38764`): the right
    /// press on a hovered in-range lens opens chest −5 with stackSplit
    /// 600, the tracker latch, the tile point off the lens centre, the
    /// inventory open and the talk/shop clears; the re-click closes.
    /// Both transitions play Item130.
    #[test]
    fn w4_g56_the_right_press_toggles_the_vault_open_and_closed() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        // The toggle reads the pre-tick right-press edge latch (`drop_right_edge`,
        // the F1 fix — `place_prev_down` is overwritten by the sim tick before
        // the draw-time interaction sees it).
        app.drop_right_edge = true;
        let before = app.audio.played_count();
        let mode = try_interacting(&mut app, idx);
        assert_eq!(mode, 0, "the mouse path answers 0 (:38766-38774)");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -5, ":38751");
        assert_eq!(p.chest_x, ((px + 20.0) / 16.0) as i32, ":38758");
        assert_eq!(p.chest_y, (py / 16.0) as i32, ":38759");
        assert_ne!(p.void_lens_chest, LensTracker::default(), ":38757 — the tracker latches");
        assert_eq!(p.void_lens_chest.kind, 734);
        assert_eq!(app.stack_split, 600, ":38750");
        assert!(app.inventory_open, ":38762");
        assert_eq!(app.no_throw, 2, ":38729");
        assert!(app.cursor_item_icon_enabled, ":38730");
        assert_eq!(app.cursor_item_icon_id, 4131, ":38731");
        assert_eq!(app.audio.played_count(), before + 1, "Item130 (:38763)");
        assert!(!app.drop_right_edge, "the press is consumed");
        // The re-click closes (:38743-38747), Item130 again.
        app.drop_right_edge = true;
        let before = app.audio.played_count();
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_eq!(app.audio.played_count(), before + 1);
    }

    /// A05-C1003 — `Main.cs:38760-38761` closes the talk/shop pair with
    /// `SetTalkNPC(-1)` and `SetNPCShopIndex(0)`: `Player.SetTalkNPC(-1)`
    /// resets `currentShoppingSettings` to `NotInShop` (`Player.cs:4371-4374`).
    /// The Void Bag open must therefore route through `set_talk_npc(None)`,
    /// not a bare `talk_npc` field write that leaves stale shop state.
    #[test]
    fn a5_c1003_void_lens_open_resets_shopping_settings() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.talk_npc = Some(0);
        app.shopping_settings.price_adjustment = 0.73;
        app.shopping_settings.happiness_report = "Discounted".to_string();
        app.shop_mood = 0.73;
        app.drop_right_edge = true;
        assert_eq!(try_interacting(&mut app, idx), 0);
        assert_eq!(app.player.as_ref().unwrap().chest, -5, "the vault opened");
        assert!(app.talk_npc.is_none(), "SetTalkNPC(-1)");
        assert_eq!(
            app.shopping_settings.price_adjustment, 1.0,
            "SetTalkNPC(-1) resets currentShoppingSettings to NotInShop"
        );
        assert!(app.shopping_settings.happiness_report.is_empty());
        assert_eq!(app.shop_mood, 1.0);
    }

    /// `Main.cs:38737` — `mouseRight && mouseRightRelease && Player.
    /// BlockInteractionWithProjectiles == 0`: while the interaction cooldown
    /// is armed the press is ignored and NOT consumed (`mouseRightRelease =
    /// false` sits inside the gated block, `:38739`); once it settles to 0
    /// the same latch opens the vault.
    #[test]
    fn w4_g56_the_vault_toggle_refuses_while_block_interaction_is_armed() {
        let mut app = lens_app();
        app.block_interaction_with_projectiles = 3; // Player.cs:3008
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        let before = app.audio.played_count();
        let mode = try_interacting(&mut app, idx);
        assert_eq!(mode, 0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -1, "BlockInteractionWithProjectiles != 0 refuses (:38737)");
        assert_eq!(p.void_lens_chest, LensTracker::default(), "no tracker latch");
        assert_eq!(app.audio.played_count(), before, "no Item130");
        assert!(app.drop_right_edge, "the press is not consumed while blocked");
        // The hover arm still ran ahead of the toggle gate (:38726-38732).
        assert_eq!(app.no_throw, 2);
        assert_eq!(app.cursor_item_icon_id, 4131);
        // Once the counter settles to 0 the press opens.
        app.block_interaction_with_projectiles = 0;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
    }

    /// `Main.cs:38726-38732` — a hovered in-range lens arms `noThrow = 2`
    /// and the Void Bag cursor icon (`cursorItemIconEnabled = true`, ID
    /// 4131), on both the App ID override and the Player draw-gate copy.
    #[test]
    fn w4_g56_the_hover_arms_the_void_bag_cursor_icon() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        try_interacting(&mut app, idx);
        assert_eq!(app.no_throw, 2, ":38729");
        assert!(app.cursor_item_icon_enabled, ":38730");
        assert_eq!(app.cursor_item_icon_id, 4131, ":38731");
        assert!(
            app.player.as_ref().unwrap().cursor_item_icon_enabled,
            "the layer-40 gate reads the Player copy"
        );
        // Off the hitbox: the gate returns before the icon arm.
        app.cursor_item_icon_enabled = false;
        app.cursor_item_icon_id = 0;
        app.player.as_mut().unwrap().cursor_item_icon_enabled = false;
        aim(&mut app, Vec2::new(px + 60.0, py));
        try_interacting(&mut app, idx);
        assert!(!app.cursor_item_icon_enabled);
        assert_eq!(app.cursor_item_icon_id, 0);
        assert!(!app.player.as_ref().unwrap().cursor_item_icon_enabled);
    }

    /// W4-g56 — the lens open's `disableVoidBag` guard (`Main.cs:38748`):
    /// a locked vault slot (`disable_void_bag >= 0`) refuses the open — no
    /// chest −5, no stackSplit, no cue, no tracker latch. The press is still
    /// consumed (`mouseRightRelease = false`, `:38739`, ahead of the branch).
    /// The lock is MP-only; the witness arms it directly (the net producer is
    /// unported). Clearing the lock re-opens.
    #[test]
    fn w4_g56_the_lens_open_refuses_while_the_vault_slot_is_locked() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        app.player.as_mut().unwrap().lock_net_slot(3); // bank4 slot 3 locked
        let before = app.audio.played_count();
        let mode = try_interacting(&mut app, idx);
        assert_eq!(mode, 0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -1, "the locked vault never opens (:38748)");
        assert_eq!(p.void_lens_chest, LensTracker::default(), "no tracker latch");
        assert_eq!(app.stack_split, 0, "no stackSplit on the refused open");
        assert_eq!(app.audio.played_count(), before, "no Item130");
        assert!(!app.drop_right_edge, "the press is still consumed (:38739)");
        // The slot-5 echo clears the lock; the next press opens.
        app.player.as_mut().unwrap().clear_void_bag_lock_on_echo(3);
        assert_eq!(app.player.as_ref().unwrap().disable_void_bag, -1);
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -5, "the cleared lock opens");
    }

    /// `:38712-38725` — out of the Simple reach, or the pointer off the
    /// hitbox, or lastMouseInterface: no interaction, no toggle.
    #[test]
    fn w4_g56_the_gates_refuse_out_of_range_off_hitbox_and_interface() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        // Far away: the reach gate refuses (:38712-38715).
        let idx = spawn_lens(&mut app, px + 400.0, py);
        aim(&mut app, Vec2::new(px + 400.0, py));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert!(app.drop_right_edge, "the refused press is not consumed");
        // In range but the pointer misses the box: no toggle (:38718).
        let idx2 = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 60.0, py));
        try_interacting(&mut app, idx2);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        // Hovered but lastMouseInterface: refused (:38718's second half).
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.last_mouse_interface = true;
        try_interacting(&mut app, idx2);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        // Held button (no press edge): no toggle either.
        app.last_mouse_interface = false;
        app.drop_right_edge = false;
        try_interacting(&mut app, idx2);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        // A fresh press DOES toggle (:38737): the witnesses above are not
        // vacuous — the vault really opens when the gates clear.
        app.drop_right_edge = true;
        try_interacting(&mut app, idx2);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
    }

    /// `HandleBeingInChestRange`'s lens arm (`Player.cs:31339-31361`):
    /// a dead tracked lens force-closes with 130; an out-of-range hitbox
    /// point closes too; in range stays open and re-seeds chestX/Y.
    #[test]
    fn w4_g56_the_tracker_tick_closes_on_death_and_range() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
        // In range: stays open, no cue.
        assert_eq!(tick_tracker(&mut app), 0);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
        // The lens dies: 130 + close (:31342-31346). C# leaves
        // `voidLensChest` set for the rest of this tick and clears it on the
        // next tick's `chest == -1` branch (:31380-31384, c23690-c23692).
        app.projectiles.kill(idx);
        assert_eq!(tick_tracker(&mut app), 130);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_ne!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default(),
            "the force-close leaves the tracker set until the next tick"
        );
        assert_eq!(tick_tracker(&mut app), 0, "the next tick clears silently");
        assert_eq!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default(),
            "the chest == -1 branch clears the tracker (:31380-31384)"
        );
        // Re-open, then walk out of the Simple reach: 130 + close
        // (:31352-31359). The lens stays alive.
        let idx2 = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx2);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
        app.player.as_mut().unwrap().x += 400.0;
        assert_eq!(tick_tracker(&mut app), 130);
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_ne!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default(),
            "the out-of-range close keeps the tracker until the next tick"
        );
        assert_eq!(tick_tracker(&mut app), 0);
        assert_eq!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default()
        );
    }

    /// `:31311-31314`/`:31380-31384` — the tracker clears when another container
    /// owns the open state or the chest is closed; a tile-vault open
    /// (no tracker) never rides the lens close.
    #[test]
    fn w4_g56_the_tracker_clears_on_other_containers_and_tile_opens() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -5, "the vault opened");
        assert_ne!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default(),
            "the tracker latched on the open"
        );
        // Another container takes the open state: the tracker clears,
        // no cue (:31311-31314).
        app.player.as_mut().unwrap().chest = -2;
        assert_eq!(tick_tracker(&mut app), 0);
        assert_eq!(
            app.player.as_ref().unwrap().void_lens_chest,
            LensTracker::default()
        );
        // A tile-vault open (chest −5, NO tracker — the BankOpen arm) is
        // not a lens open: the tick answers 0 and the tile-range close
        // owns it (the chest.rs `tracked_open` gate).
        app.player.as_mut().unwrap().chest = -5;
        assert_eq!(tick_tracker(&mut app), 0);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
    }

    /// `IsProjectileInteractableAndInInteractionRange`
    /// (`Player.cs:23323-23339`): the hitbox's closest point decides the
    /// reach — a lens whose box edge is in range answers true even when
    /// its centre tile is outside the ±5/±3 region.
    #[test]
    fn w4_g56_the_range_probe_clamps_to_the_hitbox() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        // The box spans [px+90, px+120]: the closest point px+90 clamps
        // into the ±5 reach even though the centre px+105 sits further.
        let idx = spawn_lens(&mut app, px + 105.0, py);
        let proj = &app.projectiles.slots()[idx];
        assert!(
            lens_in_interaction_range(app.player.as_ref().unwrap(), proj),
            "the clamped edge is in reach"
        );
        // A dead lens never answers (:23325-23328).
        app.projectiles.kill(idx);
        let proj = &app.projectiles.slots()[idx];
        assert!(!lens_in_interaction_range(app.player.as_ref().unwrap(), proj));
    }

    /// c2641 — `TileReachCheckSettings.GetTileRegion` (`:59`):
    /// `HX = ceil((player.position.X + player.width) / 16) - 1 + x` reads
    /// `player.width` live (Rat 14 / Pixie 8, not the constant 20). Both
    /// the probe and `tick_tracker`'s range close use it.
    #[test]
    fn c2641_the_simple_reach_reads_the_live_player_width() {
        let mut app = lens_app();
        // Player box at tile (10..10.5): width 8 -> hx = ceil(168/16)-1+5
        // = 11-1+5 = 15; WIDTH 20 -> hx = ceil(180/16)-1+5 = 16.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 160.0;
            p.y = 160.0;
            p.width = 8.0;
        }
        // Lens box at x [257, 287]: the closest point to the player centre
        // truncates to tile 16, y stays inside 7..=15.
        let idx = spawn_lens(&mut app, 272.0, 181.0);
        let proj = &app.projectiles.slots()[idx];
        assert_eq!((proj.pos.x as i32) / 16, 16, "the clamped tile is 16");
        assert!(
            !lens_in_interaction_range(app.player.as_ref().unwrap(), proj),
            "live width 8: HX = 15 excludes tile 16"
        );
        app.player.as_mut().unwrap().width = 20.0;
        let proj = &app.projectiles.slots()[idx];
        assert!(
            lens_in_interaction_range(app.player.as_ref().unwrap(), proj),
            "width 20: HX = 16 includes tile 16"
        );
        // `tick_tracker`'s Simple reach close carries the same live width.
        // Force a tracked open state around the lens, then shrink the width:
        // the out-of-range tick closes with Item130.
        {
            let p = app.player.as_mut().unwrap();
            p.width = 8.0;
            p.chest = -5;
            p.void_lens_chest.set(idx, proj);
        }
        assert_eq!(tick_tracker(&mut app), 130, "live width 8 closes (:31352)");
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
    }

    /// c23684 — `ProjectileKey` stores the 14-bit generation
    /// (`ProjectileKey.cs:20`, `:31`) and compares packed keys: a slot whose
    /// raw generation exceeds 0x3FFF still resolves through the tracker.
    #[test]
    fn c23684_the_lookup_masks_the_generation_to_14_bits() {
        let mut app = lens_app();
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        app.projectiles.slots_mut()[idx].generation = 0x4000;
        let mut tracker = LensTracker::default();
        tracker.set(idx, &app.projectiles.slots()[idx]);
        assert_eq!(unpack_key(tracker.key).2, 0, "the key keeps the low 14 bits");
        assert_eq!(
            tracker.try_get_active(&app.projectiles),
            Some(idx),
            "raw generation 0x4000 matches the packed 14-bit key"
        );
    }

    /// c23685/c23686 — `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`) is
    /// `(int)v.X >> 4`: a negative lens centre at −17 px maps to tile −2,
    /// unlike the old `(pcx / 16.0) as i32` truncation (−1).
    #[test]
    fn c23685_the_lens_tile_point_floors_negative_coordinates() {
        let mut app = lens_app();
        let (_, cy) = app.player.as_ref().unwrap().center();
        let w = app.player.as_ref().unwrap().width;
        app.player.as_mut().unwrap().x = -17.0 - w * 0.5;
        let idx = spawn_lens(&mut app, -17.0, cy);
        aim(&mut app, Vec2::new(-17.0, cy));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -5, "the vault opens at the world edge");
        assert_eq!(p.chest_x, -2, "(-17) >> 4 = -2 (Utils.cs:1891-1894)");
    }

    /// c23687 — Entity.Hitbox is `new Rectangle((int)pos.X, (int)pos.Y, w, h)`;
    /// Rectangle.Contains' Right is `(int)pos.X + w`, so a negative fractional
    /// origin at x = −10.7 with w = 30 has Right 20, and mouse x 19 hovers.
    #[test]
    fn c23687_the_hover_right_edge_adds_the_width_after_truncation() {
        let mut app = lens_app();
        let (_, cy) = app.player.as_ref().unwrap().center();
        let w = app.player.as_ref().unwrap().width;
        // Lens centre 4.3 → top-left x = -10.7, box [-10.7, 19.3].
        app.player.as_mut().unwrap().x = 4.3 - w * 0.5;
        let idx = spawn_lens(&mut app, 4.3, cy);
        let origin_x = app.projectiles.slots()[idx].pos.x;
        assert!((origin_x + 10.7).abs() < 1e-4, "box origin {origin_x}");
        aim(&mut app, Vec2::new(19.5, cy)); // truncates to mouse x = 19
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -5,
            "x 19 < (int)-10.7 + 30 = 20 hovers; (int)(-10.7 + 30) = 19 would miss"
        );
    }

    /// c23689 — `Main.cs:38748-38764` never calls `NewCraftingUI.Close`, so
    /// the lens open leaves an already-open crafting panel open.
    #[test]
    fn c23689_the_lens_open_keeps_the_crafting_panel_open() {
        let mut app = lens_app();
        app.crafting_open = true;
        let (px, py) = app.player.as_ref().unwrap().center();
        let idx = spawn_lens(&mut app, px + 20.0, py);
        aim(&mut app, Vec2::new(px + 20.0, py));
        app.drop_right_edge = true;
        try_interacting(&mut app, idx);
        assert_eq!(app.player.as_ref().unwrap().chest, -5);
        assert!(app.crafting_open, "no NewCraftingUI.Close in the lens branch");
    }
}