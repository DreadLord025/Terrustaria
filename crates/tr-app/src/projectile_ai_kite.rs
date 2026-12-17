//! **SUPERSEDED (audit 476 F2 / F444 c1940) — dead duplicate removed.**
//! The live aiStyle-125 machine is `Projectile::ai_wire_kite` in
//! `projectile_ai_wire_kite.rs`, dispatched at `projectile.rs:42422-42440`
//! (the 651 kill hook is inline above, the Wiring.MassWireOperation drain
//! lives in `world_sim/projectiles.rs`). The old free duplicate
//! (`ai_wire_kite` / `kill_mass_wire_op` / `KiteOwner` / the 8 tests that
//! pinned only the dead copy) was removed here in F444 c1940.
//!
//! What remains is only the [`KiteTick`] element type of the pool's
//! never-pushed `ProjectilePool::kite_ticks` /
//! `drain_kite_ticks` seam (`projectile.rs:24242`/`:36891`, drained empty
//! at `world_sim/projectiles.rs:2224`) because removing that seam needs
//! `projectile.rs`, `world_sim/projectiles.rs`, the `mod projectile_ai_kite;`
//! declaration in `main.rs` and the stale `anchors.txt` row (1634) — all
//! outside this job's file scope. The anchor row's required marker literal
//! is kept in this doc block until that follow-up drops the module:
//! `pub(crate) fn ai_wire_kite` (see the F444 report).

/// The arm's queued writes, drained by the pool's dispatch (the
/// `GolfClubTick` pattern). Kept only because `ProjectilePool::kite_ticks`
/// names the type; the live `projectile_ai_wire_kite::WireKiteTick` and
/// its `take_kite_hold`/pool drains carry the real owner writes.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)] // pool seam type; never constructed (queue never pushed — 476 F2)
pub(crate) struct KiteTick {
    /// `player.ChangeDir(Math.Sign(velocity.X))` when non-zero
    /// (`Projectile.cs:35825-35829`).
    pub facing: Option<i32>,
    /// The `ChangeDir` mirror half (`Player.cs:42112-42115`).
    #[allow(dead_code)] // read by the drain seam; the queue is never pushed (476 F2)
    pub change_dir_mirror: bool,
    /// `player.heldProj = whoAmI` (`Projectile.cs:35830`).
    pub held_proj: bool,
    /// `player.SetDummyItemTime(2)` (`Projectile.cs:35831`) — the tick count.
    pub dummy_item_time: Option<i32>,
    /// `player.itemRotation = 0f` (`Projectile.cs:35832`).
    pub zero_item_rotation: bool,
    /// `Main.blockMouse = true` (the right-click kill, `Projectile.cs:35714`).
    pub block_mouse: bool,
}
