//! The `Life Crystals` pass (`WorldGen.cs:16861-16960`) + `AddLifeCrystal`
//! (`:32222-32289`) + `AddManaCrystal` (`:32291-32358`): the 2×2 heart
//! crystals (12) on cave floors below the surface band, plus the mana
//! crystals (639) of the errorWorld/noSurface arm.
//!
//! Deviations: the `Main.starGame` multiplier (`:16883`, repeated at `:16927`)
//! is an unported runtime mode (the port-wide `starGame` deferral: `starsHit`
//! is 0 during worldgen so `starGameMath(0.2)` returns 1.0); the
//! `tileSolid[225] = false` boot-table toggle (`:16958`) is not modelled —
//! the port's boot table stands (the `mini_biomes.rs::solid_tile2` deferral
//! precedent). The For the Worthy `Main.tileSolid[56] = false` toggle
//! (`:16869-16872`, restored at MicroBiomes `:21072-21075`) IS modelled where
//! this pass reads it: `add_crystal` treats obsidian (56) as non-solid in the
//! floor/support scans under `SeedFlags::FOR_THE_WORTHY`, and the pass-head
//! `NotTheBees()` call uses `not_the_bees::not_the_bees_obsidian_non_solid`
//! (`pipeline.rs::step_life_crystals`). The `errorWorld` shuffle
//! (`DoErrorWorldShuffleBlocks`, `:16865-16867`) is invoked at the pass head
//! in `pipeline.rs::step_life_crystals`; the rest of the pass window
//! (downstream passes up to MicroBiomes) is per-pass state in their own
//! modules.
//! The skyblock sparsity arm IS carried: `AddLifeCrystal`/`AddManaCrystal`
//! reject a site within 50 tiles of an existing crystal (`:32245`/`:32314`)
//! and the retry budget is 10 (`:16887-16891`).

use super::biome_detail::empty_tile_check;
use super::noise::Rng;
use crate::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK, LiquidKind};
use crate::tiledata::TILE_SOLID;
use crate::world::World;

/// `WorldGen.IsTileNearby(x, y, kind, radius)` (`WorldGen.cs:8810`): any
/// active `kind` in the square radius.
fn is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, radius: i32) -> bool {
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if world
                .tile(x + dx, y + dy)
                .is_some_and(|t| t.active() && t.kind == kind)
            {
                return true;
            }
        }
    }
    false
}

/// `Main.offLimitBorderTiles` (`Main.cs:463`: 40).
const OFF_LIMIT_BORDER_TILES: i32 = 40;

/// `Main.wallDungeon` (`Main.cs:10884-10892`) — the nine dungeon walls
/// (the `evil.rs::WALL_DUNGEON` slice).
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];

/// `Tile.nactive()` (`Tile.cs:240-247`) — active and not wired-inactive.
fn nactive(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active() && (t.flags & crate::tile::FLAG_INACTIVE) == 0
    })
}

/// `Tile.anyLava()` / `Tile.anyShimmer()` (`Tile.cs:410-435`) — liquid > 0
/// of the kind.
fn any_lava(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava)
}

fn any_shimmer(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer)
}

/// `WorldGen.AddLifeCrystal` (`WorldGen.cs:32222-32289`) /
/// `AddManaCrystal` (`:32291-32358`) — identical bodies bar the placed kind
/// (12 vs 639) and the moot skyblock gate. Scan down for the first active
/// `tileSolid` cell (the RAW table — solid-top platforms count), then the
/// lava/shimmer vetoes over the crystal's top row, the 2×2 empty check, the
/// dungeon-wall veto at the floor, the two-solid support cells below (which
/// flatten their slope/half-brick), and the four frame writes (18 px grid).
fn add_crystal(world: &mut World, i: i32, j: i32, kind: u16, skyblock: bool) -> bool {
    // `WorldGen.cs:16869-16872` — the For the Worthy pass-head
    // `Main.tileSolid[56] = false` (restored at MicroBiomes `:21072-21075`):
    // obsidian reads non-solid for the floor/support `tileSolid` scans.
    let ftw = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    let tile_solid = |kind: u16| {
        TILE_SOLID.has(kind)
            && !(ftw && kind == 56)
            // `A06-0015`: live `Main.tileSolid` (162/226/190/192/484/481-483/
            // 659 windows at the LifeCrystals pass).
            && world.tile_solid_live(kind)
    };
    for k in j..world.height {
        let floor_solid = world
            .tile(i, k)
            .is_some_and(|t| t.active() && tile_solid(t.kind));
        if !floor_solid {
            continue;
        }
        let num = k - 1;
        // `:32229-32236` — the lava/shimmer vetoes over the top row.
        if any_lava(world, i, num - 1) || any_lava(world, i - 1, num - 1) {
            return false;
        }
        if any_shimmer(world, i, num - 1) {
            return false;
        }
        // `:32237-32240` — the 2×2 box must be empty (ignoreID −1).
        if !empty_tile_check(world, i - 1, i, num - 1, num, -1) {
            return false;
        }
        // `:32241-32244` — no dungeon wall behind the lower-right cell.
        if world
            .tile(i, num)
            .is_some_and(|t| WALL_DUNGEON.contains(&t.wall))
        {
            return false;
        }
        // `:32245` / `:32314` — the skyblock 50-tile spacing veto.
        if skyblock && is_tile_nearby(world, i, num, kind, 50) {
            return false;
        }
        // `:32249-32258` — the two support cells below must be nactive and
        // raw-solid.
        for sx in [i - 1, i] {
            let supported = nactive(world, sx, num + 1)
                && world
                    .tile(sx, num + 1)
                    .is_some_and(|t| tile_solid(t.kind));
            if !supported {
                return false;
            }
        }
        // `:32259-32268` — flatten the supports' slopes/half-bricks
        // (`blockType() != 0` ⟺ half-brick or slope > 0, `Tile.cs:202-214`).
        for sx in [i - 1, i] {
            if let Some(t) = world.tile_mut(sx, num + 1) {
                if t.half_brick() || t.slope() != 0 {
                    t.set_slope(0);
                    t.flags &= !FLAG_HALF_BRICK;
                }
            }
        }
        // `:32269-32284` — the four 2×2 frame writes.
        for (dx, dy) in [(-1i32, -1i32), (0, -1), (-1, 0), (0, 0)] {
            if let Some(t) = world.tile_mut(i + dx, num + dy) {
                t.flags |= FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = if dx == 0 { 18 } else { 0 };
                t.frame_y = if dy == 0 { 18 } else { 0 };
            }
        }
        return true;
    }
    false
}

/// One placement loop of the pass (`:16892-16918` / `:16930-16956`): `count`
/// crystals, each retrying the y/x draw pair until placement or the
/// 10000-failure budget. The classic y band is
/// `((int)(worldSurface * 2 + rockLayer)) / 3 .. height − 300`; remix
/// REDRAWS y over `worldSurface .. height − 400` (the classic draw is still
/// consumed, `:16900-16904`).
fn crystal_loop(
    world: &mut World,
    count: i32,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    skyblock: bool,
    kind: u16,
    rng: &mut Rng,
) {
    let budget = if skyblock { 10 } else { 10000 };
    let band_lo = ((world_surface * 2.0 + rock_layer) as i32) / 3;
    for _ in 0..count {
        let mut flag = false;
        let mut num3 = 0;
        while !flag {
            let mut j = rng.range(band_lo, world.height - 300);
            if remix {
                j = rng.range(world_surface as i32, world.height - 400);
            }
            let x = rng.range(OFF_LIMIT_BORDER_TILES, world.width - OFF_LIMIT_BORDER_TILES);
            if add_crystal(world, x, j, kind, skyblock) {
                flag = true;
            } else {
                num3 += 1;
                if num3 >= budget {
                    flag = true;
                }
            }
        }
    }
}

/// The `Life Crystals` pass (`WorldGen.cs:16861-16960`). The skyblock gate
/// and the unported seed transforms live in the step adapter / module note.
/// Sub-vanilla size guard (the mining-explosives convention): the C# `Next`
/// only faults when min > max, so ONLY inverted bands are skipped before any
/// draw (`width < 80`, `height − 300 < band_lo`, remix
/// `height − 400 < surface`); an equal band is a legal `Next(min, min)` that
/// draws one sample and returns min.
pub(crate) fn pass_life_crystals(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    tenth_anniversary: bool,
    mana_arm: bool,
    skyblock: bool,
    rng: &mut Rng,
) {
    let band_lo = ((world_surface * 2.0 + rock_layer) as i32) / 3;
    if world.width < OFF_LIMIT_BORDER_TILES * 2
        || world.height - 300 < band_lo
        || (remix && world.height - 400 < world_surface as i32)
    {
        return;
    }
    // `:16878-16882` — the count and the anniversary multiplier.
    let area = (world.width * world.height) as f64;
    let mut num = area * 2E-05;
    if tenth_anniversary {
        num *= 1.2;
    }
    crystal_loop(world, num as i32, world_surface, rock_layer, remix, skyblock, 12, rng);
    // `:16919-16957` — the errorWorld/noSurface mana-crystal arm.
    if mana_arm {
        let mut num = area * 1E-05;
        if tenth_anniversary {
            num *= 1.2;
        }
        crystal_loop(world, num as i32, world_surface, rock_layer, remix, skyblock, 639, rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stone world with an air pocket at rows 60-63 over a solid floor
    /// row 64, columns 48-53 — a crystal at x=50 finds the floor at k=64
    /// (num=63), the 2×2 box rows 62-63 is empty, the supports row 64 solid.
    fn pocket_world() -> World {
        let mut world = World::new("lc".into(), 200, 500);
        for y in 0..500 {
            for x in 0..200 {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for y in 60..64 {
            for x in 48..54 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        world
    }

    #[test]
    fn add_life_crystal_places_the_2x2_on_the_floor() {
        let mut world = pocket_world();
        assert!(add_crystal(&mut world, 50, 60, 12, false));
        for (dx, dy, fx, fy) in [(-1, -1, 0, 0), (0, -1, 18, 0), (-1, 0, 0, 18), (0, 0, 18, 18)] {
            let t = world.tile(50 + dx, 63 + dy).unwrap();
            assert!(t.active() && t.kind == 12);
            assert_eq!((t.frame_x, t.frame_y), (fx, fy));
        }
    }

    #[test]
    fn add_life_crystal_vetoes_lava_over_the_box() {
        let mut world = pocket_world();
        // The veto cell (i, num − 1) = (50, 62) — lava in the box's top row.
        let i = world.index(50, 62);
        world.tiles[i].liquid = 255;
        world.tiles[i].flags |= crate::tile::FLAG_LIQUID_LAVA;
        assert!(!add_crystal(&mut world, 50, 60, 12, false));
    }

    #[test]
    fn add_life_crystal_vetoes_the_dungeon_wall() {
        let mut world = pocket_world();
        let __bi = world.index(50, 63);
        world.tiles[__bi].wall = 7;
        assert!(!add_crystal(&mut world, 50, 60, 12, false));
    }

    #[test]
    fn add_life_crystal_flattens_a_sloped_support() {
        let mut world = pocket_world();
        let s = world.index(49, 64);
        world.tiles[s].flags |= FLAG_HALF_BRICK;
        assert!(add_crystal(&mut world, 50, 60, 12, false));
        assert!(!world.tiles[s].half_brick(), "the support flattens");
    }

    #[test]
    fn life_crystals_pass_is_deterministic_for_a_seed() {
        let base = pocket_world();
        let mut a = base.clone();
        let mut b = base.clone();
        // width 200 > 80, height 500 − 300 = 200 > band ((20*2+100)/3=46).
        pass_life_crystals(&mut a, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        pass_life_crystals(&mut b, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    #[test]
    fn life_crystals_size_guard_draws_nothing() {
        let mut world = World::new("tiny".into(), 60, 100);
        let mut rng = Rng(0x5EED);
        pass_life_crystals(&mut world, 20.0, 50.0, false, false, false, false, &mut rng);
        assert_eq!(rng.0, Rng(0x5EED).0, "the size guard draws nothing");
    }

    /// c30173/c30175/c30176: `width == 80` gives C# `Next(40, 40)` — a legal
    /// empty band that consumes one Sample and returns 40, so the loop runs
    /// and draws; only `width < 80` (min > max, C# throws) skips.
    #[test]
    fn life_crystals_width_80_still_draws() {
        let mut world = World::new("edge80".into(), 80, 1000);
        let mut rng = Rng(0x5EED);
        pass_life_crystals(&mut world, 20.0, 100.0, false, false, false, false, &mut rng);
        assert_ne!(rng.0, Rng(0x5EED).0, "width 80 is a legal C# band and consumes draws");
    }

    #[test]
    fn mana_arm_places_the_639_family() {
        // A1-1: the mana 2×2 is a stream roll; pick the first seed that
        // places it (the strict assertion then runs on that world).
        let seed = (1u64..2000)
            .find(|&s| {
                let mut w = pocket_world();
                pass_life_crystals(&mut w, 20.0, 100.0, false, false, true, false, &mut Rng(s));
                w.tiles.iter().filter(|t| t.active() && t.kind == 639).count() >= 4
            })
            .expect("a seed places the mana 2×2");
        let mut world = pocket_world();
        // area 200*500 = 100000 → 2 hearts + 1 mana crystal.
        pass_life_crystals(&mut world, 20.0, 100.0, false, false, true, false, &mut Rng(seed));
        let mana = world.tiles.iter().filter(|t| t.active() && t.kind == 639).count();
        assert!(mana >= 4, "the mana arm places a 2×2 ({mana})");
    }

    /// c3240: the For the Worthy `Main.tileSolid[56] = false`
    /// (`WorldGen.cs:16869-16872`) makes obsidian non-solid in
    /// `AddLifeCrystal`'s floor (`:32226`) and support (`:32251-32258`) scans.
    #[test]
    fn add_life_crystal_ftw_treats_obsidian_as_non_solid() {
        use crate::seeds::SeedFlags;
        // Support cell: the left support (49, 64) is obsidian; under FTW it
        // fails `Main.tileSolid[56]` so the crystal is refused.
        let mut plain = pocket_world();
        plain.tile_mut(49, 64).unwrap().kind = 56;
        assert!(add_crystal(&mut plain, 50, 60, 12, false), "obsidian is solid on a classic world");
        let mut ftw = pocket_world();
        ftw.tile_mut(49, 64).unwrap().kind = 56;
        ftw.seeds |= SeedFlags::from(SeedFlags::FOR_THE_WORTHY);
        assert!(!add_crystal(&mut ftw, 50, 60, 12, false), "FTW support cell 56 is non-solid");

        // Floor cell: the column floor (50, 64) is obsidian. Classic places on
        // it; FTW skips it, the next floor is row 65 and the active obsidian in
        // the 2×2 box (`EmptyTileCheck`, `:32237`) refuses the site.
        let mut plain = pocket_world();
        plain.tile_mut(50, 64).unwrap().kind = 56;
        assert!(add_crystal(&mut plain, 50, 60, 12, false), "classic floor scan stops on 56");
        let mut ftw = pocket_world();
        ftw.tile_mut(50, 64).unwrap().kind = 56;
        ftw.seeds |= SeedFlags::from(SeedFlags::FOR_THE_WORTHY);
        assert!(!add_crystal(&mut ftw, 50, 60, 12, false), "FTW floor scan skips 56");
        assert!(
            !ftw.tile(50, 63).is_some_and(|t| t.active() && t.kind == 12),
            "no crystal placed through the obsidian"
        );
    }
}
