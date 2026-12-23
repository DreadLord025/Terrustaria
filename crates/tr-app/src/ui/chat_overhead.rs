//! The overhead chat text — `Main.DrawPlayerChatBubbles`
//! (`Main.cs:64965-64981`) + `Main.GetChatDrawPosition` (`:64960-64963`),
//! drawn from the `DrawInterface` head under `Main.UIScaleMatrix` while
//! `!Main.hideUI` (`Main.cs:64039-64043` wraps the
//! `spriteBatch.Begin`/`DrawPlayerChatBubbles`/`End` block).
//!
//! The state half rides [`crate::player::OverheadMessage`]
//! (`Player.cs:765-784`): `ChatHelper.DisplayMessage`'s author arm
//! (`ChatHelper.cs:86-87`) arms it, `Player.Update` ticks the 400-tick
//! timer (`Player.cs:24554-24557`).
//!
//! Deferred (docs/ANALYSIS.md "Overhead chat + text wrap (W4-d121)"):
//! the `[c:...]` snippet markup (flat text like `chat.rs`), the gravity-flip
//! anchor arm (`gravDir` stays 1) and the F11 gate: the caller
//! (`ui/mod.rs:1182`) still draws this pass before its `if hide_ui` branch —
//! moving the call behind that branch (c2452) is a cross-file `ui/mod.rs`
//! edit, not owned by this file. Remote players' overheads are carried by
//! `net::PlayerNet.chat_overhead` and drawn here for every peer snapshot
//! whose timer is live (`Main.player[i]`, i != myPlayer — `Main.cs:64967-64970`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text;
use crate::assets::Lookups;
use crate::player::{OverheadMessage, Player};

/// `Main.GetChatDrawPosition` (`Main.cs:63243-63246`):
/// `player.Top + netOffset + (0, gfxOffY)` through `ToScreenPosition`
/// (`Utils.cs:1095-1098` — the `(world − camera)·zoom + screen/2` the
/// emote bubbles ride), then `(0, −2)`. `Entity.Top`
/// (`Entity.cs:86-96`) is `(x + width/2, y)`; the port's local player
/// carries no `netOffset` (the remote `PlayerNet.off_x/off_y` twin is
/// deferred with the remote overheads). The `gravDir != 1` Bottom arm
/// is unreachable — the port keeps `gravDir = 1` (player.rs).
pub(crate) fn chat_draw_position(p: &Player, camera: Vec2, zoom: f32, screen: Vec2) -> Vec2 {
    let top = Vec2::new(p.x + p.width * 0.5, p.y + p.gfx_off_y);
    Vec2::new(
        (top.x - camera.x) * zoom + screen.x * 0.5,
        (top.y - camera.y) * zoom + screen.y * 0.5 - 2.0,
    )
}

/// The draw origin (`Main.cs:63255-63258`): the anchor minus
/// `(0, messageSize.Y/2)`, then minus `messageSize/2`, floored —
/// `(anchor − messageSize/2).Floor()` with the extra half-height Y lift.
/// `messageSize` is `ChatManager.GetStringSize(MouseText, snippets, One)`
/// (`Player.cs:781`, `ChatManager.cs:184-198`) — one flat snippet measures
/// like `DynamicSpriteFont.MeasureString` (`ui::text_wrap::measure_string`).
pub(crate) fn overhead_origin(anchor: Vec2, size: Vec2) -> Vec2 {
    let lifted = Vec2::new(anchor.x, anchor.y - size.y * 0.5);
    (lifted - size * 0.5).floor()
}

/// `Main.DrawPlayerChatBubbles` (`Main.cs:64965-64981`) for the local
/// player: `active && timeLeft > 0 && (!dead || ghost)` (`:64970`). The
/// text draws through
/// `ChatManager.DrawColorCodedStringWithShadow` at scale 1 (`:64978`):
/// the four ±2 px black shadow passes (`ShadowDirections`,
/// `ChatManager.cs:376-382`, spread 2 `:246`) then the colour.
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    player: Option<&Player>,
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    ui_scale: f32,
) {
    if let Some(p) = player {
        // `Main.cs:64970` — timer, life, or the hardcore ghost arm.
        if overhead_visible(p) {
            draw_bubble(
                r,
                lookups,
                &p.chat_overhead,
                chat_draw_position(p, camera, zoom, screen),
                ui_scale,
            );
        }
    }
    // `Main.DrawPlayerChatBubbles` (`Main.cs:64967-64970`): every other
    // active slot with a running `chatOverhead` timer draws the same bubble
    // over its peer snapshot (`GetChatDrawPosition` + `netOffset`).
    for rp in remote_players.values() {
        if remote_overhead_visible(rp) {
            draw_bubble(
                r,
                lookups,
                &rp.chat_overhead,
                remote_chat_draw_position(rp, camera, zoom, screen),
                ui_scale,
            );
        }
    }
}

/// One bubble: `ChatManager.DrawColorCodedStringWithShadow` (`:64978`).
fn draw_bubble(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    msg: &OverheadMessage,
    anchor: Vec2,
    ui_scale: f32,
) {
    let (w, h) = text_wrap_size(lookups, &msg.text);
    let size = Vec2::new(w, h);
    // C# adds the `(0, -2)` lift BEFORE the `UIScaleMatrix` multiplies the
    // whole position (`Main.cs:63245`), so the on-screen lift is `-2 *
    // UIScale`; this pass rides the scaled ui batch and the local `-2` from
    // `chat_draw_position` already scales that way. No pre-division.
    let _ = ui_scale;
    let pos = overhead_origin(anchor, size);
    let c = [
        msg.color[0] as f32 / 255.0,
        msg.color[1] as f32 / 255.0,
        msg.color[2] as f32 / 255.0,
        1.0,
    ];
    // `ShadowDirections · spread` (`ChatManager.cs:200-205`): −X, +X,
    // −Y, +Y at 2 px, in `color.MultiplyRGBA(Color.Black)` = black
    // (`:249`), then the colour pass (`:250`).
    const SHADOW_RING: [[f32; 2]; 4] = [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]];
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        pos.x,
        pos.y,
        1.0,
        &SHADOW_RING,
        c,
        &msg.text,
    );
}

/// `Main.DrawPlayerChatBubbles`'s per-player gate (`Main.cs:64970`):
/// `player.active && player.chatOverhead.timeLeft > 0 && (!player.dead ||
/// player.ghost)`. The draw caller only hands over the existing local
/// player (`active` by construction); `Player.ghost` (`Player.cs:1350`)
/// keeps the hardcore ghost's bubble live.
fn overhead_visible(p: &Player) -> bool {
    p.chat_overhead.time_left > 0 && (!p.dead || p.ghost)
}

/// `Main.cs:64970` for a remote slot: `net::PlayerNet` carries no synced
/// `ghost` flag, so the peer arm gates on the timer and `dead` only.
fn remote_overhead_visible(rp: &crate::net::PlayerNet) -> bool {
    rp.chat_overhead.time_left > 0 && !rp.dead
}

/// `Main.GetChatDrawPosition` (`Main.cs:64960-64963`) for a peer:
/// `Top + netOffset` through `ToScreenPosition`, then `(0, -2)`. `gfxOffY`
/// is unported on `PlayerNet` (0).
fn remote_chat_draw_position(
    rp: &crate::net::PlayerNet,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> Vec2 {
    let top = Vec2::new(
        rp.x + crate::player::WIDTH * 0.5 + rp.off_x,
        rp.y + rp.off_y,
    );
    Vec2::new(
        (top.x - camera.x) * zoom + screen.x * 0.5,
        (top.y - camera.y) * zoom + screen.y * 0.5 - 2.0,
    )
}

/// `OverheadMessage.messageSize` (`Player.cs:781`) re-derived at draw
/// time — the port stores flat text, not the cached snippets.
fn text_wrap_size(lookups: &Lookups, text: &str) -> (f32, f32) {
    super::text_wrap::measure_string(lookups.ui_font.as_ref(), text)
}

/// `ChatHelper.DisplayMessage`'s author arm (`ChatHelper.cs:86-87`) for
/// the local player: `chatOverhead.NewMessage(text, 400)` then
/// `chatOverhead.color = color`. The monitor line keeps the name-tag
/// prefix (`:88`); the OVERHEAD carries the bare text.
pub(crate) fn arm_overhead(p: &mut Player, text: &str, color: [u8; 3]) {
    p.chat_overhead
        .new_message(text, OverheadMessage::DISPLAY_TIME);
    p.chat_overhead.color = color;
}

/// [`arm_overhead`] for a remote peer slot: `ChatHelper.DisplayMessage`'s
/// author arm (`ChatHelper.cs:86-87`) applies to every `messageAuthor < 255`,
/// so the peer snapshot carries the same `NewMessage(text, 400)` + colour.
pub(crate) fn arm_remote_overhead(rp: &mut crate::net::PlayerNet, text: &str, color: [u8; 3]) {
    rp.chat_overhead
        .new_message(text, OverheadMessage::DISPLAY_TIME);
    rp.chat_overhead.color = color;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:64970` — a live player with a running timer draws; the
    /// dead/expired gates hold, except the hardcore ghost arm
    /// (`!dead || ghost`). (`draw` itself needs a renderer; the gates are
    /// the pure part.)
    #[test]
    fn the_overhead_gates_on_timer_and_life() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&w);
        arm_overhead(&mut p, "hello", [255, 255, 255]);
        assert_eq!(p.chat_overhead.time_left, 400, "Main.cs:67009");
        assert_eq!(p.chat_overhead.text, "hello");
        assert_eq!(p.chat_overhead.color, [255, 255, 255]);
        // The tick decrements (`Player.cs:24554-24557`).
        p.chat_overhead.time_left -= 1;
        assert_eq!(p.chat_overhead.time_left, 399);
        // Expired: no draw.
        p.chat_overhead.time_left = 0;
        assert!(!overhead_visible(&p));
        // Dead: no draw unless the hardcore ghost is out (`Main.cs:64970`
        // `(!player.dead || player.ghost)`).
        p.chat_overhead.time_left = 400;
        p.dead = true;
        assert!(!overhead_visible(&p), "dead without ghost");
        p.ghost = true;
        assert!(overhead_visible(&p), "the ghost arm draws");
        p.ghost = false;
        p.dead = false;
        assert!(overhead_visible(&p), "alive + timer draws");
    }

    /// `GetChatDrawPosition` (`Main.cs:63245`): the player's top-centre
    /// through the world→UI transform, −2 px, plus gfxOffY.
    #[test]
    fn the_anchor_rides_the_top_centre_minus_two() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&w);
        p.x = 100.0;
        p.y = 200.0;
        p.width = 20.0;
        p.gfx_off_y = 3.0;
        let camera = Vec2::new(50.0, 100.0);
        let screen = Vec2::new(1920.0, 1080.0);
        let pos = chat_draw_position(&p, camera, 1.0, screen);
        // top = (100 + 10, 200 + 3); screen = top − camera + screen/2 − 2.
        assert_eq!(pos.x, 110.0 - 50.0 + 960.0);
        assert_eq!(pos.y, 203.0 - 100.0 + 540.0 - 2.0);
        // Zoom scales the world offset, not the screen centre.
        let pos2 = chat_draw_position(&p, camera, 2.0, screen);
        assert_eq!(pos2.x, (110.0 - 50.0) * 2.0 + 960.0);
    }

    /// `Main.cs:63257-63258` — the origin is the anchor lifted by half
    /// the message height, then centred on the message box, floored.
    #[test]
    fn the_origin_centres_and_floors() {
        let anchor = Vec2::new(100.7, 200.9);
        let size = Vec2::new(40.0, 16.0);
        let pos = overhead_origin(anchor, size);
        // y: 200.9 − 8 − 8 = 184.9 → 184; x: 100.7 − 20 = 80.7 → 80.
        assert_eq!(pos, Vec2::new(80.0, 184.0));
    }

    /// `ChatHelper.DisplayMessage` (`ChatHelper.cs:84-87`): an author byte
    /// < 255 arms that slot's `chatOverhead` — a remote peer carries the
    /// same 400-tick `OverheadMessage` and draws at `Top + netOffset`.
    #[test]
    fn the_remote_overhead_arms_and_gates_like_the_local_one() {
        let mut rp = crate::net::PlayerNet::default();
        arm_remote_overhead(&mut rp, "hi", [10, 20, 30]);
        assert_eq!(rp.chat_overhead.time_left, 400);
        assert_eq!(rp.chat_overhead.text, "hi");
        assert_eq!(rp.chat_overhead.color, [10, 20, 30]);
        assert!(remote_overhead_visible(&rp));
        rp.dead = true;
        assert!(!remote_overhead_visible(&rp), "dead peer draws no bubble");
        rp.dead = false;
        rp.chat_overhead.time_left = 0;
        assert!(!remote_overhead_visible(&rp), "expired draws nothing");
        let camera = Vec2::new(50.0, 100.0);
        let screen = Vec2::new(1920.0, 1080.0);
        rp.x = 100.0;
        rp.y = 200.0;
        rp.off_x = 4.0;
        rp.off_y = -6.0;
        let pos = remote_chat_draw_position(&rp, camera, 1.0, screen);
        // top = (100 + 10 + 4, 200 − 6); screen = top − camera + screen/2 − 2.
        assert_eq!(pos.x, 114.0 - 50.0 + 960.0);
        assert_eq!(pos.y, 194.0 - 100.0 + 540.0 - 2.0);
    }
}
