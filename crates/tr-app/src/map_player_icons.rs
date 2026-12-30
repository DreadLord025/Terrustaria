//! The map's player pins, death markers, misc icons and revenge markers —
//! the `Main.DrawMap` passes the icon layers (`map_layers.rs`) and the NPC
//! heads (`map_npc_icons.rs`) sit between:
//!
//! - `Main.DrawPlayerMapIcon_CanBeSeen` (`Main.cs:57608-57629`) + the
//!   255-player head loops (fullscreen `:57461-57507`, minimap
//!   `:57232-57288`) — the local head rides
//!   `render/entities.rs::draw_player_map_icon`; the remote peers draw the
//!   same composite through their `PlayerNet` snapshots (the
//!   `render/tiles.rs:1218` convention).
//! - `Main.DrawPlayerDeathMarker` (`Main.cs:58041-58060`) + the
//!   `showLastDeath` loops (`:57508-57514`, `:57263-57287`) — the
//!   `MapDeath` cross and the `Game.PlayerDeathTime` hover.
//! - `Main.DrawMiscMapIcons` (`Main.cs:58062-58144`): the Potion-of-Return
//!   home/exit portals (`Extra_175`/`Extra_173`) and the last-hit golf
//!   ball (`Extra_176` + the ball's own projectile frame).
//! - `CoinLossRevengeSystem.RevengeMarker.DrawMapIcon`
//!   (`CoinLossRevengeSystem.cs:265-290`) + `DrawMapIcons` (`:506-520`) —
//!   the coin-tier marker over the cached carrier's despawn spot.
//!
//! W4-e17 draw-side lane. The `MapOverlayDrawContext` transform
//! (`(position - mapPosition) * mapScale + mapOffset`) is shared with
//! `map_layers.rs`; the misc passes truncate the transformed position via
//! `Utils.Floor` (`Main.cs:58079`/`:58103`/`:58127`) and clip through
//! `Rectangle.Contains(point)` — the half-open `[x, x+w)` integer test.

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::net::PlayerNet;
use crate::player::Player;
use crate::revenge::RevengeMarker;

/// `Main.teamColor` (`Main.cs:6942-6947`): the six team border colours.
pub(crate) const TEAM_COLORS: [[f32; 4]; 6] = [
    [1.0, 1.0, 1.0, 1.0],
    [218.0 / 255.0, 59.0 / 255.0, 59.0 / 255.0, 1.0],
    [59.0 / 255.0, 218.0 / 255.0, 85.0 / 255.0, 1.0],
    [59.0 / 255.0, 149.0 / 255.0, 218.0 / 255.0, 1.0],
    [242.0 / 255.0, 221.0 / 255.0, 100.0 / 255.0, 1.0],
    [224.0 / 255.0, 100.0 / 255.0, 242.0 / 255.0, 1.0],
];

/// `Main.OurFavoriteColor` (`Main.cs:892`) — the unity-potion team-hover head
/// border on the fullscreen map (`Main.cs:57499-57500`, A07-0036).
pub(crate) const OUR_FAVORITE_COLOR: [f32; 4] = [1.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];

/// `Main.GetPlayerHeadBordersColor` (`Main.cs:58215-58234`). `net_mode` is
/// 0 singleplayer / 1 client / 2 host; `dead`, `team` and `hostile` are the
/// peer's own synced values (`PlayerNet.dead`/`team`/`hostile`, net.rs). The
/// map callers gate `!dead` before drawing the head, so the dead row here is
/// the shared default's Transparent arm (`:58217-58220`).
pub(crate) fn player_head_borders_color(
    dead: bool,
    team: i32,
    hostile: bool,
    is_local: bool,
    local_team: i32,
    net_mode: i32,
) -> [f32; 4] {
    // `:58217-58220`: ghost/dead → Transparent (the port has no ghosts).
    if dead {
        return [0.0; 4];
    }
    // `:58221-58224`: singleplayer → teamColor[0] (White).
    if net_mode == 0 {
        return TEAM_COLORS[0];
    }
    let t = team.clamp(0, 5) as usize;
    if is_local {
        return TEAM_COLORS[t];
    }
    // `:58229-58232`: a hostile peer outside the local team → Transparent.
    if hostile && (team != local_team || team == 0) {
        return [0.0; 4];
    }
    TEAM_COLORS[t]
}

/// `Main.DrawPlayerMapIcon_CanBeSeen` (`Main.cs:57608-57629`): the local
/// player always; a peer needs `active && !ShouldNotDraw` (the port's
/// snapshots are active by construction; `ShouldNotDraw` is
/// `invis && itemAnimation == 0`, `Player.cs:3989-4002`, with `invis` set by
/// the Invisibility buff 10, `Player.cs:10064-10067` — A07-0047), then the
/// hostile/team gates. Callers pass the peer's synced
/// `PlayerNet.hostile`/`team` and `has_live_buff(10)`/`item_animation` and
/// skip `rp.dead` before drawing (`Main.cs:57247` minimap, `:57177` overlay,
/// `:57463-57466` fullscreen).
pub(crate) fn player_map_icon_can_be_seen(
    is_local: bool,
    hostile: bool,
    team: i32,
    local_hostile: bool,
    local_team: i32,
    invis: bool,
    item_animation: i16,
) -> bool {
    if is_local {
        return true;
    }
    // `Main.cs:57616-57619`: `!player2.active || player2.ShouldNotDraw`
    // (`Player.cs:3989-4002`; remote peers are never dolls, so the
    // `!isDisplayDollOrInanimate` / `!isHatRackDoll` arm always holds).
    if invis && item_animation == 0 {
        return false;
    }
    if !local_hostile && !hostile {
        return true;
    }
    team == local_team && team != 0
}

/// The fullscreen head-loop position (`Main.cs:57467-57475`): the C#
/// left-to-right order over `num`/`num2` (the map origin), `num12/13 = 0`.
/// `center_px` is `position + (width/2, gfxOffY + height/2)`.
pub(crate) fn fullscreen_pin_pos(center_px: [f32; 2], origin: [f32; 2], scale: f32) -> [f32; 2] {
    let x = center_px[0] / 16.0 * scale + origin[0] - 6.0 - 10.0 * scale;
    let y = center_px[1] / 16.0 * scale + origin[1] - 2.0 - (2.0 - scale / 5.0 * 2.0)
        - 10.0 * scale;
    [x, y]
}

/// The fullscreen head hover rect (`Main.cs:57476-57479`): the 28×28 box
/// at `(pos + (4, 2)) - 14 * headScale`.
///
/// The minimap remote-peer caller (`app/frame/draw.rs`) passes the RAW
/// `pin`/`num46` and compares the raw-truncated mouse
/// (`Main.cs:57253-57257` / `:57028-57029`, c1704) — this helper's
/// unscaled constants are exact there. The fullscreen callers are exact too.
pub(crate) fn head_hover_rect(pos: [f32; 2], head_scale: f32) -> [f32; 4] {
    [
        pos[0] + 4.0 - 14.0 * head_scale,
        pos[1] + 2.0 - 14.0 * head_scale,
        28.0 * head_scale,
        28.0 * head_scale,
    ]
}

/// The inclusive hover test the head/death loops use (`Main.cs:57257`,
/// `:57283`, `:57486`, `:58055-58059`): `mouse >= min && mouse <= max` on
/// the float rect.
pub(crate) fn hover_inclusive(rect: [f32; 4], mouse: Vec2) -> bool {
    mouse.x >= rect[0]
        && mouse.x <= rect[0] + rect[2]
        && mouse.y >= rect[1]
        && mouse.y <= rect[1] + rect[3]
}

/// `Rectangle.Contains(Point)` (XNA): the half-open integer test —
/// `(int)point` inside `[x, x+w) × [y, y+h)`. The misc/revenge passes clip
/// and hover through it (`Main.cs:58080`/`:58085`,
/// `CoinLossRevengeSystem.cs:270`/`:289`).
pub(crate) fn rect_contains_point(rect: [f32; 4], p: [f32; 2]) -> bool {
    let (x, y) = (p[0] as i32, p[1] as i32);
    let (rx, ry) = (rect[0] as i32, rect[1] as i32);
    x >= rx && x < rx + rect[2] as i32 && y >= ry && y < ry + rect[3] as i32
}

/// C# `-LocalPlayer.height / 2` (`Main.cs:58076`/`:58100`): integer division
/// truncating toward zero, so an odd height (e.g. 67 with heightBoost 25)
/// gives -33, not -33.5 (A5 C0767).
fn portal_height_offset(player_height: f32) -> f32 {
    (-(player_height as i32) / 2) as f32
}

/// `Utils.Floor(Vector2)` (`Utils.cs:1782-1787`): `vec.X = (int)vec.X` —
/// TRUNCATION toward zero, NOT `Math.Floor`; the two differ only for
/// negative coordinates. The misc portal/golf positions ride it
/// (`Main.cs:58079`/`:58103`/`:58127`). W4-f29 fix F3 (research/140 §3).
pub(crate) fn utils_floor(v: [f32; 2]) -> [f32; 2] {
    [v[0] as i32 as f32, v[1] as i32 as f32]
}

/// `Main.cs:57028-57029`: the minimap branch truncates the logical mouse into
/// the raw transform space (`(int)(mouse * (1f / MapScale))`) before the
/// map-icon hover tests; `fold` is `Main.MapScale` there and `1.0` for the
/// fullscreen/overlay passes (already raw). `Rectangle.Contains(Point)`
/// truncates the point too, so the returned integer-valued Vec2 is exact.
fn raw_hover_mouse(mouse: Vec2, fold: f32) -> Vec2 {
    let inv = 1.0 / fold;
    Vec2::new((mouse.x * inv) as i32 as f32, (mouse.y * inv) as i32 as f32)
}

/// `Utils.CenteredRectangle` (`Utils.cs:961-964`): the `(int)` truncations
/// on the corner AND the size.
pub(crate) fn centered_rect(center: [f32; 2], size: [f32; 2]) -> [f32; 4] {
    [
        // `(int)(center - size/2)` — truncate toward zero, not round
        // (`Utils.cs:963`).
        (center[0] - size[0] / 2.0) as i32 as f32,
        (center[1] - size[1] / 2.0) as i32 as f32,
        size[0] as i32 as f32,
        size[1] as i32 as f32,
    ]
}

/// The minimap head-loop position (`Main.cs:57238-57246`), in the RAW
/// transform space (the `Matrix.CreateScale(Main.MapScale)` batch,
/// `Main.cs:56822`/`:56833-56836`, is applied afterwards by the caller via
/// `minimap_scaled_pos` in `app/frame/draw.rs`): `((center)/16 - left/top) *
/// num5 + origin - (6, 6 + (2 - num5/5*2)) + sub`. The `-6` and
/// `-(2 - num5/5*2)` constants sit INSIDE the raw value, so they are scaled
/// by `MapScale` along with the rest (c0741): the caller multiplies the
/// WHOLE result by `MapScale` (the `minimap_origin_raw` convention).
pub(crate) fn minimap_pin_pos(
    center_px: [f32; 2],
    left_top: [f32; 2],
    origin: [f32; 2],
    sub: [f32; 2],
    scale: f32,
) -> [f32; 2] {
    let x = (center_px[0] / 16.0 - left_top[0]) * scale + origin[0] - 6.0 + sub[0];
    let y = (center_px[1] / 16.0 - left_top[1]) * scale + origin[1] - 6.0
        - (2.0 - scale / 5.0 * 2.0)
        + sub[1];
    [x, y]
}

/// The minimap head gate (`Main.cs:57247`): strictly inside the panel
/// inset `(6, 6)`..`(width-16, height-14)`. The C# compares both sides in
/// the pre-`MapScale` transform space; `panel` is the already-scaled 240 px
/// minimap rect, so `Main.MapScale == panel width / 240` and the raw insets
/// ride that factor.
pub(crate) fn minimap_head_gate(pos: [f32; 2], panel: [f32; 4]) -> bool {
    let s = panel[2] / 240.0;
    pos[0] > panel[0] + 6.0 * s
        && pos[0] < panel[0] + panel[2] - 16.0 * s
        && pos[1] > panel[1] + 6.0 * s
        && pos[1] < panel[1] + panel[3] - 14.0 * s
}

/// The minimap death gate (`Main.cs:57274`): the `(8, 8)`..`(w-18, h-16)`
/// inset — different from the head gate's, scaled by `Main.MapScale` like it.
pub(crate) fn minimap_death_gate(pos: [f32; 2], panel: [f32; 4]) -> bool {
    let s = panel[2] / 240.0;
    pos[0] > panel[0] + 8.0 * s
        && pos[0] < panel[0] + panel[2] - 18.0 * s
        && pos[1] > panel[1] + 8.0 * s
        && pos[1] < panel[1] + panel[3] - 16.0 * s
}

/// The death-marker position (`Main.DrawPlayerDeathMarker`,
/// `Main.cs:58041-58049`): `(lastDeath/16 - left/top) * scale + origin -
/// (0, 2 - scale/5*2) - 10*scale`. The minimap loop's inline copy
/// (`Main.cs:57267-57273`) adds `sub` instead of the `-10*scale` inset pair —
/// `sub` already carries it there (`num3/num4` are the raw origin) — and,
/// like [`minimap_pin_pos`], computes in RAW transform space: the `-2`
/// constant is inside the raw value and the caller multiplies the WHOLE
/// result by `Main.MapScale` (`minimap_scaled_pos`, `Main.cs:56833-56836`;
/// c0742).
pub(crate) fn death_marker_pos(
    death_px: [f32; 2],
    left_top: [f32; 2],
    origin: [f32; 2],
    scale: f32,
    inset: [f32; 2],
) -> [f32; 2] {
    let x = (death_px[0] / 16.0 - left_top[0]) * scale + origin[0] - inset[0];
    let y = (death_px[1] / 16.0 - left_top[1]) * scale + origin[1]
        - (2.0 - scale / 5.0 * 2.0)
        - inset[1];
    [x, y]
}

/// `Color.White * ((float)b / 255f)` where the C# caller hands
/// `DrawPlayerDeathMarker` the quantized byte `b = (byte)(255f * alpha)`
/// (`Main.cs:57048`/`:57086`, `:57276`/`:58050`): XNA premultiplies all four
/// channels, so rgb = alpha = b/255, not white (A5 C0766).
fn death_marker_color(alpha: f32) -> [f32; 4] {
    let a = (255.0 * alpha) as u8 as f32 / 255.0;
    [a, a, a, a]
}

/// `Main.DrawPlayerDeathMarker`'s draw (`Main.cs:58050`): the whole
/// `MapDeath` sheet centred on `pos` at `head_scale`, `White * alpha`.
/// Returns the hover answer — the 28×28 box at `(4, 2) - 14*headScale`
/// (`:58051-58059`, NO further shift). The minimap's INLINE copy
/// (`:57277-57280`) additionally subtracts 4 on both axes (net `(0, -2)`);
/// `minimap` selects that arm. W4-f29 fix F5 (research/140 §3): the
/// fullscreen box must NOT ride the minimap's −4/−4.
/// Returns the hover answer (`:58051-58059` — the 28×28 box shifted
/// `(4, 2) - 14*headScale`, then `-4` on both axes: net `(0, -2)`).
pub(crate) fn draw_death_marker(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: [f32; 2],
    head_scale: f32,
    alpha: f32,
    mouse: Vec2,
    minimap: bool,
) -> bool {
    let Some(sheet) = lookups.map_death else {
        return false;
    };
    let Some(uv) = lookups.hud_uv(Some(&sheet)) else {
        return false;
    };
    let size = [sheet.width as f32 * head_scale, sheet.height as f32 * head_scale];
    let color = death_marker_color(alpha);
    r.push_ui_sprite(
        [pos[0] - size[0] * 0.5, pos[1] - size[1] * 0.5],
        size,
        uv,
        color,
    );
    // `:58051-58052`: num3 = num + 4 - 14*s, num4 = num2 + 2 - 14*s. The
    // `num3 -= 4; num4 -= 4` pair exists ONLY in the minimap inline copy
    // (`:57279-57280`) — the fullscreen fn has no such lines (W4-f29 F5).
    hover_inclusive(death_hover_rect(pos, head_scale, minimap), mouse)
}

/// The death-marker hover box: fullscreen `pos + (4, 2) - 14*s`
/// (`Main.cs:58051-58054`), minimap the same minus 4 on both axes
/// (`:57277-57280`); the overlay's inline copy passes `minimap = true` too
/// (`:57193-57207`, identity transform). W4-f29 fix F5.
///
/// The minimap callers (`app/frame/draw.rs`) pass the RAW `pos`/`num46`
/// and compare the raw-truncated mouse (`Main.cs:57277-57283` /
/// `:57028-57029`, c1705/c1706); the fullscreen caller passes the
/// transformed coordinates and the logical mouse, which are exact.
pub(crate) fn death_hover_rect(pos: [f32; 2], head_scale: f32, minimap: bool) -> [f32; 4] {
    let shift = if minimap { 4.0 } else { 0.0 };
    [
        pos[0] + 4.0 - 14.0 * head_scale - shift,
        pos[1] + 2.0 - 14.0 * head_scale - shift,
        28.0 * head_scale,
        28.0 * head_scale,
    ]
}

/// `Game.PlayerDeathTime` ("{0} died {1} ago", `Main.cs:57297`/`57518`): the
/// non-abbreviated `Lang.LocalizedDuration(DateTime.Now - lastDeathTime,
/// abbreviated: false, showAllAvailableUnits: false)` called with the full
/// `TimeSpan`, whose round-up compares the fractional duration (`Lang.cs:1195`,
/// `:1223`, `:1248`) — the sub-second remainder rides into the helper.
pub(crate) fn death_hover_text(name: &str, last_death: std::time::SystemTime) -> String {
    let elapsed = std::time::SystemTime::now()
        .duration_since(last_death)
        .unwrap_or_default();
    crate::lang::text_args(
        "Game.PlayerDeathTime",
        &[
            name.to_string(),
            crate::ui::resources::localized_duration_full_frac(
                elapsed.as_secs() as i64,
                elapsed.subsec_nanos() > 0,
                false,
            ),
        ],
    )
}

/// Build a peer's display player from its snapshot — the map twin of
/// `render/tiles.rs`'s remote draw. The map head position uses
/// `player[k].position` ONLY (no `netOffset`): `Main.cs:57467-57468`
/// (fullscreen), `:57238-57239` (minimap), `:57179-57180` (overlay) —
/// `netOffset` is the client-side smoothing lag and is added for the
/// world draw, not the map (`c1770`).
///
/// A07-0048: the head draw reads the peer's full synced `Main.player[k]`,
/// so the `4 PlayerInfo` look and `5 PlayerInventory` armour/dye rows are
/// copied exactly like `render/tiles.rs::remote_draw_player`, and the synced
/// mount (`13 PlayerState` bitsByte27 bit 7, `MessageBuffer.cs:1073-1080`)
/// is applied for its resized hitbox / `HeightMapOffset`.
pub(crate) fn remote_pin_player(world: &tr_core::World, rp: &PlayerNet) -> Player {
    let mut p = Player::spawn(world);
    // `4 PlayerInfo` appearance (`MessageBuffer.cs:322-347`), same block as
    // `render/tiles.rs` (`remote_draw_player`).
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
    p.hide_misc = std::array::from_fn(|i| (rp.hide_misc >> i) & 1 != 0);
    // `5 PlayerInventory` armour (59..78) / dye (79..88) rows
    // (`PlayerItemSlotID.Armor0`/`Dye0`).
    let slot_kind = |slot: i16| -> u16 {
        rp.inventory
            .get(&slot)
            .filter(|it| it.kind != 0 && it.stack != 0)
            .map_or(0, |it| it.kind as u16)
    };
    for i in 0..20usize {
        p.equipped[i] = slot_kind(59 + i as i16);
        p.equipped_prefix[i] = rp
            .inventory
            .get(&(59 + i as i16))
            .map_or(0, |it| it.prefix as u16);
    }
    for i in 0..10usize {
        p.dye_slots[i] = slot_kind(79 + i as i16);
    }
    // `Player.UpdateVisibleAccessories` face split (`Player.cs:37271-37289`):
    // the map head reads `player.face`/`face_head` for the face accessories.
    let acc = crate::render::player_layers::visible_accessory_slots(&p);
    p.face = acc.face;
    p.face_head = acc.face_head;
    p.face_mask = acc.face_mask;
    p.coat = acc.coat;
    // Buff 10 sets `invis` (`Player.cs:10064-10067`), read by the map head's
    // `hatHair` !invis gate.
    p.invis = rp.has_live_buff(10);
    // `MessageBuffer.cs:1073-1080`: `SetMount(type)` while flags_b bit 7 is
    // set; `set_mount` re-anchors the resized box, so `x`/`y` are re-seated on
    // the synced position below (the C# synced position is already post-resize).
    // A5 C0245: type 0 is Rudolph (`MountID.Rudolph = 0`, `MountID.cs:36`),
    // a valid mount — `Mount.SetMount` (`Mount.cs:6271`) only rejects
    // `_type == m || m <= -1 || m >= MountID.Count` — so the bit alone gates
    // the call, never `mount_type != 0`.
    if rp.control_flags_b.get(7) {
        p.set_mount(rp.mount_type as i32, false);
    }
    let rx = rp.x;
    let ry = rp.y;
    p.x = rx;
    p.y = ry;
    p.prev_x = rx;
    p.prev_y = ry;
    p.vx = rp.vx;
    p.vy = rp.vy;
    p.facing = rp.facing;
    p.on_ground = rp.on_ground;
    p.leg_frame = rp.leg_frame;
    p.body_frame = rp.body_frame;
    p.gfx_off_y = 0.0;
    p
}

/// `Main.DrawMiscMapIcons` (`Main.cs:58062-58067`): the three passes in
/// order — the Potion-of-Return home portal, the exit portal, the last-hit
/// golf ball. `map_top_left`/`map_offset` are the C#'s
/// `mapTopLeft`/`mapX2Y2AndOff` pair (fullscreen: `Vector2.Zero` / the
/// `num - 10*scale` origin; minimap: `(num12, num13)` / `(num3+num10,
/// num4+num11)`) in RAW transform space; `fold` is `Main.MapScale` on the
/// minimap (applied to the floored draw position/size) and `1.0` elsewhere
/// (c6515/c6516). Returns the hovered marker's text.
pub(crate) struct MiscIconInputs<'a> {
    pub player: Option<&'a Player>,
    /// `Main.LocalGolfState.GetLastHitBall()` — the re-validated snapshot
    /// (`GolfState.cs:102-109`), resolved by the caller against the pool.
    pub golf_ball: Option<tr_core::golf_state::GolfBall>,
    pub mouse: Vec2,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_misc_map_icons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    inputs: &MiscIconInputs,
    map_top_left: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    fold: f32,
) -> Option<String> {
    let mut text = None;
    // `Main.cs:57028-57029`: the minimap mouse is truncated into the raw
    // transform space (`(int)(mouse / MapScale)`); `fold == 1.0` elsewhere.
    let mouse = raw_hover_mouse(inputs.mouse, fold);
    // `DrawMapIcons_PotionOfReturnHomePosition` (`:58093-58115`).
    if let Some(p) = inputs.player {
        if let Some(home) = p.potion_of_return_home_position {
            if let Some(t) = draw_return_portal(
                r, lookups, lookups.extra_175, home, p.height,
                map_top_left, map_offset, clip, map_scale, draw_scale, fold,
                mouse, "GameUI.PotionOfReturnHomePortal",
            ) {
                text = Some(t);
            }
        }
        // `DrawMapIcons_PotionOfReturnAppearAfterUsePosition` (`:58069-58091`).
        if let Some(exit) = p.potion_of_return_original_use_position {
            if let Some(t) = draw_return_portal(
                r, lookups, lookups.extra_173, exit, p.height,
                map_top_left, map_offset, clip, map_scale, draw_scale, fold,
                mouse, "GameUI.PotionOfReturnExitPortal",
            ) {
                text = Some(t);
            }
        }
    }
    // `DrawMapIcons_LastGolfballHit` (`:58117-58144`).
    if let Some(ball) = inputs.golf_ball {
        if let Some(t) = draw_golf_marker(
            r, lookups, &ball, map_top_left, map_offset, clip, map_scale,
            draw_scale, fold, mouse,
        ) {
            text = Some(t);
        }
    }
    text
}

/// One Potion-of-Return portal (`Main.cs:58069-58091` / `:58093-58115`):
/// `((pos + (0, -height/2)) / 16 - mapTopLeft) * mapScale + offset`,
/// FLOORED IN RAW TRANSFORM SPACE (c6515); the clip is
/// `Rectangle.Contains(point)` in that raw space; the sheet draws
/// centred (`origin = size/2`) at `drawScale`, White, under the trailing
/// `fold` (`Main.MapScale`) scale; the hover is
/// `Utils.CenteredRectangle(vector, size * drawScale)` against the raw mouse.
#[allow(clippy::too_many_arguments)]
fn draw_return_portal(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<tr_render::SheetRect>,
    pos: (f32, f32),
    player_height: f32,
    map_top_left: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    fold: f32,
    mouse: Vec2,
    hover_key: &str,
) -> Option<String> {
    let sheet = sheet?;
    let uv = lookups.hud_uv(Some(&sheet))?;
    // `:58079`/`:58103`: `Utils.Floor` is `(int)` TRUNCATION toward zero
    // (`Utils.cs:1782-1787` `vec.X = (int)vec.X`), NOT `Math.Floor` — the
    // two differ for negative coordinates. W4-f29 fix F3 (research/140 §3).
    // c6515: the floor runs in RAW transform space, before the
    // `Matrix.CreateScale(MapScale)` batch scales the floored result.
    // A5 C0767: C# `-LocalPlayer.height / 2` is integer division (height is
    // an int), so an odd height 67 gives -33, not -33.5.
    let height_offset = portal_height_offset(player_height);
    let v = utils_floor([
        ((pos.0) / 16.0 - map_top_left[0]) * map_scale + map_offset[0],
        ((pos.1 + height_offset) / 16.0 - map_top_left[1]) * map_scale + map_offset[1],
    ]);
    if let Some(c) = clip {
        if !rect_contains_point(c, v) {
            return None;
        }
    }
    let size = [sheet.width as f32, sheet.height as f32];
    let drawn = [size[0] * draw_scale, size[1] * draw_scale];
    let scaled_pos = [v[0] * fold, v[1] * fold];
    let scaled_size = [drawn[0] * fold, drawn[1] * fold];
    r.push_ui_sprite(
        [
            scaled_pos[0] - scaled_size[0] * 0.5,
            scaled_pos[1] - scaled_size[1] * 0.5,
        ],
        scaled_size,
        uv,
        [1.0; 4],
    );
    if rect_contains_point(centered_rect(v, drawn), [mouse.x, mouse.y]) {
        return Some(crate::lang::text(hover_key));
    }
    None
}

/// The last-hit golf ball (`Main.cs:58117-58144`): `Extra_176` (the flag
/// marker) then the ball's own `Projectile[type]` frame 0, both centred on
/// the floored transform of `ball.Center` in RAW transform space (c6515);
/// the hover rect is the MARKER's (`rectangle2` is captured before the ball
/// draw, `:58133`), the text is `Projectile.Name` (`Projectile.cs:526` →
/// `Lang.GetProjectileName`).
#[allow(clippy::too_many_arguments)]
fn draw_golf_marker(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    ball: &tr_core::golf_state::GolfBall,
    map_top_left: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    fold: f32,
    mouse: Vec2,
) -> Option<String> {
    // `:58127`: `Utils.Floor` = `(int)` truncation, not `Math.Floor`
    // (W4-f29 fix F3, research/140 §3).
    let v = utils_floor([
        (ball.center.x / 16.0 - map_top_left[0]) * map_scale + map_offset[0],
        (ball.center.y / 16.0 - map_top_left[1]) * map_scale + map_offset[1],
    ]);
    if let Some(c) = clip {
        if !rect_contains_point(c, v) {
            return None;
        }
    }
    let sheet = lookups.extra_176?;
    let uv = lookups.hud_uv(Some(&sheet))?;
    let size = [sheet.width as f32, sheet.height as f32];
    let drawn = [size[0] * draw_scale, size[1] * draw_scale];
    let scaled_pos = [v[0] * fold, v[1] * fold];
    let scaled_size = [drawn[0] * fold, drawn[1] * fold];
    r.push_ui_sprite(
        [
            scaled_pos[0] - scaled_size[0] * 0.5,
            scaled_pos[1] - scaled_size[1] * 0.5,
        ],
        scaled_size,
        uv,
        [1.0; 4],
    );
    let hover = centered_rect(v, drawn);
    // `:58134-58137`: the ball's own texture, `value.Frame()` = frame 0.
    if let Some((buv, bw, bh)) = lookups.proj_frame(ball.kind as u16, 0) {
        let bs = [bw * draw_scale * fold, bh * draw_scale * fold];
        r.push_ui_sprite(
            [
                scaled_pos[0] - bs[0] * 0.5,
                scaled_pos[1] - bs[1] * 0.5,
            ],
            bs,
            buv,
            [1.0; 4],
        );
    }
    if rect_contains_point(hover, [mouse.x, mouse.y]) {
        return Some(crate::lang::projectile_name(ball.kind));
    }
    None
}

/// `CoinLossRevengeSystem.cs:275-289`: the coin tier ladder — `< 100`
/// copper, `< 10000` silver, `>= 1000000` platinum, else gold.
fn revenge_coin_tier(coins: u64) -> usize {
    if coins < 100 {
        0
    } else if coins < 10_000 {
        1
    } else if coins >= 1_000_000 {
        3
    } else {
        2
    }
}

/// `RevengeMarker.DrawMapIcon` (`CoinLossRevengeSystem.cs:265-290`): the
/// coin tier picks the sheet — `< 100` copper, `< 10000` silver,
/// `>= 1000000` platinum, else gold (`:275-289`; the `MapDeath` assignment at
/// `:272` is dead) — frame `(1, 8)` row 0, centred at `drawScale`, White.
/// The sheet is `TextureAssets.Coin[tier]`, the 1x8 ANIMATION strip
/// (`AssetInitializer.cs:369`), NOT the `Item_71..74` inventory icon —
/// W4-f29 fix F4 (research/140 §3). The clip and hover run in RAW transform
/// space against the raw mouse (`:271-273`/`:289`); the draw is scaled by
/// the trailing `fold` (`Main.MapScale`, c6515/c6516).
/// Returns the hover answer.
pub(crate) fn draw_revenge_map_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    marker: &RevengeMarker,
    map_top_left: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    fold: f32,
    mouse: Vec2,
) -> bool {
    let v = [
        (marker.location.x / 16.0 - map_top_left[0]) * map_scale + map_offset[0],
        (marker.location.y / 16.0 - map_top_left[1]) * map_scale + map_offset[1],
    ];
    if let Some(c) = clip {
        if !rect_contains_point(c, v) {
            return false;
        }
    }
    let tier = revenge_coin_tier(marker.coins_value.max(0) as u64);
    // `TextureAssets.Coin[tier]` — the animation strip, not Item_71..74
    // (`CoinLossRevengeSystem.cs:277`/`:281`/`:285`, W4-f29 fix F4).
    let Some(sheet) = lookups.coin_anim[tier] else {
        return false;
    };
    // `value.Frame(1, 8)` — the first of the 8 animation rows.
    let fh = sheet.height / 8;
    let uv = lookups.health_bar_uv(&sheet, 0, 0, sheet.width, fh);
    let size = [sheet.width as f32, fh as f32];
    let drawn = [size[0] * draw_scale, size[1] * draw_scale];
    let scaled_pos = [v[0] * fold, v[1] * fold];
    let scaled_size = [drawn[0] * fold, drawn[1] * fold];
    r.push_ui_sprite(
        [
            scaled_pos[0] - scaled_size[0] * 0.5,
            scaled_pos[1] - scaled_size[1] * 0.5,
        ],
        scaled_size,
        uv,
        [1.0; 4],
    );
    rect_contains_point(centered_rect(v, drawn), [mouse.x, mouse.y])
}

/// `CoinLossRevengeSystem.DrawMapIcons` (`:506-520`): every marker draws;
/// the LAST hovered one wins (the C# `result` overwrite). Returns its
/// index into `markers`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_revenge_map_icons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    markers: &[RevengeMarker],
    map_top_left: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    mouse: Vec2,
    fold: f32,
) -> Option<usize> {
    let mouse = raw_hover_mouse(mouse, fold);
    let mut hovered = None;
    for (i, m) in markers.iter().enumerate() {
        if draw_revenge_map_icon(
            r, lookups, m, map_top_left, map_offset, clip, map_scale, draw_scale, fold, mouse,
        ) {
            hovered = Some(i);
        }
    }
    hovered
}

/// `Utils.CoinsSplit` (`Utils.cs:1081-1093`): the four denominations,
/// platinum first in the walk (index 3 down to 0).
pub(crate) fn coins_split(count: i64) -> [i64; 4] {
    let mut out = [0i64; 4];
    let mut acc = 0i64;
    let mut unit = 1_000_000i64;
    for i in (0..4).rev() {
        out[i] = (count - acc) / unit;
        acc += out[i] * unit;
        unit /= 100;
    }
    out
}

/// `RevengeMarker.UseMouseOver` (`CoinLossRevengeSystem.cs:292-297`): the
/// hover clears the text and draws `ItemSlot.DrawMoney(sb, "", mouse/drawScale
/// + (-28) + (4, 0), CoinsSplit(coins), horizontal: true)` — `new Vector2(-28f)`
/// is the single-value ctor, so BOTH X and Y shift by -28 (c6519/c6520)
/// (`ItemSlot.cs:3677-3727`): four coin icons at `+ (24*i + 45, 50)` with
/// the stack counts under them (the 999 cap, `:3694-3697`). The empty
/// label's `DrawBorderStringFourWay` draws nothing.
///
/// `ui_scale` is `Main.UIScale`: the C# batch is `UIScaleMatrix`-scaled
/// (`Main.cs:57523-57524`), so every position and size is multiplied by it.
/// The minimap/overlay callers ride the renderer's own HUD scale and pass
/// `1.0`; the fullscreen-map tail pins the renderer's `ui_scale` to 1.0 and
/// passes the applied `Main.UIScale`.
pub(crate) fn draw_revenge_mouse_over(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    coins_value: i32,
    mouse: Vec2,
    draw_scale: f32,
    ui_scale: f32,
) {
    // `CoinLossRevengeSystem.cs:295`: `Main.MouseScreen / drawScale +
    // new Vector2(-28f) + new Vector2(4f, 0f)` — XNA's `Vector2(float)`
    // sets BOTH components (c6519/c6520).
    let base = [mouse.x / draw_scale - 28.0 + 4.0, mouse.y / draw_scale - 28.0];
    let s = ui_scale;
    let split = coins_split(i64::from(coins_value));
    for i in 0..4usize {
        let num = split[3 - i].min(999);
        let v = [base[0] + (24 * i) as f32 + 45.0, base[1] + 50.0];
        // `CoinSlot.DrawItemCoin` (`CoinSlot.cs:254-272`):
        // `TextureAssets.Coin[coinType - 71]`, frame 0 of the 8-row strip,
        // centred, scale 1 (the 1024 size limit never bites a 16px coin).
        // W4-f29 fix F4: the animation strip, not the Item_71..74 icon.
        if let Some(sheet) = lookups.coin_anim[3 - i] {
            let fh = sheet.height / 8;
            let uv = lookups.health_bar_uv(&sheet, 0, 0, sheet.width, fh);
            r.push_ui_sprite(
                [
                    v[0] * s - sheet.width as f32 * 0.5 * s,
                    v[1] * s - fh as f32 * 0.5 * s,
                ],
                [sheet.width as f32 * s, fh as f32 * s],
                uv,
                [1.0; 4],
            );
        }
        // `ItemSlot.cs:3707`: the count at `(v.X - 11, v.Y + lineSpacing*0.75)`,
        // origin `(0, lineSpacing)`, scale 0.75 — the origin shifts the
        // draw up by `lineSpacing * 0.75`, netting `v.Y` (c6521: no
        // `line_spacing` lookup is needed).
        let tx = v[0] - 11.0;
        let ty = v[1];
        let text = num.to_string();
        crate::ui::text::draw_border_string(
            r,
            lookups,
            crate::ui::text::BorderFont::Item,
            tx * s,
            ty * s,
            0.75 * s,
            &[
                [-2.0 * s, 0.0],
                [2.0 * s, 0.0],
                [0.0, -2.0 * s],
                [0.0, 2.0 * s],
            ],
            [1.0; 4],
            &text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:58215-58234`: the border colour chain.
    #[test]
    fn w4_e17_head_borders_follow_the_team_chain() {
        // Singleplayer: White regardless of team.
        assert_eq!(
            player_head_borders_color(false, 3, false, true, 0, 0),
            TEAM_COLORS[0]
        );
        // Dead → Transparent.
        assert_eq!(player_head_borders_color(true, 1, false, true, 1, 1), [0.0; 4]);
        // MP local: own team colour.
        assert_eq!(
            player_head_borders_color(false, 2, false, true, 2, 1),
            TEAM_COLORS[2]
        );
        // MP hostile peer outside the team → Transparent.
        assert_eq!(player_head_borders_color(false, 0, true, false, 2, 1), [0.0; 4]);
        // MP same-team peer keeps the colour even when hostile.
        assert_eq!(
            player_head_borders_color(false, 2, true, false, 2, 1),
            TEAM_COLORS[2]
        );
    }

    /// `Main.cs:57608-57629`: the visibility gates.
    #[test]
    fn w4_e17_can_be_seen_gates() {
        assert!(player_map_icon_can_be_seen(true, true, 0, true, 0, false, 0));
        assert!(player_map_icon_can_be_seen(false, false, 0, false, 0, false, 0));
        // One side hostile, no team → hidden.
        assert!(!player_map_icon_can_be_seen(false, true, 0, false, 0, false, 0));
        assert!(!player_map_icon_can_be_seen(false, false, 0, true, 0, false, 0));
        // Same non-zero team → visible despite hostility.
        assert!(player_map_icon_can_be_seen(false, true, 3, true, 3, false, 0));
        // Team 0 never qualifies.
        assert!(!player_map_icon_can_be_seen(false, true, 0, true, 0, false, 0));
    }

    /// A07-0047 — `Main.cs:57616-57619` + `Player.cs:3989-4002` +
    /// `Player.cs:10064-10067`: a remote peer with the Invisibility buff (10)
    /// and no active item swing (`itemAnimation == 0`) is `ShouldNotDraw` and
    /// hidden before the hostile/team gates; a swing or the local player keeps
    /// the icon. Callers feed `rp.has_live_buff(10)` and `rp.item_animation`.
    #[test]
    fn a07_0047_invisible_peer_without_swing_is_hidden() {
        // Invisible + itemAnimation == 0 → ShouldNotDraw, even when friendly.
        assert!(!player_map_icon_can_be_seen(false, false, 0, false, 0, true, 0));
        // Only the exact `itemAnimation == 0` (`Player.cs:3993`, A07-0047) is
        // `ShouldNotDraw`; a non-zero value (even -1) is not.
        assert!(player_map_icon_can_be_seen(false, false, 0, false, 0, true, -1));
        // The ShouldNotDraw gate precedes the same-team allow arm.
        assert!(!player_map_icon_can_be_seen(false, true, 3, true, 3, true, 0));
        // An active swing (`itemAnimation != 0`) clears ShouldNotDraw.
        assert!(player_map_icon_can_be_seen(false, false, 0, false, 0, true, 15));
        assert!(player_map_icon_can_be_seen(false, true, 3, true, 3, true, 1));
        // The local player always returns true before the peer checks.
        assert!(player_map_icon_can_be_seen(true, true, 0, true, 0, true, 0));
        // Non-invisible peer unaffected.
        assert!(player_map_icon_can_be_seen(false, false, 0, false, 0, false, 0));
        // PlayerNet visibility: buff 10 is live only while its time > 0.
        let mut rp = PlayerNet::default();
        rp.buffs = vec![10];
        assert!(rp.has_live_buff(10));
        rp.item_animation = 0;
        assert!(!player_map_icon_can_be_seen(
            false,
            rp.hostile,
            rp.team,
            false,
            0,
            rp.has_live_buff(10),
            rp.item_animation,
        ));
        // Every draw.rs call site passes the peer's buff-10/itemAnimation state.
        let src = include_str!("app/frame/draw.rs").replace("\r\n", "\n");
        assert_eq!(
            src.matches("rp.has_live_buff(10), rp.item_animation,").count(),
            4,
            "minimap, overlay, fullscreen head and fullscreen death-marker calls"
        );
    }

    /// A07-0048 — `Main.cs:57485`/`:57250`/`:57189` draw the synced
    /// `Main.player[k]`, so `remote_pin_player` carries the same `4 PlayerInfo`
    /// look + `5 PlayerInventory` armour/dye rows as `remote_draw_player`, plus
    /// the synced mount (`MessageBuffer.cs:1073-1080`) for the resized hitbox
    /// (`Main.cs:57467-57468`) and `HeightMapOffset` (`Player.cs:3284-3298`).
    #[test]
    fn a07_0048_remote_pin_copies_synced_appearance_and_mount() {
        let world = tr_core::World::new("a07_0048".into(), 64, 64);
        let mut rp = PlayerNet::default();
        rp.x = 320.0;
        rp.y = 640.0;
        rp.vx = 1.5;
        rp.vy = -0.5;
        rp.facing = -1;
        rp.on_ground = true;
        rp.leg_frame = 5;
        rp.body_frame = 3;
        rp.skin_variant = 2;
        rp.hair = 7;
        rp.hair_dye = 4;
        rp.hair_color = crate::net::Rgb(1, 2, 3);
        rp.skin_color = crate::net::Rgb(4, 5, 6);
        rp.eye_color = crate::net::Rgb(7, 8, 9);
        rp.shirt_color = crate::net::Rgb(10, 11, 12);
        rp.under_shirt_color = crate::net::Rgb(13, 14, 15);
        rp.pants_color = crate::net::Rgb(16, 17, 18);
        rp.shoe_color = crate::net::Rgb(19, 20, 21);
        rp.hide_visible_accessory = (1 << 3) | (1 << 7);
        rp.hide_misc = 0b101;
        // Armor0 = 59: armour rows 59..78, dye rows 79..88 (functional
        // accessories 3..10 = 62..69, vanity 13..20 = 72..79).
        // Slot 59: Silver Helmet (91, head_slot 3). Slot 62: Obsidian Skull
        // (193, face_slot 12 -> faceHead) hidden by hide bit 3. Slot 72:
        // vanity Obsidian Skull -> visible faceHead 12. Slot 79: Red Dye (1007).
        let item = |kind: i16| crate::net::NetItem {
            kind,
            stack: 1,
            ..Default::default()
        };
        rp.inventory.insert(59, item(91));
        rp.inventory.insert(62, item(193));
        rp.inventory.insert(72, item(193));
        rp.inventory.insert(79, item(1007));
        let pin = remote_pin_player(&world, &rp);
        let (draw, _, _) = crate::render::tiles::remote_draw_player(&rp, &world);
        // Same look + inventory copy as the world-draw twin.
        assert_eq!(pin.skin_variant, 2);
        assert_eq!(pin.hair, 7);
        assert_eq!(pin.hair_dye, 4);
        assert_eq!(pin.hair_color, [1, 2, 3]);
        assert_eq!(pin.skin_color, [4, 5, 6]);
        assert_eq!(pin.eye_color, [7, 8, 9, 255]);
        assert_eq!(pin.under_shirt_color, [13, 14, 15, 255]);
        assert_eq!(pin.shoe_color, [19, 20, 21]);
        assert_eq!(pin.equipped, draw.equipped);
        assert_eq!(pin.equipped[0], 91);
        assert_eq!(pin.equipped[3], 193);
        assert_eq!(pin.equipped[13], 193);
        assert_eq!(pin.equipped_prefix, draw.equipped_prefix);
        assert_eq!(pin.dye_slots, draw.dye_slots);
        assert_eq!(pin.dye_slots[0], 1007);
        assert_eq!(
            pin.hide_visible_accessory,
            [false, false, false, true, false, false, false, true, false, false]
        );
        assert_eq!(pin.hide_misc, [true, false, true, false, false, false, false, false]);
        // Face accessory derived from the synced armour rows: the hidden
        // functional Obsidian Skull (slot 3) is skipped, the vanity copy wins.
        assert_eq!(pin.face_head, 12);
        assert_eq!(pin.face, -1);
        // Unmounted: defaults stay 20x42 and no head lift.
        assert_eq!((pin.width, pin.height), (20.0, 42.0));
        assert_eq!(pin.height_map_offset(), 0);
        // Synced mount (Bat = 56, size override 20x18, head offset -24).
        // Position stays the synced post-resize position (no re-anchor shift).
        rp.mount_type = 56;
        rp.control_flags_b.set(7, true);
        let mounted = remote_pin_player(&world, &rp);
        assert_eq!((mounted.width, mounted.height), (20.0, 18.0));
        assert_eq!((mounted.x, mounted.y), (320.0, 640.0));
        assert_eq!(mounted.height_map_offset(), -24);
        let hb = rp.hitbox();
        assert_eq!((mounted.width as i32, mounted.height as i32), (hb.2, hb.3));
    }

    /// `Main.cs:55937-55944` at scale 4, origin (100, 50), centre
    /// (320, 640) px = tile (20, 40): x = 20*4 + 100 - 6 - 40 = 134;
    /// y = 40*4 + 50 - 2 - (2 - 1.6) - 40 = 167.6.
    #[test]
    fn w4_e17_fullscreen_pin_matches_the_csharp_order() {
        let p = fullscreen_pin_pos([320.0, 640.0], [100.0, 50.0], 4.0);
        assert_eq!(p[0], 134.0);
        assert!((p[1] - 167.6).abs() < 1e-4, "{}", p[1]);
    }

    /// W4-f29 — `Main.cs:55937-55944` vs `:55718-55725`: the two pin
    /// transforms, adapted onto e17's `fullscreen_pin_pos`/`minimap_pin_pos`
    /// (e17 pins the fullscreen order; this adds the minimap transform —
    /// the `-6` inset pair, the `-(2 - scale/5*2)` y-offset and the sub).
    #[test]
    fn w4_f29_head_pos_matches_the_two_modes() {
        let center = [160.0, 320.0];
        // Fullscreen: origin (200,300), scale 4.
        // x = 160/16*4 + 200 - 6 - 40 = 194;
        // y = 320/16*4 + 300 - 2 - (2 - 1.6) - 40 = 337.6.
        let p = fullscreen_pin_pos(center, [200.0, 300.0], 4.0);
        assert_eq!(p[0], 194.0);
        assert!((p[1] - 337.6).abs() < 1e-4, "{}", p[1]);
        // Minimap: left_top (5,10), origin (500,90), sub (-0.5,-0.25),
        // scale 2. x = (10-5)*2 + 500 - 6 - 0.5 = 503.5;
        // y = (20-10)*2 + 90 - 6 - (2 - 0.8) - 0.25 = 102.55.
        let p = minimap_pin_pos(center, [5.0, 10.0], [500.0, 90.0], [-0.5, -0.25], 2.0);
        assert_eq!(p[0], 503.5);
        assert!((p[1] - 102.55).abs() < 1e-4, "{}", p[1]);
    }

    /// `Main.cs:55726` vs `:55752`: the two insets differ.
    #[test]
    fn w4_e17_minimap_gates_use_their_own_insets() {
        let panel = [100.0, 100.0, 240.0, 240.0];
        // x = 107: head gate (>106) passes, death gate (>108) fails.
        assert!(minimap_head_gate([107.0, 200.0], panel));
        assert!(!minimap_death_gate([107.0, 200.0], panel));
        // The right edges: head < 324, death < 322.
        assert!(minimap_head_gate([323.0, 200.0], panel));
        assert!(!minimap_death_gate([323.0, 200.0], panel));
        // Strict: the boundary itself fails both.
        assert!(!minimap_head_gate([106.0, 200.0], panel));
        assert!(!minimap_death_gate([108.0, 200.0], panel));
    }

    /// `Utils.cs:961-964` + XNA `Rectangle.Contains`: the truncations and
    /// the half-open edge. `(int)(center - size/2)` truncates toward zero:
    /// 10.9 - 2.95 = 7.95 -> 7, 20.9 - 3.95 = 16.95 -> 16. XNA keeps the
    /// rect half-open: [x, x+w) x [y, y+h); the point cast also truncates.
    #[test]
    fn w4_e17_centered_rect_truncates_and_contains_is_half_open() {
        let r = centered_rect([10.9, 20.9], [5.9, 7.9]);
        assert_eq!(r, [7.0, 16.0, 5.0, 7.0]);
        assert!(rect_contains_point(r, [8.0, 17.0]));
        // 7.9 truncates to 7 — still inside on the low edge.
        assert!(rect_contains_point(r, [7.9, 22.9]));
        assert!(!rect_contains_point(r, [12.0, 17.0]), "x+w is outside");
        assert!(!rect_contains_point(r, [11.0, 23.0]), "y+h is outside");
        assert!(!rect_contains_point(r, [6.9, 17.0]));
    }

    /// W4-f29 fix F5 — `Main.cs:58041-58060` (`DrawPlayerDeathMarker`, read
    /// in full): the FULLSCREEN hover box is the head box `(4, 2) - 14*s`
    /// with NO further shift. The `-4/-4` pair exists only in the minimap
    /// inline copy (`:57277-57280`) — the e17 first pass wrongly applied
    /// the minimap's net `(0, -2)` box to both branches.
    /// `Main.cs:58051-58054`: the death hover box is the head box shifted
    /// (-4, -4) — net origin pos + (0, -2) - 14*s.
    #[test]
    fn w4_e17_death_hover_box_is_the_shifted_head_box() {
        let pos = [200.0, 300.0];
        let s = 0.5;
        let head = head_hover_rect(pos, s);
        // Fullscreen: identical to the head box (no -4).
        let full = death_hover_rect(pos, s, false);
        assert_eq!(full, head);
        assert_eq!(full, [pos[0] + 4.0 - 14.0 * s, pos[1] + 2.0 - 14.0 * s, 28.0 * s, 28.0 * s]);
        // Minimap: the extra -4 on both axes — net pos + (0, -2) - 14*s.
        let mini = death_hover_rect(pos, s, true);
        assert_eq!(mini[0], head[0] - 4.0);
        assert_eq!(mini[1], head[1] - 4.0);
        assert_eq!(mini[2], 28.0 * s);
        assert_eq!(mini[3], 28.0 * s);
    }

    /// W4-f29 fix F5 — `Main.cs:58041-58049` (fullscreen transform) vs
    /// `:57267-57273` (the minimap inline copy): the sub-tile offsets add
    /// and there is no `-10*scale` inset; the y-offset is
    /// `-(2 - scale/5*2)` = -1.2 at scale 2, NOT the head's `-2*scale/5`.
    #[test]
    fn w4_f29_death_marker_transform() {
        // Fullscreen: origin (200,300), left_top 0, scale 4, inset 10*scale.
        // x = 160/16*4 + 200 - 40 = 200; y = 320/16*4 + 300 - (2-1.6) - 40.
        let last = [160.0, 320.0];
        let p = death_marker_pos(last, [0.0, 0.0], [200.0, 300.0], 4.0, [40.0, 40.0]);
        assert_eq!(p[0], 200.0);
        assert!((p[1] - 339.6).abs() < 1e-4, "{}", p[1]);
        // Minimap: origin (500,90), left_top (5,10), sub (-0.5,-0.25),
        // scale 2 — the inset pair is the NEGATED sub (the caller passes
        // `[-sub.x, -sub.y]`, draw.rs). y = (320/16-10)*2 + 90 - 1.2 - 0.25.
        let got = death_marker_pos(last, [5.0, 10.0], [500.0, 90.0], 2.0, [0.5, 0.25]);
        assert_eq!(got[0], 509.5);
        assert_eq!(got[1], 108.55);
    }

    /// A5 C0766 - `DrawPlayerDeathMarker` takes the quantized byte
    /// `b = (byte)(255f * alpha)` and draws `Color.White * (b/255f)`
    /// (`Main.cs:57276`, `:58050`): XNA premultiplies all four channels, so
    /// rgb equals alpha under the One, OneMinusSrcAlpha blend.
    #[test]
    fn a5_c0766_death_marker_color_is_premultiplied_white() {
        assert_eq!(death_marker_color(1.0), [1.0; 4]);
        assert_eq!(death_marker_color(0.0), [0.0; 4]);
        let half = 127.0 / 255.0; // (byte)(255 * 0.5) = 127
        assert_eq!(death_marker_color(0.5), [half; 4]);
        assert_eq!(death_marker_color(0.2), [(51.0 / 255.0); 4]);
        let src = include_str!("map_player_icons.rs");
        assert!(src.contains("let color = death_marker_color(alpha);"));
    }

    /// A5 C0767 - `Main.cs:58076`/`:58100`: `-LocalPlayer.height / 2` is int
    /// division, truncating an odd height (67) to -33 rather than -33.5.
    #[test]
    fn a5_c0767_portal_height_offset_truncates_like_csharp() {
        assert_eq!(portal_height_offset(67.0), -33.0);
        assert_eq!(portal_height_offset(42.0), -21.0);
        assert_eq!(portal_height_offset(66.0), -33.0);
        let src = include_str!("map_player_icons.rs");
        assert!(src.contains("let height_offset = portal_height_offset(player_height);"));
    }

    /// W4-f29 fix F3 — `Main.cs:58103`: the misc icon's `Utils.Floor`
    /// transform is `(int)` truncation (`Utils.cs:1782-1787`), not
    /// `Math.Floor`.
    #[test]
    fn w4_f29_misc_icon_position_is_floored() {
        // anchor (161.7, 325.9), height_offset -21, scale 2.5, offset (100,50).
        // x = (161.7/16)*2.5 + 100 = 25.265.. + 100 = 125.265 -> 125.
        // y = ((325.9-21)/16)*2.5 + 50 = 47.64.. + 50 = 97.64 -> 97.
        let anchor = [161.7f32, 325.9];
        let h_off = -21.0f32;
        let scale = 2.5f32;
        let off = [100.0f32, 50.0];
        let v = utils_floor([
            (anchor[0] / 16.0) * scale + off[0],
            ((anchor[1] + h_off) / 16.0) * scale + off[1],
        ]);
        assert_eq!(v, [125.0, 97.0]);
        // A negative coordinate truncates toward zero (not Math.Floor,
        // which would answer -126).
        assert_eq!(utils_floor([-125.265, -97.64]), [-125.0, -97.0]);
        // The death box: (pos.x + 4 - 14s, pos.y + 2 - 14s, 28s, 28s) — the
        // fullscreen box minus 4 on both axes is the minimap net `(0, -2)`.
        let pos = [100.0f32, 200.0];
        let s = 1.5f32;
        let head = death_hover_rect(pos, s, false);
        assert_eq!(head[0] - 4.0, pos[0] - 14.0 * s);
        assert_eq!(head[1] - 4.0, pos[1] - 2.0 - 14.0 * s);
        assert_eq!(head[2], 28.0 * s);
    }

    /// `CoinLossRevengeSystem.cs:275-285`: the coin tiers (via the
    /// production helper `revenge_coin_tier`, c6522).
    #[test]
    fn w4_e17_revenge_coin_tiers() {
        assert_eq!(revenge_coin_tier(99), 0);
        assert_eq!(revenge_coin_tier(100), 1);
        assert_eq!(revenge_coin_tier(9_999), 1);
        assert_eq!(revenge_coin_tier(10_000), 2);
        assert_eq!(revenge_coin_tier(999_999), 2);
        assert_eq!(revenge_coin_tier(1_000_000), 3);
    }

    /// c6522 — the production ladder `draw_revenge_map_icon` indexes
    /// `lookups.coin_anim[revenge_coin_tier(coins_value)]`.
    #[test]
    fn c6522_revenge_icon_uses_the_tier_helper() {
        let src = include_str!("map_player_icons.rs");
        assert!(src.contains("let tier = revenge_coin_tier("));
    }

    /// c6515/c6516 — the minimap misc/revenge passes floor in raw transform
    /// space and fold `Main.MapScale` only at draw time; the hover mouse is
    /// truncated in raw space (`Main.cs:57028-57029`).
    #[test]
    fn c6515_c6516_raw_floor_and_fold_hover_mouse() {
        // raw 11.2 floors to 11, then MapScale 0.5 -> 5.5; folding first
        // would truncate 5.6 to 5 (C# `Floor` precedes the batch scale).
        let raw = utils_floor([11.2, 0.0]);
        assert_eq!([raw[0] * 0.5, raw[1] * 0.5], [5.5, 0.0]);
        // `(int)(mouse / MapScale)` raw-space mouse.
        assert_eq!(
            raw_hover_mouse(Vec2::new(55.3, 100.3), 0.5),
            Vec2::new(110.0, 200.0)
        );
    }

    /// c6519/c6520 — `UseMouseOver`'s base is `mouse/drawScale + (-28, -28)
    /// + (4, 0)` (XNA `new Vector2(-28f)` sets both axes) and the coin row
    /// centre is `base + (24*i + 45, 50)` (`ItemSlot.cs:3705`).
    #[test]
    fn c6519_c6520_revenge_mouse_over_base_offsets_y() {
        let mouse = Vec2::new(200.0, 150.0);
        let draw_scale = 2.0f32;
        let base = [mouse.x / draw_scale - 28.0 + 4.0, mouse.y / draw_scale - 28.0];
        assert_eq!(base, [76.0, 47.0]);
        let v = [base[0] + 45.0, base[1] + 50.0];
        assert_eq!(v[1], mouse.y / draw_scale + 22.0);
    }

    /// `Utils.cs:1081-1093`: the split walk.
    #[test]
    fn w4_e17_coins_split_matches_the_walk() {
        assert_eq!(coins_split(0), [0, 0, 0, 0]);
        assert_eq!(coins_split(1_234_567), [67, 45, 23, 1]);
        assert_eq!(coins_split(99), [99, 0, 0, 0]);
        assert_eq!(coins_split(100), [0, 1, 0, 0]);
    }

    /// `Main.cs:58041-58049`: the death position at scale 2, origin
    /// (50, 60), death (160, 320) px = tile (10, 20), inset 10*scale:
    /// x = 10*2 + 50 - 20 = 50; y = 20*2 + 60 - (2 - 0.8) - 20 = 78.8.
    #[test]
    fn w4_e17_death_marker_position() {
        let p = death_marker_pos([160.0, 320.0], [0.0, 0.0], [50.0, 60.0], 2.0, [20.0, 20.0]);
        assert_eq!(p[0], 50.0);
        assert!((p[1] - 78.8).abs() < 1e-4, "{}", p[1]);
    }

    /// c0741 — `Main.cs:57238-57246`: the minimap pin is computed in raw
    /// transform space (the `-6` and `-(2 - num5/5*2)` constants inside the
    /// raw value) and the caller scales the WHOLE result by `Main.MapScale`
    /// (`Matrix.CreateScale`, `Main.cs:56833-56836`). At MapScale 0.5 the old
    /// pre-multiplied call gave x 251.25 instead of 254.25.
    #[test]
    fn c0741_minimap_pin_folds_map_scale_after_the_raw_constants() {
        // Centre (320,640) = tile (20,40), left_top (5,10), raw origin
        // (500,90), sub (-0.5,-0.25), num5 = 1:
        // x = (20-5)*1 + 500 - 6 - 0.5 = 508.5;
        // y = (40-10)*1 + 90 - 6 - (2 - 0.4) - 0.25 = 112.15.
        let raw = minimap_pin_pos([320.0, 640.0], [5.0, 10.0], [500.0, 90.0], [-0.5, -0.25], 1.0);
        assert_eq!(raw[0], 508.5);
        assert!((raw[1] - 112.15).abs() < 1e-4, "{}", raw[1]);
        // The `minimap_scaled_pos` fold (`draw.rs`) multiplies every part.
        let screen = [raw[0] * 0.5, raw[1] * 0.5];
        assert_eq!(screen[0], 254.25);
        assert!((screen[1] - 56.075).abs() < 1e-4, "{}", screen[1]);
        // The F504 c0741 defect (constants added after the fold) would be
        // 251.25 here — `-6` unscaled instead of `-6 * 0.5`.
        assert_ne!(screen[0], 251.25);
    }

    /// c0742 — `Main.cs:57267-57273`: the minimap death marker's `-(2 - num5/5*2)`
    /// is raw-space (num5 = mapMinimapScale) and the whole raw value rides
    /// `Main.MapScale` (`:56833-56836`); the old pre-multiplied call lost
    /// `2 * (MapScale - 1)` px.
    #[test]
    fn c0742_minimap_death_marker_folds_map_scale_after_the_raw_offset() {
        // lastDeath (160,320) = tile (10,20), left_top (5,10), raw origin
        // (500,90), sub (-0.5,-0.25) passed as inset (0.5,0.25), num5 = 1:
        // x = (10-5)*1 + 500 - 0.5 = 504.5;
        // y = (20-10)*1 + 90 - (2 - 0.4) - 0.25 = 98.15.
        let raw = death_marker_pos([160.0, 320.0], [5.0, 10.0], [500.0, 90.0], 1.0, [0.5, 0.25]);
        assert_eq!(raw[0], 504.5);
        assert!((raw[1] - 98.15).abs() < 1e-4, "{}", raw[1]);
        let screen = [raw[0] * 0.5, raw[1] * 0.5];
        assert_eq!(screen[0], 252.25);
        assert!((screen[1] - 49.075).abs() < 1e-4, "{}", screen[1]);
        // The defect subtracted `(2 - 0.5/5*2) = 1.8` after the fold (48.075).
        assert!((screen[1] - 48.075).abs() > 0.5);
    }

    /// A5 C0245 — `MessageBuffer.cs:1073-1075`: `if (bitsByte2[7])
    /// player.mount.SetMount(...)`. Type 0 is Rudolph (`MountID.Rudolph = 0`,
    /// `MountID.cs:36`), a valid mount (`Mount.cs:6271` rejects only
    /// `_type == m || m <= -1 || m >= MountID.Count`), so a peer on Rudolph
    /// gets the resized mount hitbox and `HeightMapOffset` on the map.
    #[test]
    fn a5_c0245_remote_pin_player_mounts_rudolph_type_zero() {
        let world = tr_core::World::new("a5_c0245".into(), 64, 64);
        let mut rp = PlayerNet::default();
        rp.x = 320.0;
        rp.y = 640.0;
        rp.mount_type = 0; // Rudolph
        rp.control_flags_b.set(7, true);
        let pin = remote_pin_player(&world, &rp);
        let mut expected = Player::spawn(&world);
        expected.set_mount(0, false);
        assert_eq!((pin.width, pin.height), (expected.width, expected.height));
        assert_eq!(pin.height_map_offset(), expected.height_map_offset());
        assert_ne!((pin.width, pin.height), (20.0, 42.0), "Rudolph is not the on-foot box");
        // Bit 7 clear: no mount is applied even with a stale type 0.
        rp.control_flags_b.set(7, false);
        let unmounted = remote_pin_player(&world, &rp);
        assert_eq!((unmounted.width, unmounted.height), (20.0, 42.0));
    }
}
