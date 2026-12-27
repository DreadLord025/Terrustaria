//! The `cursorItemIcon*` cursor-overlay feed (W4-g86 cursor-item-icon lane).
//!
//! The full system census + owner contract lives in
//! `docs/research/244-cursor-item-icon-seed.md`: 357 write sites across 7 C#
//! files (Player.cs alone carries 326 writes / 169 `cursorItemIconID`
//! writes — the ledger's "~170 sites"). Phase 1 (this lane) landed the
//! state fields (`cursorItemIconID/Text/Push/Reversed` on App beside g81's
//! `cursor_item_icon_enabled`), the full `MouseOversClear` quad
//! (`Main.cs:47742-47752`, `frame.rs`'s world-branch head) + the :17117
//! once-per-frame Reversed clear (`frame_head`), the layer-40 ID-override
//! draw arm (`DrawInterface_40_InteractItemIcon` `Main.cs:46201-46260`,
//! `ui/mod.rs` — g81's declared gap) and WIRED both batches below at their
//! C# call positions in `editing.rs`. This module holds the pure decode
//! arms in ≤10-site batches; the wiring writes ride the C# field order per
//! function. Zero RNG — every arm is integer maths.
//!
//! Batch 1 (WIRED at `update_editing`'s tile-hover head): the altar hover
//! icons — `TileInteractionsMouseOver`'s tile-26
//! (`Player.cs:34851-34863`) and tile-237 (`:34634-34639`) arms, 4 cursor
//! write sites.
//!
//! Batch 2 (WIRED at `update_editing`'s ItemCheck head): the `ItemCheck`
//! head's held-item icon arms (`Player.cs:43020-43055`) — the fishing
//! pole's bait icon (push 6) and the Clentaminator/Terraformer's solution
//! icon (push 10), 9 cursor write sites + the `Fishing_GetBait` scan
//! (`:42657-42683`) they read.
//!
//! Batch 3 (§5 arms 1-10, WIRED at the tile-hover head): the bed 79
//! (`:33913-33931`, the bottom-side test + the snap-96 Sleeping Icon), the
//! pylon 597 (`:33932-33979`), the constant arms 621/464/699
//! (`:33980-33997`), the candles 33 (`:33998-34004`), the container TEXT
//! arms 21/467 (`:34005-34012` → `TileInteractionsMouseOver_Containers`
//! `:35084-35142`) and the fake-chest icon arms 441/468
//! (`:34013-34054`, `WorldGen.GetChestIcon`). The styled drop tables
//! (`GetItemDrop_Beds/Candles/Chests`, `GetChestIcon` + the
//! `Chest.Initialize` overrides) are ported here — `registry::tile_drop`
//! is the style-0 slice only (research/244 §4.3).

/// `Player.TileInteractionsMouseOver`'s altar arms (`Player.cs:34851-34863`
/// tile 26, `:34634-34639` tile 237): the hover cursor icon for the
/// demon/crimson altar and the Lihzahrd altar. Returns the
/// `cursorItemIconID` the arm writes; `None` = the kind has no altar arm.
///
/// Tile 26 (`:34851-34863`): `num41 = frameX / 18`, then the
/// `while (num41 > 2) { num41 -= 3; num42++; }` column-group loop — group 0
/// (the first 3 frame columns, the demon altar's 3-wide sheet) draws the
/// Demon Altar item 6135, every later group the Crimson Altar 6136. The
/// loop is kept verbatim (NOT `frameX / 54`): the C# truncates `frameX/18`
/// first, so a mid-group column (e.g. `frameX = 90`, column 5) still lands
/// in group 1 exactly like the source.
///
/// Tile 237 (`:34634-34639`): always the Lihzahrd Power Cell 1293 — the summon
/// item, matching the outline feed's `HasItem(1293)` gate
/// (`world_sim/smart_interact.rs`, `FillPotentialTargetTiles` `:453-457`).
///
/// Wiring (research/244 phase 1, WIRED): `update_editing`'s tile-hover head
/// (`editing.rs`, the `TileInteractionsCheck` → `TileInteractionsMouseOver`
/// seam, `Player.cs:32334`) sets `noThrow = 2` + `cursorItemIconEnabled =
/// true` BEFORE the ID write (both arms, `:34853-34854`/`:34636-34637`),
/// and the layer-40 ID override draws it. The g86 outline pass is the
/// SELECTION feedback; this icon is the distinct hover overlay (ANALYSIS
/// "The altar-26 SUMMON-USE chain — census").
pub(crate) fn altar_hover_icon(kind: u16, frame_x: i16) -> Option<u16> {
    match kind {
        // `Player.cs:34851-34863` — the demon/crimson altar.
        26 => {
            let mut num41 = frame_x as i32 / 18;
            let mut num42 = 0;
            while num41 > 2 {
                num41 -= 3;
                num42 += 1;
            }
            Some(if num42 == 0 { 6135 } else { 6136 })
        }
        // `Player.cs:34634-34639` — the Lihzahrd altar.
        237 => Some(1293),
        _ => None,
    }
}

/// `Player.Fishing_GetBait` (`Player.cs:42657-42683`): the bait scan the
/// `ItemCheck` head's pole icon reads — the ammo slots 54-57 FIRST
/// (`inventory[54..58]`, the port's `equip.ammo`), then the grid 0-49
/// (`inventory[0..50]`, NOT the coin rows — the C# loop is `j < 50`).
/// First `stack > 0 && bait > 0` slot wins; returns `(baitPower, baitType)`
/// with `(0, 0)` when no bait is carried. The scan is the SAME one
/// `ConsumeBait` uses (`:52452-52470`, the `fishing_use` precedent) — this
/// is the icon-side read, no consumption. WIRED (research/244 phase 1) via
/// [`item_check_head_icon`] at `update_editing`'s head.
pub(crate) fn fishing_get_bait(
    grid: &[crate::item::ItemSlot],
    ammo: &[crate::item::ItemSlot],
) -> (i32, u16) {
    // `:42258-42266` — the ammo row first.
    for slot in ammo {
        let bait = crate::registry::get(slot.kind).map_or(0, |d| d.bait as i32);
        if slot.count > 0 && bait > 0 {
            return (bait, slot.kind);
        }
    }
    // `:42271-42279` — the grid 0-49 (the coin/ammo rows are NOT scanned).
    for slot in grid.iter().take(50) {
        let bait = crate::registry::get(slot.kind).map_or(0, |d| d.bait as i32);
        if slot.count > 0 && bait > 0 {
            return (bait, slot.kind);
        }
    }
    (0, 0)
}

/// The `cursorItemIconPush` offset the `ItemCheck` head's arms write:
/// the fishing pole's bait icon pushes 6 (`Player.cs:43027`), the
/// Clentaminator's solution icon pushes 10 (`:43038/:43050`). The draw
/// adds it to the base 10 (`Main.cs:46254`, `10 + cursorItemIconPush`).
pub(crate) const BAIT_ICON_PUSH: i32 = 6;
/// See [`BAIT_ICON_PUSH`] — the solution arm's push (`Player.cs:43038`).
pub(crate) const SOLUTION_ICON_PUSH: i32 = 10;

/// `Player.ItemCheck`'s head icon arms (`Player.cs:43020-43055`), the
/// local-player block (`Main.myPlayer == whoAmI`, `:43013`). Both arms
/// gate on `!cursorItemIconEnabled` — an earlier hover arm (the tile pass
/// runs first in `Player.Update`) wins; the held-item icon only fills an
/// idle cursor. Returns `(iconID, push)` for the arm that fires, `None`
/// when neither does.
///
/// Arm 1 (`:43020-43029`): a held fishing pole (`item.stack > 0 &&
/// item.fishingPole > 0`) draws the first bait `Fishing_GetBait` finds
/// (`baitType > 0`), push 6.
///
/// Arm 2 (`:43030-43055`): the Clentaminator 779 / Terraformer 5134 draw
/// the first solution matching `item.useAmmo` (780) — the ammo slots
/// 54-57 first (`:43032-43041`), then `inventory[0..54]`
/// (`:43044-43053`, the C# `j < 54` — the 50 grid slots PLUS the 4 coin
/// rows, unlike the bait scan's `j < 50`), push 10. The ammo-row scan
/// breaks on the first match; the 0-53 scan only runs when the ammo row
/// found nothing (`!cursorItemIconEnabled`, `:43042`). The port's layout
/// splits the C# 58-slot array: `grid` = inventory[0..50], `coins` =
/// inventory[50..54], `ammo` = inventory[54..58].
///
/// Wiring (research/244 phase 1, WIRED): `update_editing`'s head
/// (`editing.rs`) runs this AFTER the CCed gate (`:43003`) and BEFORE the
/// countdowns / the early-dismount head (the `ItemCheck_HandleMount`
/// neighbour, `:43057`); on `Some((id, push))` it writes
/// `cursorItemIconEnabled = true`, `cursorItemIconID = id`,
/// `cursorItemIconPush = push` (the C# order). NO `ItemIconCacheUpdate`
/// here — these arms do not arm the linger (only the tool latches do).
pub(crate) fn item_check_head_icon(
    held: crate::item::ItemSlot,
    grid: &[crate::item::ItemSlot],
    coins: &[crate::item::ItemSlot],
    ammo: &[crate::item::ItemSlot],
    icon_enabled: bool,
) -> Option<(u16, i32)> {
    if icon_enabled || held.count == 0 {
        return None;
    }
    let def = crate::registry::get(held.kind)?;
    // `:43020-43029` — the fishing pole's bait icon.
    if def.fishing_pole > 0 {
        let (_, bait_type) = fishing_get_bait(grid, ammo);
        if bait_type > 0 {
            return Some((bait_type, BAIT_ICON_PUSH));
        }
        // The C# falls through to the 779/5134 check with the icon still
        // disabled — a pole is neither, so the arm ends here.
        return None;
    }
    // `:43030-43055` — the Clentaminator/Terraformer's solution icon.
    if held.kind == 779 || held.kind == 5134 {
        // `:43032-43041` — the ammo row (inventory[54..58]).
        for slot in ammo {
            let slot_ammo = crate::registry::get(slot.kind).map_or(0, |d| d.ammo);
            if slot_ammo == def.use_ammo && slot.count > 0 {
                return Some((slot.kind, SOLUTION_ICON_PUSH));
            }
        }
        // `:43044-43053` — inventory[0..54]: the grid then the coin rows.
        for slot in grid.iter().take(50).chain(coins.iter()) {
            let slot_ammo = crate::registry::get(slot.kind).map_or(0, |d| d.ammo);
            if slot_ammo == def.use_ammo && slot.count > 0 {
                return Some((slot.kind, SOLUTION_ICON_PUSH));
            }
        }
    }
    None
}

// ---- Batch 3 (§5 arms 1-10): the styled drop tables + the hover arms ------

/// `WorldGen.GetItemDrop_Beds` (`WorldGen.cs:40340`), verbatim: the
/// bed style's item. Default 224; styles 1-3 → `style + 643`, 4 → 920,
/// 5-8 → `1465 + style`, 9-12 → `1710 + style`, 13-18 → `2066 + style - 13`,
/// then the per-style tail (19..64). Out-of-range keeps the 224 default
/// (the C# `result` init).
pub(crate) fn item_drop_beds(style: i32) -> u16 {
    match style {
        0 => 224,
        1..=3 => (style + 643) as u16,
        4 => 920,
        5..=8 => (1465 + style) as u16,
        9..=12 => (1710 + style) as u16,
        13..=18 => (2066 + style - 13) as u16,
        19 => 2139,
        20 => 2140,
        21 => 2231,
        22 => 2520,
        23 => 2538,
        24 => 2553,
        25 => 2568,
        26 => 2669,
        27 => 2811,
        28 => 3162,
        29 => 3164,
        30 => 3163,
        31 => 3897,
        32 => 3932,
        33 => 3959,
        34 => 4146,
        35 => 4167,
        36 => 4188,
        37 => 4209,
        38 => 4299,
        39 => 4567,
        40 => 5149,
        41 => 5170,
        42 => 5191,
        43 => 5549,
        44 => 5602,
        45 => 5690,
        46 => 5713,
        47 => 5740,
        48 => 5757,
        49 => 5778,
        50 => 5799,
        51 => 5820,
        52 => 5841,
        53 => 5859,
        54 => 5880,
        55 => 5899,
        56 => 5933,
        57 => 5956,
        58 => 5976,
        59 => 5999,
        60 => 6022,
        61 => 6045,
        62 => 6068,
        63 => 6091,
        64 => 6112,
        _ => 224,
    }
}

/// `WorldGen.GetItemDrop_Candles` (`WorldGen.cs:40159`), verbatim:
/// default 105; 1/2/3 → 1405/1406/1407, 4-13 → `2045 + style - 4`,
/// 14-16 → `2153 + style - 14`, then the per-style tail (17..63).
pub(crate) fn item_drop_candles(style: i32) -> u16 {
    match style {
        1 => 1405,
        2 => 1406,
        3 => 1407,
        4..=13 => (2045 + style - 4) as u16,
        14..=16 => (2153 + style - 14) as u16,
        17 => 2236,
        18 => 2523,
        19 => 2542,
        20 => 2556,
        21 => 2571,
        22 => 2648,
        23 => 2649,
        24 => 2650,
        25 => 2651,
        26 => 2818,
        27 => 3171,
        28 => 3173,
        29 => 3172,
        30 => 3890,
        31 => 3936,
        32 => 3962,
        33 => 4150,
        34 => 4171,
        35 => 4192,
        36 => 4213,
        37 => 4303,
        38 => 4571,
        39 => 5153,
        40 => 5174,
        41 => 5195,
        42 => 5553,
        43 => 5606,
        44 => 5694,
        45 => 5717,
        46 => 5743,
        47 => 5760,
        48 => 5781,
        49 => 5802,
        50 => 5823,
        51 => 5844,
        52 => 5862,
        53 => 5883,
        54 => 5902,
        55 => 5936,
        56 => 5959,
        57 => 5979,
        58 => 6002,
        59 => 6025,
        60 => 6048,
        61 => 6071,
        62 => 6094,
        63 => 6115,
        _ => 105,
    }
}

/// `WorldGen.GetItemDrop_Chests` (`WorldGen.cs:41989`): the item the
/// chest hover icon maps to. The table lives in
/// `tr_core::edit::item_drop_chests` (the ONE port, also used by
/// `chest::get_item_drop_chests` and the `CheckChest` break drop); this
/// module carried a verbatim third copy before review_a3 P2.
pub(crate) fn item_drop_chests(style: i32, second_type: bool) -> u16 {
    tr_core::edit::item_drop_chests(style, second_type)
}

/// `WorldGen.GetChestIcon` (`WorldGen.cs:58578-58593`) + the
/// `Chest.Initialize` overrides (`Chest.cs:232-247`): the hover icon for
/// a chest style. The bounds are the icon-array lengths (52 / 38,
/// `Chest.cs:48-52`), NOT the drop table's style space; out-of-range
/// returns 0 (the C# `result` init). The overrides: base 2→327, 4→329,
/// 23..27→1533..1537, 36/38/40→327; second-type 13→4714.
pub(crate) fn chest_icon(style: i32, containers2: bool) -> u16 {
    if containers2 {
        if !(0..38).contains(&style) {
            return 0;
        }
        if style == 13 {
            return 4714; // `Chest.cs:247`
        }
        item_drop_chests(style, true)
    } else {
        if !(0..52).contains(&style) {
            return 0;
        }
        match style {
            2 | 36 | 38 | 40 => 327, // `Chest.cs:232/:239-241`
            4 => 329,                // `:233`
            23..=27 => (1533 + style - 23) as u16, // `:234-238`
            _ => item_drop_chests(style, false),
        }
    }
}

/// `Player.IsHoveringOverABottomSideOfABed` (`Player.cs:33645`),
/// verbatim: `frameX / 72 == 1` flips the `frameX % 72 < 36` test — the
/// bed's right half mirrors which side is the "bottom" (the foot).
pub(crate) fn bed_bottom_side(frame_x: i16) -> bool {
    let fx = frame_x as i32;
    let mut flag2 = fx % 72 < 36;
    if fx / 72 == 1 {
        flag2 = !flag2;
    }
    flag2
}

/// `Player.IsWithinSnappngRangeToTile` (`Player.cs:17466`),
/// verbatim: the tile centre `(x*16+8, y*16+8)` within
/// `distanceInPixels` of `(Center.X, Bottom.Y - 16)`. The port's
/// `Player::center`/`bottom` are the same `Entity` maths.
pub(crate) fn within_snapping_range(p: &crate::player::Player, x: i32, y: i32, dist_px: f32) -> bool {
    let (cx, _) = p.center();
    let (_, by) = p.bottom();
    let dx = (x * 16 + 8) as f32 - cx;
    let dy = (y * 16 + 8) as f32 - (by - 16.0);
    (dx * dx + dy * dy).sqrt() <= dist_px
}

/// The tile-hover arms 1-6 + 9-10 (§5 rows 1-6/9-10,
/// `Player.cs:33913-34004`/`:34013-34054`): the constant/style decode
/// arms that write `noThrow = 2` + `enabled = true` + an ID. Returns
/// `(id, arm_writes)` — `id == 0` means the arm fired `noThrow = 2` but
/// left enabled/ID untouched (the fake chests' icon-0 refusal,
/// `:34028`/`:34049`); `arm_writes == false` means the arm wrote NOTHING
/// (the bed's out-of-snap top side, `:33917`'s gate fails). `None` = the
/// kind has no arm here (the caller falls through).
///
/// * 79 bed (`:33913-33931`): the bottom side draws
///   `GetItemDrop_Beds(frameY/36)`; the top side draws the Sleeping Icon
///   5013 ONLY within the 96-px snap range.
/// * 597 pylon (`:33932-33979`): `GetPylonItemTypeFromTileStyle(frameX/54)`
///   then the style 1-10 overrides — the SAME ids the base switch returns
///   (`TETeleportationPylon.cs:116-132`), so the override chain is a no-op
///   kept for the citation; the port uses `PylonType::item_id_from_tile_style`
///   (`tr-core/pylons.rs`, raw `frameX/54`: style 0/11+/256+ → 4876).
/// * 621 → 3750, 464 → 3814, 699 → 5482 (the constant arms).
/// * 33 candles (`:33998-34004`): `GetItemDrop_Candles(frameY/22)`.
/// * 441/468 fake chests (`:34013-34054`): `GetChestIcon(frameX/36,
///   kind == 468)`; icon 0 → enabled/ID stay (noThrow still 2). The C#'s
///   `num/num2` origin decode is dead for the icon (the style is the
///   hovered cell's own `frameX/36`).
pub(crate) fn hover_icon_simple(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    p: &crate::player::Player,
    x: i32,
    y: i32,
) -> Option<(u16, bool)> {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    match kind {
        79 => {
            if bed_bottom_side(frame_x) {
                Some((item_drop_beds(fy / 36), true))
            } else if within_snapping_range(p, x, y, 96.0) {
                Some((5013, true))
            } else {
                Some((0, false)) // the C# writes nothing (`:33917` fails)
            }
        }
        597 => {
            // `GetPylonItemTypeFromTileStyle(frameX / 54)` switches on the RAW
            // int (`TETeleportationPylon.cs:116-132`); 0 / 11+ / 256+ fall to
            // the `_ => 4876` default (no byte truncation).
            let id = tr_core::pylons::PylonType::item_id_from_tile_style(fx / 54);
            Some((id, true))
        }
        621 => Some((3750, true)),
        464 => Some((3814, true)),
        699 => Some((5482, true)),
        33 => Some((item_drop_candles(fy / 22), true)),
        441 | 468 => {
            let icon = chest_icon(fx / 36, kind == 468);
            if icon != 0 {
                Some((icon, true))
            } else {
                // `:34028`/`:34049` — icon 0: noThrow = 2 fired at
                // `:34013`/`:34034`, but enabled/ID stay untouched.
                Some((0, true))
            }
        }
        _ => None,
    }
}

/// `Player.TileInteractionsMouseOver_Containers` (`Player.cs:35084-35142`)
/// — the chest hover TEXT arm (tiles 21/467). Returns the writes the
/// caller applies: `(id, text, enabled, found)`. `id` is the
/// `-1` sentinel unless the style-name collapse finds an icon; `text` is
/// the chest's name (or the style default); `found` is the port's
/// `find_chest` STORE SLICE POSITION, not the C# `Chest.index` — the
/// `Player.hoveredChestIndex` write at `:35141` is neither ported nor read
/// (`WorldChest` has no `Chest.index` field), so the value is informational
/// only.
///
/// The C# order: the 2x2 origin decode (`frameX%36`/`frameY%36`), the
/// `FindChest`, `ID = -1`, then: no chest → `text = array[0]`, enabled;
/// named chest → `text = name`, enabled; else in-range style →
/// `text = array[style]`, enabled. The collapse: when the text EQUALS
/// the style default, `GetChestIcon(style, kind == 467)` replaces it
/// (`text = ""`); `noThrow = 2`; icon > 0 → the 3988→306 remap
/// (`:35134-35136`, the Dead Man's Chest draws the plain Chest icon) +
/// `ID = icon`, enabled.
///
/// `array` = `Lang.chestType` (54 entries, 52.. aliases 0, `Lang.cs:532-540`)
/// for 21, `Lang.chestType2` (38) for 467. The port reads the live
/// localization through `chest::default_chest_name`'s chain (the
/// resource-less fallback names the style's placing item — the same
/// string the C# table carries), except 467 style 4, where the hover
/// chain carries `{$ItemName.GoldChest}` rather than the panel's
/// `GetItemNameValue(3988)` (`Player.cs:35107` vs `ChestUI.cs:129-131`).
pub(crate) fn container_hover(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    x: i32,
    y: i32,
    chests: &[crate::chest::WorldChest],
) -> (i32, String, bool, Option<usize>) {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    // `:35092-35101` — the 2x2 origin.
    let ox = if fx % 36 != 0 { x - 1 } else { x };
    let oy = if fy % 36 != 0 { y - 1 } else { y };
    let found = crate::chest::find_chest(chests, ox, oy);
    let style = fx / 36;
    // `:35104-35107` — the style-name range gate (the array lengths).
    let len = if kind == 467 { 38 } else { 54 };
    let in_range = (0..len).contains(&style);
    // The style default name (`Lang.chestType[style]` / `chestType2`):
    // the port's `default_chest_name` reads the live table + the
    // resource-less fallback; tile 21's 52.. alias folds to style 0
    // inside it (`Lang.cs:534-536`). `Player.cs:35086-35091` selects
    // `Lang.chestType2` for tile 467, whose style 4 is
    // `{$ItemName.GoldChest}` ("Gold Chest") — NOT `ChestUI.DrawName`'s
    // item-3988 special case ("Dead Man's Chest", `ChestUI.cs:129-131`).
    // The collapse below compares against this array value, so a chest
    // renamed exactly "Gold Chest" collapses to the icon in the hover
    // chain, while the panel keeps the name.
    let style_name = if kind == 467 && style == 4 {
        if crate::lang::exists("LegacyChestType2.4") {
            crate::lang::chest_type2(4)
        } else {
            // Resource-less fallback: `ItemName.GoldChest` is item 306.
            crate::lang::item_name(306)
        }
    } else {
        crate::chest::default_chest_name(kind, frame_x)
    };
    let mut id: i32 = -1; // `:35103`
    let mut text = String::new();
    let mut enabled = false;
    match found {
        None => {
            // `:35108-35112` — array[0].
            text = crate::chest::default_chest_name(kind, 0);
            enabled = true;
        }
        Some(ci) => {
            let name = &chests[ci].name;
            if !name.is_empty() {
                // `:35115-35119` — the stored name.
                text = name.clone();
                enabled = true;
            } else if in_range {
                // `:35120-35124` — the style default.
                text = style_name.clone();
                enabled = true;
            }
            // `:35125-35129` — the collapse: text == the style default →
            // num5 = GetChestIcon + text = "" (EVEN when the icon is 0 —
            // the C# clears the text before the `num5 > 0` gate).
            let mut num5: i32 = 0;
            if in_range && text == style_name {
                num5 = i32::from(chest_icon(style, kind == 467));
                text.clear();
            }
            // `:35132-35140` — the 3988→306 remap + the ID write; the
            // icon-0 case keeps the -1 sentinel + the enabled the name
            // arms set (the C# `if (num5 > 0)` skips both writes).
            if num5 > 0 {
                id = if num5 == 3988 { 306 } else { num5 };
                enabled = true;
            }
        }
    }
    // `:35131` — noThrow = 2 (the caller writes it).
    (id, text, enabled, found)
}

// ---- Batch 4 (§5 arms 11-20): dresser / doors / clocks / constants --------

/// `WorldGen.GetItemDrop_Clocks` (`WorldGen.cs:40524`), verbatim:
/// default 359; styles 1-5 → `2237 + style - 1`, 6 → 2560, 7 → 2575,
/// 8-23 → `2591 + style - 8`, then the per-style tail (24..65).
pub(crate) fn item_drop_clocks(style: i32) -> u16 {
    match style {
        1..=5 => (2237 + style - 1) as u16,
        6 => 2560,
        7 => 2575,
        8..=23 => (2591 + style - 8) as u16,
        24 => 2809,
        25 => 3126,
        26 => 3128,
        27 => 3127,
        28 => 3898,
        29 => 3899,
        30 => 3900,
        31 => 3901,
        32 => 3902,
        33 => 3940,
        34 => 3966,
        35 => 4154,
        36 => 4175,
        37 => 4196,
        38 => 4217,
        39 => 4306,
        40 => 4575,
        41 => 5157,
        42 => 5178,
        43 => 5199,
        44 => 5557,
        45 => 5610,
        46 => 5698,
        47 => 5721,
        48 => 5746,
        49 => 5764,
        50 => 5785,
        51 => 5806,
        52 => 5827,
        53 => 5847,
        54 => 5866,
        55 => 5887,
        56 => 5906,
        57 => 5940,
        58 => 5963,
        59 => 5983,
        60 => 6006,
        61 => 6029,
        62 => 6052,
        63 => 6075,
        64 => 6097,
        65 => 6119,
        _ => 359,
    }
}

/// `WorldGen.GetDoorItem` (`WorldGen.cs:69956`), verbatim: the door
/// style's item. Default 0 (the C# `result` init — an unknown style drops
/// nothing); 0 → 25, 1/2/3 → 650/651/652, 4-8 → `812 + style`, 9 → 837,
/// 10 → 912, 12-15 → 1137..1140, 16/17/18 → 1411/1412/1413, 19 → 1458,
/// 20-23 → `1709 + style - 20`, then the per-style tail (24..68). Style
/// 11 has NO arm here (the hover arm overrides it to the Temple Key 1141,
/// `Player.cs:34113-34117`).
pub(crate) fn door_item(style: i32) -> u16 {
    match style {
        0 => 25,
        1 => 650,
        2 => 651,
        3 => 652,
        4..=8 => (812 + style) as u16,
        9 => 837,
        10 => 912,
        12 => 1137,
        13 => 1138,
        14 => 1139,
        15 => 1140,
        16 => 1411,
        17 => 1412,
        18 => 1413,
        19 => 1458,
        20..=23 => (1709 + style - 20) as u16,
        24 => 1793,
        25 => 1815,
        26 => 1924,
        27 => 2044,
        28 => 2265,
        29 => 2528,
        30 => 2561,
        31 => 2576,
        32 => 2815,
        33 => 3129,
        34 => 3131,
        35 => 3130,
        36 => 3888,
        37 => 3941,
        38 => 3967,
        39 => 4155,
        40 => 4176,
        41 => 4197,
        42 => 4218,
        43 => 4307,
        44 => 4415,
        45 => 4576,
        46 => 5158,
        47 => 5179,
        48 => 5200,
        49 => 5558,
        50 => 5611,
        51 => 5699,
        52 => 5722,
        53 => 5747,
        54 => 5765,
        55 => 5786,
        56 => 5807,
        57 => 5828,
        58 => 5867,
        59 => 5907,
        60 => 5941,
        61 => 5964,
        62 => 5984,
        63 => 6007,
        64 => 6030,
        65 => 6053,
        66 => 6076,
        67 => 6098,
        68 => 6120,
        _ => 0,
    }
}

/// `WorldGen.GetItemDrop_Dressers` (`WorldGen.cs:50376`) = the
/// `Chest.dresserTypeToIcon` table (`Chest.cs:248-252` fills it from this
/// fn): default 334; styles 1-3 → `646 + style`, 4 → 918, 5-15 →
/// `2386 + style - 5`, then the per-style tail (16..64). Delegates to the
/// ONE port, [`crate::chest::get_item_drop_dressers`].
pub(crate) fn item_drop_dressers(style: i32) -> u16 {
    // The ONE port: `chest::get_item_drop_dressers` (`WorldGen.cs:50376-
    // 50558`) — the chest table's `tr_core::edit::item_drop_chests` shape,
    // so the two consumers cannot drift.
    crate::chest::get_item_drop_dressers(style)
}

/// The dresser hover TEXT arm (§5 row 11, `Player.cs:34055-34093`): the
/// 3x2 origin decode (`frameX%54/18`, `frameY%36`), `FindChest`, the -1
/// sentinel; no chest → `Lang.dresserType[0]`; named → the name; else →
/// `dresserType[frameX/54]`; the collapse (text == the style default) →
/// `dresserTypeToIcon[style]` + text ""; `noThrow = 2` + enabled; then
/// `frameY > 0` → the icon 269 + text "" (`:34088-34092`, the lower half
/// draws the generic Dresser icon). Returns `(id, text)` — enabled is
/// always true (the caller writes it), noThrow always 2.
pub(crate) fn dresser_hover(
    frame_x: i16,
    frame_y: i16,
    x: i32,
    y: i32,
    chests: &[crate::chest::WorldChest],
) -> (i32, String) {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    // `:34057-34064` — the 3x2 origin.
    let ox = x - fx % 54 / 18;
    let oy = if fy % 36 != 0 { y - 1 } else { y };
    let found = crate::chest::find_chest(chests, ox, oy);
    let style = fx / 54;
    let style_name = crate::chest::default_chest_name(88, frame_x);
    let mut id: i32 = -1; // `:34065`
    let mut text;
    match found {
        None => {
            // `:34066-34069` — dresserType[0].
            text = crate::chest::default_chest_name(88, 0);
        }
        Some(ci) => {
            let name = &chests[ci].name;
            if !name.is_empty() {
                // `:34072-34075` — the stored name.
                text = name.clone();
            } else {
                // `:34076-34079` — the style default.
                text = style_name.clone();
            }
            // `:34080-34084` — the collapse.
            if text == style_name {
                id = i32::from(item_drop_dressers(style));
                text.clear();
            }
        }
    }
    // `:34088-34092` — the lower half draws the generic Dresser 269.
    if fy > 0 {
        id = 269;
        text.clear();
    }
    (id, text)
}

/// The door hover arm (§5 row 12, `Player.cs:34094-34123`): the style
/// decode (`frameY/54` via the subtract-54 loop + `36 * (frameX/54)` for
/// tile 10 / `36 * (frameX/72)` for tile 11), `GetDoorItem(style)`, the
/// style-11 Temple Key 1141 override (`:34113-34117`), the `num9 != 0`
/// gate (`:34118` — icon 0 leaves enabled/ID, noThrow still 2). Returns
/// the icon id (0 = the refusal).
pub(crate) fn door_hover_icon(kind: u16, frame_x: i16, frame_y: i16) -> u16 {
    let fx = frame_x as i32;
    let mut fy = frame_y as i32;
    let mut style = 0;
    while fy >= 54 {
        fy -= 54;
        style += 1;
    }
    if kind == 10 {
        style += 36 * (fx / 54);
    }
    if kind == 11 {
        style += 36 * (fx / 72);
    }
    let mut id = door_item(style);
    if style == 11 {
        id = 1141; // `:34116` — the Temple Key
    }
    id
}

/// The tile-hover arms 13-20 (§5 rows 13-20,
/// `Player.cs:34124-34215`): the clocks 104 + the constant arms
/// 356/663/377/216/387-386/389-388/335. Returns the icon id; `None` = no
/// arm. The 209 Cannon arm (row 17) writes Reversed too — it rides
/// [`cannon_hover`] separately.
pub(crate) fn hover_icon_constants(kind: u16, frame_x: i16, frame_y: i16) -> Option<u16> {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    match kind {
        104 => Some(item_drop_clocks(fx / 36)),
        356 => Some(3064),
        663 => Some(5381),
        377 => Some(3198),
        216 => {
            // `:34186-34193` — the subtract-40 loop counts the style row.
            let mut n = fy;
            let mut row = 0;
            while n >= 40 {
                n -= 40;
                row += 1;
            }
            Some((970 + row) as u16)
        }
        387 | 386 => Some(3239), // `:34201-34202` (the GetTopLeftAndStyles call is dead)
        389 | 388 => Some(3240), // `:34208`
        335 => Some(2700),       // `:34214`
        _ => None,
    }
}

/// The Cannon hover arm (§5 row 17, tile 209,
/// `Player.cs:34149-34181`): the frameX-band ID decode (928/1337/3369/
/// 3664 — the cannonball variants) + the Reversed flag (`(frameX/18)
/// mod 4 < 2`, the verbatim subtract-4 loop). Returns `(id, reversed)`;
/// the ID stays 0 for frameX >= 360 (the C# writes no ID there — the band
/// ladder ends, but enabled/noThrow still fire).
pub(crate) fn cannon_hover(frame_x: i16) -> (u16, bool) {
    let fx = frame_x as i32;
    let id = if fx < 72 {
        928
    } else if fx < 144 {
        1337
    } else if fx < 216 {
        3369
    } else if fx < 360 {
        3664
    } else {
        0
    };
    // `:34169-34180` — the subtract-4 loop, then `< 2` → Reversed.
    let mut n = fx / 18;
    while n >= 4 {
        n -= 4;
    }
    (id, n < 2)
}

/// The remaining simple `TileInteractionsMouseOver` arms (c23992,
/// `Player.cs:34195-34690`): the snapping furniture 15/102/89/487/497, the
/// constant ids 410/480/509/123/… and the frame-decoded torches 4, campfire
/// 215, bottles 13, music box 139, fountain 207. Returns `Some((id, rev))`
/// where `rev` is an explicit `cursorItemIconReversed` write (`Some(true)` /
/// `Some(false)`; `None` = leave untouched); `id == 0` means the arm wrote
/// `noThrow = 2` only (the 50 non-90 frameX case). `None` = no arm (or a
/// snapping arm out of its 40-px range — nothing written). Every arm sets
/// `noThrow = 2` + `enabled = true` + the ID (the caller writes them).
pub(crate) fn hover_icon_extra(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    p: &crate::player::Player,
    x: i32,
    y: i32,
) -> Option<(u16, Option<bool>)> {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    let snap = |dist: f32| within_snapping_range(p, x, y, dist);
    match kind {
        // `:34216-34225` — the chair; `frameX/18 < 1` reverses.
        15 if snap(40.0) => Some((
            crate::registry::object_drop(15, fy / 40).unwrap_or(0),
            if fx / 18 < 1 { Some(true) } else { None },
        )),
        102 if snap(40.0) => Some((355, None)),
        89 if snap(40.0) => Some((crate::registry::object_drop(89, fx / 54).unwrap_or(0), None)),
        // `:34238-34243` — `GetItemDrop_PicnicTables(frameX/72)`
        // (`WorldGen.cs:40680-40687`): style 1 → 4065, else 4064.
        487 if snap(40.0) => Some((if fx / 72 == 1 { 4065 } else { 4064 }, None)),
        // `:34244-34253` — the toilet; `frameX/18 < 1` reverses.
        497 if snap(40.0) => Some((
            crate::registry::object_drop(497, fy / 40).unwrap_or(0),
            if fx / 18 < 1 { Some(true) } else { None },
        )),
        // `:34254-34259` — `3536 + Math.Min(frameX / 36, 3)`.
        410 => Some(((3536 + (fx / 36).min(3)) as u16, None)),
        480 => Some((4054, None)), // `:34260-34265`
        509 => Some((4318, None)), // `:34266-34271`
        657 => Some((5345, None)), // `:34272-34277`
        658 => Some((5347, None)), // `:34278-34283`
        720 => Some((5598, None)), // `:34284-34289`
        721 => Some((5599, None)), // `:34290-34295`
        725 => Some((5655, None)), // `:34296-34301`
        733 => Some((5113, None)), // `:34302-34307`
        463 => Some((3813, None)), // `:34308-34313`
        491 => Some((4076, None)), // `:34314-34319`
        494 => Some((4089, None)), // `:34320-34325`
        411 if fx < 36 => Some((3545, None)), // `:34326-34331`
        338 => Some((2738, None)), // `:34332-34337`
        455 => Some((3747, None)), // `:34338-34343`
        212 => Some((949, None)), // `:34351-34356`
        314 => Some((2343, None)), // `:34357-34362` (gravDir == 1 in the port)
        // `:34363-34405` — the campfire 215, `frameX / 54` switch.
        // A05-0127: the hover switch is NOT `GetCampfireItemDrop` (which
        // defaults to 966, `object_drop` 215): the C# default arm is
        // `3046 + num13 - 1` (`:34400`), so a style >= 16 draws 3061+.
        215 => {
            let n = fx / 54;
            let id = match n {
                0 => 966,
                14 => 5299,
                15 => 5357,
                8..=13 => (4689 + n - 8) as u16,
                7 => 3724,
                6 => 3723,
                5 => 3050,
                _ => (3046 + n - 1) as u16,
            };
            Some((id, None))
        }
        // `:34406-34468` — the torches 4, keyed on `frameY / 22`.
        4 => {
            let n = fy / 22;
            let id = match n {
                0 => 8,
                8 => 523,
                9 => 974,
                10 => 1245,
                11 => 1333,
                12 => 2274,
                13 => 3004,
                14 => 3045,
                15 => 3114,
                16 => 4383,
                17 => 4384,
                18 => 4385,
                19 => 4386,
                20 => 4387,
                21 => 4388,
                22 => 5293,
                23 => 5353,
                _ => (426 + n).max(0) as u16,
            };
            Some((id, None))
        }
        // `:34469-34475` — the bottles 13 (`GetItemDrop_Bottles(frameX/18)`).
        13 => Some((
            crate::registry::object_drop(13, fx / 18).unwrap_or(0),
            None,
        )),
        29 => Some((87, None)),   // `:34476-34481`
        97 => Some((346, None)),  // `:34482-34487`
        // `:34488-34523` — the 510/511 banners' reverse loop writes true/false.
        510 => Some((4319, Some(fx / 18 % 2 == 0))),
        511 => Some((4320, Some(fx / 18 % 2 == 0))),
        49 => Some((148, None)),  // `:34524-34529`
        372 => Some((3117, None)), // `:34530-34535`
        646 => Some((5322, None)), // `:34536-34541`
        174 => Some((713, None)),  // `:34542-34547`
        // `:34548-34556` — only the frameX 90 arm enables the icon; the
        // noThrow = 2 fires for every frameX.
        50 if fx == 90 => Some((165, None)),
        50 => Some((0, None)),
        // `:34557-34567` — `GetItemDrop_MusicBoxes(frameY/18 / 2)`.
        139 => {
            let mut n17 = 0;
            let mut n18 = fy / 18;
            while n18 >= 2 {
                n18 -= 2;
                n17 += 1;
            }
            Some((get_item_drop_music_boxes(n17), None))
        }
        // `:34568-34610` — the fountain 207, `frameX/18 / 2`.
        207 => {
            let mut n19 = 0;
            let mut n20 = fx / 18;
            while n20 >= 2 {
                n20 -= 2;
                n19 += 1;
            }
            let id = match n19 {
                0 => 909,
                1 => 910,
                2 => 940,
                3 => 941,
                4 => 942,
                5 => 943,
                6 => 944,
                7 => 945,
                8 => 4922,
                9 => 4417,
                _ => 0,
            };
            Some((id, None))
        }
        466 => Some((3828, None)), // `:34640-34645`
        125 => Some((487, None)),  // `:34646-34651`
        354 => Some((2999, None)), // `:34652-34657`
        287 => Some((2177, None)), // `:34658-34663`
        132 => Some((513, None)),  // `:34664-34669`
        136 => Some((538, None)),  // `:34670-34675`
        144 => {
            // `:34676-34689` — 583 + frameX/18 for < 3, else 4484 + (n - 3).
            let n26 = fx / 18;
            let id = if n26 < 3 {
                (583 + n26) as u16
            } else {
                (4484 + (n26 - 3)) as u16
            };
            Some((id, None))
        }
        _ => None,
    }
}

/// `ItemID.Sets.CanBeExtractinated` (`ID/ItemID.cs:74`): the nine kinds the
/// Extractinator 219 / Chlorophyte Extractinator 642 hover accepts. Narrower
/// than `ExtractinatorMode` (no 3347 and no mosses).
fn can_be_extractinated(item: u16) -> bool {
    matches!(
        item,
        424 | 1103 | 2339 | 2338 | 2337 | 1124 | 5395 | 4090 | 173
    )
}

/// `TileEntity.TryGetAt<T>` (`DataStructures/TileEntity.cs:149-157`) + the
/// entity's held item type (0 for an empty slot).
fn te_hover_item(
    world: &tr_core::World,
    x: i32,
    y: i32,
    want: tr_core::tile_entities::TeKind,
) -> u16 {
    match world.tile_entities.get_at(x as i16, y as i16) {
        Some(e) if e.kind == want => match &e.data {
            tr_core::tile_entities::TeData::Item(Some(it)) => it.kind,
            _ => 0,
        },
        _ => 0,
    }
}

/// A05-0031 — the remaining `Player.TileInteractionsMouseOver` arms
/// (`Player.cs:34344-35066`, 43 tile kinds) that neither
/// [`hover_icon_simple`], [`hover_icon_extra`], [`hover_icon_constants`],
/// [`cannon_hover`], [`door_hover_icon`], [`dresser_hover`] nor
/// [`altar_hover_icon`] cover. Same `(id, rev)` contract as
/// [`hover_icon_extra`]: the caller writes `noThrow = 2`, then `rev`, then
/// `enabled = true` + the ID when `id != 0`. `None` = the kind has no arm
/// here (or the 440 HasItem gate failed).
///
/// Deviation: the extractinator arm's `extractinateHover = true`
/// (`:34346`) has no port Player field (`player.rs` CanUseStressBall note).
pub(crate) fn hover_icon_rest(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    selected_kind: u16,
    has_item: &dyn Fn(u16) -> bool,
    world: &tr_core::World,
    x: i32,
    y: i32,
) -> Option<(u16, Option<bool>)> {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    match kind {
        // `:34344-34350` — 219/642 extractinator, only with a CanBeExtractinated
        // held item; the icon is the held item itself.
        219 | 642 if can_be_extractinated(selected_kind) => Some((selected_kind, None)),
        // `:34690-34724` — 440: style = frameX/54 → 1526/1524/1525/1523/1522/
        // 1527/3643; shown on the lower half (frameY/54 == 1) or when carried.
        440 => {
            let style = fx / 54;
            let id = match style {
                0 => 1526,
                1 => 1524,
                2 => 1525,
                3 => 1523,
                4 => 1522,
                5 => 1527,
                6 => 3643,
                _ => return None,
            };
            if fy / 54 == 1 || has_item(id) {
                Some((id, None))
            } else {
                None
            }
        }
        // `:34726-34740` — 470: noThrow always; `frameX % 136 / 34` < 2 → 498,
        // < 4 → 1989, else no enabled/ID (id 0).
        470 => {
            let n = fx % 136 / 34;
            Some((
                if n < 2 {
                    498
                } else if n < 4 {
                    1989
                } else {
                    0
                },
                None,
            ))
        }
        475 => Some((3977, None)), // `:34741-34746`
        // `:34747-34755` — 520 food platter: TEFoodPlatter at (x, y).
        520 => Some((
            te_hover_item(
                world,
                x,
                y,
                tr_core::tile_entities::TeKind::FoodPlatter,
            ),
            None,
        )),
        // `:34756-34782` — 395 item frame: frameY/18 rows up, frameX subtract
        // 36 while >= 36, then 18 while > 0 (one column left each step).
        395 => {
            let mut nfx = fx;
            let mut nfy = fy;
            let (mut ox, mut oy) = (x, y);
            while nfy > 0 {
                nfy -= 18;
                oy -= 1;
            }
            while nfx >= 36 {
                nfx -= 36;
            }
            while nfx > 0 {
                nfx -= 18;
                ox -= 1;
            }
            Some((
                te_hover_item(world, ox, oy, tr_core::tile_entities::TeKind::ItemFrame),
                None,
            ))
        }
        // `:34783-34799` — 698 Dead Cells display jar: frameY/18 rows up.
        698 => {
            let mut nfy = fy;
            let mut oy = y;
            while nfy > 0 {
                nfy -= 18;
                oy -= 1;
            }
            Some((
                te_hover_item(
                    world,
                    x,
                    oy,
                    tr_core::tile_entities::TeKind::DeadCellsDisplayJar,
                ),
                None,
            ))
        }
        // `:34800-34826` — 471 weapons rack: frameY/18 rows up, frameX
        // subtract 54 while >= 54, then 18 while > 0.
        471 => {
            let mut nfx = fx;
            let mut nfy = fy;
            let (mut ox, mut oy) = (x, y);
            while nfy > 0 {
                nfy -= 18;
                oy -= 1;
            }
            while nfx >= 54 {
                nfx -= 54;
            }
            while nfx > 0 {
                nfx -= 18;
                ox -= 1;
            }
            Some((
                te_hover_item(world, ox, oy, tr_core::tile_entities::TeKind::WeaponsRack),
                None,
            ))
        }
        334 => Some((0, None)), // `:34827-34830` — noThrow = 2 only
        // `:34831-34837` — 16 sawmill: `(frameX/18) >> 1`, 0 → 35 else 716.
        16 => {
            let style = (fx / 18) >> 1;
            Some((if style == 0 { 35 } else { 716 }, None))
        }
        17 => Some((33, None)), // `:34838-34843`
        // `:34844-34850` — 18 workbenches: `(frameX/18) >> 1`.
        18 => {
            let style = (fx / 18) >> 1;
            Some((crate::registry::object_drop(18, style).unwrap_or(0), None))
        }
        77 => Some((221, None)), // `:34864-34869`
        86 => Some((332, None)), // `:34870-34875`
        94 => Some((352, None)), // `:34876-34881`
        // `:34882-34894` — 96: frameX/18 subtract-2 loop; 0 → 345 else 1791.
        96 => {
            let mut n = fx / 18;
            let mut k = 0;
            while n > 1 {
                n -= 2;
                k += 1;
            }
            Some((if k == 0 { 345 } else { 1791 }, None))
        }
        // `:34895-34907` — 101 bookcases: frameX/18 subtract-3 loop (>= 3).
        101 => {
            let mut n = fx / 18;
            let mut k = 0;
            while n >= 3 {
                n -= 3;
                k += 1;
            }
            Some((crate::registry::object_drop(101, k).unwrap_or(0), None))
        }
        106 => Some((363, None)), // `:34908-34913`
        114 => Some((398, None)), // `:34914-34919`
        // `:34920-34932` — 133: frameX/18 subtract-3 loop while > 2;
        // 0 → 524 else 1221.
        133 => {
            let mut n = fx / 18;
            let mut k = 0;
            while n > 2 {
                n -= 3;
                k += 1;
            }
            Some((if k == 0 { 524 } else { 1221 }, None))
        }
        // `:34933-34939` — 134: `(frameX/18) >> 1`, 0 → 525 else 1220.
        134 => {
            let style = (fx / 18) >> 1;
            Some((if style == 0 { 525 } else { 1220 }, None))
        }
        217 => Some((995, None)),  // `:34940-34945`
        218 => Some((996, None)),  // `:34946-34951`
        220 => Some((998, None)),  // `:34952-34957`
        228 => Some((1120, None)), // `:34958-34963`
        243 => Some((1430, None)), // `:34964-34969`
        247 => Some((1551, None)), // `:34970-34975`
        283 => Some((2172, None)), // `:34976-34981`
        300 => Some((2192, None)), // `:34982-34987`
        301 => Some((2193, None)), // `:34988-34993`
        302 => Some((2194, None)), // `:34994-34999`
        303 => Some((2195, None)), // `:35000-35005`
        304 => Some((2196, None)), // `:35006-35011`
        305 => Some((2197, None)), // `:35012-35017`
        306 => Some((2198, None)), // `:35018-35023`
        307 => Some((2203, None)), // `:35024-35029`
        308 => Some((2204, None)), // `:35030-35035`
        412 => Some((3549, None)), // `:35036-35041`
        499 => Some((4142, None)), // `:35042-35047`
        622 => Some((5008, None)), // `:35048-35053`
        // `:35054-35060` — 172 sinks: GetItemDrop_Sinks(frameY / 38).
        172 => Some((
            crate::registry::object_drop(172, fy / 38).unwrap_or(0),
            None,
        )),
        355 => Some((3000, None)), // `:35061-35066`
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-g86 batch 1 — the demon altar's first 3 frame columns (group 0)
    /// draw the Demon Altar item 6135 (`Player.cs:34862`'s `num42 == 0`
    /// arm). WRITTEN NOT RUN (code-only lane).
    #[test]
    fn w4_g86_the_demon_altar_columns_draw_6135() {
        for frame_x in [0i16, 18, 36] {
            assert_eq!(
                altar_hover_icon(26, frame_x),
                Some(6135),
                "frameX {frame_x}: column {} stays in group 0",
                frame_x / 18
            );
        }
    }

    /// W4-g86 batch 1 — every later column group draws the Crimson Altar
    /// 6136: the subtract-3 loop counts groups (`:34857-34861`). Column 3
    /// (frameX 54) loops once (3 > 2 → 0, group 1); column 6 (frameX 108)
    /// loops twice (6 → 3 → 0, group 2); a MID-group column 5 (frameX 90)
    /// loops once (5 → 2, group 1) — the verbatim loop, not `frameX / 54`,
    /// decides. WRITTEN NOT RUN.
    #[test]
    fn w4_g86_the_crimson_altar_columns_draw_6136() {
        for frame_x in [54i16, 72, 90, 108, 162] {
            assert_eq!(
                altar_hover_icon(26, frame_x),
                Some(6136),
                "frameX {frame_x}: column {} leaves group 0",
                frame_x / 18
            );
        }
    }

    /// W4-g86 batch 1 — the Lihzahrd altar 237 always draws the Power Cell
    /// 1293 (`Player.cs:34634-34639`, no frame decode), and a non-altar kind has
    /// no arm (`None` — the caller's match default writes nothing).
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_g86_the_lihzahrd_altar_draws_the_power_cell() {
        assert_eq!(altar_hover_icon(237, 0), Some(1293));
        assert_eq!(altar_hover_icon(237, 18), Some(1293));
        // The workbench 18 rides its own arm (`:34844-34850`), not this one.
        assert_eq!(altar_hover_icon(18, 0), None);
        assert_eq!(altar_hover_icon(695, 0), None);
    }

    fn slot(kind: u16, count: u32) -> crate::item::ItemSlot {
        crate::item::ItemSlot { kind, name: "", count, prefix: 0 }
    }

    /// W4-g86 batch 2 — `Fishing_GetBait` (`Player.cs:42657-42683`): the
    /// ammo row wins over the grid, the first live bait slot wins inside
    /// a row, an empty stack is skipped, and no bait returns (0, 0).
    /// WRITTEN NOT RUN (code-only lane).
    #[test]
    fn w4_g86_the_bait_scan_prefers_the_ammo_row() {
        let grid = [crate::item::EMPTY_SLOT; 50];
        let mut ammo = [crate::item::EMPTY_SLOT; 4];
        // Grid-only: the first live bait (2674 Apprentice, bait 15).
        let mut g = grid;
        g[7] = slot(2674, 3);
        g[9] = slot(2675, 1);
        assert_eq!(fishing_get_bait(&g, &ammo), (15, 2674));
        // Ammo row beats the grid even with a weaker bait.
        ammo[2] = slot(2674, 1);
        g[7] = slot(2673, 1); // Truffle Worm, bait 666
        assert_eq!(fishing_get_bait(&g, &ammo), (15, 2674));
        // An empty ammo stack is skipped (`stack > 0`).
        ammo[2] = slot(2674, 0);
        assert_eq!(fishing_get_bait(&g, &ammo), (666, 2673));
        // No bait anywhere.
        let g2 = grid;
        let a2 = [crate::item::EMPTY_SLOT; 4];
        assert_eq!(fishing_get_bait(&g2, &a2), (0, 0));
    }

    /// W4-g86 batch 2 — the pole arm (`Player.cs:43020-43029`): a held
    /// Golden Fishing Rod 2294 (fishingPole 50) draws the bait with push
    /// 6; no bait → no icon; an already-enabled icon blocks the arm
    /// (`!cursorItemIconEnabled`, the hover pass wins). WRITTEN NOT RUN.
    #[test]
    fn w4_g86_the_pole_draws_the_bait_push_6() {
        let grid = [crate::item::EMPTY_SLOT; 50];
        let coins = [crate::item::EMPTY_SLOT; 4];
        let mut ammo = [crate::item::EMPTY_SLOT; 4];
        ammo[0] = slot(2675, 5); // Journeyman Bait, bait 30
        let pole = slot(2294, 1);
        assert_eq!(
            item_check_head_icon(pole, &grid, &coins, &ammo, false),
            Some((2675, 6))
        );
        // The hover icon already armed: the head arm refuses.
        assert_eq!(item_check_head_icon(pole, &grid, &coins, &ammo, true), None);
        // No bait: the arm ends (a pole is not 779/5134).
        let empty_ammo = [crate::item::EMPTY_SLOT; 4];
        assert_eq!(item_check_head_icon(pole, &grid, &coins, &empty_ammo, false), None);
        // An empty held stack never arms (`item.stack > 0`).
        assert_eq!(item_check_head_icon(slot(2294, 0), &grid, &coins, &ammo, false), None);
    }

    /// W4-g86 batch 2 — the solution arm (`Player.cs:43030-43055`): the
    /// Clentaminator 779 (useAmmo 780) draws the first ammo-780 solution
    /// with push 10 — the ammo row first, then the grid, then the COIN
    /// rows (`j < 54`); a non-matching ammo (Wooden Arrow 40, `ammo` 40 ≠
    /// 780) is skipped. The Terraformer 5134 rides the same arm.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_g86_the_clentaminator_draws_the_solution_push_10() {
        let mut grid = [crate::item::EMPTY_SLOT; 50];
        let mut coins = [crate::item::EMPTY_SLOT; 4];
        let mut ammo = [crate::item::EMPTY_SLOT; 4];
        let clent = slot(779, 1);
        // Grid-only Green Solution 780 (ammo 780).
        grid[3] = slot(780, 99);
        assert_eq!(
            item_check_head_icon(clent, &grid, &coins, &ammo, false),
            Some((780, 10))
        );
        // The ammo row beats the grid.
        ammo[1] = slot(780, 5);
        grid[3] = crate::item::EMPTY_SLOT;
        assert_eq!(
            item_check_head_icon(clent, &grid, &coins, &ammo, false),
            Some((780, 10))
        );
        // The coin rows are scanned (`j < 54`) when grid+ammo are empty.
        let empty_ammo = [crate::item::EMPTY_SLOT; 4];
        coins[2] = slot(780, 1);
        assert_eq!(
            item_check_head_icon(clent, &grid, &coins, &empty_ammo, false),
            Some((780, 10))
        );
        // A non-matching ammo (arrow 40) never fires; the Terraformer
        // 5134 shares the arm.
        let coins2 = [crate::item::EMPTY_SLOT; 4];
        let mut g2 = [crate::item::EMPTY_SLOT; 50];
        g2[0] = slot(40, 99);
        assert_eq!(item_check_head_icon(clent, &g2, &coins2, &empty_ammo, false), None);
        g2[0] = slot(780, 1);
        assert_eq!(
            item_check_head_icon(slot(5134, 1), &g2, &coins2, &empty_ammo, false),
            Some((780, 10))
        );
        // A plain held item (Iron Pickaxe 1) has no head arm.
        assert_eq!(item_check_head_icon(slot(1, 1), &g2, &coins2, &empty_ammo, false), None);
    }

    // ---- Batch 3 (§5 arms 1-10) -------------------------------------------
    // WRITTEN NOT RUN (code-only lane). Zero RNG — every arm is integer/
    // string maths.

    /// `GetItemDrop_Beds` (`WorldGen.cs:40340`): the range arms +
    /// the per-style tail + the out-of-range 224 default.
    #[test]
    fn w4_g86_the_bed_drop_table_matches_the_csharp() {
        assert_eq!(item_drop_beds(0), 224);
        assert_eq!(item_drop_beds(1), 644); // 1 + 643
        assert_eq!(item_drop_beds(3), 646);
        assert_eq!(item_drop_beds(4), 920);
        assert_eq!(item_drop_beds(5), 1470); // 1465 + 5
        assert_eq!(item_drop_beds(8), 1473);
        assert_eq!(item_drop_beds(9), 1719); // 1710 + 9
        assert_eq!(item_drop_beds(12), 1722);
        assert_eq!(item_drop_beds(13), 2066); // 2066 + 13 - 13
        assert_eq!(item_drop_beds(18), 2071);
        assert_eq!(item_drop_beds(19), 2139);
        assert_eq!(item_drop_beds(27), 2811);
        assert_eq!(item_drop_beds(40), 5149);
        assert_eq!(item_drop_beds(64), 6112);
        assert_eq!(item_drop_beds(65), 224, "out of range keeps the default");
        assert_eq!(item_drop_beds(-1), 224);
    }

    /// `GetItemDrop_Candles` (`WorldGen.cs:40159`): the range arms +
    /// the tail + the 105 default.
    #[test]
    fn w4_g86_the_candle_drop_table_matches_the_csharp() {
        assert_eq!(item_drop_candles(0), 105);
        assert_eq!(item_drop_candles(1), 1405);
        assert_eq!(item_drop_candles(3), 1407);
        assert_eq!(item_drop_candles(4), 2045); // 2045 + 4 - 4
        assert_eq!(item_drop_candles(13), 2054);
        assert_eq!(item_drop_candles(14), 2153); // 2153 + 14 - 14
        assert_eq!(item_drop_candles(16), 2155);
        assert_eq!(item_drop_candles(17), 2236);
        assert_eq!(item_drop_candles(29), 3172); // the 27/28/29 swap
        assert_eq!(item_drop_candles(63), 6115);
        assert_eq!(item_drop_candles(64), 105, "out of range keeps the default");
    }

    /// `GetItemDrop_Chests` (`WorldGen.cs:41989`) + `GetChestIcon`
    /// (`:58578-58593`) + the `Chest.Initialize` overrides
    /// (`Chest.cs:232-247`): the base/second families, the bounds (52/38)
    /// and the override rows.
    #[test]
    fn w4_g86_the_chest_icon_table_and_overrides() {
        // The base family (tile 21).
        assert_eq!(chest_icon(0, false), 48);
        assert_eq!(chest_icon(1, false), 306);
        assert_eq!(chest_icon(2, false), 327, "the :232 override (306 → 327)");
        assert_eq!(chest_icon(4, false), 329, "the :233 override (328 → 329)");
        assert_eq!(chest_icon(23, false), 1533, "the :234 override");
        assert_eq!(chest_icon(27, false), 1537, "the :238 override");
        assert_eq!(chest_icon(36, false), 327, "the :239 override (2612 → 327)");
        assert_eq!(chest_icon(38, false), 327);
        assert_eq!(chest_icon(40, false), 327);
        assert_eq!(chest_icon(51, false), 3181);
        assert_eq!(chest_icon(52, false), 0, "the 52 bound (:58588)");
        assert_eq!(chest_icon(-1, false), 0);
        // The second family (tile 467).
        assert_eq!(chest_icon(0, true), 3884);
        assert_eq!(chest_icon(4, true), 3988);
        assert_eq!(chest_icon(13, true), 4714, "the :247 override (4712 → 4714)");
        assert_eq!(chest_icon(12, true), 4712);
        assert_eq!(chest_icon(37, true), 6118);
        assert_eq!(chest_icon(38, true), 0, "the 38 bound (:58583)");
    }

    /// `IsHoveringOverABottomSideOfABed` (`Player.cs:33645`): the
    /// `frameX/72 == 1` flip. Left half (0..71): <36 is the bottom; right
    /// half (72..143): the test INVERTS (>=36 within the half is bottom).
    #[test]
    fn w4_g86_the_bed_bottom_side_flips_on_the_right_half() {
        assert!(bed_bottom_side(0)); // 0 % 72 = 0 < 36, no flip
        assert!(bed_bottom_side(18));
        assert!(!bed_bottom_side(36)); // 36 !< 36
        assert!(!bed_bottom_side(54));
        assert!(!bed_bottom_side(72)); // 72 % 72 = 0 < 36, FLIPPED → false
        assert!(!bed_bottom_side(90));
        assert!(bed_bottom_side(108)); // 108 % 72 = 36 !< 36, FLIPPED → true
        assert!(bed_bottom_side(126));
    }

    /// The bed hover arm (`Player.cs:33913-33931`): the bottom side draws
    /// the style's bed item; the top side draws the Sleeping Icon 5013
    /// ONLY within the 96-px snap; out of snap writes NOTHING.
    #[test]
    fn w4_g86_the_bed_hover_arm_splits_bottom_top_and_snap() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        // Park the player so tile (10, 10)'s centre is within 96 px of
        // (Center.X, Bottom.Y - 16): stand the player ON the tile.
        p.x = 10.0 * 16.0;
        p.y = 10.0 * 16.0 - p.height;
        app.player = Some(p);
        let p = app.player.as_ref().unwrap();
        // Bottom side (frameX 0), style 1 (frameY 36) → 644.
        assert_eq!(
            hover_icon_simple(79, 0, 36, p, 10, 10),
            Some((644, true))
        );
        // Top side (frameX 36), in snap → 5013.
        assert_eq!(hover_icon_simple(79, 36, 0, p, 10, 10), Some((5013, true)));
        // Top side, OUT of snap (a far tile) → nothing written.
        assert_eq!(hover_icon_simple(79, 36, 0, p, 60, 60), Some((0, false)));
    }

    /// The pylon hover arm (`Player.cs:33932-33979`): the style IS the
    /// type (`frameX/54`, raw int — no byte truncation); the override chain
    /// returns the SAME ids the base switch does.
    #[test]
    fn w4_g86_the_pylon_hover_arm_decodes_the_style() {
        let app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let p = crate::player::Player::spawn(&app.world);
        // Style 0 (frameX 0) → SurfacePurity 4876.
        assert_eq!(hover_icon_simple(597, 0, 0, &p, 0, 0), Some((4876, true)));
        // Style 1 (frameX 54) → Jungle 4875 (the :33939 override).
        assert_eq!(hover_icon_simple(597, 54, 0, &p, 0, 0), Some((4875, true)));
        // Style 10 (frameX 540) → Shimmer 5653 (the :33975 override).
        assert_eq!(hover_icon_simple(597, 540, 0, &p, 0, 0), Some((5653, true)));
        // Out-of-range style → the `_ => 4876` default.
        assert_eq!(hover_icon_simple(597, 594, 0, &p, 0, 0), Some((4876, true)));
        // Style 257 (frameX 13878): the RAW int misses 1..=10 → 4876, not the
        // byte-truncated Jungle 4875 (`TETeleportationPylon.cs:116-132`).
        assert_eq!(hover_icon_simple(597, 257 * 54, 0, &p, 0, 0), Some((4876, true)));
        // Style 266 (frameX 14364) → 4876, not Shimmer 5653.
        assert_eq!(hover_icon_simple(597, 266 * 54, 0, &p, 0, 0), Some((4876, true)));
    }

    /// The constant + candle arms (`Player.cs:33980-34004`) + the
    /// fake-chest icon arms (`:34013-34054`).
    #[test]
    fn w4_g86_the_constant_candle_and_fake_chest_arms() {
        let app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let p = crate::player::Player::spawn(&app.world);
        assert_eq!(hover_icon_simple(621, 0, 0, &p, 0, 0), Some((3750, true)));
        assert_eq!(hover_icon_simple(464, 0, 0, &p, 0, 0), Some((3814, true)));
        assert_eq!(hover_icon_simple(699, 0, 0, &p, 0, 0), Some((5482, true)));
        // Candles: frameY 22 → style 1 → 1405.
        assert_eq!(hover_icon_simple(33, 0, 22, &p, 0, 0), Some((1405, true)));
        // Fake chest 441: frameX 36 → style 1 → 306.
        assert_eq!(hover_icon_simple(441, 36, 0, &p, 0, 0), Some((306, true)));
        // Fake chest 468: frameX 144 → style 4 → 3988.
        assert_eq!(hover_icon_simple(468, 144, 0, &p, 0, 0), Some((3988, true)));
        // Fake chest out-of-range style → icon 0 → noThrow fires, ID stays.
        assert_eq!(hover_icon_simple(441, 1872, 0, &p, 0, 0), Some((0, true)));
        // A kind with no arm here.
        assert_eq!(hover_icon_simple(1, 0, 0, &p, 0, 0), None);
    }

    /// `TileInteractionsMouseOver_Containers` (`Player.cs:35084-35142`):
    /// the no-chest default text, the named-chest text, the style-name
    /// collapse → the icon (the 3988→306 remap), the -1 sentinel. The
    /// lang lock + English init pin the style-name strings (the
    /// `default_chest_name_matches_the_chestui_chain` precedent).
    #[test]
    fn w4_g86_the_container_hover_text_and_icon_collapse() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // No chest at the origin → array[0] text, enabled, ID -1.
        let (id, text, enabled, found) = container_hover(21, 0, 0, 10, 10, &[]);
        assert_eq!(id, -1);
        assert_eq!(text, "Chest", "the style-0 default name");
        assert!(enabled);
        assert_eq!(found, None);
        // An UNNAMED chest at the origin, style 1 (frameX 36): the text
        // collapses to the Gold Chest icon 306 (the style default == the
        // text), ID 306, text "".
        let chests = vec![crate::chest::WorldChest {
            tile: (10, 10),
            ..Default::default()
        }];
        let (id, text, enabled, found) = container_hover(21, 36, 0, 10, 10, &chests);
        assert_eq!(id, 306, "the style-1 icon collapse");
        assert!(text.is_empty(), "the collapse clears the text");
        assert!(enabled);
        assert_eq!(found, Some(0));
        // A NAMED chest keeps its name (no collapse — the name differs
        // from the style default), ID stays -1.
        let named = vec![crate::chest::WorldChest {
            tile: (10, 10),
            name: "My Stash".into(),
            ..Default::default()
        }];
        let (id, text, enabled, _) = container_hover(21, 36, 0, 10, 10, &named);
        assert_eq!(id, -1);
        assert_eq!(text, "My Stash");
        assert!(enabled);
        // The 3988→306 remap: tile 467 style 4 (frameX 144) unnamed →
        // the Dead Man's Chest icon 3988 remaps to the plain Chest 306.
        let dead = vec![crate::chest::WorldChest {
            tile: (10, 10),
            ..Default::default()
        }];
        let (id, text, _, _) = container_hover(467, 144, 0, 10, 10, &dead);
        assert_eq!(id, 306, "the :35134-35136 remap");
        assert!(text.is_empty());
        // The 2x2 origin decode: a hovered right-half cell (frameX 18)
        // resolves the chest at x-1.
        let off = vec![crate::chest::WorldChest {
            tile: (9, 10),
            ..Default::default()
        }];
        let (_, _, _, found) = container_hover(21, 18, 0, 10, 10, &off);
        assert_eq!(found, Some(0), "frameX%36 != 0 → x-1");
    }

    // ---- Batch 4 (§5 arms 11-20) ------------------------------------------
    // WRITTEN NOT RUN (code-only lane). Zero RNG.

    /// `GetItemDrop_Clocks` (`WorldGen.cs:40524`): the range arms +
    /// the tail + the 359 default.
    #[test]
    fn w4_g86_the_clock_drop_table_matches_the_csharp() {
        assert_eq!(item_drop_clocks(0), 359);
        assert_eq!(item_drop_clocks(1), 2237); // 2237 + 1 - 1
        assert_eq!(item_drop_clocks(5), 2241);
        assert_eq!(item_drop_clocks(6), 2560);
        assert_eq!(item_drop_clocks(7), 2575);
        assert_eq!(item_drop_clocks(8), 2591); // 2591 + 8 - 8
        assert_eq!(item_drop_clocks(23), 2606);
        assert_eq!(item_drop_clocks(24), 2809);
        assert_eq!(item_drop_clocks(27), 3127); // the 25/26/27 swap
        assert_eq!(item_drop_clocks(65), 6119);
        assert_eq!(item_drop_clocks(66), 359, "out of range keeps the default");
    }

    /// `GetDoorItem` (`WorldGen.cs:69956`): the range arms + the
    /// tail + the 0 default; style 11 has NO arm (the hover override).
    #[test]
    fn w4_g86_the_door_item_table_matches_the_csharp() {
        assert_eq!(door_item(0), 25);
        assert_eq!(door_item(1), 650);
        assert_eq!(door_item(3), 652);
        assert_eq!(door_item(4), 816); // 812 + 4
        assert_eq!(door_item(8), 820);
        assert_eq!(door_item(9), 837);
        assert_eq!(door_item(10), 912);
        assert_eq!(door_item(11), 0, "style 11 has no GetDoorItem arm");
        assert_eq!(door_item(12), 1137);
        assert_eq!(door_item(15), 1140);
        assert_eq!(door_item(19), 1458);
        assert_eq!(door_item(20), 1709); // 1709 + 20 - 20
        assert_eq!(door_item(23), 1712);
        assert_eq!(door_item(35), 3130); // the 33/34/35 swap
        assert_eq!(door_item(68), 6120);
        assert_eq!(door_item(69), 0, "out of range keeps the default");
    }

    /// `GetItemDrop_Dressers` (`WorldGen.cs:50376`): the range arms
    /// + the tail + the 334 default.
    #[test]
    fn w4_g86_the_dresser_drop_table_matches_the_csharp() {
        assert_eq!(item_drop_dressers(0), 334);
        assert_eq!(item_drop_dressers(1), 647); // 646 + 1
        assert_eq!(item_drop_dressers(3), 649);
        assert_eq!(item_drop_dressers(4), 918);
        assert_eq!(item_drop_dressers(5), 2386); // 2386 + 5 - 5
        assert_eq!(item_drop_dressers(15), 2396);
        assert_eq!(item_drop_dressers(16), 2529);
        assert_eq!(item_drop_dressers(27), 3133); // the 25/26/27 swap
        assert_eq!(item_drop_dressers(64), 6121);
        assert_eq!(item_drop_dressers(65), 334, "out of range keeps the default");
    }

    /// The door hover arm (`Player.cs:34094-34123`): the style decode
    /// (the subtract-54 loop + the frameX column), the style-11 Temple
    /// Key override, the icon-0 refusal.
    #[test]
    fn w4_g86_the_door_hover_decodes_the_style_and_temple_key() {
        // Tile 10, frameY 0, frameX 0 → style 0 → 25.
        assert_eq!(door_hover_icon(10, 0, 0), 25);
        // Tile 10, frameY 54 → style 1 → 650.
        assert_eq!(door_hover_icon(10, 0, 54), 650);
        // Tile 10, frameX 54 (column 1) → style 36 → 3888.
        assert_eq!(door_hover_icon(10, 54, 0), 3888);
        // Tile 11 (the tall door), frameX 72 → column 1 → style 36.
        assert_eq!(door_hover_icon(11, 72, 0), 3888);
        // Style 11: tile 10 frameY 594 (11 * 54) → the Temple Key 1141.
        assert_eq!(door_hover_icon(10, 0, 594), 1141);
        // An unknown style → 0 (the refusal).
        assert_eq!(door_hover_icon(10, 0, 3726), 0); // style 69
    }

    /// The constant hover arms (`Player.cs:34124-34215`): clocks + the
    /// fixed ids + the 216 subtract-40 row.
    #[test]
    fn w4_g86_the_constant_hover_arms() {
        // Clocks: frameX 36 → style 1 → 2237.
        assert_eq!(hover_icon_constants(104, 36, 0), Some(2237));
        assert_eq!(hover_icon_constants(356, 0, 0), Some(3064));
        assert_eq!(hover_icon_constants(663, 0, 0), Some(5381));
        assert_eq!(hover_icon_constants(377, 0, 0), Some(3198));
        // Firework 216: frameY 40 → row 1 → 971.
        assert_eq!(hover_icon_constants(216, 0, 40), Some(971));
        assert_eq!(hover_icon_constants(216, 0, 0), Some(970));
        assert_eq!(hover_icon_constants(387, 0, 0), Some(3239));
        assert_eq!(hover_icon_constants(386, 0, 0), Some(3239));
        assert_eq!(hover_icon_constants(389, 0, 0), Some(3240));
        assert_eq!(hover_icon_constants(388, 0, 0), Some(3240));
        assert_eq!(hover_icon_constants(335, 0, 0), Some(2700));
        assert_eq!(hover_icon_constants(1, 0, 0), None);
    }

    /// The Cannon hover arm (`Player.cs:34149-34181`): the frameX-band
    /// ID + the Reversed subtract-4 loop.
    #[test]
    fn w4_g86_the_cannon_hover_bands_and_reversed() {
        // frameX 0 → band 928, (0/18)%4 = 0 < 2 → Reversed.
        assert_eq!(cannon_hover(0), (928, true));
        // frameX 36 → 928, (36/18)%4 = 2 !< 2 → not Reversed.
        assert_eq!(cannon_hover(36), (928, false));
        // frameX 72 → band 1337, (72/18)%4 = 0 → Reversed.
        assert_eq!(cannon_hover(72), (1337, true));
        // frameX 144 → band 3369.
        assert_eq!(cannon_hover(144), (3369, true));
        // frameX 216 → band 3664.
        assert_eq!(cannon_hover(216), (3664, true));
        // frameX 360 → the ladder ends, ID 0 (enabled/noThrow still fire).
        assert_eq!(cannon_hover(360), (0, true));
    }

    /// The dresser hover TEXT arm (`Player.cs:34055-34093`): the no-chest
    /// default, the named chest, the style-name collapse → the icon, the
    /// lower-half 269. The lang lock + English init pin the style names.
    #[test]
    fn w4_g86_the_dresser_hover_text_and_icon_collapse() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // No chest → dresserType[0] ("Dresser"), ID -1.
        let (id, text) = dresser_hover(0, 0, 10, 10, &[]);
        assert_eq!(id, -1);
        assert_eq!(text, "Dresser");
        // An unnamed chest, style 1 (frameX 54): the collapse → the
        // Ebonwood Dresser icon 647, text "".
        let chests = vec![crate::chest::WorldChest {
            tile: (10, 10),
            ..Default::default()
        }];
        let (id, text) = dresser_hover(54, 0, 10, 10, &chests);
        assert_eq!(id, 647, "the style-1 dresserTypeToIcon");
        assert!(text.is_empty());
        // A named chest keeps its name, ID -1.
        let named = vec![crate::chest::WorldChest {
            tile: (10, 10),
            name: "My Dresser".into(),
            ..Default::default()
        }];
        let (id, text) = dresser_hover(54, 0, 10, 10, &named);
        assert_eq!(id, -1);
        assert_eq!(text, "My Dresser");
        // The lower half (frameY > 0) → the generic Dresser 269, text "".
        let (id, text) = dresser_hover(54, 18, 10, 10, &chests);
        assert_eq!(id, 269, ":34090 the lower-half icon");
        assert!(text.is_empty());
        // The 3x2 origin: a hovered right-column cell (frameX 18) resolves
        // the chest at x-1.
        let off = vec![crate::chest::WorldChest {
            tile: (9, 10),
            ..Default::default()
        }];
        let (id, _) = dresser_hover(18, 0, 10, 10, &off);
        assert_eq!(id, 334, "the style-0 icon via the x-1 origin");
    }

    /// Negative styles mirror the C# unbounded conditions: Lanterns
    /// `style < 10` -> 1389 + style, MusicBoxes `style <= 12` -> 562 + style.
    #[test]
    fn w4_g86_negative_styles_mirror_the_csharp() {
        assert_eq!(get_item_drop_lanterns(-1), 1388);
        assert_eq!(get_item_drop_lanterns(0), 136);
        assert_eq!(get_item_drop_lanterns(7), 1431);
        assert_eq!(get_item_drop_music_boxes(-1), 561);
        assert_eq!(get_item_drop_music_boxes(0), 562);
        assert_eq!(get_item_drop_music_boxes(12), 574);
        assert_eq!(get_item_drop_music_boxes(13), 1596);
        assert_eq!(get_item_drop_music_boxes(101), 576);
    }

    /// A05-0127 — the campfire 215 hover is the `Player.cs:34368-34404`
    /// switch, not `GetCampfireItemDrop` (`object_drop` 215): the C# default
    /// arm is `3046 + style - 1`, so a style >= 16 draws 3061, not 966.
    #[test]
    fn a05_0127_campfire_215_hover_uses_the_csharp_switch() {
        let app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let p = crate::player::Player::spawn(&app.world);
        let hover = |style: i32| hover_icon_extra(215, (style * 54) as i16, 0, &p, 0, 0);
        assert_eq!(hover(0), Some((966, None)));
        assert_eq!(hover(1), Some((3046, None)));
        assert_eq!(hover(4), Some((3049, None)));
        assert_eq!(hover(5), Some((3050, None)));
        assert_eq!(hover(6), Some((3723, None)));
        assert_eq!(hover(7), Some((3724, None)));
        assert_eq!(hover(8), Some((4689, None)));
        assert_eq!(hover(13), Some((4694, None)));
        assert_eq!(hover(14), Some((5299, None)));
        assert_eq!(hover(15), Some((5357, None)));
        assert_eq!(hover(16), Some((3061, None)));
        assert_eq!(hover(20), Some((3065, None)));
    }

    /// A05-0031 — the 43 missing `TileInteractionsMouseOver` arms
    /// (`Player.cs:34344-35066`): frame-decoded furniture, fixed ids, the
    /// extractinator gate, 440's HasItem gate and the four TE holders.
    #[test]
    fn a05_0031_hover_rest_covers_the_missing_tile_arms() {
        use tr_core::tile_entities::{TeItem, TeKind};
        let mut world = tr_core::World::new("a05_0031".into(), 64, 32);
        let none = |_: u16| false;
        let h = |kind: u16, fx: i16, fy: i16| {
            hover_icon_rest(kind, fx, fy, 0, &none, &world, 5, 5)
        };
        // 16/17/18 sawmill/table/workbench: `(frameX/18) >> 1`.
        assert_eq!(h(16, 0, 0), Some((35, None)));
        assert_eq!(h(16, 18, 0), Some((35, None)));
        assert_eq!(h(16, 36, 0), Some((716, None)));
        assert_eq!(h(17, 0, 0), Some((33, None)));
        assert_eq!(h(18, 0, 0), Some((36, None)));
        assert_eq!(h(18, 36, 0), Some((635, None)));
        // Fixed ids.
        for (kind, id) in [
            (77u16, 221u16), (86, 332), (94, 352), (106, 363), (114, 398),
            (217, 995), (218, 996), (220, 998), (228, 1120), (243, 1430),
            (247, 1551), (283, 2172), (300, 2192), (301, 2193), (302, 2194),
            (303, 2195), (304, 2196), (305, 2197), (306, 2198), (307, 2203),
            (308, 2204), (355, 3000), (412, 3549), (475, 3977), (499, 4142),
            (622, 5008),
        ] {
            assert_eq!(h(kind, 0, 0), Some((id, None)), "kind {kind}");
        }
        // 96/101/133/134 frame loops + 172 sinks.
        assert_eq!(h(96, 0, 0), Some((345, None)));
        assert_eq!(h(96, 36, 0), Some((1791, None)));
        assert_eq!(h(101, 0, 0), Some((354, None)));
        assert_eq!(h(101, 54, 0), Some((1414, None)));
        assert_eq!(h(133, 0, 0), Some((524, None)));
        assert_eq!(h(133, 36, 0), Some((524, None)));
        assert_eq!(h(133, 54, 0), Some((1221, None)));
        assert_eq!(h(134, 0, 0), Some((525, None)));
        assert_eq!(h(134, 36, 0), Some((1220, None)));
        assert_eq!(h(172, 0, 0), Some((2827, None)));
        assert_eq!(h(172, 0, 38), Some((2828, None)));
        // 334: noThrow = 2 only (id 0).
        assert_eq!(h(334, 0, 0), Some((0, None)));
        // 470: `frameX % 136 / 34` < 2 → 498, < 4 → 1989 (negative also < 2).
        assert_eq!(h(470, 0, 0), Some((498, None)));
        assert_eq!(h(470, 34, 0), Some((498, None)));
        assert_eq!(h(470, 68, 0), Some((1989, None)));
        assert_eq!(h(470, 102, 0), Some((1989, None)));
        assert_eq!(h(470, 136, 0), Some((498, None)));
        assert_eq!(h(470, -34, 0), Some((498, None)));
        // 440: style = frameX/54; lower half (frameY/54 == 1) or HasItem.
        assert_eq!(h(440, 0, 54), Some((1526, None)));
        assert_eq!(h(440, 54, 0), None);
        assert_eq!(h(440, 54 * 6, 0), None);
        assert_eq!(
            hover_icon_rest(440, 54 * 6, 0, 0, &|k: u16| k == 3643, &world, 5, 5),
            Some((3643, None))
        );
        assert_eq!(
            hover_icon_rest(440, 54 * 7, 0, 0, &|_: u16| true, &world, 5, 5),
            None,
            "style > 6 stays unmapped even with the item carried"
        );
        // 219/642 extractinator: CanBeExtractinated only (no 3347/mosses).
        let ext = |sel: u16| hover_icon_rest(219, 0, 0, sel, &none, &world, 5, 5);
        assert_eq!(ext(424), Some((424, None)));
        assert_eq!(ext(5395), Some((5395, None)));
        assert_eq!(ext(3347), None);
        assert_eq!(ext(4354), None);
        assert_eq!(
            hover_icon_rest(642, 0, 0, 173, &none, &world, 5, 5),
            Some((173, None))
        );
        // TE holders 520/395/698/471.
        let f = world.tile_entities.place_unchecked(TeKind::FoodPlatter, 20, 10);
        world.tile_entities.set_item(f, Some(TeItem { kind: 42, prefix: 0, stack: 1 }));
        let fr = world.tile_entities.place_unchecked(TeKind::ItemFrame, 10, 8);
        world.tile_entities.set_item(fr, Some(TeItem { kind: 500, prefix: 0, stack: 1 }));
        let wr = world.tile_entities.place_unchecked(TeKind::WeaponsRack, 15, 12);
        world.tile_entities.set_item(wr, Some(TeItem { kind: 501, prefix: 0, stack: 1 }));
        let jar = world.tile_entities.place_unchecked(TeKind::DeadCellsDisplayJar, 25, 10);
        world.tile_entities.set_item(jar, Some(TeItem { kind: 502, prefix: 0, stack: 1 }));
        assert_eq!(
            hover_icon_rest(520, 0, 0, 0, &none, &world, 20, 10),
            Some((42, None))
        );
        assert_eq!(
            hover_icon_rest(520, 0, 0, 0, &none, &world, 21, 10),
            Some((0, None)),
            "no TEFoodPlatter at that cell: noThrow only"
        );
        // Item frame hovered on its lower-middle cell (frameX 18, frameY 18).
        assert_eq!(
            hover_icon_rest(395, 18, 18, 0, &none, &world, 11, 9),
            Some((500, None))
        );
        assert_eq!(
            hover_icon_rest(395, 0, 0, 0, &none, &world, 11, 9),
            Some((0, None))
        );
        assert_eq!(
            hover_icon_rest(471, 18, 18, 0, &none, &world, 16, 13),
            Some((501, None))
        );
        assert_eq!(
            hover_icon_rest(698, 0, 36, 0, &none, &world, 25, 12),
            Some((502, None))
        );
        // Empty TE slot → id 0; unknown kind stays None.
        world.tile_entities.set_item(jar, Some(TeItem { kind: 0, prefix: 0, stack: 0 }));
        assert_eq!(
            hover_icon_rest(698, 0, 0, 0, &none, &world, 25, 10),
            Some((0, None))
        );
        assert_eq!(
            hover_icon_rest(1, 0, 0, 0, &none, &world, 5, 5),
            None
        );
    }
}


// ---- WorldGen.GetItemDrop_* style tables (B3-10). Generated from the
// decompiled WorldGen.cs switches: Candelabras/Bookcases/Chandeliers/
// Lanterns/Lamps/Pianos/Sinks/Tables/Workbenches/Chair/Toilet/MusicBoxes +
// StatueStyleToItem. Hand-checked against the source; see registry::object_drop.

pub(crate) fn get_item_drop_candelabras(style: i32) -> u16 {
    match style {
        0 => 349,
        1 => 2092,
        2 => 2093,
        3 => 2094,
        4 => 2095,
        5 => 2096,
        6 => 2097,
        7 => 2098,
        8 => 2099,
        9 => 2100,
        10 => 2101,
        11 => 2102,
        12 => 2103,
        13 => 2149,
        14 => 2150,
        15 => 2151,
        16 => 2152,
        17 => 2227,
        18 => 2522,
        19 => 2541,
        20 => 2555,
        21 => 2570,
        22 => 2664,
        23 => 2665,
        24 => 2666,
        25 => 2667,
        26 => 2668,
        27 => 2825,
        28 => 3168,
        29 => 3170,
        30 => 3169,
        31 => 3893,
        32 => 3935,
        33 => 3961,
        34 => 4149,
        35 => 4170,
        36 => 4191,
        37 => 4212,
        38 => 4302,
        39 => 4570,
        40 => 5152,
        41 => 5173,
        42 => 5194,
        43 => 5552,
        44 => 5605,
        45 => 5693,
        46 => 5716,
        47 => 5742,
        48 => 5759,
        49 => 5780,
        50 => 5801,
        51 => 5822,
        52 => 5843,
        53 => 5861,
        54 => 5882,
        55 => 5901,
        56 => 5935,
        57 => 5958,
        58 => 5978,
        59 => 6001,
        60 => 6024,
        61 => 6047,
        62 => 6070,
        63 => 6093,
        64 => 6114,
        65..=300 => 349,
        _ => 349,
    }
}

pub(crate) fn get_item_drop_bookcases(style: i32) -> u16 {
    match style {
        0 => 354,
        1 => 1414,
        2 => 1415,
        3 => 1416,
        4 => 1463,
        5 => 1512,
        6 => 2020,
        7 => 2021,
        8 => 2022,
        9 => 2023,
        10 => 2024,
        11 => 2025,
        12 => 2026,
        13 => 2027,
        14 => 2028,
        15 => 2029,
        16 => 2030,
        17 => 2031,
        18 => 2135,
        19 => 2136,
        20 => 2137,
        21 => 2138,
        22 => 2233,
        23 => 2536,
        24 => 2540,
        25 => 2554,
        26 => 2569,
        27 => 2670,
        28 => 2817,
        29 => 3165,
        30 => 3167,
        31 => 3166,
        32 => 3917,
        33 => 3933,
        34 => 3960,
        35 => 4147,
        36 => 4168,
        37 => 4189,
        38 => 4210,
        39 => 4300,
        40 => 4568,
        41 => 5150,
        42 => 5171,
        43 => 5192,
        44 => 5550,
        45 => 5603,
        46 => 5691,
        47 => 5714,
        48 => 5758,
        49 => 5779,
        50 => 5800,
        51 => 5821,
        52 => 5842,
        53 => 5860,
        54 => 5881,
        55 => 5900,
        56 => 5934,
        57 => 5957,
        58 => 5977,
        59 => 6000,
        60 => 6023,
        61 => 6046,
        62 => 6069,
        63 => 6092,
        64 => 6113,
        65..=300 => 354,
        _ => 354,
    }
}

pub(crate) fn get_item_drop_chandeliers(style: i32) -> u16 {
    match style {
        0 => 106,
        1 => 107,
        2 => 108,
        3 => 710,
        4 => 711,
        5 => 712,
        6 => 1812,
        7 => 2055,
        8 => 2056,
        9 => 2057,
        10 => 2058,
        11 => 2059,
        12 => 2060,
        13 => 2061,
        14 => 2062,
        15 => 2063,
        16 => 2064,
        17 => 2065,
        18 => 2141,
        19 => 2142,
        20 => 2143,
        21 => 2144,
        22 => 2224,
        23 => 2525,
        24 => 2543,
        25 => 2558,
        26 => 2573,
        27 => 2652,
        28 => 2653,
        29 => 2654,
        30 => 2655,
        31 => 2656,
        32 => 2657,
        33 => 2813,
        34 => 3177,
        35 => 3179,
        36 => 3178,
        37 => 3894,
        38 => 3938,
        39 => 3964,
        40 => 4152,
        41 => 4173,
        42 => 4194,
        43 => 4215,
        44 => 4305,
        45 => 4573,
        46 => 5155,
        47 => 5176,
        48 => 5197,
        49 => 5555,
        50 => 5608,
        51 => 5696,
        52 => 5719,
        53 => 5744,
        54 => 5762,
        55 => 5783,
        56 => 5804,
        57 => 5825,
        58 => 5845,
        59 => 5864,
        60 => 5885,
        61 => 5904,
        62 => 5938,
        63 => 5961,
        64 => 5981,
        65 => 6004,
        66 => 6027,
        67 => 6050,
        68 => 6073,
        69 => 6096,
        70 => 6117,
        71..=300 => 106,
        _ => 106,
    }
}

pub(crate) fn get_item_drop_lanterns(style: i32) -> u16 {
    match style {
        0 => 136,
        1 => 1390,
        2 => 1391,
        3 => 1392,
        4 => 1393,
        5 => 1394,
        6 => 1395,
        7 => 1431,
        8 => 1808,
        9 => 1859,
        10 => 2032,
        11 => 2033,
        12 => 2034,
        13 => 2035,
        14 => 2036,
        15 => 2037,
        16 => 2038,
        17 => 2039,
        18 => 2040,
        19 => 2041,
        20 => 2042,
        21 => 2043,
        22 => 2145,
        23 => 2146,
        24 => 2147,
        25 => 2148,
        26 => 2226,
        27 => 2530,
        28 => 2546,
        29 => 2564,
        30 => 2579,
        31 => 2641,
        32 => 2642,
        33 => 2820,
        34 => 3138,
        35 => 3140,
        36 => 3139,
        37 => 3891,
        38 => 3943,
        39 => 3970,
        40 => 4157,
        41 => 4178,
        42 => 4199,
        43 => 4220,
        44 => 4309,
        45 => 4578,
        46 => 5160,
        47 => 5181,
        48 => 5202,
        49 => 5560,
        50 => 5613,
        51 => 5701,
        52 => 5724,
        53 => 5749,
        54 => 5768,
        55 => 5789,
        56 => 5810,
        57 => 5831,
        58 => 5850,
        59 => 5870,
        60 => 5890,
        61 => 5910,
        62 => 5944,
        63 => 5967,
        64 => 5987,
        65 => 6010,
        66 => 6033,
        67 => 6056,
        68 => 6079,
        69 => 6101,
        70 => 6123,
        71..=300 => 136,
        // C#: `else if (style < 10) result = 1389 + style;` — no lower
        // bound, so negative styles also return 1389 + style (e.g. -1 -> 1388).
        _ if style < 0 => 1389i32.wrapping_add(style) as u16,
        _ => 136,
    }
}

pub(crate) fn get_item_drop_lamps(style: i32) -> u16 {
    match style {
        0 => 342,
        1 => 2082,
        2 => 2083,
        3 => 2084,
        4 => 2085,
        5 => 2086,
        6 => 2087,
        7 => 2088,
        8 => 2089,
        9 => 2090,
        10 => 2091,
        11 => 2129,
        12 => 2130,
        13 => 2131,
        14 => 2132,
        15 => 2133,
        16 => 2134,
        17 => 2225,
        18 => 2533,
        19 => 2547,
        20 => 2563,
        21 => 2578,
        22 => 2643,
        23 => 2644,
        24 => 2645,
        25 => 2646,
        26 => 2647,
        27 => 2819,
        28 => 3135,
        29 => 3137,
        30 => 3136,
        31 => 3892,
        32 => 3942,
        33 => 3969,
        34 => 4156,
        35 => 4177,
        36 => 4198,
        37 => 4219,
        38 => 4308,
        39 => 4577,
        40 => 5159,
        41 => 5180,
        42 => 5201,
        43 => 5559,
        44 => 5612,
        45 => 5700,
        46 => 5723,
        47 => 5748,
        48 => 5767,
        49 => 5788,
        50 => 5809,
        51 => 5830,
        52 => 5849,
        53 => 5869,
        54 => 5889,
        55 => 5909,
        56 => 5943,
        57 => 5966,
        58 => 5986,
        59 => 6009,
        60 => 6032,
        61 => 6055,
        62 => 6078,
        63 => 6100,
        64 => 6122,
        65..=300 => 342,
        _ => 342,
    }
}

pub(crate) fn get_item_drop_pianos(style: i32) -> u16 {
    match style {
        0 => 333,
        1 => 641,
        2 => 642,
        3 => 643,
        4 => 919,
        5 => 2245,
        6 => 2246,
        7 => 2247,
        8 => 2254,
        9 => 2255,
        10 => 2256,
        11 => 2376,
        12 => 2377,
        13 => 2378,
        14 => 2379,
        15 => 2380,
        16 => 2381,
        17 => 2382,
        18 => 2383,
        19 => 2384,
        20 => 2385,
        21 => 2531,
        22 => 2548,
        23 => 2565,
        24 => 2580,
        25 => 2671,
        26 => 2821,
        27 => 3141,
        28 => 3143,
        29 => 3142,
        30 => 3915,
        31 => 3916,
        32 => 3944,
        33 => 3971,
        34 => 4158,
        35 => 4179,
        36 => 4200,
        37 => 4221,
        38 => 4310,
        39 => 4579,
        40 => 5161,
        41 => 5182,
        42 => 5203,
        43 => 5561,
        44 => 5614,
        45 => 5702,
        46 => 5725,
        47 => 5750,
        48 => 5769,
        49 => 5790,
        50 => 5811,
        51 => 5832,
        52 => 5851,
        53 => 5871,
        54 => 5891,
        55 => 5911,
        56 => 5945,
        57 => 5968,
        58 => 5988,
        59 => 6011,
        60 => 6034,
        61 => 6057,
        62 => 6080,
        63 => 6102,
        64 => 6124,
        65..=300 => 333,
        _ => 333,
    }
}

pub(crate) fn get_item_drop_sinks(style: i32) -> u16 {
    match style {
        0 => 2827,
        1 => 2828,
        2 => 2829,
        3 => 2830,
        4 => 2831,
        5 => 2832,
        6 => 2833,
        7 => 2834,
        8 => 2835,
        9 => 2836,
        10 => 2837,
        11 => 2838,
        12 => 2839,
        13 => 2840,
        14 => 2841,
        15 => 2842,
        16 => 2843,
        17 => 2844,
        18 => 2845,
        19 => 2846,
        20 => 2847,
        21 => 2848,
        22 => 2849,
        23 => 2850,
        24 => 2851,
        25 => 2852,
        26 => 2853,
        27 => 2854,
        28 => 2855,
        29 => 3147,
        30 => 3149,
        31 => 3148,
        32 => 3896,
        33 => 3946,
        34 => 3972,
        35 => 4160,
        36 => 4181,
        37 => 4202,
        38 => 4223,
        39 => 4312,
        40 => 4581,
        41 => 5163,
        42 => 5184,
        43 => 5205,
        44 => 5563,
        45 => 5616,
        46 => 5704,
        47 => 5727,
        48 => 5752,
        49 => 5771,
        50 => 5792,
        51 => 5813,
        52 => 5834,
        53 => 5853,
        54 => 5873,
        55 => 5892,
        56 => 5913,
        57 => 5947,
        58 => 5969,
        59 => 5990,
        60 => 6013,
        61 => 6036,
        62 => 6059,
        63 => 6082,
        64 => 6104,
        65 => 6126,
        66..=300 => 2827,
        _ => 2827,
    }
}

pub(crate) fn get_item_drop_tables(style: i32, second_type: bool) -> u16 {
    if second_type {
        return match style {
            0 => 3920,
            1 => 3948,
            2 => 3974,
            3 => 4162,
            4 => 4183,
            5 => 4204,
            6 => 4225,
            7 => 4314,
            8 => 4583,
            9 => 5165,
            10 => 5186,
            11 => 5207,
            12 => 5565,
            13 => 5618,
            14 => 5706,
            15 => 5729,
            16 => 5773,
            17 => 5794,
            18 => 5815,
            19 => 5836,
            20 => 5875,
            21 => 5894,
            22 => 5915,
            23 => 5949,
            24 => 5971,
            25 => 5992,
            26 => 6015,
            27 => 6038,
            28 => 6061,
            29 => 6084,
            30 => 6106,
            31 => 6128,
            32..=300 => 3920,
            _ => 3920,
        };
    }
    match style {
        0 => 32,
        1 => 638,
        2 => 639,
        3 => 640,
        4 => 827,
        5 => 828,
        6 => 829,
        7 => 830,
        8 => 917,
        9 => 1144,
        10 => 1397,
        11 => 1400,
        12 => 1403,
        13 => 1460,
        14 => 1510,
        15 => 1713,
        16 => 1714,
        17 => 1715,
        18 => 1716,
        19 => 1717,
        20 => 1718,
        21 => 1794,
        22 => 1816,
        23 => 1926,
        24 => 2248,
        25 => 2259,
        26 => 2532,
        27 => 2550,
        28 => 677,
        29 => 2583,
        30 => 2743,
        31 => 2824,
        32 => 3153,
        33 => 3155,
        34 => 3154,
        35..=300 => 32,
        _ => 32,
    }
}

pub(crate) fn get_item_drop_workbenches(style: i32) -> u16 {
    match style {
        0 => 36,
        1 => 635,
        2 => 636,
        3 => 637,
        4 => 811,
        5 => 812,
        6 => 813,
        7 => 814,
        8 => 815,
        9 => 916,
        10 => 1145,
        11 => 1398,
        12 => 1401,
        13 => 1404,
        14 => 1461,
        15 => 1511,
        16 => 1795,
        17 => 1817,
        18 => 2229,
        19 => 2251,
        20 => 2252,
        21 => 2253,
        22 => 2534,
        23 => 673,
        24 => 2631,
        25 => 2632,
        26 => 2633,
        27 => 2826,
        28 => 3156,
        29 => 3158,
        30 => 3157,
        31 => 3909,
        32 => 3910,
        33 => 3949,
        34 => 3975,
        35 => 4163,
        36 => 4184,
        37 => 4205,
        38 => 4226,
        39 => 4315,
        40 => 4584,
        41 => 5166,
        42 => 5187,
        43 => 5208,
        44 => 5566,
        45 => 5619,
        46 => 5707,
        47 => 5730,
        48 => 5775,
        49 => 5796,
        50 => 5817,
        51 => 5838,
        52 => 5856,
        53 => 5877,
        54 => 5896,
        55 => 5917,
        56 => 5951,
        57 => 5973,
        58 => 5994,
        59 => 6017,
        60 => 6040,
        61 => 6063,
        62 => 6086,
        63 => 6108,
        64 => 6130,
        65..=300 => 36,
        _ => 36,
    }
}

pub(crate) fn get_item_drop_chairs(style: i32) -> u16 {
    match style {
        0 => 34,
        1 => 358,
        2 => 628,
        3 => 629,
        4 => 630,
        5 => 806,
        6 => 807,
        7 => 808,
        8 => 809,
        9 => 810,
        10 => 826,
        11 => 915,
        12 => 1143,
        13 => 1396,
        14 => 1399,
        15 => 1402,
        16 => 1459,
        17 => 1509,
        18 => 1703,
        19 => 1704,
        20 => 1705,
        21 => 1706,
        22 => 1707,
        23 => 1708,
        24 => 1792,
        25 => 1814,
        26 => 1925,
        27 => 2228,
        28 => 2288,
        29 => 2524,
        30 => 2557,
        31 => 2572,
        32 => 2812,
        33 => 3174,
        34 => 3176,
        35 => 3175,
        36 => 3889,
        37 => 3937,
        38 => 3963,
        39 => 4151,
        40 => 4172,
        41 => 4193,
        42 => 4214,
        43 => 4304,
        44 => 4572,
        45 => 5154,
        46 => 5175,
        47 => 5196,
        48 => 5554,
        49 => 5607,
        50 => 5695,
        51 => 5718,
        52 => 5761,
        53 => 5782,
        54 => 5803,
        55 => 5824,
        56 => 5863,
        57 => 5884,
        58 => 5903,
        59 => 5937,
        60 => 5960,
        61 => 5980,
        62 => 6003,
        63 => 6026,
        64 => 6049,
        65 => 6072,
        66 => 6095,
        67 => 6116,
        68..=300 => 34,
        _ => 34,
    }
}

pub(crate) fn get_item_drop_toilets(style: i32) -> u16 {
    match style {
        0 => 4096,
        1 => 4097,
        2 => 4098,
        3 => 4099,
        4 => 4100,
        5 => 4101,
        6 => 4102,
        7 => 4103,
        8 => 4104,
        9 => 4105,
        10 => 4106,
        11 => 4107,
        12 => 4108,
        13 => 4109,
        14 => 4110,
        15 => 4111,
        16 => 4112,
        17 => 4113,
        18 => 4114,
        19 => 4115,
        20 => 4116,
        21 => 4117,
        22 => 4118,
        23 => 4119,
        24 => 4120,
        25 => 4121,
        26 => 4122,
        27 => 4123,
        28 => 4124,
        29 => 4125,
        30 => 4126,
        31 => 4127,
        32 => 4141,
        33 => 4165,
        34 => 4186,
        35 => 4207,
        36 => 4228,
        37 => 4316,
        38 => 4586,
        39 => 4731,
        40 => 5168,
        41 => 5189,
        42 => 5210,
        43 => 5568,
        44 => 5621,
        45 => 5709,
        46 => 5732,
        47 => 5755,
        48 => 5774,
        49 => 5795,
        50 => 5816,
        51 => 5837,
        52 => 5855,
        53 => 5876,
        54 => 5895,
        55 => 5916,
        56 => 5950,
        57 => 5972,
        58 => 5993,
        59 => 6016,
        60 => 6039,
        61 => 6062,
        62 => 6085,
        63 => 6107,
        64 => 6129,
        65..=300 => 4096,
        _ => 4096,
    }
}

pub(crate) fn get_item_drop_music_boxes(style: i32) -> u16 {
    // C#: `if (style <= 12) result = 562 + style;` — no lower bound, so
    // negative styles also return 562 + style (e.g. -1 -> 561).
    if style <= 12 {
        return 562i32.wrapping_add(style) as u16;
    }
    match style {
        13 => 1596,
        14 => 1597,
        15 => 1598,
        16 => 1599,
        17 => 1600,
        18 => 1601,
        19 => 1602,
        20 => 1603,
        21 => 1604,
        22 => 1605,
        23 => 1606,
        24 => 1607,
        25 => 1608,
        26 => 1609,
        27 => 1610,
        28 => 1963,
        29 => 1964,
        30 => 1965,
        31 => 2742,
        32 => 3044,
        33 => 3235,
        34 => 3236,
        35 => 3237,
        36 => 3370,
        37 => 3371,
        38 => 3796,
        39 => 3869,
        40 => 4082,
        41 => 4078,
        42 => 4079,
        43 => 4077,
        44 => 4080,
        45 => 4081,
        46 => 4237,
        47 => 4356,
        48 => 4357,
        49 => 4358,
        50 => 4421,
        51 => 4606,
        52 => 4979,
        53 => 4985,
        54 => 4990,
        55 => 4991,
        56 => 4992,
        57 => 5006,
        58 => 5014,
        59 => 5015,
        60 => 5016,
        61 => 5017,
        62 => 5018,
        63 => 5019,
        64 => 5020,
        65 => 5021,
        66 => 5022,
        67 => 5023,
        68 => 5024,
        69 => 5025,
        70 => 5026,
        71 => 5027,
        72 => 5028,
        73 => 5029,
        74 => 5030,
        75 => 5031,
        76 => 5032,
        77 => 5033,
        78 => 5034,
        79 => 5035,
        80 => 5036,
        81 => 5037,
        82 => 5038,
        83 => 5039,
        84 => 5040,
        85 => 5044,
        86 => 5112,
        87 => 5362,
        88 => 5578,
        89 => 5538,
        90 => 5579,
        91 => 5580,
        92 => 5539,
        93 => 5581,
        94 => 5582,
        95 => 5637,
        96 => 5638,
        97 => 5639,
        98 => 6144,
        99 => 6145,
        100 => 6146,
        101..=300 => 576,
        _ => 576,
    }
}

pub(crate) fn statue_style_to_item(style: i32) -> u16 {
    match style {
        0 => 360,
        1 => 52,
        2 => 438,
        3 => 439,
        4 => 440,
        5 => 441,
        6 => 442,
        7 => 443,
        8 => 444,
        9 => 445,
        10 => 446,
        11 => 447,
        12 => 448,
        13 => 449,
        14 => 450,
        15 => 451,
        16 => 452,
        17 => 453,
        18 => 454,
        19 => 455,
        20 => 456,
        21 => 457,
        22 => 458,
        23 => 459,
        24 => 460,
        25 => 461,
        26 => 462,
        27 => 463,
        28 => 464,
        29 => 465,
        30 => 466,
        31 => 467,
        32 => 468,
        33 => 469,
        34 => 470,
        35 => 471,
        36 => 472,
        37 => 473,
        38 => 474,
        39 => 475,
        40 => 476,
        41 => 477,
        42 => 478,
        43 => 1152,
        44 => 1153,
        45 => 1154,
        46 => 1408,
        47 => 1409,
        48 => 1410,
        49 => 1462,
        50 => 2672,
        51 => 3651,
        52 => 3652,
        53 => 3653,
        54 => 3654,
        55 => 3655,
        56 => 3656,
        57 => 3657,
        58 => 3658,
        59 => 3659,
        60 => 3660,
        61 => 3661,
        62 => 3662,
        63 => 3708,
        64 => 3709,
        65 => 3710,
        66 => 3711,
        67 => 3712,
        68 => 3713,
        69 => 3714,
        70 => 3715,
        71 => 3716,
        72 => 3717,
        73 => 3718,
        74 => 3719,
        75 => 3720,
        76 => 4397,
        77 => 4360,
        78 => 4342,
        79 => 4466,
        80 => 5317,
        81 => 5318,
        82 => 5319,
        83 => 519,
        84 => 520,
        85 => 521,
        86 => 522,
        87 => 523,
        88 => 524,
        89 => 525,
        90 => 526,
        91 => 527,
        92 => 528,
        93 => 529,
        94 => 530,
        95 => 531,
        96 => 532,
        97 => 533,
        98 => 534,
        99 => 535,
        100 => 536,
        101 => 537,
        102 => 538,
        103 => 539,
        104 => 540,
        105 => 541,
        106 => 542,
        107 => 543,
        108 => 544,
        109 => 545,
        110 => 546,
        111 => 547,
        112 => 548,
        113 => 549,
        114 => 550,
        115 => 551,
        116 => 552,
        117 => 553,
        118 => 554,
        119 => 555,
        120 => 556,
        121 => 557,
        122 => 558,
        123 => 559,
        124 => 560,
        125 => 561,
        126 => 562,
        127 => 563,
        128 => 564,
        129 => 565,
        130 => 566,
        131 => 567,
        132 => 568,
        133 => 569,
        134 => 570,
        135 => 571,
        136 => 572,
        137 => 573,
        138 => 574,
        139 => 575,
        140 => 576,
        141 => 577,
        142 => 578,
        143 => 579,
        144 => 580,
        145 => 581,
        146 => 582,
        147 => 583,
        148 => 584,
        149 => 585,
        150 => 586,
        151 => 587,
        152 => 588,
        153 => 589,
        154 => 590,
        155 => 591,
        156 => 592,
        157 => 593,
        158 => 594,
        159 => 595,
        160 => 596,
        161 => 597,
        162 => 598,
        163 => 599,
        164 => 600,
        165 => 601,
        166 => 602,
        167 => 603,
        168 => 604,
        169 => 605,
        170 => 606,
        171 => 607,
        172 => 608,
        173 => 609,
        174 => 610,
        175 => 611,
        176 => 612,
        177 => 613,
        178 => 614,
        179 => 615,
        180 => 616,
        181 => 617,
        182 => 618,
        183 => 619,
        184 => 620,
        185 => 621,
        186 => 622,
        187 => 623,
        188 => 624,
        189 => 625,
        190 => 626,
        191 => 627,
        192 => 628,
        193 => 629,
        194 => 630,
        195 => 631,
        196 => 632,
        197 => 633,
        198 => 634,
        199 => 635,
        200 => 636,
        201 => 637,
        202 => 638,
        203 => 639,
        204 => 640,
        205 => 641,
        206 => 642,
        207 => 643,
        208 => 644,
        209 => 645,
        210 => 646,
        211 => 647,
        212 => 648,
        213 => 649,
        214 => 650,
        215 => 651,
        216 => 652,
        217 => 653,
        218 => 654,
        219 => 655,
        220 => 656,
        221 => 657,
        222 => 658,
        223 => 659,
        224 => 660,
        225 => 661,
        226 => 662,
        227 => 663,
        228 => 664,
        229 => 665,
        230 => 666,
        231 => 667,
        232 => 668,
        233 => 669,
        234 => 670,
        235 => 671,
        236 => 672,
        237 => 673,
        238 => 674,
        239 => 675,
        240 => 676,
        241 => 677,
        242 => 678,
        243 => 679,
        244 => 680,
        245 => 681,
        246 => 682,
        247 => 683,
        248 => 684,
        249 => 685,
        250 => 686,
        251 => 687,
        252 => 688,
        253 => 689,
        254 => 690,
        255 => 691,
        256 => 692,
        257 => 693,
        258 => 694,
        259 => 695,
        260 => 696,
        261 => 697,
        262 => 698,
        263 => 699,
        264 => 700,
        265 => 701,
        266 => 702,
        267 => 703,
        268 => 704,
        269 => 705,
        270 => 706,
        271 => 707,
        272 => 708,
        273 => 709,
        274 => 710,
        275 => 711,
        276 => 712,
        277 => 713,
        278 => 714,
        279 => 715,
        280 => 716,
        281 => 717,
        282 => 718,
        283 => 719,
        284 => 720,
        285 => 721,
        286 => 722,
        287 => 723,
        288 => 724,
        289 => 725,
        290 => 726,
        291 => 727,
        292 => 728,
        293 => 729,
        294 => 730,
        295 => 731,
        296 => 732,
        297 => 733,
        298 => 734,
        299 => 735,
        300 => 736,
        // C# default arm: `438 + style - 2` (`WorldGen.cs:38353-38416`, default arm `38411`).
        _ => (438 + style - 2).max(0) as u16,
    }
}
