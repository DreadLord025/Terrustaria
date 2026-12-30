//! W4-g48 (S1-I-4 apply arms, lane 1 — `MessageBuffer.GetData` ids 1-40):
//! the parked wave-A/B/I dispatcher arms wired in the C# `GetData` case
//! order. Each fn is one case's apply half; the dispatchers in `netglue.rs`
//! call them and own the relay sends (`NetMessage.TrySendData` sites).
//!
//! The message handler runs outside every `SwapRandom` (`Main.cs:17170`'s
//! `Netplay.UpdateInMainThread` precedes `DoUpdateInWorld` `:17555`; its
//! `SwapRandom` scopes open at `:18012`/`:18034`), so every RNG draw here
//! rides the bare global stream (`app.rngs.global()`) — the `21` replace
//! handler's `KillTile_PlaySounds`/`AttemptFossilShattering` and the client
//! chest-place cue included (C# `genRand` is `Main.rand`, `WorldGen.cs:4349`).
//! `RngKey::UpdatePlayers` is only for callers that run inside the world
//! tick's `UpdatePlayers` swap.

use glam::Vec2;
use tr_core::{edit, TILE_PX};

use crate::app::netmodules::ModuleBody;
use crate::app::App;
use crate::net::{self, S2c};
use crate::player;

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9688-9695`).
fn in_world(world: &tr_core::World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// The `17` reader's `Collision.EmptyTile(i, j)` entity half
/// (`Collision.cs:1361-1383`): the local player (unless dead/ghost) and every
/// live NPC refuse an occupied cell; both boxes are built from the TRUNCATED
/// positions (`(int)position`, `:1370`/`:1377`). The remote peers' positions
/// are the host's `remote_players` snapshots (the C# walks all 255
/// `Main.player`); the peers are gated by `!dead && !ghost` (flags_b bit 6)
/// and use their live `PlayerNet::hitbox()` box (base 20x42, mount override).
fn cell_blocked(app: &App, x: i32, y: i32) -> bool {
    entity_cell_blocked(app.player.as_ref(), &app.remote_players, &app.npcs, x, y)
}

/// The field-wise form of [`cell_blocked`] — the `19` trapdoor arm's closure
/// captures the three entity fields disjointly so the `&mut app.world` the
/// shift seam takes stays free (the `doors.rs::cell_blocked_by_entity`
/// convention, extended with the peer snapshots).
fn entity_cell_blocked(
    player: Option<&player::Player>,
    peers: &std::collections::HashMap<u32, net::PlayerNet>,
    npcs: &[crate::npc::Npc],
    x: i32,
    y: i32,
) -> bool {
    let (x0, y0) = (x as f32 * TILE_PX, y as f32 * TILE_PX);
    let (x1, y1) = (x0 + TILE_PX, y0 + TILE_PX);
    let overlaps = |px: f32, py: f32, w: f32, h: f32| {
        x0 < px + w && x1 > px && y0 < py + h && y1 > py
    };
    if let Some(p) = player {
        // `Collision.EmptyTile` (`Collision.cs:1368-1373`): active, not dead,
        // not a ghost, and the box is built from the TRUNCATED `position`
        // (`(int)position.X`), not the raw f32 (a14-p01-5).
        if !p.dead
            && !p.ghost
            && overlaps(
                (p.x as i32) as f32,
                (p.y as i32) as f32,
                player::WIDTH,
                p.height,
            )
        {
            return true;
        }
    }
    for peer in peers.values() {
        // `Collision.cs:1370`: `Main.player[k].active && !dead && !ghost` —
        // every entry in `remote_players` is a live connected slot — with the
        // per-player box `new Rectangle((int)position.X, (int)position.Y,
        // width, height)`. `ghost` is flags_b bit 6 (`MessageBuffer.cs:1041`)
        // and `PlayerNet::hitbox` gives the truncated position + live
        // width/height (base 20x42, the mount's `PlayerSize` override).
        if !peer.dead && !peer.control_flags_b.get(6) {
            let (px, py, w, h) = peer.hitbox();
            if overlaps(px as f32, py as f32, w as f32, h as f32) {
                return true;
            }
        }
    }
    npcs.iter().any(|n| {
        let (w, h) = n.kind.size();
        // `Collision.cs:1377`: `Main.npc[l].active && ...` with
        // `new Rectangle((int)npc.position.X, (int)npc.position.Y, npc.width,
        // npc.height)` — the port's `active` is `hp > 0` (a dead NPC stays in
        // `app.npcs` until the retain), and the box truncates its position
        // like the player arm above (c0232).
        n.hp > 0 && overlaps((n.x as i32) as f32, (n.y as i32) as f32, w, h)
    })
}

/// The `17` reader's `Chest.DestroyChest` half of
/// `CheckTileBreakability2_ShouldTileSurvive` (`WorldGen.cs:63092-63137`):
/// a stocked chest 21/467 or dresser 88 refuses the placement overwrite
/// (`flag16 = true`, the host answers `SendTileSquare(-1, x, y, 5)`); an
/// empty one is destroyed (the store entry removed, the local open index
/// closed silently, `Chest.cs:625-645`). The 470/475 arm mirrors the core
/// twin (`tr-core/edit/kill.rs:965-1001`): the display doll / hat rack keeps
/// the cell standing while its tile entity holds any real item
/// (`!TEDisplayDoll.IsBreakable` / `!TEHatRack.IsBreakable`,
/// `:63128-63135`). Returns `true` when the tile SURVIVES.
/// The read-only classification of `CheckTileBreakability2_ShouldTileSurvive`
/// (`WorldGen.cs:63092-63137`): `Survives` = the tile refuses the placement
/// overwrite (stocked chest/dresser, non-empty display doll/hat rack);
/// `EmptyChest(idx)` = a chest/dresser tile whose store record is empty
/// (`Chest.DestroyChest` removes it); `Refused` = no survivor.
enum TileSurvive {
    Refused,
    Survives,
    EmptyChest(usize),
}

fn tile_survive_check(app: &App, x: i32, y: i32) -> TileSurvive {
    let Some(t) = app.world.tile(x, y).copied() else {
        return TileSurvive::Refused;
    };
    // `:63128-63135` — 470/475: `!IsBreakable` = the entity holds a real item
    // (the anchor decode is `Framing_CheckTile`'s, the core `te_break_origin`).
    if t.kind == 470 || t.kind == 475 {
        use tr_core::tile_entities::{TeData, TeKind};
        let (dx, dy, te) = if t.kind == 470 {
            (
                i32::from(t.frame_x) / 18 % 2,
                i32::from(t.frame_y) / 18 % 3,
                TeKind::DisplayDoll,
            )
        } else {
            (
                i32::from(t.frame_x) / 18 % 3,
                i32::from(t.frame_y) / 18 % 4,
                TeKind::HatRack,
            )
        };
        let Some(entity) = app
            .world
            .tile_entities
            .get_at((x - dx) as i16, (y - dy) as i16)
        else {
            return TileSurvive::Refused;
        };
        if entity.kind != te {
            return TileSurvive::Refused;
        }
        let holds = match &entity.data {
            TeData::DisplayDoll {
                equip, dye, misc, ..
            } => equip
                .iter()
                .chain(dye.iter())
                .chain(std::iter::once(misc))
                .any(|slot| slot.is_some_and(|item| !item.is_air())),
            TeData::HatRack(items, dyes) => items
                .iter()
                .chain(dyes.iter())
                .any(|slot| slot.is_some_and(|item| !item.is_air())),
            _ => false,
        };
        return if holds {
            TileSurvive::Survives
        } else {
            TileSurvive::Refused
        };
    }
    let anchor = if tr_core::tiledata::SET_BASIC_CHEST.has(t.kind) {
        // `:63103-63111` — frameX/18 folded mod 2, frameY/18 rows up.
        let mut num = i32::from(t.frame_x) / 18;
        while num > 1 {
            num -= 2;
        }
        Some((x - num, y - i32::from(t.frame_y) / 18))
    } else if t.kind == 88 {
        // `:63117-63122` — frameX/18 mod 3.
        Some((
            x - i32::from(t.frame_x) / 18 % 3,
            y - i32::from(t.frame_y) / 18,
        ))
    } else {
        None
    };
    let Some((ax, ay)) = anchor else {
        return TileSurvive::Refused;
    };
    let Some(idx) = crate::chest::find_chest(&app.world_chests, ax, ay) else {
        return TileSurvive::Refused; // no entry → destroyable (`Chest.cs:627-630`)
    };
    let stocked = app.world_chests[idx]
        .slots
        .iter()
        .any(|s| s.kind > 0 && s.count > 0);
    if stocked {
        return TileSurvive::Survives; // `Chest.DestroyChest` refused (`Chest.cs:631-637`)
    }
    TileSurvive::EmptyChest(idx)
}

fn should_tile_survive(app: &mut App, x: i32, y: i32) -> bool {
    match tile_survive_check(app, x, y) {
        TileSurvive::Survives => true,
        TileSurvive::Refused => false,
        TileSurvive::EmptyChest(idx) => {
            crate::chest::remove_chest(&mut app.world_chests, idx);
            if let Some(p) = app.player.as_mut() {
                if p.chest == idx as i32 {
                    p.chest = crate::bank::CHEST_CLOSED; // `Chest.cs:640-643`
                }
            }
            false
        }
    }
}

/// A09-0144: read-only [`should_tile_survive`] for the host's own placement
/// relay decision (`request_edit_style`, `&self`): true when the tile would
/// set the `17` reader's `flag24` (`MessageBuffer.cs:1217-1226`) and the host
/// must replay `SendTileSquare(-1, x, y, 5)` instead of the `17` relay.
pub(crate) fn placement_would_survive(app: &App, x: i32, y: i32) -> bool {
    matches!(tile_survive_check(app, x, y), TileSurvive::Survives)
}

/// `Chest.CanDestroyChest`'s item scan over the DISJOINT chest-store field
/// (the `world_sim/editing.rs` closure precedent — a whole-`App` borrow would
/// conflict with the `&mut app.world` the edit seams take). A09-0264: resolved
/// through `chest::find_chest` (`_chestsByCoords` / `Chest.FindChest`), so only
/// the dictionary slot for `(x, y)` counts (an unfindable duplicate is skipped).
fn holds_items(chests: &[crate::craft::WorldChest]) -> impl Fn(i32, i32) -> bool + Copy + '_ {
    move |x, y| {
        crate::chest::find_chest(chests, x, y)
            .is_some_and(|i| chests[i].slots.iter().any(|s| s.kind > 0 && s.count > 0))
    }
}

/// The `WorldGen.PlaceTile(forced: false)` acceptance gate
/// (`WorldGen.cs:59970`): `forced || Collision.EmptyTile(i, j) ||
/// !Main.tileSolid[num] || <convert-on-place overrides>`. The forced path
/// bypasses it; the `CheckTileBreakability2_ShouldTileSurvive` survivor
/// (`MessageBuffer.cs:1220-1224`) runs it with `forced = false`. `Collision.EmptyTile`
/// (`Collision.cs:1361-1383`) reports an ACTIVE cell as non-empty BEFORE it
/// scans the player/NPC boxes, so the ported `cell_blocked` (entity half) must
/// be ANDed with the inactive-cell test.
fn place_tile_gate_open(app: &App, x: i32, y: i32, kind: u16) -> bool {
    let Some(t) = app.world.tile(x, y).copied() else {
        return true; // out of world — the caller already ran `in_world`
    };
    // `Collision.EmptyTile(i, j)`: an active cell or any entity box overlap.
    let empty = !t.active() && !cell_blocked(app, x, y);
    // `!Main.tileSolid[num]` (`:59970`).
    let non_solid = !tr_core::tiledata::TILE_SOLID.has(kind);
    // The convert-on-place family (`:59970`, the same list `edit::place_tile`
    // re-checks internally) — it passes the gate onto the matching block.
    let convert = (matches!(kind, 23 | 199 | 2 | 109) && t.kind == 0 && t.active())
        || (matches!(kind, 60 | 661 | 662 | 70) && t.kind == 59 && t.active())
        || (kind == 633 && t.kind == 57 && t.active())
        || (tr_core::tiledata::TILE_MOSS.has(kind) && (t.kind == 1 || t.kind == 38) && t.active());
    empty || non_solid || convert
}

/// `WorldGen.PlaceTile(forced: true)`'s plain single-tile kind set
/// (`WorldGen.cs:59970`): the forced flag bypasses ONLY the `Collision.EmptyTile`
/// occupancy gate. Every legacy arm that re-gates after it keeps that gate in C#
/// too — the convert-on-place family (`:59972-60007`), the moss rewrite
/// (`:60008-60027`), the coral 81 anchor, the drip tiles (`:60047-60050`) and the
/// liquid refusals (`:60051-60069`) — as do the kinds with a dedicated arm
/// (torches 4, platforms 19, tracks 314, planters 380, the alchemy plants, the
/// `TileObject`-registered objects). This predicate excludes all of those so only
/// the plain default write (`:60831-60833`) is force-applied.
pub(crate) fn plain_default_arm(kind: u16, style: i32) -> bool {
    use tr_core::tiledata as td;
    !tr_core::tileobject::routes_through_tile_object(kind, style)
        && !tr_core::tileobject::tile_alch(kind)
        && !matches!(
            kind,
            2 | 4 | 19 | 23 | 60 | 70 | 81 | 109 | 199 | 314 | 380 | 633 | 661 | 662
        )
        && !td::TILE_MOSS.has(kind)
        && !td::SET_IS_A_DRIP_TILE.has(kind)
        && !matches!(
            kind,
            3 | 20 | 24 | 27 | 28 | 32 | 51 | 61 | 69 | 71 | 72 | 110 | 165 | 184 | 201 | 236 | 238
                | 352 | 518 | 519 | 529 | 549 | 571 | 624 | 700 | 637 | 656 | 701 | 697
        )
}

/// The `17` kind-1 placement (`WorldGen.PlaceTile`, `MessageBuffer.cs:1225`).
/// `forced` is C#'s flag: when set, the occupancy gate is bypassed (`:59970`), so
/// an occupied cell is no longer silently refused. C# calls `WorldGen.PlaceTile`
/// directly — never the `Player.PlaceThing_Tiles_TryPlacing` `CustomPlace`
/// registry route — so every kind replays through the legacy arm chain
/// (`edit::place_legacy_tile_kills_with_rng_players_forced`, A06-0031); only
/// the plain single-tile kinds that it refused fall back to the gate-free
/// [`edit::place_tile_forced`] write (the falling-tile settle's seam,
/// `projectile_ai_falling.rs:647`). The extra legacy gates (moss/convert/drip/81/
/// liquid/flower 3-24-110-201-637) are not bypassed by C#'s `forced` either, so
/// those kinds keep the normal route (`place_tile_forced` would over-bypass them).
///
/// On success the `WorldGen.PlaceTile` tail (`WorldGen.cs:60852-60888`) runs:
/// the placement sound (`!mute`, case 0 = `Next(3)` + `Next(-10,11)` on the
/// bare global stream) and, for the ore pair 22/140, the three type-14 dust
/// puffs (`Dust.NewDust` refuses on `netMode == 2`, `Dust.cs:94-97`, so
/// `spawn_dust` is the client-arm flag).
fn place_tile_net(
    app: &mut App,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    forced: bool,
    spawn_dust: bool,
) -> bool {
    // `MessageBuffer.cs:1225` — `WorldGen.PlaceTile(num189, num190, num191,
    // mute: false, forced, -1, num192)`: the net `17` replay goes straight into
    // the legacy `PlaceTile` arm chain (`A06-0031`) — no `TileObject.CanPlace`
    // `dir = -1` registry route here (that is the Player item-use route,
    // `Player.cs:40164`).
    // `WorldGen.cs:59939`'s `genRand` is `Main.rand` (`:4349`): the `17` reader
    // runs outside every `SwapRandom`, so the flower arm (`:60104-60178`) and
    // the tile-81 frameX roll (`:60813-60817`) draw on the bare global stream
    // (c2438/c2439). `place_legacy_tile_kills_with_rng_players_forced` is the
    // stream-aware entry re-exported by `tr_core::edit`; the discarded
    // `TileKill` record is the same one the plain wrapper drops.
    // `Collision.EmptyTile` (`Collision.cs:1363-1374`): the live local
    // player's hitbox vetoes the placement on the net `17` route too.
    let players: Vec<(f32, f32, f32, f32)> = app
        .player
        .as_ref()
        .filter(|p| !p.dead && !p.ghost)
        .map(|p| (p.x, p.y, p.width, p.height))
        .into_iter()
        .collect();
    let placed = if edit::place_legacy_tile_kills_with_rng_players_forced(
        &mut app.world,
        x,
        y,
        kind,
        style,
        app.rngs.global(),
        &players,
        forced,
    )
    .is_some()
    {
        true
    } else {
        forced && plain_default_arm(kind, style)
            && edit::place_tile_forced(&mut app.world, x, y, kind)
    };
    if !placed {
        return false;
    }
    // `WorldGen.cs:60860-60879` — the `!mute` placement sound switch
    // (`MessageBuffer.cs:1225` passes `mute: false`). The `17` handler runs
    // outside every `SwapRandom` (`Main.cs:16895`), so the case-0 draws ride
    // the bare global stream.
    app.audio.play_place_sound(
        edit::place_tile_sound(kind),
        x as f32 * TILE_PX,
        y as f32 * TILE_PX,
        app.rngs.global(),
    );
    if spawn_dust {
        // `WorldGen.cs:60880-60886` — the ore 22/140 dust, after the sound.
        let ctx = app.spawn_ctx();
        let rng = app.rngs.global();
        crate::world_dust_wall::place_tile_torch_dust(
            rng,
            &mut app.dust,
            &ctx,
            &app.world,
            x,
            y,
            kind,
            false,
        );
    }
    true
}

/// The five `Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 50)` puffs in
/// `WorldGen.KillWire`/`KillActuator` (`WorldGen.cs:58132-58135`,
/// `:58032-58035`) — the CLIENT arm only: `Dust.NewDust` returns 6000 before
/// any cull or RNG draw when `Main.netMode == 2` (`Dust.cs:94-97`), so the
/// host must not run this (a14-p01-7). The message handler runs outside every
/// `SwapRandom`, so the `Main.rand` draws ride the bare global stream
/// (`Dust.NewDust`'s default `Alpha = 0`, `Scale = 1`).
fn wire_kill_dust(app: &mut App, x: i32, y: i32) {
    let ctx = app.spawn_ctx();
    let pos = Vec2::new(x as f32 * TILE_PX, y as f32 * TILE_PX);
    for _ in 0..5 {
        app.dust.new_dust(
            app.rngs.global(),
            &ctx,
            &app.world,
            pos,
            16,
            16,
            50,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
    }
}

/// The `17` kind-2 `WorldGen.KillWall(x, y, fail)` body
/// (`MessageBuffer.cs:1177`/`:1229`, `WorldGen.cs:60965-61005`): the full
/// local sequence of `world_sim::editing::break_wall` on the message
/// handler's bare global stream (`Main.cs:16895`).
///
/// The incoming `fail` flag ORs with the progression refusal inside the seam
/// (`KillWall_CheckFailure`, `WorldGen.cs:60981`, `:61007-61018`); the C#
/// then runs the cue (`:60982`), the ten dust puffs — three on fail
/// (`:60983-60991`) — and the re-frame before the fail return
/// (`:60992-60996`). The old `edit::break_wall` wrapper answered `None` on
/// a progression refusal, dropping the cue and dust (c0234).
///
/// `host` is the `netMode` split:
/// - the cue is the shared call — the runtime host listener refuses it before
///   any draw (`LegacySoundPlayer.cs:386-389`), the client plays it;
/// - the dust burst is client-only (`Dust.NewDust` returns before every draw
///   at `netMode == 2`, `Dust.cs:94-97`);
/// - the `KillWall_DropItems` drop (`:60997`, `:61040-61047`) and the
///   re-frame drops (ED-06/ED-07: torches and `FramesOnKillWall` kills)
///   spawn on the host only (`Item.NewItem` at `netMode == 1` lands in the
///   unpersisted slot 400, `Item.cs:41912`; the loot arrives as `21`).
fn wall_break_net(app: &mut App, x: i32, y: i32, fail: bool, host: bool) {
    // `WorldGen.KillWall` (`WorldGen.cs:60965-61005`) order: failure head
    // (`:60981`) -> `KillWall_PlaySounds` (`:60982`) -> `KillWall_MakeWallDust`
    // (`:60983-60991`) -> fail-arm `SquareWallFrame` + return (`:60992-60996`)
    // -> `KillWall_DropItems` (`:60997`) -> `tile.wall = 0` +
    // `ClearWallPaintAndCoating` (`:60998-60999`) -> `SquareWallFrame` +
    // `FramesOnKillWall` tail (`:61000-61004`). The deferred seams keep the
    // dust ladder's `genRand` draws ahead of the `WallFrame` reset roll
    // (c2444-c2449; wall.rs c3013/c3015, `editing.rs::break_wall`).
    let Some(tile) = app.world.tile(x, y).copied() else {
        return;
    };
    let wall = tile.wall;
    if wall == 0 {
        return; // `WorldGen.cs:60977-60980`
    }
    // `:60981` — the incoming `fail` ORs with `KillWall_CheckFailure`; the
    // fail-arm `SquareWallFrame` (`:60994`) is deferred until after the dust.
    let failed = edit::kill_wall_fail_deferred(&mut app.world, x, y, fail).is_some();
    // `:60982` — `KillWall_PlaySounds` precedes the dust and the drop; the
    // cue's `Main.rand` draws ride the bare global stream (the message
    // handler runs outside every `SwapRandom`).
    app.audio.play_wall_break_sound(
        edit::kill_wall_sound(wall),
        x as f32 * TILE_PX,
        y as f32 * TILE_PX,
        app.rngs.global(),
    );
    // `:60983-60991` — ten `KillWall_MakeWallDust` bodies, three on the fail
    // arm (`num = 3`, `:60984-60987`). C# runs the loop on BOTH net modes: the
    // type-ladder `genRand` rolls precede every `Dust.NewDust` call, and only
    // `Dust.NewDust` itself early-returns at `netMode == 2` (`Dust.cs:94-97`).
    // The host therefore advances the global `Main.rand` stream through a
    // scratch pool with `ctx.generating = true`, so the ladder draws land on
    // `app.rngs.global()` while no dust is spawned. A05-0001: the ladder's
    // genRand arms share that one stream (`genRand => Main.rand`), no
    // `frame_rng` clone.
    {
        let count = if failed { 3 } else { 10 };
        if host {
            host_wall_dust_ladder(app, x, y, wall, count);
        } else {
            let ctx = app.spawn_ctx();
            let rng = app.rngs.global();
            crate::world_dust_wall::wall_break_burst(
                rng, app.disco, &mut app.dust, &ctx, &app.world, x, y, wall, count,
            );
        }
    }
    if failed {
        // `:60992-60996` — the fail return: `SquareWallFrame` runs AFTER the
        // three dust bodies (`kill_wall_fail_deferred` did not reframe); no
        // drop, no wall write, and the reader still relays
        // (`MessageBuffer.cs:1329-1339`).
        edit::reframe_failed_wall(&mut app.world, x, y);
        app.world_key = None;
        return;
    }
    // `KillWall_DropItems` (`:60997`, `:61040-61047`) drops the
    // `KillWall_GetItemDrops` conversion (`:61049-61940`) and runs BEFORE the
    // wall clear / re-frame (`:60998-61000`) on BOTH peers. On the host the
    // drop spawns; at `netMode == 1` `Item.NewItem`
    // writes the discarded slot 400 (`Item.cs:41912`) but still spends the
    // two velocity `Main.rand` draws (`:41941-41942`, or the
    // `ItemNoGravity` pair `:41936-41937`; `Prefix(0)` returns draw-free at
    // `:505-508`) — c2453 replays those draws on the client.
    let id = edit::kill_wall_drop(wall);
    if host {
        if id > 0 {
            let rng = app.rngs.global();
            // `Item.cs:41841-41843` — the rect centre `(x*16+8, y*16+8)`
            // (`edit::break_wall`'s centred seam, c2454).
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                1,
                Vec2::new(x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0),
            );
        }
    } else if id > 0 {
        // c2453 — `Item.NewItem`'s two velocity draws on the discarded slot.
        let rng = app.rngs.global();
        let _ = rng.next_range(-30, 31);
        if crate::item::item_no_gravity(id) {
            let _ = rng.next_range(-30, 31);
        } else {
            let _ = rng.next_range(-40, -15);
        }
    }
    // `:60998-61004` — `tile.wall = 0`, `ClearWallPaintAndCoating`,
    // `SquareWallFrame` and the `FramesOnKillWall` `TileFrame` tail: the
    // success arm of `kill_wall_with_drops` (after the dust + drop).
    let rng = app.rngs.global();
    let Some((_outcome, reframe)) = edit::kill_wall_with_drops(&mut app.world, x, y, false, rng)
    else {
        app.world_key = None;
        return;
    };
    if host {
        // ED-06/ED-07 — the re-frame's drops (`CheckTorch` removals and the
        // `FramesOnKillWall` tile-kill record): the local `break_wall` tail.
        let ctx = crate::world_sim::editing::drop_ctx(app);
        {
            let rng = app.rngs.global();
            crate::world_sim::items::spawn_prefixed_object_drops(
                &mut app.items,
                rng,
                &reframe.object_drops,
            );
        }
        let (reframe_drops, _portals) = {
            let rng = app.rngs.global();
            crate::world_sim::editing::break_drop_events_centred(
                &reframe, &app.world, None, false, 0, rng, &ctx,
            )
        };
        for (id, count, px, py) in reframe_drops {
            let rng = app.rngs.global();
            // c2454 — centred records spawn through the centre seam
            // (`centre - SIZE/2` = the C# `WorldItem` box top-left).
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                count,
                Vec2::new(px, py),
            );
        }
    }
    app.world_key = None;
}

/// The `17` reader's fail-arm entry into `WorldGen.KillTile(x, y, fail: true)`
/// (`MessageBuffer.cs:1211`/`:1237`/`:1307`) with the C# `KillTile` entry
/// gate (`WorldGen.cs:64165-64173`): `CheckTileBreakability` runs BEFORE the
/// fail tick, so a `2` (locked-door support, container support, …) returns
/// without any effect — no cue, no dust, no conversions, no re-frame
/// (a18-020). The non-fail arms already pass through `replicated_break`'s own
/// gate.
fn replicated_break_fail_checked(
    app: &mut App,
    x: i32,
    y: i32,
    spawn_dust: bool,
    no_item: bool,
) {
    // `:64157-64160` — `if (!tile.active()) return;` precedes
    // `CheckTileBreakability` and every effect / re-frame (c2455).
    let Some(tile) = app.world.tile(x, y).copied().filter(|t| t.active()) else {
        return;
    };
    if edit::check_tile_breakability(&app.world, x, y) == 2 {
        return; // `:64170-64173`
    }
    // C0700 / `WorldGen.cs:64178-64183` — `if (!noItem &&
    // FixExploitManEaters.SpotProtected(i, j)) return;` precedes the fail cue,
    // dust, conversions and re-frame. Kind 0/20 pass `noItem: false`; only
    // kind 4 (actuator rod) passes `noItem: true` (`MessageBuffer.cs:1211`/
    // `:1237`/`:1307`).
    if !no_item && edit::spot_protected(x, y) {
        return;
    }
    // `:64324-64327` — a 470/475 display doll / hat rack returns on the fail
    // tick (`| fail` makes the gate unconditional) AFTER `KillTile_PlaySounds`
    // (`:64186`) and BEFORE the dust loop / fail-tick conversions / re-frame
    // (c2456): only the fail cue runs.
    if matches!(tile.kind, 470 | 475) {
        let sounds = edit::kill_tile_sound_with_rng(
            tile.kind,
            tile.frame_x,
            true,
            app.rngs.global(),
        );
        let (px, py) = (x as f32 * TILE_PX, y as f32 * TILE_PX);
        for cue in [sounds.primary, sounds.extra, sounds.shatter]
            .into_iter()
            .flatten()
        {
            app.audio.play_kill_cue(
                cue,
                px,
                py,
                app.rngs.global(),
            );
        }
        app.world_key = None;
        return;
    }
    crate::world_sim::editing::replicated_break_fail(app, x, y, spawn_dust);
}

/// The `17` kind 7/14/23 client tail — `WorldGen.PoundTile`/`SlopeTile`'s
/// `KillTile(i, j, fail: true, effectOnly: true)` dust (`WorldGen.cs:82289`,
/// `:82330`, amount/type table `:64328-64336`), the int-overload
/// `PlaySound(0, i*16, j*16)` (`:82291`/`:82331` — attenuation gate first,
/// then the case-0 `Next(3)` + `Next(-10,11)` on the bare global stream,
/// `LegacySoundPlayer.cs:386-389`, `:440-452`) and `SquareTileFrame`
/// (`:82292`/`:82332`). Client only: the host (`netMode == 2`) refuses the
/// dust (`Dust.cs:94-97`) and the sound (`LegacySoundPlayer.cs:386-388`)
/// before any draw, so its arms keep only the core write + re-frame.
fn client_slope_pound_tail(app: &mut App, x: i32, y: i32) {
    let tile = app.world.tile(x, y).copied().unwrap_or_default();
    // `:64157-64160` `if (!tile.active()) return;` precedes the dust; the
    // 395/698/471/520 storing-TE arms (`:64284-64319`) drop the held item and
    // return before the dust loop (c2461); `:64165-64173` CheckTileBreakability
    // gate and `:64324-64327` (470/475 return with `fail` before the dust).
    let te_returns = slope_pound_te_returns(&app.world, &tile, x, y);
    // c2460 — `WorldGen.cs:82289`/`:82330` run `KillTile(i, j, fail: true,
    // effectOnly: true)` BEFORE the dust loop: the mannequin 128/269, rack 334
    // and storing-TE item arms (`:64189-64319`) drop here (client: only the
    // mannequin arm's `Item.NewItem` draws — the 334 and TE arms are
    // `netMode != 1`-gated). The stocked storing-TE early return is read from
    // the PRE-kill tile (the arm empties the slot).
    slope_pound_effect_only(app, x, y, false);
    // The dust loop reads the tile AFTER the effect-only arms (the mannequin
    // arm rewrites the anchor `frameX`, `:64230`).
    let tile = app.world.tile(x, y).copied().unwrap_or_default();
    if tile.active()
        && !matches!(tile.kind, 470 | 475)
        && !te_returns
        && edit::check_tile_breakability(&app.world, x, y) != 2
    {
        let ctx = app.spawn_ctx();
        let rng = app.rngs.global();
        crate::world_dust_tile::tile_break_burst(
            rng,
            app.disco,
            &mut app.dust,
            &ctx,
            &app.world,
            x,
            y,
            &tile,
            true,
        );
    }
    app.audio.play_place_sound(
        (0, 1),
        x as f32 * TILE_PX,
        y as f32 * TILE_PX,
        app.rngs.global(),
    );
    let _ = edit::square_tile_frame_default(&mut app.world, x, y, app.rngs.global());
    app.world_key = None;
}

/// The `KillTile(i, j, fail: true, effectOnly: true)` record half of the `17`
/// kind 7/14/23 `SlopeTile`/`PoundTile` paths (`WorldGen.cs:82289`, `:82330`
/// → `:64189-64319`, c2460): the armour mannequin 128/269 arm, the old weapons
/// rack 334 arm and the storing-TE 395/698/471/520 `DropItem` arms. Returns
/// whether a stocked storing-TE returned before the dust loop
/// (`:64291`/`:64300`/`:64309`/`:64318`).
///
/// `host` selects the C# `netMode` split: the 334 (`:64265`) and TE `DropItem`
/// (`TEItemFrame.cs:62` …) `Item.NewItem` calls are `netMode != 1`-gated, so
/// the client only replays the mannequin arm's `Item.NewItem` draws into the
/// discarded slot 400 (`Item.cs:41912`).
fn slope_pound_effect_only(app: &mut App, x: i32, y: i32, host: bool) -> bool {
    let Some(kill) = edit::kill_tile_effect_only(&mut app.world, x, y) else {
        return false;
    };
    // `:64291`/`:64300`/`:64309`/`:64318` — a stocked storing-TE arm drops the
    // held item and RETURNS before the dust loop; the 334 arm does not.
    let te_early_return = kill.object_drops.iter().any(|d| d.tile_kind != 334);
    let changed = !kill.object_drops.is_empty() || !kill.mannequin_drops.is_empty();
    // `:64189-64232` — the mannequin arm runs first and is not `netMode`-gated.
    for m in &kill.mannequin_drops {
        let Some(id) = crate::world_sim::editing::mannequin_item(m.part, m.slot) else {
            continue;
        };
        let (px, py) = (m.x as f32 * TILE_PX + 8.0, m.y as f32 * TILE_PX + 8.0);
        if host {
            let rng = app.rngs.global();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                1,
                Vec2::new(px, py),
            );
        } else {
            let mut sink = Vec::new();
            let rng = app.rngs.global();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut sink,
                rng,
                id,
                1,
                Vec2::new(px, py),
            );
        }
    }
    if host {
        // `:64233-64319` — the 334 rack and storing-TE drops (centred
        // `Item.NewItem` rects, carried prefix); `host_tile_edit`'s
        // `DefaultAssignNewItems` mark reserves the new slots for the sender.
        spawn_object_drops(app, kill.object_drops);
    }
    if changed {
        app.world_key = None;
    }
    te_early_return
}

/// A06-0022 — the host's `KillTile_MakeTileDust` replay for `netMode == 2`:
/// the `KillTile_GetTileDustAmount` loop runs the full ladder on `Main.rand`
/// (`genRand` IS `Main.rand`, `WorldGen.cs:4349`; `:64328-64332`), and only
/// `Dust.NewDust` itself refuses at `netMode == 2` (`Dust.cs:94-97`) before
/// any slot/velocity draw. The shared single-stream burst therefore runs on
/// the persistent global stream with a `generating: true` `SpawnCtx` copy,
/// which makes every `new_dust` precheck refuse before drawing (`Dust.cs:90-92`
/// has the same no-draw outcome) and a throwaway pool absorbs the sentinel
/// writes: no dust is spawned, the stream advances by the ladder draws.
/// The host `KillWall` / `ReplaceWall` dust ladder: the ladder's `genRand`
/// rolls run on the persistent `Main.rand` stream (`app.rngs.global()`,
/// `WorldGen.genRand => Main.rand`, `WorldGen.cs:4349`) while `Dust.NewDust`
/// refuses at `netMode == 2` (`Dust.cs:94-97`) before any draw — the
/// `generating: true` `SpawnCtx` copy makes every `new_dust` precheck refuse,
/// and a small scratch pool (`DustPool::with_slots`) absorbs the sentinel
/// writes instead of allocating Main.dust's 6001 slots per edit (C0201).
fn host_wall_dust_ladder(app: &mut App, x: i32, y: i32, wall: u16, count: i32) {
    let mut ctx = app.spawn_ctx();
    ctx.generating = true;
    let mut sink = tr_core::particles::DustPool::with_slots(16);
    let rng = app.rngs.global();
    crate::world_dust_wall::wall_break_burst(
        rng,
        app.disco,
        &mut sink,
        &ctx,
        &app.world,
        x,
        y,
        wall,
        count,
    );
}

fn host_tile_break_dust_ladder(
    app: &mut App,
    x: i32,
    y: i32,
    t: &tr_core::tile::Tile,
    fail: bool,
) {
    let mut ctx = app.spawn_ctx();
    ctx.generating = true;
    let mut sink = tr_core::particles::DustPool::with_slots(16);
    let rng = app.rngs.global();
    crate::world_dust_tile::tile_break_burst(
        rng,
        app.disco,
        &mut sink,
        &ctx,
        &app.world,
        x,
        y,
        t,
        fail,
    );
}

/// The `17` kind 7/14/23 host tail — C# `WorldGen.PoundTile`/`SlopeTile`'s
/// `KillTile(i, j, fail: true, effectOnly: true)` -> `PlaySound(0, i*16, j*16)`
/// -> `SquareTileFrame(i, j)` (`WorldGen.cs:82289-82292`, `:82330-82332`),
/// after the caller's write (`pound_tile_write`/`slope_tile_write`).
/// A06-0021: the effect-only arms (rack 334 frameX reset, mannequin / TE
/// drops) run BEFORE the dust and the `SquareTileFrame`, like the client tail
/// [`client_slope_pound_tail`]; the reframe's kill record is resolved on the
/// host (its `Check*` drops spawn). A06-0022: the dust ladder draws run on
/// the global stream via [`host_tile_break_dust_ladder`]. The host
/// (`netMode == 2`) refuses the sound before any draw
/// (`LegacySoundPlayer.cs:386-389`).
fn host_slope_pound_tail(app: &mut App, x: i32, y: i32) {
    let tile = app.world.tile(x, y).copied().unwrap_or_default();
    let te_returns = slope_pound_te_returns(&app.world, &tile, x, y);
    slope_pound_effect_only(app, x, y, true);
    // Re-read after the effect-only arms (the mannequin/rack arms rewrite the
    // anchor frames, `WorldGen.cs:64230`/`:64280-64281`).
    let tile = app.world.tile(x, y).copied().unwrap_or_default();
    if tile.active()
        && !matches!(tile.kind, 470 | 475)
        && !te_returns
        && edit::check_tile_breakability(&app.world, x, y) != 2
    {
        host_tile_break_dust_ladder(app, x, y, &tile, true);
    }
    let reframe = edit::square_tile_frame_record(&mut app.world, x, y, app.rngs.global());
    crate::world_sim::editing::resolve_net_edit_kills(app, vec![reframe]);
    app.world_key = None;
}

/// The `17` kind-22 `WorldGen.ReplaceWall(x, y, num152)`
/// (`MessageBuffer.cs:1269-1272`, `WorldGen.cs:63139-63165`): the core
/// [`edit::replace_wall`] write plus the tail the old arm dropped — the ten
/// `KillWall_MakeWallDust` puffs (`:63154-63158`), `KillWall_PlaySounds`
/// (`:63159`) and `KillWall_DropItems` (`:63160`). `host` gates the split: the
/// host spawns the old wall's item (`KillWall_GetItemDrops`); the client draws
/// the dust (`Dust.NewDust` refuses at `netMode == 2`, `Dust.cs:94-97`) and
/// plays the cue (the host's `PlaySound` returns null at `netMode == 2`,
/// `LegacySoundPlayer.cs:386-389`). The ten dust bodies run on BOTH peers: the
/// ladder's `genRand` rolls (`:62052`) precede the `Dust.NewDust` refusal, so
/// the host replays them into a scratch pool. Both ride the reader's bare
/// `Main.rand` stream (`Main.cs:16895`).
///
/// AUDIT 4 c2463-c2466 — the old arm called `edit::replace_wall` FIRST, so its
/// `SquareWallFrame` (`frame_rng` centre roll) ran BEFORE the ten dust draws;
/// the C# order is dust → sound → drop → wall write/clear → `SquareWallFrame`
/// (`:63154-63163`; the core c3015 contract, `wall.rs:685-728`). The guards
/// (`:63141-63153`) are checked here up front so the dust/sound/drop only run
/// on an accepted replacement, then `edit::replace_wall` lands the write +
/// re-frame last (the `place_wall_route` order, `editing.rs:9916-9958`).
fn replace_wall_net(app: &mut App, x: i32, y: i32, target: u16, host: bool) {
    let Some(t) = app.world.tile(x, y).copied() else {
        return;
    };
    let old = t.wall;
    // `:63141-63153` — `targetWall >= WallID.Count`, `tile.wall == 0`,
    // `targetWall == 0`, `tile.wall == 350`, `KillWall_CheckFailure`
    // (dungeon 7/8/9/94-99 pre-Skeletron, temple 87 pre-Golem; `wall.rs:357-375`).
    let failure = (matches!(old, 7 | 8 | 9 | 94..=99) && !app.world.downed_skeletron)
        || (old == 87 && !app.world.downed_golem);
    if target >= edit::WALL_COUNT || old == 0 || target == 0 || old == edit::WALL_UNBREAKABLE
        || failure
    {
        return;
    }
    if host {
        // `:63154-63158` — the ten ladder bodies run on the host too; the
        // dust spawn block is refused at `netMode == 2` before its draws, so
        // only the ladder's `genRand` rolls advance the global stream (a
        // small scratch pool absorbs the refused writes, C0200/C0201/C0202).
        host_wall_dust_ladder(app, x, y, old, 10);
        // `:63159` — `KillWall_PlaySounds` after the dust bodies (the host
        // listener refuses at `netMode == 2` before any draw).
        app.audio.play_wall_break_sound(
            edit::kill_wall_sound(old),
            x as f32 * TILE_PX,
            y as f32 * TILE_PX,
            app.rngs.global(),
        );
        // `:63160` — `KillWall_DropItems` after the sound.
        let id = edit::kill_wall_drop(old);
        if id > 0 {
            let rng = app.rngs.global();
            // c2534 — `Item.NewItem(x*16, y*16, 16, 16)` rect centre.
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                1,
                Vec2::new(x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0),
            );
        }
    } else {
        // `:63154-63158` — ten `KillWall_MakeWallDust` bodies on the OLD wall.
        let ctx = app.spawn_ctx();
        let rng = app.rngs.global();
        crate::world_dust_wall::wall_break_burst(
            rng,
            app.disco,
            &mut app.dust,
            &ctx,
            &app.world,
            x,
            y,
            old,
            10,
        );
        // `:63159` — `KillWall_PlaySounds` after the dust bodies.
        app.audio.play_wall_break_sound(
            edit::kill_wall_sound(old),
            x as f32 * TILE_PX,
            y as f32 * TILE_PX,
            app.rngs.global(),
        );
        // `:63160` — the client still runs `KillWall_DropItems` -> `Item.NewItem`
        // at `netMode == 1`: the slot-400 item is not persisted, but the two
        // velocity `Main.rand` draws happen (`Item.cs:41912`, `:41941-41942`,
        // or the `ItemNoGravity` pair `:41936-41937`; `Prefix(0)` is draw-free
        // at `:505-508`) — c2537.
        let id = edit::kill_wall_drop(old);
        if id > 0 {
            let rng = app.rngs.global();
            let _ = rng.next_range(-30, 31);
            if crate::item::item_no_gravity(id) {
                let _ = rng.next_range(-30, 31);
            } else {
                let _ = rng.next_range(-40, -15);
            }
        }
    }
    // `:63161-63163` — `tile.wall = targetWall`, `ClearWallPaintAndCoating`
    // and `SquareWallFrame(x, y)` LAST (after the dust/sound/drop).
    let _ = edit::replace_wall(&mut app.world, x, y, target);
    app.world_key = None;
}

/// `WorldGen.KillTile`'s storing-TE early return (`WorldGen.cs:64284-64319`):
/// a fail/effectOnly hit on a stocked item frame 395 / dead-cells jar 698 /
/// weapons rack 471 / food platter 520 drops the held item and RETURNS before
/// the dust loop. The anchor decode + `TeKind` match mirror `te_item_break`
/// (`tr-core/edit/kill.rs:1041-1108`).
pub(crate) fn slope_pound_te_returns(
    world: &tr_core::World,
    tile: &tr_core::tile::Tile,
    x: i32,
    y: i32,
) -> bool {
    use tr_core::tile_entities::{TeData, TeKind};
    let (dx, dy, te) = match tile.kind {
        // `i - tile.frameX % 36 / 18, j - tile.frameY % 36 / 18` (frame).
        395 => (
            i32::from(tile.frame_x) % 36 / 18,
            i32::from(tile.frame_y) % 36 / 18,
            TeKind::ItemFrame,
        ),
        // `i - tile.frameX % 18 / 18, j - tile.frameY % 32 / 18` (jar).
        698 => (
            i32::from(tile.frame_x) % 18 / 18,
            i32::from(tile.frame_y) % 32 / 18,
            TeKind::DeadCellsDisplayJar,
        ),
        // `i - tile.frameX % 54 / 18, j - tile.frameY % 54 / 18` (rack).
        471 => (
            i32::from(tile.frame_x) % 54 / 18,
            i32::from(tile.frame_y) % 54 / 18,
            TeKind::WeaponsRack,
        ),
        // `TryGetAt<TEFoodPlatter>(i, j)` — the 1x1 platter.
        520 => (0, 0, TeKind::FoodPlatter),
        _ => return false,
    };
    let Some(entity) = world
        .tile_entities
        .get_at((x - dx) as i16, (y - dy) as i16)
    else {
        return false;
    };
    entity.kind == te && matches!(&entity.data, TeData::Item(Some(item)) if !item.is_air())
}

/// The pre-dispatch mark for the packet-17 `DefaultAssignNewItemsToPlayer`
/// scope (`MessageBuffer.cs:1207`, `Item.cs:41826-41829`, `:41945-41962`).
/// Below the 400-slot pool cap every spawn appends (`items.rs:1691-1698`), so
/// the length is enough; at capacity `push_world_drop` replaces the chosen slot
/// in place, so each existing slot's fingerprint is kept to spot the overwrite.
struct TileEditDropMark {
    len: usize,
    fingerprints: Vec<(u16, u16, u32, i32, u32, u32)>,
}

impl TileEditDropMark {
    /// `Item.NewItem`'s fixed `Main.item[400]` pool (`items.rs:1648`).
    const CAP: usize = 400;

    fn take(items: &[crate::item::ItemDrop]) -> Self {
        let fingerprints = if items.len() >= Self::CAP {
            items.iter().map(Self::fingerprint).collect()
        } else {
            Vec::new()
        };
        Self {
            len: items.len(),
            fingerprints,
        }
    }

    fn fingerprint(d: &crate::item::ItemDrop) -> (u16, u16, u32, i32, u32, u32) {
        (
            d.kind,
            d.prefix,
            d.count,
            d.age_ticks,
            d.pos.x.to_bits(),
            d.pos.y.to_bits(),
        )
    }

    fn created_slots(&self, items: &[crate::item::ItemDrop]) -> Vec<usize> {
        if self.fingerprints.is_empty() {
            return (self.len..items.len()).collect();
        }
        (0..items.len())
            .filter(|&i| {
                self.fingerprints
                    .get(i)
                    .is_none_or(|&f| f != Self::fingerprint(&items[i]))
            })
            .collect()
    }
}

/// The port of the `using (Item.DefaultAssignNewItemsToPlayer(whoAmI))`
/// scope around the `17` apply (`MessageBuffer.cs:1207-1208`): every drop the
/// dispatch spawned with `ownership == None` becomes
/// `ReserveForLocalPlayer` (`Item.cs:41945-41952`) — `enemyGrabDelayTime =
/// DefaultGrabDelay` (100), and on the host `ReserveFor(sender,
/// DefaultGrabDelay)`: the `net_reserved` hold plus the `22 ItemOwner`
/// broadcast (`WorldItem.cs:282-294`), as in `netglue.rs::host_placing_drop`.
/// A09-0015 / `Item.cs:41958-41962`: the spawn's `21 ItemState` (ownership
/// `ReserveForLocalPlayer` = 1) goes out BEFORE `ApplySpawnOwnership`'s
/// `22 ItemOwner`; otherwise the create branch of `apply_item_state` (and a
/// vanilla client's case 21) wipes the reservation when the `21` lands.
fn assign_sender_drops(
    app: &mut App,
    server: &net::Server,
    sender: u32,
    mark: &TileEditDropMark,
) {
    let slots = mark.created_slots(&app.items);
    for slot in slots {
        if let Some(drop) = app.items.get_mut(slot) {
            drop.apply_enemy_grab_delay();
        }
        let slot_i16 = slot as i16;
        if let Some(drop) = app.items.get(slot) {
            // `Item.cs:41958-41962`: `SendData(21, -1, -1, null, num,
            // (float)ownership)` runs before `ApplySpawnOwnership`; the diff
            // baseline stores the plain 0 so the next cadence pass does not
            // resend the slot (same pair as `host_placing_drop`,
            // `netglue.rs:6418-6428`).
            let baseline = App::item_state_of(slot_i16, drop, 0);
            let spawned = App::item_send_gate(slot_i16, drop, 1);
            app.net_item_last.insert(slot_i16, baseline);
            if let Some(msg) = spawned {
                server.broadcast(&msg);
            }
        }
        let (ox, oy) = app
            .items
            .get(slot)
            .map_or((0.0, 0.0), |d| (d.pos.x, d.pos.y));
        app.net_reserved.insert(slot_i16, (sender as u8, 100));
        server.broadcast(&S2c::ItemOwner(Box::new(net::ItemOwner {
            slot: slot_i16,
            reserved_for: sender as u8,
            hold: 100,
            // `ReserveFor` (`WorldItem.cs:282-294`) leaves the fresh
            // `grabDelayPlayer` at its 0 default (`:24`).
            grab_delay_player: 0,
            grab_delay: 0,
            x: ox,
            y: oy,
        })));
    }
}

/// The `17 TileManipulation` reader (`MessageBuffer.cs:1119-1288`) — the
/// host's apply + relay. `id` is the sender (`this.whoAmI`); the spam
/// counters (`:1141-1146`) are dormant (`Netplay.SpamCheck` defaults false,
/// `Netplay.cs:867` — the `-secure` flag is unported, ANALYSIS). The
/// unsent-section fail-force (`:1148-1151`) reads the slot's section latch.
/// The relay (`:1277-1287`) is verbatim: the survive-flag answers a 5-square,
/// the falling-kind placement that left the cell active sends nothing,
/// everything else relays as `17` to the others.
///
/// `num152` arrives as a raw `i16` (`:1124`); the `u16`/`u8` casts in the
/// arms below reproduce the C# unchecked `(ushort)`/`(byte)` conversions
/// (`:1181`, `:1264`, `:1269`) - negative values wrap, they are never
/// clamped to 0.
pub(crate) fn host_tile_edit(app: &mut App, server: &net::Server, id: u32, e: net::TileEdit) {
    // A09-0084 — `MessageBuffer.cs:1157-1341`: the C# `17` kind chain is
    // `0..=23`; the old port-private kind 24 frame edit is rejected (the
    // placement-tail frames now ride `20 SendTileSquare`, `Player.cs:41258-41299`).
    if e.kind > 23 {
        return;
    }
    let (x, y) = (e.x as i32, e.y as i32);
    let mut fail = e.value == 1; // `flag15` (`:1126`)
    if !in_world(&app.world, x, y, 3) {
        return; // `:1127-1130`
    }
    // `:1148-1151` — a section the peer never received forces the fail flag.
    if !server.is_section_sent(id, net::section_x(x), net::section_y(y)) {
        fail = true;
    }
    // `MapUpdateQueue.Add(num150, num151)` (`:1153`) — the message handler
    // calls it unconditionally; `Add`'s own `dedServ`/`generatingWorld`/
    // `!mapEnabled` gate (`MapUpdateQueue.cs:41-42`) is the port's
    // `queue_map_tile`.
    app.queue_map_tile(x, y);
    let mut survived = false; // `flag16`
    let mut relay_value = e.value;
    // `MessageBuffer.cs:1207-1208` — `using (Item.DefaultAssignNewItemsToPlayer(
    // whoAmI))` wraps the WHOLE `17` dispatch (`:1209-1328`): every drop spawned
    // by KillTile / KillWall / KillWire / KillActuator / ReplaceWall during this
    // apply belongs to the sender (c2467-c2469). Mark the drop pool before the
    // dispatch; `assign_sender_drops` reserves the new slots before the relay.
    let drop_mark = TileEditDropMark::take(&app.items);
    // The kind dispatch (`:1157-1275`), in the C#'s if-chain order.
    match e.kind {
        0 => {
            // `WorldGen.KillTile(x, y, fail)` (`:1159`). C# calls it on BOTH
            // the break and the fail arms: the fail tick does not remove the
            // cell but still plays the cue, converts the grass/brick family
            // and re-frames (`WorldGen.cs:63709-63736`) — a14-p01-4. The host
            // runs no dust (`Dust.cs:94-97`).
            if !fail {
                let shattered =
                    crate::world_sim::editing::replicated_break(app, Some(server), x, y, false, true);
                for (kx, ky) in shattered.0 {
                    // `AttemptFossilShattering`'s `SendData(17, -1, -1, null,
                    // 0, k, l)` (`WorldGen.cs:63507`) for each shattered fossil
                    // neighbour.
                    server.broadcast(&S2c::TileEdit(net::TileEdit {
                        kind: 0,
                        x: kx as i16,
                        y: ky as i16,
                        value: 0,
                        style: 0,
                    }));
                }
            } else {
                replicated_break_fail_checked(app, x, y, false, false);
            }
        }
        1 => {
            // `:1165-1174` — the survive check, then `PlaceTile(forced =
            // !survived, style)`. The forced flag bypasses the occupancy gate
            // only (`:59970`), so the forced arm falls back to the gate-free
            // default write when the item route refuses an occupied cell.
            let mut forced = true;
            if should_tile_survive(app, x, y) {
                survived = true;
                forced = false;
            }
            let kind = e.value as u16;
            let placed = if forced {
                place_tile_net(app, x, y, kind, e.style as i32, true, false)
            } else if place_tile_gate_open(app, x, y, kind) {
                // `PlaceTile(forced: false)` still runs the full acceptance
                // gate (an active cell / entity overlap blocks unless the new
                // kind is non-solid or the convert-on-place family applies).
                place_tile_net(app, x, y, kind, e.style as i32, false, false)
            } else {
                false
            };
            // A09-0032 / `WorldGen.PlaceTile`'s `BasicChest`/`BasicDresser` arm
            // (`WorldGen.cs:60705-60709` -> `PlaceChest` -> `Chest.CreateChest`,
            // `:58418`; 88 `Place3x2` :52681): the `17` kind 1 host path creates
            // the store slot for a chest/piggy-bank/dresser too (a client
            // normally rides `34 ChestUpdates`; this covers a malformed 17).
            if placed && matches!(kind, 21 | 88 | 467) {
                if let Some(obj) = tr_core::tileobject::object_tiles_at(&app.world, x, y) {
                    let _ = crate::chest::try_create_chest(
                        &mut app.world_chests,
                        obj.origin.x,
                        obj.origin.y,
                    );
                }
            }
            app.world_key = None;
        }
        2 => {
            // `WorldGen.KillWall(x, y, fail)` (`:1177`) — the full KillWall:
            // the progression refusal ORs into `fail` inside the seam
            // (`WorldGen.cs:60981`), the cue, 10/3-dust burst and re-frame
            // run on both arms, the host drops the wall item and the
            // re-frame drops, and the reader still relays
            // (`MessageBuffer.cs:1277-1287`).
            wall_break_net(app, x, y, fail, true);
        }
        3 => {
            // `WorldGen.PlaceWall(x, y, num191)` (`MessageBuffer.cs:1233` ->
            // `WorldGen.cs:75957-75976`): the `wall == 0` write + reframe. The
            // `!mute` `PlaySound(0, i * 16, j * 16)` tail (`:75971-75974`) is
            // refused by the legacy player at `netMode == 2`
            // (`LegacySoundPlayer.cs:386-389`), so only the client arm cues.
            let _ = edit::place_wall(&mut app.world, x, y, e.value as u16);
            app.world_key = None;
        }
        4 => {
            // `KillTile(fail, effectOnly: false, noItem: true)` (`:1185`) —
            // the actuator-rod break: the hit cell drops no item (the
            // cascade records still run). The fail tick still runs the cue +
            // conversions (`:63709-63736`, a14-p01-4); host dust is off.
            if !fail {
                let shattered =
                    crate::world_sim::editing::replicated_break(app, Some(server), x, y, true, true);
                for (kx, ky) in shattered.0 {
                    // `AttemptFossilShattering`'s `SendData(17, -1, -1, null,
                    // 0, k, l)` (`WorldGen.cs:63507`).
                    server.broadcast(&S2c::TileEdit(net::TileEdit {
                        kind: 0,
                        x: kx as i16,
                        y: ky as i16,
                        value: 0,
                        style: 0,
                    }));
                }
            } else {
                replicated_break_fail_checked(app, x, y, false, true);
            }
        }
        5 | 6 | 10 | 11 | 12 | 13 | 16 | 17 => {
            // The wire colours (`:1187-1237`): PlaceWire/KillWire ×4. The
            // C#'s sound 0 + the kill's 530 drop (`WorldGen.cs:58115`/
            // `:58126-58130`) — the host drops (`netMode != 1`).
            use tr_core::wiring::WireColor;
            let (color, place) = match e.kind {
                5 => (WireColor::Red, true),
                6 => (WireColor::Red, false),
                10 => (WireColor::Blue, true),
                11 => (WireColor::Blue, false),
                12 => (WireColor::Green, true),
                13 => (WireColor::Green, false),
                16 => (WireColor::Yellow, true),
                _ => (WireColor::Yellow, false),
            };
            let changed = if place {
                edit::place_wire(&mut app.world, x, y, color)
            } else {
                edit::kill_wire(&mut app.world, x, y, color)
            };
            if changed {
                // `WorldGen.PlaceWire`/`KillWire` (`WorldGen.cs:58115`/
                // `:58126`): `SoundEngine.PlaySound(0, i*16, j*16)`. The
                // host (`netMode == 2`) refuses in the legacy player before
                // any draw (`LegacySoundPlayer.cs:386-389`), so no cue runs
                // here.
                if !place {
                    let rng = app.rngs.global();
                    // A09-0258 / `WorldGen.cs:58719` + `Item.cs:41843`: the
                    // `Item.NewItem(i*16, j*16, 16, 16, 530)` rect centre is
                    // `(x*16+8, y*16+8)` — the centre seam (no +1 px bias).
                    crate::world_sim::items::spawn_item_drop_centre(
                        &mut app.items,
                        rng,
                        530,
                        1,
                        Vec2::new(x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0),
                    );
                    // The host runs no dust: `Dust.NewDust` early-returns on
                    // `netMode == 2` (`Dust.cs:94-97`, a14-p01-7).
                }
                app.world_key = None;
            }
        }
        7 => {
            // `WorldGen.PoundTile(x, y)` (`MessageBuffer.cs:1247-1250`,
            // `WorldGen.cs:82314-82347`) — the half-brick toggle, then
            // `KillTile(fail: true, effectOnly: true)` -> sound ->
            // `SquareTileFrame` in C# order (A06-0021/A06-0022).
            let holds = holds_items(&app.world_chests);
            if edit::pound_tile_write(&mut app.world, x, y, holds) {
                host_slope_pound_tail(app, x, y);
                // `WorldGen.cs:82333-82344`: a cleared half-brick pushes
                // every live player out of the cell to its top.
                if app.world.tile(x, y).is_some_and(|t| !t.half_brick()) {
                    lift_players_from_flattened_cell(app, x, y);
                }
            }
        }
        8 | 9 => {
            // `PlaceActuator`/`KillActuator` (`MessageBuffer.cs:1251-1254`/
            // `:1255-1258`).
            let changed = if e.kind == 8 {
                edit::place_actuator(&mut app.world, x, y)
            } else {
                edit::kill_actuator(&mut app.world, x, y)
            };
            if changed {
                // `WorldGen.PlaceActuator`/`KillActuator`
                // (`WorldGen.cs:58011`/`:58036`): the host's
                // `PlaySound(0, …)` refuses at `netMode == 2`
                // (`LegacySoundPlayer.cs:386-389`).
                if e.kind == 9 {
                    let rng = app.rngs.global();
                    // A09-0258 / `WorldGen.cs:58619` + `Item.cs:41843`: rect
                    // centre `(x*16+8, y*16+8)` through the centre seam.
                    crate::world_sim::items::spawn_item_drop_centre(
                        &mut app.items,
                        rng,
                        849,
                        1,
                        Vec2::new(x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0),
                    );
                    // The host runs no dust (`Dust.cs:94-97`, a14-p01-7).
                }
                app.world_key = None;
            }
        }
        14 => {
            // `WorldGen.SlopeTile(x, y, num152)` (`MessageBuffer.cs:1275-1278`,
            // `WorldGen.cs:82277-82312`) — write, then the effect-only/dust/
            // `SquareTileFrame` tail in C# order (A06-0021/A06-0022).
            let holds = holds_items(&app.world_chests);
            if edit::slope_tile_write(&mut app.world, x, y, e.value as u8, holds) {
                host_slope_pound_tail(app, x, y);
                // `WorldGen.cs:82293-82305`: a resulting slope of 0 pushes
                // every live player out of the cell to its top.
                if app.world.tile(x, y).is_some_and(|t| t.slope() == 0) {
                    lift_players_from_flattened_cell(app, x, y);
                }
            }
        }
        15 => {
            // `Minecart.FrameTrack(x, y, pound: true)` (`MessageBuffer.cs:1279-1282`,
            // default `mute: false`): the app-side full body returns the
            // `(pound & flag4) && !mute` fail tail (`Minecart.cs:1178-1181`),
            // which runs `WorldGen.KillTile(i, j, fail: true)`. On the host
            // (`netMode == 2`) the cue (`LegacySoundPlayer.cs:386-389`) and the
            // dust spawn (`Dust.cs:94-97`) are refused, but the `genRand` draws
            // of the 314 arm (`WorldGen.cs:69122-69129`: 3 per dust x 3 fail
            // dusts), the `SquareTileFrame` wake (`:64364`) and the case-314
            // 3x3 refit (`:86801-86805`) still run; the `!active()` early
            // return (`:64157-64160`) gates the whole tail. c2481 / c28628-c28636.
            let fail_kill = crate::minecart::frame_track_hammer(&mut app.world, x, y);
            app.world_key = None;
            if fail_kill && app.world.tile(x, y).is_some_and(|t| t.active()) {
                if let Some(t) = app.world.tile(x, y).copied() {
                    // C0200/C0201 — the 314 fail ladder's `genRand` rolls ride
                    // the global stream; `generating: true` refuses the dust
                    // before any draw into a small scratch pool.
                    host_tile_break_dust_ladder(app, x, y, &t, true);
                }
                let _ = edit::square_tile_frame_default(&mut app.world, x, y, app.rngs.global());
                crate::minecart::refit_tracks_around(&mut app.world, x, y, app.rngs.global());
            }
        }
        18 => {
            // `Wiring.PokeLogicGate` (`MessageBuffer.cs:1293-1297`) — the C#
            // RETURNS (no relay): `SetCurrentUser(whoAmI)` wraps the call and
            // the trailing no-arg `SetCurrentUser()` lands the net-mode
            // sentinel 255 (`Wiring.cs:77-88`, the netglue `HitSwitch` wrap).
            app.wiring.set_current_user(id as i32);
            app.wiring.poke_logic_gate(&mut app.world, x, y);
            app.wiring.set_current_user(255);
            app.world_key = None;
            return;
        }
        19 => {
            // `Wiring.Actuate` (`MessageBuffer.cs:1298-1302`) — same
            // `SetCurrentUser` wrap, RETURN, no relay.
            app.wiring.set_current_user(id as i32);
            let _ = app.wiring.actuate(&mut app.world, x, y);
            app.wiring.set_current_user(255);
            app.world_key = None;
            return;
        }
        20 => {
            // `:1303-1314` — the boulder break: `KillTile(x, y, flag15)`.
            // With `fail` the C# still runs the fail tick — the cue, the
            // grass/brick conversions and the re-frame — and only the
            // removal is skipped (`WorldGen.cs:63709-63736`, a14-p01-4).
            // The relay value is read AFTER the kill/normalise (`:1308`),
            // so a converted cell relays 0.
            if in_world(&app.world, x, y, 2) {
                let kind = app.world.tile(x, y).map(|t| t.kind);
                if !fail {
                    let shattered =
                        crate::world_sim::editing::replicated_break(app, Some(server), x, y, false, true);
                    for (kx, ky) in shattered.0 {
                        // `AttemptFossilShattering`'s `SendData(17, -1, -1,
                        // null, 0, k, l)` (`WorldGen.cs:63507`).
                        server.broadcast(&S2c::TileEdit(net::TileEdit {
                            kind: 0,
                            x: kx as i16,
                            y: ky as i16,
                            value: 0,
                            style: 0,
                        }));
                    }
                } else {
                    replicated_break_fail_checked(app, x, y, false, false);
                }
                let still = app
                    .world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && Some(t.kind) == kind);
                relay_value = if still { 1 } else { 0 };
                // `:1329-1339` returns after the relay: apply the sender
                // `DefaultAssignNewItemsToPlayer` scope (`MessageBuffer.cs:1207`)
                // to this arm's drops here (`SendData(17)` follows `KillTile`'s
                // `Item.NewItem` in C#).
                assign_sender_drops(app, server, id, &drop_mark);
                // `:1311` — the relay goes to EVERYONE (ignoreClient -1).
                server.broadcast(&S2c::TileEdit(net::TileEdit {
                    value: relay_value,
                    ..e
                }));
            }
            return;
        }
        21 => {
            // `WorldGen.ReplaceTile(x, y, (ushort)num152, num153)` (`:1315-1317`)
            // — the smart-cursor block swap (the `edit::replace` family,
            // W4-g48; the former `liquid.rs:709` cited skip is closed).
            let _ = replace_tile_apply(app, Some(server), x, y, e.value as u16, e.style as i32, true);
        }
        22 => {
            // `WorldGen.ReplaceWall(x, y, (ushort)num152)` (`:1319-1322`).
            replace_wall_net(app, x, y, e.value as u16, true);
        }
        23 => {
            // `:1323-1327` — the slope-set pound: `CanPoundTile` gates, then
            // `slope(num152)` + `PoundTile` (whose own `CanPoundTile` gate +
            // toggle, then the effect-only/dust/reframe tail, A06-0021).
            let holds = holds_items(&app.world_chests);
            if edit::can_pound_tile(&app.world, x, y, false, holds) {
                if let Some(t) = app.world.tile_mut(x, y) {
                    t.set_slope(e.value as u8);
                }
                let holds = holds_items(&app.world_chests);
                if edit::pound_tile_write(&mut app.world, x, y, holds) {
                    host_slope_pound_tail(app, x, y);
                    // `WorldGen.cs:82333-82344` (via `PoundTile`): a cleared
                    // half-brick pushes every live player out of the cell.
                    if app.world.tile(x, y).is_some_and(|t| !t.half_brick()) {
                        lift_players_from_flattened_cell(app, x, y);
                    }
                }
            }
        }
        _ => {}
    }
    // `MessageBuffer.cs:1207-1208` — the `DefaultAssignNewItemsToPlayer(whoAmI)`
    // scope closes after the dispatch: reserve every drop the apply spawned for
    // the sender (c2467-c2469).
    assign_sender_drops(app, server, id, &drop_mark);
    // The relay (`:1329-1339`).
    if survived {
        // `SendTileSquare(-1, x, y, 5)` (`:1281`) — the centred 5-square.
        let range = tile_square(app, x - 2, y - 2, 5, 5);
        // The `20` relay filter reads the raw `SendTileSquare` arguments
        // (`NetMessage.cs:1817`), not the clamped wire body.
        server.relay_tile_square_raw(
            &S2c::SectionRange(Box::new(range)),
            None,
            5,
            x - 2,
            y - 2,
        );
    } else {
        let falling_active = (e.kind == 1 || e.kind == 21)
            && tr_core::falling::is_falling_kind(e.value as u16)
            && !app.world.tile_active(x, y);
        if !falling_active {
            server.broadcast_except(
                &S2c::TileEdit(net::TileEdit {
                    value: relay_value,
                    ..e
                }),
                id,
            );
        }
    }
}

/// The flatten player-push shared by `WorldGen.SlopeTile`
/// (`WorldGen.cs:82296-82305`) and `WorldGen.PoundTile` (`:82335-82344`):
/// every live player whose box intersects the cell's 16x16 rectangle rides to
/// the cell top (`position.Y = rectangle.Y - height`), the drop booked in
/// `gfxOffY`. Same push as `world_sim::editing::lift_player_from_flattened_cell`
/// for the `17` reader's kind 7/14/23 arms, plus the `remote_players` snapshot
/// loop (`Main.player[k]`); `PlayerNet` carries no `gfxOffY`, so only the
/// peer's snapshot Y moves.
fn lift_players_from_flattened_cell(app: &mut App, x: i32, y: i32) {
    // A09-0259 / `WorldGen.cs:82296-82299` + `:82335-82338`: the C#
    // `rectangle.Intersects(new Rectangle((int)position.X, (int)position.Y,
    // width, height))` truncates each player's position to `i32` and uses its
    // live `width`/`height` (the peer's mount-aware `PlayerNet::hitbox()`).
    let rect_x = x * TILE_PX as i32;
    let rect_y = y * TILE_PX as i32;
    if let Some(p) = app.player.as_mut() {
        let (px, py) = (p.x as i32, p.y as i32);
        let (w, h) = (p.width as i32, p.height as i32);
        if !p.dead
            && px + w > rect_x
            && px < rect_x + TILE_PX as i32
            && py + h > rect_y
            && py < rect_y + TILE_PX as i32
        {
            p.gfx_off_y += p.y + p.height - rect_y as f32;
            p.y = rect_y as f32 - p.height;
        }
    }
    for peer in app.remote_players.values_mut() {
        let (hx, hy, hw, hh) = peer.hitbox();
        if !peer.dead
            && hx + hw > rect_x
            && hx < rect_x + TILE_PX as i32
            && hy + hh > rect_y
            && hy < rect_y + TILE_PX as i32
        {
            peer.y = rect_y as f32 - hh as f32;
        }
    }
}

/// The `17` reader's client half (`MessageBuffer.cs:1171-1341`, the
/// `netMode == 1` path): the same kind dispatch WITHOUT the spam/section
/// gates and the relay; kind 0 additionally clears the local crack book
/// (`HitTile.ClearAllTilesAtThisLocation`, `:1212-1215`).
///
/// As in the host half, the `u16`/`u8` casts are the C# unchecked
/// `(ushort)`/`(byte)` conversions of the raw `i16` `num152` (`:1176`),
/// not clamps.
pub(crate) fn client_tile_edit(app: &mut App, e: net::TileEdit) {
    // A09-0084 — same `0..=23` C# chain whitelist as the host half.
    if e.kind > 23 {
        return;
    }
    let (x, y) = (e.x as i32, e.y as i32);
    let fail = e.value == 1;
    if !in_world(&app.world, x, y, 3) {
        return;
    }
    // `MapUpdateQueue.Add(num150, num151)` (`:1205`) runs for netMode 1 too —
    // the call is unconditional; the gate lives inside the port of `Add`.
    app.queue_map_tile(x, y);
    match e.kind {
        0 => {
            if !fail {
                // The client's KillTile spawns no drops (`netMode != 1`
                // gate, `WorldGen.cs:63860`) — the items arrive as `21`.
                // A06-0071: kind 0 is `KillTile(x, y, fail)` with the default
                // `noItem: false` (`MessageBuffer.cs:1211`), so the
                // `FixExploitManEaters.SpotProtected` early return
                // (`WorldGen.cs:64178-64183`) must stay active; only kind 4
                // (actuator rod) passes `noItem: true` (`:1237`).
                crate::world_sim::editing::replicated_break(app, None, x, y, false, false);
                // `:1212-1215` — the crack book clears at the broken cell.
                let world = &app.world;
                app.hit_tile.clear_this_tile(
                    x,
                    y,
                    |wx, wy| world.tile_active(wx, wy),
                    |wx, wy| world.tile(wx, wy).map_or(0, |t| t.wall),
                );
            } else {
                // `WorldGen.KillTile(x, y, flag23)` (`:1211`) runs on the
                // fail arm too: the cue, the 3-dust burst, the grass/brick
                // conversions and the re-frame (a14-p01-4 / a14-g19-2). The
                // crack book clears only on `!flag23` (`:1212-1215`).
                replicated_break_fail_checked(app, x, y, true, false);
            }
        }
        1 => {
            // The C# still evaluates `CheckTileBreakability2_ShouldTileSurvive`
            // (`:1220`), but it early-returns `false` on `Main.netMode == 1`
            // (`WorldGen.cs:62489-62492`), so `forced` stays true and the
            // client force-places (`:59970` bypasses the occupancy gate).
            let kind = e.value as u16;
            place_tile_net(app, x, y, kind, e.style as i32, true, true);
            app.world_key = None;
        }
        2 => {
            // `WorldGen.KillWall(x, y, flag23)` (`:1229`) — the same full
            // body; the client plays the cue and draws the 10 (3 on fail)
            // dust puffs, but spawns no persistent drop (`Item.cs:41912`).
            wall_break_net(app, x, y, fail, false);
        }
        3 => {
            // `WorldGen.PlaceWall(x, y, num191)` (`MessageBuffer.cs:1233` ->
            // `WorldGen.cs:75957-75976`): the `wall == 0` write +
            // `SquareWallFrame` (the core `edit::place_wall`) then the `!mute`
            // `SoundEngine.PlaySound(0, i * 16, j * 16)` tail (`:75971-75974`)
            // — the int-overload case-0 Dig cue with its two bare-global-stream
            // draws (`LegacySoundPlayer.cs:440-452`; the handler runs outside
            // every SwapRandom, `Main.cs:16895`).
            if edit::place_wall(&mut app.world, x, y, e.value as u16) {
                app.audio.play_place_sound(
                    (0, 1),
                    x as f32 * TILE_PX,
                    y as f32 * TILE_PX,
                    app.rngs.global(),
                );
            }
            app.world_key = None;
        }
        4 => {
            if !fail {
                crate::world_sim::editing::replicated_break(app, None, x, y, true, false);
            } else {
                // The fail tick: cue + dust + conversions (a14-p01-4).
                replicated_break_fail_checked(app, x, y, true, true);
            }
        }
        5 | 6 | 10 | 11 | 12 | 13 | 16 | 17 => {
            use tr_core::wiring::WireColor;
            let (color, place) = match e.kind {
                5 => (WireColor::Red, true),
                6 => (WireColor::Red, false),
                10 => (WireColor::Blue, true),
                11 => (WireColor::Blue, false),
                12 => (WireColor::Green, true),
                13 => (WireColor::Green, false),
                16 => (WireColor::Yellow, true),
                _ => (WireColor::Yellow, false),
            };
            let changed = if place {
                edit::place_wire(&mut app.world, x, y, color)
            } else {
                edit::kill_wire(&mut app.world, x, y, color)
            };
            if changed {
                // `WorldGen.PlaceWire`/`KillWire` (`WorldGen.cs:58115`/
                // `:58126`): the int-overload `PlaySound(0, i*16, j*16)` —
                // attenuation gate, then case 0's `Next(3)` variation pick +
                // `Next(-10, 11) * 0.01` pitch on the bare global stream
                // (`LegacySoundPlayer.cs:440-452`; the reader runs outside
                // every SwapRandom, S1-E-21i).
                app.audio.play_place_sound(
                    (0, 1),
                    x as f32 * TILE_PX,
                    y as f32 * TILE_PX,
                    app.rngs.global(),
                );
                // The client's KillWire drops nothing (`netMode != 1` gate,
                // `WorldGen.cs:58128`) but still emits the five puffs
                // (`:58132-58135`).
                if !place {
                    wire_kill_dust(app, x, y);
                }
                app.world_key = None;
            }
        }
        7 => {
            // `WorldGen.PoundTile(x, y)` (`MessageBuffer.cs:1247-1250`): the
            // half-brick toggle then the `KillTile(fail: true, effectOnly:
            // true)` dust, the Dig 0 cue and `SquareTileFrame`
            // (`WorldGen.cs:82314-82347`).
            let holds = holds_items(&app.world_chests);
            if edit::can_pound_tile(&app.world, x, y, false, holds) {
                if let Some(t) = app.world.tile_mut(x, y) {
                    t.flags ^= tr_core::tile::FLAG_HALF_BRICK;
                }
                client_slope_pound_tail(app, x, y);
                // `WorldGen.cs:82333-82344`: a cleared half-brick pushes
                // every live player out of the cell to its top.
                if app.world.tile(x, y).is_some_and(|t| !t.half_brick()) {
                    lift_players_from_flattened_cell(app, x, y);
                }
            }
        }
        8 | 9 => {
            let changed = if e.kind == 8 {
                edit::place_actuator(&mut app.world, x, y)
            } else {
                edit::kill_actuator(&mut app.world, x, y)
            };
            if changed {
                // `WorldGen.PlaceActuator`/`KillActuator`
                // (`WorldGen.cs:58011`/`:58036`): the int-overload
                // `PlaySound(0, i*16, j*16)` (case-0 `Next(3)` +
                // `Next(-10, 11)` on the bare global stream,
                // `LegacySoundPlayer.cs:440-452`).
                app.audio.play_place_sound(
                    (0, 1),
                    x as f32 * TILE_PX,
                    y as f32 * TILE_PX,
                    app.rngs.global(),
                );
                if e.kind == 9 {
                    // `KillActuator`'s five type-50 puffs (`WorldGen.cs:58032-58035`).
                    wire_kill_dust(app, x, y);
                }
                app.world_key = None;
            }
        }
        14 => {
            // `WorldGen.SlopeTile(x, y, num152)` (`:1225`): `halfBrick(false)`
            // + `slope(num152)`, then the fail-dust / Dig 0 / `SquareTileFrame`
            // tail (`WorldGen.cs:82277-82312`).
            let holds = holds_items(&app.world_chests);
            if edit::can_pound_tile(&app.world, x, y, false, holds) {
                if let Some(t) = app.world.tile_mut(x, y) {
                    t.flags &= !tr_core::tile::FLAG_HALF_BRICK;
                    t.set_slope(e.value as u8);
                }
                client_slope_pound_tail(app, x, y);
                // `WorldGen.cs:82293-82305`: a resulting slope of 0 pushes
                // every live player out of the cell to its top (c2480).
                if app.world.tile(x, y).is_some_and(|t| t.slope() == 0) {
                    lift_players_from_flattened_cell(app, x, y);
                }
            }
        }
        15 => {
            // `Minecart.FrameTrack(x, y, pound: true)` (`MessageBuffer.cs:1279-1282`,
            // default `mute: false`): the app-side full body also reports the
            // `(pound & flag4) && !mute` fail tail (`Minecart.cs:1178-1181`),
            // which runs `WorldGen.KillTile(i, j, fail: true)`. The 314 slice
            // mirrors the hammer pound (`world_sim/editing.rs` TrackHammer):
            // Item52 cue (`WorldGen.cs:64186`, `kill_tile_sound(314)`), the 3
            // fail dusts (`:64328-64332`), the `SquareTileFrame` wake
            // (`:64364`) and the 3x3 case-314 refit (`:86801-86805`), all on
            // the bare global stream (the message handler runs outside every
            // SwapRandom). c2481.
            let fail_kill = crate::minecart::frame_track_hammer(&mut app.world, x, y);
            if fail_kill && app.world.tile(x, y).is_some_and(|t| t.active()) {
                let sounds = edit::kill_tile_sound_with_rng(314, 0, true, app.rngs.global());
                let (px, py) = (x as f32 * TILE_PX, y as f32 * TILE_PX);
                for cue in [sounds.primary, sounds.extra, sounds.shatter]
                    .into_iter()
                    .flatten()
                {
                    app.audio.play_kill_cue(cue, px, py, app.rngs.global());
                }
                if let Some(t) = app.world.tile(x, y).filter(|t| t.active()).copied() {
                    let ctx = app.spawn_ctx();
                    let rng = app.rngs.global();
                    crate::world_dust_tile::tile_break_burst(
                        rng,
                        app.disco,
                        &mut app.dust,
                        &ctx,
                        &app.world,
                        x,
                        y,
                        &t,
                        true,
                    );
                }
                let _ = edit::square_tile_frame_default(&mut app.world, x, y, app.rngs.global());
                crate::minecart::refit_tracks_around(&mut app.world, x, y, app.rngs.global());
            }
            app.world_key = None;
        }
        21 => {
            // The client runs the same `ReplaceTile` — the `netMode == 1`
            // gates inside skip the drops, the fossil chain and the rigged
            // switch (the loot arrives as `21`, the break relays as `17`).
            let _ = replace_tile_apply(app, None, x, y, e.value as u16, e.style as i32, false);
        }
        18 => {
            app.wiring.poke_logic_gate(&mut app.world, x, y);
            app.world_key = None;
        }
        19 => {
            let _ = app.wiring.actuate(&mut app.world, x, y);
            app.world_key = None;
        }
        20 => {
            // The host's boulder relay (`:1259`): the client kills too (no
            // drops — the `netMode != 1` gate). A `fail` still runs the fail
            // tick (cue + dust + conversions + re-frame) without removing the
            // cell, exactly like the host arm (a14-p01-4).
            if in_world(&app.world, x, y, 2) {
                if !fail {
                    // C0199 / `MessageBuffer.cs:1307`: `WorldGen.KillTile(
                    // num189, num190, flag23)` with the default `noItem: false`,
                    // so `FixExploitManEaters.SpotProtected` stays active
                    // (`WorldGen.cs:64180`), like host kind 20 and client kind 0.
                    crate::world_sim::editing::replicated_break(app, None, x, y, false, false);
                } else {
                    replicated_break_fail_checked(app, x, y, true, false);
                }
            }
        }
        22 => {
            // `WorldGen.ReplaceWall(x, y, (ushort)num152)` (`:1269`) — the
            // client draws the ten wall puffs and plays the old wall's cue
            // (`WorldGen.cs:63154-63160`), no drop (the loot arrives as `21`).
            replace_wall_net(app, x, y, e.value as u16, false);
        }
        23 => {
            // `:1271-1275` — the slope-set pound: `CanPoundTile` gates, then
            // `slope(num152)` + `PoundTile` (`WorldGen.cs:82314-82347`).
            let holds = holds_items(&app.world_chests);
            if edit::can_pound_tile(&app.world, x, y, false, holds) {
                if let Some(t) = app.world.tile_mut(x, y) {
                    t.set_slope(e.value as u8);
                }
                let holds = holds_items(&app.world_chests);
                if edit::can_pound_tile(&app.world, x, y, false, holds) {
                    if let Some(t) = app.world.tile_mut(x, y) {
                        t.flags ^= tr_core::tile::FLAG_HALF_BRICK;
                    }
                    client_slope_pound_tail(app, x, y);
                    // `WorldGen.cs:82333-82344` (via `PoundTile`): a cleared
                    // half-brick pushes every live player out of the cell
                    // (c2480).
                    if app.world.tile(x, y).is_some_and(|t| !t.half_brick()) {
                        lift_players_from_flattened_cell(app, x, y);
                    }
                }
            }
        }
        _ => {}
    }
}

/// The `16 PlayerLifeMana` reader's apply half (`MessageBuffer.cs:1095-1117`):
/// the host stores the sender's health (`:1100-1111`, the id forced to the
/// sender, `statLifeMax` floored at 20 by the decode, `dead` derived) and
/// relays to the others (`:1114`). The client arm stores a peer's health.
/// The local-echo skip (`:1098`) never fires on the port's wire (the host
/// relays with `ignoreClient = sender`).
pub(crate) fn host_player_hp(app: &mut App, server: &net::Server, id: u32, hp: i16, max_hp: i16) {
    // a14-g02-11 — the C# writes `Main.player[num145]` unconditionally
    // (`MessageBuffer.cs:1156-1163`): the slot entry exists for every
    // `CONNECTED` peer, and `16` is on the gate whitelist before `12
    // PlayerSpawn` created the port's snapshot. Create it on demand instead
    // of dropping a pre-spawn health update.
    let p = app.remote_players.entry(id).or_default();
    p.id = id;
    p.hp = hp as i32;
    p.max_hp = (max_hp as i32).max(20);
    p.dead = p.hp <= 0; // `:1111`
    // c2485 — C# relays `Main.player[num145].statLifeMax` (`MessageBuffer.cs:1159`
    // floors it at 20; `NetMessage.cs:528` writes the stored value), not the
    // raw incoming parameter.
    let wire_max_hp = p.max_hp as i16;
    server.broadcast_except(
        &S2c::PlayerHp {
            player_id: id as u8,
            hp,
            max_hp: wire_max_hp,
        },
        id,
    ); // `:1114`
}

/// The `16` client half: a peer's health lands in the snapshot store (created
/// on demand for a pre-spawn slot, the C# `Main.player[num145]` always
/// existing — a14-g02-11).
pub(crate) fn client_player_hp(app: &mut App, player_id: u8, hp: i16, max_hp: i16) {
    // `MessageBuffer.cs:1150`: `if (num145 != Main.myPlayer || Main.ServerSideCharacter)`
    // — the port has no ServerSideCharacter, so a `16` naming the local slot
    // is dropped instead of creating a phantom remote peer (c2952).
    if player_id as u32 == app.local_id {
        return;
    }
    let id = player_id as u32;
    let p = app.remote_players.entry(id).or_default();
    p.id = id;
    p.hp = hp as i32;
    p.max_hp = (max_hp as i32).max(20);
    p.dead = p.hp <= 0; // `:1111`
    // a14-g19-8: a revived peer clears the `135 DeadPlayer` ghost alpha.
    if p.hp > 0 {
        p.immune_alpha = 0;
    }
}

/// `Main.teamColor[team]` (`Main.cs:6657-6662`) — the PVP chat line's colour
/// (`MessageBuffer.cs:1864`). An out-of-range team reads white (the C# would
/// throw; the wire byte is 0..5 in practice). `i32` = the `Player.team`
/// field's type (the g48/g49 union widened `PlayerNet.team` to `i32`).
pub(crate) fn team_color(team: i32) -> [u8; 3] {
    match team {
        1 => [218, 59, 59],
        2 => [59, 218, 85],
        3 => [59, 149, 218],
        4 => [242, 221, 100],
        5 => [224, 100, 242],
        _ => [255, 255, 255],
    }
}

/// The `19 ToggleDoorState` reader (`MessageBuffer.cs:1299-1334`): the
/// action byte maps 0/1 door open/close, 2/3 trapdoor, 4/5 tall gate; the
/// direction normalises `!= 0` to 1 else -1 (`:1306`) and the host relays
/// the normalised byte (`:1330`). The trapdoor/tall-gate shifts run the
/// `edit::shift_trapdoor`/`shift_tall_gate` canonical bodies (W4-c42
/// `edit/shift.rs`, the research/95 union-exec — landed byte-identical on
/// this lane; the former `npc_ai_town.rs` cited skip is closed).
pub(crate) fn host_door_toggle(app: &mut App, server: &net::Server, id: u32, d: net::DoorToggle) {
    let (x, y) = (d.x as i32, d.y as i32);
    if !in_world(&app.world, x, y, 3) {
        return; // `:1304`
    }
    let dir = if d.direction != 0 { 1 } else { -1 }; // `num47` (`:1306`)
    apply_door_action(app, d.action, x, y, dir, true);
    // `:1330` — the relay carries the NORMALISED direction byte.
    server.broadcast_except(
        &S2c::DoorToggle(net::DoorToggle {
            direction: if dir == 1 { 1 } else { 0 },
            ..d
        }),
        id,
    );
}

/// The `19` client half: the same action dispatch, no relay.
pub(crate) fn client_door_toggle(app: &mut App, d: net::DoorToggle) {
    let (x, y) = (d.x as i32, d.y as i32);
    if !in_world(&app.world, x, y, 3) {
        return;
    }
    let dir = if d.direction != 0 { 1 } else { -1 };
    apply_door_action(app, d.action, x, y, dir, false);
}

/// The `19` action switch (`MessageBuffer.cs:1307-1327`). The door open/close
/// run the `tr_core::edit` seams (the same `WorldGen.OpenDoor`/`CloseDoor`
/// the interaction path uses); the close is `forced: true` (`:1313`). The
/// sounds are the seams' own (`WorldGen.cs:37727`/:31908) — the message
/// handler's bare-stream precedent (S1-E-21i).
fn apply_door_action(app: &mut App, action: u8, x: i32, y: i32, dir: i32, host: bool) {
    match action {
        0 => {
            // `WorldGen.OpenDoor(x, y, num47)` (`MessageBuffer.cs:1361-1363`,
            // `WorldGen.cs:38046-38202`). A09-0260: the C# order is
            // validate/scan -> per cut / 165 / drip cell full `KillTile(num7,
            // l)` (`KillTile_PlaySounds` -> drops -> `KillTile_MakeTileDust`
            // -> clear/`SquareTileFrame`, `:38125-38132`) -> `PlaySound(8)`
            // (`:38143`) -> 2x3 door write -> 4x4 `TileFrame` (`:38194-38200`).
            // `open_door_prepare` validates and names the cut cells; each
            // cell's dust ladder (host, `Dust.cs:94-97`) runs BEFORE its core
            // kill, and the client (or the listen-host local client, A09-0278)
            // replays cue + dust, then the door sound, then `open_door_commit`
            // writes + reframes.
            let mut drops = Vec::new();
            if let Some(plan) = edit::open_door_prepare(
                &mut app.world,
                x,
                y,
                dir,
                &mut drops,
                app.rngs.global(),
            ) {
                for &(kx, ky) in &plan.cut_cells {
                    let Some(tile) = app.world.tile(kx, ky).copied() else {
                        continue;
                    };
                    if host {
                        // Host `netMode == 2`: the cue is refused before any
                        // draw (`LegacySoundPlayer.cs:386-389`); the dust
                        // ladder still draws on `genRand` before `Dust.NewDust`
                        // early-returns (`Dust.cs:94-97`).
                        host_tile_break_dust_ladder(app, kx, ky, &tile, false);
                    }
                    // A09-0278 — the local listen-host client receives the
                    // relayed `19` (`MessageBuffer.cs:1362`/`:1382`) and runs
                    // `WorldGen.OpenDoor` at `netMode == 1`, so the cut cells'
                    // `KillTile_PlaySounds` (`:64186`) cue + picker draws and
                    // the `KillTile_MakeTileDust` burst (`:64328-64332`) reach
                    // the host's own screen too (c2488), BEFORE the cell's
                    // core kill/reframe.
                    {
                        let sounds = edit::kill_tile_sound_with_rng(
                            tile.kind,
                            tile.frame_x,
                            false,
                            app.rngs.global(),
                        );
                        let (px, py) = (kx as f32 * TILE_PX, ky as f32 * TILE_PX);
                        for cue in [sounds.primary, sounds.extra, sounds.shatter]
                            .into_iter()
                            .flatten()
                        {
                            app.audio.play_kill_cue(cue, px, py, app.rngs.global());
                        }
                        let ctx = app.spawn_ctx();
                        let rng = app.rngs.global();
                        crate::world_dust_tile::tile_break_burst(
                            rng,
                            app.disco,
                            &mut app.dust,
                            &ctx,
                            &app.world,
                            kx,
                            ky,
                            &tile,
                            false,
                        );
                    }
                    // The cell's `KillTile` body (drops record + clear +
                    // `SquareTileFrame`) at its C# position, after the dust.
                    if let Some(kill) = edit::kill_tile(
                        &mut app.world,
                        kx,
                        ky,
                        false,
                        app.rngs.global(),
                    ) {
                        drops.extend(kill.object_drops);
                    }
                }
                app.audio.play_door_sound(
                    true,
                    x as f32 * TILE_PX,
                    y as f32 * TILE_PX,
                    app.rngs.global(),
                );
                let _ = edit::open_door_commit(&mut app.world, &plan, None);
                // A09-0085 / `WorldGen.cs:64489` — `KillTile_DropItems` is
                // `Main.netMode != 1`-gated: the client spawns nothing (the
                // host drops the cut/165/drip cells and sends the `21`s).
                if host {
                    spawn_object_drops(app, drops);
                }
                app.world_key = None;
            }
        }
        1 => {
            // `WorldGen.CloseDoor(x, y, forced: true)` (`:1313`) — the
            // forced close skips the occupancy gate (the wired caller).
            let mut drops = Vec::new();
            if edit::close_door(&mut app.world, x, y, true, &|_, _| false, &mut drops, None, app.rngs.global()) {
                app.audio.play_door_sound(
                    false,
                    x as f32 * TILE_PX,
                    y as f32 * TILE_PX,
                    app.rngs.global(),
                );
                if host {
                    spawn_object_drops(app, drops);
                }
                app.world_key = None;
            }
        }
        2 | 3 => {
            // `WorldGen.ShiftTrapdoor(x, y, num47 == 1, 1/0)` (`:1316`/
            // `:1319`): action 2 passes `onlyCloseOrOpen: 1` (CLOSE-only —
            // the `:51450` open branch gates `!= 1`), action 3 passes 0
            // (OPEN-only — the `:51534` close branch gates `!= 0`); the C#
            // call sites, not the wiring default −1. The canonical body is
            // the W4-c42 `edit/shift.rs`
            // (research/95 §2 union-exec: paint + fullbright coating, the
            // in-body per-site cues incl. the refusal thud, `touch()`, the
            // injected `can_kill` slice). No wiring flood runs on the
            // message handler — `wire_skips: None` (the C#
            // `Main.netMode != 1 && Wiring.running` gate is false here).
            let only = if action == 2 { 1 } else { 0 };
            // The entity half of `Collision.EmptyTile(ignoreTiles: true)`
            // (research/95 §8.1): the REAL player/peer/NPC box overlap (the
            // `cell_blocked` reader convention) — tr-core carries no entity
            // store, so the closure injects it.
            let (mut res, cue) = {
                let (player, peers, npcs) = (&app.player, &app.remote_players, &app.npcs);
                let blocked =
                    |x: i32, y: i32| entity_cell_blocked(player.as_ref(), peers, npcs, x, y);
                edit::shift_trapdoor(
                    &mut app.world,
                    x,
                    y,
                    dir == 1,
                    only,
                    &blocked,
                    app.rngs.global(),
                )
            };
            // The in-body cues (`PlaySound(8/9)` at the adjusted anchor) play
            // on the bare global stream — the message handler runs outside
            // every SwapRandom (S1-E-21i).
            if let Some((cx, cy)) = cue {
                app.audio
                    .play_door_sound(true, cx as f32, cy as f32, app.rngs.global());
            } else if let Some((cx, cy)) = res.refuse_cue {
                app.audio
                    .play_door_sound(false, cx as f32, cy as f32, app.rngs.global());
            }
            // A09-0085 — `KillTile(num5, ...)` on netMode 1 never reaches
            // `KillTile_DropItems` (`WorldGen.cs:64489`): no drops on a client.
            if host {
                spawn_object_drops(app, res.object_drops);
                // c27867 — the trapdoor close's cut/drip `KillTile_DropItems`
                // (`WorldGen.cs:52094-52100`) resolve through `cell_drops` on
                // the bare global stream (the same one the shift ran on).
                crate::world_sim::editing::spawn_cell_kills(app, &res.cell_kills, None);
            }
            // A06-0032 — the trailing `TileFrame` loop's remaining `TileKill`
            // channels (check-level events, `liquid_wakes`, hit-cell cues) on
            // the bare global stream.
            if !res.tail.is_blank() {
                let tail = std::mem::take(&mut res.tail);
                crate::world_sim::editing::resolve_net_edit_kills(app, vec![tail]);
            }
            app.world_key = None;
        }
        4 | 5 => {
            // `WorldGen.ShiftTallGate(x, y, closing, forced: true)` (`:1322`/
            // `:1325`): action 4 opens (`closing: false`), 5 closes; the
            // reader ALWAYS passes `forced: true` — the entity gate is
            // skipped entirely (the closure is never consulted). The
            // canonical W4-c42 body: alternate-0 def decode of kind 388,
            // the padding-free row walk, the radius-4 reframe superset.
            let (mut res, cue) = {
                let (player, peers, npcs) = (&app.player, &app.remote_players, &app.npcs);
                let blocked =
                    |x: i32, y: i32| entity_cell_blocked(player.as_ref(), peers, npcs, x, y);
                edit::shift_tall_gate(
                    &mut app.world,
                    x,
                    y,
                    action == 5,
                    true,
                    &blocked,
                    app.rngs.global(),
                )
            };
            if let Some((cx, cy)) = cue {
                app.audio
                    .play_door_sound(true, cx as f32, cy as f32, app.rngs.global());
            }
            // A09-0085 — same `netMode != 1` drop gate (`WorldGen.cs:64489`).
            if host {
                spawn_object_drops(app, res.object_drops);
                // A06-0032 — the trailing `TileFrame` loop's nested `KillTile`
                // channels (`cell_kills` + the remaining record: check-level
                // events, `liquid_wakes`, hit-cell cues) on the bare global stream.
                crate::world_sim::editing::spawn_cell_kills(app, &res.cell_kills, None);
            }
            if !res.tail.is_blank() {
                let tail = std::mem::take(&mut res.tail);
                crate::world_sim::editing::resolve_net_edit_kills(app, vec![tail]);
            }
            app.world_key = None;
        }
        _ => {}
    }
}

/// The door seams' object drops (`edit::ObjectDrop` → `registry::tile_drop`,
/// the `doors.rs` `interaction_events` shape) on the bare global stream. The
/// record's own item override wins (`d.item`, the sunflower 63 / TE drops /
/// the Life Fruit 1291) over the registry lookup, and the spawn uses the
/// C# `Item.NewItem` rect centre [`edit::ObjectDrop::spawn_center_px`]
/// (`WorldGen.cs:64577-64591`; the same resolution as
/// `world_sim/editing.rs::break_drop_events`).
pub(crate) fn spawn_object_drops(app: &mut App, drops: Vec<edit::ObjectDrop>) {
    for d in drops {
        if let Some(id) = d
            .item
            .map(|item| item as u16)
            .or_else(|| crate::registry::object_drop(d.tile_kind, d.style))
        {
            let rng = app.rngs.global();
            let (px, py) = d.spawn_center_px();
            // c2534 — `spawn_center_px` is the `Item.NewItem` rect CENTRE
            // (`Item.cs:41841-41843` → `worldItem.Center = center`, `:41928`);
            // the spawn seam expects a centre (`spawn_item_drop_centre` places
            // the 16x16 box at `centre - SIZE/2`), not the tile top-left.
            // Explicit prefixes (TE stored items / rack 334) ride the carried
            // prefix seam (`Item.NewItem(..., item.prefix)`).
            match d.prefix {
                Some(prefix) => crate::world_sim::items::spawn_item_drop_centre_prefix(
                    &mut app.items,
                    rng,
                    id,
                    1,
                    Vec2::new(px, py),
                    prefix.clamp(0, i32::from(u16::MAX)) as u16,
                ),
                None => crate::world_sim::items::spawn_item_drop_centre(
                    &mut app.items,
                    rng,
                    id,
                    1,
                    Vec2::new(px, py),
                ),
            }
        }
    }
}

/// The `30 TogglePVP` reader (`MessageBuffer.cs:1851-1867`): the host forces
/// the id to the sender (`:1854-1857`), stores `hostile` (`:1859`), relays
/// (`:1862`) and broadcasts the team-coloured chat line (`:1863-1864`,
/// `Lang.mp[11]` on / `Lang.mp[12]` off, `NetworkText.FromKey(key, name)`).
pub(crate) fn host_toggle_pvp(app: &mut App, server: &net::Server, id: u32, hostile: bool) {
    let team = app
        .remote_players
        .get(&id)
        .map(|p| p.team)
        .unwrap_or(0);
    if let Some(p) = app.remote_players.get_mut(&id) {
        p.hostile = hostile; // `:1859`
    }
    server.broadcast_except(
        &S2c::TogglePvp(net::TogglePvp {
            player_id: id as u8,
            hostile,
        }),
        id,
    ); // `:1862`
    // `:1863-1864` — the chat fan-out. The C# broadcasts to EVERYONE (no
    // ignoreClient); the port's `NetTextModule` relay is the same shape
    // (`host_module`'s TEXT arm). The keyed text resolves through the lang
    // manager (`{0}` = the player's name).
    let name = server.slot_name(id);
    let key = if hostile { 11 } else { 12 };
    // C0698 — `NetworkText.FromKey(obj.Key, player.name)` (`MessageBuffer.cs:1939`):
    // keyed on the wire so every client resolves `LegacyMultiplayer.11/12` in
    // its own culture; the host's local line resolves the same keyed text.
    let wire = crate::chat::WireText::key(
        &format!("LegacyMultiplayer.{key}"),
        vec![crate::chat::WireText::literal(name)],
    );
    let color = team_color(team);
    app.chat
        .new_text_rng(wire.resolve(), color, app.rngs.global());
    server.broadcast(&S2c::NetModule {
        module: crate::app::netmodules::module_id::TEXT,
        body: crate::app::netmodules::ServerMessage::net_text_body(
            255,
            &wire,
            net::Rgb(color[0], color[1], color[2]),
        ),
    });
}

/// The `30` client half (`MessageBuffer.cs:1858-1859`): a peer's PvP flag
/// lands in the snapshot store (the chat line arrives as the `82` module).
pub(crate) fn client_toggle_pvp(app: &mut App, player_id: u8, hostile: bool) {
    if let Some(p) = app.remote_players.get_mut(&(player_id as u32)) {
        p.hostile = hostile;
    }
}

/// The `34` client half (`MessageBuffer.cs:2124-2157`): the direct
/// placement/destroy pass — `PlaceChestDirect`/`PlaceDresserDirect` write the
/// tiles + the store slot at the host's index, `DestroyChestDirect` removes
/// it; the refusal (-1) kills the tile. Sound 0 plays on a placement.
///
/// a14-g03-11: the host half that used to live in this file
/// (`net_apply::place_chest` + a second `net_apply::host_chest_updates`) had
/// no caller — the live `34` handler is `App::host_chest_updates` in
/// `netglue.rs` — and its `place_chest` bypassed the
/// `tr_core::edit::can_kill_tile` `Chest.CanDestroyChest` gate the live path
/// keeps, so it was deleted.
pub(crate) fn client_chest_updates(app: &mut App, u: net::ChestUpdates) {
    let (x, y) = (u.x as i32, u.y as i32);
    let style = u.style as i32;
    let id = u.chest as i32;
    match u.action {
        0 | 4 => {
            if id == -1 {
                // C0699 — `WorldGen.KillTile(num17, num18)` (`MessageBuffer.cs:2204`/
                // `:2222`) has the default `noItem: false`: SpotProtected stays active.
                crate::world_sim::editing::replicated_break(app, None, x, y, false, false);
                return;
            }
            // `SoundEngine.PlaySound(0, x*16, y*16)` (`MessageBuffer.cs:2207`/
            // `:2216`/`:2225`) — a14-p02-2: the per-case dispatcher (case 0 =
            // the Dig family's `Next(3)`+`Next(-10, 11)`), not the pinned
            // `play_at("Dig_1")`. c2494/c2495/c2496/c2497: the message handler
            // runs outside every SwapRandom (`Netplay.UpdateInMainThread`,
            // `Main.cs:17170`), so the draws ride the bare global stream.
            app.audio.play_kill_cue(
                (0, 1),
                x as f32 * TILE_PX,
                y as f32 * TILE_PX,
                app.rngs.global(),
            );
            let kind = if u.action == 0 { 21 } else { 467 };
            crate::chest::place_chest_direct(app, x, y, kind, style, id);
            app.world_key = None;
        }
        2 => {
            if id == -1 {
                // C0699 — `MessageBuffer.cs:2213`: default `noItem: false`.
                crate::world_sim::editing::replicated_break(app, None, x, y, false, false);
                return;
            }
            // `SoundEngine.PlaySound(0, x*16, y*16)` (`MessageBuffer.cs:2207`/
            // `:2216`/`:2225`) — a14-p02-2: the per-case dispatcher (case 0 =
            // the Dig family's `Next(3)`+`Next(-10, 11)`), not the pinned
            // `play_at("Dig_1")`. c2494/c2495/c2496/c2497: the message handler
            // runs outside every SwapRandom (`Netplay.UpdateInMainThread`,
            // `Main.cs:17170`), so the draws ride the bare global stream.
            app.audio.play_kill_cue(
                (0, 1),
                x as f32 * TILE_PX,
                y as f32 * TILE_PX,
                app.rngs.global(),
            );
            crate::chest::place_dresser_direct(app, x, y, 88, style, id);
            app.world_key = None;
        }
        _ => {
            // The destroy default (`:2153-2156`).
            crate::chest::destroy_chest_direct(app, x, y, id);
            // C0699 — `MessageBuffer.cs:2230`: default `noItem: false`.
            crate::world_sim::editing::replicated_break(app, None, x, y, false, false);
            app.world_key = None;
        }
    }
}

/// The `35 PlayerHeal` reader (`MessageBuffer.cs:2235-2252`): the host forces
/// the id to the sender (`:2238-2241`), raises `HealEffect` for a peer
/// (`:2243-2246`), and relays (`:2247-2250`). A09-0086: Host & Play runs the
/// local client half at `netMode == 1` (`whoAmI == 0 != num168`), so the
/// host's own screen receives the relayed 35 and calls
/// `Main.player[id].HealEffect(amount)` — the listen host spawns the peer's
/// heal text and spends the `CombatText.NewText` jitter draws on the bare
/// global stream (the client half, `client_player_heal`).
pub(crate) fn host_player_heal(app: &mut App, server: &net::Server, id: u32, amount: i16) {
    server.broadcast_except(
        &S2c::PlayerHeal(net::PlayerHeal {
            player_id: id as u8,
            amount,
        }),
        id,
    ); // `:2247-2250`
    // A09-0086 — local listen-host client half (the server's loopback 35).
    client_player_heal(app, id as u8, amount);
}

/// The `35` client half: a peer's heal text (`Player.HealEffect`,
/// `Player.cs:4511-4518` — `CombatText.NewText` at the peer's position with
/// the HealLife colour, the raw amount).
pub(crate) fn client_player_heal(app: &mut App, player_id: u8, amount: i16) {
    amount_effect_at_peer(app, player_id as u32, amount, crate::combat_text::HEAL_LIFE);
}

/// The `43` client half: a peer's mana text (`Player.ManaEffect`,
/// `Player.cs:4520-4527` — `CombatText.NewText` with `CombatText.HealMana`).
/// A09-0086: also called by the host's `43` reader for the listen host.
pub(crate) fn client_player_mana(app: &mut App, player_id: u8, amount: i16) {
    amount_effect_at_peer(app, player_id as u32, amount, crate::combat_text::HEAL_MANA);
}

/// `Player.HealEffect`/`Player.ManaEffect` for a remote peer — the floating
/// amount at the peer's snapshot position (the port's `PlayerNet` is the C#
/// `Main.player[id]`). The draws ride the bare global stream (the message
/// handler's S1-E-21i precedent).
fn amount_effect_at_peer(app: &mut App, peer: u32, amount: i16, color: [u8; 4]) {
    let Some(p) = app.remote_players.get(&peer) else {
        return;
    };
    // c2501/c2502/c2503 — `Player.HealEffect` (`Player.cs:4513`) builds the
    // rectangle from the TRUNCATED `(int)position.X/Y`; `CombatText.NewText`
    // flips the text by the LOCAL player's `gravDir` (`CombatText.cs:93-97`).
    let (px, py) = ((p.x as i32) as f32, (p.y as i32) as f32);
    let grav_dir = app.player.as_ref().map_or(1.0, |lp| lp.grav_dir);
    let text = (amount as i32).to_string();
    let size = match app.lookups.combat_text_font.as_ref() {
        Some(f) => crate::ui::text::font_text_size(f, &text),
        None => [text.chars().count() as f32 * 8.0, 10.0],
    };
    let location = crate::combat_text::Rect {
        x: px,
        y: py,
        width: player::WIDTH,
        height: player::HEIGHT,
    };
    crate::combat_text::spawn_amount(
        &mut app.combat_texts,
        location,
        color,
        amount as i32,
        false,
        false,
        size,
        grav_dir,
        crate::bug_net::role_net_mode(&app.net),
        app.rngs.global(),
    );
}

/// The `36 SyncPlayerZone` reader (`MessageBuffer.cs:2178-2201`): the host
/// forces the id to the sender (`:2180-2184`), stores the six bytes
/// (`:2187-2192`), latches the `zone5[0]` rising edge into
/// `NPC.Spawner.SpawnFaelings` (`:2195-2198` — the live
/// `spawner::spawn_faelings` seam, W4-g48; the Shimmerfly 677 kind is
/// rowed (`kind_from_net_id(677)` resolves), the scan draws run verbatim)
/// and relays (`:2199`).
pub(crate) fn host_player_zone(app: &mut App, server: &net::Server, id: u32, z: net::PlayerZone) {
    let was_faeling = app
        .remote_players
        .get(&id)
        .is_some_and(|p| p.zone.zone5.0 & 1 != 0);
    if let Some(p) = app.remote_players.get_mut(&id) {
        // The single `PlayerNet::zone` representation of the 36 state
        // (`MessageBuffer.cs:2262-2267`); the c27 duplicate fields are gone.
        p.zone = net::PlayerZone { player_id: id as u8, ..z };
    }
    // `:2195-2198` — the faeling edge: `NPC.Spawner.SpawnFaelings(player16)`
    // on the zone5[0] rising edge (W4-g48 — the seam is live; the Shimmerfly
    // 677 kind is rowed, the scan's draws run verbatim either
    // way, `spawner::spawn_faelings`). The peer's snapshot position stands
    // in for the C# `Main.player[num129]`; the draws ride the bare global
    // stream (the message handler's S1-E-21i precedent).
    let now_faeling = z.zone5.0 & 1 != 0;
    if !was_faeling && now_faeling {
        if let Some(p) = app.remote_players.get(&id) {
            let (px, py) = (p.x, p.y);
            let center = (px + player::WIDTH * 0.5, py + player::HEIGHT * 0.5);
            // `CheckNotSpawningOnScreen` (`NPC.cs:5451-5469`) walks all 255
            // `Main.player` slots: the host's local player plus every
            // connected peer (the `world_sim/npcs.rs` screen list).
            let screen_players: Vec<crate::spawner::ScreenPlayer> = {
                let dual = app
                    .world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
                let mut v = Vec::with_capacity(1 + app.remote_players.len());
                if let Some(lp) = app.player.as_ref() {
                    v.push(crate::spawner::ScreenPlayer {
                        center: lp.center(),
                        inside_unbreakable_walls: dual
                            && app.scene_metrics.inside_unbreakable_walls,
                    });
                }
                let mut ids: Vec<u32> = app.remote_players.keys().copied().collect();
                ids.sort_unstable();
                for pid in ids {
                    let peer = &app.remote_players[&pid];
                    let c = (
                        peer.x + player::WIDTH * 0.5,
                        peer.y + player::HEIGHT * 0.5,
                    );
                    v.push(crate::spawner::ScreenPlayer {
                        center: c,
                        inside_unbreakable_walls: dual
                            && tr_core::scene::inside_unbreakable_walls(
                                &app.world,
                                (c.0 / TILE_PX) as i32,
                                (c.1 / TILE_PX) as i32,
                            ),
                    });
                }
                v
            };
            // A03-0025 / `NPC.cs:5985`: `GetSpawnArea(player, ...)` reads the
            // zone sender's held item / scope and the dual-dungeon underground
            // safe-area bands. The peer snapshot carries the selected hotbar
            // slot (`PlayerNet::selected` + inventory) but no scope / zone-band
            // state (defaults false, like the spawner SlotView).
            let area = crate::spawner::SpawnAreaInputs {
                selected_item: p
                    .inventory
                    .get(&(p.selected as i16))
                    .map_or(0u16, |it| if it.kind > 0 { it.kind as u16 } else { 0 }),
                scope: false,
                dual_dungeons_seed: app
                    .world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS),
                zone_overworld_height: false,
                zone_sky_height: false,
            };
            let world = &app.world;
            let npcs = &mut app.npcs;
            let rng = app.rngs.global();
            let spawned = crate::spawner::spawn_faelings(
                world,
                npcs,
                (px, py),
                area,
                center,
                &screen_players,
                rng,
            );
            if spawned > 0 {
                app.world_key = None;
            }
        }
    }
    server.broadcast_except(
        &S2c::PlayerZone(net::PlayerZone {
            player_id: id as u8,
            ..z
        }),
        id,
    ); // `:2199`
}

/// The `36` client half: a peer's zone words land in the snapshot store.
pub(crate) fn client_player_zone(app: &mut App, z: net::PlayerZone) {
    if let Some(p) = app.remote_players.get_mut(&(z.player_id as u32)) {
        // The single `PlayerNet::zone` representation (`MessageBuffer.cs:
        // 2262-2267`), wire id kept.
        p.zone = z;
    }
}

/// The `40 SyncTalkNPC` reader (`MessageBuffer.cs:2256-2270`): the host
/// forces the id to the sender (`:2258-2262`), applies `SetTalkNPC`
/// (`Player.cs:4375-4390` — the talk index + the host-side bestiary chat
/// registration, `:4379-4382`) and relays (`:2267`).
pub(crate) fn host_talk_npc(app: &mut App, server: &net::Server, id: u32, npc: i16) {
    if let Some(p) = app.remote_players.get_mut(&id) {
        p.talk_npc = if npc >= 0 { Some(npc) } else { None };
    }
    // `Player.SetTalkNPC`'s `netMode != 1` bestiary arm (`Player.cs:4367-
    // 4370`): `Main.BestiaryTracker.Chats.RegisterChatStartWith(nPC)`
    // (`NPCWasChatWithTracker.cs:21-30`) — the set add is gated on the
    // first-time edge (`bool flag = !_chattedWithPlayer.Contains(...)`), the
    // add runs `TryGrantingBestiary100PercentAchievement` (`:32-41`), and the
    // host (`netMode == 2`) broadcasts `NetBestiaryModule.SerializeChat(npc
    // .netID)` only on that edge (`:26-29`, the module-4 Chat body: u8 2 +
    // i16 net id, `NetBestiaryModule.cs:35-42`).
    let chat_entry = if npc >= 0 {
        let entry = app
            .npcs
            .get(npc as usize)
            .and_then(|n| crate::bestiary::try_entry_for_npc(n.kind, n.slime));
        if let Some(entry) = entry {
            let newly = !app.bestiary.was_chat_with(entry.credit_id);
            app.bestiary.set_was_chat_with_directly(entry.credit_id);
            if newly {
                let _ = app.try_grant_bestiary_100_net();
                Some(entry)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    if let Some(entry) = chat_entry {
        let body = crate::app::netmodules::BestiaryKill {
            kind: 2,
            npc_net_id: entry.net_id as i16,
            kill_count: 0,
        }
        .encode();
        server.broadcast(&S2c::NetModule {
            module: crate::app::netmodules::module_id::BESTIARY,
            body,
        });
    }
    server.broadcast_except(
        &S2c::TalkNpc(net::TalkNpc {
            player_id: id as u8,
            npc,
        }),
        id,
    ); // `:2267`
}

/// The `40` client half: a peer's talk index lands in the snapshot store
/// (the client's `SetTalkNPC` bestiary arm is `netMode != 1`-gated off).
pub(crate) fn client_talk_npc(app: &mut App, player_id: u8, npc: i16) {
    if let Some(p) = app.remote_players.get_mut(&(player_id as u32)) {
        p.talk_npc = if npc >= 0 { Some(npc) } else { None };
    }
}

/// The `20 SectionRange` body for a `SendTileSquare(whoAmi, x, y, w, h)`
/// (`NetMessage.cs:2627-2630`) — the live tiles read back out.
pub(crate) fn tile_square(app: &App, x: i32, y: i32, w: i32, h: i32) -> net::SectionRange {
    // The C# writer clamps the origin into the world before reading the
    // tiles (`NetMessage.cs:545-572`, L7-12).
    let (x, y, w, h) = net::clamp_tile_square(
        x,
        y,
        w,
        h,
        app.world.width,
        app.world.height,
    );
    let (wi, hi) = (i32::from(w), i32::from(h));
    let mut records = Vec::with_capacity((wi * hi) as usize);
    // `NetMessage.cs:584-587`: x in the OUTER loop, y inner — the wire is
    // x-major (`records[i]` = `(x + i / h, y + i % h)`), AUDIT a14-n16-1.
    for dx in 0..wi {
        for dy in 0..hi {
            records.push(app.tile_record_at(i32::from(x) + dx, i32::from(y) + dy));
        }
    }
    net::SectionRange {
        x,
        y,
        w,
        h,
        change_type: 0,
        records,
    }
}

/// The `17` kind-21 `WorldGen.ReplaceTile` apply (`WorldGen.cs:62558-62580`,
/// W4-g48 — the `edit::replace` family). The C# tail order: dust → sound →
/// `KillTile_DropItems(includeLargeObjectDrops: true)` →
/// `AttemptFossilShattering` → the rigged-chest switch → the replacement.
/// `server: Some` is the host (the drops spawn, the fossil chain runs with
/// its `17` relays, the rigged chest fires `HitSwitch` + `59`); `None` is
/// the client (the dust burst spawns and the drop table + `Item.NewItem`
/// draws still run, but the persistent spawn, the fossil chain and the
/// rigged chest are host-only — the loot arrives as `21` messages). Returns
/// whether the replacement ran (the gates refused otherwise); the caller's
/// relay runs either way (`:1277`).
fn replace_tile_apply(
    app: &mut App,
    server: Option<&net::Server>,
    x: i32,
    y: i32,
    target: u16,
    style: i32,
    host: bool,
) -> bool {
    let Some(mut plan) = edit::replace_tile_prepare(&app.world, x, y, target) else {
        return false;
    };
    let (ax, ay) = (plan.x, plan.y);
    let old = plan.old;
    // `KillTile_GetTileDustAmount(fail: false)` + the MakeTileDust burst
    // (`WorldGen.cs:63179-63183`): `Dust.NewDust` refuses at `netMode == 2`
    // (the host, `Dust.cs:94-97`) only after the ladder's `genRand` draws, so
    // the host replays the ladder on the global stream without spawning dust
    // (A06-0022, [`host_tile_break_dust_ladder`]); the client runs the full
    // burst into `app.dust`.
    if host {
        host_tile_break_dust_ladder(app, ax, ay, &old, false);
    } else {
        let ctx = app.spawn_ctx();
        let rng = app.rngs.global();
        crate::world_dust_tile::tile_break_burst(
            rng,
            app.disco,
            &mut app.dust,
            &ctx,
            &app.world,
            ax,
            ay,
            &old,
            false,
        );
    }
    // `KillTile_PlaySounds(x, y, fail: false, tileSafely)` (`:62575`) — the
    // ORIGINAL cell's cue table, on the moved anchor. a14-p02-2: the faithful
    // per-case dispatcher (the same one `block_swap`'s `play_kill_sounds` runs)
    // carries the C# picker's `Main.rand` draws (`WorldGen.cs:63556-63559`) —
    // case 0's `Next(3)`+`Next(-10, 11)`, case 21's `Next(3)`, case 2's style
    // table — on the bare global stream (the `17` reader runs outside every
    // `SwapRandom`, `Main.cs:17170` -> `DoUpdateInWorld` `:18012`/`:18034`).
    let sounds =
        edit::kill_tile_sound_with_rng(old.kind, old.frame_x, false, app.rngs.global());
    let (px, py) = (ax as f32 * TILE_PX, ay as f32 * TILE_PX);
    for cue in [sounds.primary, sounds.extra, sounds.shatter]
        .into_iter()
        .flatten()
    {
        app.audio.play_kill_cue(cue, px, py, app.rngs.global());
    }
    // `KillTile_DropItems(x, y, tileSafely, includeLargeObjectDrops: true)`
    // (`:62576`, `WorldGen.cs:63948-63962`): the large-object switch
    // (chest/dresser/campfire, `:63973-63986`) overrides the per-cell drop,
    // then the per-cell slice runs — the SAME `break_drop_events` hit-cell
    // path the break uses (no held item: no staff/axe). This runs on the
    // CLIENT too: `KillTile_DropItems`/`Item.NewItem` have no `netMode == 1`
    // gate, so the drop-table rolls and the prefix/velocity draws execute
    // (into the shared dummy slot 400, `Item.cs:41912`); only the persistent
    // spawn is host-only (the loot arrives as `21`).
    let large: Option<u16> = match old.kind {
        21 | 467 => Some(crate::chest::get_item_drop_chests(
            i32::from(old.frame_x) / 36,
            old.kind == 467,
        )),
        88 => Some(crate::chest::item_drop_dressers(i32::from(old.frame_x) / 54)),
        215 => Some(crate::chest::campfire_item_drop(i32::from(old.frame_x) / 54)),
        _ => None,
    };
    let hit = crate::world_sim::editing::HitCell {
        x: ax,
        y: ay,
        kind: old.kind,
        frame_x: old.frame_x,
        frame_y: old.frame_y,
    };
    let ctx = crate::world_sim::editing::drop_ctx(app);
    let rect_centre = (
        ax as f32 * TILE_PX + TILE_PX * 0.5,
        ay as f32 * TILE_PX + TILE_PX * 0.5,
    );
    let mut rolls: Vec<(u16, u32, f32, f32)> = Vec::new();
    if let Some(id) = large.filter(|id| *id > 0) {
        rolls.push((id, 1, rect_centre.0, rect_centre.1));
    } else {
        let kill = edit::TileKill { kind: old.kind, ..Default::default() };
        let (events, _portals) = crate::world_sim::editing::break_drop_events_centred(
            &kill,
            &app.world,
            Some(hit),
            false,
            0,
            app.rngs.global(),
            &ctx,
        );
        rolls.extend(events);
    }
    if host {
        for (id, count, px, py) in rolls {
            let rng = app.rngs.global();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                count,
                Vec2::new(px, py),
            );
        }
        // `AttemptFossilShattering(x, y, tileSafely, fail: false)` (`:62577`,
        // `WorldGen.cs:63484-63513`): the desert fossil 404's 3x3 chain on the
        // bare global stream (the `17` reader runs outside every `SwapRandom`),
        // with the `fossilBreak` guard and the `17` relay per shattered cell
        // (`:63507`).
        let shattered =
            crate::world_sim::editing::attempt_fossil_shattering_net(app, ax, ay, &old);
        for (k, l) in shattered {
            if let Some(server) = server {
                // `SendData(17, -1, -1, null, 0, k, l)` (`:63507`) — kind 0,
                // value/style 0.
                server.broadcast(&S2c::TileEdit(net::TileEdit {
                    kind: 0,
                    x: k as i16,
                    y: l as i16,
                    value: 0,
                    style: 0,
                }));
            }
        }
        // The rigged-chest probe (`:62586-62590`): BEFORE the swap (the
        // frame check reads the OLD tiles). `IsChestRigged` = the 467
        // frameX/36 == 4 Dead Man's Chest (`netglue::is_rigged`).
        if tr_core::tiledata::SET_BASIC_CHEST.has(target)
            && crate::app::netglue::is_rigged(&app.world, ax, ay)
        {
            app.wiring.hit_switch(&mut app.world, ax, ay);
            // a14-p02-4(b) — `SoundEngine.PlaySound(28, px, py, 0)` for the
            // trip: the block_swap local trip drains the same click queue
            // (`block_swap.rs`, `WorldGen.cs:62586-62590`). The host's
            // positioned gate refuses (netMode 2), draw-free.
            for (px, py) in app.wiring.take_switch_clicks() {
                app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.global(),
                );
            }
            if let Some(server) = server {
                server.broadcast(&S2c::HitSwitch(net::HitSwitch {
                    x: ax as i16,
                    y: ay as i16,
                }));
            }
        }
    } else {
        // Client: `Item.NewItem` targets the shared dummy slot 400
        // (`Item.cs:41912`) — the prefix roll and the velocity draws run,
        // nothing persists into `app.items` and no `21` is sent.
        let mut sink = Vec::new();
        for (id, count, px, py) in rolls {
            let rng = app.rngs.global();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut sink,
                rng,
                id,
                count,
                Vec2::new(px, py),
            );
        }
    }
    // The seed-flag reads (`Main.onlyShimmerOceanWorlds` —
    // `SpecialSeedFeatures.cs:93` / `Main.cs:2674-2684`; the plain-tenth
    // arm `:62637`).
    use tr_core::seeds::SeedFlags;
    let s = app.world.seeds;
    let rainbow_sand = s.contains(SeedFlags::DRUNK)
        && s.contains(SeedFlags::TENTH_ANNIVERSARY)
        && !s.contains(SeedFlags::REMIX)
        && !s.contains(SeedFlags::ZENITH)
        && !s.contains(SeedFlags::NOT_THE_BEES);
    let tenth_plain = s.contains(SeedFlags::TENTH_ANNIVERSARY)
        && !s.contains(SeedFlags::REMIX)
        && !s.contains(SeedFlags::NOT_THE_BEES)
        && !s.contains(SeedFlags::DONT_STARVE);
    // `ReplaceTile_EliminateNaturalExtras`' `KillTile(x, y±1)`
    // (`WorldGen.cs:63259-63272`) captures its `tileCache` at entry: snapshot
    // the two candidate cells BEFORE the kills clear/overwrite them — the
    // post-kill tile no longer carries the pre-kill frames the drop tables and
    // the dust loop read (`KillTile_GetItemDrops`' `tileCache`, `:63964`).
    let extra_up = app.world.tile(ax, ay - 1).filter(|t| t.active()).copied();
    let extra_down = app.world.tile(ax, ay + 1).filter(|t| t.active()).copied();
    let hit_of = |t: &tr_core::Tile, ex: i32, ey: i32| crate::world_sim::editing::HitCell {
        x: ex,
        y: ey,
        kind: t.kind,
        frame_x: t.frame_x,
        frame_y: t.frame_y,
    };
    // ponytail: snapshot the chest cells that hold items so `holds` borrows this
    // local vec instead of `app.world_chests` (a live slice borrow of `app`
    // here spans the host `&mut app` calls below up to `commit_write`).
    let holds_at: Vec<(i32, i32)> = app
        .world_chests
        .iter()
        .filter(|c| c.slots.iter().any(|s| s.kind > 0 && s.count > 0))
        .map(|c| c.tile)
        .collect();
    let holds_cells: &[(i32, i32)] = &holds_at;
    let holds = move |x: i32, y: i32| holds_cells.contains(&(x, y));
    let single_arm = !(tr_core::tiledata::SET_BASIC_CHEST.has(target)
        || tr_core::tiledata::SET_BASIC_DRESSER.has(target)
        || tr_core::tiledata::SET_CAMPFIRES.has(target));
    if single_arm {
        // `ReplaceTile_EliminateNaturalExtras` (`WorldGen.cs:63259-63272`) —
        // `KillTile(x, y - 1)` then `KillTile(x, y + 1)`, BEFORE the target
        // write (`:63219-63221`). Each is a FULL `KillTile` on the message
        // handler's bare global stream (`genRand` is `Main.rand`,
        // `WorldGen.cs:4349`; the `17` reader runs outside every
        // `SwapRandom`, `Main.cs:17170`): cue (`:64186`) -> dust on the
        // client (`:64328-64332`, `Dust.NewDust` refuses at `netMode == 2`)
        // -> host `KillTile_DropBait` + `KillTile_DropItems` (`:64489-64493`)
        // -> clear/reframe (`:64514-64548`).
        for (dy, pre) in [(-1, extra_up), (1, extra_down)] {
            let Some(pre_tile) = pre else { continue };
            if !edit::natural_extra_qualifies(&app.world, ax, ay, dy) {
                continue;
            }
            let (ex, ey) = (ax, ay + dy);
            let hit = hit_of(&pre_tile, ex, ey);
            // `KillTile_PlaySounds` (`:64186`) on the global stream, with the
            // pre-kill `frame_x` for the style table and the 147/224
            // `genRand.Next(2)` picker (c2529).
            let sounds = edit::kill_tile_sound_with_rng(
                hit.kind,
                hit.frame_x,
                false,
                app.rngs.global(),
            );
            let (px, py) = (ex as f32 * TILE_PX, ey as f32 * TILE_PX);
            for cue in [sounds.primary, sounds.extra, sounds.shatter]
                .into_iter()
                .flatten()
            {
                app.audio.play_kill_cue(cue, px, py, app.rngs.global());
            }
            // `KillTile_MakeTileDust` loop (`:64328-64332`): the host replays
            // the ladder on the global stream without spawning dust (A06-0022),
            // the client runs the full burst.
            if host {
                host_tile_break_dust_ladder(app, ex, ey, &pre_tile, false);
            } else {
                let ctx = app.spawn_ctx();
                let rng = app.rngs.global();
                crate::world_dust_tile::tile_break_burst(
                    rng,
                    app.disco,
                    &mut app.dust,
                    &ctx,
                    &app.world,
                    ex,
                    ey,
                    &pre_tile,
                    false,
                );
            }
            // The `KillTile` body (clear + cascade + reframe) on the global
            // stream.
            let Some((_, _, kill)) =
                edit::eliminate_natural_extra(&mut app.world, ax, ay, dy, app.rngs.global())
            else {
                continue;
            };
            // `ReplaceTile_EliminateNaturalExtras`' `KillTile(x, y±1)` are FULL
            // kills: on the host (`netMode != 1`) they run `KillTile_DropBait`
            // + `KillTile_DropItems` and the cascade's per-cell drops
            // (`WorldGen.cs:64489-64493`, `:64577-64591`) — bait first, then
            // the hit cell's `cell_drops`, the nested `cell_kills`, herbs,
            // piles, pots and the object records (a18-021). The client
            // discards the drops (the loot arrives as `21`).
            if host {
                if !kill.survived && !kill.suppress_cell_drop {
                    crate::world_sim::editing::kill_tile_drop_bait(app, &hit, true);
                }
                let ctx = crate::world_sim::editing::drop_ctx(app);
                {
                    let rng = app.rngs.global();
                    crate::world_sim::items::spawn_prefixed_object_drops(
                        &mut app.items,
                        rng,
                        &kill.object_drops,
                    );
                }
                let (drops, _portals) =
                    crate::world_sim::editing::break_drop_events_centred(
                        &kill,
                        &app.world,
                        Some(hit),
                        false,
                        0,
                        app.rngs.global(),
                        &ctx,
                    );
                for (id, count, px, py) in drops {
                    let rng = app.rngs.global();
                    // c2534 — every centred record spawns at `centre - SIZE/2`
                    // through the centre seam (the C# `WorldItem` box top-left).
                    crate::world_sim::items::spawn_item_drop_centre(
                        &mut app.items,
                        rng,
                        id,
                        count,
                        Vec2::new(px, py),
                    );
                }
                crate::world_sim::editing::drain_pot_spawns(app, &ctx);
            }
        }
    }
    edit::replace_tile_commit_write(
        &mut app.world,
        &mut plan,
        target,
        style,
        holds,
        rainbow_sand,
        tenth_plain,
        app.rngs.global(),
    );
    // The `SquareTileFrame` tail's Check*/torch kills (`WorldGen.cs:63256`):
    // `plan.kills` carries the full `TileKill` records; the host resolves
    // their drops (the client's loot arrives as `21`, like the extras above).
    if host {
        let tail: Vec<edit::TileKill> = std::mem::take(&mut plan.kills)
            .into_iter()
            .map(|(_, _, kill)| kill)
            .collect();
        if !tail.is_empty() {
            crate::world_sim::editing::resolve_net_edit_kills(app, tail);
        }
    }
    app.world_key = None;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// a18-001 — the flower family `3/24/110/201/637` rides the C#
    /// `IsFitToPlaceFlowerIn` arm (`WorldGen.cs:60104-60178`); `forced` does
    /// not bypass it, so 110 must not fall through to `place_tile_forced`.
    #[test]
    fn a_forced_flower_110_refusal_leaves_the_cell_untouched() {
        for kind in [3, 24, 110, 201, 637] {
            assert!(
                !plain_default_arm(kind, 0),
                "the flower arm owns {kind} (WorldGen.cs:60104)"
            );
        }
        assert!(plain_default_arm(1, 0), "plain dirt keeps the default arm");
        let mut app = flow_app(None, vec![], vec![]);
        place_tile_net(&mut app, 4, 3, 110, 0, true, false);
        let t = app.world.tile(4, 3).copied().expect("in bounds");
        assert!(!t.active(), "bad soil: the C# flower arm writes nothing");
        assert_ne!(t.kind, 110);
    }

    /// c0232 — `Collision.EmptyTile` (`Collision.cs:1361-1383`): the NPC box
    /// is built from the TRUNCATED `npc.position` (`(int)Main.npc[l].position.X`,
    /// `:1377`), like the player arm (`:1370`). A fractional left edge whose
    /// raw value reaches the cell must not block once truncated.
    #[test]
    fn c0232_entity_cell_blocked_truncates_the_npc_position() {
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.clear();
        let kind = crate::npc::NpcKind::Guide;
        let (w, _h) = kind.size(); // 18x40
        // Cell (4, 3) is x 64..80, y 48..64. Raw x + w = 64.5 overlaps the
        // cell; (int)x + w = 64.0 does not.
        app.npcs.push(crate::npc::Npc::new(
            kind,
            4.0 * TILE_PX - w + 0.5,
            3.0 * TILE_PX + 1.0,
            1,
            0.0,
        ));
        assert!(
            !entity_cell_blocked(app.player.as_ref(), &app.remote_players, &app.npcs, 4, 3),
            "the truncated NPC box ends at the cell edge (64) and does not intersect"
        );
        // A box squarely inside the cell still refuses (`:1377`).
        app.npcs[0].x = 4.0 * TILE_PX + 1.0;
        assert!(entity_cell_blocked(
            app.player.as_ref(),
            &app.remote_players,
            &app.npcs,
            4,
            3
        ));
    }

    /// c0236 — `17` kind 3 (`WorldGen.PlaceWall`, `MessageBuffer.cs:1233` ->
    /// `WorldGen.cs:75957-75976`): a successful wall write plays the `!mute`
    /// `SoundEngine.PlaySound(0, i * 16, j * 16)` tail (`:75971-75974`) — the
    /// case-0 Dig cue with its two global-stream draws — and a refused write
    /// (`wall != 0`, `:75967`) stays silent.
    #[test]
    fn c0236_client_place_wall_plays_the_dig_cue_once() {
        let mut app = flow_app(None, vec![], vec![]);
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 3,
                x: 4,
                y: 3,
                value: 2,
                style: 0,
            },
        );
        assert_eq!(app.world.tile(4, 3).map(|t| t.wall), Some(2));
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "PlaceWall's PlaySound(0, i * 16, j * 16) played once"
        );
        assert_ne!(
            app.rngs.global().peek(),
            rng_before,
            "case 0 consumed Next(3)+Next(-10,11) on the global stream"
        );
        // The second write on the occupied cell is refused (`wall != 0`):
        // no cue and no draws.
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 3,
                x: 4,
                y: 3,
                value: 3,
                style: 0,
            },
        );
        assert_eq!(app.world.tile(4, 3).map(|t| t.wall), Some(2));
        assert_eq!(app.audio.played_count(), played_before, "silent refusal");
        assert_eq!(app.rngs.global().peek(), rng_before, "no draws on refusal");
    }

    /// a18-016 — a successful `17` kind-1 placement runs the
    /// `WorldGen.PlaceTile` tail (`WorldGen.cs:60852-60888`): the case-0
    /// placement sound (two global-stream draws) and, for 22/140 on the client
    /// arm, three type-14 dust puffs.
    #[test]
    fn the_place_tail_plays_the_cue_and_dusts_ore_on_the_client() {
        let mut app = flow_app(None, vec![], vec![]);
        let before_rng = app.rngs.global().peek();
        let before_played = app.audio.played_count();
        place_tile_net(&mut app, 4, 3, 53, 0, false, false);
        assert!(app.world.tile(4, 3).is_some_and(|t| t.active()));
        assert_eq!(app.audio.played_count(), before_played + 1, "the sound tail");
        assert_ne!(
            app.rngs.global().peek(),
            before_rng,
            "the Dig Next(3)+Next(-10,11) draws ran"
        );
        // Ore 22 on the client arm: three type-14 puffs after the sound.
        let mut client = flow_app(None, vec![], vec![]);
        let before_dust = client.dust.slots().iter().filter(|d| d.active).count();
        place_tile_net(&mut client, 4, 3, 22, 0, false, true);
        let after_dust = client.dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(after_dust - before_dust, 3, "three Dust.NewDust puffs");
        assert_eq!(
            client
                .dust
                .slots()
                .iter()
                .filter(|d| d.active && d.dust_type == 14)
                .count(),
            3
        );
        // Host arm (netMode 2): the audio listener is the host's
        // (`listener.server = true`, frame.rs:602 `matches!(net, NetRole::Host)`),
        // so `LegacySoundPlayer.cs:386-389` returns null BEFORE the switch:
        // no cue and no `Main.rand` draws (`Next(3)`/`Next(-10,11)`); the host
        // handler also passes `spawn_dust = false` (`Dust.cs:94-97`).
        let mut host = flow_app(None, vec![], vec![]);
        host.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: true,
        });
        let before_host_dust = host.dust.slots().iter().filter(|d| d.active).count();
        let before_host_played = host.audio.played_count();
        let before_host_rng = host.rngs.global().peek();
        place_tile_net(&mut host, 4, 3, 22, 0, false, false);
        assert!(
            host.world.tile(4, 3).is_some_and(|t| t.active()),
            "the host still places the tile"
        );
        assert_eq!(
            host.dust.slots().iter().filter(|d| d.active).count(),
            before_host_dust,
            "no dust on the host arm"
        );
        assert_eq!(
            host.audio.played_count(),
            before_host_played,
            "netMode 2: PlaySound returns null before the switch"
        );
        assert_eq!(
            host.rngs.global().peek(),
            before_host_rng,
            "netMode 2: no Next(3)/Next(-10,11) Main.rand draws"
        );
    }

    /// A09-0032 / `WorldGen.PlaceTile`'s `BasicChest` arm (`WorldGen.cs:60705-
    /// 60709` -> `PlaceChest` -> `Chest.CreateChest`, `:58418`): the host `17`
    /// kind 1 path also creates the WorldChest record at the object's top-left
    /// for 21/88/467 (a client normally rides `34 ChestUpdates`; this covers a
    /// malformed/legacy 17).
    #[test]
    fn a09_0032_host_tile_edit_17_creates_the_chest_record() {
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 40, 40);
        app.world.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for x in 0..40 {
            let i = app.world.index(x, 20);
            app.world.tiles[i] = tr_core::Tile {
                kind: 1,
                ..Default::default()
            };
            app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        app.world.compute_column_surface();
        app.world.compute_chunks();
        host_tile_edit(
            &mut app,
            &server,
            1,
            net::TileEdit {
                kind: 1,
                x: 10,
                y: 19,
                value: 21,
                style: 0,
            },
        );
        assert!(
            app.world
                .tile(10, 19)
                .is_some_and(|t| t.active() && t.kind == 21),
            "the 17 kind 1 placed the chest tile"
        );
        let idx = crate::chest::find_chest(&app.world_chests, 10, 18)
            .expect("the host 17 path created the chest record at the origin");
        assert_eq!(app.world_chests[idx].tile, (10, 18));
    }

    /// a18-020 — the `17` fail arms (`kind` 0/4/20 with `value == 1`) go
    /// through `WorldGen.KillTile(x, y, fail: true)`, which runs
    /// `CheckTileBreakability` BEFORE the fail tick (`WorldGen.cs:64165-
    /// 64173`): `2` returns with no cue, no dust, no conversion and no
    /// re-frame. A locked golden door under the target refuses (2).
    #[test]
    fn a18_020_fail_arms_gate_check_tile_breakability() {
        fn refused_fixture() -> App {
            let mut app = flow_app(None, vec![], vec![]);
            let idx = app.world.index(4, 3);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 1,
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            let below = app.world.index(4, 4);
            app.world.tiles[below] = tr_core::Tile {
                kind: 10,
                frame_y: 600, // the golden locked-door band (594..=646)
                ..Default::default()
            };
            app.world.tiles[below].flags |= tr_core::tile::FLAG_ACTIVE;
            app
        }
        for kind in [0u8, 4, 20] {
            let mut app = refused_fixture();
            assert_eq!(
                edit::check_tile_breakability(&app.world, 4, 3),
                2,
                "the locked door below refuses the kill"
            );
            let rng_before = app.rngs.global().peek();
            let played_before = app.audio.played_count();
            let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
            client_tile_edit(
                &mut app,
                net::TileEdit {
                    kind,
                    x: 4,
                    y: 3,
                    value: 1,
                    style: 0,
                },
            );
            assert_eq!(
                app.rngs.global().peek(),
                rng_before,
                "kind {kind}: no Main.rand draw on the refused fail tick"
            );
            assert_eq!(
                app.audio.played_count(),
                played_before,
                "kind {kind}: no cue on the refused fail tick"
            );
            assert_eq!(
                app.dust.slots().iter().filter(|d| d.active).count(),
                dust_before,
                "kind {kind}: no dust on the refused fail tick"
            );
            assert!(
                app.world
                    .tile(4, 3)
                    .is_some_and(|t| t.active() && t.kind == 1),
                "kind {kind}: the cell stays standing"
            );
        }
        // Host arm too: the section-unsent latch forces `fail` and the gate
        // still refuses (`netMode == 2` would also cull the dust).
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = refused_fixture();
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        host_tile_edit(
            &mut app,
            &server,
            1,
            net::TileEdit {
                kind: 0,
                x: 4,
                y: 3,
                value: 1,
                style: 0,
            },
        );
        assert_eq!(app.rngs.global().peek(), rng_before);
        assert_eq!(app.audio.played_count(), played_before);
        assert!(app.world.tile(4, 3).is_some_and(|t| t.active() && t.kind == 1));
    }

    /// a18-017 / a18-107 — the `17` wire/actuator/slope arms play the
    /// int-overload `PlaySound(0, i*16, j*16)` (case 0: `Next(3)` variation +
    /// `Next(-10,11) * 0.01` pitch on the bare global stream,
    /// `LegacySoundPlayer.cs:440-452`); the host (`netMode == 2`) refuses
    /// before any draw (`:386-389`). Kind 14/7/23 on the client also run the
    /// `KillTile(fail: true, effectOnly: true)` hammer dust
    /// (`WorldGen.cs:82289`/`:82330`) before the cue and the re-frame.
    #[test]
    fn a18_017_wire_slope_and_pound_use_the_dig_cue_and_hammer_dust() {
        // Client wire place (kind 5): the Dig cue draws twice and counts.
        let mut app = flow_app(None, vec![], vec![]);
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 5,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world
                .wires
                .get(4, 3, tr_core::wiring::WireColor::Red),
            "the wire landed"
        );
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "PlaySound(0) played once"
        );
        assert_ne!(
            app.rngs.global().peek(),
            rng_before,
            "case 0 consumed Next(3)+Next(-10,11) on the global stream"
        );
        // Client slope (kind 14): the tile slopes, 3 fail-dust puffs spawn,
        // the Dig cue plays and the global stream advanced.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 14,
                x: 4,
                y: 3,
                value: 1,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.slope()),
            Some(1),
            "SlopeTile wrote the slope"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 3,
            "KillTile(fail:true, effectOnly:true) spawned 3 dust puffs"
        );
        assert_eq!(app.audio.played_count(), played_before + 1);
        assert_ne!(app.rngs.global().peek(), rng_before);
        // Client pound (kind 7): the half-brick toggles + 3 dust puffs.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 7,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world.tile(4, 3).is_some_and(|t| t.half_brick()),
            "PoundTile toggled the half-brick"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 3
        );
        // Host wire (netMode == 2): the cue is refused before any draw.
        let server = net::Server::start(0, String::new()).unwrap();
        let mut host = flow_app(None, vec![], vec![]);
        let rng_before = host.rngs.global().peek();
        let played_before = host.audio.played_count();
        host_tile_edit(
            &mut host,
            &server,
            1,
            net::TileEdit {
                kind: 5,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(host.world.wires.get(4, 3, tr_core::wiring::WireColor::Red));
        assert_eq!(host.audio.played_count(), played_before, "host plays no cue");
        assert_eq!(host.rngs.global().peek(), rng_before, "host draws nothing");
    }

    /// a18-019 — `17` kind 22 (`WorldGen.ReplaceWall`, `MessageBuffer.cs:
    /// 1321`) runs the ten `KillWall_MakeWallDust` puffs and the old wall's
    /// cue (`WorldGen.cs:63154-63159`) on the client and drops the old wall's
    /// `KillWall_GetItemDrops` item (`:63160`) on the host.
    #[test]
    fn a18_019_replace_wall_dusts_and_drops_the_old_wall() {
        // Client: wall 1 -> 2, ten puffs + the cue, no drop.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 1;
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 22,
                x: 4,
                y: 3,
                value: 2,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.wall),
            Some(2),
            "the wall was replaced"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 10,
            "ReplaceWall's ten KillWall_MakeWallDust puffs"
        );
        assert_eq!(app.audio.played_count(), played_before + 1, "the old wall cue");
        assert_ne!(app.rngs.global().peek(), rng_before);
        assert!(
            app.items.is_empty(),
            "the client spawns no wall drop (loot arrives as 21)"
        );
        // Host: wall 1 -> 2, the `KillWall_GetItemDrops(1) == 26` drop, no dust.
        let server = net::Server::start(0, String::new()).unwrap();
        let mut host = flow_app(None, vec![], vec![]);
        let host_idx = host.world.index(4, 3);
        host.world.tiles[host_idx].wall = 1;
        let dust_before = host.dust.slots().iter().filter(|d| d.active).count();
        host_tile_edit(
            &mut host,
            &server,
            1,
            net::TileEdit {
                kind: 22,
                x: 4,
                y: 3,
                value: 2,
                style: 0,
            },
        );
        assert_eq!(host.world.tile(4, 3).map(|t| t.wall), Some(2));
        assert!(
            host.items.iter().any(|d| d.kind == 26),
            "KillWall_DropItems(1) -> item 26"
        );
        assert_eq!(
            host.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "Dust.cs:94-97 refuses on the host"
        );
    }

    /// a18-090 — `spawn_object_drops` honors the record's `item` override
    /// over the registry lookup and spawns through the C# `Item.NewItem`
    /// rect centre (`ObjectDrop::spawn_center_px` → `worldItem.Center`,
    /// `Item.cs:41841-41843`, `:41928`): the 16x16 box top-left is
    /// `centre - (8, 8)`, not the rect centre (c2535).
    #[test]
    fn a18_090_object_drops_honor_item_and_rect_centre() {
        let mut app = flow_app(None, vec![], vec![]);
        spawn_object_drops(
            &mut app,
            vec![
                edit::ObjectDrop { prefix: None,
                    tile_kind: 10, // door: 16x16 rect -> centre +8
                    style: 0,
                    x: 4,
                    y: 3,
                    item: None,
                },
                edit::ObjectDrop { prefix: None,
                    tile_kind: 236, // Life Fruit: item override 1291
                    style: 0,
                    x: 4,
                    y: 4,
                    item: Some(1291),
                },
            ],
        );
        assert_eq!(app.items.len(), 2, "one drop per object record");
        let door = app
            .items
            .iter()
            .find(|d| d.kind == 25)
            .expect("door 10 style 0 drops item 25");
        let (cx, cy) = edit::ObjectDrop { prefix: None,
            tile_kind: 10,
            style: 0,
            x: 4,
            y: 3,
            item: None,
        }
        .spawn_center_px();
        assert_eq!(
            (cx, cy),
            (4.0 * tr_core::TILE_PX + 8.0, 3.0 * tr_core::TILE_PX + 8.0)
        );
        let half = crate::item::SIZE * 0.5;
        assert!(
            (door.pos.x - (cx - half)).abs() < 0.01 && (door.pos.y - (cy - half)).abs() < 0.01,
            "the door's 16x16 box top-left is rect centre - (8,8): {:?} vs centre {}",
            door.pos,
            cx
        );
        assert!(
            ((door.pos.x + half) - cx).abs() < 0.01 && ((door.pos.y + half) - cy).abs() < 0.01,
            "the door box centre lands on the rect centre: {:?}",
            door.pos
        );
        let fruit = app
            .items
            .iter()
            .find(|d| d.kind == 1291)
            .expect("the record's item override wins over object_drop(236)");
        let (fx, fy) = edit::ObjectDrop { prefix: None,
            tile_kind: 236,
            style: 0,
            x: 4,
            y: 4,
            item: Some(1291),
        }
        .spawn_center_px();
        assert!(
            (fruit.pos.x - (fx - half)).abs() < 0.01
                && (fruit.pos.y - (fy - half)).abs() < 0.01,
            "the Life Fruit box top-left is rect centre - (8,8): {:?} vs centre {}",
            fruit.pos,
            fx
        );
    }

    /// a18-022 — `host_talk_npc` registers the chat start on the first-time
    /// edge and broadcasts `NetBestiaryModule.SerializeChat` (module 4,
    /// kind 2 = `u8 2 + i16 net id`, `NetBestiaryModule.cs:35-42`); the
    /// completion achievement hook rides the same add (`NPCWasChatWithTracker
    /// .cs:21-41`).
    #[test]
    fn a18_022_talk_npc_registers_and_builds_the_chat_body() {
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.clear();
        app.npcs
            .push(crate::npc::Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0));
        assert!(!app.bestiary.was_chat_with("Guide"));
        host_talk_npc(&mut app, &server, 1, 0);
        assert!(
            app.bestiary.was_chat_with("Guide"),
            "the chat start registered on the host"
        );
        let entry = crate::bestiary::try_entry_for_npc(app.npcs[0].kind, app.npcs[0].slime)
            .expect("the Guide has a bestiary entry");
        let body = crate::app::netmodules::BestiaryKill {
            kind: 2,
            npc_net_id: entry.net_id as i16,
            kill_count: 0,
        }
        .encode();
        assert_eq!(body.len(), 3, "SerializeChat = u8 2 + i16 net id");
        assert_eq!(body[0], 2, "BestiaryUnlockType.Chat");
        assert_eq!(
            i16::from_le_bytes([body[1], body[2]]),
            entry.net_id as i16,
            "the NPC net id"
        );
        // A second talk keeps the registered state (no double add).
        host_talk_npc(&mut app, &server, 1, 0);
        assert!(app.bestiary.was_chat_with("Guide"));
    }

    /// a18-021 — `ReplaceTile_EliminateNaturalExtras`' `KillTile(x, y±1)`
    /// runs the full `KillTile_DropItems` on the host (`WorldGen.cs:63263-
    /// 63270`, `:64489-64493`): the hit cell's `cell_drops` resolve through
    /// `break_drop_events` with the pre-kill `HitCell`. A grass tuft (3,
    /// `frameX == 144`) above the replaced cell drops Mushroom 5.
    #[test]
    fn a18_021_replace_tile_extras_resolve_the_full_cell_drops() {
        let mut app = flow_app(None, vec![], vec![]);
        // Target cell (4, 4): stone 1 -> wood 30.
        let target = app.world.index(4, 4);
        app.world.tiles[target] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[target].flags |= tr_core::tile::FLAG_ACTIVE;
        // Extra above (4, 3): the mushroom-variant grass tuft.
        let extra = app.world.index(4, 3);
        app.world.tiles[extra] = tr_core::Tile {
            kind: 3,
            frame_x: 144,
            ..Default::default()
        };
        app.world.tiles[extra].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(
            replace_tile_apply(&mut app, None, 4, 4, 30, 0, true),
            "the replacement ran"
        );
        assert!(
            app.world.tile(4, 4).is_some_and(|t| t.active() && t.kind == 30),
            "the stone became wood"
        );
        assert!(
            !app.world.tile(4, 3).is_some_and(|t| t.active()),
            "the natural extra above was killed"
        );
        assert!(
            app.items.iter().any(|d| d.kind == 5),
            "KillTile_DropItems on the grass tuft dropped Mushroom 5 (pre-kill frameX 144)"
        );
    }

    /// c0234 — `17` kind 2 (`WorldGen.KillWall`, `WorldGen.cs:60965-61005`):
    /// the reader runs the FULL KillWall body — the cue (`:60982`), ten
    /// `KillWall_MakeWallDust` puffs on the client (three on fail,
    /// `:60983-60991`), `KillWall_DropItems` (`:60997`, `:61040-61047`) and
    /// the re-frame drops on the host — and a progression refusal
    /// (`KillWall_CheckFailure`, `:61007-61018`) still cues, dusts (client)
    /// and re-frames instead of the old `edit::break_wall` `None` return.
    #[test]
    fn c0234_kind2_kill_wall_runs_the_full_sequence_on_both_arms() {
        // Client success: wall 1 -> cue (Dig case-0: Next(3)+Next(-10,11)),
        // ten dust puffs, wall cleared, no local item drop.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 1;
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 2,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.wall),
            Some(0),
            "the wall broke"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 10,
            "ten KillWall_MakeWallDust bodies (WorldGen.cs:60983-60991)"
        );
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "the KillWall cue"
        );
        assert_ne!(app.rngs.global().peek(), rng_before);
        assert!(
            app.items.is_empty(),
            "the client's slot-400 drop is not persisted (Item.cs:41912)"
        );

        // Client explicit fail (value == 1): the wall stays, the cue and the
        // three puffs still run (`:60982-60995`).
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 7;
        app.world.downed_skeletron = true; // isolate the incoming fail flag
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 2,
                x: 4,
                y: 3,
                value: 1,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.wall),
            Some(7),
            "fail keeps the wall"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 3,
            "the fail arm's three dust puffs"
        );
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "the fail arm still cues"
        );

        // Client progression refusal (value == 0, temple wall 87 pre-Golem,
        // `:61013-61016`): the wall stays but the cue and the three dust
        // puffs still run — the old wrapper answered None and skipped both.
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.world.downed_golem);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 87;
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 2,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.wall),
            Some(87),
            "pre-Golem wall stays"
        );
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "the progression refusal still cues"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 3,
            "the progression refusal still emits three puffs on the client"
        );
        assert_ne!(app.rngs.global().peek(), rng_before);

        // Host success: wall 1 -> drop 26 (`KillWall_GetItemDrops(1) == 26`),
        // no dust (`Dust.cs:94-97`). The re-frame torch kill does NOT run
        // here: `flow_app`'s 8x8 world puts (4, 3) inside the five-tile edge
        // band, and `WorldGen.TileFrame` returns early there before the
        // `CheckTorch` dispatch (`WorldGen.cs:82839-82842`, c27879), so the
        // torch's style item 523 is not dropped.
        let server = net::Server::start(0, String::new()).unwrap();
        // The `17` reader forces `flag23 = true` when the sender's section was
        // never streamed (`Netplay.Clients[whoAmI].TileSections[...]`,
        // `MessageBuffer.cs:1200-1203`), so register a peer slot and mark
        // section (0,0) sent before the host success arm.
        let _peer = std::net::TcpStream::connect(server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the sender slot registered");
        let mut host = flow_app(None, vec![], vec![]);
        server.ensure_sections(1, host.world.width, host.world.height);
        server.mark_section_sent(1, net::section_x(4), net::section_y(3));
        let idx = host.world.index(4, 3);
        host.world.tiles[idx] = tr_core::Tile {
            kind: 4,
            frame_x: 0,
            frame_y: 22 * 8,
            wall: 1,
            ..Default::default()
        };
        host.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let dust_before = host.dust.slots().iter().filter(|d| d.active).count();
        host_tile_edit(
            &mut host,
            &server,
            1,
            net::TileEdit {
                kind: 2,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert_eq!(
            host.world.tile(4, 3).map(|t| t.wall),
            Some(0),
            "host wall broke"
        );
        assert!(
            host.items.iter().any(|d| d.kind == 26),
            "KillWall_DropItems(1) -> item 26"
        );
        assert!(
            !host.items.iter().any(|d| d.kind == 523),
            "the five-tile edge guard skips the re-frame CheckTorch (WorldGen.cs:82839-82842, c27879)"
        );
        assert_eq!(
            host.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "Dust.cs:94-97 refuses on the host"
        );

        // Host progression refusal: wall 7 pre-Skeletron stays, nothing
        // drops, no dust; the helper still cues (refused at runtime by the
        // server listener, LegacySoundPlayer.cs:386-389).
        let mut host = flow_app(None, vec![], vec![]);
        let idx = host.world.index(4, 3);
        host.world.tiles[idx].wall = 7;
        let dust_before = host.dust.slots().iter().filter(|d| d.active).count();
        host_tile_edit(
            &mut host,
            &server,
            1,
            net::TileEdit {
                kind: 2,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert_eq!(
            host.world.tile(4, 3).map(|t| t.wall),
            Some(7),
            "the host progression refusal keeps the wall"
        );
        assert!(
            host.items.is_empty(),
            "the fail arm drops nothing on the host"
        );
        assert_eq!(
            host.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "the host never dusts"
        );
    }

    /// c2533 / c2536 / c2537 — the KillWall / ReplaceWall dust draws run BEFORE
    /// the `SquareWallFrame` reset roll, in C# order (`WorldGen.cs:60982-60995`
    /// / `:63154-63163`), and the client's discarded `KillWall_DropItems`
    /// slot-400 item still spends its two `Main.rand` velocity draws
    /// (`Item.cs:41912`, `:41941-41942`). A05-0001: `genRand` IS `Main.rand`
    /// (`WorldGen.cs:4349`), so wall 144's one ladder roll per puff and the
    /// spawn block share the global pass stream (no `frame_rng` clone);
    /// replaying the C# sequence by hand pins both streams.
    #[test]
    fn c2533_c2536_wall_dust_ladder_precedes_the_reframe_and_client_drop_draws() {
        let edit_pos = net::TileEdit { kind: 22, x: 4, y: 3, value: 2, style: 0 };
        // ReplaceWall (kind 22), client.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 144;
        client_tile_edit(&mut app, edit_pos);
        let mut rep = flow_app(None, vec![], vec![]);
        let idx = rep.world.index(4, 3);
        rep.world.tiles[idx].wall = 144;
        let old = 144u16;
        let ctx = rep.spawn_ctx();
        {
            let rng = rep.rngs.global();
            crate::world_dust_wall::wall_break_burst(
                rng, rep.disco, &mut rep.dust, &ctx, &rep.world, 4, 3, old, 10,
            );
        }
        rep.audio.play_wall_break_sound(
            edit::kill_wall_sound(old),
            4.0 * TILE_PX,
            3.0 * TILE_PX,
            rep.rngs.global(),
        );
        let id = edit::kill_wall_drop(old);
        if id > 0 {
            let rng = rep.rngs.global();
            let _ = rng.next_range(-30, 31);
            if crate::item::item_no_gravity(id) {
                let _ = rng.next_range(-30, 31);
            } else {
                let _ = rng.next_range(-40, -15);
            }
        }
        // `:63161-63163` — write/clear + `SquareWallFrame` last.
        let _ = edit::replace_wall(&mut rep.world, 4, 3, 2);
        assert_eq!(rep.world.tile(4, 3).map(|t| t.wall), Some(2));
        assert_eq!(
            app.world.frame_rng.peek(),
            rep.world.frame_rng.peek(),
            "ReplaceWall: the ten dust genRand draws precede SquareWallFrame"
        );
        assert_eq!(
            app.rngs.global().peek(),
            rep.rngs.global().peek(),
            "ReplaceWall client: cue then the slot-400 drop velocity draws"
        );

        // KillWall (kind 2), client success on wall 144.
        let kill_pos = net::TileEdit { kind: 2, x: 4, y: 3, value: 0, style: 0 };
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 144;
        client_tile_edit(&mut app, kill_pos);
        let mut rep = flow_app(None, vec![], vec![]);
        let idx = rep.world.index(4, 3);
        rep.world.tiles[idx].wall = 144;
        assert!(edit::kill_wall_fail_deferred(&mut rep.world, 4, 3, false).is_none());
        rep.audio.play_wall_break_sound(
            edit::kill_wall_sound(144),
            4.0 * TILE_PX,
            3.0 * TILE_PX,
            rep.rngs.global(),
        );
        let ctx = rep.spawn_ctx();
        {
            let rng = rep.rngs.global();
            crate::world_dust_wall::wall_break_burst(
                rng, rep.disco, &mut rep.dust, &ctx, &rep.world, 4, 3, 144, 10,
            );
        }
        let id = edit::kill_wall_drop(144);
        if id > 0 {
            let rng = rep.rngs.global();
            let _ = rng.next_range(-30, 31);
            if crate::item::item_no_gravity(id) {
                let _ = rng.next_range(-30, 31);
            } else {
                let _ = rng.next_range(-40, -15);
            }
        }
        let rng = rep.rngs.global();
        let _ = edit::kill_wall_with_drops(&mut rep.world, 4, 3, false, rng);
        assert_eq!(
            app.world.frame_rng.peek(),
            rep.world.frame_rng.peek(),
            "KillWall: the ten dust genRand draws precede SquareWallFrame"
        );
        assert_eq!(
            app.rngs.global().peek(),
            rep.rngs.global().peek(),
            "KillWall client: cue then the slot-400 drop velocity draws"
        );

        // KillWall client fail on wall 144: three dust bodies, then
        // SquareWallFrame (WorldGen.cs:60983-60995).
        let fail_pos = net::TileEdit { kind: 2, x: 4, y: 3, value: 1, style: 0 };
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 144;
        client_tile_edit(&mut app, fail_pos);
        let mut rep = flow_app(None, vec![], vec![]);
        let idx = rep.world.index(4, 3);
        rep.world.tiles[idx].wall = 144;
        assert!(edit::kill_wall_fail_deferred(&mut rep.world, 4, 3, true).is_some());
        rep.audio.play_wall_break_sound(
            edit::kill_wall_sound(144),
            4.0 * TILE_PX,
            3.0 * TILE_PX,
            rep.rngs.global(),
        );
        let ctx = rep.spawn_ctx();
        {
            let rng = rep.rngs.global();
            crate::world_dust_wall::wall_break_burst(
                rng, rep.disco, &mut rep.dust, &ctx, &rep.world, 4, 3, 144, 3,
            );
        }
        edit::reframe_failed_wall(&mut rep.world, 4, 3);
        assert_eq!(
            app.world.frame_rng.peek(),
            rep.world.frame_rng.peek(),
            "KillWall fail: the three dust genRand draws precede SquareWallFrame"
        );
        assert_eq!(
            app.rngs.global().peek(),
            rep.rngs.global().peek(),
            "KillWall fail: cue then the three dust draws on the global stream, no drop draws"
        );
    }

    /// c2481 — the client `17` kind-15 handler runs the
    /// `Minecart.FrameTrack(pound: true)` fail tail when the switch cycles
    /// (`(pound & flag4) && !mute` → `WorldGen.KillTile(i, j, fail: true)`):
    /// the 314 Item52 cue, the 3 fail dusts, the wake and the 3x3 track refit
    /// on the bare global stream.
    #[test]
    fn c2481_kind15_frame_track_fail_tail_plays_the_cue_and_dust() {
        let mut app = flow_app(None, vec![], vec![]);
        for x in [4, 3] {
            let idx = app.world.index(x, 3);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 314,
                frame_x: 1,
                frame_y: -1,
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 15,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world
                .tile(4, 3)
                .is_some_and(|t| t.active() && t.kind == 314),
            "KillTile(fail: true) never removes the track"
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.frame_x),
            Some(3),
            "the pound cycled the dead-end bumper"
        );
        assert!(
            app.audio.played_count() > played_before,
            "the 314 Item52 cue played"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 3,
            "KillTile_GetTileDustAmount(fail: true) = 3 for 314"
        );
        assert_ne!(app.rngs.global().peek(), rng_before, "global stream advanced");
    }

    /// c2488 — `19` action 0 (`WorldGen.OpenDoor`) kills the cut / 165 / drip
    /// tiles in the opening column with a full `KillTile(num7, l)`
    /// (`WorldGen.cs:38125-38132`) BEFORE the door `PlaySound(8)` (`:38143`):
    /// the client replays their cue + dust on the bare global stream.
    #[test]
    fn c2488_open_door_replays_the_cut_kill_cue_and_dust() {
        let mut app = flow_app(None, vec![], vec![]);
        // Closed door 1x3 at column 4 rows 3..5 (frameY 0/18/36, frameX 0).
        for (row, fy) in [(3i32, 0i16), (4, 18), (5, 36)] {
            let idx = app.world.index(4, row);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // A cut plant (3) in the opening column (5, 3).
        let cut = app.world.index(5, 3);
        app.world.tiles[cut] = tr_core::Tile {
            kind: 3,
            ..Default::default()
        };
        app.world.tiles[cut].flags |= tr_core::tile::FLAG_ACTIVE;
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        client_door_toggle(
            &mut app,
            net::DoorToggle {
                action: 0,
                x: 4,
                y: 3,
                direction: 1,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.kind),
            Some(11),
            "the door opened"
        );
        assert_eq!(
            app.world.tile(5, 3).map(|t| t.kind),
            Some(11),
            "the cut tile at the opening column died and the leaf was written"
        );
        assert!(
            app.audio.played_count() >= played_before + 2,
            "the cut kill cue and the door Sound 8 both played"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 10,
            "the kind-3 KillTile dust loop ran (fail: false -> 10)"
        );
        assert_ne!(app.rngs.global().peek(), rng_before, "global stream advanced");
    }

    /// c2494/c2497 — `client_chest_updates` plays Sound 0 from the message
    /// handler (`MessageBuffer.cs:2207`/`:2216`), which runs outside every
    /// `SwapRandom`: the Dig draws ride the bare global stream, never
    /// `UpdatePlayers`.
    #[test]
    fn c2494_client_chest_place_cue_draws_on_the_global_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        let global_before = app.rngs.global().peek();
        let update_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        let played_before = app.audio.played_count();
        client_chest_updates(
            &mut app,
            net::ChestUpdates {
                action: 0,
                x: 4,
                y: 3,
                style: 0,
                chest: 0,
            },
        );
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "Sound 0 plays once on the chest placement"
        );
        assert_ne!(
            app.rngs.global().peek(),
            global_before,
            "the Dig Next(3)+Next(-10,11) draws ride the global stream"
        );
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            update_before,
            "the UpdatePlayers stream is untouched"
        );
    }

    /// A09-0015 — `Item.cs:41958-41962`: a `17`-apply drop under
    /// `DefaultAssignNewItemsToPlayer` must announce `21 ItemState` with
    /// ownership `ReserveForLocalPlayer` (1) BEFORE `ApplySpawnOwnership`'s
    /// `ReserveFor` → `22 ItemOwner`; the reverse order lets the create
    /// branch of `apply_item_state` wipe the 100-tick sender reservation.
    #[test]
    fn a09_0015_tile_edit_drop_sends_21_before_22() {
        let server = net::Server::start(0, String::new()).unwrap();
        let client = net::Client::connect(&server.addr().to_string()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the observer slot registered");
        server.set_state(1, net::slot_state::IN_WORLD);
        let mut host = flow_app(None, vec![], vec![]);
        host.items.clear();
        host.net_reserved.clear();
        host.net_item_last.clear();
        let mark = TileEditDropMark::take(&host.items);
        host.items.push(crate::item::ItemDrop::new(
            48, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0,
        ));
        assign_sender_drops(&mut host, &server, 1, &mark);
        assert_eq!(
            host.net_reserved.get(&0).copied(),
            Some((1u8, 100)),
            "the host keeps the 100-tick sender reservation"
        );
        let baseline = host.net_item_last.get(&0).expect("21 baseline recorded");
        assert_eq!(baseline.ownership, 0, "the diff baseline stores the plain 0");
        assert_eq!(baseline.enemy_grab_delay, 100);
        let mut frames = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while frames.len() < 2 && std::time::Instant::now() < deadline {
            if let Ok(net::ClientEvent::Frame(msg)) =
                client.events.recv_timeout(std::time::Duration::from_millis(50))
            {
                frames.push(msg);
            }
        }
        assert_eq!(frames.len(), 2, "the observer received the 21 and the 22");
        match &frames[0] {
            net::S2c::ItemState(st) => {
                assert_eq!(st.slot, 0);
                assert_eq!(st.kind, 48);
                assert_eq!(st.ownership, 1, "21 carries ReserveForLocalPlayer");
            }
            _ => panic!("the 21 ItemState must be broadcast before the 22 ItemOwner"),
        }
        match &frames[1] {
            net::S2c::ItemOwner(o) => {
                assert_eq!(o.slot, 0);
                assert_eq!(o.reserved_for, 1, "ReserveFor(sender, 100)");
                assert_eq!(o.hold, 100);
            }
            _ => panic!("the 22 ItemOwner must follow the 21 ItemState"),
        }
    }

    /// A06-0021 — the host `17` kind 7/14/23 arms run the C# order
    /// `KillTile(fail: true, effectOnly: true)` -> sound -> `SquareTileFrame`
    /// (`WorldGen.cs:82289-82292`, `:82330-82332`). The effect-only rack 334
    /// arm resets the stored-item frameX pair and spawns the stored item
    /// BEFORE the 3x3 reframe: on an incomplete rack the reframe's
    /// `CheckWeaponsRack` then kills the rack cell and drops its item 2699.
    #[test]
    fn a06_0021_host_pound_runs_effect_only_before_the_reframe() {
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 30, 30);
        app.world.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        app.world.frame_important[334] = true;
        let idx = app.world.index(10, 10);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 334,      // weapons rack
            frame_x: 5199,  // stored item 99 (5199 % 5000 - 100)
            frame_y: 0,
            wall: 0,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let second = app.world.index(11, 10);
        app.world.tiles[second] = tr_core::Tile {
            frame_x: 10000, // stored prefix 0
            ..Default::default()
        };
        app.world.compute_column_surface();
        app.world.compute_chunks();
        host_tile_edit(
            &mut app,
            &server,
            1,
            net::TileEdit {
                kind: 7,
                x: 10,
                y: 10,
                value: 0,
                style: 0,
            },
        );
        let pos = |kind: u16| app.items.iter().position(|d| d.kind == kind);
        let stored = pos(99).expect("stored rack item 99 dropped by the effect-only arm");
        let rack = pos(2699).expect("rack item 2699 dropped by the reframe CheckWeaponsRack");
        assert!(
            stored < rack,
            "the effect-only rack drop precedes the reframe's drop (A06-0021)"
        );
        assert!(
            !app.world.tile(10, 10).is_some_and(|t| t.active()),
            "the incomplete rack cell is killed by the reframe"
        );
    }

    /// A06-0022 — the host `17` kind 7 arm runs the `KillTile_MakeTileDust`
    /// ladder draws on the persistent global stream (`WorldGen.cs:64328-64332`,
    /// `:69097-69100`: grass 2 draws `genRand.Next(2)` per fail dust, 3 bodies)
    /// while `Dust.NewDust` refuses at `netMode == 2` (`Dust.cs:94-97`) before
    /// any draw, so no dust spawns.
    #[test]
    fn a06_0022_host_pound_dust_ladder_draws_on_global_stream() {
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 2, // grass: genRand.Next(2) ladder arm
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut probe = app.rngs.global().clone();
        for _ in 0..3 {
            let _ = probe.next_max(2); // 3 fail dusts x one Next(2)
        }
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        let played_before = app.audio.played_count();
        host_tile_edit(
            &mut app,
            &server,
            1,
            net::TileEdit {
                kind: 7,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world.tile(4, 3).is_some_and(|t| t.half_brick()),
            "PoundTile toggled the half brick"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "Dust.NewDust refuses on the host"
        );
        assert_eq!(
            app.audio.played_count(),
            played_before,
            "the host refuses the Dig cue before any draw"
        );
        assert_eq!(
            app.rngs.global().peek(),
            probe.peek(),
            "host kind 7 advances the global stream by the 3 grass ladder Next(2) draws"
        );
    }

    /// A06-0022 — the host `17` kind 21 `ReplaceTile` arm (`WorldGen.cs:
    /// 63167-63189`) runs the dust ladder on the global stream before the Dig
    /// cue (grass 2 fail:false: 10 bodies x one `genRand.Next(2)`), no dust.
    #[test]
    fn a06_0022_host_replace_tile_dust_ladder_draws_on_global_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 2, // grass
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut probe = app.rngs.global().clone();
        for _ in 0..10 {
            let _ = probe.next_max(2); // 10 ReplaceTile dusts x one Next(2)
        }
        // The kind-2 Dig cue (`PlaySound(0, i*16, j*16)`): Next(3) variation +
        // Next(-10,11) pitch.
        let _ = probe.next_range(0, 3);
        let _ = probe.next_range(-10, 11);
        // `KillTile_DropItems` -> `Item.NewItem` for the grass's dirt drop
        // (`Item.cs:41941-41942`): one `Main.rand.Next(-30, 31)` X scatter +
        // one `Next(-40, -15)` Y scatter after the cue, on the host.
        let _ = probe.next_range(-30, 31);
        let _ = probe.next_range(-40, -15);
        // `ReplaceTile_DoActualReplacement`'s `SquareTileFrame(ax, ay)`
        // (`WorldGen.cs:63256`) consumes no bare `Main.rand` sample for the
        // new solid wood 30 cell on the host path.
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        assert!(
            replace_tile_apply(&mut app, None, 4, 3, 30, 0, true),
            "the host ReplaceTile ran"
        );
        assert!(
            app.world
                .tile(4, 3)
                .is_some_and(|t| t.active() && t.kind == 30),
            "grass 2 was replaced with wood 30"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "no dust spawns on the host"
        );
        assert_eq!(
            app.rngs.global().peek(),
            probe.peek(),
            "host ReplaceTile runs the 10 dust ladder draws before the Dig cue"
        );
    }

    /// A06-0071 — `17` kind 0 on a client is `KillTile(x, y, fail)` with the
    /// default `noItem: false` (`MessageBuffer.cs:1211`), so the
    /// `FixExploitManEaters.SpotProtected` early return (`WorldGen.cs:64178-64183`)
    /// stays active and a protected anchor cell is not cleared.
    #[test]
    fn a06_0071_client_kind0_keeps_the_spot_protected_guard() {
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        edit::clear_protected_spots();
        edit::protect_spot(4, 3);
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 0,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world.tile(4, 3).is_some_and(|t| t.active() && t.kind == 1),
            "the SpotProtected guard returns before the clear"
        );
        // Kind 4 (actuator rod, noItem: true) is NOT guarded.
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 4,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            !app.world.tile(4, 3).is_some_and(|t| t.active()),
            "kind 4 passes noItem: true and bypasses SpotProtected"
        );
        edit::clear_protected_spots();
    }

    /// A06-0031 — the `17` action-1 replay (`MessageBuffer.cs:1225`) calls the
    /// direct `WorldGen.PlaceTile` legacy entry, never the Player item-use
    /// `TileObject.CanPlace` registry route.
    #[test]
    fn a06_0031_place_tile_net_uses_the_legacy_place_tile_entry() {
        let src = include_str!("net_apply.rs").replace("\r\n", "\n");
        let start = src.find("fn place_tile_net(").expect("place_tile_net");
        let end = src[start..].find("\n}\n").expect("end of place_tile_net");
        let body = &src[start..start + end];
        assert!(
            body.contains("edit::place_legacy_tile_kills_with_rng_players_forced("),
            "place_tile_net must call the legacy WorldGen.PlaceTile entry"
        );
        assert!(
            !body.contains("edit::place_item_tile_kills_with_rng_players_forced("),
            "place_tile_net must not ride the Player registry route"
        );
    }

    /// A09-0084 — `17` kind 24 does not exist in C# (`MessageBuffer.cs:1157-1341`,
    /// kinds `0..=23`): both halves reject it (no `frame_x` write, no relay);
    /// the placement-tail frame fixups ride `20 SendTileSquare` instead.
    #[test]
    fn a09_0084_kind_24_frame_edit_is_rejected() {
        // Client half: a forged 17 kind 24 cannot rewrite the local frame_x.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            frame_x: 7,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 24,
                x: 4,
                y: 3,
                value: 99,
                style: 0,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.frame_x),
            Some(7),
            "the client ignores the port-private 17 kind 24"
        );

        // Host half: kind 24 is neither applied nor relayed to peers.
        let server = net::Server::start(0, String::new()).unwrap();
        let client = net::Client::connect(&server.addr().to_string()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the observer slot registered");
        server.set_state(1, net::slot_state::IN_WORLD);
        let mut host = flow_app(None, vec![], vec![]);
        let idx = host.world.index(4, 3);
        host.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            frame_x: 7,
            ..Default::default()
        };
        host.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        host_tile_edit(
            &mut host,
            &server,
            1,
            net::TileEdit {
                kind: 24,
                x: 4,
                y: 3,
                value: 99,
                style: 0,
            },
        );
        assert_eq!(
            host.world.tile(4, 3).map(|t| t.frame_x),
            Some(7),
            "the host rejects 17 kind 24"
        );
        assert!(
            client
                .events
                .recv_timeout(std::time::Duration::from_millis(100))
                .is_err(),
            "the host does not relay 17 kind 24"
        );
    }

    /// A09-0085 — `KillTile_DropItems` is `Main.netMode != 1`-gated
    /// (`WorldGen.cs:64489`): a client closing a trapdoor over a cut tile
    /// (cobweb 51, `ShiftTrapdoor` `:52094-52100`) spawns no local drop; the
    /// host still drops the cobweb 150.
    #[test]
    fn a09_0085_client_door_toggle_spawns_no_local_drops() {
        let trap_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = tr_core::World::new("t".into(), 40, 40);
            app.world.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
            app.world.frame_important[386] = true; // closed trapdoor
            app.world.frame_important[387] = true; // open trapdoor
            app.world.compute_column_surface();
            app.world.compute_chunks();
            // The open trapdoor 2x1 at (10,11)..(11,11); the closing-down
            // (`direction: 1`) sweep kills the cut cells at row 12.
            for (x, fx) in [(10i32, 0i16), (11, 18)] {
                let idx = app.world.index(x, 11);
                app.world.tiles[idx] = tr_core::Tile {
                    kind: 387,
                    frame_x: fx,
                    frame_y: 0,
                    ..Default::default()
                };
                app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
                let cut = app.world.index(x, 12);
                app.world.tiles[cut] = tr_core::Tile {
                    kind: 51, // cobweb: tileCut, drops 150 on the host
                    ..Default::default()
                };
                app.world.tiles[cut].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            // Solid side anchors keep the trailing TileFrame from tearing the
            // closed trapdoor down.
            for (x, y) in [(9i32, 11i32), (12, 11), (9, 12), (12, 12)] {
                let idx = app.world.index(x, y);
                app.world.tiles[idx] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            app.items.clear();
            app
        };
        let close = net::DoorToggle {
            action: 2, // ShiftTrapdoor(..., onlyCloseOrOpen: 1) — close
            x: 10,
            y: 11,
            direction: 1,
        };
        // Client: the trapdoor closes, no local items appear.
        let mut client = trap_app();
        client_door_toggle(&mut client, close);
        assert!(
            client
                .world
                .tile(10, 11)
                .is_some_and(|t| t.active() && t.kind == 386),
            "the client closed the trapdoor"
        );
        assert!(
            client.items.is_empty(),
            "the client spawns no phantom cobweb drop (netMode 1)"
        );
        // Host: the same toggle still spawns the cut cell's drop.
        let mut host = trap_app();
        let server = net::Server::start(0, String::new()).unwrap();
        host_door_toggle(&mut host, &server, 1, close);
        assert!(
            host.world
                .tile(10, 11)
                .is_some_and(|t| t.active() && t.kind == 386),
            "the host closed the trapdoor"
        );
        assert!(
            host.items.iter().any(|d| d.kind == 150),
            "the host still spawns the cobweb drop"
        );
    }

    /// A09-0086 — Host & Play's local client half runs at `netMode == 1`, so
    /// the host's `35 PlayerHeal` / `43 ManaEffect` readers spawn the peer's
    /// HealLife/HealMana text (the `CombatText.NewText` jitter draws on the
    /// bare global stream), not only relay them (`MessageBuffer.cs:2243-2246`,
    /// `:2388-2391`).
    #[test]
    fn a09_0086_listen_host_spawns_heal_and_mana_text() {
        let server = net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.remote_players.insert(
            7,
            net::PlayerNet {
                id: 7,
                x: 120.0,
                y: 140.0,
                ..Default::default()
            },
        );
        app.combat_texts.clear();
        let rng_before = app.rngs.global().peek();
        host_player_heal(&mut app, &server, 7, 20);
        let heal = app
            .combat_texts
            .iter()
            .find(|t| t.active && t.text == "20")
            .expect("A09-0086: host 35 spawns the peer's HealLife text");
        assert_eq!(heal.color, crate::combat_text::HEAL_LIFE);
        assert_ne!(app.rngs.global().peek(), rng_before, "heal text jitter drew");
        let rng_before = app.rngs.global().peek();
        client_player_mana(&mut app, 7, 30);
        let mana = app
            .combat_texts
            .iter()
            .find(|t| t.active && t.text == "30")
            .expect("A09-0086: host 43 spawns the peer's HealMana text");
        assert_eq!(mana.color, crate::combat_text::HEAL_MANA);
        assert_ne!(app.rngs.global().peek(), rng_before, "mana text jitter drew");
    }

    /// A09-0259 — the flatten push uses the C# truncated player box
    /// (`(int)position.X/Y, width, height`, `WorldGen.cs:82299`/`:82338`): a
    /// fractional left edge that only reaches the cell before truncation is
    /// not pushed, and a peer's box is its mount-aware `PlayerNet::hitbox`.
    #[test]
    fn a09_0259_lift_players_truncates_and_uses_mount_hitbox() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.dead = false;
        p.width = player::WIDTH;
        p.height = player::HEIGHT;
        // Cell (4,3): rect x 64..80, y 48..64. Truncated x = 44, 44+20 = 64
        // does not intersect (the raw 44.5+20 = 64.5 did before the fix).
        p.x = 44.5;
        p.y = 50.0;
        app.player = Some(p);
        // Peer on the Bat mount (56: 20x18 body): truncated y = 20,
        // 20+18 = 38 does not reach the cell; the fixed HEIGHT 42 did.
        app.remote_players.insert(
            7,
            net::PlayerNet {
                id: 7,
                x: 70.2,
                y: 20.0,
                control_flags_b: net::BitsByte(1 << 7),
                mount_type: 56,
                ..Default::default()
            },
        );
        // Unmounted peer at the same spot: 20+42 = 62 > 48 -> pushed to 48-42=6.
        app.remote_players.insert(
            8,
            net::PlayerNet {
                id: 8,
                x: 70.2,
                y: 20.0,
                ..Default::default()
            },
        );
        lift_players_from_flattened_cell(&mut app, 4, 3);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.y, 50.0, "truncated local box 44..64 misses the cell");
        assert_eq!(p.gfx_off_y, 0.0);
        assert_eq!(
            app.remote_players[&7].y, 20.0,
            "the mounted peer's 18-high box misses the cell"
        );
        assert_eq!(
            app.remote_players[&8].y, 6.0,
            "the unmounted peer rides to rect.Y - 42"
        );
    }

    /// A09-0260 — `19` action 0 on a client runs `WorldGen.OpenDoor` in C#
    /// order (`WorldGen.cs:38125-38200`): each cut cell's `KillTile` cue +
    /// dust BEFORE its kill/reframe, then `PlaySound(8)`, then the 2x3 door
    /// write + 4x4 `TileFrame`. The global stream must match a scripted replay
    /// of that order (it differed under the old open_door-then-replay order).
    #[test]
    fn a09_0260_open_door_client_replays_cue_and_dust_before_reframe() {
        let door_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            for (row, fy) in [(3i32, 0i16), (4, 18), (5, 36)] {
                let idx = app.world.index(4, row);
                app.world.tiles[idx] = tr_core::Tile {
                    kind: 10,
                    frame_x: 0,
                    frame_y: fy,
                    ..Default::default()
                };
                app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            let cut = app.world.index(5, 3);
            app.world.tiles[cut] = tr_core::Tile {
                kind: 3, // cut plant: frame_x 0, 10-dust fail:false table
                ..Default::default()
            };
            app.world.tiles[cut].flags |= tr_core::tile::FLAG_ACTIVE;
            app
        };
        let mut app = door_app();
        let mut mirror = door_app();
        assert_eq!(
            app.rngs.global().peek(),
            mirror.rngs.global().peek(),
            "identical flow apps share the initial stream"
        );
        // Scripted C# order on the mirror: cue -> dust -> kill per cut cell,
        // door sound, then write + 4x4 reframe.
        let mut drops = Vec::new();
        let plan = edit::open_door_prepare(
            &mut mirror.world,
            4,
            3,
            1,
            &mut drops,
            mirror.rngs.global(),
        )
        .expect("the door plan prepares");
        assert_eq!(
            plan.cut_cells,
            vec![(5, 3)],
            "the plant is in the opening column"
        );
        let tile = *mirror.world.tile(5, 3).unwrap();
        let sounds =
            edit::kill_tile_sound_with_rng(tile.kind, tile.frame_x, false, mirror.rngs.global());
        for cue in [sounds.primary, sounds.extra, sounds.shatter]
            .into_iter()
            .flatten()
        {
            mirror.audio.play_kill_cue(
                cue,
                5.0 * TILE_PX,
                3.0 * TILE_PX,
                mirror.rngs.global(),
            );
        }
        {
            let ctx = mirror.spawn_ctx();
            let rng = mirror.rngs.global();
            crate::world_dust_tile::tile_break_burst(
                rng,
                mirror.disco,
                &mut mirror.dust,
                &ctx,
                &mirror.world,
                5,
                3,
                &tile,
                false,
            );
        }
        let _ = edit::kill_tile(&mut mirror.world, 5, 3, false, mirror.rngs.global());
        mirror.audio.play_door_sound(
            true,
            4.0 * TILE_PX,
            3.0 * TILE_PX,
            mirror.rngs.global(),
        );
        let _ = edit::open_door_commit(&mut mirror.world, &plan, None);
        // The reader under test.
        client_door_toggle(
            &mut app,
            net::DoorToggle {
                action: 0,
                x: 4,
                y: 3,
                direction: 1,
            },
        );
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.kind),
            Some(11),
            "the door opened"
        );
        assert_eq!(
            app.rngs.global().peek(),
            mirror.rngs.global().peek(),
            "the client reader consumes the global stream in C# order (cue+dust before reframe)"
        );
    }

    /// A09-0278 / `MessageBuffer.cs:1362`/`:1382`, `WorldGen.cs:38125-38143`:
    /// a remote client's `19` action 0 runs `WorldGen.OpenDoor` on the server
    /// (`netMode == 2`: dust ladder only) and the relayed `19` reaches the
    /// local listen-host client, which plays the cut cells' `KillTile` cue and
    /// dust on its own screen (plus the door Sound 8).
    #[test]
    fn a09_0278_listen_host_open_door_plays_cut_cues_and_dust() {
        let mut app = flow_app(None, vec![], vec![]);
        // Door 1x3 at column 4 rows 3..5 (frameY 0/18/36, frameX 0).
        for (row, fy) in [(3i32, 0i16), (4, 18), (5, 36)] {
            let idx = app.world.index(4, row);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // A cut plant (3) in the opening column (5, 3).
        let cut = app.world.index(5, 3);
        app.world.tiles[cut] = tr_core::Tile {
            kind: 3,
            ..Default::default()
        };
        app.world.tiles[cut].flags |= tr_core::tile::FLAG_ACTIVE;
        // The listen host's own screen: netMode-1 listener near the door.
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (74.0, 70.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        let server = net::Server::start(0, String::new()).unwrap();
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        host_door_toggle(
            &mut app,
            &server,
            1,
            net::DoorToggle {
                action: 0,
                x: 4,
                y: 3,
                direction: 1,
            },
        );
        assert!(
            app.world
                .tile(4, 3)
                .is_some_and(|t| t.active() && t.kind == 11),
            "the host opened the door"
        );
        assert!(
            app.audio.played_count() >= played_before + 2,
            "the listen host heard the cut cell's KillTile cue and the door Sound 8"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before + 10,
            "the listen host saw the kind-3 cut cell's KillTile dust burst"
        );
        assert_ne!(
            app.rngs.global().peek(),
            rng_before,
            "the echoed cue/dust drew on the global stream"
        );
    }

    /// A09-0196 / `TELogicSensor.cs:366-367` + `Wiring.cs:1453-1488`: breaking a
    /// lit logic sensor through the host `17` reader (which runs under
    /// `host_event`'s swapped-out `Off` role) must still broadcast the `59`
    /// `HitSwitch` and the wired door's `19` `DoorToggle` to every client.
    #[test]
    fn a09_0196_host_tile_edit_sensor_broadcasts_hit_switch_and_door_toggle() {
        let server = net::Server::start(0, String::new()).unwrap();
        let client = net::Client::connect(&server.addr().to_string()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the observer slot registered");
        server.set_state(1, net::slot_state::IN_WORLD);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 40, 40);
        app.world.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        app.world.compute_column_surface();
        app.world.compute_chunks();
        server.ensure_sections(1, app.world.width, app.world.height);
        // `host_event` runs with `self.net` swapped to `Off` (poll_net); keep
        // the dispatch role explicit like the poll_net swap.
        app.net = crate::app::NetRole::Off;
        app.net_dispatch_mode = Some(2);
        let (sx, sy) = (10i32, 10i32);
        server.mark_section_sent(1, net::section_x(sx), net::section_y(sy));
        // A lit PlayerAbove logic sensor (kind 423 + TELogicSensor entity).
        let idx = app.world.index(sx, sy);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 423,
            frame_x: 0,
            frame_y: 0,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let te_id = app.world.tile_entities.place_unchecked(
            tr_core::tile_entities::TeKind::LogicSensor,
            sx as i16,
            sy as i16,
        );
        if let Some(e) = app.world.tile_entities.by_id_mut(te_id) {
            e.data = tr_core::tile_entities::TeData::Logic {
                check: tr_core::tile_entities::SENSOR_PLAYER_ABOVE,
                on: true,
                counted: 0,
            };
        }
        // Red wire from the sensor to the head of a closed door (column 14,
        // rows 17..19, frames 0/18/36) so the pulse opens it and queues `19`.
        for x in sx..=14 {
            app.world
                .wires
                .set(x, 10, tr_core::wiring::WireColor::Red, true);
        }
        for y in 11..=17 {
            app.world
                .wires
                .set(14, y, tr_core::wiring::WireColor::Red, true);
        }
        for row in 0..3i32 {
            let di = app.world.index(14, 17 + row);
            app.world.tiles[di] = tr_core::Tile {
                kind: 10,
                frame_x: 0,
                frame_y: (row * 18) as i16,
                ..Default::default()
            };
            app.world.tiles[di].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        host_tile_edit(
            &mut app,
            &server,
            1,
            net::TileEdit {
                kind: 0,
                x: sx as i16,
                y: sy as i16,
                value: 0,
                style: 0,
            },
        );
        assert!(
            !app.world.tile(sx, sy).is_some_and(|t| t.active()),
            "the sensor tile broke"
        );
        let mut frames = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
        while std::time::Instant::now() < deadline {
            match client
                .events
                .recv_timeout(std::time::Duration::from_millis(50))
            {
                Ok(net::ClientEvent::Frame(msg)) => frames.push(msg),
                _ => break,
            }
        }
        assert!(
            frames.iter().any(|m| matches!(
                m,
                net::S2c::HitSwitch(h) if h.x == sx as i16 && h.y == sy as i16
            )),
            "the host 17 reader broadcasts 59 HitSwitch at the sensor: {frames:?}"
        );
        assert!(
            frames.iter().any(|m| matches!(
                m,
                net::S2c::DoorToggle(d) if d.action == 0 && d.x == 14 && d.y == 17
            )),
            "the wired door's 19 DoorToggle reaches the client: {frames:?}"
        );
    }

    /// C0199 — `MessageBuffer.cs:1307` calls `WorldGen.KillTile(num189,
    /// num190, flag23)` with the default `noItem: false`, so the client `17`
    /// kind-20 boulder arm keeps the `SpotProtected` guard (`WorldGen.cs:64180`)
    /// exactly like host kind 20 and client kind 0.
    #[test]
    fn a5_c0199_client_kind20_keeps_spot_protected() {
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        edit::clear_protected_spots();
        edit::protect_spot(4, 3);
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 20,
                x: 4,
                y: 3,
                value: 0,
                style: 0,
            },
        );
        assert!(
            app.world.tile(4, 3).is_some_and(|t| t.active() && t.kind == 1),
            "client kind 20 must pass no_item=false and keep SpotProtected"
        );
        edit::clear_protected_spots();
    }

    /// C0200 — the host wall dust ladder's `genRand` rolls run on the
    /// persistent global `Main.rand` stream (`app.rngs.global()`), not a
    /// seed-0 scratch stream, while `ctx.generating = true` refuses every
    /// `Dust.NewDust` before any draw (`Dust.cs:94-97`).
    #[test]
    fn a5_c0200_host_wall_dust_ladder_advances_global_rng() {
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 144;
        let mut probe = app.rngs.global().clone();
        let mut sink = tr_core::particles::DustPool::with_slots(16);
        let mut ctx = app.spawn_ctx();
        ctx.generating = true;
        crate::world_dust_wall::wall_break_burst(
            &mut probe,
            app.disco,
            &mut sink,
            &ctx,
            &app.world,
            4,
            3,
            144,
            10,
        );
        assert_ne!(
            probe.peek(),
            app.rngs.global().peek(),
            "wall 144's ladder has genRand draws to observe"
        );
        let before_dust = app.dust.slots().iter().filter(|d| d.active).count();
        host_wall_dust_ladder(&mut app, 4, 3, 144, 10);
        assert_eq!(
            app.rngs.global().peek(),
            probe.peek(),
            "host wall dust ladder advances the global Main.rand stream"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            before_dust,
            "generating ctx refuses Dust.NewDust on the host"
        );
    }

    /// C0200/C0202 — every host branch in this file (KillWall, ReplaceWall,
    /// kind-15 track pound) routes through the global-rng scratch-pool
    /// helpers; no seed-0/cloned scratch RNG or full-size `DustPool::new()`.
    #[test]
    fn a5_c0200_c0202_host_wall_and_track_branches_use_global_rng() {
        let src = include_str!("net_apply.rs").replace("\r\n", "\n");
        let non_test = &src[..src.find("#[cfg(test)]").expect("#[cfg(test)]")];
        assert!(
            !non_test.contains("UnifiedRandom::new(0)"),
            "host dust ladders must not use a seed-0 scratch stream"
        );
        assert!(
            !non_test.contains("rngs.global().clone()"),
            "host dust ladders must not clone-and-discard the global stream"
        );
        fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
            let start = src
                .find(&format!("fn {name}("))
                .unwrap_or_else(|| panic!("fn {name}"));
            let end = src[start..].find("\n}\n").expect("end of fn");
            &src[start..start + end]
        }
        assert!(
            fn_body(non_test, "wall_break_net")
                .contains("host_wall_dust_ladder(app, x, y, wall, count);"),
            "host KillWall uses the global-rng wall ladder"
        );
        assert!(
            fn_body(non_test, "replace_wall_net")
                .contains("host_wall_dust_ladder(app, x, y, old, 10);"),
            "host ReplaceWall uses the global-rng wall ladder"
        );
        assert!(
            fn_body(non_test, "host_tile_edit")
                .contains("host_tile_break_dust_ladder(app, x, y, &t, true);"),
            "host kind-15 track pound uses the global-rng tile ladder"
        );
    }

    /// C0201 — host edits no longer allocate Main.dust's 6001 slots as a dust
    /// sink: the two host ladders use a small scratch `DustPool::with_slots`.
    #[test]
    fn a5_c0201_host_edit_dust_sink_is_small_scratch_pool() {
        let src = include_str!("net_apply.rs").replace("\r\n", "\n");
        let non_test = &src[..src.find("#[cfg(test)]").expect("#[cfg(test)]")];
        assert!(
            !non_test.contains("DustPool::new()"),
            "no full 6001-slot DustPool per host edit"
        );
        assert!(
            non_test.contains("DustPool::with_slots(16)"),
            "host edits use the small scratch pool"
        );
    }

    /// C0202 — host `replace_wall_net` advances the persistent global stream
    /// through the ten ladder bodies while spawning no dust.
    #[test]
    fn a5_c0202_host_replace_wall_advances_global_rng() {
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: true,
        });
        let idx = app.world.index(4, 3);
        app.world.tiles[idx].wall = 144;
        let before = app.rngs.global().peek();
        let before_dust = app.dust.slots().iter().filter(|d| d.active).count();
        replace_wall_net(&mut app, 4, 3, 2, true);
        assert_eq!(
            app.world.tile(4, 3).map(|t| t.wall),
            Some(2),
            "host ReplaceWall wrote the target wall"
        );
        assert_ne!(
            app.rngs.global().peek(),
            before,
            "host ReplaceWall's ladder advances the global Main.rand stream"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            before_dust,
            "host ReplaceWall spawns no dust"
        );
    }

    /// C0698 — `MessageBuffer.cs:1938-1939`: the host's remote PvP toggle chat
    /// is `NetworkText.FromKey(Lang.mp[11/12], player.name)`, so the `82` TEXT
    /// module body must carry a mode-2 keyed `NetworkText` (not the host's
    /// resolved literal) for clients in other languages.
    #[test]
    fn a5_c0698_host_toggle_pvp_broadcasts_keyed_network_text() {
        let server = net::Server::start(0, String::new()).unwrap();
        let client = net::Client::connect(&server.addr().to_string()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the observer slot registered");
        server.set_state(1, net::slot_state::IN_WORLD);
        server.set_slot_name(1, "Alice".to_string());
        let mut app = flow_app(None, vec![], vec![]);
        for (hostile, expected_key) in [
            (true, "LegacyMultiplayer.11"),
            (false, "LegacyMultiplayer.12"),
        ] {
            host_toggle_pvp(&mut app, &server, 1, hostile);
            let mut got = None;
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
            while std::time::Instant::now() < deadline {
                match client.events.recv_timeout(std::time::Duration::from_millis(50)) {
                    Ok(net::ClientEvent::Frame(net::S2c::NetModule { module, body }))
                        if module == crate::app::netmodules::module_id::TEXT =>
                    {
                        got = Some(body);
                        break;
                    }
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            let body = got.expect("TEXT NetModule broadcast");
            let mut r = net::NetReader::new(&body);
            assert_eq!(r.u8(), Some(255), "server author byte");
            let text = net::NetText::read_from(&mut r).expect("NetworkText body");
            match &text.0 {
                crate::chat::WireText::Key { key, subs } => {
                    assert_eq!(key, expected_key, "keyed LegacyMultiplayer line");
                    assert_eq!(subs, &vec![crate::chat::WireText::literal("Alice")]);
                }
                other => panic!("expected a keyed NetworkText, got {other:?}"),
            }
        }
    }

    /// C0699 — `MessageBuffer.cs:2204`/`:2213`/`:2230`: the client `34`
    /// destroy/refusal arms call `WorldGen.KillTile(x, y)` with the default
    /// `noItem: false`, so `SpotProtected` still guards the anchor cell.
    #[test]
    fn a5_c0699_client_chest_kill_keeps_spot_protected() {
        edit::clear_protected_spots();
        for action in [0u8, 4, 2, 9] {
            let mut app = flow_app(None, vec![], vec![]);
            let idx = app.world.index(4, 3);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 1,
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            edit::protect_spot(4, 3);
            client_chest_updates(
                &mut app,
                net::ChestUpdates {
                    action,
                    x: 4,
                    y: 3,
                    style: 0,
                    chest: -1,
                },
            );
            assert!(
                app.world.tile(4, 3).is_some_and(|t| t.active() && t.kind == 1),
                "action {action}: chest kill must pass no_item=false and keep SpotProtected"
            );
        }
        edit::clear_protected_spots();
    }

    /// C0700 — `WorldGen.cs:64178-64183`: the fail tick (`value == 1`) of
    /// kinds 0/20 (`noItem: false`) returns silently on a `SpotProtected`
    /// cell (no cue, RNG, dust or re-frame); kind 4 (`noItem: true`) runs.
    #[test]
    fn a5_c0700_fail_tick_keeps_spot_protected_for_kinds_0_and_20() {
        edit::clear_protected_spots();
        for kind in [0u8, 20] {
            let mut app = flow_app(None, vec![], vec![]);
            let idx = app.world.index(4, 3);
            app.world.tiles[idx] = tr_core::Tile {
                kind: 2, // grass: cue, dust and conversions on the fail tick
                ..Default::default()
            };
            app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            edit::protect_spot(4, 3);
            let rng_before = app.rngs.global().peek();
            let played_before = app.audio.played_count();
            let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
            client_tile_edit(
                &mut app,
                net::TileEdit {
                    kind,
                    x: 4,
                    y: 3,
                    value: 1,
                    style: 0,
                },
            );
            assert!(
                app.world.tile(4, 3).is_some_and(|t| t.active() && t.kind == 2),
                "kind {kind}: protected cell survives the fail tick"
            );
            assert_eq!(
                app.rngs.global().peek(),
                rng_before,
                "kind {kind}: no Main.rand draw on the protected fail tick"
            );
            assert_eq!(
                app.audio.played_count(),
                played_before,
                "kind {kind}: no cue on the protected fail tick"
            );
            assert_eq!(
                app.dust.slots().iter().filter(|d| d.active).count(),
                dust_before,
                "kind {kind}: no dust on the protected fail tick"
            );
        }
        // Kind 4 (actuator rod, noItem: true) is exempt and runs the fail tick.
        let mut app = flow_app(None, vec![], vec![]);
        let idx = app.world.index(4, 3);
        app.world.tiles[idx] = tr_core::Tile {
            kind: 2,
            ..Default::default()
        };
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        edit::protect_spot(4, 3);
        let rng_before = app.rngs.global().peek();
        let played_before = app.audio.played_count();
        client_tile_edit(
            &mut app,
            net::TileEdit {
                kind: 4,
                x: 4,
                y: 3,
                value: 1,
                style: 0,
            },
        );
        assert_ne!(
            app.rngs.global().peek(),
            rng_before,
            "kind 4 fail tick still runs on a protected cell"
        );
        assert!(
            app.audio.played_count() > played_before,
            "kind 4 fail cue still plays"
        );
        edit::clear_protected_spots();
    }
}
