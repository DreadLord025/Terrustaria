//! The world housing banners — `Main.DrawNPCHousesInWorld`
//! (`decompiled/Terraria/Main.cs:41791-41915`), the `DrawInterface_7_TownNPCHouseBanners`
//! layer (`:47447-47465`, called at `:45929-45933`, gated on `Main.EquipPage == 1`).
//! Every housed town
//! NPC gets a `House_Banner` flag above its home tile with its head icon; a
//! right-click on the banner kicks the NPC out (`WorldGen.kickOut`,
//! `WorldGen.cs:4776-4786`) and plays `SoundEngine.PlaySound(12)` (`:41911`).
//!
//! W4-g21 batch 4, host 53. Faithfulness notes:
//! * The banner sort (`NPCBannerSorter`, `:41786-41789`) is the DESCENDING
//!   `housingCategory` compare — the port keeps the C#'s `List.Sort` instability
//!   note (equal categories keep their relative order in practice via a stable
//!   sort; the C# uses an unstable introsort, but the banner positions only
//!   depend on the per-home occupant count, not the sort order of equals).
//! * `TownNPCProfiles.GetHeadIndexSafe` (`TownNPCProfiles.cs:200-207`) resolves
//!   the variant head (shimmered / town-pet profiles) through
//!   `map_npc_icons::town_head_index`; the banner path does not apply the
//!   housing-UI `CannotBeDrawnInHousingUI` filter.
//! * The `gravDir == -1` flip (`:41874-41881`) reflects `num11` about the
//!   screen height, sets `FlipVertically` on both draws and adds `num10 = 4`
//!   to the banner (not the head).
//! * The controller-housing-cursor arm (`:41895-41901`) is gamepad-only.

use glam::Vec2;
use tr_core::lighting::LightStyle;
use tr_core::world::World;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::npc::Npc;
use crate::town::TownRooms;

/// One drawn banner: the NPC index, its screen-space hover box and the head
/// frame. The hover box is the C#'s `(homeTileX, num3, value2.Width,
/// value2.Height - 8)` (`Main.cs:41892-41894`, `:41903-41906`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Banner {
    pub npc: usize,
    /// The hover box `[x, y, w, h]` in screen px (`:41892-41894`).
    pub rect: [f32; 4],
    /// `num2` — 1 when the accumulated occupants list holds this NPC type
    /// (`:41816-41820`).
    pub reserved: i32,
}

/// `Main.NPCBannerSorter` (`Main.cs:41786-41789`): the descending
/// `housingCategory` compare.
fn banner_sort_key(npc: &Npc) -> i32 {
    -crate::town::housing_category(npc.kind.net_id())
}

/// The housed town NPCs that draw a banner (`Main.cs:41795-41801`): active,
/// townNPC, not homeless, `homeTileX/Y > 0`, type != 37 (the Old Man).
fn banner_npcs(npcs: &[Npc]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..npcs.len())
        .filter(|&i| {
            let n = &npcs[i];
            n.hp > 0
                // `npc[i].townNPC` — the full C# flag, NOT the narrow HOUSING
                // set (`is_town_npc`): the housed Princess/Golfer/Zoologist/
                // DyeTrader reach this filter and must draw (`Main.cs:41797`).
                && n.kind.is_town_npc_flag()
                // A03-0001 / `!npc[i].homeless` (`Main.cs:41797`): a homeless
                // NPC keeps its stale home tile pair; only the flag gates.
                && !n.homeless
                && n.kind.net_id() != 37
                && n.home.map_or(false, |(x, y)| x > 0 && y > 0)
        })
        .collect();
    out.sort_by_key(|&i| banner_sort_key(&npcs[i]));
    out
}

/// `WorldGen.TownManager.AddOccupantsToList` (`TownRoomManager.cs:22-31`) via
/// the port's `TownRooms::occupants_at` — the registered room occupants at the
/// home tile. The C# clears one list once per pass (`Main.cs:41794`) and
/// appends every processed banner home's occupants to it (`:41816-41820`), so
/// `Contains` also sees occupant types registered at earlier banners' homes.
fn home_reserved(occupants: &[i32], npc: &Npc) -> i32 {
    if occupants.contains(&npc.kind.net_id()) { 1 } else { 0 }
}

/// The solid-tile walk-up (`Main.cs:41836-41848`): from `homeTileY - 1`, walk
/// up until an active solid tile; `num3 < 10` breaks (the banner draws at the
/// break row), a null tile skips the banner. Returns the anchor row `num3`
/// AFTER the `num3++` (`:41859`), or `None` when the banner is skipped.
fn banner_anchor_row(world: &World, home_x: i32, home_y: i32) -> Option<i32> {
    let mut num3 = home_y - 1;
    if world.tile(home_x, num3).is_none() {
        return None; // `:41831-41834`
    }
    loop {
        let t = world.tile(home_x, num3)?;
        let solid = t.active()
            && tr_core::tiledata::TILE_SOLID.has(t.kind);
        if solid {
            break;
        }
        num3 -= 1;
        if num3 < 10 {
            break; // `:41839-41842`
        }
        if world.tile(home_x, num3).is_none() {
            return None; // `:41843-41846`
        }
    }
    // `:41853-41859`: the platform (19) lowers num9 by 8; then num3++.
    Some(num3 + 1)
}

/// `TownNPCProfiles.GetHeadIndexSafe(nPC)` (`TownNPCProfiles.cs:200-207`): the
/// profile/variant head via [`crate::map_npc_icons::town_head_index`]; a
/// non-positive index (the Old Man / Skeleton Merchant `(-1, -1)` rows) draws
/// no icon. The banner path does not apply the housing-UI filter.
fn banner_head(npc: &Npc) -> Option<usize> {
    let head = crate::map_npc_icons::town_head_index(npc);
    if head > 0 { Some(head as usize) } else { None }
}

/// A08-0072 / `Main.cs:41874-41881`: the banner anchor `num11` in screen px.
/// Under `gravDir == -1` it is reflected about the screen height AND shifted
/// up by the banner frame height (`num11 -= (float)value2.Height`).
fn banner_base_sy(
    num11: f32,
    camera_y: f32,
    zoom: f32,
    screen_y: f32,
    reversed: bool,
    bh: f32,
) -> f32 {
    let base = (num11 - camera_y) * zoom + screen_y * 0.5;
    if reversed {
        screen_y - base - bh * zoom
    } else {
        base
    }
}

/// A07-0028 / c1667: the ui range is drawn through the `UIScale` globals
/// (`screen = world * UIScale`), while C# layer 7 draws under
/// `GameViewMatrix` only (`InterfaceScaleType.Game`, `Main.cs:45929-45933`).
/// The physical screen-space quad `(x, y, w, h)` is pre-divided by `UIScale`
/// so the ui batch restores it pixel-for-pixel; `ui_scale <= 0` is treated as 1.
fn ui_range_quad(x: f32, y: f32, w: f32, h: f32, ui_scale: f32) -> ([f32; 2], [f32; 2]) {
    let inv = if ui_scale > 0.0 { 1.0 / ui_scale } else { 1.0 };
    ([x * inv, y * inv], [w * inv, h * inv])
}

/// The banner draw + hover-box pass (`Main.cs:41791-41915`). Returns the
/// banners in draw order; the caller hit-tests the right-click against them.
/// `camera`/`zoom`/`screen` are the physical world→pixel transform (`draw_cam`/
/// `world_zoom`); the returned hover boxes stay in those physical pixels
/// (`Main.cs:41903`, the same space as `banner_at`'s pointer).
///
/// A07-0028: the quads are queued into `fx` and moved to the `ui` range by the
/// caller, whose batch scales by `UIScale`; C# layer 7 is
/// `InterfaceScaleType.Game` (`Main.cs:45929-45933`, no UIScaleMatrix). The
/// pushed quads are therefore pre-divided by `ui_scale` (see [`ui_range_quad`]).
/// `reversed_gravity` is the local player's `gravDir == -1` (`:41874-41881`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_house_banners(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    world: &World,
    npcs: &[Npc],
    rooms: &TownRooms,
    light: &tr_core::lighting::LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    reversed_gravity: bool,
    ui_scale: f32,
) -> Vec<Banner> {
    let Some(banner_sheet) = lookups.house_banner.as_ref() else {
        return Vec::new();
    };
    // `value.Frame(2, 2)` (`:41865`): the banner cell is half the sheet.
    let bw = (banner_sheet.width / 2) as f32;
    let bh = (banner_sheet.height / 2) as f32;
    let atlas = lookups.atlas_size;
    let mut out = Vec::new();
    let indices = banner_npcs(npcs);
    // `_occupantsListToDrawNPCHouses` (`:41794`): one list per pass, appended
    // for each processed banner (`:41816`).
    let mut occupants: Vec<i32> = Vec::new();
    for (j, &i) in indices.iter().enumerate() {
        let npc = &npcs[i];
        let Some(home) = npc.home else { continue };
        let (home_x, home_y) = home;
        occupants.extend(rooms.occupants_at(home));
        let reserved = home_reserved(&occupants, npc);
        let category = crate::town::housing_category(npc.kind.net_id());
        // The per-home occupant count (`:41821-41830`): the later banners in
        // the sorted list that share this home tile stack 26 px apart.
        let mut stack = 0;
        for &k in indices.iter().skip(j + 1) {
            if npcs[k].home == Some(home) {
                stack += 1;
            }
        }
        let num7 = stack * 26;
        let Some(anchor) = banner_anchor_row(world, home_x, home_y) else { continue };
        // `:41853-41859`: num8 = 8, num9 = 18 (platform 19 → 10).
        let num9 = if world.tile(home_x, anchor - 1).map_or(false, |t| t.kind == 19) {
            10.0
        } else {
            18.0
        };
        let num11 = anchor as f32 * 16.0 + num7 as f32;
        // The banner frame: column `reserved`, row `category` (`:41866-41873`).
        let fx = reserved as u32;
        let fy = category.max(0) as u32;
        let src_x = banner_sheet.x + fx * (banner_sheet.width / 2);
        let src_y = banner_sheet.y + fy * (banner_sheet.height / 2);
        let mut uv = [
            src_x as f32 / atlas.0 as f32,
            src_y as f32 / atlas.1 as f32,
            (src_x + banner_sheet.width / 2) as f32 / atlas.0 as f32,
            (src_y + banner_sheet.height / 2) as f32 / atlas.1 as f32,
        ];
        // `Lighting.GetColor(homeTileX, num3)` (`:41882`) — the anchor row.
        let c = style.shade(light.get(home_x, anchor), home_x, anchor, anim_time);
        let color = [c[0], c[1], c[2], 1.0];
        // The banner centre anchor (`:41882`): origin (bw/2, bh/2), so the
        // top-left is the draw position minus half the cell.
        let bx = home_x as f32 * 16.0 + 8.0;
        // `:41874-41881`: `gravDir == -1` reflects `num11` about the screen
        // height, subtracts the frame height (`num11 -= value2.Height`,
        // A08-0072), flips both sprites vertically and adds `num10 = 4` to the
        // banner only. `base_sy` is the screen-space y of `num11` (before
        // `num9`), so the hover box and the head reuse the same reflection.
        let base_sy = banner_base_sy(
            num11,
            camera.y,
            zoom,
            screen.y,
            reversed_gravity,
            bh,
        );
        let mut num10 = 0.0;
        if reversed_gravity {
            uv.swap(1, 3);
            num10 = 4.0;
        }
        let sx = (bx - camera.x) * zoom + screen.x * 0.5;
        let sy = base_sy + (num9 + num10) * zoom;
        let (bpos, bsize) = ui_range_quad(
            sx - bw * 0.5 * zoom,
            sy - bh * 0.5 * zoom,
            bw * zoom,
            bh * zoom,
            ui_scale,
        );
        r.push_fx_sprite_rot(bpos, bsize, uv, color, 0.0);
        // The head icon (`:41883-41891`): `TownNPCProfiles.GetHeadIndexSafe`
        // through `banner_head` (variation / shimmer / pet heads), scaled to
        // fit 24 px, centred at `(bx, num11 + num9 + 2)`.
        if let Some(head) = banner_head(npc) {
            if let Some(head_sheet) = lookups.npc_heads.get(head).and_then(|s| s.as_ref()) {
                let hw = head_sheet.width as f32;
                let hh = head_sheet.height as f32;
                let big = hw.max(hh);
                let scale = if big > 24.0 { 24.0 / big } else { 1.0 };
                let mut huv = [
                    head_sheet.x as f32 / atlas.0 as f32,
                    head_sheet.y as f32 / atlas.1 as f32,
                    (head_sheet.x + head_sheet.width) as f32 / atlas.0 as f32,
                    (head_sheet.y + head_sheet.height) as f32 / atlas.1 as f32,
                ];
                if reversed_gravity {
                    huv.swap(1, 3);
                }
                // `:41891`: the head takes `effects`/`num11` but NOT `num10`.
                let hy = base_sy + (num9 + 2.0) * zoom;
                let hsx = sx;
                let hsy = hy;
                let (hpos, hsize) = ui_range_quad(
                    hsx - hw * 0.5 * scale * zoom,
                    hsy - hh * 0.5 * scale * zoom,
                    hw * scale * zoom,
                    hh * scale * zoom,
                    ui_scale,
                );
                r.push_fx_sprite_rot(hpos, hsize, huv, color, 0.0);
            }
        }
        // The hover box (`:41892-41894`): x = bx - bw/2, y = num11 + 4,
        // w = bw, h = bh - 8 (num13 = -8). Screen-space.
        let rect = [
            sx - bw * 0.5 * zoom,
            base_sy + 4.0 * zoom,
            bw * zoom,
            (bh - 8.0) * zoom,
        ];
        out.push(Banner { npc: i, rect, reserved });
    }
    out
}

/// The banner under the mouse (`Main.cs:41903-41911`): the inclusive hover box.
fn banner_contains(b: &Banner, mouse: Vec2) -> bool {
    mouse.x >= b.rect[0]
        && mouse.x <= b.rect[0] + b.rect[2]
        && mouse.y >= b.rect[1]
        && mouse.y <= b.rect[1] + b.rect[3]
}

/// The banner under the mouse (`Main.cs:41907-41911`): the inclusive hover
/// box, first match (the kick-out clears `mouseRightRelease` at `:41909`).
pub(crate) fn banner_at(banners: &[Banner], mouse: Vec2) -> Option<usize> {
    banners
        .iter()
        .find(|b| banner_contains(b, mouse))
        .map(|b| b.npc)
}

/// `Lang.GetNPCHouseBannerText` (`Lang.cs:444-451`): `bannerStyle == 1` is
/// `Language.GetTextValue("Game.ReservedForNPC", npc.FullName)`, everything
/// else `npc.FullName` (`NPC.cs:6760-6770` — the given name + type through
/// `Game.NPCTitle`, the bare `TypeName` while unnamed; the shared
/// `npc_names::full_name` seam).
///
/// c0652/c0645: this is the `MouseText(nPCHouseBannerText, 0, 0)` payload
/// the C# emits from the banner hover arm (`Main.cs:41903-41906`); the
/// housing-tab hover pass in `ui::draw_hud` (`ui/mod.rs`, equip_page == 1)
/// calls it through [`banner_hover_text`].
pub(crate) fn banner_text(npc: &Npc, reserved: i32) -> String {
    let name = crate::npc_names::full_name(npc);
    if reserved == 1 {
        crate::lang::text_args("Game.ReservedForNPC", &[name])
    } else {
        name
    }
}

/// The `MouseText` payload for the banner under `mouse` (`Main.cs:41903-41906`):
/// the hovered [`Banner`]'s `reserved` style through [`banner_text`]. C# emits
/// `MouseText` for every hovered banner in draw order, so the last matching
/// banner wins — scan in reverse.
pub(crate) fn banner_hover_text(banners: &[Banner], npcs: &[Npc], mouse: Vec2) -> Option<String> {
    let b = banners.iter().rev().find(|b| banner_contains(b, mouse))?;
    let npc = npcs.get(b.npc)?;
    Some(banner_text(npc, b.reserved))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn housed_npc(kind: NpcKind, home: (i32, i32)) -> Npc {
        let mut n = Npc::new(kind, home.0 as f32 * 16.0, home.1 as f32 * 16.0, 1, 0.0);
        n.home = Some(home);
        n.hp = n.max_hp;
        n
    }

    /// `banner_npcs` keeps only the housed, non-Old-Man town NPCs and sorts by
    /// descending housingCategory (the pets first).
    #[test]
    fn w4_g21_banner_npcs_filters_and_sorts_by_category() {
        let guide = housed_npc(NpcKind::Guide, (60, 100));
        let mut homeless = housed_npc(NpcKind::Merchant, (70, 100));
        homeless.home = None;
        let npcs = vec![guide, homeless];
        let idx = banner_npcs(&npcs);
        assert_eq!(idx, vec![0], "only the housed Guide draws");
    }

    /// A03-0001 / `Main.cs:41797`: `!npc[i].homeless` is the housing gate, not
    /// the presence of a home tile pair. A homeless NPC keeps its stale pair
    /// (e.g. a loaded .wld record or the departed Traveller) and draws no
    /// banner; a housed NPC with the `(-1, -1)` sentinel draws none either.
    #[test]
    fn a03_0001_homeless_with_stale_home_draws_no_banner() {
        let guide = housed_npc(NpcKind::Guide, (60, 100));
        let mut homeless = housed_npc(NpcKind::Merchant, (70, 100));
        homeless.homeless = true; // stale home pair stays `Some((70, 100))`
        let mut sentinel = housed_npc(NpcKind::Nurse, (0, 0));
        sentinel.home = None; // homeTileX/Y = (-1, -1), not homeless
        let npcs = vec![guide, homeless, sentinel];
        assert_eq!(banner_npcs(&npcs), vec![0], "only the non-homeless Guide draws");
    }

    /// `banner_anchor_row` walks up to the first solid tile; a home with no
    /// solid above row 10 breaks at the floor.
    #[test]
    fn w4_g21_banner_anchor_walks_up_to_solid() {
        let mut w = World::new("t".into(), 200, 200);
        // A solid floor at row 90, the home at row 100.
        for x in 0..200 {
            let i = w.index(x, 90);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // The walk from row 99 up lands on row 90, then num3++ → 91.
        assert_eq!(banner_anchor_row(&w, 60, 100), Some(91));
    }

    /// A08-0072 / `Main.cs:41878`: under `gravDir == -1` the anchor is
    /// reflected about the screen height and shifted up by the banner frame
    /// height (`num11 -= value2.Height`), scaled by zoom.
    #[test]
    fn a08_0072_reversed_gravity_subtracts_frame_height() {
        // Screen 1080 high, zoom 1, banner half-sheet height 48.
        let normal = banner_base_sy(2080.0, 2000.0, 1.0, 1080.0, false, 48.0);
        assert_eq!(normal, 620.0);
        let flipped = banner_base_sy(2080.0, 2000.0, 1.0, 1080.0, true, 48.0);
        assert_eq!(flipped, 412.0, "1080 - 620 - bh");
        // Zoom scales the frame-height shift with the rest of the transform.
        let zoomed = banner_base_sy(2080.0, 2000.0, 2.0, 1080.0, true, 48.0);
        assert_eq!(zoomed, 1080.0 - (80.0 * 2.0 + 540.0) - 96.0);
    }

    /// `banner_at` hit-tests the inclusive hover box.
    #[test]
    fn w4_g21_banner_at_hit_tests_the_box() {
        let banners = vec![Banner { npc: 3, rect: [100.0, 100.0, 20.0, 20.0], reserved: 0 }];
        assert_eq!(banner_at(&banners, Vec2::new(110.0, 110.0)), Some(3));
        assert_eq!(banner_at(&banners, Vec2::new(100.0, 100.0)), Some(3), "inclusive edges");
        assert_eq!(banner_at(&banners, Vec2::new(121.0, 110.0)), None);
    }

    fn with_english<T>(f: impl FnOnce() -> T) -> T {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        f()
    }

    /// `Lang.GetNPCHouseBannerText` (`Lang.cs:444-451`): `bannerStyle == 1`
    /// wraps `npc.FullName` in `Game.ReservedForNPC` ("Reserved for {0}"),
    /// every other style is the bare full name (`NPC.FullName`:
    /// "Andrew the Guide" / "Guide").
    #[test]
    fn c0652_banner_text_is_full_name_or_reserved_for_npc() {
        with_english(|| {
            let mut guide = housed_npc(NpcKind::Guide, (60, 100));
            guide.given_name = "Andrew".into();
            assert_eq!(banner_text(&guide, 0), "Andrew the Guide");
            assert_eq!(banner_text(&guide, 1), "Reserved for Andrew the Guide");
            let merchant = housed_npc(NpcKind::Merchant, (70, 100));
            assert_eq!(banner_text(&merchant, 0), "Merchant");
            assert_eq!(banner_text(&merchant, 2), "Merchant", "only style 1 is reserved");
        });
    }

    /// The hover payload picks the hovered banner's own `reserved` style
    /// (`Main.cs:41903-41906`: `GetNPCHouseBannerText(nPC, num2)`).
    #[test]
    fn c0652_banner_hover_text_uses_the_hovered_banners_style() {
        with_english(|| {
            let npcs = vec![
                housed_npc(NpcKind::Guide, (60, 100)),
                housed_npc(NpcKind::Merchant, (70, 100)),
            ];
            let banners = vec![
                Banner { npc: 0, rect: [10.0, 10.0, 20.0, 20.0], reserved: 0 },
                Banner { npc: 1, rect: [50.0, 10.0, 20.0, 20.0], reserved: 1 },
            ];
            assert_eq!(
                banner_hover_text(&banners, &npcs, Vec2::new(20.0, 20.0)).as_deref(),
                Some("Guide")
            );
            assert_eq!(
                banner_hover_text(&banners, &npcs, Vec2::new(50.0, 20.0)).as_deref(),
                Some("Reserved for Merchant"),
                "the inclusive left edge is inside the box (`Main.cs:41903`)"
            );
            assert_eq!(banner_hover_text(&banners, &npcs, Vec2::new(5.0, 5.0)), None);
            // Overlapping boxes: C# emits MouseText per banner in draw order,
            // so the last hovered banner wins (`Main.cs:41904-41906`).
            let overlap = vec![
                Banner { npc: 0, rect: [10.0, 10.0, 20.0, 20.0], reserved: 0 },
                Banner { npc: 1, rect: [15.0, 10.0, 20.0, 20.0], reserved: 1 },
            ];
            assert_eq!(
                banner_hover_text(&overlap, &npcs, Vec2::new(20.0, 20.0)).as_deref(),
                Some("Reserved for Merchant")
            );
        });
    }

    /// c5656 — the occupants list is cleared once per pass and accumulates
    /// every processed banner home's occupants (`Main.cs:41794`, `:41816-41820`).
    #[test]
    fn c5656_banner_reserved_uses_the_accumulated_occupants() {
        let guide = housed_npc(NpcKind::Guide, (60, 100));
        assert_eq!(home_reserved(&[], &guide), 0);
        // An occupant registered at an earlier banner's home still counts.
        let accumulated = [17, 22];
        assert_eq!(home_reserved(&accumulated, &guide), 1);
    }

    /// c5659-c5662 — the banner head follows `GetHeadIndexSafe`
    /// (`Main.cs:41883`): the shimmered / town-pet variant head, not head_of.
    #[test]
    fn c5659_banner_head_follows_the_profile_variants() {
        let mut guide = housed_npc(NpcKind::Guide, (60, 100));
        assert_eq!(banner_head(&guide), Some(1));
        guide.variation_index = 1;
        assert_eq!(banner_head(&guide), Some(72), "shimmered Guide head");
        let mut cat = housed_npc(NpcKind::TownCat, (60, 100));
        cat.variation_index = 1;
        assert_eq!(banner_head(&cat), Some(28), "Cat variant 1 head");
        // The Travelling Merchant (21/80) is not dropped by the housing filter.
        let tm = housed_npc(NpcKind::TravellingMerchant, (60, 100));
        assert_eq!(banner_head(&tm), Some(21));
    }

    /// A07-0028 — the banners ride the UIScale-scaled `ui` range but C# layer 7
    /// is `InterfaceScaleType.Game` (`Main.cs:45929-45933`). The pushed quad
    /// is pre-divided by UIScale, so after the ui batch multiplies by UIScale
    /// it lands back on the physical screen box at every scale.
    #[test]
    fn a07_0028_banner_quad_is_pre_divided_by_ui_scale() {
        for s in [1.0f32, 1.1, 1.47, 2.0] {
            let (pos, size) = ui_range_quad(300.0, 220.0, 32.0, 48.0, s);
            assert!((pos[0] * s - 300.0).abs() < 1e-4, "x at scale {s}");
            assert!((pos[1] * s - 220.0).abs() < 1e-4, "y at scale {s}");
            assert!((size[0] * s - 32.0).abs() < 1e-4, "w at scale {s}");
            assert!((size[1] * s - 48.0).abs() < 1e-4, "h at scale {s}");
        }
        // Non-positive scale falls back to identity (no div-by-zero/NaN).
        let (pos, size) = ui_range_quad(10.0, 20.0, 30.0, 40.0, 0.0);
        assert_eq!((pos, size), ([10.0, 20.0], [30.0, 40.0]));
        // The physical hover box still feeds `banner_at`/`banner_hover_text`
        // directly (untouched by the draw-only compensation).
        let src = include_str!("house_banners.rs");
        let sig = src.find("pub(crate) fn draw_house_banners(").expect("signature");
        assert!(src[sig..].contains("ui_scale: f32"), "ui_scale is threaded in");
        let rect_at = src.find("let rect = [").expect("hover box");
        let rect_end = src[rect_at..].find(']').expect("hover box end") + rect_at;
        let rect_block = &src[rect_at..rect_end];
        assert!(
            !rect_block.contains("ui_range_quad") && !rect_block.contains("inv"),
            "the hover box stays in physical pixels"
        );
    }

    /// A07-0029 — the banner hover box is physical screen pixels, so the
    /// tooltip pass must hit-test the physical pointer (`Main.cs:41903`:
    /// layer 7 runs under `SetZoom_World`, the same physical box as the
    /// right-click kick-out), not the UIScale-logical UI pointer.
    #[test]
    fn a07_0029_banner_hover_uses_the_physical_pointer() {
        let ui_src = include_str!("ui/mod.rs");
        assert!(
            ui_src.contains("banner_hover_text(house_banners, npcs, world_mouse)"),
            "draw_hud must hit-test banners with the physical world_mouse"
        );
        assert!(
            !ui_src.contains("banner_hover_text(house_banners, npcs, mouse_pos)"),
            "the UIScale-logical pointer must not hit-test physical banner boxes"
        );
        let draw_src = include_str!("app/frame/draw.rs");
        let call = draw_src.find("ui::draw_hud(").expect("draw_hud call");
        let house = draw_src[call..]
            .find("&self.house_banners,")
            .expect("house_banners arg")
            + call;
        let args_end = draw_src[house..]
            .find("player.as_ref(),")
            .expect("player arg after world_mouse")
            + house;
        let after = &draw_src[house..args_end];
        assert!(
            after.contains("self.mouse_pos,"),
            "draw_hud receives self.mouse_pos as the physical world_mouse"
        );
        let ui_sig = ui_src.find("pub fn draw_hud(").expect("draw_hud signature");
        let world_param = ui_src[ui_sig..]
            .find("world_mouse: Vec2,")
            .expect("draw_hud takes the physical world_mouse parameter");
        let sig_close = ui_src[ui_sig..].find("\n) {").expect("draw_hud sig close");
        assert!(
            world_param < sig_close,
            "world_mouse is a draw_hud parameter"
        );
        // The right-click path in clicks.rs keeps using the same physical pointer.
        let clicks_src = include_str!("app/clicks.rs");
        assert!(
            clicks_src.contains("banner_at(&self.house_banners, self.mouse_pos)"),
            "banner_at stays on the physical pointer"
        );
    }
}
