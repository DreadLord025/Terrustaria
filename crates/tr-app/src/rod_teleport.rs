//! The Rod of Discord 1326 / Rod of Harmony 5335 use path —
//! `Player.ItemCheck_UseTeleportRod` (`Player.cs:45950-46008`, called from
//! `ItemCheck_OwnerOnlyCode` `:44007`). W4-g89f.
//!
//! ## The machine (one function, two kinds)
//!
//! The gate (`:45952`): `myPlayer == whoAmI && (type == 1326 || 5335) &&
//! itemAnimation > 0 && ItemTimeIsZero` — the mid-swing action tick, the
//! boss-spawner/recall convention (the use START ran on the press edge;
//! `StartActualUse` leaves `itemTime` at 0, so the first action tick IS the
//! press tick). Then:
//!
//! 1. `ApplyItemTime(sItem)` (`:45956`) — the 20-tick cadence re-arm
//!    (`Item.cs:13833-13841`/`:35774-35781` — both rows useTime 20 ==
//!    useAnimation 20).
//! 2. The aim point (`:45957-45967`): `(mouseX + screenPosition.X,
//!    mouseY + screenPosition.Y - height)` (the `gravDir == 1` arm — the
//!    port keeps gravDir 1, `player.rs:4802`), then `X -= width / 2`.
//!    `Main.mouseX`/`mouseY` are the `RenderZoom`-scaled cursor
//!    (`PlayerInput.SetZoom_MouseInWorld`, `PlayerInput.cs:2563-2573`), so
//!    the port's world point is `App::mouse_world` (`render_zoom`), not
//!    the bare `zoom`.
//! 3. `LimitPointToPlayerReachableArea` (`:45968` → `:45919-45948`) — the
//!    shared `editing.rs` clamp (the 1920x1200 view box).
//! 4. The bounds flag (`:45969`): the point inside the 50-px world inset.
//! 5. `Collision.AnyWallOfTypeOnLine(playerCell, aimCell + (w/2, h/2),
//!    350)` (`:45970-45975`) — the Lihzahrd temple wall blocks the line.
//! 6. The refusal (`:45976-45985`): out of bounds, OR the aim cell is
//!    wall 87 (temple brick) with `!downedPlantBoss && (remixWorld ||
//!    below worldSurface)`, OR `SolidCollision(point, width, height)`.
//!    A refusal keeps the cadence armed (step 1 already ran) — the C#
//!    returns without teleporting, the swing continues.
//! 7. `Teleport(point, 1)` (`:45986`) — the style-1 teleport: the port's
//!    `queue_teleport_effect` + `main_dust::player_teleport` replay
//!    (hooks/vanity/shimmer strip + position + fallStart + oldPosition,
//!    `Player.cs:37761-37843` subset) with the style-1 camera lerp
//!    (`:37806-37810` — `lerpSpeedupDelay = 10`). The `SendData(65)` sync
//!    (`:45987`) has no single-player port.
//! 8. **The 5335 difference** (`:45988-45991`): `if (sItem.type != 1326)
//!    return;` — the Rod of Harmony (the shimmered rod, shimmer table
//!    1326→5335) SKIPS the whole chaos-state block. No self-damage, no
//!    Chaos State buff. That is the item's entire reason to exist.
//! 9. The 1326 chaos-state block (`:45992-46007`): while buff 88 is up,
//!    `statLife -= statLifeMax2 / 7` (INTEGER division on the effective
//!    `stat_life_max2`); the death reason is `ByOther(13)` or — on
//!    `Main.rand.Next(2) == 0` — `ByOther(Male ? 14 : 15)` (`p.male()`,
//!    the Male/Female rows). At `statLife <= 0` → `KillMe(reason, 1.0, 0)`
//!    (the port's `dot_death` booking + the npcs-pass death drain, the
//!    DoT convention). Then `lifeRegenCount = 0; lifeRegenTime = 0`
//!    (`:46004-46005` — runs even when the damage did not kill).
//! 10. `AddBuff(88, 360)` (`:46007`) — the 6-second Chaos State debuff,
//!     EVERY 1326 teleport (the first one arms it; the next one inside
//!     the window pays the life tax).
//!
//! ## Scope / deviations (ANALYSIS "W4-g89f")
//!
//! * The `Main.TeleportEffect` dust/sound bursts (`Player.cs:37791`/`:37836`)
//!   run through the union replay (`main_dust::player_teleport` →
//!   `teleport_dust::teleport_effect`; the `0 | 1` shape: Item8 cue +
//!   type-164 dust). W4-g89j GAP-7 (research/145 §2a): `rod_teleport`
//!   queues the Entry/Exit pair (`Player::queue_teleport_effect`) and
//!   drains it here on the `UpdatePlayers` stream — the editing tail,
//!   BETWEEN the teleport leg (`:45986`) and the chaos block (`:45992`) —
//!   so the C# stream order (Entry dust → Exit dust → `Next(2)`,
//!   `:37791`/`:37836` before `:45996`) holds. The replay owns the move
//!   core, the style-1 camera transition (`:37806-37810`) and the grants
//!   (`:37837-37838`); the rod runs no inline camera/move.
//! * `Teleport`'s unported tails (`teleport_style`'s own doc): the
//!   funkytown/environment-immunity timers, the pressure-plate scans,
//!   the spectating reset, the unbreakable-wall scan, the shadows.
//! * The chaos-state read is the buff-88 slot scan (`buffs.find_buff_index`)
//!   — the port's `DebuffEffects.chaos_state` table row exists
//!   (`buff_effects.rs:46`) but has no live wiring; the slot scan is the
//!   canonical `Player.chaosState` equivalent (`Player.cs:10165-10168`
//!   sets it from the buff every tick).
//! * W4-g89g chaos-state CONSUMER census (C# `chaosState` has exactly four
//!   sites: the field `Player.cs:1970`, the buff-88 latch `:10165-10168`,
//!   the `ResetEffects` clear `:18543`, and this rod block `:45992` — no
//!   other reader). There is NO chaos-specific UI/draw: buff 88 rides the
//!   generic buff-icon loop (`Main.cs:44347-44361`; the port's
//!   `ui/resources.rs::draw_buffs` + `Buff_88.xnb` + the
//!   `(88, "ChaosState")` lang row), `Main.debuff[88] = true`
//!   (`Main.cs:9181`) makes the right-click cancel a no-op
//!   (`TryRemovingBuff`'s `!Main.debuff[b]` gate, `Main.cs:44518` — the
//!   port's `Player::try_removing_buff` + `buffs::DEBUFF_IDS`), and 88 is
//!   NOT in `BuffID.Sets.NurseCannotRemoveDebuff` (`BuffID.cs:32` — the
//!   port's `buffs::NURSE_CANNOT_REMOVE_DEBUFF`), so the Nurse heals it
//!   away and it counts in `GetNurseHealCost` (`Main.cs:41122-41128`; the
//!   port's `remountable_debuff_count` / `clear_nurse_removable_debuffs`,
//!   C# heal clear `:41199-41207`).
//!   The `ResetEffects` clear is observation-free in the port: the latch
//!   re-derives from the buff slots every tick, so a per-tick bool would
//!   read the same value the slot scan reads here.
//! * RNG: the ONE `Main.rand.Next(2)` draw (`:45996`) rides the
//!   `UpdatePlayers` stream (ItemCheck runs under the `Main.cs:18034` swap)
//!   and fires ONLY when the chaos damage lands (buff 88 up), AFTER the
//!   Entry/Exit `TeleportEffect` dust draws (W4-g89j GAP-7).

use glam::Vec2;
use tr_core::TILE_PX;

use crate::app::App;
use crate::player::Player;
use crate::registry;
use crate::regen::DotDeath;

/// `ItemID.RodofDiscord` 1326 (`ItemID.cs:4196`) / `RodOfHarmony` 5335
/// (`ItemID.cs:12214`) — the `Player.cs:45952` pair.
pub(crate) const ROD_OF_DISCORD: u16 = 1326;
pub(crate) const ROD_OF_HARMONY: u16 = 5335;

/// One 60 Hz tick in seconds — the fixed step the item timers pace against.
const ONE_TICK_SECS: f32 = 1.0 / 60.0;

/// The C# INTEGER tick comparisons out of the port's per-frame seconds
/// timers — the `editing.rs::ticks_of` convention.
fn ticks_of(secs: f32) -> i32 {
    (secs * 60.0).round() as i32
}

/// Whether the held kind rides the teleport-rod arm.
pub(crate) fn is_teleport_rod(kind: u16) -> bool {
    kind == ROD_OF_DISCORD || kind == ROD_OF_HARMONY
}

/// The held item's PREFIXED `useTime` in seconds (`ApplyItemTime` →
/// `SetItemTime(sItem.useTime)`, `Player.cs:4404-4407`) — the
/// `recall_teleport::use_time_secs` convention.
fn use_time_secs(held: crate::item::ItemSlot) -> f32 {
    crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map(|s| s.use_time as f32 * ONE_TICK_SECS)
        .filter(|t| *t > 0.0)
        .unwrap_or_else(|| {
            registry::get(held.kind)
                .map(|d| d.use_time as f32 * ONE_TICK_SECS)
                .filter(|t| *t > 0.0)
                .unwrap_or_else(|| crate::item::use_animation_secs_of(held.kind, held.prefix))
        })
}

/// The style-1 teleport leg (`Player.Teleport(point, 1)`,
/// `Player.cs:37761-37843`): queues the Entry/Exit pair and replays it on
/// the `UpdatePlayers` stream — `main_dust::player_teleport` owns the move
/// core, the style-1 camera transition (`:37806-37810` —
/// `lerpSpeedupDelay = 10`) and the grants (`:37837-37838`). The drain runs
/// HERE (inside the editing tail) so the Entry/Exit `TeleportEffect` dust
/// draws (`:37791`/`:37836`) fire BEFORE the chaos `Next(2)` (`:45996`) —
/// the C# stream order (W4-g89j GAP-7, research/145 §2a). No inline move
/// core (the replay runs it once) and no inline camera.
fn rod_teleport(app: &mut App, point: Vec2) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    // `:45986` Teleport(point, 1) — queue the Entry/Exit pair ONLY.
    p.queue_teleport_effect(point.x, point.y, 1, 0);
    // Drain on `UpdatePlayers` between the teleport leg (`:45986`) and the
    // chaos block (`:45992`): the C# `TeleportEffect` draws ride
    // `Main.rand` (`Main.cs:18034` swap) AHEAD of `Main.rand.Next(2)`.
    if let Some((ox, oy, nx, ny, style, e2, ei, mult)) =
        app.player.as_mut().and_then(|p| p.take_teleport_effect())
    {
        crate::main_dust::player_teleport(
            app,
            crate::main_dust::PlayerTeleportReq {
                old_x: ox,
                old_y: oy,
                new_x: nx,
                new_y: ny,
                style,
                extra_info2: e2,
                extra_info: ei,
                mult,
                key: crate::app::RngKey::UpdatePlayers,
            },
        );
    }
}

/// The 1326 chaos-state block (`Player.cs:45992-46007`): the life tax,
/// the death-reason roll, the regen reset. Runs AFTER the teleport, only
/// for the Rod of Discord (the 5335 arm returned at `:45988-45991`).
fn chaos_state_tax(app: &mut App) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    // `this.chaosState` — the buff-88 latch (`Player.cs:10165-10168`).
    if p.buffs.find_buff_index(88).is_some() {
        // `:45994`: `statLife -= statLifeMax2 / 7` — INTEGER division on the
        // EFFECTIVE max `stat_life_max2` (rebased to `max_hp` in ResetEffects,
        // raised by Lifeforce etc.), not the base `max_hp`. The C# statLife
        // can go negative; the port's collapsed hp lane floors at 0 (the
        // `hurt_inner` convention) — the `<= 0` death test below reads the
        // same outcome.
        p.hp = (p.hp - p.stat_life_max2 / 7).max(0);
        // `:45995-45999`: the reason is ByOther(13), or on Next(2)==0 the
        // gendered ByOther(Male ? 14 : 15) — the draw runs UNCONDITIONALLY
        // inside the chaos block (before the death test). It rides
        // UpdatePlayers (the module doc).
        let gendered = {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            rng.next_max(2) == 0
        };
        let reason = if gendered {
            if p.male() {
                DotDeath::TeleportGendered
            } else {
                DotDeath::TeleportGenderedFemale
            }
        } else {
            DotDeath::Teleport
        };
        // `:46000-46003`: `statLife <= 0` → KillMe. The port books the
        // reason; the npcs-pass drain (`world_sim/npcs.rs:6464`) runs the
        // drops + start_death when hp <= 0 (the DoT convention).
        if p.hp <= 0 {
            p.dot_death = Some(reason);
        }
        // `:46004-46005`: the regen reset runs even when the tax did not
        // kill (and even when it did — the C# writes both unconditionally).
        p.regen.life_regen_count = 0;
        p.regen.life_regen_time = 0.0;
    }
    // `:46007`: AddBuff(88, 360) — EVERY 1326 teleport arms the window.
    p.buffs.add_buff(88, 360);
}

/// The per-tick arm body (`Player.cs:45952-46007`), run while the swing is
/// live. The gate is `itemAnimation > 0 && ItemTimeIsZero` — the action
/// tick. A REFUSED aim (bounds/temple/solid) keeps the cadence armed and
/// the swing running (the C# returns after ApplyItemTime, no teleport).
fn run_rod_arm(app: &mut App, held: crate::item::ItemSlot) {
    if ticks_of(app.swing) <= 0 || ticks_of(app.item_time) != 0 {
        return;
    }
    // `:45956` ApplyItemTime — runs BEFORE the aim gates (a refusal still
    // pays the cadence).
    app.item_time = use_time_secs(held);
    app.item_time_max = app.item_time;
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `:45957-45967` — the aim point. `Main.mouseX`/`mouseY` are the
    // `RenderZoom`-scaled cursor (`Main.mouseX + Main.screenPosition.X`,
    // `:45958`; `PlayerInput.SetZoom_MouseInWorld`, `PlayerInput.cs:2563-
    // 2573`), so the world point is `App::mouse_world` (`render_zoom`,
    // ForcedMinimumZoom > 1 on screens above 1920x1200 — not bare `zoom`);
    // the gravDir-1 arm subtracts the player height (`:45961`), then
    // X -= width/2 (`:45967`).
    let (sw, sh) = app.screen_size();
    let mouse_world = app.mouse_world(Vec2::new(sw, sh));
    let mut point = Vec2::new(
        mouse_world.x - (p.width as i32 / 2) as f32,
        mouse_world.y - p.height,
    );
    // `:45968` LimitPointToPlayerReachableArea — the shared clamp.
    let center = Vec2::from(p.center());
    point = crate::world_sim::editing::limit_point_to_player_reachable_area(
        center, point, &app.world,
    );
    // `:45969` — the 50-px world-inset bounds flag.
    let mut flag = point.x > 50.0
        && point.x < (app.world.width as f32 * TILE_PX - 50.0)
        && point.y > 50.0
        && point.y < (app.world.height as f32 * TILE_PX - 50.0);
    // `:45970-45975` — the temple-wall line scan (wall 350).
    let (pcx, pcy) = p.center();
    let from = ((pcx / TILE_PX) as i32, (pcy / TILE_PX) as i32);
    let to = (
        ((point.x + (p.width as i32 / 2) as f32) / TILE_PX) as i32,
        ((point.y + (p.height as i32 / 2) as f32) / TILE_PX) as i32,
    );
    if crate::collision::any_wall_of_type_on_line(&app.world, from.0, from.1, to.0, to.1, 350) {
        flag = false;
    }
    if !flag {
        return;
    }
    // `:45980-45985` — the aim-cell temple gate + the solid refusal.
    let num = (point.x / TILE_PX) as i32;
    let num2 = (point.y / TILE_PX) as i32;
    let remix = app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let temple_wall = app
        .world
        .tile(num, num2)
        .is_some_and(|t| t.wall == 87);
    if (temple_wall
        && !app.world.downed_plant_boss
        && (remix || num2 as f64 > app.world.world_surface))
        || Player::solid_collision(&app.world, point.x, point.y, p.width, p.height)
    {
        return;
    }
    // `:45986` Teleport(point, 1). (`:45987` SendData(65) — A09-0029.)
    // Queues + drains the Entry/Exit pair on UpdatePlayers inside the
    // editing tail — BEFORE the chaos `Next(2)` below (W4-g89j GAP-7);
    // both rods' dust drains (the 5335 early return is after the drain).
    rod_teleport(app, point);
    // `:45987` — `NetMessage.SendData(65, -1, -1, null, 0, whoAmI, point.X,
    // point.Y, 1)`: the client sends it to the host, the host broadcasts it
    // to its clients, SP is a no-op (`NetMessage.SendData`'s netMode dispatch).
    app.send_player_teleport_65(point.x, point.y, 1, 0, None);
    // `:45988-45991` — the Rod of Harmony skips the chaos block entirely.
    if held.kind != ROD_OF_DISCORD {
        return;
    }
    chaos_state_tax(app);
}

/// The rod `ItemCheck` machine, called once per tick from `update_editing`
/// (the recall/boss-spawner position — after the swing/item-time decay,
/// before the cursor gates; the C# arm runs in `ItemCheck_OwnerOnlyCode`
/// regardless of the cursor). `press_edge` is the caller's true
/// previous-frame pair. Returns true when it STARTED a use this tick.
///
/// The start gate is the C#'s `controlUseItem && releaseUseItem &&
/// itemAnimation == 0` press edge (`Player.cs:43143`); both rods are
/// `autoReuse: false` (`Item.cs:13833-13841`/`:35774-35781`). The per-tick
/// arm runs whenever the swing is live, even with the button released (the
/// C# gate is `itemAnimation > 0 && ItemTimeIsZero` only).
pub(crate) fn rod_item_check(app: &mut App, press_edge: bool) -> bool {
    let held = app.inventory[app.selected];
    if held.count == 0 || !is_teleport_rod(held.kind) {
        return false;
    }
    // The dead player runs UpdateDead instead of ItemCheck; CCed zeroes
    // the animation (`:43003-43008`) — the recall machine's gate.
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        return false;
    }
    if ticks_of(app.swing) > 0 {
        run_rod_arm(app, held);
        return false;
    }
    // A10-0004 / A10-0023 / `TriggersSet.cs:837-843`: `controlUseItem` is
    // cleared by `Main.blockMouse` and `p.mouseInterface` (hovered
    // hotbar/HUD/chat), never by `playerInventory` itself (`Player.cs:43143`
    // has no inventory term either), so the press start reads only those
    // gates — an open inventory with the pointer off its panels still starts.
    if app.mine_down
        && !app.mouse_interface_now()
        && !app.block_mouse
        && press_edge
    {
        // `ItemCheck_StartActualUse` → ApplyItemAnimation (`:52404`): the
        // swing lasts useAnimation (20 ticks, no melee/summon scaling —
        // the rows are class None); the Item8 UseSound plays at the start.
        // A10-0030: the same ItemCheck's `itemAnimation--` (`:43224`) leaves
        // max - 1 on the press tick (the `start_use_timers` /
        // `recall_item_check` fold); `attackCD = 0` (`:52402`), not a
        // swing-length lock — the last-animation-tick refusal is the
        // `pendingItemReuse` latch (`:43229-43232`, A10-0062).
        app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
        app.swing = (app.swing_max - ONE_TICK_SECS).max(0.0);
        crate::world_sim::editing::start_swing_extras(app, held.kind);
        app.attack_cd = 0.0;
        // A10-0066: `ItemCheck_StartActualUse` (`:52381-52423`) never writes
        // `itemTime`; a residual timer keeps decrementing (`:43244-43246`)
        // and `ItemCheck_UseTeleportRod` (`:45952`) gates on
        // `ItemTimeIsZero` — `run_rod_arm` waits for the residual to drain.
        run_rod_arm(app, held);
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
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::World;

    /// A 512×512 open-air world (a dirt floor at y=120 far below the aim),
    /// the player parked at (60, 100) tiles, the camera on the player.
    /// The size matters: the reachable-area clamp's 1920x1200 box needs a
    /// play area larger than the view (the i23 small-world hang-off).
    fn rig(kind: u16) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("rod".into(), 512, 512);
        for x in 0..512 {
            let i = w.index(x, 120);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        // The witness's temple gate reads the player BELOW the surface
        // (`:45982`); pin the surface above the aim row (the fixture's
        // documented 50).
        w.world_surface = 50.0;
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 60.0 * TILE_PX;
        p.y = 100.0 * TILE_PX;
        app.player = Some(p);
        app.camera = Vec2::new(60.0 * TILE_PX, 100.0 * TILE_PX);
        // The cursor at the screen centre → the aim is the player's own
        // cell column, one height above (open air — no solid refusal).
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5, sh * 0.5);
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind,
            name: registry::name(kind),
            count: 1,
            prefix: 0,
        };
        app
    }

    fn press(app: &mut App) {
        app.mine_prev_down = false;
        app.mine_released = true;
        app.mine_down = true;
    }

    /// W4-g89f — the 5335 Rod of Harmony teleports to the aim and NEVER
    /// arms Chaos State (`Player.cs:45988-45991` — the `type != 1326`
    /// early return). The stack is NOT consumed (both rows
    /// `consumable: false`, `Item.cs:13833-13841`/`:35774-35781`).
    #[test]
    fn w4_g89f_the_harmony_rod_teleports_without_chaos_state() {
        let mut app = rig(ROD_OF_HARMONY);
        let (old_x, old_y) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        press(&mut app);
        assert!(rod_item_check(&mut app, true), "the press started the use");
        let p = app.player.as_ref().unwrap();
        // The aim: cursor at the player centre, minus (width/2, height).
        assert_eq!(p.x, old_x - p.width / 2.0, "the teleport landed (`:45986`)");
        assert_eq!(p.y, old_y - p.height, "the gravDir-1 aim (`:45961`)");
        assert!(
            p.buffs.find_buff_index(88).is_none(),
            "the harmony rod NEVER arms Chaos State (`:45988-45991`)"
        );
        assert_eq!(app.inventory[app.selected].count, 1, "the rod is not consumable");
        assert_eq!(
            ticks_of(app.item_time),
            20,
            "ApplyItemTime re-armed the 20-tick cadence (`:45956`)"
        );
        // A second harmony teleport inside the (absent) window: still no
        // buff, no tax — the arm is pure mobility.
        app.swing = 0.0;
        app.item_time = 0.0;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert!(p.buffs.find_buff_index(88).is_none());
        assert_eq!(p.hp, p.max_hp, "no life tax ever");
    }

    /// W4-g89f — the 1326 Rod of Discord: the FIRST teleport arms buff 88
    /// for 360 ticks (`:46007`) with no tax (the buff was not up at the
    /// read); the SECOND inside the window pays `statLifeMax2 / 7`
    /// (`:45994`, INTEGER division) and resets the regen ramp
    /// (`:46004-46005`).
    #[test]
    fn w4_g89f_the_discord_rod_arms_chaos_state_then_taxes_life() {
        let mut app = rig(ROD_OF_DISCORD);
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(88).expect("the first teleport arms 88");
        assert_eq!(p.buffs.buff_time[slot], 360, "the 6-second window (`:46007`)");
        assert_eq!(p.hp, p.max_hp, "the first teleport pays no tax");
        // The second teleport inside the window: the life tax.
        app.swing = 0.0;
        app.item_time = 0.0;
        let max_hp = app.player.as_ref().unwrap().stat_life_max2;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, max_hp - max_hp / 7, "the INTEGER-division tax (`:45994`)");
        assert_eq!(p.regen.life_regen_count, 0, "the regen reset (`:46004`)");
        assert_eq!(p.regen.life_regen_time, 0.0, "(`:46005`)");
        assert!(p.buffs.find_buff_index(88).is_some(), "the window re-arms");
    }

    /// Replays one style-1 `Main.TeleportEffect` leg on `rng`: the Item8
    /// cue's case-2 pitch draw (`Item8` = `SOUND_STYLES[133]`, `sound_id 2`,
    /// `style 8` → the `_` arm `rng(-6, 7)`, `sound.rs:288`/`:420`; audible
    /// at the rig's listener, distance < 2500), then `count` type-164 dust —
    /// each the `Dust.NewDust` default block (`Dust.cs:177-197`: x, y, vx,
    /// vy, frame row `Next(3)`, scale — 6 draws) + the `Main.cs:13534`
    /// `Next(20, 70)` scale roll (`teleport_dust.rs:123`).
    fn replay_style1_leg_draws(rng: &mut tr_core::UnifiedRandom, count: i32) {
        let _ = rng.next_range(-6, 7); // the Item8 cue pitch
        for _ in 0..count {
            let _ = rng.next_max(16); // `Next(width - 4)`, width 20
            let _ = rng.next_max(38); // `Next(height - 4)`, height 42
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_max(3);
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_range(20, 70);
        }
    }

    /// W4-g89f — the chaos tax KILLS at low life (`:46000-46003`): the
    /// reason books into `dot_death` (the npcs-pass drain runs KillMe),
    /// the regen reset still lands (`:46004-46005`), and the buff re-arms.
    /// W4-g89j GAP-7 (research/145 §2a) — the witness pins the C# stream
    /// order on UpdatePlayers: the fresh start's UseSound pitch, then the
    /// Entry dust + Exit dust (`Player.cs:37791`/`:37836`, inside
    /// `Teleport` at `:45986`), THEN the chaos `Next(2)` (`:45996`) — the
    /// death reason reads the post-dust roll.
    #[test]
    fn w4_g89f_the_chaos_tax_books_the_teleport_death_at_low_life() {
        let mut app = rig(ROD_OF_DISCORD);
        // Arm the window, then drop life below one tax.
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let max_hp = app.player.as_ref().unwrap().max_hp;
        app.player.as_mut().unwrap().hp = max_hp / 7; // one tax kills
        app.swing = 0.0;
        app.item_time = 0.0;
        let mut witness = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 0, "the tax zeroed the life (`:45994`)");
        assert!(p.dot_death.is_some(), "the death reason booked (`:46000-46003`)");
        assert!(matches!(
            p.dot_death,
            Some(DotDeath::Teleport)
                | Some(DotDeath::TeleportGendered)
                | Some(DotDeath::TeleportGenderedFemale)
        ));
        assert_eq!(p.regen.life_regen_count, 0, "the reset still lands");
        // The fresh start plays the rod's `UseSound` first (`Item8`'s case-2
        // default pitch draw `Next(-6, 7)` on UpdatePlayers), then GAP-7:
        // Entry dust → Exit dust (`Teleport` at `:45986`), then the chaos
        // reason roll `Next(2)` (`:45996`) — NOT the old roll-before-dust
        // order. The first teleport's replay granted `teleport_time = 1.0`,
        // so the `:37789` mult clamps to 0.01: `count = ((20*42/5)*0.01)
        // as i32 = 1` type-164 dust per leg.
        let (w, h) = {
            let p = app.player.as_ref().unwrap();
            (p.width as i32, p.height as i32)
        };
        let mult = (1.0 - 1.0_f32 * 0.99).clamp(0.01, 1.0);
        let count = ((w * h / 5) as f32 * mult) as i32;
        assert_eq!(count, 1, "the clamped 0.01 mult leaves one dust per leg");
        let _ = witness.next_range(-6, 7); // the UseSound pitch
        for _leg in 0..2 {
            replay_style1_leg_draws(&mut witness, count);
        }
        let roll = witness.next_max(2);
        let expected = if roll == 0 {
            if p.male() {
                DotDeath::TeleportGendered
            } else {
                DotDeath::TeleportGenderedFemale
            }
        } else {
            DotDeath::Teleport
        };
        assert_eq!(
            p.dot_death,
            Some(expected),
            "the reason reads the post-dust Next(2) (`:45996-45999`)"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            witness,
            "Entry dust + Exit dust AHEAD of the one Next(2) — GAP-7 closed"
        );
    }

    /// c21108 — the chaos tax is `statLifeMax2 / 7` (`Player.cs:45994`), the
    /// EFFECTIVE max (`stat_life_max2`, Lifeforce etc.), not the base `max_hp`.
    #[test]
    fn chaos_state_tax_uses_effective_stat_life_max2() {
        let mut app = rig(ROD_OF_DISCORD);
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(88, 360);
            p.max_hp = 500;
            p.stat_life_max2 = 600; // e.g. Lifeforce +100
            p.hp = 600;
        }
        chaos_state_tax(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            p.hp,
            600 - 600 / 7,
            "the INTEGER tax is stat_life_max2 / 7, not max_hp / 7"
        );
    }

    /// c21109 — on `Next(2) == 0` the reason is `ByOther(Male ? 14 : 15)`
    /// (`Player.cs:45998`): the female skin variants book
    /// `DeathText.Teleport_2_Female`.
    #[test]
    fn chaos_state_death_reason_follows_player_gender() {
        for (variant, male) in [(0u8, true), (6u8, false)] {
            let mut app = rig(ROD_OF_DISCORD);
            {
                let p = app.player.as_mut().unwrap();
                p.skin_variant = variant;
                p.buffs.add_buff(88, 360);
                p.hp = 1; // one tax (100 / 7 = 14) kills
            }
            let mut witness = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
            chaos_state_tax(&mut app);
            let roll = witness.next_max(2);
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.male(), male, "skin variant {variant}");
            let expected = if roll == 0 {
                if male {
                    DotDeath::TeleportGendered
                } else {
                    DotDeath::TeleportGenderedFemale
                }
            } else {
                DotDeath::Teleport
            };
            assert_eq!(p.dot_death, Some(expected), "skin variant {variant}");
        }
        assert_eq!(
            crate::death::death_text_key(DotDeath::TeleportGenderedFemale),
            ("DeathText.Teleport_2_Female", 1),
            "ByOther(15)"
        );
    }

    /// c21110 — `width / 2` and `height / 2` are INTEGER halves in C#
    /// (`Player.cs:45967`, `:45971`): an odd width truncates before the
    /// float math.
    #[test]
    fn rod_aim_uses_integer_half_width() {
        let mut app = rig(ROD_OF_HARMONY);
        let (sw, sh) = app.screen_size();
        let mouse_world = app.mouse_world(Vec2::new(sw, sh));
        app.player.as_mut().unwrap().width = 21.0;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            p.x,
            mouse_world.x - 10.0,
            "width / 2 is int division (`:45967`)"
        );
    }

    /// W4-g89j — GAP-7 (research/145 §2a): the rod fires in `update_editing`
    /// (AFTER `players_phase`), so the queued Entry/Exit pair must drain in
    /// the editing tail on `UpdatePlayers` — not at the projectiles pass
    /// tail (which would swap the dust behind the chaos roll and use the
    /// wrong stream). The replay owns the move core, the style-1 camera
    /// transition (`:37806-37810`, delay 10) and the grants (`:37837-37838`).
    #[test]
    fn w4_g89j_the_rod_drains_the_teleport_effect_pair_in_the_editing_tail() {
        let mut app = rig(ROD_OF_DISCORD);
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        // (a) The drain consumed the pair THIS tick: nothing is left for
        // the projectiles pass-tail drain (no double fire / no late replay).
        assert!(
            app.player.as_mut().unwrap().take_teleport_effect().is_none(),
            "the Entry/Exit pair drained in the editing tail"
        );
        // Style 1's camera transition is replay-owned (`:37806-37810`):
        // set ONCE, `lerpSpeedupDelay = 10`.
        assert_eq!(app.camera_state.camera_lerp, 0.1);
        assert_eq!(app.camera_state.camera_lerp_time_toggle, 10);
        // The replay owns the move + the grants (`:37837-37838`).
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.teleport_time, 1.0, "the replay granted teleportTime = 1");
        assert_eq!(p.teleport_style_id, 1, "the replay granted teleportStyle = 1");
        // Entry + Exit dust landed this tick: 20*42/5 = 168 per leg at
        // mult 1 (teleport_time was 0 at the queue).
        let live = app.dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(live, 336, "Entry + Exit dust (168 + 168) drained now");
    }

    /// W4-g89f — the temple-wall line scan refuses the teleport
    /// (`:45972-45975` — wall 350 on the line), but the cadence stays
    /// armed (`ApplyItemTime` ran at `:45956` BEFORE the gates). The
    /// player does not move.
    #[test]
    fn w4_g89f_the_temple_wall_line_refuses_but_pays_the_cadence() {
        let mut app = rig(ROD_OF_HARMONY);
        // A wall-350 column between the player and the aim cell.
        let i = app.world.index(60, 99);
        app.world.tiles[i].wall = 350;
        let (old_x, old_y) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        press(&mut app);
        assert!(rod_item_check(&mut app, true), "the use started");
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (old_x, old_y), "the wall refused the teleport");
        assert_eq!(ticks_of(app.item_time), 20, "the cadence still armed (`:45956`)");
    }

    /// W4-g89f — the solid-collision refusal (`:45982`): an aim inside a
    /// solid block refuses; the aim-cell temple gate (`:45982` wall 87 +
    /// !downedPlantBoss + below surface) refuses too.
    #[test]
    fn w4_g89f_solid_and_temple_aims_refuse() {
        let mut app = rig(ROD_OF_HARMONY);
        // Fill the aim cell (60, 99) solid — the aim box overlaps it.
        let i = app.world.index(60, 99);
        app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let (old_x, old_y) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (old_x, old_y), "SolidCollision refused (`:45982`)");
        // Clear the solid, set the temple wall 87 instead — below the
        // surface (world_surface = 50), PlantBoss not downed → refused. The
        // gate reads `(int)(point / 16)` of the aim point `(950, 1558)` —
        // tile (59, 97), not the player's own (60, 99). The solid cell is
        // cleared with it so the downed-boss arm below is not re-blocked.
        app.world.tiles[i] = Tile::default();
        let ai = app.world.index(59, 97);
        app.world.tiles[ai] = Tile { wall: 87, ..Default::default() };
        app.swing = 0.0;
        app.item_time = 0.0;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (old_x, old_y), "the temple gate refused (`:45982`)");
        // DownedPlantBoss opens the temple.
        app.world.downed_plant_boss = true;
        app.swing = 0.0;
        app.item_time = 0.0;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_ne!((p.x, p.y), (old_x, old_y), "the downed boss opens the temple");
    }

    /// W4-g89g — the chaos-state CONSUMER census, pinned: buff 88 is a
    /// debuff (`Main.debuff[88] = true`, `Main.cs:9181`), so the buff-icon
    /// right-click cancel is a NO-OP (`TryRemovingBuff`'s `!Main.debuff[b]`
    /// gate, `Main.cs:44518` — the port's `Player::try_removing_buff`), and
    /// 88 is NOT in `NurseCannotRemoveDebuff` (`BuffID.cs:32`'s
    /// CreateBoolSet), so it counts in `GetNurseHealCost` (`Main.cs:41122-
    /// 41128`) and clears at the Nurse heal (`:41199-41207`). The C#
    /// `chaosState` bool has no other consumer (`Player.cs:1970`/`:10167`/
    /// `:18543`/`:45992` — the rod block is the ONLY reader); there is no
    /// chaos-specific draw.
    #[test]
    fn w4_g89g_the_chaos_state_buff_is_nurse_removable_but_not_cancel_clickable() {
        let mut app = rig(ROD_OF_DISCORD);
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_mut().unwrap();
        let slot = p.buffs.find_buff_index(88).expect("the rod armed 88");
        // The debuff table refuses the right-click cancel (`Main.cs:9181`
        // + `:44518` — the port's `try_removing_buff` returns false and
        // leaves the slot alone).
        assert!(crate::buffs::is_debuff(88), "`Main.debuff[88] = true`");
        let world = app.world.clone();
        let cancelled = app.player.as_mut().unwrap().try_removing_buff(&world, slot, 88, [0, 0]);
        assert!(!cancelled, "the cancel click is a no-op on a debuff");
        let p = app.player.as_mut().unwrap();
        assert!(p.buffs.find_buff_index(88).is_some(), "the buff stayed");
        // The Nurse CAN remove it (88 is absent from the protected set) —
        // it counts while buffTime > 60 and clears at the heal.
        assert!(!crate::buffs::nurse_cannot_remove(88), "88 is nurse-removable");
        assert_eq!(p.remountable_debuff_count(), 1, "the 360-tick window counts");
        p.clear_nurse_removable_debuffs();
        assert!(p.buffs.find_buff_index(88).is_none(), "the heal cleared it");
        // With the window gone the next discord teleport pays NO tax
        // (the slot scan reads the same state the C# chaosState latch
        // would — `Player.cs:10165-10168`).
        let max_hp = p.max_hp;
        app.swing = 0.0;
        app.item_time = 0.0;
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, max_hp, "no window, no tax — the buff re-arms fresh");
        assert!(p.buffs.find_buff_index(88).is_some());
    }

    /// A10-0004 — `TriggersSet.cs:837-843`: `controlUseItem` is
    /// `MouseLeft && !Main.blockMouse && !p.mouseInterface`, so the press
    /// start (`Player.cs:43143`) must refuse while the pointer hovers a
    /// closed-hotbar slot (`Main.cs:44764`) or `block_mouse` is armed: no
    /// swing, no teleport, no chaos-state tax. Once the UI claims clear, the
    /// same press starts the rod.
    #[test]
    fn a10_0004_rod_start_is_gated_by_mouse_interface_and_block_mouse() {
        let mut app = rig(ROD_OF_DISCORD);
        let start = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        // Hovered closed-hotbar slot 0 → `player.mouseInterface = true`.
        app.mouse_pos = Vec2::new(30.0, 30.0);
        assert_eq!(app.slot_at_mouse(), Some(0), "the pointer hovers hotbar slot 0");
        assert!(app.mouse_interface_now(), "hotbar hover sets mouseInterface");
        press(&mut app);
        assert!(
            !rod_item_check(&mut app, true),
            "mouseInterface clears controlUseItem → no press start"
        );
        assert_eq!(app.swing, 0.0, "no swing started");
        assert_eq!(app.inventory[app.selected].count, 1, "rod stack untouched");
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.x, p.y), start, "no teleport on the hovered hotbar click");
            assert!(p.buffs.find_buff_index(88).is_none(), "no chaos state armed");
            assert_eq!(p.hp, p.max_hp, "no life tax");
        }

        // `Main.blockMouse` armed (held-click slot switch, `player.rs:1973`):
        // still no start even with the cursor back over the world.
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5, sh * 0.5);
        assert!(!app.mouse_interface_now(), "cursor over the world");
        app.block_mouse = true;
        press(&mut app);
        assert!(
            !rod_item_check(&mut app, true),
            "blockMouse clears controlUseItem → no press start"
        );
        assert_eq!(app.swing, 0.0, "no swing started");
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.x, p.y), start, "no teleport while blockMouse is armed");
            assert!(p.buffs.find_buff_index(88).is_none());
        }

        // Control: once `blockMouse` clears, the same press starts and lands.
        app.block_mouse = false;
        press(&mut app);
        assert!(rod_item_check(&mut app, true), "unblocked press starts the rod");
        let p = app.player.as_ref().unwrap();
        assert_ne!((p.x, p.y), start, "teleport landed");
        assert!(p.buffs.find_buff_index(88).is_some(), "chaos state armed");
    }

    /// A10-0023 / `TriggersSet.cs:837-843` + `Player.cs:43143`: `controlUseItem`
    /// has no `playerInventory` term — an open inventory with the pointer off
    /// its panels still starts the Rod of Discord; a UI-claimed pointer does not.
    #[test]
    fn a10_0023_rod_start_ignores_inventory_open_off_ui() {
        let mut app = rig(ROD_OF_DISCORD);
        let start = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5, sh * 0.5);
        app.inventory_open = true;
        assert!(!app.mouse_interface_now(), "the pointer is off the inventory panels");
        press(&mut app);
        assert!(
            rod_item_check(&mut app, true),
            "an open inventory off-UI does not veto the rod start"
        );
        let p = app.player.as_ref().unwrap();
        assert_ne!((p.x, p.y), start, "teleport landed");
        assert!(p.buffs.find_buff_index(88).is_some(), "chaos state armed");

        // The inventory grid still claims the pointer → no start.
        let mut app = rig(ROD_OF_DISCORD);
        let start = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        app.inventory_open = true;
        app.mouse_pos = Vec2::new(100.0, 100.0);
        assert!(app.mouse_interface_now(), "the inventory grid claims the pointer");
        press(&mut app);
        assert!(
            !rod_item_check(&mut app, true),
            "a UI-claimed pointer still vetoes the rod start"
        );
        assert_eq!(app.swing, 0.0, "no swing started");
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), start, "no teleport over the panel");
    }

    /// A10-0030 / `Player.cs:43224`, `:52402`, `:43143`: the press tick
    /// starts the swing at `useAnimation - 1` (19, the same-tick
    /// `itemAnimation--`), `attackCD = 0` at StartActualUse (NOT a
    /// swing-length lock), and the next press is still refused on the last
    /// animation tick (T+19, via `pendingItemReuse` `:43229-43232`) and
    /// accepted at T+20 — the C# 20-tick cadence. Driven through
    /// `update_editing` so the head decay and reuse latch run.
    #[test]
    fn a10_0030_rod_press_tick_animation_is_max_minus_one_and_cadence_holds() {
        let step = |app: &mut App, screen: Vec2, down: bool| {
            app.mine_down = down;
            crate::world_sim::editing::update_editing(app, ONE_TICK_SECS, screen);
        };
        let screen = Vec2::from(rig(ROD_OF_HARMONY).screen_size());

        // Press at T+19 (pre-decrement animation 1): refused.
        let mut app = rig(ROD_OF_HARMONY);
        step(&mut app, screen, true); // T: press
        assert_eq!(ticks_of(app.swing), 19, "press tick sees max - 1 (:43224)");
        assert_eq!(ticks_of(app.swing_max), 20, "ApplyItemAnimation(20)");
        assert_eq!(app.attack_cd, 0.0, "StartActualUse resets attackCD (:52402)");
        assert_eq!(ticks_of(app.item_time), 20, "ApplyItemTime(20) (:45956)");
        for _ in 0..18 {
            step(&mut app, screen, false); // T+1..T+18
        }
        assert_eq!(ticks_of(app.swing), 1, "one animation tick left at T+18");
        step(&mut app, screen, true); // T+19 fresh press
        assert_eq!(
            ticks_of(app.swing),
            0,
            "T+19 press is refused (pre-decrement animation 1)"
        );
        step(&mut app, screen, false); // T+20 release
        step(&mut app, screen, true); // T+21 fresh press starts
        assert_eq!(ticks_of(app.swing), 19, "the next use starts after T+20");

        // Press at T+20 (released through T+19): accepted at once — the
        // press-to-press period is 20 ticks (T -> T+20), not 19.
        let mut app = rig(ROD_OF_HARMONY);
        step(&mut app, screen, true); // T: press
        assert_eq!(ticks_of(app.swing), 19);
        for _ in 0..19 {
            step(&mut app, screen, false); // T+1..T+19
        }
        assert_eq!(ticks_of(app.swing), 0, "animation over at T+19");
        step(&mut app, screen, true); // T+20 fresh press
        assert_eq!(
            ticks_of(app.swing),
            19,
            "T+20 starts the next use (20-tick period)"
        );
    }

    /// A10-0066 / `Player.cs:43194`, `:43244-43246`, `:45952`: the rod start
    /// does NOT zero a residual `itemTime` (StartActualUse/ApplyItemAnimation
    /// never write it); the timer keeps draining and the teleport waits for
    /// `ItemTimeIsZero` inside the live swing (the `recall_item_check`
    /// precedent).
    #[test]
    fn a10_0066_rod_start_keeps_residual_item_time_until_it_drains() {
        let mut app = rig(ROD_OF_HARMONY);
        let start = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        // Residual from a prior item (useTime > useAnimation). The head
        // decay of the press tick already ran (2 -> 1).
        app.item_time = 2.0 * ONE_TICK_SECS;
        app.item_time_max = app.item_time;
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        assert_eq!(ticks_of(app.item_time), 1);
        press(&mut app);
        assert!(rod_item_check(&mut app, true), "the press still starts the use");
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.x, p.y), start, "residual itemTime holds the teleport (:45952)");
            assert!(p.buffs.find_buff_index(88).is_none(), "no chaos state yet");
        }
        assert_eq!(ticks_of(app.item_time), 1, "start leaves itemTime alone");
        assert_eq!(ticks_of(app.swing), 19, "the swing is live (max - 1)");

        // Next tick: the head decay drains itemTime 1 -> 0; the arm fires
        // ApplyItemTime(20) + teleport inside the still-live swing.
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        assert!(!rod_item_check(&mut app, false), "mid-swing arm tick");
        let p = app.player.as_ref().unwrap();
        assert_ne!((p.x, p.y), start, "teleport lands once ItemTimeIsZero (:45952)");
        assert_eq!(ticks_of(app.item_time), 20, "ApplyItemTime re-armed 20 (:45956)");
        assert!(p.buffs.find_buff_index(88).is_none(), "Harmony never arms 88");

        // Control: a fresh itemTime 0 teleports on the press tick itself.
        let mut app = rig(ROD_OF_HARMONY);
        let start = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        press(&mut app);
        assert!(rod_item_check(&mut app, true));
        let p = app.player.as_ref().unwrap();
        assert_ne!((p.x, p.y), start, "no residual -> teleport on the press tick");
    }
}

