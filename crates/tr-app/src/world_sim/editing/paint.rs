//! The paint-tool USE family of the editing loop (W4-g79): the Paintbrush /
//! Paint Roller / Paint Scraper and their Spectre variants
//! (`Player.PlaceThing_Paintbrush` / `PlaceThing_PaintRoller` /
//! `PlaceThing_PaintScraper`, `Player.cs:42208-42325`), the shared
//! `TryPainting` / `ApplyCoating` / `ApplyPaint` chain (`:42346-42424`) and the
//! scraper's long-moss harvest (`:42222-42268`), answered ahead of the
//! generic place route; `use_paint_tool` is imported by `editing`, so the
//! `update_editing` caller seam is unchanged.
//!
//! The tools consume a PAINT/COATING item from the inventory (the
//! `FindPaintOrCoating` pick, `Player.cs:42327-42344`), never the tool itself.
//! The world writes are the core's `edit::paint_tile` / `paint_wall` /
//! `paint_coat_tile` / `paint_coat_wall` (`WorldGen.cs:44548-44690`); the dust
//! (`paintEffect` / `paintCoatEffect`, `:44502-44546`) and the 63/64
//! broadcasts ride the app-side wrappers here (the broadcast through the
//! port's `request_edit` kinds 4..7, the `apply_edit` stand-in for
//! `MessageBuffer.cs:2991-3030`). The cursor item-icon
//! (`Player.cursorItemIconEnabled`) is set by the gates and cleared at the
//! `update_editing` head (`Main.MouseOversClear`, `Main.cs:47742-47752`, call
//! `:17310`); its draw site is the separate `DrawInterface_40` port (W4-g79 phase 5).

use glam::Vec2;
use tr_core::particles::Color;
use tr_core::{TILE_PX, edit};

use crate::app::App;
use crate::item::ItemSlot;
use crate::registry;

use super::super::items::spawn_item_drop_centre;
use super::{
    ONE_TICK_SECS, break_tile, held_use_time_ticks, mining_tile_range, start_use_timers,
    ticks_of, tile_in_reach_rect,
};

/// `ItemID.Sets.IsPaintScraper` (`ID/ItemID.cs:258`): `{1100, 1545}` - the Paint
/// Scraper and the Spectre Paint Scraper.
fn is_paint_scraper(kind: u16) -> bool {
    matches!(kind, 1100 | 1545)
}

/// The paint tool the held item is, if any. The brush family (1071/1543)
/// paints tiles, the roller family (1072/1544) paints walls, the scraper
/// family (1100/1545) strips paint/coatings and harvests long moss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaintTool {
    Brush,
    Roller,
    Scraper,
}

fn paint_tool(kind: u16) -> Option<PaintTool> {
    match kind {
        1071 | 1543 => Some(PaintTool::Brush),
        1072 | 1544 => Some(PaintTool::Roller),
        _ if is_paint_scraper(kind) => Some(PaintTool::Scraper),
        _ => None,
    }
}

/// The held item as `Player.inventory[selectedItem]` sees it
/// (`Player.cs:400-533`): while the cursor stack owns the live slot
/// (`selected == 58`, `SelectionState::cursor_selected`), the held item is
/// `Main.mouseItem`, not the underlying grid slot.
fn held_paint_item(app: &App) -> ItemSlot {
    if app.selection.cursor_selected {
        app.mouse_item
    } else {
        app.inventory[app.selected]
    }
}

/// `Player.IsInTileInteractionRange(tx, ty, TileReachCheckSettings.Simple,
/// item.tileBoost + blockRange)` (`Player.cs:32320-32324`) for the paint tools
/// (`:42210`/`:42293`/`:42311`): the mining reach rect plus the held item's
/// `tileBoost` and the builder `blockRange` (the Builder buff 107 / Toolbelt
/// 407, W4-g79 phase 4a).
fn paint_in_reach(app: &App, tx: i32, ty: i32, held: ItemSlot) -> bool {
    let (range_x, range_y) = mining_tile_range(app);
    let tile_boost = registry::get(held.kind).map_or(0, |d| d.tile_boost);
    let block_range = app.player.as_ref().map_or(0, |p| p.block_range);
    app.player.as_ref().is_some_and(|p| {
        tile_in_reach_rect(p, tx, ty, range_x, range_y, tile_boost + block_range)
    })
}

/// `Player.ApplyItemTime(sItem, multiplier)` (`Player.cs:4409-4418`): `val =
/// (int)(useTime * multiplier)`, floored at 1 when `useTime > 0`. The paint
/// chain re-arms the ACTION cadence with the tileSpeed (brush / scraper-tile)
/// or wallSpeed (roller / scraper-wall) multiplier. Returns the seconds.
fn apply_item_time_secs(app: &App, held: ItemSlot, multiplier: f32) -> f32 {
    let use_time = held_use_time_ticks(held);
    let mut val = (use_time as f32 * multiplier) as i32;
    if use_time > 0 {
        val = val.max(1);
    }
    val as f32 * ONE_TICK_SECS
}

/// The paint/coating item the tool applies — `Player.FindPaintOrCoating`
/// (`Player.cs:42327-42344`)'s pick, resolved to its inventory slot so the
/// consume can write it back. The ammo slots 54..57 win, else the first over
/// the flat 0..58 carry range (grid, coins, ammo). `None` = nothing stocked.
fn find_paint_slot(app: &App) -> Option<PaintSlot> {
    // `:42329-42335` — the ammo row first.
    for (i, s) in app.equip.ammo.iter().enumerate() {
        if s.count > 0 && crate::item::paint_or_coating(s.kind) {
            return Some(PaintSlot::Ammo(i));
        }
    }
    // `:42336-42342` — the flat 0..58 pass: grid 0..49, coins 50..53; its
    // ammo 54..57 are already covered by the first pass, so no second ammo
    // scan is needed (c25010).
    for (i, s) in app.inventory.iter().enumerate() {
        if s.count > 0 && crate::item::paint_or_coating(s.kind) {
            return Some(PaintSlot::Grid(i));
        }
    }
    for (i, s) in app.equip.coins.iter().enumerate() {
        if s.count > 0 && crate::item::paint_or_coating(s.kind) {
            return Some(PaintSlot::Coin(i));
        }
    }
    None
}

/// The inventory location of the `FindPaintOrCoating` pick — the port's split
/// arrays (`App.inventory` + `EquipSlots`) keep the C# 0..58 index order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaintSlot {
    Grid(usize),
    Coin(usize),
    Ammo(usize),
}

impl PaintSlot {
    fn get(self, app: &App) -> ItemSlot {
        match self {
            PaintSlot::Grid(i) => app.inventory[i],
            PaintSlot::Coin(i) => app.equip.coins[i],
            PaintSlot::Ammo(i) => app.equip.ammo[i],
        }
    }

    /// `targetItem.stack--; if (stack <= 0) SetDefaults(0)` (`Player.cs:42369-
    /// 42373` etc.): one paint/coating consumed, the slot emptied to air.
    fn consume_one(self, app: &mut App) {
        let slot = match self {
            PaintSlot::Grid(i) => &mut app.inventory[i],
            PaintSlot::Coin(i) => &mut app.equip.coins[i],
            PaintSlot::Ammo(i) => &mut app.equip.ammo[i],
        };
        slot.count = slot.count.saturating_sub(1);
        if slot.count == 0 {
            *slot = crate::item::EMPTY_SLOT;
        }
    }
}

/// `WorldGen.paintColor`'s dust carrier (`WorldGen.cs:44359-44472`): the byte
/// table's colour at the C# `Color`'s alpha — white 255 by default, the
/// negative-paint 30 arm alone writes `A = 150` (`:44469`). Shared with
/// `auto_paint`'s `paintEffect` so both editing paint effects keep that arm.
pub(super) fn paint_dust_color(color: u8) -> Color {
    let [r, g, b] = tr_core::tile_light::paint_color_bytes(color);
    Color::new(r, g, b, if color == 30 { 150 } else { 255 })
}

/// `WorldGen.coatingColor` (`WorldGen.cs:44474-44482`): 1 Glow =
/// (235, 170, 255, 255), 2 Echo = (180, 245, 255, 255), anything else
/// `Color.Transparent`.
fn coating_color(coating: u8) -> Color {
    match coating {
        1 => Color::new(235, 170, 255, 255),
        2 => Color::new(180, 245, 255, 255),
        _ => Color::TRANSPARENT,
    }
}

/// `WorldGen.coatingColors(tile, block)` (`WorldGen.cs:44484-44500`): the
/// Glow colour first when the bit rides, then the Echo colour — the list the
/// id-0 `paintCoatEffect` picks its per-dust colour from. Captured BEFORE the
/// coat write clears the bits (the C# reads it at the function head).
fn coating_colors(app: &App, tx: i32, ty: i32, block: bool) -> Vec<Color> {
    let mut colors = Vec::new();
    let Some(t) = app.world.tile(tx, ty) else {
        return colors;
    };
    let (glow, echo) = if block {
        (t.fullbright_block(), app.world.invisible_block(tx, ty))
    } else {
        (
            app.world.fullbright_wall(tx, ty),
            app.world.invisible_wall(tx, ty),
        )
    };
    if glow {
        colors.push(coating_color(1));
    }
    if echo {
        colors.push(coating_color(2));
    }
    colors
}

/// One `paintEffect` / `paintCoatEffect` dust (`WorldGen.cs:44510-44522` /
/// `:44528-44545`): `Dust.NewDust((x*16, y*16), 16, 16, 143, 0, 0, 50,
/// newColor)` then the `genRand.Next(2)` arm — noGravity + ×1.2 scale, else
/// ×0.5. The pool's own rolls ride the `UpdatePlayers` stream (the paint
/// runs in `Player.ItemCheck` under the `Main.cs:18034` swap), and so does
/// the arm: `WorldGen.genRand` IS `Main.rand` (`WorldGen.cs:4349`), i.e. the
/// same `UpdatePlayers` stream. It is exactly ONE draw per dust — no seeded
/// `FastRandom` stand-in (C5-3: the old stand-in spent a stream word to seed
/// a 48-bit LCG, which changed the branch value). `new_color` is this
/// dust's resolved colour (the id-0 coating arm picks per dust,
/// `Main.rand.Next(count)`).
fn one_paint_dust(app: &mut App, tx: i32, ty: i32, new_color: Color) {
    let ctx = app.spawn_ctx();
    let idx = app.dust.new_dust(
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        &ctx,
        &app.world,
        Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX),
        16,
        16,
        143,
        0.0,
        0.0,
        50,
        new_color,
        1.0,
    );
    // `WorldGen.cs:44513` / `:44536`: `WorldGen.genRand.Next(2)` against the
    // `UpdatePlayers` stream (the `genRand == Main.rand` indirection). It is
    // drawn UNCONDITIONALLY: C#'s `Dust.NewDust` may return the 6000 sentinel,
    // but `Main.dust[6000]` is a valid slot, so the word is always spent. The
    // port's sentinel slot is never scanned, so consume the draw first and
    // then drop the write.
    let roll = app
        .rngs
        .stream(crate::app::RngKey::UpdatePlayers)
        .next_max(2);
    if idx == tr_core::particles::DUST_SENTINEL {
        return;
    }
    let slot = app.dust.slot_mut(idx);
    if roll == 0 {
        slot.no_gravity = true;
        slot.scale *= 1.2;
    } else {
        slot.scale *= 0.5;
    }
}

/// `WorldGen.paintEffect(x, y, color, oldColor)` (`WorldGen.cs:44502-44523`):
/// ten dust 143 in the NEW paint's colour — the id-0 scrape falls back to the
/// OLD colour (`color2 = oldColor`, `:44505-44508`).
fn paint_effect(app: &mut App, tx: i32, ty: i32, color: u8, old_color: u8) {
    let color2 = if color == 0 { old_color } else { color };
    let new_color = paint_dust_color(color2);
    for _ in 0..10 {
        one_paint_dust(app, tx, ty, new_color);
    }
}

/// `WorldGen.paintCoatEffect(x, y, paintCoatId, oldColors)`
/// (`WorldGen.cs:44525-44546`): ten dust 143 in the coating's colour; the
/// id-0 clear picks each dust's colour from the PRE-write coating list via
/// `Main.rand.Next(oldColors.Count)` (`:44531-44534`) — the stage stream, not
/// the genRand stand-in.
fn paint_coat_effect(app: &mut App, tx: i32, ty: i32, coat_id: u8, old_colors: &[Color]) {
    let color = coating_color(coat_id);
    for _ in 0..10 {
        let mut new_color = color;
        if coat_id == 0 && !old_colors.is_empty() {
            let pick = app
                .rngs
                .stream(crate::app::RngKey::UpdatePlayers)
                .next_max(old_colors.len() as i32) as usize;
            new_color = old_colors[pick];
        }
        one_paint_dust(app, tx, ty, new_color);
    }
}

/// `WorldGen.paintTile(x, y, color, broadCast: true)` (`WorldGen.cs:44548-
/// 44570`): the C# order is dust FIRST (`paintEffect` `:44560-44563`), then
/// the colour write (`:44564`), then the broadcast (`SendData(63)`
/// `:44565-44568`) — the refusals (null/inactive/same colour) run before any
/// of the three. The old colour is read pre-write for the id-0 dust
/// fallback. The broadcast is the port's `request_edit` kind 4 (tile paint)
/// — `apply_edit` replays it.
fn paint_tile_broadcast(app: &mut App, tx: i32, ty: i32, color: u8) -> bool {
    let Some(t) = app.world.tile(tx, ty).copied() else {
        return false;
    };
    if !t.active() || t.paint() == color {
        return false;
    }
    paint_effect(app, tx, ty, color, t.paint());
    // The pre-gates above mirror the core's refusals, so the write always
    // lands here — the core call stays the authoritative gate.
    if !edit::paint_tile(&mut app.world, tx, ty, color) {
        return false;
    }
    app.request_edit(tx, ty, 4, color as u16);
    app.world_key = None;
    true
}

/// `WorldGen.paintWall(x, y, color, broadCast: true)` (`WorldGen.cs:44668-
/// 44690`): the wall colour write; here the broadcast (`SendData(64)`,
/// `:44681-44684`) precedes the dust (`:44685-44688`) — the C#'s wall order
/// differs from the tile's. Kind 5 = wall paint.
fn paint_wall_broadcast(app: &mut App, tx: i32, ty: i32, color: u8) -> bool {
    let old = app.world.wall_paint(tx, ty);
    if !edit::paint_wall(&mut app.world, tx, ty, color) {
        return false;
    }
    app.request_edit(tx, ty, 5, color as u16);
    app.world_key = None;
    paint_effect(app, tx, ty, color, old);
    true
}

/// `WorldGen.paintCoatTile(x, y, id, broadcast: true)` (`WorldGen.cs:44572-
/// 44618`): the old coating colours are captured BEFORE the write (the C#
/// reads `coatingColors` at the head, `:44579`); the broadcast (`63` with
/// `number7 = 1f`, `:44609-44612`) precedes the dust (`:44613-44616`). Kind 6
/// = tile coating (the `apply_edit` arm reads the id out of `tile`).
fn paint_coat_tile_broadcast(app: &mut App, tx: i32, ty: i32, coat_id: u8) -> bool {
    let old_colors = coating_colors(app, tx, ty, true);
    let (applied, kill) = edit::paint_coat_tile_kill(
        &mut app.world,
        tx,
        ty,
        coat_id,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    if !applied {
        return false;
    }
    // A06-0032 — the 0/2 arms' `SquareTileFrame` cascade's full `TileKill`
    // record (nested `Check*` -> `KillTile` per-cell drops, events, liquid
    // wakes, CheckTorch drops; `WorldGen.cs:87772` -> `:64584`) resolves
    // inline before the 63 relay on the UpdatePlayers stream.
    if !kill.is_blank() {
        super::resolve_edit_kills_on_stream(
            app,
            vec![kill],
            Some(crate::app::RngKey::UpdatePlayers),
        );
    }
    app.request_edit(tx, ty, 6, coat_id as u16);
    app.world_key = None;
    paint_coat_effect(app, tx, ty, coat_id, &old_colors);
    true
}

/// `WorldGen.paintCoatWall(x, y, id, broadcast: true)` (`WorldGen.cs:44620-
/// 44666`): the wall twin — head colours, write, `64`+1f broadcast, dust.
/// Kind 7 = wall coating.
fn paint_coat_wall_broadcast(app: &mut App, tx: i32, ty: i32, coat_id: u8) -> bool {
    let old_colors = coating_colors(app, tx, ty, false);
    if !edit::paint_coat_wall(&mut app.world, tx, ty, coat_id) {
        return false;
    }
    app.request_edit(tx, ty, 7, coat_id as u16);
    app.world_key = None;
    paint_coat_effect(app, tx, ty, coat_id, &old_colors);
    true
}

/// `Player.ApplyPaint` (`Player.cs:42394-42424`): the same-colour refusal
/// BEFORE the write (`tile.color() != paint` / `wallColor() != paint`,
/// `:42399`/`:42412` — the core `paint_tile`/`paint_wall` refuse it again),
/// then the consume + the speed-scaled `ApplyItemTime` (wallSpeed on walls,
/// tileSpeed on tiles). The `applyItemAnimation: false` callers are the
/// unported auto-paint-on-build tails.
fn apply_paint(app: &mut App, tx: i32, ty: i32, wall: bool, slot: PaintSlot, paint: u8) -> bool {
    let already = if wall {
        app.world.wall_paint(tx, ty) == paint
    } else {
        app.world.tile(tx, ty).is_some_and(|t| t.paint() == paint)
    };
    if already {
        return false;
    }
    let wrote = if wall {
        paint_wall_broadcast(app, tx, ty, paint)
    } else {
        paint_tile_broadcast(app, tx, ty, paint)
    };
    if !wrote {
        return false;
    }
    slot.consume_one(app);
    let held = held_paint_item(app);
    let mult = app.player.as_ref().map_or(1.0, |p| {
        if wall { p.wall_speed_multiplier() } else { p.tile_speed_multiplier() }
    });
    app.item_time = apply_item_time_secs(app, held, mult);
    // A05-0145 — `SetItemTime` writes both (`Player.cs:4394-4401`).
    app.item_time_max = app.item_time;
    true
}

/// `Player.ApplyCoating` (`Player.cs:42362-42392`): the coating write (the
/// core's bit arms own the same-state refusals), the consume and the
/// speed-scaled cadence.
fn apply_coating(app: &mut App, tx: i32, ty: i32, wall: bool, slot: PaintSlot, coat: u8) -> bool {
    let wrote = if wall {
        paint_coat_wall_broadcast(app, tx, ty, coat)
    } else {
        paint_coat_tile_broadcast(app, tx, ty, coat)
    };
    if !wrote {
        return false;
    }
    slot.consume_one(app);
    let held = held_paint_item(app);
    let mult = app.player.as_ref().map_or(1.0, |p| {
        if wall { p.wall_speed_multiplier() } else { p.tile_speed_multiplier() }
    });
    app.item_time = apply_item_time_secs(app, held, mult);
    app.item_time_max = app.item_time;
    true
}

/// `Player.TryPainting` (`Player.cs:42346-42360`): the `FindPaintOrCoating`
/// pick, then the coating arm FIRST (`paintCoating != 0`) and the paint arm
/// (`paint != 0`). C# passes the live `item` reference to `ApplyCoating`,
/// which resets a consumed stack to air (`SetDefaults(0)`), and then re-reads
/// `item.paint` — so the paint arm re-reads the live slot here too. (No
/// shipped `ItemDef` carries both fields; the order is still required.)
fn try_painting(app: &mut App, tx: i32, ty: i32, wall: bool) -> bool {
    let Some(slot) = find_paint_slot(app) else {
        return false;
    };
    let coat = registry::get(slot.get(app).kind).map_or(0, |d| d.paint_coating) as u8;
    let mut wrote = false;
    if coat != 0 {
        wrote |= apply_coating(app, tx, ty, wall, slot, coat);
    }
    // A05-C1019 — `Player.cs:42355` (`if (item.paint != 0)`): re-read the live
    // slot AFTER `ApplyCoating`, which may have emptied the last item to air.
    let paint = registry::get(slot.get(app).kind).map_or(0, |d| d.paint) as u8;
    if paint != 0 {
        wrote |= apply_paint(app, tx, ty, wall, slot, paint);
    }
    wrote
}

/// `Player.PlaceThing_PaintScraper_TryScraping`'s cell gate
/// (`Player.cs:42273`): the cell must carry SOMETHING to strip — a
/// painted/coated wall OR a painted/coated active tile (the C#'s bit-or
/// composition). The icon arms on the gate alone, before the action tick.
fn scraper_cell_scrapable(app: &App, tx: i32, ty: i32) -> bool {
    let Some(t) = app.world.tile(tx, ty).copied() else {
        return false;
    };
    let wall_scrapable = t.wall > 0
        && (app.world.wall_paint(tx, ty) > 0
            || app.world.invisible_wall(tx, ty)
            || app.world.fullbright_wall(tx, ty));
    let tile_scrapable = t.active()
        && (t.paint() > 0 || app.world.invisible_block(tx, ty) || t.fullbright_block());
    wall_scrapable || tile_scrapable
}

/// `Player.PlaceThing_PaintScraper_TryScraping` (`Player.cs:42270-42289`):
/// the scrape order is the C#'s short-circuit chain: tile paint 0, tile
/// coating 0 (tileSpeed), else wall paint 0, wall coating 0 (wallSpeed) —
/// ONE `ApplyItemTime` per action tick, no paint consumed (the scraper
/// strips, it never applies). The cell gate + icon ran in the caller.
fn scraper_try_scraping(app: &mut App, tx: i32, ty: i32, held: ItemSlot) -> bool {
    if !scraper_cell_scrapable(app, tx, ty) {
        return false;
    }
    let tile_mult = app.player.as_ref().map_or(1.0, |p| p.tile_speed_multiplier());
    let wall_mult = app.player.as_ref().map_or(1.0, |p| p.wall_speed_multiplier());
    // `:42280-42283` — the tile arms first (short-circuit `||`).
    if paint_tile_broadcast(app, tx, ty, 0) || paint_coat_tile_broadcast(app, tx, ty, 0) {
        app.item_time = apply_item_time_secs(app, held, tile_mult);
        app.item_time_max = app.item_time;
        return true;
    }
    // `:42284-42287` — then the wall arms.
    if paint_wall_broadcast(app, tx, ty, 0) || paint_coat_wall_broadcast(app, tx, ty, 0) {
        app.item_time = apply_item_time_secs(app, held, wall_mult);
        app.item_time_max = app.item_time;
        return true;
    }
    false
}

/// `Player.PlaceThing_PaintScraper_LongMoss`'s cell gate + icon
/// (`Player.cs:42224-42228`): the LongMoss 184 cell arms the icon BEFORE the
/// `ItemTimeIsZero` gate — the harvest itself waits for the action tick.
fn scraper_long_moss_icon(app: &mut App, tx: i32, ty: i32) -> bool {
    let moss = app.world.tile(tx, ty).is_some_and(|t| t.kind == 184);
    if moss {
        if let Some(p) = app.player.as_mut() {
            p.cursor_item_icon_enabled = true;
        }
    }
    moss
}

/// `Player.PlaceThing_PaintScraper_LongMoss` (`Player.cs:42222-42268`): the
/// LongMoss 184 harvest. The `frameX / 22` style is read BEFORE the kill; the
/// drop is the `4349 + style` base with the five switch overrides
/// (`:42247-42265`), rolled at `Main.rand.Next(9) == 0` on the `UpdatePlayers`
/// stream and spawned at `new Point(x, y).ToWorldCoordinates()` = the cell
/// CENTRE `(x*16+8, y*16+8)` with `ReserveForLocalPlayer` (the
/// `enemyGrabDelayTime = DefaultGrabDelay` arm, `Item.cs:41949-41952`).
/// The `SendData(17, …, 0, x, y)` client kill
/// (`:42241-42244`) is the port's `request_edit` kind 0 inside `break_tile`.
/// The kill itself is the shared `break_tile` route (the pick-break
/// precedent). The cell gate + icon ran in the caller.
fn scraper_long_moss(app: &mut App, tx: i32, ty: i32, held: ItemSlot) -> bool {
    let Some(t) = app.world.tile(tx, ty).copied() else {
        return false;
    };
    if t.kind != 184 {
        return false;
    }
    let frame_x = i32::from(t.frame_x);
    break_tile(app, tx, ty);
    // `:42235-42239` — a refused kill (the `CanKillTile` gate) leaves the
    // moss standing: no cadence, no drop roll.
    if app.world.tile(tx, ty).is_some_and(|t| t.active()) {
        return false;
    }
    // `:42240` — the plain `ApplyItemTime(item)` (no multiplier).
    app.item_time = held_use_time_ticks(held).max(0) as f32 * ONE_TICK_SECS;
    app.item_time_max = app.item_time;
    // `:42245-42266` — the 1-in-9 drop roll.
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    if rng.next_max(9) == 0 {
        let style = frame_x / 22;
        let kind = match style {
            6 => 4377,
            7 => 4378,
            8 => 4389,
            9 => 5127,
            10 => 5128,
            _ => 4349 + style,
        };
        // c25013 — `RequestNewItem` writes `worldItem.Center = centre`
        // (`Item.cs:41928`), so the 16×16 box sits at `centre - SIZE/2`; the
        // centre seam carries the two scatter draws in C# order.
        let centre = Vec2::new(tx as f32 * TILE_PX + 8.0, ty as f32 * TILE_PX + 8.0);
        let drop_pos = centre - Vec2::splat(crate::item::SIZE * 0.5);
        let before_len = app.items.len();
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        spawn_item_drop_centre(&mut app.items, rng, kind as u16, 1, centre);
        let slot = if app.items.len() > before_len {
            Some(before_len)
        } else {
            app.items
                .iter()
                .rposition(|d| d.kind == kind as u16 && d.pos == drop_pos)
        };
        if let Some(i) = slot {
            if let Some(drop) = app.items.get_mut(i) {
                // c25012 — `Item.cs:41949-41952`: `ReserveForLocalPlayer` arms
                // `enemyGrabDelayTime = WorldItem.DefaultGrabDelay` (100) in
                // every mode. (The MP `ReserveFor` hold/`22 ItemOwner` has no
                // server seam in the world_sim edit path.)
                drop.apply_enemy_grab_delay();
            }
        }
    }
    true
}

/// The paint-tool USE family — `Player.PlaceThing`'s brush → roller →
/// scraper order (`Player.cs:39976-39978`), the three `PlaceThing_Paint*`
/// gates (`:42208-42325`). `starting`/`inside_swing` are the caller's
/// `ItemCheck` start/action windows; the arm owns its swing start (the
/// brush/roller/scraper are `autoReuse` 15-anim/10-time tools,
/// `Item.cs:11278-11285`/`:11286-11293`/`:11402-11409`) and its
/// `ApplyItemTime` cadence.
/// Returns whether the held item IS a paint tool (the caller's place route
/// must not compete — the tools place no tile/wall).
pub(super) fn use_paint_tool(
    app: &mut App,
    tx: i32,
    ty: i32,
    starting: bool,
    inside_swing: bool,
) -> bool {
    let held = held_paint_item(app);
    let Some(tool) = paint_tool(held.kind) else {
        return false;
    };
    if held.count == 0 {
        return true;
    }
    // `Player.PlaceThing` runs every tick from `ItemCheck_OwnerOnlyCode`
    // (`Player.cs:39976-39978`): the `PlaceThing_Paint*` gates set
    // `cursorItemIconEnabled = true` right after their reach + cell gates
    // and BEFORE the `ItemTimeIsZero && itemAnimation > 0 && controlUseItem`
    // action gate (`:42277`/`:42228`/`:42301`/`:42319`). The icon therefore
    // arms on hover alone — a held LMB is not required and `mouseInterface`
    // (which only zeroes `controlUseItem`) does not suppress it.
    let in_reach = paint_in_reach(app, tx, ty, held);
    let scrapable = matches!(tool, PaintTool::Scraper)
        && app.world.in_bounds(tx, ty)
        && scraper_cell_scrapable(app, tx, ty);
    let mut moss = false;
    if in_reach {
        match tool {
            PaintTool::Brush => {
                // `:42317-42319`: the ACTIVE-tile gate, then the icon.
                if app.world.tile(tx, ty).is_some_and(|t| t.active()) {
                    if let Some(p) = app.player.as_mut() {
                        p.cursor_item_icon_enabled = true;
                    }
                }
            }
            PaintTool::Roller => {
                // `:42299-42301`: the wall > 0 gate, then the icon.
                if app.world.tile(tx, ty).is_some_and(|t| t.wall > 0) {
                    if let Some(p) = app.player.as_mut() {
                        p.cursor_item_icon_enabled = true;
                    }
                }
            }
            PaintTool::Scraper => {
                // `:42214-42217`: the null-tile gate, then TryScraping
                // (`:42273-42277`: cell gate → icon) and LongMoss
                // (`:42224-42228`: type 184 → icon).
                if app.world.in_bounds(tx, ty) {
                    if scrapable {
                        if let Some(p) = app.player.as_mut() {
                            p.cursor_item_icon_enabled = true;
                        }
                    }
                    moss = scraper_long_moss_icon(app, tx, ty);
                }
            }
        }
    }
    // `Player.PlaceThing` runs under `controlUseItem` = the LEFT mouse button
    // (`GameInput/TriggersSet.cs:837-843`; copied in `Player.cs:17171`; the
    // paint gates read it at `:42320`/`:42302`/`:42278`/`:42229`).
    // The port maps `controlUseItem` to `mine_down` (the same mapping the
    // mining/weapon route uses), NOT the right-button `place_down` this arm
    // used to require; `mouseInterface` zeroes it. Only the swing/action
    // gates read it — the icon above is already set.
    if app.mouse_interface_now() || !app.mine_down {
        return true;
    }
    // `ItemCheck_CheckCanUse_Inner` (`Player.cs:52785-52800`): the brush and
    // roller refuse the use START when inventory[0..58] holds no
    // PaintOrCoating item — no swing, no UseSound (the scraper has no such
    // gate; paint slots air out on their last stack in ApplyPaint /
    // ApplyCoating, `:42369-42372`/`:42401-42404`, so `find_paint_slot`'s
    // `count > 0` scan matches the C# type check).
    if matches!(tool, PaintTool::Brush | PaintTool::Roller) && find_paint_slot(app).is_none() {
        return true;
    }
    // The use start: `ItemCheck_StartActualUse` → `ApplyItemAnimation` + the
    // UseSound (`Player.cs:43194`, `:52381-52422`): the swing arms on the
    // press edge like the generic place route, BEFORE the reach gate — the
    // reach check lives only inside `PlaceThing_Paint*` and guards the paint
    // ACTION, not the swing (`:42311-42324`).
    // A05-0063 — `Player.ItemCheck`'s use-start gate (`Player.cs:43143`)
    // requires `!selectedItemState.HasBufferedChange`, and
    // `ItemCheck_CheckCanUse_Inner` (`Player.cs:52704-52707`) refuses every
    // use while `Main.LocalPlayerHasPendingInventoryActions()` (an armed
    // `FakeCursorItem`, not a held `mouseItem` — A01-0002); the port's
    // `use_attempt` also carries `!pending_item_reuse` (the pre-decrement
    // `itemAnimation == 0` half). Without a successful start `itemAnimation`
    // stays 0, so the `ItemTimeIsZero && itemAnimation > 0 && controlUseItem`
    // action gates (`:42320`/`:42302`/`:42278`/`:42229`) stay shut: no swing,
    // no UseSound, no paint. A mid-swing action (`inside_swing`) is NOT
    // vetoed — the C# `PlaceThing_Paint*` gates read `itemAnimation > 0` only.
    let start_allowed = starting
        && !app.selection.has_buffered_change()
        && !crate::app::clicks::local_player_has_pending_inventory_actions(app)
        && !app.pending_item_reuse;
    if start_allowed {
        start_use_timers(app, held);
    }
    if !in_reach {
        return true;
    }
    let action = inside_swing || (start_allowed && app.item_time <= 0.0);
    match tool {
        PaintTool::Brush => {
            // `PlaceThing_Paintbrush` (`:42309-42325`): the ACTIVE-tile gate,
            // then `TryPainting` on tiles.
            if !app.world.tile(tx, ty).is_some_and(|t| t.active()) {
                return true;
            }
            if action {
                try_painting(app, tx, ty, false);
            }
        }
        PaintTool::Roller => {
            // `PlaceThing_PaintRoller` (`:42291-42307`): the wall > 0 gate,
            // then `TryPainting(paintingAWall: true)`.
            if !app.world.tile(tx, ty).is_some_and(|t| t.wall > 0) {
                return true;
            }
            if action {
                try_painting(app, tx, ty, true);
            }
        }
        PaintTool::Scraper => {
            // `PlaceThing_PaintScraper` (`:42208-42220`): the null-tile gate,
            // then TryScraping FIRST and LongMoss — both called
            // unconditionally inside the reach gate, each owning its own
            // cell gate + icon (which arm every tick, `:42228`/`:42277`
            // precede the `ItemTimeIsZero` gates) and its own action gate.
            if !app.world.in_bounds(tx, ty) {
                return true;
            }
            if action {
                if scrapable {
                    scraper_try_scraping(app, tx, ty, held);
                }
                // The moss arm re-reads the action gate AFTER the scrape
                // (`:42229`): a scrape that landed re-armed `item_time`, so
                // the moss harvest waits for the next action tick.
                if moss && ticks_of(app.item_time) <= 0 && app.swing > 0.0 {
                    scraper_long_moss(app, tx, ty, held);
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::FLAG_ACTIVE;

    /// A paint-tool rig: the 40x40 stone-floor world, the player three tiles
    /// right of (10, 20) (inside the base reach), the held tool selected and
    /// the use button down. The camera parks on the target cell so the dust
    /// spawn cull keeps it on screen; the `UpdatePlayers` stream is pinned
    /// (the dust/genRand rolls draw it lazily otherwise).
    fn paint_app(tool: u16) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 13.0 * TILE_PX;
        p.y = 20.0 * TILE_PX;
        app.player = Some(p);
        app.camera = Vec2::new(10.0 * TILE_PX + 8.0, 20.0 * TILE_PX + 8.0);
        app.inventory[app.selected] = slot(tool, 1);
        app.mine_down = true;
        // The full dust budget — the default 0 would put every slot past
        // the pressure bands (`Dust.cs:114-152`).
        app.gfx_quality.max_dust_to_draw = 6000;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) =
            tr_core::UnifiedRandom::new(0);
        app
    }

    /// The brush paints the active tile, burns ONE paint from the ammo slot
    /// first (`FindPaintOrCoating`'s 54..57 preference) and re-arms the
    /// tileSpeed cadence — 10 ticks unspeeded (`Player.cs:42309-42325` →
    /// `TryPainting` `:42346-42360` → `ApplyPaint` `:42394-42424`,
    /// `Item.cs:11282` useTime 10).
    #[test]
    fn w4_g79_the_brush_paints_the_tile_and_consumes_the_ammo_paint() {
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2); // Red Paint in the ammo row
        app.inventory[5] = slot(1074, 9); // Orange in the grid — loses
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "Red landed");
        assert_eq!(app.equip.ammo[0].count, 1, "one ammo paint consumed");
        assert_eq!(app.inventory[5].count, 9, "the grid paint untouched");
        assert_eq!(app.inventory[app.selected].count, 1, "the tool stays");
        assert_eq!(ticks_of(app.item_time), 10, "the plain tileSpeed cadence");
        assert!(app.player.as_ref().unwrap().cursor_item_icon_enabled);
        // The dust: ten 143 particles in the Red bytes (255, 0, 0).
        let dusts: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 143)
            .collect();
        assert_eq!(dusts.len(), 10, "paintEffect spawns ten");
        assert!(dusts.iter().all(|d| d.color == Color::new(255, 0, 0, 255)));
    }

    /// The same-colour refusal keeps the paint AND the cadence
    /// (`ApplyPaint`'s `tile.color() != paint` gate, `Player.cs:42412`).
    #[test]
    fn w4_g79_the_brush_refuses_the_same_colour_without_consuming() {
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2);
        assert!(edit::paint_tile(&mut app.world, 10, 20, 1));
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.equip.ammo[0].count, 2, "nothing consumed");
        assert_eq!(app.item_time, 0.0, "no cadence re-arm on the refusal");
    }

    /// The roller needs a wall (`PlaceThing_PaintRoller`'s `wall > 0` gate,
    /// `Player.cs:42299`) and paints the WALL colour, not the tile's.
    #[test]
    fn w4_g79_the_roller_paints_the_wall_behind_the_tile() {
        let mut app = paint_app(1072);
        let i = app.world.index(10, 20);
        app.world.tiles[i].wall = 1;
        app.equip.ammo[0] = slot(1073, 1);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.wall_paint(10, 20), 1, "the wall took Red");
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "tile untouched");
        assert_eq!(app.equip.ammo[0], crate::item::EMPTY_SLOT, "last one air");
        // The wall-less cell refuses before the icon.
        let mut app = paint_app(1072);
        app.equip.ammo[0] = slot(1073, 1);
        let i = app.world.index(10, 19);
        app.world.tiles[i].flags &= !FLAG_ACTIVE;
        assert!(use_paint_tool(&mut app, 10, 19, true, false));
        assert_eq!(app.equip.ammo[0].count, 1);
        assert!(!app.player.as_ref().unwrap().cursor_item_icon_enabled);
    }

    /// The Glow coating rides the coating arm (`TryPainting`'s
    /// `paintCoating != 0` first, `Player.cs:42351-42354`): the fullbright
    /// bit lands, the coating consumed, the tile paint untouched.
    #[test]
    fn w4_g79_the_brush_applies_the_glow_coating() {
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(4668, 1); // Glow Paint
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert!(app.world.tile(10, 20).unwrap().fullbright_block());
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0);
        assert_eq!(app.equip.ammo[0], crate::item::EMPTY_SLOT);
        // The coating dust: ten 143 in the Glow colour (235, 170, 255).
        let glow = Color::new(235, 170, 255, 255);
        let n = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 143 && d.color == glow)
            .count();
        assert_eq!(n, 10, "paintCoatEffect's Glow colour");
    }

    /// A05-C1019 — `Player.TryPainting` (`Player.cs:42346-42360`) passes the
    /// live `item` reference: `ApplyCoating` empties a consumed last item
    /// (`targetItem.SetDefaults(0)`, `:42372`/`:42385`) and the following
    /// `if (item.paint != 0)` (`:42355`) reads the updated item. The port
    /// must re-read the live slot after `apply_coating` instead of a
    /// pre-coating snapshot. (No shipped `ItemDef` has both paint and
    /// paint_coating, so this pins the source shape directly.)
    #[test]
    fn a5_c1019_try_painting_rereads_the_live_slot_after_coating() {
        let src = include_str!("paint.rs").replace("\r\n", "\n");
        let prod = src
            .split_once("#[cfg(test)]")
            .map_or(src.as_str(), |(production, _)| production);
        let tail = prod
            .split("fn try_painting(app: &mut App, tx: i32, ty: i32, wall: bool) -> bool {")
            .nth(1)
            .expect("try_painting present");
        let body = &tail[..tail.find("\n}\n").expect("fn body end")];
        let coat_call = body.find("apply_coating(app").expect("coating arm");
        let live_read = body
            .rfind("slot.get(app)")
            .expect("live slot re-read");
        assert!(
            live_read > coat_call,
            "the paint read comes from the live slot AFTER apply_coating"
        );
        assert!(
            !body[..coat_call].contains("let paint"),
            "no paint snapshot before the coating arm"
        );
    }

    /// The scraper strips the tile paint FIRST (the `||` chain,
    /// `Player.cs:42280-42287`), consumes nothing and re-arms tileSpeed; a
    /// second action tick takes the wall paint behind it at wallSpeed.
    #[test]
    fn w4_g79_the_scraper_strips_tile_then_wall_without_consuming() {
        let mut app = paint_app(1100);
        let i = app.world.index(10, 20);
        app.world.tiles[i].wall = 1;
        assert!(edit::paint_tile(&mut app.world, 10, 20, 1));
        assert!(edit::paint_wall(&mut app.world, 10, 20, 2));
        app.equip.ammo[0] = slot(1073, 3); // paint aboard — never burned
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "tile stripped");
        assert_eq!(app.world.wall_paint(10, 20), 2, "the wall waits its turn");
        assert_eq!(ticks_of(app.item_time), 10, "tileSpeed cadence");
        assert_eq!(app.equip.ammo[0].count, 3, "the scraper consumes nothing");
        // The next action tick (mid-swing) takes the wall.
        app.item_time = 0.0;
        assert!(use_paint_tool(&mut app, 10, 20, false, true));
        assert_eq!(app.world.wall_paint(10, 20), 0, "wall stripped");
    }

    /// The scraper's coating clear: the id-0 arm needs a bit set
    /// (`WorldGen.cs:44584-44588`), the dust picks from the PRE-write
    /// coating colours, and the bare cell refuses the whole scrape. The
    /// scrape's own break-dust is filtered out by the 143 type.
    #[test]
    fn w4_g79_the_scraper_clears_the_coating_and_refuses_the_bare_cell() {
        let mut app = paint_app(1100);
        assert!(edit::paint_coat_tile(
            &mut app.world,
            10,
            20,
            1,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers)
        ));
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert!(!app.world.tile(10, 20).unwrap().fullbright_block());
        // The id-0 dust colour is the OLD Glow colour, not Transparent.
        let glow = Color::new(235, 170, 255, 255);
        let n = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 143 && d.color == glow)
            .count();
        assert_eq!(n, 10, "the clear dust rides the old coating colour");
        // The bare cell: no icon, no cadence.
        let mut app = paint_app(1100);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert!(!app.player.as_ref().unwrap().cursor_item_icon_enabled);
        assert_eq!(app.item_time, 0.0);
    }

    /// The paint tools ride the LEFT use button (`controlUseItem`,
    /// `GameInput/TriggersSet.cs:837-843`; gates at `Player.cs:42320`/
    /// `:42302`): a held right button (the placement route) never paints;
    /// the left button does.
    #[test]
    fn c5_1_paint_tools_use_the_left_button_not_the_placement_button() {
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 1);
        app.mine_down = false;
        app.place_down = true;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(
            app.world.tile(10, 20).unwrap().paint(),
            0,
            "the right (placement) button never paints"
        );
        app.place_down = false;
        app.mine_down = true;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(
            app.world.tile(10, 20).unwrap().paint(),
            1,
            "the left (controlUseItem) button paints"
        );
    }

    /// C5-2: Paintbrush/Roller/Scraper are `autoReuse: true`
    /// (`Item.cs:11278-11293`; `itemdata.rs` ids 1071/1072), so holding the use button
    /// must keep the swing alive and paint a fresh cell each cadence. The old
    /// right-button gate left a held button with at most two actions (press +
    /// one mid-swing). Driving the real `update_editing` loop with a held
    /// left button and a fresh colour each tick must consume several paints.
    #[test]
    fn c5_2_a_held_paintbrush_keeps_painting() {
        let mut app = paint_app(1071);
        let screen = Vec2::new(800.0, 600.0);
        // Park the cursor on the target cell through the camera projection
        // (`world_pos = camera + (mouse - screen/2) / zoom`).
        app.mouse_pos = (Vec2::new(10.0 * TILE_PX + 8.0, 20.0 * TILE_PX + 8.0) - app.camera)
            * app.zoom
            + screen * 0.5;
        app.equip.ammo[0] = slot(1073, 200);
        // One idle tick arms the press edge, then hold the left button.
        app.mine_down = false;
        super::super::update_editing(&mut app, 1.0 / 60.0, screen);
        app.mine_down = true;
        let before = app.equip.ammo[0].count;
        for t in 0..60 {
            // A fresh colour each tick so every action tick lands a write
            // (the same-colour refusal would otherwise stall the cadence).
            app.equip.ammo[0].kind = 1073 + (t % 8) as u16;
            super::super::update_editing(&mut app, 1.0 / 60.0, screen);
        }
        let used = before - app.equip.ammo[0].count;
        assert!(
            used >= 6,
            "a held autoReuse paintbrush keeps painting (used {used}, expected >= 6: useTime 10 over 60 ticks)"
        );
    }

    /// The LongMoss harvest (`Player.cs:42222-42268`): the 184 cell breaks,
    /// the plain `ApplyItemTime` (10 ticks) re-arms, and the 1-in-9 roll
    /// drops the `4349 + frameX/22` item at the cell centre. The seed scan
    /// finds a firing seed; the style-6 override (4377) is pinned directly.
    #[test]
    fn w4_g79_the_scraper_harvests_the_long_moss() {
        let mut saw_drop = false;
        for seed in 0..40i32 {
            let mut app = paint_app(1100);
            let i = app.world.index(10, 19);
            app.world.tiles[i] = tr_core::tile::Tile {
                kind: 184,
                frame_x: 6 * 22, // style 6 → the 4377 override
                ..Default::default()
            };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers) =
                tr_core::UnifiedRandom::new(seed);
            assert!(use_paint_tool(&mut app, 10, 19, true, false));
            assert!(
                !app.world.tile(10, 19).unwrap().active(),
                "the moss broke"
            );
            assert_eq!(ticks_of(app.item_time), 10, "the plain cadence");
            if let Some(drop) = app.items.first() {
                assert_eq!(drop.kind, 4377, "the style-6 override");
                assert_eq!(
                    drop.center(),
                    Vec2::new(10.0 * TILE_PX + 8.0, 19.0 * TILE_PX + 8.0),
                    "the drop box is centred on the cell centre (c25013)"
                );
                assert_eq!(
                    drop.enemy_grab_delay_time, 100,
                    "ReserveForLocalPlayer arms enemyGrabDelayTime = DefaultGrabDelay (c25012)"
                );
                saw_drop = true;
                break;
            }
        }
        assert!(saw_drop, "some seed fires the Next(9)==0 drop");
    }

    /// The reach gate answers before the icon/swing (`Player.cs:42311`):
    /// the Spectre brush's tileBoost 3 + the Toolbelt blockRange widen the
    /// rect, the plain brush refuses the same cell.
    #[test]
    fn w4_g79_the_paint_reach_reads_tile_boost_plus_block_range() {
        // Player at tile 19, target tile 10 — 9 left. The plain brush's
        // 5-wide rect refuses (lx = 14); the Spectre brush (+3) with the
        // Toolbelt's blockRange (+1) reaches (5+3+1 = 9, lx = 10).
        let mut app = paint_app(1071);
        app.player.as_mut().unwrap().x = 19.0 * TILE_PX;
        app.equip.ammo[0] = slot(1073, 1);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "out of reach");
        assert!(!app.player.as_ref().unwrap().cursor_item_icon_enabled);
        let mut app = paint_app(1543);
        app.player.as_mut().unwrap().x = 19.0 * TILE_PX;
        app.player.as_mut().unwrap().block_range = 1;
        app.equip.ammo[0] = slot(1073, 1);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "boosted reach");
    }

    /// The Builder buff's tileSpeed (+0.25 → ×0.8) scales the action cadence:
    /// `(int)(10 * 0.8) = 8` ticks (`Player.cs:4409-4418`).
    #[test]
    fn w4_g79_the_builder_speed_scales_the_paint_cadence() {
        let mut app = paint_app(1071);
        app.player.as_mut().unwrap().tile_speed_bonus = 0.25;
        app.equip.ammo[0] = slot(1073, 1);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(ticks_of(app.item_time), 8, "the ×0.8 tileSpeed cadence");
    }

    /// The `apply_edit` replay arms (kinds 4..7) converge a remote paint:
    /// the `MessageBuffer.cs:2991-3030` colour/coating split.
    #[test]
    fn w4_g79_apply_edit_replays_the_paint_broadcasts() {
        let mut w = object_world();
        let i = w.index(10, 20);
        w.tiles[i].wall = 1;
        let mut rng = tr_core::UnifiedRandom::new(0);
        super::super::apply_edit(&mut w, 10, 20, 4, 1, &mut rng);
        assert_eq!(w.tile(10, 20).unwrap().paint(), 1, "kind 4 tile paint");
        super::super::apply_edit(&mut w, 10, 20, 5, 2, &mut rng);
        assert_eq!(w.wall_paint(10, 20), 2, "kind 5 wall paint");
        super::super::apply_edit(&mut w, 10, 20, 6, 1, &mut rng);
        assert!(w.tile(10, 20).unwrap().fullbright_block(), "kind 6 Glow");
        super::super::apply_edit(&mut w, 10, 20, 7, 2, &mut rng);
        assert!(w.invisible_wall(10, 20), "kind 7 Echo wall");
    }

    /// C5-3 witness: the `paintEffect` arm is `WorldGen.genRand.Next(2)` and
    /// `genRand` IS `Main.rand` (`WorldGen.cs:4349`), i.e. ONE `UpdatePlayers`
    /// draw per dust. The old code spent that draw seeding a `FastRandom`
    /// (48-bit LCG) and branched on its value instead, so the arm disagreed
    /// with the stream. The oracle advances a scratch pool through the same
    /// `NewDust` ledger and reads the very next `Next(2)`.
    #[test]
    fn c5_3_the_paint_dust_arm_is_the_update_players_next_2() {
        let color = paint_dust_color(1);
        for seed in 0..64i32 {
            let mut app = paint_app(1071);
            app.equip.ammo[0] = slot(1073, 1);
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers) =
                tr_core::UnifiedRandom::new(seed);

            // Oracle: the same NewDust ledger on a scratch pool, then Next(2).
            let ctx = app.spawn_ctx();
            let mut probe_stream = tr_core::UnifiedRandom::new(seed);
            let mut probe_pool = tr_core::particles::DustPool::new();
            let pos = Vec2::new(10.0 * TILE_PX, 20.0 * TILE_PX);
            probe_pool.new_dust(
                &mut probe_stream,
                &ctx,
                &app.world,
                pos,
                16,
                16,
                143,
                0.0,
                0.0,
                50,
                color,
                1.0,
            );
            let expected_no_gravity = probe_stream.next_max(2) == 0;

            one_paint_dust(&mut app, 10, 20, color);
            let d = app.dust.slot(0);
            assert_eq!(
                d.no_gravity, expected_no_gravity,
                "seed {seed}: the dust arm must be the stream's Next(2)"
            );
        }
    }

    /// Review P2: the arm draw runs even when `NewDust` returns the sentinel.
    /// C# `Dust.NewDust` returns 6000 on a cull/refusal but `paintEffect`
    /// STILL calls `genRand.Next(2)` and writes `Main.dust[6000]` (a valid
    /// slot), so every dust spends its word. Park the camera far away so
    /// `new_dust` culls before any of its own rolls, then assert the arm
    /// advanced `UpdatePlayers` by exactly one draw.
    #[test]
    fn c5_3_the_arm_draw_survives_the_dust_sentinel() {
        let color = paint_dust_color(1);
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 1);
        // Off-screen: NewDust's cull returns DUST_SENTINEL with zero draws.
        app.camera = Vec2::new(100_000.0, 100_000.0);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) =
            tr_core::UnifiedRandom::new(0);
        let before = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let mut want = before.clone();
        let _ = want.next_max(2);

        one_paint_dust(&mut app, 10, 20, color);

        assert!(
            !app.dust.slot(0).active,
            "the off-screen cull must drop the dust"
        );
        assert_eq!(
            app.rngs
                .stream(crate::app::RngKey::UpdatePlayers)
                .clone(),
            want,
            "the arm draw must run even on the sentinel path"
        );
    }

    /// c2779: the paint-tool cursor icon arms from `PlaceThing_Paint*` on
    /// hover alone (`Player.cs:42317-42320` / `:42299-42302` /
    /// `:42273-42278` / `:42224-42229`): the icon write precedes
    /// `ItemTimeIsZero && itemAnimation > 0 && controlUseItem`, and
    /// `PlaceThing` runs every tick from `ItemCheck_OwnerOnlyCode`
    /// (`:44027`). Neither a released LMB nor `mouseInterface` (which only
    /// zeroes `controlUseItem`) hides it.
    #[test]
    fn c2779_paint_icon_arms_on_hover_without_use_and_under_mouse_interface() {
        // No LMB held: the icon still arms, no swing, no paint.
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 1);
        app.player.as_mut().unwrap().cursor_item_icon_enabled = false;
        app.mine_down = false;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert!(
            app.player.as_ref().unwrap().cursor_item_icon_enabled,
            "the icon arms on hover without LMB (`:42319`)"
        );
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "no paint without LMB");
        assert_eq!(ticks_of(app.swing), 0, "no swing without LMB");
        assert_eq!(app.equip.ammo[0].count, 1, "no paint consumed");

        // `mouseInterface` true: `controlUseItem` is zeroed, the icon is not.
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 1);
        app.player.as_mut().unwrap().cursor_item_icon_enabled = false;
        app.chat_mouse_interface = true;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert!(
            app.player.as_ref().unwrap().cursor_item_icon_enabled,
            "the icon is not suppressed by mouseInterface (`:42319`)"
        );
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "no paint under mouseInterface");
        assert_eq!(ticks_of(app.swing), 0, "no swing under mouseInterface");
    }

    /// c2779: `ItemCheck_CheckCanUse_Inner` (`Player.cs:52785-52800`): the
    /// brush (1071/1543) and roller (1072/1544) refuse the use START when
    /// inventory[0..58] holds no `PaintOrCoating` item — no swing, no
    /// UseSound; the hover icon still arms (`:42319`).
    #[test]
    fn c2779_brush_and_roller_refuse_the_use_start_without_paint() {
        for tool in [1071u16, 1072, 1543, 1544] {
            let mut app = paint_app(tool);
            if matches!(tool, 1072 | 1544) {
                let i = app.world.index(10, 20);
                app.world.tiles[i].wall = 1;
            }
            app.player.as_mut().unwrap().cursor_item_icon_enabled = false;
            assert!(use_paint_tool(&mut app, 10, 20, true, false));
            assert_eq!(
                ticks_of(app.swing),
                0,
                "tool {tool}: no swing without paint (`:52785-52800`)"
            );
            assert_eq!(app.item_time, 0.0, "tool {tool}: no cadence without paint");
            assert!(
                app.player.as_ref().unwrap().cursor_item_icon_enabled,
                "tool {tool}: the hover icon still arms"
            );
            // With a paint item stocked the start swings (`StartActualUse`).
            app.equip.ammo[0] = slot(1073, 1);
            assert!(use_paint_tool(&mut app, 10, 20, true, false));
            assert!(
                ticks_of(app.swing) > 0,
                "tool {tool}: paint present starts the swing"
            );
        }
    }

    /// c2779: the reach gate lives only in `PlaceThing_Paint*` and guards
    /// the paint action (`Player.cs:42311-42324`); the use start
    /// (`:43143` → `ItemCheck_StartActualUse` `:43194`/`:52381-52422`) has
    /// no reach term, so an out-of-reach click still swings (and plays the
    /// UseSound) without painting.
    #[test]
    fn c2779_out_of_reach_paint_click_still_starts_the_swing() {
        let mut app = paint_app(1071);
        app.player.as_mut().unwrap().x = 19.0 * TILE_PX;
        app.player.as_mut().unwrap().cursor_item_icon_enabled = false;
        app.equip.ammo[0] = slot(1073, 1);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "out of reach: no paint");
        assert!(
            ticks_of(app.swing) > 0,
            "out of reach: the use start still swings (`:43194`)"
        );
        assert_eq!(app.equip.ammo[0].count, 1, "out of reach: no paint consumed");
        assert!(
            !app.player.as_ref().unwrap().cursor_item_icon_enabled,
            "out of reach: no icon (reach precedes the icon, `:42311`)"
        );
    }

    /// A05-0063: a buffered hotbar switch (`selectedItemState.HasBufferedChange`,
    /// `Player.cs:43143`) or an armed fake cursor (`Main.LocalPlayerHasPendingInventoryActions`,
    /// `Player.cs:52704-52707`) refuses the paint use start — no swing, no
    /// paint consumed, no paint written — while the icon still arms on hover.
    /// A mid-swing action (`itemAnimation > 0 && ItemTimeIsZero`) is not vetoed
    /// (`:42320`), and the cursor stack owns the held slot when selected (58).
    #[test]
    fn a05_0063_paint_start_refuses_buffered_switch_and_fake_cursor() {
        // Buffered hotbar switch: no start, no paint; the icon still arms.
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2);
        assert!(app.selection.select(app.selected, 5, false));
        assert!(app.selection.has_buffered_change());
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "no paint while buffered");
        assert_eq!(app.equip.ammo[0].count, 2, "no paint consumed");
        assert_eq!(ticks_of(app.swing), 0, "no swing starts (:43143)");
        assert_eq!(app.item_time, 0.0, "no cadence");
        assert!(app.player.as_ref().unwrap().cursor_item_icon_enabled, "icon still arms");
        // Clearing the buffer lets the press start and paint.
        app.selection.buffered = -1;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "paint lands once clear");
        assert_eq!(app.equip.ammo[0].count, 1);
        assert!(ticks_of(app.swing) > 0, "the swing starts");

        // Armed fake cursor: same refusal (:52704-52707).
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2);
        app.fake_cursor.add(99, 1, 0);
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "no paint under fake cursor");
        assert_eq!(app.equip.ammo[0].count, 2, "no paint consumed");
        assert_eq!(ticks_of(app.swing), 0, "no swing under fake cursor (:52704)");

        // Mid-swing action: the C# action gate reads itemAnimation > 0 only.
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2);
        app.swing = 5.0 * ONE_TICK_SECS;
        assert!(app.selection.select(app.selected, 5, false));
        assert!(use_paint_tool(&mut app, 10, 20, false, true));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "mid-swing action continues");
        assert_eq!(app.equip.ammo[0].count, 1);

        // Cursor stack owns the live slot (`selected == 58`): a non-tool on
        // the cursor is not a paint tool; a paintbrush on the cursor is.
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 2);
        app.mouse_item = slot(2, 1); // Stone Block
        app.selection.cursor_selected = true;
        assert!(!use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 0, "cursor stone: no paint");
        assert_eq!(ticks_of(app.swing), 0, "cursor stone: no swing");
        app.mouse_item = slot(1071, 1); // Paintbrush on the cursor
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "cursor brush paints");
        assert_eq!(app.equip.ammo[0].count, 1);
    }

    /// A05-0145: `SetItemTime` writes both `itemTime` and `itemTimeMax`
    /// (`Player.cs:4394-4401`): every paint cadence write (apply paint,
    /// coating, scraper tile/wall scrape, long-moss harvest) sets
    /// `item_time_max == item_time`, never leaving the previous value stale.
    #[test]
    fn a05_0145_paint_cadence_sets_item_time_max() {
        // apply_paint (brush tile).
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(1073, 1);
        app.item_time_max = 77.0 * ONE_TICK_SECS;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.item_time_max, app.item_time, "paint: max mirrors item_time");
        assert_eq!(ticks_of(app.item_time_max), 10);
        // apply_coating (Glow paint → coating arm).
        let mut app = paint_app(1071);
        app.equip.ammo[0] = slot(4668, 1);
        app.item_time_max = 77.0 * ONE_TICK_SECS;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.item_time_max, app.item_time, "coating: max mirrors item_time");
        // scraper_try_scraping — tile arm then wall arm.
        let mut app = paint_app(1100);
        assert!(edit::paint_tile(&mut app.world, 10, 20, 1));
        app.item_time_max = 77.0 * ONE_TICK_SECS;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.item_time_max, app.item_time, "scrape tile: max mirrors item_time");
        let mut app = paint_app(1100);
        let i = app.world.index(10, 20);
        app.world.tiles[i].wall = 1;
        assert!(edit::paint_wall(&mut app.world, 10, 20, 2));
        app.item_time_max = 77.0 * ONE_TICK_SECS;
        assert!(use_paint_tool(&mut app, 10, 20, true, false));
        assert_eq!(app.item_time_max, app.item_time, "scrape wall: max mirrors item_time");
        // scraper_long_moss (184 cell).
        let mut app = paint_app(1100);
        let i = app.world.index(10, 19);
        app.world.tiles[i] = tr_core::tile::Tile { kind: 184, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.item_time_max = 77.0 * ONE_TICK_SECS;
        assert!(use_paint_tool(&mut app, 10, 19, true, false));
        assert!(!app.world.tile(10, 19).unwrap().active(), "moss broke");
        assert_eq!(app.item_time_max, app.item_time, "moss: max mirrors item_time");
        assert_eq!(ticks_of(app.item_time_max), 10);
    }
}
