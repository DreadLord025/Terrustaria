//! W4-g78 DOC-SWEEP lane 4 — `Terraria.GameContent.SpelunkerProjectileHelper`
//! (`SpelunkerProjectileHelper.cs:6-67`), the Spelunker Glowstick (473) /
//! Spelunker Flare family's ore-spot dust helper. The 473 aiStyle-14 head
//! (`Projectile.cs:25069-25081`) keeps its 10-tick `localAI[0]` counter in
//! `projectile_ai_light_items.rs::glowstick_head` but documents the
//! `AddSpotToCheck` call as a skip ("no ore-highlight layer"); this module
//! ports the helper itself so the wiring lane has the real seam.
//!
//! **WIRED (W4-g78):** the pool owns one shared helper
//! (`ProjectilePool::spelunker_helper`, ≈ `Main.instance.SpelunkerProjectileHelper`
//! `Main.cs:2415`); `update_dust` calls `on_pre_update_all_projectiles` once
//! per pass, passes `Some(SpelunkerSpot)` to the aiStyle-14/33 arms and
//! drains the dust requests inline; the held-3002 caller
//! (`world_sim/editing.rs`'s ItemCheck port, `ProjectilePool::held_spelunker_tick`)
//! ticks `held_3002_tick` on the `UpdatePlayers` stream. Call sites:
//! * `Main.PreUpdateAllProjectiles` (`Main.cs:17815-17819`, called from
//!   `UpdateWorld_Projectiles` `:18281` BEFORE the 1000-slot walk) →
//!   [`SpelunkerProjectileHelper::on_pre_update_all_projectiles`] once per
//!   projectile-update pass (the 10-tick dedupe-clear cadence);
//! * the 473 head's counter wrap (`Projectile.cs:25069-25081`) AND the 1008
//!   Spelunker Flare's STUCK arm (`:27442-27449` — every stuck tick, NO
//!   counter) → [`SpelunkerProjectileHelper::add_spot_to_check`] with
//!   `base.Center`, gated on [`SpelunkerProjectileHelper::spot_in_range`] —
//!   the distance gate stays with the caller (the C# keeps it outside the
//!   helper);
//! * the HELD Spelunker Glowstick 3002 (`Player.cs:50748-50771`, the
//!   `spelunkerTimer` 10-tick counter inside `ItemCheck_EmitHeldItemLight`,
//!   NO distance gate, `!pulley`-gated) — the THIRD C# caller research/76
//!   missed; the counter+scan half is [`SpelunkerProjectileHelper::held_3002_tick`]
//!   (called from `world_sim/editing.rs`'s ItemCheck block).
//! The helper's `Main.rand` is the caller's stage stream (the `DropRng`
//! seam, the d60 particles convention): `UpdateProjectiles` for the two
//! projectile callers, `UpdatePlayers` for the held 3002. The dust spawns
//! are returned as [`SpelunkerDust`] records whose `Dust.NewDust` default
//! block (16×16 box, alpha 150, scale 0.3) was ALREADY rolled inline in
//! `check_spot`, right after each successful `Next(4)` (C#
//! `SpelunkerProjectileHelper.cs:54-61` runs `Dust.NewDustDirect` inside the
//! tile loop); the caller drains them into `app.dust` via
//! [`spawn_spelunker_dust`] (no further RNG) + the fadeIn 0.75 / velocity
//! ×0.1 / noLight post-arms.
//!
//! RNG census: ONE `Main.rand.Next(4)` per NEWLY-checked spelunkable tile
//! (`:54` — `_tilesChecked.Add(item) && Main.rand.Next(4) == 0`, the `&&`
//! short-circuits: a tile already in the set rolls NOTHING), and on a 0 the
//! SIX `NewDust` default-block draws follow immediately (`Next(12)` x2,
//! `Next(-20,21)` x2, `Next(3)`, `Next(-20,21)`) before the next tile's
//! gate. The dedupe sets
//! clear every 10th `OnPreUpdateAllProjectiles` call (`:19-24`), so a parked
//! glowstick re-rolls its whole window every 10 ticks.
//!
//! The `Main.IsTileSpelunkable(Tile)` overload (`Main.cs:22197-22200`) reads
//! `t.type/frameX/frameY` — the same predicate d9 landed canonically in
//! `projectile_ai_style90::is_tile_spelunkable` (the `TileSet` bitset) and
//! d56 in `tr_render::animated_tiles`; this module now re-exports d9's
//! `projectile_ai_style90::{TILE_SPELUNKER, is_tile_spelunkable}` (the
//! keep-one collapse, c2346, research/77 §4) and the census witness pins
//! every row against `Main.cs:9706-9753` + `:9937`.

use std::collections::HashSet;

use glam::Vec2;
use tr_core::World;

/// `Main.tileSpelunker[type]` (`Main.cs:9706-9753` + `:9937`): the 49 true
/// rows, plus `Main.IsTileSpelunkable(ushort, short, short)`
/// (`Main.cs:22202-22217`) — the bitset and the two 185/186 frame windows
/// (the grave-marker and statue treasure rows). **Keep-one (d9 canonical):**
/// the canonical copy is `projectile_ai_style90::{TILE_SPELUNKER,
/// is_tile_spelunkable}` (`TileSet::from_words`, the `SWAYS_IN_WIND_BASIC`
/// hand-transcription precedent); this module re-exports it (the c2346
/// collapse, research/77 §4) instead of carrying a fourth copy. The
/// remaining cross-file duplicates (`projectile_ai_pets124`'s inline `[u16]`
/// table and `tr_render::animated_tiles`'s copy) live outside this file.
pub use crate::projectile_ai_style90::{is_tile_spelunkable, TILE_SPELUNKER};

/// One `Dust.NewDustDirect` spawn the spot check emits
/// (`SpelunkerProjectileHelper.cs:58-61`): type 204, 16x16 at the tile's
/// top-left, alpha 150, scale 0.3, then `fadeIn = 0.75f`,
/// `velocity *= 0.1f`, `noLight = true`. `NewDustDirect` wraps `NewDust`
/// (`Dust.cs:65-73`) — the SAME spawn rolls; because the C# runs it INSIDE
/// the tile loop, right after each successful `Next(4)`, its default-block
/// draws are already consumed at `check_spot` time and the rolled result is
/// carried here (drain with [`spawn_spelunker_dust`], no further RNG).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpelunkerDust {
    /// The dust's final world position: `i * 16 + Next(12) + 4` and
    /// `j * 16 + Next(12) + 4` (`Dust.cs:160-169`, `:177-178`: a 16-size box
    /// clamps to 5+ and rolls `Next(16 - 4)`).
    pub x: f32,
    pub y: f32,
    /// `Dust.NewDust` type — always 204 here.
    pub dust_type: i32,
    /// `Alpha` — 150.
    pub alpha: i32,
    /// `Scale` — `(1 + Next(-20, 21) * 0.01) * 0.3` (`Dust.cs:197-198`).
    pub scale: f32,
    /// `velocity.X` from `NewDust`: `Next(-20, 21) * 0.1` (`Dust.cs:179`).
    pub velocity_x: f32,
    /// `velocity.Y` from `NewDust`: `Next(-20, 21) * 0.1` (`Dust.cs:180`).
    pub velocity_y: f32,
    /// `frame.X` — `10 * 204 - 2 * 1000 = 40` (`Dust.cs:181-193`).
    pub frame_x: i32,
    /// `frame.Y` — `10 * Next(3) + 2 * 30` (`Dust.cs:182-193`).
    pub frame_y: i32,
    /// `fadeIn = 0.75f` (NOT the vision-floor arms' 1f).
    pub fade_in: f32,
    /// `velocity *= 0.1f` (applied by [`spawn_spelunker_dust`]).
    pub velocity_scale: f32,
    /// `noLight = true`.
    pub no_light: bool,
}

/// `SpelunkerProjectileHelper` (`SpelunkerProjectileHelper.cs:6-67`): the
/// per-position / per-tile dedupe sets + the 10-tick clear cadence. The
/// `_clampBox` is rebuilt every pre-update pass from the world size.
#[derive(Default)]
pub struct SpelunkerProjectileHelper {
    /// `_positionsChecked` — `HashSet<Vector2>`: `Vector2.Equals` is
    /// `X == other.X && Y == other.Y` (float `==`: `-0.0` equals `+0.0`,
    /// NaN never equals itself). The port mirrors that with a canonicalised
    /// `to_bits` key (zero folded to `+0.0`; a NaN spot never dedupes).
    positions_checked: HashSet<(u32, u32)>,
    /// `_tilesChecked` — `HashSet<Point>`.
    tiles_checked: HashSet<(i32, i32)>,
    /// `_frameCounter` — the 10-tick clear cadence.
    frame_counter: i32,
}

/// `f32::to_bits` with `-0.0` folded to `+0.0`: C# `Vector2.Equals` compares
/// components with float `==`, where the two zeroes are equal.
fn canon_bits(v: f32) -> u32 {
    if v == 0.0 {
        0.0f32.to_bits()
    } else {
        v.to_bits()
    }
}

impl SpelunkerProjectileHelper {
    /// `OnPreUpdateAllProjectiles` (`:16-25`): the clamp box is
    /// `Rectangle(2, 2, maxTilesX - 2, maxTilesY - 2)` — Left/Top 2,
    /// Right `2 + (maxTilesX - 2) = maxTilesX`, Bottom `maxTilesY` (the
    /// C# `Rectangle.Right` is x+width); every 10th call clears BOTH sets.
    /// The box itself is derived per-check from the world size (the port
    /// carries no cached field — same value, same order).
    pub fn on_pre_update_all_projectiles(&mut self) {
        self.frame_counter += 1;
        if self.frame_counter >= 10 {
            self.frame_counter = 0;
            self.tiles_checked.clear();
            self.positions_checked.clear();
        }
    }

    /// `AddSpotToCheck` (`:27-33`): a NEW position runs `CheckSpot`; a
    /// repeat position is a no-op (no scan, no rolls). `rng` is the
    /// caller's projectile-stage `Main.rand` (the `DropRng` seam — the
    /// 473 head already carries one).
    pub fn add_spot_to_check(
        &mut self,
        world: &World,
        spot: Vec2,
        rng: &mut dyn tr_core::loot::DropRng,
        out: &mut Vec<SpelunkerDust>,
    ) {
        // `HashSet<Vector2>.Add`: `-0.0` equals `+0.0` and NaN never equals
        // itself, so a NaN spot is always "new" in C# (never dedupe it).
        let nan = spot.x.is_nan() || spot.y.is_nan();
        let key = (canon_bits(spot.x), canon_bits(spot.y));
        if nan || self.positions_checked.insert(key) {
            self.check_spot(world, spot, rng, out);
        }
    }

    /// The CALLER-side distance gate the 473 glowstick head
    /// (`Projectile.cs:25076`) and the 1008 flare's stuck arm (`:27445`)
    /// both apply BEFORE `AddSpotToCheck`:
    /// `(Center - Main.player[myPlayer].Center).Length() <
    /// (float)(screenWidth + 30 * 16)`. The C# keeps it OUTSIDE the helper
    /// (the helper itself has no player read), so the port keeps it here as
    /// a free function the wiring lane calls at the dispatch — the
    /// `SpelunkerProjectileHelper` never sees the player. `screen_width` is
    /// `Main.screenWidth` (the swapchain pixel width, the d13
    /// `set_screen_width` seam); `player_center` is `None` when no local
    /// player exists (the gate fails closed — no scan).
    pub fn spot_in_range(spot: Vec2, player_center: Option<Vec2>, screen_width: f32) -> bool {
        let Some(pc) = player_center else {
            return false;
        };
        (spot - pc).length() < screen_width + 30.0 * 16.0
    }

    /// The HELD Spelunker Glowstick 3002 tick — the third `AddSpotToCheck`
    /// caller (`Player.cs:50765-50770`, `ItemCheck_EmitHeldItemLight` called
    /// from `ItemCheck` `:43257-43259` behind `!JustDroppedAnItem &&
    /// IsAllowedToHoldItems`). The whole 3002 block sits behind
    /// `sItem.type == 3002 && !this.pulley` (`:50748`) — the caller gates
    /// kind + pulley + the `:43257` pair; this fn ticks ONLY the counter +
    /// scan half (the light half stays `player_lights.rs`'s pure 3002 arm).
    /// `spelunker_timer` is the C# `byte spelunkerTimer` (`Player.cs:796`)
    /// passed by the caller — its ONLY writer is this counter (`:50765-50768`),
    /// it never resets in `ResetEffects`; the byte wraps at 256 (the C#
    /// `byte++`), unreachable while held (the `>= 10` reset fires first).
    /// NO distance gate, NO netMode gate (research/77 §1 caller 3). `rng` is
    /// the **UpdatePlayers** stage stream — the player tick runs BEFORE the
    /// projectile pass (`Main.cs:17754` vs `:17775`), so the held scan's
    /// Next(4) draws land before the pass's UpdateProjectiles draws (§1.2).
    /// WIRED: the ItemCheck held-item path (`world_sim/editing.rs` /
    /// `world_sim/player.rs`, behind `held.kind == 3002 && !p.pulley &&
    /// !just_dropped_an_item && held_items_allowed`) passes the shared helper
    /// instance and `p.spelunker_timer`.
    pub fn held_3002_tick(
        &mut self,
        world: &World,
        center: Vec2,
        spelunker_timer: &mut u8,
        rng: &mut dyn tr_core::loot::DropRng,
        out: &mut Vec<SpelunkerDust>,
    ) {
        // `:50765-50769` — the counter wrap: ++ then >= 10 resets and scans.
        *spelunker_timer = spelunker_timer.wrapping_add(1);
        if *spelunker_timer >= 10 {
            *spelunker_timer = 0;
            // `:50769` — `AddSpotToCheck(base.Center)`: the SAME shared
            // helper instance (`Main.instance.SpelunkerProjectileHelper`,
            // `Main.cs:2415`) — the held scan dedupes against the projectile
            // callers' sets and the pass-head 10-tick clear (§1.1).
            self.add_spot_to_check(world, center, rng, out);
        }
    }

    /// `CheckSpot` (`:35-66`): the ±30-tile window around the spot's tile
    /// (clamped to the box), x outer / y inner; an active spelunkable tile
    /// within 30 tiles (`!(Length() > 30f)`) that is NEW to `_tilesChecked`
    /// rolls `Next(4)` — a 0 immediately runs `Dust.NewDustDirect`'s `NewDust`
    /// default block on the SAME stream (position/velocity/frame/scale,
    /// `Dust.cs:177-197`) and emits the rolled 204 dust record. The
    /// off-screen cull and pool pressure-band rolls of `NewDust`
    /// (`Dust.cs:97-152`) stay outside this pre-roll (on-screen, low-pressure
    /// path — the `projectile_ai_201_210::new_dust_direct_draws` convention).
    fn check_spot(
        &mut self,
        world: &World,
        center: Vec2,
        rng: &mut dyn tr_core::loot::DropRng,
        out: &mut Vec<SpelunkerDust>,
    ) {
        let num = center.x as i32 / 16;
        let num2 = center.y as i32 / 16;
        // `Utils.Clamp(num ± 30, _clampBox.Left/Top, Right/Bottom)` — the
        // box's Right/Bottom are maxTilesX/maxTilesY (module doc). An
        // edge-clamped index past the last tile reads None in the port
        // (the C# `tile != null` guard's stand-in).
        let num3 = (num - 30).clamp(2, world.width);
        let num4 = (num + 30).clamp(2, world.width);
        let num5 = (num2 - 30).clamp(2, world.height);
        let num6 = (num2 + 30).clamp(2, world.height);
        for i in num3..=num4 {
            for j in num5..=num6 {
                let Some(tile) = world.tile(i, j) else {
                    continue;
                };
                if !tile.active()
                    || !is_tile_spelunkable(tile.kind, tile.frame_x, tile.frame_y)
                {
                    continue;
                }
                let dx = (num - i) as f32;
                let dy = (num2 - j) as f32;
                if (dx * dx + dy * dy).sqrt() > 30.0 {
                    continue;
                }
                // `:54-61` — the Add && Next(4) short-circuit: only a NEW
                // tile rolls; a repeat tile draws nothing. On 0, C#'s
                // `Dust.NewDustDirect(position, 16, 16, 204, 0f, 0f, 150,
                // default, 0.3f)` (`Dust.cs:65-73`, `:177-197`) rolls the
                // default block from the SAME `Main.rand` stream RIGHT HERE,
                // before the loop advances to the next tile (`Next(12)`x2
                // position, `Next(-20, 21)`x2 velocity, `Next(3)` frame row,
                // `Next(-20, 21)` scale).
                if self.tiles_checked.insert((i, j)) && rng.next_range(0, 4) == 0 {
                    let px = rng.next_max(12);
                    let py = rng.next_max(12);
                    let vx = rng.next_range(-20, 21);
                    let vy = rng.next_range(-20, 21);
                    let row = rng.next_max(3);
                    let sc = rng.next_range(-20, 21);
                    out.push(SpelunkerDust {
                        x: (i * 16) as f32 + px as f32 + 4.0,
                        y: (j * 16) as f32 + py as f32 + 4.0,
                        dust_type: 204,
                        alpha: 150,
                        scale: (1.0 + sc as f32 * 0.01) * 0.3,
                        velocity_x: vx as f32 * 0.1,
                        velocity_y: vy as f32 * 0.1,
                        // `Dust.cs:181-193`: 204 crosses the per-100 loop
                        // twice (204 -> 104 -> 4): frame.X 2040-2000 = 40,
                        // frame.Y 10*row + 60.
                        frame_x: 10 * 204 - 2 * 1000,
                        frame_y: 10 * row + 2 * 30,
                        fade_in: 0.75,
                        velocity_scale: 0.1,
                        no_light: true,
                    });
                }
            }
        }
    }
}

/// Spawns a pre-rolled [`SpelunkerDust`] into `pool` WITHOUT touching any
/// RNG: the `Dust.NewDust` default-block draws were already consumed inline
/// in [`SpelunkerProjectileHelper::check_spot`] (so the `Main.rand` order
/// matches `SpelunkerProjectileHelper.cs:54-61`: gate, dust rolls, next
/// gate, ...). Reproduces the taken slot's fields (`Dust.cs:171-200`) plus
/// the three C# post-arms (`fadeIn = 0.75f`, `velocity *= 0.1f`,
/// `noLight = true`). The pool's off-screen cull / pressure bands are the
/// documented pre-roll caveat (see `check_spot`).
pub fn spawn_spelunker_dust(
    pool: &mut tr_core::particles::DustPool,
    d: &SpelunkerDust,
) -> usize {
    let limit = pool
        .slots()
        .len()
        .saturating_sub(1)
        .min(tr_core::particles::DUST_SENTINEL);
    for i in 0..limit {
        if pool.slots()[i].active {
            continue;
        }
        let slot = pool.slot_mut(i);
        slot.fade_in = d.fade_in;
        slot.active = true;
        slot.lit = false;
        slot.light_scale_sample = 0.0;
        slot.dust_type = d.dust_type;
        slot.no_gravity = false;
        slot.color = tr_core::particles::Color::TRANSPARENT;
        slot.alpha = d.alpha;
        slot.position.x = d.x;
        slot.position.y = d.y;
        slot.velocity.x = d.velocity_x * d.velocity_scale;
        slot.velocity.y = d.velocity_y * d.velocity_scale;
        slot.frame_x = d.frame_x;
        slot.frame_y = d.frame_y;
        slot.frame_w = 8;
        slot.frame_h = 8;
        slot.rotation = 0.0;
        slot.scale = d.scale;
        slot.no_light = d.no_light;
        slot.no_light_emittance = false;
        slot.full_bright = false;
        slot.first_frame = true;
        return i;
    }
    tr_core::particles::DUST_SENTINEL
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    /// The 49 `tileSpelunker` ids in source order — the census witness's list
    /// (the live lookup is the re-exported d9 [`TILE_SPELUNKER`] bitset).
    const TILE_SPELUNKER_IDS: [u16; 49] = [
        6, 7, 8, 9, 12, 21, 467, 441, 468, 28, 107, 108, 111, 63, 64, 65, 66, 67, 68, 566, 166, 167,
        168, 169, 178, 211, 221, 222, 223, 236, 702, 37, 407, 227, 84, 83, 404, 242, 240, 246, 245,
        105, 349, 337, 531, 506, 751, 752, 639,
    ];

    /// A scripted `DropRng`: every draw pins its exact `(min, max)` range and
    /// hands back the scripted value, so the witnesses pin the exact roll
    /// count AND the `[gate, 6 dust draws, gate, ...]` interleaving of
    /// `SpelunkerProjectileHelper.cs:54-61` without a seed hunt.
    struct Scripted {
        draws: Vec<(i32, i32, i32)>,
        pos: usize,
    }
    impl Scripted {
        fn new(draws: &[(i32, i32, i32)]) -> Self {
            Self {
                draws: draws.to_vec(),
                pos: 0,
            }
        }
    }
    impl tr_core::loot::DropRng for Scripted {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            let &(emin, emax, v) = self
                .draws
                .get(self.pos)
                .unwrap_or_else(|| panic!("unexpected draw #{} Next({min}, {max})", self.pos));
            assert_eq!((min, max), (emin, emax), "draw #{} range", self.pos);
            self.pos += 1;
            v
        }
        fn next_float(&mut self) -> f32 {
            unreachable!("the helper draws no floats")
        }
    }

    /// The `Next(4)` gate draw (`SpelunkerProjectileHelper.cs:54`).
    fn gate(v: i32) -> (i32, i32, i32) {
        (0, 4, v)
    }

    /// The six `Dust.NewDust` default-block draws consumed right after a
    /// successful gate (`Dust.cs:177-197`): position X/Y `Next(12)`,
    /// velocity X/Y `Next(-20, 21)`, frame row `Next(3)`, scale
    /// `Next(-20, 21)`.
    fn new_dust(
        px: i32,
        py: i32,
        vx: i32,
        vy: i32,
        row: i32,
        sc: i32,
    ) -> [(i32, i32, i32); 6] {
        [
            (0, 12, px),
            (0, 12, py),
            (-20, 21, vx),
            (-20, 21, vy),
            (0, 3, row),
            (-20, 21, sc),
        ]
    }

    fn world_with_ore() -> World {
        let mut w = World::new("t".into(), 80, 80);
        // A copper ore (6) at (40, 40), a chest (21) at (41, 40), plain
        // dirt (1) at (42, 40) — one spelunkable pair + one refusal.
        for (x, kind) in [(40, 6u16), (41, 21), (42, 1)] {
            let i = w.index(x, 40);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    /// `Main.cs:9706-9753` + `:9937`: every listed id is spelunkable; the
    /// unlisted dirt/stone are not. The 49-row census pins the id list AND
    /// that the d9-canonical bitset agrees with it exactly (the keep-one
    /// dedupe's equivalence proof, research/77 §4).
    #[test]
    fn w4_g78_the_spelunker_table_census() {
        assert_eq!(TILE_SPELUNKER_IDS.len(), 49);
        for k in TILE_SPELUNKER_IDS {
            assert!(is_tile_spelunkable(k, 0, 0), "spelunker {k}");
            assert!(TILE_SPELUNKER.has(k), "the bitset carries {k}");
        }
        // The bitset holds EXACTLY the 49 ids (no stray bits): every id in
        // 0..TILE_COUNT is in the set iff it is in the census list.
        for k in 0..tr_core::tiledata::TILE_COUNT as u16 {
            assert_eq!(
                TILE_SPELUNKER.has(k),
                TILE_SPELUNKER_IDS.contains(&k),
                "bitset vs census at {k}"
            );
        }
        assert!(!is_tile_spelunkable(0, 0, 0));
        assert!(!is_tile_spelunkable(1, 0, 0));
        assert!(!is_tile_spelunkable(185, 0, 0));
        assert!(!is_tile_spelunkable(186, 0, 0));
    }

    /// `Projectile.cs:25076` / `:27445` — the caller-side distance gate:
    /// strictly `< screenWidth + 480`; exactly-at-the-boundary fails; no
    /// player fails closed. screenWidth 1280 → the boundary is 1760 px.
    #[test]
    fn w4_g78_the_caller_distance_gate_is_strict() {
        let pc = Vec2::new(1000.0, 1000.0);
        // 1759 px east: inside.
        assert!(SpelunkerProjectileHelper::spot_in_range(
            Vec2::new(2759.0, 1000.0),
            Some(pc),
            1280.0
        ));
        // Exactly 1760: the C# `<` refuses.
        assert!(!SpelunkerProjectileHelper::spot_in_range(
            Vec2::new(2760.0, 1000.0),
            Some(pc),
            1280.0
        ));
        // Euclidean, not per-axis: (1200 east, 1300 south) ≈ 1769.2 > 1760.
        assert!(!SpelunkerProjectileHelper::spot_in_range(
            Vec2::new(2200.0, 2300.0),
            Some(pc),
            1280.0
        ));
        // No player: no scan.
        assert!(!SpelunkerProjectileHelper::spot_in_range(pc, None, 1280.0));
    }

    /// `Main.cs:22208-22215`: the 185 window needs frameY 18 AND frameX
    /// 576..=882 (inclusive); the 186 window is frameX 864..=1170 at ANY
    /// frameY.
    #[test]
    fn w4_g78_the_spelunker_frame_windows_are_inclusive() {
        assert!(is_tile_spelunkable(185, 576, 18));
        assert!(is_tile_spelunkable(185, 882, 18));
        assert!(!is_tile_spelunkable(185, 575, 18));
        assert!(!is_tile_spelunkable(185, 883, 18));
        assert!(!is_tile_spelunkable(185, 600, 0));
        assert!(is_tile_spelunkable(186, 864, 999));
        assert!(is_tile_spelunkable(186, 1170, 0));
        assert!(!is_tile_spelunkable(186, 863, 0));
        assert!(!is_tile_spelunkable(186, 1171, 0));
    }

    /// `:27-33` + `:54-61`: a new spot scans; the SAME spot again is a no-op
    /// (no second scan, no rolls). Each 0 gate spawns one dust per new
    /// spelunkable tile (x-then-y order) and IMMEDIATELY consumes that
    /// dust's six `NewDust` default-block draws before the next tile's gate;
    /// the dirt never rolls.
    #[test]
    fn w4_g78_the_spot_dedupe_and_the_next4_gate() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(40.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0);
        let mut draws = vec![gate(0)];
        draws.extend(new_dust(1, 2, 5, -7, 1, 0));
        draws.push(gate(0));
        draws.extend(new_dust(3, 4, -2, 8, 2, 10));
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(
            rng.pos, 14,
            "two gates + six NewDust draws per spawned tile, interleaved"
        );
        assert_eq!(out.len(), 2, "the ore + the chest each spawn once");
        assert_eq!(out[0].x, 40.0 * 16.0 + 1.0 + 4.0);
        assert_eq!(out[0].y, 40.0 * 16.0 + 2.0 + 4.0);
        assert_eq!(out[1].x, 41.0 * 16.0 + 3.0 + 4.0);
        assert_eq!(out[1].y, 40.0 * 16.0 + 4.0 + 4.0);
        assert_eq!(out[0].dust_type, 204);
        assert_eq!(out[0].alpha, 150);
        assert_eq!(out[0].scale, 0.3);
        assert_eq!(out[0].velocity_x, 0.5);
        assert_eq!(out[0].velocity_y, -0.7);
        assert_eq!(out[0].frame_x, 40);
        assert_eq!(out[0].frame_y, 70);
        assert_eq!(out[1].frame_y, 80);
        assert_eq!(out[0].fade_in, 0.75);
        assert_eq!(out[0].velocity_scale, 0.1);
        assert!(out[0].no_light);
        // The same spot: deduped, no new requests, no rolls.
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(out.len(), 2, "the repeat spot scans nothing");
        assert_eq!(rng.pos, 14, "the repeat spot rolls nothing");
    }

    /// `:54` — a non-zero Next(4) spawns nothing but STILL marks the tile
    /// checked (the Add runs before the roll): a later re-scan of the same
    /// tile (after the 10-tick clear) rolls again.
    #[test]
    fn w4_g78_a_nonzero_roll_marks_the_tile_checked() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(648.0, 648.0);
        let mut rng = Scripted::new(&[gate(3), gate(3)]);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(rng.pos, 2);
        assert!(out.is_empty(), "both rolls non-zero: no dust");
        // Same spot again: deduped (no rolls), even though nothing spawned.
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(rng.pos, 2, "the tiles stay checked after a miss");
    }

    /// `:19-24`: the 10th pre-update pass clears both sets — the same spot
    /// then re-scans (and the tiles roll again).
    #[test]
    fn w4_g78_the_ten_tick_clear_reopens_the_dedupe() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(648.0, 648.0);
        let mut draws = Vec::new();
        for _ in 0..2 {
            draws.push(gate(0));
            draws.extend(new_dust(0, 0, 0, 0, 0, 0));
            draws.push(gate(0));
            draws.extend(new_dust(0, 0, 0, 0, 0, 0));
        }
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(rng.pos, 14);
        for _ in 0..9 {
            h.on_pre_update_all_projectiles();
        }
        // 9 passes: counter 9, no clear — the spot stays deduped.
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(out.len(), 2, "no clear yet");
        assert_eq!(rng.pos, 14);
        // The 10th pass clears; the spot re-scans and re-rolls.
        h.on_pre_update_all_projectiles();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(out.len(), 4, "the clear reopens the spot");
        assert_eq!(rng.pos, 28);
        assert_eq!(h.frame_counter, 0, "the counter wrapped");
    }

    /// `Player.cs:50765-50769` — the held-3002 counter: 9 ticks roll nothing
    /// (timer 1..9); the 10th wraps to 0 and runs ONE AddSpotToCheck on the
    /// UpdatePlayers stream. The counter is the caller's field, not the
    /// helper's — a fresh helper with timer 9 scans on the FIRST tick.
    #[test]
    fn w4_g78_the_held_3002_counter_wraps_at_ten() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(648.0, 648.0);
        let mut timer = 0u8;
        let mut draws = vec![gate(0)];
        draws.extend(new_dust(0, 0, 0, 0, 0, 0));
        draws.push(gate(0));
        draws.extend(new_dust(0, 0, 0, 0, 0, 0));
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        for _ in 0..9 {
            h.held_3002_tick(&w, spot, &mut timer, &mut rng, &mut out);
        }
        assert_eq!(timer, 9);
        assert_eq!(rng.pos, 0, "no scan before the wrap");
        assert!(out.is_empty());
        h.held_3002_tick(&w, spot, &mut timer, &mut rng, &mut out);
        assert_eq!(timer, 0, "the >= 10 arm resets");
        assert_eq!(rng.pos, 14, "the wrap scans once (two tiles + dust)");
        assert_eq!(out.len(), 2);
        // The NEXT 9 ticks stay quiet again (the spot dedupe would ALSO
        // refuse, but the counter gate fires first — zero calls).
        for _ in 0..9 {
            h.held_3002_tick(&w, spot, &mut timer, &mut rng, &mut out);
        }
        assert_eq!(rng.pos, 14);
    }

    /// `Player.cs:50769` + `Main.cs:2415` — the held scan shares the ONE
    /// helper instance with the projectile callers: a 473-style
    /// add_spot_to_check on the same position dedupes the held wrap's scan
    /// (no second scan, no rolls), and the pass-head 10-tick clear reopens
    /// BOTH callers' sets on the same tick (§1.2's shared-cadence pin).
    #[test]
    fn w4_g78_the_held_scan_shares_the_projectile_dedupe() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(648.0, 648.0);
        let mut timer = 9u8;
        let mut draws = Vec::new();
        for _ in 0..2 {
            draws.push(gate(0));
            draws.extend(new_dust(0, 0, 0, 0, 0, 0));
            draws.push(gate(0));
            draws.extend(new_dust(0, 0, 0, 0, 0, 0));
        }
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        // The projectile caller scans first (the C# order is reversed in
        // the frame, but the SET semantics are order-free: one scan wins).
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(rng.pos, 14);
        // The held wrap fires the same tick: deduped, NOTHING rolls.
        h.held_3002_tick(&w, spot, &mut timer, &mut rng, &mut out);
        assert_eq!(timer, 0);
        assert_eq!(rng.pos, 14, "the shared position set refuses the scan");
        assert_eq!(out.len(), 2);
        // The pass-head clear reopens both: the next held wrap re-scans.
        for _ in 0..10 {
            h.on_pre_update_all_projectiles();
        }
        timer = 9;
        h.held_3002_tick(&w, spot, &mut timer, &mut rng, &mut out);
        assert_eq!(rng.pos, 28, "the clear reopened the held scan too");
        assert_eq!(out.len(), 4);
    }

    /// `Player.cs:796` — the counter is a `byte`: the port's u8 wraps like
    /// the C# `byte++` (255 → 0). The wrap is unreachable while held (the
    /// >= 10 reset fires at 10), but the field arithmetic must match if a
    /// caller ever feeds a pre-loaded value: 255 + 1 = 0, NO scan.
    #[test]
    fn w4_g78_the_held_counter_is_a_wrapping_byte() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let mut timer = 255u8;
        let mut rng = Scripted::new(&[]);
        let mut out = Vec::new();
        h.held_3002_tick(&w, Vec2::new(648.0, 648.0), &mut timer, &mut rng, &mut out);
        assert_eq!(timer, 0, "the byte wraps 255 -> 0");
        assert_eq!(rng.pos, 0, "the wrapped 0 is below 10: no scan");
        assert!(out.is_empty());
    }

    /// `:50`: the 30-tile radius gate — a spelunkable tile INSIDE the ±30
    /// window but at Euclidean distance > 30 (dx 30, dy 1 → √901 ≈ 30.017)
    /// is skipped (no roll, no dust); the exactly-30 tile passes.
    #[test]
    fn w4_g78_the_thirty_tile_radius_gate() {
        let mut w = World::new("t".into(), 100, 100);
        // Ore at exactly 30 tiles east of the spot's tile, and one at
        // (30 east, 1 south) — inside the window, outside the radius.
        for (x, y) in [(70, 50), (70, 51)] {
            let i = w.index(x, y);
            w.tiles[i].kind = 6;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(40.0 * 16.0 + 8.0, 50.0 * 16.0 + 8.0);
        let mut draws = vec![gate(0)];
        draws.extend(new_dust(1, 2, 0, 0, 0, 0));
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(rng.pos, 7, "one gate + six dust draws for the one tile");
        assert_eq!(out.len(), 1, "only the 30-tile ore passes");
        assert_eq!(out[0].x, 70.0 * 16.0 + 1.0 + 4.0);
        assert_eq!(out[0].y, 50.0 * 16.0 + 2.0 + 4.0);
    }

    /// `SpelunkerProjectileHelper.cs:54-61` + `Dust.cs:177-197` — each
    /// successful `Next(4)` consumes the six `NewDust` default-block draws
    /// RIGHT THERE (the Scripted stream pins gate -> 6 dust draws -> gate ->
    /// 6 dust draws), and `spawn_spelunker_dust` places the pre-rolled
    /// values into the pool without touching any RNG.
    #[test]
    fn w4_g78_dust_draws_interleave_with_the_next4_gates() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let spot = Vec2::new(40.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0);
        let mut draws = vec![gate(0)];
        draws.extend(new_dust(2, 3, 4, -5, 1, 20));
        draws.push(gate(0));
        draws.extend(new_dust(6, 7, -8, 9, 2, -20));
        let mut rng = Scripted::new(&draws);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, spot, &mut rng, &mut out);
        assert_eq!(rng.pos, 14);
        let mut pool = tr_core::particles::DustPool::new();
        let i0 = spawn_spelunker_dust(&mut pool, &out[0]);
        let i1 = spawn_spelunker_dust(&mut pool, &out[1]);
        assert_eq!((i0, i1), (0, 1));
        let d0 = *pool.slot(0);
        assert_eq!(d0.dust_type, 204);
        assert_eq!(d0.alpha, 150);
        assert!(d0.no_light && !d0.no_gravity);
        assert_eq!(d0.fade_in, 0.75);
        assert_eq!(d0.position.x, 40.0 * 16.0 + 2.0 + 4.0);
        assert_eq!(d0.position.y, 40.0 * 16.0 + 3.0 + 4.0);
        assert_eq!(d0.velocity.x, 4.0 * 0.1 * 0.1);
        assert_eq!(d0.velocity.y, -5.0 * 0.1 * 0.1);
        assert_eq!(d0.frame_x, 40);
        assert_eq!(d0.frame_y, 10 * 1 + 60);
        assert_eq!(d0.scale, (1.0 + 20.0 * 0.01) * 0.3);
        assert_eq!((d0.frame_w, d0.frame_h), (8, 8));
    }

    /// `SpelunkerProjectileHelper.cs:8`/`:29` — `_positionsChecked` is a
    /// `HashSet<Vector2>`: `Vector2.Equals` compares with float `==`, so
    /// `-0.0` and `+0.0` are the SAME spot (one scan), while a NaN coordinate
    /// never equals itself (every NaN spot scans; the key is never stored).
    #[test]
    fn w4_g78_the_position_key_follows_vector2_float_equality() {
        let w = world_with_ore();
        let mut h = SpelunkerProjectileHelper::default();
        let mut rng = Scripted::new(&[]);
        let mut out = Vec::new();
        h.add_spot_to_check(&w, Vec2::new(0.0, 0.0), &mut rng, &mut out);
        h.add_spot_to_check(&w, Vec2::new(-0.0, -0.0), &mut rng, &mut out);
        assert_eq!(h.positions_checked.len(), 1, "-0.0 dedupes against +0.0");
        h.add_spot_to_check(&w, Vec2::new(f32::NAN, 0.0), &mut rng, &mut out);
        h.add_spot_to_check(&w, Vec2::new(f32::NAN, 0.0), &mut rng, &mut out);
        assert_eq!(h.positions_checked.len(), 1, "a NaN spot is never stored");
        assert!(out.is_empty(), "no ore near tile (0,0): nothing spawned");
    }
}
