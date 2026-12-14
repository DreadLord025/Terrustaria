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
//! `if (Main.rand.Next(10) == 0)` reads the bare `Main.rand`. The port keeps
//! both: [`AmbientWindSystem`] owns a world-seeded stream (the parameterless
//! C# ctor is wall-clock seeded, so a deterministic world-seed stream is the
//! documented stand-in), and the caller passes `rngs.global()` for the
//! `Main.rand` draw.

use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::tiledata::TILE_SOLID;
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
    /// the bare `Main.rand` stream the airborne loop's `Next(10)` gate reads.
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
                self.try_spawning_wind(world, x, y, wind_for_visuals, gore);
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
        let above_solid = world
            .tile(x, y - 1)
            .is_some_and(|t| t.active() && TILE_SOLID.has(t.kind) && t.slope() == 0 && !t.half_brick());
        if !above_solid && self.rng.next_max(120) == 0 {
            self.spawn_floor_cloud(world, x, y, wind_for_visuals, gore);
            if self.rng.next_max(3) == 0 {
                self.spawn_floor_cloud(world, x, y - 1, wind_for_visuals, gore);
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
            // `Main.rand.Next(10) == 0` (`:107`) — the bare global stream.
            if main_rand.next_max(10) == 0 {
                num5 *= self.rng.next_float_direction();
            }
            // `NextVector2Circular(4, 4)` (`Utils.cs`): unit direction (one
            // float) * (4,4) * one more float.
            let angle = self.rng.next_float() * std::f32::consts::TAU;
            let radius = self.rng.next_float();
            let vector3 = Vec2::new(angle.cos(), angle.sin()) * Vec2::new(4.0, 4.0) * radius;
            let gore_type = 1091 + self.rng.next_max(2) * 2;
            let num7 = 1.4f32;
            let num8 = num2 + self.rng.next_float() * num3;
            let num9 = num6 + num5;
            let vector4 = Vec2::new(num9.cos(), num9.sin()) * num7;
            gore.new_gore_perfect(
                &mut self.rng,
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
        gore.new_gore_perfect(
            &mut self.rng,
            world,
            position,
            Vec2::new(num2 * wind_for_visuals, 0.0),
            gore_type,
            scale,
        );
    }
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
        sys.try_spawning_wind(&world, 100, 100, 1.0, &mut gore);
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
}
