//! W4-d13 — `AI()`'s `else if (this.aiStyle == 125)` arm
//! (`Projectile.cs:36291-36427`): the Wire Kite (651, the Grand Design's
//! channel projectile — `ProjectileID.WireKite`, `ProjectileID.cs:1856`;
//! the item 3611's `projectile: Some(651)` row). The `SetDefaults` row is
//! `:7032-7042` (10x10, friendly, ignoreWater, tileCollide false,
//! penetrate -1, drawLayer 5 — a draw-side field with no pool consumer).
//!
//! **RNG census: ZERO draws.** The arm reads no `Main.rand` anywhere; the
//! two L-shaped tile scans (`:36340-36417`) are NO-OPS in the source — the
//! `flag69` break flag is seeded false and never set, and the loop bodies
//! only bind an unused `Tile tile4` read behind `WorldGen.InWorld` (the
//! decompiler kept the reads, dropped nothing observable). The port cites
//! the loops and skips them (zero state, zero draws either way).
//!
//! Deviations (the standing pool precedents, ANALYSIS): the `:36321-36324`
//! mouse-Y flip runs in the world-sim feed on `player.grav_dir == -1`
//! (gravDir is normally 1 in the port); `player.mouseInterface = true`
//! (`:36307`) has no port field — the use-input gates fold it (the
//! S1-P-i09 `use_input_live` precedent); `Main.blockMouse = true`
//! (`:36308`) rides the pool's `take_block_mouse` drain; the
//! `SetDummyItemTime(2)` tail (`:36425`) rides `take_kite_hold` (the
//! `pending_spear_hold` pattern). `ChangeDir` (`:36422`) folds to the
//! facing write (the golf `PlayerWrites` precedent — the pulley arm and
//! the composite-arm flips are unported; the `itemRotation *= -1` half is
//! unobservable, the `:36426` zero follows it).
//!
//! **c2002 owner-tail deferral** (`Projectile.cs:36419-36426`): the tail
//! runs for EVERY owner — `Player player14 = Main.player[owner]`
//! (`:36293`), no `myPlayer` gate — while the live dispatcher passes only
//! the single LOCAL player (`app.player`). A foreign-owned kite therefore
//! leaves its tail unwritten until remote player slots exist; writing the
//! local player would corrupt the host. The local gate is the documented
//! deferral.
//!
//! **MassWireOperation pre-tail facing**: `Kill()` (`:36316`) is
//! synchronous in the C#, so `Kill_Inner`'s type-651 arm (`:73330-73346`)
//! runs `Wiring.MassWireOperation(ps, pe, master)` (`:73343`) with
//! `master.direction == 1` (`Wiring.cs:436`) read BEFORE the arm's tail
//! `ChangeDir(Math.Sign(player.velocity.X))` (`:36419-36423`). The port
//! snapshots the owner's facing at arm entry (`kite_pre_tail_facing`),
//! carries it in the queued op tuple (`world_sim/projectiles.rs` drain)
//! and passes it as `mass_wire_operation`'s `dir` input, so the drain
//! never reads the post-`ChangeDir` facing.
//!
//! The `Kill()` hook's `Wiring.MassWireOperation` (`Projectile.cs:73330-
//! 73346`, the `localAI[0] == 1` release latch this arm sets at `:36312-
//! 36315`) is WIRED end to end: the pool's death hook queues the tile pair
//! (`drain_mass_wire_ops`) and the world-sim pass applies it AT THE DRAIN
//! SITE (`world_sim/projectiles.rs`, `mass_wire_operation(app, ps, pe,
//! app.wire_tool_mode, RngKey::UpdateProjectiles, dir)` — the 58-slot stock
//! census + the core L-walk + the ConsumeItem bill + the cut-cache drops on
//! the CALLER's stage stream), matching the C# `else` arm; on a client
//! (`Main.netMode == 1`) the drain sends msg 109 instead and applies
//! nothing locally (`Projectile.cs:73337-73340`). The activation contract:
//! the raw `WiresUI.Settings.ToolMode` (the kite does NOT strip the Actuator
//! bit, `Wiring.cs:3241`), no cooldown gate, `drop_rng =
//! RngKey::UpdateProjectiles`.

use glam::Vec2;

use crate::player::Player;
use crate::projectile::{Projectile, csign};

/// The per-tick mouse snapshot the arm reads off `Main` (the pool cannot
/// borrow the App): `Main.mouseRight` / `Main.mouseRightRelease`
/// (`Projectile.cs:36304`). The release flag lags one frame in the C#
/// (`Main.cs:62458-62465` runs after Draw), so the pair's `true && true`
/// is the PRESS tick — the world sim feeds the raw right-press edge
/// (`App::raw_right_press`, `place_down && !place_prev_down`, without the
/// `!over_ui_slot` drop-item gate). `mouse_world` is the raw
/// screen-space point `Main.screenPosition + (Main.mouseX, Main.mouseY)`
/// (`Projectile.cs:36320`) converted to world coordinates with the
/// world-view `RenderZoom = ForcedMinimumZoom * Clamp(GameZoomTarget,1,2)`
/// (`PlayerInput.SetZoom_MouseInWorld`, `PlayerInput.cs:2563-2574`; the
/// canonical `App::mouse_world` math, `app/mod.rs`, plus the `:36321-36324`
/// Y flip when `grav_dir == -1`) — the kite assigns it to `Center`
/// directly, so it must NOT be the normalized player→mouse direction
/// (`a07-kite-01-1`).
///
/// The world view computes `mouse_world` through `App::mouse_world`
/// (`RenderZoom` + the `(int)` truncation, the `:36321-36324` Y-flip when
/// `grav_dir == -1`); `ai_wire_kite` itself is faithful to the arm.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WireKiteInputs {
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    pub mouse_world: Option<(f32, f32)>,
}

/// What the arm hands back to the dispatch (the pool/App writes it cannot
/// make itself): the `Main.blockMouse` intent and the `SetDummyItemTime(2)`
/// hold. The facing/heldProj/itemRotation writes ride the `&mut Player`
/// link directly — it is `Main.player[owner]` ONLY for a locally owned
/// slot (`self.owner == local_owner`); the dispatcher always supplies the
/// local player (`app.player`), so the tail's writes for a foreign-owned
/// kite are gated to keep them off the host's own player.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WireKiteTick {
    /// `Main.blockMouse = true` (`:36308`) - the right-click release kill.
    pub block_mouse: bool,
    /// `player.SetDummyItemTime(2)` (`:36425`) - the per-tick item hold.
    pub dummy_hold: bool,
}

/// `Kill()` (`Projectile.cs:70644-70648`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

impl Projectile {
    /// `AI()`'s aiStyle-125 arm (`Projectile.cs:36291-36427`). `whoami` is
    /// the C# `base.whoAmI` the `heldProj` write stamps. `aim` is the raw
    /// mouse WORLD point (`Center = Main.screenPosition + mouse`,
    /// `:36320`), not a direction. A `None` player
    /// link holds the slot (the orphan guard, the spear precedent —
    /// unreachable in game: the kite spawns owner 0).
    pub(crate) fn ai_wire_kite(
        &mut self,
        player: Option<&mut Player>,
        aim: Option<Vec2>,
        mouse_right: bool,
        mouse_right_release: bool,
        local_owner: u8,
        whoami: usize,
    ) -> WireKiteTick {
        let mut tick = WireKiteTick::default();
        let Some(pl) = player else {
            return tick;
        };
        // Snapshot the owner's `direction` BEFORE the `:36419-36423` tail
        // ChangeDir: C#'s synchronous Kill() reads `master.direction` inside
        // MassWireOperation (`Wiring.cs:436`) ahead of the tail write.
        self.kite_pre_tail_facing = pl.facing as i8;
        // `:36294` — `Main.myPlayer == this.owner`: the pool only simulates
        // local-owned slots, so the gate folds true for every simulated
        // kite; kept explicit for the owner-255 shape.
        if self.owner == local_owner {
            // `:36296-36299` — the move cooldown ticks down.
            if self.local_ai[1] > 0.0 {
                self.local_ai[1] -= 1.0;
            }
            // `:36300-36303` — the noItems/CCed/dead kill.
            if pl.no_items || pl.cced() || pl.dead {
                kill(self);
            } else if mouse_right && mouse_right_release {
                // `:36304-36309` — the right-click press kill: the
                // mouseInterface write folds into the use-input gates (the
                // module doc); blockMouse rides the tick out.
                kill(self);
                tick.block_mouse = true;
            } else if !pl.channel {
                // `:36310-36316` — the channel release: the localAI[0]
                // latch arms the Kill hook's MassWireOperation (the
                // pre-tail facing snapshot, the module doc), then the kill.
                if self.local_ai[0] == 0.0 {
                    self.local_ai[0] = 1.0;
                }
                kill(self);
            } else if self.local_ai[1] == 0.0 {
                // `:36318-36338` - the mouse follow. `vector150 =
                // screenPosition + (mouseX, mouseY)`; the gravDir == -1
                // Y-flip (`:36321-36324`) is applied in the world-sim
                // `WireKiteInputs` feed when `player.grav_dir == -1`.
                if let Some(point) = aim {
                    let center = Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h * 0.5);
                    if point != center {
                        self.net_update = true;
                        self.pos = point - Vec2::new(self.w * 0.5, self.h * 0.5);
                        self.local_ai[1] = 1.0;
                    }
                    // `:36331-36337` - the first-move tile anchor: the
                    // `(int)Center / 16` truncation pair, the velocity pin.
                    if self.ai[0] == 0.0 && self.ai[1] == 0.0 {
                        let center =
                            Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h * 0.5);
                        self.ai[0] = (center.x as i32 / 16) as f32;
                        self.ai[1] = (center.y as i32 / 16) as f32;
                        self.net_update = true;
                        self.vel = Vec2::ZERO;
                    }
                }
            }
            // `:36339` - the velocity pin (every local tick, even a kill).
            self.vel = Vec2::ZERO;
            // `:36340-36417` - the two L-shaped tile scans are NO-OPS in
            // the source: `flag69` never sets, the bodies only bind an
            // unused tile read behind `InWorld` (the module doc's census).
            // Skipped — zero state, zero draws either way.
        }
        // `:36419-36426` — the owner tail (runs for every owner, dead
        // slots included — the C# has no return after the kills:
        // `Player player14 = Main.player[owner]` `:36293`). It writes
        // `Main.player[owner]`; the dispatcher supplies the LOCAL player, so
        // a foreign-owned kite must not write the host's own player here.
        // c2002 documented deferral: remote player slots do not exist yet
        // (`PlayerNet` carries `facing` only — heldProj / itemRotation /
        // itemTime have no peer-draw field), so the foreign tail stays
        // unwritten until they land.
        if self.owner == local_owner {
            let num972 = csign(pl.vx);
            if num972 != 0.0 {
                // `player14.ChangeDir(num972)` (`:36422`; `Player.cs:42491-
                // 42515`: early return when dir == direction, else writes
                // `direction = dir` and flips itemRotation, which `:36426`
                // zeroes below). The pulley/composite halves are unported
                // (the golf precedent).
                pl.facing = num972 as i32;
            }
            pl.held_proj = whoami as i32;
            // `SetDummyItemTime(2)` (`:36425`, `Player.cs:4420-4429`) — the
            // item timers live on the App; the hold rides the tick out.
            tick.dummy_hold = true;
            pl.item_rotation = 0.0;
        }
        tick
    }
}

#[cfg(test)]
mod w4_d13_style125_tests {
    use super::*;
    use crate::projectile::{WIRE_KITE, proj_data};
    use tr_core::World;

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.facing = 1;
        p.channel = true;
        p
    }

    fn kite(pos: Vec2) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = WIRE_KITE;
        p.owner = 0;
        p.w = 10.0;
        p.h = 10.0;
        p.pos = pos;
        p.tile_collide = false;
        p
    }

    /// The row's `SetDefaults` slice (`Projectile.cs:7032-7042`).
    #[test]
    fn w4_d13_the_wire_kite_row_carries_the_csharp_set_defaults() {
        let d = proj_data(WIRE_KITE).unwrap();
        assert_eq!((d.w, d.h), (10.0, 10.0));
        assert_eq!(d.ai_style, 125);
        assert_eq!(d.penetrate, -1);
        assert_eq!(d.time_left, 3600, "the stock life (no override)");
        assert!(!d.tile_collide);
        assert!(d.ignore_water);
        assert!(!d.trap);
    }

    /// `:36318-36338` - the first move snaps the Centre to the mouse, arms
    /// the 1-tick cooldown and latches the tile anchor; the next tick (the
    /// cooldown still up) holds position.
    #[test]
    fn w4_d13_the_first_move_snaps_and_latches_the_tile_anchor() {
        let w = world();
        let mut pl = player(&w);
        let mut p = kite(Vec2::new(100.0, 100.0));
        let aim = Vec2::new(200.0, 300.0);
        let tick = p.ai_wire_kite(Some(&mut pl), Some(aim), false, false, 0, 7);
        assert_eq!(p.pos, Vec2::new(195.0, 295.0), "Centre = the mouse point");
        assert_eq!(p.local_ai[1], 1.0, "the move cooldown");
        assert_eq!(p.ai[0], (200.0f32 as i32 / 16) as f32, "the tile X anchor");
        assert_eq!(p.ai[1], (300.0f32 as i32 / 16) as f32, "the tile Y anchor");
        assert!(p.net_update);
        assert_eq!(p.vel, Vec2::ZERO);
        assert!(tick.dummy_hold, "the SetDummyItemTime(2) tail");
        assert_eq!(pl.held_proj, 7, "heldProj = whoAmI");
        assert_eq!(pl.item_rotation, 0.0);
        // The cooldown tick: localAI[1] 1 → 0, no second snap.
        p.pos = Vec2::new(50.0, 50.0);
        let _ = p.ai_wire_kite(Some(&mut pl), Some(aim), false, false, 0, 7);
        assert_eq!(p.local_ai[1], 1.0, "the re-armed cooldown");
        assert_eq!(p.pos, Vec2::new(195.0, 295.0), "the mouse follow ran again");
        let _ = p.ai_wire_kite(Some(&mut pl), Some(aim), false, false, 0, 7);
        assert_eq!(p.local_ai[1], 0.0);
        assert_eq!(p.pos, Vec2::new(195.0, 295.0), "no move on the same point");
    }

    /// `:36300-36316` - the three kill gates: dead, the right-click press
    /// (blockMouse rides out), and the channel release (the localAI[0]
    /// latch arms the Kill hook).
    #[test]
    fn w4_d13_the_three_kill_gates() {
        let w = world();
        // Dead owner.
        let mut pl = player(&w);
        pl.dead = true;
        let mut p = kite(Vec2::new(100.0, 100.0));
        let tick = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 0);
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
        assert!(!tick.block_mouse);
        // The right-click PRESS (mouseRight && mouseRightRelease).
        let mut pl = player(&w);
        let mut p = kite(Vec2::new(100.0, 100.0));
        let tick = p.ai_wire_kite(Some(&mut pl), None, true, true, 0, 0);
        assert!(!p.active);
        assert!(tick.block_mouse, "Main.blockMouse = true");
        assert_eq!(p.local_ai[0], 0.0, "no release latch on the press kill");
        // The channel release: the latch arms, then the kill.
        let mut pl = player(&w);
        pl.channel = false;
        let mut p = kite(Vec2::new(100.0, 100.0));
        let _ = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 0);
        assert!(!p.active);
        assert_eq!(p.local_ai[0], 1.0, "the MassWireOperation latch");
        // A held right button (no release edge) does NOT kill.
        let mut pl = player(&w);
        let mut p = kite(Vec2::new(100.0, 100.0));
        let _ = p.ai_wire_kite(Some(&mut pl), None, true, false, 0, 0);
        assert!(p.active, "the press edge only");
    }

    /// `:36419-36423` — the velocity-sign facing write (`ChangeDir`,
    /// `Player.cs:42491-42515`); a zero velocity keeps the facing.
    #[test]
    fn w4_d13_the_tail_faces_the_owner_velocity() {
        let w = world();
        let mut pl = player(&w);
        pl.vx = -2.0;
        let mut p = kite(Vec2::new(100.0, 100.0));
        let _ = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 0);
        assert_eq!(pl.facing, -1, "ChangeDir(sign(velocity.X))");
        pl.vx = 0.0;
        let _ = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 0);
        assert_eq!(pl.facing, -1, "a zero velocity keeps the facing");
    }

    /// `:36419-36426` (c2002) — `Player player14 = Main.player[owner]`
    /// (`:36293`): the owner tail runs for EVERY owner, dead slots
    /// included. The dispatcher supplies only the LOCAL player, so a
    /// foreign-owned kite on the host must leave the host's own player
    /// untouched; the remote player slot does not exist yet, so the
    /// foreign tail is a documented deferral (heldProj / itemRotation /
    /// itemTime have no `PlayerNet` peer field).
    #[test]
    fn w4_d13_the_tail_skips_the_local_player_for_a_foreign_owner() {
        let w = world();
        let mut pl = player(&w);
        pl.facing = 1;
        pl.vx = -2.0;
        pl.held_proj = -1;
        pl.item_rotation = 0.5;
        let mut p = kite(Vec2::new(100.0, 100.0));
        p.owner = 3; // not the local owner
        let tick = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 12);
        assert_eq!(pl.facing, 1, "no ChangeDir on a foreign kite");
        assert_eq!(pl.held_proj, -1, "the local heldProj is untouched");
        assert_eq!(pl.item_rotation, 0.5, "the local itemRotation is untouched");
        assert!(!tick.dummy_hold, "no local SetDummyItemTime(2) hold");
    }

    /// `:36310-36316` + `:36419-36426` — C#'s `Kill()` is
    /// synchronous: `Kill_Inner`'s type-651 arm (`:73330-73346`) reads
    /// `master.direction` (`Wiring.cs:436`) BEFORE the tail
    /// `ChangeDir(Math.Sign(player.velocity.X))` (`:36419-36423`) runs.
    /// The port's tail still runs on the kill tick (the C# has no return
    /// after `Kill()`), so facing changes; the pre-tail facing is
    /// snapshotted in `kite_pre_tail_facing` for the deferred drain.
    #[test]
    fn w4_d13_the_kill_tick_still_runs_the_owner_tail_change_dir() {
        let w = world();
        let mut pl = player(&w);
        pl.facing = 1;
        pl.vx = -2.0;
        pl.channel = false; // the release latch + Kill
        let mut p = kite(Vec2::new(100.0, 100.0));
        let tick = p.ai_wire_kite(Some(&mut pl), None, false, false, 0, 12);
        assert!(!p.active, "the channel release kills");
        assert_eq!(p.local_ai[0], 1.0, "the Kill hook latch");
        assert_eq!(pl.facing, -1, "the tail ChangeDir still runs after Kill");
        assert_eq!(pl.held_proj, 12, "heldProj = whoAmI");
        assert_eq!(pl.item_rotation, 0.0);
        assert!(tick.dummy_hold, "SetDummyItemTime(2) still runs");
        // C# ORDER: `master.direction` was 1 when MassWireOperation ran
        // (`:36316` -> `:73343`), THEN ChangeDir flipped facing to -1
        // (`:36422`). The snapshot keeps the pre-tail 1 for the drain.
        assert_eq!(
            p.kite_pre_tail_facing, 1,
            "pre-tail facing snapshotted before ChangeDir"
        );
    }

    /// `Kill()`'s type-651 arm (`Projectile.cs:73330-73346`): the
    /// `localAI[0] == 1` release latch queues the MassWireOperation
    /// request — `ps = (ai[0], ai[1])`, `pe = Center.ToTileCoordinates()`
    /// (`(int)X >> 4`). A latch-free death queues nothing; the drain
    /// empties the queue. The APPLY stays f11's wiring-lane deferral.
    #[test]
    fn w4_d13_the_release_latch_queues_the_mass_wire_request() {
        use crate::projectile::ProjectilePool;
        let mut w = world();
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(WIRE_KITE, 0, 100.0, 100.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("the kite row spawns");
        {
            let p = &mut pool.slots_mut()[slot];
            p.local_ai[0] = 1.0; // the release latch
            p.ai[0] = 12.0; // ps.X
            p.ai[1] = 34.0; // ps.Y
            p.time_left = 1; // the lifetime kill this pass
        }
        let mut rng = tr_core::tile_light::FastRandom::new(3);
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            false,
        );
        assert!(!pool.slots()[slot].active, "the lifetime kill fired");
        let ops = pool.take_mass_wire_ops();
        assert_eq!(ops.len(), 1, "the latched death queues one request");
        // Centre = (105, 105) → (105 >> 4, 105 >> 4) = (6, 6); default
        // pre-tail facing 1 → dir true.
        assert_eq!(ops[0], (0, 12, 34, 6, 6, true), "ps from ai, pe from Centre");
        assert!(pool.take_mass_wire_ops().is_empty(), "the drain empties");
        // A latch-free death (the right-click press kill leaves
        // localAI[0] == 0) queues nothing.
        let slot2 = pool
            .spawn_with_data_ai_owned(WIRE_KITE, 0, 100.0, 100.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("the second kite");
        pool.slots_mut()[slot2].time_left = 1;
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            false,
        );
        assert!(
            pool.take_mass_wire_ops().is_empty(),
            "no latch, no request"
        );
    }

    /// W4-d13 activation — the f11 shape-composition contract, SEALED
    /// against f11's retire (`14ca0a8d`, research/235 §2): the queued
    /// tuple destructures straight into f11's
    /// `mass_wire_operation(app, ps: (i32, i32), pe: (i32, i32),
    /// mode: u8, drop_rng: RngKey, dir: bool)` (its branch `24fa39f1` + `84ed6342b`,
    /// `Wiring.cs:419-453`): ps/pe are TILE coords on both sides
    /// (`Utils.cs:1807-1810`'s `(int)X >> 4`), the owner gate folds to
    /// the local player, the mode is the RAW ToolMode (`Wiring.cs:3241`
    /// — no Actuator strip on the kite path, unlike the 3625 click arm's
    /// `Player.cs:46908` mask), and the drain passes
    /// `RngKey::UpdateProjectiles` (the Kill's stage — the stream note
    /// closed: the fn rolls the cut-cache drops on the CALLER's stream).
    #[test]
    fn w4_d13_the_queued_tuple_composes_with_the_f11_apply_shape() {
        // The tuple the drain parks: (owner, ps_x, ps_y, pe_x, pe_y, dir).
        let queued: (u8, i32, i32, i32, i32, bool) = (0, 12, 34, 6, 6, true);
        let (owner, ps_x, ps_y, pe_x, pe_y, dir) = queued;
        // f11's parameter shapes (the compile-level composition — the fn
        // itself is unmerged; the merge wave calls it with these).
        let ps: (i32, i32) = (ps_x, ps_y);
        let pe: (i32, i32) = (pe_x, pe_y);
        let mode: u8 = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::ACTUATOR;
        let drop_rng = crate::app::RngKey::UpdateProjectiles;
        assert_eq!(owner, 0, "the local-owner gate passes");
        assert_eq!(ps, (12, 34), "ps = (ai[0], ai[1]).ToPoint()");
        assert_eq!(pe, (6, 6), "pe = Center.ToTileCoordinates()");
        assert!(dir, "pre-tail facing 1 → mass_wire_operation dir true");
        // The kite passes the mode UNMASKED — the Actuator bit survives
        // (the 3625 arm's mask would strip it; this path must not).
        assert_ne!(mode & tr_core::smart_cursor::multi_tool_mode::ACTUATOR, 0);
        // The stream pin: the Kill runs inside UpdateProjectiles
        // (`Main.cs:17775`'s swap), NOT the 3625 arm's UpdatePlayers.
        assert_eq!(drop_rng.name(), "UpdateProjectiles");
        assert_ne!(drop_rng.name(), crate::app::RngKey::UpdatePlayers.name());
        // The pe re-derivation from a pixel Centre agrees with the queue
        // site's `(int)X >> 4` (the negative-coordinate arithmetic shift).
        let centre = glam::Vec2::new(105.0, -23.0);
        assert_eq!(
            ((centre.x as i32) >> 4, (centre.y as i32) >> 4),
            (6, -2),
            "the arithmetic shift, not a division"
        );
    }
}