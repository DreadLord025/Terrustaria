//! The shop happiness chrome (W4-g58's slice, ported onto this branch —
//! research/142-savings-keep-one.md) — `Main.DrawInventory`'s shop block
//! (`Main.cs:42882-42894`): the `Lang.inter[28]` "Shop" label at
//! `(504, invBottom)` (`:42884`), the `ItemSlot.DrawSavings` coin pile
//! (`:42885`, vertical), the `NPCHappiness` icon (the 4-frame strip whose
//! frame rides the price multiplier's bands, `:42886-42891`) and the
//! multiplier's `P0` percent label (`:42892-42894`).
//! The offsets are the statics `Main.cs:2525-2531`
//! (`shopHappinessTextOffset = (26, 98)`, `shopHappinessIconOffset =
//! (12, 108)`); `invBottom = 258` (`Main.cs:6893`, field `:1192`).
//!
//! The pile rides THIS branch's `ui::savings::draw_savings` (both arms +
//! the `_customCurrencyForSavings` medal dispatch); g58b's
//! `happiness_button`/`npc_chat` report gate is NOT part of this port
//! (it belongs to g58b's report lane — merge note in research/142).

use tr_render::SpriteRenderer;

use super::{text, UiPulse};
use crate::assets::Lookups;

/// `Main.invBottom` (`Main.cs:1192` field default `210`; `:6893` sets the
/// inventory-open value `258`).
pub(crate) const INV_BOTTOM: f32 = 258.0;
/// `Main.shopHappinessTextOffsetX/Y` (`Main.cs:2525-2527`).
pub(crate) const TEXT_OFFSET: [f32; 2] = [26.0, 98.0];
/// `Main.shopHappinessIconOffsetX/Y` (`Main.cs:2529-2531`).
pub(crate) const ICON_OFFSET: [f32; 2] = [12.0, 108.0];

/// The icon's frame index (`Main.cs:42888`): `Frame(4, 1, ...)` picks
/// `0` at ≤0.82 (`MaxHappinessAchievementPriceMultiplier`,
/// `ShopHelper.cs:14`), `1` at ≤1, `2` at ≤1.1, `3` above — the nested
/// ternary's exact band order.
pub(crate) fn icon_frame(price_adjustment: f32) -> i32 {
    if price_adjustment <= 0.82 {
        0
    } else if price_adjustment <= 1.0 {
        1
    } else if price_adjustment <= 1.1 {
        2
    } else {
        3
    }
}

/// `priceAdjustment.ToString("P0")` (`Main.cs:42892`) — .NET's percent
/// format at 0 decimals: `value × 100` rounded to the nearest integer,
/// with the sign placed by the active culture's `PercentPositivePattern`
/// (`LanguageManager.cs:97` sets `Thread.CurrentThread.CurrentCulture`;
/// `GameCulture::percent_positive_pattern`: 0 = `"n %"` for de/fr/es/ru,
/// 1 = `"n%"`). The multiplier is already cents-rounded (`ShopHelper.
/// LimitAndRoundMultiplier` `:180-185`), so the ×100 is integral in
/// practice and the midpoint convention never fires.
pub(crate) fn price_percent_text(price_adjustment: f32) -> String {
    let pct = (price_adjustment * 100.0).round() as i64;
    if crate::lang::active_culture().percent_positive_pattern() == 0 {
        format!("{pct} %")
    } else {
        format!("{pct}%")
    }
}

/// The percent label's top-left (`Main.cs:42894`):
/// `(504 + shopHappinessTextOffsetX, invBottom + shopHappinessTextOffsetY)`.
pub(crate) fn text_pos() -> [f32; 2] {
    [504.0 + TEXT_OFFSET[0], INV_BOTTOM + TEXT_OFFSET[1]]
}

/// The icon's draw anchor (`Main.cs:42890`):
/// `(504 + shopHappinessIconOffsetX, invBottom + shopHappinessIconOffsetY)`
/// — the sprite draws with `origin = rectangle2.Size() / 2f` (`:42891`),
/// so the anchor is the icon's CENTRE.
pub(crate) fn icon_pos() -> [f32; 2] {
    [504.0 + ICON_OFFSET[0], INV_BOTTOM + ICON_OFFSET[1]]
}

/// The atlas uv of `NPCHappiness` band `band` (`0..4`):
/// `value5.Frame(4, 1, frameX)` (`Main.cs:42889`) through `Utils.Frame`
/// (`Utils.cs:1381-1386`) — integer `width / 4` columns anchored at the
/// sheet's atlas rect, full height.
pub(crate) fn npc_happiness_uv(
    sheet: &tr_render::SheetRect,
    atlas_size: (u32, u32),
    band: usize,
) -> [f32; 4] {
    let fw = sheet.width / 4;
    let x0 = sheet.x + band as u32 * fw;
    let (aw, ah) = (atlas_size.0 as f32, atlas_size.1 as f32);
    [
        x0 as f32 / aw,
        sheet.y as f32 / ah,
        (x0 + fw) as f32 / aw,
        (sheet.y + sheet.height) as f32 / ah,
    ]
}

/// The shop block's happiness chrome (`Main.cs:42884-42894`): the "Shop"
/// label (`:42884`) + the savings pile (`:42885`) + the icon (`:42886-42891`)
/// + the percent (`:42892-42894`). The label and percent are tinted
/// `Color.White * (mouseTextColor / 255f)`; the icon is plain
/// `Color.White` (`:42891`). The border passes stay `Color.Black`
/// (`Utils.DrawBorderStringFourWay`, `Utils.cs:2625-2657`). `savings`
/// carries the coin machine + the player's four
/// banks + the `_customCurrencyForSavings` latch; `None` skips the pile
/// (the headless/no-player draws).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    price_adjustment: f32,
    pulse: UiPulse,
    savings: Option<(
        &mut crate::ui::coin_slot::CoinSlotState,
        &[&[crate::item::ItemSlot]; 4],
        i32,
    )>,
) {
    let tint = [pulse.text; 4];
    const FOUR_WAY: [[f32; 2]; 4] = [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]];
    // `:42884` — `Lang.inter[28]` at (504, invBottom).
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        504.0,
        INV_BOTTOM,
        1.0,
        &FOUR_WAY,
        tint,
        &crate::lang::inter(28),
    );
    // `:42885` — `ItemSlot.DrawSavings(Main.spriteBatch, 504f, invBottom)`:
    // the vertical arm (the default `horizontal: false`).
    if let Some((coin_slot, banks, currency)) = savings {
        crate::ui::savings::draw_savings(
            r,
            lookups,
            coin_slot,
            banks,
            504.0,
            INV_BOTTOM,
            false,
            pulse.text,
            currency,
        );
    }
    // `:42886-42891` — the NPCHappiness strip: `Frame(4, 1, band)`
    // (`Utils.cs:1381-1386`: integer `width/4` per frame), drawn at scale 1
    // with the frame-centre origin — the top-left is `anchor − size/2`.
    if let Some(sheet) = lookups.ui_npc_happiness {
        let fw = (sheet.width / 4) as f32;
        let fh = sheet.height as f32;
        let frame = icon_frame(price_adjustment) as usize;
        let uv = npc_happiness_uv(&sheet, lookups.atlas_size, frame);
        let [cx, cy] = icon_pos();
        r.push_ui_sprite([cx - fw * 0.5, cy - fh * 0.5], [fw, fh], uv, [1.0; 4]);
    }
    // `:42892-42894` — the P0 percent at the text offset.
    let [tx, ty] = text_pos();
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        tx,
        ty,
        1.0,
        &FOUR_WAY,
        tint,
        &price_percent_text(price_adjustment),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:42888` — the nested ternary's four bands, boundaries
    /// inclusive on the ≤ arms.
    #[test]
    fn the_icon_bands_match_the_ternary() {
        assert_eq!(icon_frame(0.75), 0);
        assert_eq!(icon_frame(0.82), 0, "≤0.82 is the love band");
        assert_eq!(icon_frame(0.83), 1);
        assert_eq!(icon_frame(0.89), 1);
        assert_eq!(icon_frame(1.0), 1, "≤1 stays band 1");
        assert_eq!(icon_frame(1.06), 2);
        assert_eq!(icon_frame(1.1), 2, "≤1.1 stays band 2");
        assert_eq!(icon_frame(1.12), 3);
        assert_eq!(icon_frame(1.5), 3, "the ceiling");
    }

    /// `ToString("P0")` — ×100, round, the active culture's percent
    /// pattern (`PercentPositivePattern`: 1 = `"n%"`, 0 = `"n %"`).
    #[test]
    fn the_percent_text_is_p0() {
        use tr_core::localization::GameCulture;
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        assert_eq!(price_percent_text(0.89), "89%");
        assert_eq!(price_percent_text(1.0), "100%");
        assert_eq!(price_percent_text(1.5), "150%");
        assert_eq!(price_percent_text(0.75), "75%");
        // The multiplier is cents-rounded upstream, so ×100 is integral
        // and the .NET midpoint convention (ToEven) never fires; the
        // port's `round` matches on every reachable value.
        assert_eq!(price_percent_text(1.06), "106%");
        // de-DE: `PercentPositivePattern == 0` ("n %").
        crate::lang::init(GameCulture::German);
        assert_eq!(price_percent_text(0.89), "89 %");
        crate::lang::init(GameCulture::English);
    }

    /// `Main.cs:2525-2531` + `:42890-42894` — the literal offsets off
    /// (504, invBottom=258).
    #[test]
    fn the_chrome_positions() {
        assert_eq!(text_pos(), [530.0, 356.0]);
        assert_eq!(icon_pos(), [516.0, 366.0]);
    }
}
