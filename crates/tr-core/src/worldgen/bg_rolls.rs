//! The surface background STYLE rolls — `WorldGen.RandomizeBackgrounds`
//! (`WorldGen.cs:7895-7958`) and `RandomizeTreeStyle` (`:8064-8137`), ported
//! verbatim. **WIRED** into `step_world_tail` by the W4-g71 wiring phase (this
//! branch) on isolated `pass_rng` slots.
//!
//! **KEEP-ONE (research/92 §2.1-FINAL):** `RandomizeCaveBackgrounds`
//! (`:8139-8196`) lives in `worldgen/cave_bg.rs` — g72's canonical driver,
//! adopted verbatim (tip `4a75715e`). The former duplicate here is DROPPED:
//! draw-order-equivalent, but it zeroed the un-rolled style slots instead of
//! carrying the previous `Main.caveBackStyle` values (the C# arm-A/B keep
//! them, `WorldGen.cs:8142-8192`), returned `[i32; 3]` instead of the C#
//! `new int[4]` shape, and g72's landed draw/persist/net trio consumes ITS
//! outcome type. `boot_reroll_backgrounds` below calls THAT driver.
//!
//! Stream contract: every function draws ONLY from its `rng` argument through
//! the [`RollRng`] seam, so the same rolls serve both stream shapes —
//! * the worldgen tail draws on the per-pass `pass_rng("Randomize…")` slots
//!   (the port's documented per-pass-stream deviation, `pipeline.rs`), and
//! * the [`boot_reroll_backgrounds`] helper (the `Main.cs:6879-6888` boot
//!   sequence) draws on the bare-`Main.rand` stand-in
//!   ([`crate::unified_random::UnifiedRandom`]) — helper only, no production
//!   caller yet (`App::new` does not replay the boot roll at all, A9-5).
//!
//! No global state, no side effects: the `World` writes the vanilla does
//! (`setBG`, `Main.treeX`/…) are the caller's job, kept out so the rolls stay
//! witnessable in isolation. The rolls write only style/divider fields —
//! never tiles — so wiring them moves no `world_hash` tile pin (the tail is
//! the last `streams.rng` consumer and these rolls ride isolated `pass_rng`
//! slots); the cave block's shared-stream draw moves the moon/hell VALUES
//! only (stale-by-design, the `a == b` determinism witnesses stay green).

use super::noise::Rng;

/// The draw seam the rolls run on — one `Next(min, max)` per call. Implemented
/// for the worldgen Knuth pass stream [`Rng`] (`PassRng`, the tail's
/// `pass_rng` slots) and for [`crate::unified_random::UnifiedRandom`] (the boot
/// re-roll's bare-`Main.rand` stand-in). Both are the same C# `Next(min, max)`
/// shape: the port's `range` maps to `next_range`, so the rolls are the same
/// algorithm on either caller.
pub trait RollRng {
    /// `Random.Next(minValue, maxValue)` — the only draw the rolls use.
    fn roll_range(&mut self, lo: i32, hi: i32) -> i32;
}

impl RollRng for Rng {
    fn roll_range(&mut self, lo: i32, hi: i32) -> i32 {
        self.range(lo, hi)
    }
}

impl RollRng for crate::unified_random::UnifiedRandom {
    fn roll_range(&mut self, lo: i32, hi: i32) -> i32 {
        self.next_range(lo, hi)
    }
}

impl RollRng for &mut dyn crate::loot::DropRng {
    fn roll_range(&mut self, lo: i32, hi: i32) -> i32 {
        (**self).next_range(lo, hi)
    }
}

/// `WorldGen.RollRandomForestBGStyle` (`WorldGen.cs:7981-8006`), verbatim: the
/// `Next(14)` base, the 1/2 re-roll, the 0 re-roll, then the 3→31 / 5→51 /
/// 7→71..73 variant promotions. The draw ORDER is load-bearing (each guard
/// consumes its `Next` before the next guard reads).
pub fn roll_random_forest_bg_style(rng: &mut impl RollRng) -> i32 {
    let max_value = 14;
    let mut num = rng.roll_range(0, max_value);
    if (num == 1 || num == 2) && rng.roll_range(0, 2) == 0 {
        num = rng.roll_range(0, max_value);
    }
    if num == 0 {
        num = rng.roll_range(0, max_value);
    }
    if num == 3 && rng.roll_range(0, 3) == 0 {
        num = 31;
    }
    if num == 5 && rng.roll_range(0, 2) == 0 {
        num = 51;
    }
    if num == 7 && rng.roll_range(0, 4) == 0 {
        num = rng.roll_range(71, 74);
    }
    num
}

/// `WorldGen.RandomizeBackgrounds_Corruption` (`WorldGen.cs:7960-7968`):
/// `Next(6)`, and a 5 promotes to 51/52 on a `Next(2)` coin.
pub fn randomize_backgrounds_corruption(rng: &mut impl RollRng) -> i32 {
    let mut num = rng.roll_range(0, 6);
    if num == 5 {
        num = if rng.roll_range(0, 2) == 0 { 51 } else { 52 };
    }
    num
}

/// `WorldGen.RandomizeBackgrounds_Desert` (`WorldGen.cs:7970-7978`):
/// `Next(6)`, and a 5 promotes to `51 + Next(5)/2` (51/51/52/52/53).
pub fn randomize_backgrounds_desert(rng: &mut impl RollRng) -> i32 {
    let mut num = rng.roll_range(0, 6);
    if num == 5 {
        num = 51 + rng.roll_range(0, 5) / 2;
    }
    num
}

/// The snow style roll — the inline block of `RandomizeBackgrounds`
/// (`WorldGen.cs:7917-7950`, mirrored in `RandomizeBackgroundBasedOnPlayer`
/// `:7802-7843`): `Next(9)`, then the 2→21/22, 3→31/32, 4→41/42 promotions,
/// each gated on a `Next(2)` coin and resolved by a second `Next(2)`.
pub fn roll_snow_bg_style(rng: &mut impl RollRng) -> i32 {
    let mut snow = rng.roll_range(0, 9);
    if snow == 2 && rng.roll_range(0, 2) == 0 {
        snow = if rng.roll_range(0, 2) == 0 { 21 } else { 22 };
    }
    if snow == 3 && rng.roll_range(0, 2) == 0 {
        snow = if rng.roll_range(0, 2) == 0 { 31 } else { 32 };
    }
    if snow == 4 && rng.roll_range(0, 2) == 0 {
        snow = if rng.roll_range(0, 2) == 0 { 41 } else { 42 };
    }
    snow
}

/// The `RandomizeBackgrounds` outcome — the thirteen style values the vanilla
/// writes via `setBG(0..12)` (`WorldGen.cs:7911-7957`). The four forest styles
/// are pairwise distinct (the `while` re-rolls, `:7897-7910`); the rest are
/// single draws. `underworld` (slot 9) is included for completeness — g72 owns
/// its draw side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackgroundStyles {
    /// `treeBG1..4` — `setBG(0/10/11/12)`, pairwise distinct.
    pub forest: [i32; 4],
    pub corrupt: i32,
    pub jungle: i32,
    pub snow: i32,
    pub hallow: i32,
    pub crimson: i32,
    pub desert: i32,
    pub ocean: i32,
    pub mushroom: i32,
    pub underworld: i32,
}

/// `WorldGen.RandomizeBackgrounds` (`WorldGen.cs:7895-7958`), verbatim draw
/// order: the four distinct forest rolls, then corrupt / jungle / snow /
/// hallow / crimson / desert / ocean / mushroom / underworld. The `setBG`
/// writes the C# interleaves are pure table expansions (no RNG), so the port
/// returns the styles and leaves the writes to the caller.
pub fn randomize_backgrounds(rng: &mut impl RollRng) -> BackgroundStyles {
    let tree_bg1 = roll_random_forest_bg_style(rng);
    let mut tree_bg2 = roll_random_forest_bg_style(rng);
    while tree_bg2 == tree_bg1 {
        tree_bg2 = roll_random_forest_bg_style(rng);
    }
    let mut tree_bg3 = roll_random_forest_bg_style(rng);
    while tree_bg3 == tree_bg1 || tree_bg3 == tree_bg2 {
        tree_bg3 = roll_random_forest_bg_style(rng);
    }
    let mut tree_bg4 = roll_random_forest_bg_style(rng);
    while tree_bg4 == tree_bg1 || tree_bg4 == tree_bg2 || tree_bg4 == tree_bg3 {
        tree_bg4 = roll_random_forest_bg_style(rng);
    }
    BackgroundStyles {
        forest: [tree_bg1, tree_bg2, tree_bg3, tree_bg4],
        corrupt: randomize_backgrounds_corruption(rng),
        jungle: rng.roll_range(0, 7),
        snow: roll_snow_bg_style(rng),
        hallow: rng.roll_range(0, 6),
        crimson: rng.roll_range(0, 7),
        desert: randomize_backgrounds_desert(rng),
        ocean: rng.roll_range(0, 8),
        mushroom: rng.roll_range(0, 5),
        underworld: rng.roll_range(0, 3),
    }
}

/// `WorldGen.RandomizeTreeStyle` (`WorldGen.cs:8064-8137`): the `Main.treeX`
/// dividers + `Main.treeStyle` tree-top variations. Returns `(treeX[0..3],
/// treeStyle[0..4])`; the small (4200) and medium (6400) arms leave the unused
/// slots at 0 (the C# never writes them). The 0→4 promotion (`Next(3) != 0`)
/// runs per active style AFTER the distinctness re-rolls.
pub fn randomize_tree_style(rng: &mut impl RollRng, max_tiles_x: i32) -> ([i32; 3], [i32; 4]) {
    let mut tree_x = [0i32; 3];
    let mut tree_style = [0i32; 4];
    let w = max_tiles_x as f64;
    if max_tiles_x == 4200 {
        tree_x[0] = rng.roll_range((w * 0.5 - w * 0.25) as i32, (w * 0.5 + w * 0.25) as i32);
        tree_style[0] = rng.roll_range(0, 6);
        tree_style[1] = rng.roll_range(0, 6);
        while tree_style[1] == tree_style[0] {
            tree_style[1] = rng.roll_range(0, 6);
        }
        tree_x[1] = max_tiles_x;
        tree_x[2] = max_tiles_x;
        for i in 0..2 {
            if tree_style[i] == 0 && rng.roll_range(0, 3) != 0 {
                tree_style[i] = 4;
            }
        }
        return (tree_x, tree_style);
    }
    if max_tiles_x == 6400 {
        tree_x[0] = rng.roll_range((w * 0.334 - w * 0.2) as i32, (w * 0.334 + w * 0.2) as i32);
        tree_x[1] = rng.roll_range((w * 0.667 - w * 0.2) as i32, (w * 0.667 + w * 0.2) as i32);
        tree_style[0] = rng.roll_range(0, 6);
        tree_style[1] = rng.roll_range(0, 6);
        tree_style[2] = rng.roll_range(0, 6);
        while tree_style[1] == tree_style[0] {
            tree_style[1] = rng.roll_range(0, 6);
        }
        while tree_style[2] == tree_style[0] || tree_style[2] == tree_style[1] {
            tree_style[2] = rng.roll_range(0, 6);
        }
        tree_x[2] = max_tiles_x;
        for j in 0..3 {
            if tree_style[j] == 0 && rng.roll_range(0, 3) != 0 {
                tree_style[j] = 4;
            }
        }
        return (tree_x, tree_style);
    }
    tree_x[0] = rng.roll_range((w * 0.25 - w * 0.15) as i32, (w * 0.25 + w * 0.15) as i32);
    tree_x[1] = rng.roll_range((w * 0.5 - w * 0.15) as i32, (w * 0.5 + w * 0.15) as i32);
    tree_x[2] = rng.roll_range((w * 0.75 - w * 0.15) as i32, (w * 0.75 + w * 0.15) as i32);
    for i in 0..4 {
        tree_style[i] = rng.roll_range(0, 6);
    }
    while tree_style[1] == tree_style[0] {
        tree_style[1] = rng.roll_range(0, 6);
    }
    while tree_style[2] == tree_style[0] || tree_style[2] == tree_style[1] {
        tree_style[2] = rng.roll_range(0, 6);
    }
    while tree_style[3] == tree_style[0]
        || tree_style[3] == tree_style[1]
        || tree_style[3] == tree_style[2]
    {
        tree_style[3] = rng.roll_range(0, 6);
    }
    for k in 0..4 {
        if tree_style[k] == 0 && rng.roll_range(0, 3) != 0 {
            tree_style[k] = 4;
        }
    }
    (tree_x, tree_style)
}

// The `RandomizeCaveBackgrounds` driver + its `CaveBackgrounds` outcome live
// in `worldgen/cave_bg.rs` (g72's canonical copy — the keep-one adjudication,
// research/92 §2.1-FINAL). The former duplicate here is DROPPED.

/// `WorldGen.IsBackgroundConsideredTheSame` (`WorldGen.cs:8008-8042`): the
/// forest re-roll equivalence — 3≡31, 5≡51, 7≡71/72/73, else exact. Used by
/// `RandomizeBackgroundBasedOnPlayer` (`:7858-7885`); ported for completeness
/// (the worldgen `RandomizeBackgrounds` uses exact `==` instead, `:7898-7907`).
pub fn is_background_considered_the_same(old_bg: i32, new_bg: i32) -> bool {
    match old_bg {
        3 | 31 => new_bg == 3 || new_bg == 31,
        5 | 51 => new_bg == 5 || new_bg == 51,
        7 | 71 | 72 | 73 => new_bg == 7 || (71..=73).contains(&new_bg),
        _ => old_bg == new_bg,
    }
}

/// `WorldGen.RandomizeBackgroundBasedOnPlayer` (`WorldGen.cs:7740-7893`):
/// the WorldGlobe (projectile 869) roll. The player's zone arm runs in C#'s
/// `if/else` order (each arm re-rolls until the style actually changes) and
/// writes through `setBG` (`World::set_surface_bg_style`), which also
/// re-expands the forest `SetForestBGSet` hill/tree tables. The trailing
/// `BackgroundsCache.UpdateCache()` (`:7892`) and the server
/// `NetMessage.SendData(7)` (`Projectile.cs:75145`) are the caller's.
pub fn randomize_background_based_on_player(
    world: &mut crate::world::World,
    rng: &mut impl RollRng,
    zones: &crate::scene::Zones,
    center_x: f32,
) {
    if zones.glowshroom {
        let old = world.mushroom_bg_style as i32;
        while old == world.mushroom_bg_style as i32 {
            world.set_surface_bg_style(8, rng.roll_range(0, 5));
        }
    } else if zones.underworld_height {
        let old = world.underworld_bg_style as i32;
        while old == world.underworld_bg_style as i32 {
            world.set_surface_bg_style(9, rng.roll_range(0, 3));
        }
    } else if zones.desert {
        let old = world.desert_bg_style as i32;
        let mut style = randomize_backgrounds_desert(rng);
        while old == style {
            style = randomize_backgrounds_desert(rng);
        }
        world.set_surface_bg_style(6, style);
    } else if zones.hallow {
        let old = world.hallow_bg_style as i32;
        while old == world.hallow_bg_style as i32 {
            world.set_surface_bg_style(4, rng.roll_range(0, 6));
        }
    } else if zones.corrupt {
        let old = world.corrupt_bg_style as i32;
        let mut style = randomize_backgrounds_corruption(rng);
        while old == style {
            style = randomize_backgrounds_corruption(rng);
        }
        world.set_surface_bg_style(1, style);
    } else if zones.crimson {
        let old = world.crimson_bg_style as i32;
        while old == world.crimson_bg_style as i32 {
            world.set_surface_bg_style(5, rng.roll_range(0, 7));
        }
    } else if zones.jungle {
        let old = world.jungle_bg_style as i32;
        while old == world.jungle_bg_style as i32 {
            world.set_surface_bg_style(2, rng.roll_range(0, 7));
        }
    } else if zones.snow {
        let old = world.snow_bg_style as i32;
        loop {
            let style = roll_snow_bg_style(rng);
            world.set_surface_bg_style(3, style);
            if style != old {
                break;
            }
        }
    } else if zones.beach {
        let old = world.ocean_bg_style as i32;
        while old == world.ocean_bg_style as i32 {
            world.set_surface_bg_style(7, rng.roll_range(0, 8));
        }
    } else {
        let num2 = (center_x / 16.0) as i32;
        let (slot, index) = if num2 < world.tree_x[0] {
            (0, 0)
        } else if num2 < world.tree_x[1] {
            (10, 1)
        } else if num2 < world.tree_x[2] {
            (11, 2)
        } else {
            (12, 3)
        };
        let old = world.forest_bg_styles[index] as i32;
        let mut style = old;
        while is_background_considered_the_same(old, style) {
            style = roll_random_forest_bg_style(rng);
        }
        world.set_surface_bg_style(slot, style);
    }
}

/// `WorldGen.RandomizeMoonState` (`WorldGen.cs:7730-7738`): the MoonGlobe
/// (projectile 996) roll — `Next(9)` re-rolled while `guaranteeNewStyle` and
/// the style did not change.
pub fn randomize_moon_state(
    world: &mut crate::world::World,
    rng: &mut impl RollRng,
    guarantee_new_style: bool,
) {
    let old = world.moon_type;
    loop {
        world.moon_type = rng.roll_range(0, 9) as u8;
        if !guarantee_new_style || old != world.moon_type {
            break;
        }
    }
}

/// `WorldGen.TreeTops.RandomizeTreeStyleBasedOnWorldPosition`
/// (`GameContent/TreeTopsInfo.cs:91-143`): the TreeGlobe (projectile 868)
/// roll. Resolves the area id from the tile one row below the globe and
/// re-rolls `_variations[area]` until it changes. `DoTreeFX` is an empty
/// stub; the `netMode == 2` `SendData(7)` is the caller's.
pub fn randomize_tree_style_based_on_world_position(
    world: &mut crate::world::World,
    rng: &mut impl RollRng,
    world_x: f32,
    world_y: f32,
) {
    let px = (world_x / 16.0) as i32;
    let py = (world_y / 16.0) as i32 + 1;
    // `Framing.GetTileSafely` returns an inactive tile out of bounds.
    let Some(tile) = world.tile(px, py) else {
        return;
    };
    if !tile.active() {
        return;
    }
    let kind = tile.kind;
    let mut num: i32 = -1;
    if kind == 70 {
        num = 11;
    } else if kind == 53
        && crate::scene::ocean_depths(
            world.world_surface,
            world.rock_layer,
            px,
            world.width,
            py,
        )
    {
        num = 10;
    } else if kind == 23 {
        num = 4;
    } else if kind == 199 {
        num = 8;
    } else if kind == 109 || kind == 492 {
        num = 7;
    } else if kind == 53 {
        num = 9;
    } else if kind == 147 {
        num = 6;
    } else if kind == 60 {
        num = 5;
    } else if kind == 633 {
        num = 12;
    } else if kind == 2 || kind == 477 {
        num = if px >= world.tree_x[0] {
            if px < world.tree_x[1] {
                1
            } else if px >= world.tree_x[2] {
                3
            } else {
                2
            }
        } else {
            0
        };
    }
    if num >= 0 && num <= 12 {
        randomize_tree_style_area(world, rng, num as usize);
    }
}

/// `TreeTopsInfo.RandomizeTreeStyle` (`TreeTopsInfo.cs:145-206`): the per-area
/// re-roll table, drawing until the variation differs from the old one.
fn randomize_tree_style_area(
    world: &mut crate::world::World,
    rng: &mut impl RollRng,
    area_id: usize,
) {
    const SNOW_STYLES: [i32; 14] = [0, 1, 2, 21, 22, 3, 31, 32, 4, 41, 42, 5, 6, 7];
    let old = world.tree_tops[area_id];
    let mut cur = old;
    while cur == old {
        cur = match area_id {
            0..=3 | 5 | 8 | 10 | 12 => rng.roll_range(0, 6),
            4 | 7 | 9 => rng.roll_range(0, 5),
            6 => SNOW_STYLES[rng.roll_range(0, 14) as usize],
            11 => rng.roll_range(0, 4),
            _ => return,
        };
    }
    world.tree_tops[area_id] = cur;
}

/// The boot re-roll — `Main.Initialize`'s `WorldGen.RandomizeBackgrounds(Main.rand)`
/// + the two `treeBGSet1[0] == 173` retries + `RandomizeCaveBackgrounds()`
/// (`Main.cs:6879-6888`), applied to a `World` through the caller's stream.
///
/// **Wiring status:** this is the faithful full boot sequence of
/// `Main.cs:6879-6888`, but it has NO production caller. The port's `App::new`
/// (`tr-app/src/app/mod.rs:8984-9010`) does NOT replay the boot roll at all
/// (A9-5: the port has already loaded/generated the world before `App::new`,
/// so `step_world_tail` overwrites these surface statics anyway — only the
/// pre-load menu frame differs; an earlier cave-only call with synthetic
/// width 0 was a discarded dead store, c2331, and was removed). The witnesses
/// below exercise this fn directly; if the menu-world seam is ever wired, it
/// should call this fn on the bare-`Main.rand` stand-in
/// ([`crate::unified_random::UnifiedRandom`]) with the C# static boot width
/// 8401 (`Main.cs:1088-1094`).
///
/// Why the C# runs it at boot: `Main.Initialize` (`Main.cs:6730`) runs ONCE per
/// process, before any world load; `LoadWorldFlags` then overwrites every field
/// it writes with the file's persisted values (`WorldFile.cs:2050-2067`,
/// `:2211-2233`). So the boot roll drives the **menu** background only — a
/// loaded world keeps its saved styles. The cave leg calls the CANONICAL
/// `cave_bg::randomize_cave_backgrounds` driver (the keep-one, research/92
/// §2.1-FINAL) on the same stream — `UnifiedRandom` implements both seams
/// (`RollRng` here, `CaveRoll` there); the previous-style carry passes the
/// world's current array (the C# boot carries `Main.caveBackStyle`; a fresh
/// `World::new` starts at zeros; the boot roll would run at the C# static
/// width 8401 (`Main.cs:1088-1094`) if wired).
///
/// The 173 retry (`Main.cs:6880-6887`): `SetForestBGSet(6)` sets `treeSet[0]=173`
/// (`WorldGen.cs:7636-7642`), so a forest style 6 re-rolls the whole background set,
/// up to two extra times. The port reads the rolled `forest_bg_styles[0]` and
/// re-rolls while it is 6 (the `treeBGSet1[0] == 173` condition), matching the
/// C#'s two `if` guards (at most three total rolls).
pub fn boot_reroll_backgrounds(
    world: &mut crate::world::World,
    rng: &mut crate::unified_random::UnifiedRandom,
) {
    let width = world.width;
    let mut styles = randomize_backgrounds(rng);
    // The two 173 retries (`Main.cs:6880-6887`): style 6 → treeSet[0]=173.
    for _ in 0..2 {
        if styles.forest[0] != 6 {
            break;
        }
        styles = randomize_backgrounds(rng);
    }
    world.set_surface_bg_style(0, styles.forest[0]);
    world.set_surface_bg_style(10, styles.forest[1]);
    world.set_surface_bg_style(11, styles.forest[2]);
    world.set_surface_bg_style(12, styles.forest[3]);
    world.set_surface_bg_style(1, styles.corrupt);
    world.set_surface_bg_style(2, styles.jungle);
    world.set_surface_bg_style(3, styles.snow);
    world.set_surface_bg_style(4, styles.hallow);
    world.set_surface_bg_style(5, styles.crimson);
    world.set_surface_bg_style(6, styles.desert);
    world.set_surface_bg_style(7, styles.ocean);
    world.set_surface_bg_style(8, styles.mushroom);
    world.set_surface_bg_style(9, styles.underworld);
    // `RandomizeCaveBackgrounds()` (`Main.cs:6888`) — the cave arrays + the
    // ice/hell/jungle back styles, on the same stream, through the CANONICAL
    // `cave_bg` driver (keep-one). The previous-style carry passes the world's
    // current array — the C# keeps un-rolled entries at their previous value.
    let cave =
        super::cave_bg::randomize_cave_backgrounds(rng, width, world.cave_back_style);
    world.apply_cave_backgrounds(&cave);
}

#[cfg(test)]
mod tests {
    //! Witnesses for the background style rolls (W4-g71). Every expected value
    //! is derived from an independent Python reference of the C# Knuth
    //! `UnifiedRandom` (`UnifiedRandom.cs:23-60/67-88/120-141`, the same stream
    //! the decompiled class was transcribed from) fed through the verbatim C#
    //! roll logic — NOT from running this Rust. The stream seeds match
    //! `Streams::pass_rng` — the SAME slots the wired tail draws on (the vanilla
    //! per-pass `UnifiedRandom(seed)` re-seed).
    use super::*;
    

    /// The per-pass stream the wired tail draws on (`Streams::pass_rng`): the
    /// raw seed through the C# Knuth generator (`UnifiedRandom(0)` is valid).
    fn stream(seed: u64) -> Rng {
        Rng(seed)
    }

    #[test]
    fn w4_g71_randomize_backgrounds_seed42_matches_the_reference() {
        // pass_rng("RandomizeBackgrounds"), seed 42. Reference draw order:
        // four distinct forest rolls, corrupt, jungle, snow, hallow, crimson,
        // desert, ocean, mushroom, underworld.
        let s = randomize_backgrounds(&mut stream(42));
        assert_eq!(s.forest, [9, 71, 10, 73]);
        assert_eq!(s.corrupt, 1);
        assert_eq!(s.jungle, 1);
        assert_eq!(s.snow, 41);
        assert_eq!(s.hallow, 1);
        assert_eq!(s.crimson, 3);
        assert_eq!(s.desert, 0);
        assert_eq!(s.ocean, 6);
        assert_eq!(s.mushroom, 2);
        assert_eq!(s.underworld, 1);
        // The four forest styles are pairwise distinct (the while re-rolls).
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert_ne!(s.forest[i], s.forest[j], "forest {i} vs {j}");
            }
        }
    }

    #[test]
    fn w4_g71_randomize_backgrounds_is_deterministic() {
        let a = randomize_backgrounds(&mut stream(42));
        let b = randomize_backgrounds(&mut stream(42));
        assert_eq!(a, b);
        // A different seed rolls a different set (the stream is seed-keyed).
        let c = randomize_backgrounds(&mut stream(43));
        assert_ne!(a, c);
    }

    #[test]
    fn w4_g71_randomize_tree_style_seed42_large_matches_the_reference() {
        // pass_rng("RandomizeTreeStyle"), seed 42, width 8400 (the else arm).
        let (tree_x, tree_style) = randomize_tree_style(&mut stream(42), 8400);
        assert_eq!(tree_x, [2523, 3295, 5356]);
        assert_eq!(tree_style, [3, 1, 4, 2]);
        // The dividers sit inside their ±15% bands around the quartiles.
        let w = 8400.0;
        assert!((tree_x[0] as f64) >= w * 0.25 - w * 0.15 && (tree_x[0] as f64) < w * 0.25 + w * 0.15);
        assert!((tree_x[1] as f64) >= w * 0.5 - w * 0.15 && (tree_x[1] as f64) < w * 0.5 + w * 0.15);
        assert!((tree_x[2] as f64) >= w * 0.75 - w * 0.15 && (tree_x[2] as f64) < w * 0.75 + w * 0.15);
    }

    #[test]
    fn w4_g71_randomize_tree_style_small_arm_pins_two_dividers() {
        // width 4200: treeX[1]/[2] pin to maxTilesX, only two styles roll.
        let (tree_x, tree_style) = randomize_tree_style(&mut stream(42), 4200);
        assert_eq!(tree_x, [2453, 4200, 4200]);
        assert_eq!(tree_style[0], 0);
        assert_eq!(tree_style[1], 3);
        // The unused slots stay 0 (the C# never writes them).
        assert_eq!(tree_style[2], 0);
        assert_eq!(tree_style[3], 0);
    }

    #[test]
    fn w4_g71_randomize_cave_backgrounds_seed42_large_matches_the_reference() {
        // The canonical cave driver (cave_bg.rs, g72 keep-one) on the former
        // pass_rng("RandomizeCaveBackgrounds") stream, seed 42, width 8400
        // (else arm). Same draw order (bands → base styles → rejections →
        // ice/hell/jungle), so the reference values carry; the outcome is now
        // the [i32; 4] shape ([3] keeps its new int[4] zero, Main.cs:678).
        let c = super::super::cave_bg::randomize_cave_backgrounds(
            &mut stream(42),
            8400,
            [0; 4],
        );
        assert_eq!(c.cave_back_x, [2523, 3295, 5356, 0]);
        assert_eq!(c.cave_back_style, [4, 1, 2, 5]);
        assert_eq!(c.ice_back_style, 2);
        assert_eq!(c.hell_back_style, 0);
        assert_eq!(c.jungle_back_style, 1);
        // The four cave styles are pairwise distinct.
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert_ne!(c.cave_back_style[i], c.cave_back_style[j]);
            }
        }
    }

    #[test]
    fn w4_g71_randomize_cave_backgrounds_sub_vanilla_else_arm() {
        // width 512 (the test worlds) takes the same else arm as 8400 — the
        // dividers scale with width, the style draws are identical (same stream).
        let c = super::super::cave_bg::randomize_cave_backgrounds(
            &mut stream(42),
            512,
            [0; 4],
        );
        assert_eq!(c.cave_back_x, [153, 200, 326, 0]);
        assert_eq!(c.cave_back_style, [4, 1, 2, 5]);
        assert_eq!(c.ice_back_style, 2);
        assert_eq!(c.hell_back_style, 0);
        assert_eq!(c.jungle_back_style, 1);
    }

    #[test]
    fn w4_g71_randomize_cave_backgrounds_small_arm() {
        // width 4200: caveBackX[1]/[2] pin to maxTilesX, two styles roll. The
        // un-rolled slots KEEP the passed-in previous values (the C# arm never
        // writes them — the canonical driver's carry, g72 keep-one); the
        // previous [0; 4] here reproduces the old witness's zeros.
        let c = super::super::cave_bg::randomize_cave_backgrounds(
            &mut stream(42),
            4200,
            [0; 4],
        );
        assert_eq!(c.cave_back_x, [2453, 4200, 4200, 0]);
        assert_eq!(c.cave_back_style[0], 1);
        assert_eq!(c.cave_back_style[1], 4);
        assert_eq!(c.cave_back_style[2], 0);
        assert_eq!(c.cave_back_style[3], 0);
        assert_eq!(c.ice_back_style, 0);
        assert_eq!(c.hell_back_style, 0);
        assert_eq!(c.jungle_back_style, 1);
    }

    #[test]
    fn w4_g71_forest_roll_promotions_and_bounds() {
        // Every roll lands in the legal style set (the SetForestBGSet arms +
        // the 31/51/71/72/73 promotions). Sweep a batch of seeds.
        let legal = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 31, 51, 71, 72, 73];
        for seed in 0..64u64 {
            let mut r = stream(seed);
            for _ in 0..32 {
                let s = roll_random_forest_bg_style(&mut r);
                assert!(legal.contains(&s), "seed {seed} rolled illegal forest style {s}");
            }
        }
    }

    #[test]
    fn w4_g71_corruption_desert_snow_promotion_bounds() {
        for seed in 0..64u64 {
            let mut r = stream(seed);
            for _ in 0..32 {
                let c = randomize_backgrounds_corruption(&mut r);
                assert!((0..=5).contains(&c) || c == 51 || c == 52, "corrupt {c}");
                let d = randomize_backgrounds_desert(&mut r);
                assert!((0..=5).contains(&d) || (51..=53).contains(&d), "desert {d}");
                let s = roll_snow_bg_style(&mut r);
                assert!(
                    (0..=8).contains(&s) || [21, 22, 31, 32, 41, 42].contains(&s),
                    "snow {s}"
                );
            }
        }
    }

    #[test]
    fn w4_g71_is_background_considered_the_same_equivalence_classes() {
        // WorldGen.cs:8008-8042: 3≡31, 5≡51, 7≡71/72/73, else exact.
        assert!(is_background_considered_the_same(3, 31));
        assert!(is_background_considered_the_same(31, 3));
        assert!(is_background_considered_the_same(3, 3));
        assert!(!is_background_considered_the_same(3, 5));
        assert!(is_background_considered_the_same(5, 51));
        assert!(is_background_considered_the_same(51, 5));
        assert!(!is_background_considered_the_same(5, 3));
        for a in [7, 71, 72, 73] {
            for b in [7, 71, 72, 73] {
                assert!(is_background_considered_the_same(a, b), "{a} vs {b}");
            }
        }
        assert!(!is_background_considered_the_same(7, 74));
        assert!(!is_background_considered_the_same(7, 5));
        // The default arm is exact equality.
        assert!(is_background_considered_the_same(11, 11));
        assert!(!is_background_considered_the_same(11, 12));
        assert!(!is_background_considered_the_same(0, 1));
    }

    // ---- W4-g71 wiring phase: the boot re-roll seam (Main.cs:6879-6888) ----

    #[test]
    fn w4_g71_boot_reroll_seed42_matches_the_unified_random_reference() {
        // The boot roll runs on the bare-`Main.rand` stand-in (UnifiedRandom,
        // seed 42). Expectations from an independent Python port of
        // UnifiedRandom.cs (golden Next() vector verified) fed through the
        // verbatim C# roll logic — NOT from running this Rust. 512-wide world.
        let mut w = crate::world::World::new("boot".into(), 512, 512);
        let mut rng = crate::unified_random::UnifiedRandom::new(42);
        boot_reroll_backgrounds(&mut w, &mut rng);
        assert_eq!(w.forest_bg_styles, [9, 71, 10, 73]);
        assert_eq!(w.corrupt_bg_style, 1);
        assert_eq!(w.jungle_bg_style, 1);
        assert_eq!(w.snow_bg_style, 41);
        assert_eq!(w.hallow_bg_style, 1);
        assert_eq!(w.crimson_bg_style, 3);
        assert_eq!(w.desert_bg_style, 0);
        assert_eq!(w.ocean_bg_style, 6);
        assert_eq!(w.mushroom_bg_style, 2);
        assert_eq!(w.underworld_bg_style, 1);
        assert_eq!(w.cave_back_x, [74, 192, 414, 0]);
        assert_eq!(w.cave_back_style, [6, 4, 0, 5]);
        assert_eq!(w.ice_back_style, 0);
        assert_eq!(w.hell_back_style, 2);
        assert_eq!(w.jungle_back_style, 1);
    }

    #[test]
    fn w4_g71_boot_reroll_is_deterministic_and_seed_keyed() {
        let mut a = crate::world::World::new("boot".into(), 512, 512);
        let mut b = crate::world::World::new("boot".into(), 512, 512);
        boot_reroll_backgrounds(&mut a, &mut crate::unified_random::UnifiedRandom::new(42));
        boot_reroll_backgrounds(&mut b, &mut crate::unified_random::UnifiedRandom::new(42));
        assert_eq!(a.forest_bg_styles, b.forest_bg_styles);
        assert_eq!(a.cave_back_style, b.cave_back_style);
        assert_eq!(a.hell_back_style, b.hell_back_style);
        // A different seed rolls a different set.
        let mut c = crate::world::World::new("boot".into(), 512, 512);
        boot_reroll_backgrounds(&mut c, &mut crate::unified_random::UnifiedRandom::new(43));
        assert_eq!(c.forest_bg_styles, [11, 10, 8, 4]);
        assert_eq!(c.cave_back_x, [179, 326, 388, 0]);
        assert_ne!(a.forest_bg_styles, c.forest_bg_styles);
    }

    #[test]
    fn w4_g71_boot_reroll_small_world_pins_two_cave_dividers() {
        // width 4200 (the default world): caveBackX[1]/[2] pin to maxTilesX,
        // only two cave styles roll. Same seed-42 stream as the 512 case up to
        // the cave block (the surface rolls are width-independent).
        let mut w = crate::world::World::new("boot".into(), 4200, 1200);
        boot_reroll_backgrounds(&mut w, &mut crate::unified_random::UnifiedRandom::new(42));
        assert_eq!(w.forest_bg_styles, [9, 71, 10, 73]);
        assert_eq!(w.cave_back_x, [1369, 4200, 4200, 0]);
        assert_eq!(w.cave_back_style[0], 0);
        assert_eq!(w.cave_back_style[1], 5);
        assert_eq!(w.cave_back_style[2], 0);
        assert_eq!(w.cave_back_style[3], 0);
        assert_eq!(w.ice_back_style, 3);
        assert_eq!(w.hell_back_style, 1);
        assert_eq!(w.jungle_back_style, 0);
    }

    #[test]
    fn w4_g71_boot_reroll_173_retry_rerolls_style_six() {
        // `Main.cs:6880-6887`: a forest style 6 (treeSet[0]=173, WorldGen.cs:7636-7642)
        // re-rolls the whole set, up to two extra times. Seed 11's FIRST roll
        // lands forest[0]=6 (Python reference); the retry moves it to 3.
        let mut probe = crate::unified_random::UnifiedRandom::new(11);
        let first = randomize_backgrounds(&mut probe);
        assert_eq!(first.forest[0], 6, "seed 11 first roll is the 173 style");
        let mut w = crate::world::World::new("boot".into(), 512, 512);
        boot_reroll_backgrounds(&mut w, &mut crate::unified_random::UnifiedRandom::new(11));
        assert_eq!(w.forest_bg_styles, [3, 11, 12, 10], "the retry re-rolled off 6");
        // Bounds: every boot roll lands legal styles across a seed sweep.
        for seed in 0..64i32 {
            let mut w = crate::world::World::new("boot".into(), 512, 512);
            boot_reroll_backgrounds(&mut w, &mut crate::unified_random::UnifiedRandom::new(seed));
            assert!(w.hell_back_style < 3);
            assert!(w.ice_back_style < 4);
            assert!(w.jungle_back_style < 2);
            for i in 0..4 {
                for j in (i + 1)..4 {
                    assert_ne!(w.cave_back_style[i], w.cave_back_style[j]);
                }
            }
        }
    }

    /// The WorldGlobe (869) roll (`WorldGen.cs:7740-7893`) picks the zone arm
    /// and always lands a style different from the previous one; the MoonGlobe
    /// (996) roll (`:7730-7738`) re-rolls while guaranteeNewStyle holds.
    #[test]
    fn q00142_globe_rolls_always_change_the_style() {
        let mut w = crate::world::World::new("globe".into(), 512, 512);
        w.forest_bg_styles[0] = 3;
        let zones = crate::scene::Zones::default();
        randomize_background_based_on_player(&mut w, &mut stream(7), &zones, 0.0);
        let rolled = w.forest_bg_styles[0] as i32;
        assert!(!is_background_considered_the_same(3, rolled));
        w.hallow_bg_style = 2;
        let hallow = crate::scene::Zones { hallow: true, ..Default::default() };
        randomize_background_based_on_player(&mut w, &mut stream(7), &hallow, 0.0);
        assert_ne!(w.hallow_bg_style, 2);
        assert_eq!(w.moon_type, 0);
        randomize_moon_state(&mut w, &mut stream(7), true);
        assert_ne!(w.moon_type, 0);
        w.tree_tops[0] = 4;
        randomize_tree_style_area(&mut w, &mut stream(7), 0);
        assert_ne!(w.tree_tops[0], 4);
        assert!((0..6).contains(&w.tree_tops[0]));
    }
}
