//! The overhead chat text — `Main.DrawPlayerChatBubbles`
//! (`Main.cs:64965-64981`) + `Main.GetChatDrawPosition` (`:64960-64963`),
//! drawn from the `DrawInterface` head under `Main.UIScaleMatrix` while
//! `!Main.hideUI` (`Main.cs:64039-64043` wraps the
//! `spriteBatch.Begin`/`DrawPlayerChatBubbles`/`End` block). The port keeps
//! that `!hide_ui` slot in `app/frame/draw.rs`, ahead of the combat text and
//! popup text (`Main.cs:64045-64113`, A08-0347).
//!
//! The state half rides [`crate::player::OverheadMessage`]
//! (`Player.cs:749-768`): `ChatHelper.DisplayMessage`'s author arm
//! (`ChatHelper.cs:86-87`) arms it, `Player.Update` ticks the 400-tick
//! timer (`Player.cs:24732-24735`).
//!
//! `NewMessage` parses the markup into `snippets` (`ParseMessage`,
//! `Player.cs:764`) and this pass draws/measures them like
//! `ChatManager.LayoutSnippets`/`GetStringSize`. Deferred
//! (docs/ANALYSIS.md "Overhead chat + text wrap (W4-d121)"): the gravity-flip
//! anchor arm (`gravDir` stays 1). The F11 gate holds: `app/frame/draw.rs`
//! calls this pass only inside `!self.hide_ui` (`Main.cs:64039-64043`). Remote
//! players' overheads are carried by `net::PlayerNet.chat_overhead` and
//! drawn here for every peer snapshot whose timer is live
//! (`Main.player[i]`, i != myPlayer — `Main.cs:64967-64970`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text;
use crate::assets::Lookups;
use crate::player::{OverheadMessage, Player};

/// `Main.GetChatDrawPosition` (`Main.cs:64960-64963`):
/// `player.Top + netOffset + (0, gfxOffY)` through `ToScreenPosition`
/// (`Utils.cs:1122-1125` — the `(world − camera)·zoom + screen/2` the
/// emote bubbles ride), then `(0, −2)`. `Entity.Top`
/// (`Entity.cs:86-96`) is `(x + width/2, y)`; the port's local player
/// carries no `netOffset` (the peer arm reads `PlayerNet.off_x/off_y` in
/// `remote_chat_draw_position`). The `gravDir != 1` Bottom arm
/// is unreachable — the port keeps `gravDir = 1` (player.rs).
pub(crate) fn chat_draw_position(p: &Player, camera: Vec2, zoom: f32, screen: Vec2) -> Vec2 {
    let top = Vec2::new(p.x + p.width * 0.5, p.y + p.gfx_off_y);
    Vec2::new(
        (top.x - camera.x) * zoom + screen.x * 0.5,
        (top.y - camera.y) * zoom + screen.y * 0.5 - 2.0,
    )
}

/// The draw origin (`Main.cs:64974-64976`): the anchor minus
/// `(0, messageSize.Y/2)`, then minus `messageSize/2`, floored —
/// `(anchor − messageSize/2).Floor()` with the extra half-height Y lift.
/// `messageSize` is `ChatManager.GetStringSize(MouseText, snippets, One)`
/// (`Player.cs:765`, `ChatManager.cs:184-198`) — item and glyph snippets are
/// 24/26 px `UniqueDraw` boxes, plain snippets measure like
/// `DynamicSpriteFont.MeasureString` (`ui::text_wrap::measure_string`).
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
    pulse: super::UiPulse,
    glyph_style: i32,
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
                pulse,
                glyph_style,
            );
        }
    }
    // `Main.DrawPlayerChatBubbles` (`Main.cs:64967-64970`): every other
    // active slot with a running `chatOverhead` timer draws the same bubble
    // over its peer snapshot (`GetChatDrawPosition` + `netOffset`).
    // C0975: walk the peers in player-slot order (the C# walk is
    // `for (int i = 0; i < 255; i++)` over `Main.player[]`), not the
    // randomized `HashMap` order, so overlapping bubbles keep a deterministic
    // z-order across runs.
    for rp in sorted_remote_players(remote_players) {
        if remote_overhead_visible(rp) {
            draw_bubble(
                r,
                lookups,
                &rp.chat_overhead,
                remote_chat_draw_position(rp, camera, zoom, screen),
                ui_scale,
                pulse,
                glyph_style,
            );
        }
    }
}

/// C0975 — the remote overhead-chat peers in slot order: the C# walk is
/// `for (int i = 0; i < 255; i++)` over `Main.player[]` (`Main.cs:64967`),
/// whereas `remote_players` is a `HashMap` with per-process randomized
/// iteration order. Sorting the peer snapshots by `PlayerNet.id` restores the
/// deterministic slot walk (the same sort the other draw sites use).
fn sorted_remote_players(
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
) -> Vec<&crate::net::PlayerNet> {
    let mut peers: Vec<&crate::net::PlayerNet> = remote_players.values().collect();
    peers.sort_unstable_by_key(|rp| rp.id);
    peers
}

/// One bubble: `ChatManager.DrawColorCodedStringWithShadow` (`:64978`) over
/// `chatOverhead.snippets` in `chatOverhead.color` (the `colorOverride` arm,
/// `ChatManager.cs:248-252`): four ±2 px black shadow passes then the colour.
fn draw_bubble(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    msg: &OverheadMessage,
    anchor: Vec2,
    ui_scale: f32,
    pulse: super::UiPulse,
    glyph_style: i32,
) {
    // The parsed snippets (`ParseMessage`, `Player.cs:764`); a defaulted
    // message (remote snapshot without snippets) falls back to the raw text.
    let parsed;
    let spans: &[crate::chat::ChatSpan] = if msg.snippets.is_empty() {
        parsed = crate::chat::parse_message(&msg.text, [255, 255, 255]);
        &parsed
    } else {
        &msg.snippets
    };
    let size = snippets_size(lookups, spans);
    // C# adds the `(0, -2)` lift BEFORE the `UIScaleMatrix` multiplies the
    // whole position (`Main.cs:64960-64963`), so the on-screen lift is `-2 *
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
    for [dx, dy] in SHADOW_RING {
        let mut x = pos.x + dx;
        for span in spans {
            match span.kind {
                // `UniqueDraw` boxes (`ChatManager.cs:138-148`): the shadow
                // pass skips the item icon (`Color.Black`) but keeps its box.
                crate::chat::ChatSnippetKind::Glyph { .. } => x += 26.0,
                crate::chat::ChatSnippetKind::Item => x += 24.0,
                _ => {
                    x += text::hud_text_run(
                        r,
                        lookups,
                        x,
                        pos.y + dy,
                        1.0,
                        [0.0, 0.0, 0.0, 1.0],
                        &span.text,
                    );
                }
            }
        }
    }
    let mut x = pos.x;
    for span in spans {
        match span.kind {
            crate::chat::ChatSnippetKind::Glyph { index, style } => {
                // A08-0117 / `GlyphSnippet.UniqueDraw` (`GlyphTagHandler.cs:120-145`):
                // the colour pass draws the 26 px glyph box (`colorOverride` =
                // `chatOverhead.color`, `ChatManager.cs:252`); the shadow passes
                // skip it because the shadow colour is `Color.Black` (`:123`).
                super::draw_chat_glyph(
                    r,
                    lookups,
                    index,
                    style,
                    x,
                    pos.y,
                    1.0,
                    glyph_style,
                    pulse.global_time,
                    c,
                );
                x += 26.0;
            }
            crate::chat::ChatSnippetKind::Item => {
                super::draw_chat_item_icon(r, lookups, span, x, pos.y, 1.0, pulse);
                x += 24.0;
            }
            _ => {
                x += text::hud_text_run(r, lookups, x, pos.y, 1.0, c, &span.text);
            }
        }
    }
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

/// `OverheadMessage.messageSize` (`Player.cs:765`,
/// `ChatManager.GetStringSize`): the snippet extents of `LayoutSnippets`
/// (`ChatManager.cs:132-200`) — items are 24 px and glyphs 26 px, plain
/// snippets measure their run; no `maxWidth` wrap.
fn snippets_size(lookups: &Lookups, spans: &[crate::chat::ChatSpan]) -> Vec2 {
    let line_h = text::line_height(lookups);
    let (mut w, mut h) = (0.0f32, 0.0f32);
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for span in spans {
        match span.kind {
            // A08-0301 / `ItemTagHandler.cs:41-49` (`32 * 0.75` = 24) and
            // `GlyphTagHandler.cs:122-143` (26 * 1): `GetStringSize` takes
            // `Position.Y + Size.Y` (`ChatManager.cs:196-198`), not line_h.
            crate::chat::ChatSnippetKind::Item => {
                w = w.max(x + 24.0);
                h = h.max(y + 24.0);
                x += 24.0;
            }
            crate::chat::ChatSnippetKind::Glyph { .. } => {
                w = w.max(x + 26.0);
                h = h.max(y + 26.0);
                x += 26.0;
            }
            _ => {
                for (i, part) in span.text.split('\n').enumerate() {
                    if i > 0 {
                        x = 0.0;
                        y += line_h;
                    }
                    if !part.is_empty() {
                        let (pw, ph) =
                            super::text_wrap::measure_string(lookups.ui_font.as_ref(), part);
                        w = w.max(x + pw);
                        h = h.max(y + ph);
                        x += pw;
                    }
                }
            }
        }
    }
    Vec2::new(w, h)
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

/// `NewMultiplayerClosePlayersOverlay.cs:126-134` per-peer gate:
/// `Some(true)` lists the peer, `Some(false)` skips it, `None` stops the walk
/// (the `team == 0 && !spectatingMyPlayer` bail). A08-0302: a hardcore ghost
/// teammate (`dead && ghost`) and a teammate spectating the local player stay
/// listed (`flag = player3.spectating == myPlayer`).
fn close_player_gate(
    rp: &crate::net::PlayerNet,
    my_player: u32,
    local_team: i32,
) -> Option<bool> {
    let spectating_me = rp.spectating >= 0 && rp.spectating as u32 == my_player;
    // `Player.ghost` is `13 PlayerState` bitsByte27[6] stored in
    // `control_flags_b` (`MessageBuffer.cs:1041`, `NetMessage.cs:471`).
    let ghost = rp.control_flags_b.get(6);
    if !rp.active || (rp.dead && !spectating_me && !ghost) || rp.team != local_team {
        return Some(false);
    }
    if rp.team == 0 && !spectating_me {
        return None;
    }
    Some(true)
}

/// `NewMultiplayerClosePlayersOverlay.Draw` (`NewMultiplayerClosePlayersOverlay.cs:96-185`):
/// layer-20 `DrawInterface_20_MultiplayerPlayerNames` (`Main.cs:46960-46963`).
/// Gates: `teamNamePlateDistance > 0` (`:98-102`), `netMode != 0` (`:114`),
/// `active && !(dead && !spectatingMe && !ghost) && team == myTeam` (`:126-130`)
/// and the `team == 0 && !spectatingMe` bail (`:131-134`). Colour =
/// `teamColor[team] * mouseTextColor/255`
/// (`:137`); on-screen names: four ±2 px black copies then colour, scale 1.0
/// (`:23-27`); off-screen: clamped position (`:196-210`), distance label at
/// scale 0.85 (`:81-89`), the `DrawHealthBar` slices at 1.25 scale (`:72-79`)
/// and the map head icon at 0.8 (`:54-70`).
/// Coordinates are the logical UI grid (`camera`/`screen` are the caller's
/// UIScale-divided values, like `chat_overhead::draw`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_close_players_overlay(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    player_assets: &crate::render::entities::PlayerAssets,
    world: &tr_core::World,
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    local_player: Option<&Player>,
    my_player: u32,
    net_mode: i32,
    team_nameplate_distance: i32,
    mouse_text_color: u8,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    if team_nameplate_distance <= 0 || net_mode == 0 {
        return;
    }
    let max_dist = (team_nameplate_distance * 8) as f32;
    let local_team = local_player.map_or(0, |p| p.team);
    let local_center = local_player.map(|p| {
        Vec2::new(
            p.x + crate::player::WIDTH * 0.5,
            p.y + p.gfx_off_y + crate::player::HEIGHT * 0.5,
        )
    });
    let num2 = mouse_text_color as f32 / 255.0;
    let half = screen * 0.5;
    let inner = Vec2::new(
        (screen.x * 0.5 - 80.0).max(100.0),
        (screen.y * 0.5 - 50.0).max(100.0),
    );
    let mut peers: Vec<&crate::net::PlayerNet> = remote_players.values().collect();
    peers.sort_by_key(|rp| rp.id);
    let mut on_screen: Vec<(&crate::net::PlayerNet, Vec2, [f32; 4])> = Vec::new();
    let mut off_screen: Vec<(&crate::net::PlayerNet, Vec2, Vec2, String, [f32; 4], Vec2)> =
        Vec::new();
    for rp in peers {
        match close_player_gate(rp, my_player, local_team) {
            None => return,
            Some(false) => continue,
            Some(true) => {}
        }
        let name = rp.name.as_str();
        let (mw, mh) = super::text_wrap::measure_string(lookups.ui_font.as_ref(), name);
        let measurement = Vec2::new(mw, mh);
        let mut pos = remote_chat_draw_position(rp, camera, zoom, screen);
        pos.y -= measurement.y / 2.0;
        if rp.chat_overhead.time_left > 0 || rp.emote_time > 0 {
            pos.y -= measurement.y;
        }
        let rel = pos - half;
        let norm = (rel / inner).length();
        let off = norm > 1.0;
        if off {
            pos = half + rel / norm;
        }
        pos -= measurement / 2.0;
        let tc = crate::chat::team_color(rp.team.clamp(0, 5) as u8);
        let color = [
            (tc[0] as f32 * num2) as u8 as f32 / 255.0,
            (tc[1] as f32 * num2) as u8 as f32 / 255.0,
            (tc[2] as f32 * num2) as u8 as f32 / 255.0,
            mouse_text_color as f32 / 255.0,
        ];
        if off {
            let Some(lc) = local_center else { continue };
            let center = Vec2::new(
                rp.x + crate::player::WIDTH * 0.5,
                rp.y + crate::player::HEIGHT * 0.5,
            );
            let dist = center.distance(lc);
            if dist <= max_dist {
                pos.y += 40.0;
                let num5 = -27.0 - (measurement.x - 85.0) / 2.0;
                let feet = (dist / 16.0 * 2.0) as i32;
                let text_value =
                    crate::lang::text_args("GameUI.PlayerDistance", &[feet.to_string()]);
                let (dw, dh) =
                    super::text_wrap::measure_string(lookups.ui_font.as_ref(), &text_value);
                // `PlayerOffScreenCache` floors the name-plate anchor and the
                // distance-label anchor once on construction (`:37,41`); the
                // distance position itself is derived from the unfloored
                // anchor first (`:143-151`). A08-0304.
                let dist_pos = Vec2::new(
                    (pos.x - num5).floor(),
                    (pos.y + measurement.y / 2.0 - dh / 2.0 - 20.0).floor(),
                );
                pos.x = pos.x.floor();
                pos.y = pos.y.floor();
                off_screen.push((rp, pos, dist_pos, text_value, color, measurement));
            }
        } else {
            on_screen.push((rp, pos, color));
        }
    }
    const RING: [[f32; 2]; 4] = [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]];
    // `PlayerOnScreenCache.DrawPlayerName_WhenPlayerIsOnScreen` (`:20-28`).
    for (rp, pos, color) in &on_screen {
        let p = [pos.x.floor(), pos.y.floor()];
        for [dx, dy] in RING {
            text::hud_text(
                r,
                lookups,
                p[0] + dx,
                p[1] + dy,
                1.0,
                [0.0, 0.0, 0.0, 1.0],
                &rp.name,
            );
        }
        text::hud_text(r, lookups, p[0], p[1], 1.0, *color, &rp.name);
    }
    // `PlayerOffScreenCache.DrawPlayerName` (`:49-52`): the name rides
    // `ChatManager.DrawColorCodedStringWithShadow`, whose shadow is
    // `baseColor.MultiplyRGBA(Color.Black)` = `(0, 0, 0, namePlateColor.A)`
    // (`ChatManager.cs:337`), so it fades with `mouseTextColor` — A08-0303.
    // (The distance label `:81-89` uses `Color.Black`, kept opaque below.)
    for (rp, pos, _, _, color, _) in &off_screen {
        let p = [pos.x, pos.y];
        text::draw_border_string_faded(
            r,
            lookups,
            text::BorderFont::Ui,
            p[0],
            p[1] - 40.0,
            1.0,
            &RING,
            *color,
            &rp.name,
        );
    }
    // `PlayerOffScreenCache.DrawPlayerDistance` (`:81-89`).
    for (_, _, dist_pos, dist_text, color, _) in &off_screen {
        let p = [dist_pos.x, dist_pos.y];
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Ui,
            p[0],
            p[1],
            0.85,
            &RING,
            *color,
            dist_text,
        );
    }
    // `PlayerOffScreenCache.DrawLifeBar` (`:72-79`): `DrawHealthBar(vector.X,
    // vector.Y, statLife, statLifeMax2, 1f, 1.25f, noFlip: true)` with
    // `vector = screenPosition + distanceDrawPosition + (26, 20)` (the
    // DrawHealthBar `-screenPosition` cancels the add).
    if let (Some(hb1), Some(hb2)) = (
        lookups.ui_health_bar1.as_ref(),
        lookups.ui_health_bar2.as_ref(),
    ) {
        const BAR_SCALE: f32 = 1.25;
        for (rp, _, dist_pos, _, _, _) in &off_screen {
            let life_max = if rp.stat_life_max2 > 0 {
                rp.stat_life_max2
            } else {
                rp.max_hp
            };
            let bar = match crate::combat_text::health_bar_rect(
                crate::combat_text::Rect {
                    x: dist_pos.x + 26.0,
                    y: dist_pos.y + 20.0,
                    width: 0.0,
                    height: 0.0,
                },
                rp.hp,
                life_max,
            ) {
                Some(b) => b,
                None => continue,
            };
            let ratio = (rp.hp as f32 / life_max.max(1) as f32).clamp(0.0, 1.0);
            let rgb = crate::combat_text::bar_color(ratio);
            // `DrawHealthBar(..., 1f, 1.25f, noFlip: true)` (`:77`) still applies
            // `num9 = 0.95f` to RGB and alpha (`Main.cs:22362-22365`). A08-0305.
            let a = 0.95;
            let color = [
                rgb[0] as f32 / 255.0 * a,
                rgb[1] as f32 / 255.0 * a,
                rgb[2] as f32 / 255.0 * a,
                a,
            ];
            let left = dist_pos.x + 26.0 - 18.0 * BAR_SCALE;
            let top = dist_pos.y + 20.0;
            for (is_hb1, src_x, dst_x, width) in
                crate::combat_text::bar_slices(bar.width as i32)
            {
                let sheet = if is_hb1 { hb1 } else { hb2 };
                let uv = lookups.health_bar_uv(
                    sheet,
                    src_x,
                    0,
                    width,
                    crate::combat_text::BAR_HEIGHT as u32,
                );
                r.push_ui_sprite(
                    [left + dst_x as f32 * BAR_SCALE, top],
                    [
                        width as f32 * BAR_SCALE,
                        crate::combat_text::BAR_HEIGHT * BAR_SCALE,
                    ],
                    uv,
                    color,
                );
            }
        }
    }
    // `PlayerOffScreenCache.DrawPlayerHead` (`:54-70`).
    for (rp, pos, _, _, _, measurement) in &off_screen {
        let num2 = -27.0 - (measurement.x - 85.0) / 2.0;
        let mut vec = [pos.x - 22.0 - num2, pos.y - 20.0];
        vec[1] += 8.0;
        let vec = [vec[0].floor(), vec[1].floor()];
        let border = crate::map_player_icons::player_head_borders_color(
            rp.dead, rp.team, rp.hostile, false, local_team, net_mode,
        );
        // C0524: `PlayerOffScreenCache.player` is the live `thePlayer`
        // reference (`NewMultiplayerClosePlayersOverlay.cs:31-33`) — reuse the
        // per-thread scratch snapshot instead of spawning a Player per frame.
        with_overlay_peer(world, rp, |peer| {
            crate::render::entities::draw_player_map_icon(
                r,
                player_assets,
                peer,
                vec,
                0.8,
                border,
                1.0,
            );
        });
    }
}

std::thread_local! {
    /// One reusable scratch `Player` per thread for the overlay's map head
    /// (C0524) — filled from the peer snapshot on every use, never re-spawned
    /// per frame.
    static OVERLAY_PEER_SCRATCH: std::cell::RefCell<Option<Player>> =
        std::cell::RefCell::new(None);
}

/// Runs `f` over the peer's appearance/armor snapshot for the overlay's map
/// head — the same `4 PlayerInfo` + `5 PlayerInventory` fields the world draw
/// applies (`PlayerItemSlotID`: Armor0 = 59, Dye0 = 79). The scratch `Player`
/// is spawned once per thread and refreshed in place (C0524).
fn with_overlay_peer<R>(
    world: &tr_core::World,
    rp: &crate::net::PlayerNet,
    f: impl FnOnce(&Player) -> R,
) -> R {
    OVERLAY_PEER_SCRATCH.with(|cell| {
        let mut guard = cell.borrow_mut();
        let p = guard.get_or_insert_with(|| Player::spawn(world));
        fill_overlay_peer(p, rp);
        f(p)
    })
}

fn fill_overlay_peer(p: &mut Player, rp: &crate::net::PlayerNet) {
    p.facing = rp.facing;
    p.team = rp.team;
    p.dead = rp.dead;
    p.skin_variant = rp.skin_variant;
    p.hair = rp.hair as i32;
    p.hair_dye = rp.hair_dye;
    p.hair_color = [rp.hair_color.0, rp.hair_color.1, rp.hair_color.2];
    p.skin_color = [rp.skin_color.0, rp.skin_color.1, rp.skin_color.2];
    p.eye_color = [rp.eye_color.0, rp.eye_color.1, rp.eye_color.2, 255];
    p.shirt_color = [rp.shirt_color.0, rp.shirt_color.1, rp.shirt_color.2];
    p.under_shirt_color = [
        rp.under_shirt_color.0,
        rp.under_shirt_color.1,
        rp.under_shirt_color.2,
        255,
    ];
    p.pants_color = [rp.pants_color.0, rp.pants_color.1, rp.pants_color.2];
    p.shoe_color = [rp.shoe_color.0, rp.shoe_color.1, rp.shoe_color.2];
    for (i, hide) in p.hide_visible_accessory.iter_mut().enumerate() {
        *hide = (rp.hide_visible_accessory >> i) & 1 != 0;
    }
    let slot_kind = |slot: i16| -> u16 {
        rp.inventory
            .get(&slot)
            .filter(|it| it.kind != 0 && it.stack != 0)
            .map_or(0, |it| it.kind as u16)
    };
    for i in 0..20usize {
        p.equipped[i] = slot_kind(59 + i as i16);
    }
    for i in 0..10usize {
        p.dye_slots[i] = slot_kind(79 + i as i16);
    }
    p.hide_misc = std::array::from_fn(|i| (rp.hide_misc >> i) & 1 != 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Player.cs:764-765` — `NewMessage` parses the markup into snippets
    /// (`ChatManager.ParseMessage(chatText, Color.White)`); the flat `text`
    /// keeps the raw source.
    #[test]
    fn new_message_parses_color_tags_into_snippets() {
        let mut m = OverheadMessage::default();
        m.new_message("[c/FF8000:hi] there", 400);
        assert_eq!(m.text, "[c/FF8000:hi] there");
        assert_eq!(m.time_left, 400);
        assert_eq!(m.snippets.len(), 2);
        assert_eq!(m.snippets[0].text, "hi");
        assert_eq!(m.snippets[0].color, [255, 128, 0]);
        assert_eq!(m.snippets[1].text, " there");
        assert_eq!(m.snippets[1].color, [255, 255, 255]);
    }

    /// `Main.cs:64970` — a live player with a running timer draws; the
    /// dead/expired gates hold, except the hardcore ghost arm
    /// (`!dead || ghost`). (`draw` itself needs a renderer; the gates are
    /// the pure part.)
    #[test]
    fn the_overhead_gates_on_timer_and_life() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&w);
        arm_overhead(&mut p, "hello", [255, 255, 255]);
        assert_eq!(p.chat_overhead.time_left, 400, "Main.cs:1768");
        assert_eq!(p.chat_overhead.text, "hello");
        assert_eq!(p.chat_overhead.color, [255, 255, 255]);
        // The tick decrements (`Player.cs:24732-24735`).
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

    /// `GetChatDrawPosition` (`Main.cs:64960-64963`): the player's top-centre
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

    /// `Main.cs:64974-64976` — the origin is the anchor lifted by half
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

    /// A08-0117 — the overhead bubble's fill pass and the NPC/sign talk-line
    /// fill pass draw `[g:N]` glyph snippets via `draw_chat_glyph`
    /// (`GlyphTagHandler.cs:120-145`), not just a blank 26 px advance.
    /// Source scan: `draw_bubble`/`draw_panel` need a `SpriteRenderer` to run.
    #[test]
    fn a08_0117_glyph_spans_are_drawn_in_bubble_and_panel_fill_passes() {
        let overhead = include_str!("chat_overhead.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let arm = overhead
            .find("ChatSnippetKind::Glyph { index, style } =>")
            .expect("overhead fill glyph arm");
        let tail = &overhead[arm..];
        let call = tail
            .find("super::draw_chat_glyph(")
            .expect("overhead bubble calls draw_chat_glyph");
        assert!(call < 900, "the glyph call sits inside the fill arm");
        let npc = include_str!("npc_chat.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        assert!(npc.contains("ChatSnippetKind::Glyph { index, style } =>"));
        let arm = npc
            .find("ChatSnippetKind::Glyph { index, style } =>")
            .expect("talk-line fill glyph arm");
        let tail = &npc[arm..];
        assert!(
            tail.get(..900)
                .is_some_and(|s| s.contains("super::draw_chat_glyph(")),
            "the NPC talk-line fill arm calls draw_chat_glyph"
        );
    }

    /// A08-0301 — `ItemTagHandler.cs:49` (`32 * 0.75 = 24`) and
    /// `GlyphTagHandler.cs:143` (`26 * 1`) feed `GetStringSize`
    /// (`ChatManager.cs:196-198`): a snippet-only message is 24/26 px tall,
    /// not `Mouse_Text` line_spacing (29).
    #[test]
    fn a08_0301_item_and_glyph_snippets_use_unique_draw_heights() {
        let lookups = Lookups::default();
        let item_spans = crate::chat::parse_message("[i:1]", [255, 255, 255]);
        assert!(
            matches!(&item_spans[0].kind, crate::chat::ChatSnippetKind::Item),
            "item tag parses to an Item span"
        );
        let size = snippets_size(&lookups, &item_spans);
        assert_eq!(size, Vec2::new(24.0, 24.0));
        let glyph_spans = crate::chat::parse_message("[g:3]", [255, 255, 255]);
        assert!(matches!(
            &glyph_spans[0].kind,
            crate::chat::ChatSnippetKind::Glyph { index: 3, .. }
        ));
        let size = snippets_size(&lookups, &glyph_spans);
        assert_eq!(size, Vec2::new(26.0, 26.0));
    }

    /// A08-0302 — `NewMultiplayerClosePlayersOverlay.cs:126-134`: active
    /// team peers list; plain dead ones skip; a ghost teammate
    /// (`control_flags_b` bit 6 = `Player.ghost`) and a teammate
    /// `spectating == myPlayer` stay; `team == 0` bails unless spectating.
    #[test]
    fn a08_0302_close_player_gate_keeps_ghosts_and_spectators() {
        let mut rp = crate::net::PlayerNet::default();
        rp.active = true;
        rp.team = 1;
        assert_eq!(close_player_gate(&rp, 0, 1), Some(true));
        rp.dead = true;
        assert_eq!(close_player_gate(&rp, 0, 1), Some(false), "dead skips");
        rp.control_flags_b.set(6, true);
        assert_eq!(
            close_player_gate(&rp, 0, 1),
            Some(true),
            "dead ghost teammate stays"
        );
        rp.control_flags_b.set(6, false);
        rp.spectating = 0;
        assert_eq!(
            close_player_gate(&rp, 0, 1),
            Some(true),
            "dead teammate spectating the local player stays"
        );
        rp.spectating = -1;
        rp.dead = false;
        rp.team = 0;
        assert_eq!(
            close_player_gate(&rp, 0, 0),
            None,
            "team 0 non-spectator ends the walk"
        );
        rp.spectating = 0;
        assert_eq!(close_player_gate(&rp, 0, 0), Some(true));
        rp.spectating = -1;
        rp.active = false;
        assert_eq!(close_player_gate(&rp, 0, 0), Some(false), "inactive skips");
    }

    /// A08-0303 — `PlayerOffScreenCache.DrawPlayerName` (`:49-52`) uses
    /// `ChatManager.DrawColorCodedStringWithShadow` whose shadow alpha is
    /// `namePlateColor.A` (`ChatManager.cs:337`), so the off-screen name
    /// border is drawn with `draw_border_string_faded`; the distance label
    /// (`:81-89`, `Color.Black`) stays opaque `draw_border_string`.
    #[test]
    fn a08_0303_offscreen_name_uses_faded_border() {
        let prod = include_str!("chat_overhead.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let name_at = prod
            .find("// `PlayerOffScreenCache.DrawPlayerName`")
            .expect("name arm");
        let dist_at = prod
            .find("// `PlayerOffScreenCache.DrawPlayerDistance`")
            .expect("distance arm");
        let name_arm = &prod[name_at..dist_at];
        assert!(name_arm.contains("text::draw_border_string_faded("));
        assert!(!name_arm.contains("text::draw_border_string("));
        let dist_arm = &prod[dist_at..];
        let dist_end = dist_arm
            .find("// `PlayerOffScreenCache.DrawLifeBar`")
            .expect("life bar arm follows");
        assert!(dist_arm[..dist_end].contains("text::draw_border_string("));
    }

    /// A08-0304 — `PlayerOffScreenCache` floors the name-plate anchor and the
    /// distance-label anchor once at cache construction
    /// (`NewMultiplayerClosePlayersOverlay.cs:37,41`), after deriving the
    /// distance position from the unfloored anchor (`:143-151`), so the name,
    /// distance label, life bar and head use the floored anchors and the head
    /// still floors after subtracting the fractional `num2` (`:60-63`).
    #[test]
    fn a08_0304_offscreen_anchors_are_floored_at_cache_insert() {
        let prod = include_str!("chat_overhead.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let start = prod
            .find("let dist_pos = Vec2::new(")
            .expect("off-screen distance position");
        let block = &prod[start..];
        let push = block.find("off_screen.push((rp, pos, dist_pos").expect("off-screen push");
        let block = &block[..push];
        assert!(block.contains("(pos.x - num5).floor()"));
        assert!(block.contains("(pos.y + measurement.y / 2.0 - dh / 2.0 - 20.0).floor()"));
        assert!(block.contains("pos.x = pos.x.floor();"));
        assert!(block.contains("pos.y = pos.y.floor();"));
        let name_at = prod
            .find("// `PlayerOffScreenCache.DrawPlayerName`")
            .expect("name arm");
        let dist_at = prod
            .find("// `PlayerOffScreenCache.DrawPlayerDistance`")
            .expect("distance arm");
        assert!(prod[name_at..dist_at].contains("let p = [pos.x, pos.y];"));
        let bar_at = prod
            .find("// `PlayerOffScreenCache.DrawLifeBar`")
            .expect("life bar arm");
        let dist_arm = &prod[dist_at..bar_at];
        assert!(dist_arm.contains("let p = [dist_pos.x, dist_pos.y];"));
        let head_at = prod
            .find("// `PlayerOffScreenCache.DrawPlayerHead`")
            .expect("head arm");
        assert!(prod[head_at..].contains("let vec = [vec[0].floor(), vec[1].floor()];"));
    }

    /// A08-0305 — `DrawHealthBar(vector.X, vector.Y, ..., 1f, 1.25f,
    /// noFlip: true)` (`NewMultiplayerClosePlayersOverlay.cs:77`) applies
    /// `num9 = 0.95f` to RGB and alpha (`Main.cs:22362-22365`).
    #[test]
    fn a08_0305_offscreen_life_bar_applies_095_multiply() {
        let prod = include_str!("chat_overhead.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let start = prod
            .find("// `PlayerOffScreenCache.DrawLifeBar`")
            .expect("life bar arm");
        let end = prod[start..]
            .find("// `PlayerOffScreenCache.DrawPlayerHead`")
            .expect("head arm follows")
            + start;
        let arm = &prod[start..end];
        assert!(arm.contains("let a = 0.95;"));
        assert!(arm.contains("rgb[0] as f32 / 255.0 * a,"));
        assert!(arm.contains("rgb[1] as f32 / 255.0 * a,"));
        assert!(arm.contains("rgb[2] as f32 / 255.0 * a,"));
        let color_at = arm.find("let color = [").expect("bar colour literal");
        let color = &arm[color_at..];
        let close = color.find("];").expect("bar colour close");
        assert!(
            color[..close].contains("\n                a,"),
            "alpha carries the 0.95 multiply, not 1.0"
        );
    }

    /// C0524 (`NewMultiplayerClosePlayersOverlay.cs:31-33,54-70`): the C#
    /// `PlayerOffScreenCache` keeps the live `thePlayer` reference, so the
    /// overlay's map head must not call `Player::spawn(world)` per peer per
    /// frame. The scratch `Player` is reused across calls and refreshed from
    /// each peer snapshot.
    #[test]
    fn a5_c0524_overlay_peer_reuses_scratch_snapshot() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut rp = crate::net::PlayerNet::default();
        rp.facing = -1;
        rp.team = 2;
        rp.hair = 7;
        rp.hide_visible_accessory = 0b101;
        rp.hide_misc = 0b10;
        let first_ptr = with_overlay_peer(&w, &rp, |p| {
            assert_eq!(p.facing, -1);
            assert_eq!(p.team, 2);
            assert_eq!(p.hair, 7);
            assert!(p.hide_visible_accessory[0]);
            assert!(!p.hide_visible_accessory[1]);
            assert!(p.hide_visible_accessory[2]);
            assert!(!p.hide_misc[0]);
            assert!(p.hide_misc[1]);
            p as *const Player
        });
        rp.facing = 1;
        rp.hair = 9;
        let (second_ptr, facing, hair) =
            with_overlay_peer(&w, &rp, |p| (p as *const Player, p.facing, p.hair));
        assert_eq!(first_ptr, second_ptr, "the scratch Player is reused");
        assert_eq!((facing, hair), (1, 9), "fields refresh from the snapshot");
    }

    /// C0975 — `Main.DrawPlayerChatBubbles` (`Main.cs:64967`) walks
    /// `Main.player[0..255]`; the port's `remote_players` is a `HashMap`, so
    /// the bubble draw must iterate its peers sorted by slot id for a
    /// deterministic slot order (and deterministic overlap z-order).
    #[test]
    fn a5_c0975_remote_overhead_peers_are_sorted_by_slot() {
        let mut map = std::collections::HashMap::new();
        for id in [9u32, 2, 7, 5, 11] {
            map.insert(id, crate::net::PlayerNet { id, ..Default::default() });
        }
        // Repeat to defeat any incidental hash order.
        for _ in 0..8 {
            let ids: Vec<u32> = sorted_remote_players(&map).iter().map(|rp| rp.id).collect();
            assert_eq!(ids, vec![2, 5, 7, 9, 11]);
        }
        assert!(sorted_remote_players(&std::collections::HashMap::new()).is_empty());
        let prod = include_str!("chat_overhead.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production half");
        let draw_at = prod.find("pub(crate) fn draw(").expect("overhead draw");
        let draw_end = prod[draw_at..]
            .find("fn sorted_remote_players(")
            .expect("sorted_remote_players follows")
            + draw_at;
        let draw_body = &prod[draw_at..draw_end];
        assert!(
            draw_body.contains("sorted_remote_players(remote_players)"),
            "the bubble draw walks peers in slot order, not HashMap order"
        );
        assert!(!draw_body.contains("remote_players.values()"));
    }
}
