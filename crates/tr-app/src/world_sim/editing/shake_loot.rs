//! `WorldGen.ShakeTree`'s loot ladder (`WorldGen.cs:63789-64031`), W4-g17
//! wiring wave 2 — the genRand item/NPC/projectile arms that run BETWEEN
//! the shake dedupe/walk (`tree::shake_tree_resolve`, `:63757-63788`) and
//! the FX tail (`tree::shake_tree_fx_at`, `:64032-64046`) out of the
//! `ShakeTree` body (`WorldGen.cs:63757-64047`).
//!
//! The axe fail tick (`axe_tile_hit`, `Player.cs:46166` → `KillTile(fail:
//! true)` → `WorldGen.cs:64338-64343`) resolves the shake site ONCE, runs
//! this ladder, then the FX tail — the C# order. The i30 axe-chop lane owns
//! the chop/damage book and the per-cell BREAK drops (`KillTile_GetItemDrops`
//! via `break_tile`); this is the per-shake loot, a different system.
//!
//! ## RNG contract
//!
//! * The ladder's gates + type/stack picks ride `WorldGen.genRand`, which IS
//!   `Main.rand` (`WorldGen.cs:4349`: c24192) — every gate and roll draws
//!   directly on the `UpdatePlayers` stream in C# source order, BEFORE the
//!   FX tail (which is RNG-free).
//! * The `Main.rand` draws (the getGood bomb's velocity `Next(-100,101)`,
//!   the fairy/owl/macaw `NextFromList` picks, the tenth `Next(4)`, the
//!   bird-burst point/velocity rolls, the gold-critter `RollLuck`, and the
//!   `Item.NewItem`/`NPC.NewNPC` internals) ride the `UpdatePlayers` stream
//!   (the ItemCheck lane, `Player.cs:43000`).
//! * `Player.GetClosestRollLuck` (`Player.cs:18337-18340` → `RollLuck` →
//!   `Luck.RollLuck`, `GameContent/Luck.cs:5-16`) draws on `Main.rand` via
//!   `tr_core::loot::roll_luck`; `NPC.goldCritterChance` = 400
//!   (`NPC.cs:6061`).
//!
//! ## Documented stand-ins / drops
//!
//! * `Item.NewItem`'s `prefix: 0` (every arm but `:63851`) draws NO prefix
//!   (`Item.cs:505-508` returns before `CanHavePrefixes`); the shake arms go
//!   through `spawn_item_drop_with_prefix(..., 0)` (no natural `Prefix(-1)`
//!   roll). The `:63851` arm's `noPrefix ? -4 : 0` maps to
//!   `roll_prefix(kind, -4, rng)` (its clear draws, forces 0, `Item.cs`
//!   `prefixWeWant == -4`, `:554-557`) or 0 (no draws).
//! * `Main.halloween` is the world's seasonal flag (`World.halloween`,
//!   the `tr_core::season::check_halloween` gates): the `:63841` pumpkin
//!   arm and the `:63923` raven arm fire in season.
//! * Shake NPC kinds resolve through `kind_from_net_id` (`npc/data.rs:12618`;
//!   the critters are rowed in `bestiary_roster`, the negative ids through
//!   `NPCID.NetIdMap`), so every arm spawns its kind.
//! * `NPC.NewNPC`'s `Bottom` anchor (`NPC.cs` `nPC.Bottom = new Vector2(X,
//!   Y)`) maps to top-left `(X - w/2, Y - h)`; `timeLeft = activeTime*1.25`
//!   = 937 (`NPC.cs:6195` activeTime 750 → `:81751`) maps to
//!   `despawn_timer`. The jungle bee burst also sets
//!   `CanBeReplacedByOtherNPCs = true` (`:63945`).
//! * `Projectile.NewProjectile` for the getGood bomb (1136 `TrapBomb`/75
//!   `HappyBomb`) and the jungle hive (655 `BeeHive`) rides
//!   `spawn_with_data_ai`; all three have ported `proj_data` rows
//!   (`projectile/data.rs`). The `npcProj = true` flag (`:63803`) is
//!   unported (no projectile field).

use glam::Vec2;
use tr_core::tree::{ShakeTreeSite, TreeType, is_palm_oasis_tree};
use tr_core::{UnifiedRandom, TILE_PX};

use crate::app::App;
use crate::npc::Npc;
use crate::world_sim::items::spawn_item_drop;

/// `NPC.goldCritterChance` (`NPC.cs:6061`).
const GOLD_CRITTER_CHANCE: i32 = 400;

/// `Main.maxNPCs` (`InitData.cs:5`): `NPC.NewNPC`'s `GetAvailableNPCSlot`
/// (`NPC.cs:81776-81807`) returns `Main.maxNPCs` and spawns nothing when no
/// slot is free.
const MAX_NPCS: usize = 200;

/// The world/player flags the ladder reads, snapshotted from `App` before
/// the mutable stream borrows.
struct ShakeFlags {
    tenth: bool,
    remix: bool,
    not_the_bees: bool,
    drunk: bool,
    get_good: bool,
    day_time: bool,
    raining: bool,
    /// `Main.halloween` (`World.halloween`, the season/force gates).
    halloween: bool,
    /// `NPC.TooWindyForButterflies` (`NPC.cs:6916`): `|windSpeedTarget| >= 0.4`.
    too_windy: bool,
    max_tiles_y: i32,
    max_tiles_x: i32,
    /// The closest player's luck (`Player.GetClosestRollLuck` — the local one).
    luck: f32,
    /// The closest player's held axe power (`KillTile_GetTreeDrops`,
    /// `WorldGen.cs:66892-66893`).
    axe: i32,
}

impl ShakeFlags {
    fn from_app(app: &App) -> Self {
        use tr_core::seeds::SeedFlags as S;
        let seeds = app.world.seeds;
        let (luck, axe) = match &app.player {
            Some(p) => (
                p.luck(),
                crate::registry::get(app.inventory[app.selected].kind)
                    .map_or(0, |d| i32::from(d.axe)),
            ),
            None => (0.0, 0),
        };
        ShakeFlags {
            tenth: seeds.contains(S::TENTH_ANNIVERSARY),
            remix: seeds.contains(S::REMIX),
            not_the_bees: seeds.contains(S::NOT_THE_BEES),
            drunk: seeds.contains(S::DRUNK),
            get_good: seeds.contains(S::FOR_THE_WORTHY),
            day_time: app.world.day_time,
            raining: app.rain.is_raining(),
            halloween: app.world.halloween,
            too_windy: app.wind.speed_target.abs() >= 0.4,
            max_tiles_y: app.world.height,
            max_tiles_x: app.world.width,
            luck,
            axe,
        }
    }
}

/// `WorldGen.ShakeTree`'s getGood bomb gate + projectile type
/// (`WorldGen.cs:63789-63795`): `int num2 = 17; int type = 1136`
/// (`ProjectileID.TrapBomb`, `ProjectileID.cs:2724`); a tenth-anniversary
/// non-remix world doubles the gate and swaps the type to 75.
fn get_good_bomb(flags: &ShakeFlags) -> (i32, u16) {
    let mut num2 = 17;
    let mut bomb_type: u16 = 1136;
    if flags.tenth && !flags.remix {
        num2 *= 2;
        bomb_type = 75;
    }
    (num2, bomb_type)
}

/// `WorldGen.ShakeTree`'s loot ladder (`WorldGen.cs:63789-64031`): the full
/// genRand else-if chain. `WorldGen.genRand` IS `Main.rand` (`WorldGen.cs:4349`),
/// so every gate and roll draws directly on `rng` (the `UpdatePlayers` stream)
/// in C# source order — no `FastRandom` stand-in, no seed throw (c24192).
/// Runs after `shake_tree_resolve` records the shake, before the FX tail.
pub(super) fn shake_tree_loot(
    app: &mut App,
    site: &ShakeTreeSite,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
) {
    let flags = ShakeFlags::from_app(app);
    let tt = site.tree_type;
    let (bx, by) = (site.bottom_x, site.bottom_y);
    // `:63789-63795` — the getGood bomb's gate range
    // + type: 1136 `TrapBomb`, or 75 on the tenth-anniversary non-remix world.
    let (num2, bomb_type) = get_good_bomb(&flags);
    // The forest/snow/hallowed/ash band the acorn + fruit arms read.
    let fsha = matches!(tt, TreeType::Forest | TreeType::Snow | TreeType::Hallowed | TreeType::Ash);
    let fh = matches!(tt, TreeType::Forest | TreeType::Hallowed);
    let palm = matches!(tt, TreeType::Palm | TreeType::PalmCorrupt | TreeType::PalmCrimson | TreeType::PalmHallowed);
    let oasis = is_palm_oasis_tree(bx, flags.max_tiles_x);

    // `:63796-63800` — the tenth + notTheBees + !drunk honey grenade (1130).
    if flags.tenth && flags.not_the_bees && !flags.drunk && rng.next_max(50) == 0 {
        let stack = rng.next_range(12, 21) as u32;
        spawn_item_drop(&mut app.items, rng, 1130, stack, i, j);
        return;
    }
    // `:63801-63804` — the getGood bomb projectile (npcProj).
    if flags.get_good && rng.next_max(num2) == 0 {
        let vx = rng.next_range(-100, 101) as f32 * 0.002;
        // `Projectile.NewProjectile(..., bottomX*16, bottomY*16, vx, 0, type,
        // 0, 0, myPlayer, 16, 16)` (`WorldGen.cs:63803`); the ai0/ai1 args are
        // 16/16. A05-0146: NewProjectile stores the passed point minus half the
        // box (`Projectile.cs:10943-10944`, 22x22 → -11, -11), so `spawn_center`
        // converts the centre to the top-left the port's spawn seam takes.
        let (sx, sy) = super::spawn_center(bomb_type, bx as f32 * TILE_PX, by as f32 * TILE_PX);
        let _ = app.projectiles.spawn_with_data_ai(
            bomb_type, sx, sy, vx, 0.0, 0, 0.0, 16.0, 16.0,
        );
        return;
    }
    // `:63805-63828` — the forest/jungle rare items (832/933/3360/3361/5517/4366).
    if rng.next_max(300) == 0 && tt == TreeType::Forest {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 832, 1, bx, by, 0);
        return;
    }
    if rng.next_max(300) == 0 && tt == TreeType::Forest {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 933, 1, bx, by, 0);
        return;
    }
    if rng.next_max(200) == 0 && tt == TreeType::Jungle {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 3360, 1, bx, by, 0);
        return;
    }
    if rng.next_max(200) == 0 && tt == TreeType::Jungle {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 3361, 1, bx, by, 0);
        return;
    }
    if rng.next_max(1000) == 0 && tt == TreeType::Forest {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 5517, 1, bx, by, 0);
        return;
    }
    if rng.next_max(1000) == 0 && tt == TreeType::Forest {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 4366, 1, bx, by, 0);
        return;
    }
    // `:63829-63836` — the 5629 rare + the acorn (27).
    if rng.next_max(100) == 0 && fsha {
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 5629, 1, bx, by, 0);
        return;
    }
    if rng.next_max(7) == 0 && fsha {
        let stack = rng.next_range(1, 3) as u32;
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 27, stack, bx, by, 0);
        return;
    }
    // `:63837-63840` — the mushroom (194).
    if rng.next_max(8) == 0 && tt == TreeType::Mushroom {
        let stack = rng.next_range(1, 2) as u32;
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 194, stack, bx, by, 0);
        return;
    }
    // `:63841-63844` — the halloween pumpkin (1809). `Next(35) == 0 &&
    // Main.halloween` — the gate draws FIRST; a miss or off-season `&&`
    // falls THROUGH to the next else-if (the C# short-circuit).
    if rng.next_max(35) == 0 && flags.halloween {
        let stack = rng.next_range(1, 3) as u32;
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 1809, stack, bx, by, 0);
        return;
    }
    // `:63845-63853` — the per-cell wood drop (KillTile_GetItemDrops).
    if rng.next_max(12) == 0 {
        shake_cell_drop(app, site, i, j, rng, &flags);
        return;
    }
    // `:63854-63885` — the coin arm (71 copper / 73 gold / 72 silver).
    if rng.next_max(20) == 0 {
        let mut coin: u16 = 71;
        let mut stack = rng.next_range(50, 100);
        if rng.next_max(30) == 0 {
            coin = 73;
            stack = 1;
            if rng.next_max(5) == 0 {
                stack += 1;
            }
            if rng.next_max(10) == 0 {
                stack += 1;
            }
        } else if rng.next_max(10) == 0 {
            coin = 72;
            stack = rng.next_range(1, 21);
            if rng.next_max(3) == 0 {
                stack += rng.next_range(1, 21);
            }
            if rng.next_max(4) == 0 {
                stack += rng.next_range(1, 21);
            }
        }
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, coin, stack as u32, bx, by, 0);
        return;
    }
    // `:63886-63901` — the bird/squirrel critter (forest/hallowed).
    if rng.next_max(15) == 0 && fh {
        let mut ty: i32 = match rng.next_max(5) {
            0 => 74,
            1 => 297,
            2 => 298,
            3 => 299,
            _ => 538,
        };
        if gold_critter_roll(rng, flags.luck) {
            ty = if rng.next_max(2) != 0 { 539 } else { 442 };
        }
        spawn_shake_npc(app, rng, ty, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63902-63910` — the hallowed night fairy (583/584/585).
    if rng.next_max(50) == 0 && tt == TreeType::Hallowed && !flags.day_time {
        let mut ty = [583i32, 584, 585][rng.next_max(3) as usize];
        if flags.tenth && rng.next_max(4) != 0 {
            ty = 583;
        }
        spawn_shake_npc(app, rng, ty, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63911-63916` — the forest night owl (611), velocity.Y = 1.
    if rng.next_max(50) == 0 && tt == TreeType::Forest && !flags.day_time {
        spawn_shake_npc(app, rng, 611, bx as f32 * TILE_PX, by as f32 * TILE_PX, Some(Vec2::new(0.0, 1.0)), flags.get_good);
        return;
    }
    // `:63917-63922` — the jungle day macaw (671-675), velocity.Y = 1.
    if rng.next_max(50) == 0 && tt == TreeType::Jungle && flags.day_time {
        let ty = [671i32, 672, 673, 674, 675][rng.next_max(5) as usize];
        spawn_shake_npc(app, rng, ty, bx as f32 * TILE_PX, by as f32 * TILE_PX, Some(Vec2::new(0.0, 1.0)), flags.get_good);
        return;
    }
    // `:63923-63926` — the forest night halloween raven (301). The gate
    // draws `Next(40)` + the family/night terms; an off-season `&&` falls
    // THROUGH (the C# short-circuit).
    if rng.next_max(40) == 0 && tt == TreeType::Forest && !flags.day_time && flags.halloween {
        spawn_shake_npc(app, rng, 301, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63927-63937` — the 5-bird burst (forest/hallowed).
    if rng.next_max(50) == 0 && fh {
        for _ in 0..5 {
            let px = bx + rng.next_range(-2, 2);
            let py = by - 1 + rng.next_range(-2, 2);
            let ty = if !gold_critter_roll(rng, flags.luck) {
                [74i32, 297, 298][rng.next_max(3) as usize]
            } else {
                442
            };
            // `NPC obj3 = Main.npc[NPC.NewNPC(...)]; obj3.velocity =
            // Main.rand.NextVector2CircularEdge(3f, 3f)` (`WorldGen.cs:
            // 63933-63934`): the spawn draws first (its getGood `Next(3)`),
            // then the velocity — and the velocity draw is unconditional,
            // even when an unported kind spawned nothing.
            let spawned = spawn_shake_npc(app, rng, ty, px as f32 * TILE_PX, py as f32 * TILE_PX, None, flags.get_good);
            let vel = next_vector2_circular_edge(rng, 3.0, 3.0);
            if spawned {
                if let Some(n) = app.npcs.last_mut() {
                    n.vx = vel.x;
                    n.vy = vel.y;
                }
            }
        }
        return;
    }
    // `:63938-63948` — the 5-bee burst (jungle), ai[1] = 65.
    if rng.next_max(40) == 0 && tt == TreeType::Jungle {
        for _ in 0..5 {
            let px = bx + rng.next_range(-2, 2);
            let py = by - 1 + rng.next_range(-2, 2);
            let ty = [210i32, 211][rng.next_max(2) as usize];
            let spawned = spawn_shake_npc(app, rng, ty, px as f32 * TILE_PX, py as f32 * TILE_PX, None, flags.get_good);
            // `obj4.ai[1] = 65f` — set on the freshly spawned bee (only when
            // the kind spawned — the C# writes the new slot, never a stale one).
            if spawned {
                if let Some(n) = app.npcs.last_mut() {
                    n.ai[1] = 65.0;
                    // `obj4.CanBeReplacedByOtherNPCs = true` (`WorldGen.cs:63945`).
                    n.can_be_replaced_by_other_npcs = true;
                }
            }
        }
        return;
    }
    // `:63949-63952` — the palm seagull (603), not an oasis tree.
    if rng.next_max(20) == 0 && palm && !oasis {
        spawn_shake_npc(app, rng, 603, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63953-63956` — the crimson Crimera (-22 → 173).
    if rng.next_max(30) == 0 && matches!(tt, TreeType::Crimson | TreeType::PalmCrimson) {
        spawn_shake_npc(app, rng, -22, bx as f32 * TILE_PX + 8.0, (by - 1) as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63957-63960` — the corrupt Eater of Souls (-11 → 6).
    if rng.next_max(30) == 0 && matches!(tt, TreeType::Corrupt | TreeType::PalmCorrupt) {
        spawn_shake_npc(app, rng, -11, bx as f32 * TILE_PX + 8.0, (by - 1) as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63961-63964` — the jungle night bat (51).
    if rng.next_max(30) == 0 && tt == TreeType::Jungle && !flags.day_time {
        spawn_shake_npc(app, rng, 51, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63965-63968` — the jungle hive projectile (655). `Projectile.NewProjectile`
    // stores `position = (X - width/2, Y - height/2)` (`Projectile.cs:10943-10944`);
    // `spawn_center` subtracts the 31x31 BeeHive's half box (15.5, 15.5).
    if rng.next_max(40) == 0 && tt == TreeType::Jungle {
        let (hx, hy) = super::spawn_center(655, bx as f32 * TILE_PX + 8.0, (by - 1) as f32 * TILE_PX);
        let _ = app.projectiles.spawn_with_data_ai(
            655, hx, hy, 0.0, 0.0, 0, 0.0, 0.0, 0.0,
        );
        return;
    }
    // `:63969-63977` — the butterfly (356/444), day + !raining + !windy.
    if rng.next_max(20) == 0 && fh && !flags.raining && !flags.too_windy && flags.day_time {
        let ty = if gold_critter_roll(rng, flags.luck) { 444 } else { 356 };
        spawn_shake_npc(app, rng, ty, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63978-63987` — the ash underworld critter (654/653/655).
    if rng.next_max(20) == 0 && tt == TreeType::Ash && by > flags.max_tiles_y - 250 {
        let ty = match rng.next_max(3) {
            0 => 654,
            1 => 653,
            _ => 655,
        };
        spawn_shake_npc(app, rng, ty, bx as f32 * TILE_PX, by as f32 * TILE_PX, None, flags.get_good);
        return;
    }
    // `:63988-63991` — the remix ash obsidian (965).
    if flags.remix && rng.next_max(20) == 0 && tt == TreeType::Ash && by > flags.max_tiles_y - 250 {
        let stack = rng.next_range(20, 41) as u32;
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, 965, stack, bx, by, 0);
        return;
    }
    // `:63992-64031` — the per-biome fruit/seed items (the 12-gate band).
    if rng.next_max(12) == 0 && tt == TreeType::Forest {
        let ty = match rng.next_max(5) {
            0 => 4009,
            1 => 4293,
            2 => 4282,
            3 => 4290,
            _ => 4291,
        };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && tt == TreeType::Snow {
        let ty = if rng.next_max(2) != 0 { 4295 } else { 4286 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && tt == TreeType::Jungle {
        let ty = if rng.next_max(2) != 0 { 4292 } else { 4294 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && palm && !oasis {
        let ty = if rng.next_max(2) != 0 { 4287 } else { 4283 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && matches!(tt, TreeType::Corrupt | TreeType::PalmCorrupt) {
        let ty = if rng.next_max(2) != 0 { 4289 } else { 4284 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && matches!(tt, TreeType::Hallowed | TreeType::PalmHallowed) {
        let ty = if rng.next_max(2) != 0 { 4288 } else { 4297 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && matches!(tt, TreeType::Crimson | TreeType::PalmCrimson) {
        let ty = if rng.next_max(2) != 0 { 4285 } else { 4296 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    if rng.next_max(12) == 0 && tt == TreeType::Ash {
        let ty = if rng.next_max(2) != 0 { 5278 } else { 5277 };
        crate::world_sim::items::spawn_item_drop_with_prefix(&mut app.items, rng, ty, 1, bx, by, 0);
        return;
    }
    // No arm hit — the FX tail still runs (the caller's).
}

/// `Player.GetClosestRollLuck(bottomX, bottomY, NPC.goldCritterChance) == 0f`
/// (`Player.cs:18337-18340` → `Luck.RollLuck`, `GameContent/Luck.cs:5-16`): the gold
/// critter gate, on `Main.rand`.
fn gold_critter_roll(rng: &mut UnifiedRandom, luck: f32) -> bool {
    tr_core::loot::roll_luck(rng, luck, GOLD_CRITTER_CHANCE) == 0
}

/// `Utils.NextVector2CircularEdge` (`Utils.cs`): the unit draw ONLY (no
/// radius scale — unlike `NextVector2Circular`), times the half-extents.
fn next_vector2_circular_edge(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    Vec2::new(unit.x * half_w, unit.y * half_h)
}

/// `NPC.NewNPC(source, X, Y, Type)` for the shake arms: the getGood
/// `Next(3) != 0` type-swap gate (`NPC.cs` NewNPC head — only 46/62 swap,
/// neither a shake kind, but the DRAW runs on every getGood spawn), the
/// `Bottom` anchor (`nPC.Bottom = new Vector2(X, Y)`) maps to top-left
/// `(X - w/2, Y - h)`, `timeLeft = activeTime*1.25` = 937 (`NPC.cs:6195` →
/// `NPC.cs:81751`). Negative ids resolve through `NPCID.FromNetId`'s `NetIdMap` (`NPCID.cs`).
/// All kinds resolve through `kind_from_net_id` (`npc/data.rs:12618`).
/// Returns whether an NPC was pushed (the bee burst's `ai[1] = 65` write
/// it — the C# writes the freshly spawned bee, never a stale slot).
fn spawn_shake_npc(app: &mut App, rng: &mut UnifiedRandom, net_id: i32, x: f32, y: f32, vel: Option<Vec2>, get_good: bool) -> bool {
    // `NPC.NewNPC` head: `if (Main.getGoodWorld && Main.rand.Next(3) != 0)`
    // — the draw runs unconditionally on a getGood world (the 46/62 swaps
    // never match a shake kind).
    if get_good {
        let _ = rng.next_max(3);
    }
    // `GetAvailableNPCSlot` (`NPC.cs:81776-81807`): when no slot is free
    // `NewNPC` returns `Main.maxNPCs` and spawns nothing. The port's
    // compacting pool models the 200 cap only; the reverse-search /
    // `CannotSpawnInSlot0` slot policy is unported (the spawner convention,
    // `world_sim/npcs.rs:12052-12054`).
    if app.npcs.len() >= MAX_NPCS {
        return false;
    }
    let resolved = if net_id < 0 {
        // `NPCID.NetIdMap` (`NPCID.cs`): -11 → 6, -22 → 173.
        const NET_ID_MAP: [i32; 65] = [
            81, 81, 1, 1, 1, 1, 1, 1, 1, 1, 6, 6, 31, 31, 77, 42, 42, 176, 176, 176,
            176, 173, 173, 183, 183, 3, 3, 132, 132, 186, 186, 187, 187, 188, 188, 189,
            189, 190, 191, 192, 193, 194, 2, 200, 200, 21, 21, 201, 201, 202, 202, 203,
            203, 223, 223, 231, 231, 232, 232, 233, 233, 234, 234, 235, 235,
        ];
        NET_ID_MAP[(-net_id - 1) as usize]
    } else {
        net_id
    };
    let Some((kind, variant)) = crate::npc::kind_from_net_id(resolved) else {
        return false;
    };
    let (w, h) = kind.size();
    let mut n = Npc::new(kind, x - w * 0.5, y - h, 1, 0.0);
    n.slime = variant;
    n.hp = n.max_hp;
    // `NPC.NewNPC`: `timeLeft = (int)(activeTime * 1.25)` = 937.
    n.despawn_timer = 937;
    if let Some(v) = vel {
        n.vx = v.x;
        n.vy = v.y;
    }
    app.npcs.push(n);
    true
}

/// The `:63845-63853` per-cell wood drop: `KillTile_GetItemDrops(i, j,
/// Main.tile[i, j], out dropItem, out _, out _, out _, out noPrefix)` then
/// `Item.NewItem(..., dropItem, genRand.Next(1, 4), noPrefix ? -4 : 0)`.
/// The C# DISCARDS `dropItemStack`/`secondaryItem` (the `out _` args) — the
/// resolver's internal stack rolls still DRAW, but the spawn always uses
/// `genRand.Next(1, 4)`. Only the shakeable kinds reach here
/// (`SET_IS_SHAKEABLE`: 5/72/323/583-589/596/616/634).
fn shake_cell_drop(
    app: &mut App,
    site: &ShakeTreeSite,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    flags: &ShakeFlags,
) {
    let Some(tile) = app.world.tile(i, j).copied() else {
        return;
    };
    let (bx, by) = (site.bottom_x, site.bottom_y);
    // The resolver returns `(dropItem, noPrefix)`; the stack/secondary it
    // computes internally are discarded (the C# `out _`), but its rolls draw.
    let (drop_item, no_prefix) = match tile.kind {
        // `case 5/596/616/634` (`:65846-65863`) → KillTile_GetTreeDrops.
        5 | 596 | 616 | 634 => {
            let item = shake_tree_drops(app, i, j, &tile, rng, flags);
            (item, false)
        }
        // `case 323` (`:65864-65899`) — the palm wood. The tenth stack roll
        // (`genRand.Next(2, 5)`) draws into the discarded dropItemStack.
        323 => {
            let mut item: u16 = 2504;
            if flags.tenth {
                let _ = rng.next_range(2, 5);
            }
            // The ground-row scan picks the palm wood variant.
            let mut gy = j;
            while gy < flags.max_tiles_y {
                let t = app.world.tile(i, gy);
                if t.is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind)) {
                    break;
                }
                gy += 1;
            }
            if let Some(t) = app.world.tile(i, gy) {
                match t.kind {
                    234 => item = 911,
                    116 => item = 621,
                    112 => item = 619,
                    _ => {}
                }
            }
            (item, false)
        }
        // `case 72` (`:66278-66288`) — the mushroom tree.
        72 => {
            if rng.next_max(40) == 0 {
                (194u16, false)
            } else if rng.next_max(2) == 0 {
                (183, false)
            } else {
                (0, false)
            }
        }
        // `case 583-589` (`:66335-66383`) — the gem trees (SetGemTreeDrops).
        583..=589 => {
            let gem: u16 = match tile.kind {
                583 => 180,
                584 => 181,
                585 => 177,
                586 => 179,
                587 => 178,
                588 => 182,
                _ => 999,
            };
            let item = if rng.next_max(10) == 0 { gem } else { 3 };
            // The canopy gemcorn is the SECONDARY item (discarded) — the
            // Next(2) roll still draws (C# order, SetGemTreeDrops :66730-66744).
            if tile.frame_x >= 22 && tile.frame_y >= 198 {
                let _ = rng.next_max(2);
            }
            // The stone's `Next(1, 3)` stack draws into the discarded
            // dropItemStack (`:66337-66340`).
            if item == 3 {
                let _ = rng.next_range(1, 3);
            }
            (item, false)
        }
        _ => (0, false),
    };
    if drop_item > 0 {
        // `:63851` — the stack is ALWAYS genRand.Next(1, 4); the prefix is
        // `noPrefix ? -4 : 0`: 0 returns before any draw (`Item.cs:505-508`),
        // -4 runs its clear draws and forces 0 (`:554-557`). Neither is the
        // natural `Prefix(-1)` roll — the carried value goes straight to the
        // spawn seam.
        let stack = rng.next_range(1, 4) as u32;
        let prefix = if no_prefix {
            crate::prefix::roll_prefix(drop_item, -4, rng)
        } else {
            0
        };
        crate::world_sim::items::spawn_item_drop_with_prefix(
            &mut app.items, rng, drop_item, stack, bx, by, prefix,
        );
    }
}

/// `WorldGen.KillTile_GetTreeDrops` (`WorldGen.cs:66826-66898`) for the
/// shake's `:63845` arm: the canopy acorn roll, the family wood, the bonus
/// wood. Returns `dropItem` only (the shake arm discards the secondary 27
/// and the bonus-wood stack bump). The bonus roll still DRAWS.
fn shake_tree_drops(
    app: &App,
    i: i32,
    j: i32,
    tile: &tr_core::tile::Tile,
    rng: &mut UnifiedRandom,
    flags: &ShakeFlags,
) -> u16 {
    // `:66828-66853` — the canopy marker's acorn roll (`:66830` netMode != 1):
    // on a client the block is skipped — no Next(2), dropItem stays 0 and
    // `:66854` returns before the family wood / bonus rolls. On SP/host every
    // branch sets dropItem = 9 (the secondary acorn 27 is discarded here).
    let mut drop_item: u16 = if tile.frame_x >= 22 && tile.frame_y >= 198 {
        if app.is_client() {
            0
        } else {
            let _ = rng.next_max(2);
            9
        }
    } else {
        9
    };
    if drop_item != 9 {
        return drop_item;
    }
    // `:66859-66891` — the family wood (GetTreeTypeAndTreeBottom).
    let (tt, _bx, _by) = tr_core::tree::tree_type_and_bottom(&app.world, i, j);
    match tt {
        TreeType::Ash => drop_item = 5215,
        TreeType::Corrupt => drop_item = 619,
        TreeType::Crimson => drop_item = 911,
        TreeType::Jungle => drop_item = 620,
        TreeType::Hallowed => drop_item = 621,
        TreeType::Snow => drop_item = 2503,
        TreeType::Mushroom => {
            drop_item = if rng.next_max(2) == 0 { 183 } else { 0 };
        }
        _ => {}
    }
    // `:66892-66897` — the bonus wood roll draws (the stack bump is discarded).
    let _bonus = rng.next_max(35) <= flags.axe || rng.next_max(3) == 0;
    drop_item
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(tenth: bool, remix: bool) -> ShakeFlags {
        ShakeFlags {
            tenth,
            remix,
            not_the_bees: false,
            drunk: false,
            get_good: true,
            day_time: true,
            raining: false,
            halloween: false,
            too_windy: false,
            max_tiles_y: 400,
            max_tiles_x: 400,
            luck: 0.0,
            axe: 0,
        }
    }

    /// `WorldGen.cs:63789-63795`: `int type = 1136` (`ProjectileID.TrapBomb`,
    /// `ProjectileID.cs:2724`) with `num2 = 17`; the tenth-anniversary
    /// non-remix world doubles the gate and uses 75. The old port spawned
    /// projectile 28 (Bomb) as the base type.
    #[test]
    fn get_good_shake_bomb_type_is_the_1_4_6_2_trap_bomb() {
        assert_eq!(get_good_bomb(&flags(false, false)), (17, 1136));
        assert_eq!(get_good_bomb(&flags(true, false)), (34, 75));
        // Remix keeps the base type even on the tenth-anniversary world.
        assert_eq!(get_good_bomb(&flags(true, true)), (17, 1136));
        assert_eq!(get_good_bomb(&flags(false, true)), (17, 1136));
    }

    /// `WorldGen.cs:63789-63795` / `:63801-63804`: both getGood shake bomb
    /// kinds must resolve in `proj_data` — `spawn_with_data_ai` starts with
    /// `proj_data(kind)?`, so a missing row would consume the rolls and
    /// discard `None` instead of spawning the TrapBomb 1136 / HappyBomb 75.
    #[test]
    fn get_good_shake_bomb_kinds_have_proj_data_rows() {
        for (tenth, remix) in [(false, false), (true, false)] {
            let (_, kind) = get_good_bomb(&flags(tenth, remix));
            let row = crate::projectile::proj_data(kind)
                .unwrap_or_else(|| panic!("kind {kind} has no proj_data row"));
            assert_eq!(
                (row.w, row.h, row.ai_style, row.penetrate, row.time_left),
                (22.0, 22.0, 16, -1, 180),
                "kind {kind} SetDefaults box (:1130-1140 / :1578-1586)"
            );
        }
        let trap = crate::projectile::proj_data(1136).expect("1136 TrapBomb row");
        assert!(trap.trap, "TrapBomb sets trap = true (:1137)");
        let happy = crate::projectile::proj_data(75).expect("75 HappyBomb row");
        assert!(!happy.trap, "HappyBomb 75 sets no trap (:1578-1586)");
        assert!(crate::projectile::proj_data(655).is_some(), "655 BeeHive row");
    }

    /// A05-0146 / `WorldGen.cs:63803` + `Projectile.cs:10943-10944`: the getGood
    /// shake bomb is spawned at `(bottomX*16, bottomY*16)` as the CENTRE —
    /// `NewProjectile` stores `X - width/2, Y - height/2` (22x22 box → -11, -11)
    /// — so the ladder must route it through `spawn_center` (top-left seam).
    #[test]
    fn a05_0146_get_good_bomb_spawn_is_centred() {
        for kind in [1136u16, 75] {
            let (sx, sy) = super::super::spawn_center(kind, 10.0 * TILE_PX, 20.0 * TILE_PX);
            assert_eq!(
                (sx, sy),
                (10.0 * TILE_PX - 11.0, 20.0 * TILE_PX - 11.0),
                "kind {kind} box 22x22 centres by 11px"
            );
        }
        let src = include_str!("shake_loot.rs").replace("\r\n", "\n");
        assert!(
            src.contains(
                "let (sx, sy) = super::spawn_center(bomb_type, bx as f32 * TILE_PX, by as f32 * TILE_PX);"
            ),
            "getGood arm must spawn the bomb at the half-box-centred position"
        );
    }
}