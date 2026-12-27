//! The Lihzahrd temple — the M5-BIOME phase-6 seam (the faithful
//! `LihzahrdTemple` placement search, `WorldGen.cs:15922-16015`) plus the
//! M5-TEMPLE interior port: the room walk and the brick generation
//! (`makeTemple`, `WorldGen.cs:33751-34611` + `makeTemple_GenerateBricks`,
//! `:34613-34686`), the jitter carve, the corridors, the shaft + door, the
//! cleaner/widen sweeps, the
//! altar publication, the spikes, `templePart2` (`:34853-35061`) and the
//! `LihzahrdAltar` re-write (`:22141-22159`).
//!
//! The C# temple (`makeTemple`, `WorldGen.cs:33751-34611`): the brick shell
//! (the Lihzahrd brick 226, the walls 87 unsafe / 112 safe) buried in the
//! jungle cavern below the rock layer, the interior rooms carved, the altar
//! (237) in the main room, the dart traps (137) in the walls, the chests.
//!
//! W4-g43 (the temple residuals round): the room-content/trap/altar
//! placement fidelity re-verified against the C# — the painting rides
//! `Place3x3Wall`'s 36-fold (`:44692-44730`, NOT `Place3x3`), the trap
//! colour draw is unconditional with the wire overrides after
//! (`:8466-8478`, `:8538-8550`), the trap/plate writes carry the PlaceTile
//! pre-Clear + `SquareTileFrame` tails (`:60070-60073`, `:60852-60858`),
//! the plate placement gates on `SolidTile2` + the boulder floor
//! (`Place1x1`, `:45626-45673`), the pound gate is the full `CanPoundTile`
//! (`:82204-82252`), the buried-chest scan refuses shimmer liquid / the
//! remix deep band / boulders (`:36361-36364`, `:58404-58407`), the altar
//! re-write keeps the stored wall/liquid/paint and clears the base row's
//! half-brick (`:22141-22149`), the fallback carve is active-only
//! (`:34406`), and the actuallyNoTraps / dualDungeons trap arms land
//! (`:8351-8354`, `:8442-8446`). The drunk/FTW/remix seed branches
//! (room counts, spike budgets, placement search) are W4-d108's scope;
//! the chest loot draws are M5-CHEST-gen's.
//!
//! What publishes state: the bounds `t_left/t_right/t_top/t_bottom` = the
//! room-union ± 10 (the C# publishes the filled extent ± 10,
//! `WorldGen.cs:34138-34167`, published `:34606-34610`), `t_rooms` = the final
//! walk count (`:34610`) and the altar anchor `l_altar_x/l_altar_y` = the 3×2
//! altar's top-left (`:34369-34370`, hand-built fallback `:34409-34410`) —
//! the fields `LihzahrdTemplePart2` (`:17823`) and `LihzahrdAltar`
//! (`:22130`) consume.
//!
//! Deviations (ANALYSIS "Lihzahrd temple (M1.4-WGEN-6)" + "The temple
//! residuals (W4-g43)"): the Plantera-gate (the altar needs the Plantera
//! downed to interact) waits for M5-HARDFORCE; the trap wiring arms ride
//! the wiring engine (the traps 137 are the case-137 variants the wiring
//! trip fires).

use super::pipeline::TempleBounds;
use crate::tiledata as td;
use crate::tile::{FLAG_ACTIVE, FLAG_LIQUID_LAVA, Tile};
use crate::world::World;

pub(crate) const TILE_TEMPLE_BRICK: u16 = 226;
pub(crate) const TILE_ALTAR: u16 = 237;
pub(crate) const WALL_TEMPLE_UNSAFE: u16 = 87;
pub(crate) const WALL_TEMPLE: u16 = 112;

/// The vanilla `DungeonSide.Right` (`WorldBuilding/DungeonSide.cs:13-15` —
/// Left −1 / None 0 / Right 1). The search derives the world's dungeon side
/// from `dungeon_x` (`if dungeon_x > width/2 { 1 } else { -1 }`, the same test
/// `pipeline.rs` uses), so the `-dungeonSide` multiplier puts the jungle (the
/// temple's host) on the dungeon-opposite side.
const DUNGEON_SIDE_RIGHT: i32 = 1;

/// The faithful `LihzahrdTemple` placement search (`WorldGen.cs:15922-16015`):
/// per attempt sample `y` from `[rockLayerClamped, maxTilesY - 600)` and `x`
/// from the dungeon-opposite reach `((NextDouble() * num3 + 0.1) *
/// -dungeonSide + 0.5) * maxTilesX`, accept the first sample landing on
/// active jungle grass (tile 60), widen `num3` by 0.05 after every 1,000,000
/// failed attempts (capped 0.35 — `Math.Min` lands it exactly on 0.35, so the
/// `== 0.35` check fires on the next overflow) and give up to the fallback
/// position after 11 overflows at the cap. Returns the bury point
/// `makeTemple(x, y)` receives.
///
/// Deviations (the sub-vanilla valve, decision M5-BIOME #12's shape): when
/// `maxTilesY - 600 <= 0` the vanilla y band cannot exist in-world (vanilla's
/// smallest world is 4200×1200, where the band floor is 600) — every sample
/// would miss and the C# loop would spin its full ~13M-attempt termination
/// before falling through to the fallback below, so the port skips straight
/// to it. The valve applies to the remix branch too (W4-d108): a sub-vanilla
/// remix world takes the remix fallback arm directly.
///
/// The remix branch (`:15941-15980`, W4-d108 / M5-SEED) is gated on
/// `remixWorldGen && !SecretSeed.noSurface.Enabled` (the port's
/// `MicroSeedFlags::NO_SURFACE` bit): the x draw re-rolls into the surface
/// band (not-the-bees: the C#'s `dungeonSide < Right` ternary at `:15945` —
/// `Next(0.6·W, 0.8·W)` for a Left dungeon, `Next(0.2·W, 0.4·W)` for a Right
/// one; otherwise `[0.2·W, 0.8·W)` re-rolled out of the middle
/// `(0.4·W, 0.6·W)`), the y sample walks UP out of any active/walled cell
/// to the surface line (`:15955-15959`), and acceptance takes jungle grass
/// 60 OR mud 59 with no living wood 191 / dungeon brick in the 21×21 box
/// (`:15960-15980`), burying `10 + Next(10)` rows above the found cell.
#[cfg(test)]
pub(crate) fn find_temple_site(
    world: &World,
    dungeon_x: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> (i32, i32) {
    find_temple_site_with_dungeon_position(world, dungeon_x, dungeon_x, rock_layer, rng)
}

/// `find_temple_site` with the C# `generatingDungeonPositionX` passed
/// separately from the Reset `dungeonLocation` (`dungeon_x`, which still
/// selects the dungeon side). The `!found` fallback (`:16005`) mirrors the
/// dungeon with `generatingDungeonPositionX` (the DungeonCrawler topmost-room
/// centre / entrance-hall end, `DungeonCrawler.cs:419` / `:399-418`,
/// `LegacyEntranceDungeonHall.cs:367-368`; `GenVars::generating_dungeon_x`),
/// not the Reset column.
pub(crate) fn find_temple_site_with_dungeon_position(
    world: &World,
    dungeon_x: i32,
    generating_dungeon_x: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> (i32, i32) {
    // `:15941`: `remixWorldGen && !SecretSeed.noSurface.Enabled`.
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    // The C# `GenVars.CurrentDungeonGenVars.dungeonSide` (Left −1 / Right 1):
    // the dungeon's entrance x sits in the half it was rolled in.
    let dungeon_side = if dungeon_x > world.width / 2 {
        DUNGEON_SIDE_RIGHT
    } else {
        -DUNGEON_SIDE_RIGHT
    };
    let mut found = false;
    let mut site = (0, 0);
    // The sub-vanilla valve (see the doc comment): `num5 <= 0` means the
    // vanilla band `[(int)rockLayer, maxTilesY - 600)` has no in-world rows.
    if world.height - 600 > 0 {
        // `:15926-15929`: the widen-stage counter, the failed-attempt counter
        // and the x-reach factor.
        let mut num: i32 = 0;
        let mut num2: u64 = 0;
        let mut num3: f64 = 0.25;
        loop {
            // `:15933-15938`: the y band (recomputed per iteration in the C#;
            // `(int)Main.rockLayer` truncates like `as i32`, and `num4` is
            // clamped so `Next(num4, num5)` stays a valid 1-wide band).
            let num5 = world.height - 600;
            let mut num4 = rock_layer as i32;
            if num4 > num5 - 1 {
                num4 = num5 - 1;
            }
            // `:15939`: the y draw first, then the x fraction.
            let mut num6 = rng.range(num4, num5);
            // `:15940`: the x formula — `NextDouble()` then the
            // dungeon-opposite reach; the C# `(int)` cast truncates toward
            // zero like `as i32` (the value is positive: the reach is
            // [0.05·maxTilesX, 0.4·maxTilesX] for `dungeonSide == Right`).
            let mut num7 = (((rng.next_f64() * num3 + 0.1) * -(dungeon_side as f64) + 0.5)
                * world.width as f64) as i32;
            if remix {
                // `:15943-15954`: the remix x re-roll. The not-the-bees arm
                // picks `dungeonSide < Right ? [0.6·W, 0.8·W) : [0.2·W, 0.4·W)`
                // (the dungeon-opposite band); the plain remix arm re-rolls
                // out of the middle fifth-band.
                let w = world.width as f64;
                if world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES) {
                    num7 = if dungeon_side < DUNGEON_SIDE_RIGHT {
                        rng.range((w * 0.6) as i32, (w * 0.8) as i32)
                    } else {
                        rng.range((w * 0.2) as i32, (w * 0.4) as i32)
                    };
                } else {
                    num7 = rng.range((w * 0.2) as i32, (w * 0.8) as i32);
                    while (num7 as f64) > w * 0.4 && (num7 as f64) < w * 0.6 {
                        num7 = rng.range((w * 0.2) as i32, (w * 0.8) as i32);
                    }
                }
                // `:15955-15959`: walk UP out of any active/walled cell (or
                // below the surface line), then step one row back down. The
                // C# indexes raw `Main.tile` here; the port's out-of-world
                // read is air (the walk terminates at the map edge).
                while world.tile(num7, num6).is_some_and(|t| {
                    t.active() || t.wall > 0 || (num6 as f64) > world.world_surface - 5.0
                }) {
                    num6 -= 1;
                }
                num6 += 1;
                // `:15960-15980`: accept jungle grass 60 OR mud 59, provided
                // the ±10 box holds no living wood 191 and no dungeon brick.
                // A refusal falls through to the widening valve below (the
                // C# has no `continue` — the attempt counter still advances).
                if world
                    .tile(num7, num6)
                    .is_some_and(|t| t.active() && (t.kind == 60 || t.kind == 59))
                {
                    let mut flag2 = false;
                    for i in (num7 - 10)..=(num7 + 10) {
                        for j in (num6 - 10)..=(num6 + 10) {
                            // The C# reads `.type` without the active gate.
                            let Some(u) = world.tile(i, j) else {
                                continue;
                            };
                            if u.kind == 191 || TEMPLE_SEARCH_DUNGEON_BRICKS.contains(&u.kind) {
                                flag2 = true;
                            }
                        }
                    }
                    if !flag2 {
                        found = true;
                        // `:15977`: bury `10 + Next(10)` rows above the cell.
                        site = (num7, num6 - (10 + rng.range(0, 10)));
                        break;
                    }
                }
            } else if world
                .tile(num7, num6)
                .is_some_and(|t| t.active() && t.kind == 60)
            {
                // `:15983-15988`: accept the first active jungle-grass tile.
                found = true;
                site = (num7, num6);
                break;
            }
            // `:15989-16001`: the widening valve — the post-increment compare,
            // then `num3 = Math.Min(0.35, num3 + 0.05)` with the overflow
            // counter giving up after 11 stages at the cap.
            let old = num2;
            num2 += 1;
            if old > 1_000_000 {
                if num3 == 0.35 {
                    num += 1;
                    if num > 10 {
                        break;
                    }
                }
                num3 = (num3 + 0.05).min(0.35);
                num2 = 0;
            }
        }
    }
    if !found {
        // `:16004-16005`: the fallback — the dungeon-mirrored x
        // (`generatingDungeonPositionX`, the dungeon's final generating column,
        // `DungeonCrawler.cs:419` / `LegacyEntranceDungeonHall.cs:367-368`, not
        // the Reset `dungeonLocation`) and 100 rows below the rock layer.
        let mut x = world.width - generating_dungeon_x;
        let mut y = rock_layer as i32 + 100;
        if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            // `:16009`: BOTH arms of the C#'s notTheBees ternary compute the
            // same value (a dead copy) — `dungeonSide >= Right` picks
            // `0.3·maxTilesX`, else `0.7·maxTilesX`.
            x = if dungeon_side >= DUNGEON_SIDE_RIGHT {
                (world.width as f64 * 0.3) as i32
            } else {
                (world.width as f64 * 0.7) as i32
            };
            // `:16010`: the surface-100 row when the surface sits at 150+,
            // else a `Next(200, (int)rockLayer)` draw.
            y = if !(world.world_surface < 150.0) {
                world.world_surface as i32 - 100
            } else {
                rng.range(200, rock_layer as i32)
            };
        }
        site = (x, y);
    }
    site
}

/// The `Main.tileDungeon` set the remix search's 21×21 rejection box reads
/// (`Main.cs:8278-8283`): the blue/green/pink 41/43/44 and the ancient
/// 677/678/679 (the same six `finish_seeds::TILE_DUNGEON` carries).
const TEMPLE_SEARCH_DUNGEON_BRICKS: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// `WorldGen.InWorld(i, j, fluff)` (`WorldGen.cs:9640-9647`): the cell
/// plus `fluff` tiles of margin must sit inside the world.
pub(crate) fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// The C# `Rectangle` (`System.Drawing`): `x`/`y` the top-left, `w`/`h` the
/// size. `Right`/`Bottom` are exclusive ends (`x + w`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn right(&self) -> i32 {
        self.x + self.w
    }

    fn bottom(&self) -> i32 {
        self.y + self.h
    }

    /// `Rectangle.Intersects` — the half-open axis-aligned overlap test
    /// (edges touching do not count).
    fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// One walk room + the depth level the brick union groups it by — the C#'s
/// `array[i]` (the rect) with `array2[i]` (the depth, `WorldGen.cs:33875`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TempleRoom {
    pub rect: Rect,
    pub depth: i32,
}

/// The per-depth `DungeonBounds` slice (`DungeonBounds.cs:21-101`): the room
/// union at one depth level. `Inflate(amount)` (`:108-111`) moves all four
/// edges by `± amount` through the clamping setters (`:61`/`:73`/`:85`/`:97`,
/// `[10, maxTiles - 10]`); the port applies it at build time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `makeTemple`'s room walk (`WorldGen.cs:33774-33886`): `num2` rooms
/// (`Next((int)(scale*10), (int)(scale*16))`, `scale = maxTilesX / 4200`)
/// stepping sideways from the bury point, flipping the horizontal/vertical
/// stagger every `Next(1, 3)` rooms and drifting downward (`num19`, the ±100
/// ladder), each rect re-rolled until it misses every earlier room. The last
/// room (or the first one hitting the underworld ceiling) collapses to the
/// big altar room. Returns the rects with their depth levels — the
/// `makeTemple_GenerateBricks` (`WorldGen.cs:34613-34686`) input.
///
/// The per-pass `pass_rng` stream equals vanilla's per-pass `Main.rand`
/// (re-seeded `Main.rand = new UnifiedRandom(_seed)` before every pass,
/// `WorldGenerator.cs:499`; `genRand` is `Main.rand`, `WorldGen.cs:4349`) —
/// the draws inside follow the C# statement order 1:1.
///
/// The seed multipliers (`:33775-33786`, W4-d108 / M5-SEED): drunk ×3,
/// else for-the-worthy ×3, else remix ×2 — the if/else-if chain order (a
/// drunk+FTW world takes the FIRST ×3 once, not ×9). Draw-free: the
/// multiplier lands between the count draw and the direction draw.
pub(crate) fn make_temple_rooms(
    rng: &mut super::Rng,
    scale: f64,
    underworld_layer: i32,
    x: i32,
    y: i32,
    seeds: crate::seeds::SeedFlags,
) -> TempleWalk {
    // `:33774-33799`: the room count, the first direction and the flip
    // period. `num3` is the current direction; `num4` the per-room copy the
    // stagger flips.
    let mut num2 = rng.range((scale * 10.0) as i32, (scale * 16.0) as i32);
    // `:33775-33786`: the seed room-count multipliers, in the C#'s
    // else-if order.
    if seeds.contains(crate::seeds::SeedFlags::DRUNK) {
        num2 *= 3;
    } else if seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY) {
        num2 *= 3;
    } else if seeds.contains(crate::seeds::SeedFlags::REMIX) {
        num2 *= 2;
    }
    let mut num3 = if rng.range(0, 2) == 0 { -1 } else { 1 };
    let mut num4 = num3;
    let (mut num7, mut num8) = (x, y);
    let mut num9 = rng.range(1, 3);
    let mut num10 = 0;
    let mut num13 = 0;
    let start_dir = num3;
    let mut rooms: Vec<TempleRoom> = Vec::new();
    let mut i = 0;
    while i < num2 {
        num10 += 1;
        // `:33818` — `num19` is declared INSIDE the room loop (reset to -10
        // every room); the old port let it accumulate across rooms.
        let mut num19 = -10;
        let mut num14 = num4;
        let mut num15 = num7;
        let mut num16 = num8;
        let mut rect = Rect {
            x: num15,
            y: num16,
            w: 0,
            h: 0,
        };
        let mut flag = true;
        while flag {
            num15 = num7;
            num16 = num8;
            let mut num17 = rng.range(25, 50);
            let mut num18 = rng.range(20, 35);
            if num18 > num17 {
                num18 = num17;
            }
            // `:33830`: the underworld-ceiling test on the CURRENT position
            // (`UnderworldLayer` = maxTilesY - 200, passed in).
            let flag2 = num16 + 70 >= underworld_layer - 10;
            // `:33831-33842`: the last-room resize (the altar room).
            if i == num2 - 1 || flag2 {
                num2 = i + 1;
                num17 = rng.range(55, 65);
                num18 = rng.range(45, 50);
                if num18 > num17 {
                    num18 = num17;
                }
                num17 = (num17 as f64 * 1.6) as i32;
                num18 = (num18 as f64 * 1.35) as i32;
                num16 += rng.range(5, 10);
            }
            if num10 > num9 {
                num16 += rng.range(num18 + 1, num18 + 3) + num19;
                num15 += rng.range(-5, 6);
                // `:33848` — flip the CURRENT direction.
                num14 = num3 * -1;
            } else {
                num15 += (rng.range(num17 + 1, num17 + 3) + num19) * num14;
                num16 += rng.range(-5, 6);
            }
            flag = false;
            rect = Rect {
                x: num15 - num17 / 2,
                y: num16 - num18 / 2,
                w: num17,
                h: num18,
            };
            // `:33859`: the underworld trigger skips the intersection scan
            // (the big room overlaps everything by design).
            if flag2 {
                break;
            }
            // `:33863-33873`: the retry loop — every earlier rect, and the
            // 1/100 downward drift (`num19` walks-wide).
            for j in 0..i as usize {
                if rooms[j].rect.intersects(&rect) {
                    flag = true;
                }
                if rng.range(0, 100) == 0 {
                    num19 += 1;
                }
            }
        }
        // `:33875`: the last room of the walk carries depth + 1 (in practice
        // the shrink above already made `i == num2` unreachable — the C#
        // ternary stays verbatim).
        let depth = if i == num2 { num13 + 1 } else { num13 };
        if num10 > num9 {
            num9 += 1;
            num10 = 1;
            num13 += 1;
        }
        rooms.push(TempleRoom { rect, depth });
        num4 = num14;
        // `:33883` — the direction persists into the next room (the old port
        // kept flipping the initial direction, making later flips no-ops).
        num3 = num14;
        num7 = num15;
        num8 = num16;
        i += 1;
    }
    TempleWalk {
        rooms,
        start_dir,
        end_dir: num3,
    }
}

/// `makeTemple_GenerateBricks`'s first loop (`WorldGen.cs:34617-34636`): the
/// per-depth `DungeonBounds` unions — one level per depth value that occurs,
/// the null levels of the C#'s sparse array skipped. Every edge rides the
/// `DungeonBounds` setter clamp `[10, maxTiles - 10]` (`DungeonBounds.cs:61` /
/// `:73` / `:85` / `:97`) — the min/max union of clamped edges is the clamp
/// of the union, so applying it once is exact.
fn depth_bounds(rooms: &[TempleRoom], width: i32, height: i32) -> Vec<Option<Bounds>> {
    let max_x = (width - 10).max(10);
    let max_y = (height - 10).max(10);
    let clamp_x = |v: i32| v.clamp(10, max_x);
    let clamp_y = |v: i32| v.clamp(10, max_y);
    let mut levels: Vec<Option<Bounds>> = Vec::new();
    for room in rooms {
        let idx = room.depth as usize;
        if levels.len() <= idx {
            levels.resize(idx + 1, None);
        }
        let (left, top) = (clamp_x(room.rect.x), clamp_y(room.rect.y));
        let (right, bottom) = (clamp_x(room.rect.right()), clamp_y(room.rect.bottom()));
        levels[idx] = Some(match levels[idx] {
            // `DungeonBounds.SetBounds` (`DungeonBounds.cs:265-272`) for the
            // first room at the depth: the clamped setters, then
            // `CalculateHitbox` (`:326-338` — `if (Right <= Left) Right = Left
            // + 1; if (Bottom <= Top) Bottom = Top + 1;`, again through the
            // clamped setters). `UpdateBounds` (`:306-324`) for the rest only
            // raises, so no hitbox bump there.
            None => {
                let mut right = right;
                let mut bottom = bottom;
                if right <= left {
                    right = (left + 1).clamp(10, max_x);
                }
                if bottom <= top {
                    bottom = (top + 1).clamp(10, max_y);
                }
                Bounds {
                    left,
                    top,
                    right,
                    bottom,
                }
            }
            Some(prev) => Bounds {
                left: prev.left.min(left),
                top: prev.top.min(top),
                right: prev.right.max(right),
                bottom: prev.bottom.max(bottom),
            },
        });
    }
    levels
}

/// The brick write of the GenerateBricks family — the C#'s
/// `ClearEverything(); active(true); type = 226` (`WorldGen.cs:34656-34658`,
/// `:34754-34756`, the FillY/FillX bodies `:34800-34802` / `:34841-34843`):
/// everything resets, so the wall drops to 0.
fn clear_and_brick(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i] = Tile {
        kind: TILE_TEMPLE_BRICK,
        flags: FLAG_ACTIVE,
        ..Default::default()
    };
}

/// `makeTemple_GenerateBricks` (`WorldGen.cs:34613-34686`): the depth unions
/// inflated by 10, the brick fill over each union box, then the four
/// corner-to-corner `Line_StrictAngles` between every pair of levels
/// (bridging the depth stagger into one shell).
pub(crate) fn make_temple_generate_bricks(world: &mut World, rooms: &[TempleRoom]) {
    let max_x = (world.width - 10).max(10);
    let max_y = (world.height - 10).max(10);
    let levels: Vec<Bounds> = depth_bounds(rooms, world.width, world.height)
        .into_iter()
        .flatten()
        .map(|b| {
            // `DungeonBounds.Inflate(10)` (`DungeonBounds.cs:108-111`): the
            // shifted edges re-enter through the clamping setters
            // (`:61`/`:73`/`:85`/`:97`).
            let mut b = Bounds {
                left: (b.left - 10).clamp(10, max_x),
                top: (b.top - 10).clamp(10, max_y),
                right: (b.right + 10).clamp(10, max_x),
                bottom: (b.bottom + 10).clamp(10, max_y),
            };
            // `CalculateHitbox` (`DungeonBounds.cs:326-338`): a degenerate box
            // coerces to one cell, again through the clamped setters.
            if b.right <= b.left {
                b.right = (b.left + 1).clamp(10, max_x);
            }
            if b.bottom <= b.top {
                b.bottom = (b.top + 1).clamp(10, max_y);
            }
            b
        })
        .collect();
    for b in &levels {
        for k in b.left..=b.right {
            for l in b.top..=b.bottom {
                clear_and_brick(world, k, l);
            }
        }
    }
    for m in 0..levels.len() {
        let a = levels[m];
        for n in m + 1..levels.len() {
            let b = levels[n];
            generate_bricks_line_strict_angles(world, a.left, a.top, b.left, b.top, false, false);
            generate_bricks_line_strict_angles(world, a.right, a.top, b.right, b.top, true, false);
            generate_bricks_line_strict_angles(world, a.left, a.bottom, b.left, b.bottom, false, true);
            generate_bricks_line_strict_angles(
                world,
                a.right,
                a.bottom,
                b.right,
                b.bottom,
                true,
                true,
            );
        }
    }
}

/// `Vector2.Distance` (`WorldGen.cs:34696-34697`): the C# computes
/// `(float)Math.Sqrt((double)(dx*dx) + (double)(dy*dy))` — the products are
/// f32, the sum and sqrt f64, then cast back to f32.
fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    (f64::from(dx * dx) + f64::from(dy * dy)).sqrt() as f32
}

/// `makeTemple_GenerateBricks_Line_StrictAngles`
/// (`WorldGen.cs:34688-34728`): the 500-step L-corner staircase between the
/// two anchors, with the straight `_Line` fallback when the corner isn't
/// reached in time (or the anchors share an axis).
fn generate_bricks_line_strict_angles(
    world: &mut World,
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    fill_left: bool,
    fill_upwards: bool,
) {
    if start_x == end_x || start_y == end_y {
        generate_bricks_line(world, start_x, start_y, end_x, end_y, fill_left, fill_upwards);
        return;
    }
    // `:34695-34706`: the corner origin (the opposite corner in the fill
    // axes) and which endpoint walks to the other.
    let (ox, oy) = if fill_upwards {
        (end_x as f32, start_y as f32)
    } else {
        (start_x as f32, end_y as f32)
    };
    let (sx, sy) = (start_x as f32, start_y as f32);
    let (ex, ey) = (end_x as f32, end_y as f32);
    let (mut vector, mut vector2) = ((sx, sy), (ex, ey));
    if dist(ox, oy, ex, ey) > dist(ox, oy, sx, sy) {
        std::mem::swap(&mut vector, &mut vector2);
    }
    let mut vector3 = vector;
    // `:34705-34708`: the per-axis step sign (never 0 — the axes differ).
    let vector4 = (
        if vector2.0 > vector.0 { 1.0 } else { -1.0 },
        if vector2.1 > vector.1 { 1.0 } else { -1.0 },
    );
    let mut num3 = 500;
    while vector3.0 != vector2.0 && vector3.1 != vector2.1 {
        num3 -= 1;
        if num3 < 0 {
            break;
        }
        vector3.0 += vector4.0;
        vector3.1 += vector4.1;
    }
    if num3 < 0 {
        generate_bricks_line(world, start_x, start_y, end_x, end_y, fill_left, fill_upwards);
        return;
    }
    let (corner_x, corner_y) = (vector3.0 as i32, vector3.1 as i32);
    generate_bricks_line(world, start_x, start_y, corner_x, corner_y, fill_left, fill_upwards);
    generate_bricks_line(world, corner_x, corner_y, end_x, end_y, fill_left, fill_upwards);
}

/// `makeTemple_GenerateBricks_Line` (`WorldGen.cs:34730-34768`): the
/// normalized walk from start to end (the 2000-step cap), a brick at every
/// `Math.Round`'d step (banker's rounding), the FillY/FillX gap closers, and
/// the `InWorld(x, y, 5)` guard that ends the walk at the world edge.
fn generate_bricks_line(
    world: &mut World,
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    fill_left: bool,
    fill_upwards: bool,
) {
    let vector = (start_x as f32, start_y as f32);
    let vector2 = ((end_x as f32) - vector.0, (end_y as f32) - vector.1);
    if vector2 == (0.0, 0.0) {
        return;
    }
    // `:34738-34740`: `SafeNormalize(Vector2.UnitX)` — the delta is non-zero
    // here, so this is the plain normalize. XNA/FNA `Normalize` computes
    // `1f / (float)Math.Sqrt(X*X + Y*Y)` and multiplies both components (not
    // a divide); `Length()` is `(float)Math.Sqrt(X*X + Y*Y)` (f32 sum, f64
    // sqrt, f32 cast). `num2` is the unit step length.
    let num = f64::from(vector2.0 * vector2.0 + vector2.1 * vector2.1).sqrt() as f32;
    let inv = 1.0f32 / num;
    let vector3 = (vector2.0 * inv, vector2.1 * inv);
    let num2 = f64::from(vector3.0 * vector3.0 + vector3.1 * vector3.1).sqrt() as f32;
    let mut num3 = 2000;
    let mut last_x_adjusted = -1;
    let mut last_y_adjusted = -1;
    let mut at = vector;
    let mut remaining = num;
    while remaining > 0.0 {
        num3 -= 1;
        if num3 <= 0 {
            break;
        }
        let x4 = crate::damage::round_bankers(at.0 as f64) as i32;
        let y5 = crate::damage::round_bankers(at.1 as f64) as i32;
        if !in_world(world, x4, y5, 5) {
            break;
        }
        clear_and_brick(world, x4, y5);
        generate_bricks_line_fill_y(world, fill_upwards, last_x_adjusted, x4, y5);
        generate_bricks_line_fill_x(world, fill_left, last_y_adjusted, x4, y5);
        last_x_adjusted = x4;
        last_y_adjusted = y5;
        at.0 += vector3.0;
        at.1 += vector3.1;
        remaining -= num2;
    }
}

/// `makeTemple_GenerateBricks_Line_FillY` (`WorldGen.cs:34771-34809`): march
/// from the point to the next brick in the fill direction (300-step cap, the
/// 10-tile edge guard) and brick the gap.
fn generate_bricks_line_fill_y(
    world: &mut World,
    fill_upwards: bool,
    last_x_adjusted: i32,
    current_x: i32,
    current_y: i32,
) {
    if current_x == last_x_adjusted {
        return;
    }
    let step = if fill_upwards { -1 } else { 1 };
    // `:34781-34795`: the scan to the next brick.
    let mut scan = current_y + step;
    let mut num3 = 0;
    while !is_temple_brick(world, current_x, scan) {
        num3 += 1;
        scan += step;
        if world.tile(current_x, scan).is_none() || !in_world(world, current_x, scan, 5) {
            break;
        }
    }
    if num3 >= 300 || scan <= 10 || scan >= world.height - 10 {
        return;
    }
    // `:34796-34809`: the gap fill.
    let mut write = current_y + step;
    while !is_temple_brick(world, current_x, write) {
        clear_and_brick(world, current_x, write);
        write += step;
        if world.tile(current_x, write).is_none() || !in_world(world, current_x, write, 5) {
            break;
        }
    }
}

/// `makeTemple_GenerateBricks_Line_FillX` (`WorldGen.cs:34812-34850`): the
/// horizontal twin of `_FillY` — the `Main.maxTilesX - 10` edge guard.
fn generate_bricks_line_fill_x(
    world: &mut World,
    fill_left: bool,
    last_y_adjusted: i32,
    current_x: i32,
    current_y: i32,
) {
    if current_y == last_y_adjusted {
        return;
    }
    let step = if fill_left { -1 } else { 1 };
    let mut scan = current_x + step;
    let mut num3 = 0;
    while !is_temple_brick(world, scan, current_y) {
        num3 += 1;
        scan += step;
        if world.tile(scan, current_y).is_none() || !in_world(world, scan, current_y, 5) {
            break;
        }
    }
    if num3 >= 300 || scan <= 10 || scan >= world.width - 10 {
        return;
    }
    let mut write = current_x + step;
    while !is_temple_brick(world, write, current_y) {
        clear_and_brick(world, write, current_y);
        write += step;
        if world.tile(write, current_y).is_none() || !in_world(world, write, current_y, 5) {
            break;
        }
    }
}

/// The C#'s `tile.active() && tile.type == 226` test the Fill scans use
/// (`WorldGen.cs:34782` / `:34823`).
fn is_temple_brick(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && t.kind == TILE_TEMPLE_BRICK)
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) — no RNG. An
/// out-of-world index throws in the C# and the `catch` returns `false`; only
/// an in-range NULL slot reads `true` (`:70876-70879`), and the port's dense
/// array has no null slot, so its only `None` case is the OOB/throw analogue
/// and reads `false`. During `makeTemple` the C# `tileSolid` table sits at its
/// defaults (162 BreakableIce and 226 LihzahrdBrick both solid — nothing
/// before the temple pass toggles them, `Main.cs:7431` / `:10525`), which the port's
/// generated sets match; the temple-part-2 windows arrive with that pass.
fn solid_tile_at(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTile2(i, j)` (`WorldGen.cs:71253-71270`): the solid-only
/// twin (no `tileSolidTop` exclusion); an out-of-world cell is `false` (the C#
/// `catch`), only an in-range null slot reads solid. The body is the C#
/// `active && tileSolid && ((Platforms && (halfBrick || topSlope)) ||
/// slope == 0) && !halfBrick && !inActive` (`:71261`); the `!halfBrick` tail
/// cancels the `halfBrick` arm, leaving `slope == 0 || (Platforms &&
/// topSlope)` — a platform (19) with slope 1/2 reads solid, 3/4 not.
fn solid_tile2_at(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && t.top_slope()) || t.slope() == 0)
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// The C#'s `SolidOrSlopedTile(Tile, includePlatforms = false)`
/// (`WorldGen.cs:70745-70770`) reference form kept beside the live twin
/// `solid_or_sloped_p2` (no caller in this file): active,
/// `tileSolid`, not `tileSolidTop`, not `inActive` — no half-brick/slope term
/// (the `includePlatforms` alternative never fires: the temple floors are
/// brick).
fn solid_or_sloped(t: &Tile) -> bool {
    t.active()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// The temple carve — `active(false); wall = 87` (`WorldGen.cs:33978-33979` /
/// `:34037-34038`, and the corridor/shaft/cleaner bodies `:33717-33718`,
/// `:34247-34248`, `:34289-34290`, `:34310-34311`): the kind and frames stay
/// stored under the inactive flag, only the wall is written.
fn carve_cell(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags &= !FLAG_ACTIVE;
    t.wall = WALL_TEMPLE_UNSAFE;
}

/// The temple brick — `active(true); type = 226; liquid = 0; slope(0);
/// halfBrick(false)` (`WorldGen.cs:33903-33907`, `:33740-33744`,
/// `:34278-34283`): the wall is kept (unlike the GenerateBricks
/// `ClearEverything` write).
fn brick_cell(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.kind = TILE_TEMPLE_BRICK;
    t.flags |= FLAG_ACTIVE;
    t.liquid = 0;
    t.set_slope(0);
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
}

/// The walk result the shaft and corridor steps read besides the rooms: the
/// C#'s `num4` — the initial direction (`WorldGen.cs:33794`, never
/// reassigned in the walk, so the shaft can walk its opposite) — and `num3`
/// — the direction after the last room (`:33883`, the corridor door's
/// 0.2/0.8 width bias).
#[derive(Clone, Debug)]
pub(crate) struct TempleWalk {
    pub rooms: Vec<TempleRoom>,
    pub start_dir: i32,
    pub end_dir: i32,
}

/// `makeTemple`'s jitter carve (`WorldGen.cs:33899-34042`): every room is
/// brick-filled first, then its interior is carved by two sweeps — the
/// forward one and the reversed one over the same drifting edges — each
/// step re-rolling the four inset edges by ±1 on a 1/20 chance and clamping
/// them to the room and its centre, carving the cells inside the jittered
/// box with the unsafe wall (87).
fn carve_room_interiors(world: &mut World, rooms: &[TempleRoom], rng: &mut super::Rng) {
    for room in rooms {
        let r = room.rect;
        for l in r.x..r.right() {
            for m in r.y..r.bottom() {
                brick_cell(world, l, m);
            }
        }
        // `:33914-33917`: the inner inset by `Next(3, 8)` on each side.
        let x2 = r.x + rng.range(3, 8);
        let num20 = r.right() - rng.range(3, 8);
        let y2 = r.y + rng.range(3, 8);
        let num21 = r.bottom() - rng.range(3, 8);
        let (mut num22, mut num23) = (x2, num20);
        let (mut num24, mut num25) = (y2, num21);
        let num26 = (x2 + num20) / 2;
        let num27 = (y2 + num21) / 2;
        // `:33924-33982`: the forward sweep — n ascending, num28 ascending.
        for n in x2..num20 {
            for num28 in y2..num21 {
                if rng.range(0, 20) == 0 {
                    num24 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num25 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num22 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num23 += rng.range(-1, 2);
                }
                clamp_carve_edges(&mut num22, &mut num23, &mut num24, &mut num25, x2, num20, y2, num21, num26, num27);
                if n >= num22 && n < num23 && num28 >= num24 && num28 <= num25 {
                    carve_cell(world, n, num28);
                }
            }
        }
        // `:33983-34041`: the reversed sweep — num29 descending, num30
        // descending, the same four rolls and clamps over the same edges.
        let mut num29 = num21;
        while num29 > y2 {
            let mut num30 = num20;
            while num30 > x2 {
                if rng.range(0, 20) == 0 {
                    num24 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num25 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num22 += rng.range(-1, 2);
                }
                if rng.range(0, 20) == 0 {
                    num23 += rng.range(-1, 2);
                }
                clamp_carve_edges(&mut num22, &mut num23, &mut num24, &mut num25, x2, num20, y2, num21, num26, num27);
                if num30 >= num22 && num30 < num23 && num29 >= num24 && num29 <= num25 {
                    carve_cell(world, num30, num29);
                }
                num30 -= 1;
            }
            num29 -= 1;
        }
    }
}

/// The eight clamps of the carve sweeps (`WorldGen.cs:33944-33975` /
/// `:34003-34034`): the left/right edges stay between the inset and the
/// centre, the top/bottom between the inset and the centre.
#[allow(clippy::too_many_arguments)]
fn clamp_carve_edges(
    num22: &mut i32,
    num23: &mut i32,
    num24: &mut i32,
    num25: &mut i32,
    x2: i32,
    num20: i32,
    y2: i32,
    num21: i32,
    num26: i32,
    num27: i32,
) {
    if *num22 < x2 {
        *num22 = x2;
    }
    if *num23 > num20 {
        *num23 = num20;
    }
    if *num24 < y2 {
        *num24 = y2;
    }
    if *num25 > num21 {
        *num25 = num21;
    }
    if *num22 > num26 {
        *num22 = num26;
    }
    if *num23 < num26 {
        *num23 = num26;
    }
    if *num24 > num27 {
        *num24 = num27;
    }
    if *num25 < num27 {
        *num25 = num27;
    }
}

/// `WorldGen.templePather` (`WorldGen.cs:33685-33722`): up to `Next(5, 20)`
/// unit steps toward the destination, carving a `[x - Next(2, 5),
/// x + Next(2, 5))` square of unsafe wall at every step. Returns the
/// integer position the C#'s `Vector2D` carries (the path keeps double
/// coordinates; every value is integral).
fn temple_pather(
    world: &mut World,
    path: (i32, i32),
    dest_x: i32,
    dest_y: i32,
    rng: &mut super::Rng,
) -> (i32, i32) {
    let (mut num, mut num2) = path;
    let mut num3 = rng.range(5, 20);
    let num4 = rng.range(2, 5);
    while num3 > 0 && (num != dest_x || num2 != dest_y) {
        num3 -= 1;
        if num > dest_x {
            num -= 1;
        }
        if num < dest_x {
            num += 1;
        }
        if num2 > dest_y {
            num2 -= 1;
        }
        if num2 < dest_y {
            num2 += 1;
        }
        for i in (num - num4)..(num + num4) {
            for j in (num2 - num4)..(num2 + num4) {
                carve_cell(world, i, j);
            }
        }
    }
    (num, num2)
}

/// The C#'s `Vector2D`-valued path check (`WorldGen.cs:34067` / `:34116` /
/// `:34132`): the double compare collapses to the integer one (every value is
/// integral).
fn at_dest(path: (i32, i32), dest_x: i32, dest_y: i32) -> bool {
    path == (dest_x, dest_y)
}

/// `makeTemple`'s corridor loop (`WorldGen.cs:34044-34137`): from the bury
/// point, per room a random (or centre) target chased by `templePather`,
/// then a corridor to the next room's edge (the 0.2/0.8 width bias by
/// direction and relative x) or its midpoint. The room inset is ± 8
/// (`:34052-34055`).
fn temple_corridors(
    world: &mut World,
    walk: &TempleWalk,
    bury: (i32, i32),
    rng: &mut super::Rng,
) {
    let rooms = &walk.rooms;
    let num2 = rooms.len() as i32;
    let mut path = bury;
    for num31 in 0..num2 {
        let k = num31 as usize;
        // `:34052-34055`: the current room inset ± 8.
        let mut r2 = rooms[k].rect;
        r2.x += 8;
        r2.y += 8;
        r2.w -= 16;
        r2.h -= 16;
        let mut flag3 = true;
        while flag3 {
            let mut num32 = rng.range(r2.x, r2.right());
            let mut num33 = rng.range(r2.y, r2.bottom());
            if num31 == num2 - 1 {
                // `:34061-34064`: the last room's target is its centre ± 10.
                num32 = r2.x + r2.w / 2 + rng.range(-10, 10);
                num33 = r2.y + r2.h / 2 + rng.range(-10, 10);
            }
            path = temple_pather(world, path, num32, num33, rng);
            if at_dest(path, num32, num33) {
                flag3 = false;
            }
        }
        if num31 >= num2 - 1 {
            continue;
        }
        if rng.range(0, 3) != 0 {
            // `:34076-34121`: the next-room edge corridor.
            let num34 = (num31 + 1) as usize;
            if rooms[num34].rect.y >= rooms[k].rect.bottom() {
                r2.x = rooms[num34].rect.x;
                if num31 == 0 {
                    if walk.end_dir > 0 {
                        r2.x += (rooms[num34].rect.w as f64 * 0.8) as i32;
                    } else {
                        r2.x += (rooms[num34].rect.w as f64 * 0.2) as i32;
                    }
                } else if rooms[num34].rect.x < rooms[k].rect.x {
                    r2.x += (rooms[num34].rect.w as f64 * 0.2) as i32;
                } else {
                    r2.x += (rooms[num34].rect.w as f64 * 0.8) as i32;
                }
                r2.y = rooms[num34].rect.y;
            } else {
                r2.x = (rooms[k].rect.x + rooms[k].rect.w / 2
                    + rooms[num34].rect.x
                    + rooms[num34].rect.w / 2)
                    / 2;
                r2.y = (rooms[num34].rect.y as f64 + rooms[num34].rect.h as f64 * 0.8) as i32;
            }
            let (x3, y3) = (r2.x, r2.y);
            flag3 = true;
            while flag3 {
                let num35 = rng.range(x3 - 6, x3 + 7);
                let num36 = rng.range(y3 - 6, y3 + 7);
                path = temple_pather(world, path, num35, num36, rng);
                if at_dest(path, num35, num36) {
                    flag3 = false;
                }
            }
            continue;
        }
        // `:34123-34136`: the midpoint corridor (`Next(3) == 0`).
        let num37 = (num31 + 1) as usize;
        let num38 = (rooms[k].rect.x + rooms[k].rect.w / 2
            + rooms[num37].rect.x
            + rooms[num37].rect.w / 2)
            / 2;
        let num39 = (rooms[k].rect.y + rooms[k].rect.h / 2
            + rooms[num37].rect.y
            + rooms[num37].rect.h / 2)
            / 2;
        flag3 = true;
        while flag3 {
            let num40 = rng.range(num38 - 6, num38 + 7);
            let num41 = rng.range(num39 - 6, num39 + 7);
            path = temple_pather(world, path, num40, num41, rng);
            if at_dest(path, num40, num41) {
                flag3 = false;
            }
        }
    }
}

/// `WorldGen.outerTempled` (`WorldGen.cs:33725-33749`): if the cell is
/// already temple brick (active 226) or unsafe wall (87) it is left alone;
/// otherwise the first inactive cell with wall 87 in the ± 6 square is only
/// the *predicate* — the brick is written to the queried `(x, y)` cell
/// (the C# `i = x; j = y;`), sealing the outer terrain column against a nearby
/// carved cell.
fn outer_templed(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let here_active_brick = world.tiles[i].active() && world.tiles[i].kind == TILE_TEMPLE_BRICK;
    if here_active_brick || world.tiles[i].wall == WALL_TEMPLE_UNSAFE {
        return;
    }
    for i_x in (x - 6)..=(x + 6) {
        for j in (y - 6)..=(y + 6) {
            let Some(t) = world.tile(i_x, j) else {
                continue;
            };
            if !t.active() && t.wall == WALL_TEMPLE_UNSAFE {
                // `:33738-33739`: the C# reassigns the loop indices back to the
                // queried cell, so the brick goes on `(x, y)`, not the found
                // neighbour.
                brick_cell(world, x, y);
                return;
            }
        }
    }
}

/// The C#'s `num42..num45` bounds loop (`WorldGen.cs:34138-34167`): the union
/// of every non-empty room rect (all walk rects qualify). The caller inflates
/// it by ± 10 before the sweeps and publishes the inflated value.
fn temple_bounds(world: &World, rooms: &[TempleRoom]) -> Bounds {
    // `WorldGen.cs:34138-34141`: the C# seeds the four trackers with
    // `maxTilesX - 20` / `20` / `maxTilesY - 20` — a walk that rolls no room
    // (below the vanilla envelope) keeps those inverted defaults, and with
    // rooms the min/max union applies.
    let mut b = Bounds {
        left: world.width - 20,
        top: world.height - 20,
        right: 20,
        bottom: 20,
    };
    for room in rooms {
        // `WorldGen.cs:34144`: the C# only unions a room whose origin AND
        // extent are all nonzero (`X != 0 && Y != 0 && Width != 0 && Height != 0`).
        if room.rect.x == 0 || room.rect.y == 0 || room.rect.w == 0 || room.rect.h == 0 {
            continue;
        }
        b.left = b.left.min(room.rect.x);
        b.right = b.right.max(room.rect.right());
        b.top = b.top.min(room.rect.y);
        b.bottom = b.bottom.max(room.rect.bottom());
    }
    b
}

/// The four `outerTempled` sweeps (`WorldGen.cs:34169-34216`): two x-major
/// (ascending, then descending) and two y-major (ascending, then descending)
/// over the bounds — the order is the C#'s, the conversion site differs per
/// sweep direction.
fn outer_templed_sweeps(world: &mut World, b: Bounds) {
    for num48 in b.left..b.right {
        for num49 in b.top..b.bottom {
            outer_templed(world, num48, num49);
        }
    }
    let mut num50 = b.right;
    while num50 >= b.left {
        for num51 in b.top..b.bottom {
            outer_templed(world, num50, num51);
        }
        num50 -= 1;
    }
    for num52 in b.top..b.bottom {
        for num53 in b.left..b.right {
            outer_templed(world, num53, num52);
        }
    }
    let mut num54 = b.bottom;
    while num54 >= b.top {
        for num55 in b.left..b.right {
            outer_templed(world, num55, num54);
        }
        num54 -= 1;
    }
}

/// `WorldGen.PlaceTile`'s door branch (`WorldGen.cs:60440-60480`) +
/// `WorldGen.PlaceDoor` (`WorldGen.cs:32083-32113`): the anchor check (three
/// clear rows above or below, the solid frame at the far end) selects the
/// branch, then the three-row closed door (tile 10) writes
/// `frameY = 54 * (style % 36) + row * 18` and
/// `frameX = 54 * (style / 36) + Next(3) * 18` (the swing variant). The
/// Lihzahrd door is style 11 (frameY 594/612/630). `false` = refused — no
/// door (the vanilla no-anchor case).
pub(crate) fn place_temple_door(world: &mut World, x: i32, y: i32, style: i32, rng: &mut super::Rng) -> bool {
    let tile_solid_at = |world: &World, x: i32, y: i32| {
        world
            .tile(x, y)
            .is_some_and(|t| t.active() && td::TILE_SOLID.has(t.kind))
    };
    let clear = |world: &World, x: i32, y: i32| {
        !world.tile(x, y).is_some_and(|t| t.active())
    };
    // `:60466-60470`: the up branch — j-1/j-2 clear, j-3 solid.
    if clear(world, x, y - 1) && clear(world, x, y - 2) && tile_solid_at(world, x, y - 3) {
        let placed = place_door(world, x, y - 1, style, rng);
        // `:60469`: `PlaceTile` re-frames the doorway after `PlaceDoor`.
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        return placed;
    }
    // `:60473-60478`: the down branch — j+1/j+2 clear, j+3 solid.
    if clear(world, x, y + 1) && clear(world, x, y + 2) && tile_solid_at(world, x, y + 3) {
        let placed = place_door(world, x, y + 1, style, rng);
        // `:60478`: `PlaceTile` re-frames the doorway after `PlaceDoor`.
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        return placed;
    }
    false
}

/// `WorldGen.PlaceDoor` (`WorldGen.cs:32083-32113`): the three-row door
/// around its MIDDLE row (`y-1`/`y`/`y+1`); the anchor is the solid tile two
/// rows above and the solid floor two rows below (`:32091`), each row's
/// `frameX` rolling the swing.
fn place_door(world: &mut World, x: i32, y: i32, style: i32, rng: &mut super::Rng) -> bool {
    let num = style / 36;
    let num2 = style % 36;
    let num3 = 54 * num;
    let num4 = 54 * num2;
    // `WorldGen.cs:32091`: the top gate is `nactive()` (active && !inActive)
    // and the floor is `SolidTile` (excludes `tileSolidTop`, unlike `SolidTile2`).
    let anchored = world.tile(x, y - 2).is_some_and(|t| {
        t.active()
            && (t.flags & crate::tile::FLAG_INACTIVE) == 0
            && td::TILE_SOLID.has(t.kind)
    }) && solid_tile_at(world, x, y + 2);
    if !anchored {
        return false;
    }
    // `WorldGen.PlaceDoor` (`WorldGen.cs:32093-32104`): `j` is the MIDDLE
    // row — the three writes are `j-1`, `j`, `j+1` (frameY base, +18, +36).
    // Writing `j..j+2` here put the door one row low, so the follow-up
    // `SquareTileFrame` killed it (the "door never appears" gate).
    for row in -1..=1 {
        if !in_world(world, x, y + row, 0) {
            return false;
        }
        let i = world.index(x, y + row);
        let t = &mut world.tiles[i];
        t.kind = 10;
        t.flags |= FLAG_ACTIVE;
        t.frame_y = (num4 + (row + 1) * 18) as i16;
        t.frame_x = (num3 + rng.range(0, 3) * 18) as i16;
    }
    true
}

/// `makeTemple`'s entrance shaft (`WorldGen.cs:34217-34315`): the
/// horizontal walk from the bury point (opposite the initial direction,
/// every `Next(9, 14)` steps one row up), the band carve of width
/// `± Next(2, 5)`, then the drop column, the brick column, the carved mouth
/// and the Lihzahrd door at the mouth cell.
fn shaft_and_door(
    world: &mut World,
    bury: (i32, i32),
    start_dir: i32,
    rng: &mut super::Rng,
) {
    let (num5, num6) = bury;
    let mut num56 = num6;
    let num3 = -start_dir;
    let mut path = (num5, num6);
    let num57 = rng.range(2, 5);
    let mut num58 = 0;
    let num59 = rng.range(9, 14);
    let mut flag4 = true;
    while flag4 {
        num58 += 1;
        if num58 >= num59 {
            num58 = 0;
            path.1 -= 1;
        }
        path.0 += num3;
        let num60 = path.0;
        flag4 = false;
        for num61 in (path.1 - num57)..(path.1 + num57) {
            let Some(t) = world.tile(num60, num61) else {
                continue;
            };
            if t.wall == WALL_TEMPLE_UNSAFE
                || (t.active() && t.kind == TILE_TEMPLE_BRICK)
            {
                flag4 = true;
            }
            if t.active() && t.kind == TILE_TEMPLE_BRICK {
                if num61 > num56 {
                    num56 = num61;
                }
                carve_cell(world, num60, num61);
            }
        }
    }
    num56 += 2;
    // `:34253-34266`: the drop column down from the bury point.
    let num62 = num5;
    let mut num63 = num6;
    while !world
        .tile(num62, num63)
        .is_some_and(|t| t.active())
    {
        num63 += 1;
        if num63 >= num56 {
            num63 = num56;
            let i = world.index(num62, num63);
            world.tiles[i] = Tile {
                kind: TILE_TEMPLE_BRICK,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
            break;
        }
    }
    num63 -= 4;
    // `:34268-34273`: the first non-temple cell above (the shaft's ceiling).
    let mut num64 = num63;
    let is_temple = |t: &Tile| (t.active() && t.kind == TILE_TEMPLE_BRICK) || t.wall == WALL_TEMPLE_UNSAFE;
    while world.tile(num62, num64).is_some_and(|t| is_temple(t)) {
        num64 -= 1;
    }
    num64 += 2;
    // `:34274-34284`: the brick column.
    for num65 in (num62 - 1)..=(num62 + 1) {
        for num66 in num64..=num63 {
            brick_cell(world, num65, num66);
        }
    }
    // `:34285-34292`: the carved mouth.
    for num67 in (num62 - 4)..=(num62 + 4) {
        for num68 in (num63 - 1)..(num63 + 3) {
            carve_cell(world, num67, num68);
        }
    }
    // `:34293-34303`: the brick frame around the mouth.
    for num69 in (num62 - 1)..=(num62 + 1) {
        for num70 in (num63 - 5)..=(num63 + 8) {
            brick_cell(world, num69, num70);
        }
    }
    // `:34304-34313`: the doorway carve (the door's 3×3 opening).
    for num71 in (num62 - 3)..=(num62 + 3) {
        for num72 in (num63 - 2)..(num63 + 3) {
            if num72 >= num63 || num71 < num5 - 1 || num71 > num5 + 1 {
                carve_cell(world, num71, num72);
            }
        }
    }
    // `:34315`: the door (style 11 — the Lihzahrd material).
    place_temple_door(world, num62, num63, 11, rng);
}

/// `WorldGen.templeCleaner` (`WorldGen.cs:33648-33683`): a brick with ≤ 1
/// brick neighbours falls away (carve), an empty cell with exactly 3 brick
/// neighbours becomes a brick — the shell's edge tidying.
fn temple_cleaner(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let mut num = 0;
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        if world
            .tile(x + dx, y + dy)
            .is_some_and(|t| t.active() && t.kind == TILE_TEMPLE_BRICK)
        {
            num += 1;
        }
    }
    let i = world.index(x, y);
    let here = world.tiles[i];
    if here.active() && here.kind == TILE_TEMPLE_BRICK {
        if num <= 1 {
            carve_cell(world, x, y);
        }
    } else if !here.active() && num == 3 {
        brick_cell(world, x, y);
    }
}

/// The two `templeCleaner` sweeps (`WorldGen.cs:34316-34329`): forward over
/// the bounds, then the full reverse.
fn temple_cleaner_sweeps(world: &mut World, b: Bounds) {
    for num77 in b.left..b.right {
        for num78 in b.top..b.bottom {
            temple_cleaner(world, num77, num78);
        }
    }
    let mut num75 = b.bottom;
    while num75 >= b.top {
        let mut num76 = b.right;
        while num76 >= b.left {
            temple_cleaner(world, num76, num75);
            num76 -= 1;
        }
        num75 -= 1;
    }
}

/// The wall-87 widen pass (`WorldGen.cs:34330-34356`): a cell whose whole
/// 3×3 is temple brick or unsafe wall becomes unsafe wall — sealing the
/// shell's inner surface.
fn temple_widen(world: &mut World, b: Bounds) {
    for num77 in b.left..b.right {
        for num78 in b.top..b.bottom {
            let mut flag5 = true;
            'edges: for num79 in (num77 - 1)..=(num77 + 1) {
                for num80 in (num78 - 1)..=(num78 + 1) {
                    let ok = world
                        .tile(num79, num80)
                        .is_some_and(|t| {
                            (t.active() && t.kind == TILE_TEMPLE_BRICK) || t.wall == WALL_TEMPLE_UNSAFE
                        });
                    if !ok {
                        flag5 = false;
                        break 'edges;
                    }
                }
            }
            if flag5 {
                if in_world(world, num77, num78, 0) {
                    let i = world.index(num77, num78);
                    world.tiles[i].wall = WALL_TEMPLE_UNSAFE;
                }
            }
        }
    }
}

/// The `WorldGen.PlaceTile` pre-Clear (`WorldGen.cs:60070-60073`):
/// `Tile.Clear(Tile | TilePaint | Slope)` (`Tile.cs:744-777`) on an INACTIVE
/// cell — the type drops to 0, the frames and the paint/coating/slope/
/// half-brick clear (the wall, the liquid and the wiring stay). An active cell
/// is left alone (the `if (!tile.active())` gate).
fn clear_anchor_tile(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    if world.tiles[i].active() {
        return;
    }
    {
        let t = &mut world.tiles[i];
        t.kind = 0;
        t.flags &= !FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        t.set_slope(0);
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
    }
    world.set_invisible_block(x, y, false);
}

/// `WorldGen.Place3x2`'s default path (`WorldGen.cs:52604-52734`) for the
/// altar 237: the bounds guard, the 3×2 body must be empty, the floor solid
/// under all three columns, then the frame write
/// `frameX = 54 * style + col * 18`, `frameY = row * 18`. `false` when the
/// C# would refuse (nothing written). The PlaceTile tail (`:60255-60262`)
/// runs `SquareTileFrame` on success — the port's framer keeps the stored
/// 237 frames (frame-important).
fn place_altar(world: &mut World, x: i32, y: i32) -> bool {
    // `WorldGen.cs:60070-60073`: `PlaceTile` clears the anchor cell's tile data
    // (type/frames/paint/slope/half-brick/invisible) *before* the 3×2 dispatch
    // and its margin guards (`:52606-52608`), so an edge-band or refused
    // attempt still leaves the anchor cleared (`makeTemple` calls
    // `PlaceTile(x, y, 237)`, `:34361-34376`). `clear_anchor_tile` self-guards
    // with the outer 0..width bounds (`:59951`).
    clear_anchor_tile(world, x, y);
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return false;
    }
    let mut flag2 = true;
    for i in (x - 1)..(x + 2) {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag2 = false;
            }
        }
        if !solid_tile2_at(world, i, y + 1) {
            flag2 = false;
        }
    }
    if !flag2 {
        return false;
    }
    for (dx, frame_x) in [(0, 0), (1, 18), (2, 36)] {
        for (dy, frame_y) in [(0, 0), (1, 18)] {
            brick_tile_at(world, x - 1 + dx, y - 1 + dy, frame_x, frame_y);
        }
    }
    // `PlaceTile`'s active tail (`WorldGen.cs:60255-60262`): the 226-style
    // wall truncation check is inert for the altar, then `SquareTileFrame`.
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
    true
}

/// The 3×2 frame write `frameX = num2 + dx * 18`, `frameY = dy * 18`
/// (`WorldGen.cs:52171-52194`) — inactive cells only, the wall and liquid
/// are kept. The anchor cell's paint/slope/half-brick were already reset by
/// the `PlaceTile` pre-Clear (`:60070-60073`) before the guards ran.
fn brick_tile_at(world: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    if !world.tiles[i].active() {
        {
            let t = &mut world.tiles[i];
            t.kind = TILE_ALTAR;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = frame_x;
            t.frame_y = frame_y;
        }
    }
}

/// The altar placement loop (`WorldGen.cs:34357-34433`): up to 1000 tries at
/// `centre + 15 - Next(30)` per axis in the last room; on success the
/// published anchor is `x - frameX / 18`, `y - frameY / 18` (the 3×2's
/// top-left). The 1000th failure runs the hand-built fallback (the 3-wide
/// brick pad, the cleared 5×3, the 3×2 written directly with
/// `frameX = i * 18`, `frameY = j * 18`).
fn altar_spot(
    world: &mut World,
    rooms: &[TempleRoom],
    rng: &mut super::Rng,
) -> (i32, i32) {
    // The C# reads `array[num2 - 1]` and throws when the walk rolled no room
    // (a world narrower than 420 tiles — below the vanilla envelope and the
    // port's own smallest test world); the port stays total instead.
    let Some(&rectangle3) = rooms.last() else {
        return (0, 0);
    };
    let rectangle3 = rectangle3.rect;
    let num82 = rectangle3.w / 2;
    let num83 = rectangle3.h / 2;
    let mut num81 = 0;
    loop {
        num81 += 1;
        let num84 = rectangle3.x + num82 + 15 - rng.range(0, 30);
        let num85 = rectangle3.y + num83 + 15 - rng.range(0, 30);
        place_altar(world, num84, num85);
        // `:33997`: the C# checks `type == 237` WITHOUT the active gate.
        if world
            .tile(num84, num85)
            .is_some_and(|t| t.kind == TILE_ALTAR)
        {
            let t = world.tile(num84, num85).unwrap();
            let anchor = (num84 - (t.frame_x as i32) / 18, num85 - (t.frame_y as i32) / 18);
            return anchor;
        }
        if num81 < 1000 {
            continue;
        }
        // The fallback (`:34014-34068`).
        let mut num84 = rectangle3.x + num82;
        let mut num85 = rectangle3.y + num83;
        num84 += rng.range(-10, 11);
        num85 += rng.range(-10, 11);
        while num85 < rectangle3.bottom() - 2
            && world.tile(num84, num85).is_some_and(|t| t.active())
        {
            num85 += 1;
        }
        // The port's edge guard (deliberate sub-vanilla deviation): the C#
        // walks until a tile answers (`:34383`, it would throw past the
        // world's bottom); the walk stops at the world edge and the writes
        // below stay `in_world`-guarded.
        while num85 < world.height - 1 && !world.tile(num84, num85).is_some_and(|t| t.active()) {
            num85 += 1;
        }
        for dx in -1..=1 {
            let px = num84 + dx;
            if in_world(world, px, num85, 0) {
                let i = world.index(px, num85);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.set_slope(0);
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
                t.kind = TILE_TEMPLE_BRICK;
            }
        }
        num85 -= 2;
        num84 -= 1;
        // `:34030-34038`: the 5×3 clear is `active(false)` ONLY — the C#
        // does not write the wall here (unlike the makeTemple carve).
        for num86 in -1..=3 {
            for num87 in -1..=1 {
                let (px, py) = (num84 + num86, num85 + num87);
                if in_world(world, px, py, 0) {
                    let i = world.index(px, py);
                    world.tiles[i].flags &= !FLAG_ACTIVE;
                }
            }
        }
        for num88 in 0..=2 {
            for num89 in 0..=1 {
                let px = num84 + num88;
                let py = num85 + num89;
                if !in_world(world, px, py, 0) {
                    continue;
                }
                let i = world.index(px, py);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.kind = TILE_ALTAR;
                t.frame_x = (num88 * 18) as i16;
                t.frame_y = (num89 * 18) as i16;
            }
        }
        for num88 in 0..=2 {
            for num89 in 0..=1 {
                square_frame_altar(world, num84 + num88, num85 + num89);
            }
        }
        return (num84, num85);
    }
}

/// The C#'s six `SquareTileFrame` calls over the altar (`WorldGen.cs:34053-34061`
/// and the `LihzahrdAltar` pass `:21964-21970`) — the port's worldgen seam
/// runs the object support checks (`edit::square_tile_frame_gen`); the
/// stored 237 frames stand (frame-important, `Main.cs:10234`) and the
/// cosmetic re-frame rides the end-of-gen `frame_world` pass.
fn square_frame_altar(world: &mut World, x: i32, y: i32) {
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
}

/// The spike loop (`WorldGen.cs:34434-34604`): `num2 * 1.1 * (1 +
/// Next(-25, 26) * 0.01)` wooden spikes (232), placed on the room walls in
/// `Next(3, 10)`-wide staircase runs — the vertical branch walks down to the
/// floor, the horizontal one sideways, each run alternating the neighbour
/// column and requiring solid neighbours on both sides. The drunk-world
/// ×1.5 budget and second rows/columns (`:34436-34438`, `:34497-34511`,
/// `:34568-34582`) are implemented below.
fn temple_spikes(world: &mut World, rooms: &[TempleRoom], b: Bounds, rng: &mut super::Rng) {
    // `:34436-34438` (W4-d108 / M5-SEED): the drunk world's ×1.5 budget.
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let num2 = rooms.len() as f64;
    let mut num92 = num2 * 1.1 * (1.0 + (rng.range(-25, 26) as f64) * 0.01);
    if drunk {
        num92 *= 1.5;
    }
    let mut num94 = 0;
    while num92 > 0.0 {
        num94 += 1;
        let num95 = rng.range(0, rooms.len() as i32) as usize;
        let r = rooms[num95].rect;
        let num96 = rng.range(r.x, r.right());
        let num97 = rng.range(r.y, r.bottom());
        if world
            .tile(num96, num97)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
        {
            let mut flag6 = false;
            if rng.range(0, 2) == 0 {
                // The vertical spike staircase.
                // `:34456-34462`: `num98 = 1; if (Next(2) == 0) num98 = -1`.
                let num98 = if rng.range(0, 2) == 0 { -1 } else { 1 };
                let mut y = num97;
                // `WorldGen.cs:34463-34465` — `for (; !Main.tile[num96, num97].active();
                // num97 += num98)`. Vanilla's temple rooms are always enclosed, so
                // the scan hits a floor. A sub-vanilla world can open a room onto
                // the edge; `world.tile` returns `None` there, so the old
                // `!is_some_and(active)` condition stayed true forever and `y`
                // overflowed (the W7-hang worker panic). Stop at the edge and
                // retire the attempt (the sub-vanilla valve convention).
                while world.tile(num96, y).is_some_and(|t| !t.active()) {
                    y += num98;
                }
                if world.tile(num96, y).is_none() {
                    num92 -= 1.0;
                    continue;
                }
                y -= num98;
                let num99 = rng.range(0, 2);
                let num100 = rng.range(3, 10);
                let mut flag7 = true;
                for num101 in (num96 - num100)..(num96 + num100) {
                    for num102 in (y - num100)..(y + num100) {
                        if world
                            .tile(num101, num102)
                            .is_some_and(|t| t.active() && (t.kind == 10 || t.kind == TILE_ALTAR))
                        {
                            flag7 = false;
                            break;
                        }
                    }
                    if !flag7 {
                        break;
                    }
                }
                if flag7 {
                    let mut flip = num99;
                    for num103 in (num96 - num100)..(num96 + num100) {
                        for num104 in (y - num100)..(y + num100) {
                            let here = world.tile(num103, num104).copied();
                            let above = world.tile(num103, num104 - num98).copied();
                            let (Some(here), Some(above)) = (here, above) else {
                                continue;
                            };
                            if !solid_tile_at(world, num103, num104)
                                || here.kind == 232
                                || solid_tile_at(world, num103, num104 - num98)
                            {
                                continue;
                            }
                            spike_type_cell(world, num103, num104);
                            flag6 = true;
                            if flip == 0 {
                                spike_cell(world, num103, num104 - 1);
                                // `:34497-34501`: the drunk second row.
                                if drunk {
                                    spike_cell(world, num103, num104 - 2);
                                }
                            } else {
                                spike_cell(world, num103, num104 + 1);
                                // `:34507-34511`: the drunk second row.
                                if drunk {
                                    spike_cell(world, num103, num104 + 2);
                                }
                            }
                            flip += 1;
                            if flip > 1 {
                                flip = 0;
                            }
                        }
                    }
                }
            } else {
                // The horizontal spike staircase.
                // `:34529-34533`: the same `num105 = 1; if (Next(2) == 0) -1`.
                let num105 = if rng.range(0, 2) == 0 { -1 } else { 1 };
                let mut x = num96;
                // `WorldGen.cs:34534-34536` — the same unbounded `for` scan sideways.
                // Stop at the world edge; a room that opens to the boundary has
                // no enclosing wall and would otherwise overflow `x` (W7-hang).
                while world.tile(x, num97).is_some_and(|t| !t.active()) {
                    x += num105;
                    // The C# scans until the first active tile (the temple is
                    // carved in solid rock, so it always finds one); a
                    // sub-vanilla test world (the 512² fixture) can run out of
                    // column, where the C# would index out of range. Stop the
                    // staircase at the world edge instead of overflowing `x`.
                    if x <= 0 || x >= world.width - 1 {
                        break;
                    }
                }
                // The edge break leaves `x` at 0 / width-1 (in-world, still
                // inactive), so retire whenever the scan did not land on an
                // active tile — the vertical branch's convention (`:34463-34465`).
                if !world.tile(x, num97).is_some_and(|t| t.active()) {
                    num92 -= 1.0;
                    continue;
                }
                x -= num105;
                let num106 = rng.range(0, 2);
                let num107 = rng.range(3, 10);
                let mut flag8 = true;
                for num108 in (x - num107)..(x + num107) {
                    for num109 in (num97 - num107)..(num97 + num107) {
                        if world
                            .tile(num108, num109)
                            .is_some_and(|t| t.active() && t.kind == 10)
                        {
                            flag8 = false;
                            break;
                        }
                    }
                    if !flag8 {
                        break;
                    }
                }
                if flag8 {
                    let mut flip = num106;
                    for num110 in (x - num107)..(x + num107) {
                        for num111 in (num97 - num107)..(num97 + num107) {
                            let here = world.tile(num110, num111).copied();
                            let beside = world.tile(num110 - num105, num111).copied();
                            let (Some(here), Some(beside)) = (here, beside) else {
                                continue;
                            };
                            if !solid_tile_at(world, num110, num111)
                                || here.kind == 232
                                || solid_tile_at(world, num110 - num105, num111)
                            {
                                continue;
                            }
                            spike_type_cell(world, num110, num111);
                            flag6 = true;
                            if flip == 0 {
                                spike_cell(world, num110 - 1, num111);
                                // `:34568-34572`: the drunk second column.
                                if drunk {
                                    spike_cell(world, num110 - 2, num111);
                                }
                            } else {
                                spike_cell(world, num110 + 1, num111);
                                // `:34578-34582`: the drunk second column —
                                // the C# writes `num110 - 2` here, NOT
                                // `num110 + 2` (the copy-paste quirk in the
                                // source); ported verbatim.
                                if drunk {
                                    spike_cell(world, num110 - 2, num111);
                                }
                            }
                            flip += 1;
                            if flip > 1 {
                                flip = 0;
                            }
                        }
                    }
                }
            }
            if flag6 {
                num94 = 0;
                num92 -= 1.0;
            }
        }
        if num94 > 1000 {
            num94 = 0;
            num92 -= 1.0;
        }
    }
    let _ = b;
}

/// The primary spike write (`WorldGen.cs:34491` / `:34562`): `type = 232`
/// only — the floor cell is already active (`SolidTile` gates the loop), so
/// the C# leaves its activity untouched.
fn spike_type_cell(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].kind = 232;
}

/// The alternating neighbour spike write (`WorldGen.cs:34495-34511` /
/// `:34566-34582`): `type = 232` plus `active(true)`. The drunk-world second
/// row/column lands with the `drunk` gate at the call sites (W4-d108 / M5-SEED).
fn spike_cell(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.kind = 232;
    t.flags |= FLAG_ACTIVE;
}

// --- the temple-part-2 family (`LihzahrdTemplePart2`, WorldGen.cs:34853+) ---

/// The pass wrapper's `tileSolid` window (`WorldGen.cs:17705-17706`): the
/// whole step runs with 162 BreakableIce non-solid and 226 LihzahrdBrick
/// solid; the wood spike 232 is solid only during the dart-trap loop — the
/// flip at `:34499` makes it non-solid from the buried-chest loop on, and
/// the wrapper leaves it non-solid for the rest of the C# chain until
/// `BeeLarvaInBeehives` restores it (`:20897`). The port has no global
/// table, so the window rides on the predicates.
fn solid_p2(world: &World, x: i32, y: i32, spike_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        // The C# `SolidTile(int, int)` throws out of range and the `catch`
        // returns false (`:70889-70892`).
        return false;
    };
    solid_tile_p2(t, spike_solid)
}

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:70872-70893`) under the
/// temple-part-2 window.
fn solid_tile_p2(t: &Tile, spike_solid: bool) -> bool {
    if t.kind == 162 {
        return false;
    }
    if t.kind == 232 && !spike_solid {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTile2(int, int)` (`WorldGen.cs:71253-71270`) under the window.
fn solid_tile2_p2(world: &World, x: i32, y: i32, spike_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        // The `SolidTile2(int, int)` `catch` returns false (`:71265-71267`).
        return false;
    };
    if t.kind == 162 {
        return false;
    }
    if t.kind == 232 && !spike_solid {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && t.top_slope()) || t.slope() == 0)
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidOrSlopedTile(Tile, includePlatforms = false)`
/// (`WorldGen.cs:70745-70770`) under the window: active, `tileSolid`, not
/// `tileSolidTop` (the `includePlatforms` alternative never fires — the
/// temple floors are brick).
fn solid_or_sloped_p2(world: &World, x: i32, y: i32, spike_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.kind == 162 || (t.kind == 232 && !spike_solid) {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTileAllowBottomSlope(i, j)` (`WorldGen.cs:70928-70950`)
/// under the window — the solid-or-solid-top test the pressure plates
/// stand on. A top-sloped platform still passes when its frame is a proper
/// platform top frame (`:70941`).
fn solid_allow_bottom_slope_p2(world: &World, x: i32, y: i32, spike_solid: bool) -> bool {
    if !in_world(world, x, y, 0) {
        // The C#'s out-of-world read (`:70932-70935`).
        return true;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    if t.kind == 162 || (t.kind == 232 && !spike_solid) {
        return false;
    }
    t.active()
        && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind) && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SlopeTile(i, j, slope = 0)` (`WorldGen.cs:82277-82312`) — the
/// generation slice: the `CanPoundTile` gate (`:82204-82252` — the mechanism
/// kinds, the raw-type `TileID.Sets.Boulders` check, the gen-time 190/30
/// refusals, the active `ForbidsSloping` anchor above, `CanKillTile`), then
/// `halfBrick(false); slope(0)`; the non-generation effects
/// (`:82285-82306`) never fire.
fn slope_tile_p2(world: &mut World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if matches!(t.kind, 10 | 48 | 137 | 232 | 380 | 387 | 388 | 476 | 484) {
        return false;
    }
    if td::SET_BOULDERS.has(t.kind) {
        return false;
    }
    // `:82235-82244`: the generation-only refusals (the planter box 30 and
    // the grass 190 — raw type, no active gate).
    if t.kind == 190 || t.kind == 30 {
        return false;
    }
    // `:82246-82249` + `ForbidsSloping` (`:82254-82275`): an ACTIVE object
    // above that forbids sloping refuses the pound.
    if world.tile(x, y - 1).is_some_and(|a| {
        a.active()
            && matches!(
                a.kind,
                21 | 26 | 77 | 88 | 235 | 237 | 441 | 467 | 468 | 470 | 475 | 488 | 597
            )
    }) {
        return false;
    }
    if !crate::edit::can_kill_tile(world, x, y, |_, _| false) {
        return false;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
    t.set_slope(0);
    true
}

/// `WorldGen.CanGeneratePressurePlateAt` (`WorldGen.cs:11055-11075`).
fn can_pressure_plate_at_p2(world: &World, x: i32, y: i32, spike_solid: bool) -> bool {
    if !in_world(world, x, y, 3) {
        return false;
    }
    if !solid_allow_bottom_slope_p2(world, x, y + 1, spike_solid) {
        return false;
    }
    // `:11065-11069`: the RAW floor type against `TileID.Sets.Boulders`
    // (no active gate), then the echo wall 350.
    if world.tile(x, y + 1).is_some_and(|t| td::SET_BOULDERS.has(t.kind)) {
        return false;
    }
    if world.tile(x, y + 1).is_some_and(|t| t.wall == 350) {
        return false;
    }
    true
}

/// The `Tile.lava()` flag (`Tile.cs:345`): the port packs the liquid kind
/// in the flags.
fn is_lava(t: &Tile) -> bool {
    t.liquid > 0 && (t.flags & crate::tile::FLAG_LIQUID_LAVA) != 0
}

/// `WorldGen.AddWire(i, j, wireColor)` — the four `Tile.wire()/wire2()/
/// wire3()/wire4()` header bits as the port's sparse side table.
/// `wireColor` 0/1/2 = red/blue/green (the temple's `Next(3)` roll).
fn add_wire(world: &mut World, x: i32, y: i32, wire_color: i32) {
    let color = match wire_color {
        0 => crate::wiring::WireColor::Red,
        1 => crate::wiring::WireColor::Blue,
        2 => crate::wiring::WireColor::Green,
        _ => crate::wiring::WireColor::Yellow,
    };
    world.wires.set(x, y, color, true);
}

/// Does the cell carry the given wire colour? (`Main.tile[i, j].wire()` and
/// its wire2/wire3 siblings — the port reads the side table.)
fn has_wire(world: &World, x: i32, y: i32, wire_color: i32) -> bool {
    let color = match wire_color {
        0 => crate::wiring::WireColor::Red,
        1 => crate::wiring::WireColor::Blue,
        2 => crate::wiring::WireColor::Green,
        _ => crate::wiring::WireColor::Yellow,
    };
    world.wires.get(x, y, color)
}

/// `WorldGen.AddWireFromPointToPoint(x, y, x2, y2, wireColor)`
/// (`WorldGen.cs:58654-58698`): the staircase walk from `(x2, y2)` to
/// `(x, y)`, laying the colour at every step.
fn add_wire_from_point_to_point(world: &mut World, x: i32, y: i32, x2: i32, y2: i32, wire_color: i32) {
    let (mut x2, mut y2) = (x2, y2);
    if !in_world(world, x, y, 0) || !in_world(world, x2, y2, 0) {
        return;
    }
    while x2 != x || y2 != y {
        add_wire(world, x2, y2, wire_color);
        if x2 > x {
            x2 -= 1;
        }
        if x2 < x {
            x2 += 1;
        }
        add_wire(world, x2, y2, wire_color);
        if y2 > y {
            y2 -= 1;
        }
        if y2 < y {
            y2 += 1;
        }
        add_wire(world, x2, y2, wire_color);
    }
}

/// The dart-trap write — `PlaceTile(x, y, 137, style)`'s branch
/// (`WorldGen.cs:60347-60352`): `active(true); type = 137;
/// frameY = 18 * style`. Frame-important (`Main.cs:7717`), so the stored
/// frames stand. The branch does NOT write frameX: the pre-branch Clear
/// (`:60070-60073`) only runs on an INACTIVE cell, so an overwrite of an
/// active frame-important tile keeps its old frameX (the C# quirk — the
/// column runs' second write keeps the first style's +18 flip).
fn place_trap_tile(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    if !world.tiles[i].active() {
        // `Tile.Clear(Tile | TilePaint | Slope)` (`Tile.cs:744-777`): the
        // type/frames reset, the paint/coating and the slope/half-brick clear
        // (the wall, the liquid and the wiring stay).
        clear_anchor_tile(world, x, y);
    }
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = 137;
    t.frame_y = (18 * style) as i16;
    // `PlaceTile`'s active tail (`:60852-60858`): 137 is not a wall-truncator,
    // then `SquareTileFrame` — the framer keeps the stored 137 frames.
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
}

/// The pressure-plate write — `PlaceTile(x, y, 135, forced: true, style)`
/// → `Place1x1` (`WorldGen.cs:45626-45673`, the default arm `:45668-45670`):
/// `InWorld(x, y, 2)`, `SolidTile2` floor, the target cell empty; then the
/// pre-branch Clear (`:60070-60073`, the cell is empty here) and
/// `frameY = 18 * style`, `frameX` 0. `forced: true` skips the outer
/// EmptyTile gate but NOT Place1x1's own empty + floor checks. The
/// mechanism-over-boulder guard (`:45652`) is ported verbatim — 135 is not
/// in `IsAMechanism` (`TileID.cs:132`), so its boulder term never fires.
fn place_plate_tile(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    spike_solid: bool,
    gen_rng: &mut crate::UnifiedRandom,
) {
    // `PlaceTile`'s outer bounds (`:59951`, fluff 0), then the pre-branch
    // Clear on an inactive cell (`:60070-60073`) — it runs BEFORE Place1x1's
    // own guards, so a refused placement still clears the stored frames.
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    if !world.tiles[i].active() {
        // `Tile.Clear(Tile | TilePaint | Slope)` (`Tile.cs:744-777`).
        clear_anchor_tile(world, x, y);
    }
    // `Place1x1`'s guards (`:45628-45652`). The mechanism-over-boulder
    // guard (`:45652`) reads `(type < 0 || !IsAMechanism[type] || ...)` —
    // 135 is NOT in `TileID.Sets.Wiring.IsAMechanism` (`TileID.cs:132`), so
    // the disjunct short-circuits the boulder term away for the plate;
    // ported verbatim (the trap caller's `CanGeneratePressurePlateAt` is
    // what refuses boulder floors, `:11066`).
    if !in_world(world, x, y, 2) {
        return;
    }
    if world.tiles[i].active() {
        return;
    }
    if td::SET_IS_A_MECHANISM.has(135)
        && world.tile(x, y + 1).is_some_and(|t| td::SET_BOULDERS.has(t.kind))
    {
        return;
    }
    if !solid_tile2_p2(world, x, y + 1, spike_solid) {
        return;
    }
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = 135;
    t.frame_y = (18 * style) as i16;
    // `PlaceTile` case 135 (`:60727-60736`) + the active tail
    // (`:60852-60858`): `SquareTileFrame`.
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
}

/// `WorldGen.Place2x1` (`WorldGen.cs:47831-47869`) for the temple workbench
/// 18 style 10: both floor columns solid, both cells empty, then
/// `frameX = 36 * style + col * 18`, `frameY = 0` + `SquareTileFrame`.
/// `gen_rng` is the pass's `genRand` stream (`Main.rand`, A06-0070) the
/// framing dispatch threads — the same `rng` the `templePart2` loop draws.
fn place_workbench(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) -> bool {
    // `PlaceTile`'s pre-Clear (`WorldGen.cs:60070-60073`) fires on the anchor
    // cell BEFORE the case-18 dispatch (`:60653`) and `Place2x1`'s guards, so
    // an inactive anchor is cleared even when the placement is refused
    // (`clear_anchor_tile` is a no-op on an active cell, like the C#
    // `if (!tile.active())` gate).
    clear_anchor_tile(world, x, y);
    if !solid_tile2_p2(world, x, y + 1, false) || !solid_tile2_p2(world, x + 1, y + 1, false) {
        return false;
    }
    if world
        .tile(x, y)
        .is_some_and(|t| t.active())
        || world.tile(x + 1, y).is_some_and(|t| t.active())
    {
        return false;
    }
    for col in 0..2 {
        if !in_world(world, x + col, y, 0) {
            return false;
        }
        let i = world.index(x + col, y);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.kind = 18;
        t.frame_x = (36 * style + col * 18) as i16;
        t.frame_y = 0;
    }
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
    true
}

/// `WorldGen.Place3x2`'s default path (`WorldGen.cs:52604-52734`) for the
/// temple table 14 style 9: the 3×2 body empty, the floor solid under all
/// three columns, `frameX = 54 * style + col * 18`, `frameY = row * 18`.
/// `gen_rng` threads the pass's `genRand` stream (the [`place_workbench`]
/// note).
fn place_table(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) -> bool {
    // `PlaceTile`'s pre-Clear (`WorldGen.cs:60070-60073`) fires on the anchor
    // cell BEFORE the case-14 dispatch (`:60584`/`:60598`) and `Place3x2`'s
    // own bounds/body/floor guards, so an inactive anchor is cleared even
    // when the placement is refused (`clear_anchor_tile` self-guards the
    // world edge like PlaceTile's `:59951` bounds check).
    clear_anchor_tile(world, x, y);
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return false;
    }
    let mut ok = true;
    for col in (x - 1)..(x + 2) {
        for row in (y - 1)..(y + 1) {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                ok = false;
            }
        }
        if !solid_tile2_p2(world, col, y + 1, false) {
            ok = false;
        }
    }
    if !ok {
        return false;
    }
    for col in 0..3 {
        for row in 0..2 {
            let (px, py) = (x - 1 + col, y - 1 + row);
            if !in_world(world, px, py, 0) {
                continue;
            }
            let i = world.index(px, py);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = 14;
            t.frame_x = (54 * style + col * 18) as i16;
            t.frame_y = (row * 18) as i16;
        }
    }
    // `PlaceTile` case 14 (`:60584`/`:60598`) + the active tail
    // (`:60852-60858`): `SquareTileFrame`.
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
    true
}

/// `WorldGen.Place1x2` (`WorldGen.cs:47109-47136`) for the temple chair 15
/// style 12: the floor solid, the top cell empty, then
/// `frameY = 40 * style + row * 18` (the chair sheet's 40-px stride),
/// `frameX = 0` (the sapling swing roll never fires for chairs), then
/// `SquareTileFrame` (`:60636-60637`).
fn place_chair(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) -> bool {
    // `PlaceTile`'s pre-Clear (`WorldGen.cs:60070-60073`) fires on the anchor
    // cell BEFORE the case-15 dispatch (`:60636`) and `Place1x2`'s guards.
    clear_anchor_tile(world, x, y);
    if !solid_tile2_p2(world, x, y + 1, false) {
        return false;
    }
    if world.tile(x, y - 1).is_some_and(|t| t.active()) {
        return false;
    }
    for row in 0..2 {
        if !in_world(world, x, y - 1 + row, 0) {
            return false;
        }
        let i = world.index(x, y - 1 + row);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.kind = 15;
        t.frame_x = 0;
        t.frame_y = (40 * style + row * 18) as i16;
    }
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
    true
}

/// `WorldGen.Place2xX` (`WorldGen.cs:40098-40157`) for the temple statue
/// 105 styles 43-45: three body rows empty over both columns, the floor
/// solid under both, `frameX = 36 * style + col * 18`,
/// `frameY = row * 18`, `SquareTileFrame`. `gen_rng` threads the pass's
/// `genRand` stream (the [`place_workbench`] note).
fn place_statue(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) -> bool {
    // `PlaceTile`'s pre-Clear (`WorldGen.cs:60070-60073`) fires on the anchor
    // cell BEFORE the case-105 dispatch (`:60673`) and `Place2xX`'s guards.
    clear_anchor_tile(world, x, y);
    // Restored from d4be8289d^2:2130-2132 — the land-K signature (with the
    // gen_rng seam) was spliced over this body's frame-decode setup.
    let (mut kind, mut style) = (105u16, style);
    let mut num = style * 36;
    let mut num2 = 0;
    let num3 = 3;
    if kind == 105 && style == 34 {
        kind = 349;
        style = 0;
        num = 0;
    }
    if kind == 105 {
        let num4 = style / 55;
        num -= 1980 * num4;
        num2 += 54 * num4;
    }
    let mut ok = true;
    for row in (y - num3 + 1)..(y + 1) {
        for col in x..(x + 2) {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                ok = false;
            }
        }
    }
    if !solid_tile2_p2(world, x, y + 1, false) || !solid_tile2_p2(world, x + 1, y + 1, false) {
        ok = false;
    }
    if !ok {
        return false;
    }
    for row in 0..num3 {
        for col in 0..2 {
            let (px, py) = (x + col, y - num3 + 1 + row);
            if !in_world(world, px, py, 0) {
                continue;
            }
            let i = world.index(px, py);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
            t.frame_x = (num + col * 18) as i16;
            t.frame_y = (num2 + row * 18) as i16;
        }
    }
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
    true
}

/// `WorldGen.Place3x3Wall` (`WorldGen.cs:44692-44730`) for the temple
/// painting 240 style 88: the 3×3 body at `(x-1, y-1)` must be empty AND
/// walled (`wall != 0` — the temple's unsafe wall 87 qualifies), then the
/// style folds by 36 into sheet rows (`num3`), writing
/// `frameX = 54 * (style % 36) + col * 18`,
/// `frameY = 54 * (style / 36) + row * 18` over the FULL 3×3.
fn place_painting(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    gen_rng: &mut crate::UnifiedRandom,
) -> bool {
    // `PlaceTile`'s pre-Clear (`WorldGen.cs:60070-60073`) fires on the anchor
    // cell BEFORE the case-240 dispatch (`:60535-60538`) and `Place3x3Wall`'s
    // wall gate — the anchor is the 3×3's bottom-centre, `(x, y)`.
    clear_anchor_tile(world, x, y);
    let (num, num2) = (x - 1, y - 1);
    for i in num..(num + 3) {
        for j in num2..(num2 + 3) {
            let ok = world
                .tile(i, j)
                .is_some_and(|t| !t.active() && t.wall != 0);
            if !ok {
                return false;
            }
        }
    }
    // `:44712-44719`: the style/row fold (style 88 → row 2, style 16).
    let mut style = style;
    let mut num3 = 0;
    while style > 35 {
        num3 += 1;
        style -= 36;
    }
    let num4 = style * 54;
    let num5 = num3 * 54;
    for col in 0..3 {
        for row in 0..3 {
            let (px, py) = (num + col, num2 + row);
            if !in_world(world, px, py, 0) {
                continue;
            }
            let i = world.index(px, py);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = 240;
            t.frame_x = (num4 + 18 * col) as i16;
            t.frame_y = (num5 + 18 * row) as i16;
        }
    }
    // `PlaceTile`'s active tail (`:60852-60858`): `SquareTileFrame` — the
    // framer keeps the stored 240 frames (frame-important, `Main.cs:10493`).
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, gen_rng);
    true
}

/// `Chest.NearOtherChests` (`Chest.cs:539-553`): a basic chest tile
/// (`TileID.Sets.BasicChest` = {21, 467}, `TileID.cs:315`) within the
/// ± 25 × ± 8 window of `(x, y)`.
fn near_other_chests(world: &World, x: i32, y: i32) -> bool {
    for i in (x - 25)..(x + 25) {
        for j in (y - 8)..(y + 8) {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && (t.kind == 21 || t.kind == 467))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.PlaceChest(x, y, 21, notNearOtherChests, style)`
/// (`WorldGen.cs:58401-58434`): the boulder-floor refusal FIRST (`:58404`,
/// the raw type of both floor cells), then the `TileObject.CanPlace`/`Place`
/// route for the 2×2 chest — the frames come from the same registry
/// def the player-facing placement uses. Shared with the `AddBuriedChest`
/// placement half (`structures.rs`, W4-c33) — hence `pub(crate)`.
pub(crate) fn place_buried_chest(world: &mut World, x: i32, y: i32, not_near: bool, style: i32) -> bool {
    // Standalone `PlaceChest`: no pass window (both 162 and 232 stay solid).
    let mut rng = super::Rng(world.seed);
    place_buried_chest_window(world, x, y, not_near, style, true, true, &mut rng)
}

/// [`place_buried_chest`] under the caller's `Main.tileSolid[162]/[232]`
/// window. `TileObject.CanPlace`'s AnchorBottom reads the live `tileSolid`
/// table (`TileObject.cs:388/402/411`) for BOTH floor columns `(x, y + 1)`
/// and `(x + 1, y + 1)`, while `tileobject::can_place` tests the static
/// `TILE_SOLID`: under the window a 162/232 floor cell is non-solid and the
/// 2×2 chest is refused (C#), so reject those cells here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_buried_chest_window(
    world: &mut World,
    x: i32,
    y: i32,
    not_near: bool,
    style: i32,
    ice_solid: bool,
    spike_solid: bool,
    rng: &mut super::Rng,
) -> bool {
    let Some(def) = crate::tileobject::def_for_tile(21) else {
        return false;
    };
    if world.tile(x, y + 1).is_some_and(|t| td::SET_BOULDERS.has(t.kind))
        || world
            .tile(x + 1, y + 1)
            .is_some_and(|t| td::SET_BOULDERS.has(t.kind))
    {
        return false;
    }
    if world.tile(x, y + 1).is_some_and(|t| {
        (t.kind == 162 && !ice_solid) || (t.kind == 232 && !spike_solid)
    }) || world.tile(x + 1, y + 1).is_some_and(|t| {
        (t.kind == 162 && !ice_solid) || (t.kind == 232 && !spike_solid)
    })
    {
        return false;
    }
    if not_near && near_other_chests(world, x - 1, y - 1) {
        return false;
    }
    // A06-0046 — the caller's pass `genRand` (`Main.rand` in worldgen) is the
    // stream both `CanPlace` and `Place` draw from (chest 21 has
    // RandomStyleRange 0; Place's KillTile/SlopeTile records need it too).
    let instance = crate::tileobject::can_place(
        world,
        x,
        y,
        def,
        style,
        1,
        None,
        &mut rng.0,
        world.tile_object_random_cache,
    );
    let Some(instance) = instance else {
        return false;
    };
    crate::tileobject::place(world, &instance, &mut rng.0)
}

/// `WorldGen.AddBuriedChest` (`WorldGen.cs:36293`)'s placement half for the
/// temple call (`mainItem 1293, style 16, trySlope false, chestTileType 21`)
/// — a thin wrapper over the shared port (`structures.rs`, W4-c33): the
/// temple-part-2 window keeps 162 non-solid (`ice_solid = false`) and the
/// caller's spike bit rides through. `stock` is the pass's `ChestStockHook`
/// (the 1293 Power Cell row, `WorldGen.cs:34892-34898`); the shared half
/// creates the `Chest.CreateChest` record (`:58418`) and draws its loot on
/// the caller's `genRand` stream (`:36622`, `:36634-36649`), so the wrapper
/// needs no stream of its own.
fn add_buried_chest(
    world: &mut World,
    x: i32,
    y: i32,
    not_near: bool,
    chest_style: i32,
    spike_solid: bool,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    rng: &mut super::Rng,
    hell_chest: &mut usize,
    hell_items: &[u16],
) -> bool {
    super::structures::add_buried_chest(
        world,
        x,
        y,
        1293,
        not_near,
        chest_style,
        false,
        false,
        spike_solid,
        stock,
        rng,
        hell_chest,
        hell_items,
    )
}

/// `WorldGen.mayanTrap` (`WorldGen.cs:8296-8628`) — the temple's dart-trap
/// generator: the pressure plate with the dart column(s) and the wire run
/// between them. Case 0 lays the trap along a wall (the horizontal
/// staircase), case 1 down a wall (the vertical one). The 232/162 window
/// rides on `spike_solid` — the trap loop runs before the C#'s
/// `tileSolid[232] = false` (`:34889`), so the spikes still count solid there.
///
/// Shared with the dual-dungeon `DungeonGlobalTraps` mayan-trap pass
/// (`dungeon_features::place_traps_scoped`). `floor_abort` is the caller's
/// `Main.maxTilesY - 300`; the dual override to `UnderworldLayer - 5` is below.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mayan_trap(
    world: &mut World,
    x2: i32,
    y2: i32,
    floor_abort: i32,
    world_surface: f64,
    spike_solid: bool,
    rng: &mut super::Rng,
) -> bool {
    // `:8298-8301`: the actuallyNoTraps variation counts the attempt as a
    // placed trap (draw-free) so the loop's budget still drains. The getter
    // (`WorldGen.cs:269-279`) is the raw bit AND fewer than four active
    // secret seeds.
    if super::pipeline::actually_no_traps_for_real(world.micro_seeds) {
        return true;
    }
    // `:8302-8306`: `num = maxTilesY - 300` (the caller's floor_abort), the
    // dualDungeons seed moves it to `UnderworldLayer - 5`
    // (`Main.cs:3000`: UnderworldLayer = maxTilesY - 200). The seed prunes
    // the temple chain (`WorldGen.cs:22504`), so this arm only matters to
    // the dual-dungeon trap pass's future reuse — ported verbatim.
    let floor_abort = if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)
    {
        world.height - 200 - 5
    } else {
        floor_abort
    };
    let num2 = if rng.range(0, 3) == 0 { 0 } else { 1 };
    let mut num3 = y2;
    while !solid_or_sloped_p2(world, x2, num3, spike_solid) {
        num3 += 1;
        if num3 >= floor_abort {
            return false;
        }
    }
    let Some(t) = world.tile(x2, num3) else {
        return false;
    };
    if t.kind == 232 || t.kind == 10 {
        return false;
    }
    num3 -= 1;
    if world.tile(x2, num3).is_some_and(is_lava) {
        return false;
    }
    // `:8330-8337`: the num2 == -1 arms are dead code (num2 ∈ {0, 1}) — the
    // two extra draws never fire; kept as the citation, not ported.
    let nactive = |world: &World, x: i32, y: i32| {
        world
            .tile(x, y)
            .is_some_and(|t| t.active() && (t.flags & crate::tile::FLAG_INACTIVE) == 0)
    };
    if nactive(world, x2, num3)
        || nactive(world, x2 - 1, num3)
        || nactive(world, x2 + 1, num3)
        || nactive(world, x2, num3 - 1)
        || nactive(world, x2 - 1, num3 - 1)
        || nactive(world, x2 + 1, num3 - 1)
        || nactive(world, x2, num3 - 2)
        || nactive(world, x2 - 1, num3 - 2)
        || nactive(world, x2 + 1, num3 - 2)
    {
        return false;
    }
    if world
        .tile(x2, num3 + 1)
        .is_some_and(|t| matches!(t.kind, 10 | 48 | 232))
    {
        return false;
    }
    match num2 {
        0 => mayan_trap_horizontal(world, x2, num3, spike_solid, rng),
        1 => mayan_trap_vertical(world, x2, num3, world_surface, spike_solid, rng),
        _ => false,
    }
}

/// `mayanTrap`'s case 0 (`WorldGen.cs:8356-8520`) — the wall-hugging
/// horizontal trap.
fn mayan_trap_horizontal(
    world: &mut World,
    x2: i32,
    num3: i32,
    spike_solid: bool,
    rng: &mut super::Rng,
) -> bool {
    let mut num11 = x2;
    let num12 = num3 - rng.range(0, 3);
    while in_world(world, num11, num12, 5) && !solid_or_sloped_p2(world, num11, num12, spike_solid) {
        num11 -= 1;
    }
    let num13 = num11;
    num11 = x2;
    while in_world(world, num11, num12, 5) && !solid_or_sloped_p2(world, num11, num12, spike_solid) {
        num11 += 1;
    }
    let num14 = num11;
    let num15 = x2 - num13;
    let num16 = num14 - x2;
    let mut flag = num15 > 5 && num15 < 50;
    let mut flag2 = num16 > 5 && num16 < 50;
    if flag && !solid_or_sloped_p2(world, num13, num12 + 1, spike_solid) {
        flag = false;
    }
    if flag2 && !solid_or_sloped_p2(world, num14, num12 + 1, spike_solid) {
        flag2 = false;
    }
    // `:8390-8394`: `num17 = 48`, the dualDungeons seed swaps it for 232.
    let num17 = if world.micro_seeds.contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS) {
        232
    } else {
        48
    };
    let reject = |world: &World, x: i32, y: i32| world.tile(x, y).is_some_and(|t| t.kind == 10 || t.kind == num17);
    if flag && (reject(world, num13, num12) || reject(world, num13, num12 + 1)) {
        flag = false;
    }
    if flag2 && (reject(world, num14, num12) || reject(world, num14, num12 + 1)) {
        flag2 = false;
    }
    let mut num18 = 0;
    let mut num11 = num13;
    if flag && flag2 {
        num18 = 1;
        num11 = num13;
        if rng.range(0, 2) == 0 {
            num11 = num14;
            num18 = -1;
        }
    } else if flag2 {
        num11 = num14;
        num18 = -1;
    } else {
        if !flag {
            return false;
        }
        num11 = num13;
        num18 = 1;
    }
    if world.tile(num11, num12).is_some_and(|t| t.wall != WALL_TEMPLE_UNSAFE) {
        return false;
    }
    if world
        .tile(num11, num12)
        .is_some_and(|t| matches!(t.kind, 190 | 135 | 137 | 232 | 237 | 10))
    {
        return false;
    }
    if !solid_allow_bottom_slope_p2(world, x2, num3 + 1, spike_solid) {
        slope_tile_p2(world, x2, num3 + 1);
    }
    if !can_pressure_plate_at_p2(world, x2, num3, spike_solid) {
        return false;
    }
    place_plate_tile(world, x2, num3, 6, spike_solid, &mut rng.0);
    // A06-0070 / `WorldGen.cs:8464-8466`: `PlaceTile(135)` → `SquareTileFrame`
    // and `KillTile` run on the SAME pass `genRand` stream as the loop draws.
    crate::edit::kill_tile(world, num11, num12, true, &mut rng.0);
    let num19 = {
        // `:8466` — the colour draw is UNCONDITIONAL; the wire flags only
        // OVERRIDE its result below (the stream advances even when the
        // plate cell already carries a wire).
        let mut wire = rng.range(0, 3);
        if has_wire(world, x2, num3, 0) {
            wire = 0;
        }
        if has_wire(world, x2, num3, 1) {
            wire = 1;
        }
        if has_wire(world, x2, num3, 2) {
            wire = 2;
        }
        wire
    };
    let num20 = (num11 - x2).abs();
    let style2 = if num20 < 10 && rng.range(0, 3) != 0 { 2 } else { 1 };
    place_trap_tile(world, num11, num12, style2, &mut rng.0);
    if num18 == 1 {
        if let Some(t) = world.tile_mut(num11, num12) {
            t.frame_x += 18;
        }
    }
    let mut num21 = rng.range(0, 5);
    let mut num22 = num12;
    while num21 > 0 {
        num21 -= 1;
        num22 -= 1;
        if !solid_p2(world, num11, num22, spike_solid)
            || !solid_p2(world, num11 - num18, num22, spike_solid)
            || solid_or_sloped_p2(world, num11 + num18, num22, spike_solid)
        {
            break;
        }
        place_trap_tile(world, num11, num22, style2, &mut rng.0);
        if num18 == 1 {
            if let Some(t) = world.tile_mut(num11, num22) {
                t.frame_x += 18;
            }
        }
        add_wire(world, num11, num22, num19);
    }
    add_wire_from_point_to_point(world, x2, num3, num11, num12, num19);
    true
}

/// `mayanTrap`'s case 1 (`WorldGen.cs:8521-8624`) — the vertical trap.
#[allow(clippy::too_many_arguments)]
fn mayan_trap_vertical(
    world: &mut World,
    x2: i32,
    num3: i32,
    world_surface: f64,
    spike_solid: bool,
    rng: &mut super::Rng,
) -> bool {
    let (mut num4, mut num5) = (x2, num3);
    while !solid_or_sloped_p2(world, num4, num5, spike_solid) {
        num5 -= 1;
        if (num5 as f64) < world_surface {
            return false;
        }
    }
    let num6 = (num5 - num3).abs();
    if num6 < 3 {
        return false;
    }
    // `:8538-8550`: the colour draw first (unconditional), then the wire
    // overrides — same stream shape as the horizontal arm.
    let mut num7 = rng.range(0, 3);
    if has_wire(world, x2, num3, 0) {
        num7 = 0;
    }
    if has_wire(world, x2, num3, 1) {
        num7 = 1;
    }
    if has_wire(world, x2, num3, 2) {
        num7 = 2;
    }
    let style = if num6 < 16 && rng.range(0, 3) != 0 { 4 } else { 3 };
    if world
        .tile(num4, num5)
        .is_some_and(|t| matches!(t.kind, 135 | 137 | 232 | 237 | 10))
    {
        return false;
    }
    if world
        .tile(num4, num5)
        .is_some_and(|t| t.wall != WALL_TEMPLE_UNSAFE)
    {
        return false;
    }
    if !solid_allow_bottom_slope_p2(world, x2, num3 + 1, spike_solid) {
        slope_tile_p2(world, x2, num3 + 1);
    }
    if !can_pressure_plate_at_p2(world, x2, num3, spike_solid) {
        return false;
    }
    place_plate_tile(world, x2, num3, 6, spike_solid, &mut rng.0);
    place_trap_tile(world, num4, num5, style, &mut rng.0);
    for i in 0..2 {
        let mut num8 = rng.range(1, 5);
        let mut num9 = num4;
        let num10 = if i == 1 { 1 } else { -1 };
        while num8 > 0 {
            num8 -= 1;
            num9 += num10;
            if !solid_p2(world, num9, num5 - 1, spike_solid)
                || solid_or_sloped_p2(world, num9, num5 + 1, spike_solid)
            {
                break;
            }
            place_trap_tile(world, num9, num5, style, &mut rng.0);
            add_wire(world, num9, num5, num7);
        }
    }
    add_wire_from_point_to_point(world, x2, num3, num4, num5, num7);
    true
}

/// `templePart2` (`WorldGen.cs:34853-35061`) — the pass that fills the
/// finished shell: the dart traps, the buried chests, the statues, the
/// workbenches/tables/chairs and the one painting. Every loop picks a
/// random cell in the published bounds and accepts the ones that are
/// unsafe-wall and empty; the counts are the room count scaled, with the
/// C#'s retry caps. `spike_solid` is `true` only for the trap loop (the
/// C#'s `:34889` flip); the C#'s post-pass `tileSolid[232] = false` window
/// outlives the step in the C# chain and is a recorded substitution.
pub(crate) fn pass_temple_part2(
    world: &mut World,
    bounds: Bounds,
    t_rooms: i32,
    world_surface: f64,
    rng: &mut super::Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    hell_chest: &mut usize,
    hell_items: &[u16],
) {
    // A06-0070 / `WorldGen.cs:34853-35061` + `:4349`: `templePart2` runs
    // wholly on the pass's single `genRand` (`Main.rand`, re-seeded once per
    // pass at `WorldGenerator.cs:499`), so the `PlaceTile`/`KillTile` →
    // `SquareTileFrame` framing draws consume the SAME `rng` stream as the
    // loops' `Next` calls.
    let floor_abort = world.height - 300;
    let rooms = t_rooms as f64;
    // The dart traps — the spikes still solid in this window.
    let mut num = rooms * 1.9 * (1.0 + (rng.range(-15, 16) as f64) * 0.01);
    let mut num2 = 0;
    while num > 0.0 {
        let num3 = rng.range(bounds.left, bounds.right);
        let num4 = rng.range(bounds.top, bounds.bottom);
        if world
            .tile(num3, num4)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
        {
            if mayan_trap(world, num3, num4, floor_abort, world_surface, true, rng) {
                num -= 1.0;
                num2 = 0;
            } else {
                num2 += 1;
            }
        } else {
            num2 += 1;
        }
        if num2 > 100 {
            num2 = 0;
            num -= 1.0;
        }
    }
    // The buried chests (style 16; the main item 1293 rides the shared
    // `AddBuriedChest` half, whose stocking hook draws on this pass stream —
    // the C#'s `genRand`, `WorldGen.cs:34898`).
    let mut num5 = rooms * 0.35 * (1.0 + (rng.range(-15, 16) as f64) * 0.01);
    let mut num2 = 0;
    while num5 > 0.0 {
        let num6 = rng.range(bounds.left, bounds.right);
        let num7 = rng.range(bounds.top, bounds.bottom);
        if world
            .tile(num6, num7)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
            && add_buried_chest(world, num6, num7, true, 16, false, stock.as_deref_mut(), rng, hell_chest, hell_items)
        {
            num5 -= 1.0;
            num2 = 0;
        }
        num2 += 1;
        if num2 > 10000 {
            break;
        }
    }
    // The statues (105, styles 43-45).
    let mut num8 = rooms * 1.25 * (1.0 + (rng.range(-25, 36) as f64) * 0.01);
    let mut num2 = 0;
    while num8 > 0.0 {
        num2 += 1;
        let num9 = rng.range(bounds.left, bounds.right);
        let num10 = rng.range(bounds.top, bounds.bottom);
        if world
            .tile(num9, num10)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
        {
            let (mut num11, mut num12) = (num9, num10);
            while !world.tile(num11, num12).is_some_and(|t| t.active()) {
                num12 += 1;
                if num12 > bounds.bottom {
                    break;
                }
            }
            num12 -= 1;
            if num12 <= bounds.bottom {
                let style = rng.range(43, 46);
                if place_statue(world, num11, num12, style, &mut rng.0) {
                    num8 -= 1.0;
                }
            }
        }
        if num2 > 10000 {
            break;
        }
    }
    // The furniture: `Next(3)` — workbench / table / chair.
    let mut num13 = rooms * 1.35 * (1.0 + (rng.range(-15, 26) as f64) * 0.01);
    let mut num2 = 0;
    while num13 > 0.0 {
        num2 += 1;
        let num14 = rng.range(bounds.left, bounds.right);
        let num15 = rng.range(bounds.top, bounds.bottom);
        if world
            .tile(num14, num15)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
        {
            let (mut num16, mut num17) = (num14, num15);
            while !world.tile(num16, num17).is_some_and(|t| t.active()) {
                num17 += 1;
                if num17 > bounds.bottom {
                    break;
                }
            }
            num17 -= 1;
            if num17 <= bounds.bottom {
                let pick = rng.range(0, 3);
                let placed = match pick {
                    0 => place_workbench(world, num16, num17, 10, &mut rng.0),
                    1 => place_table(world, num16, num17, 9, &mut rng.0),
                    _ => place_chair(world, num16, num17, 12, &mut rng.0),
                };
                if placed {
                    num13 -= 1.0;
                }
            }
        }
        if num2 > 10000 {
            break;
        }
    }
    // The one painting (240 style 88), away from the other paintings and
    // the brick.
    let mut num18 = 1;
    if world.width > 4200 {
        num18 += 1;
    }
    if world.width > 6400 {
        num18 += rng.range(0, 2);
    }
    let mut num2 = 0;
    while num18 > 0 {
        num2 += 1;
        let num19 = rng.range(bounds.left, bounds.right);
        let num20 = rng.range(bounds.top, bounds.bottom);
        if world
            .tile(num19, num20)
            .is_some_and(|t| t.wall == WALL_TEMPLE_UNSAFE && !t.active())
        {
            let mut flag = false;
            'near: for i in -70..=70 {
                for j in -70..=70 {
                    let (num21, num22) = (i + num19, j + num20);
                    if !in_world(world, num21, num22, 5) {
                        continue;
                    }
                    let Some(t) = world.tile(num21, num22) else {
                        continue;
                    };
                    if t.active() {
                        if t.kind == 240 {
                            flag = true;
                            break 'near;
                        }
                        if (-4..=4).contains(&i) && (-4..=4).contains(&j) && t.kind == TILE_TEMPLE_BRICK
                        {
                            flag = true;
                            break 'near;
                        }
                    }
                }
            }
            if flag {
                // `:34653-34656`: flagged cells just `continue` and bypass the
                // `num2 > 10000` give-up check below.
                continue;
            }
            if place_painting(world, num19, num20, 88, &mut rng.0) {
                num18 -= 1;
            }
        }
        if num2 > 10000 {
            break;
        }
    }
}

/// The `LihzahrdAltar` pass (`WorldGen.cs:22130-22161`): the 3×2 altar
/// re-write over the published anchor with the same frames, the 3-wide
/// brick base row, then the six `SquareTileFrame` calls — the late anchor
/// safety after the tile passes. The C# writes `active/type/frameX/frameY`
/// IN PLACE (`:22141-22144`) — the wall 87, the liquid and the paint under
/// the altar stand; the base row clears `slope(0)` AND `halfBrick(false)`
/// (`:22147-22148`).
pub(crate) fn pass_lihzahrd_altar(world: &mut World, l_altar_x: i32, l_altar_y: i32) {
    // W4-g83 contract §2: the framing dispatch's genRand stand-in (the
    // `pass_temple_part2` note — the C# pass draws nothing of its own).
    let mut gen_rng = crate::UnifiedRandom::new(world.seed as i32);
    let (x, y) = (l_altar_x, l_altar_y);
    for i in 0..3 {
        for j in 0..2 {
            let (px, py) = (x + i, y + j);
            if !in_world(world, px, py, 0) {
                return;
            }
            let idx = world.index(px, py);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = TILE_ALTAR;
            t.frame_x = (i * 18) as i16;
            t.frame_y = (j * 18) as i16;
        }
        // `:22146-22149`: the base row is written unconditionally (no `x + i`
        // or height guard); the anchor is always inside the temple, so the
        // bounds-safe lookup only protects `index()` from a malformed anchor.
        let py = y + 2;
        if let Some(t) = world.tile_mut(x + i, py) {
            t.flags |= FLAG_ACTIVE;
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.kind = TILE_TEMPLE_BRICK;
        }
    }
    for k in 0..3 {
        for l in 0..2 {
            crate::edit::square_tile_frame_gen_worldgen(world, x + k, y + l, &mut gen_rng);
        }
    }
}
/// The `LihzahrdTemple` pass (`WorldGen.cs:15922-16015` → `makeTemple(x, y)`):
/// the temple box in the jungle cavern below the rock layer — the outer
/// brick shell (the walls 87), the carved room corridors (the walls 87),
/// the altar room with the 3×2 altar, the dart traps (137) embedded in the
/// walls, the chests in the rooms. The bury point comes from the faithful
/// search ([`find_temple_site_with_dungeon_position`]); the published
/// [`TempleBounds`] is the
/// M5-TEMPLE seam (see the module docs for the verbatim/shape-level split).
#[cfg(test)]
pub(crate) fn pass_lihzahrd_temple(
    world: &mut World,
    dungeon_x: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> TempleBounds {
    pass_lihzahrd_temple_with_dungeon_position(world, dungeon_x, dungeon_x, rock_layer, rng)
}

/// `pass_lihzahrd_temple` with `generatingDungeonPositionX` threaded from
/// `GenVars::generating_dungeon_x` for the `!found` fallback (`:16005`).
pub(crate) fn pass_lihzahrd_temple_with_dungeon_position(
    world: &mut World,
    dungeon_x: i32,
    generating_dungeon_x: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> TempleBounds {
    // `WorldGen.cs:15922-16015`: the placement search (or its fallback).
    let (cx, cy) = find_temple_site_with_dungeon_position(
        world,
        dungeon_x,
        generating_dungeon_x,
        rock_layer,
        rng,
    );
    // `makeTemple` (`WorldGen.cs:33751-34611`), the faithful statement order:
    // the room walk, the brick generation, the jitter carve, the corridors,
    // the outerTempled sweeps, the entrance shaft + door, the cleaner sweeps,
    // the widen, the altar, the spikes — then the GenVars publication.
    let walk = make_temple_rooms(
        rng,
        world.width as f64 / 4200.0,
        world.height - 200,
        cx,
        cy,
        world.seeds,
    );
    make_temple_generate_bricks(world, &walk.rooms);
    carve_room_interiors(world, &walk.rooms, rng);
    temple_corridors(world, &walk, (cx, cy), rng);
    // `:33788-33817`: the room-union bounds, inflated ± 10 **before** the
    // sweeps, which is also the value published at the end.
    let bounds = temple_bounds(world, &walk.rooms);
    let inflated = Bounds {
        left: bounds.left - 10,
        right: bounds.right + 10,
        top: bounds.top - 10,
        bottom: bounds.bottom + 10,
    };
    outer_templed_sweeps(world, inflated);
    shaft_and_door(world, (cx, cy), walk.start_dir, rng);
    temple_cleaner_sweeps(world, inflated);
    temple_widen(world, inflated);
    let (l_altar_x, l_altar_y) = altar_spot(world, &walk.rooms, rng);
    temple_spikes(world, &walk.rooms, bounds, rng);
    // `:34231-34235`: the publication — the filled extent (already inflated),
    // the final walk count and the altar anchor.
    TempleBounds {
        t_left: inflated.left,
        t_right: inflated.right,
        t_top: inflated.top,
        t_bottom: inflated.bottom,
        t_rooms: walk.rooms.len() as i32,
        l_altar_x,
        l_altar_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::noise::Rng;
    use crate::seeds::SeedFlags;

    /// An active solid-kind tile patch — the synthetic jungle-grass stand-in.
    fn paint(world: &mut World, x0: i32, x1: i32, y0: i32, y1: i32, kind: u16) {
        for x in x0..x1 {
            for y in y0..y1 {
                let i = world.index(x, y);
                world.tiles[i] = Tile {
                    kind,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
    }

    /// DW-1.1: the room walk on the vanilla large world (scale 1.0 →
    /// `Next(10, 16)` rooms): the room count, the draw ledger (the stream
    /// state — any draw order change shifts it) and the first/last room's
    /// geometry (`WorldGen.cs:33774-33886`). The last room is the resized
    /// altar room (`(int)(Next(55,65) * 1.6)` × `(int)(Next(45,50) * 1.35)`),
    /// the last depth level the C# publishes as the walk's room count.
    #[test]
    fn test_DW_1_1_room_walk_draw_ledger() {
        let mut rng = Rng(0xDEAD_BEEF);
        let walk = make_temple_rooms(&mut rng, 1.0, 1000, 2000, 300, SeedFlags::none());
        let rooms = &walk.rooms;
        assert_eq!(rooms.len(), 13, "the walk's room count");
        // A1-1: the stream is the C# Knuth UnifiedRandom (the old 15/geometry
        // were the xorshift stream); the ledger is the next raw sample,
        // re-pinned on this branch from the Knuth run. a-dungeon-p1
        // (A2-21/A2-22): `num3` now flips the CURRENT direction (so later
        // flips are real) and `num19` resets per room, which moves the walk's
        // draws — re-pinned -454729488 -> 13600941.
        assert_eq!(rng.peek(), 13600941, "the draw ledger");
        let first = rooms[0].rect;
        assert_eq!(
            (first.x, first.y, first.w, first.h),
            (1938, 280, 47, 34),
            "the first room"
        );
        assert_eq!(rooms[0].depth, 0);
        let last = rooms[rooms.len() - 1].rect;
        assert_eq!(
            (last.x, last.y, last.w, last.h),
            (1784, 395, 100, 64),
            "the resized altar room"
        );
        assert_eq!(rooms[rooms.len() - 1].depth, 4);
        // The room shapes stay inside the C#'s rolls and never intersect, and
        // the depth level only grows (the `num13` flip ladder).
        for (i, room) in rooms.iter().enumerate() {
            let (w, h) = (room.rect.w, room.rect.h);
            if i + 1 == rooms.len() {
                assert!((88..=102).contains(&w) && (60..=66).contains(&h));
            } else {
                assert!((25..50).contains(&w) && (20..35).contains(&h));
                assert!(h <= w, "the `num18 = min(num18, num17)` cap");
            }
            for earlier in &rooms[..i] {
                assert!(
                    !room.rect.intersects(&earlier.rect),
                    "room {i} intersects an earlier room"
                );
            }
            if i > 0 {
                assert!(room.depth >= rooms[i - 1].depth, "the depth ladder");
            }
        }
    }

    /// DW-1.1: the last-room resize also fires on the underworld ceiling
    /// (`flag2 = num16 + 70 >= UnderworldLayer - 10`, `WorldGen.cs:33830`):
    /// with the bury point exactly on the boundary the walk collapses to the
    /// single altar room and consumes no intersection draws (the flag2
    /// break skips the retry loop, `:33859-33862`).
    #[test]
    fn test_DW_1_1_underworld_ceiling_collapses_the_walk() {
        // At (2000, 220) with layer 300: 220 + 70 = 290 >= 290 → flag2.
        let mut rng = Rng(0xDEAD_BEEF);
        let walk = make_temple_rooms(&mut rng, 1.0, 300, 2000, 220, SeedFlags::none());
        assert_eq!(walk.rooms.len(), 1, "the walk collapses to one room");
        let room = walk.rooms[0].rect;
        assert!((88..=102).contains(&room.w) && (60..=66).contains(&room.h));
        // The draw ledger: the count draw, the direction, the flip period,
        // the initial Next(25,50)/Next(20,35) rolls, the two resize rolls,
        // the Next(5,10) and the two stagger rolls —
        // no `Next(100)` intersection draws (the ledger is pinned by the
        // state; a retry-loop entry would add two more draws).
        let mut fresh = Rng(0xDEAD_BEEF);
        for _ in 0..10 {
            fresh.next_u32();
        }
        assert_eq!(rng.0, fresh.0, "10 draws, no intersection retry");
    }

    /// DW-1.2: the depth unions + `Inflate(10)` brick the exact C# shape
    /// (`makeTemple_GenerateBricks` `WorldGen.cs:34613-34686`): one union box
    /// per depth level that occurs, the null levels of the C#'s sparse
    /// `DungeonBounds` array skipped — a depth value with no rooms fills
    /// nothing and adds no lines.
    #[test]
    fn test_DW_1_2_depth_union_and_fill() {
        let mut world = World::new("t".into(), 300, 300);
        let rooms = vec![
            TempleRoom {
                rect: Rect { x: 100, y: 100, w: 40, h: 30 },
                depth: 0,
            },
            TempleRoom {
                rect: Rect { x: 130, y: 110, w: 20, h: 20 },
                depth: 0,
            },
            TempleRoom {
                rect: Rect { x: 200, y: 150, w: 10, h: 10 },
                depth: 2, // the level 1 stays empty
            },
        ];
        make_temple_generate_bricks(&mut world, &rooms);
        let brick = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_some_and(|t| t.active() && t.kind == 226)
        };
        // The level-0 union (100..150 × 100..130) inflated to (90..160 ×
        // 90..140): inside filled, the cells just outside not.
        assert!(brick(&world, 95, 95) && brick(&world, 90, 90) && brick(&world, 160, 140));
        assert!(!brick(&world, 89, 90) && !brick(&world, 90, 89) && !brick(&world, 90, 141));
        // The level-2 union (200..210 × 150..160) inflated to (190..220 ×
        // 140..170).
        assert!(brick(&world, 190, 140) && brick(&world, 220, 170));
        assert!(!brick(&world, 189, 140) && !brick(&world, 220, 171));
        // The empty level 1 fills nothing where no room union reaches, and
        // the depth-0↔2 corner lines bridge the two levels: the left line is
        // the L (90,90)→(140,90)→(190,140), so (180,130) sits on its diagonal
        // — right of the level-0 box, left of the level-2 box and off the
        // straight fills — and only that corner line writes it
        // (`WorldGen.cs:34662-34685`).
        assert!(brick(&world, 180, 130), "the depth-0↔2 corner line");
        assert!(!brick(&world, 40, 40) && !brick(&world, 260, 260));
        // The brick write clears the wall (`ClearEverything`, :34271-34274).
        let t = world.tile(95, 95).unwrap();
        assert_eq!(t.wall, 0);
    }

    /// DW-1.2 / F185 c3411: `DungeonBounds.SetBounds` calls `CalculateHitbox`
    /// (`DungeonBounds.cs:265-272`, `:326-338`): the first room of a depth
    /// whose clamped rect collapses past the min edge (`Right <= Left` /
    /// `Bottom <= Top`) bumps Right/Bottom to `Left + 1` / `Top + 1` through
    /// the clamped setters. `UpdateBounds` (`:306-324`) only raises, so this
    /// bump is first-room-only.
    #[test]
    fn test_DW_1_2_first_room_clamped_past_min_edge_bumps_hitbox() {
        let rooms = vec![TempleRoom {
            rect: Rect { x: -100, y: -100, w: 50, h: 50 },
            depth: 0,
        }];
        let levels = depth_bounds(&rooms, 300, 300);
        let b = levels[0].expect("level 0 present");
        assert_eq!(
            (b.left, b.top, b.right, b.bottom),
            (10, 10, 11, 11),
            "CalculateHitbox bumps Right/Bottom to Left+1 / Top+1"
        );
        // Inflate(10) re-clamps (left/top stay 10, right/bottom 21): the fill
        // covers the bumped column/row 21, not just 10..=20.
        let mut world = World::new("t".into(), 300, 300);
        make_temple_generate_bricks(&mut world, &rooms);
        let brick = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_some_and(|t| t.active() && t.kind == 226)
        };
        assert!(brick(&world, 21, 21), "the bumped corner is bricked");
        assert!(!brick(&world, 22, 21) && !brick(&world, 21, 22));
        // The max-edge collapse stays clamped: Right = clamp(Left + 1) = Left.
        let hi = vec![TempleRoom {
            rect: Rect { x: 1000, y: 1000, w: 10, h: 10 },
            depth: 0,
        }];
        let hb = depth_bounds(&hi, 300, 300)[0].expect("level 0 present");
        assert_eq!((hb.left, hb.top, hb.right, hb.bottom), (290, 290, 290, 290));
    }

    /// W4-g43 / F185 c3412: `SolidTile2`'s platform clause survives the
    /// `!halfBrick` tail (`WorldGen.cs:71261`): a platform (19 — `tileSolid`
    /// and `TileID.Sets.Platforms`) with a TOP slope (1/2, `Tile.topSlope`,
    /// `Tile.cs:290-298`) reads solid; a bottom slope (3/4) or a half-brick
    /// platform does not, and a non-platform sloped tile stays non-solid.
    #[test]
    fn w4_g43_solid_tile2_platform_top_slope() {
        let mut world = World::new("t".into(), 300, 300);
        let set = |world: &mut World, x: i32, y: i32, slope: u8, half_brick: bool| {
            let i = world.index(x, y);
            let flags = if half_brick {
                FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK
            } else {
                FLAG_ACTIVE
            };
            world.tiles[i] = Tile {
                kind: 19,
                flags,
                ..Default::default()
            };
            world.tiles[i].set_slope(slope);
        };
        set(&mut world, 150, 150, 0, false);
        assert!(solid_tile2_at(&world, 150, 150), "flat platform is solid");
        set(&mut world, 150, 150, 1, false);
        assert!(solid_tile2_at(&world, 150, 150), "top slope 1 is solid");
        set(&mut world, 150, 150, 2, false);
        assert!(solid_tile2_at(&world, 150, 150), "top slope 2 is solid");
        set(&mut world, 150, 150, 3, false);
        assert!(!solid_tile2_at(&world, 150, 150), "bottom slope 3 is not solid");
        set(&mut world, 150, 150, 4, false);
        assert!(!solid_tile2_at(&world, 150, 150), "bottom slope 4 is not solid");
        set(&mut world, 150, 150, 1, true);
        assert!(!solid_tile2_at(&world, 150, 150), "half-brick platform is not solid");
        let i = world.index(151, 150);
        world.tiles[i] = Tile {
            kind: TILE_TEMPLE_BRICK,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        world.tiles[i].set_slope(1);
        assert!(!solid_tile2_at(&world, 151, 150), "sloped brick is not solid");
    }

    /// DW-1.3: `_Line` (`WorldGen.cs:34730-34769`) bricks the straight walk
    /// and nothing off it.
    #[test]
    fn test_DW_1_3_line_straight() {
        let mut world = World::new("t".into(), 300, 300);
        generate_bricks_line(&mut world, 10, 10, 30, 10, false, false);
        for x in 10..=29 {
            let t = world.tile(x, 10).unwrap();
            assert!(t.active() && t.kind == 226, "the brick at ({x}, 10)");
        }
        // The walk is [start, end) — the `num -= unit step` loop stops before
        // the end cell (`WorldGen.cs:34744-34763`).
        assert!(!world.tile(30, 10).unwrap().active());
        assert!(!world.tile(20, 9).unwrap().active());
    }

    /// DW-1.3: `_Line_StrictAngles` (`WorldGen.cs:34688-34728`) writes the
    /// L: the axis-aligned leg to the corner, then the diagonal leg; the
    /// unused corner-adjacent cells stay untouched.
    #[test]
    fn test_DW_1_3_line_strict_angles_corner() {
        let mut world = World::new("t".into(), 300, 300);
        // start (10,10) → end (30,25), fill_left/fill_upwards false: the
        // origin is (10,25); the end is farther, so the walk starts there and
        // stops on the start's y-axis → the corner (15,10).
        generate_bricks_line_strict_angles(&mut world, 10, 10, 30, 25, false, false);
        let brick = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_some_and(|t| t.active() && t.kind == 226)
        };
        for x in 10..=15 {
            assert!(brick(&world, x, 10), "the horizontal leg at ({x}, 10)");
        }
        assert!(brick(&world, 30, 25), "the diagonal leg reaches the end");
        assert!(!brick(&world, 20, 10), "the corner branch is not a straight line");
        assert!(!brick(&world, 15, 15));
    }

    /// DW-1.3: the StrictAngles 500-step cap falls back to the straight line
    /// (`WorldGen.cs:34709-34722`) — the long diagonal still bricks.
    #[test]
    fn test_DW_1_3_line_strict_angles_cap_falls_back_to_straight() {
        let mut world = World::new("t".into(), 3000, 3000);
        // The corner walk would need ~1950 steps (> 500).
        generate_bricks_line_strict_angles(&mut world, 100, 100, 2000, 2050, false, false);
        let brick = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_some_and(|t| t.active() && t.kind == 226)
        };
        assert!(brick(&world, 101, 101));
        // The cap fires → the straight `_Line` fallback runs, so the adopted
        // line is the ~2000-step diagonal (a truncated 500-step L would stop
        // around 1000 bricks). The end cell is never written.
        let bricks = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 226)
            .count();
        assert!(
            bricks > 1200,
            "the 500-step cap fell back to the straight line ({bricks} bricks)"
        );
        assert!(!brick(&world, 2000, 2050), "the fallback line stops before the end");
    }

    /// DW-1.3: `_Line`'s 2000-step cap (`WorldGen.cs:34741-34747`) stops the
    /// walk; the cells past the cap stay untouched.
    #[test]
    fn test_DW_1_3_line_cap_aborts() {
        let mut world = World::new("t".into(), 3000, 3000);
        // A ~4242-step diagonal: the cap stops at write 1999 (≈ (1423,
        // 1423)); (1500, 1500) is past it.
        generate_bricks_line(&mut world, 10, 10, 2900, 2900, false, false);
        let brick = |world: &World, x: i32, y: i32| {
            world.tile(x, y).is_some_and(|t| t.active() && t.kind == 226)
        };
        assert!(brick(&world, 1423, 1423), "the last capped write");
        assert!(!brick(&world, 1500, 1500), "past the cap");
        assert!(!brick(&world, 2900, 2900), "the line never reaches the end");
    }

    /// DW-1.3: `_Line_FillY` (`WorldGen.cs:34771-34810`) closes a vertical
    /// gap down to the next brick and stops there.
    #[test]
    fn test_DW_1_3_fill_y_closes_the_gap() {
        let mut world = World::new("t".into(), 300, 300);
        // The pre-existing brick the scan stops at.
        let i = world.index(50, 60);
        world.tiles[i].kind = 226;
        world.tiles[i].flags |= FLAG_ACTIVE;
        generate_bricks_line_fill_y(&mut world, false, -1, 50, 20);
        for y in 21..60 {
            let t = world.tile(50, y).unwrap();
            assert!(t.active() && t.kind == 226, "the gap fill at (50, {y})");
        }
        assert!(!world.tile(50, 61).unwrap().active(), "the fill stops at the brick");
        assert!(!world.tile(50, 20).unwrap().active(), "the anchor cell is not filled");
    }

    /// DW-1.3: `_Line_FillX` (`WorldGen.cs:34812-34851`) closes a horizontal
    /// gap to the right, up to the next brick.
    #[test]
    fn test_DW_1_3_fill_x_closes_the_gap() {
        let mut world = World::new("t".into(), 300, 300);
        let i = world.index(70, 50);
        world.tiles[i].kind = 226;
        world.tiles[i].flags |= FLAG_ACTIVE;
        generate_bricks_line_fill_x(&mut world, false, -1, 30, 50);
        for x in 31..70 {
            let t = world.tile(x, 50).unwrap();
            assert!(t.active() && t.kind == 226, "the gap fill at ({x}, 50)");
        }
        assert!(!world.tile(71, 50).unwrap().active(), "the fill stops at the brick");
        assert!(!world.tile(30, 50).unwrap().active(), "the anchor cell is not filled");
    }

    /// DW-1.3: the FillY scan guards — the 300-step cap and the world edge
    /// leave the cell untouched (`WorldGen.cs:34792`), so a gap with no
    /// brick at the end fills nothing.
    #[test]
    fn test_DW_1_3_fill_y_guards_abort_without_writes() {
        let mut world = World::new("t".into(), 300, 300);
        generate_bricks_line_fill_y(&mut world, false, -1, 50, 20);
        for y in 21..300 {
            assert!(
                !world.tile(50, y).unwrap().active() && world.tile(50, y).unwrap().kind == 0,
                "the scan burned its 300 steps and wrote nothing at y={y}"
            );
        }
        // The edge guard: an anchor close to the bottom aborts too.
        let mut near = World::new("t".into(), 300, 300);
        generate_bricks_line_fill_y(&mut near, true, -1, 50, 280);
        for y in 0..280 {
            assert!(!near.tile(50, y).unwrap().active(), "the edge guard at y={y}");
        }
    }

    /// DW-1.4: the underworld-ceiling test uses the value the pass computes
    /// — `UnderworldLayer = maxTilesY - 200` (`Main.cs:3000`) — and the
    /// boundary is exact: at the layer the walk collapses, one row lower it
    /// does not. The layer here is derived from a world height so the formula
    /// (`height - 200`), not a bare literal, is what the assertion pins.
    #[test]
    fn test_DW_1_4_last_room_trigger_uses_depth_minus_200() {
        let height = 480;
        let layer = height - 200;
        // The pass passes `world.height - 200` (temple.rs:3045); at
        // `start + 70 == layer - 10` the walk collapses ...
        let start = layer - 10 - 70;
        let mut collapsed = Rng(0xDEAD_BEEF);
        let walk = make_temple_rooms(&mut collapsed, 1.0, layer, 2000, start, SeedFlags::none());
        assert_eq!(walk.rooms.len(), 1, "start + 70 >= {layer} - 10");
        // ... and one row lower (the raw height, not `height - 200`) it does not.
        let mut normal = Rng(0xDEAD_BEEF);
        let walk = make_temple_rooms(&mut normal, 1.0, layer + 1, 2000, start, SeedFlags::none());
        assert!(walk.rooms.len() > 1, "start + 70 < {} - 10", layer + 1);
    }

    /// DW-6.1: the acceptance semantics — with the whole vanilla y band
    /// painted as jungle grass (60), the first sample is accepted: the bury
    /// point sits on active tile 60, inside the C# x reach for `num3 = 0.25`
    /// and a Right dungeon (`dungeonSide = 1`, `dungeon_x = 600 > 800/2`):
    /// `(0.15·maxTilesX, 0.4·maxTilesX]` real-valued, which after the `(int)`
    /// truncation is the inclusive integer reach `[120, 320]` — and
    /// the y band `[(int)rockLayer, maxTilesY - 600)`. The draw ledger: the
    /// search consumed exactly 2 draws (the y `Next` then the x
    /// `NextDouble`), so the stream state equals a fresh rng after 2 draws.
    #[test]
    fn test_DW_6_1_search_accepts_jungle_grass() {
        let mut world = World::new("t".into(), 800, 800);
        // The band rows (50..200) painted slightly past the x reach edges
        // (118..322 covers [120, 320]) so the first sample always hits.
        paint(&mut world, 118, 322, 48, 202, 60);
        let mut rng = Rng(0xDEAD_BEEF);
        let site = find_temple_site(&world, 600, 50.0, &mut rng);
        assert!(site.0 >= 120 && site.0 <= 320, "x reach ({})", site.0);
        assert!(site.1 >= 50 && site.1 < 200, "y band ({})", site.1);
        let t = world.tile(site.0, site.1).unwrap();
        assert!(t.active() && t.kind == 60, "the bury point is jungle grass");
        // The draw ledger: `Next(num4, num5)` then `NextDouble()`.
        let mut fresh = Rng(0xDEAD_BEEF);
        fresh.next_u32();
        fresh.next_u32();
        assert_eq!(rng.0, fresh.0, "the search draws exactly y then x-fraction");
    }

    /// DW-6.1: a Left dungeon (`dungeon_x <= width/2`, e.g. 300 on W=800)
    /// flips the x reach to the opposite side — the C# `-dungeonSide`
    /// multiplier (`WorldGen.cs:15940`) gives `(0.6·W, 0.85·W]` = the
    /// integer reach `[480, 679]` after the `(int)` truncation.
    #[test]
    fn test_DW_6_1_left_dungeon_searches_the_right_half() {
        let mut world = World::new("t".into(), 800, 800);
        paint(&mut world, 478, 682, 48, 202, 60);
        let mut rng = Rng(0xDEAD_BEEF);
        let site = find_temple_site(&world, 300, 50.0, &mut rng);
        assert!(site.0 >= 480 && site.0 < 680, "left-dungeon x reach ({})", site.0);
        assert!(site.1 >= 50 && site.1 < 200, "y band ({})", site.1);
        let t = world.tile(site.0, site.1).unwrap();
        assert!(t.active() && t.kind == 60, "the bury point is jungle grass");
    }

    /// DW-6.1: the widening valve + the tile-60-only acceptance. Jungle grass
    /// exists only in the `num3 = 0.35`-exclusive reach `[0.05·W, 0.10·W)`
    /// (at 0.25 the reach starts past 0.15·W, at 0.30 past 0.10·W; the lower
    /// edge 40 is inclusive after the `(int)` truncation); every
    /// earlier sample lands on mud (59) and must not accept. The site can
    /// therefore only come from the two 1,000,000-attempt widening stages
    /// (0.25 → 0.30 → 0.35) — the C# counter semantics
    /// (`WorldGen.cs:15989-16001`, `Math.Min` landing `num3` exactly on 0.35).
    #[test]
    fn test_DW_6_1_search_widens_and_accepts_only_tile_60() {
        let mut world = World::new("t".into(), 800, 800);
        // Mud across the whole reach, then grass only in the widened reach.
        paint(&mut world, 40, 322, 48, 202, 59);
        paint(&mut world, 40, 80, 48, 202, 60);
        let mut rng = Rng(42);
        let site = find_temple_site(&world, 600, 50.0, &mut rng);
        assert!(site.0 >= 40 && site.0 < 80, "the widened-reach x ({})", site.0);
        assert!(site.1 >= 50 && site.1 < 200, "y band ({})", site.1);
        let t = world.tile(site.0, site.1).unwrap();
        assert!(t.active() && t.kind == 60, "the bury point is jungle grass");
    }

    /// DW-6.1: the sub-vanilla valve — a PORT-ONLY deviation (documented on
    /// [`find_temple_site`]): on `maxTilesY - 600 <= 0` the vanilla y band
    /// cannot exist in-world, so the port skips straight to the fallback
    /// position (`x = maxTilesX - generatingDungeonPositionX`, `y =
    /// (int)rockLayer + 100`, `WorldGen.cs:16005-16006`), consuming no draws.
    /// The C# LihzahrdTemple pass has NO such valve (`WorldGen.cs:15926-16013`):
    /// `num4 = (int)Main.rockLayer; num5 = Main.maxTilesY - 600; if (num4 >
    /// num5 - 1) num4 = num5 - 1;` then `genRand.Next(num4, num5)` (`:15939`)
    /// and `Main.tile[num7, num6]` with a negative `num6` (`:15983`) — a
    /// sub-vanilla world would throw IndexOutOfRange in C# (vanilla's smallest
    /// world is 4200×1200, where the band floor is 600).
    #[test]
    fn test_DW_6_1_degenerate_band_goes_to_the_fallback() {
        let world = World::new("t".into(), 500, 500);
        let mut rng = Rng(999);
        let site = find_temple_site(&world, 300, 50.0, &mut rng);
        assert_eq!(site, (500 - 300, 50 + 100), "the fallback position");
        assert_eq!(rng.0, Rng(999).0, "the valve skips the loop without drawing");
    }

    /// c31821: the `!found` fallback mirrors `generatingDungeonPositionX`
    /// (`WorldGen.cs:16005`), not the Reset `dungeonLocation` column, while
    /// the dungeon side still comes from the Reset column.
    #[test]
    fn test_fallback_uses_generating_dungeon_position_x() {
        let world = World::new("t".into(), 500, 500);
        let mut rng = Rng(999);
        let site = find_temple_site_with_dungeon_position(&world, 300, 111, 50.0, &mut rng);
        assert_eq!(site, (500 - 111, 50 + 100), "the generatingDungeonPositionX fallback");
    }

    /// DW-7.1 (the batch-5-6 review note): the 11-stage give-up branch
    /// (`WorldGen.cs:15989-16001`) — a world with no jungle grass anywhere in
    /// the sampled band never accepts: the search widens 0.25 → 0.30 → 0.35,
    /// then runs 11 more 1,000,000-attempt stages at the cap (`num > 10`)
    /// and gives up to the C# fallback (`:16003-16013`). The draw ledger pins
    /// the full counter ladder — 13 widen-stage runs × 1,000,002 attempts ×
    /// 2 draws; a break one stage early would be 2,000,004 draws short.
    #[test]
    fn test_DW_7_1_temple_search_gives_up_after_eleven_cap_stages() {
        let world = World::new("t".into(), 800, 800); // no tile 60 anywhere
        let mut rng = Rng(0x5EED_5EED);
        let site = find_temple_site(&world, 300, 50.0, &mut rng);
        assert_eq!(site, (800 - 300, 50 + 100), "the C# fallback position");
        // The exact attempt ladder: two stages to reach the 0.35 cap + the
        // eleven cap stages, every stage 1,000,002 attempts (the
        // post-increment compare), 2 draws per attempt (the y `Next` + the
        // x `NextDouble`).
        let mut fresh = Rng(0x5EED_5EED);
        for _ in 0..13 * 1_000_002 {
            fresh.next_u32();
            fresh.next_u32();
        }
        assert_eq!(rng.0, fresh.0, "the full 11-stage give-up ladder consumed");
    }

    /// DW-6.1 → DW-2.2: the pass now publishes the FAITHFUL bound — the
    /// room-union ± 10 of the walk (`WorldGen.cs:34138-34167`, published
    /// `:34606-34610`) instead of the stub box, `t_rooms` is the final walk
    /// count and the altar anchor is the 3×2's top-left (`:34369-34370`).
    /// The 512-tall world has no vanilla y band (`maxTilesY - 600 <= 0`), so
    /// the port's sub-vanilla valve takes the C# fallback formula
    /// (`WorldGen.cs:16005-16006`: x = maxTilesX - dungeon_x, y = rockLayer +
    /// 100; the C# pass itself has no valve, `:15926-16013`) and the walk rolls a
    /// single resized room (the sub-vanilla scale collapses `Next(10, 16)`
    /// to one room).
    #[test]
    fn test_DW_2_2_step_publishes_faithful_bounds_and_altar_anchor() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let bounds = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        let (bx, by) = (212, 150); // the deterministic fallback bury point
        assert_eq!(bounds.t_rooms, 1, "t_rooms — the sub-vanilla one-room walk");
        // The single resized room (97 × 60) ± 10. A1-1: re-pinned from the
        // Knuth-stream run (the old (240,354,113,195) was the xorshift stream).
        assert_eq!(
            (
                bounds.t_left,
                bounds.t_right,
                bounds.t_top,
                bounds.t_bottom
            ),
            (243, 360, 123, 203),
            "the published bounds {:?}",
            bounds
        );
        let _ = (bx, by);
        assert!(
            bounds.t_left <= bounds.l_altar_x
                && bounds.l_altar_x + 2 < bounds.t_right
                && bounds.t_top <= bounds.l_altar_y
                && bounds.l_altar_y + 1 < bounds.t_bottom,
            "the anchor sits inside the bounds ({},{})",
            bounds.l_altar_x,
            bounds.l_altar_y
        );
        // The 3×2 altar with the faithful frames (frameX = i·18, frameY =
        // j·18 — `Place3x2` writes the same layout style 0).
        for i in 0..3i32 {
            for j in 0..2i32 {
                let t = world
                    .tile(bounds.l_altar_x + i, bounds.l_altar_y + j)
                    .unwrap();
                assert!(
                    t.active()
                        && t.kind == TILE_ALTAR
                        && t.frame_x == (i * 18) as i16
                        && t.frame_y == (j * 18) as i16,
                    "the altar tile ({i},{j}) kind {} frames ({},{})",
                    t.kind,
                    t.frame_x,
                    t.frame_y
                );
            }
        }
    }

    /// DW-2.1: the full pass on the fallback world writes the temple family —
    /// the Lihzahrd brick (226), the unsafe wall (87, the only wall the C#
    /// writes — `templeCleaner`/corridors/carve), the 3×2 altar (237), the
    /// Lihzahrd door (10, three rows) and the wooden spikes (232). The
    /// faithful C# writes NO wall 112 (the "safe" constant is only read
    /// back, `WorldGen.cs:61300`).
    #[test]
    fn test_DW_2_1_full_temple_family_on_the_fallback_world() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let bounds = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        let count = |kind: u16| {
            world
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        let walls = |wall: u16| world.tiles.iter().filter(|t| t.wall == wall).count();
        assert!(count(226) > 800, "the temple brick ({})", count(226));
        assert_eq!(count(237), 6, "the altar tiles ({})", count(237));
        assert!(walls(87) > 500, "the unsafe temple walls ({})", walls(87));
        assert_eq!(walls(112), 0, "the faithful C# writes no safe wall");
        assert!(count(232) >= 5, "the spikes ({})", count(232));
        // The door: three rows of tile 10 with the Lihzahrd style (frameY
        // 594/612/630 = 54·11 + row·18, frameX the swing variant).
        let door: Vec<_> = world
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.active() && t.kind == 10)
            .map(|(i, t)| (i, *t))
            .collect();
        assert_eq!(door.len(), 3, "the door tiles ({})", door.len());
        for (_, t) in &door {
            assert!(
                (594..=630).contains(&t.frame_y) && (t.frame_y - 594) % 18 == 0,
                "the Lihzahrd door frameY ({})",
                t.frame_y
            );
            assert!((0..=36).contains(&t.frame_x));
        }
        // The bounds contain the whole family.
        assert!(bounds.t_left > 0 && bounds.t_right < world.width);
    }

    /// DW-2.3: the door branch — with the up-anchor solid the door writes;
    /// without any anchor it refuses (the vanilla no-door case, no tiles
    /// written, no rng consumed).
    #[test]
    fn test_DW_2_3_door_refuses_without_an_anchor() {
        let mut world = World::new("t".into(), 64, 64);
        let mut rng = Rng(11);
        // The solid frame at rows 17-19 and the mouth floor at row 23: the
        // up branch reads j-3 = 19 solid, j-2 = 20 and j-1 = 21 clear, and
        // `PlaceDoor`'s own check wants the floor at j+1 = 23.
        for x in 30..34 {
            for y in [17, 18, 19, 23] {
                let i = world.index(x, y);
                world.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        assert!(place_temple_door(&mut world, 32, 22, 11, &mut rng));
        let door = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 10)
            .count();
        assert_eq!(door, 3);
        // The refusal: a flat empty world has no anchor.
        let mut empty = World::new("t".into(), 64, 64);
        let mut rng = Rng(11);
        let before = rng.0.clone();
        assert!(!place_temple_door(&mut empty, 32, 22, 11, &mut rng));
        assert_eq!(rng.0, before, "no draws on refusal");
    }

    /// DW-2.4: determinism — the same seed twice gives identical worlds.
    #[test]
    fn test_DW_2_4_temple_is_deterministic() {
        let run = || {
            let mut world = World::new("t".into(), 512, 512);
            let mut rng = Rng(7);
            let b = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
            (b, world.tiles.clone())
        };
        let (a, tiles_a) = run();
        let (b, tiles_b) = run();
        assert_eq!(a, b, "the published bounds");
        assert!(tiles_a == tiles_b, "the tile-for-tile worlds");
    }

    /// DW-2.5: the altar's 1000-try cap — a last room whose 3×2 body can
    /// never be empty forces the hand-built fallback (`WorldGen.cs:34377-34433`):
    /// the brick pad, the cleared 5×3 and the 3×2 written directly with
    /// `frameX = i·18`, `frameY = j·18`.
    #[test]
    fn test_DW_2_5_altar_falls_back_after_1000_tries() {
        let mut world = World::new("t".into(), 300, 300);
        // The room fully bricked: every Place3x2 attempt finds an occupied
        // body and refuses.
        for x in 100..200 {
            for y in 100..160 {
                let i = world.index(x, y);
                world.tiles[i] = Tile {
                    kind: TILE_TEMPLE_BRICK,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let rooms = vec![TempleRoom {
            rect: Rect {
                x: 100,
                y: 100,
                w: 100,
                h: 60,
            },
            depth: 0,
        }];
        let mut rng = Rng(3);
        let anchor = altar_spot(&mut world, &rooms, &mut rng);
        // The 1000-try cap is observable only through the stream: every
        // attempt draws two `Next(0, 30)` rolls (x then y, `:34364-34365`)
        // and the fallback two `Next(-10, 11)` rolls (`:34379-34380`) —
        // 1000 × 2 + 2 = 2002 draws (`WorldGen.cs:34361-34433`).
        let mut fresh = Rng(3);
        for _ in 0..2002 {
            fresh.next_u32();
        }
        assert_eq!(rng.0, fresh.0, "1000 attempts + the fallback's two rolls");
        // The fallback's 3×2 with the direct frames.
        for i in 0..3i32 {
            for j in 0..2i32 {
                let t = world
                    .tile(anchor.0 + i, anchor.1 + j)
                    .expect("the fallback altar tile");
                assert!(
                    t.active()
                        && t.kind == TILE_ALTAR
                        && t.frame_x == (i * 18) as i16
                        && t.frame_y == (j * 18) as i16,
                    "the fallback altar ({i},{j}) frames ({},{})",
                    t.frame_x,
                    t.frame_y
                );
            }
        }
    }

    /// DW-2.5: the sub-vanilla near-bound guard — a small world whose walk
    /// runs the bounds to the edge keeps every temple write inside the world
    /// (the port's `in_world` guards stand where the C# relies on the jungle
    /// cavern's margin).
    #[test]
    fn test_DW_2_5_sub_vanilla_bounds_stay_in_world() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(5);
        // A 512-tall world skips the vanilla bury search (the documented
        // valve: `height - 600 <= 0`), so the fallback bury point mirrors the
        // dungeon entrance and any terrain paint would be dead setup. The walk
        // and its writes are still exercised.
        let bounds = pass_lihzahrd_temple(&mut world, 10, 50.0, &mut rng);
        assert_eq!(bounds.t_rooms, 1, "the one-room walk");
        assert!(
            bounds.t_right > bounds.t_left && bounds.t_bottom > bounds.t_top,
            "{:?}",
            bounds
        );
        assert!(bounds.t_top > 0 && bounds.t_bottom < world.height, "{:?}", bounds);
        // The published extent (rooms + the ±10 inflation) stays inside the
        // world: the room walk cannot run off the x edge.
        assert!(
            bounds.t_left >= 0 && bounds.t_right <= world.width,
            "{:?}",
            bounds
        );
    }
    /// DW-3.1: the dart traps plate (135, `frameY = 18 * 6` = the style-6
    /// `Place1x1` write) with the dart column (137, `frameY = 18 * style` —
    /// the wall styles 1/2 and the vertical styles 3/4), plus the wire run:
    /// at least one wire colour is laid inside the published bounds.
    #[test]
    fn test_DW_3_1_dart_traps_plate_traps_and_wire() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let b = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        let bounds = Bounds {
            left: b.t_left,
            top: b.t_top,
            right: b.t_right,
            bottom: b.t_bottom,
        };
        pass_temple_part2(&mut world, bounds, b.t_rooms, 300.0, &mut rng, None, &mut 0, &[]);
        let plates: Vec<_> = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 135)
            .collect();
        assert!(!plates.is_empty(), "the pressure plates");
        for p in &plates {
            assert_eq!(p.frame_y, 108, "the style-6 plate (frameY = 18 * 6)");
            assert_eq!(p.frame_x, 0);
        }
        let darts: Vec<_> = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 137)
            .collect();
        assert!(!darts.is_empty(), "the dart traps");
        for d in &darts {
            assert!(
                matches!(d.frame_y, 18 | 36 | 54 | 72),
                "the trap frameY ({}) — styles 1/2/3/4",
                d.frame_y
            );
        }
        // The wire run: at least one coloured wire inside the temple bounds.
        let mut wired = 0;
        for x in bounds.left..bounds.right {
            for y in bounds.top..bounds.bottom {
                for color in [
                    crate::wiring::WireColor::Red,
                    crate::wiring::WireColor::Blue,
                    crate::wiring::WireColor::Green,
                ] {
                    if world.wires.get(x, y, color) {
                        wired += 1;
                    }
                }
            }
        }
        assert!(wired > 0, "the wire run inside the bounds ({})", wired);
    }

    /// DW-3.2: the buried chests place through the TileObject route — the
    /// 2×2 chest 21 with the style-16 frames (`frameX = 36 * 16 + col * 18`
    /// = 576/594, `frameY = row * 18`) on a wall-87 cell above a floor; the
    /// near-chest refusal keeps the `notNearOtherChests` contract.
    #[test]
    fn test_DW_3_2_buried_chest_style_16_frames() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let b = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        let bounds = Bounds {
            left: b.t_left,
            top: b.t_top,
            right: b.t_right,
            bottom: b.t_bottom,
        };
        pass_temple_part2(&mut world, bounds, b.t_rooms, 300.0, &mut rng, None, &mut 0, &[]);
        let chests: Vec<_> = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 21)
            .collect();
        assert!(!chests.is_empty(), "the buried chests");
        for c in &chests {
            assert!(
                matches!(c.frame_x, 576 | 594),
                "the style-16 chest frameX ({})",
                c.frame_x
            );
            assert!(matches!(c.frame_y, 0 | 18), "the chest frameY ({})", c.frame_y);
        }
        // The direct refusal path: a walled pocket with a brick floor under
        // the 2×2 chest (body rows ny-1..=ny, floor at ny+1) — the floor is
        // what AddBuriedChest's `if (!SolidTile(i, k)) continue;` scan
        // (`WorldGen.cs:36376`) needs, so the positive control places
        // without the near chest. Then seed an active chest at (nx-2, ny) and
        // assert the `notNearOtherChests: true` gate
        // (`Chest.NearOtherChests`, WorldGen.cs:58411) refuses.
        let (nx, ny) = (150, 150);
        let mut clean = World::new("t".into(), 512, 512);
        pocket(&mut clean, 130, 170, 140, ny + 1);
        assert!(
            place_buried_chest(&mut clean, nx, ny, true, 16),
            "the positive control places on the pocket floor"
        );
        let mut near = World::new("t".into(), 512, 512);
        pocket(&mut near, 130, 170, 140, ny + 1);
        let ni = near.index(nx - 2, ny);
        near.tiles[ni].kind = 21;
        near.tiles[ni].flags |= FLAG_ACTIVE;
        assert!(
            near_other_chests(&near, nx - 1, ny - 1),
            "the seeded near chest is inside the ±25×±8 window"
        );
        assert!(
            !place_buried_chest(&mut near, nx, ny, true, 16),
            "a near chest refuses the notNearOtherChests placement"
        );
    }

    /// DW-3.3: the furniture family carries the faithful frames — the chair
    /// 15 style 12 (`frameY = 40 * 12 + row * 18` = 480/498, `frameX` 0),
    /// the statues 105 (`frameX = 36 * style + col * 18`, styles 43-45) and
    /// the painting 240 style 88 through `Place3x3Wall`'s 36-fold
    /// (W4-g43): style 88 → row 2 / style 16, so `frameX = 54 * 16 + col * 18`
    /// = 864/882/900 and `frameY = 108 + row * 18` = 108/126/144 over the FULL
    /// 3×3, when the near-checks let one through.
    #[test]
    fn test_DW_3_3_furniture_frames() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let b = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        let bounds = Bounds {
            left: b.t_left,
            top: b.t_top,
            right: b.t_right,
            bottom: b.t_bottom,
        };
        pass_temple_part2(&mut world, bounds, b.t_rooms, 300.0, &mut rng, None, &mut 0, &[]);
        let chairs: Vec<_> = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 15)
            .collect();
        assert!(!chairs.is_empty(), "the chairs");
        for c in &chairs {
            assert!(
                matches!(c.frame_y, 480 | 498),
                "the chair frameY ({}) — style 12 on the 40-px stride",
                c.frame_y
            );
            assert_eq!(c.frame_x, 0);
        }
        let statues: Vec<_> = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 105)
            .collect();
        assert!(!statues.is_empty(), "the statues");
        let mut columns = [false; 2];
        for s in &statues {
            let col = (s.frame_x % 36) / 18;
            let style = s.frame_x / 36;
            assert_eq!(s.frame_x % 18, 0, "the statue frameX step ({})", s.frame_x);
            assert!(
                (43..=45).contains(&style),
                "the statue style ({})",
                style
            );
            assert!(col == 0 || col == 1, "the statue column ({col})");
            columns[col as usize] = true;
            assert!(
                s.frame_y == 0 || s.frame_y == 18 || s.frame_y == 36,
                "the statue row ({})",
                s.frame_y
            );
        }
        assert!(
            columns[0] && columns[1],
            "both statue columns (frameX % 36 = 0 and 18) appear"
        );
        // The painting 240 frames are pinned by the direct writer witness
        // `w4_g43_painting_place3x3wall_fold` (exact 864/882/900 ×
        // 108/126/144 over the full 3×3): the part-2 near-checks may refuse
        // every `Place3x3Wall` attempt here, so no vacuous claim is made
        // (`WorldGen.cs:44692-44730`).
    }

    /// DW-3.5: the `LihzahrdAltar` re-write keeps the anchor's 3×2 and its
    /// base row — idempotent over the temple pass's own write (the same six
    /// tiles, the same frames, the brick row at +2).
    #[test]
    fn test_DW_3_5_altar_rewrite_is_idempotent() {
        let mut world = World::new("t".into(), 512, 512);
        let mut rng = Rng(7);
        let b = pass_lihzahrd_temple(&mut world, 300, 50.0, &mut rng);
        pass_lihzahrd_altar(&mut world, b.l_altar_x, b.l_altar_y);
        for i in 0..3i32 {
            for j in 0..2i32 {
                let t = world.tile(b.l_altar_x + i, b.l_altar_y + j).unwrap();
                assert!(
                    t.active()
                        && t.kind == TILE_ALTAR
                        && t.frame_x == (i * 18) as i16
                        && t.frame_y == (j * 18) as i16,
                    "the altar tile ({i},{j})"
                );
            }
            let base = world.tile(b.l_altar_x + i, b.l_altar_y + 2).unwrap();
            assert!(base.active() && base.kind == TILE_TEMPLE_BRICK, "the base row");
        }
        // The actual idempotence replay: a second re-write over the same anchor
        // leaves the stored tile state byte-identical.
        let snapshot = world.tiles.clone();
        pass_lihzahrd_altar(&mut world, b.l_altar_x, b.l_altar_y);
        assert_eq!(world.tiles, snapshot, "a == b idempotence");
    }

    /// DW-3.6: `mayanTrap`'s scans stay inside the world and honour the
    /// `maxTilesY - 300` floor abort — on a 300-tall world the real abort is
    /// 0, so the floor walk refuses with zero tile writes; a 1000-tall world
    /// gives the real abort 700 and lets the trap place inside the array.
    #[test]
    fn test_DW_3_6_mayan_trap_guards_stay_in_world() {
        let mut world = World::new("t".into(), 300, 300);
        let mut rng = Rng(13);
        // A trap attempt at the very bottom edge: the real C# abort
        // (`maxTilesY - 300`, 0 here) refuses after the direction draw (no
        // panic, no OOB write, no tile change).
        let before = world.tiles.clone();
        for _ in 0..8 {
            let abort = world.height - 300;
            assert!(
                !mayan_trap(&mut world, 150, 290, abort, 200.0, true, &mut rng),
                "the maxTilesY - 300 abort refuses in a 300-tall world"
            );
        }
        assert_eq!(world.tiles, before, "the refused trap writes no tiles");
        assert_eq!(world.tiles.len(), 300 * 300);
        // And with a wall-87 pocket whose floor sits BELOW the scan start in a
        // world tall enough that `height - 300` exceeds the floor, the trap
        // places: the plate (135) and the dart column (137) land inside the
        // 1000-tall world (seed 1 → the horizontal arm, as in w4_g43).
        let mut world = World::new("t".into(), 300, 1000);
        pocket(&mut world, 101, 140, 140, 150);
        let mut rng = Rng(1);
        let abort = world.height - 300;
        let placed = mayan_trap(&mut world, 120, 145, abort, 200.0, true, &mut rng);
        assert!(placed, "the trap places inside the 1000-tall world (abort {abort})");
        assert!(
            world.tiles.iter().any(|t| t.active() && t.kind == 135),
            "the pressure plate"
        );
        assert!(
            world.tiles.iter().any(|t| t.active() && t.kind == 137),
            "the dart column"
        );
        assert_eq!(world.tiles.len(), 300 * 1000);
    }

    // --- W4-g43: the temple residuals witnesses (WRITTEN NOT RUN — no
    // compiler on this branch; the gate runs them). Every witness replays
    // a == b where a stream is involved.

    /// A wall-87 air pocket with a brick floor — the trap/chest test rig.
    /// The pocket spans `x0..x1` at rows `y0..y1` (air, wall 87); the floor
    /// row `y1` is active Lihzahrd brick; the side columns `x0-1`/`x1` are
    /// active brick with wall 87 from `y0-10` down to the floor.
    fn pocket(world: &mut World, x0: i32, x1: i32, y0: i32, y1: i32) {
        for x in x0..x1 {
            for y in y0..y1 {
                let i = world.index(x, y);
                world.tiles[i] = Tile {
                    wall: WALL_TEMPLE_UNSAFE,
                    ..Default::default()
                };
            }
            let i = world.index(x, y1);
            world.tiles[i] = Tile {
                kind: TILE_TEMPLE_BRICK,
                wall: WALL_TEMPLE_UNSAFE,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        for x in [x0 - 1, x1] {
            for y in (y0 - 10)..=y1 {
                let i = world.index(x, y);
                world.tiles[i] = Tile {
                    kind: TILE_TEMPLE_BRICK,
                    wall: WALL_TEMPLE_UNSAFE,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
    }

    /// W4-g43 / F185 c3414: `WorldGen.PlaceTile`'s pre-Clear
    /// (`WorldGen.cs:60070-60073`) runs on the inactive anchor BEFORE the
    /// furniture dispatch and each `Place*` guard (cases 14/15/18/105/240 at
    /// `:60584`/`:60636`/`:60653`/`:60673`/`:60535`) — a refused placement
    /// still clears the anchor's stored type/frames/paint/slope/half-brick.
    #[test]
    fn w4_g43_furniture_preclear_runs_before_guards() {
        fn stale(world: &mut World, x: i32, y: i32) {
            let i = world.index(x, y);
            world.tiles[i] = Tile {
                kind: 226,
                frame_x: 54,
                frame_y: 18,
                flags: crate::tile::FLAG_HALF_BRICK,
                ..Default::default()
            };
            world.tiles[i].set_paint(7);
            world.tiles[i].set_slope(3);
        }
        fn assert_cleared(world: &World, x: i32, y: i32, what: &str) {
            let t = world.tile(x, y).unwrap();
            assert!(!t.active(), "{what}: still inactive");
            assert_eq!(t.kind, 0, "{what}: kind cleared");
            assert_eq!(t.frame_x, 0, "{what}: frameX cleared");
            assert_eq!(t.frame_y, 0, "{what}: frameY cleared");
            assert_eq!(t.paint(), 0, "{what}: paint cleared");
            assert_eq!(t.slope(), 0, "{what}: slope cleared");
            assert!(!t.half_brick(), "{what}: half-brick cleared");
        }
        let mut rng = crate::UnifiedRandom::new(0);
        // Workbench (18): refused on the missing floor.
        let mut w = World::new("t".into(), 300, 300);
        stale(&mut w, 150, 150);
        assert!(!place_workbench(&mut w, 150, 150, 10, &mut rng));
        assert_cleared(&w, 150, 150, "workbench");
        // Table (14): refused on the missing floor.
        let mut w = World::new("t".into(), 300, 300);
        stale(&mut w, 150, 150);
        assert!(!place_table(&mut w, 150, 150, 9, &mut rng));
        assert_cleared(&w, 150, 150, "table");
        // Chair (15): refused on the missing floor.
        let mut w = World::new("t".into(), 300, 300);
        stale(&mut w, 150, 150);
        assert!(!place_chair(&mut w, 150, 150, 12, &mut rng));
        assert_cleared(&w, 150, 150, "chair");
        // Statue (105): refused on the missing floor.
        let mut w = World::new("t".into(), 300, 300);
        stale(&mut w, 150, 150);
        assert!(!place_statue(&mut w, 150, 150, 43, &mut rng));
        assert_cleared(&w, 150, 150, "statue");
        // Painting (240): refused on the wall-0 body.
        let mut w = World::new("t".into(), 300, 300);
        stale(&mut w, 150, 150);
        assert!(!place_painting(&mut w, 150, 150, 88, &mut rng));
        assert_cleared(&w, 150, 150, "painting");
    }

    /// W4-g43: the painting rides `Place3x3Wall` (`WorldGen.cs:44692-44730`),
    /// NOT `Place3x3`: style 88 folds to row 2 / style 16, the FULL 3×3 at
    /// `(x-1, y-1)` is written, and every body cell must be empty AND walled.
    #[test]
    fn w4_g43_painting_place3x3wall_fold() {
        let mut world = World::new("t".into(), 300, 300);
        pocket(&mut world, 100, 140, 140, 150);
        let mut rng = crate::UnifiedRandom::new(0);
        assert!(place_painting(&mut world, 120, 145, 88, &mut rng));
        for col in 0..3i32 {
            for row in 0..3i32 {
                let t = world.tile(119 + col, 144 + row).unwrap();
                assert!(t.active() && t.kind == 240, "the 3×3 body ({col},{row})");
                assert_eq!(t.frame_x, (864 + col * 18) as i16, "54 * 16 + col * 18");
                assert_eq!(t.frame_y, (108 + row * 18) as i16, "54 * 2 + row * 18");
            }
        }
        // The wall gate: a wall-0 cell in the body refuses (the old
        // Place3x3 port would have accepted it on a solid ceiling).
        let mut bare = World::new("t".into(), 300, 300);
        pocket(&mut bare, 100, 140, 140, 150);
        let i = bare.index(120, 145);
        bare.tiles[i].wall = 0;
        assert!(!place_painting(&mut bare, 120, 145, 88, &mut rng), "the wall-0 refusal");
        // The active gate: one occupied body cell refuses.
        let mut occupied = World::new("t".into(), 300, 300);
        pocket(&mut occupied, 100, 140, 140, 150);
        let i = occupied.index(121, 146);
        occupied.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!place_painting(&mut occupied, 120, 145, 88, &mut rng), "the active refusal");
        // a == b: two identical runs write byte-identical tiles.
        let mut a = World::new("t".into(), 300, 300);
        let mut b = World::new("t".into(), 300, 300);
        pocket(&mut a, 100, 140, 140, 150);
        pocket(&mut b, 100, 140, 140, 150);
        place_painting(&mut a, 120, 145, 88, &mut rng);
        place_painting(&mut b, 120, 145, 88, &mut rng);
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    /// W4-g43: the trap colour draw is UNCONDITIONAL (`WorldGen.cs:8466-8478`
    /// horizontal, `:8538-8550` vertical) — a plate cell already carrying a
    /// wire overrides the drawn colour but still SPENDS the draw. Two runs
    /// (pre-wired plate vs clean plate) end on the same stream state; the
    /// pre-wired run lays the override colour (red) on the dart column.
    /// Seed 1's per-pass `UnifiedRandom` stream (the C# `Main.rand`,
    /// `WorldGen.cs:4349`): direction 0 (horizontal), offset 0 (row
    /// 149), side 0 (the right wall x=140), colour 2 (green), `Next(5) = 3`
    /// (three column steps → a 4-tile column). The style roll is SKIPPED —
    /// `num20 = 20 >= 10` short-circuits the `&&` (`:8481`), so no draw.
    #[test]
    fn w4_g43_trap_colour_draw_is_unconditional() {
        let run = |pre_wire: bool| {
            let mut world = World::new("t".into(), 300, 600);
            pocket(&mut world, 101, 140, 140, 150);
            // `pocket` leaves both shell columns ONE tile thick, but the C#
            // dart-column walk requires `SolidTile(num11 - num18, num22)` —
            // the cell BEHIND the trap (`:8496`) — so back both walls with
            // one more brick column (the vanilla shell is thicker than the
            // rig, and the column would otherwise break after the first
            // trap).
            for x in [99, 141] {
                for y in 130..=150 {
                    let i = world.index(x, y);
                    world.tiles[i] = Tile {
                        kind: TILE_TEMPLE_BRICK,
                        wall: WALL_TEMPLE_UNSAFE,
                        flags: FLAG_ACTIVE,
                        ..Default::default()
                    };
                }
            }
            if pre_wire {
                // The plate lands at (120, 149) — one row above the floor.
                world.wires.set(120, 149, crate::wiring::WireColor::Red, true);
            }
            let mut rng = Rng(1);
            let placed = mayan_trap(&mut world, 120, 145, 300, 200.0, true, &mut rng);
            (placed, rng.0, world)
        };
        let (pa, sa, wa) = run(true);
        let (pb, sb, wb) = run(false);
        assert!(pa && pb, "both runs place the horizontal trap");
        assert_eq!(sa, sb, "the colour draw is spent in BOTH runs");
        let darts_of = |w: &World| -> Vec<(i32, i32)> {
            w.tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.active() && t.kind == 137)
                .map(|(i, _)| (i as i32 % 300, i as i32 / 300))
                .collect()
        };
        let darts = darts_of(&wa);
        assert_eq!(darts.len(), 4, "the dart column length (1 + Next(5) = 4)");
        // The override: the pre-wired plate's trap column carries red.
        for (x, y) in &darts {
            assert!(
                wa.wires.get(*x, *y, crate::wiring::WireColor::Red),
                "the override colour at ({x},{y})"
            );
        }
        // The clean run lays the value the UNCONDITIONAL draw produced
        // (seed 1 → colour 2, Green), so deleting that draw fails here.
        let clean_darts = darts_of(&wb);
        assert_eq!(clean_darts.len(), 4, "the clean dart column length");
        for (x, y) in &clean_darts {
            assert!(
                wb.wires.get(*x, *y, crate::wiring::WireColor::Green),
                "the drawn colour 2 (Green) at ({x},{y})"
            );
            assert!(
                !wb.wires.get(*x, *y, crate::wiring::WireColor::Red),
                "the clean run spends its own colour, not the override at ({x},{y})"
            );
        }
    }

    /// W4-g43: the actuallyNoTraps variation (`WorldGen.cs:8298-8301`)
    /// returns true DRAW-FREE and WRITE-FREE — the loop budget drains
    /// without a single trap. a == b on the stream and the tiles.
    #[test]
    fn w4_g43_actually_no_traps_is_draw_free() {
        let mut world = World::new("t".into(), 300, 600);
        pocket(&mut world, 101, 140, 140, 150);
        world.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::ACTUALLY_NO_TRAPS,
        );
        let before = world.tiles.clone();
        let mut rng = Rng(0x5EED);
        let state = rng.0.clone();
        assert!(mayan_trap(&mut world, 120, 145, 300, 200.0, true, &mut rng));
        assert_eq!(rng.0, state, "no draw");
        assert_eq!(world.tiles, before, "no write");
        // The classic control spends the direction draw at least.
        let mut classic = World::new("t".into(), 300, 600);
        pocket(&mut classic, 101, 140, 140, 150);
        let mut crng = Rng(0x5EED);
        let _ = mayan_trap(&mut classic, 120, 145, 300, 200.0, true, &mut crng);
        assert_ne!(crng.0, state, "the classic arm draws");
        // The derived getter requires fewer than four active secrets
        // (`WorldGen.cs:269-279`): with three more flags active, the trap
        // runs normally instead of the draw-free early return.
        let mut crowded = World::new("t".into(), 300, 600);
        pocket(&mut crowded, 101, 140, 140, 150);
        crowded.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::ACTUALLY_NO_TRAPS
                | crate::seeds::MicroSeedFlags::ERROR_WORLD
                | crate::seeds::MicroSeedFlags::RANDOM_SPAWN
                | crate::seeds::MicroSeedFlags::ADD_TELEPORTERS,
        );
        assert_eq!(crate::seeds::active_secret_seed_count(crowded.micro_seeds), 4);
        let mut crowded_rng = Rng(0x5EED);
        let _ = mayan_trap(&mut crowded, 120, 145, 300, 200.0, true, &mut crowded_rng);
        assert_ne!(crowded_rng.0, state, "the crowded arm draws");
    }

    /// W4-g43: the dualDungeons trap arms (`WorldGen.cs:8303-8306`,
    /// `:8390-8402`): the floor abort moves to `UnderworldLayer - 5`
    /// (`Main.cs:2790`) and the wall-reject set swaps 48 → 232. A corridor
    /// whose BOTH walls are wooden spikes refuses in both arms, but at
    /// different stream positions: the classic arm's {10, 48} reject keeps
    /// both flags, spends the side-pick draw, then refuses at the `:8444-8447`
    /// type-232 check (3 draws); the dual arm's {10, 232} reject drops both
    /// flags and refuses before the side pick (2 draws). On a 300-tall
    /// world the dual floor abort (95) refuses after the direction draw.
    #[test]
    fn w4_g43_dual_dungeons_trap_arms() {
        let rig = || {
            let mut world = World::new("t".into(), 300, 600);
            pocket(&mut world, 101, 140, 140, 150);
            // Both side columns become spikes (still solid in the trap
            // window, wall 87 kept).
            for x in [100, 140] {
                for y in 130..=150 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = 232;
                }
            }
            world
        };
        let mut classic = rig();
        let mut crng = Rng(1);
        assert!(
            !mayan_trap(&mut classic, 120, 145, 300, 200.0, true, &mut crng),
            "the classic arm refuses at the :8444-8447 spike check"
        );
        let mut dual = rig();
        dual.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::DUAL_DUNGEONS,
        );
        let mut drng = Rng(1);
        assert!(
            !mayan_trap(&mut dual, 120, 145, 300, 200.0, true, &mut drng),
            "the dual arm rejects both spike walls (num17 = 232)"
        );
        // The stream-position difference: dual spent 2 draws, classic 3.
        let mut probe = Rng(1);
        probe.next_u32();
        probe.next_u32();
        assert_eq!(drng.0, probe.0, "the dual refusal stops before the side pick");
        probe.next_u32();
        assert_eq!(crng.0, probe.0, "the classic refusal spends the side pick");
        // The floor-abort arm: pass a classic abort the world can honour (200)
        // so the two arms diverge — the dual override aborts at
        // `UnderworldLayer - 5` = 95 before the scan reaches the floor, the
        // classic arm scans on and places.
        let mut short = World::new("t".into(), 300, 300);
        pocket(&mut short, 101, 140, 140, 150);
        short.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::DUAL_DUNGEONS,
        );
        let mut srng = Rng(1);
        assert!(!mayan_trap(&mut short, 120, 145, 200, 200.0, true, &mut srng), "the dual override aborts at 95");
        let mut after_dir = Rng(1);
        after_dir.next_u32();
        assert_eq!(srng.0, after_dir.0, "the direction draw precedes the abort");
        // The same world WITHOUT the dual flag honours the 200 abort instead,
        // reaches the floor and places the trap.
        let mut classic_short = World::new("t".into(), 300, 300);
        pocket(&mut classic_short, 101, 140, 140, 150);
        let mut csrng = Rng(1);
        assert!(mayan_trap(&mut classic_short, 120, 145, 200, 200.0, true, &mut csrng), "the classic arm reaches the floor");
        assert_ne!(csrng.0, after_dir.0, "the classic arm keeps drawing");
        // a == b: the dual refusal replays byte-identically.
        let mut dual2 = rig();
        dual2.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::DUAL_DUNGEONS,
        );
        let mut drng2 = Rng(1);
        let _ = mayan_trap(&mut dual2, 120, 145, 300, 200.0, true, &mut drng2);
        assert_eq!(dual.tiles, dual2.tiles, "a == b tiles");
        assert_eq!(drng.0, drng2.0, "a == b stream");
    }

    /// W4-g43: the `LihzahrdAltar` re-write is IN PLACE
    /// (`WorldGen.cs:22141-22149`): the wall 87, the liquid and the paint
    /// under the altar stand; the base row clears slope AND halfBrick.
    #[test]
    fn w4_g43_altar_rewrite_keeps_stored_fields() {
        let mut world = World::new("t".into(), 300, 300);
        let (ax, ay) = (150, 150);
        for i in 0..3 {
            for j in 0..2 {
                let idx = world.index(ax + i, ay + j);
                world.tiles[idx] = Tile {
                    kind: TILE_TEMPLE_BRICK,
                    wall: WALL_TEMPLE_UNSAFE,
                    liquid: 100,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
                world.tiles[idx].set_paint(16);
            }
            let idx = world.index(ax + i, ay + 2);
            world.tiles[idx] = Tile {
                kind: 0,
                flags: FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK,
                ..Default::default()
            };
            world.tiles[idx].set_slope(2);
        }
        pass_lihzahrd_altar(&mut world, ax, ay);
        for i in 0..3 {
            for j in 0..2 {
                let t = world.tile(ax + i, ay + j).unwrap();
                assert!(t.active() && t.kind == TILE_ALTAR);
                assert_eq!(t.frame_x, (i * 18) as i16);
                assert_eq!(t.frame_y, (j * 18) as i16);
                assert_eq!(t.wall, WALL_TEMPLE_UNSAFE, "the wall stands");
                assert_eq!(t.liquid, 100, "the liquid stands");
                assert_eq!(t.paint(), 16, "the paint stands");
            }
            let base = world.tile(ax + i, ay + 2).unwrap();
            assert!(base.active() && base.kind == TILE_TEMPLE_BRICK);
            assert_eq!(base.slope(), 0, "the base slope cleared");
            assert!(!base.half_brick(), "the base halfBrick cleared");
        }
        // a == b: the re-write is idempotent over its own output.
        let snapshot = world.tiles.clone();
        pass_lihzahrd_altar(&mut world, ax, ay);
        assert_eq!(world.tiles, snapshot, "a == b idempotence");
    }

    /// W4-g43: the buried-chest placement gates (`WorldGen.cs:36293-36404`,
    /// `:58404-58407`): shimmer liquid in the scan column refuses, a boulder
    /// within ±2 refuses, and `PlaceChest`'s boulder-floor refusal fires on
    /// the RAW floor type. The classic control places.
    #[test]
    fn w4_g43_buried_chest_gates() {
        // The clean control: a wall-87 pocket with a brick floor places.
        let mut clean = World::new("t".into(), 300, 300);
        pocket(&mut clean, 100, 140, 140, 150);
        assert!(add_buried_chest(&mut clean, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]));
        // Shimmer liquid in the scan column refuses before the floor.
        let mut shimmer = World::new("t".into(), 300, 300);
        pocket(&mut shimmer, 100, 140, 140, 150);
        let i = shimmer.index(120, 147);
        shimmer.tiles[i].liquid = 255;
        shimmer.tiles[i].flags |= crate::tile::FLAG_LIQUID_SHIMMER;
        assert!(!add_buried_chest(&mut shimmer, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]));
        // A boulder (138) within the ±2 box refuses.
        let mut boulder = World::new("t".into(), 300, 300);
        pocket(&mut boulder, 100, 140, 140, 150);
        let i = boulder.index(122, 149);
        boulder.tiles[i] = Tile {
            kind: 138,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(!add_buried_chest(&mut boulder, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]));
        // PlaceChest's boulder-floor refusal: the floor under the chest's
        // left column is an ACTIVE boulder — the raw-type read still
        // refuses (`:58404-58407` reads `.type` without the active gate), so
        // the boulder check is the only disqualifier here.
        let mut floor = World::new("t".into(), 300, 300);
        pocket(&mut floor, 100, 140, 140, 150);
        let i = floor.index(119, 150);
        floor.tiles[i] = Tile {
            kind: 138,
            wall: WALL_TEMPLE_UNSAFE,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(!place_buried_chest(&mut floor, 119, 149, false, 16));
        // c31856: the pass window also holds at placement — a 232 floor cell
        // under the chest's left column is non-solid under `spike_solid=false`
        // (`:34889`), so PlaceChest's AnchorBottom refuses it even though the
        // static TILE_SOLID table would accept it.
        let mut spike_floor = World::new("t".into(), 300, 300);
        pocket(&mut spike_floor, 100, 140, 140, 150);
        let i = spike_floor.index(119, 150);
        spike_floor.tiles[i].kind = 232;
        spike_floor.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!add_buried_chest(&mut spike_floor, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]));
        // Positive control: the same 232 cell stays solid when the pass does.
        let mut spike_solid_world = World::new("t".into(), 300, 300);
        pocket(&mut spike_solid_world, 100, 140, 140, 150);
        let i = spike_solid_world.index(119, 150);
        spike_solid_world.tiles[i].kind = 232;
        spike_solid_world.tiles[i].flags |= FLAG_ACTIVE;
        assert!(add_buried_chest(&mut spike_solid_world, 120, 145, false, 16, true, None, &mut Rng(0), &mut 0, &[]));
        // The remix centre-bottom band refuses the scan before any other gate
        // (`:36361-36364`): the same clean pocket on a remix world, at
        // x = 120 ∈ (0.37·300, 0.63·300) and k > 300 - 250, never places.
        let mut remix = World::new("t".into(), 300, 300);
        remix.seeds = SeedFlags::from(SeedFlags::REMIX);
        pocket(&mut remix, 100, 140, 140, 150);
        assert!(
            !add_buried_chest(&mut remix, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]),
            "the remix deep-centre band refuses the buried chest"
        );
        // a == b: the clean placement replays byte-identically.
        let mut clean2 = World::new("t".into(), 300, 300);
        pocket(&mut clean2, 100, 140, 140, 150);
        assert!(add_buried_chest(&mut clean2, 120, 145, false, 16, false, None, &mut Rng(0), &mut 0, &[]));
        assert_eq!(clean.tiles, clean2.tiles, "a == b");
    }

    /// W4-g43: the pound/plate gates — `CanPoundTile`'s gen-time 190/30
    /// refusals and the active `ForbidsSloping` anchor above
    /// (`WorldGen.cs:82235-82249`), `CanGeneratePressurePlateAt`'s raw-type
    /// boulder floor + echo wall 350 (`:11055-11075`).
    #[test]
    fn w4_g43_pound_and_plate_gates() {
        let mut world = World::new("t".into(), 300, 300);
        // A sloped brick floor with an active altar 237 above refuses the
        // pound (ForbidsSloping).
        let i = world.index(150, 150);
        world.tiles[i] = Tile {
            kind: TILE_TEMPLE_BRICK,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        world.tiles[i].set_slope(1);
        let i = world.index(150, 149);
        world.tiles[i] = Tile {
            kind: TILE_ALTAR,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(!slope_tile_p2(&mut world, 150, 150), "the altar above");
        // A clean un-sloped brick is poundable (so an always-false gate fails).
        let mut clean = World::new("t".into(), 300, 300);
        let i = clean.index(170, 150);
        clean.tiles[i] = Tile {
            kind: TILE_TEMPLE_BRICK,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(slope_tile_p2(&mut clean, 170, 150), "the clean brick");
        // The gen-time raw-type refusals: 190 and 30, INACTIVE (the check
        // reads `.type` with no active gate).
        for kind in [190u16, 30] {
            let i = world.index(160, 150);
            world.tiles[i] = Tile {
                kind,
                flags: 0,
                ..Default::default()
            };
            assert!(!slope_tile_p2(&mut world, 160, 150), "kind {kind}");
        }
        // The plate gate: an ACTIVE boulder floor refuses via the raw-type
        // `SET_BOULDERS` read, and the echo wall 350 refuses.
        let mut plate = World::new("t".into(), 300, 300);
        let i = plate.index(150, 151);
        plate.tiles[i] = Tile {
            kind: 138,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(!can_pressure_plate_at_p2(&plate, 150, 150, true));
        let i = plate.index(160, 151);
        plate.tiles[i] = Tile {
            kind: TILE_TEMPLE_BRICK,
            wall: 350,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(!can_pressure_plate_at_p2(&plate, 160, 150, true));
        // The clean brick floor accepts.
        let i = plate.index(170, 151);
        plate.tiles[i] = Tile {
            kind: TILE_TEMPLE_BRICK,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(can_pressure_plate_at_p2(&plate, 170, 150, true));
    }

    /// W4-g43: the trap write keeps the stored frameX on an ACTIVE overwrite
    /// (`WorldGen.cs:60347-60352` writes no frameX; the pre-Clear at
    /// `:60070-60073` only fires on an inactive cell) — the column runs'
    /// second write keeps the first style's +18 flip. The plate write's
    /// pre-Clear fires even when Place1x1 then refuses.
    #[test]
    fn w4_g43_trap_write_frame_quirk_and_plate_preclear() {
        let mut world = World::new("t".into(), 300, 300);
        let mut rng = crate::UnifiedRandom::new(0);
        // An active 137 with the +18 flip: the overwrite keeps frameX.
        let i = world.index(150, 150);
        world.tiles[i] = Tile {
            kind: 137,
            frame_x: 18,
            frame_y: 18,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        place_trap_tile(&mut world, 150, 150, 2, &mut rng);
        let t = world.tile(150, 150).unwrap();
        assert_eq!(t.frame_x, 18, "the active overwrite keeps frameX");
        assert_eq!(t.frame_y, 36, "frameY = 18 * style");
        // An inactive cell: the pre-Clear resets paint/slope, then the write.
        let i = world.index(160, 150);
        world.tiles[i] = Tile {
            kind: 226,
            frame_x: 99,
            flags: 0,
            ..Default::default()
        };
        world.tiles[i].set_paint(7);
        world.tiles[i].set_slope(3);
        place_trap_tile(&mut world, 160, 150, 1, &mut rng);
        let t = world.tile(160, 150).unwrap();
        assert!(t.active() && t.kind == 137);
        assert_eq!(t.frame_x, 0, "the inactive pre-Clear resets frameX");
        assert_eq!(t.paint(), 0, "the paint cleared");
        assert_eq!(t.slope(), 0, "the slope cleared");
        // The plate pre-Clear on refusal: an inactive cell with stored
        // frames over a NON-solid floor — Place1x1 refuses, but the Clear
        // already ran (the C# order, `:60070` before `:45626`).
        let i = world.index(170, 150);
        world.tiles[i] = Tile {
            kind: 226,
            frame_x: 54,
            frame_y: 18,
            flags: 0,
            ..Default::default()
        };
        place_plate_tile(&mut world, 170, 150, 6, true, &mut rng);
        let t = world.tile(170, 150).unwrap();
        assert!(!t.active(), "Place1x1 refused (no floor)");
        assert_eq!(t.frame_x, 0, "the pre-Clear ran before the refusal");
        assert_eq!(t.frame_y, 0);
    }

    /// W4-g43: the whole-world determinism witness — the classic 512 world
    /// and the two micro-seeds this round touches (actuallyNoTraps drains
    /// the trap budget draw-free; dualDungeons prunes the temple chain,
    /// `WorldGen.cs:22691-22707`) regenerate byte-identically (a == b over the
    /// full stored tile state). The actuallyNoTraps world DIFFERS from the
    /// classic control (the traps are gone and the stream shifted). The
    /// measured hashes ride the test log for the gate's pin re-derivation
    /// (`world_hash.rs` — both classic pins move BY DESIGN this round: the
    /// painting frames, the SquareTileFrame tails and the trap draw order).
    #[test]
    fn w4_g43_the_temple_worlds_are_deterministic() {
        use crate::seeds::{MicroSeedFlags, SeedFlags};
        let opts = |micro: MicroSeedFlags| super::super::GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            flags: SeedFlags::none(),
            micro_flags: micro,
            ..Default::default()
        };
        let no_micro = MicroSeedFlags::none();
        let classic = super::super::world_hash::world_hash(&super::super::generate(&opts(no_micro)));
        let cases: [(&str, MicroSeedFlags); 2] = [
            (
                "actuallyNoTraps",
                MicroSeedFlags::from_sum(MicroSeedFlags::ACTUALLY_NO_TRAPS),
            ),
            (
                "dualDungeons",
                MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
            ),
        ];
        let mut no_traps_hash = 0u32;
        for (name, micro) in cases {
            let o = opts(micro);
            let a = super::super::generate(&o);
            let b = super::super::generate(&o);
            let ha = super::super::world_hash::world_hash(&a);
            let hb = super::super::world_hash::world_hash(&b);
            assert_eq!(ha, hb, "{name}: a == b determinism");
            assert_eq!(a.tiles, b.tiles, "{name}: byte-identical tiles");
            if name == "actuallyNoTraps" {
                no_traps_hash = ha;
            }
            eprintln!("w4_g43 {name}: {ha}");
        }
        assert_ne!(no_traps_hash, classic, "the no-traps world must differ");
        eprintln!("w4_g43 classic: {classic}");
    }

    // --- the M5-SEED temple branches (W4-d108, code-only — written not run) ---

    /// The room-count multiplier chain (`WorldGen.cs:33774-33786`): drunk
    /// ×3, else FTW ×3, else remix ×2 — with the underworld ceiling far
    /// away the walk never collapses, so the seeded counts are exact
    /// multiples of the classic count on the same stream. The drunk+FTW
    /// combo takes the FIRST arm once (×3, not ×9). a == b: every seeded
    /// walk replays byte-identical (rooms + stream state).
    #[test]
    fn test_M5_SEED_room_count_multipliers() {
        let classic = {
            let mut rng = Rng(0xDEAD_BEEF);
            make_temple_rooms(&mut rng, 1.0, 100_000, 2000, 300, SeedFlags::none())
        };
        let n = classic.rooms.len();
        assert!(n > 1, "the classic walk must not collapse ({n})");
        for (flags, factor) in [
            (SeedFlags::DRUNK, 3usize),
            (SeedFlags::FOR_THE_WORTHY, 3),
            (SeedFlags::REMIX, 2),
            (SeedFlags::DRUNK | SeedFlags::FOR_THE_WORTHY, 3),
            (SeedFlags::DRUNK | SeedFlags::REMIX, 3),
        ] {
            let mut rng = Rng(0xDEAD_BEEF);
            let walk = make_temple_rooms(&mut rng, 1.0, 100_000, 2000, 300, SeedFlags::from(flags));
            assert_eq!(walk.rooms.len(), n * factor, "flags {flags}");
            // a == b: the same seed + flags replay the same walk + stream.
            let mut rng2 = Rng(0xDEAD_BEEF);
            let walk2 = make_temple_rooms(&mut rng2, 1.0, 100_000, 2000, 300, SeedFlags::from(flags));
            assert_eq!(rng.0, rng2.0, "the stream replays (flags {flags})");
            for (a, b) in walk.rooms.iter().zip(walk2.rooms.iter()) {
                assert_eq!(a.rect, b.rect);
                assert_eq!(a.depth, b.depth);
            }
        }
        // The classic walk is untouched by the new parameter (the ledger
        // pin of DW-1.1 still holds with `SeedFlags::none()`).
        let mut rng = Rng(0xDEAD_BEEF);
        let again = make_temple_rooms(&mut rng, 1.0, 100_000, 2000, 300, SeedFlags::none());
        assert_eq!(again.rooms.len(), n);
    }

    /// A synthetic temple room for the spike witnesses: the brick border
    /// (active 226, solid), the interior inactive with the unsafe wall 87 —
    /// the spike loop's eligibility shape (`WorldGen.cs:34453`).
    fn spike_room_world(seeds: u16) -> (World, Vec<TempleRoom>, Bounds) {
        let mut world = World::new("t".into(), 200, 200);
        world.seeds = SeedFlags::from(seeds);
        let rect = Rect { x: 60, y: 60, w: 60, h: 60 };
        for x in rect.x..rect.right() {
            for y in rect.y..rect.bottom() {
                let i = world.index(x, y);
                let border = x == rect.x
                    || x == rect.right() - 1
                    || y == rect.y
                    || y == rect.bottom() - 1;
                world.tiles[i] = if border {
                    Tile { kind: TILE_TEMPLE_BRICK, flags: FLAG_ACTIVE, ..Default::default() }
                } else {
                    Tile { wall: WALL_TEMPLE_UNSAFE, ..Default::default() }
                };
            }
        }
        let rooms = vec![TempleRoom { rect, depth: 0 }];
        let b = Bounds { left: rect.x, top: rect.y, right: rect.right(), bottom: rect.bottom() };
        (world, rooms, b)
    }

    /// The drunk spike arms (`WorldGen.cs:34497-34501`, `:34507-34511`,
    /// `:34568-34572`, `:34578-34582`): the ×1.5 budget plus the second rows/columns place
    /// strictly more spikes than the classic run on the same stream, and
    /// the classic run is byte-identical to a second classic run (a == b),
    /// as is the drunk run. The second-row writes are gated on `drunk` at
    /// all four call sites — the classic count is the unchanged baseline.
    #[test]
    fn test_M5_SEED_drunk_spikes_place_more_and_replay() {
        let spike_count = |w: &World| w.tiles.iter().filter(|t| t.active() && t.kind == 232).count();
        let (mut classic, rooms, b) = spike_room_world(0);
        temple_spikes(&mut classic, &rooms, b, &mut Rng(0x5EED));
        let (mut classic2, rooms2, b2) = spike_room_world(0);
        temple_spikes(&mut classic2, &rooms2, b2, &mut Rng(0x5EED));
        assert_eq!(classic.tiles, classic2.tiles, "a == b (classic)");
        let (mut drunk, rooms3, b3) = spike_room_world(SeedFlags::DRUNK);
        temple_spikes(&mut drunk, &rooms3, b3, &mut Rng(0x5EED));
        let (mut drunk2, rooms4, b4) = spike_room_world(SeedFlags::DRUNK);
        temple_spikes(&mut drunk2, &rooms4, b4, &mut Rng(0x5EED));
        assert_eq!(drunk.tiles, drunk2.tiles, "a == b (drunk)");
        // The write unit is the branch axis: the vertical arm writes a
        // `num104`, `num104 - 1` (+ the drunk `num104 - 2`) column and the
        // horizontal one the same shape in a row. The perpendicular axis
        // stacks many spikes' runs, so `min` isolates the branch axis in
        // both cases: 2 classic vs 3 drunk cells.
        let axis_runs = |w: &World| {
            let mut rows = 0usize;
            let mut cols = 0usize;
            for y in 0..w.height {
                let mut run = 0usize;
                for x in 0..w.width {
                    let spike = w.tile(x, y).is_some_and(|t| t.active() && t.kind == 232);
                    run = if spike { run + 1 } else { 0 };
                    rows = rows.max(run);
                }
            }
            for x in 0..w.width {
                let mut run = 0usize;
                for y in 0..w.height {
                    let spike = w.tile(x, y).is_some_and(|t| t.active() && t.kind == 232);
                    run = if spike { run + 1 } else { 0 };
                    cols = cols.max(run);
                }
            }
            (rows, cols)
        };
        let (classic_rows, classic_cols) = axis_runs(&classic);
        let (drunk_rows, drunk_cols) = axis_runs(&drunk);
        assert_eq!(
            classic_rows.min(classic_cols),
            2,
            "the classic single neighbour row/column"
        );
        assert_eq!(drunk_rows.min(drunk_cols), 3, "the drunk second row/column");
        assert!(
            spike_count(&drunk) > spike_count(&classic),
            "the drunk budget + second rows place more spikes ({} vs {})",
            spike_count(&drunk),
            spike_count(&classic)
        );
    }

    /// W7-hang regression: a temple room that opens onto the world edge must
    /// not make the floor/ceiling scan run off the array. The C#
    /// `for (; !Main.tile[x, y].active(); x += dir)` (`WorldGen.cs:34463-34465` /
    /// `:34534-34536`) is safe because vanilla rooms are always enclosed; the port's
    /// `world.tile` returns `None` out of bounds, so the pre-fix condition
    /// (`!is_some_and(active)`) stayed true forever and the coordinate
    /// overflowed — the `WorldGenJob` worker hung until `i32` overflow panicked.
    /// The scan now stops at the edge and retires the attempt. Both edge
    /// orientations × several seeds run: the branch (`Next(2)`) and the scan
    /// sign (`Next(2)`) are drawn per attempt, so one run can exercise only
    /// one of the two directions (`:34458-34462` / `:34529-34533`).
    #[test]
    fn test_W7_hang_open_edge_temple_room_scan_terminates() {
        for seed in [0x5EED, 0x5EE1, 0xBEEF, 0x1D1D] {
            for left_edge in [false, true] {
                // A room flush to one x edge, spanning the full height, every
                // cell unsafe wall + inactive: no enclosing floor in ANY scan
                // direction.
                let mut world = World::new("edge".into(), 64, 64);
                let rect = if left_edge {
                    Rect { x: 0, y: 0, w: 20, h: 64 }
                } else {
                    Rect { x: 44, y: 0, w: 20, h: 64 }
                };
                for x in rect.x..rect.right() {
                    for y in rect.y..rect.bottom() {
                        let i = world.index(x, y);
                        world.tiles[i] = Tile {
                            wall: WALL_TEMPLE_UNSAFE,
                            ..Default::default()
                        };
                    }
                }
                let rooms = vec![TempleRoom { rect, depth: 0 }];
                let b = Bounds {
                    left: rect.x,
                    top: rect.y,
                    right: rect.right(),
                    bottom: rect.bottom(),
                };
                // Pre-fix this call never returned (the scan overflowed x/y).
                temple_spikes(&mut world, &rooms, b, &mut Rng(seed));
                assert_eq!(world.tiles.len(), 64 * 64, "no OOB write");
                // No floor in the room => nothing was placed.
                assert_eq!(
                    world
                        .tiles
                        .iter()
                        .filter(|t| t.active() && t.kind == 232)
                        .count(),
                    0,
                    "an open-edge room places no spikes (seed {seed:#x}, left {left_edge})"
                );
            }
        }
    }

    /// The remix placement search (`WorldGen.cs:15941-15981`): the x
    /// re-roll into `[0.2·W, 0.8·W)` (not-the-bees: `[0.6·W, 0.8·W)` for a
    /// Left dungeon, `[0.2·W, 0.4·W)` for a Right one — `:15945`), the
    /// up-walk to the surface line and the `10 + Next(10)` bury offset.
    /// The mud row sits exactly where the walk lands: with surface 100 the
    /// loop stops at row 95 (`num6 > surface - 5` false, air) and steps
    /// back to 96 — the painted mud row — so the bury point is
    /// `96 - (10..19)` = rows 77..=86.
    #[test]
    fn test_M5_SEED_remix_search_buries_above_the_surface_mud() {
        for (flags, dungeon_x, lo, hi) in [
            (SeedFlags::REMIX, 700, 160, 640),
            (SeedFlags::REMIX | SeedFlags::NOT_THE_BEES, 700, 160, 320),
            // Left dungeon (dungeon_x <= W/2): the not-the-bees band flips to
            // [0.6·W, 0.8·W) (`:15945`), i.e. [480, 640) at W = 800.
            (SeedFlags::REMIX | SeedFlags::NOT_THE_BEES, 100, 480, 640),
        ] {
            let mut world = World::new("t".into(), 800, 800);
            world.seeds = SeedFlags::from(flags);
            world.world_surface = 100.0;
            paint(&mut world, 160, 640, 96, 97, 59); // the mud row
            let mut rng = Rng(0xC0FFEE);
            let site = find_temple_site(&world, dungeon_x, 400.0, &mut rng);
            assert!(site.0 >= lo && site.0 < hi, "the remix x band ({})", site.0);
            // The plain remix arm re-rolls out of the middle `(0.4·W, 0.6·W)`
            // band (`:15949-15953`): with W = 800 that is (320, 480).
            assert!(
                site.0 <= 320 || site.0 >= 480,
                "the remix middle band is re-rolled ({})",
                site.0
            );
            assert!((77..=86).contains(&site.1), "the bury offset ({})", site.1);
            // a == b.
            let mut rng2 = Rng(0xC0FFEE);
            let site2 = find_temple_site(&world, dungeon_x, 400.0, &mut rng2);
            assert_eq!(site, site2);
            assert_eq!(rng.0, rng2.0);
        }
    }

    /// The remix search's 21×21 rejection box (`WorldGen.cs:15962-15981`):
    /// a living wood 191 inside the ±10 box refuses the sample — the
    /// search keeps drawing (the widening valve still advances) instead
    /// of burying there. The mud row is poisoned by a 191 every 20 tiles
    /// up to x = 620, leaving one clean slot: any accepted box must avoid
    /// every poison, so the bury x is ≥ 631 BY CONSTRUCTION (the last
    /// poison at 620 sits in every box centred ≤ 630) — whichever attempt
    /// accepts, the refusal path ran for all the poisoned candidates.
    #[test]
    fn test_M5_SEED_remix_search_refuses_the_living_wood_box() {
        let mut world = World::new("t".into(), 800, 800);
        world.seeds = SeedFlags::from(SeedFlags::REMIX);
        world.world_surface = 100.0;
        paint(&mut world, 160, 640, 96, 97, 59);
        for x in (160..=620).step_by(20) {
            let i = world.index(x, 96);
            world.tiles[i] = Tile { kind: 191, flags: FLAG_ACTIVE, ..Default::default() };
        }
        let mut rng = Rng(0xC0FFEE);
        let site = find_temple_site(&world, 700, 400.0, &mut rng);
        assert!(site.0 >= 631 && site.0 < 640, "only the clean slot accepts ({})", site.0);
        assert!((77..=86).contains(&site.1), "the bury offset ({})", site.1);
        // a == b.
        let mut rng2 = Rng(0xC0FFEE);
        let site2 = find_temple_site(&world, 700, 400.0, &mut rng2);
        assert_eq!(site, site2);
        assert_eq!(rng.0, rng2.0);
    }

    /// The remix fallback (`WorldGen.cs:16007-16011`): x = `0.3·maxTilesX`
    /// (the dead notTheBees ternary computes the same value in both arms),
    /// y = `surface - 100` when the surface sits at 150+, else a
    /// `Next(200, (int)rockLayer)` draw. The sub-vanilla valve reaches the
    /// fallback without any search draws. The fallback's gate (`:16007`) is
    /// `remixWorldGen` ALONE — `SecretSeed.noSurface` only disables the
    /// SEARCH branch (`:15941`), so a REMIX+NO_SURFACE world still takes the
    /// remix x/y here.
    #[test]
    fn test_M5_SEED_remix_fallback_positions() {
        // surface >= 150: the fixed row, no draws.
        let mut world = World::new("t".into(), 500, 500);
        world.seeds = SeedFlags::from(SeedFlags::REMIX);
        world.world_surface = 200.0;
        let mut rng = Rng(999);
        let site = find_temple_site(&world, 300, 400.0, &mut rng);
        assert_eq!(site, (150, 100), "0.3·W, surface - 100");
        assert_eq!(rng.0, Rng(999).0, "no draws on the fixed-row arm");
        // surface < 150: the y draw.
        world.world_surface = 100.0;
        let mut rng = Rng(999);
        let site = find_temple_site(&world, 300, 400.0, &mut rng);
        assert_eq!(site.0, 150);
        assert!((200..400).contains(&site.1), "the Next(200, rockLayer) draw");
        let mut fresh = Rng(999);
        let want_y = fresh.range(200, 400);
        assert_eq!(site.1, want_y, "exactly one draw");
        assert_eq!(rng.0, fresh.0);
        // The classic fallback is unchanged (DW-6.1's pin).
        world.seeds = SeedFlags::none();
        let mut rng = Rng(999);
        let site = find_temple_site(&world, 300, 50.0, &mut rng);
        assert_eq!(site, (200, 150), "the classic mirrored fallback");
        assert_eq!(rng.0, Rng(999).0);
        // REMIX + NO_SURFACE: only the SEARCH branch is gated off (`:15941`
        // `remixWorldGen && !SecretSeed.noSurface.Enabled`); the fallback at
        // `:16007` checks `remixWorldGen` ALONE, so the 0.3·W x and the
        // surface-or-draw y still apply.
        world.seeds = SeedFlags::from(SeedFlags::REMIX);
        world.micro_seeds = crate::seeds::MicroSeedFlags::from_sum(
            crate::seeds::MicroSeedFlags::NO_SURFACE,
        );
        world.world_surface = 100.0;
        let mut rng = Rng(999);
        let mut fresh = Rng(999);
        let want_y = fresh.range(200, 400);
        let site = find_temple_site(&world, 300, 400.0, &mut rng);
        assert_eq!(
            site,
            (150, want_y),
            "the remix fallback (0.3·maxTilesX, Next(200, rockLayer)) with NO_SURFACE"
        );
        assert_eq!(rng.0, fresh.0, "exactly the one fallback y draw");
    }

    /// A06-0070 / `WorldGen.cs:34853-35061` + `:4349` + `:8464-8466`:
    /// `templePart2`/`mayanTrap` run on the pass's single `genRand` stream,
    /// so a framing draw inside `mayanTrap`'s `PlaceTile(135)`/`KillTile`
    /// `SquareTileFrame` ring consumes the SAME `Rng` the loop draws. A valid
    /// seaweed column (549) in the ring of the dart wall cell (one tip
    /// column 0 under a 549 above → `CheckUnderwaterPlant` rolls
    /// `Next(1, 8)` at `WorldGen.cs:58601`) advances the pass stream: the
    /// final state must equal the manual oracle with that draw in place; the
    /// control world without the seaweed stops one draw shorter.
    #[test]
    fn a06_0070_mayan_trap_framing_draws_share_the_pass_stream() {
        let rig = |seaweed: bool| {
            let mut world = World::new("t".into(), 300, 600);
            pocket(&mut world, 101, 140, 140, 150);
            if seaweed {
                // Column x = 139 (the ring of the dart wall cell (140, 149)):
                // 549 at rows 147..=150, each with water and wall 0; water
                // rows 146..=150; the support 549 at row 151.
                for y in 146..=150 {
                    let i = world.index(139, y);
                    world.tiles[i].liquid = 255;
                    world.tiles[i].wall = 0;
                }
                for (y, fx) in [(147, 126i16), (148, 0), (149, 18), (150, 18)] {
                    let i = world.index(139, y);
                    world.tiles[i] = Tile {
                        kind: 549,
                        wall: 0,
                        liquid: 255,
                        frame_x: fx,
                        flags: FLAG_ACTIVE,
                        ..Default::default()
                    };
                }
                let i = world.index(139, 151);
                world.tiles[i] = Tile {
                    kind: 549,
                    wall: 0,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            let mut rng = Rng(1);
            let placed = mayan_trap(&mut world, 120, 145, 300, 200.0, true, &mut rng);
            (placed, rng, world)
        };
        let (placed, rng, world) = rig(true);
        assert!(placed, "the horizontal trap places (seed 1)");
        let tip = world.tile(139, 148).unwrap();
        assert!(
            (1..=7).contains(&(tip.frame_x / 18)),
            "the ring seaweed tip rolled its frame column ({})",
            tip.frame_x
        );
        // Oracle: direction, row offset, side pick, the ring's 549 tip
        // re-roll (`Next(1, 8)`), the colour draw, the column-length draw.
        let mut want = Rng(1);
        want.range(0, 3);
        want.range(0, 3);
        want.range(0, 2);
        want.range(1, 8);
        want.range(0, 3);
        want.range(0, 5);
        assert_eq!(rng.0, want.0, "the framing draw rides the pass stream");
        // Control: no seaweed in the ring → no framing draw, the stream stops
        // at the five trap draws.
        let (placed, plain, _) = rig(false);
        assert!(placed, "the control trap places");
        let mut want_plain = Rng(1);
        want_plain.range(0, 3);
        want_plain.range(0, 3);
        want_plain.range(0, 2);
        want_plain.range(0, 3);
        want_plain.range(0, 5);
        assert_eq!(plain.0, want_plain.0, "the control has no framing draw");
        assert_ne!(rng.0, plain.0, "the ring draw advances the pass stream");
    }
}
