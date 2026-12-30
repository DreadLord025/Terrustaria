//! The shimmer transform chain — M7-SHIMMER-1.
//!
//! The app half of the shimmer system: `WorldItem.GetShimmered`
//! (`WorldItem.cs:1723-1885`, `ShimmerEffect` `:1693-1721`), the gates around
//! it (`Item.CanShimmer` `Item.cs:41639-41655`, `FindDecraftAmount`
//! `:41657-41665`, `GetShimmerEquivalentType` `:41667-41678`,
//! `GameContent/ShimmerTransforms.cs`'s lock helpers) and the recipe
//! reverse-index the decraft reads (`Recipe.UpdateWhichItemsAreCrafted`,
//! `Recipe.cs:15241-15258`, plus the post-Skeletron/Golem map
//! `GameContent/ShimmerTransforms.cs:82-86`).
//!
//! The pure data tables (the transform sets) and the liquid predicate live in
//! [`tr_core::shimmer`]; this module resolves WHICH branch runs and what it
//! does, and [`crate::world_sim::items`] executes the outcome (spawns, the
//! physics, the world flags).

use crate::app::App;
use crate::craft::{self, NO_GROUP};
use crate::item::ItemDrop;
use glam::Vec2;
use crate::registry;
use tr_core::shimmer;

/// The item/world snapshot `Item.CanShimmer` and `GetShimmered` read. The item
/// fields mirror `Item`'s (`type`, `stack`, `makeNPC`, `placeStyle`) and the
/// world flags the C#'s `Main`/`NPC` globals (`Main.slimeRain`,
/// `NPC.unlockedSlimeRainbowSpawn`, `NPC.downedMoonlord`/`downedBoss3`,
/// `NPC.downedGolemBoss`, `WorldGen.crimson`, `Main.GetMoonPhase`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShimmerContext {
    /// `Main.slimeRain` (`world.slime_rain`).
    pub slime_rain: bool,
    /// `NPC.unlockedSlimeRainbowSpawn` — the Main-global stand-in (a `World`
    /// field in the port).
    pub unlocked_slime_rainbow: bool,
    /// `NPC.downedMoonlord`.
    pub downed_moonlord: bool,
    /// `NPC.downedBoss3` — Skeletron.
    pub downed_skeletron: bool,
    /// `NPC.downedGolemBoss`.
    pub downed_golem: bool,
    /// `Main.GetMoonPhase()` — 0-7 at runtime; the `.wld` stores the raw
    /// `int` (`WorldFile.cs:2100`), so the snapshot carries the full value.
    pub moon_phase: i32,
    /// `WorldGen.crimson` (`World.crimson`, the persisted world evil type —
    /// W4-g69's field, `.wld` flags + `.trwld` v18 tail). The decraft variant
    /// preference (`ShimmerTransforms.cs:22-29`) reads it; `false` is the
    /// corruption default (`WorldFile.cs:3507`'s fallback).
    pub world_crimson: bool,
}

/// What one extraction does. `Execute` is the caller's job: the C# branch names
/// are on the variants so the apply stays 1:1 (`WorldItem.cs:1723-1885`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShimmerOutcome {
    /// No branch applies (the can-shimmer gate refused): the item keeps its
    /// stack, `shimmerTime` stays where it was (`WorldItem.cs:1725-1728`'s implicit
    /// `else` — nothing runs).
    Nothing,
    /// The 4986/560 arms refuse because the event is already unlocked/active
    /// (`:1761-1764`, `:1783-1786`): the item does NOT air out and does not
    /// transform — vanilla returns before any change.
    Refused,
    /// `ItemID.Sets.CommonCoin` (`:1729-1751`): the stack merges by the tier
    /// (silver ×100, gold ×10000, platinum ×1000000 after flooring the stack to
    /// 1; copper has NO switch case — it stays ×1) and `AddCoinLuck` spends the
    /// merged stack.
    CoinMerge {
        /// The tier multiplier (1 / 100 / 10000 / 1000000).
        multiplier: u32,
    },
    /// `GetTransformToItem` (`:1752-1758`): `SetDefaults(target)`, the stack is
    /// preserved, `shimmered = true`.
    Transform { new_type: u16 },
    /// 4986 (`:1759-1780`): the slime-rainbow unlock — the world flag is set,
    /// NPC 681 spawns at the item, the stack drops by one.
    SlimeRainbowUnlock,
    /// 560 (`:1781-1797`): `Main.StartSlimeRain()`, the stack drops by one
    /// (or `shimmered = true` when the stack survives).
    SlimeRainStart,
    /// `makeNPC > 0` (`:1798-1820`): up to `attempts` releases of
    /// `ShimmerTransformToNPC[makeNPC]` when set, else `makeNPC` itself, with
    /// `shimmerTransparency = 1f` on the spawned NPC.
    ReleaseNpc {
        /// The NPC type to spawn (the transform override or `makeNPC`).
        npc_type: u16,
        /// How many releases the spawn-slot budget allows (≤ 50 attempts).
        attempts: u32,
    },
    /// The decraft (`:1821-1866`): `amount` units of the recipe's result are
    /// consumed and the ingredients spawn (`amount * stack` per entry, with the
    /// alchemy discount and the `maxStack` chunking — the caller resolves the
    /// list through [`de craft_ingredients`]).
    Decraft {
        /// The recipe index into `craft::RECIPES` (the C#'s
        /// `GetDecraftingRecipeIndex`).
        recipe_index: usize,
        /// `FindDecraftAmount()` — `stack / createItem.stack`.
        amount: u32,
    },
}

/// `Item.CanShimmer` (`Item.cs:41639-41655`).
pub fn can_shimmer(ctx: &ShimmerContext, item_type: u16, stack: u32, make_npc: u16) -> bool {
    let equivalent = shimmer::shimmer_equivalent_type(item_type, false);
    if shimmer::is_transform_locked(equivalent, ctx.downed_moonlord) {
        return false;
    }
    if equivalent == 560 && ctx.slime_rain {
        return false;
    }
    let create_tile = registry::place_tile(equivalent).map_or(-1, i32::from) as i16;
    let place_style = registry::place_style(equivalent);
    let transform = shimmer::transform_to_item(equivalent, create_tile, place_style, ctx.moon_phase);
    if (equivalent != 4986 || ctx.unlocked_slime_rainbow)
        && transform <= 0
        && !is_item_decraftable_and_unlocked(ctx, item_type, stack)
        && !shimmer::is_common_coin(equivalent)
    {
        return make_npc > 0;
    }
    true
}

/// `ShimmerTransforms.IsItemDecraftableAndIsDecraftUnlocked`
/// (`GameContent/ShimmerTransforms.cs:64-80`): the recipe index exists, is not locked, and
/// the stack covers at least one result.
pub fn is_item_decraftable_and_unlocked(ctx: &ShimmerContext, item_type: u16, stack: u32) -> bool {
    let index =
        decrafting_recipe_index(ctx.world_crimson, shimmer::shimmer_equivalent_type(item_type, true));
    if index < 0 {
        return false;
    }
    if is_recipe_index_decraft_locked(index as usize, ctx.downed_skeletron, ctx.downed_golem) {
        return false;
    }
    let create_stack = craft::RECIPES[index as usize].create.1;
    stack / create_stack > 0
}

/// `ShimmerTransforms.GetDecraftingRecipeIndex` (`GameContent/ShimmerTransforms.cs:15-31`):
/// the `IsCrafted` index, then the world-evil variant preference — a crimson
/// world takes `IsCraftedCrimson[type]` when set (`:22-25`), a corruption
/// world `IsCraftedCorruption[type]` (`:26-29`), else the plain index. -1 when
/// the type has no decrafting recipe. The three sets are
/// `Recipe.UpdateWhichItemsAreCrafted` (`Recipe.cs:15241-15258`): the LAST
/// matching row wins per set — the plain set gates on `!notDecraftable`, the
/// evil sets on the row's `crimson`/`corruption` tag ALONE (no
/// `notDecraftable` gate there). `world_crimson` is `WorldGen.crimson` — the
/// caller threads the persisted [`tr_core::world::World::crimson`] flag
/// (W4-g69's field; the pre-v18 corruption default).
pub fn decrafting_recipe_index(world_crimson: bool, item_type: u16) -> i32 {
    let mut found = -1;
    let mut crimson = -1;
    let mut corruption = -1;
    for (i, r) in craft::RECIPES.iter().enumerate() {
        if r.create.0 != item_type {
            continue;
        }
        if !r.not_decraftable {
            found = i as i32; // `:15245-15248`
        }
        if r.crimson {
            crimson = i as i32; // `:15249-15252`
        }
        if r.corruption {
            corruption = i as i32; // `:15253-15256`
        }
    }
    // `:18-21` — no plain recipe, no decraft (the evil preference only
    // applies when `IsCrafted[type] >= 0`).
    if found < 0 {
        return -1;
    }
    if world_crimson && crimson >= 0 {
        return crimson; // `ShimmerTransforms.cs:22-25`
    }
    if !world_crimson && corruption >= 0 {
        return corruption; // `:26-29`
    }
    found
}

/// `ShimmerTransforms.IsRecipeIndexDecraftLocked` (`GameContent/ShimmerTransforms.cs:47-62`)
/// with the post-Skeletron/Golem flags from `UpdateRecipeSets`
/// (`:82-86` — `ContainsIngredient(154)` / `(1101)` per recipe). The C# reads
/// the live `NPC.downedBoss3`/`NPC.downedGolemBoss` globals directly; the port
/// carries them in the caller's [`ShimmerContext`] and threads them here (a20-s34-3).
pub fn is_recipe_index_decraft_locked(
    index: usize,
    downed_skeletron: bool,
    downed_golem: bool,
) -> bool {
    let Some(recipe) = craft::RECIPES.get(index) else {
        return false;
    };
    if recipe_contains_ingredient(recipe, 154) && !downed_skeletron {
        return true;
    }
    if recipe_contains_ingredient(recipe, 1101) && !downed_golem {
        return true;
    }
    false
}

/// `Recipe.ContainsIngredient` (`Recipe.cs:16756-16773`) over the port's
/// requirement list — the direct item ids only (the C# reads
/// `requiredItemQuickLookup`'s `itemIdOrRecipeGroup`, which for a group entry is
/// the GROUP id, so a bare 154/1101 ingredient is the only match).
fn recipe_contains_ingredient(recipe: &craft::Recipe, item_type: u16) -> bool {
    recipe.required.iter().any(|r| r.item == item_type)
}

/// The `WorldItem.GetShimmered` CommonCoin arm (`WorldItem.cs:1729-1751`)
/// multiplier (`None` when `item_type` is not a common coin): copper 71 has
/// no switch case (×1), silver 72 ×100, gold 73 ×10000, platinum 74 ×1000000.
/// Shared by `resolve_shimmer` and the inline CoinMerge apply (`items.rs`,
/// A05-0071).
pub(crate) fn coin_merge_multiplier(item_type: u16) -> Option<u32> {
    let equivalent = shimmer::shimmer_equivalent_type(item_type, false);
    if !shimmer::is_common_coin(equivalent) {
        return None;
    }
    Some(match equivalent {
        72 => 100,
        73 => 10_000,
        74 => 1_000_000,
        _ => 1,
    })
}

/// `WorldItem.GetShimmered` (`WorldItem.cs:1723-1885`) as a decision function:
/// the chain order IS the branch order, and every arm keeps the C#'s exact
/// guard. `make_npc` is `Item.makeNPC` (the port's generated item data does not
/// carry the field yet — the release arm is roster-blocked until it does).
pub fn resolve_shimmer(
    ctx: &ShimmerContext,
    item_type: u16,
    stack: u32,
    make_npc: u16,
) -> ShimmerOutcome {
    // 1. Coins (`:1729-1751`).
    if let Some(multiplier) = coin_merge_multiplier(item_type) {
        return ShimmerOutcome::CoinMerge { multiplier };
    }
    // 2. Transform to item (`:1752-1758`). The C# resolves the transform on
    // the EQUIVALENT type (`:1725-1727`) — the trophy/lunar arms read
    // `ContentSamples.ItemsByType[shimmerEquivalentType]`
    // (`ShimmerTransforms.cs:95-108`), so the createTile/placeStyle fields
    // come from the equivalent too (the old port read the RAW kind).
    let equivalent = shimmer::shimmer_equivalent_type(item_type, false);
    let create_tile = registry::place_tile(equivalent).map_or(-1, i32::from) as i16;
    let place_style = registry::place_style(equivalent);
    let transform = shimmer::transform_to_item(equivalent, create_tile, place_style, ctx.moon_phase);
    if transform > 0 {
        return ShimmerOutcome::Transform {
            new_type: transform as u16,
        };
    }
    // 3. 4986 — the slime-rainbow unlock (`:1759-1780`).
    if item_type == 4986 {
        if ctx.unlocked_slime_rainbow {
            return ShimmerOutcome::Refused;
        }
        return ShimmerOutcome::SlimeRainbowUnlock;
    }
    // 4. 560 — the Slime Rain (`:1781-1797`).
    if item_type == 560 {
        if ctx.slime_rain {
            return ShimmerOutcome::Refused;
        }
        return ShimmerOutcome::SlimeRainStart;
    }
    // 5. The makeNPC release (`:1798-1820`) — ≤ 50 attempts.
    if make_npc > 0 {
        let npc_type = {
            let override_type = shimmer::transform_to_npc(make_npc);
            if override_type >= 0 {
                override_type as u16
            } else {
                make_npc
            }
        };
        let attempts = stack.min(50);
        return ShimmerOutcome::ReleaseNpc { npc_type, attempts };
    }
    // 6. The decraft (`:1821-1866`). The C# only checks the index here —
    // `FindDecraftAmount()` (`Item.cs:41657-41665`) is `stack /
    // createItem.stack`, which can be 0; the arm still runs (the ingredient
    // walk spawns nothing, `stack -= 0` keeps the drop) and falls through to
    // the shared tail. The `CanShimmer` gate normally refuses such a drop,
    // but `GetShimmered` itself has no `amount > 0` guard.
    let index =
        decrafting_recipe_index(ctx.world_crimson, shimmer::shimmer_equivalent_type(item_type, true));
    if index >= 0 {
        let index = index as usize;
        let amount = stack / craft::RECIPES[index].create.1;
        return ShimmerOutcome::Decraft {
            recipe_index: index,
            amount,
        };
    }
    ShimmerOutcome::Nothing
}

/// One decraft ingredient, resolved through the C#'s `requiredItemQuickLookup`
/// / `customShimmerResults` walk (`WorldItem.cs:1821-1866`): the group entries
/// spend the group's `DecraftItemId` (the cheapest member by value,
/// `RecipeGroup.cs:57-60`), the plain entries their own id. `units` is
/// `amount * entry.stack` AFTER the alchemy discount is applied by the caller's
/// RNG (the discount itself is the caller's, so the draw order stays with the
/// item step).
pub struct DecraftIngredient {
    /// The spawn id (the plain id or the group's dec item).
    pub item_type: u16,
    /// The total units to spawn (chunked by `maxStack` by the caller).
    pub units: u32,
}

/// `RecipeGroup.SortDecraftingEntries` (`RecipeGroup.cs:57-60`): the group's
/// dec id is the cheapest member by item value.
pub fn group_decraft_item(group_id: u16) -> Option<u16> {
    let group = craft::group(group_id)?;
    group
        .members
        .iter()
        .copied()
        .min_by_key(|&m| registry::get(m).map_or(0, |d| d.value))
}

/// The decraft's ingredient list for a recipe index (`WorldItem.cs:1825-1833`'s
/// `enumerable`), with `units` pre-discount. The `customShimmerResults`
/// override (`Recipe.cs:78`, `AddCustomShimmerResult` `:174-183`) replaces the
/// plain `requiredItem` walk when present — the five vanilla rows (Silver
/// Bullet 278, Crystal Bullet 4915, the copper tools 3509/3506/3507) spend
/// their authored result list instead (no recipe-group substitution there:
/// the C# `Select` reads `item.type` directly, `:1828-1832`).
pub fn decraft_ingredients(recipe_index: usize) -> Vec<DecraftIngredient> {
    let Some(recipe) = craft::RECIPES.get(recipe_index) else {
        return Vec::new();
    };
    if let Some(custom) = custom_shimmer_results(recipe.create.0) {
        return custom
            .iter()
            .map(|&(item_type, units)| DecraftIngredient { item_type, units })
            .collect();
    }
    recipe
        .required
        .iter()
        .take_while(|r| r.item > 0)
        .map(|r| {
            let item_type = if r.group != NO_GROUP {
                group_decraft_item(r.group).unwrap_or(r.item)
            } else {
                r.item
            };
            DecraftIngredient {
                item_type,
                units: r.stack,
            }
        })
        .collect()
}

/// `WorldItem.ShimmerEffect` (`WorldItem.cs:1693-1721`): the Item176 cue at
/// the truncated centre + 20 type-309 dusts, each `scale *= 1.2` and a
/// `Next(6)` colour pick (0 → (255,255,210), 1 → (190,245,255), 2 →
/// (255,150,255), default → (190,175,255)). The draws ride the caller's
/// stream — the NPC drain passes `UpdateNpcs` (`Main.cs:17767`), the item
/// chain passes `UpdateItems` (`Main.cs:18024`). The net-146 send is MP-only.
pub(crate) fn shimmer_effect(app: &mut App, center: Vec2, rng_key: crate::app::RngKey) {
    // A05-0069 / `WorldItem.cs:1695-1699`: a netMode 2 host does not play the
    // local effect (no Item176 cue, no dust 309, no `Next(6)` draws) — it
    // broadcasts 146 ShimmerAction kind 0 at the FX position and returns.
    if crate::bug_net::app_net_mode(app) == 2 {
        if let crate::app::NetRole::Host(server) = &app.net {
            server.broadcast(&crate::net::S2c::ShimmerAction(
                crate::net::ShimmerAction::Effect {
                    x: center.x,
                    y: center.y,
                },
            ));
        }
        return;
    }
    // `SoundID.Item176` (`SoundID.cs`'s style row) — the case-2 façade, the
    // 0.9 volume tweak (`sound.rs::item_use_case2`), no pitch variance.
    let idx = crate::soundid::SOUND_STYLES
        .iter()
        .position(|s| s.name == "Item176")
        .expect("Item176 is in the generated style table") as u16;
    let sx = center.x as i32 as f32;
    let sy = center.y as i32 as f32;
    let rng = app.rngs.stream(rng_key);
    app.audio.play_use_sound(idx, sx, sy, 0.0, rng);
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(rng_key);
    for _ in 0..20 {
        // `Dust.NewDust(shimmerPositon, 1, 1, 309)` — the 1x1 box.
        let i = app.dust.new_dust(
            rng,
            &ctx,
            &app.world,
            center,
            1,
            1,
            309,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = app.dust.slot_mut(i);
        d.scale *= 1.2;
        d.color = match rng.next_max(6) {
            0 => tr_core::particles::Color { r: 255, g: 255, b: 210, a: 255 },
            1 => tr_core::particles::Color { r: 190, g: 245, b: 255, a: 255 },
            2 => tr_core::particles::Color { r: 255, g: 150, b: 255, a: 255 },
            _ => tr_core::particles::Color { r: 190, g: 175, b: 255, a: 255 },
        };
    }
}

/// `ItemID.Sets.OverflowProtectionTimeOffset` (`ItemID.cs:94`) — the
/// `timeSinceItemSpawned` seed `Item.NewItem` writes at spawn (`Item.cs:41944`).
/// Mirrors the private `world_sim::items::overflow_protection_offset`; kinds
/// outside the set keep 0.
fn overflow_protection_offset(kind: u16) -> i32 {
    match kind {
        2 | 172 | 593 => 200,
        3 | 61 | 836 | 409 | 3271 | 3277 | 3339 | 3276 | 3272 | 3274 | 3275 | 3338 => 150,
        664 | 834 | 833 | 835 | 169 | 370 | 1246 | 408 | 176 | 3087 | 3066 => 100,
        424 | 1103 => 50,
        _ => 0,
    }
}

/// `WorldItem.SpawnShimmeredItem` (static, `WorldItem.cs:638-648`):
/// `Item.RequestNewItem(source, center, type, stack, prefix 0,
/// ownership None, velocity (itemNumber * (itemNumber % 2 * 2 - 1), 0))`
/// then the modifier writes `shimmerTime = 1, shimmered = true,
/// shimmerWet = true, wet = true`. The explicit velocity REPLACES the
/// scatter draws (`Item.cs:41930-41932` — `velocity.HasValue`), so the only
/// stream draws are the prefix roll's (prefix 0 → none, `Item.cs:505-508`).
/// `item_number` is the C#'s per-chain spawn counter (the decraft's num7,
/// the NPC drop's 0).
pub(crate) fn spawn_shimmered_item(
    app: &mut App,
    center: Vec2,
    item_number: i32,
    item_type: u16,
    stack: u32,
    rng_key: crate::app::RngKey,
) {
    let vx = (item_number * (item_number % 2 * 2 - 1)) as f32;
    let rng = app.rngs.stream(rng_key);
    // prefix 0 — `roll_prefix`'s early return, no draws.
    let prefix = crate::prefix::roll_prefix(item_type, 0, rng);
    let mut drop = crate::item::ItemDrop::new(
        item_type,
        stack.max(1),
        prefix,
        center.x - crate::item::SIZE * 0.5,
        center.y - crate::item::SIZE * 0.5,
        vx,
        0.0,
        0.0,
    );
    // `Item.cs:41944` — `timeSinceItemSpawned = OverflowProtectionTimeOffset[type]`
    // runs before the modifier (`:41953`).
    drop.age_ticks = overflow_protection_offset(item_type);
    // The modifier (`:643-646`).
    drop.shimmer_time = 1.0;
    drop.shimmered = true;
    drop.shimmer_wet = true;
    drop.wet = true;
    // The C# spawn pool is the fixed 400-entry `Main.item` array with
    // `PickAnItemSlotToSpawnItemOn`'s IN-PLACE replacement (`Item.cs:41912`/
    // `:41966`, `Main.cs:1128`); the pool helper keeps every other drop's
    // index (`a20-s34-1`) instead of the old `push` + `remove(0)` 300 cap.
    crate::world_sim::items::push_world_drop(&mut app.items, drop);
}

/// `Recipe.AddCustomShimmerResult`'s five call sites (`Recipe.cs:2193-2194`,
/// `:2202-2203`, `:9664-9665`, `:9674-9675`, `:9694`) keyed by the created
/// item — the port's generated recipe rows carry no `customShimmerResults`
/// list (`tools/gen_recipes.py` does not extract it yet), so the override
/// lives here, verbatim. The C# `null` check (`WorldItem.cs:1826`) means an
/// EMPTY list never occurs — only these five recipes override.
fn custom_shimmer_results(create_type: u16) -> Option<&'static [(u16, u32)]> {
    match create_type {
        // `:2187-2195` — Silver Bullet x70: 70 Musket Balls + 1 Silver Bar
        // normally; the shimmer refunds the balls + a Silver ORE (14).
        278 => Some(&[(97, 70), (14, 1)]),
        // `:2196-2204` — Crystal Bullet x70: the shimmer refunds the balls
        // + 701 (the authored `AddCustomShimmerResult(701)` row) instead of
        // the 705 the craft spends.
        4915 => Some(&[(97, 70), (701, 1)]),
        // `:9657-9666` — Copper Pickaxe (3509): the shimmer refunds 1 Copper
        // Bar (12) + 1 Wood (9) — NOT the 8 bars / 4 wood the craft spends.
        3509 => Some(&[(12, 1), (9, 1)]),
        // `:9667-9676` — Copper Axe (3506): the same 1+1 refund.
        3506 => Some(&[(12, 1), (9, 1)]),
        // `:9690-9695` — Copper Shortsword (3507): 1 Copper Bar only.
        3507 => Some(&[(12, 1)]),
        _ => None,
    }
}

/// The live [`ShimmerContext`] off the app's world flags. `WorldItem.GetShimmered`
/// reads `NPC.unlockedSlimeRainbowSpawn` (`WorldItem.cs:1761`) and
/// `Main.slimeRain` (`:1783`) on every call, and the 4986/560 arms write those
/// globals mid-batch, so the context is rebuilt for each due drop.
fn live_context(app: &App) -> ShimmerContext {
    ShimmerContext {
        slime_rain: app.world.slime_rain,
        unlocked_slime_rainbow: app.world.unlocked_slime_rainbow_spawn,
        downed_moonlord: app.world.downed_moon_lord,
        downed_skeletron: app.world.downed_skeletron,
        downed_golem: app.world.downed_golem,
        moon_phase: app.world.moon_phase,
        world_crimson: app.world.crimson,
    }
}

/// The app-side apply of [`ShimmerOutcome`] — `WorldItem.GetShimmered`'s
/// chain tail (`WorldItem.cs:1723-1885`): the coin merge's luck, the transform
/// replace, the two special events, the release spawn and the decraft's
/// ingredient spawns, then the shared tail (`:1867-1884`).
///
/// `indices` are the drops whose `shimmer_time` crossed 0.9 this step. The
/// spawns ride the same 60 Hz step (the C#'s `SyncItem`/net arm is MP-only, so
/// it is out here); the alchemy discount draws `stream(UpdateItems)` (the C#'s
/// `Main.rand` under the `UpdateItems` swap) exactly like the pot-loot rolls.
pub(crate) fn apply_due_transforms(app: &mut App, indices: &[u32]) {
    for &idx in indices {
        let Some(drop) = app.items.get(idx as usize).cloned() else {
            continue;
        };
        // The inline transform (`WorldItem.cs:540-544`): `ItemDrop::update_shimmer`
        // already applied the Transform arm's in-place state (`:1752-1758`)
        // and the shared tail state (`:1867-1877`) BEFORE this tick's
        // `MoveInWorld` (the repulsion scan and movement saw the transformed
        // drop). Only the tail's app-side effects remain: `ShimmerEffect(Center)`
        // (`:1878`) and progression 27 (`:1880`).
        if drop.shimmer_pending && drop.shimmered {
            shimmer_effect(app, drop.center(), crate::app::RngKey::UpdateItems);
            let _ = app.notify_progression_net(27);
            continue;
        }
        // `Item.makeNPC` — the generated item data carries the column
        // (`registry::make_npc`, S1-P-i36); the release arm fires for the
        // critter/bait kinds whose NPC the roster models (the rest consume
        // the stack unit with no spawn — the C# accounting, ANALYSIS).
        let make_npc = crate::registry::make_npc(drop.kind);
        // Live flags per drop (`WorldItem.cs:1761`, `:1783`): an earlier arm in
        // this batch can set `NPC.unlockedSlimeRainbowSpawn` (4986) or
        // `Main.slimeRain` (560), and `GetShimmered` reads the globals again.
        let ctx = live_context(app);
        if !can_shimmer(&ctx, drop.kind, drop.count, make_npc) {
            continue;
        }
        let outcome = resolve_shimmer(&ctx, drop.kind, drop.count, make_npc);
        let Some(drop_mut) = app.items.get_mut(idx as usize) else {
            continue;
        };
        let mut tail_at_idx = true;
        match outcome {
            ShimmerOutcome::Nothing | ShimmerOutcome::Refused => {}
            ShimmerOutcome::CoinMerge { multiplier } => {
                // `WorldItem.cs:1729-1751` — the platinum arm floors the stack
                // to 1 before the multiply; copper (71) has no switch case.
                let stack = if multiplier == 1_000_000 {
                    drop_mut.count.min(1)
                } else {
                    drop_mut.count
                };
                drop_mut.count = stack.saturating_mul(multiplier);
                // `AddCoinLuck` (`Player.cs:18090-18101`): the merged stack
                // within 1000 px, capped at 1,000,000. The C# sets
                // `luckNeedsSync` only — NO `RecalculateLuck` here (the
                // per-tick `UpdateLuck` rebuilds it, `:18840`); the old port
                // recalculated eagerly (a same-tick luck read deviation).
                let c = drop_mut.center();
                if let Some(p) = app.player.as_mut() {
                    p.add_coin_luck((c.x, c.y), drop_mut.count as i32);
                }
                air_out(app, idx);
            }
            ShimmerOutcome::Transform { new_type } => {
                // `:1752-1758` — `int num = stack; inner.SetDefaults(new);
                // stack = num; shimmered = true`. `SetDefaults` →
                // `ResetStats` zeroes the prefix (`Item.cs:41134`) alongside
                // the per-type stats this drop does not model, and only the
                // stack is restored — the target ships a prefix-0 default
                // even when the source was prefixed.
                // The shared tail (`:1867-1878`) sets shimmerTime = 1 (the
                // stack survives), shimmerWet/wet, velocity *= 0.1 — applied
                // by `shimmer_tail` below, not per-arm.
                drop_mut.kind = new_type;
                drop_mut.prefix = 0;
                drop_mut.shimmered = true;
            }
            ShimmerOutcome::SlimeRainbowUnlock => {
                // `:1759-1780` — the flag, the NPC 681 spawn, the stack--.
                // The C# `NewNPC((int)Center.X + 4, (int)Center.Y, 681)`
                // (`:1767`) truncates the pixel coords FIRST and spawns
                // DIRECTLY (no `ReleaseNPC` gate); the spawned NPC keeps the
                // item's velocity (`:1771`) and gets `shimmerTransparency =
                // 1f` (`:1772`). The spawn takes `app` wholesale, so the
                // drop borrow ends first.
                let (c, v) = (drop_mut.center(), drop_mut.vel);
                app.world.unlocked_slime_rainbow_spawn = true;
                // A5-C0487 / `WorldItem.cs:1765-1766`: `NPC.unlockedSlimeRainbowSpawn
                // = true; NetMessage.SendData(7);` — the `7 WorldData` re-push is
                // the host-only `net_world_repush` seam (SP/client: no-op).
                app.net_world_repush();
                let spawned = crate::world_sim::npcs::spawn_shimmer_new_npc(
                    app,
                    681,
                    c.x as i32 + 4,
                    c.y as i32,
                );
                if spawned {
                    if let Some(npc) = app.npcs.last_mut() {
                        npc.vx = v.x;
                        npc.vy = v.y;
                    }
                }
                crate::app::achievement_hooks::check_real_estate_and_town_slimes(app);
                let Some(drop_mut) = app.items.get_mut(idx as usize) else {
                    continue;
                };
                drop_mut.count = drop_mut.count.saturating_sub(1);
                if drop_mut.count == 0 {
                    air_out(app, idx);
                }
                // NOTE: the C# 4986 arm does NOT set `shimmered` — the drop
                // stays un-shimmered (it can transform again next ramp).
            }
            ShimmerOutcome::SlimeRainStart => {
                // `:1781-1797` — `Main.StartSlimeRain()` (the SP branch's
                // duration), the stack-- or `shimmered = true`. The C# call
                // runs in `WorldItem.UpdateItem` under the `UpdateItems`
                // swap (`Main.cs:18024`) — the duration draw rides
                // `UpdateItems` (S1-A-11 P4 formalizes the items pass).
                // StartSlimeRain's own gates apply (`Main.cs:64744-64764`):
                // the item path is `!Main.raining`-gated by the caller only
                // in vanilla, so pass the live rain state.
                let raining = app.rain.is_raining();
                let started = crate::world_sim::weather::start_slime_rain(
                    &mut app.world,
                    raining,
                    app.rngs.stream(crate::app::RngKey::UpdateItems),
                );
                if started {
                    // A5-C0488 / `Main.cs:66615-66619`: on a host the announce
                    // arm arms the warning locally and sends `7 WorldData`
                    // (`net_world_repush` is the host-only seam; SP/client
                    // no-op). A refused start sends nothing.
                    app.net_world_repush();
                }
                // Re-borrow the drop after the whole-`app` re-push.
                let Some(drop_mut) = app.items.get_mut(idx as usize) else {
                    continue;
                };
                drop_mut.count = drop_mut.count.saturating_sub(1);
                if drop_mut.count == 0 {
                    air_out(app, idx);
                } else {
                    drop_mut.shimmered = true;
                }
            }
            ShimmerOutcome::ReleaseNpc { npc_type, attempts: _ } => {
                // `:1798-1820` — the C# loop: `num3 = 50` attempts, `num4` =
                // the free-slot budget (`GetAvailableAmountOfNPCsToSpawnUpToSlot`
                // `NPC.cs:80635-80654`), and `stack > 0`; EVERY iteration
                // decrements all three and the stack BEFORE the release —
                // a failed release still consumes one unit (the old port
                // only decremented on success and never ran the budget).
                // The release position is the TRUNCATED `(int)Center.X,
                // (int)Bottom.Y` (`:1809`), the override style is 0 when the
                // transform map hits, else the item's `placeStyle`.
                let make_npc = crate::registry::make_npc(app.items[idx as usize].kind);
                let style = if shimmer::transform_to_npc(make_npc) >= 0 {
                    0
                } else {
                    crate::registry::place_style(app.items[idx as usize].kind)
                };
                let mut budget = crate::world_sim::npcs::npc_spawn_budget(
                    app.npcs.len(),
                    app.items[idx as usize].count,
                    200, // A03-0116 / `WorldItem.cs:1802`: explicit `maxNPCs` (200)
                );
                let mut left = 50u32;
                while left > 0 && budget > 0 && app.items[idx as usize].count > 0 {
                    left -= 1;
                    budget -= 1;
                    app.items[idx as usize].count -= 1;
                    let (cx, by) = {
                        let d = &app.items[idx as usize];
                        (d.center().x as i32, (d.pos.y + SIZE_PX) as i32)
                    };
                    crate::world_sim::npcs::spawn_shimmer_release_styled(
                        app, npc_type, cx, by, style,
                    );
                }
                app.items[idx as usize].shimmered = true;
                if app.items[idx as usize].count == 0 {
                    air_out(app, idx);
                }
            }
            ShimmerOutcome::Decraft {
                recipe_index,
                amount,
            } => {
                // Returns `false` when a spawn took the source's own `idx`
                // (full 400-slot pool): the C# source `WorldItem` object is
                // detached from `Main.item` and still runs the shared tail, so
                // `apply_decraft` already emitted its `ShimmerEffect` at the
                // captured source centre and the caller must not call
                // `shimmer_tail(app, idx)` on the newly spawned drop.
                tail_at_idx = apply_decraft(app, idx, recipe_index, amount);
            }
        }
        // `WorldItem.cs:1867-1884` — the shared tail every arm falls through
        // to (the two `Refused` early returns and the `Nothing` gate never
        // reach it): `shimmerTime = stack > 0 ? 1 : 0`, `shimmerWet = true`,
        // `wet = true`, `velocity *= 0.1f`, `ShimmerEffect(Center)` (the
        // Item176 cue + 20 dust 309), `SyncItem` (net-only), progression 27
        // (TRANSMUTE_ITEM), and `TurnToAir` when the stack hit 0.
        // 347 keep-one: e19's `shimmer_tail` wins — the fuller C# window
        // (the shimmerTime/wet resets + the TurnToAir the g15 tail lacked);
        // its `shimmer_effect` burst is the same 176+20×309 machine the g15
        // witness `item_dust::tests::w4_g15_shimmer_effect_burst` now drives
        // directly on this production function (no test-only copy).
        if !matches!(outcome, ShimmerOutcome::Nothing | ShimmerOutcome::Refused) {
            if tail_at_idx {
                shimmer_tail(app, idx);
            }
            let _ = app.notify_progression_net(27);
        }
    }
    // The air-out sweep (`WorldItem.TurnToAir`'s list effect — the C# marks the
    // item inactive and the item array's compaction drops it): the zeroed
    // entries leave once every arm of this step has run, so the collected
    // indices stay valid during the applies.
    app.items.retain(|d| d.instanced || !(d.kind == 0 && d.count == 0));
}

/// The 16x16 item box in pixels (`ItemDrop::SIZE`).
const SIZE_PX: f32 = crate::item::SIZE;

/// `WorldItem.GetShimmered`'s shared tail (`WorldItem.cs:1867-1884`): the
/// `shimmerTime` reset (1 while a stack survives, else 0), the wet flags, the
/// ×0.1 velocity cut, `ShimmerEffect(Center)` and the final `TurnToAir`.
/// `SyncItem` (`:1879`) is net-only — the host's snapshot carries the drop.
fn shimmer_tail(app: &mut App, idx: u32) {
    let (center, alive) = {
        let Some(drop) = app.items.get_mut(idx as usize) else {
            return;
        };
        // `:1867-1874` — `stack > 0 ? shimmerTime = 1f : 0f`.
        drop.shimmer_time = if drop.count > 0 { 1.0 } else { 0.0 };
        // `:1875-1877` — shimmerWet + wet + the velocity cut (W4-e19: the
        // per-drop `wet` flag landed with the honey/water gravity arms).
        drop.shimmer_wet = true;
        drop.wet = true;
        drop.vel *= 0.1;
        (drop.center(), drop.count > 0)
    };
    // `:1878` — `WorldItem.ShimmerEffect(base.Center)` (`:1693-1721`): the
    // Item176 cue at the TRUNCATED pixel coords + 20 dust 309 (scale ×1.2,
    // the four-colour `Next(6)` switch). The draws ride `UpdateItems`
    // (`Main.cs:17779`'s swap - `GetShimmered` runs inside `UpdateItem`).
    // The keeper is the f47 rng_key form (the NPC drain passes UpdateNpcs);
    // the item chain's stream is UpdateItems (the e19 2-arg copy deduped).
    shimmer_effect(app, center, crate::app::RngKey::UpdateItems);
    // `:1881-1884` — `stack == 0` → `TurnToAir` (the arm already zeroed the
    // kind/count via `air_out`; the retain sweep drops it).
    if !alive {
        air_out(app, idx);
    }
}

/// The air-out (`WorldItem.TurnToAir`'s effect on the drop list, `:1881-1884`).
fn air_out(app: &mut App, idx: u32) {
    if let Some(drop) = app.items.get_mut(idx as usize) {
        drop.kind = 0;
        drop.count = 0;
    }
}

/// `WorldItem.GetShimmered`'s decraft arm (`:1821-1866`): per ingredient
/// `amount * entry.stack` units, the alchemy discount (1/3 of the units dropped,
/// one `Next(3)` per unit), `maxStack` chunking and the final
/// `stack -= amount * createItem.stack`.
///
/// Returns `true` when the source still sits at `idx` after the spawns (the
/// caller runs `shimmer_tail(app, idx)` on it), `false` when a spawn took the
/// source's own slot (full 400-slot pool) — the C# `this` object is then
/// detached from `Main.item` and the tail's only world effect, the
/// `ShimmerEffect(Center)` cue, is emitted here at the captured source centre.
fn apply_decraft(app: &mut App, idx: u32, recipe_index: usize, amount: u32) -> bool {
    let center = {
        let drop = &app.items[idx as usize];
        drop.center()
    };
    let ingredients = decraft_ingredients(recipe_index);
    let alchemy = craft::RECIPES.get(recipe_index).is_some_and(|r| r.alchemy);
    // The C# spawns at `base.Center` (`SpawnShimmeredItem` `:633-636` passes
    // `base.Center` to the static `:638-648`), with the per-spawn index
    // `num7` driving the velocity `(num7 * (num7 % 2 * 2 - 1), 0)` — an
    // alternating left/right fan, NOT the random scatter.
    let mut spawns: Vec<(u16, u32)> = Vec::new();
    for ing in ingredients {
        let mut units = ing.units * amount;
        if alchemy {
            // `:1843-1852` — one `Main.rand.Next(3) == 0` per unit; the
            // decraft runs in `WorldItem.GetShimmered` under the `UpdateItems`
            // swap (`Main.cs:17779`), so the draws ride `UpdateItems`.
            for _ in 0..ing.units * amount {
                if app.rngs.stream(crate::app::RngKey::UpdateItems).next_max(3) == 0 {
                    units = units.saturating_sub(1);
                }
            }
        }
        let max_stack = crate::registry::max_stack(ing.item_type);
        while units > 0 {
            let chunk = units.min(max_stack);
            units -= chunk;
            spawns.push((ing.item_type, chunk));
        }
    }
    // `:1853-1858` — the spawn loop runs FIRST, while the source drop is still
    // live (its `age_ticks` still participates in the 400-slot pool's
    // replacement pick, exactly like the C# `this.timeSinceItemSpawned`).
    let mut reused_source_slot = false;
    for (n, (kind, count)) in spawns.into_iter().enumerate() {
        // `SpawnShimmeredItem` (`:638-648`) → `Item.RequestNewItem(source,
        // center, type, stack, prefix: 0, ownership: None, velocity:
        // (n * (n % 2 * 2 - 1), 0), modifier)`. The modifier sets
        // shimmerTime = 1, shimmered = true, shimmerWet = true, wet = true.
        // `prefix: 0` draws NOTHING (`Item.Prefix` `:505-508` returns early);
        // the explicit velocity skips the two scatter draws (`Item.cs:41930-
        // 41933`) — so a shimmered spawn is RNG-FREE apart from the alchemy
        // discount above. The old port ran the full random scatter + prefix
        // roll (a stream deviation).
        let vx = (n as i32 * (n as i32 % 2 * 2 - 1)) as f32;
        let mut drop = ItemDrop::new(kind, count, 0, 0.0, 0.0, vx, 0.0, 0.0);
        // `Item.cs:41944` — `timeSinceItemSpawned = OverflowProtectionTimeOffset[type]`.
        drop.age_ticks = overflow_protection_offset(kind);
        // `worldItem.Center = center` (`Item.cs:41928`) — the box centres on
        // the source drop's centre.
        drop.pos = center - Vec2::splat(SIZE_PX * 0.5);
        drop.shimmer_time = 1.0;
        drop.shimmered = true;
        drop.shimmer_wet = true;
        drop.wet = true; // `WorldItem.cs:646` — the modifier sets `wet` too.
        // In-place 400-slot pool insert (the C# `Main.item` write,
        // `Item.cs:41912`/`:41966`/`:41927`) — no index shift under the cap.
        let slot = crate::world_sim::items::push_world_drop(&mut app.items, drop);
        if slot == idx as usize {
            // A full pool handed the source's own slot to this spawn: in C#
            // `Main.item[idx]` now holds the new `WorldItem` while the old
            // source object lives on for the tail only.
            reused_source_slot = true;
        }
    }
    if reused_source_slot {
        // The source is detached (C# `this` no longer in `Main.item`): its
        // tail (`:1867-1884`) only emits `ShimmerEffect(Center)` into the
        // world (the velocity cut / wet flags / `TurnToAir` died with the
        // detached object). The spawned drop keeps its explicit velocity.
        shimmer_effect(app, center, crate::app::RngKey::UpdateItems);
        return false;
    }
    // `:1860-1865` — `stack -= amount * createItem.stack`; `stack <= 0` →
    // `stack = 0; type = 0`, AFTER the spawns (the C# order). The C# does NOT
    // set `shimmered` on a surviving decraft source (the old port did — a
    // deviation: the source keeps ramping and can decraft again).
    let create_stack = craft::RECIPES.get(recipe_index).map_or(1, |r| r.create.1);
    if let Some(drop) = app.items.get_mut(idx as usize) {
        drop.count = drop.count.saturating_sub(amount * create_stack);
        if drop.count == 0 {
            air_out(app, idx);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> ShimmerContext {
        ShimmerContext {
            slime_rain: false,
            unlocked_slime_rainbow: false,
            downed_moonlord: false,
            downed_skeletron: true,
            downed_golem: true,
            moon_phase: 0,
            world_crimson: false,
        }
    }

    #[test]
    fn coins_merge_by_tier() {
        // `WorldItem.cs:1729-1751` — the tier table.
        assert_eq!(
            resolve_shimmer(&ctx(), 71, 5, 0),
            ShimmerOutcome::CoinMerge { multiplier: 1 }
        );
        assert_eq!(
            resolve_shimmer(&ctx(), 72, 5, 0),
            ShimmerOutcome::CoinMerge { multiplier: 100 }
        );
        assert_eq!(
            resolve_shimmer(&ctx(), 73, 5, 0),
            ShimmerOutcome::CoinMerge { multiplier: 10_000 }
        );
        // The platinum arm floors the stack to 1 in the C# before the multiply;
        // the caller applies that (`WorldItem.cs:1739-1744`).
        assert_eq!(
            resolve_shimmer(&ctx(), 74, 5, 0),
            ShimmerOutcome::CoinMerge {
                multiplier: 1_000_000
            }
        );
    }

    #[test]
    fn transform_beats_decraft_and_the_release() {
        // The chain order: a set hit resolves as the transform even when a
        // decraft exists.
        let out = resolve_shimmer(&ctx(), 11, 99, 0); // Iron Ore → Tin Ore
        assert_eq!(out, ShimmerOutcome::Transform { new_type: 699 });
    }

    #[test]
    fn the_4986_and_560_arms_refuse_when_already_done() {
        assert_eq!(resolve_shimmer(&ctx(), 4986, 1, 0), ShimmerOutcome::SlimeRainbowUnlock);
        assert_eq!(
            resolve_shimmer(
                &ShimmerContext {
                    unlocked_slime_rainbow: true,
                    ..ctx()
                },
                4986,
                1,
                0
            ),
            ShimmerOutcome::Refused
        );
        assert_eq!(resolve_shimmer(&ctx(), 560, 1, 0), ShimmerOutcome::SlimeRainStart);
        assert_eq!(
            resolve_shimmer(
                &ShimmerContext {
                    slime_rain: true,
                    ..ctx()
                },
                560,
                1,
                0
            ),
            ShimmerOutcome::Refused
        );
    }

    #[test]
    fn the_release_uses_the_transform_override_and_the_attempt_budget() {
        // `NPCID.cs:10470`: the Eye of Cthulhu (3) transforms the release to 21.
        assert_eq!(
            resolve_shimmer(&ctx(), 2002, 60, 3),
            ShimmerOutcome::ReleaseNpc {
                npc_type: 21,
                attempts: 50 // ≤ 50 attempts
            }
        );
        // An unmapped makeNPC spawns itself, capped by the stack.
        assert_eq!(
            resolve_shimmer(&ctx(), 2002, 4, 9999),
            ShimmerOutcome::ReleaseNpc {
                npc_type: 9999,
                attempts: 4
            }
        );
    }

    #[test]
    fn the_decraft_resolves_the_recipe_and_the_amount() {
        // Recipe 62 is Silk Rope x30 from Silk (225) (`recipes_gen.rs`) — the
        // type is in no transform set entry, so the decraft is the arm.
        assert_eq!(decrafting_recipe_index(false, 3077), 62);
        assert_eq!(
            resolve_shimmer(&ctx(), 3077, 60, 0),
            ShimmerOutcome::Decraft {
                recipe_index: 62,
                amount: 2 // 60 / 30
            }
        );
        // Below one result unit the C# `GetShimmered` STILL enters the decraft
        // arm with `FindDecraftAmount() == 0` (`Item.cs:41664` — no guard);
        // the ingredient walk spawns nothing and `stack -= 0` keeps the drop.
        // (`CanShimmer` refuses such a drop earlier, so this only matters for
        // a direct `GetShimmered` call — the resolve mirrors the C# branch.)
        assert_eq!(
            resolve_shimmer(&ctx(), 3077, 29, 0),
            ShimmerOutcome::Decraft {
                recipe_index: 62,
                amount: 0
            }
        );
        // A torch (8) is in the transform set (8 → 5353), so the transform arm
        // runs first — the chain order, not the decraft.
        assert_eq!(
            resolve_shimmer(&ctx(), 8, 30, 0),
            ShimmerOutcome::Transform { new_type: 5353 }
        );
    }

    #[test]
    fn the_decraft_lock_reads_the_skeletron_golem_ingredients() {
        // A Soul-of-Night (154) recipe is post-Skeletron; with Skeletron down
        // it is available, with Skeletron alive it is locked.
        let locked = craft::RECIPES
            .iter()
            .enumerate()
            .find(|(_, r)| r.required.iter().any(|req| req.item == 154));
        let Some((idx, _)) = locked else {
            return; // no 154 recipe in the port's data — nothing to lock
        };
        assert!(is_recipe_index_decraft_locked(idx, false, true));
        assert!(!is_recipe_index_decraft_locked(idx, true, true));
    }

    fn ings_len(index: usize) -> usize {
        decraft_ingredients(index).len()
    }

    fn first_unit(index: usize) -> u32 {
        decraft_ingredients(index)[0].units
    }

    #[test]
    fn group_ingredients_spend_the_dec_item() {
        // The WOOD group (25): its dec item is the cheapest member.
        let wood = group_decraft_item(craft::RecipeGroups::WOOD).expect("wood group");
        assert!(craft::group(craft::RecipeGroups::WOOD).unwrap().members.contains(&wood));
        // Recipe 62 (Silk Rope x30 from item 225 x1) decrafts to that id with the
    // authored stack — and the WOOD-group substitution: recipe 0 (Torch x3)
    // spends the group's dec id, not the authored `9` directly.
        assert_eq!((ings_len(62), first_unit(62)), (1, 1));
        let torch = decraft_ingredients(0);
        assert!(torch.iter().any(|i| i.item_type == 23), "the gel entry");
        let wood = group_decraft_item(craft::RecipeGroups::WOOD).expect("wood group");
        assert!(
            torch.iter().any(|i| i.item_type == wood),
            "the wood group's dec item {wood}"
        );
    }

    #[test]
    fn can_shimmer_gates_on_the_transform_and_the_locks() {
        // Post-Moonlord locked.
        assert!(!can_shimmer(&ctx(), 1326, 1, 0));
        assert!(can_shimmer(
            &ShimmerContext {
                downed_moonlord: true,
                ..ctx()
            },
            1326,
            1,
            0
        ));
        // A coin always can.
        assert!(can_shimmer(&ctx(), 71, 1, 0));
        // A decraftable stack can; below one unit it cannot.
        assert!(can_shimmer(&ctx(), 3077, 60, 0));
        assert!(!can_shimmer(&ctx(), 3077, 29, 0));
        // A plain unmapped item only via makeNPC.
        assert!(!can_shimmer(&ctx(), 2, 1, 0));
        assert!(can_shimmer(&ctx(), 2, 1, 42));
        // 560 with the rain already active cannot.
        assert!(!can_shimmer(
            &ShimmerContext {
                slime_rain: true,
                ..ctx()
            },
            560,
            1,
            0
        ));
    }

    #[test]
    fn the_special_arms_precede_the_decraft_fall_through() {
        // 560 (Slime Crown) has a decraftable recipe AND the Slime Rain arm
        // (`WorldItem.cs:1781-1797`); the arm runs before the decraft, so an
        // already-raining world returns Refused, not `Decraft`.
        let idx = decrafting_recipe_index(false, 560);
        assert!(idx >= 0, "560 must stay decraftable for the order witness");
        assert_eq!(craft::RECIPES[idx as usize].create.0, 560);
        assert_eq!(
            resolve_shimmer(
                &ShimmerContext {
                    slime_rain: true,
                    ..ctx()
                },
                560,
                1,
                0
            ),
            ShimmerOutcome::Refused
        );
        assert_eq!(
            resolve_shimmer(&ctx(), 560, 1, 0),
            ShimmerOutcome::SlimeRainStart
        );
        // 4986 has no recipe at all: the unlock arm is the only branch, so
        // Refused (not the Nothing fall-through) witnesses its position.
        assert_eq!(decrafting_recipe_index(false, 4986), -1);
        assert_eq!(
            resolve_shimmer(
                &ShimmerContext {
                    unlocked_slime_rainbow: true,
                    ..ctx()
                },
                4986,
                1,
                0
            ),
            ShimmerOutcome::Refused
        );
    }

    // --- W4-e19: the f47-second-half census fixes -------------------------

    #[test]
    fn w4_e19_custom_shimmer_results_override_the_required_list() {
        // `Recipe.cs:2193-2194` — Silver Bullet (278, recipe 266) refunds
        // 70 Musket Balls + 1 Silver Ore (14), NOT the 70 balls + 1 Silver
        // Bar (21) the craft spends. The override replaces the whole list.
        let idx = decrafting_recipe_index(false, 278) as usize;
        let ings = decraft_ingredients(idx);
        assert_eq!(ings.len(), 2);
        assert_eq!((ings[0].item_type, ings[0].units), (97, 70));
        assert_eq!((ings[1].item_type, ings[1].units), (14, 1));
        // `:9664-9665` — Copper Pickaxe (3509) refunds 1 Copper Bar (12) +
        // 1 Wood (9), NOT the 8 bars / 4 wood the craft spends (the group
        // substitution is bypassed — the C# `Select` reads `item.type`).
        let idx = decrafting_recipe_index(false, 3509) as usize;
        let ings = decraft_ingredients(idx);
        assert_eq!(ings.len(), 2);
        assert_eq!((ings[0].item_type, ings[0].units), (12, 1));
        assert_eq!((ings[1].item_type, ings[1].units), (9, 1));
        // `:9694` — Copper Shortsword (3507) refunds 1 Copper Bar only.
        let idx = decrafting_recipe_index(false, 3507) as usize;
        let ings = decraft_ingredients(idx);
        assert_eq!(ings.len(), 1);
        assert_eq!((ings[0].item_type, ings[0].units), (12, 1));
        // A recipe with NO override keeps the plain required walk (Silk
        // Rope 3077 → 1 Silk 225).
        let idx = decrafting_recipe_index(false, 3077) as usize;
        let ings = decraft_ingredients(idx);
        assert_eq!(ings.len(), 1);
        assert_eq!((ings[0].item_type, ings[0].units), (225, 1));
    }

    #[test]
    fn w4_e19_the_transform_resolves_on_the_equivalent_type() {
        // `WorldItem.cs:1725-1727` resolves both `GetTransformToItem` and the
        // decraft index on the EQUIVALENT type, and `ShimmerTransforms.cs:95-108`
        // reads `ContentSamples.ItemsByType[type]` (the equivalent) for the
        // trophy/lunar arms. The port reads `registry::place_tile/
        // place_style(equivalent)` to match. For decrafting `Item.cs:41669-41677`
        // is TWO INDEPENDENT guards: the `ShimmerCountsAsItemForDecraft` row
        // (none of these rows), else the plain `ShimmerCountsAsItem` row — so
        // these six pairs still remap to `eq` and decraft via `eq`'s recipe
        // (a20-s34-2; the raw types create no recipe themselves).
        for (raw, eq, recipe) in [
            (5358u16, 5437u16, 3367usize), // Shellphone family → the dummy
            (5361, 5437, 3367),
            (5360, 5437, 3367),
            (5359, 5437, 3367),
            (5455, 5323, 550),  // → DontHurtComboBook (recipe 550)
            (6195, 6190, 2782), // → OldStyleParkourBook (recipe 2782)
        ] {
            assert_eq!(shimmer::shimmer_equivalent_type(raw, false), eq);
            // The decraft reads `GetShimmerEquivalentType(forDecrafting: true)`,
            // which for these rows is the same `eq` — so the decraft is `eq`'s
            // recipe, not `Nothing`/a refused gate.
            assert_eq!(
                resolve_shimmer(&ctx(), raw, 1, 0),
                ShimmerOutcome::Decraft {
                    recipe_index: recipe,
                    amount: 1,
                }
            );
            assert!(can_shimmer(&ctx(), raw, 1, 0));
        }
        // The lunar-brick arm IS reachable directly (3461, no remap): the
        // moon-phase table drives it (`ShimmerTransforms.cs:106-108`) — the
        // RAW enum index 0 is Full (`Enums/MoonPhase.cs`, round 3 census).
        assert_eq!(
            resolve_shimmer(&ShimmerContext { moon_phase: 0, ..ctx() }, 3461, 1, 0),
            ShimmerOutcome::Transform { new_type: 5408 }
        );
    }

    #[test]
    fn w4_e19_the_release_budget_counts_free_slots() {
        // A03-0116 / `NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot`
        // (`NPC.cs:81614-81633`): `WorldItem.cs:1802` passes `maxNPCs` = 200;
        // the free count over 0..200 is capped at the wanted amount.
        use crate::world_sim::npcs::npc_spawn_budget;
        assert_eq!(npc_spawn_budget(0, 60, 200), 60); // 200 free, want 60
        assert_eq!(npc_spawn_budget(190, 60, 200), 10); // 10 free, want 60
        assert_eq!(npc_spawn_budget(200, 60, 200), 0); // full
        assert_eq!(npc_spawn_budget(250, 60, 200), 0); // over-full saturates
        assert_eq!(npc_spawn_budget(0, 0, 200), 0); // want 0 → 0 (no draw)
        // The C# default `highestNPCSlotIndexWeWillPick` is 100
        // (`NPC.cs:81614`): a live roster of 90 leaves 10 slots, not 60.
        assert_eq!(npc_spawn_budget(90, 60, 100), 10);
        assert_eq!(npc_spawn_budget(100, 60, 100), 0);
        assert_eq!(npc_spawn_budget(0, 60, 100), 60);
    }

    #[test]
    fn w4_e19_the_decraft_arm_runs_at_zero_amount() {
        // `WorldItem.cs:1821` — the branch is `decraftingRecipeIndex >= 0`,
        // NOT `amount > 0`. A 29-stack of Silk Rope (recipe 62, create 30)
        // resolves Decraft{amount: 0}: the walk spawns nothing, the source
        // keeps its 29. (`CanShimmer` refuses it earlier — this pins the
        // resolve's branch shape against a direct GetShimmered call.)
        assert_eq!(
            resolve_shimmer(&ctx(), 3077, 29, 0),
            ShimmerOutcome::Decraft { recipe_index: 62, amount: 0 }
        );
    }

    /// W4-e19 — the crimson/corruption decraft variant
    /// (`ShimmerTransforms.cs:22-29`, the `Recipe.cs:15249-15256` tags):
    /// Monster Lasagna (5092) has a corruption row (90, Rotten Chunk 68 ×8)
    /// and a crimson row (91, Vertebrae 1330 ×8). The PERSISTED world-evil
    /// flag (`World.crimson`, the g69 field + `.trwld` v18 tail) picks the
    /// variant; the ingredients follow. The old thread-local hook is gone —
    /// the preference reads the world through [`ShimmerContext`].
    #[test]
    fn w4_e19_the_decraft_variant_follows_the_world_evil() {
        // The corruption world (the default): row 90, the Rotten Chunk.
        let idx = decrafting_recipe_index(false, 5092);
        assert_eq!(idx, 90, "the corruption variant");
        let ings = decraft_ingredients(idx as usize);
        assert_eq!(ings.len(), 1);
        assert_eq!((ings[0].item_type, ings[0].units), (68, 8));
        // The crimson world: row 91, the Vertebrae.
        let idx = decrafting_recipe_index(true, 5092);
        assert_eq!(idx, 91, "the crimson variant");
        let ings = decraft_ingredients(idx as usize);
        assert_eq!((ings[0].item_type, ings[0].units), (1330, 8));
        // The resolve rides the same preference (the Decraft arm's index).
        assert_eq!(
            resolve_shimmer(&ShimmerContext { world_crimson: true, ..ctx() }, 5092, 1, 0),
            ShimmerOutcome::Decraft { recipe_index: 91, amount: 1 }
        );
        assert_eq!(
            resolve_shimmer(&ctx(), 5092, 1, 0),
            ShimmerOutcome::Decraft { recipe_index: 90, amount: 1 }
        );
        // A type with NO evil variant keeps the plain index in both worlds
        // (Silk Rope 3077, recipe 62).
        assert_eq!(decrafting_recipe_index(false, 3077), 62);
        assert_eq!(decrafting_recipe_index(true, 3077), 62);
    }

    /// c2296: `WorldItem.GetShimmered` reads `NPC.unlockedSlimeRainbowSpawn`
    /// (`WorldItem.cs:1761`) per call; two 4986 drops due in the same batch
    /// must spawn ONE NPC 681 and spend ONE stack unit — the second sees the
    /// live flag and returns (`:1762-1764`).
    #[test]
    fn apply_due_transforms_refreshes_the_rainbow_flag_between_drops() {
        let mut w = tr_core::World::new("sh".into(), 100, 100);
        w.world_surface = 300.0;
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = w;
        let mut a = ItemDrop::new(4986, 2, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmer_time = 1.0;
        let mut b = ItemDrop::new(4986, 1, 0, 120.0, 100.0, 0.0, 0.0, 0.0);
        b.shimmer_time = 1.0;
        app.items.push(a);
        app.items.push(b);
        apply_due_transforms(&mut app, &[0, 1]);
        assert!(app.world.unlocked_slime_rainbow_spawn);
        assert_eq!(
            app.npcs
                .iter()
                .filter(|n| n.kind == crate::npc::NpcKind::TownSlimeRainbow)
                .count(),
            1,
            "only the first 4986 spawns NPC 681"
        );
        assert_eq!(app.items[0].count, 1, "the first drop spends one unit");
        assert_eq!(app.items[1].count, 1, "the refused second drop keeps its stack");
        assert!(!app.items[1].shimmer_wet, "the refused drop never reaches the tail");
    }

    /// c2296: the 560 twin — `Main.slimeRain` is read live (`WorldItem.cs:1783`);
    /// after the first 560 starts the rain, the second due 560 returns without
    /// consuming a unit or running the tail.
    #[test]
    fn apply_due_transforms_refreshes_the_slime_rain_flag_between_drops() {
        let mut w = tr_core::World::new("sh".into(), 100, 100);
        w.world_surface = 300.0;
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = w;
        let mut a = ItemDrop::new(560, 2, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmer_time = 1.0;
        let mut b = ItemDrop::new(560, 1, 0, 120.0, 100.0, 0.0, 0.0, 0.0);
        b.shimmer_time = 1.0;
        app.items.push(a);
        app.items.push(b);
        apply_due_transforms(&mut app, &[0, 1]);
        assert!(app.world.slime_rain, "the first 560 started the rain");
        assert_eq!(app.items[0].count, 1);
        assert!(app.items[0].shimmered, "the surviving first stack is marked");
        assert_eq!(app.items[1].count, 1, "the refused second drop keeps its stack");
        assert!(!app.items[1].shimmered, "the refused drop is untouched");
        assert!(!app.items[1].shimmer_wet, "the refused drop never reaches the tail");
    }

    /// W4-e19 CONSUME witness — the flag the decraft reads is the PERSISTED
    /// `World.crimson`: a crimson world survives the `.trwld` v18 round trip
    /// (g69's tail byte) and the reloaded world's decraft flips to row 91;
    /// a pre-v18 file loads the corruption default (`WorldFile.cs:3507`'s
    /// fallback) and decrafts row 90 even when the payload world was crimson.
    #[test]
    fn w4_e19_the_crimson_world_decraft_reads_the_persisted_flag() {
        let mut w = tr_core::world::World::new("Test".into(), 64, 48);
        w.crimson = true;
        let mut buf =
            tr_core::save::to_bytes(&w, &tr_core::save::WorldSide::default()).unwrap();
        let (back, _) = tr_core::save::parse(&buf).unwrap();
        assert!(back.crimson, "the crimson world survives the reload");
        let reloaded = ShimmerContext { world_crimson: back.crimson, ..ctx() };
        assert_eq!(
            resolve_shimmer(&reloaded, 5092, 1, 0),
            ShimmerOutcome::Decraft { recipe_index: 91, amount: 1 }
        );
        // The pre-v18 truncation: the version patched to 17, the crimson
        // tail byte gone — the corruption default decrafts row 90.
        buf.truncate(buf.len() - 1);
        crate::test_world_helpers::downgrade_trwld_to(&mut buf, 17);
        let (old, _) = tr_core::save::parse(&buf).unwrap();
        assert!(!old.crimson, "a pre-v18 file keeps the corruption default");
        let legacy = ShimmerContext { world_crimson: old.crimson, ..ctx() };
        assert_eq!(
            resolve_shimmer(&legacy, 5092, 1, 0),
            ShimmerOutcome::Decraft { recipe_index: 90, amount: 1 }
        );
    }

    /// c2295: `Item.NewItem` writes `timeSinceItemSpawned =
    /// OverflowProtectionTimeOffset[type]` (`Item.cs:41944`). The shimmer
    /// spawns ride `Item.RequestNewItem` (`WorldItem.cs:638-648`) and the
    /// decraft loop, so both seed the drop age instead of leaving 0.
    #[test]
    fn shimmer_spawns_seed_the_overflow_protection_age() {
        // `ItemID.cs:94` — the offset table.
        assert_eq!(overflow_protection_offset(2), 200);
        assert_eq!(overflow_protection_offset(172), 200);
        assert_eq!(overflow_protection_offset(593), 200);
        assert_eq!(overflow_protection_offset(3), 150);
        assert_eq!(overflow_protection_offset(61), 150);
        assert_eq!(overflow_protection_offset(3271), 150);
        assert_eq!(overflow_protection_offset(664), 100);
        assert_eq!(overflow_protection_offset(3087), 100);
        assert_eq!(overflow_protection_offset(424), 50);
        assert_eq!(overflow_protection_offset(1103), 50);
        assert_eq!(overflow_protection_offset(12), 0);

        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.items.clear();
        // The NPC-drain / shared `SpawnShimmeredItem` path: Dirt (2 → 200).
        spawn_shimmered_item(
            &mut app,
            Vec2::new(100.0, 100.0),
            0,
            2,
            1,
            crate::app::RngKey::UpdateItems,
        );
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 2);
        assert_eq!(app.items[0].age_ticks, 200, "`Item.cs:41944` dirt offset");

        // The `apply_decraft` spawn loop: recipe 623 (Stone Slab) refunds
        // Stone Block (3 → 150).
        app.items.clear();
        let mut src = ItemDrop::new(2119, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        src.shimmer_time = 1.0;
        app.items.push(src);
        let recipe = crate::craft::RECIPES
            .iter()
            .position(|r| r.create == (2119, 1) && r.required.iter().any(|q| q.item == 3))
            .expect("Stone Slab recipe");
        assert!(apply_decraft(&mut app, 0, recipe, 1));
        let spawned = app
            .items
            .iter()
            .find(|d| d.kind == 3)
            .expect("Stone Block refund spawned");
        assert_eq!(spawned.age_ticks, 150, "`Item.cs:41944` stone offset");
    }

    /// c21212/c21213: `WorldItem.cs:1853-1865` spawns every ingredient FIRST
    /// while the source is still live and only then decrements / zeroes it. At
    /// a full 400-slot pool the replacement pick (`Item.cs:41966-42027`) can
    /// hand the source's own slot to a spawn: the C# source `WorldItem` is then
    /// detached from `Main.item` and its tail (`:1867-1884`) no longer touches
    /// the new drop (its explicit velocity survives and the tail is not run on
    /// it a second time).
    #[test]
    fn decraft_at_full_pool_detaches_the_source_slot() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.items.clear();
        let recipe = crate::craft::RECIPES
            .iter()
            .position(|r| r.create == (2119, 1) && r.required.iter().any(|q| q.item == 3))
            .expect("Stone Slab recipe");
        // The source is the oldest drop (age 1000), so the full pool picks it.
        let mut src = ItemDrop::new(2119, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        src.shimmer_time = 1.0;
        src.age_ticks = 1000;
        app.items.push(src);
        for i in 1..400 {
            let mut d = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
            d.age_ticks = i; // below PICKUP_REPLACEMENT_TIME and below 1000
            app.items.push(d);
        }
        let handled = apply_decraft(&mut app, 0, recipe, 1);
        assert!(!handled, "the spawn took the source slot — no tail on the new drop");
        assert_eq!(app.items.len(), 400);
        assert_eq!(app.items[0].kind, 3, "the ingredient now owns slot 0");
        assert_eq!(app.items[0].count, 1, "the ingredient's stack is untouched");
        assert_eq!(app.items[0].age_ticks, 150, "its spawn age, not the source's");
    }

    /// A05-0069 — `WorldItem.cs:1695-1699`: a netMode 2 host does not play the
    /// local ShimmerEffect; it broadcasts 146 ShimmerAction kind 0 and returns
    /// (no Item176 cue, no 20x309 dust, no `Next(6)` draws). SP keeps the
    /// local effect.
    #[test]
    fn a05_0069_host_shimmer_effect_skips_the_local_fx_and_draws() {
        let c = Vec2::new(100.0, 100.0);
        let mut host = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        host.gfx_quality.max_dust_to_draw = 6000;
        host.camera = c;
        host.net =
            crate::app::NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        *host.rngs.stream(crate::app::RngKey::UpdateItems) = tr_core::UnifiedRandom::new(0);
        shimmer_effect(&mut host, c, crate::app::RngKey::UpdateItems);
        let n309 = host
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 309)
            .count();
        assert_eq!(n309, 0, "the host plays no local ShimmerEffect dust");
        assert_eq!(
            *host.rngs.stream(crate::app::RngKey::UpdateItems),
            tr_core::UnifiedRandom::new(0),
            "the host consumed none of the 20 Next(6) draws"
        );

        let mut sp = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        sp.gfx_quality.max_dust_to_draw = 6000;
        sp.camera = c;
        *sp.rngs.stream(crate::app::RngKey::UpdateItems) = tr_core::UnifiedRandom::new(0);
        shimmer_effect(&mut sp, c, crate::app::RngKey::UpdateItems);
        let n309 = sp
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 309)
            .count();
        assert!(n309 >= 20, "SP plays the 20-dust burst: {n309}");
        assert_ne!(
            *sp.rngs.stream(crate::app::RngKey::UpdateItems),
            tr_core::UnifiedRandom::new(0),
            "SP drew the effect on the UpdateItems stream"
        );
    }

    // --- AUDIT-5 fix7 md-85: C0487 / C0488 WorldData re-push on a host -----

    /// A host-role app with one due drop at slot 0, applied while a loopback
    /// peer is registered `IN_WORLD`; returns the frames the peer received.
    fn host_shimmer_frames(kind: u16, stack: u32, slime_rain: bool) -> Vec<crate::net::S2c> {
        use std::io::Read;
        let mut w = tr_core::World::new("sh".into(), 100, 100);
        w.world_surface = 300.0;
        w.slime_rain = slime_rain;
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = w;
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let mut peer = std::net::TcpStream::connect(server.addr()).expect("loopback peer");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the loopback peer registered");
        // The `SendData` fan-out gate: State 10 opens `slot.broadcast`.
        server.set_state(1, crate::net::slot_state::IN_WORLD);
        app.net = crate::app::NetRole::Host(server);
        let mut a = ItemDrop::new(kind, stack, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmer_time = 1.0;
        app.items.push(a);
        apply_due_transforms(&mut app, &[0]);
        peer.set_read_timeout(Some(std::time::Duration::from_millis(400)))
            .unwrap();
        let mut frames = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            if peer.read_exact(&mut hdr).is_err() {
                break;
            }
            let len = u16::from_le_bytes(hdr) as usize;
            if len < 3 {
                break;
            }
            let mut body = vec![0u8; len - 2];
            if peer.read_exact(&mut body).is_err() {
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

    /// A5-C0487 — `WorldItem.cs:1765-1766`: the 4986 arm sets
    /// `NPC.unlockedSlimeRainbowSpawn = true` and sends `7 WorldData`. The
    /// loopback client must receive a `WorldInfo` carrying bit 3 of flag byte
    /// 8 (`MessageBuffer.cs` f[8]: unlockedSlimeRainbowSpawn).
    #[test]
    fn a5_c0487_4986_unlock_repushes_world_data_on_host() {
        let frames = host_shimmer_frames(4986, 1, false);
        let info = frames.iter().find_map(|f| match f {
            crate::net::S2c::WorldInfo(info) => Some(info),
            _ => None,
        });
        let info = info.expect("host sends WorldInfo (NetMessage.SendData(7)) on the 4986 unlock");
        assert!(
            info.world_flags[8].get(3),
            "WorldData carries unlockedSlimeRainbowSpawn = true (f[8].bit 3)"
        );
    }

    /// A5-C0488 — `Main.cs:66615-66619`: the 560 arm runs `StartSlimeRain()`;
    /// on a host that started the rain, `SendData(7)` re-pushes the header
    /// (`slimeRain` = f[2].bit 2). A refused start (already raining) sends
    /// nothing.
    #[test]
    fn a5_c0488_560_start_slime_rain_repushes_world_data_on_host() {
        let frames = host_shimmer_frames(560, 1, false);
        let info = frames.iter().find_map(|f| match f {
            crate::net::S2c::WorldInfo(info) => Some(info),
            _ => None,
        });
        let info =
            info.expect("host sends WorldInfo (NetMessage.SendData(7)) after starting slime rain");
        assert!(
            info.world_flags[2].get(2),
            "WorldData carries Main.slimeRain = true (f[2].bit 2)"
        );
        // Already raining: `can_shimmer` refuses 560 and `start_slime_rain`
        // would return false (`Main.cs:66580` / `:66597-66600`) — no re-push.
        let refused = host_shimmer_frames(560, 1, true);
        assert!(
            refused
                .iter()
                .all(|f| !matches!(f, crate::net::S2c::WorldInfo(_))),
            "a refused 560 arm does not send WorldData"
        );
    }
}
