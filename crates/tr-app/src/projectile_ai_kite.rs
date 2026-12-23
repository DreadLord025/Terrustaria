//! **SUPERSEDED (audit 476 F2 / F444 c1940) — dead duplicate removed.**
//! The live aiStyle-125 machine is `Projectile::ai_wire_kite` in
//! `projectile_ai_wire_kite.rs`, dispatched from `projectile.rs`'s update loop
//! (the 651 kill hook is inline above, the Wiring.MassWireOperation drain
//! lives in `world_sim/projectiles.rs`). The old free duplicate
//! (`ai_wire_kite` / `kill_mass_wire_op` / `KiteOwner` / the 8 tests that
//! pinned only the dead copy) was removed here in F444 c1940.
//!
//! What remains is only an anchor-marker file: audit 4 p02756 removed the
//! never-pushed `ProjectilePool::kite_ticks` / `drain_kite_ticks` seam
//! (`projectile.rs`), the empty drain loop (`world_sim/projectiles.rs`) and
//! the `mod projectile_ai_kite;` declaration in `main.rs`; the dead `KiteTick`
//! struct was dropped with them. The live machine is
//! `projectile_ai_wire_kite.rs` (`Projectile::ai_wire_kite`), whose C# source
//! is the aiStyle-125 block `Projectile.cs:36291-36427` (`Main.blockMouse`
//! :36308, `ChangeDir` :36419-36423 / `Player.cs:42491`, `heldProj` :36424,
//! `SetDummyItemTime(2)` :36425, `itemRotation = 0f` :36426).
//!
//! This file is kept only because `anchors.txt` row 1634 still requires its
//! marker literal in this doc block: `pub(crate) fn ai_wire_kite` (see the
//! F444 report).
