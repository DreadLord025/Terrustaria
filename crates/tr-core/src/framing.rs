//! Automatic tile framing (autotiling).
//!
//! A port of the generic block path of `WorldGen.TileFrameCosmetic`: a tile looks at
//! its eight neighbours, decides which of them "merge" into the same mass, and picks a
//! 16x16 frame from the tileset accordingly. Tiles with `Main.tileFrameImportant`
//! (torches, furniture, plants, ...) store their frames in the save file and are skipped.
//!
//! Every framed tile also carries a `frameNumber` variant (walls a
//! `wallFrameNumber`): the C# stores it in the runtime `Tile.bTileHeader2` bits
//! 4-7 (`Tile.cs:464-482`, **not** serialized by `SaveWorldTiles`), rolls it
//! from `WorldGen.genRand.Next(0, 3)` at reset events and reuses it otherwise
//! (`WorldGen.cs:83214-83223`, `Framing.cs:318-321`, `Framing.cs:376-404`).
//! The port keeps the same values in [`crate::world::World::variants`] (2+2
//! bits): the full-world passes roll from per-band `UnifiedRandom` streams
//! keyed off the world seed (the stand-in for the C#'s genRand interleave —
//! vanilla frames incrementally, the port frames in one pass), and the
//! edit-time reframes reuse the stored value, re-rolling only the
//! `SquareTileFrame` centre. The `Main.tileLargeFrames` /
//! `Main.wallLargeFrames` lookups replace the variant per position, exactly as
//! the C# does. W4-d109 adds the save half: the port's `.trwld` v18 tail
//! persists the packed variants and the full passes reuse them on such a
//! load ([`crate::world::World::variants_from_save`]) — a port-only extension
//! (the C# `.wld` never serializes the bits); generated worlds, retail `.wld`
//! loads and pre-v18 saves keep the reset roll.
//!
//! The merge relation itself is generated into [`crate::tiledata`] from the decompiled
//! source, so it stays in sync with the game's `TileMergeAttempt` table.

use crate::tile::Tile;
use crate::tiledata as td;
use crate::world::World;
use rayon::prelude::*;

/// Neighbour slot bits used by the frame table.
const UP: u8 = 1 << 0;
const DOWN: u8 = 1 << 1;
const LEFT: u8 = 1 << 2;
const RIGHT: u8 = 1 << 3;
const UP_LEFT: u8 = 1 << 4;
const UP_RIGHT: u8 = 1 << 5;
const DOWN_LEFT: u8 = 1 << 6;
const DOWN_RIGHT: u8 = 1 << 7;

/// One row of the block frame table: the bits that must be tested and their values.
/// The first matching row wins, mirroring the `if/else if` chain in the original.
struct Rule {
    need: u8,
    want: u8,
    /// Frames for `frameNumber` 0, 1 and 2.
    frames: [(i16, i16); 3],
}

const fn rule(need: u8, want: u8, frames: [(i16, i16); 3]) -> Rule {
    Rule { need, want, frames }
}

/// The generic block frameset, in original evaluation order.
///
/// Values are `(frameX, frameY)` inside the tileset; frames sit on an 18 px grid.
static RULES: [Rule; 20] = [
    // All four sides merge: only the inner corners are visible.
    rule(
        UP | DOWN | LEFT | RIGHT | UP_LEFT | UP_RIGHT,
        UP | DOWN | LEFT | RIGHT,
        [(108, 18), (126, 18), (144, 18)],
    ),
    rule(
        UP | DOWN | LEFT | RIGHT | DOWN_LEFT | DOWN_RIGHT,
        UP | DOWN | LEFT | RIGHT,
        [(108, 36), (126, 36), (144, 36)],
    ),
    rule(
        UP | DOWN | LEFT | RIGHT | UP_LEFT | DOWN_LEFT,
        UP | DOWN | LEFT | RIGHT,
        [(180, 0), (180, 18), (180, 36)],
    ),
    rule(
        UP | DOWN | LEFT | RIGHT | UP_RIGHT | DOWN_RIGHT,
        UP | DOWN | LEFT | RIGHT,
        [(198, 0), (198, 18), (198, 36)],
    ),
    rule(
        UP | DOWN | LEFT | RIGHT,
        UP | DOWN | LEFT | RIGHT,
        [(18, 18), (36, 18), (54, 18)],
    ),
    // A single open side.
    rule(
        DOWN | LEFT | RIGHT,
        DOWN | LEFT | RIGHT,
        [(18, 0), (36, 0), (54, 0)],
    ),
    rule(
        UP | LEFT | RIGHT,
        UP | LEFT | RIGHT,
        [(18, 36), (36, 36), (54, 36)],
    ),
    rule(
        UP | DOWN | RIGHT,
        UP | DOWN | RIGHT,
        [(0, 0), (0, 18), (0, 36)],
    ),
    rule(
        UP | DOWN | LEFT,
        UP | DOWN | LEFT,
        [(72, 0), (72, 18), (72, 36)],
    ),
    // Two open sides, opposing.
    rule(DOWN | RIGHT, DOWN | RIGHT, [(0, 54), (36, 54), (72, 54)]),
    rule(DOWN | LEFT, DOWN | LEFT, [(18, 54), (54, 54), (90, 54)]),
    rule(UP | RIGHT, UP | RIGHT, [(0, 72), (36, 72), (72, 72)]),
    rule(UP | LEFT, UP | LEFT, [(18, 72), (54, 72), (90, 72)]),
    rule(
        LEFT | RIGHT,
        LEFT | RIGHT,
        [(108, 72), (126, 72), (144, 72)],
    ),
    rule(UP | DOWN, UP | DOWN, [(90, 0), (90, 18), (90, 36)]),
    // Two open sides, adjacent (outside corners).
    rule(UP, UP, [(108, 54), (126, 54), (144, 54)]),
    rule(DOWN, DOWN, [(108, 0), (126, 0), (144, 0)]),
    rule(RIGHT, RIGHT, [(162, 0), (162, 18), (162, 36)]),
    rule(LEFT, LEFT, [(216, 0), (216, 18), (216, 36)]),
    // Isolated tile.
    rule(0, 0, [(162, 54), (180, 54), (198, 54)]),
];

/// Normalised framing type of the CENTRE tile: stone variants frame as stone,
/// a few aliases for legacy ids (`WorldGen.cs:83017-83024`; `tileStone` at `:82925-82928`).
/// Beware: the 668→0 / 697→51 aliases apply to `num` only — neighbours are
/// normalised by [`neighbour`], not by this (B08).
#[inline]
fn framing_type(kind: u16) -> u16 {
    if td::TILE_STONE.has(kind) {
        1
    } else if kind == 668 {
        0
    } else if kind == 697 {
        51
    } else {
        kind
    }
}

/// `-1` when the tile is not active, otherwise its framing type. C# collects
/// a neighbour as `Main.tileStone[type] ? 1 : type` (`WorldGen.cs:82951`,
/// `:82959`, `:82967`, `:82975`, `:82983-82995`) — it folds only the stone
/// set, never the 668→0 / 697→51 aliases the centre `num` gets at
/// `:83017-83024`, so an adjacent 668/697 keeps its raw id (B08).
#[inline]
fn neighbour(t: &Tile) -> i32 {
    if t.active() {
        if td::TILE_STONE.has(t.kind) {
            1
        } else {
            t.kind as i32
        }
    } else {
        -1
    }
}

/// The partner of a team block in `Main.tileMerge` (`Main.SetupTileMerge`,
/// `Main.cs:3817-3836`, pairs at `:3830-3835`). This is the whole relation that
/// `TileMergeAttempt(num, Main.tileMerge[num], …)` (`WorldGen.cs:84905`) reads.
/// The generated `td::merges` now carries the same six pairs; this helper
/// re-applies them at the C# position because `merge_after_premerge` keeps
/// them out of the early directed pass.
#[inline]
fn tile_merge_partner(kind: u16) -> Option<u16> {
    Some(match kind {
        426 => 727,
        430 => 728,
        431 => 729,
        432 => 730,
        433 => 731,
        434 => 732,
        727 => 426,
        728 => 430,
        729 => 431,
        730 => 432,
        731 => 433,
        732 => 434,
        _ => return None,
    })
}

// ---------------------------------------------------------------- grass
// `WorldGen.TileFrameCosmetic`'s grass family (WorldGen.cs:82899-86347). Grass
// frames *against* its base dirt instead of merging with it: the base
// neighbours are marked `-2` (WorldGen.cs:84891) and five override chains
// translate the resulting type/`-1`/`-2` pattern into the transition
// rectangles, so the green edge wraps steps and blends into the dirt mass
// instead of ending in a hard rim.

/// The eight neighbour slots of `TileFrameCosmetic`, mirroring the `ref int`
/// arguments of the original: the neighbour's framing type, `-1` once a slot
/// became "open" (`TileMergeAttemptWeird`, WorldGen.cs:83699) and `-2` for the
/// base material after the dirt marker (WorldGen.cs:84891).
#[derive(Clone, Copy)]
struct Nb {
    up: i32,
    down: i32,
    left: i32,
    right: i32,
    ul: i32,
    ur: i32,
    dl: i32,
    dr: i32,
}

impl Nb {
    fn slots(&mut self) -> [&mut i32; 8] {
        [
            &mut self.up,
            &mut self.down,
            &mut self.left,
            &mut self.right,
            &mut self.ul,
            &mut self.ur,
            &mut self.dl,
            &mut self.dr,
        ]
    }

    fn sides(&mut self) -> [&mut i32; 4] {
        [&mut self.up, &mut self.down, &mut self.left, &mut self.right]
    }
}

/// `WorldGen.GetTileMergeCulling` + `TileMergeCullCache.Cull`
/// (`WorldGen.cs:86349-86367`, `:3969-4022`): with echo blocks HIDDEN
/// (`!Main.ShouldShowInvisibleBlocksAndWalls()`, `:86351-86354`), a neighbour
/// whose `invisibleBlock()` differs from the centre's is dropped from the
/// merge slots (`-1`), so an echo-hidden block never merges with a visible
/// one. `show_invisible` stands in for `Main.ShouldShowInvisibleBlocksAndWalls`:
/// when true the C# returns the default cache and `Cull` is a no-op (c3021).
/// `Cull` assigns `-1` unconditionally (`:3987-4021`), so a `-2` base-material
/// marker is culled too (c3022). The port stores the Echo bit in the world
/// extras byte (`World::invisible_block`); an out-of-bounds/null neighbour is
/// never culled (`tileTopCache != null`).
fn cull_invisible_slots(
    n: &mut [i32; 8],
    world: &World,
    x: i32,
    y: i32,
    show_invisible: bool,
) {
    if show_invisible {
        return;
    }
    /// `up, down, left, right, upLeft, upRight, downLeft, downRight`.
    const OFFSETS: [(i32, i32); 8] = [
        (0, -1),
        (0, 1),
        (-1, 0),
        (1, 0),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    let centre = world.invisible_block(x, y);
    for (slot, (dx, dy)) in n.iter_mut().zip(OFFSETS) {
        let (nx, ny) = (x + dx, y + dy);
        if nx < 0 || ny < 0 || nx >= world.width || ny >= world.height {
            continue;
        }
        if world.invisible_block(nx, ny) != centre {
            *slot = -1;
        }
    }
}

/// `TileMergeAttempt(myType, lookfor, ref …)` — the eight-slot int overload
/// (WorldGen.cs:82544): every slot equal to `lookfor` becomes `myType`.
fn merge_eq(n: &mut Nb, my: i32, lookfor: i32) {
    for v in n.slots() {
        if *v == lookfor {
            *v = my;
        }
    }
}

/// The `bool[] lookfor` overloads (WorldGen.cs:82580): every active slot in
/// the set becomes `myType`.
fn merge_set(n: &mut Nb, my: i32, lookfor: impl Fn(u16) -> bool) {
    for v in n.slots() {
        if *v > -1 && lookfor(*v as u16) {
            *v = my;
        }
    }
}

/// The grass-family gate of `TileFrameCosmetic` (WorldGen.cs:83695-83696).
fn is_grass_family(num: u16) -> bool {
    matches!(num, 2 | 23 | 661 | 662 | 60 | 477 | 492 | 70 | 109 | 199)
        || td::TILE_MOSS.has(num)
        || td::SET_NEEDS_GRASS_FRAMING.has(num)
        || td::SET_TILE_MOSS_BRICK.has(num)
}

/// The `exclude` argument of the `TileMergeAttempt` overloads
/// (`WorldGen.cs:82616-82686`). The generated `td::merges` relation resolves
/// only `lookfor` (`tools/GenTileData/Program.cs:368`), so every excluded id
/// must be filtered here: without it IceBlock 161 folds SnowBlock 147 before
/// the `-2` transition arms below can ever match, so those blend arms went
/// dead (a16-fr3-1). (Cobweb 51's `Main.tileNoAttach` exclude moved to the
/// late arm in `generic_merge_chain` with the rest of `:83579`, c3025.)
#[inline]
fn merge_excluded(me: i32, other: i32) -> bool {
    let (me, other) = (me as u16, other as u16);
    match me {
        // `TileMergeAttempt(num, Main.tileBrick, TileID.Sets.DontMergeWithSnow)`
        // — `WorldGen.cs:83029`; `TileID.cs:193` = {161, 200, 163, 164, 224,
        // 170, 738}.
        147 => matches!(other, 161 | 200 | 163 | 164 | 224 | 170 | 738),
        // `TileMergeAttempt(num, Main.tileBrick, TileID.Sets.Snow)`
        // — `WorldGen.cs:83035`, `:83041`; `TileID.cs:291` = {147}.
        161 | 163 | 164 | 200 | 738 => other == 147,
        // `TileMergeAttempt(num, Main.tileBrick, TileID.Sets.IcesSnow)`
        // — `WorldGen.cs:83038`; `TileID.cs:297`.
        162 => matches!(other, 161 | 200 | 163 | 164 | 147),
        // `TileMergeAttempt(num, Main.tileBrick, 53)` — `WorldGen.cs:83044`.
        747 => other == 53,
        // `TileMergeAttempt(num, Main.tileBrick, TileID.Sets.Mud)`
        // — `WorldGen.cs:83055`; `TileID.cs:287` = {59}. The mud base must
        // survive so the grass chains can compare against it.
        60 | 70 | 661 | 662 => other == 59,
        // `TileMergeAttempt(num, Main.tileBrick, TileID.Sets.Ash)`
        // — `WorldGen.cs:83058`; `TileID.cs:289` = {57}.
        633 => other == 57,
        // The 4-ref (side-only) calls of the later switch land in `td::merges`
        // with the wrong arity, so they are kept out of the eight-slot directed
        // pass and re-applied by hand: `WorldGen.cs:83497` (59 <- JungleSpecial
        // frametest), `:83500` (59 <- Dirt frametest above the rock layer) and
        // `:83504` (59 <- Dirt 4-ref sides below the rock layer) in the `59`
        // arm of `generic_merge_chain`; `:83508` (211 <- 60) in that arm's
        // `211` case; `:83516` (60 <- 211) in `grass_frame_of`'s `num == 60`
        // side fold. The generator skips literal-myType calls whose id differs
        // from the active `case` (`:83508`/`:83516`), so the spurious `59 -> 211`
        // row is gone; only `:83504`'s Dirt sides still need excluding here.
        59 => matches!(other, 0 | 668),
        _ => false,
    }
}

/// Pairs `td::merges` carries from `TileMergeAttempt` calls the C# issues
/// AFTER the pre-merge/half-brick block (`WorldGen.cs:83194-83205`, where a
/// half-brick blanks left/right unless the slot equals `num`): the Dirt arm
/// `TileMergeAttempt(0, 191)` (`:83371`), the per-type switch pairs
/// `196 <- 460` / `460 <- 196` (`:83523`, `:83527`), cobweb 51's
/// `TileMergeAttempt(num, TileID.Sets.AllTiles, Main.tileNoAttach)` (`:83579`)
/// and wood 191's `TileMergeAttempt(num, TileID.Sets.Dirt)` (`:83586`). The
/// directed pass in [`merge_slots`] must not fold these before the block, or
/// a half-brick loses its open side; [`generic_merge_chain`] re-applies them
/// at the C# position (c3025).
#[inline]
fn merge_after_premerge(me: i32, other: i32) -> bool {
    match me {
        // `:83371` — `TileMergeAttempt(0, 191)` in the Dirt arm (`:83369-83371`).
        0 => other == 191,
        // `:83579` — case 51, every non-`tileNoAttach` neighbour.
        51 => true,
        // `:83586` — case 191, `TileID.Sets.Dirt` = {0, 668} (`TileID.cs:285`).
        191 => matches!(other, 0 | 668),
        // `:83523` — case 196, `TileMergeAttempt(num, 460)`.
        196 => other == 460,
        // `:83527` — case 460, `TileMergeAttempt(num, 196)`.
        460 => other == 196,
        // `:84905` — `TileMergeAttempt(num, Main.tileMerge[num], …)`: the six
        // team-block pairs of `Main.SetupTileMerge` (`Main.cs:3830-3835`) are
        // in `td::merges`; `tile_merge_partner` re-applies them at the C#
        // position (after the pre-merge block), so the directed pass skips them.
        426 | 430 | 431 | 432 | 433 | 434 | 727 | 728 | 729 | 730 | 731 | 732 => true,
        _ => false,
    }
}

/// The `-2` side/corner transition tables of `TileFrameCosmetic`
/// (WorldGen.cs:84930-85753): translate the base-material marker (`-2`) into
/// the blended transition rectangles. The grass family and the non-grass
/// `tileMergeDirt`/`ChecksForMerge` path share this table — in the C# it is one
/// block reached by both (the gate is `tileMergeDirt || ChecksForMerge`).
/// `variant` is `num6`; the caller supplies the rolled/read `frameNumber`
/// (grass) or the large-frame override (generic).
fn transition_frame_of(num: i32, variant: usize, n: &Nb) -> Option<(i16, i16)> {
    let v = variant as i16;
    let v18 = v * 18;
    let v36 = v * 36;
    let (up, down, left, right) = (n.up, n.down, n.left, n.right);
    let (ul, ur, dl, dr) = (n.ul, n.ur, n.dl, n.dr);
    if up != -1 && down != -1 && left != -1 && right != -1 {
        // The `-2` side/corner tables (WorldGen.cs:84930-85309).
        if up == -2 && down == num && left == num && right == num {
            Some((144 + v18, 108))
        } else if up == num && down == -2 && left == num && right == num {
            Some((144 + v18, 90))
        } else if up == num && down == num && left == -2 && right == num {
            Some((162, 126 + v18))
        } else if up == num && down == num && left == num && right == -2 {
            Some((144, 126 + v18))
        } else if up == -2 && down == num && left == -2 && right == num {
            Some((36, 90 + v36))
        } else if up == -2 && down == num && left == num && right == -2 {
            Some((54, 90 + v36))
        } else if up == num && down == -2 && left == -2 && right == num {
            Some((36, 108 + v36))
        } else if up == num && down == -2 && left == num && right == -2 {
            Some((54, 108 + v36))
        } else if up == num && down == num && left == -2 && right == -2 {
            Some((180, 126 + v18))
        } else if up == -2 && down == -2 && left == num && right == num {
            Some((144 + v18, 180))
        } else if up == -2 && down == num && left == -2 && right == -2 {
            Some((198, 90 + v18))
        } else if up == num && down == -2 && left == -2 && right == -2 {
            Some((198, 144 + v18))
        } else if up == -2 && down == -2 && left == num && right == -2 {
            Some((216, 144 + v18))
        } else if up == -2 && down == -2 && left == -2 && right == num {
            Some((216, 90 + v18))
        } else if up == -2 && down == -2 && left == -2 && right == -2 {
            Some((108 + v18, 198))
        } else if up == num && down == num && left == num && right == num {
            // Base corners (WorldGen.cs:85234-85309): four independent `if`s,
            // each overwriting the previous rectangle.
            let mut r = None;
            if ul == -2 {
                r = Some((18, 108 + v36));
            }
            if ur == -2 {
                r = Some((0, 108 + v36));
            }
            if dl == -2 {
                r = Some((18, 90 + v36));
            }
            if dr == -2 {
                r = Some((0, 90 + v36));
            }
            r
        } else {
            None
        }
    } else {
        // One or more open sides (WorldGen.cs:85391-85752).
        let open = if up != -1 && down != -1 && left == -1 && right == num {
            if up == -2 && down == num {
                Some((72, 144 + v18))
            } else if down == -2 && up == num {
                Some((72, 90 + v18))
            } else {
                None
            }
        } else if up != -1 && down != -1 && left == num && right == -1 {
            if up == -2 && down == num {
                Some((90, 144 + v18))
            } else if down == -2 && up == num {
                Some((90, 90 + v18))
            } else {
                None
            }
        } else if up == -1 && down == num && left != -1 && right != -1 {
            if left == -2 && right == num {
                Some((v18, 198))
            } else if right == -2 && left == num {
                Some((54 + v18, 198))
            } else {
                None
            }
        } else if up == num && down == -1 && left != -1 && right != -1 {
            if left == -2 && right == num {
                Some((v18, 216))
            } else if right == -2 && left == num {
                Some((54 + v18, 216))
            } else {
                None
            }
        } else if up != -1 && down != -1 && left == -1 && right == -1 {
            if up == -2 && down == -2 {
                Some((108, 216 + v18))
            } else if up == -2 {
                Some((126, 144 + v18))
            } else if down == -2 {
                Some((126, 90 + v18))
            } else {
                None
            }
        } else if up == -1 && down == -1 && left != -1 && right != -1 {
            if left == -2 && right == -2 {
                Some((162 + v18, 198))
            } else if left == -2 {
                Some((v18, 252))
            } else if right == -2 {
                Some((54 + v18, 252))
            } else {
                None
            }
        } else if up == -2 && down == -1 && left == -1 && right == -1 {
            Some((108, 144 + v18))
        } else if up == -1 && down == -2 && left == -1 && right == -1 {
            Some((108, 90 + v18))
        } else if up == -1 && down == -1 && left == -2 && right == -1 {
            Some((v18, 234))
        } else if up == -1 && down == -1 && left == -1 && right == -2 {
            Some((54 + v18, 234))
        } else {
            None
        };
        if open.is_some() {
            open
        } else if !matches!(num, 2 | 23 | 60 | 70 | 109 | 199 | 477 | 492 | 633 | 661 | 662) {
            // The non-grass arm (WorldGen.cs:85312-85390) — moss and moss
            // brick land here.
            if up == -1 && down == -2 && left == num && right == num {
                Some((234 + v18, 0))
            } else if up == -2 && down == -1 && left == num && right == num {
                Some((234 + v18, 18))
            } else if up == num && down == num && left == -1 && right == -2 {
                Some((234 + v18, 36))
            } else if up == num && down == num && left == -2 && right == -1 {
                Some((234 + v18, 54))
            } else {
                None
            }
        } else {
            None
        }
    }
}

/// The full grass-family framing: merge preparation, the five override chains,
/// the `-2` marker, the `-1`/`-2` merge tables and the generic chain fallback.
/// `n` carries the raw framing types of the eight neighbours (`-1` when
/// inactive), with the side slots slope-adjusted like the original
/// (WorldGen.cs:82949-83016).
fn grass_frame_of(x: i32, y: i32, num: i32, variant: usize, n: &mut Nb) -> (i16, i16) {
    // `TileMergeAttempt(0, TileID.Sets.Dirt, …)` (WorldGen.cs:83025): every
    // dirt-family neighbour counts as plain dirt before the type logic.
    merge_set(n, 0, |v| td::SET_DIRT.has(v));
    // Per-type pre-merges of the big `switch (num)` (`WorldGen.cs:83516`):
    // only jungle grass has a case among the grass ids, and it is the 4-ref
    // (side-only) overload — a 211 neighbour on a SIDE becomes the mud base
    // 59; the corners stay untouched (a16-fr1-1).
    if num == 60 {
        for v in n.sides() {
            if *v == 211 {
                *v = 59;
            }
        }
    }
    // Moss/brick vs dirt (WorldGen.cs:83642-83645; the dirt/stone arms concern
    // other tiles and stay in the generic path).
    if td::TILE_MOSS.has(num as u16) || td::SET_TILE_MOSS_BRICK.has(num as u16) {
        merge_set(n, num, |v| td::SET_DIRT.has(v));
    }
    // Grass spreads over ore and ore over grass (WorldGen.cs:83654-83661).
    if td::SET_GRASS.has(num as u16) {
        merge_set(n, num, |v| td::SET_ORE.has(v));
    }
    // WorldGen.cs:83699: every non-solid neighbour becomes "open".
    for v in n.slots() {
        if *v > -1 && *v != num && !td::TILE_SOLID.has(*v as u16) {
            *v = -1;
        }
    }
    // The base material: `TileID.Sets.NeedsGrassFramingDirt` (WorldGen.cs:83700),
    // with the mud/moss/brick overrides and the grass↔corrupt-grass unification.
    let mut base = td::GRASS_DIRT[num as usize] as i32;
    if matches!(num, 60 | 70 | 661 | 662) {
        base = 59;
    } else if td::TILE_MOSS.has(num as u16) {
        base = 1;
    } else if td::SET_TILE_MOSS_BRICK.has(num as u16) {
        base = 38;
    } else if matches!(num, 2 | 477) {
        merge_eq(n, base, 23);
    } else if num == 23 {
        merge_eq(n, base, 2);
    }

    // The `frameNumber` variant — the stored `Tile.bTileHeader2` bits 4-5
    // (`Tile.cs:464-470`), rolled from `genRand.Next(0, 3)` at reset events
    // (`WorldGen.cs:83214-83223`); here the caller supplies it.
    //
    // The C# grass/generic chains switch on `num6` with `case 0`, `case 1`,
    // `default` (`WorldGen.cs:83731-83745` etc.), so a stored 3 renders the
    // third column exactly like 2. The three-column `RULES` arrays and the
    // `[18, 36, 54]` fallback are indexed by this value directly, so clamp it
    // here or a raw 3 panics; the generic path clamps with `.min(2)` (F10).
    let variant = variant.min(2);
    let v = variant as i16;
    let v18 = v * 18;
    let v36 = v * 36;
    let v54 = v * 54;
    let (up, down, left, right) = (n.up, n.down, n.left, n.right);
    let (ul, ur, dl, dr) = (n.ul, n.ur, n.dl, n.dr);
    let in_base = |v: i32| v == num || v == base;

    // Override chain A (WorldGen.cs:83727-84332).
    let mut rect = if up != num && up != base && (down == num || down == base) {
        // Top edge: the green line overhangs the exposed side.
        if left == base && right == num {
            Some((v18, 198))
        } else if left == num && right == base {
            Some((54 + v18, 198))
        } else {
            None
        }
    } else if down != num && down != base && (up == num || up == base) {
        // Bottom edge.
        if left == base && right == num {
            Some((v18, 216))
        } else if left == num && right == base {
            Some((54 + v18, 216))
        } else {
            None
        }
    } else if left != num && left != base && (right == num || right == base) {
        // Left edge. The original's second branch (WorldGen.cs:83825) repeats
        // the first condition verbatim and is unreachable; only the
        // dirt-above/grass-below case ever frames here.
        if up == base && down == num {
            Some((72, 144 + v18))
        } else {
            None
        }
    } else if right != num && right != base && (left == num || left == base) {
        // Right edge; the second condition is `down == num && right == up`
        // verbatim (WorldGen.cs:83864).
        if up == base && down == num {
            Some((90, 144 + v18))
        } else if down == num && right == up {
            Some((90, 90 + v18))
        } else {
            None
        }
    } else if up == num && down == num && left == num && right == num {
        // Interior grass.
        if ul != num && ur != num && dl != num && dr != num {
            if dr == base {
                Some((108 + v18, 324))
            } else if ur == base {
                Some((108 + v18, 342))
            } else if dl == base {
                Some((108 + v18, 360))
            } else if ul == base {
                Some((108 + v18, 378))
            } else {
                Some((144 + v54, 234))
            }
        } else if ul != num && dr != num {
            Some((36 + v18, 306))
        } else if ur != num && dl != num {
            Some((90 + v18, 306))
        } else if ul != num && ur == num && dl == num && dr == num {
            Some((54, 108 + v36))
        } else if ul == num && ur != num && dl == num && dr == num {
            Some((36, 108 + v36))
        } else if ul == num && ur == num && dl != num && dr == num {
            Some((54, 90 + v36))
        } else if ul == num && ur == num && dl == num && dr != num {
            Some((36, 90 + v36))
        } else {
            None
        }
    } else if up == num && down == base && left == num && right == num && ul == -1 && ur == -1 {
        Some((108 + v18, 18))
    } else if up == base && down == num && left == num && right == num && dl == -1 && dr == -1 {
        Some((108 + v18, 36))
    } else if up == num && down == num && left == base && right == num && ur == -1 && dr == -1 {
        Some((198, v18))
    } else if up == num && down == num && left == num && right == base && ul == -1 && dl == -1 {
        Some((180, v18))
    } else if up == num && down == base && left == num && right == num {
        if ur != -1 {
            Some((54, 108 + v36))
        } else if ul != -1 {
            Some((36, 108 + v36))
        } else {
            None
        }
    } else if up == base && down == num && left == num && right == num {
        if dr != -1 {
            Some((54, 90 + v36))
        } else if dl != -1 {
            Some((36, 90 + v36))
        } else {
            None
        }
    } else if up == num && down == num && left == num && right == base {
        if ul != -1 {
            Some((54, 90 + v36))
        } else if dl != -1 {
            Some((54, 108 + v36))
        } else {
            None
        }
    } else if up == num && down == num && left == base && right == num {
        if ur != -1 {
            Some((36, 90 + v36))
        } else if dr != -1 {
            Some((36, 108 + v36))
        } else {
            None
        }
    } else if (up == base && down == num && left == num && right == num)
        || (up == num && down == base && left == num && right == num)
        || (up == num && down == num && left == base && right == num)
        || (up == num && down == num && left == num && right == base)
    {
        // Exactly one base side, the rest grass (WorldGen.cs:84315).
        Some((18 + v18, 18))
    } else {
        None
    };

    // Override chain B (WorldGen.cs:84333-84407): an independent `if`; a miss
    // leaves the previous rectangle untouched.
    if in_base(up) && in_base(down) && in_base(left) && in_base(right) {
        let b = if ul != num && ul != base && in_base(ur) && in_base(dl) && in_base(dr) {
            Some((54, 108 + v36))
        } else if ur != num && ur != base && in_base(ul) && in_base(dl) && in_base(dr) {
            Some((36, 108 + v36))
        } else if dl != num && dl != base && in_base(ul) && in_base(ur) && in_base(dr) {
            Some((54, 90 + v36))
        } else if dr != num && dr != base && in_base(ul) && in_base(ur) && in_base(dl) {
            Some((36, 90 + v36))
        } else {
            None
        };
        if b.is_some() {
            rect = b;
        }
    }

    // Override chain C (WorldGen.cs:84408-84695): an unconditional `if` in the
    // original — a match replaces any earlier rectangle.
    {
        let c = if up != base && up != num && down == num && left != base && left != num
            && right == num
            && dr != base
            && dr != num
        {
            Some((90 + v18, 270))
        } else if up != base
            && up != num
            && down == num
            && left == num
            && right != base
            && right != num
            && dl != base
            && dl != num
        {
            Some((144 + v18, 270))
        } else if down != base
            && down != num
            && up == num
            && left != base
            && left != num
            && right == num
            && ur != base
            && ur != num
        {
            Some((90 + v18, 288))
        } else if down != base
            && down != num
            && up == num
            && left == num
            && right != base
            && right != num
            && ul != base
            && ul != num
        {
            Some((144 + v18, 288))
        } else if up != num
            && up != base
            && down == num
            && left == num
            && right == num
            && dl != num
            && dl != base
            && dr != num
            && dr != base
        {
            Some((144 + v54, 216))
        } else if down != num
            && down != base
            && up == num
            && left == num
            && right == num
            && ul != num
            && ul != base
            && ur != num
            && ur != base
        {
            Some((144 + v54, 252))
        } else if left != num
            && left != base
            && down == num
            && up == num
            && right == num
            && ur != num
            && ur != base
            && dr != num
            && dr != base
        {
            Some((126 + v54, 234))
        } else if right != num
            && right != base
            && down == num
            && up == num
            && left == num
            && ul != num
            && ul != base
            && dl != num
            && dl != base
        {
            Some((162 + v54, 234))
        } else if up != base
            && up != num
            && in_base(down)
            && left == base
            && right == base
        {
            Some((36 + v18, 270))
        } else if down != base
            && down != num
            && in_base(up)
            && left == base
            && right == base
        {
            Some((36 + v18, 288))
        } else if left != base
            && left != num
            && in_base(right)
            && up == base
            && down == base
        {
            Some((0, 270 + v18))
        } else if right != base
            && right != num
            && in_base(left)
            && up == base
            && down == base
        {
            Some((18, 270 + v18))
        } else if up == num && down == base && left == base && right == base {
            Some((198 + v18, 288))
        } else if up == base && down == num && left == base && right == base {
            Some((198 + v18, 270))
        } else if up == base && down == base && left == num && right == base {
            Some((198 + v18, 306))
        } else if up == base && down == base && left == base && right == num {
            Some((144 + v18, 306))
        } else {
            None
        };
        if c.is_some() {
            rect = c;
        }
    }

    // Override chain D (WorldGen.cs:84696-84851): three grass sides, one open,
    // with a base corner — also an unconditional `if`.
    {
        let d = if up != num && up != base && down == num && left == num && right == num {
            if in_base(dl) && !in_base(dr) {
                Some((v18, 324))
            } else if in_base(dr) && !in_base(dl) {
                Some((54 + v18, 324))
            } else {
                None
            }
        } else if down != num && down != base && up == num && left == num && right == num {
            if in_base(ul) && !in_base(ur) {
                Some((v18, 342))
            } else if in_base(ur) && !in_base(ul) {
                Some((54 + v18, 342))
            } else {
                None
            }
        } else if left != num && left != base && up == num && down == num && right == num {
            if in_base(ur) && !in_base(dr) {
                Some((54 + v18, 360))
            } else if in_base(dr) && !in_base(ur) {
                Some((v18, 360))
            } else {
                None
            }
        } else if right != num && right != base && up == num && down == num && left == num {
            if in_base(ul) && !in_base(dl) {
                Some((v18, 378))
            } else if in_base(dl) && !in_base(ul) {
                Some((54 + v18, 378))
            } else {
                None
            }
        } else {
            None
        };
        if d.is_some() {
            rect = d;
        }
    }

    // Override chain E (WorldGen.cs:84852-84890): the mowed-grass checkerboard.
    if in_base(up) && in_base(down) && in_base(left) && in_base(right)
        && ul != -1 && ur != -1 && dl != -1 && dr != -1
    {
        rect = if (x + y) % 2 == 1 {
            Some((108 + v18, 198))
        } else {
            Some((18 + v18, 18))
        };
    }

    // WorldGen.cs:84891-84902: mark the base material as `-2` before the
    // generic merge, so the tables below can tell "base" from "another solid".
    if base >= 0 && td::SET_DIRT.has(base as u16) {
        merge_set(n, -2, |v| td::SET_DIRT.has(v));
    } else if base >= 0 && td::SET_MUD.has(base as u16) {
        merge_set(n, -2, |v| td::SET_MUD.has(v));
    } else {
        merge_eq(n, -2, base);
    }
    // `TileMergeAttempt(num, Main.tileMerge[num], …)` (WorldGen.cs:84905):
    // `Main.SetupTileMerge` only fills the six team-block pairs (B05).
    if let Some(partner) = tile_merge_partner(num as u16) {
        merge_set(n, num, |v| v == partner);
    }

    if rect.is_none()
        && (td::TILE_MERGE_DIRT.has(num as u16) || td::SET_CHECKS_FOR_MERGE.has(num as u16))
    {
        // WorldGen.cs:84906-84929: `flag7` is already true for the grass
        // family, so the second Weird merge is skipped; every remaining side
        // that is not the grass itself becomes "open".
        for v in n.sides() {
            if *v > -1 && *v != num {
                *v = -1;
            }
        }
        // The `-2` side/corner tables and the open-side arm live in
        // [`transition_frame_of`], shared with the generic (non-grass) path.
        if let Some(t) = transition_frame_of(num, variant, &*n) {
            rect = Some(t);
        }
    }

    // WorldGen.cs:85901-86295. `TileID.Sets.HasSlopeFrames` (WorldGen.cs:85756)
    // has no grass-family member — their slope look comes from the slope draw
    // path — so the slope-frame block is not ported here.
    if rect.is_none() {
        // WorldGen.cs:85909-85913: for the grass family the base `-2` slots
        // rejoin the mass before the generic chain runs.
        if matches!(num, 2 | 23 | 60 | 70 | 109 | 199 | 477 | 492 | 633 | 661 | 662)
            || td::TILE_MOSS.has(num as u16)
            || td::SET_TILE_MOSS_BRICK.has(num as u16)
        {
            merge_eq(n, num, -2);
        }
        // The generic chain (WorldGen.cs:85914-86295) with `-1` = open.
        let mut mask = 0u8;
        for (i, bit) in [
            UP, DOWN, LEFT, RIGHT, UP_LEFT, UP_RIGHT, DOWN_LEFT, DOWN_RIGHT,
        ]
        .iter()
        .enumerate()
        {
            if *n.slots()[i] == num {
                mask |= *bit;
            }
        }
        for r in RULES.iter() {
            if mask & r.need == r.want {
                rect = Some(r.frames[variant]);
                break;
            }
        }
        // WorldGen.cs:86278-86294: the interior fallback.
        if rect.is_none() {
            rect = Some(([18, 36, 54][variant], 18));
        }
    }
    let (fx, fy) = rect.expect("grass framing always resolves");
    // WorldGen.cs:86296-86303 shifts the fourth large-frame row down 90 px;
    // no grass-family tile uses `tileLargeFrames` and the `frameNumber`
    // stand-in only yields 0..=2, so the shift cannot trigger.
    (fx, fy)
}

// ------------------------------------------------- SelfFrame8Way (gemspark)
// `Framing.SelfFrame8Way` (Framing.cs:193-324): the gemspark blocks (255-268),
// the crystal block (385) and the silly balloons (446-448) frame against
// same-group neighbours through `WillItBlend` — the 255-268 switch arm of
// `TileFrameCosmetic` (WorldGen.cs:86330-86344), also reached by the
// `case 385/446/447/448: break` + `goto case 255` fallthrough
// (WorldGen.cs:82918-82922, :86329).

/// `Framing.blockStyleLookup` (`Framing.cs:92-98`): which sides a block
/// presents, by `Tile.blockType()` — 0 full, 1 half brick, 2..5 slope+1.
/// Fields are `(top, bottom, left, right)`.
static BLOCK_STYLES: [(bool, bool, bool, bool); 6] = [
    (true, true, true, true),
    (false, true, true, true),
    (false, true, true, false),
    (false, true, false, true),
    (true, false, true, false),
    (true, false, false, true),
];

/// `Tile.blockType()` (`Tile.cs:202-214`) + `Framing.FindBlockStyle`
/// (`Framing.cs:141-144`). A neighbour that fails the blend/present-side
/// test contributes the all-false style instead (the C# `Clear()`s the
/// slot — Framing.cs:214/231/248/265); the caller models that with `None`.
#[inline]
fn find_block_style(t: &Tile) -> (bool, bool, bool, bool) {
    let bt = if t.half_brick() {
        1
    } else {
        let s = t.slope();
        if s > 0 { s as usize + 1 } else { 0 }
    };
    // A06-0033 / `Framing.cs:141-144`: an out-of-range blockType (slope bits
    // 5..7) throws in C# inside `TileFrame`'s try/catch (`WorldGen.cs:82894-
    // 82896`); the port returns the all-false style instead of panicking.
    BLOCK_STYLES.get(bt).copied().unwrap_or((false, false, false, false))
}

/// `Framing.WillItBlend` (`Framing.cs:180-191`): forced-dirt gemspark merges
/// with plain dirt, any two `Main.tileBrick` tiles blend, and equal
/// `TileID.Sets.GemsparkFramingTypes` entries blend — the 0 default makes
/// every non-gemspark pair equal, so ordinary blocks merge with their kind
/// through the style gates alone.
#[inline]
fn will_it_blend(my: u16, other: u16) -> bool {
    if td::SET_FORCED_DIRT_MERGING.has(my) && other == 0 {
        return true;
    }
    if td::TILE_BRICK.has(my) && td::TILE_BRICK.has(other) {
        return true;
    }
    // `Framing.cs:190`: `GemsparkFramingTypes[other] == GemsparkFramingTypes[my]`.
    // The C# would throw on an out-of-range id; the port refuses to panic and
    // treats an unknown id as the 0 default (the old direct index panicked).
    td::SET_GEMSPARK_FRAMING_TYPES
        .get(other as usize)
        .copied()
        .unwrap_or(0)
        == td::SET_GEMSPARK_FRAMING_TYPES
            .get(my as usize)
            .copied()
            .unwrap_or(0)
}

/// The `Framing.Add8WayLookup` rows (`Framing.cs:45-91`), in `(col, row)`
/// cells of the 18 px grid; a single point serves all three variants
/// (`Framing.cs:157-166`). Unlisted masks are `None` in the C# (a null
/// lookup row); every mask the full-block styles can build is listed.
static SELF_FRAME_8WAY: [Option<[(u8, u8); 3]>; 256] = {
    let mut t = [None; 256];
    macro_rules! row3 {
        ($m:expr, $a:expr, $b:expr, $c:expr) => {
            t[$m] = Some([$a, $b, $c]);
        };
    }
    macro_rules! row1 {
        ($m:expr, $p:expr) => {
            t[$m] = Some([$p, $p, $p]);
        };
    }
    row3!(0, (9, 3), (10, 3), (11, 3)); // Framing.cs:45
    row3!(1, (6, 3), (7, 3), (8, 3)); // :46
    row3!(2, (12, 0), (12, 1), (12, 2)); // :47
    row1!(3, (15, 2)); // :48
    row3!(4, (9, 0), (9, 1), (9, 2)); // :49
    row1!(5, (13, 2)); // :50
    row3!(6, (6, 4), (7, 4), (8, 4)); // :51
    row1!(7, (14, 2)); // :52
    row3!(8, (6, 0), (7, 0), (8, 0)); // :53
    row3!(9, (5, 0), (5, 1), (5, 2)); // :54
    row1!(10, (15, 0)); // :55
    row1!(11, (15, 1)); // :56
    row1!(12, (13, 0)); // :57
    row1!(13, (13, 1)); // :58
    row1!(14, (14, 0)); // :59
    row1!(15, (14, 1)); // :60
    row3!(19, (1, 4), (3, 4), (5, 4)); // :61
    row1!(23, (16, 3)); // :62
    row1!(27, (17, 0)); // :63
    row1!(31, (13, 4)); // :64
    row3!(37, (0, 4), (2, 4), (4, 4)); // :65
    row1!(39, (17, 3)); // :66
    row1!(45, (16, 0)); // :67
    row1!(47, (12, 4)); // :68
    row3!(55, (1, 2), (2, 2), (3, 2)); // :69
    row3!(63, (6, 2), (7, 2), (8, 2)); // :70
    row3!(74, (1, 3), (3, 3), (5, 3)); // :71
    row1!(75, (17, 1)); // :72
    row1!(78, (16, 2)); // :73
    row1!(79, (13, 3)); // :74
    row3!(91, (4, 0), (4, 1), (4, 2)); // :75
    row3!(95, (11, 0), (11, 1), (11, 2)); // :76
    row1!(111, (17, 4)); // :77
    row1!(127, (14, 3)); // :78
    row3!(140, (0, 3), (2, 3), (4, 3)); // :79
    row1!(141, (16, 1)); // :80
    row1!(142, (17, 2)); // :81
    row1!(143, (12, 3)); // :82
    row1!(159, (16, 4)); // :83
    row3!(173, (0, 0), (0, 1), (0, 2)); // :84
    row3!(175, (10, 0), (10, 1), (10, 2)); // :85
    row1!(191, (15, 3)); // :86
    row3!(206, (1, 0), (2, 0), (3, 0)); // :87
    row3!(207, (6, 1), (7, 1), (8, 1)); // :88
    row1!(223, (14, 4)); // :89
    row1!(239, (15, 4)); // :90
    row3!(255, (1, 1), (2, 1), (3, 1)); // :91
    t
};

/// The ids routed to `Framing.SelfFrame8Way` (`WorldGen.cs:86330-86344`'s
/// case labels plus the `385/446/447/448` fallthrough at `:82918-82922`).
#[inline]
fn uses_self_frame_8way(kind: u16) -> bool {
    matches!(kind, 255..=268 | 385 | 446..=448)
}

/// `Framing.SelfFrame8Way` with the caller's `frameNumber` variant
/// (the reset roll lives in the pass functions, `Framing.cs:317-320`).
/// Side slots join only when both blocks present the touching side; a
/// corner joins only when both adjacent sides joined AND the corner block
/// presents both facing sides (`Framing.cs:202-316`).
fn self_frame_8way(world: &World, x: i32, y: i32, variant: usize) -> Option<(i16, i16)> {
    let center = world.tile(x, y)?;
    if !center.active() {
        return None; // Framing.cs:195-198
    }
    let style = find_block_style(center);
    let blends = |dx: i32, dy: i32| -> Option<(bool, bool, bool, bool)> {
        let t = world.tile(x + dx, y + dy)?;
        if t.active() && will_it_blend(center.kind, t.kind) {
            Some(find_block_style(t))
        } else {
            None
        }
    };
    let mut mask = 0u8;
    let mut up_s = (false, false, false, false);
    let mut left_s = up_s;
    let mut right_s = up_s;
    let mut down_s = up_s;
    if style.0 {
        if let Some(s) = blends(0, -1) {
            if s.1 {
                mask |= 1;
                up_s = s;
            }
        }
    }
    if style.2 {
        if let Some(s) = blends(-1, 0) {
            if s.3 {
                mask |= 2;
                left_s = s;
            }
        }
    }
    if style.3 {
        if let Some(s) = blends(1, 0) {
            if s.2 {
                mask |= 4;
                right_s = s;
            }
        }
    }
    if style.1 {
        if let Some(s) = blends(0, 1) {
            if s.0 {
                mask |= 8;
                down_s = s;
            }
        }
    }
    if up_s.2 && left_s.0 {
        if let Some(s) = blends(-1, -1) {
            if s.3 && s.1 {
                mask |= 0x10;
            }
        }
    }
    if up_s.3 && right_s.0 {
        if let Some(s) = blends(1, -1) {
            if s.2 && s.1 {
                mask |= 0x20;
            }
        }
    }
    if down_s.2 && left_s.1 {
        if let Some(s) = blends(-1, 1) {
            if s.3 && s.0 {
                mask |= 0x40;
            }
        }
    }
    if down_s.3 && right_s.1 {
        if let Some(s) = blends(1, 1) {
            if s.2 && s.0 {
                mask |= 0x80;
            }
        }
    }
    // Framing.cs:321: `selfFrame8WayLookup[num][frameNumber]`. Sloped/half
    // masks outside the table are null rows in the C#, and a `frameNumber` of
    // 3 indexes the 3-entry row out of range — both throw, and the catch in
    // `WorldGen.TileFrame` (`WorldGen.cs:82894-82896`) swallows it leaving the
    // stored frame untouched; the port returns `None` for the same result
    // (deviation recorded in ANALYSIS.md — gemsparks are never hammered in
    // generated worlds).
    if variant > 2 {
        return None;
    }
    let (col, row) = SELF_FRAME_8WAY[mask as usize]?[variant];
    Some((col as i16 * 18, row as i16 * 18))
}

/// `WorldGen.cs:85756-85900` — the `TileID.Sets.HasSlopeFrames` (421/422)
/// slope-frame arm. It sits between the per-type rectangle chain and the
/// generic `-2`/rule fallback: a solid tile (blockType 0) reads the facing
/// slopes of its four sides, a sloped tile (blockType 2..5, the tile's own
/// slope) reads the two faces its slope exposes. `n` is the merged side and
/// corner slot array (`up, down, left, right, upLeft, upRight, downLeft,
/// downRight`), `slopes` the raw neighbour slopes in the same order (a
/// missing neighbour reads 0; every facing test also requires `n == num`, so
/// the default never matches). `None` for a half brick (blockType 1) and for
/// a blockType-0 tile that produced no rectangle, so the caller falls through
/// to the rule table.
fn slope_frame_rect(
    num: i32,
    n: &[i32; 8],
    block_type: i32,
    slopes: &[u8; 8],
) -> Option<(i16, i16)> {
    let (up, down, left, right) = (n[0], n[1], n[2], n[3]);
    let (up_left, up_right, down_left, down_right) = (n[4], n[5], n[6], n[7]);
    let [up_slope, down_slope, left_slope, right_slope, ul_slope, ur_slope, dl_slope, dr_slope] =
        *slopes;
    if block_type == 0 {
        // `:85760-85763` — the face a merged side must show (`topSlope()` is
        // slope 1 or 2, `leftSlope()` 2 or 4, `rightSlope()` 1 or 3,
        // `bottomSlope()` 3 or 4; `Tile.cs:290-328`).
        let flag8 = up == num && matches!(up_slope, 1 | 2);
        let flag9 = left == num && matches!(left_slope, 2 | 4);
        let flag10 = right == num && matches!(right_slope, 1 | 3);
        let flag11 = down == num && matches!(down_slope, 3 | 4);
        let mut num11 = 0i32;
        let mut num12 = 0i32;
        // `:85766-85813` — three or four faces: the outer-corner cell.
        if (flag8 as i32) + (flag9 as i32) + (flag10 as i32) + (flag11 as i32) > 2 {
            // `:85768-85769` — `tile` here is the UP tile (`:82932`), so both
            // counts read the up neighbour's slope first, then right/down/left.
            let num13 = (up_slope == 1) as i32
                + (right_slope == 1) as i32
                + (down_slope == 4) as i32
                + (left_slope == 4) as i32;
            let num14 = (up_slope == 2) as i32
                + (right_slope == 3) as i32
                + (down_slope == 3) as i32
                + (left_slope == 2) as i32;
            if num13 == num14 {
                num11 = 2;
                num12 = 4;
            } else if num13 > num14 {
                let num15 = up_left == num && ul_slope == 0;
                let flag12 = down_right == num && dr_slope == 0;
                if num15 && flag12 {
                    num12 = 4;
                } else if flag12 {
                    num11 = 6;
                } else {
                    num11 = 7;
                    num12 = 1;
                }
            } else {
                let num16 = up_right == num && ur_slope == 0;
                let flag13 = down_left == num && dl_slope == 0;
                if num16 && flag13 {
                    num12 = 4;
                    num11 = 1;
                } else if flag13 {
                    num11 = 7;
                } else {
                    num11 = 6;
                    num12 = 1;
                }
            }
            return Some(((18 + num11) as i16 * 18, num12 as i16 * 18));
        }
        // `:85815-85839` — one or two faces: the inner-corner cells.
        if flag8 && flag9 && down == num && right == num {
            num12 = 2;
        } else if flag8 && flag10 && down == num && left == num {
            num11 = 1;
            num12 = 2;
        } else if flag10 && flag11 && up == num && left == num {
            num11 = 1;
            num12 = 3;
        } else if flag11 && flag9 && up == num && right == num {
            num12 = 3;
        }
        if num11 != 0 || num12 != 0 {
            return Some(((18 + num11) as i16 * 18, num12 as i16 * 18));
        }
        return None;
    }
    if block_type < 2 {
        // Half brick (blockType 1) has no arm.
        return None;
    }
    // `:85842-85898` — the tile itself is sloped (blockType 2..5): frame the
    // two faces the slope exposes.
    let (mut num17, mut num18, mut num19) = (-1, -1, -1);
    let mut num20 = 0i32;
    let mut num21 = 0i32;
    match block_type {
        2 => {
            // Slope 1: left + down.
            num17 = left;
            num18 = down;
            num19 = down_left;
            num20 += 1;
        }
        3 => {
            // Slope 2: right + down.
            num17 = right;
            num18 = down;
            num19 = down_right;
        }
        4 => {
            // Slope 3: left + up.
            num17 = left;
            num18 = up;
            num19 = up_left;
            num20 += 1;
            num21 += 1;
        }
        5 => {
            // Slope 4: right + up.
            num17 = right;
            num18 = up;
            num19 = up_right;
            num21 += 1;
        }
        _ => {}
    }
    if num != num17 || num != num18 || num != num19 {
        if num == num17 && num == num18 {
            num20 += 2;
        } else if num == num17 {
            num20 += 4;
        } else if num == num18 {
            num20 += 4;
            num21 += 2;
        } else {
            num20 += 2;
            num21 += 2;
        }
    }
    Some(((18 + num20) as i16 * 18, num21 as i16 * 18))
}

/// Computes the frame for one tile. Returns `(frameX, frameY)` in tileset pixels.
///
/// `WorldGen.TileFrame(i, j)` with `resetFrame: false` (`WorldGen.cs:82837-82891`) —
/// the stored `frameNumber` variant is reused. The reset arm (a fresh
/// `genRand.Next(0, 3)` roll, `:83215-83218`) lives in the pass functions
/// ([`frame_world`]/[`reframe_area`]), which store the roll before framing.
pub fn frame_of(world: &World, x: i32, y: i32) -> Option<(i16, i16)> {
    let variant = world.frame_number(world.index(x, y)) as usize;
    frame_of_variant(world, x, y, variant)
}

/// `WorldGen.TileMergeAttempt`: any slot whose type matches becomes `me`.
fn merge<F: Fn(u16) -> bool>(n: &mut [i32; 8], me: i32, pred: F) {
    for v in n.iter_mut() {
        if *v >= 0 && pred(*v as u16) {
            *v = me;
        }
    }
}

/// The eight neighbour slots of [`frame_of_variant`] after the directed merge
/// phase (`WorldGen.cs:83025-83070`), the pre-merge block (`:83071-83209`) and
/// the thorn down-merge (`:83554-83577`). Shared with the
/// `TileMergeAttemptFrametest` probe ([`neighbour_merge_flag`]), which needs
/// the neighbour's slots to know whether its `-2` transition table
/// (`:84930-85753`) would set a merge flag toward the centre.
fn merge_slots(world: &World, x: i32, y: i32, tile: &Tile, me: u16, num: i32) -> [i32; 8] {
    let up_t = world.tile(x, y - 1);
    let down_t = world.tile(x, y + 1);
    let left_t = world.tile(x - 1, y);
    let right_t = world.tile(x + 1, y);
    let ul = world.tile(x - 1, y - 1);
    let ur = world.tile(x + 1, y - 1);
    let dl = world.tile(x - 1, y + 1);
    let dr = world.tile(x + 1, y + 1);

    let slope = tile.slope();
    let mut up = up_t.map_or(-1, neighbour);
    let mut down = down_t.map_or(-1, neighbour);
    let mut left = left_t.map_or(-1, neighbour);
    let mut right = right_t.map_or(-1, neighbour);

    // Sloped neighbours do not contribute their open side.
    if let Some(t) = left_t {
        if t.slope() == 1 || t.slope() == 3 {
            left = -1;
        }
    }
    if let Some(t) = right_t {
        if t.slope() == 2 || t.slope() == 4 {
            right = -1;
        }
    }
    if let Some(t) = up_t {
        if t.slope() == 3 || t.slope() == 4 {
            up = -1;
        }
    }
    if let Some(t) = down_t {
        if t.slope() == 1 || t.slope() == 2 {
            down = -1;
        }
    }
    // The tile's own slope hides two of its sides.
    match slope {
        1 => {
            up = -1;
            right = -1;
        }
        2 => {
            up = -1;
            left = -1;
        }
        3 => {
            down = -1;
            right = -1;
        }
        4 => {
            down = -1;
            left = -1;
        }
        _ => {}
    }

    // B1-ORDER: `WorldGen.TileFrameCosmetic` runs the early directed merges
    // (`TileMergeAttempt(0, Dirt)` at :83025 and the brick/pile switch at
    // :83026-83070) BEFORE the pre-merge block below; this port compresses
    // those per-type calls into the generated directed-pair table (`td::merges`).
    // The blend-all/dirt/forced families stay after the block, exactly as the
    // C# orders :83242+ after :83071-83209. The only order-sensitive arm is the
    // half-brick own-side test at :83194-83205: half-brick 147 next to full 38
    // must already read `left == 147` (C# case 147 folds the brick), not the raw
    // 38. The directed phase runs for EVERY tile, grass included: the C#
    // pre-merge (`TileMergeAttempt(num, Main.tileBrick, …)`, `WorldGen.cs:83047`)
    // has no grass gate, and every grass id is `Main.tileBrick` (`merges(2,1)`,
    // `merges(2,38)`, `merges(2,59)`, …), so grass enters `grass_frame_of` with
    // the folded slots exactly like the C# grass chains (a16-fr1-1). The
    // per-call `exclude` sets the generator cannot carry are applied by
    // `merge_excluded` (a16-fr3-1); the calls the C# issues AFTER :83194-83205
    // stay out of this phase via `merge_after_premerge` and are re-applied in
    // `generic_merge_chain` (c3025).
    let mut dir = [
        up,
        down,
        left,
        right,
        ul.map_or(-1, neighbour),
        ur.map_or(-1, neighbour),
        dl.map_or(-1, neighbour),
        dr.map_or(-1, neighbour),
    ];
    for v in dir.iter_mut() {
        if *v >= 0
            && *v != num
            && td::merges(me, *v as u16)
            && !merge_excluded(num, *v)
            && !merge_after_premerge(num, *v)
        {
            *v = num;
        }
    }
    up = dir[0];
    down = dir[1];
    left = dir[2];
    right = dir[3];

    // `WorldGen.cs:83071-83209` — the pre-merge block that runs after the
    // directed phase and before the per-type/grass switches. It operates on the
    // neighbour kinds and their stored frame rows / slope / half-brick flags,
    // changing only the four side slots. Ported in the same order as the C#;
    // the `num` here is the normalised framing type (`Main.tileStone[num]`
    // already folded at :82925-82928), exactly as the C# uses `num`.
    {
        // `:83074-83130` — the stone/moss family gate (`flag`/`flag4`).
        let flag = matches!(num, 1 | 25 | 117 | 147 | 161 | 163 | 164 | 200 | 203 | 225)
            || td::TILE_MOSS.has(num as u16);
        let up_fy = up_t.map_or(-1, |t| t.frame_y as i32);
        let down_fy = down_t.map_or(-1, |t| t.frame_y as i32);
        // `:83096-83105` — the 165 stairstep merges, gated on the neighbour
        // frame row (down: 0/72, up: 54/90).
        if down == 165 && flag && (down_fy == 0 || down_fy == 72) {
            down = num;
        }
        if up == 165 && flag && (up_fy == 54 || up_fy == 90) {
            up = num;
        }
        // `:83106-83140` — the 693/694 flat-drip merges, with the
        // `frameY >= 18`/`>= 36` gate (693 up uses 18, all others 36).
        let flag5 = down_fy == 0;
        let flag6 = if up == 693 { up_fy >= 18 } else { up_fy >= 36 };
        if (down == 693 || down == 694) && flag && flag5 {
            down = num;
        }
        if (up == 693 || up == 694) && flag && flag6 {
            up = num;
        }
        // `:83141-83156` — the slope auto-merges (platforms excluded).
        if (slope == 1 || slope == 2)
            && down > -1
            && !td::SET_PLATFORMS.has(down as u16)
        {
            down = num;
        }
        if up > -1
            && up_t.is_some_and(|t| matches!(t.slope(), 1 | 2))
            && !td::SET_PLATFORMS.has(up as u16)
        {
            up = num;
        }
        if (slope == 3 || slope == 4)
            && up > -1
            && !td::SET_PLATFORMS.has(up as u16)
        {
            up = num;
        }
        if down > -1
            && down_t.is_some_and(|t| matches!(t.slope(), 3 | 4))
            && !td::SET_PLATFORMS.has(down as u16)
        {
            down = num;
        }
        // `:83157-83167` — tile 124's solid up/down merge.
        if num == 124 {
            if up > -1 && td::TILE_SOLID.has(up as u16) && !td::SET_PLATFORMS.has(up as u16) {
                up = num;
            }
            if down > -1
                && td::TILE_SOLID.has(down as u16)
                && !td::SET_PLATFORMS.has(down as u16)
            {
                down = num;
            }
        }
        // `:83168-83171` — a half-brick neighbour ABOVE merges into the tile.
        if up > -1
            && up_t.is_some_and(|t| t.half_brick())
            && !td::SET_PLATFORMS.has(up as u16)
        {
            up = num;
        }
        // `:83172-83193` — the left/right half-brick merge-or-open, using the
        // neighbour's RAW type for the `tile3.type != num` compare.
        if left > -1 && left_t.is_some_and(|t| t.half_brick()) {
            if tile.half_brick() {
                left = num;
            } else if left_t.is_some_and(|t| t.kind as i32 != num) {
                left = -1;
            }
        }
        if right > -1 && right_t.is_some_and(|t| t.half_brick()) {
            if tile.half_brick() {
                right = num;
            } else if right_t.is_some_and(|t| t.kind as i32 != num) {
                right = -1;
            }
        }
        // `:83194-83209` — a half-brick tile hides both sides and its top; a
        // half-brick below hides the bottom.
        if tile.half_brick() {
            if left != num {
                left = -1;
            }
            if right != num {
                right = -1;
            }
            up = -1;
        }
        if down_t.is_some_and(|t| t.half_brick()) {
            down = -1;
        }
    }

    // W4-g83 (contract §4): the thorn down-merge (`WorldGen.cs:83554-83577`)
    // — cases 32/352/69/655 fold a matching grass neighbour BELOW into the
    // thorn (`down = num`). These are DIRECT `down = num` assignments, not
    // `TileMergeAttempt` calls, so the GenTileData merge parser never emits
    // them and `td::merges` cannot carry them — the hand insertion is the
    // correct home. AFTER the slope adjustments (`:83141-83209` precedes
    // `:83554`): a sloped grass-below cell reads `down = -1` and does not
    // merge. The thorn kinds are not stone/aliases, so `num` is the kind.
    let grass_below: u16 = match me {
        32 => 23,
        352 => 199,
        69 | 655 => 60,
        _ => 0,
    };
    if grass_below != 0 && down == grass_below as i32 {
        down = num;
    }

    // Neighbour slots: up, down, left, right, then the four corners. The sides
    // carry the pre-merge block's writes; the corners keep the directed-phase
    // verdicts from `dir` (the pre-merge block never touches corners).
    [up, down, left, right, dir[4], dir[5], dir[6], dir[7]]
}

/// The blend-all pair of `TileFrameCosmetic` (`WorldGen.cs:83242-83249`):
/// `BlockMergesWithMergeAllBlock` folds the `tileBlendAll` neighbours (marble
/// 357) into itself and vice versa. In the C# the pair runs BEFORE the
/// grass-family gate at `:83696`, so [`frame_of_variant`] applies it before
/// branching to [`grass_frame_of`], and [`neighbour_merge_flag`] applies it to
/// the neighbour it re-frames.
fn blend_all_merge(n: &mut [i32; 8], me: u16, num: i32) {
    // `WorldGen.cs:83242-83245` — any solid non-rope tile whose kind is in
    // `BlockMergesWithMergeAllBlock` folds a `tileBlendAll` neighbour (marble
    // 357) into itself. The port previously only carried the `:83246` arm, so
    // 357 next to stone kept an open frame.
    if !td::TILE_ROPE.has(me) && td::MERGES_WITH_ALL.has(me) {
        merge(n, num, |v| td::TILE_BLEND_ALL.has(v));
    }
    // `WorldGen.cs:83246-83249` — the forward direction (`tileBlendAll` folds
    // `BlockMergesWithMergeAllBlock`); C# has no `tileRope` guard here.
    if td::TILE_BLEND_ALL.has(me) {
        merge(n, num, |v| td::MERGES_WITH_ALL.has(v));
    }
}

/// The generic (non-grass) merge chain of `WorldGen.TileFrameCosmetic`
/// (`WorldGen.cs:83242-83694`, with the rope arm at `:83405-83442`): the
/// set-based folds, the per-type `-2` marker arms and the
/// `TileMergeAttemptFrametest` arms, in C# order. Takes and returns the eight
/// slots by value so the body stays verbatim from `frame_of_variant`.
fn generic_merge_chain(
    world: &World,
    x: i32,
    y: i32,
    me: u16,
    num: i32,
    show_invisible: bool,
    mut n: [i32; 8],
) -> [i32; 8] {
    // The directed phase already ran on `dir` BEFORE the pre-merge block
    // (B1-ORDER, `WorldGen.cs:83025-83070`); nothing re-applies it here. The
    // late directed calls (:83369-83371, :83521-83528, :83579, :83586) are
    // kept out of that phase by `merge_after_premerge` and applied below in
    // their C# positions (c3025).

    // Set-based merge families, in the same order as the original.
    // The blend-all pair (`WorldGen.cs:83242-83249`) already ran in
    // `frame_of_variant` before this chain (and in `neighbour_merge_flag`
    // before its call), matching the C# order (`:83242` precedes the grass
    // gate at `:83696`).
    if td::SET_FORCED_DIRT_MERGING.has(me) {
        merge(&mut n, num, |v| td::SET_DIRT.has(v));
    }
    if td::SET_DIRT.has(me) {
        // `WorldGen.cs:83254-83404` — the dirt-family fold. C# writes two
        // different values: `TileMergeAttempt(0, Sets.Dirt)` and `(0, 191)`
        // (`:83369-83371`) write the literal dirt id `0` (668's framing type
        // is normalised to 0 above), while the `tileMergeDirt`/147 side merges
        // and the ForcedDirtMerging / MergesWithDirtInASpecialWay arms write
        // `num` (`:83256-83336`, `:83372-83403`). The Dirt arm's late
        // `(0, Sets.Dirt)` + `(0, 191)` calls are `:83369-83371`: after the
        // half-brick block, so `merge_after_premerge` keeps them out of the
        // directed pass (c3025).
        // `:83256-83319` — the four SIDE slots fold a `tileMergeDirt` or 147
        // neighbour only after re-framing it (`TileFrame`) and seeing its
        // `mergeDown/Up/Left/Right` flag toward this cell; the port probes the
        // flag through `neighbour_merge_flag` like `frametest`. 147 is never
        // tested on a corner.
        const SIDE_OFFSET: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        const FACE: [usize; 4] = [1, 0, 3, 2];
        for s in 0..4 {
            if n[s] > -1 && (td::TILE_MERGE_DIRT.has(n[s] as u16) || n[s] == 147) {
                let (nx, ny) = (x + SIDE_OFFSET[s].0, y + SIDE_OFFSET[s].1);
                if neighbour_merge_flag(world, nx, ny, FACE[s], show_invisible) {
                    n[s] = num;
                }
            }
        }
        // `:83320-83336` — MergesWithDirtInASpecialWay on the four sides.
        for v in n[..4].iter_mut() {
            if *v > -1 && td::SET_MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(*v as u16) {
                *v = num;
            }
        }
        // `:83337-83368` — corners: `tileMergeDirt` OR
        // `MergesWithDirtInASpecialWay` (147 is not tested here).
        for v in n[4..].iter_mut() {
            if *v > -1
                && (td::TILE_MERGE_DIRT.has(*v as u16)
                    || td::SET_MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(*v as u16))
            {
                *v = num;
            }
        }
        // `:83369`, `:83371` — `TileMergeAttempt(0, Sets.Dirt)` and
        // `TileMergeAttempt(0, 191)`.
        merge(&mut n, 0, |v| td::SET_DIRT.has(v) || v == 191);
        // `:83370` — `TileMergeAttempt(-2, SetMud, …)`: a mud neighbour is an
        // open transition (the `-2` marker the `-2` tables below consume),
        // NOT part of the dirt mass (F3).
        merge(&mut n, -2, |v| td::SET_MUD.has(v));
        // `:83372-83403` — ForcedDirtMerging on all eight slots.
        merge(&mut n, num, |v| td::SET_FORCED_DIRT_MERGING.has(v));
    }
    if td::TILE_MERGE_DIRT.has(me) {
        // `WorldGen.cs:83467` — `TileMergeAttempt(-2, TileID.Sets.Dirt, …)`
        // marks a dirt neighbour with the base sentinel `-2`, not `num`; the
        // `-2` side/corner table below turns that into the blend rectangle.
        // (B01/F1: the port used to fold dirt into `num`, so stone/ore/ice/sand
        // under dirt fell through to the plain interior frame.)
        merge(&mut n, -2, |v| td::SET_DIRT.has(v));
        if me == 1 {
            // `WorldGen.cs:83468-83475` — the stone arms are
            // `TileMergeAttemptFrametest` calls: the neighbour is re-framed and
            // only joins when its own frame marks this cell with `-2`.
            // * ash (57) marks stone `-2` unconditionally (`:83486-83488`), so
            //   the test always passes; merge it directly.
            // * mud (59) marks stone `-2` only when it sits below the rock
            //   layer (`:83492-83495`). The frametest applies that row test
            //   only to the four SIDE slots (through the neighbour's TileFrame
            //   merge flag); the corner slots merge on the stone's own
            //   `j > rockLayer` gate alone (`:83470`; the bool[] frametest has
            //   no position test on corners, `:82486-82501`).
            merge(&mut n, num, |v| td::SET_ASH.has(v));
            if y as f64 > world.rock_layer {
                const NB_DY: [i32; 8] = [-1, 1, 0, 0, -1, -1, 1, 1];
                for (i, dy) in NB_DY.iter().enumerate() {
                    if n[i] >= 0
                        && td::SET_MUD.has(n[i] as u16)
                        && (i >= 4 || (y + *dy) as f64 > world.rock_layer)
                    {
                        n[i] = num;
                    }
                }
            }
        }
    }
    if td::SET_MUD.has(me) {
        merge(&mut n, num, |v| td::SET_ORE_MERGES_WITH_MUD.has(v));
    } else if td::SET_ORE_MERGES_WITH_MUD.has(me) {
        merge(&mut n, num, |v| td::SET_MUD.has(v));
    }
    // `WorldGen.cs:83581-83594`: the living-wood/leaf merge pairs.
    // * 192: `TileMergeAttemptFrametest(i, j, 192, 191)` — the leaf re-frames
    //   the living-wood neighbour and merges when its frame is open toward the
    //   leaf (`frametest`, `:83581-83582`).
    // * 191: `TileMergeAttempt(-2, 192)` — leaf slots become the `-2` marker
    //   ("the neighbour is a leaf", read by the generic -2 tables) — and
    //   `TileMergeAttempt(num, Dirt)` (`:83586`, late: after the half-brick
    //   block, kept out of the directed pass by `merge_after_premerge`,
    //   c3025) — dirt folds into the wood.
    if me == 192 {
        frametest(&mut n, world, x, y, num, show_invisible, |v| v == 191);
    } else if me == 191 {
        for v in n.iter_mut() {
            if *v == 192 {
                *v = -2;
            }
        }
        merge(&mut n, num, |v| td::SET_DIRT.has(v));
    }
    // `WorldGen.cs:83588-83594`: the living-mahogany/leaf pair — the same
    // shape as the living wood above, but 383 merges with MUD (not dirt).
    if me == 384 {
        frametest(&mut n, world, x, y, num, show_invisible, |v| v == 383);
    } else if me == 383 {
        for v in n.iter_mut() {
            if *v == 384 {
                *v = -2;
            }
        }
        merge(&mut n, num, |v| td::SET_MUD.has(v));
    }
    // `WorldGen.cs:83551-83553`: case 162 — `TileMergeAttempt(-2,
    // TileID.Sets.IcesSnow, …)` (`TileID.cs:561`: {161, 200, 163, 164,
    // 147}). The IcesSnow neighbours become the `-2` marker, read by the
    // generic -2 side/corner tables (`:84930-85754`) — the thin ice
    // (S1-K-2 wave C) blends into the snow/ice mass. No pre-existing 162
    // tiles exist in the port's worlds, so the arm only fires on the new
    // kind (`SEED42_512` unchanged).
    if me == 162 {
        merge(&mut n, -2, |v| td::SET_ICES_SNOW.has(v));
    }
    // `WorldGen.cs:83445-83635` — the per-type `-2` marker arms of the
    // non-`tileMergeDirt` switch, plus the post-switch sand/snow arms
    // (`:83662-83686`). Each folds one specific neighbour kind into the `-2`
    // transition marker read by the generic `-2` tables (`:84930-85754`), so
    // the pair blends instead of keeping a hard edge (F6). The sibling
    // `TileMergeAttemptFrametest` arms of the same switch are ported below
    // through [`frametest`] (`WorldGen.cs:82400-82502`); the stone 1 arms stay
    // the brick-merge folds above (stone is `Main.tileBrick`, `:83025-83070`).
    match me {
        // `:83447-83449` — sand re-tests its sandstone neighbours.
        53 => {
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 397);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 396);
        }
        // `:83451-83453` — crimsand re-tests the 399/401 pair.
        234 => {
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 399);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 401);
        }
        // `:83455-83457` — ebonsand re-tests the 398/400 pair.
        112 => {
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 398);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 400);
        }
        // `:83459-83461` — pearlsand re-tests the 402/403 pair.
        116 => {
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 402);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 403);
        }
        // `:83481-83484` — hellstone (58/75/76) marks the ash set.
        58 | 75 | 76 => merge(&mut n, -2, |v| td::SET_ASH.has(v)),
        // `:83486-83489` — ash (57) marks stone and tests the HellSpecial set.
        57 => {
            merge(&mut n, -2, |v| v == 1);
            frametest(&mut n, world, x, y, num, show_invisible, |v| {
                td::SET_HELL_SPECIAL.has(v as u16)
            });
        }
        // `:83492-83495` — mud marks stone below the rock layer.
        59 => {
            if y as f64 > world.rock_layer {
                merge(&mut n, -2, |v| v == 1);
            }
            // `:83497` — the JungleSpecial frametest (`:82452-82502`).
            frametest(&mut n, world, x, y, num, show_invisible, |v| {
                td::SET_JUNGLE_SPECIAL.has(v as u16)
            });
            // `:83498-83504` — the 4-ref `TileMergeAttempt(num, Sets.Dirt)` in
            // the `else` of `j < rockLayer` folds a dirt (0/668) neighbour on
            // the SIDES only, so the corners stay open. Excluded from the
            // eight-slot directed pass by `merge_excluded` (a16-fr1-1).
            if y as f64 >= world.rock_layer {
                for v in n[..4].iter_mut() {
                    if *v >= 0 && td::SET_DIRT.has(*v as u16) {
                        *v = num;
                    }
                }
            } else {
                // `:83498-83500` — below the rock layer the dirt pair is the
                // `TileMergeAttemptFrametest(num, Sets.Dirt)` arm instead.
                frametest(&mut n, world, x, y, num, show_invisible, |v| {
                    td::SET_DIRT.has(v as u16)
                });
            }
        }
        // `:83507-83514` — mossy/hardened mud mark mud.
        211 | 225 | 226 => {
            // `WorldGen.cs:83508` — the 4-ref `TileMergeAttempt(59, 60)`
            // folds a jungle-grass neighbour into the mud base on the sides
            // only, before the `-2` marker below.
            if me == 211 {
                for v in n[..4].iter_mut() {
                    if *v == 60 {
                        *v = 59;
                    }
                }
            }
            merge(&mut n, -2, |v| td::SET_MUD.has(v));
        }
        // `:83518-83519` — clouds re-test the MergesWithClouds set.
        189 => frametest(&mut n, world, x, y, num, show_invisible, |v| {
            td::SET_MERGES_WITH_CLOUDS.has(v as u16)
        }),
        // `:83521-83540` + `:83578-83580` — cloud bricks mark the cloud 189;
        // case 196 folds 460 and case 460 folds 196 (late `TileMergeAttempt`
        // calls, after the half-brick block — c3025).
        196 | 460 | 717 | 718 | 719 => {
            merge(&mut n, -2, |v| v == 189);
            if me == 196 {
                merge(&mut n, num, |v| v == 460);
            } else if me == 460 {
                merge(&mut n, num, |v| v == 196);
            }
        }
        // `:83578-83580` — case 51: `TileMergeAttempt(num,
        // TileID.Sets.AllTiles, Main.tileNoAttach)`: cobweb joins every kind
        // that is not a `tileNoAttach` neighbour (the `exclude` array). Late
        // (after the half-brick block, `:83194-83205`), so it runs here, not
        // in the directed pass (c3025).
        51 => merge(&mut n, num, |v| !crate::torch::no_attach_pub(v)),
        // `:83541-83542` — ice re-tests the IcesSlush set.
        147 => frametest(&mut n, world, x, y, num, show_invisible, |v| {
            td::SET_ICES_SLUSH.has(v as u16)
        }),
        // `:83544-83550` — ice/snow bricks mark the slush 147.
        161 | 163 | 164 | 200 | 224 => merge(&mut n, -2, |v| v == 147),
        // `:83595-83634` — the desert pair families mark their siblings and
        // re-test the partner pair.
        407 => merge(&mut n, -2, |v| v == 404),
        404 => {
            merge(&mut n, -2, |v| v == 396);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 407);
        }
        397 => {
            merge(&mut n, -2, |v| v == 53);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 396);
        }
        396 => {
            merge(&mut n, -2, |v| v == 397);
            merge(&mut n, -2, |v| v == 53);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 404);
        }
        398 => {
            merge(&mut n, -2, |v| v == 112);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 400);
        }
        400 => {
            merge(&mut n, -2, |v| v == 398);
            merge(&mut n, -2, |v| v == 112);
        }
        399 => {
            merge(&mut n, -2, |v| v == 234);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 401);
        }
        401 => {
            merge(&mut n, -2, |v| v == 399);
            merge(&mut n, -2, |v| v == 234);
        }
        402 => {
            merge(&mut n, -2, |v| v == 116);
            frametest(&mut n, world, x, y, num, show_invisible, |v| v == 403);
        }
        403 => {
            merge(&mut n, -2, |v| v == 402);
            merge(&mut n, -2, |v| v == 116);
        }
        _ => {}
    }
    // `:83662-83669` — 747 marks the sand 53; 53 re-tests the 747 neighbour
    // (the directed phase above already folds brick 53 ← 747 through
    // `td::merges`, so the frametest only re-checks a slot left raw).
    if me == 53 {
        frametest(&mut n, world, x, y, num, show_invisible, |v| v == 747);
    }
    if me == 747 {
        merge(&mut n, -2, |v| v == 53);
    }
    // `:83671-83686` — 170 and 738 mark the snow set; the
    // snow 147 re-tests both (`TileID.Sets.Snow`).
    if td::SET_SNOW.has(me) {
        frametest(&mut n, world, x, y, num, show_invisible, |v| v == 170);
        frametest(&mut n, world, x, y, num, show_invisible, |v| v == 738);
    }
    if me == 170 || me == 738 {
        merge(&mut n, -2, |v| td::SET_SNOW.has(v));
    }
    if td::TILE_MOSS.has(me) || td::SET_TILE_MOSS_BRICK.has(me) {
        merge(&mut n, num, |v| td::SET_DIRT.has(v));
    } else if td::SET_DIRT.has(me) {
        merge(&mut n, num, |v| {
            td::TILE_MOSS.has(v) || td::SET_TILE_MOSS_BRICK.has(v)
        });
    }
    // `WorldGen.cs:83637-83653` — stone (already normalised to 1 by the
    // `Main.tileStone` fold at :82925-82928) folds moss neighbours, and brick
    // 38 folds moss-brick neighbours. Both arms are siblings of the moss/dirt
    // chain above in the C#; neither kind can be in both, so order is inert.
    if me == 1 {
        merge(&mut n, num, |v| td::TILE_MOSS.has(v));
    }
    if me == 38 {
        merge(&mut n, num, |v| td::SET_TILE_MOSS_BRICK.has(v));
    }
    // `WorldGen.cs:83654-83661` — the reverse grass/ore merge. The grass side
    // (`Conversion.Grass[num] -> Ore`) rides `grass_frame_of`; this is the
    // generic `Ore[num] -> Conversion.Grass` arm that was missing, so an ore
    // tile next to grass kept an open frame. (B1-5)
    if td::SET_ORE.has(me) {
        merge(&mut n, num, |v| td::SET_GRASS.has(v));
    }
    // W4-g82 — `TileFrameCosmetic`'s rope arm (`WorldGen.cs:83405-83442`,
    // the `else if (Main.tileRope[num])` between the dirt branch and the
    // per-type switch): the IsRope column merges, the 504 mystic-snake
    // guards, the 698 display-jar bottom anchor, the !solidTop top anchor
    // vs any-solid bottom and the up!=num side merges. For rope kinds the
    // generic families above are no-ops (no rope id is in their sets), so
    // this tail call site is observation-identical to the C#'s arm
    // position. The :83434-83441 neighbour re-frame requests run in the
    // mutating callers (`reframe_rope_neighbours`).
    if td::TILE_ROPE.has(me) {
        let (up, down, left, right) =
            crate::framing_rope::rope_frame_arm(world, x, y, num, n[0], n[1], n[2], n[3]);
        n[0] = up;
        n[1] = down;
        n[2] = left;
        n[3] = right;
    }
    n
}

/// `WorldGen.TileMergeAttemptFrametest`'s side probe (`WorldGen.cs:82400-82502`):
/// the C# re-frames the neighbour (`TileFrame`) and merges it into the slot only
/// when that framing set the matching `mergeUp/Down/Left/Right` flag. Those
/// flags are set by the neighbour's `-2` transition table (`:84930-85752`)
/// exactly for the sides whose slot is `-2` and whose row matched, so the
/// neighbour's slots are recomputed purely here from the world state. A06-0083:
/// the C# `TileFrame` call's own frame write is covered by the enclosing 3x3 /
/// whole-world pass for the immediate neighbour, but its nested both-axis
/// cascade beyond that ring is not run (accepted one-ring approximation,
/// docs/ANALYSIS.md "Tile framing" deviations); no frametest partner kind is
/// frame-important, grass-family, cactus or self-framed. The
/// `TileMergeAttemptFrametest` partner graph of the C# switch is acyclic (each
/// lookfor leads downward to a kind with no frametest arm), so the recursion
/// terminates.
fn neighbour_merge_flag(world: &World, nx: i32, ny: i32, face: usize, show_invisible: bool) -> bool {
    if tile_frame_edge(nx, ny, world) {
        return false;
    }
    let Some(t) = world.tile(nx, ny).copied() else {
        return false;
    };
    if !t.active() {
        return false;
    }
    if world
        .frame_important
        .get(t.kind as usize)
        .copied()
        .unwrap_or(false)
        || crate::tileobject::frame_important(t.kind)
    {
        return false;
    }
    let me = framing_type(t.kind);
    let num = me as i32;
    if is_grass_family(me) || t.kind == 80 || uses_self_frame_8way(t.kind) {
        return false;
    }
    let mut n = merge_slots(world, nx, ny, &t, me, num);
    blend_all_merge(&mut n, me, num);
    n = generic_merge_chain(world, nx, ny, me, num, show_invisible, n);
    if !(td::TILE_MERGE_DIRT.has(me) || td::SET_CHECKS_FOR_MERGE.has(me)) {
        return false;
    }
    // `WorldGen.cs:84906-84929`: the same open pass + cull as `frame_of_variant`.
    for v in n.iter_mut() {
        if *v > -1 && *v != num && !td::TILE_SOLID.has(*v as u16) {
            *v = -1;
        }
    }
    for v in n[..4].iter_mut() {
        if *v > -1 && *v != num {
            *v = -1;
        }
    }
    cull_invisible_slots(&mut n, world, nx, ny, show_invisible);
    if n[face] != -2 {
        return false;
    }
    let nb = Nb {
        up: n[0],
        down: n[1],
        left: n[2],
        right: n[3],
        ul: n[4],
        ur: n[5],
        dl: n[6],
        dr: n[7],
    };
    // Only row selection matters for the flags, not `num6` (the variant picks
    // the coordinates inside a branch).
    transition_frame_of(num, 0, &nb).is_some()
}

/// `WorldGen.TileMergeAttemptFrametest` (`WorldGen.cs:82400-82502`): the four
/// side slots that match `lookfor` are re-tested against the neighbour's own
/// framing ([`neighbour_merge_flag`]); the four corner slots merge
/// unconditionally. `my` is the centre's `num` (`myType`).
fn frametest(
    slots: &mut [i32; 8],
    world: &World,
    x: i32,
    y: i32,
    my: i32,
    show_invisible: bool,
    lookfor: impl Fn(i32) -> bool,
) {
    const SIDE_OFFSET: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
    // The neighbour's own slot facing the centre: up<->down, left<->right.
    const FACE: [usize; 4] = [1, 0, 3, 2];
    for s in 0..4 {
        if slots[s] > -1 && lookfor(slots[s]) {
            let (nx, ny) = (x + SIDE_OFFSET[s].0, y + SIDE_OFFSET[s].1);
            if neighbour_merge_flag(world, nx, ny, FACE[s], show_invisible) {
                slots[s] = my;
            }
        }
    }
    for slot in slots.iter_mut().skip(4) {
        if *slot > -1 && lookfor(*slot) {
            *slot = my;
        }
    }
}

/// `WorldGen.CactusFrame` (`WorldGen.cs:56899-57127`), the pure frame
/// selection of `TileFrameCosmetic`'s `case 80` (`WorldGen.cs:82912-82914`):
/// the top-column walk (the lean corrections), the three arm cases (0 / -1 /
/// 1) and the neighbour-driven `frameX`/`frameY` combos. The `CheckCactus`
/// support kill (the first statement of the C# `CactusFrame`) cannot run on a
/// `&World`; the edit path (`edit/kill.rs::square_tile_frame`) runs it before
/// framing, and the whole-world pass is cosmetic-only. The C# tail's
/// `TileFrameCosmetic` on the four neighbours is covered by the enclosing 3x3 /
/// whole-world walks.
fn cactus_frame_of(world: &World, i: i32, j: i32) -> Option<(i16, i16)> {
    let start = match world.tile(i, j) {
        Some(t) if t.active() && t.kind == 80 => *t,
        _ => return None,
    };
    let is_cactus = |w: &World, x: i32, y: i32| {
        w.tile(x, y).is_some_and(|t| t.active() && t.kind == 80)
    };
    let mut num = j;
    let mut num2 = i;
    while is_cactus(world, num2, num) {
        num += 1;
        if world.tile(num2, num).is_none() {
            return Some((start.frame_x, start.frame_y));
        }
        if !is_cactus(world, num2, num) {
            if is_cactus(world, num2 - 1, num)
                && is_cactus(world, num2 - 1, num - 1)
                && num2 >= i
            {
                num2 -= 1;
            }
            if is_cactus(world, num2 + 1, num)
                && is_cactus(world, num2 + 1, num - 1)
                && num2 <= i
            {
                num2 += 1;
            }
        }
    }
    num -= 1;
    // `num3 = i - num2`: 0 = straight column, -1 = top leans left/right.
    let num3 = i - num2;
    // `WorldGen.cs:56932-56950` — C# returns immediately (leaving the stored
    // frame untouched) when any of the four pre-checked neighbours is null.
    // The port's `t()` mapped a missing cell to -1 and still computed a frame.
    if [(i - 2, j), (i - 1, j), (i + 1, j), (i, j - 1)]
        .iter()
        .any(|&(x, y)| world.tile(x, y).is_none())
    {
        return None;
    }
    // `WorldGen.cs:56956-56958` — the lower row is dereferenced unguarded;
    // a null there throws to the catch (`:57122-57126`), which resets the
    // frame to `(0, 0)`.
    if [(i, j + 1), (i - 1, j + 1), (i + 1, j + 1)]
        .iter()
        .any(|&(x, y)| world.tile(x, y).is_none())
    {
        return Some((0, 0));
    }
    let t = |w: &World, x: i32, y: i32| -> i32 {
        match w.tile(x, y) {
            Some(t) if t.active() => i32::from(t.kind),
            _ => -1,
        }
    };
    let num4 = t(world, i - 2, j);
    let num5 = t(world, i - 1, j);
    let num6 = t(world, i + 1, j);
    // `:56951-56955` — ONLY the top cell (`num7`) maps the dye plant 227 to
    // cactus (80); num4/num5/num6/num8/num9/num10 read the raw type.
    let mut num7 = t(world, i, j - 1);
    if num7 == 227 {
        num7 = 80;
    }
    let num8 = t(world, i, j + 1);
    let num9 = t(world, i - 1, j + 1);
    let num10 = t(world, i + 1, j + 1);

    let mut num11 = start.frame_x;
    let mut num12 = start.frame_y;
    match num3 {
        0 => {
            if num7 != 80 {
                if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                    num11 = 90;
                    num12 = 0;
                } else if num5 == 80 && num9 != 80 && num4 != 80 {
                    num11 = 72;
                    num12 = 0;
                } else if num6 == 80 && num10 != 80 {
                    num11 = 18;
                    num12 = 0;
                } else {
                    num11 = 0;
                    num12 = 0;
                }
            } else if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                num11 = 90;
                num12 = 36;
            } else if num5 == 80 && num9 != 80 && num4 != 80 {
                num11 = 72;
                num12 = 36;
            } else if num6 == 80 && num10 != 80 {
                num11 = 18;
                num12 = 36;
            } else if num8 >= 0 && td::TILE_SOLID.has(num8 as u16) {
                num11 = 0;
                num12 = 36;
            } else {
                num11 = 0;
                num12 = 18;
            }
        }
        -1 => {
            if num6 == 80 {
                if num7 != 80 && num8 != 80 {
                    num11 = 108;
                    num12 = 36;
                } else if num8 != 80 {
                    num11 = 54;
                    num12 = 36;
                } else if num7 != 80 {
                    num11 = 54;
                    num12 = 0;
                } else {
                    num11 = 54;
                    num12 = 18;
                }
            } else if num7 != 80 {
                num11 = 54;
                num12 = 0;
            } else {
                num11 = 54;
                num12 = 18;
            }
        }
        1 => {
            if num5 == 80 {
                if num7 != 80 && num8 != 80 {
                    num11 = 108;
                    num12 = 18;
                } else if num8 != 80 {
                    num11 = 36;
                    num12 = 36;
                } else if num7 != 80 {
                    num11 = 36;
                    num12 = 0;
                } else {
                    num11 = 36;
                    num12 = 18;
                }
            } else if num7 != 80 {
                num11 = 36;
                num12 = 0;
            } else {
                num11 = 36;
                num12 = 18;
            }
        }
        _ => {}
    }
    Some((num11, num12))
}

/// [`frame_of`] with the caller's `frameNumber` variant — the roll-vs-read
/// split the C# makes at `WorldGen.cs:83214-83223`. Reads the live
/// `Main.ShouldShowInvisibleBlocksAndWalls()` mirror (`:86351`, see
/// [`set_show_invisible_blocks_and_walls`]) so every production path —
/// `frame_world`, the growth tails, `frame_of` — matches the C# static read.
pub fn frame_of_variant(world: &World, x: i32, y: i32, variant: usize) -> Option<(i16, i16)> {
    frame_of_variant_with_show_invisible(world, x, y, variant, show_invisible_blocks_and_walls())
}

/// [`frame_of`] with `Main.ShouldShowInvisibleBlocksAndWalls()` threaded
/// (`WorldGen.cs:86351-86354`): with echo sight `GetTileMergeCulling` returns
/// the default cache, so the tile merge cull never rewrites a slot and
/// echo-coated neighbours merge normally (c3021). The plain entries read the
/// live sight mirror ([`set_show_invisible_blocks_and_walls`]); this stays the
/// explicit-`true` entry (`wall_frame_of_showing_invisible`'s twin).
pub fn frame_of_showing_invisible(world: &World, x: i32, y: i32) -> Option<(i16, i16)> {
    let variant = world.frame_number(world.index(x, y)) as usize;
    frame_of_variant_with_show_invisible(world, x, y, variant, true)
}

/// [`frame_of_variant`] with `Main.ShouldShowInvisibleBlocksAndWalls()`
/// threaded (see [`frame_of_showing_invisible`]).
pub fn frame_of_variant_showing_invisible(
    world: &World,
    x: i32,
    y: i32,
    variant: usize,
) -> Option<(i16, i16)> {
    frame_of_variant_with_show_invisible(world, x, y, variant, true)
}

fn frame_of_variant_with_show_invisible(
    world: &World,
    x: i32,
    y: i32,
    variant: usize,
    show_invisible: bool,
) -> Option<(i16, i16)> {
    let tile = world.tile(x, y)?;
    if !tile.active() {
        return None;
    }
    // `TileFrameCosmetic`'s border guard (`WorldGen.cs:82901`): the C# returns
    // without touching the frame on the outer ring (i <= 0 || j <= 0 ||
    // i >= maxTilesX - 1 || j >= maxTilesY - 1).
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return None;
    }
    // B19: the five liquid-drip kinds became frame-important at boot
    // (`Main.cs:9777-9782`); their draw arm only emits drops
    // (`TileDrawing.cs:688-694`) and never reads a frame, so the canonical
    // frame is 0/0. Saves written before the boot-statics fix framed them as
    // ordinary blocks — returning 0/0 here lets `frame_world` heal them on
    // load (and keeps edits at 0/0).
    if matches!(tile.kind, 373 | 374 | 375 | 461 | 709) {
        return Some((0, 0));
    }
    // `TileFrameCosmetic`'s frame-important guard (`WorldGen.cs:82906-82909`):
    // `if (Main.tileFrameImportant[num]) return;`. OR the compiled boot table
    // in ([`crate::tileobject::frame_important`]): the per-world mirror is
    // only a partial boot-statics subset, so a generated/fixture world would
    // otherwise generic-frame a frame-important tile and clobber its stored
    // frames.
    if world.frame_important.get(tile.kind as usize).copied().unwrap_or(false)
        || crate::tileobject::frame_important(tile.kind)
    {
        return None;
    }
    // `TileFrameCosmetic`'s `case 80` (`WorldGen.cs:82912-82914`): the cactus
    // 80 is NOT frame-important and never takes the generic merge/transition
    // chain; the C# dispatches it to `CactusFrame` (`:56899-57127`) instead.
    if tile.kind == 80 {
        return cactus_frame_of(world, x, y);
    }
    // The `TileFrameCosmetic` switch arm (WorldGen.cs:82918-82922): the
    // gemspark ids bypass the merge chain entirely; 385/446/447/448 reach
    // the same arm through the inner-switch break + `goto case 255`
    // (WorldGen.cs:82918-82922, :86329-86344).
    if uses_self_frame_8way(tile.kind) {
        return self_frame_8way(world, x, y, variant);
    }
    let me = framing_type(tile.kind);
    let num = me as i32;

    let mut n = merge_slots(world, x, y, tile, me, num);

    // `WorldGen.cs:83242-83249` — the blend-all pair runs before the grass
    // gate (`:83696`), so a marble 357 neighbour folds into a grass-family
    // tile before its chains compare neighbour types (c3026). For the generic
    // path this is the same position as the old top of `generic_merge_chain`.
    blend_all_merge(&mut n, me, num);

    // The grass family branches off here with the neighbour types the directed
    // phase left (`WorldGen.cs:83696`): its chains compare against the bare
    // base-dirt id, which the generic merges below would fold away.
    if is_grass_family(me) {
        // `WorldGen.cs:83726` — the grass path culls echo-hidden neighbours
        // after its merge attempts (`a16-fr1-3`). A culled slot is `-1`, and
        // `merge_set` never resurrects a `-1`, so culling before the chain is
        // observation-identical to the C# cull-after chain.
        let mut slots = n;
        cull_invisible_slots(&mut slots, world, x, y, show_invisible);
        let mut nb = Nb {
            up: slots[0],
            down: slots[1],
            left: slots[2],
            right: slots[3],
            ul: slots[4],
            ur: slots[5],
            dl: slots[6],
            dr: slots[7],
        };
        return Some(grass_frame_of(x, y, num, variant, &mut nb));
    }
    n = generic_merge_chain(world, x, y, me, num, show_invisible, n);

    // The variant is the caller's stored `frameNumber` (`WorldGen.cs:83214-83241`).
    // The `Main.tileLargeFrames` overrides REPLACE it with a fixed per-position
    // pattern without re-storing (`:83224-83241` — unlike the wall side, which
    // stores the lookup value). Position 3 is real: the rule tables have no
    // fourth column, so the C# `switch` `default` serves 2 and 3 identically,
    // and the large-frame arm below then adds the 90-px row (`:86296-86303`).
    // A06-0033 / `WorldGen.cs:83224-83241`: C# `Main.tileLargeFrames[num]`
    // throws on an unknown type (>= TILE_COUNT) and `TileFrame`'s catch
    // swallows it; the port falls back to the generic large-frame 0.
    let large = td::LARGE_FRAMES.get(me as usize).copied().unwrap_or(0);
    let variant = match large {
        1 => {
            // `WorldGen.cs:83228-83234`, verbatim; the C# values are 1-based.
            const LARGE_4: [[usize; 3]; 4] = [[2, 4, 2], [1, 3, 1], [2, 2, 4], [1, 1, 3]];
            LARGE_4[y.rem_euclid(4) as usize][x.rem_euclid(3) as usize] - 1
        }
        2 => (x.rem_euclid(2) + y.rem_euclid(2) * 2) as usize,
        _ => variant,
    };
    // The rule/fallback lookup only has columns 0..=2; variant 3 reads the
    // default (2) column.
    let lookup = variant.min(2);

    // `WorldGen.cs:84905` — `TileMergeAttempt(num, Main.tileMerge[num], …)`.
    // The table only ever holds the six team-block pairs (`Main.cs:3830-3835`),
    // which `td::merges` now also carries; `merge_after_premerge` keeps them
    // out of the early directed pass, so they are re-applied here.
    if let Some(partner) = tile_merge_partner(me) {
        merge(&mut n, num, |v| v == partner);
    }

    // `WorldGen.cs:84906-84929` — the `-2` base-material transition table.
    // A `tileMergeDirt`/`ChecksForMerge` tile that chose no rectangle opens
    // every non-solid slot (`TileMergeAttemptWeird(num, -1, Main.tileSolid)`,
    // `:84911`), then the shared `-2` side/corner table produces the blend
    // rectangle. The port previously skipped this block entirely, so the `-2`
    // marker the dirt arm writes was never consumed and stone/ore/ice/sand
    // under dirt drew the plain interior frame (B01/F1).
    let transition = if td::TILE_MERGE_DIRT.has(me) || td::SET_CHECKS_FOR_MERGE.has(me) {
        for v in n.iter_mut() {
            if *v > -1 && *v != num && !td::TILE_SOLID.has(*v as u16) {
                *v = -1;
            }
        }
        for v in n[..4].iter_mut() {
            if *v > -1 && *v != num {
                *v = -1;
            }
        }
        // `WorldGen.cs:84929` — `tileMergeCulling.Cull` after the open loops:
        // echo-hidden neighbours do not take part in the blend (`a16-fr1-3`).
        cull_invisible_slots(&mut n, world, x, y, show_invisible);
        let nb = Nb {
            up: n[0],
            down: n[1],
            left: n[2],
            right: n[3],
            ul: n[4],
            ur: n[5],
            dl: n[6],
            dr: n[7],
        };
        transition_frame_of(num, lookup, &nb)
    } else {
        None
    };

    // `WorldGen.cs:85756-85900` — the `HasSlopeFrames` arm runs between the
    // type-specific rectangle chain and the generic rule fallback. 421/422 are
    // in neither `tileMergeDirt` nor `ChecksForMerge`, so the C#'s "rectangle
    // already set" guard on the blockType >= 2 half is always satisfied
    // (`transition` is `None` for them).
    let slope_frame = if td::SET_HAS_SLOPE_FRAMES.has(me) {
        let up_t = world.tile(x, y - 1);
        let down_t = world.tile(x, y + 1);
        let left_t = world.tile(x - 1, y);
        let right_t = world.tile(x + 1, y);
        let ul = world.tile(x - 1, y - 1);
        let ur = world.tile(x + 1, y - 1);
        let dl = world.tile(x - 1, y + 1);
        let dr = world.tile(x + 1, y + 1);
        let block_type = if tile.half_brick() {
            1
        } else if tile.slope() == 0 {
            0
        } else {
            tile.slope() as i32 + 1
        };
        let slopes = [
            up_t.map_or(0, |t| t.slope()),
            down_t.map_or(0, |t| t.slope()),
            left_t.map_or(0, |t| t.slope()),
            right_t.map_or(0, |t| t.slope()),
            ul.map_or(0, |t| t.slope()),
            ur.map_or(0, |t| t.slope()),
            dl.map_or(0, |t| t.slope()),
            dr.map_or(0, |t| t.slope()),
        ];
        slope_frame_rect(num, &n, block_type, &slopes)
    } else {
        None
    };

    let (mut fx, mut fy) = if let Some(rect) = transition {
        rect
    } else if let Some(rect) = slope_frame {
        rect
    } else {
        // `WorldGen.cs:85907` — the fallback path opens the non-solid slots and
        // runs `tileMergeCulling.Cull` before the rule mask (`a16-fr1-3`).
        cull_invisible_slots(&mut n, world, x, y, show_invisible);
        let mut mask = 0u8;
        for (i, bit) in [
            UP, DOWN, LEFT, RIGHT, UP_LEFT, UP_RIGHT, DOWN_LEFT, DOWN_RIGHT,
        ]
        .iter()
        .enumerate()
        {
            if n[i] == num {
                mask |= *bit;
            }
        }
        let mut found: Option<(i16, i16)> = None;
        for r in RULES.iter() {
            if mask & r.need == r.want {
                found = Some(r.frames[lookup]);
                break;
            }
        }
        match found {
            Some(rect) => rect,
            // `WorldGen.cs:86278-86294`: the interior fallback.
            None => ([18, 36, 54][lookup], 18),
        }
    };
    // `:86296-86303` — `Main.tileLargeFrames[num] == 1 || == 2` and
    // `num6 == 3` shifts the selected rectangle down one 90-px band.
    if variant == 3 && (large == 1 || large == 2) {
        fy += 90;
    }
    Some((fx, fy))
}

/// Frames every non-important tile in the world (in place).
///
/// `Main.tileFrameImportant` tiles keep the frames stored in the save file.
/// Inactive cells get `WorldGen.TileFrame`'s head cleanup (`WorldGen.cs:82847-82852`:
/// half-brick/block paint+coatings/slope wiped).
///
/// Standing deviation (W4-g83 contract §2, ANALYSIS "The vine draw
/// residuals"): the C# `FrameEverything` runs `TileFrame` per cell — the
/// `CheckVines`/`CheckUnderwaterPlant` dispatch included — while this pass
/// is cosmetic-only (the banded-parallel frame cannot run the killing
/// checks). The vine lifecycle checks ride the edit/growth dispatch
/// (`edit/kill.rs::square_tile_frame`); a generated vine that lost its
/// support stands until the next edit/growth frame touches it.
#[allow(clippy::needless_range_loop)] // `x` also indexes the world, not just `row`
fn frame_world_impl(world: &mut World, edge_guard: bool) -> usize {
    let important = world.frame_important.clone();
    let (w, h) = (world.width as usize, world.height as usize);
    if w <= 2 || h <= 2 {
        return 0;
    }

    // C4: frames depend only on kinds/flags/slopes (and the tile's own
    // `frameNumber` variant), never on other tiles' frames, so a band of rows can
    // be framed in parallel. The immutable world is shared by the tasks; results
    // land in the band buffer and are copied in afterwards. 128 rows is
    // ~3.3 MB of scratch for a 6400-wide world.
    const BAND: usize = 128;
    let mut band = Vec::new();
    let mut framed = 0usize;
    let mut y0 = 1usize;
    while y0 + 1 < h {
        let y1 = (y0 + BAND).min(h - 1);
        let rows = y1 - y0;
        band.clear();
        band.resize(rows * w, (i16::MIN, i16::MIN, 0u8));
        {
            let world = &*world;
            band.par_chunks_mut(w).enumerate().for_each(|(row_i, row)| {
                let y = (y0 + row_i) as i32;
                // One roll stream per row: the port's stand-in for the C#'s
                // `WorldGen.genRand.Next(0, 3)` draws interleaved with worldgen
                // (`WorldGen.cs:83215-83219` — vanilla frames incrementally, the
                // port frames in this one pass). The seed is the ABSOLUTE row
                // `y`: a band-only seed replayed one sequence per band (F7), and
                // the old `(y0 / BAND) + row_i` offset collided across bands
                // (`band + r == (band + 1) + (r - 1)`, rows 127 apart — c3028).
                // Deviation recorded in `docs/ANALYSIS.md`.
                let mut rng = crate::unified_random::UnifiedRandom::new(
                    (world.seed as i32).wrapping_add(y),
                );
                for x in 1..w - 1 {
                    // `WorldGen.TileFrame`'s five-tile edge guard (`:82839`):
                    // no framing and no inactive cleanup for the outer ring.
                    if edge_guard && (x <= 5 || y <= 5 || x + 5 >= w || y as usize + 5 >= h) {
                        continue;
                    }
                    let t = &world.tiles[y as usize * w + x];
                    // B19: the drip kinds are frame-important (so they keep
                    // their stored frames like the C#) but their canonical
                    // frame is 0/0 — frame them anyway so `frame_of_variant`'s
                    // heal reaches pre-fix saves.
                    let drip = matches!(t.kind, 373 | 374 | 375 | 461 | 709);
                    // `TileFrame`'s inactive head (`WorldGen.cs:82847-82852`):
                    // `halfBrick(false); ClearBlockPaintAndCoating(); slope(0)`.
                    // The scan borrows the world immutably, so mark the cell
                    // (i16::MAX) and clear it in the serial copy phase below.
                    if !t.active() {
                        row[x] = (i16::MAX, 0, 0);
                        continue;
                    }
                    // `Main.tileFrameImportant[type]` is the compiled boot
                    // table, while the per-world mirror is only the sparse
                    // boot-statics subset — OR the compiled truth in (as
                    // `reframe_area_inner`/`section_tile_frame` do), otherwise
                    // a generated/fixture world clobbers the stored frames of
                    // frame-important tiles.
                    if !drip
                        && (important.get(t.kind as usize).copied().unwrap_or(false)
                            || crate::tileobject::frame_important(t.kind))
                    {
                        continue;
                    }
                    // Slopes and half bricks frame exactly like full blocks; the draw
                    // pass clips the sprite into the slope/half silhouette.
                    // W4-d109: a `.trwld` v18 load restored the variants — reuse
                    // them (`TileFrame` resetFrame:false, WorldGen.cs:83222);
                    // otherwise the reset roll (`:83215-83219`).
                    // A06-0034 / `WorldGen.cs:82910-82914`: `case 80` runs
                    // `CactusFrame` before the generic reset arm, so a cactus
                    // neither draws `Next(0, 3)` nor rewrites `frameNumber`.
                    // A06-0084 / `:82862-82868`: the drip kinds are
                    // frame-important and never reach the generic roll either
                    // (the 0/0 frame write is only the B19 heal); both use the
                    // `u8::MAX` sentinel to skip the `set_frame_number` store.
                    let no_roll = drip || t.kind == 80;
                    let rolled = if no_roll {
                        0usize
                    } else if world.variants_from_save {
                        world.frame_number(y as usize * w + x) as usize
                    } else {
                        rng.next_range(0, 3) as usize
                    };
                    if let Some((fx, fy)) = frame_of_variant(world, x as i32, y, rolled) {
                        row[x] = (fx, fy, if no_roll { u8::MAX } else { rolled as u8 });
                    }
                }
            });
        }
        for (row_i, row) in band.chunks(w).enumerate() {
            let y = y0 + row_i;
            for x in 1..w - 1 {
                let (fx, fy, variant) = row[x];
                if fx == i16::MIN {
                    continue;
                }
                let idx = y * w + x;
                if fx == i16::MAX {
                    // Inactive cell: `TileFrame`'s head cleanup
                    // (`WorldGen.cs:82847-82852`).
                    clear_inactive_tile_frame(world, idx, x as i32, y as i32);
                    continue;
                }
                let t = &mut world.tiles[idx];
                t.frame_x = fx;
                t.frame_y = fy;
                if variant != u8::MAX {
                    world.set_frame_number(idx, variant);
                }
                framed += 1;
            }
        }
        y0 = y1;
    }
    framed
}

// ---------------------------------------------------------------- walls

/// `Framing.wallFrameLookup` — `(column, row)` cells of the 36 px wall grid for each
/// neighbour mask, with the four `wallFrameNumber` variants. Ported from
/// `Framing.AddWallFrameLookup` (`Framing.cs:119-177`) — the fourth point of each row
/// serves the lazure large-frame walls, whose lookup yields 3
/// (`Framing.cs:383-387`, `lazureTileFrameNumberLookup` − 1).
static WALL_FRAMES: [[(u8, u8); 4]; 20] = [
    [(9, 3), (10, 3), (11, 3), (6, 6)],
    [(6, 3), (7, 3), (8, 3), (4, 6)],
    [(12, 0), (12, 1), (12, 2), (12, 5)],
    [(1, 4), (3, 4), (5, 4), (3, 6)],
    [(9, 0), (9, 1), (9, 2), (9, 5)],
    [(0, 4), (2, 4), (4, 4), (2, 6)],
    [(6, 4), (7, 4), (8, 4), (5, 6)],
    [(1, 2), (2, 2), (3, 2), (3, 5)],
    [(6, 0), (7, 0), (8, 0), (6, 5)],
    [(5, 0), (5, 1), (5, 2), (5, 5)],
    [(1, 3), (3, 3), (5, 3), (1, 6)],
    [(4, 0), (4, 1), (4, 2), (4, 5)],
    [(0, 3), (2, 3), (4, 3), (0, 6)],
    [(0, 0), (0, 1), (0, 2), (0, 5)],
    [(1, 0), (2, 0), (3, 0), (1, 5)],
    [(1, 1), (2, 1), (3, 1), (2, 5)],
    [(6, 1), (7, 1), (8, 1), (7, 5)],
    [(6, 2), (7, 2), (8, 2), (8, 5)],
    [(10, 0), (10, 1), (10, 2), (10, 5)],
    [(11, 0), (11, 1), (11, 2), (11, 5)],
];

/// `Framing.centerWallFrameLookup` — offsets added to mask 15 for fully enclosed walls.
static CENTER_WALL_FRAMES: [[u8; 3]; 3] = [[2, 0, 0], [0, 1, 4], [0, 3, 0]];

/// `Framing.phlebasTileFrameNumberLookup` (`Framing.cs:99-104`) — the
/// `wallLargeFrames == 1` variant override, indexed `[j % 4][i % 3]`, 1-based.
static PHLEBAS_WALL_VARIANTS: [[usize; 3]; 4] = [[2, 4, 2], [1, 3, 1], [2, 2, 4], [1, 1, 3]];

/// `Framing.lazureTileFrameNumberLookup` (`Framing.cs:106-109`) — the
/// `wallLargeFrames == 2` variant override, indexed `[i % 2][j % 2]`, 1-based.
static LAZURE_WALL_VARIANTS: [[usize; 2]; 2] = [[1, 3], [2, 4]];

/// The `Framing.WallFrame` variant selection (`Framing.cs:377-400`): the
/// `Main.wallLargeFrames` lookups replace the caller's variant for the large
/// walls (1 = phlebas, 2 = lazure); every other wall keeps it. The caller
/// stores the returned value — the C# re-stores the lookup for large walls and
/// the roll for reset events.
#[inline]
/// Calls every non-edge cell (C# WorldGen.FrameEverything through the
/// TileFrame five-tile head guard, WorldGen.cs:82839).
pub fn frame_world(world: &mut World) -> usize {
    frame_world_impl(world, true)
}

fn wall_variant_of(world: &World, x: i32, y: i32, wall: u16, variant: usize) -> usize {
    match td::WALL_LARGE_FRAMES
        .get(wall as usize)
        .copied()
        .unwrap_or(0)
    {
        1 => PHLEBAS_WALL_VARIANTS[y.rem_euclid(4) as usize][x.rem_euclid(3) as usize] - 1,
        2 => LAZURE_WALL_VARIANTS[x.rem_euclid(2) as usize][y.rem_euclid(2) as usize] - 1,
        _ => variant,
    }
}

/// The reset roll of `Framing.WallFrame` (`Framing.cs:388-395`):
/// `genRand.Next(0, 3)`, with the wall-21 quirk — a second `Next(2)` draw
/// forces variant 2 half the time. Wall 21 is the wood fence's wall id, whose
/// sheet carries no first-variant column.
fn wall_reset_roll(rng: &mut crate::unified_random::UnifiedRandom, wall: u16) -> usize {
    let mut rolled = rng.next_range(0, 3) as usize;
    if wall == 21 && rng.next_max(2) == 0 {
        rolled = 2;
    }
    rolled
}

/// The variant a RESET event stores, in the C# order (`Framing.cs:377-400`):
/// the `wallLargeFrames == 1|2` lookups run **before** the `resetFrame` roll,
/// so a large-frame wall draws nothing from `genRand` (B07/F8). Returns 0 for
/// those walls; [`wall_variant_of`] replaces it with the lookup value, so the
/// passed-back number is discarded.
#[inline]
fn wall_reset_variant(rng: &mut crate::unified_random::UnifiedRandom, wall: u16) -> usize {
    match td::WALL_LARGE_FRAMES
        .get(wall as usize)
        .copied()
        .unwrap_or(0)
    {
        1 | 2 => 0,
        _ => wall_reset_roll(rng, wall),
    }
}

/// `Framing.WallFrame`'s neighbour test (`Framing.cs:343-376`): a neighbour
/// joins the mask when it carries a wall OR is an active `TruncatesWalls`
/// tile (`TileID.cs:365`: 54/328/459/748 — glass & co. cut the wall edge), and
/// is not echo-coated invisible (`tile2.invisibleWall()`, `Tile.cs:545-548`).
/// `show_invisible` is `Main.ShouldShowInvisibleBlocksAndWalls()` (`Main.cs:
/// 59650-59657`: the EchoMonolith / the 4409 accessory); the signal lives in
/// the app layer, so the plain entry points read it as false (the
/// `render/tile_cracks.rs` precedent) and the visible-wall mask is reachable
/// through [`wall_frame_of_showing_invisible`].
fn wall_mask_neighbour(world: &World, x: i32, y: i32, show_invisible: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    (t.wall != 0 || (t.active() && td::SET_TRUNCATES_WALLS.has(t.kind)))
        && (show_invisible || !world.invisible_wall(x, y))
}

/// `Framing.WallFrame`'s head gates (`Framing.cs:328-342`), the mutating
/// half: an out-of-range wall id clamps to 0 (`wall >= WallID.Count`), and a
/// wall-less tile clears its wall paint + coatings (`wallColor(0)` +
/// `ClearWallPaintAndCoating()`, `Tile.cs:911-916` — paint, fullbright and
/// invisible bits; the port's extras byte 0x1f/0x80/0x40). Returns whether
/// the tile still carries a wall to frame.
fn wall_frame_head(world: &mut World, x: i32, y: i32) -> bool {
    // `Framing.cs:328` — the C# head returns before any mutation on the world
    // border (`i <= 0 || j <= 0 || i >= maxTilesX-1 || j >= maxTilesY-1`);
    // without this the section loop's `x0 - 1` (`x == 0`) columns cleared wall
    // paint/coatings the C# never touches.
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return false;
    }
    let Some(t) = world.tile_mut(x, y) else {
        return false;
    };
    if t.wall as usize >= td::WALL_COUNT {
        t.wall = 0; // Framing.cs:332-335
    }
    if t.wall == 0 {
        let idx = world.index(x, y);
        let b = world.extras_at(idx);
        world.set_extras_at(idx, b & !(0x1f | 0x40 | 0x80)); // Framing.cs:337-342
        return false;
    }
    true
}

/// `Framing.WallFrame` for one tile, with the caller's `wallFrameNumber`
/// variant (the reset roll or the stored read). Returns the 36 px cell and the
/// effective variant (the large-frame lookups replace it), which the caller
/// stores. `None` when there is no wall.
fn wall_frame_of_variant(
    world: &World,
    x: i32,
    y: i32,
    variant: usize,
    show_invisible: bool,
) -> Option<((u8, u8), usize)> {
    // `Framing.cs:328-331`: the world border (and null cells) return early.
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return None;
    }
    let tile = world.tile(x, y)?;
    if tile.wall == 0 || tile.wall as usize >= td::WALL_COUNT {
        // The clamp/reset mutation lives in `wall_frame_head`; this pure
        // read treats the clamped id as wall-less (Framing.cs:332-342).
        return None;
    }
    let mut mask = 0u8;
    if wall_mask_neighbour(world, x, y - 1, show_invisible) {
        mask |= 1;
    }
    if wall_mask_neighbour(world, x - 1, y, show_invisible) {
        mask |= 2;
    }
    if wall_mask_neighbour(world, x + 1, y, show_invisible) {
        mask |= 4;
    }
    if wall_mask_neighbour(world, x, y + 1, show_invisible) {
        mask |= 8;
    }
    if mask == 15 {
        mask += CENTER_WALL_FRAMES[x.rem_euclid(3) as usize][y.rem_euclid(3) as usize];
    }
    let variant = wall_variant_of(world, x, y, tile.wall, variant).min(3);
    Some((WALL_FRAMES[mask as usize][variant], variant))
}

/// `Framing.WallFrame(i, j)` with `resetFrame: false` (`Framing.cs:399`) — the
/// stored `wallFrameNumber` variant is reused. `None` when there is no wall.
/// Reads the live `Main.ShouldShowInvisibleBlocksAndWalls()` mirror
/// (`Framing.cs:344`, see [`set_show_invisible_blocks_and_walls`]);
/// [`wall_frame_of_showing_invisible`] stays the explicit-`true` entry.
pub fn wall_frame_of(world: &World, x: i32, y: i32) -> Option<(u8, u8)> {
    // `Framing.cs:328-331` — the border guard runs before the index read.
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return None;
    }
    let variant = world.wall_frame_number(world.index(x, y)) as usize;
    Some(wall_frame_of_variant(world, x, y, variant, show_invisible_blocks_and_walls())?.0)
}

/// [`wall_frame_of`] with `Main.ShouldShowInvisibleBlocksAndWalls()` threaded
/// (`Framing.cs:344/348`): echo-coated invisible walls join the neighbour
/// mask instead of being culled (`a16-fr4-1`). The app layer owns the signal
/// (`render/tile_cracks.rs`-style `show_invisible`), so the callers that hold
/// it pass it here; the plain entry stays the hidden-echo path.
pub fn wall_frame_of_showing_invisible(world: &World, x: i32, y: i32) -> Option<(u8, u8)> {
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return None;
    }
    let variant = world.wall_frame_number(world.index(x, y)) as usize;
    Some(wall_frame_of_variant(world, x, y, variant, true)?.0)
}

/// Re-frames a small square after a tile edit. Only the affected area is touched, so
/// mining/placing does not need a full-world framing pass.
///
/// The `reset` flag is `SquareTileFrame(i, j, resetFrame)`'s (default `true`,
/// `WorldGen.cs:81694-81705`): the centre tile re-rolls its variant from the world's
/// framing stream when set (`TileFrame(i, j, resetFrame)` at `:81700` /
/// `Framing.WallFrame(i, j, resetFrame)` at `:81713`), while the ring re-frames
/// with the stored variants (the `TileFrame`/`WallFrame` calls at `:81696-81717`
/// default to `resetFrame: false`). The square stays a superset of the C#
/// 3×3 ring; the edit callers pass radius 1-4, while the desert `CleanupArea`
/// pass uses [`reframe_rect_cross`] for its non-square hive rectangle.
pub fn reframe_area(world: &mut World, cx: i32, cy: i32, radius: i32, reset: bool) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        true,
        true,
        false,
    )
}

/// The `WorldGen.SquareTileFrame`-only half (`WorldGen.cs:81694-81705`): it walks
/// `WorldGen.TileFrame` nine times and NEVER calls `Framing.WallFrame`
/// (that is the separate `SquareWallFrame`, `WorldGen.cs:81707-81718`). The wall behind
/// an edited tile therefore keeps its id, paint and `wallFrame*`. Use this
/// where the C# path is a bare `SquareTileFrame` (tile edits, growth arms);
/// [`reframe_area`] stays the combined tile+wall helper the wall-edit
/// callers (`edit/wall.rs`) use for `SquareWallFrame`.
pub fn reframe_tiles_area(world: &mut World, cx: i32, cy: i32, radius: i32, reset: bool) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        true,
        false,
        false,
    )
}

/// Tile-only rectangle (`WorldGen.OpenDoor`'s 4x4 tail, `WorldGen.cs:38194-38200`,
/// and `WorldGen.CloseDoor`'s 3x4 tail, `:32211-32217`): an inclusive bare
/// `TileFrame(m, n)` walk (`resetFrame` default false, no `Framing.WallFrame`
/// half), x-outer / y-inner with the stored variants. Unlike [`reframe_rect`]
/// it neither re-rolls nor touches walls; the tile counterpart of
/// [`reframe_walls_area`] (c2976/F567).
pub fn reframe_tiles_rect(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> Vec<crate::torch::TorchKill> {
    reframe_area_inner(world, x0, y0, x1, y1, None, false, true, false, false)
}

/// The `WorldGen.SquareWallFrame`-only half (`WorldGen.cs:81707-81718`): it walks
/// `Framing.WallFrame` nine times and NEVER frames the tiles — the wall
/// edit/refusal tails of `WorldGen.KillWall` use it (`:60396` success,
/// `:60397` fail). B3-14: the failed hammer tick still reframes the wall.
pub fn reframe_walls_area(world: &mut World, cx: i32, cy: i32, radius: i32, reset: bool) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        false,
        true,
        false,
    )
}

/// [`reframe_tiles_area`] drawing the centre reset roll from the caller's
/// `genRand` stream (the pass / Convert stream) instead of `world.frame_rng`:
/// `WorldGen.Convert_ActuallyConvert{Torch,Tile}`'s `SquareTileFrame(x, y)`
/// (`WorldGen.cs:56861`/`:56878`) runs on the ambient `WorldGen.genRand`.
pub fn reframe_tiles_area_with_rng(
    world: &mut World,
    cx: i32,
    cy: i32,
    radius: i32,
    reset: bool,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner_rng(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        true,
        false,
        false,
        Some(rng),
    )
}

/// [`reframe_walls_area`] drawing the centre reset roll from the caller's
/// `genRand` stream (the worldgen pass `Rng.0`) instead of `world.frame_rng`:
/// `Actions.PlaceWall`'s `WorldGen.SquareWallFrame` and the pit's per-cell
/// `SquareWallFrame(x, j-1)/(x, j)` run inside a worldgen pass, where C#
/// `WorldGen.genRand` is `Main.rand` (the pass stream, `GenBase.cs:9`).
pub fn reframe_walls_area_with_rng(
    world: &mut World,
    cx: i32,
    cy: i32,
    radius: i32,
    reset: bool,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner_rng(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        false,
        true,
        false,
        Some(rng),
    )
}

/// [`reframe_tiles_area`] drawing the centre reset roll from the caller's
/// `genRand` stream (`WorldGen.genRand` == `Main.rand`) instead of
/// `world.frame_rng`: the `WorldGen.Convert` arms (`Convert_ActuallyConvertTile`
/// -> `SquareTileFrame`, `WorldGen.cs:56878`; torch :56861) draw the ambient
/// stream, so the Convert walk threads its caller `rng` here.
pub fn reframe_tiles_area_rng(
    world: &mut World,
    cx: i32,
    cy: i32,
    radius: i32,
    reset: bool,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    let r = radius.max(1);
    reframe_area_inner_rng(
        world,
        cx - r,
        cy - r,
        cx + r,
        cy + r,
        Some((cx, cy)),
        reset,
        true,
        false,
        false,
        Some(rng),
    )
}

/// [`reframe_walls_area_with_rng`] under the Convert-arm name: the
/// `Convert_ActuallyConvertWall` -> `SquareWallFrame` (`WorldGen.cs:56894`)
/// reset roll draws the caller's `genRand` stream.
pub fn reframe_walls_area_rng(
    world: &mut World,
    cx: i32,
    cy: i32,
    radius: i32,
    reset: bool,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    reframe_walls_area_with_rng(world, cx, cy, radius, reset, rng)
}

/// Re-frames an inclusive rectangle after a bulk edit (`DesertBiome.CleanupArea`,
/// `DesertBiome.cs:55-70`): the C# loops `[left-20, right+20) × [top-20,
/// bottom+20)` calling `WorldGen.SquareWallFrame(i, j)` +
/// `WorldUtils.TileFrame(i, j, frameNeighbors: true)` on every cell. The band is
/// not square (`Hive.Height` ≈ 2·`Hive.Width`), so a single radius cannot cover
/// it — this entry walks the explicit rectangle with the same per-cell mechanics
/// as [`reframe_area`]. `SquareWallFrame`/`SquareTileFrame` default
/// `resetFrame = true`, so the C# re-rolls the variant of EVERY cell (each cell
/// is the centre of its own 3×3 square); the pass therefore sets
/// `reset_every_cell`, not a single rectangle-centre reset (`a16-fr4-2`).
pub fn reframe_rect(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    reset: bool,
) -> Vec<crate::torch::TorchKill> {
    reframe_area_inner(world, x0, y0, x1, y1, None, reset, true, true, true)
}

/// `WorldGen.RangeFrame(startX, startY, endX, endY)` (`WorldGen.cs:81909-81922`):
/// the inclusive rectangle `[startX-1 ..= endX+1] × [startY-1 ..= endY+1]`
/// walked x-outer/y-inner, each cell running `WorldGen.TileFrame(i, j)`
/// (`resetFrame: false`: the single-cell `TileFrameImportant` `Check*` dispatch
/// [`crate::edit::tile_frame_at`] PLUS the runtime `TileFrameCosmetic` /
/// `CheckTorch` tail that dispatcher leaves out, `:82862-82891`/`:86490-86494`)
/// followed by `Framing.WallFrame(i, j)` (`Framing.cs:399`, stored variant, no
/// reset roll). Returns the non-blank `TileKill` records (nested `Check*`
/// drops/events) for the caller to resolve; `rng` is the active `Main.rand`
/// stream. A09-0288.
pub fn range_frame(
    world: &mut World,
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::edit::TileKill> {
    let show_invisible = show_invisible_blocks_and_walls();
    let mut kills = Vec::new();
    for x in (start_x - 1)..=(end_x + 1) {
        for y in (start_y - 1)..=(end_y + 1) {
            // `WorldGen.TileFrame(i, j)` (`:82837-82897`) — the important
            // `Check*` dispatch (skips 5-tile edge cells itself).
            let mut destroy_object = false;
            let mut kill = crate::edit::TileKill::default();
            crate::edit::tile_frame_at(world, x, y, &mut destroy_object, &mut kill, rng);
            // The runtime `TileFrameCosmetic` + `CheckTorch` half for this one
            // cell (important tiles are skipped there; torches are checked).
            for tk in reframe_area_inner_rng(
                world, x, y, x, y, None, false, true, false, false, None,
            ) {
                kill.object_drops.push(crate::edit::ObjectDrop {
                    prefix: None,
                    style: i32::from(tk.frame_y) / 22,
                    tile_kind: tk.kind,
                    x: tk.x,
                    y: tk.y,
                    item: None,
                });
            }
            // `Framing.WallFrame(i, j)` with the stored `wallFrameNumber`.
            if wall_frame_head(world, x, y) {
                let idx = world.index(x, y);
                let variant = world.wall_frame_number(idx) as usize;
                if let Some(((col, row), effective)) =
                    wall_frame_of_variant(world, x, y, variant, show_invisible)
                {
                    world.set_wall_frame_number(idx, effective as u8);
                    let t = &mut world.tiles[idx];
                    t.set_wall_frame(col, t.wall_row());
                    t.set_wall_frame(t.wall_col(), row);
                }
            }
            if !kill.is_blank() {
                kills.push(kill);
            }
        }
    }
    kills
}

/// `DesertBiome.CleanupArea` (`DesertBiome.cs:55-70`): the walked rectangle runs
/// `for (i = Left-20; i < Right+20; i++) for (j = Top-20; j < Bottom+20; j++)`
/// — x OUTER, y INNER — and per cell `WorldGen.SquareWallFrame(i, j)`
/// (`WorldGen.cs:81707-81717`: nine `Framing.WallFrame` calls, reset only at
/// the centre) followed by `WorldUtils.TileFrame(i, j, frameNeighbors: true)`
/// (`WorldUtils.cs:79-89`: five `WorldGen.TileFrame(resetFrame: true)` visits —
/// the centre and its four cardinals). So the C# re-rolls a shared cell once
/// per visiting neighbour and frames a one-cell ring outside the walked rect.
/// c3029: the loop was y-outer/x-inner and the wall half only framed the centre
/// cell instead of the full 3×3 `SquareWallFrame`.
pub fn reframe_rect_cross(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> Vec<crate::torch::TorchKill> {
    reframe_rect_cross_rng(world, x0, y0, x1, y1, None)
}

/// [`reframe_rect_cross`] drawing every reset roll from the caller's `genRand`
/// stream (the Full Desert pass `Rng.0`) instead of `world.frame_rng`: the C#
/// `CleanupArea` runs inside the pass, where `WorldGen.genRand` is the pass
/// stream (`Main.rand`).
pub fn reframe_rect_cross_with_rng(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Vec<crate::torch::TorchKill> {
    reframe_rect_cross_rng(world, x0, y0, x1, y1, Some(rng))
}

fn reframe_rect_cross_rng(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    mut pass_rng: Option<&mut crate::unified_random::UnifiedRandom>,
) -> Vec<crate::torch::TorchKill> {
    let mut torch_kills = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            // `DesertBiome.cs:64` — `i > 0 && i < maxTilesX - 1`, likewise j.
            if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
                continue;
            }
            // `:66` — `WorldGen.SquareWallFrame(i, j)` (`WorldGen.cs:81707-81717`):
            // the centre cell resets its wall variant and the eight ring cells
            // re-frame from their stored variants.
            reframe_area_inner_rng(
                world,
                x - 1,
                y - 1,
                x + 1,
                y + 1,
                Some((x, y)),
                true,
                false,
                true,
                false,
                pass_rng.as_deref_mut(),
            );
            // `:67` — `WorldUtils.TileFrame(i, j, frameNeighbors: true)`.
            for (cx, cy) in [(x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                torch_kills.extend(reframe_area_inner_rng(
                    world,
                    cx,
                    cy,
                    cx,
                    cy,
                    Some((cx, cy)),
                    true,
                    true,
                    false,
                    false,
                    pass_rng.as_deref_mut(),
                ));
            }
        }
    }
    torch_kills
}

/// `WorldGen.TileFrame`'s five-tile edge guard (`WorldGen.cs:82839`): no
/// framing, inactive clear or torch check within five tiles of any edge.
#[inline]
fn tile_frame_edge(x: i32, y: i32, world: &World) -> bool {
    x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5
}

/// `WorldGen.TileFrame`'s inactive head (`WorldGen.cs:82847-82852`):
/// `halfBrick(false); ClearBlockPaintAndCoating(); slope(0)`. The port has no
/// `invisibleBlock` tile bit — Echo rides the world's sparse extras byte.
fn clear_inactive_tile_frame(world: &mut World, idx: usize, x: i32, y: i32) {
    let t = &mut world.tiles[idx];
    t.flags &= !crate::tile::FLAG_HALF_BRICK;
    t.set_paint(0);
    t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    t.set_slope(0);
    world.set_invisible_block(x, y, false);
}

/// `Main.ShouldShowInvisibleBlocksAndWalls()` (`Main.cs:59650-59657`) for the
/// edit-time reframes (`Framing.cs:344`, `WorldGen.cs:86351`). The app layer
/// owns the per-frame signal (scene metrics + the sight accessory); it mirrors
/// it here so the `reframe_*` helpers (whose callers live in tr-core and have
/// no app state) read the live value the way the C# reads its static. Default
/// false keeps the hidden-Echo path.
static SHOW_INVISIBLE_BLOCKS_AND_WALLS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Mirror `Main.ShouldShowInvisibleBlocksAndWalls()` into the edit-time
/// reframes (called by the app frame loop after the scene scan).
pub fn set_show_invisible_blocks_and_walls(show: bool) {
    SHOW_INVISIBLE_BLOCKS_AND_WALLS.store(show, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
pub(crate) fn show_invisible_blocks_and_walls() -> bool {
    SHOW_INVISIBLE_BLOCKS_AND_WALLS.load(std::sync::atomic::Ordering::Relaxed)
}

/// `WorldGen.TileFrameCosmetic`'s recursive neighbour tail (`WorldGen.cs:86306-86325`):
/// a generic block whose frame changed on BOTH axes (with a valid old frame)
/// re-frames its four cardinal neighbours left, right, up, down with
/// `resetFrame: false`, while `tileReframeCount < 25`. `count` is the C#
/// `tileReframeCount` AFTER the caller's `tileReframeCount++` (`:86308`), i.e.
/// 1 from the top-level `TileFrameCosmetic` call.
fn reframe_generic_neighbours(
    world: &mut World,
    x: i32,
    y: i32,
    count: u32,
    show_invisible: bool,
) {
    for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
        reframe_cosmetic_cell(world, nx, ny, count, show_invisible);
    }
}

/// The rope arm's neighbour re-frame requests (`WorldGen.cs:83434-83441`):
/// `up == -1` → `TileFrame(i, j-1)`, `down == -1` → `TileFrame(i, j+1)`.
/// The rope kinds are outside every generic merge family, so the arm's input
/// slots are `merge_slots`' (already slope-adjusted) sides; the arm itself
/// yields the post-slots the request test reads.
fn rope_arm_reframes(world: &World, x: i32, y: i32, tile: &Tile) -> (bool, bool) {
    let me = framing_type(tile.kind);
    let num = me as i32;
    let n = merge_slots(world, x, y, tile, me, num);
    let (up, down, _, _) =
        crate::framing_rope::rope_frame_arm(world, x, y, num, n[0], n[1], n[2], n[3]);
    crate::framing_rope::rope_neighbour_reframes(up, down)
}

/// One rope-arm neighbour `TileFrame(x, y)` request (`WorldGen.cs:83434-83441`),
/// the framing layer's half: the five-tile edge guard (`:82839`), the inactive
/// head cleanup (`:82847-82852`), else the stored-variant cosmetic reframe
/// (`:82891`). `count` is the symbolic `tileReframeCount` (cap 25).
fn reframe_rope_neighbour(
    world: &mut World,
    x: i32,
    y: i32,
    count: u32,
    show_invisible: bool,
) {
    if count >= 25 || tile_frame_edge(x, y, world) {
        return;
    }
    let idx = world.index(x, y);
    if !world.tiles[idx].active() {
        clear_inactive_tile_frame(world, idx, x, y);
        return;
    }
    reframe_cosmetic_cell(world, x, y, count, show_invisible);
}

/// Run the rope arm's two neighbour requests (`WorldGen.cs:83434-83441`) for
/// cell `(x, y)` before its own frame write (`:86304`).
fn reframe_rope_neighbours(
    world: &mut World,
    x: i32,
    y: i32,
    idx: usize,
    kind: u16,
    count: u32,
    show_invisible: bool,
) {
    if !td::TILE_ROPE.has(kind) {
        return;
    }
    let tile = world.tiles[idx];
    let (up, down) = rope_arm_reframes(world, x, y, &tile);
    // `TileFrame(i, j - 1)` / `TileFrame(i, j + 1)` (`:83434-83441`) run at the
    // caller's `tileReframeCount` (the C# counter is incremented only in the
    // generic tail at `:86308`).
    if up {
        reframe_rope_neighbour(world, x, y - 1, count, show_invisible);
    }
    if down {
        reframe_rope_neighbour(world, x, y + 1, count, show_invisible);
    }
}

/// One recursive `TileFrameCosmetic(i, j, tile)` call of the neighbour cascade
/// (`WorldGen.cs:86315-86318`): border, inactive and frame-important cells
/// return (`WorldGen.cs:82901-82909`); the stored `frameNumber` variant is
/// reused (`resetFrame: false`).
fn reframe_cosmetic_cell(
    world: &mut World,
    x: i32,
    y: i32,
    count: u32,
    show_invisible: bool,
) {
    if x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1 {
        return;
    }
    let Some(t) = world.tile(x, y) else {
        return;
    };
    let (active, kind, old_x, old_y) = (t.active(), t.kind, t.frame_x, t.frame_y);
    if !active {
        return;
    }
    if matches!(kind, 373 | 374 | 375 | 461 | 709)
        || world.frame_important.get(kind as usize).copied().unwrap_or(false)
        || crate::tileobject::frame_important(kind)
    {
        return;
    }
    let idx = world.index(x, y);
    let variant = world.frame_number(idx) as usize;
    let Some((fx, fy)) =
        frame_of_variant_with_show_invisible(world, x, y, variant, show_invisible)
    else {
        return;
    };
    reframe_rope_neighbours(world, x, y, idx, kind, count, show_invisible);
    {
        let t = &mut world.tiles[idx];
        t.frame_x = fx;
        t.frame_y = fy;
    }
    // `case 80` -> `CactusFrame` (`WorldGen.cs:57112-57120`): a changed frame
    // re-frames the four cardinal neighbours (left, up, down, right) with the
    // stored variant; `CactusFrame` does not increment `tileReframeCount`.
    // The `SelfFrame8Way` arm does not recurse (`:86344`).
    if kind == 80 {
        if fx != old_x || fy != old_y {
            cactus_neighbour_tail(world, x, y, count);
        }
    } else if !uses_self_frame_8way(kind)
        && fx != old_x
        && fy != old_y
        && old_x >= 0
        && old_y >= 0
        && count + 1 < 25
    {
        reframe_generic_neighbours(world, x, y, count + 1, show_invisible);
    }
}

/// `WorldGen.CactusFrame`'s changed-frame tail (`WorldGen.cs:57112-57120`): the
/// four cardinal neighbours are re-framed with their stored variant in the C#
/// order left, up, down, right. `count` is the current `tileReframeCount`
/// (`CactusFrame` itself does not increment it).
pub(crate) fn cactus_neighbour_tail(world: &mut World, x: i32, y: i32, count: u32) {
    let show_invisible = show_invisible_blocks_and_walls();
    for (nx, ny) in [(x - 1, y), (x, y - 1), (x, y + 1), (x + 1, y)] {
        reframe_cosmetic_cell(world, nx, ny, count, show_invisible);
    }
}

fn reframe_area_inner(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    centre: Option<(i32, i32)>,
    reset: bool,
    with_tiles: bool,
    with_walls: bool,
    reset_every_cell: bool,
) -> Vec<crate::torch::TorchKill> {
    reframe_area_inner_rng(
        world,
        x0,
        y0,
        x1,
        y1,
        centre,
        reset,
        with_tiles,
        with_walls,
        reset_every_cell,
        None,
    )
}

// `WorldGen.generatingWorld` (`WorldGen.cs:4250`): true for the whole
// `GenerateWorld` run (`:11099`, cleared in the `finally` at `:11120`). The
// worldgen pass loop (`worldgen::pipeline::apply_step`) arms this depth
// counter, so every framing helper reached from a pass — `CleanupArea`,
// `Convert`, `GERunner`, `SpreadGrass`, the `KillTile` tails — sees the C#
// `if (!generatingWorld && ...) TileFrameCosmetic(...)` gate
// (`WorldGen.cs:82889`): no `Next(0, 3)` variant roll and no generic frame
// rewrite while generating (A06-0007). Strictly generation-only; the
// load-settle `isGeneratingOrLoadingWorld` flag is a separate counter
// (`edit::with_generating_or_loading`).
thread_local! {
    static GENERATING_WORLD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `WorldGen.generatingWorld` for the cosmetic `TileFrame` gate
/// (`WorldGen.cs:82889`, A06-0007).
pub(crate) fn generating_world() -> bool {
    GENERATING_WORLD.with(|d| d.get() > 0)
}

/// Runs `f` under `WorldGen.generatingWorld = true`. Panic-safe: the guard
/// restores the previous depth on drop.
pub(crate) fn with_generating_world<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(u32);
    impl Drop for Restore {
        fn drop(&mut self) {
            GENERATING_WORLD.with(|d| d.set(self.0));
        }
    }
    let prev = GENERATING_WORLD.with(|d| {
        let p = d.get();
        d.set(p + 1);
        p
    });
    let _restore = Restore(prev);
    f()
}

/// The body of [`reframe_area_inner`] with an explicit `genRand` stream:
/// `pass_rng = Some` draws every reset roll from the worldgen pass stream
/// (`Main.rand`, what C# `WorldGen.genRand` is inside a pass — `GenBase.cs:9`),
/// `None` keeps the runtime `world.frame_rng` stand-in.
#[allow(clippy::too_many_arguments)]
fn reframe_area_inner_rng(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    centre: Option<(i32, i32)>,
    reset: bool,
    with_tiles: bool,
    with_walls: bool,
    reset_every_cell: bool,
    mut pass_rng: Option<&mut crate::unified_random::UnifiedRandom>,
) -> Vec<crate::torch::TorchKill> {
    let show_invisible = show_invisible_blocks_and_walls();
    let mut walls = Vec::new();
    let mut torch_kills = Vec::new();
    // `WorldGen.SquareTileFrame` / `SquareWallFrame` (`WorldGen.cs:81694-81718`)
    // walk their 3×3 x-OUTER, y-inner: `(i-1,j-1), (i-1,j), (i-1,j+1), (i,j-1),
    // (i,j), (i,j+1), (i+1,j-1), (i+1,j), (i+1,j+1)`. The port looped y-outer
    // until c3030, which reversed the order-sensitive `frame_rng` draws and
    // neighbour `frameY` reads.
    let (xa, xb) = (x0.max(1), x1.min(world.width - 2));
    let (ya, yb) = (y0.max(1), y1.min(world.height - 2));
    for x in xa..=xb {
        for y in ya..=yb {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            let idx = world.index(x, y);
            let (active, kind) = (t.active(), t.kind);
            // `SquareTileFrame`'s centre-only reset: the roll happens where the
            // C# passes `resetFrame` — the centre tile/wall — and is consumed
            // from `world.frame_rng` (the port's `genRand` stand-in). A bulk
            // rectangle pass (`reframe_rect`) is 3×3-per-cell in the C#, so
            // every cell is a centre there (`a16-fr4-2`).
            let is_centre = reset_every_cell || centre == Some((x, y));
            // `:82839` — `TileFrame` returns inside the five-tile edge: no
            // frame, no inactive clear, no torch check. The wall half
            // (`SquareWallFrame`) has no such guard and still runs below.
            let tile_edge = tile_frame_edge(x, y, world);
            if with_tiles && !tile_edge {
                let mut drip_killed = false;
                if !active {
                    // `:82847-82852` — wipe the stale half-brick/paint/
                    // coating/slope of an empty cell BEFORE the active return.
                    clear_inactive_tile_frame(world, idx, x, y);
                } else if td::SET_IS_A_DRIP_TILE.has(kind) {
                    // `:86603-86611` — `TileFrameImportant`'s IsADripTile arm:
                    // the drip needs an active solid non-solidTop, non-bottom
                    // slope tile above; otherwise `KillTile(i, j)` clears it
                    // (`:64514-64519`). The placement tail (`PlaceTile`'s
                    // `SquareTileFrame`, `:60858`) reaches this arm.
                    let above = world.tile(x, y - 1).copied().unwrap_or_default();
                    if !(above.active()
                        && !above.bottom_slope()
                        && td::TILE_SOLID.has(above.kind)
                        && !td::TILE_SOLID_TOP.has(above.kind))
                    {
                        crate::edit::remove_tile(world, x, y);
                        drip_killed = true;
                    }
                } else if !(world.frame_important.get(kind as usize).copied().unwrap_or(false)
                    || crate::tileobject::frame_important(kind))
                    && !generating_world()
                {
                    // `WorldGen.cs:82889` — `if (!generatingWorld && ...)
                    // TileFrameCosmetic(i, j, tile, resetFrame)`: while
                    // generating, a generic tile gets NO variant roll
                    // (`:83217`) and NO frame rewrite (A06-0007). The
                    // inactive cleanup, the drip arm above and `CheckTorch`
                    // below are the C# `TileFrame`/`TileFrameImportant` halves
                    // that still run under generatingWorld.
                    // `Main.tileFrameImportant[type]` is the compiled boot
                    // table (`Main.cs:1429`); the per-world mirror is only a
                    // partial boot-statics subset (`boot_statics`), so OR the
                    // compiled truth in — otherwise a generated/fixture world
                    // generic-frames a frame-important tile and clobbers its
                    // stored frames (the 549 re-roll, the 138 boulder frames).
                    // A06-0003 / `WorldGen.cs:82910-82914`, `:83215-83219`:
                    // `TileFrameCosmetic`'s `case 80` dispatches to
                    // `CactusFrame(i, j)` BEFORE the generic merge chain, so a
                    // cactus centre never draws the `resetFrame` roll
                    // (`genRand.Next(0, 3)`) and never rewrites `frameNumber`
                    // — only the generic/self-frame arms do.
                    let variant = if is_centre && reset && kind != 80 {
                        let rolled = match pass_rng.as_mut() {
                            Some(r) => r.next_range(0, 3) as usize,
                            None => world.frame_rng.next_range(0, 3) as usize,
                        };
                        world.set_frame_number(idx, rolled as u8);
                        rolled
                    } else {
                        world.frame_number(idx) as usize
                    };
                    let old = (world.tiles[idx].frame_x, world.tiles[idx].frame_y);
                    if let Some((fx, fy)) =
                        frame_of_variant_with_show_invisible(world, x, y, variant, show_invisible)
                    {
                        // C# writes `frameX/frameY` per cell as `TileFrame`
                        // runs (`WorldGen.cs:86304-86305`), and the 165/693 merges
                        // read a neighbour's stored `frameY` (`:83096-83140`,
                        // `:83157-83209`) — so later cells of this square must
                        // see this write. Buffering the whole square until
                        // after the scan left them stale (F9).
                        // `WorldGen.cs:83434-83441` — the rope arm's neighbour
                        // requests, before the frame write.
                        reframe_rope_neighbours(world, x, y, idx, kind, 0, show_invisible);
                        {
                            let t = &mut world.tiles[idx];
                            t.frame_x = fx;
                            t.frame_y = fy;
                        }
                        // `WorldGen.cs:57112-57120` — a changed `CactusFrame`
                        // re-frames its four cardinal neighbours (left, up,
                        // down, right).
                        if kind == 80 {
                            if fx != old.0 || fy != old.1 {
                                cactus_neighbour_tail(world, x, y, 0);
                            }
                        } else if !uses_self_frame_8way(kind)
                            && fx != old.0
                            && fy != old.1
                            && old.0 >= 0
                            && old.1 >= 0
                        {
                            // `WorldGen.cs:86306-86325` — a generic block whose
                            // frame changed on both axes re-frames its four
                            // cardinal neighbours (the 165/693 cascade).
                            reframe_generic_neighbours(world, x, y, 1, show_invisible);
                        }
                    }
                }
                // `WorldGen.TileFrame` → `TileFrameImportant` → `CheckTorch(i, j)`
                // (`WorldGen.cs:86490-86494`) runs INLINE at this cell, before the
                // next cell of the scan frames (c27995); it is not deferred.
                if active && !drip_killed && td::SET_TORCHES.has(kind) {
                    if let Some(kill) = crate::torch::check_torch(world, x, y) {
                        torch_kills.push(kill);
                    }
                }
            }
            if with_walls {
                // `Framing.cs:328-342`: the head runs for EVERY tile (the wall
                // clamp and the wall-less paint/coating reset), before any
                // roll. This is `SquareWallFrame`'s half — a bare
                // `SquareTileFrame` (the tile-only entry) never runs it.
                let has_wall = wall_frame_head(world, x, y);
                if has_wall {
                    let wall = world.tiles[idx].wall;
                    let variant = if is_centre && reset {
                        match pass_rng.as_mut() {
                            Some(r) => wall_reset_variant(&mut **r, wall),
                            None => wall_reset_variant(&mut world.frame_rng, wall),
                        }
                    } else {
                        world.wall_frame_number(idx) as usize
                    };
                    if let Some(((col, row), effective)) =
                        wall_frame_of_variant(world, x, y, variant, show_invisible)
                    {
                        // The large-frame lookups re-store their value even on
                        // the resetFrame=false path (`Framing.cs:378-388` runs
                        // before the reset branch); for normal walls this
                        // writes the stored value back unchanged.
                        world.set_wall_frame_number(idx, effective as u8);
                        walls.push((x, y, (col, row)));
                    }
                }
            }
        }
    }
    for (x, y, (col, row)) in walls {
        let idx = world.index(x, y);
        let t = &mut world.tiles[idx];
        t.set_wall_frame(col, t.wall_row());
        t.set_wall_frame(t.wall_col(), row);
    }
    torch_kills
}

/// `TileFrameImportant`'s planter-box 380 arm (`WorldGen.cs:86807-86886`):
/// `frameX` from the left/right solid neighbours after the `tileStone` fold
/// (`Main.tileStone[type] ? 1 : type`, `:86852`/`:86856`) and the echo merge
/// cull (`GetTileMergeCulling`, `:86847`). The caller runs the
/// `HandleRopeEndFraming(i, j)` tail (`:86884`).
fn reframe_planter_box(world: &mut World, x: i32, y: i32, show_invisible: bool) {
    if world.tile(x, y - 1).is_none()
        || world.tile(x, y + 1).is_none()
        || world.tile(x - 1, y).is_none()
        || world.tile(x + 1, y).is_none()
        || world.tile(x - 1, y + 1).is_none()
        || world.tile(x + 1, y + 1).is_none()
        || world.tile(x - 1, y - 1).is_none()
        || world.tile(x + 1, y - 1).is_none()
    {
        return;
    }
    let centre_hidden = world.invisible_block(x, y);
    let cull = |nx: i32, ny: i32| {
        !show_invisible && world.invisible_block(nx, ny) != centre_hidden
    };
    let left = world.tile(x - 1, y).copied().unwrap();
    let right = world.tile(x + 1, y).copied().unwrap();
    let mut num6 = -1i32;
    let mut num5 = -1i32;
    if left.active() {
        num6 = if td::TILE_STONE.has(left.kind) {
            1
        } else {
            i32::from(left.kind)
        };
    }
    if right.active() {
        num5 = if td::TILE_STONE.has(right.kind) {
            1
        } else {
            i32::from(right.kind)
        };
    }
    if num5 >= 0 && cull(x + 1, y) {
        num5 = -1;
    }
    if num6 >= 0 && cull(x - 1, y) {
        num6 = -1;
    }
    if num5 >= 0 && !td::TILE_SOLID.has(num5 as u16) {
        num5 = -1;
    }
    if num6 >= 0 && !td::TILE_SOLID.has(num6 as u16) {
        num6 = -1;
    }
    let t = 380i32;
    let frame_x = if num6 == t && num5 == t {
        18
    } else if num6 == t && num5 != t {
        36
    } else if num6 == t || num5 != t {
        54
    } else {
        0
    };
    if let Some(cell) = world.tile_mut(x, y) {
        cell.frame_x = frame_x as i16;
    }
}

/// Runs `f` with `World::frame_rng` borrowed alongside `&mut World` (the
/// active `WorldGen.genRand` stand-in).
fn with_world_frame_rng<R>(
    world: &mut World,
    f: impl FnOnce(&mut World, &mut crate::unified_random::UnifiedRandom) -> R,
) -> R {
    let mut rng = std::mem::replace(
        &mut world.frame_rng,
        crate::unified_random::UnifiedRandom::new(0),
    );
    let out = f(world, &mut rng);
    world.frame_rng = rng;
    out
}

/// `WorldGen.SectionTileFrame(startX, startY, endXInclusive, endYInclusive)`
/// (`WorldGen.cs:81852-81875`) — the `11 TileFrameSection` reader's apply
/// (`MessageBuffer.cs:895-899`). `GetSectionBounds` (`:81877-81907`) maps the
/// section rectangle to tile bounds (200x150 sections, clamped to
/// `1..=maxTiles-2`), then EVERY cell in the one-tile-widened rectangle runs
/// `Reframe(i, j, resetFrame: true)` (`:81865-81866`, `:81839-81850` =
/// `TileFrame(reset, noBreak)` + `WallFrame(reset)`): each tile re-rolls its
/// variant from the framing stream (the `reframe_area` centre-roll mechanics,
/// applied per cell). The `Main.mapTime` burst + `MapUpdateQueue.Add` and the
/// `sectionManager.SetSectionFramed` latch are app-side (the caller queues the
/// map rect; the port has no section-framed latch — its framing is incremental).
pub fn section_tile_frame(
    world: &mut World,
    section_start_x: i32,
    section_start_y: i32,
    section_end_x: i32,
    section_end_y: i32,
) -> Vec<crate::torch::TorchKill> {
    // `GetSectionBounds` (`:81879-81906`), verbatim clamps.
    let mut x0 = section_start_x * 200;
    let mut x1 = (section_end_x + 1) * 200;
    let mut y0 = section_start_y * 150;
    let mut y1 = (section_end_y + 1) * 150;
    x0 = x0.clamp(1, world.width - 2);
    y0 = y0.clamp(1, world.height - 2);
    x1 = x1.min(world.width - 2);
    y1 = y1.min(world.height - 2);
    let show_invisible = show_invisible_blocks_and_walls();
    let mut walls = Vec::new();
    let mut torch_kills = Vec::new();
    // `:81857-81874` — the widened rectangle, column-major, reset EVERY cell.
    for x in (x0 - 1)..(x1 + 1) {
        for y in (y0 - 1)..(y1 + 1) {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            let idx = world.index(x, y);
            let (active, kind) = (t.active(), t.kind);
            // `WorldGen.Reframe` (`:81839-81850`): while generating it calls
            // `TileFrameCosmetic(x, y, tile, resetFrame: true)` — one-tile
            // border guard, frame-important tiles return, no inactive cleanup,
            // no `TileFrameImportant`/`CheckTorch` and no five-tile edge guard.
            // At runtime it calls `TileFrame(reset: true, noBreak: true)`:
            // five-tile edge return, inactive wipe, important/torch dispatch.
            let generating = generating_world();
            let omitted = if generating {
                x <= 0 || y <= 0 || x >= world.width - 1 || y >= world.height - 1
            } else {
                tile_frame_edge(x, y, world)
            };
            if !omitted {
                let important_tile = world
                    .frame_important
                    .get(kind as usize)
                    .copied()
                    .unwrap_or(false)
                    || crate::tileobject::frame_important(kind);
                if !generating && !active {
                    clear_inactive_tile_frame(world, idx, x, y);
                } else if active && important_tile {
                    if !generating {
                        // A06-0088 / `WorldGen.cs:82863-82866` — `Reframe` calls
                        // `TileFrame(..., noBreak: true)`, which still runs
                        // `TileFrameImportant` for `Torches` (the CheckTorch arm
                        // below) and `FrameImportantEchoCulling` (`TileID.cs:367`:
                        // the platform family and the planter box 380).
                        if td::SET_FRAME_IMPORTANT_ECHO_CULLING.has(kind) {
                            if kind == 380 {
                                reframe_planter_box(world, x, y, show_invisible);
                            } else if td::SET_PLATFORMS.has(kind) {
                                crate::worldgen::dungeon_room_content::tile_frame_platform(
                                    world, x, y,
                                );
                            }
                            if kind == 380 || td::SET_PLATFORMS.has(kind) {
                                with_world_frame_rng(world, |world, rng| {
                                    crate::worldgen::pipeline::track_handle_rope_end_framing(
                                        world, x, y, rng,
                                    );
                                });
                            }
                        }
                    }
                } else if active {
                    // A06-0034 / `WorldGen.cs:82910-82914`: `case 80` runs
                    // `CactusFrame` before the generic reset arm, so it neither
                    // draws `Next(0, 3)` nor rewrites `frameNumber`.
                    let variant = if kind == 80 {
                        world.frame_number(idx) as usize
                    } else {
                        let rolled = world.frame_rng.next_range(0, 3) as usize;
                        world.set_frame_number(idx, rolled as u8);
                        rolled
                    };
                    let old = (world.tiles[idx].frame_x, world.tiles[idx].frame_y);
                    if let Some((fx, fy)) =
                        frame_of_variant_with_show_invisible(world, x, y, variant, show_invisible)
                    {
                        // Per-cell write, like `WorldGen.cs:86304-86305`; the
                        // 165/693 merges read the neighbour's stored row, so
                        // the next cell of this scan must see it (F9).
                        reframe_rope_neighbours(world, x, y, idx, kind, 0, show_invisible);
                        {
                            let t = &mut world.tiles[idx];
                            t.frame_x = fx;
                            t.frame_y = fy;
                        }
                        // `WorldGen.cs:57112-57120` — a changed `CactusFrame`
                        // re-frames its four cardinal neighbours; otherwise
                        // `:86306-86325`, the generic both-axis cascade.
                        if kind == 80 {
                            if fx != old.0 || fy != old.1 {
                                cactus_neighbour_tail(world, x, y, 0);
                            }
                        } else if !uses_self_frame_8way(kind)
                            && fx != old.0
                            && fy != old.1
                            && old.0 >= 0
                            && old.1 >= 0
                        {
                            reframe_generic_neighbours(world, x, y, 1, show_invisible);
                        }
                    }
                }
                // `TileFrameImportant` → `CheckTorch(i, j)` (`:86490-86494`):
                // INLINE at this cell in scan order (c27995); runtime only
                // (`TileFrameCosmetic` returns for frame-important tiles).
                if !generating && active && td::SET_TORCHES.has(kind) {
                    if let Some(kill) = crate::torch::check_torch(world, x, y) {
                        torch_kills.push(kill);
                    }
                }
            }
            // `WorldGen.Reframe` runs `Framing.WallFrame(resetFrame: true)`
            // unconditionally (`:81849`), so the head runs for EVERY cell: an
            // out-of-range wall clamps to 0, a wall-less cell drops its wall
            // paint/coatings, and only a real wall draws the reset roll
            // (`Framing.cs:332-395`; F5/B06).
            if wall_frame_head(world, x, y) {
                let wall = world.tiles[idx].wall;
                let rolled = wall_reset_variant(&mut world.frame_rng, wall);
                if let Some(((col, row), effective)) =
                    wall_frame_of_variant(world, x, y, rolled, show_invisible)
                {
                    world.set_wall_frame_number(idx, effective as u8);
                    walls.push((x, y, (col, row)));
                }
            }
        }
    }
    for (x, y, (col, row)) in walls {
        let idx = world.index(x, y);
        let t = &mut world.tiles[idx];
        t.set_wall_frame(col, t.wall_row());
        t.set_wall_frame(t.wall_col(), row);
    }
    torch_kills
}

/// `WorldGen.GetTileMossColor(tileType)` (`WorldGen.cs:82724-82764`, W4-f25
/// helper C8): the moss tile / moss-brick pairs map to their colour index
/// 0-10 (the loose-moss 184 frame column = `22 * colour`, `TileFrame` case
/// 184 `:85176-85202`); every other kind reads -1 (`None`). WIRED: the
/// case-184 arm lives in `edit/kill.rs::check_long_moss` (the port's
/// `TileFrameImportant` dispatch), which calls this for the four-neighbour
/// colour pick.
pub fn get_tile_moss_color(tile_type: u16) -> Option<i32> {
    Some(match tile_type {
        179 | 512 => 0,
        180 | 513 => 1,
        181 | 514 => 2,
        182 | 515 => 3,
        183 | 516 => 4,
        381 | 517 => 5,
        534 | 535 => 6,
        536 | 537 => 7,
        539 | 540 => 8,
        625 | 626 => 9,
        627 | 628 => 10,
        _ => return None,
    })
}

/// Port of `Framing.WallFrame`: picks the 36 px cell for every wall.
#[allow(clippy::needless_range_loop)] // `x` also indexes the world, not just `row`
pub fn frame_walls(world: &mut World) -> usize {
    let (w, h) = (world.width as usize, world.height as usize);
    if w <= 2 || h <= 2 {
        return 0;
    }

    // C4: wall frames depend only on the wall ids of the four neighbours (and the
    // tile's own variant). Same banded-parallel scheme as `frame_world`, with one
    // roll stream per ROW standing in for the C#'s `genRand` interleave
    // (`Framing.cs:389-395` — the reset arm). Like `frame_world`, the seed is
    // the ABSOLUTE row `y` so rows 127 apart no longer replay the same stream
    // (c3028). Deviation recorded in ANALYSIS.md.
    const BAND: usize = 128;
    let mut band = Vec::new();
    let mut framed = 0usize;
    let mut y0 = 1usize;
    let show_invisible = show_invisible_blocks_and_walls();
    while y0 + 1 < h {
        let y1 = (y0 + BAND).min(h - 1);
        let rows = y1 - y0;
        band.clear();
        band.resize(rows * w, ((u8::MAX, u8::MAX), 0u8));
        // `Framing.cs:328-342`: the head (out-of-range wall clamp + wall-less
        // paint/coating reset) runs for every cell of the band BEFORE the
        // parallel mask pass, so a neighbour's mask reads the normalised cell
        // exactly as the C# cell-by-cell scan does (c28000).
        for y in y0..y1 {
            for x in 1..w - 1 {
                wall_frame_head(world, x as i32, y as i32);
            }
        }
        {
            let world = &*world;
            band.par_chunks_mut(w).enumerate().for_each(|(row_i, row)| {
                let y = y0 + row_i;
                let mut rng = crate::unified_random::UnifiedRandom::new(
                    (world.seed as i32).wrapping_add(y as i32),
                );
                for x in 1..w - 1 {
                    let i = y * w + x;
                    let wall = world.tiles[i].wall;
                    // `Framing.cs:332-342`: the head above already clamped an
                    // out-of-range wall to 0; wall-less tiles return without
                    // drawing from genRand.
                    if wall == 0 || wall as usize >= td::WALL_COUNT {
                        continue;
                    }
                    let rolled = if world.variants_from_save {
                        // W4-d109: reuse the stored `wallFrameNumber`
                        // (`WallFrame` resetFrame:false, Framing.cs:399).
                        world.wall_frame_number(i) as usize
                    } else {
                        wall_reset_variant(&mut rng, wall)
                    };
                    if let Some((cell, variant)) =
                        wall_frame_of_variant(world, x as i32, y as i32, rolled, show_invisible)
                    {
                        row[x] = (cell, variant as u8);
                    }
                }
            });
        }
        for (row_i, row) in band.chunks(w).enumerate() {
            let y = y0 + row_i;
            for x in 1..w - 1 {
                let ((col, wall_row), variant) = row[x];
                if col == u8::MAX {
                    continue;
                }
                let idx = y * w + x;
                let t = &mut world.tiles[idx];
                t.set_wall_frame(col, t.wall_row());
                t.set_wall_frame(t.wall_col(), wall_row);
                world.set_wall_frame_number(idx, variant);
                framed += 1;
            }
        }
        y0 = y1;
    }
    framed
}
#[cfg(test)]
mod tests {
    fn frame_world_fixture(world: &mut World) -> usize {
        frame_world_impl(world, false)
    }

    use super::*;

    fn solid(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
    }

    #[test]
    fn block_interior_uses_plain_frames() {
        let mut w = World::new("t".into(), 11, 11);
        for y in 1..10 {
            for x in 1..10 {
                solid(&mut w, x, y, 1);
            }
        }
        frame_world_fixture(&mut w);

        // Middle of the mass touches its own type on all eight sides.
        let t = *w.tile(5, 5).unwrap();
        assert!(
            matches!((t.frame_x, t.frame_y), (18, 18) | (36, 18) | (54, 18)),
            "interior frame was {:?}",
            (t.frame_x, t.frame_y)
        );

        // Top-left corner: open up and left, joined down and right.
        let t = *w.tile(1, 1).unwrap();
        assert!([0, 36, 72].contains(&t.frame_x), "x {}", t.frame_x);
        assert_eq!(t.frame_y, 54);
    }

    #[test]
    fn block_merges_dirt_with_stone() {
        let mut w = World::new("t".into(), 11, 11);
        for y in 1..10 {
            for x in 1..10 {
                solid(&mut w, x, y, 0);
            }
        }
        solid(&mut w, 5, 5, 1);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        // Stone 1's merge relation marks every dirt 0 neighbour as the `-2`
        // transition side, so the all-`-2` arm (`WorldGen.cs:85212-85233`)
        // frames `(108 + variant*18, 198)`. The old plain 3x3
        // `(18/36/54, 18)` was the pre-`tileMerge` stand-in (c0522 F3/F6).
        assert!(
            matches!((t.frame_x, t.frame_y), (108, 198) | (126, 198) | (144, 198)),
            "merged stone frame was {:?}",
            (t.frame_x, t.frame_y)
        );
    }

    /// B1-3 — `WorldGen.cs:83242-83249` (`TileID.Sets.BlockMergesWithMergeAllBlock`):
    /// a solid non-rope tile in `BlockMergesWithMergeAllBlock` folds a
    /// `tileBlendAll` (marble 357) neighbour. Stone 1 is not a Data1 member
    /// (A05-0103) but is `Main.tileBrick`, so the early `:83061` brick arm
    /// still folds marble; a 357 above stone frames like a 1 above it.
    #[test]
    fn b1_3_reverse_blend_all_merges_marble_into_stone() {
        fn frame_with_above(above: u16) -> (i16, i16) {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 1);
            solid(&mut w, 5, 4, above);
            frame_of_variant(&w, 5, 5, 0).unwrap()
        }
        assert_eq!(frame_with_above(357), frame_with_above(1), "marble 357 folds");
    }

    /// B1-4 — `WorldGen.cs:83646-83652`: stone 1 folds moss neighbours and
    /// brick 38 folds moss-brick neighbours (`merges(1,179) = merges(38,512)
    /// = 0`, so only these explicit arms cover them).
    #[test]
    fn b1_4_stone_and_brick_fold_their_moss_variants() {
        fn frame_above(me: u16, above: u16) -> (i16, i16) {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, me);
            solid(&mut w, 5, 4, above);
            frame_of_variant(&w, 5, 5, 0).unwrap()
        }
        assert_eq!(frame_above(1, 179), frame_above(1, 1), "stone folds moss");
        assert_eq!(frame_above(38, 512), frame_above(38, 38), "brick folds moss-brick");
    }

    /// B1-5 — `WorldGen.cs:83654-83660`: the ore side of the grass↔ore merge.
    /// Iron ore 8 next to grass 2 must frame like 8 next to 8.
    #[test]
    fn b1_5_ore_folds_grass() {
        fn frame_above(above: u16) -> (i16, i16) {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 8);
            solid(&mut w, 5, 4, above);
            frame_of_variant(&w, 5, 5, 0).unwrap()
        }
        assert_eq!(frame_above(2), frame_above(8), "grass 2 folds into ore 8");
    }

    /// B1-ORDER — the directed phase (`WorldGen.cs:83025-83167`) must run
    /// BEFORE the half-brick own-side test (`:83168-83209`): half-brick 147
    /// next to full brick 38 reads 147 (C# `case 147` folds the brick), so the
    /// side stays instead of being blanked to -1.
    #[test]
    fn b1_order_half_brick_sees_the_directed_merge() {
        fn frame_with_left(left: u16) -> (i16, i16) {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 147);
            w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
            solid(&mut w, 4, 5, left);
            frame_of_variant(&w, 5, 5, 0).unwrap()
        }
        assert_eq!(frame_with_left(38), frame_with_left(147), "38 folds before the test");
    }


    #[test]
    fn important_tiles_are_left_alone() {
        let mut w = World::new("t".into(), 7, 7);
        w.frame_important = vec![false; td::TILE_COUNT];
        w.frame_important[4] = true;
        for y in 1..6 {
            for x in 1..6 {
                solid(&mut w, x, y, 1);
            }
        }
        solid(&mut w, 3, 3, 4);
        let i = w.index(3, 3);
        w.tiles[i].frame_x = 22;
        w.tiles[i].frame_y = 44;
        frame_world(&mut w);
        let t = *w.tile(3, 3).unwrap();
        assert_eq!((t.frame_x, t.frame_y), (22, 44));
    }

    /// S1-P-i33 — `Framing.WallFrame`'s neighbour test (`Framing.cs:345-376`):
    /// an active `TruncatesWalls` tile (54/328/459/748, `TileID.cs:595`) joins
    /// the wall mask even with no wall of its own; an echo-coated invisible
    /// wall drops out. Code-only: written NOT run.
    #[test]
    fn s1_p_i33_truncates_walls_tiles_join_the_wall_mask() {
        // A lone wall at (4,4); a glass tile (54) above it at (4,3).
        let mut w = World::new("t".into(), 9, 9);
        let i = w.index(4, 4);
        w.tiles[i].wall = 2;
        let g = w.index(4, 3);
        w.tiles[g] = crate::tile::Tile { kind: 54, ..Default::default() };
        w.tiles[g].flags |= crate::tile::FLAG_ACTIVE;
        frame_walls(&mut w);
        // The up-neighbour (the glass) joins the mask → bit 1 set. With no
        // other neighbour the mask is 1 → WALL_FRAMES[1] (cols 6..=8, row 3).
        // WALL_FRAMES[0] and WALL_FRAMES[1] share the rows (3,3,3,6) and differ
        // only in the column, so the COLUMN is what distinguishes the two masks
        // (`Framing.cs:119-120`; c28006/c28007/c28008).
        let t = *w.tile(4, 4).unwrap();
        let v = w.wall_frame_number(w.index(4, 4)) as usize;
        assert_eq!(
            (t.wall_col(), t.wall_row()),
            WALL_FRAMES[1][v],
            "the glass truncates the wall's top edge (mask 1, columns 6..=8)"
        );
        assert!((6..=8).contains(&t.wall_col()), "col {}", t.wall_col());
        // A NON-truncating active tile (stone 1) does NOT join the mask.
        let mut w2 = World::new("t".into(), 9, 9);
        let j = w2.index(4, 4);
        w2.tiles[j].wall = 2;
        let s = w2.index(4, 3);
        w2.tiles[s] = crate::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[s].flags |= crate::tile::FLAG_ACTIVE;
        frame_walls(&mut w2);
        let t2 = *w2.tile(4, 4).unwrap();
        // The isolated-cell mask 0 picks WALL_FRAMES[0] = (9,3) —
        // (`Framing.cs:119` AddWallFrameLookup(0, 9,3,...)), columns 9..=11.
        let v2 = w2.wall_frame_number(w2.index(4, 4)) as usize;
        assert_eq!(
            (t2.wall_col(), t2.wall_row()),
            WALL_FRAMES[0][v2],
            "stone does not truncate the wall (mask 0, columns 9..=11)"
        );
        assert!((9..=11).contains(&t2.wall_col()), "col {}", t2.wall_col());
    }

    /// S1-P-i33 — an echo-coated invisible wall (`Tile.invisibleWall`,
    /// `Tile.cs:545-548`) drops out of its neighbours' masks
    /// (`Framing.cs:348`'s `!tile2.invisibleWall()` term). The
    /// `ShouldShowInvisibleBlocksAndWalls` override is unmodelled (false).
    #[test]
    fn s1_p_i33_an_invisible_wall_drops_out_of_the_mask() {
        // Two adjacent walls; the right one is echo-coated invisible.
        let mut w = World::new("t".into(), 9, 9);
        let a = w.index(4, 4);
        w.tiles[a].wall = 2;
        let b = w.index(5, 4);
        w.tiles[b].wall = 2;
        w.set_invisible_wall(5, 4, true);
        frame_walls(&mut w);
        // The left wall (4,4) sees its right neighbour as invisible → the
        // right bit (4) is NOT set; with no other neighbour the mask is 0 →
        // the isolated cell WALL_FRAMES[0] = (9,3), row 3 (`Framing.cs:119`).
        let t = *w.tile(4, 4).unwrap();
        assert_eq!(t.wall_row(), 3, "the invisible neighbour does not connect");
    }

    #[test]
    fn walls_pick_lookup_cells() {
        let mut w = World::new("t".into(), 9, 9);
        for y in 2..5 {
            for x in 2..5 {
                let i = w.index(x, y);
                w.tiles[i].wall = 2;
            }
        }
        assert_eq!(frame_walls(&mut w), 9);

        // Enclosed wall at (3,3): mask 15 + centerWallFrameLookup[0][0] == 17.
        let center = *w.tile(3, 3).unwrap();
        assert!(
            (6..=8).contains(&center.wall_col()),
            "col {}",
            center.wall_col()
        );
        assert_eq!(center.wall_row(), 2);

        // Top-left corner (2,2): mask 12 -> WALL_FRAMES[12].
        let corner = *w.tile(2, 2).unwrap();
        assert!(
            [0, 2, 4].contains(&corner.wall_col()),
            "col {}",
            corner.wall_col()
        );
        assert_eq!(corner.wall_row(), 3);
    }

    /// A lone grass tile on dirt takes the dirt-blend bottom edge
    /// (`up == -1 && down == -2 && left == -1 && right == -1`,
    /// WorldGen.cs:85696-85714) instead of the old green rim.
    #[test]
    fn lone_grass_over_dirt_blends() {
        let mut w = World::new("t".into(), 11, 11);
        for y in 6..10 {
            for x in 1..10 {
                solid(&mut w, x, y, 0);
            }
        }
        solid(&mut w, 5, 5, 2);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), (108, 90 + v * 18),);
    }

    /// A grass step whose left neighbour is dirt wraps the green edge over it
    /// (`up != num && up != base && down == base, left == base, right == num`,
    /// WorldGen.cs:85473-85493).
    #[test]
    fn grass_step_wraps_over_dirt() {
        let mut w = World::new("t".into(), 11, 11);
        for y in 5..10 {
            for x in 1..10 {
                solid(&mut w, x, y, 0);
            }
        }
        solid(&mut w, 4, 4, 0); // dirt shoulder at the step
        solid(&mut w, 5, 4, 2);
        solid(&mut w, 6, 4, 2);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 4).unwrap();
        let v = w.frame_number(w.index(5, 4)) as i16;
        assert_eq!((t.frame_x, t.frame_y), (v * 18, 198));
    }

    /// Grass fully enclosed by dirt resolves through the mowed checkerboard
    /// (WorldGen.cs:84852-84888): `(i + j) % 2` picks the pattern frame.
    #[test]
    fn enclosed_grass_uses_checkerboard() {
        let mut w = World::new("t".into(), 11, 11);
        for y in 1..10 {
            for x in 1..10 {
                solid(&mut w, x, y, 0);
            }
        }
        solid(&mut w, 5, 5, 2);
        solid(&mut w, 5, 6, 2);
        frame_world_fixture(&mut w);
        let v5 = w.frame_number(w.index(5, 5)) as i16;
        let v6 = w.frame_number(w.index(5, 6)) as i16;
        let even = *w.tile(5, 5).unwrap();
        let odd = *w.tile(5, 6).unwrap();
        assert_eq!((even.frame_x, even.frame_y), (18 + v5 * 18, 18));
        assert_eq!((odd.frame_x, odd.frame_y), (108 + v6 * 18, 198));
    }

    /// Grass sandwiched between dirt above and below with open sides takes the
    /// double-blend frame (`up == -2 && down == -2 && left == -1 && right == -1`,
    /// WorldGen.cs:85557-85615).
    #[test]
    fn grass_between_dirt_blends_both_ways() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 4, 0);
        solid(&mut w, 5, 5, 2);
        solid(&mut w, 5, 6, 0);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), (108, 216 + v * 18));
    }

    // ---- W4-d110: SelfFrame8Way + the WallFrame head gates ----

    /// W4-d110 — the gemspark 255-268 arm (`WorldGen.cs:86344` →
    /// `Framing.SelfFrame8Way`, `Framing.cs:193-324`). Code-only: written
    /// NOT run. A lone amber gemspark (268) frames isolated: mask 0 →
    /// `Add8WayLookup(0, 9,3, 10,3, 11,3)` (`Framing.cs:45`), variant-scaled.
    #[test]
    fn w4_d110_a_lone_gemspark_uses_the_isolated_8way_cell() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 268);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((9 + v) * 18, 3 * 18));
    }

    /// W4-d110 — `WillItBlend` verbatim (`Framing.cs:180-191`): every
    /// gemspark id is `Main.tileBrick` (`Main.cs:9455-9470`), so the brick
    /// arm blends ANY two gemspark groups (the `GemsparkFramingTypes`
    /// compare at `:190` is only reached for non-brick pairs); a non-brick
    /// non-dirt neighbour with a different framing-type entry (platform 19:
    /// entry 0 vs amber's 268, `TileID.cs:541`) does NOT join. Amber with
    /// amethyst below + platform right → down-only mask 8 →
    /// `Add8WayLookup(8, 6,0, 7,0, 8,0)` (`Framing.cs:53`). Code-only.
    #[test]
    fn w4_d110_gemsparks_blend_through_tile_brick_not_with_non_bricks() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 268);
        // A different gemspark group below: amethyst 255 — still blends
        // (both are tileBrick).
        solid(&mut w, 5, 6, 255);
        // A platform (19) to the right: not brick, not dirt, framing-type
        // entry 0 != 268 — never joins.
        solid(&mut w, 6, 5, 19);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((6 + v) * 18, 0));
    }

    /// W4-d110 — `WillItBlend`'s first arm (`Framing.cs:182-185`): every
    /// gemspark is `ForcedDirtMerging` (`TileID.cs:499`), so plain dirt (0)
    /// joins the mask; the dirt itself frames through the generic path.
    /// Amber with dirt left+right → mask 6 → row 4 (`Framing.cs:51`).
    /// Code-only: written NOT run.
    #[test]
    fn w4_d110_gemspark_blends_into_plain_dirt() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 268);
        solid(&mut w, 4, 5, 0);
        solid(&mut w, 6, 5, 0);
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((6 + v) * 18, 4 * 18));
    }

    /// W4-d110 — the `case 385/446/447/448: break` + `goto case 255`
    /// fallthrough (`WorldGen.cs:81409-81413`, `:84818`): the crystal block
    /// and the silly balloons route to SelfFrame8Way too. A lone crystal
    /// block (385) takes the same isolated cell as a gemspark. Code-only.
    #[test]
    fn w4_d110_the_crystal_block_rides_the_8way_arm() {
        // `reframe_area` mirrors `TileFrame`'s five-tile edge return, so the
        // relayout must happen in the interior (an 11×11 world is all edge).
        let mut w = World::new("t".into(), 15, 15);
        solid(&mut w, 7, 7, 385);
        frame_world(&mut w);
        let t = *w.tile(7, 7).unwrap();
        let v = w.frame_number(w.index(7, 7)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((9 + v) * 18, 3 * 18));
        // Two crystal blocks side by side join through tileBrick
        // (`Framing.cs:186-189`, both are `Main.tileBrick`): the left cell
        // joins its right side only — mask 4 → col 9, variant row
        // (`Framing.cs:49`).
        solid(&mut w, 8, 7, 385);
        reframe_area(&mut w, 7, 7, 2, false);
        let t = *w.tile(7, 7).unwrap();
        let v = w.frame_number(w.index(7, 7)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((9) * 18, v * 18));
    }

    /// W4-d110 — `FindBlockStyle`/`blockType` (`Tile.cs:202-214`,
    /// `Framing.cs:92-98`): a half-brick gemspark presents no top, so an
    /// identical neighbour ABOVE never joins (its bottom faces a closed
    /// side); the half brick below still joins through its top. Mask 8 →
    /// row 0 col 6..8 (`Framing.cs:53`). Code-only: written NOT run.
    #[test]
    fn w4_d110_a_half_brick_gemspark_hides_its_top() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 268);
        let i = w.index(5, 5);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        solid(&mut w, 5, 4, 268); // above: closed top, never joins
        solid(&mut w, 5, 6, 268); // below: joins through the half brick's bottom
        frame_world_fixture(&mut w);
        let t = *w.tile(5, 5).unwrap();
        let v = w.frame_number(w.index(5, 5)) as i16;
        assert_eq!((t.frame_x, t.frame_y), ((6 + v) * 18, 0));
    }

    /// W4-d110 — `Framing.WallFrame`'s head (`Framing.cs:332-335`): a wall
    /// id >= `WallID.Count` (367) clamps to 0 before framing; the tile ends
    /// wall-less with no frame write. Code-only: written NOT run.
    #[test]
    fn w4_d110_an_out_of_range_wall_clamps_to_zero() {
        let mut w = World::new("t".into(), 9, 9);
        let i = w.index(4, 4);
        w.tiles[i].wall = 400;
        frame_walls(&mut w);
        assert_eq!(w.tile(4, 4).unwrap().wall, 0);
        // The reframe path runs the same head.
        let j = w.index(5, 5);
        w.tiles[j].wall = 367; // exactly WallID.Count — still out of range
        reframe_area(&mut w, 5, 5, 1, true);
        assert_eq!(w.tile(5, 5).unwrap().wall, 0);
    }

    /// W4-d110 — `Framing.WallFrame`'s wall==0 reset (`Framing.cs:337-342`
    /// → `Tile.ClearWallPaintAndCoating`, `Tile.cs:911-916`): a wall-less
    /// tile drops its wall paint AND both wall coatings; the block-side
    /// paint/echo stay untouched. Code-only: written NOT run.
    #[test]
    fn w4_d110_a_wall_less_tile_clears_wall_paint_and_coatings() {
        let mut w = World::new("t".into(), 9, 9);
        w.set_wall_paint(4, 4, 13);
        w.set_invisible_wall(4, 4, true);
        w.set_fullbright_wall(4, 4, true);
        w.set_invisible_block(4, 4, true); // block echo — must survive
        frame_walls(&mut w);
        assert_eq!(w.wall_paint(4, 4), 0);
        assert!(!w.invisible_wall(4, 4));
        assert!(!w.fullbright_wall(4, 4));
        assert!(
            w.invisible_block(4, 4),
            "the block coating is not the wall's"
        );
        // The reframe path runs the reset for every tile in the square.
        w.set_wall_paint(5, 5, 7);
        reframe_area(&mut w, 5, 5, 1, true);
        assert_eq!(w.wall_paint(5, 5), 0);
    }

    /// W4-d110 — the mask-15 offset table (`Framing.cs:401-404`): every
    /// `(i % 3, j % 3)` of the fully enclosed mask adds
    /// `centerWallFrameLookup[i % 3][j % 3]` — pinned against the C#'s
    /// `Initialize` rows (`Framing.cs:111-116`) across all nine offsets.
    /// Code-only: written NOT run.
    #[test]
    fn w4_d110_mask_15_adds_the_center_lookup_for_all_nine_offsets() {
        assert_eq!(CENTER_WALL_FRAMES, [[2, 0, 0], [0, 1, 4], [0, 3, 0]]);
        let mut w = World::new("t".into(), 15, 15);
        for y in 1..14 {
            for x in 1..14 {
                let i = w.index(x, y);
                w.tiles[i].wall = 2;
            }
        }
        frame_walls(&mut w);
        // Interior cells (2..12) are enclosed: mask 15 + the offset.
        for y in 2..12 {
            for x in 2..12 {
                let idx = w.index(x, y);
                let mask = 15 + CENTER_WALL_FRAMES[(x % 3) as usize][(y % 3) as usize];
                let v = w.wall_frame_number(idx) as usize;
                let (col, row) = WALL_FRAMES[mask as usize][v];
                let t = w.tile(x, y).unwrap();
                assert_eq!(
                    (t.wall_col(), t.wall_row()),
                    (col, row),
                    "offset ({},{}) mask {mask}",
                    x % 3,
                    y % 3
                );
            }
        }
    }

    // ---- S1-A-3: the variants come from the C# roll/store/read mechanism ----

    /// The full-world pass rolls a `genRand.Next(0, 3)` variant per framed tile
    /// and stores it (`WorldGen.cs:83214-83223`): every framed tile carries a
    /// 0..=2 `frameNumber`, and two runs over the same seed produce the same
    /// frames and the same stored variants (the C# `resetFrame` stream).
    #[test]
    fn s1_a_3_the_full_pass_rolls_stores_and_replays_the_variant_stream() {
        let build = || {
            let mut w = World::new("t".into(), 24, 24);
            for y in 1..23 {
                for x in 1..23 {
                    solid(&mut w, x, y, 1);
                }
            }
            w
        };
        let mut a = build();
        let mut b = build();
        frame_world(&mut a);
        frame_world(&mut b);
        for y in 1..23 {
            for x in 1..23 {
                let idx = a.index(x, y);
                assert!(a.frame_number(idx) <= 2, "variant must be 0..=2");
                assert_eq!(
                    (a.tiles[idx].frame_x, a.tiles[idx].frame_y),
                    (b.tiles[idx].frame_x, b.tiles[idx].frame_y),
                    "frame at ({x},{y}) differs between the two runs",
                );
                assert_eq!(
                    a.variants[idx],
                    b.variants[idx],
                    "variant at ({x},{y}) differs between the two runs",
                );
            }
        }
        // The roll actually varies: a 22×22 slab cannot land on one variant.
        let spread: std::collections::HashSet<u8> = a
            .variants
            .iter()
            .skip(25)
            .copied()
            .collect();
        assert!(spread.len() > 1, "the roll stream never varied: {spread:?}");
    }

    /// `SquareTileFrame(i, j)` (default `resetFrame: true`, `WorldGen.cs:81694-81705`):
    /// the centre re-rolls its variant from the world's framing stream while the
    /// ring re-frames with the stored values (`:81696-81704` / `:81709-81717` — the ring's
    /// `TileFrame`/`WallFrame` calls default to `resetFrame: false`).
    #[test]
    fn s1_a_3_reframe_reuses_the_ring_and_rerolls_the_centre() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
            }
        }
        frame_world(&mut w);
        // The five-tile `TileFrame` edge return means the behaviour must be
        // exercised in the interior (12,12), not at (4,4).
        let ring: Vec<(usize, u8, i16, i16)> =
            [(11, 12), (12, 11), (13, 12), (12, 13), (11, 11), (13, 13)]
                .iter()
                .map(|&(x, y)| {
                    let idx = w.index(x, y);
                    let t = w.tiles[idx];
                    (idx, w.variants[idx], t.frame_x, t.frame_y)
                })
                .collect();
        let centre_idx = w.index(12, 12);

        // The reset roll comes off the world's framing stream.
        w.seed_frame_rng();
        reframe_area(&mut w, 12, 12, 2, true);

        for (idx, variant, fx, fy) in ring {
            assert_eq!(w.variants[idx], variant, "ring variant changed");
            assert_eq!(
                (w.tiles[idx].frame_x, w.tiles[idx].frame_y),
                (fx, fy),
                "ring frame changed"
            );
        }
        // The centre's stored variant is the roll the stream produced now —
        // different from a position hash by construction; assert it is a legal
        // roll and that the frame follows the stored value.
        assert!(w.frame_number(centre_idx) <= 2);
        // And without reset (`resetFrame: false`) nothing re-rolls: the centre
        // keeps its stored variant.
        let before = w.variants[centre_idx];
        reframe_area(&mut w, 12, 12, 2, false);
        assert_eq!(w.variants[centre_idx], before);
    }

    /// `Main.tileLargeFrames == 1` tiles replace the rolled variant with the
    /// fixed per-position lookup (`WorldGen.cs:83224-83235`), without re-storing
    /// it (`:83218` stores the roll). Tile 284 is the C#'s style-1 tile.
    #[test]
    fn s1_a_3_large_frame_tiles_override_the_rolled_variant() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
            }
        }
        // A 284 block framed against itself.
        for y in 6..10 {
            for x in 6..10 {
                solid(&mut w, x, y, 284);
            }
        }
        assert_eq!(td::LARGE_FRAMES[284], 1);
        frame_world(&mut w);
        // Interior cell at (7, 7): y % 4 == 3, x % 3 == 1 → `LARGE_4[3][1] = 1`
        // (the C# value) − 1 = 0 → interior frame 18 — regardless of the roll.
        let t = w.tile(7, 7).unwrap();
        assert_eq!((t.frame_x, t.frame_y), (18, 18));
        // The stored variant stays the roll (0..=2), never the lookup value.
        assert!(w.frame_number(w.index(7, 7)) <= 2);
    }

    /// B1-1 — `WorldGen.cs:83096-83140`: the 165 stairstep merge and the
    /// 693/694 flat-drip merge, each gated on the neighbour's stored frame
    /// row. The 165 rows are down {0,72} / up {54,90}; the 693 up uses
    /// `frameY >= 18`, everything else `>= 36`.
    #[test]
    fn b1_1_stairstep_and_flat_drip_merge_on_neighbour_frame_rows() {
        fn frame_at_with_down(w: &mut World, kind: u16, fy: i16) -> (i16, i16) {
            solid(w, 5, 5, 1);
            solid(w, 5, 6, kind);
            w.tile_mut(5, 6).unwrap().frame_y = fy;
            frame_of_variant(w, 5, 5, 0).unwrap()
        }

        // down == 165 with frameY 0 → `down = num`: only the down side joins
        // (`RULES` row `DOWN`, `:84767`): (108, 0).
        let mut w = World::new("t".into(), 11, 11);
        assert_eq!(frame_at_with_down(&mut w, 165, 0), (108, 0));
        // frameY 72 is the other accepted row.
        let mut w = World::new("t".into(), 11, 11);
        assert_eq!(frame_at_with_down(&mut w, 165, 72), (108, 0));
        // frameY 18 is not in the gate → isolated tile (162, 54).
        let mut w = World::new("t".into(), 11, 11);
        assert_eq!(frame_at_with_down(&mut w, 165, 18), (162, 54));

        // up == 165 with frameY 54/90 → `up = num` (mask UP → (108, 54)).
        for fy in [54i16, 90] {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 1);
            solid(&mut w, 5, 4, 165);
            w.tile_mut(5, 4).unwrap().frame_y = fy;
            assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((108, 54)), "fy {fy}");
        }
        // up == 165 frameY 18 is not in the gate.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 1);
        solid(&mut w, 5, 4, 165);
        w.tile_mut(5, 4).unwrap().frame_y = 18;
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((162, 54)));

        // down == 693 with frameY 0 → merged; frameY 18 → not.
        let mut w = World::new("t".into(), 11, 11);
        assert_eq!(frame_at_with_down(&mut w, 693, 0), (108, 0));
        let mut w = World::new("t".into(), 11, 11);
        assert_eq!(frame_at_with_down(&mut w, 693, 18), (162, 54));
        // up == 693 accepts frameY 18 (its special gate), but not 0.
        for (fy, want) in [(18i16, Some((108, 54))), (0, Some((162, 54)))] {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 1);
            solid(&mut w, 5, 4, 693);
            w.tile_mut(5, 4).unwrap().frame_y = fy;
            assert_eq!(frame_of_variant(&w, 5, 5, 0), want, "up 693 fy {fy}");
        }
        // 694 uses the common `>= 36` gate on the up side.
        for (fy, want) in [(36i16, Some((108, 54))), (18, Some((162, 54)))] {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, 1);
            solid(&mut w, 5, 4, 694);
            w.tile_mut(5, 4).unwrap().frame_y = fy;
            assert_eq!(frame_of_variant(&w, 5, 5, 0), want, "up 694 fy {fy}");
        }
    }

    /// B1-1 — `WorldGen.cs:83141-83167`: the own-slope auto-merges and tile
    /// 124's unconditional solid merge. All compare the neighbour kind and
    /// platform set, not the frame row.
    #[test]
    fn b1_1_slope_and_tile_124_auto_merge() {
        // Own slope 1 with a non-platform solid below → down = num.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 124);
        w.tile_mut(5, 5).unwrap().set_slope(1);
        solid(&mut w, 5, 6, 1);
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((108, 0)));

        // Tile 124 merges a solid above even without a slope.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 124);
        solid(&mut w, 5, 4, 1);
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((108, 54)));

        // The platform exclusion: a platform below is NOT merged and the
        // slope-1 own tile keeps the down side open.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 124);
        w.tile_mut(5, 5).unwrap().set_slope(1);
        solid(&mut w, 5, 6, 19);
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((162, 54)));
    }

    /// B1-1 — `WorldGen.cs:83168-83209`: the half-brick block. A half brick
    /// hides both sides and its top; a mismatched half brick neighbour is
    /// opened and a half brick below hides the bottom.
    #[test]
    fn b1_1_half_brick_neighbours_open_the_mismatched_sides() {
        use crate::tile::FLAG_HALF_BRICK;

        // A half-brick stone next to full dirt: the own-halfBrick arm forces
        // `left = -1` before the generic dirt merge could fold it to stone.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 1);
        w.tile_mut(5, 5).unwrap().flags |= FLAG_HALF_BRICK;
        solid(&mut w, 4, 5, 0);
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((162, 54)));

        // A full stone over a half-brick stone: the half brick below opens
        // the bottom face (`down = -1`).
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 1);
        solid(&mut w, 5, 6, 1);
        w.tile_mut(5, 6).unwrap().flags |= FLAG_HALF_BRICK;
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((162, 54)));

        // Matching half bricks keep the side joined.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 1);
        w.tile_mut(5, 5).unwrap().flags |= FLAG_HALF_BRICK;
        solid(&mut w, 4, 5, 1);
        w.tile_mut(4, 5).unwrap().flags |= FLAG_HALF_BRICK;
        assert_eq!(frame_of_variant(&w, 5, 5, 0), Some((216, 0)));
    }

    /// B1-2 — `WorldGen.cs:86296-86303`: the large-frame lookup can yield
    /// variant 3; the C# rule switch treats it as 2 and then adds 90 px to
    /// the frame Y. The port used to clamp 3 onto 2 and drop the shift.
    #[test]
    fn b1_2_large_frame_variant_three_adds_the_90px_row() {
        // tileLargeFrames 1 (284): (x%3, y%4) = (1, 0) yields the 1-based
        // lookup value 4 → num6 = 3.
        assert_eq!(td::LARGE_FRAMES[284], 1);
        let mut w = World::new("t".into(), 24, 24);
        for y in 4..12 {
            for x in 4..12 {
                solid(&mut w, x, y, 284);
            }
        }
        // (7, 8): 7 % 3 == 1, 8 % 4 == 0 → variant 3. The enclosed cell
        // takes the default (variant-2) (54, 18), shifted to (54, 108).
        assert_eq!(frame_of_variant(&w, 7, 8, 0), Some((54, 108)));

        // tileLargeFrames 2 (409): odd/odd → variant 3.
        assert_eq!(td::LARGE_FRAMES[409], 2);
        let mut w = World::new("t".into(), 24, 24);
        for y in 4..12 {
            for x in 4..12 {
                solid(&mut w, x, y, 409);
            }
        }
        assert_eq!(frame_of_variant(&w, 7, 7, 0), Some((54, 108)));
        // A variant-2 cell (even/odd) keeps the plain row, no shift.
        assert_eq!(frame_of_variant(&w, 6, 7, 0), Some((54, 18)));
    }

    /// `Main.wallLargeFrames == 2` walls (lazure, e.g. wall 185) replace the
    /// variant with `lazureTileFrameNumberLookup[i % 2][j % 2] - 1`
    /// (`Framing.cs:383-387`) and RE-STORE the lookup value — which can be 3,
    /// the fourth lookup column (`Framing.cs:163-176`).
    #[test]
    fn s1_a_3_lazure_walls_store_the_lookup_variant() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 4..12 {
            for x in 4..12 {
                let i = w.index(x, y);
                w.tiles[i].wall = 185;
            }
        }
        assert_eq!(td::WALL_LARGE_FRAMES[185], 2);
        frame_walls(&mut w);
        // Fully enclosed centre at (6, 6): x % 2 == 0, y % 2 == 0 → lookup 1 − 1 = 0.
        assert_eq!(w.wall_frame_number(w.index(6, 6)), 0);
        // (7, 7): lookup 4 − 1 = 3 — the fourth `wallFrameLookup` column.
        assert_eq!(w.wall_frame_number(w.index(7, 7)), 3);
        let cell = w.tile(7, 7).unwrap();
        let mask = 15 + CENTER_WALL_FRAMES[1][1] as u8; // enclosed at odd/odd
        let (col, row) = WALL_FRAMES[mask as usize][3];
        assert_eq!((cell.wall_col(), cell.wall_row()), (col, row));
    }

    /// The wall-21 reset roll draws `Next(0, 3)` **and then** `Next(2)`
    /// (`Framing.cs:390-394`) — the extra draw only for wall 21; a normal wall
    /// consumes exactly one draw (the RNG-order contract, S1-A-10).
    #[test]
    fn s1_a_3_the_wall_21_quirk_consumes_the_extra_draw() {
        use crate::unified_random::UnifiedRandom;
        // Golden draws for seed 7 (the `UnifiedRandom` golden stream): the
        // first `Next(0, 3)` is 1, the quirk's `Next(2)` is 1 (so the roll
        // keeps 1), and the next `next()` is the third draw. Recomputing the
        // formula here would pass for any roll; the literals pin
        // `Framing.cs:390-394` and the 2-vs-1 draw count.
        let mut quirk = UnifiedRandom::new(7);
        let rolled = wall_reset_roll(&mut quirk, 21);
        assert_eq!(rolled, 1);
        assert_eq!(quirk.next(), 1419354884);
        // Seed 1: `Next(0, 3)` is 0 and `Next(2)` is 0, so the quirk forces 2.
        let mut forced = UnifiedRandom::new(1);
        assert_eq!(wall_reset_roll(&mut forced, 21), 2);
        assert_eq!(forced.next(), 1002897798);
        // A normal wall consumes one draw only: the following `next()` is the
        // second draw, not the third.
        let mut plain = UnifiedRandom::new(7);
        assert_eq!(wall_reset_roll(&mut plain, 2), 1);
        assert_eq!(plain.next(), 1871007331);
    }

    // ---- W4-d109: the save half — a `.trwld` v18 load reuses the stored variants ----

    /// With `variants_from_save` set (a `.trwld` v18 load), `frame_world`
    /// reuses the stored `frameNumber` (`TileFrame` resetFrame:false,
    /// `WorldGen.cs:83220-83223`) instead of re-rolling: each interior stone cell
    /// takes the frame its stored variant selects, and two runs are identical.
    #[test]
    fn w4_d109_frame_world_reuses_the_saved_tile_variants() {
        let build = || {
            let mut w = World::new("t".into(), 24, 24);
            for y in 1..23 {
                for x in 1..23 {
                    solid(&mut w, x, y, 1);
                }
            }
            // A spread of stored variants across the slab (the save restored them).
            for y in 1..23 {
                for x in 1..23 {
                    let idx = w.index(x, y);
                    w.set_frame_number(idx, ((x + y) % 3) as u8);
                }
            }
            w.variants_from_save = true;
            w
        };
        let mut a = build();
        let mut b = build();
        frame_world_fixture(&mut a);
        frame_world_fixture(&mut b);
        for y in 2..22 {
            for x in 2..22 {
                let idx = a.index(x, y);
                let v = ((x + y) % 3) as i16;
                // Interior stone: the plain frame row, variant column.
                assert_eq!(
                    (a.tiles[idx].frame_x, a.tiles[idx].frame_y),
                    ([18, 36, 54][v as usize], 18),
                    "frame at ({x},{y}) must follow the stored variant {v}",
                );
                assert_eq!(a.frame_number(idx) as i16, v, "stored variant kept");
                assert_eq!(
                    (a.tiles[idx].frame_x, a.tiles[idx].frame_y),
                    (b.tiles[idx].frame_x, b.tiles[idx].frame_y),
                    "a == b across the two reuse runs",
                );
            }
        }
    }

    /// With `variants_from_save` set, `frame_walls` reuses the stored
    /// `wallFrameNumber` (`WallFrame` resetFrame:false, `Framing.cs:399`): an
    /// enclosed normal wall takes the cell its stored variant selects, and the
    /// value is kept (not re-rolled). Two runs are identical.
    #[test]
    fn w4_d109_frame_walls_reuses_the_saved_wall_variants() {
        let build = || {
            let mut w = World::new("t".into(), 24, 24);
            for y in 4..12 {
                for x in 4..12 {
                    let i = w.index(x, y);
                    w.tiles[i].wall = 2; // a normal wall, no large-frame lookup
                    w.set_wall_frame_number(i, ((x + y) % 3) as u8);
                }
            }
            w.variants_from_save = true;
            w
        };
        let mut a = build();
        let mut b = build();
        frame_walls(&mut a);
        frame_walls(&mut b);
        // Fully enclosed interior cells (mask 15 + the center lookup).
        for y in 5..11 {
            for x in 5..11 {
                let idx = a.index(x, y);
                let v = ((x + y) % 3) as usize;
                assert_eq!(a.wall_frame_number(idx) as usize, v, "stored variant kept");
                let mask = 15 + CENTER_WALL_FRAMES[(x % 3) as usize][(y % 3) as usize] as usize;
                let (col, row) = WALL_FRAMES[mask][v];
                let t = a.tile(x as i32, y as i32).unwrap();
                assert_eq!((t.wall_col(), t.wall_row()), (col, row));
                let tb = b.tile(x as i32, y as i32).unwrap();
                assert_eq!(
                    (t.wall_col(), t.wall_row()),
                    (tb.wall_col(), tb.wall_row()),
                    "a == b across the two reuse runs",
                );
            }
        }
    }

    /// The control: with `variants_from_save` FALSE (a fresh generation), the
    /// full pass re-rolls — the stored variants are overwritten by the stream,
    /// proving the reuse arm is gated on the flag, not unconditional.
    #[test]
    fn w4_d109_a_fresh_world_still_rerolls_the_variants() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
                let idx = w.index(x, y);
                w.set_frame_number(idx, 0); // a uniform pre-roll the stream must overwrite
            }
        }
        assert!(!w.variants_from_save, "a fresh world rolls");
        frame_world(&mut w);
        let spread: std::collections::HashSet<u8> =
            w.variants.iter().skip(25).copied().collect();
        assert!(spread.len() > 1, "the reset stream must vary the variants");
    }

    /// S1-K-2 wave C: the thin ice (162) carries the `IcesSnow` merge arm
    /// — `WorldGen.cs:83551-83553`'s `TileMergeAttempt(-2, IcesSnow, …)`
    /// marks the 147/161 neighbours `-2` (the C# `Snow`/`IcesSnow` exclude
    /// sets keep 147 out of the directed merge, `merge_excluded`). The arm
    /// keeps the C# structure; the port's generic path reads `-2` slots as
    /// open sides (the compiled generic -2 blend tables stay the grass
    /// family's — the same documented approximation the 383/384 arms
    /// carry). The test pins the structural invariant: a 162 mass frames
    /// without panic, its interior cell takes the plain frame, and the
    /// snow-facing edge resolves to a legal 162 frame (not the isolated
    /// tile). Code-only mode: written NOT run.
    #[test]
    fn s1_k_2c_the_thin_ice_marks_the_snow_neighbours() {
        let mut w = World::new("t".into(), 11, 11);
        // A 162 slab; snow under its bottom row, 162 everywhere else.
        for y in 3..7 {
            for x in 3..8 {
                solid(&mut w, x, y, 162);
            }
        }
        for x in 3..8 {
            solid(&mut w, x, 7, 147);
        }
        frame_world_fixture(&mut w);
        // The interior cell keeps the plain frame.
        let t = *w.tile(5, 5).unwrap();
        assert!(
            matches!((t.frame_x, t.frame_y), (18, 18) | (36, 18) | (54, 18)),
            "interior frame was {:?}",
            (t.frame_x, t.frame_y)
        );
        // The snow-facing edge frames against the snow mass — never the
        // isolated-tile frame (162/180/198, 54).
        let t = *w.tile(5, 6).unwrap();
        assert!(
            !matches!((t.frame_x, t.frame_y), (162, 54) | (180, 54) | (198, 54)),
            "snow-facing edge framed as isolated: {:?}",
            (t.frame_x, t.frame_y)
        );
    }

    /// W4-g83 wiring witness (contract §4): the thorn down-merge
    /// (`WorldGen.cs:83554-83577`) is the 4-line insertion AFTER the
    /// own-slope match — a 69 thorn with the jungle grass 60 below folds the
    /// down slot (`down = num`) and frames as the single-open-side-DOWN row
    /// (108/126/144, 0), not the isolated tile; a TOP-SLOPED grass below
    /// reads `down = -1` (the slope adjustments precede the merge) and does
    /// NOT merge. The four pairs ride the same insertion.
    #[test]
    fn w4_g83_the_thorn_down_merge_folds_after_the_slope() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 69);
        solid(&mut w, 5, 6, 60); // the jungle grass below
        for v in 0..3 {
            let f = frame_of_variant(&w, 5, 5, v).unwrap();
            assert_eq!(f, ([(108, 0), (126, 0), (144, 0)][v]), "merged, variant {v}");
        }
        // The slope-before-merge order: a top-sloped grass below hides the
        // down slot, so the thorn keeps the isolated frame.
        let i = w.index(5, 6);
        w.tiles[i].set_slope(1);
        let f = frame_of_variant(&w, 5, 5, 0).unwrap();
        assert_eq!(f, (162, 54), "sloped grass below: no merge");
        // The four pairs: 32↔23, 352↔199, 69↔60, 655↔60.
        for (thorn, grass) in [(32u16, 23u16), (352, 199), (69, 60), (655, 60)] {
            let mut w = World::new("t".into(), 11, 11);
            solid(&mut w, 5, 5, thorn);
            solid(&mut w, 5, 6, grass);
            let f = frame_of_variant(&w, 5, 5, 0).unwrap();
            assert_eq!(f, (108, 0), "thorn {thorn} merges grass {grass}");
        }
    }

    /// `WorldGen.cs:82847-82852` — `TileFrame` wipes an INACTIVE cell
    /// (`halfBrick(false)`, `ClearBlockPaintAndCoating` (paint/Glow/Echo),
    /// `slope(0)`) before it returns; `reframe_tiles_area` now mirrors it.
    #[test]
    fn w5_the_reframe_clears_an_inactive_cell_like_tile_frame() {
        let mut w = World::new("t".into(), 20, 20);
        let i = w.index(10, 10);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.tiles[i].set_paint(13);
        w.tiles[i].set_slope(2);
        w.set_invisible_block(10, 10, true);
        reframe_tiles_area(&mut w, 10, 10, 1, false);
        let t = *w.tile(10, 10).unwrap();
        assert!(!t.half_brick(), "halfBrick(false)");
        assert_eq!(t.paint(), 0, "ClearBlockPaintAndCoating");
        assert!(!t.fullbright_block(), "the Glow bit is cleared");
        assert_eq!(t.slope(), 0, "slope(0)");
        assert!(!w.invisible_block(10, 10), "the Echo bit is cleared");
    }

    /// `WorldGen.cs:82839` — `TileFrame` returns within five tiles of any
    /// edge, so neither the inactive clear nor the active re-frame runs there.
    #[test]
    fn w5_the_reframe_leaves_the_five_tile_edge_alone() {
        let mut w = World::new("t".into(), 20, 20);
        let i = w.index(4, 10);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(3);
        reframe_tiles_area(&mut w, 4, 10, 1, false);
        let t = *w.tile(4, 10).unwrap();
        assert!(
            t.half_brick() && t.paint() == 5 && t.slope() == 3,
            "an edge inactive cell is untouched"
        );
        // An ACTIVE edge tile is not re-framed either.
        solid(&mut w, 4, 11, 1);
        let before = {
            let t = w.tile(4, 11).unwrap();
            (t.frame_x, t.frame_y)
        };
        reframe_tiles_area(&mut w, 4, 11, 1, true);
        let t = w.tile(4, 11).unwrap();
        assert_eq!((t.frame_x, t.frame_y), before, "the edge is not framed");
    }

    /// `WorldGen.SectionTileFrame` runs `Reframe` → `TileFrame(reset: true)`
    /// + `Framing.WallFrame(reset: true)` per cell (`:81852-81867`, `Reframe`
    /// at `:81839-81850`): the five-tile edge returns, the interior inactive
    /// cell is wiped, and an interior active tile/wall re-rolls its variant
    /// from the shared stream (tile draw then wall draw; the wall-21 quirk
    /// consumes `Next(2)` too).
    #[test]
    fn w5_the_section_frame_clears_interior_inactive_but_not_the_edge() {
        let mut w = World::new("t".into(), 400, 300);
        w.seed = 0x5EC7_10A4;
        w.seed_frame_rng();
        let edge_i = w.index(4, 10);
        w.tiles[edge_i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[edge_i].set_paint(9);
        let inner_i = w.index(10, 10);
        w.tiles[inner_i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[inner_i].set_paint(9);
        // An inactive cell carrying a wall still runs `Framing.WallFrame`.
        let wall_inactive = w.index(11, 10);
        w.tiles[wall_inactive].wall = 2;
        // Active tiles with a wall: an ordinary wall 2 and the wall-21
        // two-draw quirk. The pre-set variant must be overwritten.
        solid(&mut w, 12, 12, 1);
        let active12 = w.index(12, 12);
        w.tiles[active12].wall = 2;
        w.set_frame_number(active12, 1);
        solid(&mut w, 13, 12, 1);
        let active13 = w.index(13, 12);
        w.tiles[active13].wall = 21;
        // Expected stream: x-outer / y-inner over the widened section rect,
        // skipping the five-tile tile edge; per cell the tile reset roll runs
        // first, then the wall reset roll (`Reframe`: `TileFrame` then
        // `Framing.WallFrame`).
        let mut expected_tile = vec![0u8; 400 * 300];
        let mut expected_wall = vec![0u8; 400 * 300];
        {
            use crate::unified_random::UnifiedRandom;
            let mut rng = UnifiedRandom::new(w.seed as i32);
            for x in 1..=200i32 {
                for y in 1..=150i32 {
                    if x <= 5 || y <= 5 || x >= 400 - 5 || y >= 300 - 5 {
                        continue;
                    }
                    let idx = y as usize * 400 + x as usize;
                    let t = w.tiles[idx];
                    if t.active() && t.kind == 1 {
                        expected_tile[idx] = rng.next_range(0, 3) as u8;
                    }
                    if t.wall != 0 {
                        let first = rng.next_range(0, 3) as u8;
                        expected_wall[idx] = if t.wall == 21 && rng.next_max(2) == 0 {
                            2
                        } else {
                            first
                        };
                    }
                }
            }
        }
        section_tile_frame(&mut w, 0, 0, 0, 0);
        let edge = *w.tile(4, 10).unwrap();
        assert!(
            edge.half_brick() && edge.paint() == 9,
            "the section edge cell is skipped"
        );
        let inner = *w.tile(10, 10).unwrap();
        assert!(
            !inner.half_brick() && inner.paint() == 0,
            "the interior inactive cell is cleared"
        );
        for (x, y) in [(12i32, 12i32), (13, 12)] {
            let idx = w.index(x, y);
            let v = expected_tile[idx];
            assert_eq!(
                w.frame_number(idx),
                v,
                "the active tile at ({x},{y}) re-rolled its variant"
            );
            assert_eq!(
                (w.tiles[idx].frame_x, w.tiles[idx].frame_y),
                frame_of_variant(&w, x, y, v as usize).unwrap(),
                "the frame follows the re-rolled variant at ({x},{y})"
            );
        }
        for (x, y) in [(11i32, 10i32), (12, 12), (13, 12)] {
            let idx = w.index(x, y);
            assert_eq!(
                w.wall_frame_number(idx),
                expected_wall[idx],
                "the wall at ({x},{y}) drew its reset roll after the tile's"
            );
        }
    }

    /// `Framing.cs:190` — the gemspark lookup is indexed by a tile id; the
    /// old direct index panicked for an id >= `TILE_COUNT`. The guard folds
    /// an unknown id to the 0 default.
    #[test]
    fn w5_the_gemspark_blend_lookup_guards_out_of_range_ids() {
        assert_eq!(td::SET_GEMSPARK_FRAMING_TYPES.get(65535usize).copied(), None);
        let _ = will_it_blend(1, 65535);
    }

    /// c3024 — `TileFrameCosmetic`'s `case 80` (`WorldGen.cs:82912-82914`) ->
    /// `CactusFrame` (`:56899-57127`): a cactus is framed by the cactus rule,
    /// not the generic block table. A two-cell column on sand: the tip cell
    /// (no cactus above: `num7 != 80` arm, `:56992-57013`) takes `(0,0)` and
    /// the grounded base cell (cactus above + solid sand below, `:57030-57034`)
    /// `(0,36)` (straight column, variant-independent).
    #[test]
    fn c3024_the_cactus_takes_the_cactus_frame_not_generic_blocks() {
        let mut w = World::new("t".into(), 21, 21);
        solid(&mut w, 10, 11, 53); // sand floor
        solid(&mut w, 10, 10, 80); // base
        solid(&mut w, 10, 9, 80); // tip
        assert_eq!(
            frame_of_variant(&w, 10, 10, 0),
            Some((0, 36)),
            "the base cell"
        );
        assert_eq!(
            frame_of_variant(&w, 10, 9, 0),
            Some((0, 0)),
            "the tip cell: the no-cactus-above arm writes (0, 0)"
        );
        // The whole-world pass keeps the cactus frames too.
        frame_world(&mut w);
        let base = *w.tile(10, 10).unwrap();
        let tip = *w.tile(10, 9).unwrap();
        assert_eq!((base.frame_x, base.frame_y), (0, 36));
        assert_eq!((tip.frame_x, tip.frame_y), (0, 0));
    }

    /// c3027 — `WorldGen.TileMergeAttemptFrametest` (`WorldGen.cs:82400-82502`):
    /// the neighbour is re-framed and merges into the side only when its own
    /// `-2` transition table (`:84930-85752`) sets the matching
    /// `mergeUp/Down/Left/Right` flag. The grouped partner above merges into
    /// the slot, the fallback mask is `UP` -> `(108,54)` for variant 0.
    #[test]
    fn c3027_the_frametest_merges_the_grouped_partner_into_a_matching_slot() {
        fn frame_with_above(me: u16, above: u16, rock_layer: f64) -> (i16, i16) {
            let mut w = World::new("t".into(), 21, 21);
            w.rock_layer = rock_layer;
            solid(&mut w, 10, 10, me);
            solid(&mut w, 10, 9, above);
            frame_of_variant(&w, 10, 10, 0).unwrap()
        }
        // `:83447-83449` — sand 53 <- 397/396.
        assert_eq!(frame_with_above(53, 397, 0.0), (108, 54), "53 <- 397");
        assert_eq!(frame_with_above(53, 396, 0.0), (108, 54), "53 <- 396");
        // `:83451-83461` — the crimson/ebon/pearl sand pairs.
        for (me, above) in [
            (234u16, 399u16),
            (234, 401),
            (112, 398),
            (112, 400),
            (116, 402),
            (116, 403),
        ] {
            assert_eq!(
                frame_with_above(me, above, 0.0),
                (108, 54),
                "{me} <- {above}"
            );
        }
        // `:83489`, `:83497`, `:83519`, `:83542`, `:83600-83633`, `:83673-83686`.
        for (me, above) in [
            (57u16, 58u16), // HellSpecial (75/76 are brick folds)
            (59, 211),      // JungleSpecial
            (189, 196),     // MergesWithClouds
            (189, 460),
            (189, 717),
            (189, 718),
            (189, 719),
            (147, 161), // IcesSlush
            (147, 163),
            (147, 164),
            (147, 200),
            (147, 224),
            (147, 170), // Sets.Snow
            (147, 738),
            (396, 404), // the desert pair families
            (397, 396),
            (404, 407),
            (398, 400),
            (399, 401),
            (402, 403),
        ] {
            assert_eq!(
                frame_with_above(me, above, 0.0),
                (108, 54),
                "{me} <- {above}"
            );
        }
        // `:83498-83501` — 59 <- Dirt (`Sets.Dirt` = 0/668) above the rock layer (`j < rockLayer`, the frametest arm).
        assert_eq!(frame_with_above(59, 0, 100.0), (108, 54), "59 <- 0");
        assert_eq!(frame_with_above(59, 668, 100.0), (108, 54), "59 <- 668");
    }

    /// c3027 negative: the neighbour's `-2` row must actually select. With
    /// 397's sides `up=-2, down=-2, left=num, right=-1` the partial-open
    /// branch (`WorldGen.cs:85432-85472`) matches no row, so `mergeDown`
    /// stays false and the 53 slot is left raw (the corner still folds
    /// unconditionally per `:82434-82449`; mask `UP_LEFT` -> isolated frame).
    #[test]
    fn c3027_the_frametest_refuses_a_neighbour_without_a_matching_row() {
        let mut w = World::new("t".into(), 21, 21);
        solid(&mut w, 10, 10, 53); // centre sand
        solid(&mut w, 10, 9, 397); // the neighbour to re-frame
        solid(&mut w, 10, 8, 53); // 397's up -> -2
        solid(&mut w, 9, 9, 397); // 397's left -> num
        // 397's right stays open (-1): no `-2` table row matches.
        assert!(!neighbour_merge_flag(&w, 10, 9, 1, false));
        assert_eq!(frame_of_variant(&w, 10, 10, 0), Some((162, 54)));
    }

    /// c3023 — `TileFrameCosmetic` `case 59` (`WorldGen.cs:83491-83506`): the
    /// JungleSpecial (`:83497`, `TileID.cs:301` = {226, 225, 211}) and Dirt
    /// (`:83500`, `TileID.cs:285` = {0, 668}) frametest arms. `merge_excluded`
    /// keeps 211 out of the directed pass (the generated `59 -> 211` row only
    /// exists because `ResolveMy` read the literal `59` of the `60 <- 211`
    /// 4-ref call at `:83516`); the frametest folds corners unconditionally
    /// (`:82486-82501`) and sides only when the 211 neighbour's own `-2`
    /// table sets the flag (`:84930-85752`).
    #[test]
    fn c3023_the_mud_jungle_special_and_dirt_frametests() {
        // A lone 211 above the mud: its open-side `-2` row (`over` the `-2`
        // down slot) sets `mergeDown` (`:85696-85714`), so the side merges
        // exactly like a mud neighbour above.
        let mut lone211 = World::new("t".into(), 21, 21);
        solid(&mut lone211, 10, 10, 59);
        solid(&mut lone211, 10, 9, 211);
        let mut mud_above = World::new("t".into(), 21, 21);
        solid(&mut mud_above, 10, 10, 59);
        solid(&mut mud_above, 10, 9, 59);
        assert_eq!(
            frame_of_variant(&lone211, 10, 10, 0),
            frame_of_variant(&mud_above, 10, 10, 0),
            "a lone 211 above the mud flags the side"
        );

        // With a second mud left of the 211 no `-2` row matches (down=-2,
        // left=-2, up=right=-1) -> the flag stays false and the side stays
        // open, equal to the air-above control (same diagonal mud, no 211).
        let mut blocked = World::new("t".into(), 21, 21);
        solid(&mut blocked, 10, 10, 59);
        solid(&mut blocked, 10, 9, 211);
        solid(&mut blocked, 9, 9, 59);
        let mut open = World::new("t".into(), 21, 21);
        solid(&mut open, 10, 10, 59);
        solid(&mut open, 9, 9, 59);
        assert_eq!(
            frame_of_variant(&blocked, 10, 10, 0),
            frame_of_variant(&open, 10, 10, 0),
            "an un-flagged 211 side stays open"
        );

        // Corner 211 folds unconditionally (`:82486-82501`) regardless of the
        // neighbour's frame: a diagonal 211 matches the diagonal-mud control.
        let mut diag211 = World::new("t".into(), 21, 21);
        solid(&mut diag211, 10, 10, 59);
        solid(&mut diag211, 9, 9, 211);
        let mut diag59 = World::new("t".into(), 21, 21);
        solid(&mut diag59, 10, 10, 59);
        solid(&mut diag59, 9, 9, 59);
        assert_eq!(
            frame_of_variant(&diag211, 10, 10, 0),
            frame_of_variant(&diag59, 10, 10, 0),
            "a diagonal 211 corner folds unconditionally"
        );

        // Above the rock layer (`j < rockLayer`) the Dirt arm is the frametest
        // (`:83500`): 0/668 merge like mud.
        let mut dirt_above = World::new("t".into(), 21, 21);
        dirt_above.rock_layer = 100.0;
        solid(&mut dirt_above, 10, 10, 59);
        solid(&mut dirt_above, 10, 9, 0);
        let mut dirt_control = World::new("t".into(), 21, 21);
        dirt_control.rock_layer = 100.0;
        solid(&mut dirt_control, 10, 10, 59);
        solid(&mut dirt_control, 10, 9, 59);
        assert_eq!(
            frame_of_variant(&dirt_above, 10, 10, 0),
            frame_of_variant(&dirt_control, 10, 10, 0),
            "59 <- Dirt above the rock layer"
        );
    }

    /// c3026 — `WorldGen.cs:83242-83249`: the blend-all pair runs before the
    /// grass-family gate (`:83696`). Marble 357 is the only `tileBlendAll`
    /// id, so a grass-family tile next to 357 frames as if the neighbour were
    /// the grass id itself. (Every grass id is also `Main.tileBrick`, so the
    /// directed tileBrick fold already covered 357; the arm now keeps the
    /// C# order.)
    #[test]
    fn c3026_grass_family_folds_the_blend_all_marble_neighbour() {
        let mut with_marble = World::new("t".into(), 21, 21);
        solid(&mut with_marble, 10, 10, 2);
        solid(&mut with_marble, 10, 9, 357);
        let mut with_grass = World::new("t".into(), 21, 21);
        solid(&mut with_grass, 10, 10, 2);
        solid(&mut with_grass, 10, 9, 2);
        assert_eq!(
            frame_of_variant(&with_marble, 10, 10, 0),
            frame_of_variant(&with_grass, 10, 10, 0),
            "the marble 357 neighbour folds into the grass id"
        );
    }

    /// c3028 — the full-world passes seed each row stream from the ABSOLUTE
    /// row `y`; the old `(y0 / BAND) + row_i` offset made rows 127 apart
    /// (`1 + 128*b + r` vs `1 + 128*(b+1) + (r-1)`) replay the same stream.
    #[test]
    fn c3028_row_seeds_use_the_absolute_row() {
        const W: usize = 32;
        let mut w = World::new("t".into(), W as i32, 160);
        w.seed = 0xC3028;
        for x in 1..W - 1 {
            solid(&mut w, x as i32, 11, 1);
            solid(&mut w, x as i32, 138, 1);
        }
        frame_world(&mut w);
        let row = |w: &World, y: usize| -> Vec<u8> {
            (1..W - 1).map(|x| w.frame_number(y * W + x)).collect()
        };
        assert_ne!(
            row(&w, 11),
            row(&w, 138),
            "tile rows 127 apart must not replay one stream"
        );

        let mut walls = World::new("t".into(), W as i32, 160);
        walls.seed = 0xC3028;
        for y in 11..=138 {
            for x in 1..W - 1 {
                walls.tiles[y * W + x].wall = 2;
            }
        }
        frame_walls(&mut walls);
        let wall_row = |w: &World, y: usize| -> Vec<u8> {
            (1..W - 1).map(|x| w.wall_frame_number(y * W + x)).collect()
        };
        assert_ne!(
            wall_row(&walls, 11),
            wall_row(&walls, 138),
            "wall rows 127 apart must not replay one stream"
        );
    }

    /// c3029 — `DesertBiome.CleanupArea` (`DesertBiome.cs:59-68`): x-outer /
    /// y-inner rectangle walk, each cell `SquareWallFrame(i, j)` then
    /// `WorldUtils.TileFrame(i, j, frameNeighbors: true)` (five reset rolls).
    #[test]
    fn c3029_cleanup_area_walks_x_outer_and_rolls_the_five_visits() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
            }
        }
        w.seed = 0x3029_51A7;
        w.seed_frame_rng();
        let mut expected = vec![0u8; 24 * 24];
        {
            let mut rng = crate::unified_random::UnifiedRandom::new(w.seed as i32);
            for x in 8..=9i32 {
                for y in 8..=9i32 {
                    for (cx, cy) in [
                        (x, y),
                        (x + 1, y),
                        (x - 1, y),
                        (x, y + 1),
                        (x, y - 1),
                    ] {
                        expected[cy as usize * 24 + cx as usize] = rng.next_range(0, 3) as u8;
                    }
                }
            }
        }
        reframe_rect_cross(&mut w, 8, 8, 9, 9);
        for y in 0..24 {
            for x in 0..24 {
                let idx = y * 24 + x;
                assert_eq!(
                    w.frame_number(idx),
                    expected[idx],
                    "variant at ({x},{y})"
                );
            }
        }
    }

    /// c3029 — with walls behind the tiles, `CleanupArea` runs
    /// `SquareWallFrame(i, j)` (`DesertBiome.cs:66`) BEFORE
    /// `WorldUtils.TileFrame(i, j, frameNeighbors: true)` (`:67`). The centre
    /// wall's reset roll — `Next(0, 3)`, plus the extra `Next(2)` for wall 21
    /// (`Framing.cs:390-394`) — comes off the shared `genRand` stream before
    /// that cell's five tile rolls, so the wall variant and the interleaving
    /// are observable in the tile variants.
    #[test]
    fn c3029_cleanup_area_interleaves_the_wall_roll_before_the_five_tile_rolls() {
        use crate::unified_random::UnifiedRandom;
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23i32 {
            for x in 1..23i32 {
                solid(&mut w, x, y, 1);
                let i = w.index(x, y);
                // A wall in every cell; the wall-21 quirk sits on the right
                // column of the cleanup rect so both draw shapes are used.
                w.tiles[i].wall = if x == 9 { 21 } else { 2 };
            }
        }
        w.seed = 0x3029_57A7;
        w.seed_frame_rng();
        let mut expected_tile = vec![0u8; 24 * 24];
        let mut expected_wall = vec![0u8; 24 * 24];
        {
            let mut rng = UnifiedRandom::new(w.seed as i32);
            for x in 8..=9i32 {
                for y in 8..=9i32 {
                    // `SquareWallFrame(x, y)`: only the centre resets; its
                    // roll is `Next(0, 3)` and, for wall 21, `Next(2)`.
                    let first = rng.next_range(0, 3) as u8;
                    let rolled = if x == 9 && rng.next_max(2) == 0 { 2 } else { first };
                    expected_wall[y as usize * 24 + x as usize] = rolled;
                    // `WorldUtils.TileFrame(x, y, frameNeighbors: true)`:
                    // centre then the four cardinals, one roll each.
                    for (cx, cy) in [
                        (x, y),
                        (x + 1, y),
                        (x - 1, y),
                        (x, y + 1),
                        (x, y - 1),
                    ] {
                        expected_tile[cy as usize * 24 + cx as usize] = rng.next_range(0, 3) as u8;
                    }
                }
            }
        }
        reframe_rect_cross(&mut w, 8, 8, 9, 9);
        for y in 0..24 {
            for x in 0..24 {
                let idx = y * 24 + x;
                assert_eq!(
                    w.frame_number(idx),
                    expected_tile[idx],
                    "tile variant at ({x},{y})"
                );
            }
        }
        for x in 8..=9usize {
            for y in 8..=9usize {
                let idx = y * 24 + x;
                assert_eq!(
                    w.wall_frame_number(idx),
                    expected_wall[idx],
                    "centre wall variant at ({x},{y})"
                );
            }
        }
    }

    /// c3029 — `SquareWallFrame(i, j)` (`WorldGen.cs:81707-81717`) frames all
    /// NINE walls (centre reset, ring stored variants), not just the centre.
    #[test]
    fn c3029_square_wall_frame_covers_the_three_by_three_ring() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                w.tiles[y * 24 + x].wall = 2;
            }
        }
        w.seed_frame_rng();
        reframe_rect_cross(&mut w, 8, 8, 8, 8);
        // Ring cell (7,7): full mask 15 + centerWallFrameLookup[1][1] = 16,
        // stored variant 0 -> WALL_FRAMES[16][0] = (6, 1).
        let tl = *w.tile(7, 7).unwrap();
        assert_eq!((tl.wall_col(), tl.wall_row()), (6, 1), "top-left ring wall");
        // Ring cell (7,8): mask 15 + [1][2] = 19 -> WALL_FRAMES[19][0] = (11, 0).
        let l = *w.tile(7, 8).unwrap();
        assert_eq!((l.wall_col(), l.wall_row()), (11, 0), "left ring wall");
        // Ring cell (9,9): mask 15 + [0][0] = 17 -> WALL_FRAMES[17][0] = (6, 2).
        let br = *w.tile(9, 9).unwrap();
        assert_eq!((br.wall_col(), br.wall_row()), (6, 2), "bottom-right ring wall");
        // The centre re-rolled its variant: mask 15 -> WALL_FRAMES[15][v].
        let idx = 8 * 24 + 8;
        let v = w.wall_frame_number(idx) as usize;
        let c = *w.tile(8, 8).unwrap();
        assert_eq!((c.wall_col(), c.wall_row()), WALL_FRAMES[15][v]);
    }

    /// c3030 — `SquareTileFrame`/`SquareWallFrame` (`WorldGen.cs:81694-81718`)
    /// run their 3×3 x-outer, y-inner; `reframe_area_inner` walked y-outer.
    #[test]
    fn c3030_square_frame_walks_x_outer_y_inner() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
            }
        }
        w.seed = 0x3030_51A7;
        w.seed_frame_rng();
        reframe_rect(&mut w, 8, 8, 10, 10, true);
        let mut rng = crate::unified_random::UnifiedRandom::new(w.seed as i32);
        let mut expected = vec![0u8; 24 * 24];
        for x in 8..=10usize {
            for y in 8..=10usize {
                expected[y * 24 + x] = rng.next_range(0, 3) as u8;
            }
        }
        for x in 8..=10usize {
            for y in 8..=10usize {
                assert_eq!(
                    w.frame_number(y * 24 + x),
                    expected[y * 24 + x],
                    "variant at ({x},{y})"
                );
            }
        }
    }

    /// c3021/c3022 — `WorldGen.GetTileMergeCulling` (`WorldGen.cs:86349-86367`)
    /// returns `default` while `Main.ShouldShowInvisibleBlocksAndWalls()` is
    /// true (`:86351-86354`), so `TileMergeCullCache.Cull` (`:3987-4021`) does
    /// nothing; otherwise `Cull` sets every flagged slot to `-1` unconditionally,
    /// including a `-2` base-material marker.
    #[test]
    fn c3021_c3022_tile_merge_cull_honours_show_invisible_and_culls_minus_two() {
        // Direct slot check: the left neighbour (3,4) is echo-hidden.
        let mut w = World::new("t".into(), 9, 9);
        w.set_invisible_block(3, 4, true);
        let mut slots = [0, 0, -2, -1, 0, 0, 0, -2];
        cull_invisible_slots(&mut slots, &w, 4, 4, false);
        assert_eq!(slots[2], -1, "Cull writes -1 over the -2 base marker (c3022)");
        assert_eq!(slots[3], -1, "an already-open slot stays -1");
        let mut shown = [0, 0, -2, -1, 0, 0, 0, -2];
        cull_invisible_slots(&mut shown, &w, 4, 4, true);
        assert_eq!(
            shown,
            [0, 0, -2, -1, 0, 0, 0, -2],
            "show_invisible returns the default cache: no slot is culled (c3021)"
        );

        // End to end: stone 1 with a hidden dirt 0 above. Stone's mergeDirt arm
        // marks the dirt `-2` (`:83467`); hidden sight culls it to `-1`
        // (`:84929`) and the isolated fallback frame wins, echo sight keeps the
        // `-2` blend (`up == -2, down == -1, left == -1, right == -1`).
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 1);
        solid(&mut w, 5, 4, 0);
        w.set_invisible_block(5, 4, true);
        assert_eq!(
            frame_of_variant(&w, 5, 5, 0),
            Some((162, 54)),
            "hidden echo: the -2 dirt slot is culled and stone takes the isolated frame"
        );
        assert_eq!(
            frame_of_variant_showing_invisible(&w, 5, 5, 0),
            Some((108, 144)),
            "echo sight: the default cull cache keeps the -2 blend slot"
        );
        assert_eq!(
            frame_of_showing_invisible(&w, 5, 5),
            Some((108, 144)),
            "the stored-variant entry threads show_invisible too"
        );
        w.set_invisible_block(5, 4, false);
        assert_eq!(
            frame_of_variant(&w, 5, 5, 0),
            Some((108, 144)),
            "a visible dirt neighbour frames identically to the echo-sight case"
        );
    }

    /// c3025 — `TileFrameCosmetic` issues these `TileMergeAttempt` calls AFTER
    /// the half-brick block (`WorldGen.cs:83194-83205`): `TileMergeAttempt(0,
    /// 191)` in the Dirt arm (`:83369-83371`), the cloud-brick pair
    /// `196 <- 460` / `460 <- 196` (`:83523`, `:83527`), cobweb 51's
    /// `TileMergeAttempt(num, TileID.Sets.AllTiles, Main.tileNoAttach)`
    /// (`:83579`) and wood 191's `TileMergeAttempt(num, TileID.Sets.Dirt)`
    /// (`:83586`). They must not fold in the early directed pass, or a
    /// half-brick loses its open sides.
    #[test]
    fn c3025_late_directed_merges_run_after_the_half_brick_block() {
        // 196 <- 460 (`:83523`): full block folds after the block; a
        // half-brick blanks the side at :83194-83205 and the late merge
        // cannot resurrect a -1 slot.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 196);
        solid(&mut w, 4, 5, 460);
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 196, 196);
        assert_eq!(n[2], 460, "196 <- 460 is not folded before the half-brick block");
        let n = generic_merge_chain(&w, 5, 5, 196, 196, false, n);
        assert_eq!(n[2], 196, "the late 196 <- 460 merge folds the full-block side");
        w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 196, 196);
        assert_eq!(n[2], -1, "half-brick 196 hides the 460 side first");
        let n = generic_merge_chain(&w, 5, 5, 196, 196, false, n);
        assert_eq!(n[2], -1, "the late merge leaves the hidden -1 side open");

        // 460 <- 196 (`:83527`), the mirror pair.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 460);
        solid(&mut w, 4, 5, 196);
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 460, 460);
        assert_eq!(n[2], 196, "460 <- 196 is not folded before the half-brick block");
        let n = generic_merge_chain(&w, 5, 5, 460, 460, false, n);
        assert_eq!(n[2], 460, "the late 460 <- 196 merge folds the full-block side");

        // 0 <- 191 (`:83371`, Dirt arm).
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 0);
        solid(&mut w, 4, 5, 191);
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 0, 0);
        assert_eq!(n[2], 191, "dirt 0 <- 191 (:83371) is late");
        let n = generic_merge_chain(&w, 5, 5, 0, 0, false, n);
        assert_eq!(n[2], 0, "the Dirt arm late (0, 191) folds the full-block side");
        w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 0, 0);
        assert_eq!(n[2], -1, "half-brick dirt hides the 191 side before :83371");
        let n = generic_merge_chain(&w, 5, 5, 0, 0, false, n);
        assert_eq!(n[2], -1, "the late (0, 191) merge leaves the hidden side open");

        // 191 <- 668 (`:83586`, Sets.Dirt = {0, 668}).
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 191);
        solid(&mut w, 4, 5, 668);
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 191, 191);
        assert_eq!(n[2], 668, "191 <- 668 (:83586, Dirt set) is late");
        let n = generic_merge_chain(&w, 5, 5, 191, 191, false, n);
        assert_eq!(n[2], 191, "the late 191 <- Dirt merge folds the full-block side");
        // The early tileBrick fold (`:83061`) still precedes the block: a
        // half-brick 191 next to stone 1 keeps the merged side.
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 191);
        w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
        solid(&mut w, 4, 5, 1);
        let t = *w.tile(5, 5).unwrap();
        let n = merge_slots(&w, 5, 5, &t, 191, 191);
        assert_eq!(n[2], 191, "the early tileBrick fold still precedes the half-brick block");

        // Cobweb 51 (`:83579`): half-brick hides left/right before the late
        // AllTiles merge, so only down + the four corners fold
        // (mask 242 -> rule(DOWN) row (108/126/144, 0)).
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 5, 5, 51);
        w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
        for (x, y) in [(5, 4), (5, 6), (4, 5), (6, 5), (4, 4), (6, 4), (4, 6), (6, 6)] {
            solid(&mut w, x, y, 1);
        }
        assert_eq!(
            frame_of_variant(&w, 5, 5, 0),
            Some((108, 0)),
            "half-brick 51 keeps its open sides; the late AllTiles merge folds down+corners"
        );
        // Without the half-brick bit the late merge folds every non-noAttach
        // neighbour (all eight slots: mask 255 -> the fully enclosed row
        // (18/36/54, 18)).
        w.tile_mut(5, 5).unwrap().flags &= !crate::tile::FLAG_HALF_BRICK;
        assert_eq!(
            frame_of_variant(&w, 5, 5, 0),
            Some((18, 18)),
            "full 51 folds every stone neighbour at the late :83579 call"
        );
    }

    /// c2976/F567 — [`reframe_tiles_rect`] is the tile-only rectangle walk
    /// (`WorldGen.OpenDoor` `:38194-38200`, `CloseDoor` `:32211-32217`):
    /// inclusive `TileFrame(m, n)` (`resetFrame` false), x-outer / y-inner,
    /// no wall half and no variant roll.
    #[test]
    fn c2976_reframe_tiles_rect_is_tile_only_and_keeps_walls_and_variants() {
        let mut w = World::new("t".into(), 24, 24);
        for y in 1..23 {
            for x in 1..23 {
                solid(&mut w, x, y, 1);
                let idx = w.index(x, y);
                w.tiles[idx].wall = 2;
                w.tiles[idx].frame_x = -7;
                w.tiles[idx].frame_y = -7;
                w.set_wall_frame_number(idx, 1);
                w.set_frame_number(idx, 2);
            }
        }
        let kills = reframe_tiles_rect(&mut w, 8, 8, 11, 11);
        assert!(kills.is_empty());
        let inside = *w.tile(9, 9).unwrap();
        assert_ne!(
            (inside.frame_x, inside.frame_y),
            (-7, -7),
            "inside the rect is framed"
        );
        assert_eq!(
            w.frame_number(w.index(9, 9)),
            2,
            "the stored variant is reused (no reset roll)"
        );
        let outside = *w.tile(12, 12).unwrap();
        assert_eq!(
            (outside.frame_x, outside.frame_y),
            (-7, -7),
            "outside the rect keeps its frame"
        );
        for y in 1..23 {
            for x in 1..23 {
                let idx = w.index(x, y);
                assert_eq!(w.wall_frame_number(idx), 1, "wall variant untouched at ({x},{y})");
                assert_eq!(w.tiles[idx].wall_row(), 0, "wall frame untouched at ({x},{y})");
            }
        }
    }

    /// A06-0033 / `WorldGen.cs:82842-82896`, `:83224`: an out-of-range tile
    /// type (>= TILE_COUNT 754) or 3-bit slope 5..7 must not panic the framer;
    /// C# throws inside `TileFrame`'s try/catch. The port falls back to
    /// `LARGE_FRAMES` 0 / the all-false block style.
    #[test]
    fn a06_0033_out_of_range_tile_and_slope_do_not_panic() {
        let mut w = World::new("t".into(), 11, 11);
        solid(&mut w, 3, 5, 754);
        assert!(
            frame_of_variant(&w, 3, 5, 0).is_some(),
            "unknown kind frames generically"
        );
        solid(&mut w, 6, 5, 255);
        let i = w.index(6, 5);
        w.tiles[i].set_slope(5);
        assert_eq!(find_block_style(&w.tiles[i]), (false, false, false, false));
        assert!(
            frame_of_variant(&w, 6, 5, 0).is_some(),
            "slope 5 gemspark does not panic"
        );
    }

    /// A06-0034 / `WorldGen.cs:82910-82914`, `:83215-83219`: `TileFrameCosmetic`
    /// dispatches `case 80` to `CactusFrame` before the generic reset arm, which
    /// neither rolls `genRand.Next(0, 3)` nor rewrites `frameNumber`. Both
    /// `frame_world` (per-row roll stand-in) and `section_tile_frame` must skip
    /// the roll/store for kind 80 while still framing the cactus.
    #[test]
    fn a06_0034_cactus_reset_draws_no_roll_and_keeps_frame_number() {
        // frame_world: cactus at (10,10) precedes a generic stone at (12,10) in
        // the same row; the stone takes the FIRST row roll if the cactus draws none.
        let mut w = World::new("t".into(), 21, 21);
        w.seed = 0x0A06_0034;
        solid(&mut w, 10, 11, 53);
        solid(&mut w, 10, 10, 80);
        solid(&mut w, 12, 10, 1);
        let cidx = w.index(10, 10);
        w.set_frame_number(cidx, 2);
        let first = {
            use crate::unified_random::UnifiedRandom;
            let mut rng = UnifiedRandom::new(w.seed as i32 + 10);
            rng.next_range(0, 3) as u8
        };
        frame_world(&mut w);
        assert_eq!(w.frame_number(cidx), 2, "the cactus keeps its stored frameNumber");
        assert_eq!(
            (w.tiles[cidx].frame_x, w.tiles[cidx].frame_y),
            frame_of_variant(&w, 10, 10, 2).unwrap(),
            "the cactus is still framed through CactusFrame"
        );
        assert_eq!(
            w.frame_number(w.index(12, 10)),
            first,
            "the later tile takes the first row roll: the cactus drew none"
        );

        // section_tile_frame: cactus at (10,10) then stone at (12,10); the
        // cactus draws no `frame_rng` roll and keeps frameNumber 2.
        let mut w = World::new("t".into(), 400, 300);
        w.seed = 0x0A06_0034;
        w.seed_frame_rng();
        solid(&mut w, 10, 10, 80);
        solid(&mut w, 12, 10, 1);
        let cidx = w.index(10, 10);
        let sidx = w.index(12, 10);
        w.set_frame_number(cidx, 2);
        w.set_frame_number(sidx, 1);
        let first = {
            use crate::unified_random::UnifiedRandom;
            let mut rng = UnifiedRandom::new(w.seed as i32);
            rng.next_range(0, 3) as u8
        };
        section_tile_frame(&mut w, 0, 0, 0, 0);
        assert_eq!(w.frame_number(cidx), 2, "the section pass keeps the cactus frameNumber");
        assert_eq!(w.frame_number(sidx), first, "the stone takes the first section roll");
        assert_eq!(
            (w.tiles[cidx].frame_x, w.tiles[cidx].frame_y),
            frame_of_variant(&w, 10, 10, 2).unwrap(),
            "the section pass frames the cactus"
        );
    }

    /// A06-0084 / `WorldGen.cs:82862-82868`: the drip kinds are frame-important
    /// and never reach `TileFrameCosmetic`'s `genRand.Next(0, 3)` roll or the
    /// `frameNumber` store. `frame_world` still writes the canonical 0/0 frame
    /// (the B19 heal) but leaves the stored frameNumber alone and draws no roll.
    #[test]
    fn a06_0084_frame_world_drip_keeps_frame_number_and_skips_roll() {
        let mut w = World::new("t".into(), 21, 21);
        w.seed = 0x0A06_0084;
        solid(&mut w, 10, 10, 374);
        solid(&mut w, 12, 10, 1);
        let didx = w.index(10, 10);
        w.tiles[didx].frame_x = 999;
        w.tiles[didx].frame_y = 999;
        w.set_frame_number(didx, 3);
        let first = {
            use crate::unified_random::UnifiedRandom;
            let mut rng = UnifiedRandom::new(w.seed as i32 + 10);
            rng.next_range(0, 3) as u8
        };
        frame_world(&mut w);
        assert_eq!(
            (w.tiles[didx].frame_x, w.tiles[didx].frame_y),
            (0, 0),
            "the drip frame heals to 0/0"
        );
        assert_eq!(w.frame_number(didx), 3, "the drip keeps its stored frameNumber");
        assert_eq!(
            w.frame_number(w.index(12, 10)),
            first,
            "the later tile takes the first row roll: the drip drew none"
        );
    }

    /// A06-0085 / `WorldGen.cs:57112-57120`: `CactusFrame` re-frames its four
    /// cardinal neighbours (left, up, down, right) when its frame changes. A
    /// cactus in the 3x3 ring reframes its outer neighbour (outside the ring).
    #[test]
    fn a06_0085_cactus_frame_tail_reframes_the_outer_neighbour() {
        let mut w = World::new("t".into(), 21, 21);
        solid(&mut w, 10, 12, 53); // sand base under the cactus
        solid(&mut w, 10, 11, 80); // cactus, a ring cell with a stale frame
        let cidx = w.index(10, 11);
        w.tiles[cidx].frame_x = 999;
        w.tiles[cidx].frame_y = 999;
        solid(&mut w, 11, 11, 0); // dirt outside the 3x3 ring around (9,11)
        let oidx = w.index(11, 11);
        w.tiles[oidx].frame_x = 999;
        w.tiles[oidx].frame_y = 999;
        reframe_area(&mut w, 9, 11, 1, false);
        assert_ne!(
            (w.tiles[cidx].frame_x, w.tiles[cidx].frame_y),
            (999, 999),
            "the ring cactus is re-framed"
        );
        assert_eq!(
            (w.tiles[oidx].frame_x, w.tiles[oidx].frame_y),
            frame_of_variant(&w, 11, 11, w.frame_number(oidx) as usize).unwrap(),
            "the cactus tail reframes the neighbour outside the ring"
        );
    }

    /// A06-0086 / `WorldGen.cs:86306-86325`: the recursive `TileFrameCosmetic`
    /// neighbour tail uses the post-increment `tileReframeCount` (1 from the
    /// top-level call), so a cascade frames the top-level cell plus counters
    /// 1..=24 (24 rings) and stops one cell before the old depth-25 walk.
    #[test]
    fn a06_0086_tile_reframe_cascade_stops_at_csharp_depth_24() {
        let mut w = World::new("t".into(), 60, 30);
        for x in 8..=45 {
            solid(&mut w, x, 10, 1);
            let idx = w.index(x, 10);
            w.tiles[idx].frame_x = 0;
            w.tiles[idx].frame_y = 0;
        }
        reframe_tiles_area(&mut w, 13, 10, 1, false);
        // The scan's leftmost block (12,10) is the top-level cell: its right
        // cascade frames counters 1..=24, i.e. through x = 12 + 24 = 36.
        let last = *w.tile(36, 10).unwrap();
        assert_eq!(
            (last.frame_x, last.frame_y),
            (108, 72),
            "the cell at counter 24 is still re-framed"
        );
        let beyond = *w.tile(37, 10).unwrap();
        assert_eq!(
            (beyond.frame_x, beyond.frame_y),
            (0, 0),
            "the cell beyond counter 24 is not reached (tileReframeCount < 25)"
        );
    }

    /// A06-0088 / `WorldGen.cs:82862-82868`: `Reframe` calls `TileFrame` with
    /// `noBreak: true`, which still runs `TileFrameImportant` for the
    /// `FrameImportantEchoCulling` kinds (`TileID.cs:367`: platforms 19/427/
    /// 435-439 and the planter box 380). `section_tile_frame` must reframe
    /// those while still skipping other frame-important tiles.
    #[test]
    fn a06_0088_section_tile_frame_reframes_echo_culling_platforms_and_planter() {
        let mut w = World::new("t".into(), 400, 300);
        w.seed_frame_rng();
        // Platform 19 between two stone blocks → frameX 90 (`:87060`).
        solid(&mut w, 11, 12, 1);
        solid(&mut w, 12, 12, 19);
        solid(&mut w, 13, 12, 1);
        // Planter boxes 380 with both neighbours 380 → frameX 18
        // (`:86875-86882`).
        solid(&mut w, 19, 12, 380);
        solid(&mut w, 20, 12, 380);
        solid(&mut w, 21, 12, 380);
        // A non-echo-culling frame-important tile (chest 21) is not reframed
        // under `noBreak: true`.
        solid(&mut w, 26, 12, 21);
        for (x, y) in [(12, 12), (20, 12), (26, 12)] {
            let i = w.index(x, y);
            w.tiles[i].frame_x = 0;
            w.tiles[i].frame_y = 0;
        }
        section_tile_frame(&mut w, 0, 0, 0, 0);
        assert_eq!(
            w.tile(12, 12).unwrap().frame_x,
            90,
            "platform 19 is reframed through the platform arm"
        );
        assert_eq!(
            w.tile(20, 12).unwrap().frame_x,
            18,
            "planter box 380 is reframed through the 380 arm"
        );
        assert_eq!(
            w.tile(26, 12).unwrap().frame_x,
            0,
            "the chest 21 is still skipped (TileFrameImportant is noBreak-gated)"
        );
    }

    #[test]
    fn a5_c0634_reframe_area_inner_does_not_clone_frame_important() {
        let src = include_str!("framing.rs").replace("\r\n", "\n");
        let start = src
            .find("fn reframe_area_inner_rng(")
            .expect("reframe_area_inner_rng present");
        let end = start
            + src[start..]
                .find("\nfn reframe_planter_box(")
                .expect("reframe_planter_box follows");
        let body = &src[start..end];
        assert!(
            !body.contains("frame_important.clone()"),
            "reframe_area_inner_rng must not clone frame_important per call"
        );
        assert!(
            body.contains("world.frame_important.get(kind as usize)"),
            "the live table is indexed in place"
        );
    }

    #[test]
    fn a5_c1079_frame_world_skips_five_tile_edge() {
        let mut w = World::new("t".into(), 20, 20);
        let edges = [(3, 10), (10, 3), (16, 10), (10, 16)];
        for (x, y) in edges {
            let i = w.index(x, y);
            w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
            w.tiles[i].set_paint(13);
            w.tiles[i].set_slope(2);
            w.set_invisible_block(x, y, true);
        }
        let inside = w.index(10, 10);
        w.tiles[inside].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.tiles[inside].set_paint(13);
        w.tiles[inside].set_slope(2);
        w.set_invisible_block(10, 10, true);
        frame_world(&mut w);
        for (x, y) in edges {
            let t = *w.tile(x, y).unwrap();
            assert!(t.half_brick(), "edge cell ({x},{y}) keeps half-brick");
            assert_eq!(t.paint(), 13, "edge cell ({x},{y}) keeps paint");
            assert_ne!(t.slope(), 0, "edge cell ({x},{y}) keeps slope");
            assert!(w.invisible_block(x, y), "edge cell ({x},{y}) keeps Echo");
        }
        let t = *w.tile(10, 10).unwrap();
        assert!(!t.half_brick(), "interior inactive cell is still cleared");
        assert_eq!(t.paint(), 0);
        assert_eq!(t.slope(), 0);
        assert!(!w.invisible_block(10, 10));
    }

    #[test]
    fn a5_c1080_section_tile_frame_generating_uses_tile_frame_cosmetic() {
        let mut w = World::new("t".into(), 400, 300);
        w.seed_frame_rng();
        solid(&mut w, 11, 12, 1);
        solid(&mut w, 12, 12, 19);
        solid(&mut w, 13, 12, 1);
        solid(&mut w, 20, 12, 1);
        let generic = w.index(20, 12);
        w.tiles[generic].frame_x = 999;
        w.tiles[generic].frame_y = 999;
        // An active generic tile in the five-tile edge: TileFrameCosmetic has
        // only the one-tile border guard, so it is framed under generating.
        solid(&mut w, 3, 12, 1);
        let edge = w.index(3, 12);
        w.tiles[edge].frame_x = 999;
        w.tiles[edge].frame_y = 999;
        let inactive = w.index(15, 12);
        w.tiles[inactive].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.tiles[inactive].set_paint(13);
        w.tiles[inactive].set_slope(2);
        w.set_invisible_block(15, 12, true);
        with_generating_world(|| {
            section_tile_frame(&mut w, 0, 0, 0, 0);
        });
        assert_eq!(
            (w.tile(12, 12).unwrap().frame_x, w.tile(12, 12).unwrap().frame_y),
            (0, 0),
            "TileFrameCosmetic returns for frame-important tiles"
        );
        let t = *w.tile(15, 12).unwrap();
        assert!(t.half_brick(), "no inactive wipe under generatingWorld");
        assert_eq!(t.paint(), 13);
        assert_ne!(t.slope(), 0);
        assert!(w.invisible_block(15, 12));
        assert_ne!(
            (w.tiles[generic].frame_x, w.tiles[generic].frame_y),
            (999, 999),
            "generic active tiles are framed"
        );
        assert_ne!(
            (w.tiles[edge].frame_x, w.tiles[edge].frame_y),
            (999, 999),
            "TileFrameCosmetic has no five-tile edge guard"
        );

        // Runtime contrast: Reframe -> TileFrame clears and reframes.
        let mut r = World::new("t".into(), 400, 300);
        r.seed_frame_rng();
        solid(&mut r, 11, 12, 1);
        solid(&mut r, 12, 12, 19);
        solid(&mut r, 13, 12, 1);
        let ri = r.index(15, 12);
        r.tiles[ri].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        r.tiles[ri].set_paint(13);
        r.tiles[ri].set_slope(2);
        r.set_invisible_block(15, 12, true);
        section_tile_frame(&mut r, 0, 0, 0, 0);
        assert_eq!(r.tile(12, 12).unwrap().frame_x, 90, "runtime reframes platform");
        assert!(!r.tile(15, 12).unwrap().half_brick(), "runtime clears inactive");
    }
}
