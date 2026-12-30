//! W4-d57 — the tile-entity furniture draw arms: the item frame (395), the
//! food platter (520) and the weapons rack (471) `DrawSpecialTilesLegacy`
//! arms (`GameContent/Drawing/TileDrawing.cs:8047-8183`; 395 `:8106-8115`,
//! 520 `:8116-8142`, 471 `:8143-8157`), their `CacheSpecialDraws_Part1` anchor
//! collection (`GameContent/Drawing/TileDrawing.cs:4184-4318`, the display doll 470 and the hat
//! rack 475 included), and the `ItemSlot.DrawItemIcon` /
//! `DrawItem_GetColorAndScale` / `GetItemLight` colour-and-scale chain
//! (`UI/ItemSlot.cs:2854-2963`, `:2972-2987`, `:3785-3826`) with `Item.GetAlpha`
//! / `Item.GetColor` (`Item.cs:41361-41533` / `:41535-41574`).
//!
//! **WIRED (J9-2).** [`draw`] is the live seam: `app/frame/draw.rs` calls it
//! right after `draw_tiles` every frame, so the module's decision ports now
//! feed real quads:
//! * [`collect_te_points`] — the `CacheSpecialDraws_Part1` legacy-point
//!   collection over the view rect (`GameContent/Drawing/TileDrawing.cs:4184-4318`); the C#
//!   caches the `TileEntityType<T>.Find` result per anchor point in six
//!   dictionaries (`:82-94`), the port dedupes per kind in first-seen order.
//! * [`plan_icons`] - the `DrawSpecialTilesLegacy` arms for the item frame
//!   (395), the food platter (520) and the weapons rack TE (471)
//!   (`TileDrawing.cs:8047-8183`), fed by the collected points and the
//!   `TileEntity` store's `TeData::Item`. The 334 weapon-rack DISPLAY decode
//!   stays in `special_tiles.rs` (S1-G-1e) - this module's 471 arm is the TE
//!   lookup.
//! * [`doll_layers`] - the display-doll / hat-rack player draws
//!   (`DrawEntities_DisplayDolls` / `DrawEntities_HatRacks`,
//!   `TileDrawing.cs:8185-8209`, the `PostDrawTiles(solidLayer: true)` half
//!   `:440-446`): the pose/placement decisions below feed
//!   `entities::player_draw_layers`, the port's `LegacyPlayerRenderer`.
//!
//! Deferrals (recorded in docs/ANALYSIS.md "The TE furniture draw (W4-d57)"):
//! * `Main.itemAnimations[type]` is WIRED for the 395/471 arms through the
//!   UI's `DrawItemIcon` source-rect port (`ui/slot.rs::item_icon_rect`,
//!   clocked from `anim_time`, `UI/ItemSlot.cs:2861-2871`); only the 5644
//!   spectate `frameCounterOverride` arm (`:2866-2869`) stays deferred on
//!   row 0. The food platter keeps its own explicit `Frame(1, 3, 0, 2)`
//!   (`TileDrawing.cs:8123`).
//! * `TeItem` carries only the wire triple (kind/prefix/stack): `item.alpha`
//!   resolves through the generated `ItemDef` (`a16-f01-2`), and `item.color`
//!   comes from `te_item_color` — the ten static + six dynamic
//!   `Item.SetDefaults` colour arms raw, so `[0,0,0,0]` (never set =
//!   `Color.Transparent`) skips the second pass and every other row runs it
//!   (`UI/ItemSlot.cs:2889-2896`, `Item.GetColor` `Item.cs:41535-41574`). The
//!   dynamic player-colour rows (269/270/271/5104-5106/5136/5305) read
//!   `Main.player[Main.myPlayer]`'s shirt/pants/hair/skin at `SetDefaults`
//!   time (`Item.cs:4008/4014/4020`, `:34619/34843/35638`) through
//!   `TeDrawCtx::player_colors` (live `Main.player[Main.myPlayer]`). The icon
//!   scale resolves the prefix multiplier through `prefix::prefixed_stats`
//!   (`Item.cs:577`).
//! * The `DrawItemIcon` glowmask / TrapSigned / DrawUnsafeIndicator tails
//!   (`UI/ItemSlot.cs:2898-2954`) are wired for the 395/471 arms through
//!   [`push_icon_tails`] (GlowMask sheets, `Wire`, `Extra[258]`).
//! * `Main.gFade` (the `GetAlpha` 1446/1506/1507/1543-1545 arm) is derived
//!   from the monotonic 60 Hz update tick by `item::main_g_fade_ticks`
//!   (A07-0233; the C# start-up ramp is not reproduced at launch).
//! * The display doll's dye chain (`UpdateDyes`/`c_head`…, `miscDyes[2..4]`)
//!   is wired on the `fx` range (`push_fx_sprite_dye`); the held-projectile
//!   preview IS
//!   wired — [`doll_layers_at`] calls [`ai_display_doll`] and
//!   [`plan_frame`] carries its `drawLayer <= 3` quads in `proj`
//!   (`TEDisplayDoll.cs:462-493`). The hat rack's
//!   `invis = true` is exempt from `Player.ShouldNotDraw`
//!   (`Player.cs:3989-4003`, `isDisplayDollOrInanimate`), so the caller
//!   reproduces the transparent body/head by keeping only the helmet layer.
//! * The anchor tile's paint/fullbright set (`TEDisplayDoll.cs:495-496`) is
//!   applied to the doll's synthetic player (`Player.isFullbright` /
//!   `Player.skinDyePacked`, `DYE_TILE_PAINT | paint`).
//! * The dummy projectile `ai[]` writes inside `AI_DisplayDoll` (the 301
//!   `ai[0] = -1000f`, `Projectile.cs:22869-22872`; the Zenith `ai[0] =
//!   1000f`, `:23097-23099`; the Laser Drill 445 `ai[2] = -1000f`,
//!   `:23114-23117`) have no reader on the preview path — `Main.DrawProjDirect`
//!   for type 445 reads only `position`/`rotation`/`scale`/`GetAlpha`/
//!   `localAI[0]` (`Main.cs:28615`) — and the pure [`ai_display_doll`]
//!   keep no dummy `ai` state (a16-228).

#![allow(dead_code)] // the doll dye chain keeps its decision ports.

use std::sync::{Arc, Mutex};

use glam::Vec2;
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::tile_entities::{TeData, TeItem, TeKind};
use tr_core::world::World;
use tr_render::sprite::SpriteRenderer;

use crate::assets::Lookups;
use crate::player::Player;
use crate::projectile::{get_lerp_value, proj_frames};
use crate::projectile_ai_spear::spear_offset;
use crate::render::entities::{player_draw_layers, push_layers_fx, PlayerAssets};
use super::BgTex;
use crate::render::player_layers::{LayerSprite, PlayerPart};
use crate::render::special_tiles::xna_scale_color;

// ---------------------------------------------------------------------------
// CacheSpecialDraws_Part1 — the TE anchor points (GameContent/Drawing/TileDrawing.cs:4184-4318)
// ---------------------------------------------------------------------------

/// The Part1 anchor decode for the five furniture TE tiles: the special point
/// is the entity's top-left cell, stepped back off the frame grid. `None` for
/// every other tile type. The frame inputs are the DRAW DATA's
/// `tileFrameX/Y` (`GameContent/Drawing/TileDrawing.cs:4184`); none of these
/// kinds animates its frame, so the tile's own `frame_x/frame_y` feed it.
/// The dead-cells display jar (698) is NOT here: `Draw()`'s `case 698`
/// (`:560-565`) does `continue`, so `DrawSingleTile` and its
/// `CacheSpecialDraws_Part1` call (`:1001`) never run for 698 — the jar is
/// drawn solely by `DrawMultiTileVines` (`:9639`, `render/multi_tile_vines.rs`).
pub(crate) fn te_anchor(
    tile_kind: u16,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
) -> Option<(TeKind, i32, i32)> {
    let (fx, fy) = (frame_x as i32, frame_y as i32);
    match tile_kind {
        // GameContent/Drawing/TileDrawing.cs:4186-4205 — the 2x2 item frame, 36 px grid.
        395 => Some((
            TeKind::ItemFrame,
            x - i32::from(fx % 36 != 0),
            y - i32::from(fy % 36 != 0),
        )),
        // :4226-4237 — the 1x1 food platter, no step.
        520 => Some((TeKind::FoodPlatter, x, y)),
        // :4238-4251 — the 3x3 weapons rack, 54 px grid.
        471 => Some((TeKind::WeaponsRack, x - fx % 54 / 18, y - fy % 54 / 18)),
        // :4252-4265 — the 2x3 display doll, 36x54 grid.
        470 => Some((TeKind::DisplayDoll, x - fx % 36 / 18, y - fy % 54 / 18)),
        // :4266-4279 — the 3x4 hat rack, 54x72 grid.
        475 => Some((TeKind::HatRack, x - fx % 54 / 18, y - fy % 72 / 18)),
        _ => None,
    }
}

/// The Part1 collection over the view rect: every furniture TE resolves its
/// anchor, the per-kind `ContainsKey` dedupe (`GameContent/Drawing/TileDrawing.cs:4197`)
/// keeps the first-seen row-major point, and only a `TileEntityType<T>.Find != -1`
/// hit adds the special legacy point (`AddSpecialLegacyPoint`, `:4202`).
///
/// AUDIT-5 C0462/C0463/C0464: instead of re-scanning every view cell (≈2000-
/// 5000 `world.tile` lookups) with five `HashSet`s each frame, walk the
/// placed tile entities — a furniture TE's position IS its top-left anchor
/// cell, so the `Find(anchor) != -1` hit is the entity's own `ByPosition`
/// entry. The tile check keeps the `active && te_anchor == anchor` gate
/// (`TileDrawing.cs:4184-4318`), and the `(y, x)` sort reproduces the scan's
/// first-seen row-major insertion order (`_specialPositions` dictionaries).
pub(crate) fn collect_te_points(
    world: &World,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
) -> Vec<(TeKind, i32, i32)> {
    let mut out = Vec::new();
    for e in world.tile_entities.entities() {
        if !matches!(
            e.kind,
            TeKind::ItemFrame
                | TeKind::FoodPlatter
                | TeKind::WeaponsRack
                | TeKind::DisplayDoll
                | TeKind::HatRack
        ) {
            continue;
        }
        let (ax, ay) = (i32::from(e.x), i32::from(e.y));
        if ax < x0 || ax > x1 || ay < y0 || ay > y1 {
            continue;
        }
        let Some(tile) = world.tile(ax, ay).filter(|t| t.active()) else {
            continue;
        };
        if te_anchor(tile.kind, ax, ay, tile.frame_x, tile.frame_y)
            != Some((e.kind, ax, ay))
        {
            continue;
        }
        out.push((e.kind, ax, ay));
    }
    out.sort_by_key(|&(_, ax, ay)| (ay, ax));
    out
}

// ---------------------------------------------------------------------------
// ItemSlot.GetItemLight (UI/ItemSlot.cs:3785-3826)
// ---------------------------------------------------------------------------

/// `ItemID.Sets.ItemIconPulse` (`ID/ItemID.cs:1104`).
const ITEM_ICON_PULSE: [u16; 12] = [520, 521, 575, 549, 548, 547, 3456, 3457, 3458, 3459, 3580, 3581];

/// `GetItemLight`'s disco arms (`UI/ItemSlot.cs:3791-3806`): the rainbow
/// glowsticks 662/663/5444/5450/5643 and the Rainbow Cursor 5128 overwrite
/// RGB with `Main.DiscoR/G/B` and force alpha 255.
fn is_disco_item(kind: u16) -> bool {
    matches!(kind, 662 | 663 | 5444 | 5450 | 5643 | 5128)
}

/// `ItemSlot.GetItemLight(ref Color, ref float, int, bool, float)`
/// (`UI/ItemSlot.cs:3785-3826`), `outInTheWorld = false`, `lightScalar = 1`
/// (every furniture call site). Returns the tinted colour and the pulse
/// scale; the per-channel `(byte)(channel * scale)` truncation is the XNA
/// float multiply ([`xna_scale_color`]). The `type > ItemID.Count` guard
/// (`:3787`, Count = 6196, `ID/ItemID.cs:13936`) passes the colour through.
pub(crate) fn get_item_light(
    color: [u8; 4],
    kind: u16,
    ess_scale: f32,
    disco: [u8; 3],
) -> ([u8; 4], f32) {
    if kind as i32 > 6196 {
        return (color, 1.0);
    }
    if is_disco_item(kind) {
        // `:3791-3806`: RGB = disco, A = 255, then `*= lightScalar` (1).
        return ([disco[0], disco[1], disco[2], 255], 1.0);
    }
    if ITEM_ICON_PULSE.contains(&kind) {
        // `:3807-3815`: scale = Main.essScale, every channel truncated.
        return (xna_scale_color(color, ess_scale), ess_scale);
    }
    if matches!(kind, 58 | 184 | 4143) {
        // `:3816-3824`: the heart/star/mana pulse — essScale*0.25 + 0.75.
        let scale = ess_scale * 0.25 + 0.75;
        return (xna_scale_color(color, scale), scale);
    }
    (color, 1.0)
}

// ---------------------------------------------------------------------------
// ItemSlot.DrawItem_GetColorAndScale (UI/ItemSlot.cs:2972-2987)
// ---------------------------------------------------------------------------

/// The icon colour-and-scale resolve: `itemLight = currentWhite` tinted by
/// [`get_item_light`], the `sizeLimit` clamp (`width <= height` tie picks
/// the HEIGHT divisor, `:2980`), the Terraspark Boots 5669 override at the
/// 20 px limit (`:2982-2985`), and `finalDrawScale = scale * num * scale2`
/// (`:2986`). `scale2` starts at 1 and only `GetItemLight` writes it.
pub(crate) fn draw_item_color_and_scale(
    kind: u16,
    scale: f32,
    env_color: [u8; 4],
    size_limit: f32,
    frame_w: i32,
    frame_h: i32,
    ess_scale: f32,
    disco: [u8; 3],
) -> ([u8; 4], f32) {
    let (item_light, scale2) = get_item_light(env_color, kind, ess_scale, disco);
    let mut num = 1.0f32;
    if frame_w as f32 > size_limit || frame_h as f32 > size_limit {
        num = if frame_w <= frame_h {
            size_limit / frame_h as f32
        } else {
            size_limit / frame_w as f32
        };
    }
    if kind == 5669 && size_limit == 20.0 {
        num = 0.5;
    }
    (item_light, scale * num * scale2)
}

// ---------------------------------------------------------------------------
// Item.GetAlpha / Item.GetColor (Item.cs:41361-41574)
// ---------------------------------------------------------------------------

/// `ItemID.Sets.BossBag` (`ID/ItemID.cs:1213`).
const BOSS_BAG: [u16; 21] = [
    3318, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327, 3328, 3329, 3330, 3331, 3332,
    3860, 3861, 3862, 4782, 4957, 5111,
];

/// `Color.Lerp(a, b, amount)` — XNA lerps each byte and truncates
/// (`(byte)MathHelper.Lerp`), alpha included.
fn lerp_rgba(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3])]
}

/// `Item.GetAlpha(Color)` (`Item.cs:41361-41533`): the per-type self-lit /
/// ghost tint over the environment light. `alpha` is `item.alpha`,
/// `g_fade` is `Main.gFade` (the 1446/1506/1507/1543-1545 ghost arm) and
/// `disco` is `Main.DiscoR/G/B` (the 5128 shimmer-bait floor) — the callers
/// pass the runtime values (0 / [0,0,0] stand-ins, see the module doc).
pub(crate) fn item_get_alpha(
    kind: u16,
    alpha: i32,
    g_fade: u8,
    disco: [u8; 3],
    new_color: [u8; 4],
) -> [u8; 4] {
    if BOSS_BAG.contains(&kind) {
        // `:41363-41366`: Lerp(newColor, White, 0.4).
        return lerp_rgba(new_color, [255; 4], 0.4);
    }
    match kind {
        // `:41369-41371`: the Rod of Discord / Shellphone lerp.
        1326 | 5335 => lerp_rgba(new_color, [255; 4], 0.75),
        // `:41372-41377`: white RGB, alpha minus item.alpha (byte wrap).
        5043 | 3065 | 4956 | 5669 => [255, 255, 255, (new_color[3] as i32 - alpha) as u8],
        // `:41378-41392`: full white (the star/gel/mana self-lits).
        75 | 671 | 3858 | 6155 | 6173 | 119 | 120 | 121 | 122 | 217 | 218 | 219 | 220 => [255; 4],
        501 => [200, 200, 200, 50],
        757 | 1306 | 3456 | 3457 | 3458 | 3459 => [255, 255, 255, 200],
        520 | 521 | 522 | 547 | 548 | 549 | 575 | 1332 | 3453 | 3454 | 3455 | 3580 => {
            [255, 255, 255, 50]
        }
        58 | 184 | 1734 | 1735 | 1867 | 1868 => [200, 200, 200, 200],
        1572 => [200, 200, 255, 125],
        787 => [255, 255, 255, 175],
        1826 => [255, 255, 255, 200],
        1508 => [200, 200, 200, 0],
        502 | 4988 => [255, 255, 255, 150],
        51 => [255, 255, 255, 0],
        1260 => [255, 255, 255, 175],
        // `:41437-41443`: the ghost items ride Main.gFade.
        1446 | 1506 | 1507 | 1543 | 1544 | 1545 => {
            [new_color[0], new_color[1], new_color[2], g_fade]
        }
        // `:41444-41463`: the souls/wings/boss relics stay full white.
        198 | 199 | 200 | 201 | 202 | 203 | 3764 | 3765 | 3766 | 3767 | 3768 | 3769 | 4258
        | 4259 | 5535 | 5536 | 5670 | 5671 => [255; 4],
        // `:41464-41473`: the lunar fragments, 250 RGB.
        2763 | 2764 | 2765 | 2782 | 2783 | 2784 | 2785 | 2786 | 3522 => {
            [250, 250, 250, (255 - alpha) as u8]
        }
        3191 => [250, 250, 250, 200],
        // `:41476-41479`: the half-lerp / white-lerp ghost scales.
        3822 => xna_scale_color(lerp_rgba([255; 4], new_color, 0.5), (255 - alpha) as f32 / 255.0),
        4143 => xna_scale_color([255; 4], (255 - alpha) as f32 / 255.0),
        // `:41480-41514`: the shimmer-bait floor colours, per-channel max.
        4354 | 4377 | 4378 | 4389 | 5127 | 5128 => {
            let base = match kind {
                4377 => [50, 255, 50, 200],
                4378 => [50, 200, 255, 255],
                4389 => [255, 50, 125, 200],
                5127 => [150, 50, 250, 200],
                // 5128 reads Main.DiscoR/G/B (:41494), alpha floor 200.
                5128 => [disco[0], disco[1], disco[2], 200],
                _ => [255, 150, 150, 200],
            };
            [
                base[0].max(new_color[0]),
                base[1].max(new_color[1]),
                base[2].max(new_color[2]),
                base[3].max(new_color[3]),
            ]
        }
        // `:41515-41531`: the default — RGB scaled by (255-alpha)/255 with
        // the per-channel int truncation, alpha subtracted and clamped.
        _ => {
            let num = (255 - alpha) as f32 / 255.0;
            let a = (new_color[3] as i32 - alpha).clamp(0, 255) as u8;
            [
                (new_color[0] as f32 * num) as u8,
                (new_color[1] as f32 * num) as u8,
                (new_color[2] as f32 * num) as u8,
                a,
            ]
        }
    }
}

/// The `Item.SetDefaults` `color = new Color(...)` arms (`Item.cs:1600`,
/// `:1614`, `:2028`, `:4164`, `:4204`, `:4546`, `:9438`, `:23336`, `:24285`,
/// `:33220`) plus the dynamic player-colour arms (269/270/271 at `:4008/4014/
/// 4020`, 5104-5106 at `:34619`, 5136 at `:34843`, 5305 at `:35638`), raw.
/// `[0, 0, 0, 0]` is the `Item.ResetStats` `color = default`
/// (`Item.cs:41195`) — XNA's `Color.Transparent` — so every consumer skips it:
/// `ItemSlot.DrawItemIcon`'s `!= Color.Transparent` (`UI/ItemSlot.cs:2889`)
/// and the 520/334 arms' `!= default(Color)` (`TileDrawing.cs:8101`, `:8137`).
/// The `(255, 255, 255, 0)` rows (`:4164` …) are NOT Transparent: their
/// second pass is the alpha-0 env-light copy (`GetColor` keeps the light RGB).
///
/// The dynamic rows read the local player's live colours carried by
/// `TeDrawCtx::player_colors` (`Main.player[Main.myPlayer]`'s
/// shirt/pants/hair/skin at `SetDefaults` time), as C# copies them into
/// `item.color` (`Item.cs:4008/4014/4020/34619/34843/35638`).
pub(crate) fn te_item_color(kind: u16, pc: crate::ui::PlayerColors) -> [u8; 4] {
    if let Some(color) = crate::registry::get(kind).and_then(|d| d.color) {
        return color;
    }
    use crate::itemdata::PlayerColorSource::{Hair, Pants, Shirt, Skin};
    match crate::itemdata::player_color_source(kind) {
        Some(Shirt) => pc.shirt,
        Some(Pants) => pc.pants,
        Some(Hair) => pc.hair,
        Some(Skin) => pc.skin,
        None => [0; 4],
    }
}

/// `Item.GetColor(Color)` (`Item.cs:41535-41574`): the `item.color` second
/// pass — each channel is `color.C - (255 - newColor.C)` clamped to 0..255.
pub(crate) fn item_get_color(item_color: [u8; 4], new_color: [u8; 4]) -> [u8; 4] {
    let c = |ic: u8, nc: u8| (ic as i32 - (255 - nc as i32)).clamp(0, 255) as u8;
    [
        c(item_color[0], new_color[0]),
        c(item_color[1], new_color[1]),
        c(item_color[2], new_color[2]),
        c(item_color[3], new_color[3]),
    ]
}

// ---------------------------------------------------------------------------
// The DrawSpecialTilesLegacy TE arms (GameContent/Drawing/TileDrawing.cs:8047-8183)
// ---------------------------------------------------------------------------

/// One resolved icon draw: the world-pixel centre, the final scale, the
/// `GetAlpha(itemLight)` tint, the horizontal flip and the optional
/// `item.color` second-pass tint (`UI/ItemSlot.cs:2881-2897`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IconDraw {
    pub center: [f32; 2],
    pub scale: f32,
    pub color: [u8; 4],
    pub flip: bool,
    pub second: Option<[u8; 4]>,
}

/// The shared `DrawItemIcon` resolve (`UI/ItemSlot.cs:2854-2897`, context 40 -
/// none of the 37/13 context arms applies): the colour-and-scale chain, the
/// `GetAlpha` tint, the flip and the `item.color != Transparent` second
/// pass over the UNMODIFIED environment colour (`DrawItem_GetColorAndScale`
/// copies `currentWhite` into `itemLight`, `:2974`). `itemFade = 1` at every
/// furniture site, so the `* itemFade` truncation is a no-op.
fn icon_resolve(
    item: &TeItem,
    item_scale: f32,
    item_alpha: i32,
    item_color: [u8; 4],
    g_fade: u8,
    env: [u8; 4],
    size_limit: f32,
    frame_w: i32,
    frame_h: i32,
    ess_scale: f32,
    disco: [u8; 3],
    center: [f32; 2],
    flip: bool,
) -> IconDraw {
    let (item_light, scale) = draw_item_color_and_scale(
        item.kind, item_scale, env, size_limit, frame_w, frame_h, ess_scale, disco,
    );
    // `if (item.color != Color.Transparent)` (`UI/ItemSlot.cs:2889`). XNA's
    // `Color.Transparent` is `new Color(0)` = (0, 0, 0, 0)
    // (`Microsoft.Xna.Framework.Color`, MonoGame `Color.cs`), which is exactly
    // `default(Color)` — the `Item.ResetStats` `color = default;` row
    // (`Item.cs:41195`), so a plain item skips the second pass. The
    // `(255, 255, 255, 0)` `SetDefaults` rows are NOT Transparent: they carry
    // an alpha-0 env-light tint, which XNA's premultiplied `AlphaBlend` ADDS
    // (`sprite.wgsl:345-351`).
    let second = if item_color != [0, 0, 0, 0] {
        Some(item_get_color(item_color, env))
    } else {
        None
    };
    IconDraw {
        center,
        scale,
        color: item_get_alpha(item.kind, item_alpha, g_fade, disco, item_light),
        flip,
        second,
    }
}

/// The 395 item-frame arm (`TileDrawing.cs:8106-8115`):
/// `ItemSlot.DrawItemIcon` centred on `(x*16 + 16, y*16 + 16) + off`,
/// context 40, `scale = item.scale`, `sizeLimit = 20`, no flip. `None` on
/// an air item (`item2.IsAir`, `:8109`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_frame_icon(
    item: &TeItem,
    item_scale: f32,
    item_alpha: i32,
    item_color: [u8; 4],
    g_fade: u8,
    env: [u8; 4],
    frame_w: i32,
    frame_h: i32,
    ess_scale: f32,
    disco: [u8; 3],
    x: i32,
    y: i32,
    off: [f32; 2],
) -> Option<IconDraw> {
    if item.is_air() {
        return None;
    }
    let center = [
        (x * 16) as f32 + 16.0 + off[0],
        (y * 16) as f32 + 16.0 + off[1],
    ];
    Some(icon_resolve(
        item, item_scale, item_alpha, item_color, g_fade, env, 20.0, frame_w, frame_h,
        ess_scale, disco, center, false,
    ))
}

/// The 471 weapons-rack TE arm (`TileDrawing.cs:8143-8157`):
/// `ItemSlot.DrawItemIcon` centred on `(x*16 + 24, y*16 + 24) + off`,
/// context 40, `scale = item.scale`, `sizeLimit = 40`, flipped when the
/// anchor's `frameX >= 54` (`:8151-8154`). `None` on an air item.
#[allow(clippy::too_many_arguments)]
pub(crate) fn weapons_rack_te_icon(
    item: &TeItem,
    item_scale: f32,
    item_alpha: i32,
    item_color: [u8; 4],
    g_fade: u8,
    env: [u8; 4],
    frame_w: i32,
    frame_h: i32,
    ess_scale: f32,
    disco: [u8; 3],
    x: i32,
    y: i32,
    frame_x: i16,
    off: [f32; 2],
) -> Option<IconDraw> {
    if item.is_air() {
        return None;
    }
    let center = [
        (x * 16) as f32 + 24.0 + off[0],
        (y * 16) as f32 + 24.0 + off[1],
    ];
    let flip = frame_x >= 54;
    Some(icon_resolve(
        item, item_scale, item_alpha, item_color, g_fade, env, 40.0, frame_w, frame_h,
        ess_scale, disco, center, flip,
    ))
}

/// The 520 food-platter arm's draw (`TileDrawing.cs:8116-8141`): the source
/// frame is `Frame(1, 3, 0, 2)` for food (`ItemID.Sets.IsFood`) else the
/// whole texture; NO size clamp — the scale is `GetItemLight`'s pulse
/// scale only (`:8131-8132`); the origin is the INTEGER `(width/2, height)`
/// (`:8135`); the position is `(x*16 + 8, y*16 + 16) + off` then `Y += 2`
/// (`:8133-8134`); flipped when the anchor's `frameX == 0` (`:8127`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FoodPlatterDraw {
    /// The draw position (the origin anchor), world pixels.
    pub pos: [f32; 2],
    /// The integer origin `(width/2, height)` in source pixels.
    pub origin: [f32; 2],
    pub scale: f32,
    pub color: [u8; 4],
    pub flip: bool,
    pub second: Option<[u8; 4]>,
    /// `Some([src_y, frame_w, frame_h])` — the `Frame(1, 3, 0, 2)` cell for
    /// food (the BOTTOM third of the sheet, row offset `2 * (sheet_h / 3)`,
    /// J9-14); `None` = the whole texture.
    pub food_frame: Option<[i32; 3]>,
}

/// The food-platter resolve. `sheet_w/sheet_h` are the item texture's
/// native size; `is_food` is `ItemID.Sets.IsFood[type]`
/// (`crate::sortdata::IS_FOOD`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn food_platter_draw(
    item: &TeItem,
    _item_alpha: i32,
    item_color: [u8; 4],
    _g_fade: u8,
    env: [u8; 4],
    sheet_w: i32,
    sheet_h: i32,
    is_food: bool,
    ess_scale: f32,
    disco: [u8; 3],
    x: i32,
    y: i32,
    frame_x: i16,
    off: [f32; 2],
) -> Option<FoodPlatterDraw> {
    if item.is_air() {
        return None;
    }
    // TileDrawing.cs:8123 — `value2.Frame(1, 3, 0, 2)`: Utils.Frame's
    // integer divide (Utils.cs:1344-1349), row 2 of 3.
    let (fw, fh) = if is_food {
        (sheet_w, sheet_h / 3)
    } else {
        (sheet_w, sheet_h)
    };
    // TileDrawing.cs:8131-8132 — GetItemLight over the light colour, the
    // scale starts at 1 and only the pulse arm writes it.
    let (current, scale) = get_item_light(env, item.kind, ess_scale, disco);
    let pos = [
        (x * 16) as f32 + 8.0 + off[0],
        (y * 16) as f32 + 16.0 + off[1] + 2.0,
    ];
    let second = if item_color != [0, 0, 0, 0] {
        // TileDrawing.cs:8137-8139 — item3.GetColor(color2), color2 the
        // UNMODIFIED light colour.
        Some(item_get_color(item_color, env))
    } else {
        None
    };
    Some(FoodPlatterDraw {
        pos,
        origin: [(fw / 2) as f32, fh as f32],
        scale,
        // `TileDrawing.cs:8136`: the base pass draws `currentColor` (the
        // `GetItemLight` output) directly — `Item.GetAlpha` is NOT applied in
        // this arm (unlike `ItemSlot.DrawItemIcon`).
        color: current,
        flip: frame_x == 0,
        second,
        food_frame: is_food.then_some([2 * fh, fw, fh]),
    })
}

/// The `item.color` second-pass tint shared by the 334 display arm
/// (`TileDrawing.cs:8101-8104`) — exposed for the wiring step's
/// `push_weapon_rack_item` companion (`special_tiles.rs`).
pub(crate) fn rack_second_pass(item_color: [u8; 4], env: [u8; 4]) -> Option<[u8; 4]> {
    (item_color != [0, 0, 0, 0]).then(|| item_get_color(item_color, env))
}

/// The XNA byte tint → the renderer's float tint (the `special_tiles`
/// convention). Re-exported for the wiring step's push helpers.
pub(crate) fn tint(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

// ---------------------------------------------------------------------------
// TEDisplayDoll.Draw — the pose / placement decision (TEDisplayDoll.cs:339-495)
// ---------------------------------------------------------------------------

/// `DisplayDollPoseID` (`DisplayDollPoseID.cs:3-14`): the pose byte's enum.
/// 0-3 are the always-valid poses; 4-8 (Use1-5) need the misc item's
/// useStyle to support them (`IsValidPose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum DollPose {
    Standing = 0,
    Sitting = 1,
    Jumping = 2,
    Walking = 3,
    Use1 = 4,
    Use2 = 5,
    Use3 = 6,
    Use4 = 7,
    Use5 = 8,
}

impl DollPose {
    fn from_byte(b: u8) -> Option<Self> {
        Some(match b {
            0 => DollPose::Standing,
            1 => DollPose::Sitting,
            2 => DollPose::Jumping,
            3 => DollPose::Walking,
            4 => DollPose::Use1,
            5 => DollPose::Use2,
            6 => DollPose::Use3,
            7 => DollPose::Use4,
            8 => DollPose::Use5,
            _ => return None,
        })
    }
}

/// One `SupportedUseStylePoses` row (`TEDisplayDoll.DisplayDollPose`,
/// `TEDisplayDoll.cs:17-24`): the pose, the `itemAnimation` fraction of the
/// 1000-tick max, and the optional aim radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UsePose {
    pub pose: DollPose,
    pub item_anim_percent: f32,
    pub item_aim_radians: Option<f32>,
}

/// `TEDisplayDoll`'s static `SupportedUseStylePoses` table
/// (`TEDisplayDoll.cs:56-83`, the `RegisterUsePose` calls in order). The
/// key is `Item.useStyle`; the aim literals are the C#'s — `0.7853981f`
/// is the written π/4 approximation, `-PI/2`/`-PI/4`/`PI/2` the casts.
pub(crate) fn supported_use_poses(use_style: u8) -> &'static [UsePose] {
    const P: f32 = std::f32::consts::PI;
    // :56-60 — the swing family, five poses down the use fraction.
    const SWING: &[UsePose] = &[
        UsePose { pose: DollPose::Use1, item_anim_percent: 1.0, item_aim_radians: None },
        UsePose { pose: DollPose::Use2, item_anim_percent: 0.8, item_aim_radians: None },
        UsePose { pose: DollPose::Use3, item_anim_percent: 0.6, item_aim_radians: None },
        UsePose { pose: DollPose::Use4, item_anim_percent: 0.4143, item_aim_radians: None },
        UsePose { pose: DollPose::Use5, item_anim_percent: 0.2, item_aim_radians: None },
    ];
    // :61-63, :69-73 — the single-pose use styles.
    const SINGLE: &[UsePose] = &[
        UsePose { pose: DollPose::Use1, item_anim_percent: 0.5, item_aim_radians: None },
    ];
    // :64-68 / :77-81 — the gun (5) and spear (13) aim ladders.
    const AIM_LADDER: &[UsePose] = &[
        UsePose { pose: DollPose::Use1, item_anim_percent: 0.5, item_aim_radians: Some(-P / 2.0) },
        UsePose { pose: DollPose::Use2, item_anim_percent: 0.5, item_aim_radians: Some(-P / 4.0) },
        UsePose { pose: DollPose::Use3, item_anim_percent: 0.5, item_aim_radians: Some(0.0) },
        UsePose { pose: DollPose::Use4, item_anim_percent: 0.5, item_aim_radians: Some(0.7853981) },
        UsePose { pose: DollPose::Use5, item_anim_percent: 0.5, item_aim_radians: Some(P / 2.0) },
    ];
    // :74-76 — the drink tilt (useStyle 12).
    const DRINK: &[UsePose] = &[
        UsePose { pose: DollPose::Use1, item_anim_percent: 0.75, item_aim_radians: None },
        UsePose { pose: DollPose::Use2, item_anim_percent: 0.5, item_aim_radians: None },
        UsePose { pose: DollPose::Use3, item_anim_percent: 0.25, item_aim_radians: None },
    ];
    match use_style {
        1 => SWING,
        7 | 3 | 4 | 6 | 2 | 8 | 9 | 11 | 14 | 15 => SINGLE,
        5 | 13 => AIM_LADDER,
        12 => DRINK,
        _ => &[],
    }
}

/// `IsValidPose` (`TEDisplayDoll.cs:135-155`): poses 0-3 always valid; a
/// Use pose is valid only when the misc item is present and its useStyle
/// supports that exact pose. `misc_use_style` is `None` for an air misc.
pub(crate) fn doll_pose_valid(pose: u8, misc_use_style: Option<u8>) -> bool {
    if pose <= 3 {
        return true;
    }
    let Some(style) = misc_use_style else {
        return false;
    };
    let Some(p) = DollPose::from_byte(pose) else {
        return false;
    };
    supported_use_poses(style).iter().any(|row| row.pose == p)
}

/// `TEDisplayDoll.cs:476-483`: the preview scans the support ladder for the
/// RAW `_pose` byte (`(DisplayDollPoseID)_pose == item4.Pose`), not the
/// normalized `DollDraw::pose` (A07-0243). An out-of-range byte matches no row.
fn doll_preview_pose(key: u8, raw_pose: u8) -> Option<&'static UsePose> {
    let want = DollPose::from_byte(raw_pose)?;
    supported_use_poses(key).iter().find(|u| u.pose == want)
}

/// The resolved doll draw state — the fields `TEDisplayDoll.Draw` writes
/// onto `_dollPlayer` before `PlayerFrame`/`DrawPlayer`
/// (`TEDisplayDoll.cs:339-495`). The renderer consumes these; the actual
/// `LegacyPlayerRenderer.DrawPlayer` call is the wiring step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DollDraw {
    /// `dollPlayer.direction` (`:349-355`): -1 default, +1 when the anchor
    /// `frameX % 72 == 36`.
    pub direction: i32,
    /// `dollPlayer.Male` (`:350,356-359`): true default, false when
    /// `frameX / 72 == 1` (the womannequin column).
    pub male: bool,
    /// The raw `_pose` byte (`:478`): the held-projectile preview matches its
    /// Use pose against this, BEFORE `IsValidPose`/mount normalization
    /// (A07-0243 / `TEDisplayDoll.cs:462-483`).
    pub pose_byte: u8,
    /// The effective pose after `IsValidPose` + the mount override
    /// (`:393-405`): an invalid pose falls to Standing; a mounted doll
    /// forces Sitting/Jumping to Standing.
    pub pose: DollPose,
    /// `dollPlayer.velocity` (`:406-452`): Zero for Standing/Sitting/use,
    /// UnitX*direction for Walking, UnitY for Jumping.
    pub velocity: [f32; 2],
    /// `num2` (`:392,419`): the sitting Y lift, 14 when Sitting else 0.
    pub sit_lift: f32,
    /// `dollPlayer.sitting.isSitting` (`:370,418`).
    pub sitting: bool,
    /// `dollPlayer.itemAnimationMax`/`itemAnimation` (`:371-372,437-438`):
    /// 0/0 for the non-use poses, 1000/(int)(1000*percent) for a use pose.
    pub item_animation_max: i32,
    pub item_animation: i32,
    /// `dollPlayer.itemRotation` (`:439-447`): 0 default, the aim radians
    /// (negated when direction == -1) for a use pose with an aim.
    pub item_rotation: f32,
    /// The walking leg/body row (`:413-414`): `legFrame.Height * 9` when
    /// Walking, else the rest row 0. The renderer reads it as the frame Y.
    pub leg_frame_row: u32,
    /// `dollPlayer.position` (`:454`):
    /// `(tileLeftX+1, tileTopY+3)*16 + (-width/2, -height-6+num2)`.
    pub position: [f32; 2],
    /// The mount type from `_equip[8]` (`:373-389`): -1 = no mount.
    pub mount_type: i32,
}

/// `TEDisplayDoll.Draw`'s decision half (`TEDisplayDoll.cs:339-495`).
/// `frame_x` is the anchor tile's `frameX`; `equip8_mount` is
/// `_equip[8].mountType` (-1 when air); `misc_use_style` is the misc item's
/// useStyle (None when air); `width`/`height` are the doll player's hitbox
/// (20/42 stock, grown by the mount). The armor/dye copy, ResetEffects,
/// UpdateDyes, DisplayDollUpdate and the held-projectile preview ride the
/// wiring step — this resolves the pose, velocity, frames and position.
pub(crate) fn display_doll_draw(
    pose_byte: u8,
    frame_x: i16,
    equip8_mount: i32,
    misc_use_style: Option<u8>,
    width: f32,
    height: f32,
    tile_left_x: i32,
    tile_top_y: i32,
) -> DollDraw {
    // :349-359 — direction and gender off the anchor frame.
    let mut direction = -1i32;
    let mut male = true;
    if frame_x as i32 % 72 == 36 {
        direction = 1;
    }
    if frame_x as i32 / 72 == 1 {
        male = false;
    }
    // :393-397 — the pose, invalid falls to Standing.
    let mut pose = if doll_pose_valid(pose_byte, misc_use_style) {
        DollPose::from_byte(pose_byte).unwrap_or(DollPose::Standing)
    } else {
        DollPose::Standing
    };
    // :398-405 — a mounted doll forces Sitting/Jumping to Standing.
    let mounted = equip8_mount != -1;
    if mounted && (pose == DollPose::Sitting || pose == DollPose::Jumping) {
        pose = DollPose::Standing;
    }
    // :406-452 — the per-pose velocity / frames / item animation.
    let mut velocity = [0.0f32, 0.0];
    let mut sit_lift = 0.0f32;
    let mut sitting = false;
    let mut item_animation_max = 0i32;
    let mut item_animation = 0i32;
    let mut item_rotation = 0.0f32;
    let mut leg_frame_row = 0u32;
    match pose {
        DollPose::Standing => {}
        DollPose::Walking => {
            velocity = [direction as f32, 0.0];
            // :413-414 — legFrame.Y = Height*9, bodyFrame.Y follows.
            leg_frame_row = 9;
        }
        DollPose::Sitting => {
            sitting = true;
            sit_lift = 14.0;
        }
        DollPose::Jumping => {
            velocity = [0.0, 1.0];
        }
        _ => {
            // :427-449 — the use pose: find the matching row, set the
            // 1000-tick animation and the aim rotation.
            if let Some(style) = misc_use_style {
                for row in supported_use_poses(style) {
                    if row.pose == pose {
                        item_animation_max = 1000;
                        item_animation = (1000.0 * row.item_anim_percent) as i32;
                        item_rotation = 0.0;
                        if let Some(aim) = row.item_aim_radians {
                            item_rotation = aim;
                            if direction == -1 {
                                item_rotation *= -1.0;
                            }
                        }
                        break;
                    }
                }
            }
        }
    }
    // :454 — position = (tileLeftX+1, tileTopY+3)*16 + (-width/2, -height-6+num2).
    let position = [
        (tile_left_x + 1) as f32 * 16.0 - width / 2.0,
        (tile_top_y + 3) as f32 * 16.0 - height - 6.0 + sit_lift,
    ];
    DollDraw {
        direction,
        male,
        pose_byte,
        pose,
        velocity,
        sit_lift,
        sitting,
        item_animation_max,
        item_animation,
        item_rotation,
        leg_frame_row,
        position,
        mount_type: equip8_mount,
    }
}

// ---------------------------------------------------------------------------
// TEHatRack.Draw — the two-hat placement (TEHatRack.cs:165-201)
// ---------------------------------------------------------------------------

/// One hat's draw placement from `TEHatRack.Draw` (`TEHatRack.cs:165-201`).
/// The rack draws its two hats as two invisible-body doll players, each
/// carrying one head-slot item; the renderer draws only the head layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HatRackDraw {
    /// The first hat's draw direction (`:185`'s `direction *= -1`): the
    /// negated frame direction. The second hat draws at `-direction`
    /// (`:198` flips it back).
    pub direction: i32,
    /// The shared anchor `vector = (tileLeftX+1.5, tileTopY+4)*16` (`:184`).
    pub anchor: [f32; 2],
    /// First hat position (`:186`):
    /// `vector + (-width/2, -height-6) + (direction*14, -2)`.
    pub hat0_pos: [f32; 2],
    /// Second hat position (`:199`):
    /// `vector + (-width/2, -height-6) + (direction*12, 16)` — the
    /// direction is negated AGAIN between the two draws (`:198`).
    pub hat1_pos: [f32; 2],
    /// `TEHatRack.cs:195-197`: the second hat's `PlayerFrame` runs with
    /// `skipAnimatingValuesInPlayerFrame = true` (set before, cleared after).
    /// J9-15 — the consumer reproduces the frozen frame from this flag.
    pub hat1_skip_animating: bool,
}

/// `TEHatRack.Draw`'s placement half (`TEHatRack.cs:165-201`). `frame_x`
/// is the anchor tile's `frameX`; `width`/`height` the doll player hitbox.
/// The direction flips twice (`:185` then `:198`), so the second hat's
/// offset uses the ORIGINAL frame direction while the first uses its
/// negation. Both hats draw with `invis = true` (`:180,192`) — only the
/// head armor layer shows.
pub(crate) fn hat_rack_draw(
    frame_x: i16,
    width: f32,
    height: f32,
    tile_left_x: i32,
    tile_top_y: i32,
) -> HatRackDraw {
    // :168-173 — direction -1 default, +1 when frameX % 216 == 54.
    let mut direction = -1i32;
    if frame_x as i32 % 216 == 54 {
        direction = 1;
    }
    // :184 — the shared anchor.
    let anchor = [
        (tile_left_x as f32 + 1.5) * 16.0,
        (tile_top_y + 4) as f32 * 16.0,
    ];
    let base = [-width / 2.0, -height - 6.0];
    // :185 — direction *= -1 before the first hat.
    let d0 = -direction;
    let hat0_pos = [
        anchor[0] + base[0] + d0 as f32 * 14.0,
        anchor[1] + base[1] - 2.0,
    ];
    // :198 — direction *= -1 again (back to the frame direction).
    let d1 = -d0;
    let hat1_pos = [
        anchor[0] + base[0] + d1 as f32 * 12.0,
        anchor[1] + base[1] + 16.0,
    ];
    HatRackDraw { direction: d0, anchor, hat0_pos, hat1_pos, hat1_skip_animating: true }
}

// ---------------------------------------------------------------------------
// The held-projectile preview (TEDisplayDoll.cs:458-490 → Projectile.AI_DisplayDoll)
// ---------------------------------------------------------------------------

/// `ProjectileID.Sets.DisplayDollDrawUseStyle` (`ID/ProjectileID.cs:25`):
/// every listed projectile previews under useStyle 5 (the gun aim ladder)
/// regardless of its item's own useStyle; the default is -1.
const DISPLAY_DOLL_DRAW_USE_STYLE: [u16; 66] = [
    301, 933, 1100, 6, 19, 33, 52, 106, 113, 182, 272, 320, 333, 383, 866, 867, 902, 1000,
    1052, 491, 273, 481, 636, 3, 21, 48, 54, 69, 70, 621, 93, 166, 304, 318, 330, 370, 371,
    497, 510, 520, 599, 861, 868, 869, 936, 996, 1085, 507, 598, 28, 29, 37, 470, 516, 519,
    637, 773, 903, 904, 905, 906, 910, 911, 1077, 1086, 1087,
];

/// The set's value for a projectile kind (`SetFactory.CreateIntSet(-1, …)`):
/// 5 for the listed kinds, -1 otherwise.
pub(crate) fn display_doll_draw_use_style(kind: u16) -> i32 {
    if DISPLAY_DOLL_DRAW_USE_STYLE.contains(&kind) { 5 } else { -1 }
}

/// `ProjectileID.Sets.IsAPhaseblade` (`ID/ProjectileID.cs:33`): the aiStyle-3
/// arm refuses to preview these (`Projectile.cs:22873-22876`).
const IS_A_PHASEBLADE: [u16; 19] = [
    1059, 1060, 1061, 1062, 1063, 1064, 1065, 1066, 1067, 1068, 1069, 1070, 1071, 1072,
    1075, 1076, 1101, 1102, 1074,
];

/// The doll player's geometry the preview reads (`Player.MountedCenter`
/// `Player.cs:3337-3341`, `HandPosition` `:4176-4203`, `GetArmPosition`
/// `:51298-51318`). The wiring step derives these from the live doll
/// `Player` after `PlayerFrame`; the pure machine takes them as inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DollProjEnv {
    /// `dollPlayer.direction` (the resolved [`DollDraw::direction`]).
    pub direction: i32,
    /// `doll.MountedCenter` — `(position.X + width/2, position.Y +
    /// BaseHeight/2 + HeightOffsetHitboxCenter)`.
    pub mounted_center: [f32; 2],
    /// `doll.Center` — `(position.X + width/2, position.Y + height/2)`.
    pub center: [f32; 2],
    /// `doll.Bottom` — `(position.X + width/2, position.Y + height)`.
    pub bottom: [f32; 2],
    /// `doll.GetArmPosition()` (`Player.cs:51298-51318`) — the aiStyle-165
    /// flail anchor.
    pub arm_position: [f32; 2],
    /// `doll.HandPosition` (`Player.cs:4176-4203`): `None` where the mount's
    /// `HandPosition` delegate is `DelegateMethods.Mount.NoPosition`
    /// (`Mount.cs:2254/2318/2370/2425/2488` — Wolf 52, Velociraptor 54,
    /// Rat 55, Bat 56, Pixie 61). `item_display` then keeps
    /// `MountedCenter + spin` as the C# `HasValue` gate does.
    pub hand_position: Option<[f32; 2]>,
    /// `doll.bodyFrame.Y / 56` — the body row the on-hand table indexes.
    pub body_frame_row: u32,
    /// `doll.gravDir` (1 stock; the doll never flips gravity).
    pub grav_dir: f32,
    /// `doll.miscCounter` (`Player.UpdateMiscCounter`, `:29295-29301`).
    pub misc_counter: u32,
    /// `doll.mount.PlayerOffset` (`Mount.cs:407-420`) — the per-frame
    /// player Y offset; 0 when unmounted.
    pub mount_player_offset: i32,
    /// `doll.sitting.isSitting` — the `RotatedRelativePoint` sitting term.
    pub sitting: bool,
    /// `GetSittingOffsetInfo`'s `seatAdjustment` (`PlayerSittingHelper.cs:
    /// 23-24`): `-4 + (int)offsetForSeat.Y`; 0 when not seated.
    pub seat_y_offset: i32,
    /// `doll.width` — the live hitbox width after `mount.SetMount`
    /// (`Mount.cs:6328-6329`); the `HandPosition` x term
    /// (`Player.cs:4197`) and the `GetArmPosition` width term (`:51309-51310`).
    pub width: f32,
    /// `doll.BaseHeight` (`Player.cs:3322`): `height - HeightOffsetBoost`,
    /// the `GetArmPosition` height term (`:51309-51310`).
    pub base_height: f32,
    /// `doll.mount.Type` (`Player.cs:379`; -1 = no mount): the wolf (52) and
    /// velociraptor (54) arms of `GetArmPosition` /
    /// `ApplyItemPositionOffsetFromMount` (`:51311-51316`, `:52138-52264`).
    pub mount_type: i32,
    /// `doll.mount.PlayerOffsetHitbox` (`Player.cs:3246`): the wolf `GetArmPosition`
    /// Y drop (`:51313`); 0 when unmounted.
    pub mount_player_offset_hitbox: i32,
    /// The held item's `useStyle`/`holdStyle`/`type` and `itemAnimation` —
    /// the `ApplyItemPositionOffsetFromMount` (`:52109-52266`) inputs.
    pub use_style: u8,
    pub hold_style: u8,
    pub item_type: i32,
    pub item_animation: i32,
    /// The synthetic doll player's `velocity` (`TEDisplayDoll.Draw` pose:
    /// Walking `(direction, 0)`, Jumping `(0, 1)`, else zero — `Player.velocity`
    /// read by the 481 Chain40 link damping, `Main.cs:30154-30178`).
    pub player_velocity: [f32; 2],
}

/// The previewed projectile's `SetDefaults` slice the machine reads:
/// `width`/`height` (the box), `aiStyle`, `scale`, `alpha`, `drawLayer`.
/// The wiring step resolves it from `proj_data(kind)` plus the per-type
/// overrides the generated table omits (the module's `doll_proj_defaults`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DollProjDefaults {
    pub w: f32,
    pub h: f32,
    pub ai_style: u8,
    pub scale: f32,
    pub alpha: i32,
    pub draw_layer: i32,
}

/// The `SetDefaults` rows for the kinds `AI_DisplayDoll` previews that the
/// generated `proj_data` table does not carry (or carries with a different
/// box). Every row is the C# `SetDefaults` arm verbatim (`Projectile.cs`,
/// the cited line). `None` = fall through to `proj_data`.
pub(crate) fn doll_proj_defaults(kind: u16) -> Option<DollProjDefaults> {
    let (w, h, ai, scale, alpha, layer) = match kind {
        // :864-872 — the Enchanted Boomerang 6.
        6 => (22.0, 22.0, 3, 1.0, 0, 0),
        // :1008-1016 — the Flamarang 19.
        19 => (22.0, 22.0, 3, 1.0, 0, 0),
        // :1152-1160 — the Thorn Chakram 33, scale 0.9.
        33 => (38.0, 38.0, 3, 0.9, 0, 0),
        // :1345-1353 — the Wooden Boomerang 52.
        52 => (22.0, 22.0, 3, 1.0, 0, 0),
        // :1765-1773 — the Shuriken 93… no, the Poisoned Knife 93 is
        // :1765; the box 12x12, aiStyle 2.
        93 => (12.0, 12.0, 2, 1.0, 0, 0),
        // :2012-2020 — the Ice Boomerang 113.
        113 => (22.0, 22.0, 3, 1.0, 0, 0),
        // :2686-2694 — the Light Disc 182.
        182 => (30.0, 30.0, 3, 1.0, 0, 0),
        // :3612-3621 — the Paladin's Hammer 272, scale 0.9, alpha 0 (ctor
        // default: the C# arm never assigns it).
        272 => (32.0, 32.0, 3, 0.9, 0, 0),
        // :3916-3924 — the Death Sickle 301.
        301 => (38.0, 38.0, 3, 1.0, 0, 0),
        // :3952-3960 — the Fruitcake Chakram 304, alpha 255.
        304 => (30.0, 30.0, 2, 1.0, 255, 0),
        // :4112-4120 — the Bloody Machete 318.
        318 => (12.0, 14.0, 2, 1.0, 0, 0),
        // :4130-4138 — the Combat Wrench 320.
        320 => (34.0, 34.0, 3, 1.0, 0, 0),
        // :4226-4234 — the Bone Glove 330… the box 22x22, aiStyle 2.
        330 => (22.0, 22.0, 2, 1.0, 0, 0),
        // :4258-4266 — the Bananarang 333, scale 0.9.
        333 => (38.0, 38.0, 3, 0.9, 0, 0),
        // :4536-4543 — the Vampire Knives 370.
        370 => (14.0, 14.0, 2, 1.0, 0, 0),
        // :4544-4552 — the Scourge of the Corruptor 371.
        371 => (14.0, 14.0, 2, 1.0, 0, 0),
        // :5091-5099 — the Hornet minion 439 (drawLayer 7).
        439 => (22.0, 22.0, 75, 1.0, 0, 7),
        // :5162-5170 — the Laser Drill 445 (drawLayer 7).
        445 => (10.0, 10.0, 75, 1.0, 0, 7),
        // :5404-5412 — the Flairon 491.
        491 => (26.0, 26.0, 9, 1.0, 0, 0),
        // :5561-5569 — the Shadowflame Knife 481, alpha 255.
        481 => (22.0, 22.0, 13, 1.0, 255, 0),
        // :5705-5713 — the Flying Knife 497.
        497 => (30.0, 30.0, 2, 1.0, 0, 0),
        // :5770-5778 — the Javelin 507.
        507 => (16.0, 16.0, 1, 1.0, 0, 0),
        // :5833-5841 — the Bone Javelin 510: box 18x18, aiStyle 2; no `scale`
        // write — `SetDefaults` reset it to 1f (`:800`) and the 1.1f at `:5849`
        // belongs to type 511 (`:5842-5853`).
        510 => (18.0, 18.0, 2, 1.0, 0, 0),
        // :6094-6102 — the Magic Dagger 535 (drawLayer 8).
        535 => (18.0, 18.0, 100, 1.0, 0, 8),
        // :6437-6445 — the Magnet Sphere 595 (drawLayer 7).
        595 => (68.0, 64.0, 75, 1.0, 0, 7),
        // :6834-6845 — the Last Prism 633: box 14x18, aiStyle 75, drawLayer 7.
        633 => (14.0, 18.0, 75, 1.0, 0, 7),
        // :6522-6530 — the Snowball 599: box 22x22, aiStyle 2; no
        // `drawLayer` write (drawLayer stays 0).
        599 => (22.0, 22.0, 2, 1.0, 0, 0),
        // :6620-6628 — the Pirate minion 615 (drawLayer 7).
        615 => (22.0, 22.0, 75, 1.0, 0, 7),
        // :7366-7374 — the Meowmere 697, scale 1.35, alpha 255, layer 7.
        697 => (16.0, 16.0, 140, 1.35, 255, 7),
        // :7402-7410 — the Star Wrath 699, alpha 255, layer 7.
        699 => (24.0, 24.0, 142, 1.0, 255, 7),
        // :7572-7580 — the Spider minion 714 (drawLayer 7).
        714 => (22.0, 22.0, 75, 1.0, 0, 7),
        // :7736-7744 — the Rainbow Crystal 735 (drawLayer 7).
        735 => (68.0, 64.0, 75, 1.0, 0, 7),
        // :8312-8320 — the Phaseblade 866.
        866 => (30.0, 30.0, 3, 1.0, 0, 0),
        // :8325-8333 — the Phasesaber 867.
        867 => (22.0, 22.0, 3, 1.0, 0, 0),
        // :8599-8607 — the Code 2 902.
        902 => (20.0, 20.0, 3, 1.0, 0, 0),
        // :8781-8789 — the Terrarian 927 (drawLayer 7).
        927 => (40.0, 40.0, 75, 1.0, 0, 7),
        // :8950-8957 — the Amarok 936: box 14x14, aiStyle 2, `Opacity = 0.6f`;
        // no `alpha` write — `SetDefaults` reset it to 0 (`:794`), and the
        // aiStyle-2 arm clears it anyway (`:22861`).
        936 => (14.0, 14.0, 2, 1.0, 0, 0),
        // :9458-9466 — the Cascade 996.
        996 => (18.0, 18.0, 2, 1.0, 0, 0),
        // :10125-10133 — the Kraken 1085.
        1085 => (18.0, 18.0, 2, 1.0, 0, 0),
        _ => return None,
    };
    Some(DollProjDefaults { w, h, ai_style: ai, scale, alpha, draw_layer: layer })
}

/// The preview dummy's `SetDefaults` slice: the explicit rows above first,
/// then `proj_data` with the kind's `SetDefaults` `drawLayer`
/// (A07-0242 / `Projectile.cs:770` reset + per-kind writes). `drawLayer`
/// must not be guessed from `aiStyle` alone: 611/630/705 (aiStyle 75),
/// 707 (140) and 708 (142) write `drawLayer = 7` (`:6617`, `:6815`,
/// `:7527`, `:7544`), while 629 (aiStyle 122, `:6795-6806`) stays 0.
/// The `DefaultTo*` helpers (`:10760-10843`) write 7 too for whip/spear/
/// drill-shortsword/flail/yoyo; the yoyo counterweights override it to 0
/// (`:6124-6133`).
pub(crate) fn doll_preview_defaults(kind: u16) -> Option<DollProjDefaults> {
    doll_proj_defaults(kind).or_else(|| {
        crate::projectile::proj_data(kind).map(|d| {
            let layer = crate::projectile::set_defaults_draw_layer(kind);
            let draw_layer = if layer != 0 {
                i32::from(layer)
            } else if matches!(d.ai_style, 15 | 19 | 20 | 99 | 161 | 165)
                && !matches!(kind, 556..=561 | 1079)
            {
                7
            } else {
                0
            };
            DollProjDefaults {
                w: d.w,
                h: d.h,
                ai_style: d.ai_style,
                scale: d.scale,
                alpha: d.alpha,
                draw_layer,
            }
        })
    })
}

/// The resolved preview draw: the projectile's centre, rotation, scale,
/// alpha and sprite direction, plus the `drawLayer` the renderer routes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DollProjDraw {
    pub center: [f32; 2],
    pub rotation: f32,
    pub scale: f32,
    pub alpha: i32,
    pub sprite_direction: i32,
    pub draw_layer: i32,
    /// `Projectile.frame` — the misc-counter frame the 75/161/100 arms pin.
    pub frame: i32,
    /// `Projectile.ai[0..4]` — the dummy `AI_DisplayDoll` writes it
    /// (`Projectile.cs:22871` 301 `ai[0] = -1000`, `:23099` Zenith
    /// 1094/1113 `ai[0] = 1000`, `:23116` 445 `ai[2] = -1000`, `:23143`
    /// 714 hue `ai[0] = CalculateFrameFromMiscCounter(90, 0, 90)`,
    /// `:23313-23314` whip 165 `ai[0] = 12` / `ai[1] = 0.4`); the preview
    /// readers (`DrawProjDirect`, `FillWhipControlPoints`) consume it.
    pub ai: [f32; 4],
    /// `Projectile.velocity` set by `AI_DisplayDoll_ItemDisplay`
    /// (`Projectile.cs:22698`) or the aiStyle arm — read by the `DrawProjDirect`
    /// aiStyle-13 chain branches (`Main.cs:29972-30346`) and 481 damping.
    pub velocity: [f32; 2],
}

/// `Utils.RotatedBy` about the origin (`Utils.cs:1675-1684`).
fn rotated(v: [f32; 2], radians: f32) -> [f32; 2] {
    let (c, s) = (radians.cos(), radians.sin());
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `Vector2.SafeNormalize(Vector2.Zero)` (`Utils.cs:1928-1935`): a zero
/// vector OR any NaN component returns the zero default (`HasNaNs()`).
fn safe_normalize(v: [f32; 2]) -> [f32; 2] {
    if v[0].is_nan() || v[1].is_nan() {
        return [0.0, 0.0];
    }
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len == 0.0 { [0.0, 0.0] } else { [v[0] / len, v[1] / len] }
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] { [a[0] + b[0], a[1] + b[1]] }
fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] { [a[0] - b[0], a[1] - b[1]] }
fn mul(v: [f32; 2], s: f32) -> [f32; 2] { [v[0] * s, v[1] * s] }

/// `Player.CalculateFrameFromMiscCounter` (`Player.cs:4241-4262`): the
/// 300-tick misc-counter cycle remapped onto `[minFrame, maxFrame]`.
pub(crate) fn calculate_frame_from_misc_counter(
    misc_counter: u32,
    framerate: i32,
    min_frame: i32,
    max_frame: i32,
) -> i32 {
    let num = 300.0f32;
    let mut num2 = 0i32;
    let mut num3 = 0i32;
    while (num3 as f32) < num {
        num2 += 1;
        num3 += framerate * (max_frame + min_frame);
        if (num3 as f32) >= num {
            num2 += 1;
            break;
        }
    }
    if num2 <= 0 {
        num2 = 1;
    }
    let num4 = 1.0 / num2 as f32;
    let t = (misc_counter as f32 / num) % num4;
    // Utils.Remap(t, 0, num4, minFrame, maxFrame) — the clamped lerp.
    let lerp = get_lerp_value(0.0, num4, t);
    (min_frame as f32 + (max_frame - min_frame) as f32 * lerp) as i32
}

/// `Main.OffsetsPlayerOnhand` (`Main.cs:510-532`): the 20-row on-hand
/// offset table the `HandPosition`/`GetArmPosition`/aiStyle-100 arms read.
const OFFSETS_PLAYER_ONHAND: [[f32; 2]; 20] = [
    [6.0, 19.0], [5.0, 10.0], [12.0, 10.0], [13.0, 17.0], [12.0, 19.0],
    [5.0, 10.0], [7.0, 17.0], [6.0, 16.0], [6.0, 16.0], [6.0, 16.0],
    [6.0, 17.0], [7.0, 17.0], [7.0, 17.0], [7.0, 17.0], [8.0, 17.0],
    [9.0, 16.0], [9.0, 12.0], [8.0, 17.0], [7.0, 17.0], [7.0, 17.0],
];

/// `Player.HandPosition` (`Player.cs:4176-4203`) for the doll: the on-hand
/// offset for the body row, mirrored for direction, centred on
/// `MountedCenter` with the LIVE `width` (`:4197` keeps the literal 42
/// height), the mount-54 item nudge (`:4200`), then rotated about the mount
/// pivot (`RotatedRelativePoint`, `:4212-4239`). The `HandPosition` delegate
/// (`:4180-4186`) returns null for the NoPosition mounts (52/54/55/56/61),
/// which the wiring handles by leaving `hand_position: None`.
pub(crate) fn doll_hand_position(env: &DollProjEnv) -> [f32; 2] {
    let row = (env.body_frame_row as usize).min(19);
    let mut vector = mul(OFFSETS_PLAYER_ONHAND[row], 2.0);
    if env.direction != 1 {
        vector[0] = 40.0 - vector[0];
    }
    if env.grav_dir != 1.0 {
        vector[1] = 56.0 - vector[1];
    }
    // :4197 — subtract (bodyFrame.Width - width, bodyFrame.Height - 42)/2.
    vector = sub(vector, [(40.0 - env.width) / 2.0, (56.0 - 42.0) / 2.0]);
    // :4198-4200 — -new Vector2(20,42)/2 + vector, on MountedCenter, then
    // ApplyItemPositionOffsetFromMount.
    let pos = add(env.mounted_center, add([-10.0, -21.0], vector));
    let pos = item_position_offset_from_mount(env, pos);
    rotated_relative_point(env, pos)
}

/// `Player.GetArmPosition` (`Player.cs:51298-51318`) — the aiStyle-165 flail
/// anchor: `BaseHeight` in the height term, the wolf (52) `PlayerOffsetHitbox`
/// + `(12*direction, -12)` branch and the mount item nudge.
pub(crate) fn doll_arm_position(env: &DollProjEnv) -> [f32; 2] {
    let row = (env.body_frame_row as usize).min(19);
    let mut vector = mul(OFFSETS_PLAYER_ONHAND[row], 2.0);
    if env.direction != 1 {
        vector[0] = 40.0 - vector[0];
    }
    if env.grav_dir != 1.0 {
        vector[1] = 56.0 - vector[1];
    }
    // :51309 — subtract (bodyFrame.Width - width, bodyFrame.Height - BaseHeight)/2.
    vector = sub(
        vector,
        [(40.0 - env.width) / 2.0, (56.0 - env.base_height) / 2.0],
    );
    // :51310 — MountedCenter - (width, BaseHeight)/2 + vector.
    let mut pos = add(
        env.mounted_center,
        add([-env.width / 2.0, -env.base_height / 2.0], vector),
    );
    // :51311-51315 — the wolf (52) mount offset.
    if env.mount_type == 52 {
        pos[1] -= env.mount_player_offset_hitbox as f32;
        pos = add(pos, [12.0 * env.direction as f32, -12.0]);
    }
    let pos = item_position_offset_from_mount(env, pos);
    rotated_relative_point(env, pos)
}

/// `Player.ApplyItemPositionOffsetFromMount` (`Player.cs:52109-52266`): the
/// velociraptor (54) held-item nudge (`Directions` = `(direction, gravDir)`).
fn item_position_offset_from_mount(env: &DollProjEnv, pos: [f32; 2]) -> [f32; 2] {
    if env.mount_type == -1 {
        return pos;
    }
    let anim = env.item_animation > 0;
    let hold = !anim && env.hold_style > 0;
    if !anim && !hold {
        return pos;
    }
    let row = env.body_frame_row;
    let (dir, gdir) = (env.direction as f32, env.grav_dir);
    let mut zero = [0.0f32, 0.0];
    // `new Vector2(x, y) * Directions` — X by direction, Y by gravDir.
    let off = |zero: &mut [f32; 2], x: f32, y: f32| {
        zero[0] += x * dir;
        zero[1] += y * gdir;
    };
    if env.mount_type != 54 {
        return pos;
    }
    let use_style = env.use_style as i32;
    let fishing = crate::registry::get(env.item_type.max(0) as u16)
        .is_some_and(|d| d.fishing_pole != 0);
    if use_style == 2 {
        // :52140-52150.
        if anim { off(&mut zero, 7.0, -4.0) } else { off(&mut zero, 3.0, 2.0) }
    } else if fishing {
        // :52151-52154.
        off(&mut zero, -2.0, 0.0);
    } else if use_style == 9 {
        // :52155-52165.
        if anim { off(&mut zero, 14.0, -10.0) } else { off(&mut zero, 3.0, 2.0) }
    } else if use_style == 11 {
        // :52166-52176.
        if anim { off(&mut zero, 4.0, 0.0) } else { off(&mut zero, 1.0, 0.0) }
    } else if use_style == 8 {
        // :52177-52180.
        off(&mut zero, 6.0, 0.0);
    } else if use_style == 14 {
        // :52181-52191.
        if anim { off(&mut zero, -6.0, 6.0) } else { off(&mut zero, -10.0, 10.0) }
    } else if crate::render::player_layers::is_kite_item(env.item_type) {
        // :52192-52195.
        off(&mut zero, 4.0, -4.0);
    } else if env.hold_style == 5 {
        // :52196-52199.
        off(&mut zero, 6.0, 0.0);
    } else if env.hold_style == 1 && !anim {
        // :52200-52203.
        off(&mut zero, 1.0, 4.0);
    } else if env.hold_style == 2 {
        // :52204-52214 — the item 186 swing rotates (-4, 0) about Center.
        if anim && env.item_type == 186 {
            let angle = (pos[1] - env.center[1]).atan2(pos[0] - env.center[0]);
            let v = rotated([-4.0, 0.0], angle);
            zero[0] += v[0];
            zero[1] += v[1];
        } else {
            off(&mut zero, 6.0, 0.0);
        }
    } else if crate::render::player_layers::is_yoyo_item(env.item_type) {
        // :52215-52229.
        match row {
            2 => off(&mut zero, 10.0, -10.0),
            3 => off(&mut zero, 8.0, 0.0),
            4 => off(&mut zero, 2.0, 2.0),
            _ => {}
        }
    } else if env.item_type == 3542 {
        // :52230-52244.
        match row {
            2 => off(&mut zero, -10.0, 0.0),
            3 | 4 => off(&mut zero, 10.0, 0.0),
            _ => {}
        }
    } else if use_style == 5 {
        // :52245-52248.
        off(&mut zero, 4.0, 0.0);
    } else {
        // :52249-52263 — the body-row arm.
        match row {
            1 => off(&mut zero, 1.0, -1.0),
            2 => off(&mut zero, 4.0, 2.0),
            3 => off(&mut zero, 2.0, 0.0),
            _ => {}
        }
    }
    add(pos, zero)
}

/// `Player.RotatedRelativePoint` (`Player.cs:4212-4239`) with the doll's
/// `fullRotation = 0`, `gfxOffY = 0`, `sleeping = false`: the mount pivot
/// is `Bottom + (0, -(PlayerOffset/2 + 4))`, the point rotates about it by
/// `fullRotation` (0 → identity), and the sitting offset is added when
/// seated. The doll's `sittingIndex` is 0 (single-player), so the sitting
/// `posOffset` is `(0, 0)` and `seatAdjustment` is `-4 + (int)offsetForSeat.Y`.
fn rotated_relative_point(env: &DollProjEnv, pos: [f32; 2]) -> [f32; 2] {
    let num2 = env.mount_player_offset / 2 + 4;
    let pivot = add(env.bottom, [0.0, -num2 as f32]);
    // fullRotation 0 → the rotated term is the point itself; the pivot
    // offset (0,-num2) + RotatedBy((0,num2), 0) = (0,0).
    let mut out = add(pivot, sub(pos, pivot));
    if env.sitting {
        // sittingIndex 0 → posOffset (0,0); seatAdjustment -4 + seat drop.
        out = add(out, [0.0, env.seat_y_offset as f32]);
    }
    out
}

/// `Projectile.AI_DisplayDoll_ItemDisplay` (`Projectile.cs:22682-22709`):
/// the shared "hold the weapon out along the aim" placement. Returns the
/// projectile centre + rotation; the caller applies the per-type nudges.
/// `weapon_shoot_speed`/`weapon_scale` are `item.shootSpeed`/`item.scale`.
fn item_display(
    env: &DollProjEnv,
    pose: &UsePose,
    weapon_shoot_speed: f32,
    weapon_scale: f32,
    rotation_addon: f32,
) -> ([f32; 2], f32, [f32; 2]) {
    // `:22684-22695` — the aim vector, rotated then mirrored for direction -1.
    let mut spin = mul([1.0, 0.0], weapon_shoot_speed * weapon_scale);
    let aim = pose.item_aim_radians.unwrap_or(0.0);
    spin = rotated(spin, aim);
    if env.direction == -1 {
        spin[0] *= -1.0;
    }
    // `:22696-22702` — position += spin (Center = MountedCenter + spin), then
    // `Center = handPosition` only when `doll.HandPosition` has a value; a
    // NoPosition mount (52/54/55/56/61) leaves MountedCenter + spin.
    let center = env.hand_position.unwrap_or(add(env.mounted_center, spin));
    // `:22703-22707` — rotation = velocity.ToRotation() + addon*direction,
    // plus PI/2 when facing left.
    let mut rotation = spin[1].atan2(spin[0]) + rotation_addon * env.direction as f32;
    if env.direction == -1 {
        rotation += std::f32::consts::PI / 2.0;
    }
    (center, rotation, spin)
}

/// `Projectile.AI_DisplayDoll` (`Projectile.cs:22717-23345`) — the doll's
/// held-projectile preview. Returns `None` when `botherDrawing` is false
/// (the pose is not a Use pose, the aiStyle has no preview arm, or the
/// per-type gate refuses). The caller draws the returned sprite only when
/// `drawLayer <= 3` (`TEDisplayDoll.cs:485-488`); the 7/8 layers ride the
/// player-renderer override (`OverrideHeldProjectile`, `:487`).
///
/// The dummy's `ai[0..4]` writes are carried on [`DollProjDraw::ai`]: 301
/// `ai[0] = -1000` (`:22869-22872`), 26 `ai[0] = 1000` (`:23099`), 445
/// `ai[2] = -1000` (`:23114-23117`), 714
/// `ai[0] = CalculateFrameFromMiscCounter(90, 0, 90)` (`:23141-23144`), 165
/// `ai[0] = 12` / `ai[1] = 0.4` (`:23313-23314`). Deferred: the
/// `doll.ownedProjectileCounts[902] = 1` write (`:22942-22945`), which
/// mutates the doll `Player` and has no preview reader.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_display_doll(
    kind: u16,
    defaults: &DollProjDefaults,
    env: &DollProjEnv,
    pose: &UsePose,
    weapon_shoot_speed: f32,
    weapon_scale: f32,
) -> Option<DollProjDraw> {
    let pi = std::f32::consts::PI;
    // `:22723-22726` — only the Use poses (4-8) preview.
    let is_use = matches!(
        pose.pose,
        DollPose::Use1 | DollPose::Use2 | DollPose::Use3 | DollPose::Use4 | DollPose::Use5
    );
    let mut bother = true;
    let mut center = env.mounted_center;
    let mut rotation = 0.0f32;
    let mut scale = defaults.scale;
    let mut alpha = defaults.alpha;
    let mut sprite_dir = env.direction;
    let mut draw_layer = defaults.draw_layer;
    let mut frame = 0i32;
    let mut velocity = [0.0f32, 0.0];
    let mut ai = [0.0f32; 4];

    match defaults.ai_style {
        // `:22733-22753` — aiStyle 1: only the Javelin 507 previews.
        1 => {
            if kind != 507 {
                return None;
            }
            draw_layer = 7;
            let (c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, 0.0);
            center = add(c, mul(safe_normalize(v), 12.0));
            center = add(center, [-2.0, -2.0]);
            rotation = r;
            // `:22743-22747` — the facing-right nudge (`spriteDirection` is
            // `AI_DisplayDoll_ItemDisplay`'s `spriteDirection = direction`,
            // `:22684`).
            if sprite_dir == 1 {
                center = add(center, [4.0, 0.0]);
                rotation += pi / 2.0;
            }
            velocity = v;
            alpha = 0;
        }
        // `:22754-22866` — aiStyle 2: the thrown/boomerang family.
        2 => {
            draw_layer = 7;
            let (c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, 0.0);
            center = c;
            rotation = r;
            velocity = v;
            if env.direction == 1 {
                rotation += pi / 2.0;
            }
            match kind {
                497 => center = add(center, [8.0, -4.0]),
                69 | 70 | 621 => {
                    center = add(center, mul([rotation.cos(), rotation.sin()], 6.0));
                    rotation += pi;
                    match pose.pose {
                        DollPose::Use1 | DollPose::Use2 => {
                            center = add(center, [6.0 * env.direction as f32, -6.0]);
                        }
                        DollPose::Use3 => center = add(center, [6.0 * env.direction as f32, 0.0]),
                        _ => {}
                    }
                }
                1085 => rotation -= pi / 4.0 * env.direction as f32,
                3 | 166 | 318 | 330 | 510 | 868 | 869 | 996 => {
                    if env.direction == 1 {
                        center = sub(center, mul([rotation.cos(), rotation.sin()], 6.0));
                    } else {
                        center = add(center, mul([rotation.cos(), rotation.sin()], 6.0));
                    }
                    match pose.pose {
                        DollPose::Use1 => center = add(center, [6.0 * env.direction as f32, -6.0]),
                        DollPose::Use2 => {
                            if kind != 318 {
                                center = add(center, [6.0 * env.direction as f32, -6.0]);
                            }
                        }
                        DollPose::Use3 => {}
                        _ => {}
                    }
                }
                48 | 54 | 93 | 304 => {
                    center = add(center, [0.0, -2.0]);
                    center = add(center, mul(safe_normalize(velocity), 11.0));
                }
                599 => {
                    center = add(center, [4.0, -2.0]);
                    center = add(center, mul(safe_normalize(velocity), 4.0));
                }
                370 | 371 | 936 => {
                    if env.direction == 1 {
                        center = add(center, [-6.0, 0.0]);
                    }
                    center = add(center, mul(safe_normalize(velocity), 12.0));
                    rotation += pi;
                    let nudge = match pose.pose {
                        DollPose::Use1 | DollPose::Use2 => [2.0 * env.direction as f32, -2.0],
                        DollPose::Use3 => [4.0 * env.direction as f32, -4.0],
                        DollPose::Use4 => [8.0 * env.direction as f32, -6.0],
                        DollPose::Use5 => [8.0 * env.direction as f32, -2.0],
                        _ => [0.0, 0.0],
                    };
                    center = add(center, nudge);
                    if kind == 936 {
                        center = sub(center, mul(safe_normalize(velocity), 8.0));
                    }
                }
                _ => {}
            }
            alpha = 0;
        }
        // `:22867-22947` — aiStyle 3: the disc/phaseblade family.
        3 => {
            if kind == 301 {
                ai[0] = -1000.0;
            }
            if kind == 866 || IS_A_PHASEBLADE.contains(&kind) {
                return None;
            }
            let rotation_addon = if kind == 182 { -pi / 2.0 } else { 0.0 };
            draw_layer = 7;
            let (c, r, _v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, rotation_addon);
            center = c;
            rotation = r;
            match kind {
                182 => {
                    if env.direction == 1 {
                        rotation += pi / 2.0;
                        center = add(center, [-4.0, 0.0]);
                    }
                    let dx = match pose.pose {
                        DollPose::Use1 | DollPose::Use3 | DollPose::Use4 => 4.0,
                        DollPose::Use2 | DollPose::Use5 => 2.0,
                        _ => 0.0,
                    };
                    center = add(center, [dx * env.direction as f32, 0.0]);
                }
                6 | 19 | 52 | 113 | 272 | 867 => {
                    if env.direction == 1 {
                        rotation += pi / 2.0;
                    }
                }
                33 | 333 => {
                    if env.direction == 1 {
                        center = add(center, [-2.0, 0.0]);
                    }
                }
                320 => {
                    if env.direction == 1 {
                        rotation += pi / 2.0;
                    }
                    rotation -= pi / 2.0 * env.direction as f32;
                }
                _ => {}
            }
        }
        // `:22948-22961` — aiStyle 9: only the Flairon 491.
        9 => {
            if kind != 491 {
                return None;
            }
            draw_layer = 7;
            let (c, r, _v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, 0.0);
            center = c;
            rotation = r + pi / 4.0;
        }
        // `:22962-22988` — aiStyle 13: the spear-thrust knives.
        13 => {
            sprite_dir = env.direction;
            let (c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, 0.0);
            center = c;
            rotation = r;
            velocity = v;
            draw_layer = 7;
            if kind == 481 {
                center = add(center, mul(safe_normalize(v), 56.0));
                match pose.pose {
                    DollPose::Use1 => center = add(center, [0.0, 2.0]),
                    DollPose::Use5 => center = add(center, [0.0, -8.0]),
                    _ => {}
                }
            } else {
                center = add(center, mul(safe_normalize(v), 50.0));
            }
            alpha = 0;
        }
        // `:22989-22996` — aiStyle 15: the held-up item at the doll's side.
        // The C# writes base.position = (Center.X + 9*dir, Bottom.Y - 12);
        // the returned centre adds half the box.
        15 => {
            sprite_dir = env.direction;
            center = [
                env.center[0] + 9.0 * env.direction as f32 + defaults.w / 2.0,
                env.bottom[1] - 12.0 + defaults.h / 2.0,
            ];
        }
        // `:22997-23020` — aiStyle 16: the grenade/launcher family.
        16 => {
            if (134..=144).contains(&kind)
                || (338..=341).contains(&kind)
                || (803..=810).contains(&kind)
                || (784..=801).contains(&kind)
            {
                return None;
            }
            sprite_dir = env.direction;
            draw_layer = 7;
            let (c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, -pi / 2.0);
            center = c;
            rotation = r;
            if env.direction == 1 {
                rotation += pi / 2.0;
            }
            center = add(center, [0.0, -2.0]);
            center = add(center, mul(safe_normalize(v), 4.0));
            if kind == 517 {
                center = add(center, mul(safe_normalize(v), 2.0));
            }
        }
        // `:23021-23067` — aiStyle 19: the spears.
        19 => {
            sprite_dir = -env.direction;
            let mut unit = [1.0f32, 0.0];
            let aim = pose.item_aim_radians.unwrap_or(0.0);
            unit = rotated(unit, aim);
            if env.direction == -1 {
                unit[0] *= -1.0;
            }
            velocity = unit;
            let mut item_animation = 25i32;
            match kind {
                367 | 368 => item_animation = 20,
                // `:23044-23054` — the 130/877-879 `base.position +=` nudges
                // are WIPED by `AI_019_Spears_GetSpearOffsetRelativeToPlayer`'s
                // `Center = center` write (`:46908-46910`) before the final
                // scalar nudge; only the itemAnimation/alpha writes survive.
                130 => item_animation = 50,
                877 | 878 | 879 => {
                    item_animation = 50;
                    alpha = 0;
                }
                _ => {}
            }
            // `:23056` — the helper (`AI_019_Spears_GetSpearOffsetRelativeToPlayer`,
            // `:46898-46912`) re-centres on
            // RotatedRelativePoint(MountedCenter) (`:46908-46910`), then
            // the scalar offset rides (`:46911-46980`), itemAnimationMax 100.
            let mut position = rotated_relative_point(env, env.mounted_center);
            let off = spear_offset(kind, item_animation, 100);
            position = add(position, mul(unit, off));
            center = position;
            rotation = unit[1].atan2(unit[0]) + pi / 2.0 + pi / 4.0;
            if sprite_dir == -1 {
                rotation -= pi / 2.0;
            }
        }
        // `:23068-23090` — aiStyle 20: the drill. The C# writes
        // base.position += spin over the `:22714` reset position
        // (MountedCenter - halfbox), so the centre keeps the halfbox.
        20 => {
            sprite_dir = env.direction;
            let mut spin = mul([1.0, 0.0], weapon_shoot_speed * defaults.scale);
            let aim = pose.item_aim_radians.unwrap_or(0.0);
            spin = rotated(spin, aim);
            if env.direction == -1 {
                spin[0] *= -1.0;
            }
            velocity = spin;
            center = add(env.mounted_center, spin);
            rotation = spin[1].atan2(spin[0]) + pi / 2.0;
        }
        // `:23091-23110` — aiStyle 26: only the Zenith components 1094/1113.
        26 => {
            if kind != 1094 && kind != 1113 {
                return None;
            }
            alpha = 0;
            draw_layer = 7;
            ai[0] = 1000.0;
            let (_c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, -pi / 2.0);
            rotation = r;
            center = sub(env.center, mul(safe_normalize(v), 12.0));
            if env.direction == 1 {
                rotation += pi / 2.0;
            }
        }
        // `:23111-23196` — aiStyle 75/161: the minion/summon previews. The
        // C# writes base.position += spin over the `:22714` reset position
        // (MountedCenter - halfbox); the Centre nudges below add to it.
        // `:23114-23117` — `if (type == 445) ai[2] = -1000f` is written to
        // the carried `ai` below.
        75 | 161 => {
            if kind == 445 {
                ai[2] = -1000.0;
            }
            sprite_dir = env.direction;
            let mut spin = mul([1.0, 0.0], weapon_shoot_speed * defaults.scale);
            let aim = pose.item_aim_radians.unwrap_or(0.0);
            spin = rotated(spin, aim);
            if env.direction == -1 {
                spin[0] *= -1.0;
            }
            velocity = spin;
            let halfbox = [defaults.w / 2.0, defaults.h / 2.0];
            let mut position = add(sub(env.mounted_center, halfbox), spin);
            // `:23114-23145` — the misc-counter frame machines. The maxFrame
            // is Main.projFrames[type] (`Main.cs:8782/8784/8789/8821`, and the
            // port's `proj_frames` table carries the same rows); the C#
            // values are 439→6, 633→5, 615→7, 714→7.
            match kind {
                439 => frame = calculate_frame_from_misc_counter(env.misc_counter, 4, 0, 6),
                // `Main.projFrames[633] = 5` (`Main.cs:8784`); the port's
                // `proj_frames` table carries the same row
                // (`projectile/data.rs` LAST_PRISM => 5).
                633 => {
                    frame = calculate_frame_from_misc_counter(
                        env.misc_counter,
                        4,
                        0,
                        proj_frames(kind) as i32,
                    );
                }
                615 => frame = calculate_frame_from_misc_counter(env.misc_counter, 3, 0, 7),
                714 => {
                    frame = calculate_frame_from_misc_counter(env.misc_counter, 5, 0, 7);
                    // `:23143` — the spider's hue phase ai[0].
                    ai[0] = calculate_frame_from_misc_counter(env.misc_counter, 90, 0, 90) as f32;
                }
                _ => {}
            }
            let mut num4 = pi / 2.0;
            if defaults.ai_style == 161 {
                position = add(position, mul(spin, 1.5));
            }
            match kind {
                595 | 615 | 630 | 705 | 714 | 735 => {
                    num4 = 0.0;
                    if sprite_dir == -1 {
                        num4 = pi;
                    }
                }
                927 => num4 = 0.0,
                938..=945 | 1127 => position = add(position, mul(spin, 10.0)),
                802 => position = add(position, mul(spin, 8.0)),
                842 => position = add(position, mul(spin, 4.0)),
                _ => {}
            }
            rotation = spin[1].atan2(spin[0]) + num4;
            center = add(position, halfbox);
            if kind == 595 || kind == 735 {
                let (c, r, v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, -pi / 2.0);
                // A07-0232 / `Projectile.cs:23131,23187-23190`: `ItemDisplay`
                // does `position += spinningpoint` on the running position
                // (already `Center` here = MountedCenter + spin (+1.5·spin for
                // 161)); only a present `HandPosition` overrides `Center`.
                center = if env.hand_position.is_some() { c } else { add(center, v) };
                rotation = r;
            }
        }
        // `:23197-23204` — aiStyle 99: the held item at the doll's side
        // (base.position write → centre + half the box).
        99 => {
            sprite_dir = env.direction;
            center = [
                env.center[0] + 9.0 * env.direction as f32 + defaults.w / 2.0,
                env.bottom[1] - 8.0 + defaults.h / 2.0,
            ];
        }
        // `:23205-23232` — aiStyle 100: the magic dagger on-hand. The C#
        // sets base.Center directly (the floored RotatedRelativePoint).
        100 => {
            let zero = [env.direction as f32 * 6.0, env.grav_dir * -14.0];
            rotation = if env.grav_dir == 1.0 { 0.0 } else { pi };
            sprite_dir = env.direction;
            // `:23212-23221` — the on-hand offset, mirrored for direction.
            let row = (env.body_frame_row as usize).min(19);
            let mut vector = mul(OFFSETS_PLAYER_ONHAND[row], 2.0);
            if env.direction != 1 {
                vector[0] = 40.0 - vector[0];
            }
            if env.grav_dir != 1.0 {
                vector[1] = 56.0 - vector[1];
            }
            // `:23221` — subtract (bodyFrame.Width - doll.width, bodyFrame.Height - 42)/2.
            vector = sub(vector, [(40.0 - env.width) / 2.0, (56.0 - 42.0) / 2.0]);
            // `:23222` — RotatedRelativePoint(MountedCenter - (20,42)/2 +
            // vector + zero) - velocity, floored. RotatedRelativePoint
            // rotates by fullRotation (`Player.cs:4214`), which is 0 for the doll
            // (it never spins) — NOT this arm's `rotation` field — so the
            // rotation is the identity and the pivot terms cancel; the
            // gfxOffY/sitting terms are 0 for the stock (non-seated) doll.
            let rel = add(add(sub(env.mounted_center, [10.0, 21.0]), vector), zero);
            center = [
                (rel[0] - velocity[0]).floor(),
                (rel[1] - velocity[1]).floor(),
            ];
            if kind == 535 {
                frame = calculate_frame_from_misc_counter(env.misc_counter, 6, 0, 8);
            }
        }
        // `:23233-23245` — aiStyle 113: the ice boomerang's held preview.
        113 => {
            draw_layer = 7;
            let (c, r, _v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, 0.0);
            center = c;
            rotation = r;
            // `:23236-23239` — the facing-right rotation add.
            if sprite_dir == 1 {
                rotation += pi / 2.0;
            }
            alpha = 0;
        }
        // `:23246-23310` — aiStyle 140/142: the Meowmere/Star Wrath cats.
        // The C# writes base.position (the `:22714` reset left it at
        // MountedCenter - halfbox), so every position write carries the
        // halfbox offset into the returned centre.
        140 | 142 => {
            if kind == 697 {
                scale = 1.0;
            }
            sprite_dir = env.direction;
            // `:23254-23258`: `UnitX * 12` for the default (142) and
            // `UnitX * 4` when `num == 140` — 140 is the short arm.
            let base_len = if defaults.ai_style == 140 { 4.0 } else { 12.0 };
            let mut spin = mul([1.0, 0.0], base_len);
            let aim = pose.item_aim_radians.unwrap_or(0.0);
            spin = rotated(spin, aim);
            if env.direction == -1 {
                spin[0] *= -1.0;
            }
            velocity = spin;
            let halfbox = [defaults.w / 2.0, defaults.h / 2.0];
            let mut position = add(sub(env.mounted_center, halfbox), spin);
            let num8;
            if kind != 699 {
                num8 = if sprite_dir == -1 { pi } else { 0.0 };
            } else {
                num8 = pi / 4.0 * env.direction as f32
                    + if sprite_dir == -1 { pi } else { 0.0 };
                let off = rotated([1.0, -1.0], aim);
                position = add(position, [
                    off[0] * 75.0 * env.direction as f32,
                    off[1] * 75.0,
                ]);
                if pose.pose == DollPose::Use2 {
                    position[0] -= env.direction as f32 * 4.0;
                }
                if pose.pose == DollPose::Use5 {
                    position[1] -= 8.0;
                }
            }
            alpha = 0;
            rotation = spin[1].atan2(spin[0]) + num8;
            if kind == 699 {
                position = add(position, rotated([110.0 * env.direction as f32, -6.0], rotation));
                position = add(position, mul(safe_normalize(spin), -40.0));
            }
            center = add(position, halfbox);
        }
        // `:23311-23334` — aiStyle 165: the flail.
        165 => {
            ai[0] = 12.0;
            ai[1] = 0.4;
            let mut spin = [1.0f32, 0.0];
            let aim = pose.item_aim_radians.unwrap_or(0.0);
            spin = rotated(spin, aim);
            if env.direction == -1 {
                spin[0] *= -1.0;
            }
            velocity = spin;
            center = add(env.arm_position, mul(spin, ai[0] - 1.0));
            sprite_dir = if spin[0] < 0.0 { -1 } else { 1 };
        }
        // `:23335-23343` — aiStyle 182: the yoyo's held preview.
        182 => {
            draw_layer = 7;
            let (c, r, _v) = item_display(env, pose, weapon_shoot_speed, weapon_scale, pi / 4.0);
            center = c;
            rotation = r;
            alpha = 0;
        }
        // `:22730-22732` — no preview arm.
        _ => return None,
    }

    if !is_use {
        bother = false;
    }
    if !bother {
        return None;
    }
    Some(DollProjDraw { center, rotation, scale, alpha, sprite_direction: sprite_dir, draw_layer, frame, ai, velocity })
}

// ---------------------------------------------------------------------------
// The live draw seam (J9-2): Plan1 anchors → DrawSpecialTilesLegacy icons →
// the PostDrawTiles doll/hat-rack player draws.
// ---------------------------------------------------------------------------

/// One world-space quad the pass pushes: the icon/platter maths already
/// resolve the anchor, so the renderer gets a plain (rotated) sprite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TeQuad {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub rotation: f32,
}

/// The per-frame inputs of [`draw`] — the `Main` statics the C# arms read.
pub(crate) struct TeDrawCtx<'a> {
    pub world: &'a World,
    pub lookups: &'a Lookups,
    pub player_assets: &'a PlayerAssets,
    pub light: &'a LightMap,
    pub style: &'a LightStyle,
    /// `Main.GlobalTimeWrappedHourly` (the `LightStyle::shade` time term).
    pub anim_time: f32,
    /// The persistent integer tick counter (`App::game_update_count`,
    /// stepped once per 60 Hz world tick — the port's `Main.Update` tick,
    /// `Main.cs:17004-17014`/`:17426`): the `Main.itemAnimations[*]`
    /// `FrameCounter` the item-frame/weapons-rack icon frames read
    /// (`ItemSlot.cs:2862-2871`).
    pub item_anim_ticks: u32,
    pub camera: Vec2,
    pub zoom: f32,
    pub screen: Vec2,
    /// `Main.essScale` (`App::ess_scale`).
    pub ess_scale: f32,
    /// `Main.DiscoR/G/B` (`App::disco`).
    pub disco: [u8; 3],
    /// `Main.LocalPlayer.miscCounter` - the held-item 5669 colour reads the
    /// LOCAL player's counter even when drawing a display-doll copy.
    pub local_misc_counter: u32,
    /// `Main.mouseTextColor` (`PlayerDrawSet.cs:770-772`): the legs-222 glow
    /// pulse.
    pub mouse_text_color: u8,
    /// `Main.player[Main.myPlayer]`'s live shirt/pants/hair/skin colours: the
    /// `item.color` rows 269/270/271, 5104-5106, 5136, 5305 (`Item.cs:4008-
    /// 4020`, `:34619`, `:34843`, `:35638`).
    pub player_colors: crate::ui::PlayerColors,
}

/// The tile range the Part1 collection walks. `GetScreenDrawArea` hands the
/// C# a range that overshoots the view by a few rows; the furniture anchors
/// sit at the TOP-LEFT cell of a 1x1..3x4 footprint, so a 4-tile margin on
/// every side covers every anchor whose body is visible.
fn view_range(camera: Vec2, zoom: f32, screen: Vec2) -> (i32, i32, i32, i32) {
    let view = camera - screen * 0.5 / zoom;
    let size = screen / zoom;
    (
        (view.x / 16.0).floor() as i32 - 4,
        ((view.x + size.x) / 16.0).ceil() as i32 + 4,
        (view.y / 16.0).floor() as i32 - 4,
        ((view.y + size.y) / 16.0).ceil() as i32 + 4,
    )
}

/// `Lighting.GetColor(tileX, tileY)` as the XNA byte colour the icon ports
/// take: the tile pass's `LightStyle::shade` (brightness / mode) truncated to
/// `Color`.
fn tile_light_bytes(
    style: &LightStyle,
    light: &LightMap,
    time: f32,
    tx: i32,
    ty: i32,
) -> [u8; 4] {
    let c = style.shade(light.get(tx, ty), tx, ty, time);
    [
        (c[0] * 255.0).min(255.0) as u8,
        (c[1] * 255.0).min(255.0) as u8,
        (c[2] * 255.0).min(255.0) as u8,
        255,
    ]
}

/// `SpriteEffects.FlipHorizontally` on a UV quad.
fn flip_uv(uv: [f32; 4], flip: bool) -> [f32; 4] {
    if flip {
        [uv[2], uv[1], uv[0], uv[3]]
    } else {
        uv
    }
}

/// A source rectangle `[sx, sy, w, h]` inside a full-sheet UV quad.
fn crop_uv(full: [f32; 4], full_size: [f32; 2], src: [i32; 4]) -> [f32; 4] {
    let du = (full[2] - full[0]) / full_size[0];
    let dv = (full[3] - full[1]) / full_size[1];
    [
        full[0] + du * src[0] as f32,
        full[1] + dv * src[1] as f32,
        full[0] + du * (src[0] + src[2]) as f32,
        full[1] + dv * (src[1] + src[3]) as f32,
    ]
}

/// `SpriteBatch.Draw(texture, center, source, color, 0, origin, scale)` with
/// the origin in source pixels and the port's zoom applied: the screen-space
/// top-left is `to_screen(center) - origin * scale * zoom`.
#[allow(clippy::too_many_arguments)]
fn push_centered(
    out: &mut Vec<TeQuad>,
    to_screen: &dyn Fn(Vec2) -> [f32; 2],
    center: [f32; 2],
    origin: [f32; 2],
    scale: f32,
    zoom: f32,
    uv: [f32; 4],
    size: [f32; 2],
    color: [u8; 4],
    flip: bool,
) {
    let anchor = to_screen(Vec2::new(center[0], center[1]));
    out.push(TeQuad {
        pos: [
            anchor[0] - origin[0] * scale * zoom,
            anchor[1] - origin[1] * scale * zoom,
        ],
        size: [size[0] * scale * zoom, size[1] * scale * zoom],
        uv: flip_uv(uv, flip),
        color: tint(color),
        rotation: 0.0,
    });
}

/// The per-frame TE-furniture sprite set, collected from ONE Part1 scan.
/// The icons go to the per-frame `fx` range; the doll/hat player layers go
/// there too (see [`draw`]) so the retained `world` range never accumulates
/// them across G6 cache hits.
pub(crate) struct TeFrame {
    pub icons: Vec<TeQuad>,
    /// The display dolls' held-projectile previews (`TEDisplayDoll.cs:462-493`)
    /// as `(layer index, quad)`: each quad is pushed after `dolls[..index]` and
    /// immediately BEFORE the owning doll's own layers (`DrawProjDirect` at
    /// :491 runs right before that doll's `DrawPlayer` at :498; the hat-rack
    /// layers come first, `TileDrawing.cs:443-444`).
    pub proj: Vec<(usize, TeQuad)>,
    pub dolls: Vec<LayerSprite>,
}

/// One `collect_te_points` scan shared by both draw halves (the C# caches the
/// anchors once per tile pass, `TileDrawing.cs:4184-4270`).
pub(crate) fn plan_frame(cx: &TeDrawCtx<'_>) -> TeFrame {
    plan_frame_with(None, cx)
}

/// [`plan_frame`] with the live renderer whose sheet table resolves the
/// display-doll variant-10 body sheets (`TEDisplayDoll.cs:118-121`).
fn plan_frame_with(r: Option<&SpriteRenderer>, cx: &TeDrawCtx<'_>) -> TeFrame {
    let (x0, x1, y0, y1) = view_range(cx.camera, cx.zoom, cx.screen);
    let points = collect_te_points(cx.world, x0, x1, y0, y1);
    let (dolls, proj) = doll_layers_at(r, cx, &points);
    TeFrame {
        icons: plan_icons_at(cx, &points),
        proj,
        dolls,
    }
}

/// The `DrawSpecialTilesLegacy` arms for the three item-holding furniture TEs:
/// the item frame 395, the food platter 520 and the weapons rack TE 471
/// (`TileDrawing.cs:8106-8157`), over the collected [`collect_te_points`].
pub(crate) fn plan_icons(cx: &TeDrawCtx<'_>) -> Vec<TeQuad> {
    let (x0, x1, y0, y1) = view_range(cx.camera, cx.zoom, cx.screen);
    plan_icons_at(cx, &collect_te_points(cx.world, x0, x1, y0, y1))
}

fn plan_icons_at(cx: &TeDrawCtx<'_>, points: &[(TeKind, i32, i32)]) -> Vec<TeQuad> {
    let to_screen = |p: Vec2| {
        [
            (p.x - cx.camera.x) * cx.zoom + cx.screen.x * 0.5,
            (p.y - cx.camera.y) * cx.zoom + cx.screen.y * 0.5,
        ]
    };
    let mut out = Vec::with_capacity(points.len());
    for &(kind, ax, ay) in points {
        let Some(tile) = cx.world.tile(ax, ay) else {
            continue;
        };
        let Some(entity) = cx.world.tile_entities.get_at(ax as i16, ay as i16) else {
            continue;
        };
        let TeData::Item(Some(item)) = &entity.data else {
            continue;
        };
        if item.is_air() {
            continue;
        }
        let Some(whole) = cx.lookups.item_icon(item.kind) else {
            continue;
        };
        // `ItemSlot.DrawItemIcon` (`ItemSlot.cs:2862-2871`): a registered
        // `Main.itemAnimations[type]` replaces the whole sheet with ONE
        // vertical frame (`drawAnimation.GetFrame(value, -1)`) — and that
        // cropped frame then drives the `sizeLimit` clamp, the
        // `frame.Size()/2` origin and the drawn size (`:2870,2880,2886`).
        // `ui/slot.rs::item_icon_rect` is the port's `DrawItemIcon` source
        // rect (K1-11); the clock is the persistent integer tick
        // (`Main.Update` steps every registered animation's `FrameCounter`
        // once per tick, `Main.cs:17004-17014`/`:17426`), carried as
        // `cx.item_anim_ticks` — not the float `anim_time`.
        // The food platter is NOT animated this way — its arm frames
        // explicitly (`TileDrawing.cs:8123`).
        let (uv, sheet_w, sheet_h) = match kind {
            TeKind::ItemFrame | TeKind::WeaponsRack => {
                crate::ui::slot::item_icon_rect(cx.lookups, item.kind, cx.item_anim_ticks)
                    .unwrap_or(whole)
            }
            _ => whole,
        };
        // `item.scale` (`Item.SetDefaults`; the registry carries the 0.9/1.1
        // rows), prefix-multiplied on the instance (`Item.Prefix` does
        // `this.scale *= size`, `Item.cs:577`).
        let item_scale = crate::prefix::prefixed_stats(item.kind as u16, item.prefix as u16)
            .map_or_else(
                || crate::registry::get(item.kind).map_or(1.0, |d| d.scale),
                |s| s.scale,
            );
        let env = tile_light_bytes(cx.style, cx.light, cx.anim_time, ax, ay);
        // `Main.gFade` (`Main.cs:19851-19866`, the 1446/1506/1507/1543-1545
        // ghost arm) from the monotonic 60 Hz update tick (A07-0233), not the
        // 3600 s-wrapped `anim_time`.
        let g_fade = crate::item::main_g_fade_ticks(i64::from(cx.item_anim_ticks));
        // `Item.GetAlpha`'s default arm reads the instance `alpha`
        // (`Item.cs:41517-41521`): `float num = (float)(255 - alpha) / 255f;`
        // and `int num2 = newColor.A - alpha;`. The generated `ItemDef` carries
        // the column (`itemdata.rs`) and `ui/slot.rs:504` already reads it, so
        // the TE icons must not hardcode 0 (`a16-f01-2`).
        let item_alpha = crate::registry::get(item.kind).map_or(0, |d| d.alpha);
        // `UI/ItemSlot.cs:2889`: the second pass runs for any `item.color`
        // that is not `Color.Transparent` (0, 0, 0, 0) — the dynamic rows read
        // the local player's live colours from the draw ctx.
        let item_color = te_item_color(item.kind, cx.player_colors);
        let (sw, sh) = (sheet_w as i32, sheet_h as i32);
        match kind {
            // `TileDrawing.cs:8106-8115`: context 40, sizeLimit 20.
            TeKind::ItemFrame => {
                let Some(d) = item_frame_icon(
                    item, item_scale, item_alpha, item_color, g_fade, env, sw, sh, cx.ess_scale,
                    cx.disco, ax, ay, [0.0, 0.0],
                ) else {
                    continue;
                };
                push_centered(
                    &mut out,
                    &to_screen,
                    d.center,
                    [sheet_w / 2.0, sheet_h / 2.0],
                    d.scale,
                    cx.zoom,
                    uv,
                    [sheet_w, sheet_h],
                    d.color,
                    d.flip,
                );
                if let Some(second) = d.second {
                    push_centered(
                        &mut out,
                        &to_screen,
                        d.center,
                        [sheet_w / 2.0, sheet_h / 2.0],
                        d.scale,
                        cx.zoom,
                        uv,
                        [sheet_w, sheet_h],
                        second,
                        d.flip,
                    );
                }
                // `ItemSlot.cs:2898-2954`: the glowmask, TrapSigned wire and
                // DrawUnsafeIndicator tails run after the second pass.
                push_icon_tails(&mut out, &to_screen, cx, item, &d, [sheet_w, sheet_h], env);
            }
            // `TileDrawing.cs:8143-8157`: context 40, sizeLimit 40, flip when
            // the anchor's frameX >= 54.
            TeKind::WeaponsRack => {
                let Some(d) = weapons_rack_te_icon(
                    item, item_scale, item_alpha, item_color, g_fade, env, sw, sh, cx.ess_scale,
                    cx.disco, ax, ay, tile.frame_x, [0.0, 0.0],
                ) else {
                    continue;
                };
                push_centered(
                    &mut out,
                    &to_screen,
                    d.center,
                    [sheet_w / 2.0, sheet_h / 2.0],
                    d.scale,
                    cx.zoom,
                    uv,
                    [sheet_w, sheet_h],
                    d.color,
                    d.flip,
                );
                if let Some(second) = d.second {
                    push_centered(
                        &mut out,
                        &to_screen,
                        d.center,
                        [sheet_w / 2.0, sheet_h / 2.0],
                        d.scale,
                        cx.zoom,
                        uv,
                        [sheet_w, sheet_h],
                        second,
                        d.flip,
                    );
                }
                // `ItemSlot.cs:2898-2954`: the 395/471 `DrawItemIcon` tails.
                push_icon_tails(&mut out, &to_screen, cx, item, &d, [sheet_w, sheet_h], env);
            }
            // `TileDrawing.cs:8116-8141`: the `Frame(1, 3, 0, 2)` bottom
            // third for food, the integer `(w/2, h)` origin, scale = the
            // `GetItemLight` pulse only (no size clamp).
            TeKind::FoodPlatter => {
                let is_food = crate::sortdata::IS_FOOD.get(item.kind);
                let Some(d) = food_platter_draw(
                    item, item_alpha, item_color, g_fade, env, sw, sh, is_food, cx.ess_scale,
                    cx.disco, ax, ay, tile.frame_x, [0.0, 0.0],
                ) else {
                    continue;
                };
                let (src_uv, src_size) = match d.food_frame {
                    Some([src_y, fw, fh]) => (
                        crop_uv(uv, [sheet_w, sheet_h], [0, src_y, fw, fh]),
                        [fw as f32, fh as f32],
                    ),
                    None => (uv, [sheet_w, sheet_h]),
                };
                push_centered(
                    &mut out,
                    &to_screen,
                    d.pos,
                    d.origin,
                    d.scale,
                    cx.zoom,
                    src_uv,
                    src_size,
                    d.color,
                    d.flip,
                );
                if let Some(second) = d.second {
                    push_centered(
                        &mut out,
                        &to_screen,
                        d.pos,
                        d.origin,
                        d.scale,
                        cx.zoom,
                        src_uv,
                        src_size,
                        second,
                        d.flip,
                    );
                }
            }
            _ => {}
        }
    }
    out
}

/// `Images/Glow_{id}` (`TextureAssets.GlowMask[glowMask]`,
/// `Initializers/AssetInitializer.cs:657-660`) written straight into a stack
/// buffer: AUDIT-5 C0464 — no per-icon `format!` heap allocation on the tile
/// draw path. The largest key is `Glow_-32768` (11 bytes).
fn glow_mask_name<'a>(mask: i16, buf: &'a mut [u8; 16]) -> Option<&'a str> {
    let mut digits = [0u8; 5];
    let mut n = 0usize;
    let mut v = mask.unsigned_abs() as u32;
    loop {
        digits[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut len = 5usize;
    buf[..5].copy_from_slice(b"Glow_");
    if mask < 0 {
        buf[len] = b'-';
        len += 1;
    }
    for i in (0..n).rev() {
        buf[len] = digits[i];
        len += 1;
    }
    std::str::from_utf8(&buf[..len]).ok()
}

/// `UI/ItemSlot.cs:2898-2954` — the `DrawItemIcon` tails the 395/471 furniture
/// icons run after the base + `item.color` second pass: the `GlowMask` overlay
/// (with the per-type colour switch), the `TrapSigned` `Wire` badge and the
/// `DrawUnsafeIndicator` `Extra[258]` badge. `itemFade` is 1 at both sites.
#[allow(clippy::too_many_arguments)]
fn push_icon_tails(
    out: &mut Vec<TeQuad>,
    to_screen: &dyn Fn(Vec2) -> [f32; 2],
    cx: &TeDrawCtx<'_>,
    item: &TeItem,
    d: &IconDraw,
    frame_size: [f32; 2],
    env: [u8; 4],
) {
    let kind = item.kind;
    let (fw, fh) = (frame_size[0], frame_size[1]);
    // A07-0234/0235: the glowmask row and the glow tints read the same
    // `Main.itemAnimations` tick as the base icon (`cx.item_anim_ticks`) and
    // `Main.LocalPlayer.miscCounter` (`cx.local_misc_counter`), not the
    // wrapped `anim_time * 60` (`ItemSlot.cs:2862-2871,2916-2924`).
    let ticks = cx.item_anim_ticks;
    let pulse = crate::ui::UiPulse {
        misc_counter: cx.local_misc_counter,
        item_anim_ticks: cx.item_anim_ticks,
        disco: cx.disco,
        global_time: cx.anim_time % 3600.0,
        ess_scale: cx.ess_scale,
        g_fade: crate::item::main_g_fade_ticks(i64::from(cx.item_anim_ticks)),
        ..Default::default()
    };
    // `ItemSlot.cs:2898-2940`: `item.glowMask != -1` (minus 3779/46/5462).
    if crate::ui::slot::item_glow_active(kind) {
        if let Some(def) = crate::registry::get(kind) {
            let shoot = def.projectile.unwrap_or(0);
            if kind == 3858 {
                // `:2921-2925`: `GlowMask[233].Frame(1, 3, 0, miscCounter % 15 / 5)`,
                // `Height -= 2`.
                if let Some(rect) = cx.lookups.glow_sheets.get("Glow_233") {
                    let row_h = rect.height / 3;
                    let row = (pulse.misc_counter % 15 / 5) as i32;
                    let h = row_h.saturating_sub(2);
                    if let Some(uv) =
                        cx.lookups.glow_uv("Glow_233", 0, row * row_h as i32, rect.width, h)
                    {
                        let w = rect.width as f32;
                        push_centered(
                            out,
                            to_screen,
                            d.center,
                            [w / 2.0, h as f32 / 2.0],
                            d.scale,
                            cx.zoom,
                            uv,
                            [w, h as f32],
                            crate::ui::slot::item_glow_tint(kind, shoot, pulse),
                            d.flip,
                        );
                    }
                }
            } else {
                let mut name_buf = [0u8; 16];
                let name = glow_mask_name(def.glow_mask, &mut name_buf).unwrap_or_default();
                let frame = crate::ui::slot::item_anim_frame(kind, ticks).unwrap_or(0);
                let frame_h = fh + 2.0;
                let sy = (frame as f32 * frame_h) as i32;
                if let Some(uv) = cx.lookups.glow_uv(name, 0, sy, fw as u32, fh as u32) {
                    let origin = [fw / 2.0, fh / 2.0];
                    let tint = crate::ui::slot::item_glow_tint(kind, shoot, pulse);
                    push_centered(
                        out, to_screen, d.center, origin, d.scale, cx.zoom, uv,
                        [fw, fh], tint, d.flip,
                    );
                    // `:2934-2939`: the 5670/5671 pair draws a second time at
                    // `GetPhaseColor(shoot, drawColor: true)`.
                    if matches!(kind, 5670 | 5671) {
                        push_centered(
                            out, to_screen, d.center, origin, d.scale, cx.zoom, uv,
                            [fw, fh],
                            crate::ui::slot::phase_color(shoot, pulse.misc_counter, true),
                            d.flip,
                        );
                    }
                }
            }
        }
    }
    // `ItemSlot.cs:2941-2946`: TrapSigned `Wire` `(4,58,8,8)`, origin (4,4).
    if crate::id_tables::item_trap_signed(kind) {
        if let Some(wire) = cx.lookups.wire.as_ref() {
            let uv = crate::assets::uv_rect(wire, cx.lookups.atlas_size, 4, 58, 8, 8);
            let center = [
                d.center[0] + fw * 0.45 * d.scale,
                d.center[1] - fh * 0.45 * d.scale,
            ];
            push_centered(
                out, to_screen, center, [4.0, 4.0], d.scale, cx.zoom, uv, [8.0, 8.0], env,
                false,
            );
        }
    }
    // `ItemSlot.cs:2947-2954`: DrawUnsafeIndicator `Extra[258]` whole frame.
    if crate::id_tables::item_draw_unsafe_indicator(kind) {
        if let Some(rect) = cx.lookups.extra_258.as_ref() {
            if let Some(uv) = cx.lookups.hud_uv(Some(rect)) {
                let (w, h) = (rect.width as f32, rect.height as f32);
                let center = [
                    d.center[0] + (fw * 0.45 - 4.0) * d.scale,
                    d.center[1] - (fh * 0.45 - 4.0) * d.scale,
                ];
                push_centered(
                    out, to_screen, center, [w / 2.0, h / 2.0], d.scale, cx.zoom, uv,
                    [w, h], env, false,
                );
            }
        }
    }
}

/// A `TeItem`'s item kind, 0 for an air slot.
fn slot_kind(item: &Option<TeItem>) -> u16 {
    item.as_ref().filter(|i| !i.is_air()).map_or(0, |i| i.kind)
}

/// `TEDisplayDoll.cs:378-383`: the doll's mount row is `_equip[8]`'s
/// `Item.mountType` (�?'1 = no mount). It is NOT the held `_misc[0]` item.
pub(crate) fn display_doll_mount(equip: &[Option<TeItem>; 9]) -> i32 {
    crate::registry::get(slot_kind(&equip[8])).map_or(-1, |d| d.mount_type)
}

/// Reset the one reused [`Player`] to the doll's draw inputs
/// (`TEDisplayDoll.cs:349-458`). `doll.position` IS the C# `player.position`
/// (the doll hitbox top-left, `42 + mount heightBoost` tall); the layer
/// builder turns it into the 40x56 sprite box with its own `- (10, 10)` (the
/// `Position` set in `PlayerDrawSet.cs:341` minus the body-layer formula,
/// `PlayerDrawLayers.cs:1094`).
fn p_reset_doll(
    p: &mut Player,
    doll: &DollDraw,
    misc: Option<&TeItem>,
    equip: &[Option<TeItem>; 9],
    dye: &[Option<TeItem>; 9],
    world: &World,
) {
    p.x = doll.position[0];
    p.y = doll.position[1];
    p.facing = doll.direction;
    p.leg_frame = doll.leg_frame_row;
    p.body_frame = doll.leg_frame_row;
    // `TEDisplayDoll.cs:366-372`: every doll Draw zeroes the frame counters
    // before `PlayerFrame` — the one reused Player would otherwise carry them
    // across dolls in the same frame (the 7th Walking doll crosses 8.0).
    p.leg_frame_counter = 0.0;
    p.body_frame_counter = 0.0;
    p.wing_frame_counter = 0;
    p.sitting = doll.sitting;
    // `PlayerDrawSet.cs:318-347` + `PlayerSittingHelper.cs:18-32`: a seated
    // player takes `seatAdjustment = -4` (`sittingIndex`/`offsetForSeat` are
    // zero for the doll), so the torso/leg strips drop 4 px.
    p.seat_y_offset = if doll.sitting { -4 } else { 0 };
    p.seat_pos_offset = (0.0, 0.0);
    // `TEDisplayDoll.cs:120`: the doll's synthetic player is built with
    // `skinColor = Color.White`, so the skin layers (`PlayerDrawLayers.cs:2091`)
    // keep the raw sheet shading instead of the stock player skin
    // (255, 125, 90, `player.rs:5374`).
    p.skin_color = [255, 255, 255];
    // `TEDisplayDoll.cs:119`: the ctor's hair style 15 (the stock
    // `Player::spawn` default is 0, `player.rs:5372`).
    p.hair = 15;
    // `TEDisplayDoll.cs:121`: the ctor's `skinVariant = 10`; `:356-359`: the
    // womannequin column sets `Male = false`, whose setter (`Player.cs:3411-3424`)
    // remaps `skinVariant = AltGenderReference[10] = 11` (`PlayerVariantID.cs:21`).
    // The body sheets follow the variant ([`doll_player_assets`]: 10 male /
    // 11 female), and `Player::male()` is false for 11.
    p.skin_variant = if doll.male { 10 } else { 11 };
    p.invis = false;
    // `TEDisplayDoll.cs:360`: `dollPlayer.isDisplayDollOrInanimate = true`
    // (the 1827/3352 + bladed-glove grip override). A01-0020: the doll keeps
    // `skipAnimatingValuesInPlayerFrame` false (only the hat rack's second
    // hat sets it), so the head-259 Rabbit Order tick is not gated off.
    p.is_display_doll_or_inanimate = true;
    p.skip_animating_values_in_player_frame = false;
    // `:406-452` — the pose velocity `PlayerFrame` walks/falls on.
    p.vx = doll.velocity[0];
    p.vy = doll.velocity[1];
    p.item_rotation = doll.item_rotation;
    // `TEDisplayDoll.cs:342-348`: `for (int i = 0; i < 8; i++) {
    // dollPlayer.armor[i] = _equip[i]; dollPlayer.dye[i] = _dyes[i]; }` and
    // `dollPlayer.inventory[0] = item;`. All eight equip slots (not only the
    // accessories 3..8) feed `visible_accessory_slots`' incompatibility gates
    // (`Player.cs:37175-37198` reads body/legs = `armor[1..3]` and
    // `HeldItem.type` = `inventory[0]` -> `held_item_kind`), so copy 0..8 and
    // the held misc kind.
    for i in 0..8 {
        p.equipped[i] = slot_kind(&equip[i]);
        p.equipped_prefix[i] = equip[i].as_ref().map_or(0, |it| it.prefix as u16);
        p.dye_slots[i] = slot_kind(&dye[i]);
    }
    // `TEDisplayDoll.cs:390-391`: `miscDyes[3] = miscDyes[2] = _dyes[8]` (the
    // mount/minecart dye), then `:363`'s `UpdateDyes()` — refresh the `cHead/
    // cBody/cLegs/cMount/cMinecart` dye cache the draw reads.
    let misc_dye = slot_kind(&dye[8]);
    p.misc_dye_slots[2] = misc_dye;
    p.misc_dye_slots[3] = misc_dye;
    p.update_dye_cache();
    // `TEDisplayDoll.cs:347-348`: `dollPlayer.inventory[0] = item`
    // (`_misc[0]`; air -> 0, the `Player.spawn` default).
    p.held_item_kind = misc.filter(|i| !i.is_air()).map_or(0, |i| i.kind);
    let misc_def = misc
        .filter(|i| !i.is_air())
        .and_then(|i| crate::registry::get(i.kind));
    // `Item.Prefix` (`Item.cs:571-578`) mutates the doll's live item instance
    // (`TEDisplayDoll.cs:347-348`), so `useAnimation`/`useTime` are the
    // PREFIXED stats (`spd` multiplier).
    let misc_prefixed = misc
        .filter(|i| !i.is_air())
        .and_then(|i| crate::prefix::prefixed_stats(i.kind, i.prefix as u16));
    let use_style = misc_def.map_or(0, |d| d.use_style);
    let hold_style = misc_def.map_or(0, |d| d.hold_style);
    let item_animation = doll.item_animation;
    let item_animation_max = doll.item_animation_max;
    // `CanVisuallyHoldItem` (`Player.cs:50891-50933`): the petting/pulley/
    // spectating refusals have no doll input, but the mount and holdStyle-4
    // gates do — `Mount.CanVisuallyHoldItem` (`Mount.cs:6651-6658`,
    // `MountID.Sets.DontHoldItems` = 55/56/61, `MountID.cs:29`) and
    // `holdStyle == 4` while mounted or with `velocity.Y != 0`
    // (`:50897-50919`).
    let mount_active = p.mount.is_active();
    p.frame_inputs = crate::player::FrameInputs {
        use_style,
        use_turn: misc_def.is_some_and(|d| d.use_turn),
        // `flag6` (`Player.cs:36146`): the hidden/raise-lamp/hold-orb styles
        // keep the locomotion rows.
        use_style_blocks_frames: !matches!(use_style, 10 | 14 | 15),
        item_type: misc.map_or(0, |i| i.kind as i32),
        hold_style: hold_style as i32,
        can_visually_hold: misc_def.is_some()
            && !(mount_active && crate::mount::dont_hold_items(p.mount.kind()))
            && !(hold_style == 4 && (p.vy != 0.0 || mount_active)),
        // `AnimatePlayerAndGetItemFrame` (`Player.cs:43372-43380`): the raw
        // itemAnimation decides the use vs hold composite arms.
        swing_active: item_animation > 0,
        swing_remaining: if item_animation_max > 0 {
            item_animation as f32 / item_animation_max as f32
        } else {
            0.0
        },
        swing_anim: item_animation as f32 / 60.0,
        swing_anim_max: item_animation_max as f32 / 60.0,
        // `Item.useAnimation`/`useTime` (`Item.cs:150`, prefixed `:572-575`),
        // not the live counter: the style-13 rhythm base reads them.
        use_animation: misc_prefixed.map_or_else(
            || misc_def.map_or(0, |d| i32::from(d.use_animation)),
            |s| s.use_animation,
        ),
        use_time_ticks: misc_prefixed.map_or_else(
            || misc_def.map_or(0, |d| i32::from(d.use_time)),
            |s| s.use_time,
        ),
        item_rotation: doll.item_rotation,
        aim_relative: doll.item_rotation * doll.direction as f32,
        hold_style_dry: true,
        torch_hold_ok: true,
        ..Default::default()
    };
    // `TEDisplayDoll.cs:453`: `PlayerFrame()` — the leg/body rows; then
    // `:457`'s `AnimatePlayerAndGetItemFrame` resets and re-applies the
    // composite use/hold arms (inside the port's `update_frames`).
    p.update_frames(world);
}

/// Reset the reused [`Player`] to one hat's draw inputs (`TEHatRack.cs:186/199`).
fn p_reset_hat(p: &mut Player, pos: [f32; 2], direction: i32, skip: bool) {
    p.x = pos[0];
    p.y = pos[1];
    p.facing = direction;
    // `TEHatRack.cs:176-194`: the rack's own player carries only the hat's
    // `dye[0]`; clear the recycled doll's dye tables so no stale dye applies.
    p.dye_slots = [0; 10];
    p.misc_dye_slots = [0; 5];
    // `skipAnimatingValuesInPlayerFrame` (`TEHatRack.cs:195-197`): the second
    // hat's `PlayerFrame` runs with the flag set and clears it right after, so
    // its rows must not advance (A01-0020: this is the flag's only setter).
    // The port has no animator on this synthetic player, so the stock at-rest
    // row (0) is what both hats keep; the flag carries the C# gate.
    p.skip_animating_values_in_player_frame = skip;
    p.leg_frame = 0;
    p.body_frame = 0;
    p.sitting = false;
    // `TEHatRack.cs:180/192` sets `invis = true`, but `Player.ShouldNotDraw`
    // (`Player.cs:4006-4015`) exempts `isDisplayDollOrInanimate`, so the gate
    // must NOT zero the layers. The body/leg/head transparency comes from the
    // `isHatRackDoll` colour overrides (`PlayerDrawSet.cs:901-909`), which
    // the caller reproduces by keeping only the helmet layer.
    p.invis = false;
    // `TEHatRack.cs:174`: `dollPlayer.isDisplayDollOrInanimate = true`.
    p.is_display_doll_or_inanimate = true;
    // The rack has no anchor-tile paint/fullbright write (`TEDisplayDoll.cs:
    // 495-496` only); clear the recycled doll's values.
    p.is_fullbright = false;
    p.skin_dye_packed = 0;
    p.item_rotation = 0.0;
    p.frame_inputs.item_rotation = 0.0;
    p.frame_inputs.swing_anim = 0.0;
    p.frame_inputs.swing_anim_max = 0.0;
    p.frame_inputs.use_animation = 0;
    p.frame_inputs.item_type = 0;
}

/// `TEDisplayDoll`'s body-sheet set: `_dollPlayer.skinVariant = 10`
/// (`TEDisplayDoll.cs:118-121`), so `PlayerDrawLayers` reads
/// `TextureAssets.Players[10, part]` — the mannequin sheets
/// (`PlayerDataInitializer.LoadDisplayDollMale`, `:111-125`, including the
/// `Players[10, 2]` aliases the asset loader packs; variant 11 is the same
/// art with `Male = false` on the womannequin column). Merge the variant body
/// parts over the base set like `draw_player` (`entities.rs:4585-4617`):
/// armor/accessory/mount tables and the hair strips stay the shared base.
fn merge_doll_variant(base: &PlayerAssets, v: &PlayerAssets) -> PlayerAssets {
    let mut m = base.clone();
    m.head = v.head.or(m.head);
    m.eye_whites = v.eye_whites.or(m.eye_whites);
    m.eyes = v.eyes.or(m.eyes);
    // The base `torso` is the 80x224 crop (the two columns `torso_cell`
    // reaches); the variant sheet needs the same pixel crop on its own uv rect.
    m.torso = crop_doll_sheet(v.torso, 0.0, 0.0, 80.0, 224.0).or(m.torso);
    m.torso_undershirt = v.torso_undershirt.or(m.torso_undershirt);
    m.undershirt = v.undershirt.or(m.undershirt);
    m.shirt = v.shirt.or(m.shirt);
    m.arm = v.arm.or(m.arm);
    m.under_arm = v.under_arm.or(m.under_arm);
    m.arm_shirt = v.arm_shirt.or(m.arm_shirt);
    m.arm_hand = v.arm_hand.or(m.arm_hand);
    m.eyelid = v.eyelid.or(m.eyelid);
    m.legs = v.legs.or(m.legs);
    m.pants = v.pants.or(m.pants);
    m.shoes = v.shoes.or(m.shoes);
    m.hair = v.hair.or(m.hair);
    m.hair_alt = v.hair_alt.or(m.hair_alt);
    m
}

/// `TextureAssets.Players[variant, part]` / `PlayerHair[15]` read straight
/// from the pre-cached `Lookups` tables (the C#
/// `PlayerDataInitializer.LoadDisplayDollMale`/`Female` statics,
/// `Initializers/PlayerDataInitializer.cs:23-24,111-141`): no `format!`, no
/// `HashMap` lookup, and none of the global armor/accessory tables that
/// [`merge_doll_variant`] discards — the doll keeps the shared base set for
/// those and takes only the 15 body fields.
fn doll_variant_assets(lookups: &Lookups, variant: i32, hair: i32) -> PlayerAssets {
    let part = |part: usize| -> Option<BgTex> {
        lookups
            .player_sheets
            .get(variant.clamp(0, 11) as usize)
            .and_then(|s| s.get(part).copied().flatten())
    };
    let hair_idx = usize::try_from(hair).ok();
    PlayerAssets {
        head: part(0),
        eye_whites: part(1),
        eyes: part(2),
        eyelid: part(15),
        torso: part(3),
        torso_undershirt: part(4),
        undershirt: part(5),
        shirt: part(6),
        arm: part(7),
        under_arm: part(8),
        arm_hand: part(9),
        legs: part(10),
        pants: part(11),
        shoes: part(12),
        arm_shirt: part(13),
        hair: hair_idx.and_then(|i| lookups.player_hair_sheets.get(i).copied().flatten()),
        hair_alt: hair_idx.and_then(|i| {
            lookups
                .player_hair_alt_sheets
                .get(i)
                .copied()
                .flatten()
        }),
        ..Default::default()
    }
}

/// Fingerprint of the atlas-derived handles the cached doll pair was resolved
/// from: every `Lookups::player_sheets` row plus the doll's `hair` strips. A
/// lazy world-sheet repack rebuilds the atlas/lookups and moves these UVs,
/// invalidating the cache once (AUDIT-5 C0092/C0093).
fn doll_handles_fingerprint(lookups: &Lookups, hair: i32) -> u64 {
    fn mix(h: &mut u64, v: u64) {
        *h ^= v;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn mix_tex(h: &mut u64, t: Option<BgTex>) {
        match t {
            None => mix(h, 0),
            Some(t) => {
                mix(h, 1);
                for f in t.uv {
                    mix(h, u64::from(f.to_bits()));
                }
                mix(h, u64::from(t.w.to_bits()));
                mix(h, u64::from(t.h.to_bits()));
            }
        }
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for row in &lookups.player_sheets {
        for t in row {
            mix_tex(&mut h, *t);
        }
    }
    mix(&mut h, lookups.player_sheets.len() as u64);
    if let Ok(i) = usize::try_from(hair) {
        mix_tex(&mut h, lookups.player_hair_sheets.get(i).copied().flatten());
        mix_tex(
            &mut h,
            lookups.player_hair_alt_sheets.get(i).copied().flatten(),
        );
    }
    h
}

struct DollAssetsCache {
    base: usize,
    fingerprint: u64,
    pair: Arc<(PlayerAssets, PlayerAssets)>,
}

/// The display dolls' variant-10/11 pair, resolved like the static
/// `TextureAssets.Players[10/11, part]` tables (`TEDisplayDoll.cs:118-121`) —
/// once per base set + atlas handle table, never per frame.
static DOLL_ASSETS_CACHE: Mutex<Option<DollAssetsCache>> = Mutex::new(None);

/// The display dolls' `(male, female)` [`PlayerAssets`] (variants 10 and 11,
/// hair style 15), built from the pre-cached `Lookups::player_sheets` /
/// hair tables and memoized by base-set identity + sheet-handle fingerprint.
/// `None` when the pre-cached table is absent (fixture `Lookups::default()` /
/// pre-load): the caller then falls back to [`doll_player_assets`].
fn cached_doll_assets(
    lookups: &Lookups,
    base: &PlayerAssets,
) -> Option<Arc<(PlayerAssets, PlayerAssets)>> {
    const DOLL_HAIR: i32 = 15; // `TEDisplayDoll.cs:119`
    if lookups.player_sheets.len() <= 11 {
        return None;
    }
    let base_key = base as *const PlayerAssets as usize;
    let fingerprint = doll_handles_fingerprint(lookups, DOLL_HAIR);
    let mut slot = DOLL_ASSETS_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(c) = slot.as_ref() {
        if c.base == base_key && c.fingerprint == fingerprint {
            return Some(Arc::clone(&c.pair));
        }
    }
    let pair = Arc::new((
        merge_doll_variant(base, &doll_variant_assets(lookups, 10, DOLL_HAIR)),
        merge_doll_variant(base, &doll_variant_assets(lookups, 11, DOLL_HAIR)),
    ));
    *slot = Some(DollAssetsCache {
        base: base_key,
        fingerprint,
        pair: Arc::clone(&pair),
    });
    Some(pair)
}

/// Draw-time fallback for [`cached_doll_assets`] when `Lookups::player_sheets`
/// is absent: resolve the variant through `ui::char_creation::
/// variant_player_assets` (the `CopyVariant` + alias chain) off the live
/// renderer. `hair` is the doll's style 15 (`TEDisplayDoll.cs:119`). Not
/// reached on the live draw path, where `assets.rs` always fills the table.
fn doll_player_assets(
    r: &SpriteRenderer,
    base: &PlayerAssets,
    hair: i32,
    variant: i32,
) -> PlayerAssets {
    merge_doll_variant(
        base,
        &crate::ui::char_creation::variant_player_assets(r, variant, hair),
    )
}

/// Crop a packed sheet handle to a source-pixel rect (the `sky_tex` `crop`
/// argument's arithmetic, applied to an already-resolved handle — the
/// te_furniture twin of `entities::crop_sheet`).
fn crop_doll_sheet(
    t: Option<crate::render::BgTex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Option<crate::render::BgTex> {
    t.map(|t| {
        let du = (t.uv[2] - t.uv[0]) / t.w.max(1.0);
        let dv = (t.uv[3] - t.uv[1]) / t.h.max(1.0);
        crate::render::BgTex {
            uv: [
                t.uv[0] + x * du,
                t.uv[1] + y * dv,
                t.uv[0] + (x + w) * du,
                t.uv[1] + (y + h) * dv,
            ],
            w,
            h,
        }
    })
}

/// `Projectile.usesOwnerLight` (`Projectile.cs:425,771`, A07-0236):
/// `Main.DrawProjDirect` samples the light at `mountedCenter` instead of the
/// projectile centre (`Main.cs:30353-30356`). The shared table carries the 17
/// explicit rows (`611 :6618`, `630/705 :6816`, `707 :7528`, `708 :7545`, ...)
/// plus the `DefaultToSpear` / `DefaultToDrillOrChainsaw` / `DefaultToShortsword`
/// helpers (`:10783/10795/10842`).
fn doll_preview_uses_owner_light(kind: u16) -> bool {
    crate::projectile::set_defaults_uses_owner_light(kind)
}

/// `Main.DrawProjDirect`'s preview colour (`Main.cs:30352-30360`) through
/// `Projectile.GetAlpha` (`Projectile.cs:80603-81529`): light sampled at the
/// projectile centre tile (or `mountedCenter` for `usesOwnerLight`; type 14
/// forces white), then the per-type `GetAlpha` arms (A07-0109: 182/445/491/595/
/// 633/714/735/304/518/93/19/301 among them) or the generic
/// `(255 - alpha) / 255` RGB scale with A = `clamp(255 - alpha)`.
fn doll_preview_color(
    kind: u16,
    d: &DollProjDraw,
    env: &DollProjEnv,
    cx: &TeDrawCtx<'_>,
) -> [u8; 4] {
    let (tx, ty) = if doll_preview_uses_owner_light(kind) {
        (
            (env.mounted_center[0] / 16.0) as i32,
            (env.mounted_center[1] / 16.0) as i32,
        )
    } else {
        ((d.center[0] / 16.0) as i32, (d.center[1] / 16.0) as i32)
    };
    let l = if kind == 14 {
        [255u8; 4]
    } else {
        tile_light_bytes(cx.style, cx.light, cx.anim_time, tx, ty)
    };
    let alpha = (255 - d.alpha).clamp(0, 255);
    let fade = alpha as f32 / 255.0;
    let scale = |c: [u8; 4], f: f32| -> [u8; 4] {
        [
            (c[0] as f32 * f) as u8,
            (c[1] as f32 * f) as u8,
            (c[2] as f32 * f) as u8,
            (c[3] as f32 * f) as u8,
        ]
    };
    let lerp_white = |amt: f32| -> [u8; 3] {
        [
            (l[0] as f32 + (255.0 - l[0] as f32) * amt) as u8,
            (l[1] as f32 + (255.0 - l[1] as f32) * amt) as u8,
            (l[2] as f32 + (255.0 - l[2] as f32) * amt) as u8,
        ]
    };
    // A07-0109 / `Projectile.GetAlpha` per-type arms (`Projectile.cs:80603-81529`),
    // in the C# order. `newColor` is the lighting colour (`l`, A = 255) and
    // `alpha` the projectile fade (`255 - d.alpha`).
    // C0465: `Color.White * Opacity` — every channel, A included, is
    // 255 * Opacity truncated (XNA `Color * float`).
    let white_fade = (255.0 * fade) as u8;
    match kind {
        // `:80761` / `:80726`: `Color.White * Opacity`.
        34 | 913 => [white_fade, white_fade, white_fade, white_fade],
        // `:81015`.
        15 | 93 => [200, 200, 200, 25],
        // `:81473`.
        35 | 19 | 44 | 45 => [255, 255, 255, 255],
        // `:80842` / `:81397`.
        603 | 633 | 182 => [255, 255, 255, 200],
        // `:80726,80728` + generic tail `:81513-81528`: 933/1001/1100
        // overwrite `newColor = Color.White * Opacity` and fall through the
        // generic `(255 - alpha) / 255` RGB scale (`newColor.R * num13`, i.e.
        // Opacity applied twice) with `A = clamp(newColor.A - alpha)`.
        933 | 1001 | 1100 => {
            let r = (white_fade as f32 * fade) as u8;
            let a = (i32::from(white_fade) - d.alpha).clamp(0, 255) as u8;
            [r, r, r, a]
        }
        // `:80895`: a2 = newColor.A (255), lerp 0.8 to white, A kept, *= a2/255.
        714 => {
            let w = lerp_white(0.8);
            [w[0], w[1], w[2], l[3]]
        }
        // `:80940`: (200,200,200,100) * (1 - alpha/255).
        518 => [
            (200.0 * fade) as u8,
            (200.0 * fade) as u8,
            (200.0 * fade) as u8,
            (100.0 * fade) as u8,
        ],
        // `:80945`: Lerp(newColor, White, 0.85), A = 128, * (1 - alpha/255).
        595 | 735 => {
            let w = lerp_white(0.85);
            scale([w[0], w[1], w[2], 128], fade)
        }
        // `:80967`.
        491 => [255, 255, 255, 255],
        // `:81091`.
        445 => scale([255, 255, 255, 128], fade),
        // `:80785`: Lerp(newColor, White, 0.25), alpha kept at newColor.A.
        833 | 834 | 835 | 912 => {
            let w = lerp_white(0.25);
            [w[0], w[1], w[2], l[3]]
        }
        // `:80822`: Color.White.
        948 => [255, 255, 255, 255],
        // `:80830`: Lerp(newColor, White, 0.75) * Opacity.
        342 => {
            let w = lerp_white(0.75);
            scale([w[0], w[1], w[2], 255], fade)
        }
        // `:80834`: (255 - alpha, ..., 64 - alpha / 4) — here C# `alpha` is
        // the projectile alpha field (`d.alpha`).
        636 => {
            let c = alpha as u8;
            let a = (64 - d.alpha / 4).clamp(0, 255) as u8;
            [c, c, c, a]
        }
        // `:80854`: (255, 255, 255, 200).
        611 => [255, 255, 255, 200],
        // `:80874`: (200, 200, 200, 200).
        554 => [200, 200, 200, 200],
        // `:80903`: (255 - alpha, ..., 255 - alpha).
        573 | 578 | 579 | 617 | 641 | 707 | 813 => {
            let c = alpha as u8;
            [c, c, c, c]
        }
        // `:80920`: (255, 200, 255, 200); `:80924`: (255, 255, 200, 200).
        546 => [255, 200, 255, 200],
        553 => [255, 255, 200, 200],
        // `:80999`: `new Color(255, 255, 255) * Opacity`.
        1024 => [white_fade, white_fade, white_fade, white_fade],
        // `:81185`: 431/432 `(250, 250, 250, 255 - alpha)`.
        431 | 432 => [250, 250, 250, alpha as u8],
        // `:81393`: (255, 255, 255, 175).
        130 => [255, 255, 255, 175],
        // `:81268`.
        304 => [alpha as u8, alpha as u8, alpha as u8, (alpha as f32 / 3.0) as u8],
        // `:81256`: the preview dummy writes ai[0] = -1000 (newColor as-is),
        // otherwise (250,250,250,50).
        301 if d.ai[0] == 1.0 || d.ai[0] == -1000.0 => l,
        301 => [250, 250, 250, 50],
        // `:81515-81528`: generic (255 - alpha)/255 RGB scale, A = clamp(255 - alpha).
        _ => [
            (l[0] as f32 * fade) as u8,
            (l[1] as f32 * fade) as u8,
            (l[2] as f32 * fade) as u8,
            alpha as u8,
        ],
    }
}

/// The resolved preview quad placement: the base sheet (possibly the flag
/// texture override), the C# `DrawProjDirect` origin in source pixels
/// (`origin40`/`origin24`/`origin8`), rotation, flip and centre.
#[derive(Clone, Copy, Debug)]
struct DollProjPose {
    uv: [f32; 4],
    fw: f32,
    fh: f32,
    origin: [f32; 2],
    rotation: f32,
    flip: bool,
    center: [f32; 2],
}

/// A07-0111 / `Main.DrawProjDirect`'s `flag == true` per-type arms
/// (`Main.cs:30896-30924,30970-30976,33470,33554-33578,35509-35516,35560,
/// 35776-35810`): origin, rotation, flip and texture of the base preview
/// sprite. `base` is the projectile sheet frame from `lookups.proj_frame`.
fn doll_proj_pose(
    kind: u16,
    ai_style: u8,
    d: &DollProjDraw,
    env: &DollProjEnv,
    lookups: &crate::assets::Lookups,
    base: ([f32; 4], f32, f32),
) -> DollProjPose {
    let (uv, fw, fh) = base;
    let flip = d.sprite_direction == -1;
    let mut pose = DollProjPose {
        uv,
        fw,
        fh,
        origin: [fw * 0.5, fh * 0.5],
        rotation: d.rotation,
        flip,
        center: d.center,
    };
    // `Main.cs:33470`: the generic branch list — these draw the full sheet
    // with the centre origin (except the overrides below) even though their
    // aiStyle would take the final generic draw's flag origin otherwise.
    const FLAG_GENERIC: [u16; 15] = [
        3, 21, 69, 70, 621, 1085, 166, 330, 48, 54, 93, 304, 507, 598, 936,
    ];
    let in_flag_generic = FLAG_GENERIC.contains(&kind)
        || matches!(kind, 699 | 708 | 938..=945 | 1127);
    if ai_style == 19 {
        // `Main.cs:35480-35484` -> `DrawProj_Spear` (`Main.cs:36168-36243`):
        // the spear draws from its corner pivot `(Width, 0)` with
        // FlipHorizontally when the owner faces right, `(0, 0)` otherwise
        // (`gravDir` is 1 on the doll). The AI_DisplayDoll case-19 rotation
        // and flip already match `DrawProj_Spear`; only the origin differed.
        pose.flip = env.direction > 0;
        pose.origin = if env.direction > 0 { [fw, 0.0] } else { [0.0, 0.0] };
    } else if matches!(kind, 699 | 708) {
        // `Main.cs:33554-33563`: corner origin (gravDir is 1 on the doll).
        pose.origin = [
            if d.sprite_direction == 1 { fw + 8.0 } else { -8.0 },
            -8.0,
        ];
    } else if matches!(kind, 938..=945 | 1127) {
        // `Main.cs:33564-33567`.
        pose.rotation -= std::f32::consts::FRAC_PI_4 * d.sprite_direction as f32;
    } else if kind == 1085 {
        // `Main.cs:33568-33573` (flag).
        pose.origin[1] = fh - 4.0;
    } else if kind == 598 {
        // `Main.cs:33574-33577` (flag).
        pose.origin[1] = fh * 0.5 + 14.0;
    } else if kind == 301 {
        // `Main.cs:35509-35516,35560`: origin (14, H-14), dir None, and the
        // `(rotation - PI/4).ToRotationVector2() * 16 * scale` offset.
        pose.origin = [14.0, fh - 14.0];
        pose.flip = false;
        let v = rotated([1.0, 0.0], d.rotation - std::f32::consts::FRAC_PI_4);
        pose.center = add(d.center, mul(v, 16.0 * d.scale));
    } else if kind == 491 {
        // `Main.cs:35806-35809` (flag, aiStyle 9).
        pose.origin = [fw * 0.5, fh - 4.0];
    } else if kind == 933 || kind == 1100 {
        // `Main.cs:30896-30908,30911-30924,30970-30975`: item texture
        // (Item[4956] / Item[5669]), full sheet, origin (2, H-2), dir None,
        // rotation -= PI/4 * spriteDirection.
        pose.rotation -= std::f32::consts::FRAC_PI_4 * d.sprite_direction as f32;
        pose.flip = false;
        pose.origin = [2.0, fh - 2.0];
        let item = if kind == 933 { 4956 } else { 5669 };
        if let Some((iuv, iw, ih)) = lookups.item_icon(item) {
            pose.uv = iuv;
            pose.fw = iw;
            pose.fh = ih;
            pose.origin = [2.0, ih - 2.0];
        }
    } else if kind == 902 {
        // `Main.cs:30911-30924`: full sheet, origin (2, H-2), dir None.
        pose.origin = [2.0, fh - 2.0];
        pose.flip = false;
    } else if !in_flag_generic {
        // `Main.cs:35776-35810`: the final generic draw's flag origins.
        if ai_style == 2 {
            pose.origin = [fw * 0.5, fh - 4.0];
        } else if ai_style == 3 {
            match kind {
                6 | 19 | 52 | 113 | 867 => {
                    pose.origin = [
                        if env.direction == -1 { 4.0 } else { fw - 4.0 },
                        fh - 4.0,
                    ];
                }
                272 => {
                    pose.origin = [
                        if env.direction == -1 { 8.0 } else { fw - 8.0 },
                        fh - 4.0,
                    ];
                }
                1052 => pose.origin = [fw * 0.5, fh - 4.0],
                182 | 320 => {
                    pose.origin = [
                        if env.direction == 1 { 4.0 } else { fw - 4.0 },
                        fh - 4.0,
                    ];
                }
                _ => {}
            }
        }
    }
    pose
}

/// One world-space preview sprite (the `DrawProjDirect` quad) in the
/// [`LayerSprite`] form so a `drawLayer` 7/8 preview can slot into the player
/// layer list at `DrawPlayer_27_HeldItem` / `DrawPlayer_31_ProjectileOverArm`
/// (`PlayerDrawLayers.cs:3154/3891/4318-4325`). `pos` is the pre-rotation
/// top-left; the renderer rotates about it.
fn doll_proj_layer_at(
    center: [f32; 2],
    rotation: f32,
    scale: f32,
    origin: [f32; 2],
    uv: [f32; 4],
    fw: f32,
    fh: f32,
    color: [f32; 4],
    flip: bool,
) -> LayerSprite {
    let (c, s) = (rotation.cos(), rotation.sin());
    let ox = origin[0] * scale;
    let oy = origin[1] * scale;
    LayerSprite {
        part: PlayerPart::HeldProj,
        pos: [center[0] - (ox * c - oy * s), center[1] - (ox * s + oy * c)],
        size: [fw * scale, fh * scale],
        uv: flip_uv(uv, flip),
        color,
        rotation,
        dye: 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn doll_proj_layer(
    center: [f32; 2],
    rotation: f32,
    scale: f32,
    uv: [f32; 4],
    fw: f32,
    fh: f32,
    color: [f32; 4],
    flip: bool,
) -> LayerSprite {
    doll_proj_layer_at(
        center, rotation, scale, [fw * 0.5, fh * 0.5], uv, fw, fh, color, flip,
    )
}

/// `Main.hslToRgb` for the 714 preview hue overlay (`Main.cs:32963`,
/// `Main.cs:49226-49278`): the C# parameters are floats but the whole body
/// runs in `double` and casts with `Math.Round` (banker's rounding). A07-0237.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
        if c < 0.0 {
            c += 1.0;
        }
        if c > 1.0 {
            c -= 1.0;
        }
        if 6.0 * c < 1.0 {
            t1 + (t2 - t1) * 6.0 * c
        } else if 2.0 * c < 1.0 {
            t2
        } else if 3.0 * c < 2.0 {
            t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0
        } else {
            t1
        }
    }
    let round = |v: f64| -> u8 { v.round_ties_even() as u8 };
    if s == 0.0 {
        let v = round(f64::from(l) * 255.0);
        return [v, v, v];
    }
    let hue = f64::from(h);
    // `:49240-49241`: the low branch is double math, the high one is evaluated
    // in float before widening (`(double)(Luminosity + Saturation - …)`).
    let q = if f64::from(l) < 0.5 {
        f64::from(l) * (1.0 + f64::from(s))
    } else {
        f64::from(l + s - l * s)
    };
    let t = 2.0 * f64::from(l) - q;
    let r = hue2rgb(hue + 1.0 / 3.0, t, q);
    let g = hue2rgb(hue, t, q);
    let b = hue2rgb(hue - 1.0 / 3.0, t, q);
    [round(r * 255.0), round(g * 255.0), round(b * 255.0)]
}

/// `Main.DrawProj_FlailChains`'s per-type chain sheet (`Main.cs:36272-36303`).
fn flail_chain_sheet(kind: u16) -> &'static str {
    match kind {
        25 => "Chain2",
        35 => "Chain6",
        63 => "Chain7",
        154 => "Chain13",
        247 => "Chain19",
        947 => "Chain41",
        948 => "Chain43",
        _ => "Chain3",
    }
}

/// Chain sheet resolver for the `DrawProjDirect` chain arms: `(full uv, w, h)`
/// from the renderer's atlas (`Chain34` &c. live in the static sheet half,
/// not in `Lookups::glow_sheets`).
type ChainSheet<'a> = &'a dyn Fn(&str) -> Option<([f32; 4], f32, f32)>;

fn chain_light(cx: &TeDrawCtx<'_>, p: [f32; 2]) -> [f32; 4] {
    tint(tile_light_bytes(
        cx.style,
        cx.light,
        cx.anim_time,
        (p[0] / 16.0) as i32,
        (p[1] / 16.0) as i32,
    ))
}

/// `Main.DrawProjDirect`'s `mountedCenter` (`Main.cs:28645-28649`): `MountedCenter`
/// plus the mount-52 nudge (`(14 * direction, -10)`).
fn chain_mounted_center(env: &DollProjEnv) -> [f32; 2] {
    let mut mc = env.mounted_center;
    if env.mount_type == 52 {
        mc = add(mc, [14.0 * env.direction as f32, -10.0]);
    }
    mc
}

/// The `Main.cs:29785-29939` group arm sheet (`Chain33` default).
fn chain_group_sheet(kind: u16) -> &'static str {
    match kind {
        383 => "Chain34",
        396 => "Chain35",
        403 => "Chain36",
        404 | 1058 => "Chain37",
        446 => "Extra_3",
        486..=489 => ["Chains_0", "Chains_1", "Chains_2", "Chains_3"][(kind - 486) as usize],
        646..=649 => {
            ["Chains_8", "Chains_9", "Chains_10", "Chains_11"][(kind - 646) as usize]
        }
        652 => "Chains_16",
        _ => "Chain33",
    }
}

/// `Main.DrawProjDirect`'s chain branches (`Main.cs:29785-30346`) — the
/// `else if` ladder that runs before the base sprite. Through `AI_DisplayDoll`
/// these kinds preview at drawLayer 7: Anchor 383 (kind-group arm, `Chain34`,
/// aiStyle 3), Golem Fist 262 (`Chain22`), Chain Knife 273 (`Chain23`),
/// Chain Guillotines 481 (`Chain40`), KO Cannon 271 (`Chain18`) and the
/// remaining `aiStyle == 13` walk (`Chain`). The C# `localAI[1..2]` write-backs
/// for 383/23 start at zero on the per-frame preview dummy and are carried in
/// locals here.
///
/// Deferred (unreachable through `AI_DisplayDoll`): the 646..=649 glow
/// overlay, 446's 4-row crop / 488's `Lighting.AddLight`, and the
/// `aiStyle == 7` hook fallback.
fn push_doll_chains(
    kind: u16,
    ai_style: u8,
    d: &DollProjDraw,
    env: &DollProjEnv,
    cx: &TeDrawCtx<'_>,
    chain_sheet: ChainSheet<'_>,
    out: &mut Vec<LayerSprite>,
) {
    let mounted = chain_mounted_center(env);
    // `Main.cs:29785-29939`: the 372/383/396/… group arm.
    if matches!(
        kind,
        372 | 383 | 396 | 403 | 404 | 1058 | 446 | 486..=489 | 646..=649 | 652
    ) {
        let Some((uv, w, h)) = chain_sheet(chain_group_sheet(kind)) else {
            return;
        };
        let mut center = d.center;
        let offset = match kind {
            383 => 14.0,
            446 => 20.0,
            489 => 10.0,
            487 => 8.0,
            _ => 0.0,
        };
        let mut l1 = 0.0f32;
        let mut l2 = 0.0f32;
        if kind == 383 {
            if d.ai[0] == 0.0 {
                l1 = (-d.velocity[0] + l1) / 2.0;
                l2 = (-d.velocity[1] + l2) / 2.0;
            } else {
                l1 = (d.velocity[0] + l1 * 4.0) / 5.0;
                l2 = (d.velocity[1] + l2 * 4.0) / 5.0;
            }
        }
        if offset != 0.0 {
            let v = rotated([1.0, 0.0], d.rotation - 1.57);
            center = sub(center, mul(v, offset));
            let mut v2 = sub(mounted, center);
            let len = (v2[0] * v2[0] + v2[1] * v2[1]).sqrt();
            v2 = [v2[0] / len, v2[1] / len]; // XNA Normalize: 0/0 -> NaN
            center = sub(center, mul(v2, h / 2.0));
        }
        let mut v21 = sub(mounted, center);
        let mut rot = v21[1].atan2(v21[0]) - 1.57;
        let mut guard = 0;
        while guard < 128 {
            guard += 1;
            let len = (v21[0] * v21[0] + v21[1] * v21[1]).sqrt();
            if !(len >= h + 1.0) {
                break; // `< h + 1`, also stops on the NaN propagation
            }
            let mut dir = [v21[0] / len, v21[1] / len];
            if kind == 383 && len > 12.0 {
                let mut amt = len / 1000.0;
                if amt > 0.4 {
                    amt = 0.4;
                }
                let mut v23 = sub(mounted, center);
                let mut v24 = [l1, l2];
                let l23 = (v23[0] * v23[0] + v23[1] * v23[1]).sqrt();
                v23 = [v23[0] / l23, v23[1] / l23];
                let l24 = (v24[0] * v24[0] + v24[1] * v24[1]).sqrt();
                v24 = [v24[0] / l24, v24[1] / l24];
                dir = [
                    v23[0] * (1.0 - amt) + v24[0] * amt,
                    v23[1] * (1.0 - amt) + v24[1] * amt,
                ];
                rot = dir[1].atan2(dir[0]) - 1.57;
            }
            center = add(center, mul(dir, h));
            v21 = sub(mounted, center);
            let mut color = chain_light(cx, center);
            if kind == 396 {
                let f = (255 - d.alpha).clamp(0, 255) as f32 / 255.0;
                color = [color[0] * f, color[1] * f, color[2] * f, color[3] * f];
            }
            if kind == 446 || (646..=649).contains(&kind) {
                color = tint(doll_preview_color(kind, d, env, cx));
            }
            if kind == 488 {
                color = [1.0, 1.0, 1.0, 1.0];
            }
            out.push(doll_proj_layer(center, rot, 1.0, uv, w, h, color, false));
        }
        return;
    }
    // `Main.cs:29952-29971` aiStyle 7 is not an AI_DisplayDoll preview arm.
    // Shared start for 262/273/481/271: 4 px along `velocity`, signed by ai[0].
    let start_offset = |center: [f32; 2]| -> [f32; 2] {
        let len = (d.velocity[0] * d.velocity[0] + d.velocity[1] * d.velocity[1]).sqrt();
        let num = 4.0 / len;
        if d.ai[0] == 0.0 {
            [center[0] - d.velocity[0] * num, center[1] - d.velocity[1] * num]
        } else {
            [center[0] + d.velocity[0] * num, center[1] + d.velocity[1] * num]
        }
    };
    // `Main.cs:29972-30017` (262), `:30198-30244` (271), `:30019-30078` (273):
    // the fixed-step 12 px link walks (`< 25`, flag-true 273 `< 10`).
    let simple_walk = |sheet_name: &str,
                       target: [f32; 2],
                       min_len: f32,
                       out: &mut Vec<LayerSprite>| {
        let Some((uv, w, h)) = chain_sheet(sheet_name) else {
            return;
        };
        let mut pos = start_offset(d.center);
        let mut dx = target[0] - pos[0];
        let mut dy = target[1] - pos[1];
        let rot = dy.atan2(dx) - 1.57;
        let mut guard = 0;
        while guard < 256 {
            guard += 1;
            let mut len = (dx * dx + dy * dy).sqrt();
            if !(len >= min_len) {
                break;
            }
            len = 12.0 / len;
            dx *= len;
            dy *= len;
            pos[0] += dx;
            pos[1] += dy;
            dx = target[0] - pos[0];
            dy = target[1] - pos[1];
            let color = chain_light(cx, pos);
            out.push(doll_proj_layer(pos, rot, 1.0, uv, w, h, color, false));
        }
    };
    if kind == 262 {
        simple_walk("Chain22", mounted, 25.0, out);
        return;
    }
    if kind == 273 {
        // `flag` is true on the preview: target = player.GetArmPosition(), min 10.
        simple_walk("Chain23", env.arm_position, 10.0, out);
        return;
    }
    if kind == 481 {
        // `Main.cs:30079-30197`: Chain40, 3 links on the doll (`flag`), 0.85
        // spacing, damped by the synthetic player's velocity for long spans.
        let Some((uv, w, h)) = chain_sheet("Chain40") else {
            return;
        };
        let target = env.arm_position;
        let mut origin = start_offset(d.center);
        let mut x7 = target[0] - origin[0];
        let mut y7 = target[1] - origin[1];
        let rot = y7.atan2(x7) - 1.57;
        let num132 = h * 1.5;
        let num133 = 3;
        let mut num134 = 0;
        let mut guard = 0;
        while guard < 128 {
            guard += 1;
            num134 += 1;
            let num135 = 0.85f32;
            let num136 = ((origin[0] - mounted[0]) * (origin[0] - mounted[0])
                + (origin[1] - mounted[1]) * (origin[1] - mounted[1]))
                .sqrt();
            let num137 = num136;
            if num133 > 0 && num134 > num133 {
                break;
            }
            if num133 <= 0 && num136 < num132 {
                break;
            }
            if num136.is_nan() || (x7 == 0.0 && y7 == 0.0) {
                break;
            }
            let num136 = h * num135 / num136;
            x7 *= num136;
            y7 *= num136;
            origin[0] += x7;
            origin[1] += y7;
            x7 = target[0] - origin[0];
            y7 = target[1] - origin[1];
            if num137 > h * 2.0 {
                for n in 0..2 {
                    let mut num138 = 0.75f32;
                    let mut num139 = if n != 0 {
                        env.player_velocity[1].abs()
                    } else {
                        env.player_velocity[0].abs()
                    };
                    if num139 > 10.0 {
                        num139 = 10.0;
                    }
                    num139 /= 10.0;
                    num138 *= num139;
                    num139 = num137 / 80.0;
                    if num139 > 1.0 {
                        num139 = 1.0;
                    }
                    num138 *= num139;
                    if num138 < 0.0 {
                        num138 = 0.0;
                    }
                    if num138.is_nan() {
                        continue;
                    }
                    if n == 0 {
                        if env.player_velocity[0] < 0.0 && d.center[0] < mounted[0] {
                            y7 *= 1.0 - num138;
                        }
                        if env.player_velocity[0] > 0.0 && d.center[0] > mounted[0] {
                            y7 *= 1.0 - num138;
                        }
                    } else {
                        if env.player_velocity[1] < 0.0 && d.center[1] < mounted[1] {
                            x7 *= 1.0 - num138;
                        }
                        if env.player_velocity[1] > 0.0 && d.center[1] > mounted[1] {
                            x7 *= 1.0 - num138;
                        }
                    }
                }
            }
            let color = chain_light(cx, origin);
            out.push(doll_proj_layer(origin, rot, 1.0, uv, w, h, color, false));
        }
        return;
    }
    if kind == 271 {
        simple_walk("Chain18", mounted, 25.0, out);
        return;
    }
    if ai_style != 13 {
        return;
    }
    // `Main.cs:30245-30346`: the remaining aiStyle-13 `TextureAssets.Chain`
    // walk (Harpoon 23 and peers).
    let Some((uv, w, h)) = chain_sheet("Chain") else {
        return;
    };
    let Some(defs) = doll_preview_defaults(kind) else {
        return;
    };
    let mut mounted = mounted;
    let mut pos = [
        d.center[0] - defs.w / 2.0 + 8.0,
        d.center[1] - defs.h / 2.0 + 2.0,
    ];
    let mut vy = d.velocity[1];
    if d.velocity[0] == 0.0 && vy == 0.0 {
        vy = 0.0001;
    }
    let mut num145 = (d.velocity[0] * d.velocity[0] + vy * vy).sqrt();
    num145 = if kind != 23 { 20.0 / num145 } else { 40.0 / num145 };
    if d.ai[0] == 0.0 {
        pos[0] -= d.velocity[0] * num145;
        pos[1] -= d.velocity[1] * num145;
    } else {
        pos[0] += d.velocity[0] * num145;
        pos[1] += d.velocity[1] * num145;
    }
    let mut l1 = 0.0f32;
    let mut l2 = 0.0f32;
    if kind == 23 {
        if d.ai[0] == 0.0 {
            l1 = (-d.velocity[0] + l1) / 2.0;
            l2 = (-d.velocity[1] + l2) / 2.0;
        } else {
            l1 = (d.velocity[0] + l1 * 4.0) / 5.0;
            l2 = (d.velocity[1] + l2 * 4.0) / 5.0;
        }
        let mut v32 = sub(pos, mounted);
        let l = (v32[0] * v32[0] + v32[1] * v32[1]).sqrt();
        if l > 20.0 {
            v32 = [v32[0] / l * 20.0, v32[1] / l * 20.0];
            mounted = add(mounted, v32);
        }
        let mut dx = mounted[0] - pos[0];
        let mut dy = mounted[1] - pos[1];
        let l2 = (dx * dx + dy * dy).sqrt();
        let f = 12.0 / l2;
        dx *= f;
        dy *= f;
        pos[0] -= dx / 2.0;
        pos[1] -= dy / 2.0;
    }
    let mut dx = mounted[0] - pos[0];
    let mut dy = mounted[1] - pos[1];
    let mut rot = dy.atan2(dx) - 1.57;
    let mut guard = 0;
    while guard < 256 {
        guard += 1;
        let mut len = (dx * dx + dy * dy).sqrt();
        if !(len >= 25.0) {
            break;
        }
        let num148 = len;
        len = 12.0 / len;
        dx *= len;
        dy *= len;
        pos[0] += dx;
        pos[1] += dy;
        dx = mounted[0] - pos[0];
        dy = mounted[1] - pos[1];
        if kind == 23 && num148 > 12.0 {
            let mut num149 = num148 / 1000.0;
            if num149 > 0.5 {
                num149 = 0.5;
            }
            let v33 = sub(mounted, pos);
            let l33 = (v33[0] * v33[0] + v33[1] * v33[1]).sqrt();
            let mut v34 = [l1, l2];
            let l34 = (v34[0] * v34[0] + v34[1] * v34[1]).sqrt();
            v34 = [v34[0] / l34 * l33, v34[1] / l34 * l33];
            dx = v33[0] * (1.0 - num149) + v34[0] * num149;
            dy = v33[1] * (1.0 - num149) + v34[1] * num149;
            rot = dy.atan2(dx) - 1.57;
        }
        let color = chain_light(cx, pos);
        out.push(doll_proj_layer(pos, rot, 1.0, uv, w, h, color, false));
    }
}

/// The preview projectile's `DrawProjDirect` passes for the drawLayer 7/8
/// override path (`DrawHeldProj`, `PlayerDrawLayers.cs:4345-4357` calls
/// `DrawProjDirect`, twice for 595/735/927): the aiStyle-13 chains
/// (`Main.cs:29785-30346`, C0467), the flail chains (aiStyle 15,
/// `Main.cs:30348-30350`), the special glow/hue/ring family
/// (`Main.cs:32891-33011`: 439 GlowMask[35], 714 Item[3930] + hue, 615
/// GlowMask[192], 630 GlowMask[200], 633 four rings), and the base sprite.
/// `num280` is 1 for the doll (no shroomite stealth / vortex).
fn doll_proj_passes(
    kind: u16,
    ai_style: u8,
    d: &DollProjDraw,
    env: &DollProjEnv,
    cx: &TeDrawCtx<'_>,
    chain_sheet: ChainSheet<'_>,
) -> Vec<LayerSprite> {
    let color = doll_preview_color(kind, d, env, cx);
    let flip = d.sprite_direction == -1;
    let Some((uv, fw, fh)) = cx.lookups.proj_frame(kind, d.frame.max(0) as u32) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if ai_style != 15 {
        push_doll_chains(kind, ai_style, d, env, cx, chain_sheet, &mut out);
    }
    // aiStyle 15: `DrawProj_FlailChains` (`Main.cs:30348-30350, 36266-36355`).
    if ai_style == 15 {
        if let Some((cuv, cw, ch)) = cx.lookups.glow_frame_uv(flail_chain_sheet(kind)) {
            let arm = env.arm_position;
            let (dx, dy) = (arm[0] - d.center[0], arm[1] - d.center[1]);
            let dist = (dx * dx + dy * dy).sqrt();
            // A07-0239 / `Main.cs:36306-36312`: `v = arm.MoveTowards(center, 4f)
            // - center` is ZERO within 4 px, yet the loop still draws one link
            // (`num4 = v.Length() + H/2`), rotated `ToRotation(0) + PI/2`.
            let vector = if dist > 4.0 { [dx / dist, dy / dist] } else { [0.0, 0.0] };
            if ch > 0.0 {
                let rotation = vector[1].atan2(vector[0]) + std::f32::consts::FRAC_PI_2;
                let mut num4 = (dist - 4.0).max(0.0) + ch / 2.0;
                let mut center = d.center;
                let mut num5 = 0u32;
                let mut guard = 0;
                while num4 > 0.0 && guard < 128 {
                    let mut l = tile_light_bytes(
                        cx.style,
                        cx.light,
                        cx.anim_time,
                        (center[0] / 16.0) as i32,
                        (center[1] / 16.0) as i32,
                    );
                    let mut sheet = cuv;
                    if kind == 948 {
                        // `Main.cs:36321-36348`: the Chain Guillotines link
                        // ramp — links 0-3 white Chain43, 4-5 Chain42 with a
                        // 140 floor per channel, 6+ Chain41 on plain light.
                        if num5 >= 6 {
                            if let Some((uv41, _, _)) =
                                cx.lookups.glow_frame_uv("Chain41")
                            {
                                sheet = uv41;
                            }
                        } else if num5 >= 4 {
                            if let Some((uv42, _, _)) =
                                cx.lookups.glow_frame_uv("Chain42")
                            {
                                sheet = uv42;
                            }
                            l[0] = l[0].max(140);
                            l[1] = l[1].max(140);
                            l[2] = l[2].max(140);
                        } else {
                            l = [255, 255, 255, 255];
                        }
                        num5 += 1;
                    }
                    out.push(doll_proj_layer(
                        center, rotation, 1.0, sheet, cw, ch, tint(l), false,
                    ));
                    center = add(center, mul(vector, ch));
                    num4 -= ch;
                    guard += 1;
                }
            }
        }
    }
    // A07-0238 / `Main.cs:28650-28764`: the aiStyle-99 yo-yo string, from the
    // doll's `MountedCenter` (+ mount-52 nudge + `ApplyItemPositionOffsetFromMount`,
    // `gfxOffY` 0) to the previewed projectile (`position = center - box/2`,
    // velocity zero on the dummy). `player.stringColor` stays 0 on the doll
    // (`TEDisplayDoll` never assigns it), so the string is plain white.
    if ai_style == 99 && d.ai[0] != -2.0 {
        if let (Some(line), Some(defs)) = (cx.lookups.fishing_line, doll_preview_defaults(kind)) {
            let mut hand = env.mounted_center;
            if env.mount_type == 52 {
                hand = add(hand, [14.0 * env.direction as f32, -10.0]);
            }
            let hand = item_position_offset_from_mount(env, hand);
            let atlas = cx.lookups.atlas_size;
            for seg in crate::yoyo_string::string_segments(
                (hand[0], hand[1]),
                (d.center[0] - defs.w * 0.5, d.center[1] - defs.h * 0.5),
                defs.w,
                defs.h,
                (0.0, 0.0),
            ) {
                let len = seg.len as i32;
                let uv = crate::assets::uv_rect(
                    &line,
                    atlas,
                    0,
                    0,
                    crate::yoyo_string::FISHING_LINE_WIDTH as u32,
                    len.max(0) as u32,
                );
                let lb = tile_light_bytes(
                    cx.style,
                    cx.light,
                    cx.anim_time,
                    (seg.x / 16.0) as i32,
                    (seg.y / 16.0) as i32,
                );
                let color = crate::yoyo_string::segment_color(
                    0,
                    [0.0; 3],
                    [0.0; 3],
                    [
                        lb[0] as f32 / 255.0,
                        lb[1] as f32 / 255.0,
                        lb[2] as f32 / 255.0,
                    ],
                );
                // `Main.cs:28758`: anchor `pos + (W/2, H/2) - (6, 0)` with
                // origin `(W/2, 0)`; for W = 12 that is `(seg.x, seg.y + 6)`.
                let (c, s) = (seg.rot.cos(), seg.rot.sin());
                let ox = crate::yoyo_string::FISHING_LINE_WIDTH * 0.5;
                out.push(LayerSprite {
                    part: PlayerPart::HeldProj,
                    pos: [
                        seg.x - ox * c,
                        seg.y + crate::yoyo_string::line_y_offset() - ox * s,
                    ],
                    size: [crate::yoyo_string::FISHING_LINE_WIDTH, len as f32],
                    uv,
                    color,
                    rotation: seg.rot,
                    dye: 0,
                });
            }
        }
    }
    // The base sprite: 714 swaps the texture to Item[3930] (`Main.cs:32949-32954`);
    // every other kind takes the A07-0111 flag per-type origin/rotation/flip/texture.
    let pose = doll_proj_pose(kind, ai_style, d, env, cx.lookups, (uv, fw, fh));
    let (suv, sw, sh, sorigin, srot, sflip, scenter) = if kind == 714 {
        let (suv, sw, sh) = match cx.lookups.item_icon(3930) {
            Some((iuv, iw, ih)) => (iuv, iw, fh.min(ih)),
            None => (pose.uv, pose.fw, pose.fh),
        };
        (suv, sw, sh, [sw * 0.5, sh * 0.5], pose.rotation, pose.flip, pose.center)
    } else {
        (
            pose.uv, pose.fw, pose.fh, pose.origin, pose.rotation, pose.flip, pose.center,
        )
    };
    out.push(doll_proj_layer_at(
        scenter, srot, d.scale, sorigin, suv, sw, sh, tint(color), sflip,
    ));
    match kind {
        // `Main.cs:32956-32959`: GlowMask[35] transparent glow overlay; the
        // source row is `y16 = num279 * proj.frame` (`:32923-32924`), i.e. the
        // SAME frame row as the base sprite (A07-0240).
        439 => {
            let sy = (d.frame.max(0) as f32 * fh) as i32;
            if let Some(guv) = cx.lookups.glow_uv("Glow_35", 0, sy, fw as u32, fh as u32) {
                out.push(doll_proj_layer(
                    d.center, d.rotation, d.scale, guv, fw, fh,
                    tint([255, 255, 255, 0]), flip,
                ));
            }
        }
        // `Main.cs:32960-32966`: the Spider Staff's hue overlay (A = 120).
        714 => {
            let h = hsl_to_rgb(d.ai[0] / 90.0 % 1.0, 1.0, 0.5);
            out.push(doll_proj_layer(
                d.center, d.rotation, d.scale, uv, fw, fh,
                tint([h[0], h[1], h[2], 120]), flip,
            ));
        }
        // `Main.cs:32967-32970`: GlowMask[192] (alpha 127), same `y16` frame row.
        615 => {
            let sy = (d.frame.max(0) as f32 * fh) as i32;
            if let Some(guv) = cx.lookups.glow_uv("Glow_192", 0, sy, fw as u32, fh as u32) {
                out.push(doll_proj_layer(
                    d.center, d.rotation, d.scale, guv, fw, fh,
                    tint([255, 255, 255, 127]), flip,
                ));
            }
        }
        // `Main.cs:32971-32980`: GlowMask[200] (alpha 127) at the same `y16`
        // frame row (630 is a 1-row sheet, so `frame == 0`); the Extra[65]
        // ring needs `localAI[0] > 0` (0 on the unticked dummy).
        630 => {
            let sy = (d.frame.max(0) as f32 * fh) as i32;
            if let Some(guv) = cx.lookups.glow_uv("Glow_200", 0, sy, fw as u32, fh as u32) {
                out.push(doll_proj_layer(
                    d.center, d.rotation, d.scale, guv, fw, fh,
                    tint([255, 255, 255, 127]), flip,
                ));
            }
        }
        // `Main.cs:32999-33010`: the Last Prism's four orbiting copies
        // (`ai[0] = 0` on the dummy -> radius `cos(0) * 2 + 2 = 4`).
        633 => {
            let r = 4.0f32;
            let c = [
                color[0] as f32 / 255.0 * 0.03,
                color[1] as f32 / 255.0 * 0.03,
                color[2] as f32 / 255.0 * 0.03,
                0.0,
            ];
            for k in 0..4 {
                let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                let center = [
                    d.center[0] - ang.sin() * r,
                    d.center[1] + ang.cos() * r,
                ];
                out.push(doll_proj_layer(
                    center, d.rotation, d.scale, uv, fw, fh, c, flip,
                ));
            }
        }
        _ => {}
    }
    // `PlayerDrawLayers.cs:4353-4357`: `DrawHeldProj` calls `DrawProjDirect`
    // a second time for 595/735/927.
    if matches!(kind, 595 | 735 | 927) {
        let first: Vec<LayerSprite> = out.clone();
        out.extend(first);
    }
    out
}

/// The display-doll / hat-rack player draws (`DrawEntities_DisplayDolls` /
/// `DrawEntities_HatRacks`, `TileDrawing.cs:8185-8209`): each entity builds a
/// synthetic [`Player`] from its TE payload + the pose decision, and the
/// shared `LegacyPlayerRenderer` port (`entities::player_draw_layers`)
/// produces the layer list. `Player::spawn` is the port's cheap stock ctor;
/// the doll overrides every field the draw reads.
///
/// The hat rack's `invis = true` (`TEHatRack.cs:180/192`) is exempt from
/// `Player.ShouldNotDraw` (`Player.cs:4006-4015`, `isDisplayDollOrInanimate`);
/// the transparent body/head comes from the `isHatRackDoll` colour overrides
/// (`PlayerDrawSet.cs:901-909`), reproduced by keeping only the helmet layer.
pub(crate) fn doll_layers(cx: &TeDrawCtx<'_>) -> Vec<LayerSprite> {
    let (x0, x1, y0, y1) = view_range(cx.camera, cx.zoom, cx.screen);
    let (layers, _proj) =
        doll_layers_at(None, cx, &collect_te_points(cx.world, x0, x1, y0, y1));
    layers
}

/// The doll/hat player layers plus the display dolls' held-projectile preview
/// quads (`TEDisplayDoll.cs:462-493`). With `r = Some` the doll pair comes
/// from [`cached_doll_assets`] (memoized; drawn from the C#-style preloaded
/// `Players[10/11, part]` tables); `None` (the pure `doll_layers`/`plan_frame`
/// seam, tests) keeps the base `cx.player_assets` set.
fn doll_layers_at(
    r: Option<&SpriteRenderer>,
    cx: &TeDrawCtx<'_>,
    points: &[(TeKind, i32, i32)],
) -> (Vec<LayerSprite>, Vec<(usize, TeQuad)>) {
    let to_screen = |p: Vec2| {
        [
            (p.x - cx.camera.x) * cx.zoom + cx.screen.x * 0.5,
            (p.y - cx.camera.y) * cx.zoom + cx.screen.y * 0.5,
        ]
    };
    let mut out = Vec::with_capacity(points.len() * 4);
    let mut quads: Vec<(usize, TeQuad)> = Vec::new();
    let mut base: Option<Player> = None;
    // `TEDisplayDoll.cs:118-121`: the doll's synthetic player is `skinVariant
    // = 10` (mannequin) / 11 (womannequin, `Male = false` -> AltGenderReference),
    // read from the preloaded sheet tables and memoized once per atlas
    // (AUDIT-5 C0092/C0093), not rebuilt every frame.
    let doll_assets: Option<Arc<(PlayerAssets, PlayerAssets)>> = r
        .filter(|_| points.iter().any(|p| p.0 == TeKind::DisplayDoll))
        .map(|r| {
            cached_doll_assets(cx.lookups, cx.player_assets).unwrap_or_else(|| {
                Arc::new((
                    doll_player_assets(r, cx.player_assets, 15, 10),
                    doll_player_assets(r, cx.player_assets, 15, 11),
                ))
            })
        });
    // `TileDrawing.cs:443-444`: two separate passes — every hat rack before
    // every display doll (a doll's sprite always covers an overlapping rack).
    for pass in [TeKind::HatRack, TeKind::DisplayDoll] {
    for &(kind, ax, ay) in points.iter().filter(|p| p.0 == pass) {
        let Some(tile) = cx.world.tile(ax, ay) else {
            continue;
        };
        let Some(entity) = cx.world.tile_entities.get_at(ax as i16, ay as i16) else {
            continue;
        };
        match (kind, &entity.data) {
            // `TEDisplayDoll.cs:339-495`.
            (
                TeKind::DisplayDoll,
                TeData::DisplayDoll {
                    equip,
                    dye,
                    misc,
                    pose,
                },
            ) => {
                let misc_def = misc
                    .as_ref()
                    .filter(|i| !i.is_air())
                    .and_then(|i| crate::registry::get(i.kind));
                // `TEDisplayDoll.cs:378-383`: the mount comes from `_equip[8]`
                // (`result.equip`'s ninth slot), NOT the held `_misc[0]`.
                let mount = display_doll_mount(equip);
                let use_style = misc_def.map(|d| d.use_style);
                let base = base.get_or_insert_with(|| Player::spawn(cx.world));
                // `TEDisplayDoll.cs:379-389`: mount/dismount BEFORE the pose
                // and position, so `width`/`height` are the grown hitbox
                // (`Mount.cs:6244-6277`) and the mount sprite draws.
                if mount == -1 {
                    if base.mount.is_active() {
                        base.dismount(cx.world, true);
                    }
                } else if !base.mount.is_active() || base.mount.kind() != mount {
                    base.set_mount(mount, false);
                }
                let doll = display_doll_draw(
                    *pose,
                    tile.frame_x,
                    mount,
                    use_style,
                    base.width,
                    base.height,
                    ax,
                    ay,
                );
                let armor = [
                    slot_kind(&equip[0]),
                    slot_kind(&equip[1]),
                    slot_kind(&equip[2]),
                ];
                // `:458-490`'s `AnimatePlayerAndGetItemFrame(..., item)`: the
                // misc item rides the held layer at the use fraction (0 for
                // the non-use poses — only a `holdStyle` item shows then).
                let held = misc.as_ref().filter(|i| !i.is_air()).map(|i| {
                    let frac = if doll.item_animation_max > 0 {
                        doll.item_animation as f32 / doll.item_animation_max as f32
                    } else {
                        0.0
                    };
                    (i.kind, frac, i.prefix as u16)
                });
                // `TEDisplayDoll.cs:364` -> `Player.DisplayDollUpdate`
                // (`Player.cs:36061-36067`) -> `UpdateMiscCounter`
                // (`Player.cs:29538-29545`): the doll player's 0..299 counter
                // advances once per non-paused draw (the spawn default stayed
                // 0, freezing `CalculateFrameFromMiscCounter`).
                base.misc_counter = ((cx.anim_time.max(0.0) * 60.0) as u32) % 300;
                p_reset_doll(base, &doll, misc.as_ref(), equip, dye, cx.world);
                // `TEDisplayDoll.cs:495-496`: the anchor tile's Glow coating and
                // paint. `isFullbright` forces the doll's light samples to
                // White (`PlayerDrawSet.cs:915-928`); `skinDyePacked` reruns the
                // skin layers through the tile-paint pass (`DYE_TILE_PAINT |
                // paint`, `PlayerDrawHelper.cs:53-57`).
                base.is_fullbright = tile.fullbright_block();
                base.skin_dye_packed = if tile.paint() != 0 {
                    tr_render::sprite::DYE_TILE_PAINT | u32::from(tile.paint())
                } else {
                    0
                };
                let assets: &PlayerAssets = match doll_assets.as_deref() {
                    Some((male, female)) => if doll.male { male } else { female },
                    None => cx.player_assets,
                };
                // `TEDisplayDoll.cs:462-493`: a held item with `shoot > 0` also
                // draws that weapon's projectile, posed by `AI_DisplayDoll`.
                // The preview is resolved BEFORE the layer assembly: its
                // `OverrideHeldProjectile` slot (`:487`) routes a drawLayer 7/8
                // preview into the player layers, while a drawLayer <= 3
                // preview draws directly BEFORE `DrawPlayer` (`:489-492`).
                let shoot = misc_def.and_then(|d| d.projectile).unwrap_or(0);
                let preview: Option<(DollProjDraw, DollProjEnv, u8)> = if shoot > 0 {
                    let defaults = doll_preview_defaults(shoot);
                    // `:468-483`: the draw key falls back to the item's own
                    // `useStyle`; only a pose row in that ladder previews.
                    let key = match display_doll_draw_use_style(shoot) {
                        k if k > -1 => k as u8,
                        _ => use_style.unwrap_or(0),
                    };
                    let (mcx, mcy) = base.mounted_center();
                    let (ccx, ccy) = base.center();
                    let (bcx, bcy) = base.bottom();
                    let mut env = DollProjEnv {
                        direction: doll.direction,
                        mounted_center: [mcx, mcy],
                        center: [ccx, ccy],
                        bottom: [bcx, bcy],
                        // `Projectile.cs:23327` — `Center =
                        // doll.GetArmPosition() + ...`; resolved below by
                        // [`doll_arm_position`] (`Player.cs:51298-51318`).
                        arm_position: [mcx, mcy],
                        hand_position: None,
                        body_frame_row: base.body_frame,
                        grav_dir: 1.0,
                        misc_counter: base.misc_counter,
                        // `Player.cs:4220` `mount.PlayerOffset / 2 + 4` in
                        // `RotatedRelativePoint`: the live mount's per-frame
                        // `PlayerOffset` (0 when unmounted).
                        mount_player_offset: if base.mount.is_active() {
                            base.mount.player_offset()
                        } else {
                            0
                        },
                        sitting: doll.sitting,
                        seat_y_offset: base.seat_y_offset,
                        width: base.width,
                        base_height: base.base_height(),
                        mount_type: if base.mount.is_active() { mount } else { -1 },
                        mount_player_offset_hitbox: if base.mount.is_active() {
                            base.mount.player_offset_hitbox()
                        } else {
                            0
                        },
                        use_style: use_style.unwrap_or(0),
                        hold_style: misc_def.map_or(0, |d| d.hold_style),
                        item_type: slot_kind(misc) as i32,
                        item_animation: doll.item_animation,
                        player_velocity: [base.vx, base.vy],
                    };
                    // `Player.GetArmPosition` (`Player.cs:51298-51318`): the
                    // flail's anchor is the on-hand point, not MountedCenter.
                    let hand = doll_hand_position(&env);
                    env.arm_position = doll_arm_position(&env);
                    // `Player.HandPosition` (`Player.cs:4176-4190`): a mount's
                    // `HandPosition` delegate wins; the five NoPosition mounts
                    // (Wolf 52, Velociraptor 54, Rat 55, Bat 56, Pixie 61 —
                    // `Mount.cs:2254/2318/2370/2425/2488`) return null, so
                    // `item_display` keeps MountedCenter + spin
                    // (`Projectile.cs:22697-22702`).
                    env.hand_position = if matches!(mount, 52 | 54 | 55 | 56 | 61) {
                        None
                    } else {
                        Some(hand)
                    };
                    let weapon_scale = misc.as_ref().map_or_else(
                        || 1.0,
                        |i| {
                            crate::prefix::prefixed_stats(i.kind as u16, i.prefix as u16)
                                .map_or_else(
                                    || crate::registry::get(i.kind).map_or(1.0, |d| d.scale),
                                    |s| s.scale,
                                )
                        },
                    );
                    // `Item.Prefix` (`Item.cs:571-579`) mutates the doll's live
                    // item instance, so `shootSpeed` is the PREFIXED stat
                    // (`shtspd` multiplier) like the scale above.
                    let wspeed = misc.as_ref().map_or_else(
                        || 0.0,
                        |i| {
                            crate::prefix::prefixed_stats(i.kind as u16, i.prefix as u16)
                                .map_or_else(
                                    || misc_def.map_or(0.0, |d| d.shoot_speed),
                                    |s| s.shoot_speed,
                                )
                        },
                    );
                    defaults.and_then(|defaults| {
                        // `TEDisplayDoll.cs:478` (A07-0243): the raw `_pose`
                        // byte drives the preview pose, not the normalized body
                        // pose.
                        let up = doll_preview_pose(key, doll.pose_byte)?;
                        let d =
                            ai_display_doll(shoot, &defaults, &env, up, wspeed, weapon_scale)?;
                        Some((d, env, defaults.ai_style))
                    })
                } else {
                    None
                };
                let mut layers = player_draw_layers(
                    assets,
                    cx.lookups,
                    base,
                    held,
                    armor,
                    cx.light,
                    cx.style,
                    cx.anim_time,
                    cx.local_misc_counter,
                    cx.mouse_text_color,
                    cx.world,
                    // Display doll: no liquid context; `[0,0,0,0]` =
                    // `Color.Transparent` (A07-0214).
                    [0, 0, 0, 0],
                );
                if let Some((d, env, ai_style)) = preview {
                    if d.draw_layer <= 3 {
                        if let Some((uv, fw, fh)) =
                            cx.lookups.proj_frame(shoot, d.frame.max(0) as u32)
                        {
                            // `Main.DrawProjDirect` (`Main.cs:30352-30360`):
                            // light at the projectile centre (or mounted
                            // centre for `usesOwnerLight`), `GetAlpha`'s
                            // `(255 - alpha) / 255` rgb fade and alpha byte.
                            let color = doll_preview_color(shoot, &d, &env, cx);
                            // A07-0111: the same `flag == true` per-type
                            // origin/rotation/flip/texture as `doll_proj_passes`.
                            let pose = doll_proj_pose(
                                shoot, ai_style, &d, &env, cx.lookups, (uv, fw, fh),
                            );
                            let mut qv = Vec::new();
                            push_centered(
                                &mut qv,
                                &to_screen,
                                pose.center,
                                pose.origin,
                                d.scale,
                                cx.zoom,
                                pose.uv,
                                [pose.fw, pose.fh],
                                color,
                                pose.flip,
                            );
                            // The fx instance rotates about its
                            // TOP-LEFT, so a rotated preview
                            // re-anchors the top-left by
                            // `-R(rot) * origin` (the
                            // `push_fx_sprite_origin_rot`
                            // convention).
                            if let Some(q) = qv.last_mut() {
                                if pose.rotation != 0.0 {
                                    let anchor = to_screen(Vec2::new(
                                        pose.center[0],
                                        pose.center[1],
                                    ));
                                    let (c, s) =
                                        (pose.rotation.cos(), pose.rotation.sin());
                                    let ox = pose.origin[0] * d.scale * cx.zoom;
                                    let oy = pose.origin[1] * d.scale * cx.zoom;
                                    q.pos = [
                                        anchor[0] - (ox * c - oy * s),
                                        anchor[1] - (ox * s + oy * c),
                                    ];
                                    q.rotation = pose.rotation;
                                }
                            }
                            // `TEDisplayDoll.cs:491`: the preview draws right
                            // before THIS doll's `DrawPlayer` (`:498`), so it is
                            // anchored at the current `out.len()` layer
                            // boundary (hat racks + earlier dolls already in).
                            if let Some(q) = qv.pop() {
                                quads.push((out.len(), q));
                            }
                        }
                    } else if matches!(d.draw_layer, 7 | 8) {
                        // `TEDisplayDoll.cs:485-493`: `OverrideHeldProjectile`
                        // -> `PlayerDrawSet.SelectedDrawnProjectile`
                        // (`PlayerDrawSet.cs:274-277`) -> the layer-7
                        // (`DrawPlayer_27_HeldItem`, `PlayerDrawLayers.cs:3154`)
                        // or layer-8 (`DrawPlayer_31_ProjectileOverArm`, `:3891`)
                        // insertion point, rendered by `DrawHeldProj`
                        // (`PlayerDrawLayers.cs:4318-4325`).
                        let chain_lookup = |name: &str| -> Option<([f32; 4], f32, f32)> {
                            let r = r?;
                            let uv = *r.sheets.get(name)?;
                            Some((
                                uv,
                                ((uv[2] - uv[0]) * r.atlas_size.0 as f32).round(),
                                ((uv[3] - uv[1]) * r.atlas_size.1 as f32).round(),
                            ))
                        };
                        let proj_layers =
                            doll_proj_passes(shoot, ai_style, &d, &env, cx, &chain_lookup);
                        let idx = if d.draw_layer == 7 {
                            layers
                                .iter()
                                .position(|l| l.part == PlayerPart::HeldItem)
                                .unwrap_or(layers.len())
                        } else {
                            layers
                                .iter()
                                .rposition(|l| l.part == PlayerPart::HeldItem)
                                .map_or(layers.len(), |i| i + 1)
                        };
                        layers.splice(idx..idx, proj_layers);
                    }
                }
                out.extend(layers);
            }
            // `TEHatRack.cs:165-201`.
            (TeKind::HatRack, TeData::HatRack(items, dyes)) => {
                let hat = hat_rack_draw(tile.frame_x, 20.0, 42.0, ax, ay);
                let positions = [
                    (hat.hat0_pos, hat.direction, false),
                    (hat.hat1_pos, -hat.direction, hat.hat1_skip_animating),
                ];
                for (i, (slot, (pos, direction, skip))) in
                    items.iter().zip(positions).enumerate()
                {
                    if slot.as_ref().is_none_or(|i| i.is_air()) {
                        continue;
                    }
                    let base = base.get_or_insert_with(|| Player::spawn(cx.world));
                    p_reset_hat(base, pos, direction, skip);
                    // `TEHatRack.cs:176-181/189-194`: `dye[0] = _dyes[i]` then
                    // `UpdateDyes()` — the hat layer takes `cHead`.
                    base.dye_slots[0] = slot_kind(&dyes[i]);
                    base.update_dye_cache();
                    let layers = player_draw_layers(
                        cx.player_assets,
                        cx.lookups,
                        base,
                        None,
                        [slot_kind(slot), 0, 0],
                        cx.light,
                        cx.style,
                        cx.anim_time,
                        cx.local_misc_counter,
                        cx.mouse_text_color,
                        cx.world,
                        // Display rack: no liquid context; `[0,0,0,0]` =
                        // `Color.Transparent` (A07-0214).
                        [0, 0, 0, 0],
                    );
                    // `player.invis`: keep only the hat (see the fn doc).
                    out.extend(layers.into_iter().filter(|l| l.part == PlayerPart::Helmet));
                }
            }
            _ => {}
        }
    }
    }
    (out, quads)
}

/// `TEDisplayDoll.Draw`'s held-item light pass (`TEDisplayDoll.cs:458-460` ->
/// `Player.ItemCheck_EmitHeldItemLight`, `Player.cs:50429-50889`), AUDIT-5
/// C0468. For every display doll in the view this rebuilds the same synthetic
/// `Player` state [`doll_layers_at`] feeds the draw (`p_reset_doll` /
/// `update_frames`, mount, pose) and runs the ported RNG-free light emitter
/// (`player_lights::held_item_lights`) for the doll's `_misc[0]` item and its
/// held-frame width. Returns `(tile_x, tile_y, rgb)` entries for the caller's
/// `EntityLights` feed (the `app/frame/draw.rs` call is the cross-file
/// wiring step: `for (x, y, rgb) in doll_held_lights(&cx, zones, &params) {
/// self.entity_lights.add(x, y, rgb); }`).
pub(crate) fn doll_held_lights(
    cx: &TeDrawCtx<'_>,
    zones: tr_core::scene::Zones,
    params: &tr_core::lighting::LightParams,
) -> Vec<(i32, i32, [f32; 3])> {
    let (x0, x1, y0, y1) = view_range(cx.camera, cx.zoom, cx.screen);
    let points = collect_te_points(cx.world, x0, x1, y0, y1);
    let mut out = Vec::new();
    let mut base: Option<Player> = None;
    for &(_, ax, ay) in points.iter().filter(|p| p.0 == TeKind::DisplayDoll) {
        let Some(tile) = cx.world.tile(ax, ay) else {
            continue;
        };
        let Some(entity) = cx.world.tile_entities.get_at(ax as i16, ay as i16) else {
            continue;
        };
        let TeData::DisplayDoll { equip, dye, misc, pose } = &entity.data else {
            continue;
        };
        let misc_def = misc
            .as_ref()
            .filter(|i| !i.is_air())
            .and_then(|i| crate::registry::get(i.kind));
        let mount = display_doll_mount(equip);
        let use_style = misc_def.map(|d| d.use_style);
        let base = base.get_or_insert_with(|| Player::spawn(cx.world));
        if mount == -1 {
            if base.mount.is_active() {
                base.dismount(cx.world, true);
            }
        } else if !base.mount.is_active() || base.mount.kind() != mount {
            base.set_mount(mount, false);
        }
        let doll = display_doll_draw(
            *pose,
            tile.frame_x,
            mount,
            use_style,
            base.width,
            base.height,
            ax,
            ay,
        );
        base.misc_counter = ((cx.anim_time.max(0.0) * 60.0) as u32) % 300;
        p_reset_doll(base, &doll, misc.as_ref(), equip, dye, cx.world);
        // `TEDisplayDoll.cs:458-459`: `lastVisualizedSelectedItem = item;
        // ItemCheck_EmitHeldItemLight(item);`
        let held_kind = slot_kind(misc);
        let frame_w = cx
            .lookups
            .item_icon(held_kind)
            .map_or(0.0, |(_, w, _)| w);
        out.extend(crate::player_lights::held_item_lights(
            base, held_kind, frame_w, zones, cx.world, params,
        ));
    }
    out
}

/// The live seam: `app/frame/draw.rs` calls this right after `draw_tiles`.
///
/// Both halves are pushed into the per-frame `fx` range: the port fuses the
/// tile pass (and the players/NPCs) into the retained G6 `world` range, so a
/// `world` push here would ACCUMULATE the doll layers on every cache-hit
/// frame and invert their z-order. `fx` is cleared by `begin_frame` each
/// frame and draws after `world`, matching the C# order relative to the
/// tiles (the dolls then sit above the port's fused player pass — recorded
/// deviation in ANALYSIS "The TE furniture draw").
pub(crate) fn draw(r: &mut SpriteRenderer, cx: &TeDrawCtx<'_>) {
    let frame = plan_frame_with(Some(&*r), cx);
    for q in frame.icons {
        r.push_fx_sprite_rot(q.pos, q.size, q.uv, q.color, q.rotation);
    }
    // `TileDrawing.cs:443-444`: every hat rack first, then each display doll
    // on its own. For one doll the C# emits its held-projectile preview
    // (`TEDisplayDoll.cs:491` `DrawProjDirect`) right before that doll's own
    // `DrawPlayer` layers (`:498`) — never all previews before all bodies:
    // the `fx` stream is hats, A.proj, A.body, B.proj, B.body.
    let mut start = 0usize;
    for (at, q) in frame.proj {
        let at = at.min(frame.dolls.len());
        if at > start {
            push_layers_fx(r, &frame.dolls[start..at], cx.camera, cx.zoom, cx.screen);
            start = at;
        }
        r.push_fx_sprite_rot(q.pos, q.size, q.uv, q.color, q.rotation);
    }
    if start < frame.dolls.len() {
        push_layers_fx(r, &frame.dolls[start..], cx.camera, cx.zoom, cx.screen);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // -- Part1 anchors -------------------------------------------------------

    #[test]
    fn item_frame_anchor_steps_off_the_36_grid() {
        // TileDrawing.cs:4186-4196: the bottom-right cell (18, 18) steps
        // left AND up; the top-left stays.
        assert_eq!(te_anchor(395, 10, 20, 0, 0), Some((TeKind::ItemFrame, 10, 20)));
        assert_eq!(te_anchor(395, 11, 20, 18, 0), Some((TeKind::ItemFrame, 10, 20)));
        assert_eq!(te_anchor(395, 10, 21, 0, 18), Some((TeKind::ItemFrame, 10, 20)));
        assert_eq!(te_anchor(395, 11, 21, 18, 18), Some((TeKind::ItemFrame, 10, 20)));
        // Style columns: frameX 36 is still % 36 == 0.
        assert_eq!(te_anchor(395, 12, 20, 36, 0), Some((TeKind::ItemFrame, 12, 20)));
    }

    #[test]
    fn platter_anchor_is_the_cell_itself() {
        // TileDrawing.cs:4226-4237: no frame step at all.
        assert_eq!(te_anchor(520, 7, 9, 18, 0), Some((TeKind::FoodPlatter, 7, 9)));
    }

    #[test]
    fn rack_anchor_uses_the_54_grid() {
        // TileDrawing.cs:4241-4242: frameX % 54 / 18, frameY % 54 / 18.
        assert_eq!(te_anchor(471, 12, 22, 36, 36), Some((TeKind::WeaponsRack, 10, 20)));
        assert_eq!(te_anchor(471, 10, 20, 0, 0), Some((TeKind::WeaponsRack, 10, 20)));
        // frameX 54 wraps the modulo — the next style's top-left.
        assert_eq!(te_anchor(471, 13, 20, 54, 0), Some((TeKind::WeaponsRack, 13, 20)));
    }

    #[test]
    fn doll_anchor_is_36_by_54() {
        // TileDrawing.cs:4255-4256: X % 36 / 18, Y % 54 / 18.
        assert_eq!(te_anchor(470, 11, 22, 18, 36), Some((TeKind::DisplayDoll, 10, 20)));
        // The womannequin column (frameX 72) wraps % 36 to 0.
        assert_eq!(te_anchor(470, 12, 20, 72, 0), Some((TeKind::DisplayDoll, 12, 20)));
    }

    #[test]
    fn hat_rack_anchor_is_54_by_72() {
        // TileDrawing.cs:4269-4270: X % 54 / 18, Y % 72 / 18.
        assert_eq!(te_anchor(475, 12, 23, 36, 54), Some((TeKind::HatRack, 10, 20)));
        assert_eq!(te_anchor(475, 10, 20, 0, 0), Some((TeKind::HatRack, 10, 20)));
    }

    #[test]
    fn dead_cells_jar_has_no_part1_anchor() {
        // `TileDrawing.cs:560-565`: `case 698` in `Draw()` adds the
        // `MultiTileVine` special point and `continue`s, so `DrawSingleTile`
        // (and its `CacheSpecialDraws_Part1` call at `:1001`) never runs for
        // 698; the `tileType == 698` arm at `:4206-4225` is unreachable. The
        // jar draws solely through `DrawMultiTileVines` (`:9639`).
        assert_eq!(te_anchor(698, 10, 20, 0, 0), None);
        assert_eq!(te_anchor(698, 10, 21, 0, 18), None);
    }

    #[test]
    fn collect_te_points_skips_the_dead_cells_jar() {
        // Unreachable in C# (see `dead_cells_jar_has_no_part1_anchor`): build
        // a 1x2 jar at (10, 18) with its entity and collect over it — the
        // Part1 set carries no jar point, so `plan_icons` never double-draws it.
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("te-jar".into(), 30, 30);
        for x in 0..30 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        for dy in 0..2 {
            let i = w.index(10, 18 + dy);
            w.tiles[i] = Tile {
                kind: 698,
                frame_y: (dy * 18) as i16,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.tile_entities
            .place_unchecked(TeKind::DeadCellsDisplayJar, 10, 18);
        assert_eq!(
            collect_te_points(&w, 9, 11, 17, 20),
            Vec::new(),
            "698 is excluded from the Part1 collection (C# :560-565 continue)"
        );
    }

    #[test]
    fn other_tiles_have_no_te_anchor() {
        assert_eq!(te_anchor(21, 10, 20, 18, 18), None);
        assert_eq!(te_anchor(334, 10, 20, 5000, 0), None);
    }

    // -- GetItemLight --------------------------------------------------------

    #[test]
    fn pulse_items_truncate_every_channel_by_ess_scale() {
        // ItemSlot.cs:3782-3790: (byte)(channel * essScale).
        let (c, s) = get_item_light([200, 100, 50, 255], 520, 0.8, [0, 0, 0]);
        assert_eq!(s, 0.8);
        assert_eq!(c, [160, 80, 40, 204]);
    }

    #[test]
    fn heart_star_pulse_is_the_quarter_ess_floor() {
        // ItemSlot.cs:3791-3799: essScale*0.25 + 0.75.
        let (c, s) = get_item_light([255, 255, 255, 255], 58, 0.7, [0, 0, 0]);
        assert_eq!(s, 0.7 * 0.25 + 0.75);
        assert_eq!(c, [235, 235, 235, 235]); // (int)(255 * 0.925) = 235
    }

    #[test]
    fn disco_items_overwrite_rgb_and_force_alpha() {
        // ItemSlot.cs:3766-3781.
        let (c, s) = get_item_light([10, 20, 30, 40], 662, 0.8, [255, 128, 0]);
        assert_eq!(c, [255, 128, 0, 255]);
        assert_eq!(s, 1.0);
        let (c2, _) = get_item_light([10, 20, 30, 40], 5128, 0.8, [1, 2, 3]);
        assert_eq!(c2, [1, 2, 3, 255]);
    }

    #[test]
    fn plain_items_pass_through_and_out_of_range_keeps_the_colour() {
        let (c, s) = get_item_light([12, 34, 56, 78], 1, 0.8, [0, 0, 0]);
        assert_eq!(c, [12, 34, 56, 78]);
        assert_eq!(s, 1.0);
        // `type > ItemID.Count` (6196) — the guard is strict-greater.
        let (c2, _) = get_item_light([12, 34, 56, 78], 6197, 0.8, [0, 0, 0]);
        assert_eq!(c2, [12, 34, 56, 78]);
    }

    // -- DrawItem_GetColorAndScale -------------------------------------------

    #[test]
    fn size_clamp_tie_picks_the_height_divisor() {
        // ItemSlot.cs:2967-2970: 40x40 at limit 20 → 20/40 = 0.5.
        let (_, s) = draw_item_color_and_scale(1, 1.0, [255; 4], 20.0, 40, 40, 1.0, [0, 0, 0]);
        assert_eq!(s, 0.5);
        // 80x40: width > height → the WIDTH divisor.
        let (_, s2) = draw_item_color_and_scale(1, 1.0, [255; 4], 20.0, 80, 40, 1.0, [0, 0, 0]);
        assert_eq!(s2, 0.25);
        // Under the limit: no clamp, the item scale rides.
        let (_, s3) = draw_item_color_and_scale(1, 1.5, [255; 4], 20.0, 16, 16, 1.0, [0, 0, 0]);
        assert_eq!(s3, 1.5);
    }

    #[test]
    fn terraspark_at_the_20_limit_is_hardcoded_half() {
        // ItemSlot.cs:2971-2974: type 5669 && sizeLimit == 20 → num = 0.5.
        let (_, s) = draw_item_color_and_scale(5669, 1.0, [255; 4], 20.0, 30, 30, 1.0, [0, 0, 0]);
        assert_eq!(s, 0.5);
        // At the 40 limit the normal clamp applies (30 <= 40 → 1).
        let (_, s2) = draw_item_color_and_scale(5669, 1.0, [255; 4], 40.0, 30, 30, 1.0, [0, 0, 0]);
        assert_eq!(s2, 1.0);
    }

    #[test]
    fn pulse_scale_multiplies_into_the_final_scale() {
        // finalDrawScale = scale * num * scale2 (ItemSlot.cs:2975).
        let (_, s) = draw_item_color_and_scale(520, 1.0, [255; 4], 40.0, 20, 20, 0.8, [0, 0, 0]);
        assert_eq!(s, 0.8);
    }

    // -- Item.GetAlpha / GetColor --------------------------------------------

    #[test]
    fn boss_bags_lerp_toward_white() {
        // Item.cs:41363-41366: Lerp(newColor, White, 0.4), byte truncation.
        let c = item_get_alpha(3318, 0, 0, [0; 3], [100, 50, 0, 255]);
        assert_eq!(c, [162, 132, 102, 255]); // 100+155*0.4=162, 50+205*0.4=132
    }

    #[test]
    fn default_alpha_scales_rgb_and_clamps_the_subtraction() {
        // Item.cs:41515-41531: alpha 100 → num = 155/255.
        let c = item_get_alpha(1, 100, 0, [0; 3], [255, 128, 0, 200]);
        assert_eq!(c[0], (255.0 * 155.0 / 255.0) as u8); // 155
        assert_eq!(c[3], 100);
        // Alpha underflow clamps to 0, not a byte wrap.
        let c2 = item_get_alpha(1, 250, 0, [0; 3], [255, 255, 255, 100]);
        assert_eq!(c2[3], 0);
    }

    #[test]
    fn self_lit_arms_ignore_the_light() {
        assert_eq!(item_get_alpha(75, 0, 0, [0; 3], [10, 20, 30, 40]), [255; 4]);
        assert_eq!(item_get_alpha(520, 0, 0, [0; 3], [10, 20, 30, 40]), [255, 255, 255, 50]);
        assert_eq!(item_get_alpha(58, 0, 0, [0; 3], [10, 20, 30, 40]), [200, 200, 200, 200]);
        // The ghost arm rides gFade.
        assert_eq!(item_get_alpha(1446, 0, 77, [0; 3], [10, 20, 30, 40]), [10, 20, 30, 77]);
    }

    #[test]
    fn shimmer_bait_floors_take_the_per_channel_max() {
        // Item.cs:41480-41514: 4377's floor (50, 255, 50, 200).
        let c = item_get_alpha(4377, 0, 0, [0; 3], [100, 10, 200, 255]);
        assert_eq!(c, [100, 255, 200, 255]);
        // 5128's floor reads the disco RGB (:41494).
        let d = item_get_alpha(5128, 0, 0, [255, 128, 0], [10, 10, 10, 10]);
        assert_eq!(d, [255, 128, 10, 200]);
    }

    #[test]
    fn get_color_subtracts_the_complement_and_clamps() {
        // Item.cs:41535-41574.
        let c = item_get_color([255, 100, 0, 255], [200, 200, 200, 200]);
        assert_eq!(c, [200, 45, 0, 200]); // 100-(255-200)=45, 0-55 clamps 0
        let c2 = item_get_color([255, 255, 255, 255], [255; 4]);
        assert_eq!(c2, [255; 4]);
    }

    // -- the legacy arms ------------------------------------------------------

    fn item(kind: u16) -> TeItem {
        TeItem { kind, prefix: 0, stack: 1 }
    }

    #[test]
    fn air_items_draw_nothing() {
        let air = TeItem { kind: 0, prefix: 0, stack: 0 };
        assert!(item_frame_icon(&air, 1.0, 0, [0; 4], 0, [255; 4], 16, 16, 1.0, [0; 3], 5, 5, [0.0; 2]).is_none());
        assert!(weapons_rack_te_icon(&air, 1.0, 0, [0; 4], 0, [255; 4], 16, 16, 1.0, [0; 3], 5, 5, 0, [0.0; 2]).is_none());
        assert!(food_platter_draw(&air, 0, [0; 4], 0, [255; 4], 16, 16, false, 1.0, [0; 3], 5, 5, 0, [0.0; 2]).is_none());
    }

    #[test]
    fn item_colour_arms_reach_the_second_pass() {
        let pc = crate::ui::PlayerColors::default();
        // `Item.cs:1600/1614/2028/4546` — the four mid-sheet colour rows.
        assert_eq!(te_item_color(22, pc), [160, 145, 130, 110]);
        assert_eq!(te_item_color(23, pc), [0, 80, 255, 100]);
        assert_eq!(te_item_color(65, pc), [150, 150, 150, 0]);
        assert_eq!(te_item_color(319, pc), [123, 167, 163, 255]);
        // `(255, 255, 255, 0)` is a real `SetDefaults` row, NOT
        // `Color.Transparent`; unknown kinds are the `Item.ResetStats`
        // `color = default` = `Color.Transparent` (0, 0, 0, 0) (`Item.cs:41195`).
        assert_eq!(te_item_color(4776, pc), [255, 255, 255, 0]);
        assert_eq!(te_item_color(1, pc), [0; 4]);
        // The Gel (23) icon on an opaque white env runs the second pass; the
        // default `Color.Transparent` (0, 0, 0, 0) does not (`UI/ItemSlot.cs:2889`).
        let gel = item_frame_icon(
            &item(23), 1.0, 175, te_item_color(23, pc), 0, [255; 4], 16, 16, 1.0, [0; 3], 0, 0,
            [0.0; 2],
        )
        .unwrap();
        assert_eq!(gel.second, Some([0, 80, 255, 100]));
        let clear = item_frame_icon(
            &item(4776), 1.0, 0, te_item_color(4776, pc), 0, [255; 4], 16, 16, 1.0, [0; 3], 0, 0,
            [0.0; 2],
        )
        .unwrap();
        // `GetColor((255,255,255,0), White)` — RGB keeps the light, A stays 0
        // (`Item.cs:41535-41574`); the premultiplied blend adds it.
        assert_eq!(clear.second, Some([255, 255, 255, 0]));
    }

    #[test]
    fn dynamic_player_colour_arms_reach_the_second_pass() {
        // `Item.cs:4008/4014/4020` (269 shirt / 270 pants / 271 hair),
        // `:34619` (5104-5106 beards, hair), `:34843`/`:35638` (5136/5305
        // hairstyles, skin): `Main.player[Main.myPlayer]`'s live colours,
        // threaded through `TeDrawCtx::player_colors`.
        let stock = crate::ui::PlayerColors::default();
        assert_eq!(te_item_color(269, stock), [175, 165, 140, 255]);
        assert_eq!(te_item_color(270, stock), [255, 230, 175, 255]);
        assert_eq!(te_item_color(271, stock), [215, 90, 55, 255]);
        assert_eq!(te_item_color(5136, stock), [255, 125, 90, 255]);
        let live = crate::ui::PlayerColors {
            hair: [7, 8, 9, 255],
            skin: [10, 11, 12, 255],
            shirt: [13, 14, 15, 255],
            pants: [16, 17, 18, 255],
        };
        assert_eq!(te_item_color(269, live), live.shirt);
        assert_eq!(te_item_color(270, live), live.pants);
        assert_eq!(te_item_color(271, live), live.hair);
        for kind in [5104, 5105, 5106] {
            assert_eq!(te_item_color(kind, live), live.hair);
        }
        assert_eq!(te_item_color(5136, live), live.skin);
        assert_eq!(te_item_color(5305, live), live.skin);
        // Non-transparent -> `UI/ItemSlot.cs:2889` runs `Item.GetColor`.
        let fam = item_frame_icon(
            &item(269), 1.0, 0, te_item_color(269, stock), 0, [200, 200, 200, 255], 16, 16, 1.0,
            [0; 3], 0, 0, [0.0; 2],
        )
        .unwrap();
        // c = ic - (255 - env): RGB 175-55, 165-55, 140-55; A =
        // 255 - (255 - 255) = 255 (`Item.cs:41540`).
        assert_eq!(fam.second, Some([120, 110, 85, 255]));
    }

    #[test]
    fn item_frame_centres_on_the_2x2_middle_at_limit_20() {
        // TileDrawing.cs:8111-8113: (x*16+16, y*16+16), sizeLimit 20.
        let d = item_frame_icon(&item(1), 1.0, 0, [0; 4], 0, [255; 4], 40, 40, 1.0, [0; 3], 10, 20, [1.0, 2.0]).unwrap();
        assert_eq!(d.center, [177.0, 338.0]);
        assert_eq!(d.scale, 0.5);
        assert!(!d.flip);
        assert_eq!(d.second, None);
    }

    #[test]
    fn weapons_rack_centres_at_24_and_flips_on_frame_54() {
        // TileDrawing.cs:8148-8155.
        let d = weapons_rack_te_icon(&item(1), 1.0, 0, [0; 4], 0, [255; 4], 40, 40, 1.0, [0; 3], 10, 20, 0, [0.0; 2]).unwrap();
        assert_eq!(d.center, [184.0, 344.0]);
        assert_eq!(d.scale, 1.0); // 40 px at limit 40 — no clamp
        assert!(!d.flip);
        let d2 = weapons_rack_te_icon(&item(1), 1.0, 0, [0; 4], 0, [255; 4], 40, 40, 1.0, [0; 3], 10, 20, 54, [0.0; 2]).unwrap();
        assert!(d2.flip);
    }

    #[test]
    fn food_platter_takes_the_bottom_third_and_integer_origin() {
        // TileDrawing.cs:8123-8135: Frame(1,3,0,2), origin (w/2, h).
        let d = food_platter_draw(&item(4009), 0, [0; 4], 0, [255; 4], 30, 90, true, 1.0, [0; 3], 10, 20, 0, [0.0; 2]).unwrap();
        // J9-14: `[src_y, frame_w, frame_h]` — the bottom third starts at
        // 2 * (90/3) = 60.
        assert_eq!(d.food_frame, Some([60, 30, 30]));
        assert_eq!(d.origin, [15.0, 30.0]);
        assert_eq!(d.pos, [168.0, 338.0]); // (160+8, 320+16+2)
        assert!(d.flip); // frameX == 0
        assert_eq!(d.scale, 1.0); // no size clamp on the platter
    }

    #[test]
    fn non_food_platter_items_use_the_whole_sheet() {
        let d = food_platter_draw(&item(1), 0, [0; 4], 0, [255; 4], 24, 28, false, 1.0, [0; 3], 10, 20, 18, [0.0; 2]).unwrap();
        assert_eq!(d.food_frame, None);
        assert_eq!(d.origin, [12.0, 28.0]);
        assert!(!d.flip); // frameX 18
    }

    #[test]
    fn the_food_platter_base_pass_uses_the_item_light_colour() {
        // TileDrawing.cs:8136 draws `currentColor` directly; it must NOT run
        // `Item.GetAlpha` (which for the pulse family would force
        // (255,255,255,50)). Item 520 is an `ItemIconPulse` row: the light
        // colour scales by `Main.essScale` = 0.8, alpha included.
        let d = food_platter_draw(
            &item(520), 0, [0; 4], 0, [200, 200, 200, 255], 24, 24, true, 0.8, [0; 3], 10, 20,
            0, [0.0; 2],
        )
        .unwrap();
        assert_eq!(d.color, [160, 160, 160, 204]);
        assert_eq!(d.scale, 0.8);
    }

    #[test]
    fn the_colour_second_pass_reads_the_unmodified_light() {
        // A pulse item dims itemLight but the second pass keeps the raw
        // environment colour (ItemSlot.cs:2882-2889).
        let d = item_frame_icon(&item(520), 1.0, 0, [255, 0, 0, 255], 0, [200, 200, 200, 255], 16, 16, 0.8, [0; 3], 0, 0, [0.0; 2]).unwrap();
        // itemLight = 200*0.8 = 160; GetAlpha(520) forces (255,255,255,50).
        assert_eq!(d.color, [255, 255, 255, 50]);
        // second = GetColor((255,0,0,255), (200,200,200,255)).
        assert_eq!(d.second, Some([200, 0, 0, 255]));
    }

    // -- the display doll pose ------------------------------------------------

    #[test]
    fn poses_0_to_3_are_always_valid() {
        // TEDisplayDoll.cs:138-141: (uint)testedPose <= 3.
        for p in 0..=3u8 {
            assert!(doll_pose_valid(p, None));
        }
        // A use pose needs the misc item's useStyle support.
        assert!(!doll_pose_valid(4, None));
        assert!(doll_pose_valid(4, Some(1)));
        assert!(!doll_pose_valid(8, Some(12))); // useStyle 12 stops at Use3
        assert!(doll_pose_valid(8, Some(5)));
        assert!(!doll_pose_valid(9, Some(1))); // out of the enum
    }

    #[test]
    fn the_swing_use_fractions_match_the_register_calls() {
        // TEDisplayDoll.cs:56-60.
        let rows = supported_use_poses(1);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].item_anim_percent, 1.0);
        assert_eq!(rows[3].item_anim_percent, 0.4143);
        assert_eq!(rows[4].item_anim_percent, 0.2);
        // The gun ladder's aim radians (:64-68).
        let gun = supported_use_poses(5);
        assert_eq!(gun[0].item_aim_radians, Some(-std::f32::consts::PI / 2.0));
        assert_eq!(gun[3].item_aim_radians, Some(0.7853981));
    }

    #[test]
    fn standing_doll_faces_left_and_stands_bottom_centred() {
        // TEDisplayDoll.cs:349,408-410,456-457 — frameX 0, no mount, pose 0.
        let d = display_doll_draw(0, 0, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(d.direction, -1);
        assert!(d.male);
        assert_eq!(d.pose, DollPose::Standing);
        assert_eq!(d.velocity, [0.0, 0.0]);
        // (10+1)*16 - 10 = 166; (20+3)*16 - 42 - 6 = 320.
        assert_eq!(d.position, [166.0, 320.0]);
        assert_eq!(d.item_animation, 0);
    }

    #[test]
    fn frame_36_faces_right_and_frame_72_is_the_womannequin() {
        // TEDisplayDoll.cs:352-359.
        let d = display_doll_draw(0, 36, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(d.direction, 1);
        assert!(d.male);
        let w = display_doll_draw(0, 72, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(w.direction, -1); // 72 % 72 == 0
        assert!(!w.male);
    }

    #[test]
    fn walking_pins_leg_row_9_and_velocity_direction() {
        // TEDisplayDoll.cs:411-415.
        let d = display_doll_draw(3, 0, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(d.pose, DollPose::Walking);
        assert_eq!(d.velocity, [-1.0, 0.0]);
        assert_eq!(d.leg_frame_row, 9);
    }

    #[test]
    fn sitting_lifts_14_and_jumping_falls() {
        // TEDisplayDoll.cs:416-423.
        let s = display_doll_draw(1, 0, -1, None, 20.0, 42.0, 10, 20);
        assert!(s.sitting);
        assert_eq!(s.sit_lift, 14.0);
        assert_eq!(s.position[1], 334.0); // 320 + 14
        let j = display_doll_draw(2, 0, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(j.velocity, [0.0, 1.0]);
    }

    #[test]
    fn a_mount_forces_sitting_and_jumping_to_standing() {
        // TEDisplayDoll.cs:398-405.
        let d = display_doll_draw(1, 0, 3, None, 20.0, 42.0, 10, 20);
        assert_eq!(d.pose, DollPose::Standing);
        assert_eq!(d.mount_type, 3);
        let j = display_doll_draw(2, 0, 3, None, 20.0, 42.0, 10, 20);
        assert_eq!(j.pose, DollPose::Standing);
        // Walking survives the mount.
        let w = display_doll_draw(3, 0, 3, None, 20.0, 42.0, 10, 20);
        assert_eq!(w.pose, DollPose::Walking);
    }

    #[test]
    fn an_invalid_use_pose_falls_to_standing() {
        // TEDisplayDoll.cs:394-397 — pose 4 with no misc item.
        let d = display_doll_draw(4, 0, -1, None, 20.0, 42.0, 10, 20);
        assert_eq!(d.pose, DollPose::Standing);
        assert_eq!(d.item_animation, 0);
    }

    #[test]
    fn a_use_pose_sets_the_1000_tick_animation_and_aim() {
        // TEDisplayDoll.cs:437-447 — useStyle 5, Use4 (aim +0.7853981),
        // direction -1 negates the aim.
        let d = display_doll_draw(7, 0, -1, Some(5), 20.0, 42.0, 10, 20);
        assert_eq!(d.pose, DollPose::Use4);
        assert_eq!(d.item_animation_max, 1000);
        assert_eq!(d.item_animation, 500);
        assert_eq!(d.item_rotation, -0.7853981);
        // Facing right keeps the aim sign.
        let r = display_doll_draw(7, 36, -1, Some(5), 20.0, 42.0, 10, 20);
        assert_eq!(r.item_rotation, 0.7853981);
        // The swing family's Use2 is 0.8 of 1000.
        let s = display_doll_draw(5, 0, -1, Some(1), 20.0, 42.0, 10, 20);
        assert_eq!(s.item_animation, 800);
        assert_eq!(s.item_rotation, 0.0);
    }

    // -- the hat rack ----------------------------------------------------------

    #[test]
    fn hat_rack_anchor_and_double_direction_flip() {
        // TEHatRack.cs:168-199 — frameX 0: direction -1, first hat draws
        // at +1 (the :185 flip), second at -1 (the :198 flip back).
        let h = hat_rack_draw(0, 20.0, 42.0, 10, 20);
        // anchor = (11.5*16, 24*16) = (184, 384).
        assert_eq!(h.anchor, [184.0, 384.0]);
        assert_eq!(h.direction, 1);
        // hat0: 184 - 10 + 14 = 188; 384 - 48 - 2 = 334.
        assert_eq!(h.hat0_pos, [188.0, 334.0]);
        // hat1: 184 - 10 - 12 = 162; 384 - 48 + 16 = 352.
        assert_eq!(h.hat1_pos, [162.0, 352.0]);
    }

    #[test]
    fn hat_rack_frame_54_faces_the_other_way() {
        // TEHatRack.cs:170-173: frameX % 216 == 54 → direction +1.
        let h = hat_rack_draw(54, 20.0, 42.0, 10, 20);
        assert_eq!(h.direction, -1);
        assert_eq!(h.hat0_pos, [160.0, 334.0]); // 184 - 10 - 14
        assert_eq!(h.hat1_pos, [186.0, 352.0]); // 184 - 10 + 12
    }

    // -- the held-projectile preview -------------------------------------------

    fn doll_env(direction: i32) -> DollProjEnv {
        // A doll at position (166, 320), 20x42, body row 0, unmounted.
        let mut env = DollProjEnv {
            direction,
            mounted_center: [176.0, 341.0],
            center: [176.0, 341.0],
            bottom: [176.0, 362.0],
            arm_position: [176.0, 341.0],
            hand_position: None,
            body_frame_row: 0,
            grav_dir: 1.0,
            misc_counter: 0,
            mount_player_offset: 0,
            sitting: false,
            seat_y_offset: 0,
            width: 20.0,
            base_height: 42.0,
            mount_type: -1,
            mount_player_offset_hitbox: 0,
            use_style: 0,
            hold_style: 0,
            item_type: 0,
            item_animation: 0,
            player_velocity: [0.0, 0.0],
        };
        env.hand_position = Some(doll_hand_position(&env));
        env
    }

    fn use1() -> UsePose {
        UsePose { pose: DollPose::Use1, item_anim_percent: 0.5, item_aim_radians: None }
    }

    /// No chain sheets (renderer-less pure tests): the `DrawProjDirect`
    /// chain arms draw nothing unless a test supplies a sheet resolver.
    fn no_chain_sheets(_: &str) -> Option<([f32; 4], f32, f32)> {
        None
    }

    #[test]
    fn the_draw_use_style_set_overrides_to_5() {
        // ProjectileID.cs:25 — the listed kinds preview under useStyle 5.
        assert_eq!(display_doll_draw_use_style(301), 5);
        assert_eq!(display_doll_draw_use_style(507), 5);
        assert_eq!(display_doll_draw_use_style(1), -1);
        assert_eq!(DISPLAY_DOLL_DRAW_USE_STYLE.len(), 66);
    }

    #[test]
    fn non_use_poses_never_preview() {
        // Projectile.cs:22723-22726 — only poses 4-8 set the flag.
        let env = doll_env(-1);
        let standing = UsePose { pose: DollPose::Standing, item_anim_percent: 0.0, item_aim_radians: None };
        let d = doll_proj_defaults(507).unwrap();
        assert!(ai_display_doll(507, &d, &env, &standing, 10.0, 1.0).is_none());
    }

    #[test]
    fn the_javelin_preview_centres_on_the_hand_plus_12() {
        // Projectile.cs:22733-22753 — aiStyle 1, only 507, +12 along the
        // aim then (-2,-2), alpha 0, drawLayer 7.
        let env = doll_env(-1);
        let d = doll_proj_defaults(507).unwrap();
        let out = ai_display_doll(507, &d, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.draw_layer, 7);
        assert_eq!(out.alpha, 0);
        // direction -1, aim 0 → spin = (-10, 0), normalized (-1, 0).
        // hand = MountedCenter + (-10,-21) + onhand(6,19)*2 mirrored:
        //   vector.X = 40 - 12 = 28, minus (10,7) → (18, 31); hand =
        //   (176-10+18, 341-21+31) = (184, 351). +12*(-1,0) = (172,351),
        //   +(-2,-2) = (170, 349).
        assert_eq!(out.center, [170.0, 349.0]);
        // A non-507 aiStyle-1 kind refuses.
        let other = DollProjDefaults { ai_style: 1, ..d };
        assert!(ai_display_doll(2, &other, &env, &use1(), 10.0, 1.0).is_none());
    }

    #[test]
    fn the_javelin_facing_right_nudges_4px_and_quarter_turn() {
        // Projectile.cs:22743-22747 — `spriteDirection == 1`: Centre += (4,0)
        // and rotation += PI/2 (after the (-2,-2) nudge).
        let env = doll_env(1);
        let d = doll_proj_defaults(507).unwrap();
        let out = ai_display_doll(507, &d, &env, &use1(), 10.0, 1.0).unwrap();
        // hand (direction 1) = (168, 351); +12 along (1,0) → (180,351);
        // +(-2,-2) → (178,349); +(4,0) → (182,349).
        assert_eq!(out.center, [182.0, 349.0]);
        assert!((out.rotation - std::f32::consts::PI / 2.0).abs() < 1e-6);
    }

    #[test]
    fn the_ice_boomerang_facing_right_adds_a_quarter_turn() {
        // Projectile.cs:23233-23240 — case 113: `spriteDirection == 1` →
        // rotation += PI/2, alpha 0, drawLayer 7.
        let d = DollProjDefaults { w: 22.0, h: 22.0, ai_style: 113, scale: 1.0, alpha: 0, draw_layer: 0 };
        let right = ai_display_doll(113, &d, &doll_env(1), &use1(), 10.0, 1.0).unwrap();
        assert_eq!(right.draw_layer, 7);
        assert_eq!(right.alpha, 0);
        // direction 1, aim 0 → the item-display rotation is 0 (no PI/2 add
        // for the facing-right arm inside `item_display`).
        assert!((right.rotation - std::f32::consts::PI / 2.0).abs() < 1e-6);
    }

    #[test]
    fn phaseblades_refuse_the_preview() {
        // Projectile.cs:22873-22876 — 866 + IsAPhaseblade.
        let env = doll_env(-1);
        let d = doll_proj_defaults(866).unwrap();
        assert!(ai_display_doll(866, &d, &env, &use1(), 10.0, 1.0).is_none());
        let pb = DollProjDefaults { ai_style: 3, ..d };
        assert!(ai_display_doll(1059, &pb, &env, &use1(), 10.0, 1.0).is_none());
    }

    #[test]
    fn the_light_disc_adds_the_direction_nudge() {
        // Projectile.cs:22744-22768 — 182, direction 1: rotation +PI/2,
        // centre (-4,0) then Use1 (+4*dir, 0).
        let env = doll_env(1);
        let d = doll_proj_defaults(182).unwrap();
        let out = ai_display_doll(182, &d, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.draw_layer, 7);
        // hand (direction 1): vector (12,38) - (10,7) = (2,31);
        //   hand = (176-10+2, 341-21+31) = (168, 351).
        //   +(-4,0) + (4,0) = (168, 351).
        assert_eq!(out.center, [168.0, 351.0]);
    }

    #[test]
    fn the_spear_preview_uses_the_offset_helper_at_max_100() {
        // Projectile.cs:23021-23067 — aiStyle 19, the 46 spear: the
        // offset helper (itemAnimation 25, max 100) → num3 = 33,
        // num4 = min(25,33) = 25, num5 = 0 → 3 + 1.4*(67-0) - 1.6*(33-25)
        // = 3 + 93.8 - 12.8 = 84. Centre = MountedCenter + unit*84.
        let env = doll_env(1);
        let d = DollProjDefaults { w: 20.0, h: 20.0, ai_style: 19, scale: 1.0, alpha: 0, draw_layer: 0 };
        let out = ai_display_doll(46, &d, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.sprite_direction, -1); // -direction
        // unit (1,0); the offset is f32: 3 + 1.4*67 - 1.6*8 = 84.0 (the
        // 1.4f/1.6f literals round in f32), centre (176+84, 341).
        assert_eq!(out.center, [260.0, 341.0]);
    }

    #[test]
    fn the_magic_dagger_floors_the_onhand_centre() {
        // Projectile.cs:23205-23232 — aiStyle 100, 535: the on-hand
        // offset, direction -1 mirrored, floored.
        let env = doll_env(-1);
        let d = doll_proj_defaults(535).unwrap();
        let out = ai_display_doll(535, &d, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.draw_layer, 8);
        // row 0 onhand (6,19)*2 = (12,38); direction -1 → X = 40-12 = 28;
        //   minus (10,7) → (18,31). rel = MountedCenter - (10,21) +
        //   (18,31) + zero(-6,-14) = (176-10+18-6, 341-21+31-14) =
        //   (178, 337). velocity 0 → floor (178, 337).
        assert_eq!(out.center, [178.0, 337.0]);
        // The 535 frame machine: miscCounter 0 → frame 0.
        assert_eq!(out.frame, 0);
    }

    #[test]
    fn the_misc_counter_frame_remaps_the_300_cycle() {
        // Player.cs:4241-4262 — framerate 6, min 0, max 8: num3 grows by
        // 48 per step, 300/48 → num2 = 8 (7 steps to 336 ≥ 300, +1).
        // num4 = 1/8; miscCounter 0 → t 0 → frame 0.
        assert_eq!(calculate_frame_from_misc_counter(0, 6, 0, 8), 0);
        // miscCounter 150 → t = 0.5 % 0.125 = 0 → frame 0 (the wrap).
        assert_eq!(calculate_frame_from_misc_counter(150, 6, 0, 8), 0);
        // miscCounter 37 → t = 37/300 = 0.12333, num4 = 0.125, t < num4
        //   so no wrap; lerp = 0.12333/0.125 = 0.98666 → (int)(8*0.98666)
        //   = 7.
        assert_eq!(calculate_frame_from_misc_counter(37, 6, 0, 8), 7);
    }

    #[test]
    fn unknown_ai_styles_have_no_preview() {
        let env = doll_env(-1);
        let d = DollProjDefaults { w: 10.0, h: 10.0, ai_style: 99, scale: 1.0, alpha: 0, draw_layer: 0 };
        // aiStyle 99 IS ported; use an unported one (e.g. 42).
        let d42 = DollProjDefaults { ai_style: 42, ..d };
        assert!(ai_display_doll(1, &d42, &env, &use1(), 10.0, 1.0).is_none());
    }

    #[test]
    fn safe_normalize_returns_zero_for_nan_like_utils() {
        // `Utils.cs:1928-1935` — `v == Zero || v.HasNaNs()` → the zero default.
        assert_eq!(safe_normalize([f32::NAN, 0.0]), [0.0, 0.0]);
        assert_eq!(safe_normalize([0.0, f32::NAN]), [0.0, 0.0]);
        assert_eq!(safe_normalize([0.0, 0.0]), [0.0, 0.0]);
        assert_eq!(safe_normalize([3.0, 4.0]), [0.6, 0.8]);
    }

    #[test]
    fn doll_arm_position_port_get_arm_position_mount_branches() {
        // Pixie width 8: HandPosition x term (40-8)/2 = 16 (not 10);
        // row 0 mirrored 28 - 16 = 12; (176,341) + (-10,-21) + (12,31).
        let mut env = doll_env(-1);
        env.width = 8.0;
        assert_eq!(doll_hand_position(&env), [178.0, 351.0]);
        // `Player.cs:51311-51315` — wolf (52) drops Y by PlayerOffsetHitbox
        // and adds (12*direction, -12): (168,351) + (12,-12) - (0,6).
        let mut wolf = doll_env(1);
        wolf.mount_type = 52;
        wolf.mount_player_offset_hitbox = 6;
        assert_eq!(doll_arm_position(&wolf), [180.0, 333.0]);
        // `Player.cs:52140-52150` — velociraptor (54) useStyle-2 swing adds
        // (7,-4)*direction: (168,351) + (7,-4).
        let mut rap = doll_env(1);
        rap.mount_type = 54;
        rap.use_style = 2;
        rap.item_animation = 500;
        assert_eq!(doll_arm_position(&rap), [175.0, 347.0]);
    }

    #[test]
    fn doll_proj_defaults_match_the_setdefaults_rows() {
        // `Projectile.cs:5833-5841` — type 510 sets box 18x18 + aiStyle 2 but
        // no `scale`; `SetDefaults` reset it to 1f (`:800`) and the 1.1f at
        // `:5849` belongs to type 511 (`:5842-5853`).
        assert_eq!(
            doll_proj_defaults(510),
            Some(DollProjDefaults {
                w: 18.0, h: 18.0, ai_style: 2, scale: 1.0, alpha: 0, draw_layer: 0,
            })
        );
        // `Projectile.cs:6522-6530` — type 599 sets box 22x22 + aiStyle 2 but
        // no `drawLayer` (it stays 0).
        assert_eq!(
            doll_proj_defaults(599),
            Some(DollProjDefaults {
                w: 22.0, h: 22.0, ai_style: 2, scale: 1.0, alpha: 0, draw_layer: 0,
            })
        );
        // `Projectile.cs:8950-8957` — type 936 sets box 14x14 + aiStyle 2 +
        // `Opacity = 0.6f`, no `alpha`; `SetDefaults` reset `alpha = 0` (`:794`).
        assert_eq!(
            doll_proj_defaults(936),
            Some(DollProjDefaults {
                w: 14.0, h: 14.0, ai_style: 2, scale: 1.0, alpha: 0, draw_layer: 0,
            })
        );
        // `Projectile.cs:6834-6845` — type 633 (Last Prism): box 14x18,
        // aiStyle 75, drawLayer 7.
        assert_eq!(
            doll_proj_defaults(633),
            Some(DollProjDefaults {
                w: 14.0, h: 18.0, ai_style: 75, scale: 1.0, alpha: 0, draw_layer: 7,
            })
        );
    }

    #[test]
    fn a07_0242_preview_fallback_draw_layer_follows_setdefaults() {
        // `Projectile.cs:6608-6618` (611: aiStyle 75, drawLayer 7),
        // `:6808-6818` (630/705: aiStyle 75, drawLayer 7),
        // `:7518-7544` (707 aiStyle 140 / 708 aiStyle 142, drawLayer 7) —
        // the `proj_data` fallback rows must report the SetDefaults layer.
        for kind in [611u16, 630, 705, 707, 708] {
            assert!(doll_proj_defaults(kind).is_none(), "{kind} rides proj_data");
            let d = doll_preview_defaults(kind).unwrap();
            assert_eq!(d.draw_layer, 7, "{kind}: SetDefaults drawLayer = 7");
            assert_eq!(d.ai_style, crate::projectile::proj_data(kind).unwrap().ai_style);
        }
        // `Projectile.cs:6795-6806` — 629 is aiStyle 122 with no drawLayer
        // write: it stays 0 (the finding's "629 aiStyle 75" is not C#).
        let d629 = doll_preview_defaults(629).unwrap();
        assert_eq!(d629.ai_style, 122);
        assert_eq!(d629.draw_layer, 0);
        // `DefaultToWhip`/`DefaultToSpear`/`DefaultToFlail` (`:10760-10843`):
        // drawLayer 7 too.
        for kind in [841u16, 46, 25] {
            assert_eq!(doll_preview_defaults(kind).unwrap().draw_layer, 7, "{kind}");
        }
        // Explicit rows still win unchanged (`doll_proj_defaults`).
        assert_eq!(doll_preview_defaults(927), doll_proj_defaults(927));
        assert_eq!(doll_preview_defaults(599).unwrap().draw_layer, 0);
    }

    #[test]
    fn a07_0243_preview_pose_uses_raw_pose_byte_not_normalized() {
        // `TEDisplayDoll.cs:462-483`: key = DisplayDollDrawUseStyle[shoot]
        // (5 for 507); the ladder is scanned for the raw `_pose` byte. Raw
        // Use3 (6) on a useStyle-3 item is invalid for the doll body
        // (`IsValidPose` → Standing) but still previews under key 5.
        let doll = display_doll_draw(6, 0, -1, Some(3), 20.0, 42.0, 10, 20);
        assert_eq!(doll.pose, DollPose::Standing);
        assert_eq!(doll.pose_byte, 6);
        let key = display_doll_draw_use_style(507) as u8;
        assert_eq!(key, 5);
        let up = doll_preview_pose(key, doll.pose_byte).unwrap();
        assert_eq!(up.pose, DollPose::Use3);
        assert!(
            doll_preview_pose(key, doll.pose as u8).is_none(),
            "the normalized Standing pose has no row"
        );
        // The raw byte is still gated by the key's own ladder and range.
        assert!(doll_preview_pose(3, 6).is_none(), "useStyle 3 only has Use1");
        assert!(doll_preview_pose(key, 9).is_none(), "out-of-range pose byte");
    }

    // -- J9-2/J9-14/J9-15/J9-17: the live draw seam ---------------------------

    use crate::render::BgTex;
    use tr_render::SheetRect;

    const VIEW_SCREEN: Vec2 = Vec2::new(1600.0, 900.0);

    /// A 100x100 world with one furniture tile at (10, 20) and its entity.
    fn te_world(tile_kind: u16, kind: TeKind, frame_x: i16) -> (World, u32) {
        let mut w = World::new("te".into(), 100, 100);
        let i = w.index(10, 20);
        w.tiles[i].kind = tile_kind;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[i].frame_x = frame_x;
        let id = w.tile_entities.place_unchecked(kind, 10, 20);
        (w, id)
    }

    /// A stand-in atlas: one 16-px item sheet (or the given size).
    fn icon_lookups(kind: u16, width: u32, height: u32) -> Lookups {
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.item_icons.insert(
            kind,
            SheetRect { x: 0, y: 0, width, height, plain_frame: (0, 0) },
        );
        l
    }

    /// A minimal `PlayerAssets`: the skin/head sheets plus the Copper Helmet's
    /// `Armor_Head_1` so the doll bodies and the hat layer resolve.
    fn test_assets() -> PlayerAssets {
        let tex = || BgTex { uv: [0.0, 0.0, 0.05, 0.1], w: 40.0, h: 56.0 };
        let mut a = PlayerAssets::default();
        a.torso = Some(tex());
        a.legs = Some(tex());
        a.head = Some(tex());
        a.armor_head = vec![None; 300];
        a.armor_head[1] = Some(tex());
        a
    }

    /// The frame inputs: the camera parked on tile (10, 20), zoom 1.
    fn draw_ctx<'a>(
        world: &'a World,
        lookups: &'a Lookups,
        assets: &'a PlayerAssets,
        light: &'a LightMap,
        style: &'a LightStyle,
    ) -> TeDrawCtx<'a> {
        TeDrawCtx {
            world,
            lookups,
            player_assets: assets,
            light,
            style,
            anim_time: 0.0,
            item_anim_ticks: 0,
            camera: Vec2::new(10.0 * 16.0 + 8.0, 20.0 * 16.0 + 8.0),
            zoom: 1.0,
            screen: VIEW_SCREEN,
            ess_scale: 1.0,
            disco: [255, 0, 0],
            local_misc_counter: 0,
            mouse_text_color: 255,
            player_colors: crate::ui::PlayerColors::default(),
        }
    }

    fn style() -> LightStyle {
        LightStyle::for_mode(tr_core::lighting::LightMode::Color)
    }

    #[test]
    fn the_display_jar_has_no_part1_anchor() {
        // TileDrawing.cs:560-565: `case 698` continues before DrawSingleTile,
        // so `CacheSpecialDraws_Part1`'s 698 arm (:4206-4225) never runs.
        assert_eq!(te_anchor(698, 11, 21, 0, 18), None);
        assert_eq!(te_anchor(698, 11, 21, 19, 0), None);
        assert_eq!(te_anchor(698, 10, 20, 0, 0), None);
        assert_eq!(te_anchor(698, 10, 20, 18, 36), None);
    }

    #[test]
    fn the_hat_rack_second_hat_carries_the_skip_animating_flag() {
        // TEHatRack.cs:195-197 (J9-15).
        assert!(hat_rack_draw(0, 20.0, 42.0, 10, 20).hat1_skip_animating);
    }

    #[test]
    fn the_item_frame_draws_its_item_at_the_full_icon_size() {
        // TileDrawing.cs:8106-8115 — a 16x16 item icon at the frame centre.
        let (mut w, id) = te_world(395, TeKind::ItemFrame, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 1, prefix: 0, stack: 1 }));
        let l = icon_lookups(1, 16, 16);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let q = plan_icons(&draw_ctx(&w, &l, &a, &light, &st));
        assert_eq!(q.len(), 1, "one icon quad");
        assert_eq!(q[0].size, [16.0, 16.0]);
        assert_eq!(q[0].uv, [0.0, 0.0, 16.0 / 1024.0, 16.0 / 1024.0]);
        // The centre (176, 336) projects to (808, 458); origin (8, 8).
        assert_eq!(q[0].pos, [800.0, 450.0]);
    }

    #[test]
    fn an_animated_item_icon_draws_one_frame_row_not_the_whole_sheet() {
        // ItemSlot.cs:2861-2871 — `Main.itemAnimations[520]` is the
        // `DrawAnimationVertical(6, 4)` row (Main.cs:3862): the icon is ONE
        // 20x20 row of the 20x80 sheet with the 2 px trim
        // (DrawAnimationVertical.cs:56-57), not the whole 20x80 texture.
        let (mut w, id) = te_world(395, TeKind::ItemFrame, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 520, prefix: 0, stack: 1 }));
        let l = icon_lookups(520, 20, 80);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let q = plan_icons(&draw_ctx(&w, &l, &a, &light, &st));
        assert_eq!(q.len(), 1, "one icon quad");
        // frame clock 0 -> frame 0: v from 0 to 20/1024 minus the 2 px trim.
        assert_eq!(q[0].size, [20.0, 18.0], "one row, not the 80 px sheet");
        assert!((q[0].uv[3] - 18.0 / 1024.0).abs() < 1e-6, "the trimmed row");
    }

    #[test]
    fn the_food_platter_draws_the_bottom_third_row() {
        // TileDrawing.cs:8123 — Frame(1, 3, 0, 2) on a 30x90 sheet: the row
        // offset 60 is J9-14's fix.
        let (mut w, id) = te_world(520, TeKind::FoodPlatter, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 4009, prefix: 0, stack: 1 }));
        let l = icon_lookups(4009, 30, 90);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let q = plan_icons(&draw_ctx(&w, &l, &a, &light, &st));
        assert_eq!(q.len(), 1);
        // The source cell is the bottom third: v from 60 to 90 of the 90-px
        // sheet (the horizontal flip only swaps u).
        assert!((q[0].uv[1] - 60.0 / 1024.0).abs() < 1e-6, "src_y 60");
        assert!((q[0].uv[3] - 90.0 / 1024.0).abs() < 1e-6);
        assert_eq!(q[0].size, [30.0, 30.0]);
    }

    #[test]
    fn the_weapons_rack_draws_its_item() {
        // TileDrawing.cs:8143-8157.
        let (mut w, id) = te_world(471, TeKind::WeaponsRack, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 1, prefix: 0, stack: 1 }));
        let l = icon_lookups(1, 16, 16);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let q = plan_icons(&draw_ctx(&w, &l, &a, &light, &st));
        assert_eq!(q.len(), 1);
        // Centre (184, 344) → projected (816, 466), origin (8, 8).
        assert_eq!(q[0].pos, [808.0, 458.0]);
    }

    #[test]
    fn merge_doll_variant_takes_the_mannequin_sheets_over_the_base_set() {
        // `TEDisplayDoll.cs:118-121`: `skinVariant = 10` -> `Players[10, part]`
        // (`PlayerDataInitializer.LoadDisplayDollMale`, `:111-125`). Missing
        // variant sheets fall back to base; the torso is cropped to the two
        // columns `torso_cell` reaches (80x224, the `draw_player` crop).
        let tex = |u: f32| BgTex { uv: [u, 0.0, u + 0.05, 0.1], w: 40.0, h: 56.0 };
        let a = tex(0.5);
        let mut base = PlayerAssets::default();
        base.head = Some(tex(0.0));
        base.legs = Some(tex(0.1));
        base.eyes = Some(tex(0.2));
        base.armor_head = vec![Some(a)];
        let mut v = PlayerAssets::default();
        v.head = Some(tex(0.3));
        v.legs = Some(tex(0.4));
        v.torso = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        let m = merge_doll_variant(&base, &v);
        assert_eq!(m.head, Some(tex(0.3)), "the variant head overrides the base");
        assert_eq!(m.legs, Some(tex(0.4)), "the variant legs override the base");
        assert_eq!(m.eyes, Some(tex(0.2)), "a missing variant sheet keeps the base");
        let torso = m.torso.expect("the variant torso");
        assert_eq!((torso.w, torso.h), (80.0, 224.0));
        assert!((torso.uv[2] - 80.0 / 360.0).abs() < 1e-6, "the 80/360 uv crop");
        // The shared tables stay the base set's.
        assert_eq!(m.armor_head, base.armor_head);
    }

    /// Fixture pre-cached variant tables (AUDIT-5 C0092/C0093): only the
    /// mannequin rows 10/11 are populated, plus the hair-15 strip. `tag`
    /// shifts every UV so each test gets a distinct handle fingerprint (the
    /// cache is process-global).
    fn doll_lookups(tag: f32) -> Lookups {
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.player_sheets = (0..12u8)
            .map(|v| {
                std::array::from_fn(|part| {
                    (v == 10 || v == 11).then(|| {
                        let u = tag + v as f32 * 0.01 + part as f32 * 0.001;
                        BgTex {
                            uv: [u, 0.0, u + 0.0005, 0.1],
                            w: 400.0,
                            h: 224.0,
                        }
                    })
                })
            })
            .collect();
        l.player_hair_sheets = vec![None; crate::assets::PLAYER_HAIR_SHEETS];
        l.player_hair_alt_sheets = vec![None; crate::assets::PLAYER_HAIR_SHEETS];
        l.player_hair_sheets[15] = Some(BgTex {
            uv: [tag, 0.5, tag + 0.01, 0.6],
            w: 60.0,
            h: 56.0,
        });
        l
    }

    fn doll_base_assets() -> PlayerAssets {
        let tex = |u: f32| BgTex { uv: [u, 0.0, u + 0.05, 0.1], w: 40.0, h: 56.0 };
        let mut a = PlayerAssets::default();
        a.head = Some(tex(0.0));
        a.legs = Some(tex(0.01));
        a.armor_head = vec![None, Some(tex(0.5))];
        a
    }

    #[test]
    fn a5_c0092_doll_assets_come_from_precached_lookups_and_cache_hit() {
        // `TEDisplayDoll.cs:118-121` indexes the preloaded
        // `TextureAssets.Players[10/11, part]`; the port reads the same
        // handles from `Lookups::player_sheets` (no `format!`/hash lookups,
        // no `variant_player_assets` armor-table rebuild) and memoizes the pair.
        let l = doll_lookups(0.2);
        let base = doll_base_assets();
        let first = cached_doll_assets(&l, &base).expect("the pre-cached table is present");
        let second = cached_doll_assets(&l, &base).expect("the pre-cached table is present");
        assert!(
            Arc::ptr_eq(&first, &second),
            "a second frame reuses the pair, never rebuilds it"
        );
        // Variant 10 = male (mannequin), 11 = female (womannequin).
        assert_eq!(first.0.head, l.player_sheets[10][0]);
        assert_eq!(first.1.head, l.player_sheets[11][0]);
        assert_eq!(first.0.legs, l.player_sheets[10][10]);
        assert_eq!(first.1.legs, l.player_sheets[11][10]);
        assert_eq!(
            first.0.hair, l.player_hair_sheets[15],
            "hair style 15 (`TEDisplayDoll.cs:119`)"
        );
        // The torso is cropped to the two drawn columns (80x224) on the
        // variant sheet's own uv rect.
        let src = l.player_sheets[10][3].expect("variant torso sheet");
        let torso = first.0.torso.expect("the cropped variant torso");
        assert_eq!((torso.w, torso.h), (80.0, 224.0));
        let want_uv_w = (src.uv[2] - src.uv[0]) * 80.0 / src.w;
        assert!((torso.uv[2] - torso.uv[0] - want_uv_w).abs() < 1e-6);
        // Shared armor/accessory tables stay the base set's.
        assert_eq!(first.0.armor_head, base.armor_head);
        // Without the pre-cached table the cache stays out of the way and the
        // caller uses the fallback resolver.
        assert!(cached_doll_assets(&Lookups::default(), &base).is_none());
    }

    #[test]
    fn a5_c0093_doll_assets_rebuild_on_repack_and_hot_path_has_no_resolver() {
        // The C# `PlayerDataInitializer` statics follow a repacked atlas; the
        // memoized pair rebuilds once when the sheet handles (UVs) move.
        let mut l = doll_lookups(0.3);
        let base = doll_base_assets();
        let first = cached_doll_assets(&l, &base).expect("the pre-cached table is present");
        assert_eq!(first.0.head, l.player_sheets[10][0]);
        let moved = BgTex { uv: [0.71, 0.2, 0.715, 0.3], w: 40.0, h: 56.0 };
        l.player_sheets[10][0] = Some(moved);
        let second = cached_doll_assets(&l, &base).expect("the pre-cached table is present");
        assert!(
            !Arc::ptr_eq(&first, &second),
            "moved UVs invalidate the cached pair"
        );
        assert_eq!(second.0.head, Some(moved));
        assert_eq!(
            second.1.head, l.player_sheets[11][0],
            "the female side rebuilt too"
        );
        // The live doll path resolves through the cache: the ~875-lookup
        // `variant_player_assets` resolver only survives as the empty-lookups
        // fallback, and the cached pair is resolved once per `plan_frame_with`.
        let src = include_str!("te_furniture.rs");
        let code = &src[..src.find("#[cfg(test)]").expect("the test module")];
        let at = code.find("fn doll_layers_at(").expect("doll_layers_at");
        let draw = code.find("pub(crate) fn draw(").expect("draw");
        let body = &code[at..draw];
        assert!(body.contains("cached_doll_assets(cx.lookups, cx.player_assets)"));
        assert!(!body.contains("variant_player_assets"));
        assert_eq!(
            code.matches("variant_player_assets(").count(),
            1,
            "only the fallback resolver calls variant_player_assets"
        );
    }

    #[test]
    fn the_doll_copies_all_eight_equip_slots_and_the_held_item_kind() {
        // `TEDisplayDoll.cs:342-348`: `for (int i = 0; i < 8; i++) {
        // dollPlayer.armor[i] = _equip[i]; dollPlayer.dye[i] = _dyes[i]; }`
        // and `dollPlayer.inventory[0] = item;` — the incompatibility gates
        // (`Player.cs:37175-37198`) read `armor[1..3]` (body/legs) and
        // `HeldItem.type`, so slots 0..3 and the held misc kind must be set.
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let doll = display_doll_draw(0, 0, -1, None, 20.0, 42.0, 10, 20);
        let mut equip: [Option<TeItem>; 9] = Default::default();
        equip[0] = Some(TeItem { kind: 89, prefix: 3, stack: 1 }); // head
        equip[1] = Some(TeItem { kind: 80, prefix: 0, stack: 1 }); // body
        equip[2] = Some(TeItem { kind: 76, prefix: 0, stack: 1 }); // legs
        equip[3] = Some(TeItem { kind: 1, prefix: 0, stack: 1 }); // accessory
        equip[7] = Some(TeItem { kind: 2, prefix: 0, stack: 1 }); // accessory
        let mut dye: [Option<TeItem>; 9] = Default::default();
        dye[0] = Some(TeItem { kind: 12, prefix: 0, stack: 1 });
        dye[3] = Some(TeItem { kind: 13, prefix: 0, stack: 1 });
        let misc = TeItem { kind: 1, prefix: 0, stack: 1 };
        let mut p = Player::spawn(&w);
        p_reset_doll(&mut p, &doll, Some(&misc), &equip, &dye, &w);
        assert_eq!(p.equipped[0..8], [89u16, 80, 76, 1, 0, 0, 0, 2]);
        assert_eq!(p.equipped_prefix[0..8], [3u16, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(p.dye_slots[0..4], [12u16, 0, 0, 13]);
        assert_eq!(p.held_item_kind, 1, "inventory[0] = item");
        // `TEDisplayDoll.cs:119-121`: hair 15, skinColor White, skinVariant 10.
        assert_eq!(p.hair, 15);
        assert_eq!(p.skin_color, [255, 255, 255]);
        assert_eq!(p.skin_variant, 10);
        // An air/absent misc slot leaves the held kind at 0.
        p_reset_doll(&mut p, &doll, None, &equip, &dye, &w);
        assert_eq!(p.held_item_kind, 0);
        // The womannequin column (`frameX / 72 == 1`) sets `Male = false`,
        // remapping `skinVariant` to 11 (`AltGenderReference[10]`,
        // `TEDisplayDoll.cs:356-359`, `Player.cs:3411-3424`).
        let woman = display_doll_draw(0, 72, -1, None, 20.0, 42.0, 10, 20);
        assert!(!woman.male);
        p_reset_doll(&mut p, &woman, None, &equip, &dye, &w);
        assert_eq!(p.skin_variant, 11);
        assert!(!p.male());
    }

    #[test]
    fn a01_0020_doll_clears_skip_animating_and_only_the_second_hat_sets_it() {
        // A01-0020 — `TEDisplayDoll.cs:360` sets only `isDisplayDollOrInanimate`;
        // `skipAnimatingValuesInPlayerFrame` is set only by the hat rack's
        // second hat (`TEHatRack.cs:196-198`). The Rabbit Order tick
        // (`Player.cs:36982`) gates on that flag, not on the display-doll flag.
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let doll = display_doll_draw(0, 0, -1, None, 20.0, 42.0, 10, 20);
        let equip: [Option<TeItem>; 9] = Default::default();
        let dye: [Option<TeItem>; 9] = Default::default();
        let mut p = Player::spawn(&w);
        p.skip_animating_values_in_player_frame = true; // stale value from a hat draw
        p_reset_doll(&mut p, &doll, None, &equip, &dye, &w);
        assert!(p.is_display_doll_or_inanimate);
        assert!(
            !p.skip_animating_values_in_player_frame,
            "a display doll never sets skipAnimatingValuesInPlayerFrame"
        );
        p_reset_hat(&mut p, [0.0, 0.0], 1, false);
        assert!(!p.skip_animating_values_in_player_frame, "the first hat does not skip");
        p_reset_hat(&mut p, [0.0, 0.0], 1, true);
        assert!(
            p.skip_animating_values_in_player_frame,
            "the second hat sets skipAnimatingValuesInPlayerFrame (`TEHatRack.cs:196`)"
        );
    }

    #[test]
    fn the_doll_runs_update_dyes_and_copies_the_mount_dye_slot() {
        // `TEDisplayDoll.cs:363,390-391`: `UpdateDyes()` + `miscDyes[3] =
        // miscDyes[2] = _dyes[8]`, so armour/mount dyes reach the draw cache.
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let doll = display_doll_draw(0, 0, -1, None, 20.0, 42.0, 10, 20);
        let mut equip: [Option<TeItem>; 9] = Default::default();
        equip[0] = Some(item(89));
        equip[8] = Some(TeItem { kind: 2430, prefix: 0, stack: 1 }); // Slimy Saddle
        let mut dye: [Option<TeItem>; 9] = Default::default();
        dye[0] = Some(item(1007)); // Red Dye
        dye[8] = Some(item(1018));
        let mut p = Player::spawn(&w);
        p_reset_doll(&mut p, &doll, None, &equip, &dye, &w);
        assert_eq!(p.misc_dye_slots[2], 1018);
        assert_eq!(p.misc_dye_slots[3], 1018);
        assert_eq!(p.c_head, crate::dye::shader_id_for(1007));
        assert_ne!(p.c_head, 0);
        assert_eq!(p.c_mount, crate::dye::shader_id_for(1018));
        assert_ne!(p.c_mount, 0);
        assert_eq!(p.c_minecart, p.c_mount);
        // The frame counters are zeroed on every draw (`TEDisplayDoll.cs:366-369`).
        p.leg_frame_counter = 9.1;
        p.body_frame_counter = 9.1;
        p.wing_frame_counter = 3;
        p_reset_doll(&mut p, &doll, None, &equip, &dye, &w);
        assert!(p.leg_frame_counter < 2.0, "leg counter restarted from 0");
        assert!(p.body_frame_counter < 2.0, "body counter restarted from 0");
    }

    #[test]
    fn the_display_doll_draws_a_player_body() {
        // TEDisplayDoll.cs:339-495 — even an empty doll renders its body.
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let layers = doll_layers(&draw_ctx(&w, &l, &a, &light, &st));
        assert!(!layers.is_empty(), "the doll body must draw");
        assert!(
            layers.len() >= 2,
            "torso + legs at least (got {})",
            layers.len()
        );
        // `TEDisplayDoll.cs:456-457`: position = (166, 320) for the (10, 20)
        // anchor; the layer builder places the 40x56 sprite box at
        // position - (10, 10) (the `Position` set in `PlayerDrawSet.cs:341`,
        // `PlayerDrawLayers.cs:1094`), NOT at the hitbox top-left itself.
        let torso = layers
            .iter()
            .find(|l| l.part == PlayerPart::TorsoSkin)
            .expect("the torso skin layer");
        assert_eq!(torso.pos, [156.0, 310.0]);
    }

    #[test]
    fn the_doll_applies_the_anchor_tiles_paint_and_fullbright() {
        // `TEDisplayDoll.cs:495-496`: `dollPlayer.isFullbright =
        // tileSafely.fullbrightBlock()` and `skinDyePacked = PackShader(
        // tileSafely.color(), TilePaintID)`; `PlayerDrawSet.cs:915-928` forces
        // the fullbright colours to White.
        let (mut w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let i = w.index(10, 20);
        w.tiles[i].set_paint(5);
        w.tiles[i].flags |= tr_core::tile::FLAG_FULLBRIGHT;
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let layers = doll_layers(&draw_ctx(&w, &l, &a, &light, &st));
        let skin = layers
            .iter()
            .find(|l| l.part == PlayerPart::TorsoSkin)
            .expect("the torso skin layer");
        assert_eq!(skin.dye, tr_render::sprite::DYE_TILE_PAINT | 5);
        assert_eq!(skin.color[0..3], [1.0, 1.0, 1.0], "fullbright White");
    }

    #[test]
    fn two_frames_do_not_accumulate_the_doll_quads() {
        // The doll/hat layers go to the per-frame `fx` range (`begin_frame`
        // clears it), never the retained G6 `world` range, so a cached frame
        // must not add a second copy. `plan_frame` is stateless: an identical
        // second frame yields the same count, not the running sum.
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let first = plan_frame(&cx);
        let second = plan_frame(&cx);
        assert!(!first.dolls.is_empty(), "the doll must draw");
        assert_eq!(
            first.dolls.len(),
            second.dolls.len(),
            "a second frame must not append to the first"
        );
        // The shared scan produces both halves in one pass.
        assert_eq!(first.dolls.len(), doll_layers(&cx).len());
        assert_eq!(first.icons.len(), plan_icons(&cx).len());
    }

    #[test]
    fn the_hat_rack_draws_its_hat() {
        // TEHatRack.cs:165-201 — invis = true keeps only the helmet layer.
        let (mut w, _id) = te_world(475, TeKind::HatRack, 0);
        let Some(e) = w.tile_entities.get_at_mut(10, 20) else {
            panic!("the placed hat rack");
        };
        e.data = TeData::HatRack(
            [Some(TeItem { kind: 89, prefix: 0, stack: 1 }), None],
            [Some(item(1007)), None],
        );
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let layers = doll_layers(&draw_ctx(&w, &l, &a, &light, &st));
        assert!(!layers.is_empty(), "the first hat must draw");
        assert!(
            layers.iter().all(|l| l.part == PlayerPart::Helmet),
            "only the hat layer (invis)"
        );
        // `TEHatRack.cs:176-181`: `dye[0] = _dyes[0]` + `UpdateDyes()` — the
        // helmet layer carries the hat's dye shader.
        assert_eq!(
            layers[0].dye,
            crate::dye::shader_id_for(1007),
            "the hat's dye reaches the Helmet layer"
        );
        assert_ne!(layers[0].dye, 0);
    }

    #[test]
    fn the_hat_rack_skips_an_empty_slot() {
        // An air hat draws nothing (the C# invisible head is blank).
        let (w, _id) = te_world(475, TeKind::HatRack, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let layers = doll_layers(&draw_ctx(&w, &l, &a, &light, &st));
        assert!(layers.is_empty());
    }

    #[test]
    fn the_doll_mount_reads_equip_slot_eight_not_the_misc_slot() {
        // TEDisplayDoll.cs:378-383: `_equip[8]` is the mount row.
        let mount = || Some(TeItem { kind: 2430, prefix: 0, stack: 1 }); // Slimy Saddle
        let mut equip: [Option<TeItem>; 9] = Default::default();
        equip[8] = mount();
        assert_eq!(display_doll_mount(&equip), 3);
        // The held misc item never becomes a mount.
        equip[8] = None;
        assert_eq!(display_doll_mount(&equip), -1);
    }

    #[test]
    fn the_doll_can_visually_hold_mirrors_the_mount_and_hold_style_4_gates() {
        // `Player.CanVisuallyHoldItem` (`Player.cs:50891-50933`):
        // `mount.CanVisuallyHoldItem` refuses the DontHoldItems mounts
        // (55/56/61, `Mount.cs:6651-6658`, `MountID.cs:29`); holdStyle 4
        // (`DefaultToGolfClub`, Golf Club Iron 4039) also refuses while
        // mounted or with `velocity.Y != 0` (`:50897-50919`).
        let (w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let equip: [Option<TeItem>; 9] = Default::default();
        let dye: [Option<TeItem>; 9] = Default::default();
        let standing = display_doll_draw(0, 0, -1, None, 20.0, 42.0, 10, 20);
        let jumping = display_doll_draw(2, 0, -1, None, 20.0, 42.0, 10, 20);
        let golf = item(4039);
        assert_eq!(crate::item::hold_style(4039), 4, "Golf Club Iron holdStyle 4");
        let plain = item(1);
        let mut p = Player::spawn(&w);
        // Unmounted standing: both hold.
        p_reset_doll(&mut p, &standing, Some(&golf), &equip, &dye, &w);
        assert!(p.frame_inputs.can_visually_hold);
        p_reset_doll(&mut p, &standing, Some(&plain), &equip, &dye, &w);
        assert!(p.frame_inputs.can_visually_hold);
        // holdStyle 4 refuses while the doll is jumping (`velocity.Y == 1`).
        p_reset_doll(&mut p, &jumping, Some(&golf), &equip, &dye, &w);
        assert!(!p.frame_inputs.can_visually_hold);
        p_reset_doll(&mut p, &jumping, Some(&plain), &equip, &dye, &w);
        assert!(p.frame_inputs.can_visually_hold);
        // Mounted on a non-DontHoldItems mount (Slimy Saddle 3): holdStyle 4
        // refuses, other items still hold.
        assert!(p.set_mount(3, false));
        let mounted = display_doll_draw(0, 0, 3, None, 20.0, 42.0, 10, 20);
        p_reset_doll(&mut p, &mounted, Some(&golf), &equip, &dye, &w);
        assert!(!p.frame_inputs.can_visually_hold);
        p_reset_doll(&mut p, &mounted, Some(&plain), &equip, &dye, &w);
        assert!(p.frame_inputs.can_visually_hold);
        // Rat 55 is in DontHoldItems: no item is visually held, regardless
        // of its holdStyle.
        assert!(p.set_mount(55, false));
        let rat = display_doll_draw(0, 0, 55, None, 20.0, 42.0, 10, 20);
        p_reset_doll(&mut p, &rat, Some(&plain), &equip, &dye, &w);
        assert!(!p.frame_inputs.can_visually_hold);
        p_reset_doll(&mut p, &rat, Some(&golf), &equip, &dye, &w);
        assert!(!p.frame_inputs.can_visually_hold);
    }

    #[test]
    fn the_flail_preview_anchors_on_get_arm_position() {
        // `Projectile.cs:23327` — `Center = doll.GetArmPosition() +
        // velocity * (ai[0] - 1f)`; `Player.GetArmPosition`
        // (`Player.cs:51298-51318`) is the on-hand point, not MountedCenter.
        let left = doll_env(-1);
        // row 0 onhand (6,19)*2 mirrored (40-12 = 28) minus (10,7) →
        // (18,31); MountedCenter (176,341) - (10,21) + (18,31) = (184,351).
        assert_eq!(doll_hand_position(&left), [184.0, 351.0]);
        let right = doll_env(1);
        // Unmirrored (12,38) - (10,7) → (2,31);
        // (176,341) - (10,21) + (2,31) = (168,351).
        assert_eq!(doll_hand_position(&right), [168.0, 351.0]);
        let d = DollProjDefaults {
            w: 18.0, h: 18.0, ai_style: 165, scale: 1.0, alpha: 0, draw_layer: 7,
        };
        // Production fills `arm_position` from `doll_hand_position(&env)`.
        let mut env = left;
        env.arm_position = doll_hand_position(&env);
        let out = ai_display_doll(1, &d, &env, &use1(), 10.0, 1.0).unwrap();
        // direction -1, aim 0 → spin (-1,0); (184,351) + 11*(-1,0).
        assert_eq!(out.center, [173.0, 351.0]);
        assert_eq!(out.sprite_direction, -1);
        let mut env = right;
        env.arm_position = doll_hand_position(&env);
        let out = ai_display_doll(1, &d, &env, &use1(), 10.0, 1.0).unwrap();
        // direction 1, aim 0 → spin (1,0); (168,351) + 11*(1,0).
        assert_eq!(out.center, [179.0, 351.0]);
        assert_eq!(out.sprite_direction, 1);
    }

    #[test]
    fn a_null_hand_position_keeps_mounted_center_plus_spin() {
        // `Projectile.cs:22696-22702`: without a HandPosition the C# keeps
        // Center = MountedCenter + spin (the NoPosition mounts 52/54/55/56/61).
        let mut env = doll_env(1);
        env.hand_position = None;
        let d = doll_proj_defaults(507).unwrap();
        let out = ai_display_doll(507, &d, &env, &use1(), 10.0, 1.0).unwrap();
        // (176,341) + (10,0) = (186,341); +12 → (198,341); (-2,-2) → (196,339);
        // spriteDirection 1 → +(4,0) = (200,339).
        assert_eq!(out.center, [200.0, 339.0]);
    }

    #[test]
    fn ai_display_doll_writes_the_dummy_ai_state() {
        // Projectile.cs:22869-22872 / 23099 / 23114-23117 / 23141-23144 /
        // 23313-23314.
        let env = doll_env(1);
        let d26 = DollProjDefaults { w: 22.0, h: 22.0, ai_style: 26, scale: 1.0, alpha: 0, draw_layer: 0 };
        let out = ai_display_doll(1094, &d26, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.ai[0], 1000.0);
        let d3 = DollProjDefaults { w: 38.0, h: 38.0, ai_style: 3, scale: 1.0, alpha: 0, draw_layer: 0 };
        let out = ai_display_doll(301, &d3, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.ai[0], -1000.0);
        let d165 = DollProjDefaults { w: 18.0, h: 18.0, ai_style: 165, scale: 1.0, alpha: 0, draw_layer: 7 };
        let out = ai_display_doll(1, &d165, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.ai[0], 12.0);
        assert_eq!(out.ai[1], 0.4);
        let mut mc = doll_env(1);
        mc.misc_counter = 37;
        let d75 = DollProjDefaults { w: 22.0, h: 22.0, ai_style: 75, scale: 1.0, alpha: 0, draw_layer: 7 };
        let out = ai_display_doll(714, &d75, &mc, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.ai[0], calculate_frame_from_misc_counter(37, 90, 0, 90) as f32);
        assert!(out.ai[0] > 0.0);
        let out = ai_display_doll(445, &d75, &mc, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.ai[2], -1000.0);
    }

    #[test]
    fn item_frame_animation_reads_the_integer_tick_counter() {
        // ItemSlot.cs:2862-2871: Main.itemAnimations[520] is
        // DrawAnimationVertical(6, 4); 6 ticks → frame 1 (src_y 20).
        let (mut w, id) = te_world(395, TeKind::ItemFrame, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 520, prefix: 0, stack: 1 }));
        let l = icon_lookups(520, 20, 80);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let mut cx = draw_ctx(&w, &l, &a, &light, &st);
        cx.item_anim_ticks = 6;
        let q = plan_icons(&cx);
        assert_eq!(q.len(), 1);
        assert!((q[0].uv[1] - 20.0 / 1024.0).abs() < 1e-6, "src_y 20");
        assert!((q[0].uv[3] - 38.0 / 1024.0).abs() < 1e-6, "20 + 20 - 2");
    }

    #[test]
    fn doll_preview_light_uses_the_projectile_centre_and_get_alpha() {
        // Main.cs:30352-30360 + Projectile.cs:81513-81529: light at the
        // projectile centre (or mounted centre for usesOwnerLight), rgb scaled
        // by (255 - alpha) / 255 and A = clamp(255 - alpha).
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = DollProjEnv {
            direction: 1,
            mounted_center: [40.0, 40.0],
            center: [176.0, 336.0],
            bottom: [176.0, 376.0],
            arm_position: [40.0, 40.0],
            hand_position: None,
            body_frame_row: 0,
            grav_dir: 1.0,
            misc_counter: 0,
            mount_player_offset: 0,
            sitting: false,
            seat_y_offset: 0,
            width: 20.0,
            base_height: 42.0,
            mount_type: -1,
            mount_player_offset_hitbox: 0,
            use_style: 0,
            hold_style: 0,
            item_type: 0,
            item_animation: 0,
            player_velocity: [0.0, 0.0],
        };
        let d = DollProjDraw {
            center: [178.0, 337.0],
            rotation: 0.0,
            scale: 1.0,
            alpha: 64,
            sprite_direction: 1,
            draw_layer: 0,
            frame: 0,
            ai: [0.0; 4],
            velocity: [0.0, 0.0],
        };
        let fade = 191.0 / 255.0;
        let c = doll_preview_color(5, &d, &env, &cx);
        assert_eq!(c[3], 191, "A = 255 - alpha");
        // centre tile (11, 21), not the anchor tile (10, 20).
        let lc = tile_light_bytes(cx.style, cx.light, cx.anim_time, 11, 21);
        assert_eq!(c[0], (lc[0] as f32 * fade) as u8);
        // usesOwnerLight samples the mounted_center tile (2, 2).
        let c535 = doll_preview_color(535, &d, &env, &cx);
        let lc535 = tile_light_bytes(cx.style, cx.light, cx.anim_time, 2, 2);
        assert_eq!(c535[0], (lc535[0] as f32 * fade) as u8);
        // Type 14 forces Color.White.
        let c14 = doll_preview_color(14, &d, &env, &cx);
        assert_eq!(c14, [(255.0 * fade) as u8, (255.0 * fade) as u8, (255.0 * fade) as u8, 191]);
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5), [255, 0, 0]);
    }

    #[test]
    fn a07_0109_doll_preview_color_per_type_get_alpha_arms() {
        // `Projectile.GetAlpha` per-type arms (`Projectile.cs:80761,80842,
        // 80895,80940,80945,80967,81015,81091,81256,81268,81397,81473`) for
        // the previewable kinds; generic fade otherwise.
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = DollProjEnv {
            direction: 1,
            mounted_center: [40.0, 40.0],
            center: [176.0, 336.0],
            bottom: [176.0, 376.0],
            arm_position: [40.0, 40.0],
            hand_position: None,
            body_frame_row: 0,
            grav_dir: 1.0,
            misc_counter: 0,
            mount_player_offset: 0,
            sitting: false,
            seat_y_offset: 0,
            width: 20.0,
            base_height: 42.0,
            mount_type: -1,
            mount_player_offset_hitbox: 0,
            use_style: 0,
            hold_style: 0,
            item_type: 0,
            item_animation: 0,
            player_velocity: [0.0, 0.0],
        };
        let d0 = DollProjDraw {
            center: [178.0, 337.0],
            rotation: 0.0,
            scale: 1.0,
            alpha: 0,
            sprite_direction: 1,
            draw_layer: 0,
            frame: 0,
            ai: [0.0; 4],
            velocity: [0.0, 0.0],
        };
        let d64 = DollProjDraw { alpha: 64, ..d0 };
        let centre_l = tile_light_bytes(cx.style, cx.light, cx.anim_time, 11, 21);
        let owner_l = tile_light_bytes(cx.style, cx.light, cx.anim_time, 2, 2);
        let light_of = |kind: u16| {
            if doll_preview_uses_owner_light(kind) { owner_l } else { centre_l }
        };
        let lerp = |l: [u8; 4], amt: f32| -> [u8; 3] {
            [
                (l[0] as f32 + (255.0 - l[0] as f32) * amt) as u8,
                (l[1] as f32 + (255.0 - l[1] as f32) * amt) as u8,
                (l[2] as f32 + (255.0 - l[2] as f32) * amt) as u8,
            ]
        };
        // 182 / 491 / 633: self-lit constants.
        assert_eq!(doll_preview_color(182, &d0, &env, &cx), [255, 255, 255, 200]);
        assert_eq!(doll_preview_color(491, &d0, &env, &cx), [255, 255, 255, 255]);
        assert_eq!(doll_preview_color(633, &d0, &env, &cx), [255, 255, 255, 200]);
        assert_eq!(doll_preview_color(603, &d0, &env, &cx), [255, 255, 255, 200]);
        // 595 / 735: Lerp(light, White, 0.85), A = 128, * (1 - alpha/255).
        let w85 = lerp(light_of(595), 0.85);
        assert_eq!(doll_preview_color(595, &d0, &env, &cx), [w85[0], w85[1], w85[2], 128]);
        assert_eq!(doll_preview_color(735, &d0, &env, &cx), [w85[0], w85[1], w85[2], 128]);
        let fade = 191.0f32 / 255.0;
        assert_eq!(
            doll_preview_color(595, &d64, &env, &cx),
            [
                (w85[0] as f32 * fade) as u8,
                (w85[1] as f32 * fade) as u8,
                (w85[2] as f32 * fade) as u8,
                (128.0 * fade) as u8,
            ]
        );
        // 445: white A=128 * (1 - alpha/255).
        assert_eq!(doll_preview_color(445, &d0, &env, &cx), [255, 255, 255, 128]);
        assert_eq!(
            doll_preview_color(445, &d64, &env, &cx),
            [
                (255.0 * fade) as u8,
                (255.0 * fade) as u8,
                (255.0 * fade) as u8,
                (128.0 * fade) as u8,
            ]
        );
        // 714: Lerp(light, White, 0.8), A = newColor.A (255).
        let w80 = lerp(light_of(714), 0.8);
        assert_eq!(doll_preview_color(714, &d0, &env, &cx), [w80[0], w80[1], w80[2], 255]);
        // 304: (255-alpha) grey, A = (255-alpha)/3 truncated.
        assert_eq!(doll_preview_color(304, &d0, &env, &cx), [255, 255, 255, 85]);
        assert_eq!(
            doll_preview_color(304, &d64, &env, &cx),
            [191, 191, 191, (191.0f32 / 3.0) as u8]
        );
        // 93: (200,200,200,25); 19: Color.White; 518: (200,200,200,100)*fade.
        assert_eq!(doll_preview_color(93, &d0, &env, &cx), [200, 200, 200, 25]);
        assert_eq!(doll_preview_color(19, &d0, &env, &cx), [255, 255, 255, 255]);
        assert_eq!(doll_preview_color(518, &d0, &env, &cx), [200, 200, 200, 100]);
        // 301: ai[0] = -1000 returns newColor (the raw light), else (250,250,250,50).
        let d301 = DollProjDraw { ai: [-1000.0, 0.0, 0.0, 0.0], ..d0 };
        assert_eq!(doll_preview_color(301, &d301, &env, &cx), light_of(301));
        assert_eq!(doll_preview_color(301, &d0, &env, &cx), [250, 250, 250, 50]);
        // Unknown kinds keep the generic fade.
        let generic = doll_preview_color(5, &d64, &env, &cx);
        assert_eq!(generic[3], 191);
    }

    #[test]
    fn a07_0111_doll_preview_flag_pose_overrides() {
        // `Main.DrawProjDirect` flag=true arms: 301 (14,H-14) no flip +
        // (rot-PI/4)*16*scale offset; 491 (W/2,H-4); 699 corner origin;
        // 1085 Y=H-4 (flag); 598 Y=H/2+14 (flag); 902 (2,H-2) no flip;
        // 938-945/1127 rotation -= PI/4*dir; 933/1100 Item[4956]/[5669] + (2,H-2).
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        for kind in [301u16, 491, 699, 902, 938, 1127, 933, 1100, 182, 19, 936, 0] {
            l.proj_sheets.insert(
                kind,
                SheetRect { x: 0, y: 0, width: 40, height: 28, plain_frame: (0, 0) },
            );
        }
        l.item_icons.insert(4956, SheetRect { x: 0, y: 0, width: 32, height: 32, plain_frame: (0, 0) });
        l.item_icons.insert(5669, SheetRect { x: 0, y: 0, width: 36, height: 36, plain_frame: (0, 0) });
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = DollProjEnv {
            direction: 1,
            mounted_center: [40.0, 40.0],
            center: [176.0, 336.0],
            bottom: [176.0, 376.0],
            arm_position: [40.0, 40.0],
            hand_position: None,
            body_frame_row: 0,
            grav_dir: 1.0,
            misc_counter: 0,
            mount_player_offset: 0,
            sitting: false,
            seat_y_offset: 0,
            width: 20.0,
            base_height: 42.0,
            mount_type: -1,
            mount_player_offset_hitbox: 0,
            use_style: 0,
            hold_style: 0,
            item_type: 0,
            item_animation: 0,
            player_velocity: [0.0, 0.0],
        };
        let d = DollProjDraw {
            center: [100.0, 100.0],
            rotation: 0.5,
            scale: 1.0,
            alpha: 0,
            sprite_direction: 1,
            draw_layer: 7,
            frame: 0,
            ai: [0.0; 4],
            velocity: [0.0, 0.0],
        };
        let base = ([0.0, 0.0, 0.1, 0.1], 40.0, 28.0);
        let pose = |kind: u16| doll_proj_pose(kind, 0, &d, &env, &l, base);
        // 301: origin (14, H-14), flip off, centre shifted by (rot-PI/4)*16.
        let p = pose(301);
        assert_eq!(p.origin, [14.0, 14.0]);
        assert!(!p.flip);
        let (s, c) = (-std::f32::consts::FRAC_PI_4 + 0.5f32).sin_cos();
        assert!((p.center[0] - (100.0 + 16.0 * c)).abs() < 1e-4);
        assert!((p.center[1] - (100.0 + 16.0 * s)).abs() < 1e-4);
        // 491: bottom-centre origin.
        assert_eq!(pose(491).origin, [20.0, 24.0]);
        // 699: (W+8, -8) facing right, (-8, -8) facing left.
        assert_eq!(pose(699).origin, [48.0, -8.0]);
        let dl = DollProjDraw { sprite_direction: -1, ..d };
        let pl = doll_proj_pose(699, 0, &dl, &env, &l, base);
        assert_eq!(pl.origin, [-8.0, -8.0]);
        assert!(pl.flip);
        // 902: (2, H-2) no flip.
        let p = pose(902);
        assert_eq!(p.origin, [2.0, 26.0]);
        assert!(!p.flip);
        // 938 / 1127: rotation -= PI/4 * spriteDirection.
        assert!((pose(938).rotation - (0.5 - std::f32::consts::FRAC_PI_4)).abs() < 1e-6);
        assert!((pose(1127).rotation - (0.5 - std::f32::consts::FRAC_PI_4)).abs() < 1e-6);
        // 933 / 1100: item texture swap, origin (2, itemH-2), no flip, rot -= PI/4.
        let p = pose(933);
        assert_eq!((p.fw, p.fh), (32.0, 32.0));
        assert_eq!(p.origin, [2.0, 30.0]);
        assert!(!p.flip);
        assert!((p.rotation - (0.5 - std::f32::consts::FRAC_PI_4)).abs() < 1e-6);
        let p = pose(1100);
        assert_eq!((p.fw, p.fh), (36.0, 36.0));
        assert_eq!(p.origin, [2.0, 34.0]);
        // Final generic draw flag origins (aiStyle 3; `player.direction` =
        // env.direction): 182/320 facing right -> (4, H-4), facing left ->
        // (W-4, H-4); 19/6/52/113/867 facing right -> (W-4, H-4), facing left
        // -> (4, H-4); 272 uses the 8-px inset.
        let mut env_left = env;
        env_left.direction = -1;
        assert_eq!(doll_proj_pose(182, 3, &d, &env, &l, base).origin, [4.0, 24.0]);
        assert_eq!(doll_proj_pose(182, 3, &d, &env_left, &l, base).origin, [36.0, 24.0]);
        assert_eq!(doll_proj_pose(19, 3, &d, &env, &l, base).origin, [36.0, 24.0]);
        assert_eq!(doll_proj_pose(19, 3, &d, &env_left, &l, base).origin, [4.0, 24.0]);
        l.proj_sheets.insert(
            272,
            SheetRect { x: 0, y: 0, width: 40, height: 28, plain_frame: (0, 0) },
        );
        assert_eq!(doll_proj_pose(272, 3, &d, &env_left, &l, base).origin, [8.0, 24.0]);
        // aiStyle 2 (not in the flag generic list) -> (W/2, H-4).
        l.proj_sheets.insert(
            599,
            SheetRect { x: 0, y: 0, width: 40, height: 28, plain_frame: (0, 0) },
        );
        let p = doll_proj_pose(599, 2, &d, &env, &l, base);
        assert_eq!(p.origin, [20.0, 24.0]);
        // 1085 / 598 (flag generic): Y overrides.
        l.proj_sheets.insert(
            1085,
            SheetRect { x: 0, y: 0, width: 40, height: 28, plain_frame: (0, 0) },
        );
        l.proj_sheets.insert(
            598,
            SheetRect { x: 0, y: 0, width: 40, height: 28, plain_frame: (0, 0) },
        );
        let p1085 = doll_proj_pose(1085, 2, &d, &env, &l, base);
        assert_eq!(p1085.origin, [20.0, 24.0]);
        let p598 = doll_proj_pose(598, 2, &d, &env, &l, base);
        assert_eq!(p598.origin, [20.0, 28.0]);
        // 936 (Amarok) is in the Main.cs:33470 generic list -> centre origin
        // despite its aiStyle 2.
        let p936 = doll_proj_pose(936, 2, &d, &env, &l, base);
        assert_eq!(p936.origin, [20.0, 14.0]);
        // The layer helper honours a non-centre origin: pos = center - R(origin*scale).
        let q = doll_proj_layer_at([100.0, 100.0], 0.0, 1.0, [2.0, 26.0], [0.0; 4], 40.0, 28.0, [1.0; 4], false);
        assert_eq!(q.pos, [98.0, 74.0]);
        assert_eq!(q.size, [40.0, 28.0]);
        // Direct drawLayer<=3 path resolves the same pose (source scan guard).
        let src = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/render/te_furniture.rs"));
        let direct = src
            .split("if d.draw_layer <= 3 {")
            .nth(1)
            .and_then(|s| s.split("} else if matches!(d.draw_layer, 7 | 8)").next())
            .expect("drawLayer<=3 arm");
        assert!(direct.contains("doll_proj_pose("), "direct arm uses the flag pose");
        assert!(direct.contains("pose.origin"), "direct arm uses the pose origin");
    }

    #[test]
    fn doll_proj_layer_rotates_about_the_centre() {
        let uv = [0.0, 0.0, 1.0, 1.0];
        let q = doll_proj_layer([100.0, 100.0], 0.0, 1.0, uv, 16.0, 16.0, [1.0; 4], false);
        assert_eq!(q.part, PlayerPart::HeldProj);
        assert_eq!(q.pos, [92.0, 92.0]);
        assert_eq!(q.size, [16.0, 16.0]);
        let r = doll_proj_layer(
            [100.0, 100.0],
            std::f32::consts::FRAC_PI_2,
            1.0,
            uv,
            16.0,
            16.0,
            [1.0; 4],
            false,
        );
        assert!(
            (r.pos[0] - 108.0).abs() < 1e-4 && (r.pos[1] - 92.0).abs() < 1e-4,
            "{:?}",
            r.pos
        );
    }

    #[test]
    fn a07_0232_item_display_adds_running_spin_on_noposition_mounts() {
        // Projectile.cs:23131,23187-23190: on a NoPosition mount (52/54/55/56/61)
        // the 595/735 `AI_DisplayDoll_ItemDisplay` `position += spinningpoint`
        // stacks on the 75/161 arm's own `position += spinningpoint4`.
        let mut env = doll_env(1);
        env.hand_position = None;
        let base = DollProjDefaults {
            w: 22.0, h: 22.0, ai_style: 75, scale: 1.0, alpha: 0, draw_layer: 0,
        };
        for kind in [595u16, 735] {
            let out = ai_display_doll(kind, &base, &env, &use1(), 10.0, 1.0).unwrap();
            // MountedCenter (176,341) + spin75 (10,0) + spin_weapon (10,0).
            assert_eq!(out.center, [196.0, 341.0], "kind {kind}");
            assert!((out.rotation + std::f32::consts::FRAC_PI_2).abs() < 1e-6, "kind {kind}");
            // aiStyle 161 adds 1.5*spin75: (176,341) + 2.5*(10,0) + (10,0).
            let d161 = DollProjDefaults { ai_style: 161, ..base };
            let out = ai_display_doll(kind, &d161, &env, &use1(), 10.0, 1.0).unwrap();
            assert_eq!(out.center, [211.0, 341.0], "kind {kind} 161");
        }
        // A present HandPosition still overrides Center.
        let with_hand = doll_env(1);
        let out = ai_display_doll(595, &base, &with_hand, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(out.center, [168.0, 351.0], "hand wins");
    }

    #[test]
    fn a07_0233_g_fade_ignores_the_wrapped_anim_time() {
        // Main.cs:17422/19849-19868: Main.gFade ticks once per game update and
        // never resets at the 3600 s GlobalTimeWrappedHourly wrap (A07-0233).
        // Item 1506 (Spectre Pickaxe) is a GetAlpha ghost arm
        // (Item.cs:41437-41443), so the item-frame icon's A is g_fade.
        let (mut w, id) = te_world(395, TeKind::ItemFrame, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 1506, prefix: 0, stack: 1 }));
        let l = icon_lookups(1506, 16, 16);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let mut cx = draw_ctx(&w, &l, &a, &light, &st);
        cx.item_anim_ticks = 1500;
        let expect = crate::item::main_g_fade_ticks(1500);
        assert_ne!(expect, 0, "steady-state gFade is non-zero");
        for anim_time in [0.0f32, 3599.0, 3600.0, 7199.5] {
            cx.anim_time = anim_time;
            let q = plan_icons(&cx);
            assert_eq!(q.len(), 1);
            let alpha = (q[0].color[3] * 255.0).round() as u8;
            assert_eq!(alpha, expect, "anim_time {anim_time}");
        }
    }

    #[test]
    fn a07_0234_glowmask_frame_reads_the_item_anim_tick_not_anim_time() {
        // ItemSlot.cs:2862-2871,2900: the glowmask draws the same `frame` as the
        // base icon; `push_icon_tails` must clock it from `cx.item_anim_ticks`.
        let src = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/render/te_furniture.rs"));
        let body = src
            .split("fn push_icon_tails(")
            .nth(1)
            .and_then(|s| s.split("fn slot_kind(").next())
            .expect("push_icon_tails body");
        let head = body.split("let pulse = crate::ui::UiPulse").next().unwrap();
        assert!(head.contains("let ticks = cx.item_anim_ticks;"), "same tick as the base icon");
        let tail = body.split("let pulse = crate::ui::UiPulse").nth(1).unwrap();
        assert!(tail.contains("item_anim_frame(kind, ticks)"), "glow row on the same tick");
        let old = ["(cx.anim_time ", "* 60.0) as u32"].concat();
        assert!(!src.contains(&old), "no wrapped anim_time tick clock");
    }

    #[test]
    fn a07_0235_icon_glow_clocks_use_local_misc_counter() {
        // ItemSlot.cs:2916-2924: 3858's row is `miscCounter % 15 / 5` and the
        // 5669/5670/5671 glow tints read `Main.LocalPlayer.miscCounter`
        // (`cx.local_misc_counter`), not a clock derived from `anim_time`.
        let (mut w, id) = te_world(395, TeKind::ItemFrame, 0);
        w.tile_entities
            .set_item(id, Some(TeItem { kind: 3858, prefix: 0, stack: 1 }));
        let mut l = icon_lookups(3858, 16, 16);
        l.glow_sheets.insert(
            "Glow_233",
            SheetRect { x: 0, y: 0, width: 16, height: 30, plain_frame: (0, 0) },
        );
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let mut cx = draw_ctx(&w, &l, &a, &light, &st);
        cx.local_misc_counter = 7; // 7 % 15 / 5 = row 1
        let q = plan_icons(&cx);
        assert_eq!(q.len(), 2, "base + Glow_233");
        // row_h = 10, row 1 → sy 10, h = 10 - 2.
        assert!((q[1].uv[1] - 10.0 / 1024.0).abs() < 1e-6, "row 1: {:?}", q[1].uv);
        assert!((q[1].uv[3] - 18.0 / 1024.0).abs() < 1e-6, "{:?}", q[1].uv);
        // 5670 (Rainbow Phaseblade) glow tint follows phase_color(shoot, misc).
        let (mut w2, id2) = te_world(395, TeKind::ItemFrame, 0);
        w2.tile_entities
            .set_item(id2, Some(TeItem { kind: 5670, prefix: 0, stack: 1 }));
        let mut l2 = icon_lookups(5670, 16, 16);
        l2.glow_sheets.insert(
            "Glow_372",
            SheetRect { x: 0, y: 0, width: 16, height: 16, plain_frame: (0, 0) },
        );
        let mut cx2 = draw_ctx(&w2, &l2, &a, &light, &st);
        cx2.local_misc_counter = 50;
        let q2 = plan_icons(&cx2);
        assert_eq!(q2.len(), 3, "base + two phase-colour glow passes");
        let expect = crate::ui::slot::phase_color(1101, 50, false);
        assert_ne!(expect, crate::ui::slot::phase_color(1101, 0, false), "misc phase differs from 0");
        for i in [1usize, 2] {
            let want_a = if i == 1 { expect[3] } else { 127 };
            for ch in 0..4 {
                let b = (q2[i].color[ch] * 255.0).round() as u8;
                let want = if ch == 3 { want_a } else { expect[ch] };
                assert_eq!(b, want, "quad {i} ch {ch}: {:?}", q2[i].color);
            }
        }
    }

    #[test]
    fn a07_0236_doll_preview_uses_owner_light_reads_the_shared_table() {
        // Projectile.cs:6618,6816,7528,7545,10783,10795,10842: the preview
        // light row matches SetDefaults' usesOwnerLight (611/630/705/707/708
        // and the DefaultToSpear/DrillOrChainsaw/Shortsword families).
        for kind in [611u16, 630, 705, 707, 708] {
            assert!(doll_preview_uses_owner_light(kind), "kind {kind}");
        }
        for kind in 0u16..=1200 {
            assert_eq!(
                doll_preview_uses_owner_light(kind),
                crate::projectile::set_defaults_uses_owner_light(kind),
                "kind {kind}"
            );
        }
        assert!(!doll_preview_uses_owner_light(14));
    }

    // -- M337: A07-0237 .. A07-0240 (doll preview passes) ----------------------

    #[test]
    fn a07_0237_hsl_to_rgb_uses_double_and_bankers_rounding() {
        // `Main.cs:49226-49278`: the body runs in double and casts with
        // `Math.Round` (ties to even). Saturation == 0 rounds
        // `Luminosity * 255`: 0.5 → 127.5 → 128 (the old f32 truncation gave 127).
        assert_eq!(hsl_to_rgb(0.3, 0.0, 0.5), [128, 128, 128]);
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5), [255, 0, 0]);
        assert_eq!(hsl_to_rgb(10.0 / 90.0, 1.0, 0.5), [255, 170, 0]);
        assert_eq!(hsl_to_rgb(60.0 / 90.0, 1.0, 0.5), [0, 0, 255]);
    }

    fn m337_yoyo_lookups(kind: u16, w: u32, h: u32) -> Lookups {
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.proj_sheets.insert(
            kind,
            SheetRect { x: 0, y: 0, width: w, height: h, plain_frame: (0, 0) },
        );
        l.fishing_line = Some(SheetRect { x: 512, y: 0, width: 12, height: 12, plain_frame: (0, 0) });
        l
    }

    #[test]
    fn a07_0238_yoyo_preview_draws_the_fishing_line_from_the_doll() {
        // `Main.cs:28650-28764`: an aiStyle-99 preview draws the FishingLine
        // chain from the doll's `MountedCenter` (+ mount-52 nudge + item
        // offset) to the projectile before the base sprite.
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let l = m337_yoyo_lookups(534, 16, 16);
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = doll_env(1);
        let defs = doll_preview_defaults(534).unwrap();
        assert_eq!(defs.ai_style, 99);
        assert_eq!((defs.w, defs.h), (16.0, 16.0));
        let d = ai_display_doll(534, &defs, &env, &use1(), 10.0, 1.0).unwrap();
        assert_eq!(d.draw_layer, 7);
        // `Projectile.cs:23199-23200`: position = (center.X + 9*dir,
        // bottom.Y - 8); center = position + (16/2, 16/2) = (193, 362).
        assert_eq!(d.center, [193.0, 362.0]);
        let passes = doll_proj_passes(534, 99, &d, &env, &cx, &no_chain_sheets);
        let segs = crate::yoyo_string::string_segments(
            (env.mounted_center[0], env.mounted_center[1]),
            (d.center[0] - defs.w * 0.5, d.center[1] - defs.h * 0.5),
            defs.w,
            defs.h,
            (0.0, 0.0),
        );
        assert!(!segs.is_empty(), "the preview has a string walk");
        assert_eq!(passes.len(), segs.len() + 1, "string segments + base sprite");
        for (i, seg) in segs.iter().enumerate() {
            let p = &passes[i];
            let len = (seg.len as i32).max(0) as f32;
            assert_eq!(p.part, PlayerPart::HeldProj);
            assert_eq!(p.rotation, seg.rot);
            assert_eq!(p.size, [12.0, (seg.len as i32) as f32]);
            assert!((p.uv[0] - 512.0 / 1024.0).abs() < 1e-6, "FishingLine uv x, seg {i}");
            assert!((p.uv[2] - 524.0 / 1024.0).abs() < 1e-6, "12 px wide slice, seg {i}");
            assert!(p.uv[1].abs() < 1e-6, "source row 0, seg {i}");
            assert!((p.uv[3] - len / 1024.0).abs() < 1e-6, "segment len uv, seg {i}: {:?}", p.uv);
            let (c, s) = (seg.rot.cos(), seg.rot.sin());
            assert!((p.pos[0] - (seg.x - 6.0 * c)).abs() < 1e-4, "seg {i} x");
            assert!((p.pos[1] - (seg.y + 6.0 - 6.0 * s)).abs() < 1e-4, "seg {i} y");
        }
        // The base sprite still draws after the string.
        let base = passes.last().unwrap();
        assert_eq!(base.pos, [185.0, 354.0]);
        assert_eq!(base.size, [16.0, 16.0]);
        // `ai[0] == -2` (the dropped twin) skips the string (`Main.cs:28650`).
        let mut dropped = d;
        dropped.ai[0] = -2.0;
        assert_eq!(
            doll_proj_passes(534, 99, &dropped, &env, &cx, &no_chain_sheets).len(),
            1
        );
    }

    #[test]
    fn a07_0239_flail_chain_draws_within_four_px_and_ramps_948_links() {
        // `Main.cs:36266-36354`: `v = arm.MoveTowards(center, 4f) - center`
        // (zero within 4 px) still draws one link, and 948 ramps Chain43
        // (white) → Chain42 (min 140) → Chain41 (plain light).
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.proj_sheets.insert(
            948,
            SheetRect { x: 0, y: 200, width: 20, height: 20, plain_frame: (0, 0) },
        );
        for (i, name) in ["Chain41", "Chain42", "Chain43"].iter().enumerate() {
            l.glow_sheets.insert(
                *name,
                SheetRect { x: i as u32 * 8, y: 0, width: 8, height: 10, plain_frame: (0, 0) },
            );
        }
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let mut env = doll_env(1);
        env.arm_position = [40.0, 40.0];
        let d = DollProjDraw {
            center: [100.0, 40.0],
            rotation: 0.0,
            scale: 1.0,
            alpha: 0,
            sprite_direction: 1,
            draw_layer: 7,
            frame: 0,
            ai: [0.0; 4],
            velocity: [0.0, 0.0],
        };
        let passes = doll_proj_passes(948, 15, &d, &env, &cx, &no_chain_sheets);
        // dist 60 → num4 = 56 + 5 = 61 → links at x 100, 90, …, 40 (7) + base.
        assert_eq!(passes.len(), 8, "7 chain links + base sprite");
        let x_uv = |p: &LayerSprite| -> f32 { p.uv[0] * 1024.0 };
        for i in 0..4 {
            assert!((x_uv(&passes[i]) - 16.0).abs() < 1e-4, "link {i} Chain43");
            assert_eq!(passes[i].color, [1.0, 1.0, 1.0, 1.0], "links 0-3 white");
        }
        for i in 4..6 {
            assert!((x_uv(&passes[i]) - 8.0).abs() < 1e-4, "link {i} Chain42");
            assert!(
                passes[i].color[0] >= 140.0 / 255.0 - 1e-4
                    && passes[i].color[1] >= 140.0 / 255.0 - 1e-4
                    && passes[i].color[2] >= 140.0 / 255.0 - 1e-4,
                "link {i} min-140 floor: {:?}",
                passes[i].color
            );
        }
        assert!((x_uv(&passes[6]) - 0.0).abs() < 1e-4, "link 6 Chain41");
        // Link 6 sits at (40, 40) → tile (2, 2): plain light, no floor.
        let lc = tile_light_bytes(cx.style, cx.light, cx.anim_time, 2, 2);
        assert_eq!(passes[6].color, tint(lc), "link 6 plain light");
        for i in 0..7 {
            assert_eq!(passes[i].size, [8.0, 10.0], "link {i} box");
        }
        for i in 1..7 {
            let dx = passes[i - 1].pos[0] - passes[i].pos[0];
            assert!((dx - 10.0).abs() < 1e-3, "links spaced by the Chain43 height, link {i}: {dx}");
        }
        // Within 4 px: vector = 0, yet ONE link still draws at the centre,
        // rotated `ToRotation(0) + PI/2 = PI/2`, white Chain43.
        let near = DollProjDraw { center: [42.0, 40.0], ..d };
        let passes = doll_proj_passes(948, 15, &near, &env, &cx, &no_chain_sheets);
        assert_eq!(passes.len(), 2, "one chain link + base sprite within 4 px");
        assert!((passes[0].rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(passes[0].size, [8.0, 10.0]);
        assert!((x_uv(&passes[0]) - 16.0).abs() < 1e-4, "near link is Chain43");
        assert_eq!(passes[0].color, [1.0, 1.0, 1.0, 1.0], "near link is white");
    }

    #[test]
    fn a07_0240_preview_glow_masks_use_the_proj_frame_row() {
        // `Main.cs:32923-32925,32956-32959,32967-32970`: `y16 = num279 *
        // proj.frame` is the source row of BOTH the base sprite and the glow
        // overlays (439 Glow_35, 615 Glow_192); the old code always sampled row 0.
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.proj_sheets.insert(615, SheetRect { x: 0, y: 0, width: 68, height: 210, plain_frame: (0, 0) });
        l.proj_sheets.insert(439, SheetRect { x: 0, y: 0, width: 30, height: 360, plain_frame: (0, 0) });
        l.glow_sheets.insert("Glow_192", SheetRect { x: 100, y: 0, width: 68, height: 210, plain_frame: (0, 0) });
        l.glow_sheets.insert("Glow_35", SheetRect { x: 200, y: 0, width: 30, height: 360, plain_frame: (0, 0) });
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = doll_env(1);
        for (kind, sheet_h, frames, frame) in [(615u16, 210.0f32, 7u32, 3i32), (439, 360.0, 6, 4)] {
            let d = DollProjDraw {
                center: [176.0, 341.0],
                rotation: 0.0,
                scale: 1.0,
                alpha: 0,
                sprite_direction: 1,
                draw_layer: 7,
                frame,
                ai: [0.0; 4],
                velocity: [0.0, 0.0],
            };
            let passes = doll_proj_passes(kind, 75, &d, &env, &cx, &no_chain_sheets);
            assert_eq!(passes.len(), 2, "kind {kind}: base + glow");
            let fh = sheet_h / frames as f32;
            let sy = frame as f32 * fh;
            for (i, p) in passes.iter().enumerate() {
                assert!(
                    (p.uv[1] - sy / 1024.0).abs() < 1e-6,
                    "kind {kind} pass {i}: sy {sy}, uv {:?}",
                    p.uv
                );
                assert!(
                    (p.uv[3] - (sy + fh) / 1024.0).abs() < 1e-6,
                    "kind {kind} pass {i}: height {fh}"
                );
            }
        }
    }

    // -- AUDIT-5 C0462..C0468 ------------------------------------------------

    #[test]
    fn a5_c0462_collect_te_points_walks_entities_in_row_major_order() {
        // AUDIT-5 C0462/C0463: the Part1 points come from the placed tile
        // entities (the C# `TileEntityType<T>.Find` book) instead of a second
        // full view-cell scan with five HashSets. Row-major (y, x) order is
        // the old first-seen scan order.
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("te-order".into(), 60, 60);
        let place = |w: &mut World, x: i32, y: i32, tile_kind: u16, kind: TeKind, fx: i16, fy: i16| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: tile_kind, frame_x: fx, frame_y: fy, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities.place_unchecked(kind, x as i16, y as i16);
        };
        // Deliberately placed out of row-major order.
        place(&mut w, 20, 10, 470, TeKind::DisplayDoll, 0, 0);
        place(&mut w, 12, 14, 395, TeKind::ItemFrame, 0, 0);
        place(&mut w, 5, 14, 520, TeKind::FoodPlatter, 0, 0);
        place(&mut w, 8, 12, 471, TeKind::WeaponsRack, 0, 0);
        place(&mut w, 30, 40, 475, TeKind::HatRack, 0, 0); // outside the view rect
        // A dead-cells jar entity and an entity without an active tile anchor.
        w.tile_entities.place_unchecked(TeKind::DeadCellsDisplayJar, 3, 10);
        w.tile_entities.place_unchecked(TeKind::ItemFrame, 40, 12);
        let got = collect_te_points(&w, 0, 50, 0, 30);
        assert_eq!(
            got,
            vec![
                (TeKind::DisplayDoll, 20, 10),
                (TeKind::WeaponsRack, 8, 12),
                (TeKind::FoodPlatter, 5, 14),
                (TeKind::ItemFrame, 12, 14),
            ],
            "row-major first-seen order over live furniture entities"
        );
        // A lower-right frame cell of the item frame resolves onto the same
        // anchor (the C# `_specialPositions` dictionary dedupe): still one point.
        let i = w.index(13, 15);
        w.tiles[i] = Tile { kind: 395, frame_x: 18, frame_y: 18, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(collect_te_points(&w, 0, 50, 0, 30), got);
    }

    #[test]
    fn a5_c0463_collect_te_points_has_no_per_cell_view_scan() {
        // Source guard: no `[HashSet; 5]` and no double `for ty` / `for tx`
        // scan over the view cells in the live Part1 collection.
        let src = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/render/te_furniture.rs"));
        let code = &src[..src.find("#[cfg(test)]").expect("the test module")];
        let body = code
            .split("pub(crate) fn collect_te_points(")
            .nth(1)
            .and_then(|s| s.split("\n}").next())
            .expect("collect_te_points body");
        assert!(!body.contains("HashSet"), "no per-kind hash sets");
        assert!(!body.contains("for ty in"), "no view-cell scan");
        assert!(body.contains("tile_entities.entities()"), "walks the TE book");
        assert!(!code.contains("use std::collections::HashSet"), "import removed");
    }

    #[test]
    fn a5_c0464_glow_mask_name_is_stack_formatted_and_icons_do_not_allocate() {
        // AUDIT-5 C0464: `Glow_{id}` is written into a stack buffer instead of
        // `format!` per icon per frame.
        let mut buf = [0u8; 16];
        assert_eq!(glow_mask_name(372, &mut buf), Some("Glow_372"));
        assert_eq!(glow_mask_name(0, &mut buf), Some("Glow_0"));
        assert_eq!(glow_mask_name(9, &mut buf), Some("Glow_9"));
        assert_eq!(glow_mask_name(-32768, &mut buf), Some("Glow_-32768"));
        let src = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/render/te_furniture.rs"));
        let code = &src[..src.find("#[cfg(test)]").expect("the test module")];
        assert!(!code.contains("format!(\"Glow_"), "no glow name heap String");
        assert!(code.contains("glow_mask_name(def.glow_mask"), "icon tails use the stack name");
    }

    #[test]
    fn a5_c0465_doll_preview_color_has_missing_get_alpha_arms() {
        // Projectile.GetAlpha arms missing from the preview colour port:
        // 611 (:80854), 913 (:80761), 933/1001/1100 (:80726+tail), 948
        // (:80822), 342 (:80830), 636 (:80834), 707 (:80903), 546/553
        // (:80920/:80924), 554 (:80874), 1024 (:80999), 431/432 (:81185),
        // 130 (:81393), 912 (:80785).
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let l = Lookups::default();
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let env = doll_env(1);
        let d0 = DollProjDraw {
            center: [178.0, 337.0],
            rotation: 0.0,
            scale: 1.0,
            alpha: 0,
            sprite_direction: 1,
            draw_layer: 0,
            frame: 0,
            ai: [0.0; 4],
            velocity: [0.0, 0.0],
        };
        let full = DollProjDraw { alpha: 255, ..d0 };
        // 611 (Solar Eruption): constant (255,255,255,200) even at alpha 255
        // (SetDefaults alpha = 255 made the generic fade fully transparent).
        assert_eq!(doll_preview_color(611, &full, &env, &cx), [255, 255, 255, 200]);
        assert_eq!(doll_preview_color(611, &d0, &env, &cx), [255, 255, 255, 200]);
        // Self-lit constants.
        assert_eq!(doll_preview_color(130, &full, &env, &cx), [255, 255, 255, 175]);
        assert_eq!(doll_preview_color(546, &full, &env, &cx), [255, 200, 255, 200]);
        assert_eq!(doll_preview_color(553, &full, &env, &cx), [255, 255, 200, 200]);
        assert_eq!(doll_preview_color(554, &full, &env, &cx), [200, 200, 200, 200]);
        assert_eq!(doll_preview_color(948, &full, &env, &cx), [255, 255, 255, 255]);
        let d64 = DollProjDraw { alpha: 64, ..d0 };
        let fade = 191.0f32 / 255.0;
        let white = (255.0 * fade) as u8;
        // Color.White * Opacity (all four channels).
        assert_eq!(doll_preview_color(913, &d64, &env, &cx), [white, white, white, white]);
        assert_eq!(doll_preview_color(1024, &d64, &env, &cx), [white, white, white, white]);
        // 933/1100: White * Opacity assigned to newColor, then the generic
        // tail multiplies RGB by Opacity again; A = newColor.A - alpha.
        let r = (white as f32 * fade) as u8;
        let want_a = (i32::from(white) - 64).clamp(0, 255) as u8;
        assert_eq!(doll_preview_color(933, &d64, &env, &cx), [r, r, r, want_a]);
        assert_eq!(doll_preview_color(1100, &d64, &env, &cx), [r, r, r, want_a]);
        // 707 group: (255 - alpha) grey with A = 255 - alpha.
        assert_eq!(doll_preview_color(707, &d64, &env, &cx), [191, 191, 191, 191]);
        // 636: (255 - alpha) RGB, A = 64 - alpha / 4.
        assert_eq!(doll_preview_color(636, &d64, &env, &cx), [191, 191, 191, 64 - 64 / 4]);
        // 431/432: (250,250,250,255 - alpha).
        assert_eq!(doll_preview_color(432, &d64, &env, &cx), [250, 250, 250, 191]);
        // 342: Lerp(light, White, 0.75) * Opacity.
        let lc = tile_light_bytes(cx.style, cx.light, cx.anim_time, 11, 21);
        let lw = [
            (lc[0] as f32 + (255.0 - lc[0] as f32) * 0.75) as u8,
            (lc[1] as f32 + (255.0 - lc[1] as f32) * 0.75) as u8,
            (lc[2] as f32 + (255.0 - lc[2] as f32) * 0.75) as u8,
        ];
        assert_eq!(
            doll_preview_color(342, &d64, &env, &cx),
            [
                (lw[0] as f32 * fade) as u8,
                (lw[1] as f32 * fade) as u8,
                (lw[2] as f32 * fade) as u8,
                (255.0 * fade) as u8,
            ]
        );
        // 912: Lerp(newColor, White, 0.25), A = 255.
        let lw25 = [
            (lc[0] as f32 + (255.0 - lc[0] as f32) * 0.25) as u8,
            (lc[1] as f32 + (255.0 - lc[1] as f32) * 0.25) as u8,
            (lc[2] as f32 + (255.0 - lc[2] as f32) * 0.25) as u8,
        ];
        assert_eq!(doll_preview_color(912, &d0, &env, &cx), [lw25[0], lw25[1], lw25[2], 255]);
    }

    #[test]
    fn a5_c0466_doll_spear_preview_uses_the_corner_pivot() {
        // Main.cs:35480-35484 -> DrawProj_Spear (Main.cs:36168-36243):
        // owner facing right -> FlipHorizontally + origin (Width, 0);
        // facing left -> no flip + origin (0, 0).
        let l = Lookups::default();
        let env_r = doll_env(1);
        let env_l = doll_env(-1);
        let defs = doll_preview_defaults(46).expect("Dark Lance 46 defaults");
        assert_eq!(defs.ai_style, 19);
        let d_r = ai_display_doll(46, &defs, &env_r, &use1(), 10.0, 1.0).unwrap();
        let d_l = ai_display_doll(46, &defs, &env_l, &use1(), 10.0, 1.0).unwrap();
        let base = ([0.0, 0.0, 0.1, 0.1], 40.0, 28.0);
        let p = doll_proj_pose(46, 19, &d_r, &env_r, &l, base);
        assert_eq!(p.origin, [40.0, 0.0], "facing right: (Width, 0)");
        assert!(p.flip, "facing right flips horizontally");
        assert_eq!(p.center, d_r.center);
        assert!(
            (p.rotation - (std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4
                - std::f32::consts::FRAC_PI_2)).abs() < 1e-5,
            "rotation stays AI_DisplayDoll case 19's PI/4: {}",
            p.rotation
        );
        let p = doll_proj_pose(46, 19, &d_l, &env_l, &l, base);
        assert_eq!(p.origin, [0.0, 0.0], "facing left: corner (0, 0)");
        assert!(!p.flip);
        assert!(
            (p.rotation - (std::f32::consts::PI + std::f32::consts::FRAC_PI_2
                + std::f32::consts::FRAC_PI_4)).abs() < 1e-5,
            "left-facing spear rotation: {}",
            p.rotation
        );
    }

    #[test]
    fn a5_c0467_doll_chain_previews_draw_links_before_the_base_sprite() {
        // Main.cs:29785-30346: Anchor 383 (Chain34), Chain Knife 273 (Chain23),
        // Chain Guillotines 481 (Chain40, 3 links on the doll), Golem Fist 262
        // (Chain22), KO Cannon 271 (Chain18) and the aiStyle-13 `Chain` walk.
        let (w, _) = te_world(470, TeKind::DisplayDoll, 0);
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        for kind in [383u16, 273, 481, 262, 271, 23] {
            l.proj_sheets.insert(
                kind,
                SheetRect { x: 0, y: 0, width: 20, height: 20, plain_frame: (0, 0) },
            );
        }
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        let mut env = doll_env(1);
        env.arm_position = [176.0, 341.0];
        let sheets: Vec<(&str, [f32; 4], f32, f32)> = vec![
            ("Chain34", [0.5, 0.0, 0.5 + 16.0 / 1024.0, 16.0 / 1024.0], 16.0, 16.0),
            ("Chain23", [0.4, 0.0, 0.4 + 12.0 / 1024.0, 10.0 / 1024.0], 12.0, 10.0),
            ("Chain40", [0.3, 0.0, 0.3 + 14.0 / 1024.0, 14.0 / 1024.0], 14.0, 14.0),
            ("Chain22", [0.2, 0.0, 0.2 + 12.0 / 1024.0, 12.0 / 1024.0], 12.0, 12.0),
            ("Chain18", [0.1, 0.0, 0.1 + 12.0 / 1024.0, 12.0 / 1024.0], 12.0, 12.0),
            ("Chain", [0.0, 0.0, 10.0 / 1024.0, 10.0 / 1024.0], 10.0, 10.0),
        ];
        let sheet = |name: &str| -> Option<([f32; 4], f32, f32)> {
            sheets.iter().find(|s| s.0 == name).map(|s| (s.1, s.2, s.3))
        };
        let d = DollProjDraw {
            center: [100.0, 100.0],
            rotation: 0.0,
            scale: 1.0,
            alpha: 0,
            sprite_direction: 1,
            draw_layer: 7,
            frame: 0,
            ai: [0.0; 4],
            velocity: [1.0, 0.0],
        };
        // 383 Anchor: Chain34 links before the base sprite.
        let passes = doll_proj_passes(383, 3, &d, &env, &cx, &sheet);
        assert!(passes.len() > 2, "383 draws chain links + base, got {}", passes.len());
        assert_eq!(passes.last().unwrap().size, [20.0, 20.0], "base sprite last");
        for p in &passes[..passes.len() - 1] {
            assert_eq!(p.size, [16.0, 16.0], "Chain34 link size");
            assert!((p.uv[0] - 0.5).abs() < 1e-6, "Chain34 uv");
        }
        // 273 Chain Knife: Chain23, target GetArmPosition, min 10 px.
        let passes = doll_proj_passes(273, 13, &d, &env, &cx, &sheet);
        assert!(passes.len() > 2, "273 draws Chain23 links + base");
        assert_eq!(passes.last().unwrap().size, [20.0, 20.0]);
        for p in &passes[..passes.len() - 1] {
            assert_eq!(p.size, [12.0, 10.0], "Chain23 link size");
        }
        // 481 Chain Guillotines: flag limits the Chain40 walk to 3 links.
        let passes = doll_proj_passes(481, 13, &d, &env, &cx, &sheet);
        assert_eq!(passes.len(), 4, "481: 3 Chain40 links + base sprite");
        for p in &passes[..3] {
            assert_eq!(p.size, [14.0, 14.0], "Chain40 link size");
        }
        // 262 / 271 / aiStyle-13 23: each walks its own sheet.
        let passes = doll_proj_passes(262, 13, &d, &env, &cx, &sheet);
        assert!(passes.len() > 2);
        assert!((passes[0].uv[0] - 0.2).abs() < 1e-6, "262 Chain22");
        let passes = doll_proj_passes(271, 13, &d, &env, &cx, &sheet);
        assert!(passes.len() > 2);
        assert!((passes[0].uv[0] - 0.1).abs() < 1e-6, "271 Chain18");
        let defs23 = doll_preview_defaults(23).expect("Harpoon 23 defaults");
        assert_eq!(defs23.ai_style, 13);
        let passes = doll_proj_passes(23, 13, &d, &env, &cx, &sheet);
        assert!(passes.len() > 2);
        assert!(passes[0].uv[0].abs() < 1e-6, "aiStyle-13 Chain");
        // Without a sheet resolver the chain arms add nothing (base only).
        let passes = doll_proj_passes(383, 3, &d, &env, &cx, &no_chain_sheets);
        assert_eq!(passes.len(), 1, "no Chain34 sheet -> base sprite only");
    }

    #[test]
    fn a5_c0468_doll_held_item_light_matches_item_check_emitter() {
        // TEDisplayDoll.cs:458-460: `ItemCheck_EmitHeldItemLight(item)` after
        // the synthetic player reset — a doll holding a torch emits its light.
        let (mut w, _id) = te_world(470, TeKind::DisplayDoll, 0);
        let equip: [Option<TeItem>; 9] = Default::default();
        let dye: [Option<TeItem>; 9] = Default::default();
        let Some(e) = w.tile_entities.get_at_mut(10, 20) else {
            panic!("the placed display doll");
        };
        e.data = TeData::DisplayDoll {
            equip,
            dye,
            misc: Some(item(8)), // Torch
            pose: 0,
        };
        let mut l = Lookups::default();
        l.atlas_size = (1024, 1024);
        l.item_icons.insert(
            8,
            SheetRect { x: 0, y: 0, width: 16, height: 16, plain_frame: (0, 0) },
        );
        let a = test_assets();
        let light = LightMap::default();
        let st = style();
        let params = tr_core::lighting::LightParams {
            sky: [1.0; 3],
            mouse_text_color: 255,
            ..Default::default()
        };
        let zones = tr_core::scene::Zones::default();
        {
            let cx = draw_ctx(&w, &l, &a, &light, &st);
            let lights = doll_held_lights(&cx, zones, &params);
            assert!(!lights.is_empty(), "a torch-holding doll emits light");
            assert!(lights.iter().all(|&(_, _, rgb)| rgb.iter().any(|&c| c > 0.0)));
        }
        // An empty-handed doll emits nothing.
        let Some(e) = w.tile_entities.get_at_mut(10, 20) else {
            panic!("the placed display doll");
        };
        e.data = TeData::DisplayDoll { equip, dye, misc: None, pose: 0 };
        let cx = draw_ctx(&w, &l, &a, &light, &st);
        assert!(doll_held_lights(&cx, zones, &params).is_empty());
    }
}
