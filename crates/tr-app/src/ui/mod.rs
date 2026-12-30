//! In-game HUD: hotbar / open inventory, selected-item name, the item carried on the
//! cursor, hearts and breath, and the boss bar.

pub mod achievements;
pub mod achievement_advisor;
pub mod bars;
pub mod builder_toggles;
pub(crate) mod bestiary;
pub(crate) mod bestiary_draw_offsets;
pub(crate) mod bestiary_hover;
pub(crate) mod bestiary_screen;
pub(crate) mod bestiary_screen_draw;
pub(crate) mod emotes;
pub mod framework;
pub mod cards;
pub mod char_creation;
pub mod char_select;
pub mod chrome_elements;
pub mod clipboard;
pub(crate) mod chest;
pub(crate) mod chat_portrait;
pub(crate) mod chat_portrait_data;
#[cfg(test)]
mod chat_portrait_tests;
pub(crate) mod chat_overhead;
pub mod chrome;
pub(crate) mod coin_slot;
pub(crate) mod savings;
pub mod color;
pub mod crafting;
pub mod creative_powers;
pub mod creative_display;
pub mod creative_items;
pub mod crafting_grid;
pub mod cursor;
pub mod debug_items;
pub mod debug_commands;
pub mod debug_loadouts;
pub mod elements;
pub(crate) mod glow;
pub(crate) mod hair_window;
pub mod ingame_options;
pub mod housing;
pub mod images;
pub mod inv_pulse;
pub mod inventory;
pub mod item_collection;
pub(crate) mod interact_icon;
pub mod journey;
pub mod loadout;
pub mod keybinding_rows;
pub mod keyboard;
pub mod layers;
pub mod manage_controls;
pub mod minimap;
pub mod notifications;
pub(crate) mod npc_chat;
pub mod panel;
pub mod particles;
pub mod pointer;
pub mod reports;
pub mod progress;
pub mod resource_packs;
pub(crate) mod reforge;
pub mod resources;
pub(crate) mod resource_pack_info;
pub mod save_list;
pub mod search_bar;
pub mod sliders;
pub mod select_hit;
pub(crate) mod shop_happiness;
pub mod slot;
pub mod snap;
pub mod state_stack;
pub mod sortable;
pub mod state_root;
pub mod text;
pub(crate) mod text_wrap;
// a12-s15-1 — `text_box.rs` (a third, unwired `UITextBox` copy) is retired
// from the build: the live ports are `ui::keyboard::TextField` /
// `KeyboardState`. The file stays on disk only because `anchors.txt`
// (rows 1251/2539) pins its `pub struct TextBox` marker; deleting it needs
// the same-commit anchor update.
pub mod text_panels;
pub mod text_wrapping_test;
pub mod tooltip;
pub mod tooltip_lines2;
pub(crate) mod tooltip_sets;
pub mod uistate;
pub mod secret_seeds_list;
pub mod workshop_rows;
pub(crate) mod workshop_hub;
pub(crate) mod workshop_kit;
pub(crate) mod workshop_publish;
pub mod world_creation;
pub mod world_creation_advanced;
pub(crate) mod world_load;
pub mod world_select;
pub mod wires_ui;
pub mod workshop_publish_info;
pub mod world_hover;
pub mod worldgen_debug;
pub mod worldgen_debug_elements;
pub mod worldgen_pass_icons;

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use crate::assets;
use crate::inv;
use crate::settings::Settings;
use crate::item::{HOTBAR, INV, ItemSlot, EMPTY_SLOT};
use crate::player::Player;

/// The shared rect hit-test: XNA `Rectangle.Contains(Point)` as the UI reads it
/// (`UIElement.cs:360-363`'s `ContainsPoint`, `UIColoredSlider.cs:110`,
/// `IngameOptions.cs:1557`): inclusive left/top edges, exclusive right/bottom.
/// The one copy behind every screen's click table and hover test — the former
/// per-screen `in_rect` / `rect_hover` / `contains` / `inside` duplicates.
///
/// Two source sites differ and keep their own comparisons: the HSL rows'
/// open-on-every-edge test is [`in_rect_strict`], and the inventory grid's
/// `Main.cs:42539` comparison is inclusive on the right/bottom too
/// (`inventory::hit_test`).
pub(crate) fn in_rect(mouse: Vec2, rect: [f32; 4]) -> bool {
    // `UIElement.ContainsPoint` (`UIElement.cs:360-363`) tests
    // `_dimensions.ToRectangle().Contains(point.ToPoint())`: BOTH the rect and
    // the point truncate to ints first (`CalculatedStyle.cs:15-18`). K10-26.
    let x = rect[0].trunc();
    let y = rect[1].trunc();
    let w = rect[2].trunc();
    let h = rect[3].trunc();
    let px = mouse.x.trunc();
    let py = mouse.y.trunc();
    px >= x && px < x + w && py >= y && py < y + h
}

/// [`in_rect`] under the source's int spelling: `UIElement.ContainsPoint`
/// builds `_dimensions.ToRectangle()` (the `(int)` casts of
/// `CalculatedStyle.ToRectangle`, `CalculatedStyle.cs:15-18`) and compares a
/// `Point((int)MouseScreen.X, (int)MouseScreen.Y)` (`UIElement.cs:360-363`,
/// `Main.cs:2944`). Both helpers truncate the rect and the point first, so
/// this is behaviourally identical to [`in_rect`] for UI coordinates; the
/// `framework` hit test keeps this name.
pub(crate) fn in_rect_i32(mouse: Vec2, rect: [f32; 4]) -> bool {
    in_rect(mouse, rect)
}

/// The strict four-side variant of [`in_rect`] — open on every edge — the HSL
/// colour rows' hit test (`Main.cs:52521` and the row twins: `mouseX > num53 -
/// 4 && mouseX < num53 + Hue.Width() + 4 && ...`).
pub(crate) fn in_rect_strict(mouse: Vec2, rect: [f32; 4]) -> bool {
    mouse.x > rect[0]
        && mouse.x < rect[0] + rect[2]
        && mouse.y > rect[1]
        && mouse.y < rect[1] + rect[3]
}

/// One atlas sprite stretched over `dst` from the whole `sheet` — the shared
/// `push_ui_sprite` over the atlas UVs (the former per-screen `push_whole`
/// copies of `char_select` / `world_select` / `char_creation`).
pub(crate) fn push_whole(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: &SheetRect,
    dst: [f32; 4],
    tint: [f32; 4],
) {
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let uv = [
        sheet.x as f32 / aw,
        sheet.y as f32 / ah,
        (sheet.x + sheet.width) as f32 / aw,
        (sheet.y + sheet.height) as f32 / ah,
    ];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, tint);
}

/// The hover/idle colour pick every UI colour table shares (the
/// `MouseOver`/`MouseOut` pairs): one of the two pre-tint byte colours by the
/// hover flag. `char_select`/`world_select`'s card pairs and the keyboard's
/// key / toggle / submit tables select both their background and border
/// through it.
pub(crate) fn hover_pair(idle: [u8; 4], hovered: [u8; 4], on: bool) -> [u8; 4] {
    if on { hovered } else { idle }
}

/// `Main.player[Main.myPlayer]`'s live character colours (`Player.cs:2538-2548`:
/// `hairColor`, `skinColor`, `shirtColor`, `pantsColor`) as XNA RGBA (the
/// 3-arg `Color` ctor, A = 255). `Item.SetDefaults` copies them into
/// `item.color` for 269 (shirt, `Item.cs:4008`), 270 (pants, `:4014`), 271
/// (hair, `:4020`), 5104-5106 (hair, `:34619`), 5136/5305 (skin,
/// `:34843`/`:35638`), so `ItemSlot.cs:2889`'s `item.color != Color.Transparent`
/// second pass draws. Default = the stock `Player` colours (no local player).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerColors {
    pub hair: [u8; 4],
    pub skin: [u8; 4],
    pub shirt: [u8; 4],
    pub pants: [u8; 4],
}

impl Default for PlayerColors {
    fn default() -> Self {
        Self {
            hair: [215, 90, 55, 255],
            skin: [255, 125, 90, 255],
            shirt: [175, 165, 140, 255],
            pants: [255, 230, 175, 255],
        }
    }
}

impl PlayerColors {
    /// Read the local player's live colours; `None` (no world/player) keeps the
    /// stock `Player` defaults.
    pub(crate) fn from_player(p: Option<&crate::player::Player>) -> Self {
        let Some(p) = p else {
            return Self::default();
        };
        let rgba = |c: [u8; 3]| [c[0], c[1], c[2], 255];
        Self {
            hair: rgba(p.hair_color),
            skin: rgba(p.skin_color),
            shirt: rgba(p.shirt_color),
            pants: rgba(p.pants_color),
        }
    }

    /// Rebuild the `Item.SetDefaults` RGBA colours from the 0..1 layer tints
    /// the player draw state carries (the inverse of the renderer's `c / 255`).
    pub(crate) fn from_tints(
        hair: [f32; 3],
        skin: [f32; 3],
        shirt: [f32; 3],
        pants: [f32; 3],
    ) -> Self {
        let rgba = |c: [f32; 3]| {
            [
                (c[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                255,
            ]
        };
        Self {
            hair: rgba(hair),
            skin: rgba(skin),
            shirt: rgba(shirt),
            pants: rgba(pants),
        }
    }
}

/// Per-frame animated UI values shared by the HUD passes: `Main.mouseTextColor`
/// (which multiplies every interface label/colour) and `Main.cursorScale` (the
/// heart/mana pulse, `Main.cs:53946` in `CursorColor`).
#[derive(Clone, Copy, Debug)]
pub struct UiPulse {
    /// `Main.mouseTextColor / 255` (`Main.cs:18496-18502`; oscillates `190/255..=1.0`).
    pub text: f32,
    /// `Main.cursorScale` = `cursorAlpha * 0.3 + 0.7 + 0.1` (`Main.cs:53946`;
    /// `cursorAlpha` floors at `0.6`, `:53935-53937`, so the live range is
    /// `0.98..=1.1`).
    pub cursor_scale: f32,
    /// W4-g35 item-slot glow clocks: `Main.LocalPlayer.miscCounter`
    /// (`Player.cs:3389`'s `miscCounterNormalized = miscCounter / 300f`
    /// derives from it) — the 5669 wrapped lerp (`ItemSlot.cs:2908`), the
    /// 3858 3-row rect (`:2913`) and the 5670/5671 phase MultiLerp
    /// (`Item.cs:49099`).
    pub misc_counter: u32,
    /// Monotonic 60 Hz `Main.itemAnimations[*]` update tick
    /// (`Main.DoUpdate_AnimateItemIcons`, `Main.cs:17004-17014` / `:17426`,
    /// one increment per game update from launch, never wrapped at 3600 s):
    /// the `DrawAnimationVertical` `FrameCounter` clock
    /// (`DrawAnimationVertical.cs:21-39`), independent of `misc_counter` and
    /// `Main.GlobalTimeWrappedHourly`. Fed by
    /// `ui::slot::item_animation_tick()`.
    pub item_anim_ticks: u32,
    /// `Main.DiscoR/G/B` — the 5146 rainbow bobber's glow tint
    /// (`ItemSlot.cs:2902`).
    pub disco: [u8; 3],
    /// `Main.GlobalTimeWrappedHourly` — the trusty-pal glow hue
    /// (`ItemSlot.GetTrustyPalGlowColor`, `ItemSlot.cs:2956`).
    pub global_time: f32,
    /// `Main.ThickMouse` (`MouseBorderColor != Color.Transparent`,
    /// `Main.cs:2798`, default `(64,64,64,64)` at `:278`): the plain
    /// mouse-text `+6/+6` offset (`Main.cs:20489-20492`, K8-4).
    pub thick_mouse: bool,
    /// `!Main.mouseItem.IsAir` (`Main.cs:20494-20497`): the plain
    /// mouse-text `+34` X offset while an item rides the cursor.
    pub holding_item: bool,
    /// `Main.essScale` (the `item_lights::update_ess_scale` accumulator): the
    /// pulsing-icon tint/scale multiplier `ItemSlot.GetItemLight` reads
    /// (`ItemSlot.cs:3782-3799`, K1-10).
    pub ess_scale: f32,
    /// `Main.gFade` — the ghost-item alpha `Item.GetAlpha`'s
    /// 1446/1506/1507/1543-1545 arm reads (`Item.cs:49246-49252`, K1-10).
    pub g_fade: u8,
    /// `Player.potionDelay` — the live Potion Sickness timer (K1-13).
    pub potion_delay: i32,
    /// `Player.manaPotionDelay` — the live Mana Sickness timer (K1-13).
    pub mana_potion_delay: i32,
    /// `Main.expertMode` (`Player.buffs.expert_mode` in the port) — the
    /// `expertOnly` cooldown marker gate (`ItemSlot.cs:2729-2732`, K1-13).
    pub expert_mode: bool,
    /// `Main.inventoryBack` (`Main.cs:46934`): the `(invAlpha,)*4/255` tint the
    /// new-and-shiny `Back15` arm multiplies by `mouseTextColor/255*0.2+0.8`
    /// (`ItemSlot.cs:2163-2164`).
    pub inventory_back: [f32; 4],
    /// `Main.invAlpha / 255f` (RAW float, `ItemSlot.cs:2289, 2299`): the slot
    /// grid/chest glow arms scale both `Color.Lerp` endpoints by it before the
    /// byte-space lerp. `1.0` means unscaled (`255/255`) in the stock pulse.
    pub inv_alpha: f32,
    /// `ItemSlot.Options.HighlightNewItems` (`ItemSlot.cs:2160`, K1-6).
    pub highlight_new_items: bool,
    /// `Item.newAndShiny` (`Item.cs:316`) for the full `Player.inventory`
    /// (`crate::inv::INV_SLOTS` = 58: grid + coins + ammo), K1-6.
    pub new_and_shiny: [bool; crate::inv::INV_SLOTS],
    /// `Main.player[Main.myPlayer]`'s live hair/skin/shirt/pants colours: the
    /// `item.color` rows 269/270/271, 5104-5106, 5136, 5305 (`Item.cs:4008-
    /// 4020`, `:34619`, `:34843`, `:35638`).
    pub player_colors: PlayerColors,
}

impl Default for UiPulse {
    fn default() -> Self {
        Self {
            text: 1.0,
            // `Main.cursorScale` starts at 0, but the first `CursorColor` tick
            // clamps `cursorAlpha` to 0.6 (`Main.cs:53935-53946`): 0.98.
            cursor_scale: 0.98,
            misc_counter: 0,
            item_anim_ticks: 0,
            // `Main.Initialize`'s stock (`Main.cs:1042-1046`): R 255, G/B 0.
            disco: [255, 0, 0],
            global_time: 0.0,
            // `MouseBorderColor`'s default `(64,64,64,64)` at `Main.cs:278`
            // makes `Main.ThickMouse` true (`:2599`).
            thick_mouse: true,
            holding_item: false,
            ess_scale: 1.0,
            // `public static byte gFade;` (`Main.cs:722`): 0 before the tick.
            g_fade: 0,
            potion_delay: 0,
            mana_potion_delay: 0,
            expert_mode: false,
            // `Main.inventoryBack = new Color(220, 220, 220, 220)`
            // (`Main.cs:2549`).
            inventory_back: [220.0 / 255.0; 4],
            inv_alpha: 1.0,
            // `ItemSlot.Options.HighlightNewItems = true` (`ItemSlot.cs:32`).
            highlight_new_items: true,
            new_and_shiny: [false; crate::inv::INV_SLOTS],
            player_colors: PlayerColors::default(),
        }
    }
}

/// `Utils.Remap` (`Utils.cs:345-348`) — `MathHelper.Lerp(toMin, toMax,
/// Utils.GetLerpValue(fromMin, fromMax, v, clamped))` with the C# default
/// `clamped: true`, so the normalised `t` is clamped to `0..=1` before the
/// lerp. (The `clamped: false` overload is not used by `DrawInterface_35_YouDied`.)
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((v - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// `Main.DrawInterface_35_YouDied`'s skip-prompt ramps (`Main.cs:46517-46519`):
/// `num4 = Remap(frames, 0, 60, 0, 1)` (the alpha and the 70 → 20 px slide) and
/// `num5 = Remap(frames, 0, 30, 0.5, 0)^2` (the scale pulse). `Utils.Remap`
/// defaults to `clamped: true` (`Utils.cs:345`), so `num4` caps at `1` past
/// frame 60 and `num5` floors at `0` past frame 30: the prompt stops sliding,
/// stays fully faded in and settles at its `0.7` scale instead of growing
/// without bound (BUG-35). Returns `(num4, num5)`.
pub(crate) fn respawn_skip_ramp(frames: i32) -> (f32, f32) {
    let frames = frames as f32;
    let num4 = remap(frames, 0.0, 60.0, 0.0, 1.0);
    let mut num5 = remap(frames, 0.0, 30.0, 0.5, 0.0);
    num5 *= num5;
    (num4, num5)
}

/// `Game.RespawnSkip` ("{InputTrigger_Jump} to skip", `:832`) with the trigger
/// tag resolved. `lang::refresh_global_substitutions` registers the live
/// `InputTrigger_Jump` (`Lang.cs:146-165`, `PlayerInput.cs:1977-1990`) from
/// the `Jump` bind, so `lang::text` resolves to the bound key; when no
/// substitution pass has run yet (unit tests, early boot) the fallback fills
/// the keyboard preset's default jump key from `input_map::default_binds`.
pub(crate) fn respawn_skip_text() -> String {
    let raw = crate::lang::text("Game.RespawnSkip");
    if raw.contains("{InputTrigger_Jump}") {
        let binds = crate::input_map::default_binds();
        raw.replace(
            "{InputTrigger_Jump}",
            &binds[crate::input_map::Action::Jump.index()],
        )
    } else {
        raw
    }
}

/// `Main.DrawInterface_35_YouDied`'s row arithmetic (`Main.cs:46488-46559`) as a pure
/// layout: the broadcast's top, the optional coins line, the optional skip
/// prompt (its y, scale and alpha) and the optional countdown. `num` is the
/// C#'s running offset from the screen's midpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DeathLayout {
    pub broadcast_y: f32,
    /// A08-0132 — `Main.cs:46496`: `if (LocalPlayer.spectating < 0)` gates the
    /// death broadcast (and the coins line inside it).
    pub broadcast_visible: bool,
    pub coins_y: Option<f32>,
    pub prompt_y: Option<f32>,
    pub prompt_scale: f32,
    pub prompt_alpha: f32,
    pub countdown_y: Option<f32>,
}

/// The C#'s `num` walk: `-60`, `+50`/`-26` for the coins line, the skip
/// prompt's `Remap(num4, 0, 1, 70, 20) * num4` slide, then `+70` for the
/// countdown (`Main.cs:46488-46559`).
pub(crate) fn death_layout(
    screen_y: f32,
    lost_coins: u64,
    respawn_timer: i32,
    skip_frames: i32,
) -> DeathLayout {
    death_layout_for(screen_y, lost_coins, respawn_timer, skip_frames, false)
}

/// [`death_layout`] with `LocalPlayer.spectating >= 0` (`Main.cs:46496-46510`):
/// the spectating arm skips the broadcast and the coins line and only adds
/// `num += 24f`, shifting the skip prompt / countdown 24 px down.
pub(crate) fn death_layout_for(
    screen_y: f32,
    lost_coins: u64,
    respawn_timer: i32,
    skip_frames: i32,
    spectating: bool,
) -> DeathLayout {
    // `(float)(screenHeight / 2)` (`Main.cs:46498`): screenHeight is an int, so
    // the halving truncates before the cast.
    let mid = (screen_y as i32 / 2) as f32;
    let mut num = -60.0;
    let mut coins_y = None;
    if spectating {
        // `Main.cs:46507-46510`: else { num += 24f; } — no broadcast, no coins.
        num += 24.0;
    } else if lost_coins > 0 {
        coins_y = Some(mid + num + 50.0);
        num += 24.0;
    }
    let mut prompt_y = None;
    let mut prompt_scale = 0.7;
    let mut prompt_alpha = 0.0;
    if skip_frames > 0 {
        let (num4, num5) = respawn_skip_ramp(skip_frames);
        num += remap(num4, 0.0, 1.0, 70.0, 20.0) * num4;
        prompt_scale = (1.0 + num5) * 0.7;
        prompt_alpha = num4;
        // `+ stringSize.Y * 0.5f * num2` (`:46536`) — the caller adds the
        // font's half line height, so the layout carries the bare `num`.
        prompt_y = Some(mid + num);
    }
    let mut countdown_y = None;
    if respawn_timer > 1 {
        num += 70.0;
        countdown_y = Some(mid + num);
    }
    DeathLayout {
        broadcast_y: mid - 60.0,
        broadcast_visible: !spectating,
        coins_y,
        prompt_y,
        prompt_scale,
        prompt_alpha,
        countdown_y,
    }
}

/// `Main.DrawInterface_35_YouDied`'s respawn countdown (`Main.cs:46549-46553`):
/// only a timer above 1 draws, and the line is the bare
/// `Language.GetTextValue("Game.RespawnInSuffix", (int)(1 + respawnTimer / 60f))`
/// (en-US `"{0}"` — no "Respawn in" prefix; `RespawnInPrefix` is unused).
pub(crate) fn respawn_countdown_line(respawn_timer: i32) -> Option<String> {
    if respawn_timer <= 1 {
        return None;
    }
    let seconds = (1 + respawn_timer / 60).to_string();
    Some(crate::lang::text_args("Game.RespawnInSuffix", &[seconds]))
}

/// `Player.GetDeathAlpha` (`Player.cs:54917-54932`): the death-screen text
/// colour lifted by the death fade — `newColor` is `Color.Transparent`
/// (0,0,0,0) at every `DrawInterface_35_YouDied` call site, so the result is
/// `(immuneAlpha*0.9, *0.5, *0.5, *0.4)` as bytes (the C# `(int)` truncates
/// the double products), the alpha clamped 0..=255. The fade rides
/// `UpdateDead`'s `immuneAlpha += 2` per tick (`Player.cs:17125-17128`).
pub(crate) fn death_alpha(immune_alpha: i32) -> [f32; 4] {
    let a = immune_alpha as f64;
    let r = (a * 0.9) as i32;
    let g = (a * 0.5) as i32;
    let b = (a * 0.5) as i32;
    let alpha = ((a * 0.4) as i32).clamp(0, 255);
    [
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        alpha as f32 / 255.0,
    ]
}

/// The death screen's text block — `Main.DrawInterface_35_YouDied`'s shape
/// (`Main.cs:46488-46559`): the death broadcast (the big `DeathText` font,
/// centered 60 px above the screen's midpoint), the softcore
/// "Dropped coins: X" line 50 px lower (the small `MouseText` font), and
/// the respawn countdown 70 px below the broadcast (`Game.RespawnInSuffix`
/// resolves to "{0}" — the countdown is the bare seconds, no prefix;
/// `en-US.json`). Every line
/// rides `GetDeathAlpha(Color.Transparent)` — the `immuneAlpha` death fade
/// (the W4-c46 residual; the old fixed full-bright drew the text before the
/// fade-in). The countdown draws at the C#'s `num2 = 0.7` scale (`:46553`).
pub(crate) fn draw_death_screen(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    death_text: &str,
    lost_coins: u64,
    lost_coin_string: &str,
    respawn_timer: i32,
    skip_frames: i32,
    immune_alpha: i32,
    // A08-0132 — `LocalPlayer.spectating >= 0` (`Main.cs:46496`).
    spectating: bool,
) {
    let color = death_alpha(immune_alpha);
    let layout = death_layout_for(screen.y, lost_coins, respawn_timer, skip_frames, spectating);
    if layout.broadcast_visible {
        text::draw_death_string(r, lookups, screen.x, layout.broadcast_y, color, death_text);
    }
    if let Some(y) = layout.coins_y {
        // `Game.DroppedCoins` ("dropped {0}") with the `ValueToCoins` string.
        let line = crate::lang::text_args("Game.DroppedCoins", &[lost_coin_string.to_string()]);
        text::draw_dropped_coins(r, lookups, screen.x, y, color, &line);
    }
    // `if (Main.LocalPlayer.AllowsRespawnTimerSkip())` (`Main.cs:46514-46544`):
    // the "{InputTrigger_Jump} to skip" prompt, ramped in by
    // `_framesWithRespawnSkipAvailable` (see [`respawn_skip_ramp`]). The C#
    // tints the parsed snippets by `GetDeathAlpha(...) * num4` — XNA's
    // `Color * float` scales every channel (RGB *and* alpha), which is what a
    // multi-fragment label needs to fade as one colour.
    if let Some(y) = layout.prompt_y {
        let label = respawn_skip_text();
        // `stringSize = ChatManager.GetStringSize(DeathText, array, One)`
        // (`Main.cs:46532`): `stringSize.Y` carries the glyph
        // `Padding.Height` floor (`DynamicSpriteFont.cs:311`, A08-0390).
        let string_h = text::death_font_text_height(lookups, &label)
            .unwrap_or_else(|| text::death_line_height(lookups));
        let y = y + string_h * 0.5 * 0.7;
        // `GetDeathAlpha(...) * num4` (`Main.cs:46523`): XNA `Color * float`
        // truncates every channel to a byte (`color::mul`), so quantise the
        // base colour's bytes before the multiply like the other tints.
        let base = [
            (color[0] * 255.0).round() as u8,
            (color[1] * 255.0).round() as u8,
            (color[2] * 255.0).round() as u8,
            (color[3] * 255.0).round() as u8,
        ];
        text::draw_death_string_scaled(
            r,
            lookups,
            screen.x,
            y,
            layout.prompt_scale,
            color::tint(color::mul(base, layout.prompt_alpha)),
            &label,
        );
    }
    // `if (Main.player[Main.myPlayer].respawnTimer > 1)` (`Main.cs:46549`):
    // the ceil'ed seconds through the suffix key, drawn at the `num2 = 0.7`
    // scale (`:46553` — the old port drew it full-size).
    if let Some(y) = layout.countdown_y {
        if let Some(line) = respawn_countdown_line(respawn_timer) {
            text::draw_death_string_scaled(r, lookups, screen.x, y, 0.7, color, &line);
        }
    }
}

/// The invasion progress bar — a faithful port of `Main.DrawInvasionProgress`
/// (`Main.cs:49031-49182`).
///
/// Three gates close the whole function, and they are what stops the bar from
/// being drawn permanently (`BUG_REPORT.md` §8):
/// 1. `Main.invasionProgress == -1` — no invasion is being tracked (`:49033`);
/// 2. the fade alpha clamped to `0..=1` is still `0` (`:49066`).
///
/// The fade head itself (`:49037-49065`) rides the world tick instead of the
/// draw (`world_sim::npcs::update_invasion_state`) so the alpha ramp is
/// deterministic — the only deliberate structural deviation.
///
/// The rest is 1:1: the per-icon sheet/label/colour pick (`:49074-49115`), the
/// `invasionProgressWave > 0` arm versus the `WaveCleared` arm (both with the
/// `ColorBar` track and the yellow / orange / black `MagicPixel` fills), and
/// the shared group plate at `(screenWidth - num13, screenHeight - 80)` with
/// the `Extra` icon and the group label (`:49172-49181`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_invasion_progress(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    progress: i32,
    progress_max: i32,
    progress_icon: i32,
    progress_wave: i32,
    alpha: f32,
) {
    // The two early returns (`:49033` and `:49066`), factored out so the gate
    // can be unit-tested without a renderer.
    let Some(alpha) = invasion_bar_alpha(progress, alpha) else {
        return;
    };
    // `float num = 0.5f + Main.invasionProgressAlpha * 0.5f;` (`:49070`).
    let num = 0.5 + alpha * 0.5;

    // The icon/label/colour pick (`:49074-49115`). `value` defaults to
    // `Extra[9]`, `text` to "" and `c` to White.
    let (icon_sheet, label, panel_color) = invasion_group(lookups, progress_icon);

    // The bar panel's anchor (`:49120`, `:49145`): both arms share it.
    let vector3 = [screen.x - 120.0, screen.y - 40.0];
    // `Utils.DrawInvBG`'s tint (`:49121`, `:49146`):
    // `new Color(63, 65, 151, 255) * 0.785f`.
    let panel_tint = color::tint(color::mul([63, 65, 151, 255], 0.785));

    if progress_wave > 0 {
        // --- the wave arm (`:49116-49140`) --------------------------------
        let num2 = (200.0 * num) as i32;
        let num3 = (45.0 * num) as i32;
        tooltip::draw_inv_bg(
            r,
            lookups,
            [
                (vector3[0] as i32 - num2 / 2) as f32,
                (vector3[1] as i32 - num3 / 2) as f32,
                num2 as f32,
                num3 as f32,
            ],
            panel_tint,
        );
        // `Game.WaveMessage` = "Wave {0}: {1}" where `{1}` is the percent (or
        // the `Game.InvasionPoints` fallback when the max is 0) (`:49123`).
        let arg1 = if progress_max != 0 {
            // `(int)MathHelper.Clamp((float)Math.Floor((float)invasionProgress
            // / (float)invasionProgressMax * 100f), 0f, 100f) + "%"`
            // (`Main.cs:49123`): floor, then clamp, dividing before the
            // multiply.
            let pct = (progress as f32 / progress_max as f32 * 100.0)
                .floor()
                .clamp(0.0, 100.0) as i32;
            format!("{}%", pct)
        } else {
            crate::lang::text_args("Game.InvasionPoints", &[progress.to_string()])
        };
        let text = crate::lang::text_args("Game.WaveMessage", &[progress_wave.to_string(), arg1]);
        // `float num4 = MathHelper.Clamp(progress/max, 0, 1); if (max == 0)
        // num4 = 1f;` (`:49126-49130`).
        let num4 = if progress_max != 0 {
            (progress as f32 / progress_max as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let num5 = 169.0 * num;
        let num6 = 8.0 * num;
        // `vector2 = vector + UnitY*num6 + UnitX*1f` (`:49133`).
        let mut vector2 = [vector3[0] + 1.0, vector3[1] + num6];
        // `Utils.DrawBorderString(text2, vector2, White*alpha, num, 0.5f, 1f)`:
        // the origin is `(0.5, 1) * MeasureString(text)` at scale `num`, so the
        // string is centred on `vector2.x` and its bottom sits on `vector2.y`.
        draw_anchored_text(r, lookups, &text, vector2, num, alpha, 0.5, 1.0);
        // The `ColorBar` track: `Draw(value2, vector, null, White*alpha, 0,
        // new Vector2(value2.Width/2, 0f), num, ...)` (`:49135`).
        push_color_bar(r, lookups, vector3, num, alpha);
        // `vector2 += UnitX * (num4 - 0.5f) * num5` (`:49136`).
        vector2[0] += (num4 - 0.5) * num5;
        // The yellow / orange / black `MagicPixel` fills (`:49137-49139`).
        push_inv_fill(
            r,
            [vector2[0] - num5 * num4, vector2[1] - num6 / 2.0],
            [num5 * num4, num6],
            color::tint(color::mul([255, 241, 51, 255], alpha)),
        );
        push_inv_fill(
            r,
            [vector2[0] - 2.0, vector2[1] - num6 / 2.0],
            [2.0, num6],
            color::tint(color::mul([255, 165, 0, 127], alpha)),
        );
        push_inv_fill(
            r,
            [vector2[0], vector2[1] - num6 / 2.0],
            [num5 * (1.0 - num4), num6],
            color::tint(color::mul([0, 0, 0, 255], alpha)),
        );
    } else {
        // --- the `WaveCleared` arm (`:49141-49171`) ------------------------
        let num7 = (200.0 * num) as i32;
        let num8 = (45.0 * num) as i32;
        tooltip::draw_inv_bg(
            r,
            lookups,
            [
                (vector3[0] as i32 - num7 / 2) as f32,
                (vector3[1] as i32 - num8 / 2) as f32,
                num7 as f32,
                num8 as f32,
            ],
            panel_tint,
        );
        let text = crate::lang::text_args(
            "Game.WaveCleared",
            &[if progress_max != 0 {
                format!(
                    "{}%",
                    (progress as f32 * 100.0 / progress_max as f32) as i32
                )
            } else {
                progress.to_string()
            }],
        );
        if progress_max != 0 {
            push_color_bar(r, lookups, vector3, num, alpha);
            let num9 = (progress as f32 / progress_max as f32).clamp(0.0, 1.0);
            // `float num10 = num; if (MeasureString(text3).Y > 22f) num10 *=
            // 22f / that.Y;` (`:49157-49161`) — with the glyph
            // `Padding.Height` floor (`DynamicSpriteFont.cs:311`, A08-0390).
            let text_h = text::ui_font_text_height(lookups, &text, 1.0)
                .unwrap_or_else(|| text::line_height(lookups));
            let num10 = if text_h > 22.0 {
                num * (22.0 / text_h)
            } else {
                num
            };
            let num11 = 169.0 * num;
            let num12 = 8.0 * num;
            // `vector5 = vector3 + UnitY*num12 + UnitX*1f` (`:49164`).
            let mut vector5 = [vector3[0] + 1.0, vector3[1] + num12];
            // `DrawBorderString(text3, vector5 + (0,-4), White*alpha, num10,
            // 0.5f, 1f)` (`:49165`).
            draw_anchored_text(
                r,
                lookups,
                &text,
                [vector5[0], vector5[1] - 4.0],
                num10,
                alpha,
                0.5,
                1.0,
            );
            // `vector5 += UnitX * (num9 - 0.5f) * num11` (`:49166`).
            vector5[0] += (num9 - 0.5) * num11;
            push_inv_fill(
                r,
                [vector5[0] - num11 * num9, vector5[1] - num12 / 2.0],
                [num11 * num9, num12],
                color::tint(color::mul([255, 241, 51, 255], alpha)),
            );
            push_inv_fill(
                r,
                [vector5[0] - 2.0, vector5[1] - num12 / 2.0],
                [2.0, num12],
                color::tint(color::mul([255, 165, 0, 127], alpha)),
            );
            push_inv_fill(
                r,
                [vector5[0], vector5[1] - num12 / 2.0],
                [num11 * (1.0 - num9), num12],
                color::tint(color::mul([0, 0, 0, 255], alpha)),
            );
        }
    }

    // --- the shared group plate (`:49172-49181`) ---------------------------
    // `vector6 = MouseText.MeasureString(text); num13 = 120f; if (vector6.X >
    // 200f) num13 += vector6.X - 200f;` (`:49172-49176`).
    let label_w = text::hud_text_width(r, lookups, &label, 1.0);
    let mut num13 = 120.0;
    if label_w > 200.0 {
        num13 += label_w - 200.0;
    }
    // `r = Utils.CenteredRectangle(new Vector2(screenWidth - num13,
    // screenHeight - 80), (vector6 + new Vector2(value.Width + 12, 6f)) * num)`
    // (`:49178`).
    let icon_w = icon_sheet
        .as_ref()
        .map(|s| s.width as f32)
        .unwrap_or(32.0);
    let icon_h = icon_sheet
        .as_ref()
        .map(|s| s.height as f32)
        .unwrap_or(32.0);
    let plate_w = (label_w + icon_w + 12.0) * num;
    // `MeasureString("")` is `Vector2.Zero`, so the empty label's Y term is 0
    // and the plate is only `6 * num` tall (`Main.cs:49172-49178`); a present
    // label measures with the glyph `Padding.Height` floor (A08-0390).
    let label_h = if label.is_empty() {
        0.0
    } else {
        text::ui_font_text_height(lookups, &label, 1.0)
            .unwrap_or_else(|| text::line_height(lookups))
    };
    let plate_h = (label_h + 6.0) * num;
    // `Utils.CenteredRectangle` returns an int Rectangle
    // (`(int)(center - size/2)`, `(int)size`) — the plate edges and size are
    // truncated, not the float products (`Utils.cs:961-964`, `Main.cs:49178`).
    let plate = [
        (screen.x - num13 - plate_w / 2.0) as i32 as f32,
        (screen.y - 80.0 - plate_h / 2.0) as i32 as f32,
        plate_w as i32 as f32,
        plate_h as i32 as f32,
    ];
    // `Utils.DrawInvBG(sb, r, c)` (`:49179`) — the group-coloured plate.
    tooltip::draw_inv_bg(r, lookups, plate, panel_color);
    // `sb.Draw(value, Utils.Left(r) + UnitX * num * 8f, null, White*alpha, 0f,
    // new Vector2(0f, value.Height / 2), num * 0.8f, ...)` (`:49180`): the icon's
    // origin is `(0, h/2)`, so its vertical centre sits on the plate's
    // vertical centre (`Utils.Left` = `(X, Y + Height/2)`).
    if let Some(uv) = lookups.hud_uv(icon_sheet.as_ref()) {
        let icon_scale = num * 0.8;
        // `Utils.Left(r)` = `(r.X, r.Y + r.Height / 2)` with the int Height
        // (`Utils.cs:1492-1500`); the origin's `value.Height / 2` is int too
        // (`Main.cs:49180`).
        let plate_mid_y = plate[1] + (plate[3] as i32 / 2) as f32;
        r.push_ui_sprite(
            [
                plate[0] + num * 8.0,
                plate_mid_y - (icon_h as i32 / 2) as f32 * icon_scale,
            ],
            [icon_w * icon_scale, icon_h * icon_scale],
            uv,
            white_alpha(alpha),
        );
    }
    // `DrawBorderString(text, Utils.Right(r) + UnitX * num * -22f, White*alpha,
    // num * 0.9f, 1f, 0.4f)` (`:49181`): right-aligned, 40% of the height above
    // the anchor y. `Utils.Right` is `(r.X + r.Width, r.Y + r.Height / 2)`, so
    // the label sits on the plate's vertical centre like the icon.
    let right = plate[0] + plate[2] - num * 22.0;
    draw_anchored_text(
        r,
        lookups,
        &label,
        [right, plate[1] + (plate[3] as i32 / 2) as f32],
        num * 0.9,
        alpha,
        1.0,
        0.4,
    );
}

/// `Main.DrawInvasionProgress`'s two early returns (`Main.cs:49033` and
/// `:49066`): `invasionProgress == -1` means no invasion is tracked, and an
/// alpha clamped to `0..=1` that is still `0` means the bar has finished
/// fading. Returns the clamped alpha when the bar should draw.
pub(crate) fn invasion_bar_alpha(progress: i32, alpha: f32) -> Option<f32> {
    if progress == -1 {
        return None;
    }
    let alpha = alpha.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return None;
    }
    Some(alpha)
}

/// XNA `Color.White * alpha` (`Main.cs:49134`, `:49135`, `:49154`,
/// `:49165`, `:49180`, `:49181`): the `Color * float` operator truncates
/// every channel, RGB included (`(byte)(255 * alpha)`), so the tint fades
/// as a whole instead of only its alpha (c2527).
fn white_alpha(alpha: f32) -> [f32; 4] {
    color::tint(color::mul([255, 255, 255, 255], alpha))
}

/// The `ColorBar` track of both arms: `Draw(value, vector, null, White*alpha,
/// 0f, new Vector2(value.Width / 2, 0f), num, ...)` (`Main.cs:49135`,
/// `:49154`) — the 178x16 sheet centred on `vector.x`, its top edge at
/// `vector.y`, scaled by `num`.
fn push_color_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    vector: [f32; 2],
    num: f32,
    alpha: f32,
) {
    let bar_w = lookups
        .ui_color_bar
        .as_ref()
        .map(|s| s.width as f32)
        .unwrap_or(178.0);
    let bar_h = lookups
        .ui_color_bar
        .as_ref()
        .map(|s| s.height as f32)
        .unwrap_or(16.0);
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_bar.as_ref()) {
        r.push_ui_sprite(
            [vector[0] - bar_w / 2.0 * num, vector[1]],
            [bar_w * num, bar_h * num],
            uv,
            white_alpha(alpha),
        );
    }
}

/// The icon/label/colour pick dispatch (`Main.cs:49074-49115`), separated so
/// the arms can be unit-tested without a renderer.
///
/// The labels are the localized strings the C# pulls: `Lang.inter[83..88]` for
/// the six legacy events and `DungeonDefenders2.InvasionProgressTitle` for the
/// Old One's Army.
fn invasion_group(
    lookups: &assets::Lookups,
    icon: i32,
) -> (Option<tr_render::SheetRect>, String, [f32; 4]) {
    // The index order is `assets::INVASION_ICON_EXTRAS`:
    // [0]=Extra_7 [1]=Extra_8 [2]=Extra_9 [3]=Extra_10 [4]=Extra_11
    // [5]=Extra_12 [6]=Extra_79.
    //
    // The colour is the group RGB `* 0.5f` for the seven mapped icons and the
    // untouched `Color.White` for the default (`:49071-49073` vs
    // `:49074-49115`), so the halving lives in each arm rather than outside.
    let (sheet_idx, label, plate): (usize, String, [f32; 4]) = match icon {
        // `Lang.inter[83]` — "Frost Moon" (`:49074-49078`).
        1 => (1, crate::lang::inter(83), half([64, 109, 164])),
        // `Lang.inter[84]` — "Pumpkin Moon" (`:49080-49084`).
        2 => (5, crate::lang::inter(84), half([112, 86, 114])),
        // `DungeonDefenders2.InvasionProgressTitle` — "Old One's Army"
        // (`:49086-49090`).
        3 => (
            6,
            crate::lang::text("DungeonDefenders2.InvasionProgressTitle"),
            half([88, 0, 160]),
        ),
        // `Lang.inter[85]` — "Martian Madness" (`:49092-49096`).
        7 => (3, crate::lang::inter(85), half([165, 160, 155])),
        // `Lang.inter[86]` — "Pirate Invasion" (`:49098-49102`).
        6 => (4, crate::lang::inter(86), half([148, 122, 72])),
        // `Lang.inter[87]` — "Frost Legion" (`:49104-49108`).
        5 => (0, crate::lang::inter(87), half([173, 135, 140])),
        // `Lang.inter[88]` — "Goblin Army" (`:49110-49114`).
        4 => (2, crate::lang::inter(88), half([94, 72, 131])),
        // The default: `Extra[9]`, empty text, `Color.White` (`:49071-49073`).
        _ => (2, String::new(), [1.0, 1.0, 1.0, 1.0]),
    };
    (
        lookups.invasion_icons.get(sheet_idx).copied().flatten(),
        label,
        plate,
    )
}

/// `new Color(r, g, b) * 0.5f` — XNA truncates every channel
/// (`(byte)(c * 0.5)`, alpha included).
fn half(rgb: [u8; 3]) -> [f32; 4] {
    color::tint(color::mul([rgb[0], rgb[1], rgb[2], 255], 0.5))
}

/// One `MagicPixel` fill of the invasion bar: `new Rectangle(0, 0, 1, 1)` of the
/// 1x1 sheet stretched to `size`. C# draws these fills on the same UI
/// `spriteBatch` as the `ColorBar` and `DrawInvBG` (`Main.cs:49137-49139`, after
/// the `ColorBar` at `:49135`), so they ride the UI batch (`push_ui_rect`), not
/// the world-fx range that draws under the panel.
fn push_inv_fill(r: &mut SpriteRenderer, pos: [f32; 2], size: [f32; 2], color: [f32; 4]) {
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return;
    }
    r.push_ui_rect(pos, size, color);
}

/// `Utils.DrawBorderString` (`Utils.cs:2510-2518`) with a fractional anchor:
/// the origin is `(anchor_x, anchor_y) * MeasureString(text)` in **unscaled**
/// pixels, so the destination top-left is `pos - origin * scale`.
fn draw_anchored_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    text: &str,
    pos: [f32; 2],
    scale: f32,
    alpha: f32,
    anchor_x: f32,
    anchor_y: f32,
) {
    let w = text::hud_text_width(r, lookups, text, 1.0);
    // `MeasureString(text).Y` in the origin (with the glyph `Padding.Height`
    // floor, `DynamicSpriteFont.cs:311`, A08-0390).
    let h = text::ui_font_text_height(lookups, text, 1.0)
        .unwrap_or_else(|| text::line_height(lookups));
    let x = pos[0] - anchor_x * w * scale;
    let y = pos[1] - anchor_y * h * scale;
    text::draw_border_string_faded(
        r,
        lookups,
        text::BorderFont::Ui,
        x,
        y,
        scale,
        &text::BORDER_STRING_SHADOW,
        white_alpha(alpha),
        text,
    );
}

/// `DrawInterface_8_CheckF11UIHideToggle` (`Main.cs:47408-47416`): with
/// `Main.hideUI` set the interface layer loop stops after layer 1_1, so only
/// the layer-1_1 emote/NPC chat bubbles draw — overhead chat
/// (`Main.cs:64039-64043`), resources, inventory, hotbar, mouse text and
/// cursor are skipped (c2530).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HudLayerScope {
    Layer1_1Only,
    All,
}

fn hud_layer_scope(hide_ui: bool) -> HudLayerScope {
    if hide_ui {
        HudLayerScope::Layer1_1Only
    } else {
        HudLayerScope::All
    }
}

/// `Main.DrawInterface_35_YouDied`'s inputs, drawn inside `draw_hud` just
/// before the layer-36 cursor (`Main.cs:46048-46052`). K10-12.
#[derive(Clone, Copy)]
pub struct DeathScreen<'a> {
    pub death_text: &'a str,
    pub lost_coins: u64,
    pub lost_coin_string: &'a str,
    pub respawn_timer: i32,
    pub skip_frames: i32,
    pub immune_alpha: i32,
    // A08-0132 — `LocalPlayer.spectating >= 0` (`Main.cs:46496`). The local
    // `Player` has no `spectating` field yet (multiplayer spectating camera is
    // unported), so the sole caller passes `false`.
    pub spectating: bool,
}

/// A08-0128 — `IngameOptions.Draw` (`IngameOptions.cs:145-148`) and
/// `IngameOptions.MouseOver` (`:1468-1475`): while the options window is up
/// (`Main.ingameOptionsWindow`) a pointer inside the padded `_GUIHover` panel
/// sets `Main.mouseText = true` and `player.mouseInterface = true`. The
/// port hosts the keybinds panel (`controls_open`) in the same window slot,
/// where the options panel itself is not drawn.
fn options_panel_claims_pointer(
    open: bool,
    controls_open: bool,
    mouse_pos: Vec2,
    screen: Vec2,
) -> bool {
    open
        && !controls_open
        && ingame_options::contains(mouse_pos, ingame_options::panel_rect(screen))
}

/// C0533/C0527 — the crafting search's filtered list cache. C#
/// `OnSearchContentsChanged` (`NewCraftingUI.cs:649-653`) reruns
/// `SetSearchFilter` + `ResetRecipes` only when the query changes, while the
/// port's per-frame `search_shown_with` builds full item-tooltip line sets
/// for every shown recipe. The key carries the query, the shown recipe list
/// and a hash of the live [`tooltip::TooltipContext`] inputs so a player or
/// research change still invalidates the snapshot.
#[derive(Default)]
struct CraftSearchCache {
    query: String,
    shown: Vec<usize>,
    ctx_key: u64,
    result: Option<std::rc::Rc<Vec<usize>>>,
}

impl CraftSearchCache {
    fn get_or_build(
        &mut self,
        query: &str,
        shown: &[usize],
        ctx_key: u64,
        build: impl FnOnce() -> Vec<usize>,
    ) -> std::rc::Rc<Vec<usize>> {
        if let Some(result) = &self.result {
            if self.ctx_key == ctx_key && self.query == query && self.shown.as_slice() == shown {
                return result.clone();
            }
        }
        let result = std::rc::Rc::new(build());
        self.query.clear();
        self.query.push_str(query);
        self.shown.clear();
        self.shown.extend_from_slice(shown);
        self.ctx_key = ctx_key;
        self.result = Some(result.clone());
        result
    }
}

thread_local! {
    static CRAFT_SEARCH_CACHE: std::cell::RefCell<CraftSearchCache> =
        std::cell::RefCell::new(CraftSearchCache::default());
}

/// Hash of every [`tooltip::TooltipContext`] input `item_tooltip_lines` can
/// change a string row on (the search only checks the rendered lines).
fn craft_search_ctx_key(ctx: &tooltip::TooltipContext<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ctx.prefix.hash(&mut h);
    ctx.stack.hash(&mut h);
    ctx.held_crit.hash(&mut h);
    ctx.held_kind.hash(&mut h);
    ctx.has_coin_gun.hash(&mut h);
    ctx.open_chest.hash(&mut h);
    ctx.shift_in_use.hash(&mut h);
    ctx.tooltip_slot.hash(&mut h);
    ctx.show_loadout_share_hint.hash(&mut h);
    ctx.difficulty.hash(&mut h);
    ctx.diff.hash(&mut h);
    ctx.flags.context.hash(&mut h);
    ctx.flags.favorited.hash(&mut h);
    ctx.flags.social.hash(&mut h);
    ctx.flags.worn_armor.hash(&mut h);
    ctx.flags.shared_from_loadout.hash(&mut h);
    ctx.flags.bestiary_notes.hash(&mut h);
    ctx.bestiary_notes.hash(&mut h);
    ctx.name_override.hash(&mut h);
    ctx.world.expert_mode.hash(&mut h);
    ctx.world.downed_plant_boss.hash(&mut h);
    ctx.world.downed_dd2_any.hash(&mut h);
    ctx.world.tenth_anniversary.hash(&mut h);
    ctx.world.get_good_world.hash(&mut h);
    ctx.world.mechdusa.hash(&mut h);
    ctx.world.npc_shop.hash(&mut h);
    ctx.research.map_or(-1, |t| t.last_edit_id()).hash(&mut h);
    match ctx.player {
        None => 0u8.hash(&mut h),
        Some(p) => {
            1u8.hash(&mut h);
            p.melee_crit.hash(&mut h);
            p.ranged_crit.hash(&mut h);
            p.magic_crit.hash(&mut h);
            p.melee_damage.to_bits().hash(&mut h);
            p.ranged_damage.to_bits().hash(&mut h);
            p.magic_damage.to_bits().hash(&mut h);
            p.minion_damage.to_bits().hash(&mut h);
            p.ranged_mult_damage.to_bits().hash(&mut h);
            p.arrow_damage.to_bits().hash(&mut h);
            p.arrow_damage_additive_stack.to_bits().hash(&mut h);
            p.bullet_damage.to_bits().hash(&mut h);
            p.rocket_damage.to_bits().hash(&mut h);
            p.revolver_crit_chance_bonus.hash(&mut h);
            p.rapid_attack_bonus.to_bits().hash(&mut h);
            p.kb_glove.hash(&mut h);
            p.kb_buff.hash(&mut h);
            p.shroomite_stealth.hash(&mut h);
            p.stealth.to_bits().hash(&mut h);
            p.minion_kb.to_bits().hash(&mut h);
            p.magic_quiver.hash(&mut h);
            p.space_gun.hash(&mut h);
            p.mana_cost.to_bits().hash(&mut h);
            for slot in 0..3 {
                p.get_effective_armor(slot).0.kind.hash(&mut h);
            }
        }
    }
    h.finish()
}

fn craft_search_cached(
    shown: &[usize],
    query: &str,
    ctx: &tooltip::TooltipContext<'_>,
) -> std::rc::Rc<Vec<usize>> {
    let ctx_key = craft_search_ctx_key(ctx);
    CRAFT_SEARCH_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .get_or_build(query, shown, ctx_key, || {
                crafting::search_shown_with(shown, query, ctx)
            })
    })
}

/// Vanilla HUD layout: hotbar top-left (or the open 10x5 inventory grid), hearts
/// top-right, breath bubbles above the player and the boss bar at the bottom centre
/// (`GUIHotbarDrawInner`, `Main.DrawInventory`, `ClassicPlayerResourcesDisplaySet`,
/// `BigProgressBarHelper`). `m_h` is `Main.mH`
/// (`Main.DrawInterface_16_MapOrMinimap`, `Main.cs:47000-47024`) — `256` while
/// the minimap HUD is live, `0` otherwise; it pushes the equipment block down.
/// `map_style` is `Main.mapStyle` (`Main.cs:898`), driving the map-style icon
/// row's active tint (`Main.cs:42169`); `boss_bar_text` is
/// `BigProgressBarSystem.ShowText` (`BigProgressBarSystem.cs:231`/`:236`), the
/// gate on the boss bar's numbers (`BigProgressBarHelper.cs:53-55`).
#[allow(clippy::too_many_arguments)]
pub fn draw_hud(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    lookups: &assets::Lookups,
    inventory: &[ItemSlot; INV],
    favorites: &[usize],
    equip: &inv::EquipSlots,
    equip_page: i32,
    selected: usize,
    // `Player.selectedItemState.HasActiveOverride` (`Player.cs:444`) — the
    // smart-cursor/mouse-item override. The closed hotbar paints the selected
    // slot without its yellow frame while an override is active, and adds the
    // extra context-36 cell for the overridden slot (`Main.cs:44744`,
    // `:44787-44797`).
    selected_override: bool,
    // `Player.selectedItemState.Hotbar` (`Player.cs:472-475`) — the last
    // hotbar cell the player stood on; that cell draws the white
    // `Inventory_Back20` while `selected` points elsewhere
    // (`ItemSlot.cs:2210-2216`, a11-mod-02-1).
    hotbar: usize,
    hotbar_scales: &[f32; HOTBAR],
    // `Main.npc[]` - the housing page's source (`Main.cs:43106-43117`).
    npcs: &[crate::npc::Npc],
    // The world housing banners' hover boxes (`DrawNPCHousesInWorld`,
    // `Main.cs:41903-41913`): the banner MouseText tooltip source (c0645).
    // The boxes are PHYSICAL screen pixels; `world_mouse` is the physical
    // pointer they hit-test against (A07-0029), while `mouse_pos` below is
    // the `UIScale`-logical UI pointer.
    house_banners: &[crate::house_banners::Banner],
    world_mouse: Vec2,
    player: Option<&Player>,
    boss: Option<(i32, i32)>,
    // `BigProgressBarSystem.ShowText` — the `ShowBossBarHealthText` key
    // (`BigProgressBarSystem.cs:231`/`:236`), i.e. the port's `boss_bar_text`:
    // with it off the boss bar draws without its `current / max` numbers
    // (`BigProgressBarHelper.cs:53-55`).
    _boss_bar_text: bool,
    // `Main.Difficulty` (`Main.cs:2901-2923`): 0.5 Journey / 1 Classic /
    // 2 Expert / 3 Master / 4 Legendary. K10-31.
    difficulty: f32,
    inventory_open: bool,
    crafting_open: bool,
    // `Main.InGuideCraftMenu` (`Main.cs:1941`): the Guide's reverse-craft menu
    // is open (`App.in_guide_craft_menu`). Selects the `NewCraftingUI` guide
    // branches (`NewCraftingUI.cs:411,441-459`), the guide layout and the
    // closed toggle positions (`Main.cs:42820-42822`).
    in_guide_craft_menu: bool,
    // `Player.tileEntityAnchor.InUse` (`Player.cs:2912`) — part of the
    // `Main.DrawInventory` closed-crafting-toggle gate (`Main.cs:42804`).
    tile_entity_anchor_in_use: bool,
    // `EntryFilterer.ActiveFilters` as the strip's eleven slots
    // (`UICreativeItemsInfiniteFilteringOptions.cs:104-110`).
    craft_filter_flags: [bool; 11],
    // `NewCraftingUI._filter` (`NewCraftingUI.cs:421`): the open station
    // filter, which retitles the crafting panel.
    craft_filter: Option<&crate::craft::CraftingFilter>,
    mouse_item: &ItemSlot,
    // `Main.FakeCursorItem` (`Main.cs:3167-3177` `MouseDisplayItem`): the
    // banner-claim cursor overlay; `MouseDisplayItem` reads its `Item` while
    // non-air, else `mouse_item`.
    fake_cursor: &crate::banners::FakeCursorItem,
    mouse_pos: Vec2,
    cursor_state: &cursor::CursorState,
    // `Main.MouseBorderColor` (`Main.cs:278`) — the thick-cursor ring
    // tint and the `Main.ThickMouse` gate (`Main.cs:2798`), threaded into
    // the layer-36/38 cursor passes (`cursor::draw_thick_cursor_smart`).
    mouse_border_color: [u8; 4],
    // `Main.SmartCursorIsUsed` (`Main.cs:3099`, `:46478-46480`): the
    // smart-select cursor (`Cursor_1`) and its `Cursors[12]` thick ring.
    smart_cursor: bool,
    // The RAW `Main.availableRecipe` list (`Recipe.UpdateRecipeList`) and
    // its `_filteredRecipes` narrowing (`NewCraftingUI.UpdateContents`
    // `:596-611`); with no filter tab the two are equal.
    craft_raw: &[usize],
    craft_shown: &[usize],
    // `Recipe._ownedItems` (`Recipe.cs:313-320`): the folded per-requirement
    // counts the modern crafting detail's material row reads (K2-1).
    craft_owned: &std::collections::HashMap<u16, u32>,
    // `Main.guideItem` (`NewCraftingUI.cs:441-448`): the guide-mode slot's live
    // item, threaded into `crafting::draw` for the guide slot/label.
    guide_item: &ItemSlot,
    // c22307 — the live crafting environment (adjacent stations/liquids, zones,
    // gates, world evil) the unavailable-recipe hover reason
    // (`NewCraftingUI.GetReasonForRecipeNotAvailable`, `NewCraftingUI.cs:534-543`)
    // is evaluated against; `None` when the HUD/crafting frame is not live.
    craft_env: Option<&crate::craft::CraftEnv>,
    // `NewCraftingUI._selectedRecipeIndex` (`:196`): the raw recipe index the
    // grid's selection overlay marks (`OnActivate` `:904` derives it from
    // `Main.availableRecipe[Main.focusRecipe]`; W4-f23 wiring).
    craft_selected: Option<usize>,
    // A08-0139 — `Main.availableRecipe[Main.focusRecipe]` (raw `recipe[]` index):
    // the classic Guide slot's `DrawGuideCraftText` requirement line reads it
    // (`Main.cs:42788` → `:43322`).
    craft_focus_recipe: Option<usize>,
    // `Main.inventoryBack` — the overlay's tint (`ItemSlot.cs:2373`).
    inventory_back: [f32; 4],
    // The craft grid's live `UIScrollbar.ViewPosition` (`UIList.cs:181`)
    // and the `_isDragging || _isHoveringOverHandle` latch
    // (`UIScrollbar.cs:122`).
    craft_scroll: f32,
    craft_scroll_hover: bool,
    // `Player.Settings.CraftFromNearbyChests` (`Player.cs:360`) — the
    // nearby-chests toggle's live frame pick (`CraftingUI.cs:340`).
    craft_from_nearby_chests: bool,
    pulse: UiPulse,
    m_h: f32,
    map_style: i32,
    // `Main.mapEnabled` (`Main.cs:42142`): the map-style icon row draws only
    // while the map system is enabled (B4).
    map_enabled: bool,
    bestiary_open: bool,
    bestiary_selected: Option<usize>,
    bestiary_ui: &bestiary_screen::BestiaryUi,
    kill_tracker: &tr_core::bestiary::WorldBestiary,
    chat_state: &mut crate::chat::ChatMonitor,
    emotes_state: &crate::emotes::EmoteSystem,
    ingame_options: Option<(&Settings, &ingame_options::IngameOptions)>,
    shop: Option<(&[crate::shop::ShopEntry], f32, bool)>,
    // W4-f28 — the shop price row's session inputs
    // (`Main.MouseText_DrawItemTooltip_AddShopLines`, `Main.cs:20845-20953`):
    // `ItemSlot.ShiftInUse` (the bulk-buy display stack) and the
    // `Main.shopSellbackHelper` memo (the sell-row refund). `None` while no
    // shop is open — the tooltip appends no price row then.
    shop_tooltip: Option<ShopTooltipState<'_>>,
    chest_panel: chest::PanelState<'_>,
    // A08-0369 — `NPCChatPanel.textBlinkerCount/State` (`NPCChatPanel.cs:20-22`,
    // `:256-260`): the NPC/sign dialog panel's own caret blinker
    // (`App::npc_chat_blinker`), separate from `App::text_blinker`
    // (`Main.instance.textBlinkerCount/State`, shared with chest rename/chat).
    npc_chat_blinker: &mut chest::TextBlinker,
    // The reforge block's inputs (`Main.cs:42650-42775`, W4-g57): the slot
    // item, the computed cost, `Main.reforgeScale`, the resolved hover latch
    // (`Main.mouseReforge`) and `reforgeItem.favorited` (A08-0157 — context 5
    // retains the flag, `ItemSlot.cs:2130-2137`).
    reforge: Option<(&crate::item::ItemSlot, u64, f32, bool, bool)>,
    // W4-d122: the coin cells' animation machine (`CoinSlot.Savings[4]` +
    // the `Custom` dictionary) the savings draws feed (`DrawMoney`'s
    // fromSavings arm / `DrawSavingsMoney`'s `UpdateCustom`). It rides the
    // `chest_panel` state (the ONE `App.coin_slot`) — a second `&mut` param
    // would alias the same field.
    // `ItemSlot._customCurrencyForSavings` (`ItemSlot.cs:308`): the
    // savings currency latch — read by BOTH DrawSavings call sites
    // (`:3707-3711`), stamped by this pass's hovers (`MouseHover`,
    // `:3177` — the grid hover before the reforge draw, the shop-row
    // hover after the shop pile, matching the C#'s per-frame order).
    custom_currency_for_savings: &mut i32,
    bank: Option<(&[ItemSlot], i32)>,
    // W4-g56 — the void vault's per-slot favorite bits (context 32's
    // `Inventory_Back19` arm, `ItemSlot.cs:2155-2158`); `None` for the
    // other banks.
    bank_favorites: Option<&[bool; crate::bank::BANK_SLOTS]>,
    // W4-g56 — the chest-glow state (`ItemSlot.Draw:2305-2326`): the open
    // container's per-slot glow time/hue, threaded to the bank/vault grid
    // (contexts 4/32) and the world-chest panel (context 3).
    glow: Option<&crate::ui::glow::GlowState>,
    // `Main.DrawPVPIcons`'s inputs (`Main.cs:43787-43870`): the net mode / seed gates,
    // the local player's `hostile` + `team` and the `teamCooldown` timer.
    pvp: &chrome::PvpIconState,
    // `Player.hideVisibleAccessory` — the accessory visible/hidden ticks beside
    // the accessory column (`Main.cs:42518-42555`).
    hide_visible_accessory: &[bool; 10],
    // `Player.hideMisc` + the super-cart flags — the misc-page ticks
    // (`Main.cs:42314-42373`, W4-g21 batch 2 hosts 58/59).
    hide_misc: &[bool; 8],
    unlocked_super_cart: bool,
    enabled_super_cart: bool,
    // The quick-stack/sort buttons (`Main.cs:42930-42995`, W4-g21 batch 3).
    stack_to_chests_mode: u8,
    all_chest_stack_hover: &mut bool,
    inventory_sort_hover: &mut bool,
    // The hotbar-lock + builder-accessory icons (`Main.cs:43612-43649`,
    // `:47575-47588`, W4-g21 batch 5 hosts 71/72/73).
    hb_locked: bool,
    unlocked_biome_torches: bool,
    using_biome_torches: bool,
    tile_replacement_enabled: bool,
    info_acc_mech_show_wires: bool,
    ruler_line: bool,
    ruler_grid: bool,
    auto_actuator: bool,
    auto_paint: bool,
    hotbar_lock_hover: &mut bool,
    _toggle_acc_hover: &mut i32,
    // The buff bar (`Main.DrawInterface_Resources_Buffs`, `Main.cs:44341`):
    // the per-slot alpha (`Main.buffAlpha`), the cancel gate
    // (`Main.mouseRight && Main.mouseRightRelease`, `:43333`) and the
    // removal requests — the C# removes in the draw pass, the port drains
    // them in the tick. `vampireSeed` gates the sub-10 duration hides
    // (`Main.cs:44442`).
    buff_alpha: &mut [f32; crate::buffs::MAX_BUFFS],
    buff_removals: &mut Vec<usize>,
    buff_right_click: bool,
    vampire_seed: bool,
    // `Player.HasNPCBannerBuff`'s table (`Player.cs:44197`): the banner list
    // the Monster Banner's buff tooltip prints (`Main.cs:21779-21853`).
    npc_banner_buff: &[bool],
    // `Main.mouseNPCIndex/mouseNPCType` (`Main.cs:834-836`): the housing
    // head riding the cursor (`DrawInterface_38_MouseCarriedObject`,
    // `Main.cs:46363-46388`).
    mouse_npc: housing::MouseNpc,
    // The town-chatter UI (S1-E-10b): `Player.talkNPC` + `Main.npcChatText`
    // (`NPCChatPanel.Draw`, `Main.cs:46939-46942` → `GUIChatDraw`). The
    // bubble's hover pick reads the NPC list + player already passed above.
    talk_npc: Option<usize>,
    npc_chat_text: &str,
    // c22830 — `NPCChatPanel.Close`'s `ClearNPCChatText` (`NPCChatPanel.cs:54-57`,
    // `:267-276`) runs inside the draw (`GUIChatDraw` → `NPCChatPanel.Draw`):
    // the caller passes a flag and clears `App.npc_chat_text` on it after the
    // HUD pass (the text argument itself is immutable here).
    close_chat_text: &mut bool,
    // `Main.cursorOverride` (`Main.cs:46451-46467`): the shift/alt hover
    // cursor id (-1 = none) — the SELL (10) / TRASH (6) / transfer (8/9) /
    // favourite (3) icons replace the normal cursor. W4-e19.
    cursor_override: i32,
    // W4-g79 — the cursor interact-icon pass
    // (`DrawInterface_40_InteractItemIcon`, `Main.cs:46201-46280`): the
    // world the biome-torch/campfire hold-style conversions read.
    world: &tr_core::world::World,
    // S1-W4-g81 residuals — the 10-frame cache linger (`Main.cs:46227`):
    // the `(kind, time)` pair the verification left (the batch-H keep-one
    // compose — g79's module draws, g81's cache feeds the linger arm).
    icon_cache: (u16, i32),
    // The sign dialog half (W4-f22): `GUIChatDraw`'s gate
    // (`Main.cs:47953` — `(npcChatText != "" || sign != -1) && !editChest`),
    // `CanHoldConversation`'s sign arm (`NPCChatPanel.cs:276-283`), the
    // `OpenSign` interaction's `Main.editSign` label switch
    // (`NPCInteractions.cs:22-29`) and the panel's caret blinker
    // (`NPCChatPanel.cs:254-261` — the panel's own private
    // `textBlinkerCount/State`, `:20-22`, kept in `App::npc_chat_blinker`,
    // separate from `Main.instance.textBlinkerCount/State`, A08-0369).
    sign_open: bool,
    edit_sign: bool,
    chest_editing: bool,
    // `Main.imePanelAnchor` (`Main.cs:41917-41924`, the sign editor's
    // `NPCChatPanel.cs:253` `vector2 + (0, 54)` target, xAnchor 0): recorded
    // by `npc_chat::draw_panel` for the window layer's `set_ime_cursor_area`.
    sign_ime_anchor: &mut Option<(f32, f32)>,
    // `Main.signBubble`/`signX`/`signY` (`Main.cs:2261-2265`) — the
    // placed-sign bubble anchor (`DrawInterface_19_SignTileBubble`,
    // `Main.cs:46965-46988`). `None` while the latch is clear. W4-f22.
    sign_bubble_anchor: Option<(i32, i32)>,
    // `Main.signHover`'s record text (`Main.cs:44074-44119`) - the hover
    // tooltip's preview. `None` while no sign is hovered. W4-f22.
    sign_hover_text: Option<&str>,
    // `Main.LocalPlayer.difficulty` (`Main.cs:21736`: 0 softcore / 1
    // mediumcore / 2 hardcore / 3 Journey) — the research rows' gate, fed
    // live from the active player's difficulty independent of the Journey
    // menu's `CreativeUI.Blocked` gate (`journey` below).
    player_difficulty: u8,
    // `Main.LocalPlayerCreativeTracker.ItemSacrifices` (`Main.cs:21736`):
    // the live sacrifice tracker the research rows read in every tooltip
    // context — shop/chest/dialogue included.
    research_tracker: &crate::research::ResearchTracker,
    // `ItemSlot.ShiftInUse` (`ItemSlot.cs:300-310`: `PressingShift() ||
    // ShiftForcedOn`): the live pressed-shift latch, shop or not.
    shift_pressed: bool,
    // The Journey powers menu (W4-c24) — `CreativeUI.Draw`
    // (`Main.cs:42798`): the toggle button draws for every Journey player
    // (difficulty 3, unblocked), the window while `Enabled`. The weather
    // tuple carries the live values the wind/rain sliders read
    // (`GetSliderValueInner`, `CreativePowers.cs:1193-1196`/`:1332-1335`).
    journey: Option<(
        &journey::JourneyMenu,
        &crate::research::ResearchTracker,
        &crate::creative::CreativePowers,
        // (windSpeedCurrent, windSpeedTarget, cloudAlpha, maxRaining)
        (f32, f32, f32, f32),
        // (`Main.netMode`, `Main.countsAsHostForGameplay[Main.myPlayer]`)
        (u8, bool),
        // A08-0057: `PlayerInput.IgnoreMouseInterface` — the powers UI has no
        // hovered element while an item is in use.
        bool,
    )>,
    // `Player.CurrentLoadoutIndex` (`Player.cs:3207`) — the equipment-slot
    // palette + the loadout buttons' active frame.
    current_loadout: usize,
    // The loadout-change flash factor (`ItemSlot.GetColorByLoadout:2786-2791`).
    loadout_flash: f32,
    // `Main.loadoutMouseOver` (`Main.cs:43088`) — the hovered-button latch the
    // `DoStatefulTickSound` 12 cue reads and writes.
    loadout_mouse_over: &mut i32,
    // The LIVE equip set's share word (`App.equip_share_flags`) — the
    // Extra_310-312 badge on a non-air shared slot (`ItemSlot.cs:2485-2488`).
    equip_share_flags: u32,
    // W4-f28 — the tooltip's world/session gates (`Main.expertMode`, the
    // downed latches, the seed flags, `Main.npcShop`, the master/disco
    // colour animators): the second-half rows read them through
    // `TooltipContext.world`.
    tooltip_world: tooltip_lines2::TooltipWorld,
    // `ReportHappiness.Condition` (`NPCInteractions.cs:291-298`): the
    // Happiness button draws when the talked NPC is not homeless
    // (`NPC.CanShowHomelessText`, `NPC.cs:94828-94841`) and the latched
    // `currentShoppingSettings.HappinessReport` is non-empty.
    happiness_button: bool,
    // The chat portrait (W4-g58 retire, `Main.DrawNPCPortrait`,
    // `Main.cs:41388-41527`): the hop clock (`npcChatPortraitFrameCounter`,
    // read-then-increment at `:41405` INSIDE `draw_portrait` after its gates
    // — the caller passes `&mut` and must not tick separately), `Main.
    // DialoguePortraitPreference` (`Settings.portrait_preference`) and the
    // Zoologist lycanthrope predicate (`NPC.ShouldBestiaryGirlBeLycantrope`,
    // the world flags ride the App).
    portrait_frame_counter: &mut i32,
    portrait_preference: u8,
    portrait_lycanthrope: bool,
    // W4-f30 — the Dryad's Stardew bit (`NPCInteractions.cs:79-103`): the
    // "Give Cola" button (`StardewTalk.GiveColaButtonText`, `:92-95`) shows
    // while the cola is held + the Dryad is the talk
    // NPC (the caller folds `CanDryadPlayStardewAnimation`).
    stardew_button: bool,
    // `Main.item[]` — the dropped-item hover walk (`DrawMouseOver`,
    // `Main.cs:44017-44044`).
    items: &[crate::item::ItemDrop],
    // `Main.hideUI` (`Main.cs:2267`): the F11 toggle stops the interface
    // layer loop at layer 8 (`DrawInterface_8_CheckF11UIHideToggle`,
    // `:46175-46183`). The emote/NPC-chat bubbles are layer 1_1
    // (`:44730-44734`) — BEFORE the check — so they keep drawing.
    hide_ui: bool,
    // S1-W4-g81 residuals — `DrawInterface_40_InteractItemIcon`
    // (`Main.cs:46201-46280`): the held-tool cursor icon + the 10-frame
    // cache linger. `icon_enabled` is `Player.cursorItemIconEnabled`; the
    // union's duplicate `_icon_cache_linger` alias was folded into the
    // canonical `icon_cache` above (the same `(kind, time)` pair, `:46227`).
    // K10-1: the gate now lives inside `interact_icon::draw`, so `draw_hud`
    // itself no longer reads it.
    _icon_enabled: bool,
    // W4-g86 research/244 phase 1 — the layer-40 ID override's state:
    // `Player.cursorItemIconID/Text/Push/Reversed` (`Player.cs:1852-1858`).
    // `(id, push, reversed, text)` — the C# field order of the draw reads
    // (:46221/:46254/:46248/:46267).
    icon_override: (i32, i32, bool, &str),
    // The layer-40 head gate's `Main.HoveringOverAnNPC || mouseInterface`
    // (`Main.cs:46203`): the port's resolved NPC-hover / over-UI pair.
    icon_suppressed: bool,
    // W4-g50 (`DeserializeNetAnchor`, `EmoteBubble.cs:100-109`): the 91-synced
    // emote bubbles anchor on the local player's slot, the peer snapshots and
    // the projectile pool. The union dropped these three bindings from the
    // signature while keeping both `emotes::draw` call sites — restored here
    // so every anchor resolves (the g50 task's own names).
    emote_local_id: u32,
    emote_remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    emote_projectiles: &crate::projectile::ProjectilePool,
    // K10-7: `fancy UIs` (achievements / debug screens) are drawn by
    // `IngameFancyUI` AFTER the interface and re-paint the cursor last
    // (`IngameFancyUI.cs:220-223`). When the caller owns that later cursor
    // pass it sets this so the layer-36 draw is skipped here (otherwise the
    // cursor would be composited under the fancy screen).
    suppress_cursor: bool,
    // K10-6 review P2: the HUD draws on the logical grid, but the
    // world-anchored interface elements (chat overheads, emote/NPC/sign
    // bubbles, breath bubbles, the world hover ray) must keep the physical
    // `GameViewMatrix.Zoom` transform. Dividing the zoom by `Main.UIScale`
    // before feeding them into the scaled `ui` batch yields exactly the
    // physical result: `(world-cam)*(zoom/S) + logical/2` scales by S to
    // `(world-cam)*zoom + physical/2`.
    ui_scale: f32,
    // `Main._mouseTextCache.noOverride` (`Main.cs:46197`) — set by
    // `MinimapFrame.cs:162-164` while a minimap button is hovered: every later
    // `MouseText` is suppressed. K10-20.
    mouse_text_no_override: bool,
    // Layer 35 death text: drawn after the chat/panels and BEFORE the final
    // (layer-36) cursor (`Main.cs:46048-46052`). K10-12.
    death: Option<DeathScreen<'_>>,
    // c22256 — `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`):
    // the inventory chrome hover tests carry `!IgnoreMouseInterface` —
    // defence counter (`Main.cs:43285`), PVP toggle/team grid (`:43810`,
    // `:43855`) — and the port's `App::ignore_mouse_interface` is the same
    // predicate. Suppresses hover highlights/tooltips and icon presses while an
    // item is in use.
    ignore_mouse_interface: bool,
    // `Main.LocalPlayerHasPendingInventoryActions()` (`Main.cs:43731-43738`):
    // the quick-stack/sort hover gate (`:41842`/`:41878`; c0743).
    pending_inventory_actions: bool,
    // `Main.CaptureModeDisabled` (`Main.cs:296`): the hovered page-tab 3
    // label is `Lang.inter[115]` while it is set and `Lang.inter[81]`
    // otherwise (`Main.cs:42254`).
    capture_mode_disabled: bool,
    // `Player.mouseInterface` (`Main.cs:44200`): the App's per-frame
    // `mouse_interface_now()` snapshot — the hover chat-bubble pick clears
    // while the pointer is over the interface (c22962/c22963).
    mouse_interface: bool,
    // `GlyphTagHandler.GlyphStyle` (`Main.cs:4386`/`:4621-4624`,
    // `settings.glyph_style`): the chat `[g:N]` glyph row (-1 auto).
    glyph_style: i32,
    // A08-0016 — `Main.Achievements`: the completed flags the advisor card's
    // `GetBestCards` filters on (`UI/AchievementAdvisor.cs:167-183`).
    achievement_mgr: &crate::achievements::AchievementManager,
    // A08-0016 — `Main.achievementAdvisorMouseOver`: the `DoStatefulTickSound`
    // hover latch (`UI/AchievementAdvisor.cs:75`, `Main.cs:1408`).
    achievement_advisor_mouse_over: &mut bool,
    // A08-0013 — `Main.DrawHairWindow`'s draw pass: the `Player_Hair_*`
    // previews ride `player_assets`, the downed flags come from `world`,
    // the read-only state snapshot from the `draw_hud` call site.
    player_assets: &crate::render::entities::PlayerAssets,
    hair_window_state: hair_window::HairWindowDrawState,
    // A07-0167 — the layer-31 `DrawBuilderAccToggles` quads the caller captured
    // (it owns the `&mut Player` click write + `Menu_Tick` cue); spliced into
    // `r.ui` between the hotbar (30) and the mouse text (33) / chat (34).
    builder_acc_quads: Vec<tr_render::SpriteInstance>,
    // A08-0118 — `BirthdayParty.PartyIsUp` (`BirthdayParty.cs:25-32`): the
    // CloseUp/FullBodyRetro portrait dummy's party hat (`Main.DrawNPCExtras`,
    // `Main.cs:27601`, called from `DrawNPCDirect` `:26897-26900`).
    party_is_up: bool,
    // A08-0152 — `NurseHeal.TryAddCoins` / `TaxCollectorCollectTaxes.TryAddCoins`
    // (`NPCInteractions.cs:238-243`, `:263-268`): `Main.GetNurseHealCost()`
    // and the latched `currentShoppingSettings.PriceAdjustment`.
    nurse_heal_cost: i32,
    price_adjustment: f32,
    // A08-0356 — `DrawBuilderAccToggles`' hovered toggle
    // (`Main.cs:48718-48720` et al.): the layer-31 pass sets
    // `player.mouseInterface = true`, queues `MouseTextNoOverride(...)` and
    // sets `mouseText = true`. The column draw lives in `app/frame/draw.rs`
    // before `draw_hud` (only its quads are spliced here), so the hover flag
    // is threaded in to join the pending-text / mouseInterface claims.
    builder_toggle_hover: bool,
) {
    let zoom = zoom / ui_scale.max(1e-6);
    // `Main.LocalPlayer.hasRainbowCursor` (`Player.cs:2002`, cleared in
    // `ResetEffects` `:17088`, set in `UpdateVisibleAccessory` `:37333-37336`
    // only for the slots `UpdateVisibleAccessories` `:37092-37144` walks):
    // slots 3..9 need the unlock/usable gate AND `!hideVisibleAccessory[i]`,
    // slots 13..19 need the same `IsItemSlotUnlockedAndUsable` gate; the
    // item is read through `GetEffectiveArmor`.
    // K10-29.
    let rainbow_cursor = has_rainbow_cursor(player, equip, hide_visible_accessory);
    if hud_layer_scope(hide_ui) == HudLayerScope::Layer1_1Only {
        // The two layer-1_1 passes, then the layer-8 stop: nothing else of
        // the interface draws (resources 25, inventory 27, hotbar 30, mouse
        // text 33, cursor 36 all sit after the check).
        // A08-0346 — the layer-1_1 arm draws the world bubbles only; the
        // `UIEmotesMenu` wheel is layer 12 (`IngameFancyUI.Draw`,
        // `Main.cs:47381-47390`), after the layer-8 F11 stop.
        emotes::draw(
            r, lookups, screen, emotes_state, player, camera, zoom, mouse_pos, pulse,
            emote_local_id, emote_remote_players, npcs, emote_projectiles,
            false,
        );
        npc_chat::draw_bubble(
            r, lookups, npcs, player, camera, zoom, screen, mouse_pos, pulse, mouse_interface,
        );
        // `DrawInterface_8_CheckF11UIHideToggle` (`Main.cs:47408-47416`)
        // stops the layer loop after the layer-1_1 bubbles, so layer 33
        // (MouseText) and layer 36 (Cursor) never run; the tail cursor in
        // `DrawPendingMouseText` is gated on `_mouseTextCache.isValid`
        // (`Main.cs:46190-46196`), cleared every update by `MouseOversClear`
        // (`:17310`, `:47742-47745`), so F11 hides the game cursor too (c2530).
        return;
    }
    // A08-0347 — `DrawPlayerChatBubbles` (`Main.cs:64039-64043`) sits inside
    // `if (!hideUI)` under `UIScaleMatrix` BEFORE the combat text: it is drawn
    // by the post-world pass in `app/frame/draw.rs` ahead of
    // `combat_text::draw`, not at the HUD head.
    // `Main.ingameOptionsWindow`: layer 11 returns `false` while the window is
    // up (`Main.cs:47393-47406`), so the resource/inventory/hotbar layers after
    // it never draw.
    let options_window_open = ingame_options.is_some_and(|(_, o)| o.open);
    // A08-0128 — `IngameOptions.MouseOver` (`IngameOptions.cs:1468-1475`):
    // the pointer inside the padded options panel raises `Main.mouseText`
    // (and `mouseInterface`), suppressing the world/sign hover texts.
    let options_panel_hover = ingame_options.is_some_and(|(_, o)| {
        options_panel_claims_pointer(o.open, o.controls_open, mouse_pos, screen)
    });
    // `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:272`): the
    // layer-33 `hoverItemName` arm passes `(mouseX + 6, mouseY + 6)` through
    // `MouseText` while it is on (`Main.cs:46586-46589`).
    let opaque_tooltip_box = ingame_options.map_or(true, |(s, _)| s.opaque_tooltip_box);
    // A08-0017 — `ResourceSetsManager._activeSetConfigKey`
    // (`PlayerResourceSetsManager.cs:28,47-70`): the live `Settings.resource_sets`
    // (`PlayerResourcesSet`) key picks the health/mana HUD style every frame;
    // without the settings the C# default `"New"` applies.
    let resource_set = ingame_options.map_or("New", |(s, _)| s.resource_sets.as_str());
    // K10-13/K10-14: the emote/NPC/sign bubbles (layers 1_1/2/19) come
    // BEFORE the layer-25 resources; the resources block now follows the sign
    // bubble below.

    // `EmoteBubble.DrawAll` + the `UIEmotesMenu` state (M6-EMOTE-1). The
    // bubbles ride the world→UI transform (`GameViewMatrix.ZoomMatrix`,
    // `Main.cs:47696-47697`), so the pass takes the player + camera/zoom,
    // not a pre-baked screen position.
    emotes::draw(
        r,
        lookups,
        screen,
        emotes_state,
        player,
        camera,
        zoom,
        mouse_pos,
        pulse,
        emote_local_id,
        emote_remote_players,
        npcs,
        emote_projectiles,
        true,
    );

    // `DrawInterface_1_1_DrawEmoteBubblesInWorld`'s tail
    // (`Main.cs:47698-47702`): the hovered town NPC's chat bubble rides
    // the same world→UI transform as the emotes (`DrawNPCChatBubble`,
    // `Main.cs:44274-44300`).
    npc_chat::draw_bubble(
        r, lookups, npcs, player, camera, zoom, screen, mouse_pos, pulse, mouse_interface,
    );
    // `DrawInterface_19_SignTileBubble` (`Main.cs:46965-46988`): the placed-sign bubble rides the same world→UI
    // transform, BEFORE the dialog (layer 19 < 23). W4-f22. Layer 19 sits
    // after the layer-11 options stop, so the window skips it.
    if !options_window_open {
        npc_chat::draw_sign_bubble(
            r,
            lookups,
            player,
            camera,
            zoom,
            screen,
            sign_bubble_anchor,
            pulse,
        );
    }
    // `DrawInterface_21_HairWindow` (`Main.cs:46952-46958`) → `DrawHairWindow`
    // (`Main.cs:44856-45293`): layer 21 — after the layer-11 options stop,
    // after the layer-12 fancy-UI stop (bestiary/achievements/emotes/debug)
    // and before layer 23 (the chat dialog). A08-0013: the pure paint; the
    // stateful half (gate, scroll, hover latches, clicks, slider drags,
    // seed/recompose) is `crate::hair_window::frame_tick`.
    if !options_window_open
        && !suppress_cursor
        && !bestiary_open
        && !emotes_state.menu_open
        && hair_window_state.open
    {
        hair_window::draw_hair_window(
            r,
            lookups,
            world,
            player,
            player_assets,
            screen,
            (pulse.text * 255.0).round().clamp(0.0, 255.0) as u8,
            mouse_pos,
            &mut *chest_panel.coin_slot,
            *custom_currency_for_savings,
            &hair_window_state,
        );
    }
    // `DrawInterface_23_NPCSignsDialog` (`Main.cs:46939-46942`) →
    // `GUIChatDraw` (`:46709-46716`: `(npcChatText != "" || sign != -1) &&
    // !editChest`) → `NPCChatPanel.Draw` (`NPCChatPanel.cs:52-86`): the
    // dialogue panel while `CanHoldConversation` holds — `talkNPC >= 0`
    // OR a sign is open (`:276-283`). W4-f22: the sign half draws through
    // the same panel — the read display, the Edit/Save interaction and
    // the edit caret. Layer 23 precedes layer 25 (Resource Bars) in
    // `SetupDrawInterfaceLayers` (`Main.cs:45983-45997`), so the resources /
    // buffs paint OVER the dialogue panel; the panel gate is after the
    // layer-11 options stop, so the window skips it.
    // c22830-c22833 — `GUIChatDraw` (`Main.cs:47949-47956`): the OUTER gate is
    // `(npcChatText != "" || sign != -1) && !editChest` — NOT `talkNPC >= 0`.
    // The `CanHoldConversation` check (`talkNPC >= 0 || sign != -1`,
    // `NPCChatPanel.cs:276-283`) sits INSIDE `NPCChatPanel.Draw`: a false arm is
    // `Close()` (`:54-57`, `:267-276`) which clears `Main.npcChatText` (and
    // resets `_lastHovered`) without painting the panel or the portrait. This
    // keeps the empty panel/portrait off the screen when the text was cleared
    // while `talkNPC` stayed set (shop open, reforge, guide crafting, options).
    if !options_window_open && (!npc_chat_text.is_empty() || sign_open) && !chest_editing {
        if talk_npc.is_none() && !sign_open {
            // `CanHoldConversation` false → `Close()` (`NPCChatPanel.cs:54-57`,
            // `:267-276`): `Main.npcChatText = ""` (applied by the caller after
            // this pass, with `npc_chat_last_hovered = -1`).
            *close_chat_text = true;
        } else {
            // `GUIChatDraw` → `NPCChatPanel.Draw` (`NPCChatPanel.cs:52-86`): the
            // dialogue panel while `talkNPC >= 0` OR a sign is open
            // (`CanHoldConversation`, `:276-283`). The union spliced three
            // per-feature copies of this call (dryad-status / sign / happiness);
            // the g58/JFL/f22/p49 union's single `draw_panel` takes ALL of their
            // gates, so one call carries every mechanic.
            let talk_ref = talk_npc.and_then(|i| npcs.get(i));
            let chat_ctx = npc_chat::InteractionCtx {
                sign_open,
                edit_sign,
                talk_kind: talk_ref.map(|n| n.kind),
                talk_type: talk_ref.map_or(0, |n| n.kind.cs_id() as i32),
                stardew: stardew_button,
                // `PetAnimal.Condition` (`NPCInteractions.cs:155-158`):
                // `NPCID.Sets.IsTownPet[TalkNPCType]`.
                pet: npc_chat::is_town_pet_interaction(npcs, talk_npc),
                happiness: happiness_button,
                can_show_homeless: crate::happiness::can_show_homeless_text(talk_ref),
                angler_quest_finished: world.angler_quest_finished,
                hard_mode: world.hard_mode,
                is_day: npc_chat::is_it_day(world), // A08-0185
                transformed_zoologist: crate::happiness::should_bestiary_girl_be_lycantrope(
                    world.blood_moon,
                    world.day_time,
                    world.moon_phase,
                ),
                // A08-0152 — `TryAddCoins` (`NPCInteractions.cs:238-243`, `:263-268`).
                tax_money: world.tax_money,
                price_adjustment,
                nurse_heal_cost,
            };
            npc_chat::draw_panel(
                r,
                lookups,
                screen,
                npc_chat_text,
                pulse,
                mouse_pos,
                npc_chat_blinker,
                &chat_ctx,
                glyph_style,
                // `Platform.Get<IImeService>().CompositionString`
                // (`NPCChatPanel.cs:244`): the live winit preedit, shared with
                // the chat input (`ChatMonitor::ime_composition`).
                &chat_state.ime_composition,
                sign_ime_anchor,
            );
            // `NPCChatPanel.cs:79` — `Main.DrawNPCPortrait(color,
            // rectangle.TopLeft())` right after the text, before the buttons
            // (the port draws the buttons inside `draw_panel`; the portrait
            // overlays the panel's top-left corner either way — it sits
            // OUTSIDE the 500-wide box at x−62). The Detailed arm ports;
            // CloseUp/FullBodyRetro/Disabled gate inside (`chat_portrait`).
            if let Some(n) = talk_npc.and_then(|i| npcs.get(i)) {
                // The live interaction count: every conditioned
                // `NPCInteractions.All` entry ([`npc_chat::live_interactions`]).
                let panel = npc_chat::panel_rect(
                    lookups,
                    screen,
                    npc_chat_text,
                    npc_chat::live_interactions(&chat_ctx).len(),
                );
                chat_portrait::draw_portrait(
                    r,
                    lookups,
                    n,
                    Vec2::new(panel[0], panel[1]),
                    portrait_frame_counter,
                    portrait_preference,
                    portrait_lycanthrope,
                    ui_scale,
                    // A08-0118 / A08-0306 — the party hat's
                    // `BirthdayParty.PartyIsUp` + `Main.moonPhase`/`dayTime`
                    // and the rainbow-slime hue clock (`pulse.global_time` =
                    // `Main.GlobalTimeWrappedHourly` wrapped at 3600 s).
                    chat_portrait::PortraitEnv {
                        party_is_up,
                        moon_phase: world.moon_phase,
                        day_time: world.day_time,
                        global_time: pulse.global_time,
                    },
                );
            }
        }
    }
    // `DrawInterface_25_ResourceBars` (`Main.cs:46913`): the classic life / mana / breath
    // resources are the first interface layer AFTER the world-anchored bubbles
    // (1_1/2/19), before the inventory (27) and the hotbar (30). The breath
    // meter's anchor walk reads the inventory / options / fancy-UI state
    // (`Main.DrawInterface_Resources_Breath`, `Main.cs:44551`).
    // `Main.cs:44325` gates the whole pass on
    // `!ingameOptionsWindow && !playerInventory && !inFancyUI`; with the bestiary
    // open the bars are drawn AFTER the fancy state instead (`:44318-44329`
    // vs `IngameFancyUI.cs:204-223`). K10-9/K10-15.
    // c22835 — `Main.inFancyUI` (`Main.cs:44325`): in this branch the port's
    // fancy-UI states are the emote wheel (`UIEmotesMenu` opened through
    // `IngameFancyUI.OpenUIState(new UIEmotesMenu())`, `Main.cs:43530-43537`)
    // and, in the separate branch below, the bestiary. `GUIBarsDrawInner`
    // draws the bars/breath for every fancy state but gates the buff row on
    // `!inFancyUI`.
    let in_fancy_ui = bestiary_open || emotes_state.menu_open;
    // A08-0137 — the HUD buff row's hovered slot (`DrawInterface_Resources_Buffs`
    // `Main.cs:44369-44390`): its `MouseTextHackZoom(..., noOverride: true)` is a
    // pending MouseText (pending pass below), not an inline label, and its
    // `_mouseTextCache.noOverride` blocks the later world/sign hovers (`:20449`).
    let mut hud_buff_hover: Option<usize> = None;
    if !options_window_open && !in_fancy_ui {
        resources::draw(
            r,
            lookups,
            screen,
            player,
            camera,
            zoom,
            pulse,
            inventory_open,
            // `Main.ingameOptionsWindow` — the options panel's open flag.
            options_window_open,
            // This branch is only the non-fancy HUD; the emote wheel and the
            // bestiary draw their GUIBarsDraw inside their own branches below
            // (`IngameFancyUI.cs:204-223`).
            false,
            // A08-0017 — the `PlayerResourcesSet` style key.
            resource_set,
        );
        // `Main.cs:44325` gates the buff row on `!ingameOptionsWindow &&
        // !playerInventory && !inFancyUI` (and `!CaptureManager.Active`,
        // unmodelled). K10-9; c22835.
        if let Some(p) = player.filter(|_| !inventory_open && !in_fancy_ui) {
            let hovered = resources::draw_buffs(
                r,
                lookups,
                p,
                buff_alpha,
                mouse_pos,
                buff_right_click,
                buff_removals,
                vampire_seed,
                ignore_mouse_interface,
            );
            // `DrawInterface_Resources_Buffs`' tail (`Main.cs:44369-44390`): the
            // hovered buff's name and description through `MouseTextHackZoom`
            // (`noOverride: true`); captured here and emitted in the pending pass
            // below (A08-0137), where the misc-page twin already draws.
            hud_buff_hover = hovered.filter(|&slot| {
                p.buffs.buff_type.get(slot).is_some_and(|&b| b > 0)
            });
        }
    }
    // `Main.DrawBestiaryIcon(num, num2)` (`Main.cs:42099`): the button rides
    // the open inventory's top row, before the slots.
    // K1-1: both buttons follow `Main.ChestOrShopUIVisible` (`:42434-42444`,
    // `:42379-42389`) — the same predicate the trash slot shift uses — and the
    // `Main.editChest` +24 y. Captured before `chest::draw` moves the panel.
    let chest_or_shop_ui_visible = inventory::chest_or_shop_ui_visible(
        chest_panel.chest,
        shop.is_some(),
        crafting_open,
    );
    let edit_chest = chest_panel.editing;
    // `Main.ResetInventoryState`'s `Main.equipPageMouseOver = -1`
    // (`Main.cs:3443`): the page-tab latch must not survive a closed
    // inventory, otherwise re-opening with the cursor on the same tab
    // suppresses the `PlaySound(12)` enter tick (`ui/chrome.rs:204-210`).
    if !inventory_open {
        chrome::reset_equip_page_hover();
    }
    if inventory_open {
        bestiary::draw_inventory_button(
            r,
            lookups,
            mouse_pos,
            chest_or_shop_ui_visible,
            edit_chest,
            ignore_mouse_interface,
            pending_inventory_actions,
        );
    }

    // `IngameFancyUI.OpenUIState(Main.BestiaryUI)` (`Main.cs:43592`): the
    // bestiary covers the interface while open (the state's draw replaces
    // the HUD behind it).
    if bestiary_open {
        // F604 c2411 / F353 c2594 / F539 c2423 — the live HUD `UiPulse` and
        // `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`:1216`), threaded
        // into the state's draw (drop tooltip box, filter-grid hover pulse,
        // 32 px row icon pulse).
        bestiary::draw_screen_pulsed(
            r,
            lookups,
            screen,
            kill_tracker,
            bestiary_ui,
            bestiary_selected,
            mouse_pos,
            pulse,
            opaque_tooltip_box,
        );
        // `IngameFancyUI.cs:204-223`: after the state the source calls
        // `Main.instance.GUIBarsDraw()` (`:211`), so the life/mana/breath bars
        // paint OVER the bestiary page. K10-15.
        resources::draw(
            r,
            lookups,
            screen,
            player,
            camera,
            zoom,
            pulse,
            inventory_open,
            options_window_open,
            bestiary_open,
            // A08-0017 — the `PlayerResourcesSet` style key.
            resource_set,
        );
        // c22837 — `IngameFancyUI.Draw`'s tail (`IngameFancyUI.cs:211-227`):
        // after `GUIBarsDraw()` (`:211`) the source runs `Main.DrawMouseOver()`
        // (`:224`) and only then the cursor (`:227`). `Main.mouseText` was
        // cleared at `:206`; the pass below mirrors `Main.cs:44004-44122`:
        // resource-bar hover (`:44010-44013`, gated `!ghost`; the port carries
        // no `spectating`), `IngameFancyUI.MouseOver` (`:44016` → `:232-238`),
        // then the dropped-item / NPC world hovers (`:44017-44073`) and the
        // sign tooltip arm (`:44074-44120`) while no text was claimed.
        let mut bestiary_mouse_text = false;
        if let Some(p) = player.filter(|p| !p.ghost) {
            bestiary_mouse_text |= resources::try_to_hover(
                r,
                lookups,
                mouse_pos,
                screen,
                p,
                pulse,
                bestiary_mouse_text,
                resource_set,
            );
        }
        // `IngameFancyUI.MouseOver` (`IngameFancyUI.cs:232-238`):
        // `Main.inFancyUI && Main.InGameUI.IsElementUnderMouse()` raises
        // `Main.mouseText`. `IsElementUnderMouse` (`UserInterface.cs:353-360`)
        // is true while the pointer is over a child element of the state — the
        // bestiary's container (`panel_rect`, `UIBestiaryTest.BuildPage`
        // `:73-86`); outside it the state itself is not counted.
        if in_rect(mouse_pos, bestiary::panel_rect(screen)) {
            bestiary_mouse_text = true;
        }
        if !bestiary_mouse_text {
            // `Main.cs:44017-44044`: the dropped-item walk, then the NPC walk
            // (`:44046-44070` HoverOverNPCs).
            let mouse_world =
                world_hover::mouse_world_point(
                    mouse_pos,
                    camera,
                    zoom,
                    screen,
                    player.map_or(1.0, |p| p.grav_dir),
                );
            if let Some(drop) = world_hover::hovered_drop(items, lookups, mouse_world) {
                let (label, color) =
                    world_hover::drop_hover_text_with_world(drop, &tooltip_world);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, color, screen, pulse,
                );
                bestiary_mouse_text = true;
            } else if let Some(rp) =
                world_hover::hovered_remote_player(emote_remote_players, mouse_world)
            {
                // `Main.cs:44048-44071`: the stealthed remote player's
                // `name: life/lifeMax2` (+ PvP flag) in the difficulty colour.
                let (label, color) = world_hover::remote_player_hover_text(rp);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, color, screen, pulse,
                );
                bestiary_mouse_text = true;
            } else if let Some(i) = world_hover::hovered_npc_with_lookups_and_hunter(
                npcs,
                mouse_world,
                lookups,
                player.is_some_and(|p| p.detect_creature),
            ) {
                let label = world_hover::npc_hover_text(npcs, i);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, [1.0; 4], screen, pulse,
                );
                bestiary_mouse_text = true;
            }
        }
        // `Main.cs:44074-44120`: the sign hover arm (`!mouseText && signHover
        // != -1 && !player.mouseInterface && !IsNullOrWhiteSpace`). The
        // `mouseInterface` half is the pointer over the bestiary state handled
        // above; `draw_sign_hover_tooltip` keeps the whitespace gate (`:44074-44119`).
        if let Some(text) =
            sign_hover_text.filter(|_| !bestiary_mouse_text && !mouse_text_no_override)
        {
            tooltip::draw_sign_hover_tooltip(
                r,
                lookups,
                mouse_pos,
                text,
                screen,
                pulse,
                opaque_tooltip_box,
            );
        }
        // The bestiary is a fancy-UI state: `DrawInterface_12_IngameFancyUI`
        // (`Main.cs:47381-47391`) returns false for it, stopping the layer loop
        // before layer 36's cursor. `IngameFancyUI.Draw` draws the cursor itself
        // after the state (`IngameFancyUI.cs:220-223`, `Main.DrawCursor`), so the
        // early return must not skip the cursor pass. K10-7: unless the caller
        // owns the later fancy-UI cursor pass. The C# fancy-UI draw is the
        // non-smart `DrawCursor(DrawThickCursor())` (`IngameFancyUI.cs:227`,
        // `Main.cs:63843`), so the smart arm stays off here.
        if !suppress_cursor {
            cursor::draw_thick_cursor(
                r,
                lookups,
                cursor_state,
                mouse_pos,
                rainbow_cursor,
                pulse.global_time,
                mouse_border_color,
            );
        }
        return;
    }

    // A08-0135 — the emote wheel is `Main.inFancyUI` too: `IngameFancyUI.Draw`
    // (`IngameFancyUI.cs:190-229`, `Main.cs:47386-47389`) draws the
    // `UIEmotesMenu` state, then `GUIBarsDraw()`, `DrawMouseOver()` and the
    // cursor, and returns false so the later layers (inventory 27, hotbar 30,
    // mouse text 33, death 35, cursor 36) never draw. The wheel state was
    // already drawn by `emotes::draw` above; this tail mirrors the bestiary
    // branch: bars after the state, the DrawMouseOver pass (`Main.cs:44004-
    // 44122`) with the wheel panel as the `IngameFancyUI.MouseOver`
    // (`IsElementUnderMouse`) hit, then the cursor, then early-return.
    if emotes_state.menu_open {
        resources::draw(
            r,
            lookups,
            screen,
            player,
            camera,
            zoom,
            pulse,
            inventory_open,
            options_window_open,
            true,
            resource_set,
        );
        let mut emote_mouse_text = false;
        if let Some(p) = player.filter(|p| !p.ghost) {
            emote_mouse_text |= resources::try_to_hover(
                r,
                lookups,
                mouse_pos,
                screen,
                p,
                pulse,
                emote_mouse_text,
                resource_set,
            );
        }
        // `IngameFancyUI.MouseOver` (`IngameFancyUI.cs:232-238`): a pointer
        // over the wheel's child elements (its panel box) raises `mouseText`.
        if in_rect(mouse_pos, emotes::panel_rect(screen, true)) {
            emote_mouse_text = true;
        }
        if !emote_mouse_text {
            let mouse_world =
                world_hover::mouse_world_point(
                    mouse_pos,
                    camera,
                    zoom,
                    screen,
                    player.map_or(1.0, |p| p.grav_dir),
                );
            if let Some(drop) = world_hover::hovered_drop(items, lookups, mouse_world) {
                let (label, color) =
                    world_hover::drop_hover_text_with_world(drop, &tooltip_world);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, color, screen, pulse,
                );
                emote_mouse_text = true;
            } else if let Some(rp) =
                world_hover::hovered_remote_player(emote_remote_players, mouse_world)
            {
                let (label, color) = world_hover::remote_player_hover_text(rp);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, color, screen, pulse,
                );
                emote_mouse_text = true;
            } else if let Some(i) = world_hover::hovered_npc_with_lookups_and_hunter(
                npcs,
                mouse_world,
                lookups,
                player.is_some_and(|p| p.detect_creature),
            ) {
                let label = world_hover::npc_hover_text(npcs, i);
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &label, [1.0; 4], screen, pulse,
                );
                emote_mouse_text = true;
            }
        }
        if let Some(text) =
            sign_hover_text.filter(|_| !emote_mouse_text && !mouse_text_no_override)
        {
            tooltip::draw_sign_hover_tooltip(
                r,
                lookups,
                mouse_pos,
                text,
                screen,
                pulse,
                opaque_tooltip_box,
            );
        }
        if !suppress_cursor {
            cursor::draw_thick_cursor(
                r,
                lookups,
                cursor_state,
                mouse_pos,
                rainbow_cursor,
                pulse.global_time,
                mouse_border_color,
            );
        }
        return;
    }

    let mut open_hover: Option<inventory::HoverRef> = None;
    // `DrawBuffIcon`'s `drawBuffText` (`Main.cs:42423`, the misc page's buff
    // grid): the hovered buff slot, whose name/tooltip the misc branch prints
    // (`:42434-42454`). `None` on every other page.
    let mut open_buff_hover: Option<usize> = None;
    // W4-f28 — the hovered shop stock row (`Main.cs:42908-42911`'s
    // `ItemSlot.Handle` context-15 hover); set by the shop draw block.
    let mut shop_hover: Option<&crate::shop::ShopEntry> = None;
    // `Main.LocalPlayer.chest` (`Player.cs:2876`) — the favourite rows'
    // bank-blocked notice (`Main.cs:21058-21065`); captured before `chest::draw`
    // moves the panel state.
    let open_chest = chest_panel.chest;
    // `Main.mouseItem.IsAir` (`Main.cs:42525`): every accessory tick draw and hit
    // is gated on the cursor holding nothing.
    let mouse_item_is_air = mouse_item.kind == 0 || mouse_item.count == 0;
    // `Main.MouseDisplayItem.IsAir` (`Main.cs:3167-3177` + `Item.cs:379-389`):
    // the `FakeCursorItem.Item` while it is non-air (`FakeCursorItem.cs:13-33`),
    // else `Main.mouseItem`; `Item.IsAir` is `type <= 0 || stack <= 0`.
    let mouse_display_air = mouse_display_item_is_air(mouse_item, fake_cursor);
    // `Main.mouseItem.dye > 0` — the dye-slot dim gate (`GetDimSlotForMouseItem`,
    // `ItemSlot.cs:1382`): a carried dye does not dim the dye slots.
    // c22838 — `ITEMS` has 6196 entries while `mouse_item.kind` is a u16 (a
    // `SyncEquipment` packet / save can carry an out-of-range id): index via
    // `get` (empty/unknown kinds are not dye), like `Item.SetDefaults`'s
    // out-of-range clamp to 0.
    let mouse_item_is_dye = crate::itemdata::ITEMS
        .get(mouse_item.kind as usize)
        .is_some_and(|d| d.dye > 0);
    // The housing page's cell hover (`Main.cs:43148-43168`), which the tooltip
    // layer prints instead of an item name.
    let mut open_housing: Option<(usize, Option<usize>)> = None;
    // The hovered loadout button's `UI.LoadoutN` mouse text
    // (`Main.DrawLoadoutButtons:41972`), printed instead of an item tooltip.
    let mut loadout_hover_text: Option<String> = None;
    // `Main.DrawDefenseCounter`'s hover text (`Main.cs:43285-43305`), printed
    // through the pending-mouse-text layer; it also sets `mouseInterface`
    // (`:43287`), so it suppresses the slot tooltip under the shield.
    let mut defense_hover_text: Option<String> = None;
    // c2533 — the crafting filter tab label and the recipe tooltip are pending
    // mouse texts in C#: `HoverOverCraftingItemButton` only sets `HoverItem` +
    // `MouseHover(22)` (`Main.cs:43380-43388`), and `DrawPendingMouseText`
    // (`:46103` → `:46190-46196`) draws them AFTER layers 36/38/39/40. Capture
    // them while the crafting panel draws, then emit with the pending text.
    let mut craft_filter_text: Option<String> = None;
    let mut craft_hover_item: Option<ItemSlot> = None;
    // A08-0143 — the context of `craft_hover_item` (`Main.cs:43387-43388`
    // → 22 for `HoverOverCraftingItemButton`; `NewCraftingUI.cs:506-522`
    // → 42 for `ItemSlot.MouseHover(recipe.createItem, 42)` on the detail
    // slot's non-selected/unavailable arm).
    let mut craft_hover_context = 22i32;
    // A08-0142 — the open world chest's hovered context-3 slot
    // (`ChestUI.cs:378-382` → `ItemSlot.Handle(item, 3, slot)` → `MouseHover`,
    // `ItemSlot.cs:3187-3197`): `(item, tooltipSlot)` for the HoverItem chain.
    let mut chest_hover_item: Option<(ItemSlot, i32)> = None;
    // c22308/c22312/c22313/c22314: the material-row hover's `item.
    // SetNameOverride(theText)` group text (`CraftingUI.SetRecipeMaterialDisplayName`,
    // `CraftingUI.cs:430-444`) and c22307: the hovered unavailable recipe's
    // `_missingRequirementsTooltipText` (`NewCraftingUI.cs:528-531,545-553`).
    let mut craft_name_override: Option<String> = None;
    let mut craft_missing_reason: Option<String> = None;
    // F590/c2458 — `Main.DrawHotbarLockIcon`'s hover label
    // (`Main.cs:43628-43635`, `Lang.inter[5]`/`[6]`): captured while the
    // inventory draws, emitted through the pending-mouse-text pass below.
    let mut hotbar_lock_text: Option<String> = None;
    // A08-0016 — `AchievementAdvisor._hoveredCard` (`AchievementAdvisor.cs:24`):
    // the advisor card hovered this frame (reset like `Update()` at
    // `Main.cs:17148`); its name feeds the `DrawMouseHover` fake-item tooltip.
    let mut advisor_hover: Option<&'static str> = None;
    // `Main.cs:42242-42257`: a hovered equipment page tab sets
    // `hoverItemName` to the tab label (`Lang.inter[80]`/`[79]` and
    // `CaptureModeDisabled ? Lang.inter[115] : Lang.inter[81]`), printed
    // through the pending-mouse-text pass below.
    let mut page_tab_text: Option<String> = None;
    // `Main.HoverOverCraftingItemButton`'s
    // `if (focusRecipe != recipeIndex) HoverItem.tooltipSlot = 1;`
    // (`Main.cs:43389-43392`) is unreachable (A08-0349: the sole caller passes
    // `Main.focusRecipe`), so every craft hover keeps tooltipSlot 0; consumed
    // by the hover tooltip's `TooltipContext` below.
    let mut craft_tooltip_slot = 0i32;
    // `Main.LocalPlayer.inventory[Main.LocalPlayer.selectedItem].crit` — the
    // held item's own crit, which the tooltip's crit row subtracts
    // (`Main.cs:21105-21117`). The instance field already carries the prefix's
    // `crt` (`Item.Prefix`, `Item.cs:584`), so apply the held slot's prefix
    // to the fresh `SetDefaults` row. Hoisted above the crafting block so the
    // search context (c2460) and the hover context share one live value.
    let held_crit = crate::registry::get(inventory[selected].kind).map_or(0, |d| {
        crate::prefix::prefixed_stats_of(d, inventory[selected].prefix).crit
    });
    // F577/c2460 — the live `TooltipContext` the crafting search and the
    // hover tooltip share: `ItemFilters.BySearch.FitsFilter`
    // (`ItemFilters.cs:34-39`) runs the same
    // `MouseText_DrawItemTooltip_GetLinesInfo` against the live player state.
    // The hover pass below adds its hover-only fields (`prefix`, `flags`,
    // `shop_lines`, `tooltip_slot`).
    let base_tooltip_ctx = tooltip::TooltipContext {
        player,
        held_crit,
        world: tooltip_lines2::TooltipWorld {
            npc_shop: shop.is_some(),
            ..tooltip_world
        },
        // `Main.cs:21736`: the research rows gate only on
        // `LocalPlayer.difficulty == 3` + the creative tracker, never on the
        // Journey menu's `CreativeUI.Blocked` state (`journey` stays the
        // creative-panel draw gate).
        difficulty: player_difficulty,
        research: Some(research_tracker),
        inventory: Some(&inventory[..]),
        has_coin_gun: has_coin_gun(inventory, equip),
        held_kind: inventory[selected].kind,
        open_chest,
        show_loadout_share_hint: ingame_options
            .map_or(true, |(s, _)| s.show_loadout_share_hint),
        // `ItemSlot.ShiftInUse` (`ItemSlot.cs:300-310`): the live
        // `PressingShift() || ShiftForcedOn` state (`shift_pressed`, the
        // pressed-codes set `clicks.rs::shift_in_use` reads), fed every frame
        // whether or not a shop is open; the open-shop state's copy stays as
        // an extra override.
        shift_in_use: shift_pressed
            || shop_tooltip.as_ref().is_some_and(|st| st.shift_in_use),
        ..Default::default()
    };
    if inventory_open {
        // `GetEffectiveArmor`/`GetEffectiveDye` (`Player.cs:5690-5764`): the
        // shared item + its source loadout for each AIR equip slot (the ghost
        // icon + the Extra_313-315 badge). A live slot returns itself
        // (`sharedFromLoadout == None`), so only the genuinely shared ones
        // carry `Some`.
        let shared_armor: [Option<(ItemSlot, usize)>; 20] = std::array::from_fn(|i| {
            player.and_then(|p| {
                let (item, from) = p.get_effective_armor(i);
                from.map(|f| (item, f))
            })
        });
        let shared_dye: [Option<(ItemSlot, usize)>; 10] = std::array::from_fn(|i| {
            player.and_then(|p| {
                let (item, from) = p.get_effective_dye(i);
                from.map(|f| (item, f))
            })
        });
        // `Main.DrawInventory` (`Main.cs:42087`): the bounded 10x5 grid, the coin and
        // ammo columns, the equipment/vanity/dye columns (or the misc-equip page),
        // the trash slot and the "Inventory"/"Coins"/"Ammo" labels.
        // `Main.cs:43070`, `DoStatefulTickSound(ref Main.loadoutMouseOver, state)`
        // (`Main.cs:43088`, `:3461-3471`): the 12 cue fires when the hovered
        // button changes onto a button (not on leaving to -1). The hover is
        // probed before the draw so the audio borrow precedes `chest_panel`'s
        // move into `chest::draw` below. The live `ExtraAccessoryShow` flags
        // give the row count and `!PlayerInput.IgnoreMouseInterface`
        // (`:43063`) suppresses the hover (`state = -1`).
        let loadout_hover = if equip_page == 0 && !ignore_mouse_interface {
            let show = inventory::ExtraAccessoryShow::of(player);
            loadout::button_hit(
                screen.x,
                inventory::equip_page_base_y(screen.y, m_h, show),
                loadout::row_count(show.demon_heart, show.master),
                [mouse_pos.x, mouse_pos.y],
                ignore_mouse_interface,
            )
            .map_or(-1, |i| i as i32)
        } else {
            -1
        };
        if *loadout_mouse_over != loadout_hover {
            *loadout_mouse_over = loadout_hover;
            if loadout_hover != -1 {
                chest_panel.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
            }
        }
        // `Main.DrawPVPIcons` (`Main.cs:42089`) is the FIRST call inside
        // `DrawInventory`: the icons and team grid paint UNDER the equipment
        // columns and item grid. K10-17.
        chrome::draw_pvp_icons(
            r,
            lookups,
            screen,
            equip_page,
            m_h,
            pvp,
            mouse_pos,
            ignore_mouse_interface,
        );
        let hit = inventory::draw(
            r,
            lookups,
            screen,
            inventory,
            favorites,
            equip,
            selected,
            equip_page,
            npcs,
            mouse_pos,
            m_h,
            bank,
            bank_favorites,
            // `ChestUI.ButtonScale`/`ButtonHovered` (`ChestUI.cs:43-45`): the
            // bank transfer row animates the same pair the world chest uses
            // (`chest_panel` holds it; the two panels are never live together).
            &mut *chest_panel.button_scales,
            &mut *chest_panel.button_hovered,
            glow,
            // `Main.cs:42930-42995`: the raw `chest == -1 && npcShop == 0` gate
            // for the quick-stack/sort row (`:42930`/`:42967`).
            inventory::chest_or_shop_open(
                chest_panel.chest,
                shop.is_some(),
            ),
            // `Main.ChestOrShopUIVisible` (`Main.cs:3151-3164`, incl. the
            // crafting early-return): the trash/button shift (K1-18). The
            // bestiary/emote buttons use the same captured value (K1-1).
            chest_or_shop_ui_visible,
            // `Main.editChest` (`Main.cs:43574-43577`): the buttons' +24 y (K1-1).
            edit_chest,
            // `Player.hideVisibleAccessory` + `Main.mouseItem.IsAir`: the
            // accessory visible/hidden ticks (`Main.cs:42518-42555`).
            hide_visible_accessory,
            mouse_item_is_air,
            // `Main.cs:42470-42471`: the LIVE Demon Heart / master show pair
            // (`Player.cs:4276-4292`, W4-g87) — the slot-8 row joins the
            // columns once the unlock (or a stored item) shows it.
            inventory::ExtraAccessoryShow::of(player),
            // The misc-page pet/light/super-cart ticks (`Main.cs:42314-42373`).
            hide_misc,
            unlocked_super_cart,
            enabled_super_cart,
            // The quick-stack/sort buttons (`Main.cs:42930-42995`).
            stack_to_chests_mode,
            all_chest_stack_hover,
            inventory_sort_hover,
            current_loadout,
            loadout_flash,
            &shared_armor,
            &shared_dye,
            equip_share_flags,
            pulse,
            inventory_back,
            chest_panel.coin_slot,
            mouse_item_is_dye,
            mouse_item,
            player,
            // `Main.buffAlpha` + the misc page's grid/cancel seam
            // (`Main.cs:42416-42454` → `DrawBuffIcon`, `:44452-44513`).
            buff_alpha,
            buff_removals,
            buff_right_click,
            vampire_seed,
            map_style,
            // c23069/c23072 - `PlayerInput.IgnoreMouseInterface`: the misc
            // page's `DrawBuffIcon` hover/cancel block is gated on it.
            ignore_mouse_interface,
            pending_inventory_actions,
        );
        // The buttons' hover-edge ticks (`DoStatefulTickSound`, `Main.cs:3449`)
        // — played after the chest panel's audio borrow ends.
        for _ in 0..hit.hover_ticks {
            chest_panel.audio.play_menu("Menu_Tick");
        }
        open_hover = hit.hovered;
        open_housing = hit.housing;
        open_buff_hover = hit.buff_hover;
        if hit.loadout_hover >= 0 {
            loadout_hover_text = Some(loadout::hover_label(hit.loadout_hover as usize));
        }
        // `ItemSlot.MouseHover` (`ItemSlot.cs:3175-3177`): every non-air
        // hovered item stamps `_customCurrencyForSavings` with its
        // `shopSpecialCurrency` (plain items −1). The grid/coin/equipment
        // hovers run BEFORE the reforge draw in the C# (`Main.cs:42108-42127`
        // /`:42543` vs `:42731`); the port's grid items are all
        // plain (the shop rows live in their own stock), so the stamp is
        // the item default −1 — it clears a latched medal display.
        // A08-0348 — `ItemSlot.MouseHover` (`ItemSlot.cs:3183-3189`): an air
        // armour/vanity/dye cell resolves its shared-loadout ghost
        // (`GetSharedLoadoutItem`, `:3183-3186`) BEFORE the `!item.IsAir` latch
        // stamp, so hovering that ghost also clears a latched shop currency.
        if let Some(h) = open_hover {
            let shared = match h {
                inventory::HoverRef::Armor(i) => shared_armor.get(i).and_then(|s| s.as_ref()),
                inventory::HoverRef::Dye(i) => shared_dye.get(i).and_then(|s| s.as_ref()),
                _ => None,
            };
            let non_air = hover_item_for(equip, inventory, h, bank.map(|b| b.0))
                .is_some_and(|it| it.kind > 0 && it.count > 0)
                || shared.is_some_and(|(it, _)| it.kind > 0 && it.count > 0);
            if non_air {
                *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
            }
        }
        // `num20 = 174 + Main.mH` (`Main.cs:42232`), collapsed by
        // `(int)(56 * inventoryScale * (num19 - 9))` when `screenHeight < 950
        // && num19 >= 10` (`Main.cs:42231-42240`) — the same origin the click
        // arm and `mouse_interface_now` use.
        let num20 = inventory::equip_page_base_y(
            screen.y,
            m_h,
            inventory::ExtraAccessoryShow::of(player),
        );
        // `Main.DrawPageIcons(num20 - 32)` (`Main.cs:42240`). K10-27: the hover
        // gate reads the carried stack like the click table.
        let page_tab = chrome::draw_page_icons(
            r,
            lookups,
            screen,
            equip_page,
            num20 - 32.0,
            mouse_pos,
            (mouse_item.kind, mouse_item.count),
            mouse_item_is_dye,
            capture_mode_disabled,
            ignore_mouse_interface,
        );
        // `Main.DoStatefulTickSound(ref Main.equipPageMouseOver, num22)`
        // (`Main.cs:42240-42241`): the 12 cue fires when the hovered tab
        // changes to another tab (leaving to -1 is silent, `:3249-3259`).
        if chrome::page_hover_tick(page_tab) {
            chest_panel.audio.play_menu("Menu_Tick"); // `:3256` → `:3244`
        }
        // `Main.cs:42242-42257`: a hovered tab clears the hover item
        // (`ClearHoverItem()`, `:42244`) and sets `hoverItemName` to its
        // label — 1: `Lang.inter[80]`, 2: `Lang.inter[79]`, 3:
        // `CaptureModeDisabled ? Lang.inter[115] : Lang.inter[81]`.
        if let Some(tab) = page_tab {
            page_tab_text = match tab {
                1 => Some(crate::lang::inter(80)),
                2 => Some(crate::lang::inter(79)),
                3 => Some(if capture_mode_disabled {
                    crate::lang::inter(115)
                } else {
                    crate::lang::inter(81)
                }),
                _ => None,
            };
        }
        // `Main.DrawDefenseCounter(num39, num40)` (`Main.cs:42510-42513`): drawn
        // beside the last accessory row, only on the equipment pages.
        // `Player.statDefense` (accessory + buff systems, `Main.cs:43240`).
        if let Some((dx, dy)) = hit.defense_anchor {
            // `Main.cs:43240`: `int statDefense = Main.player[Main.myPlayer].
            // statDefense` — the accessory/buff-computed value, not a literal.
            let defense = player.map_or(0, |p| p.stat_defense);
            defense_hover_text = chrome::draw_defense_counter(
                r,
                lookups,
                dx,
                dy,
                defense,
                difficulty,
                pulse.disco,
                pulse.global_time,
                0.85,
                mouse_pos,
                ignore_mouse_interface,
            );
        }
        // A08-0139 — `Main.DrawGuideCraftText(73, 331 + num53)` (`Main.cs:42788`)
        // belongs to the classic `Main.InGuideCraftMenu && !NewCraftingUI.Visible`
        // arm (`:42776-42796`), which is drawn after the reforge block below
        // (the guide menu is openable now). The modern panel's own guide branch
        // draws the localized label inside the slot
        // (`ui::crafting::draw_detail_area`).
        // The shop row (`Main.DrawInventory`'s shop block,
        // (`Main.cs:42882-42916`): the 10×4 context-15 slot grid at
        // (73, invBottom=258), scale 0.755 — the same layout the chest
        // panel draws at (`ui::chest`). The ported stock resolves to ≤39
        // dense rows (`Chest.AddItemToShop`'s window) EXCEPT the Tavernkeep
        // (index 21), whose stock is slot-indexed to the C# fixed `num`
        // jumps (air gaps included, `shop::setup_tavernkeep_shop`); a cell
        // past the stock's end draws air.
        // `Main.cs:42882-42916`): the happiness chrome (the Shop label +
        // the DrawSavings pile + the icon + the P0 percent, `:42883-42895`)
        // then the 10×4 context-15 slot grid at (73, invBottom=
        // 258), scale 0.755 — the same layout the chest panel draws at
        // (`ui::chest`). The ported stock resolves to ≤39 rows
        // (`Chest.AddItemToShop`'s window); a cell past the stock's end
        // draws air.
        if let Some((stock, mood, _discount)) = shop {
            // `:42883-42895` — the pile reads the player's four banks
            // (`Player.bank/bank2/bank3/bank4`) + the currency latch.
            let banks: Option<[&[ItemSlot]; 4]> = player
                .map(|p| [&p.banks[0][..], &p.banks[1][..], &p.banks[2][..], &p.banks[3][..]]);
            let savings_state = match banks.as_ref() {
                Some(b) => Some((&mut *chest_panel.coin_slot, b, *custom_currency_for_savings)),
                None => None,
            };
            shop_happiness::draw(r, lookups, mood, pulse, savings_state);
            for i in 0..inventory::SHOP_COLS {
                for j in 0..inventory::SHOP_ROWS {
                    let idx = i + j * inventory::SHOP_COLS;
                    let p = inventory::shop_slot_pos(i, j);
                    // The row's live instance: the kind default with the
                    // sold-in prefix/stack (`ShopEntry`); a cell past the
                    // stock's end draws air.
                    let item = stock.get(idx).map_or(EMPTY_SLOT, |e| ItemSlot {
                        kind: e.item,
                        // c22838 — bounds-checked lookup into the 6196-entry
                        // item table (unknown ids fall back to the empty name).
                        name: crate::itemdata::ITEMS
                            .get(e.item as usize)
                            .map_or("", |d| d.name),
                        count: e.stack,
                        prefix: e.prefix,
                    });
                    slot::draw_slot(
                        r,
                        lookups,
                        &item,
                        p.x,
                        p.y,
                        15,
                        idx as i32,
                        false,
                        inventory::SHOP_SCALE,
                        inventory_back,
                        pulse,
                        None,
                        idx as i32,
                        mouse_item_is_air,
                        mouse_item_is_dye,
                    );
                }
            }
            // W4-f28 — the shop cell hover (`Main.cs:42908-42911`):
            // `ItemSlot.Handle(shop.item, 15, slot)` runs `MouseHover`,
            // which stamps `Main.HoverItem` (context 15 sets `buy = true`,
            // `ItemSlot.cs:3195-3197`). The port's tooltip layer reads the
            // cell here — the same inclusive-edge hit the click path uses
            // (`shop_slot_at_mouse`, clicks.rs:408). A08-0140: the C# gates the
            // whole block on `!PlayerInput.IgnoreMouseInterface`.
            if !ignore_mouse_interface {
                let cell = lookups.ui_back.map_or(52.0, |b| b.width as f32);
                shop_hover = inventory::shop_slot_at(mouse_pos, cell)
                    .and_then(|idx| stock.get(idx))
                    .filter(|e| e.stack > 0);
                // `ItemSlot.MouseHover` (`ItemSlot.cs:3175-3177`) on the hovered
                // shop row: the row's `shopSpecialCurrency` latches
                // `_customCurrencyForSavings` (a Tavernkeep medal row → 0, a plain
                // row → −1). The C#'s shop-grid Handle (`Main.cs:42911`) runs AFTER
                // this frame's DrawSavings (`:42885`), so the stamp lands here — the
                // NEXT frame's pile reads it.
                if let Some(entry) = shop_hover {
                    if entry.item > 0 && entry.stack > 0 {
                        *custom_currency_for_savings = entry.shop_special_currency;
                    }
                }
            }
        }
        // The reforge menu (`Main.DrawInventory`'s inline block,
        // `Main.cs:42650-42774`, W4-g57): the (50, 270) context-5 slot, the
        // `Lang.inter[46]` label + coin breakdown, the (120, 310) hammer
        // button at `Main.reforgeScale` and the empty-slot hint. The C#
        // draws at the literal coordinates — neither rides `Main.mH` (only
        // the equipment column's `num20` does, `Main.cs:42232`) — so the
        // labels align with the click hit boxes
        // (`ui::inventory::reforge_*_hit`).
        if let Some((slot_item, cost, scale, hovered, favorited)) = reforge {
            // `Main.cs:42767-42772`: `ItemSlot.Handle(ref reforgeItem, 5)` over
            // the reforge cell runs `MouseHover`, stamping
            // `_customCurrencyForSavings` with the item's `shopSpecialCurrency`
            // (`ItemSlot.cs:3189`; −1 for a plain item).
            if !ignore_mouse_interface
                && slot_item.kind > 0
                && slot_item.count > 0
                && inventory::reforge_slot_hit(
                    mouse_pos,
                    lookups.ui_back.map_or(52.0, |b| b.width as f32),
                )
            {
                *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
            }
            // W4-d122: `Main.cs:42731` — `ItemSlot.DrawSavings(spriteBatch,
            // num54 + 130, invBottom, horizontal: true)` inside the
            // `reforgeItem.type > 0` block (`:42677`): (50 + 130, 258) =
            // (180, 258), the four banks' coin pile + the "Savings" row.
            if slot_item.kind > 0 {
                if let Some(p) = player {
                    savings::draw_savings(
                        r,
                        lookups,
                        chest_panel.coin_slot,
                        &[&p.banks[0], &p.banks[1], &p.banks[2], &p.banks[3]],
                        180.0,
                        258.0,
                        true,
                        pulse.text,
                        *custom_currency_for_savings,
                    );
                }
            }
            reforge::draw(
                r,
                lookups,
                slot_item,
                cost,
                scale,
                hovered,
                // `pulse.text` is `mouseTextColor / 255`; round back so the
                // byte survives the f32 round trip (254/255×255 = 253.99997).
                (pulse.text * 255.0).round() as u8,
                // `ItemSlot.Draw`'s `color2 = Main.inventoryBack`
                // (`ItemSlot.cs:2127`): the live 180…240 pulse, not a constant.
                inventory_back,
                // A08-0157 — the favorited bit selects the gold frame.
                favorited,
                // a10-s04-2: the live pulse so the context-5 slot's animated
                // icon steps with `Main.Update`'s animation clock.
                pulse,
            );
        }
        // A08-0139 — `Main.DrawInventory`'s `else if (InGuideCraftMenu)` arm
        // (`Main.cs:42776-42797`): with `NewCraftingUI` hidden the classic Guide
        // slot at `(73, 331 + num53)` draws `DrawGuideCraftText` (focused recipe
        // requirements, `explicitNone: true`) and `ItemSlot.Draw(..., context 7)`,
        // and `ItemSlot.Handle(ref guideItem, 7)` raises the item hover. The
        // invalid-state cleanup (`Main.cs:42778-42783`) runs in `clicks.rs`.
        if reforge.is_none() && in_guide_craft_menu && !crafting_open {
            let cell = lookups.ui_back.map_or(52.0, |b| b.width as f32);
            let rect = crafting::classic_guide_slot_rect(screen, cell);
            crafting::draw_classic_guide_text(
                r,
                lookups,
                rect[0],
                rect[1],
                guide_item,
                craft_focus_recipe,
                world.crimson,
                pulse,
            );
            if !ignore_mouse_interface
                && !guide_item.is_air()
                && crafting::classic_guide_slot_hit(screen, lookups, mouse_pos)
            {
                *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                craft_hover_item = Some(*guide_item);
                // `Main.cs:42776-42796`: `ItemSlot.Handle(ref guideItem, 7)`
                // → `MouseHover(inv, 7)`: context 7, default slot 0.
                craft_hover_context = 7;
                craft_name_override = None;
                craft_tooltip_slot = 0;
            }
            slot::draw_slot(
                r,
                lookups,
                guide_item,
                rect[0],
                rect[1],
                7,
                0,
                false,
                inventory::INVENTORY_SCALE,
                inventory_back,
                pulse,
                None,
                0,
                mouse_item_is_air,
                mouse_item_is_dye,
            );
        }
        // `Main.cs:42928`: `ChestUI.Draw` runs after the shop pass — the chest
        // panel draws together with the inventory (`OpenChest` sets
        // `playerInventory`, `Player.cs:33517`, chest.rs:409). The closed arm
        // decays the button state (`ChestUI.cs:99-104`). While a shop is
        // open the shop grid above owns the (73, 258) rect, so the chest
        // grid stands down (the two share `Main.invBottom`; the vanilla
        // never shows both — `Player.cs:33087-33090` closes the shop on a
        // chest open).
        if shop.is_none() {
            // `ChestUI.cs:378-382` draws the open chest's context-3 cells with
            // `ItemSlot.Handle(player[myPlayer].chest, 3, slot)` →
            // `MouseHover` (`ItemSlot.cs:3189`, gated on
            // `!PlayerInput.IgnoreMouseInterface` at `:378`): a non-air chest
            // slot stamps `_customCurrencyForSavings` with its
            // `shopSpecialCurrency` (−1), clearing a latched shop currency,
            // AND raises `Main.HoverItem` (context 3, tooltipSlot = absolute
            // slot) + `hoverItemName` (A08-0142).
            if chest::panel_visible(chest_panel.chest, chest_panel.crafting_open) {
                if let Some(slots) = chest_panel.slots {
                    if let Some((item, idx)) = chest_hover_slot(
                        slots,
                        mouse_pos,
                        *chest_panel.scroll_row,
                        chest_panel.max_items,
                        ignore_mouse_interface,
                    ) {
                        *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                        chest_hover_item = Some((item, idx));
                    }
                }
            }
            // A temporary PanelState of reborrows: `chest_panel` must stay
            // alive for the audio cue in the acc-toggle block below (the
            // union's earlier whole-struct move).
            let panel = chest::PanelState {
                chest: chest_panel.chest,
                origin: chest_panel.origin,
                tile: chest_panel.tile,
                slots: chest_panel.slots,
                crafting_open: chest_panel.crafting_open,
                editing: chest_panel.editing,
                name: chest_panel.name,
                max_items: chest_panel.max_items,
                edit_text: chest_panel.edit_text,
                blinker: &mut *chest_panel.blinker,
                scroll_row: &mut *chest_panel.scroll_row,
                button_scales: &mut *chest_panel.button_scales,
                button_hovered: &mut *chest_panel.button_hovered,
                glow: chest_panel.glow,
                audio: &mut *chest_panel.audio,
                coin_slot: &mut *chest_panel.coin_slot,
            };
            // A08-0309: the chest-rename IME composition + panel anchor ride
            // the same `ChatMonitor::ime_composition` / editor anchor channel
            // as the sign dialog (`ChestUI.cs:163-169`).
            chest::draw(
                r,
                lookups,
                panel,
                pulse,
                mouse_pos,
                &chat_state.ime_composition,
                &mut *sign_ime_anchor,
            );
        }
        // K10-17: the PVP/team icons already drew above, before the inventory
        // grid (C# `DrawPVPIcons` is the first call in `DrawInventory`).
        // `Main.DrawHotbarLockIcon(num, num2, pushSideToolsUp)` (`Main.cs:43612`):
        // `num = num2 = 0` in `DrawInventory` (`:42090-42091`), the push-up gate
        // `totalDrawnIcons >= 10` (`:42128-42129`). W4-g21 batch 5 host 71.
        let push_side_tools_up = chrome::builder_accs_count_to_show(
            info_acc_mech_show_wires,
            ruler_line,
            ruler_grid,
            auto_actuator,
            auto_paint,
            unlocked_biome_torches,
        ) >= 10;
        let hotbar_lock_tick = chrome::draw_hotbar_lock(
            r,
            lookups,
            push_side_tools_up,
            hb_locked,
            mouse_pos,
            hotbar_lock_hover,
            ignore_mouse_interface,
        );
        // F590/c2458 — `DrawHotbarLockIcon`'s hover label: `stateful_tick`
        // above leaves the live hover flag in `*hotbar_lock_hover`, which is
        // the C# `flag` that guards `MouseText(Lang.inter[5/6].Value, 0, 0)`
        // (`Main.cs:43624-43635`).
        hotbar_lock_text = chrome::hotbar_lock_hover_text(*hotbar_lock_hover, hb_locked);
        if hotbar_lock_tick {
            chest_panel.audio.play_menu("Menu_Tick"); // `:43648` → `:3456`
        }
        // A08-0016 — `AchievementAdvisor` (`UI/AchievementAdvisor.cs`):
        // `Main.DrawInventory` draws the next-achievement card right after the
        // hotbar lock (`Main.cs:42135-42140`, the large card above the coins
        // under `CanDrawAboveCoins`) or inside the accessory column (`:42505-
        // 42508`, the small card on narrow screens / Steam Deck). `active_card`
        // resolves both seats and the card-availability/world gates.
        if let Some(active) = achievement_advisor::active_card(
            screen,
            m_h,
            equip_page,
            inventory::ExtraAccessoryShow::of(player),
            player.is_some_and(|p| p.dead),
            achievement_mgr,
            world.crimson,
            world.seeds.bits() != 0,
            ingame_options::steam_deck_used(),
        ) {
            let advisor_card_hovered = achievement_advisor::draw_card(
                r,
                lookups,
                &active.card,
                active.pos,
                active.scale,
                mouse_pos,
                ignore_mouse_interface,
            );
            if advisor_card_hovered {
                advisor_hover = Some(active.card.name);
            }
            // `AchievementAdvisor.cs:75` → `Main.DoStatefulTickSound(ref
            // Main.achievementAdvisorMouseOver, hovered)` (`Main.cs:3449-3459`).
            if *achievement_advisor_mouse_over != advisor_card_hovered {
                *achievement_advisor_mouse_over = advisor_card_hovered;
                if advisor_card_hovered {
                    chest_panel.audio.play_menu("Menu_Tick");
                }
            }
        }
        // `Main.DrawBuilderAccToggles`' block-replacement + torch-biome icons
        // (`Main.cs:48665`): the shared `toggleAccMouseOver` int latch
        // (`DoStatefulTickSound(ref int, state)`, `:3461-3471`) lives in
        // `builder_toggles::draw_builder_acc_toggles_with_latch` (F539 c2424,
        // `app/frame/draw.rs`); draw_hud only paints the two side icons.
        let _ = chrome::draw_block_replace_icon(
            r,
            lookups,
            push_side_tools_up,
            tile_replacement_enabled,
            mouse_pos,
            ignore_mouse_interface,
        );
        if unlocked_biome_torches {
            let _ = chrome::draw_torch_biome_icon(
                r,
                lookups,
                push_side_tools_up,
                using_biome_torches,
                mouse_pos,
                ignore_mouse_interface,
            );
        }
        // `Main.DrawInventory`'s map-style icon row (`Main.cs:42141-42212`),
        // after `DrawHotbarLockIcon` (`:42132`) and before the crafting panel
        // (`:42800`). The row is gated on `Main.mapEnabled` (`:42142`).
        if chrome::draw_map_style_icons(
            r,
            lookups,
            screen,
            map_style,
            mouse_pos,
            map_enabled,
            ignore_mouse_interface,
        ) {
            // `Main.DoStatefulTickSound(ref Main.mapStyleMouseOver, state)`
            // (`Main.cs:42212`): the 12 cue on the icon enter edge.
            chest_panel.audio.play_menu("Menu_Tick");
        }
        // `Main.cs:42800-42803`: with `NewCraftingUI.Visible` the crafting panel is
        // drawn after `Main.DrawInventory`'s own passes. `in_guide_craft_menu` is
        // the `Main.InGuideCraftMenu` twin (`Main.cs:1941`, set by
        // `NPCChatText_GuideReverseCrafting` `:41104`), and a fresh character has
        // neither expert mode nor the creative inventory unblocked.
        if crafting_open {
            // `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:596-617`): the
            // persistent `_filteredRecipes` list carries the FitsFilter
            // survivors (tab + search + station filter at creation); the search
            // pass is a no-op for a stable query and keeps the draw/witness seam.
            let search = crafting::search_text();
            let craft_shown_filtered =
                craft_search_cached(craft_shown, &search, &base_tooltip_ctx);
            crafting::draw(
                r,
                lookups,
                screen,
                mouse_pos,
                craft_raw,
                craft_shown_filtered.as_slice(),
                craft_owned,
                in_guide_craft_menu,
                guide_item,
                world.crimson,
                // `NewCraftingUI.cs:486-489`: difficulty 3 + `!Blocked`. The
                // Journey tuple is `Some` only while `CreativeUI.Draw`'s gate
                // passes (`frame/draw.rs`'s `journey::blocked`), i.e. exactly
                // the unblocked Journey player.
                journey.is_some(),
                craft_filter_flags,
                pulse,
                craft_selected,
                inventory_back,
                craft_scroll,
                craft_scroll_hover,
                craft_from_nearby_chests,
                craft_filter,
                ignore_mouse_interface,
            );
            // The hovered filter tab's label — `ShowButtonName`
            // (`UICreativeItemsInfiniteFilteringOptions.cs:125-132`):
            // `MouseTextNoOverride(Language.GetTextValue(GetDisplayNameKey()))`.
            // It runs on the tab's `OnUpdate`, before the recipe tooltip below,
            // and the two can never overlap (a tab is outside the grid).
            // c2533: recorded here and drawn after the layer-40 interact icon
            // (the C# `DrawPendingMouseText` pass, `Main.cs:46103`).
            if let Some(i) = (!ignore_mouse_interface)
                .then(|| crafting::filter_hit(screen, mouse_pos))
                .flatten()
            {
                craft_filter_text = Some(crate::lang::text(
                    crate::craft_filter::FILTERS[i].display_name_key(),
                ));
            }
            // Hovering a recipe shows the crafted item's tooltip
            // (`Main.HoverOverCraftingItemButton`, `Main.cs:43380`). The C#
            // only stamps `HoverItem` + `MouseHover(22)` (`:43380-43388`); the
            // drawn tooltip is the pending mouse text (`:46103`), so feed the
            // hover item into the shared tooltip pass below instead of drawing
            // it inline ahead of layers 38/40.
            let craft_hovered = crafting::hit_test_with_ignore_for(
                screen,
                lookups,
                mouse_pos,
                craft_shown_filtered.as_slice(),
                craft_scroll,
                craft_filter,
                ignore_mouse_interface,
                in_guide_craft_menu,
            );
            if let Some(idx) = craft_hovered {
                let (kind, count) = crate::craft::RECIPES[idx].create;
                // `Main.HoverOverCraftingItemButton` → `ItemSlot.MouseHover(22)`
                // (`Main.cs:43387-43388`, `ItemSlot.cs:3189`): the crafted item
                // is plain, so its `shopSpecialCurrency` (−1) clears a latched
                // shop currency.
                *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                craft_hover_item = Some(crate::item::ItemSlot {
                    kind,
                    name: crate::registry::name(kind),
                    count,
                    prefix: 0,
                });
                // A08-0349 — `NewCraftingUI.ItemGrid.DrawSlot` (`:56-75`)
                // calls `HandleCraftSlot(entry, 41)`: the available selected
                // recipe takes `HoverOverCraftingItemButton` (context 22,
                // `Main.cs:43388-43392`, slot 0), anything else
                // `ItemSlot.MouseHover(createItem, 41)` (context 41, default
                // slot 0; `NewCraftingUI.cs:506-522`). The `focusRecipe !=
                // recipeIndex` tooltipSlot=1 arm is unreachable — the only
                // caller passes `Main.focusRecipe`.
                craft_hover_context = craft_hover_context_for(
                    craft_raw.contains(&idx),
                    craft_selected,
                    idx,
                    41,
                );
                craft_tooltip_slot = 0;
            }
            // `NewCraftingUI.DrawChildren` (`:448-481`) runs AFTER the grid
            // (`base.DrawChildren`): `recipeEntry = _hoveredEntry ??
            // SelectedEntry` picks the detail area's recipe and the material
            // row (`DrawRecipeSlot(..., 43, ...)`) runs
            // `ItemSlot.HoverOverrideClick(item, 43)` +
            // `CraftingUI.SetRecipeMaterialDisplayName(recipe, item)`
            // (`:477-481`, `CraftingUI.cs:430-444`). Its `HoverItem` +
            // context 22 (`MouseHover(item, 22)`) overwrite any grid-cell
            // hover from the base pass (c22308/c22312/c22313/c22314).
            let craft_detail =
                crafting::layout_with_guide(screen, 0.0, journey.is_some(), in_guide_craft_menu)
                    .detail;
            let craft_detail_entry = crafting::detail_recipe_entry(
                craft_hovered.map(|idx| {
                    let mut entry = crafting_grid::RecipeEntry::new(idx);
                    entry.available_index =
                        crafting_grid::available_position(craft_raw, idx);
                    entry
                }),
                craft_selected,
                craft_raw,
            );
            if let Some(entry) = craft_detail_entry {
                if let Some((_j, req, _name)) =
                    crafting::material_hover(craft_detail, entry.index, mouse_pos)
                {
                    // `NewCraftingUI.DrawChildren` (`:477-481`) runs
                    // `ItemSlot.HoverOverrideClick(item, 43)` → `MouseHover`
                    // (`ItemSlot.cs:3189`): the material is plain → −1.
                    *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                    craft_hover_item = Some(crate::item::ItemSlot {
                        kind: req.item,
                        name: "",
                        count: req.stack,
                        prefix: 0,
                    });
                    craft_name_override = crafting::recipe_process_groups_for_text(
                        &crate::craft::RECIPES[entry.index],
                        req.item,
                    );
                    // `MouseHover(item, 22)` stamps `tooltipSlot = 0`
                    // (`ItemSlot.cs:3197`).
                    craft_tooltip_slot = 0;
                }
            }
            // A08-0006 — the Guide slot's `ItemSlot.Handle(ref guideItem, 7)`
            // runs `MouseHover(item, 7)` (`NewCraftingUI.cs:441-446`,
            // `ItemSlot.cs:3187-3197`): a non-air guide item under the pointer
            // stamps `HoverItem` with context 7 and `tooltipSlot = 0`.
            if in_guide_craft_menu
                && !guide_item.is_air()
                && crafting::guide_slot_hit(screen, lookups, mouse_pos, true)
            {
                *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                craft_hover_item = Some(*guide_item);
                craft_hover_context = 7;
                craft_name_override = None;
                craft_tooltip_slot = 0;
            }
            // A08-0143 — `NewCraftingUI.cs:460-463, 503-527`: the detail-area
            // product slot (`DrawRecipeSlot(recipe.createItem, 42, ...)`) runs
            // `HandleCraftSlot(recipeEntry, 42)` on hover. An available selected
            // recipe goes through `Main.HoverOverCraftingItemButton` (context 22,
            // tooltipSlot 0, `Main.cs:43380-43392`); anything else takes
            // `ItemSlot.MouseHover(recipe.createItem, 42)` (context 42, slot 0).
            // Either way the crafted item becomes `Main.HoverItem`.
            let over_craft_slot = crafting::detail_slot_hit(screen, lookups, mouse_pos);
            if over_craft_slot {
                if let Some(e) = craft_detail_entry {
                    let (kind, count) = crate::craft::RECIPES[e.index].create;
                    *custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
                    craft_hover_item = Some(crate::item::ItemSlot {
                        kind,
                        name: crate::registry::name(kind),
                        count,
                        prefix: 0,
                    });
                    craft_hover_context = craft_detail_hover_context(&e, craft_selected);
                    craft_name_override = None;
                    craft_tooltip_slot = 0;
                }
            }
            // c22307 — `HandleCraftSlot` (`NewCraftingUI.cs:528-531`): when
            // the hovered UNAVAILABLE entry is the grid cell (context 41) or
            // the detail craft slot (context 42), `_missingRequirementsTooltipText
            // = GetReasonForRecipeNotAvailable(recipe)` (`:534-543`), which
            // `AddTooltipLines` appends as the tooltip's last pink row.
            if let Some(env) = craft_env {
                craft_missing_reason = if over_craft_slot {
                    craft_detail_entry.filter(|e| !e.available()).map(|e| {
                        let recipe = &crate::craft::RECIPES[e.index];
                        crate::craft::reason_not_available(
                            recipe,
                            &env.adj,
                            &env.zones,
                            &env.gates,
                            env.crimson,
                        )
                    })
                } else if let Some(idx) = craft_hovered {
                    (!craft_raw.contains(&idx)).then(|| {
                        let recipe = &crate::craft::RECIPES[idx];
                        crate::craft::reason_not_available(
                            recipe,
                            &env.adj,
                            &env.zones,
                            &env.gates,
                            env.crimson,
                        )
                    })
                } else {
                    None
                };
            }
        } else if reforge.is_none()
            && !journey.is_some_and(|(menu, _, _, _, _, _)| menu.enabled)
            && !tile_entity_anchor_in_use
        {
            // `Main.DrawInventory`'s `else` arm (`Main.cs:42804-42830`): with
            // `NewCraftingUI.Visible` false the pips CraftToggle and the
            // nearby-chests toggle draw at `(94, 450 + num50)` / 40 px below
            // (`num50 = (screenHeight - 600) / 2`, `(screenHeight - 508) / 2`
            // below 700 px). The C# gates the whole arm on `!InReforgeMenu &&
            // !tileEntityAnchor.InUse && !flag9` (`:42804`) — `flag9` is the
            // enabled, unblocked Journey powers menu. This is the closed
            // panel's open path (K2-8 review): the left press re-enters it.
            crafting::draw_inventory_toggles(
                r,
                lookups,
                screen,
                mouse_pos,
                pulse,
                craft_from_nearby_chests,
                ignore_mouse_interface,
                in_guide_craft_menu,
            );
        }
    } else if !options_window_open {
        // `GUIHotbarDrawInner` (`Main.cs:44731-44798`): the closed hotbar is a row
        // of context-13 `ItemSlot.Draw` calls at the per-slot `hotbarScale`, the x
        // advancing by `(int)(InventoryBack.Width() * scale) + 4` from x=20 and the
        // row `y` compensating with `(int)(20 + 22 * (1 - scale))`. The scale lerp
        // itself runs in `app::frame` (`Main.cs:44749-44757`); `draw_slot` derives
        // the `(255,255,255,(int)(75+150*scale))` tint (`Main.cs:44760`) and the
        // context-13 background (`ItemSlot.cs:2232-2242`).
        // W4-c46 final — the ghost early-return (`Main.cs:44733`:
        // `playerInventory || LocalPlayer.ghost || spectating >= 0`): the
        // hardcore ghost draws NO hotbar row and NO selected-item name (the
        // name draw sits inside the same function). `spectating` has no port
        // field; the open-inventory arm is the outer `if`.
        if !player.is_some_and(|p| p.ghost) {
            // F353/c2592 — `ItemSlot.DrawItemIcon`'s 5667/6174 notification
            // gate (`ItemSlot.cs:2955-2961`): `Main.LocalPlayer.
            // ownedProjectileCounts[1098] > 0 || [1123] > 0`.
            let owns_notify_projectile = player.is_some_and(|p| {
                closed_hotbar_notify_projectile(&p.owned_projectile_counts)
            });
            // Selected item name, centred on x=236 at y=0 like the original
            // `GUIHotbarDrawInner` (`Main.cs:44737-44743`): `text` defaults to
            // `Lang.inter[37]` ("Items"); a non-air item replaces it with its
            // `AffixName()` (`Item.cs:338` — `Name` is non-empty for id > 0).
            // The C# draws the name BEFORE the slot loop, so the selected
            // slot's background paints over the text's lower edge
            // (`a11-mod-03-7`). It indexes `inventory[selectedItem]` with the
            // RAW selected slot (it is not clamped to the ten hotbar cells).
            // K10-30. A08-0144 — while the cursor stack owns `selectedItem`
            // (= 58), `inventory[58]` is `Main.mouseItem.Clone()`
            // (`Player.cs:5125`), so the label reads `mouse_item`.
            let cursor_selected = player.is_some_and(|p| p.selected_slot == 58);
            let label = closed_hotbar_selected_label(
                inventory,
                selected,
                mouse_item,
                cursor_selected,
            );
            let tw = text::hud_text_width(r, lookups, &label, 1.0);
            let t = pulse.text;
            text::hud_text(r, lookups, 236.0 - tw * 0.5, 0.0, 1.0, [t, t, t, t], &label);
            // `Player.potionDelayTime`/`manaPotionDelayTime` are per-frame
            // player state; `PotionDelayTimes::rebuild` depends only on
            // `p.p_stone`, so build the `PotionDelays` once for both hotbar
            // draw calls (instead of once per slot).
            let potion_delays = player.map_or_else(slot::PotionDelays::default, |p| {
                slot::PotionDelays {
                    delay: p.potion_delay,
                    time: crate::potions::PotionDelayTimes::rebuild(p.p_stone).potion,
                    mana: p.mana_potion_delay,
                }
            });
            let mut x = 20.0;
            for i in 0..HOTBAR {
                // A08-0350 — `GUIHotbarDrawInner` uses `hotbarScale[i]`
                // unclamped (`Main.cs:44754-44785`): the f32 decay sticks at
                // 0.74999994 (`(double)scale > 0.75` is false), so the row
                // advance is (int)(52 * 0.74999994) + 4 = 42, not 43.
                let scale = hotbar_scales[i];
                let (y, advance, _) = slot::closed_hotbar_metrics(scale);
                // K1-12: the `num22` remaining ammo / placeable count over the
                // whole inventory (`ItemSlot.cs:2612-2696`).
                let hotbar_count = slot::hotbar_ammo_count_with_mouse(
                    inventory[i].kind,
                    inventory,
                    &equip.coins,
                    &equip.ammo,
                    Some(mouse_item),
                );
                slot::draw_closed_hotbar_slot_notify(
                    r,
                    lookups,
                    &inventory[i],
                    x,
                    y,
                    13,
                    i as i32,
                    // `slot == selectedItem && !HasActiveOverride`
                    // (`ItemSlot.cs:2122`).
                    i == selected && !selected_override,
                    scale,
                    [1.0; 4],
                    pulse,
                    None,
                    i as i32,
                    mouse_item_is_air,
                    mouse_item_is_dye,
                    hotbar_count,
                    potion_delays,
                    hotbar,
                    owns_notify_projectile,
                );
                x += advance;
            }
            // `if ((selectedItemState.HasActiveOverride || selectedItem >= 10)
            // && selectedItem != 58 && !HeldItem.IsAir)` (`Main.cs:44787-44797`):
            // the overridden / inventory-selected item also gets a context-36
            // cell immediately after the row. Context 36 is the C#'s
            // `flag = true; context = 13;` alias (`ItemSlot.cs:2117-2120`), so
            // it draws like the selected hotbar slot at scale 1.
            // A08-0144 — while the cursor stack owns the live slot the C#
            // `selectedItem == 58` (`player.selected_slot == 58` in the port)
            // takes the `!= 58` early-out: no extra cell for the underlying slot.
            let held = &inventory[selected];
            if (selected_override || selected >= HOTBAR)
                && !cursor_selected
                && selected != 58
                && !held.is_air()
            {
                let hotbar_count = slot::hotbar_ammo_count_with_mouse(
                    held.kind,
                    inventory,
                    &equip.coins,
                    &equip.ammo,
                    Some(mouse_item),
                );
                slot::draw_closed_hotbar_slot_notify(
                    r,
                    lookups,
                    held,
                    x,
                    20.0,
                    13,
                    selected as i32,
                    true,
                    1.0,
                    [1.0; 4],
                    pulse,
                    None,
                    selected as i32,
                    mouse_item_is_air,
                    mouse_item_is_dye,
                    hotbar_count,
                    potion_delays,
                    hotbar,
                    owns_notify_projectile,
                );
            }
        }
    }
    // c22861 — `Main.cs:42798`: `Main.CreativeMenu.Draw` runs at `DrawInventory`'s
    // tail (layer 27, BEFORE `DrawSettingButton` layer 29, chat layer 34 and
    // death layer 35). The crafting panel never coexists — opening the powers
    // menu closes crafting (`CreativeUI.cs:206`). `DrawInventory` only runs
    // while `playerInventory` (`Main.cs:46869-46878`), and the layer-11 options
    // stop returns before layer 27 (`:47393-47403`), so the Journey panel and
    // Creative toggle draw only under `journey_draw_visible` (c2534).
    let mut journey_hover: Option<journey::Hover> = None;
    if journey_draw_visible(inventory_open, options_window_open) {
        if let Some((jm, tracker, powers, (wind_current, wind_target, cloud_alpha, max_raining), (net_mode, counts_as_host), ignore_mouse_interface)) = journey {
            // c22664: the live `TooltipWorld` the duplication search scans
            // (`ItemFilters.BySearch.FitsFilter` → `GetLinesInfo`).
            let journey_world = tooltip_lines2::TooltipWorld {
                npc_shop: shop.is_some(),
                ..tooltip_world
            };
            journey_hover = Some(journey::draw(
                r,
                lookups,
                screen,
                mouse_pos,
                jm,
                tracker,
                powers,
                inventory_open,
                pulse,
                wind_current,
                wind_target,
                cloud_alpha,
                max_raining,
                player,
                net_mode,
                counts_as_host,
                &journey_world,
                ignore_mouse_interface,
            ));
        }
    }
    // `Main.DrawSettingButton` (`Main.cs:46767`): layer 29 of
    // `SetupDrawInterfaceLayers` (`Main.cs:46013-46017`), AFTER the inventory
    // layer 27 (the port's inventory block also holds the closed-hotbar
    // layer-30 arm, so the call sits after the whole block) — the button
    // paints over the equipment columns it is pushed into on a short screen
    // (`RefreshSettingsButtonStatus`, `:46730-46746`), not under them.
    // `IngameOptions.Draw` is layer 11 and returns `false`
    // (`Main.cs:47393-47403`), so with the window open the layer never draws
    // and `IngameOptions.Open` has already cleared `Main.playerInventory`.
    // The C#'s gate includes the death screen (`:46753`: `... || dead`).
    if let Some((_settings, options)) = ingame_options {
        let dead = player.is_some_and(|p| p.dead);
        if (inventory_open || dead) && !options.open {
            ingame_options::draw_settings_button(
                r,
                lookups,
                &options.button_layout,
                options.button_scale,
            );
        }
    }
    // A07-0167 / `Main.cs:46028-46032`, `:46702-46705`: layer 31
    // (`DrawInterface_31_BuilderAccToggles` → `DrawBuilderAccToggles(10, 77)`)
    // sits between the hotbar (30) and the radial hotbars (32) / mouse text
    // (33) / chat (34). The caller produces the column's quads before this
    // call (it owns the `&mut Player` click write and the `Menu_Tick` cue) and
    // hands them over so they composite at this seam — over the inventory /
    // hotbar / settings button (27/29/30), under the mouse text / chat / death
    // screen / cursor / carried item. Layer 11 (`options_window_open`) returns
    // false before layer 31 and the bestiary/fancy-stopped frames never reach
    // this point, so the column stays hidden with the surrounding layers.
    if !options_window_open {
        r.ui.extend(builder_acc_quads);
    }
    // `Main.DrawInterface`'s chat tail (`Main.cs:46561-46700`): layer 34, after
    // the inventory (27) and hotbar (30), so the open panels paint under it;
    // layer 11 (options) returns false before it. K10-13.
    if !options_window_open {
        // The HUD batch already carries `Main.UIScale` in the renderer, so
        // the chat coordinates are logical (`1.0`); the fullscreen-map tail
        // passes the applied scale itself.
        draw_chat(
            r,
            lookups,
            screen,
            chat_state,
            &mut *chest_panel.blinker,
            1.0,
            pulse,
            glyph_style,
        );
    }
    // `Main.DrawInterface_35_YouDied` (`Main.cs:46488-46559`): layer 35,
    // after the chat (34) and before the layer-36 cursor. K10-12. Layer 35 is
    // after the layer-11 options stop, so the window skips it.
    if !options_window_open {
        if let Some(d) = death {
            draw_death_screen(
                r,
                lookups,
                screen,
                d.death_text,
                d.lost_coins,
                d.lost_coin_string,
                d.respawn_timer,
                d.skip_frames,
                d.immune_alpha,
                d.spectating,
            );
        }
    }
    // `IngameOptions.Draw` (`:103-1441`) is layer 11 (`Main.cs:47393-47403`):
    // while the window is up that layer returns `false`, so the interface layers
    // after it (resources 25, inventory 27, Settings button 29, hotbar 30) are
    // skipped — the panel is not drawn "over" a live HUD. `IngameOptions.Open`
    // also clears `Main.playerInventory` (`IngameOptions.cs:60`).
    if let Some((_settings, options)) = ingame_options {
        if options.open {
            ingame_options::draw_options(r, lookups, _settings, options, screen, mouse_pos);
            // A08-0136 — `IngameOptions.Draw`'s tail (`IngameOptions.cs:1458-1465`):
            // `Main.instance.GUIBarsDraw()` runs after the panel and before
            // `DrawMouseOver` / the cursor. Layer 25 never runs under the
            // layer-11 stop, so the bars + breath are drawn here with
            // `ingameOptionsWindow = true` (breath re-anchored to
            // `(screenWidth/2, screenHeight/2 + 236)`, `Main.cs:44577-44579`;
            // buffs stay gated off by `!ingameOptionsWindow`, `:44325`).
            resources::draw(
                r,
                lookups,
                screen,
                player,
                camera,
                zoom,
                pulse,
                inventory_open,
                true,
                in_fancy_ui,
                resource_set,
            );
        }
    }
    // K10-3: the selected-item name (`Main.DrawInterface_30_Hotbar` layer 30)
    // is drawn ONCE, in the closed-hotbar arm above
    // (`GUIHotbarDrawInner`, `Main.cs:44742-44743`). The duplicate
    // unconditional block that used to sit here is gone.
    //
    // K10-2: the cursor is interface layer 36 (`Main.cs:46055`), BEFORE the
    // carried mouse item at layer 38 (`:46359`) and the layer-40 interact
    // icon — so the hand never paints over the item it carries. The old
    // cursor block at the HUD tail (after 38/40) is moved here.
    // A08-0351 — `IngameOptions.Draw`'s tail (`IngameOptions.cs:1465`) draws
    // `Main.DrawCursor(Main.DrawThickCursor())` with the default `smart = false`
    // (`Main.cs:49320`, `:49402`): while the options window is up the cursor
    // is the plain thick one even when `SmartCursorIsUsed` is set.
    if !suppress_cursor {
        if !cursor::draw_override(r, lookups, cursor_state, mouse_pos, cursor_override) {
            cursor::draw_thick_cursor_smart(
                r,
                lookups,
                cursor_state,
                mouse_pos,
                rainbow_cursor,
                pulse.global_time,
                mouse_border_color,
                smart_cursor && !options_window_open,
            );
        }
    }

    // `Main.mouseItem`: `DrawInterface_38_MouseCarriedObject` (`Main.cs:46347-46361`)
    // draws it through `ItemSlot.Draw` at context 21 — no background
    // (`ItemSlot.cs:2236-2240`) — at `(Main.mouseX, Main.mouseY)` with
    // `inventoryScale = Main.cursorScale`, so the icon centres on
    // `position + InventoryBack.Size() / 2 * cursorScale` and keeps the 32 px clamp.
    // (The vanilla `DoGlowingMouseItemDraw` shader pass is not ported.)
    // Layer 38 sits after the layer-11 options stop (`IngameOptions.Draw`
    // redraws only the settings button / bars / mouse-over / cursor), so the
    // window skips the carried object.
    // `Main.cs:46349-46360`: `Item inv = MouseDisplayItem; if (!inv.IsAir)`
    // → `ItemSlot.Draw(spriteBatch, ref inv, 21, ...)`. A08-0145 — the drawn
    // item is MouseDisplayItem (FakeCursorItem.Item over mouseItem), not the
    // raw mouseItem; its `mouseText = true` claim below likewise reads
    // `!mouse_display_air`.
    if !options_window_open {
        if !mouse_display_air {
            let display_item = mouse_display_item_slot(mouse_item, fake_cursor);
            slot::draw_slot(
                r,
                lookups,
                &display_item,
                mouse_pos.x,
                mouse_pos.y,
                21,
                0,
                false,
                pulse.cursor_scale,
                [1.0; 4],
                pulse,
                None,
                0,
                mouse_item_is_air,
                mouse_item_is_dye,
            );
        } else if mouse_npc.carried() {
            // `DrawInterface_38_MouseCarriedObject`'s else arm
            // (`Main.cs:46363-46388`): the carried housing head at cursorScale.
            let (_, head) = housing::carried_head(mouse_npc, npcs);
            if let Some(head) = head {
                housing::draw_carried(
                    r,
                    lookups,
                    head,
                    [mouse_pos.x, mouse_pos.y],
                    pulse.cursor_scale,
                );
            }
        }
    }

    // Boss bar: moved to `DrawInterface_15` in `app/frame/draw.rs` (before the
    // minimap layer). The `boss` parameter stays for the caller's layer-15 pass.
    let _ = boss;

    // `Main.DrawPendingMouseText()` → `Main.MouseText` (`Main.cs:20418`, `20447`):
    // the hovered slot's item tooltip, drawn over the interface just before the
    // cursor. With the inventory open the hover comes from the panel layout
    // (`inventory::draw`); closed, only the hotbar row is hoverable.
    // `Main.cs:43810-43821` / `:43855-43861`: the PVP/team hover sets
    // `player.mouseInterface = true` on every cell hit (suppressing the slot
    // tooltip under the pointer), but the `MouseTextHackZoom` label draws only
    // while `Main.teamCooldown == 0` — during the cooldown the cells block the
    // pointer yet show no text (F1). The C# icon pass runs inside
    // `DrawInventory` (before `DrawPendingMouseText`), so its text is the one on
    // screen for those cells.
    let pvp_cell = if inventory_open && !ignore_mouse_interface {
        chrome::pvp_hit(
            screen,
            equip_page,
            m_h,
            pvp,
            mouse_pos,
            chrome::pvp_team_cell(lookups),
        )
    } else {
        None
    };
    let pvp_interface = pvp_cell.is_some();
    let pvp_hover_text = pvp_cell.and_then(|hit| {
        (pvp.team_cooldown == 0).then(|| match hit {
            chrome::PvpHit::PvpToggle => crate::lang::text(chrome::pvp_hover_key(pvp.hostile)),
            chrome::PvpHit::Team(i) => crate::lang::text(&chrome::team_hover_key(i, pvp.team)),
        })
    });
    // `Main.cs:43199-43201`: the housing label draws only while the cursor
    // carries no item (`mouseItem.type == 0`, not `IsAir`). Gate the source so
    // the draw and the `earlier_text` / `mouse_text_drawn` bookkeeping agree.
    let housing_hover_text: Option<String> = if mouse_item.kind == 0 {
        open_housing.and_then(|(head, npc)| housing::label(head, npc, npcs))
    } else {
        None
    };
    // The reforge button's hover name (`Main.cs:42745`: `Main.hoverItemName
    // = Lang.inter[19].Value`, W4-g57) — printed through the same
    // pending-mouse-text layer, below the slot tooltip like the PVP rows.
    let reforge_hover_text: Option<String> = if ignore_mouse_interface {
        // `Main.cs:42735`: `num64` carries `!PlayerInput.IgnoreMouseInterface`.
        None
    } else {
        reforge.and_then(|(slot_item, _, _, _, _)| {
            reforge::button_hover_name(slot_item, mouse_pos)
        })
    };
    // `MouseTextInner`'s carried-head gate (`Main.cs:20478`:
    // `mouseNPCType > -1` returns) + `DrawInterface_38`'s
    // `Main.mouseText = false` (`:46388`): no hover text while a housing
    // head rides the cursor.
    // W4-f28 — the shop grid's hover wins over the inventory panels under
    // it: the C# runs `ItemSlot.Handle(shop.item, 15, slot)` AFTER the grid
    // passes (`Main.cs:42911`), so its `MouseHover` stamp is the last
    // `Main.HoverItem` write. The shop cell's instance is the stock row
    // (the kind default + the sold-in prefix/stack).
    let shop_hover_slot = shop_hover.map(|e| ItemSlot {
        kind: e.item,
        // c22838 — bounds-checked lookup (`ITEMS` has 6196 rows).
        name: crate::itemdata::ITEMS
            .get(e.item as usize)
            .map_or("", |d| d.name),
        count: e.stack,
        prefix: e.prefix,
    });
    // `GUIHotbarDrawInner`'s closed-hotbar hover (`Main.cs:44762-44779`): the
    // hit test stamps only `hoverItemName` / `rare` — it never calls
    // `ItemSlot.MouseHover`, so the closed hotbar shows a single name line and
    // NOT the item tooltip (the layer-33 `MouseText(hoverItemName, rare, 0)`,
    // `Main.cs:46583-46594`, with `Main.HoverItem` cleared every frame by
    // `ClearHoverItem`). The ghost early-return (`:44733`) skips the row, so
    // its slots are not hoverable either; the SAME early-return gates the
    // whole function on `playerInventory` (`:44733`: `if (playerInventory ||
    // LocalPlayer.ghost || LocalPlayer.spectating >= 0) return;`), so with the
    // inventory open the closed hotbar must not be hoverable at all (c2535).
    // `:44762` also refuses the hit while the hotbar is locked, the player
    // channels or the torch control is held (`a11-mod-03-6`), and while
    // `PlayerInput.IgnoreMouseInterface` (`UsingOrReusingItem && !paused`,
    // `PlayerInput.cs:406-421`) is set.
    // c22860 — the layer-11 options stop (`Main.cs:47393-47403`) returns
    // `false`, skipping layer 30 (`GUIHotbarDrawInner`), so with the options
    // window open the hidden hotbar is neither drawn nor hoverable.
    let closed_hotbar_hover: Option<usize> = if inventory_open
        || options_window_open
        || player.is_some_and(|p| p.ghost)
        || hb_locked
        || player.is_some_and(|p| p.channel || p.control_torch)
        || ignore_mouse_interface
    {
        None
    } else {
        tooltip::hovered_slot(mouse_pos, hotbar_scales, inventory)
    };
    // `ItemSlot.MouseHover` (`ItemSlot.cs:3182-3198`): a hovered AIR
    // armour/vanity/accessory/dye cell (`canLoadoutShareAt` contexts 8-12)
    // takes the shared loadout item (`GetSharedLoadoutItem` →
    // `Player.GetEffectiveArmor`/`GetEffectiveDye`) before the name/tooltip,
    // so the shared item's tooltip and `UI.ItemLoadoutSharedFrom` row render
    // instead of the `Lang.inter` air label.
    let shared_hover: Option<(ItemSlot, Option<usize>)> = if inventory_open {
        open_hover.and_then(|h| {
            let p = player?;
            match h {
                inventory::HoverRef::Armor(i) => {
                    if equip.armor.get(i).is_some_and(slot_non_empty) {
                        return None;
                    }
                    let (item, from) = p.get_effective_armor(i);
                    from.map(|f| (item, Some(f)))
                }
                inventory::HoverRef::Dye(i) => {
                    if equip.dye.get(i).is_some_and(slot_non_empty) {
                        return None;
                    }
                    let (item, from) = p.get_effective_dye(i);
                    from.map(|f| (item, Some(f)))
                }
                _ => None,
            }
        })
    } else {
        None
    };
    // c22868 — `DrawInterface_Resources_Buffs`' buff hover (`Main.cs:42434-42454`,
    // `:44369-44390`) queues `MouseTextHackZoom` for a live buff (`b > 0`), so it
    // claims the hover text: world drop/NPC hover and the sign preview must stay
    // off (`Main.cs:44017`'s `if (!mouseText)`). A08-0137 — the closed-inventory
    // HUD row (`hud_buff_hover`) is the same `noOverride: true` claim.
    let buff_hover_slot = open_buff_hover
        .filter(|_| inventory_open)
        .or(hud_buff_hover)
        .filter(|&slot| {
            player.is_some_and(|p| {
                p.buffs
                    .buff_type
                    .get(slot)
                    .is_some_and(|&b| b > 0)
            })
        });
    let buff_hover_drawn =
        mouse_display_air && !mouse_npc.carried() && buff_hover_slot.is_some();
    let hover_item: Option<(i32, &ItemSlot)> = if !mouse_display_air {
        // A08-0145 — `Main.cs:46583` — the layer-33 name gate is
        // `hoverItemName != "" && MouseDisplayItem.IsAir`; a carried
        // MouseDisplayItem (mouse item or FakeCursorItem) suppresses every
        // inventory/housing/pvp/loadout hover label (`a11-mod-03-2`).
        None
    } else if mouse_npc.carried() {
        None
    } else if let Some(slot) = buff_hover_slot {
        // `Main.cs:42434-42454` (`DrawInterface_Resources_Buffs`' tail,
        // `:44369-44390`): the HUD row / misc page's hovered buff prints its name
        // + description through `MouseTextHackZoom`; the Monster Banner (147)
        // flips `Main.bannerMouseOver` on so the tooltip appends every owned
        // banner's NPC name (`:21360-21388`). A name line, not an item tooltip.
        if let Some(p) = player {
            let b = p.buffs.buff_type[slot];
            if b > 0 {
                let name = crate::lang::buff_name(b);
                let tooltip = resources::buff_tooltip(p, b);
                // `:42445-42447`: the melee buffs use rarity -10 (the green
                // `MouseText` colour); everything else rarity 0.
                let rarity = if crate::buffs::is_melee_buff(b) { -10 } else { 0 };
                let banner_names = if b == 147 {
                    resources::banner_hover_names(npc_banner_buff)
                } else {
                    Vec::new()
                };
                resources::draw_buff_hover(
                    r,
                    lookups,
                    mouse_pos,
                    &name,
                    &tooltip,
                    rarity,
                    screen,
                    pulse,
                    banner_names,
                );
            }
        }
        None
    } else if pvp_interface
        || housing_hover_text.is_some()
        || loadout_hover_text.is_some()
        || defense_hover_text.is_some()
    {
        None
    } else if journey_hover.as_ref().is_some_and(|h| h.text_drawn) {
        // A journey `MouseTextNoOverride` line already owns the hover text
        // (`Main.mouseText` set, `Main.cs:20418`'s pending-text gate).
        None
    } else if shop_hover_slot.is_some() {
        // The shop grid's context-15 stamp (`ItemSlot.cs:3195-3197`).
        shop_hover_slot.as_ref().map(|item| (15, item))
    } else if let Some(slot_item) = reforge_hover_slot(
        reforge.filter(|_| inventory_open),
        ignore_mouse_interface,
        mouse_pos,
        lookups.ui_back.map_or(52.0, |b| b.width as f32),
    ) {
        // A08-0141 — `Main.cs:42767-42773`: `ItemSlot.Handle(ref reforgeItem, 5)`
        // → `ItemSlot.MouseHover` (`ItemSlot.cs:3187-3197`) raises `Main.HoverItem`
        // with context 5 and tooltipSlot 0 while the cursor is over the non-air
        // reforge slot (and `!IgnoreMouseInterface`).
        Some((5, slot_item))
    } else if inventory_open {
        match open_hover {
            // `Main.cs:42550-42554`: the hovered tick shows `Lang.inter[58 +
            // num43]` — `[59]` "Visible" while the accessory is drawn, `[60]`
            // "Hidden" once it is not.
            Some(inventory::HoverRef::HideAccessory(i)) => {
                let label = if hide_visible_accessory[i] {
                    crate::lang::inter(60)
                } else {
                    crate::lang::inter(59)
                };
                tooltip::draw_mouse_text(
                    r,
                    lookups,
                    hover_name_mouse(mouse_pos, opaque_tooltip_box),
                    &label,
                    screen,
                    pulse,
                );
                None
            }
            // `Main.cs:42341` / `:42383`: the misc tick's mouse text is
            // `Lang.inter[58 + num26]` — `num26 = hideMisc ? 2 : 1` (so
            // `[60]` "Hidden" / `[59]` "Visible"). The Super Cart tick is the
            // separate `flag2` arm: `num26 = enabledSuperCart ? 2 : 1` and
            // `hoverItemName = GameUI.SuperCartDisabled/Enabled`
            // (`:42367`, `:42392`), not the `Lang.inter` pair (c2536).
            Some(inventory::HoverRef::HideMisc(m)) => {
                let label = crate::lang::inter(if hide_misc[m] { 60 } else { 59 });
                tooltip::draw_mouse_text(
                    r,
                    lookups,
                    hover_name_mouse(mouse_pos, opaque_tooltip_box),
                    &label,
                    screen,
                    pulse,
                );
                None
            }
            Some(inventory::HoverRef::SuperCart) => {
                let label = super_cart_hover_label(enabled_super_cart);
                tooltip::draw_mouse_text(
                    r,
                    lookups,
                    hover_name_mouse(mouse_pos, opaque_tooltip_box),
                    &label,
                    screen,
                    pulse,
                );
                None
            }
            // `Main.cs:42957-42961`: the quick-stack button's MouseText is the
            // mode's label (`GameUI.QuickStackToNearby` / `SmartStackToNearby`).
            Some(inventory::HoverRef::QuickStackButton) => {
                let key = if stack_to_chests_mode == 0 {
                    "GameUI.QuickStackToNearby"
                } else {
                    "GameUI.SmartStackToNearby"
                };
                tooltip::draw_mouse_text(r, lookups, mouse_pos, &crate::lang::text(key), screen, pulse);
                None
            }
            // `Main.cs:42991-42994`: `GameUI.SortInventory`.
            Some(inventory::HoverRef::SortButton) => {
                tooltip::draw_mouse_text(r, lookups, mouse_pos, &crate::lang::text("GameUI.SortInventory"), screen, pulse);
                None
            }
            other => match other {
                Some(h @ (inventory::HoverRef::Armor(_) | inventory::HoverRef::Dye(_)))
                    if shared_hover.is_some() =>
                {
                    // The shared loadout item stands in for the air cell
                    // (`ItemSlot.cs:3183-3198`); its context is the slot's.
                    shared_hover
                        .as_ref()
                        .map(|(item, _)| (hover_context(h, open_chest), item))
                }
                _ => other.and_then(|h| {
                    hover_item_for(equip, inventory, h, bank.map(|b| b.0))
                        .map(|item| (hover_context(h, open_chest), item))
                }),
            },
        }
    } else {
        // The closed hotbar is NOT a `Main.HoverItem` hover: `GUIHotbarDrawInner`
        // never raises the tooltip item, only the name line drawn below from
        // `closed_hotbar_hover`.
        None
    };
    // The journey grid's hovered cell (`UICreativeItemGrid.cs:22-29`): the
    // freshly-defaulted item becomes `Main.HoverItem` — it beats the panel
    // hover (the grid draws after the inventory). Its tooltip context is the
    // grid's own (`DrawSlot`, `:21`): 29 fully researched, 34 partial.
    let journey_item = journey_hover.as_ref().and_then(|h| h.item);
    let hover_item = journey_item
        .as_ref()
        .map(|item| {
            let ctx = journey_hover.as_ref().map_or(34, |h| h.context);
            (ctx, item)
        })
        .or(craft_hover_item.as_ref().map(|item| (craft_hover_context, item)))
        // A08-0142 — the open chest's `MouseHover(item, 3, slot)` wins over the
        // inventory panel hover (ChestUI.Draw runs after DrawInventory's grid).
        .or_else(|| chest_hover_item.as_ref().map(|(item, _)| (3, item)))
        .or(hover_item)
        // F4 — a hovered chat item snippet (`ItemTagHandler.cs:29-33`) is
        // `Main.HoverItem = _item.Clone()`; the clone keeps `Item.ResetStats`'
        // `tooltipContext = -1` (`Item.cs:41137`), so the Journey research
        // row gate (`Main.cs:21736`, whitelist excludes -1) stays closed
        // (A08-0353).
        .or_else(|| chat_state.hover_item.as_ref().map(|item| (-1, item)));
    // `Main.cs:42244`: hovering an equipment page tab calls `ClearHoverItem()`
    // (`ClearHoverItem` sets `HoverItem` to air), so no item tooltip /
    // air-slot label paints under the tab label.
    let hover_item = if page_tab_text.is_some() { None } else { hover_item };
    // c2537 — the air-slot `Main.hoverItemName` label: only an inventory panel
    // cell whose item is air (and not superseded by a journey/crafting/chat
    // `HoverItem`, nor drawn while a cursor stack is carried — layer 33's
    // `MouseDisplayItem.IsAir` gate, `Main.cs:46583`). `hover_item_for` still
    // maps the hovered cell to the air slot, so its context is available even
    // though `tooltip::draw_item_tooltip` returns on `count == 0`.
    let air_slot_label: Option<String> = if inventory_open
        && mouse_display_air
        && hover_item.is_some_and(|(_, item)| !slot_non_empty(item))
    {
        open_hover.and_then(air_slot_hover_label)
    } else {
        None
    };
    // c22869 — `ItemSlot.MouseHover` (`ItemSlot.cs:3195-3197`) stamps
    // `Main.HoverItem.tooltipSlot = slot` for every non-empty hover: the real
    // slot index of the hovered cell (`Player.inventory` 0-57, bank, armor
    // 0-19, dye 0-9, miscEquips/miscDyes 0-4; `Main.cs:42543`, `:42584`,
    // `:42612`). The shared-loadout row lookup (`Main.cs:21039`,
    // `GetSharedLoadoutItem(tooltipContext, tooltipSlot)`) reads it. The
    // crafting grid's context-22 slot is stamped by `craft_tooltip_slot`
    // (`Main.cs:43389-43392`); the journey grid (`CreativeMenu`) and the shop
    // grid do not carry a slot index here yet, so they keep 0.
    let hover_tooltip_slot = if journey_item.is_some()
        || craft_hover_item.is_some()
        || shop_hover_slot.is_some()
        || !inventory_open
    {
        0
    } else if let Some((_, idx)) = chest_hover_item {
        // A08-0142 — `ItemSlot.MouseHover(chest.item, 3, num4)` stamps the
        // absolute chest slot (`ItemSlot.cs:3195-3197`).
        idx
    } else {
        open_hover.map_or(0, hover_tooltip_slot)
    };
    // W4-f28 — the hovered instance's `ItemSlot.MouseHover` stamps
    // (`ItemSlot.cs:3183-3198`) + the full HoverRef→context map (the e16
    // salvage, research/128 §4.3): context 8 stamps wornArmor, 9/11 stamp
    // social; the grid/coin/ammo favourites ride `App.favorite_slots`
    // under the vanilla slot numbering (`inv::coin_slot_index` /
    // `ammo_slot_index` — coins 50-53, ammo 54-57).
    let hover_flags = {
        let mut f = tooltip_lines2::HoverFlags::default();
        if shop_hover_slot.is_some() {
            // The shop grid's context-15 stamp (`ItemSlot.cs:3195-3197`).
            f.context = 15;
        } else if inventory_open {
            match open_hover {
                Some(inventory::HoverRef::Grid(i)) => {
                    f.context = 0;
                    f.favorited = favorites.contains(&i);
                }
                Some(inventory::HoverRef::Coin(i)) => {
                    f.context = 1;
                    f.favorited = favorites.contains(&crate::inv::coin_slot_index(i));
                }
                Some(inventory::HoverRef::Ammo(i)) => {
                    f.context = 2;
                    f.favorited = favorites.contains(&crate::inv::ammo_slot_index(i));
                }
                Some(inventory::HoverRef::Armor(i)) => {
                    // `Main.cs:42485-42585`: armour 0-2 ctx 8, accessories
                    // 3-9 ctx 10; vanity 10-12 ctx 9, vanity accessories
                    // 13-19 ctx 11 — the stamps ride the context
                    // (`ItemSlot.cs:3186-3194`).
                    f.context = match i {
                        0..=2 => 8,
                        3..=9 => 10,
                        10..=12 => 9,
                        _ => 11,
                    };
                    f.worn_armor = f.context == 8;
                    f.social = matches!(f.context, 9 | 11);
                    // A08-0146 — `ItemSlot.ToggleLoadoutShare` flips
                    // `item.favorited` on the live equip array (`ItemSlot.cs:851-861`);
                    // `App.equip_share_flags` mirrors it (bit i = armor[i]),
                    // and `MouseHover`'s clone carries it to `HoverFlags.favorited`
                    // (`ItemSlot.cs:3195`, `Main.cs:21044-21051`).
                    f.favorited = equip_slot_share_favorited(
                        inventory::HoverRef::Armor(i),
                        equip_share_flags,
                    );
                }
                Some(inventory::HoverRef::Dye(i)) => {
                    f.context = 12;
                    // A08-0146 — dye share bits live at ARMOR + j.
                    f.favorited = equip_slot_share_favorited(
                        inventory::HoverRef::Dye(i),
                        equip_share_flags,
                    );
                }
                Some(inventory::HoverRef::MiscEquip(i)) => {
                    // `Main.cs:42282-42301`: pet 19, light 20, minecart 18,
                    // mount 17, grapple 16 — the port's MISC_CONTEXT order
                    // (`ui/inventory.rs:379`).
                    f.context = [19, 20, 18, 17, 16][i.min(4)];
                }
                Some(inventory::HoverRef::MiscDye(_)) => f.context = 33,
                Some(inventory::HoverRef::Trash) => f.context = 6,
                // `ChestUI.cs:331-355`: the void vault (`player.chest == -5`)
                // is slot context 32, the other banks context 4
                // (`a11-mod-04-2`). `ItemSlot.MouseHover` clones the item
                // including its `favorited` bit (`ItemSlot.cs:3195`), so the
                // vault's per-slot favourite (`bank_favorites`, context 32's
                // `canFavoriteAt[32]`) reaches the tooltip's `Lang.tip[56]/[57]`
                // rows (`Main.cs:21054-21065`) (c2538).
                Some(inventory::HoverRef::Bank(i)) => {
                    f.context = if open_chest == -5 { 32 } else { 4 };
                    f.favorited = bank_hover_favorited(open_chest, i, bank_favorites);
                }
                _ => {}
            }
        } else {
            // The closed hotbar: context 13, the grid favourites apply.
            f.context = 13;
            if let Some(i) = closed_hotbar_hover {
                f.favorited = favorites.contains(&i);
            }
        }
        // `ItemSlot.MouseHover` (`ItemSlot.cs:3183-3197`): the substituted
        // shared loadout item carries its source (`GetSharedLoadoutItem`'s
        // `sharedFromLoadout`) so the `UI.ItemLoadoutSharedFrom` row renders.
        if let (Some((_, item)), Some((shared, from))) = (hover_item, shared_hover.as_ref()) {
            if std::ptr::eq(item, shared) {
                f.shared_from_loadout = *from;
            }
        }
        f
    };
    // W4-f28 — the shop price row's context (`AddShopLines`,
    // `Main.cs:20845-20953`): every hover under an open shop appends the
    // row; the shop grid's context-15 stamp sets `buy = true`
    // (`ItemSlot.cs:3195-3197`), the stock row's buyOnce/isAShopItem flags
    // ride the entry. The inventory hovers keep `buy = false` (the SELL
    // row) and price their own instance (no shop flags, no override).
    let shop_lines = shop_tooltip.as_ref().map(|st| {
        let entry = shop_hover;
        crate::shop::ShopLineContext {
            buy: entry.is_some(),
            buy_once: entry.map_or(false, |e| e.buy_once),
            is_a_shop_item: entry.map_or(false, |e| e.is_a_shop_item),
            // Filled by `item_tooltip_lines` from the prefixed instance.
            instance_value: 0,
            // a09-SH08-1 - the stock row's own stored price
            // (`ShopEntry.value`, the `row_prices` fallback chain) so
            // `AddShopLines` prices the SAME instance the buy charge does.
            // c22838 — bounds-checked lookup (`ITEMS` has 6196 rows).
            stock_row_value: entry.map(|e| {
                e.value.unwrap_or_else(|| {
                    crate::itemdata::ITEMS
                        .get(e.item as usize)
                        .map_or(0, |d| d.value)
                })
            }),
            shop_custom_price: entry.and_then(|e| e.shop_custom_price),
            // `hoverItem.shopSpecialCurrency` (`Item.cs:289`): the stock
            // row's currency id; every other hover carries the default -1.
            shop_special_currency: entry.map_or(crate::custom_currency::CURRENCY_NONE, |e| {
                e.shop_special_currency
            }),
            shift_in_use: st.shift_in_use,
            discount_available: shop.map_or(false, |(_, _, d)| d),
            price_adjustment: shop.map_or(1.0, |(_, m, _)| m),
            sellback_amount: match (entry, hover_item) {
                (Some(e), _) => st.sellback.get_amount(e.item, e.prefix),
                (None, Some((_, h))) => st.sellback.get_amount(h.kind, h.prefix),
                _ => 0,
            },
        }
    });
    // c2533 — the crafting filter tab's `ShowButtonName` mouse text
    // (`UICreativeItemsInfiniteFilteringOptions.cs:125-132`), deferred from the
    // crafting panel draw to the pending-mouse-text tail (`Main.cs:46103`). The
    // recipe tooltip rides `hover_item` below (context 22).
    if let Some(text) = craft_filter_text.as_deref() {
        tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);
    }
    if let Some(name) = advisor_hover {
        // A08-0016 — `AchievementAdvisor.DrawMouseHover`
        // (`UI/AchievementAdvisor.cs:123-134`, called at `Main.cs:44014`):
        // `Main.DisplayAndGetFakeItem(ItemRarityColor.StrongRed10)` with
        // `SetNameOverride(FriendlyName)` and `ToolTip = Description`, which
        // becomes `Main.HoverItem` and takes the item-tooltip pass.
        tooltip::draw_fake_item_tooltip_pulsed(
            r,
            lookups,
            mouse_pos,
            &crate::lang::text(&achievements::name_key(name)),
            &crate::lang::text(&achievements::desc_key(name)),
            screen,
            pulse,
            opaque_tooltip_box,
        );
    } else {
    tooltip::draw_item_tooltip(
        r,
        lookups,
        mouse_pos,
        hover_item.map(|(_, item)| item),
        screen,
        pulse,
        tooltip::TooltipContext {
            prefix: hover_item.map_or(0, |(_, h)| h.prefix),
            // W4-c24c - the Journey sacrifice row (`Main.cs:21736`) reads the
            // hovered context through `flags.context` (the W4-f28 compose);
            // the journey grid cell overrides it, the panel hovers keep the
            // HoverFlags map. The difficulty + tracker gate the row.
            flags: tooltip_lines2::HoverFlags {
                context: hover_item.map_or(-1, |(ctx, _)| ctx),
                ..hover_flags
            },
            // `Item.tooltipSlot` (`ItemSlot.cs:3195-3197`, c22869): the real
            // slot index of the hovered cell (shared loadout armour/dye
            // included); A08-0349 — every crafting hover (contexts 22/41/42)
            // stamps tooltipSlot 0 (`Main.cs:43388-43392`'s slot=1 arm is
            // unreachable).
            tooltip_slot: if hover_item.is_some_and(|(ctx, _)| ctx == 22) {
                craft_tooltip_slot
            } else {
                hover_tooltip_slot
            },
            shop_lines,
            // c22308/c22312 — `SetNameOverride` group text of the crafting
            // material hover (`CraftingUI.cs:430-444`): the context-22 material
            // tooltip's name row.
            name_override: if hover_item.is_some_and(|(ctx, _)| ctx == 22) {
                craft_name_override.as_deref()
            } else {
                None
            },
            // c22307 — `_missingRequirementsTooltipText` (`NewCraftingUI.cs:528-531`)
            // appended by `AddTooltipLines` (`:545-553`).
            crafting_missing_reason: craft_missing_reason,
            ..base_tooltip_ctx
        },
        opaque_tooltip_box,
    );
    }
    // The closed hotbar's hover name — `GUIHotbarDrawInner` stamps
    // `Main.hoverItemName` (AffixName + " (N)", `Main.cs:44770-44774`) and
    // `Main.rare` (`:44775-44779`; `inventory[i].expert` forces −12, `:44776`),
    // then layer 33 draws `MouseText(hoverItemName, rare, 0)` (`:46583-46594`).
    // Name only: the C# never raises `Main.HoverItem` here, so no stat rows.
    // `MouseTextInner` still skips the whole pass while a housing head rides
    // the cursor (`:20478-20481`). An empty slot's `AffixName()` is `""`, which
    // the layer-33 gate (`hoverItemName != "" && MouseDisplayItem.IsAir`,
    // `Main.cs:46583`) refuses — and only when the tooltip item itself is
    // absent (`c2535`). The inventory-open early-return above already clears
    // `closed_hotbar_hover` (`:44733`); the `hover_item.is_none()` gate covers
    // the remaining hover sources (journey/crafting/chat), and the
    // `MouseDisplayItem.IsAir` gate refuses the name while a stack rides the
    // cursor (c2539 / a03-005).
    let hotbar_name = closed_hotbar_hover.filter(|&i| {
        mouse_display_air
            && !mouse_npc.carried()
            && slot_non_empty(&inventory[i])
            && hover_item.is_none()
    });
    if let Some(i) = hotbar_name {
        let slot = &inventory[i];
        if slot.count > 0 {
            if let Some(d) = crate::registry::get(slot.kind) {
                let mut name = crate::lang::prefixed_item_name(slot.kind, slot.prefix);
                if slot.count > 1 {
                    name = format!("{name} ({})", slot.count);
                }
                // A08-0147 — `Main.cs:44775-44779`: `rare =
                // player[myPlayer].inventory[i].rare; if (inventory[i].expert)
                // rare = -12;` — the instance rare already carries the prefix
                // shift (`Item.Prefix`, `Item.cs:582-608`, through
                // `prefixed_stats_of`); `tooltip_name_color` applies the -12
                // expert override itself.
                let stats = crate::prefix::prefixed_stats_of(d, slot.prefix);
                let color =
                    tooltip_lines2::tooltip_name_color(stats.rare, d.expert, 0, &tooltip_world);
                tooltip::draw_mouse_text_block(
                    r,
                    lookups,
                    hover_name_mouse(mouse_pos, opaque_tooltip_box),
                    &[(name, color)],
                    screen,
                    pulse,
                );
            }
        }
    }
    // c2537 — `ItemSlot.MouseHover` stamps `Main.hoverItemName` with the
    // context's `Lang.inter` label for an air equipment/dye/misc/trash cell
    // (`ItemSlot.cs:3178-3263`); layer 33 draws it through the same
    // `hoverItemName` arm (`Main.cs:46583-46594`) as the hotbar name.
    if let Some(label) = air_slot_label.as_deref() {
        tooltip::draw_mouse_text(
            r,
            lookups,
            hover_name_mouse(mouse_pos, opaque_tooltip_box),
            label,
            screen,
            pulse,
        );
    }
    if let Some(text) = pvp_hover_text.as_deref().filter(|_| !mouse_npc.carried()) {
        tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);
    }
    // `Main.cs:42242-42257`: the hovered equipment page tab's label is a
    // `hoverItemName` stamp, so layer 33's `MouseText(..., mouseX + 6,
    // mouseY + 6)` opaque-box arm (`:46586-46589` → `:20484-20488`) applies
    // (A08-0354).
    if let Some(text) = page_tab_text.as_deref().filter(|_| !mouse_npc.carried()) {
        tooltip::draw_mouse_text(
            r,
            lookups,
            hover_name_mouse(mouse_pos, opaque_tooltip_box),
            text,
            screen,
            pulse,
        );
    }
    if let Some(text) = defense_hover_text
        .as_deref()
        .filter(|_| mouse_display_air && !mouse_npc.carried())
    {
        tooltip::draw_mouse_text(
            r,
            lookups,
            hover_name_mouse(mouse_pos, opaque_tooltip_box),
            text,
            screen,
            pulse,
        );
    }
    // `Main.cs:43199-43201`: the housing label draws only while the cursor
    // carries no item (`mouseItem.type == 0`).
    if let Some(text) = housing_hover_text
        .as_ref()
        .filter(|_| !mouse_npc.carried() && mouse_item.kind == 0)
    {
        tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);
    }
    if let Some(text) = loadout_hover_text.as_ref().filter(|_| !mouse_npc.carried()) {
        tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);
    }

    // (Batch-H keep-one: the g81 inline icon block dropped — g79's
    // `interact_icon::draw` above is the ONE `DrawInterface_40_InteractItemIcon`
    // port, now carrying g81's cache-linger arm; the C# has one pass.)
    if let Some(text) = reforge_hover_text
        .as_ref()
        .filter(|_| mouse_display_air && !mouse_npc.carried())
    {
        tooltip::draw_mouse_text(
            r,
            lookups,
            hover_name_mouse(mouse_pos, opaque_tooltip_box),
            text,
            screen,
            pulse,
        );
    }

    let hover_item_nonempty = hover_item.is_some_and(|(_, h)| slot_non_empty(h));
    // c22870-c22876 — shared `Main.mouseText` / `player.mouseInterface`
    // claimants: `DrawInterface_38_MouseCarriedObject` sets `mouseText = true`
    // for a carried item (`Main.cs:46350-46353`) and `mouseInterface = true`
    // for a carried housing head (`:46387-46388`); the PvP/team cells set
    // `mouseInterface` (`:43812`/`:43857`); the bestiary button sets
    // `mouseInterface` (`:43583`); the hide/quick-stack/sort tick labels, the
    // journey/buff labels and the bestiary label are `MouseText` /
    // `MouseTextNoOverride` claims. One predicate feeds the world-hover
    // (`:44017`), sign (`:44074`) and bestiary (`:43606` `!mouseText & flag`)
    // gates so they cannot drift.
    // A08-0138 — `Main.cs:43581-43584`: the hover `flag` needs
    // `!PlayerInput.IgnoreMouseInterface && !LocalPlayerHasPendingInventoryActions()`.
    let bestiary_button_hover = inventory_open
        && !ignore_mouse_interface
        && !pending_inventory_actions
        && bestiary::button_hit(mouse_pos, chest_or_shop_ui_visible, edit_chest);
    // A08-0148 — `DrawEmoteBubblesButton` (`Main.cs:43526-43529`): the same
    // `flag` (`rectangle.Contains && !IgnoreMouseInterface &&
    // !LocalPlayerHasPendingInventoryActions`, A08-0138) plus
    // `player[myPlayer].mouseInterface = true`.
    let emote_button_hover = inventory_open
        && !ignore_mouse_interface
        && !pending_inventory_actions
        && bestiary::emote_button_hit(mouse_pos, chest_or_shop_ui_visible, edit_chest);
    let hover_ref_label_drawn = inventory_open
        && matches!(
            open_hover,
            Some(
                inventory::HoverRef::HideAccessory(_)
                    | inventory::HoverRef::HideMisc(_)
                    | inventory::HoverRef::SuperCart
                    | inventory::HoverRef::QuickStackButton
                    | inventory::HoverRef::SortButton
            )
        );
    // A08-0149 — the claimants that actually queue `MouseText` /
    // `MouseTextNoOverride` this frame (`_mouseTextCache.isValid`, `:20451-
    // 20454`). The carried item / housing head below are `Main.mouseText`
    // claims only (`:46353` / `:46388`), never `MouseText` calls, so they stay
    // out of this set and out of the tail cursor gate.
    let text_claims = hover_item_nonempty
        || air_slot_label.is_some()
        || hotbar_name.is_some()
        || pvp_hover_text.is_some()
        || defense_hover_text.is_some()
        || housing_hover_text.is_some()
        || loadout_hover_text.is_some()
        || reforge_hover_text.is_some()
        // c2533 — the crafting filter tab label is a pending mouse text and
        // owns the hover text when it shows.
        || craft_filter_text.is_some()
        // `Main.cs:42248-42254`: the hovered page-tab label is pending text.
        || page_tab_text.is_some()
        // `MinimapFrame.MouseTextNoOverride("")` (`:162-164`) blocks every
        // later `MouseText`, including this world-hover pass. K10-20.
        || mouse_text_no_override
        // F590/c2458 — the hotbar lock label sets `mouseText = true`
        // (`Main.cs:43636`), which the `DrawMouseOver` gate reads.
        || hotbar_lock_text.is_some()
        // A08-0016 — a hovered advisor card publishes the fake StrongRed10
        // item and sets `Main.mouseText = true` (`Main.cs:20432`,
        // `AchievementAdvisor.cs:123-134`), claiming the hover text.
        || advisor_hover.is_some()
        // c22870/c22871/c22868 — the journey `MouseTextNoOverride` label, the
        // misc-page buff hover (`:42434-42454`), the hide/quick-stack/sort
        // tick labels and the bestiary button (`:43581-43608`).
        || journey_hover.as_ref().is_some_and(|h| h.text_drawn)
        || buff_hover_drawn
        || hover_ref_label_drawn
        // A08-0356 — `DrawBuilderAccToggles` (`Main.cs:48718-48720`, `:48740`,
        // `:48760`, `:48780`, `:48800`, `:48873`): a hovered toggle queues
        // `MouseTextNoOverride` and sets `mouseText = true`.
        || builder_toggle_hover;
    let other_text_claimed = text_claims
        // `Main.cs:46349-46353`: a carried MouseDisplayItem (mouseItem or the
        // FakeCursorItem banner-claim overlay, A08-0145) sets `mouseText`.
        || !mouse_display_air
        // `Main.cs:46387-46388` (and `MouseTextInner` `:20478-20481`): a
        // carried housing head sets `mouseInterface` / `mouseText = false`.
        || mouse_npc.carried();
    // c22876 — `DrawBestiaryIcon` checks `if (!mouseText & flag)` before
    // queueing its `MouseTextNoOverride` (`Main.cs:43606`), so the label gate
    // below reads the OTHER claimants only; the bestiary button itself joins
    // the shared claim set (it sets `mouseInterface` / the pending text).
    // A08-0148 — `DrawEmoteBubblesButton` (`Main.cs:43550-43553`) uses the
    // same `if (!mouseText & flag)` gate and also sets `mouseInterface`.
    let hover_text_claimed = other_text_claimed
        || bestiary_button_hover
        || emote_button_hover
        || options_panel_hover;
    // `DrawBestiaryIcon` (`Main.cs:43606-43608`): `MouseTextNoOverride(
    // "GameUI.Bestiary")` while the inventory's bestiary button is hovered
    // (K6-22), under `if (!mouseText & flag)` (`Main.cs:43606`). The hover
    // tick lives in the update pass (`world.rs`).
    if bestiary_button_hover && !other_text_claimed {
        tooltip::draw_mouse_text(
            r,
            lookups,
            mouse_pos,
            &crate::lang::text("GameUI.Bestiary"),
            screen,
            pulse,
        );
    }
    // A08-0148 — `DrawEmoteBubblesButton` (`Main.cs:43550-43553`):
    // `MouseTextNoOverride("GameUI.Emote", 0, 0)` while the emote button is
    // hovered and no earlier `mouseText` claim exists.
    if emote_button_hover && !other_text_claimed {
        tooltip::draw_mouse_text(
            r,
            lookups,
            mouse_pos,
            &crate::lang::text("GameUI.Emote"),
            screen,
            pulse,
        );
    }

    // `Main.DrawMouseOver`'s head (`Main.cs:44010-44013`):
    // `if (!LocalPlayer.ghost && LocalPlayer.spectating < 0)
    // ResourceSetsManager.TryToHoverOverResources();` — the classic life/mana
    // bar hover (`ClassicPlayerResourcesDisplaySet.TryToHover`, `:184-205` →
    // `CommonResourceBarMethods.DrawLifeMouseOver/DrawManaMouseOver`), whose
    // `!Main.mouseText` gate is the earlier-text predicate; its returned
    // `true` is `Main.mouseText = true`, and `cursorItemIconEnabled = false`
    // folds into the layer-40 gates below. The port has no `spectating` field;
    // the ghost gate rides `Player.ghost`.
    let resource_hover_drawn = if let Some(p) = player.filter(|p| !p.ghost) {
        resources::try_to_hover(
            r,
            lookups,
            mouse_pos,
            screen,
            p,
            pulse,
            hover_text_claimed,
            resource_set,
        )
    } else {
        false
    };

    // `DrawInterface_39_MouseOver` → `Main.DrawMouseOver`
    // (`Main.cs:46311-46315`, `:44004-44123`): the in-world hover texts —
    // the dropped item's affix name + stack (`:44017-44044`) and the NPC's
    // GivenOrTypeName + carrier life (`:44046-44070`), both through the
    // plain `MouseTextInner` arm (no box). The `Main.mouseText` priority:
    // the slot tooltip / PVP / housing texts above are the earlier
    // claimants (`:46353`'s carried item sets it too), so this pass only
    // runs when none of them drew. The emote/bestiary overlays own the
    // pointer while open (their own MouseText rides their draw).
    // c2540 — `Main.mouseText` is only raised by a NON-EMPTY hovered item:
    // `MouseHover` stamps `HoverItem` when `!item.IsAir` (`ItemSlot.cs:3187-3196`),
    // and the layer-33 hover name requires `hoverItemName != ""` (`Main.cs:46583-
    // 46594`), so an empty hovered cell must not suppress the world-hover text
    // below (`if (!mouseText)` at `Main.cs:44017`, `:44226`). The loadout and
    // reforge hover labels DO set `mouseText = true` in C# (`DrawLoadoutButtons`
    // `Main.cs:43068-43071`; reforge `hoverItemName` at `:42745` + the layer-33
    // gate), so they take part in the earlier-text test too.
    // F590/c2458 — `Main.DrawHotbarLockIcon` (`Main.cs:43612-43649`): a
    // hovered lock claims `player.mouseInterface = true` (`:43627`) and
    // `MouseText(Lang.inter[5/6].Value, 0, 0)` (`:43628-43635`) with
    // `mouseText = true` (`:43636`). `MouseTextInner` returns under a carried
    // housing head (`:20478-20481`) and draws the `HoverItem` tooltip instead
    // of the cursor text while `HoverItem.type > 0` (`:20499-20503`), so the
    // pending label paints only when neither owns the text.
    if let Some(text) = hotbar_lock_text
        .as_deref()
        .filter(|_| !mouse_npc.carried() && !hover_item_nonempty)
    {
        tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);
    }
    // c2541 — both `DrawMouseOver` world-hover arms set `MouseText = true`
    // (drop `Main.cs:44042-44043`, NPC `:44239-44240`), which the sign arm's
    // `!mouseText` gate (`Main.cs:44074`) reads. Remember that this pass drew.
    let mut world_hover_drawn = false;
    if !hover_text_claimed && !resource_hover_drawn && !bestiary_open && !emotes_state.menu_open {
        let mouse_world = world_hover::mouse_world_point(
            mouse_pos,
            camera,
            zoom,
            screen,
            player.map_or(1.0, |p| p.grav_dir),
        );
        // The item walk first (`:44017-44044`), then the NPC walk
        // (`:42939` → `HoverOverNPCs`) only while no item claimed the text.
        if let Some(drop) = world_hover::hovered_drop(items, lookups, mouse_world) {
            // F381/c2624 — pass the live `TooltipWorld` so a `-13` master
            // drop colour pulses with `Main.masterColor` (`Main.cs:20538-20541`).
            let (label, color) = world_hover::drop_hover_text_with_world(drop, &tooltip_world);
            world_hover::draw_hover_text(
                r, lookups, mouse_pos, false, &label, color, screen, pulse,
            );
            world_hover_drawn = true;
        } else if let Some(rp) =
            world_hover::hovered_remote_player(emote_remote_players, mouse_world)
        {
            // `Main.cs:44048-44071`: the stealthed remote player's
            // `name: life/lifeMax2` (+ PvP flag) in the difficulty colour.
            let (label, color) = world_hover::remote_player_hover_text(rp);
            world_hover::draw_hover_text(
                r, lookups, mouse_pos, false, &label, color, screen, pulse,
            );
            world_hover_drawn = true;
        } else if let Some(i) = world_hover::hovered_npc_with_lookups_and_hunter(
            npcs,
            mouse_world,
            lookups,
            player.is_some_and(|p| p.detect_creature),
        ) {
            let label = world_hover::npc_hover_text(npcs, i);
            world_hover::draw_hover_text(
                r, lookups, mouse_pos, false, &label, [1.0; 4], screen, pulse,
            );
            world_hover_drawn = true;
        } else if equip_page == 1 {
            // `DrawNPCHousesInWorld` (`Main.cs:41903-41913`): with the housing
            // tab up and the pointer over a banner's hover box,
            // `MouseText(Lang.GetNPCHouseBannerText(nPC, num2), 0, 0)` (c0645).
            // The C# layer 7 draws it before `DrawMouseOver`, so the later
            // drop/NPC arms above win when both hit.
            // A07-0029: the banner boxes stay in physical screen pixels (the
            // same space as the right-click `banner_at`), so hit-test with the
            // physical pointer, not the UIScale-logical `mouse_pos`.
            // `mouse_pos` still anchors the tooltip itself (UI-space text).
            if let Some(text) =
                crate::house_banners::banner_hover_text(house_banners, npcs, world_mouse)
            {
                world_hover::draw_hover_text(
                    r, lookups, mouse_pos, false, &text, [1.0; 4], screen, pulse,
                );
                world_hover_drawn = true;
            }
        }
    }

    // (K10-2: the cursor is drawn at layer 36 above, before the mouse item.)

    // `DrawInterface_39_MouseOver` -> `DrawMouseOver`'s sign arm
    // (`Main.cs:46311-46315`, `:44074-44119`): the hovered sign's text
    // preview, the LAST interface layer (after the cursor). The gate
    // (`:44074`): no earlier mouse text (`!Main.mouseText` — the port's
    // hover-text producers above), a live hovered record, and
    // `!mouseInterface` (the pointer over a UI panel suppresses it). The
    // port's `mouseInterface` stand-in is the per-cell hover `inventory::draw`
    // returned (`open_hover` — the C# sets the flag from every per-cell
    // `ItemSlot.Handle` hit, `Main.cs:42908-42910`, and the coin/ammo/equip
    // arms, c2542) plus the panel rect tests: open inventory grid / shop grid
    // / chest panel / dialog box under the cursor, and the fullscreen bestiary.
    // W4-f22.
    // A08-0149 — `DrawPendingMouseText`'s tail cursor runs only inside
    // `if (instance._mouseTextCache.isValid)` (`Main.cs:46190-46196`), i.e.
    // when a `MouseText`/`MouseTextNoOverride` call queued pending text this
    // frame — NOT for a carried mouse item / housing head (`Main.cs:46353` /
    // `:46388` only raise `mouseText`, no `MouseText` call). The bestiary /
    // emote button labels call `MouseTextNoOverride` only while no other
    // claimant drew (`!other_text_claimed`, `:43606` / `:43550`).
    let pending_text_queued = text_claims
        || ((bestiary_button_hover || emote_button_hover) && !other_text_claimed)
        || resource_hover_drawn
        || world_hover_drawn;
    // `Main.mouseText` for the sign arm's `!mouseText` gate (`:44074`): the
    // carried item / housing head claim it (`:46353` / `:46388`) even without
    // a queued text.
    let mouse_text_drawn = hover_text_claimed
        // `Main.cs:44012` — the resource-bar hover prints through
        // `MouseTextHackZoom` and raises `Main.mouseText`.
        || resource_hover_drawn
        // c2541 — the drop/NPC world hover sets `Main.mouseText = true`
        // (`Main.cs:44042-44043`, `:44239-44240`), so the sign arm's
        // `!mouseText` gate (`:44074`) must stay shut.
        || world_hover_drawn;
    let panel_w = lookups.ui_back.map_or(52.0, |b| b.width as f32);
    // `mouseX > 20 && mouseX < (int)(20f + 560f * inventoryScale) && mouseY >
    // 20 && mouseY < (int)(20f + 280f * inventoryScale) &&
    // !PlayerInput.IgnoreMouseInterface` (`Main.cs:42104`) — strict edges on
    // the truncated extents, gated on the ignore flag (A08-0358).
    let over_inventory_grid = inventory_open
        && !ignore_mouse_interface
        && mouse_pos.x > 20.0
        && mouse_pos.x < (20.0 + 10.0 * 56.0 * 0.85) as i32 as f32
        && mouse_pos.y > 20.0
        && mouse_pos.y < (20.0 + 5.0 * 56.0 * 0.85) as i32 as f32;
    // A08-0358 — the shop panel/cell claims carry `&& !IgnoreMouseInterface`
    // (`Main.cs:42896`, `:42908`).
    let over_shop_grid = !ignore_mouse_interface
        && shop.is_some()
        && inventory::shop_slot_at(mouse_pos, panel_w).is_some();
    // A08-0358 — `NPCChatPanel.cs:81`: `!PlayerInput.IgnoreMouseInterface &&
    // rectangle.Contains(...)`.
    let over_dialog = !ignore_mouse_interface
        && npc_chat::panel_claims_pointer(
        lookups,
        screen,
        mouse_pos,
        npc_chat_text,
        world,
        npcs,
        talk_npc,
        sign_open,
        edit_sign,
        stardew_button,
        happiness_button,
        chest_editing,
        options_window_open,
    );
    // The chest half of `mouseInterface` is `ChestUI.Draw`'s panel hit test
    // (`ChestUI.cs:81-87`: `chest != -1 && !PipsUseGrid && !NewCraftingUI.Visible`,
    // then the `LastChestDisplayRectangle`, `:359-363`): the flag is only
    // stamped while a chest/bank UI is open — a closed panel never sets it.
    let over_chest_panel = !crafting_open
        && open_chest != crate::bank::CHEST_CLOSED
        && in_rect(mouse_pos, chest::display_rectangle());
    // The reforge menu's own hit boxes (`Main.DrawInventory`'s inline block,
    // `Main.cs:42767`/`:42735`): the context-5 slot and the hammer button set
    // `mouseInterface` in the C# (`ItemSlot.Handle` / the button's hover test),
    // so a pointer over them suppresses the sign tooltip.
    // `Main.cs:42767`/`:42735`: both hit tests carry
    // `&& !PlayerInput.IgnoreMouseInterface`.
    // A08-0359 — the hammer button block sits inside `if (reforgeItem.type > 0)`
    // (`Main.cs:42677`), so an EMPTY slot leaves the Apply button inert, while
    // the context-5 slot (`:42767`) claims regardless of its contents.
    let over_reforge = !ignore_mouse_interface
        && reforge.is_some_and(|(slot_item, ..)| {
            inventory::reforge_slot_hit(mouse_pos, panel_w)
                || (slot_item.kind != 0 && inventory::reforge_button_hit(mouse_pos))
        });
    // A08-0139 — `Main.cs:42789-42793`: the classic Guide slot under the pointer
    // sets `player.mouseInterface = true` (`ItemSlot.Handle(ref guideItem, 7)`).
    let over_classic_guide = inventory_open
        && !crafting_open
        && in_guide_craft_menu
        && reforge.is_none()
        && !ignore_mouse_interface
        && crafting::classic_guide_slot_hit(screen, lookups, mouse_pos);
    // c2542 — `player.mouseInterface = true` is set by the per-cell
    // `ItemSlot.Handle` hits for EVERY inventory surface, not just the 10x5
    // grid: coins (x>=497, `Main.cs:42853-42856`), ammo (x>=534, `:42871-42874`),
    // armour (`:42539-42543`), vanity (`:42580-42584`), dyes (`:42608-42612`),
    // misc equips (`:42370-42374`) and the accessory ticks (`:42525-42527`).
    // `open_hover` is exactly the per-cell hit `inventory::draw` produced for
    // this frame (grid/coin/ammo/armour/vanity/dye/misc/ticks/trash/bank),
    // so any live occurrence means the pointer is over an inventory cell.
    let mouse_interface = open_hover.is_some()
        || over_inventory_grid
        || over_shop_grid
        || over_chest_panel
        || bestiary_open
        || over_dialog
        || over_reforge
        || over_classic_guide
        // F590/c2458 — `player[myPlayer].mouseInterface = true` on the
        // hotbar-lock hover (`Main.cs:43627`).
        || hotbar_lock_text.is_some()
        // A08-0016 — `AchievementAdvisor.DrawCard` sets
        // `Main.LocalPlayer.mouseInterface = true` on the hovered card
        // (`AchievementAdvisor.cs:141`).
        || advisor_hover.is_some()
        // c22870/c22872/c22876 — `Main.cs:46387-46388`: a carried housing
        // head sets `mouseInterface = true`.
        || mouse_npc.carried()
        // `Main.cs:43812`/`:43857`: the PvP toggle / team cells set
        // `mouseInterface = true` (even during `teamCooldown != 0`).
        || pvp_interface
        // `Main.cs:43583`: the bestiary button under the pointer sets
        // `mouseInterface = true`.
        || bestiary_button_hover
        // A08-0148 — `Main.cs:43528`: the emote button under the pointer sets
        // `mouseInterface = true`.
        || emote_button_hover
        // `MinimapFrame.cs:162-164`: a hovered minimap button sets
        // `player.mouseInterface = true` (the port's `mouse_text_no_override`).
        || mouse_text_no_override
        // A08-0128 — the open options panel's `_GUIHover` rect
        // (`IngameOptions.cs:145-148`).
        || options_panel_hover
        // A08-0360 — `NewCraftingUI.Draw` (`NewCraftingUI.cs:399-402`): the
        // panel's state rect sets `mouseInterface` on hover.
        || (crafting_open && inventory_open && crafting::panel_hit(screen, lookups, mouse_pos))
        // A08-0360 — `ChestUI.DrawButton` (`ChestUI.cs:266-276`): a hovered
        // chest/bank button sets `mouseInterface` (panel visible gate `:81-87`).
        || (!crafting_open
            && open_chest != crate::bank::CHEST_CLOSED
            && chest::chest_button_hit(
                lookups,
                mouse_pos,
                &*chest_panel.button_scales,
                &*chest_panel.button_hovered,
                open_chest,
                edit_chest,
            )
            .is_some())
        // A08-0360 — `Main.cs:44489` (buff hover) and `:43287` (defense
        // counter) set `mouseInterface` on the same hover that draws the text.
        || buff_hover_drawn
        || defense_hover_text.is_some()
        // A08-0361 — `GUIHotbarDrawInner` (`Main.cs:44762-44765`): a hovered
        // closed-hotbar cell sets `mouseInterface` even without a name label
        // (`closed_hotbar_hover` already carries the hbLocked / ignore / torch
        // / channel / ghost / options gates).
        || closed_hotbar_hover.is_some()
        // A08-0356 — `DrawBuilderAccToggles` (`Main.cs:48718-48720` et al.):
        // a hovered builder-toggle sets `player.mouseInterface = true`.
        || builder_toggle_hover;
    if let Some(text) = sign_hover_text.filter(|_| !mouse_text_drawn && !mouse_interface) {
        tooltip::draw_sign_hover_tooltip(
            r,
            lookups,
            mouse_pos,
            text,
            screen,
            pulse,
            opaque_tooltip_box,
        );
    }
    // W4-g79 - `DrawInterface_40_InteractItemIcon` (`Main.cs:46201-46280`),
    // interface layer 40 after the layer-39 world/sign hover (`:46065-46075`):
    // the held tool's cursor icon while a tile-interaction gate arms
    // `cursorItemIconEnabled` (the paint-tool gates), plus the paint
    // preview riding it (`TryGetAmmo`'s brush/roller arm through
    // `item::paint_tool_preview`). K10-1: this is the ONE layer-40 pass —
    // the old inline sprite compose was dropped, and the
    // `HoveringOverAnNPC || mouseInterface` gate is applied here.
    // c22863 — drawn AFTER the layer-39 `DrawMouseOver` pass (world drop/NPC
    // hover + sign preview), matching `SetupDrawInterfaceLayers` 39 → 40.
    // A08-0150 — `Main.cs:46225-46231`: `flag` reads
    // `LocalPlayer.cursorItemIconEnabled`, which the resource-bar hover
    // (`CommonResourceBarMethods.cs:10`/`:22`) and the world drop / remote
    // player / NPC hovers (`Main.cs:44031`, `:44057`, `:44228`) clear before
    // this layer; `flag2` (`_itemIconCacheTime > 0 && mouseItem.type < 1`) is
    // NOT cleared by them, so the cache-linger icon still draws under those
    // hovers. Only the head gate (`HoveringOverAnNPC || mouseInterface`,
    // `icon_suppressed`) suppresses both.
    let icon_flag_enabled = player.is_some_and(|p| p.cursor_item_icon_enabled)
        && !resource_hover_drawn
        && !world_hover_drawn;
    if !icon_suppressed {
        let (icon_id, icon_push, icon_reversed, _icon_text) = icon_override;
        interact_icon::draw_with_pulse(
            r,
            lookups,
            inventory,
            equip,
            selected,
            player,
            world,
            mouse_item,
            [mouse_pos.x, mouse_pos.y],
            pulse.cursor_scale,
            icon_cache,
            icon_id,
            icon_push,
            icon_reversed,
            icon_flag_enabled,
            pulse,
            mouse_display_air,
        );
    }
    // K10-1: the layer-40 ICON is drawn exactly once, by
    // `interact_icon::draw` above (the old inline sprite compose here drew
    // the same icon a second time). Only the `cursorItemIconText` arm
    // (`Main.cs:46267-46270`) remains inline — the container/dresser hover
    // NAME. c2543: it sits BELOW the same `if (!(flag | flag2)) return;` gate
    // (`Main.cs:46225-46231`) as the icon draw — see
    // [`cursor_icon_text_gate`].
    let mut cursor_icon_text_drawn = false;
    if !icon_suppressed {
        let (icon_id, _icon_push, _icon_reversed, icon_text) = icon_override;
        if !icon_text.is_empty()
            && cursor_icon_text_gate(
                icon_flag_enabled,
                inventory[selected].kind,
                icon_id,
                mouse_item,
                icon_cache,
                mouse_display_air,
            )
        {
            tooltip::draw_mouse_text(r, lookups, mouse_pos, icon_text, screen, pulse);
            cursor_icon_text_drawn = true;
        }
    }
    // `Main.DrawPendingMouseText` (`Main.cs:46185-46199`): `DrawInterface_36_Cursor`
    // re-runs only inside `if (instance._mouseTextCache.isValid)` (`:46190`),
    // i.e. when a `MouseText`/`MouseTextNoOverride` call queued pending text
    // this frame (`:20447-20466`; the sign preview draws directly through
    // `DrawBorderStringFourWay`, `:44074-44119`, and never fills the cache).
    // A08-0149 — `pending_text_queued` is that `_mouseTextCache.isValid` set
    // (no carried item / housing head `mouseText`-only claim); the layer-40
    // `cursorItemIconText` is the `:46269` call. K10-2 holds: the layer-36
    // cursor above is the always-on pass under the carried item (38); this
    // second pass sits over the pending tooltips. With a fancy overlay open
    // the caller owns the later pass (`draw.rs`), so this one is skipped
    // rather than left under a translucent overlay.
    // A08-0351 — the same non-smart `IngameOptions.cs:1465` cursor for the
    // pending-text re-run while the options window is open.
    let pending_mouse_text = pending_text_queued || cursor_icon_text_drawn;
    if !suppress_cursor && pending_mouse_text {
        if !cursor::draw_override(r, lookups, cursor_state, mouse_pos, cursor_override) {
            cursor::draw_thick_cursor_smart(
                r,
                lookups,
                cursor_state,
                mouse_pos,
                rainbow_cursor,
                pulse.global_time,
                mouse_border_color,
                smart_cursor && !options_window_open,
            );
        }
    }
}

/// c2543 — `DrawInterface_40_InteractItemIcon`'s `flag | flag2` gate
/// (`Main.cs:46225-46231`) that both the icon draw AND the
/// `cursorItemIconText` arm (`:46267-46270`) sit below:
///
/// ```csharp
/// bool flag = LocalPlayer.cursorItemIconEnabled && num != 0 && MouseDisplayItem.IsAir;
/// ItemIconCacheVerification();
/// bool flag2 = _itemIconCacheTime > 0 && mouseItem.type < 1;
/// if (!(flag | flag2)) { return; }
/// ```
///
/// `num` is `cursorItemIconID` when non-zero, else the held kind (`:46208-
/// 46224`); the biome hold-style substitution (`:46209-46220`) only remaps
/// the non-zero 8/966 kinds, so zero-ness is unchanged. A negative `-1`
/// sentinel (named-chest hover) still has `num != 0`: its NAME text keeps
/// drawing while the icon itself fails `num > 0` (`:46252`). `mouse_item` is
/// the raw `Main.mouseItem` (`flag2`'s IsAir); `mouse_display_air` is
/// `MouseDisplayItem.IsAir` (`:46225`, fake cursor + mouse item).
fn cursor_icon_text_gate(
    icon_enabled: bool,
    held_kind: u16,
    icon_id: i32,
    mouse_item: &ItemSlot,
    icon_cache: (u16, i32),
    mouse_display_air: bool,
) -> bool {
    let num = if icon_id != 0 { icon_id } else { i32::from(held_kind) };
    // `MouseDisplayItem.IsAir` (`Main.cs:3167-3177` + `Item.cs:379-389`).
    let flag = icon_enabled && num != 0 && mouse_display_air;
    // `flag2`: `_itemIconCacheTime > 0 && mouseItem.type < 1` (`:46227`).
    // Layer 33 zeroes `mouseItem.type` when `stack <= 0` (`Main.cs:46579-
    // 46582`) before this pass, so `type < 1` is the raw `Item.IsAir`:
    // `type <= 0 || stack <= 0` (`Item.cs:379-389`).
    let mouse_air = mouse_item.kind == 0 || mouse_item.count == 0;
    let cache_live = icon_cache.1 > 0 && mouse_air;
    flag || cache_live
}

/// A08-0349 — `NewCraftingUI.HandleCraftSlot` (`NewCraftingUI.cs:503-527`):
/// both the grid (`:73`, context 41) and detail (`:462`, context 42) craft
/// cells call `ItemSlot.MouseHover(recipe.createItem, context)` — default
/// slot 0 — for an unavailable or unselected recipe, and
/// `Main.HoverOverCraftingItemButton(Main.focusRecipe)` (context 22, slot 0,
/// `Main.cs:43388-43392`) only for the available selected one. The
/// `focusRecipe != recipeIndex` tooltipSlot=1 arm is unreachable: the sole
/// reachable caller passes `Main.focusRecipe`.
fn craft_hover_context_for(
    available: bool,
    selected: Option<usize>,
    index: usize,
    fallback: i32,
) -> i32 {
    if available && selected == Some(index) { 22 } else { fallback }
}

/// A08-0146 — `ItemSlot.ToggleLoadoutShare` (`ItemSlot.cs:851-861`) flips
/// `Item.favorited` on the live equip array (`Player.armor`/`Player.dye`);
/// `App.equip_share_flags` mirrors it (bit i = armor[i], bit
/// `inv::ARMOR + j` = dye[j]). `ItemSlot.MouseHover` clones the item so live
/// worn/vanity/accessory/dye hovers carry the share bit into
/// `HoverFlags.favorited` (`ItemSlot.cs:3195`, `Main.cs:21044-21051`).
fn equip_slot_share_favorited(hit: inventory::HoverRef, equip_share_flags: u32) -> bool {
    match hit {
        inventory::HoverRef::Armor(i) => {
            i < crate::inv::ARMOR && equip_share_flags & (1 << i) != 0
        }
        inventory::HoverRef::Dye(i) => {
            i < crate::inv::DYE && equip_share_flags & (1 << (crate::inv::ARMOR + i)) != 0
        }
        _ => false,
    }
}

/// A08-0142 — `ChestUI.cs:378-382` + `ItemSlot.MouseHover`
/// (`ItemSlot.cs:3187-3197`): the non-air context-3 slot of the open world
/// chest under the pointer, gated on `!PlayerInput.IgnoreMouseInterface`
/// (`ChestUI.cs:378`). Returns `(item, absolute slot index)`.
fn chest_hover_slot(
    slots: &[ItemSlot],
    mouse: Vec2,
    scroll_row: i32,
    max_items: u32,
    ignore_mouse_interface: bool,
) -> Option<(ItemSlot, i32)> {
    if ignore_mouse_interface {
        return None;
    }
    let idx = chest::slot_at_with_max_items(mouse, scroll_row, max_items)?;
    let item = *slots.get(idx)?;
    (item.kind > 0 && item.count > 0).then_some((item, idx as i32))
}

/// A08-0143 — `NewCraftingUI.HandleCraftSlot` (`NewCraftingUI.cs:503-527`):
/// the detail craft slot's context. The available selected recipe takes the
/// `Main.HoverOverCraftingItemButton` arm (context 22, `Main.cs:43388`);
/// otherwise `ItemSlot.MouseHover(recipe.createItem, 42)` stamps context 42
/// (`ItemSlot.cs:3195-3197`, default slot 0).
fn craft_detail_hover_context(
    entry: &crafting_grid::RecipeEntry,
    selected: Option<usize>,
) -> i32 {
    craft_hover_context_for(entry.available(), selected, entry.index, 42)
}

/// The hovered panel's `ItemSlot.Draw` context (`ItemSlot.MouseHover`,
/// `ItemSlot.cs:3184`) — the Journey sacrifice row's whitelist gate reads it
/// (`Main.cs:21736`). The contexts are the port's draw-site numbers
/// (`ui/slot.rs`'s covered set): grid/hotbar 0, coins 1, ammo 2, bank 4 (32
/// for the void vault), trash 6, armour 8/10, vanity 9/11, dye 12, misc
/// equips 16-20, misc dyes 33. The button/tick hovers never reach here (their
/// tooltip arms return before the item pick).
fn hover_context(hit: inventory::HoverRef, chest: i32) -> i32 {
    use inventory::HoverRef as H;
    match hit {
        H::Grid(_) => 0,
        H::Coin(_) => 1,
        H::Ammo(_) => 2,
        // `ChestUI.cs:331-355`: `player.chest == -5` is the void vault, which
        // draws at context 32 (`ui/inventory.rs`), every other bank at 4.
        H::Bank(_) => {
            if chest == -5 {
                32
            } else {
                4
            }
        }
        H::Trash => 6,
        H::Armor(i) => {
            // The draw-site picks (`inventory.rs:716`/`:767`, `Main.cs:
            // 42498-42504`/`:42575-42579`): head/body/legs 0..2 → 8, the
            // accessories 3..9 → 10; vanity 10..12 → 9, 13..19 → 11. None
            // of 8..11 is whitelisted by the sacrifice row (`:21736`).
            match i {
                0..=2 => 8,
                3..=9 => 10,
                10..=12 => 9,
                _ => 11,
            }
        }
        H::Dye(_) => 12,
        H::MiscEquip(i) => {
            // `ItemSlot.Draw`'s misc-equip contexts, the canonical table
            // (`ui/inventory.rs` — pet 19, light 20, minecart 18, mount 17,
            // grapple 16). The old `16 + i` permuted five of them.
            const MISC_CONTEXT: [i32; crate::inv::MISC] = [19, 20, 18, 17, 16];
            MISC_CONTEXT[i]
        }
        H::MiscDye(_) => 33,
        H::BankButton(_) | H::HideAccessory(_) => -1,
        // The button/tick refs carry no item (their tooltip arms return
        // before the item pick, so this arm is a shape guard only).
        _ => -1,
    }
}

/// c22869 — `ItemSlot.MouseHover`'s `Main.HoverItem.tooltipSlot = slot`
/// (`ItemSlot.cs:3195-3197`): the hovered cell's slot index in the C# array
/// the `ItemSlot.Handle(inv, context, slot)` call passed (`Main.cs:42543`
/// armor, `:42584` vanity, `:42612` dye; `Player.inventory` 0-57 for the
/// grid/coin/ammo rows, `inv::coin_slot_index`/`ammo_slot_index`). The
/// buttons/ticks carry no `HoverItem` (`0`).
fn hover_tooltip_slot(hit: inventory::HoverRef) -> i32 {
    use inventory::HoverRef as H;
    match hit {
        H::Grid(i) => i as i32,
        H::Coin(i) => crate::inv::coin_slot_index(i) as i32,
        H::Ammo(i) => crate::inv::ammo_slot_index(i) as i32,
        H::Bank(i) | H::Armor(i) | H::Dye(i) | H::MiscEquip(i) | H::MiscDye(i) => i as i32,
        H::BankButton(_)
        | H::HideAccessory(_)
        | H::HideMisc(_)
        | H::SuperCart
        | H::QuickStackButton
        | H::SortButton
        | H::Trash => 0,
    }
}

/// `ItemSlot.cs:2955-2961`'s 5667/6174 notification gate: the closed-hotbar
/// context-13 cells announce when the player owns projectile 1098 or 1123
/// (`Main.LocalPlayer.ownedProjectileCounts[1098] > 0 || [1123] > 0`).
fn closed_hotbar_notify_projectile(
    counts: &[i32; crate::player::PROJ_ID_COUNT],
) -> bool {
    counts[1098] > 0 || counts[1123] > 0
}

/// `Player.HasItem(905)` (`Player.cs:56621-56631`): the Coin Gun scan over
/// the full 58 carry slots — the grid PLUS the coin/ammo rows
/// (`inv::INV_SLOTS` = 50 + 4 + 4). The C# keeps all 58 in one array; the
/// port splits them, so the scan walks the three (`research/128 §4.4` —
/// the old `.take(58)` over the 50-slot grid slice never reached 50-57).
fn has_coin_gun(inventory: &[ItemSlot; INV], equip: &inv::EquipSlots) -> bool {
    let carries = |s: &ItemSlot| s.count > 0 && s.kind == 905;
    inventory.iter().any(carries)
        || equip.coins.iter().any(carries)
        || equip.ammo.iter().any(carries)
}

/// `DrawInterface_27_Inventory` → `DrawInventory` → `CreativeMenu.Draw`
/// (`Main.cs:46869-46878`, `:42798`): the Journey powers panel / Creative
/// toggle draws only while the inventory is open, and the layer-11 options
/// stop (`Main.cs:47393-47406`) prevents layer 27 from running at all.
fn journey_draw_visible(inventory_open: bool, options_window_open: bool) -> bool {
    inventory_open && !options_window_open
}

/// `Main.cs:42392` — the Super Cart tick's `hoverItemName`:
/// `Language.GetTextValue((num26 == 1) ? "GameUI.SuperCartDisabled" :
/// "GameUI.SuperCartEnabled")` with `num26 = enabledSuperCart ? 2 : 1`
/// (`:42367`). Not the misc tick's `Lang.inter[58 + num26]` pair (`:42383`).
fn super_cart_hover_label(enabled_super_cart: bool) -> String {
    crate::lang::text(if enabled_super_cart {
        "GameUI.SuperCartEnabled"
    } else {
        "GameUI.SuperCartDisabled"
    })
}

/// `Item.IsAir` (`Item.cs:379-389`: `type <= 0 || stack <= 0`) for the raw
/// `Main.mouseItem`, used by the layer-33 `hoverItemName` gate
/// (`Main.cs:46583`): the hover name, defense and reforge `hoverItemName`
/// texts draw only while no stack rides the cursor. The `MouseDisplayItem`
/// arm (fake cursor + mouse item) is [`mouse_display_item_is_air`].
fn hover_name_cursor_is_air(mouse_item: &ItemSlot) -> bool {
    mouse_item.kind == 0 || mouse_item.count == 0
}

/// `Main.MouseDisplayItem.IsAir` (`Main.cs:3167-3177`): while
/// `FakeCursorItem.Item` is non-air (`FakeCursorItem.cs:13-33` — type and
/// stack clear together, `_type <= 0 || _stack <= 0` is air) it shadows
/// `Main.mouseItem`, so the display item is air only when both are air
/// (`Item.IsAir`, `Item.cs:379-389`).
fn mouse_display_item_is_air(
    mouse_item: &ItemSlot,
    fake_cursor: &crate::banners::FakeCursorItem,
) -> bool {
    (fake_cursor.item_type() <= 0 || fake_cursor.stack() <= 0) && hover_name_cursor_is_air(mouse_item)
}

/// A08-0145 — `Main.MouseDisplayItem` (`Main.cs:3167-3177`) →
/// `FakeCursorItem.Item` (`FakeCursorItem.cs:13-33`): while the banner-claim
/// overlay is armed it shadows `Main.mouseItem`, adds the carried stack
/// (`_stack + (mouseItem.IsAir ? 0 : mouseItem.stack)`), applies `_prefix`,
/// and falls back to the raw mouse item when not armed.
fn mouse_display_item_slot(
    mouse_item: &ItemSlot,
    fake_cursor: &crate::banners::FakeCursorItem,
) -> ItemSlot {
    if fake_cursor.item_type() > 0 {
        let kind = fake_cursor.item_type() as u16;
        let carried = if hover_name_cursor_is_air(mouse_item) {
            0
        } else {
            mouse_item.count
        };
        ItemSlot {
            kind,
            name: crate::registry::name(kind),
            // `_item.stack = _stack + num` (`FakeCursorItem.cs:17,30`).
            count: (fake_cursor.stack() + carried as i32).max(0) as u32,
            prefix: fake_cursor.prefix().max(0) as u16,
        }
    } else {
        *mouse_item
    }
}

/// A08-0144 — `GUIHotbarDrawInner`'s selected-item name (`Main.cs:44737-44743`):
/// `player.inventory[player.selectedItem].AffixName()`, or `Lang.inter[37]`
/// when it is empty. While the cursor stack owns `selectedItem == 58`,
/// `inventory[58]` is `Main.mouseItem.Clone()` (`Player.cs:5125`), i.e.
/// `mouse_item`; otherwise the raw `inventory[selected]` is read.
fn closed_hotbar_selected_label(
    inventory: &[ItemSlot; INV],
    selected: usize,
    mouse_item: &ItemSlot,
    cursor_selected: bool,
) -> String {
    let item = if cursor_selected {
        mouse_item
    } else {
        &inventory[selected]
    };
    if item.kind > 0 {
        crate::lang::prefixed_item_name(item.kind, item.prefix)
    } else {
        crate::lang::inter(37)
    }
}

/// `DrawInterface_33_MouseText`'s `hoverItemName` origin offset under
/// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:46583-46594`):
/// with the box on the `MouseText` call passes `(mouseX + 6, mouseY + 6)`,
/// and `MouseTextInner`'s `x != -1` arm starts at `x + 10` = `mouse + 16`
/// (`Main.cs:20482-20488`) — a `+2,+2` delta over the plain `mouse + 14`
/// origin (`:20482-20483`). The same delta is already folded into
/// `tooltip.rs`'s item-tooltip layout (`hacked_origin`).
fn hover_name_mouse(mouse: Vec2, opaque_box: bool) -> Vec2 {
    if opaque_box {
        Vec2::new(mouse.x + 2.0, mouse.y + 2.0)
    } else {
        mouse
    }
}

/// `ItemSlot.MouseHover`'s air-slot `Main.hoverItemName` labels
/// (`ItemSlot.cs:3178-3263`): the context-based `Lang.inter` names an empty
/// equipment/dye/misc cell stamps, drawn by layer 33 through the
/// pending-mouse-text tail (`Main.cs:46583-46594`). Contexts without an air
/// stamp (grid, coins, ammo, banks, shop, hotbar) return `None`.
/// A08-0362 — the trash arm (`context == 6 && Main.hoverItemName == null`,
/// `ItemSlot.cs:3178-3181`) is dead in the C#: `hoverItemName` is initialized
/// to `""` (`Main.cs:2547`) and reset to `""` before the inventory draws
/// (`Main.cs:46910`), never null, so the empty trash slot shows no label.
fn air_slot_hover_label(hit: inventory::HoverRef) -> Option<String> {
    use inventory::HoverRef as H;
    match hit {
        // `context == 6`: `Lang.inter[3]` never stamps (`hoverItemName == null`
        // is unreachable, A08-0362).
        H::Trash => None,
        // Contexts 8/9: `Lang.inter[12]/[13]/[14]` Helmet/Shirt/Pants for
        // slots 0-2 (armour) and 10-12 (vanity) (`ItemSlot.cs:3221-3234`);
        // context 10: `Lang.inter[9]` Accessory (`:3213-3216`); context 11:
        // `Lang.inter[11] + " " + Lang.inter[9]` ("Social Accessory",
        // `:3217-3220`).
        H::Armor(i) => match i {
            0 | 10 => Some(crate::lang::inter(12)),
            1 | 11 => Some(crate::lang::inter(13)),
            2 | 12 => Some(crate::lang::inter(14)),
            3..=9 => Some(crate::lang::inter(9)),
            13..=19 => Some(format!("{} {}", crate::lang::inter(11), crate::lang::inter(9))),
            _ => None,
        },
        // Context 12 (dye) / 33 (misc dye): `Lang.inter[57]` ("Dye",
        // `ItemSlot.cs:3240-3243`).
        H::Dye(_) | H::MiscDye(_) => Some(crate::lang::inter(57)),
        // Contexts (16 grap., 17 mount, 19 pet, 18 minecart, 20 light pet) map
        // by `MISC_CONTEXT = [19, 20, 18, 17, 16]` (`ItemSlot.cs:3244-3263`).
        H::MiscEquip(i) => Some(crate::lang::inter(match i {
            0 => 92, // context 19: Pet
            1 => 94, // context 20: Light Pet
            2 => 93, // context 18: Minecart
            3 => 91, // context 17: Mount
            4 => 90, // context 16: Grappling Hook
            _ => return None,
        })),
        _ => None,
    }
}

/// `!Item.IsAir` (`Item.cs:385`: `type > 0 && stack > 0`). The pending-mouse-
/// text gates read `HoverItem.type > 0` and the non-empty `hoverItemName`
/// (`Main.cs:46583-46594`), so an empty slot never claims the hover text.
fn slot_non_empty(slot: &ItemSlot) -> bool {
    slot.kind > 0 && slot.count > 0
}

/// A08-0141 — `Main.cs:42767-42773` (`ItemSlot.Handle(ref reforgeItem, 5)` →
/// `ItemSlot.MouseHover`, `ItemSlot.cs:3187-3197`): the non-air reforge slot
/// under the pointer (and `!PlayerInput.IgnoreMouseInterface`) raises
/// `Main.HoverItem` with context 5 and tooltipSlot 0.
fn reforge_hover_slot<'a>(
    reforge: Option<(&'a ItemSlot, u64, f32, bool, bool)>,
    ignore_mouse_interface: bool,
    mouse: Vec2,
    cell: f32,
) -> Option<&'a ItemSlot> {
    if ignore_mouse_interface {
        return None;
    }
    let (slot_item, _, _, _, _) = reforge?;
    (slot_non_empty(slot_item) && inventory::reforge_slot_hit(mouse, cell)).then_some(slot_item)
}

/// `Player.hasRainbowCursor` (`Player.cs:2002`, cleared in `ResetEffects`
/// `:17088`): the item 5075 check. `UpdateVisibleAccessories`
/// (`Player.cs:37092-37144`) walks armour slots 3..9 under the
/// `IsItemSlotUnlockedAndUsable` gate and `!hideVisibleAccessory[i]`
/// (`:37096-37132`), then vanity slots 13..19 under the same
/// `IsItemSlotUnlockedAndUsable(j)` gate (`:37134-37144`),
/// each through `GetEffectiveArmor(i)` (`:5712`) and `UpdateVisibleAccessory`
/// (`:37333-37336`). `ItemIsVisuallyIncompatible`'s visual arms are not
/// modelled in the port (they never reject item 5075: its five gates read
/// shield/back/shoe/balloon slots and the held food/composite arm).
pub(crate) fn has_rainbow_cursor(
    player: Option<&Player>,
    equip: &inv::EquipSlots,
    hide_visible_accessory: &[bool; 10],
) -> bool {
    // A08-0363 — `PlayerFrame` only calls `UpdateVisibleAccessories()` when
    // `!dead` (`Player.cs:36106-36109`) and `Update` clears `hasRainbowCursor`
    // through `ResetEffects` every tick (`:17088`, `:25672`), so a dead
    // player never gets the rainbow cursor recolour.
    if player.is_some_and(|p| p.dead) {
        return false;
    }
    // `if (item.type == 5075) { hasRainbowCursor = true; }` (`Player.cs:37333-37336`):
    // no stack/`IsAir` gate — `GetEffectiveArmor` returns the live `armor[slot]`
    // even for an empty stack when no shared loadout item replaces it.
    let is_rainbow = |slot: &ItemSlot| slot.kind == 5075;
    // `GetEffectiveArmor`: the live slot when non-air, else the first shared
    // favourited loadout item (read off the Player), else the live slot.
    let effective = |i: usize| -> ItemSlot {
        let live = equip.armor.get(i).copied().unwrap_or(EMPTY_SLOT);
        if slot_non_empty(&live) {
            live
        } else if let Some(p) = player {
            p.get_effective_armor(i).0
        } else {
            live
        }
    };
    for i in 3..10 {
        if hide_visible_accessory.get(i).copied().unwrap_or(false) {
            continue;
        }
        if player.is_some_and(|p| !p.is_item_slot_unlocked_and_usable(i)) {
            continue;
        }
        if is_rainbow(&effective(i)) {
            return true;
        }
    }
    for i in 13..20 {
        if player.is_some_and(|p| !p.is_item_slot_unlocked_and_usable(i)) {
            continue;
        }
        if is_rainbow(&effective(i)) {
            return true;
        }
    }
    false
}

/// c2538 — the void vault's favourite bit for the hovered bank slot.
/// `ItemSlot.MouseHover` clones the item including `favorited`
/// (`ItemSlot.cs:3195`), and context 32 (`player.chest == -5`) is the only
/// bank context whose items can favorite (`canFavoriteAt[32]`, `ItemSlot.cs:361`),
/// so `bank_favorites` feeds `HoverFlags.favorited` and the `Lang.tip[56]/[57]`
/// rows (`Main.cs:21054-21065`). Other banks keep `false`.
fn bank_hover_favorited(
    open_chest: i32,
    index: usize,
    bank_favorites: Option<&[bool; crate::bank::BANK_SLOTS]>,
) -> bool {
    open_chest == -5
        && bank_favorites.is_some_and(|bits| bits.get(index).copied().unwrap_or(false))
}

/// W4-f28 — the shop price row's session inputs (`draw_hud`'s
/// `shop_tooltip` param): `ItemSlot.ShiftInUse` (`ItemSlot.cs:328-338`)
/// and the `Main.shopSellbackHelper` memo (`Main.cs:1876`).
pub struct ShopTooltipState<'a> {
    pub shift_in_use: bool,
    pub sellback: &'a crate::shop::SellbackHelper,
}
    // S1-W4-g81 residuals + W4-g86 research/244 phase 1 —
    // `DrawInterface_40_InteractItemIcon` (`Main.cs:46201-46280`): the
    // cursor-side item icon. Layer 40 draws AFTER the cursor (36) /
    // debug (37) / carried head (38) / mouse-over (39) — the layer list
    // `:46053-46075` — so the block rides after `cursor::draw` above (the
    // e19-draw_override compose-note: the icon overlays whatever cursor is
    // on screen, override or normal). The wiring/mining tools' latch
    // (`Player.cs:46756-46760`/`:45620-45624`) arms `icon_enabled` in reach;
    // the cache linger draws the last kind for 10 frames after the tool
    // leaves reach (`:46227`'s `_itemIconCacheTime > 0 && mouseItem.type < 1`).
    // The icon rides `ItemSlot.DrawItemIcon` at context 21, sizeLimit 9999
    // (no clamp), centred on `mouse + (10 + Push, 10 + Push) +
    // hitbox.Size()*cursorScale/2` (`:46254-46257`).
    //
    // The ID-override arm (g81's declared gap, NOW PORTED — `:46221-46224`):
    // `cursorItemIconID != 0` REPLACES the held kind (the tile-hover decode /
    // the ItemCheck head's bait/solution id). The override forces
    // `currentColor = White, color = default` (`:46239-46243`), Push offsets
    // the icon (`:46254`), Reversed flips it (`:46248-46251`), Text draws
    // `MouseText(Text, 0, 0)` (`:46267-46270`). The `!flag` linger path swaps
    // the cached kind with the live ID around the draw (`:46232-46236`/
    // `:46276-46279`) - the swap-back leaves the field unchanged, so the
    // port draws `num` in both lanes (the cache id is never drawn).
    //
    // DEFERRED halves (documented, no feed exists on this branch): the
    // UsingBiomeTorches 8/966 swap (`:46209-46220` — needs the player's
    // zones at draw, the light-feed precedent computes it sim-side), the
    // TryGetAmmo sub-icon (`:46258-46265` — FindPaintOrCoating
    // + the FlexibleTileWand system), the painted-held overlay
    // (`:46271-46275` — the port's ItemSlot carries no per-item color),
    // ItemSlot.GetItemLight (`:46246`) and the held-slot GetAlpha/GetColor
    // (`:46237-46238` — the port draws the icon plain white, the g81
    // stand-in kept).

/// Maps an `inventory::HoverRef` (which panel the pointer is over) to the item it
/// holds, so the tooltip layer can show its name.
fn hover_item_for<'a>(
    equip: &'a inv::EquipSlots,
    inventory: &'a [ItemSlot; INV],
    hit: inventory::HoverRef,
    bank: Option<&'a [ItemSlot]>,
) -> Option<&'a ItemSlot> {
    use inventory::HoverRef as H;
    match hit {
        H::Grid(i) => inventory.get(i),
        H::Bank(i) => bank.and_then(|b| b.get(i)),
        // The buttons carry no item: the tooltip stays off.
        H::BankButton(_) => None,
        // `Main.cs:42550-42554`: the tick replaces the slot's tooltip with
        // `Lang.inter[59]` / `[60]` ("Visible" / "Hidden"), so no item text.
        H::HideAccessory(_) => None,
        // The misc-page ticks replace the tooltip too (`Main.cs:42383`,
        // `Lang.inter[58 + num26]`).
        H::HideMisc(_) | H::SuperCart => None,
        // The quick-stack/sort buttons carry no item (`Main.cs:42957-42961`,
        // `:41893-41896` — the MouseText labels are drawn separately).
        H::QuickStackButton | H::SortButton => None,
        H::Coin(i) => equip.coins.get(i),
        H::Ammo(i) => equip.ammo.get(i),
        H::Armor(i) => equip.armor.get(i),
        H::Dye(i) => equip.dye.get(i),
        H::MiscEquip(i) => equip.misc_equips.get(i),
        H::MiscDye(i) => equip.misc_dyes.get(i),
        H::Trash => Some(&equip.trash),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-f28 salvage (research/128 §4.4): `Player.HasItem(905)`
    /// (`Player.cs:56621-56631`) scans 58 slots — the grid plus the coin
    /// (50-53) and ammo (54-57) rows. A Coin Gun parked in a coin or ammo
    /// cell must satisfy the coin-damage gate; the old `.take(58)` over
    /// the 50-slot grid slice missed them. An empty stack never counts.
    #[test]
    fn w4_f28_the_coin_gun_scan_covers_the_coin_and_ammo_rows() {
        let grid: [ItemSlot; INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut equip = inv::EquipSlots::empty();
        assert!(!has_coin_gun(&grid, &equip), "no coin gun anywhere");
        // Coin cell 50 (`inv::coin_slot_index(0)`).
        equip.coins[0] = ItemSlot { kind: 905, name: "", count: 1, prefix: 0 };
        assert!(has_coin_gun(&grid, &equip), "the coin row is slot 50");
        assert_eq!(crate::inv::coin_slot_index(0), 50);
        // Ammo cell 57 (`inv::ammo_slot_index(3)`).
        equip.coins[0] = ItemSlot { kind: 0, name: "", count: 0, prefix: 0 };
        equip.ammo[3] = ItemSlot { kind: 905, name: "", count: 1, prefix: 0 };
        assert!(has_coin_gun(&grid, &equip), "the ammo row is slot 57");
        assert_eq!(crate::inv::ammo_slot_index(3), 57);
        // stack == 0 does not count (`inventory[i].stack > 0`).
        equip.ammo[3].count = 0;
        assert!(!has_coin_gun(&grid, &equip));
        // The grid arm still works.
        let mut grid = grid;
        grid[25] = ItemSlot { kind: 905, name: "", count: 1, prefix: 0 };
        assert!(has_coin_gun(&grid, &equip));
        assert_eq!(crate::inv::INV_SLOTS, 58);
    }

    /// W4-g86 research/244 phase 1 — the layer-40 override precedence
    /// (`Main.cs:46221-46231`), through the PRODUCTION selector
    /// `interact_icon::layer40_selection`: a lit `cursorItemIconID` (6135)
    /// REPLACES the held kind (509) even with an empty held slot; ID 0 falls
    /// back to the held kind; the live gate needs `enabled && num != 0 &&
    /// MouseDisplayItem.IsAir`; the linger (`!flag`) gate draws the LIVE `num`
    /// (the cache id is only swapped into `cursorItemIconID` around the
    /// draw); layer 33 zeroes `mouseItem.type` when `stack <= 0`
    /// (`Main.cs:46579-46582`), so an empty stack of a real kind lingers;
    /// negative ids (the sign arm's -1 sentinel) draw nothing.
    #[test]
    fn w4_g86_the_layer40_id_override_beats_the_held_kind() {
        let air = EMPTY_SLOT;
        let carried = ItemSlot { kind: 9, count: 3, ..EMPTY_SLOT };
        let empty_stack = ItemSlot { kind: 40, count: 0, ..EMPTY_SLOT };
        // The altar hover (ID 6135) overrides a held Copper Pickaxe (1).
        assert_eq!(
            interact_icon::layer40_selection(true, 6135, 1, &air, (0, 0), true),
            Some((6135, true)),
            "the override replaces the held kind (:46221-46224)"
        );
        // The override fires with an EMPTY held slot — the C# num comes
        // from the ID, not the stack.
        assert_eq!(
            interact_icon::layer40_selection(true, 1293, 0, &air, (0, 0), true),
            Some((1293, true))
        );
        // ID 0: the held kind is the icon (the g81 held-kind arm).
        assert_eq!(
            interact_icon::layer40_selection(true, 0, 509, &air, (0, 0), true),
            Some((509, true))
        );
        // The live gate: disabled → no live icon even with a lit ID…
        assert_eq!(
            interact_icon::layer40_selection(false, 6135, 1, &air, (0, 0), true),
            None
        );
        // …a carried cursor stack (MouseDisplayItem NOT air) → same.
        assert_eq!(
            interact_icon::layer40_selection(true, 6135, 1, &carried, (0, 0), false),
            None
        );
        // An empty held slot with ID 0 draws nothing (num == 0).
        assert_eq!(
            interact_icon::layer40_selection(true, 0, 0, &air, (0, 0), true),
            None
        );
        // The linger (`cacheTime > 0`, mouse type < 1, live gate shut) draws
        // the LIVE `num`, not the cached id (the swap is net-zero).
        assert_eq!(
            interact_icon::layer40_selection(false, 6135, 1, &air, (509, 7), true),
            Some((6135, false)),
            "the linger draws the live kind (the cache id is never drawn)"
        );
        // Layer 33 zeroes `mouseItem.type` at `stack <= 0` (`Main.cs:46579-
        // 46582`) before layer 40 reads `type < 1` (`:46227`), so an empty
        // stack of a real kind lingers too (live gate shut — disabled).
        assert_eq!(
            interact_icon::layer40_selection(false, 0, 1, &empty_stack, (509, 7), true),
            Some((1, false))
        );
        // A carried cursor stack kills the linger too.
        assert_eq!(
            interact_icon::layer40_selection(false, 0, 1, &carried, (509, 7), false),
            None
        );
        // The sign arm's -1 sentinel: enabled, non-zero num — but `num > 0`
        // (:46252) refuses the draw.
        assert_eq!(
            interact_icon::layer40_selection(true, -1, 1, &air, (0, 0), true),
            None
        );
        // An armed FakeCursorItem (`MouseDisplayItem` not air, `Main.cs:3167-3177`)
        // closes the live lane even with an air mouse item.
        assert_eq!(
            interact_icon::layer40_selection(true, 6135, 1, &air, (0, 0), false),
            None
        );
    }

    /// W4-g86 research/244 phase 1 — the Reversed UV mirror
    /// (`Main.cs:46247-46264`, `SpriteEffects.FlipHorizontally`): the
    /// production pass mirrors the preview UV through
    /// `player_layers::flip_uv` — the U pair swaps, the V pair and the quad
    /// size stay.
    #[test]
    fn w4_g86_the_reversed_flag_mirrors_the_icon_uv() {
        let uv = [0.1f32, 0.2, 0.3, 0.4];
        let mirrored = crate::render::player_layers::flip_uv(uv, true);
        assert_eq!(mirrored, [0.3, 0.2, 0.1, 0.4]);
        // A double mirror is the identity (the per-frame Reversed clear
        // never lets a stale flip survive two frames); Reversed off keeps uv.
        assert_eq!(crate::render::player_layers::flip_uv(mirrored, true), uv);
        assert_eq!(crate::render::player_layers::flip_uv(uv, false), uv);
        // The production draw call site uses the same helper.
        let src = include_str!("interact_icon.rs");
        assert!(src.contains("flip_uv(uv, icon_reversed)"), "production mirror");
    }

    /// W4-g86 research/244 phase 1 — the Push offset (`Main.cs:46254-46257`,
    /// `num3 = 10 + cursorItemIconPush`): the icon centre rides
    /// `mouse + (10 + Push) + hitbox*cursorScale/2`. The pole's bait arm
    /// pushes 6; the solution arm pushes 10; the tool latch keeps Push 0.
    /// Calls the PRODUCTION `interact_icon::icon_center_pushed`.
    #[test]
    fn w4_g86_the_push_offsets_the_icon_base_10() {
        let mouse = [100.0f32, 200.0];
        // 20x20 hitbox at cursorScale 1: mouse + (10 + push) + 10.
        assert_eq!(
            interact_icon::icon_center_pushed(mouse, 20.0, 20.0, 1.0, 0),
            (120.0, 220.0)
        );
        assert_eq!(
            interact_icon::icon_center_pushed(mouse, 20.0, 20.0, 1.0, 6),
            (126.0, 226.0)
        );
        assert_eq!(
            interact_icon::icon_center_pushed(mouse, 20.0, 20.0, 1.0, 10),
            (130.0, 230.0)
        );
        // cursorScale 2: mouse + 16 + 20 = 136 / 236.
        assert_eq!(
            interact_icon::icon_center_pushed(mouse, 20.0, 20.0, 2.0, 6),
            (136.0, 236.0)
        );
    }

    /// The corner chat's row anchor (`RemadeChatMonitor.cs:84`):
    /// `(88, screenHeight - 30 - 28 - row*22)` — x=88, the newest row 58 px
    /// above the bottom edge, each older row 22 px higher. The input line
    /// sits at `(88, screenHeight - 30)` (`Main.cs:42073`; the `Text_Back`
    /// strip at `:42037-42057`), so row 0 is one 28 px gap above it.
    #[test]
    fn the_chat_rows_anchor_at_the_csharp_constants() {
        let screen_y = 900.0;
        assert_eq!(chat_row_anchor(screen_y, 0), Vec2::new(88.0, 842.0));
        assert_eq!(chat_row_anchor(screen_y, 1), Vec2::new(88.0, 820.0));
        assert_eq!(chat_row_anchor(screen_y, 9), Vec2::new(88.0, 644.0));
        // The literal C# arithmetic: screenHeight - 30 - 28 - num5 * 22.
        for row in 0..10usize {
            assert_eq!(
                chat_row_anchor(screen_y, row).y,
                screen_y - 30.0 - 28.0 - row as f32 * 22.0
            );
        }
        // The closed-chat draw reads the always-visible set: a fresh line
        // draws with the input closed (the regression — the old guard
        // returned before the log walk when `!chat.open`).
        let mut chat = crate::chat::ChatMonitor::default();
        chat.new_text("corner line", [255, 255, 255]);
        assert!(!chat.open);
        assert_eq!(chat.visible_lines(chat.open).count(), 1);
    }

    /// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:335-346`,
    /// over `ShadowDirections` `:30-35`): the four shadow directions at the
    /// default spread 2 — the chat rows and the input line draw all four (K8-14).
    #[test]
    fn the_chat_shadow_ring_is_the_four_side_two_px_set() {
        assert_eq!(
            CHAT_SHADOW,
            [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]]
        );
    }

    #[test]
    fn in_rect_is_inclusive_exclusive_like_rectangle_contains() {
        // `UIElement.cs:354-357`: `Rectangle.Contains` includes the left/top
        // edges and excludes the right/bottom. (Moved with the code from
        // `crafting.rs`'s `rect_hover` test — the helper it pinned is now this
        // shared function.)
        let r = [10.0, 20.0, 40.0, 46.0];
        assert!(in_rect(Vec2::new(10.0, 20.0), r));
        assert!(in_rect(Vec2::new(49.9, 65.9), r));
        assert!(!in_rect(Vec2::new(50.0, 30.0), r));
        assert!(!in_rect(Vec2::new(30.0, 66.0), r));
        assert!(!in_rect(Vec2::new(9.9, 30.0), r));
        assert!(!in_rect(Vec2::new(30.0, 19.9), r));
    }

    /// BUG-06: the death screen's respawn countdown — the `Main.DrawDeathText`
    /// tail (`Main.cs:46549-46553`): the seconds value appears once the timer
    /// is above 1 (`(int)(1 + timer/60)`) through `Game.RespawnInSuffix`
    /// (en-US `"{0}"` — the bare seconds, no prefix; `RespawnInPrefix` is
    /// `""`), and a spent timer draws none. Calls the PRODUCTION builder
    /// `respawn_countdown_line` that `draw_death_screen` uses.
    #[test]
    fn bug_06_the_death_screen_renders_the_respawn_seconds() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The >1 gate (`:46549`): the last tick and a spent timer draw none.
        assert_eq!(respawn_countdown_line(1), None, "the last tick draws nothing");
        assert_eq!(respawn_countdown_line(0), None, "the spent timer draws nothing");
        // `1 + timer / 60` (`:46552`) resolved through the en-US suffix.
        assert_eq!(respawn_countdown_line(60).as_deref(), Some("2"));
        assert_eq!(respawn_countdown_line(600).as_deref(), Some("11"));
        assert_eq!(respawn_countdown_line(119).as_deref(), Some("2"));
        // No "Respawn in" prefix: C# draws the bare `Game.RespawnInSuffix`.
        assert!(!respawn_countdown_line(600).unwrap().contains("Respawn in"));
    }

    /// W4-c46 - `Player.GetDeathAlpha` (`Player.cs:54917-54932`): the death
    /// text's fade colour from `immuneAlpha` (the `Color.Transparent` base —
    /// every `DrawInterface_35_YouDied` call passes it). The `(int)` casts
    /// truncate the double products; the alpha clamps 0..=255. Written NOT
    /// run (code-only mode).
    #[test]
    fn w4_c46_the_death_alpha_truncates_the_immune_fade() {
        // The death moment: immuneAlpha 0 → fully transparent.
        assert_eq!(death_alpha(0), [0.0, 0.0, 0.0, 0.0]);
        // One UpdateDead tick (+2): r=(int)1.8=1, g=b=(int)1.0=1, a=(int)0.8=0.
        assert_eq!(
            death_alpha(2),
            [1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0]
        );
        // The full fade (255): r=(int)229.5=229, g=b=127, a=(int)102.0=102.
        assert_eq!(
            death_alpha(255),
            [229.0 / 255.0, 127.0 / 255.0, 127.0 / 255.0, 102.0 / 255.0]
        );
        // Mid-fade (128): r=(int)115.2=115, g=b=64, a=(int)51.2=51.
        assert_eq!(
            death_alpha(128),
            [115.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 51.0 / 255.0]
        );
    }

    /// BUG-06b: the death screen's row arithmetic (`Main.cs:46488-46559`) -
    /// the broadcast 60 px above the midpoint, the coins line 50 px below it
    /// (then `-26`), the skip prompt sliding 70 → 20 px below the broadcast,
    /// and the countdown 70 px below whatever came before it.
    #[test]
    fn bug_06b_the_death_rows_walk_the_c_sharp_num() {
        let mid = 450.0;
        // No coins, no skip, a live timer: broadcast -60, countdown +10.
        let l = death_layout(900.0, 0, 600, 0);
        assert_eq!(l.broadcast_y, mid - 60.0);
        assert_eq!(l.coins_y, None);
        assert_eq!(l.prompt_y, None);
        assert_eq!(l.countdown_y, Some(mid + 10.0));
        // Coins: the line at -10 and the countdown 24 px lower than without.
        let l = death_layout(900.0, 5, 600, 0);
        assert_eq!(l.coins_y, Some(mid - 10.0));
        assert_eq!(l.countdown_y, Some(mid + 34.0));
        // The skip prompt at frame 0 sits 70 px below the broadcast and pushes
        // the countdown down with it; at frame 60 it has slid to 20 px.
        let l = death_layout(900.0, 0, 600, 1);
        // `num` starts at -60 and the slide adds `Remap(num4,0,1,70,20)*num4`
        // on top of it: ~1.15 px on the first frame, 20 by frame 60.
        assert!((l.prompt_y.unwrap() - (mid - 58.846_7)).abs() < 1e-3);
        assert!((l.countdown_y.unwrap() - (mid + 11.153_3)).abs() < 1e-3);
        assert_eq!(l.prompt_alpha, 1.0 / 60.0);
        let l = death_layout(900.0, 0, 600, 60);
        assert_eq!(l.prompt_y, Some(mid - 40.0));
        assert_eq!(l.countdown_y, Some(mid + 30.0));
        assert_eq!(l.prompt_alpha, 1.0);
        // BUG-35: `num5 = Remap(frames, 0, 30, 0.5, 0)^2` is clamped past
        // frame 30, so the prompt settles at `(1 + 0) * 0.7` — it does not
        // keep growing (`Main.cs:46518`, `Utils.cs:345`).
        assert_eq!(l.prompt_scale, 0.7);
        assert_eq!(death_layout(900.0, 0, 600, 30).prompt_scale, 0.7);
        // The spent timer draws no countdown at all.
        assert_eq!(death_layout(900.0, 0, 1, 0).countdown_y, None);
    }

    /// A08-0132 — `Main.DrawInterface_35_YouDied` (`Main.cs:46496-46510`): the
    /// `LocalPlayer.spectating >= 0` arm skips the big death broadcast and the
    /// dropped-coins line and only adds `num += 24f`, so the skip prompt and
    /// the countdown sit 24 px lower than the non-spectating layout.
    #[test]
    fn a08_0132_death_layout_spectating_skips_broadcast_and_coins() {
        let mid = 450.0;
        // Non-spectating: broadcast visible, coins line at -10.
        let normal = death_layout(900.0, 5, 600, 0);
        assert!(normal.broadcast_visible);
        assert_eq!(normal.coins_y, Some(mid - 10.0));
        // Spectating: no broadcast, no coins line, num = -60 + 24 = -36.
        let spec = death_layout_for(900.0, 5, 600, 0, true);
        assert!(!spec.broadcast_visible);
        assert_eq!(spec.coins_y, None);
        assert_eq!(spec.broadcast_y, mid - 60.0);
        // Countdown: num = -36 + 70 = 34 → mid + 34.
        assert_eq!(spec.countdown_y, Some(mid + 34.0));
        // Prompt at frame 60: num = -36 + 20 = -16 → mid - 16.
        let prom = death_layout_for(900.0, 0, 600, 60, true);
        assert_eq!(prom.prompt_y, Some(mid - 16.0));
        // Countdown after the slid prompt: num = -36 + 20 + 70 = 54.
        assert_eq!(prom.countdown_y, Some(mid + 54.0));
        assert_eq!(prom.prompt_alpha, 1.0);
        // The wrapper keeps the non-spectating arm.
        assert!(death_layout(900.0, 0, 600, 0).broadcast_visible);
    }

    /// BUG-06b: the skip prompt's two ramps (`Main.cs:46517-46523`) and the
    /// localized label — `Game.RespawnSkip` carries the `{InputTrigger_Jump}`
    /// glyph tag the C# resolves through `ChatManager.ParseMessage`; the port
    /// substitutes its default jump key.
    #[test]
    fn bug_06b_the_respawn_skip_prompt_ramps_and_names_the_jump_key() {
        // `num4 = Remap(frames, 0, 60, 0, 1)` and `num5 = Remap(frames, 0, 30,
        // 0.5, 0)^2` — the alpha reaches 1 at frame 60, the pulse dies at 30.
        assert_eq!(respawn_skip_ramp(0), (0.0, 0.25));
        assert_eq!(respawn_skip_ramp(30), (0.5, 0.0));
        // `Utils.Remap` defaults to `clamped: true` (`Utils.cs:345`), so frame
        // 60 is the cap: `num4` stays 1 and `num5` stays 0 from there on.
        assert_eq!(respawn_skip_ramp(60), (1.0, 0.0));
        let (alpha_mid, pulse_mid) = respawn_skip_ramp(15);
        assert!((alpha_mid - 0.25).abs() < 1e-6);
        assert!((pulse_mid - 0.0625).abs() < 1e-6, "0.25^2 at the midpoint");
        // The row slides 70 -> 20 px below the broadcast as the ramp fills.
        assert_eq!(remap(0.0, 0.0, 1.0, 70.0, 20.0), 70.0);
        assert_eq!(remap(1.0, 0.0, 1.0, 70.0, 20.0), 20.0);

        // The label follows the bound jump key: `{InputTrigger_Jump}` resolves
        // from `PlayerInput`'s live `Jump` bind through the global substitution
        // (`Lang.cs:146-165`, `Main.cs:46522-46524`), defaulting to "Space".
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let jump = crate::input_map::Action::Jump.index();
        crate::lang::refresh_global_substitutions(&app);
        assert_eq!(respawn_skip_text(), "Space to skip");
        app.settings.keybinds[jump] = "F".into();
        crate::lang::refresh_global_substitutions(&app);
        assert_eq!(respawn_skip_text(), "F to skip");
        app.settings.keybinds[jump] = "Space".into();
        crate::lang::refresh_global_substitutions(&app);
        assert_eq!(respawn_skip_text(), "Space to skip");
    }

    /// BUG-35: the death screen's text must not grow without bound. The skip
    /// prompt's two ramps are `Utils.Remap` calls with the C# default
    /// `clamped: true` (`Utils.cs:345-348`), so both saturate: `num4` at 1 past
    /// frame 60 (alpha and the 70 → 20 px slide stop) and `num5` at 0 past
    /// frame 30 (the pulse settles at the base scale). Witnesses the vanilla
    /// curve at 0 / 60 / 600 / 100000 frames — the pre-fix unclamped port let
    /// the scale and the row keep moving forever.
    #[test]
    fn bug_35_the_death_text_scale_is_clamped() {
        let mid = 450.0;
        // Frame 0: the counter has not been incremented yet (the C# does
        // `_framesWithRespawnSkipAvailable++` before the Remap), so no prompt
        // row exists; only the broadcast and countdown are laid out.
        let l = death_layout(900.0, 0, 600, 0);
        assert_eq!(l.prompt_y, None);
        assert_eq!(l.prompt_alpha, 0.0);
        assert_eq!(l.countdown_y, Some(mid + 10.0));
        // Frame 1, the first drawn prompt: the pulse starts at ~1.25x (from
        // `num5 = 0.5`), so the scale rides just under 0.875.
        let first = death_layout(900.0, 0, 600, 1);
        assert!(
            (first.prompt_scale - 0.863_528).abs() < 1e-3,
            "frame-1 pulse: {}",
            first.prompt_scale
        );
        // Frame 60: fully faded in, pulse gone, row slid to its 20 px stop.
        let l = death_layout(900.0, 0, 600, 60);
        assert_eq!(l.prompt_alpha, 1.0);
        assert_eq!(l.prompt_scale, 0.7);
        assert_eq!(l.prompt_y, Some(mid - 40.0));
        assert_eq!(l.countdown_y, Some(mid + 30.0));
        // Frames 600 / 100000: exactly the frame-60 values — no scale growth
        // and no vertical drift.
        for frames in [600, 100_000] {
            let l = death_layout(900.0, 0, 600, frames);
            assert_eq!(l.prompt_alpha, 1.0, "alpha at {frames}");
            assert_eq!(l.prompt_scale, 0.7, "scale at {frames}");
            assert_eq!(l.prompt_y, Some(mid - 40.0), "prompt y at {frames}");
            assert_eq!(l.countdown_y, Some(mid + 30.0), "countdown y at {frames}");
        }
        // The saturation lives in the ramp itself (the `Utils.Remap` clamp),
        // not in a post-hoc min inside the draw.
        assert_eq!(respawn_skip_ramp(600), (1.0, 0.0));
        assert_eq!(respawn_skip_ramp(100_000), (1.0, 0.0));
    }

    /// BUG-08: the `Main.invasionProgressIcon` dispatch (`Main.cs:49074-49115`)
    /// — each of the seven icons maps to its own `Extra` sheet and its own
    /// `* 0.5f` plate colour, and the unmapped default is `Extra[9]` with an
    /// empty label and the untouched `Color.White`.
    ///
    /// The table is pinned against the C# — note in particular that icon `5`
    /// is the **Frost Legion** (`Lang.inter[87]`) and icon `6` the **Pirate
    /// Invasion** (`Lang.inter[86]`); the pre-BUG-08 draw had those two labels
    /// swapped and had no Martian row at all.
    #[test]
    fn bug_08_the_icon_dispatch_matches_the_source_table() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Sentinel `Extra` slots: the `width` identifies the index
        // (`INVASION_ICON_EXTRAS` = Extra[7, 8, 9, 10, 11, 12, 79]).
        let mut lookups = assets::Lookups::default();
        for (i, slot) in lookups.invasion_icons.iter_mut().enumerate() {
            *slot = Some(tr_render::SheetRect {
                x: i as u32 * 1000,
                y: i as u32 * 100,
                width: (i as u32 + 1) * 10,
                height: 10,
                plain_frame: (0, 0),
            });
        }
        // (icon, Extra sheet name, Extra index, Lang.inter row or DD2 key,
        //  the plate RGB before the `* 0.5f`).
        let rows: [(i32, &str, usize, Option<usize>, [u8; 3]); 7] = [
            (1, "Extra_8", 1, Some(83), [64, 109, 164]),   // Frost Moon
            (2, "Extra_12", 5, Some(84), [112, 86, 114]),  // Pumpkin Moon
            (3, "Extra_79", 6, None, [88, 0, 160]),        // Old One's Army, DD2 key
            (7, "Extra_10", 3, Some(85), [165, 160, 155]), // Martian Madness
            (6, "Extra_11", 4, Some(86), [148, 122, 72]),  // Pirate Invasion
            (5, "Extra_7", 0, Some(87), [173, 135, 140]),  // Frost Legion
            (4, "Extra_9", 2, Some(88), [94, 72, 131]),    // Goblin Army
        ];
        for (icon, sheet_name, extra_idx, inter, rgb) in rows {
            assert!(
                assets::INVASION_ICON_EXTRAS.contains(&sheet_name),
                "icon {icon}: {sheet_name} must be packed into the atlas"
            );
            let (sheet, label, plate) = invasion_group(&lookups, icon);
            assert_eq!(
                sheet.map(|s| s.width),
                Some((extra_idx as u32 + 1) * 10),
                "icon {icon}: `{sheet_name}` is Extra index {extra_idx}"
            );
            let expected_label = match inter {
                Some(n) => crate::lang::inter(n),
                None => crate::lang::text("DungeonDefenders2.InvasionProgressTitle"),
            };
            assert_eq!(label, expected_label, "icon {icon} ({sheet_name}): the label row");
            // `new Color(r, g, b) * 0.5f` truncates every channel.
            let expected = color::tint(color::mul([rgb[0], rgb[1], rgb[2], 255], 0.5));
            assert_eq!(plate, expected, "icon {icon} ({sheet_name}): the plate colour");
        }
        // The default arm: `Extra[9]` (index 2), "", and `Color.White`
        // WITHOUT the halving (`:49071-49073`).
        let (default_sheet, default_label, default_color) = invasion_group(&lookups, 0);
        assert_eq!(default_sheet.map(|s| s.width), Some(30), "the default is Extra[9]");
        assert_eq!(default_label, "", "the default label is empty");
        assert_eq!(default_color, [1.0, 1.0, 1.0, 1.0], "the default is White");
    }

    /// BUG-08: the two gates that close `Main.DrawInvasionProgress`
    /// (`Main.cs:49033` and `:49066`) - with `invasionProgress == -1` or a
    /// zero alpha the function returns before drawing anything, which is what
    /// stops the panel from being permanently on screen.
    #[test]
    fn bug_08_the_bar_is_gated_on_progress_and_alpha() {
        // `Main.invasionProgress == -1` -> nothing (`:49033`), whatever the
        // alpha says.
        assert_eq!(invasion_bar_alpha(-1, 1.0), None);
        assert_eq!(invasion_bar_alpha(-1, 0.5), None);
        // `if (Main.invasionProgressAlpha <= 0f) return;` (`:49066`).
        assert_eq!(invasion_bar_alpha(50, 0.0), None);
        assert_eq!(invasion_bar_alpha(50, -0.3), None);
        // The clamp to `0..=1` (`:49062-49065`) and the live arm.
        assert_eq!(invasion_bar_alpha(50, 1.7), Some(1.0));
        assert_eq!(invasion_bar_alpha(50, 0.4), Some(0.4));
        assert_eq!(invasion_bar_alpha(0, 1.0), Some(1.0), "a zero-point bar still draws");
    }

    /// c2529 — `hasRainbowCursor` (`Player.cs:2002`) is only set for the slots
    /// `UpdateVisibleAccessories` (`Player.cs:37092-37144`) walks: 3..9 need
    /// `!hideVisibleAccessory[i]`, 13..19 need `IsItemSlotUnlockedAndUsable(j)`
    /// (`:37136`), and `miscEquips` is never
    /// scanned (`UpdateVisibleAccessory`'s 5075 arm `:37333-37336`). The old
    /// inline scan covered every armor slot (hidden included) plus misc equips.
    #[test]
    fn c2529_the_rainbow_cursor_skips_hidden_accessories_and_misc_equips() {
        let mut equip = inv::EquipSlots::empty();
        let mut hide = [false; 10];
        let rainbow = ItemSlot { kind: 5075, name: "", count: 1, prefix: 0 };
        equip.armor[3] = rainbow;
        assert!(has_rainbow_cursor(None, &equip, &hide), "visible functional accessory");
        hide[3] = true;
        assert!(
            !has_rainbow_cursor(None, &equip, &hide),
            "`!hideVisibleAccessory[i]` gate (`Player.cs:37129-37132`)"
        );
        hide[3] = false;
        // Vanity accessory slot 13 has no hide gate, but the slot-18/19
        // unlock gate (`:37136`) still applies (`IsItemSlotUnlockedAndUsable`).
        equip.armor[3] = EMPTY_SLOT;
        equip.armor[13] = rainbow;
        hide[9] = true;
        assert!(has_rainbow_cursor(None, &equip, &hide), "vanity 13 always counts");
        // Some(player) witness: a fresh player has no Demon Heart / Master
        // mode, so slots 18 and 19 are locked and skipped (`:37136`).
        let world = tr_core::world::World::new("t".into(), 64, 800);
        let p = Player::spawn(&world);
        equip.armor[13] = EMPTY_SLOT;
        equip.armor[19] = rainbow;
        assert!(
            !has_rainbow_cursor(Some(&p), &equip, &hide),
            "slot 19 needs Master mode (`:37136`)"
        );
        equip.armor[19] = EMPTY_SLOT;
        equip.armor[18] = rainbow;
        assert!(
            !has_rainbow_cursor(Some(&p), &equip, &hide),
            "slot 18 needs the Demon Heart + expert (`:37136`)"
        );
        equip.armor[18] = EMPTY_SLOT;
        equip.armor[13] = rainbow;
        assert!(
            has_rainbow_cursor(Some(&p), &equip, &hide),
            "slot 13 is unlocked and usable on a fresh player"
        );
        equip.armor[13] = EMPTY_SLOT;
        // miscEquips is a separate C# array; it never fed UpdateVisibleAccessory.
        equip.armor[13] = EMPTY_SLOT;
        equip.misc_equips[0] = rainbow;
        assert!(!has_rainbow_cursor(None, &equip, &hide), "misc_equips is not armor[]");
        // `UpdateVisibleAccessory` checks `item.type == 5075` with no stack
        // gate (`Player.cs:37333-37336`): an empty stack of type 5075 still
        // sets `hasRainbowCursor` (GetEffectiveArmor returns the live slot).
        equip.misc_equips[0] = EMPTY_SLOT;
        equip.armor[3] = ItemSlot { count: 0, ..rainbow };
        assert!(has_rainbow_cursor(None, &equip, &hide));
    }

    /// A08-0363 — `PlayerFrame` skips `UpdateVisibleAccessories()` while dead
    /// (`Player.cs:36106-36109`) and `ResetEffects` clears `hasRainbowCursor`
    /// (`:17088`), so a dead player with the Rainbow Cursor equipped keeps the
    /// ordinary cursor colour.
    #[test]
    fn a08_0363_rainbow_cursor_inactive_when_dead() {
        let world = tr_core::world::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&world);
        let mut equip = inv::EquipSlots::empty();
        let hide = [false; 10];
        equip.armor[3] = ItemSlot { kind: 5075, name: "", count: 1, prefix: 0 };
        assert!(has_rainbow_cursor(Some(&p), &equip, &hide), "alive player gets the rainbow cursor");
        p.dead = true;
        assert!(
            !has_rainbow_cursor(Some(&p), &equip, &hide),
            "`if (!dead) UpdateVisibleAccessories()` (`Player.cs:36106-36109`)"
        );
    }

    /// c2538 — the void vault (`player.chest == -5`, context 32) is the only
    /// bank context that can favorite (`ItemSlot.cs:361`), and `MouseHover`
    /// clones the item including `favorited` (`ItemSlot.cs:3195`), so the
    /// `bank_favorites` bit reaches `HoverFlags.favorited` (`Main.cs:21054-21065`).
    #[test]
    fn c2538_the_vault_favourite_bit_reaches_the_hover_flags() {
        let mut fav = [false; crate::bank::BANK_SLOTS];
        fav[7] = true;
        assert!(bank_hover_favorited(-5, 7, Some(&fav)));
        assert!(!bank_hover_favorited(-5, 6, Some(&fav)), "unset slot");
        assert!(!bank_hover_favorited(-2, 7, Some(&fav)), "piggy bank cannot favorite");
        assert!(!bank_hover_favorited(-5, 7, None), "no favourite table");
        assert!(!bank_hover_favorited(-5, crate::bank::BANK_SLOTS, Some(&fav)));
    }

    /// c2540/c2535 — an empty slot is `IsAir` (`Item.cs:385`) and must not
    /// claim the hover text; only `kind > 0 && count > 0` suppresses the
    /// world-hover / hotbar-name passes (`Main.cs:44017`, `:44226`, `:46583`).
    #[test]
    fn c2540_slot_non_empty_is_the_is_air_inverse() {
        assert!(!slot_non_empty(&EMPTY_SLOT));
        assert!(!slot_non_empty(&ItemSlot { kind: 2, name: "", count: 0, prefix: 0 }));
        assert!(!slot_non_empty(&ItemSlot { kind: 0, name: "", count: 1, prefix: 0 }));
        assert!(slot_non_empty(&ItemSlot { kind: 2, name: "", count: 1, prefix: 0 }));
    }

    /// c2545 — `[i:...]`/`[item:...]` spans carry the raw tag in `text_original`;
    /// `chat::item_from_tag` round-trips the item and stack for the 24 px icon
    /// (`ItemTagHandler.cs:35-51`, `ChatManager.cs:230-233`). The `[item` alias
    /// is normalised in `draw_chat_item_icon`.
    #[test]
    fn c2545_chat_item_spans_round_trip_to_the_item_slot() {
        let spans = crate::chat::parse_message("[i:2]", [255, 255, 255]);
        assert!(spans.iter().any(|s| s.kind == crate::chat::ChatSnippetKind::Item));
        let tag = spans.iter().find(|s| s.kind == crate::chat::ChatSnippetKind::Item).unwrap();
        let item = crate::chat::item_from_tag(&tag.text_original).unwrap();
        assert_eq!((item.kind, item.count), (2, 1));
        let stacked = crate::chat::parse_message("[i/s5:2]", [255, 255, 255]);
        let tag = stacked
            .iter()
            .find(|s| s.kind == crate::chat::ChatSnippetKind::Item)
            .unwrap();
        let item = crate::chat::item_from_tag(&tag.text_original).unwrap();
        assert_eq!((item.kind, item.count), (2, 5));
        // `[item:2]` normalises to `[i:2]` for the tag parser.
        let alias = crate::chat::parse_message("[item:2]", [255, 255, 255]);
        let tag = alias.iter().find(|s| s.kind == crate::chat::ChatSnippetKind::Item).unwrap();
        let normalized = tag.text_original.replacen("[item", "[i", 1);
        assert_eq!(crate::chat::item_from_tag(&normalized).unwrap().kind, 2);
    }

    /// c2527 — `Color.White * invasionProgressAlpha` truncates every channel
    /// (`(byte)(255 * alpha)`), RGB included, so the icon, ColorBar and text
    /// tints fade as a whole (`Main.cs:49134`, `:49135`, `:49154`, `:49165`,
    /// `:49180`, `:49181`), not only the alpha channel.
    #[test]
    fn c2527_white_alpha_scales_every_channel_like_xna() {
        assert_eq!(white_alpha(1.0), [1.0, 1.0, 1.0, 1.0]);
        // 255 * 0.5f = 127.5 -> truncated to 127 on each channel.
        assert_eq!(white_alpha(0.5), color::tint([127, 127, 127, 127]));
        assert_eq!(white_alpha(0.2), color::tint([51, 51, 51, 51]));
    }

    /// c2530 — F11 (`hideUI`) stops the layer loop at layer 8
    /// (`Main.cs:47408-47416`); the tail cursor sits inside
    /// `if (_mouseTextCache.isValid)` (`Main.cs:46190-46196`), and
    /// `MouseOversClear` resets that flag every update (`:17310`,
    /// `:47742-47745`), so the hide_ui arm must draw only the two layer-1_1
    /// bubbles — no cursor / cursor override.
    #[test]
    fn c2530_hide_ui_arm_draws_no_cursor() {
        // `DrawInterface_8_CheckF11UIHideToggle` (`Main.cs:47408-47416`):
        // F11 stops the layer loop after layer 1_1 (emotes/NPC chat bubbles);
        // overhead chat (`:64039-64043`), resources, inventory, hotbar, mouse
        // text and cursor never run.
        assert_eq!(hud_layer_scope(true), HudLayerScope::Layer1_1Only);
        assert_eq!(hud_layer_scope(false), HudLayerScope::All);
    }

    /// c2534 — `CreativeMenu.Draw` runs inside `DrawInventory`
    /// (`Main.cs:42798`), which only runs while `playerInventory`
    /// (`:46869-46878`), and the layer-11 options stop keeps layer 27 from
    /// running (`:47393-47406`).
    #[test]
    fn c2534_journey_panel_needs_open_inventory_without_options() {
        assert!(journey_draw_visible(true, false));
        assert!(!journey_draw_visible(false, false), "closed inventory");
        assert!(!journey_draw_visible(true, true), "IngameOptions stop");
        assert!(!journey_draw_visible(false, true));
    }

    /// c2536 — the Super Cart tick's `hoverItemName` is
    /// `GameUI.SuperCartDisabled` / `GameUI.SuperCartEnabled` (`Main.cs:42392`,
    /// en-US "Minecart: Normal" / "Minecart: Boosted"), not the misc tick's
    /// `Lang.inter[58 + num26]` Visible/Hidden pair.
    #[test]
    fn c2536_super_cart_hover_uses_the_gameui_keys() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(super_cart_hover_label(true), "Minecart: Boosted");
        assert_eq!(super_cart_hover_label(false), "Minecart: Normal");
    }

    /// c2537 — `ItemSlot.MouseHover`'s air-slot `Lang.inter` labels
    /// (`ItemSlot.cs:3178-3263`): trash `[3]` is dead (`hoverItemName == null`
    /// is unreachable — fixed by A08-0362), armour/vanity `[12]/[13]/[14]`,
    /// accessory `[9]`, social accessory `[11] [9]`, dye `[57]`, misc
    /// `[90..94]`; grid/bank contexts stamp nothing.
    #[test]
    fn c2537_air_slot_labels_follow_item_slot_mouse_hover() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        use inventory::HoverRef as H;
        // A08-0362 — `ItemSlot.cs:3178` requires `Main.hoverItemName == null`,
        // but `Main.cs:2547`/`:46910` keep it `""`: no trash label.
        assert_eq!(air_slot_hover_label(H::Trash), None);
        assert_eq!(air_slot_hover_label(H::Armor(0)).as_deref(), Some("Helmet"));
        assert_eq!(air_slot_hover_label(H::Armor(1)).as_deref(), Some("Shirt"));
        assert_eq!(air_slot_hover_label(H::Armor(2)).as_deref(), Some("Pants"));
        assert_eq!(air_slot_hover_label(H::Armor(3)).as_deref(), Some("Accessory"));
        assert_eq!(air_slot_hover_label(H::Armor(9)).as_deref(), Some("Accessory"));
        assert_eq!(air_slot_hover_label(H::Armor(10)).as_deref(), Some("Helmet"));
        assert_eq!(air_slot_hover_label(H::Armor(11)).as_deref(), Some("Shirt"));
        assert_eq!(air_slot_hover_label(H::Armor(12)).as_deref(), Some("Pants"));
        assert_eq!(
            air_slot_hover_label(H::Armor(13)).as_deref(),
            Some("Social Accessory")
        );
        assert_eq!(air_slot_hover_label(H::Armor(19)).as_deref(), Some("Social Accessory"));
        assert_eq!(air_slot_hover_label(H::Dye(0)).as_deref(), Some("Dye"));
        assert_eq!(air_slot_hover_label(H::MiscDye(0)).as_deref(), Some("Dye"));
        assert_eq!(air_slot_hover_label(H::MiscEquip(0)).as_deref(), Some("Pet"));
        assert_eq!(air_slot_hover_label(H::MiscEquip(1)).as_deref(), Some("Light Pet"));
        assert_eq!(air_slot_hover_label(H::MiscEquip(2)).as_deref(), Some("Minecart"));
        assert_eq!(air_slot_hover_label(H::MiscEquip(3)).as_deref(), Some("Mount"));
        assert_eq!(
            air_slot_hover_label(H::MiscEquip(4)).as_deref(),
            Some("Grappling Hook")
        );
        // Contexts with no air-slot stamp (`ItemSlot.cs:3178-3263`).
        assert_eq!(air_slot_hover_label(H::Grid(0)), None);
        assert_eq!(air_slot_hover_label(H::Coin(0)), None);
        assert_eq!(air_slot_hover_label(H::Ammo(0)), None);
        assert_eq!(air_slot_hover_label(H::Bank(0)), None);
    }

    /// c2539 — layer 33's `hoverItemName` gate requires
    /// `MouseDisplayItem.IsAir` (`Main.cs:46583`), so the hotbar name and the
    /// defense/reforge `hoverItemName` texts are skipped while a stack rides
    /// the cursor; with `SettingsEnabled_OpaqueBoxBehindTooltips` the call
    /// passes `mouse + 6` → `MouseTextInner` starts at `mouse + 16`
    /// (`Main.cs:46586-46589`, `:20484-20488`), a `+2,+2` delta over
    /// `mouse + 14` (`:20482-20483`).
    #[test]
    fn c2539_hover_item_name_gates_and_opaque_box_offset() {
        assert!(hover_name_cursor_is_air(&EMPTY_SLOT));
        assert!(!hover_name_cursor_is_air(&ItemSlot {
            kind: 2,
            name: "",
            count: 1,
            prefix: 0
        }));
        // `Item.IsAir` is `type <= 0 || stack <= 0` (`Item.cs:379-389`): a
        // zero-kind slot with a nonzero stack is still air.
        assert!(hover_name_cursor_is_air(&ItemSlot {
            kind: 0,
            name: "",
            count: 5,
            prefix: 0
        }));
        // `MouseDisplayItem.IsAir` (`Main.cs:3167-3177`): an armed
        // `FakeCursorItem` (`FakeCursorItem.cs:13-33`) shadows the mouse item,
        // so the display item is not air even with an empty mouse item.
        let mut fake = crate::banners::FakeCursorItem::default();
        assert!(mouse_display_item_is_air(&EMPTY_SLOT, &fake));
        fake.add(99, 1, 0);
        assert!(!mouse_display_item_is_air(&EMPTY_SLOT, &fake));
        assert!(!mouse_display_item_is_air(
            &ItemSlot { kind: 2, name: "", count: 1, prefix: 0 },
            &fake
        ));
        fake.reset();
        assert!(mouse_display_item_is_air(
            &ItemSlot { kind: 0, name: "", count: 5, prefix: 0 },
            &fake
        ));
        let mouse = Vec2::new(100.0, 50.0);
        assert_eq!(hover_name_mouse(mouse, false), mouse);
        assert_eq!(hover_name_mouse(mouse, true), Vec2::new(102.0, 52.0));
    }

    /// c2543 — the `cursorItemIconText` arm (`Main.cs:46267-46270`) sits
    /// BELOW `DrawInterface_40_InteractItemIcon`'s `if (!(flag | flag2)) return;`
    /// gate (`Main.cs:46225-46231`):
    /// `flag = cursorItemIconEnabled && num != 0 && MouseDisplayItem.IsAir`
    /// and `flag2 = _itemIconCacheTime > 0 && mouseItem.type < 1`, with
    /// `num = cursorItemIconID != 0 ? cursorItemIconID : held kind`
    /// (`:46208-46224`). A named chest's `-1` sentinel still has `num != 0`,
    /// so its NAME text draws while the icon (`num > 0`, `:46252`) does not.
    #[test]
    fn c2543_cursor_icon_text_needs_the_flag_or_live_cache_gate() {
        let air = EMPTY_SLOT;
        let carried = ItemSlot { kind: 9, count: 3, ..EMPTY_SLOT };
        let empty_stack = ItemSlot { kind: 9, count: 0, ..EMPTY_SLOT };
        // Named chest: id -1 sentinel, enabled, empty cursor -> flag true.
        assert!(cursor_icon_text_gate(true, 1, -1, &air, (0, 0), true));
        // Disabled with no live cache: the text must NOT draw (the bug).
        assert!(!cursor_icon_text_gate(false, 1, -1, &air, (0, 0), true));
        assert!(!cursor_icon_text_gate(false, 0, 306, &air, (0, 0), true));
        // `num == 0` (no override, air held) fails the live flag even enabled.
        assert!(!cursor_icon_text_gate(true, 0, 0, &air, (0, 0), true));
        // The cache lane still passes: cacheTime > 0 && mouse type < 1
        // (`:46227`).
        assert!(cursor_icon_text_gate(false, 0, 0, &air, (306, 1), true));
        assert!(cursor_icon_text_gate(true, 0, 0, &air, (306, 1), true));
        // A carried cursor stack fails BOTH: MouseDisplayItem not air and
        // mouseItem.type >= 1.
        assert!(!cursor_icon_text_gate(true, 1, -1, &carried, (306, 7), false));
        // Empty stack of a real kind: layer 33 zeroes `mouseItem.type` at
        // `stack <= 0` (`Main.cs:46579-46582`), so `type < 1` holds and the
        // linger passes whether or not the live flag is enabled.
        assert!(cursor_icon_text_gate(true, 1, -1, &empty_stack, (306, 7), true));
        assert!(cursor_icon_text_gate(false, 1, -1, &empty_stack, (306, 7), true));
        // Cache time 0 is not live.
        assert!(!cursor_icon_text_gate(false, 1, -1, &air, (306, 0), true));
        // Held-kind path (icon_id == 0) when enabled: nonzero held kind passes
        // `num != 0`; an air held slot fails.
        assert!(cursor_icon_text_gate(true, 5, 0, &air, (0, 0), true));
        assert!(!cursor_icon_text_gate(true, 0, 0, &air, (0, 0), true));
        // An armed `FakeCursorItem` makes `MouseDisplayItem.IsAir` false
        // (`Main.cs:3167-3177`), closing the live flag while the raw mouse
        // item is still air.
        assert!(!cursor_icon_text_gate(true, 1, -1, &air, (0, 0), false));
    }

    /// A08-0349 — `NewCraftingUI.HandleCraftSlot` (`NewCraftingUI.cs:503-527`)
    /// + `Main.HoverOverCraftingItemButton(Main.focusRecipe)`
    /// (`Main.cs:43388-43392`): the available selected recipe takes context 22
    /// with tooltipSlot 0 (`Main.cs:43389` is unreachable — the caller passes
    /// `focusRecipe`); every other grid (41) or detail (42) cell is stamped
    /// `ItemSlot.MouseHover(recipe.createItem, context)` with the default
    /// slot 0 (`ItemSlot.cs:3195-3197`), so bulk-craft `EstimateDisplayStack`
    /// (`ItemSlot.cs:3169`) reads context 41/42. Replaces the old
    /// `c2601_non_focused_craft_hover_sets_tooltip_slot_1` test that pinned
    /// the unreachable `tooltipSlot = 1` arm.
    #[test]
    fn a08_0349_craft_hover_context_and_slot_0_for_grid_and_detail() {
        assert_eq!(craft_hover_context_for(true, Some(7), 7, 41), 22);
        assert_eq!(craft_hover_context_for(true, Some(5), 7, 41), 41);
        assert_eq!(craft_hover_context_for(false, Some(7), 7, 41), 41);
        assert_eq!(craft_hover_context_for(true, Some(7), 7, 42), 22);
        assert_eq!(craft_hover_context_for(false, Some(7), 7, 42), 42);
        assert_eq!(craft_hover_context_for(true, None, 7, 41), 41);
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains(
            "craft_hover_context = craft_hover_context_for(\n                    craft_raw.contains(&idx),\n                    craft_selected,\n                    idx,\n                    41,\n                );\n                craft_tooltip_slot = 0;"
        ));
        assert!(!hud.contains("craft_hover_slot("));
        assert!(hud.contains("craft_hover_context = craft_detail_hover_context(&e, craft_selected);"));
        // `ItemSlot.Handle(ref guideItem, 7)` (`Main.cs:42776-42796`,
        // `NewCraftingUI.cs:441-446`): both guide-slot hover branches stamp 7.
        assert_eq!(hud.matches("craft_hover_context = 7;").count(), 2);
        assert!(hud.contains("craft_tooltip_slot = 0;"));
        assert!(hud.contains(".or(craft_hover_item.as_ref().map(|item| (craft_hover_context, item)))"));
    }

    /// F353/c2592 + F381/c2624 + F577/c2460 residuals wired in `draw_hud`:
    /// both closed-hotbar context-13 cells pass the 1098/1123 owned-projectile
    /// notify bool (`ItemSlot.cs:2955-2961`), the dropped-item hover reads the
    /// live `tooltip_world` (`Main.cs:20538-20541`), and the crafting search
    /// runs on the caller's live `TooltipContext` (`ItemFilters.cs:34-39`).
    #[test]
    fn followups_draw_hud_wires_the_cross_file_seams() {
        // c2592: the closed-hotbar notification gate is the 1098/1123 owned
        // projectile check (`ItemSlot.cs:2955-2961`).
        let mut counts = [0i32; crate::player::PROJ_ID_COUNT];
        assert!(!closed_hotbar_notify_projectile(&counts));
        counts[1098] = 1;
        assert!(closed_hotbar_notify_projectile(&counts));
        counts[1098] = 0;
        counts[1123] = 1;
        assert!(closed_hotbar_notify_projectile(&counts));
        // c2624: the dropped-item hover resolves through the live `TooltipWorld`.
        let drop = crate::item::ItemDrop::new(2, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let stock = tooltip_lines2::TooltipWorld::STOCK;
        assert_eq!(
            world_hover::drop_hover_text_with_world(&drop, &stock),
            world_hover::drop_hover_text(&drop)
        );
        // c2460: the crafting search takes the caller's live `TooltipContext`
        // (`ItemFilters.cs:34-39`); an empty query passes the list through.
        let ctx = tooltip::TooltipContext::default();
        assert_eq!(crafting::search_shown_with(&[4, 9, 12], "", &ctx), vec![4, 9, 12]);
    }

    /// c2546 — `Main.DrawPlayerChat`'s input snippet list (`Main.cs:42060-42071`):
    /// `ParseMessage` first, then the non-empty IME composition in
    /// `imeCompositionStringColor` (`Main.cs:1955` = `ChatColors.ServerMessage`,
    /// `ChatColors.cs:13`: `(255, 240, 20)`), then the `"|"` blinker. The
    /// composition snippet is a raw `TextSnippet`, not parsed markup.
    #[test]
    fn c2546_chat_input_spans_order_the_ime_composition_between_text_and_blinker() {
        let plain = chat_input_spans("hello", "", false);
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].text, "hello");
        assert_eq!(plain[0].color, [255, 255, 255]);

        let with_ime = chat_input_spans("hello", "にほん", true);
        assert_eq!(with_ime.len(), 3, "text, composition, blinker");
        assert_eq!(with_ime[0].text, "hello");
        assert_eq!(with_ime[1].text, "にほん");
        assert_eq!(with_ime[1].text_original, "にほん");
        assert_eq!(with_ime[1].color, IME_COMPOSITION_STRING_COLOR);
        assert_eq!(with_ime[1].color, crate::chat::COLOR_SERVER_MESSAGE);
        assert_eq!(with_ime[1].color, [255, 240, 20]);
        assert_eq!(with_ime[1].kind, crate::chat::ChatSnippetKind::Text);
        assert!(!with_ime[1].delete_whole);
        assert_eq!(with_ime[2].text, "|");
        assert_eq!(with_ime[2].color, [255, 255, 255]);

        // Blink off still keeps the composition, and an empty composition is
        // omitted (`compositionString.Length > 0`, `Main.cs:42064-42067`).
        let no_blink = chat_input_spans("a", "x", false);
        assert_eq!(no_blink.len(), 2);
        assert_eq!(no_blink[1].text, "x");
        let empty = chat_input_spans("a", "", true);
        assert_eq!(empty.len(), 2);
        assert_eq!(empty[1].text, "|");

        // `new TextSnippet(compositionString, ...)` is not ParseMessage'd: the
        // markup stays literal inside the single composition span.
        let raw = chat_input_spans("", "[i:2]", false);
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].text, "[i:2]");
        assert_eq!(raw[0].kind, crate::chat::ChatSnippetKind::Text);
        assert!(raw
            .iter()
            .all(|s| !matches!(s.kind, crate::chat::ChatSnippetKind::Item)));
    }

    /// c22920/c22921 — `ChatManager.WaveColor` (`ChatManager.cs:38-44`):
    /// `num = mouseTextColor / 255f; color = Color.Lerp(color, Color.Black,
    /// 1f - num); color.A = mouseTextColor;` — XNA `Color.Lerp` truncates every
    /// channel to a byte (`floor(c * m / 255)`), and `m == 0` is transparent
    /// black (`Lerp(..., 1)`), not the old 0→255 full-bright substitution.
    #[test]
    fn c22920_chat_wave_color_truncates_like_color_lerp() {
        // `m == 0`: RGB 0, A 0 — transparent, not full bright.
        assert_eq!(chat_wave_color([255, 255, 255], 0), [0.0, 0.0, 0.0, 0.0]);
        // `m == 255`: `Lerp(color, Black, 0)` = the colour untouched, A 255.
        assert_eq!(chat_wave_color([255, 64, 10], 255), color::tint([255, 64, 10, 255]));
        // `m == 200`: floor(255*200/255)=200, floor(64*200/255)=50,
        // floor(10*200/255)=7, A = 200.
        assert_eq!(chat_wave_color([255, 64, 10], 200), color::tint([200, 50, 7, 200]));
        // Chat text colour (`Color.White`) pulses through the same truncation.
        assert_eq!(chat_wave_color([255, 255, 255], 190), color::tint([190, 190, 190, 190]));
    }

    /// F590/c2458 — the `ui/mod.rs` half: `DrawHotbarLockIcon`'s hover label
    /// (`Main.cs:43628-43635`) and the `mouseInterface` / `mouseText` frame
    /// claims (`:43627`, `:43636`) are wired into `draw_hud`.
    #[test]
    fn followups_c2458_hotbar_lock_hover_wires_label_and_claims() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `DrawHotbarLockIcon` (`Main.cs:43624-43636`): only a hovered lock
        // stamps a label — `Lang.inter[5]` unlocked / `[6]` locked.
        assert_eq!(chrome::hotbar_lock_hover_text(false, false), None);
        assert_eq!(chrome::hotbar_lock_hover_text(false, true), None);
        let unlocked = crate::lang::inter(5);
        let locked = crate::lang::inter(6);
        assert_eq!(unlocked, "Hotbar unlocked");
        assert_eq!(locked, "Hotbar locked");
        assert_eq!(chrome::hotbar_lock_hover_text(true, false), Some(unlocked));
        assert_eq!(chrome::hotbar_lock_hover_text(true, true), Some(locked));
    }

    /// c22839-c22846 — `draw_hud`'s `TooltipContext` feeds the Journey
    /// research rows and `ItemSlot.ShiftInUse` from the live player/session
    /// state, never from the `CreativeUI.Blocked`-gated `journey` Option or
    /// the open-shop `shop_tooltip` alone (`Main.cs:21736`,
    /// `ItemSlot.cs:300-310`).
    #[test]
    fn c22839_tooltip_ctx_reads_live_difficulty_research_and_shift() {
        let src = include_str!("mod.rs");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("fn hover_context(").expect("hover_context") + start;
        let hud = &src[start..end];
        assert!(!hud.contains("journey.map_or(0, |_| 3)"));
        assert!(!hud.contains("journey.map(|(_, t, _, _)| t)"));
        assert!(hud.contains("difficulty: player_difficulty"));
        assert!(hud.contains("research: Some(research_tracker)"));
        assert!(hud.contains("shift_in_use: shift_pressed"));
        assert!(!hud.contains("shift_in_use: shop_tooltip.as_ref().is_some_and"));
    }

    /// c22830-c22833 — the dialog gate mirrors `GUIChatDraw` (`Main.cs:47953`):
    /// `(npcChatText != "" || sign != -1) && !editChest` — NOT `talkNPC >= 0`;
    /// `CanHoldConversation` false clears the text inside `NPCChatPanel.Draw`
    /// (`NPCChatPanel.cs:54-57`, `:267-276`).
    #[test]
    fn c22830_dialog_gate_matches_guichatdraw() {
        let src = include_str!("mod.rs");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("fn hover_context(").expect("hover_context") + start;
        let hud = &src[start..end];
        assert!(hud.contains(
            "if !options_window_open && (!npc_chat_text.is_empty() || sign_open) && !chest_editing {"
        ));
        assert!(!hud.contains(
            "if !options_window_open && (talk_npc.is_some() || sign_open) && !chest_editing {"
        ));
        assert!(hud.contains("*close_chat_text = true;"));
    }

    /// c22835 — `GUIBarsDrawInner` (`Main.cs:44325`) skips the buff row under
    /// `inFancyUI` (the emote wheel) while still drawing the bars/breath.
    #[test]
    fn c22835_buff_row_gated_on_in_fancy_ui() {
        let src = include_str!("mod.rs");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("fn hover_context(").expect("hover_context") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let in_fancy_ui = bestiary_open || emotes_state.menu_open;"));
        assert!(hud.contains(
            "if let Some(p) = player.filter(|_| !inventory_open && !in_fancy_ui) {"
        ));
    }

    /// c22837 — the bestiary branch runs the `DrawMouseOver` pass
    /// (`IngameFancyUI.cs:224`) between its bars and its cursor.
    #[test]
    fn c22837_bestiary_branch_runs_draw_mouse_over() {
        let src = include_str!("mod.rs");
        let start = src.find("if bestiary_open {").expect("bestiary branch");
        let end = src[start..].find("return;").expect("bestiary return") + start;
        let branch = &src[start..end];
        let bars = branch.find("resources::draw(").expect("bars");
        let over = branch.find("resources::try_to_hover(").expect("DrawMouseOver");
        let cursor = branch.find("cursor::draw_thick_cursor(").expect("cursor");
        assert!(bars < over && over < cursor, "DrawMouseOver sits between bars and cursor");
    }

    /// c22838 — the 6196-entry `ITEMS` table is never indexed unchecked by a
    /// network-supplied `u16` kind in `draw_hud`.
    #[test]
    fn c22838_draw_hud_item_lookups_are_bounds_checked() {
        let src = include_str!("mod.rs");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("fn hover_context(").expect("hover_context") + start;
        let hud = &src[start..end];
        assert!(!hud.contains("crate::itemdata::ITEMS[mouse_item.kind as usize]"));
        assert!(!hud.contains("ITEMS[e.item as usize]"));
    }

    /// A08-0135 — `IngameFancyUI.Draw` (`IngameFancyUI.cs:190-229`,
    /// `Main.cs:47386-47389`): the open emote wheel draws its state, then
    /// `GUIBarsDraw` / `DrawMouseOver` / the cursor and early-returns from
    /// `draw_hud`, so inventory/hotbar/mouse-text/death never paint over it.
    /// `draw.rs` keeps the full layer-12 stop predicate (`in_fancy_ui_stop`)
    /// for layers 13+, while the HUD branch is gated on the exclusive
    /// `fancy_ui_open` only.
    #[test]
    fn a08_0135_emote_wheel_branch_stops_later_layers() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src
            .find("if emotes_state.menu_open {\n        resources::draw(")
            .expect("emote wheel branch");
        let end = src[start..].find("let mut open_hover").expect("inventory head") + start;
        let branch = &src[start..end];
        let bars = branch.find("resources::draw(").expect("bars");
        let over = branch.find("resources::try_to_hover(").expect("DrawMouseOver");
        let cursor = branch.find("cursor::draw_thick_cursor(").expect("cursor");
        let ret = branch.find("return;").expect("early return");
        assert!(
            bars < over && over < cursor && cursor < ret,
            "emote wheel tail matches the bestiary branch order"
        );
        let draw = include_str!("../app/frame/draw.rs");
        let gate = draw
            .find("let fancy_ui_open = self.achievements_open")
            .expect("fancy_ui_open");
        let gate_end = draw[gate..].find(';').expect("gate end") + gate;
        assert!(
            !draw[gate..gate_end].contains("self.emotes.menu_open"),
            "the emote wheel draws through draw_hud, not the fancy tail"
        );
        assert!(
            draw.contains("let in_fancy_ui_stop = fancy_ui_open || self.emotes.menu_open;"),
            "the layer-12 stop predicate keeps the emote wheel"
        );
    }

    /// A08-0136 — `IngameOptions.Draw`'s tail (`IngameOptions.cs:1458-1465`):
    /// `GUIBarsDraw()` runs after the options panel, so the port calls
    /// `resources::draw` with `ingameOptionsWindow = true` inside the open
    /// branch (bars + breath over the panel; buffs stay gated off).
    #[test]
    fn a08_0136_options_tail_draws_gui_bars() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let src = src.as_str();
        let at = src
            .find("ingame_options::draw_options(")
            .expect("options draw");
        let end = src[at..].find("\n        }\n    }").expect("options block end") + at;
        let block = &src[at..end];
        let bars = block.find("resources::draw(").expect("GUIBarsDraw tail");
        assert!(bars > block.find("draw_options(").unwrap());
        assert!(
            block.contains("                true,\n                in_fancy_ui,\n                resource_set,\n            );"),
            "options_open = true, breath re-anchored to screen/2 + 236"
        );
    }

    /// A08-0128 — `IngameOptions.MouseOver` (`IngameOptions.cs:1468-1475`) and
    /// `IngameOptions.Draw` (`:145-148`): an open options window claims the
    /// pointer/text inside its padded `_GUIHover` panel; the hosted keybinds
    /// panel (`controls_open`) is not the options panel and a closed window
    /// claims nothing.
    #[test]
    fn a08_0128_options_panel_hover_geometry() {
        let screen = Vec2::new(1280.0, 720.0);
        let r = ingame_options::panel_rect(screen);
        assert_eq!(r, [285.0, 100.0, 710.0, 520.0]);
        let inside = Vec2::new(640.0, 360.0);
        assert!(!options_panel_claims_pointer(false, false, inside, screen));
        assert!(options_panel_claims_pointer(true, false, inside, screen));
        assert!(!options_panel_claims_pointer(true, true, inside, screen));
        // XNA Rectangle.Contains: inclusive left/top, exclusive right/bottom.
        assert!(options_panel_claims_pointer(true, false, Vec2::new(r[0], r[1]), screen));
        assert!(!options_panel_claims_pointer(
            true,
            false,
            Vec2::new(r[0] + r[2], r[1]),
            screen
        ));
        assert!(!options_panel_claims_pointer(true, false, Vec2::new(10.0, 10.0), screen));
    }

    /// A08-0137 — the closed-inventory HUD buff hover is a pending
    /// `MouseTextHackZoom(..., noOverride: true)` claim (`Main.cs:44369-44390`,
    /// `:20449`): it feeds the same pending-pass draw as the misc-page twin
    /// (`buff_hover_slot`) and suppresses the world/sign hovers.
    #[test]
    fn a08_0137_hud_buff_hover_is_a_pending_no_override_claim() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("hud_buff_hover = hovered.filter("));
        assert_eq!(
            hud.matches("resources::draw_buff_hover(").count(),
            1,
            "one buff-hover draw site (the pending pass)"
        );
        let pending = hud
            .find("let hover_item")
            .expect("pending pass");
        let draw = hud
            .find("resources::draw_buff_hover(")
            .expect("buff hover draw");
        assert!(
            draw > pending,
            "the HUD buff hover must draw in the pending pass, not inline at layer 25"
        );
        assert!(hud.contains("let buff_hover_slot = open_buff_hover"));
        assert!(hud.contains(".or(hud_buff_hover)"));
        assert!(hud.contains("|| buff_hover_drawn"));
    }

    /// A08-0138 — `Main.cs:43581-43584` / `:43526-43529`: the bestiary and
    /// emote button hover `flag` (frame, tick, label, mouseInterface) is gated
    /// on `!PlayerInput.IgnoreMouseInterface &&
    /// !LocalPlayerHasPendingInventoryActions()`.
    #[test]
    fn a08_0138_bestiary_and_emote_hover_gates_match_csharp() {
        let hud = include_str!("mod.rs").replace("\r\n", "\n");
        assert!(hud.contains(
            "let bestiary_button_hover = inventory_open\n        && !ignore_mouse_interface\n        && !pending_inventory_actions\n        && bestiary::button_hit(mouse_pos, chest_or_shop_ui_visible, edit_chest);"
        ));
        let bestiary = include_str!("bestiary.rs").replace("\r\n", "\n");
        assert!(bestiary.contains(
            "let hover = !ignore_mouse_interface\n        && !pending_inventory_actions\n        && button_hit(mouse, chest_or_shop, edit_chest);"
        ));
        assert!(bestiary.contains(
            "let hover = !ignore_mouse_interface\n        && !pending_inventory_actions\n        && emote_button_hit(mouse, chest_or_shop, edit_chest);"
        ));
        let inv = include_str!("inventory.rs").replace("\r\n", "\n");
        assert!(inv.contains(
            "bestiary::draw_emote_button(\n        r,\n        lookups,\n        mouse,\n        trash_shifted,\n        edit_chest,\n        ignore_mouse_interface,\n        pending_inventory_actions,\n    );"
        ));
        let world = include_str!("../app/frame/world.rs").replace("\r\n", "\n");
        assert!(world.contains(
            "let hovered = !self.ignore_mouse_interface()\n            && !crate::app::clicks::local_player_has_pending_inventory_actions(self)\n            && ui::bestiary::button_hit(self.hud_pointer(), chest_or_shop_ui, self.chest_editing());"
        ));
        assert!(world.contains(
            "let hovered = !self.ignore_mouse_interface()\n            && !crate::app::clicks::local_player_has_pending_inventory_actions(self)\n            && ui::bestiary::emote_button_hit("
        ));
        let clicks = include_str!("../app/clicks.rs").replace("\r\n", "\n");
        assert!(clicks.contains(
            "if self.inventory_open\n            && !self.ignore_mouse_interface()\n            && ui::bestiary::button_hit(self.hud_pointer(), chest_or_shop_ui, edit_chest)\n            && !local_player_has_pending_inventory_actions(self)"
        ));
        assert!(clicks.contains(
            "if self.inventory_open\n            && !self.ignore_mouse_interface()\n            && ui::bestiary::emote_button_hit(self.hud_pointer(), chest_or_shop_ui, edit_chest)"
        ));
    }

    /// A08-0139 — `Main.cs:42776-42796`: the classic guide branch
    /// (`InGuideCraftMenu && !NewCraftingUI.Visible`) draws the context-7 guide
    /// slot + `DrawGuideCraftText` at `(73, 331 + num53)` and handles clicks.
    #[test]
    fn a08_0139_classic_guide_branch_draws_and_handles_click() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("if reforge.is_none() && in_guide_craft_menu && !crafting_open {"));
        assert!(hud.contains("crafting::draw_classic_guide_text("));
        assert!(hud.contains("crafting::classic_guide_slot_rect("));
        assert!(hud.contains("crafting::classic_guide_slot_hit(screen, lookups, mouse_pos)"));
        assert!(hud.contains("over_classic_guide"));
        let clicks = include_str!("../app/clicks.rs").replace("\r\n", "\n");
        assert!(clicks.contains(
            "&& ui::crafting::classic_guide_slot_hit(screen, &self.lookups, self.hud_pointer())"
        ));
        assert_eq!(
            clicks.matches("ui::crafting::guide_item_hit(").count(),
            3,
            "the cursor-override hit tests share the modern/classic helper"
        );
        let draw = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        assert!(draw.contains("let craft_focus_recipe = craft_available"));
        assert!(draw.contains("craft_selected,\n                            craft_focus_recipe,"));
    }

    /// A08-0140 — `Main.cs:42908-42911`: the shop cell hover `ItemSlot.Handle`
    /// block is gated on `!PlayerInput.IgnoreMouseInterface`; the dead first
    /// `shop_hover` assignment (without the `stack > 0` filter) is gone.
    #[test]
    fn a08_0140_shop_hover_is_gated_and_single_assignment() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert_eq!(
            hud.matches("shop_hover = inventory::shop_slot_at(").count(),
            1,
            "the dead unfiltered shop_hover assignment must be gone"
        );
        assert!(hud.contains(
            "if !ignore_mouse_interface {\n                let cell = lookups.ui_back.map_or(52.0, |b| b.width as f32);\n                shop_hover = inventory::shop_slot_at(mouse_pos, cell)"
        ));
        assert!(hud.contains(".filter(|e| e.stack > 0);"));
    }

    /// A08-0141 — `Main.cs:42767-42773` → `ItemSlot.cs:3187-3197`: the
    /// non-air reforge slot hover raises `Main.HoverItem` with context 5 (and
    /// tooltipSlot 0), gated on `!PlayerInput.IgnoreMouseInterface`.
    #[test]
    fn a08_0141_reforge_slot_hover_raises_hover_item_context_5() {
        let item = ItemSlot {
            kind: 1,
            count: 1,
            ..EMPTY_SLOT
        };
        let hit = Vec2::new(50.0 + 10.0, 270.0 + 10.0);
        let miss = Vec2::new(10.0, 10.0);
        let rf = Some((&item, 10u64, 0.85f32, false, false));
        assert!(std::ptr::eq(
            reforge_hover_slot(rf, false, hit, 52.0).expect("the hovered reforge slot"),
            &item
        ));
        assert!(
            reforge_hover_slot(rf, true, hit, 52.0).is_none(),
            "IgnoreMouseInterface suppresses the hover"
        );
        assert!(
            reforge_hover_slot(rf, false, miss, 52.0).is_none(),
            "outside the (50, 270) reforge cell"
        );
        let rf_empty = Some((&EMPTY_SLOT, 10u64, 0.85f32, false, false));
        assert!(
            reforge_hover_slot(rf_empty, false, hit, 52.0).is_none(),
            "an air reforge slot raises no HoverItem"
        );
        assert!(reforge_hover_slot(None, false, hit, 52.0).is_none());
        // The hover chain consumes the helper and stamps context 5, slot 0.
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        assert!(src.contains("let Some(slot_item) = reforge_hover_slot("));
        assert!(src.contains("Some((5, slot_item))"));
    }

    /// A08-0142 — `ChestUI.cs:378-382` → `ItemSlot.Handle(item, 3, slot)`
    /// → `MouseHover` (`ItemSlot.cs:3187-3197`): the open world chest's
    /// non-air slot under the pointer raises HoverItem context 3 with the
    /// absolute slot index and clears `_customCurrencyForSavings`; the hit is
    /// gated on `!PlayerInput.IgnoreMouseInterface`.
    #[test]
    fn a08_0142_chest_hover_slot_requires_non_air_and_ignore_gate() {
        // A 50-slot chest allows scroll row 1 (`ceil(50/10) - 4 = 1`).
        let mut slots = vec![EMPTY_SLOT; 50];
        slots[0] = ItemSlot {
            kind: 2,
            count: 1,
            ..EMPTY_SLOT
        };
        slots[10] = ItemSlot {
            kind: 2,
            count: 5,
            ..EMPTY_SLOT
        };
        let at0 = Vec2::new(75.0, 260.0);
        let hit = chest_hover_slot(&slots, at0, 0, 50, false).expect("slot 0 hit");
        assert_eq!(hit.0.kind, 2);
        assert_eq!(hit.0.count, 1);
        assert_eq!(hit.1, 0, "absolute slot index 0");
        let hit = chest_hover_slot(&slots, at0, 1, 50, false).expect("slot 10 hit");
        assert_eq!(hit.1, 10, "scrolled row 1 → absolute slot 10");
        assert!(
            chest_hover_slot(&slots, at0, 0, 50, true).is_none(),
            "IgnoreMouseInterface suppresses MouseHover and the currency stamp"
        );
        let empty: Vec<ItemSlot> = vec![EMPTY_SLOT; 50];
        assert!(
            chest_hover_slot(&empty, at0, 0, 40, false).is_none(),
            "an air chest cell raises no HoverItem"
        );
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        assert!(src.contains("chest_hover_item = Some((item, idx));"));
        assert!(src.contains(".or_else(|| chest_hover_item.as_ref().map(|(item, _)| (3, item)))"));
        assert!(src.contains("} else if let Some((_, idx)) = chest_hover_item {"));
    }

    /// A08-0143 — `NewCraftingUI.cs:460-463, 503-527`: the detail-area
    /// product slot runs `HandleCraftSlot(recipeEntry, 42)`; the available
    /// selected recipe goes through `HoverOverCraftingItemButton` (context 22),
    /// else `ItemSlot.MouseHover(createItem, 42)` (context 42), tooltipSlot 0.
    #[test]
    fn a08_0143_detail_craft_slot_hover_sets_hover_item_and_context() {
        let mut available = crafting_grid::RecipeEntry::new(7);
        available.available_index = 3;
        assert_eq!(craft_detail_hover_context(&available, Some(7)), 22);
        assert_eq!(craft_detail_hover_context(&available, Some(5)), 42);
        assert_eq!(craft_detail_hover_context(&available, None), 42);
        let unavailable = crafting_grid::RecipeEntry::new(7);
        assert_eq!(
            craft_detail_hover_context(&unavailable, Some(7)),
            42,
            "an unavailable selected recipe takes MouseHover(42)"
        );
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let over_craft_slot = crafting::detail_slot_hit(screen, lookups, mouse_pos);"));
        assert!(hud.contains("craft_hover_context = craft_detail_hover_context(&e, craft_selected);"));
        assert!(hud.contains("craft_tooltip_slot = 0;"));
        assert!(hud.contains(".or(craft_hover_item.as_ref().map(|item| (craft_hover_context, item)))"));
    }

    /// A08-0144 — `Main.cs:44737-44743, 44787-44797`: while `selectedItem`
    /// is 58 (the cursor stack owns the live slot, `Player.cs:5125` clamps
    /// `inventory[58] = mouseItem.Clone()`), the hotbar name reads the mouse
    /// item and the extra context-36 cell is skipped.
    #[test]
    fn a08_0144_cursor_selected_names_mouse_item_and_skips_context_36() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut inv = [EMPTY_SLOT; INV];
        inv[0] = ItemSlot {
            kind: 2,
            count: 1,
            ..EMPTY_SLOT
        };
        let mouse = ItemSlot {
            kind: 3,
            count: 4,
            ..EMPTY_SLOT
        };
        assert_eq!(
            closed_hotbar_selected_label(&inv, 0, &mouse, false),
            crate::lang::prefixed_item_name(2, 0)
        );
        assert_eq!(
            closed_hotbar_selected_label(&inv, 0, &mouse, true),
            crate::lang::prefixed_item_name(3, 0),
            "cursor_selected reads inventory[58] == mouse_item"
        );
        assert_ne!(
            crate::lang::prefixed_item_name(2, 0),
            crate::lang::prefixed_item_name(3, 0)
        );
        assert_eq!(
            closed_hotbar_selected_label(&inv, 0, &EMPTY_SLOT, true),
            crate::lang::inter(37),
            "an air slot-58 copy falls back to Lang.inter[37]"
        );
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let cursor_selected = player.is_some_and(|p| p.selected_slot == 58);"));
        assert!(hud.contains("&& !cursor_selected\n                && selected != 58"));
    }

    /// A08-0145 — `Main.cs:3167-3177, 46349-46360`: layer 38 draws
    /// `MouseDisplayItem` (FakeCursorItem.Item over mouseItem, stack =
    /// `_stack + mouseItem.stack`, `FakeCursorItem.cs:13-33`), and its gates
    /// read `MouseDisplayItem.IsAir` rather than raw mouseItem.
    #[test]
    fn a08_0145_layer38_draws_mouse_display_item_with_fake_cursor() {
        let mouse = ItemSlot {
            kind: 2,
            count: 5,
            ..EMPTY_SLOT
        };
        let mut fake = crate::banners::FakeCursorItem::default();
        assert_eq!(mouse_display_item_slot(&mouse, &fake), mouse);
        fake.add(99, 2, 0);
        let display = mouse_display_item_slot(&mouse, &fake);
        assert_eq!(display.kind, 99);
        assert_eq!(display.count, 7, "fake stack + mouse stack");
        assert_eq!(display.name, crate::registry::name(99));
        assert_eq!(display.prefix, 0);
        assert!(!mouse_display_item_is_air(&mouse, &fake));
        let alone = mouse_display_item_slot(&EMPTY_SLOT, &fake);
        assert_eq!(alone.kind, 99);
        assert_eq!(alone.count, 2);
        assert!(!mouse_display_item_is_air(&EMPTY_SLOT, &fake));
        let mut prefixed = crate::banners::FakeCursorItem::default();
        prefixed.add(99, 1, 3);
        assert_eq!(mouse_display_item_slot(&EMPTY_SLOT, &prefixed).prefix, 3);
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let display_item = mouse_display_item_slot(mouse_item, fake_cursor);"));
        assert!(!hud.contains("if mouse_item.count > 0 {"));
        assert!(hud.contains("mouse_display_air && !mouse_npc.carried() && buff_hover_slot.is_some();"));
        assert!(hud.contains("let hover_item: Option<(i32, &ItemSlot)> = if !mouse_display_air {"));
        assert!(hud.contains("|| !mouse_display_air"));
    }

    /// A08-0146 — `ItemSlot.cs:851-861, 3195` + `Main.cs:21037-21051`:
    /// live worn/vanity/accessory/dye share flags (`App.equip_share_flags`)
    /// reach `HoverFlags.favorited` so the tooltip prints `UI.ItemLoadoutShared`
    /// instead of the share hint.
    #[test]
    fn a08_0146_equip_share_flags_reach_hover_favorited() {
        use inventory::HoverRef as H;
        assert!(equip_slot_share_favorited(H::Armor(0), 1 << 0));
        assert!(!equip_slot_share_favorited(H::Armor(0), 1 << 1));
        assert!(equip_slot_share_favorited(H::Armor(19), 1 << 19));
        assert!(equip_slot_share_favorited(H::Dye(0), 1 << crate::inv::ARMOR));
        assert!(equip_slot_share_favorited(
            H::Dye(9),
            1 << (crate::inv::ARMOR + 9)
        ));
        assert!(!equip_slot_share_favorited(H::Dye(0), 1 << 0));
        assert!(!equip_slot_share_favorited(H::Grid(0), 1 << 0));
        assert!(!equip_slot_share_favorited(H::Armor(20), u32::MAX));
        assert!(!equip_slot_share_favorited(H::Dye(10), u32::MAX));
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("f.favorited = equip_slot_share_favorited("));
        assert!(hud.contains("inventory::HoverRef::Dye(i),"));
    }

    /// A08-0147 — `Main.cs:44775-44779`: the closed hotbar hover name colour
    /// reads the prefix-shifted instance rare (`Item.Prefix`, `Item.cs:582-608`)
    /// instead of the base row rare.
    #[test]
    fn a08_0147_hotbar_name_colour_uses_prefixed_rare() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let stats = crate::prefix::prefixed_stats_of(d, slot.prefix);"));
        assert!(hud.contains(
            "tooltip_lines2::tooltip_name_color(stats.rare, d.expert, 0, &tooltip_world);"
        ));
        assert!(
            !hud.contains("tooltip_lines2::tooltip_name_color(d.rare, d.expert, 0, &tooltip_world);"),
            "the base row rare must not drive the hotbar hover colour"
        );
    }

    /// A08-0148 — `DrawEmoteBubblesButton` (`Main.cs:43526-43553`): the emote
    /// button hover computes the shared `flag`, draws
    /// `MouseTextNoOverride("GameUI.Emote")` under `!other_text_claimed`, and
    /// joins `hover_text_claimed` / `mouse_interface`.
    #[test]
    fn a08_0148_emote_button_hover_draws_label_and_claims_mouse() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains(
            "let emote_button_hover = inventory_open\n        && !ignore_mouse_interface\n        && !pending_inventory_actions\n        && bestiary::emote_button_hit(mouse_pos, chest_or_shop_ui_visible, edit_chest);"
        ));
        assert!(hud.contains("&crate::lang::text(\"GameUI.Emote\"),"));
        assert!(hud.contains("emote_button_hover && !other_text_claimed"));
        assert!(hud.contains("|| emote_button_hover\n        || options_panel_hover;"));
        assert!(hud.contains("|| bestiary_button_hover\n        // A08-0148"));
    }

    /// A08-0149 — `DrawPendingMouseText` (`Main.cs:46190-46196`): the tail
    /// cursor follows `_mouseTextCache.isValid` (queued `MouseText` calls), not
    /// the `mouseText`-only claims of the carried mouse item / housing head.
    #[test]
    fn a08_0149_tail_cursor_uses_queued_text_not_carried_claims() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let claims_start = hud.find("let text_claims = ").expect("text_claims");
        let claims_end = hud[claims_start..]
            .find("let other_text_claimed = ")
            .expect("other_text_claimed")
            + claims_start;
        let claims = &hud[claims_start..claims_end];
        assert!(
            !claims.contains("!mouse_display_air"),
            "a carried item is not queued text"
        );
        assert!(
            !claims.contains("mouse_npc.carried()"),
            "a carried housing head is not queued text"
        );
        let other_end = hud[claims_end..]
            .find("let hover_text_claimed")
            .expect("hover_text_claimed")
            + claims_end;
        let other = &hud[claims_end..other_end];
        assert!(other.contains("!mouse_display_air"));
        assert!(other.contains("mouse_npc.carried()"));
        assert!(hud.contains("let pending_text_queued = text_claims"));
        assert!(
            hud.contains("let pending_mouse_text = pending_text_queued || cursor_icon_text_drawn;")
        );
        assert!(
            !hud.contains("let pending_mouse_text = mouse_text_drawn"),
            "the tail cursor must not follow the broad mouseText claim set"
        );
    }

    /// A08-0150 — `Main.cs:46225-46227`: layer 40's `flag` reads
    /// `cursorItemIconEnabled` minus the resource-bar / world-hover clears,
    /// while `flag2` (cache linger) is gated only by `icon_suppressed`.
    #[test]
    fn a08_0150_layer40_flag_and_flag2_gates_match_csharp() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains(
            "let icon_flag_enabled = player.is_some_and(|p| p.cursor_item_icon_enabled)\n        && !resource_hover_drawn\n        && !world_hover_drawn;"
        ));
        assert!(
            !hud.contains("if !icon_suppressed && !resource_hover_drawn {"),
            "the resource hover suppresses only flag, not the cache linger"
        );
        assert_eq!(
            hud.matches("if !icon_suppressed {").count(),
            2,
            "both layer-40 lanes are gated only by the head gate"
        );
        assert!(hud.contains("icon_flag_enabled,\n            pulse,"));
        assert!(hud.contains("cursor_icon_text_gate(\n                icon_flag_enabled,"));
    }

    /// A08-0151 — `Main.cs:3035`: `ChatLineWidthLimit = (int)(screenWidth *
    /// (1 / UIScale)) - 320`; the fullscreen-map caller passes the logical
    /// `close_screen` with the applied scale for coordinates, so the limit must
    /// be computed from the logical width once (no second division by UIScale).
    #[test]
    fn a08_0151_chat_width_limit_is_not_double_divided() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        // The leading newline keeps this from matching the test's own literal.
        let start = src.find("\npub fn draw_chat(").expect("draw_chat def");
        let body = &src[start..];
        assert!(body
            .contains("let width_limit = crate::chat::chat_line_width_limit(screen.x, 1.0);"));
        assert!(
            !body.contains("chat_line_width_limit(screen.x, ui_scale)"),
            "the logical screen must not be divided by UIScale again"
        );
        // The measured example: 2560 px at UIScale 1.4667 -> logical 1745 ->
        // limit 1425 (the old double division gave 870).
        let logical = 2560.0f32 / 1.4667f32;
        assert_eq!(crate::chat::chat_line_width_limit(logical, 1.0), 1425);
        assert_eq!(crate::chat::chat_line_width_limit(logical, 1.4667), 870);
    }

    /// A08-0346 — `UIEmotesMenu` is layer 12 (`DrawInterface_12_IngameFancyUI`
    /// → `IngameFancyUI.Draw`, `Main.cs:47381-47390`), after the layer-8 F11
    /// stop (`:47408-47416`), so the layer-1_1-only arm draws the world
    /// bubbles without the wheel.
    #[test]
    fn a08_0346_hide_ui_arm_draws_bubbles_without_the_wheel() {
        assert!(!emotes::wheel_draws(false, true));
        assert!(!emotes::wheel_draws(false, false));
        assert!(emotes::wheel_draws(true, true));
        assert!(!emotes::wheel_draws(true, false));
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src
            .find("if hud_layer_scope(hide_ui) == HudLayerScope::Layer1_1Only {")
            .expect("the layer-1_1-only arm");
        let end = src[start..]
            .find("npc_chat::draw_bubble(")
            .expect("the NPC bubble")
            + start;
        let arm = &src[start..end];
        assert!(
            arm.contains("emote_projectiles,\n            false,\n        );"),
            "the hideUI arm must pass draw_wheel = false: {arm}"
        );
        let normal = src
            .find("\n    emotes::draw(")
            .expect("the full emote draw");
        let normal_call = &src[normal..];
        assert!(
            normal_call.contains("emote_projectiles,\n        true,\n    );"),
            "the normal pass still draws the wheel"
        );
    }

    /// A08-0348 — `ItemSlot.MouseHover` (`ItemSlot.cs:3183-3189`): an air
    /// armour/vanity/dye cell swaps in its shared-loadout ghost
    /// (`GetSharedLoadoutItem`, `:3183-3186`) before the `!item.IsAir`
    /// `_customCurrencyForSavings` stamp. The latch clear must treat that ghost
    /// as non-air, or a latched Tavernkeep medal pile survives the hover.
    #[test]
    fn a08_0348_shared_loadout_hover_clears_savings_currency() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let at = hud
            .find("A08-0348")
            .expect("A08-0348 latch");
        let block_end = hud[at..]
            .find("let num20 = inventory::equip_page_base_y(")
            .expect("latch block end")
            + at;
        let block = &hud[at..block_end];
        assert!(block.contains("HoverRef::Armor(i) => shared_armor.get(i).and_then(|s| s.as_ref()),"));
        assert!(block.contains("HoverRef::Dye(i) => shared_dye.get(i).and_then(|s| s.as_ref()),"));
        assert!(block.contains("shared.is_some_and(|(it, _)| it.kind > 0 && it.count > 0);"));
        assert!(block.contains("*custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;"));
        assert!(!block.contains("shared_hover"), "shared_hover is computed later");
    }

    /// A08-0350 — `GUIHotbarDrawInner` (`Main.cs:44754-44785`): the closing
    /// slot's f32 decay sticks at 0.74999994 (`(double)scale > 0.75` is false)
    /// and the C# geometry reads `hotbarScale[i]` unclamped — `(int)(52 *
    /// 0.74999994) + 4 = 42`, not the 43 an artificial 0.75 clamp produces.
    #[test]
    fn a08_0350_closed_hotbar_uses_decayed_scale_without_clamp() {
        let mut scale = 1.0f32;
        for _ in 0..5 {
            assert!(scale > 0.75f32);
            scale -= 0.05f32;
        }
        assert!(scale <= 0.75f32, "the f32 decay stops at {scale}");
        assert!((scale - 0.75).abs() < 1e-6);
        let (y, advance, size) = slot::closed_hotbar_metrics(scale);
        assert_eq!(advance, 42.0, "unclamped decay gives 38 + 4");
        assert_eq!(y, 25.0);
        assert!((size - 38.999996).abs() < 1e-4);
        assert_eq!(slot::closed_hotbar_metrics(0.75).1, 43.0);
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains("let scale = hotbar_scales[i];"));
        assert!(!hud.contains("hotbar_scales[i].clamp(0.75, 1.0)"));
        assert!(!include_str!("tooltip.rs").contains("hotbar_scales[i].clamp(0.75, 1.0)"));
        let clicks = include_str!("../app/clicks.rs");
        assert!(!clicks.contains("hotbar_scales[i].clamp(0.75, 1.0)"));
        assert!(!clicks.contains("self.hotbar_scales[i].clamp(0.75, 1.0)"));
    }

    /// A08-0351 — `IngameOptions.Draw`'s tail (`IngameOptions.cs:1465`) and
    /// `IngameFancyUI.Draw` (`IngameFancyUI.cs:227`) call
    /// `Main.DrawCursor(Main.DrawThickCursor())` with the default
    /// `smart = false` (`Main.cs:49320`, `:49402`): while the options window is
    /// open both layer-36 cursor passes in `draw_hud` must be non-smart.
    #[test]
    fn a08_0351_options_window_cursor_is_non_smart() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert_eq!(
            hud.matches("                smart_cursor && !options_window_open,\n").count(),
            2,
            "both cursor passes gate the smart arm on !options_window_open"
        );
        assert!(!hud.contains("                smart_cursor,\n"));
    }

    /// A08-0352 — `GUIHotbarDrawInner` (`Main.cs:44762-44779`) joins
    /// `!PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`) into the
    /// closed-hotbar hover gate with hbLocked/controlTorch/channel; the port's
    /// `closed_hotbar_hover` must carry the same `ignore_mouse_interface` term.
    #[test]
    fn a08_0352_closed_hotbar_hover_respects_ignore_mouse_interface() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let at = hud.find("let closed_hotbar_hover").expect("closed_hotbar_hover");
        let block_end = hud[at..].find("tooltip::hovered_slot(").expect("hovered_slot") + at;
        let gate = &hud[at..block_end];
        assert!(gate.contains("|| ignore_mouse_interface"), "{gate}");
        assert!(!hud.contains("`PlayerInput.IgnoreMouseInterface` has no port field"));
    }

    /// A08-0353 — `ItemSnippet.OnHover` (`ItemTagHandler.cs:29-33`) assigns
    /// `Main.HoverItem = _item.Clone()`; the clone keeps `Item.ResetStats`'
    /// `tooltipContext = -1` (`Item.cs:41137`), so the Journey research row
    /// gate (`Main.cs:21736`) must not treat a hovered chat item as context 0.
    #[test]
    fn a08_0353_chat_hover_item_context_is_minus_one() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        assert!(hud.contains(
            ".or_else(|| chat_state.hover_item.as_ref().map(|item| (-1, item)));"
        ));
        assert!(
            !hud.contains("chat_state.hover_item.as_ref().map(|item| (0, item))"),
            "chat hover must not use inventory context 0"
        );
    }

    /// A08-0354 — the hovered equipment page tab's `hoverItemName` label is
    /// drawn through layer 33's `MouseText(hoverItemName, rare, 0, mouseX + 6,
    /// mouseY + 6)` opaque-box arm (`Main.cs:42248-42254`, `:46586-46588`,
    /// `:20484-20488`): `mouse + 16` instead of the plain `mouse + 14`.
    #[test]
    fn a08_0354_page_tab_hover_name_uses_opaque_box_offset() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let at = hud
            .find("if let Some(text) = page_tab_text.as_deref()")
            .expect("page tab hover text");
        let block_end = hud[at..].find("\n    }").expect("page tab block end") + at;
        let block = &hud[at..block_end];
        assert!(
            block.contains("hover_name_mouse(mouse_pos, opaque_tooltip_box),"),
            "{block}"
        );
        assert!(!block.contains("tooltip::draw_mouse_text(r, lookups, mouse_pos, text, screen, pulse);"));
    }

    /// A08-0356 — `DrawBuilderAccToggles`' hovered toggle (`Main.cs:48718-48720`
    /// et al.) sets `player.mouseInterface = true`, queues
    /// `MouseTextNoOverride(...)` and sets `mouseText = true`; the port's
    /// layer-31 draw runs in `app/frame/draw.rs` before `draw_hud`, so the hover
    /// flag must be threaded into the pending-text / mouseInterface claims.
    #[test]
    fn a08_0356_builder_toggle_hover_claims_text_and_interface() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let sig_end = hud.find("\n) {\n    let zoom = ").expect("signature end");
        assert!(
            hud[..sig_end].contains("builder_toggle_hover: bool,"),
            "draw_hud takes the layer-31 hover flag"
        );
        let claims_at = hud.find("let text_claims = ").expect("text_claims");
        let claims_end = hud[claims_at..]
            .find("let other_text_claimed = ")
            .expect("other_text_claimed")
            + claims_at;
        assert!(
            hud[claims_at..claims_end].contains("|| builder_toggle_hover;"),
            "hovered builder toggle queues pending text"
        );
        let mi_at = hud.find("let mouse_interface = open_hover").expect("mouse_interface");
        let mi_end = hud[mi_at..]
            .find("if let Some(text) = sign_hover_text")
            .expect("sign gate")
            + mi_at;
        assert!(
            hud[mi_at..mi_end].contains("|| builder_toggle_hover;"),
            "hovered builder toggle claims mouseInterface"
        );
        let draw = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let hud_call = draw.find("ui::draw_hud(").expect("draw_hud call");
        assert!(
            draw[hud_call..].contains("builder_toggle_hover,"),
            "the draw caller hands the hover flag to draw_hud"
        );
    }

    /// A08-0358 — `PlayerInput.IgnoreMouseInterface` gates the grid rect
    /// (`Main.cs:42104`), the shop panel/cells (`:42896`, `:42908`) and the
    /// NPC dialog panel (`NPCChatPanel.cs:81`). The chest panel keeps the
    /// ungated `ChestUI.cs:84-87` FloatIntersect claim; `shop_hover` was
    /// already gated by A08-0140.
    #[test]
    fn a08_0358_layout_hover_claims_respect_ignore_mouse_interface() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let grid = hud.find("let over_inventory_grid").expect("over_inventory_grid");
        let shop = hud.find("let over_shop_grid").expect("over_shop_grid");
        let dialog = hud.find("let over_dialog").expect("over_dialog");
        let chest = hud.find("let over_chest_panel").expect("over_chest_panel");
        let reforge = hud.find("let over_reforge").expect("over_reforge");
        assert!(
            hud[grid..shop].contains("&& !ignore_mouse_interface"),
            "{}",
            &hud[grid..shop]
        );
        assert!(
            hud[shop..dialog].contains("!ignore_mouse_interface\n        && shop.is_some()"),
            "{}",
            &hud[shop..dialog]
        );
        assert!(
            hud[dialog..chest].contains(
                "!ignore_mouse_interface\n        && npc_chat::panel_claims_pointer("
            ),
            "{}",
            &hud[dialog..chest]
        );
        assert!(
            !hud[chest..reforge].contains("ignore_mouse_interface"),
            "ChestUI.cs:84-87 FloatIntersect has no IgnoreMouseInterface term"
        );
    }

    /// A08-0359 — `Main.cs:42677`/`:42735`: the reforge Apply button claims
    /// only while `reforgeItem.type > 0`; an empty slot leaves the button inert
    /// while the context-5 slot (`:42767`) still claims.
    #[test]
    fn a08_0359_reforge_button_claim_requires_non_empty_slot() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let at = hud.find("let over_reforge").expect("over_reforge");
        let block_end = hud[at..].find("let over_classic_guide").expect("classic guide") + at;
        let block = &hud[at..block_end];
        assert!(block.contains("reforge.is_some_and(|(slot_item, ..)| {"), "{block}");
        assert!(
            block.contains("(slot_item.kind != 0 && inventory::reforge_button_hit(mouse_pos))"),
            "{block}"
        );
    }

    /// A08-0360 — the local `mouse_interface` (the sign-preview gate,
    /// `Main.cs:44074`) includes the NewCraftingUI state rect
    /// (`NewCraftingUI.cs:399-402`), the hovered ChestUI buttons
    /// (`ChestUI.cs:266-276`), the buff hover (`Main.cs:44489`) and the
    /// defense counter (`:43287`).
    #[test]
    fn a08_0360_mouse_interface_includes_crafting_chest_buttons_and_buff_defense() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let mi_at = hud.find("let mouse_interface = open_hover").expect("mouse_interface");
        let mi_end = hud[mi_at..]
            .find("if let Some(text) = sign_hover_text")
            .expect("sign gate")
            + mi_at;
        let mi = &hud[mi_at..mi_end];
        assert!(
            mi.contains(
                "crafting_open && inventory_open && crafting::panel_hit(screen, lookups, mouse_pos)"
            ),
            "{mi}"
        );
        assert!(mi.contains("chest::chest_button_hit("), "{mi}");
        assert!(mi.contains("|| buff_hover_drawn"), "{mi}");
        assert!(mi.contains("|| defense_hover_text.is_some()"), "{mi}");
    }

    /// A08-0361 — `Main.cs:44762-44765`: a hovered closed-hotbar cell sets
    /// `mouseInterface` (and clears `cursorItemIconEnabled`) even when no name
    /// label draws; the local `mouse_interface` gate must include it.
    #[test]
    fn a08_0361_mouse_interface_includes_closed_hotbar_hover() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..].find("\nfn cursor_icon_text_gate(").expect("draw_hud end") + start;
        let hud = &src[start..end];
        let mi_at = hud.find("let mouse_interface = open_hover").expect("mouse_interface");
        let mi_end = hud[mi_at..]
            .find("if let Some(text) = sign_hover_text")
            .expect("sign gate")
            + mi_at;
        assert!(
            hud[mi_at..mi_end].contains("|| closed_hotbar_hover.is_some()"),
            "{}",
            &hud[mi_at..mi_end]
        );
    }

    /// A08-0362 — `ItemSlot.cs:3178-3181` stamps `Lang.inter[3]` only when
    /// `Main.hoverItemName == null`, but `Main.cs:2547`/`:46910` keep it `""`:
    /// the empty trash slot shows no air label.
    #[test]
    fn a08_0362_empty_trash_slot_has_no_air_label() {
        use inventory::HoverRef as H;
        assert_eq!(air_slot_hover_label(H::Trash), None);
    }

    /// C0533 — the per-frame crafting search result is cached by query,
    /// shown list and live TooltipContext inputs (`NewCraftingUI.cs:649-653`
    /// reruns the filter only when they change).
    #[test]
    fn a5_c0533_craft_search_cache_reuses_and_invalidates() {
        let mut cache = CraftSearchCache::default();
        let mut calls = 0;
        let r1 = cache.get_or_build("iron", &[4, 9, 12], 7, || {
            calls += 1;
            vec![4, 9]
        });
        assert_eq!(*r1, vec![4, 9]);
        assert_eq!(calls, 1);
        let r2 = cache.get_or_build("iron", &[4, 9, 12], 7, || {
            calls += 1;
            vec![99]
        });
        assert!(std::rc::Rc::ptr_eq(&r1, &r2), "same key hits the cache");
        assert_eq!(calls, 1);
        cache.get_or_build("iron", &[4, 9, 12], 8, || {
            calls += 1;
            vec![1]
        });
        assert_eq!(calls, 2, "context key change rebuilds");
        cache.get_or_build("gold", &[4, 9, 12], 8, || {
            calls += 1;
            vec![2]
        });
        assert_eq!(calls, 3, "query change rebuilds");
        cache.get_or_build("gold", &[4, 9], 8, || {
            calls += 1;
            vec![3]
        });
        assert_eq!(calls, 4, "shown list change rebuilds");

        // The context hash covers held crit and live player stats.
        let ctx = tooltip::TooltipContext::default();
        let mut ctx2 = tooltip::TooltipContext::default();
        ctx2.held_crit = 9;
        assert_ne!(craft_search_ctx_key(&ctx), craft_search_ctx_key(&ctx2));
        let world = tr_core::world::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&world);
        let kp0 = craft_search_ctx_key(&tooltip::TooltipContext {
            player: Some(&p),
            ..Default::default()
        });
        p.melee_damage = 1.3;
        let kp1 = craft_search_ctx_key(&tooltip::TooltipContext {
            player: Some(&p),
            ..Default::default()
        });
        assert_ne!(kp0, kp1);
        // draw_hud calls the cached wrapper instead of search_shown_with.
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let start = src.find("pub fn draw_hud(").expect("draw_hud");
        let end = src[start..]
            .find("fn cursor_icon_text_gate(")
            .expect("draw_hud end")
            + start;
        let hud = &src[start..end];
        assert!(hud.contains("craft_search_cached(craft_shown, &search, &base_tooltip_ctx)"));
        assert!(!hud.contains("crafting::search_shown_with("));
    }
}

/// `RemadeChatMonitor.DrawChat`'s row anchor (`RemadeChatMonitor.cs:84`):
/// `new Vector2(88f, Main.screenHeight - 30 - 28 - num5 * 22)` — the
/// bottom-left corner above the hotbar, newest row lowest, 22 px apart.
fn chat_row_anchor(screen_y: f32, row: usize) -> Vec2 {
    Vec2::new(88.0, screen_y - 30.0 - 28.0 - row as f32 * 22.0)
}

/// `ChatManager.DrawColorCodedStringWithShadow`'s default `spread = 2f`
/// (`ChatManager.cs:335`, `:343`) over `ShadowDirections` (`:30-35`):
/// `-X, +X, -Y, +Y`. Every chat row and the input line draw four black
/// passes at ±2 before the colour (K8-14).
pub(crate) const CHAT_SHADOW: [[f32; 2]; 4] = [
    [-2.0, 0.0],
    [2.0, 0.0],
    [0.0, -2.0],
    [0.0, 2.0],
];

/// `Main.imeCompositionStringColor` (`Main.cs:1955`) = `ChatColors.ServerMessage`
/// (`ChatColors.cs:13`: `new Color(255, 240, 20)`).
pub(crate) const IME_COMPOSITION_STRING_COLOR: [u8; 3] = crate::chat::COLOR_SERVER_MESSAGE;

/// `Main.DrawPlayerChat`'s input snippet list (`Main.cs:42060-42071`):
/// `ChatManager.ParseMessage(chatText, Color.White)` → the non-empty live
/// `IImeService.CompositionString` as a raw `TextSnippet` in
/// `imeCompositionStringColor` (`:42063-42067`) → the `"|"` blinker while
/// `textBlinkerState == 1` (`:42068-42071`). The `x` measurement and
/// `SetIMEPanelAnchor(new Vector2(88 + x, screenHeight - 36), 0)`
/// (`:42061-42062`) run on the parsed list BEFORE the composition append, so
/// they cover the typed text only.
pub(crate) fn chat_input_spans(
    text: &str,
    ime_composition: &str,
    blink_on: bool,
) -> Vec<crate::chat::ChatSpan> {
    let mut spans = crate::chat::parse_message(text, [255, 255, 255]);
    if !ime_composition.is_empty() {
        spans.push(crate::chat::ChatSpan {
            text: ime_composition.into(),
            color: IME_COMPOSITION_STRING_COLOR,
            kind: crate::chat::ChatSnippetKind::Text,
            delete_whole: false,
            text_original: ime_composition.into(),
            item: None,
        });
    }
    if blink_on {
        spans.push(crate::chat::ChatSpan {
            text: "|".into(),
            color: [255, 255, 255],
            kind: crate::chat::ChatSnippetKind::Text,
            delete_whole: false,
            text_original: "|".into(),
            item: None,
        });
    }
    spans
}

/// `ChatManager.WaveColor` (`ChatManager.cs:38-44`):
/// `num = mouseTextColor / 255f; color = Color.Lerp(color, Color.Black,
/// 1f - num); color.A = mouseTextColor;`. XNA `Color.Lerp` truncates each
/// channel to a byte — `(byte)(c + (0 - c) * (1 - num))` = `floor(c * m / 255)`
/// — so `m == 0` renders transparent black (`Lerp(..., 1)`), not full bright.
/// Returns the renderer tint `[r/255, g/255, b/255, m/255]`.
pub(crate) fn chat_wave_color(c: [u8; 3], m: u8) -> [f32; 4] {
    let num = m as f32 / 255.0;
    let amount = 1.0 - num;
    let ch = |v: u8| -> f32 {
        let f = v as f32;
        (f + (0.0 - f) * amount) as u8 as f32 / 255.0
    };
    [ch(c[0]), ch(c[1]), ch(c[2]), num]
}

/// The chat draw (`Main.DrawPlayerChat`, `Main.cs:42008-42085` +
/// `RemadeChatMonitor.DrawChat`): the blinker and the input strip live
/// inside the `drawingPlayerChat` arm only (`:42012-42082`), but
/// `chatMonitor.DrawChat(Main.drawingPlayerChat)` runs **unconditionally**
/// (`:42083`) — the fresh lines stay visible in the corner while the input
/// is closed, gated per line by `CanBeShownWhenChatIsClosed`
/// (`ChatMessageContainer.cs:23`). Rows anchor at
/// `(88, screenHeight - 30 - 28 - i*22)` (`RemadeChatMonitor.cs:84`),
/// the input line at `(88, screenHeight - 30)` (`Main.cs:42073`).
/// Also called from the fullscreen map's draw tail (`Main.cs:63865`'s
/// `DrawPlayerChat`, W4-e18 final sweep) — the same pass, the map batch, drawn
/// under `UIScaleMatrix` (`Main.cs:63862-63865`). `ui_scale` is `Main.UIScale`:
/// the in-world HUD batch already carries it in the renderer and passes `1.0`;
/// the fullscreen-map tail pins the renderer's `ui_scale` to 1.0 and passes the
/// applied scale, so every coordinate is multiplied by it here.
pub fn draw_chat(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    chat: &mut crate::chat::ChatMonitor,
    blinker: &mut chest::TextBlinker,
    ui_scale: f32,
    pulse: UiPulse,
    glyph_style: i32,
) {
    // `textBlinkerCount`/`textBlinkerState` (`Main.cs:42017-42031`) — the ONE
    // App-wide blinker (`App::text_blinker`), 20-frame toggle. The counter
    // advances once per rendered frame while the input is open (below),
    // exactly as `DrawPlayerChat` does; the chest rename, NPC chat and sign
    // editors share the same pair in the C#.
    // `RemadeChatMonitor.DrawChat` (`:55-97`): the newest-first log, 22 px
    // rows, `_showCount = 10` (`:25`); closed, the walk breaks at the
    // first line whose 600-tick timer expired (`:79-82`) — see
    // `ChatMonitor::visible_lines`.
    // `RemadeChatMonitor.Update` (`:117-124`) invalidates the wrap when
    // `Main.ChatLineWidthLimit` changes; `ChatMessageContainer.Refresh`
    // (`:60-77`) re-wraps at `Utils.WordwrapStringSmart(..., limit, 10)`
    // (`:70`). The port prepares lazily here (the C# keeps `_prepared`).
    // `Main.ChatLineWidthLimit` (`Main.cs:3035`): `(int)(screenWidth *
    // (1f / UIScale)) - 320` on the logical `screenWidth`. `ui_scale` is the
    // coordinate multiplier for this pass (`s` below: 1.0 for the HUD batch,
    // the applied scale for the fullscreen-map tail whose `screen` is
    // `close_screen = physical / close_scale`), NOT a second divisor.
    // A08-0151 — both callers hand `draw_chat` the LOGICAL screen, so the
    // limit is `(int)logical - 320` = `chat_line_width_limit(screen.x, 1.0)`;
    // passing `ui_scale` here double-divided the fullscreen-map chat width
    // (`physical / UIScale^2 - 320`).
    let s = ui_scale;
    let width_limit = crate::chat::chat_line_width_limit(screen.x, 1.0);
    if !chat.open {
        // `SetIMEPanelAnchor` only runs inside `drawingPlayerChat`
        // (`Main.cs:42017-42082`); the closed input releases the anchor.
        chat.ime_anchor = None;
    }
    if chat.open {
        // `Main.cs:42017-42031`: the shared blinker advances once per drawn frame.
        blinker.advance();
        // `DoUpdate_HandleChat` only runs while `drawingPlayerChat`
        // (`Main.cs:18579-18585`); the input trim is part of that pass.
        chat.trim_input_width(width_limit, |t| {
            text::hud_text_width(r, lookups, t, 1.0)
        });
    }
    chat.prepare_wrap(lookups.ui_font.as_ref(), width_limit);
    // c2544 — C# `DrawPlayerChat` draws the `Text_Back` strip and the input
    // line first (`Main.cs:42037-42073`) and only then calls
    // `chatMonitor.DrawChat(drawingPlayerChat)` (`:42083`), so the log rows
    // paint LAST, over the strip and input (`RemadeChatMonitor.cs:84`).
    if chat.open {
        // The `Text_Back` strip (`:40947-40976`): a head piece (the sheet minus
        // 100 px), 300 px middle tiles, then the trimmed tail — the source runs
        // the same three-piece loop for `screenWidth > 800`.
        if let Some(sheet) = lookups.ui_text_back {
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            let y = screen.y - 36.0;
            let h = sheet.height as f32;
            let w = sheet.width as f32;
            let head = (w - 100.0).max(0.0);
            let mut draw_piece = |x: f32, piece_w: f32, src_x: f32, src_w: f32| {
                if piece_w <= 0.0 || src_w <= 0.0 {
                    return;
                }
                let x0 = sheet.x as f32 + src_x;
                let uv = [x0 / aw, sheet.y as f32 / ah, (x0 + src_w) / aw, (sheet.y as f32 + h) / ah];
                r.push_ui_sprite(
                    [x * s, y * s],
                    [piece_w * s, h * s],
                    uv,
                    [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0],
                );
            };
        // `if (screenWidth > 800)` (`Main.cs:42033-42058`): wide screens tile
        // head + 300 px middles + trimmed tail; `<= 800` draws the full
        // `Text_Back` sheet once at `(78, screenHeight - 36)`.
        if screen.x > 800.0 {
            // `num = screenWidth - 300` paces the loop; `num2 += 400`
            // (`:42039`) advances past the head, then 300 px per middle tile.
            let mut num = screen.x - 300.0;
            let mut x = 78.0;
            draw_piece(x, head, 0.0, head);
            x += 400.0;
            num -= 400.0;
            while num > 0.0 {
                if num > 300.0 {
                    draw_piece(x, 300.0, 100.0, w - 200.0);
                    x += 300.0;
                    num -= 300.0;
                } else {
                    let tail = num;
                    draw_piece(x, tail, w - tail, tail);
                    num = 0.0;
                }
            }
        } else {
            draw_piece(78.0, w, 0.0, w);
        }
        }
        // c2546 (`Main.cs:42060-42071`): the C# runs
        // `ChatManager.ParseMessage(Main.chatText, Color.White)`, appends the
        // live `Platform.Get<IImeService>().CompositionString` snippet in
        // `imeCompositionStringColor` when non-empty (`:42063-42067`), then
        // appends the blinker snippet — the span order lives in
        // [`chat_input_spans`]. The four ±2 shadow passes stay (K8-14).
        //
        // `SetIMEPanelAnchor(new Vector2(88 + x, screenHeight - 36), 0)`
        // (`:42061-42062`): `x` is the width of the parsed `chatText` list
        // BEFORE the composition and blinker appends. The anchor is recorded
        // on the monitor (`logical * s`) for `app/loop.rs` to push into the
        // window's `set_ime_cursor_area`.
        let typed_spans = chat_input_spans(&chat.text, "", false);
        let mut anchor_x = 88.0f32;
        for span in &typed_spans {
            anchor_x += match span.kind {
                crate::chat::ChatSnippetKind::Item => 24.0,
                crate::chat::ChatSnippetKind::Glyph { .. } => 26.0,
                _ => text::hud_text_width(r, lookups, &span.text, 1.0),
            };
        }
        chat.ime_anchor = Some((anchor_x * s, (screen.y - 36.0) * s));
        // The live IME composition (`Platform.Get<IImeService>().CompositionString`,
        // `:42063-42067`) is fed from winit `Ime::Preedit`/`Commit` in
        // `app/loop.rs` onto `ChatMonitor::ime_composition`.
        let input_spans = chat_input_spans(&chat.text, &chat.ime_composition, blinker.on);
        let input_y = (screen.y - 30.0) * s;
        for [dx, dy] in CHAT_SHADOW {
            let mut x = 88.0 * s;
            for span in &input_spans {
                match span.kind {
                    crate::chat::ChatSnippetKind::Glyph { .. } => x += 26.0 * s,
                    // c2545: shadow pass skips the item icon (`Color.Black`) but
                    // keeps the 24 px box (`ItemTagHandler.cs:42-49`).
                    crate::chat::ChatSnippetKind::Item => x += 24.0 * s,
                    _ => {
                        x += text::hud_text_run(
                            r,
                            lookups,
                            x + dx * s,
                            input_y + dy * s,
                            s,
                            [0.0, 0.0, 0.0, 1.0],
                            &span.text,
                        );
                    }
                }
            }
        }
        // `ChatManager.WaveColor` over the default-White input snippet: the
        // raw `Main.mouseTextColor` (no 0→255 substitution; `m == 0` is
        // `Color.Lerp(color, Black, 1)` = transparent black, `ChatManager.cs:38-44`).
        let m = chat.wave_color;
        let f = m as f32 / 255.0;
        let mut x = 88.0 * s;
        for span in &input_spans {
            match span.kind {
                crate::chat::ChatSnippetKind::Glyph { index, style } => {
                    // `GlyphSnippet.UniqueDraw` colour pass
                    // (`GlyphTagHandler.cs:120-145`); the shadow arms above
                    // skip it (`color != Color.Black`, `:123`).
                    draw_chat_glyph(
                        r,
                        lookups,
                        index,
                        style,
                        x,
                        input_y,
                        s,
                        glyph_style,
                        pulse.global_time,
                        [f, f, f, f],
                    );
                    x += 26.0 * s;
                    continue;
                }
                crate::chat::ChatSnippetKind::Item => {
                    draw_chat_item_icon(r, lookups, span, x, input_y, s, pulse);
                    x += 24.0 * s;
                    continue;
                }
                _ => {}
            }
            // `ChatManager.WaveColor` over the default-White input snippet.
            let c = chat_wave_color(span.color, m);
            x += text::hud_text_run(r, lookups, x, input_y, s, c, &span.text);
        }
    }
    for (i, line) in chat.visible_lines(chat.open).enumerate() {
        let anchor = chat_row_anchor(screen.y, i);
        let (ax, ay) = (anchor.x * s, anchor.y * s);
        // `RemadeChatMonitor.DrawChat` (`:83`) feeds each row's
        // `GetSnippetWithInversedIndex` array to
        // `ChatManager.DrawColorCodedStringWithShadow` (`:239-244`): the
        // four ±2 shadow passes over the whole positioned row, then each
        // snippet in its own `GetVisibleColor` (the parsed `[c/HEX:]`,
        // `[a:]`, `[i:]`, `[n:]`/`[g:]` tints, K8-16/17).
        let mut spans = line.spans.as_slice();
        let fallback;
        if spans.is_empty() {
            fallback = [crate::chat::ChatSpan {
                text: line.text.clone(),
                color: line.color,
                kind: crate::chat::ChatSnippetKind::Text,
                delete_whole: false,
                text_original: line.text.clone(),
                item: None,
            }];
            spans = fallback.as_slice();
        }
        // `ChatManager.WaveColor` (`ChatManager.cs:38-44`) over the row's
        // `GetVisibleColor`: `Color.Lerp(color, Black, 1 - m/255)` with the
        // byte-truncated channels and `A = m` ([`chat_wave_color`]).
        let wave = |c: [u8; 3]| -> [f32; 4] { chat_wave_color(c, chat.wave_color) };
        for [dx, dy] in CHAT_SHADOW {
            let mut x = ax;
            for span in spans {
                match span.kind {
                    // `ChatManager.cs:138-148`: the glyph's `UniqueDraw` is
                    // 26*scale; the row advance must match the wrap (F12).
                    crate::chat::ChatSnippetKind::Glyph { .. } => x += 26.0 * s,
                    // c2545: the shadow pass passes `Color.Black`, so
                    // `ItemSnippet.UniqueDraw` skips the icon (`color !=
                    // Color.Black`, `ItemTagHandler.cs:42`) but keeps the
                    // 24 px box (`:49`, `32 * 0.75`).
                    crate::chat::ChatSnippetKind::Item => x += 24.0 * s,
                    _ => {
                        x += text::hud_text_run(
                            r,
                            lookups,
                            x + dx * s,
                            ay + dy * s,
                            s,
                            [0.0, 0.0, 0.0, 1.0],
                            &span.text,
                        );
                    }
                }
            }
        }
        let mut x = ax;
        for span in spans {
            match span.kind {
                crate::chat::ChatSnippetKind::Glyph { index, style } => {
                    // `GlyphSnippet.UniqueDraw` colour pass
                    // (`GlyphTagHandler.cs:120-145`); the shadow pass above
                    // skips it (`color != Color.Black`, `:123`).
                    draw_chat_glyph(
                        r,
                        lookups,
                        index,
                        style,
                        x,
                        ay,
                        s,
                        glyph_style,
                        pulse.global_time,
                        wave(span.color),
                    );
                    x += 26.0 * s;
                    continue;
                }
                crate::chat::ChatSnippetKind::Item => {
                    draw_chat_item_icon(r, lookups, span, x, ay, s, pulse);
                    x += 24.0 * s;
                    continue;
                }
                _ => {}
            }
            x += text::hud_text_run(r, lookups, x, ay, s, wave(span.color), &span.text);
        }
    }

}

/// c2545 — `ItemTagHandler.ItemSnippet.UniqueDraw` (`ItemTagHandler.cs:35-51`):
/// `[i:...]` draws the item through `ItemSlot.Draw(spriteBatch, ref _item,
/// context: 14, position - new Vector2(10f) * Main.inventoryScale,
/// Color.White)` with `scale = Main.inventoryScale = 0.75` — a 24 px icon
/// (`32 * 0.75`) with no slot background (context 14's `flag3`,
/// `ItemSlot.cs:2225-2229`) and `ChatManager` skips the snippet text
/// (`ChatManager.cs:230-233`). The tag is parsed back through
/// `chat::item_from_tag` (`[item...]` normalised to `[i...]`).
pub(crate) fn draw_chat_item_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    span: &crate::chat::ChatSpan,
    x: f32,
    y: f32,
    ui_scale: f32,
    pulse: UiPulse,
) {
    // A08-0229 — `UniqueDraw` draws the same parsed `Item` instance the
    // snippet keeps (`_item`, `ItemTagHandler.cs:13,46`); input/IME spans
    // built without the cache still fall back to the tag re-parse.
    let Some(item) = span.item.or_else(|| {
        let tag = span.text_original.replacen("[item", "[i", 1);
        crate::chat::item_from_tag(&tag)
    }) else {
        return;
    };
    const SCALE: f32 = 0.75;
    let slot_scale = SCALE * ui_scale;
    slot::draw_slot(
        r,
        lookups,
        &item,
        x - 10.0 * slot_scale,
        y - 10.0 * slot_scale,
        14,
        0,
        false,
        slot_scale,
        [1.0; 4],
        pulse,
        None,
        0,
        true,
        false,
    );
}

/// `GlyphTagHandler.GlyphSnippet.UniqueDraw` (`GlyphTagHandler.cs:120-145`):
/// draws the `TextureAssets.TextGlyph[0]` (`Images/UI/Glyphs_0`) `25 x 3` frame
/// at the snippet position (`GlyphsScale` / `GlyphsOffset` are the stock
/// `1` / `0`, `:152-154`). Row = `ForcedStyle` else `GlyphSnippet.GlyphStyle`
/// (`settings.glyph_style`) else `GetAutoRow` (row 0 outside Steam,
/// `:82-118`); index 25 blinks between frames 17/18 every 0.3 s
/// (`GlobalTimeWrappedHourly % 0.6f < 0.3f`, `:138`). The shadow pass passes
/// `Color.Black` and is skipped by the caller (`:123`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_chat_glyph(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    index: i32,
    style: Option<u8>,
    x: f32,
    y: f32,
    ui_scale: f32,
    glyph_style: i32,
    global_time: f32,
    color: [f32; 4],
) {
    let Some(sheet) = lookups.ui_glyph_sheet else {
        return;
    };
    let row: i32 = match style {
        Some(s) => s as i32,
        None if glyph_style >= 0 => glyph_style,
        None => 0,
    }
    .clamp(0, 2);
    let frame_x = if index == 25 {
        if global_time % 0.6 < 0.3 { 17 } else { 18 }
    } else {
        index
    };
    if !(0..25).contains(&frame_x) {
        return;
    }
    let fw = sheet.width as f32 / 25.0;
    let fh = sheet.height as f32 / 3.0;
    if fw <= 0.0 || fh <= 0.0 {
        return;
    }
    let aw = lookups.atlas_size.0 as f32;
    let ah = lookups.atlas_size.1 as f32;
    let sx = sheet.x as f32 + fw * frame_x as f32;
    let sy = sheet.y as f32 + fh * row as f32;
    let uv = [sx / aw, sy / ah, (sx + fw) / aw, (sy + fh) / ah];
    r.push_ui_sprite([x, y], [fw * ui_scale, fh * ui_scale], uv, color);
}
