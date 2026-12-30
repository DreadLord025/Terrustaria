//! Life / mana / breath resources (`PlayerResourceSetsManager.cs:40-87`).
//! Ported by Task 3 of the Whole-UI P1 plan; A08-0017 added the other five
//! `PlayerResourcesSet` styles.
//!
//! Faithful port of `ClassicPlayerResourcesDisplaySet.DrawLife` (lines 33-123) and
//! `DrawMana` (lines 125-180): the classic hearts anchored to the right edge, the
//! mana-star column, the breath bubbles above the player and the source-exact
//! "Life x/y" / "Mana" labels at y = 6. The `FancyClassic` (`New`/`NewWithText`)
//! and `HorizontalBars*` sets live below (`fancy_classic_sprites` /
//! `horizontal_bars_sprites`) and are selected by the `Settings.resource_sets`
//! key through [`ResourceSet`].

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::UiPulse;
use super::text::{hud_item_text, hud_text, hud_text_width};
use crate::assets;
use crate::player::{BREATH_MAX, Player};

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

/// `Main.GUIBarsDrawInner` → `ResourceSetsManager.Draw()` → `_activeSet.Draw()`
/// (`PlayerResourceSetsManager.cs:84-87`, `Main.cs:44318-44323`): life, then
/// mana of the configured health/mana style (`resource_set` = the
/// `Settings.resource_sets` / `PlayerResourcesSet` key), then the breath
/// meter. `Default` runs `ClassicPlayerResourcesDisplaySet.Draw`;
/// `New`/`NewWithText` run `FancyClassicPlayerResourcesDisplaySet.Draw`;
/// `HorizontalBars*` run `HorizontalBarsPlayerResourcesDisplaySet.Draw`.
/// Unknown keys fall back to `"New"` (`ResourceSet::from_key`).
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
    resource_set: &str,
) {
    let Some(p) = player else { return };
    // `ClassicPlayerResourcesDisplaySet.DrawLife`/`DrawMana` both early-return
    // on `localPlayer.ghost` (`:39-42`, `:131-133`); the breath/lava meters
    // keep their own per-meter ghost gates (`Main.cs:43440`/`:43476`). K10-16.
    // `ClassicPlayerResourcesDisplaySet.Draw` runs `DrawLife(); DrawMana();`
    // (`ClassicPlayerResourcesDisplaySet.cs:26-31`); the breath bubbles are a
    // separate pass drawn AFTER the resource set (`Main.cs:43179-43184`). Sprite
    // emission order is the port's z-order, so mana must precede breath. B534-2.
    // A08-0017 — `ResourceSetsManager.Draw()` dispatches on the active set
    // (`PlayerResourceSetsManager.cs:47-54,84-87`); the FancyClassic and
    // HorizontalBars sets carry no ghost gate in the C# and draw either way.
    let set = ResourceSet::from_key(resource_set);
    match set {
        ResourceSet::Default => {
            draw_life(r, lookups, screen, p, pulse);
            draw_mana(r, lookups, screen, p, pulse);
        }
        ResourceSet::New => draw_fancy_classic(r, lookups, screen, p, pulse, false),
        ResourceSet::NewWithText => draw_fancy_classic(r, lookups, screen, p, pulse, true),
        ResourceSet::HorizontalBars
        | ResourceSet::HorizontalBarsWithText
        | ResourceSet::HorizontalBarsWithFullText => {
            draw_horizontal_bars(r, lookups, screen, p, pulse, set.text_style());
        }
    }
    draw_breath(
        r, lookups, screen, p, camera, zoom, inventory_open, options_open, fancy_ui,
    );
}

/// `ClassicPlayerResourcesDisplaySet.TryToHover`'s hit result (`:184-205`):
/// the hovered resource bar whose `CommonResourceBarMethods.Draw*MouseOver`
/// prints `stat/max`.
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
/// cursor-icon suppression bookkeeping (`ui::draw_hud`'s `DrawMouseOver` pass,
/// which passes `hover_text_claimed` as `mouse_text`).
///
/// A08-0017 — `TryToHoverOverResources` forwards to `_activeSet.TryToHover()`
/// (`PlayerResourceSetsManager.cs:79-82`): the classic hitboxes for `Default`,
/// the `FancyClassic` `_hoverLife`/`_hoverMana` boxes for `New`/`NewWithText`
/// (`FancyClassicPlayerResourcesDisplaySet.cs:314-324`) and the `HorizontalBars`
/// `_hpHovered`/`_mpHovered` boxes for the `HorizontalBars*` keys
/// (`HorizontalBarsPlayerResourcesDisplaySet.cs:256-266`). The C# latches the
/// hover flags in the frame's `Draw()`; the port recomputes the same
/// `ResourceDrawSettings` boxes from the live state (like the classic path).
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_to_hover(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    screen: Vec2,
    player: &Player,
    pulse: UiPulse,
    mouse_text: bool,
    resource_set: &str,
) -> bool {
    // `if (!Main.mouseText)` (`CommonResourceBarMethods.cs:7`, `:19`).
    if mouse_text {
        return false;
    }
    let set = ResourceSet::from_key(resource_set);
    let which = match set {
        ResourceSet::Default => {
            let heart_h = lookups
                .ui_heart
                .as_ref()
                .map_or(22.0, |s| s.height as f32); // `TextureAssets.Heart.Height()`
            resource_hover_at(mouse, screen.x, player, heart_h)
        }
        // `FancyClassicPlayerResourcesDisplaySet.TryToHover`: life first, then
        // mana (the second `Draw*MouseOver` sees `Main.mouseText` already set).
        // C0535: reuse the layout this frame's `draw` already latched; only a
        // cache miss (no preceding draw with matching state) rebuilds it.
        ResourceSet::New | ResourceSet::NewWithText => {
            let key = fancy_draw_key(
                player,
                screen.x,
                lookups,
                pulse.cursor_scale,
                matches!(set, ResourceSet::NewWithText),
            );
            if let Some(hit) = cached_sprites_hover(key, mouse) {
                hit
            } else {
                let sprites = fancy_classic_sprites(
                    player,
                    screen.x,
                    lookups,
                    pulse.cursor_scale,
                    matches!(set, ResourceSet::NewWithText),
                );
                if sprites_hover(&sprites.life, mouse) {
                    Some(ResourceHover::Life)
                } else if sprites_hover(&sprites.mana, mouse) {
                    Some(ResourceHover::Mana)
                } else {
                    None
                }
            }
        }
        // `HorizontalBarsPlayerResourcesDisplaySet.TryToHover`: the same
        // life-then-mana order over the two bar boxes.
        ResourceSet::HorizontalBars
        | ResourceSet::HorizontalBarsWithText
        | ResourceSet::HorizontalBarsWithFullText => {
            let key = horizontal_draw_key(player, screen.x, lookups, set.text_style());
            if let Some(hit) = cached_sprites_hover(key, mouse) {
                hit
            } else {
                let sprites = horizontal_bars_sprites(player, screen.x, lookups, set.text_style());
                if sprites_hover(&sprites.life, mouse) {
                    Some(ResourceHover::Life)
                } else if sprites_hover(&sprites.mana, mouse) {
                    Some(ResourceHover::Mana)
                } else {
                    None
                }
            }
        }
    };
    let Some(which) = which else {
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
/// (`Main.cs:44591-44610`): a full bubble (value >= i*per) is grey 255 /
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

/// `Main.DrawInterface_Resources_Breath`'s anchor walk (`Main.cs:44566-44583`):
/// `player.Top + (0, gfxOffY)`, the open-inventory drop (`height - 20` when
/// `screenHeight < 1000`), the world→screen zoom transform, the `-100` lift
/// when the inventory is closed (or the screen is tall), then the
/// options/fancy-UI re-anchor. Returns the screen-space anchor the bubble
/// row hangs from. `UIScale`'s `/ Main.UIScale` (`:44576`) cancels the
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
    // `Entity.Top` (`Entity.cs:86-91`): `position.X + width / 2` — the LIVE
    // width (transformation mounts shrink it: Rat 14, Pixie 8).
    let mut v = Vec2::new(p.x + p.width * 0.5, p.y + p.gfx_off_y);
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

/// `Main.DrawInterface_Resources_Breath` (`Main.cs:44551-44658`): the breath
/// bubbles above the player's head while submerged, and the lava flames
/// while the lava budget drains. The dead player draws nothing (`:44554`);
/// the `flag` suppression (`:44558-44565`) hides the bubbles while the lava
/// budget is below max AND (in lava OR breath full); the ghost gate
/// (`:44585`/`:44621`) rides the hardcore-ghost lane's `Player.ghost`.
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
    // `:44554-44557`: the dead early-return.
    if p.dead {
        return;
    }
    // `:44558-44565`: the lava-suppression flag.
    let lava_draining = p.lava_time < p.lava_max;
    let flag = lava_draining && (p.lava_wet || p.breath == BREATH_MAX);
    let anchor = breath_meter_anchor(
        p, camera, zoom, screen, inventory_open, options_open, fancy_ui,
    );
    // `:44585-44620`: the breath bubbles — `breath < breathMax && !ghost &&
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
                // `Color(num2, num2, num2, num2)` (`:44618`) — alpha rides grey.
                r.push_ui_sprite([x, y], [bw * scale, bh * scale], bubble, [t, t, t, t]);
            }
        }
    }
    // `:44621-44657`: the lava flames — `(lavaTime < lavaMax && !ghost) & flag`.
    if !((lava_draining && !p.ghost) & flag) {
        return;
    }
    let Some(flame) = lookups.hud_uv(lookups.ui_flame.as_ref()) else {
        return;
    };
    let (fw, fh) = sheet_size(lookups.ui_flame.as_ref());
    // `num7 = lavaMax / 10` (`:44625`); the gate above guarantees lavaMax > 0.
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
        // (`:44656`) — Flame and Bubble are both 22x22, so the whole flame sheet.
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

// --- A08-0017: the non-classic health/mana resource sets ---------------------

/// The six `PlayerResourceSetsManager` sets (`PlayerResourceSetsManager.cs:47-52`),
/// selected by the `PlayerResourcesSet` config key. An unknown key falls back
/// to the dictionary's first value `"New"` (`:62-70`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResourceSet {
    New,
    NewWithText,
    Default,
    HorizontalBars,
    HorizontalBarsWithText,
    HorizontalBarsWithFullText,
}

impl ResourceSet {
    /// `SetActive`'s `_sets.FirstOrDefault(pair => pair.Key == name)` walk with
    /// the `_sets.Values.First()` fallback (`PlayerResourceSetsManager.cs:62-70`).
    pub(crate) fn from_key(key: &str) -> Self {
        match key {
            "Default" => Self::Default,
            "NewWithText" => Self::NewWithText,
            "HorizontalBars" => Self::HorizontalBars,
            "HorizontalBarsWithText" => Self::HorizontalBarsWithText,
            "HorizontalBarsWithFullText" => Self::HorizontalBarsWithFullText,
            _ => Self::New,
        }
    }

    /// `HorizontalBarsPlayerResourcesDisplaySet._drawTextStyle`
    /// (`HorizontalBarsPlayerResourcesDisplaySet.cs:61-72`): 2
    /// `HorizontalBarsWithFullText`, 1 `HorizontalBarsWithText`, else 0.
    fn text_style(self) -> u8 {
        match self {
            Self::HorizontalBarsWithFullText => 2,
            Self::HorizontalBarsWithText => 1,
            _ => 0,
        }
    }
}

/// `FancyClassicPlayerResourcesDisplaySet` sheets (`:91-103`).
const FC_HEART_LEFT: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Left";
const FC_HEART_MIDDLE: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Middle";
const FC_HEART_RIGHT: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Right";
const FC_HEART_RIGHT_FANCY: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Right_Fancy";
const FC_HEART_FILL: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Fill";
const FC_HEART_FILL_HONEY: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Fill_B";
const FC_HEART_SINGLE_FANCY: &str = "UI/PlayerResourceSets/FancyClassic/Heart_Single_Fancy";
const FC_STAR_TOP: &str = "UI/PlayerResourceSets/FancyClassic/Star_A";
const FC_STAR_MIDDLE: &str = "UI/PlayerResourceSets/FancyClassic/Star_B";
const FC_STAR_BOTTOM: &str = "UI/PlayerResourceSets/FancyClassic/Star_C";
const FC_STAR_SINGLE: &str = "UI/PlayerResourceSets/FancyClassic/Star_Single";
const FC_STAR_FILL: &str = "UI/PlayerResourceSets/FancyClassic/Star_Fill";

/// `HorizontalBarsPlayerResourcesDisplaySet` sheets (`:73-81`).
const HB_HP_FILL: &str = "UI/PlayerResourceSets/HorizontalBars/HP_Fill";
const HB_HP_FILL_HONEY: &str = "UI/PlayerResourceSets/HorizontalBars/HP_Fill_Honey";
const HB_MP_FILL: &str = "UI/PlayerResourceSets/HorizontalBars/MP_Fill";
const HB_PANEL_LEFT: &str = "UI/PlayerResourceSets/HorizontalBars/Panel_Left";
const HB_HP_PANEL_MIDDLE: &str = "UI/PlayerResourceSets/HorizontalBars/HP_Panel_Middle";
const HB_HP_PANEL_RIGHT: &str = "UI/PlayerResourceSets/HorizontalBars/HP_Panel_Right";
const HB_MP_PANEL_MIDDLE: &str = "UI/PlayerResourceSets/HorizontalBars/MP_Panel_Middle";
const HB_MP_PANEL_RIGHT: &str = "UI/PlayerResourceSets/HorizontalBars/MP_Panel_Right";

/// `FancyClassicPlayerResourcesDisplaySet.PrepareFields`' fields
/// (`FancyClassicPlayerResourcesDisplaySet.cs:297-312`, built from the
/// `PlayerStatsSnapshot` ctor `PlayerStatsSnapshot.cs:19-45`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FancyClassicLayout {
    pub life_per_heart: f32,
    pub current_life: f32,
    pub life_fruit_count: i32,
    pub heart_count_row1: i32,
    pub heart_count_row2: i32,
    pub last_heart_filling_index: i32,
    pub last_heart_panel_index: i32,
    pub star_count: i32,
    pub mana_per_star: f32,
    pub current_mana: f32,
    pub last_star_filling_index: i32,
}

/// `PlayerStatsSnapshot.LifePerSegment` is the classic `life_heart_layout`
/// per-heart value, so the snapshot fields reuse that layout.
pub(crate) fn fancy_classic_layout(p: &Player) -> FancyClassicLayout {
    let (life_per_heart, _hearts, _label, life_fruit_count) =
        life_heart_layout(p.max_hp, p.stat_life_max2);
    let life_max = p.stat_life_max2 as f32;
    let heart_count_row1 = ((life_max / life_per_heart) as i32).clamp(0, 10);
    let heart_count_row2 =
        (((p.stat_life_max2 - 200) as f32 / life_per_heart) as i32).clamp(0, 10);
    let mana_per_star = MANA_PER_STAR as f32;
    let current_mana = p.mana as f32;
    FancyClassicLayout {
        life_per_heart,
        current_life: p.hp as f32,
        life_fruit_count,
        heart_count_row1,
        heart_count_row2,
        last_heart_filling_index: (p.hp as f32 / life_per_heart) as i32,
        last_heart_panel_index: heart_count_row1 + heart_count_row2 - 1,
        star_count: (p.mana_max as f32 / mana_per_star) as i32,
        mana_per_star,
        current_mana,
        last_star_filling_index: (current_mana / mana_per_star) as i32,
    }
}

/// `HorizontalBarsPlayerResourcesDisplaySet.PrepareFields`
/// (`HorizontalBarsPlayerResourcesDisplaySet.cs:177-186`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HorizontalBarsLayout {
    pub hp_segments: i32,
    pub mp_segments: i32,
    pub max_segment_count: i32,
    pub hp_fruit_count: i32,
    pub hp_percent: f32,
    pub mp_percent: f32,
}

pub(crate) fn horizontal_bars_layout(p: &Player) -> HorizontalBarsLayout {
    let (life_per_segment, _hearts, _label, hp_fruit_count) =
        life_heart_layout(p.max_hp, p.stat_life_max2);
    HorizontalBarsLayout {
        hp_segments: (p.stat_life_max2 as f32 / life_per_segment) as i32,
        mp_segments: (p.mana_max as f32 / MANA_PER_STAR as f32) as i32,
        max_segment_count: 20,
        hp_fruit_count,
        hp_percent: p.hp as f32 / p.stat_life_max2 as f32,
        mp_percent: p.mana as f32 / p.mana_max as f32,
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)` (`Utils.cs:315-343`): the
/// `from < to` arm floors `t` at `from` and caps at `to`; the descending arm
/// mirrors it; the endpoints fall through to the raw ratio.
fn lerp_value(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// One screen quad emitted by the `ResourceDrawSettings.Draw` walk
/// (`ResourceDrawSettings.cs:27-53`): the drawn sprite and the `rectangle2`
/// hover box that pass tests against `Main.MouseScreen.ToPoint()`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResourceSetSprite {
    /// Atlas name (`UI/PlayerResourceSets/...`).
    pub sheet: &'static str,
    /// Resolved sheet rect (cached once so drawing needs no per-quad
    /// `resource_sets` HashMap lookup).
    pub rect: tr_render::SheetRect,
    /// Top-left of the drawn quad (`position - origin * drawScale`).
    pub pos: [f32; 2],
    /// Drawn size (`sourceRect.Size() * drawScale`).
    pub size: [f32; 2],
    /// Source pixel rect inside the sheet (`[x, y, w, h]`).
    pub src: [i32; 4],
    /// Hover box (`[x, y, w, h]`, integer `rectangle2`).
    pub hover: [i32; 4],
}

/// The quads of the active non-classic set, split into the life pass and the
/// mana pass (`_hoverLife` / `_hoverMana`, `_hpHovered` / `_mpHovered`).
#[derive(Default)]
pub(crate) struct ResourceSetSprites {
    pub life: Vec<ResourceSetSprite>,
    pub mana: Vec<ResourceSetSprite>,
}

/// Resolved `UI/PlayerResourceSets/...` sheet rect (None when unpacked).
fn resource_sheet_rect(lookups: &assets::Lookups, name: &str) -> Option<tr_render::SheetRect> {
    lookups.resource_sets.get(name).copied()
}

/// C0535 — key of the sprite layout `draw` just produced. The C# latches
/// `_hoverLife`/`_hoverMana` inside `ResourceDrawSettings.Draw`
/// (`FancyClassicPlayerResourcesDisplaySet.cs:314-324`); the port's `draw`
/// has no mouse, so it keeps the one layout per frame here and `try_to_hover`
/// tests that layout's hover boxes instead of rebuilding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResourceDrawKey {
    set: ResourceSet,
    screen_w: u32,
    cursor_scale: u32,
    max_hp: i32,
    stat_life_max2: i32,
    hp: i32,
    mana: i32,
    mana_max: i32,
    lookups: usize,
}

fn fancy_draw_key(
    p: &Player,
    screen_w: f32,
    lookups: &assets::Lookups,
    cursor_scale: f32,
    draw_text: bool,
) -> ResourceDrawKey {
    ResourceDrawKey {
        set: if draw_text {
            ResourceSet::NewWithText
        } else {
            ResourceSet::New
        },
        screen_w: screen_w.to_bits(),
        cursor_scale: cursor_scale.to_bits(),
        max_hp: p.max_hp,
        stat_life_max2: p.stat_life_max2,
        hp: p.hp,
        mana: p.mana,
        mana_max: p.mana_max,
        lookups: lookups as *const assets::Lookups as usize,
    }
}

fn horizontal_draw_key(
    p: &Player,
    screen_w: f32,
    lookups: &assets::Lookups,
    style: u8,
) -> ResourceDrawKey {
    ResourceDrawKey {
        set: match style {
            2 => ResourceSet::HorizontalBarsWithFullText,
            1 => ResourceSet::HorizontalBarsWithText,
            _ => ResourceSet::HorizontalBars,
        },
        screen_w: screen_w.to_bits(),
        cursor_scale: 0,
        max_hp: p.max_hp,
        stat_life_max2: p.stat_life_max2,
        hp: p.hp,
        mana: p.mana,
        mana_max: p.mana_max,
        lookups: lookups as *const assets::Lookups as usize,
    }
}

thread_local! {
    static RESOURCE_DRAW_CACHE: std::cell::RefCell<Option<(ResourceDrawKey, ResourceSetSprites)>> =
        std::cell::RefCell::new(None);
}

fn store_drawn_sprites(key: ResourceDrawKey, sprites: ResourceSetSprites) {
    RESOURCE_DRAW_CACHE.with(|cell| {
        *cell.borrow_mut() = Some((key, sprites));
    });
}

/// `Some(Some(hover))`/`Some(None)` on a key hit (no rebuild), `None` on a
/// miss (caller falls back to building the layout once).
fn cached_sprites_hover(key: ResourceDrawKey, mouse: Vec2) -> Option<Option<ResourceHover>> {
    RESOURCE_DRAW_CACHE.with(|cell| {
        let cell = cell.borrow();
        let (cached_key, sprites) = cell.as_ref()?;
        if *cached_key != key {
            return None;
        }
        Some(if sprites_hover(&sprites.life, mouse) {
            Some(ResourceHover::Life)
        } else if sprites_hover(&sprites.mana, mouse) {
            Some(ResourceHover::Mana)
        } else {
            None
        })
    })
}

/// `ResourceDrawSettings.Draw`'s `rectangle2.Contains(Main.MouseScreen.ToPoint())`
/// (`ResourceDrawSettings.cs:31,43-49`): `Vector2.ToPoint` truncates toward
/// zero, `Rectangle.Contains(Point)` is inclusive left/top and exclusive
/// right/bottom.
fn hover_box_contains(hover: [i32; 4], mouse: Vec2) -> bool {
    let (x, y) = (mouse.x as i32, mouse.y as i32);
    x >= hover[0] && x < hover[0] + hover[2] && y >= hover[1] && y < hover[1] + hover[3]
}

fn sprites_hover(sprites: &[ResourceSetSprite], mouse: Vec2) -> bool {
    sprites.iter().any(|s| hover_box_contains(s.hover, mouse))
}

fn push_heart_panels(
    out: &mut Vec<ResourceSetSprite>,
    lookups: &assets::Lookups,
    count: i32,
    index_offset: i32,
    mut anchor: [f32; 2],
    last_heart_panel_index: i32,
) {
    let last = index_offset + count - 1;
    for i in 0..count {
        let idx = i + index_offset;
        // `HeartPanelDrawer` (`FancyClassicPlayerResourcesDisplaySet.cs:218-242`).
        let (sheet, offset): (&'static str, [f32; 2]) =
            if idx == last && idx == index_offset {
                (FC_HEART_SINGLE_FANCY, [-4.0, -4.0])
            } else if idx == last && last == last_heart_panel_index {
                (FC_HEART_RIGHT_FANCY, [-8.0, -4.0])
            } else if idx == last {
                (FC_HEART_RIGHT, [0.0, 0.0])
            } else if idx != index_offset {
                (FC_HEART_MIDDLE, [0.0, 0.0])
            } else {
                (FC_HEART_LEFT, [0.0, 0.0])
            };
        let Some(rect) = resource_sheet_rect(lookups, sheet) else {
            return;
        };
        let (w, h) = (rect.width as f32, rect.height as f32);
        let pos = [anchor[0] + offset[0], anchor[1] + offset[1]];
        out.push(ResourceSetSprite {
            sheet,
            rect,
            pos,
            size: [w, h],
            src: [0, 0, w as i32, h as i32],
            // `origin = 0`, `drawScale = 1`.
            hover: [pos[0] as i32, pos[1] as i32, w as i32, h as i32],
        });
        // `topLeftAnchor += OffsetPerDraw (0) + rect.Size() * UnitX`.
        anchor[0] += w;
    }
}

fn push_heart_fills(
    out: &mut Vec<ResourceSetSprite>,
    lookups: &assets::Lookups,
    l: &FancyClassicLayout,
    count: i32,
    index_offset: i32,
    mut anchor: [f32; 2],
    cursor_scale: f32,
) {
    for i in 0..count {
        let idx = i + index_offset;
        // `HeartFillingDrawer` (`FancyClassicPlayerResourcesDisplaySet.cs:244-262`).
        let sheet = if idx < l.life_fruit_count {
            FC_HEART_FILL_HONEY
        } else {
            FC_HEART_FILL
        };
        let Some(rect) = resource_sheet_rect(lookups, sheet) else {
            return;
        };
        let (w, h) = (rect.width as f32, rect.height as f32);
        let num = lerp_value(
            l.life_per_heart * idx as f32,
            l.life_per_heart * (idx + 1) as f32,
            l.current_life,
        );
        let mut scale = num;
        if idx == l.last_heart_filling_index && num > 0.0 {
            scale += cursor_scale - 1.0;
        }
        // `OffsetSpriteAnchorByTexturePercentile = (0.5, 0.5)`.
        let origin = [w * 0.5, h * 0.5];
        out.push(ResourceSetSprite {
            sheet,
            rect,
            pos: [anchor[0] - origin[0] * scale, anchor[1] - origin[1] * scale],
            size: [w * scale, h * scale],
            src: [0, 0, w as i32, h as i32],
            // `rectangle2` uses the UNSCALED `position - origin` (`:43-46`).
            hover: [
                (anchor[0] - origin[0]) as i32,
                (anchor[1] - origin[1]) as i32,
                w as i32,
                h as i32,
            ],
        });
        // `OffsetPerDraw = UnitX * 2` + `rect.Size() * UnitX`.
        anchor[0] += 2.0 + w;
    }
}

fn push_star_panels(
    out: &mut Vec<ResourceSetSprite>,
    lookups: &assets::Lookups,
    star_count: i32,
    mut anchor: [f32; 2],
) {
    let last = star_count - 1;
    for idx in 0..star_count {
        // `StarPanelDrawer` (`FancyClassicPlayerResourcesDisplaySet.cs:264-283`).
        let sheet = if idx == last && idx == 0 {
            FC_STAR_SINGLE
        } else if idx == last {
            FC_STAR_BOTTOM
        } else if idx != 0 {
            FC_STAR_MIDDLE
        } else {
            FC_STAR_TOP
        };
        let Some(rect) = resource_sheet_rect(lookups, sheet) else {
            return;
        };
        let (w, h) = (rect.width as f32, rect.height as f32);
        out.push(ResourceSetSprite {
            sheet,
            rect,
            pos: anchor,
            size: [w, h],
            src: [0, 0, w as i32, h as i32],
            hover: [anchor[0] as i32, anchor[1] as i32, w as i32, h as i32],
        });
        // `OffsetPerDraw = Zero`, `OffsetPerDrawByTexturePercentile = UnitY`.
        anchor[1] += h;
    }
}

fn push_star_fills(
    out: &mut Vec<ResourceSetSprite>,
    lookups: &assets::Lookups,
    l: &FancyClassicLayout,
    vector: [f32; 2],
    cursor_scale: f32,
) {
    let Some(rect) = resource_sheet_rect(lookups, FC_STAR_FILL) else {
        return;
    };
    let (w, h) = (rect.width as f32, rect.height as f32);
    // `TopLeftAnchor = vector + (15, 16)` (`:196`).
    let mut anchor = [vector[0] + 15.0, vector[1] + 16.0];
    for idx in 0..l.star_count {
        // `StarFillingDrawer` (`FancyClassicPlayerResourcesDisplaySet.cs:285-295`).
        let num = lerp_value(
            l.mana_per_star * idx as f32,
            l.mana_per_star * (idx + 1) as f32,
            l.current_mana,
        );
        let mut scale = num;
        if idx == l.last_star_filling_index && num > 0.0 {
            scale += cursor_scale - 1.0;
        }
        let origin = [w * 0.5, h * 0.5];
        out.push(ResourceSetSprite {
            sheet: FC_STAR_FILL,
            rect,
            pos: [anchor[0] - origin[0] * scale, anchor[1] - origin[1] * scale],
            size: [w * scale, h * scale],
            src: [0, 0, w as i32, h as i32],
            hover: [
                (anchor[0] - origin[0]) as i32,
                (anchor[1] - origin[1]) as i32,
                w as i32,
                h as i32,
            ],
        });
        // `OffsetPerDraw = UnitY * -2` + `rect.Size() * UnitY` (`:198-200`).
        anchor[1] += h - 2.0;
    }
}

/// `FancyClassicPlayerResourcesDisplaySet.DrawLifeBar`/`DrawManaBar`
/// (`FancyClassicPlayerResourcesDisplaySet.cs:115-204`): the heart panel rows,
/// the heart fill rows, the star panel column and the star fill column, in
/// that exact emission order.
pub(crate) fn fancy_classic_sprites(
    p: &Player,
    screen_w: f32,
    lookups: &assets::Lookups,
    cursor_scale: f32,
    draw_text: bool,
) -> ResourceSetSprites {
    let l = fancy_classic_layout(p);
    let mut out = ResourceSetSprites::default();
    // `new Vector2(Main.screenWidth - 300 + 4, 15f)` (`:117`); the
    // `NewWithText` label arm pushes the whole bar down by 6 (`:118-122`).
    let vector = [screen_w - 296.0, if draw_text { 21.0 } else { 15.0 }];
    for (count, index_offset, anchor) in [
        (l.heart_count_row1, 0, vector),
        (l.heart_count_row2, 10, [vector[0], vector[1] + 28.0]),
    ] {
        push_heart_panels(
            &mut out.life,
            lookups,
            count,
            index_offset,
            anchor,
            l.last_heart_panel_index,
        );
    }
    for (count, index_offset, anchor) in [
        (l.heart_count_row1, 0, [vector[0] + 15.0, vector[1] + 15.0]),
        (l.heart_count_row2, 10, [vector[0] + 15.0, vector[1] + 43.0]),
    ] {
        push_heart_fills(
            &mut out.life,
            lookups,
            &l,
            count,
            index_offset,
            anchor,
            cursor_scale,
        );
    }
    // `new Vector2(Main.screenWidth - 40, 22f)` (`:180`).
    let star_anchor = [screen_w - 40.0, 22.0];
    push_star_panels(&mut out.mana, lookups, l.star_count, star_anchor);
    push_star_fills(&mut out.mana, lookups, &l, star_anchor, cursor_scale);
    out
}

/// `HorizontalBarsPlayerResourcesDisplaySet.FillBarByValues` (`:232-248`): the
/// filled part is the RIGHT slice of the strip — `num3 = (int)(Width * (1 - num))`
/// with `num = 1 - GetLerpValue(seg*idx, seg*(idx+1), 1 - fillPercent)`, the
/// source rect `(num3, 0, Width - num3, Height)` drawn at `+num3` X.
/// Returns `(offset_x, source_rect)`.
pub(crate) fn fill_bar_by_values(
    element_index: i32,
    sprite_w: i32,
    sprite_h: i32,
    segments_count: i32,
    fill_percent: f32,
) -> (i32, [i32; 4]) {
    let num2 = 1.0 / segments_count as f32;
    let t = 1.0 - fill_percent;
    let lerp = lerp_value(
        num2 * element_index as f32,
        num2 * (element_index + 1) as f32,
        t,
    );
    let num = 1.0 - lerp;
    let num3 = (sprite_w as f32 * (1.0 - num)) as i32;
    (num3, [num3, 0, sprite_w - num3, sprite_h])
}

#[derive(Clone, Copy)]
struct HorizontalSheet {
    rect: tr_render::SheetRect,
    size: (f32, f32),
}

struct HorizontalSizes {
    left: HorizontalSheet,
    hp_mid: HorizontalSheet,
    hp_right: HorizontalSheet,
    mp_mid: HorizontalSheet,
    mp_right: HorizontalSheet,
    hp_fill: HorizontalSheet,
    honey: HorizontalSheet,
    mp_fill: HorizontalSheet,
}

fn horizontal_sheet(lookups: &assets::Lookups, name: &str) -> Option<HorizontalSheet> {
    let rect = resource_sheet_rect(lookups, name)?;
    Some(HorizontalSheet {
        rect,
        size: (rect.width as f32, rect.height as f32),
    })
}

fn horizontal_sizes(lookups: &assets::Lookups) -> Option<HorizontalSizes> {
    Some(HorizontalSizes {
        left: horizontal_sheet(lookups, HB_PANEL_LEFT)?,
        hp_mid: horizontal_sheet(lookups, HB_HP_PANEL_MIDDLE)?,
        hp_right: horizontal_sheet(lookups, HB_HP_PANEL_RIGHT)?,
        mp_mid: horizontal_sheet(lookups, HB_MP_PANEL_MIDDLE)?,
        mp_right: horizontal_sheet(lookups, HB_MP_PANEL_RIGHT)?,
        hp_fill: horizontal_sheet(lookups, HB_HP_FILL)?,
        honey: horizontal_sheet(lookups, HB_HP_FILL_HONEY)?,
        mp_fill: horizontal_sheet(lookups, HB_MP_FILL)?,
    })
}

/// `HorizontalBarsPlayerResourcesDisplaySet.Draw` (`:84-150`): the life panel
/// + fill, then the mana panel + fill, in emission order.
pub(crate) fn horizontal_bars_sprites(
    p: &Player,
    screen_w: f32,
    lookups: &assets::Lookups,
    style: u8,
) -> ResourceSetSprites {
    let l = horizontal_bars_layout(p);
    let mut out = ResourceSetSprites::default();
    // Every piece loads eagerly in the C# (`:74-81`); without one of the
    // sheets the whole set stays undrawn.
    let Some(s) = horizontal_sizes(lookups) else {
        return out;
    };
    // `num = 16; num2 = 18; num3 = Main.screenWidth - 300 - 22 + num` (`:88-90`).
    let num3 = screen_w - 300.0 - 22.0 + 16.0;
    let num2 = match style {
        2 => 18.0 + 2.0,
        1 => 18.0 + 4.0,
        _ => 18.0,
    };
    // Life panel (`:102-114`): `vector.X += (_maxSegmentCount - _hpSegmentsCount) * _panelMiddleHP.Width()`.
    let life_vector = [
        num3 + (l.max_segment_count - l.hp_segments) as f32 * s.hp_mid.size.0,
        num2,
    ];
    let mut anchor = life_vector;
    let hp_panel_count = l.hp_segments + 2;
    for idx in 0..hp_panel_count {
        // `LifePanelDrawer` (`HorizontalBarsPlayerResourcesDisplaySet.cs:188-203`).
        let (sheet, rect, offset, (w, h)): (&'static str, tr_render::SheetRect, [f32; 2], (f32, f32)) =
            if idx == hp_panel_count - 1 {
                (HB_HP_PANEL_RIGHT, s.hp_right.rect, [-16.0, -10.0], s.hp_right.size)
            } else if idx != 0 {
                (HB_HP_PANEL_MIDDLE, s.hp_mid.rect, [0.0, 0.0], s.hp_mid.size)
            } else {
                (HB_PANEL_LEFT, s.left.rect, [0.0, 0.0], s.left.size)
            };
        let pos = [anchor[0] + offset[0], anchor[1] + offset[1]];
        out.life.push(ResourceSetSprite {
            sheet,
            rect,
            pos,
            size: [w, h],
            src: [0, 0, w as i32, h as i32],
            hover: [pos[0] as i32, pos[1] as i32, w as i32, h as i32],
        });
        anchor[0] += w;
    }
    // Life fill (`:115-125`).
    let mut anchor = [life_vector[0] + 6.0, life_vector[1] + 6.0];
    for idx in 0..l.hp_segments {
        // `LifeFillingDrawer`: the honey fill covers `index >= hpSegments - hpFruitCount`.
        let (sheet, rect, (w, h)) = if idx >= l.hp_segments - l.hp_fruit_count {
            (HB_HP_FILL_HONEY, s.honey.rect, s.honey.size)
        } else {
            (HB_HP_FILL, s.hp_fill.rect, s.hp_fill.size)
        };
        let (off_x, src) =
            fill_bar_by_values(idx, w as i32, h as i32, l.hp_segments, l.hp_percent);
        let pos = [anchor[0] + off_x as f32, anchor[1]];
        out.life.push(ResourceSetSprite {
            sheet,
            rect,
            pos,
            size: [src[2] as f32, src[3] as f32],
            src,
            // `rectangle2` = sourceRect + (int)position (`ResourceDrawSettings.cs:43-46`).
            hover: [src[0] + pos[0] as i32, src[1] + pos[1] as i32, src[2], src[3]],
        });
        // `OffsetPerDraw = new Vector2(_hpFill.Width(), 0)`, percentile Zero.
        anchor[0] += s.hp_fill.size.0;
    }
    // Mana (`:127-149`): `vector2 = (num3 - 10, num2 + 24)`, shifted by the
    // spent mana segments' middle width.
    let mana_vector = [
        num3 - 10.0 + (l.max_segment_count - l.mp_segments) as f32 * s.mp_mid.size.0,
        num2 + 24.0,
    ];
    let mut anchor = mana_vector;
    let mp_panel_count = l.mp_segments + 2;
    for idx in 0..mp_panel_count {
        // `ManaPanelDrawer` (`HorizontalBarsPlayerResourcesDisplaySet.cs:205-220`).
        let (sheet, rect, offset, (w, h)): (&'static str, tr_render::SheetRect, [f32; 2], (f32, f32)) =
            if idx == mp_panel_count - 1 {
                (HB_MP_PANEL_RIGHT, s.mp_right.rect, [-16.0, -6.0], s.mp_right.size)
            } else if idx != 0 {
                (HB_MP_PANEL_MIDDLE, s.mp_mid.rect, [0.0, 0.0], s.mp_mid.size)
            } else {
                (HB_PANEL_LEFT, s.left.rect, [0.0, 0.0], s.left.size)
            };
        let pos = [anchor[0] + offset[0], anchor[1] + offset[1]];
        out.mana.push(ResourceSetSprite {
            sheet,
            rect,
            pos,
            size: [w, h],
            src: [0, 0, w as i32, h as i32],
            hover: [pos[0] as i32, pos[1] as i32, w as i32, h as i32],
        });
        anchor[0] += w;
    }
    // Mana fill (`:140-149`).
    let mut anchor = [mana_vector[0] + 6.0, mana_vector[1] + 6.0];
    for idx in 0..l.mp_segments {
        // `ManaFillingDrawer` (`:250-254`): always `_mpFill`.
        let (w, h) = s.mp_fill.size;
        let (off_x, src) =
            fill_bar_by_values(idx, w as i32, h as i32, l.mp_segments, l.mp_percent);
        let pos = [anchor[0] + off_x as f32, anchor[1]];
        out.mana.push(ResourceSetSprite {
            sheet: HB_MP_FILL,
            rect: s.mp_fill.rect,
            pos,
            size: [src[2] as f32, src[3] as f32],
            src,
            hover: [src[0] + pos[0] as i32, src[1] + pos[1] as i32, src[2], src[3]],
        });
        anchor[0] += w;
    }
    out
}

/// Whitish `Color.White` tint of every `ResourceDrawSettings.Draw` call.
const RESOURCE_SPRITE_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

fn draw_resource_sprites(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sprites: &[ResourceSetSprite],
) {
    for s in sprites {
        let uv = lookups.health_bar_uv(
            &s.rect,
            s.src[0],
            s.src[1],
            s.src[2].max(0) as u32,
            s.src[3].max(0) as u32,
        );
        r.push_ui_sprite(s.pos, s.size, uv, RESOURCE_SPRITE_WHITE);
    }
}

/// `DrawLifeBarText` (`FancyClassicPlayerResourcesDisplaySet.cs:167-176`,
/// `HorizontalBarsPlayerResourcesDisplaySet.cs:166-175`): `"Life max/max"` is
/// measured (not the `hp/max` value), the label starts half a width left of
/// `center_x` and the value ends half a width right of it, at `y`.
fn draw_life_value_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    center_x: f32,
    y: f32,
    p: &Player,
    color: [f32; 4],
) {
    let label = crate::lang::inter(0);
    let value = format!("{}/{}", p.hp, p.stat_life_max2);
    let measured = format!("{label} {}/{}", p.stat_life_max2, p.stat_life_max2);
    let total_w = hud_text_width(r, lookups, &measured, 1.0);
    hud_text(r, lookups, center_x - total_w * 0.5, y, 1.0, color, &label);
    let value_w = hud_text_width(r, lookups, &value, 1.0);
    hud_text(
        r,
        lookups,
        center_x + total_w * 0.5 - value_w,
        y,
        1.0,
        color,
        &value,
    );
}

/// `HorizontalBarsPlayerResourcesDisplaySet.DrawManaText` (`:152-164`): the
/// `"Mana:"` label + `statMana/max` value centred at `(screenWidth - 180, 65)`.
fn draw_horizontal_mana_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_w: f32,
    p: &Player,
    color: [f32; 4],
) {
    let label = format!("{}:", crate::lang::inter(2));
    let value = format!("{}/{}", p.mana, p.mana_max);
    let measured = hud_text_width(r, lookups, &format!("{label} {value}"), 1.0);
    let center_x = screen_w - 180.0;
    hud_text(r, lookups, center_x - measured * 0.5, 65.0, 1.0, color, &label);
    let value_w = hud_text_width(r, lookups, &value, 1.0);
    hud_text(
        r,
        lookups,
        center_x + measured * 0.5 - value_w,
        65.0,
        1.0,
        color,
        &value,
    );
}

/// `FancyClassicPlayerResourcesDisplaySet.Draw` (`:106-113`): the
/// `NewWithText` life label (`_drawText`, `:83-90`) then the bars.
fn draw_fancy_classic(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    p: &Player,
    pulse: UiPulse,
    draw_text: bool,
) {
    let t = pulse.text;
    let color = [t, t, t, t];
    if draw_text {
        // `vector = (screenWidth - 296, 15)`; `_drawText` moves it `+6` Y and
        // calls `DrawLifeBarText(vector + (-4, 3))`, whose own `+(130, -24)`
        // lands the text centre at `(screenWidth - 170, 0)` (`:117-122`, `:169`).
        draw_life_value_text(r, lookups, screen.x - 170.0, 0.0, p, color);
    }
    let key = fancy_draw_key(p, screen.x, lookups, pulse.cursor_scale, draw_text);
    let sprites = fancy_classic_sprites(p, screen.x, lookups, pulse.cursor_scale, draw_text);
    draw_resource_sprites(r, lookups, &sprites.life);
    draw_resource_sprites(r, lookups, &sprites.mana);
    store_drawn_sprites(key, sprites);
}

/// `HorizontalBarsPlayerResourcesDisplaySet.Draw` (`:84-150`): the style's
/// texts, then the bars. Full text (`style == 2`) also calls `DrawManaText`.
fn draw_horizontal_bars(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    p: &Player,
    pulse: UiPulse,
    style: u8,
) {
    let t = pulse.text;
    let color = [t, t, t, t];
    // `num3 = screenWidth - 300 - 22 + 16` (`:88-90`).
    let num3 = screen.x - 306.0;
    // `DrawLifeBarText` adds `(130, -20)` to its anchor, which is
    // `(num3, 20)` for full text (`:91-96`) and `(num3, 22)` for life-only
    // text (`:97-101`).
    if style == 2 {
        draw_life_value_text(r, lookups, num3 + 130.0, 0.0, p, color);
        draw_horizontal_mana_text(r, lookups, screen.x, p, color);
    } else if style == 1 {
        draw_life_value_text(r, lookups, num3 + 130.0, 2.0, p, color);
    }
    let key = horizontal_draw_key(p, screen.x, lookups, style);
    let sprites = horizontal_bars_sprites(p, screen.x, lookups, style);
    draw_resource_sprites(r, lookups, &sprites.life);
    draw_resource_sprites(r, lookups, &sprites.mana);
    store_drawn_sprites(key, sprites);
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

    /// A08-0017 — stand-in `UI/PlayerResourceSets/...` sheets in a fresh
    /// `Lookups` so the pure sprite builders run without retail content.
    fn resource_set_lookups(sizes: &[(&'static str, u32, u32)]) -> assets::Lookups {
        let mut l = assets::Lookups::default();
        for &(name, width, height) in sizes {
            l.resource_sets.insert(
                name.to_string(),
                tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                    plain_frame: (0, 0),
                },
            );
        }
        l
    }

    /// A08-0017 — `PlayerResourceSetsManager.LoadContent`/`SetActive`
    /// (`PlayerResourceSetsManager.cs:47-70`): all six keys map to their sets,
    /// an unknown key falls back to the dictionary's first value `"New"`, and
    /// `_drawTextStyle` follows the HorizontalBars config key
    /// (`HorizontalBarsPlayerResourcesDisplaySet.cs:61-72`).
    #[test]
    fn a08_0017_resource_set_dispatch_matches_manager() {
        for (key, want) in [
            ("New", ResourceSet::New),
            ("Default", ResourceSet::Default),
            (
                "HorizontalBarsWithFullText",
                ResourceSet::HorizontalBarsWithFullText,
            ),
            ("HorizontalBarsWithText", ResourceSet::HorizontalBarsWithText),
            ("HorizontalBars", ResourceSet::HorizontalBars),
            ("NewWithText", ResourceSet::NewWithText),
            ("", ResourceSet::New),
            ("garbage", ResourceSet::New),
        ] {
            assert_eq!(ResourceSet::from_key(key), want, "key {key:?}");
        }
        // The six keys `menu::RESOURCE_SET_KEYS` registers stay distinct.
        let mut seen = Vec::new();
        for key in crate::menu::RESOURCE_SET_KEYS {
            let set = ResourceSet::from_key(key);
            assert!(!seen.contains(&set), "key {key} collides");
            seen.push(set);
        }
        assert_eq!(seen.len(), 6);
        assert_eq!(ResourceSet::HorizontalBars.text_style(), 0);
        assert_eq!(ResourceSet::HorizontalBarsWithText.text_style(), 1);
        assert_eq!(ResourceSet::HorizontalBarsWithFullText.text_style(), 2);
        assert_eq!(ResourceSet::New.text_style(), 0);
        assert_eq!(ResourceSet::NewWithText.text_style(), 0);
        assert_eq!(ResourceSet::Default.text_style(), 0);
    }

    /// A08-0017 — `FancyClassicPlayerResourcesDisplaySet.PrepareFields`
    /// (`FancyClassicPlayerResourcesDisplaySet.cs:297-312`): row counts clamp
    /// to 10, `_heartCountRow2` subtracts 200, `_lastHeartPanelIndex` is
    /// `row1 + row2 - 1`, and the filling indices are `(int)(current / per)`.
    #[test]
    fn a08_0017_fancy_classic_layout_matches_prepare_fields() {
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        p.max_hp = 100;
        p.stat_life_max2 = 100;
        p.hp = 73;
        p.mana = 40;
        p.mana_max = 60;
        let l = fancy_classic_layout(&p);
        assert_eq!(l.life_per_heart, 20.0);
        assert_eq!(l.life_fruit_count, 0);
        assert_eq!((l.heart_count_row1, l.heart_count_row2), (5, 0));
        assert_eq!(l.last_heart_panel_index, 4);
        assert_eq!(l.last_heart_filling_index, 3);
        assert_eq!(l.star_count, 3);
        assert_eq!(l.mana_per_star, 20.0);
        assert_eq!(l.last_star_filling_index, 2);
        // 220 max: row1 clamps at 10, row2 = (220-200)/20 = 1, last panel 10.
        p.max_hp = 220;
        p.stat_life_max2 = 220;
        p.hp = 220;
        let l = fancy_classic_layout(&p);
        assert_eq!((l.heart_count_row1, l.heart_count_row2), (10, 1));
        assert_eq!(l.last_heart_panel_index, 10);
        assert_eq!(l.last_heart_filling_index, 11);
        // 500 max: 20 Life Fruit, perHeart 25, 20 hearts (both rows clamp 10).
        p.max_hp = 500;
        p.stat_life_max2 = 500;
        p.hp = 500;
        let l = fancy_classic_layout(&p);
        assert_eq!(l.life_per_heart, 25.0);
        assert_eq!(l.life_fruit_count, 20);
        assert_eq!((l.heart_count_row1, l.heart_count_row2), (10, 10));
        assert_eq!(l.last_heart_panel_index, 19);
        assert_eq!(l.last_heart_filling_index, 20);
    }

    /// A08-0017 — the `FancyClassic` walk (`DrawLifeBar`/`DrawManaBar`,
    /// `FancyClassicPlayerResourcesDisplaySet.cs:115-204`,
    /// `ResourceDrawSettings.cs:27-53`): panel offsets/advances, the unscaled
    /// fill hover box, the partial-heart scale, the star column pitch and the
    /// `rectangle2 = sourceRect + (int)position` hover rule.
    #[test]
    fn a08_0017_fancy_classic_sprites_and_hover_boxes() {
        let lookups = resource_set_lookups(&[
            (FC_HEART_LEFT, 24, 22),
            (FC_HEART_MIDDLE, 20, 22),
            (FC_HEART_RIGHT, 28, 22),
            (FC_HEART_RIGHT_FANCY, 30, 26),
            (FC_HEART_SINGLE_FANCY, 34, 28),
            (FC_HEART_FILL, 22, 20),
            (FC_HEART_FILL_HONEY, 22, 20),
            (FC_STAR_TOP, 18, 16),
            (FC_STAR_MIDDLE, 18, 14),
            (FC_STAR_BOTTOM, 18, 18),
            (FC_STAR_SINGLE, 20, 20),
            (FC_STAR_FILL, 16, 16),
        ]);
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        p.max_hp = 100;
        p.stat_life_max2 = 100;
        p.hp = 73;
        p.mana = 40;
        p.mana_max = 60;
        let s = fancy_classic_sprites(&p, 1600.0, &lookups, 1.0, false);
        assert_eq!((s.life.len(), s.mana.len()), (10, 6));

        // Row 1 hearts start at screenWidth - 296 = 1304, y 15; the last panel
        // (`idx == last == _lastHeartPanelIndex` 4) is Heart_Right_Fancy at
        // anchor + (-8, -4).
        assert_eq!(s.life[0].sheet, FC_HEART_LEFT);
        assert_eq!((s.life[0].pos, s.life[0].size), ([1304.0, 15.0], [24.0, 22.0]));
        assert_eq!(s.life[1].sheet, FC_HEART_MIDDLE);
        assert_eq!(s.life[1].pos, [1328.0, 15.0]);
        assert_eq!(s.life[3].pos, [1368.0, 15.0]);
        assert_eq!(s.life[4].sheet, FC_HEART_RIGHT_FANCY);
        assert_eq!((s.life[4].pos, s.life[4].size), ([1380.0, 11.0], [30.0, 26.0]));
        assert_eq!(s.life[4].hover, [1380, 11, 30, 26]);

        // Fills start at vector + (15, 15) = (1319, 30), origin (11, 10),
        // advance 2 + 22 = 24. Heart 3 (index 3 == last filling) is 65% full
        // at 73/100 HP; heart 4 is empty (scale 0) but keeps its unscaled box.
        assert_eq!(s.life[5].sheet, FC_HEART_FILL);
        assert_eq!(s.life[5].pos, [1308.0, 20.0]);
        assert_eq!(s.life[5].hover, [1308, 20, 22, 20]);
        assert_eq!(s.life[8].pos, [1391.0 - 11.0 * 0.65, 30.0 - 10.0 * 0.65]);
        assert_eq!(s.life[8].size, [22.0 * 0.65, 20.0 * 0.65]);
        assert_eq!(s.life[8].hover, [1380, 20, 22, 20]);
        assert_eq!(s.life[9].pos, [1415.0, 30.0]);
        assert_eq!(s.life[9].size, [0.0, 0.0]);
        assert_eq!(s.life[9].hover, [1404, 20, 22, 20]);

        // Mana panel at (screenWidth - 40, 22), advancing by each sprite's
        // height (18x16, 18x14, 18x18); three stars for 60 mana.
        assert_eq!(s.mana[0].sheet, FC_STAR_TOP);
        assert_eq!(s.mana[0].pos, [1560.0, 22.0]);
        assert_eq!(s.mana[1].sheet, FC_STAR_MIDDLE);
        assert_eq!(s.mana[1].pos, [1560.0, 38.0]);
        assert_eq!(s.mana[2].sheet, FC_STAR_BOTTOM);
        assert_eq!(s.mana[2].pos, [1560.0, 52.0]);
        // Star fills at (1575, 38), origin (8, 8), advance y += 16 - 2 = 14;
        // 40 mana fills stars 0 and 1, star 2 is empty (`drawScale` 0 applies
        // to both axes, so the empty star has a 0x0 quad; its hover box stays
        // the unscaled 16x16).
        assert_eq!(s.mana[3].pos, [1567.0, 30.0]);
        assert_eq!(s.mana[4].pos, [1567.0, 44.0]);
        assert_eq!(s.mana[5].size, [0.0, 0.0]);
        assert_eq!(s.mana[5].hover, [1567, 58, 16, 16]);

        // `rectangle2.Contains(ToPoint())`: inclusive left/top, exclusive
        // right/bottom, integer truncation.
        assert!(sprites_hover(&s.life, Vec2::new(1304.0, 15.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1303.9, 15.0)));
        assert!(sprites_hover(&s.life, Vec2::new(1409.9, 15.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1410.0, 15.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1380.0, 10.9)));
        assert!(sprites_hover(&s.life, Vec2::new(1329.9, 39.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1330.0, 39.0)));
        // Empty heart 4 / star 2 still own their unscaled hover boxes.
        assert!(sprites_hover(&s.life, Vec2::new(1415.0, 39.0)));
        assert!(sprites_hover(&s.mana, Vec2::new(1567.0, 58.0)));
        assert!(!sprites_hover(&s.mana, Vec2::new(1567.0, 74.0)));
        assert!(!sprites_hover(&s.mana, Vec2::new(1559.9, 22.0)));
        // No sheets, no sprites (and no hover).
        let empty = assets::Lookups::default();
        assert!(fancy_classic_sprites(&p, 1600.0, &empty, 1.0, false)
            .life
            .is_empty());
        // `NewWithText` (`_drawText`): the whole life bar drops 6 px (`:120`),
        // the mana column is untouched (`:180`).
        let t = fancy_classic_sprites(&p, 1600.0, &lookups, 1.0, true);
        assert_eq!(t.life[0].pos, [1304.0, 21.0]);
        assert_eq!(t.life[5].pos, [1308.0, 26.0]);
        assert_eq!(t.mana[0].pos, [1560.0, 22.0]);
    }

    /// A08-0017 — `HorizontalBarsPlayerResourcesDisplaySet.Draw` (`:84-150`)
    /// and `FillBarByValues` (`:232-248`): segment pitch, right-aligned fill
    /// slices, the `sourceRect + (int)position` hover box, the per-style
    /// y offsets and the honey (Life-Fruit) fill selection.
    #[test]
    fn a08_0017_horizontal_bars_sprites_and_fill_slices() {
        // `FillBarByValues`: fillPercent 0.5 over 5 segments -> 0.6..0.8 is
        // 0.5 filled, 1..2 full, 3..4 empty. The partially filled segment
        // truncates: in f32 `(0.5 - 0.4f) / (0.6f - 0.4f)` lands just under
        // 0.5, so `(int)(8 * lerp)` is 3 (the C# expression has the same
        // rounding/truncation).
        assert_eq!(fill_bar_by_values(0, 8, 20, 5, 0.5), (8, [8, 0, 0, 20]));
        assert_eq!(fill_bar_by_values(2, 8, 20, 5, 0.5), (3, [3, 0, 5, 20]));
        assert_eq!(fill_bar_by_values(3, 8, 20, 5, 0.5), (0, [0, 0, 8, 20]));
        assert_eq!(fill_bar_by_values(0, 8, 20, 5, 1.0), (0, [0, 0, 8, 20]));
        assert_eq!(fill_bar_by_values(4, 8, 20, 5, 0.0), (8, [8, 0, 0, 20]));

        let lookups = resource_set_lookups(&[
            (HB_PANEL_LEFT, 8, 32),
            (HB_HP_PANEL_MIDDLE, 8, 32),
            (HB_HP_PANEL_RIGHT, 24, 42),
            (HB_MP_PANEL_MIDDLE, 8, 24),
            (HB_MP_PANEL_RIGHT, 24, 30),
            (HB_HP_FILL, 8, 20),
            (HB_HP_FILL_HONEY, 8, 20),
            (HB_MP_FILL, 8, 12),
        ]);
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        p.max_hp = 100;
        p.stat_life_max2 = 100;
        p.hp = 50;
        p.mana = 20;
        p.mana_max = 40;
        let l = horizontal_bars_layout(&p);
        assert_eq!(
            (l.hp_segments, l.mp_segments, l.max_segment_count, l.hp_fruit_count),
            (5, 2, 20, 0)
        );
        assert_eq!((l.hp_percent, l.mp_percent), (0.5, 0.5));

        let s = horizontal_bars_sprites(&p, 1600.0, &lookups, 0);
        // Life: 7 panels (5 segments + 2) + 5 fills; mana: 4 panels + 2 fills.
        assert_eq!((s.life.len(), s.mana.len()), (12, 6));
        // num3 = screenWidth - 306 = 1294; life vector x = 1294 + (20-5)*8 = 1414, y 18.
        assert_eq!(s.life[0].sheet, HB_PANEL_LEFT);
        assert_eq!(s.life[0].pos, [1414.0, 18.0]);
        assert_eq!(s.life[1].sheet, HB_HP_PANEL_MIDDLE);
        assert_eq!(s.life[1].pos, [1422.0, 18.0]);
        // Right panel at anchor (1462, 18) + (-16, -10).
        assert_eq!(s.life[6].sheet, HB_HP_PANEL_RIGHT);
        assert_eq!(s.life[6].pos, [1446.0, 8.0]);
        assert_eq!(s.life[6].hover, [1446, 8, 24, 42]);
        // Fill anchor = vector + (6, 6) = (1420, 24), 8 px per segment.
        assert_eq!((s.life[7].sheet, s.life[7].pos), (HB_HP_FILL, [1428.0, 24.0]));
        assert_eq!(s.life[7].src, [8, 0, 0, 20]);
        assert_eq!(s.life[9].src, [3, 0, 5, 20]);
        assert_eq!((s.life[9].pos, s.life[9].size), ([1439.0, 24.0], [5.0, 20.0]));
        // Hover box = sourceRect.X/Y + (int)position (ResourceDrawSettings.cs:43-46).
        assert_eq!(s.life[9].hover, [1442, 24, 5, 20]);
        assert_eq!(s.life[10].pos, [1444.0, 24.0]);
        assert_eq!(s.life[10].hover, [1444, 24, 8, 20]);
        // Mana: vector2 = (1294 - 10 + (20-2)*8, 18 + 24) = (1428, 42);
        // right panel at anchor (1452, 42) + (-16, -6).
        assert_eq!(s.mana[0].pos, [1428.0, 42.0]);
        assert_eq!(s.mana[1].sheet, HB_MP_PANEL_MIDDLE);
        assert_eq!(s.mana[2].pos, [1444.0, 42.0]);
        assert_eq!(s.mana[3].sheet, HB_MP_PANEL_RIGHT);
        assert_eq!(s.mana[3].pos, [1436.0, 36.0]);
        // Mana fill anchor = (1434, 48), 8 px per segment.
        assert_eq!(s.mana[4].pos, [1442.0, 48.0]);
        assert_eq!(s.mana[4].src, [8, 0, 0, 12]);
        assert_eq!(s.mana[5].src, [0, 0, 8, 12]);
        assert_eq!((s.mana[5].pos, s.mana[5].size), ([1442.0, 48.0], [8.0, 12.0]));

        // Hover containment: inclusive left/top, exclusive right/bottom.
        // `s.mana[5]` is the unclipped second mana segment (source 0,0,8,12).
        assert_eq!(s.mana[5].sheet, HB_MP_FILL);
        assert_eq!(s.mana[5].hover, [1442, 48, 8, 12]);
        assert!(sprites_hover(&s.mana, Vec2::new(1442.0, 59.9)));
        assert!(!sprites_hover(&s.mana, Vec2::new(1441.9, 70.0)));
        assert!(sprites_hover(&s.life, Vec2::new(1414.0, 18.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1413.9, 18.0)));
        assert!(sprites_hover(&s.life, Vec2::new(1469.9, 8.0)));
        assert!(!sprites_hover(&s.life, Vec2::new(1470.0, 8.0)));

        // Style y offsets: `num2` is 20 for full text and 22 for life text.
        let full = horizontal_bars_sprites(&p, 1600.0, &lookups, 2);
        assert_eq!(full.life[0].pos, [1414.0, 20.0]);
        assert_eq!(full.mana[0].pos, [1428.0, 44.0]);
        let life_text = horizontal_bars_sprites(&p, 1600.0, &lookups, 1);
        assert_eq!(life_text.life[0].pos, [1414.0, 22.0]);
        assert_eq!(life_text.mana[0].pos, [1428.0, 46.0]);

        // 420 max: 4 gold Life-Fruit hearts (hpFruitCount 4, 20 segments) ->
        // the last 4 fill segments draw `HP_Fill_Honey`, the first 16 `HP_Fill`.
        p.max_hp = 420;
        p.stat_life_max2 = 420;
        p.hp = 420;
        let s = horizontal_bars_sprites(&p, 1600.0, &lookups, 0);
        let honey = s.life.iter().filter(|x| x.sheet == HB_HP_FILL_HONEY).count();
        let plain = s.life.iter().filter(|x| x.sheet == HB_HP_FILL).count();
        assert_eq!((honey, plain), (4, 16));
        // No sheets -> the whole set stays undrawn.
        let empty = assets::Lookups::default();
        assert!(horizontal_bars_sprites(&p, 1600.0, &empty, 0).life.is_empty());
    }

    /// C0535 — `draw` latches the resource-set layout once and `try_to_hover`
    /// reads its hover boxes from the cache keyed by set/player/screen instead
    /// of rebuilding `fancy_classic_sprites`/`horizontal_bars_sprites`; the
    /// resolved sheet rect rides each sprite so drawing needs no per-quad
    /// `resource_sets` HashMap lookup.
    #[test]
    fn a5_c0535_resource_hover_reuses_drawn_layout() {
        let lookups = resource_set_lookups(&[
            (FC_HEART_LEFT, 24, 22),
            (FC_HEART_MIDDLE, 20, 22),
            (FC_HEART_RIGHT, 28, 22),
            (FC_HEART_RIGHT_FANCY, 30, 26),
            (FC_HEART_SINGLE_FANCY, 34, 28),
            (FC_HEART_FILL, 22, 20),
            (FC_HEART_FILL_HONEY, 22, 20),
            (FC_STAR_TOP, 18, 16),
            (FC_STAR_MIDDLE, 18, 14),
            (FC_STAR_BOTTOM, 18, 18),
            (FC_STAR_SINGLE, 20, 20),
            (FC_STAR_FILL, 16, 16),
        ]);
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = Player::spawn(&world);
        p.max_hp = 100;
        p.stat_life_max2 = 100;
        p.hp = 73;
        p.mana = 40;
        p.mana_max = 60;
        let key = fancy_draw_key(&p, 1600.0, &lookups, 1.0, false);
        let sprites = fancy_classic_sprites(&p, 1600.0, &lookups, 1.0, false);
        assert_eq!(sprites.life[0].rect.width, 24);
        assert_eq!(sprites.mana[0].rect.width, 18);
        let life_hover = sprites.life[0].hover;
        let mana_hover = sprites.mana[0].hover;
        store_drawn_sprites(key, sprites);
        let life_pt = Vec2::new(life_hover[0] as f32, life_hover[1] as f32);
        let mana_pt = Vec2::new(mana_hover[0] as f32, mana_hover[1] as f32);
        assert_eq!(
            cached_sprites_hover(key, life_pt),
            Some(Some(ResourceHover::Life))
        );
        assert_eq!(
            cached_sprites_hover(key, mana_pt),
            Some(Some(ResourceHover::Mana))
        );
        assert_eq!(cached_sprites_hover(key, Vec2::new(0.0, 0.0)), Some(None));
        // A different cursor scale / screen / player state misses the cache.
        let other_key = fancy_draw_key(&p, 1600.0, &lookups, 1.5, false);
        assert_eq!(cached_sprites_hover(other_key, life_pt), None);
        p.hp = 40;
        let changed = fancy_draw_key(&p, 1600.0, &lookups, 1.0, false);
        assert_eq!(cached_sprites_hover(changed, life_pt), None);

        // Same latch for the HorizontalBars set.
        let h_lookups = resource_set_lookups(&[
            (HB_PANEL_LEFT, 8, 32),
            (HB_HP_PANEL_MIDDLE, 8, 32),
            (HB_HP_PANEL_RIGHT, 24, 42),
            (HB_MP_PANEL_MIDDLE, 8, 24),
            (HB_MP_PANEL_RIGHT, 24, 30),
            (HB_HP_FILL, 8, 20),
            (HB_HP_FILL_HONEY, 8, 20),
            (HB_MP_FILL, 8, 12),
        ]);
        let h_key = horizontal_draw_key(&p, 1600.0, &h_lookups, 0);
        let mut h_sprites = horizontal_bars_sprites(&p, 1600.0, &h_lookups, 0);
        h_sprites.life.truncate(1);
        h_sprites.mana.clear();
        let h_hover = h_sprites.life[0].hover;
        store_drawn_sprites(h_key, h_sprites);
        assert_eq!(
            cached_sprites_hover(
                h_key,
                Vec2::new(h_hover[0] as f32, h_hover[1] as f32)
            ),
            Some(Some(ResourceHover::Life))
        );
        RESOURCE_DRAW_CACHE.with(|c| *c.borrow_mut() = None);

        // The draw pass reads the sprite's stored rect, not a HashMap lookup.
        let src = include_str!("resources.rs").replace("\r\n", "\n");
        let start = src.find("fn draw_resource_sprites(").expect("draw_resource_sprites");
        let end = src[start..].find("\n}\n").expect("end") + start;
        let body = &src[start..end];
        assert!(body.contains("&s.rect"), "{body}");
        assert!(!body.contains("resource_sets.get"), "{body}");
    }
}

/// `Main.DrawInterface_Resources_Buffs`'s slot layout (`Main.cs:44347-44367`):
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

/// `Lang.LocalizedDuration` (`Lang.cs:1191-1282`) with the call's
/// `(abbreviated: true, showAllAvailableUnits: false)`: the biggest unit
/// wins and the running remainder ceilings into it (`time > 1 day` →
/// `days + 1`). The `Misc.Short*` keys ride the localized json.
pub(crate) fn localized_duration(seconds: i32) -> String {
    localized_duration_full(seconds, true)
}

/// `Lang.LocalizedDuration` (`Lang.cs:1191-1282`) with
/// `showAllAvailableUnits: false` and the culture-driven abbreviation
/// (`:1194`: `abbreviated |= !English.IsActive`) — the map's death-marker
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

/// `Main.TryGetBuffTime` (`Main.cs:44436-44450`): the duration-text gate —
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

/// `Main.GetBuffTooltip` (`Main.cs:44393-44434`): the buff description with
/// its per-buff overrides. The three WellFed tiers swap to their `_Expert`
/// rows under `Main.expertMode`. The `ManaSickness` (94) arm appends
/// `(int)(manaSickReduction * 100f) + 1` percent (`:44422`) and `ManaHeat`
/// (396) appends `(int)(Math.Ceiling(manaHeat * 100f) - 100.0)` percent
/// (`:44428`) — both fields now exist on the port's Player (i19/i52), so
/// the S1-E-6 documented drops are closed (W4-c26 + the W4-f12 final
/// census, composed here). The 94 arm's `DebugOptions.ManaPotionDelay`
/// early-return (`:44418-44420`) is constants-off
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
        // `:44422` — the C# string-concats the int then a literal "%"; the
        // truncating cast is `as i32`, the `+ 1` rides AFTER it.
        94 => format!("{text}{}%", (p.mana_sick_reduction * 100.0) as i32 + 1),
        // `:44428` — `manaHeat * 100f` multiplies in f32, `Math.Ceiling`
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
        // `Main.cs:44352-44360`: the first row `32 + i*38` at y 76, the wrap
        // resets x and steps y by 50.
        assert_eq!(buff_slot_pos(0), [32.0, 76.0]);
        assert_eq!(buff_slot_pos(10), [32.0 + 10.0 * 38.0, 76.0]);
        assert_eq!(buff_slot_pos(11), [32.0, 126.0]);
        assert_eq!(buff_slot_pos(12), [70.0, 126.0]);
    }

    #[test]
    fn localized_duration_ceilings_the_running_remainder() {
        // `Lang.cs:1191-1282` with (abbreviated, showAll=false): the biggest
        // unit wins, `time > 1 unit` bumps the count.
        assert!(localized_duration(30).starts_with("30 "), "s: {}", localized_duration(30));
        assert!(localized_duration(90).starts_with("2 "), "m+1: {}", localized_duration(90));
        assert!(localized_duration(3600).starts_with("1 "), "h: {}", localized_duration(3600));
        assert!(localized_duration(5400).starts_with("2 "), "h+1: {}", localized_duration(5400));
        assert!(localized_duration(86_400 * 2 + 1).starts_with("3 "), "d+1: {}", localized_duration(86_400 * 2 + 1));
    }

    /// W4-f29 — `Lang.cs:1191-1282` LocalizedDuration's largest-unit +
    /// round-up, adapted onto `localized_duration_full` (the death hover's
    /// `(abbreviated: false, showAllAvailableUnits: false)` call,
    /// `Main.cs:57297`/`:57518`); the process-global LanguageManager takes the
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
        // The W4-f12 final buff-time census (`Main.cs:44461-44469` →
        // `Lang.LocalizedDuration`, `Lang.cs:1191-1282`): the text is the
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
        // The >2-tick gate (`:44466`): 2 ticks print nothing, 3 print "0 s"
        // (3/60 = 0 whole seconds — the C# prints `0 <ShortSeconds>` too).
        let world = tr_core::World::new("t".into(), 10, 10);
        let mut p = crate::player::Player::spawn(&world);
        p.buffs.buff_type[0] = 5; // Ironskin — no handler, no hide gate
        for (ticks, want) in [(0, None), (2, None), (3, Some(0)), (120, Some(2))] {
            p.buffs.buff_time[0] = ticks;
            let got = try_get_buff_time(&p, 0, false).filter(|t| *t > 2).map(|t| t / 60);
            assert_eq!(got, want, "ticks {ticks}");
        }
        // The handler counter beats the duration (`:44462-44465`): buff 64
        // with an owned projectile prints xN even at 3 ticks.
        p.buffs.buff_type[0] = 64;
        p.buffs.buff_time[0] = 3;
        p.owned_projectile_counts[266] = 2;
        assert_eq!(buff_text(&p, 0).as_deref(), Some("x2"));
        // Buff 64 is in `Main.buffNoTimeDisplay` (`Main.cs:9374`), so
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
        // `Main.GetBuffTooltip` (`Main.cs:44393-44434`): the three fed tiers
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
        // (`Main.cs:44422`/`:44428`, W4-c26 + the W4-f12 final census):
        // 396's resting `manaHeat = 1` ceils to exactly 100, so the
        // appended text is "0%" — not a bare description.
        assert_eq!(
            buff_tooltip(&p, 396),
            format!("{}0%", crate::lang::buff_description(396))
        );
    }

    /// W4-c26 — `Main.GetBuffTooltip`'s two player-computed percent arms
    /// (`Main.cs:44422`/`:44428`), the S1-E-6 drops closed now that i19/i52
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
        // `:44422` — `(int)(manaSickReduction * 100f) + 1`, the +1 AFTER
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
        // `:44428` — `(int)(Math.Ceiling(manaHeat * 100f) - 100.0)`:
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
    /// (`Main.cs:44461-44469`): the counter wins, else the over-2-tick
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
        // (`:44462-44465` before `:44466`) — 64 is also in the
        // no-time-display set, so the counter is its ONLY text.
        p.buffs.buff_type[0] = 64;
        p.buffs.buff_time[0] = 6000;
        p.owned_projectile_counts[266] = 2;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("x2"));
        // Counter back to zero: 64's duration stays hidden (the
        // `buffNoTimeDisplay` gate, `:9374`).
        p.owned_projectile_counts[266] = 0;
        assert_eq!(buff_icon_text(&p, 0, false), None);
        // A timed buff (1, ObsidianSkin) falls to the duration: 6000 ticks
        // / 60 = 100 s → "2 m" (the ceiling bump, `Lang.cs:1245-1268`).
        p.buffs.buff_type[0] = 1;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("2 m"));
        // 2 ticks or fewer: no text (`:44466`'s `> 2`).
        p.buffs.buff_time[0] = 2;
        assert_eq!(buff_icon_text(&p, 0, false), None);
        // 3 ticks: 3/60 = 0 s → "0 s" — the vanilla draws the zero.
        p.buffs.buff_time[0] = 3;
        assert_eq!(buff_icon_text(&p, 0, false).as_deref(), Some("0 s"));
        // The TryGetBuffTime gates hide it: OnFire (24) sub-10 under the
        // vampire seed (`:44442-44445`).
        p.buffs.buff_type[0] = 24;
        p.buffs.buff_time[0] = 9;
        assert_eq!(buff_icon_text(&p, 0, true), None);
        assert!(buff_icon_text(&p, 0, false).is_some(), "no seed, no hide");
    }

    /// W4-c26 — the hover block's name read (`Main.cs:44376`):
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

    /// W4-c26 — the cancel hit-test (`Main.cs:44474`) rides the shared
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
        assert_eq!(a, Vec2::new(100.0 + p.width * 0.5 + 400.0, 203.0 + 300.0 - 100.0));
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

