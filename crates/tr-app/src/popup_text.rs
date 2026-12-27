//! `Terraria.PopupText` (`PopupText.cs:10-998`) — the floating item-name
//! popups. Ported: the reforge reveal (W4-g57): the two contexts
//! `ItemReforge` / `ItemReforge_Best` that `Main.ReforgeItemInReforgeSlot`
//! spawns (`Main.cs:43004`); plus (c1486) the item-pickup contexts
//! `RegularItemPickup` / `ItemPickupToVoidContainer` through
//! [`spawn_item_pickup`] — the full `NewText` (`PopupText.cs:194-393`) with
//! the stack-merge loop, the coin text (`ValueToName`, `:543-649`) and
//! `PrepareEffects` (`:395-412`). Plus (p00726) the `SonarAlert` context: the
//! NPC overload `NewText(SonarAlert, npcNetID, ...)` (`:149-192`) and the item
//! overload at `noStack: true` (`:194-393`), both through
//! [`spawn_sonar_item`] / [`spawn_sonar_enemy`] and tracked by
//! `AssignAsSonarText` / `ClearSonarText`. Plus (A08-0014) the `ItemCraft`
//! context: `CraftingEffects.OnCraftItemGranted` (`CraftingEffects.cs:29`)
//! spawns it through the same item `NewText`, its `GetEffectDetails` style
//! and the frame-8 `EmitFancyFlashDust` dust. `Advanced` stays an enum
//! variant only.
//!
//! Scope: the reforge/pickup/sonar contexts carry `effectStyle == None`
//! (`PrepareEffects`, `PopupText.cs:395-412` — the fancy styles are
//! `ItemCraft`-only), so the `EmitFancyFlashDust` arm (`:681-684`) only
//! fires for `ItemCraft` popups with a non-None style (it calls
//! `world_dust::fancy_flash_dust` on the `UpdateFloatingText` stream,
//! `Main.cs:18071-18073`). The draw-side per-char offsets/colours
//! (`:828-930`) and side textures (`:967-980`) are not ported — ItemCraft
//! popups render through the same plain draw path.
//! The spawn path draws NO `Main.rand` (`PopupText.cs:194-412`; the i45
//! presentation tail owns the reforge's draws — this module adds none).
//!
//! The pool is the C#'s fixed 20 (`maxItemText`, `PopupText.cs:12`); the
//! update is `Update` (`:651-749`) driven by `UpdateItemText` (`:760-772`)
//! beside `CombatText.UpdateCombatText` (`Main.cs:18077-18078`), and the
//! draw is `DrawItemTextPopups`' non-effect path (`:783-996`) right after
//! the combat-text pass (`Main.cs:62397-62402`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::ui::text;

/// `PopupText.maxItemText = 20` (`PopupText.cs:12`).
pub const MAX_POPUPS: usize = 20;
/// `PopupText.activeTime = 60` (`PopupText.cs:42`, field initializer).
pub const ACTIVE_TIME: i32 = 60;
/// `popupText2.lifeTime = 60` (`PopupText.cs:326`).
pub const LIFE_TICKS: i32 = 60;
/// `popupText2.velocity.Y = -7f` (`PopupText.cs:325`).
pub const SPAWN_VY: f32 = -7.0;
/// `AddToCoinValue`'s upper clamp (`PopupText.cs:505`).
pub const MAX_COIN_VALUE: i64 = 9_999_999_999;

/// `PopupTextContext` (`PopupTextContext.cs:3-12`): all seven contexts in the
/// C# declaration order. Spawned in the port: `ItemReforge` /
/// `ItemReforgeBest` ([`spawn_reforge`]), `RegularItemPickup` /
/// `ItemPickupToVoidContainer` / `ItemCraft` ([`spawn_item_pickup`]) and
/// `SonarAlert` ([`spawn_sonar_item`] / [`spawn_sonar_enemy`]). `Advanced`
/// exists so the enum mirrors the C#; its spawn path
/// (`NewText(AdvancedPopupRequest)`) is unported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    #[default]
    RegularItemPickup, // `:5`
    ItemPickupToVoidContainer, // `:6`
    SonarAlert,        // `:7`
    ItemReforge,       // `:8`
    ItemCraft,         // `:9`
    Advanced,          // `:10`
    ItemReforgeBest,   // `:11` (C# `ItemReforge_Best`)
}

/// `PopupEffectStyle` (`GameContent/PopupEffectStyle.cs:3-12`) — the C#
/// declaration order (`None` = no effect; `AnyEffect` is `!= None`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupEffectStyle {
    #[default]
    None,
    Metal,
    Potion,
    MagicWeapon,
    RangedWeapon,
    MeleeWeapon,
    SummonWeapon,
}

/// `CraftingEffectDetails` (`GameContent/CraftingEffectDetails.cs:3-10`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftingEffectDetails {
    pub style: PopupEffectStyle,
    pub intensity: i32,
    pub rarity: i32,
}

/// `CraftingEffects.GetEffectDetails(Item)` (`CraftingEffects.cs:64-109`):
/// the craft popup's effect style/intensity, with `Rarity = newItem.rare`
/// (`:65-69`). Pure — reads the item defaults row (`ItemDef`) and the static
/// sets (`IsFood`, `SortingPriorityPotionsBuffs`, `Main.projHook`); no RNG.
pub fn crafting_effect_details(type_id: i32, rare: i32) -> CraftingEffectDetails {
    use crate::sortdata::{IS_FOOD, PROJ_HOOK, SORTING_PRIORITY_POTIONS_BUFFS};
    let mut result = CraftingEffectDetails {
        style: PopupEffectStyle::None,
        intensity: 0,
        rarity: rare,
    };
    let kind = type_id as u16;
    let Some(def) = crate::registry::get(kind) else {
        return result;
    };
    // `:71-75` — the potion gate (`healLife`/`healMana`/`buffType`/food/
    // potions-buffs priority) AND `consumable`.
    if (def.heal_life > 0
        || def.heal_mana > 0
        || def.buff_type > 0
        || IS_FOOD.get(kind)
        || SORTING_PRIORITY_POTIONS_BUFFS.get(kind) != -1)
        && def.consumable
    {
        result.style = PopupEffectStyle::Potion;
        result.intensity = rare;
    }
    // `:76-84` — `!CanHavePrefixes && !accessory && bodySlot/headSlot/legSlot
    // == -1 && (shoot == 0 || !projHook[shoot])`.
    let flat = !crate::prefix::can_have_prefixes(kind)
        && !def.accessory
        && def.body_slot == -1
        && def.head_slot == -1
        && def.leg_slot == -1
        && def.projectile.map_or(true, |p| !PROJ_HOOK.get(p));
    // `:79-91` — a flat item only counts as Metal when it is a mount
    // (`mountType != -1`); anything else gets num = 1 and the Metal style.
    let num = !flat || def.mount_type != -1;
    if num {
        result.style = PopupEffectStyle::Metal; // `:89-90`
        result.intensity = rare;
    }
    if num && def.magic {
        result.style = PopupEffectStyle::MagicWeapon; // `:93-97`
        result.intensity = rare;
    }
    if num && def.melee {
        result.style = PopupEffectStyle::MeleeWeapon; // `:98-102`
        result.intensity = rare;
    }
    if num && def.ranged {
        result.style = PopupEffectStyle::RangedWeapon; // `:103-107`
        result.intensity = rare;
    }
    result
}

/// `PopupText` (`PopupText.cs:16-72`), reduced to the fields the ported
/// spawn contexts read (the `SonarAlert`/`Advanced` npc state and the
/// draw-side `charOffsets`/`charColors` arrays are unported). Field defaults
/// mirror the C# initializers (`alphaDir = 1` `:22`, `scale = 1f` `:30`).
#[derive(Clone, Debug, PartialEq)]
pub struct PopupText {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub alpha: f32,
    pub alpha_dir: i32,
    /// `name` = `Item.AffixName()` (`PopupText.cs:323`), or the coin text.
    pub name: String,
    /// `displayText` = name + " (stack)" when stack > 1
    /// (`PrepareDisplayText`, `:414-425`).
    pub display_text: String,
    pub stack: i32,
    pub scale: f32,
    pub rotation: f32,
    pub color: [u8; 4],
    pub active: bool,
    pub life_time: i32,
    pub frames_since_spawn: i32,
    /// `NoStack` (`:46`). Both C# `NewText` overloads pass the caller's
    /// `noStack` only to the merge-loop skip (`:212`); the fresh slot is
    /// reset with `ResetText`, which writes `NoStack = false` (`:101`), and
    /// `NewText` never copies the parameter into the field, so the reforge
    /// spawn (`Main.cs:43004`'s `noStack: true`) leaves it `false` too.
    pub no_stack: bool,
    /// `coinText` (`:48`) — `newItem.type` in 71..=74 (`:333`).
    pub coin_text: bool,
    /// `coinValue` (`:50`) — the copper total, `AddToCoinValue` capped at
    /// 9_999_999_999 (`:502-506`).
    pub coin_value: i64,
    /// `expert` (`:54`) — `Item.expert` (`Item.cs:131`), copied by
    /// `PrepareEffects` (`PopupText.cs:401`). The port's `ItemDef.expert`
    /// carries the flag (`itemdata.rs:184`; true for expert accessories such
    /// as Worm Scarf); pickups thread it through `ItemPopup.expert` and the
    /// reforge caller in `app/mod.rs` passes `registry::expert(kind)`.
    pub expert: bool,
    /// `master` (`:56`) — `newItem.rare == -13` (`PrepareEffects`, `:397-400`).
    pub master: bool,
    /// `sonar` (`PopupText.cs:58`) — the `AssignAsSonarText` tag: only the
    /// tracked sonar popup is cleared by `ClearSonarText` (`:90-97`).
    pub sonar: bool,
    /// `npcNetID` (`PopupText.cs:62`) — the NPC net id for the enemy-overload
    /// popups (0 for item popups). `notActuallyAnItem` (`:76-86`) is
    /// `npcNetID != 0` for the ported spawns (`freeAdvanced` unported).
    pub npc_net_id: i32,
    pub context: Context,
    /// `effectStyle` (`PopupText.cs:70`) — written by `PrepareEffects` only
    /// for `Context::ItemCraft` (`:407-411`); `AnyEffect` is `!= None` (`:74`).
    pub effect_style: PopupEffectStyle,
    /// `effectIntensity` (`PopupText.cs:72`) — `GetEffectDetails`'s
    /// `Intensity` (= the item's `rare`, `CraftingEffects.cs:74/90/96/...`).
    pub effect_intensity: i32,
}

impl PopupText {
    /// `AnyEffect => effectStyle != PopupEffectStyle.None` (`PopupText.cs:74`).
    pub fn any_effect(&self) -> bool {
        self.effect_style != PopupEffectStyle::None
    }
}

impl Default for PopupText {
    fn default() -> Self {
        Self {
            position: [0.0; 2],
            velocity: [0.0; 2],
            alpha: 0.0,
            alpha_dir: 1, // `PopupText.cs:22`
            name: String::new(),
            display_text: String::new(),
            stack: 0,
            scale: 1.0, // `PopupText.cs:30`
            rotation: 0.0,
            color: [0; 4],
            active: false,
            life_time: 0,
            frames_since_spawn: 0,
            no_stack: false,
            coin_text: false,
            coin_value: 0,
            expert: false,
            master: false,
            sonar: false,
            npc_net_id: 0,
            context: Context::RegularItemPickup, // C# enum zero (`:60`)
            effect_style: PopupEffectStyle::None,
            effect_intensity: 0,
        }
    }
}

/// The 20-slot pool + `PopupText.numActive` (`PopupText.cs:44`) — the count
/// is refreshed AFTER the update loop (`UpdateItemText`, `:760-772`), so an
/// `Update` reads the previous tick's count (`:689`).
#[derive(Clone, Debug)]
pub struct Pool {
    pub texts: Vec<PopupText>,
    pub num_active: usize,
    /// `PopupText.sonarText` (`PopupText.cs:52`) — the tracked sonar popup
    /// slot, -1 when none (`AssignAsSonarText` / `ClearSonarText` / the
    /// `Update` deactivation arm).
    pub sonar_text: i32,
}

impl Default for Pool {
    fn default() -> Self {
        Self {
            texts: Vec::new(),
            num_active: 0,
            sonar_text: -1, // `PopupText.cs:52`
        }
    }
}

/// `PopupText.PrepareDisplayText` (`PopupText.cs:414-420`): the name plus
/// the " (stack)" suffix when the stack exceeds 1.
pub fn display_text(name: &str, stack: i32) -> String {
    if stack > 1 {
        format!("{name} ({stack})")
    } else {
        name.to_string()
    }
}

/// `Item.GetPopupRarityColor(int)` (`Item.cs:652-707`) — the popup tint
/// `PrepareEffects` assigns through `CraftingEffects.GetEffectDetails`'
/// `Rarity = newItem.rare` (`CraftingEffects.cs:65-69`, `PopupText.cs:405`).
/// Distinct from the tooltip's `MouseText` table (`tooltip::item_name_color`).
pub fn popup_rarity_color(rare: i32) -> [u8; 4] {
    let rgb = match rare {
        1 => [150, 150, 255],           // `Item.cs:654-657`
        2 => [150, 255, 150],           // `:658-661`
        3 => [255, 200, 150],           // `:662-665`
        4 => [255, 150, 150],           // `:666-669`
        5 => [255, 150, 255],           // `:670-673`
        -11 => [255, 175, 0],           // `:674-677`
        -1 => [130, 130, 130],          // `:678-681`
        6 => [210, 160, 255],           // `:682-685`
        7 => [150, 255, 10],            // `:686-689`
        8 => [255, 255, 10],            // `:690-693`
        9 => [5, 200, 255],             // `:694-697`
        10 => [255, 40, 100],           // `:698-701`
        r if r >= 11 => [180, 40, 255], // `:702-705`
        _ => [255, 255, 255],           // `Color.White` (`:706`)
    };
    [rgb[0], rgb[1], rgb[2], 255]
}

/// `PopupText.ResetText` (`PopupText.cs:99-116`): the shared per-slot
/// resets. `active`/`position`/`name`/`stack`/`velocity`/`lifeTime`/`context`
/// are left to the caller (`NewText` writes them next). The C# field the
/// port does not model (`freeAdvanced`) stays at its default.
fn reset_text(t: &mut PopupText) {
    t.no_stack = false; // `:101`
    t.coin_text = false; // `:102`
    t.coin_value = 0; // `:103`
    t.expert = false; // `:106`
    t.master = false; // `:107`
    t.sonar = false; // `:104`
    t.npc_net_id = 0; // `:105`
    t.scale = 0.0; // `:109`
    t.rotation = 0.0; // `:110`
    t.alpha = 1.0; // `:111`
    t.alpha_dir = -1; // `:112`
    t.frames_since_spawn = 0; // `:113`
    t.effect_style = PopupEffectStyle::None; // `:114`
    t.effect_intensity = 0; // `:115`
}

/// `PopupText.AddToCoinValue` (`PopupText.cs:502-506`):
/// `Math.Min(9999999999L, Math.Max(0L, coinValue + addedValue))`.
fn add_to_coin_value(t: &mut PopupText, added: i64) {
    t.coin_value = t.coin_value.saturating_add(added).clamp(0, MAX_COIN_VALUE);
}

/// The coin-tier ladder `NewText` applies both on a fresh coin popup and on
/// a merged one (`PopupText.cs:255-286` / `:356-387`): the minimum lifetime
/// and the tint for the copper total.
fn coin_tier(coin_value: i64) -> Option<(i32, [u8; 4])> {
    if coin_value >= 1_000_000 {
        Some((300, [220, 220, 198, 255])) // `:255-262` / `:356-363`
    } else if coin_value >= 10_000 {
        Some((240, [224, 201, 92, 255])) // `:263-270` / `:364-371`
    } else if coin_value >= 100 {
        Some((180, [181, 192, 193, 255])) // `:271-278` / `:372-379`
    } else if coin_value >= 1 {
        Some((120, [246, 138, 96, 255])) // `:279-286` / `:380-387`
    } else {
        None
    }
}

/// `PopupText.ValueToName(long)` (`PopupText.cs:543-596`): the copper total →
/// `"N <Currency.Platinum> N <Currency.Gold> ... "` with the trailing space
/// stripped; an empty (or non-positive) purse returns `""` (the
/// `while (num5 > 0)` loop never runs). The pure twin of the instance
/// `ValueToName()` (`:598-649`) that writes `name`.
pub fn value_to_name(mut num5: i64) -> String {
    let (mut num, mut num2, mut num3, mut num4) = (0i64, 0i64, 0i64, 0i64);
    while num5 > 0 {
        if num5 >= 1_000_000 {
            num5 -= 1_000_000;
            num += 1;
        } else if num5 >= 10_000 {
            num5 -= 10_000;
            num2 += 1;
        } else if num5 >= 100 {
            num5 -= 100;
            num3 += 1;
        } else if num5 >= 1 {
            num5 -= 1;
            num4 += 1;
        }
    }
    let mut text = String::new();
    if num > 0 {
        text += &format!("{} {} ", num, crate::lang::text("Currency.Platinum"));
    }
    if num2 > 0 {
        text += &format!("{} {} ", num2, crate::lang::text("Currency.Gold"));
    }
    if num3 > 0 {
        text += &format!("{} {} ", num3, crate::lang::text("Currency.Silver"));
    }
    if num4 > 0 {
        text += &format!("{} {} ", num4, crate::lang::text("Currency.Copper"));
    }
    if text.len() > 1 {
        text.truncate(text.len() - 1);
    }
    text
}

/// `PopupText.FindNextItemTextSlot` (`PopupText.cs:508-532`): the first
/// inactive slot, else the topmost active one (the smallest `position.Y`
/// under the `bottomWorld` ceiling).
fn find_next_slot(pool: &Pool, bottom_world: f32) -> Option<usize> {
    for i in 0..MAX_POPUPS {
        if !pool.texts.get(i).is_some_and(|t| t.active) {
            return Some(i);
        }
    }
    // `:512-523` — every slot active: replace the highest-on-screen one.
    let mut num = None;
    let mut num2 = bottom_world;
    for j in 0..MAX_POPUPS {
        if let Some(t) = pool.texts.get(j) {
            if num2 > t.position[1] {
                num = Some(j);
                num2 = t.position[1];
            }
        }
    }
    num
}

/// The reforge spawn — `PopupText.NewText(PopupTextContext, Item, Vector2,
/// int, noStack: true)` (`PopupText.cs:194-393`) as `Main.cs:43004` calls
/// it. The merge loop (`:209-308`) always `continue`s on `noStack` (`:212`),
/// so the spawn lands straight in `FindNextItemTextSlot` (`:309`). The
/// `Main.showItemText` gate (`:196-199`) rides the caller
/// (`settings.pickup_text`); `netMode == 2` (`:204-207`) never holds in the
/// single-player port. `text_size` is the caller's
/// `FontAssets.MouseText.MeasureString(displayText)` (`:317`);
/// `color` is `popup_rarity_color(item.rare)` (`PrepareEffects`, `:405`).
/// No RNG parameter: the path draws no `Main.rand` (the i45 tail owns the
/// reforge's draws).
#[allow(clippy::too_many_arguments)]
pub fn spawn_reforge(
    pool: &mut Pool,
    best: bool,
    name: &str,
    stack: i32,
    position: [f32; 2],
    color: [u8; 4],
    master: bool,
    expert: bool,
    text_size: [f32; 2],
    bottom_world: f32,
) -> Option<usize> {
    let i = find_next_slot(pool, bottom_world)?;
    if pool.texts.len() <= i {
        pool.texts.resize_with(i + 1, PopupText::default);
    }
    let t = &mut pool.texts[i];
    reset_text(t); // `ResetText` (`PopupText.cs:99-116`), leaves `NoStack = false` (`:101`)
    t.expert = expert; // `PrepareEffects` (`:401`)
    t.master = master; // `:397-400`
    t.active = true; // `:320`
                     // `:321-322` — centred on the spawn point by the measured display text.
    t.position = [
        position[0] - text_size[0] * 0.5,
        position[1] - text_size[1] * 0.5,
    ];
    t.name = name.to_string(); // `:323` — `Item.AffixName()`
    t.stack = stack; // `:324`
    t.velocity[1] = SPAWN_VY; // `:325` (velocity.X rides from the recycled slot, as in C#)
    t.life_time = LIFE_TICKS; // `:326` (longText is false)
    t.context = if best {
        Context::ItemReforgeBest
    } else {
        Context::ItemReforge
    }; // `:327`
    t.color = color; // `PrepareEffects` (`:405`), coinText false
    t.display_text = display_text(name, stack); // `PrepareDisplayText` (`:390`)
    Some(i)
}

/// The `Item` fields `PopupText.NewText(PopupTextContext, Item, ...)`
/// (`PopupText.cs:194-393`) reads: `Name` (`:216`), `AffixName()`
/// (`:212`/`:312`/`:323`), `type` (`:208`/`:333` and the coin arms), `rare`
/// (`PrepareEffects`, `:405`) and `expert` (`:401`). The caller passes the
/// item's already-resolved names (the port's item table has no
/// `_nameOverride`).
#[derive(Clone, Copy, Debug)]
pub struct ItemPopup<'a> {
    pub name: &'a str,
    pub affix_name: &'a str,
    pub type_id: i32,
    pub rare: i32,
    pub expert: bool,
}

/// `PopupText.NewText(PopupTextContext, Item, Vector2, int stack,
/// noStack, longText)` (`PopupText.cs:194-393`) for the item-pickup
/// contexts (`RegularItemPickup` / `ItemPickupToVoidContainer`) and
/// `ItemCraft` (`CraftingEffects.OnCraftItemGranted`, `CraftingEffects.cs:29`
/// — A08-0014). Mirrors the
/// C# in order: the `showItemText`/name gates (`:196-203`), the stack-merge
/// loop (`:209-308`; the `no_stack` call flag or a popup's own `NoStack`
/// skip it), the fresh-slot `ResetText` + centring (`:309-392`), the coin
/// text through [`value_to_name`] (`:232-287` / `:334-388`),
/// `PrepareEffects` (`:395-412`) and `PrepareDisplayText` (`:414-425`).
/// `measure` is `FontAssets.MouseText.MeasureString` (`:222-223`, `:253`,
/// `:317`); `show_item_text` is `Main.showItemText` (`:196`); `netMode == 2`
/// (`:204-207`) is the dedicated server only (`dedServ`, `Main.cs:6734-6737`);
/// the Host & Play game process is a netMode 1 client (`Main.cs:53406-53415`),
/// so the port's Host spawns pickups like single-player (c0209). No `Main.rand` draws.
/// Returns the slot index, or `None` where the C# returns -1
/// (`:198`/`:202`/`:206`).
#[allow(clippy::too_many_arguments)]
pub fn spawn_item_pickup(
    pool: &mut Pool,
    context: Context,
    item: &ItemPopup<'_>,
    position: [f32; 2],
    stack: i32,
    no_stack: bool,
    long_text: bool,
    show_item_text: bool,
    bottom_world: f32,
    measure: &mut dyn FnMut(&str) -> [f32; 2],
) -> Option<usize> {
    if !show_item_text {
        return None; // `:196-199`
    }
    if item.name.is_empty() {
        return None; // `:200-203` (`newItem.Name == null`)
    }
    let flag = (71..=74).contains(&item.type_id); // `:208`
    for i in 0..MAX_POPUPS {
        let Some(t) = pool.texts.get(i) else {
            continue;
        };
        // `:212` — skip inactive slots, other names (unless both are coins)
        // and any `NoStack` popup or `noStack` call; `notActuallyAnItem`
        // (`:76-86`) is `npc_net_id != 0` for the SonarAlert NPC popups.
        let same_name = t.name == item.affix_name;
        if !t.active || t.npc_net_id != 0 || (!same_name && (!flag || !t.coin_text)) || t.no_stack || no_stack {
            continue;
        }
        // `:216-223` — the merged text; the C# measures `text2` and throws
        // the result away (kept for exact call parity).
        let mut text = format!("{} ({})", item.name, t.stack + stack);
        let mut text2 = item.name.to_string();
        if t.stack > 1 {
            text2 = format!("{text2} ({})", t.stack);
        }
        let _ = measure(&text2);
        let mut vector = measure(&text);
        let t = &mut pool.texts[i];
        if t.life_time < 0 {
            t.scale = 1.0; // `:224-227`
        }
        if t.life_time < 60 {
            t.life_time = 60; // `:228-231`
        }
        if flag && t.coin_text {
            // `:232-287` — the coin merge: add the stack's copper value,
            // rename to the value text and bump the tier.
            let mut num = 0i64;
            match item.type_id {
                71 => num += stack as i64,
                72 => num += 100 * stack as i64,
                73 => num += 10_000 * stack as i64,
                74 => num += 1_000_000 * stack as i64,
                _ => {}
            }
            add_to_coin_value(t, num);
            text = value_to_name(t.coin_value);
            vector = measure(&text);
            t.name = text;
            if let Some((min_life, color)) = coin_tier(t.coin_value) {
                if t.life_time < min_life {
                    t.life_time = min_life;
                }
                t.color = color;
            }
        }
        t.stack += stack; // `:288`
        t.scale = 0.0; // `:289`
        t.rotation = 0.0; // `:290`
        t.position = [
            position[0] - vector[0] * 0.5,
            position[1] - vector[1] * 0.5,
        ]; // `:291-292`
        t.velocity[1] = SPAWN_VY; // `:293`
        t.context = context; // `:294`
        t.effect_style = PopupEffectStyle::None; // `:296`
        if t.coin_text {
            t.stack = 1; // `:297-300`
        }
        prepare_effects(context, item, t); // `:301`
        if t.any_effect() {
            t.frames_since_spawn = 0; // `:302-305`
        }
        t.display_text = display_text(&t.name, t.stack); // `:306`
        return Some(i);
    }
    let num2 = find_next_slot(pool, bottom_world)?; // `:309-310`
    // `:312-317` — the fresh-slot text and its measure.
    let mut text3 = item.affix_name.to_string();
    if stack > 1 {
        text3 = format!("{text3} ({stack})");
    }
    let vector2 = measure(&text3);
    if pool.texts.len() <= num2 {
        pool.texts.resize_with(num2 + 1, PopupText::default);
    }
    let t = &mut pool.texts[num2];
    reset_text(t); // `:319`
    t.active = true; // `:320`
    t.position = [
        position[0] - vector2[0] * 0.5,
        position[1] - vector2[1] * 0.5,
    ]; // `:321-322`
    t.name = item.affix_name.to_string(); // `:323`
    t.stack = stack; // `:324`
    t.velocity[1] = SPAWN_VY; // `:325`
    t.life_time = 60; // `:326`
    t.context = context; // `:327`
    if long_text {
        t.life_time *= 5; // `:328-331`
    }
    t.coin_value = 0; // `:332`
    t.coin_text = flag; // `:333`
    if t.coin_text {
        // `:334-388` — the fresh coin popup: add the stack's copper value,
        // write the value into `name`, collapse the stack to 1, tier bump.
        let mut num3 = 0i64;
        match item.type_id {
            71 => num3 += t.stack as i64,
            72 => num3 += 100 * t.stack as i64,
            73 => num3 += 10_000 * t.stack as i64,
            74 => num3 += 1_000_000 * t.stack as i64,
            _ => {}
        }
        add_to_coin_value(t, num3);
        t.name = value_to_name(t.coin_value); // `:354` (`ValueToName()`)
        t.stack = 1; // `:355`
        if let Some((min_life, color)) = coin_tier(t.coin_value) {
            if t.life_time < min_life {
                t.life_time = min_life;
            }
            t.color = color;
        }
    }
    prepare_effects(context, item, t); // `:389`
    t.display_text = display_text(&t.name, t.stack); // `:390`
    Some(num2)
}

/// `PopupText.AssignAsSonarText` (`PopupText.cs:534-541`): tracks the sonar
/// popup slot (`-1` clears the tracker) and tags the slot `sonar = true`.
pub fn assign_sonar_text(pool: &mut Pool, index: Option<usize>) {
    match index {
        Some(i) => {
            pool.sonar_text = i as i32;
            if let Some(t) = pool.texts.get_mut(i) {
                t.sonar = true;
            }
        }
        None => pool.sonar_text = -1,
    }
}

/// `PopupText.ClearSonarText` (`PopupText.cs:90-97`): deactivates the tracked
/// sonar popup when it is still the sonar-tagged slot.
pub fn clear_sonar_text(pool: &mut Pool) {
    let idx = pool.sonar_text;
    if idx >= 0 && pool.texts.get(idx as usize).is_some_and(|t| t.sonar) {
        pool.texts[idx as usize].active = false;
        pool.sonar_text = -1;
    }
}

/// The sonar item popup (`Projectile.cs:20773-20777`):
/// `PopupText.AssignAsSonarText(PopupText.NewText(PopupTextContext.SonarAlert,
/// item, Center, 1, noStack: true))`. Same item `NewText` body as
/// [`spawn_item_pickup`] (the `noStack` call skips the merge loop, `:212`),
/// then the `AssignAsSonarText` tracker write.
pub fn spawn_sonar_item(
    pool: &mut Pool,
    item: &ItemPopup<'_>,
    position: [f32; 2],
    show_item_text: bool,
    bottom_world: f32,
    measure: &mut dyn FnMut(&str) -> [f32; 2],
) -> Option<usize> {
    let idx = spawn_item_pickup(
        pool,
        Context::SonarAlert,
        item,
        position,
        1,
        true,
        false,
        show_item_text,
        bottom_world,
        measure,
    );
    assign_sonar_text(pool, idx);
    idx
}

/// The sonar enemy popup (`Projectile.cs:20789-20792`):
/// `PopupText.AssignAsSonarText(PopupText.NewText(PopupTextContext.SonarAlert,
/// fisher.rolledEnemySpawn, Center, stay5TimesLonger: false))` — the NPC
/// overload `PopupText.cs:149-192`: gate on `showItemText`/`npcNetID == 0`,
/// `FindNextItemTextSlot`, `ResetText`, centred on the measured `TypeName`,
/// velocity.Y -7, 60-tick life, `SonarAlert` colour
/// `Color.Lerp(White, Crimson, 0.5f)` (`:185-188`), `npcNetID` written.
#[allow(clippy::too_many_arguments)]
pub fn spawn_sonar_enemy(
    pool: &mut Pool,
    npc_net_id: i32,
    type_name: &str,
    position: [f32; 2],
    stay_5x: bool,
    show_item_text: bool,
    bottom_world: f32,
    measure: &mut dyn FnMut(&str) -> [f32; 2],
) -> Option<usize> {
    if !show_item_text || npc_net_id == 0 {
        // `NewText` returns -1; the C# still calls `AssignAsSonarText(-1)`
        // (`sonarText = -1`, no slot tagged).
        assign_sonar_text(pool, None);
        return None;
    }
    let Some(i) = find_next_slot(pool, bottom_world) else {
        assign_sonar_text(pool, None);
        return None;
    };
    if pool.texts.len() <= i {
        pool.texts.resize_with(i + 1, PopupText::default);
    }
    // `:169` — `MeasureString(nPC.TypeName)`.
    let size = measure(type_name);
    let t = &mut pool.texts[i];
    reset_text(t); // `:171`
    t.active = true; // `:172`
    t.position = [
        position[0] - size[0] * 0.5,
        position[1] - size[1] * 0.5,
    ]; // `:173`
    t.name = type_name.to_string(); // `:174`
    t.stack = 1; // `:175`
    t.velocity[1] = SPAWN_VY; // `:176`
    t.life_time = LIFE_TICKS; // `:177`
    t.context = Context::SonarAlert; // `:178`
    if stay_5x {
        t.life_time *= 5; // `:179-182`
    }
    t.npc_net_id = npc_net_id; // `:183`
                               // `:185-188` — SonarAlert: `Color.Lerp(Color.White, Color.Crimson, 0.5f)`.
    t.color = lerp_half_u8([255, 255, 255, 255], [220, 20, 60, 255]);
    t.display_text = display_text(&t.name, t.stack); // `:189`
    assign_sonar_text(pool, Some(i)); // `:539`
    Some(i)
}

/// `PopupText.PrepareEffects` (`PopupText.cs:395-412`): master/expert, the
/// rarity tint through `CraftingEffects.GetEffectDetails(newItem).Rarity` =
/// `newItem.rare` (`CraftingEffects.cs:65-69`), and the `ItemCraft`-only
/// effect style/intensity (`:407-411`).
fn prepare_effects(context: Context, item: &ItemPopup<'_>, t: &mut PopupText) {
    if item.rare == -13 {
        t.master = true; // `:397-400`
    }
    t.expert = item.expert; // `:401`
    let details = crafting_effect_details(item.type_id, item.rare); // `:402`
    if !t.coin_text {
        t.color = popup_rarity_color(details.rarity); // `:403-406`
    }
    if context == Context::ItemCraft {
        t.effect_intensity = details.intensity; // `:409`
        t.effect_style = details.style; // `:410`
    }
}

/// The per-frame colour clocks `Update`/`DrawItemTextPopups` read off
/// `Main` — all visual-only, no RNG.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// `Main.DiscoR/G/B` (`PopupText.cs:665`).
    pub disco: [u8; 3],
    /// `Main.masterColor` (`:669`; the 0..1 ±0.05 cycle,
    /// `Main.cs:18225-18235`).
    pub master_color: f32,
    /// `Main.mouseTextColor` (`:665`/`:669`).
    pub mouse_text_color: u8,
    /// `Main.GlobalTimeWrappedHourly` (`:821`).
    pub global_time_wrapped_hourly: f32,
    /// `Main.player[myPlayer].gravDir` (`:952-955`) — unported (always 1).
    pub grav_dir: f32,
}

/// The renderer-free hitbox twin of `GetTextHitbox` (the collision pass
/// runs in the update, before any GPU exists): the caller supplies the
/// measured `MeasureString(displayText)` size.
fn hitbox_from(t: &PopupText, size: [f32; 2]) -> [f32; 2] {
    [size[0] * t.scale, size[1] * t.scale * 0.8]
}

/// XNA `Rectangle.Intersects` — strict on all four edges.
fn rects_intersect(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

/// The `EmitFancyFlashDust(this)` request `Update` produces at
/// `framesSinceSpawn == 8` for an `AnyEffect` popup (`PopupText.cs:681-684`):
/// the caller hands it to `world_dust::fancy_flash_dust` (`A08-0014`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlashDust {
    /// The popup's pre-move `position` (after the tick's recolour).
    pub position: [f32; 2],
    /// `GetTextHitbox() * (1f / scale)` (`PopupText.cs:444-446`).
    pub text_hitbox: [f32; 2],
    /// `effectIntensity` (`:447-448`).
    pub effect_intensity: i32,
    /// `effectStyle == PopupEffectStyle.Potion` (`:455-459`).
    pub is_potion: bool,
    /// The popup's `color` after the expert/master recolour.
    pub color: [u8; 4],
}

/// `PopupText.Update(whoAmI)` (`PopupText.cs:651-749`). `target_scale` is
/// `PopupText.TargetScale` (`:88`, `Main.UIScale / RenderZoom.X`);
/// `sizes[i]` is the caller's `MeasureString(displayText)` per slot (the
/// update runs renderer-free). Returns the frame-8 `EmitFancyFlashDust`
/// request for an `AnyEffect` popup (`:681-684`) — `None` otherwise (the
/// reforge/pickup/sonar contexts all carry `effectStyle == None`).
pub fn update(
    pool: &mut Pool,
    who_am_i: usize,
    target_scale: f32,
    env: Env,
    sizes: &[[f32; 2]; MAX_POPUPS],
) -> Option<FlashDust> {
    if !pool.texts.get(who_am_i).is_some_and(|t| t.active) {
        return None; // `:646-649`
    }
    // `:650` — the frame counter.
    pool.texts[who_am_i].frames_since_spawn += 1;
    // `:652-662` — the ±0.01 alpha oscillation in [0.7, 1.0].
    {
        let t = &mut pool.texts[who_am_i];
        t.alpha += t.alpha_dir as f32 * 0.01;
        if t.alpha <= 0.7 {
            t.alpha = 0.7;
            t.alpha_dir = 1;
        }
        if t.alpha >= 1.0 {
            t.alpha = 1.0;
            t.alpha_dir = -1;
        }
        // `:663-670` — the expert disco / master pulse recolour.
        if t.expert {
            t.color = [
                env.disco[0],
                env.disco[1],
                env.disco[2],
                env.mouse_text_color,
            ];
        } else if t.master {
            t.color = [
                255,
                (env.master_color * 200.0) as u8,
                0,
                env.mouse_text_color,
            ];
        }
    }
    // `:681-684` — `if (AnyEffect && framesSinceSpawn == 8) EmitFancyFlashDust(this)`.
    // Captured here (after the recolour, before the move) with `GetTextHitbox()
    // * (1f / scale)` (`:444-446`, `:751-758`); the caller owns the dust pool
    // and the `UpdateFloatingText` RNG stream.
    let flash = {
        let t = &pool.texts[who_am_i];
        if t.any_effect() && t.frames_since_spawn == 8 {
            let size = sizes[who_am_i];
            let mut hb = [size[0] * t.scale, size[1] * t.scale * 0.8];
            let inv = 1.0 / t.scale;
            hb[0] *= inv;
            hb[1] *= inv;
            Some(FlashDust {
                position: t.position,
                text_hitbox: hb,
                effect_intensity: t.effect_intensity,
                is_potion: t.effect_style == PopupEffectStyle::Potion,
                color: t.color,
            })
        } else {
            None
        }
    };
    // `:672-673` — this popup's hitbox rect (truncating casts).
    let hb = hitbox_from(&pool.texts[who_am_i], sizes[who_am_i]);
    let pos = pool.texts[who_am_i].position;
    let rect = [
        (pos[0] - hb[0] / 2.0) as i32,
        (pos[1] - hb[1] / 2.0) as i32,
        hb[0] as i32,
        hb[1] as i32,
    ];
    // `:678-697` — the overlap push: an intersecting popup below this one
    // (or same-Y with a higher index) extends BOTH lifetimes.
    let mut flag = false;
    for i in 0..MAX_POPUPS {
        if i == who_am_i || !pool.texts.get(i).is_some_and(|t| t.active) {
            continue;
        }
        let hb2 = hitbox_from(&pool.texts[i], sizes[i]);
        let p2 = pool.texts[i].position;
        let rect2 = [
            (p2[0] - hb2[0] / 2.0) as i32,
            (p2[1] - hb2[1] / 2.0) as i32,
            hb2[0] as i32,
            hb2[1] as i32,
        ];
        if rects_intersect(rect, rect2) && (pos[1] < p2[1] || (pos[1] == p2[1] && who_am_i < i)) {
            flag = true;
            let mut num = pool.num_active as i32; // `:689` — last tick's count
            if num > 3 {
                num = 3; // `:690-693`
            }
            pool.texts[i].life_time = ACTIVE_TIME + 15 * num; // `:694`
            pool.texts[who_am_i].life_time = ACTIVE_TIME + 15 * num; // `:695`
        }
    }
    let t = &mut pool.texts[who_am_i];
    // `:698-713` — the velocity curve.
    let mut deactivated = false;
    if !flag {
        t.velocity[1] *= 0.86;
        if t.scale == target_scale {
            t.velocity[1] *= 0.4;
        }
    } else if t.velocity[1] > -6.0 {
        t.velocity[1] -= 0.2;
    } else {
        t.velocity[1] *= 0.86;
    }
    t.velocity[0] *= 0.93; // `:714`
    t.position[0] += t.velocity[0]; // `:715`
    t.position[1] += t.velocity[1];
    t.life_time -= 1; // `:716`
    if t.life_time <= 0 {
        // `:717-729` — the shrink-out (0.03/tick, gone below 0.1×target).
        t.scale -= 0.03 * target_scale;
        if t.scale < 0.1 * target_scale {
            t.active = false;
            deactivated = true; // `:730-735` — `if (sonarText == whoAmI) sonarText = -1`.
        }
        t.life_time = 0;
    } else {
        // `:730-740` — the 0.1/tick ramp up to the target.
        if t.scale < target_scale {
            t.scale += 0.1 * target_scale;
        }
        if t.scale > target_scale {
            t.scale = target_scale;
        }
    }
    if deactivated && pool.sonar_text == who_am_i as i32 {
        // `PopupText.cs:731-734`.
        pool.sonar_text = -1;
    }
    flash
}

/// The shared `UpdateItemText` walk: tick every active slot in index order,
/// counting each active slot *before* it is updated, then store that
/// pre-update count as `numActive` (`PopupText.cs:760-772`), forwarding each
/// frame-8 `EmitFancyFlashDust` request to `on_flash`.
fn update_all_collect(
    pool: &mut Pool,
    target_scale: f32,
    env: Env,
    sizes: &[[f32; 2]; MAX_POPUPS],
    mut on_flash: impl FnMut(FlashDust),
) {
    let mut num_active = 0usize;
    for i in 0..MAX_POPUPS {
        if pool.texts.get(i).is_some_and(|t| t.active) {
            num_active += 1;
            if let Some(f) = update(pool, i, target_scale, env, sizes) {
                on_flash(f);
            }
        }
    }
    pool.num_active = num_active;
}

/// `PopupText.UpdateItemText` (`PopupText.cs:760-772`): tick every active
/// slot in index order, counting each active slot *before* it is updated, then
/// store that pre-update count as `numActive`. A slot that deactivates inside
/// `update` (shrink-out, `:717-729`) is therefore still counted for this tick,
/// matching `int num = 0; ... num++; Update(i);` then `numActive = num`.
/// Drops the frame-8 fancy flash dust request (renderer-free tests).
pub fn update_all(pool: &mut Pool, target_scale: f32, env: Env, sizes: &[[f32; 2]; MAX_POPUPS]) {
    update_all_collect(pool, target_scale, env, sizes, |_| {});
}

/// `PopupText.UpdateItemText` with the `EmitFancyFlashDust` body
/// (`PopupText.cs:442-500`, `:681-684`): every `AnyEffect` popup reaching
/// `framesSinceSpawn == 8` calls `world_dust::fancy_flash_dust`, which draws
/// from `rng` — the `SwapRandom("UpdateFloatingText")` stream the C# swap
/// installs around `UpdateWorld_FloatingText` (`Main.cs:18071-18074`,
/// A08-0014). `update_all` is the no-dust twin.
#[allow(clippy::too_many_arguments)]
pub fn update_all_with_dust(
    pool: &mut Pool,
    target_scale: f32,
    env: Env,
    sizes: &[[f32; 2]; MAX_POPUPS],
    rng: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &tr_core::World,
) {
    update_all_collect(pool, target_scale, env, sizes, |f| {
        crate::world_dust::fancy_flash_dust(
            Vec2::new(f.position[0], f.position[1]),
            Vec2::new(f.text_hitbox[0], f.text_hitbox[1]),
            f.effect_intensity,
            f.is_potion,
            tr_core::particles::Color::new(f.color[0], f.color[1], f.color[2], f.color[3]),
            rng,
            dust,
            ctx,
            world,
        );
    });
}

/// The best-tier popup tint (`DrawItemTextPopups`, `PopupText.cs:820-824`):
/// `Main.hslToRgb(GlobalTimeWrappedHourly * 0.6f % 1f, 1f, 0.6f) * 0.6f` —
/// the cycling rainbow, XNA-truncated by 0.6.
pub fn best_popup_color(global_time_wrapped_hourly: f32) -> [u8; 4] {
    let hue = (global_time_wrapped_hourly * 0.6) % 1.0;
    let rgb = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.6, 255);
    crate::ui::color::mul(rgb, 0.6)
}

/// XNA `Color.Lerp` at 0.5 — per-channel `(byte)(a + (b - a) * 0.5)`
/// truncation (`PopupText.cs:960`'s `Color.Lerp(value3, value4, 0.5f)`).
fn lerp_half(a: [u8; 4], b: [u8; 4]) -> [f32; 4] {
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * 0.5) as u8 as f32 / 255.0;
    [c(a[0], b[0]), c(a[1], b[1]), c(a[2], b[2]), c(a[3], b[3])]
}

/// Byte form of the same `Color.Lerp(..., 0.5f)` truncation, for the `[u8; 4]` popup colour.
fn lerp_half_u8(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * 0.5) as u8;
    [c(a[0], b[0]), c(a[1], b[1]), c(a[2], b[2]), c(a[3], b[3])]
}

/// `PopupText.DrawItemTextPopups`' fill tint (`PopupText.cs:952`):
/// `popupText.color * num2 * popupText.alpha * num6` is left-associative,
/// and XNA `Color * float` truncates every channel at each step
/// (`ui/color.rs:136-145`), so the three multiplies must stay separate.
fn popup_fill_color(color: [u8; 4], num2: f32, alpha: f32, num6: f32) -> [f32; 4] {
    let c = crate::ui::color::mul(
        crate::ui::color::mul(
            crate::ui::color::mul(color, num2),
            alpha,
        ),
        num6,
    );
    crate::ui::color::tint(c)
}

/// The popup's `DrawString` anchor in final screen pixels
/// (`PopupText.cs:965-974`, drawn inside `GameViewMatrix.ZoomMatrix`,
/// `Main.cs:64045`). The C# maps a pre-zoom `position - screenPosition +
/// offset` point through `Z(u) = (u - translation) * zoom`
/// (`SpriteViewMatrix.cs:149-154`: `translation = Utils.Round(screen/2 -
/// (screen/2)/zoom)`, `Utils.cs:112-115`; `Math.Round` is banker's). The
/// port's `camera` is `screenPosition + translation + (screen/2)/zoom`
/// (`app/frame/draw.rs::draw_cam_for`), so `Z(u)` is `raw * zoom + screen/2`
/// with `raw = position - camera + offset`. `gravDir == -1` mirrors the
/// pre-zoom Y around `screenHeight` *before* `Z` (`PopupText.cs:965-969`):
/// `Z(screenHeight - rawCs)` with `rawCs = raw + translation +
/// (screen/2)/zoom`, i.e. `(screenHeight - raw - 2*translation -
/// (screen/2)/zoom) * zoom` (c1489: the old `screen.y - raw` measured from
/// the centred `camera` and landed a full `screen.y * zoom` off).
fn screen_origin(
    position: [f32; 2],
    camera: Vec2,
    offset: [f32; 2],
    zoom: f32,
    screen: Vec2,
    grav_dir: f32,
) -> [f32; 2] {
    let raw = [
        position[0] - camera.x + offset[0],
        position[1] - camera.y + offset[1],
    ];
    let x = raw[0] * zoom + screen.x * 0.5;
    let y = if grav_dir == -1.0 && zoom > 0.0 {
        let half_zoom_y = screen.y * 0.5 / zoom;
        let translation_y = (screen.y * 0.5 - half_zoom_y).round_ties_even();
        (screen.y - raw[1] - 2.0 * translation_y - half_zoom_y) * zoom
    } else {
        raw[1] * zoom + screen.y * 0.5
    };
    [x, y]
}

/// `PopupText.DrawItemTextPopups(scaleTarget)` (`PopupText.cs:783-996`),
/// non-effect path. The C# draws inside the world-zoom batch with
/// `TargetScale = UIScale / RenderZoom` (`:88`), so the effective glyph
/// size is `popup.scale * zoom` — a constant UI size at any world zoom;
/// the port multiplies the font scale and the shadow offsets by `zoom`
/// explicitly (the `combat_text::draw` screen-space convention). The
/// reforge contexts keep `rotation == 0` (`ResetText` `:110`; no effect
/// style ever spins them) and `charColors == null`, so the plain
/// `DrawString` arm (`:965`) is the only one ported.
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pool: &Pool,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    target_scale: f32,
    env: Env,
) {
    for t in pool.texts.iter().take(MAX_POPUPS) {
        if !t.active {
            continue; // `:783-786`
        }
        // `:796-797` — `MeasureString(displayText)`: the Y floors the line
        // with the glyph `Padding.Height` (`DynamicSpriteFont.cs:311`, A08-0390).
        let w = text::ui_font_width(lookups, &t.display_text, 1.0)
            .unwrap_or_else(|| r.text_width(&t.display_text, 1.0));
        let h = text::ui_font_text_height(lookups, &t.display_text, 1.0).unwrap_or(8.0);
        let half = [w * 0.5, h * 0.5];
        // `:790-800` — the scale ratio, the shadow byte and the alpha.
        let mut num = target_scale;
        let num2 = t.scale / num;
        let num3 = (255.0 - 255.0 * num2) as i32;
        let num5 = t.color[3] as f32 * num2 * t.alpha;
        // `:801-825` — the context override: Best cycles the rainbow,
        // halves the shadow spread and dims the fill to 0.8.
        let mut color = [0u8; 4]; // `Color.Black`
        let mut num6 = 1.0f32;
        if t.context == Context::ItemPickupToVoidContainer {
            // `:816-819` — `new Color(127, 20, 255) * 0.4f` (XNA byte
            // multiply: (50, 8, 102, 102)); `num6 = 0.8f`.
            color = [50, 8, 102, 102];
            num6 = 0.8;
        } else if t.context == Context::SonarAlert {
            // `:820-827` — `Color.Blue * 0.4f`, or `Color.Red * 0.4f` when the
            // popup carries an `npcNetID` (the enemy arm); `num6 = 1f`.
            color = if t.npc_net_id != 0 {
                [102, 0, 0, 102]
            } else {
                [0, 0, 102, 102]
            };
            num6 = 1.0;
        } else if t.context == Context::ItemReforgeBest {
            color = best_popup_color(env.global_time_wrapped_hourly); // `:829`
            num *= 0.5; // `:830`
            num6 = 0.8; // `:831`
        }
        let num21 = num3 as f32 / 255.0; // `:917`
                                         // `:918-981` — the four shadow passes then the fill.
        for n in 0..5 {
            let (mut num22, mut num23) = (0.0f32, 0.0f32);
            let fill;
            match n {
                0 => {
                    num22 -= num * 2.0; // `:925-927`
                    fill = false;
                }
                1 => {
                    num22 += num * 2.0; // `:928-930`
                    fill = false;
                }
                2 => {
                    num23 -= num * 2.0; // `:931-933`
                    fill = false;
                }
                3 => {
                    num23 += num * 2.0; // `:934-936`
                    fill = false;
                }
                _ => fill = true,
            }
            // `:952` — the fill colour: `color * num2 * alpha * num6`.
            let fill_color = popup_fill_color(t.color, num2, t.alpha, num6);
            // `:957-958` — the black shadow is `new Color(0, 0, 0, (int)num5)`:
            // the alpha is truncated to a byte before the /255 normalization.
            let shadow = [0.0, 0.0, 0.0, (num5 as u8) as f32 / 255.0];
            let colored = color != [0, 0, 0, 0];
            if colored && !fill {
                // `:946-950` — the coloured shadow spreads wider as the
                // popup shrinks (num3 grows).
                num22 *= 1.3 + 1.3 * num21;
                num23 *= 1.3 + 1.3 * num21;
            }
            // `:951-955` / `:965-969` — the screen anchor, with the gravDir
            // pre-zoom mirror applied inside `screen_origin`.
            let [x, y] = screen_origin(
                t.position,
                camera,
                [num22, num23],
                zoom,
                screen,
                env.grav_dir,
            );
            // The C# origin is the text's half-size (`:960`/`:965`), the
            // scale `popup.scale` inside the zoom batch.
            let gx = x + half[0] * zoom - half[0] * t.scale * zoom;
            let gy = y + half[1] * zoom - half[1] * t.scale * zoom;
            let scale = t.scale * zoom;
            if colored && !fill {
                // `:956-962` — the two-pass coloured shadow: the black
                // base lerped halfway to the tint, then the tint itself
                // with the 60..127 alpha ramp.
                let a = 60.0 + (127.0 - 60.0) * (num5 / 255.0).clamp(0.0, 1.0);
                let value4 = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    a as u8 as f32 / 255.0,
                ];
                let shadow_rgba = [0, 0, 0, num5 as u8];
                let mid = lerp_half(shadow_rgba, [color[0], color[1], color[2], a as u8]);
                push_line(r, lookups, gx, gy, scale, mid, &t.display_text);
                push_line(r, lookups, gx, gy, scale, value4, &t.display_text);
            } else {
                // `:963-966` — the plain pass (black shadow or the fill).
                let c = if fill { fill_color } else { shadow };
                push_line(r, lookups, gx, gy, scale, c, &t.display_text);
            }
        }
    }
}

/// One `DrawString(FontAssets.MouseText, …)` through the port's ui font
/// (the bitmap fallback mirrors `text::hud_text`).
fn push_line(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    s: &str,
) {
    text::hud_text(r, lookups, x, y, scale, color, s);
}

// --- witnesses (W4-g57) — WRITTEN NOT RUN (code-only swarm, no compiler) ---
#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            disco: [255, 0, 0],
            master_color: 1.0,
            mouse_text_color: 225,
            global_time_wrapped_hourly: 0.0,
            grav_dir: 1.0,
        }
    }

    fn sizes() -> [[f32; 2]; MAX_POPUPS] {
        [[40.0, 20.0]; MAX_POPUPS]
    }

    /// `PopupText.cs:317-327`: centred on the spawn point, velocity −7,
    /// 60-tick life, scale 0, alpha 1/dir −1, the stack suffix.
    #[test]
    fn the_reforge_spawn_matches_the_csharp_reset() {
        let mut pool = Pool::default();
        let i = spawn_reforge(
            &mut pool,
            false,
            "Legendary Iron Broadsword",
            3,
            [100.0, 200.0],
            popup_rarity_color(0),
            false,
            false,
            [40.0, 20.0],
            800.0,
        )
        .expect("slot");
        let t = &pool.texts[i];
        assert_eq!(t.position, [100.0 - 20.0, 200.0 - 10.0]);
        assert_eq!(t.velocity, [0.0, -7.0]);
        assert_eq!(t.life_time, 60);
        assert_eq!(t.scale, 0.0);
        assert_eq!(t.alpha, 1.0);
        assert_eq!(t.alpha_dir, -1);
        assert!(!t.no_stack, "ResetText clears NoStack (`:101`)");
        assert_eq!(t.display_text, "Legendary Iron Broadsword (3)");
        assert_eq!(t.context, Context::ItemReforge);
        // stack 1 carries no suffix (`PrepareDisplayText`, `:417-420`).
        assert_eq!(
            display_text("Keen Iron Broadsword", 1),
            "Keen Iron Broadsword"
        );
    }

    /// `FindNextItemTextSlot` (`PopupText.cs:508-532`): first free slot,
    /// then the topmost active one when all 20 are live.
    #[test]
    fn a_full_pool_replaces_the_topmost_popup() {
        let mut pool = Pool::default();
        for k in 0..MAX_POPUPS {
            let i = spawn_reforge(
                &mut pool,
                false,
                "x",
                1,
                [0.0, 100.0 + k as f32 * 10.0],
                [255; 4],
                false,
                false,
                [10.0, 10.0],
                10_000.0,
            )
            .expect("slot");
            assert_eq!(i, k);
        }
        // All active; the smallest Y is slot 0 (the spawn centring shifts
        // every Y by the same −5, preserving the order).
        let i = spawn_reforge(
            &mut pool,
            true,
            "y",
            1,
            [0.0, 500.0],
            [255; 4],
            false,
            false,
            [10.0, 10.0],
            10_000.0,
        )
        .expect("replacement");
        assert_eq!(i, 0, "the topmost (smallest Y) slot is recycled");
        assert_eq!(pool.texts[0].context, Context::ItemReforgeBest);
    }

    /// `PopupText.cs:659-669`: ±0.01 per tick in [0.7, 1.0].
    #[test]
    fn the_alpha_oscillates_between_0_7_and_1_0() {
        let mut pool = Pool::default();
        spawn_reforge(
            &mut pool,
            false,
            "x",
            1,
            [0.0, 0.0],
            [255; 4],
            false,
            false,
            [10.0, 10.0],
            10_000.0,
        );
        let mut got = Vec::new();
        for _ in 0..60 {
            update_all(&mut pool, 1.0, env(), &sizes());
            got.push(pool.texts[0].alpha);
        }
        // 1.0 → 0.99 … 0.7000003 (tick 30, f32 accumulation stays a hair
        // above the floor), clamped 0.7 at tick 31, back up toward 1.
        assert!((got[0] - 0.99).abs() < 1e-5);
        assert!((got[29] - 0.70).abs() < 1e-4);
        assert_eq!(pool.texts[0].alpha_dir, 1, "reversed at the 0.7 floor");
        assert!(
            (got[59] - 0.99).abs() < 1e-4,
            "tick 60: 0.9899997 (f32 drift)"
        );
    }

    /// `PopupText.cs:706-722`, `:738-748`: ×0.86 while rising, the extra
    /// ×0.4 once the scale hits the target (tick 10 ramps 0.9 → 1.0, so
    /// tick 11 is the first ×0.4 tick), and the 0.1/tick scale ramp.
    #[test]
    fn the_velocity_decays_per_the_csharp_curve() {
        let mut pool = Pool::default();
        spawn_reforge(
            &mut pool,
            false,
            "x",
            1,
            [0.0, 0.0],
            [255; 4],
            false,
            false,
            [10.0, 10.0],
            10_000.0,
        );
        let mut ys = Vec::new();
        for _ in 0..12 {
            update_all(&mut pool, 1.0, env(), &sizes());
            ys.push(pool.texts[0].velocity[1]);
        }
        for (i, y) in ys.iter().enumerate().take(10) {
            let want = -7.0 * 0.86f32.powi(i as i32 + 1);
            assert!((y - want).abs() < 1e-4, "tick {i}: {y} vs {want}");
        }
        assert!(
            (pool.texts[0].scale - 1.0).abs() < 1e-5,
            "ramp done at tick 10"
        );
        let want11 = -7.0 * 0.86f32.powi(11) * 0.4;
        assert!((ys[10] - want11).abs() < 1e-4, "the settled ×0.4 drag");
    }

    /// `PopupText.cs:724-737`: 60 live ticks, then −0.03/tick until the
    /// scale drops below 0.1. Tick 60 (`lifeTime` 1 → 0) already performs
    /// shrink #1; f32 accumulation reaches 0.100000441 after 30 subtractions
    /// (still > 0.1) and 0.07000044 on the 31st, so the while-loop below
    /// counts 30 more updates (31 shrinks in total).
    #[test]
    fn the_popup_lives_60_ticks_then_shrinks_out() {
        let mut pool = Pool::default();
        spawn_reforge(
            &mut pool,
            false,
            "x",
            1,
            [0.0, 0.0],
            [255; 4],
            false,
            false,
            [10.0, 10.0],
            10_000.0,
        );
        for _ in 0..60 {
            update_all(&mut pool, 1.0, env(), &sizes());
        }
        assert!(pool.texts[0].active);
        assert_eq!(pool.texts[0].life_time, 0);
        let mut shrink = 0;
        while pool.texts[0].active {
            update_all(&mut pool, 1.0, env(), &sizes());
            shrink += 1;
            assert!(shrink < 40);
        }
        assert_eq!(shrink, 30, "tick 60 did shrink #1; 30 more updates reach the 31st shrink (0.100000441 after 30 is still > 0.1)");
    }

    /// `PopupText.cs:685-705`: overlapping popups extend both lifetimes to
    /// `activeTime + 15×min(numActive, 3)` and the upper one accelerates
    /// upward (−0.2/tick while Y > −6).
    #[test]
    fn overlapping_popups_extend_both_lifetimes() {
        let mut pool = Pool::default();
        // Two popups at the same spot: slot 0 is "above" by index order
        // (equal Y, whoAmI < i) when slot 0 updates. Pre-ramp the scales so
        // the hitboxes are non-zero (a fresh spawn's scale-0 hitbox cannot
        // intersect — the vanilla overlaps only once the texts have grown).
        spawn_reforge(
            &mut pool,
            false,
            "a",
            1,
            [100.0, 100.0],
            [255; 4],
            false,
            false,
            [40.0, 20.0],
            10_000.0,
        );
        spawn_reforge(
            &mut pool,
            false,
            "b",
            1,
            [100.0, 100.0],
            [255; 4],
            false,
            false,
            [40.0, 20.0],
            10_000.0,
        );
        pool.texts[0].scale = 1.0;
        pool.texts[1].scale = 1.0;
        pool.num_active = 2; // the previous tick's count (`:697`)
        update_all(&mut pool, 1.0, env(), &sizes());
        // Slot 0's update extends both to 60 + 15×2 = 90; each slot's own
        // update then decrements its life once.
        assert_eq!(pool.texts[0].life_time, 89, "60 + 15×min(2,3) − 1");
        assert_eq!(pool.texts[1].life_time, 89);
        // Slot 0 took the overlap arm (`:706-713`): vy −7 is NOT > −6, so
        // the else ×0.86 fires (the −0.2 push only starts once vy > −6).
        assert!((pool.texts[0].velocity[1] - (-7.0 * 0.86)).abs() < 1e-4);
    }

    /// `Item.cs:647-702` — the popup rarity table (NOT the tooltip table).
    #[test]
    fn the_popup_rarity_table_matches_the_csharp() {
        assert_eq!(popup_rarity_color(0), [255, 255, 255, 255]);
        assert_eq!(popup_rarity_color(1), [150, 150, 255, 255]);
        assert_eq!(popup_rarity_color(2), [150, 255, 150, 255]);
        assert_eq!(popup_rarity_color(3), [255, 200, 150, 255]);
        assert_eq!(popup_rarity_color(4), [255, 150, 150, 255]);
        assert_eq!(popup_rarity_color(5), [255, 150, 255, 255]);
        assert_eq!(popup_rarity_color(-11), [255, 175, 0, 255]);
        assert_eq!(popup_rarity_color(-1), [130, 130, 130, 255]);
        assert_eq!(popup_rarity_color(6), [210, 160, 255, 255]);
        assert_eq!(popup_rarity_color(7), [150, 255, 10, 255]);
        assert_eq!(popup_rarity_color(8), [255, 255, 10, 255]);
        assert_eq!(popup_rarity_color(9), [5, 200, 255, 255]);
        assert_eq!(popup_rarity_color(10), [255, 40, 100, 255]);
        assert_eq!(popup_rarity_color(11), [180, 40, 255, 255]);
        assert_eq!(popup_rarity_color(15), [180, 40, 255, 255]);
        // -13 (master) falls to White here; the master pulse recolours in
        // Update (`PopupText.cs:674-677`).
        assert_eq!(popup_rarity_color(-13), [255, 255, 255, 255]);
    }

    /// `PopupText.cs:828-832` + `Main.hslToRgb` (`Main.cs:47890-47917`):
    /// hue 0 at l=0.6 is (255, 51, 51); ×0.6 truncates to (153, 30, 30),
    /// alpha 255×0.6 = 153.
    #[test]
    fn the_best_tier_colour_cycles_the_rainbow() {
        assert_eq!(best_popup_color(0.0), [153, 30, 30, 153]);
        // The hue wraps: t and t + 1/0.6 land on the same colour.
        let a = best_popup_color(0.25);
        let b = best_popup_color(0.25 + 1.0 / 0.6);
        assert_eq!(a, b, "GlobalTimeWrappedHourly × 0.6 % 1 wraps");
        assert_ne!(a, best_popup_color(0.0), "the hue actually moves");
    }

    /// `PopupText.cs:670-677`: the expert disco / master pulse recolour.
    #[test]
    fn expert_and_master_popups_recolour_every_tick() {
        let mut pool = Pool::default();
        spawn_reforge(
            &mut pool,
            false,
            "x",
            1,
            [0.0, 0.0],
            [255; 4],
            true,
            false,
            [10.0, 10.0],
            10_000.0,
        );
        let mut e = env();
        e.disco = [10, 20, 30];
        e.master_color = 0.5;
        update_all(&mut pool, 1.0, e, &sizes());
        assert_eq!(
            pool.texts[0].color,
            [255, 100, 0, 225],
            "master: (byte)(0.5×200)"
        );
        pool.texts[0].master = false;
        pool.texts[0].expert = true;
        update_all(&mut pool, 1.0, e, &sizes());
        assert_eq!(pool.texts[0].color, [10, 20, 30, 225], "expert disco");
    }

    // --- c1486: the item-pickup NewText (`PopupText.cs:194-393`) ---

    fn item<'a>(name: &'a str, type_id: i32, rare: i32) -> ItemPopup<'a> {
        ItemPopup {
            name,
            affix_name: name,
            type_id,
            rare,
            expert: false,
        }
    }

    fn measure(s: &str) -> [f32; 2] {
        [s.len() as f32 * 8.0, 16.0]
    }

    /// `PopupText.cs:309-392` + `PrepareEffects` (`:395-412`): a fresh
    /// `RegularItemPickup` popup — the `ResetText` fields, centring on the
    /// measured text, life 60, the rarity colour, and the `showItemText`
    /// gate returning -1 (`None`).
    #[test]
    fn the_pickup_spawn_matches_the_csharp_new_text() {
        let mut pool = Pool::default();
        let it = item("Iron Broadsword", 1, 2);
        let i = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &it,
            [100.0, 200.0],
            3,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("slot");
        assert_eq!(i, 0);
        let t = &pool.texts[0];
        assert!(t.active);
        assert_eq!(t.name, "Iron Broadsword");
        assert_eq!(t.display_text, "Iron Broadsword (3)");
        assert_eq!(t.stack, 3);
        assert_eq!(t.life_time, 60);
        assert_eq!(t.scale, 0.0);
        assert_eq!(t.rotation, 0.0);
        assert_eq!(t.alpha, 1.0);
        assert_eq!(t.alpha_dir, -1);
        assert!(!t.no_stack, "ResetText clears NoStack (`:101`)");
        assert!(!t.coin_text);
        assert_eq!(t.context, Context::RegularItemPickup);
        // MeasureString("Iron Broadsword (3)") = 19 chars × 8 = 152 × 16.
        assert_eq!(t.position, [100.0 - 76.0, 200.0 - 8.0]);
        assert_eq!(t.velocity, [0.0, -7.0]);
        // PrepareEffects: rare 2 → the popup rarity colour (`Item.cs:653-656`).
        assert_eq!(t.color, popup_rarity_color(2));
        // `showItemText == false` returns -1 (`:196-199`).
        let mut pool2 = Pool::default();
        assert_eq!(
            spawn_item_pickup(
                &mut pool2,
                Context::RegularItemPickup,
                &it,
                [0.0, 0.0],
                1,
                false,
                false,
                false,
                10_000.0,
                &mut measure,
            ),
            None
        );
        assert!(pool2.texts.is_empty());
        // `newItem.Name == null` returns -1 (`:200-203`).
        let unnamed = item("", 1, 0);
        assert_eq!(
            spawn_item_pickup(
                &mut pool2,
                Context::RegularItemPickup,
                &unnamed,
                [0.0, 0.0],
                1,
                false,
                false,
                true,
                10_000.0,
                &mut measure,
            ),
            None
        );
    }

    /// `PopupText.cs:209-308`: the stack-merge loop — same `AffixName()` adds
    /// the stacks, re-centres on the merged `Name (total)` text, refreshes
    /// the context, keeps life at 60; `noStack` (`:212`) skips the merge and
    /// takes the next slot; `longText` ×5 is fresh-slot only (`:328-331`).
    #[test]
    fn pickup_merge_merges_stacks_and_centres_on_the_merged_text() {
        let mut pool = Pool::default();
        let it = item("Torch", 8, 0);
        let i = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &it,
            [50.0, 60.0],
            2,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i, 0);
        let i2 = spawn_item_pickup(
            &mut pool,
            Context::ItemPickupToVoidContainer,
            &it,
            [80.0, 90.0],
            3,
            false,
            true,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i2, 0, "the merge reuses slot 0 (`:212`)");
        let t = &pool.texts[0];
        assert_eq!(t.stack, 5);
        assert_eq!(t.display_text, "Torch (5)");
        assert_eq!(t.context, Context::ItemPickupToVoidContainer);
        // "Torch (5)" = 9 chars → 72 × 16; centred on (80, 90).
        assert_eq!(t.position, [80.0 - 36.0, 90.0 - 8.0]);
        assert_eq!(t.velocity[1], -7.0);
        assert_eq!(t.life_time, 60, "longText does not extend a merge");
        assert_eq!(t.scale, 0.0);
        // `noStack: true` skips the merge and takes the next free slot.
        let i3 = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &it,
            [0.0, 0.0],
            1,
            true,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i3, 1);
        assert_eq!(pool.texts[1].stack, 1);
        assert_eq!(pool.texts[1].display_text, "Torch");
        // `longText` multiplies the fresh slot's life by 5 (`:328-331`).
        let rope = item("Rope", 965, 0);
        let i4 = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &rope,
            [0.0, 0.0],
            1,
            false,
            true,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i4, 2);
        assert_eq!(pool.texts[2].life_time, 300);
        // C# never stores the call-time `noStack` on the spawned popup
        // (`ResetText` clears `NoStack`, `:101`; the argument only skips the
        // merge loop at `:212`), so a later same-named pickup merges into
        // the reforge popup.
        let mut reforge_pool = Pool::default();
        spawn_reforge(
            &mut reforge_pool,
            false,
            "Torch",
            1,
            [0.0, 0.0],
            [255; 4],
            false,
            false,
            [10.0, 10.0],
            10_000.0,
        );
        let i5 = spawn_item_pickup(
            &mut reforge_pool,
            Context::RegularItemPickup,
            &it,
            [0.0, 0.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i5, 0, "a same-named pickup merges into the reforge popup");
        assert_eq!(reforge_pool.texts[0].stack, 2);
    }

    /// `PopupText.cs:232-287` / `:334-388`: coin pickups build the value text
    /// via `ValueToName`, collapse the stack to 1, merge regardless of the
    /// denomination name (`flag && coinText`, `:212`) and bump the tier
    /// lifetime/tint.
    #[test]
    fn pickup_coin_text_merges_and_tiers() {
        let mut pool = Pool::default();
        let copper = item("Copper Coin", 71, 0);
        // 71 = 1 copper each (`:337-340`): 50 copper.
        let i = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &copper,
            [0.0, 0.0],
            50,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        let t = &pool.texts[i];
        assert!(t.coin_text);
        assert_eq!(t.coin_value, 50);
        assert_eq!(t.stack, 1, "coin stacks collapse to 1 (`:355`)");
        assert_eq!(t.name, value_to_name(50));
        assert_eq!(t.display_text, value_to_name(50));
        assert_eq!(t.life_time, 120);
        assert_eq!(t.color, [246, 138, 96, 255]);
        // Merge +100 copper -> 150 copper = 1 silver 50 copper (`:232-287`).
        let i2 = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &copper,
            [0.0, 0.0],
            100,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i2, i);
        let t = &pool.texts[i];
        assert_eq!(t.coin_value, 150);
        assert_eq!(t.stack, 1);
        assert_eq!(t.name, value_to_name(150));
        assert_eq!(t.life_time, 180);
        assert_eq!(t.color, [181, 192, 193, 255]);
        // 72 = 100 copper each (`:341-344`): 99 silver coins merge into the
        // same coin popup: 150 + 9900 = 10_050 copper = 1 gold 50 copper.
        let silver = item("Silver Coin", 72, 0);
        let i3 = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &silver,
            [0.0, 0.0],
            99,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i3, i, "coins merge regardless of the denomination name");
        assert_eq!(pool.texts[i].coin_value, 10_050);
        assert_eq!(pool.texts[i].name, value_to_name(10_050));
        assert_eq!(pool.texts[i].life_time, 240);
        assert_eq!(pool.texts[i].color, [224, 201, 92, 255]);
        // 74 = 1_000_000 copper each (`:349-352`) -> platinum tier.
        let platinum = item("Platinum Coin", 74, 0);
        let i4 = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &platinum,
            [0.0, 0.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        assert_eq!(i4, i);
        assert_eq!(pool.texts[i].coin_value, 1_010_050);
        assert_eq!(pool.texts[i].name, value_to_name(1_010_050));
        assert_eq!(pool.texts[i].life_time, 300);
        assert_eq!(pool.texts[i].color, [220, 220, 198, 255]);
    }

    /// `PopupText.cs:543-596`: `ValueToName` — the greedy denomination
    /// ladder, only the nonzero tiers, the trailing space stripped, empty
    /// purse → `""`.
    #[test]
    fn value_to_name_matches_the_csharp_currency_ladder() {
        assert_eq!(value_to_name(0), "");
        assert_eq!(value_to_name(-5), "");
        assert_eq!(
            value_to_name(10),
            format!("10 {}", crate::lang::text("Currency.Copper"))
        );
        assert_eq!(
            value_to_name(100),
            format!("1 {}", crate::lang::text("Currency.Silver"))
        );
        assert_eq!(
            value_to_name(10_050),
            format!(
                "1 {} 50 {}",
                crate::lang::text("Currency.Gold"),
                crate::lang::text("Currency.Copper")
            )
        );
        assert_eq!(
            value_to_name(1_010_050),
            format!(
                "1 {} 1 {} 50 {}",
                crate::lang::text("Currency.Platinum"),
                crate::lang::text("Currency.Gold"),
                crate::lang::text("Currency.Copper")
            )
        );
        assert!(value_to_name(9_999_999_999).starts_with("9999 "));
    }

    /// `PopupText.cs:395-412`: `PrepareEffects` — `rare == -13` sets master,
    /// `Item.expert` rides, and the non-coin tint is `GetPopupRarityColor`
    /// (`-13` falls through to White, `Item.cs:701`).
    #[test]
    fn pickup_prepare_effects_sets_master_expert_and_rarity_colour() {
        let mut pool = Pool::default();
        let master = ItemPopup {
            name: "Terraprisma",
            affix_name: "Terraprisma",
            type_id: 4956,
            rare: -13,
            expert: true,
        };
        let i = spawn_item_pickup(
            &mut pool,
            Context::RegularItemPickup,
            &master,
            [0.0, 0.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .unwrap();
        let t = &pool.texts[i];
        assert!(t.master, "rare == -13 (`:397-400`)");
        assert!(t.expert, "newItem.expert (`:401`)");
        assert_eq!(t.color, [255, 255, 255, 255]);
    }

    /// c1487 — `PrepareEffects` copies `newItem.expert` (`PopupText.cs:401`)
    /// and `Update` recolours an expert popup to the disco colour (`:670-677`).
    /// `spawn_reforge` threads the flag through `spawn_reforge(..., expert,
    /// ...)` and the `app/mod.rs` reforge caller passes `registry::expert(kind)`.
    #[test]
    fn c1487_reforge_spawn_preserves_the_expert_flag() {
        let mut pool = Pool::default();
        let i = spawn_reforge(
            &mut pool,
            false,
            "Worm Scarf",
            1,
            [0.0, 0.0],
            [255; 4],
            false,
            true,
            [10.0, 10.0],
            10_000.0,
        )
        .expect("slot");
        assert!(pool.texts[i].expert, "spawn_reforge copies `expert`");
        let mut e = env();
        e.disco = [1, 2, 3];
        update_all(&mut pool, 1.0, e, &sizes());
        assert_eq!(
            pool.texts[i].color,
            [1, 2, 3, 225],
            "expert popup recolours to Main.DiscoR/G/B (`:670-677`)"
        );
    }

    /// c1488 — `PopupText.cs:952`: `color * num2 * alpha * num6` is
    /// left-associative with a truncating XNA `Color * float` at every step;
    /// the single-product tint would give 126 here instead of 125.
    #[test]
    fn c1488_fill_colour_truncates_at_each_multiply() {
        assert_eq!(
            popup_fill_color([255; 4], 0.5, 0.99, 1.0),
            crate::ui::color::tint([125; 4]),
            "255*0.5=127, 127*0.99=125 (one product: 126)"
        );
        // A non-truncating step matches the single product.
        assert_eq!(
            popup_fill_color([200, 100, 50, 255], 0.5, 1.0, 1.0),
            crate::ui::color::tint([100, 50, 25, 127])
        );
    }

    /// c1489 — `PopupText.cs:965-969` mirrors the pre-zoom Y around
    /// `screenHeight` BEFORE the `ZoomMatrix` (`Main.cs:64045`;
    /// `SpriteViewMatrix.cs:149-154`: `Z(u) = (u - translation) * zoom`).
    /// The old `sy = screen.y - sy` measured from the centred `camera`
    /// (already `- screen.y/2`) and landed a full `screen.y * zoom` low.
    #[test]
    fn c1489_grav_dir_minus_one_mirrors_the_pre_zoom_y_through_the_zoom_matrix() {
        let screen = Vec2::new(1920.0, 1080.0);
        let zoom = 2.0f32;
        let screen_pos = Vec2::new(1000.0, 500.0);
        // `draw_cam_for` (`app/frame/draw.rs`): translation =
        // round(screen/2 - (screen/2)/zoom), camera = screenPosition +
        // translation + (screen/2)/zoom.
        let half = screen * 0.5;
        let translation = Vec2::new(
            (half.x - half.x / zoom).round_ties_even(),
            (half.y - half.y / zoom).round_ties_even(),
        );
        let camera = screen_pos + translation + half / zoom;
        let position = [1200.0, 800.0];
        let offset = [4.0, -6.0];
        // C#: num25 = position.Y - screenPosition.Y + num24 = 294;
        // gravDir == -1 -> num25 = 1080 - 294 = 786; the ZoomMatrix maps
        // u -> (u - 270) * 2 = 1032. X passes through unchanged:
        // (1200 - 1000 + 4 - 480) * 2 = -552.
        let got = screen_origin(position, camera, offset, zoom, screen, -1.0);
        assert!((got[0] - (-552.0)).abs() < 1e-3, "x {}", got[0]);
        assert!((got[1] - 1032.0).abs() < 1e-3, "y {}", got[1]);
        // gravDir == 1 leaves the unflipped anchor: (294 - 270) * 2 = 48.
        let normal = screen_origin(position, camera, offset, zoom, screen, 1.0);
        assert!((normal[1] - 48.0).abs() < 1e-3, "normal y {}", normal[1]);
    }

    /// c1489 — the rounded translation (`Utils.Round`, banker's rounding)
    /// enters the mirror formula; a zoom whose `half/zoom` is fractional
    /// still matches `Z(screenHeight - raw)` to the C# pixel.
    #[test]
    fn c1489_grav_dir_minus_one_matches_the_rounded_translation() {
        let screen = Vec2::new(1920.0, 1080.0);
        let zoom = 166.0 / 128.0; // a 1/128-quantized zoom
        let screen_pos = Vec2::ZERO;
        let half = screen * 0.5;
        let half_zoom = half / zoom;
        let translation = Vec2::new(
            (half.x - half_zoom.x).round_ties_even(),
            (half.y - half_zoom.y).round_ties_even(),
        );
        let camera = screen_pos + translation + half_zoom;
        let position = [100.0, 100.0];
        let got = screen_origin(position, camera, [0.0, 0.0], zoom, screen, -1.0);
        let cs_raw = 100.0 - screen_pos.y;
        let cs_y = (screen.y - cs_raw - translation.y) * zoom;
        assert!((got[1] - cs_y).abs() < 0.05, "got {} want {cs_y}", got[1]);
        // The rounding does not collapse to a plain sign flip here.
        assert!(
            (got[1] - (screen.y * 0.5 - 100.0 * zoom)).abs() > 0.1,
            "translation term is live at this zoom"
        );
    }

    /// p00726 — the `SonarAlert` popups: the item arm
    /// (`AssignAsSonarText(NewText(SonarAlert, item, Center, 1, noStack: true))`)
    /// and the enemy arm (the NPC overload, Lerp(White, Crimson, 0.5) colour),
    /// the tracked `sonarText` slot and `ClearSonarText`.
    #[test]
    fn p00726_sonar_popups_track_and_clear() {
        let mut pool = Pool::default();
        assert_eq!(pool.sonar_text, -1);
        let it = item("Bass", 2300, 0);
        let i = spawn_sonar_item(&mut pool, &it, [100.0, 200.0], true, 10_000.0, &mut measure)
            .expect("item popup");
        assert_eq!(pool.sonar_text, i as i32);
        assert!(pool.texts[i].sonar);
        assert_eq!(pool.texts[i].context, Context::SonarAlert);
        assert_eq!(pool.texts[i].npc_net_id, 0);
        assert_eq!(pool.texts[i].life_time, 60);
        // The enemy arm replaces the tracked slot and carries the Lerp colour.
        let e = spawn_sonar_enemy(
            &mut pool,
            586,
            "Goblin Scout",
            [50.0, 60.0],
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("enemy popup");
        assert_eq!(pool.sonar_text, e as i32);
        assert_eq!(pool.texts[e].npc_net_id, 586);
        assert_eq!(pool.texts[e].color, [237, 137, 157, 255]);
        assert_eq!(pool.texts[e].display_text, "Goblin Scout");
        // ClearSonarText kills only the tracked sonar slot.
        clear_sonar_text(&mut pool);
        assert!(!pool.texts[e].active);
        assert!(pool.texts[i].active);
        assert_eq!(pool.sonar_text, -1);
        // showItemText gate: -1 still resets the tracker (`AssignAsSonarText(-1)`).
        let mut p2 = Pool::default();
        p2.sonar_text = 0;
        assert_eq!(
            spawn_sonar_enemy(&mut p2, 586, "x", [0.0, 0.0], false, false, 10_000.0, &mut measure),
            None
        );
        assert_eq!(p2.sonar_text, -1);
    }

    /// A08-0014 — `CraftingEffects.GetEffectDetails` (`CraftingEffects.cs:64-109`):
    /// the Potion gate, the flat-item/accessory/mount `num` rule and the
    /// Metal → Magic → Melee → Ranged override order; `Intensity == rare`.
    #[test]
    fn a08_0014_crafting_effect_details_matches_the_csharp() {
        let d = crafting_effect_details(4, 0); // Iron Broadsword (melee, prefixable)
        assert_eq!(
            (d.style, d.intensity, d.rarity),
            (PopupEffectStyle::MeleeWeapon, 0, 0)
        );
        let d = crafting_effect_details(113, 2); // Magic Missile (magic, rare 2)
        assert_eq!(
            (d.style, d.intensity, d.rarity),
            (PopupEffectStyle::MagicWeapon, 2, 2)
        );
        let d = crafting_effect_details(39, 0); // Wooden Bow (ranged)
        assert_eq!(
            (d.style, d.intensity),
            (PopupEffectStyle::RangedWeapon, 0)
        );
        let d = crafting_effect_details(28, 0); // Lesser Healing Potion
        assert_eq!((d.style, d.intensity), (PopupEffectStyle::Potion, 0));
        let d = crafting_effect_details(28, -1); // Intensity rides rare
        assert_eq!(
            (d.style, d.intensity, d.rarity),
            (PopupEffectStyle::Potion, -1, -1)
        );
        // Flat non-consumables (no prefix table, no accessory/armor slot, no
        // hook projectile, not a mount) stay None: dirt block, torch, iron bar.
        for kind in [2, 8, 22] {
            let d = crafting_effect_details(kind, 0);
            assert_eq!(d.style, PopupEffectStyle::None, "kind {kind} is flat");
            assert_eq!(d.rarity, 0);
        }
    }

    /// A08-0014 — the `ItemCraft` spawn through the item `NewText`
    /// (`CraftingEffects.cs:29`, `PopupText.cs:194-393`, `:395-412`):
    /// `PrepareEffects` writes `effectStyle`/`effectIntensity`, the merge loop
    /// resets `framesSinceSpawn` on `AnyEffect` (`:302-305`), and a non-craft
    /// context keeps `effectStyle == None`.
    #[test]
    fn a08_0014_item_craft_spawn_sets_the_effect_style() {
        let mut pool = Pool::default();
        let sword = item("Iron Broadsword", 4, 0);
        let i = spawn_item_pickup(
            &mut pool,
            Context::ItemCraft,
            &sword,
            [100.0, 200.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("slot");
        assert_eq!(i, 0);
        let t = &pool.texts[i];
        assert_eq!(t.context, Context::ItemCraft);
        assert_eq!(t.effect_style, PopupEffectStyle::MeleeWeapon);
        assert_eq!(t.effect_intensity, 0);
        assert_eq!(t.frames_since_spawn, 0);
        assert_eq!(t.color, popup_rarity_color(0));
        assert_eq!(t.display_text, "Iron Broadsword");
        // 2 ticks later a second craft merges into the same slot: stack 2,
        // `PrepareEffects` re-applies the style and `:302-305` resets the clock.
        update_all(&mut pool, 1.0, env(), &sizes());
        update_all(&mut pool, 1.0, env(), &sizes());
        assert_eq!(pool.texts[i].frames_since_spawn, 2);
        let i2 = spawn_item_pickup(
            &mut pool,
            Context::ItemCraft,
            &sword,
            [100.0, 200.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("merged");
        assert_eq!(i2, i, "same affix name merges");
        assert_eq!(pool.texts[i].stack, 2);
        assert_eq!(
            pool.texts[i].frames_since_spawn, 0,
            "AnyEffect resets the clock (`:302-305`)"
        );
        assert_eq!(pool.texts[i].effect_style, PopupEffectStyle::MeleeWeapon);
        // A pickup of the same item stays plain (context != ItemCraft).
        let mut pool2 = Pool::default();
        spawn_item_pickup(
            &mut pool2,
            Context::RegularItemPickup,
            &sword,
            [0.0, 0.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("pickup");
        assert_eq!(pool2.texts[0].effect_style, PopupEffectStyle::None);
        assert!(!pool2.texts[0].any_effect());
    }

    /// A08-0014 — the `Update` frame-8 flash (`PopupText.cs:681-684`): an
    /// `AnyEffect` popup emits `EmitFancyFlashDust` exactly once, at
    /// `framesSinceSpawn == 8`, on the dust pool and RNG handed to
    /// `update_all_with_dust`; a `Potion` popup emits nothing and draws no
    /// RNG; a plain pickup popup never emits.
    #[test]
    fn a08_0014_item_craft_flash_dust_fires_at_frame_8() {
        use tr_core::particles::{DustPool, SpawnCtx};
        use tr_core::{UnifiedRandom, World};
        let ctx = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        };
        let world = World::new("a08-0014".into(), 200, 200);
        let count_active = |d: &DustPool| (0..6000).filter(|&i| d.slot(i).active).count();

        let mut pool = Pool::default();
        let sword = item("Iron Broadsword", 4, 0);
        let i = spawn_item_pickup(
            &mut pool,
            Context::ItemCraft,
            &sword,
            [100.0, 200.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("slot");
        assert!(pool.texts[i].any_effect());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(77);
        for _ in 0..7 {
            update_all_with_dust(
                &mut pool, 1.0, env(), &sizes(), &mut rng, &mut dust, &ctx, &world,
            );
        }
        assert_eq!(count_active(&dust), 0, "no flash before frame 8");
        assert_eq!(pool.texts[i].frames_since_spawn, 7);
        // Capture the pre-tick-8 popup state so the mirror replays
        // `EmitFancyFlashDust` with the exact position/scale/colour.
        let pos = pool.texts[i].position;
        let scale = pool.texts[i].scale;
        let color = pool.texts[i].color;
        update_all_with_dust(&mut pool, 1.0, env(), &sizes(), &mut rng, &mut dust, &ctx, &world);
        assert_eq!(pool.texts[i].frames_since_spawn, 8);
        assert!(
            count_active(&dust) >= 6,
            "intensity 0: loop 1 runs 6 + 0/2 dusts, plus clones"
        );
        // The mirror: `GetTextHitbox() * (1f / scale)` = (size.x, size.y*0.8)
        // at sizes [40, 20], then `world_dust::fancy_flash_dust` with
        // intensity 0, not potion, the popup colour.
        let mut mirror_rng = UnifiedRandom::new(77);
        let mut mirror_dust = DustPool::new();
        let mut hb = [40.0f32 * scale, 20.0f32 * scale * 0.8];
        let inv = 1.0 / scale;
        hb[0] *= inv;
        hb[1] *= inv;
        crate::world_dust::fancy_flash_dust(
            Vec2::new(pos[0], pos[1]),
            Vec2::new(hb[0], hb[1]),
            0,
            false,
            tr_core::particles::Color::new(color[0], color[1], color[2], color[3]),
            &mut mirror_rng,
            &mut mirror_dust,
            &ctx,
            &world,
        );
        assert_eq!(count_active(&dust), count_active(&mirror_dust));
        assert_eq!(dust.slot(0).dust_type, 306);
        assert_eq!(dust.slot(0).velocity, mirror_dust.slot(0).velocity);
        assert_eq!(dust.slot(0).scale, mirror_dust.slot(0).scale);
        assert_eq!(dust.slot(0).fade_in, mirror_dust.slot(0).fade_in);
        assert_eq!(rng.next(), mirror_rng.next(), "same RNG position after frame 8");
        // Tick 9+ never flashes again: no further draws.
        for _ in 0..20 {
            update_all_with_dust(
                &mut pool, 1.0, env(), &sizes(), &mut rng, &mut dust, &ctx, &world,
            );
        }
        assert_eq!(
            rng.next(),
            mirror_rng.next(),
            "only the frame-8 tick draws RNG"
        );

        // Potion style: AnyEffect is true, the flash is a no-op (both count
        // loops zeroed, `PopupText.cs:455-459`): zero dust, zero RNG draws.
        let mut ppool = Pool::default();
        let potion = item("Lesser Healing Potion", 28, 0);
        spawn_item_pickup(
            &mut ppool,
            Context::ItemCraft,
            &potion,
            [100.0, 200.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("potion slot");
        assert_eq!(ppool.texts[0].effect_style, PopupEffectStyle::Potion);
        let mut pdust = DustPool::new();
        let mut prng = UnifiedRandom::new(77);
        for _ in 0..12 {
            update_all_with_dust(
                &mut ppool, 1.0, env(), &sizes(), &mut prng, &mut pdust, &ctx, &world,
            );
        }
        assert_eq!(count_active(&pdust), 0);
        assert_eq!(prng.next(), UnifiedRandom::new(77).next());

        // A plain pickup popup (effectStyle None) never emits, even at frame 8.
        let mut plain = Pool::default();
        spawn_item_pickup(
            &mut plain,
            Context::RegularItemPickup,
            &sword,
            [100.0, 200.0],
            1,
            false,
            false,
            true,
            10_000.0,
            &mut measure,
        )
        .expect("pickup slot");
        let mut ddust = DustPool::new();
        let mut drng = UnifiedRandom::new(77);
        for _ in 0..12 {
            update_all_with_dust(
                &mut plain, 1.0, env(), &sizes(), &mut drng, &mut ddust, &ctx, &world,
            );
        }
        assert_eq!(count_active(&ddust), 0);
        assert_eq!(drng.next(), UnifiedRandom::new(77).next());
    }
}
