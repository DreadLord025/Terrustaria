//! The gore pool's collision seam (`tr_core::gore::GoreCollision`,
//! `Gore.cs` `Update`).
//!
//! `tr-core` cannot depend on `tr-app`'s collision ports, so the pool takes
//! the probes as a trait the App injects — the same pattern the dust pool uses
//! for its wet probe (`tr-core::particles::DustPool::set_wet_probe`,
//! `particles.rs:197-202`). Each method is a thin forward to the port:
//!
//! * `tile_collision` → [`crate::collision::tile_collision`]
//!   (`Collision.TileCollision`, `Collision.cs:2299`), with the C# `Gore.cs`
//!   call sites' defaults `fallThrough = false`, `fall2 = false`.
//! * `wet_collision` → [`crate::player::wet_collision`]
//!   (`Collision.WetCollision`, `Collision.cs:1575`).
//! * `slope_collision` → [`crate::collision::slope_collision`]
//!   (`Collision.SlopeCollision`, `Collision.cs:1796`). The C# returns a
//!   `Vector4` (X/Y the new position, Z/W the new velocity); the Rust port
//!   returns the same pair as struct fields. `Collision.SlopeCollision`
//!   (`Collision.cs:1796`) declares `gravity` but never reads it in its body,
//!   so only `fall` is carried: the C# `Gore.cs` passes `0f` with `fall: true`
//!   at `:1110` and `1f` with the default `fall: false` at `:1244` — see the
//!   note below.
//! * `player_rect_probe` / `solid_collision` → the J8-2 gore death probes
//!   (`Gore.cs:805-817`, `:865-875`, the full `Main.player[]` scan): the
//!   active/non-dead player box snapshot (local player + `remote_players`) and
//!   [`crate::player::Player::solid_collision`] (`Collision.cs:2713-2746`).
//!
//! W4-d79 PITCH SEAL — the case-39 Drip SOUND seam
//! (`tr_core::gore::GoreSound`) rides the same injection: [`AppGoreSound`]
//! borrows the App's [`crate::audio::Audio`] for the walk and forwards
//! `play_drip` onto [`crate::audio::Audio::play_drip`] (the pool draws the
//! `Next(2)` style argument itself; the pitch closure rides the walk's
//! `UpdateGores` stream).

use glam::Vec2;
use tr_core::gore::{GoreCollision, GoreSound};
use tr_core::world::World;

/// W4-d79 PITCH SEAL — the App-side drip-sound seam: one `PlaySound(39)`
/// per drip collision (`Gore.cs:1026`/`:1038`), forwarded to the case-39
/// façade at the C# statement position (mid-walk).
pub(crate) struct AppGoreSound<'a>(pub &'a mut crate::audio::Audio);

impl GoreSound for AppGoreSound<'_> {
    fn play_drip(
        &mut self,
        x: i32,
        y: i32,
        style: i32,
        pitch_rng: &mut dyn FnMut(i32, i32) -> i32,
    ) {
        self.0.play_drip(x as f32, y as f32, style, pitch_rng);
    }
}

/// The App-side implementation handed to [`tr_core::gore::GorePool::update`].
pub(crate) struct AppGoreCollision {
    /// Every active, non-dead `Main.player[]` slot (the local player plus the
    /// `remote_players` peers), in slot order, as the box/velocity snapshot
    /// the C# `Gore.Update` probes read (`Gore.cs:805-817`, `:865-875`).
    /// Empty = no player (menu / no session): the player-rect probes then
    /// never hit.
    pub players: Vec<GorePlayerRect>,
}

/// `Main.player[i]`'s fields the gore probes read (`Gore.cs:807-813`,
/// `:867-870`): the top-left position, the live box and `velocity`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GorePlayerRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub vx: f32,
    pub vy: f32,
}

impl GoreCollision for AppGoreCollision {
    fn tile_collision(
        &self,
        world: &World,
        position: Vec2,
        velocity: Vec2,
        width: f32,
        height: f32,
    ) -> Vec2 {
        // `Gore.cs` calls `Collision.TileCollision(Position, Velocity, W, H)`
        // (`:1017`, `:1068`, `:1213`, `:1243`, `:1300`, `:1330`) — the C#
        // defaults are `fallThrough = false`, `fall2 = false`.
        let c = crate::collision::tile_collision(
            world,
            [position.x, position.y],
            [velocity.x, velocity.y],
            width,
            height,
            false,
            false,
        );
        Vec2::new(c.vel[0], c.vel[1])
    }

    fn wet_collision(&self, world: &World, position: Vec2, width: f32, height: f32) -> bool {
        // `Collision.WetCollision(this.position + this.velocity, 16, 14)`
        // (`Gore.cs:1030`).
        crate::player::wet_collision(world, position.x, position.y, width, height)
    }

    fn slope_collision(
        &self,
        world: &World,
        position: Vec2,
        velocity: Vec2,
        width: f32,
        height: f32,
        _gravity: f32,
        fall: bool,
    ) -> (Vec2, Vec2) {
        // `Collision.SlopeCollision(Position, Velocity, W, H, gravity, fall)`
        // (`Gore.cs:1110`, `:1244`). The C# reads only `fall` from the extra
        // pair: its `gravity` parameter is declared at `Collision.cs:1796` and
        // never used in the body, so the port's signature without it is exact.
        let s = crate::collision::slope_collision(
            world,
            [position.x, position.y],
            [velocity.x, velocity.y],
            width,
            height,
            fall,
        );
        (Vec2::new(s.pos[0], s.pos[1]), Vec2::new(s.vel[0], s.vel[1]))
    }

    fn player_rect_probe(&self, position: Vec2, width: i32, height: i32) -> Option<f32> {
        // `Gore.cs:805-817`/`:865-875`: the gore rectangle is
        // `Rectangle((int)position.X, (int)position.Y, (int)(Width*scale),
        // (int)(Height*scale))`; each player rectangle is
        // `(int)position.X, (int)position.Y, width, height`. XNA
        // `Rectangle.Intersects` is the strict `<` on both axes.
        // The C# loops `i < 255` and breaks on the first hit; `players` is
        // the active/non-dead snapshot in slot order, so the first hit wins.
        let gx = position.x as i32;
        let gy = position.y as i32;
        for p in &self.players {
            let px = p.x as i32;
            let py = p.y as i32;
            let pw = p.width as i32;
            let ph = p.height as i32;
            if gx < px + pw && px < gx + width && gy < py + ph && py < gy + height {
                // `num19 = Main.player[i].velocity.Length()` — XNA widens the
                // f32 squared sum to double for the sqrt, then truncates.
                return Some((((p.vx * p.vx + p.vy * p.vy) as f64).sqrt()) as f32);
            }
        }
        None
    }

    fn solid_collision(&self, world: &World, position: Vec2, width: i32, height: i32) -> bool {
        // `Collision.SolidCollision(this.position, (int)(Width*scale),
        // (int)(Height*scale))` (`Gore.cs:876`) — the 3-arg overload
        // (`Collision.cs:2713-2746`), i.e. solid blocks only (no platforms).
        crate::player::Player::solid_collision(world, position.x, position.y, width as f32, height as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seam forwards to the ports: an empty world never blocks, so every
    /// probe returns its input unchanged.
    #[test]
    fn the_seam_forwards_an_empty_world_untouched() {
        let world = World::new("test".into(), 64, 64);
        let seam = AppGoreCollision { players: Vec::new() };
        let pos = Vec2::new(100.0, 100.0);
        let vel = Vec2::new(1.5, -2.5);
        assert_eq!(seam.tile_collision(&world, pos, vel, 16.0, 14.0), vel);
        assert!(!seam.wet_collision(&world, pos, 16.0, 14.0));
        let (p, v) = seam.slope_collision(&world, pos, vel, 4.0, 4.0, 0.0, true);
        assert_eq!(p, pos);
        assert_eq!(v, vel);
    }

    /// J8-2 — the player probe is the C# `Rectangle.Intersects` strict `<`
    /// on both axes (`Gore.cs:804-810`) and returns `velocity.Length()`
    /// (`num19`). Touching edges never intersect.
    #[test]
    fn j8_2_the_player_probe_matches_xna_rectangle_intersects() {
        let seam = AppGoreCollision {
            players: vec![GorePlayerRect {
                x: 100.0,
                y: 100.0,
                width: 20.0,
                height: 42.0,
                vx: 3.0,
                vy: 4.0,
            }],
        };
        assert_eq!(
            seam.player_rect_probe(Vec2::new(110.0, 120.0), 16, 16),
            Some(5.0),
            "player velocity (3,4) → num19 = 5"
        );
        assert_eq!(
            seam.player_rect_probe(Vec2::new(120.0, 100.0), 16, 16),
            None,
            "right edge touches — XNA's strict `<` rejects"
        );
        assert_eq!(
            seam.player_rect_probe(Vec2::new(80.0, 142.0), 16, 16),
            None,
            "bottom edge touches"
        );
        assert_eq!(
            AppGoreCollision { players: Vec::new() }
                .player_rect_probe(Vec2::new(110.0, 120.0), 16, 16),
            None,
            "no player — no hit"
        );
    }

    /// J8-2 — the probe scans every active/non-dead player in slot order and
    /// breaks on the first intersecting box (`Gore.cs:805-817`): a remote peer
    /// standing on the gore kills it and feeds its `velocity.Length()`.
    #[test]
    fn j8_2_the_player_probe_scans_all_players_and_takes_the_first_hit() {
        let far = GorePlayerRect {
            x: 500.0,
            y: 500.0,
            width: 20.0,
            height: 42.0,
            vx: 100.0,
            vy: 0.0,
        };
        let peer = GorePlayerRect {
            x: 100.0,
            y: 100.0,
            width: 20.0,
            height: 42.0,
            vx: 6.0,
            vy: 8.0,
        };
        let seam = AppGoreCollision { players: vec![far, peer] };
        assert_eq!(
            seam.player_rect_probe(Vec2::new(110.0, 120.0), 16, 16),
            Some(10.0),
            "first intersecting player (the remote peer) supplies num19"
        );
        let seam = AppGoreCollision { players: vec![peer, far] };
        assert_eq!(
            seam.player_rect_probe(Vec2::new(510.0, 520.0), 16, 16),
            Some(100.0),
            "non-intersecting first box falls through to the next"
        );
    }

    /// J8-2 — the pages arm's solid kill forwards to
    /// `Collision.SolidCollision` (`Collision.cs:2713-2746`).
    #[test]
    fn j8_2_the_solid_probe_forwards_to_the_collision_port() {
        let mut world = World::new("seed".into(), 64, 64);
        let i = world.index(3, 3);
        world.tiles[i] = tr_core::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let seam = AppGoreCollision { players: Vec::new() };
        assert!(seam.solid_collision(&world, Vec2::new(48.0, 48.0), 16, 16));
        assert!(!seam.solid_collision(&world, Vec2::new(200.0, 200.0), 16, 16));
    }
}
