//! The vine grow-tops + the jungle-thorn framing/growth residuals (W4-g83).
//!
//! * [`grow_overground_vines`] (`WorldGen.UpdateWorld_OvergroundTile`'s vine
//!   chain, `WorldGen.cs:73310-73610`): the seven overground grow arms — the
//!   plain/flower 2/52/382 (+ living-leaf 192) arm with the wall/remix flower
//!   pick, then the jungle 60/62/384/226, mushroom 70/528, hallow 109/115,
//!   corrupt 23/661/636, crimson 199/662/205 and ash 633/638 arms. Each grows
//!   the family vine one row below behind the free-below gate, the 10-row
//!   look-up through the family grass and [`grow_more_vines`]' density.
//! * [`too_many_jungle_vines_nearby`] (`WorldGen.cs:74009-74032`): the ±9×±5
//!   clamped box counting active 62, true strictly above `maxCount` (default
//!   6) — the temple-brick 226 arm's density gate.
//! * [`grow_underground_jungle_thorn`] (`WorldGen.cs:74478-74481`): the
//!   underground dispatcher's jungle-thorn arm — a 69 tile runs `GrowSpike`
//!   (69, 60) with NO roll. The port's former overground 69 arm sat inside
//!   `grass_pass`, which 69 is not a member of, so it never fired; it is
//!   DELETED at wiring (contract §3) and the genuine underground arm is
//!   wired after `grow_vine_arm`.
//! * [`thorn_down_merge_frame`] (`WorldGen.cs:83554-83577`): the thorn
//!   down-merge — cases 32/352/69/655 fold a matching grass neighbour BELOW
//!   into the thorn (`down = num`) before the generic block frameset runs.
//!   These are direct `down = num` assignments, NOT `TileMergeAttempt` calls,
//!   so `tools/GenTileData`'s merge parser never emits them. WIRED as the
//!   4-line insertion in `framing.rs::frame_of_variant` after the own-slope
//!   match (contract §4); this name is the thin witness fixture delegating
//!   to the canonical framer (the former standalone re-port dropped).
//!
//! WIRED (W4-g83 wire phase 2, `docs/research/123-vine-wire-contract.md`
//! §3/§4): `grow_overground_vines` rides the END of
//! `growth.rs::update_world_overground_tile` (after the `grass_pass` block —
//! the C# `:73310` vine chain follows the grass/moss arms), the jungle-thorn
//! arm sits right after `grow_vine_arm` in `update_world_underground_tile`
//! (the dead overground-69 arm inside `grass_pass` is DELETED in the same
//! step), and the thorn down-merge is the 4-line `frame_of_variant` insertion
//! after the own-slope match. Both growth fns take the caller's ACTIVE
//! `genRand` stream — the growth phase's `UpdateWorldGen` named stream, no
//! new stream, no reseed. `thorn_down_merge_frame` is the keep-one witness
//! fixture: it delegates to `framing::frame_of_variant` (the standalone
//! re-port + its private RULES copy dropped, contract §4).
//!
//! Deviations: the `Main.netMode == 2` `NetMessage.SendTileSquare` sides are
//! MP scope; `SquareTileFrame` rides [`crate::edit::square_tile_frame_default`]
//! on the threaded stream; `CopyPaintAndCoating` copies the block colour, the
//! block Glow bit and the Echo bit only (`Tile.cs:867-872` — the destination's
//! slope and wall paint/coatings stay put; `growth.rs:528`
//! `copy_paint_and_coating` is the canonical helper, its writes inlined here
//! because it is private to `growth`). The `num24` budget
//! in the plain arm (`:73314-73319`) is dead in the C# (never read) and is not
//! carried. The port-only `frame_important[vine]` write is dropped at wiring
//! (contract §2 — C# never marks the 8 vine kinds frame-important).

use crate::unified_random::UnifiedRandom;
use crate::world::World;

// W4-g83d vine-retire: the module's former `IS_VINE` const + `in_world` +
// `can_hit_line` helpers RETIRED with the `grow_more_vines` re-port — their
// only consumer was the density copy, now the thin delegate below. The
// canonical copies live in `growth.rs` (`IS_VINE` :446 / `can_hit_line`
// :451 / `growth_solid_kind` :485), one owner per mechanic (contract §10.3).

/// `WorldGen.GrowMoreVines` (`WorldGen.cs:46024-46058`): the vine-density cap
/// around `(x, y)` — the ±4/±6/+10 box's active-vine count, the LOS-weighted
/// accumulation below the source (`(j-y)*2`, or `*20` for the mushroom vine
/// 528) and the 60 budget (÷5 → 12 when the SOURCE is 528).
///
/// W4-g83d vine-retire keep-one: the former self-contained re-port (this
/// module's private copy + its `IS_VINE`/`in_world`/`can_hit_line` helpers)
/// RETIRED — `growth.rs::grow_more_vines` is the canonical copy (the same
/// C# window, the same `growth_solid_kind` solid/non-solidTop LOS gate,
/// byte-equivalent behaviour; the two were line-for-line the same port).
/// The contested-`growth.rs` rationale died with the wire phase 2 (§3 —
/// d102/d106/g42 touch only the re-export block); the 2 density witnesses
/// below run against the canonical fn unchanged (contract §10.3).
#[inline]
fn grow_more_vines(world: &World, x: i32, y: i32) -> bool {
    crate::growth::grow_more_vines(world, x, y)
}

/// `WorldGen.TooManyJungleVinesNearby` (`WorldGen.cs:74009-74032`): the ±9×±5
/// box clamped into `[10, maxTiles-1-10]`, counting active 62, true strictly
/// above `maxCount` (the C# default 6).
pub fn too_many_jungle_vines_nearby(world: &World, i: i32, j: i32, max_count: i32) -> bool {
    // `Utils.Clamp` tests the max first (`wind.rs::cs_clamp` convention); the
    // ranges here are well-ordered so a plain clamp matches.
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let x0 = clamp(i - 9, 10, world.width - 1 - 10);
    let x1 = clamp(i + 9, 10, world.width - 1 - 10);
    let y0 = clamp(j - 5, 10, world.height - 1 - 10);
    let y1 = clamp(j + 5, 10, world.height - 1 - 10);
    let mut count = 0;
    for k in x0..=x1 {
        for l in y0..=y1 {
            if world.tile(k, l).is_some_and(|t| t.active() && t.kind == 62) {
                count += 1;
                if count > max_count {
                    return true;
                }
            }
        }
    }
    false
}

/// `Tile.anyLava()` (`Tile.cs`): liquid > 0 AND the lava flag.
#[inline]
fn any_lava(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
}

/// The free-below gate shared by every grow arm: the cell below is inactive
/// and has no lava (`!Main.tile[i, j+1].active() && !anyLava()`).
#[inline]
fn below_clear(world: &World, i: i32, j: i32) -> bool {
    world
        .tile(i, j + 1)
        .is_some_and(|t| !t.active())
        && !any_lava(world, i, j + 1)
}

/// The 10-row look-up through the family grass (`for (num = j; num > j-10;
/// num--)`): a bottom slope aborts (false); the first active `grass` cell
/// (no bottom slope) accepts (true). `grass2` is an optional second accepted
/// kind (the corrupt/crimson arms accept both the grass and its moss-stone).
fn lookup_grass(world: &World, i: i32, j: i32, grass: u16, grass2: Option<u16>) -> bool {
    let mut n = j;
    while n > j - 10 {
        let Some(t) = world.tile(i, n) else {
            n -= 1;
            continue;
        };
        if t.bottom_slope() {
            return false;
        }
        if t.active()
            && !t.bottom_slope()
            && (t.kind == grass || grass2.is_some_and(|g| t.kind == g))
        {
            return true;
        }
        n -= 1;
    }
    false
}

/// Plant the family vine one row below the source: `type = vine`,
/// `active(true)`, `CopyPaintAndCoating(source)`, `SquareTileFrame(i, j+1)`
/// (the C# arms' shared write, e.g. `:73358-73362`). The paint/coating copy
/// is `Tile.CopyPaintAndCoating` (`Tile.cs:867-872`) — colour + block Glow +
/// Echo only, the destination's own slope and wall paint stay untouched.
///
/// `rng` is the growth tick's ACTIVE `genRand` stream (contract §2/§3): the
/// write's `SquareTileFrame` runs the vine/seaweed checks on the SAME stream
/// the caller handed `update_world_*`. The port-only
/// `frame_important[vine] = true` write is DROPPED at wiring (contract §2 —
/// no C# `Main.tileFrameImportant` write exists for the 8 vine kinds; the
/// flag mis-routed vines away from `reframe_area`'s cosmetic pass).
fn plant_vine(
    world: &mut World,
    i: i32,
    j: i32,
    vine: u16,
    paint_src_y: i32,
    rng: &mut UnifiedRandom,
) {
    let dy = j + 1;
    let di = world.index(i, dy);
    let si = world.index(i, paint_src_y);
    if let Some(t) = world.tile_mut(i, dy) {
        t.kind = vine;
        t.flags |= crate::tile::FLAG_ACTIVE;
    }
    // `CopyPaintAndCoating(Main.tile[i, j])` (`WorldGen.cs:73361`,
    // `Tile.cs:867-872`): the block paint colour + the Glow (fullbright) bit +
    // the Echo bit ONLY — NOT the source's slope and NOT its wall paint /
    // wall coatings (the former whole-`meta` + extras copy leaked all three: a
    // sloped source grass turned the fresh vine into a slope tile — which every
    // later 10-row look-up reads via `bottom_slope()` — the source's wall
    // colour came along, and a Glow-painted source lost its Glow).
    // `growth.rs::copy_paint_and_coating` (:528) is the canonical copy of this
    // mechanic but is private to `growth`; promoting it to `pub(crate)` would
    // edit another file, so the same three writes are inlined here.
    let paint = world.tiles[si].paint();
    let glow = world.tiles[si].fullbright_block();
    let echo = world.extras_at(si) & 0x20 != 0;
    world.tiles[di].set_paint(paint);
    if glow {
        world.tiles[di].flags |= crate::tile::FLAG_FULLBRIGHT;
    } else {
        world.tiles[di].flags &= !crate::tile::FLAG_FULLBRIGHT;
    }
    let wall_and_coating = world.extras_at(di);
    world.set_extras_at(
        di,
        if echo {
            wall_and_coating | 0x20
        } else {
            wall_and_coating & !0x20
        },
    );
    crate::edit::square_tile_frame_default(world, i, dy, rng);
}

/// `WorldGen.UpdateWorld_OvergroundTile`'s vine chain
/// (`WorldGen.cs:73310-73610`): the seven overground grow arms, in source
/// order. The first arm (2/52/382/192) is a standalone `if`; the lily-61
/// conversion (`:73370`) is its `else if` (C4-2); the remaining six arms are
/// a SECOND `if`/`else if` chain (`:73382-73609`). `rng` is the C#
/// `WorldGen.genRand`.
///
/// The C# reads the cell type fresh per arm (a prior arm may have changed
/// it); the port re-reads `world.tile(i, j)` at each chain head.
pub fn grow_overground_vines(world: &mut World, i: i32, j: i32, rng: &mut UnifiedRandom) {
    // ---- First chain: the plain/flower arm (`:73312-73381`) ----
    let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
    // `type == 2 || type == 52 || type == 382 || (type == 192 && Next(10)==0)`
    // (`:73312`). The 192 roll draws ONLY when the type is 192 (the `||`
    // short-circuits).
    let plain_arm = kind == 2
        || kind == 52
        || kind == 382
        || (kind == 192 && rng.next_max(10) == 0);
    if plain_arm {
        // `num24 = 60 (20 on 52/382)` (`:73314-73319`) is DEAD in the C# —
        // never read; not carried.
        // `Next(1)==0 && GrowMoreVines && !below.active() && !below.anyLava()`
        // (`:73320`). `Next(1)` always returns 0 but still draws.
        if rng.next_max(1) == 0 && grow_more_vines(world, i, j) && below_clear(world, i, j) {
            // `type3 = 52; if (type==382) type3=382; else if (type!=52) {
            // wall 68/65/66/63 → 382; below-wall → 382; remix Next(5)==0 → 382 }`
            // (`:73323-73342`).
            let mut vine: u16 = 52;
            if kind == 382 {
                vine = 382;
            } else if kind != 52 {
                let wall = world.tile(i, j).map(|t| t.wall).unwrap_or(0);
                let below_wall = world.tile(i, j + 1).map(|t| t.wall).unwrap_or(0);
                let flower_wall = |w: u16| w == 68 || w == 65 || w == 66 || w == 63;
                if flower_wall(wall) {
                    vine = 382;
                } else if flower_wall(below_wall) {
                    vine = 382;
                }
                // `if (Main.remixWorld && genRand.Next(5)==0) type3=382;`
                // (`:73338-73341`) — the roll draws only in a remix world.
                if world.seeds.contains(crate::seeds::SeedFlags::REMIX) && rng.next_max(5) == 0 {
                    vine = 382;
                }
            }
            // The 10-row look-up through dirt 2 (`:73343-73355`).
            if lookup_grass(world, i, j, 2, None) {
                // `CopyPaintAndCoating(Main.tile[i, j])` (`:73361`) — the
                // SOURCE cell, not the cell above.
                plant_vine(world, i, j, vine, j, rng);
            }
        }
    }
    // `:73370-73381` — the overground 61 → 74 jungle-plant lane (C4-2). The
    // old NOTE claimed this was ported in `growth.rs`; that copy is the
    // UNDERGROUND arm (`:74639`), so a surface 61 above jungle grass stayed 61
    // forever. The `Next(3)` is genRand; the 1/4 frame re-roll and the
    // `Next(8)` style are the C#'s `Main.rand` — the same `Main.rand` stream
    // `WorldGen.genRand` aliases (`WorldGen.cs:4349`), so one `rng` is exact.
    else if kind == 61
        && rng.next_max(3) == 0
        && world.tile(i, j + 1).is_none_or(|t| t.kind != 226)
        && world.tile(i, j).is_some_and(|t| t.frame_x < 144)
    {
        if rng.next_max(4) == 0 {
            let fx = 162 + rng.next_max(8) * 18;
            if let Some(t) = world.tile_mut(i, j) {
                t.frame_x = fx as i16;
            }
        }
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 74;
        }
    }

    // ---- Second chain: the six family arms (`:73382-73609`) ----
    // Re-read the type (the first chain does not change the source cell).
    let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
    // Jungle: 60/62/384/226 (`:73382-73424`).
    if (kind == 60 || kind == 62 || kind == 384 || kind == 226) && grow_more_vines(world, i, j) {
        let mut flag = true;
        let mut odds = 30;
        if kind == 62 {
            odds = 10;
        }
        if kind == 226 {
            flag = !too_many_jungle_vines_nearby(world, i, j, 6);
            odds = 20;
        }
        if flag && rng.next_max(odds) == 0 && below_clear(world, i, j) {
            // Look-up through 60/384/226 in ONE walk (`:73398-73410`).
            if lookup_jungle_grass(world, i, j) {
                plant_vine(world, i, j, 62, j, rng);
            }
        }
    } else if (kind == 70 || kind == 528) && grow_more_vines(world, i, j) {
        // Mushroom (`:73425-73461`).
        let odds = if kind == 528 { 7 } else { 70 };
        if rng.next_max(odds) == 0 && below_clear(world, i, j) && lookup_grass(world, i, j, 70, None)
        {
            plant_vine(world, i, j, 528, j, rng);
        }
    } else if (kind == 109 || kind == 115) && grow_more_vines(world, i, j) {
        // Hallow (`:73462-73498`).
        let odds = if kind == 115 { 20 } else { 60 };
        if rng.next_max(odds) == 0 && below_clear(world, i, j) && lookup_grass(world, i, j, 109, None)
        {
            plant_vine(world, i, j, 115, j, rng);
        }
    } else if (kind == 23 || kind == 661 || kind == 636) && grow_more_vines(world, i, j) {
        // Corrupt (`:73499-73535`).
        let odds = if kind == 636 { 20 } else { 60 };
        if rng.next_max(odds) == 0
            && below_clear(world, i, j)
            && lookup_grass(world, i, j, 23, Some(661))
        {
            plant_vine(world, i, j, 636, j, rng);
        }
    } else if (kind == 199 || kind == 662 || kind == 205) && grow_more_vines(world, i, j) {
        // Crimson (`:73536-73572`).
        let odds = if kind == 205 { 20 } else { 60 };
        if rng.next_max(odds) == 0
            && below_clear(world, i, j)
            && lookup_grass(world, i, j, 199, Some(662))
        {
            plant_vine(world, i, j, 205, j, rng);
        }
    } else if (kind == 633 || kind == 638) && grow_more_vines(world, i, j) {
        // Ash (`:73573-73609`).
        let odds = if kind == 638 { 7 } else { 70 };
        if rng.next_max(odds) == 0 && below_clear(world, i, j) && lookup_grass(world, i, j, 633, None)
        {
            plant_vine(world, i, j, 638, j, rng);
        }
    }
}

/// The jungle look-up (`WorldGen.cs:73398-73410`): ONE walk up from `j`
/// accepting `type == 60 || type == 384 || type == 226` (no bottom slope);
/// a bottom slope aborts (false). The three kinds share the single walk so
/// the row order matches the C# (a 226 cell above a 60 cell accepts at the
/// 226 row, and a bottom slope anywhere aborts the whole look-up).
fn lookup_jungle_grass(world: &World, i: i32, j: i32) -> bool {
    let mut n = j;
    while n > j - 10 {
        let Some(t) = world.tile(i, n) else {
            n -= 1;
            continue;
        };
        if t.bottom_slope() {
            return false;
        }
        if t.active() && !t.bottom_slope() && (t.kind == 60 || t.kind == 384 || t.kind == 226) {
            return true;
        }
        n -= 1;
    }
    false
}

/// `WorldGen.UpdateWorld_UndergroundTile`'s jungle-thorn arm
/// (`WorldGen.cs:74478-74481`): a 69 tile runs `GrowSpike(i, j, 69, 60)` with
/// NO roll. Returns true when the arm fired (the cell was a 69).
pub fn grow_underground_jungle_thorn(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    if world.tile(i, j).is_some_and(|t| t.kind == 69) {
        crate::growth::grow_spike(world, i, j, 69, 60, rng);
        true
    } else {
        false
    }
}

/// The 10-row look-up through two accepted kinds (`WorldGen.cs:74670`'s
/// `type == 60 || type == 226`).
fn lookup_two(world: &World, i: i32, j: i32, a: u16, b: u16) -> bool {
    let mut n = j;
    while n > j - 10 {
        let Some(t) = world.tile(i, n) else {
            n -= 1;
            continue;
        };
        if t.bottom_slope() {
            return false;
        }
        if t.active() && !t.bottom_slope() && (t.kind == a || t.kind == b) {
            return true;
        }
        n -= 1;
    }
    false
}

/// `WorldGen.UpdateWorld_UndergroundTile`'s POST-WALL vine chain
/// (`WorldGen.cs:74635-74768`): after `if (!nactive) return;`, a SECOND
/// vine pass runs for every nactive pick — the lily 61 → 74 conversion
/// (`Next(3)`/`Next(4)`/`Next(8)`), then the 60/226/62 (`Next(30)`/`Next(10)`),
/// 633/638 (`Next(70)`/`Next(7)`) and else 70/528 (`Next(70)`/`Next(7)`)
/// arms. C2-3 (the chain was absent entirely).
///
/// RNG order: the C# `if (cond && GrowMoreVines)` calls `GrowMoreVines`
/// before the odds, and the free-below/lava gate is folded into the SAME
/// `if` as the odds (`Next != 0 || active || anyLava → return`), so the
/// draw happens before the gate read.
pub fn grow_underground_post_wall_vines(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
) {
    // `:74639-74650` — the lily 61 → 74 conversion.
    let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
    if kind == 61 && rng.next_max(3) == 0 {
        let below226 = world.tile(i, j + 1).map(|t| t.kind).unwrap_or(0) == 226;
        let frame_x = world.tile(i, j).map(|t| t.frame_x).unwrap_or(0);
        if !below226 && frame_x < 144 {
            if rng.next_max(4) == 0 {
                if let Some(t) = world.tile_mut(i, j) {
                    t.frame_x = (162 + rng.next_max(8) * 18) as i16;
                }
            }
            if let Some(t) = world.tile_mut(i, j) {
                t.kind = 74;
            }
        }
    }
    // `:74651-74688` — the jungle arm; the look-up accepts 60/226 only (the
    // C# source-cell 62 is not a look-up target).
    let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
    if matches!(kind, 60 | 226 | 62) && grow_more_vines(world, i, j) {
        let odds = if kind == 62 { 10 } else { 30 };
        if rng.next_max(odds) != 0 || !below_clear(world, i, j) {
            return;
        }
        if lookup_two(world, i, j, 60, 226) {
            plant_vine(world, i, j, 62, j, rng);
        }
    } else if matches!(kind, 633 | 638) && grow_more_vines(world, i, j) {
        // `:74689-74726` — the ash family.
        let odds = if kind == 638 { 7 } else { 70 };
        if rng.next_max(odds) != 0 || !below_clear(world, i, j) {
            return;
        }
        if lookup_grass(world, i, j, 633, None) {
            plant_vine(world, i, j, 638, j, rng);
        }
    } else {
        // `:74727-74768` — the mushroom family; the kind gate runs BEFORE
        // `GrowMoreVines` (the C# `||` short-circuit).
        if !matches!(kind, 70 | 528) || !grow_more_vines(world, i, j) {
            return;
        }
        let odds = if kind == 528 { 7 } else { 70 };
        if rng.next_max(odds) != 0 || !below_clear(world, i, j) {
            return;
        }
        if lookup_grass(world, i, j, 70, None) {
            plant_vine(world, i, j, 528, j, rng);
        }
    }
}

// (`grow_spike`'s own `SquareTileFrame` seam threads the same `rng` - the
// spike write's framing dispatch runs on the caller's active stream.)

/// The thorn down-merge frame (`WorldGen.cs:83554-83577`) — the W4-g83
/// keep-one (contract §4): after the 4-line `down = num` insertion landed in
/// `framing.rs::frame_of_variant` (post-own-slope, the direct assignments the
/// GenTileData merge parser never emits), the former standalone re-port
/// became a duplicate and DROPPED; this thin witness fixture delegates to
/// the canonical framer, keeping the thorn-kind gate (a non-thorn cell has
/// no merge frame — `None`). The 4 down-merge witnesses below rebind here
/// unchanged (they assert frames, not internals).
pub fn thorn_down_merge_frame(world: &World, x: i32, y: i32, variant: usize) -> Option<(i16, i16)> {
    let tile = world.tile(x, y)?;
    if !tile.active() || !matches!(tile.kind, 32 | 352 | 69 | 655) {
        return None;
    }
    crate::framing::frame_of_variant(world, x, y, variant)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world() -> World {
        World::new("t".into(), 200, 200)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    // ---- TooManyJungleVinesNearby ----

    // The ±9×±5 box counts active 62; six is the cap (not too many), seven is.
    #[test]
    fn w4_g83_too_many_jungle_vines_counts_the_box() {
        let mut w = world();
        // Six 62 cells inside the box around (100, 100).
        for (dx, dy) in [(-2, 0), (-1, 0), (0, 0), (1, 0), (2, 0), (3, 0)] {
            put(&mut w, 100 + dx, 100 + dy, 62);
        }
        assert!(!too_many_jungle_vines_nearby(&w, 100, 100, 6), "six == cap");
        put(&mut w, 104, 100, 62); // seventh
        assert!(too_many_jungle_vines_nearby(&w, 100, 100, 6), "seven > cap");
        // A 62 outside the box (±10 columns) does not count.
        let mut w2 = world();
        for dy in 0..7 {
            put(&mut w2, 110, 100 + dy, 62);
        }
        assert!(!too_many_jungle_vines_nearby(&w2, 100, 100, 6));
    }

    // The clamp: an anchor at the world edge still scans a valid box.
    #[test]
    fn w4_g83_too_many_jungle_vines_clamps_the_edge() {
        let w = world();
        assert!(!too_many_jungle_vines_nearby(&w, 0, 0, 6));
        assert!(!too_many_jungle_vines_nearby(&w, 199, 199, 6));
    }

    // ---- GrowMoreVines density ----

    // An empty interior passes; the mushroom source's budget is 12 not 60.
    #[test]
    fn w4_g83_grow_more_vines_the_mushroom_budget() {
        let mut w = world();
        assert!(grow_more_vines(&w, 100, 100), "empty box passes");
        // A 528 source divides the budget by 5. Fill the box with 13 vine
        // cells (no LOS weight, all at/above the source row): > 12 fails.
        put(&mut w, 100, 100, 528);
        let mut placed = 0;
        for dx in -4..=4 {
            for dy in -6..=0 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                if placed >= 13 {
                    break;
                }
                put(&mut w, 100 + dx, 100 + dy, 52);
                placed += 1;
            }
        }
        assert!(!grow_more_vines(&w, 100, 100), "13 > 12 mushroom budget");
        // A plain 52 source keeps the 60 budget: the same 13 cells pass.
        put(&mut w, 100, 100, 52);
        assert!(grow_more_vines(&w, 100, 100), "13 < 60 plain budget");
    }

    // The 30-tile border guard refuses an edge anchor.
    #[test]
    fn w4_g83_grow_more_vines_the_border_guard() {
        let w = world();
        assert!(!grow_more_vines(&w, 10, 100));
        assert!(!grow_more_vines(&w, 100, 10));
    }

    // ---- The overground grow arms ----

    // The plain arm: dirt 2 with a free cell below grows a 52 vine (the
    // Next(1) always fires, the look-up finds the dirt at the source row).
    #[test]
    fn w4_g83_the_plain_arm_grows_a_vine_below_dirt() {
        let mut w = world();
        put(&mut w, 100, 100, 2); // dirt
        let mut grew = 0;
        for seed in 1u64..200 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 101).is_some_and(|t| t.active() && t.kind == 52) {
                grew += 1;
            }
        }
        assert!(grew > 0, "the plain arm grows 52 ({grew}/199)");
    }

    // The flower-wall pick: dirt with wall 65 grows a 382 flower vine.
    #[test]
    fn w4_g83_the_flower_wall_pick_grows_382() {
        let mut w = world();
        put(&mut w, 100, 100, 2);
        let __bi = w.index(100, 100);
        w.tiles[__bi].wall = 65; // living-wood wall
        let mut grew382 = 0;
        for seed in 1u64..200 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 101).is_some_and(|t| t.active() && t.kind == 382) {
                grew382 += 1;
            }
        }
        assert!(grew382 > 0, "wall 65 picks the flower 382 ({grew382}/199)");
    }

    // A 52 vine source keeps the 52 type (no flower pick) and grows below.
    #[test]
    fn w4_g83_a_vine_source_grows_the_same_family() {
        let mut w = world();
        put(&mut w, 100, 99, 2); // dirt support above
        put(&mut w, 100, 100, 52); // the vine source
        let mut grew = 0;
        for seed in 1u64..200 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 101).is_some_and(|t| t.active() && t.kind == 52) {
                grew += 1;
            }
        }
        assert!(grew > 0, "a 52 source grows 52 ({grew}/199)");
    }

    // The mushroom arm: 70 grass grows 528 at the 1/70 odds.
    #[test]
    fn w4_g83_the_mushroom_arm_grows_528() {
        let mut w = world();
        put(&mut w, 100, 100, 70);
        let mut grew = 0;
        for seed in 1u64..2000 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 101).is_some_and(|t| t.active() && t.kind == 528) {
                grew += 1;
            }
        }
        assert!(grew > 0, "the mushroom arm grows 528 ({grew}/1999)");
    }

    // The jungle arm: 60 grass grows 62 at the 1/30 odds.
    #[test]
    fn w4_g83_the_jungle_arm_grows_62() {
        let mut w = world();
        put(&mut w, 100, 100, 60);
        let mut grew = 0;
        for seed in 1u64..2000 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 101).is_some_and(|t| t.active() && t.kind == 62) {
                grew += 1;
            }
        }
        assert!(grew > 0, "the jungle arm grows 62 ({grew}/1999)");
    }

    // The free-below gate: an active cell below blocks every arm.
    #[test]
    fn w4_g83_an_occupied_cell_below_blocks_growth() {
        let mut w = world();
        put(&mut w, 100, 100, 2);
        put(&mut w, 100, 101, 1); // stone below
        for seed in 1u64..100 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            assert_eq!(w.tile(100, 101).unwrap().kind, 1, "the stone stays");
        }
    }

    // ---- The underground jungle-thorn arm ----

    // A 69 tile fires GrowSpike(69, 60); a non-69 does not.
    #[test]
    fn w4_g83_the_underground_thorn_arm_fires_on_69() {
        let mut w = world();
        put(&mut w, 100, 100, 69);
        let mut rng = UnifiedRandom::new(1);
        assert!(grow_underground_jungle_thorn(&mut w, 100, 100, &mut rng));
        // A dirt cell does not fire.
        put(&mut w, 100, 100, 2);
        assert!(!grow_underground_jungle_thorn(&mut w, 100, 100, &mut rng));
    }

    // ---- The thorn down-merge frame ----

    // A lone thorn 69 (no neighbours) frames to the isolated block frame.
    #[test]
    fn w4_g83_a_lone_thorn_uses_the_isolated_frame() {
        let mut w = world();
        put(&mut w, 100, 100, 69);
        for v in 0..3 {
            let f = thorn_down_merge_frame(&w, 100, 100, v).unwrap();
            assert_eq!(f, ([(162, 54), (180, 54), (198, 54)][v]), "variant {v}");
        }
    }

    // The down-merge: a 69 thorn with jungle grass 60 BELOW folds the down
    // slot into the thorn, so the frame is the "single open side UP" row
    // (down merged) — (108,0)/(126,0)/(144,0), NOT the isolated frame.
    #[test]
    fn w4_g83_the_thorn_down_merge_folds_the_grass() {
        let mut w = world();
        put(&mut w, 100, 100, 69);
        put(&mut w, 100, 101, 60); // jungle grass below
        for v in 0..3 {
            let f = thorn_down_merge_frame(&w, 100, 100, v).unwrap();
            assert_eq!(f, ([(108, 0), (126, 0), (144, 0)][v]), "down merged, variant {v}");
        }
        // Without the merge (a stone below instead) the down slot stays open
        // → the isolated frame.
        put(&mut w, 100, 101, 1);
        let f = thorn_down_merge_frame(&w, 100, 100, 0).unwrap();
        assert_eq!(f, (162, 54), "stone below does not merge");
    }

    // The four thorn kinds each merge their paired grass: 32↔23, 352↔199,
    // 69↔60, 655↔60.
    #[test]
    fn w4_g83_the_four_thorn_merge_pairs() {
        for (thorn, grass) in [(32u16, 23u16), (352, 199), (69, 60), (655, 60)] {
            let mut w = world();
            put(&mut w, 100, 100, thorn);
            put(&mut w, 100, 101, grass);
            let f = thorn_down_merge_frame(&w, 100, 100, 0).unwrap();
            assert_eq!(f, (108, 0), "thorn {thorn} merges grass {grass}");
        }
    }

    // A non-thorn cell returns None.
    #[test]
    fn w4_g83_a_non_thorn_has_no_merge_frame() {
        let mut w = world();
        put(&mut w, 100, 100, 2);
        assert!(thorn_down_merge_frame(&w, 100, 100, 0).is_none());
    }

    // The slope adjustments run BEFORE the down-merge (`:83141-83209` precedes
    // `:83554`): a top-sloped grass-below cell has its down slot hidden (-1),
    // so it does NOT merge — the thorn keeps the isolated frame.
    #[test]
    fn w4_g83_a_sloped_grass_below_does_not_merge() {
        let mut w = world();
        put(&mut w, 100, 100, 69);
        put(&mut w, 100, 101, 60);
        let __bi = w.index(100, 101);
        w.tiles[__bi].set_slope(1); // top slope hides the down slot
        let f = thorn_down_merge_frame(&w, 100, 100, 0).unwrap();
        assert_eq!(f, (162, 54), "sloped grass below: down hidden, no merge");
    }

    /// C4-2 (`WorldGen.cs:73370-73381`): the OVERGROUND 61 → 74 jungle-plant
    /// lane (the underground twin lives in `growth.rs`). `Next(3)` gates, a
    /// 1/4 frame re-roll (`162 + Next(8)*18`) can fire, then the type becomes
    /// 74 unless the cell below is 226 or `frameX >= 144`.
    #[test]
    fn c4_2_the_overground_61_converts_to_74() {
        let mut base = world();
        put(&mut base, 100, 100, 61);
        put(&mut base, 100, 101, 60); // jungle grass below (not 226)
        let mut converted = false;
        for seed in 0..4_000u64 {
            let mut w = base.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            if w.tile(100, 100).is_some_and(|t| t.kind == 74) {
                converted = true;
                break;
            }
        }
        assert!(converted, "the surface 61 converted to 74");

        // The below-226 veto: no seed converts.
        let mut w = world();
        put(&mut w, 100, 100, 61);
        put(&mut w, 100, 101, 226);
        for seed in 0..256u64 {
            let mut w = w.clone();
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_overground_vines(&mut w, 100, 100, &mut rng);
            assert_eq!(
                w.tile(100, 100).map(|t| t.kind),
                Some(61),
                "the 226 below blocks the conversion"
            );
        }
    }
}
