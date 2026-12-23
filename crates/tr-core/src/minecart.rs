//! The minecart track-switch machinery — `Terraria.Minecart`'s connection
//! tables (`Minecart.cs:103-547` `Initialize`), `GetNearbyTilesSetLookupIndex`
//! (`:1185-1213`), `FrameTrack` (`:958-1183`) and `FlipSwitchTrack`
//! (`:1313-1336`).
//!
//! **Shared-table note (research/95 §6 + research/71 §1-2)**: this module is
//! NOT deprecated — it is the single source of the connection tables
//! (`LEFT_SIDE_CONNECTION`, `RIGHT_SIDE_CONNECTION`, `TRACK_TYPE`,
//! `BOOST_LEFT`, `FIRST_PRESSURE_FRAME`), embedded by `tr-app/src/minecart.rs`'s
//! `TRACK_FRAMES` superset. The runtime wiring/hammer/net-17 callers use the
//! app superset (`tr-app/src/minecart.rs::frame_track` / `flip_switch_track` /
//! `refit_tracks_around`); this module's `frame_track` serves the worldgen
//! track pass (pound: false) and the tr-core tests, its `flip_switch_track`
//! is test-only. The `(pound & flag4) && !mute` fail tail runs the tr-core 3×3
//! `SquareTileFrame` wake, whose `TileFrameImportant` case 314 arm
//! (`edit/kill.rs`) refits the tracks (+ rope-end framing); the app-layer
//! cue/dust run in the `net_apply.rs` kind-15 host/client arms. See
//! `docs/research/133-f11-unique-folds.md` §4b.
//!
//! W4-f11 ports the slice the wiring switch-track arm (`Wiring.cs:1748-1753`,
//! tile 314) needs: `FlipSwitchTrack` and the `FrameTrack(pound: true, mute:
//! true)` it calls. The tables are hand-transcribed from `Initialize`'s
//! sequential `num++` writes (the C# builds them imperatively; the port keeps
//! the resolved per-frame rows). The riding/physics half (`TrackCollision`,
//! `GetOnTrack`, the mount delegates) stays unported — this module is the
//! track-FRAMING seam the hammer's pound arm (`edit/hammer.rs`'s `Consumed`
//! note) and the wire arm share.

use crate::world::World;

/// `Minecart._leftSideConnection` (`Minecart.cs:110`, the `Initialize` writes
/// `:125-419`): per track frame, the left neighbour's vertical offset class
/// (−1 = no left connection, 0/1/2 = up/level/down). Index = `tile.frameX`.
/// Hand-transcribed from the sequential `num++` rows (frame 0 at `:125`,
/// frame 35 at `:419`); the pin test below replays the C# row order.
pub const LEFT_SIDE_CONNECTION: [i32; 36] = [
    -1, 1, -1, 1, 2, 1, 1, 0, 0, 2, 2, -1, 0, -1, -1, 1, 2, -1, 0, -1, -1, 1, -1, 1, -1, 1, 2,
    -1, 0, -1, 1, 1, 0, 2, 0, 2,
];

/// `Minecart._rightSideConnection` (`Minecart.cs:109`, `Initialize`
/// `:126-420`): the right neighbour's offset class. Index = `tile.frameX`.
pub const RIGHT_SIDE_CONNECTION: [i32; 36] = [
    -1, 1, 1, -1, 1, 2, 0, 1, 2, 0, -1, 2, -1, 0, 1, -1, -1, 2, -1, 0, -1, 1, 1, -1, 1, -1, -1,
    2, -1, 0, 1, 1, 2, 0, 2, 0,
];

/// `Minecart._trackType` (`Minecart.cs:111`, `Initialize` `:299-425`): 0 =
/// plain rail, 1 = pressure plate, 2 = booster. Index = `tile.frameX`. The
/// C# array zero-initialises and only writes the type-1 rows (frames 20-23,
/// `:299`/`:304`/`:310`/`:316`) and the type-2 rows (frames 30-35,
/// `:379`/`:385`/`:395`/`:405`/`:415`/`:425`).
pub const TRACK_TYPE: [i32; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 2,
    2, 2, 2, 2, 2,
];

/// `Minecart._boostLeft` (`Minecart.cs:112`, `Initialize` `:380-426`): the
/// booster frames' direction (30 false, 31 true, 32 false, 33 true, 34 true,
/// 35 false). Only the type-2 rows carry a meaningful value; the rest keep
/// the bool-array default.
pub const BOOST_LEFT: [bool; 36] = [
    false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, false, false, false, false, false, false, false, false,
    false, false, false, false, false, true, false, true, true, false,
];

/// `Minecart._firstPressureFrame` (`Minecart.cs:519-531`): the first type-1
/// frame — 20.
pub const FIRST_PRESSURE_FRAME: i16 = 20;

/// `Minecart._firstLeftBoostFrame` (`Minecart.cs:532-539`): the first
/// track_type-2 frame whose `_boostLeft` is true — 31.
pub const FIRST_LEFT_BOOST_FRAME: i16 = 31;

/// `Minecart._firstRightBoostFrame` (`Minecart.cs:540-544`): the first
/// track_type-2 frame whose `_boostLeft` is false — 30.
pub const FIRST_RIGHT_BOOST_FRAME: i16 = 30;

/// `Minecart.GetNearbyTilesSetLookupIndex` (`Minecart.cs:1185-1213`): the
/// 6-bit mask of which of the six diagonal/side neighbours are track tiles
/// (314). Bit order: (i−1,j−1)=1, (i−1,j)=2, (i−1,j+1)=4, (i+1,j−1)=8,
/// (i+1,j)=16, (i+1,j+1)=32. The C# tests `.type == 314` WITHOUT an `active()`
/// gate (a deactivated track still counts) — kept verbatim.
pub fn nearby_tiles_set_lookup_index(world: &World, i: i32, j: i32) -> i32 {
    let mut num = 0;
    let is_track = |x: i32, y: i32| world.tile(x, y).is_some_and(|t| t.kind == 314);
    if is_track(i - 1, j - 1) {
        num += 1;
    }
    if is_track(i - 1, j) {
        num += 2;
    }
    if is_track(i - 1, j + 1) {
        num += 4;
    }
    if is_track(i + 1, j - 1) {
        num += 8;
    }
    if is_track(i + 1, j) {
        num += 16;
    }
    if is_track(i + 1, j + 1) {
        num += 32;
    }
    num
}

/// `Minecart._trackSwitchOptions` (`Minecart.cs:449-518`): for each of the 64
/// neighbour masks, the list of track frames whose side-connection mask fits.
/// Built once from the connection tables (the C# `Initialize` loop). A mask
/// with <2 neighbours requires an EXACT connection match; otherwise the
/// frame's connection bits must be a non-zero subset of the mask.
fn track_switch_options() -> &'static [Option<Vec<i32>>] {
    static OPTIONS: std::sync::OnceLock<Vec<Option<Vec<i32>>>> = std::sync::OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut out: Vec<Option<Vec<i32>>> = Vec::with_capacity(64);
        for mask in 0..64i32 {
            // `num24` = the mask's popcount (`:452-459`).
            let mut num24 = 0;
            let mut bit = 1;
            while bit < 256 {
                if (mask & bit) == bit {
                    num24 += 1;
                }
                bit <<= 1;
            }
            let mut frames = Vec::new();
            for frame in 0..36i32 {
                // `num28` = the frame's connection bitmask (`:464-488`).
                let mut num28 = 0;
                match LEFT_SIDE_CONNECTION[frame as usize] {
                    0 => num28 |= 1,
                    1 => num28 |= 2,
                    2 => num28 |= 4,
                    _ => {}
                }
                match RIGHT_SIDE_CONNECTION[frame as usize] {
                    0 => num28 |= 8,
                    1 => num28 |= 0x10,
                    2 => num28 |= 0x20,
                    _ => {}
                }
                // `:489-499` — the fit rule.
                if num24 < 2 {
                    if mask != num28 {
                        continue;
                    }
                } else if num28 == 0 || (mask & num28) != num28 {
                    continue;
                }
                frames.push(frame);
            }
            if frames.is_empty() {
                out.push(None);
            } else {
                out.push(Some(frames));
            }
        }
        out
    })
}

/// One mask's option slice (`_trackSwitchOptions[mask]`,
/// `Minecart.cs:449-518`): the shared single-table lookup both layers use.
pub fn track_switch_options_for_mask(mask: u32) -> Option<&'static [i32]> {
    track_switch_options()
        .get(mask as usize)
        .and_then(|o| o.as_deref())
}

/// [`frame_track`]'s evaluation half (`Minecart.FrameTrack`,
/// `Minecart.cs:958-1183`): re-derive the track's front/back frames from its
/// neighbours. `pound` selects the switch-cycle branch (the hammer/wire
/// path); `mute` suppresses the fail-tile kill and gates non-314 tiles.
/// Returns `(reframed, fail_kill)`: the C# bool plus the
/// `(pound & flag4) && !mute` fail-tile condition (`:1178-1181`), WITHOUT
/// running the tr-core `SquareTileFrame` wake — the app layer calls this
/// directly and runs its own cue/dust tail (`net_apply.rs`,
/// `world_sim/editing.rs`).
pub fn frame_track_eval(
    world: &mut World,
    i: i32,
    j: i32,
    pound: bool,
    mute: bool,
) -> (bool, bool) {
    let Some(tile) = world.tile(i, j).copied() else {
        return (false, false);
    };
    // `:970-973` — `mute && type != 314` refuses.
    if mute && tile.kind != 314 {
        return (false, false);
    }
    let lookup = nearby_tiles_set_lookup_index(world, i, j);
    let num = i32::from(tile.frame_x); // FrontTrack
    let num2 = i32::from(tile.frame_y); // BackTrack
    let num3 = if num >= 0 && num < TRACK_TYPE.len() as i32 {
        TRACK_TYPE[num as usize]
    } else {
        0
    };
    let options = track_switch_options();
    let array = match options.get(lookup as usize).and_then(|o| o.as_deref()) {
        Some(a) => a,
        None => {
            // `:981-990` — no options: pound refuses, else reset to (0, −1).
            if pound {
                return (false, false);
            }
            world.set_tile_frame_x(i, j, 0);
            world.set_tile_frame_y(i, j, -1);
            return (false, false);
        }
    };
    let mut num4 = -1i32; // the chosen front index
    let mut num5 = -1i32; // the chosen back index
    if !pound {
        // `:991-1054` — the placement branch.
        let mut num6 = -1i32;
        let mut num7 = -1i32;
        let mut flag = false;
        for (k, &opt) in array.iter().enumerate() {
            if num2 == opt {
                num5 = k as i32;
            }
            if TRACK_TYPE[opt as usize] != num3 {
                continue;
            }
            if LEFT_SIDE_CONNECTION[opt as usize] == -1
                || RIGHT_SIDE_CONNECTION[opt as usize] == -1
            {
                if num == opt {
                    num4 = k as i32;
                    flag = true;
                }
                if num6 == -1 {
                    num6 = k as i32;
                }
            } else {
                if num == opt {
                    num4 = k as i32;
                    flag = false;
                }
                if num7 == -1 {
                    num7 = k as i32;
                }
            }
        }
        if num7 != -1 {
            if (num4 == -1) | flag {
                num4 = num7;
            }
        } else {
            if num4 == -1 {
                match num3 {
                    2 | 1 => return (false, false),
                    _ => {}
                }
                num4 = num6;
            }
            num5 = -1;
        }
    } else {
        // `:1055-1124` — the pound (switch-cycle) branch.
        for (l, &opt) in array.iter().enumerate() {
            if num == opt {
                num4 = l as i32;
            }
            if num2 == opt {
                num5 = l as i32;
            }
        }
        let mut num9 = 0; // two-sided count
        let mut num10 = 0; // one-sided count
        for &opt in array {
            if TRACK_TYPE[opt as usize] == num3 {
                if LEFT_SIDE_CONNECTION[opt as usize] == -1
                    || RIGHT_SIDE_CONNECTION[opt as usize] == -1
                {
                    num10 += 1;
                } else {
                    num9 += 1;
                }
            }
        }
        if num9 < 2 && num10 < 2 {
            return (false, false);
        }
        let flag2 = num9 == 0;
        let mut flag3 = false;
        if !flag2 {
            // `:1090-1105` — advance the back index to a different two-sided
            // connection of the same type.
            while !flag3 {
                num5 += 1;
                if num5 >= array.len() as i32 {
                    num5 = -1;
                    break;
                }
                let a = array[num5 as usize] as usize;
                // `array[num4]` (`:1100`) — the C# indexes the front frame
                // UNGUARDED: a front frame absent from the option list leaves
                // `num4 == -1` and throws IndexOutOfRangeException here. Same
                // assert as e20's `c0773`; it sits AFTER the exhausted-back
                // break (`:1095-1099`) so that break path still reaches the
                // front shift (`:1106-1123`) with `num4 == -1` in the C#.
                assert!(
                    num4 >= 0,
                    "FrameTrack: front frame absent from the switch options (C# IndexOutOfRange)"
                );
                let b = array[num4 as usize] as usize;
                if (LEFT_SIDE_CONNECTION[a] != LEFT_SIDE_CONNECTION[b]
                    || RIGHT_SIDE_CONNECTION[a] != RIGHT_SIDE_CONNECTION[b])
                    && TRACK_TYPE[a] == num3
                    && LEFT_SIDE_CONNECTION[a] != -1
                    && RIGHT_SIDE_CONNECTION[a] != -1
                {
                    flag3 = true;
                }
            }
        }
        if !flag3 {
            // `:1106-1123` — advance the front index to a matching connection
            // class (one-sided when flag2, two-sided otherwise).
            loop {
                num4 += 1;
                if num4 >= array.len() as i32 {
                    num4 = -1;
                    loop {
                        num4 += 1;
                        let a = array[num4 as usize] as usize;
                        if TRACK_TYPE[a] == num3
                            && (LEFT_SIDE_CONNECTION[a] == -1
                                || RIGHT_SIDE_CONNECTION[a] == -1)
                                == flag2
                        {
                            break;
                        }
                    }
                    break;
                }
                let a = array[num4 as usize] as usize;
                if TRACK_TYPE[a] == num3
                    && (LEFT_SIDE_CONNECTION[a] == -1 || RIGHT_SIDE_CONNECTION[a] == -1) == flag2
                {
                    break;
                }
            }
        }
    }
    // `:1125-1157` — did the front/back change? (the fail-tile gate).
    let mut flag4 = false;
    let front_now = world.tile_frame_x(i, j);
    let back_now = world.tile_frame_y(i, j);
    match num4 {
        -2 => {
            if front_now != i32::from(FIRST_PRESSURE_FRAME) {
                flag4 = true;
            }
        }
        -1 => {
            if front_now != 0 {
                flag4 = true;
            }
        }
        _ => {
            if front_now != array[num4 as usize] {
                flag4 = true;
            }
        }
    }
    if num5 == -1 {
        if back_now != -1 {
            flag4 = true;
        }
    } else if back_now != array[num5 as usize] {
        flag4 = true;
    }
    // `:1158-1177` — the writes.
    match num4 {
        -2 => world.set_tile_frame_x(i, j, i32::from(FIRST_PRESSURE_FRAME)),
        -1 => world.set_tile_frame_x(i, j, 0),
        _ => world.set_tile_frame_x(i, j, array[num4 as usize]),
    }
    if num5 == -1 {
        world.set_tile_frame_y(i, j, -1);
    } else {
        world.set_tile_frame_y(i, j, array[num5 as usize]);
    }
    // `:1178-1181` — `(pound & flag4) && !mute` → `WorldGen.KillTile(i, j,
    // fail: true)` (`WorldGen.cs:64145`). The wiring flip passes mute: true,
    // so this never fires there; the hammer and the net-17 reader
    // (`MessageBuffer.cs:1281`, default mute: false) run the full app fail
    // tick (`net_apply.rs` kind-15 host/client arms, `world_sim/editing.rs`
    // `TrackHammer`: 314 cue, 3 type-213 fail dusts, `SquareTileFrame` wake,
    // `refit_tracks_around`) on the caller's live stream. This tr-core seam
    // keeps the core slice only: the `!tile.active()` early return
    // (`:64157-64160`) gates the wake, and the 3×3 `SquareTileFrame` wake now
    // includes `TileFrameImportant`'s case 314 (`FrameTrack(pound: false)` +
    // `HandleRopeEndFraming`, `WorldGen.cs:86801-86806`) through
    // `edit/kill.rs`'s 314 arm. `legacy_gen_rng` only feeds the seaweed tip
    // re-rolls; the cue/dust are app-layer.
    (true, (pound & flag4) && !mute)
}

/// `Minecart.FrameTrack` (`Minecart.cs:958-1183`): [`frame_track_eval`] plus
/// the tr-core fail-tile tail — the `(pound & flag4) && !mute` condition of
/// `:1178-1181` runs `WorldGen.KillTile(i, j, fail: true)`'s core slice
/// (`square_tile_frame_gen_legacy_runtime`, gated on the `!tile.active()`
/// early return `:64157-64160`). Returns the C# bool (false = no valid
/// switch).
pub fn frame_track(world: &mut World, i: i32, j: i32, pound: bool, mute: bool) -> bool {
    let (reframed, fail_kill) = frame_track_eval(world, i, j, pound, mute);
    if fail_kill && world.tile(i, j).is_some_and(|t| t.active()) {
        crate::edit::square_tile_frame_gen_legacy_runtime(world, i, j);
    }
    reframed
}

/// `Minecart.FlipSwitchTrack` (`Minecart.cs:1313-1336`): the wiring
/// switch-track arm (`Wiring.cs:1748-1753`). `FrontTrack` = frameX, `BackTrack` =
/// frameY (`:1650-1668`). A plain rail (type 0) with a back connection swaps
/// front/back; a booster (type 2) re-frames via `FrameTrack(pound, mute)`.
/// Returns whether the C# then broadcasts `NetMessage.SendTileSquare(-1, i, j)`
/// (`Minecart.cs:1328` type-0 swap / `:1333` type-2 reframe).
pub fn flip_switch_track(world: &mut World, i: i32, j: i32) -> bool {
    let Some(tile) = world.tile(i, j).copied() else {
        return false;
    };
    let num = i32::from(tile.frame_x); // FrontTrack
    if num == -1 {
        return false;
    }
    // `_trackType[num]` is UNGUARDED in C# (`:1321`): a front outside 0..35
    // throws `IndexOutOfRangeException`; the port panics the same way.
    match TRACK_TYPE[num as usize] {
        0 => {
            let back = i32::from(tile.frame_y); // BackTrack
            if back != -1 {
                world.set_tile_frame_x(i, j, back);
                world.set_tile_frame_y(i, j, num);
                true
            } else {
                false
            }
        }
        2 => {
            frame_track(world, i, j, true, true);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put_track(w: &mut World, x: i32, y: i32, front: i16, back: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 314,
            frame_x: front,
            frame_y: back,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// The connection tables' popcount sanity: frame 0 is the isolated rail
    /// (both sides −1), frame 1 the level straight (both 1).
    #[test]
    fn w4_f11_the_track_tables_transcribe_the_isolated_and_straight_frames() {
        assert_eq!(LEFT_SIDE_CONNECTION[0], -1);
        assert_eq!(RIGHT_SIDE_CONNECTION[0], -1);
        assert_eq!(TRACK_TYPE[0], 0);
        assert_eq!(LEFT_SIDE_CONNECTION[1], 1);
        assert_eq!(RIGHT_SIDE_CONNECTION[1], 1);
        // The pressure frames 20..23 are type 1; the boosters 30..35 type 2.
        assert_eq!(TRACK_TYPE[20], 1);
        assert_eq!(FIRST_PRESSURE_FRAME, 20);
        assert_eq!(TRACK_TYPE[30], 2);
        assert!(!BOOST_LEFT[30]);
        assert!(BOOST_LEFT[31]);
    }

    /// `FlipSwitchTrack`'s type-0 arm (`Minecart.cs:1323-1330`): a plain rail
    /// with a back connection swaps front/back.
    #[test]
    fn w4_f11_a_plain_rail_swaps_front_and_back() {
        let mut w = world();
        // frame 2 (left −1, right 1) with back frame 3.
        put_track(&mut w, 10, 20, 2, 3);
        flip_switch_track(&mut w, 10, 20);
        assert_eq!(w.tile_frame_x(10, 20), 3, "front took the back");
        assert_eq!(w.tile_frame_y(10, 20), 2, "back took the front");
    }

    /// `FlipSwitchTrack`'s no-back guard (`:1324`): a plain rail with back −1
    /// does nothing.
    #[test]
    fn w4_f11_a_plain_rail_without_a_back_connection_is_a_no_op() {
        let mut w = world();
        put_track(&mut w, 10, 20, 1, -1);
        flip_switch_track(&mut w, 10, 20);
        assert_eq!(w.tile_frame_x(10, 20), 1);
        assert_eq!(w.tile_frame_y(10, 20), -1);
    }

    /// c28637/c28638 — the C# `FlipSwitchTrack` sends
    /// `NetMessage.SendTileSquare(-1, i, j)` after the type-0 swap with a back
    /// (`Minecart.cs:1328`) and after the type-2 reframe (`:1333`); the bool
    /// return reports exactly those arms to the caller.
    #[test]
    fn c28637_flip_reports_the_send_tile_square_arms() {
        let mut w = world();
        put_track(&mut w, 10, 20, 2, 3);
        assert!(flip_switch_track(&mut w, 10, 20), "type-0 swap with a back sends");
        put_track(&mut w, 10, 20, 1, -1);
        assert!(!flip_switch_track(&mut w, 10, 20), "type-0 without a back sends nothing");
        put_track(&mut w, 10, 20, 20, -1);
        assert!(!flip_switch_track(&mut w, 10, 20), "type-1 pressure track sends nothing");
    }

    /// c28639/c28640 — C# guards only `num == -1` and then indexes
    /// `_trackType[num]` unguarded (`Minecart.cs:1316-1321`), throwing
    /// `IndexOutOfRangeException` for a front outside 0..35; the port panics
    /// the same way instead of silently returning.
    #[test]
    #[should_panic(expected = "index out of bounds")]
    fn c28639_flip_with_an_out_of_range_front_panics_like_csharp() {
        let mut w = world();
        put_track(&mut w, 10, 20, 36, -1);
        let _ = flip_switch_track(&mut w, 10, 20);
    }

    /// W4-g48 f11-tail-fix pin: the `(pound & flag4) && !mute` fail tail
    /// (`:1178-1181`) NEVER removes the track — the C# `KillTile(fail: true)`
    /// converts grass/moss + wakes framing and returns (`WorldGen.cs:64145-64365`),
    /// and tile 314 matches none of the conversion rows. The f11 body's
    /// `kill_tile(world, i, j, true)` mapped `true` to no_item and KILLED the
    /// tile; the net-17 reader passes the DEFAULT `mute: false`
    /// (`MessageBuffer.cs:1281`), so the branch fires there. c3111 note: the
    /// old front 0 / back −1 setup is the front-absent state that throws at
    /// `:1100` in C# (frame 0 has num28 0 and is excluded from the mask-18
    /// options); this witness now uses front 2 / back 3 (both in the options
    /// list, `:1057-1067`) so the back scan (`:1090-1105`) and front shift
    /// (`:1106-1123`) complete legally: front 2 → 1, back 3 → −1, flag4
    /// fires — the tile survives.
    #[test]
    fn w4_g48_the_pound_fail_tail_never_removes_the_track() {
        let mut w = world();
        put_track(&mut w, 10, 20, 2, 3);
        put_track(&mut w, 9, 20, 1, -1);
        put_track(&mut w, 11, 20, 1, -1);
        assert!(frame_track(&mut w, 10, 20, true, false), "the pound cycles");
        let t = w.tile(10, 20).copied().expect("the track survived the fail tail");
        assert_eq!(t.kind, 314, "KillTile(fail:true) never removes");
        assert!(t.flags & FLAG_ACTIVE != 0, "still active");
        assert_eq!(t.frame_x, 1, "front cycled to the level straight");
        assert_eq!(t.frame_y, -1, "back cleared (flag2 one-sided branch)");
    }

    /// `GetNearbyTilesSetLookupIndex` (`:1185-1213`): the six-neighbour mask.
    #[test]
    fn w4_f11_the_lookup_index_masks_the_six_track_neighbours() {
        let mut w = world();
        put_track(&mut w, 10, 20, 1, -1);
        assert_eq!(nearby_tiles_set_lookup_index(&w, 10, 20), 0);
        put_track(&mut w, 9, 20, 1, -1); // (i−1, j) → bit 2
        put_track(&mut w, 11, 20, 1, -1); // (i+1, j) → bit 16
        assert_eq!(nearby_tiles_set_lookup_index(&w, 10, 20), 2 + 16);
    }

    /// c3111 — the front-absent `num4 == -1` state at `Minecart.cs:1100`:
    /// the C# indexes `array[num4]` UNGUARDED inside the back-advance loop
    /// and throws `IndexOutOfRangeException`; the port now asserts (e20's
    /// `c0773` shape) instead of the old `.max(0)` clamp that silently read
    /// `array[0]`. Reachable with front 20 (type 1, both sides −1 → num28 0,
    /// so it is excluded from the mask-63 options) and all six neighbours
    /// track (mask 63: num9 = 1 (frame 21), num10 = 2 (frames 22/23) →
    /// passes the `:1084` gate with `flag2 = false`).
    #[test]
    #[should_panic(
        expected = "FrameTrack: front frame absent from the switch options (C# IndexOutOfRange)"
    )]
    fn c3111_pound_with_front_absent_from_the_options_panics_like_csharp() {
        let mut w = world();
        put_track(&mut w, 10, 20, 20, -1);
        for (x, y) in [
            (9, 19),
            (9, 20),
            (9, 21),
            (11, 19),
            (11, 20),
            (11, 21),
        ] {
            put_track(&mut w, x, y, 1, -1);
        }
        let _ = frame_track(&mut w, 10, 20, true, true);
    }

    /// c3112 — the `(pound & flag4) && !mute` fail tail (`Minecart.cs:1178-1181`)
    /// runs `WorldGen.KillTile(i, j, fail: true)` (`WorldGen.cs:64145`), whose
    /// fail arm ends in `SquareTileFrame(i, j)` (`:64364` → `:81694-81705`).
    /// The tr-core half now runs that 3×3 wake: an inactive neighbour carrying
    /// the `TileFrame` cleanup flags (half-brick / paint / slope,
    /// `WorldGen.cs:81338-81351`) is cleared when the fail tail fires (mute
    /// false) and left untouched when mute suppresses it (wire/hammer callers,
    /// `Minecart.cs:1332`). The wake's 314 refit
    /// (`TileFrameImportant` case 314, `WorldGen.cs:86801-86805`) remains the
    /// app's `refit_tracks_around` seam (tr-core's `square_tile_frame` has no
    /// 314 arm).
    #[test]
    fn c3112_the_fail_tail_runs_the_square_tile_frame_wake() {
        for (mute, cleared) in [(false, true), (true, false)] {
            let mut w = world();
            // front 2 / back 3 are both in the mask-18 option list (a legal
            // C# state; frame 0 would throw at `:1100`, c3111): front 2 → 1,
            // back 3 → −1, so flag4 is true and the fail tail is reached.
            put_track(&mut w, 10, 20, 2, 3);
            put_track(&mut w, 9, 20, 1, -1);
            put_track(&mut w, 11, 20, 1, -1);
            let idx = w.index(10, 21);
            w.tiles[idx].flags |= FLAG_HALF_BRICK;
            w.tiles[idx].set_paint(7);
            w.tiles[idx].set_slope(1);
            assert!(frame_track(&mut w, 10, 20, true, mute));
            let n = w.tiles[idx];
            if cleared {
                assert!(!n.half_brick(), "SquareTileFrame cleaned the half-brick");
                assert_eq!(n.paint(), 0, "SquareTileFrame cleared the paint");
                assert_eq!(n.slope(), 0, "SquareTileFrame cleared the slope");
            } else {
                assert!(n.half_brick(), "mute suppresses the fail tail");
                assert_eq!(n.paint(), 7, "mute keeps the paint");
                assert_eq!(n.slope(), 1, "mute keeps the slope");
            }
        }
    }
}
