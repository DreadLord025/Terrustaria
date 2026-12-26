//! `AchievementAdvisor` (`decompiled/Terraria/UI/AchievementAdvisor.cs`) — the
//! next-achievement card drawn inside the open inventory (`Main.cs:42135-42140`
//! above the coins, `:42505-42508` beside the accessory column), its hover
//! frame, the `DrawMouseHover` StrongRed10 fake-item tooltip
//! (`AchievementAdvisor.cs:123-134`, called at `Main.cs:44014`) and the
//! click → `OpenAchievementsAndGoto` (`:68-73`). A08-0016.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::ingame_options::settings_button_pos;
use super::inventory::{self, ExtraAccessoryShow};
use crate::achievements::AchievementManager;
use crate::assets;

/// `AchievementAdvisorCard._iconSize` (`AchievementAdvisorCard.cs:8`).
const ICON: f32 = 64.0;
/// `_iconSizeWithSpace` (`AchievementAdvisorCard.cs:10`).
const ICON_STRIDE: f32 = 66.0;
/// `_iconsPerRow` (`AchievementAdvisorCard.cs:12`).
const ICONS_PER_ROW: u16 = 8;
/// `AchievementAdvisor.cs:158`: `frame.X += 528` (the locked icon copy, 8 * 66).
const LOCKED_DX: f32 = 528.0;
/// `AchievementAdvisor.cs:61`: the large card's scale.
pub const LARGE_SCALE: f32 = 0.75;
/// `AchievementAdvisor.cs:58`: the small card's scale.
pub const SMALL_SCALE: f32 = 0.35;
/// `Main.OurFavoriteColor` (`Main.cs:892`): the hover-frame tint.
const OUR_FAVORITE_COLOR: [f32; 4] = [1.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];

/// `AchievementAdvisor.Initialize`'s card order (`AchievementAdvisor.cs:198-236`).
pub const CARD_NAMES: [&str; 36] = [
    "TIMBER",
    "BENCHED",
    "OBTAIN_HAMMER",
    "NO_HOBO",
    "YOU_CAN_DO_IT",
    "OOO_SHINY",
    "HEAVY_METAL",
    "MATCHING_ATTIRE",
    "HEART_BREAKER",
    "I_AM_LOOT",
    "HOLD_ON_TIGHT",
    "STAR_POWER",
    "EYE_ON_YOU",
    "SMASHING_POPPET",
    "WHERES_MY_HONEY",
    "STING_OPERATION",
    "BONED",
    "DUNGEON_HEIST",
    "ITS_GETTING_HOT_IN_HERE",
    "MINER_FOR_FIRE",
    "STILL_HUNGRY",
    "ITS_HARD",
    "BEGONE_EVIL",
    "EXTRA_SHINY",
    "HEAD_IN_THE_CLOUDS",
    "BUCKETS_OF_BOLTS",
    "DRAX_ATTAX",
    "PHOTOSYNTHESIS",
    "GET_A_LIFE",
    "THE_GREAT_SOUTHERN_PLANTKILL",
    "TEMPLE_RAIDER",
    "LIHZAHRDIAN_IDOL",
    "ROBBING_THE_GRAVE",
    "OBSESSIVE_DEVOTION",
    "STAR_DESTROYER",
    "CHAMPION_OF_TERRARIA",
];

/// One `AchievementAdvisorCard`: the achievement name plus its 64x64 source
/// frame (`AchievementAdvisorCard.cs:14-28`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub name: &'static str,
    /// `frame = new Rectangle(icon % 8 * 66, icon / 8 * 66, 64, 64)`.
    pub frame: [f32; 4],
}

/// `new AchievementAdvisorCard(achievement, order)`'s frame
/// (`AchievementAdvisorCard.cs:26-27`), with the icon index from
/// `AchievementManager.GetIconIndex` (`achievements.rs::icon_index`).
pub fn card(name: &'static str) -> Card {
    let icon = AchievementManager::icon_index(name).unwrap_or(0);
    Card {
        name,
        frame: [
            (icon % ICONS_PER_ROW) as f32 * ICON_STRIDE,
            (icon / ICONS_PER_ROW) as f32 * ICON_STRIDE,
            ICON,
            ICON,
        ],
    }
}

/// `AchievementAdvisorCard.IsAchievableInWorld` (`AchievementAdvisorCard.cs:30-39`).
pub fn is_achievable_in_world(name: &str, crimson: bool, special_seed: bool) -> bool {
    match name {
        "MASTERMIND" => crimson,
        "WORM_FODDER" => !crimson,
        "PLAY_ON_A_SPECIAL_SEED" => special_seed,
        _ => true,
    }
}

fn is_open(name: &str, achievements: &AchievementManager) -> bool {
    achievements
        .list
        .iter()
        .find(|a| a.name == name)
        .is_some_and(|a| !a.completed)
}

/// `AchievementAdvisor.GetBestCards(1)` (`AchievementAdvisor.cs:167-183`): the
/// first card in `Initialize` order whose achievement is incomplete and
/// achievable in this world.
pub fn next_card(
    achievements: &AchievementManager,
    crimson: bool,
    special_seed: bool,
) -> Option<Card> {
    let name = CARD_NAMES.iter().copied().find(|&name| {
        is_achievable_in_world(name, crimson, special_seed) && is_open(name, achievements)
    })?;
    Some(card(name))
}

/// `AchievementAdvisor.HasAvailableCardToDisplay` (`AchievementAdvisor.cs:185-196`).
pub fn has_available_card(
    achievements: &AchievementManager,
    crimson: bool,
    special_seed: bool,
) -> bool {
    CARD_NAMES.iter().any(|&name| {
        is_achievable_in_world(name, crimson, special_seed) && is_open(name, achievements)
    })
}

/// `AchievementAdvisor.CanDrawAboveCoins` (`AchievementAdvisor.cs:26-36`):
/// `screenWidth >= 1000 && !UsingGamepad && !SteamDeckIsUsed`.
pub fn can_draw_above_coins(screen_w: f32, using_gamepad: bool, steam_deck: bool) -> bool {
    screen_w >= 1000.0 && !using_gamepad && !steam_deck
}

/// `Main.HasSpaceForControllerAchievementAdvisor` (`Main.cs:3135-3149`):
/// false without an available card, and false when the pushed-to-side
/// Settings button already hides the row while 9+ info accessories are shown.
/// `info_acc_count` is `UILinkPointNavigator.Shortcuts.INFOACCCOUNT`
/// (`Main.cs:48540`, from `Main.GetDrawInfoAccCount`): the info-acc HUD
/// (`Main.DrawInfoAccs`) is not ported, so the live value is 0.
pub fn has_space_for_controller_advisor(
    has_card: bool,
    settings_pushed_to_side: bool,
    extra_accessory_slots: i32,
    info_acc_count: i32,
) -> bool {
    if !has_card {
        return false;
    }
    !(settings_pushed_to_side && extra_accessory_slots == 0 && info_acc_count >= 9)
}

/// The large card's top-left (`Main.cs:42135-42139` + `AchievementAdvisor.cs:64`):
/// `num10 = (int)(20 + 560 * 0.85) = 496`, `num11 = 20`, `+ (5, 5)` from the
/// caller, then the `(8, 8) * 0.75` inner offset.
pub fn large_card_pos() -> Vec2 {
    Vec2::new(
        496.0 + 5.0 + 8.0 * LARGE_SCALE,
        20.0 + 5.0 + 8.0 * LARGE_SCALE,
    )
}

/// The small card's top-left beside the armour column (`Main.cs:42505-42508`
/// + `AchievementAdvisor.cs:64`): `num42 = screenWidth - 92`, the caller's
/// `(num42 - 10 - 47 - 47 - 14 - 14, num43 + 8)` where `num43` is `num20`'s
/// accessory row `row = num39` (`+4` lower shift — `num41 > 2` always), then
/// the `(8, 8) * 0.35` inner offset.
pub fn small_card_pos(screen_w: f32, base_y: f32, row: usize) -> Vec2 {
    let x = screen_w - 64.0 - 28.0 - 10.0 - 47.0 - 47.0 - 14.0 - 14.0;
    let y = (base_y + row as f32 * 56.0 * 0.85) as i32 as f32 + 4.0 + 8.0;
    Vec2::new(x + 8.0 * SMALL_SCALE, y + 8.0 * SMALL_SCALE)
}

/// The card `Main.DrawInventory` shows this frame.
#[derive(Clone, Copy, Debug)]
pub struct ActiveCard {
    pub card: Card,
    pub pos: Vec2,
    pub scale: f32,
}

/// Resolves the advisor card and its top-left the two draw sites would use:
/// the large card above the coins under `CanDrawAboveCoins`
/// (`Main.cs:42135-42140`), else the small one in the equipment-column pages
/// (`:42505-42508`; the housing/misc pages never run the accessory loop).
/// Shared by the draw, the click pass and `mouse_interface_now` so they cannot
/// disagree. `dead` feeds `Main.RefreshSettingsButtonStatus` through
/// `settings_button_pos` (`ui/inventory.rs:1662-1673`).
#[allow(clippy::too_many_arguments)]
pub fn active_card(
    screen: Vec2,
    m_h: f32,
    equip_page: i32,
    extra: ExtraAccessoryShow,
    dead: bool,
    achievements: &AchievementManager,
    crimson: bool,
    special_seed: bool,
    steam_deck: bool,
) -> Option<ActiveCard> {
    let card = next_card(achievements, crimson, special_seed)?;
    // The port has no gamepad input (`PlayerInput.UsingGamepad == false`).
    if can_draw_above_coins(screen.x, false, steam_deck) {
        return Some(ActiveCard {
            card,
            pos: large_card_pos(),
            scale: LARGE_SCALE,
        });
    }
    // `EquipPage == 1` (housing, `Main.cs:42456`) and `== 2` (misc,
    // `:42460`'s `else` chain) do not draw the accessory columns.
    if equip_page == 1 || equip_page == 2 {
        return None;
    }
    let base_y = inventory::equip_page_base_y(screen.y, m_h, extra);
    let mut last_row = (inventory::BASE_ACCESSORY_SLOTS + extra.count() - 1) as usize; // `num37`
    let (_pos, pushed) = settings_button_pos(screen, m_h, dead, false, extra.count(), false);
    if pushed {
        last_row = last_row.saturating_sub(1);
    }
    if !has_space_for_controller_advisor(
        has_available_card(achievements, crimson, special_seed),
        pushed,
        extra.count(),
        0,
    ) {
        return None;
    }
    let row = last_row.saturating_sub(1); // `num39 = num37 - 1` (`Main.cs:42476`)
    Some(ActiveCard {
        card,
        pos: small_card_pos(screen.x, base_y, row),
        scale: SMALL_SCALE,
    })
}

/// `Utils.Between` (`Utils.cs:1798-1805`) over `position .. position +
/// card.frame.Size() * scale`, gated on `!PlayerInput.IgnoreMouseInterface`
/// (`AchievementAdvisor.cs:139`).
pub fn card_hovered(pos: Vec2, scale: f32, mouse: Vec2, ignore_mouse_interface: bool) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let max = pos + Vec2::splat(ICON * scale);
    mouse.x >= pos.x && mouse.x <= max.x && mouse.y >= pos.y && mouse.y <= max.y
}

#[allow(clippy::too_many_arguments)]
fn draw_sheet_rect(
    r: &mut SpriteRenderer,
    sheet: tr_render::SheetRect,
    src: [f32; 4],
    atlas_size: (u32, u32),
    pos: Vec2,
    scale: f32,
    tint: [f32; 4],
) {
    let (aw, ah) = (atlas_size.0 as f32, atlas_size.1 as f32);
    let x0 = sheet.x as f32 + src[0];
    let y0 = sheet.y as f32 + src[1];
    let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
    r.push_ui_sprite([pos.x, pos.y], [src[2] * scale, src[3] * scale], uv, tint);
}

/// `AchievementAdvisor.DrawCard` (`AchievementAdvisor.cs:136-165`): the hover
/// box, the locked icon copy (`frame.X += 528`), the `(-4, -4) * scale` border
/// and — while hovered — the fat (`scale <= 0.5`, `(-8, -8) * scale`) or thin
/// (`(-5, -5) * scale`) `MouseHover` overlay in `Main.OurFavoriteColor`.
/// Returns `hovered`.
pub fn draw_card(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    card: &Card,
    pos: Vec2,
    scale: f32,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    let hovered = card_hovered(pos, scale, mouse, ignore_mouse_interface);
    let color = if hovered {
        [1.0, 1.0, 1.0, 1.0]
    } else {
        [220.0 / 255.0, 220.0 / 255.0, 220.0 / 255.0, 220.0 / 255.0]
    };
    if let Some(sheet) = lookups.ach_icons {
        draw_sheet_rect(
            r,
            sheet,
            [
                card.frame[0] + LOCKED_DX,
                card.frame[1],
                card.frame[2],
                card.frame[3],
            ],
            lookups.atlas_size,
            pos,
            scale,
            color,
        );
    }
    if let Some(sheet) = lookups.ach_borders {
        draw_sheet_rect(
            r,
            sheet,
            [0.0, 0.0, sheet.width as f32, sheet.height as f32],
            lookups.atlas_size,
            pos + Vec2::new(-4.0, -4.0) * scale,
            scale,
            color,
        );
    }
    if hovered {
        let (sheet, offset) = if scale > 0.5 {
            (lookups.ach_borders_hover_thin, Vec2::new(-5.0, -5.0))
        } else {
            (lookups.ach_borders_hover_fat, Vec2::new(-8.0, -8.0))
        };
        if let Some(sheet) = sheet {
            draw_sheet_rect(
                r,
                sheet,
                [0.0, 0.0, sheet.width as f32, sheet.height as f32],
                lookups.atlas_size,
                pos + offset * scale,
                scale,
                OUR_FAVORITE_COLOR,
            );
        }
    }
    hovered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a08_0016_advisor_card_order_filter_and_geometry() {
        // 36 cards in AchievementAdvisor.Initialize order (`:198-236`).
        assert_eq!(CARD_NAMES.len(), 36);
        assert_eq!(CARD_NAMES[0], "TIMBER");
        assert_eq!(CARD_NAMES[35], "CHAMPION_OF_TERRARIA");
        // frame = icon % 8 * 66, icon / 8 * 66, 64x64 (`AchievementAdvisorCard.cs:27`).
        let timber = card("TIMBER");
        let icon = AchievementManager::icon_index("TIMBER").unwrap();
        assert_eq!(
            timber.frame,
            [
                (icon % 8) as f32 * 66.0,
                (icon / 8) as f32 * 66.0,
                64.0,
                64.0
            ]
        );
        // GetBestCards(1): the first INCOMPLETE achievable card in order.
        let mut m = AchievementManager::registry();
        assert_eq!(next_card(&m, true, false).unwrap().name, "TIMBER");
        assert!(has_available_card(&m, true, false));
        m.list
            .iter_mut()
            .find(|a| a.name == "TIMBER")
            .unwrap()
            .completed = true;
        assert_eq!(next_card(&m, true, false).unwrap().name, "BENCHED");
        // World gates (`AchievementAdvisorCard.cs:30-39`).
        assert!(is_achievable_in_world("MASTERMIND", true, false));
        assert!(!is_achievable_in_world("MASTERMIND", false, false));
        assert!(is_achievable_in_world("WORM_FODDER", false, false));
        assert!(!is_achievable_in_world("WORM_FODDER", true, false));
        assert!(!is_achievable_in_world("PLAY_ON_A_SPECIAL_SEED", true, false));
        assert!(is_achievable_in_world("PLAY_ON_A_SPECIAL_SEED", true, true));
        // CanDrawAboveCoins (`AchievementAdvisor.cs:26-36`).
        assert!(can_draw_above_coins(1000.0, false, false));
        assert!(!can_draw_above_coins(999.0, false, false));
        assert!(!can_draw_above_coins(1920.0, true, false));
        assert!(!can_draw_above_coins(1920.0, false, true));
        // HasSpaceForControllerAchievementAdvisor (`Main.cs:3135-3149`).
        assert!(!has_space_for_controller_advisor(false, false, 0, 0));
        assert!(has_space_for_controller_advisor(true, false, 0, 0));
        assert!(!has_space_for_controller_advisor(true, true, 0, 9));
        assert!(has_space_for_controller_advisor(true, true, 1, 9));
        // Large card: (496 + 5 + 6, 20 + 5 + 6) = (507, 31); inclusive Between.
        assert_eq!(large_card_pos(), Vec2::new(507.0, 31.0));
        assert!(card_hovered(large_card_pos(), LARGE_SCALE, Vec2::new(507.0, 31.0), false));
        assert!(card_hovered(large_card_pos(), LARGE_SCALE, Vec2::new(555.0, 79.0), false));
        assert!(!card_hovered(large_card_pos(), LARGE_SCALE, Vec2::new(555.5, 79.0), false));
        assert!(!card_hovered(large_card_pos(), LARGE_SCALE, Vec2::new(520.0, 40.0), true));
        // Small card: num42 = 800 - 92 = 708; x = 708 - 10 - 47 - 47 - 14 - 14 + 2.8.
        let base_y = 174.0; // screenHeight 600 < 950, 8 rows < 10 → no collapse
        let pos = small_card_pos(800.0, base_y, 5); // 600-high: settings pushed → num39 = 5
        assert!((pos.x - 578.8).abs() < 1e-3, "small x {}", pos.x);
        // y = (int)(174 + 5*56*0.85) + 4 + 8 + 2.8 = 412 + 12 + 2.8.
        assert!((pos.y - 426.8).abs() < 1e-3, "small y {}", pos.y);
    }

    #[test]
    fn a08_0016_active_card_picks_large_small_or_none() {
        let m = AchievementManager::registry();
        // 1920x1080 desktop: large above the coins.
        let active = active_card(
            Vec2::new(1920.0, 1080.0),
            0.0,
            0,
            ExtraAccessoryShow::default(),
            false,
            &m,
            true,
            false,
            false,
        )
        .expect("card");
        assert_eq!(active.card.name, "TIMBER");
        assert_eq!(active.pos, large_card_pos());
        assert_eq!(active.scale, LARGE_SCALE);
        // Steam Deck: CanDrawAboveCoins is false → the small card in the
        // accessory column (1080-high: settings button not pushed → num39 = 6).
        let deck = active_card(
            Vec2::new(1920.0, 1080.0),
            0.0,
            0,
            ExtraAccessoryShow::default(),
            false,
            &m,
            true,
            false,
            true,
        )
        .expect("deck card");
        assert_eq!(deck.scale, SMALL_SCALE);
        assert_eq!(deck.pos, small_card_pos(1920.0, 174.0, 6));
        // Narrow desktop (800x600): small card with the pushed settings row.
        let narrow = active_card(
            Vec2::new(800.0, 600.0),
            0.0,
            0,
            ExtraAccessoryShow::default(),
            false,
            &m,
            true,
            false,
            false,
        )
        .expect("narrow card");
        assert_eq!(narrow.scale, SMALL_SCALE);
        assert_eq!(narrow.pos, small_card_pos(800.0, 174.0, 5));
        // Housing / misc pages draw no accessory column → no small card.
        assert!(active_card(
            Vec2::new(800.0, 600.0),
            0.0,
            1,
            ExtraAccessoryShow::default(),
            false,
            &m,
            true,
            false,
            false,
        )
        .is_none());
        // A fully completed advisor list hides the card.
        let mut done = AchievementManager::registry();
        for name in CARD_NAMES {
            done.list.iter_mut().find(|a| a.name == name).unwrap().completed = true;
        }
        assert!(!has_available_card(&done, true, true));
        assert!(next_card(&done, true, true).is_none());
    }
}
