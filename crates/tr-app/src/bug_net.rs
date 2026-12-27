//! The bug net (S1-P-i36): `Player.ItemCheck`'s net arm — the swung-item
//! catch rectangle, the catchable-NPC list, the critter→item conversion, the
//! golden/lavaproof variants' tile cut, and the captured-critter release.
//!
//! C# chain (decompiled 1.4.6.2):
//! * `Player.cs:44063-44105` — the melee-hitbox block admits the three nets
//!   (1991 Bug Net, 3183 Golden Bug Net, 4821 Fireproof Bug Net) even though
//!   their `damage` is −1 (`:44063`); `ItemCheck_CatchCritters` runs for the
//!   local player (`:44070-44074`), the golden/fireproof pair additionally
//!   cuts tiles with `cutExtraTiles: true` (`:44075-44080`), and the
//!   `damage > 0` gate (`:44081`) keeps the nets OUT of `MeleeHitNPCs`.
//! * `Player.ItemCheck_GetMeleeHitbox` (`Player.cs:45571-45662`) over the
//!   useStyle-1 `itemLocation` thirds (`Player.cs:51423-51560`) — the catch
//!   radius is the swung item's frame rectangle, NOT a cursor circle.
//! * `Player.ItemCheck_CatchCritters` (`Player.cs:45170-45203`) — per-NPC
//!   verdicts in slot order; the plain net burns on lava bait
//!   (`ItemID.Sets.IsLavaBait`, `ItemID.cs:1078`), the 583/584/585
//!   firefly family refuses `ai[2] > 1` (a released, still-glowing critter).
//! * `NPC.CatchNPC` (`NPC.cs:80863-80899`) — the conversion: client `70`,
//!   mystic frog 687 teleport, statue poof, else `Item.NewItem` of
//!   `NPC.catchItem` at the player's centre under
//!   `Item.DefaultAssignNewItemsToPlayer` (`Item.cs:41826-41829`,
//!   `:41945-41957` → `ReserveForLocalPlayer`).
//! * The `catchItem` rows: `NPC.SetDefaults` (per-type cites at
//!   [`catch_item`]); the butterfly 356 re-derives it from `ai[2]` every
//!   AI tick (`NPC.cs:45658-45661`).
//! * `Main.npcCatchable` (`Main.cs:9612-9704`) — the RELEASE whitelist
//!   (distinct from `catchItem > 0`: the bunny variants 303/337/540, the
//!   walker goldfish 230 and the mystic frog 687 carry a catch item but
//!   are not release-catchable).
//! * `Player.ItemCheck_ReleaseCritter` (`Player.cs:44486-44505`) +
//!   `NPC.ReleaseNPC` (`NPC.cs:81078-81142`) + `NPC.CanReleaseNPCs`
//!   (`NPC.cs:81042-81076`) — the makeNPC items' LMB use; the consumable
//!   stack drains on the release tick (`Player.cs:43691-43735`,
//!   `itemTime == itemTimeMax`).
//! * `NPC.SubAI_HandleTemporaryCatchableNPCPlayerInvulnerability`
//!   (`NPC.cs:91773-91796`) + the `SetDefaults` arm (`NPC.cs:17895-17899`):
//!   a wild catchable NPC is `friendly` for its first 90 ticks; a released
//!   or statue-spawned one never is.
//!
//! RNG order (the `UpdatePlayers` swap, `Main.cs:18034` — `ItemCheck` runs
//! under it): `ItemCheck_GetMeleeHitboxParticles` (`Player.cs:45520-45569`,
//! only the 1450 Drill Containment Unit / 3779 Zenith arms — neither is a
//! net) and `ItemCheck_EmitUseVisuals` (`Player.cs:45217-45518`) consume
//! ZERO draws for the nets (no type arm matches; the frostBurn/magmaStone/
//! meleeEnchant tails all gate on `sItem.melee`, false for the nets), then
//! per caught NPC in slot order the `Hurt` dodge rolls (only when a dodge
//! accessory is armed — `Player.cs:38214-38236`) and the `Item.NewItem`
//! draws (`Item.cs:41922` `Prefix(0)` — critter items are not prefixable,
//! `CanHavePrefixes` draws nothing — then the velocity pair `Item.cs:41941-41942`:
//! X = `Next(-30,31)*0.1`, Y = `Next(-40,-15)*0.1`; the port's
//! `spawn_item_drop_centre` seam draws the same pair), then the golden/fireproof tile cut's
//! `KillTile` draws (the port's `break_tile` seam, its own pinned order).
//! The release's 148 penguin variant roll (`NPC.cs:81106`, `Next(2)`) draws
//! on the same stream (the shimmer release's runs under `UpdateItems`,
//! `Main.cs:17779`, after the `ReleaseNPC` gates); on a host the conversion
//! and release run on bare `Main.rand` (`Main.cs:17170`, A09-0025/A09-0026).
//! The statue-poof/frog `Utils.PoofOfSmoke` draws
//! (`Utils.cs:1105-1120`) join it through the g61 module's
//! `poof_of_smoke` at `Center - (20,20)` (`:80855`/`:80884`) — the
//! gore/dust pools + the `UpdatePlayers` stream, W4-g61 wiring.
//!
//! W4-f6 wiring: the statue-poof/frog
//! `Utils.PoofOfSmoke` draws (`Utils.cs:1105-1120`, site 1116) now ride the
//! same stream via `world_dust::poof_of_smoke` (the gore ARGUMENT draws +
//! the 10-dust tail; the `NewGore` bodies stay d55's).
//!
//! Deviations (docs/ANALYSIS.md "The bug net (S1-P-i36)"): the
//! `Utils.PoofOfSmoke` gore BODIES are d55's lane (the argument draws are
//! consumed in order, the e2 split); the mystic frog's
//! `TryTeleportingCaughtMysticFrog` runs the shared `npc.rs`
//! `AI_AttemptToFindTeleportSpot` sampler and `NPC.Teleport(..., 13)`
//! (kind 687 is `NpcKind::BoundTownSlimeYellow`, so the arm is reachable);
//! the `WrongBugNet` immunity counter collapses onto the port's single
//! damage lane (the M4-HAZARD-1 admission); `gravDir` is the normal 1f;
//! the catch item's drop box is the port's universal 16×16 (`ItemDrop`,
//! `WorldItem.cs:138`) centred on the spawn point; the catcher reservation
//! (`Item.DefaultAssignNewItemsToPlayer`) arms the drop's `enemyGrabDelayTime`
//! and, on the host, records the hold + broadcasts the `22 ItemOwner` for
//! both the host's own swing and the remote `70`→`CatchNPC` dispatch
//! (`catch_npc_host` threads the handler's `server` through poll_net's
//! swapped-out role; `netglue.rs`). The
//! release reach gate is the `TileReachCheckSettings.Simple` rectangle
//! (c0526), the statue/frog poof broadcasts `106` on the host (c0522), the
//! release swing scales with `tileSpeed` and the census gates the use start
//! only (c0525), `NewNPC`'s For-the-Worthy roll swaps 46→614 / 62→66
//! (c0527); the statue-form explosive bunny also sets
//! `can_be_replaced_by_other_npcs` (`NPC.cs:81120`, c0528).

use glam::Vec2;
use tr_core::{TILE_PX, UnifiedRandom};

use crate::app::App;
use crate::npc::Npc;
use crate::registry;

/// One 60 Hz tick in seconds — the fixed step the swing/item timers use
/// (`world_sim::editing::ONE_TICK_SECS` is `pub(super)` there, so this
/// module carries its own copy for the release tail).
const ONE_TICK_SECS: f32 = 1.0 / 60.0;

/// The three nets' `Item.SetDefaults` rows (`Item.cs:17852-17860` (1991),
/// `:24950-24960` (3183), `:33392-33402` (4821)) plus the measured
/// `Item_<id>.xnb` frame sizes — `Item.GetDrawHitbox` (`Item.cs:41787-41824`)
/// returns the whole texture for the nets (no `Main.itemAnimations` row is
/// registered for them, `Main.cs:3847-3893`), so the frame IS the sheet.
/// Measured with the repo's LZX harness (`tools/atlas_sim.js::sheetDims`):
/// Item_1991 36×40, Item_3183 44×48, Item_4821 48×50.
pub(crate) struct NetRow {
    pub kind: u16,
    /// `Item.useTime` == `Item.useAnimation` for all three (25/18/21).
    pub use_ticks: i32,
    /// `Item.scale` — 1f / 1.15f / 0.85f. The nets are not `melee`, so
    /// `GetAdjustedItemScale` (`Player.cs:42970-42978`) applies no glove.
    pub scale: f32,
    pub frame_w: i32,
    pub frame_h: i32,
    /// `Player.cs:44075-44080` — only the golden/fireproof pair cuts tiles
    /// (`cutExtraTiles: true`).
    pub cuts_tiles: bool,
}

pub(crate) const NET_ROWS: [NetRow; 3] = [
    NetRow { kind: 1991, use_ticks: 25, scale: 1.0, frame_w: 36, frame_h: 40, cuts_tiles: false },
    NetRow { kind: 3183, use_ticks: 18, scale: 1.15, frame_w: 44, frame_h: 48, cuts_tiles: true },
    NetRow { kind: 4821, use_ticks: 21, scale: 0.85, frame_w: 48, frame_h: 50, cuts_tiles: true },
];

pub(crate) fn net_row(kind: u16) -> Option<&'static NetRow> {
    NET_ROWS.iter().find(|r| r.kind == kind)
}

pub(crate) fn is_bug_net(kind: u16) -> bool {
    net_row(kind).is_some()
}

/// `ItemID.Sets.IsLavaBait` (`ItemID.cs:1078`): the three underworld
/// critters' items — the plain net burns on them (`Player.cs:45184-45190`).
pub(crate) fn is_lava_bait(item: i32) -> bool {
    matches!(item, 4845 | 4847 | 4849)
}

/// `NPC.catchItem` — the `SetDefaults` rows, verbatim. 0 = not catchable
/// (the `SetDefaults` reset, `NPC.cs:8486`). The butterfly 356 row reads
/// `ai[2]` (the colour style): `NPC.cs:45658-45661` re-derives
/// `(short)(1994f + ai[2] - 1f)` every AI tick, so the catch converts the
/// LIVE style, not the spawn default.
pub(crate) fn catch_item(npc_type: i32, ai2: f32) -> i32 {
    match npc_type {
        // `NPC.cs:9386` — the bunny family (46 + the statue/variant
        // forms 303/337/540) all convert to the Bunny item 2019.
        46 | 303 | 337 | 540 => 2019,
        55 => 261,   // Goldfish (`NPC.cs:9500-9512`)
        230 => 261,  // the walker goldfish (`NPC.cs:11977`)
        74 => 2015,  // Bird (`NPC.cs:9800`)
        297 => 2016, // Blue Jay (`NPC.cs:9804`)
        298 => 2017, // Cardinal (`NPC.cs:9808`)
        299 => 2018, // Squirrel (`NPC.cs:12874`)
        300 => 2003, // Bunny (the `NPC.cs:12887` row)
        148 | 149 => 2205, // Penguin pair (`NPC.cs:10871`/`:10883`)
        355 => 1992, // Firefly (`NPC.cs:13557-13570`)
        // Butterfly (`NPC.cs:13583` + the per-tick `:45660` re-derive).
        356 => 1994 + ai2 as i32 - 1,
        357 => 2002, // Worm (`NPC.cs:13596`)
        358 => 2004, // Lightning Bug (`NPC.cs:13571`)
        359 => 2006, // Snail (`NPC.cs:13585`)
        360 => 2007, // (`NPC.cs:13599`)
        361 => 2121, // (`NPC.cs:13611`)
        362 | 363 => 2122, // (`NPC.cs:13623`/`:13635`)
        364 | 365 => 2123, // (`NPC.cs:13647`/`:13659`)
        // Scorpion pair (`NPC.cs:13671`): `2156 + type - 366`.
        366 | 367 => 2156 + npc_type - 366,
        374 | 375 => 2673, // (`NPC.cs:13813`/`:13832`)
        377 => 2740,       // (`NPC.cs:13822`)
        // The gold critter row 442..448 (`NPC.cs:14298-14383`).
        442..=448 => 2889 + npc_type - 442,
        // Grubby/Sluggy/Buggy 484..487 (`NPC.cs:14627`): `3191 + type - 484`.
        484..=487 => 3191 + npc_type - 484,
        538 => 3563, // (`NPC.cs:15883`)
        539 => 3564, // (`NPC.cs:15895`)
        // The 583/584/585 firefly family (`NPC.cs:16633-16643`).
        583 => 4068,
        584 => 4069,
        585 => 4070,
        592 | 593 => 4274, // (`NPC.cs:16691`/`:16704`)
        // Dragonflies 595..601 (`NPC.cs:16720-16738`): `type - 595 + 4334`.
        595..=601 => npc_type - 595 + 4334,
        602 | 603 => 4359, // (`NPC.cs:16749`/`:16761`)
        // 604/605 (`NPC.cs:16779`): `type - 604 + 4361`.
        604 | 605 => npc_type - 604 + 4361,
        606 => 4363, // (`NPC.cs:16834`)
        607 => 4373, // (`NPC.cs:16807`)
        608 | 609 => 4374, // (`NPC.cs:16819`/`:16831`)
        610 => 4375,       // (`NPC.cs:16844`)
        611 => 4395,       // Owl (`NPC.cs:16899`)
        // 612/613 (`NPC.cs:16875`): `type - 612 + 4418`.
        612 | 613 => npc_type - 612 + 4418,
        614 => 1338, // Explosive Bunny (`NPC.cs:16890`)
        // 616/617 (`NPC.cs:16916`): `type - 616 + 4464`.
        616 | 617 => npc_type - 616 + 4464,
        626 => 4480, // (`NPC.cs:17066`)
        627 => 4482, // the gold form's overwrite (`NPC.cs:17069`)
        // 639..645 (`NPC.cs:17236`): `4831 + (type - 639)`.
        639..=645 => 4831 + npc_type - 639,
        // 646..652 (`NPC.cs:17248`): `4838 + (type - 646)`.
        646..=652 => 4838 + npc_type - 646,
        653 => 4845, // Hell Butterfly (`NPC.cs:17263`) — lava bait
        654 => 4847, // (`NPC.cs:17278`) — lava bait
        655 => 4849, // (`NPC.cs:17293`) — lava bait
        661 => 4961, // (`NPC.cs:17364`)
        669 => 5132, // (`NPC.cs:17479`)
        671 => 5212, // (`NPC.cs:17551`)
        672 => 5300, // (`NPC.cs:17565`)
        673 => 5311, // (`NPC.cs:17579`)
        674 => 5312, // (`NPC.cs:17593`)
        675 => 5313, // (`NPC.cs:17607`)
        677 => 5350, // (`NPC.cs:17591`)
        687 => 2121, // Mystic Frog (`NPC.cs:17651`)
        688 => 5511, // (`NPC.cs:17665`)
        _ => 0,
    }
}

/// `Main.npcCatchable` (`Main.cs:9612-9704`) — the release whitelist.
/// NOTE the asymmetry with [`catch_item`]: 303/337/540/230/687 carry a
/// catch item but are NOT in this set (the C# lists every id explicitly;
/// the 442..=448 loop is `:9701-9704`).
pub(crate) fn npc_catchable(npc_type: i32) -> bool {
    matches!(
        npc_type,
        46 | 55
            | 74
            | 148
            | 149
            | 297
            | 298
            | 299
            | 300
            | 355
            | 356
            | 357
            | 358
            | 359
            | 360
            | 361
            | 362
            | 363
            | 364
            | 365
            | 366
            | 367
            | 374
            | 377
            | 539
            | 538
            | 671
            | 672
            | 673
            | 674
            | 675
            | 484
            | 485
            | 486
            | 487
            | 583
            | 584
            | 585
            | 592
            | 593
            | 595
            | 596
            | 597
            | 598
            | 599
            | 600
            | 601
            | 604
            | 605
            | 602
            | 603
            | 606
            | 607
            | 608
            | 609
            | 610
            | 611
            | 612
            | 613
            | 614
            | 616
            | 617
            | 626
            | 627
            | 639..=655
            | 661
            | 669
            | 677
            | 688
            | 442..=448
    )
}

/// XNA `Rectangle.Intersects` — half-open on both axes.
fn intersects(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
}

/// `Player.ItemCheck_GetMeleeHitbox` (`Player.cs:45571-45662`) for a
/// useStyle-1 net, over the generic `itemLocation` thirds
/// (`Player.cs:51423-51560` — the nets are neither `Item.claw`
/// (`Main.cs:6793-6795`: only 1827) nor `UsesBetterMeleeItemLocation`
/// (`ItemID.cs:348`: only 426)). `anim`/`max` are the integer
/// `itemAnimation`/`itemAnimationMax` tick counts; `px`/`py` the player's
/// `base.position`; `mount_offset` the C# `mountOffset`
/// (`Player.cs:43009`'s `HeightOffsetHitboxCenter`, def `:3240-3254`); `width` the player's
/// `base.width`; `dir` ±1; `gravDir` folds to 1 (no flipped gravity in
/// the port). Returns `(dontAttack, x, y, w, h)` — `dontAttack` is only
/// ever set by the useStyle-3 arm (`:45640-45644`), never for the nets.
pub(crate) fn net_swing_rect(
    row: &NetRow,
    scale: f32,
    anim: i32,
    max: i32,
    px: f32,
    py: f32,
    mount_offset: f32,
    width: f32,
    dir: i32,
) -> (bool, i32, i32, i32, i32) {
    let fw = row.frame_w as f32;
    let fh = row.frame_h as f32;
    let d = dir as f32;
    let d_anim = anim as f64;
    let d_max = max as f64;
    // The itemLocation thirds. The C# cascades run on the FRAME size; the
    // net frames (36/44/48 × 40/48/50) reach the `> 32` bands, and 4821's
    // 48-wide frame reaches the start-third `>= 48` band (`:51513-51516`).
    let (loc_x, loc_y) = if d_anim < d_max * 0.333 {
        // Swing END (`:51423-51453`): num 10 / >32:14 / >=52:24 / >=64:28 /
        // >=92:38; Y = position.Y + 24.
        let mut num = if fw > 32.0 { 14.0 } else { 10.0 };
        if fw >= 52.0 {
            num = 24.0;
        }
        if fw >= 64.0 {
            num = 28.0;
        }
        if fw >= 92.0 {
            num = 38.0;
        }
        (px + width * 0.5 + (fw * 0.5 - num) * d, py + 24.0 + mount_offset)
    } else if d_anim < d_max * 0.666 {
        // Middle third (`:51454-51505`): num2 10 / >32:18 / >=52:24 /
        // >=64:28 / >=92:38; Y num2 10 / >32:8 / >52:12 / >64:14.
        let mut num = if fw > 32.0 { 18.0 } else { 10.0 };
        if fw >= 52.0 {
            num = 24.0;
        }
        if fw >= 64.0 {
            num = 28.0;
        }
        if fw >= 92.0 {
            num = 38.0;
        }
        let num_y = if fh > 64.0 {
            14.0
        } else if fh > 52.0 {
            12.0
        } else if fh > 32.0 {
            8.0
        } else {
            10.0
        };
        (px + width * 0.5 + (fw * 0.5 - num) * d, py + num_y + mount_offset)
    } else {
        // Swing START (`:51506-51561`): num3 6 / >32:14 / >=48:18 /
        // >=52:24 / >=64:28 / >=92:38, SUBTRACTED; Y num3 10 / >32:10 /
        // >52:12 / >64:14.
        let mut num = if fw > 32.0 { 14.0 } else { 6.0 };
        if fw >= 48.0 {
            num = 18.0;
        }
        if fw >= 52.0 {
            num = 24.0;
        }
        if fw >= 64.0 {
            num = 28.0;
        }
        if fw >= 92.0 {
            num = 38.0;
        }
        let num_y = if fh > 64.0 {
            14.0
        } else if fh > 52.0 {
            12.0
        } else {
            10.0
        };
        (px + width * 0.5 - (fw * 0.5 - num) * d, py + num_y + mount_offset)
    };
    // `:45574`/`:45598`: the rect anchors at the TRUNCATED itemLocation,
    // sized by the frame; `:45128-45130` scales by GetAdjustedItemScale
    // (the instance scale — the prefix's size multiplier rides it).
    let mut x = loc_x as i32;
    let mut y = loc_y as i32;
    let mut w = (row.frame_w as f32 * scale) as i32;
    let mut h = (row.frame_h as f32 * scale) as i32;
    // `:45603-45610`: the direction flip and the gravDir 1 lift.
    if dir == -1 {
        x -= w;
    }
    y -= h;
    // `:45611-45633`: the useStyle-1 thirds over the SCALED box. The C#
    // multiplies in double (`(double)Width * 1.4`).
    if d_anim < d_max * 0.333 {
        if dir == -1 {
            x -= (w as f64 * 1.4 - w as f64) as i32;
        }
        w = (w as f64 * 1.4) as i32;
        y += (h as f64 * 0.5) as i32;
        h = (h as f64 * 1.1) as i32;
    } else if !(d_anim < d_max * 0.666) {
        if dir == 1 {
            x -= (w as f64 * 1.2) as i32;
        }
        w *= 2;
        y -= (h as f64 * 1.4 - h as f64) as i32;
        h = (h as f64 * 1.4) as i32;
    }
    (false, x, y, w, h)
}

/// One NPC's verdict inside `ItemCheck_CatchCritters`
/// (`Player.cs:45170-45203`), in the C#'s branch order. The caller has
/// already filtered `active && catchItem > 0 && rect.Intersects`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CatchVerdict {
    /// The plain net on lava bait: `Hurt(ByNPC, 1, dir)` then buff 24/300
    /// when the hit lands and the player lives (`Player.cs:45184-45190`).
    /// `hit_dir` is `(npc.Center.X < player.Center.X) ? 1 : -1`; `npc_kind`
    /// is the `ByNPC` source the shimmer gate (`Player.cs:39128-39147`) reads.
    LavaHurt { hit_dir: i32, npc_kind: i32 },
    /// `NPC.CatchNPC(i)` (`Player.cs:45195`/`:45200`).
    Catch,
    /// The 583/584/585 family with `ai[2] > 1` — a released, still-glowing
    /// critter refuses the net (`Player.cs:45191-45197`).
    Skip,
}

pub(crate) fn catch_verdict(
    net_kind: u16,
    catch_item_id: i32,
    npc_type: i32,
    ai2: f32,
    npc_cx: f32,
    player_cx: f32,
) -> CatchVerdict {
    // `:45172` — the golden/fireproof flag.
    let lavaproof = net_kind == 3183 || net_kind == 4821;
    if !lavaproof && is_lava_bait(catch_item_id) {
        CatchVerdict::LavaHurt {
            hit_dir: if npc_cx < player_cx { 1 } else { -1 },
            npc_kind: npc_type,
        }
    } else if npc_type == 585 || npc_type == 583 || npc_type == 584 {
        // `:45193` — `ai[2] <= 1f` catches, else nothing.
        if ai2 <= 1.0 {
            CatchVerdict::Catch
        } else {
            CatchVerdict::Skip
        }
    } else {
        CatchVerdict::Catch
    }
}

/// `NPC.CatchNPC`'s branch decision (`NPC.cs:80863-80899`), free of the
/// world so the order is unit-testable. `net_mode`: 0 SP, 1 client, 2 host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CatchOutcome {
    /// `!active || catchItem <= 0` (`NPC.cs:80865-80868`).
    Nothing,
    /// `netMode == 1`: deactivate + `70` (`NPC.cs:80873-80877`) — the
    /// client spawns no item; the host's `CatchNPC(i, who)` converts.
    ClientSend,
    /// Type 687: `TryTeleportingCaughtMysticFrog` (`NPC.cs:80878-80881`,
    /// `:80836-80861`) — teleport to a found spot (`center*16` anchor) and
    /// stay active, else the statue-style poof. Kind 687 is
    /// `NpcKind::BoundTownSlimeYellow` in the roster, so the arm is reachable.
    MysticFrog,
    /// `SpawnedFromStatue`: poof + deactivate, NO item
    /// (`NPC.cs:80882-80889`).
    StatuePoof,
    /// The conversion: `Item.NewItem(catchItem)` at the player's centre
    /// under `DefaultAssignNewItemsToPlayer(who)` (`NPC.cs:80890-80898`).
    Convert,
}

pub(crate) fn catch_outcome(
    net_mode: u8,
    active: bool,
    catch_item_id: i32,
    npc_type: i32,
    spawned_from_statue: bool,
) -> CatchOutcome {
    if !active || catch_item_id <= 0 {
        return CatchOutcome::Nothing;
    }
    if net_mode == 1 {
        return CatchOutcome::ClientSend;
    }
    if npc_type == 687 {
        return CatchOutcome::MysticFrog;
    }
    if spawned_from_statue {
        return CatchOutcome::StatuePoof;
    }
    CatchOutcome::Convert
}

/// `NPC.CanReleaseNPCs` (`NPC.cs:81042-81076`): the 0.7 (client) / 0.75
/// (SP/host) population fraction, the per-player share
/// `(int)(maxNPCs * num / activePlayers)`, and the two strict `<` gates.
/// `Main.maxNPCs = 200` (`InitData.cs:9`).
pub(crate) fn can_release_npcs(
    net_mode: u8,
    live_npcs: i32,
    owned_by_who: i32,
    active_players: i32,
) -> bool {
    let mut num = 0.7f32;
    if net_mode != 1 {
        num += 0.05;
    }
    // `:81070` — the integer truncation of the per-player share.
    let per_player = (200.0 * num / active_players.max(1) as f32) as i32;
    (live_npcs as f32) < 200.0 * num && owned_by_who < per_player
}

/// The active-player divisor of `NPC.CanReleaseNPCs` (`NPC.cs:81059-81066`):
/// `Main.player[j].active` is the local player plus every server slot that
/// reached `IN_WORLD` (`Player.Spawn`, `Player.cs:37965-37966`;
/// `MessageBuffer.cs:967-975`). `remote_players` also carries pre-spawn rows
/// (PlayerInfo/Inventory/12 before the state gate, `16`, `50`), so counting
/// it under a host lowers the per-player share (A09-0339). A client has no
/// server slot table — its synced peers are the active players.
fn active_player_count(app: &App, host_server: Option<&crate::net::Server>) -> i32 {
    let local = i32::from(app.player.is_some());
    let server = host_server.or_else(|| match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    });
    let Some(server) = server else {
        return local + app.remote_players.len() as i32;
    };
    let in_world = server
        .slot_ids()
        .into_iter()
        .filter(|&slot| server.state(slot) >= crate::net::slot_state::IN_WORLD)
        .count() as i32;
    local + in_world
}

/// `NPC.ReleaseNPC`'s spawn-type roll (`NPC.cs:81087-81139`): the switch
/// over the released type. Returns the type to spawn (the 148 penguin
/// variant draws ONE `Next(2)` — `NPC.cs:81106`) and the post-spawn writes
/// the caller applies. Free of the world; the RNG comes in for the 148 arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReleasePlan {
    /// The `NewNPC` type after the switch. The refusal gate (`Type`
    /// range, `npcCatchable` / local-player bypass, `CanReleaseNPCs` —
    /// `NPC.cs:81080-81085`) lives in `release_npc_impl`; `-1` never
    /// reaches this field.
    pub spawn_type: i32,
    /// `ai[2]` write: the 583/584/585 family sets 2 (`NPC.cs:81094`), the
    /// butterfly 356 sets the item's `placeStyle` (`:81101`).
    pub ai2: Option<f32>,
    /// The 583/584/585 family runs `TargetClosest()` then `ai[3] = 0`
    /// (`NPC.cs:81095-81096`).
    pub target_closest: bool,
    /// The 614 explosive bunny's direction override (`NPC.cs:81115-81131`):
    /// `Some(dir)` writes direction + spriteDirection.
    pub direction: Option<i32>,
    /// 614 with `Style > 2`: `SpawnedFromStatue` + `CanBeReplacedByOtherNPCs`
    /// (`NPC.cs:81116-81121`).
    pub statue_form: bool,
}

pub(crate) fn release_plan(
    npc_type: i32,
    style: i32,
    player_dir: i32,
    rng: &mut UnifiedRandom,
) -> ReleasePlan {
    release_plan_core(npc_type, style, player_dir, Some(rng))
}

fn release_plan_core(
    npc_type: i32,
    style: i32,
    player_dir: i32,
    rng: Option<&mut UnifiedRandom>,
) -> ReleasePlan {
    let mut plan = ReleasePlan {
        spawn_type: npc_type,
        ai2: None,
        target_closest: false,
        direction: None,
        statue_form: false,
    };
    match npc_type {
        583 | 584 | 585 => {
            // `NPC.cs:81089-81098`.
            plan.ai2 = Some(2.0);
            plan.target_closest = true;
        }
        356 => {
            // `NPC.cs:81099-81103` — the butterfly keeps the item's colour.
            plan.ai2 = Some(style as f32);
        }
        148 => {
            // `NPC.cs:81104-81110` — `Type + Main.rand.Next(2)` (after the
            // `ReleaseNPC` gates; the shimmer caller passes `UpdateItems`).
            if let Some(rng) = rng {
                plan.spawn_type = npc_type + rng.next_range(0, 2);
            }
        }
        614 => {
            // `NPC.cs:81111-81134`.
            let mut style = style;
            let mut dir = player_dir;
            if style > 2 {
                style -= 2;
                plan.statue_form = true;
            }
            if style == 1 {
                dir = 1;
            }
            if style == 2 {
                dir = -1;
            }
            plan.direction = Some(dir);
        }
        _ => {} // `NPC.cs:81135-81138` — the default arm: spawn + owner only.
    }
    plan
}

/// `Player.ItemCheck_ReleaseCritter`'s position decision
/// (`Player.cs:44486-44505`): the explosive bunny 614 releases at the
/// player's `(Center.X, Bottom.Y)` with NO reach/solid gate; every other
/// makeNPC item needs the tile-interaction reach AND a non-solid cursor
/// cell, and releases at the truncated mouse world point.
/// `in_reach` is the caller's `IsInTileInteractionRange` verdict
/// (`TileReachCheckSettings.Simple`, the rectangle the caller computes).
pub(crate) fn release_position(
    make_npc: i32,
    in_reach: bool,
    cursor_solid: bool,
    player_cx: f32,
    player_bottom: f32,
    mouse: Vec2,
) -> Option<(i32, i32)> {
    if make_npc == 614 {
        return Some((player_cx as i32, player_bottom as i32));
    }
    if in_reach && !cursor_solid {
        return Some((mouse.x as i32, mouse.y as i32));
    }
    None
}

// ---------------------------------------------------------------------------
// The app wiring — the `ItemCheck` net arm inside `update_editing`.
// ---------------------------------------------------------------------------

/// The swing start + per-tick catch pass for the three nets. Called from
/// `update_editing`: the per-tick catch pass also runs while the map/minimap/
/// HUD blocks the cursor (`ui_blocked` early branch, `swing > 0` only), so an
/// in-flight swing keeps catching/cutting behind the UI; the swing START
/// stays behind the UI gate. The C# catch arm is player-relative
/// (`Player.cs:44070`), not cursor-gated. Returns `true` when the held item
/// is a net (the caller skips the mining/melee arms — the C# nets never mine,
/// and `Player.cs:44081`'s `damage > 0` gate keeps them out of
/// `MeleeHitNPCs`).
///
/// Order per tick (the C# `ItemCheck` block, `Player.cs:44063-44105`):
/// the catch pass runs on EVERY `itemAnimation > 0` tick (no `itemTime`
/// gate — `:44063`), then the golden/fireproof tile cut. The swing start
/// rides the port's autoReuse cadence (all three nets are `autoReuse`
/// with `useTime == useAnimation`).
pub(crate) fn update_bug_net(app: &mut App) -> bool {
    let held = app.inventory[app.selected];
    let Some(row) = net_row(held.kind) else {
        return false;
    };
    if held.count == 0 {
        return true;
    }
    // The swing start (`Player.cs:43143`'s `controlUseItem &&
    // releaseUseItem && itemAnimation == 0` + the autoReuse restart
    // `:53546-53563` — all three nets are autoReuse, so no release edge
    // is needed; the C# gate has no attackCD term).
    if app.mine_down
        && !app.inventory_open
        && app.swing <= 0.0
        && app.reuse_delay <= 0.0
    {
        let secs = crate::item::use_animation_secs_of(held.kind, held.prefix);
        app.swing_max = secs;
        // Post-decrement convention: the C# start arms `itemAnimation =
        // itemAnimationMax` then the same tick's `:43224` `--` leaves
        // `max - 1` (as `start_use_timers` folds the same `-1`). `attackCD` is
        // zeroed by `StartActualUse` (`:52402`); the C# start gate (`:43143`)
        // has no attackCD term.
        app.swing = (secs - ONE_TICK_SECS).max(0.0);
        crate::world_sim::editing::start_swing_extras(app, held.kind);
        app.attack_cd = 0.0;
    }
    if app.swing <= 0.0 {
        return true;
    }
    // The integer tick counts the thirds compare (`Player.cs:45613`/`:45623`).
    // `app.swing` already holds the post-decrement `itemAnimation` (`max - 1`
    // on the start tick, mirroring `Player.cs:43224`); the `anim > 0` gate is
    // the C# `itemAnimation > 0` catch gate (`Player.cs:44063`).
    let anim = (app.swing * 60.0).round() as i32;
    if anim <= 0 {
        return true;
    }
    let max = (app.swing_max * 60.0).round() as i32;
    let scale = crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map_or(row.scale, |s| s.scale);
    let Some(p) = app.player.as_ref() else {
        return true;
    };
    let (pcx, _pcy) = p.center();
    let dir = p.facing;
    let (px, py) = (p.x, p.y);
    // A09-0169: `ItemCheck_GetTileCutIgnoreList` (`Player.cs:44120-44124`
    // → `GetTileCutIgnorance`, `:45090-45102`) reads the player's
    // `dontHurtNature` (5309/5323, `:12912-12915`).
    let dont_hurt_nature = p.dont_hurt_nature;
    let (_, rx, ry, rw, rh) = net_swing_rect(
        row,
        scale,
        anim,
        max,
        px,
        py,
        p.height_offset_hitbox_center(),
        p.width,
        dir,
    );
    // `ItemCheck_CatchCritters` (`Player.cs:45170-45203`): the slot-order
    // scan. The verdicts are collected first (the player borrow above is
    // immutable; the applies below mutate).
    let mut actions: Vec<(usize, CatchVerdict)> = Vec::new();
    for (i, n) in app.npcs.iter().enumerate() {
        if n.hp <= 0 {
            continue;
        }
        let ty = n.kind.cs_id() as i32;
        let ci = catch_item(ty, n.ai[2]);
        if ci <= 0 {
            continue;
        }
        let (nw, nh) = n.size();
        if !intersects(rx, ry, rw, rh, n.x as i32, n.y as i32, nw as i32, nh as i32) {
            continue;
        }
        let (ncx, _) = n.center();
        actions.push((i, catch_verdict(held.kind, ci, ty, n.ai[2], ncx, pcx)));
    }
    // Apply in slot order. Removals collect indices; the item spawns ride
    // the `UpdatePlayers` stream in SP (`Main.cs:18034`) and the bare
    // `Main.rand` on a host (`Main.cs:17170`, A09-0025/A09-0026).
    let mut removed: Vec<usize> = Vec::new();
    for (i, verdict) in actions {
        match verdict {
            CatchVerdict::Skip => {}
            CatchVerdict::LavaHurt { hit_dir, npc_kind } => {
                // `Player.cs:45184-45186`: `Hurt(ByNPC(i), 1, hitDir,
                // cooldownCounter: WrongBugNet) > 0 && !dead` → buff 24
                // (On Fire!) 300 ticks. M4-HAZARD-1: the lane rides its own
                // `hurt_cooldowns[IMMUNITY_WRONG_BUG_NET]` slot (the C#'s
                // per-source array); WrongBugNet is NOT in `Sets.Retaliate`
                // (`ImmunityCooldownID.cs:49`), so the counter-based
                // retaliate gate never queues — the lava lane's precedent.
                // The dodge rolls ride the `UpdatePlayers` stream like every
                // other hazard hurt. `hit_dir` signs the knockback side: the
                // C# `hitDirection` pushes AWAY from the NPC, so the
                // `from_x` anchor sits on the NPC's side.
                let from_x = if hit_dir > 0 {
                    px - 1.0
                } else {
                    px + crate::player::WIDTH + 1.0
                };
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                let npc_boss = app.npcs[i].boss;
                let landed = if let Some(p) = app.player.as_mut() {
                    // `Player.cs:45186` — `Hurt(PlayerDeathReason.ByNPC(i), 1, ..)`.
                    p.next_hurt_reason = Some(crate::net::PlayerDeathReason::by_npc(i as i16));
                    p.hurt_cooldown_from_npc(
                        1,
                        from_x,
                        rng,
                        true,
                        crate::id_tables::IMMUNITY_WRONG_BUG_NET,
                        npc_kind,
                        npc_boss,
                    )
                } else {
                    false
                };
                if landed {
                    if let Some(p) = app.player.as_mut() {
                        if !p.dead {
                            p.buffs.add_buff(24, 300);
                        }
                    }
                }
            }
            CatchVerdict::Catch => {
                // `NPC.CatchNPC(i)` (`Player.cs:45195`/`:45200`) — the
                // local player is the catcher (`who = Main.myPlayer`,
                // `NPC.cs:80869-80872`).
                if catch_npc(app, i, app.local_id as u8) {
                    removed.push(i);
                }
            }
        }
    }
    // Remove back-to-front so the indices stay valid (the C# deactivates
    // in place; the port's Vec compaction is the documented stand-in —
    // the net cadence's uid-keyed gone-diff sends the despawn `23`s).
    removed.sort_unstable();
    removed.dedup();
    let talk_uid = app.talk_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
    let shop_uid = app.shop_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
    let minion_uid = app.minion_target_uid();
    // A02-0013: the pre-removal uids re-key the aiStyle-113 `ai[1]` pins to
    // the compacted slots.
    let npc_uids: Vec<u32> = app.npcs.iter().map(|n| n.uid).collect();
    for i in removed.into_iter().rev() {
        app.npcs.remove(i);
    }
    app.remap_npc_latches(talk_uid, shop_uid, minion_uid);
    crate::npc_buffs::remap_sticker_pins(&mut app.projectiles, &npc_uids, &app.npcs);
    // `Player.cs:44075-44080`: the golden/fireproof pair cuts tiles with
    // `cutExtraTiles: true` on every swing tick, AFTER the catch pass.
    if row.cuts_tiles {
        cut_tiles(app, rx, ry, rw, rh, dont_hurt_nature);
    }
    true
}

/// `NetMessage.SendData(106, -1, -1, null, (int)vector.X, vector.Y)`
/// (`NPC.cs:80888` statue arm, `:80858` frog-poof arm): the `106 PoofOfSmoke`
/// body (`NetMessage.cs:1430-1431`) writes
/// `new HalfVector2(number, number2).PackedValue` — the `int number` field
/// truncates X toward zero, `number2` keeps the raw float Y.
fn poof_of_smoke_packet(poof_at: Vec2) -> crate::net::PoofOfSmoke {
    crate::net::PoofOfSmoke {
        packed: crate::net::pack_half_vector2(poof_at.x as i32 as f32, poof_at.y),
    }
}

/// `NPC.CatchNPC(i, who)` (`NPC.cs:80863-80899`) — the conversion itself,
/// shared by the local swing pass and the host's `70` handler
/// (`MessageBuffer.cs:3184-3193`). Returns `true` when the NPC
/// deactivates (the caller's Vec compaction / the host's slot removal).
/// RNG (A09-0025 / A09-0026): SP's local `ItemCheck` runs inside the
/// `UpdatePlayers` swap (`Main.cs:18034`), but every conversion on a host
/// draws on the bare `Main.rand` — the C# `70` `GetData` runs from
/// `Netplay.UpdateInMainThread()` (`Main.cs:17170`), BEFORE
/// `DoUpdateInWorld`'s `SwapRandom("DoUpdateInWorld")` (`:17555`/`:18012`),
/// and the host's own player is a netMode-1 client in C# that only sends
/// `70` (`NPC.cs:80873-80877`). The port folds that server conversion into
/// the host's local swing, so `net_mode == 2` (Host local or the `70`
/// dispatch) draws on `rngs.global()`; netMode 0 keeps `UpdatePlayers`.
pub(crate) fn catch_npc(app: &mut App, i: usize, who: u8) -> bool {
    catch_npc_with_host(app, i, who, None)
}

/// [`catch_npc`] with the host's `Server` handle threaded in for the `70`
/// dispatch (`host_event` runs while `poll_net` has swapped `app.net` to
/// `NetRole::Off`, `netglue.rs:725`): the `106 PoofOfSmoke` and the
/// `22 ItemOwner` broadcasts use this handle instead of re-reading
/// `app.net` (C# `SendData(106, -1, ...)` `NPC.cs:80888`/`:80859` and
/// `ReserveFor`'s `SendData(22, -1, ...)` under `Main.netMode == 2`).
pub(crate) fn catch_npc_host(
    app: &mut App,
    i: usize,
    who: u8,
    server: &crate::net::Server,
) -> bool {
    catch_npc_with_host(app, i, who, Some(server))
}

fn catch_npc_with_host(
    app: &mut App,
    i: usize,
    who: u8,
    host: Option<&crate::net::Server>,
) -> bool {
    let Some(n) = app.npcs.get(i) else {
        return false;
    };
    let ty = n.kind.cs_id() as i32;
    let ci = catch_item(ty, n.ai[2]);
    // W4-g61 wiring: copy the poof anchor out before the match — the `n`
    // borrow (app.npcs) must end before the poof arm's whole-app
    // `spawn_ctx()` / field borrows (the NLL last-use is the center read).
    let (cx, cy) = n.center();
    // The `70` host dispatch sees `app.net == NetRole::Off` (poll_net's
    // swap) while C# has `Main.netMode == 2`; `host` carries that role.
    let net_mode = if host.is_some() { 2 } else { app_net_mode(app) };
    let outcome = catch_outcome(net_mode, n.hp > 0, ci, ty, n.spawned_from_statue);
    match outcome {
        CatchOutcome::Nothing => false,
        CatchOutcome::ClientSend => {
            // `NPC.cs:80873-80877`: deactivate locally + `70`.
            app.send_catch_npc(i);
            true
        }
        CatchOutcome::MysticFrog | CatchOutcome::StatuePoof => {
            // `NPC.cs:80878-80881` + `:80836-80861` (`TryTeleportingCaughtMysticFrog`):
            // the mystic frog searches for a spot (`AI_AttemptToFindTeleportSpot`
            // with range 15, telefrag 8); on success `Teleport(newPos, 13)` keeps
            // it active (no item), else it falls through to the poof + deactivate.
            // The statue arm (`NPC.cs:80882-80889`) always poofs + deactivates
            // with NO item. W4-g61 wiring: the `Utils.PoofOfSmoke`
            // visuals (`Utils.cs:1105-1120`) drain through the g61
            // module at `Center - (20,20)` (`:80855`/`:80884`) on the
            // caller's stream — SP's `Player.ItemCheck` runs under the
            // `Main.cs:18034` `UpdatePlayers` swap; the host's conversion
            // draws on bare `Main.rand` (`Main.cs:17170`, A09-0025/A09-0026;
            // the Convert arm's item spawn rides the same stream). The
            // `23` despawn rides the net cadence's gone-diff; the host
            // broadcasts the `106` smoke poof below (c0522, `NPC.cs:80888`).
            if matches!(outcome, CatchOutcome::MysticFrog) {
                let spot = if let Some(p) = app.player.as_ref() {
                    let rng = if net_mode == 2 {
                        app.rngs.global()
                    } else {
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers)
                    };
                    crate::npc::caught_mystic_frog_teleport_spot(&app.world, p, cx, cy, rng)
                } else {
                    None
                };
                if let Some((tx, ty)) = spot {
                    // `NPC.cs:80850-80852`: `newPos = (chosenTile.X*16 -
                    // (float)(width/2), chosenTile.Y*16 - height)` (integer
                    // width/2); `SendData(23)` then `Teleport(newPos, 13)`.
                    let (nw, nh) = app.npcs.get(i).map_or((0.0, 0.0), |n| n.size());
                    let new_x = tx as f32 * 16.0 - ((nw as i32) / 2) as f32;
                    let new_y = ty as f32 * 16.0 - nh;
                    // A09-0312 / `:80851` — `SendData(23, -1, -1, null, whoAmI)`
                    // before the move: a live non-priority `case 23` (section
                    // filter + 4-skip budget, priority only when `flag4`),
                    // `NetMessage.cs:1824-1855`.
                    with_host_server(app, host, |app, server| {
                        app.send_npc_state_23_now(server, i);
                    });
                    // `:80852` — `Teleport(newPos, 13)` (`NPC.cs:82015-82038`):
                    // Entry/Exit style-13 effects + the position write +
                    // `teleportTime`/`teleportStyle` grants.
                    let (old_x, old_y) = app.npcs.get(i).map_or((0.0, 0.0), |n| (n.x, n.y));
                    let req = crate::main_dust::NpcTeleportReq {
                        index: i,
                        old_x,
                        old_y,
                        new_x,
                        new_y,
                        style: 13,
                        extra_info: 0,
                        key: crate::app::RngKey::UpdatePlayers,
                    };
                    // A09-0025 / A09-0026: the host's conversion draws on
                    // bare `Main.rand` (`Main.cs:17170`), not on UpdatePlayers.
                    if net_mode == 2 {
                        npc_teleport_bare(app, req);
                    } else {
                        crate::main_dust::npc_teleport(app, req);
                    }
                    // `:82034-82037` — `Main.netMode == 2 && Style != 4`:
                    // `SendData(65, -1, -1, null, 1, whoAmI, newPos.X,
                    // newPos.Y, Style)`.
                    with_host_server(app, host, |_, server| {
                        server.broadcast(&crate::net::S2c::TeleportEntity(
                            crate::net::TeleportEntity {
                                entity: i as i16,
                                x: new_x,
                                y: new_y,
                                style: 13,
                                kind: 1,
                                get_pos_from_player: false,
                                extra_info: None,
                            },
                        ));
                    });
                    return false;
                }
            }
            let poof_at = Vec2::new(cx - 20.0, cy - 20.0);
            if net_mode == 2 {
                // A09-0103 — the C# server pass (`Main.netMode == 2`):
                // `Gore.NewGore`/`Dust.NewDust` return 600/6000 before their
                // internals (`Gore.cs:1362-1365`, `Dust.cs:94-97`), so only
                // `Utils.PoofOfSmoke`'s argument draws run on the bare
                // `Main.rand`: `Next(3,7)`, per gore `NextFloat` +
                // `Next(11,14)`, then 10 × 2 `NextFloat`; nothing spawns.
                let rng = app.rngs.global();
                let num = rng.next_range(3, 7);
                for _ in 0..num {
                    let _ = rng.next_float();
                    let _ = rng.next_range(11, 14);
                }
                for _ in 0..10 {
                    let _ = rng.next_float();
                    let _ = rng.next_float();
                }
            } else {
                let ctx = app.spawn_ctx();
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                let mut env = crate::npc_spawn_visuals::SpawnVisualsEnv {
                    world: &app.world,
                    dust: &mut app.dust,
                    dust_ctx: &ctx,
                    gore: &mut app.gore,
                    rng,
                    // The poof plays no sound (`Utils.cs:1105-1120`).
                    play_sound: &mut |_, _, _, _, _| {},
                };
                crate::npc_spawn_visuals::poof_of_smoke(&mut env, poof_at);
            }
            // `NPC.cs:80888` (statue arm; the frog poof `:80858` is the
            // same `SendData(106)`): the host re-broadcasts the poof at
            // the same anchor so the remote clients replay
            // `Utils.PoofOfSmoke` (`MessageBuffer.cs:3742-3751`). The
            // client arm never reaches here (`netMode == 1` sends `70`
            // first, `NPC.cs:80873-80877`) and SP has no server.
            let pkt = crate::net::S2c::PoofOfSmoke(poof_of_smoke_packet(poof_at));
            with_host_server(app, host, |_, server| server.broadcast(&pkt));
            true
        }
        CatchOutcome::Convert => {
            // `NPC.cs:80890-80898`: `Item.NewItem` of `catchItem` at
            // `(int)player[who].Center.X/Y` under
            // `DefaultAssignNewItemsToPlayer(who)` (`Item.cs:41945-41957`
            // → `ReserveForLocalPlayer`). The port's `Item.NewItem` seam
            // draws the C# velocity pair (`Item.cs:41941-41942`, the
            // `Next(-30,31)`/`Next(-40,-15)` two-draw order); critter items
            // are not prefixable, so the `Prefix(0)` arm draws nothing on
            // either side.
            let (cx, cy) = if who == app.local_id as u8 {
                app.player
                    .as_ref()
                    .map(|p| p.center())
                    .unwrap_or((0.0, 0.0))
            } else {
                // The `70` handler's remote catcher: `Main.player[who]`
                // is the net-synced peer (`PlayerNet.x/y` + the 20×42
                // hitbox).
                app.remote_players
                    .get(&(who as u32))
                    .map(|p| {
                        (
                            p.x + crate::player::WIDTH * 0.5,
                            p.y + crate::player::HEIGHT * 0.5,
                        )
                    })
                    .unwrap_or((0.0, 0.0))
            };
            let rng = if net_mode == 2 {
                app.rngs.global()
            } else {
                app.rngs.stream(crate::app::RngKey::UpdatePlayers)
            };
            // The C# `worldItem.Center = center` (`Item.cs:41928`) anchors
            // the drop's CENTRE on the truncated player centre; the centre
            // entry places the port's 16×16 box (`ItemDrop::SIZE`,
            // `WorldItem.cs:138`) at `centre - SIZE/2` with no +1 bias
            // (`spawn_item_drop_px` adds the tile-cell bias).
            let centre = Vec2::new(cx as i32 as f32, cy as i32 as f32);
            let drop_pos = centre - Vec2::splat(crate::item::SIZE * 0.5);
            let before_len = app.items.len();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                ci as u16,
                1,
                centre,
            );
            // `Item.cs:41945-41952`: the `DefaultAssignNewItemsToPlayer(who)`
            // scope makes `ownership = NewItemOwnership.ReserveForLocalPlayer`,
            // which arms `enemyGrabDelayTime = DefaultGrabDelay` (100) in every
            // mode. `WorldItem.ApplySpawnOwnership` (`WorldItem.cs:296-314`) +
            // `ReserveFor(who, DefaultGrabDelay)` (`:282-294`) then hold the
            // drop for the catcher and, in netMode 2, broadcast the
            // `22 ItemOwner` (`NPC.cs:80892-80895`, c0523).
            let slot = if app.items.len() > before_len {
                before_len
            } else {
                app.items
                    .iter()
                    .rposition(|d| d.kind == ci as u16 && d.count == 1 && d.pos == drop_pos)
                    .unwrap_or(0)
            };
            if let Some(drop) = app.items.get_mut(slot) {
                drop.apply_enemy_grab_delay();
            }
            // The `22` goes out whenever a host server is available: the
            // host's own swing resolves `NetRole::Host`, the remote `70`
            // handler carries `host` (poll_net has swapped `app.net` to
            // `NetRole::Off` around `host_event`, `netglue.rs:725`).
            if host.is_some()
                || matches!(&app.net, crate::app::NetRole::Host(_))
                || !app.remote_players.is_empty()
            {
                app.net_reserved.insert(
                    slot as i16,
                    (who, crate::item::DEFAULT_GRAB_DELAY as u32),
                );
            }
            // `NetMessage.cs:683-689`: the `22` body writes the drop's LIVE
            // `grabDelayPlayer`/`grabDelayTime` (a fresh `NewItem` drop under
            // `ReserveForLocalPlayer` keeps 0/0, `WorldItem.cs:24-26`,
            // `:282-294`).
            let (ox, oy, gdp, gd) = app.items.get(slot).map_or(
                (drop_pos.x, drop_pos.y, 0u8, 0u32),
                |d| {
                    (
                        d.pos.x,
                        d.pos.y,
                        d.grab_delay_player,
                        d.grab_delay_time.max(0) as u32,
                    )
                },
            );
            let frame = crate::net::S2c::ItemOwner(Box::new(crate::net::ItemOwner {
                slot: slot as i16,
                reserved_for: who,
                hold: crate::item::DEFAULT_GRAB_DELAY as u32,
                grab_delay_player: gdp,
                grab_delay: gd,
                x: ox,
                y: oy,
            }));
            with_host_server(app, host, |_, server| server.broadcast(&frame));
            true
        }
    }
}

/// [`crate::main_dust::npc_teleport`] on the bare `Main.rand` slot
/// (`NamedRngs::global`): `NpcTeleportReq` only carries a named
/// `crate::app::RngKey`, so the slot `req.key` names is lent the global
/// stream for the call and the advanced state is written back to `global`
/// (A09-0025 / A09-0026: the host's `NPC.Teleport` from `CatchNPC` runs on
/// the C# server's bare `Main.rand`, `Main.cs:17170` `GetData` outside
/// every `SwapRandom`).
pub(crate) fn npc_teleport_bare(app: &mut App, req: crate::main_dust::NpcTeleportReq) {
    let key = req.key;
    let global = app.rngs.global().clone();
    let saved = std::mem::replace(app.rngs.stream(key), global);
    crate::main_dust::npc_teleport(app, req);
    let advanced = app.rngs.stream(key).clone();
    *app.rngs.stream(key) = saved;
    *app.rngs.global() = advanced;
}

/// Resolve the host's `Server`: the caller's explicit handle (the `70`
/// dispatch runs inside `poll_net`'s swapped-out `NetRole::Off`) or the live
/// `NetRole::Host`. The live role is taken out around the closure so the
/// closure can borrow `&mut App` and `&Server` at once.
fn with_host_server(
    app: &mut App,
    host: Option<&crate::net::Server>,
    f: impl FnOnce(&mut App, &crate::net::Server),
) {
    if let Some(server) = host {
        f(app, server);
        return;
    }
    let role = std::mem::replace(&mut app.net, crate::app::NetRole::Off);
    if let crate::app::NetRole::Host(server) = &role {
        f(app, server);
    }
    app.net = role;
}

/// `Main.netMode` as the port's role enum: 0 SP, 1 client, 2 host.
/// `pub(crate)` since W4-d125: the Lacewing death gate's
/// `AnyInteractions` SP/host split reads it (`NPC.cs:78722-78742`).
pub(crate) fn app_net_mode(app: &App) -> u8 {
    // A09-0016: `poll_net` swaps `self.net` to `NetRole::Off` for the
    // `host_event`/`client_event` dispatch; the live `Main.netMode` stays
    // the dispatch role (C# never changes it while `GetData` runs).
    if let Some(mode) = app.net_dispatch_mode {
        return mode;
    }
    role_net_mode(&app.net)
}

/// [`app_net_mode`] from the role alone: callers holding a disjoint `App`
/// field borrow (e.g. `app.player` on loan) pass `&app.net`.
pub(crate) fn role_net_mode(net: &crate::app::NetRole) -> u8 {
    match net {
        crate::app::NetRole::Host(_) => 2,
        crate::app::NetRole::Client(_) => 1,
        crate::app::NetRole::Off => 0,
    }
}

/// `Player.ItemCheck_CutTiles` (`Player.cs:45104-45168`) for the nets:
/// `shouldIgnore` is `TileCutIgnore.IgnoreDontHurtNature` while the
/// player's `dontHurtNature` is set (`GetTileCutIgnorance`,
/// `Player.cs:45090-45102`; granted by the DontHurtNatureBook 5309 /
/// Guide to Critter Companions' upgrade 5323, `:12912-12915`) and `None`
/// otherwise (the nets are not the Staff of Regrowth 213/5295, so the
/// regrowth arm never applies). The cell walk
/// is `X / 16 .. (X + W) / 16 + 1` clamped to the world
/// (`Utils.ClampWithinWorld`, `Utils.cs:431-438`), the cut gate is
/// `Main.tileCut[type] || (cutExtraTiles && bonusCutTiles[type])`
/// (`ID/TileID.cs:307`: the bonus set is {233}) and `WorldGen.CanCutTile`
/// (`WorldGen.cs:88424-88435`). The 1786 dart arm never fires for the
/// nets. Each cut cell rides the port's full `break_tile` kill (the C#
/// `WorldGen.KillTile(i, j)` — drops, sounds, the `17` net send).
fn cut_tiles(app: &mut App, rx: i32, ry: i32, rw: i32, rh: i32, dont_hurt_nature: bool) {
    let min_x = (rx / 16).clamp(0, app.world.width);
    let max_x = ((rx + rw) / 16 + 1).clamp(0, app.world.width);
    let min_y = (ry / 16).clamp(0, app.world.height);
    let max_y = ((ry + rh) / 16 + 1).clamp(0, app.world.height);
    let mut cells = Vec::new();
    for i in min_x..max_x {
        for j in min_y..max_y {
            let Some(t) = app.world.tile(i, j) else { continue };
            if !t.active() {
                continue;
            }
            let cuttable = tr_core::tileobject::tile_cut(t.kind) || t.kind == 233;
            if !cuttable {
                continue;
            }
            // A09-0169: `shouldIgnore[type]` (`Player.cs:45119`).
            if dont_hurt_nature
                && tr_core::tiledata::SET_IGNORE_DONT_HURT_NATURE.has(t.kind)
            {
                continue;
            }
            if !tr_core::tileobject::can_cut_tile(&app.world, i, j) {
                continue;
            }
            cells.push((i, j));
        }
    }
    for (i, j) in cells {
        crate::world_sim::editing::break_tile(app, i, j);
    }
}

/// `Player.ApplyItemAnimation`'s `createTile >= 0` arm
/// (`Player.cs:4473-4476`): `SetItemAnimation(sItem.useAnimation, tileSpeed)`
/// → `SetItemAnimation(int, float)` (`Player.cs:4441-4449`: `(int)(baseFrames
/// * multiplier)` truncation, floored at 1 when `baseFrames > 0`). The
/// critter items all carry `createTile = 724` (`Item.cs:40217-40228`), so
/// the release swing rides `tileSpeed` (`:25913-25917`). The full branch
/// chain is `world_sim::editing::apply_item_animation_secs` (private to
/// `world_sim`); this module mirrors the tile arm (c0525).
fn critter_swing_secs(app: &App, held: crate::item::ItemSlot) -> f32 {
    let Some(def) = registry::get(held.kind) else {
        return crate::item::use_animation_secs_of(held.kind, held.prefix);
    };
    let fx = crate::prefix::prefixed_stats(held.kind, held.prefix);
    let use_anim = fx.map_or(def.use_animation as i32, |s| s.use_animation);
    let mult = app
        .player
        .as_ref()
        .map_or(1.0, |p| p.tile_speed_multiplier());
    let mut val = (use_anim as f32 * mult) as i32;
    if use_anim > 0 {
        val = val.max(1);
    }
    val as f32 * ONE_TICK_SECS
}

/// `Player.IsInTileInteractionRange` (`Player.cs:32320-32324`) over
/// `TileReachCheckSettings.Simple` (`TileReachCheckSettings.cs:16-20`:
/// multiplier 1, `TileReachLimit = 20`) → `GetTileRegion`
/// (`TileReachCheckSettings.cs:53-62`) → `Collision.InTileBounds`
/// (`Collision.cs:3792-3799`): the inclusive tile rectangle, NOT a circle
/// (c0526). Mirrors `world_sim::editing::tile_in_reach_rect` (private to
/// `world_sim`).
fn tile_in_reach_rect(
    p: &crate::player::Player,
    tx: i32,
    ty: i32,
    range_x: i32,
    range_y: i32,
    tb: i32,
) -> bool {
    let x = range_x.min(20) + tb;
    let y = range_y.min(20) + tb;
    let lx = (p.x / TILE_PX) as i32 - x;
    let hx = ((p.x + p.width) / TILE_PX).ceil() as i32 - 1 + x;
    let ly = (p.y / TILE_PX) as i32 - y;
    let hy = ((p.y + p.height) / TILE_PX).ceil() as i32 - 1 + y;
    tx >= lx && tx <= hx && ty >= ly && ty <= hy
}

/// The makeNPC release arm — `Player.ItemCheck`'s `sItem.makeNPC > 0`
/// block (`Player.cs:44028-44039`) → `ItemCheck_ReleaseCritter`
/// (`Player.cs:44486-44505`). Called from `update_editing` after the HUD
/// gates, BEFORE the cursor-reach gate (the C# starts the swing regardless
/// of reach; only the release itself is reach-gated, `:44493`). Returns
/// `true` when the held item releases critters AND LMB is down (the use
/// is consumed — the C# `PlaceTileOnAltUse` items, `ItemID.cs:412`,
/// release on LMB and place their cage/anchor on RMB; the RMB placement
/// keeps riding the generic place path).
///
/// The use gate is `CanUseItem`'s `makeNPC > 0 && !CanReleaseNPCs`
/// refusal (`Player.cs:52777`) — it gates the use START only; the release
/// itself fires at `ItemTimeIsZero && itemAnimation > 0 && controlUseItem
/// && altFunctionUse == 0` (`:44035` — the port's `!place_down` stands in
/// for the alt-use suppression). The consumable stack drains on the
/// release tick (`Player.cs:43691-43735` — `itemTime == itemTimeMax`
/// right after `ApplyItemTime`).
pub(crate) fn update_critter_release(app: &mut App, world_pos: Vec2) -> bool {
    let held = app.inventory[app.selected];
    let make_npc = registry::make_npc(held.kind) as i32;
    if make_npc <= 0 || held.count == 0 {
        return false;
    }
    if !app.mine_down || app.inventory_open || app.place_down {
        return false;
    }
    if app.swing <= 0.0 && app.reuse_delay <= 0.0 {
        // `Player.cs:52777` (`CanUseItem`): `makeNPC > 0 &&
        // !CanReleaseNPCs` refuses the USE START only — the census is the
        // live pool + this player's releases. An ongoing swing is never
        // re-gated (`:44035`); the release's own `ReleaseNPC` gate
        // (`:81080-81085`) re-refuses later, after the C# `ApplyItemTime`.
        let who = app.local_id as u8;
        let live = app.npcs.iter().filter(|n| n.hp > 0).count() as i32;
        let owned = app
            .npcs
            .iter()
            .filter(|n| n.hp > 0 && n.release_owner == who)
            .count() as i32;
        let active_players = active_player_count(app, None);
        let net_mode = app_net_mode(app);
        if !can_release_npcs(net_mode, live, owned, active_players) {
            // The C# refuses the whole use (`CanUseItem` false) — no swing.
            return true;
        }
        // `ApplyItemAnimation`'s createTile arm (`Player.cs:4473-4476`):
        // the critter items are `createTile = 724`, so the swing length
        // scales with `tileSpeed` (c0525).
        let secs = critter_swing_secs(app, held);
        app.swing_max = secs;
        // `Player.cs:43224`: the same `ItemCheck` pass decrements `itemAnimation`
        // right after `ApplyItemAnimation` arms it, so every later gate and the
        // auto-reuse early-out see `max - 1` (`start_use_timers` convention,
        // `editing.rs:723`). `StartActualUse` zeroes `attackCD` (`Player.cs:52402`).
        app.swing = (secs - ONE_TICK_SECS).max(0.0);
        crate::world_sim::editing::start_swing_extras(app, held.kind);
        app.attack_cd = 0.0;
    }
    if app.swing <= 0.0 || app.item_time > 0.0 {
        return true;
    }
    // `ItemCheck_ReleaseCritter`'s position decision (`Player.cs:44486-44505`):
    // the reach verdict is `IsInTileInteractionRange(tileTargetX, tileTargetY,
    // Simple, tileBoost)` — the `TileReachCheckSettings.Simple` rectangle
    // (`Player.cs:32320-32324`), NOT a circle (c0526). `tileBoost` is 0 for
    // every critter item (`Item.tileBoost` row).
    // `(int)Main.MouseWorld.X / 16` (`Player.cs:44495-44498`): truncate
    // toward zero, then the integer divide truncates again.
    let tx = (world_pos.x as i32) / (TILE_PX as i32);
    let ty = (world_pos.y as i32) / (TILE_PX as i32);
    let in_reach = app.player.as_ref().is_some_and(|p| {
        tile_in_reach_rect(
            p,
            tx,
            ty,
            p.tile_range_x() as i32,
            p.tile_range_y() as i32,
            0,
        )
    });
    let cursor_solid = solid_tile(&app.world, tx, ty);
    let (pcx, pcy) = app
        .player
        .as_ref()
        .map(|p| p.center())
        .unwrap_or((world_pos.x, world_pos.y));
    let bottom = app
        .player
        .as_ref()
        .map(|p| p.y + p.height)
        .unwrap_or(pcy);
    let Some((x, y)) = release_position(make_npc, in_reach, cursor_solid, pcx, bottom, world_pos)
    else {
        return true;
    };
    // `ApplyItemTime` (`Player.cs:44490`/`:44501`) BEFORE the release.
    let use_secs = crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map_or(0.0, |s| s.use_time as f32 / 60.0);
    app.item_time = use_secs;
    app.item_time_max = app.item_time;
    let who = app.local_id as u8;
    let net_mode = app_net_mode(app);
    if net_mode == 1 {
        // `NPC.cs:81081-81084`: the client only sends `71`.
        app.send_release_npc(x, y, make_npc, registry::place_style(held.kind));
    } else {
        release_npc(app, x, y, make_npc, registry::place_style(held.kind), who);
    }
    // The consumable drain (`Player.cs:43691-43737`): the stack--, and
    // the emptied slot's `itemTime = itemAnimation` tail rides the
    // port's swing counter (the slot airs out).
    app.inventory[app.selected].count = app.inventory[app.selected].count.saturating_sub(1);
    if app.inventory[app.selected].count == 0 {
        app.inventory[app.selected].kind = 0;
        // `Player.cs:43321-43323`: `itemTime = itemAnimation`, which the C#
        // has already decremented this tick (`:43224`) — `app.swing` already
        // holds that post-decrement value (c4533).
        app.item_time = app.swing;
    }
    true
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`): an active,
/// fully solid tile — not a solid-top, not a half brick, no slope and
/// not inactive. The out-of-world read is `false` (the C# catch arm) —
/// the same body as `grapple.rs`/`npc.rs`'s private copies (the house
/// style keeps one copy per module until a shared seam lands).
fn solid_tile(world: &tr_core::World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tr_core::tiledata::TILE_SOLID.has(t.kind)
        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `NPC.ReleaseNPC`'s host/SP body (`NPC.cs:81078-81142`): the catchable
/// gate, the switch's spawn + writes, `releaseOwner`. The port's roster
/// gap: a type with no `NpcKind` spawns nothing (the
/// `spawn_shimmer_release` precedent) — the use accounting still ran.
/// The kind resolves through the bestiary NET id (the C# `NPC.type`
/// space), not the port's internal protocol ids.
pub(crate) fn release_npc(app: &mut App, x: i32, y: i32, ty: i32, style: i32, who: u8) {
    release_npc_impl(app, x, y, ty, style, who, false, false, None);
}

/// [`release_npc`] for the host's `71` `ReleaseNPC` dispatch
/// (`MessageBuffer.cs:3194-3203`): `host_event` runs while `poll_net` has
/// swapped `app.net` to `NetRole::Off` (`netglue.rs:778`), so the C#
/// `Main.netMode == 2` arm is threaded in explicitly (the `catch_npc_host`
/// precedent: the server also feeds the active-player census, A09-0339).
/// Its 148 variant roll and `NewNPC` FTW roll draw on bare
/// `Main.rand` (`Main.cs:17170`, A09-0026).
pub(crate) fn release_npc_host(
    app: &mut App,
    server: &crate::net::Server,
    x: i32,
    y: i32,
    ty: i32,
    style: i32,
    who: u8,
) {
    release_npc_impl(app, x, y, ty, style, who, false, true, Some(server));
}

/// `NPC.ReleaseNPC`'s host/SP body for the shimmer release (the
/// `UpdateItems` stream, `Main.cs:17779`): identical to [`release_npc`]
/// except the 148 variant roll (`NPC.cs:81106`) and the `NewNPC` FTW roll
/// (`NPC.cs:81731-81741`) both draw on `UpdateItems`, after the gates.
pub(crate) fn release_npc_resolved(
    app: &mut App,
    x: i32,
    y: i32,
    ty: i32,
    style: i32,
    who: u8,
) {
    release_npc_impl(app, x, y, ty, style, who, true, false, None);
}

fn release_npc_impl(
    app: &mut App,
    x: i32,
    y: i32,
    ty: i32,
    style: i32,
    who: u8,
    already_resolved: bool,
    host_dispatch: bool,
    host_server: Option<&crate::net::Server>,
) {
    // `NPC.cs:81085` — `Type >= 0 && Type < NPCID.Count &&
    // (npcCatchable[Type] || who == Main.myPlayer)`: the local player
    // bypasses the whitelist in SP/host-local use; a REMOTE release
    // (the `71` handler) must pass it. `NPCID.Count = 697`
    // (`NPCID.cs:12581`).
    if ty < 0 || ty >= 697 {
        return;
    }
    if !npc_catchable(ty) && who != app.local_id as u8 {
        return;
    }
    let live = app.npcs.iter().filter(|n| n.hp > 0).count() as i32;
    let owned = app
        .npcs
        .iter()
        .filter(|n| n.hp > 0 && n.release_owner == who)
        .count() as i32;
    let active_players = active_player_count(app, host_server);
    // The `71` dispatch sees `app.net == NetRole::Off` (poll_net's swap)
    // while C# has `Main.netMode == 2`; `host_dispatch` carries that role.
    let net_mode = if host_dispatch { 2 } else { app_net_mode(app) };
    if !can_release_npcs(net_mode, live, owned, active_players) {
        return;
    }
    // `NPC.cs:81115` reads `Main.player[who].direction` — the local
    // player on the SP/host-local path, the net-synced peer on `71`.
    let player_dir = if who == app.local_id as u8 {
        app.player.as_ref().map_or(1, |p| p.facing)
    } else {
        app.remote_players
            .get(&(who as u32))
            .map_or(1, |p| p.facing)
    };
    let plan = if already_resolved {
        // The shimmer release (`UpdateItems`, `Main.cs:17779`): the 148
        // variant roll (`NPC.cs:81106`) rides the same stream as the FTW
        // draw below, and only once these gates passed.
        let rng = app.rngs.stream(crate::app::RngKey::UpdateItems);
        release_plan(ty, style, player_dir, rng)
    } else if net_mode == 2 {
        // A09-0025 / A09-0026: the host's ReleaseNPC (its folded swing or
        // the `71` GetData handler) draws on bare `Main.rand` (`Main.cs:17170`).
        let rng = app.rngs.global();
        release_plan(ty, style, player_dir, rng)
    } else {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        release_plan(ty, style, player_dir, rng)
    };
    // `NPC.NewNPC`'s For-the-Worthy variant roll (`NPC.cs:81731-81741`):
    // `if (Main.getGoodWorld && Main.rand.Next(3) != 0) { if (Type == 46)
    // Type = 614; if (Type == 62) Type = 66; }`. The draw rides the
    // caller's `Main.rand` stream: SP's use path runs under `UpdatePlayers`
    // (`Main.cs:18034`), the host's release on bare `Main.rand`
    // (`Main.cs:17170`, A09-0025/A09-0026), the shimmer release
    // (`already_resolved`, the gates then the 148 roll) under `UpdateItems`
    // (`Main.cs:18059`).
    let mut spawn_type = plan.spawn_type;
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let rng = if already_resolved {
            app.rngs.stream(crate::app::RngKey::UpdateItems)
        } else if net_mode == 2 {
            app.rngs.global()
        } else {
            app.rngs.stream(crate::app::RngKey::UpdatePlayers)
        };
        if rng.next_max(3) != 0 {
            match spawn_type {
                46 => spawn_type = 614,
                62 => spawn_type = 66,
                _ => {}
            }
        }
    }
    let Some((kind, slime)) = crate::npc::kind_from_net_id(spawn_type) else {
        // The roster gap: a type with no `NpcKind` spawns nothing (the
        // C# spawns; the port has no model — ANALYSIS). The W4-c4
        // style-16 wave closed the fish holes: 592/607/688 (the
        // GoldGoldfish/Pupfish/Pufferfish) now resolve through their
        // bestiary entries; the remaining gap is the non-fish critters
        // (the birds/insects/rock critters of the d38/d40/d42 lanes).
        // The roster gap (the ported catchable kinds today: the
        // Goldfish 55 + the W4-c8 crawlers 357/374/448/484-487/606 —
        // the c4/c7 waves' kinds land with their rosters) — the C#
        // spawns; the port has no model. ANALYSIS.
        return;
    };
    // `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:80770`, `Entity.cs:128-131`):
    // the position is the BOTTOM-centre anchor.
    // `NewNPC` writes no direction (`NPC.cs:80768-80781`) — the field keeps
    // the constructed default (0) until the AI settles it.
    let (w, h) = kind.size();
    let mut npc = Npc::new(kind, x as f32 - w * 0.5, y as f32 - h, 0, 0.0);
    npc.slime = slime;
    npc.release_owner = who;
    // `NewNPC`'s `timeLeft = (int)(activeTime * 1.25)` (`NPC.cs:81751`,
    // `activeTime = 750` `NPC.cs:6195`).
    npc.despawn_timer = (750.0 * 1.25) as i32;
    if let Some(ai2) = plan.ai2 {
        npc.ai[2] = ai2;
    }
    if plan.target_closest {
        // `NPC.cs:81095-81096`: TargetClosest() then ai[3] = 0. The
        // 583/584/585 family's aiStyle is 112 (`NPC.cs:16627`); the
        // ticker is the port's 0 stand-in (the zombie convention).
        // `TargetClosest` scans every `Main.player` slot
        // (`NPC.cs:77652-77664`): the local player plus each synced peer
        // (`app.remote_players`), kept slot-indexed so `npc.target` is the
        // C# slot and absent slots read as the inactive dummy.
        let max_slot = app
            .remote_players
            .keys()
            .copied()
            .filter(|id| *id < 255)
            .max()
            .unwrap_or(0)
            .max(app.local_id);
        let mut players = vec![crate::npc_target::NO_TARGET; max_slot as usize + 1];
        if let Some(p) = app.player.as_ref() {
            if let Some(slot) = players.get_mut(app.local_id as usize) {
                *slot = crate::npc_target::session_candidate_for(p, kind);
                // Audit 4 c12733 — the live tank-pet box (`NPC.cs:78654-78663`).
                slot.tank_pet = crate::npc_target::tank_pet_candidate(p, &app.projectiles);
            }
        }
        for (&id, p) in &app.remote_players {
            if id < 255 {
                if let Some(slot) = players.get_mut(id as usize) {
                    *slot = crate::npc_target::TargetCandidate {
                        active: true,
                        dead: p.dead,
                        ghost: false,
                        x: p.x,
                        y: p.y,
                        width: crate::player::WIDTH as i32,
                        height: crate::player::HEIGHT as i32,
                        aggro: 0,
                        item_animation: 0,
                        npc_type_no_aggro: false,
                        tank_pet: None,
                    };
                }
            }
        }
        crate::npc_target::target_closest(&mut npc, &app.world, &players, true, 112, 0);
        npc.ai[3] = 0.0;
    }
    if let Some(dir) = plan.direction {
        npc.facing = dir;
        npc.sprite_dir = dir;
    }
    if plan.statue_form {
        npc.spawned_from_statue = true;
        // `NPC.cs:81119-81121`: `Style > 2` also sets
        // `CanBeReplacedByOtherNPCs = true` (read by `GetAvailableNPCSlot`,
        // `NPC.cs:81801-81804`).
        npc.can_be_replaced_by_other_npcs = true;
    }
    npc.net_update = true;
    app.npcs.push(npc);
}

/// `NPC.SubAI_HandleTemporaryCatchableNPCPlayerInvulnerability`
/// (`NPC.cs:91773-91796`), called from `UpdateNPC` (`NPC.cs:91658`): the
/// 90-tick wild-critter friendly window, zeroed for released/statue
/// spawns. The port runs it as a per-tick pass over the catchable kinds.
pub(crate) fn tick_catchable_immunity(n: &mut Npc) {
    let ty = n.kind.cs_id() as i32;
    if !npc_catchable(ty) {
        return;
    }
    if n.release_owner != 255 || n.spawned_from_statue {
        n.catchable_immunity = 0;
    }
    let was = n.friendly;
    if n.catchable_immunity > 0 {
        n.catchable_immunity -= 1;
        n.friendly = true;
    } else {
        n.friendly = false;
    }
    if was != n.friendly {
        n.net_update = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- The net rows vs the generated item registry ----

    #[test]
    fn s1_p_i36_the_net_rows_match_the_item_registry() {
        // Item.cs:17852-17860 (1991), :24950-24960 (3183), :33392-33402
        // (4821): useTime == useAnimation, autoReuse, useTurn, useStyle 1,
        // damage −1 (the explicit type OR admits them, Player.cs:44063).
        for row in NET_ROWS.iter() {
            let d = registry::get(row.kind).expect("the net row exists");
            assert_eq!(d.use_time as i32, row.use_ticks, "kind {}", row.kind);
            assert_eq!(d.use_animation as i32, row.use_ticks, "kind {}", row.kind);
            assert!((d.scale - row.scale).abs() < 1e-6, "kind {}", row.kind);
            assert!(d.auto_reuse, "kind {}", row.kind);
            assert!(d.use_turn, "kind {}", row.kind);
            assert_eq!(d.use_style, 1, "kind {}", row.kind);
            assert_eq!(d.damage, -1, "kind {}", row.kind);
            assert!(is_bug_net(row.kind));
        }
        assert!(!is_bug_net(1992)); // the Firefly item is not a net
        assert!(!is_bug_net(0));
    }

    // ---- The catchItem conversion table (NPC.cs SetDefaults rows) ----

    #[test]
    fn s1_p_i36_the_catch_item_rows_match_set_defaults() {
        // The base rows, one per cited SetDefaults arm.
        assert_eq!(catch_item(46, 0.0), 2019); // NPC.cs:9386
        assert_eq!(catch_item(303, 0.0), 2019); // the bunny variants share it
        assert_eq!(catch_item(337, 0.0), 2019);
        assert_eq!(catch_item(540, 0.0), 2019);
        assert_eq!(catch_item(55, 0.0), 261); // NPC.cs:9512
        assert_eq!(catch_item(230, 0.0), 261); // NPC.cs:11977
        assert_eq!(catch_item(74, 0.0), 2015); // NPC.cs:9800
        assert_eq!(catch_item(297, 0.0), 2016);
        assert_eq!(catch_item(298, 0.0), 2017);
        assert_eq!(catch_item(299, 0.0), 2018); // NPC.cs:12874
        assert_eq!(catch_item(300, 0.0), 2003); // NPC.cs:12887
        assert_eq!(catch_item(148, 0.0), 2205); // NPC.cs:10871
        assert_eq!(catch_item(149, 0.0), 2205);
        assert_eq!(catch_item(355, 0.0), 1992); // NPC.cs:13569
        assert_eq!(catch_item(357, 0.0), 2002); // NPC.cs:13596
        assert_eq!(catch_item(358, 0.0), 2004);
        assert_eq!(catch_item(359, 0.0), 2006);
        assert_eq!(catch_item(360, 0.0), 2007);
        assert_eq!(catch_item(361, 0.0), 2121);
        assert_eq!(catch_item(362, 0.0), 2122);
        assert_eq!(catch_item(363, 0.0), 2122);
        assert_eq!(catch_item(364, 0.0), 2123);
        assert_eq!(catch_item(365, 0.0), 2123);
        assert_eq!(catch_item(366, 0.0), 2156); // NPC.cs:13671
        assert_eq!(catch_item(367, 0.0), 2157);
        assert_eq!(catch_item(374, 0.0), 2673);
        assert_eq!(catch_item(375, 0.0), 2673);
        assert_eq!(catch_item(377, 0.0), 2740);
        assert_eq!(catch_item(538, 0.0), 3563);
        assert_eq!(catch_item(539, 0.0), 3564);
        assert_eq!(catch_item(583, 0.0), 4068); // NPC.cs:16635-16642
        assert_eq!(catch_item(584, 0.0), 4069);
        assert_eq!(catch_item(585, 0.0), 4070);
        assert_eq!(catch_item(592, 0.0), 4274);
        assert_eq!(catch_item(593, 0.0), 4274);
        assert_eq!(catch_item(602, 0.0), 4359);
        assert_eq!(catch_item(603, 0.0), 4359);
        assert_eq!(catch_item(606, 0.0), 4363);
        assert_eq!(catch_item(607, 0.0), 4373);
        assert_eq!(catch_item(608, 0.0), 4374);
        assert_eq!(catch_item(609, 0.0), 4374);
        assert_eq!(catch_item(610, 0.0), 4375);
        assert_eq!(catch_item(611, 0.0), 4395);
        assert_eq!(catch_item(614, 0.0), 1338); // NPC.cs:16890
        assert_eq!(catch_item(626, 0.0), 4480); // NPC.cs:17066
        assert_eq!(catch_item(627, 0.0), 4482); // the gold overwrite :17069
        assert_eq!(catch_item(653, 0.0), 4845); // NPC.cs:17263
        assert_eq!(catch_item(654, 0.0), 4847);
        assert_eq!(catch_item(655, 0.0), 4849);
        assert_eq!(catch_item(661, 0.0), 4961);
        assert_eq!(catch_item(669, 0.0), 5132);
        assert_eq!(catch_item(671, 0.0), 5212);
        assert_eq!(catch_item(672, 0.0), 5300);
        assert_eq!(catch_item(673, 0.0), 5311);
        assert_eq!(catch_item(674, 0.0), 5312);
        assert_eq!(catch_item(675, 0.0), 5313);
        assert_eq!(catch_item(677, 0.0), 5350);
        assert_eq!(catch_item(687, 0.0), 2121); // NPC.cs:17651
        assert_eq!(catch_item(688, 0.0), 5511);
        // The range rows.
        for t in 442..=448 {
            assert_eq!(catch_item(t, 0.0), 2889 + t - 442); // NPC.cs:14298-14383
        }
        for t in 484..=487 {
            assert_eq!(catch_item(t, 0.0), 3191 + t - 484); // NPC.cs:14627
        }
        for t in 595..=601 {
            assert_eq!(catch_item(t, 0.0), t - 595 + 4334); // NPC.cs:16737
        }
        assert_eq!(catch_item(604, 0.0), 4361); // NPC.cs:16779
        assert_eq!(catch_item(605, 0.0), 4362);
        assert_eq!(catch_item(612, 0.0), 4418); // NPC.cs:16875
        assert_eq!(catch_item(613, 0.0), 4419);
        assert_eq!(catch_item(616, 0.0), 4464); // NPC.cs:16916
        assert_eq!(catch_item(617, 0.0), 4465);
        for t in 639..=645 {
            assert_eq!(catch_item(t, 0.0), 4831 + t - 639); // NPC.cs:17236
        }
        for t in 646..=652 {
            assert_eq!(catch_item(t, 0.0), 4838 + t - 646); // NPC.cs:17248
        }
        // The butterfly's live-style re-derive (NPC.cs:45660).
        assert_eq!(catch_item(356, 1.0), 1994);
        assert_eq!(catch_item(356, 8.0), 2001);
        // A non-catchable kind converts to nothing.
        assert_eq!(catch_item(1, 0.0), 0);
        assert_eq!(catch_item(22, 0.0), 0);
    }

    #[test]
    fn s1_p_i36_the_release_whitelist_is_not_the_catch_list() {
        // Main.cs:9616-9704 — the catchItem carriers OUTSIDE npcCatchable.
        for t in [303, 337, 540, 230, 687] {
            assert!(catch_item(t, 0.0) > 0, "{t} carries a catch item");
            assert!(!npc_catchable(t), "{t} is NOT release-catchable");
        }
        // The set's own members (spot rows + the two loops).
        for t in [46, 55, 74, 148, 149, 356, 583, 584, 585, 614, 653, 654, 655, 688] {
            assert!(npc_catchable(t), "{t} is release-catchable");
        }
        for t in 442..=448 {
            assert!(npc_catchable(t)); // Main.cs:9701-9704
        }
        for t in 639..=655 {
            assert!(npc_catchable(t)); // Main.cs:9680-9696
        }
        assert!(!npc_catchable(22));
        assert!(!npc_catchable(1));
    }

    /// W4-c4 (the fish CATCH census): the nine style-16 swimmers against
    /// the two C# catch surfaces. `NPC.SetDefaults`' `catchItem` rows:
    /// ONLY the GoldGoldfish 592 (`NPC.cs:16691` → 4274), the Pupfish 607
    /// (`:16807` → 4373) and the Pufferfish 688 (`:17665` → 5511) carry
    /// one; the Dolphin 615 (`:16935-16947`) and the Orca 692
    /// (`:17753-17766`) write NO catchItem row (the `:8486` reset's 0),
    /// and neither is in `Main.npcCatchable` (`Main.cs:9612-9704` — the
    /// list jumps 614 → 616, and 692 never appears). The four enemies
    /// (57/157/241/465) carry none either. The fishing side never spawns
    /// them: `FishingCheck_RollEnemySpawns` (`Projectile.cs:20804-20835`)
    /// rolls only 682/620/621/586/587/618, and the item-drop populator
    /// (`GameContentFishDropPopulator.cs`) has no 4274/4373/5511 row —
    /// the three critters are NET-caught, not fished. WRITTEN, NOT RUN.
    #[test]
    fn w4_c4_the_fish_catch_census_matches_the_two_csharp_surfaces() {
        // The three critters: catchItem + the release whitelist.
        for (t, item) in [(592, 4274), (607, 4373), (688, 5511)] {
            assert_eq!(catch_item(t, 0.0), item, "{t} catchItem");
            assert!(npc_catchable(t), "{t} is release-catchable");
        }
        // The Dolphin + the Orca: NO catch row, NOT release-catchable.
        for t in [615, 692] {
            assert_eq!(catch_item(t, 0.0), 0, "{t} has no catchItem row");
            assert!(!npc_catchable(t), "{t} is NOT in Main.npcCatchable");
        }
        // The four enemies: no catch row either.
        for t in [57, 157, 241, 465] {
            assert_eq!(catch_item(t, 0.0), 0, "{t} has no catchItem row");
            assert!(!npc_catchable(t), "{t} is NOT release-catchable");
        }
        // The release round-trip: the three critters' kinds resolve
        // through the bestiary net ids (the W4-c4 entries), so
        // `release_npc`'s roster gap no longer eats them; the release
        // plan is the default arm (spawn + owner only, `NPC.cs:81135`).
        let mut rng = UnifiedRandom::new(3);
        for t in [592, 607, 688] {
            let plan = release_plan(t, 0, 1, &mut rng);
            assert_eq!(plan.spawn_type, t);
            assert_eq!(plan.ai2, None);
            assert!(!plan.target_closest);
            assert!(
                crate::npc::kind_from_net_id(t).is_some(),
                "{t} resolves to a ported kind (the release spawns)"
            );
        }
        // The fishing side: the item-drop table carries NO critter row
        // (4274/4373/5511 appear nowhere in `vanilla_drop_rules` — the
        // populator's Ocean/Desert arms drop fish ITEMS, not the
        // critter-NPC converters), and the enemy roll's pools are
        // 682/620/621/586/587/618 (`roll_enemy_spawns`, the
        // `Projectile.cs:20819-20833` table) — never 615/688/692.
        let rules = tr_core::fishing::vanilla_drop_rules();
        for rule in &rules.rules {
            for &item in rule.items {
                assert!(
                    item != 4274 && item != 4373 && item != 5511,
                    "the fishing item table has no critter-NPC row ({item})"
                );
            }
        }
    }

    #[test]
    fn s1_p_i36_the_lava_bait_set_is_the_three_underworld_items() {
        // ItemID.cs:1078 — CreateBoolSet(4849, 4845, 4847).
        assert!(is_lava_bait(4845));
        assert!(is_lava_bait(4847));
        assert!(is_lava_bait(4849));
        assert!(!is_lava_bait(2015));
        assert!(!is_lava_bait(4068));
    }

    // ---- The catch verdicts (Player.cs:45170-45203) ----

    #[test]
    fn s1_p_i36_the_plain_net_burns_on_lava_bait() {
        // The hell butterfly 653 → item 4845: the plain net takes the
        // Hurt arm, the golden/fireproof nets catch it.
        let v = catch_verdict(1991, 4845, 653, 0.0, 100.0, 200.0);
        assert_eq!(
            v,
            CatchVerdict::LavaHurt {
                hit_dir: 1,
                npc_kind: 653
            }
        ); // npc left of player
        let v = catch_verdict(1991, 4845, 653, 0.0, 300.0, 200.0);
        assert_eq!(
            v,
            CatchVerdict::LavaHurt {
                hit_dir: -1,
                npc_kind: 653
            }
        ); // npc right
        assert_eq!(catch_verdict(3183, 4845, 653, 0.0, 100.0, 200.0), CatchVerdict::Catch);
        assert_eq!(catch_verdict(4821, 4849, 655, 0.0, 100.0, 200.0), CatchVerdict::Catch);
    }

    #[test]
    fn s1_p_i36_the_firefly_family_refuses_a_glowing_release() {
        // Player.cs:45191-45197 — 583/584/585 with ai[2] > 1 skip.
        for t in [583, 584, 585] {
            assert_eq!(catch_verdict(1991, 4068, t, 0.0, 0.0, 0.0), CatchVerdict::Catch);
            assert_eq!(catch_verdict(1991, 4068, t, 1.0, 0.0, 0.0), CatchVerdict::Catch);
            assert_eq!(catch_verdict(1991, 4068, t, 2.0, 0.0, 0.0), CatchVerdict::Skip);
        }
        // Every other catchable kind catches regardless of ai[2].
        assert_eq!(catch_verdict(1991, 2015, 74, 2.0, 0.0, 0.0), CatchVerdict::Catch);
    }

    #[test]
    fn s1_p_i36_the_catch_outcome_order_matches_catch_npc() {
        // NPC.cs:80863-80899 — the branch order: inactive → client →
        // frog → statue → convert.
        assert_eq!(catch_outcome(0, false, 2015, 74, false), CatchOutcome::Nothing);
        assert_eq!(catch_outcome(0, true, 0, 74, false), CatchOutcome::Nothing);
        assert_eq!(catch_outcome(1, true, 2015, 74, false), CatchOutcome::ClientSend);
        // The client arm wins over the statue/frog arms (netMode first).
        assert_eq!(catch_outcome(1, true, 2121, 687, true), CatchOutcome::ClientSend);
        assert_eq!(catch_outcome(0, true, 2121, 687, false), CatchOutcome::MysticFrog);
        assert_eq!(catch_outcome(2, true, 2121, 687, false), CatchOutcome::MysticFrog);
        assert_eq!(catch_outcome(0, true, 2019, 46, true), CatchOutcome::StatuePoof);
        assert_eq!(catch_outcome(0, true, 2015, 74, false), CatchOutcome::Convert);
        assert_eq!(catch_outcome(2, true, 261, 55, false), CatchOutcome::Convert);
    }

    // ---- The swing rectangle (Player.cs:45571-45662 + 51423-51560) ----

    #[test]
    fn s1_p_i36_the_plain_net_rect_walks_the_thirds() {
        // The Bug Net: frame 36×40, scale 1. Player at (1000, 2000), width
        // 20 (so position.X + width*0.5 = 1010), mount offset 0, facing
        // right, anim max 25.
        let row = net_row(1991).unwrap();
        // Swing START (anim 25 >= 25*0.666): itemLocation.X =
        // 1000 + 10 - (18 - 14) = 1006 (>32 → num3 14), Y = 2000 + 10.
        // Box 36×40 at (1006, 2010-40=1970); the start third: dir 1 →
        // X -= (int)(36*1.2)=43 → 963; W *= 2 → 72; Y -= (int)(40*0.4)=16
        // → 1954; H = (int)(40*1.4)=56.
        let (dont, x, y, w, h) = net_swing_rect(row, 1.0, 25, 25, 1000.0, 2000.0, 0.0, 20.0, 1);
        assert!(!dont);
        assert_eq!((x, y, w, h), (963, 1954, 72, 56));
        // Middle third (anim 12): loc X = 1010 + (18-18) = 1010,
        // Y = 2000 + 8 (>32 → 8). Box (1010, 2008-40=1968, 36, 40) — no adjust.
        let (_, x, y, w, h) = net_swing_rect(row, 1.0, 12, 25, 1000.0, 2000.0, 0.0, 20.0, 1);
        assert_eq!((x, y, w, h), (1010, 1968, 36, 40));
        // Swing END (anim 5 < 8.325): loc X = 1010 + (18-14) = 1014,
        // Y = 2024. Box (1014, 1984, 36, 40); end third: W=(int)50.4=50,
        // Y += 20 → 2004, H = 44.
        let (_, x, y, w, h) = net_swing_rect(row, 1.0, 5, 25, 1000.0, 2000.0, 0.0, 20.0, 1);
        assert_eq!((x, y, w, h), (1014, 2004, 50, 44));
    }

    #[test]
    fn s1_p_i36_the_left_facing_flips_the_rect() {
        let row = net_row(1991).unwrap();
        // Facing left, middle third: loc X = 1010 + (18-18)*(-1) = 1010;
        // the direction flip subtracts the width: 1010 - 36 = 974.
        let (_, x, y, w, h) = net_swing_rect(row, 1.0, 12, 25, 1000.0, 2000.0, 0.0, 20.0, -1);
        assert_eq!((x, y, w, h), (974, 1968, 36, 40));
        // End third, left: loc X = 1010 + (18-14)*(-1) = 1006; flip:
        // 1006-36 = 970; the end adjust X -= (int)(36*1.4-36)=14 → 956;
        // W = 50, Y = 2024-40+20 = 2004, H = 44.
        let (_, x, y, w, h) = net_swing_rect(row, 1.0, 5, 25, 1000.0, 2000.0, 0.0, 20.0, -1);
        assert_eq!((x, y, w, h), (956, 2004, 50, 44));
    }

    #[test]
    fn s1_p_i36_the_variant_scales_resize_the_rect() {
        // Golden net: frame 44×48, scale 1.15 → W=(int)50.6=50,
        // H=(int)55.2=55. Middle third loc X = 1010 + (22-18) = 1014,
        // Y = 2000+8; box (1014, 2008-55=1953, 50, 55).
        let row = net_row(3183).unwrap();
        let (_, x, y, w, h) = net_swing_rect(row, 1.15, 9, 18, 1000.0, 2000.0, 0.0, 20.0, 1);
        assert_eq!((x, y, w, h), (1014, 1953, 50, 55));
        // Fireproof net: frame 48×50, scale 0.85 → W=(int)40.8=40,
        // H=(int)42.5=42. The START third's num3 hits the >=48 band (18):
        // loc X = 1010 - (24-18) = 1004, Y = 2010; box (1004, 1968, 40, 42);
        // start: X -= (int)(40*1.2)=48 → 956; W=80; Y -= (int)(42*0.4)=16
        // → 1952; H=(int)58.8=58.
        let row = net_row(4821).unwrap();
        let (_, x, y, w, h) = net_swing_rect(row, 0.85, 21, 21, 1000.0, 2000.0, 0.0, 20.0, 1);
        assert_eq!((x, y, w, h), (956, 1952, 80, 58));
    }

    // ---- CanReleaseNPCs (NPC.cs:81042-81076) ----

    #[test]
    fn s1_p_i36_the_release_budget_gates() {
        // SP: num 0.75, one player → per-player (int)(200*0.75)=150.
        assert!(can_release_npcs(0, 0, 0, 1));
        assert!(can_release_npcs(0, 149, 149, 1)); // both strict <
        assert!(!can_release_npcs(0, 150, 0, 1)); // 150 < 150 false
        assert!(!can_release_npcs(0, 0, 150, 1));
        // Client: num 0.7 → the population cap 140, per-player 140.
        assert!(can_release_npcs(1, 139, 139, 1));
        assert!(!can_release_npcs(1, 140, 0, 1));
        // Two players: per-player (int)(200*0.75/2)=75.
        assert!(can_release_npcs(0, 10, 74, 2));
        assert!(!can_release_npcs(0, 10, 75, 2));
    }

    // ---- ReleaseNPC's switch (NPC.cs:81087-81139) ----

    #[test]
    fn s1_p_i36_the_firefly_release_glows_and_targets() {
        let mut rng = UnifiedRandom::new(1);
        for t in [583, 584, 585] {
            let plan = release_plan(t, 0, 1, &mut rng);
            assert_eq!(plan.spawn_type, t);
            assert_eq!(plan.ai2, Some(2.0)); // NPC.cs:81094
            assert!(plan.target_closest); // NPC.cs:81095
        }
    }

    #[test]
    fn s1_p_i36_the_butterfly_release_keeps_its_colour() {
        let mut rng = UnifiedRandom::new(1);
        let plan = release_plan(356, 5, 1, &mut rng);
        assert_eq!(plan.ai2, Some(5.0)); // NPC.cs:81101 — the placeStyle
        assert!(!plan.target_closest);
        // And the released style converts back to the same item
        // (NPC.cs:45660): 1994 + 5 - 1 = 1998.
        assert_eq!(catch_item(356, 5.0), 1998);
    }

    #[test]
    fn s1_p_i36_the_penguin_release_draws_one_next2() {
        // NPC.cs:81106 — `Type + Main.rand.Next(2)`: exactly one draw.
        let mut rng = UnifiedRandom::new(7);
        let witness = rng.clone();
        let plan = release_plan(148, 0, 1, &mut rng);
        assert!(plan.spawn_type == 148 || plan.spawn_type == 149);
        // The witness replay: one Next(2) consumed, nothing else.
        let mut replay = witness;
        let roll = replay.next_range(0, 2);
        assert_eq!(plan.spawn_type, 148 + roll);
        assert_eq!(rng, replay, "exactly one Next(2) draw");
    }

    #[test]
    fn s1_p_i36_the_explosive_bunny_release_faces_and_statues() {
        let mut rng = UnifiedRandom::new(1);
        // Style 0: the player's direction.
        let plan = release_plan(614, 0, -1, &mut rng);
        assert_eq!(plan.direction, Some(-1));
        assert!(!plan.statue_form);
        // Style 1/2 force the direction (NPC.cs:81122-81129).
        assert_eq!(release_plan(614, 1, -1, &mut rng).direction, Some(1));
        assert_eq!(release_plan(614, 2, 1, &mut rng).direction, Some(-1));
        // Style > 2: the statue form, style -= 2 (NPC.cs:81116-81121).
        let plan = release_plan(614, 3, 1, &mut rng);
        assert!(plan.statue_form);
        assert_eq!(plan.direction, Some(1)); // 3-2=1 → dir 1
        let plan = release_plan(614, 4, 1, &mut rng);
        assert!(plan.statue_form);
        assert_eq!(plan.direction, Some(-1)); // 4-2=2 → dir -1
    }

    /// c4539/c4540/c4541 — `NPC.cs:81119-81121`: the statue-form 614 release
    /// (`Style > 2`) sets `SpawnedFromStatue` AND `CanBeReplacedByOtherNPCs`;
    /// the plain form leaves both false.
    #[test]
    fn c4539_statue_form_bunny_release_sets_replaceable_flag() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::npc::NpcKind;
        let mut app = flow_app(None, vec![], vec![]);
        let who = app.local_id as u8;
        release_npc(&mut app, 1000, 1000, 614, 4, who);
        let n = app.npcs.last().expect("the statue-form bunny spawns");
        assert_eq!(n.kind, NpcKind::ExplosiveBunny);
        assert!(n.spawned_from_statue, "NPC.cs:81119");
        assert!(n.can_be_replaced_by_other_npcs, "NPC.cs:81120");
        let mut app = flow_app(None, vec![], vec![]);
        let who = app.local_id as u8;
        release_npc(&mut app, 1000, 1000, 614, 0, who);
        let n = app.npcs.last().expect("the plain bunny spawns");
        assert!(!n.spawned_from_statue);
        assert!(!n.can_be_replaced_by_other_npcs);
    }

    /// W4-c8 sweep — the nine aiStyle-66 kinds in the catch chain: the
    /// catchItem rows (already pinned in the i36 matrix — re-pinned here
    /// per kind against the SetDefaults citations), the release
    /// whitelist (375 the ONE non-member — the digger has a catchItem
    /// but is NOT in `Main.npcCatchable`, `Main.cs:9612-9704` has no
    /// 375 row), the verdict (none is lava bait or the 583-family —
    /// every net catches), the release plan (the default arm — spawn +
    /// owner only, NO draws) and the cage-item round trip (the item's
    /// `makeNPC` row spawns the SAME kind back — the itemdata rows).
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c8_the_nine_crawlers_ride_the_catch_chain() {
        use crate::npc::{NpcKind, kind_from_net_id};
        // (vanilla type, catchItem, NpcKind, release-catchable) —
        // NPC.cs:13596 (357→2002), :13813/:13832 (374/375→2673),
        // :14383 (448→2895), :14627 (484-487→3191+type-484),
        // :16834 (606→4363).
        let rows: [(i32, i32, NpcKind, bool); 9] = [
            (357, 2002, NpcKind::Worm, true),
            (374, 2673, NpcKind::TruffleWorm, true),
            (375, 2673, NpcKind::TruffleWormDigger, false),
            (448, 2895, NpcKind::GoldWorm, true),
            (484, 3191, NpcKind::EnchantedNightcrawler, true),
            (485, 3192, NpcKind::Grubby, true),
            (486, 3193, NpcKind::Sluggy, true),
            (487, 3194, NpcKind::Buggy, true),
            (606, 4363, NpcKind::Maggot, true),
        ];
        let mut rng = UnifiedRandom::new(3);
        for (ty, item, kind, catchable) in rows {
            // The catch conversion row.
            assert_eq!(catch_item(ty, 0.0), item, "{ty} catchItem");
            // The release whitelist (Main.cs:9627/:9638/:9647-9650/
            // :9667 + the 442..=448 loop :9701-9704; NO 375 row).
            assert_eq!(npc_catchable(ty), catchable, "{ty} npcCatchable");
            // The verdict: all three nets catch (no lava bait, no
            // 583-family gate — Player.cs:45184-45201).
            for net in [1991u16, 3183, 4821] {
                assert_eq!(
                    catch_verdict(net, item, ty, 0.0, 100.0, 200.0),
                    CatchVerdict::Catch,
                    "{ty} net {net}"
                );
            }
            // The CatchNPC branch: SP converts (the statue poof is the
            // SpawnedFromStatue arm, not a kind gate).
            assert_eq!(catch_outcome(0, true, item, ty, false), CatchOutcome::Convert);
            assert_eq!(catch_outcome(0, true, item, ty, true), CatchOutcome::StatuePoof);
            // The release plan: the default arm (NPC.cs:81135-81138) —
            // spawn + owner only, no ai2/target/direction/statue, and
            // NO RNG draw.
            let witness = rng.clone();
            let plan = release_plan(ty, 0, 1, &mut rng);
            assert_eq!(plan.spawn_type, ty, "{ty} releases as itself");
            assert_eq!(plan.ai2, None);
            assert!(!plan.target_closest);
            assert_eq!(plan.direction, None);
            assert!(!plan.statue_form);
            assert_eq!(rng, witness, "{ty} the default arm draws nothing");
            // The cage item's makeNPC row spawns the SAME kind back
            // (itemdata.rs: 2002→357, 2673→374, 2895→448, 3191-3194→
            // 484-487, 4363→606). NOTE 2673 releases the WALKER 374 —
            // the digger 375 is a Transform-only form (no item row).
            let make = crate::registry::make_npc(item as u16) as i32;
            let expect_type = if ty == 375 { 374 } else { ty };
            assert_eq!(make, expect_type, "item {item} makeNPC");
            let (k, _) = kind_from_net_id(make).expect("the released kind is ported");
            if ty != 375 {
                assert_eq!(k, kind, "{ty} round-trips through its cage item");
            }
        }
    }

    #[test]
    fn s1_p_i36_the_release_position_gates() {
        // Player.cs:44486-44505 — the 614 arm ignores reach/solid.
        let p = release_position(614, false, true, 100.0, 2042.0, Vec2::new(500.0, 500.0));
        assert_eq!(p, Some((100, 2042)));
        // The generic arm: reach + non-solid, truncated mouse.
        let p = release_position(583, true, false, 100.0, 2042.0, Vec2::new(500.9, 500.9));
        assert_eq!(p, Some((500, 500)));
        assert_eq!(release_position(583, false, false, 100.0, 2042.0, Vec2::ZERO), None);
        assert_eq!(release_position(583, true, true, 100.0, 2042.0, Vec2::ZERO), None);
    }

    // ---- The temporary catchable immunity (NPC.cs:91773-91796) ----

    #[test]
    fn s1_p_i36_the_wild_critter_friendliness_lasts_90_ticks() {
        // A wild goldfish (55, npcCatchable) starts friendly with the
        // 90-tick counter (NPC.cs:17895-17899); each tick decrements and
        // keeps friendly true until the counter empties.
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 0.0, 0.0, 1, 0.0);
        assert_eq!(n.catchable_immunity, 90);
        assert!(n.friendly);
        for _ in 0..90 {
            tick_catchable_immunity(&mut n);
            assert!(n.friendly);
        }
        assert_eq!(n.catchable_immunity, 0);
        tick_catchable_immunity(&mut n);
        assert!(!n.friendly, "the 91st tick flips friendly off");
        assert!(n.net_update, "the flip arms netUpdate (NPC.cs:91791-91794)");
    }

    #[test]
    fn s1_p_i36_a_released_critter_is_never_friendly() {
        // NPC.cs:91777-91780 — releaseOwner != 255 || SpawnedFromStatue
        // zeroes the counter.
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 0.0, 0.0, 1, 0.0);
        n.release_owner = 0;
        tick_catchable_immunity(&mut n);
        assert_eq!(n.catchable_immunity, 0);
        assert!(!n.friendly);
        // The statue form too.
        let mut s = Npc::new(crate::npc::NpcKind::Goldfish, 0.0, 0.0, 1, 0.0);
        s.spawned_from_statue = true;
        tick_catchable_immunity(&mut s);
        assert!(!s.friendly);
        // A non-catchable kind is untouched.
        let mut z = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        let was = z.friendly;
        tick_catchable_immunity(&mut z);
        assert_eq!(z.friendly, was);
    }

    // ---- W4-g61 wiring: the statue-poof / frog-poof visuals ----

    /// `NPC.cs:80882-80889` — the statue-spawned critter catch poofs at
    /// `Center - (20,20)` through the g61 module on the `UpdatePlayers`
    /// stream (the catch runs inside `Player.ItemCheck`, `Main.cs:18034`),
    /// deactivates with NO item. Stream parity: the live catch's
    /// `UpdatePlayers` stream ends exactly where a scratch-pool replay of
    /// `poof_of_smoke` at the same anchor ends (the gore/dust allocator
    /// draws ride the same stream), and the ten type-16 dust land.
    #[test]
    fn w4_g61_the_statue_catch_poofs_on_the_update_players_stream() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        // A world big enough that the poof's gores stay in-world (the
        // gore allocator deactivates out-of-world spawns, Gore.cs:1531).
        app.world = tr_core::World::new("poof".into(), 40, 40);
        app.world.compute_column_surface();
        // The live-frame dust gate: a fresh fixture's `maxDustToDraw` is 0
        // (the adaptive gfx loop has not run), which makes `NewDust`'s
        // pressure bands refuse almost every spawn. Pin the loaded value.
        app.gfx_quality.max_dust_to_draw = 6000;
        // A statue-spawned goldfish (the one ported catchable kind) at a
        // known box; the catch anchor is its centre minus (20,20).
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 100.0, 100.0, 1, 0.0);
        n.spawned_from_statue = true;
        n.hp = n.max_hp;
        let (cx, cy) = n.center();
        let anchor = Vec2::new(cx - 20.0, cy - 20.0);
        app.npcs.push(n);
        let before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        assert!(catch_npc(&mut app, 0, 0), "the statue arm deactivates");
        assert!(app.items.is_empty(), "the statue poof spawns NO item");
        let after = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        // The replay: a scratch pool + the same ctx, the pre-catch stream.
        let ctx = app.spawn_ctx();
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        let mut replay = before;
        let mut env = crate::npc_spawn_visuals::SpawnVisualsEnv {
            world: &app.world,
            dust: &mut dust,
            dust_ctx: &ctx,
            gore: &mut gore,
            rng: &mut replay,
            play_sound: &mut |_, _, _, _, _| {},
        };
        crate::npc_spawn_visuals::poof_of_smoke(&mut env, anchor);
        assert_eq!(after, replay, "the poof's draws ride UpdatePlayers");
        // The ten type-16 smoke dust landed (alpha 100, scale 1.5).
        let live: Vec<_> = app.dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 10, "ten type-16 dust");
        for d in live {
            assert_eq!(d.dust_type, 16);
            assert_eq!(d.alpha, 100);
            // `NewDust`'s scale jitter is `1.5 * (1 + Next(-20,21)*0.01)`.
            assert!(
                (1.5 * 0.8 - 1e-4..=1.5 * 1.2 + 1e-4).contains(&d.scale),
                "scale {}",
                d.scale
            );
        }
        // The 3-6 smoke gores (11-13) at scale 0.7.
        let gores: Vec<_> = app.gore.slots().iter().filter(|g| g.active).collect();
        assert!((3..=6).contains(&gores.len()));
        for g in gores {
            assert!((11..14).contains(&g.gore_type));
            assert_eq!(g.scale, 0.7);
        }
    }

    /// W4-d127 chain item 3 — the BIRD catch chain census
    /// (c4/c7 pattern): every style-24 catchable bird's `catch_item`
    /// row matches BOTH the module's `STYLE24_BIRDS` census row and
    /// the C# SetDefaults citation; the produced item exists in
    /// `itemdata::ITEMS` with `make_npc` pointing BACK at the same
    /// type (the release round-trip); the release whitelist agrees
    /// (`Main.cs:9612-9704` — the mimic 689 is NOT catchable, its
    /// reveal is the Transform, chain item 1). WRITTEN NOT RUN.
    #[test]
    fn the_bird_catch_rows_round_trip_through_the_item_table() {
        // (type, catchItem, C# citation) — NPC.cs:9800/:9804/:9808,
        // :14298 (the 442..448 gold row), :16899, :17551/:17565/
        // :17579/:17593/:17607.
        let rows = [
            (74, 2015), (297, 2016), (298, 2017), (442, 2889), (611, 4395),
            (671, 5212), (672, 5300), (673, 5311), (674, 5312), (675, 5313),
        ];
        for (ty, item) in rows {
            assert_eq!(catch_item(ty, 0.0), item, "type {ty} catch row");
            // The module's census row agrees (one source of truth).
            let m = crate::npc_ai_style24::STYLE24_BIRDS
                .iter()
                .find(|r| r.ty == ty)
                .unwrap();
            assert_eq!(m.catch_item, item, "type {ty} module row");
            // The release whitelist carries every catchable bird.
            assert!(npc_catchable(ty), "type {ty} is releasable");
            // The item exists and releases BACK into the same type
            // (`Item.makeNPC`, the SetDefaults item rows).
            let def = &crate::itemdata::ITEMS[item as usize];
            assert_eq!(def.id, item as u16);
            assert_eq!(def.make_npc, ty, "item {item} releases type {ty}");
            assert_eq!(def.tile, Some(724), "the critter-release use places via tile 724");
        }
        // The mimic: NO catchItem (NPC.cs:17711-17723 writes none),
        // NOT in the whitelist — the catch chain does not apply.
        assert_eq!(catch_item(689, 0.0), 0);
        assert!(!npc_catchable(689));
        // The 317 reveal target is not catchable either.
        assert_eq!(catch_item(317, 0.0), 0);
        assert!(!npc_catchable(317));
    }

    /// W4-d127 chain item 3 — the CAGE results census: every bird
    /// critter item has its Terrarium + critter → cage recipe in the
    /// generated table (`recipes_gen.rs`, the Recipe.cs SetupRecipes
    /// rows: BirdCage 2166 / BlueJayCage 2167 / CardinalCage 2168 /
    /// GoldBirdCage 3070 / OwlCage 4396 / ScarletMacawCage 5213 /
    /// BlueMacawCage 5301 / ToucanCage 5314 / YellowCockatielCage
    /// 5315 / GrayCockatielCage 5316), each requiring the Terrarium
    /// 2208 + the critter, no station (the C# registers them
    /// station-free). The cage ITEMS exist with their furniture
    /// tiles. WRITTEN NOT RUN.
    #[test]
    fn every_bird_critter_has_its_cage_recipe() {
        // (critter item, cage item, cage tile) — itemdata.rs rows.
        let cages = [
            (2015, 2166, 279), (2016, 2167, 280), (2017, 2168, 281),
            (2889, 3070, 358), (4395, 4396, 542), (5212, 5213, 632),
            (5300, 5301, 640), (5311, 5314, 643), (5312, 5315, 644),
            (5313, 5316, 645),
        ];
        for (critter, cage, tile) in cages {
            let recipe = crate::craft::RECIPES
                .iter()
                .find(|r| r.create == (cage as u16, 1))
                .unwrap_or_else(|| panic!("cage {cage} recipe missing"));
            assert!(
                recipe.required.contains(&crate::craft::Requirement::item(2208, 1)),
                "cage {cage} needs the Terrarium"
            );
            assert!(
                recipe.required.contains(&crate::craft::Requirement::item(critter as u16, 1)),
                "cage {cage} needs critter {critter}"
            );
            assert!(recipe.stations.is_empty(), "cage {cage} is station-free");
            let def = &crate::itemdata::ITEMS[cage as usize];
            assert_eq!(def.id, cage as u16);
            assert_eq!(def.tile, Some(tile), "cage {cage} furniture tile");
        }
    }

    /// c4517 — the net swing start uses the post-decrement convention
    /// (`app.swing = max - 1` ticks, `attack_cd = 0`) and no stale
    /// `attack_cd` refuses the use (`Player.cs:43143`/`:52402`).
    #[test]
    fn c4517_bug_net_starts_with_the_post_decrement_swing() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("net".into(), 64, 64);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 1991,
            name: "",
            count: 1,
            prefix: 0,
        };
        app.mine_down = true;
        app.swing = 0.0;
        app.attack_cd = 5.0;
        app.reuse_delay = 0.0;
        app.item_time = 0.0;
        assert!(update_bug_net(&mut app));
        assert_eq!((app.swing_max * 60.0).round() as i32, 25);
        assert_eq!((app.swing * 60.0).round() as i32, 24, "max - 1 on the start tick");
        assert_eq!(app.attack_cd, 0.0, "StartActualUse resets attackCD");
    }

    /// c0523 — `NPC.CatchNPC` wraps `Item.NewItem` in
    /// `DefaultAssignNewItemsToPlayer(who)` (`NPC.cs:80892-80895`): the drop
    /// gets `enemyGrabDelayTime = DefaultGrabDelay` in every mode
    /// (`Item.cs:41945-41952`) and, on a host, the catcher reservation
    /// (`ReserveFor(who, 100)` → `net_reserved` hold + `22 ItemOwner`).
    #[test]
    fn c0523_caught_critter_drop_reserves_for_the_catcher() {
        use crate::app::flow::front_flow_tests::flow_app;
        let new_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = tr_core::World::new("catch".into(), 64, 64);
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 100.0;
            p.y = 100.0;
            app.player = Some(p);
            let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 50.0, 100.0, 1, 0.0);
            n.hp = n.max_hp;
            app.npcs.push(n);
            app
        };
        // Single-player: the monster-grab clock is armed, no host hold.
        let mut app = new_app();
        assert!(catch_npc(&mut app, 0, 0));
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 261, "goldfish catch item");
        assert_eq!(
            app.items[0].enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY,
            "`Item.cs:41949-41952` ReserveForLocalPlayer arm"
        );
        assert!(app.net_reserved.is_empty(), "SP has no host reservation");
        // Host: who=1 propagates into the reservation hold and the 22 body.
        let mut app = new_app();
        app.net = crate::app::NetRole::Host(
            crate::net::Server::start(0, String::new()).unwrap(),
        );
        assert!(catch_npc(&mut app, 0, 1));
        assert_eq!(app.items.len(), 1);
        assert_eq!(
            app.items[0].enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY
        );
        assert_eq!(
            app.net_reserved.get(&0),
            Some(&(1u8, crate::item::DEFAULT_GRAB_DELAY as u32)),
            "ReserveFor(who, DefaultGrabDelay) (`WorldItem.cs:282-294`)"
        );
    }

    // ---- c0522: the statue-poof `106` broadcast ----

    /// `NPC.cs:80888`: `NetMessage.SendData(106, -1, -1, null,
    /// (int)vector.X, vector.Y)` → `new HalfVector2(number, number2)`
    /// (`NetMessage.cs:1430-1431`): the int `number` field truncates X
    /// toward zero, `number2` keeps the raw float Y.
    #[test]
    fn c0522_statue_poof_packet_truncates_x_only() {
        let pkt = poof_of_smoke_packet(Vec2::new(100.75, 50.25));
        let (x, y) = crate::net::unpack_half_vector2(pkt.packed);
        assert_eq!(x, 100.0, "X truncates through the int `number` field");
        assert_eq!(y, 50.25, "Y keeps its fraction");
        assert_eq!(pkt.packed, crate::net::pack_half_vector2(100.0, 50.25));
    }

    /// Reads framed packets from a loopback peer until the socket goes quiet,
    /// returning the packed `106` (`S2c::PoofOfSmoke`) payloads seen.
    fn c0522_read_poof_packets(sock: &mut std::net::TcpStream) -> Vec<u32> {
        use std::io::Read;
        sock.set_read_timeout(Some(std::time::Duration::from_millis(400)))
            .unwrap();
        let mut packed = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            if sock.read_exact(&mut hdr).is_err() {
                break;
            }
            let len = u16::from_le_bytes(hdr) as usize;
            if len < 3 {
                break;
            }
            let mut body = vec![0u8; len - 2];
            if sock.read_exact(&mut body).is_err() {
                break;
            }
            if body[0] == crate::net::id::POOF_OF_SMOKE {
                if let Some(crate::net::S2c::PoofOfSmoke(p)) =
                    crate::net::S2c::decode(body[0], &mut crate::net::NetReader::new(&body[1..]))
                {
                    packed.push(p.packed);
                }
            }
        }
        packed
    }

    /// c0522 host path: the statue poof still poofs locally, spawns NO item
    /// and re-broadcasts the `106` (`S2c::PoofOfSmoke`) at `Center - (20,20)`
    /// (`NPC.cs:80884-80888`). Observed through a loopback peer on the host
    /// server; with the role `Off` no `106` is emitted. (c4544)
    #[test]
    fn c0522_statue_poof_broadcasts_on_the_host() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("poof".into(), 40, 40);
        app.world.compute_column_surface();
        app.gfx_quality.max_dust_to_draw = 6000;
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut peer = std::net::TcpStream::connect(server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the loopback peer registered");
        // The `SendData` fan-out gate: State 10 opens `slot.broadcast`.
        server.set_state(1, crate::net::slot_state::IN_WORLD);
        app.net = crate::app::NetRole::Host(server);
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 100.0, 100.0, 1, 0.0);
        n.spawned_from_statue = true;
        n.hp = n.max_hp;
        let (cx, cy) = n.center();
        app.npcs.push(n);
        assert!(catch_npc(&mut app, 0, 0), "the statue arm deactivates");
        assert!(app.items.is_empty(), "the statue poof spawns NO item");
        let expected =
            crate::net::pack_half_vector2((cx - 20.0) as i32 as f32, cy - 20.0);
        let got = c0522_read_poof_packets(&mut peer);
        assert_eq!(got, vec![expected], "the host broadcasts `106` at Center-(20,20)");

        // `NetRole::Off` (SP): the same catch on a live server it is NOT
        // attached to emits no `106` at all.
        let off_server = crate::net::Server::start(0, String::new()).unwrap();
        let mut off_peer = std::net::TcpStream::connect(off_server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while off_server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(off_server.client_count(), 1, "the observer peer registered");
        off_server.set_state(1, crate::net::slot_state::IN_WORLD);
        let mut sp = flow_app(None, vec![], vec![]);
        sp.world = tr_core::World::new("poof".into(), 40, 40);
        sp.world.compute_column_surface();
        sp.gfx_quality.max_dust_to_draw = 6000;
        sp.net = crate::app::NetRole::Off;
        let mut sn = Npc::new(crate::npc::NpcKind::Goldfish, 100.0, 100.0, 1, 0.0);
        sn.spawned_from_statue = true;
        sn.hp = sn.max_hp;
        sp.npcs.push(sn);
        assert!(catch_npc(&mut sp, 0, 0), "the SP statue arm deactivates");
        assert!(sp.items.is_empty(), "the SP statue poof spawns NO item");
        assert!(
            c0522_read_poof_packets(&mut off_peer).is_empty(),
            "no `106` leaves the Off role"
        );
    }

    /// Reads framed packets from a loopback peer until the socket goes quiet.
    fn c4520_read_frames(sock: &mut std::net::TcpStream) -> Vec<crate::net::S2c> {
        use std::io::Read;
        sock.set_read_timeout(Some(std::time::Duration::from_millis(400)))
            .unwrap();
        let mut frames = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            if sock.read_exact(&mut hdr).is_err() {
                break;
            }
            let len = u16::from_le_bytes(hdr) as usize;
            if len < 3 {
                break;
            }
            let mut body = vec![0u8; len - 2];
            if sock.read_exact(&mut body).is_err() {
                break;
            }
            if let Some(f) = crate::net::S2c::decode(
                body[0],
                &mut crate::net::NetReader::new(&body[1..]),
            ) {
                frames.push(f);
            }
        }
        frames
    }

    /// c4520/c4525-c4528: the host `70` dispatch runs with `app.net` swapped
    /// to `NetRole::Off` (`poll_net`, `netglue.rs:725`); `catch_npc_host`
    /// still broadcasts the `22 ItemOwner` for the remote catcher's Convert
    /// (`NPC.cs:80892-80895`, `WorldItem.cs:292-294`) and the live drop's
    /// `grabDelayPlayer`/`grabDelayTime` (0/0, `WorldItem.cs:24-26`).
    #[test]
    fn c4520_remote_70_convert_broadcasts_22_under_off_role() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("catch".into(), 40, 40);
        app.net = crate::app::NetRole::Off;
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut peer = std::net::TcpStream::connect(server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the loopback peer registered");
        server.set_state(1, crate::net::slot_state::IN_WORLD);
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 50.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        assert!(catch_npc_host(&mut app, 0, 1, &server), "Convert deactivates");
        assert_eq!(
            app.net_reserved.get(&0),
            Some(&(1u8, crate::item::DEFAULT_GRAB_DELAY as u32))
        );
        let frames = c4520_read_frames(&mut peer);
        let owner = frames.iter().find_map(|f| match f {
            crate::net::S2c::ItemOwner(o) => Some(**o),
            _ => None,
        });
        assert_eq!(
            owner,
            Some(crate::net::ItemOwner {
                slot: 0,
                reserved_for: 1,
                hold: crate::item::DEFAULT_GRAB_DELAY as u32,
                grab_delay_player: 0,
                grab_delay: 0,
                x: app.items[0].pos.x,
                y: app.items[0].pos.y,
            }),
            "the `70` host dispatch broadcasts the 22 (C# ReserveFor)"
        );
    }

    /// c4520: the remote `70` statue-poof catch also broadcasts the `106`
    /// (`NPC.cs:80888`) while `app.net == NetRole::Off`.
    #[test]
    fn c4520_remote_70_statue_catch_broadcasts_106_under_off_role() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("poof".into(), 40, 40);
        app.world.compute_column_surface();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.net = crate::app::NetRole::Off;
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut peer = std::net::TcpStream::connect(server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the loopback peer registered");
        server.set_state(1, crate::net::slot_state::IN_WORLD);
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 100.0, 100.0, 1, 0.0);
        n.spawned_from_statue = true;
        n.hp = n.max_hp;
        let (cx, cy) = n.center();
        app.npcs.push(n);
        assert!(catch_npc_host(&mut app, 0, 1, &server), "deactivates");
        let expected = crate::net::pack_half_vector2((cx - 20.0) as i32 as f32, cy - 20.0);
        let frames = c4520_read_frames(&mut peer);
        let poofs: Vec<u32> = frames
            .iter()
            .filter_map(|f| match f {
                crate::net::S2c::PoofOfSmoke(p) => Some(p.packed),
                _ => None,
            })
            .collect();
        assert_eq!(poofs, vec![expected]);
    }

    /// c4531: `tile_in_reach_rect` uses the live `p.width` (mounts override
    /// it), not the constant `WIDTH` (`TileReachCheckSettings.cs:59`).
    #[test]
    fn c4531_tile_in_reach_uses_live_player_width() {
        let w = tr_core::World::new("reach".into(), 64, 64);
        let mut p = crate::player::Player::spawn(&w);
        p.x = 100.0;
        p.y = 100.0;
        // width 20: HX = ceil((100+20)/16)-1 = 7; width 8: ceil(108/16)-1 = 6.
        assert!(tile_in_reach_rect(&p, 7, 7, 0, 0, 0));
        p.width = 8.0;
        assert!(!tile_in_reach_rect(&p, 7, 7, 0, 0, 0), "live width shrinks HX");
        assert!(tile_in_reach_rect(&p, 6, 7, 0, 0, 0));
    }

    /// c4519: catching a Mystic Frog (687) teleports it to a found spot
    /// (`NPC.cs:80848-80853`) keeping it active (`teleport_time` latched,
    /// style 13), and only poofs + deactivates when no spot is found
    /// (`:80855-80860`).
    #[test]
    fn c4519_caught_mystic_frog_teleports_or_poofs() {
        use crate::app::flow::front_flow_tests::flow_app;
        // Success: solid ground at y = 15 within 15 tiles of the frog.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("frog".into(), 64, 64);
        app.gfx_quality.max_dust_to_draw = 6000;
        for x in 0..64 {
            for y in 15..64 {
                let i = app.world.index(x, y);
                app.world.tiles[i] = tr_core::Tile { kind: 1, ..Default::default() };
                app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 800.0;
        p.y = 100.0;
        app.player = Some(p);
        let mut n = Npc::new(crate::npc::NpcKind::BoundTownSlimeYellow, 200.0, 150.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        assert!(!catch_npc(&mut app, 0, 0), "a teleported frog stays active");
        assert!(app.items.is_empty(), "no item");
        assert_eq!(app.npcs[0].y, 15.0 * 16.0 - 20.0, "stands on the ground row");
        assert_eq!(app.npcs[0].teleport_time, 1.0);
        assert_eq!(app.npcs[0].teleport_style_id, 13);

        // Failure: no solid tile anywhere → poof + deactivate.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("frog".into(), 40, 40);
        app.world.compute_column_surface();
        app.gfx_quality.max_dust_to_draw = 6000;
        let mut n = Npc::new(crate::npc::NpcKind::BoundTownSlimeYellow, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        assert!(catch_npc(&mut app, 0, 0), "the no-spot fallback deactivates");
        assert!(app.items.is_empty());
        assert_eq!(app.npcs[0].teleport_time, 0.0);
    }

    // ---- c0525: the critter swing's tileSpeed arm + the census gate ----

    /// `Player.ApplyItemAnimation`'s `createTile >= 0` arm
    /// (`Player.cs:4473-4476`): the critter items are `createTile = 724`
    /// (`Item.cs:40217-40228`), so `SetItemAnimation(useAnimation, tileSpeed)`
    /// scales the swing — the Builder buff's `+0.25` (`:15229`) turns the
    /// Goldfish item's 15-frame swing into `(int)(15 * 1/1.25) = 12`.
    #[test]
    fn c0525_critter_swing_scales_with_tile_speed() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("critter".into(), 64, 64);
        let mut p = crate::player::Player::spawn(&app.world);
        p.tile_speed_bonus = 0.25;
        app.player = Some(p);
        let held = crate::item::ItemSlot {
            kind: 261,
            name: "",
            count: 1,
            prefix: 0,
        };
        let ticks = |s: f32| (s * 60.0).round() as i32;
        assert_eq!(ticks(critter_swing_secs(&app, held)), 12);
        app.player.as_mut().unwrap().tile_speed_bonus = 0.0;
        assert_eq!(ticks(critter_swing_secs(&app, held)), 15);
    }

    /// `CanReleaseNPCs` gates the use START only (`Player.cs:52777`
    /// `CanUseItem`): an ongoing swing is not re-gated (`:44035`) — the
    /// release runs `ApplyItemTime` (`:44501`) and then `NPC.ReleaseNPC`'s
    /// own gate (`:81085`) refuses the spawn at the full 150 census.
    #[test]
    fn c0525_census_gates_the_use_start_not_an_ongoing_swing() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::npc::NpcKind;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("critter".into(), 64, 64);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 160.0;
        app.player = Some(p);
        // 150 live in SP hits the strict-`<` cap (`NPC.cs:81070`: 150 < 150
        // false).
        for i in 0..150 {
            let mut n = Npc::new(NpcKind::Goldfish, 10.0 * (i + 1) as f32, 10.0, 1, 0.0);
            n.hp = n.max_hp;
            app.npcs.push(n);
        }
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 261,
            name: "",
            count: 2,
            prefix: 0,
        };
        app.mine_down = true;
        app.swing = 0.0;
        app.attack_cd = 0.0;
        app.reuse_delay = 0.0;
        app.item_time = 0.0;
        // 1. No swing running: the census refuses the use start → no swing,
        // no consumption.
        assert!(update_critter_release(&mut app, Vec2::new(170.0, 181.0)));
        assert_eq!(app.swing, 0.0, "the census refusal starts no swing");
        assert_eq!(app.inventory[app.selected].count, 2, "the use was not consumed");
        assert_eq!(app.npcs.len(), 150);
        // 2. A swing already running: the release still fires — the item
        // time arms before ReleaseNPC's own census refusal.
        app.swing = 0.25;
        app.swing_max = 0.25;
        assert!(update_critter_release(&mut app, Vec2::new(170.0, 181.0)));
        assert!(
            app.item_time > 0.0,
            "ApplyItemTime ran before ReleaseNPC's refusal"
        );
        assert_eq!(app.npcs.len(), 150, "ReleaseNPC's own gate refused the spawn");
        assert_eq!(app.inventory[app.selected].count, 1, "the stack drained");
    }

    // ---- c0526: the Simple tile-reach rectangle ----

    /// `Player.IsInTileInteractionRange` (`Player.cs:32320-32324`) over
    /// `TileReachCheckSettings.Simple` (`TileReachCheckSettings.cs:16-20`,
    /// `:53-62`) → `Collision.InTileBounds` (`Collision.cs:3792-3799`):
    /// the player's tile box ± `tileRangeX/Y` (clamped at 20), inclusive.
    #[test]
    fn c0526_critter_release_reach_is_the_simple_rectangle() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("critter".into(), 64, 64);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 160.0;
        assert_eq!((p.tile_range_x() as i32, p.tile_range_y() as i32), (5, 3));
        // LX = (160/16) - 5 = 5; HX = ceil(180/16) - 1 + 5 = 16;
        // LY = 10 - 3 = 7; HY = ceil((160+42)/16) - 1 + 3 = 15.
        assert!(tile_in_reach_rect(&p, 5, 7, 5, 3, 0));
        assert!(tile_in_reach_rect(&p, 16, 15, 5, 3, 0));
        assert!(!tile_in_reach_rect(&p, 4, 7, 5, 3, 0));
        assert!(!tile_in_reach_rect(&p, 17, 15, 5, 3, 0));
        assert!(!tile_in_reach_rect(&p, 5, 6, 5, 3, 0));
        assert!(!tile_in_reach_rect(&p, 16, 16, 5, 3, 0));
        // The far corner (16, 15) is ~115 px from the centre (170, 181) —
        // outside the old circle radius (6*16 = 96) yet inside the Simple
        // rectangle (c0526).
        let (cx, cy) = p.center();
        let dx = 16.0 * TILE_PX + 8.0 - cx;
        let dy = 15.0 * TILE_PX + 8.0 - cy;
        assert!(dx * dx + dy * dy > (6.0 * TILE_PX).powi(2));
    }

    // ---- c0527: NewNPC's For-the-Worthy variant roll ----

    /// `NPC.cs:81731-81741`: `if (Main.getGoodWorld && Main.rand.Next(3)
    /// != 0) { if (Type == 46) Type = 614; if (Type == 62) Type = 66; }` —
    /// one `Next(3)` on the caller's stream per release, only on a
    /// For-the-Worthy world.
    #[test]
    fn c0527_ftw_new_npc_roll_swaps_bunny_and_demon() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::npc::NpcKind;
        let ftw_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world
                .seeds
                .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            app
        };
        let nonzero = (0..64)
            .find(|&s| UnifiedRandom::new(s).next_max(3) != 0)
            .expect("a seed with a non-zero Next(3)");
        let zero = (0..64)
            .find(|&s| UnifiedRandom::new(s).next_max(3) == 0)
            .expect("a seed with a zero Next(3)");
        let who = ftw_app().local_id as u8;
        for (ty, swapped) in [(46, NpcKind::ExplosiveBunny), (62, NpcKind::VoodooDemon)] {
            let mut app = ftw_app();
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(nonzero);
            release_npc(&mut app, 1000, 1000, ty, 0, who);
            let n = app.npcs.last().expect("the swapped kind spawns");
            assert_eq!(n.kind, swapped, "type {ty} FTW swap");
            assert_eq!(n.release_owner, who);
            let mut replay = UnifiedRandom::new(nonzero);
            let _ = replay.next_max(3);
            assert_eq!(
                *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                replay,
                "exactly one Next(3) per NewNPC"
            );
        }
        // The zero roll keeps the original type and still spends the draw.
        let mut app = ftw_app();
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(zero);
        release_npc(&mut app, 1000, 1000, 46, 0, who);
        assert_eq!(app.npcs.last().unwrap().kind, NpcKind::Bunny);
        // Non-FTW: no draw at all.
        let mut app = flow_app(None, vec![], vec![]);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(nonzero);
        release_npc(&mut app, 1000, 1000, 46, 0, who);
        assert_eq!(app.npcs.last().unwrap().kind, NpcKind::Bunny);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            UnifiedRandom::new(nonzero),
            "no FOR_THE_WORTHY → no NewNPC variant draw"
        );
    }

    /// A09-0025 — `NPC.cs:80873-80877, 81081-81084`; `Main.cs:17170, 17555,
    /// 18012`: in C# host&play the local player is a netMode-1 client
    /// (ItemCheck draws nothing; it only sends 70/71) and the server runs the
    /// conversion on bare `Main.rand`. The port folds that server conversion
    /// into the host's local ItemCheck, so on `NetRole::Host` (`net_mode == 2`)
    /// catch and release must draw on `rngs.global()` and leave
    /// `UpdatePlayers` untouched; SP (`net_mode == 0`) keeps `UpdatePlayers`.
    #[test]
    fn a09_0025_host_local_catch_release_and_frog_draw_on_global() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::app::{NetRole, RngKey};
        use crate::npc::NpcKind;

        let base_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = tr_core::World::new("a09_0025".into(), 64, 64);
            app.gfx_quality.max_dust_to_draw = 6000;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 100.0;
            p.y = 100.0;
            app.player = Some(p);
            app
        };
        let host_app = || {
            let mut app = base_app();
            app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
            app
        };

        // Host catch (Convert): Item.NewItem's draws land on global.
        let mut app = host_app();
        let mut n = Npc::new(NpcKind::Goldfish, 50.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        *app.rngs.global() = UnifiedRandom::new(11);
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(22);
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        let who = app.local_id as u8;
        assert!(catch_npc(&mut app, 0, who), "Convert deactivates");
        assert_eq!(app.items.len(), 1);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "host conversion leaves UpdatePlayers untouched"
        );
        let (cx, cy) = app.player.as_ref().unwrap().center();
        let centre = Vec2::new(cx as i32 as f32, cy as i32 as f32);
        let mut expected = g_before.clone();
        let mut scratch: Vec<crate::item::ItemDrop> = Vec::new();
        crate::world_sim::items::spawn_item_drop_centre(
            &mut scratch,
            &mut expected,
            261,
            1,
            centre,
        );
        assert_eq!(*app.rngs.global(), expected, "host item spawn draws on global");

        // Host release (148 penguin, Next(2)): global advances.
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        let who = app.local_id as u8;
        release_npc(&mut app, 1000, 1000, 148, 0, who);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "host release leaves UpdatePlayers untouched"
        );
        let mut expected = g_before;
        let _ = expected.next_range(0, 2);
        assert_eq!(*app.rngs.global(), expected, "host 148 Next(2) lands on global");

        // Host mystic frog (687): spot search + NPC.Teleport(13) dust/cue all
        // draw on bare global; the UpdatePlayers slot is restored untouched.
        let mut app = host_app();
        for x in 0..64 {
            for y in 15..64 {
                let i = app.world.index(x, y);
                app.world.tiles[i] = tr_core::Tile { kind: 1, ..Default::default() };
                app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 800.0;
        p.y = 100.0;
        app.player = Some(p);
        let mut f = Npc::new(NpcKind::BoundTownSlimeYellow, 200.0, 150.0, 1, 0.0);
        f.hp = f.max_hp;
        app.npcs.push(f);
        let who = app.local_id as u8;
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        assert!(!catch_npc(&mut app, 0, who), "frog teleports, stays active");
        assert_eq!(app.npcs[0].teleport_time, 1.0, "NPC.Teleport(13) ran");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "host frog path leaves UpdatePlayers untouched"
        );
        assert_ne!(
            *app.rngs.global(),
            g_before,
            "host frog spot search + teleport draws land on global"
        );

        // SP control: catch + release draw on UpdatePlayers, not global.
        let mut app = base_app();
        let mut n = Npc::new(NpcKind::Goldfish, 50.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        let who = app.local_id as u8;
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        assert!(catch_npc(&mut app, 0, who));
        assert_eq!(*app.rngs.global(), g_before, "SP catch leaves global untouched");
        assert_ne!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "SP catch draws on UpdatePlayers"
        );
        let who = app.local_id as u8;
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        release_npc(&mut app, 1000, 1000, 148, 0, who);
        assert_eq!(*app.rngs.global(), g_before, "SP release leaves global untouched");
        let mut expected = up_before;
        let _ = expected.next_range(0, 2);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expected,
            "SP 148 Next(2) draws on UpdatePlayers"
        );
    }

    /// A09-0026 — `MessageBuffer.cs:3184-3203`, `Main.cs:17170, 17555, 18012`,
    /// `NPC.cs:80894, 81106, 81734`: the host's `70` `CatchNPC` and `71`
    /// `ReleaseNPC` run from `Netplay.UpdateInMainThread()` (GetData) BEFORE
    /// `DoUpdateInWorld`'s `SwapRandom("DoUpdateInWorld")`, so the server's
    /// draws (`Item.NewItem`, `Next(2)`, FTW `Next(3)`) land on bare
    /// `Main.rand`. `host_event` runs under poll_net's swapped-out `Off` role
    /// (`netglue.rs:778`); the handler entry points thread it explicitly and
    /// must draw on `rngs.global()`, leaving `UpdatePlayers` untouched.
    #[test]
    fn a09_0026_host_70_71_handlers_draw_on_bare_global() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::app::{NetRole, RngKey};
        use crate::npc::NpcKind;

        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("a09_0026".into(), 64, 64);
        app.net = NetRole::Off; // poll_net's swap during host_event
        app.world.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);

        // 70 CatchNPC(Convert) from a remote catcher: Item.NewItem on global.
        let mut n = Npc::new(NpcKind::Goldfish, 50.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        *app.rngs.global() = UnifiedRandom::new(101);
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(202);
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        assert!(catch_npc_host(&mut app, 0, 1, &server), "70 Convert deactivates");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "70 leaves UpdatePlayers untouched"
        );
        let mut expected = g_before;
        let mut scratch: Vec<crate::item::ItemDrop> = Vec::new();
        crate::world_sim::items::spawn_item_drop_centre(
            &mut scratch,
            &mut expected,
            261,
            1,
            Vec2::new(0.0, 0.0),
        );
        assert_eq!(*app.rngs.global(), expected, "70 Item.NewItem draws on global");

        // 71 ReleaseNPC (148) from a remote player: Next(2) + FTW Next(3) on global.
        let up_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        release_npc_host(&mut app, &server, 1000, 1000, 148, 0, 1);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            up_before,
            "71 leaves UpdatePlayers untouched"
        );
        let mut expected = g_before;
        let _ = expected.next_range(0, 2);
        let _ = expected.next_max(3);
        assert_eq!(
            *app.rngs.global(),
            expected,
            "71 Next(2) and FTW Next(3) draw on global"
        );
    }

    /// A09-0103 — the host `70` statue-poof (`catch_npc_host`, `netMode == 2`)
    /// runs only `Utils.PoofOfSmoke`'s argument draws on the bare `Main.rand`:
    /// `Gore.NewGore`/`Dust.NewDust` return before their internals
    /// (`Gore.cs:1362-1365`, `Dust.cs:94-97`), so nothing spawns and
    /// `UpdatePlayers` stays untouched.
    #[test]
    fn a09_0103_host_statue_poof_rolls_arguments_only() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("poof".into(), 40, 40);
        app.world.compute_column_surface();
        app.gfx_quality.max_dust_to_draw = 6000;
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut n = Npc::new(crate::npc::NpcKind::Goldfish, 100.0, 100.0, 1, 0.0);
        n.spawned_from_statue = true;
        n.hp = n.max_hp;
        app.npcs.push(n);
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        let gore_before = app.gore.slots().iter().filter(|g| g.active).count();
        let up_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let g_before = app.rngs.global().clone();
        let mut expected = g_before.clone();
        assert!(catch_npc_host(&mut app, 0, 1, &server), "statue arm deactivates");
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "A09-0103: the server poof spawns no dust"
        );
        assert_eq!(
            app.gore.slots().iter().filter(|g| g.active).count(),
            gore_before,
            "A09-0103: the server poof spawns no gore"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            up_before,
            "the host poof draws on the bare Main.rand, not UpdatePlayers"
        );
        // `Utils.PoofOfSmoke` (`Utils.cs:1078-1093`): Next(3,7), per gore
        // NextFloat + Next(11,14), then 10 × (2 NextFloat).
        let num = expected.next_range(3, 7);
        for _ in 0..num {
            let _ = expected.next_float();
            let _ = expected.next_range(11, 14);
        }
        for _ in 0..10 {
            let _ = expected.next_float();
            let _ = expected.next_float();
        }
        assert_eq!(
            *app.rngs.global(),
            expected,
            "A09-0103: the host poof spends only the argument rolls"
        );
    }

    /// A09-0169 — `Player.ItemCheck_GetTileCutIgnoreList` /
    /// `GetTileCutIgnorance` (`Player.cs:44120-44124`, `:45090-45102`):
    /// with `dontHurtNature` (DontHurtNatureBook 5309 / the Guide to Critter
    /// Companions' upgrade 5323, `:12912-12915`) the golden/fireproof nets
    /// skip `TileCutIgnore.IgnoreDontHurtNature`
    /// (`Factory.CreateBoolSet(true, 654, 444, 485, 231, 484, 32, 352, 655,
    /// 69, 51, 481, 482, 483)` — all cut tiles except those false entries).
    /// The lawn mower's `ItemCheck_CutTiles` copy (`Player.cs:20479-20481`)
    /// reads the same ignore list.
    #[test]
    fn a09_0169_bug_net_cut_tiles_honours_dont_hurt_nature() {
        use crate::app::flow::front_flow_tests::flow_app;
        let new_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = tr_core::World::new("a09_0169".into(), 64, 64);
            for (x, y, kind) in [(10i32, 10i32, 3u16), (12, 10, 32), (14, 10, 231)] {
                let idx = app.world.index(x, y);
                app.world.tiles[idx].kind = kind;
                app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            app
        };
        // Without dontHurtNature every tileCut cell is cut.
        let mut app = new_app();
        cut_tiles(&mut app, 0, 0, 20 * 16, 20 * 16, false);
        for (x, y) in [(10, 10), (12, 10), (14, 10)] {
            assert!(
                !app.world.tile(x, y).unwrap().active(),
                "({x},{y}) cut without the accessory"
            );
        }
        // With dontHurtNature grass 3 is ignored; the listed 32 / 231 stay cut.
        let mut app = new_app();
        cut_tiles(&mut app, 0, 0, 20 * 16, 20 * 16, true);
        assert!(
            app.world.tile(10, 10).unwrap().active(),
            "grass 3 is ignored under dontHurtNature"
        );
        assert!(!app.world.tile(12, 10).unwrap().active(), "32 is a listed exception");
        assert!(!app.world.tile(14, 10).unwrap().active(), "231 is a listed exception");
        assert!(tr_core::tiledata::SET_IGNORE_DONT_HURT_NATURE.has(3));
        for k in [32u16, 231, 484, 481, 482, 483, 654, 444, 485, 352, 655, 69, 51] {
            assert!(
                !tr_core::tiledata::SET_IGNORE_DONT_HURT_NATURE.has(k),
                "{k} is a listed false entry"
            );
        }
        // The lawn mower's inlined cut copy reads the same set.
        assert!(include_str!("world_sim/player.rs")
            .contains("SET_IGNORE_DONT_HURT_NATURE.has(t.kind)"));
    }

    /// A09-0339 — `NPC.CanReleaseNPCs` divides by `Main.player[j].active`
    /// (`NPC.cs:81059-81066`): the local player plus server slots in
    /// `IN_WORLD` (`Player.Spawn`, `Player.cs:37965-37966`; the `12` state
    /// gate, `MessageBuffer.cs:967-975`). `remote_players` also carries
    /// pre-spawn rows (PlayerInfo/Inventory/12 before the state gate, `16`,
    /// `50`), so a connected-but-not-spawned slot must not lower the
    /// per-player critter cap (50 < 50 vs 50 < 75).
    #[test]
    fn a09_0339_active_players_counts_in_world_slots_only() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::app::NetRole;
        use crate::npc::NpcKind;

        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("a09_0339".into(), 64, 64);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 160.0;
        app.player = Some(p);
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut peers = Vec::new();
        for _ in 0..2 {
            peers.push(std::net::TcpStream::connect(server.addr()).unwrap());
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 2 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 2, "both loopback peers registered");
        let mut slots = server.slot_ids();
        slots.sort_unstable();
        assert_eq!(slots.len(), 2, "two server slots");
        let (pending, in_world) = (slots[0], slots[1]);
        server.set_state(pending, crate::net::slot_state::SPAWN_REQUESTED);
        server.set_state(in_world, crate::net::slot_state::IN_WORLD);
        // A pre-spawn `12` (or `4`/`5`/`16`/`50`) already wrote a
        // remote_players row before the state gate.
        app.remote_players.entry(pending).or_default().id = pending;
        app.remote_players.entry(in_world).or_default().id = in_world;

        // 1 (local) + 1 (IN_WORLD) = 2, not 3: the per-player share is 75.
        assert_eq!(active_player_count(&app, Some(&server)), 2);
        // The `71` dispatch runs under the Off swap (host_event), server
        // threaded in: 50 critters owned by `in_world` pass (50 < 75); the
        // old 1 + remote_players.len() == 3 share (50 < 50 false) refused.
        let who = in_world as u8;
        for i in 0..50 {
            let mut n = Npc::new(NpcKind::Bunny, 20.0 * (i + 1) as f32, 20.0, 1, 0.0);
            n.hp = n.max_hp;
            n.release_owner = who;
            app.npcs.push(n);
        }
        let before = app.npcs.len();
        release_npc_host(&mut app, &server, 1000, 1000, 46, 0, who);
        assert_eq!(app.npcs.len(), before + 1, "71 release passes at 50 < 75");
        assert_eq!(app.npcs.last().unwrap().release_owner, who);

        // The local use gate reads the same census from NetRole::Host.
        app.net = NetRole::Host(server);
        assert_eq!(active_player_count(&app, None), 2);
        drop(peers);
    }
}

