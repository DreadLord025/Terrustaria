//! W4-g41 finish gap 1: the classic no-traps seed's own tail —
//! `WorldGen.FinishNoTraps` (`WorldGen.cs:26260-26498`), dispatched from
//! `GenerateWorld`'s tail FIRST (`:22621-22624`, before the anniversary
//! tail). Seam: `pipeline.rs::step_seed_finish`'s no-traps slot; the pass
//! continues the ONE FinalCleanup stream (`gv.final_cleanup_rng`,
//! `WorldGen.cs:22141-22490`), so a classic world's pipeline is untouched
//! only because the seed gate returns before any draw (the
//! `finish_seeds.rs` contract).
//!
//! What the pass ports, arm by arm:
//!
//! - The boulder solidity window (`:26262`/`:26460`, body `:11035-11046`):
//!   `tileSolid[138/484/664/711-716] = false` for the sweep, restored after.
//!   The port's boot table is immutable, so the window is the local
//!   [`solid_tile_window`] veto (the `not_the_bees.rs` 379-window precedent);
//!   nothing is restored after. 665 is NOT in the window list.
//! - The 50-border heart sweep (`:26268-26279`): the per-cell
//!   `Next(maxValue) == 0` draw runs FIRST (the C# `&&` order);
//!   `maxValue = 5`, 2 under FTW-&&!anniversary (`:26263-26267`). A framed
//!   heart 12 (frameX/frameY 0) becomes the 2×2 life-crystal boulder 665.
//! - The even-cell statue/plate-chest gate (`:26280`), the 3×3 red-wire
//!   veto (`:26284-26295`), the 625-draw ±25 wire search + the L-shaped red
//!   wire run (`:26297-26340`), the statue-only 225-attempt ±15
//!   pressure-plate placement (`:26341-26386` — `PlaceTile(135, forced,
//!   style Next(2,4))`, the style draw runs EVERY attempt), the 467-only
//!   (`!tenth || remix`) 64-attempt ±8 explosives placement on
//!   `{0, 1, Ore, 59, 151}` cells with a fully-solid 3×3 (`:26388-26452`)
//!   and the **`else { j++; }`** row-skip (`:26454-26457` — it fires only
//!   for gate-passing cells: a statue cell AND a 467 cell under
//!   `tenth && !remix`; a gate-failed cell takes the C# `continue`'s one
//!   `j++` and no extra skip).
//! - The 20-border unwired plate-chest sweep (`:26461-26477`): a 467
//!   frameX 144 frameY 0 whose 2×2 cells are all wire-free becomes the 2×2
//!   chest 21 at frameX 36/54.
//! - The 8000-chest 1-in-15 item-5346 add-on (`:26478-26497`): one
//!   `Next(15)` draw per chest on the shared FinalCleanup stream, then the
//!   first empty slot from index 1 gets item 5346 (the gas trap).
//!
//! Deviations (the census `docs/research/95-finish-no-traps-remix-census.md`):
//!
//! - **The plate placement** rides the port's `Place1x1` slice
//!   (`:45626-45673` — the `mini_biomes.rs::place_explosives_tile`
//!   precedent): `InWorld(x, y, 2)`, the boulder-floor veto (the
//!   `place_plate` note: a stand-in for the open boulder window, not a live
//!   C# conjunct), a `SolidTile2` floor and an empty cell, after `PlaceTile`'s
//!   inactive-cell `Clear(Tile | TilePaint | Slope)` (`:60070-60073`).
//!   `forced: true`
//!   bypasses the `PlaceTile` occupancy gate (`:59970`) only, not this one.
//!   The explosives arm does NOT: the C# overwrites the seat tile directly
//!   (`:26414-26419`), and the 3×3 `SolidTile` gate already proves the seat
//!   is an active solid cell, so there is no empty-cell/floor gate to apply.
//! - **`TileFrame(resetFrame: true)`** (`:26419`) rides the post-pipeline
//!   framer (the M5-STRUCT-5 idiom); the kind-141 recheck (`:26420`) reads
//!   the written kind.

use super::noise::Rng;
use super::pipeline::Streams;
use super::GenOptions;
use crate::edit::solid_tile2;
use crate::seeds::SeedFlags;
use crate::tile::FLAG_ACTIVE;
use crate::tiledata as td;
use crate::world::World;
use crate::wiring::WireColor;

// --- the tile ids the sweeps read ------------------------------------------

/// `TileID.Heart` (`TileID.cs:653`) — the life-crystal boulder's source.
const TILE_HEART: u16 = 12;
/// `TileID.Containers` (`TileID.cs:671`) — the chest the plate-chest becomes.
const TILE_CHEST: u16 = 21;
/// `TileID.Statues` (`TileID.cs:839`).
const TILE_STATUE: u16 = 105;
/// `TileID.PressurePlates` (`TileID.cs:899`) — the statue wiring's trigger.
const TILE_PRESSURE_PLATE: u16 = 135;
/// `TileID.Explosives` (`TileID.cs:911`) — the plate-chest wiring's trigger.
const TILE_EXPLOSIVES: u16 = 141;
/// `TileID.SandstoneBrick` (`TileID.cs:1019`-area) — an explosives seat.
const TILE_SANDSTONE_BRICK: u16 = 151;
/// `TileID.Containers2` (`TileID.cs:1563`) — the trapped chest family.
const TILE_PLATE_CHEST: u16 = 467;
/// `TileID.LifeCrystalBoulder` — the heart sweep's target.
const TILE_LIFE_CRYSTAL_BOULDER: u16 = 665;

/// `WorldGen.SetBoulderSolidity`'s nine kinds (`WorldGen.cs:11035-11046`) —
/// the sweep-window `tileSolid` veto. 665 is deliberately NOT in the list.
const BOULDER_WINDOW: [u16; 9] = [138, 484, 664, 711, 712, 713, 714, 715, 716];

// --- small helpers ----------------------------------------------------------

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.kind)
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

fn wire_at(world: &World, x: i32, y: i32) -> bool {
    world.wires.get(x, y, WireColor::Red)
}

fn set_wire(world: &mut World, x: i32, y: i32) {
    world.wires.set(x, y, WireColor::Red, true);
}

/// `WorldGen.SolidTile` (`:70111-70132`) under the open boulder window:
/// the nine `SetBoulderSolidity` kinds read non-solid (the boot table is
/// immutable — the window is this veto, the `not_the_bees.rs` precedent).
fn solid_tile_window(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !BOULDER_WINDOW.contains(&t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// The L-shaped red-wire run (`:26313-26339`, the two copies `:26358-26384`
/// / `:26424-26450` are the same shape): the start cell, the horizontal run
/// at the START row towards the target column, then the vertical run at the
/// TARGET column towards the target row (the `mini_biomes.rs::wire_line`
/// endpoint-capture precedent).
fn wire_run(world: &mut World, sx: i32, sy: i32, tx: i32, ty: i32) {
    let (mut x, mut y) = (sx, sy);
    set_wire(world, x, y);
    while x != tx {
        if x < tx {
            x += 1;
        }
        if x > tx {
            x -= 1;
        }
        set_wire(world, x, y);
    }
    while y != ty {
        if y < ty {
            y += 1;
        }
        if y > ty {
            y -= 1;
        }
        set_wire(world, x, y);
    }
}

/// `WorldGen.PlaceTile(x, y, 135, mute, forced, -1, style)`'s `Place1x1`
/// slice (`:59939` → `:60727-60736` → `:45626-45673`): the inactive
/// destination is first cleared with `Tile.Clear(Tile | TilePaint | Slope)`
/// (`:60070-60073`), then `InWorld(x, y, 2)`, a boulder floor veto, a
/// `SolidTile2` floor and an empty cell, then active + kind 135 + `frameY =
/// 18 * style` (the default branch; `frameX` is 0 after the Clear). The
/// `forced` flag bypasses the `PlaceTile` occupancy gate only.
///
/// The boulder veto is the port's stand-in for the **open**
/// `SetBoulderSolidity(false)` window (`WorldGen.cs:11035-11046`), not a live
/// C# conjunct: the source gate reads
/// `(!TileID.Sets.Wiring.IsAMechanism[type] || tile2.type < 0 ||
/// !TileID.Sets.Boulders[tile2.type])` (`WorldGen.cs:45652`), and
/// `IsAMechanism` (`ID/TileID.cs:132`) does **not** list 135, so its first
/// term is already true and the boulder term short-circuits away. The floor
/// check is therefore plain `SolidTile2`, which sees the nine
/// `SetBoulderSolidity` kinds non-solid only while the no-traps sweep has the
/// window open (665 is never `tileSolid` regardless). This port's
/// `TILE_SOLID` boot table is static, so the veto — the whole ten-kind
/// `TileID.Sets.Boulders` set (`ID/TileID.cs:195`) — restores that reading
/// (the `not_the_bees.rs` window precedent).
fn place_plate(world: &mut World, x: i32, y: i32, style: i32) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    if active_at(world, x, y) {
        return;
    }
    // `PlaceTile` (`WorldGen.cs:60070-60073`): `Tile.Clear(Tile | TilePaint |
    // Slope)` runs on the inactive destination BEFORE `Place1x1`'s floor gate
    // (`Tile.cs:744-777`: type 0, active false, frameX/Y 0, block paint and
    // coating cleared, slope 0, halfBrick false). A refused floor therefore
    // still leaves a cleared cell (kind 0, never a stale 135).
    world.set_invisible_block(x, y, false);
    {
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.kind = 0;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.set_paint(0);
        t.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
    }
    if td::SET_BOULDERS.has(kind_at(world, x, y + 1)) {
        return;
    }
    if !solid_tile2(world, x, y + 1) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = TILE_PRESSURE_PLATE;
    t.frame_y = (18 * style) as i16;
}

/// `:26414-26419` — the C# overwrites the **seat** directly: `type = 141`,
/// `frameX = frameY = 0`, `slope(0)`, `halfBrick(false)`. The 3×3
/// `SolidTile` gate already proves the cell is an active solid tile, so
/// there is deliberately no `!active`/floor gate (the `Place1x1` slice the
/// earlier port borrowed refuses exactly the cell the C# overwrites).
/// The `TileFrame(resetFrame: true)` validity check (`:26419`) rides the
/// post-pipeline framer (the M5-STRUCT-5 idiom); `:26420` rechecks the kind.
fn place_explosives(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = TILE_EXPLOSIVES;
    t.frame_x = 0;
    t.frame_y = 0;
    t.set_slope(0);
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
}

// --- the pass body ----------------------------------------------------------

/// `WorldGen.FinishNoTraps` (`WorldGen.cs:26260-26498`): the no-traps
/// world's trap re-wiring — hearts become life-crystal boulders, unwired
/// statues grow pressure plates on red wires, unwired trapped chests grow
/// explosives, and the leftover plate-chests become plain chests.
pub(crate) fn finish_no_traps(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    let flags = opts.flags;
    if !flags.contains(SeedFlags::NO_TRAPS) {
        return;
    }
    let (width, height) = (world.width, world.height);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    let remix = flags.contains(SeedFlags::REMIX);
    // `:26262`/`:26460` — the C# `SetBoulderSolidity(solid: false)` head;
    // the live `Main.tileSolid[484]` slot follows the window.
    world.tile_solid_484 = false;
    // `:26263-26267` — the heart roll's band: 5, or 2 under FTW-&&!anniversary.
    let max_value = if flags.contains(SeedFlags::FOR_THE_WORTHY) && !tenth { 2 } else { 5 };

    // `:26268-26459` — the 50-border sweep (the boulder window is open).
    for i in 50..width - 50 {
        let mut j = 50;
        while j < height - 50 {
            // `:26273-26279` — the draw runs FIRST (the C# `&&` order), for
            // EVERY cell of the interior; a framed heart becomes the 2×2
            // life-crystal boulder.
            if rng.range(0, max_value) == 0 {
                let heart = world
                    .tile(i, j)
                    .is_some_and(|t| t.active() && t.kind == TILE_HEART && t.frame_x == 0 && t.frame_y == 0);
                if heart {
                    for &(dx, dy) in &[(0i32, 0i32), (0, 1), (1, 0), (1, 1)] {
                        if let Some(t) = world.tile_mut(i + dx, j + dy) {
                            t.kind = TILE_LIFE_CRYSTAL_BOULDER;
                        }
                    }
                }
            }
            // `:26280` — the even-cell statue/plate-chest gate.
            let gate = i % 2 == 0
                && j % 2 == 0
                && world.tile(i, j).is_some_and(|t| {
                    t.active()
                        && (t.kind == TILE_STATUE
                            || (t.kind == TILE_PLATE_CHEST && (t.frame_x == 144 || t.frame_x == 162)))
                });
            if gate {
                statue_chest_cell(world, rng, i, j, tenth, remix);
                // `:26388/:26454-26457` — the `else { j++; }` row-skip is
                // bound to the 467 test INSIDE the gate: a gate-failed cell
                // takes the C# `continue` (one `j++`, below) and no extra
                // skip; only a gate-passing cell that is not the
                // `!tenth || remix` 467 takes it (a statue cell too).
                if !(kind_at(world, i, j) == TILE_PLATE_CHEST && (!tenth || remix)) {
                    j += 1;
                }
            }
            // The `for`-loop update: reached by every cell (a `continue` is
            // exactly one `j++`).
            j += 1;
        }
    }

    // `:26460` — SetBoulderSolidity(true): the boot table already carries
    // the solid kinds; the window veto above simply stops applying. The live
    // `Main.tileSolid[484]` slot is restored with the window.
    world.tile_solid_484 = true;

    // `:26461-26477` — the 20-border unwired plate-chest sweep.
    for x in 20..width - 20 {
        for y in 20..height - 20 {
            let plate_chest = world.tile(x, y).is_some_and(|t| {
                t.active() && t.kind == TILE_PLATE_CHEST && t.frame_x == 144 && t.frame_y == 0
            });
            if !plate_chest {
                continue;
            }
            if wire_at(world, x, y)
                || wire_at(world, x + 1, y)
                || wire_at(world, x, y + 1)
                || wire_at(world, x + 1, y + 1)
            {
                continue;
            }
            // The 2×2 chest at frameX 36/54 (the C# writes all four cells).
            for &(dx, dy, fx) in &[(0i32, 0i32, 36i16), (1, 0, 54), (0, 1, 36), (1, 1, 54)] {
                if let Some(t) = world.tile_mut(x + dx, y + dy) {
                    t.kind = TILE_CHEST;
                    t.frame_x = fx;
                }
            }
        }
    }
    // `:26478-26497` — the 8000-chest 1-in-15 item-5346 add-on. The C#
    // iterates `Main.chest[]` and breaks at the first null; `world.chests`
    // is that dense prefix. The draw runs for EVERY chest (before the slot
    // gate), and a hit with slot 1 non-empty fills the first empty slot
    // from index 1 with item 5346 (`Item.SetDefaults`, stack 1).
    let max_items = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    for chest in world.chests.iter_mut().take(8000) {
        if rng.range(0, 15) != 0 {
            continue;
        }
        if chest.slots.get(1).is_none_or(|s| s.stack == 0) {
            continue;
        }
        let empty = (1..max_items).find(|&k| chest.slots.get(k).is_none_or(|s| s.stack == 0));
        if let Some(k) = empty {
            if k >= chest.slots.len() {
                chest.slots.resize(
                    k + 1,
                    crate::save::ChestItem {
                        stack: 0,
                        kind: 0,
                        prefix: 0,
                    },
                );
            }
            chest.slots[k] = crate::save::ChestItem {
                stack: 1,
                kind: 5346,
                prefix: 0,
            };
        }
    }
}

/// The gated statue/plate-chest cell (`:26284-26420`): the 3×3 wire veto,
/// the ±25 wire search, then the statue's plate placement or the
/// plate-chest's explosives placement, each with its own L-shaped wire run.
fn statue_chest_cell(world: &mut World, rng: &mut Rng, i: i32, j: i32, tenth: bool, remix: bool) {
    // `:26284-26295` — any red wire in the 3×3 around the cell vetoes the
    // SEARCH arms only; the 467 explosives arm below sits OUTSIDE the
    // `if (!flag)` block in the C# and runs regardless.
    let mut near_wire = false;
    for k in i - 1..=i + 1 {
        for l in j - 1..=j + 1 {
            if wire_at(world, k, l) {
                near_wire = true;
            }
        }
    }
    let mut num2 = -1i32;
    let mut num3 = -1i32;
    if !near_wire {
        // `:26297-26310` — the 625-draw ±25 wire search (x draw first).
        let num = 25;
        let mut found_wire = false;
        for _ in 0..num * num {
            num2 = rng.range(i - num, i + num + 1);
            num3 = rng.range(j - num, j + num + 1);
            if wire_at(world, num2, num3) {
                found_wire = true;
                break;
            }
        }
        if found_wire {
            // `:26311-26340` — wire the cell to the found wire.
            wire_run(world, i, j, num2, num3);
        } else if kind_at(world, i, j) == TILE_STATUE {
            // `:26341-26386` — the statue's 225-attempt ±15 plate placement.
            // The style draw runs EVERY attempt (it is the PlaceTile argument).
            let num = 15;
            let mut placed = false;
            for _ in 0..num * num {
                num2 = i + rng.range(-num, num + 1);
                num3 = j + rng.range(-num, num + 1);
                let style = rng.range(2, 4);
                place_plate(world, num2, num3, style);
                if kind_at(world, num2, num3) == TILE_PRESSURE_PLATE {
                    placed = true;
                    break;
                }
            }
            if placed {
                wire_run(world, i, j, num2, num3);
            }
        }
    }
    // `:26388-26452` — the plate-chest's explosives placement (the row-skip
    // decision lives in the caller, reading the same gate).
    if kind_at(world, i, j) == TILE_PLATE_CHEST && (!tenth || remix) {
        let num8 = 8;
        for _ in 0..num8 * num8 {
            let num10 = i + rng.range(-num8, num8 + 1);
            let num11 = j + rng.range(-num8, num8 + 1);
            // `:26395` — the seat kinds: dirt/stone/ore/mud/sandstone brick.
            let seat = matches!(kind_at(world, num10, num11), 0 | 1 | 59 | TILE_SANDSTONE_BRICK)
                || td::SET_ORE.has(kind_at(world, num10, num11));
            if !seat {
                continue;
            }
            // `:26399-26413` — the fully-solid 3×3 (the boulder window).
            let mut all_solid = true;
            for k in num10 - 1..=num10 + 1 {
                for l in num11 - 1..=num11 + 1 {
                    if !solid_tile_window(world, k, l) {
                        all_solid = false;
                    }
                }
            }
            if !all_solid {
                continue;
            }
            // `:26414-26419` — the C# writes 141 over the seat DIRECTLY (the
            // fully-solid 3×3 above proves the cell is active solid). The
            // `TileFrame(resetFrame: true)` validity check rides the
            // post-pipeline framer; `:26420-26423` rechecks the kind.
            place_explosives(world, num10, num11);
            // `:26420-26423` — the kind recheck after the frame check.
            if kind_at(world, num10, num11) != TILE_EXPLOSIVES {
                continue;
            }
            wire_run(world, i, j, num10, num11);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small all-air test world (the `finish_seeds.rs` test idiom).
    fn air(width: i32, height: i32) -> World {
        World::new("nt".into(), width, height)
    }

    fn put(world: &mut World, x: i32, y: i32, kind: u16) {
        let i = world.index(x, y);
        world.tiles[i].kind = kind;
        world.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn framed(world: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        put(world, x, y, kind);
        let i = world.index(x, y);
        world.tiles[i].frame_x = fx;
        world.tiles[i].frame_y = fy;
    }

    fn opts(flags: u16) -> GenOptions {
        GenOptions {
            flags: SeedFlags::from(flags),
            ..Default::default()
        }
    }

    /// The seed gate: a classic world never enters the pass — the tiles
    /// and wires are byte-identical.
    #[test]
    fn classic_world_is_untouched() {
        let mut w = air(300, 300);
        framed(&mut w, 100, 100, TILE_HEART, 0, 0);
        put(&mut w, 120, 120, TILE_STATUE);
        let before = w.tiles.clone();
        finish_no_traps(&mut w, &mut Streams::new(7).pass_rng(), &opts(0));
        assert_eq!(w.tiles, before, "a classic world reads no NO_TRAPS flag");
        assert!(!wire_at(&w, 100, 100) && !wire_at(&w, 120, 120), "no wire draws");
    }

    /// The L-run shape (`:26313-26339`): horizontal at the START row,
    /// vertical at the TARGET column — both directions.
    #[test]
    fn the_wire_run_is_l_shaped() {
        let mut w = air(300, 300);
        wire_run(&mut w, 100, 100, 104, 97);
        for x in 100..=104 {
            assert!(wire_at(&w, x, 100), "the horizontal run rides row 100");
        }
        for y in 97..=100 {
            assert!(wire_at(&w, 104, y), "the vertical run rides column 104");
        }
        assert!(!wire_at(&w, 100, 97), "the corner (start.x, end.y) stays unwired");
    }

    /// The plate write (`:45626-45673`): a SolidTile2 floor + empty cell
    /// places 135 at frameY 18*style; an occupied cell or a boulder floor
    /// refuses (665 IS in the Boulders veto set).
    #[test]
    fn the_plate_needs_a_solid_floor_and_refuses_boulder_seats() {
        let mut w = air(300, 300);
        put(&mut w, 100, 101, 1); // stone floor
        place_plate(&mut w, 100, 100, 3);
        let t = w.tiles[w.index(100, 100)];
        assert!(t.active() && t.kind == TILE_PRESSURE_PLATE);
        assert_eq!(t.frame_y, 54);
        // occupied cell refuses
        place_plate(&mut w, 100, 100, 2);
        assert_eq!(w.tiles[w.index(100, 100)].frame_y, 54);
        // boulder floor refuses (the boulder-floor veto)
        put(&mut w, 120, 121, TILE_LIFE_CRYSTAL_BOULDER);
        place_plate(&mut w, 120, 120, 2);
        assert!(!active_at(&w, 120, 120));
        // air floor refuses
        place_plate(&mut w, 140, 140, 2);
        assert!(!active_at(&w, 140, 140));
    }

    /// `PlaceTile` clears an inactive destination (`Tile.Clear(Tile | TilePaint
    /// | Slope)`, `WorldGen.cs:60070-60073`) before `Place1x1`'s floor gate, so
    /// stale frameX/slope/halfBrick/paint never survives a plate write, and a
    /// refused floor leaves kind 0 (not a stale 135 that the caller would read
    /// as placement).
    #[test]
    fn the_plate_clears_the_inactive_destination_first() {
        use crate::tile::{FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
        let mut w = air(300, 300);
        put(&mut w, 100, 101, 1); // stone floor
        {
            let i = w.index(100, 100);
            let t = &mut w.tiles[i];
            t.kind = TILE_PRESSURE_PLATE;
            t.frame_x = 36;
            t.frame_y = 18;
            t.set_slope(2);
            t.set_paint(7);
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
        }
        place_plate(&mut w, 100, 100, 3);
        let t = w.tiles[w.index(100, 100)];
        assert!(t.active() && t.kind == TILE_PRESSURE_PLATE);
        assert_eq!((t.frame_x, t.frame_y), (0, 54));
        assert_eq!((t.slope(), t.paint()), (0, 0));
        assert_eq!(t.flags & (FLAG_HALF_BRICK | FLAG_FULLBRIGHT), 0);

        // A refused floor still clears the cell: kind 0, not 135.
        let mut w = air(300, 300);
        {
            let i = w.index(100, 100);
            let t = &mut w.tiles[i];
            t.kind = TILE_PRESSURE_PLATE;
            t.frame_x = 36;
            t.set_slope(1);
        }
        place_plate(&mut w, 100, 100, 2); // air floor refuses
        let t = w.tiles[w.index(100, 100)];
        assert!(!t.active() && t.kind == 0);
        assert_eq!((t.frame_x, t.frame_y, t.slope()), (0, 0, 0));
    }

    /// The boulder window (`:11035-11046`): the nine kinds read non-solid
    /// inside the sweep; 665 is NOT in the window (it stays solid).
    #[test]
    fn the_boulder_window_vetoes_the_nine_kinds_only() {
        let mut w = air(300, 300);
        put(&mut w, 100, 100, 138);
        put(&mut w, 110, 100, 665);
        put(&mut w, 120, 100, 1);
        assert!(!solid_tile_window(&w, 100, 100), "138 is windowed out");
        // 665 is NOT in the nine-kind window, but it is also not `tileSolid`
        // at all (frame-important life-crystal boulder, `Main.cs:7434`): it
        // never reads solid in the first place.
        assert!(!solid_tile_window(&w, 110, 100), "665 is not a solid tile");
        assert!(solid_tile_window(&w, 120, 100));
    }

    /// The unwired plate-chest sweep (`:26461-26477`): a frameX-144 467
    /// with wire-free 2×2 becomes the chest 21 at frameX 36/54; a wired
    /// one stays.
    #[test]
    fn unwired_plate_chests_become_plain_chests() {
        let mut w = air(300, 300);
        framed(&mut w, 100, 100, TILE_PLATE_CHEST, 144, 0);
        framed(&mut w, 101, 100, TILE_PLATE_CHEST, 162, 0);
        framed(&mut w, 100, 101, TILE_PLATE_CHEST, 144, 18);
        framed(&mut w, 101, 101, TILE_PLATE_CHEST, 162, 18);
        framed(&mut w, 150, 150, TILE_PLATE_CHEST, 144, 0);
        set_wire(&mut w, 151, 151); // the second chest's 2×2 carries a wire
        finish_no_traps(&mut w, &mut Streams::new(7).pass_rng(), &opts(SeedFlags::NO_TRAPS));
        assert_eq!(kind_at(&w, 100, 100), TILE_CHEST);
        assert_eq!(w.tiles[w.index(100, 100)].frame_x, 36);
        assert_eq!(w.tiles[w.index(101, 100)].frame_x, 54);
        assert_eq!(w.tiles[w.index(100, 101)].frame_x, 36);
        assert_eq!(w.tiles[w.index(101, 101)].frame_x, 54);
        assert_eq!(kind_at(&w, 150, 150), TILE_PLATE_CHEST, "the wired chest stays");
    }

    /// The 8000-chest 1-in-15 item-5346 add-on (`WorldGen.cs:26478-26497`): the
    /// `Next(15)` draw runs for every chest, and a hit on a slot-1-stocked chest
    /// fills the first empty slot from index 1 with item 5346 (`SetDefaults`,
    /// stack 1); a miss draws and writes nothing. The 40×40 world makes both
    /// tile sweeps empty ranges, so the chest loop's draw is the stream's
    /// FIRST — the test walks the stream to the wanted band instead of
    /// hard-coding a seed.
    #[test]
    fn the_5346_add_on_writes_on_the_one_in_fifteen_hit() {
        fn stocked(w: &mut World) {
            w.chests.push(crate::save::ChestRecord {
                x: 100,
                y: 100,
                name: String::new(),
                slots: vec![
                    crate::save::ChestItem { stack: 0, kind: 0, prefix: 0 },
                    crate::save::ChestItem { stack: 1, kind: 2, prefix: 0 },
                ],
                max_items: 40,
            });
        }
        /// Advance the stream (one `Next(15)` at a time) until the next draw
        /// lands in the wanted band; the remaining position is what the pass
        /// sees first.
        fn walk(mut rng: Rng, hit: bool) -> Rng {
            loop {
                let mut probe = rng.clone();
                if (probe.range(0, 15) == 0) == hit {
                    return rng;
                }
                rng.range(0, 15);
            }
        }

        // The hit: slot 1 is stocked, so index 2 (the first empty slot from
        // index 1) gets 5346; index 0 is never touched, index 1 keeps its item.
        let mut w = air(40, 40);
        stocked(&mut w);
        let mut hit_rng = walk(Rng(7), true);
        finish_no_traps(&mut w, &mut hit_rng, &opts(SeedFlags::NO_TRAPS));
        assert_eq!(w.chests[0].slots.len(), 3, "the empty slot is materialised");
        assert_eq!(w.chests[0].slots[2].kind, 5346);
        assert_eq!(w.chests[0].slots[2].stack, 1);
        assert_eq!(w.chests[0].slots[2].prefix, 0);
        assert_eq!(w.chests[0].slots[0].stack, 0, "index 0 is never filled");
        assert_eq!(w.chests[0].slots[1].kind, 2, "slot 1 keeps its item");

        // The miss: the same chest with the draw outside the 1-in-15 band.
        let mut w = air(40, 40);
        stocked(&mut w);
        let mut miss_rng = walk(Rng(7), false);
        finish_no_traps(&mut w, &mut miss_rng, &opts(SeedFlags::NO_TRAPS));
        assert_eq!(w.chests[0].slots.len(), 2, "a miss writes nothing");
        assert_eq!(w.chests[0].slots[1].kind, 2);
    }

    /// The statue wiring (`:26297-26340`): a statue whose ±25 search box
    /// is dense with red wire (outside its 3×3 veto) grows the L-run to
    /// the found wire (no plate placement). The dense box makes the
    /// 625-draw search hit on the first non-veto draw.
    #[test]
    fn a_statue_near_a_wire_grows_the_l_run() {
        let mut w = air(300, 300);
        put(&mut w, 100, 100, TILE_STATUE);
        for x in 75i32..=125 {
            for y in 75i32..=125 {
                if (x - 100).abs() > 1 || (y - 100).abs() > 1 {
                    set_wire(&mut w, x, y);
                }
            }
        }
        finish_no_traps(&mut w, &mut Streams::new(7).pass_rng(), &opts(SeedFlags::NO_TRAPS));
        assert!(wire_at(&w, 100, 100), "the statue cell wires");
        assert_eq!(kind_at(&w, 100, 100), TILE_STATUE, "no plate replaces the statue");
    }

    /// The full-pipeline a==b witness: a NO_TRAPS world generates
    /// byte-identically across two runs and differs from a classic world.
    /// Written NOT run (code-only).
    #[test]
    fn the_no_traps_world_is_reproducible_and_distinct_from_classic() {
        let nt = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            flags: SeedFlags::from(SeedFlags::NO_TRAPS),
            ..Default::default()
        };
        let a = crate::worldgen::generate(&nt);
        let b = crate::worldgen::generate(&nt);
        assert_eq!(a.tiles, b.tiles, "the NO_TRAPS world is deterministic");
        let classic = GenOptions { width: 512, height: 512, seed: 42, ..Default::default() };
        let c = crate::worldgen::generate(&classic);
        assert_ne!(a.tiles, c.tiles, "the no-traps tail changes the world");
    }
}
