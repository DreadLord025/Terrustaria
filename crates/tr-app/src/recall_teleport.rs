//! The recall / magic-mirror / ice-mirror / potion-of-return use path —
//! `Player.ItemCheck`'s spawn-recall arms and the `Player.Spawn`
//! (`PlayerSpawnContext.RecallFromItem`) spawn-point machinery they ride.
//!
//! ## What this ports (the C# arms, in `Player.ItemCheck` order —
//! `:43386` / `:43517` / `:43551`, NOT `ItemCheck_OwnerOnlyCode` `:43864`)
//!
//! * **The mirror family** — Magic Mirror 50, Cell Phone 3124, Ice Mirror
//!   3199, Shellphone 5358 (`Player.cs:43386-43409`, the shared
//!   `item.type == 50 || 3124 || 3199 || 5358` block). Every tick the swing
//!   runs it rolls `Main.rand.Next(2)`; on 0 it spawns one type-15 dust
//!   (`:43388-43391`). At `ItemTimeIsZero` it `ApplyItemTime`s (`:43392-43395`);
//!   at `itemTime == item.useTime / 2` it fires the recall: 70 dust at the OLD
//!   position (`:43398-43401`), `RemoveAllGrapplingHooks` (`:43402`),
//!   `Spawn(RecallFromItem)` (`:43403`), then 70 dust at the NEW position
//!   (`:43404-43407`). **No stack consume, no immune save/restore** — the
//!   mirror keeps the 60-tick spawn immunity `Spawn` grants. Its `UseSound`
//!   (Item6) plays once at the use START (`ItemCheck_StartActualUse`,
//!   `:52381`; `UseSound` `:52406-52421`), never at the teleport.
//! * **Recall Potion 2350** (`Player.cs:43517-43550`). At `ItemTimeIsZero`:
//!   `ApplyItemTime` + `SoundID.Item3` + 10 Cyan dust (`:43519-43527`). At the
//!   HARDCODED `itemTime == 20` (not `useTime / 2`): the held `UseSound`
//!   (Item6) + 70 Cyan dust at the OLD position (`:43530-43534`),
//!   `RemoveAllGrapplingHooks` (`:43535`), the immune/immuneTime SAVE
//!   (`:43536-43537`), `Spawn(RecallFromItem)` (`:43538`), the RESTORE
//!   (`:43539-43540`), 70 Cyan dust at the NEW position (`:43541-43544`), then
//!   `item.stack--` (`:43545-43548`). The save/restore means the recall grants
//!   NO net i-frames — the mirror/recall difference the witnesses pin.
//! * **Potion of Return 4870** (`Player.cs:43551-43582`). The recall twin: same
//!   Item3 + 10 dust start, same `itemTime == 20` teleport with 70+70 Cyan
//!   dust and `stack--`, but the spawn leg is
//!   `DoPotionOfReturnTeleportationAndSetTheComebackPoint` (`:37845-37857`),
//!   which records the use position + the post-spawn home position and also
//!   saves/restores immune.
//!
//! All three call `Spawn(RecallFromItem)` — NOT `Player.Teleport` — so there
//! is no `Main.TeleportEffect` dust/sound for them; the arm's own bursts and
//! `UseSound` are the whole visual/audio. (`Spawn`'s camera transition is the
//! `Main.StartCameraTransitionForPlayerTeleport` lerp, `:38024`.)
//!
//! ## The spawn-point machinery (`Player.Spawn`, RecallFromItem subset)
//!
//! `spawn_recall` ports the `PlayerSpawnContext.RecallFromItem` path of
//! `Player.Spawn` (`Player.cs:37882-38058`): the bed re-validation
//! (`FindSpawn` + `CheckSpawn`, `:37918-37923`), the vanity stop (`:37904`),
//! the lava-budget refill (`:37937`), the dead-flag/immune reset
//! (`:37960-37963`), the position pick (bed `Spawn_SetPosition` `:37969-37973`
//! else `Spawn_SetPositionAtWorldSpawn` `:37981`), the wet/velocity/fall reset
//! (`:37983-37989`), `oldPosition = position + (0,-1)` (`:37995`,
//! `BlehOldPositionFixer` `:3222`), `SetTalkNPC(-1)` (`:37996`), the 60-tick
//! immunity + `immuneNoBlink` (`:38001-38021`) and the camera transition
//! (`:38024`). The `statLife <= 0` revive-life arm (`:37944-37959`) is carried
//! but never fires for a living recaller.
//!
//! The position helpers are verbatim: `Spawn_IsAreaValidSpawn`
//! (`:38289-38337`), `Spawn_ValidSpawnFloor` (`:38244-38264`),
//! `Spawn_DescendFromDefaultSpace` + `_Inner` (`:38166-38242`),
//! `Spawn_GetPositionAtSpawn` (`:38071-38152`), `Spawn_SetPosition`
//! (`:38339-38343`), `Spawn_SetPositionAtWorldSpawn` (`:38154-38164`) and
//! `Spawn_ForceClearArea` (`:38266-38287`).
//!
//! ## RNG
//!
//! Every `Main.rand` draw rides the `UpdatePlayers` stream (`Player.ItemCheck`
//! runs under the `Main.cs:18034` swap), in C# order: the mirror's per-tick
//! `Next(2)` gate draws EVEN when the dust culls (the gate is outside
//! `NewDust`); each spawned `Dust.NewDust` then rolls its own six default-block
//! draws (`Dust.cs:177-182`, `:197`) through `DustPool::new_dust`. The recall
//! bursts are 10 / 70 / 70 `NewDust` calls in order, each followed by the
//! `.velocity *= 0.5f` slot write (the sentinel slot included, exactly the
//! C#'s `Main.dust[6000]`). The witnesses mirror the cited draws on a CLONED
//! `UnifiedRandom` and compare the full state (`UnifiedRandom: PartialEq`).
//!
//! ## Scope / deviations (ANALYSIS "The recall / mirror teleport (S1-P-i38)")
//!
//! * The mirror / recall / return arms' `Main.netMode` sends ARE ported:
//!   `spawn_recall` sends `12 PlayerSpawn` (`Player.cs:37926-37929`,
//!   A09-0189) and the Potion of Return spawn leg pushes `13 PlayerState`
//!   (`:37854`, A09-0189); `whoAmI == Main.myPlayer` always holds. The
//!   conch / shellphone / teleportation-potion arms
//!   (`:43410-43516` / `:43583-43604`) DO send the client `73`
//!   request and run the matching `Player` method in single-player
//!   (A09-0030); their per-tick swirl dust and its `UpdatePlayers` draws
//!   (`:43412-43426` / `:43445-43459` / `:43478-43500`) are ported in
//!   `run_recall_arm`.
//!   The Potion of Return RETURN leg (`:37866`) sends the `65`
//!   `TeleportEntity` via `send_player_teleport_65` (A09-0036).
//! * `Spawn`'s unported state is dropped with a citation: the head/body/leg
//!   position + rotation resets (`:37930-37935`, the composite arms recompute
//!   per frame), `insideUnbreakableWalls` +
//!   `DoUnbreakableWallScan` (`:37939-37940`, derived per tick in
//!   `scene_scan.rs`), `DamageTracker.Reset` (`:37941`), the advanced/social
//!   shadows are PORTED (`ResetAdvancedShadows` + 3x `UpdateSocialShadow`,
//!   `:37990-37994`), `UpdateBiomesIfMovedEnoughForBlackFade`
//!   (`:38025`, the black fade is M6 cinematics), the `SpawningIntoWorld` /
//!   `ReviveFromDeath`-only tails (`:38039-38057`).
//! * The Potion of Return RETURN leg (`DoPotionOfReturnReturnToOriginalUsePosition`,
//!   `:37859-37870`, `Teleport` style 8 + `65`) IS ported
//!   (`do_potion_of_return_return_to_original_use_position`, wired from the
//!   return-gate interaction in `world_sim/smart_interact.rs`, A09-0036);
//!   the comeback fields are recorded by the 4870 arm above.
//! * `Spawn_ForceClearArea`'s `WorldGen.KillTile(i, j)` rides the port's
//!   `break_tile` (the `CanKillTile` refusal + sounds + drops); the liquid
//!   clear's `SquareTileFrame` object drops drain through `spawn_item_drop`.

use glam::Vec2;
use tr_core::tile::FLAG_LIQUID_LAVA;
use tr_core::tiledata as td;
use tr_core::{edit, World, TILE_PX};

use crate::app::App;
use crate::player::{HEIGHT, WIDTH};
use crate::registry;
use crate::soundid::SOUND_STYLES;
use crate::world_sim::editing::{bed_spawn_valid, break_tile, check_bed_spawn, start_swing_extras};
use crate::world_sim::items::spawn_item_drop_px;

/// `ItemID.MagicMirror` 50 / `CellPhone` 3124 / `IceMirror` 3199 /
/// `Shellphone` 5358 (`ItemID.cs:1644`, `:7792`, `:7942`, `:12260`) - the
/// shared `Player.cs:43386` block.
pub(crate) const MIRROR_FAMILY: [u16; 4] = [50, 3124, 3199, 5358];
/// `ItemID.RecallPotion` 2350 (`ItemID.cs:6244`, `Player.cs:43517`).
pub(crate) const RECALL_POTION: u16 = 2350;
/// `ItemID.PotionOfReturn` 4870 (`ItemID.cs:11284`, `Player.cs:43551`).
pub(crate) const POTION_OF_RETURN: u16 = 4870;
/// `ItemID.MagicConch` 4263 / Shellphone Ocean 5360 (`Player.cs:43410`).
pub(crate) const MAGIC_CONCH: [u16; 2] = [4263, 5360];
/// `ItemID.DemonConch` 4819 / Shellphone Hell 5361 (`Player.cs:43443`).
pub(crate) const DEMON_CONCH: [u16; 2] = [4819, 5361];
/// `ItemID.ShellphoneSpawn` 5359 (`Player.cs:43476`).
pub(crate) const SHELLPHONE_SPAWN: u16 = 5359;
/// `ItemID.TeleportationPotion` 2351 (`Player.cs:43583`).
pub(crate) const TELEPORTATION_POTION: u16 = 2351;

/// `Color.Cyan` (XNA) — the recall/return dust colour (`Player.cs:43525`).
const CYAN: tr_core::particles::Color = tr_core::particles::Color::new(0, 255, 255, 255);

/// One 60 Hz tick in seconds — the fixed step the item timers pace against.
const ONE_TICK_SECS: f32 = 1.0 / 60.0;

/// The C# INTEGER tick comparisons out of the port's per-frame seconds timers
/// (`round(secs * 60)` at the 60 Hz step) — the `editing.rs::ticks_of`
/// convention (`Player.cs:4051` `ItemTimeIsZero => itemTime == 0`).
fn ticks_of(secs: f32) -> i32 {
    (secs * 60.0).round() as i32
}

/// `SoundID`'s legacy style index by name (the generated `SOUND_STYLES` table,
/// `SoundID.cs`'s ctor order) — `Item3` for the recall start cue
/// (`Player.cs:43522`), the held `UseSound` for the teleport cue.
fn style_index(name: &str) -> u16 {
    SOUND_STYLES
        .iter()
        .position(|s| s.name == name)
        .expect("the SoundID style is in the generated table") as u16
}

/// Whether the held kind rides one of the spawn-recall / conch / teleport
/// `ItemCheck` arms (`Player.cs:43386-43516` / `:43551-43604`).
pub(crate) fn is_recall_cluster(kind: u16) -> bool {
    MIRROR_FAMILY.contains(&kind)
        || kind == RECALL_POTION
        || kind == POTION_OF_RETURN
        || MAGIC_CONCH.contains(&kind)
        || DEMON_CONCH.contains(&kind)
        || kind == SHELLPHONE_SPAWN
        || kind == TELEPORTATION_POTION
}

fn is_mirror_family(kind: u16) -> bool {
    MIRROR_FAMILY.contains(&kind)
}

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `Tile.nactive()` — active and not actuated-off (`Tile.cs`).
fn nactive(t: &tr_core::tile::Tile) -> bool {
    t.active() && !t.inactive()
}

// --- The spawn-position helpers (verbatim) ----------------------------------

/// `Player.Spawn_ValidSpawnFloor` (`Player.cs:38244-38264`): a solid
/// non-solid-top tile, a platform, or tile 380 — but never the pressure plate
/// 135 (`tile.active()`, the C#'s own active-not-nactive test here) and never
/// tile 379.
pub(crate) fn spawn_valid_spawn_floor(world: &World, tx: i32, ty: i32) -> bool {
    let Some(tile) = world.tile(tx, ty) else {
        return false;
    };
    // `:38255`: `tile.active() && tile.type == 135` (active, NOT nactive).
    if tile.active() && tile.kind == 135 {
        return false;
    }
    // `:38259`: `tile.nactive() && ((tileSolid && !tileSolidTop) ||
    // Platforms || type == 380)`.
    if nactive(tile)
        && ((td::TILE_SOLID.has(tile.kind) && !td::TILE_SOLID_TOP.has(tile.kind))
            || td::SET_PLATFORMS.has(tile.kind)
            || tile.kind == 380)
    {
        return tile.kind != 379;
    }
    false
}

/// `Player.Spawn_IsAreaValidSpawn` (`Player.cs:38289-38337`, the
/// `generatingSpawn: false` path): the 3×3 column above the floor cell free of
/// pressure plates, solid non-solid-top tiles, hurt tiles (the floor row's
/// tile below) and liquid.
pub(crate) fn spawn_is_area_valid_spawn(world: &World, floor_x: i32, floor_y: i32) -> bool {
    let good_world = world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let dont_starve = world.seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE);
    for i in floor_x - 1..floor_x + 2 {
        for j in floor_y - 3..floor_y {
            // `:38295`: `!InWorld(i, j, 5) || tile == null` → continue.
            if !in_world(world, i, j, 5) {
                continue;
            }
            let Some(tile) = world.tile(i, j) else {
                continue;
            };
            if j == floor_y - 1 {
                // `:38300-38313`: the floor row's tile BELOW must not be a
                // pressure plate or a hurt tile (`Collision.CanTileHurt`,
                // `player == null` → the fireWalk arm never skips).
                if let Some(below) = world.tile(i, j + 1) {
                    if below.active() {
                        if below.kind == 135 {
                            return false;
                        }
                        if crate::touch_damage::can_tile_hurt(below.kind, good_world, dont_starve, false)
                        {
                            return false;
                        }
                    }
                }
            }
            // `:38315-38325`: `tile.nactive()` → 135 / solid-non-top refuse.
            if nactive(tile) {
                if tile.kind == 135 {
                    return false;
                }
                if td::TILE_SOLID.has(tile.kind) && !td::TILE_SOLID_TOP.has(tile.kind) {
                    return false;
                }
            }
            // `:38326-38329`: any liquid refuses.
            if tile.liquid > 0 {
                return false;
            }
            // `:38330`: the `generatingSpawn && dualDungeonsSeed` dungeon arm
            // is the worldgen-only path (false here) — dropped.
        }
    }
    true
}

/// `Player.Spawn_DescendFromDefaultSpace_Inner` (`Player.cs:38179-38242`):
/// drop down to 50 rows looking for a valid floor, with the C#'s `num2`
/// horizontal-shift accumulator and the single-block fallback side probes.
/// Returns `(point, validSpace)`.
fn spawn_descend_inner(
    world: &World,
    x: i32,
    y: i32,
    single_block_allowed: bool,
) -> ((i32, i32), bool) {
    let mut x = x;
    let mut y = y;
    for i in 0..50 {
        let mut flag = false;
        let mut flag2 = false;
        let mut flag3 = false;
        let num = y + i;
        let mut num2 = 0;
        for j in -1..=1 {
            let num3 = x + j + num2;
            // `:38192`: `!InWorld(num3, num, 5) || tile[num3,num] == null ||
            // tile[num3,num-1] == null` → continue.
            if !in_world(world, num3, num, 5) {
                continue;
            }
            let Some(tile) = world.tile(num3, num) else {
                continue;
            };
            if world.tile(num3, num - 1).is_none() {
                continue;
            }
            // `:38197`: `tile.nactive() && type == 135` → bail to (x, y).
            if nactive(tile) && tile.kind == 135 {
                return ((x, y), false);
            }
            if spawn_valid_spawn_floor(world, num3, num)
                && spawn_is_area_valid_spawn(world, num3, num)
            {
                match j {
                    -1 => flag = true,
                    1 => flag3 = true,
                    _ => flag2 = true,
                }
            }
        }
        // `:38218-38231`: the side probes when the centre column found nothing.
        if !flag2
            && (single_block_allowed | flag)
            && spawn_valid_spawn_floor(world, x - 2, num)
            && spawn_is_area_valid_spawn(world, x - 1, num)
        {
            flag = true;
            flag2 = true;
            flag3 = false;
            num2 -= 1;
        } else if !flag2
            && (single_block_allowed | flag3)
            && spawn_valid_spawn_floor(world, x + 2, num)
            && spawn_is_area_valid_spawn(world, x + 1, num)
        {
            flag = false;
            flag2 = true;
            flag3 = true;
            num2 += 1;
        }
        // `:38232-38238`.
        if flag2 && (single_block_allowed | flag | flag3) {
            x += num2;
            y += i;
            return ((x, y), true);
        }
    }
    ((x, y), false)
}

/// `Player.Spawn_DescendFromDefaultSpace` (`Player.cs:38166-38177`): the inner
/// drop, then the single-block-allowed retry when the first found no space.
pub(crate) fn spawn_descend_from_default_space(world: &World, x: i32, y: i32) -> ((i32, i32), bool) {
    let (point, valid) = spawn_descend_inner(world, x, y, false);
    if !valid {
        let (point2, valid2) = spawn_descend_inner(world, x, y, true);
        return (point2, valid2);
    }
    (point, valid)
}

/// `Player.Spawn_GetPositionAtSpawn` (`Player.cs:38071-38152`): when the spawn
/// cell is not a valid area, search up to 30 rows up (centre, left, right) then
/// 30 down, then descend. Returns `(floorX, floorY, moved)` — `moved` is the
/// C#'s `flag2` (a search happened), which drives `Spawn_ForceClearArea`.
pub(crate) fn spawn_get_position_at_spawn(
    world: &World,
    spawn_x: i32,
    spawn_y: i32,
) -> (i32, i32, bool) {
    let mut num = spawn_x;
    let mut num2 = spawn_y;
    if !spawn_is_area_valid_spawn(world, num, num2) {
        let mut flag2 = false;
        // `:38081-38106`: the up-scan (the C#'s `flag` is constant true).
        for i in 0..30 {
            if spawn_is_area_valid_spawn(world, num, num2 - i) {
                num2 -= i;
                flag2 = true;
                break;
            }
            if spawn_is_area_valid_spawn(world, num - 1, num2 - i) {
                num -= 1;
                num2 -= i;
                flag2 = true;
                break;
            }
            if spawn_is_area_valid_spawn(world, num + 1, num2 - i) {
                num += 1;
                num2 -= i;
                flag2 = true;
                break;
            }
        }
        // `:38110-38135`: the down-scan.
        if !flag2 {
            for j in 0..30 {
                if spawn_is_area_valid_spawn(world, num, num2 + j) {
                    num2 += j;
                    flag2 = true;
                    break;
                }
                if spawn_is_area_valid_spawn(world, num - 1, num2 + j) {
                    num -= 1;
                    num2 += j;
                    flag2 = true;
                    break;
                }
                if spawn_is_area_valid_spawn(world, num + 1, num2 + j) {
                    num += 1;
                    num2 += j;
                    flag2 = true;
                    break;
                }
            }
        }
        // `:38137-38143`: a found spot descends; the C# returns true either way.
        if flag2 {
            let (point, _valid) = spawn_descend_from_default_space(world, num, num2);
            return (point.0, point.1, true);
        }
        return (num, num2, true);
    }
    // `:38147-38151`: the original cell was valid — descend, return false.
    let (point, _valid) = spawn_descend_from_default_space(world, num, num2);
    (point.0, point.1, false)
}

/// `Player.Spawn_SetPosition` (`Player.cs:38339-38343`): the feet at the spawn
/// cell's top, centred — `floorX * 16 + 8 - width / 2`, `floorY * 16 - height`.
pub(crate) fn spawn_set_position(floor_x: i32, floor_y: i32, width: f32, height: f32) -> (f32, f32) {
    (
        floor_x as f32 * TILE_PX + 8.0 - width * 0.5,
        floor_y as f32 * TILE_PX - height,
    )
}

/// `Player.Spawn_ForceClearArea` (`Player.cs:38266-38287`): the 3×3 column
/// above the floor — kill solid non-solid-top tiles (`WorldGen.KillTile(i, j)`,
/// the port's `break_tile` with its drops/sounds) and clear any liquid
/// (`lava(false)`, `liquid = 0`, `SquareTileFrame`).
pub(crate) fn spawn_force_clear_area(app: &mut App, floor_x: i32, floor_y: i32) {
    for i in floor_x - 1..floor_x + 2 {
        for j in floor_y - 3..floor_y {
            if !app.world.in_bounds(i, j) {
                continue;
            }
            let Some(tile) = app.world.tile(i, j).copied() else {
                continue;
            };
            // `:38274-38277`: `nactive && tileSolid && !tileSolidTop` → KillTile.
            if nactive(&tile)
                && td::TILE_SOLID.has(tile.kind)
                && !td::TILE_SOLID_TOP.has(tile.kind)
            {
                break_tile(app, i, j);
            }
            // `:38278-38283`: liquid → lava(false), liquid = 0, SquareTileFrame.
            let still = app.world.tile(i, j).copied();
            if let Some(t) = still {
                if t.liquid > 0 {
                    let idx = app.world.index(i, j);
                    app.world.tiles[idx].flags &= !FLAG_LIQUID_LAVA;
                    app.world.tiles[idx].liquid = 0;
                    // W4-g83: the liquid-wipe wake's framing dispatch rides
                    // the UpdatePlayers stream (contract §2).
                    let drops = edit::square_tile_frame_default(
                        &mut app.world,
                        i,
                        j,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    for d in drops {
                        // The Check*'s own Item.NewItem (the sunflower's 63)
                        // or the object's style-0 drop (editing.rs:2413-2420).
                        let id = d
                            .item
                            .map(|item| item as u16)
                            .or_else(|| registry::object_drop(d.tile_kind, d.style));
                        if let Some(id) = id {
                            // The C# `Item.NewItem` rect centre (the g78
                            // FIX-ONCE, `ObjectDrop::spawn_center_px`).
                            let (px, py) = d.spawn_center_px();
                            spawn_item_drop_px(
                                &mut app.items,
                                rng,
                                id,
                                1,
                                Vec2::new(px, py),
                            );
                        }
                    }
                    app.queue_map_ring(i, j);
                    app.world_key = None;
                }
            }
        }
    }
}

/// `Player.Spawn_SetPositionAtWorldSpawn` (`Player.cs:38154-38164`): the world
/// spawn cell, the position pick (which may move it), then `ForceClearArea`
/// when it moved and the area is still invalid. Returns the pixel position.
fn spawn_set_position_at_world_spawn(app: &mut App) -> (f32, f32) {
    let (sx, sy) = (app.world.spawn_x, app.world.spawn_y);
    let (floor_x, floor_y, moved) = spawn_get_position_at_spawn(&app.world, sx, sy);
    // `Spawn_SetPosition` (`:38339-38343`) reads the LIVE `width`/`height`
    // (`Entity.cs:126`/`:162`; `ResizeHitbox` `:29450-29465` grows the box on
    // a mount/stool), not the base `WIDTH`/`HEIGHT` constants.
    let (width, height) = app
        .player
        .as_ref()
        .map_or((WIDTH, HEIGHT), |p| (p.width, p.height));
    let pos = spawn_set_position(floor_x, floor_y, width, height);
    if let Some(p) = app.player.as_mut() {
        p.x = pos.0;
        p.y = pos.1;
    }
    // `:38160-38163`: `flag && !Spawn_IsAreaValidSpawn` → ForceClearArea.
    if moved && !spawn_is_area_valid_spawn(&app.world, floor_x, floor_y) {
        spawn_force_clear_area(app, floor_x, floor_y);
    }
    pos
}

/// `Player.Spawn_SetPositionAtTeamSpawn` (`Player.cs:38345-38363`) +
/// `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`
/// (`ExtraSpawnPointManager.cs:18-38`): the team-based-spawns-seed arm of the
/// `Player.Spawn` position pick (`:37975-37977`) — the bed (`SpawnX >= 0`)
/// wins first; without one, the player's team indexes the world's
/// `extra_spawn_points` list (the `.wld` v297 anchors, W4-f45's codec). The
/// gate chain: `Main.teamBasedSpawnsSeed` (`:38347` + the manager's `:21`),
/// `team < 0 || team >= extraSpawnPoints.Length` refuses (`:25` — team 0 is
/// a VALID index: `GenerateExtraSpawns` stamps `extraSpawnPoints[0]` with the
/// world spawn, `:101`), then the same `Spawn_GetPositionAtSpawn` floor pick
/// + `Spawn_SetPosition` + moved-and-invalid `ForceClearArea` as the world
/// arm. Returns the pixel position, or `None` when no team anchor applies
/// (the C# leaves the position untouched then).
pub(crate) fn spawn_set_position_at_team_spawn(app: &mut App) -> Option<(f32, f32)> {
    if !app
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)
    {
        return None;
    }
    let team = app.player.as_ref()?.team;
    if team < 0 || team as usize >= app.world.extra_spawn_points.len() {
        return None;
    }
    let (sx, sy) = app.world.extra_spawn_points[team as usize];
    let (sx, sy) = (sx as i32, sy as i32);
    let (floor_x, floor_y, moved) = spawn_get_position_at_spawn(&app.world, sx, sy);
    // `Spawn_SetPosition` (`:38339-38343`): the live `width`/`height`.
    let (width, height) = {
        let p = app.player.as_ref()?;
        (p.width, p.height)
    };
    let pos = spawn_set_position(floor_x, floor_y, width, height);
    if let Some(p) = app.player.as_mut() {
        p.x = pos.0;
        p.y = pos.1;
    }
    // `:38358-38361`: `flag && !Spawn_IsAreaValidSpawn` → ForceClearArea.
    if moved && !spawn_is_area_valid_spawn(&app.world, floor_x, floor_y) {
        spawn_force_clear_area(app, floor_x, floor_y);
    }
    Some(pos)
}

// --- Player.Spawn (RecallFromItem) ------------------------------------------

/// The `12 PlayerSpawn` body `Player.Spawn` sends on the local client
/// (`Player.cs:37926-37929`; writer `NetMessage.cs:439-450`): the
/// FindSpawn/CheckSpawn-sanitized bed pair (`:37918-37923`: the valid bed
/// cell, else `-1/-1`), the live respawn timer, death counters, team and the
/// spawn-context byte. A09-0189.
fn player_spawn_12_body(
    app: &App,
    bed: Option<(i32, i32)>,
    context: u8,
) -> Option<crate::net::PlayerSpawn> {
    let p = app.player.as_ref()?;
    let (x, y) = bed.map_or((-1i16, -1i16), |(bx, by)| (bx as i16, by as i16));
    Some(crate::net::PlayerSpawn {
        player_id: app.local_id as u8,
        x,
        y,
        respawn_timer: p.respawn_timer,
        // `:446-447` — `writer.Write((short)player3.numberOfDeathsPVE/PVP)`
        // is an unchecked two's-complement truncation (`32768 -> -32768`).
        deaths_pve: p.deaths_pve as i16,
        deaths_pvp: p.deaths_pvp as i16,
        team: p.team.clamp(0, u8::MAX as i32) as u8,
        spawn_context: context,
    })
}

/// `NetMessage.SendData(12, -1, -1, null, Main.myPlayer, (int)(byte)context)`
/// from `Player.Spawn` (`Player.cs:37926-37929`): a `NetRole::Client` sends
/// `C2s::PlayerSpawn` (the host runs `Spawn(context)` on the peer copy and
/// relays `12` to the others); the port's `NetRole::Host` (netMode 2 on the
/// same app, no loopback client) broadcasts `S2c::PlayerSpawn` to the peers
/// directly, mirroring the server relay of the host client's `12`;
/// single-player (`NetRole::Off`, netMode 0) is a no-op. A09-0189.
fn send_player_spawn_12(app: &App, bed: Option<(i32, i32)>, context: u8) {
    if matches!(app.net, crate::app::NetRole::Off) {
        return;
    }
    let Some(msg) = player_spawn_12_body(app, bed, context) else {
        return;
    };
    match &app.net {
        crate::app::NetRole::Client(client) => {
            client.send(&crate::net::C2s::PlayerSpawn(msg))
        }
        crate::app::NetRole::Host(server) => {
            server.broadcast(&crate::net::S2c::PlayerSpawn(msg))
        }
        crate::app::NetRole::Off => {}
    }
}

/// `Player.Spawn(PlayerSpawnContext.RecallFromItem)` (`Player.cs:37882-38058`),
/// the single-player recall subset. The bed re-validation, the vanity stop,
/// the lava refill, the dead/immune reset, the position pick, the
/// wet/velocity/fall reset, the 60-tick immunity and the camera transition.
/// The caller (the recall/return arms) saves/restores `immune`/`immuneTime`
/// around this when the C# does (2350/4870); the mirror does not.
pub(crate) fn spawn_recall(app: &mut App) {
    let Some(mut p) = app.player.take() else {
        return;
    };
    // A10-0061 / `Player.cs:37884-37885`: `Main.LocalPlayer.creativeInterface
    // = false; _funkytownAchievementCheckCooldown = 100;` — the recall spawn
    // re-arms the 100-tick FUNKYTOWN / FOUND_GRAVEYARD suppression gate.
    // (`creativeInterface` is a draw-time hover latch the port computes live,
    // not a stored Player field: nothing to clear.)
    p.funkytown_achievement_check_cooldown = 100;
    // `:37907` `Main.NotifyOfEvent(GameNotificationType.SpawnOrDeath)` (the
    // local player is always `Main.myPlayer` here): queue the taskbar flash.
    p.spawn_or_death_notification = true;
    // `:37904` StopVanityActions — StopPettingAnimal + SitUp + StopSleeping.
    p.stop_vanity_actions();
    p.rabbit_order_reset_pending = true; // `:37936`
    // `:37909-37917` whoAmI == Main.myPlayer: Main.cameraX = 0f; Main.cameraY
    // = 0f (the draw-time camera offset the teleport transition reads), the
    // mapTime floor (`if (Main.mapTime < 5) Main.mapTime = 5;`) and
    // Main.instantBGTransitionCounter = 10.
    app.camera_state.camera_x = 0.0;
    app.camera_state.camera_y = 0.0;
    if let Some(m) = app.map.as_mut() {
        m.raise_map_time(5);
    }
    app.bg_instant = 10;
    // `:37918-37923` FindSpawn + CheckSpawn: the bed spawn re-validates for
    // THIS spawn; a broken bed / invalid room is refused (the C# clears only
    // the transient SpawnX = SpawnY = -1, `:37921-37922`, while the persistent
    // spX/spY arrays stay and FindSpawn `:55315-55332` re-reads them on every
    // Spawn). The port's persistent record is `World::bed_spawn`, so keep it
    // and retry the check next time. The failure text rides the chat like the
    // C#'s Main.NewText (the revive path, world_sim/player.rs, runs the same
    // check).
    let mut bed: Option<(i32, i32)> = None;
    if let Some((bx, by)) = app.world.bed_spawn {
        if check_bed_spawn(&app.world, bx, by, &mut app.chat) {
            bed = Some((bx, by));
        }
    }
    // `:37924` Main.maxQ = true — re-arm the one-shot gfxQuality snap.
    app.gfx_quality.arm_max_q();
    // `:37937-37938` lavaTime = lavaMax; lavaOpacity = 1f.
    p.lava_time = p.lava_max;
    p.frame_state.lava_opacity = 1.0;
    // `:37944-37959` the statLife <= 0 revive-life arm (never fires for a
    // living recaller; carried for the dead-but-not-flagged edge).
    if p.hp <= 0 {
        // `:37946-37953`: pool = max(statLifeMax, statLifeMax2) =
        // max(max_hp, stat_life_max2); statLife = max(100, pool / 2).
        let pool = p.max_hp.max(p.stat_life_max2);
        p.hp = (pool / 2).max(100);
        p.breath = crate::player::BREATH_MAX;
    }
    // `:37960-37963` immune = true, dead = false, deadTime = 0, immuneTime = 0.
    p.immune = true;
    p.dead = false;
    p.dead_time = 0;
    p.immune_time = 0;
    // `:37967-37968` spectating = -1 (no port); the camera reads the pre-spawn
    // position (SpectatingCameraPosition, :4069-4080, spectating < 0 → position).
    let old_pos = Vec2::new(p.x, p.y);
    // `:37969-37982` the position pick: bed Spawn_SetPosition, else the
    // team-based-spawns arm (`:37975-37977`), else world spawn.
    match bed {
        Some((bx, by)) => {
            let (px, py) = spawn_set_position(bx, by, p.width, p.height);
            p.x = px;
            p.y = py;
        }
        None => {
            // Spawn_SetPositionAtWorldSpawn / Spawn_SetPositionAtTeamSpawn write
            // p.x/p.y themselves; re-borrow.
            app.player = Some(p);
            // `:37975-37982` the three-way pick: the bed arm above, else the
            // team-based-spawns arm, else the world spawn. `Spawn_SetPositionAtTeamSpawn`
            // has no `else` (`:38345-38363`), so a team miss (seed on but the
            // manager has no anchor for the team) leaves the position untouched —
            // there is NO world-spawn fallback inside that arm.
            if app
                .world
                .micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)
            {
                let _ = spawn_set_position_at_team_spawn(app);
            } else {
                let _ = spawn_set_position_at_world_spawn(app);
            }
            p = app.player.take().unwrap();
        }
    }
    // `:37983-37989` wet/wetCount/lavaWet false, netOffset zero, ResetFallDamage,
    // velocity zero. `Spawn` does NOT clear `honeyWet`/`shimmerWet` and does
    // not touch `jump` (`Player.cs:37983-37989`), so the recall leaves them
    // alone (the movement/fluid pass recomputes wetness on the next tick).
    p.wet = false;
    p.lava_wet = false;
    p.reset_wet_count();
    p.vx = 0.0;
    p.vy = 0.0;
    // No C# `Spawn` write of `on_ground`; the port's movement pass derives it
    // from `vy == 0.0`, which the velocity zero above already satisfies.
    // `:38060-38064` ResetFallDamage: fallStart = fallStart2 = (int)(Y / 16).
    p.reset_fall_damage();
    // `:37990-37994` ResetAdvancedShadows + 3x UpdateSocialShadow: the spawn
    // re-pins the trail/shadow ring at the new spot. `player.rs`'s
    // `update_social_shadow` is module-private, so its body
    // (`player.rs:20866-20886` = `Player.cs:16685-16713`) is replicated on
    // the public shadow fields (the reset itself is the pub helper).
    p.reset_advanced_shadows();
    for _ in 0..3 {
        p.shadow_direction_1 = p.shadow_direction_prev;
        p.shadow_direction_prev = p.facing;
        p.shadow_count += 1;
        if p.shadow_count == 1 {
            p.shadow_pos[2] = p.shadow_pos[1];
        } else if p.shadow_count == 2 {
            p.shadow_pos[1] = p.shadow_pos[0];
        } else {
            p.shadow_count = 0;
            p.shadow_pos[0] = Vec2::new(p.x, p.y + p.gfx_off_y);
        }
    }
    // `:37995` oldPosition = position + BlehOldPositionFixer (-UnitY, :3222).
    // Entity.oldPosition is `old_x`/`old_y` (`player.rs:2526-2530`, written by
    // the sibling spawn/tick paths), NOT the PressurePlateHelper last-position
    // pair `prev_x`/`prev_y` (`player.rs:2417-2422`).
    p.old_x = p.x;
    p.old_y = p.y - 1.0;
    // `:37996-38000` SetTalkNPC(-1) + npcChatCornerItem = 0. The seam
    // resets BOTH latches (`shopping_settings` NotInShop + f37's
    // `shop_mood = 1.0`, research/68 §6).
    app.set_talk_npc(None);
    // `:38001-38021` the RecallFromItem immune arm: immuneTime = 60 (not the
    // ReviveFromDeath 180 / pvpDeath 300), immuneNoBlink when !hostile.
    p.immune_time = 60;
    if p.immune_time > 0 && !p.hostile {
        p.immune_no_blink = true;
    }
    // `:38024` StartCameraTransitionForPlayerTeleport(oldPos, 0.1, 0) — the
    // Spawn lerp (delay 0, NOT the Teleport style-1 potion-recall 10).
    // E6-8: the live pan is folded/cleared and the BlackFadeDist gate decides
    // lerp vs snap.
    {
        let player_position = Vec2::new(p.x, p.y);
        let player_bottom = Vec2::new(p.x + p.width * 0.5, p.y + p.height);
        let bfd = crate::world_sim::camera::black_fade_dist(app);
        let mut state = std::mem::take(&mut app.camera_state);
        let mut camera = app.camera;
        crate::world_sim::camera::start_camera_transition_for_player_teleport(
            app,
            &mut state,
            &mut camera,
            old_pos,
            player_position,
            player_bottom,
            p.gfx_off_y,
            bfd,
            0.1,
            0,
        );
        app.camera = camera;
        app.camera_state = state;
    }
    // `:38025` UpdateBiomesIfMovedEnoughForBlackFade — the black fade itself
    // (`BlackFadeCameraTeleport`) is the far-teleport arm of
    // `start_camera_transition_for_player_teleport`. The unported Spawn tails
    // are cited in the module doc.
    app.player = Some(p);
    // `:37926-37929` client `SendData(12, -1, -1, null, Main.myPlayer,
    // (int)(byte)context)`: the FindSpawn/CheckSpawn-sanitized bed pair above
    // (`bed`), the live counters and `RecallFromItem` (2). A09-0189.
    send_player_spawn_12(app, bed, 2);
}

/// `Player.DoPotionOfReturnTeleportationAndSetTheComebackPoint`
/// (`Player.cs:37845-37857`): the 4870 spawn leg — RemoveAllGrapplingHooks,
/// record the use position (Bottom), save immune, StopVanityActions(false),
/// Spawn(RecallFromItem), record the home position (post-spawn Bottom), push
/// `13 PlayerState` (`:37854`), restore immune. A09-0189.
fn do_potion_of_return_teleport(app: &mut App) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    // `:37847` RemoveAllGrapplingHooks (the request the player pass drains).
    p.release_grappling_hooks = true;
    // `:37848` PotionOfReturnOriginalUsePosition = base.Bottom.
    let bottom = (p.x + p.width * 0.5, p.y + p.height);
    p.potion_of_return_original_use_position = Some(bottom);
    // `:37849-37850` save immune / immuneTime.
    let was_immune = p.immune;
    let was_immune_time = p.immune_time;
    // `:37851` StopVanityActions(multiplayerBroadcast: false) — includes
    // StopPettingAnimal (`:33778-33783`).
    p.stop_vanity_actions();
    // `:37852` Spawn(RecallFromItem).
    spawn_recall(app);
    // `:37853` PotionOfReturnHomePosition = base.Bottom (post-spawn).
    if let Some(p) = app.player.as_mut() {
        p.potion_of_return_home_position = Some((p.x + p.width * 0.5, p.y + p.height));
    }
    // `:37854` `NetMessage.SendData(13, -1, whoAmI, null, whoAmI)`: push the
    // post-spawn `13 PlayerState` (new position + the just-recorded comeback
    // point) right away instead of waiting for the periodic beat. A09-0189.
    app.send_player_state_13_now();
    if let Some(p) = app.player.as_mut() {
        // `:37855-37856` restore immune / immuneTime (not carried by `13`).
        p.immune = was_immune;
        p.immune_time = was_immune_time;
    }
}

/// `Player.DoPotionOfReturnReturnToOriginalUsePosition` (`Player.cs:37859-37870`):
/// the 4870 RETURN leg — when a comeback point is recorded, teleport back to
/// the original use position (`original + Size * (-0.5, -1)`), style 8,
/// broadcast `65`, then clear both comeback fields. A09-0036.
pub(crate) fn do_potion_of_return_return_to_original_use_position(app: &mut App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `:37861` — `if (PotionOfReturnOriginalUsePosition.HasValue)`.
    let Some((ox, oy)) = p.potion_of_return_original_use_position else {
        return;
    };
    // `:37863` — `PotionOfReturnOriginalUsePosition.Value + Size * (-0.5f, -1f)`
    // (`Size = (width, height)` — the live player box).
    let new_pos = Vec2::new(ox - p.width * 0.5, oy - p.height);
    // `:37864-37865` — `int num = 8; Teleport(newPos, num);`.
    if let Some(p) = app.player.as_mut() {
        p.teleport_style(new_pos.x, new_pos.y, 8);
        // `:37867-37868` — clear both comeback fields after the teleport.
        p.potion_of_return_original_use_position = None;
        p.potion_of_return_home_position = None;
    }
    // `:37866` — `NetMessage.SendData(65, -1, -1, null, 0, whoAmI, newPos.X,
    // newPos.Y, num)`: client → host, host → broadcast, SP no-op.
    app.send_player_teleport_65(new_pos.x, new_pos.y, 8, 0, None);
    // `Player.Teleport`'s Entry/Exit pair + style-8 double Item6 cue + camera
    // transition/grants replay on the UpdatePlayers stream (the
    // `fire_request_teleport` drain).
    if let Some((px, py, nx, ny, style, e2, ei, mult)) =
        app.player.as_mut().and_then(|p| p.take_teleport_effect())
    {
        crate::main_dust::player_teleport(
            app,
            crate::main_dust::PlayerTeleportReq {
                old_x: px,
                old_y: py,
                new_x: nx,
                new_y: ny,
                style,
                extra_info2: e2,
                extra_info: ei,
                mult,
                key: crate::app::RngKey::UpdatePlayers,
            },
        );
    }
}

// --- The ItemCheck arms ------------------------------------------------------

/// The held item's prefixed `useTime` in seconds (`Player.ApplyItemTime` →
/// `SetItemTime(sItem.useTime)`, `:4404-4407`, the INSTANCE value) — the
/// `editing.rs::shooter_use_time_secs` convention, falling back to the raw
/// kind then the whole animation.
fn use_time_secs(held: crate::item::ItemSlot) -> f32 {
    let kind = held.kind;
    crate::prefix::prefixed_stats(kind, held.prefix)
        .map(|s| s.use_time as f32 * ONE_TICK_SECS)
        .filter(|t| *t > 0.0)
        .unwrap_or_else(|| {
            registry::get(kind)
                .map(|d| d.use_time as f32 * ONE_TICK_SECS)
                .filter(|t| *t > 0.0)
                .unwrap_or_else(|| crate::item::use_animation_secs_of(kind, held.prefix))
        })
}

/// One `Dust.NewDust` on the `UpdatePlayers` stream + the post-spawn
/// `.velocity *= mult` slot write (the sentinel included, the C#'s
/// `Main.dust[6000]`). `position`/`width`/`height` are the player box.
fn new_dust(
    app: &mut App,
    pos: Vec2,
    width: i32,
    height: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: tr_core::particles::Color,
    scale: f32,
    vel_mult: Option<f32>,
) {
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let idx = app.dust.new_dust(
        rng, &ctx, &app.world, pos, width, height, dust_type, speed_x, speed_y, alpha, color, scale,
    );
    if let Some(m) = vel_mult {
        app.dust.slot_mut(idx).velocity *= m;
    }
}

/// One `Dust.NewDustPerfect` on the `UpdatePlayers` stream (`Dust.cs:55-64`):
/// a 0×0-box `NewDust` (cull → six default-block draws + per-type tweaks)
/// then the position overwrite. Returns the slot index, the `DUST_SENTINEL`
/// included — the caller's post-spawn writes land on `slot_mut(idx)` like
/// the C#'s `Main.dust[6000]`.
fn new_dust_perfect(app: &mut App, pos: Vec2, dust_type: i32) -> usize {
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    app.dust.new_dust_perfect(
        rng,
        &ctx,
        &app.world,
        pos,
        dust_type,
        None,
        0,
        Default::default(),
        1.0,
    )
}

/// The mirror family's teleport leg (`Player.cs:43398-43407`): 70 dust at the
/// OLD position, RemoveAllGrapplingHooks, Spawn(RecallFromItem) (NO immune
/// save — the mirror keeps the 60-tick immunity), 70 dust at the NEW position.
fn mirror_teleport(app: &mut App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    let old = Vec2::new(p.x, p.y);
    let (vx, vy) = (p.vx, p.vy);
    // `:43390`/`:43400`/`:43406`: `Dust.NewDust(position, width, height, ...)`
    // takes the LIVE `width`/`height` (`Entity.cs:126`/`:162`), not `WIDTH`.
    let (w, h) = (p.width as i32, p.height as i32);
    // `:43398-43401`: 70 × NewDust(15, vel*0.5, 150, default, 1.5).
    for _ in 0..70 {
        new_dust(app, old, w, h, 15, vx * 0.5, vy * 0.5, 150, Default::default(), 1.5, None);
    }
    // `:43402` RemoveAllGrapplingHooks.
    if let Some(p) = app.player.as_mut() {
        p.release_grappling_hooks = true;
    }
    // `:43403` Spawn(RecallFromItem) — no immune save/restore.
    spawn_recall(app);
    // `:43404-43407`: 70 × NewDust(15, 0, 0, 150, default, 1.5) at the NEW pos.
    let Some(p) = app.player.as_ref() else {
        return;
    };
    let new = Vec2::new(p.x, p.y);
    let (w, h) = (p.width as i32, p.height as i32);
    for _ in 0..70 {
        new_dust(app, new, w, h, 15, 0.0, 0.0, 150, Default::default(), 1.5, None);
    }
}

/// The recall/return teleport leg's shared dust + spawn + consume shape
/// (`Player.cs:43530-43548` / `:43564-43580`): the held UseSound (Item6) at the
/// OLD position, 70 Cyan dust (vel*0.2, post *0.5), the spawn leg (2350 saves
/// immune inline; 4870 routes through the comeback-point fn), 70 Cyan dust at
/// the NEW position (0 speed, post *0.5), then stack--.
fn recall_teleport(app: &mut App, held: crate::item::ItemSlot) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    let old = Vec2::new(p.x, p.y);
    let (vx, vy) = (p.vx, p.vy);
    // `:43525`/`:43533`/`:43543`/`:43559`/`:43567`/`:43575`: the LIVE
    // `width`/`height` fields, not the `WIDTH` constant.
    let (w, h) = (p.width as i32, p.height as i32);
    // `:43530` / `:43564`: PlaySound(HeldItem.UseSound, base.position).
    if let Some(idx) = registry::get(held.kind).and_then(|d| d.use_sound) {
        let pitch = registry::get(held.kind).map_or(0.0, |d| d.use_sound_pitch);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        app.audio.play_use_sound(idx, old.x, old.y, pitch, rng);
    }
    // `:43531-43534` / `:43565-43568`: 70 × NewDust(15, vel*0.2, 150, Cyan, 1.2),
    // each .velocity *= 0.5.
    for _ in 0..70 {
        new_dust(app, old, w, h, 15, vx * 0.2, vy * 0.2, 150, CYAN, 1.2, Some(0.5));
    }
    if held.kind == RECALL_POTION {
        // `:43535-43540`: RemoveAllGrapplingHooks, save immune/immuneTime,
        // Spawn(RecallFromItem), restore.
        if let Some(p) = app.player.as_mut() {
            p.release_grappling_hooks = true;
        }
        let (was_immune, was_time) = app
            .player
            .as_ref()
            .map(|p| (p.immune, p.immune_time))
            .unwrap_or((false, 0));
        spawn_recall(app);
        if let Some(p) = app.player.as_mut() {
            p.immune = was_immune;
            p.immune_time = was_time;
        }
    } else {
        // `:43569-43572`: the 4870 comeback-point spawn leg (it does the hooks,
        // the immune save/restore and the Spawn itself).
        do_potion_of_return_teleport(app);
    }
    // `:43541-43544` / `:43573-43576`: 70 × NewDust(15, 0, 0, 150, Cyan, 1.2) at
    // the NEW position, each .velocity *= 0.5.
    let Some(p) = app.player.as_ref() else {
        return;
    };
    let new = Vec2::new(p.x, p.y);
    let (w, h) = (p.width as i32, p.height as i32);
    for _ in 0..70 {
        new_dust(app, new, w, h, 15, 0.0, 0.0, 150, CYAN, 1.2, Some(0.5));
    }
    // `:43545-43548` / `:43577-43580`: item.stack-- (the port's count). The
    // type is kept through the swing; `TurnToAir` runs at the
    // `itemAnimation == 0` head (`:43234-43238`) in `recall_item_check`.
    let slot = &mut app.inventory[app.selected];
    slot.count = slot.count.saturating_sub(1);
}

/// The `73 RequestTeleport` body kind (`NetMessage.cs:1152-1154`: 0
/// teleportation potion, 1 magic conch, 2 demon conch, 3 shellphone spawn) of
/// the four conch/potion `ItemCheck` arms (`Player.cs:43439` / `:43472` /
/// `:43513` / `:43597`).
fn teleport_request_kind(kind: u16) -> Option<u8> {
    match kind {
        TELEPORTATION_POTION => Some(0),
        k if MAGIC_CONCH.contains(&k) => Some(1),
        k if DEMON_CONCH.contains(&k) => Some(2),
        SHELLPHONE_SPAWN => Some(3),
        _ => None,
    }
}

/// The teleport leg shared by the four `Player.cs:43431-43441` /
/// `:43464-43474` / `:43505-43515` / `:43589-43603` arms. A netMode 1
/// client asks the host with `73 RequestTeleport` (`:43439` / `:43472` /
/// `:43513` / `:43597`); single-player runs the matching `Player` method
/// (`MagicConch` / `DemonConch` / `Shellphone_Spawn` /
/// `TeleportationPotion`). The port's host-and-play local player
/// (`NetRole::Host`, netMode 2) has no loopback client, so it takes the same
/// local leg as single-player. A09-0030.
fn fire_request_teleport(app: &mut App, request: u8) {
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::RequestTeleport(crate::net::RequestTeleport {
            kind: request,
        }));
        return;
    }
    {
        let world = &app.world;
        let Some(p) = app.player.as_mut() else {
            return;
        };
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        match request {
            0 => {
                p.teleportation_potion(world, rng);
            }
            1 => {
                p.magic_conch(world);
            }
            2 => {
                p.demon_conch(world, rng);
            }
            _ => {
                p.shellphone_spawn(world);
            }
        }
    }
    // `Shellphone_Spawn` (`Player.cs:56896-56899`) force-clears an invalid
    // spawn area before the teleport; drain the queued clear first (the
    // QuickMount slot drains the same pair).
    if let Some((fx, fy)) = app.player.as_mut().and_then(|p| p.take_force_clear()) {
        spawn_force_clear_area(app, fx, fy);
    }
    // `Player.Teleport`'s `Main.TeleportEffect` Entry/Exit pair
    // (`Player.cs:37791` / `:37836`) on the `UpdatePlayers` stream, plus the
    // RNG-free camera/grants tail (the `rod_teleport` replay shape).
    if let Some((ox, oy, nx, ny, style, e2, ei, mult)) =
        app.player.as_mut().and_then(|p| p.take_teleport_effect())
    {
        crate::main_dust::player_teleport(
            app,
            crate::main_dust::PlayerTeleportReq {
                old_x: ox,
                old_y: oy,
                new_x: nx,
                new_y: ny,
                style,
                extra_info2: e2,
                extra_info: ei,
                mult,
                key: crate::app::RngKey::UpdatePlayers,
            },
        );
    }
}

/// The per-tick arm body (`Player.cs:43386-43409` / `:43410-43516` /
/// `:43517-43550` / `:43551-43582` / `:43583-43604`), run while
/// `itemAnimation > 0`. The mirror rolls its `Next(2)` dust gate EVERY tick
/// (even when the dust culls); the recall/return have no per-tick gate.
/// `ItemTimeIsZero` → ApplyItemTime (+ the recall Item3 + 10 dust); the
/// teleport fires at `useTime / 2` (mirror / conches / shellphone), the
/// hardcoded `20` (recall/return) or `2` (teleportation potion).
fn run_recall_arm(app: &mut App, held: crate::item::ItemSlot) {
    if ticks_of(app.swing) <= 0 {
        return;
    }
    // `Player.cs:43257`: the arms sit inside `!JustDroppedAnItem &&
    // IsAllowedToHoldItems` (mounts 55/56/61 clear the flag, `Mount.cs:5201-5209`).
    if app
        .player
        .as_ref()
        .is_some_and(|p| p.just_dropped_an_item || !crate::player_lights::held_items_allowed(p))
    {
        return;
    }
    let kind = held.kind;
    let item_time_ticks = ticks_of(app.item_time);
    let use_secs = use_time_secs(held);
    let use_ticks = ticks_of(use_secs);
    if is_mirror_family(kind) {
        // `:43388-43391`: the per-tick Next(2) gate → one type-15 dust
        // (0 speed, 150 alpha, default colour, 1.1 scale). The gate draws even
        // when NewDust culls (it is outside the allocator).
        let gate = {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            rng.next_max(2)
        };
        if gate == 0 {
            let Some(p) = app.player.as_ref() else {
                return;
            };
            let pos = Vec2::new(p.x, p.y);
            let (w, h) = (p.width as i32, p.height as i32);
            new_dust(app, pos, w, h, 15, 0.0, 0.0, 150, Default::default(), 1.1, None);
        }
        if item_time_ticks == 0 {
            // `:43392-43395` ApplyItemTime.
            app.item_time = use_secs;
            app.item_time_max = app.item_time;
        } else if item_time_ticks == use_ticks / 2 {
            // `:43396-43408` the recall.
            mirror_teleport(app);
        }
    } else if kind == RECALL_POTION || kind == POTION_OF_RETURN {
        if item_time_ticks == 0 {
            // `:43519-43527` / `:43553-43561`: ApplyItemTime + Item3 + 10 dust.
            app.item_time = use_secs;
            app.item_time_max = app.item_time;
            let Some(p) = app.player.as_ref() else {
                return;
            };
            let pos = Vec2::new(p.x, p.y);
            let (vx, vy) = (p.vx, p.vy);
            let (w, h) = (p.width as i32, p.height as i32);
            // `:43522` / `:43556` PlaySound(SoundID.Item3, base.position).
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            app.audio.play_use_sound(style_index("Item3"), pos.x, pos.y, 0.0, rng);
            // `:43523-43526` / `:43557-43560`: 10 × NewDust(15, vel*0.2, 150,
            // Cyan, 1.2), each .velocity *= 0.5.
            for _ in 0..10 {
                new_dust(app, pos, w, h, 15, vx * 0.2, vy * 0.2, 150, CYAN, 1.2, Some(0.5));
            }
        } else if item_time_ticks == 20 {
            // `:43528-43549` / `:43562-43581`: the HARDCODED 20-tick teleport.
            recall_teleport(app, held);
        }
    } else if let Some(request) = teleport_request_kind(kind) {
        // The conch / shellphone / teleportation-potion block:
        // `:43410-43441` Magic Conch 4263 / Shellphone Ocean 5360,
        // `:43443-43475` Demon Conch 4819 / Shellphone Hell 5361,
        // `:43476-43516` Shellphone Spawn 5359, `:43583-43604`
        // Teleportation Potion 2351.
        //
        // The per-tick swirl dust BEFORE the timer legs, in C# order:
        // * `:43412-43426` / `:43445-43459` (Magic/Ocean, Demon/Hell): two
        //   `Main.rand.Next(3)` gates; on 0 a `NewDustPerfect(Bottom +
        //   UnitY.RotatedBy(itemAnimation * 2π / 30) * (15, 0), dustWater() /
        //   35)` with velocity.y = -4.5, velocity.x *= 1.5, scale 0.8,
        //   alpha 130, noGravity, fadeIn 1.1.
        // * `:43478-43500` (Shellphone Spawn): `Next(2)` gate; on 0
        //   `Next(4)` colour pick, `NextVector2FromRectangle(Hitbox)` (two
        //   `NextFloat`), `NewDustPerfect(pos, 267)`, then `NextFloat()` for
        //   the 0.8 + r * 0.6 scale; noGravity, colour, velocity *= 2.
        // The Teleportation Potion arm has no swirl block.
        if MAGIC_CONCH.contains(&kind) || DEMON_CONCH.contains(&kind) {
            let dust_type = if MAGIC_CONCH.contains(&kind) {
                tr_core::particles::dust_water(app.water_style() as i32)
            } else {
                35
            };
            // `Vector2.UnitY.RotatedBy((float)itemAnimation * (2π) / 30f) *
            // new Vector2(15f, 0f)` — RotatedBy returns (float)cos/sin of the
            // double-widened angle; the componentwise `* (15, 0)` leaves only
            // the x offset.
            let angle = (ticks_of(app.swing) as f32) * (std::f32::consts::PI * 2.0) / 30.0;
            let vector = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle as f64)
                * Vec2::new(15.0, 0.0);
            for _ in 0..2 {
                let gate = {
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    rng.next_max(3)
                };
                if gate != 0 {
                    continue;
                }
                let Some(p) = app.player.as_ref() else {
                    return;
                };
                // `Entity.Bottom` (`Entity.cs`): position + (width/2, height).
                let bottom = Vec2::new(p.x + p.width * 0.5, p.y + p.height);
                let idx = new_dust_perfect(app, bottom + vector, dust_type);
                let d = app.dust.slot_mut(idx);
                d.velocity.y *= 0.0;
                d.velocity.y -= 4.5;
                d.velocity.x *= 1.5;
                d.scale = 0.8;
                d.alpha = 130;
                d.no_gravity = true;
                d.fade_in = 1.1;
            }
        } else if kind == SHELLPHONE_SPAWN {
            let gate = {
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                rng.next_max(2)
            };
            if gate == 0 {
                let num5 = {
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    rng.next_max(4)
                };
                let color = match num5 {
                    0 | 1 => tr_core::particles::Color::new(100, 255, 100, 255),
                    2 => tr_core::particles::Color::new(255, 255, 0, 255),
                    _ => tr_core::particles::Color::new(255, 255, 255, 255),
                };
                let (px, py, pw, ph) = match app.player.as_ref() {
                    Some(p) => (p.x, p.y, p.width, p.height),
                    None => return,
                };
                // `new Rectangle((int)position.X, (int)position.Y, width,
                // height)` (`Entity.Hitbox`) then `Utils.NextVector2FromRectangle`
                // = X `NextFloat` * width, Y `NextFloat` * height.
                let pos = {
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    crate::orchestrator_dust::next_vector2_from_rectangle(
                        rng,
                        px as i32,
                        py as i32,
                        pw as i32,
                        ph as i32,
                    )
                };
                let idx = new_dust_perfect(app, pos, 267);
                let scale_roll = {
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    rng.next_float()
                };
                let d = app.dust.slot_mut(idx);
                d.no_gravity = true;
                d.color = color;
                d.velocity *= 2.0;
                d.scale = 0.8 + scale_roll * 0.6;
            }
        }
        if item_time_ticks == 0 {
            // `:43427-43430` / `:43460-43463` / `:43501-43504` /
            // `:43585-43588`: `ApplyItemTime(item)`.
            app.item_time = use_secs;
            app.item_time_max = app.item_time;
        } else if request != 0 && item_time_ticks == use_ticks / 2 {
            // `:43431-43441` / `:43464-43474` / `:43505-43515`: the
            // `itemTime == item.useTime / 2` teleport (useTime 90 → 45).
            fire_request_teleport(app, request);
        } else if request == 0 && item_time_ticks == 2 {
            // `:43589-43603`: Teleportation Potion's HARDCODED
            // `itemTime == 2` teleport, then `item.stack--` (`:43599-43602`,
            // also in client mode — the consume is local, not a host `40`).
            fire_request_teleport(app, 0);
            let slot = &mut app.inventory[app.selected];
            slot.count = slot.count.saturating_sub(1);
        }
    }
}

/// The cursor/UI gate the C# start gate's `controlUseItem` reads
/// (`Player.cs:43143`): the out-of-screen/HUD-corner/debug box
/// (`update_editing`'s `cursor_blocked`), the open map/minimap and the
/// `mouseInterface` overlays all clear `controlUseItem`. Only the press START
/// reads this; the per-tick arm (`itemAnimation > 0`) does not.
fn start_blocked_by_cursor_or_ui(app: &App) -> bool {
    let (sw, sh) = app.screen_size();
    let m = app.mouse_pos;
    let hud_top = sh - 96.0;
    m.x < 0.0
        || m.y < 0.0
        || m.x > sw
        || m.y > sh
        || (m.y > hud_top && m.x < 300.0)
        || (app.debug && m.x < 780.0 && m.y < 340.0)
        || app.mouse_interface_now()
        || app.map.as_ref().is_some_and(|map| map.open)
        || app.minimap_hover.is_some()
}

/// The recall/mirror/return `ItemCheck` machine, called once per tick from
/// `update_editing` — the C# arms sit in `Player.ItemCheck`
/// (`Player.cs:43386-43409` / `:43517-43550` / `:43551-43582`, inside
/// `!JustDroppedAnItem && IsAllowedToHoldItems` at `:43257`, AFTER the
/// unconditional `itemAnimation--`/`itemTime--` countdowns `:43224`/`:43246`),
/// NOT in `ItemCheck_OwnerOnlyCode` (`:43864`). They run regardless of the
/// cursor over the HUD/map/minimap: the caller must invoke this right after
/// the swing/item-time decay and BEFORE its cursor/map/minimap early returns,
/// because the per-tick arm's C# gate is `itemAnimation > 0` only. `press_edge`
/// is the caller's computed `prev_mine_released && !prev_mine_down` (the port
/// overwrites `mine_prev_down` to the current frame at the top of
/// `update_editing`, so the true edge must come in — the `throw_ready`
/// convention, `editing.rs:606`). Returns true when it STARTED a use this tick
/// (the caller consumes the tick like the boss-spawner arms).
///
/// The start gate is the C#'s `controlUseItem && releaseUseItem &&
/// itemAnimation == 0 && useStyle != 0` press edge (`Player.cs:43143`); these
/// kinds are `autoReuse: false`. `controlUseItem` is cleared over the HUD,
/// the open map and the minimap hover, so only the press START is
/// cursor/UI-gated ([`start_blocked_by_cursor_or_ui`]); the per-tick arm runs
/// whenever the swing is live, even with the button released (the C# gate is
/// `itemAnimation > 0` only). `CCed` zeroes the animation (`:43003-43008`).
pub(crate) fn recall_item_check(app: &mut App, press_edge: bool) -> bool {
    let held = app.inventory[app.selected];
    if !is_recall_cluster(held.kind) {
        return false;
    }
    // `:43003-43008` CCed → channel = false, itemAnimation = itemAnimationMax = 0,
    // return. `itemTime` is NOT cleared (the `:43244-43246` decrement sits below
    // the early return, so it freezes). A dead player runs UpdateDead instead of
    // ItemCheck (`:17124` clears only itemAnimation), so `itemTime` and
    // `itemAnimationMax` survive death too.
    if app.player.as_ref().is_some_and(|p| p.dead) {
        app.swing = 0.0;
        return false;
    }
    if app.player.as_ref().is_some_and(|p| p.cced()) {
        app.swing = 0.0;
        app.swing_max = 0.0;
        return false;
    }
    if held.count == 0 {
        // `Player.cs:43234-43238`: a 0-stack slot is `Item.IsAir`
        // (`Item.cs:379-389`) but keeps its type through the swing; the
        // `TurnToAir` runs only at the `itemAnimation == 0` head (the
        // `powerups.rs:454-463` / `buckets.rs:106-129` fold). The teleport's
        // `item.stack--` leaves the emptied slot live until the swing ends.
        if ticks_of(app.swing) > 0 {
            run_recall_arm(app, held);
            return false;
        }
        app.inventory[app.selected] = crate::item::EMPTY_SLOT;
        return false;
    }
    if ticks_of(app.swing) > 0 {
        run_recall_arm(app, held);
        return false;
    }
    // The press edge: button down now, was up last tick. Only the START is
    // cursor/UI-gated (`controlUseItem` cleared over HUD/map/minimap); the
    // per-tick arm above already ran for a live swing.
    // A10-0023 / `TriggersSet.cs:837-843`, `Player.cs:43143`: `controlUseItem`
    // has no `playerInventory` term — only `blockMouse` / `mouseInterface`
    // (and the cursor-over-UI box) clear it, all carried by
    // `start_blocked_by_cursor_or_ui` below; an open inventory with the
    // pointer off its panels still starts the mirror/recall.
    if app.mine_down
        && press_edge
        && !app.pending_item_reuse
        && !app.selection.has_buffered_change()
        && !start_blocked_by_cursor_or_ui(app)
    {
        // `ItemCheck_StartActualUse` → ApplyItemAnimation (`:52381`/`:52404`): the swing
        // lasts useAnimation; the use-start sound (mirror Item6; the recall's
        // SkipsInitialUseSound gate keeps 2350/4870 silent here). The C# then
        // runs the countdown in the same tick (`this.itemAnimation--`,
        // `Player.cs:43218-43224`), so the end-of-start-tick animation is one
        // short — apply that decrement here (the port's head decay already ran
        // before this start). The arm then fires 1 + (useAnimation - 1) times.
        app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
        app.swing = (app.swing_max - ONE_TICK_SECS).max(0.0);
        start_swing_extras(app, held.kind);
        // `ItemCheck_StartActualUse` (`:52402`): attackCD = 0.
        app.attack_cd = 0.0;
        // `ItemCheck_StartActualUse` never writes itemTime (`:52404`/
        // `ApplyItemAnimation` leave it; only `:43244-43246` decrements when > 0,
        // which the head decay already applied). The arm below decides
        // ItemTimeIsZero / ==20 / ==useTime/2 from the residual value.
        run_recall_arm(app, held);
        app.mine_target = None;
        app.mine_timer = 0.0;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::UnifiedRandom;

    /// A 200×200 dirt-ground world (floor at y=120), the world spawn on it.
    fn ground_world() -> World {
        let mut w = World::new("recall".into(), 200, 200);
        for x in 0..200 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.spawn_x = 100;
        w.spawn_y = 120;
        w.compute_column_surface();
        w
    }

    /// A headless rig: the player parked away from spawn, the camera on the
    /// player (so the dust cull rect covers it), the audio MUTED (the
    /// sound_style_random draw is audio-only; muting keeps the case-2 legacy
    /// draws off the UpdatePlayers stream so the RNG witnesses pin the dust
    /// draws alone — S1-E-21 pins the sound draws separately).
    fn rig(kind: u16, count: u32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = ground_world();
        let mut p = Player::spawn(&app.world);
        p.x = 60.0 * TILE_PX;
        p.y = 100.0 * TILE_PX;
        app.player = Some(p);
        app.camera = Vec2::new(60.0 * TILE_PX, 100.0 * TILE_PX);
        app.mouse_pos = Vec2::new(640.0, 360.0);
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        };
        app.gfx_quality.max_dust_to_draw = 6000;
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (app.camera.x, app.camera.y),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app
    }

    fn press(app: &mut App) {
        // A clean press edge: released last tick, down now.
        app.mine_prev_down = false;
        app.mine_released = true;
        app.mine_down = true;
    }

    fn tick(app: &mut App) {
        // The update_editing timer decay the machine reads (swing/item_time),
        // then the machine itself — the same order update_editing runs. The
        // button stays held but no fresh press edge mid-swing.
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        recall_item_check(app, false);
    }

    // ---- spawn helpers -----------------------------------------------------

    #[test]
    fn the_spawn_floor_accepts_solid_and_platforms_but_not_plates_or_379() {
        // `Spawn_ValidSpawnFloor` (`Player.cs:38244-38264`).
        let mut w = ground_world();
        assert!(spawn_valid_spawn_floor(&w, 100, 120), "dirt is a solid floor");
        // A platform (19) is a valid floor.
        let i = w.index(50, 100);
        w.tiles[i] = Tile { kind: 19, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(spawn_valid_spawn_floor(&w, 50, 100), "platforms pass");
        // The pressure plate 135 refuses (the active() test).
        let i = w.index(60, 100);
        w.tiles[i] = Tile { kind: 135, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!spawn_valid_spawn_floor(&w, 60, 100), "135 refuses");
        // Tile 379 refuses even though solid.
        let i = w.index(70, 100);
        w.tiles[i] = Tile { kind: 379, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!spawn_valid_spawn_floor(&w, 70, 100), "379 refuses");
        // Air is not a floor.
        assert!(!spawn_valid_spawn_floor(&w, 100, 100), "air refuses");
    }

    #[test]
    fn the_spawn_area_refuses_solid_liquid_and_plates_above() {
        // `Spawn_IsAreaValidSpawn` (`Player.cs:38289-38337`): the 3×3 above the
        // floor cell (100, 120) is air on the ground world → valid.
        let mut w = ground_world();
        assert!(spawn_is_area_valid_spawn(&w, 100, 120));
        // A solid block in the column refuses.
        let i = w.index(100, 118);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!spawn_is_area_valid_spawn(&w, 100, 120), "solid above refuses");
        // Clear it, add liquid → refuses.
        w.tiles[i] = Tile::default();
        let i = w.index(101, 119);
        w.tiles[i].liquid = 100;
        assert!(!spawn_is_area_valid_spawn(&w, 100, 120), "liquid refuses");
    }

    #[test]
    fn the_spawn_position_descends_to_the_floor() {
        // `Spawn_GetPositionAtSpawn` + `Spawn_DescendFromDefaultSpace`
        // (`Player.cs:38071-38152`, `:38166-38242`): a spawn cell in the air
        // above the ground descends to the floor row (120), no move flag.
        let w = ground_world();
        let (fx, fy, moved) = spawn_get_position_at_spawn(&w, 100, 100);
        assert_eq!((fx, fy), (100, 120), "descends to the dirt floor");
        assert!(!moved, "the original cell was a valid area (air above floor)");
        // Spawn_SetPosition centres the feet on the cell top.
        let (px, py) = spawn_set_position(fx, fy, WIDTH, HEIGHT);
        assert_eq!(px, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5);
        assert_eq!(py, 120.0 * TILE_PX - HEIGHT);
    }

    // ---- spawn_recall ------------------------------------------------------

    #[test]
    fn the_recall_spawn_lands_at_the_world_spawn_with_60_tick_immunity() {
        // `Spawn(RecallFromItem)` (`Player.cs:37882-38058`): no bed → the world
        // spawn; immune 60 (NOT the revive 180); velocity zero; fall reset; a
        // living recaller is NOT healed.
        let mut app = rig(RECALL_POTION, 5);
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 40;
            p.max_hp = 200;
            p.vx = 3.0;
            p.vy = -4.0;
            p.immune = false;
            p.immune_time = 0;
            // `:37990-37994` — the advanced-shadow count + the social-shadow
            // ring start dirty; spawn_recall resets + shifts them 3x.
            p.available_advanced_shadows_count = 12;
            p.facing = 1;
            p.shadow_direction_1 = 9;
            p.shadow_direction_prev = 7;
            p.shadow_count = 0;
            p.shadow_pos = [
                Vec2::new(1.0, 2.0),
                Vec2::new(3.0, 4.0),
                Vec2::new(5.0, 6.0),
            ];
            // `:37904` StopVanityActions — StopPettingAnimal + SitUp +
            // StopSleeping.
            p.petting.is_petting = true;
            p.sitting = true;
            p.sleeping = true;
        }
        let prev_before = {
            let p = app.player.as_ref().unwrap();
            (p.prev_x, p.prev_y)
        };
        // `:37909-37912` Main.cameraX/Y = 0f before FindSpawn.
        app.camera_state.camera_x = 3.0;
        app.camera_state.camera_y = -2.0;
        spawn_recall(&mut app);
        assert_eq!(
            (app.camera_state.camera_x, app.camera_state.camera_y),
            (0.0, 0.0),
            "Main.cameraX/cameraY zeroed (:37909-37912)"
        );
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "world spawn X");
        assert_eq!(p.y, 120.0 * TILE_PX - HEIGHT, "world spawn feet");
        assert_eq!(p.hp, 40, "a living recaller keeps its life (no revive heal)");
        assert_eq!(p.immune_time, 60, "the RecallFromItem 60-tick arm");
        assert!(p.immune, "Spawn sets immune");
        assert!(p.immune_no_blink, "!hostile → immuneNoBlink");
        assert_eq!((p.vx, p.vy), (0.0, 0.0), "velocity zeroed");
        assert_eq!(p.fall_start2, (p.y / TILE_PX) as i32, "ResetFallDamage");
        assert_eq!(p.old_x, p.x, "oldPosition.X = position.X (:37995)");
        assert_eq!(p.old_y, p.y - 1.0, "oldPosition = position + (0,-1)");
        assert_eq!(
            (p.prev_x, p.prev_y),
            (prev_before.0, prev_before.1),
            "prev_x/prev_y (PressurePlateHelper.PlayerLastPosition) untouched"
        );
        assert!(!p.wet, "wet cleared");
        assert!(!p.petting.is_petting, "StopPettingAnimal (:37904)");
        assert!(!p.sitting, "SitUp (:37904)");
        assert!(!p.sleeping, "StopSleeping (:37904)");
        // `:37990-37994` — ResetAdvancedShadows + 3x UpdateSocialShadow
        // (`Player.cs:16685-16713`): the 3 shifts land the new position in
        // `shadow_pos[0]`, shift old [0] → [1], old [1] → [2], and reset the
        // ring cursor; the facing history settles on the live facing.
        assert_eq!(p.available_advanced_shadows_count, 0, "ResetAdvancedShadows");
        assert_eq!(p.shadow_count, 0, "three shifts wrap the 0..3 cursor");
        assert_eq!(p.shadow_pos[0], Vec2::new(p.x, p.y + p.gfx_off_y));
        assert_eq!(p.shadow_pos[1], Vec2::new(1.0, 2.0), "old shadow_pos[0]");
        assert_eq!(p.shadow_pos[2], Vec2::new(3.0, 4.0), "old shadow_pos[1]");
        assert_eq!(p.shadow_direction_1, 1);
        assert_eq!(p.shadow_direction_prev, 1);
    }

    #[test]
    fn the_recall_spawn_prefers_a_valid_bed() {
        // `Spawn`'s bed path (`Player.cs:37969-37973`): a valid bed spawn
        // overrides the world spawn (Spawn_SetPosition, no descend). The room
        // is the furnished-room fixture (`build_furnished_room(60, 100, 12,
        // 9)`); its furniture row (107) carries chair/table/torch/door at
        // columns 61..64. Gate V3: the bed goes at column 67 — clear of the
        // door (10, solid-non-top) at 64, which would otherwise sit inside
        // the bed's 3x3 obstruction box (`CheckSpawn`, `Player.cs:55256-
        // 55293`) and refuse the spawn. The spawn cell (67, 108) is the floor
        // row; the bed tile above is (67, 107).
        let mut app = rig(RECALL_POTION, 5);
        crate::test_world_helpers::build_furnished_room(&mut app.world, 60, 100, 12, 9);
        let i = app.world.index(67, 107);
        app.world.tiles[i] = Tile { kind: 79, frame_x: 0, frame_y: 0, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.bed_spawn = Some((67, 108));
        assert!(
            bed_spawn_valid(&app.world, 67, 108).is_ok(),
            "the bed validates through CheckSpawn's room check"
        );
        spawn_recall(&mut app);
        assert_eq!(
            app.world.bed_spawn,
            Some((67, 108)),
            "the valid bed record is kept"
        );
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 67.0 * TILE_PX + 8.0 - WIDTH * 0.5, "bed spawn X");
        assert_eq!(p.y, 108.0 * TILE_PX - HEIGHT, "bed spawn feet");
    }

    #[test]
    fn a_failed_bed_check_keeps_the_saved_bed_for_the_next_spawn() {
        // `Player.cs:37918-37923`: FindSpawn reads the persistent spX/spY into
        // the transient SpawnX/SpawnY and a failed CheckSpawn clears only the
        // transient pair (SpawnX = SpawnY = -1); the persistent arrays stay,
        // and FindSpawn (`:55315-55332`) re-reads them on every Spawn. The
        // port's persistent record is `World::bed_spawn`.
        let mut app = rig(RECALL_POTION, 5);
        app.world.bed_spawn = Some((67, 108)); // no bed tile yet → CheckSpawn fails
        assert!(
            bed_spawn_valid(&app.world, 67, 108).is_err(),
            "the bed cell has no bed tile"
        );
        spawn_recall(&mut app);
        assert_eq!(
            app.world.bed_spawn,
            Some((67, 108)),
            "one failed CheckSpawn does not delete the saved bed"
        );
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            p.x,
            100.0 * TILE_PX + 8.0 - WIDTH * 0.5,
            "a refused bed falls back to the world spawn for this Spawn"
        );
        // Build the valid room + bed at the same cell: the NEXT Spawn retries
        // the check and lands on the retained bed.
        crate::test_world_helpers::build_furnished_room(&mut app.world, 60, 100, 12, 9);
        let i = app.world.index(67, 107);
        app.world.tiles[i] = Tile { kind: 79, frame_x: 0, frame_y: 0, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        assert!(
            bed_spawn_valid(&app.world, 67, 108).is_ok(),
            "the bed now validates"
        );
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 67.0 * TILE_PX + 8.0 - WIDTH * 0.5, "retained bed retried");
        assert_eq!(p.y, 108.0 * TILE_PX - HEIGHT, "bed spawn feet");
    }

    #[test]
    fn the_recall_world_spawn_uses_the_live_player_size() {
        // `Player.Spawn_SetPosition` (`Player.cs:38339-38343`) reads the live
        // `width`/`height` (`Entity.cs:126`/`:162`; `ResizeHitbox`
        // `:29450-29465` grows the box on a mount/stool), not the base
        // `WIDTH`/`HEIGHT` constants.
        let mut app = rig(RECALL_POTION, 5);
        {
            let p = app.player.as_mut().unwrap();
            p.width = 24.0;
            p.height = 62.0; // 42 + heightBoost 20
        }
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - 24.0 * 0.5, "live width");
        assert_eq!(p.y, 120.0 * TILE_PX - 62.0, "live height");
        // The team arm and the bed arm ride the same live width/height
        // (`Spawn_SetPosition`).
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        app.world.extra_spawn_points = vec![(100, 120)];
        app.player.as_mut().unwrap().team = 0;
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - 24.0 * 0.5, "team arm live width");
        assert_eq!(p.y, 120.0 * TILE_PX - 62.0, "team arm live height");
        crate::test_world_helpers::build_furnished_room(&mut app.world, 60, 100, 12, 9);
        let i = app.world.index(67, 107);
        app.world.tiles[i] = Tile { kind: 79, frame_x: 0, frame_y: 0, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.bed_spawn = Some((67, 108));
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 67.0 * TILE_PX + 8.0 - 24.0 * 0.5, "bed arm live width");
        assert_eq!(p.y, 108.0 * TILE_PX - 62.0, "bed arm live height");
    }

    #[test]
    fn the_recall_revive_pool_uses_the_larger_life_cap() {
        // `Player.cs:37946-37953`: pool = max(statLifeMax, statLifeMax2) =
        // max(max_hp, stat_life_max2); statLife = 100; if (pool / 2 > 100)
        // statLife = pool / 2.
        let mut app = rig(RECALL_POTION, 5);
        {
            let p = app.player.as_mut().unwrap();
            p.max_hp = 300;
            p.stat_life_max2 = 360;
            p.hp = 0;
            p.breath = 0;
        }
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 180, "max(300, 360) / 2 = 180, not the 100 floor");
        assert_eq!(p.breath, crate::player::BREATH_MAX, "breath refilled");
    }

    #[test]
    fn the_recall_spawn_raises_map_time_rearms_max_q_and_resets_lava_opacity() {
        // `Player.cs:37913-37916` `if (Main.mapTime < 5) Main.mapTime = 5;`,
        // `:37917` `instantBGTransitionCounter = 10`, `:37924` `Main.maxQ = true`,
        // `:37938` `lavaOpacity = 1f`.
        let mut app = rig(RECALL_POTION, 5);
        let map = crate::map::WorldMap::new(&app.world);
        assert_eq!(map.map_time(), 0, "fresh map starts at 0");
        app.map = Some(map);
        {
            let p = app.player.as_mut().unwrap();
            p.frame_state.lava_opacity = 0.4;
        }
        spawn_recall(&mut app);
        assert_eq!(app.map.as_ref().unwrap().map_time(), 5, "mapTime floored to 5");
        assert_eq!(app.bg_instant, 10, "instantBGTransitionCounter = 10");
        assert!(app.gfx_quality.max_q_armed(), "Main.maxQ = true");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.frame_state.lava_opacity, 1.0, "lavaOpacity = 1f");
    }

    /// W4-c46 — `Player.Spawn_SetPositionAtTeamSpawn` (`Player.cs:38345-38363`)
    /// + `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`
    /// (`ExtraSpawnPointManager.cs:18-38`): the team-based-spawns-seed arm of
    /// the recall position pick. The seed gate, the team-index bounds (team 0
    /// IS valid — `GenerateExtraSpawns` stamps `[0]` with the world spawn,
    /// `:101`), the floor descend, and the bed-first precedence. Written NOT
    /// run (code-only mode).
    #[test]
    fn w4_c46_the_team_spawn_anchor_feeds_the_recall_pick() {
        // No seed → None even with anchors + a team.
        let mut app = rig(RECALL_POTION, 5);
        app.world.extra_spawn_points = vec![(100, 120), (40, 100)];
        app.player.as_mut().unwrap().team = 1;
        assert!(spawn_set_position_at_team_spawn(&mut app).is_none(), "the seed gate");
        // The seed on, team 1 → the second anchor (40, 100) descends to the
        // floor row 120 (the air above is a valid area, no move flag).
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        let pos = spawn_set_position_at_team_spawn(&mut app).expect("the team anchor");
        assert_eq!(pos.0, 40.0 * TILE_PX + 8.0 - WIDTH * 0.5);
        assert_eq!(pos.1, 120.0 * TILE_PX - HEIGHT);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), pos, "the position lands on the player");
        // Team out of bounds → None (the manager's `:25` refusal).
        app.player.as_mut().unwrap().team = 2;
        assert!(spawn_set_position_at_team_spawn(&mut app).is_none(), "team >= len");
        app.player.as_mut().unwrap().team = -1;
        assert!(spawn_set_position_at_team_spawn(&mut app).is_none(), "team < 0");
        // Team 0 is a VALID index (the world-spawn stamp).
        app.player.as_mut().unwrap().team = 0;
        let pos = spawn_set_position_at_team_spawn(&mut app).expect("team 0 is valid");
        assert_eq!(pos.0, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5);
        // The full recall pick: the bed wins over the team anchor
        // (`Player.cs:37969-37977` — SpawnX >= 0 first).
        crate::test_world_helpers::build_furnished_room(&mut app.world, 60, 100, 12, 9);
        let i = app.world.index(67, 107);
        app.world.tiles[i] = Tile { kind: 79, frame_x: 0, frame_y: 0, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.bed_spawn = Some((67, 108));
        app.player.as_mut().unwrap().team = 1;
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 67.0 * TILE_PX + 8.0 - WIDTH * 0.5, "the bed wins");
        // No bed → the recall lands on the team anchor, not the world spawn.
        app.world.bed_spawn = None;
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 40.0 * TILE_PX + 8.0 - WIDTH * 0.5, "the team anchor wins");
        assert_eq!(p.y, 120.0 * TILE_PX - HEIGHT);
    }

    // ---- the mirror arm ----------------------------------------------------

    #[test]
    fn the_mirror_teleports_at_half_use_time_without_consuming() {
        // `Player.cs:43386-43409`: the mirror fires at itemTime == useTime/2
        // (90/2 = 45), keeps the stack, and keeps the 60-tick spawn immunity
        // (NO immune save/restore — the mirror/recall difference).
        let mut app = rig(50, 1);
        press(&mut app);
        recall_item_check(&mut app, true); // start tick: ApplyItemTime(90)
        assert!(app.swing > 0.0, "the swing started");
        assert_eq!(ticks_of(app.item_time), 90, "ApplyItemTime set useTime");
        // Tick to the teleport (itemTime 90 → 45 takes 45 ticks).
        for _ in 0..45 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "teleported to spawn");
        assert_eq!(p.immune_time, 60, "the mirror KEEPS the spawn immunity");
        assert_eq!(app.inventory[app.selected].count, 1, "the mirror is not consumed");
        assert_eq!(app.inventory[app.selected].kind, 50, "the mirror stays");
    }

    #[test]
    fn the_ice_mirror_rides_the_same_arm() {
        // `Player.cs:43386`: 3199 is in the shared block — identical behaviour.
        let mut app = rig(3199, 1);
        press(&mut app);
        recall_item_check(&mut app, true);
        for _ in 0..45 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "ice mirror teleports");
        assert_eq!(app.inventory[app.selected].count, 1, "not consumed");
        assert_eq!(p.immune_time, 60, "keeps the immunity");
    }

    #[test]
    fn the_recall_start_is_cursor_gated_but_the_live_swing_arm_is_not() {
        // `Player.cs:43143` (`controlUseItem` is cleared over the HUD / open
        // map / minimap hover) gates only the use START; the per-tick arm runs
        // while `itemAnimation > 0` (`:43224`/`:43246` decay unconditionally,
        // `:43386`/`:43517`/`:43551` check `itemAnimation > 0` only).
        let mut app = rig(50, 1);
        app.mouse_pos = Vec2::new(-10.0, -10.0); // off-screen → cursor blocked
        press(&mut app);
        assert!(
            !recall_item_check(&mut app, true),
            "a cursor-blocked press does not start the swing"
        );
        assert_eq!(ticks_of(app.swing), 0, "no swing armed");
        // Start in the play field, then block the cursor mid-swing: the live
        // swing still reaches its half-useTime teleport.
        app.mouse_pos = Vec2::new(640.0, 360.0);
        press(&mut app);
        assert!(recall_item_check(&mut app, true), "unblocked press arms");
        app.mouse_pos = Vec2::new(-10.0, -10.0);
        for _ in 0..45 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            p.x,
            100.0 * TILE_PX + 8.0 - WIDTH * 0.5,
            "the live swing arm teleported despite the blocked cursor"
        );
    }

    // ---- the recall arm ----------------------------------------------------

    #[test]
    fn the_recall_teleports_at_twenty_ticks_consumes_and_restores_immunity() {
        // `Player.cs:43517-43550`: the recall fires at the HARDCODED itemTime
        // == 20 (not useTime/2 = 15), consumes one, and RESTORES the pre-spawn
        // immune/immuneTime (no net i-frames).
        let mut app = rig(RECALL_POTION, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.immune = true;
            p.immune_time = 12; // a pre-existing hurt cooldown
        }
        press(&mut app);
        recall_item_check(&mut app, true); // start: ApplyItemTime(30) + Item3 + 10 dust
        assert_eq!(ticks_of(app.item_time), 30, "ApplyItemTime set useTime 30");
        // itemTime 30 → 20 takes 10 ticks.
        for _ in 0..10 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "teleported to spawn");
        assert_eq!(p.immune_time, 12, "the recall RESTORES the saved immuneTime");
        assert!(p.immune, "the saved immune flag restored");
        assert_eq!(app.inventory[app.selected].count, 2, "one potion consumed");
    }

    #[test]
    fn the_recall_does_not_fire_at_use_time_over_two() {
        // The hardcoded 20 vs useTime/2 = 15: at tick 9 (itemTime 21) the
        // recall has NOT teleported yet — it waits for itemTime 20 (tick 10).
        // This pins the mirror/recall timing difference: the recall is FASTER
        // (10 ticks) than half its useTime (15).
        let mut app = rig(RECALL_POTION, 3);
        let start_x = app.player.as_ref().unwrap().x;
        press(&mut app);
        recall_item_check(&mut app, true);
        for _ in 0..9 {
            tick(&mut app);
        }
        assert_eq!(app.player.as_ref().unwrap().x, start_x, "not yet at tick 9");
        tick(&mut app); // tick 10 → itemTime 20
        assert_ne!(app.player.as_ref().unwrap().x, start_x, "fires at itemTime 20");
    }

    // ---- the conch / shellphone / teleportation-potion arms (A09-0030) -----

    #[test]
    fn a09_0030_shellphone_spawn_arm_teleports_at_half_use_time() {
        // `Player.cs:43476-43516`: Shellphone Spawn 5359 starts at
        // ItemTimeIsZero (`ApplyItemTime(90)`), teleports at
        // `itemTime == useTime / 2` (45) via `Shellphone_Spawn` (`:56891-56908`,
        // style 11, no consume), and its `TeleportEffect` pair drains on the
        // same tick.
        let mut app = rig(SHELLPHONE_SPAWN, 1);
        press(&mut app);
        assert!(recall_item_check(&mut app, true), "the 5359 arm starts");
        assert_eq!(ticks_of(app.item_time), 90, "ApplyItemTime(90)");
        for _ in 0..44 {
            tick(&mut app);
        }
        assert_eq!(
            app.player.as_ref().unwrap().x,
            60.0 * TILE_PX,
            "not before itemTime 45"
        );
        tick(&mut app); // 45th tick → itemTime 45
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "spawn X");
        assert_eq!(p.y, 120.0 * TILE_PX - HEIGHT, "spawn Y");
        assert_eq!((p.vx, p.vy), (0.0, 0.0), "velocity zeroed (`:56902`)");
        assert_eq!(app.inventory[app.selected].count, 1, "5359 is not consumed");
        assert!(
            app.player.as_mut().unwrap().take_teleport_effect().is_none(),
            "the style-11 effect pair drained on the fire tick"
        );
    }

    #[test]
    fn a09_0030_conch_arms_fire_at_half_use_time() {
        // `Player.cs:43410-43441` (Magic Conch 4263 / Shellphone Ocean 5360)
        // and `:43443-43475` (Demon Conch 4819 / Shellphone Hell 5361): the
        // arm runs `MagicConch()` / `DemonConch()` at `itemTime ==
        // useTime / 2` (45). Both methods zero the velocity (the no-spot
        // fallback leaves `vy = 0.001`), which pins the fire tick without
        // depending on the scan's landing cell.
        for kind in [4263u16, 5360, 4819, 5361] {
            let mut app = rig(kind, 1);
            {
                let p = app.player.as_mut().unwrap();
                p.vx = 5.0;
                p.vy = -2.0;
            }
            press(&mut app);
            assert!(recall_item_check(&mut app, true), "{kind} starts");
            assert_eq!(ticks_of(app.item_time), 90, "{kind}: ApplyItemTime(90)");
            for _ in 0..44 {
                tick(&mut app);
                assert_eq!(
                    app.player.as_ref().unwrap().vx,
                    5.0,
                    "{kind}: not before itemTime 45"
                );
            }
            tick(&mut app); // 45th tick → itemTime 45
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.vx, 0.0, "{kind}: the conch method ran");
            assert!(
                p.vy == 0.0 || p.vy == 0.001,
                "{kind}: success (0) or no-spot fallback (0.001), got {}",
                p.vy
            );
            assert_eq!(app.inventory[app.selected].count, 1, "{kind} not consumed");
            assert!(
                app.player.as_mut().unwrap().take_teleport_effect().is_none(),
                "{kind}: the teleport effect pair drained"
            );
        }
    }

    #[test]
    fn a09_0030_teleportation_potion_arm_fires_at_item_time_two_and_consumes() {
        // `Player.cs:43583-43604`: Teleportation Potion 2351 has useTime 17,
        // fires at the HARDCODED `itemTime == 2` (tick 15) via
        // `TeleportationPotion()` (`:56992-57031`, style 2), then decrements
        // `item.stack` (`:43599-43602`).
        let mut app = rig(TELEPORTATION_POTION, 3);
        let mut w = World::new("recall_wide".into(), 400, 200);
        for x in 0..400 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.spawn_x = 100;
        w.spawn_y = 120;
        w.compute_column_surface();
        app.world = w;
        let start_x = app.player.as_ref().unwrap().x;
        {
            let p = app.player.as_mut().unwrap();
            p.vx = 5.0;
            p.vy = -2.0;
        }
        press(&mut app);
        assert!(recall_item_check(&mut app, true), "the 2351 arm starts");
        assert_eq!(ticks_of(app.item_time), 17, "ApplyItemTime(17)");
        for _ in 0..14 {
            tick(&mut app);
            assert_eq!(app.player.as_ref().unwrap().vx, 5.0, "not before itemTime 2");
            assert_eq!(app.inventory[app.selected].count, 3, "not consumed yet");
        }
        tick(&mut app); // 15th tick → itemTime 2
        let p = app.player.as_ref().unwrap();
        assert_ne!(p.x, start_x, "the potion teleported across the map");
        assert_eq!(p.y, 120.0 * TILE_PX - HEIGHT, "landed on the floor top");
        assert_eq!((p.vx, p.vy), (0.0, 0.0), "velocity zeroed");
        assert_eq!(app.inventory[app.selected].count, 2, "one potion consumed");
        assert!(
            app.player.as_mut().unwrap().take_teleport_effect().is_none(),
            "the style-2 effect pair drained"
        );
    }

    #[test]
    fn a09_0030_request_teleport_kind_map_and_client_send_site() {
        // `NetMessage.cs:1152-1154`: the `73 RequestTeleport` kind byte per
        // item — 0 teleportation potion, 1 magic conch, 2 demon conch,
        // 3 shellphone spawn (`Player.cs:43439` / `:43472` / `:43513` /
        // `:43597`).
        assert_eq!(teleport_request_kind(TELEPORTATION_POTION), Some(0));
        assert_eq!(teleport_request_kind(4263), Some(1));
        assert_eq!(teleport_request_kind(5360), Some(1));
        assert_eq!(teleport_request_kind(4819), Some(2));
        assert_eq!(teleport_request_kind(5361), Some(2));
        assert_eq!(teleport_request_kind(SHELLPHONE_SPAWN), Some(3));
        assert_eq!(teleport_request_kind(RECALL_POTION), None);
        assert!(is_recall_cluster(2351) && is_recall_cluster(4263) && is_recall_cluster(5360));
        assert!(is_recall_cluster(4819) && is_recall_cluster(5361) && is_recall_cluster(5359));
        // The netMode 1 client branch actually sends `C2s::RequestTeleport`
        // (a live socket is not available in a unit test, so the send site is
        // source-scanned like the other net-event witnesses).
        let src = include_str!("recall_teleport.rs");
        assert!(
            src.contains("client.send(&crate::net::C2s::RequestTeleport(crate::net::RequestTeleport {"),
            "the client `73` send site is present"
        );
        assert!(
            src.contains("if let crate::app::NetRole::Client(client) = &app.net"),
            "the send is gated on the client role (netMode 1)"
        );
    }

    /// A09-0189 / `Player.cs:37926-37929` + `:37854`: `Spawn(RecallFromItem)`
    /// sends `12 PlayerSpawn` (the FindSpawn/CheckSpawn bed pair or `-1/-1`,
    /// live respawn timer/deaths/team, context 2) and the Potion of Return
    /// spawn leg pushes an immediate `13 PlayerState`.
    #[test]
    fn a09_0189_recall_spawn_sends_12_and_potion_of_return_pushes_13() {
        let mut app = rig(RECALL_POTION, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.respawn_timer = 0;
            p.deaths_pve = 3;
            p.deaths_pvp = 1;
            p.team = 2;
        }
        app.local_id = 7;
        // No bed: FindSpawn/CheckSpawn leave the `-1/-1` pair (`:37918-37923`).
        assert_eq!(app.world.bed_spawn, None);
        let body = player_spawn_12_body(&app, None, 2).expect("a live local player");
        assert_eq!(body.player_id, 7);
        assert_eq!(
            (body.x, body.y),
            (-1, -1),
            "no bed -> -1/-1 (Spawn_SetPositionAtWorldSpawn)"
        );
        assert_eq!(body.respawn_timer, 0);
        assert_eq!((body.deaths_pve, body.deaths_pvp), (3, 1));
        assert_eq!(body.team, 2);
        assert_eq!(body.spawn_context, 2, "PlayerSpawnContext.RecallFromItem = 2");
        // A valid bed goes out as the tile pair the receiver reads
        // (`NetMessage.cs:443-444`, `MessageBuffer.cs:956-957`).
        let bedded = player_spawn_12_body(&app, Some((67, 108)), 2).unwrap();
        assert_eq!((bedded.x, bedded.y), (67, 108));
        // The send sites (a live socket is not available in a unit test, so
        // they are source-scanned like the `73` witness above).
        let src = include_str!("recall_teleport.rs");
        let spawn_fn = {
            let a = src.find("pub(crate) fn spawn_recall(app: &mut App) {").unwrap();
            let b = src.find("fn do_potion_of_return_teleport(app: &mut App) {").unwrap();
            &src[a..b]
        };
        assert!(
            spawn_fn.contains("send_player_spawn_12(app, bed, 2);"),
            "Spawn sends 12 PlayerSpawn with RecallFromItem (2)"
        );
        let por_fn = {
            let a = src.find("fn do_potion_of_return_teleport(app: &mut App) {").unwrap();
            let b = src
                .find("pub(crate) fn do_potion_of_return_return_to_original_use_position")
                .unwrap();
            &src[a..b]
        };
        let send_at = por_fn
            .find("app.send_player_state_13_now();")
            .expect("DoPotionOfReturn pushes 13 PlayerState");
        let restore_at = por_fn
            .find("p.immune = was_immune;")
            .expect("immune restore stays in the leg");
        assert!(
            send_at < restore_at,
            "SendData(13) runs before the immune restore (`Player.cs:37854-37856`)"
        );
        assert!(
            src.contains("client.send(&crate::net::C2s::PlayerSpawn(msg))"),
            "the client 12 send site is present"
        );
        assert!(
            src.contains("server.broadcast(&crate::net::S2c::PlayerSpawn(msg))"),
            "the host 12 relay is present"
        );
    }

    /// C0919 — `NetMessage.cs:446-447`: the death counters are written as
    /// unchecked `(short)` casts, wrapping two's-complement instead of
    /// saturating at `i16::MAX`.
    #[test]
    fn a5_c0919_player_spawn_12_deaths_wrap_as_short() {
        let mut app = rig(RECALL_POTION, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.deaths_pve = 32768;
            p.deaths_pvp = 40000;
        }
        let body = player_spawn_12_body(&app, None, 2).expect("live local player");
        assert_eq!(body.deaths_pve, -32768, "32768 wraps to -32768");
        assert_eq!(body.deaths_pvp, -25536, "40000 wraps to -25536");
        {
            let p = app.player.as_mut().unwrap();
            p.deaths_pve = 32767;
            p.deaths_pvp = 65536 + 5;
        }
        let body = player_spawn_12_body(&app, None, 2).unwrap();
        assert_eq!(body.deaths_pve, 32767, "in-range value unchanged");
        assert_eq!(body.deaths_pvp, 5, "65541 wraps to 5");
    }

    // ---- the return arm ----------------------------------------------------

    #[test]
    fn the_potion_of_return_records_the_comeback_point_and_consumes() {
        // `Player.cs:43551-43582` + `:37845-37857`: the 4870 arm teleports at
        // itemTime 20, records the use position + the post-spawn home position,
        // restores immune, and consumes one.
        let mut app = rig(POTION_OF_RETURN, 2);
        let use_bottom = {
            let p = app.player.as_ref().unwrap();
            (p.x + p.width * 0.5, p.y + p.height)
        };
        {
            let p = app.player.as_mut().unwrap();
            p.immune = false;
            p.immune_time = 7;
        }
        press(&mut app);
        recall_item_check(&mut app, true);
        for _ in 0..10 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.x, 100.0 * TILE_PX + 8.0 - WIDTH * 0.5, "teleported to spawn");
        assert_eq!(
            p.potion_of_return_original_use_position,
            Some(use_bottom),
            "the use position recorded"
        );
        assert_eq!(
            p.potion_of_return_home_position,
            Some((p.x + p.width * 0.5, p.y + p.height)),
            "the post-spawn home position recorded"
        );
        assert_eq!(p.immune_time, 7, "immune restored");
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
    }

    /// A09-0036 — `Player.DoPotionOfReturnReturnToOriginalUsePosition`
    /// (`Player.cs:37859-37870`): the RETURN leg teleports to
    /// `original + Size * (-0.5, -1)` with style 8, clears both comeback
    /// fields, drains the `Teleport` effect pair and sends `65` (kind 0,
    /// style 8) through the shared helper (SP no-op).
    #[test]
    fn a09_0036_potion_return_return_leg_teleports_back_and_clears() {
        let mut app = rig(POTION_OF_RETURN, 1);
        // The use happened at the bottom (640, 1600) of a 20×42 box whose
        // top-left is (630, 1558).
        let original = (630.0 + WIDTH * 0.5, 1558.0 + HEIGHT);
        let home = (100.0 * TILE_PX + 8.0, 120.0 * TILE_PX);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 100.0 * TILE_PX;
            p.y = 100.0 * TILE_PX;
            p.potion_of_return_original_use_position = Some(original);
            p.potion_of_return_home_position = Some(home);
        }
        do_potion_of_return_return_to_original_use_position(&mut app);
        let (x, y) = {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.x, p.y), (630.0, 1558.0), "original + Size * (-0.5, -1)");
            assert_eq!(p.potion_of_return_original_use_position, None, "use pos cleared");
            assert_eq!(p.potion_of_return_home_position, None, "home pos cleared");
            assert_eq!(p.teleport_style_id, 8, "Teleport(newPos, 8)");
            assert_eq!(p.teleport_time, 1.0, "teleportTime = 1 (`:37837`)");
            (p.x, p.y)
        };
        assert!(
            app.player.as_mut().unwrap().take_teleport_effect().is_none(),
            "the style-8 effect pair drained on the return tick"
        );
        // No recorded original use position → the C# `if (HasValue)` no-ops.
        do_potion_of_return_return_to_original_use_position(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (x, y), "no comeback point → no teleport");
        // The 65 send site (`:37866`, kind 0, style 8) rides the shared helper
        // (source scan: no live socket in a unit test), and the sim right-press
        // chain invokes the gate interaction.
        let src = include_str!("recall_teleport.rs");
        assert!(src.contains("app.send_player_teleport_65(new_pos.x, new_pos.y, 8, 0, None);"));
        let editing = include_str!("world_sim/editing.rs");
        assert!(
            editing.contains("world_sim::smart_interact::try_interact_potion_gate("),
            "the return-gate interaction is wired into the right-press chain"
        );
    }

    // ---- RNG witnesses (cloned UnifiedRandom, full-state compare) ----------

    /// Replay the mirror arm's cited `UpdatePlayers` draws on a clone: the
    /// per-tick `Next(2)` gate (every tick the swing runs) + the six
    /// `Dust.NewDust` default-block draws per spawned dust (`Dust.cs:177-182`,
    /// `:197`: Next(w-4), Next(h-4), Next(-20,21)×2, Next(3), Next(-20,21)),
    /// then the teleport's 70+70 burst draws. The pool is empty and the cull
    /// rect covers the player, so every NewDust spawns (no pressure-band draws
    /// below maxDustToDraw*0.5). Type 15 hits no tweak/ChildSafety arm.
    fn mirror_expected_draws(rng: &mut UnifiedRandom, gate_ticks: usize, w: i32, h: i32) {
        // The per-tick gates BEFORE the teleport tick (the start tick's gate
        // included). Each gate Next(2); on 0 the six NewDust draws.
        for _ in 0..gate_ticks {
            if rng.next_max(2) == 0 {
                new_dust_six(rng, w, h);
            }
        }
        // The teleport tick: its own gate, then 70 + 70 burst dusts (no gate
        // draw skipped — the gate runs every tick including the teleport one).
        if rng.next_max(2) == 0 {
            new_dust_six(rng, w, h);
        }
        for _ in 0..140 {
            new_dust_six(rng, w, h);
        }
    }

    /// The six `Dust.NewDust` default-block draws (`Dust.cs:177-182`, `:197`),
    /// in order, for a spawned type-15 dust (no pressure band, no ChildSafety,
    /// no per-type tweak).
    fn new_dust_six(rng: &mut UnifiedRandom, w: i32, h: i32) {
        let nw = w.max(5);
        let nh = h.max(5);
        rng.next_max(nw - 4); // position.X
        rng.next_max(nh - 4); // position.Y
        rng.next_range(-20, 21); // velocity.X
        rng.next_range(-20, 21); // velocity.Y
        rng.next_max(3); // frame.Y
        rng.next_range(-20, 21); // scale
    }

    #[test]
    fn the_mirror_arm_draws_ride_the_update_players_stream_in_order() {
        // The mirror's per-tick Next(2) gate + the NewDust internals + the
        // 70+70 teleport bursts all ride UpdatePlayers in C# order. Mirror the
        // cited draws on a CLONE and compare the full stream state. Audio is
        // muted (rig) so the use-start Item6 draws nothing on this stream.
        let mut app = rig(50, 1);
        let seed = 12345;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut oracle = UnifiedRandom::new(seed);
        let (w, h) = (WIDTH as i32, HEIGHT as i32);
        press(&mut app);
        recall_item_check(&mut app, true); // start tick gate
        // The start tick + 44 more gates before the teleport tick (45 total
        // pre-teleport gates), then the teleport tick's gate + 140 bursts.
        for _ in 0..44 {
            tick(&mut app);
        }
        tick(&mut app); // the teleport tick
        mirror_expected_draws(&mut oracle, 45, w, h);
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &oracle,
            "the mirror arm's draws match the cited C# order on the clone"
        );
    }

    #[test]
    fn the_recall_bursts_draw_six_per_dust_in_order() {
        // The recall: 10 start dusts + 70 + 70 teleport dusts = 150 NewDust
        // calls, each six draws, on UpdatePlayers (audio muted → the Item3 /
        // Item6 cues draw nothing here). No per-tick gate (the recall has none).
        let mut app = rig(RECALL_POTION, 3);
        let seed = 987;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut oracle = UnifiedRandom::new(seed);
        let (w, h) = (WIDTH as i32, HEIGHT as i32);
        press(&mut app);
        recall_item_check(&mut app, true); // start: 10 dusts
        for _ in 0..10 {
            tick(&mut app); // tick 10: teleport, 70 + 70 dusts
        }
        for _ in 0..150 {
            new_dust_six(&mut oracle, w, h);
        }
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &oracle,
            "the recall's 150 dusts draw 6 each in C# order"
        );
    }

    #[test]
    fn the_recall_dust_boxes_use_the_live_player_size() {
        // `Player.cs:43525`/`:43533`/`:43543`/`:43559`/`:43567`/`:43575`:
        // `Dust.NewDust(position, width, height, ...)` passes the live
        // `Entity.width`/`height` (ResizeHitbox on a mount/stool: here 24×62).
        let mut app = rig(RECALL_POTION, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.width = 24.0;
            p.height = 62.0;
        }
        let seed = 4242;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut oracle = UnifiedRandom::new(seed);
        press(&mut app);
        recall_item_check(&mut app, true); // start: 10 dusts
        for _ in 0..10 {
            tick(&mut app); // tick 10: teleport, 70 + 70 dusts
        }
        for _ in 0..150 {
            new_dust_six(&mut oracle, 24, 62);
        }
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &oracle,
            "the 150 recall dusts roll the live 24×62 box"
        );
    }

    #[test]
    fn a5_c0429_conch_swirl_dust_draws_ride_update_players_in_order() {
        // `Player.cs:43410-43426` / `:43443-43459`: every swing tick of the
        // Magic/Ocean Conch (4263/5360) and Demon/Hell Conch (4819/5361)
        // rolls two `Main.rand.Next(3)` gates BEFORE the timer legs; each 0
        // spawns one `NewDustPerfect(Bottom + vector, dustWater()/35)` whose
        // six NewDust default-block draws ride the same UpdatePlayers stream.
        for kind in [4263u16, 4819] {
            let mut app = rig(kind, 1);
            let dust_type = if kind == 4263 {
                tr_core::particles::dust_water(app.water_style() as i32)
            } else {
                35
            };
            let seed = 20260429;
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
            let mut oracle = UnifiedRandom::new(seed);
            let mut spawned = 0usize;
            press(&mut app);
            recall_item_check(&mut app, true); // start tick: swirl + ApplyItemTime(90)
            for _ in 0..44 {
                tick(&mut app); // itemTime 90 -> 46: no teleport yet
            }
            for _ in 0..45 {
                for _ in 0..2 {
                    if oracle.next_max(3) == 0 {
                        new_dust_six(&mut oracle, 5, 5); // 0x0 box -> clamp 5x5
                        spawned += 1;
                    }
                }
            }
            assert_eq!(
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                &oracle,
                "{kind}: 45 ticks of Next(3) gates + NewDust draws in C# order"
            );
            let active: Vec<_> = app
                .dust
                .slots()
                .iter()
                .filter(|d| d.active && d.dust_type == dust_type)
                .collect();
            assert_eq!(active.len(), spawned, "{kind}: one swirl dust per gate hit");
            assert!(spawned > 0, "{kind}: the seed hits at least one gate");
            let d = active[0];
            assert_eq!(d.alpha, 130, "{kind}: alpha 130");
            assert!(d.no_gravity, "{kind}: noGravity");
            assert_eq!(d.fade_in, 1.1, "{kind}: fadeIn 1.1");
            assert_eq!(d.scale, 0.8, "{kind}: scale 0.8");
            assert_eq!(d.velocity.y, -4.5, "{kind}: velocity.Y = -4.5");
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                d.position.y,
                p.y + p.height,
                "{kind}: spawned at Entity.Bottom + vector (vector.Y == 0)"
            );
            let bottom_x = p.x + p.width * 0.5;
            assert!(
                (d.position.x - bottom_x).abs() <= 15.0 + 1e-3,
                "{kind}: x within the rotated 15 px UnitY radius"
            );
        }
    }

    #[test]
    fn a5_c0430_shellphone_spawn_swirl_dust_rng_order_matches_csharp() {
        // `Player.cs:43478-43500`: each swing tick of Shellphone Spawn 5359:
        // Next(2) gate -> on 0 Next(4) colour, NextVector2FromRectangle(Hitbox)
        // (2 NextFloat), NewDustPerfect(pos, 267) (six NewDust draws through
        // the 0x0 box), NextFloat() scale 0.8 + r * 0.6; noGravity, colour,
        // velocity *= 2.
        let mut app = rig(SHELLPHONE_SPAWN, 1);
        let seed = 5359;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut oracle = UnifiedRandom::new(seed);
        let mut spawned = 0usize;
        press(&mut app);
        recall_item_check(&mut app, true);
        for _ in 0..44 {
            tick(&mut app);
        }
        for _ in 0..45 {
            if oracle.next_max(2) == 0 {
                let _color = oracle.next_max(4);
                let _px = oracle.next_float(); // NextVector2FromRectangle X
                let _py = oracle.next_float(); // NextVector2FromRectangle Y
                new_dust_six(&mut oracle, 5, 5); // NewDustPerfect 0x0 -> 5x5
                let _scale = oracle.next_float();
                spawned += 1;
            }
        }
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &oracle,
            "45 ticks of Shellphone Spawn swirl draws in C# order"
        );
        let active: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 267)
            .collect();
        assert_eq!(active.len(), spawned, "one type-267 dust per gate hit");
        assert!(spawned > 0, "the seed hits at least one gate");
        let p = app.player.as_ref().unwrap();
        for d in &active {
            assert!(d.no_gravity, "noGravity");
            assert!(
                d.velocity.x.abs() <= 4.0 + 1e-4 && d.velocity.y.abs() <= 4.0 + 1e-4,
                "velocity = default Next(-20,21)*0.1 then *= 2"
            );
            assert!(
                d.scale >= 0.8 && d.scale < 1.4 + 1e-4,
                "scale = 0.8 + NextFloat() * 0.6"
            );
            assert!(
                matches!(
                    (d.color.r, d.color.g, d.color.b, d.color.a),
                    (100, 255, 100, 255) | (255, 255, 0, 255) | (255, 255, 255, 255)
                ),
                "colour from the Next(4) pick"
            );
            assert!(
                d.position.x >= p.x && d.position.x < p.x + p.width,
                "Hitbox X"
            );
            assert!(
                d.position.y >= p.y && d.position.y < p.y + p.height,
                "Hitbox Y"
            );
        }
    }

    #[test]
    fn the_last_recall_potion_keeps_its_kind_until_the_swing_ends() {
        // `Player.cs:43545-43548`: `item.stack--` only; `TurnToAir` runs at
        // the `itemAnimation == 0` head (`:43234-43238`), not on the teleport
        // tick.
        let mut app = rig(RECALL_POTION, 1);
        press(&mut app);
        recall_item_check(&mut app, true);
        for _ in 0..10 {
            tick(&mut app); // itemTime 20: teleport + stack--
        }
        let slot = app.inventory[app.selected];
        assert_eq!(slot.count, 0, "the last potion is consumed");
        assert_eq!(slot.kind, RECALL_POTION, "the kind survives the swing");
        for _ in 0..5 {
            tick(&mut app);
        }
        assert_eq!(app.inventory[app.selected].kind, RECALL_POTION, "still live mid-swing");
        for _ in 0..20 {
            tick(&mut app);
        }
        assert_eq!(app.inventory[app.selected].kind, 0, "TurnToAir at the swing end");
    }

    // ---- ItemCheck gates / timing witnesses --------------------------------

    #[test]
    fn the_recall_arm_is_gated_by_just_dropped_an_item_and_held_items_allowed() {
        // `Player.cs:43257`: the arms sit inside `!JustDroppedAnItem &&
        // IsAllowedToHoldItems`; the start gate (`:43143`) is outside it.
        // Mounts 55/56/61 clear IsAllowedToHoldItems (`Mount.cs:5203`/`:5208`).
        let mut app = rig(RECALL_POTION, 3);
        app.player.as_mut().unwrap().just_dropped_an_item = true;
        press(&mut app);
        assert!(recall_item_check(&mut app, true), "the start gate is outside :43257");
        assert!(app.swing > 0.0, "the swing animation still starts");
        assert_eq!(ticks_of(app.item_time), 0, "the gated arm never ApplyItemTime");
        let mut app = rig(RECALL_POTION, 3);
        let _ = app.player.as_mut().unwrap().mount.set_mount(55, false);
        press(&mut app);
        recall_item_check(&mut app, true);
        let start_x = app.player.as_ref().unwrap().x;
        for _ in 0..25 {
            tick(&mut app);
        }
        assert_eq!(ticks_of(app.item_time), 0, "mount 55 never ApplyItemTime");
        assert_eq!(app.player.as_ref().unwrap().x, start_x, "mount 55 never teleports");
    }

    #[test]
    fn the_recall_start_preserves_a_residual_item_time() {
        // `Player.cs:43143` has no itemTime==0 term; `:43244-43246` decrements
        // any residual and the arm waits for `:43528` `itemTime == 20`.
        let mut app = rig(RECALL_POTION, 3);
        app.item_time = 25.0 * ONE_TICK_SECS;
        app.item_time_max = app.item_time;
        press(&mut app);
        assert!(recall_item_check(&mut app, true), "start");
        assert_eq!(ticks_of(app.item_time), 25, "start does not zero itemTime");
        let start_x = app.player.as_ref().unwrap().x;
        for _ in 0..4 {
            tick(&mut app); // itemTime 24, 23, 22, 21
        }
        assert_eq!(ticks_of(app.item_time), 21);
        assert_eq!(app.player.as_ref().unwrap().x, start_x, "no teleport before 20");
        tick(&mut app); // itemTime 20
        assert_ne!(app.player.as_ref().unwrap().x, start_x, "teleports at itemTime 20");
    }

    #[test]
    fn a_use_start_resets_attack_cd_and_gate_vetoes() {
        // `ItemCheck_StartActualUse` (`Player.cs:52402`): attackCD = 0.
        let mut app = rig(50, 1);
        app.attack_cd = 0.75;
        press(&mut app);
        assert!(recall_item_check(&mut app, true));
        assert_eq!(app.attack_cd, 0.0, "attackCD = 0 at use start");
        // `:43143`: `!selectedItemState.HasBufferedChange`.
        let mut app = rig(50, 1);
        app.selection.buffered = 1;
        press(&mut app);
        assert!(!recall_item_check(&mut app, true), "a buffered change vetoes the start");
        assert_eq!(ticks_of(app.swing), 0);
        // `ItemCheck`'s `itemAnimation == 0` pre-check: `pendingItemReuse`.
        let mut app = rig(50, 1);
        app.pending_item_reuse = true;
        press(&mut app);
        assert!(!recall_item_check(&mut app, true), "pendingItemReuse vetoes the start");
    }

    #[test]
    fn dead_and_cced_keep_item_time_and_only_clear_the_animation() {
        // `Player.cs:43003-43008`: CCed clears only channel/itemAnimation/
        // itemAnimationMax; a dead player runs UpdateDead (`:17124` zeroes only
        // itemAnimation) and ItemCheck is never called.
        let mut app = rig(RECALL_POTION, 3);
        app.item_time = 12.0 * ONE_TICK_SECS;
        app.item_time_max = app.item_time;
        app.swing = 0.5;
        app.swing_max = 0.5;
        app.player.as_mut().unwrap().dead = true;
        assert!(!recall_item_check(&mut app, true));
        assert_eq!(ticks_of(app.item_time), 12, "dead keeps itemTime");
        assert_eq!(app.swing, 0.0, "UpdateDead zeroes itemAnimation");
        assert_eq!(app.swing_max, 0.5, "UpdateDead keeps itemAnimationMax");
        app.player.as_mut().unwrap().dead = false;
        app.player.as_mut().unwrap().frozen = true;
        app.swing = 0.5;
        app.swing_max = 0.5;
        assert!(!recall_item_check(&mut app, true));
        assert_eq!(ticks_of(app.item_time), 12, "CCed keeps itemTime");
        assert_eq!((app.swing, app.swing_max), (0.0, 0.0), "CCed clears the animation");
    }

    #[test]
    fn a_team_anchor_miss_leaves_the_position_unchanged() {
        // `Spawn_SetPositionAtTeamSpawn` (`Player.cs:38345-38363`): a seed-on
        // miss (team out of bounds) has no world-spawn fallback; the position
        // stays untouched through `spawn_recall`.
        let mut app = rig(RECALL_POTION, 3);
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        app.world.extra_spawn_points = vec![(100, 120)];
        app.player.as_mut().unwrap().team = 3;
        let (x, y) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        spawn_recall(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (x, y), "a team miss leaves the position untouched");
    }

    #[test]
    fn spawn_force_clear_area_kills_solids_keeps_platforms_and_zeroes_liquid() {
        // `Player.Spawn_ForceClearArea` (`Player.cs:38266-38287`): the 3×3
        // strip above the floor — non-top solids die (their item drops through
        // the kill cascade), platforms (solidTop) stay, liquid zeroes + the
        // lava flag clears.
        let mut w = ground_world();
        let solid = w.index(99, 119);
        w.tiles[solid] = Tile { kind: 1, ..Default::default() };
        w.tiles[solid].flags |= FLAG_ACTIVE;
        let plat = w.index(100, 118);
        w.tiles[plat] = Tile { kind: 19, ..Default::default() };
        w.tiles[plat].flags |= FLAG_ACTIVE;
        let lava = w.index(101, 117);
        w.tiles[lava].liquid = 255;
        w.tiles[lava].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        let mut app = rig(RECALL_POTION, 1);
        app.world = w;
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        spawn_force_clear_area(&mut app, 100, 120);
        assert!(!app.world.tile(99, 119).unwrap().active(), "the solid died");
        assert!(app.world.tile(100, 118).unwrap().active(), "the platform stays");
        assert_eq!(app.world.tile(101, 117).unwrap().liquid, 0, "liquid zeroed");
        assert_eq!(
            app.world.tile(101, 117).unwrap().liquid_kind(),
            tr_core::tile::LiquidKind::Water,
            "the lava flag cleared"
        );
        assert!(
            app.items.iter().any(|d| d.kind == 3),
            "the killed solid dropped its item"
        );
        assert!(app.world.tile(100, 120).unwrap().active(), "the floor survives");
    }

    /// A10-0023 / `TriggersSet.cs:837-843` + `Player.cs:43143`:
    /// `controlUseItem` has no `playerInventory` term — an open inventory with
    /// the pointer off its panels (`mouseInterface == false`) still starts the
    /// mirror; only a UI-claimed pointer (`mouseInterface == true`) vetoes it.
    #[test]
    fn a10_0023_recall_start_ignores_inventory_open_off_ui() {
        let mut app = rig(50, 1);
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5, sh * 0.5);
        app.inventory_open = true;
        assert!(!app.mouse_interface_now(), "the pointer is off the inventory panels");
        press(&mut app);
        assert!(
            recall_item_check(&mut app, true),
            "an open inventory off-UI does not veto the mirror start"
        );
        assert_eq!(ticks_of(app.swing), 89, "the 90-tick swing started");
        // The UI-claimed pointer (`mouseInterface`) still clears controlUseItem.
        let mut app = rig(50, 1);
        app.inventory_open = true;
        app.mouse_pos = Vec2::new(100.0, 100.0);
        assert!(app.mouse_interface_now(), "the inventory grid claims the pointer");
        press(&mut app);
        assert!(
            !recall_item_check(&mut app, true),
            "a UI-claimed pointer still vetoes the start"
        );
        assert_eq!(ticks_of(app.swing), 0, "no swing started over the panel");
    }

    /// A10-0061 / `Player.cs:37884-37885` + `:37907`: `spawn_recall` re-arms
    /// the 100-tick FUNKYTOWN/FOUND_GRAVEYARD cooldown and queues the
    /// `SpawnOrDeath` notification (drained once).
    #[test]
    fn a10_0061_spawn_recall_resets_funkytown_cooldown_and_queues_notification() {
        let mut app = rig(50, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.funkytown_achievement_check_cooldown = 0;
            p.spawn_or_death_notification = false;
        }
        spawn_recall(&mut app);
        let p = app.player.as_mut().unwrap();
        assert_eq!(
            p.funkytown_achievement_check_cooldown, 100,
            "_funkytownAchievementCheckCooldown = 100 (`Player.cs:37885`)"
        );
        assert!(
            p.take_spawn_or_death_notification(),
            "NotifyOfEvent(SpawnOrDeath) queued (`Player.cs:37907`)"
        );
        assert!(
            !p.take_spawn_or_death_notification(),
            "the queued notification drains once"
        );
    }

    /// A10-0062 / `Player.cs:43143` reads `itemAnimation` BEFORE the
    /// `:43218-43224` decrement: tick s+useAnimation-1 (pre-decrement 1)
    /// refuses a press, tick s+useAnimation allows it. Driven through
    /// `update_editing` (the only production caller) so the head decay and
    /// the `pendingItemReuse` latch run; the f32 residue after the last decay
    /// is the case the raw `swing <= 0.0` test missed.
    #[test]
    fn a10_0062_next_use_is_refused_on_the_last_animation_tick() {
        let step = |app: &mut App, screen: Vec2, down: bool| {
            app.mine_down = down;
            crate::world_sim::editing::update_editing(app, ONE_TICK_SECS, screen);
        };
        let screen = Vec2::from(rig(50, 1).screen_size());

        // Scenario 1: a fresh press on tick s+useAnimation-1 (s+89) is refused
        // (the pre-decrement animation is 1; the head decay already ran, so
        // the rounded-zero check arms the reuse latch).
        let mut app = rig(50, 1);
        step(&mut app, screen, true); // tick s: start
        assert_eq!(ticks_of(app.swing), 89, "swing = useAnimation - 1");
        for _ in 0..88 {
            step(&mut app, screen, false); // release
        }
        assert_eq!(ticks_of(app.swing), 1, "one animation tick left");
        step(&mut app, screen, true); // tick s+89: fresh press
        assert_eq!(
            ticks_of(app.swing),
            0,
            "tick s+useAnimation-1 press must not start a second swing"
        );
        step(&mut app, screen, false); // tick s+90: release
        assert_eq!(ticks_of(app.swing), 0, "still no swing");
        step(&mut app, screen, true); // tick s+91: fresh press starts
        assert_eq!(
            ticks_of(app.swing),
            89,
            "the next use starts once the animation is over"
        );

        // Scenario 2: a fresh press on tick s+useAnimation (s+90) starts at once.
        let mut app = rig(50, 1);
        step(&mut app, screen, true); // tick s: start
        assert_eq!(ticks_of(app.swing), 89);
        for _ in 0..89 {
            step(&mut app, screen, false); // ticks s+1..s+89
        }
        assert_eq!(ticks_of(app.swing), 0, "animation over at tick s+89");
        step(&mut app, screen, true); // tick s+90: fresh press
        assert_eq!(
            ticks_of(app.swing),
            89,
            "tick s+useAnimation starts the next use"
        );
    }
}

