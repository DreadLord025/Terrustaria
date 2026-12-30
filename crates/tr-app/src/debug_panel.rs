//! The F3 developer workbench — the `tr-app` adapter.
//!
//! The panel's state, layout, hit-testing and input→intent translation live in
//! the separate `tr-debug` crate ([`tr_debug`]); this file supplies the three
//! host-side pieces it cannot know:
//!
//! 1. the **rows** (item/NPC/boss/recipe/world tables),
//! 2. the **drawing** (`SpriteRenderer` + `Lookups`),
//! 3. the **application** of an [`Event`] to the game state.
//!
//! Compiled only with the `debug` feature: `cargo build --release` without it
//! contains no panel, no this module and no its call sites.
//!
//! Open/close: F3. Tabs: Items / NPCs / Bosses / World / Recipes.

use crate::app::App;
use crate::assets::Lookups;
use crate::npc::{Npc, NpcKind};
use glam::Vec2;
use tr_core::TILE_PX;
use tr_debug::{Event, ICON, Layout, PAD, PW, Panel, ROW_H, Tab};
use tr_render::SpriteRenderer;

pub use tr_debug::{Panel as DebugPanel, Tab as PanelTab};

// ---- The data lists ----

/// All the item names/ids from the registry.
fn all_items() -> Vec<(u16, &'static str)> {
    crate::itemdata::ITEMS
        .iter()
        .filter(|d| d.id > 0 && !d.name.is_empty())
        .map(|d| (d.id, d.name))
        .collect()
}

fn filtered_items(filter: &str) -> Vec<(u16, &'static str)> {
    let all = all_items();
    if filter.is_empty() {
        return all;
    }
    let f = filter.to_lowercase();
    all.into_iter()
        .filter(|(_, name)| name.to_lowercase().contains(&f))
        .collect()
}

fn matches(filter: &str, name: &str) -> bool {
    filter.is_empty() || name.to_lowercase().contains(&filter.to_lowercase())
}

/// The recipe rows whose result item name matches the filter (the Recipes
/// tab shows the search field and accepts its input like the other tabs).
fn filtered_recipes(filter: &str) -> Vec<&'static crate::craft::Recipe> {
    // Lower-case the filter once, not once per recipe row.
    let f = filter.to_lowercase();
    crate::craft::RECIPES
        .iter()
        .filter(|r| {
            if f.is_empty() {
                return true;
            }
            let name = crate::itemdata::ITEMS
                .get(r.create.0 as usize)
                .map(|d| d.name)
                .unwrap_or("");
            name.to_lowercase().contains(&f)
        })
        .collect()
}

const NPC_LIST: [(NpcKind, &str, &str); 35] = [
    (NpcKind::Slime, "Blue Slime", "NPC_1"),
    (NpcKind::Zombie, "Zombie", "NPC_3"),
    (NpcKind::DemonEye, "Demon Eye", "NPC_2"),
    (NpcKind::Skeleton, "Skeleton", "NPC_21"),
    (NpcKind::CaveBat, "Cave Bat", "NPC_49"),
    (NpcKind::UndeadMiner, "Undead Miner", "NPC_44"),
    (NpcKind::DevourerHead, "Devourer", "NPC_7"),
    (NpcKind::GiantWormHead, "Giant Worm", "NPC_10"),
    (NpcKind::EaterOfSouls, "Eater of Souls", "NPC_6"),
    (NpcKind::Hornet, "Hornet", "NPC_42"),
    (NpcKind::MeteorHead, "Meteor Head", "NPC_23"),
    (NpcKind::GoblinSorcerer, "Goblin Sorc.", "NPC_29"),
    (NpcKind::Tim, "Tim", "NPC_45"),
    (NpcKind::DarkCaster, "Dark Caster", "NPC_32"),
    (NpcKind::FireImp, "Fire Imp", "NPC_24"),
    (NpcKind::Piranha, "Piranha", "NPC_58"),
    (NpcKind::Goldfish, "Goldfish", "NPC_55"),
    (NpcKind::Shark, "Shark", "NPC_65"),
    (NpcKind::Deerclops, "Deerclops", "NPC_668"),
    (NpcKind::GoblinTinkerer, "Gob. Tinkerer", "NPC_107"),
    (NpcKind::BoundGoblin, "Bound Goblin", "NPC_105"),
    (NpcKind::TravellingMerchant, "Traveling Merchant", "NPC_368"),
    (NpcKind::Angler, "Angler", "NPC_369"),
    (NpcKind::SleepingAngler, "Sleeping Angler", "NPC_376"),
    (NpcKind::Wizard, "Wizard", "NPC_108"),
    (NpcKind::BoundWizard, "Bound Wizard", "NPC_106"),
    (NpcKind::Mechanic, "Mechanic", "NPC_124"),
    (NpcKind::BoundMechanic, "Bound Mechanic", "NPC_123"),
    (NpcKind::Stylist, "Stylist", "NPC_353"),
    (NpcKind::WebbedStylist, "Webbed Stylist", "NPC_354"),
    (NpcKind::TaxCollector, "Tax Collector", "NPC_441"),
    (NpcKind::Golfer, "Golfer", "NPC_588"),
    (NpcKind::SleepingGolfer, "Sleeping Golfer", "NPC_589"),
    (NpcKind::Zoologist, "Zoologist", "NPC_633"),
    (NpcKind::Princess, "Princess", "NPC_663"),
];

/// Every boss row. The tuple is `(spawn root kind, display name, atlas sheet)`.
/// The first field is **the kind the row spawns** — [`spawn_boss`] drives the
/// spawn straight from this table, so a row can never spawn a different boss
/// (the old King-Slime/Eye swap). The third field is the vanilla
/// `TextureAssets.Npc[type]` sheet (the `NPCID` id in the name); the
/// multi-part bosses list their *root* part and [`spawn_boss`] adds the rest.
///
/// C# sources: the per-kind `SetDefaults` ids in `NPCID.cs` and the boss
/// roster itself — the progression bosses (`Main.cs:66830` Moon Lord = type
/// 398, `NPC.cs:81451-81612` `SpawnOnPlayer`) plus the event/invasion bosses
/// (`NPCID.cs` 315/325/327/344/345/346/491/551/565/577/618).
const BOSS_LIST: &[(NpcKind, &str, &str)] = &[
    // Pre-hardmode.
    (NpcKind::KingSlime, "King Slime", "NPC_50"),
    (NpcKind::EyeOfCthulhu, "Eye of Cthulhu", "NPC_4"),
    (NpcKind::BrainOfCthulhu, "Brain of Cthulhu", "NPC_266"),
    (NpcKind::EaterOfWorldsHead, "Eater of Worlds", "NPC_13"),
    (NpcKind::QueenBee, "Queen Bee", "NPC_222"),
    (NpcKind::SkeletronHead, "Skeletron", "NPC_35"),
    (NpcKind::Deerclops, "Deerclops", "NPC_668"),
    (NpcKind::WallOfFlesh, "Wall of Flesh", "NPC_113"),
    // Hardmode.
    (NpcKind::QueenSlimeBoss, "Queen Slime", "NPC_657"),
    (NpcKind::TheDestroyer, "The Destroyer", "NPC_134"),
    (NpcKind::Retinazer, "Retinazer", "NPC_125"),
    (NpcKind::Spazmatism, "Spazmatism", "NPC_126"),
    (NpcKind::SkeletronPrime, "Skeletron Prime", "NPC_127"),
    (NpcKind::Plantera, "Plantera", "NPC_262"),
    (NpcKind::Golem, "Golem", "NPC_245"),
    (NpcKind::DukeFishron, "Duke Fishron", "NPC_370"),
    // fix15 H34 — `NPCID.CultistBoss` 439 owns NPC_439 (46x1024, sixteen
    // 46x64 rows); the old row stood on NPC_422's Vortex-tower art.
    (NpcKind::AncientCultist, "Lunatic Cultist", "NPC_439"),
    (NpcKind::EmpressOfLight, "Empress of Light", "NPC_636"),
    // `Main.cs:66830`'s `SpawnOnPlayer(…, 398)` — the core spawns the head and
    // the two hands on its own first ticks.
    (NpcKind::MoonLordCore, "Moon Lord", "NPC_398"),
    // Event bosses (Pumpkin Moon / Frost Moon / Halloween).
    (NpcKind::MourningWood, "Mourning Wood", "NPC_325"),
    (NpcKind::Pumpking, "Pumpking", "NPC_327"),
    (NpcKind::Everscream, "Everscream", "NPC_344"),
    (NpcKind::IceQueen, "Ice Queen", "NPC_345"),
    (NpcKind::SantaNK1, "Santa-NK1", "NPC_346"),
    (NpcKind::HeadlessHorseman, "Headless Horseman", "NPC_315"),
    // Invasion bosses.
    (NpcKind::FlyingDutchman, "Flying Dutchman", "NPC_491"),
    (NpcKind::MartianSaucer, "Martian Saucer", "NPC_392"),
    (NpcKind::DD2Betsy, "Betsy", "NPC_551"),
    (NpcKind::DD2OgreT3, "Ogre", "NPC_577"),
    (NpcKind::DD2DarkMageT3, "Dark Mage", "NPC_565"),
    // Blood Moon fishing boss (`NPCID.BloodNautilus`, 618). The sheet is in
    // `STATIC_SHEET_NAMES` (`assets.rs`), so the row draws its icon.
    (NpcKind::BloodNautilus, "Dreadnautilus", "NPC_618"),
];

/// The row count of a tab, after the filter. `World` is a fixed menu; `Recipes`
/// counts the generated recipe table.
pub(crate) fn row_count(panel: &Panel, tab: Tab) -> usize {
    match tab {
        Tab::Items => filtered_items(&panel.filter).len(),
        Tab::Npcs => NPC_LIST
            .iter()
            .filter(|(_, name, _)| matches(&panel.filter, name))
            .count(),
        Tab::Bosses => BOSS_LIST
            .iter()
            .filter(|(_, name, _)| matches(&panel.filter, name))
            .count(),
        Tab::World => 17,
        Tab::Recipes => filtered_recipes(&panel.filter).len(),
    }
}

// ---- The colours ----

const W: [f32; 4] = [1.0; 4];
const G: [f32; 4] = [0.4, 1.0, 0.4, 1.0];
const R: [f32; 4] = [1.0, 0.4, 0.4, 1.0];
const Y: [f32; 4] = [1.0, 1.0, 0.4, 1.0];
const C: [f32; 4] = [0.4, 1.0, 1.0, 1.0];
const GR: [f32; 4] = [0.6; 4];
const BG: [f32; 4] = [0.05, 0.05, 0.08, 0.92];
const SEL: [f32; 4] = [0.10, 0.16, 0.24, 0.95];

fn txt(r: &mut SpriteRenderer, l: &Lookups, x: f32, y: f32, s: f32, c: [f32; 4], t: &str) {
    crate::ui::text::hud_text(r, l, x, y, s, c, t);
}

/// The height of one category band.
const HEADER_H: f32 = 18.0;

/// The category bands of a tab: `(first row, label)`. The band draws *above*
/// its first row. The Lists/Actions/System sections follow the row order of
/// [`world_rows`]; the single-tab categories name the list itself.
fn header_rows(tab: Tab) -> &'static [(usize, &'static str)] {
    match tab {
        Tab::Items => &[(0, "ITEMS")],
        Tab::Npcs => &[(0, "NPCS")],
        Tab::Bosses => &[(0, "BOSSES")],
        Tab::Recipes => &[(0, "RECIPES")],
        Tab::World => &[
            (0, "WORLD"),
            (7, "EVENTS"),
            (12, "MAP"),
            (14, "WEATHER"),
            (16, "SYSTEM"),
        ],
    }
}

/// The y of `row` in the list, counting the category bands above it. The list
/// itself is the caller's viewport rect.
fn row_y(list: [f32; 4], tab: Tab, row: usize) -> f32 {
    let bands = header_rows(tab)
        .iter()
        .filter(|(first, _)| *first <= row)
        .count();
    list[1] + row as f32 * ROW_H + bands as f32 * HEADER_H
}

/// The scroll offset in px of the first visible row.
///
/// Bands scrolled past are consumed, so the first visible row normally sits on
/// the viewport's top edge. When that row *starts* a category band, the band is
/// drawn in the `HEADER_H` slot directly above it, so the offset keeps that
/// band on screen (otherwise the row-0 band sits above the viewport and the
/// "ITEMS"/"NPCS"/… label never renders).
fn scroll_offset(list: [f32; 4], tab: Tab, scroll_row: usize) -> f32 {
    let starts_band = header_rows(tab)
        .iter()
        .any(|(first, _)| *first == scroll_row);
    let band_slot = if starts_band { HEADER_H } else { 0.0 };
    row_y(list, tab, scroll_row) - list[1] - band_slot
}

/// Map a viewport y back to the row under it (`None` on a band, on a partly
/// clipped bottom row, or past the last row). Mirrors the draw's geometry, so
/// clicks and pixels agree: the draw breaks at the first row whose bottom
/// (`y + ROW_H`) would spill past the list bottom, so the blank strip below
/// the last drawn row must not activate the undrawn row.
fn row_at(list: [f32; 4], tab: Tab, first: usize, total: usize, mouse_y: f32) -> Option<usize> {
    let offset = scroll_offset(list, tab, first);
    for row in first..total {
        let y = row_y(list, tab, row) - offset;
        if y + ROW_H > list[1] + list[3] {
            return None;
        }
        if mouse_y >= y && mouse_y < y + ROW_H {
            return Some(row);
        }
    }
    None
}

/// Keep the panel fully on screen (`Main.screenWidth/Height`). The default
/// position (900, 60) would run 40 px off a 1280-wide surface (`900 + PW`).
/// The geometry lives in `tr-debug` (`Panel::layout`/`Panel::drag` clamp with
/// the same rule), so this is the host-side name for the shared clamp.
pub fn clamp_pos(pos: Vec2, screen: Vec2) -> Vec2 {
    tr_debug::clamp_pos(pos, screen)
}

/// Pixel-measured fit: the string, or the longest ".."-terminated prefix
/// whose measured width fits `max_w`. This is the port's trim for the
/// `DrawBorderStringMeasured` `maxCharactersDisplayed` arm (`Utils.cs:2659-2669`);
/// `Utils.TrimUserString` (`Utils.cs:3002-3013`) is a character-count
/// `Substring` with no ellipsis, not this helper.
fn fit(r: &SpriteRenderer, l: &Lookups, text: &str, max_w: f32, scale: f32) -> String {
    use crate::ui::text::hud_text_width;
    if hud_text_width(r, l, text, scale) <= max_w {
        return text.to_string();
    }
    if hud_text_width(r, l, "..", scale) > max_w {
        return String::new();
    }
    let slice = |chars: usize| {
        text.char_indices()
            .nth(chars)
            .map(|(i, _)| i)
            .unwrap_or(text.len())
    };
    let mut lo = 0usize;
    let mut hi = text.chars().count();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cut = slice(mid);
        let mut probe = String::with_capacity(cut + 2);
        probe.push_str(&text[..cut]);
        probe.push_str("..");
        if hud_text_width(r, l, &probe, scale) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let cut = slice(lo);
    let mut out = String::with_capacity(cut + 2);
    out.push_str(&text[..cut]);
    out.push_str("..");
    out
}

/// A flat filled rect (the panel background / the selected row). `white_uv`
/// is the atlas' known-white pixel, so the fill no longer depends on an item
/// sheet being packed — the old `Item_1` lookup silently drew nothing when it
/// was not (`ui_inv_bg13` is absent too, which is why the panel had no fill).
fn fill(r: &mut SpriteRenderer, rect: [f32; 4], c: [f32; 4]) {
    let uv = r.white_uv();
    r.push_ui_sprite([rect[0], rect[1]], [rect[2], rect[3]], uv, c);
}

/// The row background under the text: `None` keeps the panel's own `BG` fill
/// (the vanilla-style plain list), `Some(SEL)` marks the keyboard-focused row.
///
/// There is deliberately **no zebra striping**: the old `[1, 1, 1, 0.035]`
/// every-other-row fill was not a subtle grey. The UI batch blends
/// premultiplied (`src_factor = One`, `tr-render/src/sprite.rs`'s
/// `BlendMode::AlphaBlend`), so a near-1.0 white RGB with a tiny alpha
/// composites as a near-white row — the white `W` text then vanished on every
/// second row (the 2026-11-30 playtest bug 43).
fn row_bg(focused: bool) -> Option<[f32; 4]> {
    focused.then_some(SEL)
}

/// The source rect size for a row icon: a packed sheet samples its own packed
/// rect, clamped to the sheet, and NPC_439's cultist strip samples exactly
/// one 46x64 frame of its 46x1024 column. The old fixed 100x100 default
/// overran every sheet narrower or shorter than 100 px into the atlas
/// neighbours.
fn icon_frame(sheet_name: &str, sheet_w: f32, sheet_h: f32) -> (f32, f32) {
    match sheet_name {
        "NPC_439" => (46.0, 64.0),
        _ => (sheet_w, sheet_h),
    }
}

/// Draws the item/NPC icon from the atlas (the 18x18 thumbnail). The panel
/// lives in interface space, so the quad goes into the UI batch like `fill`.
/// `Item_<id>` resolves through `Lookups::item_icon` (with the
/// `TextureCopyLoad` aliases) and the item's `DrawAnimationVertical` first
/// frame (`item_anim_frame`), so animated strips show one frame.
fn icon(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet_name: &str,
    x: f32,
    y: f32,
    size: f32,
) {
    if let Some(id) = sheet_name
        .strip_prefix("Item_")
        .and_then(|s| s.parse::<u16>().ok())
    {
        let frame = crate::item::item_anim_frame(id, 0)
            .and_then(|(fy, rows, trim)| lookups.item_icon_frame(id, fy, rows, trim))
            .or_else(|| lookups.item_icon(id));
        if let Some((uv, _, _)) = frame {
            r.push_ui_sprite([x, y], [size, size], uv, [1.0; 4]);
        }
        return;
    }
    let (fw, fh) = sample_frame(r, sheet_name);
    if let Some(uv) = r.uv(sheet_name, 0.0, 0.0, fw, fh) {
        r.push_ui_sprite([x, y], [size, size], uv, [1.0; 4]);
    }
}

/// The source rect size to sample for a non-item icon: the sheet's own packed
/// rect (`r.sheets`) through [`icon_frame`]; an unpacked sheet returns zero,
/// which `r.uv` rejects.
fn sample_frame(r: &SpriteRenderer, sheet_name: &str) -> (f32, f32) {
    let Some(rect) = r.sheets.get(sheet_name) else {
        return (0.0, 0.0);
    };
    let aw = r.atlas_size.0 as f32;
    let ah = r.atlas_size.1 as f32;
    let w = ((rect[2] - rect[0]) * aw).max(1.0);
    let h = ((rect[3] - rect[1]) * ah).max(1.0);
    icon_frame(sheet_name, w, h)
}

// ---- The draw ----

pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    panel: &Panel,
    npcs: &[Npc],
    world: &tr_core::World,
    stepper_paused: bool,
    god_mode: bool,
    raining: bool,
    sandstorm: bool,
) {
    if !panel.open {
        return;
    }
    // Keep the workbench on screen: the default (900, 60) would put its right
    // edge 40 px past a 1280-wide surface (`900 + PW`).
    let l = Layout::new(clamp_pos(panel.pos, screen));
    // The solid backplate first (the nine-slice is absent from the packed
    // atlas, so the old `draw_inv_bg`-only path left the panel transparent),
    // then the nine-slice on top when the atlas does carry it.
    fill(r, l.panel, BG);
    crate::ui::tooltip::draw_inv_bg(r, lookups, l.panel, BG);
    fill(r, l.title, SEL);
    // The title bar (the drag handle) with its accent rule.
    txt(
        r,
        lookups,
        l.title[0] + PAD,
        l.title[1] + 2.0,
        0.9,
        C,
        "DEBUG WORKBENCH",
    );
    fill(
        r,
        [l.title[0], l.title[1] + l.title[3] - 2.0, l.title[2], 2.0],
        C,
    );
    // Build the filtered list once per frame and reuse it for the status count
    // (`row_count` below would rebuild the whole list a second time).
    let items = if panel.tab == Tab::Items {
        Some(filtered_items(&panel.filter))
    } else {
        None
    };
    let recipes = if panel.tab == Tab::Recipes {
        Some(filtered_recipes(&panel.filter))
    } else {
        None
    };
    let total = match panel.tab {
        Tab::Items => items.as_ref().map_or(0, |v| v.len()),
        Tab::Recipes => recipes.as_ref().map_or(0, |v| v.len()),
        _ => row_count(panel, panel.tab),
    };
    // `1/0` reads as "row 1 of nothing": an empty list is `0/0`, and a scroll
    // past the end clamps the numerator to the last row.
    let row_no = if total == 0 {
        0
    } else {
        (panel.scroll_row() + 1).min(total)
    };
    let status = fit(
        r,
        lookups,
        &format!("{}  {}/{}", tab_label(panel.tab), row_no, total),
        150.0,
        0.6,
    );
    txt(
        r,
        lookups,
        l.title[0] + PW - 8.0 - crate::ui::text::hud_text_width(r, lookups, &status, 0.6),
        l.title[1] + 3.0,
        0.6,
        GR,
        &status,
    );

    // The tab rail.
    for (i, (label, tab)) in tr_debug::TABS.iter().enumerate() {
        let tr = l.tab(i);
        let active = panel.tab == *tab;
        if active {
            fill(r, tr, SEL);
            fill(r, [tr[0], tr[1], 3.0, tr[3]], C);
        }
        let c = if active { G } else { GR };
        let text = fit(r, lookups, label, tr[2] - 8.0, 0.75);
        txt(r, lookups, tr[0] + 8.0, tr[1] + 4.0, 0.75, c, &text);
    }

    // The filter field, with the search affordance.
    let filter = fit(
        r,
        lookups,
        &format!("Search: {}", panel.filter),
        l.filter[2] - 4.0,
        0.75,
    );
    txt(r, lookups, l.filter[0], l.filter[1] + 2.0, 0.75, C, &filter);

    // The visible rows, with the category bands. `UIList`-style clipping keeps
    // a partly scrolled row from spilling out of the panel.
    let first = panel.scroll_row();
    let offset = scroll_offset(l.list, panel.tab, first);
    let mut rows: Vec<(usize, f32)> = Vec::new();
    let mut row = first;
    while row < total {
        let y = row_y(l.list, panel.tab, row) - offset;
        if y + ROW_H > l.list[1] + l.list[3] {
            break;
        }
        rows.push((row, y));
        row += 1;
    }

    r.push_clip(l.list);
    // The category bands above their first row.
    for (first_row, label) in header_rows(panel.tab) {
        if *first_row < first {
            continue;
        }
        let y = row_y(l.list, panel.tab, *first_row) - offset - HEADER_H;
        if y < l.list[1] || y + HEADER_H > l.list[1] + l.list[3] {
            continue;
        }
        fill(
            r,
            [l.list[0], y, l.list[2], HEADER_H],
            [0.10, 0.14, 0.20, 0.95],
        );
        fill(r, [l.list[0], y, l.list[2], 1.0], C);
        txt(r, lookups, l.list[0] + 4.0, y + 1.0, 0.65, G, label);
    }

    let entries: Vec<&(NpcKind, &str, &str)> = match panel.tab {
        Tab::Bosses => BOSS_LIST
            .iter()
            .filter(|(_, name, _)| matches(&panel.filter, name))
            .collect(),
        Tab::Npcs => NPC_LIST
            .iter()
            .filter(|(_, name, _)| matches(&panel.filter, name))
            .collect(),
        _ => Vec::new(),
    };
    let world_list = if panel.tab == Tab::World {
        Some(world_rows(
            world,
            stepper_paused,
            god_mode,
            raining,
            sandstorm,
        ))
    } else {
        None
    };

    for (idx, y) in &rows {
        let idx = *idx;
        let y = *y;
        // The focused row's accent only; every other row stays on the panel
        // BG (the plain list style — see [`row_bg`]).
        if let Some(bg) = row_bg(panel.focus == Some(idx)) {
            fill(r, [l.list[0], y, l.list[2], ROW_H], bg);
            fill(r, [l.list[0], y, 3.0, ROW_H], C);
        }
        match panel.tab {
            Tab::Items => {
                let Some((id, name)) = items.as_ref().and_then(|v| v.get(idx)) else {
                    continue;
                };
                icon(r, lookups, &format!("Item_{}", id), l.list[0] + 4.0, y, ICON);
                let text = fit(
                    r,
                    lookups,
                    &format!("{} [{}]", name, id),
                    l.list[2] - ICON - 14.0,
                    0.7,
                );
                txt(r, lookups, l.list[0] + ICON + 8.0, y + 2.0, 0.7, W, &text);
            }
            Tab::Npcs | Tab::Bosses => {
                let Some((kind, name, tex)) = entries.get(idx) else {
                    continue;
                };
                icon(r, lookups, tex, l.list[0] + 4.0, y, ICON);
                let alive = npcs.iter().any(|n| n.kind == *kind && n.hp > 0);
                let count = npcs.iter().filter(|n| n.kind == *kind && n.hp > 0).count();
                let boss = panel.tab == Tab::Bosses;
                let (c, suffix) = if boss {
                    if alive {
                        (R, " [LIVE]".to_string())
                    } else {
                        (G, String::new())
                    }
                } else if count > 0 {
                    (Y, format!(" [{}]", count))
                } else {
                    (W, String::new())
                };
                let text = fit(
                    r,
                    lookups,
                    &format!("{name}{suffix}"),
                    l.list[2] - ICON - 14.0,
                    0.7,
                );
                txt(r, lookups, l.list[0] + ICON + 8.0, y + 2.0, 0.7, c, &text);
            }
            Tab::World => {
                let Some((label, c)) = world_list.as_ref().and_then(|v| v.get(idx)) else {
                    continue;
                };
                let text = fit(r, lookups, label, l.list[2] - 8.0, 0.75);
                txt(r, lookups, l.list[0] + 4.0, y + 2.0, 0.75, *c, &text);
            }
            Tab::Recipes => {
                let Some(recipe) = recipes.as_ref().and_then(|v| v.get(idx)) else {
                    continue;
                };
                let (id, count) = recipe.create;
                icon(r, lookups, &format!("Item_{}", id), l.list[0] + 4.0, y, ICON);
                let name = crate::itemdata::ITEMS
                    .get(id as usize)
                    .map(|d| d.name)
                    .unwrap_or("?");
                let text = fit(
                    r,
                    lookups,
                    &format!("{} x{}", name, count),
                    l.list[2] - ICON - 14.0,
                    0.7,
                );
                txt(r, lookups, l.list[0] + ICON + 8.0, y + 2.0, 0.7, W, &text);
            }
        }
    }
    r.pop_clip();

    // The footer: the selected row's details (the inspector strip).
    let hint = match panel.focus {
        Some(i) => format!("row {} — Enter to apply", i + 1),
        None => "wheel: scroll · arrows: focus · Enter: apply · F3: close".to_string(),
    };
    let hint = fit(r, lookups, &hint, l.footer[2], 0.7);
    txt(r, lookups, l.footer[0], l.footer[1] + 2.0, 0.7, GR, &hint);
}

/// The tab's name for the status strip.
fn tab_label(tab: Tab) -> &'static str {
    tr_debug::TABS
        .iter()
        .find(|(_, t)| *t == tab)
        .map(|(label, _)| *label)
        .unwrap_or("?")
}

/// The World tab's 17 rows. The order is the click dispatch's (`world_click`).
fn world_rows(
    world: &tr_core::World,
    stepper_paused: bool,
    god_mode: bool,
    raining: bool,
    sandstorm: bool,
) -> Vec<(String, [f32; 4])> {
    vec![
        (
            format!("Hardmode: {}", if world.hard_mode { "ON" } else { "OFF" }),
            if world.hard_mode { R } else { G },
        ),
        (
            format!("Time: {}", if world.day_time { "Day" } else { "Night" }),
            W,
        ),
        (
            format!(
                "Blood Moon: {}",
                if world.blood_moon { "ON" } else { "OFF" }
            ),
            if world.blood_moon { R } else { G },
        ),
        ("Set Day".to_string(), W),
        ("Set Night".to_string(), W),
        ("Set Noon".to_string(), W),
        ("Set Midnight".to_string(), W),
        (
            // The C# has one `invasionType` (1 goblins / 2 frost / 3 pirates /
            // 4 martians) — the row names whichever army is live.
            if world.invasion_type > 0 {
                let army = match world.invasion_type {
                    2 => "Frost Legion",
                    3 => "Pirates",
                    4 => "Martians",
                    _ => "Goblin Army",
                };
                format!("{army}: {} left (click to end)", world.invasion_size)
            } else if world.downed_goblins {
                "Goblin Army: defeated".to_string()
            } else {
                "Goblin Army: OFF (click to start)".to_string()
            },
            if world.invasion_type > 0 { R } else { Y },
        ),
        (
            format!(
                "Slime Rain: {}",
                if world.slime_rain { "ON" } else { "OFF" }
            ),
            if world.slime_rain { R } else { G },
        ),
        ("Kill All NPCs".to_string(), R),
        (
            format!("Pause World: {}", if stepper_paused { "ON" } else { "OFF" }),
            if stepper_paused { R } else { G },
        ),
        // S1-E-34 — the debug god-mode toggle. It rides a *separate*,
        // port-only field (`Player.debug_god_mode`; C# has no debug god flag):
        // the Journey power's `creative_god_mode` is never clobbered, and the
        // god-mode gates (`Hurt`, `KillMe`, `Update_NPCCollision`, the pool
        // refill) check `creative_god_mode || debug_god_mode`.
        (
            format!("God Mode: {}", if god_mode { "ON" } else { "OFF" }),
            if god_mode { R } else { G },
        ),
        ("Reveal Map (pretty)".to_string(), W),
        ("Clear Map".to_string(), W),
        // S1-E-35 — the weather toggles. Both ride the vanilla entry
        // points (never a hand-written state write): the rain row is
        // `Main.StartRain` / `Main.StopRain`, the storm row is
        // `Sandstorm.StartSandstorm` / `StopSandstorm`. The mod cited by the
        // row (HEROsMod `GeneralMessages.cs:467-520`) is not in `decompiled/`
        // — its local half is exactly these calls, the network sync half is
        // out of scope for the single-player port (the recorded deviation).
        (
            format!("Rain: {}", if raining { "ON" } else { "OFF" }),
            if raining { R } else { G },
        ),
        (
            format!("Sandstorm: {}", if sandstorm { "ON" } else { "OFF" }),
            if sandstorm { R } else { G },
        ),
        // The `/quit` debug chat command (`Testing/ChatCommands/ToolkitDebugCommands.cs:232-237`:
        // `WorldGen.JustQuit()`), the panel being the chat dispatcher's
        // stand-in (the S1-E-29 recorded deviation, the `pauseworld` row's
        // precedent) — the W4-g24/g73 quit-stop keep-one's F3 consumer.
        // W4-g24 doc-sweep — the `/quit` debug chat command
        // (`Testing/ChatCommands/ToolkitDebugCommands.cs:232-237`: `WorldGen.JustQuit()`), the
        // panel being the chat dispatcher's stand-in (the S1-E-29 recorded
        // deviation, the `pauseworld` row's precedent).
        ("Quit (no save)".to_string(), R),
    ]
}

// ---- The input ----

/// The left click: the panel hit-tests, then the host applies the intent.
pub fn handle_click(app: &mut App, mouse: Vec2) -> bool {
    if !app.debug_panel.open {
        return false;
    }
    // The draw clamps in the `Main.UIScale` space (`draw.rs` passes
    // `ui_screen`), so the hit test must clamp there too — `screen_size` is the
    // swapchain in pixels and `hud_pointer` is already UI space.
    let (sw, sh) = app.hud_screen_size();
    // The draw clamps the panel origin, so the hit test and the drag grab use
    // that same clamped origin: taking the offset from the unclamped `pos`
    // would make the first `drag()` jump by the clamp delta.
    let origin = clamp_pos(app.debug_panel.pos, Vec2::new(sw, sh));
    let l = Layout::new(origin);
    if !tr_debug::in_rect(mouse, l.panel) {
        return false;
    }
    // The title bar starts the drag.
    if tr_debug::in_rect(mouse, l.title) {
        let off = mouse - origin;
        app.debug_panel.drag_offset = Some(off);
        return true;
    }
    // The tab rail.
    for (i, (_, tab)) in tr_debug::TABS.iter().enumerate() {
        if tr_debug::in_rect(mouse, l.tab(i)) {
            if app.debug_panel.tab != *tab {
                app.debug_panel.tab = *tab;
                app.debug_panel.scroll = 0.0;
                app.debug_panel.focus = None;
            }
            apply(app, Event::TabSelected(*tab));
            return true;
        }
    }
    // The rows — the header-aware mapping keeps clicks on the drawn rows (a
    // category band swallows its own pixels).
    let tab = app.debug_panel.tab;
    let total = row_count(&app.debug_panel, tab);
    let first = app.debug_panel.scroll_row();
    if mouse.x >= l.list[0] && mouse.x < l.list[0] + l.list[2] {
        if let Some(row) = row_at(l.list, tab, first, total, mouse.y) {
            app.debug_panel.focus = Some(row);
            apply(app, Event::RowClicked { tab, row });
        }
    }
    true
}

/// Applies an intent. The **semantics are the pre-existing ones**, verbatim —
/// the crate only moved the hit-testing out.
pub(crate) fn apply(app: &mut App, event: Event) {
    match event {
        Event::Toggled(_) | Event::TabSelected(_) | Event::FilterChanged | Event::Scrolled => {}
        Event::RowClicked { tab, row } => match tab {
            Tab::Items => {
                if let Some((id, _)) = filtered_items(&app.debug_panel.filter).get(row) {
                    give_item(app, *id, 1);
                }
            }
            Tab::Npcs => {
                let entries: Vec<(NpcKind, &str, &str)> = NPC_LIST
                    .iter()
                    .filter(|(_, name, _)| matches(&app.debug_panel.filter, name))
                    .copied()
                    .collect();
                if let Some((kind, _, _)) = entries.get(row) {
                    // Deerclops is also a Bosses row; the NPC copy routes
                    // through the boss spawn so the `SpawnOnPlayer` gates and
                    // the `SpawnBoss` stamp apply instead of `_ => None`.
                    if *kind == NpcKind::Deerclops {
                        spawn_boss(app, *kind);
                    } else {
                        spawn_npc(app, *kind);
                    }
                }
            }
            Tab::Bosses => {
                let entries: Vec<(NpcKind, &str, &str)> = BOSS_LIST
                    .iter()
                    .filter(|(_, name, _)| matches(&app.debug_panel.filter, name))
                    .copied()
                    .collect();
                if let Some((kind, _, _)) = entries.get(row) {
                    spawn_boss(app, *kind);
                }
            }
            Tab::World => world_click(app, row),
            Tab::Recipes => {
                if let Some(recipe) = filtered_recipes(&app.debug_panel.filter).get(row) {
                    let (id, count) = recipe.create;
                    give_item(app, id, count);
                }
            }
        },
    }
}

/// The keys: F3 toggles, the rest is the filter or the list navigation.
pub fn handle_key(app: &mut App, code: winit::keyboard::KeyCode) -> bool {
    use winit::keyboard::KeyCode;
    if code == KeyCode::F3 {
        app.debug_panel.toggle();
        return true;
    }
    if !app.debug_panel.open {
        return false;
    }
    let rows = row_count(&app.debug_panel, app.debug_panel.tab);
    if let Some(c) = key_char(code) {
        app.debug_panel.push_filter(c);
        return true;
    }
    match code {
        KeyCode::Backspace => {
            app.debug_panel.pop_filter();
            true
        }
        KeyCode::ArrowDown => {
            let moved = app.debug_panel.move_focus(1, rows);
            if moved {
                keep_focus_visible(app);
            }
            moved
        }
        KeyCode::ArrowUp => {
            let moved = app.debug_panel.move_focus(-1, rows);
            if moved {
                keep_focus_visible(app);
            }
            moved
        }
        KeyCode::Enter | KeyCode::NumpadEnter => match app.debug_panel.activate(rows) {
            Some(e) => {
                apply(app, e);
                true
            }
            None => false,
        },
        _ => false,
    }
}

/// The category bands (`HEADER_H` each) take vertical room the plain
/// `Panel::visible_rows` count does not know about, so a focused row can sit
/// just below the viewport. Re-derive the band-aware count exactly as
/// [`handle_scroll`] does and scroll the focused row into view.
fn keep_focus_visible(app: &mut App) {
    let Some(focus) = app.debug_panel.focus else {
        return;
    };
    let (sw, sh) = app.hud_screen_size();
    let l = Layout::new(clamp_pos(app.debug_panel.pos, Vec2::new(sw, sh)));
    let tab = app.debug_panel.tab;
    let total = row_count(&app.debug_panel, tab);
    let first = app.debug_panel.scroll_row();
    let offset = scroll_offset(l.list, tab, first);
    let mut visible = 0usize;
    let mut row = first;
    while row < total {
        let y = row_y(l.list, tab, row) - offset;
        if y + ROW_H > l.list[1] + l.list[3] {
            break;
        }
        visible += 1;
        row += 1;
    }
    let visible = visible.max(1);
    let top = app.debug_panel.scroll_row();
    if focus < top {
        app.debug_panel.scroll = focus as f32;
    } else if focus >= top + visible {
        app.debug_panel.scroll = (focus + 1 - visible) as f32;
    }
}

fn key_char(code: winit::keyboard::KeyCode) -> Option<char> {
    use winit::keyboard::KeyCode;
    match code {
        KeyCode::KeyA => Some('a'),
        KeyCode::KeyB => Some('b'),
        KeyCode::KeyC => Some('c'),
        KeyCode::KeyD => Some('d'),
        KeyCode::KeyE => Some('e'),
        KeyCode::KeyF => Some('f'),
        KeyCode::KeyG => Some('g'),
        KeyCode::KeyH => Some('h'),
        KeyCode::KeyI => Some('i'),
        KeyCode::KeyJ => Some('j'),
        KeyCode::KeyK => Some('k'),
        KeyCode::KeyL => Some('l'),
        KeyCode::KeyM => Some('m'),
        KeyCode::KeyN => Some('n'),
        KeyCode::KeyO => Some('o'),
        KeyCode::KeyP => Some('p'),
        KeyCode::KeyQ => Some('q'),
        KeyCode::KeyR => Some('r'),
        KeyCode::KeyS => Some('s'),
        KeyCode::KeyT => Some('t'),
        KeyCode::KeyU => Some('u'),
        KeyCode::KeyV => Some('v'),
        KeyCode::KeyW => Some('w'),
        KeyCode::KeyX => Some('x'),
        KeyCode::KeyY => Some('y'),
        KeyCode::KeyZ => Some('z'),
        KeyCode::Digit0 => Some('0'),
        KeyCode::Digit1 => Some('1'),
        KeyCode::Digit2 => Some('2'),
        KeyCode::Digit3 => Some('3'),
        KeyCode::Digit4 => Some('4'),
        KeyCode::Digit5 => Some('5'),
        KeyCode::Digit6 => Some('6'),
        KeyCode::Digit7 => Some('7'),
        KeyCode::Digit8 => Some('8'),
        KeyCode::Digit9 => Some('9'),
        KeyCode::Space => Some(' '),
        _ => None,
    }
}

/// The wheel (the call site is `app/loop.rs`'s `MouseWheel` arm). The max
/// scroll leaves a full page of rows visible with the category bands counted.
pub fn handle_scroll(app: &mut App, delta: f32) -> bool {
    if !app.debug_panel.open {
        return false;
    }
    // Same space as `handle_click`/`draw`: the `Main.UIScale` screen.
    let (sw, sh) = app.hud_screen_size();
    let l = Layout::new(clamp_pos(app.debug_panel.pos, Vec2::new(sw, sh)));
    let tab = app.debug_panel.tab;
    let total = row_count(&app.debug_panel, tab);
    let first = app.debug_panel.scroll_row();
    let offset = scroll_offset(l.list, tab, first);
    let mut visible = 0usize;
    let mut row = first;
    while row < total {
        let y = row_y(l.list, tab, row) - offset;
        if y + ROW_H > l.list[1] + l.list[3] {
            break;
        }
        visible += 1;
        row += 1;
    }
    let max = total.saturating_sub(visible) as f32;
    let next = (app.debug_panel.scroll - delta * 3.0).clamp(0.0, max);
    // Consume the notch even at either end of the list: the caller only
    // reaches here with the pointer over the open panel, so the wheel must not
    // fall through to the hotbar's selection cycle.
    if next != app.debug_panel.scroll {
        app.debug_panel.scroll = next;
    }
    true
}

/// The drag move: updates the panel's position while dragging (clamped to the
/// HUD screen inside `Panel::drag`, so the panel cannot leave the surface).
/// `mouse` is the logical HUD pointer (`App::hud_pointer` space), the same
/// space as the `drag_offset` stored by `handle_click` (c32136).
pub fn handle_drag(app: &mut App, mouse: Vec2) -> bool {
    let (sw, sh) = app.hud_screen_size();
    app.debug_panel.drag(mouse, Vec2::new(sw, sh))
}

/// The drag end (the mouse release).
pub fn end_drag(app: &mut App) -> bool {
    app.debug_panel.end_drag()
}

// ---- The actions (the semantics are frozen: they predate this work) ----

fn give_item(app: &mut App, item: u16, count: u32) -> bool {
    // G1-7: the full grid/coin/ammo fill; a full carry grid refuses the grant.
    app.fill_pickup(item, 0, count) == 0
}

fn spawn_npc(app: &mut App, kind: NpcKind) {
    let x = app
        .player
        .as_ref()
        .map(|p| ((p.x / TILE_PX) as i32 + 8).clamp(2, app.world.width - 3))
        .unwrap_or(60);
    let y = app
        .player
        .as_ref()
        .map(|p| ((p.y / TILE_PX) as i32 - 3).clamp(2, app.world.height - 3))
        .unwrap_or(60);
    let npc = match kind {
        NpcKind::Slime => Npc::spawn_slime(&app.world, x),
        NpcKind::Zombie => Npc::spawn_zombie(&app.world, x),
        NpcKind::DemonEye => Npc::spawn_eye(&app.world, x),
        NpcKind::Skeleton | NpcKind::UndeadMiner => Npc::spawn_cave_walker(&app.world, x, kind),
        NpcKind::CaveBat => Npc::spawn_cave_flyer(&app.world, x, y, kind),
        NpcKind::DevourerHead | NpcKind::GiantWormHead => {
            let mut h = Npc::spawn_worm_head(&app.world, x, y, kind);
            h.hp = h.max_hp;
            Some(h)
        }
        NpcKind::EaterOfSouls | NpcKind::Hornet | NpcKind::MeteorHead => {
            Npc::spawn_hover(&app.world, x, y, kind)
        }
        NpcKind::GoblinSorcerer | NpcKind::Tim | NpcKind::DarkCaster | NpcKind::FireImp => {
            Npc::spawn_caster(&app.world, x, y, kind)
        }
        NpcKind::Piranha | NpcKind::Goldfish | NpcKind::Shark => {
            Npc::spawn_swimmer(&app.world, x, y, kind)
        }
        NpcKind::GoblinTinkerer => Npc::spawn_town(&app.world, x, kind),
        NpcKind::BoundGoblin => Npc::spawn_caster(&app.world, x, y, kind),
        // The town rows (the `SpawnTownNPC` contract, `WorldGen.cs:5429-5500`):
        // `spawn_town` reuses the Guide ctor and stamps the requested kind's
        // HP/size, so every town NPC the tab lists can actually spawn.
        NpcKind::TravellingMerchant
        | NpcKind::Angler
        | NpcKind::SleepingAngler
        | NpcKind::Wizard
        | NpcKind::BoundWizard
        | NpcKind::Mechanic
        | NpcKind::BoundMechanic
        | NpcKind::Stylist
        | NpcKind::WebbedStylist
        | NpcKind::TaxCollector
        | NpcKind::Golfer
        | NpcKind::SleepingGolfer
        | NpcKind::Zoologist
        | NpcKind::Princess => Npc::spawn_town(&app.world, x, kind),
        _ => None,
    };
    if let Some(n) = npc {
        app.npcs.push(n);
    }
}

/// Spawns the boss a [`BOSS_LIST`] row names. Every row goes through this one
/// function, and the fall-through arm builds the row's *own* kind — there is no
/// aliasing arm that can spawn a different boss (the old King-Slime row reused
/// the surface scan, which silently refused and left the row dead/eyed).
fn spawn_boss(app: &mut App, kind: NpcKind) {
    let x = app
        .player
        .as_ref()
        .map(|p| ((p.x / TILE_PX) as i32 + 12).clamp(2, app.world.width - 3))
        .unwrap_or(60);
    let y = app
        .player
        .as_ref()
        .map(|p| ((p.y / TILE_PX) as i32 - 12).clamp(2, app.world.height - 3))
        .unwrap_or(60);
    let x_px = x as f32 * TILE_PX;
    let y_px = y as f32 * TILE_PX;
    // `NPC.SpawnOnPlayer`'s uniqueness gates (`NPC.cs:81453-81463`,
    // `:81534`): 245 refuses while a Golem lives, 262 while a Plantera
    // lives, and 398 spawns only when no Moon Lord core exists.
    let npc_type = kind.cs_id() as i32;
    if matches!(npc_type, 245 | 262 | 398) && app.npcs.iter().any(|n| n.kind == kind && n.hp > 0) {
        return;
    }
    let mut spawned: Vec<Npc> = Vec::new();
    match kind {
        NpcKind::KingSlime => {
            // `NPC.SpawnOnPlayer(plr, NPCID.KingSlime)` (`NPC.cs:81451-81612`)
            // — the faithful 500x50 player-area scan. That scan (rightly)
            // refuses an all-air/indoor spot, so the debug row falls back to
            // the same bottom-centre placement the generic arm uses; the row
            // must always produce the boss it names.
            let placed = match app.player.as_ref() {
                Some(p) => {
                    let pos = (p.x, p.y);
                    let center = p.center();
                    crate::spawner::spawn_king_slime_on_player(
                        &app.world,
                        pos,
                        center,
                        p.held_item_kind as i32,
                        p.scope,
                        &[],
                        0,
                        app.rngs.global(),
                    )
                }
                None => None,
            };
            let mut king = placed.unwrap_or_else(|| {
                // `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`): the tile
                // anchor `(x*16+8, y*16)` is the bottom-centre. A03-0002 —
                // `SetDefaults`' seed tail over the adjusted box.
                Npc::spawn_seed_adjusted(
                    kind,
                    x_px + 8.0,
                    y_px,
                    1,
                    0.0,
                    crate::npc::SeedAdjust::from_world(&app.world),
                )
            });
            king.hp = king.max_hp;
            spawned.push(king);
        }
        NpcKind::EaterOfWorldsHead => {
            let mut h = Npc::spawn_worm_head(&app.world, x, y, kind);
            h.hp = h.max_hp;
            h.worm_left = 65;
            spawned.push(h);
        }
        NpcKind::TheDestroyer => {
            // S1-D-3-wire-destroyer: the head alone — the sim's
            // `update_destroyers` pass spawns the 81-link chain on its first
            // tick (`AI_037_Destroyer`, `NPC.cs:50430-50435`).
            let mut h = Npc::spawn_worm_head(&app.world, x, y, kind);
            h.hp = h.max_hp;
            spawned.push(h);
        }
        NpcKind::Golem => {
            // `SpawnOnPlayer(plr, 245)` creates only the BODY; `AI_045_Golem`
            // spawns the head and both fists itself on its first tick
            // (`NPC.cs:19573-19575`; the port's `wants_sphere` pushes in
            // `npc.rs`). Hand-building the parts here duplicated every one of
            // them — two heads and four fists after one tick.
            //
            // `NPC.SpawnOnPlayer` case 245 (`NPC.cs:81459-81513`): the altar
            // scan — an active tile 237 with frameX 18 / frameY 0 within ±20
            // tiles of the player's centre — then the ±50-tile solid-row scan
            // averages into the bottom-centre spawn `(altar*16+8,
            // spawn_y*16)` (`NewNPC`'s `Bottom = (X, Y)`, `:81749`).
            //
            // Documented port-only deviation: the F3 workbench has no C#
            // counterpart and must always produce the boss its row names (the
            // King Slime fallback above), so with no altar in range the row
            // falls back to the debug bottom-centre anchor instead of the C#
            // `return` (`:81483`).
            let mut anchor = (x_px + 8.0, y_px);
            if let Some(p) = app.player.as_ref() {
                let (cx, cy) = p.center();
                let tx = (cx / TILE_PX) as i32;
                let ty = (cy / TILE_PX) as i32;
                let mut altar: Option<(i32, i32)> = None;
                for j in (tx - 20)..(tx + 20) {
                    for k in (ty - 20)..(ty + 20) {
                        if let Some(t) = app.world.tile(j, k) {
                            if t.active() && t.kind == 237 && t.frame_x == 18 && t.frame_y == 0 {
                                altar = Some((j, k));
                            }
                        }
                    }
                }
                if let Some((ax, ay)) = altar {
                    if ax > 0 && ay > 0 {
                        // `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`), the
                        // full predicate (`:70880`): active, solid, not
                        // solid-top, not half-brick, slopeless, not actuated.
                        let solid = |x: i32, y: i32| {
                            tr_core::edit::solid_tile(&app.world, x, y)
                        };
                        let mut above = ay - 15;
                        let mut below = ay - 15;
                        let mut yy = ay;
                        while yy > ay - 50 {
                            if solid(ax, yy) {
                                above = yy;
                                break;
                            }
                            yy -= 1;
                        }
                        let mut yy = ay;
                        while yy < ay + 50 {
                            if solid(ax, yy) {
                                below = yy;
                                break;
                            }
                            yy += 1;
                        }
                        let spawn_y = (above + above + below) / 3;
                        anchor = ((ax * 16 + 8) as f32, (spawn_y * 16) as f32);
                    }
                }
            }
            // A03-0002 — `SetDefaults`' seed tail (245 Golem: FTW 0.5x / 70
            // box, tenth 0.5x) over the `NewNPC` bottom anchor.
            let mut body = Npc::spawn_seed_adjusted(
                NpcKind::Golem,
                anchor.0,
                anchor.1,
                1,
                0.0,
                crate::npc::SeedAdjust::from_world(&app.world),
            );
            body.hp = body.max_hp;
            spawned.push(body);
        }
        NpcKind::DukeFishron => {
            // `NPC.SpawnOnPlayer` case 370 (`NPC.cs:81514-81532`): a live
            // bobber owned by the local player anchors the spawn at
            // `((int)projectile.Center.X, (int)projectile.Center.Y + 100)`
            // (`NewNPC`'s `Bottom = (X, Y)`, `:81749`). With no bobber the C#
            // arm returns without spawning (`:81531`).
            //
            // Documented port-only deviation: the F3 workbench has no C#
            // counterpart and must always produce the boss its row names (the
            // King Slime fallback above), so with no bobber the row falls back
            // to the debug bottom-centre anchor instead of the C# `return`.
            //
            // `NPC.cs:81516-81520`: `if (!player.active || player.dead)
            // return;` — the arm refuses a dead/absent local player before
            // the bobber scan.
            if !app.player.as_ref().is_some_and(|p| !p.dead) {
                return;
            }
            let mut anchor = (x_px + 8.0, y_px);
            let owner = app.local_id as u8;
            let bobber = app.projectiles.slots().iter().find(|p| {
                p.active && p.owner == owner && crate::projectile_bobber::handles(p.kind)
            });
            if let Some(p) = bobber {
                let (bcx, bcy) = p.center();
                anchor = ((bcx as i32) as f32, (bcy as i32) as f32 + 100.0);
            }
            // A03-0002 — `SetDefaults`' seed tail over the `NewNPC` bottom
            // anchor (370 Duke: tenth-anniversary 0.5x).
            let mut b = Npc::spawn_seed_adjusted(
                kind,
                anchor.0,
                anchor.1,
                1,
                0.0,
                crate::npc::SeedAdjust::from_world(&app.world),
            );
            b.hp = b.max_hp;
            spawned.push(b);
        }
        NpcKind::MoonLordCore => {
            // `NPC.SpawnOnPlayer`'s case 398 (`NPC.cs:81533-81541`):
            // `NewNPC(GetBossSpawnSource(plr), (int)Center.X,
            // (int)Center.Y - 150, 398)` lays the core's bottom-centre at the
            // player's centre minus 150 px (`:81749`), then broadcasts
            // `Announcement.HasAwoken` over `Enemies.MoonLord` (`:81538`)
            // — the `SpawnBoss` switch keeps 398 silent (`:81688`), so the
            // announcement rides the stamp tail below.
            let (cx, cy) = app
                .player
                .as_ref()
                .map(|p| p.center())
                .unwrap_or((x_px, y_px));
            let (w, h) = kind.size();
            let mut core = Npc::new(
                kind,
                (cx as i32) as f32 - w * 0.5,
                (cy as i32) as f32 - 150.0 - h,
                1,
                0.0,
            );
            core.hp = core.max_hp;
            spawned.push(core);
        }
        _ => {
            // Every other row (the progression bosses, the event and invasion
            // bosses, the Blood Moon boss) is a single NPC of its own kind;
            // `Npc::new` carries the `SetDefaults` row (`boss` flag, HP,
            // box) and the AI spawns any parts itself (Moon Lord core →
            // head/hands, Moon Lord = `Main.cs:66830`'s type-398 spawn).
            // `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`): the tile anchor
            // `(x*16+8, y*16)` is the bottom-centre, so the top-left is
            // `(x*16+8 - w/2, y*16 - h)` (the `spawn_on_player` convention).
            //
            // Documented port-only deviation: the F3 workbench has no C#
            // counterpart and must always produce the boss its row names, so
            // the generic row deliberately skips `NPC.SpawnOnPlayer`'s
            // spawn-area scan (`NPC.cs:81542-81611`: 500x50 attempts, 200x30
            // for 82/316, `Main.rand` draws, spawning nothing when no spot is
            // found) and places the boss at the fixed debug anchor instead.
            // A03-0002 — `SetDefaults`' seed tail over the `NewNPC` bottom
            // anchor (EoC 4 tenth 0.5x, 266 Brain / 125-131 mechs / 222 etc.
            // FTW rows, 636 tenth 0.5x).
            let mut b = Npc::spawn_seed_adjusted(
                kind,
                x_px + 8.0,
                y_px,
                1,
                0.0,
                crate::npc::SeedAdjust::from_world(&app.world),
            );
            b.hp = b.max_hp;
            spawned.push(b);
        }
    }
    // `NPC.SpawnBoss`'s stamp (`NPC.cs:81640-81693`): `timeLeft *= 20` plus
    // the `Announcement.HasAwoken` broadcast (the type-50 King Slime arm
    // included). The root is `spawned[0]`; AI-spawned parts inherit nothing.
    if let Some(root) = spawned.first_mut() {
        crate::spawner::stamp_boss_spawn(root, &mut app.chat, npc_type);
        // `NPC.SpawnOnPlayer`'s direct-`NewNPC` arms 245/370/398 (`NPC.cs:81504`,
        // `:81526`, `:81537`) never reach `SpawnBoss`'s `timeLeft *= 20`
        // (`:81665`): the `NewNPC` stock `(int)(activeTime * 1.25)` = 937
        // (`:81751`) stands (the `spawn_on_player` tail does the same).
        if matches!(npc_type, 245 | 370 | 398) {
            root.despawn_timer = Npc::NEW_NPC_TIME_LEFT;
        }
        // `NPC.NewNPC` stamps `targetSetFrame = Main.EverLastingTicker`
        // (`NPC.cs:81761`) and `target = Target` (`:81760`, default 255).
        // `SpawnBoss` passes `targetPlayerIndex` (`:81655`) and the 245 arm
        // sets the summoner itself (`:81505`); the 370/398 direct arms pass
        // no Target and keep the 255 sentinel.
        root.target_set_frame = app.frame_count;
        if !matches!(npc_type, 370 | 398) {
            root.target = app.local_id as i32;
        }
        if npc_type == 398 {
            // `NPC.cs:81538` — the case-398 arm's own announcement
            // (`Announcement.HasAwoken` over `Enemies.MoonLord`, BossOrEvent);
            // the shared switch lists 398 as silent (`:81688`).
            let text = crate::lang::text_args(
                "Announcement.HasAwoken",
                &[crate::lang::text("Enemies.MoonLord")],
            );
            crate::chat::broadcast_death_text(
                &mut app.chat,
                &text,
                crate::chat::COLOR_BOSS_OR_EVENT,
            );
        }
    }
    // `NPC.SpawnBoss`'s MechaMayhem bookends (`NPC.cs:81643-81647`,
    // `:81661-81664`): the four mech types clear the run BEFORE the spawn and
    // re-arm it after (the new boss joins the scan). Mirror
    // `world_sim/npcs.rs`'s SpawnBoss path: `_Clear` reads the live roster
    // before the push, `_Start` reads it after.
    let is_mech = matches!(npc_type, 125 | 126 | 127 | 134);
    if is_mech {
        let ids: Vec<i32> = app
            .npcs
            .iter()
            .filter(|n| n.hp > 0)
            .map(|n| crate::world_sim::npcs::npc_own_net_id(n))
            .collect();
        app.achievements.mecha_mayhem_clear(ids.into_iter());
    }
    app.npcs.extend(spawned);
    if is_mech {
        let ids: Vec<i32> = app
            .npcs
            .iter()
            .filter(|n| n.hp > 0)
            .map(|n| crate::world_sim::npcs::npc_own_net_id(n))
            .collect();
        app.achievements.mecha_mayhem_start(ids.into_iter());
    }
}

fn world_click(app: &mut App, row: usize) {
    match row {
        0 => {
            // `WorldGen.StartHardmode` (`WorldGen.cs:32011-32029`): the real
            // entry — the strip walk plus the broadcast and ITS_HARD. The
            // panel cannot switch hardmode back off (vanilla can't either).
            crate::world_sim::growth::start_hardmode(app);
        }
        1 => {
            // `Main.SkipToTime` (`Main.cs:67019-67040`): flipping the day flag
            // must run the boundary half (`UpdateTime_StartDay`/
            // `UpdateTime_StartNight`) — the event rolls, dawn clears and
            // broadcasts — so the toggle rides the same entry point the
            // Journey time powers use (`CreativePowers.cs:775/798/821/844`).
            let day = !app.world.day_time;
            crate::world_sim::clock::skip_to_time(app, day, 0.0);
        }
        2 => {
            // The blood-moon hit body (`Main.cs:67191-67195`) — the same
            // helper the dusk roll uses, so the dial cooldowns force-reset
            // exactly like a natural start. Off is the dawn clear
            // (`:67228`, the only place vanilla lowers the flag).
            if app.world.blood_moon {
                // `Main.cs:67224-67233`: the dawn clear credits BLOODBATH
                // (`AchievementsHelper.NotifyProgressionEvent(5)`, host/SP
                // only: `netMode != 1`) before lowering the flag, then
                // `Main.stopMoonEvent()` ends the moon event (flag clears
                // unconditional, point/wave resets host/SP only — the same
                // tail `world_sim/clock.rs`'s `apply_start_day` runs).
                let is_client = app.is_client();
                if !is_client {
                    let _ = app.notify_progression_net(5);
                }
                app.world.blood_moon = false;
                if is_client {
                    app.world.pumpkin_moon = false;
                    app.world.snow_moon = false;
                } else {
                    app.world.stop_moon_event();
                }
            } else {
                app.world.start_blood_moon();
                // `Main.cs:67193`: the hit body credits progression 4
                // (`AchievementsHelper.NotifyProgressionEvent(4)`) before the
                // `Lang.misc[8]` broadcast (`:67194`); the natural dusk roll
                // notifies the same id in `clock::apply_start_night`.
                let _ = app.notify_progression_net(4);
                crate::chat::broadcast_death_text(
                    &mut app.chat,
                    &crate::lang::text("LegacyMisc.8"),
                    crate::chat::COLOR_WORLD,
                );
            }
        }
        3 => {
            // `CreativePowers.SetDawn` — `Main.SkipToTime(0, true)`.
            crate::world_sim::clock::skip_to_time(app, true, 0.0);
        }
        4 => {
            // `CreativePowers.SetDusk` — `Main.SkipToTime(0, false)`.
            crate::world_sim::clock::skip_to_time(app, false, 0.0);
        }
        5 => {
            // `CreativePowers.SetNoon` — `Main.SkipToTime(27000, true)`.
            crate::world_sim::clock::skip_to_time(app, true, 27000.0);
        }
        6 => {
            // `CreativePowers.SetMidnight` — `Main.SkipToTime(16200, false)`.
            crate::world_sim::clock::skip_to_time(app, false, 16200.0);
        }
        7 => {
            // `Main.StartInvasion(1)` (`Main.cs:66254-66305`) through the
            // item path's gates (`Player.cs:43923-43932`): `CanStartInvasion`
            // then the delay clear + the start. No hand-written size — the
            // C# derives `80 + 40 x players` from the live roster.
            // A03-0054: the full 200-life census (`Main.cs:66244-66251`) over
            // the local slot and the connected peers, not the local one alone.
            let qualifying = crate::world_sim::npcs::invasion_qualifying_players(app);
            if app.world.invasion_type == 0 && qualifying > 0 {
                app.world.invasion_delay = 0;
                // The debug console is the chat command dispatcher's stand-in
                // (S1-E-29's recorded deviation): `Main.rand` at that point is
                // the bare stream, not a `SwapRandom` stage.
                crate::world_sim::npcs::start_invasion_in(app, qualifying, 1, None);
            } else {
                // Clicking an active invasion calls it off — the port's
                // `invasionSize = 0`, which the next `UpdateInvasion`
                // (`Main.cs:64332-64361`) resolves into the defeat flag, the
                // warning and the type clear.
                app.world.invasion_size = 0;
            }
        }
        8 => {
            // `Main.StartSlimeRain` / `Main.StopSlimeRain`
            // (`Main.cs:66578-66656`) with their own gates — the duration is
            // the C# `Next(32400, 54000)` draw, never a hardcoded midpoint.
            if app.world.slime_rain {
                if app.is_client() {
                    // `Main.cs:66629-66635`: the client branch clears the
                    // clock to 0 with no RNG draw and no warning arm.
                    app.world.slime_rain_time = 0.0;
                    app.world.slime_rain = false;
                } else {
                    crate::world_sim::weather::stop_slime_rain(&mut app.world, app.rngs.global());
                }
            } else {
                let raining = app.rain.is_raining();
                crate::world_sim::weather::start_slime_rain(
                    &mut app.world,
                    raining,
                    app.rngs.global(),
                );
            }
        }
        9 => {
            // "Kill All NPCs" kills every live body, worm heads included: the
            // old `!is_worm_head()` skip left Eater of Worlds / Devourer /
            // Giant Worm heads (and their segments) alive while the label
            // promised a wipe.
            for n in app.npcs.iter_mut() {
                if n.hp > 0 {
                    n.hp = 0;
                }
            }
        }
        10 => {
            // The `pauseworld` toggle (`ToolkitDebugCommands.cs:742-749`):
            // `WorldUpdateStepper.TogglePaused` (`WorldUpdateStepper.cs:45-49`)
            // flips `Paused` and re-pins `StartUpdateCount` to the current
            // `GameUpdateCount` — the port's F3-panel surface (the recorded
            // deviation for the absent chat DebugCommand dispatcher).
            app.stepper.toggle_paused(app.game_update_count);
        }
        11 => {
            // S1-E-34 — god mode: flip the port-only debug flag. It stays
            // separate from the Journey power's `creative_god_mode`; the
            // god-mode gates OR the two flags directly.
            if let Some(p) = app.player.as_mut() {
                p.debug_god_mode = !p.debug_god_mode;
            }
        }
        12 => {
            // The `/map pretty` chat command (`ToolkitDebugCommands.cs:480-494`):
            // `Main.clearMap = true` (`:483`) then `DebugOptions.unlockMap = 2`
            // + `Main.refreshMap = true` (`:486-487`), or `unlockMap = 0` on
            // the toggle-off arm (`:491`). W4-f46 salvage (research/84 §4):
            // the row routes through the verbatim flag-path `unlock_map`
            // (the option is `App.debug_unlock_map`, the C# static's home).
            // The reveal itself rides the section sweep
            // (`Main.cs:63575-63583`): the `refreshMap` consume resets the
            // sweep (`:63592-63595`), and the 5 ms-budget walk unlocks
            // every loaded section over the following frames
            // (`:63575-63583`), zeroing the option once exhausted
            // (`:63584-63587`). The old direct bulk walk skipped the queue
            // entirely.
            if let Some(m) = app.map.as_mut() {
                m.unlock_map(&mut app.debug_unlock_map, true);
            }
        }
        13 => {
            // The `/clearmap` chat command (`ToolkitDebugCommands.cs:497-503`):
            // `Main.clearMap = true; Main.Map.Clear(); Main.refreshMap = true`.
            // The tile wipe is immediate; the texture wipe rides `clear_map`
            // (`MapRenderer.cs:161-173`, the port's full re-upload in
            // `prepare`), and the refresh resets the section sweep.
            if let Some(m) = app.map.as_mut() {
                m.clear_map = true; // `:499`
                m.clear(); // `:500` — WorldMap.Clear, WorldMap.cs:249-258
                m.refresh_map = true; // `:501`
            }
        }
        14 => {
            // S1-E-35 — `Main.StartRain` (`Main.cs:66478-66546`) /
            // `Main.StopRain` (`:66463-66477`): the vanilla entry points, so
            // the duration/strength ladders and their Rain-stream rolls run
            // exactly like a natural start, and the stop clears
            // `rainTime`/`maxRaining` for the visual ramp to decay.
            // `remixWorld` and `GetPlayerWithHighestLuck().luck` are the same
            // inputs `update_world_tick` passes (`weather.rs:178-187`).
            if app.rain.is_raining() {
                app.rain.stop_rain(&mut app.world);
            } else {
                let coin_before = app.world.coin_rain;
                let remix_world = app.wind.remix_world;
                let player_luck = app.player.as_ref().map(|p| p.luck()).unwrap_or(0.0);
                // The live `Main.cloudBGActive`/`numClouds` the `ChangeRain`
                // band ladder reads (`Main.cs:66548-66577`) — the same values
                // the weather tick passes, not the stale `cloudBGAlpha`
                // stand-in (F10/B7).
                let cloud_bg_active = app.cloud_field.cloud_bg_active;
                let num_clouds = app.cloud_field.num_clouds;
                // `Main.StartRain` draws its rolls from `Main.rand` — the
                // named `UpdateTime` stream the weather tick uses
                // (`weather.rs:622-627`), not Rain's private splitmix.
                let mut ev = Some(app.rngs.stream(crate::app::RngKey::UpdateTime));
                app.rain.start_rain_live_named(
                    &mut ev,
                    &mut app.world,
                    remix_world,
                    player_luck,
                    cloud_bg_active,
                    num_clouds,
                );
                // The `StartRain` coin-rain chat line (`Main.cs:66491`,
                // `Lang.gen[93]`, `[255, 200, 150]`) rides the `0 -> >0`
                // transition of `world.coin_rain`, as in `weather.rs:654-657`.
                if coin_before == 0 && app.world.coin_rain > 0 {
                    app.chat
                        .new_text(crate::lang::world_gen(93), [255, 200, 150]);
                }
            }
        }
        15 => {
            // S1-E-35 — `Sandstorm.StartSandstorm` (`Sandstorm.cs:117-122`) /
            // `StopSandstorm` (`:124-129`): the duration/intention rolls are
            // the shared `Main.rand` (`UpdateTime` stream, `Sandstorm.cs:64,71,
            // 83,91,120`), never a storm-private stream; the duration is the
            // C# `Next(28800, 86401)` draw, never a hardcoded midpoint; the
            // stop re-rolls the severity intention, which `UpdateSeverity`
            // then ramps the visible severity toward.
            if app.sandstorm.happening {
                app.sandstorm.stop_sandstorm(app.rngs.stream(crate::app::RngKey::UpdateTime));
            } else {
                app.sandstorm.start_sandstorm(app.rngs.stream(crate::app::RngKey::UpdateTime));
            }
        }
        16 => {
            // The `/quit` chat command (`ToolkitDebugCommands.cs:232-237`):
            // `WorldGen.JustQuit()` (`WorldGen.cs:6573-6608`), the no-save
            // exit. The panel is the chat dispatcher's stand-in (the
            // `pauseworld` row's precedent).
            // W4-g24 doc-sweep — the `/quit` chat command
            // (`ToolkitDebugCommands.cs:232-237`): `WorldGen.JustQuit()`
            // (`WorldGen.cs:6573-6608`), the no-save exit. The panel is the
            // chat dispatcher's stand-in (the `pauseworld` row's precedent).
            app.just_quit();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow_app() -> App {
        crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![])
    }

    /// The World tab's `row` click, through the real dispatch.
    fn click_world(app: &mut App, row: usize) {
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::World;
        apply(
            app,
            Event::RowClicked {
                tab: Tab::World,
                row,
            },
        );
    }

    /// The pause row is `EXACT_EQUIVALENT` to the C# (`WorldUpdateStepper.cs:45-49`)
    /// — the refactor must not move its semantics.
    #[test]
    fn s1_b_3_debug_panel_pauseworld_row_toggles() {
        let mut app = flow_app();
        app.game_update_count = 70000;
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::World;
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 10,
            },
        );
        assert!(app.stepper.paused, "the row toggled pauseworld on");
        assert_eq!(
            app.stepper.start_update_count, 70000,
            "the toggle pinned StartUpdateCount to GameUpdateCount"
        );
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 10,
            },
        );
        assert!(!app.stepper.paused, "the second click resumed the world");
    }

    /// W4-g24 doc-sweep — the quit row is the `/quit` chat command
    /// (`ToolkitDebugCommands.cs:232-237`): `WorldGen.JustQuit` runs its
    /// sentinel-stop pair + the tracked drain, then the single-player
    /// `GoToWorldSelect` hop (`WorldGen.cs:6601`). The row count includes
    /// the new row (17).
    #[test]
    fn w4_g24_the_quit_row_runs_just_quit() {
        let mut app = flow_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        assert_eq!(row_count(&app.debug_panel, Tab::World), 17);
        click_world(&mut app, 16);
        assert_eq!(app.audio.liquid_ambience_stop_count(), 1, "the :6592 pair");
        assert!(
            matches!(app.front, Some(crate::app::flow::FrontScreen::WorldSelect)),
            "the world-select hop"
        );
        assert!(matches!(app.net, crate::app::NetRole::Off));
    }

    #[test]
    fn s1_e_29_recipes_tab_gives_the_result() {
        let mut app = flow_app();
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::Recipes;
        let (id, count) = crate::craft::RECIPES[0].create;
        assert!(row_count(&app.debug_panel, Tab::Recipes) > 0);
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::Recipes,
                row: 0,
            },
        );
        assert!(
            app.inventory
                .iter()
                .any(|s| s.kind == id && s.count >= count),
            "the recipe result landed in the inventory"
        );
    }

    #[test]
    fn s1_e_29_the_filter_narrows_the_npc_and_boss_tabs() {
        let mut app = flow_app();
        app.debug_panel.filter = "slime".to_string();
        assert_eq!(
            row_count(&app.debug_panel, Tab::Npcs),
            1,
            "only Blue Slime matches"
        );
        assert_eq!(
            row_count(&app.debug_panel, Tab::Bosses),
            2,
            "King Slime + Queen Slime match"
        );
        app.debug_panel.filter = "zzz".to_string();
        assert_eq!(row_count(&app.debug_panel, Tab::Npcs), 0);
        assert_eq!(row_count(&app.debug_panel, Tab::Bosses), 0);
    }

    #[test]
    fn s1_e_29_the_filter_narrows_the_recipes_tab() {
        let mut app = flow_app();
        app.debug_panel.tab = Tab::Recipes;
        let all = row_count(&app.debug_panel, Tab::Recipes);
        app.debug_panel.filter = "torch".to_string();
        let narrowed = row_count(&app.debug_panel, Tab::Recipes);
        assert!(
            narrowed > 0 && narrowed < all,
            "the recipe filter narrows the list ({narrowed} of {all})"
        );
        app.debug_panel.filter = "zzz".to_string();
        assert_eq!(row_count(&app.debug_panel, Tab::Recipes), 0);
    }

    /// A05 c0747 — draw() builds the filtered item/recipe list once per frame
    /// (the status count reuses it instead of calling row_count → filtered_*
    /// a second time), and the recipe filter lower-cases the needle once.
    #[test]
    fn a5_c0747_draw_builds_filtered_lists_once() {
        let src = include_str!("debug_panel.rs");
        let start = src.find("pub fn draw(").expect("draw present");
        let rest = &src[start + 1..];
        let end = rest.find("\n}\n").map(|i| start + 1 + i).expect("draw end");
        let draw_src = &src[start..end];
        assert_eq!(draw_src.matches("filtered_items(").count(), 1);
        assert_eq!(draw_src.matches("filtered_recipes(").count(), 1);
        let mut app = flow_app();
        app.debug_panel.tab = Tab::Recipes;
        app.debug_panel.filter = "torch".to_string();
        assert_eq!(
            filtered_recipes(&app.debug_panel.filter).len(),
            row_count(&app.debug_panel, Tab::Recipes)
        );
        app.debug_panel.tab = Tab::Items;
        app.debug_panel.filter = "TORCH".to_string();
        let items = filtered_items(&app.debug_panel.filter);
        assert!(!items.is_empty());
        assert_eq!(items.len(), row_count(&app.debug_panel, Tab::Items));
    }

    #[test]
    fn s1_e_29_the_wheel_scrolls_the_open_panel() {
        let mut app = flow_app();
        assert!(
            !handle_scroll(&mut app, -1.0),
            "a closed panel ignores the wheel"
        );
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::Items;
        assert!(handle_scroll(&mut app, -1.0), "the open panel consumes it");
        assert_eq!(app.debug_panel.scroll, 3.0);
    }

    /// Bug 43 — the list rows are plain: only the focused row gets the `SEL`
    /// background, no zebra stripe. The removed `[1,1,1,0.035]` fill was a
    /// near-white row under the premultiplied UI blend (src factor `One`),
    /// so the white `W` row text was unreadable on every second row.
    #[test]
    fn bug43_the_list_rows_are_plain_with_only_the_focus_accent() {
        assert_eq!(row_bg(true), Some(SEL), "the focused row keeps the accent");
        assert_eq!(
            row_bg(false),
            None,
            "unfocused rows keep the panel BG (no alternating white stripe)"
        );
    }

    #[test]
    fn s1_e_29_the_click_outside_the_panel_falls_through() {
        let mut app = flow_app();
        app.debug_panel.open = true;
        assert!(!handle_click(&mut app, Vec2::new(5.0, 5.0)));
        // The hit test clamps the panel to the HUD screen, so the probe must
        // use the same clamped layout (the origin is off-screen by default).
        let (sw, sh) = app.hud_screen_size();
        let l = app.debug_panel.layout(Vec2::new(sw, sh));
        assert!(
            handle_click(&mut app, Vec2::new(l.panel[0] + 4.0, l.panel[1] + 4.0)),
            "a title-bar click is consumed by the panel"
        );
    }

    /// `S1-E-37`: the World tab's event rows ride the C# entry points —
    /// `StartInvasion` sizes the army `80 + 40 x the qualifying players`
    /// (`Main.cs:66254-66305`) behind the 200-life gate (`:66265-66271`), and
    /// `StartSlimeRain`/`StopSlimeRain` own the duration/cooldown draws
    /// (`:66603`, `:66641`) instead of the old hard-coded 43200 midpoint.
    #[test]
    fn s1_e_37_world_rows_ride_the_csharp_event_entry_points() {
        let mut app = flow_app();
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::World;
        app.player = Some(crate::player::Player::spawn(&app.world));
        // `Main.StartSlimeRain`'s `isThereAWorldSurface` gate
        // (`Main.cs:66580`, `worldSurface > 50.0`) rejects the 8x8 fixture
        // (whose `World::new` surface is `height * 0.25 = 2`); publish a real
        // surface so the event rows are reachable.
        app.world.world_surface = 100.0;

        // The 200-life gate: a 100-life character cannot call the army.
        app.player.as_mut().unwrap().max_hp = 100;
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 7,
            },
        );
        assert!(!app.world.invasion_goblins, "under 200 life refuses");

        app.player.as_mut().unwrap().max_hp = 200;
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 7,
            },
        );
        assert!(app.world.invasion_goblins);
        assert_eq!(
            app.world.invasion_size, 120,
            "80 + 40 x 1 qualifying player"
        );
        assert_eq!(app.world.invasion_size_start, 120);
        assert_eq!(app.world.invasion_type, 1, "the goblin type");
        // The march origin is `StartInvasion`'s `Next(2)` pick (`:66295-66302`).
        assert!(
            app.world.invasion_x == 0.0 || app.world.invasion_x == app.world.width as f64,
            "the side pick lands on one pole"
        );

        // The slime rain: the C# duration band, not the old 43200 midpoint.
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 8,
            },
        );
        assert!(app.world.slime_rain);
        assert!(
            (32400.0..54000.0).contains(&app.world.slime_rain_time),
            "Next(32400, 54000), got {}",
            app.world.slime_rain_time
        );
        assert_eq!(app.world.slime_rain_kills, 0);
        // The stop arms the negative `-Next(3024, 6048) * 100` cooldown.
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 8,
            },
        );
        assert!(!app.world.slime_rain);
        assert!(
            (-604_800.0..=-302_400.0).contains(&app.world.slime_rain_time),
            "the cooldown band, got {}",
            app.world.slime_rain_time
        );

        // The hardmode row runs `WorldGen.StartHardmode` (`WorldGen.cs:32011-32029`).
        // A second click is a no-op: the C# early-returns when `hardMode` is
        // already set (`:32013`) and there is no un-hardmode in vanilla.
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 0,
            },
        );
        assert!(app.world.hard_mode);
        apply(
            &mut app,
            Event::RowClicked {
                tab: Tab::World,
                row: 0,
            },
        );
        assert!(app.world.hard_mode, "no un-hardmode exists (:32013)");
    }

    #[test]
    fn s1_e_35_weather_rows_use_the_vanilla_start_and_stop_paths() {
        let mut app = flow_app();
        // `Main.StartRain` consumes the Rain stream's duration/strength rolls;
        // the natural scheduler pin is off so the row uses those same entry
        // points. `Main.cs:66480` gates the coin-rain roll on
        // `Main.worldSurface > 50`.
        app.rain = crate::rain::Rain::with_forced(1, None, false);
        app.world.world_surface = 51.0;

        click_world(&mut app, 14);
        assert!(app.rain.is_raining());
        // `Main.cs:66496-66545`: the `rainTime` ladder — `Next(28800, 86400)`
        // plus the six bonuses, times the strength factor (<= 1.5).
        assert!(
            (28_800..=230_000).contains(&app.rain.rain_time()),
            "the rain duration band, got {}",
            app.rain.rain_time()
        );
        assert!(app.rain.max_raining() > 0.0);
        click_world(&mut app, 14);
        assert!(!app.rain.is_raining());
        assert_eq!(app.rain.rain_time(), 0);
        assert_eq!(app.rain.max_raining(), 0.0);

        // The storm uses `Next(28800, 86401)` and the C# intention ladder.
        click_world(&mut app, 15);
        assert!(app.sandstorm.happening);
        assert!((28800..=86400).contains(&app.sandstorm.time_left));
        // `Sandstorm.cs:83`: `0.4f + NextFloat()`.
        assert!((0.4..=1.4).contains(&app.sandstorm.intended_severity));
        click_world(&mut app, 15);
        assert!(!app.sandstorm.happening);
        assert_eq!(app.sandstorm.time_left, 0);
    }

    #[test]
    fn s1_e_29_the_world_tab_keeps_its_seventeen_rows() {
        let app = flow_app();
        assert_eq!(row_count(&app.debug_panel, Tab::World), 17);
        let rows = world_rows(&app.world, false, false, false, false);
        assert_eq!(rows.len(), 17, "the draw and the dispatch agree");
        assert_eq!(rows[10].0, "Pause World: OFF");
        // S1-E-34 — the god-mode toggle rides row 11.
        assert_eq!(rows[11].0, "God Mode: OFF");
        // S1-L-3 — the `/map pretty` reveal rides row 12.
        assert_eq!(rows[12].0, "Reveal Map (pretty)");
        // W4-e18 — the `/clearmap` command rides row 13.
        assert_eq!(rows[13].0, "Clear Map");
        // S1-E-35 — the weather toggles ride rows 14/15.
        assert_eq!(rows[14].0, "Rain: OFF");
        assert_eq!(rows[15].0, "Sandstorm: OFF");
        // The quit-stop keep-one (g73 retire bce01ece8's C#-verified fix,
        // adopted on g24) — the `/quit` row is the new tail row 16.
        assert_eq!(rows[16].0, "Quit (no save)");
    }

    /// S1-E-34 — the F3 god-mode row flips the debug flag.
    #[test]
    fn s1_e_34_the_god_mode_row_flips_the_debug_flag() {
        let mut app = flow_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::World;
        super::world_click(&mut app, 11);
        assert!(
            app.player.as_ref().unwrap().debug_god_mode,
            "the row toggled the debug flag on"
        );
        assert_eq!(
            world_rows(&app.world, false, true, false, false)[11].0,
            "God Mode: ON"
        );
        super::world_click(&mut app, 11);
        assert!(
            !app.player.as_ref().unwrap().debug_god_mode,
            "the row toggles back off"
        );
    }

    /// S1-L-3 — the tail row runs the `/map pretty` reveal
    /// (`ToolkitDebugCommands.cs:480-494`): it arms `DebugOptions.unlockMap
    /// = 2` + `Main.refreshMap`, and the section sweep (`Main.cs:63575-63587`)
    /// does the revealing over the following frames. W4-e18: the row no
    /// longer walks every section directly — the queue drives it.
    #[test]
    fn s1_l_3_the_reveal_row_unlocks_the_map() {
        let mut app = flow_app();
        // The reveal clamps into a 40-tile inset, so the fixture's 8x8 world is
        // too small to have an interior at all.
        app.world = tr_core::World::new("reveal".into(), 260, 200);
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.section_manager = crate::map_sections::MapSections::new(260, 200);
        click_world(&mut app, 12);
        // The command arms the option + the refresh, not the pixels.
        assert_eq!(app.debug_unlock_map, 2, "`:486`, the pretty mode");
        assert!(app.map.as_ref().unwrap().refresh_map, "`:487`");
        // The sweep's consume resets the walk, then the budget walk unlocks
        // the loaded sections (`:63577-63580`). One section fits the 260x200
        // grid (1x1), so a single sweep pass reveals it all.
        app.map_reveal_sweep_core(10_000.0);
        let m = app.map.as_ref().unwrap();
        assert!(
            m.tiles.iter().any(|t| t.light > 0),
            "the reveal walked every section"
        );
        // The second click is the toggle-off arm (`:491`).
        click_world(&mut app, 12);
        assert_eq!(app.debug_unlock_map, 0);
        // W4-e18: both arms also arm `Main.clearMap` (`:483`).
        assert!(app.map.as_ref().unwrap().clear_map);
    }

    /// W4-e18 residual census (written, not run — code-only): the
    /// `/clearmap` row (`ToolkitDebugCommands.cs:497-503`) — `clearMap =
    /// true`, `Main.Map.Clear()` (every tile zeroed), `refreshMap = true`.
    #[test]
    fn w4_e18_the_clearmap_row_wipes_the_tiles_and_arms_the_refresh() {
        let mut app = flow_app();
        app.world = tr_core::World::new("wipe".into(), 260, 200);
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.section_manager = crate::map_sections::MapSections::new(260, 200);
        // Reveal something first so the wipe is observable.
        click_world(&mut app, 12);
        app.map_reveal_sweep_core(10_000.0);
        assert!(app.map.as_ref().unwrap().tiles.iter().any(|t| t.light > 0));
        click_world(&mut app, 13);
        let m = app.map.as_ref().unwrap();
        assert!(m.clear_map, "`:499`");
        assert!(m.tiles.iter().all(|t| t.light == 0 && t.ty == 0), "`:500`");
        assert!(m.refresh_map, "`:501`");
    }

    /// S1-E-37: the goblin row is `Main.StartInvasion(1)`
    /// (`Main.cs:66254-66305`), not a hardcoded 80 — the size is
    /// `80 + 40 x the qualifying players`, the side is drawn from the bare
    /// stream, and the progress dial is initialised.
    #[test]
    fn s1_e_37_the_goblin_row_starts_a_sized_invasion() {
        let mut app = flow_app();
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        app.player = Some(player);
        click_world(&mut app, 7);
        assert_eq!(app.world.invasion_type, 1);
        assert_eq!(
            app.world.invasion_size, 120,
            "80 + 40 x one qualifying player (not the old 80)"
        );
        assert_eq!(app.world.invasion_size_start, 120);
        assert_eq!(app.invasion_progress_icon, 4, "type + 3");
        assert_eq!(app.invasion_progress_max, 120);
        assert!(app.world.invasion_goblins, "the goblin flag stays synced");
        // The second click is the "call it off" arm: the size zeroes, which
        // the next `UpdateInvasion` resolves into the defeat.
        click_world(&mut app, 7);
        assert_eq!(app.world.invasion_size, 0);
    }

    /// S1-E-37: the goblin row refuses below the 200-life gate
    /// (`Main.cs:66267`) — it must not fabricate an invasion.
    #[test]
    fn s1_e_37_the_goblin_row_respects_the_life_gate() {
        let mut app = flow_app();
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 100;
        app.player = Some(player);
        click_world(&mut app, 7);
        assert_eq!(app.world.invasion_type, 0, "the 200-life gate refuses");
        assert_eq!(app.world.invasion_size, 0);
    }

    /// S1-E-37: the slime-rain row is `Main.StartSlimeRain`
    /// (`Main.cs:66578-66621`) — the duration is the real
    /// `Next(32400, 54000)` draw, NEVER the old hardcoded 43200 midpoint.
    #[test]
    fn s1_e_37_the_slime_row_rolls_the_csharp_duration() {
        let mut app = flow_app();
        app.world.world_surface = 200.0; // `isThereAWorldSurface`
        // The seed-42 `UpdateTime`-equivalent draw: the bare stream's first
        // `Next(32400, 54000)`.
        let mut probe = tr_core::UnifiedRandom::new(app.world.seed as i32);
        let want = probe.next_range(32400, 54000) as f64;
        click_world(&mut app, 8);
        assert!(app.world.slime_rain, "the rain started");
        assert_eq!(
            app.world.slime_rain_time, want,
            "the C# Next(32400, 54000) draw, not a hardcoded 43200"
        );
        assert_ne!(
            app.world.slime_rain_time, 43200.0,
            "the old literal is gone"
        );
        assert_eq!(app.world.slime_rain_kills, 0, ":66606");
        assert_eq!(app.world.slime_warning_time, 420, ":66612");
        // The stop arm: `StopSlimeRain`'s negative cooldown, not a zeroed
        // clock, and the kill counter is NOT cleared (`:66623-66656`).
        app.world.slime_rain_kills = 12;
        click_world(&mut app, 8);
        assert!(!app.world.slime_rain);
        assert!(
            app.world.slime_rain_time < 0.0,
            "the cooldown is -Next(3024, 6048) * 100, got {}",
            app.world.slime_rain_time
        );
        assert_eq!(app.world.slime_rain_kills, 12, "the stop keeps the counter");
        assert_eq!(app.world.slime_warning_time, 420, ":66647");
    }

    /// S1-E-37: hardmode goes through `WorldGen.StartHardmode`
    /// (`WorldGen.cs:32011-32029`) — the strip walk plus the broadcast and
    /// ITS_HARD — and cannot be toggled back off.
    #[test]
    fn s1_e_37_the_hardmode_row_runs_start_hardmode() {
        let mut app = flow_app();
        app.world = tr_core::World::new("hm".into(), 420, 300);
        let chat_before = app.chat.messages.len();
        click_world(&mut app, 0);
        assert!(app.world.hard_mode);
        assert_eq!(
            app.chat.messages.len(),
            chat_before + 1,
            "Lang.misc[15] broadcast (WorldGen.cs:32021)"
        );
        assert!(
            app.chat.messages.last().unwrap().text == crate::lang::text("LegacyMisc.15"),
            "the row broadcasts Lang.misc[15] (WorldGen.cs:32021), got {:?}",
            app.chat.messages.last().unwrap().text
        );
        // A second click is a no-op — vanilla cannot un-hardmode a world.
        let after_first = app.chat.messages.len();
        click_world(&mut app, 0);
        assert!(app.world.hard_mode);
        assert_eq!(app.chat.messages.len(), after_first, "no repeat broadcast");
    }

    /// S1-E-37: the blood-moon row takes the C# hit body
    /// (`Main.cs:67191-67195`) — both dial cooldowns force-reset, exactly
    /// like a natural dusk roll — credits progression 4 (`:67193`) and
    /// announces it (`:67194`).
    #[test]
    fn s1_e_37_the_blood_moon_row_uses_the_hit_body() {
        let mut app = flow_app();
        app.world.sundial_cooldown = 3;
        app.world.moondial_cooldown = 5;
        click_world(&mut app, 2);
        assert!(app.world.blood_moon);
        assert_eq!(app.world.sundial_cooldown, 0, ":67191");
        assert_eq!(app.world.moondial_cooldown, 0, ":67192");
        assert!(
            app.chat.messages.last().unwrap().text == crate::lang::text("LegacyMisc.8"),
            "the LegacyMisc.8 announcement, got {:?}",
            app.chat.messages.last().unwrap().text
        );
        // Off is the dawn clear (`:67228`).
        click_world(&mut app, 2);
        assert!(!app.world.blood_moon);
    }

    /// Task 31 — the boss tab's row→kind contract. Table-driven: every
    /// [`BOSS_LIST`] row goes through the real dispatch ([`apply`], the exact
    /// path a click/Enter reaches), and the NPCs it adds must include **that
    /// row's own kind** and no other row's root kind. This is the regression
    /// witness for the King-Slime/Eye swap: the old match ran a positional
    /// spawner, so the row could produce a different boss than it named.
    #[test]
    fn every_boss_row_spawns_its_own_root_kind() {
        for (row, (kind, name, _sheet)) in BOSS_LIST.iter().enumerate() {
            let mut app = flow_app();
            app.debug_panel.open = true;
            app.debug_panel.tab = Tab::Bosses;
            app.player = Some(crate::player::Player::spawn(&app.world));
            let before = app.npcs.len();
            apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
            let spawned: Vec<NpcKind> = app.npcs[before..].iter().map(|n| n.kind).collect();
            assert!(
                spawned.contains(kind),
                "row {row} ({name}) must spawn {kind:?}, spawned {spawned:?}"
            );
            assert_eq!(
                spawned.iter().filter(|k| *k == kind).count(),
                1,
                "row {row} ({name}) must spawn exactly one root {kind:?}, spawned {spawned:?}"
            );
            // No other row's kind leaked in — the old bug was exactly this
            // (the King Slime row producing the Eye of Cthulhu).
            for (other, (other_kind, other_name, _)) in BOSS_LIST.iter().enumerate() {
                if other == row {
                    continue;
                }
                assert!(
                    !spawned.contains(other_kind),
                    "row {row} ({name}) spawned another row's boss {other_kind:?} ({other_name})"
                );
            }
            assert!(
                app.npcs[before..].iter().all(|n| n.hp > 0),
                "row {row} ({name}) spawned a corpse: {spawned:?}"
            );
        }
    }

    /// AUDIT-3 c0604 — `NPC.SpawnOnPlayer`'s direct-`NewNPC` arms (245/370/398)
    /// never take `SpawnBoss`'s `timeLeft *= 20` (`NPC.cs:81665`): `NewNPC`'s
    /// stock `(int)(activeTime * 1.25)` = 937 (`:81751`) stands, while the
    /// generic `SpawnBoss` rows get the ×20. `NewNPC` also stamps
    /// `targetSetFrame = Main.EverLastingTicker` (`:81761`) and `target = Target`
    /// (`:81760`): 245 sets the summoner (`:81505`), `SpawnBoss` passes
    /// `targetPlayerIndex` (`:81655`), and the direct 370/398 arms keep the
    /// default 255.
    #[test]
    fn the_boss_rows_mirror_the_new_npc_time_left_and_target_stamps() {
        for (kind, direct) in [
            (NpcKind::Golem, true),         // 245 `NPC.cs:81504`
            (NpcKind::DukeFishron, true),   // 370 `:81526`
            (NpcKind::MoonLordCore, true),  // 398 `:81537`
            (NpcKind::EyeOfCthulhu, false), // generic `SpawnBoss` `:81655`
            (NpcKind::QueenBee, false),
        ] {
            let mut app = flow_app();
            app.player = Some(crate::player::Player::spawn(&app.world));
            app.frame_count = 4242;
            app.debug_panel.open = true;
            app.debug_panel.tab = Tab::Bosses;
            let row = BOSS_LIST
                .iter()
                .position(|(k, _, _)| *k == kind)
                .unwrap_or_else(|| panic!("{kind:?} row"));
            let before = app.npcs.len();
            apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
            let root = &app.npcs[before];
            assert_eq!(root.kind, kind);
            assert_eq!(
                root.despawn_timer,
                if direct {
                    Npc::NEW_NPC_TIME_LEFT
                } else {
                    Npc::NEW_NPC_TIME_LEFT * 20
                },
                "{kind:?}: direct-NewNPC arms keep 937, SpawnBoss rows ×20"
            );
            assert_eq!(root.target_set_frame, 4242, "{kind:?}: targetSetFrame");
            let want_target = if matches!(kind, NpcKind::DukeFishron | NpcKind::MoonLordCore) {
                255
            } else {
                app.local_id as i32
            };
            assert_eq!(root.target, want_target, "{kind:?}: target");
        }
    }

    /// AUDIT-3 c0604 — the Moon Lord row is `SpawnOnPlayer`'s case 398
    /// (`NPC.cs:81533-81540`): `NewNPC` at `((int)Center.X,
    /// (int)Center.Y - 150)` with the `Bottom = (X, Y)` anchor (`:81749`) and
    /// the `Announcement.HasAwoken` / `Enemies.MoonLord` broadcast (`:81538`).
    #[test]
    fn the_moon_lord_row_places_at_center_minus_150_and_announces() {
        let mut app = flow_app();
        let player = crate::player::Player::spawn(&app.world);
        let (cx, cy) = player.center();
        app.player = Some(player);
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::Bosses;
        let row = BOSS_LIST
            .iter()
            .position(|(k, _, _)| *k == NpcKind::MoonLordCore)
            .expect("the Moon Lord row");
        let chat_before = app.chat.messages.len();
        apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
        let root = app.npcs.last().expect("the Moon Lord core");
        assert_eq!(root.kind, NpcKind::MoonLordCore);
        let (w, h) = NpcKind::MoonLordCore.size();
        assert_eq!(
            root.x,
            (cx as i32) as f32 - w * 0.5,
            "NewNPC Bottom anchor X"
        );
        assert_eq!(
            root.y,
            (cy as i32) as f32 - 150.0 - h,
            "NewNPC Bottom anchor Y = Center.Y - 150 - height"
        );
        assert_eq!(app.chat.messages.len(), chat_before + 1, "one announcement");
        let want = crate::lang::text_args(
            "Announcement.HasAwoken",
            &[crate::lang::text("Enemies.MoonLord")],
        );
        assert_eq!(
            app.chat.messages.last().unwrap().text,
            want,
            "the case-398 Enemies.MoonLord announcement (NPC.cs:81538)"
        );
    }

    /// AUDIT-3 c0604 — every F3 boss row uses `NewNPC`'s `Bottom = (X, Y)`
    /// anchor (`NPC.cs:81608-81610`, `:81749`). The debug tile anchor is
    /// `(x*16+8, y*16)`, so the stored top-left is
    /// `(x*16+8 - w/2, y*16 - h)` — not the tile's top-left. Golem (no altar
    /// in the fixture) and Duke Fishron (no bobber) take the documented
    /// debug-row fallback (c0603).
    #[test]
    fn the_boss_rows_use_the_new_npc_bottom_anchor() {
        for kind in [
            NpcKind::EyeOfCthulhu,
            NpcKind::Golem,
            NpcKind::DukeFishron,
        ] {
            let mut app = flow_app();
            let player = crate::player::Player::spawn(&app.world);
            let (px, py) = (player.x, player.y);
            app.player = Some(player);
            app.debug_panel.open = true;
            app.debug_panel.tab = Tab::Bosses;
            let row = BOSS_LIST
                .iter()
                .position(|(k, _, _)| *k == kind)
                .unwrap_or_else(|| panic!("{kind:?} row"));
            let before = app.npcs.len();
            apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
            let root = &app.npcs[before];
            let x = ((px / TILE_PX) as i32 + 12).clamp(2, app.world.width - 3);
            let y = ((py / TILE_PX) as i32 - 12).clamp(2, app.world.height - 3);
            let (w, h) = kind.size();
            assert_eq!(
                root.x,
                x as f32 * TILE_PX + 8.0 - w * 0.5,
                "{kind:?}: bottom-centre X"
            );
            assert_eq!(root.y, y as f32 * TILE_PX - h, "{kind:?}: bottom-centre Y");
        }
    }

    /// Task 31 — the boss roster is complete: the progression bosses the tab
    /// used to omit (Moon Lord, Empress of Light, Queen Slime, Golem, the
    /// Lunatic Cultist) plus the event/invasion/Blood-Moon bosses are rows.
    #[test]
    fn the_boss_list_covers_every_boss() {
        for kind in [
            NpcKind::KingSlime,
            NpcKind::EyeOfCthulhu,
            NpcKind::BrainOfCthulhu,
            NpcKind::EaterOfWorldsHead,
            NpcKind::QueenBee,
            NpcKind::SkeletronHead,
            NpcKind::Deerclops,
            NpcKind::WallOfFlesh,
            NpcKind::QueenSlimeBoss,
            NpcKind::TheDestroyer,
            NpcKind::Retinazer,
            NpcKind::Spazmatism,
            NpcKind::SkeletronPrime,
            NpcKind::Plantera,
            NpcKind::Golem,
            NpcKind::DukeFishron,
            NpcKind::AncientCultist,
            NpcKind::EmpressOfLight,
            NpcKind::MoonLordCore,
            NpcKind::MourningWood,
            NpcKind::Pumpking,
            NpcKind::Everscream,
            NpcKind::IceQueen,
            NpcKind::SantaNK1,
            NpcKind::HeadlessHorseman,
            NpcKind::FlyingDutchman,
            NpcKind::MartianSaucer,
            NpcKind::DD2Betsy,
            NpcKind::DD2OgreT3,
            NpcKind::DD2DarkMageT3,
            NpcKind::BloodNautilus,
        ] {
            assert!(
                BOSS_LIST.iter().any(|(k, _, _)| *k == kind),
                "{kind:?} is missing from BOSS_LIST"
            );
        }
        // Every row carries a vanilla `NPC_<id>` sheet (the icon lookup).
        for (kind, name, sheet) in BOSS_LIST {
            assert!(
                sheet.strip_prefix("NPC_").is_some_and(|id| {
                    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
                }),
                "{name} ({kind:?}) has a bad atlas sheet {sheet:?}"
            );
        }
    }

    /// fix15 H34 follow-up — the Cultist row samples its OWN 46x1024 sheet
    /// (`NPCID.CultistBoss` 439), one 46x64 frame, not the old 100x100 square
    /// read of the Vortex tower's NPC_422 art.
    #[test]
    fn the_cultist_row_uses_its_own_sheet_and_frame() {
        let row = BOSS_LIST
            .iter()
            .find(|(kind, _, _)| *kind == NpcKind::AncientCultist)
            .expect("the cultist row");
        assert_eq!(row.2, "NPC_439");
        assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"NPC_439"));
        assert_eq!(icon_frame("NPC_439", 46.0, 1024.0), (46.0, 64.0));
        // Every other sheet samples its own packed size, never the old fixed
        // 100x100 square that overran narrower sheets into atlas neighbours.
        assert_eq!(icon_frame("NPC_422", 40.0, 56.0), (40.0, 56.0));
    }

    /// S1-E-37: the goblin row's label names whichever army is live — the C#
    /// has one `invasionType` (1 goblins / 2 frost / 3 pirates / 4 martians).
    #[test]
    fn s1_e_37_the_invasion_row_names_the_live_army() {
        let mut w = tr_core::World::new("t".into(), 64, 64);
        for (ty, want) in [
            (1, "Goblin Army: 100 left"),
            (2, "Frost Legion: 100 left"),
            (3, "Pirates: 100 left"),
            (4, "Martians: 100 left"),
        ] {
            w.invasion_type = ty;
            w.invasion_size = 100;
            let rows = world_rows(&w, false, false, false, false);
            assert!(
                rows[7].0.starts_with(want),
                "type {ty} row: {:?}",
                rows[7].0
            );
        }
        w.invasion_type = 0;
        assert!(
            world_rows(&w, false, false, false, false)[7]
                .0
                .starts_with("Goblin Army: OFF"),
            "the idle row"
        );
    }

    /// AUDIT-3 c0601 — `row_at` mirrors the draw's `y + ROW_H > bottom` break
    /// (`debug_panel.rs:432-434`): a row whose bottom is clipped is not drawn,
    /// so the blank strip it would occupy must not hit it.
    #[test]
    fn c0601_row_at_skips_the_clipped_bottom_row() {
        let list = Layout::new(Vec2::ZERO).list;
        let tab = Tab::Npcs;
        let total = 35;
        let first = 0usize;
        let offset = scroll_offset(list, tab, first);
        // With the NPCS band at row 0, row 18 starts at 48 + 18 + 22*18 = 462
        // on the 424-px list (bottom 472): 462 + 22 > 472, so the draw breaks
        // before drawing it.
        let clipped_y = row_y(list, tab, 18) - offset;
        assert!(
            clipped_y + ROW_H > list[1] + list[3],
            "row 18 must be the clipped one (y={clipped_y})"
        );
        assert_eq!(
            row_at(list, tab, first, total, clipped_y + 1.0),
            None,
            "a click in the undrawn strip below the last drawn row hits nothing"
        );
        // The last fully drawn row still hits.
        let last_y = row_y(list, tab, 17) - offset;
        assert!(last_y + ROW_H <= list[1] + list[3]);
        assert_eq!(row_at(list, tab, first, total, last_y + 1.0), Some(17));
    }

    /// AUDIT-3 c0602 — the title-bar grab offset comes from the **clamped**
    /// panel origin (`handle_click` hit-tests `Layout::new(clamp_pos(pos))`),
    /// so the first `drag()` does not jump by the clamp delta when the stored
    /// position is off-screen (the default `(900, 60)` on 1280x720).
    #[test]
    fn c0602_title_drag_offset_uses_the_clamped_origin() {
        let mut app = flow_app();
        app.debug_panel.open = true;
        app.debug_panel.pos = Vec2::new(2000.0, 1000.0);
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let origin = clamp_pos(app.debug_panel.pos, screen);
        assert_ne!(origin, app.debug_panel.pos, "the fixture must clamp");
        let mouse = origin + Vec2::new(10.0, 5.0);
        assert!(handle_click(&mut app, mouse), "title-bar click consumed");
        let want = mouse - origin;
        assert_ne!(
            want,
            mouse - app.debug_panel.pos,
            "clamped and stored origins differ"
        );
        assert_eq!(
            app.debug_panel.drag_offset,
            Some(want),
            "offset = mouse - clamped origin, not mouse - stored pos"
        );
    }

    /// AUDIT-3 c0603 — the Golem row takes `NPC.SpawnOnPlayer`'s case-245
    /// altar placement (`NPC.cs:81466-81504`) when a Lihzahrd altar is in
    /// range: the averaged solid row under the altar `(above+above+below)/3`
    /// is the bottom-centre anchor. The no-altar fixture keeps the documented
    /// debug-row fallback (`the_boss_rows_use_the_new_npc_bottom_anchor`).
    #[test]
    fn c0603_golem_row_uses_the_altar_anchor_when_present() {
        let mut world = tr_core::World::new("t".into(), 120, 200);
        let idx = world.index(40, 100);
        world.tiles[idx] = tr_core::Tile {
            kind: 237,
            frame_x: 18,
            frame_y: 0,
            ..Default::default()
        };
        world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        for y in 104..200 {
            for x in 0..120 {
                let i = world.index(x, y);
                world.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut app = flow_app();
        app.world = world;
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 40.0 * TILE_PX;
        player.y = 95.0 * TILE_PX;
        app.player = Some(player);
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::Bosses;
        let row = BOSS_LIST
            .iter()
            .position(|(k, _, _)| *k == NpcKind::Golem)
            .expect("the Golem row");
        apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
        let root = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Golem)
            .expect("the Golem spawned");
        let (w, h) = NpcKind::Golem.size();
        assert_eq!(root.x, (40 * 16 + 8) as f32 - w * 0.5, "altar X (:81504)");
        // `NPC.cs:81485-81504`: `num6 = num5 - 15` (no solid tile in the
        // y=51..100 up-scan for this fixture -> 85), `num7` = the first solid
        // row below (104), `num5 = (num6 + num6 + num7) / 3 = 91`.
        let spawn_y = ((100 - 15) + (100 - 15) + 104) / 3;
        assert_eq!(
            root.y,
            (spawn_y * 16) as f32 - h,
            "averaged solid row Y (:81503-81504)"
        );
    }

    /// AUDIT-3 c0603 — the Duke Fishron row takes `NPC.SpawnOnPlayer`'s
    /// case-370 bobber placement (`NPC.cs:81521-81531`) when the local player
    /// owns a live bobber: the anchor is `((int)Center.X, (int)Center.Y + 100)`
    /// (`:81526`). With no bobber the existing fixtures assert the documented
    /// debug-row fallback.
    #[test]
    fn c0603_duke_row_uses_the_bobber_anchor_when_present() {
        let mut app = flow_app();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 50.0 * TILE_PX;
        player.y = 10.0 * TILE_PX;
        app.player = Some(player);
        let owner = app.local_id as u8;
        let _ = app.projectiles.spawn(
            crate::projectile::BOBBER_KINDS[0],
            owner,
            Vec2::new(55.0 * TILE_PX, 50.0 * TILE_PX),
            Vec2::ZERO,
            0,
            0.0,
            false,
        );
        let (bcx, bcy) = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.owner == owner && crate::projectile_bobber::handles(p.kind))
            .expect("the bobber")
            .center();
        app.debug_panel.open = true;
        app.debug_panel.tab = Tab::Bosses;
        let row = BOSS_LIST
            .iter()
            .position(|(k, _, _)| *k == NpcKind::DukeFishron)
            .expect("the Duke row");
        apply(&mut app, Event::RowClicked { tab: Tab::Bosses, row });
        let root = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::DukeFishron)
            .expect("Duke Fishron spawned");
        let (w, h) = NpcKind::DukeFishron.size();
        assert_eq!(
            root.x,
            (bcx as i32) as f32 - w * 0.5,
            "bobber Center.X anchor (:81526)"
        );
        assert_eq!(
            root.y,
            (bcy as i32) as f32 + 100.0 - h,
            "bobber Center.Y + 100 bottom anchor (:81526, :81749)"
        );
    }

    /// AUDIT-3 c0605 — the blood-moon hit row credits progression 4 before
    /// the `LegacyMisc.8` broadcast (`Main.cs:67193-67194`), the same id the
    /// natural dusk roll notifies (`clock::apply_start_night`). A probe
    /// condition witnesses the notification (no shipped row listens on id 4).
    #[test]
    fn c0605_blood_moon_row_credits_progression_four() {
        let mut app = flow_app();
        app.achievements.list[0]
            .conditions
            .push(crate::achievements::Condition {
                name: "PROGRESSION_EVENT_4".to_string(),
                kind: crate::achievements::CondKind::ProgressionEvent(4),
                value: 0,
                frac: 0.0,
                max: 1,
                completed: false,
            });
        click_world(&mut app, 2);
        let probe = app.achievements.list[0]
            .conditions
            .iter()
            .find(|c| c.name == "PROGRESSION_EVENT_4")
            .expect("the probe condition");
        assert!(
            probe.completed,
            "row 2 must credit progression 4 (Main.cs:67193)"
        );
    }
}
