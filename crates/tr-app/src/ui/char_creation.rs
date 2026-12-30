//! The character creation screen (`Main.menuMode == 888`'s
//! `UICharacterCreation`): the 500x384 root, the animated 80x80 player
//! preview, the ten-slot categories bar, the Info / HSL / Hairstyles /
//! Cloth-styles middle menus and the Back/Create pair — a faithful immediate
//! port, the same `layout()` + `draw()` shape as `ui/char_select.rs`
//! (plan §"Screen-model ruling").
//!
//! What the C# keeps on the `UIState` itself (`_selectedPicker`, the
//! `UICharacterCreation.dirty` flag, the slider grab) rides
//! [`CreationState`] next to the [`NewPlayerDraft`] (the `Main.PendingPlayer`
//! port) — the exact value the mode-40 discard round-trip parks in
//! `App.front_backup` (`UICharacterCreation.BackupConfirmationState`).
//!
//! Every draw reads the sheets from `Lookups` `Option`s: a missing sheet draws
//! nothing, so `Lookups::default()` renders blank chrome and panics nowhere
//! (plan Review Focus 7).
//!
//! Also not ported (accepted documented deviation): the ctor's
//! `GameTipsDisplay` (`:170`) — the rotating hint line the `Draw` tail updates
//! and paints under the panel (`:2020-2035`, `_tips.Update()` at `:2020`,
//! `_tips.Draw()` at `:2034`); the ANALYSIS pass records it in Task 9.

use glam::Vec2;
use serde_json::json;
use std::collections::HashMap;
use tr_core::UnifiedRandom;
use tr_render::SpriteRenderer;

use crate::render::BgTex;
use crate::render::entities::PlayerAssets;
use crate::render::player_layers::{
    flip_uv, front_arm_cell, hair_draw_offset, hair_settings, hair_uv, hair_uv_height,
    headgear_composite_shift, player_cell_uv, player_frame_uv,
};

use super::cards::{fat_button_style, fat_button_style_after_hover_out};
use super::color;
use super::in_rect;
use super::panel;
use super::push_whole;
use super::sliders;
use super::text::{
    BORDER_STRING_SHADOW, BorderFont, border_string, draw_border_string, hud_text, hud_text_width,
    large_text_width,
};
use super::uistate;
use crate::assets;

// --- The draft (Main.PendingPlayer) ------------------------------------------

/// `Main.PendingPlayer` — the fields the screen edits. Defaults from
/// `Player.cs:812,2538-2552` and `difficulty = 0`
/// (`UICharacterCreation.cs:169`'s ctor assignment).
#[derive(Clone, Debug, PartialEq)]
pub struct NewPlayerDraft {
    /// `Player.name = ""` (`Player.cs:812`).
    pub name: String,
    /// `this._player.difficulty = 0` (`UICharacterCreation.cs:169`).
    pub difficulty: u8,
    /// `public int hair;` (`Player.cs:2552`) — default 0.
    pub hair: i32,
    /// `public int skinVariant` — the cloth style
    /// (`Click_CharClothStyle`, `UICharacterCreation.cs:1304-1318`).
    pub skin_variant: i32,
    /// `public Color hairColor = new Color(215, 90, 55)` (`Player.cs:2538`).
    pub hair_color: [u8; 4],
    /// `public Color eyeColor = new Color(105, 90, 75)` (`Player.cs:2542`).
    pub eye_color: [u8; 4],
    /// `public Color skinColor = new Color(255, 125, 90)` (`Player.cs:2540`).
    pub skin_color: [u8; 4],
    /// `public Color shirtColor = new Color(175, 165, 140)` (`Player.cs:2544`).
    pub shirt_color: [u8; 4],
    /// `public Color underShirtColor = new Color(160, 180, 215)` (`Player.cs:2546`).
    pub undershirt_color: [u8; 4],
    /// `public Color pantsColor = new Color(255, 230, 175)` (`Player.cs:2548`).
    pub pants_color: [u8; 4],
    /// `public Color shoeColor = new Color(160, 105, 60)` (`Player.cs:2550`).
    pub shoe_color: [u8; 4],
    /// W4-e10 — `Player.voiceVariant` (`Player.cs:1330`, ctor default 1
    /// `:56772`): the hurt-voice family the picker cycles
    /// (`PlayerVoiceID.VariantOrder` {1,2,3}).
    pub voice_variant: i32,
    /// W4-e10 — `Player.voicePitchOffset` (`Player.cs:1332`, default 0): the
    /// pitch slider's value, quantized to 1/20 steps (`:681-685`).
    pub voice_pitch_offset: f32,
    /// `UICharacterCreation.dirty` (`:154`): the Draw-time check of `:2036-2046`
    /// — the name went non-empty or the template (hair/cloth/colours) left
    /// [`NewPlayerDraft::new`]'s initial state. Back consults it (`:1240`).
    pub dirty: bool,
}

impl Default for NewPlayerDraft {
    fn default() -> Self {
        Self::new()
    }
}

impl NewPlayerDraft {
    /// `Main.PendingPlayer = new Player()` (`UICharacterSelect.cs:110`) — the
    /// field initializers of `Player.cs:812,2538-2552`, plus the ctor's
    /// `difficulty = 0` (`UICharacterCreation.cs:169`).
    pub fn new() -> Self {
        Self {
            name: String::new(),
            difficulty: 0,
            hair: 0,
            skin_variant: 0,
            hair_color: [215, 90, 55, 255],    // `Player.cs:2538`
            eye_color: [105, 90, 75, 255],     // `Player.cs:2542`
            skin_color: [255, 125, 90, 255],   // `Player.cs:2540`
            shirt_color: [175, 165, 140, 255], // `Player.cs:2544`
            undershirt_color: [160, 180, 215, 255], // `Player.cs:2546`
            pants_color: [255, 230, 175, 255], // `Player.cs:2548`
            shoe_color: [160, 105, 60, 255],   // `Player.cs:2550`
            voice_variant: 1,                  // `Player.cs:56772`
            voice_pitch_offset: 0.0,           // `Player.cs:1332`
            dirty: false,
        }
    }

    /// The colour one of the seven colour categories edits — the
    /// `ApplyPendingColor` switch (`UICharacterCreation.cs:1164-1189`) read
    /// back. `id` is the `CategoryId` (3..=9; anything else is `None` —
    /// CharInfo/Clothing/HairStyle carry no picker colour).
    pub fn color_of(&self, id: usize) -> Option<[u8; 4]> {
        Some(match id {
            3 => self.hair_color,
            4 => self.eye_color,
            5 => self.skin_color,
            6 => self.shirt_color,
            7 => self.undershirt_color,
            8 => self.pants_color,
            9 => self.shoe_color,
            _ => return None,
        })
    }

    /// The [`ApplyPendingColor`](UICharacterCreation.cs) switch (`:1164-1189`).
    pub fn set_color_of(&mut self, id: usize, c: [u8; 4]) {
        match id {
            3 => self.hair_color = c,
            4 => self.eye_color = c,
            5 => self.skin_color = c,
            6 => self.shirt_color = c,
            7 => self.undershirt_color = c,
            8 => self.pants_color = c,
            9 => self.shoe_color = c,
            _ => {}
        }
    }

    /// `GetPlayerTemplateValues() != initialState` (`UICharacterCreation.cs:
    /// 2042-2045`): the serialized template covers hair, clothing style, the
    /// voice pair (W4-e10) and the seven colours — not the name and not the
    /// difficulty.
    pub fn template_dirty(&self) -> bool {
        let initial = Self::new();
        self.hair != initial.hair
            || self.skin_variant != initial.skin_variant
            || self.voice_variant != initial.voice_variant
            || self.voice_pitch_offset != initial.voice_pitch_offset
            || self.hair_color != initial.hair_color
            || self.eye_color != initial.eye_color
            || self.skin_color != initial.skin_color
            || self.shirt_color != initial.shirt_color
            || self.undershirt_color != initial.undershirt_color
            || self.pants_color != initial.pants_color
            || self.shoe_color != initial.shoe_color
    }

    /// The Draw-time dirty check (`:2036-2046`), run once per frame while the
    /// flag is clear — exactly like the source's `if (!dirty)` gate.
    pub fn refresh_dirty(&mut self) {
        if !self.dirty {
            // `if (!string.IsNullOrEmpty(_player.name)) dirty = true;` (`:2038`).
            self.dirty = !self.name.is_empty() || self.template_dirty();
        }
    }
}

/// The screen state the C# keeps on the `UICharacterCreation` itself, riding
/// the parked `FrontScreen` so the mode-40 No branch restores the exact screen
/// (`BackupConfirmationState`, `UICharacterCreation.cs:1215`).
#[derive(Clone, Debug, PartialEq)]
pub struct CreationState {
    /// `Main.PendingPlayer`'s port.
    pub draft: NewPlayerDraft,
    /// `_selectedPicker` (`:80`): the active category, `CategoryId` 0..=9.
    pub category: usize,
    /// `_lastSelectedHairstyle == null`'s port (`:138`): cleared until a hair
    /// button is clicked, gating `TryAutoAssigningHair`'s per-cloth-style
    /// default (`:631-637`).
    pub hair_picked: bool,
    /// `UISliderBase.CurrentLockedSlider`'s port for the three HSL bars —
    /// 0 none, 1..=3 Hue/Saturation/Luminance while the button is held.
    pub hsl_grab: u8,
    /// W4-e10 — `UISliderBase.CurrentLockedSlider == _pitchSlider`'s port
    /// (`UIColoredSlider.cs:77-97`): the pitch bar's drag latch.
    pub pitch_grab: bool,
    /// W4-e10 — `_oldMaleForVoiceAutoSwitch` (`:136`, default true): the
    /// gender the voice auto-switch last saw (`UpdateSelectedGender`,
    /// `:1332-1356`).
    pub old_male_for_voice: bool,
    /// W4-e10 — `_playedVoicePreviewThisFrame` (`:144`): the per-frame
    /// preview latch (`PlayVoicePreview`, `:1540-1548`), cleared at the head
    /// of every update (`:178`).
    pub played_voice_preview: bool,
    /// W4-e10 — `_pitchChanged`/`_pitchChangedCooldown` (`:158-160`): the
    /// 3-tick debounce before a pitch drag's preview plays (`PitchSlider-
    /// Update`, `:649-656`; `PitchChanged`, `:658-662`).
    pub pitch_changed: bool,
    pub pitch_changed_cooldown: i32,
    /// W4-e10 — `_soundedUsage` (`UIColoredSlider.cs:31`): the pitch bar's
    /// one-Menu_Tick-per-grab latch (`:83-92`).
    pub pitch_sounded_usage: bool,
    /// W4-e10 — `_alreadyHovered` (`UIColoredSlider.cs:29`): the pitch bar's
    /// hover-edge Menu_Tick latch (`:134-143`).
    pub pitch_already_hovered: bool,
    /// W4-g22 DOC-SWEEP — `UIColoredSlider._alreadyHovered` (`:134-142`):
    /// the per-bar hover latch, 12 once per enter (`:136`).
    pub hsl_hovered: [bool; 3],
    /// W4-g22 DOC-SWEEP — `UIColoredSlider._soundedUsage` (`:83-92`): the
    /// per-bar drag latch, 12 once per held-drag spell (`:85`).
    pub hsl_sounded: [bool; 3],
    /// W4-g22 — did a bar grab `CurrentLockedSlider` on THIS pass (`:104-107`)?
    /// The lock is latched after the write test (`:87-90`), so the latch frame
    /// writes nothing and must not fire the `_soundedUsage` tick; consumed and
    /// cleared by [`hsl_slider_cues`].
    pub hsl_latched: bool,
    /// `Main.mouseTextColor` (`Main.cs:18494-18505`, 190..=255): the hover
    /// tooltip's centre tint (`UICharacterCreation.cs:2017`). The App owns the
    /// accumulator (`DoUpdate_AnimateCursorColors`) and copies it in before
    /// [`draw`].
    pub mouse_text_color: u8,
    /// `UIScrollbar._viewPosition` (`UIScrollbar.cs:22`) for the hairstyle
    /// list's bar (`MakeHairstylesMenu`, `UICharacterCreation.cs:274-282`).
    /// The grid rows ride `-hair_scroll` exactly like `UIList.DrawSelf` moves
    /// `_innerList.Top` (`UIList.cs:181`). The C# stores it on the
    /// `UIScrollbar` element, which rides the screen state here.
    pub hair_scroll: f32,
    /// `UIScrollbar._isDragging` (`UIScrollbar.cs:24`): the handle-grab
    /// latch; `LeftMouseDown` sets it, `LeftMouseUp` clears it (`:126-143`).
    pub hair_drag: bool,
    /// `UIScrollbar._dragYOffset` (`UIScrollbar.cs:25`): the pointer offset
    /// inside the handle when the grab began (`:134-135`).
    pub hair_drag_offset: f32,
    /// `UIScrollbar._isHoveringOverHandle` (`UIScrollbar.cs:26`): the handle
    /// hover latch, 12 on the false→true edge (`:117-119`).
    pub hair_hover: bool,
    /// The previous frame's `Main.mouseLeft` — the press edge that starts the
    /// drag/jump, since the immediate-mode draw only sees the held state
    /// (`UIScrollbar.LeftMouseDown` is a press event).
    pub hair_mouse_was_down: bool,
    /// `_currentColorHSL` (`:165`): the retained scaled-HSL triple the three
    /// bars read and write. Seeded by `SelectColorPicker` (`:1834-1859`),
    /// `Click_RandomizeSingleColor` (`:1784`) and `Click_PasteHex` (`:1343`);
    /// `UpdateHSLValue` writes only the dragged component (`:1102-1124`),
    /// never re-derives the other two from the quantised RGB.
    pub color_hsl: [f32; 3],
    /// `_maleArmor` (`:146`): the armour-preview item trio for male previews
    /// (`EquipArmor*`, `:530-613`; `UpdatePreviewItems`, `:637-647`). The
    /// armour buttons write both sets.
    pub male_armor: [u16; 3],
    /// `_femaleArmor` (`:148`): the female preview trio (Formal/Swimming
    /// differ from the male set, `:580-612`).
    pub female_armor: [u16; 3],
    /// `_previewArmorButton[0]`'s tint — `SetColor(this._player.hairColor)`
    /// runs once in `BuildPage` (`UICharacterCreation.cs:354`) and nothing
    /// refreshes it (`UpdateColorPickers` only touches `:1863-1874`), so the
    /// Item 271 "None" wig keeps the hair colour the screen opened with.
    pub armor_none_tint: [u8; 4],
    /// `_charName`'s last `SetContents` text (`UICharacterNameButton.cs:85-99`):
    /// written only by `OnFinishedNaming`/`OnFinishedNamingAndCreating`
    /// (`UICharacterCreation.cs:1684-1702`), never by `Click_Naming` — the
    /// plate keeps the stale name while the keyboard is up or after a cancel.
    pub name_display: String,
    /// `FadedMouseOut`'s state: the Back panel's first hover-out has happened,
    /// so its idle background is `(63,82,151)*0.8` instead of the ctor's
    /// `*0.7` (`UICharacterCreation.cs:1231-1235` vs `UIPanel.cs:20`).
    pub back_hovered_ever: bool,
    /// The Create panel's [`CreationState::back_hovered_ever`] twin.
    pub create_hovered_ever: bool,
    /// `UIHairStyleButton._framesToSkip` (`UIHairStyleButton.cs:23,36-39`):
    /// the hair grid's per-frame stagger, driven by the menu's draw count —
    /// button `i` skips its head for the first `i` menu frames.
    pub hair_content_frame: u32,
}

impl CreationState {
    /// `NewCharacterClick` (`UICharacterSelect.cs:109-113`): a fresh
    /// `PendingPlayer` on the CharInfo menu (`Click_CharInfo`'s seed, `:233`).
    pub fn new() -> Self {
        let draft = NewPlayerDraft::new();
        Self {
            color_hsl: rgb_to_hsl_scaled(draft.hair_color),
            armor_none_tint: draft.hair_color, // `BuildPage`'s one-time `SetColor`
            name_display: String::new(),       // the ctor's `SetContents(null)`
            draft,
            category: 0,
            hair_picked: false,
            hsl_grab: 0,
            pitch_grab: false,
            old_male_for_voice: true, // `:136`
            played_voice_preview: false,
            pitch_changed: false,
            pitch_changed_cooldown: 0,
            pitch_sounded_usage: false,
            pitch_already_hovered: false,
            hsl_hovered: [false; 3],
            hsl_sounded: [false; 3],
            hsl_latched: false,
            // `Main.mouseTextColor` starts saturated and pulses down to 190.
            mouse_text_color: 255,
            hair_scroll: 0.0,
            hair_drag: false,
            hair_drag_offset: 0.0,
            hair_hover: false,
            hair_mouse_was_down: false,
            male_armor: [0; 3],
            female_armor: [0; 3],
            back_hovered_ever: false,
            create_hovered_ever: false,
            hair_content_frame: 0,
        }
    }
}

impl Default for CreationState {
    fn default() -> Self {
        Self::new()
    }
}

/// The seven draft colours the preview tints (`Main.PlayerRenderer.DrawPlayer`'s
/// per-part colours, `UICharacter.cs:118`; the category stack tint, `UICharacterCreation.cs:800-808`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewColors {
    pub hair: [u8; 4],
    pub eye: [u8; 4],
    pub skin: [u8; 4],
    pub shirt: [u8; 4],
    pub undershirt: [u8; 4],
    pub pants: [u8; 4],
    pub shoe: [u8; 4],
}

impl From<&NewPlayerDraft> for PreviewColors {
    fn from(d: &NewPlayerDraft) -> Self {
        Self {
            hair: d.hair_color,
            eye: d.eye_color,
            skin: d.skin_color,
            shirt: d.shirt_color,
            undershirt: d.undershirt_color,
            pants: d.pants_color,
            shoe: d.shoe_color,
        }
    }
}

// --- The variant / hairstyle texture seam -------------------------------------
//
// Vanilla's creation screen draws the preview from `TextureAssets.Players
// [skinVariant, part]` and the hair grid from `TextureAssets.PlayerHair[hair]`
// (`UIHairStyleButton.cs:70-74`, `UICharacter.cs:118`). The port used to pass
// the single base male set from `PlayerAssets`, so every cloth style and every
// hairstyle produced the same picture. These helpers resolve a variant's sheet
// through `PlayerDataInitializer`'s `CopyVariant` chain and address the packed
// hairstyle sheets by name; `assets::load_static_sheets` packs both families.

/// A packed sheet as the [`BgTex`] handle the layer helpers take, resolved at
/// draw time from the renderer's sheet table (the draw-time twin of
/// `make_player_assets`'s `sky_tex`). `None` when the atlas did not pack it —
/// the same silent no-draw the C# has for a missing asset.
fn sheet_tex(r: &SpriteRenderer, name: &str) -> Option<BgTex> {
    let uv = *r.sheets.get(name)?;
    let (aw, ah) = (r.atlas_size.0 as f32, r.atlas_size.1 as f32);
    Some(BgTex {
        uv,
        w: (uv[2] - uv[0]) * aw,
        h: (uv[3] - uv[1]) * ah,
    })
}

/// `TextureAssets.Players[skinVariant, part]`'s source variant — the
/// `PlayerDataInitializer.Load` chain: a variant copies a parent
/// (`CopyVariant`, `Initializers/PlayerDataInitializer.cs:35-41`) and then
/// replaces only its own pieces (`LoadVariant`, `:27-33`). A part the variant
/// does not own is the parent's sheet, recursively; variant 0 owns everything
/// the screen reads. (The display-doll variants 10/11 additionally alias
/// several parts onto their piece 2, `:115-124`/`:131-140`; those variants are
/// not in `_validClothStyles`, so the creation screen never reaches them.)
pub fn player_texture_source(variant: u8, part: u8) -> u8 {
    let mut v = if (variant as usize) < assets::PLAYER_VARIANT_PARENT.len() {
        variant
    } else {
        0
    };
    for _ in 0..assets::PLAYER_VARIANT_PARENT.len() {
        if assets::PLAYER_VARIANT_PIECES[v as usize].contains(&part) {
            return v;
        }
        let parent = assets::PLAYER_VARIANT_PARENT[v as usize];
        if parent == v {
            break;
        }
        v = parent;
    }
    // No variant lists the part (the count-only pieces 14 etc.); keep the base
    // sheet instead of aliasing an unrelated variant's file.
    0
}

/// `TextureAssets.PlayerHair[hair]`'s atlas name: the array is indexed 0..228
/// but the files are `Player_Hair_{index + 1}`
/// (`Initializers/AssetInitializer.cs:155-158`). `None` outside the array (the
/// C# would index out of bounds).
pub fn hair_sheet_name(hair: i32) -> Option<String> {
    if (0..assets::PLAYER_HAIR_SHEETS as i32).contains(&hair) {
        Some(format!("Player_Hair_{}", hair + 1))
    } else {
        None
    }
}

/// `TextureAssets.PlayerHairAlt[hair]`'s sheet name (`Player_HairAlt_{index + 1}`,
/// `Initializers/AssetInitializer.cs:155-158`): the ALT strip the `hatHair`
/// arms draw (`PlayerDrawLayers.cs:204, 2104-2108`).
fn hair_alt_sheet_name(hair: i32) -> Option<String> {
    if (0..assets::PLAYER_HAIR_SHEETS as i32).contains(&hair) {
        Some(format!("Player_HairAlt_{}", hair + 1))
    } else {
        None
    }
}

/// The atlas name of one `TextureAssets.Players[variant, part]` sheet: the
/// `CopyVariant` chain ([`player_texture_source`]) plus the display-doll alias
/// (`LoadDisplayDollMale`/`LoadDisplayDollFemale`,
/// `Initializers/PlayerDataInitializer.cs:115-124`/`:131-140`): variants 10
/// and 11 rebind the parts `{1,2,4,6,8,11,12,13,15}` to ONE shared asset,
/// `Players[10, 2]`. The atlas packs only `Player_10_2` (no pixel copies), so
/// the alias names resolve to that sheet's rect here.
pub(crate) fn player_part_sheet_name(variant: u8, part: u8) -> String {
    let src = player_texture_source(variant, part);
    if src == 10 && assets::PLAYER_DISPLAY_DOLL_ALIAS_PARTS.contains(&part) {
        "Player_10_2".to_string()
    } else {
        format!("Player_{src}_{part}")
    }
}

/// One `TextureAssets.Players[variant, part]` sheet via the
/// `CopyVariant` chain ([`player_texture_source`]) and the display-doll alias
/// ([`player_part_sheet_name`]) — the draw-time name lookup
/// [`variant_player_assets`] and the composite torso's true `Undershirt` piece
/// (part 4, which [`PlayerAssets`] has no field for) share.
fn player_part_sheet(r: &SpriteRenderer, variant: i32, part: u8) -> Option<BgTex> {
    let v = variant.clamp(0, 11) as u8;
    sheet_tex(r, &player_part_sheet_name(v, part))
}

/// One `TextureAssets.ArmorHead` / `ArmorBodyComposite` / `ArmorLeg` table as
/// the draw-time [`sheet_tex`] twin of `make_player_assets`'s `sky_tex` tables
/// (`Initializers/AssetInitializer.cs:163-186`): file number == armor slot,
/// slot 0 the null asset. `None` when the atlas did not pack the file — the
/// same silent no-draw the C# has for a missing asset.
fn variant_armor_sheets(r: &SpriteRenderer, prefix: &str, count: i32) -> Vec<Option<BgTex>> {
    (0..count)
        .map(|slot| {
            if slot == 0 {
                None
            } else {
                sheet_tex(r, &format!("{prefix}_{slot}"))
            }
        })
        .collect()
}

/// The [`PlayerAssets`] fields `render::entities::draw_player_preview` and the
/// creation screen's twin draw read, resolved for one skin variant + hairstyle:
/// the variant `Players[variant, part]` sheets, the global armor/accessory
/// tables the preview's armor row draws (`ArmorHead`/`ArmorBodyComposite`/
/// `ArmorLeg` tagged by the armor slot, `AccBack` for a body's included cape)
/// and the `Players[variant, 14]` coat piece (`long_coat`). `pub(crate)` so
/// the character-select card (`ui/char_select.rs`) can draw an entry's own
/// variant instead of the shared `Player_0_*` set (K4-3).
pub(crate) fn variant_player_assets(r: &SpriteRenderer, variant: i32, hair: i32) -> PlayerAssets {
    PlayerAssets {
        head: player_part_sheet(r, variant, 0),       // `PlayerTextureID.Head`
        eye_whites: player_part_sheet(r, variant, 1), // `PlayerTextureID.EyeWhites`
        eyes: player_part_sheet(r, variant, 2),       // `PlayerTextureID.Eyes`
        // Part 15 is the eyelid strip `Players[skinVar, 15]`, drawn right
        // after the eyes by `DrawPlayer_21_Head_TheFace_Eyelid`
        // (`PlayerDrawLayers.cs:2625,2642-2671`; a fresh player's
        // `EyeFrameToShow` is 0).
        eyelid: player_part_sheet(r, variant, 15),
        torso: player_part_sheet(r, variant, 3),      // `PlayerTextureID.TorsoSkin`
        // `PlayerTextureID.Undershirt`: the composite torso's part 4, drawn by
        // `draw_player_preview`'s chest sandwich. (The creation twin resolves
        // the same sheet separately for its 9-slice flip.)
        torso_undershirt: player_part_sheet(r, variant, 4),
        // Part 5 is `PlayerTextureID.Hands`, the under-skin layer drawn behind
        // both arm stacks (`PlayerDrawLayers.cs:1297,1350`).
        undershirt: player_part_sheet(r, variant, 5),
        shirt: player_part_sheet(r, variant, 6), // `PlayerTextureID.Shirt`
        arm: player_part_sheet(r, variant, 7),   // `PlayerTextureID.ArmSkin`
        under_arm: player_part_sheet(r, variant, 8), // `PlayerTextureID.ArmUndershirt`
        // Part 9 is `PlayerTextureID.ArmHand` (`Players[skinVar, 9]`), the
        // separate front hand a `missingHand` body draws
        // (`PlayerDrawSet.cs:370-376`, `PlayerDrawLayers.cs:3651,3735`).
        arm_hand: player_part_sheet(r, variant, 9),
        legs: player_part_sheet(r, variant, 10), // `PlayerTextureID.LegSkin`
        pants: player_part_sheet(r, variant, 11), // `PlayerTextureID.Pants`
        shoes: player_part_sheet(r, variant, 12), // `PlayerTextureID.Shoes`
        arm_shirt: player_part_sheet(r, variant, 13), // `PlayerTextureID.ArmShirt`
        hair: hair_sheet_name(hair).and_then(|name| sheet_tex(r, &name)),
        // The `hatHair` preview arm (`PlayerDrawLayers.cs:2104-2108`) reads
        // `PlayerHairAlt[hair]`; resolve the selected style's ALT strip here
        // (one lookup) instead of filling all 228 `hair_alt_styles` per frame.
        hair_alt: hair_alt_sheet_name(hair).and_then(|name| sheet_tex(r, &name)),
        // `TextureAssets.ArmorHead/ArmorBodyComposite/ArmorLeg` are global
        // (not per-variant); the preview armor row (`UpdatePreviewItems`,
        // `UICharacterCreation.cs:638-647`) resolves the item's armor slots
        // against these tables (`draw_character_preview`).
        armor_head: variant_armor_sheets(r, "Armor_Head", crate::id_tables::ARMOR_HEAD_COUNT),
        armor_body: variant_armor_sheets(
            r,
            "Armor/Armor",
            crate::id_tables::ARMOR_BODY_COUNT,
        ),
        armor_legs: variant_armor_sheets(r, "Armor_Legs", crate::id_tables::ARMOR_LEGS_COUNT),
        // `TextureAssets.AccBack[slot]` (`Images/Acc_Back_{slot}`): the
        // `DrawPlayer_10_BackAcc` sheet a body's included back cape reads
        // (`ArmorIDs.Body.Sets.IncludedCapeBack`, `ID/ArmorIDs.cs:649-651`).
        acc_back: std::array::from_fn(|slot| {
            if slot == 0 {
                None
            } else {
                sheet_tex(r, &format!("Acc_Back_{slot}"))
            }
        }),
        // `TextureAssets.Players[variant, 14]` (`Player_{variant}_14`): the
        // coat-style variants' (3/7/8) long-coat sheet
        // (`PlayerDataInitializer.cs:65-75,99-103`;
        // `DrawPlayer_15_SkinLongCoat`, `PlayerDrawLayers.cs:1779-1791`).
        long_coat: std::array::from_fn(|v| sheet_tex(r, &format!("Player_{v}_14"))),
        ..Default::default()
    }
}

/// A08-0293 — the per-variant half of [`variant_player_assets`] read straight
/// from the pre-cached `Lookups` player/hair tables (the C#
/// `TextureAssets.Players[skinVar, part]` / `PlayerHair[style]` arrays). The
/// global armor/accessory/coat tables stay empty: the creation previews read
/// those from the once-built `PlayerAssets` passed into [`draw`] instead of
/// re-running ~860 `format!` + hash lookups for every cloth-style cell.
fn variant_preview_parts(lookups: &assets::Lookups, variant: i32, hair: i32) -> PlayerAssets {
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

/// `PreparePreview_Main`/`PreparePreview_ClothStyle`'s `TryAutoAssigningHair`
/// (`UICharacterCreation.cs:615-635`): while the player has not selected a
/// hairstyle, the current cloth style's default wins
/// (`_defaultHairstylesForClothStyle`, `:60-72`).
pub fn preview_hair(draft: &mut NewPlayerDraft, hair_picked: bool) {
    if !hair_picked {
        if let Some(hair) = default_hairstyle_for_cloth_style(draft.skin_variant) {
            draft.hair = hair;
        }
    }
}

/// `PreparePreview_ClothStyle`'s `direction = Male ? 1 : -1`
/// (`UICharacterCreation.cs:624`) — female-style cells face left, so their
/// sprite quads mirror (`PlayerDrawHeadSet.cs:143-146`, `SpriteEffects.
/// FlipHorizontally`).
pub fn cloth_style_flip(style: i32) -> bool {
    !is_male(style)
}

/// The hair a cloth-style cell previews: the style's auto-assigned default
/// while `_lastSelectedHairstyle` is null (`TryAutoAssigningHair`, `:631-637`),
/// else the draft's hair. `UIClothStyleButton.Draw` restores the player's hair
/// after the child draws (`UIClothStyleButton.cs:54,62`), so the draft is never
/// mutated by a cell.
pub fn cloth_style_preview_hair(draft_hair: i32, hair_picked: bool, style: i32) -> i32 {
    if hair_picked {
        draft_hair
    } else {
        default_hairstyle_for_cloth_style(style).unwrap_or(draft_hair)
    }
}

/// The preview's effective armor slots after `PlayerFrame`'s three
/// `SetMatch` passes (`Player.cs:36112-36150`, `SetMatch` `:37516-37759`):
/// the body slot's legs rewrite (`ArmorSlotRequested = 1`, e.g. The Bride
/// Dress body 191 -> legs 131, `:37596-37598`), the legs self-match
/// (`ArmorSlotRequested = 2`, e.g. legs 197 -> 198 on the female body,
/// `:37714-37718`), then the head 201 gender pair (`:37528-37538`; the
/// preview has no mount). Returns the `(head, body, legs)` slot ids the
/// preview draw consumes (`-1` = empty).
pub fn preview_armor_slots(head: i16, body: i16, legs: i16, female: bool) -> (i16, i16, i16) {
    let male = !female;
    let mut legs_out = legs;
    let body_match = match body {
        15 => Some(88),
        36 => Some(89),
        41 => Some(97),
        42 => Some(90),
        58 => Some(91),
        59 => Some(92),
        60 => Some(93),
        61 => Some(94),
        62 => Some(95),
        63 => Some(96),
        77 => Some(121),
        165 if male => Some(118),
        165 => Some(99),
        166 if male => Some(119),
        166 => Some(100),
        167 if male => Some(101),
        167 => Some(102),
        180 => Some(115),
        181 => Some(116),
        183 if male => Some(136),
        183 => Some(123),
        191 => Some(131),
        93 => Some(165),
        90 => Some(166),
        88 => Some(168),
        // `case 81: if (request.Legs == -1 || request.Legs == 0)` (`:37608-37613`).
        81 if legs == -1 || legs == 0 => Some(169),
        213 => Some(187),
        215 => Some(189),
        219 => Some(196),
        221 => Some(199),
        223 => Some(204),
        231 => Some(214),
        232 => Some(215),
        233 => Some(216),
        241 => Some(229),
        256 => Some(244),
        _ => None,
    };
    if let Some(rewritten) = body_match {
        legs_out = rewritten;
    }
    let legs_match = match legs_out {
        83 if male => Some(117),
        84 if male => Some(120),
        132 if male => Some(135),
        57 if male => Some(137),
        180 if !male => Some(179),
        184 if !male => Some(183),
        146 if male => Some(146),
        146 => Some(147),
        154 if male => Some(155),
        154 => Some(154),
        158 if male => Some(157),
        191 if !male => Some(192),
        193 if !male => Some(194),
        197 if !male => Some(198),
        203 if !male => Some(202),
        208 if !male => Some(207),
        219 if !male => Some(220),
        232 if !male => Some(233),
        236 if !male => Some(248),
        249 if !male => Some(250),
        _ => None,
    };
    if let Some(rewritten) = legs_match {
        legs_out = rewritten;
    }
    let head_out = if head == 201 {
        if male { 201 } else { 202 }
    } else {
        head
    };
    (head_out, body, legs_out)
}

/// `PlayerDrawSet.cs:370-376`: `missingHand` — the body slots whose front
/// hand is the separate `Players[skinVar, 9]` sheet (`PlayerDrawLayers.cs:
/// 3651, 3735`). Mirrors `player_layers::missing_hand_for_body` (that file is
/// outside this job's scope); the list is the source's `body == N || ...`
/// chain, sorted with duplicates dropped.
pub fn preview_missing_hand(body: i16) -> bool {
    matches!(
        body,
        10 | 11 | 12 | 13 | 14 | 15 | 16 | 20 | 36 | 38 | 39 | 40 | 41 | 42 | 43 | 44 | 45
            | 50 | 52 | 53 | 57 | 58 | 59 | 60 | 61 | 62 | 63 | 64 | 68 | 74 | 76 | 77 | 78
            | 81 | 85 | 86 | 87 | 88 | 98 | 99 | 100 | 103 | 104 | 165 | 166 | 167 | 168 | 169
            | 171 | 180 | 181 | 182 | 183 | 184 | 185 | 186 | 187 | 188 | 189 | 191 | 192 | 196
            | 197 | 198 | 199 | 202 | 203 | 209 | 210 | 211 | 213
    )
}

/// `DrawPlayer_15_SkinLongCoat` (`PlayerDrawLayers.cs:1779-1791`): the
/// coat/dress cloth styles (`skinVar` 3/7/8) draw `Players[skinVar, 14]` when
/// no chest armour is worn (`body <= 0 || body >= ArmorIDs.Body.Count`).
pub fn preview_skin_long_coat_visible(variant: i32, body_armor: i16) -> bool {
    matches!(variant, 3 | 7 | 8)
        && (body_armor <= 0 || body_armor >= crate::id_tables::ARMOR_BODY_COUNT as i16)
}

/// Which `Player` cape slot (`back` / `backpack` / `tail`) a body armour's
/// included cape lands in — the preview draws `AccBack[slot]` in that layer's
/// pass: `Back` is `DrawPlayer_10_BackAcc` (`PlayerDrawLayers.cs:590-629`),
/// `Backpack` is `DrawPlayer_08_Backpacks` (`:479-487`), `Tail` is
/// `DrawPlayer_08_1_Tails` (`:568-588`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewCapePlacement {
    None,
    Back(i16),
    Backpack(i16),
    Tail(i16),
}

/// `PlayerFrame`'s included-cape assignment (`Player.cs:36167-36211`) for the
/// preview's empty accessory slots (`back = front = backpack = tail = -1`):
/// `ArmorIDs.Body.Sets.IncludedCapeBack` / `IncludedCapeBackFemale`
/// (`ID/ArmorIDs.cs:649-651`), routed to the backpack layer
/// (`ArmorIDs.Back.Sets.DrawInBackpackLayer`, `:1717`: 7-10, 15, 16, 32, 33) or
/// the tail layer (`:1719`: 18, 19, 21, 25-28) when the set says so, else to
/// `back`; then `IncludeCapeFrontAndBack` (`:655-671`: bodies 85/235/236 carry
/// front 7/9/10 + back 20/30/31) when neither `back` nor `front` was assigned
/// (`:36195-36211`).
pub fn preview_included_cape_placement(body: i16, female: bool) -> PreviewCapePlacement {
    let included_back = crate::id_tables::body_included_cape_back(body, female);
    let slot = if included_back != -1 {
        included_back
    } else if crate::id_tables::body_included_cape_front(body) == -1 {
        match crate::id_tables::body_include_cape_front_and_back(body) {
            Some((_front, back_cape)) => back_cape,
            None => -1,
        }
    } else {
        -1
    };
    if slot == -1 {
        PreviewCapePlacement::None
    } else if crate::id_tables::back_draw_in_backpack(slot) {
        PreviewCapePlacement::Backpack(slot)
    } else if crate::id_tables::back_draw_in_tail(slot) {
        PreviewCapePlacement::Tail(slot)
    } else {
        PreviewCapePlacement::Back(slot)
    }
}

/// The body's included back cape slot (−1 = none) whichever layer it draws
/// in; [`preview_included_cape_placement`] tells where it is drawn.
pub fn preview_included_cape_back(body: i16, female: bool) -> i16 {
    match preview_included_cape_placement(body, female) {
        PreviewCapePlacement::None => -1,
        PreviewCapePlacement::Back(s)
        | PreviewCapePlacement::Backpack(s)
        | PreviewCapePlacement::Tail(s) => s,
    }
}

/// The composite cells a fresh player's preview reads (`PlayerDrawSet.cs:
/// 1937-2047`): `(torso, front shoulder, back shoulder, front arm, back arm)`.
/// `pt3 = (0,0)`, `pt2 = (0,1)`, `pt = (1,1)`; a female shifts those three by
/// two rows (`:2043-2048`), while the arm cells come from
/// [`front_arm_cell`]`(body)` and its `+2` back-arm twin (`:2039-2040`).
pub fn composite_preview_cells(
    female: bool,
    body: u32,
) -> ((u32, u32), (u32, u32), (u32, u32), (u32, u32), (u32, u32)) {
    let shift = if female { 2 } else { 0 };
    let (torso_col, torso_row) = crate::render::player_layers::torso_cell(body);
    let (arm_col, arm_row) = front_arm_cell(body);
    (
        (torso_col, torso_row + shift),
        (0, 1 + shift),
        (1, 1 + shift),
        (arm_col, arm_row),
        (arm_col, arm_row + 2),
    )
}

/// The 40x56 `DrawPlayerHead` frame's top-left inside a 44x44 hair button.
/// `UIHairStyleButton.DrawSelf` passes `dimensions.Center() + (-5, -5)`
/// (`UIHairStyleButton.cs:55,74`); `BoringSetup` then offsets the head position
/// by `(-6, -4)` plus `player.height - bodyFrame.Height + 4`
/// (`PlayerDrawHeadSet.cs:150-154`), and the 40x56 frame's origin
/// (`headVect = (width/2, legFrame.Height*0.4)`, `:147`) lands its top-left at
/// `anchor + (-16, -14)`. Net: button top-left + (1, 3).
pub fn hair_head_rect(button: [f32; 4]) -> [f32; 4] {
    [button[0] + 1.0, button[1] + 3.0, 40.0, 56.0]
}

/// `DrawPlayer_ScaleDrawData` (`PlayerDrawLayers.cs:4251-4264`) top-left of the
/// 40x56 player art box for `GetPlayerPosition`'s anchor `pos` (`Player` top-left,
/// `UICharacter.cs:122-130`) at preview scale `s`: the scale pivots on
/// `C = Position + Size * (0.5, 1) = pos + (10, 42)` (`Player.cs:56765-56766`
/// Size 20x42) while XNA places the origin scaled (`origin * scale`), so for
/// `dataPos = pos + (10, 18)` and `origin = bodyVect = (20, 28)`
/// (`PlayerDrawSet.cs:1757`) the top-left is
/// `C + (dataPos - C) * s - origin * s = pos + (10 - 20s, 42 - 52s)`.
/// Every layer anchor is `(int)`-floored before scaling
/// (`PlayerDrawLayers.cs:1257`/`:1303`: `(int)(Position - screenPosition -
/// 20 + 10) + bodyPosition + (20, 28)`), so a fractional `pos` adds
/// `(floor(pos) - pos) * s` (A08-0285). At s = 1 it is `pos + (-10, -10)`;
/// at the creation preview's s = 1.5 it is `pos + (-20, -36)`.
pub fn preview_body_top_left(pos: [f32; 2], scale: f32) -> [f32; 2] {
    let frac = [pos[0].floor() - pos[0], pos[1].floor() - pos[1]];
    [
        pos[0] + 10.0 - 20.0 * scale + frac[0] * scale,
        pos[1] + 42.0 - 52.0 * scale + frac[1] * scale,
    ]
}

/// The hair layer anchor in the preview: `body_pos` plus `drawinfo.hairOffset`
/// = `GetHairDrawOffset(hair, hatHair)` (`Player.cs:4538-4550`; added at
/// `PlayerDrawLayers.cs:203,2125`) scaled with the preview
/// (`DrawPlayer_ScaleDrawData`, `:4251-4264`). Hair 163 (without `hatHair`)
/// lifts 2 px, 164 steps 2 px towards the facing.
pub fn preview_hair_pos(
    body_pos: [f32; 2],
    hair_style: i32,
    hat_hair: bool,
    flip: bool,
    scale: f32,
) -> [f32; 2] {
    let off = hair_draw_offset(hair_style, hat_hair, if flip { -1.0 } else { 1.0 }, 1.0);
    [body_pos[0] + off[0] * scale, body_pos[1] + off[1] * scale]
}

/// `DrawPlayer_21_Head_TheFace_Eyelid` (`PlayerDrawLayers.cs:2642-2671`): the
/// eyelid strip `Players[skinVar, 15]` draws right after the eyes when loaded,
/// in `colorHead`, on frame row `eyeHelper.EyeFrameToShow` (0 for a fresh
/// player, `player.rs:4404-4406`), at the head anchor plus
/// `OffsetsPlayerHeadgear[row] - (0, 2)` (`:2649-2650`) — the same
/// `headgear_composite_shift` the composite torso carries. Returns the
/// `(offset, uv)` pair for the 40x56 frame.
fn preview_eyelid_layer(
    assets: &PlayerAssets,
    body_frame: u32,
    scale: f32,
    flip: bool,
) -> Option<([f32; 2], [f32; 4])> {
    let tex = assets.eyelid.as_ref()?;
    Some((
        [0.0, headgear_composite_shift(body_frame) * scale],
        flip_uv(player_frame_uv(tex, 0), flip),
    ))
}

/// `Main.PlayerRenderer.DrawPlayer` in UI space for one skin variant — the
/// variant-aware twin of `render::entities::draw_player_preview`, which reads
/// the fixed `Player_0_*` set. Same layer order, tints, scale, anchor and
/// animation row (`UICharacter.cs:97-130`); `flip` applies the
/// `SpriteEffects.FlipHorizontally` the C# gets from `drawPlayer.direction`
/// (`PlayerDrawHeadSet.cs:143-146`) — only the cloth-style cells mirror
/// (`PreparePreview_ClothStyle`, `UICharacterCreation.cs:623-628`), the main
/// preview faces right (`PreparePreview_Main`, `:616-621`). `female` is
/// `!Male`: the composite torso/shoulder cells sit two rows lower
/// (`PlayerDrawSet.cs:2043-2048`).
/// Kept here (rather than extending the shared helper) so
/// `ui/char_select.rs`'s card path is untouched. A08-0293: `assets` carries
/// only the per-variant `Players[variant, part]` / hair sheets (cached in
/// `Lookups`); the variant-independent armor/accessory/coat tables come from
/// `globals` (the App's once-built `PlayerAssets`).
pub(crate) fn draw_character_preview(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    globals: &PlayerAssets,
    variant: i32,
    pos: [f32; 2],
    scale: f32,
    frame_row: u32,
    armor: [u16; 3],
    colors: &PreviewColors,
    flip: bool,
    female: bool,
    hair_style: i32,
) -> u32 {
    let byte = |c: u8| c as f32 / 255.0;
    let skin = [
        byte(colors.skin[0]),
        byte(colors.skin[1]),
        byte(colors.skin[2]),
        1.0,
    ];
    let eye_white = [1.0, 1.0, 1.0, 1.0];
    let eye = [
        byte(colors.eye[0]),
        byte(colors.eye[1]),
        byte(colors.eye[2]),
        1.0,
    ];
    let shirt = [
        byte(colors.shirt[0]),
        byte(colors.shirt[1]),
        byte(colors.shirt[2]),
        1.0,
    ];
    let undershirt = [
        byte(colors.undershirt[0]),
        byte(colors.undershirt[1]),
        byte(colors.undershirt[2]),
        1.0,
    ];
    let pants = [
        byte(colors.pants[0]),
        byte(colors.pants[1]),
        byte(colors.pants[2]),
        1.0,
    ];
    let shoes = [
        byte(colors.shoe[0]),
        byte(colors.shoe[1]),
        byte(colors.shoe[2]),
        1.0,
    ];
    let hair = [
        byte(colors.hair[0]),
        byte(colors.hair[1]),
        byte(colors.hair[2]),
        1.0,
    ];

    // `Player.armor[0..3]` → `Player.head/body/legs` slot ids
    // (`UpdatePreviewItems`, `UICharacterCreation.cs:637-647`; the C#
    // `Item.headSlot/bodySlot/legSlot` assignments in `SetDefaults`), then
    // `PlayerFrame`'s `SetMatch` rewrites (`Player.cs:36112-36150`).
    let head_item = crate::registry::get(armor[0]).map_or(-1, |d| d.head_slot);
    let body_item = crate::registry::get(armor[1]).map_or(-1, |d| d.body_slot);
    let leg_item = crate::registry::get(armor[2]).map_or(-1, |d| d.leg_slot);
    let (head_armor, body_armor, leg_armor) =
        preview_armor_slots(head_item, body_item, leg_item, female);
    let armor_head_tex = if head_armor >= 0 {
        globals.armor_head.get(head_armor as usize).copied().flatten()
    } else {
        None
    };
    let armor_body_tex = if body_armor >= 0 {
        globals.armor_body.get(body_armor as usize).copied().flatten()
    } else {
        None
    };
    let armor_legs_tex = if leg_armor >= 0 {
        globals.armor_legs.get(leg_armor as usize).copied().flatten()
    } else {
        None
    };
    const ARMOR_WHITE: [f32; 4] = [1.0; 4];
    // `PlayerDrawSet.cs:1795` — `hidesTopSkin` (bodies 21/22/82/83/93)
    // suppresses BOTH skin arm pieces under a chest armour (`:1329`, `:1336`).
    let hides_top_skin = matches!(body_armor, 21 | 22 | 82 | 83 | 93);

    // The fresh player has `body = 0`, and `PlayerDrawSet.CreateCompositeData`
    // forces `usesCompositeTorso = true` for it (`PlayerDrawSet.cs:1937-1944`):
    // the torso is a 9x4 composite sheet, not the bodyFrame strip.
    let (torso_cell, front_shoulder_cell, back_shoulder_cell, front_arm_cell, back_arm_cell) =
        composite_preview_cells(female, frame_row);
    // The true `Undershirt` torso piece is part 4 (`PlayerTextureID.
    // Undershirt`); `PlayerAssets::undershirt` is `Hands` (part 5), the arm
    // under-skin layer.
    let torso_undershirt = assets.torso_undershirt;

    // `DrawPlayer_ScaleDrawData` (`PlayerDrawLayers.cs:4251-4264`): the
    // scaled 40x56 art box top-left ([`preview_body_top_left`]); at s = 1 it
    // equals the old `pos - 10`, at the creation screen's s = 1.5 it is
    // `pos + (-20, -36)`.
    let body_pos = preview_body_top_left(pos, scale);
    let size = [40.0 * scale, 56.0 * scale];
    let body = frame_row;
    // `DrawPlayer_12_Skin_Composite`'s `OffsetsPlayerHeadgear - 2` shift
    // (`PlayerDrawLayers.cs:1217-1219`) rides the torso and both arm stacks;
    // legs and head do not.
    let shift = headgear_composite_shift(body) * scale;
    let torso_pos = [body_pos[0], body_pos[1] + shift];
    // `GetCompositeOffset_BackArm` = (6, 2) and `_FrontArm` = (-5, 0)
    // (`PlayerDrawLayers.cs:4208-4216`, X-mirrored by `direction`) are added
    // to BOTH the draw position and the origin (`:1267-1272`, `:3702-3705`,
    // `:1313-1316`), so at rotation 0 they cancel under `ScaleDrawData`
    // (position scaled around C, origin placed `origin * scale`): the arm
    // stacks share the torso's top-left at every scale.
    let back_pos = torso_pos;
    let front_pos = torso_pos;
    let mut quads = 0;
    // K4-4 — `DrawPlayer_01_BackHair` (`PlayerDrawLayers.cs:191-209`): a
    // `backHairDraw` style draws its full 54-px strip BEHIND the body; the
    // front fringe is then cropped to 26 px (`PlayerDrawSet.cs:1770-1788`).
    // The C# gate is `!hideHair && backHairDraw` and the strip is the primary
    // `PlayerHair` when `head == -1 || fullHair || drawsBackHairWithoutHeadgear`,
    // else the ALT strip for `hatHair` (`:196-207`).
    let hair_set = hair_settings(head_armor, -1, -1, hair_style);
    // `PlayerDrawLayers.cs:203,2125`: every hair layer rides
    // `GetHairDrawOffset(hair, hatHair)` (`Player.cs:4538-4550`).
    let hair_pos = preview_hair_pos(body_pos, hair_style, hair_set.hat_hair, flip, scale);
    // A08-0286 / `LegacyPlayerRenderer.cs:178-185`: `08_Backpacks`
    // (`PlayerDrawLayers.cs:479-487`) and `08_1_Tails` (`:568-588`) draw
    // BEFORE `01_BackHair`, only `10_BackAcc` (`:590-629`) after it. A chest
    // piece with an included cape (`ArmorIDs.Body.Sets.IncludedCapeBack`,
    // `ID/ArmorIDs.cs:649-651`; `IncludeCapeFrontAndBack`, `:655-671`;
    // `PlayerFrame` routes it to `back`/`backpack`/`tail`,
    // `Player.cs:36167-36211`) draws `AccBack[slot]` on the body frame. Color
    // `colorArmorBody` is white for the preview.
    let cape_placement = preview_included_cape_placement(body_armor, female);
    let cape_slot = match cape_placement {
        PreviewCapePlacement::None => -1,
        PreviewCapePlacement::Back(s)
        | PreviewCapePlacement::Backpack(s)
        | PreviewCapePlacement::Tail(s) => s,
    };
    let push_cape = |r: &mut SpriteRenderer, quads: &mut u32| {
        if cape_slot > 0 {
            if let Some(tex) = globals.acc_back.get(cape_slot as usize).copied().flatten() {
                let uv = flip_uv(player_frame_uv(&tex, body), flip);
                // `DrawPlayer_08_1_Tails` (`PlayerDrawLayers.cs:577-583`): a
                // female tail shifts 2 px towards the facing (`direction` is
                // -1 only for the mirrored female cloth-style preview); the
                // `back`/`backpack` passes draw at the body anchor.
                let dx = if female && matches!(cape_placement, PreviewCapePlacement::Tail(_)) {
                    2.0 * scale * if flip { -1.0 } else { 1.0 }
                } else {
                    0.0
                };
                r.push_ui_sprite([body_pos[0] + dx, body_pos[1]], size, uv, ARMOR_WHITE);
                *quads += 1;
            }
        }
    };
    if matches!(
        cape_placement,
        PreviewCapePlacement::Backpack(_) | PreviewCapePlacement::Tail(_)
    ) {
        push_cape(r, &mut quads);
    }
    if hair_set.back_hair_draw && !hair_set.hide_hair {
        let back_tex = if head_armor < 0
            || hair_set.full_hair
            || hair_set.draws_back_hair_without_headgear
        {
            assets.hair.as_ref()
        } else if hair_set.hat_hair {
            assets.hair_alt.as_ref()
        } else {
            None
        };
        if let Some(tex) = back_tex {
            let uv = flip_uv(hair_uv(tex, body), flip);
            r.push_ui_sprite(hair_pos, [40.0 * scale, 54.0 * scale], uv, hair);
            quads += 1;
        }
    }
    let frame_uv =
        |t: Option<&BgTex>, row: u32| t.map(|t| flip_uv(player_frame_uv(t, row), flip));
    let cell_uv = |t: Option<&BgTex>, cell: (u32, u32)| {
        t.map(|t| flip_uv(player_cell_uv(t, cell.0, cell.1), flip))
    };
    // The closure takes the renderer and counter by argument: the hair push
    // below needs `r` directly, and a capturing closure would keep it
    // borrowed until the last front-arm call.
    let part = |r: &mut SpriteRenderer,
                quads: &mut u32,
                tex: Option<&BgTex>,
                uv: Option<[f32; 4]>,
                color: [f32; 4],
                at: [f32; 2]| {
        if tex.is_some() {
            if let Some(uv) = uv {
                r.push_ui_sprite(at, size, uv, color);
                *quads += 1;
            }
        }
    };

    // `DrawPlayer_10_BackAcc` (`LegacyPlayerRenderer.cs:185`), after
    // `01_BackHair` and before the skin layers (A08-0286).
    if matches!(cape_placement, PreviewCapePlacement::Back(_)) {
        push_cape(r, &mut quads);
    }

    // `DrawPlayer_12_Skin_Composite` (`PlayerDrawLayers.cs:1253-1300`): the
    // torso skin (`:1255` `!hidesTopSkin`), then the leg skin (`:1285`
    // `!hidesBottomSkin && !IsBottomOverridden`), then the back-arm stack
    // (`DrawPlayer_12_SkinComposite_BackArmShirt`, `:1302-1393`).
    if !hides_top_skin {
        part(
            r,
            &mut quads,
            assets.torso.as_ref(),
            cell_uv(assets.torso.as_ref(), torso_cell),
            skin,
            torso_pos,
        );
    }
    // `PlayerDrawSet.cs:1796` `hidesBottomSkin` (body 93; legs 20/21/214-216)
    // and `IsBottomOverridden` (`PlayerDrawLayers.cs:1205-1216`: the pants
    // override 55/63/67/106/138/140/143/217/222/226/228, or shoe 15 — the
    // preview wears no accessories, so its shoe slot is empty).
    if !crate::id_tables::hides_bottom_skin(body_armor, leg_armor)
        && !crate::id_tables::legs_override_pants(leg_armor, -1)
    {
        part(
            r,
            &mut quads,
            assets.legs.as_ref(),
            frame_uv(assets.legs.as_ref(), body),
            skin,
            body_pos,
        );
    }
    // With a chest armour the `Armor/Armor_{n}` composite replaces the three
    // shirt sleeves (`PlayerDrawLayers.cs:1304-1333`): the back arm piece at
    // the arm anchor and the back shoulder at the torso anchor.
    if let Some(tex) = armor_body_tex.as_ref() {
        // `:1327-1343` — with a body armour and `missingArm` (every body but
        // 83, `PlayerDrawSet.cs:377-385`) the skin part 7 AND part 5 (Hands)
        // are emitted with `colorBodySkin` BEFORE the armour pieces; both are
        // suppressed by `hidesTopSkin` (`flag5`, `:1329`/`:1336`).
        if !hides_top_skin {
            part(
                r,
                &mut quads,
                assets.arm.as_ref(),
                cell_uv(assets.arm.as_ref(), back_arm_cell),
                skin,
                back_pos,
            );
            part(
                r,
                &mut quads,
                assets.undershirt.as_ref(),
                cell_uv(assets.undershirt.as_ref(), back_arm_cell),
                skin,
                back_pos,
            );
        }
        part(
            r,
            &mut quads,
            Some(tex),
            cell_uv(Some(tex), back_shoulder_cell),
            ARMOR_WHITE,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            Some(tex),
            cell_uv(Some(tex), back_arm_cell),
            ARMOR_WHITE,
            back_pos,
        );
    } else {
        // `:1379-1397` — the no-armour back-arm stack: skin part 7 then part 5
        // (Hands), both under the same `hidesTopSkin` gate (false for body 0).
        if !hides_top_skin {
            part(
                r,
                &mut quads,
                assets.arm.as_ref(),
                cell_uv(assets.arm.as_ref(), back_arm_cell),
                skin,
                back_pos,
            );
            part(
                r,
                &mut quads,
                assets.undershirt.as_ref(),
                cell_uv(assets.undershirt.as_ref(), back_arm_cell),
                skin,
                back_pos,
            );
        }
        part(
            r,
            &mut quads,
            assets.under_arm.as_ref(),
            cell_uv(assets.under_arm.as_ref(), back_arm_cell),
            undershirt,
            back_pos,
        );
        part(
            r,
            &mut quads,
            assets.arm_shirt.as_ref(),
            cell_uv(assets.arm_shirt.as_ref(), back_arm_cell),
            shirt,
            back_pos,
        );
    }
    // `DrawPlayer_13_Leggings` / `14_Shoes` (`:1412`, `:1709`): the legFrame
    // strips, no composite shift. A leg armour slot swaps the leggings sheet
    // (`PlayerDrawLayers.cs:1498`) and tints it `colorArmorLegs` (white).
    if let Some(tex) = armor_legs_tex.as_ref() {
        part(
            r,
            &mut quads,
            Some(tex),
            frame_uv(Some(tex), body),
            ARMOR_WHITE,
            body_pos,
        );
    } else {
        part(
            r,
            &mut quads,
            assets.pants.as_ref(),
            frame_uv(assets.pants.as_ref(), body),
            pants,
            body_pos,
        );
        // `PlayerDrawLayers.cs:1527-1536`: the pants AND shoes pair draws only
        // in the no-leg-armor else branch; the `legs > 0` branch (`:1492-1524`)
        // draws `ArmorLeg` alone, so a shoe-color layer must not sit over it.
        part(
            r,
            &mut quads,
            assets.shoes.as_ref(),
            frame_uv(assets.shoes.as_ref(), body),
            shoes,
            body_pos,
        );
    }
    // `DrawPlayer_15_SkinLongCoat` (`PlayerDrawLayers.cs:1779-1791`): the
    // coat/dress cloth styles (skin variants 3/7/8) draw `Players[skinVar, 14]`
    // with the leg frame and the shirt tint when no chest armour is worn
    // (`body <= 0 || body >= ArmorIDs.Body.Count`), after the leggings/shoes
    // and before the torso composite (`LegacyPlayerRenderer.cs:202-208`).
    if preview_skin_long_coat_visible(variant, body_armor) {
        if let Some(tex) = globals
            .long_coat
            .get(variant as usize)
            .copied()
            .flatten()
        {
            let uv = flip_uv(player_frame_uv(&tex, body), flip);
            r.push_ui_sprite(body_pos, size, uv, shirt);
            quads += 1;
        }
    }
    // `DrawPlayer_17_TorsoComposite` (`:1937-1989`): with a chest armour the
    // `Armor/Armor_{n}` composite torso cell replaces the shirt sandwich
    // (`PlayerDrawLayers.cs:1952-1958`); otherwise the shirt is part 4
    // (undershirt) + part 6 (shirt) at the back shoulder cell and again at the
    // torso cell. This is the chest garment.
    if let Some(tex) = armor_body_tex.as_ref() {
        part(
            r,
            &mut quads,
            Some(tex),
            cell_uv(Some(tex), torso_cell),
            ARMOR_WHITE,
            torso_pos,
        );
    } else {
        part(
            r,
            &mut quads,
            torso_undershirt.as_ref(),
            torso_undershirt
                .as_ref()
                .and_then(|t| cell_uv(Some(t), back_shoulder_cell)),
            undershirt,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            assets.shirt.as_ref(),
            cell_uv(assets.shirt.as_ref(), back_shoulder_cell),
            shirt,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            torso_undershirt.as_ref(),
            torso_undershirt
                .as_ref()
                .and_then(|t| cell_uv(Some(t), torso_cell)),
            undershirt,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            assets.shirt.as_ref(),
            cell_uv(assets.shirt.as_ref(), torso_cell),
            shirt,
            torso_pos,
        );
    }
    // `DrawPlayer_21_Head` (`:2036-2475`): head, eye whites, eyes, hair — the
    // torso sandwich's `torsoOffset` is 0 for the standing preview.
    // `PlayerDrawLayers.cs:2578,2615`: a `HidesHead` helmet (38/135/269/282/288,
    // `ArmorIDs.cs:18`) suppresses the whole face block (`!flag`); the helmet
    // itself still draws below (A08-0288).
    let hides_face = head_armor >= 0 && crate::id_tables::hides_head(head_armor);
    if !hides_face {
        part(
            r,
            &mut quads,
            assets.head.as_ref(),
            frame_uv(assets.head.as_ref(), body),
            skin,
            body_pos,
        );
        part(
            r,
            &mut quads,
            assets.eye_whites.as_ref(),
            frame_uv(assets.eye_whites.as_ref(), body),
            eye_white,
            body_pos,
        );
        part(
            r,
            &mut quads,
            assets.eyes.as_ref(),
            frame_uv(assets.eyes.as_ref(), body),
            eye,
            body_pos,
        );
        // `DrawPlayer_21_Head_TheFace_Eyelid` (`PlayerDrawLayers.cs:2625,
        // 2642-2671`): the eyelid strip `Players[skinVar, 15]` right after the
        // eyes, in `colorHead`, frame row 0 (`EyeFrameToShow` for a fresh
        // player), on the composite headgear shift (`:2649-2650`).
        if let Some((off, uv)) = preview_eyelid_layer(assets, body, scale, flip) {
            r.push_ui_sprite(
                [body_pos[0] + off[0], body_pos[1] + off[1]],
                size,
                uv,
                skin,
            );
            quads += 1;
        }
    }
    // `PlayerDrawLayers.cs:2422-2426`: head slot 0 (Familiar Wig) has no
    // helmet arm (`head > 0`) and falls through to the primary hair like an
    // empty head slot (A08-0288).
    if head_armor <= 0 {
        if let Some(tex) = assets.hair.as_ref() {
            // K4-4: a `backHairDraw` style's front fringe is 26 px; the rest of
            // the strip already drew behind the body above.
            let hair_h = if hair_set.back_hair_draw { 26.0 } else { 54.0 };
            let uv = flip_uv(hair_uv_height(tex, body, hair_h), flip);
            r.push_ui_sprite(hair_pos, [40.0 * scale, hair_h * scale], uv, hair);
            quads += 1;
        }
    } else if let Some(tex) = armor_head_tex.as_ref() {
        // Before the normal-hat branch, `DrawPlayer_21_Head` replays the
        // companion hair of the special head sets (`PlayerDrawLayers.cs:
        // 2085-2109`): a `fullHair` head (e.g. Swimming, slot 12) draws the
        // 40x56 `ArmorHead` frame first, then the primary hair; a `hatHair`
        // head (Formal 15, Hallowed Crown 289) draws the `PlayerHairAlt`
        // strip. The normal 40x52 head crop then draws over both (`:2198,
        // 2279`).
        if hair_set.full_hair {
            let uv = flip_uv(player_frame_uv(tex, body), flip);
            r.push_ui_sprite(body_pos, [40.0 * scale, 56.0 * scale], uv, ARMOR_WHITE);
            quads += 1;
            if !hair_set.hide_hair {
                if let Some(hair_tex) = assets.hair.as_ref() {
                    let hair_h = if hair_set.back_hair_draw { 26.0 } else { 54.0 };
                    let uv = flip_uv(hair_uv_height(hair_tex, body, hair_h), flip);
                    r.push_ui_sprite(hair_pos, [40.0 * scale, hair_h * scale], uv, hair);
                    quads += 1;
                }
            }
        } else if hair_set.hat_hair && !hair_set.hide_hair {
            if let Some(hair_tex) = assets.hair_alt.as_ref() {
                let hair_h = if hair_set.back_hair_draw { 26.0 } else { 54.0 };
                let uv = flip_uv(hair_uv_height(hair_tex, body, hair_h), flip);
                r.push_ui_sprite(hair_pos, [40.0 * scale, hair_h * scale], uv, hair);
                quads += 1;
            }
        }
        // `DrawPlayer_21_Head`'s normal-hat branch (`PlayerDrawLayers.cs:
        // 2254-2281`): the `ArmorHead[slot]` 40x52 crop at the head anchor.
        let uv = flip_uv(crate::render::player_layers::helmet_uv(tex, body), flip);
        r.push_ui_sprite(body_pos, [40.0 * scale, 52.0 * scale], uv, ARMOR_WHITE);
        quads += 1;
    }
    // `DrawPlayer_28_ArmOverItemComposite` (`:3576-3736`): with a chest armour
    // the front arm keeps only the skin arm + the armour cell, and the
    // shoulder carries the armour piece alone (`PlayerDrawLayers.cs:
    // 3661-3706`); with no armour the source loop runs `j = 0..1` with
    // `num2 = compShoulderOverFrontArm ? 1 : 0` / `num3 = !compShoulderOverFrontArm
    // ? 1 : 0` (`:3713-3715`). `compShoulderOverFrontArm` defaults true and is
    // only cleared for body frames 1/2/5 (`PlayerDrawSet.cs:1966-1988`), never
    // the preview rows, so `j = 0` emits the front ARM stack first and `j = 1`
    // paints the front SHOULDER stack over it (`:3784-3826`).
    if let Some(tex) = armor_body_tex.as_ref() {
        // `PlayerDrawLayers.cs:3724-3739` — under a chest armour the skin arm
        // part 7 (`missingArm`, false only for body 83, `PlayerDrawSet.cs:
        // 377-385`) and the separate hand part 9 (`missingHand`, `:370-376`)
        // draw at the front-arm cell before the armour piece; both are gated
        // by `!hidesTopSkin` (`flag2`, `:3716`) and `!invis`.
        if !hides_top_skin {
            if body_armor != 83 {
                part(
                    r,
                    &mut quads,
                    assets.arm.as_ref(),
                    cell_uv(assets.arm.as_ref(), front_arm_cell),
                    skin,
                    front_pos,
                );
            }
            if preview_missing_hand(body_armor) {
                part(
                    r,
                    &mut quads,
                    assets.arm_hand.as_ref(),
                    cell_uv(assets.arm_hand.as_ref(), front_arm_cell),
                    skin,
                    front_pos,
                );
            }
        }
        part(
            r,
            &mut quads,
            Some(tex),
            cell_uv(Some(tex), front_arm_cell),
            ARMOR_WHITE,
            front_pos,
        );
        part(
            r,
            &mut quads,
            Some(tex),
            cell_uv(Some(tex), front_shoulder_cell),
            ARMOR_WHITE,
            torso_pos,
        );
    } else {
        part(
            r,
            &mut quads,
            assets.arm.as_ref(),
            cell_uv(assets.arm.as_ref(), front_arm_cell),
            skin,
            front_pos,
        );
        part(
            r,
            &mut quads,
            assets.under_arm.as_ref(),
            cell_uv(assets.under_arm.as_ref(), front_arm_cell),
            undershirt,
            front_pos,
        );
        part(
            r,
            &mut quads,
            assets.arm_shirt.as_ref(),
            cell_uv(assets.arm_shirt.as_ref(), front_arm_cell),
            shirt,
            front_pos,
        );
        part(
            r,
            &mut quads,
            assets.shirt.as_ref(),
            cell_uv(assets.shirt.as_ref(), front_arm_cell),
            shirt,
            front_pos,
        );
        part(
            r,
            &mut quads,
            assets.arm.as_ref(),
            cell_uv(assets.arm.as_ref(), front_shoulder_cell),
            skin,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            assets.under_arm.as_ref(),
            cell_uv(assets.under_arm.as_ref(), front_shoulder_cell),
            undershirt,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            assets.arm_shirt.as_ref(),
            cell_uv(assets.arm_shirt.as_ref(), front_shoulder_cell),
            shirt,
            torso_pos,
        );
        part(
            r,
            &mut quads,
            assets.shirt.as_ref(),
            cell_uv(assets.shirt.as_ref(), front_shoulder_cell),
            shirt,
            torso_pos,
        );
    }
    quads
}

/// Whether the effective body slot is a robe (`Player.wears_robe`,
/// `Player.cs:15378-15401`): the dress/robe bodies, with the bride-dress 81
/// arm requiring an empty/(0) leg slot.
fn preview_wears_robe(body: i16, legs: i16) -> bool {
    if body == 81 {
        return legs == -1 || legs == 0;
    }
    matches!(
        body,
        15 | 36 | 41 | 42 | 58 | 59 | 60 | 61 | 62 | 63 | 77 | 165 | 167 | 180 | 181 | 183 | 191
            | 93 | 90 | 88 | 213 | 215 | 219 | 221 | 223 | 231 | 232 | 233 | 241 | 256
    )
}

/// `UpdateVisibleAccessories` (`Player.cs:37092-37144`) +
/// `UpdateVisibleAccessory` (`:37305-37308`) + `UpdateItemDye`'s wing
/// carve-out (`:9674-9681`, `:9790-9793`) for the card preview: functional
/// slots `3..10` fold the visible wing id (only when not hidden) with the wing
/// dye (even when hidden) and the visible neck; vanity slots `13..20` call
/// `UpdateVisibleAccessory` unconditionally (`wings`/`neck` last-wins) and
/// their dye row overrides `c_wings`/`c_neck` with `dye[j - 10]` (A08-0111).
/// Returns `(wings, c_wings, neck, c_neck)`.
fn preview_wing_neck_slots(
    equipped: &[u16; 20],
    dye_kinds: &[u16; 10],
    hide_visible: &[bool; 10],
) -> (i32, u32, i32, u32) {
    let mut neck = -1i32;
    let mut c_neck = 0u32;
    let mut wings = 0i32;
    let mut c_wings = 0u32;
    for i in 3..10usize {
        if equipped[i] == 0 {
            continue;
        }
        if let Some(item) = crate::registry::get(equipped[i]) {
            if item.wing_slot > 0 {
                c_wings = crate::dye::shader_id_for(dye_kinds[i]);
                if !hide_visible[i] {
                    wings = item.wing_slot as i32;
                }
            }
        }
        if hide_visible[i] {
            continue;
        }
        let slot = crate::id_tables::item_neck_slot(equipped[i]);
        if slot > 0 {
            neck = slot;
            c_neck = crate::dye::shader_id_for(dye_kinds[i]);
        }
    }
    for j in 13..20usize {
        if equipped[j] == 0 {
            continue;
        }
        if let Some(item) = crate::registry::get(equipped[j]) {
            if item.wing_slot > 0 {
                wings = item.wing_slot as i32;
                c_wings = crate::dye::shader_id_for(dye_kinds[j - 10]);
            }
        }
        let slot = crate::id_tables::item_neck_slot(equipped[j]);
        if slot > 0 {
            neck = slot;
            c_neck = crate::dye::shader_id_for(dye_kinds[j - 10]);
        }
    }
    (wings, c_wings, neck, c_neck)
}

/// The character-card preview's `Main.PlayerRenderer.DrawPlayer` half
/// (`UICharacter.cs:104-119`, `UICharacterListItem.cs:66-67`) for a full
/// `.plr` look: builds the idle `PlayerCompositeState` from the entry's
/// `Appearance` (armor/vanity, accessories, dyes and body-set capes) and
/// draws the `PlayerRenderer` layer set via `assemble_layers`. The card is
/// scale 1 (`UICharacterListItem.cs:170`), so the art box is
/// [`preview_body_top_left`] and every layer pushes in UI space (dyed layers
/// through `push_ui_sprite_dye`). Deliberate approximations: no hair-shader
/// pass (`hair_dye` stays 0 until the GPU hair shader exists) and no mount
/// (`Player.mount` is inactive on the loaded character-select `Player`: the
/// C# only sets it from item use/buffs, never in `LoadPlayer`).
pub(crate) fn draw_card_character(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    appearance: &super::save_list::Appearance,
    anchor: [f32; 2],
    frame_row: u32,
    misc_counter: u32,
    hair_style: i32,
    female: bool,
) -> u32 {
    use crate::render::player_layers as pl;
    let preview = appearance.preview_colors();
    let rgb3 = |c: [u8; 4]| {
        [
            c[0] as f32 / 255.0,
            c[1] as f32 / 255.0,
            c[2] as f32 / 255.0,
        ]
    };
    // `Player.armor[0..3]` + social override -> `PlayerFrame` head/body/legs.
    let armor_kinds = appearance.armor_kinds();
    let head_item = crate::registry::get(armor_kinds[0]).map_or(-1, |d| d.head_slot);
    let body_item = crate::registry::get(armor_kinds[1]).map_or(-1, |d| d.body_slot);
    let leg_item = crate::registry::get(armor_kinds[2]).map_or(-1, |d| d.leg_slot);
    let (mut head_armor, body_armor, leg_armor) =
        preview_armor_slots(head_item, body_item, leg_item, female);
    let equipped: [u16; 20] =
        std::array::from_fn(|i| u16::try_from(appearance.armor[i]).unwrap_or(0));
    let dye_kinds: [u16; 10] =
        std::array::from_fn(|i| u16::try_from(appearance.dye[i]).unwrap_or(0));
    let acc = pl::preview_accessory_slots(
        &equipped,
        &dye_kinds,
        &appearance.hide_visible_accessory,
        female,
    );
    // `PlayerFrame`'s face suppression + `altFaceHead` (`Player.cs:36310-36320`,
    // `alt_face_head`) — the same pair `render/entities.rs` applies.
    let mut face = acc.face;
    let mut face_head = acc.face_head;
    if head_armor > 0 && face > 0 && (head_armor != 287 || face != 23) {
        if crate::id_tables::FACE_OVERRIDE_HELMET.contains(&(face as i32)) {
            head_armor = -1;
            face_head = -1;
        } else if !crate::id_tables::FACE_DRAW_IN_UNDER_HAIR.contains(&(face as i32)) {
            face = -1;
        }
    }
    let face_head = pl::alt_face_head(head_armor, face_head);
    // `UpdateVisibleAccessories` (`Player.cs:37092-37144`): the functional
    // wing/neck arm (`:37117-37128`) plus the vanity `13..20` pass
    // (`UpdateVisibleAccessory` `:37305-37308`, vanity wing dye last-wins,
    // A08-0111). `UpdateDyes`'s wing carve-out (`:9691-9700`) keeps the wing
    // dye even on a hidden functional wing.
    let (wings, c_wings, neck, c_neck) = preview_wing_neck_slots(
        &equipped,
        &dye_kinds,
        &appearance.hide_visible_accessory,
    );

    let mut s = pl::preview_base_state();
    // `UICharacter.DrawSelf`'s `_player.UpdateMiscCounter()` (`UICharacter.cs:106`,
    // `Player.cs:29538-29544`): the counter ticks once per drawn frame and
    // wraps at 300, driving the `miscCounter`-based wing/accessory frames
    // (`player_layers.rs:2238-2240`, A08-0112).
    s.misc_counter = misc_counter % 300;
    let body_pos = preview_body_top_left(anchor, 1.0);
    s.origin = body_pos;
    s.position = [body_pos[0] + 10.0, body_pos[1] + 10.0];
    s.body_frame = frame_row;
    s.leg_frame = frame_row;
    s.facing = 1.0;
    s.grav_dir = 1.0;
    s.female = female;
    s.skin_variant = appearance.skin_variant;
    s.hair_style = hair_style;
    s.hair_color = rgb3(preview.hair);
    s.skin_color = rgb3(preview.skin);
    s.eye_color = rgb3(preview.eye);
    s.shirt_color = rgb3(preview.shirt);
    s.under_shirt_color = rgb3(preview.undershirt);
    s.pants_color = rgb3(preview.pants);
    s.shoe_color = rgb3(preview.shoe);
    s.head_armor = head_armor;
    s.body_armor = body_armor;
    s.leg_armor = leg_armor;
    s.wears_robe = preview_wears_robe(body_armor, leg_armor);
    s.neck = neck;
    s.c_neck = c_neck;
    s.wings = wings;
    // A08-0299 — `UICharacter.UpdateAnim`'s `_player.WingFrame(wingFlap: false)`
    // (`UICharacter.cs:92-94`): an animated (hovered) preview poses the wing
    // on its resting frame; the static branch returns before `WingFrame`
    // (`:87-91`), and a fresh preview `Player` starts at `wing_frame` 0.
    s.wing_frame = preview_wing_frame(wings, frame_row != 0);
    s.c_wings = c_wings;
    s.face = face;
    s.face_head = face_head;
    s.face_flower = acc.face_flower;
    s.face_mask = acc.face_mask;
    s.beard = acc.beard;
    s.shield = acc.shield;
    s.back = acc.back;
    s.backpack = acc.backpack;
    s.tail = acc.tail;
    s.front_acc = acc.front;
    s.waist = acc.waist;
    s.shoe_acc = acc.shoe;
    s.balloon = acc.balloon;
    s.balloon_front = acc.balloon_front;
    s.hand_on = acc.hand_on;
    s.hand_off = acc.hand_off;
    s.has_floating_tube = acc.has_floating_tube;
    s.has_unicorn_horn = acc.has_unicorn_horn;
    s.has_angel_halo = acc.has_angel_halo;
    // `Player.cs:37313-37316` + `:37504-37507` (`SetArmorEffectVisuals` runs
    // from `PlayerFrame`): the visible 3581 accessory or head 267 arms the
    // `Extra[67]` darkness overlay (A07-0101).
    s.yoraiz0r_darkness = acc.yoraiz0r_darkness || head_armor == 267;
    s.coat = acc.coat;
    s.c_back = acc.c_back;
    s.c_backpack = acc.c_backpack;
    s.c_tail = acc.c_tail;
    s.c_front = acc.c_front;
    s.c_waist = acc.c_waist;
    s.c_shoe = acc.c_shoe;
    s.c_flame_waker = acc.c_flame_waker;
    s.c_balloon = acc.c_balloon;
    s.c_balloon_front = acc.c_balloon_front;
    s.c_floating_tube = acc.c_floating_tube;
    s.c_unicorn_horn = acc.c_unicorn_horn;
    s.c_angel_halo = acc.c_angel_halo;
    s.c_hand_on = acc.c_hand_on;
    s.c_hand_off = acc.c_hand_off;
    s.c_face = acc.c_face;
    s.c_face_head = acc.c_face_head;
    s.c_face_flower = acc.c_face_flower;
    s.c_beard = acc.c_beard;
    s.c_face_mask = acc.c_face_mask;
    s.c_coat = acc.c_coat;
    s.c_shield = acc.c_shield;
    s.c_carpet = acc.c_carpet;
    s.c_portable_stool = acc.c_portable_stool;
    // `UpdateDyes` (`Player.cs:9593-9604`): armor trio dyes + the misc dyes.
    s.c_head = crate::dye::shader_id_for(dye_kinds[0]);
    s.c_body = crate::dye::shader_id_for(dye_kinds[1]);
    s.c_legs = crate::dye::shader_id_for(dye_kinds[2]);
    let misc_dye = |slot: usize| {
        u16::try_from(appearance.misc[slot].2)
            .ok()
            .map_or(0, crate::dye::shader_id_for)
    };
    s.c_mount = misc_dye(3);
    s.c_minecart = misc_dye(2);
    // `hair_dye` stays 0: the port has no HairShader pass yet (`apply_dye`'s
    // `PlayerPart::Hair` comment); `appearance.hair_dye` is the item's local
    // HairShader index, not an armor-dye-table id.
    s.hair_dye = 0;

    let layers = pl::assemble_layers(&s, assets);
    let mut quads = 0;
    for l in layers {
        if l.dye != 0 {
            r.push_ui_sprite_dye(l.pos, l.size, l.uv, l.color, l.rotation, l.dye);
        } else if l.rotation != 0.0 {
            r.push_ui_sprite_rot(l.pos, l.size, l.uv, l.color, l.rotation);
        } else {
            r.push_ui_sprite(l.pos, l.size, l.uv, l.color);
        }
        quads += 1;
    }
    quads
}

/// `UIHairStyleButton.DrawSelf`'s head (`UIHairStyleButton.cs:65-77`) over
/// `Main.PlayerRenderer.DrawPlayerHead` (`LegacyPlayerRenderer.cs:42-63`) with
/// `head = -1` and `hair = HairStyleId` (`:70-73`): the face-skin trio
/// (`PlayerDrawHeadLayers.cs:46-59`) and `DrawPlayer_07_JustHair` (`:370-382`).
/// A fresh player has no face/beard/armor, so every other head layer is
/// skipped. `hairOffset` is `GetHairDrawOffset`'s only special case
/// (`Player.cs:4549-4561`: hairstyle 163 lifts 2 px, 164 shifts 2 px left).
fn draw_hair_button_icon(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    colors: &PreviewColors,
    button: [f32; 4],
    hair_id: i32,
    hair_tex: Option<&BgTex>,
) {
    let byte = |c: u8| c as f32 / 255.0;
    let skin = [
        byte(colors.skin[0]),
        byte(colors.skin[1]),
        byte(colors.skin[2]),
        1.0,
    ];
    let eye = [
        byte(colors.eye[0]),
        byte(colors.eye[1]),
        byte(colors.eye[2]),
        1.0,
    ];
    let hair = [
        byte(colors.hair[0]),
        byte(colors.hair[1]),
        byte(colors.hair[2]),
        1.0,
    ];
    let rect = hair_head_rect(button);
    let mut part = |tex: Option<&BgTex>, color: [f32; 4]| {
        if let Some(tex) = tex {
            r.push_ui_sprite(
                [rect[0], rect[1]],
                [40.0, 56.0],
                player_frame_uv(tex, 0),
                color,
            );
        }
    };
    part(assets.head.as_ref(), skin);
    part(assets.eye_whites.as_ref(), [1.0; 4]);
    part(assets.eyes.as_ref(), eye);
    if let Some(tex) = hair_tex {
        // `HairFrame` = `bodyFrameMemory` with `Height--`
        // (`PlayerDrawHeadSet.cs:82-90`) and `Y = 0` (`:148-149`).
        let uv = player_frame_uv(tex, 0);
        let dv = (uv[3] - uv[1]) * (1.0 / 56.0);
        let (dx, dy) = match hair_id {
            163 => (0.0, -2.0), // `GetHairDrawOffset` (`Player.cs:4552-4555`)
            164 => (-2.0, 0.0), // `:4556-4559`
            _ => (0.0, 0.0),
        };
        r.push_ui_sprite(
            [rect[0] + dx, rect[1] + dy],
            [40.0, 55.0],
            [uv[0], uv[1], uv[2], uv[3] - dv],
            hair,
        );
    }
}

// --- The static tables --------------------------------------------------------

/// `CategoryId` (`:25-38`) — the bar order and the Left offsets derive from it:
/// `Left = xPositionStart + id * xPositionPerId` with `-240/48`
/// (`CreateColorPicker`, `:824-833`).
pub const CATEGORY_IDS: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/// `_validClothStyles` (`:58`) — the ten cloth-style buttons in build order;
/// the first five are the male variants (`PlayerVariantID.Sets.Male =
/// CreateBoolSet(0, 1, 2, 3, 8, 10)`, `ID/PlayerVariantID.cs:20`).
pub const VALID_CLOTH_STYLES: [i32; 10] = [0, 2, 1, 3, 8, 9, 7, 5, 6, 4];

/// W4-e10 — `_validVoiceStyles` (`:74`) = `PlayerVoiceID.VariantOrder`
/// (`ID/PlayerVoiceID.cs:34`): the three picker families — 1 Male (the legacy
/// id-1 hurt), 2 Female (id-20), 3 Other (`DefaultPlayerHurt`).
pub const VALID_VOICE_STYLES: [i32; 3] = [1, 2, 3];

/// W4-e10 — `PlayerVoiceID.Sets.Colors` (`ID/PlayerVoiceID.cs:16`): the voice
/// icon's per-variant tint — index 0 White (the `CreateCustomSet` default),
/// 1 CornflowerBlue (100,149,237), 2 HotPink (255,105,180), 3 LimeGreen
/// (50,205,50). `voiceIcon_OnUpdate` (`:725-728`) reads it by `voiceVariant`.
pub const VOICE_ICON_COLORS: [[u8; 4]; 4] = [
    [255, 255, 255, 255],
    [100, 149, 237, 255],
    [255, 105, 180, 255],
    [50, 205, 50, 255],
];

/// `MakeClothStylesMenu`'s five preview-armor buttons (`:348-390`), in build
/// order: the item texture each `UIColoredImageButton` carries
/// (`Images/Item_271/5660/91/239/237`). Handler order is
/// `EquipArmorNone/Hallowed/Silver/Formal/Swimming`; only the first sets a
/// tint (`SetColor(this._player.hairColor)`, `:355`). The item sheets are
/// already in the atlas (`assets::Lookups::item_icons`), so no asset change
/// was needed.
pub const ARMOR_BUTTON_ITEM_IDS: [u16; 5] = [271, 5660, 91, 239, 237];

/// W4-e10 — `Main.CycleVoiceStyle` (`Main.cs:53826-53844`): find the variant's
/// index in `VariantOrder` (0 when absent), add `offset`, wrap modulo 3 with
/// the negative fix, land `VariantOrder[num]`. The prev/next buttons
/// (`Click_VoiceCycleBack`/`Forward`, `:1551-1561`) call it with ±1.
pub fn cycle_voice_style(voice_variant: i32, offset: i32) -> i32 {
    let mut num = 0;
    for (i, v) in VALID_VOICE_STYLES.iter().enumerate() {
        if *v == voice_variant {
            num = i as i32;
            break;
        }
    }
    num = (num + offset) % VALID_VOICE_STYLES.len() as i32;
    if num < 0 {
        num += VALID_VOICE_STYLES.len() as i32;
    }
    VALID_VOICE_STYLES[num as usize]
}

/// W4-e10 — `voiceNumber_OnUpdate` (`:710-723`): the variant's 1-based index
/// in `VariantOrder` (index 0 + 1 = "1" when absent), the number the play
/// button's corner `UIText` shows.
pub fn voice_number(voice_variant: i32) -> i32 {
    VALID_VOICE_STYLES
        .iter()
        .position(|v| *v == voice_variant)
        .map_or(0, |i| i as i32)
        + 1
}

/// W4-e10 — `UpdateSelectedGender` (`:1332-1356`): when the gender flipped
/// since the last call, variant 1 (male) becomes 2 on a male→female flip and
/// variant 2 becomes 1 on female→male; variant 3 is gender-neutral. Returns
/// whether a preview should play — ALWAYS true (both arms end in
/// `PlayVoicePreview`). `old_male` is `_oldMaleForVoiceAutoSwitch` (`:136`).
pub fn update_selected_gender(
    draft: &mut NewPlayerDraft,
    old_male: &mut bool,
) -> bool {
    let male = is_male(draft.skin_variant);
    if *old_male != male {
        match draft.voice_variant {
            1 if *old_male => draft.voice_variant = 2,
            2 if !*old_male => draft.voice_variant = 1,
            _ => {}
        }
        *old_male = male;
    }
    true
}

/// W4-e10 — `RemapPitchSliderKnob` (`:680-684`): quantize the slider position
/// to 1/20 steps — `(float)Math.Round(value * 20f) / 20f`, banker's rounding
/// (`Math.Round`'s default, the `tr_core::damage::round_bankers` convention).
pub fn remap_pitch_slider_knob(value: f32) -> f32 {
    tr_core::damage::round_bankers((value * 20.0) as f64) as f32 / 20.0
}

/// W4-e10 — `Utils.Remap` (`Utils.cs:345-348`) over the pitch slider's
/// 0..1 ↔ -1..1 range: `MathHelper.Lerp(toMin, toMax, GetLerpValue(...))`
/// with the clamp. `GetLerpValue` (`:322-343`) returns the clamped
/// `(t - from) / (to - from)`.
fn pitch_remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((value - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// W4-e10 — `SetPitchSlider_Keyboard` (`:686-696`): quantize the drag's 0..1
/// position, remap to the -1..1 `voicePitchOffset`, and on a change arm the
/// 3-tick preview debounce (`PitchChanged`, `:658-662`). Returns whether the
/// offset changed (the caller plays the Menu_Tick usage cue,
/// `UIColoredSlider.cs:83-87`).
pub fn set_pitch_slider(state: &mut CreationState, amount: f32) -> bool {
    let amount = remap_pitch_slider_knob(amount);
    let old = state.draft.voice_pitch_offset;
    state.draft.voice_pitch_offset = pitch_remap(amount, 0.0, 1.0, -1.0, 1.0);
    state.pitch_changed_cooldown = 3; // `:691`
    if old != state.draft.voice_pitch_offset {
        state.pitch_changed = true; // `PitchChanged` (`:660`)
        state.pitch_changed_cooldown = 3; // `:661`
        return true;
    }
    false
}

/// W4-e10 — `GetPitchSlider` (`:698-701`): the knob's 0..1 position —
/// `Remap(RemapPitchSliderKnob(_pitchAmount), -1, 1, 0, 1)`. `_pitchAmount`
/// tracks `voicePitchOffset` (`:690`), so the draft's offset is the source.
pub fn get_pitch_slider(draft: &NewPlayerDraft) -> f32 {
    pitch_remap(
        remap_pitch_slider_knob(draft.voice_pitch_offset),
        -1.0,
        1.0,
        0.0,
        1.0,
    )
}

/// W4-e10 — `GetVoicePitchColorAt` (`:703-708`): the per-blip colour —
/// `fromValue = (x*4 + 0.5) % 1`, `num = Remap(fromValue, 0, .5, 0, 1) *
/// Remap(fromValue, .5, 1, 1, 0)`, `Color.Lerp((90,90,120), White, num^5)`.
/// The lerp is XNA's byte-space `Color.Lerp` (`color::lerp`), not the
/// vector-space `lerp_rgb` (c2438: `t = 0.5925925` gives blue 200, not 199).
pub fn voice_pitch_color_at(x: f32) -> [u8; 4] {
    let from_value = (x * 4.0 + 0.5) % 1.0;
    let num = pitch_remap(from_value, 0.0, 0.5, 0.0, 1.0)
        * pitch_remap(from_value, 0.5, 1.0, 1.0, 0.0);
    let t = num * num * num * num * num;
    color::lerp([90, 90, 120, 255], [255, 255, 255, 255], t)
}

/// `_defaultHairstylesForClothStyle` (`:60-72`) — `TryAutoAssigningHair`'s map
/// (`:631-637`), keyed by cloth style.
pub fn default_hairstyle_for_cloth_style(cloth_style: i32) -> Option<i32> {
    Some(match cloth_style {
        0 => 0,
        2 => 1,
        1 => 12,
        3 => 2,
        8 => 28,
        9 => 68,
        7 => 18,
        5 => 22,
        6 => 81,
        4 => 5,
        _ => return None,
    })
}

/// `PlayerVariantID.Sets.Male` (`ID/PlayerVariantID.cs:20`) —
/// `Player.Male`'s getter (`Player.cs:3405-3409`).
pub fn is_male(skin_variant: i32) -> bool {
    matches!(skin_variant, 0 | 1 | 2 | 3 | 8 | 10)
}

/// `Main.Hairstyles.AvailableHairstyles` at character creation —
/// `HairstyleUnlocksHelper.RebuildList`'s `_isAtCharacterCreation` branch
/// (`HairstyleUnlocksHelper.cs:49-88`): 0..=50, the styled brackets, 51..=122,
/// more singles, then 166..=227 — 213 ids, so the grid rows are
/// `48 * (213/10 + 1)` (`MakeHairstylesMenu`, `UICharacterCreation.cs:287`).
pub const HAIRSTYLES: [i32; 213] = {
    let mut list = [0i32; 213];
    let mut i = 0;
    // `for (int i = 0; i < 51; i++) Add(i);`
    let mut v = 0;
    while v < 51 {
        list[i] = v;
        i += 1;
        v += 1;
    }
    // `Add(136..=144)`, `Add(147..=151)`.
    let mut v = 136;
    while v <= 144 {
        list[i] = v;
        i += 1;
        v += 1;
    }
    let mut v = 147;
    while v <= 151 {
        list[i] = v;
        i += 1;
        v += 1;
    }
    // `Add(154,155,157,158,161)`.
    let mut s = 0;
    while s < 5 {
        list[i] = EARLY_SINGLES[s];
        i += 1;
        s += 1;
    }
    // `for (int j = 51; j < 123; j++) Add(j);`
    let mut v = 51;
    while v < 123 {
        list[i] = v;
        i += 1;
        v += 1;
    }
    // `Add(134,135,146,152,153,156,159,165,160)`.
    let mut s = 0;
    while s < LATE_SINGLES.len() {
        list[i] = LATE_SINGLES[s];
        i += 1;
        s += 1;
    }
    // `for (int k = 166; k < 228; k++) Add(k);`
    let mut v = 166;
    while v < 228 {
        list[i] = v;
        i += 1;
        v += 1;
    }
    list
};

/// The RebuildList singles before the 51..=122 range (`:63-67`).
const EARLY_SINGLES: [i32; 5] = [154, 155, 157, 158, 161];
/// The RebuildList singles after it (`:82-87`).
const LATE_SINGLES: [i32; 9] = [134, 135, 146, 152, 153, 156, 159, 165, 160];

/// `MakeInfoMenu`'s four difficulty rows in build order (`:892-919`) — the
/// buttons append Journey (3), Classic (0), Mediumcore (1), Hardcore (2)
/// (`:952-955`).
pub const DIFFICULTY_IDS: [u8; 4] = [3, 0, 1, 2];

/// The difficulty row titles (`MakeInfoMenu`, `UICharacterCreation.cs:892-913`):
/// `Lang.menu[26]` "Classic", `[25]` "Mediumcore", `[24]` "Hardcore"
/// (the `LegacyMenu` localization), and `UI.Creative` "Journey".
pub fn difficulty_titles(k: usize) -> String {
    match k {
        0 => crate::lang::text("UI.Creative"),       // `UI.Creative` "Journey" (`:913`)
        1 => crate::lang::menu(26),                  // `Lang.menu[26]` "Classic" (`:892`)
        2 => crate::lang::menu(25),                  // `Lang.menu[25]` "Mediumcore" (`:899`)
        _ => crate::lang::menu(24),                  // `Lang.menu[24]` "Hardcore" (`:906`)
    }
}

/// `MakeInfoMenu`'s culture switch (`UICharacterCreation.cs:920-939`): every
/// culture except English, Chinese, Korean and ChineseTraditional sets
/// `num5 = 1`, which becomes `num7 = 5` px of side padding and
/// `textScale = 0.9`; the four exempt cultures keep 20 px and 1.0.
fn difficulty_text_style() -> (f32, f32) {
    use tr_core::localization::GameCulture;
    let compact = !matches!(
        crate::lang::active_culture(),
        GameCulture::English
            | GameCulture::Chinese
            | GameCulture::Korean
            | GameCulture::ChineseTraditional
    );
    if compact { (5.0, 0.9) } else { (20.0, 1.0) }
}

/// The wrapped description's max width — `UIText.InternalSetText` wraps at
/// `GetInnerDimensions().Width` (`UIText.cs:178`), the highlight slice minus
/// its `PaddingLeft` / `PaddingRight` (`UICharacterCreation.cs:939,949-950`:
/// 20 px each for the four exempt cultures, 5 px for the rest). This is the
/// `CreateWrappedText` width the source hands the description.
pub fn difficulty_wrap_width(l: &Layout) -> f32 {
    l.info_highlight[2] - 2.0 * difficulty_text_style().0
}

/// The description pen's Y — the `UIText` is `Top 15`, `Height 100%`,
/// `VAlign 0.5` inside the highlight (so its top is `highlight.Y + 15`) and
/// `DrawSelf` lifts the pen `2f * scale` (`UIText.cs:138`).
pub fn difficulty_text_y(l: &Layout) -> f32 {
    l.info_highlight[1] + 15.0 - 2.0 * difficulty_text_style().1
}

/// The difficulty row colours (`:892-913`): `Color.Cyan`, `Main.mcColor`,
/// `Main.hcColor`, `Main.creativeModeColor`.
pub const DIFFICULTY_COLORS: [[u8; 4]; 4] = [
    [0, 255, 255, 255],           // Color.Cyan (`:892`)
    uistate::MC_COLOR,            // `Main.mcColor` (`:899`)
    uistate::HC_COLOR,            // `Main.hcColor` (`:906`)
    uistate::CREATIVE_MODE_COLOR, // `Main.creativeModeColor` (`:913`)
];

/// The colour palette for build row `k`: the table above is in **difficulty-id
/// order**, but `MakeInfoMenu` appends the rows in `DIFFICULTY_IDS` order
/// (Journey, Classic, Mediumcore, Hardcore at `:952-955`), so the row must look
/// its colour up by id (K4-1).
pub fn difficulty_row_color(k: usize) -> [u8; 4] {
    DIFFICULTY_COLORS[DIFFICULTY_IDS[k] as usize]
}

/// The difficulty descriptions, in `UpdateDifficultyDescription`'s
/// difficulty order 0..=3 (`:969-989`): `Lang.menu[31/30/29]` and
/// `UI.CreativeDescriptionPlayer`.
pub fn difficulty_descriptions(k: usize) -> String {
    match k {
        1 => crate::lang::menu(30),                          // `Lang.menu[30]` (`:978`)
        2 => crate::lang::menu(29),                          // `Lang.menu[29]` (`:981`)
        3 => crate::lang::text("UI.CreativeDescriptionPlayer"), // `:984`
        _ => crate::lang::menu(31),                          // `Lang.menu[31]` (`:975`)
    }
}

/// The name plate's title and empty-value strings (`MakeInfoMenu`, `:858`):
/// `UI.WorldCreationName` "Name:" and `UI.PlayerEmptyName` = `{$Net.EmptyName}`
/// = "Empty name." (the JSON's resolved value), drawn Gray
/// (`UICharacterNameButton.cs`'s `SetContents`).
pub fn name_title() -> String {
    crate::lang::text("UI.WorldCreationName")
}
pub fn name_empty() -> String {
    crate::lang::text("UI.PlayerEmptyName")
}

// --- Layout -------------------------------------------------------------------

/// `UIList.SetPadding(4)` for the hairstyle list (`UICharacterCreation.cs:271`) —
/// the list's inner rect (its `OverflowHidden` scissor, `UIElement.cs:254`) and
/// the parent rect its grid content resolves against.
pub const HAIR_LIST_PADDING: [f32; 4] = [4.0; 4];

/// Every static rect, resolved through `uistate::resolve` exactly as the
/// source's construction order does. `name_w` is the measured "Name:" width
/// (the Mouse-font title the name plate draws at `Left 10` — the P3
/// `title_width` convention; it feeds the value-text offset in the draw).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// (550, 220, 500, 384) — `BuildPage`'s root (`UICharacterCreation.cs:186-193`).
    pub root: [f32; 4],
    /// (550, 270, 500, 230) — the `UIPanel` (`:196-204`).
    pub panel: [f32; 4],
    /// (760, 200, 80, 80) — the 80x80 preview (`MakeCharPreview`, `:236-252`).
    pub preview: [f32; 4],
    /// (550, 270, 500, 50) — the top (categories) container (`:207-215`).
    pub top: [f32; 4],
    /// (550, 274, 500, 46) — its `PaddingTop 4` inner (`:213`).
    pub top_inner: [f32; 4],
    /// The ten 44x44 category buttons (`MakeCategoriesBar` + `CreateColorPicker`).
    pub categories: [[f32; 4]; 10],
    /// (560, 322, 475, 4) — the categories-bar separator (`:770-778`).
    pub separator: [f32; 4],
    /// (550, 326, 500, 160) — the middle container (`:216-225`).
    pub middle: [f32; 4],
    /// (550, 329, 500, 157) — its `PaddingTop 3` inner (`:223`; the plan's row
    /// folds the info container's own 10 px side padding into this field).
    pub middle_inner: [f32; 4],
    /// (560, 329, 480, 40) — the name plate (`MakeInfoMenu`, `:847-861`).
    pub info_name: [f32; 4],
    /// (560, 379, 188, 107) — the difficulty column (`:865-876`).
    pub info_column: [f32; 4],
    /// (756, 379, 280, 107) — the description highlight (`:877-887`).
    pub info_highlight: [f32; 4],
    /// The four 188x26.75 difficulty rows, build order Journey/Classic/
    /// Mediumcore/Hardcore (`:892-919`).
    pub difficulty_buttons: [[f32; 4]; 4],
    /// (690, 329, 220, 158) — the HSL container (`MakeHSLMenu`, `:969-977`).
    pub hsl: [f32; 4],
    /// (690, 339, 220, 104) — the slider panel (`:978-988`).
    pub hsl_panel: [f32; 4],
    /// (bar right x, bar centre y) per slider — (`:1045-1055` +
    /// `UIColoredSlider.DrawSelf`'s `drawPosition`).
    pub hsl_sliders: [[f32; 2]; 3],
    /// (810, 455, 100, 32) — the hex panel (`:992-1005`).
    pub hsl_hex_panel: [f32; 4],
    /// (690/730/770, 455, 32, 32) — Copy/Paste/Randomize (`:1006-1032`).
    pub hsl_buttons: [[f32; 4]; 3],
    /// (559, 339, 464, 1056) — the hair-grid content box (`:267-302`): the
    /// 46/48 grid of 213 buttons (`hair_button`).
    pub hair_grid: [f32; 4],
    /// The hair `UIList` itself (`:267-273`): `Width (-18, 1)`, `Height (-6, 1)`,
    /// `SetPadding(4)`. Its inner rect is the `OverflowHidden` scissor
    /// (`GetClippingRectangle` reads `_innerDimensions`, `UIElement.cs:254`).
    pub hair_list: [f32; 4],
    /// (1025, 345, 20, 127) — the hair scrollbar (`:274-282`).
    pub hair_scrollbar: [f32; 4],
    /// (555, 335, 490, 157) — the hairstyles menu container (`:257-265`); the
    /// hair list clips at its bottom the way `UIList.OverflowHidden` does.
    pub hair_menu: [f32; 4],
    /// The ten 44x80 cloth-style buttons (`MakeClothStylesMenu`, `:311-335`).
    pub cloth_buttons: [[f32; 4]; 10],
    /// (566, 415, 462, 4) — the cloth-menu separator (`:441-449`).
    pub cloth_separator: [f32; 4],
    /// (826/895/860.5/929.5/964, 423, 32, 32) — the five preview-armor buttons
    /// (`:338-390`; the item icons themselves are not decoded — documented).
    pub armor_buttons: [[f32; 4]; 5],
    /// (860, 450, 100, 50) — `MakeClothStylesMenu`'s empty template-row
    /// container (`:396-405`), appended after the armor row: `GetElementAt`
    /// (`UIElement.cs:330-347`) returns this container for its whole rect, so
    /// its lower 5 px swallow armor buttons 1..3 (`A08-0113`).
    pub template_row: [f32; 4],
    /// (860/894/928, 459, 32, 32) — Copy/Paste/Randomize template (`:396-430`).
    pub template_buttons: [[f32; 4]; 3],
    /// (669, 421, 52, 50) — the voice play button (`:475-505`): its 52x52
    /// height clamps to the 90x50 voice row (`MaxHeight = Fill`,
    /// `UIElement.cs:33-35,321-326`).
    pub voice_button: [f32; 4],
    /// W4-e10 — (650/708, 430, 32, 32) — the prev/next `TexturePackButtons`
    /// `UIImageButton`s (`:453-474`): `Frame(2,2,0,1)`/`(1,1)` of the 64x64
    /// sheet = 32x32, `VAlign .5, HAlign 0/1` of the 90x50 voice row (y =
    /// 421 + (50 - 32) / 2 = 430).
    pub voice_prev: [f32; 4],
    pub voice_next: [f32; 4],
    /// W4-e10 — the pitch `UIColoredSlider` (`:506-513`): `187x0`,
    /// `VAlign 1, HAlign .5, Top -10, Left 55` of the voice row. Its width
    /// clamps 187 to the 90 px row (`MaxWidth = Fill`), landing at
    /// `[705, 461, 90, 0]` (x = 650 + 55, y = 421 + 50 - 10). Carries the
    /// element rect; the bar/hit/knob derive through [`voice_pitch_rects`].
    pub voice_pitch: [f32; 4],
    /// (550, 509, 240, 50) — Back (`MakeBackAndCreatebuttons`, `:1204-1216`).
    pub back: [f32; 4],
    /// (810, 509, 240, 50) — Create (`:1217-1229`; HAlign 1 of the 500 root).
    pub create: [f32; 4],
}

/// One 44x44 hair button in the 46/48 grid (`MakeHairstylesMenu`, `:291-302`):
/// `Left = (i % 10) * 46 + 6`, `Top = (i / 10) * 48 + 1` inside the grid box.
pub fn hair_button(grid: [f32; 4], i: usize) -> [f32; 4] {
    [
        grid[0] + (i % 10) as f32 * 46.0 + 6.0,
        grid[1] + (i / 10) as f32 * 48.0 + 1.0,
        44.0,
        44.0,
    ]
}

/// The hair `UIList`'s live `UIScrollbar._viewSize` (`UIScrollbar.cs:43-47`):
/// `UIList.UpdateScrollbar` passes `GetInnerDimensions().Height`
/// (`UIList.cs:132-138`), i.e. the list rect minus its 4 px padding
/// (`MakeHairstylesMenu`, `UICharacterCreation.cs:271-273`).
pub fn hair_scroll_view(l: &Layout) -> f32 {
    uistate::inner(l.hair_list, HAIR_LIST_PADDING)[3]
}

/// The hair `UIList`'s `_maxViewSize` (`UIScrollbar.cs:43-47`): the content
/// element's pixel height, `48 * ceil(213/10)` (`UICharacterCreation.cs:284-
/// 289`), which is exactly [`Layout::hair_grid`]'s height.
pub fn hair_scroll_max(l: &Layout) -> f32 {
    l.hair_grid[3]
}

/// The live hairstyle grid rect — [`Layout::hair_grid`] lifted by
/// `UIScrollbar.GetValue` the way `UIList.DrawSelf` sets
/// `_innerList.Top = -_scrollbar.GetValue()` (`UIList.cs:181`).
pub fn hair_scrolled_grid(l: &Layout, scroll: f32) -> [f32; 4] {
    [l.hair_grid[0], l.hair_grid[1] - scroll, l.hair_grid[2], l.hair_grid[3]]
}

/// One hair button under the live scroll position — the grid rect a click
/// hits (the same rect [`draw_hairstyles_menu`] paints).
pub fn hair_button_scrolled(l: &Layout, scroll: f32, i: usize) -> [f32; 4] {
    hair_button(hair_scrolled_grid(l, scroll), i)
}

/// C0972 — `UIList` is a `UIElement` child of the menu: `GetElementAt`
/// (`UIElement.cs:330-347`) only descends into the list when the pointer is
/// inside the list's own rect, so a scrolled button rect that spills past the
/// list viewport never receives `MouseOver`/`_hovered` (`UIList.cs:103-107,
/// 179-186`).
fn hair_button_hovered(list_hit: bool, mouse: Vec2, rect: [f32; 4]) -> bool {
    list_hit && in_rect(mouse, rect)
}

/// The pre-draw half of the C# `UIScrollbar` interaction (`UIScrollbar.cs:
/// 127-151`) for the hairstyle bar: `LeftMouseDown`/`LeftMouseUp` run in
/// `UserInterface.Update` before `UIList.DrawSelf`, so a track press's jump
/// moves the same frame's rows (A08-0292). Clamps `ViewPosition` too
/// (`:34-38`).
pub fn hair_scroll_press(state: &mut CreationState, l: &Layout, mouse: Vec2, mouse_down: bool) {
    let view = hair_scroll_view(l);
    let max = hair_scroll_max(l);
    // `ViewPosition`'s clamp (`UIScrollbar.cs:34-38`).
    state.hair_scroll = state.hair_scroll.clamp(0.0, (max - view).max(0.0));

    // `LeftMouseDown` (`:126-143`) is a press event; the immediate draw only
    // sees `Main.mouseLeft`, so the previous frame supplies the edge.
    let pressed = mouse_down && !state.hair_mouse_was_down;
    state.hair_mouse_was_down = mouse_down;
    if !mouse_down {
        // `LeftMouseUp` (`:145-149`).
        state.hair_drag = false;
    }
    if pressed && in_rect(mouse, l.hair_scrollbar) {
        let handle = panel::scrollbar_handle_at(l.hair_scrollbar, view, max, state.hair_scroll);
        if in_rect(mouse, handle) {
            // `_isDragging = true; _dragYOffset = mouse.Y - handle.Y` (`:134-135`).
            state.hair_drag = true;
            state.hair_drag_offset = mouse.y - handle[1];
        } else {
            // `:137-141` — the track press centres the handle under the pointer.
            state.hair_scroll = panel::scrollbar_jump_value(
                l.hair_scrollbar,
                view,
                max,
                handle[3],
                mouse.y,
            );
        }
    }
}

/// The post-list half of the hairstyle bar (`UIScrollbar.DrawSelf`, `:103-124`,
/// painted after `UIList.DrawSelf` in the append order): the held-drag arm and
/// the handle hover latch. Returns whether the handle's false→true hover edge
/// fired its `PlaySound(12)` (`:117-119`).
pub fn hair_scroll_draw(
    state: &mut CreationState,
    l: &Layout,
    mouse: Vec2,
    mouse_down: bool,
) -> bool {
    let view = hair_scroll_view(l);
    let max = hair_scroll_max(l);
    if state.hair_drag && mouse_down {
        // `DrawSelf`'s drag arm (`:109-112`).
        state.hair_scroll = panel::scrollbar_drag_value(
            l.hair_scrollbar,
            view,
            max,
            state.hair_drag_offset,
            mouse.y,
        );
    }

    // `_isHoveringOverHandle` (`:114-120`): the handle hover latch and the
    // 12 on the false→true edge.
    let (hovering, edge) = panel::scrollbar_hover_tick(
        l.hair_scrollbar,
        view,
        max,
        state.hair_scroll,
        mouse,
        state.hair_hover,
    );
    state.hair_hover = hovering;
    edge
}

/// The full C# `UIScrollbar` interaction (`UIScrollbar.cs:109-143`) for the
/// hairstyle bar: pre-draw press/jump ([`hair_scroll_press`]) followed by the
/// post-list drag/hover arm ([`hair_scroll_draw`]).
pub fn hair_scroll_update(
    state: &mut CreationState,
    l: &Layout,
    mouse: Vec2,
    mouse_down: bool,
) -> bool {
    hair_scroll_press(state, l, mouse, mouse_down);
    hair_scroll_draw(state, l, mouse, mouse_down)
}

/// `UIList.ScrollWheel` (`UIList.cs:107-114`) for the hair grid:
/// `_scrollbar.ViewPosition -= evt.ScrollWheelValue`, clamped by
/// `UIScrollbar.ViewPosition` (`UIScrollbar.cs:34-38`). The list answers
/// `ContainsPoint` with `true` (`UIList.cs:16-19`), but the attached bar is a
/// **sibling** (`UICharacterCreation.cs:273` appends the list, `:282` the bar)
/// with no `ScrollWheel` override, so a notch over the bar bubbles past both
/// and scrolls nothing. `UIElement.GetElementAt` walks children backwards
/// (`UIElement.cs:333-344`), so over the 2-px list/scrollbar overlap the bar
/// wins the hit test — only the uncovered list rect scrolls.
/// `delta` is the notch count the App's wheel arm carries
/// (`char_select::WHEEL_STEP` px per notch). Returns whether the notch was the
/// hair list's.
pub fn hair_wheel(state: &mut CreationState, l: &Layout, mouse: Vec2, delta: i32) -> bool {
    if middle_for(state.category) != MiddleMenu::Hairstyles {
        return false;
    }
    let view = hair_scroll_view(l);
    let max = hair_scroll_max(l);
    if !in_rect(mouse, l.hair_list) {
        return false;
    }
    // The last-child hit test (`UIElement.cs:333-344`): the scrollbar owns the
    // overlap strip, and its default `ScrollWheel` only bubbles to `Parent`
    // (`:542-551`), never to the sibling `UIList` — no scroll there.
    if in_rect(mouse, l.hair_scrollbar) {
        return false;
    }
    state.hair_scroll = super::char_select::scroll_wheel(state.hair_scroll, delta, view, max);
    true
}

/// `MakeCharPreview`'s `UICharacter.GetPlayerPosition` (`UICharacter.cs:122-130`):
/// `dimensions.Position() + (Width*0.5 - width>>1, Height*0.5 - height>>1)` —
/// the fresh player's 20x42 hitbox (`width>>1 = 10`, `height>>1 = 21`). The
/// `result.X -= 10` pet branch is dead here: `_petProjectiles = UICharacter.
/// NoPets` (`UICharacter.cs:51`) and a fresh player's `miscEquips[0].IsAir`
/// keeps it that way (`:55-66`).
pub fn preview_anchor(preview: [f32; 4]) -> [f32; 2] {
    [
        preview[0] + preview[2] * 0.5 - 10.0,
        preview[1] + preview[3] * 0.5 - 21.0,
    ]
}

/// The animation row of an animated preview —
/// `(int)(Main.GlobalTimeWrappedHourly / 0.07f) % 14 + 6`
/// (`UICharacter.cs:92`); `time` is `GlobalTimeWrappedHourly` (the App's
/// `anim_time`). A static preview (the cards) passes row 0 (`:89`).
pub fn animated_frame_row(time: f32) -> u32 {
    ((time / 0.07) as i32 % 14 + 6) as u32
}

/// `UICharacter.UpdateAnim`'s `_player.WingFrame(wingFlap: false)`
/// (`UICharacter.cs:94`) resting frame for a fresh preview `Player`
/// (velocity 0, `controlJump`/`jump` 0, `wingTime` 0; `Player.cs:29711-30815`):
/// only the jetpack wings (slot 4) take the `!controlJump || velocity.Y == 0f`
/// arm and rest on frame 3 (`Player.cs:29780-29783`); every other style reaches
/// a `wingFrame = 0` arm or the default `wingFrame = num38` (`:30811-30814`).
/// `animated` is the hovered state; the static `UpdateAnim` returns before
/// `WingFrame` (`UICharacter.cs:87-91`), and the frame starts at 0 (A08-0299).
pub fn preview_wing_frame(wings: i32, animated: bool) -> i32 {
    if animated && wings == 4 {
        3
    } else {
        0
    }
}

/// `UICharacter.DrawSelf`'s `_player.UpdateMiscCounter()` (`UICharacter.cs:106`,
/// `Player.cs:29538-29544`): the preview's `miscCounter` ticks once per drawn
/// frame and wraps at 300. The port's preview is immediate-mode with no
/// persistent per-card `Player`, so the tick count is derived from the
/// animation clock at 60 ticks/s (A08-0112).
pub fn preview_misc_counter(time: f32) -> u32 {
    ((time.max(0.0) * 60.0) as u32) % 300
}

// --- UICharacter's missing halves (W4-d81 census row 16) -------------------------
//
// The 59x58 box, the anchor and the animation row are landed above; the
// card draw (`char_select`) uses them. These port the pet-preview branch.

/// `UICharacter`'s ctor size (`UICharacter.cs:43-44`): 59x58.
#[allow(dead_code)] // char_select inlines the same pair in card_layout
pub const UI_CHARACTER_SIZE: [f32; 2] = [59.0, 58.0];

/// `PreparePetProjectiles` (`UICharacter.cs:55-66`): the preview shows one
/// pet dummy when `!hideMisc[0]` and `miscEquips[0]` is not air — the item's
/// `shoot` id becomes the dummy projectile. Returns the pet's projectile id.
pub fn preview_pet_shoot(hide_misc0: bool, misc0_is_air: bool, misc0_shoot: i32) -> Option<i32> {
    if !hide_misc0 && !misc0_is_air {
        Some(misc0_shoot) // `:57-64`
    } else {
        None
    }
}

/// `GetPlayerPosition`'s pet shift (`UICharacter.cs:122-130`): with a pet
/// dummy the anchor moves 10 px left (`:125-128`). The base anchor is
/// [`preview_anchor`].
pub fn preview_anchor_with_pet(preview: [f32; 4], has_pet: bool) -> [f32; 2] {
    let mut a = preview_anchor(preview);
    if has_pet {
        a[0] -= 10.0; // `:127`
    }
    a
}

/// `DrawPets`' dummy placement (`UICharacter.cs:139-142`):
/// `position = playerPosition + (0, player.height) + (20, 0) + (0,
/// -projectile.height)`, `velocity = (0.1, 0)`, `direction = 1`. Returns the
/// pet's top-left for a 42 px player hitbox height.
pub fn preview_pet_position(anchor: [f32; 2], pet_height: f32) -> [f32; 2] {
    [anchor[0] + 20.0, anchor[1] + 42.0 - pet_height]
}

/// `DrawSelf`'s held-item blanking (`UICharacter.cs:116-119`): the draw swaps
/// `inventory[selectedItem]` for the static `_blankItem` (`:18`, a `new Item()`
/// — type 0, `:160`) so the preview never renders the held item, then restores
/// it after `DrawPlayer`. Pure form: `(item to draw, item to restore)` — the
/// draw slot is always the blank.
#[allow(dead_code)] // draw_player_preview draws no held item today
pub fn preview_held_item_swap(held_item_id: i32) -> (i32, i32) {
    (0, held_item_id) // `:117` blank in, `:119` restore
}

// --- UICharacterNameButton's missing halves (W4-d81 census row 18) --------------
//
// The spliced DrawSelf (White*0.5 base + hovered border) and the title/value
// draw are pre-landed (`draw_info_menu` below, `world_creation::draw_plate`);
// these port the ctor geometry, SetContents and the trim-to-fit walk.

/// The ctor size (`UICharacterNameButton.cs:36-37`): 400x40.
#[allow(dead_code)] // the screens resolve Width (-x, 1) over the same 40 height
pub const NAME_BUTTON_SIZE: [f32; 2] = [400.0, 40.0];

/// The value `UIText`'s initial `Left` (`UICharacterNameButton.cs:56`): 150 —
/// `SetContents(null)` in the ctor (`:60`) immediately re-offsets it to
/// [`name_value_left`]; 150 only stands if SetContents is never called.
#[allow(dead_code)] // the ctor calls SetContents(null) right away (`:60`)
pub const NAME_VALUE_LEFT_INITIAL: f32 = 150.0;

/// `SetContents`' value offset (`UICharacterNameButton.cs:98`):
/// `_title.GetInnerDimensions().Width + DistanceFromTitleToOption` — the
/// measured title width plus the gap (default 20, `:32`; the world-creation
/// seed plate passes 29, `UIWorldCreation.cs:270`).
pub fn name_value_left(title_width: f32, distance_from_title: f32) -> f32 {
    title_width + distance_from_title // `:98`
}

/// `SetContents`' display pick (`UICharacterNameButton.cs:88-97`): a
/// null/empty name shows the empty-content text in Gray, anything else draws
/// itself in White. Returns `(text, is_gray)`.
pub fn name_value_display<'a>(name: &'a str, empty_text: &'a str) -> (&'a str, bool) {
    if name.is_empty() {
        (empty_text, true) // `Color.Gray` (`:90-91`)
    } else {
        (name, false) // `Color.White` (`:95-96`)
    }
}

/// `Utils.TrimLastCharacter` (`Utils.cs:2852-2855` → `TrimUserString`
/// `:2839-2850`): drop the last UTF-16 code unit, never splitting a surrogate
/// pair (`char.IsHighSurrogate(s[length-1])` backs the cut up one, `:2845-2848`)
/// — a Rust `char` pop is exactly that pair-safe cut. (C# throws on the empty
/// string — `Substring(0, -1)`; the trim loop below never asks it to, an empty
/// text measures 0 wide.)
pub fn trim_last_character(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next_back() {
        Some(_) => chars.as_str().to_string(),
        None => String::new(),
    }
}

/// `TrimDisplayIfOverElementDimensions` (`UICharacterNameButton.cs:106-135`):
/// C# builds both rectangles from per-component `(int)` casts (`:113-119`):
/// `rectangle.Right = (int)X + (int)Width`, `rectangle2.Right =
/// (int)textX + (int)textWidth`. While `rectangle2.Right > rectangle.Right -
/// padding` (`:121`), drop the last character and re-measure (`:123-129`); if
/// anything was dropped, drop one more and append "…" (`:133`). `measure`
/// injects the Mouse-font width (the `RecalculateChildren` re-layout, `:125`).
/// The callers pass padding 27 (name) / 40 (seed) (`UIWorldCreation.cs:737,
/// 746`). The C# `Utils.TrimLastCharacter("")` throws (`Utils.cs:2839-2855`,
/// `Substring(0, -1)`), so the loop stops at the empty string here rather than
/// spinning on a start already past the limit.
#[allow(dead_code)] // the plates draw raw strings today (documented deviation)
pub fn trim_display_to_fit_rect(
    text: &str,
    element_x: f32,
    element_width: f32,
    text_left: f32,
    padding: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    let mut s = text.to_string();
    let mut trimmed = false; // `flag` (`:120`)
    // `rectangle.Right - padding` = `(int)X + (int)Width - padding`
    // (`:113-115`); X and Width are truncated separately, like C#.
    let limit = element_x as i32 + element_width as i32 - padding as i32;
    while !s.is_empty() && text_left as i32 + measure(&s) as i32 > limit {
        // `rectangle2.Right > rectangle.Right - padding` (`:121`)
        s = trim_last_character(&s); // `:123`
        trimmed = true; // `:124`
    }
    if trimmed {
        s = trim_last_character(&s) + "…"; // `:133`
    }
    s
}

/// Edge-only facade of [`trim_display_to_fit_rect`] for callers that know only
/// the element's right edge (`X + Width`, with `X = 0`). Prefer the rect form:
/// C# truncates X and Width separately, not their sum.
#[allow(dead_code)] // the plates draw raw strings today (documented deviation)
pub fn trim_display_to_fit(
    text: &str,
    element_right: f32,
    text_left: f32,
    padding: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    trim_display_to_fit_rect(text, 0.0, element_right, text_left, padding, measure)
}

// --- UIClothStyleButton's missing halves (W4-d81 census row 19) -----------------
//
// The 44x80 lattice, the spliced base / inset-3 selected rim / hovered border
// are pre-landed (`Layout::cloth_buttons`, `draw_cloth_styles_menu` below);
// these port the ctor's preview child, the Draw skin-variant swap and the
// hover animation toggle. The DrawSelf hover-sound latch (`:67-78`) is the
// shared `elements::GroupOptionButtonState::hover_sound_tick` (batch 3).

/// The ctor size (`UIClothStyleButton.cs:37-38`): 44x80.
#[allow(dead_code)] // the layout resolves the same pair in cloth_buttons
pub const CLOTH_STYLE_SIZE: [f32; 2] = [44.0, 80.0];

/// The inner `UICharacter`'s rect (`UIClothStyleButton.cs:42-46`): a 59x58
/// child (`UICharacter.cs:43-44`) at `HAlign 0.5, VAlign 0.5` of the 44x80
/// button. `MaxWidth`/`MaxHeight` default to `StyleDimension.Fill`
/// (`UIElement.cs:33-35`), so `GetDimensionsBasedOnParentDimensions` clamps the
/// size to the parent's inner 44x80 (`UIElement.cs:317-322`): the resolved
/// rect is 44x58 at `(button.x, button.y + 11)` (the 59 px width overhangs
/// nothing; C# resolves 44x58, not 59x58). `hasBackPanel: false` (`:42`) so no
/// `PlayerBackground` draws behind it.
#[allow(dead_code)] // the menu draws no per-variant bodies (documented)
pub fn cloth_style_preview_rect(button: [f32; 4]) -> [f32; 4] {
    // `MathHelper.Clamp(Width, MinWidth 0, MaxWidth = parent inner width)`
    // (`UIElement.cs:321`) and the same for Height (`:322`).
    let w = UI_CHARACTER_SIZE[0].min(button[2]);
    let h = UI_CHARACTER_SIZE[1].min(button[3]);
    [
        button[0] + (button[2] - w) * 0.5,
        button[1] + (button[3] - h) * 0.5,
        w,
        h,
    ]
}

/// The `Draw` override's variant swap (`UIClothStyleButton.cs:50-63`): save
/// `_realSkinVariant = player.skinVariant` (`:52`), draw as `ClothStyleId`
/// (`:53`), restore both `skinVariant` and `hair` after (`:61-62` — the
/// `PrepareAction` may re-roll the hair, `:54-58`). Pure form:
/// `(variant to draw as, variant to restore)`.
#[allow(dead_code)] // the menu draws no per-variant bodies (documented)
pub fn cloth_style_draw_variant(real_skin_variant: i32, cloth_style_id: i32) -> (i32, i32) {
    (cloth_style_id, real_skin_variant) // `:53` in, `:61` restore
}

/// The selected-rim gate (`UIClothStyleButton.cs:81-84`): the inset-3
/// `CategoryPanelHighlight` draws when `_realSkinVariant == ClothStyleId` —
/// the player's ACTUAL variant, not the drawn-as one.
pub fn cloth_style_is_selected(real_skin_variant: i32, cloth_style_id: i32) -> bool {
    real_skin_variant == cloth_style_id // `:81`
}

/// `MouseOver`/`MouseOut`'s preview animation toggle
/// (`UIClothStyleButton.cs:96-108`): hovering sets the inner `UICharacter`
/// animated (`:100`), leaving freezes it back to row 0 (`:107`,
/// `UICharacter.cs:89`).
#[allow(dead_code)] // the menu draws no per-variant bodies (documented)
pub fn cloth_style_preview_animated(hovered: bool) -> bool {
    hovered // `:100` / `:107`
}

/// `layout(screen, name_w)` — the whole page through the shared pass, in the
/// source's construction order. `name_w` only feeds the name plate's value
/// offset (the draw), not a rect, so every returned rect is font-free.
pub fn layout(screen: Vec2, name_w: f32) -> Layout {
    let _ = name_w; // the plate's rect is style-driven (400x40 -> 100%); see `draw_info_menu`.
    let full = super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]); // `UIState.cs:9-11`
    // The root: `Width 500, Height 380+4, Top 220, HAlign .5` (`:186-193`).
    let root = uistate::resolve(
        full,
        uistate::Style::px(0.0),
        uistate::Style::px(220.0),
        uistate::Style::px(500.0),
        uistate::Style::px(384.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // `SetPadding(0)` (`:194`) — the root's inner is its outer.
    let root_inner = uistate::inner(root, [0.0; 4]);
    // The panel: `Width 100%, Height 384-150-4, Top 50` (`:196-204`).
    let panel = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(50.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(230.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // `uIPanel.SetPadding(0)` (`:203`).
    let panel_inner = uistate::inner(panel, [0.0; 4]);
    // The preview: `80x80, Top -70, VAlign 0, HAlign .5` of the panel
    // (`MakeCharPreview`, `:236-252`).
    let preview = uistate::resolve(
        panel_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(-70.0),
        uistate::Style::px(80.0),
        uistate::Style::px(80.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The top container: `Width 100%, Height 50`, `PaddingTop 4` (`:207-215`).
    let top = uistate::resolve(
        panel_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(50.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let top_inner = uistate::inner(top, [0.0, 4.0, 0.0, 0.0]);
    // The categories: `Left (-240 + 48*id, 0.5), VAlign 0, HAlign 0` of the top
    // inner, 44x44 texture-sized (`CreateColorPicker`, `:828-833`).
    let categories = std::array::from_fn(|id| {
        uistate::resolve(
            top_inner,
            uistate::Style::new(-240.0 + 48.0 * id as f32, 0.5),
            uistate::Style::px(0.0),
            uistate::Style::px(44.0),
            uistate::Style::px(44.0),
            0.0,
            0.0,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });
    // The separator: `Width (-25, 1), Top 6, Left -2.5, VAlign 1, HAlign .5`
    // (`:770-778`); the element's own height is the 6x4 sheet's (`:28`).
    let separator = uistate::resolve(
        top_inner,
        uistate::Style::px(-2.5),
        uistate::Style::px(6.0),
        uistate::Style::new(-25.0, 1.0),
        uistate::Style::px(4.0),
        0.5,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The middle container: `Top (50 + 6, 0), Width 100%, Height 230-70`,
    // `PaddingTop 3` (`:216-225`).
    let middle = uistate::resolve(
        panel_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(56.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(160.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let middle_inner = uistate::inner(middle, [0.0, 3.0, 0.0, 0.0]);

    // --- The Info menu (`MakeInfoMenu`, `:845-944`) ---
    // The info container: `Width/Height 100%`, `HAlign .5`, `SetPadding(10)`,
    // `PaddingBottom/Top = 0` (`:847-856`).
    let info = uistate::resolve(
        middle_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::pct(1.0),
        uistate::Style::pct(1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [10.0, 0.0, 10.0, 0.0],
    );
    let info_inner = uistate::inner(info, [10.0, 0.0, 10.0, 0.0]);
    // The name plate: `UICharacterNameButton` (400x40 style), `Width 100%`,
    // `HAlign .5` (`:858-861`).
    let info_name = uistate::resolve(
        info_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(40.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The difficulty column: `HAlign 0, VAlign 1, Width (-4, 0.4), Height
    // (-50, 1)` (`:865-876`).
    let info_column = uistate::resolve(
        info_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::new(-4.0, 0.4),
        uistate::Style::new(-50.0, 1.0),
        0.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The description highlight: `HAlign 1, VAlign 1, Width (-8, 0.6), Left -4,
    // Height = the column's style` (`:877-887`).
    let info_highlight = uistate::resolve(
        info_inner,
        uistate::Style::px(-4.0),
        uistate::Style::px(0.0),
        uistate::Style::new(-8.0, 0.6),
        uistate::Style::new(-50.0, 1.0),
        1.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The four rows: `Height (0, 1/4)` at `VAlign 0 / 1/3 / 2/3 / 1`
    // (`:889-916`, build order Journey/Classic/Mediumcore/Hardcore).
    let difficulty_buttons = std::array::from_fn(|k| {
        uistate::resolve(
            info_column,
            uistate::Style::px(0.0),
            uistate::Style::px(0.0),
            uistate::Style::pct(1.0),
            uistate::Style::pct(1.0 / 4.0),
            0.0,
            match k {
                0 => 0.0,       // Journey: `VAlign = 0f` (`:913`)
                1 => 1.0 / 3.0, // Classic: `1/(num4-1)` (`:892`)
                2 => 2.0 / 3.0, // Mediumcore: `2/(num4-1)` (`:899`)
                _ => 1.0,       // Hardcore: `1f` (`:906`)
            },
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });

    // --- The HSL menu (`MakeHSLMenu`, `:967-1038`) ---
    // The container: `220x158, HAlign .5, VAlign 0` (`:969-977`).
    let hsl = uistate::resolve(
        middle_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(220.0),
        uistate::Style::px(158.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let hsl_inner = uistate::inner(hsl, [0.0; 4]);
    // The slider panel: `220x104, Top 10, HAlign .5`, `PaddingTop 3` (`:978-988`).
    let hsl_panel = uistate::resolve(
        hsl_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(10.0),
        uistate::Style::px(220.0),
        uistate::Style::px(104.0),
        0.5,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let hsl_panel_inner = uistate::inner(hsl_panel, [0.0, 3.0, 0.0, 0.0]);
    // The sliders: `Width (-10, 1), Top 30*id, VAlign 0, HAlign 0` (`:1045-1055`);
    // `UIColoredSlider.DrawSelf` draws the bar at `(X + W - 10, Y + 10 + 8)`
    // (`UIColoredSlider.cs:66-67`).
    let hsl_sliders = std::array::from_fn(|k| {
        let dims = uistate::resolve(
            hsl_panel_inner,
            uistate::Style::px(0.0),
            uistate::Style::px(30.0 * k as f32),
            uistate::Style::new(-10.0, 1.0),
            uistate::Style::px(25.0),
            0.0,
            0.0,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        );
        [dims[0] + dims[2] - 10.0, dims[1] + 18.0]
    });
    // The hex panel: `VAlign 1, HAlign 1, 100x32` of the container (`:992-998`).
    let hsl_hex_panel = uistate::resolve(
        hsl_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(100.0),
        uistate::Style::px(32.0),
        1.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // Copy/Paste/Randomize: `VAlign 1, HAlign 0, Left 0/40/80`, SmallPanel
    // 32x32 (`:1006-1032`).
    let hsl_buttons = std::array::from_fn(|k| {
        uistate::resolve(
            hsl_inner,
            uistate::Style::px(40.0 * k as f32),
            uistate::Style::px(0.0),
            uistate::Style::px(32.0),
            uistate::Style::px(32.0),
            0.0,
            1.0,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });

    // --- The hairstyles menu (`MakeHairstylesMenu`, `:254-304`) ---
    // The menu container: `Width (-10, 1), Height 100%, HAlign .5, VAlign .5,
    // Top 6` (`:257-264`).
    let hair_menu = uistate::resolve(
        middle_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(6.0),
        uistate::Style::new(-10.0, 1.0),
        uistate::Style::pct(1.0),
        0.5,
        0.5,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let hair_menu_inner = uistate::inner(hair_menu, [0.0; 4]);
    // The UIList: `Width (-18, 1), Height (-6, 1)`, `SetPadding(4)` (`:267-273`).
    let hair_list = uistate::resolve(
        hair_menu_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::new(-18.0, 1.0),
        uistate::Style::new(-6.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [4.0; 4],
    );
    // The grid content: `Width 100%`, `Height 48 * rows` of the list inner
    // (`:284-289`). Its `Parent` is the `UIList`, so `Top`/`Height` resolve
    // against the ∞ parent height (`UIElement.cs:288-291`,
    // `uistate::resolve_in_list`) — the pixel `Height` is unaffected, and the
    // `Width 100%` still comes from the list's real inner width.
    let rows = (HAIRSTYLES.len() / 10 + usize::from(HAIRSTYLES.len() % 10 != 0)) as f32;
    let hair_grid = uistate::resolve_in_list(
        uistate::inner(hair_list, [4.0; 4]),
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::pct(1.0),
        uistate::Style::px(48.0 * rows),
        0.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The scrollbar: `HAlign 1, Height (-30, 1), Top 10` (`:274-280`).
    let hair_scrollbar = uistate::resolve(
        hair_menu_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(10.0),
        uistate::Style::px(20.0),
        uistate::Style::new(-30.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );

    // --- The cloth-styles menu (`MakeClothStylesMenu`, `:311-528`) ---
    // The menu container: `Width/Height 100%, HAlign .5, VAlign .5` (`:313-320`).
    let cloth_menu = uistate::resolve(
        middle_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::pct(1.0),
        uistate::Style::pct(1.0),
        0.5,
        0.5,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let cloth_inner = uistate::inner(cloth_menu, [0.0; 4]);
    // The buttons: `Left i*46 + (11 if i < 5 else 29), Top 0`, 44x80
    // (`:322-335` + `UIClothStyleButton.cs:36-38`).
    let cloth_buttons = std::array::from_fn(|i| {
        let num2 = if i < VALID_CLOTH_STYLES.len() / 2 { 11.0 } else { 29.0 };
        uistate::resolve(
            cloth_inner,
            uistate::Style::px(i as f32 * 46.0 + num2),
            uistate::Style::px(0.0),
            uistate::Style::px(44.0),
            uistate::Style::px(80.0),
            0.0,
            0.0,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });
    // The separator: `Width (-38, 1), HAlign .5, VAlign 1, Top -67, Left -3`
    // (`:441-449`).
    let cloth_separator = uistate::resolve(
        cloth_inner,
        uistate::Style::px(-3.0),
        uistate::Style::px(-52.0 - 15.0),
        uistate::Style::new(-38.0, 1.0),
        uistate::Style::px(4.0),
        0.5,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The armor row: `170x50, Left (26, 0.5), VAlign 1, Top -22` (`:338-346`).
    let armor_row = uistate::resolve(
        cloth_inner,
        uistate::Style::new(60.0 - 34.0, 0.5),
        uistate::Style::px(-22.0),
        uistate::Style::px(170.0),
        uistate::Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let armor_row_inner = uistate::inner(armor_row, [0.0; 4]);
    // The five armor buttons: `VAlign .5` at `HAlign 0 / 0.5 / 0.25 / 0.75 / 1`
    // (`:348-384`, build order none/hallowed/silver/formal/swimming).
    let armor_aligns = [0.0, 0.5, 0.25, 0.75, 1.0];
    let armor_buttons = std::array::from_fn(|k| {
        uistate::resolve(
            armor_row_inner,
            uistate::Style::px(0.0),
            uistate::Style::px(0.0),
            uistate::Style::px(32.0),
            uistate::Style::px(32.0),
            armor_aligns[k],
            0.5,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });
    // The template row: `100x50, Left (60, 0.5), VAlign 1, Top 14` (`:396-405`).
    let template_row = uistate::resolve(
        cloth_inner,
        uistate::Style::new(60.0, 0.5),
        uistate::Style::px(-15.0 + 38.0 - 9.0),
        uistate::Style::px(100.0),
        uistate::Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let template_row_inner = uistate::inner(template_row, [0.0; 4]);
    // Copy/Paste/Randomize: `VAlign .5` at `HAlign 0 / 0.5 / 1` (`:406-430`).
    let template_buttons = std::array::from_fn(|k| {
        uistate::resolve(
            template_row_inner,
            uistate::Style::px(0.0),
            uistate::Style::px(0.0),
            uistate::Style::px(32.0),
            uistate::Style::px(32.0),
            [0.0, 0.5, 1.0][k],
            0.5,
            0.0,
            0.0,
            f32::MAX,
            [0.0; 4],
        )
    });
    // The voice row: `90x50, HAlign 1, Left (-60, -0.5), VAlign 1, Top -15`
    // (`:431-440`); the play button: 52x52, `VAlign .5, HAlign .5` (`:474-480`).
    let voice_row = uistate::resolve(
        cloth_inner,
        uistate::Style::new(-60.0, -0.5),
        uistate::Style::px(-15.0),
        uistate::Style::px(90.0),
        uistate::Style::px(50.0),
        1.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let voice_button = uistate::resolve(
        uistate::inner(voice_row, [0.0; 4]),
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(52.0),
        uistate::Style::px(52.0),
        0.5,
        0.5,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // W4-e10 — the prev/next `UIImageButton`s (`:452-473`): the
    // `TexturePackButtons` sheet is 64x64, `Frame(2,2,0,1)`/`(1,1)` = 32x32
    // (the ctor sizes the element to the frame, `UIImageButton.cs:29-33`).
    // `VAlign .5, HAlign 0/1, Left (0,0)` of the voice row.
    let voice_row_inner = uistate::inner(voice_row, [0.0; 4]);
    let voice_prev = uistate::resolve(
        voice_row_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(32.0),
        uistate::Style::px(32.0),
        0.0,
        0.5,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let voice_next = uistate::resolve(
        voice_row_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(0.0),
        uistate::Style::px(32.0),
        uistate::Style::px(32.0),
        1.0,
        0.5,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    // The pitch slider element (`:505-512`): `Width (187,0)`, Height unset
    // (0), `VAlign 1, HAlign .5, Top -10, Left 55`. The bar/hit/knob derive
    // through [`voice_pitch_rects`] (`UIColoredSlider.DrawSelf`'s
    // `DrawValueBar(X + W - 10, Y + 10 + 8)`, `:76`).
    let voice_pitch = uistate::resolve(
        voice_row_inner,
        uistate::Style::px(55.0),
        uistate::Style::px(-10.0),
        uistate::Style::new(187.0, 0.0),
        uistate::Style::px(0.0),
        0.5,
        1.0,
        0.0,
        0.0,
        // `MaxWidth = StyleDimension.Fill` (`UIElement.cs:33`) clamps the 187
        // to the 90-px voice row (`UIElement.cs:318-321`), so the element is
        // 90 wide at x = 650 + 55 + 45 - 45 = 705 (`UICharacterCreation.cs:510`).
        voice_row_inner[2],
        [0.0; 4],
    );

    // --- Back / Create (`MakeBackAndCreatebuttons`, `:1177-1203`) ---
    // `Width (-10, 0.5), Height 50, VAlign 1, Top -45`, `HAlign 0/1` of the root.
    let back = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(-45.0),
        uistate::Style::new(-10.0, 0.5),
        uistate::Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );
    let create = uistate::resolve(
        root_inner,
        uistate::Style::px(0.0),
        uistate::Style::px(-45.0),
        uistate::Style::new(-10.0, 0.5),
        uistate::Style::px(50.0),
        1.0,
        1.0,
        0.0,
        0.0,
        f32::MAX,
        [0.0; 4],
    );

    Layout {
        root,
        panel,
        preview,
        top,
        top_inner,
        categories,
        separator,
        middle,
        middle_inner,
        info_name,
        info_column,
        info_highlight,
        difficulty_buttons,
        hsl,
        hsl_panel,
        hsl_sliders,
        hsl_hex_panel,
        hsl_buttons,
        hair_grid,
        hair_list,
        hair_scrollbar,
        hair_menu,
        cloth_buttons,
        cloth_separator,
        armor_buttons,
        template_row,
        template_buttons,
        voice_button,
        voice_prev,
        voice_next,
        voice_pitch,
        back,
        create,
    }
}

/// The active middle menu per category — the `Click_*` re-append
/// (`:1250-1275`) and `SelectColorPicker`'s fall-through (`:1810-1833`):
/// CharInfo -> Info, Clothing -> ClothStyles, HairStyle -> Hairstyles,
/// HairColor..Shoes -> the HSL menu over that colour.
pub fn middle_for(category: usize) -> MiddleMenu {
    match category {
        0 => MiddleMenu::Info,
        1 => MiddleMenu::ClothStyles,
        2 => MiddleMenu::Hairstyles,
        3..=9 => MiddleMenu::Hsl { color_id: category },
        _ => MiddleMenu::Info,
    }
}

/// The middle menus (`_middleContainer`'s four children, `:228-231`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiddleMenu {
    Info,
    Hsl { color_id: usize },
    Hairstyles,
    ClothStyles,
}

/// The picker texture per category (`CreateColorPicker`'s texture paths,
/// `:735-743`, plus `:765`'s CharInfo): the index into `Lookups::cc_colors`
/// (0..=7 — Hair, Eye, EyeBack, Skin, Shirt, Undershirt, Pants, Shoes,
/// `assets.rs:988-997`) — `HairStyle`/`CharInfo` use their own Lookups fields.
pub fn category_texture(id: usize) -> Option<usize> {
    match id {
        3 => Some(0), // ColorHair (`:735`)
        4 => Some(1), // ColorEye (`:736`; the `ColorEyeBack` middle is 2)
        5 => Some(3), // ColorSkin (`:737`)
        6 => Some(4), // ColorShirt (`:738`)
        7 => Some(5), // ColorUndershirt (`:739`)
        8 => Some(6), // ColorPants (`:740`)
        9 => Some(7), // ColorShoes (`:741`)
        _ => None,
    }
}

// --- HSL maths (the scaled triple) ---------------------------------------------

/// `UICharacterCreation.ScaledHslToRgb` (`:2354-2357`):
/// `Main.hslToRgb(hue, saturation, luminosity * 0.85f + 0.15f)`.
pub fn hsl_to_rgb_scaled(hsl: [f32; 3]) -> [u8; 4] {
    color::hsl_to_rgb(hsl[0] as f64, hsl[1] as f64, (hsl[2] * 0.85 + 0.15) as f64, 255)
}

/// `UICharacterCreation.RgbToScaledHsl` (`:2359-2365`):
/// `Main.rgbToHsl(color)` with `Z = (Z - 0.15f) / 0.85f`, then
/// `Vector3.Clamp(value, Zero, One)`.
pub fn rgb_to_hsl_scaled(rgb: [u8; 4]) -> [f32; 3] {
    let (h, s, l) = color::rgb_to_hsl(rgb);
    let clamp = |v: f32| v.clamp(0.0, 1.0); // `Vector3.Clamp` (`:2364`)
    [
        clamp(h as f32),
        clamp(s as f32),
        clamp((l as f32 - 0.15) / 0.85),
    ]
}

/// `GetHexText` (`:1170-1173`): `"#" + pendingColor.Hex3().ToUpper()` — the
/// three colour bytes as two uppercase hex digits each.
pub fn hex_text(rgb: [u8; 4]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// `GetHSLSliderColorAt` (`:1126-1135`): the per-bar blip colours. `hsl` is the
/// live `_currentColorHSL`; `point_at` is the blip's `i/167` position.
pub fn slider_blip_color(id: usize, point_at: f32, hsl: [f32; 3]) -> [u8; 4] {
    match id {
        0 => hsl_to_rgb_scaled([point_at, 1.0, 0.5]),       // `:1130`
        1 => hsl_to_rgb_scaled([hsl[0], point_at, hsl[2]]), // `:1131`
        _ => hsl_to_rgb_scaled([hsl[0], hsl[1], point_at]), // `:1132`
    }
}

/// XNA `Color.Lerp(a, b, t)`: `MathHelper.Clamp(t, 0, 1)` then
/// `MathHelper.Lerp` on the unpacked bytes per channel, truncated toward
/// zero — the byte-space `color::lerp` the `GetVoicePitchColorAt` port uses.
/// (The old `/255 → lerp → *255` vector round-trip could come back one byte
/// low and never clamped `t`.)
pub fn lerp_rgb(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    color::lerp(a, b, t.clamp(0.0, 1.0))
}

/// The slider chrome at `(right_x, centre_y)` — `UIColoredSlider.DrawSelf`
/// (`UIColoredSlider.cs:66-67`) + `DrawValueBar` (`:83-95`): the bar rect
/// (178x16, right edge at `right_x`) and the in-bar hit rectangle
/// `(X + 5 - 2, Y + 4, W - 4, H - 8)` (`:105-108`).
pub fn hsl_slider_rects(right_x: f32, centre_y: f32) -> ([f32; 4], [f32; 4]) {
    // `DrawValueBar` builds the rect with `(int)` casts (`:118-119`): the
    // truncated `drawPosition.X - 178` / `drawPosition.Y - 8`, so the bar
    // origin FLOORS a fractional right edge instead of keeping the half pixel.
    let bar = [
        right_x.floor() - sliders::BAR_W,
        centre_y.floor() - sliders::BAR_H / 2.0,
        sliders::BAR_W,
        sliders::BAR_H,
    ];
    let hit = [bar[0] + 3.0, bar[1] + 4.0, sliders::BAR_W - 4.0, sliders::BAR_H - 8.0];
    (bar, hit)
}

/// The knob centre (`UIColoredSlider.cs:125-127`): `(num + 167*scale*value,
/// num2 + 4*scale)` with the sheet's float-half centre origin — at scale 1,
/// `(bar.x + 5 + 167*value, bar.y + 8)`.
pub fn hsl_slider_knob(bar: [f32; 4], value: f32) -> [f32; 2] {
    [bar[0] + 5.0 + sliders::BLIPS as f32 * value, bar[1] + 8.0]
}

/// W4-e10 — the pitch slider's bar/hit rects from the element rect
/// (`voice_pitch`): `UIColoredSlider.DrawSelf` draws the value bar at
/// `(X + Width - 10, Y + 10 + 8)` (`UIColoredSlider.cs:76`), then
/// [`hsl_slider_rects`] centres the 178x16 bar on that point. The element's
/// Height is unset (0), so the bar sits 18 px below the element's top.
pub fn voice_pitch_rects(element: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    hsl_slider_rects(element[0] + element[2] - 10.0, element[1] + 18.0)
}

/// The read a drag produces (`UIColoredSlider.cs:130-133`):
/// `(mouseX - rectangle.X) / rectangle.Width` inside the hit rectangle, 0 left
/// of it, 1 right of it.
fn hsl_slider_value(hit: [f32; 4], mouse_x: f32) -> f32 {
    if mouse_x >= hit[0] && mouse_x <= hit[0] + hit[2] {
        return (mouse_x - hit[0]) / hit[2];
    }
    if hit[0] >= mouse_x {
        return 0.0;
    }
    1.0
}

/// One bar's draw-time drag row — the `UIColoredSlider.DrawSelf` aim/lock
/// (`UIColoredSlider.cs:46-107`) driving `UpdateHSLValue` (`:1102-1124`) for
/// row `k`. Mirrors C# per slider, in append order:
/// - start (`:49-52`): clear the lock when the button is up — so a later
///   sibling wipes an earlier sibling's hover lock;
/// - `GetUsageLevel` (`UISliderBase.cs:17-29`): another row locked → this row's
///   hover is suppressed (`:139-142`);
/// - aim (`:87`): `(lock == this) | wasInBar`; write only when the button is
///   down AND the lock was already held from a previous pass (`:90-97`);
/// - end (`:104-107`): if aimed and no lock, latch the lock to this row —
///   regardless of `mouse_down`, so a plain hover frame arms it.
/// Returns whether the row is aimed (its `ColorHighlight` flag).
fn hsl_slider_row_update(
    l: &Layout,
    state: &mut CreationState,
    k: usize,
    color_id: usize,
    mouse: Vec2,
    mouse_down: bool,
) -> bool {
    if !mouse_down {
        // `if (!Main.mouseLeft) UISliderBase.CurrentLockedSlider = null;`
        // (`UIColoredSlider.cs:49-52`), at the head of THIS slider's DrawSelf.
        state.hsl_grab = 0;
    }
    let [right_x, centre_y] = l.hsl_sliders[k];
    let (_, hit) = hsl_slider_rects(right_x, centre_y);
    let in_bar = in_rect(mouse, hit);
    // `GetUsageLevel` (`UISliderBase.cs:17-29`): 1 = locked to this row,
    // 2 = another row holds the lock.
    let locked = state.hsl_grab == (k + 1) as u8;
    let other_locked = state.hsl_grab != 0 && !locked;
    // `DrawValueBar` (`UIColoredSlider.cs:134-142`): `flag` (the hover) is
    // forced false when another row is locked; `wasInBar` is that flag.
    let was_in_bar = in_bar && !other_locked;
    // `:87` — `(CurrentLockedSlider == this) | wasInBar` aims this row.
    let active = locked || was_in_bar;
    if active {
        if mouse_down && locked {
            // `UpdateHSLValue(id, obj)` (`:1102-1124`): the one dragged
            // component writes into the retained `_currentColorHSL`, the
            // colour converts, `ApplyPendingColor` lands it. The other two
            // components keep their exact values (never re-derived from
            // the quantised RGB). Needs the lock held from a PREVIOUS pass
            // (the latch below lands after this test, `:104-107`).
            state.color_hsl[k] = hsl_slider_value(hit, mouse.x);
            state
                .draft
                .set_color_of(color_id, hsl_to_rgb_scaled(state.color_hsl));
        }
        // `:104-107` — `CurrentLockedSlider = CurrentAimedSlider` whenever it
        // is null: a hover-only frame (button up) arms the lock too.
        if state.hsl_grab == 0 {
            state.hsl_grab = (k + 1) as u8;
            state.hsl_latched = true;
        }
    }
    active
}

/// The draw-time drag half of the HSL menu — `UIColoredSlider.DrawSelf`'s
/// `CurrentAimedSlider`/`CurrentLockedSlider` aim/lock (`UIColoredSlider.cs:
/// 49-107`) driving `UpdateHSLValue` (`:1102-1124`) for the three bars in
/// append order (Hue, Saturation, Luminance): the lock is cleared per bar
/// when the button is up, latched on any aimed frame (hover included) and
/// re-writes the locked bar's HSL component while held; releasing clears it.
/// Returns the three hover flags (the `ColorHighlight` overlay).
pub fn hsl_sliders_update(
    l: &Layout,
    state: &mut CreationState,
    mouse: Vec2,
    mouse_down: bool,
) -> [bool; 3] {
    let mut highlight = [false; 3];
    state.hsl_latched = false;
    if state.category < 3 {
        // The HSL menu is only live over a colour category (`:1826`).
        state.hsl_grab = 0;
        state.hsl_hovered = [false; 3];
        state.hsl_sounded = [false; 3];
        return highlight;
    }
    let color_id = state.category;
    // The per-bar `if (!mouseLeft) CurrentLockedSlider = null` head
    // (`UIColoredSlider.cs:49-52`) lives in `hsl_slider_row_update`, so each
    // later bar clears an earlier bar's hover lock exactly as C# does.
    for k in 0..3 {
        highlight[k] = hsl_slider_row_update(l, state, k, color_id, mouse, mouse_down);
    }
    highlight
}

/// `SelectColorPicker`'s seed (`:1834-1859`): on a colour picker click the C#
/// sets `_currentColorHSL = RgbToScaledHsl(player.<color>)` before drawing the
/// HSL menu. Categories 0..=2 return earlier (`Click_CharInfo` etc.) and never
/// reach the HSL container, so only 3..=9 seed.
pub fn select_color_picker(state: &mut CreationState, category: usize) {
    let color = state.draft.color_of(category).unwrap_or([255; 4]);
    state.color_hsl = rgb_to_hsl_scaled(color);
}

// --- The voice picker (W4-e10) --------------------------------------------------
/// W4-e10 — the cues one char-creation update may emit: the pitch bar's
/// Menu_Tick latches (`UIColoredSlider.cs:83-92`/`:134-143`) and the one
/// `PlayVoicePreview` (`:1517-1527`). The caller (the flow's draw arm) plays
/// them through `Audio` on the bare-`Main.rand` stand-in — the creation screen
/// runs outside every world swap (`Click_RandomizePlayer`'s convention).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoicePreviewCues {
    /// One `PlaySound(12)` from the pitch bar (the usage cue OR the hover
    /// edge — the C# can fire both in a frame, the port folds them to the
    /// bar's single Menu_Tick seam).
    pub menu_tick: bool,
    /// The preview hurt-voice play (`PlayVoicePreview`).
    pub preview: bool,
}

/// W4-e10 — `PlayVoicePreview` (`:1517-1527`): the per-frame latch — the first
/// request in a frame plays, the rest are swallowed. Returns whether THIS
/// request should play (the caller resolves the voice through
/// [`preview_voice`] and drains it). The C# swaps `_player.position` to
/// `(-1,-1)` around `PlayHurtSound` so the cue is unpositioned; the port's
/// drain already plays every voice arm at `(-1,-1)`.
pub fn play_voice_preview(state: &mut CreationState) -> bool {
    if state.played_voice_preview {
        return false;
    }
    state.played_voice_preview = true;
    true
}

/// W4-e10 — the preview's voice: a fresh `PendingPlayer` has no stoned buff,
/// no voiceOverride, no mount/werewolf/armor, so `PlayHurtSound` reduces to
/// its tail — [`crate::player::default_voice_hurt`] over the draft's voice
/// fields (`Player.cs:38694-38712`). The creation screen is a menu: no world
/// seeds are live, so the DST/remix flags are false.
pub fn preview_voice(draft: &NewPlayerDraft) -> Option<crate::player::HurtVoice> {
    crate::player::default_voice_hurt(
        draft.voice_variant,
        draft.voice_pitch_offset,
        is_male(draft.skin_variant),
        false,
        false,
    )
}

/// W4-e10 — the pitch bar's draw-side drag (`UIColoredSlider.DrawSelf`,
/// `UIColoredSlider.cs:46-112` over the creation screen's `SetPitchSlider_
/// Keyboard`/`PitchSliderUpdate`): an aimed frame with the lock free latches
/// `CurrentLockedSlider` (`:104-107`, even with the button up — the hover
/// pre-lock the press frame writes on), while held the bar re-writes
/// `voicePitchOffset` every frame (the one-Menu_Tick-per-grab `_soundedUsage`
/// latch, `:83-92`); the hover edge plays one Menu_Tick
/// (`_alreadyHovered`, `:134-143`); a change arms the 3-tick preview debounce
/// (`PitchChanged`, `:658-662`) that `PitchSliderUpdate` (`:649-656`) drains
/// (Update-before-DrawSelf: ticked before this pass's write).
/// Returns the cues to play. Only live over the ClothStyles menu (the voice
/// row's home); the HSL bars own the lock elsewhere (`GetUsageLevel`).
pub fn voice_pitch_update(
    l: &Layout,
    state: &mut CreationState,
    mouse: Vec2,
    mouse_down: bool,
) -> VoicePreviewCues {
    let mut cues = VoicePreviewCues::default();
    // `UICharacterCreation.Update` (`:176-180`) clears the per-frame preview
    // latch at the head of every update — the port's draw pass is the update.
    state.played_voice_preview = false;
    if !matches!(middle_for(state.category), MiddleMenu::ClothStyles) {
        // The voice row is not live: release the latch, keep the debounce.
        state.pitch_grab = false;
        state.pitch_sounded_usage = false;
        state.pitch_already_hovered = false;
        return cues;
    }
    let (_, hit) = voice_pitch_rects(l.voice_pitch);
    let in_bar = in_rect(mouse, hit);
    // `PitchSliderUpdate` (`UICharacterCreation.cs:650-656`) runs in `Update`,
    // BEFORE `DrawSelf`'s write (`SetPitchSlider_Keyboard`, `:687-697`, re-arms
    // the 3-tick cooldown at `:692`/`:662`). Tick the pre-write state first:
    // a frame entered with `cooldown == 1` fires the pending preview and only
    // then re-arms the cooldown.
    if state.pitch_changed {
        state.pitch_changed_cooldown -= 1;
        if state.pitch_changed_cooldown <= 0 {
            state.pitch_changed = false;
            if play_voice_preview(state) {
                cues.preview = true;
            }
        }
    }
    if !mouse_down {
        // `if (!Main.mouseLeft) CurrentLockedSlider = null;` (`:49-52`).
        state.pitch_grab = false;
    }
    // `(CurrentLockedSlider == this) | wasInBar` aims the bar (`:87`), off the
    // lock captured BEFORE this pass's latch (`:104-107`).
    let was_locked = state.pitch_grab;
    let aimed = in_bar || was_locked;
    if aimed {
        if mouse_down && was_locked {
            // `_slideKeyboardAction(obj)` (`:90`) — `SetPitchSlider_Keyboard`.
            // The write (and the usage tick) needs the lock held from a
            // PREVIOUS pass; the latch frame below writes nothing.
            let amount = hsl_slider_value(hit, mouse.x);
            set_pitch_slider(state, amount);
            // The usage cue is gated only by `_soundedUsage`, never by whether
            // the value moved (`:93-97`): pressing exactly on the knob still
            // plays its one Menu_Tick. The change instead arms the preview
            // debounce inside `SetPitchSlider_Keyboard` (`:691`).
            if !state.pitch_sounded_usage {
                cues.menu_tick = true; // `PlaySound(12)` (`:95`)
            }
            state.pitch_sounded_usage = true; // `:97`
        } else {
            // The aimed-but-unlocked / button-up frame (`:99-102`).
            state.pitch_sounded_usage = false;
        }
    }
    // `:104-107` — the end-of-DrawSelf transfer: an aimed frame with the lock
    // free (a hover frame, button up or down) latches `CurrentLockedSlider`,
    // so a press over the hovered bar takes the locked write branch at once.
    if aimed && !was_locked {
        state.pitch_grab = true;
    }
    // The hover-edge Menu_Tick (`DrawValueBar`, `:131-143`): the highlight
    // draws while aimed; the FIRST aimed frame plays one 12.
    if aimed {
        if !state.pitch_already_hovered {
            cues.menu_tick = true; // `PlaySound(12)` (`:136`)
        }
        state.pitch_already_hovered = true;
    } else {
        state.pitch_already_hovered = false;
    }
    cues
}

/// W4-g22 DOC-SWEEP — the HSL bars' two per-bar cue latches
/// (`UIColoredSlider.cs`): the hover enter plays 12 once
/// (`_alreadyHovered`, `:134-142` — the highlight flag IS the latch input)
/// and the held drag plays 12 once per spell (`_soundedUsage`, `:83-92`,
/// re-arming on release). Runs after [`hsl_sliders_update`] with its
/// highlight answer; returns the number of 12s to play. A lock suppresses the
/// other bars (`GetUsageLevel` 2 -> `UIColoredSlider.cs:61-64`, `:139-143`)
/// and the latch frame defers the usage tick (`:87-90`, `:104-107`), so the
/// live draw path plays at most one tick per frame.
pub fn hsl_slider_cues(state: &mut CreationState, highlight: [bool; 3], mouse_down: bool) -> u32 {
    let mut cues = 0;
    // The pending latch of the pass just run (`UIColoredSlider.cs:104-107`):
    // that frame aimed the bar but did not write, so it must not fire the
    // `_soundedUsage` tick (`:90`); the first locked frame does.
    let latched = state.hsl_latched;
    state.hsl_latched = false;
    for k in 0..3 {
        // The hover latch (`:131-143`): `flag || lockMode == 1` is the
        // highlight the update derived.
        if highlight[k] {
            if !state.hsl_hovered[k] {
                cues += 1; // `:136`
            }
            state.hsl_hovered[k] = true;
        } else {
            state.hsl_hovered[k] = false;
        }
        // The usage latch (`:90-97`): the locked bar under a held button, off
        // the PRE-latch lock (the latch frame writes nothing).
        let dragging = mouse_down && state.hsl_grab == (k + 1) as u8 && !latched;
        if dragging {
            if !state.hsl_sounded[k] {
                cues += 1; // `:85`
            }
            state.hsl_sounded[k] = true;
        } else {
            state.hsl_sounded[k] = false;
        }
    }
    cues
}

// --- The Randomize / Copy / Paste handlers -------------------------------------

/// `PlayerVariantID.Sets.AltGenderReference` (`ID/PlayerVariantID.cs:21`) — the
/// gender counterpart `Player.Male`'s setter remaps to (`Player.cs:3411-3424`).
pub fn alt_gender_reference(skin_variant: i32) -> i32 {
    match skin_variant {
        0 => 4,
        1 => 5,
        2 => 6,
        3 => 7,
        4 => 0,
        5 => 1,
        6 => 2,
        7 => 3,
        8 => 9,
        9 => 8,
        10 => 11,
        11 => 10,
        // `CreateIntSet`'s default (`SetFactory.cs:113`); `Male`'s setter only
        // ever remaps a value in 0..=11.
        _ => 0,
    }
}

/// `Player.Male`'s setter (`Player.cs:3411-3424`): setting the gender remaps
/// `skinVariant` to [`alt_gender_reference`] whenever it differs from the
/// current one (`Sex = value` only when `Male != value`).
fn set_male(skin_variant: &mut i32, male: bool) {
    if male != is_male(*skin_variant) {
        *skin_variant = alt_gender_reference(*skin_variant);
    }
}

/// `GetRandomColorVector` (`:1814-1817`): `(NextFloat, NextFloat, NextFloat)`.
pub fn random_color_vector(rng: &mut UnifiedRandom) -> [f32; 3] {
    [rng.next_float(), rng.next_float(), rng.next_float()]
}

/// `Click_RandomizeSingleColor` (`:1804-1812`): the random colour the HSL
/// menu's Randomize button lands in the active category, plus the raw vector
/// the C# parks in `_currentColorHSL` (`:1809`) — the bars must read the raw
/// components, not the RGB round-trip.
pub fn randomize_single_color(rng: &mut UnifiedRandom) -> ([u8; 4], [f32; 3]) {
    let vector = random_color_vector(rng);
    (hsl_to_rgb_scaled(vector), vector)
}

/// The `switch (player.hair + 1)` females of `Click_RandomizePlayer`
/// (`:1598-1674`) — every listed case forces `Male = false`.
const FEMALE_HAIR_CASES: [i32; 69] = [
    5, 6, 7, 10, 12, 19, 22, 23, 26, 27, 30, 33, 34, 35, 37, 38, 39, 40, 41, 44, 45, 46, 47, 48,
    49, 51, 56, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 79, 80, 81, 82, 84, 85, 86, 87, 88, 90,
    91, 92, 93, 95, 96, 98, 100, 102, 104, 107, 108, 113, 124, 126, 133, 134, 135, 144, 146, 147,
    163, 165,
];

/// `Click_RandomizePlayer` (`:1567-1679`): the cloth menu's Randomize button,
/// over the draft. The preview armour assignments stay the screen's
/// documented no-item-icon deviation: the `Main.rand` draws are still
/// consumed in the source's order so the stream stays 1:1. W4-e10 lands the
/// voice pair (`:1593-1597`) and the trailing `UpdateSelectedGender`
/// (`:1677`); the preview itself plays through the caller's audio seam.
pub fn randomize_player(rng: &mut UnifiedRandom, draft: &mut NewPlayerDraft, hair_picked: &mut bool) {
    // `int index = Main.rand.Next(AvailableHairstyles.Count);`
    // `player.hair = AvailableHairstyles[index]; this._lastSelectedHairstyle = player.hair;`
    draft.hair = HAIRSTYLES[rng.next_max(HAIRSTYLES.len() as i32) as usize];
    *hair_picked = true;

    // `player.eyeColor = ScaledHslToRgb(GetRandomColorVector());`
    // `while (player.eyeColor.R + player.eyeColor.G + player.eyeColor.B > 300) { ... }`
    let mut eye = hsl_to_rgb_scaled(random_color_vector(rng));
    while eye[0] as i32 + eye[1] as i32 + eye[2] as i32 > 300 {
        eye = hsl_to_rgb_scaled(random_color_vector(rng));
    }
    draft.eye_color = eye;

    // `float num = (float)Main.rand.Next(60, 120) * 0.01f; if (num > 1f) num = 1f;`
    let mut num = rng.next_range(60, 120) as f32 * 0.01;
    if num > 1.0 {
        num = 1.0;
    }
    // `player.skinColor.R/G/B = (byte)((float)Main.rand.Next(...) * num);`
    draft.skin_color[0] = (rng.next_range(240, 255) as f32 * num) as u8;
    draft.skin_color[1] = (rng.next_range(110, 140) as f32 * num) as u8;
    draft.skin_color[2] = (rng.next_range(75, 110) as f32 * num) as u8;

    // The five `ScaledHslToRgb(GetRandomColorVector())` colours (`:1587-1591`).
    draft.hair_color = hsl_to_rgb_scaled(random_color_vector(rng));
    draft.shirt_color = hsl_to_rgb_scaled(random_color_vector(rng));
    draft.undershirt_color = hsl_to_rgb_scaled(random_color_vector(rng));
    draft.pants_color = hsl_to_rgb_scaled(random_color_vector(rng));
    draft.shoe_color = hsl_to_rgb_scaled(random_color_vector(rng));

    // `player.skinVariant = this._validClothStyles[Main.rand.Next(_validClothStyles.Length)];`
    draft.skin_variant =
        VALID_CLOTH_STYLES[rng.next_max(VALID_CLOTH_STYLES.len() as i32) as usize];

    // `player.voiceVariant = (player.Male ? 1 : 2); if (Main.rand.Next(2) == 0)
    // voiceVariant = 3;` (`:1593-1597`) — the draw lands the field now (W4-e10).
    draft.voice_variant = if is_male(draft.skin_variant) { 1 } else { 2 };
    if rng.next_max(2) == 0 {
        draft.voice_variant = 3;
    }

    // `switch (player.hair + 1)`: the hair forces the gender (`:1598-1674`),
    // and the `Male` setter remaps `skinVariant` to the other variant.
    let male = !FEMALE_HAIR_CASES.contains(&(draft.hair + 1));
    set_male(&mut draft.skin_variant, male);
}

/// W4-e10 — `Click_RandomizePlayer`'s tail (`:1675-1678`): the armor reset is
/// the no-item-icon deviation, then `Click_CharClothStyle`'s
/// `UpdateSelectedGender` (`:1317`) runs — the gender auto-switch + the voice
/// preview request. Returns whether a preview should play (always true, the
/// `update_selected_gender` contract); the caller drains it through the audio
/// seam. Kept separate from [`randomize_player`] so the pure draw-order
/// witness stays stream-only.
pub fn randomize_player_voice_tail(state: &mut CreationState) -> bool {
    update_selected_gender(&mut state.draft, &mut state.old_male_for_voice)
}

/// `GetHexColor` (`:1786-1802`): a `#`-prefixed (or bare) `≤6`-digit hex string
/// to the scaled-HSL triple — `RgbToScaledHsl(new Color(r, g, b))`. `None` when
/// the string is empty, longer than six characters, or not all hex digits
/// (`uint.TryParse(NumberStyles.HexNumber)`). `HexNumber` allows leading and
/// trailing whitespace, but the C# length test runs on the untrimmed string
/// (`:1792`), so a 7-character value with a pad is still rejected. .NET's
/// `AllowLeadingWhite`/`AllowTrailingWhite` skip only ASCII white
/// (`'\t'..'\r'` and `' '`), never Unicode spaces, so the trim is ASCII-only.
pub fn parse_hex_color(hex: &str) -> Option<[f32; 3]> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() > 6 {
        return None;
    }
    let hex = hex.trim_matches(|c: char| matches!(c, ' ' | '\t'..='\r'));
    if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(rgb_to_hsl_scaled([
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        255,
    ]))
}

/// `Click_PasteHex` (`:1364-1375`): a clipboard hex colour lands on the
/// active category through `ApplyPendingColor`'s `_selectedPicker` switch, and
/// the parsed vector becomes `_currentColorHSL` (`:1371`). Returns that raw
/// vector when the clipboard held a parseable colour.
pub fn paste_hex(
    draft: &mut NewPlayerDraft,
    category: usize,
    clipboard: &str,
) -> Option<[f32; 3]> {
    let hsl = parse_hex_color(clipboard)?;
    draft.set_color_of(category, hsl_to_rgb_scaled(hsl));
    Some(hsl)
}

/// The template's colour keys, in `Click_PastePlayerTemplate`'s order
/// (`:1498-1525`) and `GetPlayerTemplateValues`' spellings (`:1391-1418`),
/// mapped to the [`NewPlayerDraft::set_color_of`] category. The C# lower-cases
/// every pasted key (`:1458-1462`), so [`apply_player_template`] looks them up
/// lower-cased.
const TEMPLATE_COLOR_KEYS: [(&str, usize); 7] = [
    ("hairColor", 3),
    ("eyeColor", 4),
    ("skinColor", 5),
    ("shirtColor", 6),
    ("underShirtColor", 7),
    ("pantsColor", 8),
    ("shoeColor", 9),
];

/// `GetPlayerTemplateValues` (`:1377-1427`): the JSON the Copy-template button
/// copies. The source key order, `version`, `hairStyle`, `clothingStyle`,
/// `voiceStyle`, `voicePitch` and the seven `GetHexText` colours are kept;
/// `PlayerInput.PrettyPrintProfiles` (`PlayerInput.cs:2016-2035`) is a no-op for
/// this flat object (it only rewrites nested-object/array indentation), and
/// `Formatting.Indented` is [`serde_json::to_string_pretty`]. W4-e10: the
/// voice pair rides the draft's live fields (`:1389-1390`). A08-0289:
/// `TypeNameHandling.All` (`:1421`) makes Newtonsoft emit the dictionary's
/// `$type` as the first property ahead of `version`; `preserve_order` keeps
/// the insertion order.
pub fn player_template(draft: &NewPlayerDraft) -> String {
    let mut map = serde_json::Map::new();
    map.insert(
        "$type".into(),
        json!("System.Collections.Generic.Dictionary`2[[System.String, mscorlib],[System.Object, mscorlib]], mscorlib"),
    );
    map.insert("version".into(), json!(1));
    map.insert("hairStyle".into(), json!(draft.hair));
    map.insert("clothingStyle".into(), json!(draft.skin_variant));
    map.insert("voiceStyle".into(), json!(draft.voice_variant));
    // `voicePitch` is a C# `float` (`Player.cs:1332`): Newtonsoft writes its
    // shortest round-trip f32 text (`0.3`, `0.0`), not `json!(f32)`'s
    // f64-widened `0.30000001192092896` (c1155). Rust's Debug form is the
    // shortest f32 round-trip text and keeps the `.0` on whole values, so the
    // paste's float-only `voicePitch` gate still accepts it.
    let pitch = format!("{:?}", draft.voice_pitch_offset);
    let pitch_value = serde_json::from_str::<serde_json::Value>(&pitch)
        .unwrap_or_else(|_| json!(draft.voice_pitch_offset));
    map.insert("voicePitch".into(), pitch_value);
    for (key, id) in TEMPLATE_COLOR_KEYS {
        let hex = hex_text(draft.color_of(id).unwrap_or([255; 4]));
        map.insert(key.into(), json!(hex));
    }
    // `Formatting.Indented` on Windows (`StringWriter.NewLine` = CRLF):
    // Newtonsoft's pretty output ends each line with `\r\n`.
    serde_json::to_string_pretty(&serde_json::Value::Object(map))
        .unwrap_or_default()
        .replace('\n', "\r\n")
}

/// The `(int)(long)value2` reads of `Click_PastePlayerTemplate` (`:1469`,
/// `:1478`, `:1486`, plus `(long)value2` at `:1465`): only a JSON integer
/// unboxes to `long` (a float, string or bool throws `InvalidCastException`
/// and aborts the paste).
fn template_int(v: &serde_json::Value) -> Option<i32> {
    v.as_i64().map(|n| n as i32)
}

/// Marker prefix [`normalize_newtonsoft_json`] writes for Json.NET's bare
/// `NaN` / `Infinity` / `-Infinity` float literals (A08-0290).
const NEWTONSOFT_FLOAT_PREFIX: &str = "$nwfloat:";

/// Newtonsoft's `JsonConvert.DeserializeObject<Dictionary<string, object>>`
/// (`UICharacterCreation.cs:1453`) runs with `JsonTextReader` defaults, which
/// accept `//` and `/* */` comments, single-quoted strings/keys, unquoted
/// property names, trailing commas and the bare `NaN`/`Infinity`/`-Infinity`
/// float literals; `serde_json` rejects all of them. This pre-normaliser
/// rewrites those constructs (outside strings) so a hand-edited clipboard
/// template parses like the C#.
fn normalize_newtonsoft_json(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && i + 1 < chars.len() {
            if chars[i + 1] == '/' {
                i += 2;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            if chars[i + 1] == '*' {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(chars.len());
                continue;
            }
        }
        if c == '\'' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let d = chars[i];
                if d == '\\' && i + 1 < chars.len() {
                    let e = chars[i + 1];
                    if e == '\'' {
                        out.push('\'');
                    } else if e == '"' {
                        out.push_str("\\\"");
                    } else {
                        out.push('\\');
                        out.push(e);
                    }
                    i += 2;
                    continue;
                }
                if d == '\'' {
                    out.push('"');
                    i += 1;
                    break;
                }
                if d == '"' {
                    out.push_str("\\\"");
                } else {
                    out.push(d);
                }
                i += 1;
            }
            continue;
        }
        if c == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let d = chars[i];
                out.push(d);
                i += 1;
                if d == '\\' && i < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                } else if d == '"' {
                    break;
                }
            }
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let is_key = j < chars.len()
                && chars[j] == ':'
                && !matches!(word.as_str(), "true" | "false" | "null");
            if is_key {
                out.push('"');
                out.push_str(&word);
                out.push('"');
            } else if matches!(word.as_str(), "NaN" | "Infinity") {
                // A08-0290 / `UICharacterCreation.cs:1453`: Json.NET's
                // `JsonTextReader` (`FloatParseHandling.Double`) accepts the bare
                // literals `NaN`, `Infinity` and `-Infinity`; `serde_json`
                // rejects them. A marker string keeps the parse alive; only the
                // `voicePitch` `(float)(double)` read accepts it (every other
                // field's `(long)`/`(string)` unbox throws in C# — the marker
                // fails the same Rust type gates, the `-` sign is folded in).
                let negative = out.ends_with('-');
                if negative {
                    out.pop();
                }
                let literal = match (negative, word.as_str()) {
                    (true, "Infinity") => Some("-Infinity"),
                    (false, "NaN") => Some("NaN"),
                    (false, "Infinity") => Some("Infinity"),
                    _ => None,
                };
                match literal {
                    Some(lit) => {
                        out.push('"');
                        out.push_str(NEWTONSOFT_FLOAT_PREFIX);
                        out.push_str(lit);
                        out.push('"');
                    }
                    None => {
                        if negative {
                            out.push('-');
                        }
                        out.push_str(&word);
                    }
                }
            } else {
                out.push_str(&word);
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `Click_PastePlayerTemplate` (`:1435-1532`): parse a clipboard template and
/// land its fields on the draft. The C# takes the substring from the first `{`
/// to the last `}` (so surrounding prose is tolerated), lower-cases every key
/// for case-insensitive lookup, and validates each value against the screen's
/// tables before writing. Returns whether the paste ran to completion; a
/// malformed JSON object or a value whose `(long)`/`(double)`/`(string)` unbox
/// throws returns `false` after the earlier fields stay applied, mirroring the
/// source's `catch` (`:1529-1531`) that skips `Click_CharClothStyle`.
/// W4-e10 lands the voice pair (`:1484-1497` — `voiceStyle` validated against
/// `_validVoiceStyles`, `voicePitch` written raw).
pub fn apply_player_template(
    draft: &mut NewPlayerDraft,
    hair_picked: &mut bool,
    clipboard: &str,
) -> bool {
    // `int num = value.IndexOf("{"); if (num == -1) return;`
    let Some(start) = clipboard.find('{') else {
        return false;
    };
    let value = &clipboard[start..];
    // `int num2 = value.LastIndexOf("}"); if (num2 == -1) return;`
    let Some(end) = value.rfind('}') else {
        return false;
    };
    // `JsonConvert.DeserializeObject<Dictionary<string, object>>(...)`; a parse
    // failure is swallowed by the source's `catch` (`:1529-1531`).
    let lenient = normalize_newtonsoft_json(&value[..=end]);
    let Ok(serde_json::Value::Object(root)) =
        serde_json::from_str::<serde_json::Value>(&lenient)
    else {
        return false;
    };
    // `dictionary2[item.Key.ToLower()] = item.Value` (`:1458-1462`).
    let mut fields: HashMap<String, &serde_json::Value> = HashMap::new();
    for (k, v) in &root {
        fields.insert(k.to_lowercase(), v);
    }
    // `if (dictionary2.TryGetValue("version", out value2)) _ = (long)value2;`
    if fields.get("version").is_some_and(|v| template_int(v).is_none()) {
        return false;
    }
    // Every field below is a hard unbox in the C#: a present value of the
    // wrong JSON type throws, aborting the rest of the paste (`:1463-1525`).
    if let Some(v) = fields.get("hairstyle") {
        let Some(h) = template_int(v) else { return false };
        if HAIRSTYLES.contains(&h) {
            draft.hair = h;
            *hair_picked = true; // `_lastSelectedHairstyle = num3`
        }
    }
    if let Some(v) = fields.get("clothingstyle") {
        let Some(c) = template_int(v) else { return false };
        if VALID_CLOTH_STYLES.contains(&c) {
            draft.skin_variant = c;
        }
    }
    // `voiceStyle` (`:1484-1491`): validated against `_validVoiceStyles`.
    if let Some(v) = fields.get("voicestyle") {
        let Some(v) = template_int(v) else { return false };
        if VALID_VOICE_STYLES.contains(&v) {
            draft.voice_variant = v;
        }
    }
    // `voicePitch` (`:1492-1497`): `(float)(double)value2` — written raw, no
    // clamp (`_pitchAmount` tracks it, `:1496`). A JSON integer is a boxed
    // `long` and the `(double)` cast throws, so only a JSON float lands.
    // A08-0290: the bare `NaN`/`Infinity`/`-Infinity` literals Json.NET's
    // reader accepts arrive as the normaliser's marker string.
    if let Some(v) = fields.get("voicepitch") {
        let special = v
            .as_str()
            .and_then(|s| s.strip_prefix(NEWTONSOFT_FLOAT_PREFIX));
        let p = match special {
            Some("NaN") => f64::NAN,
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            Some(_) => return false,
            None => {
                if !v.is_f64() {
                    return false;
                }
                let Some(p) = v.as_f64() else { return false };
                p
            }
        };
        draft.voice_pitch_offset = p as f32;
    }
    for (key, id) in TEMPLATE_COLOR_KEYS {
        let Some(v) = fields.get(&key.to_lowercase()) else {
            continue;
        };
        let Some(hex) = v.as_str() else { return false };
        // A08-0290: a bare non-finite literal is a boxed `double` in C#, so
        // the `(string)` unbox throws and aborts the paste (not a hex skip).
        if hex.starts_with(NEWTONSOFT_FLOAT_PREFIX) {
            return false;
        }
        if let Some(hsl) = parse_hex_color(hex) {
            draft.set_color_of(id, hsl_to_rgb_scaled(hsl));
        }
    }
    true
}

// --- The census-only 888 sites (W4-g22 DOC-SWEEP) ---------------------------------

/// The armor row's seven `EquipArmor*` handlers (`UICharacterCreation.cs:531-
/// 614`) each play 12 before the assignment (`:533`/`:539`/`:550`/`:561`/
/// `:572`/`:583`/`:600`). The screen keeps `_maleArmor`/`_femaleArmor` on
/// [`CreationState`] and `UpdatePreviewItems` (`:638-648`) writes the live
/// gender's trio into the preview. `(head, body, leg)` per gender; the
/// Formal/Swimming pairs differ per gender, the other five share one
/// assignment (`_femaleArmor = (_maleArmor = ...)`). The Swimming female
/// also carries `Accessory1Item = 208` (`:612`) — see
/// [`armor_assignment_accessory`].
///
/// MENU-FINAL census correction: `button` here is the HANDLER census order
/// (0 None, 1 Gold, 2 Silver, 3 Funeral, 4 Hallowed, 5 Formal, 6 Swimming),
/// NOT the layout order. Only FIVE handlers are subscribed in 1.4.5.8
/// (`:355/:362/:369/:376/:383`): the layout's `armor_buttons`
/// `[HAlign 0/.5/.25/.75/1]` map to `[None, Hallowed, Silver, Formal,
/// Swimming]` = census ids `[0, 4, 2, 5, 6]`; `EquipArmorGold` (`:537`) and
/// `EquipArmorFuneral` (`:559`) are declared but never subscribed — dead
/// handlers, kept in the census for completeness.
pub fn armor_assignment(button: usize, male: bool) -> (i32, i32, i32) {
    match button {
        0 => (0, 0, 0),                                  // None (`:534`)
        1 => (92, 83, 79),                               // Gold (`:542-544`)
        2 => (91, 82, 78),                               // Silver (`:553-555`)
        3 => (4704, 4705, 4706),                         // Funeral (`:564-566`)
        4 => (5660, 551, 552),                           // Hallowed (`:575-577`)
        5 if male => (239, 240, 241),                    // Formal (`:586-588`)
        5 => (3478, 3479, 0),                            // Formal female (`:592-594`)
        6 if male => (237, 3785, 5649),                  // Swimming (`:603-605`)
        6 => (237, 5646, 5647),                          // Swimming female (`:609-611`)
        _ => (0, 0, 0),
    }
}

/// The Swimming female's `Accessory1Item = 208` (`:612`) — the only
/// accessory any `EquipArmor*` assigns (the flipper). Every other
/// handler/gender leaves the accessory slots at 0. The C# field is never read
/// either: `UpdatePreviewItems` writes only `armor[0..2]` (`:638-648`).
#[allow(dead_code)] // no reader in the C# either (`UpdatePreviewItems`, `:638-648`)
pub fn armor_assignment_accessory(button: usize, male: bool) -> i32 {
    if button == 6 && !male { 208 } else { 0 }
}

/// MENU-FINAL — the five LIVE armor buttons' handler ids, in the layout's
/// `armor_buttons` order (`[HAlign 0/.5/.25/.75/1]`, `:348-384`): None,
/// Hallowed, Silver, Formal, Swimming. Gold/Funeral are dead handlers.
pub const ARMOR_LAYOUT_HANDLERS: [usize; 5] = [0, 4, 2, 5, 6];

/// The armor row's cue — every `EquipArmor*` plays 12 (`:533-600`); the
/// runtime path is `Click::Armor` → [`click_cue`], and this helper keeps the
/// seven-handler census answer for the cue test.
#[allow(dead_code)] // census helper; the runtime cue table answers Click::Armor
pub fn armor_click_cue(_button: usize) -> u32 {
    12
}

/// `Click_VoicePitch` (`:1064-1068`) plays 12 and nothing else — the pitch
/// slider's drag chrome is the documented no-audio deviation, but the
/// CLICK cue is its own site. Census-only (the voice state is unported).
#[allow(dead_code)] // census-only - the voice state is unported
pub fn voice_pitch_click_cue() -> u32 {
    12
}

/// `HandleBackButtonUsage` (`:2391-2405`): the gamepad Back on a non-Info
/// category plays 12 and re-selects CharInfo; on CharInfo it falls through
/// to `GoBack` (11, `:1237`). Returns the cue id. Census-only — the gamepad
/// snap points are out of scope (§J.3); the port's Escape/Back rides the
/// mouse `Click_GoBack` path instead.
#[allow(dead_code)] // census-only - the gamepad snap points are out of scope
pub fn back_button_usage_cue(category: usize) -> u32 {
    if category != 0 {
        12 // `:2395`
    } else {
        11 // `GoBack` (`:1237`)
    }
}

// --- Clicks ---------------------------------------------------------------------

/// `UICharacterCreation.MAX_NAME_LENGTH` (`:142`) — the naming keyboard's cap
/// (`UIVirtualKeyboard.cs:159`'s default `maxLength = 20`).
pub const MAX_NAME_LENGTH: usize = 20;

/// What a click does — the `OnLeftMouseDown` subscriptions of `:735-768`,
/// `:832`, `:863`, `:889-938`, `:1187`, `:1200`, `:295-301`, `:332`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// A category button (`CreateColorPicker`/`CreatePickerWithoutClick` +
    /// the three `Click_*` re-appends).
    Category(usize),
    /// A difficulty row (`UIDifficultyButton.LeftMouseDown`,
    /// `UIDifficultyButton.cs:67-71`).
    Difficulty(u8),
    /// A hair button (`UIHairStyleButton.LeftMouseDown`,
    /// `UIHairStyleButton.cs:66-70`).
    Hair(i32),
    /// A cloth-style button (`Click_CharClothStyle` -> `skinVariant`,
    /// `:1304-1318`).
    ClothStyle(i32),
    /// The name plate (`Click_Naming`, `:1681-1687`).
    Name,
    /// The Create panel (`Click_NamingAndCreating`, `:1689-1703`).
    Create,
    /// The Back panel (`Click_GoBack` -> `GoBack`, `:1232-1249`).
    Back,
    /// The HSL menu's Copy button (`Click_CopyHex`, `:1358-1362`).
    CopyHex,
    /// The HSL menu's Paste button (`Click_PasteHex`, `:1364-1375`).
    PasteHex,
    /// The HSL menu's Randomize button (`Click_RandomizeSingleColor`,
    /// `:1804-1812`).
    RandomizeColor,
    /// The cloth menu's Copy-template button
    /// (`Click_CopyPlayerTemplate`, `:1429-1433`).
    CopyTemplate,
    /// The cloth menu's Paste-template button
    /// (`Click_PastePlayerTemplate`, `:1435-1532`).
    PasteTemplate,
    /// The cloth menu's Randomize button (`Click_RandomizePlayer`,
    /// `:1567-1679`).
    RandomizePlayer,
    /// W4-e10 — the voice prev button (`Click_VoiceCycleBack`, `:1551-1555`):
    /// `CycleVoiceStyle(-1)` + the preview.
    VoicePrev,
    /// W4-e10 — the voice next button (`Click_VoiceCycleForward`,
    /// `:1557-1561`): `CycleVoiceStyle(+1)` + the preview.
    VoiceNext,
    /// W4-e10 — the voice play button (`Click_VoicePlay`, `:1534-1537`): the
    /// preview alone.
    VoicePlay,
    /// One of the five preview-armour buttons (`EquipArmorNone/Hallowed/
    /// Silver/Formal/Swimming`, `UICharacterCreation.cs:531-614`), indexed by
    /// the layout's `armor_buttons` order (`[HAlign 0/.5/.25/.75/1]`,
    /// `:348-384`).
    Armor(usize),
    None,
}

/// W4-g22 DOC-SWEEP - the per-site click cue of the creator's `Click_*`
/// handlers (the 888 inline-cue census, `UICharacterCreation.cs`). Every
/// handler plays its own `SoundEngine.PlaySound` BEFORE its state write;
/// `None` means the port has no live control for the site (the voice-pitch
/// click `:1066` is dead because its `UIColoredSlider` element is 0 px tall,
/// and the gamepad `HandleBackButtonUsage` `:2395` is out of scope). The App
/// plays the answer through `chest::play_menu_sound` (10/11/12 →
/// Menu_Open/Menu_Close/Menu_Tick).
pub fn click_cue(click: Click) -> Option<u32> {
    Some(match click {
        // `Click_ColorPicker` (`:1266`), `Click_ClothStyles` (`:1279`),
        // `Click_HairStyles` (`:1288`), `Click_CharInfo` (`:1297`) — all
        // four category handlers play 12.
        Click::Category(_) => 12,
        // `Click_CharClothStyle` (`:1315`) — the variant pick plays 12
        // (the armor-guard re-entry through `EquipArmorNone` `:1308`
        // plays the same 12, `:533`).
        Click::ClothStyle(_) => 12,
        // `Click_Naming` (`:1683`) and `Click_NamingAndCreating` (`:1691`)
        // play 10 BEFORE the keyboard opens / the character finishes.
        Click::Name | Click::Create => 10,
        // `GoBack` (`:1239`) plays 11 before the dirty check parks the
        // mode-40 confirm or the char select reopens.
        Click::Back => 11,
        // `Click_CopyHex` (`:1360`) / `Click_PasteHex` (`:1366`) play 12
        // before the clipboard read/write (a failed paste still played).
        Click::CopyHex | Click::PasteHex => 12,
        // `Click_CopyPlayerTemplate` (`:1431`) / `Click_PastePlayerTemplate`
        // (`:1437`) play 12 before the clipboard read/write.
        Click::CopyTemplate | Click::PasteTemplate => 12,
        // `Click_RandomizePlayer` (`:1569`) and `Click_RandomizeSingleColor`
        // (`:1806`) play 12 before the `Main.rand` rolls.
        Click::RandomizePlayer | Click::RandomizeColor => 12,
        // `UIDifficultyButton.LeftMouseDown` (`UIDifficultyButton.cs:84`)
        // plays 12 after the difficulty write — the row is a button of its
        // own, not a `Click_*` handler.
        Click::Difficulty(_) => 12,
        // `UIHairStyleButton.LeftMouseDown` (`UIHairStyleButton.cs:82`)
        // plays 12 after the hair write.
        Click::Hair(_) => 12,
        // Every `EquipArmor*` handler plays 12 before its assignment
        // (`UICharacterCreation.cs:533-600`).
        Click::Armor(_) => 12,
        _ => return None,
    })
}

/// The hover-sounding element under the pointer — the census of the four
/// DrawSelf-latched buttons (`UIDifficultyButton.cs:49-60`,
/// `UIHairStyleButton.cs:43-54`, `UIClothStyleButton.cs:67-78` — each plays
/// 12 once on the hover edge, re-arming on exit; the hair buttons also inherit
/// `UIImageButton.MouseOver`'s 12, so they tick twice — see
/// [`hover_tick_count`]) plus the two
/// `FadedMouseOver` panels (Back/Create, `:1251-1256` — sound on every
/// `MouseOver` event, which the framework fires on the enter edge only,
/// `UIElement.cs:510-520`) and the ten `UIColoredImageButton.MouseOver`
/// category buttons (`UIColoredImageButton.cs:95`). The ids are stable per
/// element so the App's edge latch (`front_hover_hit`) fires once per
/// enter; `None` over anything silent (the plates' name button latches too
/// — `UICharacterNameButton.cs:69` — id 400, clear of the 20..232 hair range).
pub fn hover_element(l: &Layout, category: usize, mouse: Vec2) -> Option<u32> {
    hover_element_scrolled(l, category, mouse, 0.0)
}

/// A08-0291 — silent child targets inside two `UIColoredImageButton`s: the
/// Clothing category's centered 26x34 `UIImageFramed` layer stack
/// (`UICharacterCreation.cs:751-761`) and the Voice play button's corner
/// `UIText` number (`:492-503`). `UIElement.GetElementAt` (`UIElement.cs:
/// 327-338`) returns the child first, so entering the child or crossing
/// child↔button re-fires the parent's `MouseOver` 12 (`UIColoredImageButton.cs:
/// 99-104`; `UIElement.MouseOver` bubbles to `Parent.MouseOver`,
/// `UIElement.cs:516-527`), and C0971 makes these ids tick 1 via
/// [`hover_tick_count`].
pub const HOVER_CLOTHING_CHILD: u32 = 360;
pub const HOVER_VOICE_NUMBER_CHILD: u32 = 361;

/// A08-0291 — the Clothing category's centered 26x34 `ColorCharacter` child
/// rect (`UICharacterCreation.cs:749-761`; `UIImageFramed` sizes itself from
/// the 26x238 / 7 frame).
fn clothing_child_rect(button: [f32; 4]) -> [f32; 4] {
    [
        button[0] + (button[2] - 26.0) * 0.5,
        button[1] + (button[3] - 34.0) * 0.5,
        26.0,
        34.0,
    ]
}

/// [`hover_element`] at the live `UIScrollbar.ViewPosition` — the hair grid's
/// rects ride `-scroll` (`UIScrollbar.cs:93`, `UIList.cs:181`), so the hover
/// target and the painted row stay one rect once the list scrolls. The App's
/// hover probe should pass `CreationState.hair_scroll`.
pub fn hover_element_scrolled(
    l: &Layout,
    category: usize,
    mouse: Vec2,
    hair_scroll: f32,
) -> Option<u32> {
    hover_element_scrolled_with_voice(l, category, mouse, hair_scroll, None)
}

/// [`hover_element_scrolled`] plus the Voice play button's measured corner
/// number child rect ([`voice_number_rect`], A08-0291); `None` when no text
/// metrics are available (fontless/test callers fall back to the button rect).
pub fn hover_element_scrolled_with_voice(
    l: &Layout,
    category: usize,
    mouse: Vec2,
    hair_scroll: f32,
    voice_number: Option<[f32; 4]>,
) -> Option<u32> {
    for id in CATEGORY_IDS {
        if in_rect(mouse, l.categories[id]) {
            if id == 1 && in_rect(mouse, clothing_child_rect(l.categories[1])) {
                return Some(HOVER_CLOTHING_CHILD);
            }
            return Some(id as u32); // `UIColoredImageButton.cs:95`
        }
    }
    if in_rect(mouse, l.back) {
        return Some(10); // `FadedMouseOver` (`:1251-1256`)
    }
    if in_rect(mouse, l.create) {
        return Some(11); // `FadedMouseOver` (`:1251-1256`)
    }
    match middle_for(category) {
        // `UIElement.GetElementAt` (`UIElement.cs:330-347`) only descends into
        // a child that itself `ContainsPoint`s: the menu children are gated by
        // the middle container's own rect (c22139).
        _ if !in_rect(mouse, l.middle) => {}
        MiddleMenu::Info => {
            if in_rect(mouse, l.info_name) {
                return Some(400); // `UICharacterNameButton.cs:69`
            }
            for (k, _) in DIFFICULTY_IDS.iter().enumerate() {
                if in_rect(mouse, l.difficulty_buttons[k]) {
                    return Some(12 + k as u32); // `UIDifficultyButton.cs:53`
                }
            }
        }
        MiddleMenu::Hairstyles => {
            // `UIElement.GetElementAt` gates the descent on the list's
            // `_dimensions` (`:324-356`; `UIList.cs:54-61`) — the outer rect,
            // the same gate the click path uses (`:3303`, K4-2). The inner
            // padding rect is the DRAW scissor (`GetClippingRectangle`, `:254`)
            // and must not bound the hover latch.
            if in_rect(mouse, l.hair_list) {
                for (i, _) in HAIRSTYLES.iter().enumerate() {
                    if in_rect(mouse, hair_button_scrolled(l, hair_scroll, i)) {
                        return Some(20 + i as u32); // `UIHairStyleButton.cs:47`
                    }
                }
            }
        }
        MiddleMenu::ClothStyles => {
            for (i, _) in VALID_CLOTH_STYLES.iter().enumerate() {
                if in_rect(mouse, l.cloth_buttons[i]) {
                    return Some(300 + i as u32); // `UIClothStyleButton.cs:71`
                }
            }
            // The template Copy/Paste/Randomize trio are
            // `UIColoredImageButton`s too (`:406-430`).
            for (k, _) in l.template_buttons.iter().enumerate() {
                if in_rect(mouse, l.template_buttons[k]) {
                    return Some(320 + k as u32); // `UIColoredImageButton.cs:95`
                }
            }
            // The five preview-armour `UIColoredImageButton`s (`:348-390`):
            // `MouseOver` ticks 12 (`UIColoredImageButton.cs:95`). The
            // template row container is appended after the armor row
            // (`:396-405`), so `GetElementAt` (`UIElement.cs:330-347`) returns
            // it for its whole rect and shields armor buttons 1..3's lower
            // 5 px (A08-0113).
            if !in_rect(mouse, l.template_row) {
                for (k, _) in l.armor_buttons.iter().enumerate() {
                    if in_rect(mouse, l.armor_buttons[k]) {
                        return Some(340 + k as u32);
                    }
                }
            }
            // The voice row: prev/next are `UIImageButton`s (`:452-473`) and
            // play is a `UIColoredImageButton` (`:474-504`); all tick 12 on
            // `MouseOver` (`UIImageButton.cs:61`, `UIColoredImageButton.cs:95`).
            // `UIElement.GetElementAt` walks children from the end
            // (`UIElement.cs:327-338`), so the last-appended play button owns
            // the overlaps — test it first (append order: prev, next, play).
            if in_rect(mouse, l.voice_button) {
                if let Some(child) = voice_number {
                    if in_rect(mouse, child) {
                        return Some(HOVER_VOICE_NUMBER_CHILD); // `:492-503`
                    }
                }
                return Some(352); // `UIColoredImageButton.cs:95`
            }
            if in_rect(mouse, l.voice_next) {
                return Some(351); // `UIImageButton.cs:61`
            }
            if in_rect(mouse, l.voice_prev) {
                return Some(350); // `UIImageButton.cs:61`
            }
        }
        MiddleMenu::Hsl { .. } => {
            // The hex Copy/Paste/Randomize trio (`:1006-1031`).
            for (k, _) in l.hsl_buttons.iter().enumerate() {
                if in_rect(mouse, l.hsl_buttons[k]) {
                    return Some(330 + k as u32); // `UIColoredImageButton.cs:95`
                }
            }
        }
    }
    None
}

/// The number of `SoundEngine.PlaySound(12)` ticks the front-end hover-enter
/// edge must play for a [`hover_element`]/[`hover_element_scrolled`] id.
/// Every returned id sounds once (`FadedMouseOver` panels,
/// `UIImageButton.MouseOver`, `UIColoredImageButton.MouseOver`,
/// `UICharacterNameButton`), except the hair-grid buttons
/// (`UIHairStyleButton : UIImageButton`): `UIImageButton.MouseOver` plays 12
/// (`UIImageButton.cs:58-62`) and `UIHairStyleButton.DrawSelf` plays 12 again
/// on its `_hovered && !_soundedHover` latch (`UIHairStyleButton.cs:43-49`),
/// so a hair button ticks TWICE on the enter frame. The App's edge latch
/// (`front_hover_tick`, `app/loop.rs`) plays this count for `hit - 1000` (the
/// CharCreation id base); the name plate's id 400 sits outside 20..233 so the
/// range check never miscounts it. C0971: the child targets
/// ([`HOVER_CLOTHING_CHILD`]/[`HOVER_VOICE_NUMBER_CHILD`]) tick 1 too —
/// `UIElement.MouseOver` bubbles to `Parent.MouseOver` (`UIElement.cs:516-527`),
/// so the parent `UIColoredImageButton.MouseOver` (`UIColoredImageButton.cs:
/// 99-104`) raises its single `PlaySound(12)` on every target change.
pub fn hover_tick_count(id: u32) -> u32 {
    if (20..20 + HAIRSTYLES.len() as u32).contains(&id) {
        2
    } else {
        1
    }
}

/// The click table over the live geometry: the categories bar (always), the
/// Back/Create pair (always), and the active middle menu's own controls —
/// the name plate + difficulty column (Info), the hair grid (Hairstyles), the
/// cloth-style buttons + the template Copy/Paste/Randomize row (ClothStyles),
/// and the hex Copy/Paste + Randomize row (the HSL menu). The HSL rows drag
/// through [`hsl_sliders_update`] (the draw pass). The six Copy/Paste/Randomize
/// buttons map to their `Click_*` handlers (`:1358-1375`, `:1429-1532`,
/// `:1567-1679`, `:1804-1812`); the clipboard itself lives in
/// [`super::clipboard`] and the pure transforms in [`paste_hex`] /
/// [`player_template`] / [`apply_player_template`] / [`randomize_player`].
pub fn click_at(l: &Layout, category: usize, mouse: Vec2) -> Click {
    click_at_scrolled(l, category, mouse, 0.0)
}

/// [`click_at`] at the live `UIScrollbar.ViewPosition` — the hair grid's
/// buttons ride `-scroll` (`UIScrollbar.cs:93`, `UIList.cs:181`). The App's
/// click handler should pass `CreationState.hair_scroll` so the clicked row is
/// the painted row.
pub fn click_at_scrolled(
    l: &Layout,
    category: usize,
    mouse: Vec2,
    hair_scroll: f32,
) -> Click {
    // The categories bar (`MakeCategoriesBar`, `:732-801`).
    for id in CATEGORY_IDS {
        if in_rect(mouse, l.categories[id]) {
            return Click::Category(id);
        }
    }
    // The always-present pair (`:1202-1230`).
    if in_rect(mouse, l.back) {
        return Click::Back;
    }
    if in_rect(mouse, l.create) {
        return Click::Create;
    }
    match middle_for(category) {
        // c22139: the middle container gates its menu children just like the
        // hover path (`UIElement.GetElementAt`, `UIElement.cs:330-347`).
        _ if !in_rect(mouse, l.middle) => {}
        MiddleMenu::Info => {
            if in_rect(mouse, l.info_name) {
                return Click::Name; // `Click_Naming` (`:866`)
            }
            for (k, id) in DIFFICULTY_IDS.iter().enumerate() {
                if in_rect(mouse, l.difficulty_buttons[k]) {
                    return Click::Difficulty(*id); // `UIDifficultyButton.cs:67-71`
                }
            }
        }
        MiddleMenu::Hairstyles => {
            // `UIElement.GetElementAt` (`UIElement.cs:324-352`) only descends
            // into a child whose `ContainsPoint` is true, and the hair buttons
            // live under the `UIList` whose own rect is the gate
            // (`UIList.cs:54-61`): a press outside the list (below the visible
            // rows, or above them after scrolling) never reaches the buttons.
            // The draw scissor uses the list's inner rect (K4-2); the hit test
            // is the list's dimensions, matching `_dimensions` in
            // `UIElement.ContainsPoint` (`:354-357`).
            if in_rect(mouse, l.hair_list) {
                for (i, hair) in HAIRSTYLES.iter().enumerate() {
                    if in_rect(mouse, hair_button_scrolled(l, hair_scroll, i)) {
                        return Click::Hair(*hair); // `UIHairStyleButton.cs:66-70`
                    }
                }
            }
        }
        MiddleMenu::ClothStyles => {
            for (i, style) in VALID_CLOTH_STYLES.iter().enumerate() {
                if in_rect(mouse, l.cloth_buttons[i]) {
                    return Click::ClothStyle(*style); // `:1313-1317`
                }
            }
            // The five preview-armour buttons (`:348-390`): the template row
            // container's rect wins the lower 5 px (`UIElement.cs:330-347`,
            // A08-0113).
            if !in_rect(mouse, l.template_row) {
                for (k, _) in l.armor_buttons.iter().enumerate() {
                    if in_rect(mouse, l.armor_buttons[k]) {
                        return Click::Armor(k);
                    }
                }
            }
            // The template row (`:396-430`): Copy/Paste/Randomize.
            for (k, click) in [
                Click::CopyTemplate,
                Click::PasteTemplate,
                Click::RandomizePlayer,
            ]
            .into_iter()
            .enumerate()
            {
                if in_rect(mouse, l.template_buttons[k]) {
                    return click;
                }
            }
            // W4-e10 — the voice row (`:452-504`): prev/next cycle the
            // variant, the play button previews. The pitch `UIColoredSlider`
            // has no Height (`:505-517`), so its element rect is 0 px tall and
            // its `OnLeftMouseDown` can never fire; the bar below it only
            // drives the draw-side drag latches (`voice_pitch_update`).
            // `UIElement.GetElementAt` descends from the end of the child list
            // (`UIElement.cs:327-338`); play is appended last (`:504`), so it
            // wins both 13 px overlaps — reverse the append order here.
            if in_rect(mouse, l.voice_button) {
                return Click::VoicePlay; // `:504`
            }
            if in_rect(mouse, l.voice_next) {
                return Click::VoiceNext; // `:473`
            }
            if in_rect(mouse, l.voice_prev) {
                return Click::VoicePrev; // `:462`
            }
        }
        // The HSL menu's rows drag in the draw pass; the hex panel and the
        // slider *element* rects click nothing (the C# slider's click is its
        // drag latch; `Click_ColorPicker` is the category's own handler). The
        // Copy/Paste/Randomize buttons (`:1006-1032`) do click.
        MiddleMenu::Hsl { .. } => {
            for (k, click) in [
                Click::CopyHex,
                Click::PasteHex,
                Click::RandomizeColor,
            ]
            .into_iter()
            .enumerate()
            {
                if in_rect(mouse, l.hsl_buttons[k]) {
                    return click;
                }
            }
        }
    }
    Click::None
}

// --- Tooltips ---------------------------------------------------------------------

/// The hovered element, as `UICharacterCreation.Draw`'s tooltip chain reads
/// them (`:1901-2004`). The voice entries exist so the chain mirrors the
/// source; the port draws their chrome without audio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverTarget {
    Category(usize),
    CopyHex,
    PasteHex,
    RandomizeColor,
    CopyTemplate,
    PasteTemplate,
    RandomizePlayer,
    /// W4-e10 — the pitch slider's `UISliderBase.CurrentAimedSlider` read
    /// (`:1949-1952`).
    VoicePitch,
    /// W4-e10 — the prev/next `TexturePackButtons` (`:1953-1960`).
    VoicePrev,
    VoiceNext,
    VoicePlay,
    /// The five preview-armour buttons (`:1929-1947`), layout order.
    PreviewArmor(usize),
}

/// `UICharacterCreation.Draw`'s tooltip strings (`:1904-2004`), from the
/// `en-US` localization (`UI.CopyColorToClipboard` etc.).
pub fn tooltip_for(hovered: HoverTarget) -> Option<String> {
    Some(match hovered {
        HoverTarget::CopyHex => crate::lang::text("UI.CopyColorToClipboard"),       // `:1905-1908`
        HoverTarget::PasteHex => crate::lang::text("UI.PasteColorFromClipboard"),   // `:1909-1912`
        HoverTarget::RandomizeColor => crate::lang::text("UI.RandomizeColor"),      // `:1913-1916`
        HoverTarget::CopyTemplate => crate::lang::text("UI.CopyPlayerToClipboard"), // `:1917-1920`
        HoverTarget::PasteTemplate => crate::lang::text("UI.PastePlayerFromClipboard"), // `:1921-1924`
        HoverTarget::RandomizePlayer => crate::lang::text("UI.RandomizePlayer"),    // `:1925-1928`
        HoverTarget::VoicePitch => crate::lang::text("UI.PlayerCreateVoicePitch"),  // `:1949-1952`
        HoverTarget::VoicePrev => crate::lang::text("UI.PlayerCreateVoicePrev"),    // `:1953-1956`
        HoverTarget::VoiceNext => crate::lang::text("UI.PlayerCreateVoiceNext"),    // `:1957-1960`
        HoverTarget::VoicePlay => crate::lang::text("UI.PlayerCreateVoicePlay"),    // `:1961-1964`
        // The preview-armour row (`:1929-1947`).
        HoverTarget::PreviewArmor(0) => crate::lang::text("UI.PreviewArmorNone"),
        HoverTarget::PreviewArmor(1) => crate::lang::text("UI.PreviewArmorHallowed"),
        HoverTarget::PreviewArmor(2) => crate::lang::text("UI.PreviewArmorSilver"),
        HoverTarget::PreviewArmor(3) => crate::lang::text("UI.PreviewArmorFormal"),
        HoverTarget::PreviewArmor(4) => crate::lang::text("UI.PreviewArmorSwimming"),
        HoverTarget::PreviewArmor(_) => return None,
        // The categories (`:1965-2004`): `UI.PlayerCreateCategory*`.
        HoverTarget::Category(0) => crate::lang::text("UI.PlayerCreateCategoryInfo"),
        HoverTarget::Category(1) => crate::lang::text("UI.PlayerCreateCategoryBodyStyle"),
        HoverTarget::Category(2) => crate::lang::text("UI.PlayerCreateCategoryHairStyle"),
        HoverTarget::Category(3) => crate::lang::text("UI.PlayerCreateCategoryHairColor"),
        HoverTarget::Category(4) => crate::lang::text("UI.PlayerCreateCategoryEyeColor"),
        HoverTarget::Category(5) => crate::lang::text("UI.PlayerCreateCategorySkinColor"),
        HoverTarget::Category(6) => crate::lang::text("UI.PlayerCreateCategoryShirtColor"),
        HoverTarget::Category(7) => crate::lang::text("UI.PlayerCreateCategoryUndershirtColor"),
        HoverTarget::Category(8) => crate::lang::text("UI.PlayerCreateCategoryPantsColor"),
        HoverTarget::Category(9) => crate::lang::text("UI.PlayerCreateCategoryShoesColor"),
        HoverTarget::Category(_) => return None,
    })
}

// --- Draw --------------------------------------------------------------------------

/// The Mouse-font width of `text` at scale 1 — the `UIText` metric the name
/// plate and hex readouts centre with.
fn mouse_text_width(r: &SpriteRenderer, lookups: &assets::Lookups, text: &str) -> f32 {
    hud_text_width(r, lookups, text, 1.0)
}

/// `Utils.DrawBorderStringFourWay`'s four border passes at ±2 px
/// (`Utils.cs:2468-2475`) — the hover tooltip's ring
/// (`UICharacterCreation.cs:2017`), unlike `Utils.DrawBorderString`'s ±1.5.
const TOOLTIP_FOUR_WAY: [[f32; 2]; 4] = [
    [-2.0, 0.0],
    [2.0, 0.0],
    [0.0, -2.0],
    [0.0, 2.0],
];

/// The `Utils.DrawSplicedPanel` base the creation buttons share
/// (`UIClothStyleButton.cs:55-57`, `UIDifficultyButton.cs:56`,
/// `UICharacterNameButton.cs:52`): 10/10/10/10 slices of the sheet.
fn draw_spliced_base(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<tr_render::SheetRect>,
    rect: [f32; 4],
    tint: [f32; 4],
) {
    uistate::draw_spliced_panel(r, lookups, sheet, rect, 10.0, 10.0, 10.0, 10.0, tint);
}

/// `UIHairStyleButton.DrawSelf` (`UIHairStyleButton.cs:32-77`): the
/// `CategoryPanel` at the rect, tinted `Color * (hover ? 1 : 0.4)`
/// (`UIImageButton.cs:51`'s visibility pair), the selected border centred when
/// the hair matches, the hovered border over it, then the per-style head
/// (`DrawPlayerHead`, `:74` — see [`draw_hair_button_icon`]).
#[allow(clippy::too_many_arguments)]
fn draw_hair_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    selected: bool,
    hovered: bool,
    head_visible: bool,
    assets: &PlayerAssets,
    colors: &PreviewColors,
    hair_id: i32,
    hair_tex: Option<&BgTex>,
) {
    let base = if hovered { 1.0 } else { 0.4 };
    if let Some(sheet) = lookups.cc_panel {
        push_whole(r, lookups, &sheet, rect, [base, base, base, base]);
    }
    // The borders draw centred on the button's centre at the sheet's own size
    // (`:47-57`).
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let mut border = |sheet: Option<tr_render::SheetRect>| {
        if let Some(sheet) = sheet {
            let w = sheet.width as f32;
            let h = sheet.height as f32;
            let uv = lookups.hud_uv(Some(&sheet)).unwrap_or([0.0; 4]);
            r.push_ui_sprite([cx - w / 2.0, cy - h / 2.0], [w, h], uv, [1.0; 4]);
        }
    };
    if selected {
        border(lookups.cc_panel_highlight); // `:47-50`
    }
    if hovered {
        border(lookups.cc_panel_border); // `:52-55`
    }
    // `Main.PlayerRenderer.DrawPlayerHead` (`:59-61`): the per-style head
    // preview, drawn after the chrome like the source's `DrawSelf` tail. The
    // `_framesToSkip` early-return at `:65-69` leaves the chrome painted and
    // skips only the head.
    if head_visible {
        draw_hair_button_icon(r, assets, colors, rect, hair_id, hair_tex);
    }
}

/// The Back/Create style with its first-hover-out latch: the ctor's `*0.7`
/// background until the panel has been hovered once, then `FadedMouseOut`'s
/// `*0.8` restore (`UICharacterCreation.cs:1231-1235` vs `UIPanel.cs:20`).
fn fat_style_for_hover_latch(
    ever_hovered: &mut bool,
    hovered: bool,
) -> uistate::TextPanelStyle {
    if hovered {
        *ever_hovered = true;
    }
    if *ever_hovered {
        fat_button_style_after_hover_out()
    } else {
        fat_button_style()
    }
}

/// `UIHairStyleButton`'s `_framesToSkip` decrement (`:65-69`): button `i`
/// starts with `i` frames to skip, so it draws its head once the menu has run
/// `i + 1` frames — equivalently `content_frame > i`.
fn hair_head_visible(content_frame: u32, button_index: usize) -> bool {
    content_frame > button_index as u32
}

/// `UIText.TextOriginX = 0.5` in the wrapped description (`UIText.cs:84,154`):
/// the block's widest line centres inside the padded highlight (20 px each
/// side for the exempt cultures, 5 px for the rest, `:939`).
fn difficulty_description_x(l: &Layout, max_line_w: f32) -> f32 {
    l.info_highlight[0] + difficulty_text_style().0 + (difficulty_wrap_width(l) - max_line_w) * 0.5
}

/// `UIText`'s HAlign 1 + Left -12 (`UICharacterCreation.cs:494-498`): the
/// voice-number element's right edge is `button.right - 12`; its width equals
/// the measured text, so the pen starts one text width left of that edge.
fn voice_number_x(button: [f32; 4], text_w: f32) -> f32 {
    button[0] + button[2] - 12.0 - text_w
}

/// A08-0291 — the Voice play button's `UIText("", 0.85)` corner-number child
/// rect (`UICharacterCreation.cs:492-503`): HAlign/VAlign 1, Left -12,
/// Top -6, MinWidth = measured text width, MinHeight = `16 * 0.85`
/// (`UIText.cs:186-190`; `UIElement.cs:312-327`).
pub fn voice_number_rect(button: [f32; 4], text_w: f32) -> [f32; 4] {
    let h = 16.0 * 0.85;
    [
        voice_number_x(button, text_w),
        button[1] + button[3] - 6.0 - h,
        text_w,
        h,
    ]
}

/// The whole screen in the source's z-order (`UIElement.Draw` draws self,
/// then the children in append order): the panel, the preview, the top
/// container (categories + separator), then the one active middle menu, then
/// Back/Create, then the hover tooltip. `BuildPage` appends Back/Create
/// before the preview (`:204-206`), not after the middle menus (`:220-233`)
/// — as later siblings of the panel the pair still draws after its subtree,
/// so the port draws them last as well; the buttons overlap nothing, which
/// makes the timing unobservable. `time` is `Main.GlobalTimeWrappedHourly`
/// (the preview's animation clock, `:92`); `mouse_down` feeds the HSL drag
/// latch. Mutates the draft like the source's draw-side paths do
/// (`:1100-1151`, `:2036-2046`). The merge compose (W4-e10 × W4-g22): returns
/// BOTH cue answers — the voice-picker cues (the pitch bar's Menu_Tick + the
/// debounce preview) and the HSL bars' highlight flags (the
/// `hsl_sliders_update` answer) so the App can run the W4-g22 DOC-SWEEP cue
/// latches ([`hsl_slider_cues`]) without re-running the drag.
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    player_assets: &crate::render::entities::PlayerAssets,
    state: &mut CreationState,
    screen: Vec2,
    time: f32,
    mouse: Vec2,
    mouse_down: bool,
) -> (VoicePreviewCues, [bool; 3]) {
    let l = layout(screen, 0.0);

    // `PreparePreview_Main`'s `TryAutoAssigningHair` (`:616-636`) runs every
    // frame before the preview draws; the Draw-time dirty check (`:2036-2046`)
    // then sees the auto-assigned template.
    preview_hair(&mut state.draft, state.hair_picked);
    state.draft.refresh_dirty();
    // `_charName.SetContents` is called only by a finished naming
    // (`UICharacterCreation.cs:1705-1723`). `Click_Naming` (`:1681-1687`)
    // never touches `_player.name`, and `OnCanceledNaming` (`:1712-1715`)
    // restores the screen with the old name intact, so the plate always
    // shows the committed draft name (a04/a13-flow-01-2).
    state.name_display.clone_from(&state.draft.name);
    // The HSL bars have no live slider unless a colour category is active;
    // run only the latch reset here (`hsl_sliders_update`'s early return).
    // The drag itself runs where the source's `UIColoredSlider.DrawSelf`
    // does — inside the HSL middle menu (below), after the preview and the
    // category bar have painted (`UICharacterCreation.cs:204-233`).
    let mut highlight = [false; 3];
    if state.category < 3 {
        highlight = hsl_sliders_update(&l, state, mouse, mouse_down);
    }
    // W4-e10 — the pitch bar's drag + the preview debounce (the same
    // `DrawSelf`/`OnUpdate` chain, `UIColoredSlider.cs:46-102` +
    // `PitchSliderUpdate` `:650-657`). Clears the per-frame preview latch.
    // `DrawValueBar` (`UIColoredSlider.cs:86`) evaluates `GetPitchSlider`
    // (`UICharacterCreation.cs:699-701`) BEFORE `_slideKeyboardAction` (`:92`)
    // = `SetPitchSlider_Keyboard` writes: snapshot the knob's value first.
    let pitch_knob = get_pitch_slider(&state.draft);
    let mut voice_cues = voice_pitch_update(&l, state, mouse, mouse_down);

    // The creation panel: bg `(33, 43, 79) * 0.8` (`:201`), border the
    // `UIPanel` default black (`UIPanel.cs:18`).
    let panel_bg = color::mul([33, 43, 79, 255], 0.8);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(panel_bg));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        l.panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    // The preview (`MakeCharPreview`, `:236-253`): 80x80, Top -70, scale 1.5,
    // animated, `hasBackPanel: false` — no `PlayerBackground` (`:100-103`'s
    // guard). `PreparePreview_Main` faces right and auto-assigns the hair
    // (`:616-621`). The variant-aware assets make the Style/Hair selections
    // drive the picture (`TextureAssets.Players[skinVariant, part]`,
    // `TextureAssets.PlayerHair[hair]`).
    let anchor = preview_anchor(l.preview);
    let colors = PreviewColors::from(&state.draft);
    // A08-0293 — cached per-variant sheets + the once-built global tables.
    let assets = variant_preview_parts(lookups, state.draft.skin_variant, state.draft.hair);
    let preview_armor = if is_male(state.draft.skin_variant) {
        state.male_armor
    } else {
        state.female_armor
    };
    draw_character_preview(
        r,
        &assets,
        player_assets,
        state.draft.skin_variant,
        anchor,
        1.5,
        animated_frame_row(time),
        preview_armor,
        &colors,
        // `PreparePreview_Main` always sets `_player.direction = 1`
        // (`UICharacterCreation.cs:616-621`); only `PreparePreview_ClothStyle`
        // (`:623-628`) mirrors the female cloth-style cells.
        false,
        !is_male(state.draft.skin_variant),
        state.draft.hair,
    );

    // The categories bar (`MakeCategoriesBar`, `:732-801`), in append order —
    // the seven pickers, then Clothing, HairStyle, CharInfo.
    for id in CATEGORY_IDS {
        let rect = l.categories[id];
        let hovered = in_rect(mouse, rect);
        let selected = state.category == id;
        let (icon, icon_color, middle) = match id {
            // The seven colour pickers: the picker's own colour (`:737-743`),
            // the Eye button's `ColorEyeBack` middle (`:744`) — `cc_colors[2]`.
            3..=9 => (
                category_texture(id).and_then(|k| lookups.cc_colors[k]),
                state.draft.color_of(id).unwrap_or([255; 4]),
                if id == 4 { lookups.cc_colors[2] } else { None },
            ),
            // Clothing: the male/female icon at `Color.Transparent` (`:745`,
            // `:750`) — the `ColorCharacter` stack draws instead (`:749-761`).
            1 => (
                if is_male(state.draft.skin_variant) {
                    lookups.cc_cloth_styles[0]
                } else {
                    lookups.cc_cloth_styles[1]
                },
                [0, 0, 0, 0],
                None,
            ),
            // HairStyle: the `HairStyle_Hair` icon in the live hair colour
            // (`:762-766`, `:1891`) with the `HairStyle_Arrow` middle (`:764`).
            2 => (
                lookups.cc_hair_style,
                state.draft.hair_color,
                lookups.cc_hair_arrow,
            ),
            // CharInfo (`:767-770`).
            _ => (lookups.cc_char_info, [255; 4], None),
        };
        uistate::draw_colored_image_button(
            r,
            lookups,
            false,
            rect,
            middle,
            icon,
            icon_color,
            selected,
            hovered,
        );
        // The Clothing button's 7-frame `ColorCharacter` stack, tinted by the
        // draft colours (`:749-761`, `:803-811`) — 26x34 frames of a 26x238
        // sheet (`Terraria.IO.Data.ResourcePacksDefaultInfo.tsv`).
        if id == 1 {
            if let Some(sheet) = lookups.cc_color_character {
                let frame_h = sheet.height as f32 / 7.0;
                let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
                let stack = [
                    state.draft.hair_color,
                    state.draft.eye_color,
                    state.draft.skin_color,
                    state.draft.shirt_color,
                    state.draft.undershirt_color,
                    state.draft.pants_color,
                    state.draft.shoe_color,
                ];
                let cx = rect[0] + rect[2] * 0.5;
                let cy = rect[1] + rect[3] * 0.5;
                for (i, c) in stack.iter().enumerate() {
                    let y0 = sheet.y as f32 + frame_h * i as f32;
                    let uv = [
                        sheet.x as f32 / aw,
                        y0 / ah,
                        (sheet.x as f32 + sheet.width as f32) / aw,
                        (y0 + frame_h) / ah,
                    ];
                    r.push_ui_sprite(
                        [cx - sheet.width as f32 / 2.0, cy - frame_h / 2.0],
                        [sheet.width as f32, frame_h],
                        uv,
                        color::tint(*c),
                    );
                }
            }
        }
    }

    // The separator (`:772-781`).
    panel::draw_horizontal_separator(
        r,
        lookups,
        l.separator[0],
        l.separator[1],
        l.separator[2],
        color::tint(uistate::CREATION_SEPARATOR_COLOR),
    );

    // The one active middle menu (`Click_CharInfo`'s seed, `:233`).
    let middle = middle_for(state.category);
    if middle == MiddleMenu::Hairstyles {
        // The hair bar's `LeftMouseDown`/`DrawSelf` interaction
        // (`UIScrollbar.cs:109-143`); its hover-edge cue folds into the same
        // `Menu_Tick` seam the pitch bar uses.
        if draw_hairstyles_menu(r, lookups, state, &l, mouse, mouse_down) {
            voice_cues.menu_tick = true;
        }
    } else {
        match middle {
            MiddleMenu::Info => draw_info_menu(r, lookups, state, &l, mouse),
            MiddleMenu::Hsl { .. } => {
                // `UIColoredSlider.DrawSelf` paints each bar inside
                // `DrawValueBar` (`:121-159`), THEN applies its drag
                // (`_slideKeyboardAction`, `:92`), in the append order Hue,
                // Saturation, Luminance (`UICharacterCreation.cs:1013-1015`).
                // `draw_hsl_menu` runs that order per bar, so the later bars'
                // blips see the new component on the drag frame while the hex
                // text (a later sibling, `:1016-1029`) carries the updated HSL.
                highlight = draw_hsl_menu(r, lookups, state, &l, mouse, mouse_down);
            }
            MiddleMenu::ClothStyles => draw_cloth_styles_menu(
                r,
                lookups,
                player_assets,
                state,
                &l,
                mouse,
                time,
                pitch_knob,
            ),
            MiddleMenu::Hairstyles => {}
        }
    }

    // Back / Create (`:1202-1230`): the hover pair swaps inside
    // `uistate::draw_text_panel` (`FadedMouseOver`, `:1225-1226`). After the
    // first hover-out `FadedMouseOut` leaves the creation pair at `*0.8`
    // (`:1258-1262`), not the `UIPanel` ctor's `*0.7`; the latch tracks that.
    let back_hover = in_rect(mouse, l.back);
    let create_hover = in_rect(mouse, l.create);
    let back_style = fat_style_for_hover_latch(&mut state.back_hovered_ever, back_hover);
    let create_style = fat_style_for_hover_latch(&mut state.create_hovered_ever, create_hover);
    // These are `UITextPanel(..., large: true)` (`:1204,1217`), so their
    // centred pen uses the Death-font width (`UITextPanel.cs:132` + `:98`), not
    // the Mouse font. Measuring with the Mouse font shifted both labels right
    // — the same `bug 14` `world_creation.rs` and `char_select.rs` fixed.
    uistate::draw_text_panel(
        r,
        lookups,
        l.back,
        &back_style,
        &crate::lang::text("UI.Back"),
        large_text_width(r, lookups, &crate::lang::text("UI.Back")),
        back_hover,
    );
    uistate::draw_text_panel(
        r,
        lookups,
        l.create,
        &create_style,
        &crate::lang::text("UI.Create"),
        large_text_width(r, lookups, &crate::lang::text("UI.Create")),
        create_hover,
    );

    // The hover tooltip (`:2005-2018`): the hovered element's string at the
    // cursor + (16, 16), clamped to the screen the way `:2009-2016` does.
    if let Some(text) = hover_tooltip(&l, state, mouse) {
        let w = hud_text_width(r, lookups, &text, 1.0);
        let mut x = mouse.x + 16.0;
        let mut y = mouse.y + 16.0;
        if y > screen.y - 30.0 {
            y = screen.y - 30.0;
        }
        if x > screen.x - w {
            x = screen.x - 460.0;
        }
        // `DrawBorderStringFourWay` (±2 ring, `UICharacterCreation.cs:2017`),
        // not `DrawBorderString`'s ±1.5. The centre is the pulsing
        // `Main.mouseTextColor` (`Main.cs:18494-18505`, 190..=255) — RGB and
        // alpha both equal that byte (`:2017`), so the tint is the pulse.
        let pulse = state.mouse_text_color as f32 / 255.0;
        draw_border_string(
            r,
            lookups,
            BorderFont::Ui,
            x,
            y,
            1.0,
            &TOOLTIP_FOUR_WAY,
            [pulse; 4],
            &text,
        );
    }
    (voice_cues, highlight)
}

/// `UICharacterCreation.Draw`'s tooltip resolution (`:1904-2004`) over the
/// port's live elements.
fn hover_tooltip(l: &Layout, state: &CreationState, mouse: Vec2) -> Option<String> {
    for id in CATEGORY_IDS {
        if in_rect(mouse, l.categories[id]) {
            return tooltip_for(HoverTarget::Category(id));
        }
    }
    match middle_for(state.category) {
        // c22139: the middle container gates its children (`UIElement.IsMouseHovering`
        // only reaches children under the `GetElementAt` chain).
        _ if !in_rect(mouse, l.middle) => {}
        MiddleMenu::Hsl { .. } => {
            for (k, target) in [
                HoverTarget::CopyHex,
                HoverTarget::PasteHex,
                HoverTarget::RandomizeColor,
            ]
            .into_iter()
            .enumerate()
            {
                if in_rect(mouse, l.hsl_buttons[k]) {
                    return tooltip_for(target);
                }
            }
        }
        MiddleMenu::ClothStyles => {
            for (k, target) in [
                HoverTarget::CopyTemplate,
                HoverTarget::PasteTemplate,
                HoverTarget::RandomizePlayer,
            ]
            .into_iter()
            .enumerate()
            {
                if in_rect(mouse, l.template_buttons[k]) {
                    return tooltip_for(target);
                }
            }
            // The preview-armour row's tooltips (`:1929-1947`); the template
            // row container shields the lower 5 px (A08-0113).
            if !in_rect(mouse, l.template_row) {
                for (k, _) in l.armor_buttons.iter().enumerate() {
                    if in_rect(mouse, l.armor_buttons[k]) {
                        return tooltip_for(HoverTarget::PreviewArmor(k));
                    }
                }
            }
            // W4-e10 — the voice row's tooltips (`:1949-1964`): independent
            // `text = …` assignments in the C#'s order — pitch (`:1949-1952`),
            // prev (`:1953-1956`), next (`:1957-1960`), play (`:1961-1964`) —
            // so the LAST match wins: play > next > prev > pitch.
            let (_, pitch_hit) = voice_pitch_rects(l.voice_pitch);
            let mut voice_target = None;
            if in_rect(mouse, pitch_hit) || state.pitch_grab {
                voice_target = Some(HoverTarget::VoicePitch); // `:1949-1952`
            }
            if in_rect(mouse, l.voice_prev) {
                voice_target = Some(HoverTarget::VoicePrev); // `:1953-1956`
            }
            if in_rect(mouse, l.voice_next) {
                voice_target = Some(HoverTarget::VoiceNext); // `:1957-1960`
            }
            if in_rect(mouse, l.voice_button) {
                voice_target = Some(HoverTarget::VoicePlay); // `:1961-1964`
            }
            if let Some(target) = voice_target {
                return tooltip_for(target);
            }
        }
        _ => {}
    }
    None
}

/// `MakeInfoMenu` (`:848-968`): the name plate, the difficulty column's four
/// spliced fills and the description highlight.
fn draw_info_menu(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CreationState,
    l: &Layout,
    mouse: Vec2,
) {
    // The name plate (`UICharacterNameButton.DrawSelf`, `UICharacterNameButton.
    // cs:49-67`): the spliced `CategoryPanel` at `White * 0.5`, the hovered
    // border, the "Name:" title at `Left 10` and the value at
    // `titleWidth + 20` (`DistanceFromTitleToOption`, `:39`).
    let name_hover = in_rect(mouse, l.info_name);
    draw_spliced_base(r, lookups, lookups.cc_panel, l.info_name, [0.5; 4]);
    if name_hover {
        draw_spliced_base(r, lookups, lookups.cc_panel_border, l.info_name, [1.0; 4]);
    }
    let title_w = mouse_text_width(r, lookups, &name_title());
    // `UIText` VAlign .5 in the 40 px plate: `(40 - 16*1) * .5 = 12`, then
    // `DrawSelf`'s `-2 * scale` pen lift (`UIText.cs:138,155`) -> +10.
    let text_y = l.info_name[1] + 10.0;
    border_string(r, lookups, l.info_name[0] + 10.0, text_y, [1.0; 4], &name_title());
    // `SetContents`'s text (`UICharacterNameButton.cs:85-99`) is the last
    // committed name: `Click_Naming` never touches it, so the plate keeps the
    // old name while the keyboard is open and after a cancel.
    let (value, tint) = if state.name_display.is_empty() {
        (name_empty(), color::tint([128, 128, 128, 255])) // Gray (`SetContents`)
    } else {
        (state.name_display.clone(), [1.0; 4])
    };
    // `SetContents` (`UICharacterNameButton.cs:98`): `_text.Left =
    // _title.GetInnerDimensions().Width + DistanceFromTitleToOption`. The
    // title's own `Left 10` (ctor `:48`) is already baked into the plate, so
    // the value starts at plate.x + measuredTitle + 20 — not +10 + title + 20.
    border_string(
        r,
        lookups,
        l.info_name[0] + name_value_left(title_w, 20.0),
        text_y,
        tint,
        &value,
    );

    // The four difficulty fills (`UIDifficultyButton.DrawSelf`,
    // `UIDifficultyButton.cs:47-66`): `Lerp(Black, color, 0.8) * 0.5`, the
    // selected rim at the inset `num` (7, or 5 under 30 px — the rows are
    // 26.75 tall, so 5), the hovered `CategoryPanelBorder`.
    for (k, id) in DIFFICULTY_IDS.iter().enumerate() {
        let rect = l.difficulty_buttons[k];
        // The colour table is keyed by the difficulty id, not the build index
        // (`UICharacterCreation.cs:891-919` constructs each `UIDifficultyButton`
        // with that difficulty's colour; the append order is 3,0,1,2 at
        // `:952-955`). Indexing it with `k` paints every row with the next
        // difficulty's colour (K4-1).
        let color = difficulty_row_color(k);
        let selected = state.draft.difficulty == *id;
        let hovered = in_rect(mouse, rect);
        let fill = color::mul(lerp_rgb([0, 0, 0, 255], color, 0.8), 0.5);
        draw_spliced_base(r, lookups, lookups.cc_panel_gray, rect, color::tint(fill));
        if selected {
            let num = if rect[3] < 30.0 { 5.0 } else { 7.0 };
            let rim = color::mul(lerp_rgb(color, [255, 255, 255, 255], 0.7), 0.5);
            let inset = [
                rect[0] + num,
                rect[1] + num - 2.0,
                rect[2] - num * 2.0,
                rect[3] - num * 2.0,
            ];
            draw_spliced_base(r, lookups, lookups.cc_panel_gray, inset, color::tint(rim));
        }
        if hovered {
            draw_spliced_base(r, lookups, lookups.cc_panel_border, rect, [1.0; 4]);
        }
        // The row's title `UIText` (`UIDifficultyButton.cs:38-44`): 0.9 scale,
        // `Top 5`, VAlign 0, centred horizontally in the width-10 inner box;
        // `DrawSelf` lifts the pen `2*0.9` (`UIText.cs:138`) -> +3.2.
        let title = difficulty_titles(k);
        let w = hud_text_width(r, lookups, &title, 0.9);
        // `UIText.DrawSelf` always paints the `DrawColorCodedStringShadow`
        // passes first (`UIText.cs:156-159`, spread 1.5) — every one of these
        // labels carries that black ring, not bare glyphs.
        draw_border_string(
            r,
            lookups,
            BorderFont::Ui,
            rect[0] + (rect[2] - w) * 0.5,
            rect[1] + 5.0 - 2.0 * 0.9,
            0.9,
            &BORDER_STRING_SHADOW,
            [1.0; 4],
            &title,
        );
    }

    // The description highlight (`:877-887`): the `CategoryPanelHighlight`
    // spliced 10s at `LightGray * 0.7`, with the live difficulty's description
    // (`UpdateDifficultyDescription`, `:969-988`) inside the culture-dependent
    // padding (`:939`).
    draw_spliced_base(
        r,
        lookups,
        lookups.cc_panel_highlight,
        l.info_highlight,
        color::tint(color::mul([211, 211, 211, 255], 0.7)),
    );
    let desc = difficulty_descriptions((state.draft.difficulty % 4) as usize);
    // `MakeInfoMenu`'s culture switch (`UICharacterCreation.cs:920-939`):
    // `textScale = 0.9` and 5 px side padding for every culture but
    // English/Chinese/Korean/ChineseTraditional (which keep 1.0 and 20 px).
    let scale = difficulty_text_style().1;
    // `UIText` with `IsWrapped = true` (`UICharacterCreation.cs:906-918`):
    // `InternalSetText` wraps at `GetInnerDimensions().Width` (`UIText.cs:
    // 178`), i.e. the highlight's width minus the left/right
    // `PaddingLeft/PaddingRight` (`:939,949-950`), through
    // `DynamicSpriteFont.CreateWrappedText` (`Utils.cs:860-867`). The element
    // is `Top 15` with `Height 100%` and `VAlign 0.5` (so its top is the
    // parent's top + 15), and `UIText.DrawSelf` lifts the pen `2f * scale`
    // (`UIText.cs:138`).
    let wrapped = super::text_wrap::create_wrapped_text(
        lookups.ui_font.as_ref(),
        &desc,
        // `ChatManager.LayoutSnippets` lays the glyphs out at `_textScale`
        // (`UIText.cs:179`) before comparing to the inner width, so the
        // unscaled builder gets the width divided by that scale.
        difficulty_wrap_width(l) / scale,
        crate::lang::active_culture(),
    );
    // `UIText.TextOriginX` defaults to 0.5 (`UIText.cs:84`): `DrawSelf` shifts
    // the whole layout by `(innerWidth - textSize.X) * 0.5` (`:154`), where
    // `textSize.X` is the wrapped block's widest line (measured at the text
    // scale). The port paints the wrapped rows from one x, so the widest line
    // centres inside the padded highlight and every shorter line shares that
    // left edge.
    let max_line_w = wrapped
        .split('\n')
        .map(|line| hud_text_width(r, lookups, line, scale))
        .fold(0.0_f32, f32::max);
    // The wrapped description is a `UIText` too: the same ±1.5 black shadow
    // precedes the glyphs (`UIText.cs:156-159`).
    draw_border_string(
        r,
        lookups,
        BorderFont::Ui,
        difficulty_description_x(l, max_line_w),
        difficulty_text_y(l),
        scale,
        &BORDER_STRING_SHADOW,
        [1.0; 4],
        &wrapped,
    );
}

/// `MakeHSLMenu` (`:967-1038`): the three bars
/// (`UIColoredSlider.DrawValueBar`, `UIColoredSlider.cs:83-133`), the hex
/// panel and the Copy/Paste/Randomize buttons. Runs each bar's drag latch +
/// write (`hsl_slider_row_update`) right after that bar's `DrawValueBar`,
/// matching `UIElement.DrawChildren`'s order (Hue, Saturation, Luminance,
/// `UICharacterCreation.cs:1013-1015`). Returns the three hover flags.
fn draw_hsl_menu(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut CreationState,
    l: &Layout,
    mouse: Vec2,
    mouse_down: bool,
) -> [bool; 3] {
    // The slider panel's chrome (`UIPanel` defaults, `:978`).
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        l.hsl_panel,
        color::tint(uistate::TEXT_PANEL_BG),
    );
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        l.hsl_panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    // `UIColoredSlider.DrawSelf` (`UIColoredSlider.cs:46-112`): each bar
    // paints from the live `_currentColorHSL` (`_getStatusTextAct()` at `:86`,
    // `GetHSLSliderColorAt` `:1153-1159`) and THEN runs its
    // `_slideKeyboardAction` (`:92`). Mirror the DrawSelf head
    // (`if (!Main.mouseLeft) CurrentLockedSlider = null`, `:49-52`) and run
    // the bars in append order (Hue, Saturation, Luminance) so the LATER bars'
    // blips already see the dragged component on the same frame.
    state.hsl_latched = false;
    if !mouse_down {
        state.hsl_grab = 0;
    }
    let color_id = state.category;
    let mut highlight = [false; 3];

    for k in 0..3 {
        let [right_x, centre_y] = l.hsl_sliders[k];
        let (bar, hit) = hsl_slider_rects(right_x, centre_y);
        // The pre-write snapshot for THIS bar (`DrawValueBar`'s sliderPosition
        // + `_blipFunc` arguments are read before the row's slide action).
        let hsl = state.color_hsl;
        // The bar + 167 blips (`UIColoredSlider.cs:96-103`), coloured by
        // `GetHSLSliderColorAt`.
        if let Some(uv) = lookups.hud_uv(lookups.ui_color_bar.as_ref()) {
            r.push_ui_sprite([bar[0], bar[1]], [bar[2], bar[3]], uv, [1.0; 4]);
        }
        if let Some(uv) = lookups.hud_uv(lookups.ui_color_blip.as_ref()) {
            for i in 0..sliders::BLIPS {
                let t = i as f32 / sliders::BLIPS as f32;
                let c = slider_blip_color(k, t, hsl);
                r.push_ui_sprite(
                    [bar[0] + 5.0 + i as f32, bar[1] + 4.0],
                    [sliders::BLIP_W, sliders::BLIP_H],
                    uv,
                    color::tint(c),
                );
            }
        }
        // The `ColorHighlight` overlay while the row aims (`:113-121`). The
        // hit-test is suppressed when **another** bar holds the lock
        // (`lockMode == 2` forces `flag = false`, `UISliderBase.cs:17-29`);
        // the locked bar still draws it (`lockMode == 1`).
        let aimed = (in_rect(mouse, hit) && state.hsl_grab == 0) || state.hsl_grab == (k + 1) as u8;
        highlight[k] = aimed;
        if aimed {
            if let Some(uv) = lookups.hud_uv(lookups.ui_slider_highlight.as_ref()) {
                r.push_ui_sprite(
                    [bar[0], bar[1]],
                    [bar[2], bar[3]],
                    uv,
                    color::tint(uistate::OUR_FAVORITE_COLOR),
                );
            }
        }
        // The knob, float-half centred (`:125-127`).
        if let Some(uv) = lookups.hud_uv(lookups.ui_color_slider.as_ref()) {
            let centre = hsl_slider_knob(bar, hsl[k]);
            r.push_ui_sprite(
                [
                    centre[0] - sliders::KNOB_W / 2.0,
                    centre[1] - sliders::KNOB_H / 2.0,
                ],
                [sliders::KNOB_W, sliders::KNOB_H],
                uv,
                [1.0; 4],
            );
        }
        // `_slideKeyboardAction(obj)` (`UIColoredSlider.cs:92`) — the row's
        // latch/write runs AFTER the bar was painted; later rows read the
        // freshly written `state.color_hsl`.
        hsl_slider_row_update(l, state, k, color_id, mouse, mouse_down);
    }

    // The hex panel (`:992-1005`): the `UIPanel` + the live hex readout
    // (`UpdateHexText`, `:1165-1168`).
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        l.hsl_hex_panel,
        color::tint(uistate::TEXT_PANEL_BG),
    );
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        l.hsl_hex_panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );
    // `UpdateHSLValue`'s `UpdateHexText(ScaledHslToRgb(_currentColorHSL))`
    // (`:1143-1150`): the hex readout is the HSL→RGB round-trip of the
    // retained vector, not the draft byte triple (which quantises).
    let hex = hex_text(hsl_to_rgb_scaled(state.color_hsl));
    let w = mouse_text_width(r, lookups, &hex);
    // `UIText` VAlign .5 in the 32 px hex panel: `(32 - 16)*.5 = 8`, then the
    // `-2 * scale` pen lift (`UIText.cs:138,155`) -> +6.
    // `UpdateHexText`'s `UIText` paints its shadow first (`UIText.cs:156-159`).
    draw_border_string(
        r,
        lookups,
        BorderFont::Ui,
        l.hsl_hex_panel[0] + (l.hsl_hex_panel[2] - w) * 0.5,
        l.hsl_hex_panel[1] + 6.0,
        1.0,
        &BORDER_STRING_SHADOW,
        [1.0; 4],
        &hex,
    );

    // Copy/Paste/Randomize (`:1006-1032`): SmallPanel-backed buttons. Their
    // clicks route through [`click_at`] (`Click_CopyHex`/`Click_PasteHex`/
    // `Click_RandomizeSingleColor`).
    for k in 0..3 {
        let sheet = lookups.cc_copy_paste_random[k];
        uistate::draw_colored_image_button(
            r,
            lookups,
            true,
            l.hsl_buttons[k],
            None,
            sheet,
            [255; 4],
            false,
            in_rect(mouse, l.hsl_buttons[k]),
        );
    }
    highlight
}

/// `MakeHairstylesMenu` (`:254-304`): the 46/48 grid of hair buttons and the
/// scrollbar. The grid is a `UIList` child (`:284-289`), so its rows are clipped
/// by the list's `OverflowHidden` (`UIElement.cs:222-237`) — the scissor is
/// [`Layout::hair_list`]'s inner rect, and a row straddling the bottom edge is
/// half-painted, exactly as the C# device scissor cuts it. Hits also need the
/// list rect itself (`UIElement.GetElementAt` only descends into a child whose
/// `ContainsPoint` is true, `UIElement.cs:324-352`), so rows past the list do
/// not click even though their rects exist; within the list a straddling row is
/// clickable where it overlaps.
fn draw_hairstyles_menu(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut CreationState,
    l: &Layout,
    mouse: Vec2,
    mouse_down: bool,
) -> bool {
    // `UIList.DrawSelf` sets `_innerList.Top = -_scrollbar.GetValue()`; the
    // bar's own `DrawSelf` updates it later in the append order (`UIList.cs:
    // 177-184`, `UIScrollbar.cs:103-143`). `LeftMouseDown`/`LeftMouseUp` run
    // earlier, in `UserInterface.Update`, so a track press's jump moves THIS
    // frame's rows; only the held-drag arm and the hover latch trail the list
    // (A08-0292).
    hair_scroll_press(state, l, mouse, mouse_down);
    let scroll = state.hair_scroll;
    // `GetClippingRectangle` reads the list's inner dimensions (`:254`).
    r.push_clip(uistate::inner(l.hair_list, HAIR_LIST_PADDING));
    // The head sheets are variant-dependent (`DrawPlayerHead` reads
    // `TextureAssets.Players[skinVariant, 0..2]`); read the cached table.
    let head_assets = variant_preview_parts(lookups, state.draft.skin_variant, state.draft.hair);
    let colors = PreviewColors::from(&state.draft);
    let grid = hair_scrolled_grid(l, scroll);
    // `SkipRenderingContent(i)` (`UICharacterCreation.cs:299`) sets each
    // button's `_framesToSkip = i`; `DrawSelf` decrements once per frame and
    // returns before `DrawPlayerHead` while it is positive
    // (`UIHairStyleButton.cs:65-69`). One menu frame counter is the same
    // stagger: button `i` draws its head once the counter has passed `i`.
    state.hair_content_frame = state.hair_content_frame.saturating_add(1);
    let content_frame = state.hair_content_frame;
    // C0972 — the list rect gates the hover state like `GetElementAt`
    // (`UIElement.cs:330-347`): a scrolled button spilling past the list
    // viewport must not draw its hovered/highlight frame outside the list.
    let list_hit = in_rect(mouse, l.hair_list);
    for (i, hair) in HAIRSTYLES.iter().enumerate() {
        let rect = hair_button(grid, i);
        // A08-0293 — indexed from the pre-resolved hair table.
        let hair_tex = usize::try_from(*hair)
            .ok()
            .and_then(|hi| lookups.player_hair_sheets.get(hi).copied().flatten());
        draw_hair_button(
            r,
            lookups,
            rect,
            state.draft.hair == *hair,
            hair_button_hovered(list_hit, mouse, rect),
            hair_head_visible(content_frame, i),
            &head_assets,
            &colors,
            *hair,
            hair_tex.as_ref(),
        );
    }
    r.pop_clip();
    // `UIScrollbar.DrawSelf` (`UIScrollbar.cs:103-124`): the held-drag arm and
    // the handle-hover cue update the position after the list has painted
    // (A08-0292).
    let hover_edge = hair_scroll_draw(state, l, mouse, mouse_down);
    // `_viewSize` is `UIList.UpdateScrollbar`'s inner height (`UIList.cs:129-
    // 136`), `_maxViewSize` the 48-row content height (`:284-289`). The
    // handle tint is `White * ((_isDragging || _isHoveringOverHandle) ? 1 :
    // 0.85)` (`UIScrollbar.cs:122`).
    let alpha = if state.hair_drag || state.hair_hover {
        1.0
    } else {
        0.85
    };
    // `UICharacterCreation.cs:274` constructs `new UIScrollbar()` with no
    // theme -> the default **Blue** `"Images/UI/Scrollbar"` track
    // (`UIScrollbar.cs:56-66`), not the Cyan `Scrollbar2` sheet.
    panel::draw_scrollbar_themed(
        r,
        lookups,
        l.hair_scrollbar,
        hair_scroll_view(l),
        hair_scroll_max(l),
        state.hair_scroll,
        false,
        lookups.ui_scrollbar_blue,
        alpha,
    );
    hover_edge
}

/// `MakeClothStylesMenu` (`:311-528`): the ten 44x80 cloth-style buttons, the
/// separator, the armor/template/voice chrome. Each button's inner
/// `UICharacter` (`UIClothStyleButton.cs:42-47`) draws the style's body at
/// 59x58 (`Draw`, `:50-63`), with the auto-assigned hair while none is picked
/// and the gender-facing direction. The item icons on the armor row stay the
/// documented no-decode deviation.
fn draw_cloth_styles_menu(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    player_assets: &crate::render::entities::PlayerAssets,
    state: &CreationState,
    l: &Layout,
    mouse: Vec2,
    time: f32,
    pitch_knob: f32,
) {
    let colors = PreviewColors::from(&state.draft);
    for (i, style) in VALID_CLOTH_STYLES.iter().enumerate() {
        let rect = l.cloth_buttons[i];
        let hovered = in_rect(mouse, rect);
        // `UIClothStyleButton.DrawSelf` (`UIClothStyleButton.cs:49-66`): the
        // `CategoryPanel` at `White * 0.5`, the selected
        // `CategoryPanelHighlight` inset 3, the hovered border.
        draw_spliced_base(r, lookups, lookups.cc_panel, rect, [0.5; 4]);
        if state.draft.skin_variant == *style {
            draw_spliced_base(
                r,
                lookups,
                lookups.cc_panel_highlight,
                [rect[0] + 3.0, rect[1] + 3.0, rect[2] - 6.0, rect[3] - 6.0],
                [1.0; 4],
            );
        }
        if hovered {
            draw_spliced_base(r, lookups, lookups.cc_panel_border, rect, [1.0; 4]);
        }
        // `UIClothStyleButton.Draw` (`:50-63`): skinVariant swaps to the style,
        // `PrepareAction` auto-assigns the hair, the 59x58 `UICharacter` child
        // draws at `HAlign/VAlign 0.5` (`:42-46`, `UIClothStyleButton.cs`), and
        // `MouseOver`/`MouseOut` toggle its animation (`:96-108`).
        let hair = cloth_style_preview_hair(state.draft.hair, state.hair_picked, *style);
        // A08-0293 — cached per-variant sheets + the once-built global tables
        // (was ~860 `format!` + hash lookups per style per frame).
        let assets = variant_preview_parts(lookups, *style, hair);
        let anchor = preview_anchor(cloth_style_preview_rect(rect));
        let row = if hovered { animated_frame_row(time) } else { 0 };
        // `PreparePreview_ClothStyle` runs after the `Draw` swap to
        // `ClothStyleId` (`UIClothStyleButton.cs:52-58`), so
        // `UpdatePreviewItems` picks the armour set by the STYLE's gender.
        let style_armor = if is_male(*style) {
            state.male_armor
        } else {
            state.female_armor
        };
        draw_character_preview(
            r,
            &assets,
            player_assets,
            *style,
            anchor,
            1.0,
            row,
            style_armor,
            &colors,
            cloth_style_flip(*style),
            !is_male(*style),
            hair,
        );
    }
    // The separator (`:441-449`).
    panel::draw_horizontal_separator(
        r,
        lookups,
        l.cloth_separator[0],
        l.cloth_separator[1],
        l.cloth_separator[2],
        color::tint(uistate::CREATION_SEPARATOR_COLOR),
    );
    // The armor row (`:348-390`): SmallPanel-backed `UIColoredImageButton`s
    // whose `_texture` is the item icon drawn centred at its natural size
    // (`UIColoredImageButton.cs:75-78`). Item 271 is tinted by
    // `SetColor(this._player.hairColor)` (`:355`); the rest stay White.
    for (k, rect) in l.armor_buttons.iter().enumerate() {
        // The template row container owns the lower 5 px (A08-0113).
        let armor_hover = in_rect(mouse, *rect) && !in_rect(mouse, l.template_row);
        uistate::draw_colored_image_button(
            r,
            lookups,
            true,
            *rect,
            None,
            None,
            [255; 4],
            false,
            armor_hover,
        );
        let id = ARMOR_BUTTON_ITEM_IDS[k];
        if let Some((uv, iw, ih)) = lookups.item_icon(id) {
            let tint = if k == 0 {
                // Built once in `BuildPage` (`:354`): the icon does not follow
                // later hair-colour edits (`UpdateColorPickers` omits it).
                color::tint(state.armor_none_tint)
            } else {
                [1.0; 4]
            };
            r.push_ui_sprite(
                [
                    rect[0] + (rect[2] - iw) * 0.5,
                    rect[1] + (rect[3] - ih) * 0.5,
                ],
                [iw, ih],
                uv,
                tint,
            );
        }
    }
    // The template row (`:396-430`): Copy/Paste/Randomize.
    for k in 0..3 {
        let sheet = lookups.cc_copy_paste_random[k];
        uistate::draw_colored_image_button(
            r,
            lookups,
            true,
            l.template_buttons[k],
            None,
            sheet,
            [255; 4],
            false,
            in_rect(mouse, l.template_buttons[k]),
        );
    }
    // W4-e10 — the prev/next `UIImageButton`s (`:452-473`): the
    // `TexturePackButtons` `Frame(2,2,0,1)`/`(1,1)` (32x32 of the 64x64
    // sheet), `Color * (hover ? 1 : 0.4)` (`SetVisibility(1,1)`,
    // `UIImageButton.cs:51`), the outline frame on hover in
    // `OurFavoriteColor` (`:52-55`). Append order is prev (`:462`), next
    // (`:473`), play (`:504`); `UIElement.DrawChildren` paints in that order,
    // so the play panel covers the arrow in their 13 px overlap. Draw the
    // arrows first and the play button below. `UIImageButton.DrawSelf`'s
    // outline is `IsMouseHovering` (`UIImageButton.cs:52-55`), and play is the
    // topmost child in the overlap (c22149), so the arrow hovers only when
    // the pointer is off play (play > next > prev, as in `hover_element`).
    let on_play = in_rect(mouse, l.voice_button);
    draw_voice_arrow(r, lookups, l.voice_prev, 0, in_rect(mouse, l.voice_prev) && !on_play);
    draw_voice_arrow(r, lookups, l.voice_next, 1, in_rect(mouse, l.voice_next) && !on_play);
    // W4-e10 — the voice play button (`:474-504`): a null-texture
    // `UIColoredImageButton` (the back panel still draws,
    // `UIColoredImageButton.cs:33-45`/`:72`) carrying the `Voice` icon tinted
    // by `voiceIcon_OnUpdate` (`:727-730` — `PlayerVoiceID.Sets.Colors`), and
    // the corner number `voiceNumber_OnUpdate` (`:712-725`) at scale 0.85,
    // `TextOrigin (0.5, 1)`, `Top -6, Left -12` of the button (`:491-500`).
    let voice_color = VOICE_ICON_COLORS
        .get(state.draft.voice_variant.clamp(0, 3) as usize)
        .copied()
        .unwrap_or([255; 4]);
    uistate::draw_colored_image_button(
        r,
        lookups,
        false,
        l.voice_button,
        None,
        lookups.cc_voice,
        voice_color,
        false,
        in_rect(mouse, l.voice_button),
    );
    // The corner number (`UIText("", 0.85)` + `voiceNumber_OnUpdate`): the
    // origin (0.5, 1) centres X and bottoms Y on the anchor; the anchor is
    // the button's bottom-right + (Left -12, Top -6) (`:494-498`), then
    // `UIText.DrawSelf`'s `-2f * textScale` Y lift (`UIText.cs:138`).
    let number = voice_number(state.draft.voice_variant).to_string();
    let nw = hud_text_width(r, lookups, &number, 0.85);
    // `UIText` non-wrapped height is the fixed `16*scale` (`UIText.cs:186`).
    let nh = 16.0 * 0.85;
    // HAlign 1 + Left -12 (`:494-498`): the element's RIGHT edge is
    // `button.right - 12`; the element width equals the measured text width,
    // so `TextOriginX .5` is a no-op and the pen starts one text width left
    // of that edge (not centred on it).
    let nx = voice_number_x(l.voice_button, nw);
    let ny = l.voice_button[1] + l.voice_button[3] - 6.0 - nh - 2.0 * 0.85;
    // `ShadowColor = Color.Black * 0.3` (`:499`): `DrawColorCodedStringShadow`
    // at spread 1.5 (`UIText.cs:158`) — the four ±1.5 side passes
    // (`ChatManager.ShadowDirections`, `ChatManager.cs:376-382`), then the
    // white text.
    for [dx, dy] in [[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]] {
        hud_text(r, lookups, nx + dx, ny + dy, 0.85, [0.0, 0.0, 0.0, 0.3], &number);
    }
    hud_text(r, lookups, nx, ny, 0.85, [1.0; 4], &number);
    // W4-e10 — the pitch slider (`:505-517`): the bar + 167 blips coloured by
    // `GetVoicePitchColorAt`, the highlight while aimed, the knob at
    // `GetPitchSlider` (`pitch_knob`, snapshotted before the drag write).
    draw_voice_pitch_slider(r, lookups, state, l, mouse, pitch_knob);
}

/// W4-e10 — one voice prev/next `UIImageButton` (`:452-473`): `col` picks the
/// `Frame(2,2,col,1)` quadrant of the 64x64 `TexturePackButtons` sheet (the
/// bottom row — row 1), the hover outline the same quadrant of the Outline
/// sheet. `UIImageButton.DrawSelf` (`UIImageButton.cs:48-56`).
fn draw_voice_arrow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    col: u32,
    hovered: bool,
) {
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    // `asset.Frame(2, 2, col, 1)` — a 32x32 quadrant, bottom row.
    let frame_uv = |sheet: tr_render::SheetRect| {
        let fw = sheet.width as f32 / 2.0;
        let fh = sheet.height as f32 / 2.0;
        let x0 = sheet.x as f32 + fw * col as f32;
        let y0 = sheet.y as f32 + fh; // row 1
        [x0 / aw, y0 / ah, (x0 + fw) / aw, (y0 + fh) / ah]
    };
    if let Some(sheet) = lookups.cc_voice_arrows {
        // `Color * (IsMouseHovering ? _visibilityActive : _visibilityInactive)`
        // — both 1 here (`SetVisibility(1f, 1f)`, `:459`/`:470`), so the tint
        // is White at full strength either way; the hover swaps the outline.
        r.push_ui_sprite([rect[0], rect[1]], [rect[2], rect[3]], frame_uv(sheet), [1.0; 4]);
    }
    if hovered {
        if let Some(sheet) = lookups.cc_voice_arrows_outline {
            r.push_ui_sprite(
                [rect[0], rect[1]],
                [rect[2], rect[3]],
                frame_uv(sheet),
                color::tint(uistate::OUR_FAVORITE_COLOR),
            );
        }
    }
}

/// W4-e10 — the pitch `UIColoredSlider` (`:505-517`): the bar + 167 blips
/// (`GetVoicePitchColorAt`, `:704-710`), the `ColorHighlight` while aimed, the
/// knob at `GetPitchSlider` (`:699-702`). `pitch_knob` is that value read
/// BEFORE the frame's drag write (`DrawValueBar` at `UIColoredSlider.cs:86`
/// precedes `_slideKeyboardAction` at `:92`); the drag itself runs in
/// [`voice_pitch_update`], this only renders it.
fn draw_voice_pitch_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CreationState,
    l: &Layout,
    mouse: Vec2,
    pitch_knob: f32,
) {
    let (bar, hit) = voice_pitch_rects(l.voice_pitch);
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_bar.as_ref()) {
        r.push_ui_sprite([bar[0], bar[1]], [bar[2], bar[3]], uv, [1.0; 4]);
    }
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_blip.as_ref()) {
        for i in 0..sliders::BLIPS {
            let c = voice_pitch_color_at(i as f32 / sliders::BLIPS as f32);
            r.push_ui_sprite(
                [bar[0] + 5.0 + i as f32, bar[1] + 4.0],
                [sliders::BLIP_W, sliders::BLIP_H],
                uv,
                color::tint(c),
            );
        }
    }
    // The highlight while aimed (`UIColoredSlider.cs:131-133`).
    if in_rect(mouse, hit) || state.pitch_grab {
        if let Some(uv) = lookups.hud_uv(lookups.ui_slider_highlight.as_ref()) {
            r.push_ui_sprite(
                [bar[0], bar[1]],
                [bar[2], bar[3]],
                uv,
                color::tint(uistate::OUR_FAVORITE_COLOR),
            );
        }
    }
    // The knob at `GetPitchSlider` (`:147`), float-half centred. The value is
    // the pre-write snapshot the caller took before `voice_pitch_update`.
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_slider.as_ref()) {
        let centre = hsl_slider_knob(bar, pitch_knob);
        r.push_ui_sprite(
            [
                centre[0] - sliders::KNOB_W / 2.0,
                centre[1] - sliders::KNOB_H / 2.0,
            ],
            [sliders::KNOB_W, sliders::KNOB_H],
            uv,
            [1.0; 4],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values hand-derived from the C# (`UICharacterCreation.cs:25-234`,
    // `:254-1055`, `:1175-1235`, `:1659-1711`, `:1876-2022`,
    // `HairstyleUnlocksHelper.cs:49-88`, `ID/PlayerVariantID.cs:20`,
    // `Player.cs:826,2554-2566`, `UIColoredSlider.cs:47-133`,
    // `UICharacter.cs:34-130`, `Main.cs:47890-47980`) — never from this code.

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);

    #[test]
    fn draft_defaults_match_the_player_field_initializers() {
        // `Player.cs:826,2554-2566` + `UICharacterCreation.cs:169`.
        let d = NewPlayerDraft::new();
        assert!(d.name.is_empty());
        assert_eq!(d.difficulty, 0);
        assert_eq!(d.hair, 0);
        assert_eq!(d.skin_variant, 0);
        assert_eq!(d.hair_color, [215, 90, 55, 255]);
        assert_eq!(d.skin_color, [255, 125, 90, 255]);
        assert_eq!(d.eye_color, [105, 90, 75, 255]);
        assert_eq!(d.shirt_color, [175, 165, 140, 255]);
        assert_eq!(d.undershirt_color, [160, 180, 215, 255]);
        assert_eq!(d.pants_color, [255, 230, 175, 255]);
        assert_eq!(d.shoe_color, [160, 105, 60, 255]);
        assert!(!d.dirty);
    }

    #[test]
    fn dirty_tracks_the_name_and_the_template_only() {
        // `:2011-2021`: the name or the template (hair/cloth/colours — not the
        // difficulty) flips the flag, and it never un-flips.
        let mut d = NewPlayerDraft::new();
        d.refresh_dirty();
        assert!(!d.dirty, "a fresh draft is clean");
        d.difficulty = 2;
        d.refresh_dirty();
        assert!(!d.dirty, "the difficulty is not part of the template");
        d.name = "Zealot".into();
        d.refresh_dirty();
        assert!(d.dirty, "the name dirties");
        let mut d = NewPlayerDraft::new();
        d.hair = 5;
        d.refresh_dirty();
        assert!(d.dirty, "the hair dirties");
        let mut d = NewPlayerDraft::new();
        d.shoe_color = [1, 2, 3, 255];
        d.refresh_dirty();
        assert!(d.dirty, "a colour dirties");
        let mut d = NewPlayerDraft::new();
        d.dirty = true;
        d.refresh_dirty();
        assert!(d.dirty, "the flag never clears");
    }

    #[test]
    fn hairstyle_table_matches_the_rebuild_list() {
        // `HairstyleUnlocksHelper.cs:49-88`: the creation-time list is 213 ids,
        // ordered 0..=50, the bracket singles, 51..=122, more singles,
        // 166..=227.
        assert_eq!(HAIRSTYLES.len(), 213);
        assert_eq!(HAIRSTYLES[0], 0);
        assert_eq!(HAIRSTYLES[50], 50);
        assert_eq!(HAIRSTYLES[51], 136);
        assert_eq!(HAIRSTYLES[59], 144);
        assert_eq!(HAIRSTYLES[60], 147);
        assert_eq!(HAIRSTYLES[64], 151);
        assert_eq!(HAIRSTYLES[65], 154);
        assert_eq!(HAIRSTYLES[69], 161);
        assert_eq!(HAIRSTYLES[70], 51);
        assert_eq!(HAIRSTYLES[141], 122);
        assert_eq!(HAIRSTYLES[142], 134);
        assert_eq!(HAIRSTYLES[150], 160);
        assert_eq!(HAIRSTYLES[151], 166);
        assert_eq!(HAIRSTYLES[212], 227);
        // The independent sum of the seven RebuildList ranges.
        assert_eq!(
            HAIRSTYLES.iter().sum::<i32>(),
            1275 + 1260 + 745 + 785 + 6228 + 1360 + 12183
        );
    }

    #[test]
    fn cloth_styles_and_gender_tables_match_the_source() {
        // `_validClothStyles` (`:58`) and `ID/PlayerVariantID.cs:20`.
        assert_eq!(VALID_CLOTH_STYLES, [0, 2, 1, 3, 8, 9, 7, 5, 6, 4]);
        assert!(is_male(0) && is_male(1) && is_male(2) && is_male(3) && is_male(8) && is_male(10));
        assert!(!is_male(9) && !is_male(7) && !is_male(5) && !is_male(6) && !is_male(4));
        // `_defaultHairstylesForClothStyle` (`:60-72`).
        assert_eq!(default_hairstyle_for_cloth_style(0), Some(0));
        assert_eq!(default_hairstyle_for_cloth_style(2), Some(1));
        assert_eq!(default_hairstyle_for_cloth_style(1), Some(12));
        assert_eq!(default_hairstyle_for_cloth_style(3), Some(2));
        assert_eq!(default_hairstyle_for_cloth_style(8), Some(28));
        assert_eq!(default_hairstyle_for_cloth_style(9), Some(68));
        assert_eq!(default_hairstyle_for_cloth_style(7), Some(18));
        assert_eq!(default_hairstyle_for_cloth_style(5), Some(22));
        assert_eq!(default_hairstyle_for_cloth_style(6), Some(81));
        assert_eq!(default_hairstyle_for_cloth_style(4), Some(5));
        assert_eq!(default_hairstyle_for_cloth_style(11), None);
    }

    #[test]
    fn layout_matches_the_source_geometry_at_1600x900() {
        let l = layout(SCREEN, 40.0);
        // Root: 500 x (380+4) at Top 220, HAlign .5 (`:186-193`).
        assert_eq!(l.root, [550.0, 220.0, 500.0, 384.0]);
        // Panel: Top 50, H 384-150-4 (`:196-204`).
        assert_eq!(l.panel, [550.0, 270.0, 500.0, 230.0]);
        // Preview: 80x80, Top -70, HAlign .5 (`:236-252`).
        assert_eq!(l.preview, [760.0, 200.0, 80.0, 80.0]);
        // Top container + PaddingTop-4 inner (`:207-215`).
        assert_eq!(l.top, [550.0, 270.0, 500.0, 50.0]);
        assert_eq!(l.top_inner, [550.0, 274.0, 500.0, 46.0]);
        // Middle: Top 50+6, H 230-70, PaddingTop 3 (`:216-225`).
        assert_eq!(l.middle, [550.0, 326.0, 500.0, 160.0]);
        assert_eq!(l.middle_inner, [550.0, 329.0, 500.0, 157.0]);
        // Separator: Width 475, Left -2.5, HAlign .5, VAlign 1 + Top 6
        // (`:770-778`) — x = 550 - 2.5 + (500-475)/2 = 560 (the plan's 562.5
        // drops the Left offset).
        assert_eq!(l.separator, [560.0, 322.0, 475.0, 4.0]);
        // Back/Create: VAlign 1 of the root + Top -45 — y = 220+384-50-45 = 509
        // (the plan's 559 is the button *bottom*; its own "604-45" arithmetic
        // skips the height subtraction). Create's HAlign 1 lands at
        // 550+500-240 = 810 — the char-select New's twin (`:1190-1197`).
        assert_eq!(l.back, [550.0, 509.0, 240.0, 50.0]);
        assert_eq!(l.create, [810.0, 509.0, 240.0, 50.0]);
    }

    #[test]
    fn category_bar_lands_the_ten_buttons() {
        // `CreateColorPicker` (`:828-833`): `Left (-240 + 48*id, 0.5)` of the
        // 500-wide top inner -> x = 560 + 48*id, y = 274 (the plan's table).
        let l = layout(SCREEN, 40.0);
        let xs: Vec<f32> = l.categories.iter().map(|c| c[0]).collect();
        assert_eq!(
            xs,
            vec![560.0, 608.0, 656.0, 704.0, 752.0, 800.0, 848.0, 896.0, 944.0, 992.0]
        );
        for c in l.categories.iter() {
            assert_eq!((c[1], c[2], c[3]), (274.0, 44.0, 44.0));
        }
    }

    #[test]
    fn info_menu_lands_the_plate_column_and_highlight() {
        let l = layout(SCREEN, 40.0);
        // The info container (padding 10 sides) inside the middle inner.
        assert_eq!(l.info_name, [560.0, 329.0, 480.0, 40.0]); // `:858-861`
        // The column: W 0.4*480-4 = 188, H 157-50 = 107, VAlign 1 (`:865-876`).
        assert_eq!(l.info_column, [560.0, 379.0, 188.0, 107.0]);
        // The highlight: W 0.6*480-8 = 280, Left -4, HAlign 1 -> right edge at
        // 1040-4 = 1036, x = 756 (the plan's 760 drops the Left).
        assert_eq!(l.info_highlight, [756.0, 379.0, 280.0, 107.0]);
        // The rows: 26.75 tall at VAlign 0 / 1/3 / 2/3 / 1 (`:889-916`).
        let h = 107.0 / 4.0;
        assert_eq!(l.difficulty_buttons[0], [560.0, 379.0, 188.0, h]);
        assert_eq!(l.difficulty_buttons[1], [560.0, 379.0 + h, 188.0, h]);
        assert_eq!(l.difficulty_buttons[2], [560.0, 379.0 + h * 2.0, 188.0, h]);
        assert_eq!(l.difficulty_buttons[3], [560.0, 379.0 + h * 3.0, 188.0, h]);
    }

    #[test]
    fn hsl_menu_lands_the_container_sliders_and_buttons() {
        let l = layout(SCREEN, 40.0);
        // `MakeHSLMenu` asks for 158, but `MaxHeight = StyleDimension.Fill`
        // clamps a child to its parent's inner height (`UIElement.cs:314-316`):
        // the middle panel's 160 minus its 3 px top padding = 157.
        assert_eq!(l.hsl, [690.0, 329.0, 220.0, 157.0]); // `:969-977`
        assert_eq!(l.hsl_panel, [690.0, 339.0, 220.0, 104.0]); // `:978-988`
        // The bars: right edge 690 + 210 - 10 = 890, centre y = 342 + 30k + 18
        // (`:1045-1055` + `UIColoredSlider.cs:66-67`).
        assert_eq!(l.hsl_sliders[0], [890.0, 360.0]);
        assert_eq!(l.hsl_sliders[1], [890.0, 390.0]);
        assert_eq!(l.hsl_sliders[2], [890.0, 420.0]);
        // The bar rects: (712, 352+30k, 178, 16).
        let (bar, hit) = hsl_slider_rects(890.0, 360.0);
        assert_eq!(bar, [712.0, 352.0, 178.0, 16.0]);
        // The hit rectangle: `(X+5-2, Y+4, W-4, H-8)` (`UIColoredSlider.cs:105-108`).
        assert_eq!(hit, [715.0, 356.0, 174.0, 8.0]);
        // Hex panel + buttons (`:992-1032`). `VAlign 1` inside the clamped
        // 157 px inner: 329 + 157 − 32 = 454.
        assert_eq!(l.hsl_hex_panel, [810.0, 454.0, 100.0, 32.0]);
        assert_eq!(l.hsl_buttons[0], [690.0, 454.0, 32.0, 32.0]);
        assert_eq!(l.hsl_buttons[1], [730.0, 454.0, 32.0, 32.0]);
        assert_eq!(l.hsl_buttons[2], [770.0, 454.0, 32.0, 32.0]);
    }

    #[test]
    fn hair_grid_lands_the_container_and_buttons() {
        let l = layout(SCREEN, 40.0);
        // The menu container: W 490 (500-10), HAlign .5, VAlign .5, Top 6
        // (`:257-264`).
        assert_eq!(l.hair_menu, [555.0, 335.0, 490.0, 157.0]);
        // The grid content: the list inner (559, 339) with 48 * 22 rows.
        assert_eq!(l.hair_grid[0], 559.0);
        assert_eq!(l.hair_grid[1], 339.0);
        assert!((l.hair_grid[2] - 464.0).abs() < 1e-4);
        assert_eq!(l.hair_grid[3], 48.0 * 22.0);
        // The buttons: `(i%10)*46 + 6`, `(i/10)*48 + 1` (`:291-302`).
        assert_eq!(hair_button(l.hair_grid, 0), [565.0, 340.0, 44.0, 44.0]);
        assert_eq!(hair_button(l.hair_grid, 9), [565.0 + 9.0 * 46.0, 340.0, 44.0, 44.0]);
        assert_eq!(hair_button(l.hair_grid, 10), [565.0, 340.0 + 48.0, 44.0, 44.0]);
        // The scrollbar: HAlign 1, Top 10, H 127 (`:274-280`).
        assert_eq!(l.hair_scrollbar, [1025.0, 345.0, 20.0, 127.0]);
    }

    #[test]
    fn hair_scrollbar_view_and_content_match_the_ui_list() {
        let l = layout(SCREEN, 40.0);
        // `UIList.UpdateScrollbar` passes `GetInnerDimensions().Height`
        // (`UIList.cs:129-136`) — the 151 px list minus the 4 px padding pair.
        assert_eq!(hair_scroll_view(&l), 143.0);
        // `_maxViewSize` = the 48-row content element (`:284-289`).
        assert_eq!(hair_scroll_max(&l), 48.0 * 22.0);
        assert_eq!(
            hair_scroll_max(&l) - hair_scroll_view(&l),
            1056.0 - 143.0,
            "ViewPosition clamps at max - view (`UIScrollbar.cs:34-38`)"
        );
        // `UIList.DrawSelf` sets `_innerList.Top = -ViewPosition`
        // (`UIList.cs:181`): row 0's Y is the grid top minus the scroll.
        assert_eq!(hair_scrolled_grid(&l, 0.0), l.hair_grid);
        assert_eq!(hair_button_scrolled(&l, 48.0, 0)[1], 340.0 - 48.0);
        assert_eq!(hair_button_scrolled(&l, 48.0, 10)[1], 388.0 - 48.0);
    }

    #[test]
    fn preview_composite_cells_take_the_gender_shift_and_arm_rows() {
        // `PlayerDrawSet.CreateCompositeData` (`PlayerDrawSet.cs:1937-2047`):
        // body 0 still uses the 9x4 composite sheets; male torso/shoulders sit
        // on rows 0/1, female on rows 2/3; the arms are `front_arm_cell` and
        // its `+2` back twin, never gender-shifted.
        assert_eq!(
            composite_preview_cells(false, 0),
            ((0, 0), (0, 1), (1, 1), (2, 0), (2, 2))
        );
        assert_eq!(
            composite_preview_cells(true, 0),
            ((0, 2), (0, 3), (1, 3), (2, 0), (2, 2))
        );
        // Row 5 (falling pose) picks front-arm cell (2,1) and back (2,3).
        assert_eq!(
            composite_preview_cells(false, 5),
            ((1, 0), (0, 1), (1, 1), (2, 1), (2, 3))
        );
        // The female torso/shirt sheets are exactly the cells this selects:
        // `Player_4_3`/`Player_4_6` hold their chest art in columns 0/1 of
        // rows 2/3, while rows 0/1 are the male layout.
        assert_eq!(composite_preview_cells(true, 0).0, (0, 2));
    }

    #[test]
    fn armor_preview_icons_are_the_five_source_item_textures() {
        // `MakeClothStylesMenu` (`UICharacterCreation.cs:348-390`).
        assert_eq!(ARMOR_BUTTON_ITEM_IDS, [271, 5660, 91, 239, 237]);
    }

    #[test]
    fn difficulty_description_wraps_at_the_uit_ext_inner_width() {
        // The wrap width and pen lift now follow the active culture
        // (`UICharacterCreation.cs:920-939`); pin English like the sibling
        // language-dependent tests do.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `UIText.InternalSetText` wraps at the highlight's inner width
        // (`UIText.cs:178`) after the 20 px side paddings.
        let l = layout(SCREEN, 40.0);
        assert_eq!(l.info_highlight, [756.0, 379.0, 280.0, 107.0]);
        assert_eq!(difficulty_wrap_width(&l), 240.0);
        // `Top 15` on a 100%-height VAlign 0.5 element, then the 2 px pen
        // lift (`UIText.cs:138`).
        assert_eq!(difficulty_text_y(&l), 392.0);
        // The compact cultures (any but EN/ZH/KO/zh-Hant) use 5 px padding and
        // a 0.9 scale (`:924-939`).
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        assert_eq!(difficulty_wrap_width(&l), 270.0);
        assert!((difficulty_text_y(&l) - (379.0 + 15.0 - 2.0 * 0.9)).abs() < 1e-4);
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn scrolled_hair_hits_follow_the_painted_rows() {
        // The grid rides `-ViewPosition` (`UIList.cs:181`), so the click and
        // hover rects must move with the painted button
        // (`PlayerDrawLayers`-style one-rect invariant).
        let l = layout(SCREEN, 40.0);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let scroll = 48.0;
        let row = hair_button_scrolled(&l, scroll, 10);
        assert_eq!(click_at_scrolled(&l, 2, centre(row), scroll), Click::Hair(HAIRSTYLES[10]));
        assert_eq!(
            hover_element_scrolled(&l, 2, centre(row), scroll),
            Some(30)
        );
        // The unscrolled hit table still reads the unscrolled grid: the same
        // point is row 0 there.
        assert_eq!(click_at(&l, 2, centre(row)), Click::Hair(HAIRSTYLES[0]));
    }

    #[test]
    fn hair_scrollbar_drags_jumps_and_wheels_like_the_source() {
        // `UIScrollbar.cs:109-143` + `UIList.ScrollWheel` (`UIList.cs:107-114`).
        let l = layout(SCREEN, 40.0);
        let view = hair_scroll_view(&l);
        let max = hair_scroll_max(&l);
        let bar = l.hair_scrollbar;
        let handle = panel::scrollbar_handle_at(bar, view, max, 0.0);
        let mut s = CreationState::new();
        s.category = 2;

        // Press the handle: `_isDragging = true`, `_dragYOffset = mouse.Y -
        // handle.Y` (`:134-135`); the first hover also fires the 12 edge
        // (`:117-119`).
        let grab = Vec2::new(handle[0] + 5.0, handle[1] + 5.0);
        assert!(hair_scroll_update(&mut s, &l, grab, true), "hover edge");
        assert!(s.hair_drag);
        assert_eq!(s.hair_scroll, 0.0);
        // Hold near the bar's bottom: `DrawSelf`'s drag derives
        // `(mouseY - inner.Y - dragYOffset) / inner.Height * maxViewSize`
        // (`:109-112`).
        let low = Vec2::new(grab.x, bar[1] + bar[3] - 8.0);
        assert!(!hair_scroll_update(&mut s, &l, low, true));
        assert!(s.hair_scroll > 0.0, "the handle followed the pointer");
        assert!(s.hair_scroll <= max - view + 1e-4);
        // Release (`:145-149`).
        assert!(!hair_scroll_update(&mut s, &l, low, false));
        assert!(!s.hair_drag);
        let dragged = s.hair_scroll;

        // A track press jumps (`:137-141`). Start from a released top view so
        // the fixed grab point is distinguishable from the scroll the drag
        // just reached (a grab at the bottom is already at the clamp).
        s.hair_scroll = 0.0;
        s.hair_drag = false;
        s.hair_mouse_was_down = false;
        let track = Vec2::new(bar[0] + 5.0, bar[1] + bar[3] - 15.0);
        assert!(!hair_scroll_update(&mut s, &l, track, true));
        assert!(s.hair_scroll > 0.0, "click-to-jump moved the view");
        assert!(dragged > 0.0, "the drag moved the view too");
        assert!(!s.hair_drag, "a track press is not a handle grab");

        // `ViewPosition -= ScrollWheelValue` over the list, one notch = 120 px
        // (`char_select::WHEEL_STEP`); the bar is an accepted target too.
        let mut w = CreationState::new();
        w.category = 2;
        let list_mid = Vec2::new(l.hair_list[0] + 20.0, l.hair_list[1] + 20.0);
        assert!(hair_wheel(&mut w, &l, list_mid, -1));
        assert_eq!(w.hair_scroll, 120.0);
        // The attached `UIScrollbar` is a sibling with no `ScrollWheel`
        // override (`UICharacterCreation.cs:273`/`:282`), so a notch over the
        // bar scrolls nothing.
        assert!(!hair_wheel(&mut w, &l, Vec2::new(bar[0] + 5.0, bar[1] + 20.0), -1));
        assert_eq!(w.hair_scroll, 120.0);
        // The 2-px list/scrollbar overlap belongs to the bar:
        // `GetElementAt` walks the children backwards (`UIElement.cs:333-344`).
        let overlap = Vec2::new(l.hair_list[0] + l.hair_list[2] - 1.0, bar[1] + 20.0);
        assert!(!hair_wheel(&mut w, &l, overlap, -1));
        assert_eq!(w.hair_scroll, 120.0);
        assert!(!hair_wheel(&mut w, &l, Vec2::new(0.0, 0.0), -1));
        // Clamp at the bottom (`UIScrollbar.cs:34-38`).
        assert!(hair_wheel(&mut w, &l, list_mid, -1000));
        assert_eq!(w.hair_scroll, max - view);
    }

    #[test]
    fn the_hair_list_clip_rect_bounds_the_grid_content() {
        // `UIList.OverflowHidden = true` (`UIList.cs:64`) plus `GetClippingRectangle`
        // reading the list's **inner** dimensions (`UIElement.cs:254`): the
        // scissor is the list rect shrunk by `SetPadding(4)` (`:271`). The grid
        // content is 48 rows (~1056 px) inside a 147 px view, so most of it is
        // clipped away — that is the C# behaviour, not a bug.
        let l = layout(SCREEN, 40.0);
        let view = super::super::uistate::inner(l.hair_list, HAIR_LIST_PADDING);
        assert_eq!(l.hair_list, [555.0, 335.0, 472.0, 151.0]);
        assert_eq!(view, [559.0, 339.0, 464.0, 143.0]);
        // The grid starts exactly at the clip rect's top-left corner (the list
        // inner is the grid's parent) and overflows the bottom by ~913 px.
        assert_eq!([l.hair_grid[0], l.hair_grid[1]], [view[0], view[1]]);
        assert!(l.hair_grid[3] > view[3], "the grid overflows the view");
        // Every row past the clip bottom is entirely invisible. 143 px of view
        // with 48 px rows fits exactly three: rows 0..=2 end at 480, and row 3
        // starts at 484 — below the 482 edge, so nothing straddles here (the
        // pixel the old break-gate worried about does not exist at the
        // 1600x900 reference).
        let view_bottom = view[1] + view[3];
        let full_rows = (0..HAIRSTYLES.len())
            .filter(|i| hair_button(l.hair_grid, *i)[1] + 44.0 <= view_bottom)
            .count();
        assert_eq!(full_rows, 30, "3 rows of 10");
        let first_hidden = hair_button(l.hair_grid, 30);
        assert_eq!(first_hidden[1], 484.0);
        assert!(first_hidden[1] >= view_bottom, "row 3 is fully clipped");
        // A row can straddle when the view is not a whole multiple of the row
        // pitch: at 1600x900 it happens to be flush, so assert the general
        // rule on a synthetic view whose bottom lands inside a row.
        let mid_row = [559.0, 339.0, 464.0, 48.0 * 3.0 + 20.0];
        let straddler = hair_button(l.hair_grid, 30);
        assert!(straddler[1] < mid_row[1] + mid_row[3]);
        assert!(straddler[1] + 44.0 > mid_row[1] + mid_row[3]);
    }

    /// K4-2: `UIElement.GetElementAt` only descends into a child whose
    /// `ContainsPoint` is true (`UIElement.cs:324-352`), and the hair buttons
    /// live under the `UIList` whose rect gates the descent (`UIList.cs:54-61`).
    /// The audit repro: at 1600x900, row 4 (button index 40) is painted at
    /// y 532-576, below the list's bottom 486; a press there, and a row above
    /// the list after scrolling, must not select an invisible hairstyle. The
    /// hover path already clips (`hover_element_scrolled`), so hit and draw
    /// now agree.
    #[test]
    fn k4_hair_clicks_outside_the_list_rect_do_not_select_rows() {
        let l = layout(SCREEN, 40.0);
        let below = Vec2::new(600.0, 575.0);
        assert!(
            below.y > l.hair_list[1] + l.hair_list[3],
            "the audit's point is below the list rect"
        );
        assert_eq!(click_at(&l, 2, below), Click::None);
        assert_eq!(hover_element(&l, 2, below), None, "hover agrees");

        // After scrolling 48 px, row 0 sits at 292-336 — above the list top
        // (335/339). It must not be selectable either.
        let above = Vec2::new(690.0, 325.0);
        assert!(
            above.y < l.hair_list[1],
            "the audit's scrolled point is above the list rect"
        );
        assert_eq!(click_at_scrolled(&l, 2, above, 48.0), Click::None);
        assert_eq!(hover_element_scrolled(&l, 2, above, 48.0), None);

        // A point inside the list still hits the painted row.
        let view = super::super::uistate::inner(l.hair_list, HAIR_LIST_PADDING);
        let inside = Vec2::new(view[0] + 10.0, view[1] + 10.0);
        assert_eq!(
            click_at(&l, 2, inside),
            Click::Hair(HAIRSTYLES[0]),
            "the first visible row is live"
        );
    }

    #[test]
    fn cloth_menu_lands_the_buttons_and_rows() {
        let l = layout(SCREEN, 40.0);
        // The buttons: `i*46 + 11/29`, `Top 0` (`:322-335`) — the plan's
        // "y = 367.5" drops the source's zero Top.
        for (i, b) in l.cloth_buttons.iter().enumerate() {
            let num2 = if i < 5 { 11.0 } else { 29.0 };
            assert_eq!(b[0], 550.0 + i as f32 * 46.0 + num2);
            assert_eq!((b[1], b[2], b[3]), (329.0, 44.0, 80.0));
        }
        assert_eq!(l.cloth_buttons[0][0], 561.0);
        assert_eq!(l.cloth_buttons[5][0], 809.0);
        // The separator: W 462, Left -3, HAlign .5, VAlign 1, Top -67 (`:441-449`).
        assert_eq!(l.cloth_separator, [566.0, 415.0, 462.0, 4.0]);
        // The armor row: Left (26, 0.5) -> x 826, VAlign 1, Top -22 -> y 414.
        assert_eq!(l.armor_buttons[0], [826.0, 423.0, 32.0, 32.0]);
        assert_eq!(l.armor_buttons[1], [895.0, 423.0, 32.0, 32.0]); // HAlign .5
        assert_eq!(l.armor_buttons[2], [860.5, 423.0, 32.0, 32.0]); // HAlign .25
        assert_eq!(l.armor_buttons[3], [929.5, 423.0, 32.0, 32.0]); // HAlign .75
        assert_eq!(l.armor_buttons[4], [964.0, 423.0, 32.0, 32.0]); // HAlign 1
        // The template row: Left (60, 0.5) -> x 860, Top 14 -> y 450.
        assert_eq!(l.template_buttons[0], [860.0, 459.0, 32.0, 32.0]);
        assert_eq!(l.template_buttons[1], [894.0, 459.0, 32.0, 32.0]);
        assert_eq!(l.template_buttons[2], [928.0, 459.0, 32.0, 32.0]);
        // The voice play button: 52x52 asks centred in the 90x50 voice row —
        // the row's `Left (-60, -0.5)` + `HAlign 1` puts it at 650
        // (`:431-440`, `:474-480`), but `MaxHeight = Fill` clamps the height to
        // the row's 50 px (`UIElement.cs:314-316`), so the centred Y is the
        // row's own top (421).
        assert_eq!(l.voice_button, [669.0, 421.0, 52.0, 50.0]);
    }

    #[test]
    fn middle_menu_maps_the_categories() {
        // `Click_*`/`SelectColorPicker` (`:1250-1275`, `:1810-1833`).
        assert_eq!(middle_for(0), MiddleMenu::Info);
        assert_eq!(middle_for(1), MiddleMenu::ClothStyles);
        assert_eq!(middle_for(2), MiddleMenu::Hairstyles);
        for id in 3..=9 {
            assert_eq!(middle_for(id), MiddleMenu::Hsl { color_id: id });
        }
        // The category texture table (`:735-741`) over the 8 `cc_colors`
        // sheets — Hair, Eye, EyeBack, Skin, Shirt, Undershirt, Pants, Shoes
        // (`assets.rs:988-997`); Skin..Shoes sit past the `EyeBack` entry.
        assert_eq!(category_texture(3), Some(0));
        assert_eq!(category_texture(4), Some(1));
        assert_eq!(category_texture(5), Some(3));
        assert_eq!(category_texture(6), Some(4));
        assert_eq!(category_texture(7), Some(5));
        assert_eq!(category_texture(8), Some(6));
        assert_eq!(category_texture(9), Some(7));
        assert_eq!(category_texture(0), None);
        assert_eq!(category_texture(1), None);
        assert_eq!(category_texture(2), None);
    }

    #[test]
    fn scaled_hsl_round_trips_the_grey_and_saturated_branches() {
        // `[0, 0, 1]` -> `hslToRgb(0, 0, 1.0)`'s zero-saturation branch
        // (`Main.cs:47895-47900`): `round(1.0 * 255) = 255` grey.
        assert_eq!(hsl_to_rgb_scaled([0.0, 0.0, 1.0]), [255, 255, 255, 255]);
        // A saturated case: `[0, 1, 0.5]` -> `hslToRgb(0, 1, 0.575)` —
        // num2 = 1, t = 0.15; red = 255, green/blue = round(0.15*255) = 38.
        assert_eq!(hsl_to_rgb_scaled([0.0, 1.0, 0.5]), [255, 38, 38, 255]);
        // `RgbToScaledHsl` inverts the 0.85 luminosity squeeze (`:2359-2365`).
        let rgb = [215u8, 90, 55, 255]; // the default hair colour
        let hsl = rgb_to_hsl_scaled(rgb);
        assert_eq!(hsl_to_rgb_scaled(hsl), rgb);
        // A grey's z is `(l - 0.15) / 0.85` with l = 128/255.
        let hsl = rgb_to_hsl_scaled([128, 128, 128, 255]);
        assert!(hsl[0].abs() < 1e-6 && hsl[1].abs() < 1e-6);
        let expected_z = (128.0 / 255.0 - 0.15) / 0.85;
        assert!((hsl[2] - expected_z).abs() < 1e-5);
    }

    #[test]
    fn hex_text_matches_gethextext() {
        // `"#" + Hex3().ToUpper()` (`:1170-1173`).
        assert_eq!(hex_text([215, 90, 55, 255]), "#D75A37");
        assert_eq!(hex_text([0, 0, 0, 255]), "#000000");
        assert_eq!(hex_text([255, 255, 255, 255]), "#FFFFFF");
    }

    #[test]
    fn hue_bar_mid_blip_computes_through_the_scaled_converter() {
        // `GetHSLSliderColorAt(Hue, 0.5)` = `ScaledHslToRgb(0.5, 1, 0.5)`
        // (`:1130`) — hue 0.5 is cyan, so the bytes are (38, 255, 255) (the
        // plan's "red-ish" note mislabels the hue wheel).
        assert_eq!(slider_blip_color(0, 0.5, [0.0; 3]), [38, 255, 255, 255]);
        // The saturation bar at the live hue reads the live axes (`:1131`).
        let hsl = [0.0, 0.5, 0.5];
        assert_eq!(
            slider_blip_color(1, 1.0, hsl),
            slider_blip_color(0, 0.0, hsl)
        );
        // The luminance bar rides `point_at` (`:1132`): 0 -> black-luminosity
        // 0.15, 1 -> white.
        assert_eq!(slider_blip_color(2, 0.0, [0.5, 1.0, 0.5]), [0, 77, 77, 255]);
        assert_eq!(slider_blip_color(2, 1.0, [0.5, 1.0, 0.5]), [255, 255, 255, 255]);
    }

    #[test]
    fn lerp_rgb_truncates_through_the_vector_space() {
        // `Color.Lerp(Black, Cyan, 0.8) * 0.5` (`UIDifficultyButton.cs:56`):
        // (0, 204, 204) then (0, 102, 102).
        assert_eq!(
            color::mul(lerp_rgb([0, 0, 0, 255], [0, 255, 255, 255], 0.8), 0.5),
            [0, 102, 102, 127]
        );
        // `Color.Lerp(Cyan, White, 0.7) * 0.5` (`:59`): 178.5 -> 178, then 89.
        assert_eq!(
            color::mul(lerp_rgb([0, 255, 255, 255], [255, 255, 255, 255], 0.7), 0.5),
            [89, 127, 127, 127]
        );
    }

    #[test]
    fn click_table_routes_every_control() {
        let l = layout(SCREEN, 40.0);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        // The categories (`:735-768`).
        assert_eq!(click_at(&l, 0, centre(l.categories[0])), Click::Category(0));
        assert_eq!(click_at(&l, 0, centre(l.categories[9])), Click::Category(9));
        // Back/Create (`:1187`, `:1200`).
        assert_eq!(click_at(&l, 0, centre(l.back)), Click::Back);
        assert_eq!(click_at(&l, 0, centre(l.create)), Click::Create);
        // Info: the name plate and the four difficulty rows (`:863`,
        // `UIDifficultyButton.cs:67-71`).
        assert_eq!(click_at(&l, 0, centre(l.info_name)), Click::Name);
        assert_eq!(click_at(&l, 0, centre(l.difficulty_buttons[0])), Click::Difficulty(3));
        assert_eq!(click_at(&l, 0, centre(l.difficulty_buttons[1])), Click::Difficulty(0));
        assert_eq!(click_at(&l, 0, centre(l.difficulty_buttons[2])), Click::Difficulty(1));
        assert_eq!(click_at(&l, 0, centre(l.difficulty_buttons[3])), Click::Difficulty(2));
        // Hairstyles: the first grid cell is hair 0 (`UIHairStyleButton.cs:66-70`).
        assert_eq!(click_at(&l, 2, centre(hair_button(l.hair_grid, 0))), Click::Hair(0));
        assert_eq!(click_at(&l, 2, centre(hair_button(l.hair_grid, 12))), Click::Hair(12));
        // K4-2: a row below the list's rect is not hittable; scrolling it into
        // the list makes the same row clickable (`UIElement.GetElementAt`).
        let hidden = hair_button(l.hair_grid, 70);
        assert!(
            hidden[1] > l.hair_list[1] + l.hair_list[3],
            "row 70 starts below the list"
        );
        assert_eq!(click_at(&l, 2, centre(hidden)), Click::None);
        let scroll = hidden[1] - l.hair_list[1];
        assert_eq!(
            click_at_scrolled(&l, 2, centre(hair_button_scrolled(&l, scroll, 70)), scroll),
            Click::Hair(51)
        );
        // ClothStyles: the buttons map through `_validClothStyles` (`:1284-1287`).
        assert_eq!(click_at(&l, 1, centre(l.cloth_buttons[0])), Click::ClothStyle(0));
        assert_eq!(click_at(&l, 1, centre(l.cloth_buttons[5])), Click::ClothStyle(9));
        assert_eq!(click_at(&l, 1, centre(l.cloth_buttons[9])), Click::ClothStyle(4));
        // ClothStyles: the template Copy/Paste/Randomize row (`:396-430`).
        assert_eq!(click_at(&l, 1, centre(l.template_buttons[0])), Click::CopyTemplate);
        assert_eq!(click_at(&l, 1, centre(l.template_buttons[1])), Click::PasteTemplate);
        assert_eq!(click_at(&l, 1, centre(l.template_buttons[2])), Click::RandomizePlayer);
        // The HSL menu's rows drag, they do not click; the hex Copy/Paste/
        // Randomize buttons do (`:1006-1032`).
        assert_eq!(click_at(&l, 3, centre([712.0, 352.0, 178.0, 16.0])), Click::None);
        assert_eq!(click_at(&l, 3, centre(l.hsl_buttons[0])), Click::CopyHex);
        assert_eq!(click_at(&l, 3, centre(l.hsl_buttons[1])), Click::PasteHex);
        assert_eq!(click_at(&l, 3, centre(l.hsl_buttons[2])), Click::RandomizeColor);
    }

    /// W4-g22 DOC-SWEEP witness — the creator's per-site click cues
    /// (`UICharacterCreation.cs`): the four category handlers play 12
    /// (`:1266`/`:1279`/`:1288`/`:1297`), the cloth variant plays 12
    /// (`:1315`); the five live armour handlers play 12 too (`:533-600`,
    /// `Click::Armor`). Only the unported voice prev/next/play sites stay
    /// census-only (`None`).
    #[test]
    fn doc_sweep_category_and_cloth_clicks_play_12() {
        for id in CATEGORY_IDS {
            assert_eq!(click_cue(Click::Category(id)), Some(12), "category {id}");
        }
        for style in VALID_CLOTH_STYLES {
            assert_eq!(click_cue(Click::ClothStyle(style)), Some(12), "style {style}");
        }
        // The naming pair plays 10 (`:1661`/`:1670`), Back plays 11
        // (`GoBack`, `:1212`), the hex clipboard pair plays 12
        // (`:1333`/`:1339`).
        assert_eq!(click_cue(Click::Name), Some(10));
        assert_eq!(click_cue(Click::Create), Some(10));
        assert_eq!(click_cue(Click::Back), Some(11));
        assert_eq!(click_cue(Click::CopyHex), Some(12));
        assert_eq!(click_cue(Click::PasteHex), Some(12));
        // The template pair (`:1410`/`:1416`), the two randomizers
        // (`:1547`/`:1781`) and the difficulty rows
        // (`UIDifficultyButton.cs:84`) all play 12.
        assert_eq!(click_cue(Click::CopyTemplate), Some(12));
        assert_eq!(click_cue(Click::PasteTemplate), Some(12));
        assert_eq!(click_cue(Click::RandomizePlayer), Some(12));
        assert_eq!(click_cue(Click::RandomizeColor), Some(12));
        for d in DIFFICULTY_IDS {
            assert_eq!(click_cue(Click::Difficulty(d)), Some(12), "difficulty {d}");
        }
        // The hair buttons (`UIHairStyleButton.cs:82`).
        assert_eq!(click_cue(Click::Hair(0)), Some(12));
        assert_eq!(click_cue(Click::Hair(51)), Some(12));
        // A dead click is silent.
        assert_eq!(click_cue(Click::None), None);
    }

    /// W4-g22 DOC-SWEEP witness — the hover census: every sounding element
    /// answers a stable id, silent space answers `None`, and the hair grid
    /// clips to the list view (`UIHairStyleButton.DrawSelf` only runs for
    /// drawn buttons).
    #[test]
    fn doc_sweep_hover_elements_answer_stable_ids() {
        let l = layout(SCREEN, 40.0);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert_eq!(hover_element(&l, 0, centre(l.categories[3])), Some(3));
        assert_eq!(hover_element(&l, 0, centre(l.back)), Some(10));
        assert_eq!(hover_element(&l, 0, centre(l.create)), Some(11));
        assert_eq!(hover_element(&l, 0, centre(l.info_name)), Some(400));
        assert_eq!(hover_element(&l, 0, centre(l.difficulty_buttons[1])), Some(13));
        assert_eq!(hover_element(&l, 2, centre(hair_button(l.hair_grid, 0))), Some(20));
        assert_eq!(hover_element(&l, 1, centre(l.cloth_buttons[0])), Some(300));
        assert_eq!(hover_element(&l, 1, centre(l.template_buttons[2])), Some(322));
        assert_eq!(hover_element(&l, 3, centre(l.hsl_buttons[0])), Some(330));
        // A far-outside-the-view hair cell is clipped (row 20 sits ~961 px
        // down the unscrolled grid, the view is 119 tall).
        assert_eq!(hover_element(&l, 2, centre(hair_button(l.hair_grid, 200))), None);
        // The preview and the panel border are silent.
        assert_eq!(hover_element(&l, 0, centre(l.preview)), None);
        // c22139: the middle container (y 326..486) gates its children
        // (`UIElement.GetElementAt`), so the template row's bottom 5 px
        // (486..491) is dead to both hover and click in the C#.
        let below_middle = Vec2::new(878.0, 488.0);
        assert_eq!(hover_element(&l, 1, below_middle), None);
        assert_eq!(click_at_scrolled(&l, 1, below_middle, 0.0), Click::None);
    }

    /// W4-g22 DOC-SWEEP witness — the HSL bars' two cue latches
    /// (`UIColoredSlider.cs:136`/`:85`): the hover enter plays one 12,
    /// staying hovered is silent, the held drag plays one more 12, holding
    /// the drag is silent, release re-arms the usage latch, exit re-arms
    /// the hover latch.
    #[test]
    fn doc_sweep_hsl_hover_and_usage_latches() {
        let mut s = CreationState::new();
        s.category = 3;
        // Hover enter on bar 0: one cue.
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], false), 1);
        // Still hovered, no button: silent.
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], false), 0);
        // The drag starts (the update latched hsl_grab = 1): one more cue.
        s.hsl_grab = 1;
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], true), 1);
        // Held drag: silent.
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], true), 0);
        // Release: the usage latch re-arms; the hover stays latched.
        s.hsl_grab = 0;
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], false), 0);
        s.hsl_grab = 1;
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], true), 1);
        // Exit: both latches clear; re-enter plays again.
        s.hsl_grab = 0;
        assert_eq!(hsl_slider_cues(&mut s, [false, false, false], false), 0);
        assert_eq!(hsl_slider_cues(&mut s, [true, false, false], false), 1);
        // A locked bar suppresses its peers: `GetUsageLevel` is 2 while another
        // bar holds `CurrentLockedSlider` (`UISliderBase.cs:17-29`), so
        // `DrawSelf` clears `flag2` (`UIColoredSlider.cs:61-64`) and
        // `DrawValueBar` clears `flag` (`:139-143`). On the live path only the
        // locked bar can be highlighted/aimed, so hovering bar 0 while bar 1
        // is locked (`hsl_grab = 2`) emits no hover cue on bar 0 and no
        // drag/usage cue before the locked frame. Expecting 2 from a hand-fed
        // `[true, true, false]` would pin an unreachable state.
        let l = layout(SCREEN, 40.0);
        let (_, hit1) = hsl_slider_rects(l.hsl_sliders[1][0], l.hsl_sliders[1][1]);
        let on1 = Vec2::new(hit1[0] + hit1[2] * 0.5, hit1[1] + 1.0);
        let mut s = CreationState::new();
        s.category = 3;
        // Latch frame on bar 1: only the aimed bar lights; the hover enter
        // ticks once and the usage tick waits (`:87-90`, `:104-107`).
        let h = hsl_sliders_update(&l, &mut s, on1, true);
        assert_eq!(h, [false, true, false]);
        assert_eq!(s.hsl_grab, 2);
        assert_eq!(hsl_slider_cues(&mut s, h, true), 1);
        // Locked frame: the first usage tick fires, holding it is silent.
        let h = hsl_sliders_update(&l, &mut s, on1, true);
        assert_eq!(h, [false, true, false]);
        assert_eq!(hsl_slider_cues(&mut s, h, true), 1);
        assert_eq!(hsl_slider_cues(&mut s, h, true), 0);
        // Pointer moved onto bar 0 while still held: bar 0 stays usageLevel 2
        // (`:61-64`, `:139-143`), so no highlight and no hover cue.
        let (_, hit0) = hsl_slider_rects(l.hsl_sliders[0][0], l.hsl_sliders[0][1]);
        let on0 = Vec2::new(hit0[0] + hit0[2] * 0.5, hit0[1] + 1.0);
        let h = hsl_sliders_update(&l, &mut s, on0, true);
        assert_eq!(h, [false, true, false]);
        assert_eq!(hsl_slider_cues(&mut s, h, true), 0);
        // Release clears the lock (`:50-52`); the bare hover on bar 0 takes
        // over and re-arms the hover tick (`:143-151`).
        let h = hsl_sliders_update(&l, &mut s, on0, false);
        assert_eq!(h, [true, false, false]);
        assert_eq!(s.hsl_grab, 0);
        assert_eq!(hsl_slider_cues(&mut s, h, false), 1);
    }

    /// W4-g22 DOC-SWEEP witness — the census-only 888 sites: the seven
    /// armor handlers play 12 with their exact assignments (the
    /// Formal/Swimming gender split), the voice-pitch click plays 12, the
    /// gamepad Back plays 12 off-Info / 11 on Info.
    #[test]
    fn doc_sweep_armor_voice_and_gamepad_back_census() {
        for b in 0..7 {
            assert_eq!(armor_click_cue(b), 12, "armor button {b}");
        }
        assert_eq!(armor_assignment(0, true), (0, 0, 0));
        assert_eq!(armor_assignment(1, true), (92, 83, 79));
        assert_eq!(armor_assignment(2, false), (91, 82, 78));
        assert_eq!(armor_assignment(3, true), (4704, 4705, 4706));
        assert_eq!(armor_assignment(4, false), (5660, 551, 552));
        assert_eq!(armor_assignment(5, true), (239, 240, 241));
        assert_eq!(armor_assignment(5, false), (3478, 3479, 0));
        assert_eq!(armor_assignment(6, true), (237, 3785, 5649));
        assert_eq!(armor_assignment(6, false), (237, 5646, 5647));
        // MENU-FINAL census correction: only five handlers are subscribed
        // (`:355/:362/:369/:376/:383`); the layout order maps to census ids
        // [None, Hallowed, Silver, Formal, Swimming]. Gold (1) / Funeral (3)
        // are dead handlers. The Swimming female alone carries the flipper.
        assert_eq!(ARMOR_LAYOUT_HANDLERS, [0, 4, 2, 5, 6]);
        for b in 0..7 {
            for male in [true, false] {
                let want = if b == 6 && !male { 208 } else { 0 };
                assert_eq!(armor_assignment_accessory(b, male), want, "{b}/{male}");
            }
        }
        assert_eq!(voice_pitch_click_cue(), 12);
        assert_eq!(back_button_usage_cue(0), 11, "CharInfo falls to GoBack");
        for c in 1..=9 {
            assert_eq!(back_button_usage_cue(c), 12, "category {c}");
        }
    }

    #[test]
    fn alt_gender_reference_swaps_every_variant() {
        // `PlayerVariantID.Sets.AltGenderReference` (`ID/PlayerVariantID.cs:21`).
        for v in 0..=11 {
            let other = alt_gender_reference(v);
            assert_eq!(alt_gender_reference(other), v, "involution for {v}");
            assert_ne!(is_male(v), is_male(other), "gender flips for {v}");
        }
    }

    #[test]
    fn parse_hex_color_matches_gethexcolor() {
        // `GetHexColor` (`:1764-1777`): the hex bytes through `RgbToScaledHsl`.
        assert_eq!(
            parse_hex_color("#D75A37"),
            Some(rgb_to_hsl_scaled([215, 90, 55, 255]))
        );
        // A bare string parses too (`uint.TryParse`).
        assert_eq!(parse_hex_color("FFFFFF"), Some(rgb_to_hsl_scaled([255, 255, 255, 255])));
        // Empty, over-long and non-hex strings all fail `TryParse`.
        assert_eq!(parse_hex_color(""), None);
        assert_eq!(parse_hex_color("#"), None);
        assert_eq!(parse_hex_color("1234567"), None);
        assert_eq!(parse_hex_color("ZZZZZZ"), None);
        assert_eq!(parse_hex_color("0x1"), None);
    }

    #[test]
    fn paste_hex_lands_on_the_selected_colour_category() {
        // `Click_PasteHex` (`:1337-1347`) through `ApplyPendingColor`'s picker
        // switch (`:1137-1163`).
        let mut draft = NewPlayerDraft::new();
        assert!(paste_hex(&mut draft, 3, "#D75A37").is_some());
        assert_eq!(draft.hair_color, hsl_to_rgb_scaled(parse_hex_color("#D75A37").unwrap()));
        // A junk clipboard is a no-op (`GetHexColor` returned false).
        assert!(paste_hex(&mut draft, 4, "not a colour").is_none());
        assert_eq!(draft.eye_color, NewPlayerDraft::new().eye_color);
        // A non-colour category cannot take a colour (`ApplyPendingColor`'s
        // default): nothing changes.
        assert!(paste_hex(&mut draft, 1, "#FFFFFF").is_some());
        assert_eq!(draft.skin_variant, 0);
    }

    #[test]
    fn randomize_player_follows_the_c_sharp_draw_order() {
        // Re-derive the expected draft from a second `UnifiedRandom` seeded
        // identically, following `Click_RandomizePlayer` (`:1567-1679`) step
        // for step — this pins the draw order and the consumed count.
        let seed = 0x5EED_1234;
        let mut reference = UnifiedRandom::new(seed);
        let hair = HAIRSTYLES[reference.next_max(HAIRSTYLES.len() as i32) as usize];
        let mut eye = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        while eye[0] as i32 + eye[1] as i32 + eye[2] as i32 > 300 {
            eye = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        }
        let mut num = reference.next_range(60, 120) as f32 * 0.01;
        if num > 1.0 {
            num = 1.0;
        }
        let mut skin = [255u8; 4];
        skin[0] = (reference.next_range(240, 255) as f32 * num) as u8;
        skin[1] = (reference.next_range(110, 140) as f32 * num) as u8;
        skin[2] = (reference.next_range(75, 110) as f32 * num) as u8;
        let hair_color = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        let shirt = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        let undershirt = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        let pants = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        let shoe = hsl_to_rgb_scaled(random_color_vector(&mut reference));
        let mut skin_variant =
            VALID_CLOTH_STYLES[reference.next_max(VALID_CLOTH_STYLES.len() as i32) as usize];
        // W4-e10 — the voice draw lands the field (`:1593-1597`): the gender
        // default from the PRE-hair-remap variant, then the Next(2) override.
        let mut voice_variant = if is_male(skin_variant) { 1 } else { 2 };
        if reference.next_max(2) == 0 {
            voice_variant = 3;
        }
        let male = !FEMALE_HAIR_CASES.contains(&(hair + 1));
        if male != is_male(skin_variant) {
            skin_variant = alt_gender_reference(skin_variant);
        }

        let mut rng = UnifiedRandom::new(seed);
        let mut draft = NewPlayerDraft::new();
        let mut hair_picked = false;
        randomize_player(&mut rng, &mut draft, &mut hair_picked);

        assert_eq!(draft.hair, hair);
        assert_eq!(draft.eye_color, eye);
        assert_eq!(draft.skin_color, skin);
        assert_eq!(draft.hair_color, hair_color);
        assert_eq!(draft.shirt_color, shirt);
        assert_eq!(draft.undershirt_color, undershirt);
        assert_eq!(draft.pants_color, pants);
        assert_eq!(draft.shoe_color, shoe);
        assert_eq!(draft.skin_variant, skin_variant);
        assert_eq!(draft.voice_variant, voice_variant);
        // `_lastSelectedHairstyle = player.hair` (`:1573`).
        assert!(hair_picked);
        // The streams end on the same raw sample — same number/order of draws.
        assert_eq!(rng.peek(), reference.peek());
        // The landed values are always in the screen's tables.
        assert!(HAIRSTYLES.contains(&draft.hair));
        assert!(VALID_CLOTH_STYLES.contains(&draft.skin_variant));
        assert!(VALID_VOICE_STYLES.contains(&draft.voice_variant));
    }

    #[test]
    fn player_template_round_trips_through_the_paste_path() {
        // `GetPlayerTemplateValues` (`:1377-1427`) -> `Click_PastePlayerTemplate`
        // (`:1435-1532`). The colour re-write is the documented
        // `RgbToScaledHsl` -> `ScaledHslToRgb` composition (not an exact
        // identity for arbitrary bytes), so the expectation is that same
        // composition.
        let mut source = NewPlayerDraft::new();
        source.hair = 30;
        source.skin_variant = 5;
        source.hair_color = [10, 200, 30, 255];
        source.eye_color = [1, 2, 3, 255];
        source.skin_color = [200, 100, 50, 255];
        source.shirt_color = [12, 34, 56, 255];
        source.undershirt_color = [200, 0, 200, 255];
        source.pants_color = [5, 5, 250, 255];
        source.shoe_color = [90, 90, 90, 255];

        let json = player_template(&source);
        // The source keys survive, indented (`Formatting.Indented`).
        assert!(json.contains("\"version\": 1"));
        assert!(json.contains("\"hairStyle\": 30"));
        assert!(json.contains("\"clothingStyle\": 5"));
        assert!(json.contains("\"hairColor\": \"#0AC81E\""));
        // It parses as JSON (nothing else would survive a real paste).
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());

        let mut pasted = NewPlayerDraft::new();
        let mut hair_picked = false;
        assert!(apply_player_template(&mut pasted, &mut hair_picked, &json));
        assert_eq!(pasted.hair, 30);
        assert_eq!(pasted.skin_variant, 5);
        assert!(hair_picked);
        let compose = |c: [u8; 4]| hsl_to_rgb_scaled(rgb_to_hsl_scaled(c));
        assert_eq!(pasted.hair_color, compose(source.hair_color));
        assert_eq!(pasted.eye_color, compose(source.eye_color));
        assert_eq!(pasted.skin_color, compose(source.skin_color));
        assert_eq!(pasted.shirt_color, compose(source.shirt_color));
        assert_eq!(pasted.undershirt_color, compose(source.undershirt_color));
        assert_eq!(pasted.pants_color, compose(source.pants_color));
        assert_eq!(pasted.shoe_color, compose(source.shoe_color));
    }

    #[test]
    fn apply_player_template_tolerates_prose_and_rejects_bad_forms() {
        // `value.Substring(value.IndexOf("{")) ... LastIndexOf("}")`
        // (`:1420-1431`): surrounding prose is stripped.
        let mut draft = NewPlayerDraft::new();
        let mut picked = false;
        assert!(apply_player_template(
            &mut draft,
            &mut picked,
            "sure! {\"Version\": 1, \"HairStyle\": 51, \"ClothingStyle\": 5} there",
        ));
        assert_eq!(draft.hair, 51); // key lower-cased (`:1436-1440`)
        assert_eq!(draft.skin_variant, 5);
        assert!(picked);

        // No `{` (or no `}`) -> nothing (`:1420-1431`).
        let mut a = NewPlayerDraft::new();
        assert!(!apply_player_template(&mut a, &mut false, "no object here"));
        assert!(!apply_player_template(&mut a, &mut false, "{\"version\": 1"));
        assert_eq!(a, NewPlayerDraft::new());

        // A non-numeric `version` aborts the whole paste (`:1441-1444`).
        let mut b = NewPlayerDraft::new();
        assert!(!apply_player_template(
            &mut b,
            &mut false,
            "{\"version\": \"one\", \"hairStyle\": 51}",
        ));
        assert_eq!(b.hair, 0);

        // Values outside the tables are dropped, the rest still lands
        // (`:1445-1469`).
        let mut c = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut c,
            &mut false,
            "{\"version\": 1, \"hairStyle\": 99999, \"clothingStyle\": 6}",
        ));
        assert_eq!(c.hair, 0);
        assert_eq!(c.skin_variant, 6);

        // Malformed JSON is swallowed (`catch`, `:1529-1531`).
        let mut d = NewPlayerDraft::new();
        assert!(!apply_player_template(&mut d, &mut false, "{not json}"));
        assert_eq!(d, NewPlayerDraft::new());

        // c22136/c22137: Newtonsoft's reader (`:1453`) accepts `//` and
        // `/* */` comments, single-quoted strings/keys, unquoted keys and
        // trailing commas; the paste path normalises them first.
        let mut e = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut e,
            &mut false,
            "{\n // patch\n version: 1, 'hairStyle': 51, \"clothingStyle\": 5, }",
        ));
        assert_eq!(e.hair, 51);
        assert_eq!(e.skin_variant, 5);
        let mut f = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut f,
            &mut false,
            "{/* c */\"version\": 1, \"hairStyle\": 7, \"shirtColor\": \"#112233\",}",
        ));
        assert_eq!(f.hair, 7);
        assert_eq!(f.shirt_color, hsl_to_rgb_scaled(rgb_to_hsl_scaled([0x11, 0x22, 0x33, 255])));
    }

    #[test]
    fn tooltip_table_mirrors_the_draw_chain() {
        assert_eq!(tooltip_for(HoverTarget::Category(0)), Some(crate::lang::text("UI.PlayerCreateCategoryInfo")));
        assert_eq!(tooltip_for(HoverTarget::Category(1)), Some(crate::lang::text("UI.PlayerCreateCategoryBodyStyle")));
        assert_eq!(tooltip_for(HoverTarget::Category(2)), Some(crate::lang::text("UI.PlayerCreateCategoryHairStyle")));
        assert_eq!(tooltip_for(HoverTarget::Category(3)), Some(crate::lang::text("UI.PlayerCreateCategoryHairColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(4)), Some(crate::lang::text("UI.PlayerCreateCategoryEyeColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(5)), Some(crate::lang::text("UI.PlayerCreateCategorySkinColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(6)), Some(crate::lang::text("UI.PlayerCreateCategoryShirtColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(7)), Some(crate::lang::text("UI.PlayerCreateCategoryUndershirtColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(8)), Some(crate::lang::text("UI.PlayerCreateCategoryPantsColor")));
        assert_eq!(tooltip_for(HoverTarget::Category(9)), Some(crate::lang::text("UI.PlayerCreateCategoryShoesColor")));
        assert_eq!(
            tooltip_for(HoverTarget::CopyHex),
            Some(crate::lang::text("UI.CopyColorToClipboard"))
        );
        assert_eq!(
            tooltip_for(HoverTarget::PasteHex),
            Some(crate::lang::text("UI.PasteColorFromClipboard"))
        );
        assert_eq!(tooltip_for(HoverTarget::RandomizeColor), Some(crate::lang::text("UI.RandomizeColor")));
    }

    #[test]
    fn preview_anchor_matches_get_player_position() {
        // `UICharacter.cs:122-130`: TL + (W/2 - 10, H/2 - 21) — the no-pet
        // anchor. `preview_anchor` serves the fresh-player previews (creation
        // screen, cloth-style cells: `UICharacter.NoPets`, `:51`); the 59x58
        // char-select card builds a real saved player (`UICharacterListItem.
        // cs:67`), whose `_petProjectiles` can be non-empty (`PreparePetProjectiles`,
        // `:55-66`), so its anchor is `preview_anchor_with_pet` and the -10 X
        // branch is live for cards. For the 80x80 preview at (760, 200):
        // (790, 219). The plan's "(785, 208.5)" multiplies the hitbox half by
        // the sprite scale and centres on the element, which is not what the
        // source computes.
        assert_eq!(preview_anchor([760.0, 200.0, 80.0, 80.0]), [790.0, 219.0]);
        // The 59x58 card preview no-pet anchor (the pet case is the next test).
        assert_eq!(preview_anchor([0.0, 0.0, 59.0, 58.0]), [19.5, 8.0]);
    }

    #[test]
    fn animation_row_follows_the_global_time() {
        // `(int)(time / 0.07) % 14 + 6` (`UICharacter.cs:92`): rows 6..=19.
        assert_eq!(animated_frame_row(0.0), 6);
        assert_eq!(animated_frame_row(0.07), 7);
        assert_eq!(animated_frame_row(0.07 * 14.0), 6);
        assert_eq!(animated_frame_row(0.07 * 27.0), 19);
    }

    // --- W4-d81 batch 7: UICharacter (row 16) + UICharacterNameButton (row 18) --
    // Written in code-only mode — NOT RUN here. Hand-derived from
    // `UICharacter.cs:55-142`, `UICharacterNameButton.cs:36-131`,
    // `Utils.cs:2839-2855`.

    #[test]
    fn the_pet_preview_branch_gates_shifts_and_places() {
        // `PreparePetProjectiles` (`:55-66`): visible + non-air misc0 -> the
        // shoot id; hidden or air -> no dummy.
        assert_eq!(preview_pet_shoot(false, false, 268), Some(268));
        assert_eq!(preview_pet_shoot(true, false, 268), None); // hideMisc[0]
        assert_eq!(preview_pet_shoot(false, true, 268), None); // IsAir
        // `GetPlayerPosition` (`:122-130`): the base anchor, then -10 x with a
        // pet. The 59x58 card box anchors (19.5, 8) -> (9.5, 8).
        assert_eq!(preview_anchor_with_pet([0.0, 0.0, 59.0, 58.0], false), [19.5, 8.0]);
        assert_eq!(preview_anchor_with_pet([0.0, 0.0, 59.0, 58.0], true), [9.5, 8.0]);
        // `DrawPets` (`:139`): + (0, 42) + (20, 0) + (0, -petHeight). A 30 px
        // pet at the unshifted anchor lands (39.5, 20).
        assert_eq!(preview_pet_position([19.5, 8.0], 30.0), [39.5, 20.0]);
        // The held-item swap (`:116-119`): blank (0) draws, the item restores.
        assert_eq!(preview_held_item_swap(3507), (0, 3507));
        // The ctor size (`:43-44`).
        assert_eq!(UI_CHARACTER_SIZE, [59.0, 58.0]);
    }

    #[test]
    fn the_name_plate_offsets_and_empty_pick_match_set_contents() {
        // The ctor size + initial value offset (`:36-37`, `:56`).
        assert_eq!(NAME_BUTTON_SIZE, [400.0, 40.0]);
        assert_eq!(NAME_VALUE_LEFT_INITIAL, 150.0);
        // `SetContents` (`:98`): title inner width + DistanceFromTitleToOption
        // (20 default `:32`; the seed plate passes 29, `UIWorldCreation.cs:270`).
        assert_eq!(name_value_left(40.0, 20.0), 60.0);
        assert_eq!(name_value_left(40.0, 29.0), 69.0);
        // The empty pick (`:88-97`): null/empty -> empty text Gray, else White.
        assert_eq!(name_value_display("", "Empty name."), ("Empty name.", true));
        assert_eq!(name_value_display("Bob", "Empty name."), ("Bob", false));
    }

    #[test]
    fn trim_display_drops_characters_then_the_ellipsis() {
        // `TrimLastCharacter` (`Utils.cs:3015-3018`, surrogate check
        // `:3008-3011`) pops one UTF-16 unit without splitting a pair — a Rust char pop.
        assert_eq!(trim_last_character("abc"), "ab");
        assert_eq!(trim_last_character("a"), "");
        assert_eq!(trim_last_character("ab😀"), "ab"); // the pair goes whole
        // `TrimDisplayIfOverElementDimensions` (`UICharacterNameButton.cs:110-135`)
        // with a 10 px/char
        // metric: element right 100, text left 0, padding 27 -> the text may
        // reach 73. "abcdefgh" (80) drops to "abcdefg" (70 <= 73), then one
        // more + "…" -> "abcdef…".
        let measure = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(trim_display_to_fit("abcdefgh", 100.0, 0.0, 27.0, measure), "abcdef…");
        // Already fitting: unchanged, no ellipsis (`flag` stays false).
        assert_eq!(trim_display_to_fit("abc", 100.0, 0.0, 27.0, measure), "abc");
        // Exactly at the edge (right == right - padding) does NOT trim (`>`).
        assert_eq!(trim_display_to_fit("abcdefg", 97.0, 0.0, 27.0, measure), "abcdefg");
        // The seed plate's 40 padding (`UIWorldCreation.cs:746`): limit 60,
        // "abcdefg" (70) -> "abcdef" (60 <= 60) -> "abcde…".
        assert_eq!(trim_display_to_fit("abcdefg", 100.0, 0.0, 40.0, measure), "abcde…");
    }

    // --- W4-d81 batch 8: UIClothStyleButton (census row 19) ---------------------
    // Written in code-only mode — NOT RUN here. Hand-derived from
    // `UIClothStyleButton.cs:37-108`, `UICharacter.cs:43-44`.

    #[test]
    fn the_cloth_style_button_centres_its_preview_and_swaps_the_variant() {
        // The ctor size (`:37-38`).
        assert_eq!(CLOTH_STYLE_SIZE, [44.0, 80.0]);
        // The 59x58 `UICharacter` at HAlign/VAlign 0.5 (`UICharacter.cs:43-44`,
        // `UIClothStyleButton.cs:42-46`) is clamped to the button's inner width
        // by the default `MaxWidth = StyleDimension.Fill` (`UIElement.cs:33,
        // 317-322`): over the first button (560, 335, 44, 80) the resolved
        // rect is 44x58 at (560, 346) — not the 59-wide overhang rect
        // (552.5, 346, 59, 58).
        assert_eq!(
            cloth_style_preview_rect([560.0, 335.0, 44.0, 80.0]),
            [560.0, 346.0, 44.0, 58.0]
        );
        // The Draw swap (`:52-62`): draw as the style id, restore the real one.
        assert_eq!(cloth_style_draw_variant(4, 0), (0, 4));
        // The selected rim compares the REAL variant (`:81`).
        assert!(cloth_style_is_selected(4, 4));
        assert!(!cloth_style_is_selected(4, 0));
        // Hover animates the preview, mouse-out freezes it (`:100`, `:107`).
        assert!(cloth_style_preview_animated(true));
        assert!(!cloth_style_preview_animated(false));
    }

    // --- Bug 15: the Style/Hair icon cells + the variant-aware preview ---------
    // Hand-derived from `Initializers/PlayerDataInitializer.cs:10-141`,
    // `Initializers/AssetInitializer.cs:155-158`,
    // `TextureAssets.cs:693`, `UIHairStyleButton.cs:55-77`,
    // `PlayerDrawHeadSet.cs:82-155`, `PlayerDrawHeadLayers.cs:46-59,370-382`,
    // `UICharacterCreation.cs:60-77,615-635`.

    #[test]
    fn player_texture_source_follows_the_copy_variant_chains() {
        // Variant 0 owns every piece it lists (`LoadStarterMale`, `:45-49`).
        for part in 0..=15u8 {
            assert_eq!(player_texture_source(0, part), 0, "variant 0 part {part}");
        }
        // Sticker/Gangster male copy variant 0 and replace only their own
        // pieces (`:55-63`).
        for v in [1u8, 2] {
            for &part in assets::PLAYER_VARIANT_PIECES[v as usize] {
                assert_eq!(player_texture_source(v, part), v, "v{v} owns {part}");
            }
            assert_eq!(player_texture_source(v, 0), 0, "v{v} inherits the head");
            assert_eq!(player_texture_source(v, 3), 0, "v{v} inherits the torso");
        }
        // The female body is variant 4 (`CopyVariant(4,0)` + `LoadVariant`,
        // `:79-84`); 5/6/7/9 copy 4, so their untouched body parts resolve to
        // 4 while their own coats resolve to themselves (`:89-108`).
        assert_eq!(player_texture_source(4, 3), 4);
        assert_eq!(player_texture_source(4, 10), 4);
        assert_eq!(player_texture_source(4, 0), 0);
        for v in [5u8, 6, 7, 9] {
            for &part in assets::PLAYER_VARIANT_PIECES[v as usize] {
                assert_eq!(player_texture_source(v, part), v, "v{v} owns {part}");
            }
            assert_eq!(player_texture_source(v, 3), 4, "v{v} inherits the torso");
            assert_eq!(player_texture_source(v, 5), 4, "v{v} inherits the under-skin");
        }
        // Coat male (`:68`) and dress male (`:74`) copy the base and own 14.
        assert_eq!(player_texture_source(3, 14), 3);
        assert_eq!(player_texture_source(8, 14), 8);
        assert_eq!(player_texture_source(3, 7), 0);
        // Every part the creation preview draws resolves to an OWNER so the
        // chain never asks for an unlisted file. Part 15 is the eyelid strip
        // the preview draws right after the eyes (`PlayerDrawLayers.cs:2642-
        // 2671`); variants 1-9 inherit `Player_0_15`.
        for v in 0..=9u8 {
            for part in [0u8, 1, 2, 3, 5, 6, 7, 10, 11, 12, 13, 15] {
                let src = player_texture_source(v, part);
                assert!(
                    assets::PLAYER_VARIANT_PIECES[src as usize].contains(&part),
                    "v{v} part {part} -> v{src} which does not own it"
                );
            }
        }
        // Out-of-table variants fall back to the base sheet.
        assert_eq!(player_texture_source(200, 0), 0);
    }

    /// `LoadDisplayDollMale`/`LoadDisplayDollFemale`
    /// (`PlayerDataInitializer.cs:115-124`/`:131-140`): the nine alias parts
    /// are ONE shared asset `Players[10, 2]`, so the lookup name for variants
    /// 10 and 11 is the packed `Player_10_2` sheet (the atlas packs no alias
    /// pixel copies) while the non-alias parts keep their own names.
    #[test]
    fn display_doll_alias_parts_resolve_to_the_shared_piece_two_sheet() {
        for part in assets::PLAYER_DISPLAY_DOLL_ALIAS_PARTS {
            assert_eq!(player_part_sheet_name(10, part), "Player_10_2", "v10 part {part}");
            assert_eq!(player_part_sheet_name(11, part), "Player_10_2", "v11 part {part}");
        }
        // Variant 10's own non-alias sheets (`LoadVariant(10, {0,2,3,5,7,9,10})`).
        for part in [0u8, 3, 5, 7, 9, 10] {
            assert_eq!(player_part_sheet_name(10, part), format!("Player_10_{part}"));
        }
        // Variant 11's own sheets (`LoadVariant(11, {3,5,7,9,10})`).
        for part in [3u8, 5, 7, 9, 10] {
            assert_eq!(player_part_sheet_name(11, part), format!("Player_11_{part}"));
        }
        // Part 14 stays the inherited base empty slot; other variants are untouched.
        assert_eq!(player_part_sheet_name(10, 14), "Player_0_14");
        assert_eq!(player_part_sheet_name(11, 14), "Player_0_14");
        assert_eq!(player_part_sheet_name(0, 2), "Player_0_2");
        assert_eq!(player_part_sheet_name(4, 4), "Player_4_4");
        assert_eq!(player_part_sheet_name(5, 3), "Player_4_3");
    }

    #[test]
    fn hairstyle_sheet_names_map_the_zero_based_index_to_the_file_number() {
        // `TextureAssets.PlayerHair[i] = Images/Player_Hair_{i+1}`
        // (`AssetInitializer.cs:155-158`; `Length = 228`, `TextureAssets.cs:693`).
        assert_eq!(hair_sheet_name(0).as_deref(), Some("Player_Hair_1"));
        assert_eq!(hair_sheet_name(51).as_deref(), Some("Player_Hair_52"));
        assert_eq!(hair_sheet_name(163).as_deref(), Some("Player_Hair_164"));
        assert_eq!(hair_sheet_name(227).as_deref(), Some("Player_Hair_228"));
        assert_eq!(hair_sheet_name(228), None);
        assert_eq!(hair_sheet_name(-1), None);
    }

    #[test]
    fn hair_button_head_rect_lands_the_draw_player_head_frame() {
        // `DrawPlayerHead` at the button centre + (-5,-5)
        // (`UIHairStyleButton.cs:55,74`), BoringSetup's (-6,-4) and the 42-px
        // player height / 56-px frame / headVect origin
        // (`PlayerDrawHeadSet.cs:147-155`): top-left = button + (1,3).
        assert_eq!(
            hair_head_rect([560.0, 335.0, 44.0, 44.0]),
            [561.0, 338.0, 40.0, 56.0]
        );
        assert_eq!(
            hair_head_rect([565.0, 340.0, 44.0, 44.0]),
            [566.0, 343.0, 40.0, 56.0]
        );
    }

    #[test]
    fn cloth_cells_auto_assign_the_default_hair_and_face_the_gender() {
        // `TryAutoAssigningHair` (`:629-635`): the default only while no hair
        // was selected; `_lastSelectedHairstyle` (`RecordThatHairWasSelected`,
        // `:306-309`) closes the gate.
        assert_eq!(cloth_style_preview_hair(0, false, 3), 2); // style 3 -> hair 2
        assert_eq!(cloth_style_preview_hair(51, false, 3), 2);
        assert_eq!(cloth_style_preview_hair(51, true, 3), 51);
        // The live draft gets the same auto-assignment in the draw
        // (`PreparePreview_Main`, `:615-621`).
        let mut d = NewPlayerDraft::new();
        d.skin_variant = 4; // StarterFemale -> default hair 5 (`:60-72`)
        preview_hair(&mut d, false);
        assert_eq!(d.hair, 5);
        let mut d = NewPlayerDraft::new();
        d.hair = 12;
        preview_hair(&mut d, true);
        assert_eq!(d.hair, 12, "a picked hair is never overridden");
        // `PreparePreview_ClothStyle`'s direction (`:624`): male styles face
        // right, female styles mirror.
        assert!(!cloth_style_flip(0));
        assert!(!cloth_style_flip(1));
        assert!(!cloth_style_flip(3));
        assert!(cloth_style_flip(4));
        assert!(cloth_style_flip(7));
        assert!(cloth_style_flip(9));
    }

    #[test]
    fn slider_drag_latches_updates_and_releases() {
        let l = layout(SCREEN, 40.0);
        let mut state = CreationState::new();
        state.category = 3; // HairColor -> the HSL menu.
        select_color_picker(&mut state, 3);
        let before = state.draft.hair_color;
        // A press outside the bars latches nothing.
        hsl_sliders_update(&l, &mut state, Vec2::new(10.0, 10.0), true);
        assert_eq!(state.hsl_grab, 0);
        assert_eq!(state.draft.hair_color, before);
        // Pressing in the hue bar latches row 1; the write waits for the lock
        // to be held on the NEXT pass (`UIColoredSlider.cs:90-107`).
        let (_, hit) = hsl_slider_rects(l.hsl_sliders[0][0], l.hsl_sliders[0][1]);
        let mid = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        hsl_sliders_update(&l, &mut state, mid, true);
        assert_eq!(state.hsl_grab, 1);
        assert_eq!(state.draft.hair_color, before, "the latch frame writes nothing");
        // Holding and sliding right of the bar clamps to 1. Hue 1.0 through
        // `Main.hue2rgb` does NOT wrap to red: `c2 = 1.0` fails `c > 1` and
        // reads `t1` — the byte triple is (215, 55, 55) for the default
        // saturation/luminosity, not (255, 90, 55).
        let far = Vec2::new(hit[0] + hit[2] + 40.0, hit[1] + 1.0);
        hsl_sliders_update(&l, &mut state, far, true);
        assert_eq!(state.hsl_grab, 1);
        assert_eq!(state.draft.hair_color, [215, 55, 55, 255]);
        // Releasing clears the latch and freezes the colour.
        let frozen = state.draft.hair_color;
        hsl_sliders_update(&l, &mut state, far, false);
        assert_eq!(state.hsl_grab, 0);
        hsl_sliders_update(&l, &mut state, mid, false);
        assert_eq!(state.draft.hair_color, frozen);
        // The saturation row over the default skin colour.
        let mut state = CreationState::new();
        state.category = 5; // Skin
        select_color_picker(&mut state, 5);
        let before = state.draft.skin_color;
        let (_, hit1) = hsl_slider_rects(l.hsl_sliders[1][0], l.hsl_sliders[1][1]);
        let mid1 = Vec2::new(hit1[0] + hit1[2] * 0.5, hit1[1] + 1.0);
        hsl_sliders_update(&l, &mut state, mid1, true);
        assert_eq!(state.hsl_grab, 2);
        assert_eq!(state.draft.skin_color, before, "the latch frame writes nothing");
        hsl_sliders_update(&l, &mut state, mid1, true);
        assert_ne!(state.draft.skin_color, before);
        // rgbToHsl(255,125,90) = (0.035354, 1, 0.67647); sat -> 0.5 gives
        // `hslToRgb(0.035354, 0.5, 0.67647)` = (214, 149, 131).
        assert_eq!(state.draft.skin_color, [214, 149, 131, 255]);
    }

    #[test]
    fn slider_value_divides_over_the_hit_rect_and_clamps() {
        let hit = [100.0, 0.0, 174.0, 8.0];
        assert!((hsl_slider_value(hit, 187.0) - 0.5).abs() < 1e-6); // `:130-133`
        assert_eq!(hsl_slider_value(hit, 100.0), 0.0);
        assert_eq!(hsl_slider_value(hit, 274.0), 1.0);
        assert_eq!(hsl_slider_value(hit, 50.0), 0.0);
        assert_eq!(hsl_slider_value(hit, 500.0), 1.0);
    }

    #[test]
    fn difficulty_tables_map_the_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `MakeInfoMenu` (`:848-967`; difficulty buttons `:891-919`) +
        // `UpdateDifficultyDescription` (`:969-988`) — the build order is Journey, Classic, Mediumcore,
        // Hardcore; the description index is the difficulty byte.
        assert_eq!(DIFFICULTY_IDS, [3, 0, 1, 2]);
        assert_eq!(DIFFICULTY_COLORS[0], [0, 255, 255, 255]);
        assert_eq!(DIFFICULTY_COLORS[1], uistate::MC_COLOR);
        assert_eq!(DIFFICULTY_COLORS[2], uistate::HC_COLOR);
        assert_eq!(DIFFICULTY_COLORS[3], uistate::CREATIVE_MODE_COLOR);
        // K4-1: the live draw reads the table by difficulty id. Row 0 is
        // Journey (id 3) — creative pink, not the old `DIFFICULTY_COLORS[0]`
        // cyan; Classic keeps cyan, Mediumcore mc, Hardcore hc.
        assert_eq!(difficulty_row_color(0), uistate::CREATIVE_MODE_COLOR);
        assert_eq!(difficulty_row_color(1), [0, 255, 255, 255]);
        assert_eq!(difficulty_row_color(2), uistate::MC_COLOR);
        assert_eq!(difficulty_row_color(3), uistate::HC_COLOR);
        assert_eq!(
            difficulty_descriptions(0),
            "Classic characters drop money on death."
        );
        assert_eq!(
            difficulty_descriptions(2),
            "Hardcore characters die for good."
        );
        assert!(difficulty_descriptions(3).starts_with("Journey characters"));
    }

    #[test]
    fn lookups_default_leaves_every_creation_sheet_none() {
        // Review Focus 7: the draw helpers guard every sheet, so the default
        // set renders the chrome blank without panicking.
        let lookups = assets::Lookups::default();
        assert!(lookups.cc_color_character.is_none());
        assert!(lookups.cc_panel.is_none());
        assert!(lookups.cc_colors.iter().all(|s| s.is_none()));
    }

    // --- W4-e10: the voice picker ---------------------------------------------

    #[test]
    fn w4_e10_voice_tables_match_the_id_sets() {
        // `_validVoiceStyles` (`:74`) = `PlayerVoiceID.VariantOrder`
        // (`ID/PlayerVoiceID.cs:14`); the icon colours `Sets.Colors` (`:11`).
        assert_eq!(VALID_VOICE_STYLES, [1, 2, 3]);
        assert_eq!(VOICE_ICON_COLORS[0], [255, 255, 255, 255]); // White default
        assert_eq!(VOICE_ICON_COLORS[1], [100, 149, 237, 255]); // CornflowerBlue
        assert_eq!(VOICE_ICON_COLORS[2], [255, 105, 180, 255]); // HotPink
        assert_eq!(VOICE_ICON_COLORS[3], [50, 205, 50, 255]); // LimeGreen
    }

    #[test]
    fn w4_e10_cycle_voice_style_wraps_the_variant_order() {
        // `Main.CycleVoiceStyle` (`Main.cs:53826-53844`): ±1 wraps modulo 3
        // with the negative fix; an absent variant starts at index 0.
        assert_eq!(cycle_voice_style(1, 1), 2);
        assert_eq!(cycle_voice_style(2, 1), 3);
        assert_eq!(cycle_voice_style(3, 1), 1);
        assert_eq!(cycle_voice_style(1, -1), 3);
        assert_eq!(cycle_voice_style(3, -1), 2);
        assert_eq!(cycle_voice_style(2, -1), 1);
        // An unhandled variant (e.g. the load-clamped 4) reads index 0.
        assert_eq!(cycle_voice_style(4, 1), 2);
        assert_eq!(cycle_voice_style(4, -1), 3);
    }

    #[test]
    fn w4_e10_voice_number_is_the_one_based_variant_index() {
        // `voiceNumber_OnUpdate` (`:712-725`).
        assert_eq!(voice_number(1), 1);
        assert_eq!(voice_number(2), 2);
        assert_eq!(voice_number(3), 3);
        assert_eq!(voice_number(4), 1); // absent -> index 0 + 1
    }

    #[test]
    fn w4_e10_update_selected_gender_auto_switches_on_a_flip() {
        // `UpdateSelectedGender` (`:1332-1356`): variant 1 -> 2 on male->female,
        // 2 -> 1 on female->male, 3 neutral; no flip leaves the variant; the
        // preview request is always true.
        let mut d = NewPlayerDraft::new();
        d.skin_variant = 0; // male
        d.voice_variant = 1;
        let mut old = true;
        assert!(update_selected_gender(&mut d, &mut old));
        assert_eq!(d.voice_variant, 1); // no flip
        // male -> female (skin 4), variant 1 -> 2.
        d.skin_variant = 4;
        assert!(update_selected_gender(&mut d, &mut old));
        assert_eq!(d.voice_variant, 2);
        assert!(!old);
        // female -> male, variant 2 -> 1.
        d.skin_variant = 0;
        assert!(update_selected_gender(&mut d, &mut old));
        assert_eq!(d.voice_variant, 1);
        assert!(old);
        // variant 3 is gender-neutral.
        d.voice_variant = 3;
        d.skin_variant = 4;
        assert!(update_selected_gender(&mut d, &mut old));
        assert_eq!(d.voice_variant, 3);
    }

    #[test]
    fn w4_e10_pitch_knob_quantizes_bankers_to_twentieths() {
        // `RemapPitchSliderKnob` (`:681-685`): `Math.Round(v*20)/20`, banker's.
        assert_eq!(remap_pitch_slider_knob(0.0), 0.0);
        assert_eq!(remap_pitch_slider_knob(1.0), 1.0);
        assert_eq!(remap_pitch_slider_knob(0.5), 0.5);
        // 0.025 * 20 = 0.5 -> banker's 0 -> 0.0; 0.075 * 20 = 1.5 -> 2 -> 0.1.
        assert_eq!(remap_pitch_slider_knob(0.025), 0.0);
        assert_eq!(remap_pitch_slider_knob(0.075), 0.1);
        assert_eq!(remap_pitch_slider_knob(0.33), 0.35); // 6.6 -> 7
    }

    #[test]
    fn w4_e10_pitch_slider_remaps_and_arms_the_debounce() {
        // `SetPitchSlider_Keyboard` (`:687-697`): 0..1 -> -1..1, the change
        // arms `_pitchChanged` + cooldown 3.
        let mut s = CreationState::new();
        assert!(set_pitch_slider(&mut s, 1.0)); // 0 -> 1.0
        assert_eq!(s.draft.voice_pitch_offset, 1.0);
        assert!(s.pitch_changed);
        assert_eq!(s.pitch_changed_cooldown, 3);
        // The same value again: no change, no re-arm flag flip.
        s.pitch_changed = false;
        assert!(!set_pitch_slider(&mut s, 1.0));
        assert!(!s.pitch_changed);
        // `GetPitchSlider` (`:699-702`) inverts: offset 1.0 -> knob 1.0.
        assert_eq!(get_pitch_slider(&s.draft), 1.0);
        assert!(set_pitch_slider(&mut s, 0.0)); // -> -1.0
        assert_eq!(s.draft.voice_pitch_offset, -1.0);
        assert_eq!(get_pitch_slider(&s.draft), 0.0);
    }

    #[test]
    fn w4_e10_voice_pitch_color_blips_match_the_remap() {
        // `GetVoicePitchColorAt` (`:704-710`): at x=0, fromValue=0.5,
        // num = Remap(.5,0,.5,0,1)*Remap(.5,.5,1,1,0) = 1*1 = 1 -> White.
        assert_eq!(voice_pitch_color_at(0.0), [255, 255, 255, 255]);
        // At x=0.125, fromValue=(0.5+0.5)%1=0 -> num=0 -> (90,90,120).
        assert_eq!(voice_pitch_color_at(0.125), [90, 90, 120, 255]);
        // c2438 — `Color.Lerp(new Color(90, 90, 120), Color.White, amount)`
        // (`UICharacterCreation.cs:709`) is XNA's byte-space lerp:
        // `(byte)(a + (b - a) * amount)`. At x=0.26242, amount = 0.592592537,
        // blue = 120 + 135 * amount = 200, where the old vector-space
        // `lerp_rgb` came back one ulp low at 199.
        assert_eq!(voice_pitch_color_at(0.26242), [187, 187, 200, 255]);
    }

    #[test]
    fn w4_e10_preview_voice_runs_the_default_hurt_tail() {
        // A fresh draft (variant 1, pitch 0, male) -> Male(0.0); the pitch
        // remaps ±0.7; variant 2 -> Female, 3 -> DefaultPlayerHurt.
        let mut d = NewPlayerDraft::new();
        assert_eq!(preview_voice(&d), Some(crate::player::HurtVoice::Male(0.0)));
        d.voice_pitch_offset = 1.0;
        assert_eq!(preview_voice(&d), Some(crate::player::HurtVoice::Male(0.7)));
        d.voice_pitch_offset = -1.0;
        assert_eq!(preview_voice(&d), Some(crate::player::HurtVoice::Male(-0.7)));
        d.voice_pitch_offset = 0.0;
        d.voice_variant = 2;
        assert_eq!(preview_voice(&d), Some(crate::player::HurtVoice::Female(0.0)));
        d.voice_variant = 3;
        assert_eq!(
            preview_voice(&d),
            Some(crate::player::HurtVoice::Style("DefaultPlayerHurt", 0.0))
        );
        // An unhandled variant falls through silently (`:38701-38712`).
        d.voice_variant = 4;
        assert_eq!(preview_voice(&d), None);
    }

    #[test]
    fn w4_e10_play_voice_preview_latches_once_per_frame() {
        // `PlayVoicePreview` (`:1539-1549`): the first request plays, the rest
        // are swallowed until the per-frame clear (`:178`).
        let mut s = CreationState::new();
        assert!(play_voice_preview(&mut s));
        assert!(!play_voice_preview(&mut s));
        s.played_voice_preview = false; // the Update head clear
        assert!(play_voice_preview(&mut s));
    }

    #[test]
    fn w4_e10_voice_row_layout_matches_the_csharp_rects() {
        // Hand-derived from `MakeClothStylesMenu` (`:431-517`) over the
        // 1600x900 screen: the voice row (650,421,90,50), the play button
        // (669,421,52,50 — its 52 px height clamps to the row's 50), prev/next
        // (650/708,430,32,32), the pitch element (705,461,90,0 — its 187 width
        // clamps to the 90-px `MaxWidth = Fill` parent, `UIElement.cs:33`) and
        // its bar/hit (`UIColoredSlider.cs:85,117-121`).
        let l = layout(SCREEN, 0.0);
        assert_eq!(l.voice_button, [669.0, 421.0, 52.0, 50.0]);
        assert_eq!(l.voice_prev, [650.0, 430.0, 32.0, 32.0]);
        assert_eq!(l.voice_next, [708.0, 430.0, 32.0, 32.0]);
        assert_eq!(l.voice_pitch, [705.0, 461.0, 90.0, 0.0]);
        let (bar, hit) = voice_pitch_rects(l.voice_pitch);
        assert_eq!(bar, [607.0, 471.0, 178.0, 16.0]);
        assert_eq!(hit, [610.0, 475.0, 174.0, 8.0]);
    }

    #[test]
    fn w4_e10_voice_clicks_route_the_picker() {
        // `click_at` over the ClothStyles menu: prev/next/play/pitch.
        let l = layout(SCREEN, 0.0);
        let at = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        assert_eq!(click_at(&l, 1, at(l.voice_prev)), Click::VoicePrev);
        assert_eq!(click_at(&l, 1, at(l.voice_next)), Click::VoiceNext);
        assert_eq!(click_at(&l, 1, at(l.voice_button)), Click::VoicePlay);
        // The pitch `UIColoredSlider` has no Height (`:505-517`), so its
        // element rect is 0 px tall and `Click_VoicePitch` can never fire; the
        // bar only drives the draw-side drag latches.
        let (_, hit) = voice_pitch_rects(l.voice_pitch);
        assert_eq!(click_at(&l, 1, at(hit)), Click::None);
        // The voice row is only live over ClothStyles (category 1); over
        // Info that point falls on the overlapping Mediumcore difficulty
        // row (the two menus share the column, `UIElement.GetElementAt`'s
        // tree walk only sees the live page).
        assert_eq!(click_at(&l, 0, at(l.voice_button)), Click::Difficulty(1));
    }

    #[test]
    fn k4_back_create_latch_restores_point_eight() {
        // `FadedMouseOut` (`UICharacterCreation.cs:1258-1262`): before the
        // first hover-out the pair keeps the `UIPanel` ctor's `*0.7`; once
        // hovered, every idle frame restores `*0.8`.
        let mut ever = false;
        let initial = fat_style_for_hover_latch(&mut ever, false);
        assert_eq!(initial.bg, uistate::TEXT_PANEL_BG);
        assert!(!ever);
        let over = fat_style_for_hover_latch(&mut ever, true);
        assert_eq!(over.bg, uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT);
        assert!(ever);
        let after = fat_style_for_hover_latch(&mut ever, false);
        assert_eq!(after.bg, uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT);
        // The hover-out restore must be the XNA-truncated `(63,82,151)*0.8`.
        assert_eq!(uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT, [50, 65, 120, 204]);
    }

    #[test]
    fn k4_hair_grid_staggers_one_frame_per_button() {
        // `SkipRenderingContent(i)` (`UICharacterCreation.cs:299`) and the
        // decrement in `UIHairStyleButton.DrawSelf` (`:65-69`): button `i`
        // draws its head on menu frame `i + 1`.
        assert!(hair_head_visible(1, 0));
        assert!(!hair_head_visible(1, 1));
        assert!(!hair_head_visible(5, 5));
        assert!(hair_head_visible(6, 5));
    }

    #[test]
    fn k4_difficulty_description_centres_its_widest_line() {
        // `UIText.TextOriginX .5` (`UIText.cs:84,154`) inside the highlight's
        // culture-dependent padding (`UICharacterCreation.cs:921-939`); pin
        // English (20 px) like the sibling language-dependent tests do.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = layout(SCREEN, 0.0);
        let max_line = 100.0;
        let x = difficulty_description_x(&l, max_line);
        assert!((x - (756.0 + 20.0 + (240.0 - max_line) * 0.5)).abs() < 1e-4);
        // A full-width line lands on the inner-left edge.
        assert_eq!(difficulty_description_x(&l, 240.0), 776.0);
        // The compact cultures centre inside the 5 px padded 270 px inner box.
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        assert_eq!(difficulty_description_x(&l, 270.0), 761.0);
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn k4_voice_number_right_aligns_inside_the_button() {
        // `HAlign 1, Left -12` with element width == measured text
        // (`UICharacterCreation.cs:494-498` + `UIText.cs:188`).
        assert_eq!(voice_number_x([669.0, 420.0, 52.0, 52.0], 8.0), 701.0);
        assert_eq!(voice_number_x([669.0, 420.0, 52.0, 52.0], 4.0), 705.0);
    }

    #[test]
    fn k4_armor_row_clicks_and_cues_route_the_five_buttons() {
        // `MakeClothStylesMenu`'s `_previewArmorButton[0..4]` (`:348-390`) in
        // layout order, each `EquipArmor*` playing 12 (`:532-599`).
        let l = layout(SCREEN, 0.0);
        let at = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        for (k, rect) in l.armor_buttons.iter().enumerate() {
            let click = click_at(&l, 1, at(*rect));
            assert_eq!(click, Click::Armor(k));
            assert_eq!(click_cue(click), Some(12), "armour button {k}");
        }
        // Layout order maps through the handler census; Hallowed is handler 4,
        // Silver 2, Formal 5, Swimming 6 and None 0.
        assert_eq!(ARMOR_LAYOUT_HANDLERS, [0, 4, 2, 5, 6]);
        assert_eq!(armor_assignment(ARMOR_LAYOUT_HANDLERS[4], false), (237, 5646, 5647));
    }

    #[test]
    fn k4_select_color_picker_seeds_the_retained_hsl() {
        // `SelectColorPicker` (`:1834-1859`): every colour picker click
        // re-seeds `_currentColorHSL` from that category's colour. Dragging
        // hue then rewrites only X; Y/Z keep the seed instead of being
        // re-derived from the quantised RGB.
        let l = layout(SCREEN, 0.0);
        let mut s = CreationState::new();
        s.category = 5; // Skin
        select_color_picker(&mut s, 5);
        assert_eq!(s.color_hsl, rgb_to_hsl_scaled(s.draft.skin_color));
        let seeded = s.color_hsl;
        let (_, hit) = hsl_slider_rects(l.hsl_sliders[0][0], l.hsl_sliders[0][1]);
        let drag = Vec2::new(hit[0] + hit[2] * 0.75, hit[1] + 1.0);
        // The first pass latches (`:104-107`); the second, already locked
        // pass writes (`:90`).
        hsl_sliders_update(&l, &mut s, drag, true);
        assert_eq!(s.hsl_grab, 1);
        assert_eq!(s.color_hsl, seeded, "the latch frame writes nothing");
        hsl_sliders_update(&l, &mut s, drag, true);
        assert!((s.color_hsl[0] - 0.75).abs() < 1e-6);
        assert_eq!(s.color_hsl[1], seeded[1]);
        assert_eq!(s.color_hsl[2], seeded[2]);
    }

    #[test]
    fn w4_e10_pitch_drag_writes_the_offset_and_debounces_the_preview() {
        // `voice_pitch_update` over the ClothStyles menu: the press frame only
        // latches (`UIColoredSlider.cs:104-107`), the next locked frame writes
        // the offset and plays the usage Menu_Tick; the 3-tick debounce then
        // fires the preview once.
        let l = layout(SCREEN, 0.0);
        let mut s = CreationState::new();
        s.category = 1; // ClothStyles
        let (_, hit) = voice_pitch_rects(l.voice_pitch);
        let mid = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        // First held frame: the latch + the hover-edge Menu_Tick (`:136`). The
        // bar's midpoint is 0.5 -> offset 0.0, the draft default — no change,
        // so the debounce does not arm yet.
        let cues = voice_pitch_update(&l, &mut s, mid, true);
        assert!(s.pitch_grab);
        assert!(cues.menu_tick, "the hover edge plays its 12");
        assert_eq!(s.draft.voice_pitch_offset, 0.0); // mid -> 0.5 -> 0.0
        assert!(!s.pitch_changed);
        // The debounce counts down over the next updates; the preview fires
        // only if the offset actually changed. Drag to the right end.
        let far = Vec2::new(hit[0] + hit[2] + 40.0, hit[1] + 1.0);
        // The first LOCKED frame writes and plays the one usage tick
        // (`:90-97`); `SetPitchSlider_Keyboard` re-arms the cooldown
        // unconditionally (`UICharacterCreation.cs:691`), so the preview fires
        // once the drag stops.
        let held = voice_pitch_update(&l, &mut s, far, true);
        assert!(held.menu_tick, "the first locked frame plays the usage tick");
        assert_eq!(s.draft.voice_pitch_offset, 1.0);
        let mut preview_seen = false;
        for _ in 0..4 {
            let c = voice_pitch_update(&l, &mut s, far, false);
            preview_seen |= c.preview;
        }
        assert!(preview_seen, "the debounce fires after the drag ends (`:649-656`)");
        // Releasing clears the latch.
        voice_pitch_update(&l, &mut s, far, false);
        assert!(!s.pitch_grab);
    }

    #[test]
    fn w4_e10_template_carries_the_live_voice_pair() {
        // `GetPlayerTemplateValues` (`:1377-1427`) + the paste (`:1435-1532`).
        let mut d = NewPlayerDraft::new();
        d.voice_variant = 3;
        d.voice_pitch_offset = 0.5;
        let json = player_template(&d);
        assert!(json.contains("\"voiceStyle\": 3"));
        assert!(json.contains("\"voicePitch\": 0.5"));
        // c1155: the f32 shortest form (Newtonsoft) and CRLF indentation.
        assert!(json.contains("\r\n"), "Json.NET indented output uses CRLF");
        let mut d3 = NewPlayerDraft::new();
        d3.voice_pitch_offset = 0.3;
        let j3 = player_template(&d3);
        assert!(j3.contains("\"voicePitch\": 0.3"), "{j3}");
        assert!(!j3.contains("0.30000001192092896"), "no f32->f64 widening");
        let mut zero = NewPlayerDraft::new();
        zero.voice_pitch_offset = 0.0;
        assert!(player_template(&zero).contains("\"voicePitch\": 0.0"));
        let mut p = NewPlayerDraft::new();
        assert!(apply_player_template(&mut p, &mut false, &json));
        assert_eq!(p.voice_variant, 3);
        assert_eq!(p.voice_pitch_offset, 0.5);
        // An out-of-table voiceStyle is dropped (`_validVoiceStyles`), the
        // pitch still lands raw.
        let mut q = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut q,
            &mut false,
            "{\"version\": 1, \"voiceStyle\": 9, \"voicePitch\": -0.25}",
        ));
        assert_eq!(q.voice_variant, 1); // unchanged
        assert_eq!(q.voice_pitch_offset, -0.25);
    }

    #[test]
    fn a08_0289_player_template_leads_with_the_newtonsoft_type_name() {
        // `GetPlayerTemplateValues` (`UICharacterCreation.cs:1384-1424`):
        // `TypeNameHandling.All` (`:1421`) serialises the `Dictionary<string,
        // object>` root with its `$type` as the first property, ahead of
        // `version`.
        let json = player_template(&NewPlayerDraft::new());
        let first = json.lines().nth(1).unwrap_or("");
        assert_eq!(
            first.trim().trim_end_matches(','),
            "\"$type\": \"System.Collections.Generic.Dictionary`2[[System.String, mscorlib],[System.Object, mscorlib]], mscorlib\"",
            "{json}"
        );
        assert!(json.find("\"$type\"").unwrap() < json.find("\"version\"").unwrap());
        // The paste path ignores `$type` (unknown key) and still lands fields.
        let mut d = NewPlayerDraft::new();
        assert!(apply_player_template(&mut d, &mut false, &json));
    }

    #[test]
    fn a08_0290_template_accepts_newtonsoft_nonfinite_literals() {
        // `Click_PastePlayerTemplate` (`UICharacterCreation.cs:1453,1492-1497`):
        // Json.NET's `JsonTextReader` accepts bare `NaN`/`Infinity`/`-Infinity`;
        // the `(float)(double)` voicePitch read keeps them, while the other
        // fields' `(long)`/`(string)` unboxes throw and abort the paste.
        let mut d = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut d,
            &mut false,
            "{\"version\": 1, \"voicePitch\": NaN, \"hairStyle\": 51}",
        ));
        assert_eq!(d.hair, 51);
        assert!(d.voice_pitch_offset.is_nan());

        let mut i = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut i,
            &mut false,
            "{\"version\": 1, \"voicePitch\": Infinity, \"clothingStyle\": 5}",
        ));
        assert_eq!(i.skin_variant, 5);
        assert_eq!(i.voice_pitch_offset, f32::INFINITY);

        let mut n = NewPlayerDraft::new();
        assert!(apply_player_template(
            &mut n,
            &mut false,
            "{\"version\": 1, \"voicePitch\": -Infinity}",
        ));
        assert_eq!(n.voice_pitch_offset, f32::NEG_INFINITY);

        // A non-finite literal in a `(string)` colour field aborts after the
        // earlier fields (C# casts a boxed double to string and throws).
        let mut bad = NewPlayerDraft::new();
        assert!(!apply_player_template(
            &mut bad,
            &mut false,
            "{\"version\": 1, \"hairStyle\": 51, \"voicePitch\": NaN, \"shirtColor\": NaN}",
        ));
        assert_eq!(bad.hair, 51);
        assert!(bad.voice_pitch_offset.is_nan());
        assert_eq!(bad.shirt_color, NewPlayerDraft::new().shirt_color);

        // A non-finite literal in a `(long)` field aborts before it lands.
        let mut bad_hair = NewPlayerDraft::new();
        assert!(!apply_player_template(
            &mut bad_hair,
            &mut false,
            "{\"version\": 1, \"hairStyle\": NaN}",
        ));
        assert_eq!(bad_hair.hair, 0);
    }

    // --- S04: the character-creation preview against C# 1.4.6.2 ---------------
    // c2429/c2430/c2431/c2432/c2433/c2434/c2437/c2442. Hand-derived from
    // `PlayerDrawLayers.cs:590-629,1779-1791,3640-3740,4208-4216,4251-4264`,
    // `Player.cs:36112-36150,36167-36187,37516-37759`,
    // `PlayerDrawSet.cs:370-385,1756-1757,1795`, `ID/ArmorIDs.cs:649-651,1717-1719`,
    // `UICharacterCreation.cs:531-648`.

    #[test]
    fn s04_preview_armor_slots_apply_player_frame_set_match() {
        // `PlayerFrame` pass 1 (`ArmorSlotRequested = 1`, `Player.cs:36112-36124`)
        // + pass 2 (`ArmorSlotRequested = 2`, `:36125-36137`):
        // The Bride Dress body 191 -> legs 131 (`:37596-37598`).
        assert_eq!(preview_armor_slots(-1, 191, -1, true), (-1, 191, 131));
        assert_eq!(preview_armor_slots(-1, 191, -1, false), (-1, 191, 131));
        // `SetMatch`'s body-81 legs rewrite only applies to an empty leg slot
        // (`:37608-37613`).
        assert_eq!(preview_armor_slots(-1, 81, -1, false), (-1, 81, 169));
        assert_eq!(preview_armor_slots(-1, 81, 0, false), (-1, 81, 169));
        assert_eq!(preview_armor_slots(-1, 81, 5, false), (-1, 81, 5));
        // Gender branches in the body switch (`:37577-37594`).
        assert_eq!(preview_armor_slots(-1, 165, -1, false).2, 118);
        assert_eq!(preview_armor_slots(-1, 165, -1, true).2, 99);
        assert_eq!(preview_armor_slots(-1, 166, -1, false).2, 119);
        assert_eq!(preview_armor_slots(-1, 166, -1, true).2, 100);
        assert_eq!(preview_armor_slots(-1, 167, -1, false).2, 101);
        assert_eq!(preview_armor_slots(-1, 167, -1, true).2, 102);
        assert_eq!(preview_armor_slots(-1, 183, -1, false).2, 136);
        assert_eq!(preview_armor_slots(-1, 183, -1, true).2, 123);
        // The rest of the body switch (`:37544-37643`).
        for (body, legs) in [
            (15, 88),
            (36, 89),
            (41, 97),
            (42, 90),
            (58, 91),
            (59, 92),
            (60, 93),
            (61, 94),
            (62, 95),
            (63, 96),
            (77, 121),
            (180, 115),
            (181, 116),
            (93, 165),
            (90, 166),
            (88, 168),
            (213, 187),
            (215, 189),
            (219, 196),
            (221, 199),
            (223, 204),
            (231, 214),
            (232, 215),
            (233, 216),
            (241, 229),
            (256, 244),
        ] {
            assert_eq!(
                preview_armor_slots(-1, body, -1, false),
                (-1, body, legs),
                "body {body} -> legs {legs}"
            );
        }
        // Pass 2 legs self-match (`:37650-37757`): gender-gated rows.
        assert_eq!(preview_armor_slots(-1, -1, 83, false).2, 117);
        assert_eq!(preview_armor_slots(-1, -1, 83, true).2, 83);
        assert_eq!(preview_armor_slots(-1, -1, 132, false).2, 135);
        assert_eq!(preview_armor_slots(-1, -1, 146, false).2, 146);
        assert_eq!(preview_armor_slots(-1, -1, 146, true).2, 147);
        assert_eq!(preview_armor_slots(-1, -1, 154, false).2, 155);
        assert_eq!(preview_armor_slots(-1, -1, 154, true).2, 154);
        assert_eq!(preview_armor_slots(-1, -1, 180, true).2, 179);
        assert_eq!(preview_armor_slots(-1, -1, 180, false).2, 180);
        assert_eq!(preview_armor_slots(-1, -1, 191, true).2, 192);
        assert_eq!(preview_armor_slots(-1, -1, 197, true).2, 198);
        assert_eq!(preview_armor_slots(-1, -1, 203, true).2, 202);
        assert_eq!(preview_armor_slots(-1, -1, 208, true).2, 207);
        assert_eq!(preview_armor_slots(-1, -1, 219, true).2, 220);
        assert_eq!(preview_armor_slots(-1, -1, 232, true).2, 233);
        assert_eq!(preview_armor_slots(-1, -1, 236, true).2, 248);
        assert_eq!(preview_armor_slots(-1, -1, 249, true).2, 250);
        // Head 201 gender pair (`:37528-37538`; no mount in the preview).
        assert_eq!(preview_armor_slots(201, -1, -1, false).0, 201);
        assert_eq!(preview_armor_slots(201, -1, -1, true).0, 202);
        assert_eq!(preview_armor_slots(15, -1, -1, true).0, 15);
    }

    #[test]
    fn s04_preview_armor_items_resolve_to_the_csharp_slots() {
        // The five live `EquipArmor*` handlers (`UICharacterCreation.cs:531-613`)
        // fed through `Item` defaults + `PlayerFrame`'s SetMatch passes.
        let slots = |armor: [u16; 3], female: bool| {
            let slot_of =
                |id: u16, f: fn(&crate::itemdata::ItemDef) -> i16| -> i16 {
                    crate::registry::get(id).map_or(-1, |d| f(d))
                };
            preview_armor_slots(
                slot_of(armor[0], |d| d.head_slot),
                slot_of(armor[1], |d| d.body_slot),
                slot_of(armor[2], |d| d.leg_slot),
                female,
            )
        };
        // None (`:531-535`).
        assert_eq!(slots([0, 0, 0], false), (-1, -1, -1));
        // Gold (`:537-546`): items 92/83/79 -> slots 4/4/4.
        assert_eq!(slots([92, 83, 79], false), (4, 4, 4));
        // Silver (`:548-557`): items 91/82/78 -> slots 3/3/3.
        assert_eq!(slots([91, 82, 78], false), (3, 3, 3));
        // Funeral (`:559-568`): body 220, legs 197 -> 198 on the female body.
        assert_eq!(slots([4704, 4705, 4706], false), (233, 220, 197));
        assert_eq!(slots([4704, 4705, 4706], true), (233, 220, 198));
        // Hallowed (`:570-579`): head 289, body 24 (IncludedCapeBack -> 29),
        // legs 23.
        assert_eq!(slots([5660, 551, 552], false), (289, 24, 23));
        assert_eq!(slots([5660, 551, 552], true), (289, 24, 23));
        // Formal (`:581-596`): male 15/10/10; female The Bride Dress body 191
        // -> legs 131 (`Player.cs:37596-37598`).
        assert_eq!(slots([239, 240, 241], false), (15, 10, 10));
        assert_eq!(slots([3478, 3479, 0], true), (190, 191, 131));
        // Swimming (`:598-613`).
        assert_eq!(slots([237, 3785, 5649], false), (12, 199, 245));
        assert_eq!(slots([237, 5646, 5647], true), (12, 255, 243));
    }

    #[test]
    fn s04_preview_missing_hand_and_long_coat_gates_match_the_source() {
        // `PlayerDrawSet.cs:370-376`: `missingHand` bodies include the
        // Tuxedo Shirt 10, The Bride Dress 191 and Lamia Shirt 199; the
        // Hallowed body 24 and the Bikini body 255 do not.
        assert!(preview_missing_hand(10));
        assert!(preview_missing_hand(191));
        assert!(preview_missing_hand(199));
        assert!(preview_missing_hand(81));
        assert!(preview_missing_hand(213));
        assert!(!preview_missing_hand(0));
        assert!(!preview_missing_hand(24));
        assert!(!preview_missing_hand(83));
        assert!(!preview_missing_hand(255));
        let slot_of = |id: u16| crate::registry::get(id).map_or(-1, |d| d.body_slot);
        assert!(preview_missing_hand(slot_of(3785))); // Lamia Shirt -> 199
        assert!(preview_missing_hand(slot_of(3479))); // The Bride Dress -> 191
        assert!(!preview_missing_hand(slot_of(551))); // Hallowed Plate Mail -> 24
        // `DrawPlayer_15_SkinLongCoat` (`PlayerDrawLayers.cs:1779-1791`):
        // skinVar 3/7/8 with `body <= 0 || body >= ArmorIDs.Body.Count`.
        for variant in [3, 7, 8] {
            assert!(preview_skin_long_coat_visible(variant, -1));
            assert!(preview_skin_long_coat_visible(variant, 0));
            assert!(preview_skin_long_coat_visible(
                variant,
                crate::id_tables::ARMOR_BODY_COUNT as i16
            ));
            assert!(!preview_skin_long_coat_visible(variant, 24));
            assert!(!preview_skin_long_coat_visible(
                variant,
                crate::id_tables::ARMOR_BODY_COUNT as i16 - 1
            ));
        }
        for variant in [0, 1, 2, 4, 5, 6, 9] {
            assert!(!preview_skin_long_coat_visible(variant, -1));
        }
        // `PlayerDataInitializer.cs:65-75,99-103`: variants 3/7/8 own part 14.
        assert_eq!(player_texture_source(3, 14), 3);
        assert_eq!(player_texture_source(7, 14), 7);
        assert_eq!(player_texture_source(8, 14), 8);
    }

    #[test]
    fn s04_preview_included_cape_back_matches_the_body_sets() {
        // `ArmorIDs.Body.Sets.IncludedCapeBack` / `IncludedCapeBackFemale`
        // (`ID/ArmorIDs.cs:649-651`).
        assert_eq!(preview_included_cape_back(24, false), 29); // Hallowed Plate Mail
        assert_eq!(preview_included_cape_back(24, true), 29);
        assert_eq!(preview_included_cape_back(217, false), 22);
        assert_eq!(preview_included_cape_back(217, true), 23);
        assert_eq!(preview_included_cape_back(207, false), 13);
        assert_eq!(preview_included_cape_back(206, true), 12);
        assert_eq!(preview_included_cape_back(205, false), 11);
        assert_eq!(preview_included_cape_back(185, true), 17);
        // Backpack layer (`ArmorIDs.cs:1717`: 32) and tail layer (`:1719`:
        // 18/19/21) are not `Player.back` -- `PlayerFrame` routes them to
        // backpack/tail (`Player.cs:36172-36181`) and the preview draws them in
        // those layers.
        assert_eq!(preview_included_cape_back(238, false), 32);
        assert_eq!(preview_included_cape_back(96, false), 18);
        assert_eq!(preview_included_cape_back(94, true), 19);
        assert_eq!(preview_included_cape_back(80, false), 21);
        assert_eq!(
            preview_included_cape_placement(238, false),
            PreviewCapePlacement::Backpack(32)
        );
        assert_eq!(
            preview_included_cape_placement(96, false),
            PreviewCapePlacement::Tail(18)
        );
        assert_eq!(
            preview_included_cape_placement(94, true),
            PreviewCapePlacement::Tail(19)
        );
        assert_eq!(
            preview_included_cape_placement(80, false),
            PreviewCapePlacement::Tail(21)
        );
        assert_eq!(
            preview_included_cape_placement(24, false),
            PreviewCapePlacement::Back(29)
        );
        // `IncludeCapeFrontAndBack` (`ArmorIDs.cs:655-671`): bodies 85/235/236
        // get back cape 20/30/31 (`Player.cs:36195-36211`).
        assert_eq!(preview_included_cape_back(85, false), 20);
        assert_eq!(preview_included_cape_back(235, false), 30);
        assert_eq!(preview_included_cape_back(236, false), 31);
        assert_eq!(
            preview_included_cape_placement(85, true),
            PreviewCapePlacement::Back(20)
        );
        // No cape body (0 / 10 / 191).
        assert_eq!(preview_included_cape_back(0, false), -1);
        assert_eq!(preview_included_cape_back(10, false), -1);
        assert_eq!(preview_included_cape_back(191, true), -1);
        assert_eq!(
            preview_included_cape_placement(191, true),
            PreviewCapePlacement::None
        );
    }

    #[test]
    fn s04_preview_scale_pivots_on_player_centre_and_origin_scales() {
        // `DrawPlayer_ScaleDrawData` (`PlayerDrawLayers.cs:4251-4264`):
        // C = Position + Size * (0.5, 1) = anchor + (10, 42); dataPos =
        // anchor + (10, 18); origin = bodyVect = (20, 28). Top-left =
        // C + (dataPos - C) * s - origin * s = anchor + (10 - 20s, 42 - 52s).
        let anchor = preview_anchor([760.0, 200.0, 80.0, 80.0]);
        assert_eq!(anchor, [790.0, 219.0]);
        // s = 1: the old pos + (-10, -10).
        assert_eq!(preview_body_top_left(anchor, 1.0), [780.0, 209.0]);
        // s = 1.5 (MakeCharPreview): pos + (-20, -36), NOT the old (-20, -24):
        // the 12 px lower body_pos bug.
        assert_eq!(preview_body_top_left(anchor, 1.5), [770.0, 183.0]);
        assert_eq!(
            preview_body_top_left(anchor, 1.5)[1],
            anchor[1] + 42.0 - 52.0 * 1.5
        );
        // The old `18 - 28s` formula put the 1.5x body 12 px lower (`-24`).
        assert_eq!(
            (preview_body_top_left(anchor, 1.5)[1] - (anchor[1] + 18.0 - 28.0 * 1.5)).abs(),
            12.0
        );
    }

    // --- S04 follow-up clusters c2435/c2436/c2441/c2443/c2444 ----------------

    #[test]
    fn s04_preview_eyelid_draws_after_eyes_on_the_composite_shift() {
        // `DrawPlayer_21_Head_TheFace_Eyelid` (`PlayerDrawLayers.cs:2625,
        // 2642-2671`): `Players[skinVar, 15]` right after the eyes in
        // `colorHead`, `val.Frame(1, 3, 0, frameY)` with a fresh player's
        // `EyeFrameToShow = 0` (`player.rs:4404-4406`), positioned with
        // `OffsetsPlayerHeadgear[row].Y - 2` (`:2649-2650`), the same shift
        // the composite torso carries.
        let mut assets = PlayerAssets::default();
        assert!(preview_eyelid_layer(&assets, 0, 1.5, false).is_none());
        assets.eyelid = Some(BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 40.0,
            h: 168.0,
        });
        // Frame row 0 of the 3-row strip (40x168): v = [0, 1/3].
        let (off, uv) = preview_eyelid_layer(&assets, 0, 1.5, false).expect("eyelid");
        assert_eq!(off, [0.0, 0.0]); // row 0 headgear Y=2 -> shift 0
        assert_eq!(uv[0], 0.0);
        assert_eq!(uv[1], 0.0);
        assert_eq!(uv[2], 1.0);
        assert!((uv[3] - 1.0 / 3.0).abs() < 1e-6);
        // Walk-bob rows 7-9 (`OffsetsPlayerHeadgear` Y=0) lift 2 px, scaled.
        let (off7, uv7) = preview_eyelid_layer(&assets, 7, 1.5, false).expect("eyelid 7");
        assert_eq!(off7, [0.0, -3.0]);
        assert_eq!(uv7, uv, "the eyelid stays on EyeFrameToShow row 0");
        // FlipHorizontally mirrors the quad (`playerEffect`), not the row.
        let (_, uv_flip) = preview_eyelid_layer(&assets, 7, 1.5, true).expect("flip");
        assert_eq!(uv_flip, [1.0, uv[1], 0.0, uv[3]]);
        // Asset lookup: every creation variant inherits the strip (`CopyVariant`).
        for v in 0..=11u8 {
            let src = player_texture_source(v, 15);
            assert!(
                assets::PLAYER_VARIANT_PIECES[src as usize].contains(&15),
                "v{v} part 15 -> v{src} which does not own it"
            );
        }
    }

    #[test]
    fn s04_preview_hair_layers_apply_get_hair_draw_offset() {
        // `PlayerDrawLayers.cs:203,2125`: every hair layer adds
        // `drawinfo.hairOffset = GetHairDrawOffset(hair, hatHair)`
        // (`Player.cs:4538-4550`): 163 (not hatHair) -> (0, -2) * Directions,
        // 164 -> (-2, 0) * Directions; scaled by the preview scale
        // (`DrawPlayer_ScaleDrawData`, `:4251-4264`).
        let body = [770.0, 183.0];
        assert_eq!(
            preview_hair_pos(body, 163, false, false, 1.5),
            [770.0, 180.0]
        );
        // `hatHair` suppresses the 163 lift (`!hatHair && hairID == 163`).
        assert_eq!(preview_hair_pos(body, 163, true, false, 1.5), body);
        // 164 steps 2 px towards the facing: right (direction 1) is -2 x,
        // mirrored cloth-style cells (direction -1) are +2 x.
        assert_eq!(
            preview_hair_pos(body, 164, false, false, 1.5),
            [767.0, 183.0]
        );
        assert_eq!(
            preview_hair_pos(body, 164, false, true, 1.5),
            [773.0, 183.0]
        );
        // 164 also shifts under hatHair; other styles are unshifted.
        assert_eq!(
            preview_hair_pos(body, 164, true, false, 1.5),
            [767.0, 183.0]
        );
        assert_eq!(preview_hair_pos(body, 0, false, false, 1.5), body);
        // Scale 1 (the cloth-style cells): the offset is a plain 2 px.
        assert_eq!(
            preview_hair_pos(body, 163, false, false, 1.0),
            [770.0, 181.0]
        );
    }

    #[test]
    fn s04_hair_style_hover_edges_tick_twice() {
        // `UIHairStyleButton : UIImageButton` (`UIHairStyleButton.cs:9`):
        // `UIImageButton.MouseOver` plays 12 (`UIImageButton.cs:58-62`) and
        // `DrawSelf` plays 12 again on the `_hovered && !_soundedHover` edge
        // (`UIHairStyleButton.cs:43-49`) — two ticks on the enter frame.
        assert_eq!(HAIRSTYLES.len(), 213);
        assert_eq!(hover_tick_count(20), 2);
        assert_eq!(hover_tick_count(20 + 212), 2); // hair 212 -> id 232
        assert_eq!(hover_tick_count(19), 1);
        assert_eq!(hover_tick_count(20 + 213), 1);
        // c22138: hair 80 -> id 100 still ticks twice (the name plate moved
        // to id 400, outside the hair range).
        assert_eq!(hover_tick_count(100), 2);
        assert_eq!(hover_tick_count(400), 1);
        // Other creation hover ids (`hover_element_scrolled`) tick once.
        assert_eq!(hover_tick_count(10), 1); // Back FadedMouseOver
        assert_eq!(hover_tick_count(300), 1); // UIClothStyleButton
        assert_eq!(hover_tick_count(0), 1); // UIColoredImageButton category
    }

    #[test]
    fn s04_hsl_later_bars_blips_see_the_same_frame_write() {
        // `UICharacterCreation.cs:1013-1015` appends Hue, Saturation,
        // Luminance; `UIColoredSlider.DrawSelf` paints a bar's blips from
        // `GetHSLSliderColorAt` (`:1153-1159`) over the live
        // `_currentColorHSL`, then runs its `_slideKeyboardAction`
        // (`UIColoredSlider.cs:86-92`). On a Saturation drag frame the
        // Luminance blips already see the new saturation (the old port painted
        // all three from the pass-entry snapshot — one frame late).
        let l = layout(SCREEN, 0.0);
        let mut s = CreationState::new();
        s.category = 5; // Skin
        select_color_picker(&mut s, 5);
        let (_, hit1) = hsl_slider_rects(l.hsl_sliders[1][0], l.hsl_sliders[1][1]);
        let drag = Vec2::new(hit1[0] + hit1[2] * 0.25, hit1[1] + 1.0);
        // Press frame: row 2 latches, no write (`UIColoredSlider.cs:104-107`).
        assert_eq!(
            hsl_sliders_update(&l, &mut s, drag, true),
            [false, true, false]
        );
        assert_eq!(s.hsl_grab, 2);
        let before = s.color_hsl;
        // Locked frame in draw order: row 0 (hue) does not write; row 1
        // (saturation) paints from `before` then writes; row 2 (luminance)
        // paints from the already-written saturation.
        assert!(!hsl_slider_row_update(&l, &mut s, 0, 5, drag, true));
        assert_eq!(s.color_hsl, before);
        let lum_before = slider_blip_color(2, 0.5, before);
        assert!(hsl_slider_row_update(&l, &mut s, 1, 5, drag, true));
        assert!((s.color_hsl[1] - 0.25).abs() < 1e-6);
        let lum_after = slider_blip_color(2, 0.5, s.color_hsl);
        assert_ne!(lum_after, lum_before);
        assert!(!hsl_slider_row_update(&l, &mut s, 2, 5, drag, true));
    }

    #[test]
    fn s04_pitch_knob_paints_before_the_drag_write() {
        // `UIColoredSlider.DrawSelf` passes `_getStatusTextAct()` =
        // `GetPitchSlider` (`UICharacterCreation.cs:699-701`) into
        // `DrawValueBar` (`:86`) and only then runs `_slideKeyboardAction` =
        // `SetPitchSlider_Keyboard` (`:92`, `:687-697`): the knob on a locked
        // drag frame sits at the PRE-write `_pitchAmount`. `draw` snapshots
        // `get_pitch_slider` before `voice_pitch_update`.
        let l = layout(SCREEN, 0.0);
        let mut s = CreationState::new();
        s.category = 1; // ClothStyles
        let (_, hit) = voice_pitch_rects(l.voice_pitch);
        let mid = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        voice_pitch_update(&l, &mut s, mid, true); // latch frame: no write
        assert_eq!(s.draft.voice_pitch_offset, 0.0);
        let far = Vec2::new(hit[0] + hit[2] + 40.0, hit[1] + 1.0);
        // The frame's `DrawValueBar` knob value is read before the update.
        let knob_painted = get_pitch_slider(&s.draft);
        assert_eq!(knob_painted, 0.5);
        voice_pitch_update(&l, &mut s, far, true);
        assert_eq!(s.draft.voice_pitch_offset, 1.0, "the action wrote 1.0");
        assert_eq!(
            get_pitch_slider(&s.draft),
            1.0,
            "the next frame paints 1.0"
        );
        assert_ne!(knob_painted, get_pitch_slider(&s.draft));
    }

    #[test]
    fn audit4_pitch_hover_prelocks_and_debounce_ticks_before_write() {
        // `UIColoredSlider.cs:104-107` latches `CurrentLockedSlider` on an
        // aimed frame even with the button up; the next press frame still has
        // the lock (`:49-52` only clears while `!mouseLeft`), so
        // `_slideKeyboardAction` + `PlaySound(12)` run on that press frame.
        let l = layout(SCREEN, 0.0);
        let mut s = CreationState::new();
        s.category = 1; // ClothStyles
        let (_, hit) = voice_pitch_rects(l.voice_pitch);
        let mid = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        let far = Vec2::new(hit[0] + hit[2] + 40.0, hit[1] + 1.0);
        let hover = voice_pitch_update(&l, &mut s, mid, false);
        assert!(s.pitch_grab, "the hover frame pre-locks the slider");
        assert!(hover.menu_tick, "the hover edge plays its 12");
        let press = voice_pitch_update(&l, &mut s, far, true);
        assert_eq!(s.draft.voice_pitch_offset, 1.0, "the press frame writes");
        assert!(press.menu_tick, "the press frame plays the usage tick");
        // `PitchSliderUpdate` (`UICharacterCreation.cs:650-656`) ticks in
        // Update before DrawSelf's write re-arms cooldown=3 (`:692`/`:662`).
        s.pitch_changed = true;
        s.pitch_changed_cooldown = 1;
        let c = voice_pitch_update(&l, &mut s, far, true);
        assert!(c.preview, "cooldown 1 fires the pending preview on the write frame");
        assert_eq!(s.pitch_changed_cooldown, 3, "the write re-arms the cooldown");
    }

    #[test]
    fn a08_0111_vanity_wings_show_and_override_dye_on_the_card() {
        // `Player.cs:37134-37144` -> `UpdateVisibleAccessory` (`:37305-37308`)
        // sets `wings` for vanity slots 13..20; `UpdateDyes`/`UpdateItemDye`
        // (`:9674-9681`, `:9790-9793`) lets the vanity row override `cWings`.
        let mut eq = [0u16; 20];
        let mut dyes = [0u16; 10];
        let hide = [false; 10];
        // Functional Demon Wings (492, wing slot 1) in slot 3 + Red Dye 1007.
        eq[3] = 492;
        dyes[3] = 1007;
        let (wings, c_wings, _, _) = preview_wing_neck_slots(&eq, &dyes, &hide);
        assert_eq!(wings, 1);
        assert_eq!(c_wings, crate::dye::shader_id_for(1007));
        // Vanity Angel Wings (493, wing slot 2) in slot 14 + dye 1038: the
        // vanity wing replaces the functional wing's id and dye.
        eq[14] = 493;
        dyes[4] = 1038;
        let (wings, c_wings, _, _) = preview_wing_neck_slots(&eq, &dyes, &hide);
        assert_eq!(wings, 2);
        assert_eq!(c_wings, crate::dye::shader_id_for(1038));
        assert_ne!(
            crate::dye::shader_id_for(1007),
            crate::dye::shader_id_for(1038)
        );
        // A hidden functional wing keeps its dye (`UpdateItemDye` carve-out)
        // but exposes no wing id until the vanity wing supplies one.
        let mut eq_hidden = [0u16; 20];
        eq_hidden[3] = 492;
        let hide_wing = [false, false, false, true, false, false, false, false, false, false];
        let (wings, c_wings, _, _) = preview_wing_neck_slots(&eq_hidden, &dyes, &hide_wing);
        assert_eq!(wings, 0);
        assert_eq!(c_wings, crate::dye::shader_id_for(1007));
        // Vanity Cross Necklace (554, neck slot 2) folds into neck + c_neck.
        let mut eq_neck = [0u16; 20];
        eq_neck[17] = 554;
        let mut dyes_neck = [0u16; 10];
        dyes_neck[7] = 1007;
        let (_, _, neck, c_neck) = preview_wing_neck_slots(&eq_neck, &dyes_neck, &hide);
        assert_eq!(neck, 2);
        assert_eq!(c_neck, crate::dye::shader_id_for(1007));
    }

    #[test]
    fn a08_0112_preview_misc_counter_ticks_and_wraps() {
        // `UICharacter.cs:106` -> `Player.UpdateMiscCounter`
        // (`Player.cs:29538-29544`): one tick per drawn frame, wrap at 300.
        assert_eq!(preview_misc_counter(0.0), 0);
        assert_eq!(preview_misc_counter(0.5), 30);
        assert_eq!(preview_misc_counter(1.25), 75);
        assert_eq!(preview_misc_counter(5.0), 0); // 300 wraps to 0
        assert_eq!(preview_misc_counter(5.5), 30);
    }

    #[test]
    fn a08_0299_preview_hover_poses_the_jetpack_wings() {
        // `UICharacter.cs:92-94` calls `_player.WingFrame(wingFlap: false)` on
        // hover; `Player.cs:29780-29783` rests the jetpack (slot 4) on frame 3,
        // while the default arm rests every other style on 0 (`:30811-30814`).
        assert_eq!(preview_wing_frame(4, true), 3);
        assert_eq!(preview_wing_frame(4, false), 0, "static UpdateAnim skips WingFrame");
        for w in [0, 1, 2, 3, 5, 22, 28, 30, 47, 49, 50, 51] {
            assert_eq!(preview_wing_frame(w, true), 0, "slot {w} rests at 0");
        }
    }

    #[test]
    fn a08_0113_template_row_swallows_armor_button_bottom_strip() {
        // `UICharacterCreation.cs:338-405` + `UIElement.cs:330-347`: the empty
        // template-row container is appended after the armor row, so its rect
        // (860..960, 450..500) owns the lower 5 px of the armor buttons.
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = layout(SCREEN, 0.0);
        assert_eq!(l.template_row, [860.0, 450.0, 100.0, 50.0]);
        let mut state = CreationState::new();
        state.category = 1; // ClothStyles
        let in_strip = Vec2::new(911.0, 452.0);
        assert!(in_rect(in_strip, l.armor_buttons[1]));
        assert!(in_rect(in_strip, l.template_row));
        assert_eq!(click_at(&l, 1, in_strip), Click::None);
        assert_eq!(hover_element(&l, 1, in_strip), None);
        assert_eq!(hover_tooltip(&l, &state, in_strip), None);
        // Above the template row the same button still hits, hovers, tooltips.
        let upper = Vec2::new(911.0, 440.0);
        assert_eq!(click_at(&l, 1, upper), Click::Armor(1));
        assert_eq!(hover_element(&l, 1, upper), Some(341));
        assert!(hover_tooltip(&l, &state, upper).is_some());
        // The template buttons inside the container are unaffected.
        let copy = Vec2::new(
            l.template_buttons[0][0] + 10.0,
            l.template_buttons[0][1] + 10.0,
        );
        assert_eq!(click_at(&l, 1, copy), Click::CopyTemplate);
        assert_eq!(hover_element(&l, 1, copy), Some(320));
        assert!(hover_tooltip(&l, &state, copy).is_some());
    }

    #[test]
    fn a08_0285_preview_anchor_is_floored_before_scale() {
        // `PlayerDrawLayers.cs:1257`/`:1303` floor each layer anchor with
        // `(int)` before `DrawPlayer_ScaleDrawData` (`:4251-4264`), so a
        // fractional `pos` shifts the scaled art by `(floor(pos) - pos) * s`.
        let pos = [790.5, 219.5];
        assert_eq!(preview_body_top_left(pos, 1.0), [780.0, 209.0]);
        assert_eq!(preview_body_top_left(pos, 1.5), [769.75, 182.75]);
    }

    #[test]
    fn a08_0291_hover_child_zones_retick_the_parent_button() {
        // `UICharacterCreation.cs:749-761` (7 centered 26x34 `UIImageFramed`
        // children) and `:492-503` (the `UIText` corner number): `GetElementAt`
        // returns the child (`UIElement.cs:327-338`), so crossing child↔button
        // fires `UIColoredImageButton.MouseOver` 12 again
        // (`UIColoredImageButton.cs:99-104`); the child itself is silent.
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = layout(SCREEN, 0.0);
        let b = l.categories[1];
        let centre = Vec2::new(b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
        assert_eq!(hover_element(&l, 0, centre), Some(HOVER_CLOTHING_CHILD));
        let ring = Vec2::new(b[0] + 2.0, b[1] + 2.0);
        assert_eq!(hover_element(&l, 0, ring), Some(1));
        assert_eq!(hover_tick_count(HOVER_CLOTHING_CHILD), 1);
        assert_eq!(hover_tick_count(1), 1);
        // Every other category button has no child: center is the button id.
        let hair_cat = l.categories[2];
        let hair_centre = Vec2::new(hair_cat[0] + hair_cat[2] * 0.5, hair_cat[1] + 6.0);
        assert_eq!(hover_element(&l, 0, hair_centre), Some(2));

        // Voice play corner number child (width = measured text).
        let child = voice_number_rect(l.voice_button, 9.0);
        let inside = Vec2::new(child[0] + child[2] * 0.5, child[1] + child[3] * 0.5);
        assert!(in_rect(inside, l.voice_button));
        assert_eq!(
            hover_element_scrolled_with_voice(&l, 1, inside, 0.0, Some(child)),
            Some(HOVER_VOICE_NUMBER_CHILD)
        );
        // Without metrics the button rect owns the whole area (old behaviour).
        assert_eq!(
            hover_element_scrolled_with_voice(&l, 1, inside, 0.0, None),
            Some(352)
        );
        let body = Vec2::new(l.voice_button[0] + 5.0, l.voice_button[1] + 5.0);
        assert_eq!(
            hover_element_scrolled_with_voice(&l, 1, body, 0.0, Some(child)),
            Some(352)
        );
        assert_eq!(hover_tick_count(HOVER_VOICE_NUMBER_CHILD), 1);
        assert_eq!(hover_tick_count(352), 1);
    }

    #[test]
    fn a08_0292_track_press_jumps_before_the_grid_paints() {
        // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:127-145`) runs in
        // `UserInterface.Update` before `UIList.DrawSelf` reads
        // `_scrollbar.GetValue()` (`UIList.cs:179-186`): a track jump moves the
        // same frame's rows; the held-drag arm stays post-list
        // (`UIScrollbar.cs:103-113`).
        let l = layout(SCREEN, 40.0);
        let bar = l.hair_scrollbar;
        let mut s = CreationState::new();
        s.category = 2;
        let track = Vec2::new(bar[0] + 5.0, bar[1] + bar[3] - 15.0);
        hair_scroll_press(&mut s, &l, track, true);
        assert!(s.hair_scroll > 0.0, "the jump lands in the press half");
        assert!(!s.hair_drag);
        let jumped = s.hair_scroll;
        let grid = hair_scrolled_grid(&l, s.hair_scroll);
        assert_eq!(grid[1], l.hair_grid[1] - jumped);
        // The painted row at the jumped scroll is the clicked row: the list
        // gates `GetElementAt` on its own rect, so pick a row whose centre is
        // inside the visible list window at the jumped scroll.
        let (hair, row0) = HAIRSTYLES
            .iter()
            .enumerate()
            .map(|(i, hair)| (*hair, hair_button_scrolled(&l, s.hair_scroll, i)))
            .find(|(_, r)| {
                in_rect(
                    Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5),
                    l.hair_list,
                )
            })
            .expect("a hairstyle row inside the scrolled viewport");
        let row0_centre = Vec2::new(row0[0] + row0[2] * 0.5, row0[1] + row0[3] * 0.5);
        assert_eq!(
            click_at_scrolled(&l, 2, row0_centre, s.hair_scroll),
            Click::Hair(hair)
        );
        // The post-list half must not disturb a non-dragging jump (the mouse
        // is parked off the bar so the hover-edge latch stays clear).
        assert!(!hair_scroll_draw(&mut s, &l, Vec2::new(-10.0, -10.0), true));
        assert_eq!(s.hair_scroll, jumped);

        // A handle grab records the latch in the press half without moving;
        // the drag arm (post-list) then computes the same value as the combined
        // `hair_scroll_update`.
        let view = hair_scroll_view(&l);
        let max = hair_scroll_max(&l);
        let handle = panel::scrollbar_handle_at(bar, view, max, 0.0);
        let grab = Vec2::new(handle[0] + 5.0, handle[1] + 5.0);
        let mut h = CreationState::new();
        h.category = 2;
        hair_scroll_press(&mut h, &l, grab, true);
        assert!(h.hair_drag);
        assert_eq!(h.hair_scroll, 0.0, "a grab does not jump in Update");
        assert!(hair_scroll_draw(&mut h, &l, grab, true), "hover edge");
        let mut u = CreationState::new();
        u.category = 2;
        assert!(hair_scroll_update(&mut u, &l, grab, true));
        assert_eq!(h.hair_scroll, u.hair_scroll);
        assert_eq!(h.hair_drag, u.hair_drag);
    }

    /// A07-0101 - `Player.cs:37313-37316` + `:37504-37507`: the character-card
    /// preview wires `yoraiz0r_darkness` from the visible 3581 accessory fold
    /// and the head-267 helmet into `PlayerCompositeState`.
    #[test]
    fn a07_0101_card_preview_wires_yoraiz0r_darkness_from_scowl_and_head_267() {
        let src = include_str!("char_creation.rs").replace("\r\n", "\n");
        assert!(
            src.contains("s.yoraiz0r_darkness = acc.yoraiz0r_darkness || head_armor == 267;"),
            "draw_card_character arms yoraiz0r_darkness for the Extra[67] overlay"
        );
    }

    #[test]
    fn a08_0293_preview_draw_uses_cached_player_sheet_tables() {
        // A08-0293 — the cloth-style cells / hair grid / main preview must read
        // the once-resolved `Lookups` tables instead of rebuilding
        // `variant_player_assets` (860 format! + hash lookups) every frame.
        let src = include_str!("char_creation.rs").replace("\r\n", "\n");
        let block = |start_marker: &str, end_marker: &str| -> String {
            let at = src.find(start_marker).expect(start_marker);
            let rest = &src[at + 1..];
            let end = rest.find(end_marker).map_or(rest.len(), |i| i + 1);
            rest[..end].to_string()
        };
        let cloth = block("fn draw_cloth_styles_menu(", "\nfn ");
        assert!(!cloth.contains("variant_player_assets("));
        assert!(cloth.contains("variant_preview_parts("));
        assert!(cloth.contains("player_assets"));
        let hair = block("fn draw_hairstyles_menu(", "\nfn ");
        assert!(!hair.contains("variant_player_assets("));
        assert!(hair.contains("player_hair_sheets"));
        assert!(hair.contains("hair_scroll_press("));
        assert!(hair.contains("hair_scroll_draw("));
        let draw_fn = block("pub fn draw(\n", "\nfn hover_tooltip");
        assert!(!draw_fn.contains("variant_player_assets("));
        assert!(draw_fn.contains("variant_preview_parts("));
        let assets_src = include_str!("../assets.rs").replace("\r\n", "\n");
        assert!(assets_src.contains("player_sheets: (0..12u8)"));
        assert!(assets_src.contains("player_hair_sheets: (0..PLAYER_HAIR_SHEETS)"));
        assert!(assets_src.contains("player_hair_alt_sheets: (0..PLAYER_HAIR_SHEETS)"));

        // Behaviour: variant/hair mapping reads `[variant][part]` + hair tables.
        let tex = |w: f32| BgTex {
            uv: [0.0; 4],
            w,
            h: 1.0,
        };
        let mut lookups = assets::Lookups::default();
        lookups.player_sheets = vec![[None; 16]; 12];
        lookups.player_sheets[3][0] = Some(tex(11.0));
        lookups.player_sheets[11][15] = Some(tex(15.0));
        lookups.player_hair_sheets = vec![None; 228];
        lookups.player_hair_sheets[22] = Some(tex(22.0));
        lookups.player_hair_alt_sheets = vec![None; 228];
        lookups.player_hair_alt_sheets[22] = Some(tex(23.0));
        let a = variant_preview_parts(&lookups, 3, 22);
        assert_eq!(a.head, Some(tex(11.0)));
        assert_eq!(a.eyelid, None);
        assert_eq!(a.hair, Some(tex(22.0)));
        assert_eq!(a.hair_alt, Some(tex(23.0)));
        assert!(a.armor_head.is_empty(), "globals stay on the App's PlayerAssets");
        assert_eq!(variant_preview_parts(&lookups, 3, -1).hair, None);
        assert_eq!(variant_preview_parts(&lookups, 3, 9999).hair, None);
        // Variant clamp matches `variant_player_assets` (0..=11).
        assert_eq!(
            variant_preview_parts(&lookups, 99, 22).eyelid,
            Some(tex(15.0))
        );
        // Empty/default lookups never panic (doc contract).
        let empty = variant_preview_parts(&assets::Lookups::default(), 0, 0);
        assert!(empty.head.is_none() && empty.hair.is_none());
    }

    /// C0971 — child targets inside the Clothing / Voice `UIColoredImageButton`s
    /// bubble `MouseOver` to the parent (`UIElement.cs:516-527`,
    /// `UIColoredImageButton.cs:99-104`), so each ticks ONE Menu_Tick (12) when
    /// entered or crossed parent<->child, exactly like the parent button.
    #[test]
    fn a5_c0971_child_hover_targets_tick_the_parent_menu_tick() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = layout(SCREEN, 0.0);
        let b = l.categories[1];
        let centre = Vec2::new(b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
        assert_eq!(hover_element(&l, 0, centre), Some(HOVER_CLOTHING_CHILD));
        assert_eq!(hover_tick_count(HOVER_CLOTHING_CHILD), 1);
        assert_eq!(hover_tick_count(HOVER_CLOTHING_CHILD), hover_tick_count(1));
        let body = Vec2::new(l.voice_button[0] + 5.0, l.voice_button[1] + 5.0);
        assert_eq!(
            hover_element_scrolled_with_voice(
                &l,
                1,
                body,
                0.0,
                Some(voice_number_rect(l.voice_button, 9.0))
            ),
            Some(352)
        );
        let child = voice_number_rect(l.voice_button, 9.0);
        let inside = Vec2::new(child[0] + child[2] * 0.5, child[1] + child[3] * 0.5);
        assert_eq!(
            hover_element_scrolled_with_voice(&l, 1, inside, 0.0, Some(child)),
            Some(HOVER_VOICE_NUMBER_CHILD)
        );
        assert_eq!(hover_tick_count(HOVER_VOICE_NUMBER_CHILD), 1);
        assert_eq!(hover_tick_count(HOVER_VOICE_NUMBER_CHILD), hover_tick_count(352));
        // Hair buttons keep their double tick; everything else ticks once.
        assert_eq!(hover_tick_count(20), 2);
        assert_eq!(hover_tick_count(232), 2);
        assert_eq!(hover_tick_count(400), 1);
    }

    /// C0972 — the hair grid's hover state is gated by the list's outer rect:
    /// a scrolled button that straddles/passes the list viewport must not draw
    /// hovered for a pointer outside `l.hair_list` (`UIList.cs:103-107,179-186`;
    /// `UIElement.cs:330-358`), while a point inside both still hovers.
    #[test]
    fn a5_c0972_hair_button_hover_is_gated_by_the_list_rect() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = layout(SCREEN, 0.0);
        let list_bottom = l.hair_list[1] + l.hair_list[3];
        let rect = hair_button_scrolled(&l, 0.0, 30);
        let p_out = Vec2::new(rect[0] + rect[2] * 0.5, list_bottom + 1.0);
        assert!(in_rect(p_out, rect), "the clipped button rect contains the point");
        assert!(!in_rect(p_out, l.hair_list), "the point is outside the list");
        assert!(
            !hair_button_hovered(in_rect(p_out, l.hair_list), p_out, rect),
            "a button outside the list viewport is not hovered"
        );
        // The button's visible strip inside the list still hovers.
        let p_in = Vec2::new(rect[0] + rect[2] * 0.5, list_bottom - 1.0);
        assert!(in_rect(p_in, rect));
        assert!(in_rect(p_in, l.hair_list));
        assert!(hair_button_hovered(in_rect(p_in, l.hair_list), p_in, rect));
        // A regular in-list button behaves the same way.
        let row0 = hair_button_scrolled(&l, 0.0, 0);
        let centre = Vec2::new(row0[0] + row0[2] * 0.5, row0[1] + row0[3] * 0.5);
        assert!(hair_button_hovered(in_rect(centre, l.hair_list), centre, row0));
        assert!(!hair_button_hovered(false, centre, row0));
    }
}
