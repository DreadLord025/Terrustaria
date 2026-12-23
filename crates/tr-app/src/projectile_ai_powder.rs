//! W4-d1 — the aiStyle-6 powder / fertilizer cloud (`AI()`'s inline
//! `else if (this.aiStyle == 6)` arm, `Projectile.cs:24304-24436`). The
//! style's five rowed kinds (the census found NO arm and NO rows on main):
//!
//! * **10 PurificationPowder** (`Projectile.cs:912-927`) — the tile scan
//!   converts through `WorldGen.Convert(x, y, 11, 1)` (`:24401`), the
//!   purify ladder (`tr_core::spread::convert_sized_rng`, type 11 — the
//!   `genRand` stream carries the wall 69/70/81 surface roll, see the RNG
//!   contract below). The infectedSeed box growth (`:922-926`) rides the
//!   spawn seam, not here.
//! * **11 VilePowder** (`:928-938`) — `Convert(x, y, 1, 1)` (`:24405`),
//!   the corruption ladder.
//! * **463 ViciousPowder** (`:5377-5387`) — `Convert(x, y, 4, 1)`
//!   (`:24409`), the crimson ladder; its dust type remaps 10+463 → 231
//!   (`:24319-24322`).
//! * **1019 Fertilizer** (`:9702-9712`) — NO conversion; the `flag2`
//!   sapling-growth arm (`:24411-24428`) and the slow-velocity kill
//!   (`:24432-24435`).
//! * **1051 SuperFertilizer** (`:10020-10030`) — the fertilizer's `flag`
//!   twin: the 50-dust burst with the per-dust `Next(3)` type pick
//!   (`:24328-24337`) and the +15 tree-height addon (`:24415-24419`).
//!
//! C# sources read WHOLE (the golden rule): the arm `:24304-24436`, the
//! five `SetDefaults` arms above, `WorldGen.Convert` (`WorldGen.cs:55621-
//! 55637` + `:55639+` and the type-1/4/11 cells),
//! `AttemptToGrowTreeFromSapling` (`WorldGen.cs:73617-73765`),
//! `TileID.Sets.CommonSapling` (`TileID.cs:173`).
//!
//! The machine, in the C#'s own order:
//! 1. `flag = type == 1051`, `flag2 = (type == 1019) | flag` (`:24306-7`).
//! 2. `velocity *= 0.95f` (`:24308`), `ai[0]++` (`:24309`), the
//!    `ai[0] == 180f` kill (`:24310-24313`).
//! 3. The one-shot `ai[1] == 0f` dust burst (`:24314-24359`): `ai[1] = 1`,
//!    the dust type / count ladder, then `projectile_dust::style6_burst`
//!    (B2-H6-1 — the full `Dust.NewDust` bodies run; the 1051's per-dust
//!    `Next(3)` type pick (`:24336`) leads each dust's six internals).
//! 4. `flag3 = Main.myPlayer == owner` (`:24360`); the fertilizer pair
//!    overrides it to `Main.netMode != 1` (`:24361-24364`).
//! 5. The owner-gated tile scan (`:24365-24431`): the box's overlapping
//!    cells, the per-type `Convert` (10/11/463), then — for the fertilizer
//!    pair on an ACTIVE CommonSapling cell — the sapling growth. F377
//!    c1962: the C# calls `WorldGen.AttemptToGrowTreeFromSapling` INLINE
//!    here (`Projectile.cs:24423-24427`) on the `UpdateProjectiles` stream
//!    (`WorldGen.genRand == Main.rand`, `WorldGen.cs:4349`), so the port
//!    calls `attempt_grow_tree_from_sapling_ext` inline and applies the
//!    world writes in the same tick (no `wants_sapling_grow` queue).
//! 6. The fertilizer pair's `velocity.Length() < 0.5f` kill (`:24432-5`).
//!
//! Movement: the arm owns its integration — the row's `tileCollide = false`
//! (`UpdatePosition` `:20454-20467`; style 6 is NOT on the skip list
//! `:20456`; `position += velocity` at `:20466`), so `position += velocity`
//! rides after the AI (the `ai_ice_block` shape).
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:17775-17777`),
//! per the first-tick burst (`Dust.NewDust` draws pos.X, pos.Y, vel.X,
//! vel.Y, frame.Y, scale = 6 per dust, `Dust.cs:177-197`):
//! - 10/11/463: 30 × 6 = 180 draws (`:24332-24338`).
//! - 1019: 40 × 6 = 240 draws (the fertilizer pair's count, `:24323-24327`).
//! - 1051: 50 × (1 `Next(3)` + 6 internals) = 350 draws (`:24334-24337`).
//! - The conversion draws on the pass stream: one `genRand.Next(10)` per
//!   type-11 wall 69/70/81 cell above `worldSurface` (`WorldGen.cs:56337`),
//!   and the types 1/4 tree cross-kill/`KillTile` arms
//!   (`WorldGen.cs:55356+`, `:55532`-`:55599`), on this pass's stream
//!   (`genRand => Main.rand`, `WorldGen.cs:4349`). The sapling growth draws
//!   its height/step rolls on the SAME pass stream, inline at its C# scan
//!   position (F377 c1962), and its world writes land before the next cell
//!   is read. ZERO on every later tick.
//!
//! The dust types: 10→20, 11→21, 463→231, 1019→0, 1051→309/0 per pick.

use tr_core::World;
use tr_core::loot::DropRng;

use crate::projectile::{
    FERTILIZER, Projectile, PURIFICATION_POWDER, SUPER_FERTILIZER,
    VICIOUS_POWDER, VILE_POWDER,
};

/// The port's `Kill()` stand-in for the AI early-kill paths (the slice-C
/// convention — the death hooks run on the pool's `!active` transition).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI()`'s aiStyle-6 arm (`Projectile.cs:24304-24436`) for one slot, in the
/// C#'s own block order. `world` is mutably reborrowed at the dispatch call
/// site (the tile-writing carve-out); `rng` is the pass's `UpdateProjectiles`
/// stream; `local_owner` is the pool's `Main.myPlayer`; `net_mode` is
/// `Main.netMode` (0 SP, 1 client, 2 host).
pub(crate) fn step(
    p: &mut Projectile,
    world: &mut World,
    dust: &mut crate::projectile_dust::ProjDust<'_>,
    local_owner: u8,
    net_mode: u8,
) {
    // `:24306-24307` — the SuperFertilizer flag and the fertilizer pair.
    let flag = p.kind == SUPER_FERTILIZER;
    let flag2 = p.kind == FERTILIZER || flag;
    // `:24308-24313` — the decay, the age counter, the 180-tick kill. The
    // C#'s `Kill()` (`:70644-70648`) sets active false / timeLeft 0 but does
    // NOT return — the burst / scan / slow-kill blocks below still run this
    // tick, so the port keeps going too (the `ai_dungeon_debris` shape).
    p.vel *= 0.95;
    p.ai[0] += 1.0;
    if p.ai[0] == 180.0 {
        kill(p);
    }
    // `:24314-24359` — the one-shot dust burst. B2-H6-1: the full
    // `Dust.NewDust` BODIES run through `projectile_dust::style6_burst`
    // (the merge-keep-one twin the d1 note anticipated), so every dust's
    // six internals ride the same `UpdateProjectiles` stream as the C#.
    if p.ai[1] == 0.0 {
        p.ai[1] = 1.0;
        // `:24317-24331` — the dust type / count ladder.
        let mut dust_type: i32 = 10 + p.kind as i32;
        let mut count: i32 = 30;
        if p.kind == VICIOUS_POWDER {
            dust_type = 231; // `:24319-24322`
        }
        if flag2 {
            dust_type = 0; // `:24323-24327`
            count = 40;
        }
        if flag {
            count = 50; // `:24328-24331`
        }
        crate::projectile_dust::style6_burst(p, &*world, dust, dust_type, count, flag, flag2);
    }
    // `:24360-24364` — the owner gate; the fertilizer pair overrides it to
    // `Main.netMode != 1` (a client skips the local scan/growth).
    let mut flag3 = p.owner == local_owner;
    if flag2 {
        flag3 = net_mode != 1;
    }
    // `:24365-24431` — the owner-gated tile scan.
    if flag3 && (p.kind == PURIFICATION_POWDER || p.kind == VILE_POWDER
        || p.kind == VICIOUS_POWDER || flag2)
    {
        tile_scan(p, world, &mut *dust.rng);
    }
    // `:24432-24435` — the fertilizer pair's slow-velocity kill.
    if flag2 && p.vel.length() < 0.5 {
        kill(p);
    }
    // `UpdatePosition` (`:20454-20467`, `position += velocity` at `:20466`)
    // — the free move (tileCollide false).
    p.pos += p.vel;
}

/// The tile scan (`Projectile.cs:24365-24431`): the box's overlapping
/// cells, the per-type `WorldGen.Convert`, then the fertilizer pair's
/// sapling growth on active CommonSapling cells. `rng` is the pass's
/// `UpdateProjectiles` stream — the C# `WorldGen.genRand` (`:4349`
/// `genRand => Main.rand`), which the type-11 wall roll and the types 1/4
/// tree cross-kill draw on.
fn tile_scan(p: &mut Projectile, world: &mut World, rng: &mut dyn DropRng) {
    // `:24367-24386` — the scan bounds, clamped to the world.
    let mut x0 = (p.pos.x / 16.0) as i32 - 1;
    let mut x1 = ((p.pos.x + p.w) / 16.0) as i32 + 2;
    let mut y0 = (p.pos.y / 16.0) as i32 - 1;
    let mut y1 = ((p.pos.y + p.h) / 16.0) as i32 + 2;
    x0 = x0.max(0);
    x1 = x1.min(world.width);
    y0 = y0.max(0);
    y1 = y1.min(world.height);
    let flag = p.kind == SUPER_FERTILIZER;
    let flag2 = p.kind == FERTILIZER || flag;
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    // `:24415-24419` — the SuperFertilizer's +15 tree-height addon.
    let addon = if flag { 15 } else { 0 };
    for tx in x0..x1 {
        for ty in y0..y1 {
            // `:24392-24397` — the cell's 16×16 box must overlap the slot.
            let cx = (tx * 16) as f32;
            let cy = (ty * 16) as f32;
            if !(p.pos.x + p.w > cx && p.pos.x < cx + 16.0
                && p.pos.y + p.h > cy && p.pos.y < cy + 16.0)
            {
                continue;
            }
            // `:24398` — the active flag is captured BEFORE the conversion
            // (the Convert may change the tile, but the growth gate reads
            // the pre-conversion state).
            let flag4 = world.tile(tx, ty).is_some_and(|t| t.active());
            // `:24399-24410` — the per-type conversion (size 1). The
            // fertilizer pair matches none of the three, so it converts
            // nothing — only grows. All three ladders take the genRand view
            // of the pass stream: type 11's wall 69/70/81 surface roll
            // (`WorldGen.cs:56337`), and types 1/4's tree cross-kill /
            // `KillTile` draws (`WorldGen.cs:55356+`, `:55532`-`:55599`).
            match p.kind {
                PURIFICATION_POWDER => tr_core::spread::convert_sized_rng(
                    world,
                    tx,
                    ty,
                    11,
                    1,
                    rng.as_unified_random(),
                ),
                VILE_POWDER => tr_core::spread::convert_sized_rng(
                    world,
                    tx,
                    ty,
                    1,
                    1,
                    rng.as_unified_random(),
                ),
                VICIOUS_POWDER => tr_core::spread::convert_sized_rng(
                    world,
                    tx,
                    ty,
                    4,
                    1,
                    rng.as_unified_random(),
                ),
                _ => {}
            }
            // `:24411-24414` — only the fertilizer pair on an active cell
            // grows (`!(flag4 & flag2)` continues).
            if !(flag4 && flag2) {
                continue;
            }
            // `:24415-24428` — the CommonSapling growth. F377 c1962: the C#
            // calls `WorldGen.AttemptToGrowTreeFromSapling(..., treeHeightAddon,
            // ignoreWalls: true)` INLINE at this scan position (`:24425` the
            // remix first call with underground: false, `:24427` the second),
            // on the pass stream (`WorldGen.genRand == Main.rand`,
            // `WorldGen.cs:4349`) and applies the tree writes immediately; the
            // old `wants_sapling_grow` deferral to `UpdateWorldGen` is gone.
            let is_sapling = world.tile(tx, ty).is_some_and(|t| {
                // `TileID.Sets.CommonSapling` (`TileID.cs:173`) — the
                // generated set's `has` carries its own TILE_COUNT bound.
                tr_core::tiledata::SET_COMMON_SAPLING.has(t.kind)
            });
            if is_sapling {
                // The live pass stream is a concrete `UnifiedRandom`
                // (`genRand => Main.rand`); a scripted test stream has none
                // and falls back to a scratch generator (the
                // `projectile_ai_misc` H2-1 precedent).
                let mut scratch;
                let gen_rng: &mut tr_core::UnifiedRandom = match rng.as_unified_random() {
                    Some(r) => r,
                    None => {
                        scratch = tr_core::UnifiedRandom::default();
                        &mut scratch
                    }
                };
                let surface_line = world.world_surface as i32 - 1;
                if remix && ty >= surface_line && ty < world.height - 20 {
                    let _ = tr_core::growth::attempt_grow_tree_from_sapling_ext(
                        world, tx, ty, false, addon, true, gen_rng,
                    );
                }
                let underground = ty > surface_line;
                let _ = tr_core::growth::attempt_grow_tree_from_sapling_ext(
                    world,
                    tx,
                    ty,
                    underground,
                    addon,
                    true,
                    gen_rng,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use glam::Vec2;
    use tr_core::UnifiedRandom;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A draw-recording `Main.rand` stand-in (the `projectile_ai_misc`
    /// CensusRng shape): `next_range` returns `min`, `next_float` 0.
    struct CensusRng {
        ranges: Vec<(i32, i32)>,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }
    fn census() -> CensusRng {
        CensusRng { ranges: Vec::new() }
    }

    /// A permissive dust ctx over the whole test world (the `projectile.rs`
    /// `fix15` shape), plus the `ProjDust` seam the rewired `step` now takes.
    fn dust_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    /// Run one tick on a fresh scratch dust pool; returns it so a caller can
    /// inspect the spawned bodies.
    fn run(
        p: &mut Projectile,
        w: &mut World,
        rng: &mut dyn DropRng,
    ) -> tr_core::particles::DustPool {
        run_net(p, w, rng, 0)
    }

    /// [`run`] with an explicit `Main.netMode` (0 SP, 1 client, 2 host).
    fn run_net(
        p: &mut Projectile,
        w: &mut World,
        rng: &mut dyn DropRng,
        net_mode: u8,
    ) -> tr_core::particles::DustPool {
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(w);
        {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut dust,
                ctx: &c,
                rng,
            };
            step(p, w, &mut d, 0, net_mode);
        }
        dust
    }

    fn world() -> World {
        World::new("t".into(), 300, 200)
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the powder row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.vel = Vec2::new(2.0, 0.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// F377 c1962 growable fixture: a classic CommonSapling (kind 20) at
    /// (101, 49) on three plain-grass soil columns (kind 2, `TREE_SOILS`) at
    /// y = 50, above the `world_surface = 50` line — `WorldGen.GrowTree`
    /// passes its liquid/ground/wall/neighbour/clearance gates and grows.
    fn growable(w: &mut World) {
        for x in 100..=102 {
            put(w, x, 50, 2);
        }
        put(w, 101, 49, 20);
    }

    /// The highest (smallest y) tree-trunk tile (kind 5) in column `x`.
    fn tree_top(w: &World, x: i32) -> Option<i32> {
        (0..w.height).find(|&y| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 5))
    }

    #[test]
    fn w4_d1_the_decay_and_age_counter() {
        // `:24308-24309` — velocity *= 0.95, ai[0]++ per tick.
        let mut p = proj(PURIFICATION_POWDER);
        let mut w = world();
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert_eq!(p.ai[0], 1.0);
        assert!((p.vel.x - 2.0 * 0.95).abs() < 1e-6, "the 0.95 decay");
        assert_eq!(p.ai[1], 1.0, "the one-shot burst latched");
        assert_eq!(rng.ranges.len(), 180, "the 10 burst: 30 × 6 internals");
    }

    #[test]
    fn w4_d1_the_180_tick_kill() {
        // `:24310-24313` — ai[0] == 180 kills.
        let mut p = proj(VILE_POWDER);
        p.ai[0] = 179.0;
        p.ai[1] = 1.0; // past the burst
        let mut w = world();
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert_eq!(p.ai[0], 180.0);
        assert!(!p.active, "the 180-tick kill");
        assert_eq!(p.time_left, 0);
    }

    #[test]
    fn w4_d1_the_super_fertilizer_burst_draws_350() {
        // `:24328-24338` — the 1051's first tick: count 50, one Next(3)
        // type pick per dust PLUS the six `Dust.NewDust` internals = 350.
        // Every later tick rolls nothing.
        let mut p = proj(SUPER_FERTILIZER);
        let mut w = world();
        let mut rng = census();
        let dust = run(&mut p, &mut w, &mut rng);
        assert_eq!(rng.ranges.len(), 350, "50 × (1 pick + 6 internals)");
        assert_eq!(rng.ranges[0], (0, 3), "the type pick leads each dust");
        rng.ranges.clear();
        run(&mut p, &mut w, &mut rng);
        assert!(rng.ranges.is_empty(), "no draws after the one-shot burst");
        // The Census returns min (0) for the pick, so the `== 0` arm → 309.
        let typed: Vec<i32> = dust
            .slots()
            .iter()
            .filter(|d| d.active)
            .map(|d| d.dust_type)
            .collect();
        assert_eq!(typed.len(), 50, "50 SuperFertilizer dust bodies");
        assert!(typed.iter().all(|&t| t == 309), "pick 0 → type 309");
    }

    #[test]
    fn w4_d1_the_fertilizer_burst_draws_240() {
        // `:24323-24338` — the 1019's count is 40 and flag is false (no
        // per-dust pick), so 40 × 6 NewDust internals = 240 draws.
        let mut p = proj(FERTILIZER);
        let mut w = world();
        let mut rng = census();
        let dust = run(&mut p, &mut w, &mut rng);
        assert_eq!(rng.ranges.len(), 240, "40 × 6 internals");
        assert_eq!(p.ai[1], 1.0);
        let typed: Vec<i32> = dust
            .slots()
            .iter()
            .filter(|d| d.active)
            .map(|d| d.dust_type)
            .collect();
        assert_eq!(typed.len(), 40);
        assert!(typed.iter().all(|&t| t == 0), "the flag2 type 0");
    }

    #[test]
    fn w4_d1_the_purify_scan_converts_the_box() {
        // `:24399-24402` — the 10 converts its overlapping cells through
        // type 11. A corrupt grass cell under the cloud purifies to 2.
        let mut p = proj(PURIFICATION_POWDER);
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        let mut w = world();
        put(&mut w, 101, 51, 23); // corrupt grass inside the 64x64 box
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert_eq!(w.tile(101, 51).unwrap().kind, 2, "the corrupt grass purifies");
    }

    /// a07-powder-01-1 witness — the type-11 wall 69/70/81 surface roll rides
    /// the pass genRand (`WorldGen.cs:56337` `genRand.Next(10) != 0 ? 63 : 65`
    /// above `worldSurface`): the wall never falls to the streamless 64. The
    /// `Convert_ActuallyConvertWall` tail then runs `SquareWallFrame`
    /// (`WorldGen.cs:56894`), whose centre reset variant roll
    /// (`Framing.WallFrame` frameNumber `genRand.Next(0, 3)`) consumes the
    /// same stream — one `Next(10)` plus one reset roll. The old `convert_sized`
    /// (no stream) wrote 64, so this fails on the pre-fix code.
    #[test]
    fn a07_powder_purify_wall_roll_spends_gen_rand() {
        let mut p = proj(PURIFICATION_POWDER);
        p.ai[1] = 1.0; // past the one-shot burst: the scan is the only drawer
        p.pos = Vec2::new(100.0 * 16.0, 48.0 * 16.0);
        let mut w = world();
        let i = w.index(100, 48);
        w.tiles[i] = Tile {
            kind: 2,
            wall: 69,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // ty 48 < world_surface(50) → the roll happens.
        let mut rng = UnifiedRandom::new(11);
        let mut probe = UnifiedRandom::new(11);
        run(&mut p, &mut w, &mut rng);
        let rolled = if probe.next_max(10) != 0 { 63 } else { 65 };
        assert_eq!(
            w.tile(100, 48).unwrap().wall,
            rolled,
            "the genRand 63/65 roll"
        );
        let _reset_variant = probe.next_range(0, 3);
        assert_eq!(rng.peek(), probe.peek(), "the wall reset roll follows the Next(10)");
        assert_eq!(rng.next_max(10), probe.next_max(10), "the streams stay aligned");
    }

    #[test]
    fn w4_d1_the_vile_scan_corrupts_the_box() {
        // `:24403-24406` — the 11 converts through type 1.
        let mut p = proj(VILE_POWDER);
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        let mut w = world();
        put(&mut w, 101, 51, 2); // plain grass inside the box
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert_eq!(w.tile(101, 51).unwrap().kind, 23, "the grass corrupts");
    }

    /// F377 c1962 — `Projectile.cs:24420-24428`: the growth is called INLINE
    /// inside the tile scan, never queued on `wants_sapling_grow` (the old
    /// `UpdateWorldGen` deferral is gone). A sapling with no soil below fails
    /// the `GrowTree` ground gates and writes nothing, but the queue stays
    /// empty.
    #[test]
    fn w4_d1_the_fertilizer_does_not_queue_sapling_growth() {
        let mut p = proj(FERTILIZER);
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        let mut w = world();
        put(&mut w, 101, 51, 20); // the ash sapling (CommonSapling)
        put(&mut w, 102, 51, 2); // plain grass — not a sapling
        let before = w.index(101, 51);
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert!(
            p.wants_sapling_grow.is_empty(),
            "the C# grows inline (`:24427`), no queue"
        );
        assert_eq!(
            w.tiles[before].kind, 20,
            "no soil below: the grow gates fail, the sapling survives"
        );
    }

    /// F377 c1962 witness — `Projectile.cs:24423-24427`: the fertilizer's
    /// active CommonSapling grows INLINE on the pass stream (`WorldGen.genRand
    /// == Main.rand`), so the tree is written in the same tick and the
    /// `UnifiedRandom` draws land at the scan position.
    #[test]
    fn w4_d1_the_fertilizer_grows_the_sapling_inline() {
        let mut p = proj(FERTILIZER);
        p.pos = Vec2::new(100.0 * 16.0, 48.0 * 16.0);
        p.ai[1] = 1.0; // past the one-shot burst: the scan is the only worker
        let mut w = world();
        growable(&mut w);
        let mut rng = UnifiedRandom::new(77);
        run(&mut p, &mut w, &mut rng);
        assert!(p.wants_sapling_grow.is_empty(), "no deferred queue");
        let top = tree_top(&w, 101).expect("the tree grew inline");
        assert!(top < 49, "the trunk replaced the sapling and extends upward");
        assert_eq!(w.tile(101, 49).unwrap().kind, 5, "the sapling cell is trunk");
    }

    /// F377 c1962 witness — `Projectile.cs:24416-24419` (+15 addon): with
    /// the same seed and pass stream, the SuperFertilizer's tree top sits 15
    /// rows above the Fertilizer's (the addon threads into the inline
    /// `attempt_grow_tree_from_sapling_ext` height roll).
    #[test]
    fn w4_d1_the_super_fertilizer_addon_is_15() {
        let run_kind = |kind: u16| {
            let mut w = world();
            growable(&mut w);
            let mut p = proj(kind);
            p.pos = Vec2::new(100.0 * 16.0, 48.0 * 16.0);
            p.ai[1] = 1.0;
            let mut rng = UnifiedRandom::new(77);
            run(&mut p, &mut w, &mut rng);
            assert!(p.wants_sapling_grow.is_empty(), "kind {kind}: inline only");
            tree_top(&w, 101).unwrap_or_else(|| panic!("kind {kind}: tree grew"))
        };
        let top_f = run_kind(FERTILIZER);
        let top_s = run_kind(SUPER_FERTILIZER);
        assert_eq!(top_f - top_s, 15, "the +15 tree-height addon");
    }

    #[test]
    fn w4_d1_the_slow_fertilizer_kills() {
        // `:24432-24435` — the fertilizer pair kills below 0.5 speed.
        let mut p = proj(FERTILIZER);
        p.vel = Vec2::new(0.4, 0.0);
        p.ai[1] = 1.0;
        let mut w = world();
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        // 0.4 * 0.95 = 0.38 < 0.5 → kill.
        assert!(!p.active, "the slow fertilizer dies");
    }

    #[test]
    fn w4_d1_the_powder_does_not_slow_kill() {
        // The slow-kill is flag2-only (`:24432`); the 10/11/463 keep flying
        // at low speed until the 180-tick / timeLeft death.
        let mut p = proj(PURIFICATION_POWDER);
        p.vel = Vec2::new(0.4, 0.0);
        p.ai[1] = 1.0;
        let mut w = world();
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert!(p.active, "the powder keeps flying at low speed");
    }

    #[test]
    fn w4_d1_the_non_owner_powder_skips_the_scan() {
        // `:24360-24365` — flag3 = myPlayer == owner / netMode != 1; a hostile-owner powder
        // (owner 255) converts nothing. The fertilizer pair overrides flag3
        // to true regardless (netMode != 1).
        let mut p = proj(PURIFICATION_POWDER);
        p.owner = 255;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        let mut w = world();
        put(&mut w, 101, 51, 23);
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        assert_eq!(w.tile(101, 51).unwrap().kind, 23, "the non-owner scan skips");
    }

    #[test]
    fn w4_d1_the_free_move_integrates() {
        // `UpdatePosition` `:20454-20467` — tileCollide false, position += velocity.
        let mut p = proj(VICIOUS_POWDER);
        p.ai[1] = 1.0;
        let start = p.pos;
        let mut w = world();
        let mut rng = census();
        run(&mut p, &mut w, &mut rng);
        let expected = start + Vec2::new(2.0 * 0.95, 0.0);
        assert!((p.pos - expected).length() < 1e-4, "the free move");
    }

    /// B2-H6-1 witness — the powder burst spends the FULL C# draw set. The
    /// pre-fix count-only body rolled ZERO for 10/11/463 (and 50 for 1051),
    /// so this fails on the old code. Each `Dust.NewDust` draws pos.X, pos.Y,
    /// vel.X, vel.Y, frame.Y, scale (`Dust.cs:177-197`) = 6 per body.
    #[test]
    fn b2_h6_1_powder_burst_draws_and_types() {
        for (kind, dust_type, count) in [
            (PURIFICATION_POWDER, 20, 30),
            (VILE_POWDER, 21, 30),
            (VICIOUS_POWDER, 231, 30),
            (FERTILIZER, 0, 40),
        ] {
            let mut p = proj(kind);
            let mut w = world();
            let mut rng = census();
            let dust = run(&mut p, &mut w, &mut rng);
            assert_eq!(rng.ranges.len(), count * 6, "{kind}: {count} × 6 internals");
            let typed: Vec<i32> = dust
                .slots()
                .iter()
                .filter(|d| d.active)
                .map(|d| d.dust_type)
                .collect();
            assert_eq!(typed.len(), count, "{kind}: body count");
            assert!(typed.iter().all(|&t| t == dust_type), "{kind}: type {dust_type}");
        }
    }

    /// B2-H6-1 witness — the 1051's per-dust `Next(3)` pick leads the six
    /// internals per body: 50 × 7 = 350 (the pre-fix body spent 50).
    #[test]
    fn b2_h6_1_super_fertilizer_burst_is_350() {
        let mut p = proj(SUPER_FERTILIZER);
        let mut w = world();
        let mut rng = census();
        let dust = run(&mut p, &mut w, &mut rng);
        assert_eq!(rng.ranges.len(), 350, "50 × (pick + 6 internals)");
        assert_eq!(rng.ranges[0], (0, 3), "the pick leads each dust");
        let typed: Vec<i32> = dust
            .slots()
            .iter()
            .filter(|d| d.active)
            .map(|d| d.dust_type)
            .collect();
        assert_eq!(typed.len(), 50);
        assert!(typed.iter().all(|&t| t == 309), "pick 0 → 309");
    }

    /// c18491 witness — `Projectile.cs:24360-24364`: the fertilizer pair's
    /// `flag3 = Main.netMode != 1`, so a client (netMode 1) skips the tile
    /// scan / sapling growth, while the single-player host runs it.
    #[test]
    fn c18491_fertilizer_client_skips_the_scan_and_growth() {
        let grow_client = |net_mode: u8| {
            let mut w = world();
            growable(&mut w);
            let mut p = proj(FERTILIZER);
            p.pos = Vec2::new(100.0 * 16.0, 48.0 * 16.0);
            p.ai[1] = 1.0; // past the one-shot burst
            let mut rng = UnifiedRandom::new(77);
            run_net(&mut p, &mut w, &mut rng, net_mode);
            w.tile(101, 49).unwrap().kind
        };
        assert_eq!(grow_client(1), 20, "client: the sapling is untouched");
        assert_eq!(grow_client(0), 5, "single-player: the sapling grows");
    }
}
