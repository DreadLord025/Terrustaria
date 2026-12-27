//! `Terraria.GameContent.DoorOpeningHelper` (`DoorOpeningHelper.cs:1-383`):
//! the local player's automatic door/tall-gate opening and closing
//! (`Player.cs:24881` `doorHelper.Update(this);`).
//!
//! `settings.smart_doors` is the persisted `PreferenceSettings`
//! (`EnabledForEverything` 2, `EnabledForGamepadOnly` 1, `Disabled` 0 — the
//! default is 2, `DoorOpeningHelper.cs:216`): `Update` always runs the close
//! pass, and runs the open pass only through `ShouldTryOpeningDoors`
//! (`:252-260`). The helper state (`_ongoingOpenDoors`,
//! `_timeWeCanOpenDoorsUsingVelocityAlone`) lives on the `Player`
//! (`Player.doorHelper`, `:2898`/`:56774`).
//!
//! The world mutations delegate to the already-ported core bodies:
//! `tr_core::edit::{open_door, close_door, shift_tall_gate}`; the pitched 8/9
//! cues ride `Audio::play_door_sound` and the cleanup drops spawn on the
//! `UpdatePlayers` stream (the C# `Main.rand` of `Player.Update`, the same
//! stream the tile-interaction door path uses).

use glam::Vec2;
use tr_core::edit;
use tr_core::TILE_PX;

use crate::app::{App, RngKey};
use crate::player::Player;
use crate::registry;

use super::editing::doors::cell_blocked_by_entity_pub;
use super::items::spawn_item_drop_centre;

/// The two `DoorAutoHandler`s (`DoorOpeningHelper.cs:57-214`): the common door
/// pair 10/11 and the tall gate pair 388/389.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handler {
    CommonDoor,
    TallGate,
}

/// `DoorOpenCloseTogglingInfo` (`DoorOpeningHelper.cs:25-30`).
#[derive(Clone, Copy, Debug)]
struct OngoingDoor {
    x: i32,
    y: i32,
    handler: Handler,
}

/// `DoorCloseAttemptResult` (`DoorOpeningHelper.cs:17-23`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseResult {
    StillInDoorArea,
    #[allow(dead_code)]
    ClosedDoor,
    #[allow(dead_code)]
    FailedToCloseDoor,
    #[allow(dead_code)]
    DoorIsInvalidated,
}

/// `Player.doorHelper` (`Player.cs:2898`, `new DoorOpeningHelper()` `:56774`).
#[derive(Clone, Debug, Default)]
pub(crate) struct DoorOpeningHelper {
    /// `_ongoingOpenDoors` (`DoorOpeningHelper.cs:230`).
    ongoing_open_doors: Vec<OngoingDoor>,
    /// `_timeWeCanOpenDoorsUsingVelocityAlone` (`DoorOpeningHelper.cs:232`).
    time_we_can_open_doors_using_velocity_alone: i32,
}

impl DoorOpeningHelper {
    /// `AllowOpeningDoorsByVelocityAloneForATime` (`DoorOpeningHelper.cs:234-237`):
    /// the dash tail (`Player.cs:21540`, `num17 * 3`) and the roller-skate
    /// mounts (`Mount.cs:5241`, 60) let the velocity alone open doors.
    pub(crate) fn allow_opening_doors_by_velocity_alone_for_a_time(
        &mut self,
        time_in_frames_to_allow: i32,
    ) {
        self.time_we_can_open_doors_using_velocity_alone = time_in_frames_to_allow;
    }
}

/// XNA `Rectangle` (`x, y, w, h`) for the hitbox math.
#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    /// `Rectangle.Intersects` (strict overlap; touching edges are free).
    fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// `Rectangle.Inflate(horizontal, vertical)`.
    fn inflate(&mut self, horizontal: i32, vertical: i32) {
        self.x -= horizontal;
        self.y -= vertical;
        self.w += horizontal * 2;
        self.h += vertical * 2;
    }

    /// `Rectangle.Union(a, b)`.
    fn union(a: Rect, b: Rect) -> Rect {
        let x0 = a.x.min(b.x);
        let y0 = a.y.min(b.y);
        let x1 = (a.x + a.w).max(b.x + b.w);
        let y1 = (a.y + a.h).max(b.y + b.h);
        Rect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }
}

/// `Player.Hitbox` (`Entity.cs`): the `(int)` truncation of `position` with the
/// live `width`/`height`.
fn player_hitbox(p: &Player) -> Rect {
    Rect {
        x: p.x as i32,
        y: p.y as i32,
        w: p.width as i32,
        h: p.height as i32,
    }
}

/// `Math.Sign(float)`: 0 maps to 0 (`f32::signum` would give +1).
fn sign_f(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// `Player.GetAutoDoorVelocityContribution` (`Player.cs:24519-24527`).
fn auto_door_velocity_contribution(p: &Player) -> f32 {
    let mut num = p.vx;
    if p.mount.is_active()
        && p.mount.kind() >= 0
        && crate::mount::is_roller_skates(p.mount.kind())
        && num.abs() < 3.0
    {
        num = 3.0 * sign_f(num) as f32;
    }
    num
}

/// `ShouldTryOpeningDoors` (`DoorOpeningHelper.cs:252-260`).
fn should_try_opening_doors(app: &App) -> bool {
    match app.settings.smart_doors {
        2 => true,
        // EnabledForGamepadOnly: `PlayerInput.UsingGamepad` — the port has no
        // gamepad input channel yet, so the gate stays closed.
        1 => false,
        _ => false,
    }
}

/// `WorldGen.InWorld(x, y, 3)` (`WorldGen.cs:9640-9647`).
fn in_world(app: &App, x: i32, y: i32) -> bool {
    x >= 3 && x < app.world.width - 3 && y >= 3 && y < app.world.height - 3
}

fn tile_kind(app: &App, x: i32, y: i32) -> Option<u16> {
    app.world.tile(x, y).map(|t| t.kind)
}

/// One `WorldGen.OpenDoor` + its success cue (`SoundEngine.PlaySound(8)`,
/// `WorldGen.cs:37732`) and cleanup drops.
fn open_door_at(app: &mut App, x: i32, y: i32, direction: i32) -> bool {
    let mut drops = Vec::new();
    let opened = edit::open_door(
        &mut app.world,
        x,
        y,
        direction,
        &mut drops,
        None,
        app.rngs.stream(RngKey::UpdatePlayers),
    );
    // A05-0062 / `WorldGen.cs:38130-38143`: the cleanup `KillTile` drops spawn
    // before `PlaySound(8)`'s pitch draw.
    spawn_door_drops(app, &drops);
    if opened {
        app.audio.play_door_sound(
            true,
            x as f32 * TILE_PX,
            y as f32 * TILE_PX,
            app.rngs.stream(RngKey::UpdatePlayers),
        );
        // A05-0003 / `DoorOpeningHelper.cs:94-105`: a successful auto-open
        // sends `19 ToggleDoorState` (action 0, the opening direction).
        app.send_door_toggle(0, x, y, direction);
        app.world_key = None;
    }
    opened
}

/// One `WorldGen.CloseDoor` + its success cue (sound 9) and cleanup drops.
fn close_door_at(app: &mut App, p: &Player, x: i32, y: i32) -> bool {
    let mut drops = Vec::new();
    let (npcs, peers) = (&app.npcs, &app.remote_players);
    let blocked = |bx: i32, by: i32| cell_blocked_by_entity_pub(Some(p), peers, npcs, bx, by);
    let closed = edit::close_door(
        &mut app.world,
        x,
        y,
        false,
        &blocked,
        &mut drops,
        None,
        app.rngs.stream(RngKey::UpdatePlayers),
    );
    // A05-0062 / `WorldGen.cs:32178-32218`: the validate-kill drops spawn
    // before `PlaySound(9)`'s pitch draw.
    spawn_door_drops(app, &drops);
    if closed {
        app.audio.play_door_sound(
            false,
            x as f32 * TILE_PX,
            y as f32 * TILE_PX,
            app.rngs.stream(RngKey::UpdatePlayers),
        );
        // A05-0003 / `DoorOpeningHelper.cs:134-138`: a successful auto-close
        // sends `13 PlayerState(Main.myPlayer)` then `19` (action 1, dir 1f).
        app.send_switch_player_state();
        app.send_door_toggle(1, x, y, 1);
        app.world_key = None;
    }
    closed
}

/// One `WorldGen.ShiftTallGate` + its cue (both directions play the open cue at
/// the returned cell, `WorldGen.cs:51762`) and cleanup drops.
fn shift_tall_gate_at(app: &mut App, p: &Player, x: i32, y: i32, closing: bool) -> bool {
    let (npcs, peers) = (&app.npcs, &app.remote_players);
    let blocked = |bx: i32, by: i32| cell_blocked_by_entity_pub(Some(p), peers, npcs, bx, by);
    let (mut res, cue) = edit::shift_tall_gate(
        &mut app.world,
        x,
        y,
        closing,
        false,
        &blocked,
        app.rngs.stream(RngKey::UpdatePlayers),
    );
    // A05-0062 / `WorldGen.cs:52275-52293`: the validation drops spawn
    // before `PlaySound(8)`'s pitch draw.
    spawn_door_drops(app, &res.object_drops);
    if let Some((cx, cy)) = cue {
        app.audio.play_door_sound(
            true,
            cx as f32,
            cy as f32,
            app.rngs.stream(RngKey::UpdatePlayers),
        );
        app.world_key = None;
    }
    // A06-0032 — the trailing `TileFrame` loop (`:52299-52305`) nested
    // `KillTile` channels: per-cell `cell_kills` and the remaining record
    // (`events`, `liquid_wakes`, hit-cell cues) on the UpdatePlayers stream.
    crate::world_sim::editing::spawn_cell_kills(
        app,
        &res.cell_kills,
        Some(RngKey::UpdatePlayers),
    );
    crate::world_sim::editing::resolve_edit_kills_on_stream(
        app,
        vec![std::mem::take(&mut res.tail)],
        Some(RngKey::UpdatePlayers),
    );
    if res.shifted {
        // A05-0003 / `DoorOpeningHelper.cs:181-184,206-210`: the tall-gate
        // shift sends `19` action `4 + flag` (4 open / 5 close, dir 0); the
        // closing half also sends `13 PlayerState(Main.myPlayer)` first.
        if closing {
            app.send_switch_player_state();
        }
        app.send_door_toggle(if closing { 5 } else { 4 }, x, y, 0);
    }
    res.shifted
}

fn spawn_door_drops(app: &mut App, drops: &[edit::ObjectDrop]) {
    for d in drops {
        if let Some(item) = registry::object_drop(d.tile_kind, d.style) {
            let (px, py) = d.spawn_center_px();
            let rng = app.rngs.stream(RngKey::UpdatePlayers);
            spawn_item_drop_centre(&mut app.items, rng, item, 1, Vec2::new(px, py));
        }
    }
}

/// `CommonDoorOpeningInfoProvider.TryOpenDoor` (`DoorOpeningHelper.cs:71-107`).
fn try_open_common(
    app: &mut App,
    top_x: i32,
    top_y: i32,
    hitbox: Rect,
    intended_opening_direction: i32,
    grav_dir: i32,
) -> bool {
    let mut rect = Rect {
        x: top_x * 16,
        y: top_y * 16,
        w: 16,
        h: 48,
    };
    match grav_dir {
        1 => rect.h += 16,
        -1 => {
            rect.y -= 16;
            rect.h += 16;
        }
        _ => {}
    }
    if !rect.intersects(&hitbox) {
        return false;
    }
    if hitbox.y < rect.y || hitbox.y + hitbox.h > rect.y + rect.h {
        return false;
    }
    open_door_at(app, top_x, top_y, intended_opening_direction);
    if tile_kind(app, top_x, top_y) != Some(10) {
        return true;
    }
    open_door_at(app, top_x, top_y, -intended_opening_direction);
    tile_kind(app, top_x, top_y) != Some(10)
}

/// `TallGateOpeningInfoProvider.TryOpenDoor` (`DoorOpeningHelper.cs:158-187`).
fn try_open_tall_gate(
    app: &mut App,
    p: &Player,
    top_x: i32,
    top_y: i32,
    hitbox: Rect,
    grav_dir: i32,
) -> bool {
    let mut rect = Rect {
        x: top_x * 16,
        y: top_y * 16,
        w: 16,
        h: 80,
    };
    match grav_dir {
        1 => rect.h += 16,
        -1 => {
            rect.y -= 16;
            rect.h += 16;
        }
        _ => {}
    }
    if !rect.intersects(&hitbox) {
        return false;
    }
    if hitbox.y < rect.y || hitbox.y + hitbox.h > rect.y + rect.h {
        return false;
    }
    shift_tall_gate_at(app, p, top_x, top_y, false)
}

/// `CommonDoorOpeningInfoProvider.TryCloseDoor` (`DoorOpeningHelper.cs:109-141`).
fn try_close_common(app: &mut App, p: &Player, x: i32, y: i32, hitbox: Rect) -> CloseResult {
    let Some(tile) = app.world.tile(x, y) else {
        return CloseResult::DoorIsInvalidated;
    };
    let active = tile.active();
    let kind = tile.kind;
    let frame_x = i32::from(tile.frame_x);
    if !active || kind != 11 {
        return CloseResult::DoorIsInvalidated;
    }
    let num = frame_x % 72 / 18;
    let mut rect = Rect {
        x: x * 16,
        y: y * 16,
        w: 16,
        h: 48,
    };
    match num {
        1 => rect.x -= 16,
        2 => rect.x += 16,
        _ => {}
    }
    rect.inflate(1, 0);
    if rect.intersects(&hitbox) {
        return CloseResult::StillInDoorArea;
    }
    if close_door_at(app, p, x, y) {
        CloseResult::ClosedDoor
    } else {
        CloseResult::FailedToCloseDoor
    }
}

/// `TallGateOpeningInfoProvider.TryCloseDoor` (`DoorOpeningHelper.cs:189-213`).
fn try_close_tall_gate(app: &mut App, p: &Player, x: i32, y: i32, hitbox: Rect) -> CloseResult {
    let Some(tile) = app.world.tile(x, y) else {
        return CloseResult::DoorIsInvalidated;
    };
    let active = tile.active();
    let kind = tile.kind;
    if !active || kind != 389 {
        return CloseResult::DoorIsInvalidated;
    }
    let mut rect = Rect {
        x: x * 16,
        y: y * 16,
        w: 16,
        h: 80,
    };
    rect.inflate(1, 0);
    if rect.intersects(&hitbox) {
        return CloseResult::StillInDoorArea;
    }
    if shift_tall_gate_at(app, p, x, y, true) {
        CloseResult::ClosedDoor
    } else {
        CloseResult::FailedToCloseDoor
    }
}

/// `LookForDoorsToClose` (`DoorOpeningHelper.cs:278-289`): the backwards sweep
/// drops every ongoing door that is no longer `StillInDoorArea`.
fn look_for_doors_to_close(app: &mut App, p: &mut Player) {
    let hitbox = player_hitbox(p);
    let mut num = p.door_helper.ongoing_open_doors.len() as i32 - 1;
    while num >= 0 {
        let door = p.door_helper.ongoing_open_doors[num as usize];
        let result = match door.handler {
            Handler::CommonDoor => try_close_common(app, p, door.x, door.y, hitbox),
            Handler::TallGate => try_close_tall_gate(app, p, door.x, door.y, hitbox),
        };
        if result != CloseResult::StillInDoorArea {
            p.door_helper.ongoing_open_doors.remove(num as usize);
        }
        num -= 1;
    }
}

/// `LookForDoorsToOpen` + `GetPlayerInfoForOpeningDoor` +
/// `TryAutoOpeningDoor` (`DoorOpeningHelper.cs:299-382`).
fn look_for_doors_to_open(app: &mut App, p: &mut Player) {
    let mut intended_opening_direction = p.control_right as i32 - p.control_left as i32;
    let grav_dir = p.grav_dir as i32;
    let base = player_hitbox(p);
    // `hitbox.Y -= -1; hitbox.Height += -2;` (`:323-324`).
    let mut hitbox = Rect {
        x: base.x,
        y: base.y + 1,
        w: base.w,
        h: base.h - 2,
    };
    let mut num2 = auto_door_velocity_contribution(p);
    if intended_opening_direction == 0
        && p.door_helper.time_we_can_open_doors_using_velocity_alone == 0
    {
        num2 = 0.0;
    }
    let value = intended_opening_direction as f32 + num2;
    let num3 = sign_f(value) * value.abs().ceil() as i32;
    hitbox.x += num3;
    if intended_opening_direction == 0 {
        intended_opening_direction = sign_f(value);
    }
    let mut hitbox2 = base;
    hitbox2.x += num3;
    // A05-0129 / `DoorOpeningHelper.cs:337-340`: `Rectangle.Union(value2,
    // hitbox2)` where `value2 = player.Hitbox` (the original, pre-shift box),
    // not the Y-trimmed/shifted `hitbox`.
    let r = Rect::union(base, hitbox2);
    // `ToTileCoordinates` (`Utils.cs`): `(int)(position.X / 16f)`.
    let point = ((r.x as f32 / 16.0) as i32, (r.y as f32 / 16.0) as i32);
    let point2 = (
        ((r.x + r.w) as f32 / 16.0) as i32,
        ((r.y + r.h) as f32 / 16.0) as i32,
    );
    // `if (intendedOpeningDirection == 0 && player.velocity.X == 0f) return;`
    // (`:302`).
    if intended_opening_direction == 0 && p.vx == 0.0 {
        return;
    }
    for i in point.0..=point2.0 {
        for j in point.1..=point2.1 {
            try_auto_opening_door(app, p, i, j, hitbox, intended_opening_direction, grav_dir);
        }
    }
}

/// `TryAutoOpeningDoor` + `TryGetHandler` + `ProvideInfo`
/// (`DoorOpeningHelper.cs:353-382`, `:59-69`, `:146-156`).
fn try_auto_opening_door(
    app: &mut App,
    p: &mut Player,
    tx: i32,
    ty: i32,
    hitbox: Rect,
    intended_opening_direction: i32,
    grav_dir: i32,
) {
    if !in_world(app, tx, ty) {
        return;
    }
    let Some(tile) = app.world.tile(tx, ty) else {
        return;
    };
    let kind = tile.kind;
    let frame_y = i32::from(tile.frame_y);
    let handler = match kind {
        10 => Handler::CommonDoor,
        388 => Handler::TallGate,
        _ => return,
    };
    let top_y = match handler {
        Handler::CommonDoor => ty - (frame_y % 54) / 18,
        Handler::TallGate => ty - (frame_y % 90) / 18,
    };
    let opened = match handler {
        Handler::CommonDoor => try_open_common(
            app,
            tx,
            top_y,
            hitbox,
            intended_opening_direction,
            grav_dir,
        ),
        Handler::TallGate => try_open_tall_gate(app, p, tx, top_y, hitbox, grav_dir),
    };
    if opened {
        p.door_helper
            .ongoing_open_doors
            .push(OngoingDoor {
                x: tx,
                y: top_y,
                handler,
            });
    }
}

/// `DoorOpeningHelper.Update` (`DoorOpeningHelper.cs:239-250`): the per-tick
/// entry called at `Player.cs:24881` for the local player.
pub(crate) fn update(app: &mut App, p: &mut Player) {
    look_for_doors_to_close(app, p);
    if should_try_opening_doors(app) {
        look_for_doors_to_open(app, p);
    }
    if p.door_helper.time_we_can_open_doors_using_velocity_alone > 0 {
        p.door_helper.time_we_can_open_doors_using_velocity_alone -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::{FLAG_ACTIVE, Tile};
    use tr_core::World;

    fn set_tile(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let mut t = Tile::default();
        t.flags |= FLAG_ACTIVE;
        t.kind = kind;
        t.frame_x = frame_x;
        t.frame_y = frame_y;
        *w.tile_mut(x, y).unwrap() = t;
    }

    fn door_app() -> (App, Player) {
        let mut w = World::new("door".into(), 120, 120);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // A 3-row closed door (tile 10) at x = 10, top y = 18; open air around.
        for dy in 0..3 {
            set_tile(&mut w, 10, 18 + dy, 10, 0, (dy * 18) as i16);
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut p = Player::spawn(&app.world);
        app.settings.smart_doors = 2;
        p.dead = false;
        p.ghost = false;
        (app, p)
    }

    /// The Smart Doors preference gates the open pass: EnabledForEverything
    /// opens a door the moving player walks into, Disabled keeps it closed
    /// (`DoorOpeningHelper.cs:239-260`).
    #[test]
    fn smart_doors_preference_gates_auto_opening_and_closes_when_clear() {
        for (pref, want_open) in [(2, true), (1, false), (0, false)] {
            let (mut app, mut p) = door_app();
            app.settings.smart_doors = pref;
            // Player stands just left of the door at x = 10, facing right and
            // moving right with the door column inside the scan rect.
            p.x = 9.0 * 16.0 + 8.0;
            p.y = 18.0 * 16.0;
            p.vx = 2.0;
            p.control_right = true;
            p.control_left = false;
            update(&mut app, &mut p);
            let kind = app.world.tile(10, 18).map(|t| t.kind);
            if want_open {
                assert_ne!(kind, Some(10), "pref {pref}: the door opens");
            } else {
                assert_eq!(kind, Some(10), "pref {pref}: the door stays closed");
            }
        }
    }

    /// An unknown persisted preference is not enabled (C# `_ => false`).
    #[test]
    fn unknown_preference_does_not_open() {
        let (mut app, mut p) = door_app();
        app.settings.smart_doors = 9;
        p.x = 9.0 * 16.0 + 8.0;
        p.y = 18.0 * 16.0;
        p.vx = 2.0;
        p.control_right = true;
        update(&mut app, &mut p);
        assert_eq!(app.world.tile(10, 18).map(|t| t.kind), Some(10));
    }

    /// A05-0003: the Smart Doors open/close/gate wrappers must emit the net
    /// messages the C# sends on success — `19 ToggleDoorState` (action 0 open,
    /// 1 close dir 1f, 4/5 tall gate) plus `13 PlayerState(Main.myPlayer)` on
    /// the close halves (`DoorOpeningHelper.cs:94-106,134-139,180-186,205-211`).
    #[test]
    fn a05_0003_smart_doors_emit_door_toggle_and_close_player_state() {
        let src = include_str!("door_helper.rs");
        let body = |sig: &str| -> String {
            let start = src.find(sig).expect("signature present") + sig.len();
            let rest = &src[start..];
            let cut = ["\nfn ", "\n/// "]
                .iter()
                .filter_map(|m| rest.find(m))
                .min()
                .unwrap_or(rest.len());
            rest[..cut].to_string()
        };
        let open = body("fn open_door_at(");
        assert!(
            open.contains("send_door_toggle(0, x, y, direction)"),
            "common door open sends 19 action 0 with the intended direction"
        );
        assert!(
            !open.contains("send_switch_player_state"),
            "common door open sends no 13"
        );
        let close = body("fn close_door_at(");
        let c13 = close
            .find("send_switch_player_state()")
            .expect("common door close sends 13");
        let c19 = close
            .find("send_door_toggle(1, x, y, 1)")
            .expect("common door close sends 19 action 1 dir 1");
        assert!(c13 < c19, "13 precedes 19 on close");
        let gate = body("fn shift_tall_gate_at(");
        assert!(
            gate.contains("send_door_toggle(if closing { 5 } else { 4 }, x, y, 0)"),
            "tall gate sends 19 action 4 open / 5 close"
        );
        let g13 = gate
            .find("send_switch_player_state()")
            .expect("tall gate close sends 13");
        assert!(
            gate[..g13].contains("if closing"),
            "13 only on the tall-gate closing half"
        );
    }

    /// A05-0129: `GetPlayerInfoForOpeningDoor` unions the original
    /// `player.Hitbox` with its `num3`-shifted copy (`DoorOpeningHelper.cs:337-340`),
    /// not the Y-trimmed, already-shifted `hitbox`, so the scan rect keeps the
    /// trailing `|num3|` strip behind the shift. Source-scan: the strip's extra
    /// tiles all fail `TryOpenDoor`'s `Intersects(hitboxToOpenDoor)`, so there is
    /// no behavioural witness to assert — only the union operands.
    #[test]
    fn a05_0129_open_scan_unions_original_hitbox_with_shifted_copy() {
        let src = include_str!("door_helper.rs");
        let start = src
            .find("fn look_for_doors_to_open(")
            .expect("signature present");
        let rest = &src[start..];
        let cut = rest[3..]
            .find("\nfn ")
            .map(|i| i + 3)
            .unwrap_or(rest.len());
        let body = &rest[..cut];
        assert!(
            body.contains("let r = Rect::union(base, hitbox2);"),
            "scan rect must union the original player.Hitbox with the shifted copy"
        );
        assert!(
            !body.contains("Rect::union(hitbox, hitbox2)"),
            "must not union the already-shifted hitbox"
        );
    }
}
