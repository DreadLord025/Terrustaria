//! The falling blocks — `WorldGen.SpawnFallingBlockProjectile`
//! (`WorldGen.cs:86039-86090`), `BlockBelowMakesSandFall` (`:86585-86604`),
//! `AllowsSandfall` (`:86612-86624`) and `GetSandfallProjData`
//! (`:86514-86570`). The tile-fall flight is `Projectile.AI_010`'s
//! `ai[0] == 1f` mode (`velocity.Y += 0.41f` per tick).
//!
//! The `TileID.Sets.Falling` kinds: 53 sand, 112 ebonsand, 234 crimsand,
//! 116 pearlsand, 224, 123 silt, 330-333 the snow variants, 495 — verbatim.
//!
//! The trigger runs from the tile-change path (the C# `TileFrame`'s
//! `:81380` check); the spawned projectile rides the app pool's data path
//! (`spawn_falling` → `spawn_with_data_ai`, W4-d1 retire) and the
//! `projectile_ai_falling` arm owns the flight + the landing.

use crate::tile::Tile;
use crate::world::World;

/// `TileID.Sets.Falling` — the kinds that fall when unsupported.
pub const FALLING: [u16; 11] = [53, 234, 112, 116, 224, 123, 330, 331, 332, 333, 495];

pub fn is_falling_kind(kind: u16) -> bool {
    FALLING.contains(&kind)
}

/// `GetSandfallProjData` (`WorldGen.cs:86514-86570`): the falling tile kind →
/// the projectile kind and the contact damage (the default 10; the snow
/// variants 0).
pub fn sandfall_proj_data(tile_kind: u16) -> (u16, i32) {
    match tile_kind {
        112 => (56, 10),
        59 => (39, 10),
        116 => (67, 10),
        123 => (71, 10),
        224 => (179, 10),
        234 => (241, 10),
        330 => (411, 0),
        331 => (412, 0),
        332 => (413, 0),
        333 => (414, 0),
        495 => (812, 10),
        // `default: projType = 31` — the sand ball.
        _ => (31, 10),
    }
}

/// `WorldGen.BlockBelowMakesSandFall` (`WorldGen.cs:86585-86604`): the tile
/// below is inactive; or the two below are inactive and the below is
/// non-solid; or the below is tile 165 (the hardened-sand blend). W4-d1:
/// public — `Kill_ExplodeTiles`'s aiStyle-10 death placement
/// (`Projectile.cs:77537`) reads it too.
pub fn block_below_makes_sand_fall(world: &World, x: i32, y: i32) -> bool {
    if y >= world.height - 1 {
        return false;
    }
    let Some(below) = world.tile(x, y + 1) else {
        return false;
    };
    // `tile.nactive()`: active and not actuator-hidden (`Tile.cs`).
    if !below.active() || below.flags & crate::tile::FLAG_INACTIVE != 0 {
        return true;
    }
    // AUDIT 3 c3016 — `Main.tile[i, j + 2]` (`WorldGen.cs:88197`) past the
    // last row throws `IndexOutOfRange`, swallowed by the `TileFrame`
    // try/catch (`:82894-82896`) so no sandfall spawns. Refuse instead of
    // reading the out-of-world cell as a plain "not nactive" (`false`). The
    // C# only reads `j + 2` after the `!tile.nactive()` arm above returned.
    if y + 2 >= world.height {
        return false;
    }
    let two_below = world
        .tile(x, y + 2)
        .is_some_and(|t| t.active() && t.flags & crate::tile::FLAG_INACTIVE == 0);
    if !two_below && (!below.active() || !crate::tiledata::TILE_SOLID.has(below.kind)) {
        return true;
    }
    below.active() && below.kind == 165
}

/// `WorldGen.AllowsSandfall` (`WorldGen.cs:86612-86624`): the tile ABOVE the
/// falling block must not be a chest/sensor/statue-anchor (the kinds that
/// sit on sand and must not drop). An absent above cell (out of world) refuses,
/// matching the C# `if (tileTopCache == null) return false;` (`:86614-86617`).
fn allows_sandfall(world: &World, x: i32, y: i32) -> bool {
    let Some(above) = world.tile(x, y - 1) else {
        return false;
    };
    if !above.active() {
        return true;
    }
    // `:86619`: `TileID.Sets.BasicChest` {21,467} + `BasicChestFake`
    // {441,468} + the explicit 323/88/80/77/26/475/470/597. The old port
    // hard-coded 21 and wrongly included 34/72 (neither is in the C# set).
    !(matches!(above.kind, 323 | 88 | 80 | 77 | 26 | 475 | 470 | 597)
        || crate::tiledata::SET_BASIC_CHEST.has(above.kind)
        || crate::tiledata::SET_BASIC_CHEST_FAKE.has(above.kind))
}

/// One falling-tile spawn request: the projectile kind, the contact damage
/// and the spawn pixel position (`i·16 + 8, j·16 + 8`) — the C# `NewProjectile`
/// argument, i.e. a box CENTRE; the app's `spawn_falling` converts it to the
/// top-left `pos` exactly as `Projectile.cs:10876-10877` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallSpawn {
    pub proj_kind: u16,
    pub damage: i32,
    pub x: f32,
    pub y: f32,
    pub tile_kind: u16,
}

/// `WorldGen.SpawnFallingBlockProjectile` (`WorldGen.cs:86039-86090`): the
/// checks + `tileCache.ClearTile()` (the caller clears) + the spawn data.
pub fn check_falling(world: &World, x: i32, y: i32) -> Option<FallSpawn> {
    let tile = world.tile(x, y)?;
    // `WorldGen.TileFrame` (`WorldGen.cs:82847-82860`): an inactive tile returns
    // before the `TileID.Sets.Falling` / `SpawnFallingBlockProjectile` call at
    // `:82889`. `Tile.ClearTile` keeps the stale kind, so a cleared sand cell
    // must not spawn a phantom falling block.
    if !tile.active() {
        return None;
    }
    let kind = tile.kind;
    if !is_falling_kind(kind) {
        return None;
    }
    if !block_below_makes_sand_fall(world, x, y) {
        return None;
    }
    if !allows_sandfall(world, x, y) {
        return None;
    }
    let (proj_kind, damage) = sandfall_proj_data(kind);
    Some(FallSpawn {
        proj_kind,
        damage,
        x: x as f32 * 16.0 + 8.0,
        y: y as f32 * 16.0 + 8.0,
        tile_kind: kind,
    })
}

/// `WorldGen.SpawnFallingBlockProjectile`'s client refusal (`WorldGen.cs:87635-
/// 87638`): `if (Main.netMode == 1) return false;` — a client-side break never
/// spawns a local sandfall projectile (the host's spawn is replicated). The
/// pure [`check_falling`] carries no net-mode input (the projectile probe and
/// the tests use it), so the tile-frame/edit callers go through this guard.
///
/// This is the pre-split guard: it returns the single-player [`FallSpawn`]
/// shape for every non-client mode. The full `netMode == 0` / `netMode == 2`
/// split (`.41` vs `.5` launch, `position.Y += 2`, `netUpdate`,
/// `SendTileSquare`, dedup scan) is [`fall_spawn_plan`] +
/// [`server_fall_duplicate`].
pub fn check_falling_for_net(world: &World, x: i32, y: i32, net_mode: u8) -> Option<FallSpawn> {
    if net_mode == 1 {
        return None;
    }
    check_falling(world, x, y)
}

/// `WorldGen.cs:87676` — the server branch's `NewProjectile` `velocity.Y`
/// argument, overwritten to [`SERVER_FALL_VELOCITY_Y`] on `:87677`.
pub const SERVER_FALL_SPAWN_VELOCITY_Y: f32 = 2.5;
/// `WorldGen.cs:87677` — `Main.projectile[num2].velocity.Y = 0.5f`.
pub const SERVER_FALL_VELOCITY_Y: f32 = 0.5;
/// `WorldGen.cs:87678` — `Main.projectile[num2].position.Y += 2f`.
pub const SERVER_FALL_POSITION_Y_OFFSET: f32 = 2.0;
/// `WorldGen.cs:87666` — the server dedup scan's fixed slot bound:
/// `for (int k = 0; k < 1000; k++)`.
pub const SERVER_FALL_DEDUP_SLOTS: usize = 1000;
/// `WorldGen.cs:87668` — `Math.Abs(timeLeft - 3600) < 60`.
pub const SERVER_FALL_DEDUP_TIME_LEFT_WINDOW: i32 = 60;
/// `WorldGen.cs:87668` — `Distance(new Vector2(i * 16 + 8, j * 16 + 10)) < 4f`.
pub const SERVER_FALL_DEDUP_RADIUS: f32 = 4.0;

/// The `Projectile.NewProjectile` arguments and the post-spawn writes
/// `WorldGen.SpawnFallingBlockProjectile` performs for a net mode
/// (`WorldGen.cs:87655-87685`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallSpawnPlan {
    /// The `NewProjectile` centre (`i*16+8, j*16+8`).
    pub spawn: FallSpawn,
    /// The `NewProjectile` `velocity.X` argument (`0f` in both branches).
    pub spawn_velocity_x: f32,
    /// The `NewProjectile` `velocity.Y` argument (`0.41f` SP, `2.5f` server).
    pub spawn_velocity_y: f32,
    /// `Main.projectile[num].velocity.Y = 0.5f` (`:87677`), server only.
    pub post_velocity_y: Option<f32>,
    /// `Main.projectile[num].position.Y += 2f` (`:87678`), server only.
    pub position_y_offset: f32,
    /// `Main.projectile[num].netUpdate = true` (`:87679`), server only.
    pub net_update: bool,
    /// `Main.projectile[num].ai[0] = 1f` (`:87658`), single-player only — the
    /// server branch never writes `ai[0]`.
    pub tile_fall_ai0: bool,
    /// `SquareTileFrame(i, j)` (`:87659` / `:87681`), both branches.
    pub square_tile_frame: bool,
    /// `NetMessage.SendTileSquare(-1, i, j)` (`:87682`), server only.
    pub send_tile_square: bool,
    /// `ExploitDestroyQueue.Enqueue((i, j))` and `(i, j - 1)`
    /// (`:87660-87661` / `:87683-87684`), both branches.
    pub exploit_destroy_queue: [(i32, i32); 2],
}

/// One projectile slot's fields read by the server dedup scan
/// (`WorldGen.cs:87668`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallDedupProbe {
    pub active: bool,
    pub owner: u8,
    pub kind: u16,
    pub time_left: i32,
    /// `Projectile.Center.X` in pixels (`Entity.Center`).
    pub center_x: f32,
    /// `Projectile.Center.Y` in pixels (`Entity.Center`).
    pub center_y: f32,
}

/// `WorldGen.cs:87665-87673`: the server's 1000-slot duplicate scan. Matches
/// when a slot is active, owned by `my_player`, of `proj_kind`, within
/// `|timeLeft - 3600| < 60` and closer than 4 px to `(i*16+8, j*16+10)`.
pub fn server_fall_duplicate(
    probes: &[FallDedupProbe],
    tile_x: i32,
    tile_y: i32,
    proj_kind: u16,
    my_player: u8,
) -> bool {
    let target_x = tile_x as f32 * 16.0 + 8.0;
    let target_y = tile_y as f32 * 16.0 + 10.0;
    probes.iter().take(SERVER_FALL_DEDUP_SLOTS).any(|p| {
        let dx = p.center_x - target_x;
        let dy = p.center_y - target_y;
        p.active
            && p.owner == my_player
            && p.kind == proj_kind
            && (p.time_left - TIME_LEFT_DEFAULT).abs() < SERVER_FALL_DEDUP_TIME_LEFT_WINDOW
            && (dx * dx + dy * dy).sqrt() < SERVER_FALL_DEDUP_RADIUS
    })
}

/// The non-client `SpawnFallingBlockProjectile` branch split
/// (`WorldGen.cs:87633-87687`): `netMode == 0` spawns at `velocity.Y = 0.41`
/// with `ai[0] = 1` (`:87655-87662`); `netMode == 2` spawns at `velocity.Y =
/// 0.5` with `position.Y += 2` and `netUpdate = true` after the
/// [`server_fall_duplicate`] gate (`:87663-87685`). `None` for `netMode == 1`
/// (`:87635-87638`) or a mode neither `if` matches.
pub fn fall_spawn_plan(world: &World, x: i32, y: i32, net_mode: u8) -> Option<FallSpawnPlan> {
    let spawn = check_falling(world, x, y)?;
    match net_mode {
        0 => Some(FallSpawnPlan {
            spawn,
            spawn_velocity_x: 0.0,
            // `:87657` `0f, 0.41f`.
            spawn_velocity_y: TILE_FALL_GRAVITY,
            post_velocity_y: None,
            position_y_offset: 0.0,
            net_update: false,
            tile_fall_ai0: true,
            square_tile_frame: true,
            send_tile_square: false,
            exploit_destroy_queue: [(x, y), (x, y - 1)],
        }),
        2 => Some(FallSpawnPlan {
            spawn,
            spawn_velocity_x: 0.0,
            // `:87676` `0f, 2.5f`, then `:87677` `velocity.Y = 0.5f`.
            spawn_velocity_y: SERVER_FALL_SPAWN_VELOCITY_Y,
            post_velocity_y: Some(SERVER_FALL_VELOCITY_Y),
            position_y_offset: SERVER_FALL_POSITION_Y_OFFSET,
            net_update: true,
            tile_fall_ai0: false,
            square_tile_frame: true,
            send_tile_square: true,
            exploit_destroy_queue: [(x, y), (x, y - 1)],
        }),
        _ => None,
    }
}

// W4-d1 retired the frozen-tail flight helpers when the natural-fall
// spawner moved to the data path: `projectile_ai_falling` owns that arm's
// gravity ladder and `death_place` owns its landing (the C# placement gate
// is the plain `!Main.tile[x, y].active()` at `Projectile.cs:79255` plus the
// below-tile 314/421/422 + `BlockBelowMakesSandFall` refusals, `:79261-
// 79282`). The old `landed`/`can_place_back` predicates were dead — the
// `falling_tile` field stays `None` on every slot
// (`projectile_ai_falling.rs:20-21`) — and contradicted that gate, so they
// are removed. The two data constants below stay (`TIME_LEFT_DEFAULT` is the
// app's `SetDefaults` timeLeft).

/// The tile-fall flight: `AI_010`'s `ai[0] == 1f` mode — `velocity.Y +=
/// 0.41f` per tick, the landing when the tile below is solid.
pub const TILE_FALL_GRAVITY: f32 = 0.41;

/// The falling projectile's `SetDefaults` `timeLeft` (3600).
pub const TIME_LEFT_DEFAULT: i32 = 3600;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};
    use crate::tiledata::TILE_SOLID;

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_sand_with_air_below_spawns_the_sandball() {
        let mut w = world();
        put(&mut w, 10, 20, 53); // sand, air below
        let spawn = check_falling(&w, 10, 20).unwrap();
        assert_eq!(spawn.proj_kind, 31, "the default sand ball (`:86570`)");
        assert_eq!(spawn.damage, 10);
        assert_eq!(spawn.x, 10.0 * 16.0 + 8.0);
        assert_eq!(spawn.tile_kind, 53);
    }

    #[test]
    fn the_sand_on_solid_ground_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 21, 1); // stone below
        assert!(check_falling(&w, 10, 20).is_none());
    }

    #[test]
    fn the_hardened_sand_blend_below_makes_sand_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 21, 165); // the blend below
        assert!(check_falling(&w, 10, 20).is_some(), "tile 165 below");
    }

    #[test]
    fn the_sandfall_data_map_is_verbatim() {
        assert_eq!(sandfall_proj_data(112), (56, 10));
        assert_eq!(sandfall_proj_data(59), (39, 10));
        assert_eq!(sandfall_proj_data(234), (241, 10));
        assert_eq!(sandfall_proj_data(116), (67, 10), "pearlsand");
        assert_eq!(sandfall_proj_data(330), (411, 0), "the snow variants dmg 0");
        assert_eq!(sandfall_proj_data(333), (414, 0));
        assert_eq!(sandfall_proj_data(495), (812, 10));
        assert_eq!(sandfall_proj_data(53), (31, 10), "the default sand ball");
    }

    #[test]
    fn the_sand_under_a_chest_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 19, 21); // a chest above blocks the fall
        assert!(check_falling(&w, 10, 20).is_none(), "`AllowsSandfall`");
    }

    /// `AllowsSandfall` (`WorldGen.cs:86619`): the blocker set is
    /// `BasicChest` {21,467} + `BasicChestFake` {441,468} + the explicit
    /// 323/88/80/77/26/475/470/597. 34 and 72 are NOT in the C# set — the
    /// old hard-coded arm falsely blocked them.
    #[test]
    fn the_sandfall_blocker_set_is_the_csharp_chest_set_plus_the_explicit_kinds() {
        for kind in [21u16, 467, 441, 468, 323, 88, 80, 77, 26, 475, 470, 597] {
            let mut w = world();
            put(&mut w, 10, 20, 53);
            put(&mut w, 10, 19, kind);
            assert!(
                check_falling(&w, 10, 20).is_none(),
                "{kind} is a C# sandfall blocker"
            );
        }
        for kind in [34u16, 72] {
            let mut w = world();
            put(&mut w, 10, 20, 53);
            put(&mut w, 10, 19, kind);
            assert!(
                check_falling(&w, 10, 20).is_some(),
                "{kind} is not in the C# blocker set"
            );
        }
    }

    #[test]
    fn the_falling_set_is_verbatim() {
        for kind in FALLING {
            assert!(is_falling_kind(kind));
        }
        assert!(!is_falling_kind(1));
        assert!(TILE_SOLID.has(53), "the sand is solid");
    }

    /// `WorldGen.TileFrame` (`WorldGen.cs:82847-82860`) returns before
    /// `SpawnFallingBlockProjectile` (`:82889`) when `!tile.active()`;
    /// `Tile.ClearTile` (`Tile.cs:123-128`) keeps the stale `type`, so a
    /// cleared sand cell must not spawn a phantom falling block.
    #[test]
    fn an_inactive_tile_with_a_stale_sand_kind_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        w.tile_mut(10, 20).unwrap().clear_tile();
        assert!(!w.tiles[w.index(10, 20)].active());
        assert_eq!(w.tiles[w.index(10, 20)].kind, 53, "the kind survives");
        assert!(check_falling(&w, 10, 20).is_none());
    }

    /// `SpawnFallingBlockProjectile` (`WorldGen.cs:87655-87685`): the
    /// single-player and server branches differ in spawn velocity, position
    /// offset, `ai[0]`/`netUpdate` and `SendTileSquare`.
    #[test]
    fn the_fall_spawn_plan_splits_single_player_and_server() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        let expected_spawn = check_falling(&w, 10, 20).unwrap();

        let sp = fall_spawn_plan(&w, 10, 20, 0).expect("netMode 0 spawns");
        assert_eq!(sp.spawn, expected_spawn);
        assert_eq!(sp.spawn_velocity_x, 0.0);
        assert_eq!(sp.spawn_velocity_y, 0.41, "`:87657` 0f, 0.41f");
        assert_eq!(sp.post_velocity_y, None);
        assert_eq!(sp.position_y_offset, 0.0);
        assert!(!sp.net_update);
        assert!(sp.tile_fall_ai0, "`:87658` ai[0] = 1f");
        assert!(sp.square_tile_frame, "`:87659` SquareTileFrame");
        assert!(!sp.send_tile_square, "SP sends no tile square");
        assert_eq!(sp.exploit_destroy_queue, [(10, 20), (10, 19)]);

        let server = fall_spawn_plan(&w, 10, 20, 2).expect("netMode 2 spawns");
        assert_eq!(server.spawn, expected_spawn);
        assert_eq!(server.spawn_velocity_y, 2.5, "`:87676` 0f, 2.5f");
        assert_eq!(server.post_velocity_y, Some(0.5), "`:87677` velocity.Y = 0.5f");
        assert_eq!(server.position_y_offset, 2.0, "`:87678` position.Y += 2f");
        assert!(server.net_update, "`:87679` netUpdate = true");
        assert!(!server.tile_fall_ai0, "the server branch never writes ai[0]");
        assert!(server.square_tile_frame, "`:87681` SquareTileFrame");
        assert!(server.send_tile_square, "`:87682` SendTileSquare(-1, i, j)");
        assert_eq!(server.exploit_destroy_queue, [(10, 20), (10, 19)]);

        // `if (Main.netMode == 1) return false;` (`:87635-87638`); no other
        // mode matches either branch.
        assert!(fall_spawn_plan(&w, 10, 20, 1).is_none());
        assert!(fall_spawn_plan(&w, 10, 20, 3).is_none());
        // The tile checks still gate the plan: sand on solid ground skips.
        put(&mut w, 10, 21, 1);
        assert!(fall_spawn_plan(&w, 10, 20, 0).is_none());
        assert!(fall_spawn_plan(&w, 10, 20, 2).is_none());
    }

    /// `WorldGen.cs:87665-87673`: the server dedup scan matches active,
    /// `myPlayer`-owned, same-kind projectiles within `|timeLeft-3600| < 60`
    /// and `Distance(Center, (i*16+8, j*16+10)) < 4f`.
    #[test]
    fn the_server_dedup_scan_matches_the_csharp_filter() {
        // Target for tile (10, 20): (10*16+8, 20*16+10) = (168, 330).
        let hit = FallDedupProbe {
            active: true,
            owner: 0,
            kind: 31,
            time_left: 3600,
            center_x: 168.0,
            center_y: 333.0, // 3 px below the target: < 4
        };
        assert!(server_fall_duplicate(&[hit], 10, 20, 31, 0));
        // Strict radius: exactly 4 px is not a match.
        let edge = FallDedupProbe {
            center_y: 334.0,
            ..hit
        };
        assert!(!server_fall_duplicate(&[edge], 10, 20, 31, 0));
        // The target Y is j*16+10, not the spawn centre j*16+8: a slot at
        // (168, 328) is 2 px from (168, 330) — matches.
        let spawn_centre = FallDedupProbe {
            center_y: 328.0,
            ..hit
        };
        assert!(server_fall_duplicate(&[spawn_centre], 10, 20, 31, 0));
        // `Math.Abs(timeLeft - 3600) < 60`: 3541..=3659 pass, the edges fail.
        for time_left in [3541, 3659] {
            assert!(server_fall_duplicate(
                &[FallDedupProbe { time_left, ..hit }],
                10,
                20,
                31,
                0
            ));
        }
        for time_left in [3540, 3660] {
            assert!(!server_fall_duplicate(
                &[FallDedupProbe { time_left, ..hit }],
                10,
                20,
                31,
                0
            ));
        }
        // active / owner / kind gates.
        assert!(!server_fall_duplicate(
            &[FallDedupProbe { active: false, ..hit }],
            10,
            20,
            31,
            0
        ));
        assert!(!server_fall_duplicate(&[hit], 10, 20, 31, 1));
        assert!(!server_fall_duplicate(
            &[FallDedupProbe { owner: 1, ..hit }],
            10,
            20,
            31,
            0
        ));
        assert!(!server_fall_duplicate(&[hit], 10, 20, 32, 0));
        // `for (int k = 0; k < 1000; k++)`: the 1001st slot is not scanned.
        let mut probes = vec![
            FallDedupProbe {
                active: false,
                ..hit
            };
            1001
        ];
        probes[1000] = hit;
        assert!(!server_fall_duplicate(&probes, 10, 20, 31, 0));
        probes[999] = hit;
        assert!(server_fall_duplicate(&probes, 10, 20, 31, 0));
        // No active matching slot: no duplicate, spawn proceeds.
        assert!(!server_fall_duplicate(&[], 10, 20, 31, 0));
    }

    /// AUDIT 3 c3016 — `WorldGen.BlockBelowMakesSandFall` (`WorldGen.cs:88181-
    /// 88206`): the cell two below (`:88197` `Main.tile[i, j + 2]`) past the
    /// last row throws `IndexOutOfRange`, swallowed by the `TileFrame`
    /// try/catch (`:82894-82896`) so no sandfall spawns. The out-of-world
    /// `Option` read must refuse instead of treating the missing cell as a
    /// plain "not nactive" (which returned true over a non-solid below).
    #[test]
    fn c3016_two_below_outside_the_world_refuses_the_sand_fall() {
        let mut w = world(); // 64x64
        put(&mut w, 10, 62, 53); // sand on the second-to-last row
        put(&mut w, 10, 63, 4); // non-solid active torch below
        assert!(
            !block_below_makes_sand_fall(&w, 10, 62),
            "j + 2 = 64 is outside the world: the C# read throws"
        );
        assert!(
            check_falling(&w, 10, 62).is_none(),
            "no sandfall spawns at the bottom edge"
        );
        // In-bounds control: the same non-solid below one row up has both
        // cells inside the world; two-below is the active torch (nactive), so
        // `!nactive` is false and the tile is not 165 — no fall.
        put(&mut w, 10, 61, 53);
        put(&mut w, 10, 62, 4);
        assert!(!block_below_makes_sand_fall(&w, 10, 61));
        // The `!tile.nactive()` arm (`:88193-88196`) still answers true
        // BEFORE the `j + 2` read: an inactive cell below falls at the edge.
        put(&mut w, 10, 62, 53);
        w.tile_mut(10, 63).unwrap().kind = 0;
        w.tile_mut(10, 63).unwrap().flags &= !FLAG_ACTIVE;
        assert!(block_below_makes_sand_fall(&w, 10, 62));
        assert!(check_falling(&w, 10, 62).is_some());
        // The early `j >= maxTilesY - 1` arm still refuses the last row.
        assert!(!block_below_makes_sand_fall(&w, 10, 63));
    }
}
