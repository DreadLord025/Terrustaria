//! The herbs family of the world-growth ticks (S1-K-3d split out of
//! `growth.rs`; behaviour frozen - verbatim move). The alch-seed gate
//! (`WorldGen.cs:72334-72341`), `GrowAlch` (`:46218-46340`) and the
//! harvestability predicates `IsAlchemyPlantHarvestable` (`:66779-66811`)
//! + `IsHarvestableHerbWithSeed` (`:66754-66777`) over the caller-passed
//! `WeatherCtx` seam. The public seams stay re-exported from `growth`.

use crate::UnifiedRandom;
use crate::world::World;

/// `TileID.Sets.tileAlch` (`TileID.cs`) — the herb tiles GrowAlch runs on.
pub const TILE_ALCH: [u16; 3] = [82, 83, 84];

/// The alch-seed gate (`:72338-72341`): `Main.rand.Next(num7·100) == 0`
/// calls `PlantAlch()` and then **continues** the iteration (the pick and the
/// tile update still run). `num7 = Lerp(151, 151·2.8, clamp(maxTilesX/4200 −
/// 1, 0, 1))`. Returns whether the gate fired.
pub fn alch_seed_skips(world: &World, rng: &mut UnifiedRandom) -> bool {
    rng.next_max(alch_gate_modulus(world)) == 0
}

/// `num7 * 100` (`WorldGen.cs:72334-72335`/`:72338`): `int num7 = (int)Utils.Lerp(...)`
/// truncates the lerp BEFORE the ×100. `(lerp * 100.0) as i32` would fold the
/// fractional part into the modulus (42280 instead of 42200 at t=1).
fn alch_gate_modulus(world: &World) -> i32 {
    let t = (world.width as f64 / 4200.0 - 1.0).clamp(0.0, 1.0);
    let num7 = (151.0 + (151.0 * 2.8 - 151.0) * t) as i32;
    num7 * 100
}

/// `WorldGen.PlantAlch` (`WorldGen.cs:46342-46391`): the in-game herb-seed
/// sprinkle behind `UpdateWorld`'s gate (`:72338-72341`). The worldgen copy
/// (`worldgen/surface.rs::plant_alch`) rides the pass `Rng`; this is the
/// runtime `genRand` twin. A remix world (`Main.remixWorld` ≈
/// `SeedFlags::REMIX`) takes the single full-height y draw (`Next(20,
/// maxTilesY - 20)`) instead of the classic depth ladder.
pub fn plant_alch(world: &mut World, rng: &mut UnifiedRandom) {
    // The C# `Next(20, maxTilesX - 20)` throws on a sub-vanilla world; skip
    // the attempt before any draw (the worldgen-copy convention).
    if world.width <= 40 || world.height <= 40 {
        return;
    }
    // `:46344` — the column.
    let x = rng.next_range(20, world.width - 20);
    // `:46346-46357` — the depth pick: a remix world draws one full-height y; the
    // classic world runs the ladder (`Next(40)==0` → the deep band, else
    // `Next(10)!=0` → the surface band, else anywhere).
    let hi = world.height - 20;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let mut y = if remix {
        rng.next_range(20, hi)
    } else if rng.next_max(40) == 0 {
        let lo = ((world.rock_layer + world.height as f64) / 2.0) as i32;
        if hi <= lo {
            return;
        }
        rng.next_range(lo, hi)
    } else if rng.next_max(10) != 0 {
        let lo = world.world_surface as i32;
        if hi <= lo {
            return;
        }
        rng.next_range(lo, hi)
    } else {
        rng.next_range(20, hi)
    };
    // `:46358-46360` — scan down to the first active cell.
    while y < hi && !world.tile(x, y).is_some_and(|t| t.active()) {
        y += 1;
    }
    // `:46361-46364` — the floor must be `nactive`, the cell above free and
    // dry. An out-of-world floor reads inactive (the C# null tile).
    let floor_ok = world
        .tile(x, y)
        .is_some_and(crate::tileobject::nactive);
    let above = world.tile(x, y - 1);
    if !floor_ok
        || above.is_some_and(|t| t.active())
        || above.is_some_and(|t| t.liquid != 0)
    {
        return;
    }
    // `:46365-46382` — the density box: 15 scaled by width/4200 (truncated),
    // counting `tileAlch` types (inactive cells included — the C# tests the
    // type field with no active gate).
    let radius = (15.0 * (world.width as f64 / 4200.0)) as i32;
    let x0 = (x - radius).clamp(4, world.width - 4);
    let x1 = (x + radius).clamp(4, world.width - 4);
    let y0 = (y - radius).clamp(4, world.height - 4);
    let y1 = (y + radius).clamp(4, world.height - 4);
    let mut herbs = 0;
    for i in x0..=x1 {
        for j in y0..=y1 {
            if world
                .tile(i, j)
                .is_some_and(|t| crate::tileobject::tile_alch(t.kind))
            {
                herbs += 1;
            }
        }
    }
    // `:46383-46390` — at most 5 herbs in the box; then the soil pick.
    if herbs < 5 {
        crate::worldgen::place_suitable_herb_here(world, x, y);
    }
}

/// `GrowAlch` (`WorldGen.cs:46218-46340`): the herb lifecycle. The stages
/// ride `frameX` (0/18/36/72/90/108) and the bloom target 83; the mature 84
/// blooms back; the liquid kill keeps only the matching stage.
///
/// The liquid kill runs `KillTile(x, y)` with `noItem = false`
/// (`WorldGen.cs:46229`), so its drop record must reach the caller's
/// `growth_kills` queue: `Some(TileKill)` is the returned record (the caller
/// pushes it; `None` = no kill record). The growth.rs call sites queue it.
pub fn grow_alch(
    world: &mut World,
    x: i32,
    y: i32,
    day_time: bool,
    raining: bool,
    rng: &mut UnifiedRandom,
) -> Option<crate::edit::TileKill> {
    let Some(t) = world.tile(x, y) else {
        return None;
    };
    if !t.active() {
        return None;
    }
    let mut killed: Option<crate::edit::TileKill> = None;
    // `:46224-46236`: the liquid kill — the wrong liquid for the stage
    // destroys the herb (the lava keeps only the stage-5 cactus-stem shape).
    if t.liquid > 0 {
        let stage = t.frame_x / 18;
        let lava = t.flags & crate::tile::FLAG_LIQUID_LAVA != 0;
        let water = t.liquid_kind() == crate::tile::LiquidKind::Water;
        let keep = (lava && stage == 5) || (water && (stage == 1 || stage == 4));
        if !keep {
            // W4-g83: the kill cascade's framing dispatch rides the caller's
            // ACTIVE genRand stream (the growth tick's UpdateWorldGen).
            // `GrowAlch`'s `KillTile(x, y)` uses the default `noItem = false`,
            // so the record carries the drowned herb's drops.
            killed = crate::edit::kill_tile(world, x, y, false, rng);
            // `:46234`: the C# calls `SquareTileFrame(x, y)` right after
            // `KillTile` and does NOT return — `KillTile` cleared the cell to
            // type 0 / frameX -1 (`:64546`), so the chain below re-reads the
            // live cell, matches no arm and draws nothing.
            let _ = crate::edit::square_tile_frame_default(world, x, y, rng);
        }
    }
    // `:46237`: the C# reads `Main.tile[x, y].type` live after the kill.
    let live_kind = world.tile(x, y).map(|t| t.kind).unwrap_or(0);
    if live_kind == 82 {
        // The sprout matures: the special cues bloom straight into 83.
        let frame_x = world.tile(x, y).map(|t| t.frame_x).unwrap_or(0);
        let below_surface = y as f64 > world.world_surface;
        let near_underworld = y > world.height - 200;
        // `:46239-46262`: the generic 1/50 arm. Only the fireblossom stem
        // (frameX 108) needs the extra `Next(2) == 0`; every other frame
        // blooms straight through (the C# `else { flag = true; }`). The
        // `Next(2)` draw rides the `||` short-circuit, so it fires ONLY on
        // frame 108 — the draw order matches the source. (W4-d105 doc-sweep:
        // the prior `frame_x == 108` inverted the gate — it bloomed 108
        // unconditionally and made every other frame draw the extra `Next(2)`.)
        let bloom = if rng.next_max(50) == 0 && (frame_x != 108 || rng.next_max(2) == 0) {
            true
        } else if day_time && frame_x == 0 && rng.next_max(50) == 0 {
            true
        } else if !day_time && frame_x == 18 && rng.next_max(50) == 0 {
            true
        } else if raining && frame_x == 72 && rng.next_max(50) == 0 {
            true
        } else if below_surface && frame_x == 36 && rng.next_max(50) == 0 {
            true
        } else if near_underworld && frame_x == 90 && rng.next_max(50) == 0 {
            true
        } else {
            false
        };
        if bloom {
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 83;
            }
            // `:46260`/`:46270`/`:46279`/`:46288`/`:46297`/`:46306` — every
            // 82→83 branch ends with `SquareTileFrame` (C2-11).
            let _ = crate::edit::square_tile_frame_default(world, x, y, rng);
        }
        return killed;
    }
    // `:46309-46330`: the stage-3 flash (`frameX == 36`, 2 of 3 rolls skip).
    // The C# else-if chain: the `Next(3)` draws on EVERY frame-36 cell (a 0
    // falls out of the whole chain — the 108 tail cannot match frame 36);
    // the 108 tail below is the chain's final `else if`, so it runs only
    // when the frame-36 gate fails. The port keeps the else-if shape so the
    // stream matches (no early return on a failed Next(3)).
    if world.tile(x, y).is_some_and(|t| t.frame_x == 36) && rng.next_max(3) != 0 {
        let kind = world.tile(x, y).map(|t| t.kind).unwrap_or(0);
        if kind == 83 {
            if rng.next_max(2) == 0 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 84;
                }
            }
        } else if kind == 84 || rng.next_max(5) == 0 {
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 83;
            }
        }
    } else if world.tile(x, y).is_some_and(|t| t.frame_x == 108 && t.kind == 83)
        && rng.next_max(30) == 0
    {
        // `:46331-46339`: the fireblossom tail — a blooming fireblossom
        // (83, frameX 108) matures to 84 at 1/30. (W4-d105 doc-sweep: the
        // arm was missing; the `Next(30)` draws only on a kind-83
        // frame-108 cell.) `:46338` — this arm DOES reframe (C2-11).
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 84;
        }
        let _ = crate::edit::square_tile_frame_default(world, x, y, rng);
    }
    killed
}


/// `Main`'s weather/seed state `IsAlchemyPlantHarvestable` reads
/// (`WorldGen.cs:66779-66811`) beyond the `World`'s saved fields: the
/// app's weather clock passes the live values.
#[derive(Clone, Copy, Default)]
pub struct WeatherCtx {
    /// `Main.raining`.
    pub raining: bool,
    /// `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    /// `Main.remixWorld`.
    pub remix_world: bool,
}

/// `WorldGen.IsAlchemyPlantHarvestable` (`WorldGen.cs:66779-66811`): the
/// per-style condition an herb may be harvested with a seed in hand —
/// style 0 daybloom (day), 1 moonglow (night), 3 deathweed (night +
/// blood moon / full moon), 4 waterleaf (rain or any cloud), 5 fireblossom
/// (dry or below the surface, late afternoon).
pub fn is_alchemy_plant_harvestable(world: &World, style: i32, y: i32, wx: &WeatherCtx) -> bool {
    if style == 0 && world.day_time {
        return true;
    }
    if style == 1 && !world.day_time {
        return true;
    }
    if style == 3 && !world.day_time && (world.blood_moon || world.moon_phase == 0) {
        return true;
    }
    if style == 4 && (wx.raining || wx.cloud_alpha > 0.0) {
        return true;
    }
    if style == 5 {
        let mut flag = y as f64 > world.world_surface;
        if wx.remix_world {
            flag = y < world.height - 350;
        }
        // The C# `(!Main.raining | flag)` is the bitwise bool `|` — both
        // operands are pure, so `||` is equivalent.
        if ((!wx.raining || flag) && world.time > 40500.0) {
            return true;
        }
    }
    false
}

/// `WorldGen.IsHarvestableHerbWithSeed` (`WorldGen.cs:66754-66777`): only
/// the grown herbs 83/84 carry the seed-harvest arm — 84 always is, and
/// 83 when its style's condition holds (the plain herb 82 never is).
pub fn is_harvestable_herb_with_seed(
    world: &World,
    kind: u16,
    style: i32,
    y: i32,
    wx: &WeatherCtx,
) -> bool {
    match kind {
        82 => false,
        83 | 84 => kind == 84 || is_alchemy_plant_harvestable(world, style, y, wx),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::test_fixtures::{put, world};
    use crate::tile::FLAG_ACTIVE;

    /// `WorldGen.cs:72334-72338`: the int cast truncates the lerp BEFORE the
    /// `×100`. At the 8400-wide saturation the C# modulus is `(int)422.8 * 100
    /// = 42200`, not `42280`.
    #[test]
    fn the_alch_gate_truncates_before_the_hundred_multiply() {
        let small = World::new("alch-small".into(), 4200, 400);
        let wide = World::new("alch-wide".into(), 8400, 400);
        assert_eq!(super::alch_gate_modulus(&small), 15100);
        assert_eq!(super::alch_gate_modulus(&wide), 42200);
    }

    #[test]
    fn the_alch_gate_uses_the_world_size_lerp() {
        // `:72334-72341`: `num7 = Lerp(151, 422.8, maxTilesX/4200 − 1)` —
        // the 4200-wide world sits at t = 0 → 151; a 8400-wide world at
        // t = 1 → 422.8. The gate skips on `Next(num7·100) == 0`.
        let w = world();
        let mut rng = UnifiedRandom::new(5);
        let skips = (0..1000).filter(|_| alch_seed_skips(&w, &mut rng)).count();
        // The skip chance = 1/(151·100) ≈ 1/15100 → ~0.07/1000 rolls; the
        // 4200-world roll is nearly never skipped.
        assert_eq!(skips, 0, "seed 5 never skips the t=0 gate");
        // The t=1 endpoint: an 8400-wide world pins modulus 42200 exactly
        // (the truncation test above also checks it), so a wrong modulus
        // cannot pass this test.
        let wide = World::new("alch-wide".into(), 8400, 400);
        assert_eq!(super::alch_gate_modulus(&wide), 42200);
    }

    #[test]
    fn the_herb_lifecycle_blooms_by_the_cues() {
        // a03-G10-2: pin every cue arm on a SINGLE tick. The generic
        // `Next(50) == 0` arm (`WorldGen.cs:46239`) is the chain's first
        // branch, so a loop-until-bloom case cannot tell a cue arm from it —
        // it can bloom on the generic roll alone. Each seed below has its
        // FIRST `Next(50) != 0` (the generic arm misses) and its SECOND
        // `Next(50) == 0` (the cue's own roll fires), so only the cue arm can
        // produce the bloom. The seeds are derived from the UnifiedRandom
        // stream and cross-checked against `unified_random`'s GOLDEN_0 /
        // GOLDEN_42 vectors.
        // Day cue (`:46263`): frameX 0 (daybloom) + day.
        let mut w = world();
        put(&mut w, 30, 90, 82, 0);
        // Grass support: GrowAlch's SquareTileFrame runs CheckAlch, which
        // kills an unsupported herb (:46425-46545) — the real herb sits on soil.
        put(&mut w, 30, 91, 2, 0);
        let mut rng = UnifiedRandom::new(62);
        grow_alch(&mut w, 30, 90, true, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "the day cue blooms frame 0");
        // Night cue (`:46272`): frameX 18 (moonglow) + night.
        let mut w = world();
        put(&mut w, 30, 90, 82, 18);
        put(&mut w, 30, 91, 60, 0); // jungle-grass support (CheckAlch style 1)
        let mut rng = UnifiedRandom::new(137);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "the night cue blooms frame 18");
        // Rain cue (`:46281`): frameX 72 (waterleaf) + rain.
        let mut w = world();
        put(&mut w, 30, 90, 82, 72);
        put(&mut w, 30, 91, 53, 0); // sand support (CheckAlch style 4)
        let mut rng = UnifiedRandom::new(154);
        grow_alch(&mut w, 30, 90, false, true, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "the rain cue blooms frame 72");
        // Below-surface cue (`:46290`): frameX 36 (blinkroot) + y > surface.
        let mut w = world();
        put(&mut w, 30, 150, 82, 36);
        put(&mut w, 30, 151, 59, 0); // mud support (CheckAlch style 2)
        let mut rng = UnifiedRandom::new(229);
        grow_alch(&mut w, 30, 150, false, false, &mut rng);
        assert_eq!(w.tile(30, 150).unwrap().kind, 83, "the depth cue blooms frame 36");
        // Underworld cue (`:46299`): frameX 90 + y > maxTilesY - 200.
        let mut w = world();
        put(&mut w, 30, 250, 82, 90);
        put(&mut w, 30, 251, 57, 0); // ash support (CheckAlch style 5)
        let mut rng = UnifiedRandom::new(304);
        grow_alch(&mut w, 30, 250, false, false, &mut rng);
        assert_eq!(w.tile(30, 250).unwrap().kind, 83, "the underworld cue blooms frame 90");
        // The generic arm (`:46239-46262`): every frame except 108 blooms on
        // `Next(50) == 0` regardless of the cue — the cue arms are the
        // chain's fallbacks.
        let mut w = world();
        put(&mut w, 30, 90, 82, 0);
        put(&mut w, 30, 91, 2, 0); // grass support (CheckAlch style 0)
        let mut rng = UnifiedRandom::new(3);
        let mut bloomed = false;
        for _ in 0..400 {
            grow_alch(&mut w, 30, 90, false, false, &mut rng);
            if w.tile(30, 90).unwrap().kind == 83 {
                bloomed = true;
                break;
            }
        }
        assert!(bloomed, "the generic 1/50 arm blooms any frame");
    }

    #[test]
    fn the_wrong_liquid_kills_the_herb() {
        // Stage-0 sprout on water: `frameX/18 == 0` is neither 1 nor 4, so
        // the herb dies (`WorldGen.cs:46224-46236`).
        let mut w = world();
        put(&mut w, 30, 90, 82, 0);
        let i = w.index(30, 90);
        w.tiles[i].liquid = 200;
        let mut rng = UnifiedRandom::new(1);
        let kill = grow_alch(&mut w, 30, 90, true, false, &mut rng);
        assert!(
            w.tile(30, 90).unwrap().flags & FLAG_ACTIVE == 0,
            "the water on the stage-0 herb kills it"
        );
        // c3054: `GrowAlch`'s `KillTile(x, y)` (`WorldGen.cs:46229`, default
        // `noItem = false`) returns its drop record through `growth_kills`.
        let kill = kill.expect("the drowned herb's TileKill record is surfaced");
        assert_eq!(kill.kind, 82, "the record names the killed herb kind");
        assert!(!kill.survived, "the herb really died");
        // The keep matrix (`WorldGen.cs:46227`): lava keeps only `frameX/18
        // == 5` (frameX 90); water (liquidType 0) keeps `frameX/18 == 1`
        // (18) and `== 4` (72). Use kind 83 so the surviving herb is
        // observed without the 82 sprout-bloom arm firing.
        for (frame_x, lava, keep) in [
            (90i16, true, true),
            (18, false, true),
            (72, false, true),
            (18, true, false),
        ] {
            let mut w = world();
            put(&mut w, 30, 90, 83, frame_x);
            let i = w.index(30, 90);
            w.tiles[i].liquid = 200;
            if lava {
                w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
            }
            let mut rng = UnifiedRandom::new(1);
            let kill = grow_alch(&mut w, 30, 90, false, false, &mut rng);
            let t = w.tile(30, 90).unwrap();
            assert_eq!(
                t.flags & FLAG_ACTIVE != 0,
                keep,
                "frameX {frame_x} lava {lava}: keep {keep}"
            );
            assert_eq!(
                kill.is_some(),
                !keep,
                "frameX {frame_x} lava {lava}: the kill record exists only on the drowned arm"
            );
            if keep {
                assert_eq!(t.kind, 83, "the kept herb's kind is unchanged");
            }
        }
    }

    /// W4-d105 doc-sweep: the generic 1/50 arm's frame-108 gate
    /// (`WorldGen.cs:46239-46262`). The fireblossom stem (frameX 108) blooms
    /// only when the extra `Next(2) == 0` passes; every other frame blooms
    /// straight through. Seeds 35/102 are hand-derived .NET UnifiedRandom
    /// fixtures whose FIRST `Next(50)` is 0 and whose following `Next(2)` is
    /// 0 (seed 35) / 1 (seed 102) — one tick, no cue arms involved.
    #[test]
    fn w4_d105_the_generic_bloom_gate_is_frame_108_only() {
        // Frame 0 (daybloom stem): the generic arm blooms with NO extra
        // draw — seed 35's first Next(50) == 0 suffices.
        let mut w = world();
        put(&mut w, 30, 90, 82, 0);
        put(&mut w, 30, 91, 2, 0); // grass support (CheckAlch style 0)
        let mut rng = UnifiedRandom::new(35);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "frame 0 blooms outright");
        // Frame 108 + Next(2) == 0 (seed 35): the fireblossom blooms too.
        let mut w = world();
        put(&mut w, 30, 90, 82, 108);
        put(&mut w, 30, 91, 147, 0); // snow support (CheckAlch style 6)
        let mut rng = UnifiedRandom::new(35);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "108 blooms on Next(2)==0");
        // Frame 108 + Next(2) == 1 (seed 102): the gate holds the sprout —
        // and the cue arms cannot rescue it (108 matches no cue), so the
        // tick ends with the kind unchanged.
        let mut w = world();
        put(&mut w, 30, 90, 82, 108);
        put(&mut w, 30, 91, 147, 0); // snow support (CheckAlch style 6)
        let mut rng = UnifiedRandom::new(102);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 82, "108 holds on Next(2)==1");
    }

    /// W4-d105 doc-sweep: the fireblossom maturity tail
    /// (`WorldGen.cs:46331-46339`) — a blooming fireblossom (83, frameX 108)
    /// matures to 84 at 1/30. Seed 35's first `Next(30)` is 0 (fires), seed
    /// 1's is non-zero (skips); both hand-derived .NET fixtures.
    #[test]
    fn w4_d105_the_fireblossom_tail_matures_at_one_in_thirty() {
        let mut w = world();
        put(&mut w, 30, 90, 83, 108);
        put(&mut w, 30, 91, 147, 0); // snow support (CheckAlch style 6)
        let mut rng = UnifiedRandom::new(35);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 84, "the 1/30 tail fires");
        // The miss: seed 1's Next(30) != 0 — the bloom stays.
        let mut w = world();
        put(&mut w, 30, 90, 83, 108);
        put(&mut w, 30, 91, 147, 0); // snow support (CheckAlch style 6)
        let mut rng = UnifiedRandom::new(1);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "the 1/30 tail skips");
        // The kind gate: a frame-108 SPROUT (82) never reaches the tail —
        // the 82 arm returns first (its generic gate misses on seed 1).
        let mut w = world();
        put(&mut w, 30, 90, 82, 108);
        put(&mut w, 30, 91, 147, 0); // snow support (CheckAlch style 6)
        let mut rng = UnifiedRandom::new(1);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 82, "the tail is 83-only");
        // The frame gate: a frame-36 bloom (blinkroot) takes the stage-3
        // flash arm instead — never the 108 tail. Seed 35's first Next(3)
        // is 0, so the flash arm's `Next(3) != 0` gate FAILS and the tick
        // ends with the kind unchanged (the 108 tail must not have run).
        let mut w = world();
        put(&mut w, 30, 90, 83, 36);
        put(&mut w, 30, 91, 59, 0); // mud support (CheckAlch style 2)
        let mut rng = UnifiedRandom::new(35);
        grow_alch(&mut w, 30, 90, false, false, &mut rng);
        assert_eq!(w.tile(30, 90).unwrap().kind, 83, "the flash arm owns frame 36");
    }

    #[test]
    fn the_alch_harvest_matrix_runs_the_style_conditions() {
        // `IsAlchemyPlantHarvestable` (`WorldGen.cs:66779-66811`): the
        // per-style gates, against a daytime world under the surface
        // (world_surface = 100 in the 4200×400 fixture).
        let mut w = world();
        let dry = WeatherCtx::default();
        let rainy = WeatherCtx {
            raining: true,
            ..WeatherCtx::default()
        };
        // style 0 (daybloom): day only.
        w.day_time = true;
        assert!(is_alchemy_plant_harvestable(&w, 0, 120, &dry));
        w.day_time = false;
        assert!(!is_alchemy_plant_harvestable(&w, 0, 120, &dry));
        // style 1 (moonglow): night only.
        assert!(is_alchemy_plant_harvestable(&w, 1, 120, &dry));
        // style 3 (deathweed): night + (blood moon or full moon) — the
        // fixture's moon_phase 0 is the full moon.
        assert!(is_alchemy_plant_harvestable(&w, 3, 120, &dry));
        w.moon_phase = 4;
        assert!(!is_alchemy_plant_harvestable(&w, 3, 120, &dry));
        w.blood_moon = true;
        assert!(is_alchemy_plant_harvestable(&w, 3, 120, &dry));
        w.blood_moon = false;
        // style 4 (waterleaf): rain or any cloud.
        assert!(!is_alchemy_plant_harvestable(&w, 4, 120, &dry));
        assert!(is_alchemy_plant_harvestable(&w, 4, 120, &rainy));
        let cloudy = WeatherCtx {
            cloud_alpha: 0.1,
            ..WeatherCtx::default()
        };
        assert!(is_alchemy_plant_harvestable(&w, 4, 120, &cloudy));
        // style 5 (fireblossom): late afternoon (the C#'s
        // `Main.time > 40500.0` is strict) + the rain/height arm — the
        // herb harvests when it is not raining, or when it sits BELOW the
        // surface (`y > worldSurface`, the rows the rain does not reach).
        w.time = 40501.0;
        assert!(is_alchemy_plant_harvestable(&w, 5, 90, &dry));
        assert!(is_alchemy_plant_harvestable(&w, 5, 120, &rainy));
        assert!(!is_alchemy_plant_harvestable(&w, 5, 90, &rainy));
        // An unknown style never harvests.
        assert!(!is_alchemy_plant_harvestable(&w, 2, 90, &dry));
    }

    #[test]
    fn the_seed_harvest_arm_covers_the_grown_herbs() {
        // `IsHarvestableHerbWithSeed` (`WorldGen.cs:66754-66777`): only
        // 83/84 — 84 always, 83 through its style, 82 never.
        let mut w = world();
        w.day_time = true;
        let dry = WeatherCtx::default();
        assert!(!is_harvestable_herb_with_seed(&w, 82, 0, 90, &dry));
        assert!(is_harvestable_herb_with_seed(&w, 84, 0, 90, &dry));
        assert!(is_harvestable_herb_with_seed(&w, 83, 0, 90, &dry));
        w.day_time = false;
        assert!(!is_harvestable_herb_with_seed(&w, 83, 0, 90, &dry));
        assert!(is_harvestable_herb_with_seed(&w, 83, 1, 90, &dry));
        // A non-herb kind never harvests.
        assert!(!is_harvestable_herb_with_seed(&w, 1, 0, 90, &dry));
    }
}
