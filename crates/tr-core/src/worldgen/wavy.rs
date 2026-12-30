//! The Don't Starve ("the constant") passes — the seed's own generation
//! work (`WorldGen.cs`): the `WavyCaves` pass (`:12312-12353`, the only
//! seed that runs it) and the `LavaLayerCaverer` the Dungeon pass appends
//! for the Constant (`:14937-14940`, body `:74771-74907`).
//!
//! M5-SEED-1 seam: this module is the Constant's pass bodies; the pipeline
//! hooks live in `pipeline.rs` (`step_wavy_caves`, the vanilla "Wavy Caves"
//! slot, and `step_constant_lava_layer`, the vanilla Dungeon-tail call). A
//! classic world never reaches either body and draws nothing — the port's
//! classic draws stay byte-identical.
//!
//! The two anchors the C# reads from `Main`/`GenVars` come off the port's
//! own world state instead, and the two bodies carry the C#'s own guards,
//! so that the seeded behaviour is complete at the call sites. Two notes:
//!
//! - **The anchor rows are live.** The terrain fill step publishes
//!   `Main.worldSurface`/`Main.rockLayer` as `World.world_surface` /
//!   `World.rock_layer` (`pipeline.rs:2443-2445`, the C#
//!   `TerrainPass.cs:208-210`), and `gv.layers()` carries the same values, so
//!   both passes read the real layer anchors (this module's older claim that
//!   they still held the `World::new` defaults was fixed in a later wave).
//! - **`GenVars.waterLine` is the terrain step's post-walk line.** C# draws
//!   it after TerrainPass's head pair (`TerrainPass.cs:63,65`) and the
//!   per-column feature walk (`:88-205`): `:214` `(int)(Main.rockLayer +
//!   (double)Main.maxTilesY) / 2 + GenBase._random.Next(-100, 20)` with
//!   `GenBase._random => WorldGen.genRand` (`GenBase.cs:9`), stored as
//!   `GenVars.waterLine = num13` (`:238`), and `LavaLayerCaverer` reads it
//!   directly (`WorldGen.cs:74777-74779`). The port's terrain fill step
//!   draws and stores that same value as `gv.water_line`
//!   (`pipeline.rs:2829-2870`), and `pipeline.rs`'s
//!   `step_constant_lava_layer` hands it straight to
//!   [`lava_layer_caverer_at`], the single entry point.

use crate::seeds::SeedFlags;
use crate::tile::{FLAG_ACTIVE, LiquidKind};
use crate::world::World;
use super::noise::Rng;
use super::pipeline::{GenVars, Streams};
use super::{GenOptions, TILE_DIRT, TILE_ICE, TILE_SNOW, TILE_STONE};

// --- the id sets the LavaLayer sweep reads ----------------------------------

/// `Main.wallDungeon` (`Main.cs:10880-10892`) — the nine dungeon walls.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
/// `Main.tileDungeon` (`Main.cs:8278-8283`) — the six dungeon bricks: the
/// blue/green/pink 41/43/44 plus the ancient 677/678/679.
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`) — the bounds
/// test with a margin, the WavyCaverer's per-cell gate.
#[inline]
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.KillTile`'s generation-time strip (`WorldGen.cs:64145-64548`, the
/// `isGeneratingOrLoadingWorld → noItem` path): A06-0118 — the shared
/// [`super::surface::kill_tile_gen`] helper (breakability refusals, the
/// goodWorld 57 spread, the 481-483 cracked-brick cascade, the 51-on-wall-62
/// `Next(4)` draw, the clear with `ClearBlockPaintAndCoating()` /
/// `frameNumber(0)`, the `netMode != 1` liquid arms, the 419/`TruncatesWalls`
/// wall reframe and `type = 0` / `inActive(false)`), then the trailing 3×3
/// `SquareTileFrame` (`:64548`).
fn kill_tile_gen(world: &mut World, rng: &mut Rng, x: i32, y: i32, flags: SeedFlags) {
    if super::surface::kill_tile_gen(world, x, y, rng, flags) {
        crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    }
}

/// A `Main.tile[x, y].wall` read. An out-of-bounds cell is air, exactly like
/// the port's other safe reads (`Framing.GetTileSafely`), so it is no wall.
#[inline]
fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

/// A `Main.wallDungeon[Main.tile[x, y].wall]` read, same safe-read rule — so
/// the right-edge sweep below stops at the map edge where the C# would walk
/// off `Main.tile`.
#[inline]
fn dungeon_wall_at(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| WALL_DUNGEON.contains(&t.wall))
}

/// A `Main.tileDungeon[Main.tile[x, y].type]` read, same safe-read rule.
#[inline]
fn dungeon_tile_at(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| TILE_DUNGEON.contains(&t.kind))
}

/// `WorldGen.WavyCaves` (`WorldGen.cs:12312-12353`) — the Constant's cave
/// pass: `35 * (maxTilesX / 4200)^2` wavy caverers spread across the map from
/// left to right, each starting at a y at least 80 rows from the previous
/// one's. The `progress.Message` / `progress.Set` lines (`:12316`, `:12329`)
/// are UI only and have no port state.
pub(crate) fn wavy_caves(
    world: &mut World,
    _gv: &mut GenVars,
    streams: &mut Streams,
    opts: &GenOptions,
) {
    // The body's own guard (`:12314`): `!Skyblock.denyAllGeneration &&
    // dontStarveWorldGen` — the Constant (`WorldGen.dontStarveWorldGen`) on a
    // non-skyblock world (`SeedFlags::SKYBLOCK` models
    // `Skyblock.denyAllGeneration`, as in `lava_layer_caverer_at` below). The
    // pipeline seam gates the call the same way (`pipeline.rs`'s
    // `step_wavy_caves`), so a classic or skyblock world draws nothing either
    // way.
    if !opts.flags.contains(SeedFlags::DONT_STARVE) || opts.flags.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let mut rng = streams.pass_rng();
    // `num` / `num2` (`:12317-12322`): the caverer count from the width
    // factor, a remix Constant cutting it to a third.
    let factor = world.width as f64 / 4200.0;
    let mut count = (35.0 * factor * factor) as i32;
    if opts.flags.contains(SeedFlags::REMIX) {
        count /= 3;
    }
    // `WorldGen.genRand.Next((int)Main.worldSurface + 100, Main
    // .UnderworldLayer - 100)` (`:12330`, `:12339`) — `Main.worldSurface` is
    // published onto `World.world_surface` by the terrain fill step
    // (`pipeline.rs:2443-2445`); `UnderworldLayer` is `maxTilesY - 200`
    // (`Main.cs:3000`).
    let (low, high) = ((world.world_surface as i32) + 100, world.height - 200 - 100);
    // `num3` / `num4` (`:12324-12325`): the previous caverer's y — zero, so
    // the first is only re-rolled when it lands within 80 of row 0 — and
    // the 80-row separation.
    let mut last_y = 0;
    for i in 0..count {
        // `num5` (`:12328`): the pass's progress fraction, here only the
        // `startX` spread across the map.
        let fraction = i as f64 / (count - 1) as f64;
        // The 100-try rejection loop (`:12332-12340`).
        let mut y = rng.range(low, high);
        let mut tries = 0;
        while (y - last_y).abs() < 80 {
            tries += 1;
            if tries > 100 {
                break;
            }
            y = rng.range(low, high);
        }
        last_y = y;
        // `:12328` — `(int)((maxTilesX - 160) * (i / (count - 1)))`: when
        // count == 1 the fraction is NaN (0.0/0.0) and the C# unchecked cast
        // is int.MinValue, so startX is far off-world and the walker carves
        // nothing (it still runs and spends its own draws). Rust's saturating
        // cast would turn NaN into 0 and carve near x=80, so pin the
        // out-of-bounds start explicitly.
        let start_x = if count <= 1 {
            i32::MIN
        } else {
            80 + ((world.width - 80 * 2) as f64 * fraction) as i32
        };
        // The argument draws in the C#'s order (`:12346`): `Next(3, 6)`,
        // `NextDouble()`, `Next(300, 500)`. The C#'s `double
        // waveStrengthScalar` widens the int sum, so the cast lands here.
        let strength = (12 + rng.range(3, 6)) as f64;
        let percent = 0.25 + rng.next_f64();
        let steps = rng.range(300, 500);
        // The try/catch (`:12344-12350`) swallowed every throw; the walker
        // below is bounds-checked cell by cell instead, so it cannot throw.
        wavy_caverer(
            world,
            &mut rng,
            start_x,
            y,
            strength,
            percent,
            steps,
            -1,
            opts.flags,
        );
    }
}

/// `WorldGen.WavyCaverer` (`WorldGen.cs:77762-77818`): the Constant's wavy
/// walker — a sine-stepped y on a straight x march, the tunnel widening from
/// `num` to `num2` rows over the first `num4` steps, holding through the
/// middle span (where the wave amplitude/period jitter draws) and narrowing
/// back over the last `num4`. `type < 0` carves (`KillTile` at `:77813`),
/// which is the only arm `WavyCaves` uses — it is the walker's one call site
/// (`:12346`) and it always passes `-1`.
#[allow(clippy::too_many_arguments)]
fn wavy_caverer(
    world: &mut World,
    rng: &mut Rng,
    start_x: i32,
    start_y: i32,
    wave_strength_scalar: f64,
    wave_percent_scalar: f64,
    steps: i32,
    kind: i32,
    flags: SeedFlags,
) {
    let mut x = start_x as f64;
    let rightward = start_x > world.width / 2;
    let num = 2 + rng.range(0, 2);
    let num2 = 15 + rng.range(0, 11);
    let num3 = 1 + rng.range(0, 2);
    // `(int)Math.Ceiling((double)num2 / (double)num3)` (`:77772`).
    let num4 = (num2 as f64 / num3 as f64).ceil() as i32;
    let mut num5 = 1.0f64;
    let mut num6 = 1.0f64;
    // `(int)(-1.0 + NextDouble() * 3.0)` (`:77775`) — the -1 / 0 / 1 step.
    let num7 = (-1.0 + rng.next_f64() * 3.0) as i32;
    let mut num8 = num;
    let mut num9 = 0;
    for i in 0..steps {
        let opening = i < num4;
        let closing = i >= steps - num4;
        x += if rightward { -1.0 } else { 1.0 };
        if !opening && !closing {
            num9 += 1;
            num5 = (num5 + (-0.5 + rng.next_f64()) * 0.25).clamp(0.5, 2.0);
            num6 = (num6 + (-0.5 + rng.next_f64()) * 0.02).clamp(0.9, 1.1);
        }
        // `vector2D.Y = ...` (`:77789-77790`) — a full re-assignment from the
        // fixed start every step, so the walker's y never carries across steps.
        let mut y = start_y as f64
            + (num9 as f64 * 0.1 * num6 * wave_percent_scalar).sin() * num5 * wave_strength_scalar
            + (num9 * num7) as f64;
        let num10 = num8;
        if opening {
            num8 = (num8 + num3).min(num2);
        } else if closing {
            num8 = (num8 - num3).max(num);
        }
        // `vector2D.Y -= (num10 + num8) / 4` (`:77800`) — int division.
        y -= ((num10 + num8) / 4) as f64;
        for j in 0..num8 {
            let (px, py) = (x as i32, y as i32 + j);
            if !in_world(world, px, py, 20) {
                continue;
            }
            if kind >= 0 {
                // `PlaceTile(num11, num12, type, mute: true, forced: true)`
                // (`:77809`) — unreachable from the port (the only call site
                // passes `-1`); the activation shape stands in for the full
                // `PlaceTile` framing bookkeeping, which is recorded as a gap
                // rather than half-ported.
                if let Some(t) = world.tile_mut(px, py) {
                    t.kind = kind as u16;
                    t.flags |= FLAG_ACTIVE;
                }
            } else {
                kill_tile_gen(world, rng, px, py, flags);
            }
        }
    }
}

/// `WorldGen.LavaLayerCaverer` (`WorldGen.cs:74771-74907`) — the Dungeon
/// tail's horizontal lava caver, the Constant's dungeon cleanup: a wandering
/// two-to-eight-row band around the water line that kills its tiles, spills
/// lava into the gaps with a 1-in-15 roll, unifies the dungeon walls the band
/// crosses and fills lava into the wet column below them. `pipeline.rs`'s
/// `step_constant_lava_layer` passes the terrain step's `gv.water_line` into
/// this single entry point.
///
/// The corridor's `genRand` and the C# `GenVars.waterLine` are supplied by
/// the caller: `LavaLayerCaverer()`
/// (`WorldGen.cs:74771-74907`) runs inside the Dungeon pass
/// (`WorldGen.cs:14937-14940`), so its corridor draws continue that pass's
/// `genRand`, already advanced by `SetupDungeonDataVariables` and the whole
/// `MakeDungeon` walk (`pipeline.rs`'s `step_dungeon` parks the post-walk
/// stream in `GenVars.dungeon_tail_rng`). `water_line` is the Terrain step's
/// post-walk line (`TerrainPass.cs:214`, stored `:238`), the port's
/// `gv.water_line` (`pipeline.rs:2870`) — C# reads it directly at
/// `WorldGen.cs:74777-74779` (`GenVars.waterLine - 1`, `+ 1`, `- num3`).
pub(crate) fn lava_layer_caverer_at(
    world: &mut World,
    rng: &mut Rng,
    water_line: i32,
    opts: &GenOptions,
) {
    // The Dungeon-tail guard (`WorldGen.cs:14937-14940`): a Constant that is
    // not also the anniversary or remix world, nested inside the Dungeon
    // pass body's own `if (!Skyblock.denyAllGeneration)`. `pipeline.rs`'s
    // `step_constant_lava_layer` already skips the anniversary/remix pair;
    // the same negations (plus the skyblock nest — a skyblock world never
    // runs the Dungeon pass, so it never reaches the caverer) live here too
    // so a direct caller carries the C# condition.
    if !opts.flags.contains(SeedFlags::DONT_STARVE)
        || opts.flags.contains(SeedFlags::TENTH_ANNIVERSARY)
        || opts.flags.contains(SeedFlags::REMIX)
        || opts.flags.contains(SeedFlags::SKYBLOCK)
    {
        return;
    }
    // `num` / `num2` / `num3` (`:74773-74775`): the two-row minimum, the
    // half-width 8, the 30-row wander clamp.
    let (num, num2, num3) = (2, 8, 30);
    // `num5` / `num6` / `num7` (`:74777-74779`): the corridor's top and bottom
    // rows around the water line, and the wander centre `waterLine - 30`.
    let (mut top, mut bottom) = (water_line - 1, water_line + 1);
    let band = water_line - num3;
    let mut wander = band;
    // `num4` (`:74776`): the running wall id carried across columns, -1 when
    // none is carried.
    let mut carry_wall: i32 = -1;
    // `num9 = 10` and the `num9++` first line (`:74781-74784`): the first
    // column is 11 and the last is `maxTilesX - 10`.
    let mut x = 10;
    while x < world.width - 10 {
        x += 1;
        if rng.range(0, 4) == 0 {
            wander += rng.range(-4, 5);
            wander = wander.clamp(band - num3, band + num3);
        }
        if rng.range(0, 3) == 0 {
            top += rng.range(-4, 5);
            top = top.clamp(wander - num2, wander - num);
        }
        if rng.range(0, 3) == 0 {
            bottom += rng.range(-4, 5);
            bottom = bottom.clamp(wander + num, wander + num2);
        }
        // The corridor (`:74821-74829`): kill every tile of the band, and
        // spill a lava cell where the killed cell was bare and carries no
        // dungeon wall. The `&&` chain short-circuits, so the `Next(15)` is
        // drawn only on such a cell — and every killed cell is inactive
        // after its kill, so the live test is the wall.
        for i in top..=bottom {
            kill_tile_gen(world, rng, x, i, opts.flags);
            let bare = world
                .tile(x, i)
                .is_some_and(|t| !t.active() && !WALL_DUNGEON.contains(&t.wall));
            if bare && rng.range(0, 15) == 0 {
                if let Some(t) = world.tile_mut(x, i) {
                    t.liquid = 255;
                    t.set_liquid_kind(LiquidKind::Lava);
                }
            }
        }
        // The wall arm (`:74830-74860`): walk the padded column, carry the
        // first dungeon wall's id sideways across the corridor's rows, and
        // blank a wall that borders open rock or a dungeon brick.
        let mut corridor_open = true;
        for j in top - 1..=bottom + 1 {
            if !dungeon_wall_at(world, x, j) {
                continue;
            }
            if j > top && j < bottom {
                corridor_open = false;
            }
            let (top_wall, bottom_wall) = (wall_at(world, x, top), wall_at(world, x, bottom));
            if dungeon_wall_at(world, x, top) && top_wall == bottom_wall {
                carry_wall = top_wall as i32;
            }
            if carry_wall < 0 {
                carry_wall = wall_at(world, x, j) as i32;
            } else if let Some(t) = world.tile_mut(x, j) {
                t.wall = carry_wall as u16;
            }
            let above_bare =
                !dungeon_wall_at(world, x, top - 2) && !dungeon_tile_at(world, x, top - 2);
            let below_bare =
                !dungeon_wall_at(world, x, bottom + 2) && !dungeon_tile_at(world, x, bottom + 3);
            if above_bare || below_bare {
                if let Some(t) = world.tile_mut(x, j) {
                    t.wall = 0;
                }
            }
        }
        if corridor_open {
            carry_wall = -1;
        }
        // The column tail (`:74861-74875`): every cell of the column below
        // the corridor to the pre-underworld row turns its liquid into lava,
        // the thin ice 161 becomes stone 1 and the snow block 147 becomes
        // dirt 0 — each an independent `if`, in the C#'s order.
        for k in top..world.height - 50 {
            if let Some(t) = world.tile_mut(x, k) {
                if !WALL_DUNGEON.contains(&t.wall) && t.liquid > 0 {
                    t.set_liquid_kind(LiquidKind::Lava);
                }
                if t.kind == TILE_ICE {
                    t.kind = TILE_STONE;
                }
                if t.kind == TILE_SNOW {
                    t.kind = TILE_DIRT;
                }
            }
        }
    }
    // The right-side fill (`:74877-74906`): for every dungeon wall in the
    // band, walk right to the next dungeon wall within 20 columns and fill
    // the gap between with the first wall's id.
    for l in 10..world.width - 10 {
        for m in (band - num3 - 10)..(band + num3 + 10) {
            if !dungeon_wall_at(world, l, m) {
                continue;
            }
            let source = wall_at(world, l, m);
            let mut end = l + 20;
            for n in l + 1..=end {
                if dungeon_wall_at(world, n, m) {
                    end = n;
                    break;
                }
            }
            if !dungeon_wall_at(world, end, m) {
                continue;
            }
            for n in l..=end {
                if !dungeon_wall_at(world, n, m) {
                    if let Some(t) = world.tile_mut(n, m) {
                        t.wall = source;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE};

    const CONSTANT: u16 = SeedFlags::DONT_STARVE;

    /// A world of solid stone with the `World::new` layer anchors — both
    /// bodies carve, so every cell starts active.
    fn stone(width: i32, height: i32) -> World {
        let mut world = World::new("constant".into(), width, height);
        for t in &mut world.tiles {
            t.kind = TILE_STONE;
            t.flags |= FLAG_ACTIVE;
        }
        world
    }

    fn opts(flags: u16) -> GenOptions {
        GenOptions {
            flags: SeedFlags::from(flags),
            ..Default::default()
        }
    }

    fn carved(world: &World) -> usize {
        world.tiles.iter().filter(|t| !t.active()).count()
    }

    /// The Constant's Wavy Caves carve the underground: the width factor's
    /// caverer count, the 100-try y rejection and the walker's own
    /// widening/narrowing spans land as carved (inactive) air, all inside the
    /// `InWorld` 20-fluff margin the walker gates on — and a classic world
    /// draws nothing (the body's own guard, mirroring `:12314`).
    #[test]
    fn wavy_caves_carves_only_for_the_constant() {
        // 2100x700: the width factor `35 * (2100/4200)^2 = 8` caverers and
        // the window `worldSurface + 100 = 275 .. height - 300 = 400`.
        let (w, h) = (2100, 700);
        let seed = 0xC0FFEE;
        let mut constant = stone(w, h);
        wavy_caves(
            &mut constant,
            &mut GenVars::default(),
            &mut Streams::new(seed),
            &opts(CONSTANT),
        );
        // The per-pass stream is seed-keyed: a replay is byte-identical.
        let mut replay = stone(w, h);
        wavy_caves(
            &mut replay,
            &mut GenVars::default(),
            &mut Streams::new(seed),
            &opts(CONSTANT),
        );
        assert_eq!(
            super::super::world_hash::world_hash(&constant),
            super::super::world_hash::world_hash(&replay),
            "the Constant's wavy caves are deterministic"
        );

        let carved_cells = carved(&constant);
        assert!(carved_cells > 0, "the Constant carves wavy tunnels");
        // Every carved cell is inside the `InWorld(x, y, 20)` margin.
        for y in 0..h {
            for x in 0..w {
                if !constant.tiles[constant.index(x, y)].active() {
                    assert!(
                        x >= 20 && x < w - 20 && y >= 20 && y < h - 20,
                        "carve at ({x}, {y}) is outside the InWorld margin"
                    );
                }
            }
        }

        // The classic half: the body's guard returns before any draw, so the
        // world is untouched (the pipeline seam gates the call the same way).
        let mut classic = stone(w, h);
        wavy_caves(
            &mut classic,
            &mut GenVars::default(),
            &mut Streams::new(seed),
            &opts(0),
        );
        assert_eq!(carved(&classic), 0, "a classic world draws no wavy caves");

        // A skyblock Constant: `!Skyblock.denyAllGeneration` is false
        // (`:12314`), so the pass draws nothing.
        let mut skyblock = stone(w, h);
        wavy_caves(
            &mut skyblock,
            &mut GenVars::default(),
            &mut Streams::new(seed),
            &opts(CONSTANT | SeedFlags::SKYBLOCK),
        );
        assert_eq!(carved(&skyblock), 0, "a skyblock world draws no wavy caves");
    }

    /// A5 C1149 — `WavyCaves` at count == 1 (`WorldGen.cs:12328`): the C#
    /// `0.0 / 0.0` fraction is NaN whose unchecked `(int)` cast is
    /// int.MinValue, so startX is off-world and the walker carves nothing.
    /// Sub-vanilla Constant widths 710..1003 hit this; the port must not carve
    /// a cave near x=80 (and shift the RNG/kill_tile_gen stream).
    #[test]
    fn a5_c1149_wavy_caves_single_caverer_carves_nothing() {
        // 35 * (800/4200)^2 == 1.269... -> count == 1.
        let (w, h) = (800, 700);
        let mut world = stone(w, h);
        wavy_caves(
            &mut world,
            &mut GenVars::default(),
            &mut Streams::new(0xC0FFEE),
            &opts(CONSTANT),
        );
        assert_eq!(carved(&world), 0, "count == 1 casts NaN to an off-world startX");
        // Remix divides the count by 3: 35 * (1500/4200)^2 == 4.46 -> 4 / 3 == 1.
        let (rw, rh) = (1500, 700);
        let mut remix = stone(rw, rh);
        wavy_caves(
            &mut remix,
            &mut GenVars::default(),
            &mut Streams::new(0xC0FFEE),
            &opts(CONSTANT | SeedFlags::REMIX),
        );
        assert_eq!(carved(&remix), 0, "remix count == 1 also carves nothing");
        // Control: count == 2 (width 1100 -> 35*(1100/4200)^2 == 2.40) carves.
        let (cw, ch) = (1100, 700);
        let mut control = stone(cw, ch);
        wavy_caves(
            &mut control,
            &mut GenVars::default(),
            &mut Streams::new(0xC0FFEE),
            &opts(CONSTANT),
        );
        assert!(carved(&control) > 0, "count >= 2 still carves its caverers");
    }

    /// The Constant's LavaLayerCaverer cuts the two-row band around the
    /// supplied `GenVars.waterLine` (`TerrainPass.cs:214`, stored `:238`;
    /// the C# reads it at `WorldGen.cs:74777-74779`) — a contiguous span in
    /// every column of the sweep, lava spilling into the gaps, the column
    /// tail turning the wet cells and the thin ice below the band into lava
    /// and stone — and the anniversary/remix variants of the Constant draw
    /// nothing (`WorldGen.cs:14937-14940`), as does a skyblock world (the
    /// Dungeon pass body's own `!Skyblock.denyAllGeneration` nest).
    #[test]
    fn lava_layer_caverer_cuts_the_two_row_band() {
        let (w, h) = (400, 600);
        let seed = 0x5EED;
        // `GenVars.waterLine` from the terrain step (`TerrainPass.cs:214`).
        let line = 250;

        let mut world = stone(w, h);
        // A wet cell well below the corridor and ice/snow cells the column
        // tail converts (`:74861-74875`), plus an ice cell far above the band
        // that no arm reaches.
        let (ice_below, snow_below, wet, ice_above) = (h - 100, h - 90, line + 50, 5);
        for &(x, y) in &[
            (200, ice_below),
            (210, snow_below),
            (220, wet),
            (230, ice_above),
        ] {
            let i = world.index(x, y);
            world.tiles[i].kind = if y == snow_below {
                TILE_SNOW
            } else {
                TILE_ICE
            };
            if y == wet {
                world.tiles[i].flags &= !FLAG_ACTIVE;
                world.tiles[i].liquid = 100;
            }
        }
        let mut rng = Streams::new(seed).pass_rng();
        lava_layer_caverer_at(&mut world, &mut rng, line, &opts(CONSTANT));

        // Determinism: the corridor reads only the supplied RNG stream.
        let mut replay = stone(w, h);
        for &(x, y) in &[
            (200, ice_below),
            (210, snow_below),
            (220, wet),
            (230, ice_above),
        ] {
            let i = replay.index(x, y);
            replay.tiles[i].kind = if y == snow_below {
                TILE_SNOW
            } else {
                TILE_ICE
            };
            if y == wet {
                replay.tiles[i].flags &= !FLAG_ACTIVE;
                replay.tiles[i].liquid = 100;
            }
        }
        let mut rng = Streams::new(seed).pass_rng();
        lava_layer_caverer_at(&mut replay, &mut rng, line, &opts(CONSTANT));
        assert_eq!(
            super::super::world_hash::world_hash(&world),
            super::super::world_hash::world_hash(&replay),
            "the Constant's lava caver is deterministic"
        );

        // Every swept column carries at most one contiguous carved run — the
        // C#'s single `for (i = num5; i <= num6; i++)` corridor. A run can be
        // empty: `top`'s and `bottom`'s draws are independent, so a far
        // wander can leave `top > bottom` and the C# carves nothing either.
        // The span has no tight bound above 3 (the untouched
        // `waterLine - 1 .. waterLine + 1` opening): each endpoint is clamped
        // to its own window only on its own draw (`:74797-74820`), so a
        // wander moving between two draws stretches the corridor up to the
        // full `wander ± 30 ± 8` reach.
        for x in 11..=w - 10 {
            let mut runs = 0;
            let mut rows = 0;
            let mut seen = false;
            for y in (line - 70)..(line + 10) {
                if !world.tiles[world.index(x, y)].active() {
                    if !seen {
                        runs += 1;
                    }
                    seen = true;
                    rows += 1;
                } else {
                    seen = false;
                }
            }
            assert!(runs <= 1, "column {x} has {runs} carved runs");
            if runs == 1 {
                // `top`/`bottom` are independent draws; a `bottom == top + 1`
                // corridor is 2 rows, which is legal (`for i = top; i <= bottom`).
                assert!(
                    (1..=77).contains(&rows),
                    "column {x} carved {rows} rows outside the 1..=77 corridor"
                );
            }
        }

        // The 1-in-15 lava spill (`:74824`) fills some gaps of the band.
        let lava = world
            .tiles
            .iter()
            .filter(|t| t.liquid == 255 && t.liquid_kind() == LiquidKind::Lava)
            .count();
        assert!(lava > 0, "the corridor spills lava");

        // The column tail (`:74861-74875`): the wet cell below the corridor
        // keeps its amount and turns lava, the ice turns stone, the snow
        // turns dirt, and the ice above the band is untouched.
        let at = |x: i32, y: i32| world.tiles[world.index(x, y)];
        assert_eq!(at(220, wet).liquid, 100, "the spill keeps the amount");
        assert_eq!(
            at(220, wet).liquid_kind(),
            LiquidKind::Lava,
            "the wet cell below the corridor turns lava"
        );
        assert_eq!(at(200, ice_below).kind, TILE_STONE, "thin ice → stone");
        assert_eq!(at(210, snow_below).kind, TILE_DIRT, "snow block → dirt");
        assert_eq!(at(230, ice_above).kind, TILE_ICE, "the ice above the band survives");

        // The call-site guard (`WorldGen.cs:14937-14940` + the skyblock
        // nest): a Constant that is also the anniversary or remix world does
        // not run the caver, and neither does a skyblock Constant (256).
        for flags in [CONSTANT | 8, CONSTANT | 32, CONSTANT | 256] {
            let mut other = stone(w, h);
            let mut rng = Streams::new(seed).pass_rng();
            lava_layer_caverer_at(&mut other, &mut rng, line, &opts(flags));
            assert_eq!(carved(&other), 0, "flags {flags} draw no lava caver");
        }
        // A classic world is untouched.
        let mut classic = stone(w, h);
        let mut rng = Streams::new(seed).pass_rng();
        lava_layer_caverer_at(&mut classic, &mut rng, line, &opts(0));
        assert_eq!(carved(&classic), 0, "a classic world draws no lava caver");
    }

    /// `lava_layer_caverer_at` centres the corridor on the supplied
    /// `GenVars.waterLine` (`TerrainPass.cs:214`, stored `:238`;
    /// `WorldGen.cs:74777-74779` reads the static directly) and never
    /// re-draws it: two different lines on the same stone world carve bands
    /// around their own line, and the corridor RNG stream starts at its
    /// first `genRand.Next(4)` draw either way (same map for the same
    /// stream, different position for a different line).
    #[test]
    fn lava_layer_caverer_at_uses_the_supplied_water_line() {
        let (w, h) = (400, 600);
        let seed = 0xA11CE;
        let mut carved_at = Vec::new();
        for line in [150, 400] {
            let mut world = stone(w, h);
            let mut rng = Streams::new(seed).pass_rng();
            lava_layer_caverer_at(&mut world, &mut rng, line, &opts(CONSTANT));
            let cells = carved(&world);
            carved_at.push(cells);
            assert!(cells > 0, "line {line}: the corridor carves");
            for y in 0..h {
                for x in 0..w {
                    if !world.tiles[world.index(x, y)].active() {
                        // The corridor reaches `waterLine - 68 .. waterLine + 8`
                        // (`wander` in `waterLine - 60 .. waterLine`, `top` in
                        // `wander - 8 .. wander - 2` or the initial `- 1`,
                        // `bottom` in `wander + 2 .. wander + 8` or `+ 1`).
                        assert!(
                            (line - 80..=line + 80).contains(&y),
                            "line {line}: carve at ({x}, {y}) outside the corridor reach"
                        );
                    }
                }
            }
        }
        // The same seed draws the same corridor shape either way (the line
        // only shifts it), so the carved counts agree.
        assert_eq!(carved_at[0], carved_at[1], "same seed, same corridor shape");
    }

    /// `kill_tile_gen` mirrors `WorldGen.KillTile`'s generation tail
    /// (`WorldGen.cs:64514-64548`): frames -1, the half-brick/slope/paint/
    /// coating/inActive clears, the hellstone-below-`UnderworldLayer` lava
    /// (`:64522-64526`) and the goodWorld-remix ice melt (`:64532-64536`).
    #[test]
    fn kill_tile_gen_mirrors_kill_tile_tail() {
        let (w, h) = (120, 400);
        let mut world = stone(w, h);
        // y > height - 200: below `Main.UnderworldLayer`.
        let (x, y) = (10, h - 150);
        {
            let idx = world.index(x, y);
            let t = &mut world.tiles[idx];
            t.kind = 58; // hellstone
            t.flags |= FLAG_HALF_BRICK | FLAG_INACTIVE | FLAG_FULLBRIGHT;
            t.set_slope(2);
            t.set_paint(7);
        }
        world.set_invisible_block(x, y, true);
        let mut rng = Streams::new(0x5EED).pass_rng();
        kill_tile_gen(&mut world, &mut rng, x, y, SeedFlags::from(CONSTANT));
        let t = world.tiles[world.index(x, y)];
        assert!(!t.active(), "the tile goes inactive");
        assert_eq!(t.kind, 0, "type cleared");
        assert_eq!((t.frame_x, t.frame_y), (-1, -1), "frames reset to -1");
        assert!(!t.half_brick(), "halfBrick cleared");
        assert_eq!(t.slope(), 0, "slope cleared");
        assert_eq!(t.paint(), 0, "paint cleared");
        assert!(!t.fullbright_block(), "Glow coating cleared");
        assert!(!world.invisible_block(x, y), "Echo coating cleared");
        assert!(!t.inactive(), "inActive cleared");
        assert_eq!(t.liquid, 128, "hellstone below the underworld line leaves lava");
        assert_eq!(t.liquid_kind(), LiquidKind::Lava);

        // The goodWorld+remix ice melt: pick a seed whose `Next(2)` is 0.
        let remix = SeedFlags::from(SeedFlags::FOR_THE_WORTHY | SeedFlags::REMIX);
        let mut seed = 1u64;
        let mut rng = loop {
            let mut probe = Streams::new(seed).pass_rng();
            if probe.range(0, 2) == 0 {
                break Streams::new(seed).pass_rng();
            }
            seed += 1;
        };
        let (ix, iy) = (20, 10);
        let idx = world.index(ix, iy);
        world.tiles[idx].kind = 147; // snow block
        kill_tile_gen(&mut world, &mut rng, ix, iy, remix);
        let t = world.tiles[world.index(ix, iy)];
        assert_eq!((t.liquid, t.liquid_kind()), (64, LiquidKind::Water));
    }

    /// A06-0118: the WavyCaves/LavaLayer `kill_tile_gen` now shares the full
    /// gen-time `KillTile` tail: the 481-483 cascade (`WorldGen.cs:64418-64480`)
    /// that the pass-local copy used to skip.
    #[test]
    fn a06_0118_kill_tile_gen_481_483_cascade() {
        let mut world = World::new("constant".into(), 80, 80);
        for (x, y, kind) in [(40, 40, 481u16), (39, 40, 483)] {
            let idx = world.index(x, y);
            world.tiles[idx].kind = kind;
            world.tiles[idx].flags |= FLAG_ACTIVE;
        }
        let mut seed = 1u64;
        let mut rng = loop {
            let mut probe = Streams::new(seed).pass_rng();
            if probe.next_max(6) == 0 {
                break Streams::new(seed).pass_rng();
            }
            seed += 1;
        };
        kill_tile_gen(&mut world, &mut rng, 40, 40, SeedFlags::from(CONSTANT));
        assert!(!world.tile(40, 40).unwrap().active(), "the outer brick dies");
        let left = world.tile(39, 40).unwrap();
        assert!(
            !left.active() && left.kind == 0,
            "the cascade killed the left brick"
        );
    }
}
