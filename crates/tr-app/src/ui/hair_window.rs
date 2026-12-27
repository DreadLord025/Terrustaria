//! The Stylist hair window — `Main.DrawHairWindow` (`Main.cs:44856-45293`):
//! the price arithmetic + coin text + savings position (W4-d122 final phase,
//! research/142 §caller-3) and, since A08-0013, the full draw pass
//! ([`draw_hair_window`]): the `HairStyleBack` panel, the paging arrows, the
//! DrawSavings pile, the Buy/Cancel labels, the three HSL rows and the 5x3
//! hair grid. The port now packs all 228 `Player_Hair_*` strips
//! (`assets::load_static_sheets`), the stylist list is
//! `crate::hair_window::stylist_hairstyles` and the stateful half (gate,
//! scroll, hover latches, clicks, slider drags, seed/recompose) is
//! `crate::hair_window::frame_tick`.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::coin_slot::CoinSlotState;
use super::savings::coins_split;
use super::{color, in_rect_strict, push_whole, savings, sliders, text, uistate};
use crate::assets;
use crate::lang;
use crate::player::Player;
use crate::render::entities::PlayerAssets;
use crate::render::player_layers::{hair_draw_offset, player_frame_uv};
use crate::shop::round_half_to_even;

/// `Main.DrawHairWindow`'s price (`Main.cs:44934-44948`): a hairstyle change
/// costs 100000 copper (10 gold, `:44935-44938`), a colour change 20000 (2
/// gold, `:44939-44942`); the Discount Card takes 20% off (`:44943-44946`,
/// `(int)(num11 * 0.8f)` truncation); then the happiness adjustment scales
/// and the result rounds to whole gold (`:44947-44948`,
/// `(int)Math.Round((float)(int)((float)num11 * PriceAdjustment) / 10000f) *
/// 10000` — the inner `(int)` truncates the scaled copper, the `/10000`
/// float-divides, `Math.Round` is banker's, the outer `*10000` restores
/// copper). `price_adjustment` is the TALK-OPEN latch
/// (`Player.currentShoppingSettings.PriceAdjustment`, g58's census — the
/// hair price reads the latch like the reforge/nurse, NOT a fresh mood).
pub(crate) fn hair_price(
    style_changed: bool,
    color_changed: bool,
    discount_available: bool,
    price_adjustment: f32,
) -> i64 {
    let mut num11: i64 = 0;
    if style_changed {
        num11 += 100000; // `:44937`
    }
    if color_changed {
        num11 += 20000; // `:44941`
    }
    if discount_available {
        num11 = (num11 as f32 * 0.8) as i64; // `:44945` — the (int) truncation
    }
    // `:44948`: the inner (int) truncates the adjusted copper, /10000f
    // float-divides, Math.Round bankers, *10000 restores copper.
    let scaled = (num11 as f32 * price_adjustment) as i32;
    (round_half_to_even(scaled as f32 / 10000.0) as i64) * 10000
}

/// `Main.DrawHairWindow`'s coin text (`Main.cs:44949-45001`): the price
/// split into platinum/gold/silver/copper (`CoinsSplit`), each non-zero
/// denomination appended as `"<count> <name> "` (`Lang.inter[15..18]`,
/// `:44981-44996`), then `Language.GetTextValue("GameUI.BuyWithValue", text2)`
/// (`:44997`); a zero price reads `GameUI.Buy` (`:44998-45001`). The price
/// is clamped at 0 first (`:44955-44961`).
pub(crate) fn hair_price_text(price: i64) -> String {
    let num11 = price.max(0);
    if num11 == 0 {
        return lang::text("GameUI.Buy");
    }
    let split = coins_split(num11); // [copper, silver, gold, platinum]
    let mut text2 = String::new();
    // The C# walks platinum → copper (`num12`/`num13`/`num14`/`num15`).
    for (idx, inter) in [(3usize, 15usize), (2, 16), (1, 17), (0, 18)] {
        if split[idx] > 0 {
            text2.push_str(&format!("{} {} ", split[idx], lang::inter(inter)));
        }
    }
    lang::text_args("GameUI.BuyWithValue", &[text2])
}

/// `Main.DrawHairWindow`'s savings-draw position (`Main.cs:44865-44866`,
/// `:45006-45011`): `int num = screenHeight / 2 + 60`, `int num2 =
/// screenWidth / 2 - TextureAssets.HairStyleBack.Width() / 2`, then
/// `int num19 = num2 + 18`, `int num20 = num + 156`, and
/// `DrawSavings(spriteBatch, num19, num20 - 70, horizontal: true)` gated on
/// `num11 > 0`. The C# integer divisions truncate toward zero (e.g. 901/2 =
/// 450), so the port converts to `i32` before dividing. Returns the `(x, y)`
/// the horizontal `draw_savings` call reads (research/142's caller-3 row).
pub(crate) fn hair_savings_pos(screen_w: f32, screen_h: f32, back_w: f32) -> (f32, f32) {
    let num = screen_h as i32 / 2 + 60; // `:44865`
    let num2 = screen_w as i32 / 2 - back_w as i32 / 2; // `:44866`
    let num19 = num2 + 18; // `:45006`
    let num20 = num + 156; // `:45007`
    (num19 as f32, (num20 - 70) as f32) // `:45011`
}

/// `Main.OurFavoriteColor = new Color(255, 231, 69)` (`Main.cs:892`): the
/// hover-highlight tint of the hair grid cells and the HSL rows.
const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// A08-0013 — the read-only snapshot `ui::draw_hud` needs for
/// [`draw_hair_window`] (it has no `&App`). Built at the `draw_hud` call
/// site in `app/frame/draw.rs`; the mutable half lives in
/// `crate::hair_window::frame_tick`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HairWindowDrawState {
    pub open: bool,
    pub hair_start: i32,
    pub h_bar: f32,
    pub s_bar: f32,
    pub l_bar: f32,
    pub buy_hover: bool,
    pub cancel_hover: bool,
    pub grab_slider: i32,
    pub old_hair_style: i32,
    pub old_hair_color: [u8; 3],
    pub discount_available: bool,
    pub price_adjustment: f32,
}

/// `Main.DrawHairWindow`'s draw (`Main.cs:44856-45293`, A08-0013): the
/// `HairStyleBack` panel, the RecLeft/RecRight paging arrows, the
/// price-gated `DrawSavings` pile, the Buy/Cancel labels (5-pass shadow,
/// Brown on hover, 0.9/1.1 scale), the three HSL rows (Hue/ColorBar/blips,
/// highlight, knob) and the 5x3 hair grid (selected `Inventory_Back14` /
/// `Inventory_Back8`, hovered `UI/PanelBorder` splice, head/eyes +
/// `PlayerHair[style]` preview). Pure draw: the hover latches, drags,
/// seeding/recompose and clicks are `crate::hair_window::frame_tick`'s.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_hair_window(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    world: &tr_core::world::World,
    player: Option<&Player>,
    player_assets: &PlayerAssets,
    screen: Vec2,
    mouse_text_color: u8,
    mouse: Vec2,
    coin_slot: &mut CoinSlotState,
    custom_currency: i32,
    st: &HairWindowDrawState,
) {
    if !st.open {
        return;
    }
    let Some(player) = player else {
        return;
    };
    let Some(back) = lookups.hair_style_back else {
        return;
    };
    let l = crate::hair_window::layout(screen, back.width as f32, back.height as f32);
    let dim = color::tint([200, 200, 200, 200]);

    // `:44872` — the HairStyleBack panel at (num2, num), tint (200,200,200,200).
    push_whole(r, lookups, &back, l.panel, dim);

    let avail = crate::hair_window::stylist_hairstyles(
        world.downed_plant_boss,
        world.downed_martians,
        world.downed_moon_lord,
    );
    let count = avail.len() as i32;

    // `:44910` / `:44924` — the paging arrows, drawn only while that side
    // has another page (`hairStart >= 1` / `hairStart + 15 < count`).
    if st.hair_start >= 1 {
        if let Some(sheet) = lookups.rec_left.as_ref() {
            push_whole(r, lookups, sheet, l.left_arrow, dim);
        }
    }
    if st.hair_start + 15 < count {
        if let Some(sheet) = lookups.rec_right.as_ref() {
            push_whole(r, lookups, sheet, l.right_arrow, dim);
        }
    }

    // `:44934-45001` — the price (`num11`, clamped >= 0 at `:44957-44961`),
    // the Buy label (coin split) and the Cancel label.
    let style_changed = player.hair != st.old_hair_style;
    let color_changed = player.hair_color != st.old_hair_color;
    let price = hair_price(
        style_changed,
        color_changed,
        st.discount_available,
        st.price_adjustment,
    )
    .max(0);
    let buy_text = hair_price_text(price);
    let cancel_text = lang::game_ui("Cancel");

    // `:45002-45003` — the pulsing label colour `(num17, num17/1.1,
    // num17/2, num17)` with `num17 = (mouseTextColor * 2 + 255) / 3`.
    let mtc = mouse_text_color as i32;
    let num17 = (mtc * 2 + 255) / 3;
    let label_color = [
        num17 as f32 / 255.0,
        ((num17 as f64 / 1.1) as i32) as f32 / 255.0,
        (num17 / 2) as f32 / 255.0,
        num17 as f32 / 255.0,
    ];

    // `:45009-45012` — `ItemSlot.DrawSavings(spriteBatch, num19, num20 - 70,
    // horizontal: true)` gated on `num11 > 0`.
    if price > 0 {
        let banks: [&[crate::item::ItemSlot]; 4] = [
            &player.banks[0],
            &player.banks[1],
            &player.banks[2],
            &player.banks[3],
        ];
        savings::draw_savings(
            r,
            lookups,
            coin_slot,
            &banks,
            l.buy_x,
            l.buy_y - 70.0,
            true,
            mtc as f32 / 255.0,
            custom_currency,
        );
    }

    // `:45013-45065` / `:45070-45122` — the Buy (grey at the free price,
    // `:45062`) and Cancel labels.
    let buy_color = if price != 0 {
        label_color
    } else {
        [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0]
    };
    draw_label(r, lookups, &buy_text, l.buy_x, l.buy_y, st.buy_hover, buy_color);
    draw_label(r, lookups, &cancel_text, l.cancel_x, l.buy_y, st.cancel_hover, label_color);

    // `:45144-45247` — the three HSL rows (hue at `hue_y`, sat +26, lum +52).
    draw_hsl_rows(r, lookups, &l, st, mouse);

    // `:45248-45292` — the 5x3 hair grid.
    draw_hair_grid(r, lookups, player, player_assets, &avail, &l, st, mouse);
}

/// One of the two labels (`Main.cs:45032-45065` / `:45089-45122`): origin
/// `MeasureString(text) * 0.5` centred on the label rect, scale 0.9 idle /
/// 1.1 hovered (`num18`), the four ±2 shadow passes (Black, Brown hovered)
/// then the colour pass. Each pass is `DrawString` with the origin applied
/// as `origin * scale`, so the top-left is `centre + offset - size * 0.5 *
/// scale`.
fn draw_label(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    label: &str,
    x: f32,
    y: f32,
    hovered: bool,
    main_color: [f32; 4],
) {
    let w = text::hud_text_width(r, lookups, label, 1.0);
    let h = text::ui_font_text_height(lookups, label, 1.0).unwrap_or(8.0);
    let scale = if hovered { 1.1 } else { 0.9 };
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let shadow = if hovered {
        [165.0 / 255.0, 42.0 / 255.0, 42.0 / 255.0, 1.0] // `Color.Brown` `:45042`
    } else {
        [0.0, 0.0, 0.0, 1.0] // `Color.Black`
    };
    let passes = [
        (-2.0f32, 0.0f32, shadow),
        (2.0, 0.0, shadow),
        (0.0, -2.0, shadow),
        (0.0, 2.0, shadow),
        (0.0, 0.0, main_color),
    ];
    for (dx, dy, c) in passes {
        text::hud_text(
            r,
            lookups,
            cx + dx - w * 0.5 * scale,
            cy + dy - h * 0.5 * scale,
            scale,
            c,
            label,
        );
    }
}

/// The three HSL rows (`Main.cs:45144-45247`): the Hue gradient + knob, the
/// saturation blip strip + knob, the luminosity blip strip + knob, each with
/// the `ColorHighlight` (`UI/Slider_Highlight`) hover/grab overlay in
/// `OurFavoriteColor`. The blips recompute `hslToRgb` per step (`k / 167`,
/// 168 blips: `k <= num25`).
fn draw_hsl_rows(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &crate::hair_window::HairLayout,
    st: &HairWindowDrawState,
    mouse: Vec2,
) {
    let x = l.slider_x;
    let hl = color::tint(OUR_FAVORITE_COLOR);
    let hue_uv = lookups.hud_uv(lookups.ui_hue.as_ref());
    let bar_uv = lookups.hud_uv(lookups.ui_color_bar.as_ref());
    let blip_uv = lookups.hud_uv(lookups.ui_color_blip.as_ref());
    let knob_uv = lookups.hud_uv(lookups.ui_color_slider.as_ref());
    let hl_uv = lookups.hud_uv(lookups.ui_slider_highlight.as_ref());
    let row_hit = |y: f32| {
        in_rect_strict(
            mouse,
            [
                x - 4.0,
                y - 4.0,
                sliders::BAR_W + 8.0,
                sliders::BAR_H + 8.0,
            ],
        )
    };
    let knob = |r: &mut SpriteRenderer, t: f32, y: f32| {
        if let Some(uv) = knob_uv {
            // `:45170`, `:45199`, `:45229`: `num4 + (Hue.Width() - 2) * t -
            // ColorSlider.Width() / 2`, `num3 - ColorSlider.Height() / 2 +
            // Hue.Height() / 2` with the integer halves 5, 12, 8.
            r.push_ui_sprite(
                [x + sliders::HUE_TRAVEL * t - 5.0, y - 12.0 + 8.0],
                [sliders::KNOB_W, sliders::KNOB_H],
                uv,
                [1.0; 4],
            );
        }
    };

    // Hue row (`:45164-45185`): Hue gradient, highlight, knob at hBar.
    let y = l.hue_y;
    if let Some(uv) = hue_uv {
        r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, [1.0; 4]);
    }
    if row_hit(y) || st.grab_slider == 1 {
        if let Some(uv) = hl_uv {
            r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, hl);
        }
    }
    knob(r, st.h_bar, y);

    // Saturation row (`:45186-45214`): ColorBar + 168 blips
    // hslToRgb(hBar, k/167, lBar), highlight, knob at sBar.
    let y = l.hue_y + 26.0;
    if let Some(uv) = bar_uv {
        r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, [1.0; 4]);
    }
    if let Some(uv) = blip_uv {
        for k in 0..=sliders::BLIPS {
            let s = k as f32 / sliders::BLIPS as f32;
            let c = color::hsl_to_rgb(st.h_bar as f64, s as f64, st.l_bar as f64, 255);
            r.push_ui_sprite(
                [x + k as f32 + 5.0, y + 4.0],
                [sliders::BLIP_W, sliders::BLIP_H],
                uv,
                color::tint(c),
            );
        }
    }
    if row_hit(y) || st.grab_slider == 2 {
        if let Some(uv) = hl_uv {
            r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, hl);
        }
    }
    knob(r, st.s_bar, y);

    // Luminosity row (`:45215-45247`): ColorBar + 168 blips
    // hslToRgb(hBar, sBar, l/167), highlight, knob at the 0.15-floored
    // `(lBar - 0.15) / (1 - 0.15)`.
    let y = l.hue_y + 52.0;
    if let Some(uv) = bar_uv {
        r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, [1.0; 4]);
    }
    if let Some(uv) = blip_uv {
        for k in 0..=sliders::BLIPS {
            let lum = k as f32 / sliders::BLIPS as f32;
            let c = color::hsl_to_rgb(st.h_bar as f64, st.s_bar as f64, lum as f64, 255);
            r.push_ui_sprite(
                [x + k as f32 + 5.0, y + 4.0],
                [sliders::BLIP_W, sliders::BLIP_H],
                uv,
                color::tint(c),
            );
        }
    }
    if row_hit(y) || st.grab_slider == 3 {
        if let Some(uv) = hl_uv {
            r.push_ui_sprite([x, y], [sliders::BAR_W, sliders::BAR_H], uv, hl);
        }
    }
    let knob_t = (st.l_bar - 0.15) / (1.0 - 0.15);
    knob(r, knob_t, y);
}

/// The 15 hair cells (`Main.cs:45248-45292`): `Inventory_Back14` for the
/// currently worn style and `Inventory_Back8` otherwise (tint
/// `(200,200,200,200)`), the `UI/PanelBorder` splice in `OurFavoriteColor`
/// on the strictly hovered cell, then the head/eye-whites/eyes/`PlayerHair`
/// preview: `Players[0, 0..2]` tinted `skinColor`/white/`eyeColor`, the
/// hair tinted `hairColor` at `(x, y) + GetHairDrawOffset(style, false) *
/// Directions` (the double `Directions` product of `:45282`).
#[allow(clippy::too_many_arguments)]
fn draw_hair_grid(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    player: &Player,
    player_assets: &PlayerAssets,
    avail: &[i32],
    l: &crate::hair_window::HairLayout,
    st: &HairWindowDrawState,
    mouse: Vec2,
) {
    let dim = color::tint([200, 200, 200, 200]);
    let hair_color = color::tint([
        player.hair_color[0],
        player.hair_color[1],
        player.hair_color[2],
        255,
    ]);
    let skin = color::tint([
        player.skin_color[0],
        player.skin_color[1],
        player.skin_color[2],
        255,
    ]);
    let eye = color::tint(player.eye_color);
    let dir = player.facing as f32;
    let grav = player.grav_dir;
    let sel_back = lookups.ui_back_sel;
    let idle_back = lookups.ui_back8;
    let border = lookups.ui_panel_border;
    let fav = color::tint(OUR_FAVORITE_COLOR);

    for m in 0..15 {
        let Ok(idx) = usize::try_from(st.hair_start + m) else {
            break;
        };
        let Some(&style) = avail.get(idx) else {
            break;
        };
        let cell = crate::hair_window::cell_rect(l, m);
        let back = if player.hair == style { sel_back } else { idle_back };
        if let Some(sheet) = back.as_ref() {
            push_whole(r, lookups, sheet, cell, dim);
        }
        if in_rect_strict(mouse, cell) {
            // `:45267-45268`: `UI/PanelBorder` spliced with
            // `val.Width() / 2 - 1` (= 13) corners, `OurFavoriteColor`.
            uistate::draw_spliced_panel(r, lookups, border, cell, 13.0, 13.0, 13.0, 13.0, fav);
        }
        // `:45276-45283` — the preview.
        let hair_tex = player_assets
            .hair_styles
            .get(style as usize)
            .and_then(|t| t.as_ref());
        let hair_w = hair_tex.map_or(40.0, |t| t.w);
        // `x = num30 + InventoryBack.Width()/2 - PlayerHair.Width()/2`
        // (integer halves 26 and 20), `y = num31 + 4`.
        let px = cell[0] + (52 / 2) as f32 - (hair_w as i32 / 2) as f32;
        let py = cell[1] + 4.0;
        let part = |r: &mut SpriteRenderer, tex: Option<&crate::render::BgTex>, c: [f32; 4]| {
            if let Some(tex) = tex {
                r.push_ui_sprite([px, py], [hair_w, 56.0], player_frame_uv(tex, 0), c);
            }
        };
        part(r, player_assets.head.as_ref(), skin);
        part(r, player_assets.eye_whites.as_ref(), [1.0; 4]);
        part(r, player_assets.eyes.as_ref(), eye);
        if let Some(tex) = hair_tex {
            // `:45282`: `GetHairDrawOffset(style, hatHair: false) *
            // player.Directions` — `GetHairDrawOffset` already carries one
            // `Directions` product (163: `(0, -2*gravDir)`, 164:
            // `(-2*direction, 0)`), the call site multiplies it again.
            let off = hair_draw_offset(style, false, dir, grav);
            r.push_ui_sprite(
                [px + off[0] * dir, py + off[1] * grav],
                [hair_w, 56.0],
                player_frame_uv(tex, 0),
                hair_color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The price ladder (`Main.cs:44934-44948`): style 10g, colour 2g, both
    /// 12g; the Discount Card ×0.8; the adjustment rounds to whole gold.
    #[test]
    fn the_hair_price_matches_the_csharp_ladder() {
        // No change → 0 (the "Buy" free button).
        assert_eq!(hair_price(false, false, false, 1.0), 0);
        // Style only → 100000 (10 gold); colour only → 20000 (2 gold).
        assert_eq!(hair_price(true, false, false, 1.0), 100000);
        assert_eq!(hair_price(false, true, false, 1.0), 20000);
        // Both → 120000 (12 gold).
        assert_eq!(hair_price(true, true, false, 1.0), 120000);
        // The Discount Card: 120000 * 0.8 = 96000 → rounds to 100000 (10g).
        assert_eq!(hair_price(true, true, true, 1.0), 100000);
        // Style + discount: 100000 * 0.8 = 80000 → 80000 (8g, exact).
        assert_eq!(hair_price(true, false, true, 1.0), 80000);
        // The happiness latch: 120000 * 1.5 = 180000 → 180000 (18g).
        assert_eq!(hair_price(true, true, false, 1.5), 180000);
        // A fractional adjustment rounds to whole gold: 100000 * 1.234 =
        // 123400 → /10000 = 12.34 → round 12 → 120000.
        assert_eq!(hair_price(true, false, false, 1.234), 120000);
        // Banker's rounding at the half-gold boundary: 100000 * 1.25 =
        // 125000 → 12.5 → round-half-to-even 12 → 120000 (not 130000).
        assert_eq!(hair_price(true, false, false, 1.25), 120000);
        // 100000 * 1.35 = 135000 → 13.5 → round-half-to-even 14 → 140000.
        assert_eq!(hair_price(true, false, false, 1.35), 140000);
    }

    /// The savings position (`Main.cs:44865-44866`, `:45006-45011`): at
    /// 1600x900 with a 300-wide HairStyleBack, num2 = 800 - 150 = 650, num19 =
    /// 668; num = 450 + 60 = 510, num20 = 666, the call y = 666 - 70 = 596.
    #[test]
    fn the_hair_savings_position_matches_the_call_site() {
        let (x, y) = hair_savings_pos(1600.0, 900.0, 300.0);
        assert_eq!((x, y), (668.0, 596.0));
        // The position rides the screen centre + the back width.
        let (x2, y2) = hair_savings_pos(1280.0, 720.0, 300.0);
        assert_eq!((x2, y2), (508.0, 506.0));
        // Odd screen/back sizes truncate like the C# `int / 2` (`Main.cs:
        // 44865-44866`): 901/2 = 450, 301/2 = 150, NOT 450.5/150.5.
        let (x3, y3) = hair_savings_pos(901.0, 901.0, 301.0);
        assert_eq!((x3, y3), ((450 - 150 + 18) as f32, (450 + 60 + 156 - 70) as f32));
        assert_eq!((x3, y3), (318.0, 596.0));
        let (x4, y4) = hair_savings_pos(1600.0, 900.0, 301.0);
        assert_eq!((x4, y4), (668.0, 596.0), "back width 301/2 = 150");
    }

    /// The coin text (`Main.cs:44949-45001`): the platinum-first
    /// denomination walk + the BuyWithValue/Buy keys. Needs the language
    /// manager (the process-global test lock + init, the chat.rs pattern).
    #[test]
    fn the_hair_price_text_walks_the_denominations() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // A zero price reads the free "Buy" button.
        assert_eq!(hair_price_text(0), "Buy");
        // 120000 = 12 gold → "Buy (12 gold )" (the C#'s trailing space).
        assert_eq!(hair_price_text(120000), "Buy (12 gold )");
        // 100000 = 10 gold.
        assert_eq!(hair_price_text(100000), "Buy (10 gold )");
        // 1234567 = 1 platinum + 23 gold + 45 silver + 67 copper.
        assert_eq!(
            hair_price_text(1234567),
            "Buy (1 platinum 23 gold 45 silver 67 copper )"
        );
        // 20000 = 2 gold (the colour-only price).
        assert_eq!(hair_price_text(20000), "Buy (2 gold )");
    }

    /// A08-0013 — the DrawHairWindow pass is wired: the stateful tick runs in
    /// the click cluster (layer 21, before the inventory handlers), the paint
    /// runs inside `draw_hud` (layer 21, before the cursor), the wheel arm
    /// routes the panel notches and the `draw_hud` call passes the snapshot.
    #[test]
    fn a08_0013_hair_window_draw_and_tick_are_wired() {
        let ui_src = include_str!("mod.rs");
        let start = ui_src.find("pub fn draw_hud(").expect("draw_hud");
        let end = ui_src[start..].find("fn hover_context(").expect("hover_context") + start;
        let hud = &ui_src[start..end];
        assert!(
            hud.contains("hair_window::draw_hair_window("),
            "draw_hud must paint the hair window"
        );
        let world_src = include_str!("../app/frame/world.rs");
        assert!(
            world_src.contains("crate::hair_window::frame_tick(self)"),
            "the click cluster must run the hair window tick"
        );
        let loop_src = include_str!("../app/loop.rs");
        assert!(
            loop_src.contains("crate::hair_window::wheel(self, step)"),
            "the wheel arm must route the panel notches to the hair window"
        );
        let draw_src = include_str!("../app/frame/draw.rs");
        assert!(
            draw_src.contains("ui::hair_window::HairWindowDrawState {"),
            "the draw_hud call must pass the hair window snapshot"
        );
    }
}
