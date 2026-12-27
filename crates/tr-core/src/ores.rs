//! The hardmode ore seeding — the altar-smash half of the hardmode switch
//! (`WorldGen.cs:49416-49600`): `OreRunner` (`:49307-49414`) and the
//! altar-count tier selection + the placement bands.
//!
//! Source map (line numbers into `decompiled/Terraria/`):
//! - the smash tiers (`:49441-49529`): the altar count % 3 → the cobalt
//!   107 / the palladium 221, the mythril 108 / the orichalcum 222, the
//!   adamantite 111 / the titanium 223 (the 50/50 roll per tier, the
//!   alternates bump the CHAT index +9 — not `num4` — and the count ×0.9,
//!   the cobalt count ×1.05; `num4` stays 1)
//! - the blob count (`:49422-49428`, `:49534`): `(maxTilesX/4200 · 310 −
//!   85·(altarCount%3)) · 0.85 / (altarCount/3 + 1)` — the denominator is
//!   the smash GENERATION (`altarCount/3 + 1`), not the tier index, and the
//!   `for (k = 0; (double)k < num3; k++)` loop runs `ceil(num3)` blobs
//! - the placement bands (`:49537-49567`): the cobalt/palladium from
//!   `worldSurface`, the mythril/orichalcum from `rockLayer`, the
//!   adamantite/titanium from `(2·rockLayer + maxTilesY) / 3`, all down to
//!   `maxTilesY − 150`
//! - `OreRunner` (`:49307-49414`): the random walk placing the shrinking
//!   Manhattan discs — `num = strength · (steps_left / steps)`, the rim
//!   wobble `Next(-10, 11) · 0.015`, the replace set {0, 1, 23, 25, 40,
//!   53, 57, 59, 60, 70, 109, 112, 116, 117, 147, 161, 163, 164, the moss,
//!   199, 200, 203, 234, 396-403, 225 unless the hive wall 108}
//!
//! Deviations (ANALYSIS "Hardmode ores (M5-HARDFORCE-ores)"): the wall runs
//! (`wallType`, `:49387-49400`) are out (the ore walls = the follow-up); the
//! `stayInArea`/`onlyReplace*` parameters (`:49362`/`:49369`) have no ported
//! caller; the server `NetMessage` sends (`:49382`/`:49398`) are out; the
//! WoF prerequisite for the smash sits at the app seam (the hammer-power gate
//! `can_smash_altar` ports `Player.cs:46149-46153`); the chat broadcast
//! (`:49460`/`:49493`/`:49525`) and the wraith spawn (`:49569-49597`) are the
//! app seams.

use crate::UnifiedRandom;
use crate::world::World;

/// The replace set of `OreRunner` (`WorldGen.cs:49373`): the natural
/// stone/dirt/sand/ice/grass/moss family the ores grow into. The 225
/// shimmer cell qualifies only when its wall is NOT the hive wall 108
/// (the caller checks the wall); the notTheBees 230 arm rides the seed
/// flag at the call site.
fn ore_replaceable(kind: u16) -> bool {
    matches!(
        kind,
        0 | 1
            | 23
            | 25
            | 40
            | 53
            | 57
            | 59
            | 60
            | 70
            | 109
            | 112
            | 116
            | 117
            | 147
            | 161
            | 163
            | 164
            | 199
            | 200
            | 203
            | 234
            | 396
            | 397
            | 398
            | 399
            | 400
            | 401
            | 402
            | 403
    ) || crate::tiledata::TILE_MOSS.has(kind)
}

/// `WorldGen.OreRunner` (`:49307-49414`): the random walk placing the
/// shrinking Manhattan discs of the ore, verbatim. The disc radius shrinks
/// with the steps left (`num = strength · (num2/steps)`), the rim wobble is
/// the per-cell `Next(-10, 11) · 0.015` draw against the FULL strength
/// (`:49362` — not the shrunk radius), the velocity drifts
/// `vx += Next(-10, 11) · 0.05` clamped to ±1 (`:49403-49412`). The
/// `tileType == 59` (mud) walk stops above the sky (`:49332-49335`).
///
/// `generating` mirrors `WorldGen.generatingWorld`: the paint reset
/// (`paintTile(k, l, 0, …, paintEffects: false)`, `:49376`, clearing the
/// colour at `:44548-44570`) runs unconditionally; during generation only
/// the `SquareTileFrame` + server send (`:49377-49384`) are skipped. At
/// runtime the tile-only `SquareTileFrame` re-frames the 3×3 (`:49379`,
/// `:81694-81705` — no `WallFrame`).
///
/// Deviations: the `wallType`/`stayInArea`/`onlyReplaceTileType`/
/// `onlyReplaceWallType` parameters have no ported caller (every smash
/// passes the defaults) — the wall run (`:49387-49400`) stays out; the
/// `notTheBeesWorld` 230 arm (`:49373`) reads the seed flag.
pub fn ore_runner(
    world: &mut World,
    i: i32,
    j: i32,
    strength: i32,
    steps: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
) {
    let _ = ore_runner_inner(world, i, j, strength, steps, kind, false, rng);
}

/// The runtime form — `generatingWorld == false` (the altar smash path).
/// Returns the `CheckTorch` kills the per-cell `SquareTileFrame` raised
/// (`A05-0015 / WorldGen.cs:49379`, `:86490-86494`), so the caller can spawn
/// the torch drops.
pub fn ore_runner_runtime(
    world: &mut World,
    i: i32,
    j: i32,
    strength: i32,
    steps: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    ore_runner_inner(world, i, j, strength, steps, kind, true, rng)
}

fn ore_runner_inner(
    world: &mut World,
    i: i32,
    j: i32,
    strength: i32,
    steps: i32,
    kind: u16,
    runtime: bool,
    rng: &mut UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    let strength = strength as f64;
    let mut num = strength;
    let mut num2 = steps as f64;
    let (mut px, mut py) = (i as f64, j as f64);
    let mut vx = rng.next_range(-10, 11) as f64 * 0.1;
    let mut vy = rng.next_range(-10, 11) as f64 * 0.1;
    let bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let mut torch_kills = Vec::new();
    while num > 0.0 && num2 > 0.0 {
        // The mud walk stops above the sky (`:49332-49335`).
        if py < 0.0 && num2 > 0.0 && kind == 59 {
            num2 = 0.0;
        }
        num = strength * (num2 / steps as f64);
        num2 -= 1.0;
        let x0 = ((px - num * 0.5) as i32).max(0);
        let x1 = ((px + num * 0.5) as i32).min(world.width);
        let y0 = ((py - num * 0.5) as i32).max(0);
        let y1 = ((py + num * 0.5) as i32).min(world.height);
        for k in x0..x1 {
            for l in y0..y1 {
                // The wobble draw happens for EVERY box cell (`:49362`).
                let manhattan = (k as f64 - px).abs() + (l as f64 - py).abs();
                let wobble = 1.0 + rng.next_range(-10, 11) as f64 * 0.015;
                if manhattan >= strength * 0.5 * wobble {
                    continue;
                }
                let Some(t) = world.tile(k, l) else {
                    continue;
                };
                if t.active() {
                    let replaceable = ore_replaceable(t.kind)
                        || (bees && t.kind == 230)
                        || (t.kind == 225 && t.wall != 108);
                    if replaceable {
                        if let Some(t) = world.tile_mut(k, l) {
                            t.kind = kind;
                            // `paintTile(k, l, 0, …, paintEffects: false)`
                            // (`:49376`, `:44548-44570`) — unconditional.
                            t.set_paint(0);
                        }
                        if runtime {
                            // `:49379` — `SquareTileFrame(k, l)`: the nine
                            // `TileFrame` calls, no `WallFrame` (`:81694-81705`).
                            // A05-0015: `TileFrameCosmetic`'s `resetFrame`
                            // variant roll draws `genRand.Next(0, 3)`
                            // (`:83215-83218`) from the active smash stream
                            // (`:4349`, the caller's `rng`), never
                            // `world.frame_rng`; the `CheckTorch` kills ride
                            // back so the torch drops are not lost.
                            torch_kills.extend(crate::framing::reframe_tiles_area_with_rng(
                                world, k, l, 1, true, rng,
                            ));
                        }
                    }
                }
            }
        }
        // The drift + clamp (`:49403-49412`).
        px += vx;
        py += vy;
        vx += rng.next_range(-10, 11) as f64 * 0.05;
        if vx > 1.0 {
            vx = 1.0;
        }
        if vx < -1.0 {
            vx = -1.0;
        }
    }
    torch_kills
}

/// The saved ore tiers (`SavedOreTiers`, `WorldGen.cs:3221-3236`): the four
/// pre-hardmode metals roll once per world at `GenerateWorld` setup
/// (`:11293-11296`), after the `ResetGenerator` −1 clear (`:6980-6986`); the
/// hardmode trio stays −1 until an altar is smashed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedOreTiers {
    pub copper: i32,
    pub iron: i32,
    pub silver: i32,
    pub gold: i32,
    pub cobalt: i32,
    pub mythril: i32,
    pub adamantite: i32,
}

impl SavedOreTiers {
    pub fn new() -> Self {
        Self {
            // The C# class fields (`WorldGen.cs:3221-3236`); `ResetGenerator`
            // clears all seven to −1 (`:6980-6986`) and `GenerateWorld`
            // restores the four pre-hardmode tiers (`:11293-11296`).
            copper: 7,
            iron: 6,
            silver: 9,
            gold: 8,
            cobalt: -1,
            mythril: -1,
            adamantite: -1,
        }
    }
}

/// Aligned with [`SavedOreTiers::new`] — the derived `Default` would give 0,
/// which is the dirt tile id.
impl Default for SavedOreTiers {
    fn default() -> Self {
        Self::new()
    }
}

/// The blob count (`WorldGen.cs:49422-49428`/`:49534`):
/// `(maxTilesX/4200 · 310 − 85·tier) · 0.85 / (altarCount/3 + 1)`, then the
/// in-place C# multipliers — `×0.9` when the tier rolled its alternate
/// (`:49458`/`:49491`/`:49523`) and `×1.05` for the cobalt tier (`:49462`) —
/// run `ceil` times — the C# `for (int k = 0; (double)k < num3; k++)`
/// compares the double count. The denominator is the smash GENERATION
/// `num2 = altarCount / 3 + 1`, not the tier index.
fn blob_count(scale: f64, tier: i32, generation: i32, alternate: bool, cobalt: bool) -> i32 {
    let mut blobs = (scale * 310.0 - 85.0 * tier as f64) * 0.85 / generation as f64;
    if alternate {
        blobs *= 0.899_999_976_158_142_1;
    }
    if cobalt {
        blobs *= 1.049_999_952_316_284_2;
    }
    blobs.ceil() as i32
}

/// The y draw for one blob (`WorldGen.cs:49537-49567`): the CLASSIC band
/// `[(int)num8, maxTilesY − 150)` is drawn unconditionally (`:49546`), then a
/// remix world draws a SECOND y over the inverted band `[worldSurface + 15,
/// (int)num9)` (`:49558`). Both go through [`UnifiedRandom::next_range`], whose
/// `min <= max` assertion mirrors the C# `Next(min, max)` throw on a reversed
/// band and which still spends the `Sample()` on an empty (`min == max`) band.
fn smash_y(world: &World, ore: i32, remix: bool, rng: &mut UnifiedRandom) -> i32 {
    // The band floor per the PLACED ore (`:49537-49545`) — the drunk flips
    // move the ore between bands, so the floor reads `ore`, not the tier.
    let mut num8 = world.world_surface;
    if ore == 108 || ore == 222 {
        num8 = world.rock_layer;
    }
    if ore == 111 || ore == 223 {
        num8 = (world.rock_layer + world.rock_layer + world.height as f64) / 3.0;
    }
    let j_lo = num8 as i32;
    let j_hi = world.height - 150;
    // `:49546` — unconditional, even when the band is degenerate (`min == max`
    // still draws from `Sample()`, `UnifiedRandom.cs:120-131`).
    let mut j2 = rng.next_range(j_lo, j_hi);
    // The remix inverted band (`:49547-49559`).
    if remix {
        let mut num9 = world.width as f64 - 350.0;
        if ore == 108 || ore == 222 {
            num9 = (world.rock_layer + world.rock_layer + world.height as f64 - 350.0) / 3.0;
        }
        if ore == 111 || ore == 223 {
            num9 = world.rock_layer - 25.0;
        }
        let inv_lo = world.world_surface as i32 + 15;
        let inv_hi = num9 as i32;
        // `:49558` — the same unconditional draw over the inverted band.
        j2 = rng.next_range(inv_lo, inv_hi);
    }
    j2
}

/// [`smash_altar_with_kills`] discarding the `CheckTorch` kills — the ore
/// tile kind only (for callers/tests that resolve no drops).
pub fn smash_altar(
    world: &mut World,
    tiers: &mut SavedOreTiers,
    altar_count: i32,
    rng: &mut UnifiedRandom,
) -> u16 {
    smash_altar_with_kills(world, tiers, altar_count, rng).0
}

/// The altar smash (`WorldGen.cs:49416-49600`): the tier by
/// `altarCount % 3`, the 50/50 alternate roll, the blob count
/// `(scale·310 − 85·tier) · 0.85 / (altarCount/3 + 1)` (the smash
/// generation denominator, `:49422-49428`) run `ceil` times (`:49534`),
/// with the alternate ×0.9 and the cobalt ×1.05, the placement band per the
/// tier, the `OreRunner` batches (`Next(5, 9 + num4)` — `num4` stays 1, so
/// `Next(5, 10)`; the anniversary arm is `Next(5, 11 + num4)` = `Next(5, 12)`).
/// Returns the ore tile kind placed plus the `CheckTorch` kills the runtime
/// `OreRunner` -> `SquareTileFrame` raised (`A05-0015`, `:49379`).
///
/// The seed arms (W4-d103 tail P6): the drunk world flips the tier pair
/// BEFORE the tier's own arm (`:49430-49440` the adamantite pre-flip,
/// `:49467-49477` the mythril in-arm flip, `:49499-49509` the cobalt
/// in-default-arm flip — the C#'s asymmetry kept verbatim); the remix world
/// redraws the y over the inverted band after the classic draw
/// (`:49546`/`:49547-49559`); the anniversary
/// world widens the strength roll to `Next(5, 11 + num4)` (`:49560-49567`).
/// The ore-blessing chat (`:49460`/`:49493`/`:49525`, `Lang.misc[12..14]`
/// classic / `[21..23]` alternates, ChatColors.World) rides the app seam —
/// `world_sim/editing.rs::hammer_tile_hit` broadcasts on the returned ore
/// (the core has no chat/lang store; the W4-d103 POST FINAL wiring).
/// The wraith spawn (`:49569-49597`) rides the app seam — the core has
/// no NPC roster; `world_sim/editing.rs::hammer_tile_hit` runs the
/// `Main.rand.Next(2) + 1` count + `SpawnOnPlayer(82)`'s 200×30 scan on
/// the returned smash (W4-d103 WG-POST RETIRE — the g8-kind activation).
pub fn smash_altar_with_kills(
    world: &mut World,
    tiers: &mut SavedOreTiers,
    altar_count: i32,
    rng: &mut UnifiedRandom,
) -> (u16, Vec<crate::torch::TorchKill>) {
    // A05-0185 / `WorldGen.cs:49418-49421`: `if (Main.netMode == 1 ||
    // !Main.hardMode || generatingWorld || isGeneratingOrLoadingWorld)
    // return;` — the core is single-process and the net-role / generating
    // arms sit at the app seam (`edit/kill.rs`, A06-0001/A06-0075); the
    // hardmode arm is here so a pre-hardmode smash is a pure no-op (no tier
    // roll, no ore blobs, no RNG draw).
    if !world.hard_mode {
        return (0, Vec::new());
    }
    let scale = world.width as f64 / 4200.0;
    let tier = (altar_count % 3) as i32;
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let anniversary = world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    // The drunk adamantite pre-flip (`:49430-49440`) — runs on EVERY smash.
    if drunk {
        if tiers.adamantite == 111 {
            tiers.adamantite = 223;
        } else if tiers.adamantite == 223 {
            tiers.adamantite = 111;
        }
    }
    // `:49425`: `int num4 = 1;` — never reassigned. The `+9` on an
    // alternate smash is the CHAT index (`num7/num6/num5 += 9`,
    // `:49457`/`:49490`/`:49522`), not `num4`.
    let num4 = 1;
    let mut alternate = false;
    let ore: i32 = match tier {
        0 => {
            if tiers.cobalt == -1 {
                tiers.cobalt = 107;
                if rng.next_max(2) == 0 {
                    tiers.cobalt = 221;
                }
            }
            if tiers.cobalt == 221 {
                alternate = true;
            }
            tiers.cobalt
        }
        1 => {
            // The drunk mythril in-arm flip (`:49467-49477`).
            if drunk {
                if tiers.mythril == 108 {
                    tiers.mythril = 222;
                } else if tiers.mythril == 222 {
                    tiers.mythril = 108;
                }
            }
            if tiers.mythril == -1 {
                tiers.mythril = 108;
                if rng.next_max(2) == 0 {
                    tiers.mythril = 222;
                }
            }
            if tiers.mythril == 222 {
                alternate = true;
            }
            tiers.mythril
        }
        _ => {
            // The drunk cobalt in-default-arm flip (`:49499-49509`).
            if drunk {
                if tiers.cobalt == 107 {
                    tiers.cobalt = 221;
                } else if tiers.cobalt == 221 {
                    tiers.cobalt = 107;
                }
            }
            if tiers.adamantite == -1 {
                tiers.adamantite = 111;
                if rng.next_max(2) == 0 {
                    tiers.adamantite = 223;
                }
            }
            if tiers.adamantite == 223 {
                alternate = true;
            }
            tiers.adamantite
        }
    };
    let generation = altar_count / 3 + 1;
    let blobs = blob_count(scale, tier, generation, alternate, tier == 0);
    let mut torch_kills = Vec::new();
    for _ in 0..blobs {
        let i2 = rng.next_range(100, world.width - 100);
        let j2 = smash_y(world, ore, remix, rng);
        // The anniversary strength widening (`:49560-49567`).
        let hi = if anniversary { 11 + num4 } else { 9 + num4 };
        let strength = rng.next_range(5, hi);
        let steps = rng.next_range(5, hi);
        torch_kills.extend(ore_runner_runtime(
            world, i2, j2, strength, steps, ore as u16, rng,
        ));
    }
    (ore as u16, torch_kills)
}

/// The hammer-smash gate on the altar tile (`Player.cs:46149-46153`):
/// `if (tile.type == 26 && (sItem.hammer < 80 || !Main.hardMode))` hits the
/// player and zeroes the damage, so a smash needs hardmode AND a hammer of
/// at least 80 power.
pub fn can_smash_altar(_world: &World, hard_mode: bool, hammer_power: i32) -> bool {
    hard_mode && hammer_power >= 80
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world() -> World {
        let mut w = World::new("t".into(), 1200, 800);
        w.world_surface = 200.0;
        w.rock_layer = 400.0;
        // A05-0185: `smash_altar` is a no-op outside hardmode (`:49418`).
        w.hard_mode = true;
        // The stone field.
        for x in 0..1200 {
            for y in 200..800 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    #[test]
    fn the_tier_selection_and_bands_are_verbatim() {
        let mut w = world();
        let mut tiers = SavedOreTiers::new();
        let mut rng = UnifiedRandom::new(1);
        // The first smash: the cobalt 107 or the palladium 221.
        let ore = smash_altar(&mut w, &mut tiers, 0, &mut rng);
        assert!(matches!(ore, 107 | 221), "tier 1 ore {ore}");
        assert_eq!(tiers.cobalt, ore as i32);
        // The second: the mythril 108 or the orichalcum 222.
        let ore = smash_altar(&mut w, &mut tiers, 1, &mut rng);
        assert!(matches!(ore, 108 | 222), "tier 2 ore {ore}");
        // The third: the adamantite 111 or the titanium 223.
        let ore = smash_altar(&mut w, &mut tiers, 2, &mut rng);
        assert!(matches!(ore, 111 | 223), "tier 3 ore {ore}");
        // The fourth smash wraps to the cobalt tier (the same tier ore).
        let ore = smash_altar(&mut w, &mut tiers, 3, &mut rng);
        assert_eq!(ore as i32, tiers.cobalt, "the tier wrap");
    }

    #[test]
    fn the_ore_runner_places_veins() {
        let mut w = world();
        let mut rng = UnifiedRandom::new(2);
        ore_runner(&mut w, 600, 400, 12, 20, 107, &mut rng);
        let cobalt = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 107)
            .count();
        assert!(cobalt > 20, "the cobalt vein ({cobalt})");
        // The vein only replaces the replaceable kinds — the surrounding
        // stone stays stone.
        assert!(
            w.tiles.iter().filter(|t| t.active() && t.kind == 1).count() > 1000,
            "the stone field survives"
        );
    }

    #[test]
    fn the_bands_stay_separate() {
        // The three smashes: the cobalt band (200+), the mythril (400+),
        // the adamantite ((2·400 + 800)/3 = 533+). The world is the
        // C#-minimum 4200 wide (scale 1) — the tier-3 blob count
        // `(310 − 170)·0.85/(2/3 + 1) = 119` blobs (small worlds genuinely
        // get 0 blobs for tier 3).
        let mut w = World::new("t".into(), 4200, 800);
        w.world_surface = 200.0;
        w.rock_layer = 400.0;
        w.hard_mode = true; // A05-0185: `:49418` hardmode guard
        for x in 0..4200 {
            for y in 200..800 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut tiers = SavedOreTiers::new();
        let mut rng = UnifiedRandom::new(3);
        let cobalt = smash_altar(&mut w, &mut tiers, 0, &mut rng);
        let mythril = smash_altar(&mut w, &mut tiers, 1, &mut rng);
        let adam = smash_altar(&mut w, &mut tiers, 2, &mut rng);
        let top_of = |kind: u16| -> i32 {
            (0..w.height)
                .find(|y| {
                    (0..w.width)
                        .any(|x| w.tile(x, *y).is_some_and(|t| t.active() && t.kind == kind))
                })
                .unwrap_or(-1)
        };
        let cobalt_top = top_of(cobalt);
        let mythril_top = top_of(mythril);
        let adam_top = top_of(adam);
        assert!(
            cobalt_top < mythril_top,
            "the cobalt band sits above the mythril ({cobalt_top} vs {mythril_top})"
        );
        assert!(
            mythril_top < adam_top,
            "the mythril band sits above the adamantite ({mythril_top} vs {adam_top})"
        );
    }

    #[test]
    fn the_smash_gate_needs_hardmode() {
        let w = world();
        assert!(
            !can_smash_altar(&w, false, 80),
            "pre-hardmode refuses even the Pwnhammer's 80"
        );
        assert!(can_smash_altar(&w, true, 80), "hardmode + hammer 80 allows");
        // `Player.cs:46149` — `sItem.hammer < 80 || !Main.hardMode`: a 79-power
        // hammer hurts the player instead of smashing the altar.
        assert!(!can_smash_altar(&w, true, 79), "hammer 79 refuses");
        assert!(can_smash_altar(&w, true, 100), "hammer 100 allows");
    }

    /// A05-0185 / `WorldGen.cs:49418-49421`: `if (Main.netMode == 1 ||
    /// !Main.hardMode || generatingWorld || isGeneratingOrLoadingWorld)
    /// return;` — a pre-hardmode smash is a pure no-op: no tier roll, no ore
    /// blobs, no RNG draw, `altar_count` untouched.
    #[test]
    fn a05_0185_smash_altar_noops_outside_hardmode() {
        let mut w = world();
        w.hard_mode = false;
        let mut tiers = SavedOreTiers::new();
        let mut rng = UnifiedRandom::new(21);
        let rng_before = rng.clone();
        let (ore, kills) = smash_altar_with_kills(&mut w, &mut tiers, 0, &mut rng);
        assert_eq!(ore, 0, "no ore placed outside hardmode");
        assert!(kills.is_empty(), "no torch kills outside hardmode");
        assert_eq!(smash_altar(&mut w, &mut tiers, 0, &mut rng), 0);
        assert_eq!(tiers, SavedOreTiers::new(), "the saved tiers stay -1");
        assert_eq!(rng, rng_before, "the guard spends no RNG draws");
        assert!(
            !w.tiles.iter().any(|t| {
                t.active() && matches!(t.kind, 107 | 221 | 108 | 222 | 111 | 223)
            }),
            "no hardmode ore tile placed"
        );
        // Hardmode opens the same smash.
        w.hard_mode = true;
        let ore = smash_altar(&mut w, &mut tiers, 0, &mut rng);
        assert!(
            matches!(ore, 107 | 221),
            "hardmode rolls cobalt/palladium: {ore}"
        );
    }

    /// `:49422-49428`/`:49534`: the denominator is the smash generation
    /// `altarCount/3 + 1` (not the tier) and the loop runs `ceil`.
    #[test]
    fn the_blob_count_uses_the_generation_denominator_and_ceil() {
        // The first smash: (310 − 0)·0.85/1 = 263.5 → 264.
        assert_eq!(blob_count(1.0, 0, 1, false, false), 264);
        // The fourth smash (altarCount 3 → generation 2): 131.75 → 132.
        assert_eq!(blob_count(1.0, 0, 2, false, false), 132);
        // The seventh smash (generation 3): 87.83 → 88. The old `tier + 1`
        // denominator stayed at 1 for every tier-0 smash and over-placed ore.
        assert_eq!(blob_count(1.0, 0, 3, false, false), 88);
        // A fractional count rounds UP (`:49534`'s double comparison), e.g.
        // the 1200-wide world on the 101st generation: 0.745 → 1 blob.
        assert_eq!(blob_count(1200.0 / 4200.0, 0, 101, false, false), 1);
        // The tier-0 cobalt multiplier applies on the base in C# order:
        // ((310·0.85) · 0.9) · 1.05 ≈ 249.01 → 250 (alternate = 221).
        assert_eq!(blob_count(1.0, 0, 1, true, true), 250);
        // And the plain cobalt (107): (310·0.85) · 1.05 = 276.675 → 277.
        assert_eq!(blob_count(1.0, 0, 1, false, true), 277);
    }

    /// `:49546`/`:49558`: the classic y draw runs unconditionally, then the
    /// remix arm draws a SECOND y over the inverted band.
    #[test]
    fn the_remix_band_consumes_both_y_draws() {
        let w = world();
        let mut classic = UnifiedRandom::new(42);
        let mut remix = UnifiedRandom::new(42);
        let mut mirror = UnifiedRandom::new(42);
        let _ = smash_y(&w, 107, false, &mut classic);
        let _ = smash_y(&w, 107, true, &mut remix);
        let _ = mirror.next_range(w.world_surface as i32, w.height - 150);
        let _ = mirror.next_range(w.world_surface as i32 + 15, (w.width - 350) as i32);
        assert_eq!(remix, mirror, "the classic y then the inverted y");
        assert_ne!(classic, remix, "the remix arm spends one extra draw");
    }

    /// W4-d103 tail (P6): the drunk adamantite pre-flip
    /// (`WorldGen.cs:49430-49440`) runs on EVERY smash — a tier-0 smash
    /// flips the already-set adamantite 111 → 223 before the cobalt arm.
    #[test]
    fn w4_d103_p6_the_drunk_preflip_moves_the_adamantite_on_every_smash() {
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::DRUNK);
        let mut tiers = SavedOreTiers {
            adamantite: 111,
            ..SavedOreTiers::new()
        };
        let mut rng = UnifiedRandom::new(4);
        let _ = smash_altar(&mut w, &mut tiers, 0, &mut rng);
        assert_eq!(tiers.adamantite, 223, "the pre-flip ran on the tier-0 smash");
        // The next smash flips it back (`:49436-49438`).
        let _ = smash_altar(&mut w, &mut tiers, 1, &mut rng);
        assert_eq!(tiers.adamantite, 111, "the pre-flip toggles");
    }

    /// W4-d103 tail (P6): the drunk mythril in-arm flip (`:49467-49477`) —
    /// a tier-1 smash with mythril already 108 flips it to 222 and seeds
    /// the orichalcum band.
    #[test]
    fn w4_d103_p6_the_drunk_mythril_flip_seeds_the_alternate() {
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::DRUNK);
        let mut tiers = SavedOreTiers {
            mythril: 108,
            ..SavedOreTiers::new()
        };
        let mut rng = UnifiedRandom::new(6);
        let ore = smash_altar(&mut w, &mut tiers, 1, &mut rng);
        assert_eq!(ore, 222, "the in-arm flip picked the orichalcum");
        assert_eq!(tiers.mythril, 222);
    }

    /// W4-d103 tail (P6): the drunk cobalt in-default-arm flip
    /// (`:49499-49509`) — a tier-2 smash flips the cobalt pair (the C#'s
    /// asymmetry: the adamantite arm flips COBALT).
    #[test]
    fn w4_d103_p6_the_drunk_default_arm_flips_the_cobalt() {
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::DRUNK);
        let mut tiers = SavedOreTiers {
            cobalt: 107,
            ..SavedOreTiers::new()
        };
        let mut rng = UnifiedRandom::new(8);
        let _ = smash_altar(&mut w, &mut tiers, 2, &mut rng);
        assert_eq!(tiers.cobalt, 221, "the default arm flipped the cobalt");
    }

    /// W4-d103 tail (P6): the remix band (`:49546-49559`) — the cobalt
    /// blobs draw the CLASSIC y `worldSurface .. height − 150` first, then
    /// redraw over `worldSurface + 15 .. maxTilesX − 350` (the inverted
    /// band). The mirror replays both draws.
    #[test]
    fn w4_d103_p6_the_remix_band_inverts_the_y_draw() {
        let mut w = world();
        w.seeds.insert(crate::seeds::SeedFlags::REMIX);
        let mut tiers = SavedOreTiers::new();
        let mut rng = UnifiedRandom::new(9);
        let mut mirror = rng.clone();
        let ore = smash_altar(&mut w, &mut tiers, 0, &mut rng);
        // The tier roll (the first smash draws the 50/50).
        let _ = mirror.next_max(2);
        // The blob count: (310 − 0)·0.85/(0/3 + 1) ·1.05 (+×0.9 if the
        // alternate), run `ceil` times.
        let mut blobs = 310.0 * 0.85 * 1.049_999_952_316_284_2;
        if ore == 221 {
            blobs *= 0.899_999_976_158_142_1;
        }
        // The first blob's draws: x, then the CLASSIC y band (`:49546`),
        // then the REMIX inverted y redraw (`:49558`).
        let _x = mirror.next_range(100, w.width - 100);
        let classic_lo = w.world_surface as i32;
        let classic_hi = w.height - 150;
        let _y1 = mirror.next_range(classic_lo, classic_hi);
        let inv_lo = w.world_surface as i32 + 15;
        let inv_hi = (w.width - 350) as i32;
        let _y2 = mirror.next_range(inv_lo, inv_hi);
        // The strength pair: `num4` stays 1, so `Next(5, 10)` for BOTH
        // tiers (the `+9` is the chat index, not `num4`).
        let _s = mirror.next_range(5, 10);
        let _t = mirror.next_range(5, 10);
        // The OreRunner's own draws follow; the full-stream equality is
        // the a == b half — replay the whole smash on a twin.
        let mut w2 = world();
        w2.seeds.insert(crate::seeds::SeedFlags::REMIX);
        let mut tiers2 = SavedOreTiers::new();
        let mut rng2 = UnifiedRandom::new(9);
        let ore2 = smash_altar(&mut w2, &mut tiers2, 0, &mut rng2);
        assert_eq!(ore, ore2);
        assert_eq!(rng, rng2, "a == b");
        assert_eq!(w.tiles, w2.tiles, "a == b tiles");
        assert!(blobs > 0.0);
    }

    /// W4-d103 tail (P7): the OreRunner velocity drift (`:49403-49412`) —
    /// the walk's vx drifts by `Next(-10, 11) · 0.05` per step, clamped to
    /// ±1. The mirror consumes the two velocity draws + the per-step drift
    /// draws and proves the stream order (the wobble draws interleave).
    #[test]
    fn w4_d103_p7_the_ore_runner_drifts_and_clamps() {
        let mut w = world();
        let mut rng = UnifiedRandom::new(11);
        ore_runner(&mut w, 600, 400, 6, 4, 107, &mut rng);
        // a == b: the twin replays byte-identical.
        let mut w2 = world();
        let mut rng2 = UnifiedRandom::new(11);
        ore_runner(&mut w2, 600, 400, 6, 4, 107, &mut rng2);
        assert_eq!(rng, rng2, "a == b stream");
        assert_eq!(w.tiles, w2.tiles, "a == b tiles");
        // The mud walk stops above the sky (`:49332-49335`): a 59 runner
        // starting above row 0 zeroes num2 at the loop top, runs ONE
        // zero-radius iteration (num = strength·0/steps = 0, the empty box
        // draws nothing), takes the drift draw, then exits (num == 0).
        let mut w3 = world();
        let mut rng3 = UnifiedRandom::new(12);
        let mut mirror3 = rng3.clone();
        ore_runner(&mut w3, 600, -5, 6, 4, 59, &mut rng3);
        let _vx = mirror3.next_range(-10, 11);
        let _vy = mirror3.next_range(-10, 11);
        let _drift = mirror3.next_range(-10, 11);
        assert_eq!(rng3, mirror3, "the mud stop draws velocity + one drift");
        assert!(
            !w3.tiles.iter().any(|t| t.active() && t.kind == 59),
            "no mud placed above the sky"
        );
    }

    /// A05-0015 / `WorldGen.cs:49379` -> `:83215-83218`: the runtime
    /// `SquareTileFrame`'s `resetFrame` variant roll draws `genRand.Next(0, 3)`
    /// from the active smash stream (`:4349`, the caller's `rng`), never
    /// `world.frame_rng`.
    #[test]
    fn a05_0015_runtime_reframe_draws_variant_from_caller_rng() {
        let mut w = World::new("t".into(), 1200, 800);
        let stone = w.index(600, 400);
        w.tiles[stone] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[stone].flags |= FLAG_ACTIVE;
        let frame_before = w.frame_rng.clone();
        let mut rng = UnifiedRandom::new(17);
        let mut mirror = rng.clone();
        let kills = ore_runner_runtime(&mut w, 600, 400, 10, 1, 107, &mut rng);
        assert!(kills.is_empty(), "no torch in the 3x3");
        assert_eq!(w.tile(600, 400).map(|t| t.kind), Some(107));
        assert_eq!(w.frame_rng, frame_before, "frame_rng stays untouched");
        // The exact draw order: vx, vy, then the 10x10 box wobble draws
        // (595..605 x 395..405, x-outer/y-inner), with the centre variant
        // roll immediately after the single replaced cell (600, 400), then
        // the drift draw.
        let _vx = mirror.next_range(-10, 11);
        let _vy = mirror.next_range(-10, 11);
        for k in 595..605 {
            for l in 395..405 {
                let _wobble = mirror.next_range(-10, 11);
                if (k, l) == (600, 400) {
                    let _variant = mirror.next_range(0, 3);
                }
            }
        }
        let _drift = mirror.next_range(-10, 11);
        assert_eq!(rng, mirror, "the variant roll rides the caller's rng");
    }

    /// A05-0015 / `WorldGen.cs:86490-86494` -> `:87772`: a `CheckTorch` kill
    /// raised by the runtime `SquareTileFrame` rides back so the caller can
    /// spawn the torch drop.
    #[test]
    fn a05_0015_runtime_reframe_surfaces_torch_kills() {
        let mut w = World::new("t".into(), 1200, 800);
        let ore_cell = w.index(601, 401);
        w.tiles[ore_cell] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[ore_cell].flags |= FLAG_ACTIVE;
        // An unsupported torch diagonally adjacent: the `SquareTileFrame(601,
        // 401)` 3x3 reaches it, and its below/left/right neighbours are empty
        // (wall 0), so `CheckTorch` kills it.
        let torch_cell = w.index(600, 400);
        w.tiles[torch_cell] = Tile {
            kind: 4,
            ..Default::default()
        };
        w.tiles[torch_cell].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(19);
        let kills = ore_runner_runtime(&mut w, 601, 401, 10, 1, 107, &mut rng);
        assert_eq!(
            w.tile(600, 400).map(|t| t.active()),
            Some(false),
            "the unsupported torch is gone"
        );
        assert_eq!(kills.len(), 1, "the CheckTorch kill is surfaced");
        assert_eq!((kills[0].x, kills[0].y, kills[0].kind), (600, 400, 4));
    }
}
