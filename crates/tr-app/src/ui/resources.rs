//! Life / mana / breath resources (`ClassicPlayerResourcesDisplaySet`, `Main.cs:43406`).
//! Ported by Task 3 of the Whole-UI P1 plan.
//!
//! Faithful port of `ClassicPlayerResourcesDisplaySet.DrawLife` (lines 33-123) and
//! `DrawMana` (lines 125-180): the classic hearts anchored to the right edge, the
//! mana-star column, the breath bubbles above the player and the source-exact
//! "Life x/y" / "Mana" labels at y = 6.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::UiPulse;
use super::text::{hud_item_text, hud_text, hud_text_width};
use crate::assets;
use crate::player::{BREATH_MAX, Player, WIDTH as PLAYER_WIDTH};

/// `ClassicPlayerResourcesDisplaySet.UIDisplay_ManaPerStar` (line 10): one star per 20 mana.
const MANA_PER_STAR: i32 = 20;

/// Screen centre (the XNA `position` passed to `SpriteBatch.Draw`, whose origin is the
/// sprite centre) of heart `i` (1-based).
///
/// Mirrors lines 102-119: `500 + 26*(i-1) + num7 + UI_ScreenAnchorX + Heart.Width()/2`
/// and `32 + (Heart.Height() - Heart.Height()*num5)/2 + num8 + Heart.Height()/2`, with
/// `num7 = -260` / `num8 = +26` once `i > 10` and `UI_ScreenAnchorX = screenWidth-800`.
pub fn life_heart_center(
    i: usize,
    screen_w: f32,
    heart_w: f32,
    heart_h: f32,
    scale: f32,
) -> [f32; 2] {
    let wrap_x = if i > 10 { -260.0 } else { 0.0 };
    let wrap_y = if i > 10 { 26.0 } else { 0.0 };
    [
        500.0 + 26.0 * (i as f32 - 1.0) + wrap_x + (screen_w - 800.0) + heart_w / 2.0,
        32.0 + (heart_h - heart_h * scale) / 2.0 + wrap_y + heart_h / 2.0,
    ]
}

/// Screen centre of mana star `i` (1-based).
///
/// Mirrors line 178: `775 + UI_ScreenAnchorX` for x (origin `Mana.Width()/2`) and
/// `30 + Mana.Height()/2 + (Mana.Height() - Mana.Height()*num3)/2 + 28*(i-1)` for y.
/// The `Height()/2` term is INTEGER division in the C# (`(float)(30 + Height() / 2)`),
/// so it is truncated before the float maths; the rest stays in f32.
pub fn mana_star_center(
    i: usize,
    screen_w: f32,
    mana_w: f32,
    mana_h: f32,
    scale: f32,
) -> [f32; 2] {
    let _ = mana_w;
    [
        775.0 + (screen_w - 800.0),
        30.0 + (mana_h as i32 / 2) as f32
            + (mana_h - mana_h * scale) / 2.0
            + 28.0 * (i as f32 - 1.0),
    ]
}

/// Label origin (left-aligned) and value anchor (right-aligned, XNA origin =
/// `MeasureString(value).X`) for the life text at y = 6 (lines 60-65):
/// `500 + 13*num3 ∓ MeasureString("Life max/max").X*0.5 + (screenWidth-800)`.
pub fn life_text_positions(num3: usize, total_text_w: f32, screen_w: f32) -> ([f32; 2], [f32; 2]) {
    let cx = 500.0 + 13.0 * num3 as f32 + (screen_w - 800.0);
    (
        [cx - total_text_w * 0.5, 6.0],
        [cx + total_text_w * 0.5, 6.0],
    )
}

/// Number of mana stars: `statManaMax2 / UIDisplay_ManaPerStar` (line 143), clamped at 0.
pub fn mana_star_count(mana_max: i32) -> usize {
    (mana_max / MANA_PER_STAR).max(0) as usize
}

/// x of the "Mana" label (line 137-142): `800 - num + UI_ScreenAnchorX`, where `num`
/// is 50 unless `MeasureString("Mana").X >= 45` (then `num = (int)width + 5` — the
/// measured advance is truncated before the `+ 5`, `ClassicPlayerResourcesDisplaySet.cs:140`).
pub fn mana_label_x(label_w: f32, screen_w: f32) -> f32 {
    screen_w - (if label_w >= 45.0 { label_w.trunc() + 5.0 } else { 50.0 })
}

/// `Player.statMana` / `Player.statManaMax` (`Player.cs:1930-1932`); the classic
/// display reads them directly.
fn player_mana(p: &Player) -> (i32, i32) {
    (p.mana, p.mana_max)
}

/// `ClassicPlayerResourcesDisplaySet.Draw` (line 26): life, then mana.
///
/// `camera`/`zoom` are only used by the breath bubbles, which follow the player rather
/// than the fixed screen anchor. `inventory_open`/`options_open`/`fancy_ui` feed the
/// breath meter's anchor walk (`Main.cs:43422-43438`).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    player: Option<&Player>,
    camera: Vec2,
    zoom: f32,
    pulse: UiPulse,
    inventory_open: bool,
    options_open: bool,
    fancy_ui: bool,
) {
    let Some(p) = player else { return };
    // `ClassicPlayerResourcesDisplaySet.DrawLife`/`DrawMana` both early-return
    // on `localPlayer.ghost` (`:39-42`, `:131-133`); the breath/lava meters
    // keep their own per-meter ghost gates (`Main.cs:43440`/`:43476`). K10-16.
    // `ClassicPlayerResourcesDisplaySet.Draw` runs `DrawLife(); DrawMana();`
    // (`ClassicPlayerResourcesDisplaySet.cs:26-31`); the breath bubbles are a
    // separate pass drawn AFTER the resource set (`Main.cs:43179-43184`). Sprite
    // emission order is the port's z-order, so mana must precede breath. B534-2.
    draw_life(r, lookups, screen, p, pulse);
    draw_mana(r, lookups, screen, p, pulse);
    draw_breath(
        r, lookups, screen, p, camera, zoom, inventory_open, options_open, fancy_ui,
    );
}

/// `ClassicPlayerResourcesDisplaySet.TryToHover`'s hit result (`:184-205`):
/// the hovered resource bar whose `CommonResourceBarMethods.Draw*MouseOver`
/// prints `stat/max`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResourceHover {
    Life,
    Mana,
}

/// `ClassicPlayerResourcesDisplaySet.TryToHover` (`:184-205`): the heart row
/// hitbox (`X 500+anchor .. 500+num+anchor`, `Y 32 .. 32+Heart.Height()+num2`
/// with `num = 26*statLifeMax2/(int)UIDisplay_LifePerHeart`, overridden to
/// `num = 260, num2 = 26` when `statLifeMax2 > 200`) then the mana star box
/// (`X 762+anchor .. 786+anchor`, `Y 30 .. 30+28*statManaMax2/20`), both
/// strict on every edge. `anchor = screenWidth - 800` (`:28`).
///
/// Not wired: `ui/mod.rs`'s `DrawMouseOver` tail is outside this file's
/// ownership (F229 c2569 cross-file).
#[allow(dead_code)]
pub(crate) fn resource_hover_at(
    mouse: Vec2,
    screen_w: f32,
    p: &Player,
    heart_h: f32,
) -> Option<ResourceHover> {
    let anchor = screen_w - 800.0;
    // `int num = 26 * localPlayer.statLifeMax2 / (int)UIDisplay_LifePerHeart;`
    // (`:188`): `UIDisplay_LifePerHeart` is the last `DrawLife` layout value.
    let per_heart = life_heart_layout(p.max_hp, p.stat_life_max2).0 as i32;
    let mut num = if per_heart != 0 {
        26 * p.stat_life_max2 / per_heart
    } else {
        0
    };
    let mut num2 = 0;
    if p.stat_life_max2 > 200 {
        num = 260;
        num2 += 26;
    }
    // `:195`: `mouseScreen.X > 500 + anchor && < 500 + num + anchor &&
    // Y > 32f && Y < 32 + Heart.Height() + num2`.
    if mouse.x > 500.0 + anchor
        && mouse.x < 500.0 + num as f32 + anchor
        && mouse.y > 32.0
        && mouse.y < 32.0 + heart_h + num2 as f32
    {
        return Some(ResourceHover::Life);
    }
    // `:199-201`: `num = 24; num2 = 28 * statManaMax2 / UIDisplay_ManaPerStar;
    // X 762+anchor .. 762+num+anchor; Y 30 .. 30+num2`.
    let num = 24;
    let num2 = 28 * p.mana_max / MANA_PER_STAR;
    if mouse.x > 762.0 + anchor
        && mouse.x < 762.0 + num as f32 + anchor
        && mouse.y > 30.0
        && mouse.y < 30.0 + num2 as f32
    {
        return Some(ResourceHover::Mana);
    }
    None
}

/// `CommonResourceBarMethods.DrawLifeMouseOver` (`:11`) /
/// `DrawManaMouseOver` (`:23`): `statLife/statLifeMax2` or
/// `statMana/statManaMax2`. The port's `draw_mana` reads `(p.mana, p.mana_max)`
/// as `statMana/statManaMax2` (`player_mana`, `Player.cs:1930-1932`).
#[allow(dead_code)]
pub(crate) fn resource_hover_text(p: &Player, which: ResourceHover) -> String {
    match which {
        ResourceHover::Life => format!("{}/{}", p.hp, p.stat_life_max2),
        ResourceHover::Mana => format!("{}/{}", p.mana, p.mana_max),
    }
}

/// `CommonResourceBarMethods.DrawLifeMouseOver`/`DrawManaMouseOver`
/// (`CommonResourceBarMethods.cs:5-27`) via `Main.DrawMouseOver`'s
/// `ResourceSetsManager.TryToHoverOverResources()` (`Main.cs:44010-44013`):
/// under the `!Main.mouseText` gate it clears the cursor item icon
/// (`cursorItemIconEnabled = false`), prints the value through
/// `MouseTextHackZoom` and raises `Main.mouseText`. The caller must apply the
/// `!LocalPlayer.ghost && LocalPlayer.spectating < 0` gate
/// (`Main.cs:44010`) and fold the returned `true` into the port's mouse-text /
/// cursor-icon suppression bookkeeping.
///
/// Not wired: `ui/mod.rs`'s `DrawMouseOver` tail is outside this file's
/// ownership (F229 c2569 cross-file).
#[allow(dead_code)]
pub(crate) fn try_to_hover(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    screen: Vec2,
    player: &Player,
    pulse: UiPulse,
    mouse_text: bool,
) -> bool {
    // `if (!Main.mouseText)` (`CommonResourceBarMethods.cs:7`, `:19`).
    if mouse_text {
        return false;
    }
    let heart_h = lookups
        .ui_heart
        .as_ref()
        .map_or(22.0, |s| s.height as f32); // `TextureAssets.Heart.Height()`
    let Some(which) = resource_hover_at(mouse, screen.x, player, heart_h) else {
        return false;
    };
    let text = resource_hover_text(player, which);
    // `Main.instance.MouseTextHackZoom(text)` — the plain `MouseTextInner`
    // arm (no box), the same printer as `tooltip::draw_mouse_text`.
    crate::ui::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
    true
}

/// `ClassicPlayerResourcesDisplaySet.cs:44-48`: `num2 = (statLifeMax - 400) /
/// 5`, floored at 0 — the number of gold `Heart2` draws at the head of the
/// heart row (`:112-119`). Integer division truncates toward zero exactly
/// like the C#.
pub(crate) fn gold_heart_count(life_max: i32) -> i32 {
    ((life_max - 400) / 5).max(0)
}

/// `ClassicPlayerResourcesDisplaySet.DrawLife`'s heart layout (`:38-60`):
/// `UIDisplay_LifePerHeart` (starts at 20; the Life-Fruit gold row replaces
/// it with `statLifeMax / 20f`, then `statLifeMax2 - statLifeMax` divided by
/// the integer `num` is added — integer division, `:54-55`), the unclamped
/// heart count `(int)(statLifeMax2 / perHeart)` (the loop bound `:56-68`),
/// the text-centre count `num4` clamped at 10 (`:57-60`) and the gold
/// `Heart2` count `num2` (`:44-48`). Returns
/// `(life_per_heart, hearts, label_hearts, gold)`.
pub(crate) fn life_heart_layout(base_max: i32, eff_max: i32) -> (f32, i32, usize, i32) {
    let mut num = base_max / 20; // `:43`
    let num2 = gold_heart_count(base_max); // `:44-48`
    let mut per_heart = 20.0f32; // `UIDisplay_LifePerHeart` (`:38`)
    if num2 > 0 {
        num = base_max / (20 + num2 / 4); // `:51`
        per_heart = base_max as f32 / 20.0; // `:52`
    }
    let delta = eff_max - base_max; // `:54`
    if num > 0 {
        // `UIDisplay_LifePerHeart += num3 / num;` (`:55`) — int division.
        // The guard only keeps an impossible `statLifeMax < 20` from
        // dividing by zero (the C# would throw there).
        per_heart += (delta / num) as f32;
    }
    let hearts = (eff_max as f32 / per_heart) as i32; // `:56`
    let label_hearts = hearts.min(10) as usize; // `:57-60`
    (per_heart, hearts, label_hearts, num2)
}

/// `ClassicPlayerResourcesDisplaySet.DrawLife` (lines 33-123).
fn draw_life(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    p: &Player,
    pulse: UiPulse,
) {
    // `if (localPlayer.ghost) return;` (`ClassicPlayerResourcesDisplaySet.cs:39-42`).
    // K10-16.
    if p.ghost {
        return;
    }
    let Some(heart_rect) = lookups.ui_heart.as_ref() else {
        return;
    };
    let Some(heart_uv) = lookups.hud_uv(lookups.ui_heart.as_ref()) else {
        return;
    };
    // `TextureAssets.Heart2` (`ClassicPlayerResourcesDisplaySet.cs:112-119`):
    // the gold Life-Fruit heart. Vanilla draws it with the SAME source rect /
    // geometry as `Heart` (`:115`), so only the texture changes.
    let heart2_uv = lookups
        .hud_uv(lookups.ui_heart2.as_ref())
        .unwrap_or(heart_uv);
    let heart_w = heart_rect.width as f32;
    let heart_h = heart_rect.height as f32;
    // `new Color(Main.mouseTextColor, ..., Main.mouseTextColor)` (line 37).
    let t = pulse.text;
    let color = [t, t, t, t];

    // `statLifeMax` is the base `p.max_hp`; `statLifeMax2` is the effective
    // cap `p.stat_life_max2` (ResetEffects rebases it to `max_hp` and the
    // Lifeforce buff adds `stat_life_max/5/20*20`, `Player.cs:10275`).
    // `ClassicPlayerResourcesDisplaySet.cs:43-60`:
    let base_max = p.max_hp;
    let eff_max = p.stat_life_max2;
    let (life_per_heart, hearts, num3, mut num2) = life_heart_layout(base_max, eff_max);

    // Lines 60-66: the text is measured as "Life <max>/<max>" regardless of
    // current hp and prints `statLife/statLifeMax2` (`:61-66`).
    let label = crate::lang::inter(0); // `Lang.inter[0]` — "Life"
    let value = format!("{}/{}", p.hp, eff_max);
    let measured = format!("{label} {eff_max}/{eff_max}");
    let total_text_w = hud_text_width(r, lookups, &measured, 1.0);
    let (label_pos, value_pos) = life_text_positions(num3, total_text_w, screen.x);
    hud_text(
        r,
        lookups,
        label_pos[0],
        label_pos[1],
        1.0,
        color,
        &label,
    );
    let value_w = hud_text_width(r, lookups, &value, 1.0);
    hud_text(
        r,
        lookups,
        value_pos[0] - value_w,
        value_pos[1],
        1.0,
        color,
        &value,
    );

    // Lines 67-122.
    for i in 1..=hearts {
        let mut num4 = 255i32;
        let mut num5 = 1.0f32;
        let mut flag = false;
        let threshold = i as f32 * life_per_heart;
        if p.hp as f32 >= threshold {
            if p.hp as f32 == threshold {
                flag = true;
            }
        } else {
            let num6 = (p.hp as f32 - (i - 1) as f32 * life_per_heart) / life_per_heart;
            num4 = (30.0 + 225.0 * num6) as i32;
            if num4 < 30 {
                num4 = 30;
            }
            num5 = num6 / 4.0 + 0.75;
            if num5 < 0.75 {
                num5 = 0.75;
            }
            if num6 > 0.0 {
                flag = true;
            }
        }
        if flag {
            // `num5 += Main.cursorScale - 1f` (line 100).
            num5 += pulse.cursor_scale - 1.0;
        }
        let center = life_heart_center(i as usize, screen.x, heart_w, heart_h, num5);
        let size = [heart_w * num5, heart_h * num5];
        let pos = [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0];
        let t = num4 as f32 / 255.0;
        // `int a = (int)((double)num4 * 0.9)` (line 109): the C# truncates the
        // scaled grey to a byte. Keep that exact byte instead of the float
        // `t * 0.9` (the renderer rounds, so full 255 would store 230, not 229).
        let a = (num4 as f64 * 0.9) as i32;
        // `if (num2 > 0) { num2--; Draw(Heart2) } else Draw(Heart)`
        // (`:112-119`): the first `num2` hearts are the gold Life-Fruit
        // hearts, the remainder the red base hearts.
        let uv = if num2 > 0 {
            num2 -= 1;
            heart2_uv
        } else {
            heart_uv
        };
        r.push_ui_sprite(pos, size, uv, [t, t, t, a as f32 / 255.0]);
    }
}

/// `Main.DrawInterface_Resources_Breath`'s per-bubble visual
/// (`Main.cs:43446-43465`): a full bubble (value >= i*per) is grey 255 /
/// scale 1; a partial one ramps `num4 = (value - (i-1)*per)/per`, grey
/// `(int)(30 + 225*num4)` floored at 30, scale `num4/4 + 0.75` floored at
/// 0.75. `i` is 1-based. Shared by the breath bubbles (per 20) and the lava
/// flames (per `lavaMax/10`).
pub fn breath_bubble_visual(value: i32, i: i32, per: i32) -> (i32, f32) {
    if value >= i * per {
        return (255, 1.0);
    }
    let num4 = (value - (i - 1) * per) as f32 / per as f32;
    let grey = ((30.0 + 225.0 * num4) as i32).max(30);
    let scale = (num4 / 4.0 + 0.75).max(0.75);
    (grey, scale)
}

/// `Main.DrawInterface_Resources_Breath`'s anchor walk (`Main.cs:43421-43438`):
/// `player.Top + (0, gfxOffY)`, the open-inventory drop (`height - 20` when
/// `screenHeight < 1000`), the world→screen zoom transform, the `-100` lift
/// when the inventory is closed (or the screen is tall), then the
/// options/fancy-UI re-anchor. Returns the screen-space anchor the bubble
/// row hangs from. `UIScale`'s `/ Main.UIScale` (`:43431`) cancels the
/// `UIScaleMatrix` batch the C# draws in — the port's whole HUD is unscaled
/// (the S1-H-3 deviation, ANALYSIS "UI scale"), so the anchor stays raw.
pub fn breath_meter_anchor(
    p: &Player,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    inventory_open: bool,
    options_open: bool,
    fancy_ui: bool,
) -> Vec2 {
    let mut v = Vec2::new(p.x + PLAYER_WIDTH * 0.5, p.y + p.gfx_off_y);
    if inventory_open && screen.y < 1000.0 {
        v.y += p.height - 20.0;
    }
    v = (v - camera) * zoom + screen * 0.5;
    if !inventory_open || screen.y >= 1000.0 {
        v.y -= 100.0;
    }
    if options_open || fancy_ui {
        v = Vec2::new(screen.x * 0.5, screen.y * 0.5 + 236.0);
        if fancy_ui {
            v.y = screen.y - 64.0;
        }
    }
    v
}

/// `Main.DrawInterface_Resources_Breath` (`Main.cs:43406-43513`): the breath
/// bubbles above the player's head while submerged, and the lava flames
/// while the lava budget drains. The dead player draws nothing (`:43409`);
/// the `flag` suppression (`:43413-43420`) hides the bubbles while the lava
/// budget is below max AND (in lava OR breath full); the ghost gate
/// (`:43440`/`:43476`) rides the hardcore-ghost lane's `Player.ghost`.
fn draw_breath(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    p: &Player,
    camera: Vec2,
    zoom: f32,
    inventory_open: bool,
    options_open: bool,
    fancy_ui: bool,
) {
    // `:43409-43412`: the dead early-return.
    if p.dead {
        return;
    }
    // `:43413-43420`: the lava-suppression flag.
    let lava_draining = p.lava_time < p.lava_max;
    let flag = lava_draining && (p.lava_wet || p.breath == BREATH_MAX);
    let anchor = breath_meter_anchor(
        p, camera, zoom, screen, inventory_open, options_open, fancy_ui,
    );
    // `:43440-43475`: the breath bubbles — `breath < breathMax && !ghost &&
    // !flag`, one per 20 breath, the `i > 10` wrap (`-260 x, +26 y`).
    if p.breath < BREATH_MAX && !p.ghost && !flag {
        if let Some(bubble) = lookups.hud_uv(lookups.ui_bubble.as_ref()) {
            let (bw, bh) = sheet_size(lookups.ui_bubble.as_ref());
            let per = 20;
            let count = BREATH_MAX / per;
            for i in 1..=count {
                let (grey, scale) = breath_bubble_visual(p.breath, i, per);
                let (wrap_x, wrap_y) = if i > 10 { (-260.0, 26.0) } else { (0.0, 0.0) };
                let x = anchor.x + 26.0 * (i - 1) as f32 + wrap_x - 125.0;
                let y = anchor.y + 32.0 + (bh - bh * scale) * 0.5 + wrap_y;
                let t = grey as f32 / 255.0;
                // `Color(num2, num2, num2, num2)` (`:43473`) — alpha rides grey.
                r.push_ui_sprite([x, y], [bw * scale, bh * scale], bubble, [t, t, t, t]);
            }
        }
    }
    // `:43476-43512`: the lava flames — `(lavaTime < lavaMax && !ghost) & flag`.
    if !((lava_draining && !p.ghost) & flag) {
        return;
    }
    let Some(flame) = lookups.hud_uv(lookups.ui_flame.as_ref()) else {
        return;
    };
    let (fw, fh) = sheet_size(lookups.ui_flame.as_ref());
    // `num7 = lavaMax / 10` (`:43480`); the gate above guarantees lavaMax > 0.
    let per = p.lava_max / 10;
    if per <= 0 {
        return;
    }
    let count = p.lava_max / per;
    for j in 1..=count {
        let (grey, scale) = breath_bubble_visual(p.lava_time, j, per);
        let (wrap_x, wrap_y) = if j > 10 { (-260.0, 26.0) } else { (0.0, 0.0) };
        let x = anchor.x + 26.0 * (j - 1) as f32 + wrap_x - 125.0;
        let y = anchor.y + 32.0 + (fh - fh * scale) * 0.5 + wrap_y;
        let t = grey as f32 / 255.0;
        // The C# source rect is `Rectangle(0, 0, Bubble.Width(), Bubble.Height())`
        // (`:43511`) — Flame and Bubble are both 22x22, so the whole flame sheet.
        r.push_ui_sprite([x, y], [fw * scale, fh * scale], flame, [t, t, t, t]);
    }
}

/// The native pixel size of a HUD sheet (0x0 when absent).
fn sheet_size(rect: Option<&tr_render::SheetRect>) -> (f32, f32) {
    rect.map_or((0.0, 0.0), |s| (s.width as f32, s.height as f32))
}

/// `ClassicPlayerResourcesDisplaySet.DrawMana` (lines 125-180).
fn draw_mana(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    p: &Player,
    pulse: UiPulse,
) {
    // `if (localPlayer.ghost || localPlayer.statManaMax2 <= 0) return;`
    // (`ClassicPlayerResourcesDisplaySet.cs:131-133`). K10-16.
    if p.ghost {
        return;
    }
    let (mana, mana_max) = player_mana(p);
    if mana_max <= 0 {
        return;
    }
    let Some(mana_rect) = lookups.ui_mana.as_ref() else {
        return;
    };
    let Some(mana_uv) = lookups.hud_uv(lookups.ui_mana.as_ref()) else {
        return;
    };
    let mana_w = mana_rect.width as f32;
    let mana_h = mana_rect.height as f32;
    // `new Color(Main.mouseTextColor, ...)` (line 129).
    let t = pulse.text;
    let color = [t, t, t, t];

    // Lines 136-142.
    let label = crate::lang::inter(2); // `Lang.inter[2]` — "Mana"
    let label_w = hud_text_width(r, lookups, &label, 1.0);
    hud_text(r, lookups, mana_label_x(label_w, screen.x), 6.0, 1.0, color, &label);

    // Lines 143-179.
    let stars = mana_star_count(mana_max);
    for i in 1..=stars {
        let mut num2 = 255i32;
        let mut num3 = 1.0f32;
        let mut flag = false;
        if mana >= i as i32 * MANA_PER_STAR {
            if mana == i as i32 * MANA_PER_STAR {
                flag = true;
            }
        } else {
            let num4 = (mana - (i as i32 - 1) * MANA_PER_STAR) as f32 / MANA_PER_STAR as f32;
            num2 = (30.0 + 225.0 * num4) as i32;
            if num2 < 30 {
                num2 = 30;
            }
            num3 = num4 / 4.0 + 0.75;
            if num3 < 0.75 {
                num3 = 0.75;
            }
            if num4 > 0.0 {
                flag = true;
            }
        }
        if flag {
            // `num3 += Main.cursorScale - 1f` (line 176).
            num3 += pulse.cursor_scale - 1.0;
        }
        let center = mana_star_center(i, screen.x, mana_w, mana_h, num3);
        let size = [mana_w * num3, mana_h * num3];
        let pos = [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0];
        let t = num2 as f32 / 255.0;
        // `new Color(num2, num2, num2, (int)((double)num2 * 0.9))` (`:178`).
        let a = (num2 as f64 * 0.9) as i32;
        r.push_ui_sprite(pos, size, mana_uv, [t, t, t, a as f32 / 255.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_start_at_screen_width_minus_300() {
        assert_eq!(
            life_heart_center(1, 1600.0, 22.0, 22.0, 1.0),
            [1600.0 - 300.0 + 11.0, 32.0 + 11.0]
        );
    }
    #[test]
    fn hearts_wrap_after_ten() {
        let a = life_heart_center(10, 1600.0, 22.0, 22.0, 1.0);
        let b = life_heart_center(11, 1600.0, 22.0, 22.0, 1.0);
        assert_eq!([b[0] - a[0], b[1] - a[1]], [-260.0 + 26.0, 26.0]);
    }
    #[test]
    fn mana_stars_sit_at_screen_width_minus_25() {
        assert_eq!(mana_star_center(1, 1600.0, 22.0, 22.0, 1.0)[0], 1575.0);
        assert_eq!(
            mana_star_center(2, 1600.0, 22.0, 22.0, 1.0)[1]
                - mana_star_center(1, 1600.0, 22.0, 22.0, 1.0)[1],
            28.0
        );
    }
    #[test]
    fn mana_label_uses_fifty_or_width_plus_five() {
        assert_eq!(mana_label_x(30.0, 1600.0), 1550.0);
        assert_eq!(mana_label_x(60.0, 1600.0), 1535.0);
    }
    #[test]
    fn mana_with_zero_max_draws_no_stars() {
        assert_eq!(mana_star_count(0), 0);
        assert_eq!(mana_star_count(-10), 0);
        assert_eq!(mana_star_count(40), 2);
    }

    /// K10-5 (`ClassicPlayerResourcesDisplaySet.cs:44-48`): 400 HP is the
    /// red-heart ceiling; every 5 HP of Life Fruit above it adds one gold
    /// `Heart2` draw, and a base character gets none.
    #[test]
    fn life_fruit_adds_gold_heart2_draws() {
        assert_eq!(gold_heart_count(100), 0);
        assert_eq!(gold_heart_count(400), 0, "the base max");
        assert_eq!(gold_heart_count(405), 1);
        assert_eq!(gold_heart_count(420), 4);
        assert_eq!(gold_heart_count(500), 20, "500 HP = a full gold row");
        assert_eq!(
            gold_heart_count(600),
            40,
            "600 HP leaves 20 gold available after the 20 drawn hearts"
        );
    }

    /// c2570 (`ClassicPlayerResourcesDisplaySet.cs:43-66`): `statLifeMax2`
    /// (the effective cap, Lifeforce-buffed in `p.stat_life_max2`,
    /// `Player.cs:10275`) drives the per-heart HP, the heart count and the
    /// "Life x/max" text, while the gold `Heart2` row still keys on the base
    /// `statLifeMax`.
    #[test]
    fn lifeforce_raises_the_effective_max_and_per_heart() {
        // Plain 100 HP: num = 5, perHeart 20, 5 hearts.
        assert_eq!(life_heart_layout(100, 100), (20.0, 5, 5, 0));
        // Lifeforce 20% (`100/5/20*20 = 20`): delta 20, num = 5 ->
        // perHeart 20 + 20/5 = 24, 120/24 = 5 hearts, text 120/120.
        assert_eq!(life_heart_layout(100, 120), (24.0, 5, 5, 0));
        // The delta term is the C# integer division `num3 / num` (`:55`):
        // 33 / 5 = 6 (not 6.6) -> perHeart 26, 133 / 26 = 5.
        assert_eq!(life_heart_layout(100, 133), (26.0, 5, 5, 0));
        // 500 HP (400 base + 100 Life Fruit, num2 = 20): num = 500/25 = 20,
        // perHeart 25, 20 hearts; the text count clamps to 10 (`:57-60`).
        assert_eq!(life_heart_layout(500, 500), (25.0, 20, 10, 20));
        // The same with Lifeforce 20% (`500/5/20*20 = 100`): delta 100 / 20
        // = 5 -> perHeart 30, 600 / 30 = 20 hearts, text 600/600.
        assert_eq!(life_heart_layout(500, 600), (30.0, 20, 10, 20));
    }
}

/// `Main.DrawInterface_Resources_Buffs`'s slot layout (`Main.cs:43215-43224`):
/// 11 icons per row, 38 px pitch, the rows 50 px apart from the 76 px first
/// row — the occupied slots pack (the empty ones never advance the count).
pub fn buff_slot_pos(num3: usize) -> [f32; 2] {
    let mut x = 32.0 + num3 as f32 * 38.0;
    let mut y = 76.0;
    let mut num5 = num3 as i32;
    while num5 >= 11 {
        num5 -= 11;
        x = 32.0 + num5 as f32 * 38.0;
        y += 50.0;
    }
    [x, y]
}

/// `Lang.LocalizedDuration` (`Lang.cs:1158-1207`) with the call's
/// `(abbreviated: true, showAllAvailableUnits: false)`: the biggest unit
/// wins and the running remainder ceilings into it (`time > 1 day` →
/// `days + 1`). The `Misc.Short*` keys ride the localized json.
pub(crate) fn localized_duration(seconds: i32) -> String {
    localized_duration_full(seconds, true)
}

/// `Lang.LocalizedDuration` (`Lang.cs:1158-1207`) with
/// `showAllAvailableUnits: false` and the culture-driven abbreviation
/// (`:1161`: `abbreviated |= !English.IsActive`) — the map's death-marker
/// hover calls it `(abbreviated: false, showAllAvailableUnits: false)`
/// (`Main.cs:55986`), so English reads "2 days" and every other culture
/// the `Misc.Short*` keys. The ceil-into-the-biggest-unit rule is shared
/// with [`localized_duration`].
pub(crate) fn localized_duration_full(seconds: i32, abbreviated: bool) -> String {
    localized_duration_full_frac(seconds as i64, false, abbreviated)
}

/// `Lang.LocalizedDuration` on the full `TimeSpan`: C# compares the whole
/// `TimeSpan` (including fractional seconds) against `FromDays/Hours/
/// Minutes(1.0)` (`Lang.cs:1198`/`:1223`/`:1248`), so `subsec` carries the
/// sub-second remainder the whole-second count drops.
pub(crate) fn localized_duration_full_frac(secs: i64, subsec: bool, abbreviated: bool) -> String {
    let abbreviated =
        abbreviated || crate::lang::active_culture() != tr_core::localization::GameCulture::English;
    let unit = |n: i64, short: &str, one: &str, many: &str| {
        if abbreviated {
            format!("{n} {}", crate::lang::text(short))
        } else if n == 1 {
            format!("{n} {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let t = secs;
    let over = |unit_secs: i64| t > unit_secs || (t == unit_secs && subsec);
    if t / 86400 > 0 {
        let n = if over(86400) { t / 86400 + 1 } else { t / 86400 };
        return unit(n, "Misc.ShortDays", "day", "days");
    }
    if t / 3600 > 0 {
        let n = if over(3600) { t / 3600 + 1 } else { t / 3600 };
        return unit(n, "Misc.ShortHours", "hour", "hours");
    }
    if t / 60 > 0 {
        let n = if over(60) { t / 60 + 1 } else { t / 60 };
        return unit(n, "Misc.ShortMinutes", "minute", "minutes");
    }
    unit(t, "Misc.ShortSeconds", "second", "seconds")
}

/// `Main.TryGetBuffTime` (`Main.cs:43290-43305`): the duration-text gate —
/// the vanity/light pets and `Main.buffNoTimeDisplay` hide it, the honey-48
/// wet gate, the expert wet-46 gate, and the vampire seed's sub-10 gates for
/// 23/24/32. Returns the tick count.
pub(crate) fn try_get_buff_time(p: &Player, slot: usize, vampire_seed: bool) -> Option<i32> {
    let b = p.buffs.buff_type[slot];
    if crate::buffs::is_vanity_pet(b)
        || crate::buffs::is_light_pet(b)
        || crate::buffs::is_no_time_display(b)
        || (p.honey_wet && b == 48)
        || (p.wet && p.buffs.expert_mode && b == 46)
    {
        return None;
    }
    let t = p.buffs.buff_time[slot];
    if vampire_seed && t < 10 && (b == 24 || b == 23 || b == 32) {
        return None;
    }
    Some(t)
}

/// `BuffID.Sets.BuffTextHandlers` (`BuffID.cs:54-168`): the 28 buff ids whose
/// icon text is a live projectile counter instead of the duration. Every entry
/// is a `CachedProjectileCounterBuffTextHandler(projectiles...)`
/// (`DataStructures/CachedProjectileCounterBuffTextHandler.cs:3-30`), which
/// sums the local player's `ownedProjectileCounts` over the listed types.
const BUFF_TEXT_HANDLERS: [(i32, &[i32]); 28] = [
    (64, &[266]),
    (125, &[373]),
    (49, &[191, 192, 193, 194]),
    (83, &[317]),
    (126, &[375]),
    (134, &[387]),
    (133, &[390, 391, 392]),
    (135, &[393, 394, 395]),
    (139, &[407]),
    (140, &[423]),
    (161, &[533]),
    (182, &[613]),
    (188, &[626]),
    (213, &[755]),
    (214, &[758]),
    (216, &[759]),
    (263, &[831]),
    (271, &[864]),
    (322, &[946]),
    (325, &[951]),
    (335, &[970]),
    (355, &[1022]),
    (385, &[1093]),
    (386, &[1094]),
    (389, &[1112]),
    (390, &[1113]),
    (393, &[1118]),
    (394, &[1119]),
];

/// `CachedProjectileCounterBuffTextHandler.HandleBuffText`
/// (`DataStructures/CachedProjectileCounterBuffTextHandler.cs:12-30`): the
/// summed `ownedProjectileCounts` of the handler's types as `"xN"`, or `None`
/// when the sum is zero (the caller then falls back to the duration).
pub(crate) fn buff_text(p: &Player, slot: usize) -> Option<String> {
    let b = p.buffs.buff_type[slot];
    let (_, kinds) = BUFF_TEXT_HANDLERS.iter().find(|(id, _)| *id == b)?;
    let n: i32 = kinds
        .iter()
        .map(|t| p.owned_projectile_counts[*t as usize])
        .sum();
    (n > 0).then(|| format!("x{n}"))
}

/// `Main.GetBuffTooltip` (`Main.cs:43254-43289`): the buff description with
/// its per-buff overrides. The three WellFed tiers swap to their `_Expert`
/// rows under `Main.expertMode`. The `ManaSickness` (94) arm appends
/// `(int)(manaSickReduction * 100f) + 1` percent (`:43282`) and `ManaHeat`
/// (396) appends `(int)(Math.Ceiling(manaHeat * 100f) - 100.0)` percent
/// (`:43285`) — both fields now exist on the port's Player (i19/i52), so
/// the S1-E-6 documented drops are closed (W4-c26 + the W4-f12 final
/// census, composed here). The 94 arm's `DebugOptions.ManaPotionDelay`
/// early-return (`:43278-43281`) is constants-off
/// (`Testing/DebugOptions.cs:28`, static ctor `:86` false — the same
/// ruling as `buff_effects_potions_sets.rs:108`), so the plain arm always
/// runs.
pub(crate) fn buff_tooltip(p: &Player, buff: i32) -> String {
    let expert = p.buffs.expert_mode;
    let text = match buff {
        26 if expert => crate::lang::text("BuffDescription.WellFed_Expert"),
        206 if expert => crate::lang::text("BuffDescription.WellFed2_Expert"),
        207 if expert => crate::lang::text("BuffDescription.WellFed3_Expert"),
        _ => crate::lang::buff_description(buff),
    };
    match buff {
        // `:43282` — the C# string-concats the int then a literal "%"; the
        // truncating cast is `as i32`, the `+ 1` rides AFTER it.
        94 => format!("{text}{}%", (p.mana_sick_reduction * 100.0) as i32 + 1),
        // `:43285` — `manaHeat * 100f` multiplies in f32, `Math.Ceiling`
        // promotes the product to double, minus the double 100.0, then the
        // `(int)` truncation (the ceil of an integral double is exact).
        // `manaHeat` resets to 1 every tick (`Player.cs:18593`), so the
        // resting suffix is "0%".
        396 => format!(
            "{text}{}%",
            ((p.mana_heat * 100.0f32) as f64).ceil() as i32 - 100
        ),
        _ => text,
    }
}

/// `MouseText_DrawBuffTooltip`'s banner list (`Main.cs:21360-21388`): when the
/// hovered buff is the Monster Banner (147), `Main.bannerMouseOver` is set and
/// every banner type the player owns prints its NPC name under the tooltip.
/// `HasNPCBannerBuff` is the port's `SceneMetrics::npc_banner_buff` scan
/// (`Player.cs:44197`) — the `NPCtoBanner` index space, the same space the
/// scan's -21-shifted decode writes (`SceneMetrics.cs:424-440`) — and
/// `BannerSystem.BannerToNPC` is `tr_core::bestiary::banner_to_npc`.
pub(crate) fn banner_hover_names(npc_banner_buff: &[bool]) -> Vec<String> {
    let mut out = Vec::new();
    for (banner, owned) in npc_banner_buff.iter().enumerate() {
        if !owned {
            continue;
        }
        let npc = tr_core::bestiary::banner_to_npc(banner as i32);
        if npc != 0 {
            out.push(crate::lang::npc_name(npc));
        }
    }
    out
}

/// `MouseTextInner`'s rarity colour table (`Main.cs:20538-20609`) — the
/// `MouseTextHackZoom` flavour the buff hover passes its `rare` through. It
/// matches the item-name table (`tooltip::item_name_color_dyn`) except for `-10`,
/// the melee-buff green `(65, 255, 110)` (`:20550-20553`), which the item
/// table never uses.
fn mouse_text_color(rare: i32) -> [f32; 4] {
    match rare {
        -10 => [65.0 / 255.0, 255.0 / 255.0, 110.0 / 255.0, 1.0],
        // `-13` (master) and `-12` (disco) read the `TooltipWorld` master/disco
        // state (`Main.cs:20538-20545`); the buff hover carries no live world,
        // so it sees the `Main.Initialize` stock.
        _ => crate::ui::tooltip::item_name_color_dyn(
            rare,
            0,
            &crate::ui::tooltip_lines2::TooltipWorld::STOCK,
        ),
    }
}

/// `MouseTextInner`'s plain-text origin before clamping (`Main.cs:20482-20497`):
/// `mouse + 14`, `ThickMouse` `+6/+6`, carried item `+34` X. The C# `X`/`Y` are
/// ints (`mouseX + 14`), so the integer mouse pixel is used.
fn buff_mouse_text_origin(mouse: Vec2, thick_mouse: bool, holding_item: bool) -> (f32, f32) {
    let mut x = mouse.x as i32 + 14;
    let mut y = mouse.y as i32 + 14;
    if thick_mouse {
        x += 6;
        y += 6;
    }
    if holding_item {
        x += 34;
    }
    (x as f32, y as f32)
}

/// The `MouseText_DrawBuffTooltip` (`Main.cs:21763-21827`) + `MouseTextInner`
/// tail geometry for a buff hover: the 24/4-clamped tooltip/banner origin
/// (`num = 220`, `num2 = 72`), the pre-clamp-Y column count (`num5`), the
/// ellipsis banner ordinal (`num3`) and the 40-clamped name origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BuffTooltipLayout {
    /// `X` after the `:21820-21823` clamp (tooltip + banners origin).
    pub x: f32,
    /// `Y` after the `:21824-21827` clamp.
    pub y: f32,
    /// `num5 = (int)(screenHeight - Y - 24 - 72) / 20`, floored at 1 — read
    /// from the PRE-clamp `Y` (`:21774-21778`).
    pub rows_per_column: usize,
    /// `num3`: the 1-based banner ordinal that overflows the screen and is
    /// drawn as `UI.Ellipsis` (`:21801`, `:21874-21878`).
    pub ellipsis_at: Option<usize>,
    /// `X` after `MouseTextInner`'s 40 px clamp (`:20527-20530`), applied to
    /// the already tooltip-clamped `X`.
    pub name_x: f32,
    /// `Y` after `MouseTextInner`'s 40 px clamp (`:20531-20534`).
    pub name_y: f32,
}

/// `MouseText_DrawBuffTooltip`'s full layout (`Main.cs:21763-21827`) plus the
/// `MouseTextInner` name clamp (`:20514-20535`). `name_size` is
/// `MeasureString(buffName)` (`mouseTextSize`), `desc_size` is
/// `MeasureString(buffTooltip)` (`vector`), `banner_sizes` the measured owned
/// banner names in `HasNPCBannerBuff` order (only non-empty under
/// `bannerMouseOver`, i.e. the Monster Banner 147).
pub(crate) fn buff_tooltip_layout(
    mouse: Vec2,
    name_size: (f32, f32),
    desc_size: (f32, f32),
    banner_sizes: &[(f32, f32)],
    screen: Vec2,
    thick_mouse: bool,
    holding_item: bool,
) -> BuffTooltipLayout {
    let (x0, y0) = buff_mouse_text_origin(mouse, thick_mouse, holding_item);
    // `:21774-21778`: `num5` reads the PRE-clamp `Y`.
    let rows = (((screen.y - y0 - 24.0 - 72.0) as i32) / 20).max(1) as usize;
    // `:21771-21773` + `:21804`: `zero` is the component max over the
    // description size, the name size and every banner's measured extents
    // relative to `p = (X, Y)`.
    let mut zero_x = desc_size.0.max(name_size.0);
    let mut zero_y = desc_size.1.max(name_size.1);
    let mut ellipsis_at = None;
    for (n, &(bw, bh)) in banner_sizes.iter().enumerate() {
        let num6 = n + 1;
        // `:21792-21798`: `num10 = num6 / num5`; `num7 = X + 220*num10`,
        // `num8 = Y + (int)bannerH + num6*20 + 10 - num5*20*num10`.
        let col = num6 / rows;
        let num7 = x0 + 220.0 * col as f32;
        let num8 = y0 + (bh as i32 as f32) + num6 as f32 * 20.0 + 10.0
            - rows as f32 * 20.0 * col as f32;
        // `:21799-21803`: the overflow test is on `num6 / num5` (the column
        // ordinal, so it trips on the last row of the previous column); the
        // failing banner is not added to `list` and becomes `num3`.
        if num7 - 24.0 - 220.0 > screen.x {
            ellipsis_at = Some(num6);
            break;
        }
        // `:21804`: `new Vector2(num7, num8) + vector2 - p`.
        zero_x = zero_x.max(num7 + bw - x0);
        zero_y = zero_y.max(num8 + bh - y0);
    }
    // `:21820-21823`: the 24 px X clamp; `:21824-21827`: the 4 px Y clamp.
    let mut x = x0;
    let mut y = y0;
    if x + zero_x + 24.0 > screen.x {
        x = (screen.x - zero_x - 24.0) as i32 as f32;
    }
    if y + zero_y + 4.0 > screen.y {
        y = (screen.y - zero_y - 4.0) as i32 as f32;
    }
    // `:20514-20535`: `MouseTextInner` then clamps the (mutated) name origin
    // by the 40 px margin against the name size only.
    let mut name_x = x;
    let mut name_y = y;
    if name_x + name_size.0 + 40.0 > screen.x {
        name_x = (screen.x - name_size.0 - 40.0) as i32 as f32;
    }
    if name_y + name_size.1 + 40.0 > screen.y {
        name_y = (screen.y - name_size.1 - 40.0) as i32 as f32;
    }
    BuffTooltipLayout {
        x,
        y,
        rows_per_column: rows,
        ellipsis_at,
        name_x,
        name_y,
    }
}

/// One banner row's draw origin (`Main.cs:21868-21872`): 1-based ordinal `n`
/// (`num13`), `col = (n - 1) / rows`, `x = X + 220*col`,
/// `y = Y + nameH + n*20 + 10 - rows*20*col`.
pub(crate) fn buff_banner_pos(x: f32, y: f32, name_h: f32, rows: usize, n: usize) -> (f32, f32) {
    let rows = rows.max(1);
    let col = (n - 1) / rows;
    (
        x + 220.0 * col as f32,
        y + name_h + n as f32 * 20.0 + 10.0 - rows as f32 * 20.0 * col as f32,
    )
}

/// XNA `Color * float` byte truncation (`(byte)(c * 255 * tint)`), the
/// `draw_mouse_text_block` colour cadence (`tooltip.rs:972-977`).
fn buff_tinted(color: [f32; 4], tint: f32) -> [f32; 4] {
    [
        (color[0] * 255.0 * tint) as u8 as f32 / 255.0,
        (color[1] * 255.0 * tint) as u8 as f32 / 255.0,
        (color[2] * 255.0 * tint) as u8 as f32 / 255.0,
        tint,
    ]
}

/// The 4-way black spread plus main line shared by `ChatManager.
/// DrawColorCodedStringWithShadow` (the `draw_mouse_text_block` look) and
/// `MouseText_DrawBuffTooltip`'s explicit 5-pass loop (`Main.cs:21828-21852`,
/// `:21866-21902`): `X±2`/`Y±2` black then the tinted line. The explicit loop
/// keeps `Color.Black` (alpha 255) on the four offset passes — `shadow_alpha`
/// is `1.0` there — while the ChatManager shadow scale `tint` into the black
/// (`ChatManager.cs:337`), so the buff name passes `tint`.
fn buff_shadowed_line(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    tint: f32,
    shadow_alpha: f32,
    color: [f32; 4],
    text: &str,
) {
    for dir in [(-2.0f32, 0.0f32), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
        hud_text(r, lookups, x + dir.0, y + dir.1, 1.0, [0.0, 0.0, 0.0, shadow_alpha], text);
    }
    hud_text(r, lookups, x, y, 1.0, color, text);
}

/// `MouseText_DrawBuffTooltip` (`Main.cs:21763-21908`) + the `MouseTextInner`
/// name (`:20514-20610`): the description sits at `Y + nameH` under the
/// description/name/banner 24/4 clamp, the owned banner names follow in the
/// green `(80, 255, 120)` tint on the `num5`-row column grid (with the
/// `UI.Ellipsis` entry on the overflowing ordinal `num3`), and the buff name
/// is drawn last at its 40 px-clamped origin in the rarity colour.
pub(crate) fn draw_buff_hover(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    name: &str,
    tooltip: &str,
    rarity: i32,
    screen: Vec2,
    pulse: UiPulse,
    banner_names: Vec<String>,
) {
    let name_color = mouse_text_color(rarity);
    // `MouseTextInner` only calls `MouseText_DrawBuffTooltip` when
    // `info.buffTooltip != null && info.buffTooltip != ""` (`:20510`); with no
    // description the name goes straight through the plain 40/40 arm.
    if tooltip.is_empty() {
        crate::ui::tooltip::draw_mouse_text_block(
            r,
            lookups,
            mouse,
            &[(name.to_string(), name_color)],
            screen,
            pulse,
        );
        return;
    }
    let lh = super::text::line_height(lookups);
    let name_size = (hud_text_width(r, lookups, name, 1.0), lh);
    let desc_size = (hud_text_width(r, lookups, tooltip, 1.0), lh);
    let banner_sizes: Vec<(f32, f32)> = banner_names
        .iter()
        .map(|b| (hud_text_width(r, lookups, b, 1.0), lh))
        .collect();
    let layout = buff_tooltip_layout(
        mouse,
        name_size,
        desc_size,
        &banner_sizes,
        screen,
        pulse.thick_mouse,
        pulse.holding_item,
    );
    let t = pulse.text;
    let white = buff_tinted([1.0, 1.0, 1.0, 1.0], t);
    // `:21828-21852`: the description string at `(X, Y + mouseTextSize.Y)`;
    // the four offset passes are opaque `Color.Black` (`:21832`).
    buff_shadowed_line(r, lookups, layout.x, layout.y + name_size.1, t, 1.0, white, tooltip);
    if !banner_names.is_empty() {
        // `:21857-21907`: the banners, green `(80, 255, 120)` via the
        // `(byte)`-truncated `:21897` channels, opaque `Color.Black` shadows.
        let color = [
            (80.0 * t) as u8 as f32 / 255.0,
            (255.0 * t) as u8 as f32 / 255.0,
            (120.0 * t) as u8 as f32 / 255.0,
            t,
        ];
        for (n, banner) in banner_names.iter().enumerate() {
            let num13 = n + 1;
            let (x, y) =
                buff_banner_pos(layout.x, layout.y, name_size.1, layout.rows_per_column, num13);
            let (text, stop) = if layout.ellipsis_at == Some(num13) {
                (crate::lang::text("UI.Ellipsis"), true)
            } else {
                (banner.clone(), false)
            };
            buff_shadowed_line(r, lookups, x, y, t, 1.0, color, &text);
            if stop {
                break;
            }
        }
    }
    // `:20527-20534` clamps the name after the tooltip clamp; `:20610` draws
    // it through `DrawColorCodedStringWithShadow`.
    let name_color = buff_tinted(name_color, t);
    buff_shadowed_line(r, lookups, layout.name_x, layout.name_y, t, t, name_color, name);
}

/// `Main.DrawBuffIcon`'s icon-text selection (`Main.cs:44461-44469`): the
/// `BuffTextHandlers` counter wins when the handler yields one, else the
/// duration when `TryGetBuffTime` passes and the tick count is over 2,
/// formatted at second resolution (`buffTimeValue / 60`). Split out of the
/// draw so the gates witness without a renderer.
pub(crate) fn buff_icon_text(p: &Player, slot: usize, vampire_seed: bool) -> Option<String> {
    buff_text(p, slot).or_else(|| {
        try_get_buff_time(p, slot, vampire_seed)
            .filter(|t| *t > 2)
            .map(|t| localized_duration(t / 60))
    })
}

/// `Main.DrawBuffIcon` (`Main.cs:44452-44513`) + the grid walk of
/// `DrawInterface_Resources_Buffs` (`:44341-44368`). The icons tint by the
/// per-slot alpha (`Main.buffAlpha` — the port's `buff_alpha`), the hover
/// raises it 0.1 and the rest decays 0.05 clamped to [0.4, 1]; the
/// right-click (`Main.mouseRight && Main.mouseRightRelease`, `:44478`, `:44493`)
/// pushes the slot onto `removals` (the C# removes in
/// the draw — the port drains the request in the tick), and the whole hover
/// block is gated on `!PlayerInput.IgnoreMouseInterface` (`:44474`). The icon
/// text is [`buff_icon_text`] (`:44461-44472`), drawn on
/// `FontAssets.ItemStack` at 0.8 under the icon in the same slot-alpha colour
/// (`:44472`).
/// Returns the hovered slot — the C#'s `drawBuffText` — which the caller turns
/// into the name/tooltip block (`:44369-44390`).
/// The misc-page second call site (`:42423`) rides `ui/inventory.rs`.
#[allow(clippy::too_many_arguments)]
pub fn draw_buffs(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    player: &Player,
    buff_alpha: &mut [f32; crate::buffs::MAX_BUFFS],
    mouse: Vec2,
    // `Main.mouseRight && Main.mouseRightRelease` (`Main.cs:44478`) — the
    // cancel needs BOTH the held state and the release latch; the port used
    // to pass the bare edge, which fired on release-while-held frames too.
    right_click: bool,
    removals: &mut Vec<usize>,
    vampire_seed: bool,
    // `PlayerInput.IgnoreMouseInterface` (`:44474`).
    ignore_mouse_interface: bool,
) -> Option<usize> {
    let mut num3 = 0usize;
    let mut hovered = None;
    for i in 0..crate::buffs::MAX_BUFFS {
        let bt = player.buffs.buff_type[i];
        // The empty-slot reset (`:44364-44367`).
        if bt == 0 {
            buff_alpha[i] = 0.4;
            continue;
        }
        let [x, y] = buff_slot_pos(num3);
        num3 += 1;
        if draw_buff_icon(
            r,
            lookups,
            player,
            buff_alpha,
            i,
            x,
            y,
            mouse,
            right_click,
            removals,
            vampire_seed,
            ignore_mouse_interface,
        ) {
            hovered = Some(i);
        }
    }
    hovered
}

/// `Main.DrawBuffIcon` (`Main.cs:44452-44513`) for one slot at `(x, y)`: the
/// icon tinted by `buff_alpha[slot]`, the icon text (`buff_icon_text`), the
/// hover raise / idle decay, the right-click cancel request and the
/// `[0.4, 1]` clamp. Returns the hovered slot (the C#'s `drawBuffText`).
///
/// Two call sites share it: the HUD row's walk (`DrawInterface_Resources_
/// Buffs`, `:44361`) and the misc-equip page's grid (`:42423` — `num23/num24`
/// offset, a 46 px pitch and the `num29`-row columns).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_buff_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    player: &Player,
    buff_alpha: &mut [f32; crate::buffs::MAX_BUFFS],
    i: usize,
    x: f32,
    y: f32,
    mouse: Vec2,
    right_click: bool,
    removals: &mut Vec<usize>,
    vampire_seed: bool,
    // `PlayerInput.IgnoreMouseInterface` (`:44474`). The port has no gamepad
    // input, so C#'s `UsingGamepad` branch (`:44479-44485`, and the
    // `UsingGamepad && !playerInventory → drawBuffText = -1` arm at
    // `:44508-44511`) is unreachable: `flag` is always `mouseRight &&
    // mouseRightRelease`. The `mouseInterface = true` claim (`:44489`) is
    // `App::mouse_interface_now` via `buff_hud_slot_at` (the same gate).
    ignore_mouse_interface: bool,
) -> bool {
    let bt = player.buffs.buff_type[i];
    // `if (num == 0) return drawBuffText;` (`:44455-44458`) — the slot-type
    // gate, unchanged by the caller's empty-slot reset.
    if bt == 0 {
        return false;
    }
    // The icon (`:44459-44460`): the full sheet tinted by the slot alpha. A
    // buff with no extracted sheet draws a grey 32×32 placeholder box
    // on the white UV (the crafting-slot convention, `ui/crafting.rs`
    // — documented in docs/ANALYSIS.md) so the slot still fades, texts,
    // hover-tooltips and right-click-cancels instead of silently
    // vanishing. The C# never misses (`TextureAssets.Buff[num]` loads
    // eagerly, `AssetInitializer.cs`); the port's atlas is enumeration-
    // only, hence the stand-in.
    let a = buff_alpha[i];
    let rect = lookups.buff_icons.get(&(bt as u16));
    let (w, h, tint) = match rect {
        Some(rect) => (rect.width as f32, rect.height as f32, [a, a, a, a]),
        // The grey box at the crafting convention's 0.5, still riding
        // the slot alpha so the fade/hover reads the same.
        None => (32.0, 32.0, [0.5 * a, 0.5 * a, 0.5 * a, 0.5 * a]),
    };
    let uv = lookups.hud_uv(rect).unwrap_or_else(|| r.white_uv());
    r.push_ui_sprite([x, y], [w, h], uv, tint);
    // The icon text (`:44461-44473`): `buff_icon_text` picks the counter
    // or the duration — `FontAssets.ItemStack` at 0.8 under the icon,
    // tinted by the SAME slot-alpha colour as the icon (`:44459`'s
    // `color`, reused at `:44472`). The S1-E-6 pass drew it white at
    // 0.85 on the Mouse_Text font — three verbatim deltas, fixed by
    // W4-c26 + the W4-f12 final icon census (composed here; the f12
    // inline selection is this same `buff_icon_text` body).
    if let Some(text) = buff_icon_text(player, i, vampire_seed) {
        hud_item_text(r, lookups, x, y + h, 0.8, [a, a, a, a], &text);
    }
    // The hover + the right-click removal (`:44474-44499`). The C# gates the
    // whole block on `!PlayerInput.IgnoreMouseInterface` (`:44474`): while an
    // item is in use the alpha takes the decay arm, no tooltip slot is
    // returned and the right-click cancel is skipped. `ui::in_rect_strict` is
    // the same open-on-every-edge comparison (`:44474`'s strict `<`/`>` on
    // all four sides) — the shared seam, not a private copy.
    let hovered = !ignore_mouse_interface && crate::ui::in_rect_strict(mouse, [x, y, w, h]);
    if hovered {
        buff_alpha[i] += 0.1;
        // `:44478` / `:44491-44494` — `Main.mouseRight && Main.mouseRightRelease`.
        if right_click {
            removals.push(i);
        }
    } else {
        buff_alpha[i] -= 0.05;
    }
    // The clamp (`:44500-44507`).
    if buff_alpha[i] > 1.0 {
        buff_alpha[i] = 1.0;
    } else if (buff_alpha[i] as f64) < 0.4 {
        buff_alpha[i] = 0.4;
    }
    hovered
}

/// `Main.DrawBuffIcon`'s hover test for the HUD buff row
/// (`Main.cs:44474-44495`) over `DrawInterface_Resources_Buffs`'s packed grid
/// (`Main.cs:44347-44368`, [`buff_slot_pos`]): every occupied slot's
/// `[x, y, w, h]` tested strictly (`mouseX > x && mouseX < x + w && mouseY > y
/// && mouseY < y + h`, `:44474`), returning the hovered slot. The icon size is
/// `TextureAssets.Buff[num]` (`lookups.buff_icons`), 32 px for the port's
/// placeholder box (`draw_buff_icon`).
///
/// `ignore_mouse_interface` is `PlayerInput.IgnoreMouseInterface`
/// (`PlayerInput.cs:406-413` = `LocalPlayer.UsingOrReusingItem &&
/// !UsingGamepad && !Main.gamePaused`): while an item is being used the C#
/// hover block (`:44474-44495`, including the right-click cancel and the
/// `:44489` `player.mouseInterface = true`) is skipped.
///
/// Wired: `App::mouse_interface_now`'s `!inventory_open` arm calls this to
/// claim the mouse (`player.mouseInterface = true`, `:44489`) so world
/// use/mine cannot leak through the icon; the HUD draw passes the same gate
/// into `draw_buffs`. The port is mouse-only, so the `UsingGamepad` arm of
/// `:44479-44485` is not modelled.
pub(crate) fn buff_hud_slot_at(
    mouse: Vec2,
    player: &Player,
    lookups: &assets::Lookups,
    ignore_mouse_interface: bool,
) -> Option<usize> {
    if ignore_mouse_interface {
        return None;
    }
    let mut num3 = 0usize;
    for i in 0..crate::buffs::MAX_BUFFS {
        let bt = player.buffs.buff_type[i];
        if bt == 0 {
            continue;
        }
        let [x, y] = buff_slot_pos(num3);
        num3 += 1;
        let (w, h) = lookups
            .buff_icons
            .get(&(bt as u16))
            .map_or((32.0, 32.0), |rect| (rect.width as f32, rect.height as f32));
        if crate::ui::in_rect_strict(mouse, [x, y, w, h]) {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod s1_e_6_tests {
    use super::*;

    #[test]
    fn buff_slot_grid_wraps_at_11_with_the_38_50_pitch() {
        // `Main.cs:43215-43224`: the first row `32 + i*38` at y 76, the wrap
        // resets x and steps y by 50.
        assert_eq!(buff_slot_pos(0), [32.0, 76.0]);
        assert_eq!(buff_slot_pos(10), [32.0 + 10.0 * 38.0, 76.0]);
        assert_eq!(buff_slot_pos(11), [32.0, 126.0]);
        assert_eq!(buff_slot_pos(12), [70.0, 126.0]);
    }

    #[test]
    fn localized_duration_ceilings_the_running_remainder() {
        // `Lang.cs:1158-1207` with (abbreviated, showAll=false): the biggest
        // unit wins, `time > 1 unit` bumps the count.
        assert!(localized_duration(30).starts_with("30 "), "s: {}", localized_duration(30));
        assert!(localized_duration(90).starts_with("2 "), "m+1: {}", localized_duration(90));
        assert!(localized_duration(3600).starts_with("1 "), "h: {}", localized_duration(3600));
        assert!(localized_duration(5400).starts_with("2 "), "h+1: {}", localized_duration(5400));
        assert!(localized_duration(86_400 * 2 + 1).starts_with("3 "), "d+1: {}", localized_duration(86_400 * 2 + 1));
    }

    /// W4-f29 — `Lang.cs:1158-1205` LocalizedDuration's largest-unit +
    /// round-up, adapted onto `localized_duration_full` (the death hover's
    /// `(abbreviated: false, showAllAvailableUnits: false)` call,
    /// `Main.cs:55986`); the process-global LanguageManager takes the
    /// `test_lock` (the 9f80c5375 convention).
    #[test]
    fn w4_f29_localized_duration_largest_unit() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Under a minute: seconds.
        assert_eq!(localized_duration_full(45, false), "45 seconds");
        assert_eq!(localized_duration_full(1, false), "1 second");
        // Over a minute but under an hour: minutes, rounded up past 1 min.
        assert_eq!(localized_duration_full(61, false), "2 minutes");
        assert_eq!(localized_duration_full(60, false), "1 minute");
        // Over an hour: hours rounded up.
        assert_eq!(localized_duration_full(3601, false), "2 hours");
        // Over a day: days rounded up.
        assert_eq!(localized_duration_full(86_401, false), "2 days");
        // Abbreviated uses the Misc.Short* keys.
        assert_eq!(localized_duration_full(45, true), "45 s");
        // Fractional seconds: `time > TimeSpan.FromMinutes/Hours/Days(1.0)`
        // (`Lang.cs:1198`/`:1223`/`:1248`) rounds 60.5 s / 3600.5 s /
        // 86400.5 s up (c6511).
        assert_eq!(localized_duration_full_frac(60, true, false), "2 minutes");
        assert_eq!(localized_duration_full_frac(59, true, false), "59 seconds");
        assert_eq!(localized_duration_full_frac(3600, true, false), "2 hours");
        assert_eq!(localized_duration_full_frac(86_400, true, false), "2 days");
        assert_eq!(localized_duration_full_frac(60, false, false), "1 minute");
    }

    #[test]
    fn w4_f12_final_buff_time_the_unit_boundaries_and_the_two_tick_gate() {
        // The W4-f12 final buff-time census (`Main.cs:43321-43324` →
        // `Lang.LocalizedDuration`, `Lang.cs:1158-1205`): the text is the
        // duration ONLY when `TryGetBuffTime` yields and the tick count is
        // over 2; the TimeSpan is whole seconds (`buffTimeValue / 60`,
        // integer division). The exact-unit boundaries do NOT bump
        // (`time > TimeSpan.FromX(1)` is strict), the remainder above does.
        assert!(localized_duration(60).starts_with("1 "), "exactly 1 min");
        assert!(localized_duration(61).starts_with("2 "), "1 min + 1 s ceilings");
        assert!(localized_duration(3599).starts_with("60 "), "59 min + 59 s");
        assert!(localized_duration(3601).starts_with("2 "), "1 h + 1 s ceilings");
        assert!(localized_duration(86_400).starts_with("1 "), "exactly 1 day");
        assert!(localized_duration(86_401).starts_with("2 "), "1 d + 1 s ceilings");
        // The >2-tick gate (`:43321`): 2 ticks print nothing, 3 print "0 s"
        // (3/60 = 0 whole seconds — the C# prints `0 <ShortSeconds>` too).
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        p.buffs.buff_type[0] = 5; // Ironskin — no handler, no hide gate
        for (ticks, want) in [(0, None), (2, None), (3, Some(0)), (120, Some(2))] {
            p.buffs.buff_time[0] = ticks;
            let got = try_get_buff_time(&p, 0, false).filter(|t| *t > 2).map(|t| t / 60);
            assert_eq!(got, want, "ticks {ticks}");
        }
        // The handler counter beats the duration (`:43317-43320`): buff 64
        // with an owned projectile prints xN even at 3 ticks.
        p.buffs.buff_type[0] = 64;
        p.buffs.buff_time[0] = 3;
        p.owned_projectile_counts[266] = 2;
        assert_eq!(buff_text(&p, 0).as_deref(), Some("x2"));
        // Buff 64 is in `Main.buffNoTimeDisplay` (`Main.cs:43295`), so
        // `TryGetBuffTime` refuses it even at 3 ticks - the handler text
        // above is the only row.
        assert!(try_get_buff_time(&p, 0, false).is_none(), "64 hides its timer");
    }

    #[test]
    fn the_buff_text_handler_table_is_the_csharp_set() {
        // `BuffID.cs:54-168`: 28 ids, each a `CachedProjectileCounterBuffTextHandler`.
        // Every entry is present with its exact projectile list, and no extra id
        // sneaks in.
        assert_eq!(BUFF_TEXT_HANDLERS.len(), 28);
        let ids: Vec<i32> = BUFF_TEXT_HANDLERS.iter().map(|(id, _)| *id).collect();
        let expected = [
            64, 125, 49, 83, 126, 134, 133, 135, 139, 140, 161, 182, 188, 213, 214, 216, 263,
            271, 322, 325, 335, 355, 385, 386, 389, 390, 393, 394,
        ];
        assert_eq!(ids, expected, "the handler ids in source order");
        // Spot-check the multi-type handlers (`BuffID.cs:66`, `:82`, `:86`).
        let get = |id: i32| BUFF_TEXT_HANDLERS.iter().find(|(k, _)| *k == id).unwrap().1.to_vec();
        assert_eq!(get(49), vec![191, 192, 193, 194]);
        assert_eq!(get(133), vec![390, 391, 392]);
        assert_eq!(get(135), vec![393, 394, 395]);
        assert_eq!(get(64), vec![266]);
    }

    #[test]
    fn the_buff_text_counter_is_xn_and_gated_on_a_positive_sum() {
        // `CachedProjectileCounterBuffTextHandler.HandleBuffText`
        // (`CachedProjectileCounterBuffTextHandler.cs:12-30`): the summed
        // counts as `"xN"`, nothing at zero.
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        // The buff 64's handler watches the projectile 266 (`BuffID.cs:58`).
        p.buffs.buff_type[0] = 64;
        assert_eq!(buff_text(&p, 0), None, "no owned projectiles yet");
        p.owned_projectile_counts[266] = 3;
        assert_eq!(buff_text(&p, 0).as_deref(), Some("x3"));
        // The buff 49 sums four types (`BuffID.cs:66`): 1 + 2 = 3.
        p.buffs.buff_type[0] = 49;
        assert_eq!(buff_text(&p, 0), None);
        p.owned_projectile_counts[191] = 1;
        p.owned_projectile_counts[192] = 2;
        assert_eq!(buff_text(&p, 0).as_deref(), Some("x3"));
        // A buff with no handler yields nothing — the duration path takes over.
        p.buffs.buff_type[0] = 1;
        assert_eq!(buff_text(&p, 0), None);
    }

    #[test]
    fn get_buff_tooltip_swaps_the_well_fed_rows_under_expert() {
        // `test_register_source` reloads the process-global language manager;
        // hold the guard for the registration and the reads alike.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.GetBuffTooltip` (`Main.cs:43254-43289`): the three fed tiers
        // (26 / 206 / 207) use their `_Expert` rows in expert mode, everything
        // else is the plain description.
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Items.json",
            r#"{
                "BuffName": { "WellFed": "Well Fed" },
                "BuffDescription": {
                    "WellFed": "Minor improvements to all stats",
                    "WellFed_Expert": "Medium improvements to all stats",
                    "WellFed2": "Major improvements to all stats",
                    "WellFed2_Expert": "Major improvements to all stats and a bit more",
                    "WellFed3": "Exquisite improvements to all stats",
                    "WellFed3_Expert": "Exquisite improvements to all stats and more"
                }
            }"#,
        );
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        p.buffs.expert_mode = false;
        assert_eq!(buff_tooltip(&p, 26), "Minor improvements to all stats");
        p.buffs.expert_mode = true;
        assert_eq!(buff_tooltip(&p, 26), "Medium improvements to all stats");
        assert_eq!(buff_tooltip(&p, 206), "Major improvements to all stats and a bit more");
        assert_eq!(buff_tooltip(&p, 207), "Exquisite improvements to all stats and more");
        // A non-fed buff ignores the flag.
        p.buffs.expert_mode = false;
        assert_eq!(buff_tooltip(&p, 26), "Minor improvements to all stats");
        // The `ManaSickness` (94) / `ManaHeat` (396) percentage arms
        // (`Main.cs:43282`/`:43285`, W4-c26 + the W4-f12 final census):
        // 396's resting `manaHeat = 1` ceils to exactly 100, so the
        // appended text is "0%" — not a bare description.
        assert_eq!(
            buff_tooltip(&p, 396),
            format!("{}0%", crate::lang::buff_description(396))
        );
    }

    /// W4-c26 — `Main.GetBuffTooltip`'s two player-computed percent arms
    /// (`Main.cs:43282`/`:43285`), the S1-E-6 drops closed now that i19/i52
    /// landed `Player.manaSickReduction`/`manaHeat`. Composed with the
    /// W4-f12 final tooltip census (same arms): the fixture rows are the
    /// retail en-US strings (`Game.json:1083`/`:1342` — Items.json carries
    /// only the three WellFed_Expert rows), and the assertions cover both
    /// lanes' edges (the truncation floors + the ceiling bumps).
    #[test]
    fn w4_c26_the_mana_percent_arms_append_the_player_computed_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Game.json",
            r#"{
                "BuffDescription": {
                    "ManaSickness": "Magic damage reduced by ",
                    "ManaHeat": "Magic damage increased by "
                }
            }"#,
        );
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        // `:43282` — `(int)(manaSickReduction * 100f) + 1`, the +1 AFTER
        // the truncating cast: 0.25 → 25 + 1 = 26.
        p.mana_sick_reduction = 0.25;
        assert_eq!(buff_tooltip(&p, 94), "Magic damage reduced by 26%");
        // The truncation: 0.259 → 25 (not 26) + 1 = 26.
        p.mana_sick_reduction = 0.259;
        assert_eq!(buff_tooltip(&p, 94), "Magic damage reduced by 26%");
        // A half-decayed 0.125 prints 13% (the f12 fixture edge); the
        // truncation floor 0.129 * 100 = 12.9 → 12, +1 = 13.
        p.mana_sick_reduction = 0.125;
        assert_eq!(buff_tooltip(&p, 94), "Magic damage reduced by 13%");
        p.mana_sick_reduction = 0.129;
        assert_eq!(buff_tooltip(&p, 94), "Magic damage reduced by 13%");
        // Zero reduction still appends 1% (the vanilla's floor).
        p.mana_sick_reduction = 0.0;
        assert_eq!(buff_tooltip(&p, 94), "Magic damage reduced by 1%");
        // `:43285` — `(int)(Math.Ceiling(manaHeat * 100f) - 100.0)`:
        // 1.123 → ceil(112.3…) = 113 − 100 = 13.
        p.mana_heat = 1.123;
        assert_eq!(buff_tooltip(&p, 396), "Magic damage increased by 13%");
        // The ceiling rounds UP (1.105 → 111 → 11%, the f12 fixture edge).
        p.mana_heat = 1.105;
        assert_eq!(buff_tooltip(&p, 396), "Magic damage increased by 11%");
        p.mana_heat = 1.5;
        assert_eq!(buff_tooltip(&p, 396), "Magic damage increased by 50%");
        // Exactly 1.0 ceils to 100 → 0%.
        p.mana_heat = 1.0;
        assert_eq!(buff_tooltip(&p, 396), "Magic damage increased by 0%");
    }

    /// W4-c26 compose guard — the c26 and f12 lanes closed the SAME 94/396
    /// arms independently; the merge keeps ONE `buff_tooltip`. This pins
    /// the single-append shape: a spliced double match (the auto-merge
    /// hazard) would print "…26%26%" / "…13%13%". Also pins that the
    /// WellFed expert swap and the percent suffix COMPOSE (the C# switch
    /// mutates `text` then falls through to the return — the fed ids
    /// never carry a percent, the mana ids never swap rows).
    #[test]
    fn w4_c26_compose_the_percent_suffix_is_appended_exactly_once() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Game.json",
            r#"{
                "BuffDescription": {
                    "ManaSickness": "Magic damage reduced by ",
                    "ManaHeat": "Magic damage increased by "
                }
            }"#,
        );
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        p.mana_sick_reduction = 0.25;
        let t94 = buff_tooltip(&p, 94);
        assert_eq!(t94, "Magic damage reduced by 26%");
        assert_eq!(t94.matches('%').count(), 1, "one suffix, not two: {t94}");
        p.mana_heat = 1.123;
        let t396 = buff_tooltip(&p, 396);
        assert_eq!(t396, "Magic damage increased by 13%");
        assert_eq!(t396.matches('%').count(), 1, "one suffix, not two: {t396}");
        // A plain id carries no suffix at all.
        assert!(!buff_tooltip(&p, 5).contains('%'));
    }

    /// W4-c26 — `Main.DrawBuffIcon`'s icon-text selection
    /// (`Main.cs:43316-43324`): the counter wins, else the over-2-tick
    /// duration at second resolution (`buffTimeValue / 60`), else nothing.
    #[test]
    fn w4_c26_the_icon_text_prefers_the_counter_then_the_duration() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Game.json",
            r#"{ "Misc": { "ShortMinutes": "m", "ShortSeconds": "s" } }"#,
        );
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        // The handler buff (64 → projectile 266) with a live counter wins
        // (`:43317-43320` before `:43321`) — 64 is also in the
        // no-time-display set, so the counter is its ONLY text.
        p.buffs.buff_type[0] = 64;
        p.buffs.buff_time[0] = 6000;
        p.owned_projectile_counts[266] = 2;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("x2"));
        // Counter back to zero: 64's duration stays hidden (the
        // `buffNoTimeDisplay` gate, `:43295`).
        p.owned_projectile_counts[266] = 0;
        assert_eq!(buff_icon_text(&p, 0, false), None);
        // A timed buff (1, ObsidianSkin) falls to the duration: 6000 ticks
        // / 60 = 100 s → "2 m" (the ceiling bump, `Lang.cs:1183-1189`).
        p.buffs.buff_type[0] = 1;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("2 m"));
        // 2 ticks or fewer: no text (`:43321`'s `> 2`).
        p.buffs.buff_time[0] = 2;
        assert_eq!(buff_icon_text(&p, 0, false), None);
        // 3 ticks: 3/60 = 0 s → "0 s" — the vanilla draws the zero.
        p.buffs.buff_time[0] = 3;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("0 s"));
        // The TryGetBuffTime gates hide it: OnFire (24) sub-10 under the
        // vampire seed (`:43297-43300`).
        p.buffs.buff_type[0] = 24;
        p.buffs.buff_time[0] = 9;
        assert_eq!(buff_icon_text(&p, 0, true), None);
        assert!(buff_icon_text(&p, 0, false).is_some(), "no seed, no hide");
    }

    /// W4-c26 — the hover block's name read (`Main.cs:43237`):
    /// `Lang.GetBuffName(num6)` is the `BuffName.{const}` row, direct — the
    /// c21 accessor lane's `lang::buff_name`, no intermediate table.
    #[test]
    fn w4_c26_the_hover_name_reads_the_buff_name_row_directly() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Items.json",
            r#"{ "BuffName": { "ObsidianSkin": "Obsidian Skin" } }"#,
        );
        assert_eq!(crate::lang::buff_name(1), "Obsidian Skin");
        // An id with no const answers empty (`Lang.cs:241-244`'s cache miss).
        assert_eq!(crate::lang::buff_name(99999), "");
    }

    /// W4-c26 — the cancel hit-test (`Main.cs:43329`) rides the shared
    /// `ui::in_rect_strict` seam: open on EVERY edge, at the grid's slot-0
    /// rect. The gate conjunction itself is witnessed at
    /// `app/frame/draw.rs::s1_p_i53_the_cancel_gate_fires_on_press_not_on_release`;
    /// this pins the rect half the draw feeds it.
    #[test]
    fn w4_c26_the_cancel_hit_test_is_strict_on_every_edge() {
        let [x, y] = buff_slot_pos(0);
        let rect = [x, y, 32.0, 32.0];
        let hit = |mx: f32, my: f32| crate::ui::in_rect_strict(Vec2::new(mx, my), rect);
        assert!(hit(x + 1.0, y + 1.0), "inside");
        assert!(!hit(x, y + 1.0), "the left edge is open (`mouseX > x`)");
        assert!(!hit(x + 1.0, y), "the top edge is open (`mouseY > y`)");
        assert!(!hit(x + 32.0, y + 1.0), "the right edge is open (`<`)");
        assert!(!hit(x + 1.0, y + 32.0), "the bottom edge is open (`<`)");
        // The packed grid: slot 1 sits at +38, so the 6-px gap between the
        // 32-wide icons never hover-cancels either slot.
        assert!(!hit(x + 34.0, y + 1.0), "the inter-icon gap");
    }

    #[test]
    fn the_melee_buff_hover_colour_is_the_minus_ten_green() {
        // `MouseTextInner` (`Main.cs:20259-20262`): `rare == -10` is
        // `(65, 255, 110)`; the buff hover passes it for the melee buffs
        // (`Main.cs:43243-43246`).
        assert_eq!(
            mouse_text_color(-10),
            [65.0 / 255.0, 255.0 / 255.0, 110.0 / 255.0, 1.0]
        );
        // The shared arms fall through to the item-name table.
        assert_eq!(mouse_text_color(0), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(
            mouse_text_color(1),
            [150.0 / 255.0, 150.0 / 255.0, 1.0, 1.0]
        );
    }

    #[test]
    fn the_banner_hover_lists_only_owned_banners_with_a_mapped_npc() {
        // `MouseText_DrawBuffTooltip` (`Main.cs:21363-21387`): every
        // `BannerSystem.BannerToNPC(i) != 0 && HasNPCBannerBuff(i)` row.
        let mut owned = vec![false; 320];
        assert!(banner_hover_names(&owned).is_empty());
        // Banner 69 maps to a live NPC (`bestiary::banner_to_npc`).
        owned[69] = true;
        let names = banner_hover_names(&owned);
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// W4-c46 — `Main.DrawInterface_Resources_Breath`'s per-bubble visual
    /// (`Main.cs:43446-43465`): full bubbles are 255/1.0, the partial one
    /// ramps grey `30 + 225*num4` and scale `num4/4 + 0.75`, both floored.
    /// Written NOT run (code-only mode).
    #[test]
    fn w4_c46_the_breath_bubble_visual_ramps_grey_and_scale() {
        // A full bubble (breath >= i*20).
        assert_eq!(breath_bubble_visual(200, 10, 20), (255, 1.0));
        assert_eq!(breath_bubble_visual(200, 1, 20), (255, 1.0));
        // The boundary: breath == i*20 is still full.
        assert_eq!(breath_bubble_visual(20, 1, 20), (255, 1.0));
        // A half bubble: num4 = 0.5 → grey (int)(30+112.5) = 142, scale 0.875.
        assert_eq!(breath_bubble_visual(10, 1, 20), (142, 0.875));
        // An empty bubble: num4 = 0 → grey 30, scale 0.75 (the floors).
        assert_eq!(breath_bubble_visual(0, 1, 20), (30, 0.75));
        // Below the floor (negative num4): both clamp.
        assert_eq!(breath_bubble_visual(0, 2, 20), (30, 0.75));
        // The lava flames share the helper with per = lavaMax/10 (420 → 42):
        // a half-drained budget's 5th flame is full, the 6th empty (num4 = 0).
        assert_eq!(breath_bubble_visual(210, 5, 42), (255, 1.0));
        assert_eq!(breath_bubble_visual(210, 6, 42), (30, 0.75));
        // Into the 6th flame: num4 = (220 - 5*42)/42 = 10/42; grey
        // `(int)(30 + 225*num4)` = 83, scale `num4/4 + 0.75` = 0.8095238.
        let (g, s) = breath_bubble_visual(220, 6, 42);
        assert_eq!(g, 83);
        assert!((s - 0.8095238).abs() < 1e-6);
    }

    /// W4-c46 — the breath meter's anchor walk (`Main.cs:43421-43438`): the
    /// closed-inventory `-100` lift, the open-inventory `< 1000` drop
    /// (`height - 20`), and the options/fancy-UI re-anchors. Written NOT run.
    #[test]
    fn w4_c46_the_breath_anchor_walks_the_inventory_and_options_arms() {
        let w = tr_core::World::new("breath".into(), 200, 200);
        let mut p = Player::spawn(&w);
        p.x = 100.0;
        p.y = 200.0;
        p.gfx_off_y = 3.0;
        let camera = Vec2::new(0.0, 0.0);
        let screen = Vec2::new(800.0, 600.0);
        // Closed inventory: Top + gfxOffY, zoomed, then -100.
        let a = breath_meter_anchor(&p, camera, 1.0, screen, false, false, false);
        assert_eq!(a, Vec2::new(100.0 + PLAYER_WIDTH * 0.5 + 400.0, 203.0 + 300.0 - 100.0));
        // Open inventory on a short screen: + (height - 20), no -100 lift.
        let a = breath_meter_anchor(&p, camera, 1.0, screen, true, false, false);
        assert_eq!(a.y, 203.0 + p.height - 20.0 + 300.0);
        // Open inventory on a TALL screen (>= 1000): the lift returns, no drop.
        let tall = Vec2::new(800.0, 1000.0);
        let a = breath_meter_anchor(&p, camera, 1.0, tall, true, false, false);
        assert_eq!(a.y, 203.0 + 500.0 - 100.0);
        // The options window re-anchors to the screen centre + 236.
        let a = breath_meter_anchor(&p, camera, 1.0, screen, false, true, false);
        assert_eq!(a, Vec2::new(400.0, 300.0 + 236.0));
        // A fancy-UI state (the bestiary) anchors to screenHeight - 64.
        let a = breath_meter_anchor(&p, camera, 1.0, screen, false, true, true);
        assert_eq!(a, Vec2::new(400.0, 600.0 - 64.0));
    }

    #[test]
    fn w4_f12_final_icon_census_the_gates_are_the_csharp_sets() {
        // The W4-f12 final-phase icon census (`Main.DrawBuffIcon`
        // `Main.cs:43307-43368` vs `draw_buffs`): every id the C# gates
        // out of the duration text hides it here too, and every other
        // id keeps its timer. The `Main.debuff` / `vanityPet` / `lightPet`
        // / `buffNoTimeDisplay` tables were script-diffed against
        // `Main.cs:8865-8940` / `:9214+` / `:9288+` / `:9074-9199` —
        // 76 / 74 / 12 / 124 entries, zero missing, zero extra.
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        // The vanity pets (74) and light pets (12) never show a timer
        // (`Main.cs:43295`); spot-check the head/tail of each set.
        for b in [40, 382, 19, 299] {
            p.buffs.buff_type[0] = b;
            p.buffs.buff_time[0] = 3600;
            assert_eq!(try_get_buff_time(&p, 0, false), None, "pet {b} hides");
        }
        // The 124-id `buffNoTimeDisplay` set (spot rows across the range).
        for b in [28, 93, 150, 216, 335, 394] {
            p.buffs.buff_type[0] = b;
            assert_eq!(try_get_buff_time(&p, 0, false), None, "no-time {b}");
        }
        // The honey-48 wet gate and the expert wet-46 gate (`:43295`).
        p.buffs.buff_type[0] = 48;
        p.honey_wet = true;
        assert_eq!(try_get_buff_time(&p, 0, false), None, "honey wet 48");
        p.honey_wet = false;
        assert_eq!(try_get_buff_time(&p, 0, false), Some(3600));
        p.buffs.buff_type[0] = 46;
        p.wet = true;
        p.buffs.expert_mode = true;
        assert_eq!(try_get_buff_time(&p, 0, false), None, "expert wet 46");
        p.buffs.expert_mode = false;
        assert_eq!(try_get_buff_time(&p, 0, false), Some(3600), "classic wet 46 shows");
        // The vampire seed's sub-10 gates for 23/24/32 (`:43297-43300`).
        for b in [23, 24, 32] {
            p.buffs.buff_type[0] = b;
            p.buffs.buff_time[0] = 9;
            assert_eq!(try_get_buff_time(&p, 0, true), None, "vampire {b} <10");
            assert_eq!(try_get_buff_time(&p, 0, false), Some(9), "no seed shows");
            p.buffs.buff_time[0] = 10;
            assert_eq!(try_get_buff_time(&p, 0, true), Some(10), "10 is not <10");
        }
        // A plain buff keeps its timer regardless of the seed.
        p.buffs.buff_type[0] = 5;
        p.buffs.buff_time[0] = 9;
        assert_eq!(try_get_buff_time(&p, 0, true), Some(9));
        // The 28 `BuffTextHandlers` ids override the timer with the owned
        // counter (`:43317-43320`); with zero owned projectiles the
        // duration fallback returns (`buff_text` yields None) — pinned by
        // `the_buff_text_counter_is_xn_and_gated_on_a_positive_sum`.
        assert_eq!(BUFF_TEXT_HANDLERS.len(), 28);
        // The melee set is exactly the 8 flask ids (`Main.cs:8961+`,
        // script-diffed): the hover passes rarity -10 for these only.
        for b in [71, 73, 74, 75, 76, 77, 78, 79] {
            assert!(crate::buffs::is_melee_buff(b), "flask {b}");
        }
        assert!(!crate::buffs::is_melee_buff(72), "72 is Midas, not a flask (BuffID.cs:315; Tipsy is 25, :221)");
    }
}

#[cfg(test)]
mod f229_tests {
    use super::*;

    /// F229 c2569 — `ClassicPlayerResourcesDisplaySet.TryToHover` (`:184-205`):
    /// heart box `500+anchor .. 500+num+anchor`, `32 .. 32+Heart.H+num2`,
    /// mana box `762+anchor .. 786+anchor`, `30 .. 30+28*manaMax2/20`, strict
    /// on every edge; `statLifeMax2 > 200` forces `num = 260, num2 = 26`.
    #[test]
    fn c2569_resource_hover_hitboxes_follow_try_to_hover() {
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        p.max_hp = 100;
        p.stat_life_max2 = 100;
        p.hp = 73;
        p.mana = 40;
        p.mana_max = 60;
        let screen_w = 1600.0; // anchor = screenWidth - 800 = 800
        // 100 HP: perHeart 20, num = 26*100/20 = 130 -> x 1300..1430;
        // y 32..32+22 = 54.
        assert_eq!(
            resource_hover_at(Vec2::new(1301.0, 40.0), screen_w, &p, 22.0),
            Some(ResourceHover::Life)
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1300.0, 40.0), screen_w, &p, 22.0),
            None,
            "heart left edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1301.0, 32.0), screen_w, &p, 22.0),
            None,
            "heart top edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1430.0, 40.0), screen_w, &p, 22.0),
            None,
            "heart right edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1301.0, 54.0), screen_w, &p, 22.0),
            None,
            "heart bottom edge is open"
        );
        // Mana: num2 = 28*60/20 = 84 -> x 1562..1586, y 30..114.
        assert_eq!(
            resource_hover_at(Vec2::new(1562.1, 30.1), screen_w, &p, 22.0),
            Some(ResourceHover::Mana)
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1585.9, 113.9), screen_w, &p, 22.0),
            Some(ResourceHover::Mana)
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1562.0, 50.0), screen_w, &p, 22.0),
            None,
            "mana left edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1586.0, 50.0), screen_w, &p, 22.0),
            None,
            "mana right edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1570.0, 30.0), screen_w, &p, 22.0),
            None,
            "mana top edge is open"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1570.0, 114.0), screen_w, &p, 22.0),
            None,
            "mana bottom edge is open"
        );
        // >200 HP: num = 260 overrides the `26*500/25 = 520` formula and
        // num2 += 26 -> x 1300..1560, y 32..32+22+26 = 80.
        p.max_hp = 500;
        p.stat_life_max2 = 500;
        assert_eq!(
            resource_hover_at(Vec2::new(1559.0, 79.0), screen_w, &p, 22.0),
            Some(ResourceHover::Life)
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1561.0, 40.0), screen_w, &p, 22.0),
            None,
            "the 260 cap replaces 26*statLifeMax2/perHeart (left of the mana box)"
        );
        assert_eq!(
            resource_hover_at(Vec2::new(1301.0, 80.0), screen_w, &p, 22.0),
            None,
            "the >200 second row adds 26 to the y span"
        );
        // `CommonResourceBarMethods.cs:11` / `:23` text.
        assert_eq!(resource_hover_text(&p, ResourceHover::Life), "73/500");
        assert_eq!(resource_hover_text(&p, ResourceHover::Mana), "40/60");
    }

    /// F229 c2573 — the HUD buff row hit test (`Main.cs:44347-44368`,
    /// `:44474-44495`): strict edges on the 32 px icon rects at
    /// [`buff_slot_pos`], packed over occupied slots only, gated out by
    /// `PlayerInput.IgnoreMouseInterface` (`:44474`).
    #[test]
    fn c2573_buff_hud_slot_hit_is_strict_and_respects_ignore_mouse_interface() {
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        let lookups = assets::Lookups::default();
        // Empty row: nothing hoverable.
        assert_eq!(buff_hud_slot_at(Vec2::new(40.0, 80.0), &p, &lookups, false), None);
        p.buffs.buff_type[0] = 1;
        p.buffs.buff_type[1] = 5;
        // Slot 0 at (32, 76) 32x32: open on every edge (`:44474` strict).
        assert_eq!(buff_hud_slot_at(Vec2::new(40.0, 80.0), &p, &lookups, false), Some(0));
        assert_eq!(buff_hud_slot_at(Vec2::new(32.0, 80.0), &p, &lookups, false), None);
        assert_eq!(buff_hud_slot_at(Vec2::new(40.0, 76.0), &p, &lookups, false), None);
        assert_eq!(buff_hud_slot_at(Vec2::new(64.0, 80.0), &p, &lookups, false), None);
        assert_eq!(buff_hud_slot_at(Vec2::new(40.0, 108.0), &p, &lookups, false), None);
        // Slot 1 sits one 38 px pitch over at (70, 76); the gap is dead.
        assert_eq!(buff_hud_slot_at(Vec2::new(80.0, 80.0), &p, &lookups, false), Some(1));
        assert_eq!(buff_hud_slot_at(Vec2::new(66.0, 80.0), &p, &lookups, false), None);
        // `PlayerInput.IgnoreMouseInterface` (`:44474`): using an item skips
        // the whole hover block (no claim, no raise, no cancel).
        assert_eq!(buff_hud_slot_at(Vec2::new(40.0, 80.0), &p, &lookups, true), None);
    }

    /// F229 c2571 — `MouseText_DrawBuffTooltip`'s 24/4 clamp for the
    /// tooltip/banners plus `MouseTextInner`'s 40 px name clamp
    /// (`Main.cs:21820-21827`, `:20514-20535`).
    #[test]
    fn c2571_buff_tooltip_clamps_24_4_then_the_name_40() {
        let screen = Vec2::new(800.0, 600.0);
        let mouse = Vec2::new(780.0, 576.0); // origin = (794, 590)
        let layout = buff_tooltip_layout(
            mouse,
            (40.0, 20.0), // name `mouseTextSize`
            (45.0, 20.0), // description `MeasureString(buffString)`
            &[],
            screen,
            false,
            false,
        );
        // rows from the PRE-clamp Y = 590: (600 - 590 - 96) / 20 -> max 1.
        assert_eq!(layout.rows_per_column, 1);
        // X: 794 + 45 + 24 > 800 -> X = 800 - 45 - 24 = 731.
        // Y: 590 + 20 + 4 > 600 -> Y = 600 - 20 - 4 = 576.
        assert_eq!((layout.x, layout.y), (731.0, 576.0));
        assert_eq!(layout.ellipsis_at, None);
        // Name: 731 + 40 + 40 > 800 -> 720; 576 + 20 + 40 > 600 -> 540.
        assert_eq!((layout.name_x, layout.name_y), (720.0, 540.0));
    }

    /// F229 c2571 — `num5` is computed from the PRE-clamp Y
    /// (`Main.cs:21774`): a tall description that pushes Y up must not shrink
    /// the banner column height.
    #[test]
    fn c2571_rows_per_column_reads_the_pre_clamp_y() {
        let screen = Vec2::new(1600.0, 900.0);
        let mouse = Vec2::new(100.0, 850.0); // origin = (114, 864)
        let layout = buff_tooltip_layout(
            mouse,
            (40.0, 20.0),
            (300.0, 200.0),
            &[],
            screen,
            false,
            false,
        );
        // Pre-clamp Y = 864: (900 - 864 - 96) / 20 = -3 -> 1.
        // Clamped Y would have given (900 - 696 - 96) / 20 = 5.
        assert_eq!(layout.rows_per_column, 1);
        assert_eq!((layout.x, layout.y), (114.0, 696.0));
    }

    /// F229 c2572 — the banner overflow test is on `col = num6 / num5`
    /// (`Main.cs:21792-21803`), the failing ordinal becomes `num3` and draws
    /// `UI.Ellipsis` at `(num13 - 1) / num5` (`:21870-21878`).
    #[test]
    fn c2572_banner_overflow_breaks_on_floor_n_over_rows_and_marks_ellipsis() {
        let screen = Vec2::new(800.0, 200.0);
        let mouse = Vec2::new(100.0, 100.0); // origin = (114, 114)
        let banners = [(50.0f32, 20.0f32); 5];
        let layout = buff_tooltip_layout(
            mouse,
            (40.0, 20.0),
            (45.0, 20.0),
            &banners,
            screen,
            false,
            false,
        );
        // rows = (200 - 114 - 96) / 20 -> max 1.
        assert_eq!(layout.rows_per_column, 1);
        // The check uses num6 / 1: n=1..4 pass (n=4 num7 = 114+880 = 994,
        // 994-244 = 750 <= 800); n=5 num7 = 1214, 1214-244 = 970 > 800 ->
        // num3 = 5. The old (num6 - 1) / rows break fired at n=6 with no
        // ellipsis.
        assert_eq!(layout.ellipsis_at, Some(5));
        // zero.X = 994 + 50 - 114 = 930 -> X = 800 - 930 - 24 = -154.
        assert_eq!((layout.x, layout.y), (-154.0, 114.0));
        // The ellipsis row draws at num13=5, col = (5 - 1) / 1 = 4:
        // x = -154 + 220*4 = 726; y = 114 + 20 + 5*20 + 10 - 1*20*4 = 164.
        assert_eq!(buff_banner_pos(layout.x, layout.y, 20.0, 1, 5), (726.0, 164.0));
    }
}

