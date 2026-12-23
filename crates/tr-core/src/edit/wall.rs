//! The background-wall edit family (S1-K-4 round 2): `WorldGen.KillWall` /
//! `WorldGen.PlaceWall` and the wall re-frame hook. Moved verbatim from
//! `edit.rs`; behaviour frozen (same revision bump, same `reframe_area` call).

use super::{touch, SoundCue, WALL_UNBREAKABLE};
use super::kill::{CellKillEvent, TileKill};
use crate::framing;
use crate::world::World;

/// `WorldGen.KillWall_PlaySounds` (`WorldGen.cs:61020-61038`, S1-E-21
/// world-sounds wave): the four-arm wall-break cue table. The C# plays it
/// from `KillWall` (`:60982`) BEFORE the dust and the drop — and on the
/// `fail` path too (`KillWall_CheckFailure` `:61007-61018`: the dungeon
/// walls before Skeletron, wall 87 before Golem); the port's `break_wall`
/// has no fail path, so the cue rides the successful break only (ANALYSIS,
/// S1-E-21i). The SECOND call site — `ReplaceWall` (`:63159`, the
/// unsafe→safe conversion, S1-P-i33) — drains the same table through
/// `place_wall_route`'s replacement arm (`world_sim/editing.rs`, the old
/// wall's cue before its drop on `UpdatePlayers`); W4-g24 FINAL re-sweep
/// confirmed both call sites covered. W4-c15's [`kill_wall`] reports both
/// arms so the app plays the cue on the sub-100 hammer tick
/// (`Player.PickWall` `Player.cs:46434`) as well.
///
/// The arms: the glass/stone family → the legacy id 13 (Shatter, no pitch
/// draw, `LegacySoundPlayer.cs:783-792`); the grass/jungle family → id 6
/// (Grass, one `Next(-30, 31) * 0.01`, `:706-716`); wall 357 →
/// `SoundID.NPCHit25` (`SoundID.cs:210`, the id-3 style-25 half-volume
/// hit); everything else → id 0 (the Dig variation + pitch, `:440-452`).
pub fn kill_wall_sound(wall: u16) -> SoundCue {
    // `:61022-61025` — the Shatter arm.
    if wall == 241
        || (88..=93).contains(&wall)
        || matches!(
            wall,
            21 | 186 | 136 | 137 | 168 | 169 | 172 | 226 | 227 | 242 | 243 | 347 | 365
        )
    {
        return (13, 1);
    }
    // `:61026-61028` — the Grass arm.
    if (63..=70).contains(&wall) || matches!(wall, 264 | 268 | 265) {
        return (6, 1);
    }
    // `:61030-61032` — the NPCHit25 arm.
    if wall == 357 {
        return (3, 25);
    }
    // `:61034-61037` — the default Dig arm.
    (0, 1)
}

/// `WorldGen.KillWall_GetItemDrops` (`WorldGen.cs:61049-61940`): the item a
/// broken wall drops — the wall's own placing item for the safe walls, the
/// safe-conversion item for the dungeon/glass/brick unsafe walls, `0` for the
/// natural unsafe walls (dirt 2, mud 15, cave 54-59, …). The port's
/// `break_wall`/`replace_wall` callers use this instead of a reverse
/// `createWall` lookup, which misses the unsafe→safe drop conversions.
pub fn kill_wall_drop(wall: u16) -> u16 {
    // The leading switch (`:61051-61191`).
    match wall {
        237 => return 4233,
        238 => return 4234,
        239 => return 4235,
        240 => return 4236,
        246 => return 4486,
        247 => return 4487,
        248 => return 4488,
        249 => return 4489,
        250 => return 4490,
        251 => return 4491,
        252 => return 4492,
        253 => return 4493,
        254 => return 4494,
        255 => return 4495,
        314 => return 4647,
        256 => return 4496,
        257 => return 4497,
        258 => return 4498,
        259 => return 4499,
        260 => return 4500,
        261 => return 4501,
        262 => return 4502,
        263 => return 4503,
        264 => return 4504,
        265 => return 4505,
        266 => return 4506,
        267 => return 4507,
        268 => return 4508,
        269 => return 4509,
        270 => return 4510,
        271 => return 4511,
        274 => return 4512,
        275 => return 3273,
        276 => return 4513,
        277 => return 4514,
        278 => return 4515,
        279 => return 4516,
        280 => return 4517,
        281 => return 4518,
        282 => return 4519,
        283 => return 4520,
        284 => return 4521,
        285 => return 4522,
        286 => return 4523,
        287 => return 4524,
        288 => return 4525,
        289 => return 4526,
        290 => return 4527,
        291 => return 4528,
        292 => return 4529,
        293 => return 4530,
        294 => return 4531,
        295 => return 4532,
        296 => return 4533,
        297 => return 4534,
        298 => return 4535,
        299 => return 4536,
        300 => return 4537,
        301 => return 4538,
        302 => return 4539,
        303 => return 4540,
        304 => return 3340,
        305 => return 3341,
        306 => return 3342,
        307 => return 3343,
        308 => return 3344,
        309 => return 3345,
        310 => return 3346,
        311 => return 3348,
        _ => {}
    }
    // The default arm's sequential `if` writes (`:61192-61937`); later matches
    // overwrite earlier ones exactly as the C# does (the sets are disjoint, so
    // a plain match is equivalent — the two `else if` chains at `:61697-61720`
    // only gate within their own chain).
    let mut result = 0u16;
    match wall {
        168 => result = 2696,
        169 => result = 2698,
        226 => result = 3752,
        227 => result = 3753,
        228 => result = 3760,
        229 => result = 3761,
        230 => result = 3762,
        142 => result = 2263,
        143 => result = 2264,
        144 => result = 2271,
        149 => result = 2505,
        150 => result = 2507,
        151 => result = 2506,
        152 => result = 2508,
        316 => result = 5216,
        317 => result = 5217,
        245 => result = 4424,
        315 => result = 4667,
        1 => result = 26,
        4 => result = 93,
        5 => result = 130,
        6 => result = 132,
        7 => result = 135,
        8 => result = 138,
        9 => result = 140,
        10 => result = 142,
        11 => result = 144,
        12 => result = 146,
        14 => result = 330,
        224 => result = 3472,
        323 => result = 5409,
        324 => result = 5410,
        325 => result = 5411,
        326 => result = 5412,
        327 => result = 5413,
        328 => result = 5414,
        329 => result = 5415,
        330 => result = 5416,
        331 => result = 5418,
        332 => result = 5420,
        333 => result = 5422,
        334 => result = 5424,
        335 => result = 5426,
        336 => result = 5428,
        337 => result = 5434,
        338 => result = 5436,
        339 => result = 5430,
        340 => result = 5432,
        341 => result = 5445,
        342 => result = 5446,
        343 => result = 5447,
        344 => result = 5448,
        345 => result = 5449,
        346 => result = 5450,
        177 => result = 3067,
        167 => result = 2691,
        60 => result = 3584,
        231 => result = 3952,
        232 => result = 3954,
        225 => result = 3751,
        233 => result = 3956,
        234 => result = 4052,
        235 => result = 4053,
        236 => result = 4140,
        312 => result = 4565,
        313 => result = 4548,
        319 => result = 5307,
        318 => result = 5291,
        179 => result = 3083,
        183 => result = 3082,
        321 => result = 5397,
        322 => result = 5399,
        181 => result = 3089,
        184 => result = 3088,
        186 => result = 3238,
        320 => result = 5396,
        136 => result = 2169,
        137 => result = 2170,
        172 => result = 2788,
        242 => result = 4279,
        243 => result = 4280,
        347 => result = 5494,
        348 => result = 5623,
        351 => result = 5711,
        352 => result = 5734,
        353 => result = 5919,
        354 => result = 5921,
        355 => result = 5923,
        356 => result = 5925,
        357 => result = 5927,
        358 => result = 5931,
        145 => result = 2333,
        16 => result = 30,
        17 => result = 135,
        18 => result = 138,
        19 => result = 140,
        20 => result = 330,
        21 => result = 392,
        86 | 108 => result = 1126,
        173 => result = 2789,
        174 => result = 2790,
        175 => result = 2791,
        176 => result = 2861,
        182 => result = 3101,
        133 => result = 2158,
        134 => result = 2159,
        135 => result = 2160,
        113 => result = 1726,
        114 => result = 1728,
        115 => result = 1730,
        146 => result = 2432,
        147 => result = 2433,
        148 => result = 2434,
        22 => result = 417,
        23 => result = 418,
        24 => result = 419,
        25 => result = 420,
        26 => result = 421,
        29 => result = 587,
        30 => result = 592,
        31 => result = 595,
        32 => result = 605,
        33 => result = 606,
        34 => result = 608,
        35 => result = 610,
        36 => result = 615,
        37 => result = 616,
        38 => result = 617,
        39 => result = 618,
        41 => result = 622,
        42 => result = 623,
        43 => result = 624,
        44 => result = 663,
        45 => result = 720,
        46 => result = 721,
        47 => result = 722,
        66 => result = 745,
        67 => result = 746,
        68 => result = 747,
        84 => result = 884,
        72 => result = 750,
        73 => result = 752,
        74 => result = 764,
        85 => result = 927,
        75 => result = 768,
        76 => result = 769,
        77 => result = 770,
        82 => result = 825,
        27 => result = 479,
        106 => result = 1447,
        107 => result = 1448,
        109 => result = 1590,
        110 => result = 1592,
        111 => result = 1594,
        78 => result = 1723,
        87 | 112 => result = 1102,
        94 | 100 => result = 1378,
        95 | 101 => result = 1379,
        96 | 102 => result = 1380,
        97 | 103 => result = 1381,
        98 | 104 => result = 1382,
        99 | 105 => result = 1383,
        241 => result = 4260,
        _ => {}
    }
    // The range writes that follow the singles (`:61721-61728`,
    // `:61929-61936`) and the trailing switch (`:61606-61632`).
    if (153..=166).contains(&wall) {
        result = match wall {
            154 => 2679,
            158 => 2680,
            166 => 2689,
            163 => 2690,
            165 => 2687,
            162 => 2688,
            156 => 2683,
            160 => 2684,
            164 => 2685,
            161 => 2686,
            155 => 2681,
            159 => 2682,
            153 => 2677,
            157 => 2678,
            _ => result,
        };
    }
    match wall {
        359 => result = 5954,
        360 => result = 5997,
        361 => result = 6020,
        362 => result = 6043,
        363 => result = 6066,
        364 => result = 6089,
        365 => result = 6110,
        366 => result = 6133,
        _ => {}
    }
    if (116..=125).contains(&wall) {
        result = 1948 + wall - 116;
    }
    if (126..=132).contains(&wall) {
        result = 2008 + wall - 126;
    }
    if (88..=93).contains(&wall) {
        result = 1267 + wall - 88;
    }
    if (138..=141).contains(&wall) {
        result = 2210 + wall - 138;
    }
    result
}

/// `WallID.Count` (`WallID.cs`, `Count = 367`) — the upper bound
/// `WorldGen.ReplaceWall` refuses (`WorldGen.cs:63141`).
pub const WALL_COUNT: u16 = 367;

/// `Main.wallDungeon` (`Main.cs:10884-10892` sets the nine members true): the
/// dungeon walls whose removal `KillWall_CheckFailure` refuses before Skeletron
/// (`WorldGen.cs:61009`). The same nine the caster/bat teleport gates use.
fn is_dungeon_wall(wall: u16) -> bool {
    matches!(wall, 7 | 8 | 9 | 94..=99)
}

/// `WorldGen.KillWall_CheckFailure` (`WorldGen.cs:61007-61018`): the dungeon
/// walls before Skeletron (`NPC.downedBoss3`) and the temple wall 87 before
/// Golem (`NPC.downedGolemBoss`) refuse the break. The refusal still plays
/// the sound table (`KillWall` `:60982` precedes the fail return `:60992`) —
/// W4-c15's [`kill_wall`] surfaces that; the 3-dust burst stays the
/// recorded dust-layer skip.
fn kill_wall_check_failure(world: &World, wall: u16) -> bool {
    if is_dungeon_wall(wall) && !world.downed_skeletron {
        return true;
    }
    if wall == 87 && !world.downed_golem {
        return true;
    }
    false
}

/// `Tile.ClearWallPaintAndCoating` (`Tile.cs:911-916`): the wall paint and both
/// coating bits come off. `KillWall` (`WorldGen.cs:60999`) and `ReplaceWall`
/// (`:63162`) run it so a removed/replaced wall never leaks its paint onto the
/// next wall placed in the cell.
fn clear_wall_paint_and_coating(world: &mut World, x: i32, y: i32) {
    world.set_wall_paint(x, y, 0);
    world.set_invisible_wall(x, y, false);
    world.set_fullbright_wall(x, y, false);
}

/// `Main.wallHouse` — the FULL table (`Main.cs:10027-10863`, `:10653-10656`,
/// incl. the `for (num4 = 153; num4 < 167; num4++)` loop): the
/// 279 "safe" walls a house may be enclosed by, and the walls the hammer /
/// replacement / friendly-wall gates treat as player-made. This is the ONE
/// landed copy of the table — the housing room check reads it too
/// (`housing::is_house_wall` delegates here, g44e dedupe: the C#
/// `CheckRoom:6204`/`:6212` and `SpawnTownNPC:5411` read the same
/// `Main.wallHouse`). Unsafe worldgen walls (dirt 2, stone-unsafe
/// variants, dungeon 7/8/9/94-99, biome walls, …) are deliberately absent.
pub fn wall_house(wall: u16) -> bool {
    matches!(
        wall,
        1 | 4..=6
            | 10..=12
            | 16..=27
            | 29..=39
            | 41..=47
            | 60
            | 66..=68
            | 72..=78
            | 82
            | 84..=85
            | 88..=93
            | 100..=169
            | 172..=177
            | 179
            | 181..=184
            | 186
            | 224..=243
            | 245..=348
            | 351..=366
    )
}

/// `Player.CanPlayerSmashWall` (`Player.cs:46394-46417`): the hammer may break
/// the wall unless it is the unbreakable 350; a non-house (unsafe) wall is only
/// smashable while some cell of its 3×3 neighbourhood is open (`wall == 0`) or
/// itself a house wall — a fully enclosed unsafe wall refuses the hammer.
pub fn can_player_smash_wall(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.wall == WALL_UNBREAKABLE {
        return false;
    }
    if wall_house(t.wall) {
        return true;
    }
    for i in (x - 1)..=(x + 1) {
        for j in (y - 1)..=(y + 1) {
            if world
                .tile(i, j)
                .is_some_and(|n| n.wall == 0 || wall_house(n.wall))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.NearFriendlyWall` (`WorldGen.cs:52797-52830`): true at the world
/// edge, or when the cell or any of its four neighbours is open or a house
/// wall — the gate `PlaceThing_TryReplacingWalls` reads before replacing an
/// unsafe wall with a safe one.
pub fn near_friendly_wall(world: &World, x: i32, y: i32) -> bool {
    if x < 2 || x >= world.width - 2 || y < 2 || y >= world.height - 2 {
        return true;
    }
    let open_or_house = |wx: i32, wy: i32| {
        world
            .tile(wx, wy)
            .is_some_and(|t| t.wall == 0 || wall_house(t.wall))
    };
    open_or_house(x, y)
        || open_or_house(x - 1, y)
        || open_or_house(x + 1, y)
        || open_or_house(x, y - 1)
        || open_or_house(x, y + 1)
}

/// The outcome of a `WorldGen.KillWall` attempt (`WorldGen.cs:60965-61005`,
/// W4-c15): the sound table (`KillWall_PlaySounds`) plays on BOTH the success
/// and the fail paths — `:60982` precedes the fail return `:60992-60996`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallBreak {
    /// `:60997-61005` — the wall came off: drop the item, then the re-frame.
    Broken(u16),
    /// `:60984-60996` — the sub-100 hammer tick or a progression refusal:
    /// the cue plays, the wall STAYS (the 3-dust burst is the dust skip).
    Failed(u16),
}

/// `WorldGen.KillWall(i, j, fail)` (`WorldGen.cs:60965-61005`, W4-c15): the
/// full entry, fail path included. The bounds guard (`:60967-60970`) and the
/// `wall <= 0` refusal (`:60977-60980`) answer `None` — no cue. The C#
/// function has NO 350 guard: the unbreakable 350 is refused by the CALLER,
/// `Player.CanPlayerSmashWall` (`Player.cs:46396-46399`) and
/// `Projectile.CanExplodeTile` (`Projectile.cs:80397`), so a direct
/// `KillWall` on 350 breaks it (A18-w1-4; the port matches that). A
/// progression refusal (`KillWall_CheckFailure` `:60981`) OR the caller's
/// `fail` flag keeps the wall and reports [`WallBreak::Failed`] — the app
/// plays the cue on both arms (`Player.PickWall` `Player.cs:46426`/`:46434`
/// calls this on every hammer tick, success or sub-100).
///
/// W5 F1 — the `FramesOnKillWall` tail (`:61001-61004`) draws the ONE
/// `Main.rand` stream the `SquareWallFrame` rolls already used, so this
/// wrapper snapshots `world.frame_rng` (the port's `genRand` stand-in)
/// AFTER the re-frame and writes it back: the live stream advances by the
/// tail's draws instead of a seed-fresh `legacy_gen_rng` replaying it.
pub fn kill_wall(world: &mut World, x: i32, y: i32, fail: bool) -> Option<WallBreak> {
    kill_wall_apply(world, x, y, fail, |world| {
        let mut rng = world.frame_rng.clone();
        let record = super::kill::tile_frame_single_record(world, x, y, &mut rng);
        world.frame_rng = rng;
        record
    })
    .map(|(outcome, _)| outcome)
}

/// [`kill_wall`] with the post-break drop record (ED-06/ED-07): the torches
/// `CheckTorch` removes while re-framing (`WorldGen.cs:86492` calls it; the
/// definition is `:87689`) and, when the cell's tile is in
/// `TileID.Sets.FramesOnKillWall`, the `TileFrame` re-check
/// `WorldGen.cs:61001-61004` runs (signs/item frames die and drop). The app
/// feeds the record through `break_drop_events`.
///
/// `rng` is the caller's live `genRand` stream (the W4-g83 threading): the
/// app passes its `UpdatePlayers` stream (`world_sim::editing::break_wall`).
/// The [`kill_wall`] wrapper above continues `world.frame_rng` instead.
pub fn kill_wall_with_drops(
    world: &mut World,
    x: i32,
    y: i32,
    fail: bool,
    rng: &mut crate::unified_random::UnifiedRandom,
) -> Option<(WallBreak, TileKill)> {
    kill_wall_apply(world, x, y, fail, |world| {
        super::kill::tile_frame_single_record(world, x, y, rng)
    })
}

/// `WorldGen.KillWall`'s failure head (`WorldGen.cs:60965-60981`) WITHOUT
/// the fail-arm `SquareWallFrame(i, j)` (`:60994`): returns the kept wall id
/// when the tick fails (the caller's `fail` flag or `KillWall_CheckFailure`),
/// `None` when the cell has no wall or the attempt would succeed.
///
/// The C# fail order is the sound (`:60982`), then the three
/// `KillWall_MakeWallDust` calls (`:60983-60991`), then `SquareWallFrame`
/// (`:60994`). `KillWall_MakeWallDust`'s type ladder draws `WorldGen.genRand`
/// (`:62050-62052` etc.) and `WorldGen.genRand == Main.rand` (`:4349`) — the
/// same stream as `WallFrame`'s reset roll. The port splits them onto
/// `world.frame_rng`, so a caller that runs the dust burst must call
/// `kill_wall_fail_deferred` first, draw the three dust bodies, and only
/// THEN call [`reframe_failed_wall`]; the one-shot [`kill_wall`] keeps the
/// reframe-before-dust order for callers without a dust burst. c3013.
pub fn kill_wall_fail_deferred(world: &mut World, x: i32, y: i32, fail: bool) -> Option<u16> {
    let t = *world.tile(x, y)?;
    if t.wall == 0 {
        return None;
    }
    // `:60981` — the incoming fail flag ORs with the progression refusal.
    if fail || kill_wall_check_failure(world, t.wall) {
        Some(t.wall)
    } else {
        None
    }
}

/// The deferred fail-arm `SquareWallFrame(i, j)` (`WorldGen.cs:60994`,
/// default `resetFrame: true`): the 3×3 wall re-frame with the centre reset
/// roll. Runs AFTER the three fail-dust bodies — see
/// [`kill_wall_fail_deferred`].
pub fn reframe_failed_wall(world: &mut World, x: i32, y: i32) {
    framing::reframe_walls_area(world, x, y, 1, true);
}

/// Shared body of [`kill_wall`] and [`kill_wall_with_drops`]: the guards, the
/// fail arm's `SquareWallFrame`, the success clear + re-frame, then the
/// `FramesOnKillWall` tail. `tail` receives the world so each entry picks the
/// stream the C# draws the tail from (one `Main.rand` per context).
fn kill_wall_apply(
    world: &mut World,
    x: i32,
    y: i32,
    fail: bool,
    mut tail: impl FnMut(&mut World) -> TileKill,
) -> Option<(WallBreak, TileKill)> {
    let t = *world.tile(x, y)?;
    // `:60977-60980` — the C# `KillWall`'s ONLY wall guard. Wall 350 is not
    // special here: the unbreakable gate lives in the callers
    // (`Player.CanPlayerSmashWall`, `Player.cs:46396-46399`; `ReplaceWall`
    // keeps its own 350 refusal, `WorldGen.cs:63146`), so a direct
    // `KillWall` on 350 breaks it like any other wall (A18-w1-4).
    if t.wall == 0 {
        return None;
    }
    // `:60981` - the incoming fail flag ORs with the progression refusal.
    if fail || kill_wall_check_failure(world, t.wall) {
        // B3-14 - `WorldGen.cs:60994-60995`: the failed tick still runs
        // `SquareWallFrame(i, j)` before returning; the wall keeps its id
        // but its 3x3 neighbourhood re-frames.
        reframe_failed_wall(world, x, y);
        return Some((WallBreak::Failed(t.wall), TileKill::default()));
    }
    let wall = t.wall;
    let i = world.index(x, y);
    world.tiles[i].wall = 0;
    world.tiles[i].set_wall_frame(0, 0);
    clear_wall_paint_and_coating(world, x, y);
    let mut record = TileKill::default();
    // `WorldGen.SquareWallFrame(i, j)` then `TileFrame(i, j)` for the cell.
    // `after_wall_edit` also runs `CheckTorch` on the edited cell; a torch
    // whose support was the wall is removed there — record it so its item
    // spawns.
    for tk in after_wall_edit(world, x, y) {
        record.cell_kills.push(CellKillEvent {
            x: tk.x,
            y: tk.y,
            kind: tk.kind,
            frame_x: tk.frame_x,
            frame_y: tk.frame_y,
        });
    }
    // `:61001-61004` — `if (tile.type >= 0 && tile.type < TileID.Count &&
    // TileID.Sets.FramesOnKillWall[tile.type]) TileFrame(i, j);`. No
    // `active()` test (W5 F2): the kind survives `active(false)` and
    // `TileFrame` takes its own inactive branch; `TileSet::has` already
    // bounds-checks `type < TileID.Count`. `TileFrame(i, j)` is the ONE cell
    // with `resetFrame: false` (no 3x3 ring, no reset roll); the tail's
    // `tile_frame_single_record` carries the same five-tile edge guard.
    if let Some(cur) = world.tile(x, y).copied() {
        if crate::tiledata::SET_FRAMES_ON_KILL_WALL.has(cur.kind) {
            let r = tail(world);
            super::kill::merge_cascade_record(&mut record, r);
        }
    }
    Some((WallBreak::Broken(wall), record))
}

/// Removes the background wall at `(x, y)`. Returns the wall id.
///
/// `WorldGen.KillWall` (`WorldGen.cs:60965-61005`): there is no 350 guard in
/// the C# (`:60977-60980` is `wall <= 0` only); the unbreakable gate is the
/// caller's `Player.CanPlayerSmashWall` (`Player.cs:46396-46399`), so this
/// wrapper matches vanilla and breaks a 350 wall (A18-w1-4). The
/// `KillWall_CheckFailure` progression walls still refuse (`:61009-61015`);
/// on success it clears the wall paint/coating (`:60999`) before the re-frame.
/// The sound (`KillWall_PlaySounds`), dust and item drop are app-side. The
/// success-only wrapper of [`kill_wall`] — callers that need the fail-path cue
/// (the hammer tick, `Player.PickWall` `Player.cs:46419-46439`) use that entry
/// directly.
pub fn break_wall(world: &mut World, x: i32, y: i32) -> Option<u16> {
    match kill_wall(world, x, y, false) {
        Some(WallBreak::Broken(wall)) => Some(wall),
        _ => None,
    }
}

/// Places a background wall into a cell that has none. The caller checks reach and
/// support; a wall may sit behind an active tile.
///
/// `WorldGen.PlaceWall` (`WorldGen.cs:75957-75976`): the boundary guard
/// (`i <= 1 || j <= 1 || i >= maxTilesX - 2 || j >= maxTilesY - 2`, `:75959`)
/// refuses the outer two-cell ring, then the write lands only on an empty wall.
/// There is no `type == 0` refusal in the C# (`:75967-75975` writes whatever
/// `type` it is given, reframes and plays the place sound), so the port writes
/// any id too (A18-w1-2). The sound (`:75973`) is app-side.
pub fn place_wall(world: &mut World, x: i32, y: i32, wall: u16) -> bool {
    if x <= 1 || y <= 1 || x >= world.width - 2 || y >= world.height - 2 {
        return false;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    if t.wall != 0 {
        return false;
    }
    let i = world.index(x, y);
    world.tiles[i].wall = wall;
    world.tiles[i].set_wall_frame(0, 0);
    after_wall_edit(world, x, y);
    true
}

/// `WorldGen.ReplaceWall` (`WorldGen.cs:63139-63165`): swaps an existing wall
/// for `target` (the unsafe→safe conversion the placement route uses). Refuses
/// `target >= WallID.Count`, an empty cell, `target == 0`, the unbreakable 350
/// and the `KillWall_CheckFailure` progression walls; on success clears the
/// old paint/coating (`:63162`) and re-frames. Returns the OLD wall id so the
/// caller can play its break sound and drop its item
/// (`KillWall_PlaySounds`/`KillWall_DropItems`, `:63159-63160`); the 10-dust
/// burst is app-side. `None` = refused.
///
/// AUDIT 3 c3015 — the C# order is TEN `KillWall_MakeWallDust` calls
/// (`:63154-63158`), then sounds/drops (`:63159-63160`), then the wall write
/// (`:63161`), `ClearWallPaintAndCoating` (`:63162`) and `SquareWallFrame`
/// (`:63163`). `KillWall_MakeWallDust`'s ladder draws `WorldGen.genRand`
/// (`:62050-62052` for wall 3/246 etc.) and `genRand == Main.rand` (`:4349`)
/// — the same stream as `WallFrame`'s reset roll (`framing.rs`, the port's
/// `world.frame_rng`). The one-shot wrapper below keeps the commit in-line;
/// a caller that runs the ten-body dust burst must use
/// [`replace_wall_deferred`] (validate only, no mutation) → 10 dust bodies →
/// [`commit_replaced_wall`] (write + clear + `SquareWallFrame`).
pub fn replace_wall(world: &mut World, x: i32, y: i32, target: u16) -> Option<u16> {
    let old = replace_wall_deferred(world, x, y, target)?;
    commit_replaced_wall(world, x, y, target);
    Some(old)
}

/// The `WorldGen.ReplaceWall` validation head (`WorldGen.cs:63141-63153`)
/// WITHOUT the wall write (`:63161`), `ClearWallPaintAndCoating` (`:63162`) or
/// the `SquareWallFrame(x, y)` variant roll (`:63163`): the guards only,
/// returning the OLD wall id and leaving the cell (old wall + paint/coating)
/// untouched through the ten `KillWall_MakeWallDust` bodies, which read the
/// old wall. Draws nothing from `world.frame_rng`. See [`replace_wall`] /
/// [`commit_replaced_wall`] for the c3015 order.
pub fn replace_wall_deferred(world: &mut World, x: i32, y: i32, target: u16) -> Option<u16> {
    if target >= WALL_COUNT {
        return None;
    }
    let t = *world.tile(x, y)?;
    if t.wall == 0 || target == 0 || t.wall == WALL_UNBREAKABLE {
        return None;
    }
    if kill_wall_check_failure(world, t.wall) {
        return None;
    }
    Some(t.wall)
}

/// The deferred `WorldGen.ReplaceWall` write (`WorldGen.cs:63161`), the
/// `ClearWallPaintAndCoating` (`:63162`) and the `SquareWallFrame(x, y)`
/// (`:63163`) 3×3 tail with the centre reset roll. Runs AFTER the ten
/// `KillWall_MakeWallDust` bodies — see [`replace_wall_deferred`].
pub fn commit_replaced_wall(world: &mut World, x: i32, y: i32, target: u16) {
    if world.tile(x, y).is_none() {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].wall = target;
    clear_wall_paint_and_coating(world, x, y);
    reframe_replaced_wall(world, x, y);
}

/// The deferred `WorldGen.ReplaceWall` tail (`WorldGen.cs:63163`): the 3×3
/// `SquareWallFrame(x, y)` with the centre reset roll. Runs AFTER the ten
/// `KillWall_MakeWallDust` bodies — see [`replace_wall_deferred`].
pub fn reframe_replaced_wall(world: &mut World, x: i32, y: i32) {
    let _ = after_wall_edit(world, x, y);
}

fn after_wall_edit(world: &mut World, x: i32, y: i32) -> Vec<crate::torch::TorchKill> {
    touch(world, x, y);
    // `WorldGen.SquareWallFrame(i, j)` (`:81707-81718`) is the WALL walk only,
    // and it is the whole re-frame of `KillWall`/`PlaceWall`/`ReplaceWall`
    // (`:61000`, `:75970`, `:63163`); the tile half belongs to the separate
    // `SquareTileFrame`/`TileFrame`, which those sites reach at most for the
    // one `FramesOnKillWall` cell. wall_652: the combined `reframe_area`
    // re-framed tiles over the 5x5 and re-rolled the centre tile's variant
    // from `frame_rng` — a draw the C# wall edit never takes.
    // A18-w2-3: `SquareWallFrame` is exactly nine `Framing.WallFrame` calls
    // (`:81707-81718`) = a 3x3 ring, so the wall half stays radius 1; the old
    // radius 2 reached the distance-2 cells, whose `wall == 0` head clears
    // their wall paint/coating.
    framing::reframe_walls_area(world, x, y, 1, true);
    // The tile half also ran `CheckTorch`; the only torch a wall edit can
    // unsupport is the one in the edited cell (it hung on the removed wall).
    // C# removes it through `TileFrame` -> `CheckTorch` (`:61001-61003`, torch
    // 4 is in `TileID.Sets.FramesOnKillWall`); keep that one-cell check
    // so its item still spawns (ED-06). `wall == 0` scopes it to the break.
    // `TileFrame`'s five-tile edge guard (`:82839-82842`) returns before the
    // `CheckTorch` dispatch, so the outer ring is never torch-checked (c27879).
    let tile_edge = x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5;
    let lost_support = !tile_edge
        && world
            .tile(x, y)
            .is_some_and(|t| t.wall == 0 && t.active() && crate::tiledata::SET_TORCHES.has(t.kind));
    if lost_support {
        if let Some(kill) = crate::torch::check_torch(world, x, y) {
            return vec![kill];
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::tests::ground_world;

    #[test]
    fn walls_place_and_break_and_reframe_neighbours() {
        let mut w = ground_world();
        assert!(place_wall(&mut w, 10, 15, 2));
        assert_eq!(w.tile(10, 15).unwrap().wall, 2);
        assert!(!place_wall(&mut w, 10, 15, 1), "already walled");
        assert!(place_wall(&mut w, 11, 15, 2));
        // The shared edge reframes to a connecting cell.
        assert_ne!(w.tile(10, 15).unwrap().wall_col(), 0);
        assert_eq!(break_wall(&mut w, 10, 15), Some(2));
        assert_eq!(w.tile(10, 15).unwrap().wall, 0);
        assert_eq!(break_wall(&mut w, 10, 15), None);
    }

    /// A18-w2-3 / W4-c15 — `WorldGen.SquareWallFrame` (`WorldGen.cs:81707-81718`)
    /// is exactly nine `Framing.WallFrame` calls, i.e. the 3x3 ring. The wall
    /// re-frame must stop there: `Framing.WallFrame`'s head clears the wall
    /// paint/coating of a `wall == 0` cell (`Framing.cs:328-342`), so a 5x5
    /// walk would wipe the paint of painted empty cells two tiles away.
    #[test]
    fn w4_c15_wall_edit_reframes_the_3x3_only() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        w.tiles[i].wall = 4;
        // A painted EMPTY cell two tiles away: outside the nine-call square,
        // so the head never runs on it and its paint survives.
        w.set_wall_paint(12, 10, 9);
        assert_eq!(break_wall(&mut w, 10, 10), Some(4));
        assert_eq!(
            w.wall_paint(12, 10),
            9,
            "the distance-2 ring is not reframed"
        );
        // The distance-1 ring IS reframed: the same head gate clears the paint
        // of the empty-wall neighbour (`:81710`/`:81714`).
        w.tiles[i].wall = 4;
        w.set_wall_paint(11, 10, 9);
        assert_eq!(break_wall(&mut w, 10, 10), Some(4));
        assert_eq!(w.wall_paint(11, 10), 0, "the 3x3 ring is reframed");
    }

    /// S1-E-21i — the `KillWall_PlaySounds` table
    /// (`WorldGen.cs:61020-61038`): every arm's membership, verbatim.
    #[test]
    fn s1_e_21i_kill_wall_sound_table_arms() {
        // Arm 1 (`:61022-61025`): Shatter (13) — 241, 88..93, and the 13 singles.
        for wall in [
            241, 88, 89, 90, 91, 92, 93, 21, 186, 136, 137, 168, 169, 172, 226, 227, 242,
            243, 347, 365,
        ] {
            assert_eq!(kill_wall_sound(wall), (13, 1), "wall {wall} shatters");
        }
        // Arm 2 (`:61026-61028`): Grass (6) — 63..70 plus 264/268/265.
        for wall in [63, 64, 65, 66, 67, 68, 69, 70, 264, 268, 265] {
            assert_eq!(kill_wall_sound(wall), (6, 1), "wall {wall} is grass");
        }
        // Arm 3 (`:61030-61032`): wall 357 → SoundID.NPCHit25 (`SoundID.cs:210`).
        assert_eq!(kill_wall_sound(357), (3, 25));
        // Arm 4 (`:61034-61036`): everything else → the Dig 0.
        for wall in [1, 2, 4, 20, 22, 62, 71, 87, 94, 185, 240, 244, 263, 266, 356, 358] {
            assert_eq!(kill_wall_sound(wall), (0, 1), "wall {wall} digs");
        }
        // The arm boundaries: 87 and 94 sit OUTSIDE the 88..93 window,
        // 62/71 outside 63..70, 240/244 outside the singles.
        assert_eq!(kill_wall_sound(87), (0, 1));
        assert_eq!(kill_wall_sound(94), (0, 1));
    }

    /// W4-c15 — `WorldGen.KillWall(i, j, fail)` (`WorldGen.cs:60965-61005`):
    /// the fail flag keeps the wall and reports `Failed` (the app plays the
    /// cue on that arm too, `:60982` precedes the fail return `:60992-60995`);
    /// the progression refusal folds into the same arm (`:60981`); the empty
    /// cell answers `None` (no cue); the fail arm still runs `SquareWallFrame`
    /// (`:60994`), success clears paint + re-frames.
    /// `KillWall` itself has NO 350 guard (`:60977-60980` is `wall <= 0` only):
    /// a direct call breaks 350, and the unbreakable gate is the caller's
    /// `Player.CanPlayerSmashWall` (`Player.cs:46396-46399`), pinned below.
    #[test]
    fn w4_c15_kill_wall_reports_the_fail_arm_and_keeps_the_wall() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        w.tiles[i].wall = 4;
        w.set_wall_paint(10, 10, 9);
        // The fail arm's `SquareWallFrame(i, j)` (`:60994`) runs too: the
        // `Framing.WallFrame` head clears the paint of an empty neighbour
        // (`Framing.cs:337-341`), so its paint cannot survive.
        w.set_wall_paint(9, 10, 9);
        // The caller's fail flag (`Player.PickWall`'s sub-100 tick,
        // `Player.cs:46434`): the wall AND its paint stay.
        assert_eq!(kill_wall(&mut w, 10, 10, true), Some(WallBreak::Failed(4)));
        assert_eq!(w.tile(10, 10).unwrap().wall, 4);
        assert_eq!(w.wall_paint(10, 10), 9);
        assert_eq!(w.wall_paint(9, 10), 0, "the fail arm re-frames the square");
        // The progression refusal reports Failed WITHOUT the flag —
        // dungeon 7 pre-Skeletron (`:61009-61011`), temple 87 pre-Golem
        // (`:61013-61015`).
        w.tiles[i].wall = 7;
        assert_eq!(kill_wall(&mut w, 10, 10, false), Some(WallBreak::Failed(7)));
        assert_eq!(w.tile(10, 10).unwrap().wall, 7);
        w.tiles[i].wall = 87;
        assert_eq!(kill_wall(&mut w, 10, 10, false), Some(WallBreak::Failed(87)));
        // Post-boss the same cells break; the paint clears (`:60999`).
        w.downed_skeletron = true;
        w.tiles[i].wall = 7;
        assert_eq!(kill_wall(&mut w, 10, 10, false), Some(WallBreak::Broken(7)));
        assert_eq!(w.wall_paint(10, 10), 0);
        // The no-cue refusal: an empty wall (`:60977-60980`).
        assert_eq!(kill_wall(&mut w, 10, 10, false), None);
        // 350: `KillWall` has NO 350 guard (`:60977-60980` is its only wall
        // gate), so a direct call breaks it (A18-w1-4/w2-2): the fail arm
        // reports `Failed`, the success arm reports `Broken` and clears it.
        // What keeps 350 alive in game is the caller's gate
        // (`Player.CanPlayerSmashWall`, `Player.cs:46396-46399`), pinned while
        // the wall is still there.
        w.tiles[i].wall = WALL_UNBREAKABLE;
        assert_eq!(
            kill_wall(&mut w, 10, 10, true),
            Some(WallBreak::Failed(WALL_UNBREAKABLE))
        );
        assert_eq!(w.tile(10, 10).unwrap().wall, WALL_UNBREAKABLE);
        assert!(!can_player_smash_wall(&w, 10, 10), "the caller gate owns 350");
        assert_eq!(
            kill_wall(&mut w, 10, 10, false),
            Some(WallBreak::Broken(WALL_UNBREAKABLE))
        );
        assert_eq!(w.tile(10, 10).unwrap().wall, 0);
        // Out of world (`:60967-60969`): None, both arms.
        assert_eq!(kill_wall(&mut w, -1, 10, false), None);
        assert_eq!(kill_wall(&mut w, 10, 999, true), None);
        // The success-only wrapper keeps its old contract on every arm.
        w.tiles[i].wall = 4;
        assert_eq!(break_wall(&mut w, 10, 10), Some(4));
        w.tiles[i].wall = 7;
        w.downed_skeletron = false;
        assert_eq!(break_wall(&mut w, 10, 10), None, "the wrapper hides Failed");
    }

    /// W4-c15 — the fail arm really runs `KillWall`'s fail return
    /// (`:60992-60995`), not just the pure table: a failed dungeon-7 and a
    /// failed grass-63 tick each report `Failed`. The cue they route to is the
    /// SAME four-arm table (`KillWall_PlaySounds` reads only `tileCache.wall`,
    /// `:61020-61038` — the fail flag never reaches it): the dungeon-7 tick
    /// digs (0), the grass-63 tick is Grass (6), the temple-87 tick digs.
    #[test]
    fn w4_c15_the_fail_arm_plays_the_same_cue_table() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        w.tiles[i].wall = 7;
        assert_eq!(kill_wall(&mut w, 10, 10, true), Some(WallBreak::Failed(7)));
        w.tiles[i].wall = 63;
        assert_eq!(kill_wall(&mut w, 10, 10, true), Some(WallBreak::Failed(63)));
        assert_eq!(kill_wall_sound(7), (0, 1), "dungeon unsafe digs");
        assert_eq!(kill_wall_sound(87), (0, 1), "temple digs");
        assert_eq!(kill_wall_sound(63), (6, 1), "grass stays grass");
        assert_eq!(kill_wall_sound(88), (13, 1), "the safe dungeon shatters");
    }

    // ---- S1-P-i33: the wall placement/removal census fixes ----------------

    /// `WorldGen.PlaceWall`'s boundary guard (`WorldGen.cs:75959`): the outer
    /// two-cell ring refuses the write (`i <= 1 || j <= 1 || i >= w-2 || j >= h-2`).
    #[test]
    fn s1_p_i33_place_wall_refuses_the_outer_ring() {
        let mut w = ground_world(); // 32x32
        // Inside the guard.
        assert!(place_wall(&mut w, 2, 2, 4));
        assert!(place_wall(&mut w, 29, 29, 4));
        // The refused ring: x/y <= 1 and x/y >= 30.
        for (x, y) in [(1, 5), (5, 1), (30, 5), (5, 30), (0, 5), (31, 5)] {
            assert!(!place_wall(&mut w, x, y, 4), "({x},{y}) is the outer ring");
            assert_eq!(w.tile(x, y).unwrap().wall, 0);
        }
    }

    /// `Main.wallHouse` (`Main.cs:10027-10863`, declared `:1476`): the full 279-wall
    /// table — the safe walls the hammer/replacement gates treat as player-made,
    /// and the unsafe worldgen walls that are absent.
    #[test]
    fn s1_p_i33_wall_house_is_the_full_main_table() {
        // Safe members across every band (incl. the 153..166 loop and the
        // 129..152 / 246..311 / 351..366 bands the housing subset drops).
        for wall in [
            1, 4, 5, 6, 10, 16, 21, 27, 60, 74, 75, 78, 82, 88, 100, 128, 129, 133, 142,
            145, 152, 153, 166, 167, 168, 172, 177, 179, 186, 224, 243, 245, 246, 272, 311,
            314, 348, 351, 366,
        ] {
            assert!(wall_house(wall), "wall {wall} is a house wall");
        }
        // Unsafe walls: the natural/biome/dungeon walls the table omits.
        for wall in [
            0, 2, 3, 7, 8, 9, 13, 14, 15, 28, 40, 48, 54, 62, 63, 71, 79, 80, 83, 86, 87,
            94, 99, 170, 171, 178, 180, 185, 187, 244, 349, 350,
        ] {
            assert!(!wall_house(wall), "wall {wall} is unsafe");
        }
        // The exact count of the C# table (279 distinct members).
        let count = (0..WALL_COUNT).filter(|&w| wall_house(w)).count();
        assert_eq!(count, 279, "Main.wallHouse has 279 members");
    }

    /// `Player.CanPlayerSmashWall` (`Player.cs:46394-46417`): 350 refuses; a
    /// house wall always smashes; an unsafe wall smashes only while some 3×3
    /// neighbour is open or a house wall.
    #[test]
    fn s1_p_i33_can_player_smash_wall_gates() {
        let mut w = ground_world();
        // A house wall (wood 4) smashes even fully enclosed by unsafe walls.
        let i = w.index(10, 10);
        w.tiles[i].wall = 4;
        for x in 9..=11 {
            for y in 9..=11 {
                if (x, y) != (10, 10) {
                    let j = w.index(x, y);
                    w.tiles[j].wall = 2; // unsafe dirt
                }
            }
        }
        assert!(can_player_smash_wall(&w, 10, 10));
        // The unbreakable 350 always refuses.
        w.tiles[i].wall = WALL_UNBREAKABLE;
        assert!(!can_player_smash_wall(&w, 10, 10));
        // An unsafe wall fully enclosed by the SAME unsafe wall refuses.
        w.tiles[i].wall = 2;
        assert!(!can_player_smash_wall(&w, 10, 10));
        // Open one neighbour → the unsafe wall becomes smashable.
        let j = w.index(9, 9);
        w.tiles[j].wall = 0;
        assert!(can_player_smash_wall(&w, 10, 10));
        // A house-wall neighbour also opens it.
        w.tiles[j].wall = 4;
        assert!(can_player_smash_wall(&w, 10, 10));
    }

    /// `WorldGen.NearFriendlyWall` (`WorldGen.cs:52797-52830`): the edge returns
    /// true; an unsafe wall surrounded by unsafe walls returns false; an open
    /// or house-wall neighbour returns true.
    #[test]
    fn s1_p_i33_near_friendly_wall_gates() {
        let mut w = ground_world();
        // Edge cells return true regardless.
        assert!(near_friendly_wall(&w, 1, 5));
        assert!(near_friendly_wall(&w, 30, 5));
        // An unsafe wall enclosed by unsafe walls: false.
        for x in 9..=11 {
            for y in 9..=11 {
                let j = w.index(x, y);
                w.tiles[j].wall = 2;
            }
        }
        assert!(!near_friendly_wall(&w, 10, 10));
        // Open the cell itself → true.
        let i = w.index(10, 10);
        w.tiles[i].wall = 0;
        assert!(near_friendly_wall(&w, 10, 10));
        // Restore, then a house-wall neighbour → true.
        w.tiles[i].wall = 2;
        let j = w.index(11, 10);
        w.tiles[j].wall = 4;
        assert!(near_friendly_wall(&w, 10, 10));
    }

    /// `WorldGen.ReplaceWall` (`WorldGen.cs:63139-63165`): swaps an existing
    /// wall, refuses empty/0-target/350/out-of-count, clears the paint/coating,
    /// and returns the OLD wall id.
    #[test]
    fn s1_p_i33_replace_wall_swaps_and_clears_paint() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        w.tiles[i].wall = 2; // unsafe dirt
        w.set_wall_paint(10, 10, 7);
        w.set_invisible_wall(10, 10, true);
        w.set_fullbright_wall(10, 10, true);
        // The unsafe→safe conversion returns the old wall and clears coating.
        assert_eq!(replace_wall(&mut w, 10, 10, 16), Some(2));
        assert_eq!(w.tile(10, 10).unwrap().wall, 16);
        assert_eq!(w.wall_paint(10, 10), 0);
        assert!(!w.invisible_wall(10, 10));
        assert!(!w.fullbright_wall(10, 10));
        // Refusals: empty cell, target 0, target >= Count, unbreakable 350.
        let j = w.index(12, 12);
        assert_eq!(replace_wall(&mut w, 12, 12, 16), None, "empty cell");
        w.tiles[j].wall = 4;
        assert_eq!(replace_wall(&mut w, 12, 12, 0), None, "target 0");
        assert_eq!(replace_wall(&mut w, 12, 12, WALL_COUNT), None, "out of count");
        w.tiles[j].wall = WALL_UNBREAKABLE;
        assert_eq!(replace_wall(&mut w, 12, 12, 16), None, "unbreakable");
    }

    /// `KillWall_CheckFailure` (`WorldGen.cs:61007-61018`): all nine
    /// `Main.wallDungeon` members (`Main.cs:10884-10892`) refuse before
    /// Skeletron, the temple wall 87 before Golem; they open after the boss.
    /// `break_wall` and `replace_wall` honour it.
    #[test]
    fn s1_p_i33_progression_walls_refuse_until_the_boss() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        // All nine `Main.wallDungeon` walls: 7, 8, 9 and 94..=99.
        const DUNGEON_WALLS: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
        for &wall in &DUNGEON_WALLS {
            w.tiles[i].wall = wall;
            assert_eq!(
                break_wall(&mut w, 10, 10),
                None,
                "pre-Skeletron break {wall}"
            );
            assert_eq!(
                replace_wall(&mut w, 10, 10, 17),
                None,
                "pre-Skeletron replace {wall}"
            );
        }
        w.downed_skeletron = true;
        for &wall in &DUNGEON_WALLS {
            w.tiles[i].wall = wall;
            assert_eq!(
                break_wall(&mut w, 10, 10),
                Some(wall),
                "post-Skeletron {wall}"
            );
        }
        // The temple wall 87 before Golem: both entries refuse.
        let j = w.index(12, 12);
        w.tiles[j].wall = 87;
        assert_eq!(break_wall(&mut w, 12, 12), None, "pre-Golem");
        assert_eq!(replace_wall(&mut w, 12, 12, 17), None, "pre-Golem replace");
        w.downed_golem = true;
        assert_eq!(break_wall(&mut w, 12, 12), Some(87), "post-Golem");
    }

    /// `break_wall` clears the wall paint/coating (`WorldGen.cs:60999` →
    /// `Tile.ClearWallPaintAndCoating`, `Tile.cs:911-916`) so a removed wall
    /// never leaks its paint onto the next placement.
    #[test]
    fn s1_p_i33_break_wall_clears_paint_and_coating() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        w.tiles[i].wall = 4;
        w.set_wall_paint(10, 10, 9);
        w.set_invisible_wall(10, 10, true);
        w.set_fullbright_wall(10, 10, true);
        assert_eq!(break_wall(&mut w, 10, 10), Some(4));
        assert_eq!(w.wall_paint(10, 10), 0);
        assert!(!w.invisible_wall(10, 10));
        assert!(!w.fullbright_wall(10, 10));
    }

    /// `WorldGen.KillWall_GetItemDrops` (`WorldGen.cs:61049-61940`): the drop
    /// conversions the reverse `createWall` lookup misses — unsafe dungeon →
    /// safe item, stone 1 → StoneBlock 26, glass 21 → 392, natural unsafe → 0.
    #[test]
    fn s1_p_i33_kill_wall_drop_conversions() {
        // The unsafe→safe dungeon conversions (`:61282-61297`, `:61901-61924`).
        assert_eq!(kill_wall_drop(7), 135);
        assert_eq!(kill_wall_drop(8), 138);
        assert_eq!(kill_wall_drop(9), 140);
        assert_eq!(kill_wall_drop(94), 1378);
        assert_eq!(kill_wall_drop(99), 1383);
        // The leading switch (`:61053-61190`).
        assert_eq!(kill_wall_drop(237), 4233);
        assert_eq!(kill_wall_drop(275), 3273);
        assert_eq!(kill_wall_drop(304), 3340);
        assert_eq!(kill_wall_drop(311), 3348);
        // The default-arm singles.
        assert_eq!(kill_wall_drop(1), 26); // stone → StoneBlock
        assert_eq!(kill_wall_drop(16), 30); // dirt → DirtWall item
        assert_eq!(kill_wall_drop(21), 392); // glass → GlassWall item
        assert_eq!(kill_wall_drop(168), 2696);
        assert_eq!(kill_wall_drop(87), 1102); // temple → LihzahrdBrickWall
        // The range writes (`:61721-61728`, `:61929-61936`).
        assert_eq!(kill_wall_drop(116), 1948);
        assert_eq!(kill_wall_drop(125), 1957);
        assert_eq!(kill_wall_drop(126), 2008);
        assert_eq!(kill_wall_drop(88), 1267);
        assert_eq!(kill_wall_drop(93), 1272);
        assert_eq!(kill_wall_drop(138), 2210);
        // The 153..166 inner switch (`:61498-61545`).
        assert_eq!(kill_wall_drop(153), 2677);
        assert_eq!(kill_wall_drop(154), 2679);
        // Natural unsafe walls drop nothing.
        assert_eq!(kill_wall_drop(2), 0); // dirt unsafe
        assert_eq!(kill_wall_drop(15), 0); // mud unsafe
        assert_eq!(kill_wall_drop(63), 0); // grass unsafe
    }

    /// The FULL `KillWall_GetItemDrops` table (`WorldGen.cs:61049-61937`), one
    /// entry per wall id, derived by evaluating the C# leading switch, the
    /// sequential `if` writes, the 153..166 and 359..366 switches and the four
    /// range writes in order. The spot checks above read as documentation; this
    /// pins the whole table on every id (A18-w2-7).
    const EXPECTED_WALL_DROPS: [u16; 367] = [
        0, 26, 0, 0, 93, 130, 132, 135, 138, 140, 142, 144,
        146, 0, 330, 0, 30, 135, 138, 140, 330, 392, 417, 418,
        419, 420, 421, 479, 0, 587, 592, 595, 605, 606, 608, 610,
        615, 616, 617, 618, 0, 622, 623, 624, 663, 720, 721, 722,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        3584, 0, 0, 0, 0, 0, 745, 746, 747, 0, 0, 0,
        750, 752, 764, 768, 769, 770, 1723, 0, 0, 0, 825, 0,
        884, 927, 1126, 1102, 1267, 1268, 1269, 1270, 1271, 1272, 1378, 1379,
        1380, 1381, 1382, 1383, 1378, 1379, 1380, 1381, 1382, 1383, 1447, 1448,
        1126, 1590, 1592, 1594, 1102, 1726, 1728, 1730, 1948, 1949, 1950, 1951,
        1952, 1953, 1954, 1955, 1956, 1957, 2008, 2009, 2010, 2011, 2012, 2013,
        2014, 2158, 2159, 2160, 2169, 2170, 2210, 2211, 2212, 2213, 2263, 2264,
        2271, 2333, 2432, 2433, 2434, 2505, 2507, 2506, 2508, 2677, 2679, 2681,
        2683, 2678, 2680, 2682, 2684, 2686, 2688, 2690, 2685, 2687, 2689, 2691,
        2696, 2698, 0, 0, 2788, 2789, 2790, 2791, 2861, 3067, 0, 3083,
        0, 3089, 3101, 3082, 3088, 0, 3238, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 3472, 3751, 3752, 3753,
        3760, 3761, 3762, 3952, 3954, 3956, 4052, 4053, 4140, 4233, 4234, 4235,
        4236, 4260, 4279, 4280, 0, 4424, 4486, 4487, 4488, 4489, 4490, 4491,
        4492, 4493, 4494, 4495, 4496, 4497, 4498, 4499, 4500, 4501, 4502, 4503,
        4504, 4505, 4506, 4507, 4508, 4509, 4510, 4511, 0, 0, 4512, 3273,
        4513, 4514, 4515, 4516, 4517, 4518, 4519, 4520, 4521, 4522, 4523, 4524,
        4525, 4526, 4527, 4528, 4529, 4530, 4531, 4532, 4533, 4534, 4535, 4536,
        4537, 4538, 4539, 4540, 3340, 3341, 3342, 3343, 3344, 3345, 3346, 3348,
        4565, 4548, 4647, 4667, 5216, 5217, 5291, 5307, 5396, 5397, 5399, 5409,
        5410, 5411, 5412, 5413, 5414, 5415, 5416, 5418, 5420, 5422, 5424, 5426,
        5428, 5434, 5436, 5430, 5432, 5445, 5446, 5447, 5448, 5449, 5450, 5494,
        5623, 0, 0, 5711, 5734, 5919, 5921, 5923, 5925, 5927, 5931, 5954,
        5997, 6020, 6043, 6066, 6089, 6110, 6133,
    ];

    #[test]
    fn s1_p_i33_kill_wall_drop_table_matches_the_csharp_for_every_wall() {
        assert_eq!(EXPECTED_WALL_DROPS.len(), WALL_COUNT as usize);
        for (wall, &expected) in EXPECTED_WALL_DROPS.iter().enumerate() {
            let got = kill_wall_drop(wall as u16);
            assert_eq!(got, expected, "wall {wall}: port {got}, C# {expected}");
        }
    }

    /// AUDIT 3 c3013 — `WorldGen.KillWall`'s fail order
    /// (`WorldGen.cs:60983-60995`): three `KillWall_MakeWallDust` calls
    /// (`:60988-60991`) run BEFORE the fail-arm `SquareWallFrame(i, j)`
    /// (`:60994`). `KillWall_MakeWallDust` draws `WorldGen.genRand`
    /// (`:62050-62052` etc.) and `genRand == Main.rand` (`:4349`) — the same
    /// stream as `WallFrame`'s reset roll — so the roll must follow the dust
    /// draws. The new seam splits the fail arm so the app can order them.
    #[test]
    fn c3013_fail_reframe_roll_follows_the_three_dust_draws() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        // Wall 3: the dust ladder's `3 | 246` arm draws `genRand.Next(2)`
        // once per dust body (`:62050-62052`).
        w.tiles[i].wall = 3;
        w.frame_rng = crate::UnifiedRandom::new(123);
        let mut expected = crate::UnifiedRandom::new(123);
        // The deferred fail head decides only: no re-frame, no draw.
        assert_eq!(kill_wall_fail_deferred(&mut w, 10, 10, true), Some(3));
        assert_eq!(w.frame_rng, expected, "the deferred head draws nothing");
        assert_eq!(w.tile(10, 10).unwrap().wall, 3);
        // The three `KillWall_MakeWallDust` bodies draw before the roll.
        for _ in 0..3 {
            assert_eq!(w.frame_rng.next_max(2), expected.next_max(2));
        }
        let rolled = expected.next_range(0, 3) as u8;
        reframe_failed_wall(&mut w, 10, 10);
        assert_eq!(w.frame_rng, expected, "the reset roll follows the dust draws");
        assert_eq!(w.wall_frame_number(w.index(10, 10)), rolled);
    }

    /// AUDIT 3 c3015 — `WorldGen.ReplaceWall`'s order
    /// (`WorldGen.cs:63154-63163`): ten `KillWall_MakeWallDust` calls
    /// (`:63154-63158`) run BEFORE the wall write (`:63161`),
    /// `ClearWallPaintAndCoating` (`:63162`) and `SquareWallFrame(x, y)`
    /// (`:63163`). `KillWall_MakeWallDust`'s ladder draws `WorldGen.genRand`
    /// (`:62050-62052` for wall 3/246: `genRand.Next(2)` once per body) and
    /// `genRand == Main.rand` (`:4349`) — the same stream as `WallFrame`'s
    /// reset roll (`world.frame_rng`) — so the roll must follow the ten dust
    /// draws. The seam splits validation ([`replace_wall_deferred`]) from the
    /// write/clear/reframe ([`commit_replaced_wall`]) so the app can order them.
    #[test]
    fn c3015_replace_wall_frame_roll_follows_the_ten_dust_draws() {
        let mut w = ground_world();
        let i = w.index(10, 10);
        // Wall 3: the dust ladder's `3 | 246` arm draws `genRand.Next(2)`
        // once per dust body (`:62050-62052`).
        w.tiles[i].wall = 3;
        w.set_wall_paint(10, 10, 7);
        w.frame_rng = crate::UnifiedRandom::new(123);
        let mut expected = crate::UnifiedRandom::new(123);
        // The deferred head validates only: the old wall and its paint stay
        // and nothing is drawn (C# leaves `tile.wall` untouched through the
        // ten `KillWall_MakeWallDust` bodies, `:63154-63161`).
        assert_eq!(replace_wall_deferred(&mut w, 10, 10, 16), Some(3));
        assert_eq!(w.frame_rng, expected, "the deferred head draws nothing");
        assert_eq!(w.tile(10, 10).unwrap().wall, 3, "the old wall stays for the dust");
        assert_eq!(w.wall_paint(10, 10), 7, "the paint stays for the dust");
        // The ten `KillWall_MakeWallDust` bodies draw before the roll.
        for _ in 0..10 {
            assert_eq!(w.frame_rng.next_max(2), expected.next_max(2));
        }
        let rolled = expected.next_range(0, 3) as u8;
        // The commit writes the new wall, clears the paint and reframes.
        commit_replaced_wall(&mut w, 10, 10, 16);
        assert_eq!(w.tile(10, 10).unwrap().wall, 16);
        assert_eq!(w.wall_paint(10, 10), 0, "the paint cleared");
        assert_eq!(w.frame_rng, expected, "the reset roll follows the dust draws");
        assert_eq!(w.wall_frame_number(w.index(10, 10)), rolled);
    }

    /// c27879 — a wall edit reaches `CheckTorch` only through
    /// `WorldGen.TileFrame` (`:61001-61004`), which returns inside the
    /// five-tile edge band (`:82839-82842`): a torch at `x <= 5` / `y <= 5`
    /// / `x >= w-5` / `y >= h-5` keeps standing. Away from the edge the same
    /// unsupported torch is removed.
    #[test]
    fn c27879_wall_edit_skips_check_torch_in_the_five_tile_edge() {
        let mut w = ground_world();
        let edge = w.index(5, 10);
        w.tiles[edge].kind = 4;
        w.tiles[edge].flags |= crate::tile::FLAG_ACTIVE;
        w.tiles[edge].wall = 4;
        assert_eq!(break_wall(&mut w, 5, 10), Some(4));
        assert!(
            w.tile(5, 10).unwrap().active(),
            "the edge-band torch is not CheckTorch-ed"
        );
        let inner = w.index(10, 10);
        w.tiles[inner].kind = 4;
        w.tiles[inner].flags |= crate::tile::FLAG_ACTIVE;
        w.tiles[inner].wall = 4;
        assert_eq!(break_wall(&mut w, 10, 10), Some(4));
        assert!(
            !w.tile(10, 10).unwrap().active(),
            "the unsupported inner torch is removed"
        );
    }
}
