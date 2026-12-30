//! W4-g88 — the Life/Mana Crystal permanent upgrade use paths:
//! `Player.ItemCheck_UseLifeCrystal` (`Player.cs:45778-45792`) and
//! `Player.ItemCheck_UseManaCrystal` (`Player.cs:45746-45760`), wired at
//! the `ItemCheck_OwnerOnlyCode` permanent-item seam (`:44008` / `:44010`,
//! around `ItemCheck_UseLifeFruit` `:44009` — the C# call order).
//!
//! The Life Crystal gate (`:45780`): `type == 29 && itemAnimation > 0 &&
//! statLifeMax < 400 && ItemTimeIsZero`. On it: `ApplyItemTime(sItem)`
//! (`:45782`), `statLifeMax += 20` (`:45783`), `statLifeMax2 += 20`
//! (`:45784`), `statLife += 20` (`:45785` — RAW, no clamp at the use
//! site), `HealEffect(20)` for the local player (`:45786-45789`) and
//! `HandleSpecialEvent(this, 0)` (`:45790`).
//!
//! The Mana Crystal gate (`:45748`): `type == 109 && itemAnimation > 0 &&
//! statManaMax < 200 && ItemTimeIsZero`. On it: `ApplyItemTime(sItem)`
//! (`:45750`), `statManaMax += 20` (`:45751`), `statManaMax2 += 20`
//! (`:45752`), `statMana += 20` (`:45753` — RAW), `ManaEffect(20)` for
//! the local player (`:45754-45757`) and `HandleSpecialEvent(this, 1)`
//! (`:45758` → STAR_POWER + the TOPPED_OFF 500/200 check,
//! `GameContent/Achievements/AchievementsHelper.cs:290-296`).
//!
//! ## The event-0 finding (verified against the source)
//!
//! `AchievementsHelper.HandleSpecialEvent`'s switch
//! (`GameContent/Achievements/AchievementsHelper.cs:288-379`) has **NO case 0** — the Life
//! Crystal's dispatch is a vanilla no-op. There is no life-crystal
//! achievement row (no BIGGER_THAN_LIFE exists anywhere in the
//! decompiled source). The port calls the same dispatcher with 0 (the
//! `_ => return` arm), keeping the source shape without inventing a
//! completion. STAR_POWER's load-time grant (`statManaMax > 20`,
//! `:148-151`) is the OnEnterWorld lane's scope, not this use.
//!
//! ## Port mapping
//!
//! * `statLifeMax` → `Player.life_max_base` (the permanent cap, the
//!   W4-g88 Life Fruit precedent); `statLifeMax2` → the port's single
//!   `max_hp` (the effective-max convention). BOTH raise by 20; the gate
//!   reads the permanent field, never a buff-inflated max.
//! * `statManaMax` → `Player.mana_max_base` (the pre-existing permanent
//!   field, `player.rs` — the per-tick `ResetEffects` rebase
//!   `statManaMax2 = statManaMax` `:18490` IS ported, unlike the life
//!   half); `statManaMax2` → the effective `mana_max`. BOTH raise by 20.
//! * The press-edge / per-tick machine is `crystal_item_check` (the
//!   recall-machine shape: StartActualUse leaves itemTime 0, the grant lands
//!   on the press tick; autoReuse false — `Item.cs:1671-1679` stocks 29 and
//!   `:2456-2464` stocks 109 with `useTime 30 / useAnimation 30 /
//!   useStyle 4`; UseSound Item4 / Item29).
//! * The start gate is the C# `controlUseItem && releaseUseItem &&
//!   itemAnimation == 0` pair (`Player.cs:43143`): the port's
//!   `app.mine_released` is the `:43239` `releaseUseItem = !controlUseItem`
//!   latch (one released frame is enough; the caller's `press_edge` pair
//!   required two, c0592). `ItemCheck_OwnerOnlyCode`'s head gate
//!   `!JustDroppedAnItem && IsAllowedToHoldItems` (`:43257`) is honoured
//!   (`just_dropped_an_item`; `IsAllowedToHoldItems` folds true like the
//!   powerups seam).
//! * `HealEffect(20)` (`:4511-4518`) spawns the HealLife combat text
//!   through the shared `potions::spawn_heal_text` (UpdatePlayers), and
//!   `ManaEffect(20)` (`:4520-4527`) spawns the HealMana text inline through
//!   the local `spawn_mana_text` on the same use tick — the C# calls
//!   `HealEffect`/`ManaEffect` (each a `CombatText.NewText`) inside `ItemCheck`
//!   (`:45788`/`:45756`), so neither is deferred through the
//!   `queue_mana_effect` drain.
//! * The consume is the generic consumable tail (`Player.cs:43691-43737`):
//!   one stack per use, and when the stack lands at 0 the slot KEEPS its
//!   type through the swing with `itemTime = itemAnimation` (`:43732-43735`);
//!   `TurnToAir` runs at the `itemAnimation == 0` head (`:43234-43238`),
//!   not on the consume tick.
//!
//! c0592/c5102-c5105 status: single owner. `powerups::is_powerup` no longer
//! claims 29/109/1291 and its `run_powerup_arm_with` has no crystal/fruit
//! arms (`powerups.rs`, c5108-c5111), so the `update_editing` seam reaches
//! `life_crystal_item_check` → `life_fruit_item_check` →
//! `mana_crystal_item_check` in the C# `:44008-44010` order. This module is
//! aligned to the C# and is the only 29/109 path.

use crate::app::App;
use crate::item::ItemSlot;
use crate::life_fruit::{ticks_of, use_time_secs};

/// One 60 Hz tick in seconds (the `life_fruit.rs` constant).
const TICK_SECS: f32 = 1.0 / 60.0;

/// `ItemID.LifeCrystal` 29 (`ItemID.cs:1741`, `Player.cs:45308`).
pub(crate) const LIFE_CRYSTAL: u16 = 29;

/// `ItemID.ManaCrystal` 109 (`ItemID.cs:1901`, `Player.cs:45276`).
pub(crate) const MANA_CRYSTAL: u16 = 109;

/// `Player.ManaEffect` (`Player.cs:4531-4538`) spawned INLINE on the use
/// tick — the HealMana twin of `potions::spawn_heal_text`. The C# calls
/// `CombatText.NewText` from the method itself (`:4533`), and the crystal
/// arm calls it inside `ItemCheck` (`:45284`), so the text must not wait for
/// the `queue_mana_effect` drain (that queue stays for the `&mut Player`
/// callers with no `App` handle). The two position-jitter draws ride the
/// `UpdatePlayers` stream, as at the other ItemCheck spawns.
fn spawn_mana_text(app: &mut App, amount: i32) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `:4522`: `new Rectangle((int)position.X, (int)position.Y, width, height)`
    // — the float hitbox origin truncates toward zero.
    let (x, y, width, height) = (p.x as i32 as f32, p.y as i32 as f32, p.width, p.height);
    let text = amount.to_string();
    let size = match app.lookups.combat_text_font.as_ref() {
        Some(f) => crate::ui::text::font_text_size(f, &text),
        None => [text.chars().count() as f32 * 8.0, 10.0],
    };
    let location = crate::combat_text::Rect {
        x,
        y,
        width,
        height,
    };
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    crate::combat_text::spawn_amount(
        &mut app.combat_texts,
        location,
        crate::combat_text::HEAL_MANA,
        amount,
        false,
        false,
        size,
        // `CombatText.cs:93`: `Main.player[Main.myPlayer].gravDir` — the port's
        // player gravity flip is unported (always 1), so the branch stays closed.
        1.0,
        crate::bug_net::role_net_mode(&app.net),
        rng,
    );
}

/// `ItemCheck_UseLifeCrystal`'s gate + body (`Player.cs:45308-45319`),
/// run on an action tick inside the animation. Returns true when the
/// crystal fired.
fn try_use_life_crystal(app: &mut App, held: ItemSlot) -> bool {
    // `:45308`: the < 400 PERMANENT-cap gate + ItemTimeIsZero. The caller
    // owns the `itemAnimation > 0` half (the swing gate).
    let under_cap = app.player.as_ref().is_some_and(|p| p.life_max_base < 400);
    if !under_cap || ticks_of(app.item_time) != 0 {
        return false;
    }
    // `:45310`: ApplyItemTime(sItem).
    app.item_time = use_time_secs(held);
    app.item_time_max = app.item_time;
    // `:45311-45313`: both maxima +20, life +20 RAW (the use site does
    // not clamp — the next tick's `statLife > statLifeMax2` clamp owns
    // it). No 400-clamp on the add: a 390 cap would land 410, verbatim.
    let (life_max, mana_max) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        p.life_max_base += 20; // `:45311` statLifeMax += 20
        p.max_hp += 20; // `:45312` statLifeMax2 += 20
        p.stat_life_max2 += 20; // `:45312` the effective cap (`stat_life_max2`), mirrored
        p.hp += 20; // `:45313` statLife += 20
        (p.life_max_base, p.mana_max_base)
    };
    // `:45314-45317`: HealEffect(20) — the local-player HealLife text
    // (the MP SendData 35 broadcast `:4525-4528` has no port).
    crate::potions::spawn_heal_text(app, 20);
    // `:45318`: HandleSpecialEvent(this, 0) — the switch has NO case 0
    // (`AchievementsHelper.cs:288-379`): a vanilla no-op, kept for the
    // source shape (the dispatcher's `_ => return` arm).
    app.achievements
        .handle_special_event_life_mana(0, life_max, mana_max);
    // `:43691-43736`: the generic consumable tail — one per use, the
    // 0-stack type kept through the swing (`itemTime = itemAnimation`).
    consume_crystal(app);
    true
}

/// The generic consumable tail for the crystals (`Player.cs:43691-43736`):
/// one stack per use; on the last stack the slot KEEPS its type with count 0
/// through the swing and `itemTime = itemAnimation` (`:43732-43735`). The
/// `TurnToAir` happens at the `itemAnimation == 0` head (`:43234-43238`) in
/// [`crystal_item_check`].
fn consume_crystal(app: &mut App) {
    let empty = {
        let slot = &mut app.inventory[app.selected];
        if slot.count > 0 {
            slot.count -= 1; // `:43728-43731`
        }
        slot.count == 0
    };
    if empty {
        app.item_time = app.swing; // `:43732-43735` itemTime = itemAnimation
    }
}

/// The Life Crystal `ItemCheck` machine — called once per tick from
/// `update_editing` at the permanent-item seam BEFORE the Life Fruit
/// (`Player.cs:43595` then `:43596`). Returns true when it STARTED a use
/// this tick (the caller consumes the tick).
///
/// Compatibility wrapper for callers that do not pass the pre-decay animation
/// state; [`life_crystal_item_check_at_head`] carries the C# `:43143` gate's
/// `itemAnimation == 0`-before-`:43224` ordering.
pub(crate) fn life_crystal_item_check(app: &mut App, press_edge: bool) -> bool {
    life_crystal_item_check_at_head(app, press_edge, false)
}

/// [`life_crystal_item_check`] with the caller's `itemAnimation > 0` state
/// sampled BEFORE the tick's head decrement (`Player.cs:43143` precedes
/// `:43224`): the last animation tick still refuses a re-press.
pub(crate) fn life_crystal_item_check_at_head(
    app: &mut App,
    press_edge: bool,
    swing_running_at_head: bool,
) -> bool {
    crystal_item_check(
        app,
        LIFE_CRYSTAL,
        try_use_life_crystal,
        swing_running_at_head,
    )
}

/// `ItemCheck_UseManaCrystal`'s gate + body (`Player.cs:45276-45287`),
/// run on an action tick inside the animation. Returns true when the
/// crystal fired.
fn try_use_mana_crystal(app: &mut App, held: ItemSlot) -> bool {
    // `:45276`: the < 200 PERMANENT-cap gate + ItemTimeIsZero. The caller
    // owns the `itemAnimation > 0` half (the swing gate).
    let under_cap = app.player.as_ref().is_some_and(|p| p.mana_max_base < 200);
    if !under_cap || ticks_of(app.item_time) != 0 {
        return false;
    }
    // `:45278`: ApplyItemTime(sItem).
    app.item_time = use_time_secs(held);
    app.item_time_max = app.item_time;
    // `:45279-45281`: both maxima +20, mana +20 RAW (no use-site clamp —
    // the next tick's `statMana > statManaMax2` clamp owns it, `:26000`).
    let (life_max, mana_max) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        p.mana_max_base += 20; // `:45279` statManaMax += 20
        p.mana_max += 20; // `:45280` statManaMax2 += 20
        p.mana += 20; // `:45281` statMana += 20
        (p.life_max_base, p.mana_max_base)
    };
    // `:45282-45285`: ManaEffect(20) — the local-player HealMana text spawned
    // INLINE on this use tick (the C# `ManaEffect` calls `CombatText.NewText`
    // itself, `:4533`; the MP SendData 43 broadcast `:4534-4537` has no port).
    spawn_mana_text(app, 20);
    // `:45286`: HandleSpecialEvent(this, 1) → STAR_POWER + TOPPED_OFF at
    // the full 500/200 caps (`AchievementsHelper.cs:290-296`).
    app.achievements
        .handle_special_event_life_mana(1, life_max, mana_max);
    // `:43691-43736`: the generic consumable tail — one per use, the
    // 0-stack type kept through the swing (`itemTime = itemAnimation`).
    consume_crystal(app);
    true
}

/// The Mana Crystal `ItemCheck` machine — called once per tick from
/// `update_editing` at the permanent-item seam AFTER the Life Fruit
/// (`Player.cs:43596` then `:43597`). Returns true when it STARTED a use
/// this tick (the caller consumes the tick).
pub(crate) fn mana_crystal_item_check(app: &mut App, press_edge: bool) -> bool {
    mana_crystal_item_check_at_head(app, press_edge, false)
}

/// [`mana_crystal_item_check`] with the pre-decay `itemAnimation > 0` state
/// (`Player.cs:43143` before `:43224`).
pub(crate) fn mana_crystal_item_check_at_head(
    app: &mut App,
    press_edge: bool,
    swing_running_at_head: bool,
) -> bool {
    crystal_item_check(
        app,
        MANA_CRYSTAL,
        try_use_mana_crystal,
        swing_running_at_head,
    )
}

/// The shared Life/Mana Crystal `ItemCheck` machine (`Player.cs:43234-43238`
/// + `:43257-43265` + `:43595-43597`). `_press_edge` is the caller's
/// two-released-frame pair; the C# start gate (`:43143`) reads the
/// `:43239` `releaseUseItem` latch, which the port carries as
/// `app.mine_released` — one released frame suffices (`c0592`).
fn crystal_item_check(
    app: &mut App,
    kind: u16,
    grant: fn(&mut App, ItemSlot) -> bool,
    swing_running_at_head: bool,
) -> bool {
    let held = app.inventory[app.selected];
    if held.kind != kind {
        return false;
    }
    // `:43003-43008`: CCed / the dead player runs UpdateDead, not ItemCheck;
    // the animation zeroes before the itemTime countdown.
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        app.swing = 0.0;
        app.swing_max = 0.0;
        return false;
    }
    if held.count == 0 {
        // `Player.cs:43234-43238`: the 0-stack slot keeps its type through
        // the swing and only TurnsToAir once the animation reaches 0.
        if ticks_of(app.swing) == 0 {
            app.inventory[app.selected] = crate::item::EMPTY_SLOT;
            // `TurnToAir` → `SetDefaults(0)` clears `favorited`
            // (`Item.cs:42076-42081`, `:41237`): drop the positional favorite.
            app.favorite_slots.retain(|&i| i != app.selected);
            app.pending_item_reuse = false;
        }
        return false;
    }
    // `:43257-43265` — `ItemCheck_OwnerOnlyCode` runs under
    // `!JustDroppedAnItem && IsAllowedToHoldItems`; the drop latch is
    // `Player.just_dropped_an_item` (`:5213`, cleared at the swing tail) and
    // `IsAllowedToHoldItems` folds true (its only clearing writers are the
    // mounts 55/56/61, which also set `noItems`).
    if app.player.as_ref().is_some_and(|p| p.just_dropped_an_item) {
        return false;
    }
    if ticks_of(app.swing) > 0 {
        // The per-tick arm (`:43595-43597` run every tick of the animation):
        // the grant fires when ItemTimeIsZero inside the swing.
        grant(app, held);
        return false;
    }
    // `:43143`: `controlUseItem && releaseUseItem && itemAnimation == 0 &&
    // useStyle != 0 && !HasBufferedChange`; `app.mine_released` is
    // `releaseUseItem = !controlUseItem` (`:43239`, the previous tick's
    // latch), `swing_running_at_head` is `itemAnimation > 0` sampled before
    // the head decay (`:43224`), and `!has_buffered_change()` is
    // `!selectedItemState.HasBufferedChange`. autoReuse false for 29/109.
    if app.mine_down
        && !app.mouse_interface_now()
        && app.mine_released
        && !swing_running_at_head
        && !app.selection.has_buffered_change()
    {
        app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
        // C# arms `itemAnimation = itemAnimationMax` (`:52404`) then decrements
        // it in the SAME ItemCheck (`:43224`) before OwnerOnlyCode grants the
        // crystal: the press tick sees `max - 1` (the `start_use_timers` fold,
        // `editing.rs:601`).
        app.swing = (app.swing_max - TICK_SECS).max(0.0);
        crate::world_sim::editing::start_swing_extras(app, held.kind);
        app.attack_cd = app.swing_max;
        // `ApplyItemAnimation`'s tail (`:4496`): reuseDelay = the PREFIXED
        // instance value (the stock 29/109 rows carry 0).
        app.reuse_delay = crate::prefix::prefixed_stats(held.kind, held.prefix)
            .map_or(0.0, |s| s.reuse_delay as f32 * TICK_SECS);
        // `StartActualUse` (`:52381-52404` → `ApplyItemAnimation`) never
        // assigns `itemTime`; C# `:43244-43246` only decrements a residual
        // timer and the `ItemCheck_Use*` (`:45780`/`:45748`) gates the grant
        // on `ItemTimeIsZero`. Do NOT zero `item_time` here: with `itemTime`
        // already 0 the grant fires THIS tick, with a residual (from a prior
        // item) it waits for the per-tick arm until the timer drains.
        grant(app, held);
        app.mine_target = None;
        app.mine_timer = 0.0;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use crate::registry;
    use glam::Vec2;
    use tr_core::World;

    const ONE_TICK_SECS: f32 = 1.0 / 60.0;
    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    /// The life_fruit.rs rig convention: the crystal selected, audio
    /// MUTED (the sound draws are audio-only; muting keeps the RNG
    /// witnesses off the UpdatePlayers stream).
    fn rig(kind: u16, count: u32, life_max: i32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("crystal".into(), 64, 64);
        let mut p = Player::spawn(&app.world);
        p.life_max_base = life_max;
        p.max_hp = life_max;
        p.stat_life_max2 = life_max;
        p.hp = life_max - 30; // headroom: the +20 must not clamp
        app.player = Some(p);
        app.inventory[app.selected] = ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app
    }

    fn press(app: &mut App) {
        app.mine_prev_down = false;
        app.mine_released = true;
        app.mine_down = true;
    }

    fn tick(app: &mut App) {
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        life_crystal_item_check(app, false);
    }

    /// `rig` placed for the LIVE seam (`update_editing`, the `powerups.rs`
    /// witness convention): the player at the cursor cell's centre, the
    /// pointer on empty screen, one released idle frame armed.
    fn live_rig(kind: u16, count: u32, life_max: i32) -> App {
        let mut app = rig(kind, count, life_max);
        {
            let p = app.player.as_mut().unwrap();
            p.x = 4.0 * tr_core::TILE_PX;
            p.y = 4.0 * tr_core::TILE_PX;
        }
        app.camera = Vec2::new(4.0 * tr_core::TILE_PX + 8.0, 4.0 * tr_core::TILE_PX + 8.0);
        app.mouse_pos = Vec2::new(640.0, 360.0);
        app.mine_down = false;
        app.mine_prev_down = false;
        app.mine_released = true;
        app
    }

    fn live_tick(app: &mut App) {
        crate::world_sim::editing::update_editing(app, ONE_TICK_SECS, SCREEN);
    }

    /// `:45308-45313`: at the fresh 100 cap the crystal grants +20 to
    /// BOTH maxima and life, re-arms itemTime = useTime (30) and
    /// consumes one.
    #[test]
    fn w4_g88_the_life_crystal_grants_twenty_at_one_hundred() {
        let mut app = rig(LIFE_CRYSTAL, 3, 100);
        let hp0 = app.player.as_ref().unwrap().hp;
        press(&mut app);
        assert!(life_crystal_item_check(&mut app, true), "the use started");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 120, "statLifeMax += 20 (:45311)");
        assert_eq!(p.max_hp, 120, "statLifeMax2 += 20 (:45312)");
        assert_eq!(p.stat_life_max2, 120, "the effective cap too (:45312)");
        assert_eq!(p.hp, hp0 + 20, "statLife += 20 (:45313)");
        assert_eq!(ticks_of(app.item_time), 30, "ApplyItemTime(useTime 30)");
        assert_eq!(app.inventory[app.selected].count, 2, "one consumed");
        assert_eq!(ticks_of(app.swing), 29, "max - 1 after :43224");
        assert!(app.swing > 0.0, "the HoldUp swing runs");
    }

    /// `:45308`: at 400 the gate is closed — no grant, no consume.
    #[test]
    fn w4_g88_at_four_hundred_the_life_crystal_is_refused() {
        let mut app = rig(LIFE_CRYSTAL, 3, 400);
        press(&mut app);
        life_crystal_item_check(&mut app, true);
        for _ in 0..40 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 400, "no grant at the 400 cap");
        assert_eq!(app.inventory[app.selected].count, 3, "nothing consumed");
    }

    /// The full 100 → 400 ladder: fifteen crystals, one per press edge
    /// (autoReuse false), landing exactly 400 — then the fruit window
    /// opens (the `life_fruit.rs` lane).
    #[test]
    fn w4_g88_fifteen_crystals_climb_one_hundred_to_four_hundred() {
        let mut app = rig(LIFE_CRYSTAL, 15, 100);
        for expected in (120..=400).step_by(20) {
            press(&mut app);
            assert!(life_crystal_item_check(&mut app, true));
            app.mine_down = false;
            for _ in 0..31 {
                tick(&mut app);
            }
            assert_eq!(app.player.as_ref().unwrap().life_max_base, expected);
        }
        assert_eq!(app.inventory[app.selected].count, 0, "all fifteen consumed");
        assert_eq!(app.inventory[app.selected].kind, 0, "TurnToAir on 0-stack");
        press(&mut app);
        assert!(!life_crystal_item_check(&mut app, true), "air refuses");
    }

    /// `:45313` is RAW: at full life the hp overshoots by 20 (the next
    /// tick's clamp owns it).
    #[test]
    fn w4_g88_the_life_add_is_raw_at_the_use_site() {
        let mut app = rig(LIFE_CRYSTAL, 1, 100);
        app.player.as_mut().unwrap().hp = 100;
        press(&mut app);
        life_crystal_item_check(&mut app, true);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 120, "RAW +20, no use-site clamp (:45313)");
        assert_eq!(p.max_hp, 120, "the new cap covers it anyway");
    }

    /// `:45318` → HandleSpecialEvent(this, 0): the switch has NO case 0
    /// (`AchievementsHelper.cs:288-379`) — no achievement completes, not
    /// even the Use-flag fan-out rows.
    #[test]
    fn w4_g88_event_zero_completes_nothing() {
        let mut app = rig(LIFE_CRYSTAL, 1, 100);
        press(&mut app);
        life_crystal_item_check(&mut app, true);
        assert!(
            app.achievements.list.iter().all(|a| !a.completed),
            "event 0 is a vanilla no-op — no case 0 in the switch"
        );
        assert!(app.achievements.completed_events.is_empty());
    }

    /// The mid-swing refusal: while itemTime > 0 the per-tick arm waits
    /// (ItemTimeIsZero, `:45308`) — one grant per 30-tick cadence.
    #[test]
    fn w4_g88_one_grant_per_use_cadence() {
        let mut app = rig(LIFE_CRYSTAL, 5, 100);
        press(&mut app);
        life_crystal_item_check(&mut app, true);
        for _ in 0..29 {
            tick(&mut app);
        }
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 120);
        assert_eq!(app.inventory[app.selected].count, 4, "exactly one consumed");
    }

    /// The CCed head (`:42598-42603`): a stoned player's swing zeroes
    /// and the crystal never fires.
    #[test]
    fn w4_g88_cced_zeroes_the_swing_and_refuses() {
        let mut app = rig(LIFE_CRYSTAL, 3, 100);
        // `CCed` reads the `stoned` field (`Player.cs:3364-3374`) that
        // `UpdateBuffs` arms (`:10132-10135`); this direct check rig bypasses
        // the tick, so arm the folded flag the Petrified buff would set
        // (c1291 `audit3_f084_cced_reads_the_stoned_field_not_the_live_slot`).
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(156, 600); // Petrified
            p.stoned = true;
        }
        press(&mut app);
        assert!(!life_crystal_item_check(&mut app, true));
        assert_eq!(app.swing, 0.0);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 100);
        assert_eq!(app.inventory[app.selected].count, 3);
    }

    // ---- the Mana Crystal (`Player.cs:45274-45288`) ----

    /// A mana rig: the fresh 20/20 character (Player.Initialize's default,
    /// `Player.cs:56075`), the crystal selected, audio muted.
    fn mana_rig(count: u32, mana_max: i32) -> App {
        let mut app = rig(MANA_CRYSTAL, count, 100);
        let p = app.player.as_mut().unwrap();
        p.mana_max_base = mana_max;
        p.mana_max = mana_max;
        p.mana = mana_max - 20; // headroom: the +20 must not clamp
        app
    }

    fn mana_tick(app: &mut App) {
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        mana_crystal_item_check(app, false);
    }

    /// `:45276-45281`: at the fresh 20 cap the crystal grants +20 to BOTH
    /// mana maxima and mana, re-arms itemTime (30) and consumes one.
    #[test]
    fn w4_g88_the_mana_crystal_grants_twenty_at_twenty() {
        let mut app = mana_rig(3, 20);
        let mana0 = app.player.as_ref().unwrap().mana;
        press(&mut app);
        assert!(mana_crystal_item_check(&mut app, true), "the use started");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana_max_base, 40, "statManaMax += 20 (:45279)");
        assert_eq!(p.mana_max, 40, "statManaMax2 += 20 (:45280)");
        assert_eq!(p.mana, mana0 + 20, "statMana += 20 (:45281)");
        assert_eq!(p.life_max_base, 100, "the life cap is untouched");
        assert_eq!(ticks_of(app.item_time), 30, "ApplyItemTime(useTime 30)");
        assert_eq!(app.inventory[app.selected].count, 2, "one consumed");
    }

    /// `:45276`: at 200 the gate is closed — no grant, no consume.
    #[test]
    fn w4_g88_at_two_hundred_the_mana_crystal_is_refused() {
        let mut app = mana_rig(3, 200);
        press(&mut app);
        mana_crystal_item_check(&mut app, true);
        for _ in 0..40 {
            mana_tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana_max_base, 200, "no grant at the 200 cap");
        assert_eq!(app.inventory[app.selected].count, 3, "nothing consumed");
    }

    /// The full 20 → 200 ladder: nine crystals, one per press edge
    /// (autoReuse false), landing exactly 200.
    #[test]
    fn w4_g88_nine_crystals_climb_twenty_to_two_hundred() {
        let mut app = mana_rig(9, 20);
        for expected in (40..=200).step_by(20) {
            press(&mut app);
            assert!(mana_crystal_item_check(&mut app, true));
            app.mine_down = false;
            for _ in 0..31 {
                mana_tick(&mut app);
            }
            assert_eq!(app.player.as_ref().unwrap().mana_max_base, expected);
        }
        assert_eq!(app.inventory[app.selected].count, 0, "all nine consumed");
        assert_eq!(app.inventory[app.selected].kind, 0, "TurnToAir on 0-stack");
    }

    /// `:45281` is RAW: at full mana the overshoot is not clamped at the
    /// use site (the next tick's `:26000` clamp owns it).
    #[test]
    fn w4_g88_the_mana_add_is_raw_at_the_use_site() {
        let mut app = mana_rig(1, 20);
        app.player.as_mut().unwrap().mana = 20;
        press(&mut app);
        mana_crystal_item_check(&mut app, true);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 40, "RAW +20, no use-site clamp (:45281)");
        assert_eq!(p.mana_max, 40, "the new cap covers it anyway");
    }

    /// `:45282-45285`: ManaEffect(20) spawns the HealMana text INLINE on the
    /// use tick (the C# `ManaEffect` calls `CombatText.NewText` itself,
    /// `:4533`), and only once.
    #[test]
    fn w4_g88_mana_effect_queues_the_heal_mana_text() {
        let mut app = mana_rig(1, 20);
        press(&mut app);
        mana_crystal_item_check(&mut app, true);
        let active: Vec<_> = app.combat_texts.iter().filter(|t| t.active).collect();
        assert_eq!(active.len(), 1, "the text is a one-shot");
        assert_eq!(active[0].text, "20", "ManaEffect(20) (:45284)");
        assert_eq!(active[0].color, crate::combat_text::HEAL_MANA);
    }

    /// `:45286` → HandleSpecialEvent(1): STAR_POWER completes on the first
    /// crystal; TOPPED_OFF waits for the full 500/200 caps.
    #[test]
    fn w4_g88_star_power_fires_and_topped_off_waits_for_the_caps() {
        let mut app = mana_rig(9, 20);
        let done = |app: &App, name: &str| {
            app.achievements.list.iter().any(|a| a.name == name && a.completed)
        };
        press(&mut app);
        mana_crystal_item_check(&mut app, true);
        assert!(done(&app, "STAR_POWER"), "the first crystal grants STAR_POWER");
        assert!(!done(&app, "TOPPED_OFF"), "100/40 is not topped off");
        assert!(!done(&app, "GET_A_LIFE"), "the named dispatch spares GET_A_LIFE");
        // Life already 500 (the fruit lane): the ninth crystal lands
        // TOPPED_OFF on the 500/200 check.
        app.player.as_mut().unwrap().life_max_base = 500;
        app.mine_down = false;
        for _ in 0..31 {
            mana_tick(&mut app);
        }
        for _ in 0..8 {
            press(&mut app);
            mana_crystal_item_check(&mut app, true);
            app.mine_down = false;
            for _ in 0..31 {
                mana_tick(&mut app);
            }
        }
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 200);
        assert!(done(&app, "TOPPED_OFF"), "500/200 completes TOPPED_OFF");
    }

    /// The CCed head applies to the mana machine too (`:42598-42603`).
    #[test]
    fn w4_g88_cced_zeroes_the_mana_swing_and_refuses() {
        let mut app = mana_rig(3, 20);
        // See the life-crystal twin: `CCed` reads the `stoned` field
        // (`Player.cs:3364-3374`) armed by `UpdateBuffs` (`:10132-10135`).
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(156, 600); // Petrified
            p.stoned = true;
        }
        press(&mut app);
        assert!(!mana_crystal_item_check(&mut app, true));
        assert_eq!(app.swing, 0.0);
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 20);
        assert_eq!(app.inventory[app.selected].count, 3);
    }

    /// The permanent upgrades survive the session: the v7 SUPERSET
    /// sidecar carries both raised caps (the life crystal's +20 and the
    /// mana crystal's +20), and the loader's apply order (app/mod.rs)
    /// restores them before the hp clamp — the reloaded gates still fire.
    #[test]
    fn w4_g88_the_crystal_upgrades_round_trip_through_the_sidecar() {
        let mut app = rig(LIFE_CRYSTAL, 2, 100);
        press(&mut app);
        life_crystal_item_check(&mut app, true);
        let dir = crate::test_world_helpers::test_scratch("crystals-persist");
        let path = dir.join("crystal.trwld");
        let p = app.player.as_ref().unwrap();
        let inv: [(u16, u32); 50] =
            std::array::from_fn(|i| (app.inventory[i].kind, app.inventory[i].count));
        crate::persist::save(&path, p, inv, 0, [0; 3], &[0; 10], &[], 0).unwrap();
        let saved = crate::persist::load(&path).expect("the v7 superset sidecar");
        assert_eq!(saved.life_max, Some((120, 120)), "the permanent +20 saved");
        assert_eq!(saved.mana_max, Some((20, 20)), "the fresh mana pair saved");
        // p02510 c5119 — the REAL loader apply (`App::new` → the shared
        // `crate::app::apply_saved_permanent_maxima`): maxima first, THEN
        // the hp clamp, never a hand-rolled copy.
        let mut fresh = Player::spawn(&app.world);
        crate::app::apply_saved_permanent_maxima(&mut fresh, &saved);
        fresh.hp = saved.hp.clamp(0, fresh.max_hp.max(1));
        assert_eq!(fresh.life_max_base, 120);
        assert_eq!(fresh.mana_max_base, 20);
        // The reloaded gate still fires: 120 < 400.
        app.player = Some(fresh);
        app.swing = 0.0;
        app.item_time = 0.0;
        app.mine_down = false;
        for _ in 0..31 {
            tick(&mut app);
        }
        press(&mut app);
        assert!(life_crystal_item_check(&mut app, true));
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 140);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0592 — the C# start gate (`Player.cs:43143`) reads `releaseUseItem`
    /// (`:43239`), the previous tick's `!controlUseItem` latch: ONE released
    /// frame opens it (the old `press_edge` pair needed two), and
    /// `ItemCheck_OwnerOnlyCode`'s `!JustDroppedAnItem` head (`:43257`)
    /// refuses both the start and the grant on the drop tick.
    #[test]
    fn c0592_the_start_gate_reads_the_release_latch_and_the_drop_gate() {
        let mut app = rig(LIFE_CRYSTAL, 1, 100);
        app.mine_down = true;
        app.mine_released = true;
        assert!(
            life_crystal_item_check(&mut app, false),
            "one released frame (app.mine_released) starts the use"
        );
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 120);
        // Held button (releaseUseItem false) refuses even a stale edge.
        let mut app = rig(LIFE_CRYSTAL, 1, 100);
        app.mine_down = true;
        app.mine_released = false;
        assert!(!life_crystal_item_check(&mut app, true));
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 100);
        assert_eq!(app.inventory[app.selected].count, 1);
        // JustDroppedAnItem: no start, no swing, no grant, no consume.
        let mut app = rig(LIFE_CRYSTAL, 3, 100);
        app.player.as_mut().unwrap().just_dropped_an_item = true;
        press(&mut app);
        assert!(!life_crystal_item_check(&mut app, true));
        assert_eq!(app.swing, 0.0, "no swing on the drop tick");
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 100);
        assert_eq!(app.inventory[app.selected].count, 3);
    }

    /// c0592 — the last crystal's consume tail (`Player.cs:43691-43736`)
    /// keeps the 0-stack type through the swing with `itemTime = itemAnimation`
    /// (`:43732-43735`); `TurnToAir` runs at the `itemAnimation == 0` head
    /// (`:43234-43238`).
    #[test]
    fn c0592_last_crystal_keeps_the_zero_stack_through_the_swing() {
        let mut app = mana_rig(1, 20);
        press(&mut app);
        assert!(mana_crystal_item_check(&mut app, true));
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 40);
        assert_eq!(app.inventory[app.selected].kind, MANA_CRYSTAL, "type kept");
        assert_eq!(app.inventory[app.selected].count, 0, "last stack consumed");
        assert_eq!(
            ticks_of(app.item_time),
            ticks_of(app.swing),
            "itemTime = itemAnimation (`:43734`)"
        );
        assert_eq!(ticks_of(app.item_time), 29, "max - 1 after :43224");
        assert!(app.swing > 0.0, "still mid-swing");
        while app.swing > 0.0 {
            app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
            app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
            mana_crystal_item_check(&mut app, false);
        }
        assert_eq!(
            app.inventory[app.selected].kind, 0,
            "TurnToAir at the itemAnimation == 0 head (`:43234-43238`)"
        );
    }

    // ---- p02510 (c5119/c5117/c5118): the LIVE `update_editing` seam ----
    // The unit tests above call the machine directly; these drive the real
    // tick so a shadowing/duplicate owner of 29/109 (or a local timer fold
    // that drifts from `editing.rs`) turns them red.

    /// c5119 — the live seam reaches the life-crystal machine: grant, consume
    /// and the 30-tick cadence fire through `update_editing`, one per press.
    #[test]
    fn p02510_live_seam_life_crystal_grants_and_consumes_one() {
        let mut app = live_rig(LIFE_CRYSTAL, 3, 100);
        live_tick(&mut app); // idle: the release latch arms
        app.mine_down = true;
        live_tick(&mut app); // the press
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 120, "the live seam grants +20 (:45311)");
        assert_eq!(p.max_hp, 120, "statLifeMax2 += 20 (:45312)");
        assert_eq!(p.stat_life_max2, 120);
        assert_eq!(app.inventory[app.selected].count, 2, "one consumed");
        assert_eq!(ticks_of(app.item_time), 30, "ApplyItemTime(useTime 30)");
        assert_eq!(ticks_of(app.swing), 29, "max - 1 after :43224");
        // Holding the button: the press edge is spent, no second grant.
        for _ in 0..90 {
            live_tick(&mut app);
        }
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 120);
        assert_eq!(app.inventory[app.selected].count, 2);
    }

    /// c5119 — the mana crystal last stack through the live seam: the 0-stack
    /// slot keeps its type through the swing and TurnsToAir at the head once
    /// the animation expires (`Player.cs:43732-43735`, `:43234-43238`).
    #[test]
    fn p02510_live_seam_mana_crystal_last_stack_turns_to_air() {
        let mut app = live_rig(MANA_CRYSTAL, 1, 100);
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max_base = 20;
            p.mana_max = 20;
            p.mana = 0;
        }
        live_tick(&mut app);
        app.mine_down = true;
        live_tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana_max_base, 40, "the live seam grants +20 (:45279)");
        assert_eq!(p.mana_max, 40, "statManaMax2 += 20 (:45280)");
        assert_eq!(app.inventory[app.selected].count, 0, "last stack consumed");
        assert_eq!(app.inventory[app.selected].kind, MANA_CRYSTAL, "type kept");
        assert_eq!(ticks_of(app.swing), 29, "max - 1 after :43224");
        app.mine_down = false;
        for _ in 0..30 {
            live_tick(&mut app);
        }
        assert_eq!(
            app.inventory[app.selected].kind, 0,
            "TurnToAir at the itemAnimation == 0 head (`:43234-43238`)"
        );
    }

    /// c5117/c5118 — a residual itemTime is NOT cleared by the start
    /// (`StartActualUse`/`ApplyItemAnimation` never write it, `:43244-43246`
    /// only decrements): the swing starts, the grant waits for
    /// `ItemTimeIsZero` (`:45780`). A fresh itemTime 0 still grants on the
    /// press tick.
    #[test]
    fn p02510_residual_item_time_defers_the_grant_until_it_drains() {
        let mut app = live_rig(LIFE_CRYSTAL, 3, 100);
        live_tick(&mut app); // idle: the release latch arms
        app.item_time = 2.0 * ONE_TICK_SECS; // residual from a prior item
        app.mine_down = true;
        live_tick(&mut app); // head: 2 -> 1; start: swing 29, no grant
        assert_eq!(
            app.player.as_ref().unwrap().life_max_base, 100,
            "grant deferred while itemTime > 0"
        );
        assert_eq!(app.inventory[app.selected].count, 3, "nothing consumed yet");
        assert_eq!(ticks_of(app.item_time), 1, "residual left after the head -1");
        assert_eq!(ticks_of(app.swing), 29, "the swing still started");
        app.mine_down = false;
        live_tick(&mut app); // head: 1 -> 0; the per-tick arm grants
        assert_eq!(
            app.player.as_ref().unwrap().life_max_base, 120,
            "granted at ItemTimeIsZero inside the swing"
        );
        assert_eq!(app.inventory[app.selected].count, 2);
        // Fresh itemTime 0: the grant fires on the press tick itself.
        let mut app = live_rig(LIFE_CRYSTAL, 3, 100);
        live_tick(&mut app);
        app.mine_down = true;
        live_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 120);
        assert_eq!(app.inventory[app.selected].count, 2);
    }

    /// A05 C0744 — `Player.cs:43234-43238`: `item.TurnToAir()` clears the
    /// slot's `favorited` bit (`Item.cs:42076-42081`), so the port's
    /// positional `App.favorite_slots` entry must be dropped too.
    #[test]
    fn a5_c0744_crystal_turn_to_air_clears_favorite() {
        let mut app = mana_rig(1, 20);
        let selected = app.selected;
        app.favorite_slots.push(selected);
        press(&mut app);
        assert!(mana_crystal_item_check(&mut app, true));
        assert_eq!(app.inventory[app.selected].count, 0);
        while app.swing > 0.0 {
            app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
            app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
            mana_crystal_item_check(&mut app, false);
        }
        assert_eq!(app.inventory[app.selected].kind, 0, "TurnToAir ran");
        assert!(
            !app.favorite_slots.contains(&app.selected),
            "the emptied slot is no longer favorited"
        );
    }

    /// A05 C0745 — `Player.cs:43143`: the start gate includes
    /// `!HasBufferedChange` and reads `itemAnimation == 0` BEFORE the
    /// same-tick `itemAnimation--` (`:43224`); a buffered hotbar change or a
    /// head swing that just expired refuses the start for both crystals.
    #[test]
    fn a5_c0745_crystal_start_refuses_buffered_change_and_head_swing() {
        let mut app = rig(LIFE_CRYSTAL, 3, 100);
        app.selection.buffered = 0;
        press(&mut app);
        assert!(
            !life_crystal_item_check(&mut app, true),
            "buffered hotbar change blocks the start"
        );
        assert_eq!(app.swing, 0.0);
        assert_eq!(app.inventory[app.selected].count, 3);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 100);
        app.selection.buffered = -1;
        assert!(
            !life_crystal_item_check_at_head(&mut app, true, true),
            "last animation tick sees itemAnimation == 1 before :43224"
        );
        assert_eq!(app.swing, 0.0);
        assert_eq!(app.inventory[app.selected].count, 3);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 100);
        assert!(life_crystal_item_check_at_head(&mut app, true, false));
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 120);
        // Mana crystal twin.
        let mut app = mana_rig(3, 20);
        app.selection.buffered = 0;
        press(&mut app);
        assert!(!mana_crystal_item_check(&mut app, true));
        assert_eq!(app.swing, 0.0);
        assert_eq!(app.inventory[app.selected].count, 3);
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 20);
        app.selection.buffered = -1;
        assert!(!mana_crystal_item_check_at_head(&mut app, true, true));
        assert_eq!(app.inventory[app.selected].count, 3);
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 20);
        assert!(mana_crystal_item_check_at_head(&mut app, true, false));
        assert_eq!(app.player.as_ref().unwrap().mana_max_base, 40);
    }
}

