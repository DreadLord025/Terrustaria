//! The block-swap accessibility feature — `Player.PlaceThing_TryReplacingTiles`
//! (`Player.cs:40235-40309`) + `PlaceThing_ValidTileForReplacement`
//! (`:40311-40440`) + the two validity sub-checks (`:40442-40490`), wired at
//! the `PlaceThing_Tiles` head (`:40122-40125`, the `TileReplacementEnabled`
//! gate = `builderAccStatus[10] == 0`, `:3360`). The world write is
//! `tr_core::edit::replace_tile_write` (`WorldGen.ReplaceTile`,
//! `WorldGen.cs:63167-63189`); the kill-effects (dust/sound/drops/fossil
//! shatter) run here in the C# order (`:63179-63187`).
//!
//! The `hitReplace` damage book (`Player.cs:1644`) is a SECOND `HitTile`
//! (`App::hit_replace`); `ClearMiningCacheAt` clears both (`:54514-54518`).
//!
//! Deliberate deviation (the `break_tile` convention, research D3): the
//! fail tick's `KillTile_MakeTileDust` dust (`Player.cs:40269-40273`) is still
//! SKIPPED; the `ReplaceTile` success dust (`:63179-63183`) now runs through
//! `world_dust_tile::tile_break_burst(..., fail: false)` before the sounds.
//! The sounds + drops + the write + every gate ARE ported.

use tr_core::tiledata as td;
use tr_core::{edit, World};

use crate::app::App;
use crate::registry;

use super::auto_actuator::{auto_accessory_cache, auto_actuate_after_place};
use super::{
    break_drop_events_centred, cell_drops, drop_ctx, pick_world, HitCell, ONE_TICK_SECS,
};

/// The result of the replacement attempt — the C# `canUse` return plus the
/// timer re-arms the caller must keep (the placement route's generic
/// cadence would clobber them).
pub(super) enum SwapOutcome {
    /// `canUse` unchanged — the normal placement route proceeds.
    Proceed,
    /// `canUse = false` with no timer change (the no-pickaxe / zero-damage
    /// refusals, `:40247`/:40259): the tick is consumed, nothing re-arms.
    Blocked,
    /// The fail tick (`:40280-40281`) or the success (`:40303-40304`):
    /// `(swing_secs, item_time_secs)` — the caller applies them AFTER the
    /// use-start (the C# start runs before `PlaceThing`).
    Timed(f32, f32),
}

/// `ItemID.Sets.SortingPriorityRopes` (`ID/ItemID.cs:1156`): the five rope
/// items — they never replace (`Player.cs:40324-40327`).
fn is_rope_item(kind: u16) -> bool {
    matches!(kind, 965 | 85 | 2996 | 3077 | 3078)
}

/// `Player.GetBestPickaxe` (`Player.cs:40492-40503`): the highest-pick
/// item in the 50-slot grid (the first wins ties — the C#'s strict `>`).
fn best_pickaxe(app: &App) -> Option<(crate::item::ItemSlot, i32)> {
    let mut best: Option<(crate::item::ItemSlot, i32)> = None;
    for slot in &app.inventory {
        if slot.count == 0 {
            continue;
        }
        let Some(def) = registry::get(slot.kind) else {
            continue;
        };
        let pick = i32::from(def.pick);
        if pick > 0 && best.is_none_or(|(_, b)| pick > b) {
            // A05-C0560: keep the whole slot so the prefixed `useTime`
            // (`bestPickaxe.useTime`) reaches the block-swap timers.
            best = Some((*slot, pick));
        }
    }
    best
}

/// `Player.PlaceThing_CheckPlatformSolidityForBlockSwap`
/// (`Player.cs:40442-40453`): a platform/planter-box target refuses a
/// non-platform replacement while the player's hitbox overlaps the cell.
fn platform_solidity_ok(app: &App, target: u16, current: u16, x: i32, y: i32) -> bool {
    if (td::SET_PLATFORMS.has(current) || current == 380)
        && !td::SET_PLATFORMS.has(target)
        && target != 380
    {
        let Some(p) = app.player.as_ref() else {
            return true;
        };
        // `Rectangle.Intersects` — strict `<` on both axes; `Entity.Hitbox`
        // truncates the position to int first (`Entity.cs:171-176`:
        // `new Rectangle((int)position.X, (int)position.Y, width, height)`),
        // so the test reads the truncated integer hitbox
        // (`Player.cs:40446-40447`, c2758).
        let (rx, ry) = (x * 16, y * 16);
        let (px, py) = (p.x as i32, p.y as i32);
        if px < rx + 16
            && rx < px + p.width as i32
            && py < ry + 16
            && ry < py + p.height as i32
        {
            return false;
        }
    }
    true
}

/// `Player.PlaceThing_CheckSpecificValidtyCaseForBlockSwap`
/// (`Player.cs:40455-40490`): the falling-block support rule (a 110+ pick
/// or a non-falling cell above lifts it) + the wet spike refusal.
fn specific_validity_ok(app: &App, target: u16, current: u16, x: i32, y: i32) -> bool {
    let falling_target = td::SET_FALLING.has(target);
    let mut falling_refuse = td::SET_FALLING.has(current) && !falling_target;
    if falling_refuse {
        if best_pickaxe(app).is_some_and(|(_, pick)| pick >= 110) {
            falling_refuse = false;
        }
    }
    if falling_refuse && y > 0 {
        // `:40467-40480` — the above cell lifts the refusal when it is
        // inactive or non-falling (a null above keeps it).
        if let Some(above) = app.world.tile(x, y - 1) {
            if !above.active() || !td::SET_FALLING.has(above.kind) {
                falling_refuse = false;
            }
        }
    }
    if falling_refuse {
        return false;
    }
    // `:40485-40488` — the wet spikes 546/557 refuse.
    let liquid = app.world.tile(x, y).map_or(0, |t| t.liquid);
    if matches!(current, 546 | 557) && liquid > 0 {
        return false;
    }
    true
}

/// `Player.PlaceThing_ValidTileForReplacement` (`Player.cs:40311-40440`).
/// `target`/`style` are the biome-converted held-item values (the caller
/// resolves them, `:40313-40322`).
fn valid_tile_for_replacement(app: &mut App, target: u16, style: i32, x: i32, y: i32) -> bool {
    let held_kind = app.inventory[app.selected].kind;
    if is_rope_item(held_kind) {
        return false;
    }
    if td::TILE_MOSS.has(target) {
        return false;
    }
    if td::SET_DOESNT_PLACE_WITH_TILE_REPLACEMENT.has(target) {
        return false;
    }
    let Some(tile) = app.world.tile(x, y).copied() else {
        return false;
    };
    if td::SET_DOESNT_GET_REPLACED_WITH_TILE_REPLACEMENT.has(tile.kind) {
        return false;
    }
    if !specific_validity_ok(app, target, tile.kind, x, y) {
        return false;
    }
    if !platform_solidity_ok(app, target, tile.kind, x, y) {
        return false;
    }
    if tr_core::tileobject::tile_cut(tile.kind) {
        return false;
    }
    // `:40352-40405` — the same-kind style swaps: platforms compare
    // frameY/18, torches frameY/22 (the wet-torch gate first), campfires
    // frameX/54 (the wet gate reads the target's WaterPlacement).
    if td::SET_PLATFORMS.has(tile.kind) && tile.kind == target {
        return i32::from(tile.frame_y) != style * 18;
    }
    if td::SET_TORCHES.has(tile.kind) {
        if tile.liquid > 0 {
            if target == 4 && !matches!(style, 8 | 11 | 17) {
                return false;
            }
            if !water_placement_allowed(target, style) {
                return false;
            }
        }
        if tile.kind == target {
            return i32::from(tile.frame_y) != style * 22;
        }
    }
    if td::SET_CAMPFIRES.has(tile.kind) {
        if tile.liquid > 0 && !water_placement_allowed(target, style) {
            return false;
        }
        if tile.kind == target {
            return i32::from(tile.frame_x) / 54 != style;
        }
    }
    // `:40390-40405` — the chest/dresser pairs: a different style always
    // replaces, the same style only when the kinds differ.
    if td::SET_BASIC_CHEST.has(tile.kind) && td::SET_BASIC_CHEST.has(target) {
        if i32::from(tile.frame_x) / 36 == style {
            return tile.kind != target;
        }
        return true;
    }
    if td::SET_BASIC_DRESSER.has(tile.kind) && td::SET_BASIC_DRESSER.has(target) {
        if i32::from(tile.frame_x) / 54 == style {
            return tile.kind != target;
        }
        return true;
    }
    // `:40406-40422` — the rope exception, then the frame-important gate.
    let mut rope_exception = false;
    if td::TILE_ROPE.has(tile.kind) {
        rope_exception = target == 314 || target == 380 || td::SET_PLATFORMS.has(target);
        if !rope_exception {
            return false;
        }
    }
    if !rope_exception
        && tr_core::tileobject::frame_important(target)
        && !td::SET_PLATFORMS.has(target)
    {
        return false;
    }
    if tile.kind == target {
        return false;
    }
    // `:40423-40426` — the getGoodWorld trap dart 230 refuses.
    if tile.kind == 230
        && app
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        return false;
    }
    // `:40427-40434` — the drop-equals-held refusal (the swap would mint
    // the item it consumes): `KillTile_GetItemDrops` runs on the live
    // `UpdatePlayers` stream and its `dropItem` is compared to the held item.
    if !td::SET_IGNORES_TILE_REPLACEMENT_DROP_CHECK_WHEN_BEING_PLACED.has(target) {
        if let Some(drop) = replacement_drop_item(app, x, y, &tile) {
            if drop == held_kind {
                return false;
            }
        }
    }
    edit::would_tile_replacement_work(&app.world, target, x, y)
}

/// `TileObjectData.GetTileData(type, style).WaterPlacement == Allowed`
/// (`Player.cs:40364-40368/:40379-40383`): a null def passes (the C#'s
/// `tileData != null &&` guard).
fn water_placement_allowed(target: u16, style: i32) -> bool {
    if style < 0 {
        return true;
    }
    let Some(def) = tr_core::tileobject::def_for_tile(target) else {
        return true;
    };
    let Some(data) = tr_core::tileobject::get_tile_data(def, style, 0) else {
        return true;
    };
    data.water_placement == tr_core::tileobject::LiquidPlacement::Allowed
}

/// The `KillTile_GetItemDrops` probe for the drop-equals-held refusal
/// (`Player.cs:40429-40433`: `WorldGen.KillTile_GetItemDrops(tileTargetX,
/// tileTargetY, tile, out dropItem, …)`; `if (dropItem == HeldItem.type) return
/// false;`). The call passes NO `includeLargeObjectDrops` (the default false,
/// `WorldGen.cs:64593`) — the chest/dresser/campfire kinds (21/467/88/215) sit
/// in the no-drop case list, so they never refuse here.
///
/// The probe runs the full drop computation on the LIVE `UpdatePlayers`
/// stream (the C# `Main.rand`): the per-cell `cell_drops` slice (herb/seed/
/// plant rolls included), the tree arms the break path resolves from its kill
/// records (trunk 5/596/616/634 `KillTile_GetTreeDrops`, palm 323, gem trees
/// 583-589, mushroom 71/72, cactus 80), the `case 571` `genRand.Next(1, 3)`
/// roll (`WorldGen.cs:65019-65022`) and the `case 428` `PressurePlateHelper.
/// DestroyPlate(new Point(x, y))` side effect (`WorldGen.cs:65943-65960`).
fn replacement_drop_item(app: &mut App, x: i32, y: i32, tile: &tr_core::tile::Tile) -> Option<u16> {
    let kind = tile.kind;
    let hit = HitCell {
        x,
        y,
        kind,
        frame_x: tile.frame_x,
        frame_y: tile.frame_y,
    };
    let ctx = drop_ctx(app);
    let staff_bonus = super::staff_of_regrowth(app.inventory[app.selected].kind);
    let axe_power = registry::get(app.inventory[app.selected].kind).map_or(0, |d| i32::from(d.axe));
    // `case 428` (`WorldGen.cs:65943-65960`): the drop switch fires
    // `PressurePlateHelper.DestroyPlate(new Point(x, y))` on every probe —
    // even when the swap is then refused (the live-tile release poke).
    if kind == 428 {
        crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
        app.wiring.destroy_plate(&mut app.world, x, y);
    }
    let drop = match kind {
        // `case 5/596/616/634` (`WorldGen.cs:65846-65863`):
        // `KillTile_GetTreeDrops` — the acorn/mushroom/bonus rolls ride the
        // house genRand stand-in (seeded from one `Main.rand` throw) and the
        // short-circuited `Main.rand.Next(3) == 0` second chance.
        5 | 596 | 616 | 634 => {
            // `KillTile_GetTreeDrops` (`WorldGen.cs:66828-66848`): the
            // canopy-marker acorn roll (`frameX >= 22 && frameY >= 198`) is
            // gated behind `Main.netMode != 1`; on a net client it draws
            // nothing and `dropItem` stays 0 (early return before wood).
            if app.is_client() && tile.frame_x >= 22 && tile.frame_y >= 198 {
                None
            } else {
                let (tree_type, _, _) = tr_core::tree::tree_type_and_bottom(&app.world, x, y);
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                super::trunk_tree_drops(
                    tree_type,
                    tile.frame_x,
                    tile.frame_y,
                    axe_power,
                    rng,
                )
                .into_iter()
                .find(|&(id, _)| id != 27)
                .map(|(id, _)| id)
            }
        }
        // `case 323` (`WorldGen.cs:65864-65898`): palm — `dropItem = 2504`, the
        // tenthAnniversary `genRand.Next(2, 5)` roll, then the ground-walk
        // override (`234 → 911`, `116 → 621`, `112 → 619`).
        323 => {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            if ctx.tenth_anniversary {
                let mut gen_stream = tr_core::tile_light::FastRandom::new(rng.next() as u64);
                let _ = gen_stream.next_range(2, 5);
            }
            let mut item = 2504u16;
            let mut j = y;
            while j < app.world.height as i32 - 1 {
                let Some(t) = app.world.tile(x, j) else {
                    break;
                };
                if t.active() && td::TILE_SOLID.has(t.kind) {
                    break;
                }
                j += 1;
            }
            if let Some(t) = app.world.tile(x, j) {
                if t.active() {
                    item = match t.kind {
                        234 => 911, // the crimson sand → Shadewood
                        116 => 621, // the hallow sand → Pearlwood
                        112 => 619, // the ebon sand → Ebonwood
                        _ => item,
                    };
                }
            }
            Some(item)
        }
        // `case 571` (`WorldGen.cs:65019-65022`): `dropItem = 4564;
        // dropItemStack = genRand.Next(1, 3);` — the stack roll still consumes
        // the stream on every probe.
        571 => {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            let mut gen_stream = tr_core::tile_light::FastRandom::new(rng.next() as u64);
            let _ = gen_stream.next_range(1, 3);
            Some(4564)
        }
        // `case 583..589` (`WorldGen.cs:66335-66383`): `SetGemTreeDrops` +
        // the stone `Main.rand.Next(1, 3)` stack roll.
        583..=589 => {
            let (gem, seed) = match kind {
                583 => (180, 4851), // Topaz
                584 => (181, 4852), // Amethyst
                585 => (177, 4853), // Sapphire
                586 => (179, 4854), // Emerald
                587 => (178, 4855), // Ruby
                588 => (182, 4856), // Diamond
                _ => (999, 4857),   // Amber
            };
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            super::gem_tree_drops(gem, seed, tile.frame_x, tile.frame_y, rng)
                .into_iter()
                .next()
                .map(|(id, _)| id)
        }
        // `case 71: case 72:` (`WorldGen.cs:66278-66288`): `Next(40) == 0`
        // → 194, else `Next(2) == 0` → 183.
        71 | 72 => {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            super::mushroom_tree_drops(rng)
                .into_iter()
                .next()
                .map(|(id, _)| id)
        }
        // `case 80` (`WorldGen.cs:65348-65350`): the flat Cactus 276.
        80 => Some(276),
        _ => {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            cell_drops(&hit, staff_bonus, rng, &ctx)
                .first()
                .map(|&(id, _, _, _)| id)
        }
    };
    // The release poke's queued click / door cues ride the probe's live
    // `UpdatePlayers` stream (the C# `HitSwitch` plays immediately).
    if kind == 428 {
        for (px, py) in app.wiring.take_switch_clicks() {
            app.audio.play_switch_click(
                px as f32,
                py as f32,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        for (open, px, py) in app.wiring.take_door_cues() {
            app.audio.play_door_sound(
                open,
                px as f32,
                py as f32,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        for (n, dx, dy, d) in app.wiring.take_door_echoes() {
            app.send_door_toggle(n as u8, dx, dy, d);
        }
    }
    drop
}

/// `WorldGen.GetItemDrop_Chests(style, secondType)`
/// (`WorldGen.cs:41989-42275`).
fn chest_drop_item(style: i32, second: bool) -> u16 {
    if second {
        return match style {
            1 => 3885,
            2 => 3939,
            3 => 3965,
            4 => 3988,
            5 => 4153,
            6 => 4174,
            7 => 4195,
            8 => 4216,
            9 => 4265,
            10 => 4267,
            11 => 4574,
            12 | 13 => 4712,
            14 => 5156,
            15 => 5177,
            16 => 5198,
            17 => 5556,
            18 => 5609,
            19 => 5697,
            20 => 5720,
            21 => 5745,
            22 => 5763,
            23 => 5784,
            24 => 5805,
            25 => 5826,
            26 => 5846,
            27 => 5865,
            28 => 5886,
            29 => 5905,
            30 => 5939,
            31 => 5962,
            32 => 5982,
            33 => 6005,
            34 => 6028,
            35 => 6051,
            36 => 6074,
            37 => 6118,
            _ => 3884,
        };
    }
    match style {
        0 => 48,
        1 | 2 => 306,
        3 | 4 => 328,
        5 => 343,
        6 => 348,
        7 => 625,
        8 => 626,
        9 => 627,
        10 => 680,
        11 => 681,
        12 => 831,
        13 => 838,
        14 => 914,
        15 => 952,
        16 => 1142,
        17 => 1298,
        18 | 23 => 1528,
        19 | 24 => 1529,
        20 | 25 => 1530,
        21 | 26 => 1531,
        22 | 27 => 1532,
        28 => 2230,
        29 => 2249,
        30 => 2250,
        31 => 2526,
        32 => 2544,
        33 => 2559,
        34 => 2574,
        35 | 36 => 2612,
        37 | 38 => 2613,
        39 | 40 => 2614,
        41 => 2615,
        42 => 2616,
        43 => 2617,
        44 => 2618,
        45 => 2619,
        46 => 2620,
        47 => 2748,
        48 => 2814,
        49 => 3180,
        50 => 3125,
        51 => 3181,
        _ => 48,
    }
}

/// `WorldGen.GetItemDrop_Dressers(style)` (`WorldGen.cs:50376-50559`).
fn dresser_drop_item(style: i32) -> u16 {
    if (1..=3).contains(&style) {
        return (646 + style) as u16;
    }
    if style == 4 {
        return 918;
    }
    if (5..=15).contains(&style) {
        return (2386 + style - 5) as u16;
    }
    match style {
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

/// `WorldGen.GetCampfireItemDrop(style)` (`WorldGen.cs:50560-50596`).
fn campfire_drop_item(style: i32) -> u16 {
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

/// `WorldGen.AttemptFossilShattering` (`WorldGen.cs:64112-64143`): the
/// desert fossil 404's 3×3 shatter — each neighbour fossil dies on a
/// `genRand.Next(maxValue) == 0` roll (15, or 4 when unsupported; the
/// above-centre cell only on a real break, `&& !fail` at `:64128`). The kills
/// are `noItem: true`. ED-05 wires it into `break_tile_inner`; the fail tick
/// (`KillTile(fail: true)`, `:64337`) passes `fail: true`.
/// The C# `fossilBreak` static guard becomes a thread-local so the nested
/// `KillTile` cannot re-enter.
pub(crate) fn attempt_fossil_shattering(
    app: &mut App,
    x: i32,
    y: i32,
    old: &tr_core::tile::Tile,
    fail: bool,
    use_global: bool,
) {
    // `WorldGen.cs:64114` — `if (tileCache.type != 404 || Main.netMode == 1 ||
    // fossilBreak) return;`: a client leaves the shatter to the server.
    if old.kind != 404 || app.is_client() || FOSSIL_BREAK.with(|f| f.get()) {
        return;
    }
    FOSSIL_BREAK.with(|f| f.set(true));
    for k in x - 1..=x + 1 {
        for l in y - 1..=y + 1 {
            let mut max_value = 15;
            if !solid_tile_probe(&app.world, k, l + 1) {
                max_value = 4;
            } else if k == x && l == y - 1 && !fail {
                max_value = 4;
            }
            let is_fossil = app
                .world
                .tile(k, l)
                .is_some_and(|t| t.active() && t.kind == 404);
            // C# short-circuits the `genRand.Next(maxValue)` draw behind the
            // fossil test, and `WorldGen.genRand` is `Main.rand` (the active
            // `UpdatePlayers` stream of the break, `Main.cs:17754`) — NOT the
            // variant-reset `frame_rng` (ED-15).
            if (k != x || l != y) && is_fossil {
                let roll = if use_global {
                    app.rngs.global().next_max(max_value)
                } else {
                    app.rngs
                        .stream(crate::app::RngKey::UpdatePlayers)
                        .next_max(max_value)
                };
                if roll == 0 {
                    // `KillTile(k, l, fail: false, effectOnly: false,
                    // noItem: true)` — the cascade runs, the drops suppress.
                    // The sound/dust the kill plays ride the break_tile seam
                    // minus the loot (the noItem flag).
                    super::break_tile_no_item(app, k, l);
                }
            }
        }
    }
    FOSSIL_BREAK.with(|f| f.set(false));
}

/// The net-reader form of `AttemptFossilShattering` (`WorldGen.cs:63484-63515`):
/// the same `fossilBreak` guard and 3×3 `Next(maxValue)` chain as
/// [`attempt_fossil_shattering`], but the 17 reader runs outside every
/// `SwapRandom` (so the roll rides the bare global stream) and the nested
/// `KillTile(noItem: true)` is the replicated break (`replicated_break`,
/// `netMode != 1` drops). Returns the shattered cells so the host reader sends
/// `SendData(17, -1, -1, null, 0, k, l)` for each (`WorldGen.cs:63507`).
pub(crate) fn attempt_fossil_shattering_net(
    app: &mut App,
    x: i32,
    y: i32,
    old: &tr_core::tile::Tile,
) -> Vec<(i32, i32)> {
    let mut shattered = Vec::new();
    if old.kind != 404 || app.is_client() || FOSSIL_BREAK.with(|f| f.get()) {
        return shattered;
    }
    FOSSIL_BREAK.with(|f| f.set(true));
    for k in x - 1..=x + 1 {
        for l in y - 1..=y + 1 {
            let mut max_value = 15;
            if !solid_tile_probe(&app.world, k, l + 1) {
                max_value = 4;
            } else if k == x && l == y - 1 {
                max_value = 4;
            }
            let is_fossil = app
                .world
                .tile(k, l)
                .is_some_and(|t| t.active() && t.kind == 404);
            if (k != x || l != y) && is_fossil {
                if app.rngs.global().next_max(max_value) == 0 {
                    super::replicated_break(app, None, k, l, true, true);
                    shattered.push((k, l));
                }
            }
        }
    }
    FOSSIL_BREAK.with(|f| f.set(false));
    shattered
}

thread_local! {
    /// `WorldGen.fossilBreak` (`WorldGen.cs:63486-63514`): the re-entrancy
    /// guard around the nested fossil `KillTile` calls (ED-05).
    static FOSSIL_BREAK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `WorldGen.SolidTile(k, l + 1)` (`WorldGen.cs:70111-70131`) — the
/// fossil-shatter support probe. The core's `solid_tile` is pub(crate);
/// the predicate is re-derived here (the `bug_net.rs:981` precedent).
fn solid_tile_probe(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && td::TILE_SOLID.has(t.kind)
            && !td::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    })
}

/// One `KillTile_PlaySounds` call through the faithful per-case dispatcher
/// (W4-d79, the `break_tile` seam): the audio facade's `GetRandomPitch`
/// `NextFloat` and the case draws ride the active `UpdatePlayers` stream
/// instead of the pinned `kill_cue`/`play_at` pair (ED-14). Used by every
/// `ReplaceTile` kill-effect surface (`:39880` fail tick, `:62575` success,
/// the natural-extras `:62655` kills) — the C# all call the same table.
fn play_kill_sounds(app: &mut App, kind: u16, frame_x: i16, fail: bool, px: f32, py: f32) {
    // `KillTile_PlaySounds` (`WorldGen.cs:67064-67212`): the 147/224 arm rolls
    // `genRand.Next(2)` on `Main.rand` (the active `UpdatePlayers` stream)
    // BEFORE any `PlaySound` picker draws — use the C#-faithful RNG entry.
    let sounds = edit::kill_tile_sound_with_rng(
        kind,
        frame_x,
        fail,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    for cue in [sounds.primary, sounds.extra, sounds.shatter]
        .into_iter()
        .flatten()
    {
        app.audio.play_kill_cue(
            cue,
            px,
            py,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
    }
}

/// `GetPickaxeDamage`'s `hitTile.UpdatePosition` calls (`Player.cs:54703`,
/// `:54717`, `:54723`): the mannequin 128/269 right-half redirect and the
/// weapon-rack 334 vertical `frameY` 0/36 redirects move the buffer slot.
/// The rack's horizontal `frameX / 18 % 3` shift (`:54730-54733`) has NO
/// `UpdatePosition` call and lands AFTER the vertical updates, so only the
/// y-change moves the book and the x stays the original cell (c2759).
/// `None` = neither a 128/269 redirect nor a 334 frameY update fires.
fn hit_tile_redirect_target(
    world: &World,
    tx: i32,
    ty: i32,
    tile: tr_core::tile::Tile,
) -> Option<(i32, i32)> {
    let fx = i32::from(tile.frame_x);
    let fy = i32::from(tile.frame_y);
    if tile.kind == 128 || tile.kind == 269 {
        // `:54703` — `if (frameX == 18 || frameX == 54) { x--; UpdatePosition(x, y); }`.
        if fx == 18 || fx == 54 {
            return Some((tx - 1, ty));
        }
        return None;
    }
    if tile.kind == 334 {
        let mut y = ty;
        let mut cur_fy = fy;
        let mut updated = false;
        // `:54713-54717` — `if (frameY == 0) { y++; tileTarget = Tile[x, y]; UpdatePosition(x, y); }`.
        if cur_fy == 0 {
            y += 1;
            updated = true;
            if let Some(t) = world.tile(tx, y) {
                cur_fy = i32::from(t.frame_y);
            }
        }
        // `:54719-54723` — the re-read tile's `frameY == 36` moves back up
        // (`y--`, `UpdatePosition(x, y)`). Both UpdatePosition calls fire in
        // C# even when the second lands back on the original cell, so the
        // slot is still rewritten to `(tx, ty)` (c24878).
        if cur_fy == 36 {
            y -= 1;
            updated = true;
        }
        if updated {
            return Some((tx, y));
        }
    }
    None
}

/// `Player.PlaceThing_TryReplacingTiles` (`Player.cs:39841-39913`).
/// `can_use` is the wand-usability chain's result (the port's placement
/// route has no wand items yet — the caller passes true, the
/// `CheckWandUsability`/`CheckFlexibleWand` arms' default). The caller
/// gates `controlUseItem && itemAnimation > 0 && ItemTimeIsZero` (the
/// place arm's `inside_swing`).
pub(super) fn try_replacing_tiles(app: &mut App, tx: i32, ty: i32, can_use: bool) -> SwapOutcome {
    let held = app.inventory[app.selected];
    let Some(target) = registry::place_tile(held.kind) else {
        return SwapOutcome::Proceed;
    };
    let mut style = registry::place_style(held.kind);
    // `:39919-39926` — the biome-torch/campfire style conversion (the
    // place_tile route's `biome_torch_place_style` precedent; the campfire
    // twin is `BiomeCampfirePlaceStyle`, `:40745-40798`).
    if let Some(p) = app.player.as_ref() {
        if p.using_biome_torches() {
            if target == 4 && style == 0 {
                style = super::biome_torch_place_style(p, &app.world);
            } else if target == 215 && style == 0 {
                style = biome_campfire_place_style(p, &app.world);
            }
        }
    }
    let valid = valid_tile_for_replacement(app, target, style, tx, ty);
    // `:39848` — the action gate: controlUseItem && canUse && active &&
    // itemAnimation > 0 && ItemTimeIsZero && valid. The caller gates the
    // button/animation/time (the place arm's `inside_swing`); the active
    // check reads here.
    let active = app.world.tile(tx, ty).is_some_and(|t| t.active());
    if !can_use || !active || !valid {
        return SwapOutcome::Proceed;
    }
    // `:39850-39854` — the best pickaxe.
    let Some((pick_slot, pick_power)) = best_pickaxe(app) else {
        return SwapOutcome::Blocked;
    };
    let Some(tile) = app.world.tile(tx, ty).copied() else {
        return SwapOutcome::Blocked;
    };
    // `:39857-39862` — the hitReplace book + the damage (the getGoodWorld
    // double). The mannequin/rack redirects ride the same seam as the
    // mining book (`pick_tile_hit`'s convention).
    let buffer = app.hit_replace.hit_object(tx, ty, tr_core::hit_tile::TILE);
    let w = pick_world(app);
    let mut damage = tr_core::tool::pickaxe_damage(
        tx,
        ty,
        pick_power,
        tile.kind,
        i32::from(tile.frame_x),
        i32::from(tile.frame_y),
        &w,
        |x, y| app.world.tile(x, y).copied(),
    );
    // `GetPickaxeDamage`'s `hitTile.UpdatePosition` calls (`Player.cs:54703`,
    // `:54717`, `:54723`): the C# QUIRK still moves `this.hitTile` even when
    // the block-swap passes a `hitReplace` buffer index (`:40251-40252`) —
    // the redirect lands in the MINING book, bug-for-bug. Only the mannequin
    // 128/269 right-half redirect and the weapon-rack 334 vertical frameY
    // 0/36 redirects update the book; the rack's horizontal
    // `frameX / 18 % 3` shift (`:54730-54733`) does not (c2759).
    if let Some((ux, uy)) = hit_tile_redirect_target(&app.world, tx, ty, tile) {
        app.hit_tile.update_position(buffer, ux, uy);
    }
    if w.get_good {
        damage *= 2;
    }
    if damage == 0 {
        return SwapOutcome::Blocked;
    }
    // `:39867-39870` — the second IsTileReplaceable gate.
    if !edit::is_tile_replaceable(&app.world, tx, ty) {
        return SwapOutcome::Blocked;
    }
    // `:39873-39889` — the accumulating hit: below 100 the fail tick plays
    // (dust + sound), the consumable refund (`stack++` — the C# refunds
    // the ALREADY-consumed item; the port consumes at the placement tail,
    // so the refund is a no-op here, recorded), the item-time re-arm.
    let total = app.hit_replace.add_damage(buffer, damage, true);
    if total < 100 {
        // `:39875-39879` — the fail dust is the recorded visual skip
        // (the module header); the sound plays (ED-14 faithful path).
        play_kill_sounds(app, tile.kind, tile.frame_x, true, tx as f32 * 16.0, ty as f32 * 16.0);
        // `:39886-39887` — `ApplyItemTime(bestPickaxe, pickSpeed)` +
        // `SetItemAnimation(bestPickaxe.useTime, pickSpeed)` — the SAME
        // scaled useTime for both (the C# passes `bestPickaxe.useTime` to
        // the animation too, NOT useAnimation).
        let pick_speed = app.player.as_ref().map_or(1.0, |p| p.pick_speed());
        let use_time = super::held_use_time_ticks(pick_slot);
        let mut val = (use_time as f32 * pick_speed) as i32;
        if use_time > 0 {
            val = val.max(1);
        }
        let secs = val as f32 * ONE_TICK_SECS;
        return SwapOutcome::Timed(secs, secs);
    }
    // `:39890` — `ClearMiningCacheAt(x, y, 1)` clears BOTH books
    // (`:53846-53850`: hitReplace first, then hitTile). The closures read
    // the DISJOINT `world` field (the `flatten_torch_supports` precedent).
    let world = &app.world;
    let active = |x: i32, y: i32| world.tile(x, y).is_some_and(|t| t.active());
    let wall_at = |x: i32, y: i32| world.tile(x, y).map_or(0, |t| t.wall);
    app.hit_replace
        .try_clearing_and_pruning(tx, ty, tr_core::hit_tile::TILE, active, wall_at);
    app.hit_tile
        .try_clearing_and_pruning(tx, ty, tr_core::hit_tile::TILE, active, wall_at);
    // `:39892` — the pre-replacement snapshot (the SAME cache the
    // autoPaint/autoActuate pass reads, `:39909`). C# gates the 11×11
    // allocation on `autoPaint || autoActuator` (`PlaceThing_Tiles_GetAutoAccessoryCache`,
    // `Player.cs:40860-40862`); when both are off pass the default cache
    // (c24880; the `PlaceThing_Tiles_PlaceIt` caller gates the same way).
    let cache = app
        .player
        .as_ref()
        .filter(|p| p.auto_paint || p.auto_actuator)
        .map(|_| auto_accessory_cache(&app.world, tx, ty))
        .unwrap_or_else(|| [[super::auto_actuator::CacheCell::default(); 11]; 11]);
    // `:39903` — `WorldGen.ReplaceTile`: the gates re-run inside, then the
    // kill-effects (dust → sound → drops → fossil shatter) and the write.
    // The port splits the write out (`replace_tile_write`) so the effects
    // keep the C# order with the app's pools.
    if !edit::would_tile_replacement_work(&app.world, target, tx, ty)
        || !edit::is_tile_replaceable(&app.world, tx, ty)
    {
        return SwapOutcome::Proceed;
    }
    let (ax, ay) = edit::move_replace_anchor(&app.world, tx, ty);
    let Some(old) = app.world.tile(tx, ty).copied() else {
        return SwapOutcome::Proceed;
    };
    // `:63179-63183` — `KillTile_GetTileDustAmount(fail: false)` + the
    // `KillTile_MakeTileDust` burst at the moved anchor, before the sounds
    // and the drops. The player tick's `Main.rand` is the `UpdatePlayers`
    // stream (same as `play_kill_sounds` below) and `genRand` IS that
    // `Main.rand` (`WorldGen.cs:4349`, A05-0001).
    {
        let dctx = app.spawn_ctx();
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        crate::world_dust_tile::tile_break_burst(
            rng,
            app.disco,
            &mut app.dust,
            &dctx,
            &app.world,
            ax,
            ay,
            &old,
            false,
        );
    }
    // `:63184` — the sounds (ED-14: the faithful per-case path).
    play_kill_sounds(app, old.kind, old.frame_x, false, ax as f32 * 16.0, ay as f32 * 16.0);
    // `:62576` — the drops (`includeLargeObjectDrops: true`): the OLD
    // cell's item at the anchor. The port's `cell_drops` + the
    // large-object arms; the RNG arms roll on the real UpdatePlayers
    // stream (the C# order).
    let hit = HitCell {
        x: ax,
        y: ay,
        kind: old.kind,
        frame_x: old.frame_x,
        frame_y: old.frame_y,
    };
    let ctx = drop_ctx(app);
    let mut drops: Vec<(u16, u32, i32, i32)> = Vec::new();
    match old.kind {
        21 | 467 => drops.push((
            chest_drop_item(i32::from(old.frame_x) / 36, old.kind == 467),
            1,
            ax,
            ay,
        )),
        88 => drops.push((dresser_drop_item(i32::from(old.frame_x) / 54), 1, ax, ay)),
        215 => drops.push((campfire_drop_item(i32::from(old.frame_x) / 54), 1, ax, ay)),
        _ => {}
    }
    // ED-16 — `KillTile_GetItemDrops` reads `GetPlayerForTile(x, y)
    // .staffOfRegrowthBonus` for the herb/plant bonus stacks
    // (`WorldGen.cs:65686-65695`, reached from `:62576`); resolve it the
    // same way the hit-cell break does instead of hard-coding `false`.
    let staff_bonus = super::staff_of_regrowth(app.inventory[app.selected].kind);
    {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        drops.extend(cell_drops(&hit, staff_bonus, rng, &ctx));
    }
    // `:62576` — the drops (`includeLargeObjectDrops: true`): the target
    // cell's drop tables + item rolls run on every peer, but on a net client
    // C# `Item.NewItem` targets the dummy slot 400 (`Item.cs:41912`) which is
    // never updated or drawn: the RNG draws run into a discarded sink, no
    // local drop is added to `app.items` (the hosting peer spawns and syncs
    // them; c24881).
    let is_client = app.is_client();
    let mut client_drop_sink: Vec<crate::item::ItemDrop> = Vec::new();
    for (id, count, dx, dy) in drops {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let items = if is_client {
            &mut client_drop_sink
        } else {
            &mut app.items
        };
        super::spawn_item_drop(items, rng, id, count, dx, dy);
    }
    // `:62577` — the fossil shatter (`WorldGen.ReplaceTile` calls it with
    // `fail: false`).
    attempt_fossil_shattering(app, ax, ay, &old, false, false);
    // The rigged-chest trip (`WorldGen.cs:62586-62590`) — the
    // DoActualReplacement HEAD, AFTER the kill-effects and BEFORE the
    // write; the C# trips on the OLD tile at the anchor and only when
    // `Main.netMode != 1` (`if (WorldGen.IsChestRigged(...) && Main.netMode
    // != 1)`): a client skips the local trip + the hit-switch send entirely
    // (the server trips it from the 17 replacement it receives).
    if !app.is_client()
        && td::SET_BASIC_CHEST.has(target)
        && crate::app::netglue::is_rigged(&app.world, ax, ay)
    {
        app.wiring.hit_switch(&mut app.world, ax, ay);
        for (px, py) in app.wiring.take_switch_clicks() {
            app.audio.play_switch_click(
                px as f32,
                py as f32,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        app.send_hit_switch(ax, ay);
    }
    // `:62578` — the write itself. `Chest.CanDestroyChest` reads the live
    // `_chestsByCoords`; `World::stocked_chests` is the per-tick occupied-anchor
    // snapshot of that store, so clone only the small anchor set instead of
    // every chest + its slots.
    let stocked = app.world.stocked_chests.clone();
    let holds = |x: i32, y: i32| stocked.contains(&(x, y));
    // c2760 — pre-write frame snapshot for the natural-extras cells
    // `(ax, ay±1)` (`WorldGen.cs:63263-63270` kills the live tiles). The
    // `TileKill` records carry no frames, so capture them here for the
    // sounds / `HitCell` / drops below.
    let extras_frames: [(i32, i32, i16, i16); 2] = [ay - 1, ay + 1].map(|ey| {
        let t = app.world.tile(ax, ey);
        (
            ax,
            ey,
            t.map_or(0, |t| t.frame_x),
            t.map_or(0, |t| t.frame_y),
        )
    });
    let Some(replaced) = edit::replace_tile_write(
        &mut app.world,
        tx,
        ty,
        target,
        style,
        holds,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    ) else {
        return SwapOutcome::Proceed;
    };
    // The natural-extras kills (`ReplaceTile_EliminateNaturalExtras`'
    // plain `KillTile(x, y±1)`, `WorldGen.cs:63263-63270`) are FULL kills:
    // their own sounds + drops + cascade run through the shared break seam
    // (the `break_tile` path — `KillTile_PlaySounds`, `KillTile_DropItems`).
    // The kill already landed in the core write; the seam's own `kill_tile`
    // finds the cell dead and the effects below run off the recorded
    // `TileKill`.
    for (kx, ky, kill) in &replaced.extras_kills {
        // c2760 — the C# `KillTile(x, y±1)` runs on the LIVE tile, so its
        // sounds and `KillTile_DropItems` read the PRE-kill frameX/frameY
        // (`cell_drops` reads `frame_x`: kind 3 frameX 144 → Mushroom 5,
        // kind 227 frameX/34 → the dye). `TileKill` records only the kind;
        // the frames come from the snapshot taken ahead of the write.
        let (frame_x, frame_y) = extras_frames
            .iter()
            .find(|&&(ex, ey, _, _)| ex == *kx && ey == *ky)
            .map_or((0, 0), |&(_, _, fx, fy)| (fx, fy));
        play_kill_sounds(app, kill.kind, frame_x, false, *kx as f32 * 16.0, *ky as f32 * 16.0);
        // `WorldGen.cs:64489` — a net client's `KillTile(x, y±1)` skips
        // `KillTile_DropBait` + `KillTile_DropItems` and sends no `17`: the
        // cue table above is the whole client effect (no local ghost drops,
        // no extra kind-0 edit); the host spawns the loot and the 17/21
        // `ReplaceTile` replay kills the extras on the clients (c24881/c24886).
        if is_client {
            continue;
        }
        let hit = Some(HitCell {
            x: *kx,
            y: *ky,
            kind: kill.kind,
            frame_x,
            frame_y,
        });
        let ctx = drop_ctx(app);
        // c24883 — `KillTile_DropBait` runs BEFORE `KillTile_DropItems`
        // (`WorldGen.cs:63862-63863`, `:64489-64492`): the extras kills are
        // full `KillTile(x, y±1, noItem: false)` calls, so grass/pile kinds
        // roll and spawn their bait critters/items on the same `Main.rand`
        // stream (same gate as `break_tile_inner`).
        if !kill.survived && !kill.suppress_cell_drop {
            if let Some(hit) = &hit {
                super::kill_tile_drop_bait(app, hit, false);
            }
        }
        {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            crate::world_sim::items::spawn_prefixed_object_drops(
                &mut app.items,
                rng,
                &kill.object_drops,
            );
        }
        let (drops, _portals) = {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            break_drop_events_centred(kill, &app.world, hit, false, 0, rng, &ctx)
        };
        for (id, count, dx, dy) in drops {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            // c2534 — centred records (`Item.NewItem` rect centres) spawn through
            // the centre seam (`centre - SIZE/2` = the C# `WorldItem` top-left).
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                count,
                glam::Vec2::new(dx, dy),
            );
        }
        // F355 follow-up (c2715): drain the remix/getGood pot spawns the
        // extras kill's `break_drop_events` queued, after the item spawns
        // (the editing-pass break paths' order).
        super::drain_pot_spawns(app, &ctx);
    }
    // The `SquareTileFrame` tail's Check*/torch kills (`WorldGen.cs:63256`):
    // `replace_tile_write` returns the full 3x3 `TileFrame` records; resolve
    // them on the host after the extras kills (the client's loot arrives via
    // the 21 messages, like the extras above).
    if !is_client && !replaced.tail_kills.is_empty() {
        super::resolve_placement_edit_kills(
            app,
            replaced
                .tail_kills
                .into_iter()
                .map(|(_, _, kill)| kill)
                .collect(),
        );
    }
    // `:40299-40304` — canUse = false, the net 17/21: the C#
    // `NetMessage.SendData(17, -1, -1, null, 21, tileTargetX, tileTargetY,
    // type, style)` (`Player.cs:40300`) relays the `ReplaceTile` edit rather
    // than a single-cell place — the 17 reader's kind-21 arm re-runs
    // `WorldGen.ReplaceTile` on the host and the other clients
    // (`MessageBuffer.cs:1315-1316`, `:1337`; `net_apply`'s
    // `host_tile_edit`/`client_tile_edit` → `replace_tile_apply`, which
    // covers the 2x2/3x2 chest/dresser/campfire export through the 17/21
    // replay). `tile` carries the target (`value`) and the `17` body's trailing
    // byte is the computed placement `style` (`Player.cs:40300` sends
    // `type, style`; `MessageBuffer.cs:1177` reads `num192` and `:1316` passes
    // it to `WorldGen.ReplaceTile`). The host relays the `17` kind-21 edit so
    // the peers re-run `ReplaceTile` over the whole area.
    // `:40301-40304` — the item-time + animation re-arm:
    // `SetItemTime((int)(bestPickaxe.useTime * pickSpeed) + (int)(HeldItem
    // .useTime * tileSpeed))` + `SetItemAnimation(bestPickaxe.useTime,
    // pickSpeed)`.
    app.request_replace_tile(tx, ty, target, style);
    let pick_speed = app.player.as_ref().map_or(1.0, |p| p.pick_speed());
    let tile_speed = app.player.as_ref().map_or(1.0, |p| p.tile_speed_multiplier());
    // `:40301` — the prefix-scaled instance `useTime`: `bestPickaxe.useTime`
    // and `HeldItem.useTime` (`prefix::prefixed_stats` scales `spd`).
    let pick_use_time = super::held_use_time_ticks(pick_slot);
    let pick_time = (pick_use_time as f32 * pick_speed) as i32;
    let held_time = (super::held_use_time_ticks(held) as f32 * tile_speed) as i32;
    let item_secs = (pick_time + held_time) as f32 * ONE_TICK_SECS;
    let mut anim = (pick_use_time as f32 * pick_speed) as i32;
    if pick_use_time > 0 {
        anim = anim.max(1);
    }
    let swing_secs = anim as f32 * ONE_TICK_SECS;
    // `:40305` — the autoPaint/autoActuate pass on the swapped cell.
    auto_actuate_after_place(app, tx, ty, target, &cache);
    // c24895 — the C# item consumption (`ItemCheck`, `Player.cs:43675-43737`),
    // folded onto the placement tail like the other arms: a tile wand
    // (`tileWand > 0`, e.g. the Living Wood Wand 832 → Wood 9) pays one
    // matching material from the 58-slot pack (`:43675-43689`; `dontConsumeWand`
    // only guards the fail tick, which never reaches this tail); the held
    // stack itself drains ONLY when `item.consumable` (`:43691-43736`; none of
    // the placeable items has a `ForceConsumption` row). A tile wand is not
    // consumable, so the wand is never destroyed and one material is spent.
    if let Some(def) = registry::get(held.kind) {
        if def.tile_wand > 0 {
            let wand = def.tile_wand as u16;
            if let Some(slot) = app
                .inventory
                .iter_mut()
                .find(|s| s.count > 0 && s.kind == wand)
            {
                slot.count -= 1;
                if slot.count == 0 {
                    // `:43683-43686` — `inventory[num18] = new Item()`.
                    *slot = crate::item::EMPTY_SLOT;
                }
            }
        }
        if def.consumable {
            let slot = &mut app.inventory[app.selected];
            slot.count = slot.count.saturating_sub(1);
            if slot.count == 0 {
                // `:43732-43735` — the emptied stack (the port's TurnToAir fold).
                *slot = crate::item::EMPTY_SLOT;
            }
        }
    }
    app.world_key = None;
    SwapOutcome::Timed(swing_secs, item_secs)
}

/// `Player.BiomeCampfirePlaceStyle` (`Player.cs:40745-40798`): the biome
/// campfire style for a plain campfire with the Torch God's favour. The arm
/// order is the C# verbatim — the shimmer arm (style 15, `:40749-40752`)
/// comes FIRST, then glowshroom (`:40753-40756`), temple (`:40757-40760`),
/// dungeon (`:40761-40764`), underworld (`:40765-40768`), hallow
/// (`:40769-40772`), corrupt (`:40773-40776`), crimson (`:40777-40780`),
/// snow (`:40781-40784`), jungle (`:40785-40788`), the desert arm carrying
/// both the surface half and `ZoneUndergroundDesert` (`:40789-40792`), and
/// the remix desert (`:40793-40796`); the `Zones` snapshot has both desert
/// flags, and the `biome_torch_place_style` sibling is the precedent.
fn biome_campfire_place_style(p: &crate::player::Player, world: &World) -> i32 {
    let z = p.zones;
    // `:40749-40752` — the shimmer arm FIRST (the Shimmer campfire, style 15).
    if z.shimmer {
        return 15;
    }
    if z.glowshroom {
        return 14;
    }
    if z.temple {
        return 13;
    }
    if z.dungeon {
        return 7;
    }
    let underworld_px = (world.height - 200) as f32 * 16.0;
    if p.y > underworld_px {
        return 2;
    }
    if z.hallow {
        return 12;
    }
    if z.corrupt {
        return 10;
    }
    if z.crimson {
        return 11;
    }
    if z.snow {
        return 3;
    }
    if z.jungle {
        return 13;
    }
    // `:40789-40796` — `(ZoneDesert && position.Y < worldSurface * 16.0) ||
    // ZoneUndergroundDesert`, then the remix desert arm.
    if (z.desert && (p.y as f64) < world.world_surface * 16.0) || z.underground_desert {
        return 8;
    }
    if z.desert && world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        return 8;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::FLAG_ACTIVE;

    /// A player holding a Dirt Block stack (item 2 → tile 0) with the
    /// Iron Pickaxe (item 1, pick 40) in slot 5; a stone block at (10, 19).
    fn swapper_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let p = crate::player::Player::spawn(&app.world);
        app.player = Some(p);
        app.inventory[app.selected] = slot(2, 10); // Dirt Block
        app.inventory[5] = slot(1, 1); // Iron Pickaxe (pick 40)
        let i = app.world.index(10, 19);
        app.world.tiles[i] = tr_core::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app
    }

    /// The swap lands: the stone becomes dirt, the old stone drops, the
    /// held dirt burns, the tick is consumed (`Player.cs:40297-40305`).
    #[test]
    fn the_swap_replaces_the_kind_drops_the_old_and_burns_the_held() {
        let mut app = swapper_app();
        // The iron pick's 40 damage needs 3 hits to reach 100.
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Timed(_, _)
        ));
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Timed(_, _)
        ));
        let out = try_replacing_tiles(&mut app, 10, 19, true);
        assert!(matches!(out, SwapOutcome::Timed(_, _)), "the third hit lands");
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 0, "dirt replaced stone");
        assert_eq!(app.inventory[app.selected].count, 9, "the dirt burned");
        assert!(
            app.items.iter().any(|d| d.kind == 3),
            "the old stone dropped"
        );
    }

    /// The accumulating hit: below 100 the fail tick re-arms the pick's
    /// cadence and the tile stays (`Player.cs:40267-40282`).
    #[test]
    fn the_below_100_hit_keeps_the_tile_and_rearms() {
        let mut app = swapper_app();
        let out = try_replacing_tiles(&mut app, 10, 19, true);
        let SwapOutcome::Timed(swing_secs, item_secs) = out else {
            panic!("the below-100 hit returns Timed (Player.cs:40282)");
        };
        // c2762 — `Player.cs:40280-40281` (1.4.6.2):
        // `ApplyItemTime(bestPickaxe, pickSpeed)` (`:4409-4418`:
        // `val = (int)(useTime * multiplier)`, `Math.Max(val, 1)` when
        // useTime > 0) and `SetItemAnimation(bestPickaxe.useTime,
        // pickSpeed)` (`:4441-4449`: the same `val`). The Iron Pickaxe 1 has
        // useTime 13 and the fixture's pickSpeed is 1.0 -> 13 ticks in BOTH
        // timers (`SwapOutcome::Timed(swing_secs, item_secs)`).
        let expected = 13.0 * ONE_TICK_SECS;
        assert_eq!(
            swing_secs, expected,
            "SetItemAnimation(13, 1.0) = 13 ticks (Player.cs:40281)"
        );
        assert_eq!(
            item_secs, expected,
            "ApplyItemTime(13, 1.0) = 13 ticks (Player.cs:40280)"
        );
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 1, "still stone");
        assert_eq!(app.inventory[app.selected].count, 10, "nothing burned");
        assert!(app.items.is_empty(), "no drop on the fail tick");
    }

    /// c2758 — `PlaceThing_CheckPlatformSolidityForBlockSwap` tests the
    /// truncated int `Entity.Hitbox` (`Entity.cs:171-176`:
    /// `new Rectangle((int)position.X, (int)position.Y, width, height)`),
    /// not the fractional player position (`Player.cs:40446-40447`):
    /// `x = 140.5` truncates to 140, whose 20-wide hitbox ends at 160 —
    /// touching, not crossing, the cell's left edge (`Rectangle.Intersects`
    /// is strict `<`), so the swap is allowed.
    #[test]
    fn c2758_platform_solidity_check_truncates_the_player_hitbox() {
        let mut app = swapper_app();
        {
            let p = app.player.as_mut().unwrap();
            p.width = 20.0;
            p.height = 42.0;
            p.y = 19.0 * 16.0;
            p.x = 140.5;
        }
        assert!(
            platform_solidity_ok(&app, 1, 19, 10, 19),
            "hitbox [140, 160) touches the cell [160, 176) without crossing"
        );
        app.player.as_mut().unwrap().x = 141.0;
        assert!(
            !platform_solidity_ok(&app, 1, 19, 10, 19),
            "hitbox [141, 161) crosses into the cell"
        );
    }

    /// c2759 — the weapon-rack 334 horizontal `frameX / 18 % 3` shift
    /// (`Player.cs:54730-54733`) does NOT call `hitTile.UpdatePosition`;
    /// only the mannequin 128/269 right-half redirect (`:54703`) and the
    /// rack's vertical `frameY` 0 (`:54717`) / 36 (`:54723`) rows move the
    /// mining book's buffer slot.
    #[test]
    fn c2759_hit_tile_update_is_vertical_only_for_weapon_racks() {
        let mut app = swapper_app();
        let rack = |frame_x: i16, frame_y: i16| tr_core::tile::Tile {
            kind: 334,
            frame_x,
            frame_y,
            ..Default::default()
        };
        // Horizontal rack cells: `frameX / 18 % 3` shifts x in the damage
        // model, but the C# makes no UpdatePosition call.
        assert_eq!(hit_tile_redirect_target(&app.world, 10, 19, rack(18, 18)), None);
        assert_eq!(hit_tile_redirect_target(&app.world, 10, 19, rack(36, 18)), None);
        // frameY 0: `y++`, then UpdatePosition(tx, ty + 1) — x stays put.
        let below = app.world.index(10, 20);
        app.world.tiles[below] = tr_core::tile::Tile {
            kind: 334,
            frame_y: 18,
            ..Default::default()
        };
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, rack(18, 0)),
            Some((10, 20))
        );
        // frameY 0 then the re-read tile's frameY 36: `y--` lands back on
        // the original cell, and C# still calls `UpdatePosition(x, y)` a
        // second time at `:54723` — the slot is rewritten to (tx, ty)
        // (c24878).
        app.world.tiles[below].frame_y = 36;
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, rack(0, 0)),
            Some((10, 19))
        );
        // frameY 36: `y--`, then UpdatePosition(tx, ty - 1).
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, rack(18, 36)),
            Some((10, 18))
        );
        // Mannequin 128/269 right-half cells redirect left and DO update.
        let mannequin = |kind: u16, frame_x: i16| tr_core::tile::Tile {
            kind,
            frame_x,
            ..Default::default()
        };
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, mannequin(128, 18)),
            Some((9, 19))
        );
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, mannequin(269, 54)),
            Some((9, 19))
        );
        assert_eq!(
            hit_tile_redirect_target(&app.world, 10, 19, mannequin(128, 0)),
            None
        );
    }

    /// No pickaxe in the inventory → the swap refuses outright
    /// (`GetBestPickaxe() == null`, `:40244-40248`).
    #[test]
    fn the_no_pickaxe_refusal() {
        let mut app = swapper_app();
        app.inventory[5] = crate::item::EMPTY_SLOT;
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Blocked
        ));
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 1);
    }

    /// The same-kind refusal (`:40419-40422`): dirt over dirt never swaps.
    #[test]
    fn the_same_kind_refuses() {
        let mut app = swapper_app();
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 0;
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Proceed
        ));
    }

    /// The drop-equals-held refusal (`:40427-40434`): a Stone Block held
    /// over a gem sparkle 179 (which drops Stone 3,
    /// `WorldGen.cs:63999-64011`) — the swap would mint the item it
    /// consumes, so it refuses.
    #[test]
    fn the_drop_equals_held_refusal() {
        let mut app = swapper_app();
        app.inventory[app.selected] = slot(3, 10); // Stone Block
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 179;
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Proceed
        ));
    }

    /// The platform style swap (`:40352-40355`): a wood platform held over
    /// a stone platform swaps the style (frameY 0 → 18).
    #[test]
    fn the_platform_style_swap() {
        let mut app = swapper_app();
        // Item 631 = Rich Mahogany Platform (style 1)? Use the Boreal
        // platform 1387 (style 9). Simpler: the same item 94 (platform,
        // style 0) over a style-1 platform frame.
        app.inventory[app.selected] = slot(94, 10);
        let i = app.world.index(10, 19);
        app.world.tiles[i] = tr_core::tile::Tile {
            kind: 19,
            frame_y: 18,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        // `Main.tileFrameImportant[19] = true` (`Main.cs:7654`): the real
        // world's table marks platforms frame-important, so the square-frame
        // pass must NOT cosmetic-frame the cell (the C# platform arm,
        // `WorldGen.cs:85368-85471`, writes only frameX). The bare fixture
        // table is all-false.
        app.world.frame_important[19] = true;
        // The platform is not tileNoFail — three 40-damage hits land.
        let mut out = SwapOutcome::Proceed;
        for _ in 0..3 {
            out = try_replacing_tiles(&mut app, 10, 19, true);
        }
        assert!(matches!(out, SwapOutcome::Timed(_, _)));
        assert_eq!(app.world.tile(10, 19).unwrap().frame_y, 0, "style 0 wrote");
    }

    /// The rope item never replaces (`:40324-40326`).
    #[test]
    fn the_rope_item_refuses() {
        let mut app = swapper_app();
        app.inventory[app.selected] = slot(965, 10); // Rope
        assert!(matches!(
            try_replacing_tiles(&mut app, 10, 19, true),
            SwapOutcome::Proceed
        ));
    }

    /// c2760 — the natural-extras kill keeps the pre-kill frame: a grass
    /// tuft 3 above the swapped cell with `frame_x = 144` is the Mushroom
    /// variant (`WorldGen.cs:65622-65631`), so the kill drops Mushroom 5.
    /// The old hardcoded `frame_x: 0` fell into the seed roll instead.
    #[test]
    fn c2760_the_natural_extras_kill_keeps_the_pre_kill_frame() {
        let mut app = swapper_app();
        let j = app.world.index(10, 18);
        app.world.tiles[j] = tr_core::tile::Tile {
            kind: 3,
            frame_x: 144,
            ..Default::default()
        };
        app.world.tiles[j].flags |= FLAG_ACTIVE;
        for _ in 0..3 {
            let _ = try_replacing_tiles(&mut app, 10, 19, true);
        }
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 0, "dirt replaced stone");
        assert!(!app.world.tile_active(10, 18), "the natural extra was killed");
        assert!(
            app.items.iter().any(|d| d.kind == 5),
            "the frame_x 144 tuft drops the Mushroom 5 (C# KillTile on the live tile)"
        );
    }

    /// c2761 — the block swap rides `17` kind 21 (`Player.cs:40300`
    /// `NetMessage.SendData(17, -1, -1, null, 21, tileTargetX, tileTargetY,
    /// type, style)`): the port's `C2s::Edit` kind 21 encodes the `17` body
    /// with the target in `value` and the placement `style` in the trailing
    /// byte (`MessageBuffer.cs:1177` `num192`) and decodes as `TileEdit`
    /// kind 21, which the 17 reader applies via `WorldGen.ReplaceTile`
    /// with that style (`MessageBuffer.cs:1315-1316`).
    #[test]
    fn c2761_the_swap_edit_rides_17_kind_21_with_the_target() {
        use crate::net::{C2s, NetReader};
        let frame = C2s::Edit { x: 10, y: 19, kind: 21, tile: 3, style: 7 }.encode();
        assert_eq!(frame[2], crate::net::id::TILE_EDIT);
        assert_eq!(
            &frame[3..],
            &[21u8, 10, 0, 19, 0, 3, 0, 7][..],
            "17 body: kind 21, (short)x, (short)y, value = target 3, style 7"
        );
        match C2s::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
            C2s::TileEdit(t) => {
                assert_eq!((t.kind, t.x, t.y, t.value, t.style), (21, 10, 19, 3, 7));
            }
            other => panic!("expected 17, got {}", other.msg_id()),
        }
    }

    /// The autoActuator pass runs on the swapped cell (`:40305`): the
    /// fresh dirt takes the actuator bit.
    #[test]
    fn the_swap_feeds_the_auto_actuator_pass() {
        let mut app = swapper_app();
        app.player.as_mut().unwrap().auto_actuator = true;
        app.inventory[6] = slot(super::super::wiring::ACTUATOR_ITEM, 3);
        for _ in 0..3 {
            let _ = try_replacing_tiles(&mut app, 10, 19, true);
        }
        assert!(
            app.world.tile(10, 19).unwrap().actuator(),
            "the swapped dirt auto-actuated"
        );
        assert_eq!(app.inventory[6].count, 2);
    }

    /// c24895 — a tile wand (Living Wood Wand 832 → tile 191, `tileWand` 9)
    /// is NOT consumable: a successful swap spends one matching material
    /// (Wood 9) from the pack and keeps the wand (`Player.cs:43675-43689`
    /// vs `:43691-43737`).
    #[test]
    fn c24895_tile_wand_swap_spends_the_material_not_the_wand() {
        let mut app = swapper_app();
        app.inventory[app.selected] = slot(832, 1); // Living Wood Wand
        app.inventory[7] = slot(9, 2); // Wood (tileWand material)
        let mut out = SwapOutcome::Proceed;
        for _ in 0..3 {
            out = try_replacing_tiles(&mut app, 10, 19, true);
        }
        assert!(matches!(out, SwapOutcome::Timed(_, _)), "the swap lands");
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 191, "living wood placed");
        assert_eq!(app.inventory[app.selected].kind, 832, "the wand survives");
        assert_eq!(app.inventory[app.selected].count, 1, "the wand is not consumed");
        assert_eq!(app.inventory[7].count, 1, "one Wood was spent");
    }

    /// C0129 (REFUTED) — a block swap can never SUCCEED on a tree trunk,
    /// palm, gem tree, glowing-mushroom tree, mushroom tree or cactus cell,
    /// so the success drop switch (`block_swap.rs:944`) never sees those
    /// kinds and no items are lost. `PlaceThing_ValidTileForReplacement`
    /// gates on `WorldGen.WouldTileReplacementWork` (`Player.cs:40435-40438`
    /// → `WorldGen.cs:63343-63350`): for a source that is in none of the
    /// valid-solid / platform / torch / campfire / chest / dresser families
    /// all seven terms of the AND chain are true (returns false) for EVERY
    /// target. None of `5 | 71 | 72 | 80 | 323 | 583..=589 | 596 | 616 | 634`
    /// is in `Main.tileSolid` (`ReplaceTile_IsValidSolid`,
    /// `WorldGen.cs:63353-63364`), `TileID.Sets.Platforms`, `Torches`,
    /// `Campfires`, `BasicChest` or `BasicDresser` (generated tables,
    /// `tr-core/src/tiledata/sets.rs`). The Rust gate chain is identical
    /// (`tr-core/src/edit/replace.rs:89-138`; `block_swap.rs:236`), and the
    /// success path re-checks it (`:900`, `:1024`). The drop-equals-held
    /// probe still runs before the gate (`:229-235`, C# `:40429` before
    /// `:40435`) — that is C#-faithful, not a drop path.
    #[test]
    fn a5_c0129_tree_kinds_refused_before_the_swap_drop_path() {
        let kinds = [5u16, 71, 72, 80, 323, 583, 588, 589, 596, 616, 634];
        for kind in kinds {
            let mut app = swapper_app();
            // Positive control: the same fixture with stone (kind 1) passes.
            assert!(
                tr_core::edit::would_tile_replacement_work(&app.world, 0, 10, 19),
                "kind {kind}: fixture sanity (dirt over plain stone is allowed)"
            );
            let i = app.world.index(10, 19);
            app.world.tiles[i] = tr_core::tile::Tile {
                kind,
                ..Default::default()
            };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
            assert!(
                !tr_core::edit::would_tile_replacement_work(&app.world, 0, 10, 19),
                "kind {kind}: dirt target refused by WouldTileReplacementWork"
            );
            assert!(
                !tr_core::edit::would_tile_replacement_work(&app.world, 4, 10, 19),
                "kind {kind}: torch target refused too (all seven terms true)"
            );
            app.items.clear();
            for hit in 0..3 {
                assert!(
                    matches!(
                        try_replacing_tiles(&mut app, 10, 19, true),
                        SwapOutcome::Proceed
                    ),
                    "kind {kind}: attempt {hit} is refused before the damage book"
                );
            }
            assert_eq!(
                app.world.tile(10, 19).unwrap().kind,
                kind,
                "kind {kind}: the cell is not destroyed"
            );
            assert!(
                app.items.is_empty(),
                "kind {kind}: nothing destroyed, no drops expected"
            );
        }
    }

    /// A05-C0560 — the block-swap timers read the PREFIX-SCALED instance
    /// `useTime` (`Player.cs:40280-40281`, `:40301-40304`): `bestPickaxe.useTime`
    /// and `HeldItem.useTime` on both the fail tick and the swap success.
    #[test]
    fn a5_c0560_block_swap_timers_use_prefixed_use_time() {
        let pick_raw = i32::from(registry::get(1).expect("Iron Pickaxe").use_time);
        let pick_prefixed = crate::prefix::prefixed_stats(1, 45)
            .expect("Iron Pickaxe prefixed")
            .use_time;
        assert_ne!(pick_prefixed, pick_raw, "Quick 45 scales useTime");
        let held_raw = i32::from(registry::get(2).expect("Dirt Block").use_time);
        let held_prefixed = crate::prefix::prefixed_stats(2, 47)
            .expect("Dirt Block prefixed")
            .use_time;
        assert_ne!(held_prefixed, held_raw, "prefix 47 scales held useTime");

        // Fail tick (`:40280-40281`): ApplyItemTime + SetItemAnimation both
        // read bestPickaxe.useTime * pickSpeed.
        let mut app = swapper_app();
        app.inventory[5].prefix = 45;
        let pick_speed = app.player.as_ref().map_or(1.0, |p| p.pick_speed());
        let expected_fail = (pick_prefixed as f32 * pick_speed) as i32;
        let SwapOutcome::Timed(swing, item) = try_replacing_tiles(&mut app, 10, 19, true) else {
            panic!("the below-100 hit returns Timed");
        };
        assert_eq!(swing, expected_fail as f32 * ONE_TICK_SECS);
        assert_eq!(item, expected_fail as f32 * ONE_TICK_SECS);

        // Success (`:40301-40304`): SetItemTime(pick * pickSpeed + held *
        // tileSpeed) and SetItemAnimation(pick, pickSpeed).
        let mut app = swapper_app();
        app.inventory[5].prefix = 45;
        app.inventory[app.selected].prefix = 47;
        let pick_speed = app.player.as_ref().map_or(1.0, |p| p.pick_speed());
        let tile_speed = app.player.as_ref().map_or(1.0, |p| p.tile_speed_multiplier());
        let mut out = SwapOutcome::Proceed;
        for _ in 0..3 {
            out = try_replacing_tiles(&mut app, 10, 19, true);
        }
        let SwapOutcome::Timed(swing, item) = out else {
            panic!("the third hit lands the swap");
        };
        let pick_time = (pick_prefixed as f32 * pick_speed) as i32;
        let held_time = (held_prefixed as f32 * tile_speed) as i32;
        assert_eq!(item, (pick_time + held_time) as f32 * ONE_TICK_SECS);
        let mut anim = pick_time;
        if pick_prefixed > 0 {
            anim = anim.max(1);
        }
        assert_eq!(swing, anim as f32 * ONE_TICK_SECS);
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 0, "dirt replaced stone");
    }

    /// C1014 — the `Chest.CanDestroyChest` probe passed to the replacement
    /// write reads the occupied-anchor snapshot (`World::stocked_chests`) and
    /// no longer clones the whole `world_chests` store per swap.
    #[test]
    fn a5_c1014_swap_holds_uses_stocked_snapshot_not_chest_clone() {
        let src = include_str!("block_swap.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            !prod.contains("app.world_chests.clone()"),
            "no whole-store clone on the block-swap path"
        );
        assert!(
            prod.contains("let stocked = app.world.stocked_chests.clone();"),
            "the holds closure reads the small stocked-anchor snapshot"
        );
        let mut app = swapper_app();
        app.world.stocked_chests.insert((10, 19));
        let mut out = SwapOutcome::Proceed;
        for _ in 0..3 {
            out = try_replacing_tiles(&mut app, 10, 19, true);
        }
        assert!(matches!(out, SwapOutcome::Timed(_, _)), "swap still lands");
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 0);
    }

    /// C1015 — `WorldGen.KillTile_GetTreeDrops` (`WorldGen.cs:66828-66848`):
    /// on a net client (`Main.netMode == 1`) the canopy-marker trunk probe
    /// draws no `UpdatePlayers` roll and returns `dropItem` 0.
    #[test]
    fn a5_c1015_client_canopy_trunk_probe_draws_no_rng() {
        use crate::app::RngKey;
        let trunk = tr_core::tile::Tile {
            kind: 5,
            frame_x: 22,
            frame_y: 198,
            ..Default::default()
        };

        // Host/server path: the canopy Next(2) roll consumes the stream and
        // the probe yields the trunk's wood drop (9).
        let mut server = swapper_app();
        let si = server.world.index(10, 19);
        server.world.tiles[si] = trunk;
        server.world.tiles[si].flags |= FLAG_ACTIVE;
        assert_eq!(replacement_drop_item(&mut server, 10, 19, &trunk), Some(9));
        let server_next = server.rngs.stream(RngKey::UpdatePlayers).next();
        let mut fresh = swapper_app();
        let baseline = fresh.rngs.stream(RngKey::UpdatePlayers).next();
        assert_ne!(server_next, baseline, "host probe consumed the canopy roll");

        // Net client path: `if (Main.netMode != 1)` skips the draw and
        // returns before wood (`dropItem` stays 0).
        let mut client = swapper_app();
        let ci = client.world.index(10, 19);
        client.world.tiles[ci] = trunk;
        client.world.tiles[ci].flags |= FLAG_ACTIVE;
        let listener = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let addr = listener.addr().to_string();
        client.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
        assert_eq!(replacement_drop_item(&mut client, 10, 19, &trunk), None);
        let client_next = client.rngs.stream(RngKey::UpdatePlayers).next();
        assert_eq!(client_next, baseline, "client probe drew nothing");
    }
}
