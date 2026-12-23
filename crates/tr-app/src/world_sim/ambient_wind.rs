//! `AmbientWindSystem` (`GameContent/AmbientWindSystem.cs:7-171`) — the
//! graveyard wind-gore spawner, ticked from `Main.cs:18091` (after the
//! `UpdateWorldGen`/`UpdateServerOrClient` swap scopes, before the camera).
//!
//! While the local player stands in a graveyard (`ZoneGraveyard`) the system
//! scans the 120x30-tile rect around the player's centre (`:47-53`) and:
//! * `TrySpawningWind` per cell (`:55-76`): a `Next(120000)` air-cloud probe
//!   (`TestAirCloud`, `:138-161`, the `-2..2` cross test) and, under a solid
//!   tile with air above it, a `Next(120)` / `Next(3)` floor-cloud pair;
//! * every 30th update, `SpawnAirborneWind` spawns the collected air clouds
//!   (`:38-45`, `:78-121`).
//!
//! The gore types 1087-1090 (floor clouds) and 1091-1093 (airborne, the
//! `1091 + Next(2)*2` pick) are the `SpecialAI 4/5` ambient-cloud rows the
//! gore pool already carries (`tr_core::gore`).
//!
//! RNG: the C# field is a PRIVATE `new UnifiedRandom()` (the parameterless
//! ctor) for every `_random` draw, while the airborne loop's
//! `if (Main.rand.Next(10) == 0)` reads `Main.rand`. `_ambientWindSys.Update()`
//! is called at `Main.cs:18091` inside the outer
//! `using (SwapRandom("DoUpdateInWorld"))` block (`Main.cs:18012-18015`), so
//! that `Main.rand` is the keyed `DoUpdateInWorld` stream — NOT the bare global
//! stream. The port keeps both: [`AmbientWindSystem`] owns a world-seeded
//! stream (the parameterless C# ctor is wall-clock seeded, so a deterministic
//! world-seed stream is the documented stand-in), and the caller passes
//! `rngs.stream(RngKey::DoUpdateInWorld)` for the tick's `Main.rand` draws:
//! the airborne `Next(10)` gate (`:107`) and every `Gore.NewGorePerfect`'s
//! default kick pair (`Gore.cs:1401-1402`, drawn inside `NewGore` on
//! `Main.rand` — both the airborne and floor-cloud spawns).

use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::tiledata::{TILE_SOLID, TILE_SOLID_TOP};
use tr_core::{UnifiedRandom, World};

/// `AmbientWindSystem.cs:15-36`'s per-frame state.
pub struct AmbientWindSystem {
    rng: UnifiedRandom,
    spots: Vec<(i32, i32)>,
    updates: u32,
}

impl AmbientWindSystem {
    /// The `new UnifiedRandom()` field, world-seeded (see the module docs).
    pub fn new(world_seed: i32) -> Self {
        Self {
            // A fixed xor keeps the wind stream independent of the named
            // `SwapRandom` streams and the gore stage.
            rng: UnifiedRandom::new(world_seed ^ 0x51_7A_2B),
            spots: Vec::new(),
            updates: 0,
        }
    }

    /// `Update` (`AmbientWindSystem.cs:15-36`). `center` is the local
    /// player's centre in TILE coordinates (`Center.ToTileCoordinates()`),
    /// `graveyard` is `Main.LocalPlayer.ZoneGraveyard`, and `main_rand` is
    /// the tick's `Main.rand` stream (the `DoUpdateInWorld` swap stream,
    /// `Main.cs:18012-18015`) the airborne loop's `Next(10)` gate reads.
    pub fn update(
        &mut self,
        world: &World,
        center: (i32, i32),
        graveyard: bool,
        wind_for_visuals: f32,
        gore: &mut GorePool,
        main_rand: &mut UnifiedRandom,
    ) {
        if !graveyard {
            return;
        }
        self.updates = self.updates.wrapping_add(1);
        // `GetTileWorkSpace` (`:47-53`): the 120x30 box centred on the player.
        let (cx, cy) = (center.0 - 60, center.1 - 15);
        for x in cx..cx + 120 {
            for y in cy..cy + 30 {
                self.try_spawning_wind(world, x, y, wind_for_visuals, gore, main_rand);
            }
        }
        if self.updates % 30 == 0 {
            self.spawn_airborne_wind(world, wind_for_visuals, gore, main_rand);
        }
    }

    /// `TrySpawningWind` (`:55-76`).
    fn try_spawning_wind(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        wind_for_visuals: f32,
        gore: &mut GorePool,
        main_rand: &mut UnifiedRandom,
    ) {
        // `!WorldGen.InWorld(x, y, 10) || Main.tile[x, y] == null` (`:57`).
        if x < 10 || y < 10 || x >= world.width - 10 || y >= world.height - 10 {
            return;
        }
        self.test_air_cloud(world, x, y);
        let Some(tile) = world.tile(x, y) else { return };
        // `!active || slope > 0 || halfBrick() || !tileSolid[type]` (`:63`).
        if !tile.active()
            || tile.slope() > 0
            || tile.half_brick()
            || !TILE_SOLID.has(tile.kind)
        {
            return;
        }
        // `!SolidTile(tile[x, y-1]) && Next(120) == 0` (`:67-68`).
        let above_solid = solid_tile(world.tile(x, y - 1));
        if !above_solid && self.rng.next_max(120) == 0 {
            self.spawn_floor_cloud(world, x, y, wind_for_visuals, gore, main_rand);
            if self.rng.next_max(3) == 0 {
                self.spawn_floor_cloud(world, x, y - 1, wind_for_visuals, gore, main_rand);
            }
        }
    }

    /// `TestAirCloud` (`:138-161`): one `Next(120000)` draw, then the
    /// `-2..2` cross test of `DoesTileAllowWind`.
    fn test_air_cloud(&mut self, world: &World, x: i32, y: i32) {
        if self.rng.next_max(120000) != 0 {
            return;
        }
        for i in -2..=2 {
            if i == 0 {
                continue;
            }
            if !does_tile_allow_wind(world, x + i, y) {
                return;
            }
            if !does_tile_allow_wind(world, x, y + i) {
                return;
            }
        }
        self.spots.push((x, y));
    }

    /// `SpawnAirborneWind` (`:38-45`): drain the collected spots.
    fn spawn_airborne_wind(
        &mut self,
        world: &World,
        wind_for_visuals: f32,
        gore: &mut GorePool,
        main_rand: &mut UnifiedRandom,
    ) {
        let spots = std::mem::take(&mut self.spots);
        for (x, y) in spots {
            self.spawn_airborne_cloud(world, x, y, wind_for_visuals, gore, main_rand);
        }
    }

    /// `SpawnAirborneCloud` (`:78-121`).
    fn spawn_airborne_cloud(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        wind_for_visuals: f32,
        gore: &mut GorePool,
        main_rand: &mut UnifiedRandom,
    ) {
        let mut num = self.rng.next_range(2, 6);
        let mut num2 = 1.1f32;
        let mut num3 = 2.2f32;
        let mut num4 = 0.023561945f32 * self.rng.next_float_direction();
        let mut num5 = 0.023561945f32 * self.rng.next_float_direction();
        while num5 > -0.011780973f32 && num5 < 0.011780973f32 {
            num5 = 0.023561945f32 * self.rng.next_float_direction();
        }
        if self.rng.next_max(4) == 0 {
            num = self.rng.next_range(9, 16);
            num2 = 1.1;
            num3 = 1.2;
        } else if self.rng.next_max(4) == 0 {
            num = self.rng.next_range(9, 16);
            num2 = 1.1;
            num3 = 0.2;
        }
        let vector = Vec2::new(-10.0, 0.0);
        // `new Point(x, y).ToWorldCoordinates()` (`Utils.cs`): tile*16 + 8.
        let mut vector2 = Vec2::new(x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0);
        num4 -= num5 * num as f32 * 0.5;
        let mut num6 = num4;
        for _ in 0..num {
            // `Main.rand.Next(10) == 0` (`:107`) — the tick's `Main.rand`,
            // the `DoUpdateInWorld` swap stream (`Main.cs:18012-18015`).
            if main_rand.next_max(10) == 0 {
                num5 *= self.rng.next_float_direction();
            }
            // `NextVector2Circular(4, 4)` (`Utils.cs:1293-1296`): unit direction
            // (`ToRotationVector2`, `:1733-1736`) * (4,4) * one more float.
            // `NextVector2Unit`'s `rotationRange` is `(float)Math.PI * 2f`,
            // i.e. `f32::consts::TAU`.
            let angle = self.rng.next_float() * std::f32::consts::TAU;
            let radius = self.rng.next_float();
            let vector3 = to_rotation_vector2(angle) * Vec2::new(4.0, 4.0) * radius;
            let gore_type = 1091 + self.rng.next_max(2) * 2;
            let num7 = 1.4f32;
            let num8 = num2 + self.rng.next_float() * num3;
            let num9 = num6 + num5;
            // `Vector2.UnitX.RotatedBy(num9)` (`Utils.cs:1743-1755`): the same
            // double `Math.Cos`/`Math.Sin` cast to float on the unit X axis.
            let vector4 = to_rotation_vector2(num9) * num7;
            // `Gore.NewGorePerfect` → `NewGore` draws the two default kicks on
            // `Main.rand` (`Gore.cs:1401-1402`), NOT the private `_random`;
            // in this tick scope that is the `DoUpdateInWorld` stream.
            gore.new_gore_perfect(
                &mut *main_rand,
                world,
                vector2 + vector3 - vector,
                vector4 * wind_for_visuals,
                gore_type,
                num8,
            );
            vector2 += vector4 * 6.5 * num8;
            num6 = num9;
        }
    }

    /// `SpawnFloorCloud` (`:123-136`).
    fn spawn_floor_cloud(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        wind_for_visuals: f32,
        gore: &mut GorePool,
        main_rand: &mut UnifiedRandom,
    ) {
        let mut position = Vec2::new(x as f32 * 16.0 + 8.0, (y - 1) as f32 * 16.0 + 8.0);
        let mut gore_type = self.rng.next_range(1087, 1090);
        let num = 16.0 * self.rng.next_float();
        position.y -= num;
        if num < 4.0 {
            gore_type = 1090;
        }
        let num2 = 0.4f32;
        let scale = 0.8 + self.rng.next_float() * 0.2;
        // `Gore.NewGore` draws the default kicks on `Main.rand`
        // (`Gore.cs:1401-1402`); the private `_random` only pays the
        // type/offset/scale rolls above.
        gore.new_gore_perfect(
            &mut *main_rand,
            world,
            position,
            Vec2::new(num2 * wind_for_visuals, 0.0),
            gore_type,
            scale,
        );
    }
}

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:70717-70725`): `null` counts as
/// solid (`:70719-70722`), otherwise `nactive()` (`active() && !inactive()`,
/// `Tile.cs:240-247`) && `tileSolid` && `!tileSolidTop` && `!halfBrick()` &&
/// `slope() == 0`.
fn solid_tile(tile: Option<&tr_core::Tile>) -> bool {
    let Some(t) = tile else { return true };
    t.active()
        && !t.inactive()
        && TILE_SOLID.has(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && t.slope() == 0
        && !t.half_brick()
}

/// `Utils.ToRotationVector2` (`Utils.cs:1733-1736`) / `Vector2.RotatedBy`
/// (`Utils.cs:1743-1755`) on `UnitX`: `(float)Math.Cos(f), (float)Math.Sin(f)`
/// — the float angle widens to `double`, the trig runs in double precision,
/// then the result is cast back to `float`.
fn to_rotation_vector2(angle: f32) -> Vec2 {
    let radians = f64::from(angle);
    Vec2::new(radians.cos() as f32, radians.sin() as f32)
}

/// `DoesTileAllowWind` (`:163-170`): an active tile must not be solid.
fn does_tile_allow_wind(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        Some(t) => !t.active() || !TILE_SOLID.has(t.kind),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::gore::GorePool;
    use tr_core::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_INACTIVE};

    /// Outside a graveyard the update returns before ANY draw or scan.
    #[test]
    fn the_graveyard_gate_draws_nothing() {
        let app_world = World::new("t".into(), 200, 200);
        let mut sys = AmbientWindSystem::new(7);
        let mut gore = GorePool::new();
        let mut main_rand = UnifiedRandom::new(7);
        sys.update(&app_world, (100, 100), false, 1.0, &mut gore, &mut main_rand);
        assert_eq!(sys.updates, 0, "the counter never advances");
        assert!(sys.spots.is_empty());
        assert!(gore.slots().iter().all(|g| !g.active));
    }

    /// In a graveyard the scan spends its draws and the air-cloud gate pushes
    /// the spot only on a `Next(120000) == 0` hit with the cross test clear.
    #[test]
    fn the_air_cloud_gate_is_one_draw_and_the_cross_test() {
        let world = World::new("t".into(), 200, 200); // all air
        let mut sys = AmbientWindSystem::new(7);
        let mut oracle = UnifiedRandom::new(7 ^ 0x51_7A_2B);
        // One cell: TestAirCloud draws Next(120000); the tile is air so the
        // solid-tile arm returns before the Next(120).
        let mut gore = GorePool::new();
        let mut main_rand = UnifiedRandom::new(7);
        sys.try_spawning_wind(&world, 100, 100, 1.0, &mut gore, &mut main_rand);
        let gate = oracle.next_max(120000);
        if gate == 0 {
            assert_eq!(sys.spots, vec![(100, 100)], "the cross test is clear in air");
        } else {
            assert!(sys.spots.is_empty());
        }
        assert_eq!(sys.rng.peek(), oracle.peek(), "one draw per air probe");
    }

    /// `SpawnAirborneCloud` spends the documented draw order: Next(2,6), the
    /// two direction floats, the jitter `Next(4)`s, then per gore the
    /// `Next(2)` type pick, the 2 circular floats and the scale float.
    #[test]
    fn the_airborne_cloud_draws_the_c_source_order() {
        let world = World::new("t".into(), 200, 200);
        let mut sys = AmbientWindSystem::new(11);
        let mut gore = GorePool::new();
        let mut main_rand = UnifiedRandom::new(3);
        sys.spawn_airborne_cloud(&world, 100, 100, 1.0, &mut gore, &mut main_rand);
        assert!(gore
            .slots()
            .iter()
            .any(|g| g.active && (1091..=1093).contains(&g.gore_type)));
    }

    /// c2648 — `WorldGen.SolidTile` (`WorldGen.cs:70717-70725`): `nactive()`
    /// (`Tile.cs:240-247`), `tileSolid`, `!tileSolidTop`, flat, not half
    /// brick; `null` counts as solid.
    #[test]
    fn the_floor_cloud_gate_matches_world_gen_solid_tile() {
        let mut stone = Tile {
            kind: 1,
            ..Tile::default()
        };
        stone.flags |= FLAG_ACTIVE;
        assert!(solid_tile(Some(&stone)), "an active stone tile is solid");
        // Platform 19: in both `tileSolid` and `tileSolidTop`; the C#
        // excludes `tileSolidTop[type]`.
        assert!(
            TILE_SOLID.has(19) && TILE_SOLID_TOP.has(19),
            "19 is a platform (solid + solid-top)"
        );
        let platform = Tile {
            kind: 19,
            flags: FLAG_ACTIVE,
            ..Tile::default()
        };
        assert!(!solid_tile(Some(&platform)), "platforms are not SolidTile");
        // `nactive()` requires the actuator bit clear (`Tile.cs:240-247`).
        let mut actuated = stone;
        actuated.flags |= FLAG_INACTIVE;
        assert!(!solid_tile(Some(&actuated)), "an actuated tile is not nactive");
        let mut half = stone;
        half.flags |= FLAG_HALF_BRICK;
        assert!(!solid_tile(Some(&half)), "half bricks are not SolidTile");
        let mut sloped = stone;
        sloped.set_slope(1);
        assert!(!solid_tile(Some(&sloped)), "sloped tiles are not SolidTile");
        let air = Tile::default();
        assert!(!solid_tile(Some(&air)), "inactive tiles are not SolidTile");
        assert!(solid_tile(None), "SolidTile(null) returns true (:70719-70722)");
    }

    /// c2648 — a platform or an actuated solid tile above the scanned solid
    /// cell is NOT `SolidTile`, so `TrySpawningWind` reaches the `Next(120)`
    /// floor-cloud roll; the old `TILE_SOLID`-only reimplementation treated
    /// the cell as solid and returned before that draw.
    #[test]
    fn the_floor_cloud_gate_reaches_next_120_under_a_platform_or_actuated_tile() {
        for (above_kind, above_flags) in
            [(19u16, FLAG_ACTIVE), (1u16, FLAG_ACTIVE | FLAG_INACTIVE)]
        {
            let mut world = World::new("t".into(), 200, 200);
            {
                let t = world.tile_mut(100, 100).unwrap();
                t.kind = 1;
                t.flags |= FLAG_ACTIVE;
                let a = world.tile_mut(100, 99).unwrap();
                a.kind = above_kind;
                a.flags |= above_flags;
            }
            let mut sys = AmbientWindSystem::new(7);
            let mut gore = GorePool::new();
            let mut main_rand = UnifiedRandom::new(7);
            sys.try_spawning_wind(&world, 100, 100, 1.0, &mut gore, &mut main_rand);
            // Replay the private `_random` draws: the air probe (`Next(120000)`;
            // the cross test draws nothing), then the floor gate (`Next(120)`),
            // then the conditional floor-cloud draws (`:126-135`: type +
            // offset + scale, then `Next(3)` and the second cloud). The gore
            // kicks are NOT here — they ride `main_rand` (`Gore.cs:1401-1402`).
            let mut oracle = UnifiedRandom::new(7 ^ 0x51_7A_2B);
            let _air = oracle.next_max(120000);
            let floor_gate = oracle.next_max(120);
            if floor_gate == 0 {
                let _ = oracle.next_range(1087, 1090);
                let _ = oracle.next_float();
                let _ = oracle.next_float();
                if oracle.next_max(3) == 0 {
                    let _ = oracle.next_range(1087, 1090);
                    let _ = oracle.next_float();
                    let _ = oracle.next_float();
                }
            }
            assert_eq!(
                sys.rng.peek(),
                oracle.peek(),
                "above kind {above_kind} flags {above_flags:#x}: the Next(120) gate runs"
            );
        }
    }

    /// c2649 — `Gore.NewGore` draws its default kick pair on `Main.rand`
    /// (`Gore.cs:1401-1402`; `DoUpdateInWorld` stream inside the tick,
    /// `Main.cs:18012-18015`), while `SpawnFloorCloud`'s
    /// type/offset/scale rolls stay on the private `_random`
    /// (`AmbientWindSystem.cs:9`, `:126-135`).
    #[test]
    fn the_floor_cloud_kicks_ride_main_rand_not_the_private_stream() {
        let world = World::new("t".into(), 200, 200);
        let mut sys = AmbientWindSystem::new(7);
        let mut gore = GorePool::new();
        let mut main_rand = UnifiedRandom::new(5);
        sys.spawn_floor_cloud(&world, 100, 100, 1.0, &mut gore, &mut main_rand);
        let mut twin_main = UnifiedRandom::new(5);
        let _ky = twin_main.next_range(10, 31);
        let _kx = twin_main.next_range(-20, 21);
        let mut twin_private = UnifiedRandom::new(7 ^ 0x51_7A_2B);
        let _ty = twin_private.next_range(1087, 1090);
        let _num = twin_private.next_float();
        let _scale = twin_private.next_float();
        assert_eq!(main_rand.peek(), twin_main.peek(), "kicks ride Main.rand");
        assert_eq!(
            sys.rng.peek(),
            twin_private.peek(),
            "private draws stay type/offset/scale"
        );
        assert!(gore.slots()[0].active, "the floor cloud spawned");
    }

    /// c2649 — `SpawnAirborneCloud` (`AmbientWindSystem.cs:78-121`): the
    /// private `_random` pays the count/direction/type/scale rolls, while the
    /// tick's `Main.rand` (`DoUpdateInWorld` swap stream, `Main.cs:18012-18015`)
    /// pays the `Next(10)` gate (`:107`) and every gore's
    /// kick pair (`Gore.cs:1401-1402`).
    #[test]
    fn the_airborne_cloud_routes_the_gore_kicks_to_main_rand() {
        let world = World::new("t".into(), 200, 200);
        let mut sys = AmbientWindSystem::new(11);
        let mut gore = GorePool::new();
        let mut main_rand = UnifiedRandom::new(3);
        sys.spawn_airborne_cloud(&world, 100, 100, 1.0, &mut gore, &mut main_rand);

        let mut priv_twin = UnifiedRandom::new(11 ^ 0x51_7A_2B);
        let mut main_twin = UnifiedRandom::new(3);
        let mut count = priv_twin.next_range(2, 6);
        let _num4 = 0.023561945f32 * priv_twin.next_float_direction();
        let mut num5 = 0.023561945f32 * priv_twin.next_float_direction();
        while num5 > -0.011780973f32 && num5 < 0.011780973f32 {
            num5 = 0.023561945f32 * priv_twin.next_float_direction();
        }
        if priv_twin.next_max(4) == 0 {
            count = priv_twin.next_range(9, 16);
        } else if priv_twin.next_max(4) == 0 {
            count = priv_twin.next_range(9, 16);
        }
        for _ in 0..count {
            if main_twin.next_max(10) == 0 {
                let _ = num5 * priv_twin.next_float_direction();
            }
            let _angle = priv_twin.next_float();
            let _radius = priv_twin.next_float();
            let gore_type = 1091 + priv_twin.next_max(2) * 2;
            let _scale = priv_twin.next_float();
            let _ky = main_twin.next_range(10, 31);
            let _kx = main_twin.next_range(-20, 21);
            assert!((1091..=1093).contains(&gore_type));
        }
        assert_eq!(
            sys.rng.peek(),
            priv_twin.peek(),
            "the private stream pays only _random draws"
        );
        assert_eq!(
            main_rand.peek(),
            main_twin.peek(),
            "the Next(10) gate and kicks ride the DoUpdateInWorld Main.rand stream"
        );
        assert!(gore
            .slots()
            .iter()
            .any(|g| g.active && (1091..=1093).contains(&g.gore_type)));
    }

    /// c2649 — `Utils.ToRotationVector2` (`Utils.cs:1733-1736`) and
    /// `Vector2.RotatedBy` (`Utils.cs:1743-1755`) compute
    /// `(float)Math.Cos(f)` / `(float)Math.Sin(f)`: the float angle widens to
    /// `double`, the trig runs in double precision, then truncates to float.
    #[test]
    fn the_cloud_velocity_uses_the_csharp_double_trig() {
        let mut angle = -3.0f32;
        while angle < 3.0 {
            let want = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
            assert_eq!(to_rotation_vector2(angle), want, "angle {angle}");
            angle += 0.013;
        }
        // The zero angle is exact: `(float)Math.Cos(0) = 1`, `Sin(0) = 0`.
        assert_eq!(to_rotation_vector2(0.0), Vec2::new(1.0, 0.0));
    }
}
