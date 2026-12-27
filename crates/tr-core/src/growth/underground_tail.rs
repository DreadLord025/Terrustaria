//! The UNDERGROUND tail of `WorldGen.UpdateWorld_GrassGrowth`
//! (`WorldGen.cs:75246-75339`, the second `switch (type)` after the soil
//! scan) plus its `PlaceCatTail` dependency (`:59221-59335`) — W4-g42
//! dispatcher follow-up D4. The port's `grass.rs::update_world_grass_growth`
//! carried only the table + plant roll + soil scan; the tail switch (the
//! jungle case-60 Plantera-bulb/life-fruit/rose arms and the mushroom
//! case-70 cattail/tree arm) never ran underground. The case-70 arm lives
//! inline in `grass.rs` (it feeds the `fx` queue); this module owns case 60.
//!
//! `PlaceCatTail` is c33's claimed helper on the worldgen side
//! (`worldgen/ocean.rs::place_cat_tail` over the xorshift `Rng`, fd7fae0e);
//! this runtime copy rides the caller's live `UnifiedRandom` (`genRand ==
//! Main.rand`): the write tail's `SquareTileFrame(x, num)` (`:59333`) runs the
//! 3×3 `TileFrame` walk → `CheckCatTail` (`:86480-86482`) whose
//! shallow-water/deep-tip tests draw `genRand.Next(4)` (`:59444`/`:59448`).
//! The gen-time slope flatten (`:59317`) is behind `isGeneratingOrLoadingWorld`,
//! which is false here.
//!
//! Deviations (ANALYSIS): the `netMode == 2` sends stay the MP layer's job.
//! The life-fruit odds/scan radius read `Main.expertMode`
//! (`World.game_mode` 1|2 plus the `getGoodWorld` bump, or the Journey
//! slider override — `Main.cs:2899`, `:2901-2926`), and the bulb/fruit
//! `SquareTileFrame` re-frames (`WorldGen.cs:75272-75274`, `:75304-75305`)
//! ride the caller's live `genRand` stream (`square_tile_frame_gen`).

use crate::tile::FLAG_ACTIVE;
use crate::UnifiedRandom;
use crate::world::World;

/// `Main.expertMode` (`Main.cs:2899`: `Difficulty >= Expert`), with
/// `Main.Difficulty` (`Main.cs:2901-2926`): the Journey
/// `_gameModeDifficultyOverride` when set (`World::difficulty_override`,
/// synced by the app's growth tick), else GameMode 1/2, plus the
/// For-the-worthy `getGoodWorld` bump.
fn expert_mode(world: &World) -> bool {
    let base = world.difficulty_override.unwrap_or(match world.game_mode {
        1 => 2.0,
        2 => 3.0,
        _ => 1.0,
    });
    let bump = if world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY) { 1.0 } else { 0.0 };
    base + bump >= 2.0
}

/// The underground tail switch (`WorldGen.cs:75246-75339`). `flag` is the
/// plant-above roll's attempt flag (the C# `flag` at `:75187-75197` — set BEFORE
/// `PlaceTile`, so true when the roll fired and the density gate passed,
/// regardless of whether the placement took).
pub(super) fn underground_grass_tail(
    world: &mut World,
    i: i32,
    j: i32,
    min_j: i32,
    kind: u16,
    flag: bool,
    rng: &mut UnifiedRandom,
) {
    match kind {
        60 => {
            // `:75250`: `flag || Next(25) != 0 || liquid != 0` → break. The
            // Next(25) draws only when the plant roll did NOT fire.
            if flag
                || rng.next_max(25) != 0
                || world.tile(i, min_j).is_some_and(|t| t.liquid != 0)
            {
                return;
            }
            // `:75254-75280`: the Plantera bulb 238 — hardmode + all three
            // mechs down + Next(60), then the ±150 density scan (step 2).
            if world.hard_mode
                && world.downed_mech_boss1
                && world.downed_mech_boss2
                && world.downed_mech_boss3
                && rng.next_max(60) == 0
            {
                let mut flag4 = true;
                let num6 = 150;
                'scan: for m in (i - num6..i + num6).step_by(2) {
                    for n in (j - num6..j + num6).step_by(2) {
                        // The m>1/n>1 guards keep the reads in-world (the
                        // port's index would wrap a negative coordinate).
                        if m > 1
                            && m < world.width as i32 - 2
                            && n > 1
                            && n < world.height as i32 - 2
                            && world
                                .tile(m, n)
                                .is_some_and(|t| t.active() && t.kind == 238)
                        {
                            flag4 = false;
                            break 'scan;
                        }
                    }
                }
                if flag4 {
                    super::jungle::place_jungle_plant(world, i, min_j, 238, 0, 0, true, rng);
                    // `:75272-75274`: frame the bulb and its neighbours —
                    // `SquareTileFrame(238)` → `CheckJunglePlant` re-derives
                    // the 2×2 patch (and would summon Plantera on a break);
                    // the reframe rides the caller's live `genRand` stream.
                    crate::edit::square_tile_frame_gen(world, i, min_j, rng);
                    crate::edit::square_tile_frame_gen(world, i + 2, min_j, rng);
                    crate::edit::square_tile_frame_gen(world, i - 1, min_j, rng);
                }
            }
            // `:75281-75312`: the life fruit 236 — hardmode + any mech down
            // + Next(40) (Next(30) expert), the ±60 (±50 expert) scan (step
            // 2), the Next(3) style. A taken arm BREAKS — no rose below.
            // `:75282`: `NPC.downedMechBossAny` — the stored any-mech byte,
            // NOT the OR of the three per-boss flags.
            let any_mech = world.downed_mech_boss_any();
            // `:75281`: `Main.expertMode ? 30 : 40`; `Main.expertMode` is
            // `Difficulty >= Expert` (`Main.cs:2899`, `:2901-2926`) —
            // the Journey slider override when set, else game mode 1/2,
            // plus the For-the-worthy bump.
            let expert = expert_mode(world);
            let fruit_odds = if expert { 30 } else { 40 };
            if world.hard_mode && any_mech && rng.next_max(fruit_odds) == 0 {
                let mut flag5 = true;
                let num7 = if expert { 50 } else { 60 };
                'scan: for num8 in (i - num7..i + num7).step_by(2) {
                    for num9 in (j - num7..j + num7).step_by(2) {
                        if num8 > 1
                            && num8 < world.width as i32 - 2
                            && num9 > 1
                            && num9 < world.height as i32 - 2
                            && world
                                .tile(num8, num9)
                                .is_some_and(|t| t.active() && t.kind == 236)
                        {
                            flag5 = false;
                            break 'scan;
                        }
                    }
                }
                if flag5 {
                    super::jungle::place_jungle_plant(
                        world,
                        i,
                        min_j,
                        236,
                        rng.next_max(3),
                        0,
                        true,
                        rng,
                    );
                    // `:75304-75305`: the fruit's reframes (`CheckJunglePlant`
                    // re-validates the 2×2 patch; a break drops item 1291) on
                    // the caller's live `genRand` stream.
                    crate::edit::square_tile_frame_gen(world, i, min_j, rng);
                    crate::edit::square_tile_frame_gen(world, i + 1, min_j + 1, rng);
                }
                return;
            }
            // `:75313-75327`: the jungle rose 233 — the 3-wide Next(8)
            // style, the 2-wide Next(12)/styleY-1 fallback.
            super::jungle::place_jungle_plant(world, i, min_j, 233, rng.next_max(8), 0, true, rng);
            if !world.tile(i, min_j).is_some_and(|t| t.kind == 233) {
                super::jungle::place_jungle_plant(world, i, min_j, 233, rng.next_max(12), 1, true, rng);
            }
        }
        _ => {}
    }
}

/// `WorldGen.PlaceCatTail` (`WorldGen.cs:59221-59335`), on the caller's live
/// `genRand` stream: the cattail 519 rises from the water column above
/// `(x, j)` - up through the liquid, back down one, the wall/density/depth
/// gates, the ground-type frame row, and the write one above the ground.
/// Returns the placed cell (`(-1, -1)` on refusal). The body draws nothing
/// itself: the gen-time slope flatten is behind `isGeneratingOrLoadingWorld`,
/// and the closing `SquareTileFrame(x, num)` (`:59333`) runs the 3×3
/// `TileFrame` walk whose `CheckCatTail` (`:86480-86482`) draws
/// `genRand.Next(4)` (`:59444`/`:59448`) on that same stream (`genRand ==
/// Main.rand`), so the caller's live `rng` advances.
pub(super) fn place_cat_tail_with_rng(
    world: &mut World,
    x: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) -> (i32, i32) {
    let mut num = j;
    let result = (-1i32, -1i32);
    // `:59225-59228`: the 50-tile margin.
    if x < 50 || x > world.width as i32 - 50 || num < 50 || num > world.height as i32 - 50 {
        return result;
    }
    // `:59229-59232`: the start cell — free (or a 71 mushroom), water only.
    let start_ok = world.tile(x, num).is_some_and(|t| {
        (!t.active() || t.kind == 71)
            && t.liquid > 0
            && t.liquid_kind() == crate::tile::LiquidKind::Water
    });
    if !start_ok {
        return result;
    }
    // `:59233-59237`: up through the liquid, back down one.
    while num > 50 && world.tile(x, num).is_some_and(|t| t.liquid > 0) {
        num -= 1;
    }
    num += 1;
    // `:59238-59241`: the surface cell and the one above must be free, the
    // surface cell still water.
    if world.tile(x, num).is_some_and(|t| t.active())
        || world.tile(x, num - 1).is_some_and(|t| t.active())
        || !world.tile(x, num).is_some_and(|t| {
            t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Water
        })
    {
        return result;
    }
    // `:59242-59245`: the wall gate — none, or the mushroom/jungle family.
    let wall = world.tile(x, num).map(|t| t.wall).unwrap_or(0);
    if wall != 0
        && !matches!(wall, 80 | 81 | 69)
        && !(63..=68).contains(&wall)
    {
        return result;
    }
    // `:59246-59262`: the ±7 density scan — at most 3 columns holding a 519.
    let mut num3 = 0;
    for i in (x - 7)..=(x + 7) {
        for k in (num - 7)..=(num + 7) {
            // The 50-margin gate keeps x/num >= 50, but the ±7 box can
            // still read past the world edge on a small world — skip.
            if i < 0 || k < 0 || i >= world.width as i32 || k >= world.height as i32 {
                continue;
            }
            if world.tile(i, k).is_some_and(|t| t.active() && t.kind == 519) {
                num3 += 1;
                break;
            }
        }
    }
    if num3 > 3 {
        return result;
    }
    // `:59263-59270`: down to the ground — a non-71 active cell on the way
    // refuses.
    let mut l = num;
    while l < world.height as i32 - 50
        && !world.tile(x, l).is_some_and(|t| {
            t.active()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    {
        if world.tile(x, l).is_some_and(|t| t.active() && t.kind != 71) {
            return result;
        }
        l += 1;
    }
    // `:59271-59279`: the depth window — 2..=catTailDistance-1 (8-1).
    if l - num > super::decorations::CAT_TAIL_DISTANCE - 1 || l - num < 2 {
        return result;
    }
    // `:59280-59284`: the ground must be nactive.
    let Some(ground) = world.tile(x, l) else {
        return result;
    };
    if !(ground.active() && !ground.inactive()) {
        return result;
    }
    // `:59285-59316`: the ground-type frame row.
    let num4: i16 = match ground.kind {
        2 | 477 => 0,
        53 => {
            // `:59292-59297`: sand only inside the beach margins.
            if x < super::BEACH_DISTANCE || x > world.width as i32 - super::BEACH_DISTANCE {
                return result;
            }
            18
        }
        199 | 234 | 662 => 54,
        23 | 112 | 661 => 72,
        70 => 90,
        _ => -1,
    };
    if num4 < 0 {
        return result;
    }
    // `:59317-59324`: the gen-time slope flatten draws Next(3) — at runtime
    // `isGeneratingOrLoadingWorld` is false, so a sloped/half-brick ground
    // simply refuses (no draw).
    if ground.top_slope() || ground.half_brick() {
        return result;
    }
    // `:59325-59334`: the write one above the ground.
    num = l - 1;
    let idx = world.index(x, num);
    world.tiles[idx].flags |= FLAG_ACTIVE;
    world.tiles[idx].kind = 519;
    world.tiles[idx].frame_x = 0;
    world.tiles[idx].frame_y = num4;
    // halfBrick(false) + slope(0) — the slope rides `meta` (tile.rs).
    world.tiles[idx].flags &= !crate::tile::FLAG_HALF_BRICK;
    world.tiles[idx].set_slope(0);
    // `CopyPaintAndCoating(Main.tile[x, num + 1])` — paint + coatings only; the
    // slope stays the zero just written (the old meta copy re-introduced the
    // ground's slope).
    let (di, si) = (world.index(x, num), world.index(x, num + 1));
    super::copy_paint_and_coating(world, di, si);
    if world.frame_important.len() <= 519 {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[519] = true;
    // WorldGen.cs:59333: `SquareTileFrame(x, num)` — `TileFrameImportant`
    // case 519 → `CheckCatTail` (WorldGen.cs:86480-86482 → :59337) re-derives
    // the stalk's column and kills it when the water/ground run fails
    // re-validation; its Next(4) rolls draw the SAME live genRand stream.
    super::square_tile_frame_growth(world, x, num, rng, &mut sink);
    (x, num)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::Tile;

    fn world() -> World {
        let mut w = World::new("t".into(), 4200, 400);
        w.world_surface = 100.0;
        w.rock_layer = 160.0;
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
    }

    /// W4-g42 D4: the underground case-60 tail — the `Next(25)` gate draws
    /// only when the plant roll did NOT fire (`flag` false), then the
    /// pre-hardmode walk falls to the jungle rose: `Next(8)` (3-wide),
    /// `Next(12)` (2-wide fallback). Stream-pinned with the rose refused
    /// (no jungle-grass ground under the box → both placements refuse
    /// without drawing).
    #[test]
    fn w4_g42_d4_underground_jungle_tail_draw_order_pre_hardmode() {
        let mut w = world();
        put(&mut w, 100, 200, 60);
        // flag=false, dry cell above, Next(25) must hit 0 for the walk to
        // continue — sweep seeds until it does, then pin the rose draws.
        let mut pinned = false;
        for seed in 1i32..400 {
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            underground_grass_tail(&mut w, 100, 200, 199, 60, false, &mut rng);
            let gate = witness.next_max(25);
            if gate != 0 {
                assert_eq!(rng, witness, "seed {seed}: the gate miss draws once");
                continue;
            }
            // Pre-hardmode: no Next(60)/Next(40) — straight to the rose.
            let _style3 = witness.next_max(8);
            let _style2 = witness.next_max(12);
            assert_eq!(rng, witness, "seed {seed}: Next(25), Next(8), Next(12)");
            pinned = true;
            break;
        }
        assert!(pinned, "some stream hits the Next(25) gate");
        // The flag=true control: the plant roll fired — NO Next(25) draw.
        let mut rng2 = UnifiedRandom::new(5);
        let witness2 = UnifiedRandom::new(5);
        underground_grass_tail(&mut w, 100, 200, 199, 60, true, &mut rng2);
        assert_eq!(rng2, witness2, "the fired plant roll skips the tail entirely");
    }

    /// W4-g42 D4: the underground case-70 tail lives inline in
    /// `grass.rs::update_world_grass_growth` — this module's tail is entered
    /// only with kind 60, so no case-70 copy is kept here.
    #[test]
    fn w4_g42_d4_place_cat_tail_rises_from_the_water_column() {
        let mut w = world();
        // The ground at y=210 (mushroom grass), water y=205..=209 (5 deep).
        put(&mut w, 100, 210, 70);
        for y in 205..=209 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 255;
        }
        let mut rng = UnifiedRandom::new(7);
        let (px, py) = place_cat_tail_with_rng(&mut w, 100, 209, &mut rng, None);
        assert_eq!((px, py), (100, 209), "the stalk base sits one above the ground");
        let t = *w.tile(100, 209).unwrap();
        assert_eq!(t.kind, 519);
        assert_eq!((t.frame_x, t.frame_y), (0, 90), "the mushroom ground's frame row");
        // The shallow control: 1-deep water refuses (l - num < 2).
        let mut w2 = world();
        put(&mut w2, 100, 210, 70);
        let i = w2.index(100, 209);
        w2.tiles[i].liquid = 255;
        let mut rng2 = UnifiedRandom::new(7);
        assert_eq!(
            place_cat_tail_with_rng(&mut w2, 100, 209, &mut rng2, None),
            (-1, -1),
            "the shallow column refuses"
        );
        // The dry control: no liquid, no cattail.
        let mut w3 = world();
        put(&mut w3, 100, 210, 70);
        let mut rng3 = UnifiedRandom::new(7);
        assert_eq!(
            place_cat_tail_with_rng(&mut w3, 100, 209, &mut rng3, None),
            (-1, -1),
            "the dry cell refuses"
        );
    }

    /// F056 / a15-105 (`WorldGen.cs:59333` + `:86480-86482` + `:59444`): the
    /// closing `SquareTileFrame(x, num)` runs `CheckCatTail`'s shallow-water
    /// `genRand.Next(4)` on the caller's LIVE stream — not a fresh
    /// seed-derived `UnifiedRandom` (`genRand == Main.rand`).
    #[test]
    fn w4_g42_d4_place_cat_tail_draws_check_cat_tail_on_the_live_rng() {
        let mut w = world();
        put(&mut w, 100, 210, 70);
        for y in 205..=209 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 255;
        }
        // The stalk's bottom cell holds the shallow-water value (< 127) so
        // CheckCatTail's first Next(4) condition fires (`:59444`).
        w.tile_mut(100, 209).unwrap().liquid = 100;
        // Pick a seed whose Next(4) is non-zero so the roll does not set the
        // kill flag (the walk then spends exactly that one draw).
        let mut seed = 1i32;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(4) != 0 {
                break;
            }
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        let _ = witness.next_max(4);
        let (px, py) = place_cat_tail_with_rng(&mut w, 100, 209, &mut rng, None);
        assert_eq!((px, py), (100, 209), "the stalk base sits one above the ground");
        assert_eq!(
            rng, witness,
            "CheckCatTail's Next(4) drew the caller's live stream"
        );
    }

    /// W4-c31 DUP-RECONCILE (research/300, the g42 12j phase-9 sanctioned
    /// one-witness port): the liquid veto — a water cell at `min_j` blocks
    /// the whole case-60 tail (`:74418`'s `|| tile[i, minJ].liquid != 0`).
    /// Driven on the tail fn directly (flag=false) so the plant-above roll
    /// cannot place a 61 that would wipe the liquid. The Next(25) gate may
    /// pass, but no 236/238/233 lands and no post-gate draw is spent.
    #[test]
    fn w4_c31_the_liquid_veto_blocks_the_tail() {
        let mut w = world();
        put(&mut w, 100, 200, 60);
        w.hard_mode = true;
        w.downed_mech_boss1 = true;
        w.downed_mech_boss2 = true;
        w.downed_mech_boss3 = true;
        let i = w.index(100, 199);
        w.tiles[i].liquid = 200; // water at the placement row
        let mut rng = UnifiedRandom::new(5);
        // Witness: `:74418`/`WorldGen.cs:75250` evaluates `flag`, then
        // `genRand.Next(25)`, then the liquid test — so a wet `min_j` still
        // spends one `Next(25)` draw per driven call (the short-circuit stops
        // after the liquid check, never before the Next(25)).
        let mut witness = UnifiedRandom::new(5);
        for _ in 0..500 {
            underground_grass_tail(&mut w, 100, 200, 199, 60, false, &mut rng);
            let _ = witness.next_max(25);
        }
        assert_eq!(
            rng, witness,
            "the liquid veto still spends the Next(25) draw (WorldGen.cs:75250)"
        );
        assert!(
            !w.tile(100, 199).is_some_and(|t| t.active() && matches!(t.kind, 236 | 238 | 233)),
            "the liquid veto blocks the placement"
        );
    }

    /// W4-g42 D4: the life-fruit arm's hardmode gate — with hardmode + any
    /// mech down the `Next(40)` draws (after the Next(25) gate and the
    /// Next(60) bulb miss when all three mechs are down); a taken arm
    /// BREAKS before the rose. The ±60 scan refuses when a 236 sits inside.
    #[test]
    fn w4_g42_d4_underground_life_fruit_gate_and_break() {
        let mut w = world();
        put(&mut w, 100, 200, 60);
        w.hard_mode = true;
        // `NPC.downedMechBossAny` (`WorldGen.cs:75282`) is the stored byte,
        // not the OR of the per-boss flags.
        w.downed_mech_boss_any = true;
        // A life fruit already inside the ±60 box → the scan refuses the
        // placement, but the Next(40) + Next(3)-less walk still BREAKS (no
        // rose draws).
        put(&mut w, 120, 210, 236);
        let mut pinned = false;
        for seed in 1i32..800 {
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            underground_grass_tail(&mut w, 100, 200, 199, 60, false, &mut rng);
            let gate = witness.next_max(25);
            if gate != 0 {
                assert_eq!(rng, witness);
                continue;
            }
            let fruit = witness.next_max(40);
            if fruit == 0 {
                // The scan found the 236 → no placement, no Next(3), and
                // the arm breaks — no rose Next(8)/Next(12).
                assert_eq!(rng, witness, "seed {seed}: the taken arm breaks before the rose");
                assert!(!w.tile(100, 199).is_some_and(|t| t.active()));
                pinned = true;
                break;
            }
            // The fruit roll missed → the rose draws follow.
            let _s3 = witness.next_max(8);
            let _s2 = witness.next_max(12);
            assert_eq!(rng, witness, "seed {seed}: the miss falls to the rose");
        }
        assert!(pinned, "some stream hits both gates");
    }

    /// c3061 (`15/a15-106`): the life-fruit arm's any-mech gate reads the
    /// stored `NPC.downedMechBossAny` byte (`WorldGen.cs:75282`), not the OR
    /// of `downedMechBoss1/2/3` (the separate C# statics, `:6431-6433`).
    /// With all three per-boss flags set but the stored byte false, the
    /// `Next(40)` odds draw is skipped and the walk falls straight to the
    /// rose's `Next(8)`/`Next(12)`.
    #[test]
    fn c3061_life_fruit_reads_the_stored_any_mech_byte_not_the_three_flags() {
        let mut w = world();
        put(&mut w, 100, 200, 60);
        w.hard_mode = true;
        w.downed_mech_boss1 = true;
        w.downed_mech_boss2 = true;
        w.downed_mech_boss3 = true;
        // `downed_mech_boss_any` stays false — the stored byte.
        let mut pinned = false;
        for seed in 1i32..2000 {
            // Probe first so the run cannot take the bulb arm (Next(60) == 0):
            // Next(25) == 0 lets the tail continue, Next(60) != 0 misses the
            // bulb.
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(25) != 0 || probe.next_max(60) == 0 {
                continue;
            }
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            underground_grass_tail(&mut w, 100, 200, 199, 60, false, &mut rng);
            assert_eq!(witness.next_max(25), 0);
            assert_ne!(witness.next_max(60), 0, "the bulb gate missed");
            // NO Next(40): the fruit arm reads the stored Any byte (false).
            let _style3 = witness.next_max(8);
            let _style2 = witness.next_max(12);
            assert_eq!(
                rng, witness,
                "seed {seed}: no fruit odds draw when the stored Any byte is false"
            );
            assert!(
                !w.tile(100, 199).is_some_and(|t| t.active()),
                "no life fruit / rose placed on the bare fixture"
            );
            pinned = true;
            break;
        }
        assert!(pinned, "some seed passes Next(25) and misses Next(60)");
    }

    /// Audit c28314: the life-fruit expert gate reads `Main.expertMode`
    /// (`Main.cs:2899`, `:2901-2926`) — a Journey world's difficulty-slider
    /// override (`World::difficulty_override`) wins over `game_mode == 3`.
    #[test]
    fn c28314_life_fruit_expert_reads_the_journey_difficulty_override() {
        let mut w = world();
        put(&mut w, 100, 200, 60);
        w.hard_mode = true;
        w.downed_mech_boss_any = true;
        w.game_mode = 3;
        assert!(!expert_mode(&w), "Journey default slider is Classic");
        w.difficulty_override = Some(2.0);
        assert!(expert_mode(&w), "Journey slider >= Expert is expert");
        w.difficulty_override = Some(1.5);
        assert!(!expert_mode(&w), "Journey slider below Expert is not expert");
        w.difficulty_override = None;
        w.game_mode = 1;
        assert!(expert_mode(&w), "Expert mode is expert");
        // Drive the tail: with Next(25) and the expert Next(30) both 0 the
        // fruit arm is taken; an existing 236 inside the ±50 box refuses
        // placement and the arm breaks (no rose Next(8)/Next(12)).
        w.game_mode = 3;
        w.difficulty_override = Some(2.0);
        put(&mut w, 120, 210, 236);
        let mut pinned = false;
        for seed in 1i32..4000 {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_max(25) != 0 || probe.next_max(30) != 0 {
                continue;
            }
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            underground_grass_tail(&mut w, 100, 200, 199, 60, false, &mut rng);
            assert_eq!(witness.next_max(25), 0);
            assert_eq!(witness.next_max(30), 0, "the expert Next(30) odds draw");
            assert_eq!(rng, witness, "seed {seed}: expert arm breaks before the rose");
            pinned = true;
            break;
        }
        assert!(pinned, "some seed hits the Next(25)+Next(30) gates");
    }
}
