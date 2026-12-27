//! W4-d1 wave 3 — the aiStyle-10 falling-block family (`AI_010`,
//! `Projectile.cs:58801-59075`, dispatched from `AI()`'s
//! `else if (this.aiStyle == 10)` `:24585-24588`). The kinds
//! `WorldGen.GetSandfallProjData` (`WorldGen.cs:88110-88156`) spawns when a
//! `TileID.Sets.Falling` tile loses its support, the Dirt Rod's DirtBall
//! 17, the player Mud Ball 1081, and the rowed-but-inert sandgun balls
//! 42/65/68/354 (the S1-D-5 "42-row gap" — the rows existed but the
//! dispatch's `10 =>` arm no-op'd them; this arm closes the gap).
//!
//! The 109 hostile snowball (`ai_snowball_hostile`) and the 736-738 debris
//! trio (`ai_dungeon_debris`) keep their own arms — the dispatch gates this
//! one on [`FALLING_BLOCK_KINDS`].
//!
//! FROZEN-TAIL CARVE-OUT — RETIRED (W4-d1 retire, the documented wiring
//! follow-up): the pool's `spawn_falling` path moved to the data spawn
//! (`spawn_with_data_ai` — the rowed `SetDefaults` stats, `ai[0] = 1`,
//! vel (0, 0.41), NO `falling_tile`), so EVERY natural fall rides this
//! arm's flight + the `death_place` landing. The frozen tail (the
//! per-sub-step 0.41 gravity + the post-loop bottom-edge
//! `landed`/`can_place_back` placement) is removed; the `falling_tile`
//! field stays `None` on every slot (the save/net shape). The deltas
//! over the frozen tail are recorded in ANALYSIS W4-d1 retire (the pen
//! −1 rows, the blocked-move kill + centre-cell place, the player-damage
//! pass, the tile-cut chain, the dust-gate draws).
//!
//! C# sources read WHOLE (the golden rule): `AI_010` (`:58801-59075`),
//! `HandleMovement`'s aiStyle-10 block (`:17606-17625`) + the blocked-move
//! chain's 1081 arm (`:19849-19868`) and default (`:19869-19873`),
//! `Kill_ExplodeTiles`'s aiStyle-10 death placement (`:79126-79310`, the
//! owner gate `:79005`, the `!noDropItem` gate `:79106`),
//! `Collision.AnyCollisionWithSpecificTiles` (`Collision.cs:2826-2926`),
//! `WorldGen.SolidTile3` (`WorldGen.cs:71226-71244`),
//! `ProjectileID.Sets.FallingBlockDoesNotFallThroughPlatforms`
//! (`ID/ProjectileID.cs:295`).
//!
//! The machine, in the C#'s own order (`AI_010`):
//! 1. The per-kind dust gate (`:58803-58916`): the `Next(2)`/`Next(3)`
//!    rolls STAY on the `UpdateProjectiles` stream (the dust bodies skip —
//!    the `projectile_ai_misc` convention); the generic tail is `Next(20)`
//!    (the 17 rides it; the 109/debris exclusions never reach this arm).
//! 2. `tileCollide = true; localAI[1] = 0` every tick (`:58926-58927`).
//! 3. The owner's first tick (`ai[0] == 0`, `:58928-58970`): tileCollide
//!    drops for the tick; the channel branch aim-steers toward the mouse
//!    at speed 12 (the 40 excluded, `:58931`), else `ai[0] = 1`.
//! 4. The 1081's own age/gravity (`:58972-58980`): `ai[0]++`, from 20
//!    `vy += 0.3`, `vx *= 0.98`. Else `ai[0] == 1` (`:58981-58996`): the
//!    sandgun balls 42/65/68/354 count `ai[1]` to 60 BEFORE gravity
//!    (`vy += 0.2` only at the cap), every other kind `vy += 0.41`.
//!    Else `ai[0] == 2` (`:58997-59012`): `vy += 0.2`, the X damp ±0.04→0.
//! 5. The owner's tile walk (`:59013-59047`): breakables die, a top slope
//!    flattens and lifts the block 16 px — the shared
//!    [`ai010_owner_tile_walk`] (the `ai_dungeon_debris` body, extracted).
//! 6. `rotation += 0.1`, the 10 px/tick fall cap (`:59069-59073`).
//!
//! Movement (`HandleMovement`): `flag6 = false` for the
//! `FallingBlockDoesNotFallThroughPlatforms` set (`:17558-17561`), the
//! plain `TileCollision(pos, vel, w, h, flag6, flag6)` (`:17623`); the
//! 411-414 chain the `AnyCollisionWithSpecificTiles(TileID.Sets.Falling,
//! evenActuated: true)` pass after it (`:17612-17616`). A blocked move runs the
//! tile-cut chain in the C#'s order (W4-d1 retire — the bodies PORTED,
//! `cut_tiles_in_flight_box`): the 484 rolling-cactus block (`:17926-17962`) on
//! every blocked move, THEN the tile-cut `Next(3)` (`:17964` — the draw
//! is the first `&&` operand, the ai026_c precedent), THEN the
//! cracked-brick block (`:17964-18001`) on the `== 0` roll.
//! The 1081's blocked arm (`:19849-19868`): a Y-block while falling steps
//! and kills; any other block zeroes a negative vy and latches
//! `localAI[0]` with the one-shot Dig cue (`PlaySound(0)`). Every other
//! kind takes the default `position += velocity; Kill()` (`:19869-19873`).
//! That one step is the C# `Kill()`'s placement position: every falling
//! kind runs `Kill_ExplodeTiles`'s aiStyle-10 block (`:78997-78999`,
//! `:79126-79131`) synchronously at the one-step, collision-corrected
//! position (`:17623`), and only THEN does `UpdatePosition` (`:19878` →
//! `:20454`) add the velocity again. The port's death hook is deferred to
//! the pool but reads that same one-step `pos` (the `death_place` call at
//! `projectile.rs:43563-43569`), so the landing cell, the placed tile and
//! the item drop are exact. The post-death second step is unobservable
//! here (a dead slot is not drawn, and the `SwitchTiles` `:19883-19884`,
//! the `netUpdate` sends and the slope pass are the documented skips);
//! stepping twice before the hook would instead sink the placement one
//! tick's correction into the tile.
//!
//! Death (`Kill_ExplodeTiles`'s aiStyle-10 arm, `:79126-79310`): the
//! centre-cell tile place map (proj → (tile, item)), the 1081 side-slide
//! probe (`:79231-79241`), the half-brick up-shift (`:79251-79254`), the
//! below-tile 314/421/422 + `BlockBelowMakesSandFall` refusal
//! (`:79259-79281`), the forced `PlaceTile` (`:79284` — W4-d1 retire: the
//! forced flag's exact bypass set is censused + ported,
//! `tr_core::edit::place_tile_forced`; the `mute: false` tail's Dig/Coins
//! cue rides the pool's sound intent) + the below-slope flatten
//! (`:79288-79295`; 1.4.6.2 `Projectile.cs:79288-79295`), else the
//! `Item.RequestNewItem` drop (`:79301-79308`). The flatten's
//! `WorldGen.SlopeTile` Dig 0 cue at `(tx*16, (ty+1)*16)`
//! (`WorldGen.cs:82291`) rides `death_place`'s third return slot
//! (`flatten_cue`, queued after `place_cue`), its `SquareTileFrame`
//! (`:82292`) and `slope == 0` player lift (`:82294-82305`) run too; the
//! tile walk queues one Dig 0 per flattened cell and the same lift through
//! `wants_flatten_lift_cells`. The drop rides the pool's
//! `pending_block_drops` intent (the `pending_catches` seam) — the pass
//! drains it on the `UpdateItems` stream (`spawn_item_drop_px`).
//!
//! Damage flags: the row shape carries neither `friendly` nor `hostile`
//! (ANALYSIS "The projectile data-row deviations"). The arm holds the C#
//! `friendly` state (the coin piles' stock false, every other kind true —
//! the `ai_dungeon_debris` precedent); the pool's PVE walk refuses the
//! coin piles (`Damage_PVE_Inner`'s `!friendly` refusal `:12562`) and the
//! `!friendly` player-damage proxy reads [`FALLING_HOSTILE_KINDS`] for the
//! friendly+hostile natural falls (`Damage_EVP` runs for them in the C#).
//!
//! Skips (each noted at its point): the dust bodies, the `netUpdate`
//! writes, the wet-velocity branch (the slot's liquid flags fold dry, the
//! ai026_c precedent), the `GetCollisionParams` resize (no served kind
//! overrides it), the `SlopeCollision` pass (the port's collision helper
//! carries the slope triangles; the extra `correctSlopeCollision` pass is
//! the recorded deferred layer), the dust BODIES of the `SlopeTile`
//! `effectOnly` fail-dust (`WorldGen.cs:82289`) and of the breakable
//! `KillTile` (`:59030`) of the tile walk (their `LegacySoundPlayer`
//! pitch/variation and `Dust.NewDust` rng draws stay on the stream inline,
//! A04-0083; the `CanPoundTile` gate, the `SquareTileFrame` reframe, the
//! breakable drop records and the slope == 0 player lift are ported).
//!
//! CODE-ONLY MODE (W4-d1): the witness tests in `projectile.rs`
//! (`w4_d1_falling_block_*`) are WRITTEN NOT RUN; every expected value is
//! hand-derived from the cited C# lines.

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::World;

use crate::projectile::{
    Projectile, ASH_BALL_FALLING, COIN_PILE_KINDS, CRIMSAND_BALL_FALLING, DIRT_BALL,
    EBONSAND_BALL_FALLING, FALLING_BLOCK_NO_PLATFORM_FALL, MUD_BALL_FALLING, MUD_BALL_PLAYER,
    PEARLSAND_BALL_FALLING, SAND_BALL_FALLING, SHELL_PILE_FALLING, SILT_BALL_FALLING,
    SLUSH_BALL_FALLING, SNOW_BALL_HOSTILE,
};

/// The port's `Kill()` stand-in for the blocked-move kill paths (the
/// slice-C convention — the death hooks run on the pool's `!active`
/// transition).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// One `WorldGen.KillTile(i, j)`'s audio + dust census on the caller's live
/// stream (A04-0083): `KillTile_PlaySounds` (`WorldGen.cs:64184-64187`,
/// `:67064-67212`) with each cue's `LegacySoundPlayer` variation/pitch draws
/// consumed inline (case 0 Dig `Next(3)` + `Next(-10,11)`,
/// `LegacySoundPlayer.cs:440-450`; case 2 ItemN `Next(-6,7)`, `:632`) and
/// the prepitched cue parked on `wants_sounds_prepitched`, then the
/// `KillTile_MakeTileDust` loop (`:64328-64332`): the `genRand` type picks
/// plus `Dust.NewDust`'s six draws per body (`Dust.cs:177-197`; the dust
/// bodies themselves skip — module doc).
fn ai010_kill_audio_and_dust(
    p: &mut Projectile,
    kind: u16,
    frame_x: i16,
    fail: bool,
    x: i32,
    y: i32,
    rng: &mut dyn DropRng,
) {
    let px = x as f32 * 16.0;
    let py = y as f32 * 16.0;
    // The sound table's only `genRand` arm is 147/224's `Next(2)` roll
    // (`WorldGen.cs:67075-67085`); no walk kind is on it, so the table reads
    // a scratch generator and the caller stream stays untouched here.
    let sounds = {
        let mut scratch = tr_core::UnifiedRandom::new(0);
        tr_core::edit::kill_tile_sound_with_rng(kind, frame_x, fail, &mut scratch)
    };
    for cue in [sounds.primary, sounds.extra, sounds.shatter]
        .into_iter()
        .flatten()
    {
        match cue.0 {
            0 => {
                let variation = rng.next_range(0, 3);
                let pitch = rng.next_range(-10, 11);
                p.wants_sounds_prepitched
                    .push((0, 0, px, py, 0.0, 1.0, variation, pitch));
            }
            2 => {
                let pitch = rng.next_range(-6, 7);
                p.wants_sounds_prepitched
                    .push((2, i32::from(cue.1), px, py, 0.0, 1.0, pitch, 0));
            }
            _ => {}
        }
    }
    let bodies = crate::collision::tile_dust_amount(kind, fail, frame_x);
    for _ in 0..bodies {
        crate::projectile_ai_misc::kill_tile_make_tile_dust_draws(kind, rng);
        new_dust_draws(rng, 16, 16);
    }
}

/// `AI_010`'s owner tile walk (`Projectile.cs:59013-59047`), shared with
/// `ai_dungeon_debris` (the S1-D-5 body, extracted verbatim — the
/// second-copy helper rule): the box's overlapping cells, the breakable
/// set dies (`WorldGen.KillTile`), a non-platform top slope flattens
/// (`WorldGen.SlopeTile`) and lifts the block one tile. Both C# calls run
/// on the live `Main.rand` stream (`rng`, A04-0083): the break's
/// `KillTile_PlaySounds` + dust draws and drop record (`:59030`), the
/// flatten's `KillTile(fail, effectOnly)` dust + Dig cue + `SquareTileFrame`
/// (`:59038`).
pub(crate) fn ai010_owner_tile_walk(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    // `:59013` — the owner + tileCollide gate.
    if p.owner != local_owner || !p.tile_collide {
        return;
    }
    let x0 = (p.pos.x / 16.0) as i32;
    let x1 = ((p.pos.x + p.w) / 16.0) as i32;
    for tx in x0..=x1 {
        // `:59017` — the inner `for` initializer and bound re-read the live
        // `position.Y`: the in-body `position.Y -= 16f` (`:59043`) shifts the
        // remaining scan up one row (the C# does not precompute the box).
        let mut ty = (p.pos.y / 16.0) as i32;
        while ty <= ((p.pos.y + p.h) / 16.0) as i32 {
            // `WorldGen.InWorld(i, j)` (`WorldGen.cs:9640`, fluff 0) + the
            // null/active guard (`:59019-59027`).
            if !world.in_bounds(tx, ty) {
                ty += 1;
                continue;
            }
            let Some(tile) = world.tile(tx, ty).copied() else {
                ty += 1;
                continue;
            };
            if !tile.active() {
                ty += 1;
                continue;
            }
            // `:59028` — the breakable set: the small/large piles
            // 185-187, the stalactite 165, the heart 12, the life-crystal
            // boulder 665, the mana crystal 639, the statues 105, the
            // exposed gems 178.
            let kind = tile.kind;
            if (185..=187).contains(&kind)
                || kind == 165
                || kind == 12
                || kind == 665
                || kind == 639
                || kind == 105
                || kind == 178
            {
                // `:59030` — `WorldGen.KillTile(i, j)` on the live stream:
                // the breakability gate (`:64165-64173`), the PlaySounds +
                // dust census (`:64184-64187`, `:64328-64332`, A04-0083) and
                // the kill + drop record (parked on `wants_cut_kill_drops`,
                // the `cut_tiles_in_flight_box_inner` seam).
                let breakability = tr_core::edit::check_tile_breakability(world, tx, ty);
                if breakability != 2 {
                    ai010_kill_audio_and_dust(
                        p,
                        kind,
                        tile.frame_x,
                        breakability == 1,
                        tx,
                        ty,
                        rng,
                    );
                    let kill = if let Some(ur) = rng.as_unified_random() {
                        tr_core::edit::kill_tile(world, tx, ty, false, ur)
                    } else {
                        tr_core::edit::kill_tile_legacy(world, tx, ty, false)
                    };
                    if let Some(kill) = kill {
                        p.wants_cut_kill_drops.push(kill);
                    }
                }
            } else if tile.top_slope() && !tr_core::tiledata::SET_PLATFORMS.has(kind) {
                // `:59036-59043` — `WorldGen.SlopeTile(i, j)` (and the
                // death-place flatten `:79290`): the `CanPoundTile` gate is
                // FIRST (`WorldGen.cs:82279-82282`; the mechanism/container
                // 10/48/137/232/380/387/388/476/484, `TileID.Sets.Boulders`,
                // the furniture-above `ForbidsSloping` and the `CanKillTile`
                // refusals — the port's `tr_core::edit::can_pound_tile`).
                // Only a passing cell clears the half brick and the slope
                // (the `slope_tile_flatten` shape), plays the Dig 0 cue at
                // `(i*16, j*16)` (`:82291`) and lifts every live player out of
                // the cell (`WorldGen.cs:82294-82305`). The 16 px lift below runs
                // regardless of the gate (the C# `position.Y -= 16f` is
                // outside the return value, `:82279` vs `:59043`).
                if tr_core::edit::can_pound_tile(world, tx, ty, false, |_, _| false) {
                    if let Some(t) = world.tile_mut(tx, ty) {
                        t.flags &= !tr_core::tile::FLAG_HALF_BRICK;
                        t.set_slope(0);
                    }
                    // `WorldGen.cs:82289` — `KillTile(i, j, fail: true,
                    // effectOnly: true)`: the `!effectOnly` gate (`:64178`)
                    // skips PlaySounds, then the amount-gated dust loop
                    // (`:64328-64332`) runs on the fail amount and
                    // `:64333-64336` returns. A04-0083: the `Dust.NewDust`
                    // draws stay on the stream (bodies skip).
                    if tr_core::edit::check_tile_breakability(world, tx, ty) != 2 {
                        let bodies = crate::collision::tile_dust_amount(kind, true, tile.frame_x);
                        for _ in 0..bodies {
                            crate::projectile_ai_misc::kill_tile_make_tile_dust_draws(kind, rng);
                            new_dust_draws(rng, 16, 16);
                        }
                    }
                    // `:82291` — `SoundEngine.PlaySound(0, i * 16, j * 16)`
                    // per flattened cell (the C# `SlopeTile` call is per
                    // cell): the Dig case-0 variation `Next(3)` + pitch
                    // `Next(-10, 11)` draws run inline (A04-0083) and the
                    // prepitched cue rides `wants_sounds_prepitched`, drained
                    // in order before the single `wants_sound` slot
                    // (`forward_wants_sound`).
                    let variation = rng.next_range(0, 3);
                    let pitch = rng.next_range(-10, 11);
                    p.wants_sounds_prepitched.push((
                        0,
                        0,
                        tx as f32 * 16.0,
                        ty as f32 * 16.0,
                        0.0,
                        1.0,
                        variation,
                        pitch,
                    ));
                    // `WorldGen.cs:82292` — `SquareTileFrame(i, j)` (the 3×3
                    // reframe) on the caller's live stream (A04-0083; the
                    // legacy stand-in only when the seam has no
                    // `UnifiedRandom`, the scripted test streams).
                    if let Some(ur) = rng.as_unified_random() {
                        let _ = tr_core::edit::square_tile_frame_default(world, tx, ty, ur);
                    } else {
                        let _ = tr_core::edit::square_tile_frame_default_legacy(world, tx, ty);
                    }
                    // `WorldGen.cs:82294-82305` — resulting slope 0: the
                    // intersecting player is lifted to the cell top
                    // (`gfxOffY += pos.Y + height - rect.Y; position.Y =
                    // rect.Y - height`), drained by the pool via
                    // `wants_flatten_lift_cells` (`update_dust`, the local
                    // player has no borrow here).
                    p.wants_flatten_lift_cells.push((tx, ty));
                }
                p.pos.y -= 16.0;
            }
            ty += 1;
        }
    }
}

/// `AI_010` (`Projectile.cs:58801-59075`) + `HandleMovement`'s aiStyle-10
/// block for one falling-block slot, in the C#'s own order. `world` is
/// mutably reborrowed at the dispatch call site (the tile-writing
/// carve-out); `rng` is the pass's `UpdateProjectiles` stream;
/// `local_owner` is the pool's `Main.myPlayer`; `channel` is the owner's
/// latched `Player.channel`; `aim` is the mouse WORLD point
/// (`Main.mouseX + screenPosition.X`, the `YoyoInputs.aim` snapshot).
pub(crate) fn step(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    local_owner: u8,
    channel: bool,
    aim: Option<Vec2>,
) {
    // The C# row flags the shape carries no field for: the coin piles keep
    // the stock `friendly = false` (`:788` — the `:4933-4941` arm touches
    // neither flag), every other served kind sets `friendly = true`. Held
    // explicitly for the slot's whole life (the `ai_dungeon_debris`
    // precedent); the damage-pass gates read it.
    p.friendly = !COIN_PILE_KINDS.contains(&p.kind);
    // `:57828-57941` — the per-kind dust gate: the rolls stay on the
    // stream, the `Dust.NewDust` bodies and their internal draws skip
    // (the dust-skip convention). The else-if chain order is the C#'s.
    if p.kind == SAND_BALL_FALLING && p.ai[0] != 2.0 {
        // `:57828-57835` — the 31's falling dust 32; the passing gate runs
        // the `Dust.NewDust` body's six draws (`Dust.cs:177-197`, c18146).
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == MUD_BALL_FALLING {
        // `:57836-57843` — dust 38.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == MUD_BALL_PLAYER {
        // `:57844-57852` — dust 38, scale 0.8.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if COIN_PILE_KINDS.contains(&p.kind) {
        // `:57853-57870` — the 1-in-3 gate, dust 9/11/19 per coin.
        if rng.next_range(0, 3) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == ASH_BALL_FALLING {
        // `:57871-57878` — dust 36.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == 42 || p.kind == SAND_BALL_FALLING {
        // `:57879-57886` — the 42 + the settled 31 (`ai[0] == 2`), dust 32.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == EBONSAND_BALL_FALLING || p.kind == 65 {
        // `:57887-57894` — dust 14.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == PEARLSAND_BALL_FALLING || p.kind == 68 {
        // `:57895-57902` — dust 51.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == SILT_BALL_FALLING {
        // `:57903-57910` — dust 53.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == SLUSH_BALL_FALLING {
        // `:57911-57918` — dust 149.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if p.kind == CRIMSAND_BALL_FALLING || p.kind == 354 {
        // `:57919-57926` — dust 36.
        if rng.next_range(0, 2) == 0 {
            new_dust_draws(rng, p.w as i32, p.h as i32);
        }
    } else if rng.next_range(0, 20) == 0 {
        // `:57938-57941` — the generic `type != 109 && Next(20) == 0`
        // dust-0 tail (the 17 rides it; the 109 and the 736-738 trio never
        // reach this arm — the dispatch gates them to their own).
        new_dust_draws(rng, p.w as i32, p.h as i32);
    }
    // `:57951-57952` — the per-tick reset.
    p.tile_collide = true;
    p.local_ai[1] = 0.0;
    // `:57953-57996` — the owner's first tick: tileCollide drops for the
    // tick (the tile walk below skips it).
    if p.owner == local_owner && p.ai[0] == 0.0 {
        p.tile_collide = false;
        if channel && p.kind != ASH_BALL_FALLING {
            // `:57956-57990` — the channel aim-steer: `localAI[1] = -1`,
            // the mouse-world delta capped at speed 12 (`num14`). The
            // gravDir −1 mirror folds positive (no gravity potion, the
            // pool convention); the `netUpdate` writes skip (no MP layer).
            // A `None` aim folds to the block's own centre (the zero-delta
            // arm — the pass always supplies the mouse point when a
            // player exists).
            p.local_ai[1] = -1.0;
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            let mut delta = aim.unwrap_or(center) - center;
            let len = delta.length();
            if len > 12.0 {
                delta *= 12.0 / len;
            }
            p.vel = delta;
        } else {
            // `:57991-57995` — the fall arm (`netUpdate` skipped).
            p.ai[0] = 1.0;
        }
    }
    // `:57997-58037` — the gravity ladder.
    if p.kind == MUD_BALL_PLAYER {
        // `:57997-58004` — the 1081's own age: from 20, +0.3 fall and the
        // 2% X damp.
        p.ai[0] += 1.0;
        if p.ai[0] >= 20.0 {
            p.vel.y += 0.3;
            p.vel.x *= 0.98;
        }
    } else if p.ai[0] == 1.0 {
        if matches!(p.kind, 42 | 65 | 68 | 354) {
            // `:58008-58016` — the sandgun balls fly straight for 60
            // ticks (`ai[1]` counts to the cap), then fall at 0.2.
            p.ai[1] += 1.0;
            if p.ai[1] >= 60.0 {
                p.ai[1] = 60.0;
                p.vel.y += 0.2;
            }
        } else {
            // `:58017-58020` — the tile-fall gravity.
            p.vel.y += 0.41;
        }
    } else if p.ai[0] == 2.0 {
        // `:58022-58037` — the settle mode: 0.2 gravity, the X damp
        // toward 0 in 0.04 steps.
        p.vel.y += 0.2;
        if p.vel.x < -0.04 {
            p.vel.x += 0.04;
        } else if p.vel.x > 0.04 {
            p.vel.x -= 0.04;
        } else {
            p.vel.x = 0.0;
        }
    }
    // `:58038-58072` — the owner's tile walk (the shared helper) on the live
    // pass stream (A04-0083: its KillTile/SlopeTile draws stay on the stream).
    ai010_owner_tile_walk(p, world, local_owner, rng);
    // `:58092-58099` — the spin and the 10 px/tick fall cap (the non-debris
    // arm; the trio's frame-based spin stays in `ai_dungeon_debris`).
    p.rot += 0.1;
    if p.vel.y > 10.0 {
        p.vel.y = 10.0;
    }
    // `HandleMovement` (`:17592-17610`) + `UpdatePosition` (`:20445`).
    if !p.tile_collide {
        // The first-tick free move (the owner latch dropped tileCollide).
        // `UpdatePosition` `:20460-20467`: wet integrates the `:16775`
        // pre-AI capture, dry the post-AI velocity.
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    let last = p.vel;
    // `:17478` + `:17544-17547` — flag6 defaults true; the
    // FallingBlockDoesNotFallThroughPlatforms set drops it (these blocks
    // stop ON platforms). The `decidesManualFallThrough` override
    // (`:17583-17586`) is unset for every served row.
    let flag6 = !FALLING_BLOCK_NO_PLATFORM_FALL.contains(&p.kind);
    let tc = crate::collision::tile_collision(
        world,
        [p.pos.x, p.pos.y],
        [p.vel.x, p.vel.y],
        p.w,
        p.h,
        flag6,
        flag6,
    );
    p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
    if COIN_PILE_KINDS.contains(&p.kind) {
        // `:17598-17602` — the coin piles also stop on the falling-tile
        // kinds, even actuated (`TileID.Sets.Falling`).
        let v = crate::collision::any_collision_with_specific_tiles(
            world,
            [p.pos.x, p.pos.y],
            [p.vel.x, p.vel.y],
            p.w,
            p.h,
            tr_core::falling::is_falling_kind,
            true,
        );
        p.vel = Vec2::new(v[0], v[1]);
    }
    if p.vel != last {
        // `HandleMovement`'s `flag` block, in the C#'s own order: the 484
        // rolling-cactus cut (`:17910-17947`) runs on EVERY blocked move FIRST (no
        // call-site rand), THEN the tile-cut `Next(3)` (`:17948` — the
        // FIRST `&&` operand, consumed regardless of the trailing gates,
        // the ai026_c precedent), THEN the cracked-brick cut
        // (`:17948-17985`) on the `== 0` roll. W4-d1 retire: the cut
        // BODIES are ported now (the shared `cut_tiles_in_flight_box`
        // walk — the box is `position + velocity`, pre-integration, the
        // C#'s HandleMovement-before-UpdatePosition shape).
        cut_tiles_in_flight_box_falling(p, world, local_owner, rng, false);
        let cut_roll = rng.next_range(0, 3);
        if cut_roll == 0 {
            cut_tiles_in_flight_box_falling(p, world, local_owner, rng, true);
        }
        if p.kind == MUD_BALL_PLAYER {
            // `:19829-19847` — the 1081's blocked arm.
            if last.y != p.vel.y && last.y > 0.0 {
                // `:19831-19835` — a Y-block while falling: one last step
                // into the tile and the kill. The step lands on the
                // collision-corrected velocity (`:17609`) — the position
                // the C# `Kill()` → `Kill_ExplodeTiles` places from
                // (`:19834` → `:77258-77262`, `:77389-77390`); the
                // post-death `UpdatePosition` step (`:19858`) follows the
                // placement and is unobservable in the port (module doc).
                p.pos += p.vel;
                kill(p);
                return;
            }
            // `:19836-19847` — any other block: a negative vy zeroes, the
            // `localAI[0]` one-shot latch plays the Dig cue
            // (`PlaySound(0)` — the id-0 drain arm).
            if p.vel.y < 0.0 {
                p.vel.y = 0.0;
            }
            if p.local_ai[0] == 0.0 {
                p.local_ai[0] = 1.0;
                p.wants_sound = Some((0, 0, p.pos.x, p.pos.y, 0.0, 1.0));
            }
        } else {
            // `:19849-19853` — the blocked-move default: one last step
            // into the tile and the kill. As in the 1081 arm this is the
            // C# `Kill()`'s placement position (the falling kinds place in
            // `Kill_ExplodeTiles` `:77387`, before the post-death
            // `UpdatePosition` step — module doc).
            p.pos += p.vel;
            kill(p);
            return;
        }
    }
    // `UpdatePosition` (`:20445`) — the free integrate (the wet branch
    // folds dry, module doc).
    p.pos += p.vel;
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`,
/// c18146) — the `projectile_ai_style86.rs::new_dust_draws` shape for the
/// `AI_010` dust-gate bodies. `Width`/`Height` clamp to >= 5 (`:160-169`);
/// none of the gate dust types (0/9/11/14/19/32/36/38/51/53/149) hits the
/// per-type tweak arms (`:201-259`), `ChildSafety` is disabled, and the
/// pool-pressure band rolls (`:121-155`) stay the documented pool
/// assumption (on-screen cull assumed, as in the sibling helpers).
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `:177` position.X
    let _ = rng.next_max(h - 4); // `:178` position.Y
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
}

/// `HandleMovement`'s two tile-cut blocks (`Projectile.cs:17910-17947`
/// the 484 rolling-cactus block, `:17948-17985` the cracked-brick block — the
/// second-copy helper rule: one walk, the kind test is the parameter).
/// W4-d1 retire — the cutting layer's falling-block slice. W4-d1 SEAL:
/// the 491 FlyingKnife's blocked move shares the walk (its `CanCutTiles`
/// passes — aiStyle 9 is not on the refusal list, the 491 not on the type
/// list — and `friendly || hostile` holds; the coin-pile fold is a no-op
/// for it).
///
/// The gate (both blocks): `owner == Main.myPlayer && CanCutTiles() &&
/// (friendly || hostile) && damage > 0`. `CanCutTiles` (`:15323-15334`)
/// passes every served kind (aiStyle 10 is not on the style refusal list,
/// no served kind is on the type list); `friendly || hostile` holds for
/// every served kind EXCEPT the coin piles (stock both-false — the arm
/// holds `friendly = false`, the rows touch neither flag); `damage > 0`
/// excludes the zero-damage snow variants' falls (`GetSandfallProjData`'s
/// 330-333 dmg 0 — the coin piles again). `GetTileCutIgnorance(false,
/// trap)` (`Player.cs:44632-44644`): `trap` is false for every served row
/// and `dontHurtNature` has no ported granter (the `bug_net` precedent) —
/// the ignore set is `TileCutIgnore.None` (all-false).
///
/// The box (`:17912-17931`): `(int)(pos + vel - 1) / 16` ..
/// `(int)((pos + size + vel + 1) / 16) + 1`, clamped to `[0, maxTiles]`
/// — the position + velocity box BEFORE the integration (HandleMovement
/// runs ahead of `UpdatePosition` `:20445`). Each matching cell through
/// `WorldGen.CanCutTile` (`:86828-86839`, the port's
/// `tileobject::can_cut_tile` — the context does not reach the body) and
/// `WorldGen.KillTile` (the port's full `kill_tile` on the caller's live
/// stream — the C# runs it on `Main.rand` inside the projectile tick — the
/// `netMode` sends are MP-only); the `TileKill` record parks on the slot's
/// `wants_cut_kill_drops` (c18761/c18762 — the pool forwards it to
/// `pending_cut_kills`, resolved by `resolve_projectile_cut_kills` so the cut
/// tiles' drops are not lost). The cracked block's `Next(3)` is the caller's
/// (the first `&&` operand, drawn on every blocked move).
pub(crate) fn cut_tiles_in_flight_box(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
    cracked: bool,
) {
    cut_tiles_in_flight_box_inner(p, world, local_owner, rng, cracked, false);
}

/// The aiStyle-10 falling-block cut scan: the same walk as
/// [`cut_tiles_in_flight_box`], plus each C# `WorldGen.KillTile(i, j)`'s
/// `KillTile_PlaySounds` / `KillTile_MakeTileDust` draws in source order
/// (`Projectile.cs:17955`/`:17993`; `WorldGen.cs:64184-64192`,
/// `:64328-64332`, `:67064-67212`, `:67256-67259`) and its prepitched cue.
pub(crate) fn cut_tiles_in_flight_box_falling(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
    cracked: bool,
) {
    cut_tiles_in_flight_box_inner(p, world, local_owner, rng, cracked, true);
}

fn cut_tile_kill_audio(
    p: &mut Projectile,
    tile: &tr_core::tile::Tile,
    x: i32,
    y: i32,
    rng: &mut dyn DropRng,
) {
    let px = x as f32 * 16.0;
    let py = y as f32 * 16.0;
    match tile.kind {
        484 => {
            // `WorldGen.KillTile_PlaySounds` (`WorldGen.cs:67182-67185`) ->
            // `SoundEngine.PlaySound(0, i*16, j*16)`: case 0's variation
            // `Next(3)` then pitch `Next(-10, 11)` (`LegacySoundPlayer.cs:442-450`).
            let variation = rng.next_range(0, 3);
            let pitch = rng.next_range(-10, 11);
            p.wants_sounds_prepitched
                .push((0, 0, px, py, 0.0, 1.0, variation, pitch));
        }
        481..=483 => {
            // `WorldGen.cs:67132-67135` -> `SoundID.Item127` (case 2 default
            // pitch `Next(-6, 7)`, `LegacySoundPlayer.cs:632`) runs BEFORE the
            // 3x `KillTile_MakeTileDust` (`WorldGen.cs:67256-67259`, `:64328-64332`);
            // dust 275 spends `Dust.NewDust`'s six `Main.rand` draws
            // (`Dust.cs:177-197`) on a 16x16 tile box.
            let pitch = rng.next_range(-6, 7);
            p.wants_sounds_prepitched
                .push((2, 127, px, py, 0.0, 1.0, pitch, 0));
            for _ in 0..3 {
                let _ = rng.next_range(0, 12);
                let _ = rng.next_range(0, 12);
                let _ = rng.next_range(-20, 21);
                let _ = rng.next_range(-20, 21);
                let _ = rng.next_range(0, 3);
                let _ = rng.next_range(-20, 21);
            }
        }
        _ => {}
    }
}

fn cut_tiles_in_flight_box_inner(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
    cracked: bool,
    port_audio: bool,
) {
    // The shared gate: the C# predicate `owner == Main.myPlayer &&
    // CanCutTiles() && (friendly || hostile) && damage > 0` (`:17926`/
    // `:17964`). `CanCutTiles` passes every served kind (the module doc's
    // fold); `(friendly || hostile)` reads the flags directly (c18767: the
    // coin piles hold both false, the falling arm stamps `friendly` in
    // `step`, the 491 defaults friendly, and the FTW tombstone carries both
    // true from DropTombstone `:1295-1299`).
    if p.owner != local_owner || !(p.friendly || p.hostile) || p.damage <= 0 {
        return;
    }
    let x0 = ((p.pos.x + p.vel.x - 1.0) as i32 / 16).max(0);
    let x1 = (((p.pos.x + p.w + p.vel.x + 1.0) as i32) / 16 + 1).min(world.width);
    let y0 = ((p.pos.y + p.vel.y - 1.0) as i32 / 16).max(0);
    let y1 = (((p.pos.y + p.h + p.vel.y + 1.0) as i32) / 16 + 1).min(world.height);
    for tx in x0..x1 {
        for ty in y0..y1 {
            let Some(t) = world.tile(tx, ty).copied() else {
                continue;
            };
            let matches_kind = if cracked {
                tr_core::tiledata::SET_CRACKED_BRICKS.has(t.kind)
            } else {
                t.kind == 484
            };
            if matches_kind && tr_core::tileobject::can_cut_tile(world, tx, ty) {
                if port_audio {
                    cut_tile_kill_audio(p, &t, tx, ty, rng);
                }
                // c18761/c18762 — the C# `WorldGen.KillTile(i, j)` spawns the
                // cut tile's drops inline on the live `Main.rand`; thread the
                // caller's stream and park the record on the slot's queue.
                // A04-0155 — the 481-483 cascade (`WorldGen.cs:64418-64466`):
                // every triggered neighbour's `KillTile(nx, ny)` runs its own
                // `KillTile_PlaySounds` + 3× `KillTile_MakeTileDust` at the
                // child's entry, interleaved with the chain's `genRand.Next`
                // rolls; the core cascade hook emits them inline on the same
                // stream (the `projectile_ai_boulder` `cut_tile_kill` shape).
                // The non-falling `cut_tiles_in_flight_box` callers keep the
                // plain kill (their audio is the cut layer's recorded skip).
                let kill = if let Some(ur) = rng.as_unified_random() {
                    if port_audio && cracked {
                        let mut hook = |_: &World,
                                        ur: &mut tr_core::UnifiedRandom,
                                        nx: i32,
                                        ny: i32,
                                        nt: &tr_core::tile::Tile| {
                            let dr: &mut dyn DropRng = ur;
                            cut_tile_kill_audio(p, nt, nx, ny, dr);
                        };
                        tr_core::edit::kill_tile_with_cascade_hook(
                            world, tx, ty, false, ur, &mut hook,
                        )
                    } else {
                        tr_core::edit::kill_tile(world, tx, ty, false, ur)
                    }
                } else {
                    tr_core::edit::kill_tile_legacy(world, tx, ty, false)
                };
                if let Some(kill) = kill {
                    p.wants_cut_kill_drops.push(kill);
                }
            }
        }
    }
}

/// `WorldGen.SolidTile3(i, j)` (`WorldGen.cs:70465-70485`): in-world
/// (fluff 1) + `nactive() && tileSolid && !tileSolidTop`. An out-of-world
/// probe reads false (the C#'s `InWorld` guard).
fn solid_tile3(world: &World, x: i32, y: i32) -> bool {
    if x < 1 || y < 1 || x >= world.width - 1 || y >= world.height - 1 {
        return false;
    }
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && t.flags & tr_core::tile::FLAG_INACTIVE == 0
            && tr_core::tiledata::TILE_SOLID.has(t.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
    })
}

/// `Kill_ExplodeTiles`'s aiStyle-10 death placement
/// (`Projectile.cs:77387-77570`): the centre-cell tile place + the item
/// drop when the cell refuses. Returns `(drop, place_cue, flatten_cue)` —
/// `drop` is the `Item.RequestNewItem` intent `(item, x, y)` (the pool
/// parks it on `pending_block_drops`, the pass drains it on the
/// `UpdateItems` stream); `place_cue` is the successful forced
/// placement's `PlaceTile` tail sound `(cue, tx, ty)` (`:60263-60282`, the
/// pool queues it on the sound intent); `flatten_cue` is the
/// `WorldGen.SlopeTile` Dig 0 cue `(cue, tx, ty + 1)` for the below-tile
/// flatten tail (`Projectile.cs:79290` -> `WorldGen.cs:82291`, queued
/// AFTER `place_cue`). `player` is the local player (`Main.player[k]`)
/// for the `slope == 0` flatten lift (`WorldGen.cs:82294-82305`). The
/// owner gate is the caller's (`:77267`); the `!noDropItem` gate
/// (`:77367`) folds true (the stock false, no served row sets it).
/// `WorldGen.PlaceTile` / `WorldGen.SlopeTile`'s `SoundEngine.PlaySound(int, ...)`
/// draws on the caller's live stream: case 0 Dig spends `Next(3)` + `Next(-10, 11)`
/// (`LegacySoundPlayer.cs:440-452`), case 2 style plays one `Next(-6, 7)`
/// (`:632`), case 18 Coins draws nothing (`:865-869`).
fn place_sound_draws(cue: tr_core::edit::SoundCue, rng: &mut dyn DropRng) -> (i32, i32) {
    match cue.0 {
        0 => (rng.next_range(0, 3), rng.next_range(-10, 11)),
        2 => (rng.next_range(-6, 7), 0),
        _ => (0, 0),
    }
}

pub(crate) fn death_place(
    p: &Projectile,
    world: &mut World,
    player: Option<&mut crate::player::Player>,
    rng: &mut dyn DropRng,
) -> (
    Option<(u16, f32, f32)>,
    Vec<(u16, i32, f32, f32, f32, f32, i32, i32)>,
) {
    // `:77389-77392` — the centre cell, the default (tile 0, item 2): the
    // DirtBall 17 has NO map entry, so it places dirt and drops the dirt
    // block item — verbatim. `tile` is the C# `num17` (`-1` = no placement);
    // `item` is `num18`.
    let mut tx = (p.pos.x + (p.w as i32 / 2) as f32) as i32 / 16;
    let mut ty = (p.pos.y + (p.h as i32 / 2) as f32) as i32 / 16;
    let (mut tile, mut item): (i32, u16) = (0, 2);
    // `:77398-77491` — the per-kind place map (the 109's 147/0 entry is
    // `:79132-79136`).
    match p.kind {
        SNOW_BALL_HOSTILE => {
            tile = 147;
            item = 0;
        }
        SAND_BALL_FALLING => {
            tile = 53;
            item = if p.ai[0] == 2.0 { 0 } else { 169 };
        }
        42 => {
            tile = 53;
            item = 0;
        }
        EBONSAND_BALL_FALLING => {
            tile = 112;
            item = 370;
        }
        65 => {
            tile = 112;
            item = 0;
        }
        PEARLSAND_BALL_FALLING => {
            tile = 116;
            item = 408;
        }
        68 => {
            tile = 116;
            item = 0;
        }
        SILT_BALL_FALLING => {
            tile = 123;
            item = 424;
        }
        MUD_BALL_FALLING => {
            tile = 59;
            item = 0;
        }
        MUD_BALL_PLAYER => {
            tile = 59;
            item = 176;
        }
        ASH_BALL_FALLING => {
            tile = 57;
            item = 0;
        }
        SLUSH_BALL_FALLING => {
            tile = 224;
            item = 1103;
        }
        CRIMSAND_BALL_FALLING => {
            tile = 234;
            item = 1246;
        }
        354 => {
            tile = 234;
            item = 0;
        }
        411 => {
            tile = 330;
            item = 71;
        }
        412 => {
            tile = 331;
            item = 72;
        }
        413 => {
            tile = 332;
            item = 73;
        }
        414 => {
            tile = 333;
            item = 74;
        }
        SHELL_PILE_FALLING => {
            tile = 495;
            item = 4090;
        }
        _ => {}
    }
    // `:77492-77502` — the 1081's side-slide probe: no solid below → slide
    // onto a solid diagonal whose own cell is free.
    if p.kind == MUD_BALL_PLAYER && !solid_tile3(world, tx, ty + 1) {
        let left_free = world.tile(tx - 1, ty).is_some_and(|t| !t.active());
        let right_free = world.tile(tx + 1, ty).is_some_and(|t| !t.active());
        if solid_tile3(world, tx - 1, ty + 1) && left_free {
            tx -= 1;
        } else if solid_tile3(world, tx + 1, ty + 1) && right_free {
            tx += 1;
        }
    }
    // `:79242-79250` — the 109 far-player branch: when the closest player's
    // centre is farther than `Main.MaxWorldViewSize.X * 0.75` (1440 px) the
    // snow block is not placed (`num17 = -1`) and item 593 drops at Center.
    if p.kind == SNOW_BALL_HOSTILE {
        if let Some(pl) = player.as_deref() {
            let (px, py) = pl.center();
            let d = Vec2::new(
                p.pos.x + p.w * 0.5 - px,
                p.pos.y + p.h * 0.5 - py,
            )
            .length();
            if d > tr_render::MAX_WORLD_VIEW_SIZE.0 as f32 * 0.75 {
                tile = -1;
                item = 593;
            }
        }
    }
    // `:77512` — the half-brick up-shift: an active (nactive) half brick
    // under a downward-dominant fall lifts the placement one row. The
    // out-of-world read folds false (the C# would throw; the out-of-world
    // guard kills the slot first).
    let half_brick_shift = world.tile(tx, ty).is_some_and(|t| {
        t.active()
            && t.flags & tr_core::tile::FLAG_INACTIVE == 0
            && t.half_brick()
    }) && p.vel.y > 0.0
        && p.vel.y.abs() > p.vel.x.abs();
    if half_brick_shift {
        ty -= 1;
    }
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:77516` — the free-cell placement gate (`num17 >= 0` in the C#; the
    // 109's far-player arm sets it to -1 so it falls through to the drop).
    if tile >= 0 && world.tile(tx, ty).is_some_and(|t| !t.active()) {
        let mut skip_place = false;
        // `:77520-77542` — the below-tile refusal: the planter box 314,
        // the corruption/crimson sand converters 421/422 (the 31's item
        // re-arms to the sand block 169), or `BlockBelowMakesSandFall`.
        if ty < world.height - 2 {
            if let Some(below) = world.tile(tx, ty + 1) {
                if below.active() {
                    if below.kind == 314 {
                        skip_place = true;
                    }
                    if below.kind == 421 || below.kind == 422 {
                        if p.kind == SAND_BALL_FALLING {
                            item = 169;
                        }
                        skip_place = true;
                    }
                    if tr_core::falling::block_below_makes_sand_fall(world, tx, ty) {
                        skip_place = true;
                    }
                }
            }
        }
        let mut placed = false;
        let mut cues: Vec<(u16, i32, f32, f32, f32, f32, i32, i32)> = Vec::new();
        if !skip_place {
            // `:77545` — `WorldGen.PlaceTile(..., mute: false, forced:
            // true)`. W4-d1 retire: the forced flag's exact bypass set is
            // censused + ported (`tr_core::edit::place_tile_forced` — the
            // EmptyTile overlap scan AND the port's wall-unbreakable
            // refusal both bypassed; the served kinds match none of the
            // grass/moss/liquid/drip gates, `WorldGen.cs:59342-60295`).
            placed = tr_core::edit::place_tile_forced(world, tx, ty, tile as u16);
            if placed {
                // `:60263-60282` — the `mute: false` tail switch rides the
                // `place_tile_sound` table: 330-333 → the legacy Coins 18,
                // every other served kind → the Dig 0. The int-overload
                // draws run on the live `UpdateProjectiles` stream here; the
                // prepitched cue rides the pool's drain.
                let cue = tr_core::edit::place_tile_sound(tile as u16);
                let (roll1, roll2) = place_sound_draws(cue, rng);
                cues.push((
                    cue.0,
                    i32::from(cue.1),
                    tx as f32 * 16.0,
                    ty as f32 * 16.0,
                    0.0,
                    1.0,
                    roll1,
                    roll2,
                ));
            }
        }
        // `:77547-77556` — the placement stood: flatten a half-brick /
        // slope below (`WorldGen.SlopeTile(num15, num16 + 1)`,
        // 1.4.6.2 `Projectile.cs:79288-79295` — the same `CanPoundTile`
        // gate, `WorldGen.cs:82279`); the C#'s `NetMessage` send is MP-only.
        let stood = world
            .tile(tx, ty)
            .is_some_and(|t| t.active() && t.kind == tile as u16);
        if !skip_place && stood {
            if let Some(below) = world.tile(tx, ty + 1) {
                if below.half_brick() || below.slope() != 0 {
                    if tr_core::edit::can_pound_tile(world, tx, ty + 1, false, |_, _| false) {
                        if let Some(t) = world.tile_mut(tx, ty + 1) {
                            t.flags &= !tr_core::tile::FLAG_HALF_BRICK;
                            t.set_slope(0);
                        }
                        // `WorldGen.cs:82291` — the `SlopeTile` Dig 0 cue at
                        // `(i*16, j*16)` AFTER the `PlaceTile` `mute: false`
                        // tail cue (`Projectile.cs:79284` -> `:79290`); the
                        // Dig draws run here and the prepitched cue follows
                        // the place cue.
                        let (roll1, roll2) =
                            place_sound_draws((0u16, 0u16), rng);
                        cues.push((
                            0,
                            0,
                            tx as f32 * 16.0,
                            (ty + 1) as f32 * 16.0,
                            0.0,
                            1.0,
                            roll1,
                            roll2,
                        ));
                        // `WorldGen.cs:82292` — `SquareTileFrame(i, j)`: the
                        // 3×3 reframe (the legacy genRand stand-in: this
                        // helper carries no live `Main.rand` stream). The
                        // `KillTile(fail, effectOnly)` dust (`:82289`) stays
                        // the documented dust-skip.
                        let _ = tr_core::edit::square_tile_frame_default_legacy(
                            world,
                            tx,
                            ty + 1,
                        );
                        // `WorldGen.cs:82294-82305` — slope == 0: lift every
                        // living player intersecting the cell's 16×16 box.
                        if let Some(pl) = player {
                            let rect_x = tx as f32 * 16.0;
                            let rect_y = (ty + 1) as f32 * 16.0;
                            if !pl.dead
                                && pl.x + crate::player::WIDTH > rect_x
                                && pl.x < rect_x + 16.0
                                && pl.y + pl.height > rect_y
                                && pl.y < rect_y + 16.0
                            {
                                pl.gfx_off_y += pl.y + pl.height - rect_y;
                                pl.y = rect_y - pl.height;
                            }
                        }
                    }
                }
            }
        } else if !placed && item > 0 {
            // `:77562-77565` — the refused placement drops the item at
            // `Center + (0, -2)`.
            return (Some((item, center.x, center.y - 2.0)), cues);
        }
        (None, cues)
    } else if item > 0 {
        // `:77567-77570` — the occupied cell drops the item at `Center`.
        (Some((item, center.x, center.y)), Vec::new())
    } else {
        (None, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::loot::DropRng;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// Scripted `DropRng` (the `projectile.rs` `Script` shape): records every
    /// `(min, max)` draw, replays the roll list, exhausted reads `max - 1`.
    struct Script {
        rolls: Vec<i32>,
        draws: Vec<(i32, i32)>,
    }

    impl Script {
        fn with_rolls(rolls: &[i32]) -> Self {
            Self { rolls: rolls.to_vec(), draws: Vec::new() }
        }
    }

    impl DropRng for Script {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            if self.rolls.is_empty() { max - 1 } else { self.rolls.remove(0) }
        }
        fn next_float(&mut self) -> f32 { 0.5 }
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn walker(x: f32, y: f32) -> Projectile {
        Projectile {
            owner: 0,
            tile_collide: true,
            pos: Vec2::new(x, y),
            w: 10.0,
            h: 10.0,
            ..Default::default()
        }
    }

    /// `Dust.NewDust(new Vector2(i*16, j*16), 16, 16, dust)`
    /// (`Dust.cs:177-197`): the six default draws.
    const DUST: [(i32, i32); 6] =
        [(0, 12), (0, 12), (-20, 21), (-20, 21), (0, 3), (-20, 21)];

    /// A04-0083 — the breakable `WorldGen.KillTile` arm of the AI_010 owner
    /// tile walk (`Projectile.cs:59030`): `KillTile_PlaySounds(fail=false)`
    /// draws the Dig variation `Next(3)` + pitch `Next(-10, 11)`
    /// (`WorldGen.cs:67182-67185`, `LegacySoundPlayer.cs:440-450`), the dust
    /// loop spends 10 `Dust.NewDust` bodies' six draws each
    /// (`WorldGen.cs:67235-67243`, `Dust.cs:177-197`) on the caller's stream,
    /// the tile dies, the prepitched cue is queued and the `TileKill` drop
    /// record is parked on `wants_cut_kill_drops`.
    #[test]
    fn a04_0083_owner_tile_walk_kill_spends_sound_and_dust_draws() {
        let mut w = World::new("a04_0083_kill".into(), 128, 128);
        put(&mut w, 10, 10, 185);
        let mut p = walker(160.0, 160.0);
        let mut rng = Script::with_rolls(&[]);
        ai010_owner_tile_walk(&mut p, &mut w, 0, &mut rng);
        assert!(!w.tile(10, 10).unwrap().active(), "the pile is killed (`:59030`)");
        assert_eq!(p.wants_cut_kill_drops.len(), 1, "the KillTile record is kept");
        assert_eq!(p.wants_cut_kill_drops[0].kind, 185);
        assert_eq!(
            p.wants_sounds_prepitched,
            vec![(0, 0, 160.0, 160.0, 0.0, 1.0, 2, 10)],
            "the Dig cue: variation Next(3)=2, pitch Next(-10,11)=10"
        );
        let mut want = vec![(0, 3), (-10, 11)];
        for _ in 0..10 {
            want.extend(DUST);
        }
        assert_eq!(rng.draws, want, "Dig draws then 10 dust bodies");
    }

    /// A04-0083 — the `WorldGen.SlopeTile` arm (`Projectile.cs:59036-59043`,
    /// `WorldGen.cs:82277-82292`): a flattenable top slope (stone 1) clears
    /// the slope, runs `KillTile(fail: true, effectOnly: true)`'s 3-body dust
    /// loop (`:67235-67243`, default fail amount 3), then `PlaySound(0)`
    /// (`Next(3)` + `Next(-10, 11)`) and the `SquareTileFrame` tail; the
    /// slope==0 lift cell is queued.
    #[test]
    fn a04_0083_owner_tile_walk_slope_flatten_spends_dust_and_dig_draws() {
        let mut w = World::new("a04_0083_slope".into(), 128, 128);
        put(&mut w, 10, 10, 1);
        let i1010 = w.index(10, 10);
        w.tiles[i1010].set_slope(1);
        let mut p = walker(160.0, 160.0);
        let mut rng = Script::with_rolls(&[]);
        ai010_owner_tile_walk(&mut p, &mut w, 0, &mut rng);
        let t = *w.tile(10, 10).unwrap();
        assert!(t.active() && t.slope() == 0, "the top slope flattens");
        assert_eq!(
            p.wants_flatten_lift_cells,
            vec![(10, 10)],
            "the slope==0 lift cell"
        );
        assert_eq!(
            p.wants_sounds_prepitched,
            vec![(0, 0, 160.0, 160.0, 0.0, 1.0, 2, 10)],
            "the SlopeTile Dig 0 cue"
        );
        let mut want: Vec<(i32, i32)> = Vec::new();
        for _ in 0..3 {
            want.extend(DUST);
        }
        want.extend([(0, 3), (-10, 11)]);
        assert_eq!(rng.draws, want, "3 fail dust bodies then the Dig draws");
    }

    /// A04-0155 — the cracked dungeon brick (481-483) cut cascade
    /// (`WorldGen.cs:64418-64466`): each triggered neighbour's `KillTile(nx,
    /// ny)` runs its own `KillTile_PlaySounds` (Item127 pitch `Next(-6, 7)`)
    /// and 3× `KillTile_MakeTileDust` (three six-draw bodies) at the child's
    /// entry — the core cascade hook emits the nested cell's prepitched cue on
    /// the caller's `UnifiedRandom` stream (`kill_tile_with_cascade_hook`).
    #[test]
    fn a04_0155_cracked_brick_cascade_spends_nested_cell_audio_and_dust() {
        // A live `UnifiedRandom`-backed `DropRng` (the production shape: the
        // live `UpdateProjectiles` stream returns `Some(self)`).
        struct UrRng {
            ur: tr_core::UnifiedRandom,
            draws: Vec<(i32, i32)>,
        }
        impl DropRng for UrRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.draws.push((min, max));
                self.ur.next_range(min, max)
            }
            fn next_float(&mut self) -> f32 {
                self.ur.next_float()
            }
            fn as_unified_random(&mut self) -> Option<&mut tr_core::UnifiedRandom> {
                Some(&mut self.ur)
            }
        }
        // The parent's inline census is 19 draws (pitch + 3 dust bodies);
        // pick the first seed whose first cascade roll `Next(6)` is 0 so the
        // neighbour at (11, 10) triggers.
        let mut seed = 0i32;
        loop {
            let mut u = tr_core::UnifiedRandom::new(seed);
            let _ = u.next_range(-6, 7);
            for _ in 0..3 {
                for &(lo, hi) in &DUST {
                    let _ = u.next_range(lo, hi);
                }
            }
            if u.next_range(0, 6) == 0 {
                break;
            }
            seed += 1;
        }
        let mut w = World::new("a04_0155".into(), 128, 128);
        put(&mut w, 10, 10, 481);
        put(&mut w, 11, 10, 482);
        let mut p = Projectile {
            owner: 0,
            friendly: true,
            damage: 10,
            pos: Vec2::new(160.0, 160.0),
            w: 16.0,
            h: 10.0,
            ..Default::default()
        };
        let mut rng = UrRng { ur: tr_core::UnifiedRandom::new(seed), draws: Vec::new() };
        cut_tiles_in_flight_box_falling(&mut p, &mut w, 0, &mut rng, true);
        assert!(!w.tile(10, 10).unwrap().active(), "the parent 481 is cut");
        assert!(!w.tile(11, 10).unwrap().active(), "the cascaded 482 is cut");
        let mut parent_want = vec![(-6, 7)];
        for _ in 0..3 {
            parent_want.extend(DUST);
        }
        assert_eq!(
            rng.draws, parent_want,
            "the parent cell's inline census: pitch then 3 dust bodies"
        );
        let cues = &p.wants_sounds_prepitched;
        assert_eq!(cues.len(), 2, "parent + cascaded neighbour queue the Item127 cue");
        for (cue, &(px, py)) in cues.iter().zip(&[(160.0f32, 160.0f32), (176.0, 160.0)]) {
            assert_eq!((cue.0, cue.1), (2, 127), "SoundID.Item127 (`WorldGen.cs:67132-67135`)");
            assert_eq!((cue.2, cue.3), (px, py), "the cell origin");
        }
    }
}