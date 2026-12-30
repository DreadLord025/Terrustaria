//! The in-world mouse-over pass — `Main.DrawMouseOver` (`Main.cs:44004-44122`,
//! interface layer 39 `DrawInterface_39_MouseOver`, `:46311-46325`) and its
//! NPC half `Main.HoverOverNPCs` (`:44124-44253`). W4-g53 doc-sweep lane 10.
//!
//! Three hover texts, all through `MouseTextHackZoom` → the plain
//! `MouseTextInner` arm (`Main.cs:20468-20611` — NO box, the box is the
//! `HoverItem.type > 0` tooltip path, `:20499-20503`):
//! - a dropped item under the pointer prints `AffixName + " (stack)"` in
//!   its rare colour (`:44017-44046`);
//! - a stealthed remote player (`stealth > 0.5`) prints
//!   `name: statLife/statLifeMax2` (+ `Game.PvPFlag` while hostile) in the
//!   difficulty colour (`:44048-44071`);
//! - an NPC under the pointer prints `GivenOrTypeName` plus
//!   `": life/lifeMax"` while the carrier shows life (`:44226-44242`).
//!
//! The `Main.mouseText` priority chain (`:46935` clears it in layer 24,
//! `:46353` sets it for a carried mouse item, `:44017` gates the item walk
//! on `!mouseText`, `:44055` the player arm, `:44226` the NPC text on
//! `flag && !mouseText`): the
//! port's `draw_hud` slot tooltips / PVP / housing texts are the earlier
//! claimants, so this pass runs only when none of them drew.
//!
//! Unported halves (documented): the sign hover
//! (`:44074-44120`, claim f22b), the elder-slime transform arm
//! (`:44155-44180`, no kind 685), the `cursorItemIcon*` interact-icon
//! family (`:44031`, `:44159-44161`, `:44228` — the whole
//! `DrawInterface_40_InteractItemIcon` layer is unported), and the
//! smart-interact / stinky / projectile-651 / mouseInterface gates of the
//! talk arm (`:44183-44203`) — the talk route itself already lives in
//! `world_sim::npcs::talk_to_npc`.

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::item::ItemDrop;
use crate::npc::Npc;
use crate::ui::{text, tooltip, tooltip_lines2, UiPulse};

/// `Main.cs:44007-44008`: the 1x1 world-pixel mouse rect
/// (`Main.MouseScreen + Main.screenPosition` under the world zoom); the
/// `Rectangle` is built with `(int)vector.X`/`(int)vector.Y`, so both
/// coordinates are truncated here.
///
/// `SetZoom_World` (`PlayerInput.cs:2547-2551`) restores the raw
/// `_originalScreenWidth/Height` and `_originalMouseX/Y` (`:2553-2561`),
/// then `SetZoom_MouseInWorld` (`:2563-2573`) builds
/// `screen/2 + (origMouse - screen/2) / RenderZoom` and truncates that
/// SCREEN-SPACE sum to the int `Main.mouseX/Y`; `DrawMouseOver`
/// (`Main.cs:44007-44008`) then adds the int top-left `screenPosition` and
/// truncates the world sum. The port's `camera` is the view centre
/// (`screenPosition + screen/2`), so `ReverseGravitySupport(MouseScreen) +
/// screenPosition` is `mouse_screen + camera - screen/2`.
/// `ReverseGravitySupport` (`Main.cs:3358-3366`, the `gravDir == -1` Y
/// mirror) runs before the `screenPosition` add when `grav_dir == -1`
/// (A08-0172 / `Main.cs:2947-2953`, `:44007-44008`).
pub fn mouse_world_point(
    mouse: Vec2,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    grav_dir: f32,
) -> Vec2 {
    let half = screen * 0.5;
    // `vector6 = vector - screenPosition + vector4 * num` (`PlayerInput.cs:2571`)
    // = `screen/2 + (origMouse - screen/2) / RenderZoom`; `(int)` at `:2572-2573`
    // truncates the screen-space sum, not the bare zoom offset (c2623).
    let sx = (half.x + (mouse.x - half.x) / zoom) as i32 as f32;
    let mut sy = (half.y + (mouse.y - half.y) / zoom) as i32 as f32;
    if grav_dir == -1.0 {
        // `ReverseGravitySupport(MouseScreen)`: `pos.Y = screenHeight - pos.Y`
        // (`Main.cs:3364`, `:44007`).
        sy = screen.y - sy;
    }
    // `(int)(MouseScreen + screenPosition)` (`Main.cs:44008`).
    Vec2::new(
        (sx + camera.x - half.x) as i32 as f32,
        (sy + camera.y - half.y) as i32 as f32,
    )
}

/// `Item.GetDrawHitbox(type, null).Size()` (`Item.cs:49595-49631`): the hover
/// box is the item FRAME, not the whole sheet — food `Frame(1, 3, 0, 1)` (the
/// middle third, `:49602-49605`), 75's `Frame(1, 8)` (`:49608-49609`), the
/// 520/521/547/548/549/575/3453-3455/3580/3581/4068-4070 `Frame(1, 4)` strip
/// (`:49610-49624`), else the `itemAnimations` frame (`:49626-49630`).
/// `Utils.Frame` divides the native size (`Utils.cs:1344-1349`). Delegated to
/// the shared `crate::ui::slot::item_draw_hitbox_size` so the cursor interact
/// icon and this world hover cannot drift; with no atlas icon the 16x16 `WorldItem` box
/// stands in (`WorldItem.cs:138` — `width = height = 16`).
fn draw_hitbox_size(kind: u16, lookups: &assets::Lookups) -> (f32, f32) {
    crate::ui::slot::item_draw_hitbox_size(lookups, kind).unwrap_or((16.0, 16.0))
}

/// The dropped item's hover rect (`Main.cs:44027-44029`):
/// `Item.GetDrawHitbox(type)` bottom-centred on `item.Bottom`, with the
/// `(int)` cast applied AFTER the subtraction (unlike the grab rect's
/// `(int)position - range`, `Player.cs:34926`). With no atlas icon the 16x16
/// `WorldItem` box stands in (`WorldItem.cs:138` — `width = height = 16`),
/// bottom-centred the same.
pub fn drop_hover_rect(drop: &ItemDrop, lookups: &assets::Lookups) -> [f32; 4] {
    let (w, h) = draw_hitbox_size(drop.kind, lookups);
    // `item.Bottom` = position + (width/2, height) (`Entity.cs`), the
    // port's box top-left + SIZE.
    let bottom_x = drop.pos.x + crate::item::SIZE * 0.5;
    let bottom_y = drop.pos.y + crate::item::SIZE;
    [
        (bottom_x - w * 0.5) as i32 as f32,
        (bottom_y - h) as i32 as f32,
        w,
        h,
    ]
}

/// The expert rarity's `-12` (`Main.cs:44037-44041`): its colour is the
/// animated `Main.DiscoR/G/B` (`:20542-20545`), which only the draw pass can
/// read. [`drop_hover_text`] hands this sentinel back — no channel of a real
/// colour is negative — and [`draw_hover_text`] substitutes `UiPulse::disco`
/// for it.
pub const DISCO_RARE_COLOR: [f32; 4] = [-12.0, -12.0, -12.0, -12.0];

/// `Main.cs:44032-44041`: the hover text — `inner.AffixName()` plus
/// `" (stack)"` above one, and the rare colour. The expert override is
/// `rare = inner.rare; if (inner.expert) rare = -12;` (`:44037-44041`); -12
/// is the animated `Main.DiscoR/G/B` (`:20542-20545`), so it comes back as
/// [`DISCO_RARE_COLOR`] for the draw pass to resolve. `rare == -13` is the
/// master-rarity pulse `(255, masterColor * 200, 0)` (`:20538-20541`, the
/// `tooltip_lines2::tooltip_name_color` `-13` arm); [`drop_hover_text`] reads
/// the stock `masterColor = 1` (`TooltipWorld::STOCK`), while
/// [`drop_hover_text_with_world`] takes the live clock (c2624).
pub fn drop_hover_text(drop: &ItemDrop) -> (String, [f32; 4]) {
    drop_hover_text_with_world(drop, &tooltip_lines2::TooltipWorld::STOCK)
}

/// [`drop_hover_text`] with the live world clocks: `world.master_color` is
/// `Main.masterColor` (`Main.cs:1334`, `:18505-18515`), read by
/// `MouseTextInner`'s `num == -13` arm `(byte)(255f * num3),
/// (byte)(masterColor * 200f * num3), 0, mouseTextColor` (`:20538-20541`).
/// `world.disco` is `Main.DiscoR/G/B`; the expert `-12` arm keeps returning
/// the [`DISCO_RARE_COLOR`] sentinel (`draw_hover_text` resolves it from
/// `UiPulse::disco`).
///
/// c2624: the live draw call (`ui/mod.rs:2839`) passes only `ItemDrop`; it
/// must pass its `tooltip_world` here for the pulsing master colour
/// (cross-file follow-up — `TooltipWorld::STOCK` yields masterColor = 1).
pub fn drop_hover_text_with_world(
    drop: &ItemDrop,
    world: &tooltip_lines2::TooltipWorld,
) -> (String, [f32; 4]) {
    let mut name = crate::lang::prefixed_item_name(drop.kind, drop.prefix);
    if drop.count > 1 {
        name = format!("{name} ({})", drop.count);
    }
    // A08-0147 — `rare = inner.rare; if (inner.expert) rare = -12;`
    // (`:44037-44041`): `inner` is the prefixed INSTANCE, so `Item.Prefix`
    // (`Item.cs:582-608`) already shifted its rare (through
    // `prefixed_stats_of`); only the base row's `expert` flag forces -12.
    let rare = if crate::registry::expert(drop.kind) {
        -12
    } else {
        crate::registry::item(drop.kind).map_or_else(
            || crate::registry::rare(drop.kind),
            |d| crate::prefix::prefixed_stats_of(d, drop.prefix).rare,
        )
    };
    let color = if rare == -12 {
        DISCO_RARE_COLOR
    } else {
        // `-13` (`:20538-20541`) / static rarities via the full
        // `GetItemNameColor` table (`Main.cs:20955-21027`).
        tooltip_lines2::tooltip_name_color(rare, false, 0, world)
    };
    (name, color)
}

/// The first dropped item whose hover rect contains the world mouse point
/// (`Main.cs:44017-44046`'s walk, `break` on the first hit).
pub fn hovered_drop<'a>(
    items: &'a [ItemDrop],
    lookups: &assets::Lookups,
    mouse_world: Vec2,
) -> Option<&'a ItemDrop> {
    items.iter().find(|it| {
        let r = drop_hover_rect(it, lookups);
        // `Rectangle.Intersects` (`:44029`) — the 1x1 mouse rect against
        // the frame box; the right/bottom edges are exclusive.
        mouse_world.x >= r[0]
            && mouse_world.x < r[0] + r[2]
            && mouse_world.y >= r[1]
            && mouse_world.y < r[1] + r[3]
    })
}

/// `Main.cs:44048-44071`: the stealthed-remote-player arm of
/// `DrawMouseOver` — the first peer (`j = 0..254` slot order = ascending
/// peer id here) with `active && !dead && !ShouldNotDraw && stealth > 0.5`
/// whose `32x48` rect (`position.X + width/2 - 16`, `position.Y + height - 48`)
/// holds the pointer. `ShouldNotDraw` (`invis && itemAnimation == 0`,
/// `Player.cs:3989-4003`; `invis` is set by the Invisibility buff 10,
/// `Player.cs:10064-10067`) hides a peer that is not animating (A08-0410);
/// a live remote peer is never a display doll or hat-rack doll, so the
/// exemption arms never apply.
pub fn hovered_remote_player<'a>(
    remote_players: &'a std::collections::HashMap<u32, crate::net::PlayerNet>,
    mouse_world: Vec2,
) -> Option<&'a crate::net::PlayerNet> {
    let mut ids: Vec<u32> = remote_players.keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter()
        .map(|id| &remote_players[&id])
        .find(|rp| {
            if !rp.active
                || rp.dead
                || (rp.has_live_buff(10) && rp.item_animation == 0)
                || !(rp.stealth > 0.5)
            {
                return false;
            }
            let (_, _, w, h) = rp.hitbox();
            let rx = (rp.x + w as f32 * 0.5 - 16.0) as i32 as f32;
            let ry = (rp.y + h as f32 - 48.0) as i32 as f32;
            mouse_world.x >= rx
                && mouse_world.x < rx + 32.0
                && mouse_world.y >= ry
                && mouse_world.y < ry + 48.0
        })
}

/// `Main.cs:44058-44068`: the stealthed player's hover text —
/// `name + ": " + max(0, statLife) + "/" + statLifeMax2`, `" " +
/// Game.PvPFlag` while `hostile`, through `MouseTextHackZoom(text2, 0,
/// difficulty)`: rarity 0 with the character's difficulty colour
/// (`Main.cs:20602-20609`, `diff` 1/2 = `Main.mcColor`/`Main.hcColor`).
pub fn remote_player_hover_text(rp: &crate::net::PlayerNet) -> (String, [f32; 4]) {
    let life = rp.hp.max(0);
    let mut label = format!("{}: {}/{}", rp.name, life, rp.stat_life_max2);
    if rp.hostile {
        label.push(' ');
        label.push_str(&crate::lang::text("Game.PvPFlag"));
    }
    let color = tooltip_lines2::tooltip_name_color(
        0,
        false,
        rp.difficulty.clamp(0, 255) as u8,
        &tooltip_lines2::TooltipWorld::STOCK,
    );
    (label, color)
}

/// The NPC hover box (`Main.cs:44138`): the frame rect bottom-centred on
/// `nPC.Bottom` — `(int)Bottom.X - frame.Width/2, (int)Bottom.Y -
/// frame.Height`, where `frame` is the sprite cell (`NPC.cs:17830`:
/// `(0, 0, sheet.Width, sheet.Height / npcFrameCount)`, cf.
/// `ui::bestiary::npc_frame_size`). This entry point keeps the `Npc::size()`
/// hitbox stand-in (the `bubble_npc` convention, `ui/npc_chat.rs`);
/// [`npc_hover_rect_with_lookups`] is the sprite-cell form the live
/// `ui::draw_hud` caller uses (`ui/mod.rs:2670`). The special boxes:
/// types 87-92 (the Scutlix/saucer family) a 64x64 centred box
/// (`:44139-44142`), 677 a 20x20 (`:44143-44146`), 695/696 a 60x40
/// bottom-offset box (`:44147-44150`) — none of those kinds ship, so the
/// arms ride the net id for when they do. Their centres are `nPC.Center` /
/// `nPC.Bottom`, i.e. the HITBOX, never the frame.
pub fn npc_hover_rect(n: &Npc) -> [f32; 4] {
    npc_hover_rect_at(n, Vec2::ZERO)
}

/// [`npc_hover_rect`] with the `nPC.netOffset` shift applied from a caller
/// offset instead of cloning the NPC (`Main.cs:44137`/`:44251`).
fn npc_hover_rect_at(n: &Npc, offset: Vec2) -> [f32; 4] {
    npc_hover_box(n, n.size(), offset)
}

/// The lookups-carrying frame form of [`npc_hover_rect`]: the default arm
/// takes the loaded sheet's cell `(sheet.Width, sheet.Height /
/// npcFrameCount)` (`NPC.cs:17830`) and falls back to the SetDefaults
/// hitbox while the sheet is absent.
pub fn npc_hover_rect_with_lookups(n: &Npc, lookups: &assets::Lookups) -> [f32; 4] {
    npc_hover_rect_with_lookups_at(n, lookups, Vec2::ZERO)
}

/// [`npc_hover_rect_with_lookups`] with the `netOffset` shift.
fn npc_hover_rect_with_lookups_at(
    n: &Npc,
    lookups: &assets::Lookups,
    offset: Vec2,
) -> [f32; 4] {
    npc_hover_box(n, npc_sprite_cell(n, lookups).unwrap_or_else(|| n.size()), offset)
}

/// The NPC sprite cell (`NPC.cs:17830`): the loaded `NPC_<net_id>` draw
/// sheet's width and its row height (`TextureAssets.Npc[type].Height() /
/// Main.npcFrameCount[type]`, the same integer division
/// `ui::bestiary::npc_frame_size` performs). Resolved from
/// [`assets::Lookups::npc_draw_sheets`] by the kind's draw sheet id
/// (`render::entities::texture_net_id`), not from the bestiary card table:
/// Hide kinds (261/384/595 …) still draw their own sheet (c3821).
/// `None` while the sheet is absent (the hitbox fallback).
fn npc_sprite_cell(n: &Npc, lookups: &assets::Lookups) -> Option<(f32, f32)> {
    let id = crate::render::entities::texture_net_id(n.kind);
    let sheet = lookups.npc_draw_sheets.get(&id)?;
    let rows = crate::render::entities::npc_rows(id).max(1);
    Some((sheet.width as f32, (sheet.height / rows) as f32))
}

fn npc_hover_box(n: &Npc, cell: (f32, f32), offset: Vec2) -> [f32; 4] {
    // `nPC.Center` / `nPC.Bottom` are the HITBOX width/height (the frame
    // only sizes the returned rect's default arm). `Main.cs:44137` adds
    // `nPC.netOffset` to `nPC.position` in place; the port adds it here so
    // the per-frame hover walk never clones the NPC.
    let (w, h) = n.size();
    let x = n.x + offset.x;
    let y = n.y + offset.y;
    let id = n.kind.net_id();
    if (87..=92).contains(&id) {
        // `:44141` — centre + (width/2 − 32, height/2 − 32), 64x64.
        return [
            (x + w * 0.5 - 32.0) as i32 as f32,
            (y + h * 0.5 - 32.0) as i32 as f32,
            64.0,
            64.0,
        ];
    }
    if id == 677 {
        // `Utils.CenteredRectangle(nPC.Center, (20, 20))`.
        return [
            (x + w * 0.5 - 10.0) as i32 as f32,
            (y + h * 0.5 - 10.0) as i32 as f32,
            20.0,
            20.0,
        ];
    }
    if id == 696 || id == 695 {
        // `Utils.CenteredRectangle(Bottom - (direction * -10, 20), (60, 40))`.
        let bx = x + w * 0.5 - (n.facing as f32 * -10.0);
        let by = y + h - 20.0;
        return [
            (bx - 30.0) as i32 as f32,
            (by - 20.0) as i32 as f32,
            60.0,
            40.0,
        ];
    }
    let (cw, ch) = cell;
    // `(int)nPC.Bottom.X - nPC.frame.Width / 2` and `(int)nPC.Bottom.Y -
    // nPC.frame.Height` (`:44138`) — Bottom from the hitbox, the frame
    // terms from the sprite cell.
    [
        (x + w * 0.5) as i32 as f32 - (cw as i32 / 2) as f32,
        (y + h) as i32 as f32 - ch,
        cw,
        ch,
    ]
}

/// `Main.cs:44153`: the hover-text exclusion gate — the buried mimics
/// (85/341/629) and aiStyle 87 hide while `ai[0] == 0`, 694 while
/// `ai[3] == 3`, and 690/488 never show. The port ships 85
/// (BrainScrambler) and 341 (PresentMimic); the rest ride the net id.
pub(crate) fn npc_hover_excluded(n: &Npc) -> bool {
    let id = n.kind.net_id();
    if (id == 85 || id == 341 || id == 629 || n.kind.ai_style() == 87) && n.ai[0] == 0.0 {
        return true;
    }
    if id == 694 && n.ai[3] == 3.0 {
        return true;
    }
    id == 690 || id == 488
}

/// The NPC hover pick (`Main.cs:44128-44252`'s walk): the first NPC that
/// `NPC.CurrentlyShimmerTransparent` (`NPC.cs:92253-92264`) does not hide,
/// whose hover box contains the pointer and that passes the exclusion gate.
/// `detect_creature` is the perspective player's
/// `Main.SceneMetrics.PerspectivePlayer.detectCreature` (`NPC.cs:92277-92280`):
/// while the Hunter Potion is active a shimmered hostile NPC is not
/// transparent and stays hoverable (c23552-c23554). The `netOffset` shift
/// (`:44137`/`:44251`) is applied from `n.net_offset` without cloning the NPC
/// (A05-C0540).
pub fn hovered_npc(npcs: &[Npc], mouse_world: Vec2) -> Option<usize> {
    hovered_npc_in(npcs, mouse_world, None, false)
}

/// The lookups-carrying form of [`hovered_npc`]: the hover box is the
/// sprite cell (`NPC.cs:17830`), not the SetDefaults hitbox — the
/// `ui::draw_hud` caller passes the lookups and the live Hunter Potion flag
/// through [`hovered_npc_with_lookups_and_hunter`].
pub fn hovered_npc_with_lookups(
    npcs: &[Npc],
    mouse_world: Vec2,
    lookups: &assets::Lookups,
) -> Option<usize> {
    hovered_npc_in(npcs, mouse_world, Some(lookups), false)
}

/// [`hovered_npc_with_lookups`] with the perspective player's
/// `Player.detect_creature` (`Main.SceneMetrics.PerspectivePlayer.
/// detectCreature`, `NPC.cs:92277-92280`): feeds
/// `NPC.CurrentlyShimmerTransparent`'s hunter-potion arm (`NPC.cs:92253-92264`).
pub fn hovered_npc_with_lookups_and_hunter(
    npcs: &[Npc],
    mouse_world: Vec2,
    lookups: &assets::Lookups,
    detect_creature: bool,
) -> Option<usize> {
    hovered_npc_in(npcs, mouse_world, Some(lookups), detect_creature)
}

fn hovered_npc_in(
    npcs: &[Npc],
    mouse_world: Vec2,
    lookups: Option<&assets::Lookups>,
    detect_creature: bool,
) -> Option<usize> {
    npcs.iter().position(|n| {
        // `:44131` — active && !CurrentlyShimmerTransparent (`NPC.cs:92253-92264`,
        // reused from `tr_core::shimmer::currently_shimmer_transparent`).
        let cs_id = n.kind.cs_id();
        let catch_item = crate::bug_net::catch_item(cs_id as i32, n.ai[2]);
        let damage = n.damage_override.unwrap_or_else(|| n.kind.contact_damage());
        if n.hp <= 0
            || tr_core::shimmer::currently_shimmer_transparent(
                n.shimmer_transparency,
                detect_creature,
                cs_id,
                n.friendly,
                catch_item,
                damage,
                n.max_hp,
            )
        {
            return false;
        }
        if npc_hover_excluded(n) {
            return false;
        }
        let r = match lookups {
            Some(l) => npc_hover_rect_with_lookups_at(n, l, n.net_offset),
            None => npc_hover_rect_at(n, n.net_offset),
        };
        // `Rectangle.Intersects` (`:44151`) — the 1x1 mouse rect against
        // the frame box; the right/bottom edges are exclusive.
        mouse_world.x >= r[0]
            && mouse_world.x < r[0] + r[2]
            && mouse_world.y >= r[1]
            && mouse_world.y < r[1] + r[3]
    })
}

/// `Main.cs:44229-44238`: the NPC hover text — `GivenOrTypeName`, then
/// `": life/lifeMax"` when the CARRIER (`realLife`, the port's
/// `carrier_index` head) has `lifeMax > 1 && ShowLife`. `ShowLife` is the
/// health-bar gate's (`NPC.cs:6863-6874`: `dontTakeDamage ?
/// dontTakeDamageStillShowLife : true`, the only true default is 412).
pub fn npc_hover_text(npcs: &[Npc], idx: usize) -> String {
    let n = &npcs[idx];
    let mut text = if n.given_name.is_empty() {
        crate::lang::npc_name(n.kind.net_id())
    } else {
        n.given_name.clone()
    };
    // `num = i; if (realLife >= 0) num = realLife` (`:44230-44234`).
    let carrier = Npc::carrier_index(npcs, idx).unwrap_or(idx);
    let c = &npcs[carrier];
    let show_life = !c.dont_take_damage || c.kind.net_id() == 412;
    if c.max_hp > 1 && show_life {
        text = format!("{text}: {}/{}", c.hp, c.max_hp);
    }
    text
}

/// `MouseTextInner`'s plain-text position (`Main.cs:20482-20534`):
/// `mouse + 14`, `Main.ThickMouse` `+6/+6` (`:20489-20493`), `+34` X while
/// the cursor carries an item (`:20494-20497`), then the `num2 = 40`
/// on-screen clamp (`:20527-20534`, int-truncated). `thick_mouse` is the
/// `UiPulse::thick_mouse` flag (the same one `tooltip::mouse_text_layout`
/// reads).
pub fn mouse_text_pos(
    mouse: Vec2,
    carrying: bool,
    text_size: [f32; 2],
    screen: Vec2,
    thick_mouse: bool,
) -> [f32; 2] {
    // `Main.cs:20482-20483` reads `Main.mouseX/mouseY`, which
    // `SetZoom_Scaled` already truncated to int (`PlayerInput.cs:2583-2584`)
    // — so the cursor truncates BEFORE the +14/+6/+34 offsets
    // (`a11-whov-01-5`).
    let mouse = Vec2::new(mouse.x as i32 as f32, mouse.y as i32 as f32);
    let mut x = mouse.x + 14.0;
    let mut y = mouse.y + 14.0;
    if thick_mouse {
        x += 6.0;
        y += 6.0;
    }
    if carrying {
        x += 34.0;
    }
    if x + text_size[0] + 40.0 > screen.x {
        x = (screen.x - text_size[0] - 40.0) as i32 as f32;
    }
    if y + text_size[1] + 40.0 > screen.y {
        y = (screen.y - text_size[1] - 40.0) as i32 as f32;
    }
    [x, y]
}

/// `Main.cs:20536-20608` (`MouseTextInner`): the rarity colour is scaled per
/// channel and truncated into a `Color` byte:
/// `new Color((byte)(channel * num3), ...)`, `num3 = mouseTextColor / 255f`.
/// `t` is `mouseTextColor / 255` already, so quantise each RGB channel from
/// its base byte through `(byte)(base * t)` and back to the renderer float.
/// C1001.
fn hover_tint(color: [f32; 4], t: f32) -> [f32; 4] {
    let q = |c: f32| -> f32 {
        let channel = (c * 255.0).round();
        ((channel * t) as u8) as f32 / 255.0
    };
    [q(color[0]), q(color[1]), q(color[2]), t]
}

/// The pass's draw (`Main.cs:44042`/`:44239` → `MouseTextHackZoom` →
/// `MouseTextInner` `:20610`): `ChatManager.DrawColorCodedStringWithShadow`
/// at spread 2 — the four ±2 px black passes then the colour pass, the
/// rare colour multiplied by the `mouseTextColor` pulse (`:20536-20608`).
/// NO `DrawInvBG` box: that is the `HoverItem` tooltip path (`:20499`).
pub fn draw_hover_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    carrying: bool,
    label: &str,
    color: [f32; 4],
    screen: Vec2,
    pulse: UiPulse,
) {
    let w = text::hud_text_width(r, lookups, label, 1.0);
    let h = text::line_height(lookups);
    let [x, y] = mouse_text_pos(mouse, carrying, [w, h], screen, pulse.thick_mouse);
    // `Main.cs:20542-20545`: the expert `-12` rarity paints `Main.DiscoR/G/B`
    // (`UiPulse::disco`); it arrives as [`DISCO_RARE_COLOR`].
    let color = if color == DISCO_RARE_COLOR {
        [
            pulse.disco[0] as f32 / 255.0,
            pulse.disco[1] as f32 / 255.0,
            pulse.disco[2] as f32 / 255.0,
            1.0,
        ]
    } else {
        color
    };
    let t = pulse.text;
    let tint = hover_tint(color, t);
    for [dx, dy] in [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]] {
        text::hud_text(r, lookups, x + dx, y + dy, 1.0, [0.0, 0.0, 0.0, t], label);
    }
    text::hud_text(r, lookups, x, y, 1.0, tint, label);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// `Main.cs:44027-44029`: the drop's hover rect is the draw frame
    /// bottom-centred on `item.Bottom` — with no atlas icon the 16x16
    /// `WorldItem` box (`WorldItem.cs:138`) stands in.
    #[test]
    fn g53_the_drop_hover_rect_is_bottom_centred_on_the_box() {
        let lookups = assets::Lookups::default();
        let drop = ItemDrop::new(5, 3, 0, 100.0, 200.0, 0.0, 0.0, 0.0);
        // `WorldItem` is a 16x16 box (`WorldItem.cs:138`), so `Bottom` =
        // (100 + 8, 200 + 16) = (108, 216); the 16x16 rect's top-left =
        // (108 − 8, 216 − 16) = (100, 200).
        assert_eq!(drop_hover_rect(&drop, &lookups), [100.0, 200.0, 16.0, 16.0]);
        // The walk picks the first hit (`:44044`'s break).
        let items = vec![drop];
        assert!(hovered_drop(&items, &lookups, Vec2::new(107.0, 210.0)).is_some());
        assert!(hovered_drop(&items, &lookups, Vec2::new(98.0, 210.0)).is_none());
    }

    /// `Main.cs:44007-44008` + `PlayerInput.cs:2565-2573`: `MouseScreen` is
    /// the screen-space sum `screen/2 + (origMouse - screen/2) / RenderZoom`
    /// truncated to int, then the world sum `MouseScreen + screenPosition`
    /// truncates again. The port's `camera` is `screenPosition + screen/2`.
    /// c2623: the `(int)` applies to the screen-space sum (not the bare zoom
    /// offset), so a negative fractional offset on the left/top half rounds
    /// down one px further at zoom > 1.
    #[test]
    fn g53_the_world_mouse_point_truncates_twice() {
        let screen = Vec2::new(1600.0, 900.0);
        let camera = Vec2::new(16000.0, 4000.0);
        // 800 + (100.7 - 800) / 1.5 = 800 - 466.2 = 333.8 -> 333;
        // 333 + 16000 - 800 = 15533. Y: 450 + (100.7 - 450) / 1.5 =
        // 450 - 232.867 = 217.133 -> 217; 217 + 4000 - 450 = 3767.
        // (The old offset-first truncation gave 15534 / 3768.)
        assert_eq!(
            mouse_world_point(Vec2::new(100.7, 100.7), camera, 1.5, screen, 1.0),
            Vec2::new(15533.0, 3767.0)
        );
        // An integer cursor still keeps the screen-space truncation:
        // 800 + (100 - 800) / 1.5 = 333.333 -> 333;
        // 450 + (100 - 450) / 1.5 = 216.667 -> 216.
        assert_eq!(
            mouse_world_point(Vec2::new(100.0, 100.0), camera, 1.5, screen, 1.0),
            Vec2::new(15533.0, 3766.0)
        );
        // c2623's example at zoom 1.0 / 1600x900: 800 + (100 - 800) = 100;
        // 100 + 16000 - 800 = 15300; y 100 + 4000 - 450 = 3650.
        assert_eq!(
            mouse_world_point(Vec2::new(100.0, 100.0), camera, 1.0, screen, 1.0),
            Vec2::new(15300.0, 3650.0)
        );
    }

    /// A08-0172 — `Main.cs:2947-2953`, `:3358-3366`, `:44007-44008`: under
    /// `gravDir == -1` `ReverseGravitySupport(MouseScreen)` mirrors the
    /// truncated screen Y (`screenHeight - mouseY`) before `screenPosition`.
    #[test]
    fn a08_0172_mouse_world_point_mirrors_y_under_reversed_gravity() {
        let screen = Vec2::new(1600.0, 900.0);
        let camera = Vec2::new(16000.0, 4000.0);
        // Forward gravity keeps the plain Y (3650 for the integer cursor).
        assert_eq!(
            mouse_world_point(Vec2::new(100.0, 100.0), camera, 1.0, screen, 1.0),
            Vec2::new(15300.0, 3650.0)
        );
        // Reversed gravity: sy = 900 - 100 = 800; 800 + 4000 - 450 = 4350.
        assert_eq!(
            mouse_world_point(Vec2::new(100.0, 100.0), camera, 1.0, screen, -1.0),
            Vec2::new(15300.0, 4350.0)
        );
        // Same numbers as A09-0240's `App::mouse_world`: camera (100, 200) on
        // 1280x720 is screenPosition (-540, -160); mouseY 365 -> 720 - 365 =
        // 355; 355 - 160 = 195.
        assert_eq!(
            mouse_world_point(
                Vec2::new(650.7, 365.4),
                Vec2::new(100.0, 200.0),
                1.0,
                Vec2::new(1280.0, 720.0),
                -1.0
            ),
            Vec2::new(110.0, 195.0)
        );
    }

    /// `Main.cs:42898-42902`: `AffixName + " (stack)"` above one, the rare
    /// colour (`:42903`).
    #[test]
    fn g53_the_drop_text_carries_the_affix_stack_and_rare_colour() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let single = ItemDrop::new(5, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (name, color) = drop_hover_text(&single);
        assert_eq!(name, "Mushroom");
        assert_eq!(color, [1.0; 4], "rare 0 is white");
        let stack = ItemDrop::new(5, 12, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(drop_hover_text(&stack).0, "Mushroom (12)");
        // A prefixed drop prints the affix name (`Item.AffixName`).
        let prefixed = ItemDrop::new(4, 1, 81, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (name, _) = drop_hover_text(&prefixed);
        assert!(name.ends_with("Iron Broadsword"), "{name}");
        assert_ne!(name, "Iron Broadsword", "the affix prefixes the name");
        // `Main.cs:44037-44041`: an expert drop overrides `rare` to -12, the
        // animated disco colour (`:20542-20545`) — the sentinel the draw pass
        // swaps for `UiPulse::disco` (1131 Gravity Globe, `rare: 8`,
        // `expert: true`).
        let expert = ItemDrop::new(1131, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(drop_hover_text(&expert).1, DISCO_RARE_COLOR);
        // c2624 — master rarity `rare == -13` (4792 Pirate Ship Mount Item,
        // `itemdata.rs` rare -13) is `MouseTextInner`'s master arm
        // (`Main.cs:20538-20541`): `(255, masterColor * 200, 0)`, not white.
        let master = ItemDrop::new(4792, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (_, color) = drop_hover_text(&master);
        assert_eq!(
            color,
            [1.0, 200.0 / 255.0, 0.0, 1.0],
            "stock TooltipWorld::STOCK masterColor = 1"
        );
        let dim = drop_hover_text_with_world(
            &master,
            &tooltip_lines2::TooltipWorld {
                master_color: 0.5,
                ..Default::default()
            },
        )
        .1;
        assert_eq!(
            dim,
            [1.0, 100.0 / 255.0, 0.0, 1.0],
            "the -13 colour follows the live masterColor pulse"
        );
    }

    /// A08-0147 — `Main.cs:44037-44041`: the drop colour follows the
    /// PREFIX-shifted instance rare (`Item.Prefix`, `Item.cs:582-608`), not the
    /// base row's rare.
    #[test]
    fn a08_0147_drop_colour_uses_the_prefix_shifted_rare() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let base = ItemDrop::new(4, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (_, base_color) = drop_hover_text(&base);
        assert_eq!(base_color, [1.0; 4], "Iron Broadsword base rare 0 is white");
        let def = crate::registry::item(4).expect("Iron Broadsword row");
        let shifted = crate::prefix::prefixed_stats_of(def, 81).rare;
        assert_ne!(shifted, 0, "prefix 81 (Legendary, x1.15) shifts the rarity");
        let prefixed = ItemDrop::new(4, 1, 81, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (_, prefix_color) = drop_hover_text(&prefixed);
        assert_eq!(
            prefix_color,
            tooltip_lines2::tooltip_name_color(
                shifted,
                false,
                0,
                &tooltip_lines2::TooltipWorld::STOCK
            ),
            "the drop hover colour uses the prefixed rare"
        );
        assert_ne!(prefix_color, base_color, "the prefix changes the colour");
    }

    /// `Main.cs:44229-44238`: the NPC text is `GivenOrTypeName` plus the
    /// carrier's `life/lifeMax` while `lifeMax > 1 && ShowLife`.
    #[test]
    fn g53_the_npc_text_appends_the_carrier_life() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut guide = Npc::new(NpcKind::Guide, 0.0, 0.0, 1, 0.0);
        guide.hp = guide.max_hp;
        let npcs = vec![guide];
        let text = npc_hover_text(&npcs, 0);
        assert!(text.starts_with("Guide"), "{text}");
        assert!(text.contains(&format!(": {}/{}", npcs[0].hp, npcs[0].max_hp)));
        // A named NPC answers its given name (`NPC.GivenOrTypeName`).
        let mut named = npcs.clone();
        named[0].given_name = "Andrew".into();
        assert!(npc_hover_text(&named, 0).starts_with("Andrew"));
        // lifeMax == 1: no suffix (`:44235`).
        let mut one = npcs.clone();
        one[0].max_hp = 1;
        one[0].hp = 1;
        assert_eq!(npc_hover_text(&one, 0), "Guide");
    }

    /// `Main.cs:44131` + `:44153`: dead / shimmer-transparent NPCs (or a
    /// hunter-visible shimmered hostile one, c23552-c23554) never hover; the
    /// buried-mimic gate hides 341 while `ai[0] == 0`.
    #[test]
    fn g53_the_npc_pick_gates_on_life_shimmer_and_the_buried_state() {
        let mut n = Npc::new(NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        let (w, h) = n.size();
        let over = Vec2::new(n.x + w * 0.5, n.y + h * 0.5);
        assert_eq!(hovered_npc(&[n.clone()], over), Some(0));
        // The lookups form falls back to the hitbox while the sheet is
        // absent (`Lookups::default`) — a11-whov-01-4's in-file half; the
        // real sheet cell is `(sheet.Width, sheet.Height / npcFrameCount)`.
        let lookups = assets::Lookups::default();
        assert_eq!(
            npc_hover_rect_with_lookups(&n, &lookups),
            npc_hover_rect(&n)
        );
        assert_eq!(
            hovered_npc_with_lookups(&[n.clone()], over, &lookups),
            Some(0)
        );
        let mut dead = n.clone();
        dead.hp = 0;
        assert_eq!(hovered_npc(&[dead], over), None);
        let mut shimmer = n.clone();
        shimmer.shimmer_transparency = 0.5;
        assert_eq!(hovered_npc(&[shimmer.clone()], over), None);
        // c23552-c23554 — `NPC.CurrentlyShimmerTransparent` (`NPC.cs:92253-92264`):
        // with the Hunter Potion (`detect_creature`) a shimmered hostile NPC is
        // NOT transparent and stays hoverable; a hunter-friendly one stays hidden.
        let mut hostile = Npc::new(NpcKind::DemonEye, 100.0, 100.0, 1, 0.0);
        hostile.hp = hostile.max_hp;
        hostile.shimmer_transparency = 0.5;
        let (hw, hh) = hostile.size();
        let over_hostile = Vec2::new(hostile.x + hw * 0.5, hostile.y + hh * 0.5);
        assert_eq!(
            hovered_npc_with_lookups_and_hunter(
                std::slice::from_ref(&hostile),
                over_hostile,
                &lookups,
                true,
            ),
            Some(0)
        );
        assert_eq!(
            hovered_npc_with_lookups_and_hunter(
                std::slice::from_ref(&hostile),
                over_hostile,
                &lookups,
                false,
            ),
            None
        );
        let mut town = Npc::new(NpcKind::Merchant, 100.0, 100.0, 1, 0.0);
        town.hp = town.max_hp;
        town.friendly = true;
        town.shimmer_transparency = 0.5;
        let (tw, th) = town.size();
        assert_eq!(
            hovered_npc_with_lookups_and_hunter(
                std::slice::from_ref(&town),
                Vec2::new(town.x + tw * 0.5, town.y + th * 0.5),
                &lookups,
                true,
            ),
            None
        );
        // The PresentMimic (341) buried (`ai[0] == 0`): excluded; dug up
        // (`ai[0] != 0`): hoverable.
        n.kind = NpcKind::PresentMimic;
        n.ai[0] = 0.0;
        assert!(npc_hover_excluded(&n));
        n.ai[0] = 1.0;
        assert!(!npc_hover_excluded(&n));
    }

    /// `Main.cs:20482-20534`: the plain MouseText position — mouse + 14,
    /// ThickMouse +6/+6 (`:20489-20493`), +34 X while carrying
    /// (`:20494-20497`), the 40 px clamp int-truncated.
    #[test]
    fn g53_the_mouse_text_position_clamps_at_forty() {
        let screen = Vec2::new(1280.0, 720.0);
        // Room on screen: mouse + 14 (no thick cursor, no held item).
        assert_eq!(
            mouse_text_pos(Vec2::new(100.0, 100.0), false, [50.0, 20.0], screen, false),
            [114.0, 114.0]
        );
        // `SetZoom_Scaled` makes the cursor an int (`PlayerInput.cs:2583-2584`),
        // so a fractional pointer truncates before the +14 (a11-whov-01-5).
        assert_eq!(
            mouse_text_pos(Vec2::new(100.9, 123.9), false, [50.0, 20.0], screen, false),
            [114.0, 137.0]
        );
        // `Main.ThickMouse` (`:20489-20493`): +6/+6.
        assert_eq!(
            mouse_text_pos(Vec2::new(100.0, 100.0), false, [50.0, 20.0], screen, true),
            [120.0, 120.0]
        );
        // Carrying shifts X by 34 (`:20496`) after the thick shift.
        assert_eq!(
            mouse_text_pos(Vec2::new(100.0, 100.0), true, [50.0, 20.0], screen, false),
            [148.0, 114.0]
        );
        assert_eq!(
            mouse_text_pos(Vec2::new(100.0, 100.0), true, [50.0, 20.0], screen, true),
            [154.0, 120.0]
        );
        // The clamp: 1270 + 50 + 40 > 1280 → x = (1280 − 50 − 40) = 1190.
        assert_eq!(
            mouse_text_pos(Vec2::new(1270.0, 700.0), false, [50.0, 20.0], screen, false),
            [1190.0, 660.0]
        );
    }

    /// c3821 — the hover cell reads the `NPC_<id>` draw sheet map, so a Hide
    /// kind the bestiary card table omits (BlackDragonfly 595, ForceBubble
    /// 384) still gets its sprite-frame cell (`NPC.cs:17830`), not the hitbox.
    #[test]
    fn c3821_the_hover_cell_reads_the_npc_draw_sheet() {
        let mut lookups = assets::Lookups::default();
        for id in [595u16, 384] {
            lookups.npc_draw_sheets.insert(
                id,
                tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width: 20,
                    height: 300,
                    plain_frame: (0, 0),
                },
            );
        }
        for kind in [NpcKind::BlackDragonfly, NpcKind::ForceBubble] {
            let n = Npc::new(kind, 100.0, 200.0, 1, 0.0);
            let id = crate::render::entities::texture_net_id(kind);
            let rows = crate::render::entities::npc_rows(id).max(1);
            let cell_h = (300 / rows) as f32;
            let (w, h) = n.size();
            assert_eq!(
                npc_hover_rect_with_lookups(&n, &lookups),
                [
                    (100.0 + w * 0.5) as i32 as f32 - 10.0,
                    (200.0 + h) as i32 as f32 - cell_h,
                    20.0,
                    cell_h,
                ],
                "{kind:?} NPC_{id} cell"
            );
        }
    }

    /// c23547 — `Main.cs:44048-44071`: the stealthed remote-player hover
    /// (`active && !dead && stealth > 0.5`, 32x48 rect at the hitbox bottom)
    /// prints `name: max(0,statLife)/statLifeMax2` in the difficulty colour
    /// (`Main.hcColor` for hardcore).
    #[test]
    fn c23547_the_stealthed_remote_player_hover() {
        let mut rp = crate::net::PlayerNet::default();
        rp.id = 3;
        rp.name = "Bob".into();
        rp.active = true;
        rp.stealth = 0.75;
        rp.x = 100.0;
        rp.y = 200.0;
        rp.hp = 80;
        rp.stat_life_max2 = 100;
        rp.difficulty = 2;
        let mut peers = std::collections::HashMap::new();
        peers.insert(rp.id, rp.clone());
        let (_, _, w, h) = rp.hitbox();
        let rx = (rp.x + w as f32 * 0.5 - 16.0) as i32 as f32;
        let ry = (rp.y + h as f32 - 48.0) as i32 as f32;
        assert_eq!(
            hovered_remote_player(&peers, Vec2::new(rx + 1.0, ry + 1.0)).map(|p| p.id),
            Some(3)
        );
        assert_eq!(
            hovered_remote_player(&peers, Vec2::new(rx - 1.0, ry + 1.0)).map(|p| p.id),
            None
        );
        let (label, color) = remote_player_hover_text(&rp);
        assert_eq!(label, "Bob: 80/100");
        assert_eq!(color, [1.0, 38.0 / 255.0, 26.0 / 255.0, 1.0]);
        let mut faded = rp.clone();
        faded.stealth = 0.5;
        let mut peers2 = std::collections::HashMap::new();
        peers2.insert(faded.id, faded);
        assert!(hovered_remote_player(&peers2, Vec2::new(rx + 1.0, ry + 1.0)).is_none());
        let mut dead = rp.clone();
        dead.dead = true;
        let mut peers3 = std::collections::HashMap::new();
        peers3.insert(dead.id, dead);
        assert!(hovered_remote_player(&peers3, Vec2::new(rx + 1.0, ry + 1.0)).is_none());
        let mut hurt = rp;
        hurt.hp = -5;
        assert_eq!(remote_player_hover_text(&hurt).0, "Bob: 0/100");
    }

    /// A08-0410 — `Main.cs:44050` + `Player.ShouldNotDraw` (`Player.cs:3989-4003`):
    /// an invisible peer (buff 10) whose `itemAnimation == 0` is not hoverable;
    /// while swinging (`itemAnimation != 0`) it is drawn and hovers again.
    #[test]
    fn a08_0410_hovered_remote_player_skips_should_not_draw() {
        let mut rp = crate::net::PlayerNet::default();
        rp.id = 4;
        rp.active = true;
        rp.stealth = 0.75;
        rp.x = 100.0;
        rp.y = 200.0;
        rp.buffs = vec![10];
        rp.buff_time = vec![60];
        rp.item_animation = 0;
        let (_, _, w, h) = rp.hitbox();
        let at = Vec2::new(
            (rp.x + w as f32 * 0.5 - 16.0) as i32 as f32 + 1.0,
            (rp.y + h as f32 - 48.0) as i32 as f32 + 1.0,
        );
        let mut peers = std::collections::HashMap::new();
        peers.insert(rp.id, rp.clone());
        assert_eq!(
            hovered_remote_player(&peers, at).map(|p| p.id),
            None,
            "invis && itemAnimation == 0 is ShouldNotDraw"
        );
        let mut swinging = rp.clone();
        swinging.item_animation = 1;
        peers.insert(swinging.id, swinging);
        assert_eq!(
            hovered_remote_player(&peers, at).map(|p| p.id),
            Some(4),
            "an animating invisible peer is drawn and hoverable"
        );
        let mut expired = rp;
        expired.buff_time = vec![0];
        peers.insert(expired.id, expired);
        assert_eq!(
            hovered_remote_player(&peers, at).map(|p| p.id),
            Some(4),
            "an expired invisibility buff no longer hides the peer"
        );
    }

    /// A05-C0540 — the hover walk applies `nPC.position += netOffset`
    /// (`Main.cs:44137`/`:44251`) from `n.net_offset` without cloning the
    /// NPC: the hover box and the pick both shift by the offset.
    #[test]
    fn a5_c0540_hover_applies_net_offset_without_cloning() {
        let mut n = Npc::new(NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        let (w, h) = n.size();
        let base = Vec2::new(n.x + w * 0.5, n.y + h * 0.5);
        let unshifted = npc_hover_rect(&n);
        n.net_offset = Vec2::new(240.0, -80.0);
        // The unshifted point misses; the shifted point hits.
        assert_eq!(hovered_npc(std::slice::from_ref(&n), base), None);
        assert_eq!(
            hovered_npc(std::slice::from_ref(&n), base + n.net_offset),
            Some(0)
        );
        let shifted = npc_hover_rect_at(&n, n.net_offset);
        assert_eq!(shifted[0], unshifted[0] + 240.0);
        assert_eq!(shifted[1], unshifted[1] - 80.0);
        assert_eq!((shifted[2], shifted[3]), (unshifted[2], unshifted[3]));
        // Source pin: the per-frame walk no longer clones candidates.
        let src = include_str!("world_hover.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let walk = &prod[prod.find("fn hovered_npc_in(").unwrap()..];
        let walk = &walk[..walk.find("\n}").unwrap()];
        assert!(!walk.contains("offset_clone"));
        assert!(walk.contains("npc_hover_rect_at(n, n.net_offset)"));
        assert!(walk.contains("npc_hover_rect_with_lookups_at(n, l, n.net_offset)"));
    }

    /// C1001 — `MouseTextInner` (`Main.cs:20536-20608`) builds the hover
    /// colour with a `(byte)` cast per channel, so `150 * 0.5` truncates to
    /// 75 and `255 * 0.5` to 127 (not the raw 0.5 float).
    #[test]
    fn a5_c1001_hover_tint_truncates_like_the_color_byte_cast() {
        let c = [150.0 / 255.0, 1.0, 0.0, 1.0];
        let tint = hover_tint(c, 0.5);
        assert_eq!(tint[0], 75.0 / 255.0);
        assert_eq!(tint[1], 127.0 / 255.0, "(byte)(255f * 0.5f) = 127");
        assert_eq!(tint[2], 0.0);
        assert_eq!(tint[3], 0.5);
        // At full mouseTextColor the colour is unchanged (255 / 255 = 1).
        let full = hover_tint([1.0, 200.0 / 255.0, 10.0 / 255.0, 1.0], 1.0);
        assert_eq!(full[0], 1.0);
        assert!((full[1] - 200.0 / 255.0).abs() < 1e-6);
        assert!((full[2] - 10.0 / 255.0).abs() < 1e-6);
    }
}
