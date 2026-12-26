//! Entity drawing: the player/NPC texture atlases and frame-UV helpers, the
//! world-space player and NPC passes, the held-item swing, the fullscreen-map
//! head icon and the UI-space character preview.
use super::BgTex;
use super::player_layers::{
    LayerSprite, PlayerCompositeState, alt_face_head, assemble_layers, composite_preview_cells,
    front_arm_cell, hair_draw_offset, hair_settings, hair_uv, hair_uv_height,
    headgear_composite_shift, helmet_draw_offset, shoulder_over_front_arm,
};
use super::sky::sky_tex;
use crate::assets;
use crate::npc::{Npc, NpcKind};
use crate::player::CompositeArmState;
use crate::player::Player;
use crate::registry;
use crate::ui;
use glam::Vec2;
use tr_core::TILE_PX;
use tr_core::lighting::{LightMap, LightStyle};
use tr_render::{Atlas, SpriteRenderer};

/// Default-player texture parts (`PlayerTextureID`): head, eyes, torso skin, shirt,
/// legs, pants, shoes, hair. Frames are 40x56 on the 40-px-wide strips.
/// `Default` is hand-written: the two 50-entry mount arrays exceed the
/// `[T; N]: Default` bound for N > 32.
///
/// `Clone` is what the per-variant draw needs: `draw_player` clones the base
/// set and swaps the 13 `Players[skinVar, part]` sheets for a non-zero
/// `skinVariant` (`PlayerDrawLayers.cs:1187`; the variant chain resolves
/// through `ui::char_creation::variant_player_assets`).
#[derive(Clone)]
pub(crate) struct PlayerAssets {
    pub(crate) head: Option<BgTex>,
    pub(crate) eye_whites: Option<BgTex>,
    pub(crate) eyes: Option<BgTex>,
    pub(crate) torso: Option<BgTex>,
    /// `Player_0_4`: `PlayerTextureID.Undershirt` — the composite 9x4 torso
    /// undershirt piece (`PlayerDrawLayers.cs:1940-1958`'s part 4). NOTE:
    /// [`Self::undershirt`] below is `PlayerTextureID.Hands` (part 5), the
    /// arm under-skin layer; the C# names are kept distinct.
    pub(crate) torso_undershirt: Option<BgTex>,
    pub(crate) shirt: Option<BgTex>,
    /// Back-arm skin frame from `Player_0_7` (composite arm frame 1).
    pub(crate) arm: Option<BgTex>,
    /// `Player_0_5`: the under-skin torso layer drawn behind the back arm
    /// (`TextureAssets.Players[skinVar, 5]`, `PlayerDrawLayers.cs:1345`).
    pub(crate) undershirt: Option<BgTex>,
    /// `Player_0_8`: the under-shirt sleeve on both arm stacks
    /// (`TextureAssets.Players[skinVar, 8]`, `PlayerDrawLayers.cs:1357` and
    /// `:3698`, tinted `colorUnderShirt`).
    pub(crate) under_arm: Option<BgTex>,
    /// `Player_0_13`: the shirt sleeve over the back arm
    /// (`TextureAssets.Players[skinVar, 13]`, `PlayerDrawLayers.cs:1362`).
    pub(crate) arm_shirt: Option<BgTex>,
    /// `Player_0_9` = `PlayerTextureID.ArmHand` (`Players[skinVar, 9]`): the
    /// front hand drawn under `missingHand` (`PlayerDrawLayers.cs:3651` at
    /// the body frame, `:3735` at the composite front-arm frame).
    pub(crate) arm_hand: Option<BgTex>,
    pub(crate) legs: Option<BgTex>,
    pub(crate) pants: Option<BgTex>,
    pub(crate) shoes: Option<BgTex>,
    pub(crate) hair: Option<BgTex>,
    /// `TextureAssets.PlayerHair[style]` (`AssetInitializer.cs:155-158`: the
    /// array is 0..228 and the file is `Player_Hair_{style + 1}`). `hair`
    /// above is the style-0/default fallback (and the fixture stand-in).
    pub(crate) hair_styles: Vec<Option<BgTex>>,
    /// `TextureAssets.PlayerHairAlt` (`Player_HairAlt_1`): the alternate
    /// hair strip the hat-over-hair layer draws (`PlayerDrawLayers.cs:
    /// 2104-2109`, before the normal-hat crop).
    pub(crate) hair_alt: Option<BgTex>,
    /// `TextureAssets.PlayerHairAlt[style]` (`Images/Player_HairAlt_{style+1}`)
    /// for the `backHairDraw` styles only: the ALT strip a `hatHair` back-hair
    /// layer reads (`PlayerDrawLayers.cs:202-207`). Unloaded slots stay `None`.
    pub(crate) hair_alt_styles: Vec<Option<BgTex>>,
    /// `TextureAssets.Wings[id]` = `Images/Wings_{id}` (`Main.LoadWings`
    /// resolves on first draw; `ArmorIDs.Wing.Count = 52`, files 1..=51).
    /// Index 0 is the empty slot.
    pub(crate) wings: Vec<Option<BgTex>>,
    /// The `GlowMask` overlays `DrawPlayer_09_Wings` uses (`Glow_{id}`).
    pub(crate) wing_glow: Vec<(u16, Option<BgTex>)>,
    /// The armor/accessory `GlowMask` overlays outside the wing family:
    /// `PlayerDrawSet.legsGlowMask` (17/187/199/212/249/250/274/303/306/307,
    /// `PlayerDrawSet.cs:746-806`), the ChickenBonesRobe coat glow (363,
    /// `PlayerDrawLayers.cs:1840-1849`), the held-item glows (195/218/220) and
    /// the Shimmer Cloak glitter (331, `:3926-3977`).
    pub(crate) player_glow: Vec<(u16, Option<BgTex>)>,
    /// `TextureAssets.Extra[73]` (`Images/Extra_73`): the Moon Lord leg
    /// armor's animated 18x26 sprite (`PlayerDrawLayers.cs:1504-1538`).
    pub(crate) extra_73: Option<BgTex>,
    /// `TextureAssets.Extra[143]` (`Images/Extra_143`): the Unicorn Horn overlay
    /// drawn by `DrawPlayer_22_FaceAcc` (`PlayerDrawLayers.cs:2860-2870`).
    pub(crate) extra_143: Option<BgTex>,
    /// `Extra[77/90/214/284/300/276/100]` and `TextureAssets.JackHat` used by
    /// the `DrawPlayer_21_Head` overlay arms (`PlayerDrawLayers.cs:2263-2513`).
    pub(crate) extra_77: Option<BgTex>,
    pub(crate) extra_90: Option<BgTex>,
    pub(crate) extra_214: Option<BgTex>,
    pub(crate) extra_284: Option<BgTex>,
    pub(crate) extra_300: Option<BgTex>,
    pub(crate) extra_276: Option<BgTex>,
    pub(crate) extra_100: Option<BgTex>,
    pub(crate) jack_hat: Option<BgTex>,
    /// `TextureAssets.Extra[278]` (`Images/Extra_278`): the second legs-60
    /// sprite (`PlayerDrawLayers.cs:1549-1555`, `:1473-1477`).
    pub(crate) extra_278: Option<BgTex>,
    /// `TextureAssets.Extra[38]` (`Images/Extra_38`): the Ghost Wings (28)
    /// second overlay (`PlayerDrawLayers.cs:719-722`).
    pub(crate) extra_38: Option<BgTex>,
    /// `TextureAssets.Flames[8]` (`Images/Flame_8`): the style-23 wing overlay
    /// (`PlayerDrawLayers.cs:1010-1017`).
    pub(crate) flame_8: Option<BgTex>,
    /// `TextureAssets.Extra[105]` (`Images/Extra_105`): the Floating Tube
    /// overlay's two 40x56 cells (`PlayerDrawLayers.cs:1273-1279`,
    /// `:2037-2043`).
    pub(crate) extra_105: Option<BgTex>,
    /// `TextureAssets.Extra[67]` (`Images/Extra_67`): the Yoraiz0r's Scowl
    /// darkness overlay drawn after the eyes with `skinDyePacked`
    /// (`PlayerDrawLayers.cs:2626-2632`, `PlayerDrawHeadLayers.cs:57-60`).
    pub(crate) extra_67: Option<BgTex>,
    /// `TextureAssets.Extra[277]` (`Images/Extra_277`): body 71's companion
    /// composite piece (`PlayerDrawLayers.cs:1355-1362`, `:1369-1376`,
    /// `:2012-2019`, `:3747-3762`).
    pub(crate) extra_277: Option<BgTex>,
    /// `TextureAssets.Extra[275]` (`Images/Extra_275`): the legs-60 companion
    /// on body 71's front shoulder (`PlayerDrawLayers.cs:3754-3761`).
    pub(crate) extra_275: Option<BgTex>,
    /// `TextureAssets.Extra[64]` (`Images/Extra_64`): the Nebula Arcanum
    /// (3476) 9-frame held-item strip (`PlayerDrawLayers.cs:3340-3349`).
    pub(crate) extra_64: Option<BgTex>,
    /// `TextureAssets.Extra[92]` (`Images/Extra_92`): the Lawn Mower (4049)
    /// 4-frame held-item strip (`PlayerDrawLayers.cs:3353-3360`).
    pub(crate) extra_92: Option<BgTex>,
    /// `TextureAssets.Extra[174]` (`Images/Extra_174`): the 5462 charged-shot
    /// muzzle bursts (`PlayerDrawLayers.cs:3531-3537`).
    pub(crate) extra_174: Option<BgTex>,
    /// `TextureAssets.Extra[153]` (`Images/Extra_153`): legs 60's Jims Cloak
    /// (`PlayerDrawLayers.cs:339-347`).
    pub(crate) extra_153: Option<BgTex>,
    /// `TextureAssets.Extra[261]` (`Images/Extra_261`): the Jims drone radio
    /// (`PlayerDrawLayers.cs:2056-2066`).
    pub(crate) extra_261: Option<BgTex>,
    /// `TextureAssets.Extra[212]`/`Extra[213]`: the full-armor-set backpacks
    /// (`PlayerDrawLayers.cs:446-469`).
    pub(crate) extra_212: Option<BgTex>,
    pub(crate) extra_213: Option<BgTex>,
    /// `TextureAssets.BackPack[1..9]` (`Images/BackPack_{n}`, `AssetInitializer.cs:719-721`):
    /// the `DrawPlayer_08_Backpacks` secret-backpack sheets, slot 0 empty.
    pub(crate) backpacks: [Option<BgTex>; 10],
    /// `TextureAssets.Extra[171]` (`Images/Extra_171`): the style-44
    /// `PlayerRainbowWings` overlay source (`PlayerDrawLayers.cs:1024-1035`,
    /// `PlayerRainbowWingsTextureContent.cs:13`).
    pub(crate) extra_171: Option<BgTex>,
    /// `TextureAssets.ItemFlame[1866]` (`Images/ItemFlame_1866`): the style-22
    /// Flame Wings trail sheet (`PlayerDrawLayers.cs:677/695`).
    pub(crate) item_flame_1866: Option<BgTex>,
    /// Armor sheets by vanilla armor slot (`TextureAssets.ArmorHead[n]` etc.,
    /// `AssetInitializer.cs:163-186`): index == the `ArmorIDs.Head/Body/Legs`
    /// slot, the full `Head.Count` / `Body.Count` / `Legs.Count` arrays. The
    /// body entry is the 9x4 composite `Armor/Armor_{n}` (torso + shoulders +
    /// arms, `PlayerDrawSet.cs:2241`). A `None` slot (no retail file, or a
    /// fixture-built asset set) skips its draw layer.
    pub(crate) armor_head: Vec<Option<BgTex>>,
    pub(crate) armor_body: Vec<Option<BgTex>>,
    /// `TextureAssets.ArmorBody` (`Images/Armor_Body_{n}`,
    /// `AssetInitializer.cs:474-477`): the legacy-framing male torso sheets for
    /// the body slots outside `ArmorIDs.Body.Sets.UsesNewFramingCode`
    /// (107..=164; `PlayerDrawLayers.cs:1928-1946`). Retail 1.4.6.2 ships no
    /// files for them, so every slot stays `None`.
    pub(crate) armor_body_legacy: Vec<Option<BgTex>>,
    /// `TextureAssets.FemaleBody` (`Images/Female_Body_{n}`,
    /// `AssetInitializer.cs:470-473`): the female twin of
    /// [`Self::armor_body_legacy`] (`Player.Male` false draws this one).
    pub(crate) female_body: Vec<Option<BgTex>>,
    pub(crate) armor_legs: Vec<Option<BgTex>>,
    /// W4-d6 residual 6 — the Spectre head vanity pair beyond the packed
    /// 1..4 slots: `TextureAssets.ArmorHead[101]` (the Hood, item 1503)
    /// and `[156]` (the Mask, item 2189) — `ArmorIDs.Head.SpectreHood/
    /// SpectreMask` (`ArmorIDs.cs:249/:359`). Both are plain normal hats
    /// (neither in `GetHairSettings`' fullHair/hatHair lists,
    /// `Player.cs:16791-16904` — the hair stays suppressed), drawn by the
    /// normal-hat branch's 52-px crop (`PlayerDrawLayers.cs:2254-2281`).
    pub(crate) armor_head_spectre_hood: Option<BgTex>,
    pub(crate) armor_head_spectre_mask: Option<BgTex>,
    /// W4-f41 - `TextureAssets.ArmorHead[195]` (`Images/Armor_Head_195`,
    /// `AssetInitializer.cs:164-166`): the Party Hat vanity (item 3732,
    /// `headSlot = 195`). Head 195 is in `GetHairSettings`' `hatHair` set
    /// (`Player.cs:16880/16902`), so the ALT hair strip draws UNDER this
    /// normal-hat crop (`PlayerDrawLayers.cs:2104-2109` then `:2254-2281`).
    pub(crate) armor_head_party_hat: Option<BgTex>,
    /// W4-d115 wiring round — the Acc_Neck layer family
    /// (`TextureAssets.AccNeck[n]` = `Images/Acc_Neck_{n}`,
    /// `AssetInitializer.cs:223-226`), indexed by `ArmorIDs.Neck` slot
    /// 1..14 (`ARMOR_NECK_COUNT` = 15; index 0 is the empty slot — the
    /// layer gates `neck > 0`, `DataStructures/PlayerDrawLayers.cs:2085`). The Cross
    /// Necklace 554 rides slot 2 (`Item.cs:6891`).
    pub(crate) acc_neck: [Option<BgTex>; 15],
    /// The mount sheets, indexed by [`crate::mount::mount_index`]: the back
    /// strips (`MountData.backTexture`) and the front strips
    /// (`frontTexture`) of the ground + hover/flyer + cart sets.
    pub(crate) mount_back: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    pub(crate) mount_front: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.backTextureExtra` (`Mount.cs:135`): the drawType-1 second
    /// back strip (the Bee's `Mount_BeeWings`, the Golf cart's `Extra_96`).
    pub(crate) mount_back_extra: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.frontTextureExtra` (`Mount.cs:143`): the drawType-3 front
    /// strip (the Wolf's `Extra_254`, Rudolph's `Rudolph_2`, the Scutlix eye
    /// glow, the Santank turret, the Velociraptor's `Extra_272`).
    pub(crate) mount_front_extra: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.backTextureGlow` (`Mount.cs:133`): the drawType-0 glow
    /// overlay drawn right after the base strip (`Mount.cs:5579-5580`,
    /// `:5998-6002`).
    pub(crate) mount_back_glow: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.backTextureExtraGlow` (`Mount.cs:137`): drawType-1 glow
    /// overlay (no row sets a sheet — `mount.rs` `back_extra_glow_sheet`).
    pub(crate) mount_back_extra_glow: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.frontTextureGlow` (`Mount.cs:141`): the drawType-2 glow
    /// overlay (Drill seat, mech cart, Bat, shroom cart).
    pub(crate) mount_front_glow: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// `MountData.frontTextureExtraGlow` (`Mount.cs:145`): the drawType-3
    /// glow overlay (the Drill diode's glow).
    pub(crate) mount_front_extra_glow: [Option<BgTex>; crate::mount::MOUNT_COUNT],
    /// W4-f50 deviation 3 — `TextureAssets.Beetle` (`Images/BeetleOrb`,
    /// `AssetInitializer.cs:578`): the Beetle orb's 3-frame wing sheet
    /// (`DrawPlayer_37_BeetleBuff`, `PlayerDrawLayers.cs:4007-4031`).
    pub(crate) beetle_orb: Option<BgTex>,
    /// `TextureAssets.AccShield[slot]` (`AssetInitializer.cs:219-221`,
    /// `Images/Acc_Shield_{slot}`): the visible shield strips by
    /// `ArmorIDs.Shield` slot, 1..12 (0 is the empty slot, Count = 13).
    pub(crate) acc_shield: [Option<BgTex>; 13],
    /// The slot-driven accessory families (`PlayerDrawLayers.cs:435-633`,
    /// `:1101-1130`, `:1991-2024`, `:2714-2768`, `:3738-3872`):
    /// `TextureAssets.AccBack/AccWaist/AccFace/AccHandsOff/AccHandsOn/
    /// AccShoes/AccBalloon/AccFront`, indexed by the `ArmorIDs.*` slot.
    pub(crate) acc_back: [Option<BgTex>; 42],
    pub(crate) acc_waist: [Option<BgTex>; 18],
    pub(crate) acc_face: [Option<BgTex>; 24],
    /// `TextureAssets.AccBeard` (`Images/Acc_Beard_{n}`, `AssetInitializer.cs:
    /// 538-541`, `ArmorIDs.Beard.Count = 5`): the beard strips, slot 0 the
    /// empty asset, 1..4 the GingerBeard/WilsonBeard set
    /// (`PlayerDrawLayers.cs:2433-2444`).
    pub(crate) acc_beard: [Option<BgTex>; 5],
    pub(crate) acc_hand_off: [Option<BgTex>; 19],
    pub(crate) acc_hand_on: [Option<BgTex>; 33],
    /// The composite hand-accessory families (`Images/Accessories/
    /// Acc_HandsOff_`/`Acc_HandsOn_`, `AssetInitializer.cs:498-505`) the
    /// `UsesNewFramingCode` slots draw at the composite arm frames
    /// (`PlayerDrawLayers.cs:1420-1428`/`:3845-3854`).
    pub(crate) acc_hand_off_composite: [Option<BgTex>; 19],
    pub(crate) acc_hand_on_composite: [Option<BgTex>; 33],
    pub(crate) acc_shoe: [Option<BgTex>; 31],
    pub(crate) acc_balloon: [Option<BgTex>; 20],
    pub(crate) acc_front: [Option<BgTex>; 18],
    /// W5-player-visual — the `UseNormalLayers` extra sheets
    /// (`PlayerDrawLayers.cs:222-2601`, `:2912-4091`).
    pub(crate) eyelid: Option<BgTex>,
    pub(crate) long_coat: [Option<BgTex>; 9],
    pub(crate) flying_carpet: Option<BgTex>,
    pub(crate) portable_stool: Option<BgTex>,
    pub(crate) electrified: Option<BgTex>,
    pub(crate) forbidden_ring: Option<BgTex>,
    pub(crate) forbidden_glow: Option<BgTex>,
    pub(crate) safeman_sun: Option<BgTex>,
    pub(crate) webbed_back: Option<BgTex>,
    pub(crate) webbed_front: Option<BgTex>,
    pub(crate) magilum: Option<BgTex>,
    pub(crate) pulley: Option<BgTex>,
    pub(crate) solar_shields: [Option<BgTex>; 3],
    pub(crate) frozen: Option<BgTex>,
    pub(crate) ice_barrier: Option<BgTex>,
    pub(crate) eyebrella_cloud: Option<BgTex>,
    /// `TextureAssets.Projectile[861]` (`Images/Projectile_861`): the
    /// `drawingFootball` carried sprite (`PlayerDrawLayers.cs:1429-1437`).
    pub(crate) projectile_861: Option<BgTex>,
    pub(crate) gems: [Option<BgTex>; 7],
}

impl Default for PlayerAssets {
    fn default() -> Self {
        Self {
            head: None,
            projectile_861: None,
            eye_whites: None,
            eyes: None,
            torso: None,
            torso_undershirt: None,
            shirt: None,
            arm: None,
            undershirt: None,
            under_arm: None,
            arm_shirt: None,
            arm_hand: None,
            legs: None,
            pants: None,
            shoes: None,
            hair: None,
            hair_styles: Vec::new(),
            hair_alt: None,
            hair_alt_styles: Vec::new(),
            wings: Vec::new(),
            wing_glow: Vec::new(),
            player_glow: Vec::new(),
            extra_73: None,
            extra_143: None,
            extra_77: None,
            extra_90: None,
            extra_214: None,
            extra_284: None,
            extra_300: None,
            extra_276: None,
            extra_100: None,
            jack_hat: None,
            extra_278: None,
            extra_38: None,
            flame_8: None,
            extra_105: None,
            extra_67: None,
            extra_277: None,
            extra_275: None,
            extra_64: None,
            extra_92: None,
            extra_174: None,
            extra_153: None,
            extra_261: None,
            extra_212: None,
            extra_213: None,
            backpacks: [None; 10],
            extra_171: None,
            item_flame_1866: None,
            armor_head: Vec::new(),
            armor_body: Vec::new(),
            armor_body_legacy: Vec::new(),
            female_body: Vec::new(),
            armor_legs: Vec::new(),
            armor_head_spectre_hood: None,
            armor_head_spectre_mask: None,
            armor_head_party_hat: None,
            acc_neck: [None; 15],
            mount_back: [None; crate::mount::MOUNT_COUNT],
            mount_front: [None; crate::mount::MOUNT_COUNT],
            mount_back_extra: [None; crate::mount::MOUNT_COUNT],
            mount_front_extra: [None; crate::mount::MOUNT_COUNT],
            mount_back_glow: [None; crate::mount::MOUNT_COUNT],
            mount_back_extra_glow: [None; crate::mount::MOUNT_COUNT],
            mount_front_glow: [None; crate::mount::MOUNT_COUNT],
            mount_front_extra_glow: [None; crate::mount::MOUNT_COUNT],
            beetle_orb: None,
            acc_shield: [None; 13],
            acc_back: [None; 42],
            acc_waist: [None; 18],
            acc_face: [None; 24],
            acc_beard: [None; 5],
            acc_hand_off: [None; 19],
            acc_hand_on: [None; 33],
            acc_hand_off_composite: [None; 19],
            acc_hand_on_composite: [None; 33],
            acc_shoe: [None; 31],
            acc_balloon: [None; 20],
            acc_front: [None; 18],
            eyelid: None,
            long_coat: [None; 9],
            flying_carpet: None,
            portable_stool: None,
            electrified: None,
            forbidden_ring: None,
            forbidden_glow: None,
            safeman_sun: None,
            webbed_back: None,
            webbed_front: None,
            magilum: None,
            pulley: None,
            solar_shields: [None; 3],
            frozen: None,
            ice_barrier: None,
            eyebrella_cloud: None,
            gems: [None; 7],
        }
    }
}

/// `Player.armor[0..3]`'s item kinds (0 = empty) — head, body, legs, the draw
/// input the layer builders resolve into armor slots via the registry.
pub(crate) type ArmorKinds = [u16; 3];

pub(crate) fn make_player_assets(atlas: &Atlas) -> PlayerAssets {
    // `AssetInitializer.cs:163-186`: the texture arrays are indexed by the
    // armor slot and the slot is the file number. Slot 0 has no retail file
    // (the Familiar set's slot-0 pieces stay the null asset, like the C#).
    let armor_sheets = |prefix: &str, count: i32| -> Vec<Option<BgTex>> {
        (0..count)
            .map(|slot| {
                if slot == 0 {
                    None
                } else {
                    sky_tex(atlas, &format!("{prefix}_{slot}"), None)
                }
            })
            .collect()
    };
    PlayerAssets {
        head: sky_tex(atlas, "Player_0_0", None),
        eye_whites: sky_tex(atlas, "Player_0_1", None),
        eyes: sky_tex(atlas, "Player_0_2", None),
        // Torso sheet cropped to the two columns `torso_cell` can reach, cell
        // (0,0) plus the row-5 override's column 1 (`PlayerDrawSet.cs:1940,
        // 1975`). The SHIRT sheet stays FULL: its arm columns 2-6 are the
        // front-arm stack's `FrontShirt` art (`PlayerDrawLayers.cs:3704`
        // draws `Players[skinVar, 6]` at `compFrontArmFrame`), so the old
        // 80-px crop clamped the arm cell back onto torso column 1 and drew
        // chest art over the arm.
        torso: sky_tex(atlas, "Player_0_3", Some((0, 0, 80, 224))),
        // `PlayerTextureID.Undershirt` (`ID/PlayerTextureID.cs`): part 4 is
        // the torso composite's undershirt row (`Player_0_4`). `undershirt`
        // below stays part 5 (`Hands`), the arm under-skin.
        torso_undershirt: sky_tex(atlas, "Player_0_4", None),
        shirt: sky_tex(atlas, "Player_0_6", None),
        arm: sky_tex(atlas, "Player_0_7", None),
        undershirt: sky_tex(atlas, "Player_0_5", None),
        under_arm: sky_tex(atlas, "Player_0_8", None),
        arm_shirt: sky_tex(atlas, "Player_0_13", None),
        arm_hand: sky_tex(atlas, "Player_0_9", None),
        legs: sky_tex(atlas, "Player_0_10", None),
        pants: sky_tex(atlas, "Player_0_11", None),
        shoes: sky_tex(atlas, "Player_0_12", None),
        hair: sky_tex(atlas, "Player_Hair_1", None),
        // Every hairstyle strip (`Player.hair` indexes it; the file is
        // `Player_Hair_{hair + 1}`). Cheap UV handles — the atlas already
        // owns the pixels.
        hair_styles: (0..crate::assets::PLAYER_HAIR_SHEETS)
            .map(|i| sky_tex(atlas, &format!("Player_Hair_{}", i + 1), None))
            .collect(),
        hair_alt: sky_tex(atlas, "Player_HairAlt_1", None),
        // `TextureAssets.PlayerHairAlt[hair]` — the ALT strip for every
        // `hatHair`/back-hair ALT arm (`PlayerDrawLayers.cs:204/2106`).
        hair_alt_styles: (0..crate::assets::PLAYER_HAIR_SHEETS)
            .map(|i| sky_tex(atlas, &format!("Player_HairAlt_{}", i + 1), None))
            .collect(),
        // `TextureAssets.Wings[id]` (`ArmorIDs.Wing.Count = 52`, files 1..=51).
        wings: (0..super::player_layers::WING_SHEETS)
            .map(|id| {
                if id == 0 {
                    None
                } else {
                    sky_tex(atlas, &format!("Wings_{id}"), None)
                }
            })
            .collect(),
        wing_glow: super::player_layers::WING_GLOW_IDS
            .iter()
            .map(|&id| (id, sky_tex(atlas, &format!("Glow_{id}"), None)))
            .collect(),
        player_glow: super::player_layers::PLAYER_GLOW_IDS
            .iter()
            .map(|&id| (id, sky_tex(atlas, &format!("Glow_{id}"), None)))
            .collect(),
        extra_73: sky_tex(atlas, "Extra_73", None),
        extra_143: sky_tex(atlas, "Extra_143", None),
        extra_77: sky_tex(atlas, "Extra_77", None),
        extra_90: sky_tex(atlas, "Extra_90", None),
        extra_214: sky_tex(atlas, "Extra_214", None),
        extra_284: sky_tex(atlas, "Extra_284", None),
        extra_300: sky_tex(atlas, "Extra_300", None),
        extra_276: sky_tex(atlas, "Extra_276", None),
        extra_100: sky_tex(atlas, "Extra_100", None),
        jack_hat: sky_tex(atlas, "JackHat", None),
        extra_278: sky_tex(atlas, "Extra_278", None),
        extra_38: sky_tex(atlas, "Extra_38", None),
        flame_8: sky_tex(atlas, "Flame_8", None),
        extra_105: sky_tex(atlas, "Extra_105", None),
        extra_67: sky_tex(atlas, "Extra_67", None),
        extra_277: sky_tex(atlas, "Extra_277", None),
        extra_275: sky_tex(atlas, "Extra_275", None),
        extra_64: sky_tex(atlas, "Extra_64", None),
        extra_92: sky_tex(atlas, "Extra_92", None),
        extra_174: sky_tex(atlas, "Extra_174", None),
        extra_153: sky_tex(atlas, "Extra_153", None),
        extra_261: sky_tex(atlas, "Extra_261", None),
        extra_212: sky_tex(atlas, "Extra_212", None),
        extra_213: sky_tex(atlas, "Extra_213", None),
        backpacks: std::array::from_fn(|slot| {
            if slot == 0 {
                None
            } else {
                sky_tex(atlas, &format!("BackPack_{slot}"), None)
            }
        }),
        extra_171: sky_tex(atlas, "Extra_171", None),
        item_flame_1866: sky_tex(atlas, "ItemFlame_1866", None),
        armor_head: armor_sheets("Armor_Head", crate::id_tables::ARMOR_HEAD_COUNT),
        // W4-d6 residual 6 — the Spectre head pair (`AssetInitializer.cs:
        // 163-186` indexes by the armor slot: file number == slot).
        armor_head_spectre_hood: sky_tex(atlas, "Armor_Head_101", None),
        armor_head_spectre_mask: sky_tex(atlas, "Armor_Head_156", None),
        // W4-f41 - the Party Hat vanity (head slot 195, item 3732): the
        // `ArmorHead[195]` file (`AssetInitializer.cs:163-166`).
        armor_head_party_hat: sky_tex(atlas, "Armor_Head_195", None),
        armor_body: armor_sheets("Armor/Armor", crate::id_tables::ARMOR_BODY_COUNT),
        // `AssetInitializer.cs:470-477`: the legacy (non-composite) torso
        // arrays `ArmorBody` / `FemaleBody` — the 107..=164 body slots draw
        // these instead of the composite sheet (`PlayerDrawLayers.cs:
        // 1928-1946`). A slot with no retail file stays `None`.
        armor_body_legacy: armor_sheets("Armor_Body", crate::id_tables::ARMOR_BODY_COUNT),
        female_body: armor_sheets("Female_Body", crate::id_tables::ARMOR_BODY_COUNT),
        armor_legs: armor_sheets("Armor_Legs", crate::id_tables::ARMOR_LEGS_COUNT),
        // W4-d115 wiring round — the Acc_Neck strips (`AssetInitializer.cs:
        // 223-226`): the file number is the neck slot, 1..14 (index 0 has
        // no file — the empty slot). A missing file stays `None` and the
        // layer skips it.
        acc_neck: std::array::from_fn(|slot| {
            if slot == 0 {
                None
            } else {
                sky_tex(atlas, &format!("Acc_Neck_{slot}"), None)
            }
        }),
        // The mount strips resolve by the rows' own sheet names (`Mount.cs:
        // 696-2567`); a missing file stays `None` and the draw skips it.
        mount_back: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.back_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.back_sheet, None)
                }
            })
        }),
        mount_front: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.front_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.front_sheet, None)
                }
            })
        }),
        // `Mount.Draw` drawType 1/3: the second back/front strips
        // (`Mount.cs:5516/5528`), resolved by the rows' own sheet names.
        mount_back_extra: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.back_extra_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.back_extra_sheet, None)
                }
            })
        }),
        mount_front_extra: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.front_extra_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.front_extra_sheet, None)
                }
            })
        }),
        // `Mount.Draw`'s second glow pass (`Mount.cs:5579-5596`,
        // `:5998-6002`): the four `*TextureGlow` sheets, resolved by the
        // rows' own glow names.
        mount_back_glow: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.back_glow_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.back_glow_sheet, None)
                }
            })
        }),
        mount_back_extra_glow: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.back_extra_glow_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.back_extra_glow_sheet, None)
                }
            })
        }),
        mount_front_glow: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.front_glow_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.front_glow_sheet, None)
                }
            })
        }),
        mount_front_extra_glow: std::array::from_fn(|i| {
            crate::mount::MOUNTS.get(i).and_then(|row| {
                if row.front_extra_glow_sheet.is_empty() {
                    None
                } else {
                    sky_tex(atlas, row.front_extra_glow_sheet, None)
                }
            })
        }),
        // W4-f50 deviation 3 — `TextureAssets.Beetle` loads `Images/BeetleOrb`
        // (`AssetInitializer.cs:578`); a missing file stays `None`.
        beetle_orb: sky_tex(atlas, "BeetleOrb", None),
        // `AssetInitializer.cs:219-221`: slot 0 is the empty asset; the
        // visible shield slots 1..12 load `Images/Acc_Shield_{slot}`.
        acc_shield: std::array::from_fn(|slot| {
            if slot == 0 {
                None
            } else {
                sky_tex(atlas, &format!("Acc_Shield_{slot}"), None)
            }
        }),
        // The slot-driven accessory families, each `Images/Acc_*_{slot}`
        // with slot 0 the empty asset.
        acc_back: acc_sheets::<42>(atlas, "Acc_Back"),
        acc_waist: acc_sheets::<18>(atlas, "Acc_Waist"),
        acc_face: acc_sheets::<24>(atlas, "Acc_Face"),
        // `AssetInitializer.cs:538-541`: `TextureAssets.AccBeard[n]` =
        // `Images/Acc_Beard_{n}`, n = 1..4 (slot 0 empty).
        acc_beard: acc_sheets::<5>(atlas, "Acc_Beard"),
        acc_hand_off: acc_sheets::<19>(atlas, "Acc_HandsOff"),
        acc_hand_on: acc_sheets::<33>(atlas, "Acc_HandsOn"),
        // `AssetInitializer.cs:498-505` — the composite families
        // (`Images/Accessories/Acc_HandsOn_`/`Acc_HandsOff_`), drawn at the
        // `comp{Front,Back}ArmFrame` cells for `UsesNewFramingCode` slots
        // (`PlayerDrawLayers.cs:1420-1428`/`:3845-3854`).
        acc_hand_off_composite: acc_sheets::<19>(atlas, "Accessories/Acc_HandsOff"),
        acc_hand_on_composite: acc_sheets::<33>(atlas, "Accessories/Acc_HandsOn"),
        acc_shoe: acc_sheets::<31>(atlas, "Acc_Shoes"),
        acc_balloon: acc_sheets::<20>(atlas, "Acc_Balloon"),
        acc_front: acc_sheets::<18>(atlas, "Acc_Front"),
        // W5-player-visual — the `UseNormalLayers` extra sheets. Each resolves
        // by the C# `TextureAssets.*` file (`AssetInitializer.cs:255-311`,
        // `:403`, `:455-458`); a missing file stays `None` and skips its layer.
        eyelid: sky_tex(atlas, "Player_0_15", None),
        long_coat: std::array::from_fn(|v| sky_tex(atlas, &format!("Player_{v}_14"), None)),
        flying_carpet: sky_tex(atlas, "FlyingCarpet", None),
        portable_stool: sky_tex(atlas, "Extra_102", None),
        electrified: sky_tex(atlas, "Glow_25", None),
        forbidden_ring: sky_tex(atlas, "Extra_74", None),
        forbidden_glow: sky_tex(atlas, "Glow_217", None),
        safeman_sun: sky_tex(atlas, "Extra_152", None),
        webbed_back: sky_tex(atlas, "Extra_32", None),
        webbed_front: sky_tex(atlas, "Extra_31", None),
        magilum: sky_tex(atlas, "Glow_310", None),
        pulley: sky_tex(atlas, "PlayerPulley", None),
        solar_shields: std::array::from_fn(|i| sky_tex(atlas, &format!("Extra_{}", 61 + i), None)),
        frozen: sky_tex(atlas, "Frozen", None),
        ice_barrier: sky_tex(atlas, "IceBarrier", None),
        eyebrella_cloud: sky_tex(atlas, "Projectile_238", None),
        projectile_861: sky_tex(atlas, "Projectile_861", None),
        gems: std::array::from_fn(|i| sky_tex(atlas, &format!("Gem_{i}"), None)),
    }
}

/// One `Images/{prefix}_{slot}` accessory table, slot 0 the empty asset
/// (`ArmorIDs.*.Count` bounds the array).
fn acc_sheets<const N: usize>(atlas: &Atlas, prefix: &str) -> [Option<BgTex>; N] {
    std::array::from_fn(|slot| {
        if slot == 0 {
            None
        } else {
            sky_tex(atlas, &format!("{prefix}_{slot}"), None)
        }
    })
}

/// UV of one 40x56 frame in a player part strip — tabled in
/// [`player_layers`] (single source; re-exported for the sibling passes).
pub(crate) use super::player_layers::{flip_uv, player_cell_uv, player_frame_uv};

/// Default-derivable: every sheet is an `Option` guard (the headless flow
/// tests construct the empty set).
#[derive(Default)]
pub(crate) struct NpcAssets {
    pub(crate) slime: Option<BgTex>,
    pub(crate) eye: Option<BgTex>,
    pub(crate) wandering_eye: Option<BgTex>,
    pub(crate) zombie: Option<BgTex>,
    pub(crate) guide: Option<BgTex>,
    pub(crate) merchant: Option<BgTex>,
    pub(crate) dryad: Option<BgTex>,
    pub(crate) nurse: Option<BgTex>,
    pub(crate) arms_dealer: Option<BgTex>,
    pub(crate) demolitionist: Option<BgTex>,
    pub(crate) painter: Option<BgTex>,
    pub(crate) witch_doctor: Option<BgTex>,
    pub(crate) clothier: Option<BgTex>,
    /// `NPC_368.xnb` — the Travelling Merchant sheet.
    pub(crate) travelling_merchant: Option<BgTex>,
    /// `NPC_369.xnb` — the Angler's town sheet (23 rows, `Main.cs:2047-2119`).
    pub(crate) angler: Option<BgTex>,
    /// `NPC_108.xnb` — the Wizard's town sheet (23 rows, `Main.cs:2047-2119`).
    pub(crate) wizard: Option<BgTex>,
    /// `NPC_106.xnb` — the bound Wizard's single-row sheet (`:2047-2119`).
    pub(crate) bound_wizard: Option<BgTex>,
    /// `NPC_124.xnb` — the Mechanic's town sheet (23 rows, `Main.cs:2047-2119`).
    pub(crate) mechanic: Option<BgTex>,
    /// `NPC_123.xnb` — the bound Mechanic's single-row sheet (`:2047-2119`).
    pub(crate) bound_mechanic: Option<BgTex>,
    /// `NPC_353.xnb` — the Stylist's town sheet (23 rows, `Main.cs:2047-2119`).
    pub(crate) stylist: Option<BgTex>,
    /// `NPC_354.xnb` — the webbed Stylist's single-row sheet (`:2047-2119`).
    pub(crate) webbed_stylist: Option<BgTex>,
    /// `NPC_441.xnb` — the Tax Collector's town sheet (25 rows, `:2047-2119`).
    pub(crate) tax_collector: Option<BgTex>,
    /// `NPC_588.xnb` — the Golfer's town sheet (25 rows, `Main.cs:2047-2119`).
    pub(crate) golfer: Option<BgTex>,
    /// `NPC_589.xnb` — the sleeping Golfer's sheet (`:2047-2119`).
    pub(crate) sleeping_golfer: Option<BgTex>,
    /// `NPC_633.xnb` — the Zoologist's town sheet (23 rows, `Main.cs:2047-2119`).
    pub(crate) zoologist: Option<BgTex>,
    /// `NPC_663.xnb` — the Princess's town sheet (`:2047-2119`).
    pub(crate) princess: Option<BgTex>,
    /// `NPC_207.xnb` — the Dye Trader's town sheet (25 rows, `Main.cs:2047-2119`).
    pub(crate) dye_trader: Option<BgTex>,
    /// `NPC_208.xnb` — the Party Girl's town sheet (23 rows, `:2047-2119`).
    pub(crate) party_girl: Option<BgTex>,
    /// `NPC_376.xnb` — the Sleeping Angler's 2-row sheet (`Main.cs:2047-2119`).
    pub(crate) sleeping_angler: Option<BgTex>,
    pub(crate) eoc: Option<BgTex>,
    pub(crate) queen_bee: Option<BgTex>,
    pub(crate) skeletron_head: Option<BgTex>,
    pub(crate) wof: Option<BgTex>,
    // W4-d127 — `Main.DrawWoF`'s sheets (`Main.cs:38402`/`:38494`): the
    // body strip (`TextureAssets.Wof`), the rope/tongue link (`Chain12`)
    // and the rope's source-rect width (`Chain4`).
    pub(crate) wof_body: Option<BgTex>,
    pub(crate) wof_chain12: Option<BgTex>,
    pub(crate) wof_chain4: Option<BgTex>,
    /// c19924 — `TextureAssets.Chain5/14/24/25` (`Images/Chain5` etc.): the
    /// aiStyle-13 vine-chain links of the Snatcher (56), Angry Trapper (175),
    /// Fungi Bulb (259) and Giant Fungi Bulb (260) (`Main.cs:23065-23082`).
    pub(crate) chain5: Option<BgTex>,
    pub(crate) chain14: Option<BgTex>,
    pub(crate) chain24: Option<BgTex>,
    pub(crate) chain25: Option<BgTex>,
    pub(crate) destroyer: Option<BgTex>,
    /// `TextureAssets.PumpkingCloak` (`Images/PumpkingCloak`,
    /// `AssetInitializer.cs`): the Pumpking's 5-row cloak strip the
    /// `type == 327` block draws under the body (`Main.cs:23085-23091`).
    pub(crate) pumpking_cloak: Option<BgTex>,
    /// `TextureAssets.PumpkingFace` (`Images/PumpkingFace`): the Pumpking's
    /// white face overlay + the nine jitter ghosts (`Main.cs:26254-26262`).
    pub(crate) pumpking_face: Option<BgTex>,
    /// F491 c2107 (a16-096) — `TextureAssets.WraithEye` (`Images/Wraith_Eyes`,
    /// `AssetInitializer.cs:627`): the Wraith's eye overlay + nine trail
    /// copies (`Main.cs:26298-26305`). Packed in `assets.rs`'s
    /// `STATIC_SHEET_NAMES` (the AUDIT 3 follow-up row), so
    /// `npc_tex_if_packed` resolves it from the packed atlas.
    pub(crate) wraith_eye: Option<BgTex>,
    /// Audit 4 c19914 — `TextureAssets.SantaTank` (`Images/SantaTank`): the
    /// Santa-NK1's below-half-HP body replacement (`Main.cs:25853-25856`).
    /// Packed in `assets.rs`'s `STATIC_SHEET_NAMES`, resolved via
    /// `npc_tex_if_packed`.
    pub(crate) santa_tank: Option<BgTex>,
    /// `TextureAssets.Dest[0..2]` (`Images/Dest1..3`,
    /// `AssetInitializer.cs:699-701`): the Destroyer segments' glow strips
    /// (`Main.cs:26155-26158`).
    pub(crate) dest_glow: [Option<BgTex>; 3],
    /// `TextureAssets.Probe` (`Images/Probe`, `AssetInitializer.cs:879`): the
    /// Probe's glow strip (`Main.cs:26163-26166`).
    pub(crate) probe_glow: Option<BgTex>,
    pub(crate) prime: Option<BgTex>,
    pub(crate) retinazer: Option<BgTex>,
    pub(crate) spazmatism: Option<BgTex>,
    /// F462 c2123 (a16-084) — `TextureAssets.EyeLaser` (`Images/Eye_Laser`,
    /// `AssetInitializer.cs:874`): the Retinazer's additive eye-laser glow
    /// (`Main.cs:26159-26161`). The `assets.rs` `STATIC_SHEET_NAMES` row packs
    /// it under the retail file name `Eye_Laser` (not `EyeLaser`), so the
    /// lookup reads `npc_tex(atlas, "Eye_Laser")`.
    pub(crate) eye_laser: Option<BgTex>,
    /// F533 c2111 (a16-100) - `TextureAssets.Extra[289]` (`Images/Extra_289`,
    /// `Main.cs:23267`): the Librarian Skeleton's (693) book-circle ring
    /// (`Main.cs:23262-23295`). Packed in `assets.rs`'s
    /// `STATIC_SHEET_NAMES` (the AUDIT 3 follow-up row), so
    /// `npc_tex_if_packed` resolves it from the packed atlas.
    pub(crate) extra_289: Option<BgTex>,
    /// `Images/Glow_224` — the DD2 Wither Beasts' (568/569) glow mask
    /// (`Main.cs:23911-23924`, gated on `localAI[3] >= 60`).
    pub(crate) glow_224: Option<BgTex>,
    /// `Images/Extra_89` — the Wither Beasts' (568/569) 16-sprite
    /// materialise circle (`Main.cs:23925-23950`, `localAI[0] > 0`).
    pub(crate) extra_89: Option<BgTex>,
    /// c19926/c19931 — the afterglow block's sheets (`Main.cs:23609-24001`):
    /// `Extra[59]` (Blood Nautilus ai[0]==3 ring), `Extra[76]` (Tumbleweed
    /// overlay), `Extra[129]` (Blood Nautilus body overlay).
    pub(crate) extra_59: Option<BgTex>,
    pub(crate) extra_76: Option<BgTex>,
    pub(crate) extra_129: Option<BgTex>,
    /// c19932 — `TextureAssets.AntLion` (`Images/AntlionBody`): the Antlion's
    /// (69) jaw layer drawn ahead of the NPC_69 body (`Main.cs:23423-23426`).
    pub(crate) antlion: Option<BgTex>,
    pub(crate) plantera: Option<BgTex>,
    pub(crate) brain: Option<BgTex>,
    pub(crate) creeper: Option<BgTex>,
    pub(crate) bound_goblin: Option<BgTex>,
    pub(crate) goblin_tinkerer: Option<BgTex>,
    pub(crate) golem: Option<BgTex>,
    pub(crate) golem_head: Option<BgTex>,
    pub(crate) golem_fist: Option<BgTex>,
    /// F459 c2085 (a16-218) — `TextureAssets.Npc[248]` (`Images/NPC_248`) is
    /// the RIGHT Golem fist's own sheet (`NPCID.GolemFistRight = 248`,
    /// `NPCID.cs:11567`); the generic draw keys `TextureAssets.Npc[type]` on
    /// the type (`Main.cs:26089`). `golem_fist` above is the left fist (247).
    pub(crate) golem_fist_right: Option<BgTex>,
    pub(crate) golem_head_free: Option<BgTex>,
    pub(crate) deerclops: Option<BgTex>,
    pub(crate) skeletron_hand: Option<BgTex>,
    /// F459 c2082 (a16-013) — `Images/Arm_Bone` (`TextureAssets.BoneArm`,
    /// `AssetInitializer.cs:934`): the Skeletron hand's two chain bones
    /// (`Main.cs:23129-23177`, the `type == 36` arm). Its frame size/origin
    /// stay `Arm_Bone`'s even when `BoneArm3` is the sampled sheet
    /// (`Main.cs:23157-23164`).
    pub(crate) skeletron_arm: Option<BgTex>,
    /// `Images/Arm_Bone_3` (`TextureAssets.BoneArm3`, `AssetInitializer.cs:938`)
    /// — the `localAI[3] == 1` red-hat Skeletron hand's chain sheet (28x98,
    /// clipped to `Arm_Bone`'s 26x98 source rect at the `Arm_Bone` origin).
    pub(crate) skeletron_arm3: Option<BgTex>,
    pub(crate) wof_eye: Option<BgTex>,
    pub(crate) prime_cannon: Option<BgTex>,
    pub(crate) prime_saw: Option<BgTex>,
    pub(crate) prime_vice: Option<BgTex>,
    pub(crate) prime_laser: Option<BgTex>,
    /// fix12-boss-draw — `Images/Arm_Bone_2` (`TextureAssets.BoneArm2`,
    /// 26x98): the Prime limbs' arm bones. The C# draws two full-sheet
    /// quads per `aiStyle 33..36` limb from the limb toward the head
    /// (`Main.cs:23219-23261`, `BoneArm2` at `:23247`), each rotated
    /// `atan2(dy, dx) − 1.57`.
    pub(crate) prime_arm: Option<BgTex>,
    /// fix12-boss-draw — `Images/Chain26` (24x16) / `Images/Chain27`
    /// (16x16): the Plantera hook (263) and tentacle (264) links
    /// (`Main.cs:22805-22831` / `:22833-22865`).
    pub(crate) plantera_chain: Option<BgTex>,
    pub(crate) plantera_tentacle_chain: Option<BgTex>,
    /// `Images/Bone_Eyes` — the Prime head's glow mask (`Main.cs:25634`,
    /// 140x470: its rows ride the head's 156-px grid) and
    /// `Images/Bone_Laser` — the laser limb's glow (`Main.cs:25641`,
    /// 40x62). The vanilla draws both over the body at the body's own
    /// frame/rotation/anchor with the (200,200,200,0) mask tint — the
    /// port's premultiplied pipeline renders the overlays with the
    /// sheets' own alpha instead (an alpha-0 tint draws nothing there).
    pub(crate) prime_eyes: Option<BgTex>,
    pub(crate) bone_laser: Option<BgTex>,
    /// `Images/PumpkingArm` — the Pumpking blade's chain link
    /// (`Main.cs:23093-23128`): two full-sheet quads from the blade's
    /// (centre-X − 5·ai[0], y+20) toward the carrier's centre −30, the
    /// 92/60-length steps with the atan2 − 1.57f rotation.
    pub(crate) pumpking_arm: Option<BgTex>,
    pub(crate) skeleton: Option<BgTex>,
    pub(crate) undead_miner: Option<BgTex>,
    pub(crate) cave_bat: Option<BgTex>,
    pub(crate) jungle_bat: Option<BgTex>,
    pub(crate) hellbat: Option<BgTex>,
    pub(crate) voodoo_demon: Option<BgTex>,
    pub(crate) eater_of_souls: Option<BgTex>,
    pub(crate) hornet: Option<BgTex>,
    pub(crate) meteor_head: Option<BgTex>,
    pub(crate) goblin_sorcerer: Option<BgTex>,
    /// `NPC_533` — the Desert Djinn caster.
    pub(crate) desert_djinn: Option<BgTex>,
    /// `NPC_143/144/145` — the Frost Legion strips (4/5/7 frames of 26x40).
    pub(crate) snowman_gangsta: Option<BgTex>,
    pub(crate) snow_balla: Option<BgTex>,
    pub(crate) mystery_snowman: Option<BgTex>,
    /// The martian ground group — one sheet PER KIND, never shared:
    /// `NPC_383` the Officer (9 rows of 46), `NPC_385` the Gray Grunt (9
    /// of 44), `NPC_386` the Engineer (11 of 46 — the walk wraps at 9 and
    /// rows 9/10 are the `ai[2]` animation pair), `NPC_389` the Gigazapper
    /// (9 of 46) (`Main.npcFrameCount`, `Main.cs:2047-2119`). The v1 drew all
    /// four off `NPC_383`, so the Grunt's 44-px rows read a 46-px slice
    /// and the Engineer's rows 9/10 never existed.
    pub(crate) martian_officer: Option<BgTex>,
    pub(crate) gray_grunt: Option<BgTex>,
    pub(crate) martian_engineer: Option<BgTex>,
    pub(crate) gigazapper: Option<BgTex>,
    /// `NPC_520` — the Martian Walker (8 frames of 34x110,
    /// `Main.npcFrameCount[520]`), `NPC_399` — the Martian Probe (8 frames
    /// of 42x72), `NPC_388` — the Martian Drone (2 frames of 40x30).
    pub(crate) martian_walker_big: Option<BgTex>,
    pub(crate) martian_probe: Option<BgTex>,
    pub(crate) martian_drone: Option<BgTex>,
    /// `NPC_384` — the Force Bubble (1 frame of 18x40,
    /// `Main.npcFrameCount[384]` = 1); the C# never draws it on its own
    /// path (`Main.cs:25041-25044`'s `break`) — the Officer's arm draws it
    /// as an overlay (`Main.cs:25773-25777`). `NPC_387` — the Tesla
    /// Turret (2 frames of 20x50, `Main.npcFrameCount[387]` = 2).
    pub(crate) force_bubble: Option<BgTex>,
    pub(crate) martian_turret: Option<BgTex>,
    /// `NPC_381` the Brain Scrambler / `NPC_382` the Ray Gunner (9 rows of
    /// 48 / 46) — the two shooters ride the same FindFrame case as the
    /// walkers but each keeps its own sheet.
    pub(crate) brain_scrambler: Option<BgTex>,
    pub(crate) ray_gunner: Option<BgTex>,
    /// `NPC_396` — the Moon Lord's eye (8 rows of 38x56), `NPC_397` —
    /// the hand (4 rows of 46x66), `NPC_398` — the core (5 rows),
    /// `NPC_400` — the True Eye (4 rows of 60x60), `NPC_401` — the leech
    /// clot (1 frame of 30x30).
    /// `NPC_426` — the VortexHunter (15 rows of 50x62), `NPC_427` —
    /// the VortexAlien (9 rows of 40x28), `NPC_428` — the
    /// VortexHeadcrab (5 rows of 24x26).
    /// `NPC_420` — the NebulaFloater (6 rows of 40x40), `NPC_421` — the
    /// BrainSuckler (6 rows of 44x44), `NPC_424` — the Predictor (12
    /// rows of 22x56).
    /// The pillar/Moon-Lord families' per-kind sheets, keyed by the vanilla
    /// net id: `TextureAssets.Npc[type]` is one sheet PER KIND, and the v1
    /// shared one sheet across a whole family (see [`Self::npc_sheet`]).
    pub(crate) npc_sheets: std::collections::HashMap<u16, BgTex>,
    /// W4-d125 draw phase: the HallowBoss arm's halo ring (`Extra_188`,
    /// `Main.cs:26635-26639`) — the four phase-2 glow copies.
    pub(crate) empress_halo: Option<BgTex>,
    /// fix15 H35 — `Extra_159` (11-frame wings, `Main.cs:26477-26478`/
    /// `:26596`, drawn at `scale * 2`) and `Extra_187` (8-frame phase-2
    /// wings, `:26578`/`:26624-26630`). J4-1 adds the two 7-row arm chains
    /// (`Extra_158`/`Extra_160`, `:26480-26497`/`:26582-26592`/`:26641-26651`)
    /// and J4-3 the `Extra_157` shader body copy (`:26482`/`:26575`/
    /// `:26602-26604`, drawn through the `Extra_159` 11-row frame rect). All
    /// five fit the multi-page atlas.
    pub(crate) empress_wings: Option<BgTex>,
    pub(crate) empress_phase2_wings: Option<BgTex>,
    /// J4-1: the two arm chains — left `TextureAssets.Extra[158]`, right
    /// `Extra[160]` (`Main.cs:26480-26485`), 7 frames of 174x172.
    pub(crate) empress_arm_left: Option<BgTex>,
    pub(crate) empress_arm_right: Option<BgTex>,
    /// J4-3: `TextureAssets.Extra[157]`, the HallowBoss shader-pass body
    /// copy (`Main.cs:26482`/`:26575`/`:26602-26604`).
    pub(crate) empress_body_shader: Option<BgTex>,
    /// `NPC_390` — the Scutlix ray rider (5 frames of 18x40), `NPC_391` —
    /// the Scutlix carrier (6 frames of 60x40).
    pub(crate) scutlix_rider: Option<BgTex>,
    pub(crate) scutlix: Option<BgTex>,
    /// `NPC_392/393/394/395` — the saucer family (the shell 150x80 4
    /// frames, the turret 40x16 18, the cannon 46x36 8, the core 120x90
    /// 11).
    pub(crate) saucer: Option<BgTex>,
    pub(crate) saucer_turret: Option<BgTex>,
    pub(crate) saucer_cannon: Option<BgTex>,
    pub(crate) saucer_core: Option<BgTex>,
    /// `NPC_491` — the Flying Dutchman (1 frame of 350x120), `NPC_492` —
    /// its cannons (9 frames of 30x30).
    pub(crate) dutchman: Option<BgTex>,
    pub(crate) dutchman_cannon: Option<BgTex>,
    /// `Extra[40..45]` — the Flying Dutchman's flags/sails/rigging overlays
    /// (`Main.cs:25215-25248`, audit 4 c19881/c19882).
    pub(crate) dutchman_extra: [Option<BgTex>; 6],
    /// `NPC_552/553/554` — the DD2 goblin attackers' FIRST tier sheet.
    /// The v1 read `NPC_553` for all three tiers AND for the bombers and
    /// the javelin throwers (whose sheets are `NPC_555-557` and
    /// `NPC_561-563`), so two thirds of the Old One's Army's goblins drew
    /// the wrong art: `NPC_553` is the tier-2 goblin (58/66/66 px wide,
    /// 14 rows). Each kind now loads its own sheet through the
    /// `dd2_goblin_sheet` lookup below.
    pub(crate) dd2_goblins: Option<BgTex>,
    /// `NPC_555` — the DD2 goblin bombers' tier-1 sheet (17-frame strip of
    /// 46x58: `Main.npcFrameCount[555..557] = 17`, `Main.cs:2047-2119`). Each
    /// tier ships its own art (555/556/557 differ by MD5), so 556/557 load
    /// through `dd2_bombers_t2`/`_t3`.
    pub(crate) dd2_bombers: Option<BgTex>,
    pub(crate) dd2_bombers_t2: Option<BgTex>,
    pub(crate) dd2_bombers_t3: Option<BgTex>,
    /// `NPC_561` — the DD2 javelin throwers' tier-1 sheet (14-frame strips
    /// of 84x1064). `NPC_562`/`NPC_563` ship distinct tier-2/tier-3 art
    /// (different bytes, not a lookup-table alias), so each tier loads its
    /// own field.
    pub(crate) dd2_javelins: Option<BgTex>,
    pub(crate) dd2_javelins_t2: Option<BgTex>,
    pub(crate) dd2_javelins_t3: Option<BgTex>,
    /// `NPC_552/554` — the DD2 goblin tiers 1 and 3 (their own sheets).
    pub(crate) dd2_goblin_t1: Option<BgTex>,
    pub(crate) dd2_goblin_t3: Option<BgTex>,
    /// `NPC_566/567` — the DD2 skeletons' materialise sheets (9 and 9
    /// frames of 48x52 — `Main.npcFrameCount[566] = [567] = 9`).
    pub(crate) dd2_skeletons: Option<BgTex>,
    /// `NPC_567` — the DD2 skeleton tier-3 sheet (`Main.cs:23609-23650`;
    /// `DrawNPCDirect` draws `TextureAssets.Npc[type]`, so 567 has its own
    /// art distinct from the T1/T2 `NPC_566`).
    pub(crate) dd2_skeletons_t3: Option<BgTex>,
    /// `NPC_564` — the Dark Mage (20-frame caster strip of 34x62).
    pub(crate) dark_mage: Option<BgTex>,
    /// `NPC_551` — Betsy (11-frame dragon strip of 190x90).
    pub(crate) betsy: Option<BgTex>,
    /// `NPC_568` — the Wither Beast (14-frame humanoid strip of 18x40).
    pub(crate) wither_beast: Option<BgTex>,
    /// `NPC_558/559/560` — the etherian wyverns (5-frame strips of 84x96).
    /// The three tiers ship separate art (558/559/560 differ by MD5).
    pub(crate) dd2_wyverns: Option<BgTex>,
    pub(crate) dd2_wyverns_t2: Option<BgTex>,
    pub(crate) dd2_wyverns_t3: Option<BgTex>,
    /// `NPC_574/575` — the kobold gliders (10-frame strips of 38x38).
    pub(crate) dd2_gliders: Option<BgTex>,
    pub(crate) dd2_gliders_t3: Option<BgTex>,
    /// `NPC_565` — the Dark Mage T3 (the T1's 20-frame 34x62 strip).
    pub(crate) dark_mage_t3: Option<BgTex>,
    /// `NPC_569` — the Wither Beast T3 (17-frame humanoid strip of 18x40).
    pub(crate) wither_beast_t3: Option<BgTex>,
    /// `NPC_570/571` — the drakins (16-frame strips of 108x70). Tier 2
    /// (570) and tier 3 (571) ship separate art; each loads its own sheet.
    pub(crate) dd2_drakins: Option<BgTex>,
    pub(crate) dd2_drakins_t3: Option<BgTex>,
    /// `NPC_572/573` — the kobold walkers (18-frame strips of 18x40).
    pub(crate) dd2_kobolds: Option<BgTex>,
    pub(crate) dd2_kobolds_t3: Option<BgTex>,
    /// `NPC_576/577` — the ogres (10-frame strips of 96x124).
    pub(crate) dd2_ogres: Option<BgTex>,
    pub(crate) dd2_ogres_t3: Option<BgTex>,
    /// `NPC_550` — the tavernkeeper (16-frame humanoid strip of 18x40),
    /// `NPC_548` — the Etheria Crystal (40x40).
    pub(crate) tavern: Option<BgTex>,
    pub(crate) crystal: Option<BgTex>,
    /// `GlowMask[239]` — the Etheria Crystal's glow mask (`Main.cs:24553-24563`).
    pub(crate) glow_crystal: Option<BgTex>,
    /// (`Extra[89]` — shared with the Wither Beasts' materialise circle —
    /// is declared near `glow_224`.)
    /// `NPC_439` — the Lunatic Cultist (`NPCID.CultistBoss`): a 46x1024
    /// strip of sixteen 46x64 rows (`Main.npcFrameCount[439]` = 16).
    pub(crate) cultist: Option<BgTex>,
    /// `Extra[30]` — the Lunatic Cultist's oldPos trail / ring
    /// (`Main.cs:25072-25141`).
    pub(crate) extra_30: Option<BgTex>,
    /// `NPC_493/507/517/422` — the four Lunar pillars (single-frame
    /// 174x364 sheets — the frame overhangs the 130x270 box on every
    /// side, so the draw is Centre-anchored). The v1 shared one field
    /// (`towers`, NPC_493) across all three kinds, so the Nebula and
    /// Solar pillars rendered the Stardust artwork, and the Vortex pillar
    /// had no kind at all.
    pub(crate) tower_stardust: Option<BgTex>,
    pub(crate) tower_nebula: Option<BgTex>,
    pub(crate) tower_solar: Option<BgTex>,
    pub(crate) tower_vortex: Option<BgTex>,
    /// `Images/Glow_132/143/149/162` — the per-pillar glow masks
    /// (`Main.cs:24159-24275`'s dedicated tower arm draws four ghost
    /// copies of each at the velocity-rotated offsets).
    /// `TextureAssets.Extra[13]` — the Moon Lord core's two torso halves
    /// (drawn at the core's Centre from origins `(w, 278)` and `(0, 278)`,
    /// `Main.cs:25326-25327`).
    pub(crate) ml_torso: Option<BgTex>,
    /// `TextureAssets.Extra[16]` — the core's inner plate (origin `(112, 101)`,
    /// `Main.cs:25328`).
    pub(crate) ml_core_plate: Option<BgTex>,
    /// `TextureAssets.Extra[17]` — the hand's base plate drawn at the hand's
    /// Centre from the origin `(26, 42)` mirrored per side
    /// (`Main.cs:25379-25384`).
    pub(crate) ml_hand_base: Option<BgTex>,
    /// `TextureAssets.Extra[19]` — the Moon Lord's eye sprite the hand and the
    /// free eye both draw (`Main.cs:25383`, `:25529`).
    pub(crate) ml_eye: Option<BgTex>,
    /// `TextureAssets.Extra[14]` — the core's arm chain to each hand
    /// (`Main.cs:25311`, drawn rotated from `vector32`). I7-12.
    pub(crate) ml_core_arm: Option<BgTex>,
    /// `TextureAssets.Extra[15]` — the hand's arm chain toward the core
    /// (`Main.cs:25371`, drawn rotated from the hand's centre). I7-12.
    pub(crate) ml_hand_arm: Option<BgTex>,
    /// `TextureAssets.Extra[18]` — the head's face overlay (`Main.cs:25447`,
    /// live-state arm). I7-12.
    pub(crate) ml_head_face: Option<BgTex>,
    /// `TextureAssets.Extra[25]`/`[26]`/`[29]` — the head's rotating
    /// connectors and its death-state ring (`Main.cs:25422-25453`).
    pub(crate) ml_connector25: Option<BgTex>,
    pub(crate) ml_connector26: Option<BgTex>,
    pub(crate) ml_connector29: Option<BgTex>,
    pub(crate) glow_stardust: Option<BgTex>,
    pub(crate) glow_nebula: Option<BgTex>,
    pub(crate) glow_vortex: Option<BgTex>,
    pub(crate) glow_solar: Option<BgTex>,
    /// `NPC_212-216` — the pirate strips (Deckhand 40x896/16, CaptainsMate
    /// 60x896/16, Archer+Corsair+Captain 60x1200/20; the vanilla hitbox is
    /// the 18x40 walker box, the ART frame is the full row).
    /// fix15 H36 — one sheet per kind (the v1 shared NPC_212 across the four
    /// non-captains and drew the 18x40 box as the quad).
    pub(crate) pirates: Option<BgTex>,
    pub(crate) pirate_mate: Option<BgTex>,
    pub(crate) pirate_archer: Option<BgTex>,
    pub(crate) pirate_corsair: Option<BgTex>,
    pub(crate) pirate_captain: Option<BgTex>,
    /// `NPC_26/27/28/111` — the invasion fighters (16/21-frame humanoid
    /// strips; the port renders the 16-frame family shape the zombie arm
    /// walks).
    pub(crate) goblin_thief: Option<BgTex>,
    pub(crate) goblin_warrior: Option<BgTex>,
    pub(crate) goblin_archer: Option<BgTex>,
    pub(crate) goblin_peon: Option<BgTex>,
    /// `NPC_471` — the Goblin Summoner (20 frames).
    pub(crate) goblin_summoner: Option<BgTex>,
    pub(crate) tim: Option<BgTex>,
    pub(crate) dark_caster: Option<BgTex>,
    pub(crate) fire_imp: Option<BgTex>,
    pub(crate) chaos_ball: Option<BgTex>,
    pub(crate) burning_sphere: Option<BgTex>,
    pub(crate) water_sphere: Option<BgTex>,
    pub(crate) goldfish: Option<BgTex>,
    pub(crate) piranha: Option<BgTex>,
    pub(crate) shark: Option<BgTex>,
    pub(crate) devourer_head: Option<BgTex>,
    pub(crate) devourer_body: Option<BgTex>,
    pub(crate) devourer_tail: Option<BgTex>,
    pub(crate) giant_worm_head: Option<BgTex>,
    pub(crate) giant_worm_body: Option<BgTex>,
    pub(crate) giant_worm_tail: Option<BgTex>,
    pub(crate) eow_head: Option<BgTex>,
    pub(crate) eow_body: Option<BgTex>,
    pub(crate) eow_tail: Option<BgTex>,
    pub(crate) king_slime: Option<BgTex>,
    /// `Ninja.xnb` — the King Slime's trapped ninja (`Main.cs:23380-23400`,
    /// drawn at the boss's Centre with the velocity sway). I7-10.
    pub(crate) ninja: Option<BgTex>,
    /// `Extra_185.xnb` — the Queen Slime's four-row wing strip
    /// (`DrawNPCDirect_QueenSlimeWings`, `Main.cs:22904-22934`, call
    /// `:24114`; drawn at ≤50 % life). I7-11.
    pub(crate) queen_slime_wings: Option<BgTex>,
    /// `NPC_4.xnb` — the Eye of Cthulhu sheet (6 frames of 100×110).
    pub(crate) eye_of_cthulhu: Option<BgTex>,
    /// `NPC_5.xnb` — the Servant of Cthulhu sheet (2 frames of 20×20).
    pub(crate) servant_of_cthulhu: Option<BgTex>,
    /// `NPC_115.xnb` — the Hungry sheet (3 frames).
    pub(crate) hungry: Option<BgTex>,
    /// `NPC_117.xnb` — the Leech HEAD (`NPCID.LeechHead = 117`,
    /// `NPCID.cs:11305`; 18x30, 1 frame). The body/tail are their own
    /// sheets (`NPCID.LeechBody = 118`, `LeechTail = 119`, `:11307-11309`).
    pub(crate) leech: Option<BgTex>,
    /// `NPC_118.xnb` — the Leech BODY (`NPCID.LeechBody = 118`).
    pub(crate) leech_body: Option<BgTex>,
    /// `NPC_119.xnb` — the Leech TAIL (`NPCID.LeechTail = 119`), packed in
    /// `assets.rs`'s `STATIC_SHEET_NAMES` (the AUDIT 3 follow-up row).
    pub(crate) leech_tail: Option<BgTex>,
}

impl NpcAssets {
    /// `TextureAssets.Npc[type]` for the pillar/Moon-Lord families — the
    /// sheet a kind draws from, by its vanilla net id.
    pub(crate) fn npc_sheet(&self, id: u16) -> Option<&BgTex> {
        self.npc_sheets.get(&id)
    }
}

/// F459 c2083 (a16-015) — the Leech segment sheet (`NPCID.LeechHead/Body/
/// Tail = 117/118/119`, `NPCID.cs:11305-11309`), keyed per kind exactly as
/// `TextureAssets.Npc[type]` (`Main.cs:26089`). NPC_119 is packed in
/// `assets.rs`'s `STATIC_SHEET_NAMES`; the `.or(head)` tail chain stays as a
/// decode-failure guard only.
fn leech_sheet(assets: &NpcAssets, kind: NpcKind) -> Option<&BgTex> {
    match kind {
        NpcKind::LeechHead => assets.leech.as_ref(),
        NpcKind::LeechBody => assets.leech_body.as_ref().or(assets.leech.as_ref()),
        NpcKind::LeechTail => assets.leech_tail.as_ref().or(assets.leech.as_ref()),
        _ => None,
    }
}

/// F459 c2085 (a16-218) — `TextureAssets.Npc[247]`/`[248]` per Golem fist
/// (`NPCID.GolemFistLeft/Right = 247/248`, `NPCID.cs:11565-11567`; the
/// generic draw keys the sheet on `type`, `Main.cs:26089`). NPC_248 is packed
/// in `assets.rs`'s `STATIC_SHEET_NAMES`; the `.or(NPC_247)` fallback stays as
/// a decode-failure guard only.
fn golem_fist_sheet(assets: &NpcAssets, kind: NpcKind) -> Option<&BgTex> {
    if kind == NpcKind::GolemFistRight {
        assets
            .golem_fist_right
            .as_ref()
            .or(assets.golem_fist.as_ref())
    } else {
        assets.golem_fist.as_ref()
    }
}

/// `sky_tex` for the NPC pass, with the sheet-packing audit folded in: asking
/// the atlas for a name `load_static_sheets` never packed yields a silent
/// no-draw (the M4-NPC-3v bug), so debug builds flag it outright.
fn npc_tex(atlas: &Atlas, name: &str) -> Option<BgTex> {
    debug_assert!(
        crate::assets::STATIC_SHEET_NAMES.contains(&name),
        "{name} is asked for by the NPC pass but never packed"
    );
    sky_tex(atlas, name, None)
}

/// `npc_tex` for a retail sheet looked up by name in `STATIC_SHEET_NAMES`.
/// Every AUDIT 3 follow-up row (`Wraith_Eyes`, `Eye_Laser`, `Arm_Bone`,
/// `Arm_Bone_3`, `NPC_119`, `NPC_248`, `Extra_289`) is packed now, so the
/// lookups resolve through the normal `npc_tex` path; the membership guard
/// only keeps a future un-packed name from tripping the debug assert.
fn npc_tex_if_packed(atlas: &Atlas, name: &str) -> Option<BgTex> {
    if crate::assets::STATIC_SHEET_NAMES.contains(&name) {
        npc_tex(atlas, name)
    } else {
        None
    }
}

/// The rotation-census predicate (test-only witnesses): the C#'s generic
/// draw rotates EVERY NPC by `npc.rotation` (`Main.cs:26089`), and the body
/// does too (J3-2 removed the old second whitelist). The PumpkingBlade chain
/// arm (`Main.cs:23093-23128`, drawn ahead of the body) is unconditional on
/// rotation per F534 c2119; this list survives only as the per-wave rotation
/// census pinned by the W4-d38/W4-d42 tests. The census itself lives in
/// `docs/ANALYSIS.md`.
#[cfg(test)]
pub(crate) fn npc_rotation_allowed(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::DemonEye
            | NpcKind::WanderingEye
            // The five demon-eye variants (190-194): FindFrame's eye group
            // writes `rotation = atan2(vy, vx)` (+ the 3.14 literal flying
            // left, `NPC.cs:74942-74979`; the port arm is
            // `npc_findframe_a.rs:361-392`).
            | NpcKind::CataractEye
            | NpcKind::SleepyEye
            | NpcKind::DialatedEye
            | NpcKind::GreenEye
            | NpcKind::PurpleEye
            | NpcKind::GolemFistLeft
            | NpcKind::GolemFistRight
            | NpcKind::Goldfish
            | NpcKind::Piranha
            | NpcKind::Shark
            | NpcKind::CaveBat
            | NpcKind::JungleBat
            | NpcKind::Hellbat
            | NpcKind::VoodooDemon
            | NpcKind::DevourerHead
            | NpcKind::DevourerBody
            | NpcKind::DevourerTail
            | NpcKind::GiantWormHead
            | NpcKind::GiantWormBody
            | NpcKind::GiantWormTail
            | NpcKind::EaterOfWorldsHead
            | NpcKind::EaterOfWorldsBody
            | NpcKind::EaterOfWorldsTail
            // The wyvern chain (`AI_006`'s `:51878` follower /
            // `:52201` head rotations — the same atan2 tilt).
            | NpcKind::WyvernHead
            | NpcKind::WyvernLegs
            | NpcKind::WyvernBody
            | NpcKind::WyvernBody2
            | NpcKind::WyvernBody3
            | NpcKind::WyvernTail
            // The saucer family (`Main.cs:24586-24612`) rotates
            // about its CENTRE (the `origin = halfSize` draw point
            // — the quad the anchors computed sits at that centre,
            // the turret's 8 px lower), and the drone rides the
            // velocity's folded rotation (`NPC.cs:35220-35229`).
            | NpcKind::MartianSaucer
            | NpcKind::MartianSaucerTurret
            | NpcKind::MartianSaucerCannon
            | NpcKind::MartianSaucerCore
            | NpcKind::MartianDrone
            // The Prime family (`AI_032`'s `rotation = velocity.X / 15`
            // and its limbs' dock/aim rotations, `NPC.cs:27689`/
            // `:28151`/`:28350`/`:28656`/`:28891`): the head rolls
            // with its drift and the limbs aim their "up" along the
            // dock or the player.
            | NpcKind::SkeletronPrime
            | NpcKind::PrimeCannon
            | NpcKind::PrimeSaw
            | NpcKind::PrimeVice
            | NpcKind::PrimeLaser
            // The Skeletron hand's dock/strike aim (`AI()`'s
            // aiStyle-12 rotation writes, `NPC.cs:22500`/
            // `:22508`/`:22559` — B-1 H8, the prime-limb v2
            // precedent).
            | NpcKind::SkeletronHand
            // fix12-boss-draw (#40) — the Plantera head's aim roll:
            // `npc_ai_plantera` writes `rotation = atan2(dy, dx)` every
            // tick (`NPC.cs:31864-31865`), and the C#'s generic draw
            // rotates every NPC (`Main.cs:26089`). The hook/tentacle
            // aim writes ride the same generic draw (`NPC.cs:32238`
            // /`:32359`); Phase 3 `update_eye_of_cthulhu` and the two
            // mechanical eyes' shortest-path aim (`:19982`/`:26412`/
            // `:27022`) were likewise being ignored.
            | NpcKind::Plantera
            | NpcKind::PlanterasHook
            | NpcKind::PlanterasTentacle
            | NpcKind::EyeOfCthulhu
            | NpcKind::ServantOfCthulhu
            | NpcKind::Retinazer
            | NpcKind::Spazmatism
            // fix12-boss-draw (#38) — the Skeletron head's hover/spin
            // roll: `update_skeletron` writes `rotation = vx / 15`
            // (`NPC.cs:22051`) and `rotation += facing * 0.3` in the
            // charge/enraged states (`:22178`/`:22265`); the C#'s
            // generic draw rotates every NPC (`Main.cs:26089`).
            | NpcKind::SkeletronHead
            // Betsy's body roll (`AI_110_Betsy`'s `AngleTowards`
            // tail, `NPC.cs:62256-62301`) — the C#'s generic draw
            // rotates every NPC by `npc.rotation` (`Main.cs:26089`).
            | NpcKind::DD2Betsy
            // The Destroyer family (`AI_037`'s follower snap +
            // velocity tilt, `NPC.cs:50021-50033`/`:50206`) and the
            // Probe's sprite-aim (`AI_005` `:50633-50641`).
            | NpcKind::TheDestroyer
            | NpcKind::TheDestroyerBody
            | NpcKind::TheDestroyerTail
            | NpcKind::Probe
            // S1-D-3 W-9 fishron wiring — the boss's charge aim /
            // spin rotation (`AI_069`'s rotation tracking,
            // `NPC.cs:48888-48975`) and the Sharkron pair's dash
            // tilt (`NPC.cs:35018-35022`/`:35073-35077`).
            | NpcKind::DukeFishron
            | NpcKind::Sharkron
            | NpcKind::Sharkron2
            // W4-d38 sheets phase (b2/b4) — the rotation whitelist:
            // ONLY kinds whose ported AI/FindFrame writes `rotation`
            // join (the C#'s generic draw rotates every NPC,
            // `Main.cs:26089`, but the port gates per kind). The
            // style-8 casters (281-286, `NPC.cs:20817-21376`), the
            // style-3 shooters (287/290-296), the style-1 slime hops
            // (302/304/333-336) and the style-7 critters
            // (299/300/303/337) write NONE (the slime balloon-freeze
            // zero is not a tilt) — they stay OUT. In here: the 289
            // skull's aim (`NPC.cs:21750-21766`), the 297/298 birds'
            // vx*0.1 (`:73634`), the 301 raven's vx*0.1 (`:73589`).
            | NpcKind::GiantCursedSkull
            | NpcKind::BirdBlue
            | NpcKind::BirdRed
            | NpcKind::Raven
            // W4-d38 sheets phase (b5/b6): the 317/318 eyes' atan2
            // (`NPC.cs:74019-74031`), the 316 ghost's vx*0.1
            // (`:74858`), the 328 blade's atan2+1.57 (`:33296`/
            // `:33305`/`:33340`).
            | NpcKind::DemonEyeOwl
            | NpcKind::DemonEyeSpaceship
            | NpcKind::Ghost
            | NpcKind::PumpkingBlade
            // The small-kinds wiring wave: the BlazingWheel's spin
            // (`NPC.cs:24626`/`:24645`, ±0.13/tick) and the Dungeon
            // Spirit's aim (`NPC.cs:32753`, the atan2 - 1.57).
            | NpcKind::BlazingWheel
            | NpcKind::DungeonSpirit
            // W4-d34: the Cursed Skull's aim rotation (`NPC.cs:21750-21766`).
            | NpcKind::CursedSkull
            // W4-d34: the Bone Serpent's chain rotation (`NPC.cs:51878`/
            // `:52201`) and the Harpy's velocity tilt (`:74858`).
            | NpcKind::BoneSerpentHead
            | NpcKind::BoneSerpentBody
            | NpcKind::BoneSerpentTail
            | NpcKind::Harpy
            // W4-d34 (phase 3): the Vulture's velocity tilt
            // (`NPC.cs:73540`), the Demon's (`:73891`), the
            // BlueJellyfish's chase aim / idle tilt (`:24291`/
            // `:24334`/`:24390`).
            | NpcKind::Vulture
            | NpcKind::Demon
            | NpcKind::BlueJellyfish
            // W4-d34 (phase 4, merge-side): the Dungeon Guardian's
            // enraged spin (`NPC.cs:22260`).
            | NpcKind::DungeonGuardian
            // W4-d40 sheets phase (merge-side fold, 367 §1 step 4): the
            // 421-490 band's rotation writers (the C# AI / FindFrame
            // `npc.rotation` census). 442 GoldBird (`NPC.cs:73634`, the
            // 74/297/298/442 bird group's `velocity.X * 0.1`), 444
            // GoldButterfly (`:72745`, the 356/444/653/661 group's
            // `velocity.X * 0.3`), 448 GoldWorm + 484 EnchantedNightcrawler
            // (`:72804`/`:72818`/`:72823`, the 357/448/484/606 crawler
            // group's `+= direction * 0.1` + slope ±0.785), 485/486/487
            // Grubby/Sluggy/Buggy (`:72859`/`:72873`/`:72878`, the same
            // crawler tilt), 454-459 the Cultist Dragon chain (`AI_006`'s
            // `:51878` follower atan2 + 1.57 / `:52201` head atan2 + PI/2),
            // 461 CreatureFromTheDeep (`:75328`/`:75343` wet atan2 blend +
            // dry decay), 467 DeadlySphere (`AI_085`'s `:36991`
            // `+= direction * 0.3` spin / `:37037` `velocity.X * 0.1`),
            // 469 ThePossessed (`:75668` atan2 + 1.57 lunge, ai[2] == 1),
            // 472 ShadowFlameApparition (`:71386` atan2(vY*dir, vX*dir)),
            // 477 Mothron (`AI_088`'s `:37886` (rot*9 + vX*0.1)/10 blend),
            // 478 MothronEgg (`AI_089`'s `:38357`/`:38362`
            // `+= vX * 0.02/0.04`), 479 MothronSpawn (`AI_090`'s `:38399`
            // (rot*9 + vX*0.1)/10 blend), 483 GraniteFlyer (`:75185`
            // `+= vX * 0.2` / `:75199` `= vX * 0.1`). The CrimsonGoldfish
            // 465 row drops with d40's dup port (c4 owns @465 — its kept
            // impl re-adds the `AI_016` `:24010` tilt at the small-lanes
            // splice).
            | NpcKind::GoldBird
            | NpcKind::GoldButterfly
            | NpcKind::GoldWorm
            | NpcKind::CultistDragonHead
            | NpcKind::CultistDragonBody1
            | NpcKind::CultistDragonBody2
            | NpcKind::CultistDragonBody3
            | NpcKind::CultistDragonBody4
            | NpcKind::CultistDragonTail
            | NpcKind::CreatureFromTheDeep
            | NpcKind::DeadlySphere
            | NpcKind::ThePossessed
            | NpcKind::ShadowFlameApparition
            | NpcKind::Mothron
            | NpcKind::MothronEgg
            | NpcKind::MothronSpawn
            | NpcKind::GraniteFlyer
            | NpcKind::EnchantedNightcrawler
            | NpcKind::Grubby
            | NpcKind::Sluggy
            | NpcKind::Buggy
            // W4-d42 rotation census (research/238 §7) - ONLY the kinds
            // whose PORTED machines write rotation join. IN: the 578
            // bug's vx*0.1 (`NPC.cs:68753-68754`, FindFrame), the 593 walker's
            // air tilt (`:75926`/`:75959`), the 603/609 waterfowl's vx*0.1
            // (`:73870`/`:73802`), the Owl's vx*0.1 (`:73684`), the
            // BloodSquid's hover Aim tilt (`HoverParams::BLOOD_SQUID`,
            // `:50643-50646`) and the GoblinShark's spin wrap
            // (`:68468-68499`, FindFrame). MERGE-SIDE (367 s1): the
            // fairies' vx*0.1 (`:69838`) rows drop with the d33-owned
            // 583-585 dups (d33's kept impl re-adds them). OUT (C# writes
            // exist but the port's machine does not write yet - they join
            // with their axis-wiring commits): 594 balloon (`AI_113`
            // `:47919`, d33-owned), 618 nautilus (`AI_117`
            // `:47248-47430`), 626/627 seahorses
            // (`AI_118` `:47082`/`:47107`), 621-623 eel chain (`AI_006`
            // — `is_worm` membership deferred, ANALYSIS deviation 6).
            // The style-3 walkers (580/582/586/590/591/624/630) write
            // NONE: `AI_003`'s rotation arms are type-471/427/185/428
            // local (`:56507`/`:58627-58640`/`:58824-58840`), none of
            // ours; the style-7 critters and the unwired 111-119 idle
            // stand-ins write none either.
            // W4-c4 merge fold (the d40/d35 precedent): the style-44
            // swimmers' tilts (the antlions' AI tilt `NPC.cs:30963`/
            // `:30996`, the fish's FindFrame tilt `:74768`/`:74773`) +
            // the style-16 swimmers' `vy * direction * 0.1` (`:24008-
            // 24019`) / the Dolphin's leap tilt (`:23607-23615`). The
            // canonical FlyingFish/CorruptGoldfish/BloodFeeder ride c4's
            // machines now (the E8 keep-one) - their rows join here;
            // Pufferfish/Orca join with d43.
            | NpcKind::FlyingFish
            | NpcKind::GiantFlyingAntlion
            | NpcKind::FlyingAntlion
            | NpcKind::EyeballFlyingFish
            | NpcKind::CorruptGoldfish
            | NpcKind::Arapaima
            | NpcKind::BloodFeeder
            | NpcKind::CrimsonGoldfish
            | NpcKind::GoldGoldfish
            | NpcKind::Pupfish
            | NpcKind::Dolphin
            // W4-c10 merge fold: the waterfowl swimmers' flight tilt
            // (the FindFrame vx*0.1, NPC.cs:73772-73886). The GoldBird /
            // GoldButterfly / crawler rows already sit in the W4-d40/d34
            // blocks above (the c8/c10 superset - the canonical kinds).
            | NpcKind::Duck2
            | NpcKind::DuckWhite2
            | NpcKind::Seagull2
            | NpcKind::Grebe2
            // W4-c9 merge fold: the snail trio's quadrant rotation +
            // ease (the AI_067 Collision_MoveSnailOnSlopes replacement,
            // NPC.cs:92568-92571); the GoldBird's vx*0.1 tilt (the
            // case-442 FindFrame, :73630) is the W4-d40 row above. The
            // Shimmerfly is c7's row.
            | NpcKind::Snail
            | NpcKind::GlowingSnail
            | NpcKind::MagmaSnail
            // W4-c8 merge fold: the crawling critters' airborne tilt
            // (the FindFrame vx*0.1 / digger aim writes, NPC.cs:72774-
            // 72883); the canonical d40 kinds (GoldWorm,
            // EnchantedNightcrawler, Grubby, Sluggy, Buggy) ride c8's
            // machine now and sit in the W4-d40 block above.
            | NpcKind::Worm
            | NpcKind::TruffleWorm
            | NpcKind::TruffleWormDigger
            | NpcKind::Maggot
            // W4-c7 merge fold: the Shimmerfly's velocity tilt (the
            // aiStyle-64 arm's rotation = velocity.X * 0.3 tail,
            // NPC.cs:34234-34237); the other three fireflies write none.
            | NpcKind::Shimmerfly
            | NpcKind::DD2LightningBug
            | NpcKind::GoldGoldfishWalker
            | NpcKind::Owl
            | NpcKind::BloodSquid
            | NpcKind::GoblinShark
            // W4-d35 sheets phase (merge-side fold, 367 s1 step 6): the
            // 71-140 band's rotation writers. The FindFrame velocity
            // tilts - 74 the Bird (`NPC.cs:73634`, the 297/298/442 group's
            // `velocity.X * 0.1`), 75 the Pixie (`:74122`), 82 the Wraith
            // + 93 the Giant Bat + 137 the Illuminant Bat (`:74858`, the
            // 48/49/51/60 bat-flap group), 94 the Corruptor (`AI_005`'s
            // `:50645` atan2 - 1.57 aim), 102 the Angler Fish (`AI_016`'s
            // `:24010` +/-0.2-clamped `velocity.Y * direction * 0.1`),
            // 116 The Hungry II (`:74095`/`:74100` atan2 + the 3.14 flip),
            // 121 the Slimer (`:74042`, the demon-eye group's
            // `velocity.X * 0.1`); the 112 Vile Spit's aiStyle-9 spin
            // (`NPC.cs:21568`, `rotation += 0.4 * direction`); the
            // 83/84/95/96/97/98/99/100/101 chain/spin rotations.
            | NpcKind::Bird
            | NpcKind::Pixie
            | NpcKind::Wraith
            | NpcKind::GiantBat
            | NpcKind::Corruptor
            | NpcKind::AnglerFish
            | NpcKind::TheHungryII
            | NpcKind::Slimer
            | NpcKind::IlluminantBat
            | NpcKind::VileSpit
            | NpcKind::DiggerHead
            | NpcKind::DiggerBody
            | NpcKind::DiggerTail
            | NpcKind::SeekerHead
            | NpcKind::SeekerBody
            | NpcKind::SeekerTail
            | NpcKind::Clinger
            | NpcKind::CursedHammer
            | NpcKind::EnchantedSword
            // W4-d23 merge-side fold: the 13 rotation writers the inline
            // whitelist carried (man-eater atan2 aim :22734-22750, SolarFlare
            // homing :21499, the flyers' FindFrame velocity tilt :74858) —
            // the stale inline whitelist dropped for the ONE gate.
            | NpcKind::AngryTrapper
            | NpcKind::FlyingSnake
            | NpcKind::FungiBulb
            | NpcKind::GiantFlyingFox
            | NpcKind::GiantFungiBulb
            | NpcKind::IceBat
            | NpcKind::Lavabat
            | NpcKind::ManEater
            | NpcKind::RedDevil
            | NpcKind::Snatcher
            | NpcKind::SolarFlare
            | NpcKind::SporeBat
            | NpcKind::VampireBat
    )
}

pub(crate) fn make_npc_assets(atlas: &Atlas) -> NpcAssets {
    NpcAssets {
        slime: npc_tex(atlas, "NPC_1"),
        eye: npc_tex(atlas, "NPC_2"),
        wandering_eye: npc_tex(atlas, "NPC_133"),
        zombie: npc_tex(atlas, "NPC_3"),
        guide: npc_tex(atlas, "NPC_22"),
        merchant: npc_tex(atlas, "NPC_17"),
        dryad: npc_tex(atlas, "NPC_20"),
        nurse: npc_tex(atlas, "NPC_18"),
        arms_dealer: npc_tex(atlas, "NPC_19"),
        demolitionist: npc_tex(atlas, "NPC_38"),
        painter: npc_tex(atlas, "NPC_227"),
        witch_doctor: npc_tex(atlas, "NPC_228"),
        clothier: npc_tex(atlas, "NPC_54"),
        travelling_merchant: npc_tex(atlas, "NPC_368"),
        angler: npc_tex(atlas, "NPC_369"),
        wizard: npc_tex(atlas, "NPC_108"),
        bound_wizard: npc_tex(atlas, "NPC_106"),
        mechanic: npc_tex(atlas, "NPC_124"),
        bound_mechanic: npc_tex(atlas, "NPC_123"),
        stylist: npc_tex(atlas, "NPC_353"),
        webbed_stylist: npc_tex(atlas, "NPC_354"),
        tax_collector: npc_tex(atlas, "NPC_441"),
        golfer: npc_tex(atlas, "NPC_588"),
        sleeping_golfer: npc_tex(atlas, "NPC_589"),
        zoologist: npc_tex(atlas, "NPC_633"),
        princess: npc_tex(atlas, "NPC_663"),
        dye_trader: npc_tex(atlas, "NPC_207"),
        party_girl: npc_tex(atlas, "NPC_208"),
        sleeping_angler: npc_tex(atlas, "NPC_376"),
        eoc: npc_tex(atlas, "NPC_4"),
        queen_bee: npc_tex(atlas, "NPC_222"),
        skeletron_head: npc_tex(atlas, "NPC_35"),
        wof: npc_tex(atlas, "NPC_113"),
        // W4-d127 — `Main.DrawWoF`'s sheets (`Main.cs:38402`/`:38494`).
        wof_body: npc_tex(atlas, "WallOfFlesh"),
        wof_chain12: npc_tex(atlas, "Chain12"),
        wof_chain4: npc_tex(atlas, "Chain4"),
        chain5: npc_tex(atlas, "Chain5"),
        chain14: npc_tex(atlas, "Chain14"),
        chain24: npc_tex(atlas, "Chain24"),
        chain25: npc_tex(atlas, "Chain25"),
        destroyer: npc_tex(atlas, "NPC_134"),
        // The Destroyer / Pumpking overlays (`TextureAssets.Dest/Probe/
        // PumpkingCloak/PumpkingFace`). They ride `assets.rs`'s
        // `STATIC_SHEET_NAMES`, so the lookups resolve from the packed atlas.
        pumpking_cloak: npc_tex(atlas, "PumpkingCloak"),
        pumpking_face: npc_tex(atlas, "PumpkingFace"),
        wraith_eye: npc_tex_if_packed(atlas, "Wraith_Eyes"),
        santa_tank: npc_tex_if_packed(atlas, "SantaTank"),
        dest_glow: std::array::from_fn(|i| npc_tex(atlas, &format!("Dest{}", i + 1))),
        probe_glow: npc_tex(atlas, "Probe"),
        prime: npc_tex(atlas, "NPC_127"),
        retinazer: npc_tex(atlas, "NPC_125"),
        spazmatism: npc_tex(atlas, "NPC_126"),
        eye_laser: npc_tex(atlas, "Eye_Laser"),
        extra_289: npc_tex_if_packed(atlas, "Extra_289"),
        glow_224: npc_tex_if_packed(atlas, "Glow_224"),
        extra_89: npc_tex_if_packed(atlas, "Extra_89"),
        extra_59: npc_tex_if_packed(atlas, "Extra_59"),
        extra_76: npc_tex_if_packed(atlas, "Extra_76"),
        extra_129: npc_tex_if_packed(atlas, "Extra_129"),
        antlion: npc_tex_if_packed(atlas, "AntlionBody"),
        plantera: npc_tex(atlas, "NPC_262"),
        brain: npc_tex(atlas, "NPC_266"),
        creeper: npc_tex(atlas, "NPC_267"),
        bound_goblin: npc_tex(atlas, "NPC_105"),
        goblin_tinkerer: npc_tex(atlas, "NPC_107"),
        golem: npc_tex(atlas, "NPC_245"),
        golem_head: npc_tex(atlas, "NPC_246"),
        golem_fist: npc_tex(atlas, "NPC_247"),
        golem_fist_right: npc_tex_if_packed(atlas, "NPC_248"),
        golem_head_free: npc_tex(atlas, "NPC_249"),
        deerclops: npc_tex(atlas, "NPC_668"),
        skeletron_hand: npc_tex(atlas, "NPC_36"),
        skeletron_arm: npc_tex_if_packed(atlas, "Arm_Bone"),
        skeletron_arm3: npc_tex_if_packed(atlas, "Arm_Bone_3"),
        wof_eye: npc_tex(atlas, "NPC_114"),
        prime_cannon: npc_tex(atlas, "NPC_128"),
        prime_saw: npc_tex(atlas, "NPC_129"),
        prime_vice: npc_tex(atlas, "NPC_130"),
        prime_laser: npc_tex(atlas, "NPC_131"),
        prime_arm: npc_tex(atlas, "Arm_Bone_2"),
        plantera_chain: npc_tex(atlas, "Chain26"),
        plantera_tentacle_chain: npc_tex(atlas, "Chain27"),
        npc_sheets: PILLAR_SHEETS
            .iter()
            .chain(PUMPKIN_SHEETS)
            .chain(FROST_SHEETS)
            .chain(WAVE_A_SHEETS)
            .chain(HOLIDAY_ZOMBIE_SHEETS)
            .chain(BLOOD_MOON_SHEETS)
            .chain(SNOW_SHEETS)
            .chain(BEE_SHEETS)
            .chain(PLANTERA_MINION_SHEETS)
            .chain(DESTROYER_SHEETS)
            .chain(FISHRON_SHEETS)
            .chain(D38_B1_SHEETS)
            .chain(D38_B2_SHEETS)
            .chain(D38_B3_SHEETS)
            .chain(D38_B4_SHEETS)
            .chain(D38_B5_SHEETS)
            .chain(D38_B6_SHEETS)
            .chain(D38_B7_SHEETS)
            .chain(G5_CASTER_SHEETS)
            .chain(SMALL_KIND_SHEETS)
            .chain(D37_SHEETS)
            .chain(D40_SHEETS)
            .chain(D35_SHEETS)
            .chain(STYLE10_SHEETS)
            .chain(STYLE44_SHEETS)
            .chain(STYLE16_SHEETS)
            .chain(DRAGONFLY_SHEETS)
            .chain(FAIRY_BALLOON_SHEETS)
            .chain(FIREFLY_SHEETS)
            .chain(CRAWLER_SHEETS)
            .chain(SNAIL_SHEETS)
            .chain(GOLD_CRITTER_SHEETS)
            .chain(WATERFOWL_SHEETS)
            .chain(CRITTER_TAIL_SHEETS)
            .chain(MANEATER_SHEETS)
            .chain(SPIT_FLARE_SHEETS)
            .chain(FLYER14_SHEETS)
            .chain(PUMPKING_BLADE_SHEET)
            .chain(DD2_LIGHTNING_BUG_SHEET)
            .chain(D125_SHEETS)
            .chain(KIND_WIRE_1_SHEETS)
            .chain(KIND_WIRE_2_SHEETS)
            .chain(KIND_WIRE_3_SHEETS)
            .chain(KIND_WIRE_4_SHEETS)
            .chain(VAMPIRE_SHEET)
            .chain(DESERT_SHEETS)
            .chain(CULTIST_DRAGON_SHEETS)
            .chain(CRITTER_SHEETS)
            .chain(CAVERN_SHEETS)
            .chain(TOMB_SOLAR_SHEETS)
            .chain(ANCIENT_GHOUL_SHEETS)
            .chain(LAMIA_SCORPION_SHEETS)
            .chain(BASILISK_SOUL_SHEETS)
            .chain(CRITTER_TUMBLER_SHEETS)
            .chain(LUCK_CRITTER_SHEETS)
            .chain(TOWN_PET_SHEETS)
            .chain(W4_D43_SHEETS)
            .chain(D36_SHEETS)
            .chain(AUDIT4_NPC_SHEETS)
            .filter_map(|&id| {
                npc_tex(atlas, &format!("NPC_{id}")).map(|t| (id as u16, t))
            })
            .collect(),
        empress_halo: npc_tex(atlas, "Extra_188"),
        empress_wings: npc_tex(atlas, "Extra_159"),
        empress_phase2_wings: npc_tex(atlas, "Extra_187"),
        empress_arm_left: npc_tex(atlas, "Extra_158"),
        empress_arm_right: npc_tex(atlas, "Extra_160"),
        empress_body_shader: npc_tex(atlas, "Extra_157"),
        prime_eyes: npc_tex(atlas, "Bone_Eyes"),
        bone_laser: npc_tex(atlas, "Bone_Laser"),
        pumpking_arm: npc_tex(atlas, "PumpkingArm"),
        skeleton: npc_tex(atlas, "NPC_21"),
        undead_miner: npc_tex(atlas, "NPC_44"),
        cave_bat: npc_tex(atlas, "NPC_49"),
        jungle_bat: npc_tex(atlas, "NPC_51"),
        hellbat: npc_tex(atlas, "NPC_60"),
        voodoo_demon: npc_tex(atlas, "NPC_66"),
        eater_of_souls: npc_tex(atlas, "NPC_6"),
        hornet: npc_tex(atlas, "NPC_42"),
        meteor_head: npc_tex(atlas, "NPC_23"),
        goblin_sorcerer: npc_tex(atlas, "NPC_29"),
        desert_djinn: npc_tex(atlas, "NPC_533"),
        snowman_gangsta: npc_tex(atlas, "NPC_143"),
        snow_balla: npc_tex(atlas, "NPC_144"),
        mystery_snowman: npc_tex(atlas, "NPC_145"),
        martian_officer: npc_tex(atlas, "NPC_383"),
        gray_grunt: npc_tex(atlas, "NPC_385"),
        martian_engineer: npc_tex(atlas, "NPC_386"),
        gigazapper: npc_tex(atlas, "NPC_389"),
        martian_walker_big: npc_tex(atlas, "NPC_520"),
        martian_probe: npc_tex(atlas, "NPC_399"),
        martian_drone: npc_tex(atlas, "NPC_388"),
        force_bubble: npc_tex(atlas, "NPC_384"),
        martian_turret: npc_tex(atlas, "NPC_387"),
        brain_scrambler: npc_tex(atlas, "NPC_381"),
        ray_gunner: npc_tex(atlas, "NPC_382"),
        scutlix_rider: npc_tex(atlas, "NPC_390"),
        scutlix: npc_tex(atlas, "NPC_391"),
        saucer: npc_tex(atlas, "NPC_392"),
        saucer_turret: npc_tex(atlas, "NPC_393"),
        saucer_cannon: npc_tex(atlas, "NPC_394"),
        saucer_core: npc_tex(atlas, "NPC_395"),
        dutchman: npc_tex(atlas, "NPC_491"),
        dutchman_cannon: npc_tex(atlas, "NPC_492"),
        dutchman_extra: std::array::from_fn(|i| {
            npc_tex_if_packed(atlas, &format!("Extra_{}", 40 + i))
        }),
        dd2_goblins: npc_tex(atlas, "NPC_553"),
        dd2_bombers: npc_tex(atlas, "NPC_555"),
        dd2_bombers_t2: npc_tex(atlas, "NPC_556"),
        dd2_bombers_t3: npc_tex(atlas, "NPC_557"),
        dd2_javelins: npc_tex(atlas, "NPC_561"),
        dd2_javelins_t2: npc_tex(atlas, "NPC_562"),
        dd2_javelins_t3: npc_tex(atlas, "NPC_563"),
        dd2_goblin_t1: npc_tex(atlas, "NPC_552"),
        dd2_goblin_t3: npc_tex(atlas, "NPC_554"),
        dd2_skeletons: npc_tex(atlas, "NPC_566"),
        dd2_skeletons_t3: npc_tex(atlas, "NPC_567"),
        dark_mage: npc_tex(atlas, "NPC_564"),
        betsy: npc_tex(atlas, "NPC_551"),
        wither_beast: npc_tex(atlas, "NPC_568"),
        dd2_wyverns: npc_tex(atlas, "NPC_558"),
        dd2_wyverns_t2: npc_tex(atlas, "NPC_559"),
        dd2_wyverns_t3: npc_tex(atlas, "NPC_560"),
        dd2_gliders: npc_tex(atlas, "NPC_574"),
        dd2_gliders_t3: npc_tex(atlas, "NPC_575"),
        dark_mage_t3: npc_tex(atlas, "NPC_565"),
        wither_beast_t3: npc_tex(atlas, "NPC_569"),
        dd2_drakins: npc_tex(atlas, "NPC_570"),
        dd2_drakins_t3: npc_tex(atlas, "NPC_571"),
        dd2_kobolds: npc_tex(atlas, "NPC_572"),
        dd2_kobolds_t3: npc_tex(atlas, "NPC_573"),
        dd2_ogres: npc_tex(atlas, "NPC_576"),
        dd2_ogres_t3: npc_tex(atlas, "NPC_577"),
        tavern: npc_tex(atlas, "NPC_550"),
        crystal: npc_tex(atlas, "NPC_548"),
        glow_crystal: npc_tex(atlas, "Glow_239"),
        cultist: npc_tex(atlas, "NPC_439"),
        extra_30: npc_tex(atlas, "Extra_30"),
        tower_stardust: npc_tex(atlas, "NPC_493"),
        tower_nebula: npc_tex(atlas, "NPC_507"),
        tower_solar: npc_tex(atlas, "NPC_517"),
        tower_vortex: npc_tex(atlas, "NPC_422"),
        ml_torso: npc_tex(atlas, ML_TORSO_SHEET),
        ml_core_plate: npc_tex(atlas, ML_CORE_PLATE_SHEET),
        ml_hand_base: npc_tex(atlas, ML_HAND_BASE_SHEET),
        ml_eye: npc_tex(atlas, ML_EYE_SHEET),
        ml_core_arm: npc_tex(atlas, ML_CORE_ARM_SHEET),
        ml_hand_arm: npc_tex(atlas, ML_HAND_ARM_SHEET),
        ml_head_face: npc_tex(atlas, ML_HEAD_FACE_SHEET),
        ml_connector25: npc_tex(atlas, ML_CONNECTOR25_SHEET),
        ml_connector26: npc_tex(atlas, ML_CONNECTOR26_SHEET),
        ml_connector29: npc_tex(atlas, ML_CONNECTOR29_SHEET),
        glow_stardust: npc_tex(atlas, "Glow_132"),
        glow_nebula: npc_tex(atlas, "Glow_143"),
        glow_vortex: npc_tex(atlas, "Glow_149"),
        glow_solar: npc_tex(atlas, "Glow_162"),
        pirates: npc_tex(atlas, "NPC_212"),
        pirate_mate: npc_tex(atlas, "NPC_213"),
        pirate_archer: npc_tex(atlas, "NPC_214"),
        pirate_corsair: npc_tex(atlas, "NPC_215"),
        pirate_captain: npc_tex(atlas, "NPC_216"),
        goblin_thief: npc_tex(atlas, "NPC_27"),
        goblin_warrior: npc_tex(atlas, "NPC_28"),
        goblin_archer: npc_tex(atlas, "NPC_111"),
        goblin_peon: npc_tex(atlas, "NPC_26"),
        goblin_summoner: npc_tex(atlas, "NPC_471"),
        tim: npc_tex(atlas, "NPC_45"),
        dark_caster: npc_tex(atlas, "NPC_32"),
        fire_imp: npc_tex(atlas, "NPC_24"),
        chaos_ball: npc_tex(atlas, "NPC_30"),
        burning_sphere: npc_tex(atlas, "NPC_25"),
        water_sphere: npc_tex(atlas, "NPC_33"),
        goldfish: npc_tex(atlas, "NPC_55"),
        piranha: npc_tex(atlas, "NPC_58"),
        shark: npc_tex(atlas, "NPC_65"),
        devourer_head: npc_tex(atlas, "NPC_7"),
        devourer_body: npc_tex(atlas, "NPC_8"),
        devourer_tail: npc_tex(atlas, "NPC_9"),
        giant_worm_head: npc_tex(atlas, "NPC_10"),
        giant_worm_body: npc_tex(atlas, "NPC_11"),
        giant_worm_tail: npc_tex(atlas, "NPC_12"),
        eow_head: npc_tex(atlas, "NPC_13"),
        eow_body: npc_tex(atlas, "NPC_14"),
        eow_tail: npc_tex(atlas, "NPC_15"),
        king_slime: npc_tex(atlas, "NPC_50"),
        ninja: npc_tex(atlas, NINJA_SHEET),
        queen_slime_wings: npc_tex(atlas, QUEEN_SLIME_WINGS_SHEET),
        eye_of_cthulhu: npc_tex(atlas, "NPC_4"),
        servant_of_cthulhu: npc_tex(atlas, "NPC_5"),
        hungry: npc_tex(atlas, "NPC_115"),
        leech: npc_tex(atlas, "NPC_117"),
        leech_body: npc_tex(atlas, "NPC_118"),
        leech_tail: npc_tex_if_packed(atlas, "NPC_119"),
    }
}

/// UV of one slime / demon-eye frame (two frames stacked vertically).
fn npc_frame_uv(tex: &BgTex, frame_h: f32, frame: u32) -> [f32; 4] {
    let dv = (tex.uv[3] - tex.uv[1]) * (frame_h / tex.h);
    let r = frame as f32;
    [
        tex.uv[0],
        tex.uv[1] + dv * r,
        tex.uv[2],
        tex.uv[1] + dv * (r + 1.0),
    ]
}

/// The windy balloon's 8-column colour strip (`Main.cs:24347`'s
/// `value25.Frame(8, 1, frame.Y)` — `Utils.Frame`: INTEGER cell width,
/// the column index the FindFrame case's raw `ai[2]` write gives).
fn balloon_frame_uv(tex: &BgTex, col: u32) -> [f32; 4] {
    let du = (tex.uv[2] - tex.uv[0]) / 8.0;
    let c = col as f32;
    [
        tex.uv[0] + du * c,
        tex.uv[1],
        tex.uv[0] + du * (c + 1.0),
        tex.uv[3],
    ]
}

/// I7-9 — the Deerclops' Bottom-anchor X lean (`Main.cs:26341-26349`):
/// `origin.X = 106` when `spriteDirection == 1`, else
/// `rectangle.Width - 106` (= 114). The draw's left edge is
/// `Bottom.X - origin.X`, i.e. `cx - 106` for the +1 side and `cx - 114`
/// for the -1 side. The anchor is `cx + lean - cw/2` with `cw/2 = 110`, so
/// the lean is `+4`/`-4`. The port had the signs inverted (an 8-px error
/// plus a mirrored lean). NOTE: the I7-9 verdict maps this side flag to
/// `facing`; `AI_123` only writes `spriteDirection` in the goHome branch
/// (`NPC.cs:44661-44664`) while the port pins `sprite_dir = -1`
/// (`npc.rs:update_deerclops`) — the `facing`↔`sprite_dir` caveat is
/// recorded in the task report.
fn deerclops_lean(facing: i32) -> f32 {
    if facing > 0 {
        4.0
    } else {
        -4.0
    }
}

/// The Deerclops' 5x5 grid cell (`DrawNPCDirect_Deerclops`'s
/// `value.Frame(5, 5, frame.Y / 5, frame.Y % 5, 2, 2)`, `Main.cs:26338`):
/// NPC_668's 1090x1200 sheet is 5x5 cells of 218x240 drawn 220x242 (the
/// +2/+2 size offsets), the cell index in `npc.frame` (0..24).
fn deerclops_frame_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 5.0, span.1 / 5.0);
    let (ox, oy) = (span.0 * (2.0 / tex.w), span.1 * (2.0 / tex.h));
    let (col, row) = (cell / 5, cell % 5);
    let (c, r) = (col as f32, row as f32);
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r,
        tex.uv[0] + du * (c + 1.0) + ox,
        tex.uv[1] + dv * (r + 1.0) + oy,
    ]
}

/// W4-d43 — the Queen Slime's 2x16 grid cell (`Main.cs:24108`'s
/// `value17.Frame(2, 16, num100 / num99, num100 % num99)`): NPC_657's 360x1952
/// sheet is 2 columns x 16 rows of 180x122 cells (the `frame.Width = 180`
/// override, `NPC.cs:66851`); the cell index rides `npc.frame` (0..31).
fn queen_slime_frame_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 2.0, span.1 / 16.0);
    let (col, row) = (cell / 16, cell % 16);
    let (c, r) = (col as f32, row as f32);
    // I7-11 — `rectangle4.Inflate(0, -2)` (`Main.cs:24109`) trims 2 px off
    // the cell's top and bottom: the source rect is 180x118, not 180x122.
    let dv_px = span.1 / tex.h;
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r + 2.0 * dv_px,
        tex.uv[0] + du * (c + 1.0),
        tex.uv[1] + dv * (r + 1.0) - 2.0 * dv_px,
    ]
}

/// fix15 H36 — the Dark Mage's 5x9 grid cell (`Main.cs:24374-24378`'s
/// `value.Frame(5, 9, frame.Y / 9, frame.Y % 9)`): NPC_564/565 are 600x972
/// sheets, 5 columns x 9 rows of 120x108 cells; the cell index rides
/// `npc.frame` (0..44, the `FindFrame` case 564/565 `y3` ladder,
/// `NPC.cs:68877`).
fn dark_mage_frame_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 5.0, span.1 / 9.0);
    let (col, row) = (cell / 9, cell % 9);
    let (c, r) = (col as f32, row as f32);
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r,
        tex.uv[0] + du * (c + 1.0),
        tex.uv[1] + dv * (r + 1.0),
    ]
}

/// B08 — the Ogre's 5x10 grid cell (`Main.cs:23792`'s
/// `value19.Frame(5, 10, frame.Y / 10, frame.Y % 10)`): NPC_576/577 are
/// 1162x1740 sheets. `Utils.Frame` INTEGER-divides the sheet, so each cell is
/// 232x174 px (the last column leaves the 2 px remainder unused) — dividing
/// the UV span by 5 would smear that remainder across every column.
fn ogre_frame_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let cw = (tex.w as u32 / 5) as f32;
    let ch = (tex.h as u32 / 10) as f32;
    let pu = (tex.uv[2] - tex.uv[0]) / tex.w;
    let pv = (tex.uv[3] - tex.uv[1]) / tex.h;
    let (col, row) = (cell / 10, cell % 10);
    let x = col as f32 * cw;
    let y = row as f32 * ch;
    [
        tex.uv[0] + x * pu,
        tex.uv[1] + y * pv,
        tex.uv[0] + (x + cw) * pu,
        tex.uv[1] + (y + ch) * pv,
    ]
}

/// W4-d43 — the distressed Foxparks' 6x27 grid cell (`Main.cs:24317`'s
/// `value.Frame(6, 27, frame.Y / 9, frame.Y % 9)`): NPC_696's 384x1242 sheet
/// is 6 columns x 27 rows of 64x46 cells; the cell index rides `npc.frame`.
fn foxparks_frame_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 6.0, span.1 / 27.0);
    let (col, row) = (cell / 9, cell % 9);
    let (c, r) = (col as f32, row as f32);
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r,
        tex.uv[0] + du * (c + 1.0),
        tex.uv[1] + dv * (r + 1.0),
    ]
}

/// W4-d43/I7-11 — the Queen Slime's grid draw (`Main.cs:24101-24110`):
/// `position = Bottom; position.Y += 2`, the cell rect is inflated by
/// `(0, -2)` (122 → 118 px) and the origin is `rect.Size() * (0.5, 1)`.
/// The body is therefore Bottom-anchored, not box-centre anchored. The
/// wings (`Extra[185]`) are a separate ≤50 %-life pass.
/// c19732 — the seam returns the SCALED C# top-left
/// (`Bottom + 2 - origin.Y * scale`, `CenterX - origin.X * scale`), so
/// `draw_npcs` skips its centre-size scale correction for this kind.
fn queen_slime_draw<'a>(
    tex: Option<&'a BgTex>,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(118.0, |t| t.h / 16.0 - 4.0);
    let fw = tex.map_or(180.0, |t| t.w / 2.0);
    let s = n.scale;
    (
        tex,
        fh,
        [fw, fh],
        [
            n.x + w * 0.5 - fw * 0.5 * s,
            n.y + h + 2.0 - fh * s,
        ],
    )
}

/// W4-d43/F533 c2111 (a16-102) — the distressed Foxparks' grid frame: the
/// 64x46 cell; the C# draw (`Main.cs:24313-24341`) anchors at `Bottom` with
/// origin `(fw/2, fh - 4)`, adds the two `+18`-row ghost copies and the
/// `ai[0] == 2` emote bubble — all wired in the draw branch now, so this
/// seam only supplies the sheet, row height and cell size (plus the
/// c19735 C#-equivalent SCALED top-left `[Bottom.X - fw*s/2,
/// Bottom.Y - (fh - 4)*s]`, which the draw branch recomputes itself).
fn foxparks_draw<'a>(
    tex: Option<&'a BgTex>,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(46.0, |t| t.h / 27.0);
    let fw = tex.map_or(64.0, |t| t.w / 6.0);
    let s = n.scale;
    (
        tex,
        fh,
        [fw, fh],
        [
            n.x + w * 0.5 - fw * 0.5 * s,
            n.y + h - (fh - 4.0) * s,
        ],
    )
}

/// The humanoid walkers' draw: the sheet's real row (`vanilla_row_h`'s
/// INTEGER `Height() / Main.npcFrameCount[type]` division, `NPC.cs:67525-67533`
/// — 56 for most humanoids, the Tim's 70) at the generic anchor — the frame
/// centred on the box's centre-X, its centre 4 px below the box's bottom
/// (`Main.cs:26088-26089`). The v1 drew every humanoid as a fixed 38x48,
/// stretching the art.
fn humanoid_draw<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(48.0, |t| vanilla_row_h(t, count));
    let fw = tex.map_or(38.0, |t| t.w);
    (
        tex,
        fh,
        [fw, fh],
        [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The martian walkers'/shooters' draw: the sheet's real row
/// (`Main.npcFrameCount`'s per-kind count — the Officer's 46, the Grunt's
/// 44, the Engineer's 46-over-11, the shooters' 48/46) at the generic
/// anchor (`Main.cs:26088-26089`) — the v1 stretched every martian to its
/// 18x40 box, so a 44-px Grunt row drew a 46-px slice of `NPC_383`'s art.
fn martian_draw<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(40.0, |t| vanilla_row_h(t, count));
    let fw = tex.map_or(18.0, |t| t.w);
    (
        tex,
        fh,
        [fw, fh],
        [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The saucer family's draw (`Main.DrawNPCDirect`'s `case 392/393/394/395`,
/// `Main.cs:25148-25174`): unlike the generic NPCs the saucers draw at the
/// CENTRE with `origin = halfSize` (rotated by the core's inherited
/// `npc.rotation`, so the whole family tilts as one body) and the turret's
/// origin rides `halfSize + UnitY * -8` (its quad sits 8 px lower, in
/// ORIGIN source pixels so XNA scales it by `npc.scale`, `:25156-25161`).
/// `vec = (Center + UnitY * gfxOffY).Floor()` (`:25154-25155`). The v1 drew
/// all four as unrotated box-size quads at the hitbox corner.
fn saucer_is(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::MartianSaucer
            | NpcKind::MartianSaucerTurret
            | NpcKind::MartianSaucerCannon
            | NpcKind::MartianSaucerCore
    )
}

/// `Main.cs:25154-25155`: `vec = rCurrentNPC.Center + UnitY * gfxOffY; vec.Floor()`.
fn saucer_anchor(n: &Npc) -> [f32; 2] {
    let (cx, cy) = n.center();
    [cx.floor(), (cy + n.gfx_off_y).floor()]
}

/// `Main.cs:25157-25161`: `origin = (halfSize + UnitY * (-8 if type == 393))`
/// scaled by `npc.scale`, with `halfSize = (Width / 2, Height / frameCount / 2)`
/// (INTEGER halves, `Main.cs:23434`).
fn saucer_origin(n: &Npc, fw: f32, fh: f32) -> [f32; 2] {
    let s = n.scale;
    let lift = if n.kind == NpcKind::MartianSaucerTurret {
        8.0
    } else {
        0.0
    };
    [
        ((fw as i32) / 2) as f32 * s,
        (((fh as i32) / 2) as f32 - lift) * s,
    ]
}

/// c19737-c19739 — the seam returns the SCALED C# top-left
/// `saucer_anchor(n) - saucer_origin(n)` (so `draw_npcs` skips its
/// centre-size scale correction for the saucer kinds); the rotated path
/// recomputes the same anchor/origin as the XNA pivot (`Main.cs:25154-25161`).
fn saucer_draw<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    _w: f32,
    _h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(90.0, |t| t.h / count as f32);
    let fw = tex.map_or(120.0, |t| t.w);
    let anchor = saucer_anchor(n);
    let origin = saucer_origin(n, fw, fh);
    (
        tex,
        fh,
        [fw, fh],
        [anchor[0] - origin[0], anchor[1] - origin[1]],
    )
}

/// The Skeletron Prime family's draw: the sheet's real row
/// (`Main.npcFrameCount`'s per-kind count — the head's 156-px rows over 6,
/// the saw/vice's 78/70 over 2, the cannon's 76 and the laser's 62 over 1)
/// at the generic anchor (`Main.cs:26088-26089`) — the v1 read `t.h` as
/// the frame height (the whole strip as one frame) and pinned the box's
/// corner.
fn prime_draw<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(52.0, |t| t.h / count as f32);
    let fw = tex.map_or(52.0, |t| t.w);
    (
        tex,
        fh,
        [fw, fh],
        [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The Lunar pillars' draw (`Main.cs:24159-24263`): the single-frame
/// 174x364 sheet centred on the NPC's Centre (the `origin = halfSize`
/// form — unlike the generic bottom anchor, which would sink the frame's
/// 47-px overhang into the ground). `Main.npcFrameCount` 422/493/507/517
/// = 1, so the row height is the whole sheet.
fn tower_draw<'a>(
    tex: Option<&'a BgTex>,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(364.0, |t| t.h);
    let fw = tex.map_or(174.0, |t| t.w);
    (
        tex,
        fh,
        [fw, fh],
        [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// `Main.NPCAddHeight` (`Main.cs:22421-22607`) ported 1:1. The C# keys
/// the chain on the vanilla `NPC.type` (`NpcKind::cs_id()`), NEVER on the
/// port-local `to_u16` protocol id — keying by the protocol id was the
/// R-22 defect that sent rows to the wrong species (the goblin townsfolk
/// took the jellyfish's 4, the DD2 bombers the Seeker's 13, GrayGrunt the
/// Antlion's 4, until the re-key). A kind with no `NPCAddHeight` arm keeps
/// the default 0 (`Main.cs:22423`). The `townNPC && ai[0] == 5` sitting
/// row (`:22590-22601`) and the parrots' `+10` (`:22602-22605`) ride
/// after the chain.
pub(crate) fn npc_add_height(n: &Npc) -> f32 {
    use NpcKind::*;
    // `Main.cs:22590`'s `theNPC.townNPC` is the vanilla FLAG, not the
    // housing set: [`NpcKind::is_town_npc_flag`] carries every ported
    // `townNPC = true` kind — the housing set, the eleven moving sellers,
    // the Old Man, the Pirate 229 (`townNPC = true`, `NPC.cs:11955`) and the
    // four d120 rows — and drops the non-town sleepers 376/589 (only
    // `friendly = true`, `NPC.cs:13838`/`:16694`). The hand-built list here
    // missed the Pirate and wrongly added the two sleepers.
    let town = n.kind.is_town_npc_flag();
    let v = match n.kind {
        // `:22424-22427` 125 (the Retinazer) and `:22444-22447` 126 (the
        // Spazmatism) — both 30.
        Retinazer | Spazmatism => 30.0,
        // `:22428-22431` 54 (the Clothier).
        Clothier => 2.0,
        // `:22448-22451` 6 (the Eater of Souls) 26; 173 (the Crimera) takes
        // the same row below. 23 (the Meteor Head) has NO arm (`:22423`).
        EaterOfSouls => 26.0,
        // `:22448-22451` 173 (the Crimera) 26.
        Crimera => 26.0,
        // `:22452-22455` 94 (the Corruptor) 14.
        Corruptor => 14.0,
        // `:22432-22435` 205 (the Moth) 8. The Moss Hornet (176) has no row.
        Moth => 8.0,
        // `:22436-22439` 182 (the FloatyGross) 24.
        FloatyGross => 24.0,
        // `:22456-22459` 7/8/9 (the Devourer's segments) 13. Zombie (3) has
        // NO arm — the default 0 (`Main.cs:22423`).
        DevourerHead | DevourerBody | DevourerTail => 13.0,
        // `Main.cs:22460-22467`: Digger/Seeker heads/bodies/tails (95-100) 13.
        DiggerHead | DiggerBody | DiggerTail | SeekerHead | SeekerBody | SeekerTail => 13.0,
        // `Main.cs:22484-22487`: SolarCrawltipede head/body/tail 18.
        SolarCrawltipedeHead | SolarCrawltipedeBody | SolarCrawltipedeTail => 18.0,
        // `Main.cs:22540-22543`: DesertScorpionWall (531) and the wall
        // crawlers 165/237/238/240 all take the 10-px row.
        DesertScorpionWall | WallCreeperWall | JungleCreeperWall | BlackRecluseWall
        | BloodCrawlerWall => 10.0,
        // `:22468-22471` 10/11/12 (the Giant Worm's segments) 8.
        GiantWormHead | GiantWormBody | GiantWormTail => 8.0,
        // `:22472-22475` 13/14/15 (the Eater of Worlds' segments) 26.
        EaterOfWorldsHead | EaterOfWorldsBody | EaterOfWorldsTail => 26.0,
        // `:22476-22479` 175 (the AngryTrapper) 4.
        AngryTrapper => 4.0,
        // `:22480-22483` 520 (the Martian Walker) 2.
        MartianWalker => 2.0,
        // `:22488-22491` 48 (the Harpy) 32.
        Harpy => 32.0,
        // `:22492-22495` 49/51 (the cave/jungle bats) 4.
        CaveBat | JungleBat => 4.0,
        // `:22496-22499` 60 (the Hellbat) 10.
        Hellbat => 10.0,
        // `:22500-22503` 62/66/156 (the Demon, the Voodoo Demon, the Red
        // Devil) 14. The Snatcher (56), CorruptGoldfish (57) and Vulture
        // (61) have NO arm — the default 0 (`Main.cs:22423`).
        Demon | VoodooDemon | RedDevil => 14.0,
        // `:22504-22507` 63/64/103 (the Blue/Pink/Green jellyfish) 4 — the
        // ONLY owners of this row. BoundGoblin (105) / GoblinTinkerer (107)
        // / DD2JavelinT3 (563) were keyed here by their port-local protocol
        // ids; none of the three has an NPCAddHeight arm.
        BlueJellyfish | PinkJellyfish | GreenJellyfish => 4.0,
        // `:22544-22547` 39/40/41 (the Bone Serpent) 26.
        BoneSerpentHead | BoneSerpentBody | BoneSerpentTail => 26.0,
        // `:22528-22531` 150/151/158 (the Ice/Lava/Vampire bats) 10.
        IceBat | Lavabat | VampireBat => 10.0,
        // `:22532-22535` 152 (the Giant Flying Fox) 6.
        GiantFlyingFox => 6.0,
        // `:22536-22539` 153/154 (the Giant/Ice Tortoise) 2.
        GiantTortoise | IceTortoise => 2.0,
        // `:22508-22511` 65 (the Shark) 5.
        Shark => 5.0,
        // `:22512-22515` 69 (the Antlion) 4.
        Antlion => 4.0,
        // `:22516-22519` 70 (the Spike Ball) -4.
        SpikeBall => -4.0,
        // `:22520-22523` 72 (the Blazing Wheel) -2.
        BlazingWheel => -2.0,
        // `:22524-22527` 83/84 (the Cursed Hammer / the Enchanted Sword) 20.
        // SkeletronHead (35) / SkeletronHand (36) / WallOfFlesh (113) /
        // GrayGrunt (385) have NO row.
        CursedHammer | EnchantedSword => 20.0,
        // `Main.cs:22548-22551` - the C#'s wyvern band 87-92 is `num = 56f`.
        // The Goldfish (55) and Piranha (58) have NO NPCAddHeight arm
        // (`Main.cs:22423` default 0; neither id appears in the chain).
        WyvernHead | WyvernLegs | WyvernBody | WyvernBody2 | WyvernBody3 | WyvernTail => {
            56.0
        }
        // `:22552-22555` 134-136 (the Destroyer's segments).
        TheDestroyer | TheDestroyerBody | TheDestroyerTail => 30.0,
        // `:22556-22559` 169 (the IceElemental) 8.
        IceElemental => 8.0,
        // `:22560-22563` 174 (the Herpling) 6.
        Herpling => 6.0,
        // `:22564-22567` 369 (the Angler) 2.
        Angler => 2.0,
        // `:22568-22571` 376 (the Sleeping Angler) 6.
        SleepingAngler => 6.0,
        // `:22572-22575` 579 (the bound Tavernkeep) -2.
        BartenderUnconscious => -2.0,
        // `:22576-22579` 612/613 (the water striders) 2.
        WaterStrider | GoldWaterStrider => 2.0,
        // `:22440-22443` 178 (the Steampunker) 2.
        Steampunker => 2.0,
        // `:22580-22589` — the post-chain `switch` subtracts 2 from the
        // five armored-bones kinds (269/270/271/274/277).
        RustyArmoredBonesAxe
        | RustyArmoredBonesFlail
        | RustyArmoredBonesSword
        | BlueArmoredBonesMace
        | HellArmoredBones => -2.0,
        _ => 0.0,
    };
    // `:22593`: the `townNPC && ai[0] == 5` sitting row — a `num -= 4`
    // that the sitting ladder then deepens for the 124 (the Mechanic) and
    // the town slimes.
    let mut shift = v;
    if town && n.ai[0] == 5.0 {
        shift -= 4.0;
        // `Main.cs:22593-22596`: the sitting row keys the extra -2 on the
        // vanilla type 124 (the town Mechanic); the bound Mechanic (123) is
        // not a town NPC and never reaches this block.
        if n.kind == Mechanic {
            shift -= 2.0;
        }
        // W4-g10 lane 3 — `Main.cs:22597-22600`: the cat (637), the bunny
        // (656) and the town slimes sit 10 px deeper (the dog 638 keeps
        // the plain -4). The pets' `townNPC` flag rides `is_town_npc`.
        if matches!(
            n.kind,
            TownCat
                | TownBunny
                | TownSlimeBlue
                | TownSlimeGreen
                | TownSlimeOld
                | TownSlimePurple
                | TownSlimeRainbow
                | TownSlimeRed
                | TownSlimeYellow
                | TownSlimeCopper
        ) {
            shift -= 10.0;
        }
    }
    // `:22602-22605` — the five parrot kinds (671-675) get `num += 10f`
    // after the town row, regardless of `townNPC`/`ai[0]`.
    if matches!(
        n.kind,
        ScarletMacaw | BlueMacaw | Toucan | YellowCockatiel | GrayCockatiel
    ) {
        shift += 10.0;
    }
    shift * n.scale
}

/// `Main.cs:23489-23560`'s `halfSize` overrides. The C# starts from
/// `halfSize = (Width/2, Height/frameCount/2)` (INTEGER halves, `:23434`)
/// and only the Y is overridden here (the Eye/Twins arm additionally sets
/// X=55, which equals this sheet's frame centre); the returned value is in
/// SOURCE pixels (the draw's `origin`), or `None` when the C# keeps the
/// frame-centre default. `wet` feeds the 626/627 Seahorse arm
/// (`:23500-23511`).
fn boss_half_size(kind: NpcKind, frame_h: f32, wet: bool) -> Option<f32> {
    // `Main.cs:23434`: `Height() / npcFrameCount[type] / 2` — the row half is
    // INTEGER-floored before the `+= 4` / `+= 8` adds below (c19747).
    let half_h = ((frame_h as i32) / 2) as f32;
    match kind {
        // `:23491-23499` - the Eye of the Cthulhu / the Twins halfSize = (55, 107).
        NpcKind::EyeOfCthulhu | NpcKind::Retinazer | NpcKind::Spazmatism => Some(107.0),
        // `:23523-23526` - the Plantera head's absolute 77.
        NpcKind::Plantera => Some(77.0),
        // `:23527-23530` - type 264 (PlanterasTentacle) `halfSize.Y = 21`.
        // NB: 246/249 (GolemHead/GolemHeadFree) are NOT in the C# switch
        // (`Main.cs:23489-23560`), so they keep the frame centre.
        NpcKind::PlanterasTentacle => Some(21.0),
        // c19744 — `:23500-23511` 626/627 (the Seahorse pair): WET overrides
        // `halfSize = frame.Size() * (0.5, 0.5) + (0, -4)` (float halves, not
        // the integer default); dry keeps the frame centre.
        NpcKind::Seahorse | NpcKind::GoldSeahorse if wet => Some(frame_h * 0.5 - 4.0),
        // `:23515-23518` - the 63/64/103 jellyfish's halfSize.Y += 4
        // (`BlueJellyfish`/`PinkJellyfish`/`GreenJellyfish`).
        NpcKind::BlueJellyfish | NpcKind::PinkJellyfish | NpcKind::GreenJellyfish => {
            Some(half_h + 4.0)
        }
        // `:23520-23521` - type 69 (the Antlion)'s halfSize.Y += 8.
        NpcKind::Antlion => Some(half_h + 8.0),
        // Every other kind keeps the sheet's frame centre.
        _ => None,
    }
}

/// F459 c2087 (a16-018) — `Main.cs:23772`'s Goblin Shark (620) origin X
/// term `new Vector2(-4 * rCurrentNPC.spriteDirection, 0f)`. In XNA the
/// drawn top-left is `position - origin * scale`, so the `-4 * dir` origin
/// moves the sprite `+4 * dir * scale`; the rotation pivot (`position`)
/// stays the frame centre. The draw adds this to `pos` and subtracts it
/// from the rotation origin so both paths share the one term.
fn goblin_shark_x_offset(n: &Npc) -> f32 {
    4.0 * n.sprite_dir as f32 * n.scale
}

/// The XNA `origin = halfSize` pivot for the rotated body draw, in the
/// same (already scaled) units as `size`. `halfSize` is the INTEGER
/// `(Width / 2, Height / frameCount / 2)` (`Main.cs:23434`, c19747), so
/// the frame half is floored in source pixels BEFORE `* scale`; Y is the
/// override from [`boss_half_size`] or the frame centre.
fn npc_rotation_origin(n: &Npc, frame_h: f32, size: [f32; 2]) -> [f32; 2] {
    // The dedicated `DrawNPCDirect` arms pass their own XNA origin (the
    // `halfSize` override only feeds the generic `:23434`/`:23489` path):
    // MoonLordHead `:25416` origin (191,130), MoonLordHand `:25344-25348` origin
    // (120,180) mirrored to `(width-120,180)`, MoonLordFreeEye `:25523`
    // origin (40,40).
    match n.kind {
        NpcKind::MoonLordHead => return [191.0, 130.0],
        NpcKind::MoonLordHand => {
            let ox = if n.ai[2] != 0.0 {
                size[0] - 120.0
            } else {
                120.0
            };
            return [ox, 180.0];
        }
        NpcKind::MoonLordFreeEye => return [40.0, 40.0],
        // I7-11 — the Queen Slime's origin is `rect.Size() * (0.5, 1)`
        // (`Main.cs:24110`, the inflated 180x118 cell), i.e. bottom-centre.
        NpcKind::QueenSlimeBoss => return [size[0] * 0.5, size[1]],
        // `Main.cs:24346-24349` / `:24363` — the Windy Balloon pivots on its
        // TOP-CENTRE (`origin = frame.Size() * (0.5, 0)`), not the frame
        // centre.
        NpcKind::WindyBalloon => return [size[0] * 0.5, 0.0],
        // F459 c2087 (a16-018) — `Main.cs:23772`: the Goblin Shark's
        // afterglow arm overrides `origin` to the frame size * 0.5 plus
        // `(-4 * spriteDirection, 0)` (source px, scaled by `scale`).
        NpcKind::GoblinShark => {
            return [
                size[0] * 0.5 - goblin_shark_x_offset(n),
                size[1] * 0.5,
            ];
        }
        _ => {}
    }
    if n.scale > 0.0 {
        let half_x =
            (((size[0] / n.scale).round() as i32) / 2) as f32 * n.scale;
        let half_y = match boss_half_size(n.kind, frame_h, n.wet) {
            Some(v) => v * n.scale,
            None => ((frame_h as i32) / 2) as f32 * n.scale,
        };
        [half_x, half_y]
    } else {
        [size[0] * 0.5, frame_h * 0.5]
    }
}

/// `Main.cs:23431-23560`'s `num45` / `num46` / `num47` terms for the
/// generic NPC draw. `num47` starts at [`npc_add_height`], the `:23433`
/// chain overwrites it or adds `num46` for a dozen ids, and the
/// `:23489` switch adds the last few. Only the ids the port models are
/// listed; the rest of the switch (the DD2 support ring effects, the
/// `469`/`357`/`467` ids) has no port kind. The Water Bolt Mimic's
/// `case 694` Y terms ride here (`:23540-23556`, W4-c3); its `num45` X term
/// rides [`npc_anchor_nudge_x`] (the `:26088` X anchor).
pub(crate) fn npc_anchor_nudge(n: &Npc) -> f32 {
    use NpcKind::*;
    let mut num46 = 0.0;
    // `float num47 = Main.NPCAddHeight(rCurrentNPC);` — the function
    // multiplies by `scale` ITSELF (`:22606`), and the `:23489` switch then
    // adds its own `50 * scale` terms.
    let mut num47 = npc_add_height(n);
    let mut num45 = 0.0;
    match n.kind {
        // `:23435-23438` — the vanilla 108/124/625 (the Wizard, the
        // Mechanic and the Sea Turtle): `num46 = 2`. The BOUND forms
        // (123/125-safe) are `townNPC = false` and never pass the
        // `:23435` chain, so `BoundMechanic` must not ride this arm.
        Mechanic | Wizard | SeaTurtle => num46 = 2.0,
        // W4-c10 roster tail — `:23439-23442`: the Worm 357's draw nudge
        // is its FindFrame `localAI[0]` marker (−2 flat, 0 on a slope —
        // `NPC.cs:72779`/`:72820`/`:72824`). ONLY 357 carries the arm;
        // 448 keeps the 0 default. The EnchantedNightcrawler is vanilla
        // type 484 on its own row (`:23459-23462`); DD2WitherBeastT3 is
        // 569, not 484.
        Worm => num46 = n.local_ai[0],
        // `:23447-23450` — 537 (the Sand Slime): `num46 = 2`.
        SandSlime => num46 = 2.0,
        // `:23455-23458` — 490 (the Drippler): `num46 = 4`.
        Drippler => num46 = 4.0,
        // `:23459-23462` — 484's `num46 = 2` (the C# switch keys on `type`;
        // 484 is the EnchantedNightcrawler).
        EnchantedNightcrawler => num46 = 2.0,
        // W4-c4 — the `:23451-23454` row for the vanilla type 581
        // (`NPCID.FlyingAntlion`, the Antlion Swarmer): the C# keys the
        // nudge on the type id, and the port now carries a kind at 581
        // (the javelin T2's row above is the historical mis-mapping —
        // its real net id is 562; left untouched, the two kinds ride the
        // same literal exactly like the C#'s single 581 arm). 581 is not
        // in the `:23609` afterglow group's overwrite list either (the
        // group draws its own arm — the cited draw-side skip), so the
        // -6 stands alone here too.
        FlyingAntlion => num46 = -6.0,
        // `:23475-23478` — 606 (the Maggot): `num46 -= 2` (net -2).
        Maggot => num46 -= 2.0,
        // `:23479-23482` — 612/613 (the water striders): `num46 -= 2`,
        // which cancels the `NPCAddHeight` +2 and yields the C#'s 0.
        WaterStrider | GoldWaterStrider => num46 -= 2.0,
        // W4-c3 — `:23540-23556`'s `case 694`: the Water Bolt Mimic's
        // `num46 -= 2`, plus the book-state adds (closed +16, wake-up the
        // `(int)(16 * num48)` fade). `num48 = 1 - clamp(frame.Y / 40 / 17)`
        // — the sheet's row height is 40 (`Main.npcFrameCount[694]` = 30),
        // so `frame.Y / 40` is the row. The `num45` X term rides
        // [`npc_anchor_nudge_x`].
        WaterBoltMimic => {
            num46 -= 2.0;
            if n.ai[3] == 3.0 {
                num46 += 16.0;
            } else if n.ai[3] == 4.0 {
                // `num48 = 1 - clamp(frame.Y / 40 / 17)`; the row height is
                // 40, so `frame.Y / 40` is the row (`n.frame`). The C#'s
                // `(int)(16f * num48)` truncates toward zero.
                let num48 = 1.0 - (n.frame as f32 / 17.0).clamp(0.0, 1.0);
                num46 += (16.0 * num48) as i32 as f32;
            }
        }
        // W4-c4 merge (E8, research/148 carry-list): the Pufferfish 688
        // `num46 += 10` (`Main.cs:23557-23559`) + the Orca 692 wet anchor
        // `num46 = wet ? 6 : 10` (`:23512-23514`) arms RETIRE with the
        // kinds - d43's merge re-lands them verbatim (the keeper receipt
        // rides the chain-banner + research/148).
        // `:23557-23559` — the Pufferfish 688's `num46 += 10`. The base
        // arm was mis-keyed `DD2GoblinT1` (a copy-paste of the -2 row
        // above); the W4-d43 Pufferfish kind exposes it — re-keyed to the
        // real kind (the c4e research/148 keeper fold).
        Pufferfish => num46 += 10.0,
        // `:23512-23514` — the Orca 692's wet-dependent anchor: `num46`
        // 10 dry / 6 wet (the c4e research/148 keeper fold; the W4-d43
        // Orca kind exposes it).
        Orca => num46 = if n.wet { 6.0 } else { 10.0 },
        // `:23500-23511` — 626/627 (the Seahorse pair): dry `num46 = 2`,
        // wet `num46 = -2` (the wet `halfSize` pivot override is ported in
        // `boss_half_size`; the Seahorse AI writes `rotation` — the dry
        // accumulate and the wet `vx * 0.1` overwrite, `npc_ai_style118.rs`).
        Seahorse | GoldSeahorse => num46 = if n.wet { -2.0 } else { 2.0 },
        // `:23523-23539` — the `num47` adds of the same switch.
        Plantera => num47 += 26.0,
        BrainOfCthulhu => num47 += 50.0 * n.scale,
        // `:23527-23530` - type 264 (PlanterasTentacle) `num47 += 2`.
        PlanterasTentacle => num47 += 2.0,
        // `:23534-23536` - type 268 (IchorSticker) `num47 += 16`. NB: the
        // old `GolemHead | GolemHeadFree` arm was a mis-key; 246/249 have
        // no `num47` row.
        IchorSticker => num47 += 16.0,
        // `:23537-23539` - type 288 (DungeonSpirit) `num47 += 6`.
        DungeonSpirit => num47 += 6.0,
        // `:23645-23688` — the DD2 support group's `num47` OVERWRITES: the
        // javelineers' -8 (`:23667-23670`, types 561/562/563 — the T3 included;
        // R-22: DD2JavelinT3's old `NPCAddHeight` 4 was the jellyfish row
        // mis-keyed onto the javelineer and is now 0, so the overwrite
        // carries the real -8), the bombers' -5, the kobold walkers' -4 and
        // the Wither Beasts' -3. (The drakins' -2 is not ported here yet.)
        DD2JavelinT1 | DD2JavelinT2 | DD2JavelinT3 => num47 = -8.0,
        DD2GoblinBomberT1 | DD2GoblinBomberT2 | DD2GoblinBomberT3 => num47 = -5.0,
        DD2KoboldWalkerT2 | DD2KoboldWalkerT3 => num47 = -4.0,
        DD2WitherBeast | DD2WitherBeastT3 => num47 = -3.0,
        // `:23645-23650` — the skeletons' materialise strip (566/567) overwrites
        // the base row with -2 (the `case 566/567` arm; 578 is its own row
        // below).
        DD2SkeletonT1 | DD2SkeletonT3 => num47 = -2.0,
        // F459 c2087 (a16-019) — `Main.cs:23647-23649` (the `case 566: case
        // 567: case 578:` arm): the DD2 Lightning Bug (578) is in the
        // `:23609` afterglow list and its `num47` is overwritten to -2f.
        DD2LightningBug => num47 = -2.0,
        // F459 c2087 (a16-018) — `Main.cs:23770-23771`: the Goblin Shark's
        // afterglow arm (`case 620` in the `:23609` list) overwrites
        // `num47 = -9f`; its origin also carries the `-4 * spriteDirection`
        // X term (`:23772`, see [`goblin_shark_x_offset`]).
        GoblinShark => num47 = -9.0,
        // `:23679-23683` — the drakins' -2 (570/571).
        DD2DrakinT2 | DD2DrakinT3 => num47 = -2.0,
        // W4-d40: the `Main.cs:23443-23486` num46/num47 else-if overrides
        // for the 421-490 band (the generic draw anchor, `:26088`). None of
        // these kinds appear in the `:23489` halfSize switch or NPCAddHeight,
        // so the rows stand alone (the else-if chain is mutually exclusive).
        DeadlySphere => num46 = 7.0, // `:23443` type == 467
        GraniteFlyer => num46 = 14.0, // `:23463` type == 483
        Mothron => num47 = 22.0, // `:23467` type == 477
        MothronEgg => num46 -= 2.0, // `:23471` type == 478
        ThePossessed if n.ai[2] == 1.0 => num46 = 14.0, // `:23483` type == 469 && ai[2] == 1
        // F533 c2109 (a16-098) - `Main.cs:25882-25901` (`else if (type ==
        // 655)` in the body draw): inside `ai[2] == 0`, the +-3.14 wall
        // rotation adds `num47 = 2f` (655 has no `NPCAddHeight` row, so the
        // assignment is a flat +2 Y).
        // c19929/c19930 - `Main.cs:25862-25880` (`else if (type == 360)`):
        // the Glowing Snail carries the IDENTICAL wall-rotation block
        // (`num47 = 2f` at +-3.14, `num226` +-1 X at 1.57/4.71 -> the
        // `npc_anchor_nudge_x` arm below), both gated on `ai[2] == 0`.
        MagmaSnail | GlowingSnail => {
            if n.ai[2] == 0.0 && (n.rotation == 3.14 || n.rotation == -3.14) {
                num47 = 2.0;
            }
        }
        _ => {}
    }
    num45 + num46 + num47
}

/// The generic path's anchor shift: the C#'s drawn top (`Main.cs:26088-26089`)
/// minus the frame-centred top the match arms produce. The Draw's
/// `origin = halfSize` cancels the formula's `+ halfSize.Y * scale` term, so
/// the `:23489`-switch `halfSize` overrides are PIVOT-ONLY — they steer the
/// rotation, never the position — and the net top is
/// `pos.Y + height - frame_h * scale + 4 + num47 + num46 + gfxOffY` (the
/// audit's collapse). The v2 model carried the override as a translation
/// (`boss_half_size - frame_h / 2`), which put the boss trio 24 px and every
/// humanoid whose box is not `frame_h - 8` off the C# anchor.
fn generic_anchor_shift_y(n: &Npc, h: f32, frame_h: f32) -> f32 {
    // S1-D-4 W-10: the C# anchor's `+ gfxOffY` term (`Main.cs:25414`
    // etc.) — the step-up lift accumulator (`Npc::gfx_off_y`, zero for
    // every kind without a step-up writer, so a no-op elsewhere).
    (h - frame_h * n.scale) * 0.5 + 4.0 + npc_anchor_nudge(n) + n.gfx_off_y
}

/// W4-c3 — the C#'s `num45` X anchor term (`Main.cs:23431`, applied at
/// `:26088`'s `position.X + ... + num45`). Only the Water Bolt Mimic
/// (`case 694`, `:23540-23556`) writes it among the ported kinds:
/// `direction`, plus the book-state adds (closed +4, wake-up the
/// `(int)(4 * num48)` fade). Every other kind keeps 0.
fn npc_anchor_nudge_x(n: &Npc) -> f32 {
    match n.kind {
        NpcKind::WaterBoltMimic => {
            let mut num45 = n.facing as f32;
            if n.ai[3] == 3.0 {
                num45 += 4.0;
            } else if n.ai[3] == 4.0 {
                // `num48 = 1 - clamp(frame.Y / 40 / 17)`; the row height is 40, so
                // `frame.Y / 40` is the row (`n.frame`). `(int)(4f * num48)`.
                let num48 = 1.0 - (n.frame as f32 / 17.0).clamp(0.0, 1.0);
                num45 += (4.0 * num48) as i32 as f32;
            }
            num45
        }
        // F533 c2109 (a16-098) - `Main.cs:25882-25901`: the MagmaSnail (655)
        // `num227` X nudge: with `ai[2] == 0`, a 1.57/4.71 wall rotation
        // pushes the body +1 (`direction < 0`) or -1 (`direction > 0`).
        // c19929/c19930 - `Main.cs:25862-25880`: the Glowing Snail (360)'s
        // `num226` is the same +-1 rule.
        NpcKind::MagmaSnail | NpcKind::GlowingSnail => {
            if n.ai[2] == 0.0 && (n.rotation == 1.57 || n.rotation == 4.71) {
                if n.facing < 0 {
                    1.0
                } else if n.facing > 0 {
                    -1.0
                } else {
                    0.0
                }
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

/// `SpriteBatch.Draw` with a centre origin (the Empress layers): `pos` is
/// the pivot point, `origin` the already-scaled source-pixel pivot, `size`
/// the scaled draw size. The instance pipeline rotates about the top-left,
/// so the pushed top-left is `pos - origin` then `+ origin - R·origin`,
/// snapped to the pixel grid exactly like the other entity draws.
#[allow(clippy::too_many_arguments)]
fn push_centered(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    size: [f32; 2],
    origin: [f32; 2],
    uv: [f32; 4],
    tint: [f32; 4],
    rot: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    let (s, c) = rot.sin_cos();
    let tl = [pos[0] - origin[0], pos[1] - origin[1]];
    let rtl = [
        tl[0] + origin[0] - (origin[0] * c - origin[1] * s),
        tl[1] + origin[1] - (origin[0] * s + origin[1] * c),
    ];
    r.push_sprite_rot(snap_to_screen(rtl, camera, zoom, screen), size, uv, tint, rot);
}

/// A byte colour as the renderer's 0..1 tint.
fn tint_bytes(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// W4-d125 draw phase: `Main.DrawNPCDirect_HallowBoss`
/// (`Main.cs:27083-27269`) — the Empress's dedicated draw. The Centre
/// anchor (`vector = Center - screenPos`, `:27086`), the GetAlpha 636
/// tint (`NPC.cs:94787-94791`), the state white-lerp/fade factors, the
/// phase-2 halo ring (Extra_188, four copies at the pulsing radius) and
/// the body draw. fix15 H35 wires the wings (`Extra_159`'s 11-row strip at
/// `scale * 2` and the phase-2 `Extra_187` 8-row strip + its four glow
/// ghosts). J4-1 adds the `Extra_158`/`Extra_160` arm chains (ghost loop +
/// final pair), J4-2 the state-8/9/10 ghost ring, J4-3 the `Extra_157`
/// shader body copy (the port draws it with the plain tint) and J4-4 the
/// `Extra_188` `halfSize` origin + `npc.scale`.
fn draw_empress(
    r: &mut SpriteRenderer,
    assets: &NpcAssets,
    n: &Npc,
    c: &[f32; 3],
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    ctx: Option<EmpressDrawCtx>,
    // `ShouldEmpressBeEnraged`'s first-636 scan centre (c2088) — the call
    // site resolves it from the NPC list; `None` = no scan.
    remix_scan_center: Option<(f32, f32)>,
) -> u32 {
    use crate::render::empress_draw as ed;
    let Some(tex) = assets.npc_sheet(636) else {
        return 0;
    };
    let rows = npc_rows(636);
    let frame_h = vanilla_row_h(tex, rows);
    let (cx, cy) = n.center();
    let vector = [cx, cy];
    // `Main.GlobalTimeWrappedHourly` = TotalGameTime.TotalSeconds % 3600
    // (`Main.cs:16836`); the port's anim_time is the same seconds clock.
    let global_time = anim_time % 3600.0;
    let opacity = 1.0 - n.alpha as f32 / 255.0;
    // The enrage gate (`NPC.ShouldEmpressBeEnraged`, the sim's own fn):
    // the remix arm scans the FIRST type-636 slot (`NPC.cs:46494-46502`),
    // resolved at the call site from the NPC list (c2088).
    let enraged = if let Some(ctx) = ctx {
        let s = crate::npc_ai_empress::EmpressState {
            x: n.x,
            y: n.y,
            ..Default::default()
        };
        let env = crate::npc_ai_empress::EmpressEnv {
            day_time: ctx.day_time,
            remix_world: ctx.remix_world,
            empress_rage_mode: ctx.empress_rage_mode,
            world_surface: ctx.world_surface,
            remix_scan_center,
            ..Default::default()
        };
        crate::npc_ai_empress::should_empress_be_enraged(&s, &env).0
    } else {
        false
    };
    // The light colour → bytes (the GetAlpha arm's `new Color(int)` shape).
    let light = [
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
    ];
    let alpha_color = ed::empress_get_alpha(light, opacity);
    let (num4, num7, _num8, _num9, _num5, _num6) =
        ed::hallow_boss_state_factors(n.ai[0], n.ai[1]);
    let body = ed::hallow_boss_body_color(alpha_color, num7);
    // `:27210` — `color *= num4` lands BEFORE the wing/blob draws and the
    // body draw (`:27211`/`:27248`). `num4` is 1 outside the ghost states.
    let mut body_tint = [
        body[0] as f32 / 255.0,
        body[1] as f32 / 255.0,
        body[2] as f32 / 255.0,
        body[3] as f32 / 255.0,
    ];
    for ch in body_tint.iter_mut() {
        *ch *= num4;
    }
    let rot = n.rotation;
    let phase2 = n.ai[3] == 1.0 || n.ai[3] == 3.0;
    // `:27226-27236` — the glow colour (the halo ring and the phase-2 wing
    // ghosts both read it).
    let glow = ed::empress_glow_color(global_time, enraged, num4, opacity);
    let glow_tint = [
        glow[0] as f32 / 255.0,
        glow[1] as f32 / 255.0,
        glow[2] as f32 / 255.0,
        glow[3] as f32 / 255.0,
    ];
    let pulse = ed::empress_glow_pulse(global_time);
    let scale = n.scale;
    // `halfSize` (`Main.cs:23434`): the NPC frame half (`166/2`,
    // `352/2/2` = `(83, 88)`), NOT any overlay sheet's own half, times
    // `npc.scale`. Every body/wing/arm/halo layer below uses it as origin.
    let half = ed::empress_half_size(tex.w, frame_h, scale);
    let mut quads = 0u32;

    // `:27090`/`:27211` — the `Extra_159` 11-frame wing/aura strip,
    // and `:27217-27219` — the `Extra_157` shader-pass body copy (the port
    // draws it with the same 11-row rect and the plain tint; the compiled
    // HallowBoss effect is not in the decompile).
    let wing_row = ed::hallow_boss_wing_frame(n.local_ai[0], 11).max(0) as u32;
    let wings = assets.empress_wings.as_ref().map(|w| {
        let fh = w.h / 11.0;
        (
            [w.w * 2.0 * scale, fh * 2.0 * scale],
            flip_uv(npc_frame_uv(w, fh, wing_row), n.sprite_dir > 0),
        )
    });
    // `:27094`/`:27189`/`:27217-27219` — the `Extra_157` shader body copy
    // is drawn with `rectangle` from `Extra_159` (both 195x1221, 11 rows),
    // so it reuses the `wings` size/origin. Latent coupling: both sheets pack
    // together; if `Extra_159` ever drops, this gating would drop the copy
    // too (C# would NRE on the same missing texture, so the gate is safe).
    let shader_body = assets.empress_body_shader.as_ref().map(|b| {
        let fh = b.h / 11.0;
        flip_uv(npc_frame_uv(b, fh, wing_row), n.sprite_dir > 0)
    });
    // `:27237-27247` — the `Extra_187` 8-frame phase-2 wings.
    let p2 = if phase2 {
        assets.empress_phase2_wings.as_ref().map(|p| {
            let fh = p.h / 8.0;
            let row = ed::hallow_boss_wing_frame(n.local_ai[0], 8).max(0) as u32;
            (
                [p.w * scale, fh * scale],
                flip_uv(npc_frame_uv(p, fh, row), n.sprite_dir > 0),
            )
        })
    } else {
        None
    };
    // `:27095-27109` — the two 7-row arm chains and their picked frames.
    let expert = ctx.map(|c| c.expert).unwrap_or(false);
    let arm_draws = ed::hallow_boss_arm_draws(n.ai[0], n.ai[1], n.ai[3], expert);
    let arm_left = assets.empress_arm_left.as_ref().map(|a| (a, a.h / 7.0));
    let arm_right = assets.empress_arm_right.as_ref().map(|a| (a, a.h / 7.0));
    // `:27248` — the body frame at Centre.
    let body_uv = flip_uv(npc_frame_uv(tex, frame_h, n.frame()), n.sprite_dir > 0);
    let body_size = [tex.w * scale, frame_h * scale];
    // The arm layer push (both loops use the same size/origin).
    let push_arm = |r: &mut SpriteRenderer, pos: [f32; 2], is_left: bool, frame: i32, tint: [f32; 4], quads: &mut u32| {
        let a = if is_left { arm_left } else { arm_right };
        if let Some((a, fh)) = a {
            let auv = flip_uv(npc_frame_uv(a, fh, frame.max(0) as u32), n.sprite_dir > 0);
            let asize = [a.w * scale, fh * scale];
            push_centered(
                r, pos, asize, [asize[0] * 0.5, asize[1] * 0.5], auv, tint, rot, camera, zoom,
                screen,
            );
            *quads += 1;
        }
    };

    // `:27135-27209` — the state-8/9 dash trail and state-10 sun ring: per
    // ghost, the wings + Extra_157 + phase-2 wings + body + both arms, all
    // at `vector + offset` with `color2`. The ring helpers read
    // `Main.timeForVisualEffects` (game ticks), so `anim_time` (seconds)
    // becomes ticks here.
    for (gcolor, goff) in
        ed::hallow_boss_ghost_ring(n.ai[0], n.ai[1], anim_time * 60.0, n.vx, n.vy)
    {
        let pos = [vector[0] + goff[0], vector[1] + goff[1]];
        let tint = tint_bytes(gcolor);
        if let Some((wsize, wuv)) = wings {
            push_centered(
                r,
                pos,
                wsize,
                [wsize[0] * 0.5, wsize[1] * 0.5],
                wuv,
                tint,
                rot,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        if let (Some(suv), Some((wsize, _))) = (shader_body, wings) {
            push_centered(
                r,
                pos,
                wsize,
                [wsize[0] * 0.5, wsize[1] * 0.5],
                suv,
                tint,
                rot,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        if let Some((psize, puv)) = p2 {
            push_centered(r, pos, psize, half, puv, tint, rot, camera, zoom, screen);
            quads += 1;
        }
        push_centered(r, pos, body_size, half, body_uv, tint, rot, camera, zoom, screen);
        quads += 1;
        for &(is_left, frame) in &arm_draws {
            push_arm(r, pos, is_left, frame, tint, &mut quads);
        }
    }
    // `:27211` — the aura/wings with `color` (after `*= num4`).
    if let Some((wsize, wuv)) = wings {
        push_centered(
            r,
            vector,
            wsize,
            [wsize[0] * 0.5, wsize[1] * 0.5],
            wuv,
            body_tint,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    // `:27217-27219` — the `Extra_157` shader body copy (plain tint).
    if let (Some(suv), Some((wsize, _))) = (shader_body, wings) {
        push_centered(
            r,
            vector,
            wsize,
            [wsize[0] * 0.5, wsize[1] * 0.5],
            suv,
            body_tint,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    // `:27237-27247` — the phase-2 wings: the primary copy + four glow
    // ghosts at the pulsing halo radius (origin = halfSize).
    if let Some((psize, puv)) = p2 {
        push_centered(r, vector, psize, half, puv, body_tint, rot, camera, zoom, screen);
        quads += 1;
        let mut num16 = 0.0f32;
        while num16 < 1.0 {
            let off = ed::empress_halo_offset(rot, num16, pulse);
            let pos = [vector[0] + off[0], vector[1] + off[1]];
            push_centered(r, pos, psize, half, puv, glow_tint, rot, camera, zoom, screen);
            quads += 1;
            num16 += 0.25;
        }
    }
    // `:27248` — the body at Centre, origin = halfSize, scale = npc.scale.
    push_centered(r, vector, body_size, half, body_uv, body_tint, rot, camera, zoom, screen);
    quads += 1;
    // `:27249-27257` — the `Extra_188` halo ring (four copies), origin =
    // halfSize and `npc.scale` (NOT the halo sheet's own half, J4-4).
    if phase2 {
        if let Some(halo) = assets.empress_halo.as_ref() {
            let hsize = [halo.w * scale, halo.h * scale];
            let huv = flip_uv(halo.uv, n.sprite_dir > 0);
            let mut num16 = 0.0f32;
            while num16 < 1.0 {
                let off = ed::empress_halo_offset(rot, num16, pulse);
                let pos = [vector[0] + off[0], vector[1] + off[1]];
                push_centered(r, pos, hsize, half, huv, glow_tint, rot, camera, zoom, screen);
                quads += 1;
                num16 += 0.25;
            }
        }
    }
    // `:27258-27268` — the final arm pair with `color` (after `*= num4`).
    for &(is_left, frame) in &arm_draws {
        push_arm(r, vector, is_left, frame, body_tint, &mut quads);
    }
    quads
}

/// The generic NPC anchor (`Main.cs:26088-26089`) for a sheet-only draw:
/// the frame is `t.w x (t.h / count)` pixels and XNA draws it with
/// `origin = halfSize` at
/// `position + (width/2 - W/2 + halfSize.X, height - H/count + 4 +
/// halfSize.Y + num47 + num46)`, which collapses to the top-left
/// `[n.x + w/2 - W/2, n.y + h + 4 - H/count]` — the form every port draw
/// uses. The `halfSize`/`num45`/`num46`/`num47` overrides are applied once
/// in [`draw_npcs`] so this stays the shared seam.
/// `Main.npcFrameCount` (`Main.cs:2047-2119`) verbatim: the sheet's row
/// count per NET id, i.e. the divisor `NPC.SetFrameSize` uses
/// (`NPC.cs:67525-67533`) for the per-row frame height.
pub(crate) const NPC_FRAME_COUNT: [u32; 697] = [
    1, 2, 2, 3, 6, 2, 2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 2, 25, 23, 25, 21, 15, 26, 2, 10, 1, 16, 16,
    16, 3, 1, 15, 6, 1, 3, 2, 2, 21, 25, 1, 1, 1,
    3, 3, 15, 3, 7, 7, 6, 5, 6, 5, 3, 3, 23, 6,
    3, 6, 6, 2, 5, 6, 5, 7, 7, 4, 5, 8, 1, 5,
    1, 2, 4, 16, 5, 4, 4, 15, 16, 16, 16, 2, 4, 6,
    6, 18, 16, 1, 1, 1, 1, 1, 1, 4, 3, 1, 1, 1,
    1, 1, 1, 5, 6, 7, 16, 1, 1, 25, 23, 12, 20, 21,
    1, 2, 2, 3, 6, 1, 1, 1, 15, 4, 11, 1, 23, 6,
    6, 6, 1, 2, 2, 1, 3, 4, 1, 2, 1, 4, 2, 1,
    15, 3, 25, 4, 5, 7, 3, 2, 12, 12, 4, 4, 4, 8,
    8, 13, 5, 6, 4, 15, 23, 3, 15, 8, 5, 4, 13, 15,
    12, 4, 14, 14, 3, 2, 5, 3, 2, 3, 23, 5, 14, 16,
    5, 2, 2, 12, 3, 3, 3, 3, 2, 2, 2, 2, 2, 7,
    14, 15, 16, 8, 3, 15, 15, 16, 2, 3, 20, 25, 23, 26,
    4, 4, 16, 16, 20, 20, 20, 2, 2, 2, 2, 8, 12, 3,
    4, 2, 4, 25, 26, 26, 6, 3, 3, 3, 3, 3, 5, 4,
    4, 5, 4, 6, 7, 15, 4, 7, 6, 1, 1, 2, 4, 3,
    5, 3, 3, 3, 4, 5, 6, 4, 2, 1, 8, 4, 4, 1,
    8, 1, 4, 15, 15, 15, 15, 15, 15, 16, 15, 15, 15, 15,
    15, 3, 3, 3, 3, 3, 3, 16, 3, 6, 12, 21, 21, 20,
    16, 15, 15, 5, 5, 6, 6, 5, 2, 7, 2, 6, 6, 6,
    6, 6, 15, 15, 15, 15, 15, 11, 4, 2, 2, 3, 3, 3,
    16, 15, 16, 10, 14, 12, 1, 10, 8, 3, 3, 2, 2, 2,
    2, 7, 15, 15, 15, 6, 3, 10, 10, 6, 9, 8, 9, 8,
    20, 10, 6, 23, 1, 4, 24, 2, 4, 6, 6, 13, 15, 15,
    15, 15, 4, 4, 26, 23, 8, 2, 4, 4, 4, 4, 2, 2,
    4, 12, 12, 9, 9, 9, 1, 9, 11, 2, 2, 9, 5, 6,
    4, 18, 8, 11, 1, 4, 5, 8, 4, 1, 1, 1, 1, 4,
    2, 5, 4, 11, 5, 11, 1, 1, 1, 10, 10, 15, 8, 17,
    6, 6, 1, 12, 12, 13, 15, 9, 5, 10, 7, 7, 7, 7,
    7, 7, 7, 4, 4, 16, 16, 25, 5, 7, 3, 13, 2, 6,
    2, 19, 19, 19, 20, 26, 3, 1, 1, 1, 1, 1, 16, 21,
    9, 16, 7, 6, 18, 13, 20, 12, 12, 20, 6, 14, 14, 14,
    14, 6, 1, 3, 25, 19, 20, 22, 2, 4, 4, 4, 11, 9,
    8, 1, 9, 1, 8, 8, 12, 12, 11, 11, 11, 11, 11, 11,
    11, 11, 11, 1, 6, 9, 1, 1, 1, 1, 1, 1, 4, 1,
    10, 1, 8, 4, 1, 5, 8, 8, 8, 8, 9, 9, 5, 4,
    8, 16, 8, 2, 3, 3, 6, 6, 7, 13, 4, 4, 4, 4,
    1, 1, 1, 8, 25, 11, 14, 14, 14, 17, 17, 17, 5, 5,
    5, 14, 14, 14, 9, 9, 9, 9, 17, 17, 16, 16, 18, 18,
    10, 10, 10, 10, 4, 1, 6, 9, 6, 4, 4, 4, 14, 4,
    25, 13, 3, 7, 6, 6, 1, 4, 4, 4, 4, 4, 4, 4,
    15, 15, 8, 8, 2, 6, 15, 15, 6, 13, 5, 5, 7, 5,
    14, 14, 4, 6, 21, 1, 1, 1, 11, 12, 6, 6, 17, 6,
    16, 21, 16, 23, 5, 16, 2, 28, 28, 6, 6, 6, 6, 6,
    6, 6, 7, 7, 7, 7, 7, 7, 7, 3, 4, 6, 27, 16,
    2, 2, 4, 3, 4, 23, 6, 1, 1, 2, 8, 8, 14, 6,
    6, 6, 6, 6, 2, 4, 14, 14, 14, 14, 14, 14, 14, 1,
    1, 13, 6, 13, 1, 3, 16, 3, 30, 3, 1,
];

/// `TextureAssets.Npc[]` index for a kind — the sheet the draw arms sample and
/// so the sheet whose row count the `FindFrame` machine must respect. For most
/// kinds this is `NpcKind::net_id`; the lunar families spell it out because
/// their bestiary rows were keyed on the art's first member, not the drawn
/// kind.
pub(crate) fn texture_net_id(kind: NpcKind) -> u16 {
    match kind {
        NpcKind::StardustWormHead => 402,
        NpcKind::StardustCellBig => 405,
        NpcKind::StardustCellSmall => 406,
        NpcKind::StardustJellyfishBig => 407,
        NpcKind::StardustSpiderBig => 409,
        NpcKind::StardustSpiderSmall => 410,
        NpcKind::StardustSoldier => 411,
        NpcKind::SolarCrawltipedeHead => 412,
        NpcKind::SolarCrawltipedeBody => 413,
        NpcKind::SolarCrawltipedeTail => 414,
        NpcKind::SolarDrakomire => 415,
        NpcKind::SolarDrakomireRider => 416,
        NpcKind::SolarSroller => 417,
        NpcKind::SolarCorite => 418,
        NpcKind::SolarSelenian => 419,
        NpcKind::NebulaFloater => 420,
        NpcKind::BrainSuckler => 421,
        NpcKind::NebulaBeast => 423,
        NpcKind::Predictor => 424,
        NpcKind::VortexRifleman => 425,
        NpcKind::VortexHunter => 426,
        NpcKind::VortexAlien => 427,
        NpcKind::VortexHeadcrab => 428,
        NpcKind::VortexSoldier => 429,
        NpcKind::SolarSpearman => 518,
        // The wyvern family (S1-D-3): one sheet per kind, the vanilla
        // ids (the sheets are deferred — the ~71-px atlas headroom).
        NpcKind::WyvernHead => 87,
        NpcKind::WyvernLegs => 88,
        NpcKind::WyvernBody => 89,
        NpcKind::WyvernBody2 => 90,
        NpcKind::WyvernBody3 => 91,
        NpcKind::WyvernTail => 92,
        NpcKind::MoonLordHead => 396,
        NpcKind::MoonLordHand => 397,
        NpcKind::MoonLordCore => 398,
        NpcKind::MoonLordFreeEye => 400,
        NpcKind::MoonLordLeechBlob => 401,
        // The Destroyer family + the Probe keep their vanilla sheet ids
        // (the protocol ids are port-local — gate-reassigned 216/217/218).
        NpcKind::TheDestroyer => 134,
        NpcKind::TheDestroyerBody => 135,
        NpcKind::TheDestroyerTail => 136,
        NpcKind::Probe => 139,
        // S1-D-3 W-9 fishron wiring — the hazards' bestiary entries fold
        // onto the boss/Sharkron rows (`entry_for_npc`), but their DRAW
        // sheets are their own `TextureAssets.Npc[type]` (371/373).
        NpcKind::DetonatingBubble => 371,
        NpcKind::Sharkron2 => 373,
        // W4-d34: the Bone Serpent's body/tail bestiary credits fold onto the
        // head, but their DRAW sheets are their own NPC_40/41 (the Destroyer
        // precedent).
        NpcKind::BoneSerpentBody => 40,
        NpcKind::BoneSerpentTail => 41,

        // W4-d39: the white archer's bestiary credit folds onto 379
        // (Hide=true), but its DRAW sheet is its own NPC_380 (the
        // Sharkron2 precedent).
        NpcKind::CultistArcherWhite => 380,
        // S1-F-13d: the Force Bubble's bestiary credit folds onto the
        // Officer (Hide=true), but its DRAW sheet is its own NPC_384
        // (the officer's shield overlay, `Main.cs:25773-25777`) — the
        // fishron-hazard precedent. The turret has its own entry (387).
        // W4-d35 (D): the 96/97/99/100 Hide kinds' DRAW sheets are their
        // own NPC_<id> (net_id() folds to the head; the fishron-hazard precedent).
        NpcKind::DiggerBody => 96,
        NpcKind::DiggerTail => 97,
        NpcKind::SeekerBody => 99,
        NpcKind::SeekerTail => 100,
        // W4-d35 (F): the 112 Hide kinds' DRAW sheets are their
        // own NPC_<id> (net_id() folds to the head; the fishron-hazard precedent).
        NpcKind::VileSpit => 112,
        NpcKind::ForceBubble => 384,
        // W4-d37 — the NPCID 211-280 band's three Hide=true bestiary folds
        // draw their OWN sheets (the credit folds onto the visible twin,
        // but `TextureAssets.Npc[type]` is the kind's own — the ForceBubble
        // precedent): 230 the goldfish walker, 236 the jungle creeper,
        // 239 the blood crawler.
        NpcKind::GoldfishWalker => 230,
        NpcKind::JungleCreeper => 236,
        NpcKind::BloodCrawler => 239,
        // W4-d40 sheets phase: the 421-490 band's Hide-fold / no-entry kinds
        // draw their OWN `NPC_<id>` sheet. The fold kinds' `net_id()` returns
        // the HEAD id (the bestiary credit fold), so the wildcard would
        // mis-route the sheet — the d35 DiggerBody/SeekerBody/VileSpit
        // fishron-hazard precedent. The four no-entry kinds
        // (BoneThrowingSkeleton2/3/4, TargetDummy) have cs_id hand rows but
        // NO bestiary entry, so `net_id()` would panic — the explicit row
        // bypasses it (the DetonatingBubble/Sharkron2 precedent).
        NpcKind::ArmedZombie => 430,
        NpcKind::ArmedZombieEskimo => 431,
        NpcKind::ArmedZombiePincussion => 432,
        NpcKind::ArmedZombieSlimed => 433,
        NpcKind::ArmedZombieSwamp => 434,
        NpcKind::ArmedZombieTwiggy => 435,
        NpcKind::ArmedZombieCenx => 436,
        NpcKind::BoneThrowingSkeleton => 449,
        NpcKind::BoneThrowingSkeleton2 => 450,
        NpcKind::BoneThrowingSkeleton3 => 451,
        NpcKind::BoneThrowingSkeleton4 => 452,
        // W4-d9 wiring (d40 rows): the dragon segments' bestiary credits
        // fold onto the head (`entry_for_npc`), but their DRAW sheets are
        // their own `TextureAssets.Npc[type]` (455-459) — the fishron-
        // hazard precedent. The head 454 + the squidhead 521 keep their
        // own net ids (no hand row needed).
        NpcKind::CultistDragonBody1 => 455,
        NpcKind::CultistDragonBody2 => 456,
        NpcKind::CultistDragonBody3 => 457,
        NpcKind::CultistDragonBody4 => 458,
        NpcKind::CultistDragonTail => 459,
        NpcKind::MothronEgg => 478,
        NpcKind::TargetDummy => 488,
        // W4-d42 - the folded kinds keep their OWN draw sheets (the
        // ForceBubble precedent - the bestiary credit folds, the
        // sheet does not).
        NpcKind::BloodEelBody => 622,
        NpcKind::BloodEelTail => 623,
        // W4-d42 - the folded kinds keep their OWN draw sheets (the
        // ForceBubble precedent - the bestiary credit folds, the
        // sheet does not).
        NpcKind::Grebe2 => 609,
        // W4-d42 - the folded kinds keep their OWN draw sheets (the
        // ForceBubble precedent - the bestiary credit folds, the
        // sheet does not).
        NpcKind::Seagull2 => 603,
        // W4-d42 - the folded kinds keep their OWN draw sheets (the
        // ForceBubble precedent - the bestiary credit folds, the
        // sheet does not).
        NpcKind::ArmedTorchZombie => 591,
        NpcKind::GoldGoldfishWalker => 593,
        // W4-d42 - the folded kinds keep their OWN draw sheets (the
        // ForceBubble precedent - the bestiary credit folds, the
        // sheet does not).
        NpcKind::BartenderUnconscious => 579,
        // W4-d33 — the dragonflies' bestiary credits fold onto the Red
        // 599 card (`entry_for_npc`), but their DRAW sheets are their own
        // `TextureAssets.Npc[type]` (595-598) — the fishron-hazard /
        // wyvern-segment precedent.
        NpcKind::BlackDragonfly => 595,
        NpcKind::BlueDragonfly => 596,
        NpcKind::GreenDragonfly => 597,
        NpcKind::OrangeDragonfly => 598,
        NpcKind::YellowDragonfly => 600,
        // W4-d33 wiring — the fairy critters + the windy balloon draw
        // their own `TextureAssets.Npc[type]` sheets (583/584/585/594);
        // the net ids already ride the vanilla types, but the explicit
        // rows keep the draw-sheet census complete (the dragonfly
        // precedent). d42 batch-2/3's rows, constants-copy (keep-one
        // d37c-E3).
        NpcKind::FairyCritterPink => 583,
        NpcKind::FairyCritterGreen => 584,
        NpcKind::FairyCritterBlue => 585,
        NpcKind::WindyBalloon => 594,
        // W4-c8 — the TruffleWormDigger's bestiary entry folds onto the
        // TruffleWorm (Hide=true), but its DRAW sheet is its own NPC_375
        // (the fishron-hazard precedent). The eight crawlers ride cs_id.
        NpcKind::TruffleWormDigger => 375,
        // W4-c6 style-59 wiring: the blade's bestiary credit folds onto the
        // Pumpking (Hide=true), but its DRAW sheet is its own NPC_328
        // (`TextureAssets.Npc[328]`) — the fishron-hazard / ForceBubble
        // precedent. `net_id()` would read the folded 327, so the explicit
        // row keeps the blade on its own art.
        NpcKind::PumpkingBlade => 328,
        // W4-d41 — the cavern crawdads/shellies: the 2-variants' bestiary
        // credits fold onto the 1-variants (`ContentSamples.cs:1019-1020`),
        // but their DRAW sheets are their own NPC_495/NPC_497 — the
        // fishron-hazard precedent.
        NpcKind::Crawdad2 => 495,
        NpcKind::GiantShelly2 => 497,
        // W4-d41 — the salamander colours fold onto the 499 bestiary
        // entry, but their DRAW sheets are their own NPC_<type> — the
        // fishron-hazard precedent. (499 is the entry's own id, so
        // Salamander2 rides the fallback.)
        NpcKind::Salamander => 498,
        NpcKind::Salamander3 => 500,
        NpcKind::Salamander4 => 501,
        NpcKind::Salamander5 => 502,
        NpcKind::Salamander6 => 503,
        NpcKind::Salamander7 => 504,
        NpcKind::Salamander8 => 505,
        NpcKind::Salamander9 => 506,
        // W4-d41 — the Dune Splicer segments fold onto the head's
        // bestiary entry, but their DRAW sheets are their own
        // NPC_511/NPC_512 — the fishron-hazard precedent. (510 is the
        // entry's own id, so the head rides the fallback.)
        NpcKind::DuneSplicerBody => 511,
        NpcKind::DuneSplicerTail => 512,
        // W4-d41 — the Tomb Crawler segments fold onto the head's
        // bestiary entry, but their DRAW sheets are their own
        // NPC_514/NPC_515. (513 is the entry's own id.)
        NpcKind::TombCrawlerBody => 514,
        NpcKind::TombCrawlerTail => 515,
        // W4-d41 — the sand poacher's wall form folds onto the walker's
        // bestiary entry, but its DRAW sheet is its own NPC_531. (530 is
        // the entry's own id.)
        NpcKind::DesertScorpionWall => 531,
        // W4-f18 batch 2 — the Duck2 363's bestiary credit folds onto the
        // Duck 362 (`entry_for_npc`), but its DRAW sheet is its own
        // NPC_363 (the swimming form's art) — the fishron-hazard precedent.
        // W4-f18 batch 3 — the folded DuckWhite2 365 / TruffleWormDigger
        // 375 keep their OWN draw sheets (the bestiary fold is the
        // credit's, not the texture's — the fishron-hazard precedent).
        // W4-f18 batch 4 — the folded CultistArcherWhite 380 keeps its OWN
        // draw sheet (the bestiary fold is the credit's, not the texture's).
        // W4-d36 E4 batch 2: the Black Recluse's bestiary credit folds
        // onto 238 BlackRecluseWall (`ContentSamples.cs:1036`, Hide=true),
        // but its DRAW sheet is its own NPC_163 (the ground crawler's art)
        // — the fishron-hazard precedent. The 238 wall form is d37's kind.
        NpcKind::BlackRecluse => 163,
        // W4-d36 E4 batch 4: the Lihzahrd Crawler's bestiary credit folds
        // onto the 198 entry (`ContentSamples.cs:1052`, Hide=true
        // `NPCID.cs:2577-2582`), but its DRAW sheet is its own NPC_199
        // (the crawler form's art) — the BlackRecluse precedent.
        NpcKind::LihzahrdCrawler => 199,
        // W4-f18 batch 2 — the Duck2 363's bestiary credit folds onto the
        // Duck 362 (`entry_for_npc`), but its DRAW sheet is its own
        // NPC_363 (the swimming form's art) — the fishron-hazard precedent.
        NpcKind::Duck2 => 363,
        // W4-f18 batch 3 — the folded DuckWhite2 365 keeps its OWN draw
        // sheet (the bestiary fold is the credit's, not the texture's — the
        // fishron-hazard precedent). The TruffleWormDigger 375 row is the
        // one at `NpcKind::TruffleWormDigger => 375` above; the
        // CultistArcherWhite 380 row is the one at its first arm.
        NpcKind::DuckWhite2 => 365,
        // W4-d125 - the Empress + Lacewing draw their OWN sheets
        // (`TextureAssets.Npc[636]` / `[661]`, `Main.cs:2047-2119`/`:2047-2119`).
        // `net_id()` folds to the bestiary row (the Lacewing's own credit is
        // 661 but the port-local type is 742), so the DRAW sheet is spelled
        // out here - the wyvern-segment precedent.
        NpcKind::EmpressOfLight => 636,
        NpcKind::PrismaticLacewing => 661,
        // F460 c2089 (a16-020) — the worm segments' and Golem parts' bestiary
        // credits fold onto the head/body (`try_entry_for_npc`), but their
        // DRAW sheets are each kind's own `TextureAssets.Npc[type]`
        // (`NPCID.cs:11085-11101`, `:11305-11309`, `:11563-11569`; the
        // fishron-hazard precedent). Without these rows the wildcard returned
        // the folded head id (7/10/13/117/245) and drew the foreign sheet.
        NpcKind::DevourerBody => 8,
        NpcKind::DevourerTail => 9,
        NpcKind::GiantWormBody => 11,
        NpcKind::GiantWormTail => 12,
        NpcKind::EaterOfWorldsBody => 14,
        NpcKind::EaterOfWorldsTail => 15,
        NpcKind::LeechBody => 118,
        NpcKind::LeechTail => 119,
        NpcKind::GolemHead => 246,
        NpcKind::GolemFistLeft => 247,
        NpcKind::GolemFistRight => 248,
        NpcKind::GolemHeadFree => 249,
        // `NPCID.OwlMimic = 689` (`NPCID.cs:12449`): the credit folds onto the
        // Owl (`try_entry_for_npc`), the draw sheet is NPC_689 (the dedicated
        // draw arm already reads 689).
        NpcKind::OwlMimic => 689,
        _ => kind.net_id() as u16,
    }
}

/// The vanilla row count for a net id, falling back to a single-frame strip.
pub(crate) fn npc_rows(net_id: u16) -> u32 {
    NPC_FRAME_COUNT.get(net_id as usize).copied().unwrap_or(1)
}

/// The net ids whose sheets live in [`NpcAssets::npc_sheets`]: the stardust/
/// solar nebula/vortex pillar families and the Moon Lord's parts. Each one is
/// its own `TextureAssets.Npc[type]` texture in the vanilla; the v1 loaded one
/// sheet per FAMILY, so every kind but the first drew a row of a foreign sheet.
/// The Moon Lord parts' extra overlay sheets (`Main.cs:25326-25328`,
/// `:25379-25384`, `:24823`). Named constants so the sheet-packing audit can
/// assert each one is in `assets::STATIC_SHEET_NAMES` — the M4-NPC-3v bug was
/// a draw arm asking `sky_tex` for a sheet the atlas never packed.
pub(crate) const ML_TORSO_SHEET: &str = "Extra_13";
pub(crate) const ML_CORE_PLATE_SHEET: &str = "Extra_16";
pub(crate) const ML_HAND_BASE_SHEET: &str = "Extra_17";
pub(crate) const ML_EYE_SHEET: &str = "Extra_19";
pub(crate) const ML_CORE_ARM_SHEET: &str = "Extra_14";
pub(crate) const ML_HAND_ARM_SHEET: &str = "Extra_15";
pub(crate) const ML_HEAD_FACE_SHEET: &str = "Extra_18";
pub(crate) const ML_CONNECTOR25_SHEET: &str = "Extra_25";
pub(crate) const ML_CONNECTOR26_SHEET: &str = "Extra_26";
pub(crate) const ML_CONNECTOR29_SHEET: &str = "Extra_29";
pub(crate) const NINJA_SHEET: &str = "Ninja";
pub(crate) const QUEEN_SLIME_WINGS_SHEET: &str = "Extra_185";

const PILLAR_SHEETS: &[u32] = &[
    396, 397, 398, 400, 401, // the Moon Lord's parts
    402, 403, 404, 405, 406, 407, // the stardust pillar's mobs
    409, 410, 411, 412, 413, 414, // the stardust spiders/soldier/worm
    415, 416, 417, 418, 419, // the solar pillar's mobs
    420, 421, 423, 424, 425, // the nebula pillar's mobs
    426, 427, 428, 429, // the vortex pillar's mobs
    518, // the solar spear-man
    549, // DD2LanePortal (`Main.cs:24590` case 549, own sheet NPC_549)
];

/// W4-c6 style-59 — the Pumpking blade's two-link chain geometry
/// (`Main.cs:23093-23128`). Returns the two link quads' (centre X,
/// centre Y, rotation): from (position.X + width·0.5 − 5·ai[0],
/// position.Y + 20), link 0 steps 92 px along (dx − 200·ai[0], dy + 130)
/// toward the carrier's centre −30 Y; link 1 steps 60 px along
/// (dx − 50·ai[0], dy + 80) from the HALF-ADVANCED point (`:23124-23125`
/// moves the origin a further half-step after link 0's draw). Each
/// rotation is `atan2(dy, dx) − 1.57f` (the literal). `carrier` is the
/// linked slot's centre — `None` reads (0, 0), the C#'s inactive-NPC
/// slot read (`Main.npc[(int)ai[1]]` has NO active gate; the pre-pass's
/// -1 sentinel clamps to the empty slot 0).
fn pumpking_blade_chain(n: &Npc, carrier: Option<(f32, f32)>) -> [(f32, f32, f32); 2] {
    let (w, _h) = n.size();
    let (ccx, ccy) = carrier.unwrap_or((0.0, 0.0));
    let mut vx = n.x + w * 0.5 - 5.0 * n.ai[0];
    let mut vy = n.y + 20.0;
    let mut out = [(0.0f32, 0.0f32, 0.0f32); 2];
    for (i, slot) in out.iter_mut().enumerate() {
        let (side, down, len) = if i == 0 {
            (200.0, 130.0, 92.0)
        } else {
            (50.0, 80.0, 60.0)
        };
        let dx = ccx - vx - side * n.ai[0];
        let dy = ccy - 30.0 - vy + down;
        // `92f / (float)Math.Sqrt(...)` — sum of squares in f32, sqrt in
        // f64 narrowed once to f32, then the f32 divide. NO max-1 floor
        // (a zero-length vector reads NaN in the C# too — kept verbatim).
        let scale = len / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        vx += dx * scale;
        vy += dy * scale;
        *slot = (vx, vy, (dy as f64).atan2(dx as f64) as f32 - 1.57);
        if i == 0 {
            // `:23124-23125` — the half-step advance before link 1 (the
            // origin ends 1.5× the 92-step from the start).
            vx += dx * scale / 2.0;
            vy += dy * scale / 2.0;
        }
    }
    out
}

/// fix12-boss-draw (#39) — the Skeletron Prime limbs' two-bone arm chain
/// (`Main.cs:23219-23261`, the `aiStyle 33..36` block). Returns the two
/// quads' (centre X, centre Y, rotation): from
/// `(position.X + width/2 − 5·ai[0], position.Y + 20)` toward the head's
/// centre, link 0 steps 92 px along `(dx − 200·ai[0], dy + 130)` and
/// advances a further half-step before link 1, which steps 60 px along
/// `(dx − 50·ai[0], dy + 80)`. `head` is `Main.npc[ai[1]]`'s centre —
/// `None` keeps the C#'s empty-slot (0, 0) read (the source has no
/// active gate on the index).
fn prime_limb_bones(n: &Npc, head: Option<(f32, f32)>) -> [(f32, f32, f32); 2] {
    let (w, _h) = n.size();
    let (hx, hy) = head.unwrap_or((0.0, 0.0));
    let mut vx = n.x + w * 0.5 - 5.0 * n.ai[0];
    let mut vy = n.y + 20.0;
    let mut out = [(0.0f32, 0.0f32, 0.0f32); 2];
    for (i, slot) in out.iter_mut().enumerate() {
        let (side, down, len) = if i == 0 {
            (200.0, 130.0, 92.0)
        } else {
            (50.0, 80.0, 60.0)
        };
        // `:23224-23245` — the head deltas, then the segment bent by the
        // seat side before the length scale.
        let dx = hx - vx - side * n.ai[0];
        let dy = hy - vy + down;
        let scale = len / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        vx += dx * scale;
        vy += dy * scale;
        *slot = (vx, vy, (dy as f64).atan2(dx as f64) as f32 - 1.57);
        if i == 0 {
            // `:23248-23252` — the half-step advance before link 1.
            vx += dx * scale / 2.0;
            vy += dy * scale / 2.0;
        }
    }
    out
}

/// F459 c2082 (a16-013) — `Main.npc[(int)ai[1]]` for the `type == 36`
/// Skeletron hand (`Main.cs:23134-23135`): the slot's top-left plus its
/// INTEGER box halves (`(float)(width / 2)`). The C# reads the slot
/// UNCONDITIONALLY — no kind/hp filter and no live-head fallback
/// (`NPC.cs:22040`/`:22045` writes the head's slot into `ai[1]`). The
/// port's hand spawn stores the head's stable `uid + 1` in `ai[1]`
/// (`world_sim/npcs.rs` uid convention), so the slot resolves by uid;
/// an unresolved id keeps the C#'s empty-slot (`(0, 0)`, zero box) read.
fn skeletron_hand_head(npcs: &[Npc], n: &Npc) -> (f32, f32, i32, i32) {
    let head = if n.ai[1] >= 0.0 {
        let id = n.ai[1] as u32;
        npcs.iter().find(|c| c.uid != 0 && c.uid + 1 == id)
    } else {
        None
    };
    head.map_or((0.0, 0.0, 0, 0), |c| {
        let (cw, ch) = c.size();
        (c.x, c.y, cw as i32, ch as i32)
    })
}

/// F459 c2082 (a16-013) — `DrawNPCDirect`'s `type == 36` Skeletron hand
/// chain (`Main.cs:23129-23177`): the selected sheet (`localAI[3] == 1` →
/// `BoneArm3`, else `BoneArm`, `:23157-23164`), the source rect clipped to
/// `TextureAssets.BoneArm`'s frame (the C#'s `new Rectangle(0, 0,
/// BoneArm.Width(), BoneArm.Height())` — `Arm_Bone_3` is 28x98, `Arm_Bone`
/// 26x98) with that frame size, and the two `(anchor, rotation)` legs from
/// the shared `bone_arm_sprites` walk (`main_dust_b.rs`, `:23131-23155`).
fn skeletron_hand_chain<'a>(
    n: &Npc,
    arm: Option<&'a BgTex>,
    arm3: Option<&'a BgTex>,
    head: Option<(f32, f32, i32, i32)>,
) -> Option<(&'a BgTex, [f32; 4], [f32; 2], [(Vec2, f32); 2])> {
    let arm = arm?;
    let tex = if n.local_ai[3] == 1.0 { arm3? } else { arm };
    // `Main.cs:23159`/`:23163`: the source rect and origin are BoneArm's
    // even when BoneArm3 is sampled.
    let du = (tex.uv[2] - tex.uv[0]) / tex.w;
    let dv = (tex.uv[3] - tex.uv[1]) / tex.h;
    let uv = [
        tex.uv[0],
        tex.uv[1],
        tex.uv[0] + arm.w * du,
        tex.uv[1] + arm.h * dv,
    ];
    let (hx, hy, hw, hh) = head.unwrap_or((0.0, 0.0, 0, 0));
    let (w, _h) = n.size();
    let legs = crate::main_dust_b::bone_arm_sprites(n.x, n.y, w, n.ai[0], hx, hy, hw, hh);
    Some((tex, uv, [arm.w, arm.h], legs))
}

/// fix12-boss-draw (#40) — the C# chain walk shared by the Plantera hook
/// (263, `Chain26`, `Main.cs:22805-22832`) and tentacle (264, `Chain27`,
/// `:22833-22865`). Returns one (centre X, centre Y, rotation, source
/// height) per link: the 16-px leading height, the 32-px approach band
/// shrinking the final link to the remainder, the FIRST-vector
/// `atan2(dy, dx) − 1.57` rotation (the C# never re-aims inside the
/// loop). The caller samples the light where each link is drawn.
fn plantera_chain_links(
    from: (f32, f32),
    to: (f32, f32),
    net_offset: (f32, f32),
) -> Vec<(f32, f32, f32, f32)> {
    let (mut x, mut y) = from;
    // `Main.cs:22808-22810`: the fixed rotation comes from the BARE body
    // centre deltas (no `netOffset`).
    let mut dx = to.0 - x;
    let mut dy = to.1 - y;
    let rot = (dy as f64).atan2(dx as f64) as f32 - 1.57;
    let mut out = Vec::new();
    let mut more = true;
    while more {
        // `:22814-22822` — num9 = 16, num10 = 32; the short tail shrinks
        // to `(int)num11 − 32 + 16` and clears the loop flag. The C# has NO
        // early exit: it always scales by `num9 / num11` and draws the
        // final link (a non-positive `num9` / zero `num11` gives the NaN or
        // negative-height tail quad, which the caller drops when non-finite).
        let mut h = 16.0f32;
        let dist = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        if dist < 32.0 {
            h = (dist as i32) as f32 - 32.0 + 16.0;
            more = false;
        }
        let k = h / dist;
        dx *= k;
        dy *= k;
        x += dx;
        y += dy;
        out.push((x, y, rot, h));
        // `Main.cs:22827-22828`: the post-step re-aim DOES add the body's
        // `netOffset` (the pre-loop `:22808-22809` deltas do not).
        dx = to.0 + net_offset.0 - x;
        dy = to.1 + net_offset.1 - y;
    }
    out
}

/// The Destroyer's segments + the Probe (S1-D-3-wire-destroyer): the
/// vanilla sheets keyed by their net ids (the head's NPC_134 rides the
/// dedicated `destroyer` field).
const DESTROYER_SHEETS: &[u32] = &[135, 136, 139];

/// The Pumpkin Moon wave family's sheets (`S1-F-13b` Phase 2): one sheet per
/// kind, exactly as the vanilla's `TextureAssets.Npc[type]` — each Scarecrow
/// (305-314) and the five named kinds (315/325/326/327/329/330) draws its own
/// `NPC_<id>` art. Keyed by the vanilla net id
/// ([`NpcKind::pumpkin_moon_type`]) in [`NpcAssets::npc_sheet`].
/// S1-D-3ff wave A — the 24 LOW-id kinds' own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `PUMPKIN_SHEETS`.
pub(crate) const WAVE_A_SHEETS: &[u32] = &[
    16, 59, 71, 81, 138, 147, 183, 184, 225, // the nine slimes
    190, 191, 192, 193, 194, // the five demon-eye variants
    52, 53, 132, 161, 186, 187, 188, 189, 200, 223, // the ten walkers
];

/// S1-D-3 W-9 fishron wiring — the boss + its three hazards' own sheets
/// (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `WAVE_A_SHEETS`.
pub(crate) const FISHRON_SHEETS: &[u32] = &[
    370, // Duke Fishron
    371, // the Detonating Bubble
    372, // the Sharkron
    373, // the Sharkron2
];
/// S1-D-3z — the five holiday zombies' own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `WAVE_A_SHEETS`. The halloween trio
/// (319-321) and the xmas pair (331-332) each draw their own `NPC_<id>` art.
pub(crate) const HOLIDAY_ZOMBIE_SHEETS: &[u32] = &[319, 320, 321, 331, 332];

/// S1-D-3z (zombie fighter audit) — the blood-moon pair's own sheets (the
/// vanilla's `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `HOLIDAY_ZOMBIE_SHEETS`. 489 draws
/// its 9-row humanoid strip, 490 its 8-row flap strip
/// (`Main.npcFrameCount`, `Main.cs:2047-2119`).
pub(crate) const BLOOD_MOON_SHEETS: &[u32] = &[489, 490];

/// W4-g5 — the two unclaimed aiStyle-8 casters' own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `BLOOD_MOON_SHEETS`.
pub(crate) const G5_CASTER_SHEETS: &[u32] = &[172, 693];
/// W4-f42 — the sandstorm debris + desert family's sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// [`NpcAssets::npc_sheets`] exactly like `WAVE_A_SHEETS`.
pub(crate) const DESERT_SHEETS: &[u32] = &[
    546, // the Tumbleweed
    61,  // the Vulture
    69,  // the Antlion
    78,  // the Mummy
    79,  // the DarkMummy
    630, // the BloodMummy
    80,  // the LightMummy
    580, // the WalkingAntlion
    581, // the FlyingAntlion
    // W4-d41 union: the desert antlions' + the Dune Splicer chain's own
    // sheets (the W4-d41 DESERT_SHEETS body, merged here so no draw arm loses
    // its sheet). `508`..`512` were a separate const in the splice.
    508, // the Sand Poacher / antlion family
    509,
    510,
    511,
    512,
];

pub(crate) const PUMPKIN_SHEETS: &[u32] = &[
    305, 306, 307, 308, 309, 310, 311, 312, 313, 314, // Scarecrow1-10
    315, // the Headless Horseman
    325, // the Mourning Wood
    326, // Splinterling
    327, // the Pumpking
    329, // the Hellhound
    330, // the Poltergeist
];

/// The Plantera minion family's sheets (S1-D-3-wire-plantera-minions):
/// one `NPC_<id>` sheet per kind (261 the FungiSpore, 263 the hook, 264
/// the tentacle, 265 the Spore — the vanilla's `TextureAssets.Npc[type]`),
/// keyed by the vanilla net id in [`NpcAssets::npc_sheet`].
pub(crate) const PLANTERA_MINION_SHEETS: &[u32] = &[261, 263, 264, 265];

/// The Frost Moon wave family's sheets (`S1-F-13c` slice B): one sheet per
/// kind, exactly as the vanilla's `TextureAssets.Npc[type]` — each of the
/// eight (345-352) draws its own `NPC_<id>` art. Keyed by the vanilla net id
/// ([`NpcKind::frost_moon_type`]) in [`NpcAssets::npc_sheet`].
pub(crate) const FROST_SHEETS: &[u32] = &[
    345, // the Ice Queen
    346, // the Santa-NK1
    347, // the Elf Copter
    348, // the Nutcracker
    349, // the spinning Nutcracker
    350, // the Elf Archer
    351, // Krampus
    352, // Flocko
];

/// The Frost Moon wave family's sheets (`S1-F-13c` slice A): one sheet per
/// kind, exactly as the vanilla's `TextureAssets.Npc[type]` — the Zombie Elf
/// trio (338-340), the Present Mimic (341), the Gingerbread Man (342), the
/// Yeti (343) and the Everscream (344) each draw their own `NPC_<id>` art.
/// Keyed by the vanilla net id ([`NpcKind::frost_moon_type`]) in
/// [`NpcAssets::npc_sheet`].
pub(crate) const SNOW_SHEETS: &[u32] = &[
    338, 339, 340, // the Zombie Elf trio
    341, // the Present Mimic
    342, // the Gingerbread Man
    343, // the Yeti
    344, // the Everscream
];

/// The Queen Bee's volley minions' sheets (S1-D-3 W-3): `NPC_210`/`NPC_211`,
/// keyed by the vanilla net id in `NpcAssets::npc_sheets` like the families.
pub(crate) const BEE_SHEETS: &[u32] = &[210, 211];

/// W4-d38 b7 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B7_SHEETS: &[u32] = &[333, 334, 335, 336, 337];


/// W4-d38 b6 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B6_SHEETS: &[u32] = &[318, 322, 323, 324, 328];


/// W4-d38 b5 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B5_SHEETS: &[u32] = &[302, 303, 304, 316, 317];


/// W4-d38 b4 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B4_SHEETS: &[u32] = &[297, 298, 299, 300, 301];


/// W4-d38 b3 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B3_SHEETS: &[u32] = &[292, 293, 294, 295, 296];


/// W4-d38 b2 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B2_SHEETS: &[u32] = &[286, 287, 289, 290, 291];


/// W4-d38 b1 — the batch's own sheets (the vanilla's TextureAssets.Npc[type]),
/// keyed by the vanilla net id in NpcAssets::npc_sheets.
pub(crate) const D38_B1_SHEETS: &[u32] = &[281, 282, 283, 284, 285];

/// The small-kinds wiring wave's sheets (S1-D-3-wire-smallkinds): one sheet
/// per wired kind, exactly as the vanilla's `TextureAssets.Npc[type]` — the
/// Blazing Wheel (72), the Angry Nimbus (250), the Dungeon Spirit (288) and
/// the Force Bubble (384) each draw their own `NPC_<id>` art. Keyed by the
/// vanilla net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
pub(crate) const SMALL_KIND_SHEETS: &[u32] = &[
    72,  // the Blazing Wheel
    250, // the Angry Nimbus
    288, // the Dungeon Spirit
    384, // the Force Bubble
    // W4-d34 kinds 1-70 coverage wave (phases 1-3): the coverage kinds'
    // own sheets (the vanilla's `TextureAssets.Npc[type]`), keyed by the
    // vanilla net id in `NpcAssets::npc_sheets` exactly like the rows above.
    31, 34, 37, 43, 46, // phase 1
    39, 40, 41, 47, 48, // phase 2
    56, 57, 61, 62, 63, // phase 3
    67, 68, // phase 4 (merge-side: 64/69/70 dropped, g8-owned — 367 §1)
    // W4-e21 — the bunny statue's pair: the 7-row NPC_46/NPC_540 strips.
    // 46 is d34's phase-1 row above — the sheet id is deduped.
    // W4-e21 — the Party Bunny's 7-row NPC_540 strip.
    540, // the Party Bunny
    676, // the Shimmer Slime (doc-sweep lane 36)
    619, // the Blood Squid (W4-d11 DOC-SWEEP)
];

/// W4-d37 — the NPCID 211-280 band's own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `WAVE_A_SHEETS`. The three Hide=true
/// bestiary folds (230/236/239) still draw their OWN sheet here (the
/// `texture_net_id` rows) — the credit fold is bestiary-only.
pub(crate) const D37_SHEETS: &[u32] = &[
    217, 218, 219, 220, 221, // the beetles + snail + squid
    224, 226, // the flying fish + snake
    229, 230, // the pirate + goldfish walker
    231, 232, 233, 234, 235, // the hornets
    236, 237, 238, 239, 240, // the crawlers + wall crawlers
    241, 242, 243, 244, // the blood feeder/jelly, ice golem, rainbow slime
    251, 252, 253, 254, 255, // eyezor, parrot, reaper, mushroom zombies
    256, 257, 258, 259, 260, // the fungi family
    268, // the ichor sticker
    269, 270, 271, 272, 273, 274, 275, 276, 277, 278, 279, 280, // armored bones
];
/// W4-c10 — the waterfowl family's own sheets (`TextureAssets.Npc[type]`),
/// keyed by the vanilla net id in `NpcAssets::npc_sheets` exactly like
/// `SMALL_KIND_SHEETS`. All eight are 15-row strips
/// (`Main.npcFrameCount[362..365/602/603/608/609]` = 15, `Main.cs:2047-2119`).
pub(crate) const WATERFOWL_SHEETS: &[u32] = &[362, 363, 364, 365, 602, 603, 608, 609];

/// W4-d40 sheets phase + audit 4 c19995: all 55 kinds of the 421-490 band's
/// own sheets (merge-side: 56 minus the dropped CrimsonGoldfish 465 dup -
/// c4 owns @465) (`TextureAssets.Npc[type]`), keyed by the vanilla net id
/// in `NpcAssets::npc_sheets` exactly like `SMALL_KIND_SHEETS`. The 20
/// kinds formerly deferred (440/449/450/451/452/453/460/461/466/467/468/
/// 473/474/475/476/477/479/480/481/483) pack too now: the multi-page atlas
/// lifts the old 8192-px single-page bound (the d35 ATLAS-REPACK plan,
/// docs/research/113) and every one of the 20 rides `STATIC_SHEET_NAMES`
/// (assets.rs: NPC_440/449-452/476 in the audit-4 block, NPC_453/460/461/
/// 466-468/473-475/477/479-481/483 in the bestiary-portrait block). The
/// Hide-fold kinds draw their OWN sheets here even though their bestiary
/// credit folds onto the head — `texture_net_id`'s vanilla rows (the
/// fishron-hazard precedent).
pub(crate) const D40_SHEETS: &[u32] = &[
    430, // ArmedZombie (Hide-fold)
    431, // ArmedZombieEskimo (Hide-fold)
    432, // ArmedZombiePincussion (Hide-fold)
    433, // ArmedZombieSlimed (Hide-fold)
    434, // ArmedZombieSwamp (Hide-fold)
    435, // ArmedZombieTwiggy (Hide-fold)
    436, // ArmedZombieCenx (Hide-fold)
    437, // CultistTablet
    438, // CultistDevote
    440, // CultistBossClone
    442, // GoldBird
    443, // GoldBunny
    444, // GoldButterfly
    445, // GoldFrog
    446, // GoldGrasshopper
    447, // GoldMouse
    448, // GoldWorm
    449, // BoneThrowingSkeleton (Hide-fold)
    450, // BoneThrowingSkeleton2 (Hide-fold)
    451, // BoneThrowingSkeleton3 (Hide-fold)
    452, // BoneThrowingSkeleton4 (Hide-fold)
    453, // SkeletonMerchant
    454, // CultistDragonHead
    455, // CultistDragonBody1 (Hide-fold)
    456, // CultistDragonBody2 (Hide-fold)
    457, // CultistDragonBody3 (Hide-fold)
    458, // CultistDragonBody4 (Hide-fold)
    459, // CultistDragonTail (Hide-fold)
    460, // Butcher
    461, // CreatureFromTheDeep
    462, // Fritz
    463, // Nailhead
    464, // CrimsonBunny
    466, // Psycho
    467, // DeadlySphere
    468, // DrManFly
    469, // ThePossessed
    470, // CrimsonPenguin
    472, // ShadowFlameApparition
    473, // BigMimicCorruption
    474, // BigMimicCrimson
    475, // BigMimicHallow
    476, // BigMimicJungle
    477, // Mothron
    478, // MothronEgg (Hide-fold)
    479, // MothronSpawn
    480, // Medusa
    481, // GreekSkeleton
    482, // GraniteGolem
    483, // GraniteFlyer
    484, // EnchantedNightcrawler
    485, // Grubby
    486, // Sluggy
    487, // Buggy
    488, // TargetDummy (Hide-fold)
];

/// W4-d35 sheets phase: the 71-140 wave's 21 PACKED kinds' own sheets
/// (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `SMALL_KIND_SHEETS`. The wave's
/// other 12 kinds (79/80/84/85/86/103/104/109/110/120/122/140) stay
/// sheet-deferred (the wyvern precedent): the id-order greedy over the
/// real `.xnb` dims (`tools/_d35_idorder.js`, the c4 LZX harness) packs
/// these 21 at 8188 px main / 8188 px boot-font — 4 px under the 8192
/// strict-GPU bound; every skipped sheet would overflow it. The Hide
/// kinds 96/97/99/100/112 draw their OWN sheets here even though their
/// bestiary credit folds onto the head — `texture_net_id`'s vanilla rows
/// (the fishron-hazard precedent).
pub(crate) const D35_SHEETS: &[u32] = &[
    73,  // the Goblin Scout
    74,  // the Bird
    75,  // the Pixie
    77,  // the Armored Skeleton
    78,  // the Mummy
    82,  // the Wraith
    83,  // the Cursed Hammer
    93,  // the Giant Bat
    94,  // the Corruptor
    95,  // the Digger Head
    96,  // the Digger Body (Hide)
    97,  // the Digger Tail (Hide)
    98,  // the World Feeder head
    99,  // the World Feeder body (Hide)
    100, // the World Feeder tail (Hide)
    101, // the Clinger
    102, // the Angler Fish
    112, // the Vile Spit (Hide)
    116, // The Hungry II
    121, // the Slimer
    137, // the Illuminant Bat
];

/// W4-c3 (the style-10 family): the three kinds' own sheets
/// (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `SMALL_KIND_SHEETS`. E8 merge
/// drop (329 s3): the 34/289 rows ride d34/d38's sheet consts; only the
/// WaterBoltMimic's NPC_694 is c3's own.
pub(crate) const STYLE10_SHEETS: &[u32] = &[
    694, // the Water Bolt Mimic
];
/// `NpcAssets::npc_sheets` exactly like `WATERFOWL_SHEETS`. Row counts
/// (`Main.npcFrameCount`, `Main.cs:2047-2119`): 357→2, 442→5, 443→7, 444→3,
/// 445→13, 446→2, 447→6, 448→2, 484→2, 485/486/487→4.
/// E8 merge: the 442-448/484-487 rows ride d40's D40_SHEETS (the dup drop);
/// only the Worm 357 (not in D40_SHEETS) stays here.
pub(crate) const CRITTER_TAIL_SHEETS: &[u32] = &[357];

/// W4-c4: the style-44 swimmers' own sheets (`TextureAssets.Npc[type]`),
/// keyed by the vanilla net id in `NpcAssets::npc_sheets` exactly like
/// `SMALL_KIND_SHEETS`. The FlyingFish's protocol id is the port-local
/// 359 (d37's frozen-band row adopted; the original 354 retired — it
/// collided d37's CochinealBeetle), but its DRAW sheet is the
/// vanilla NPC_224 — `texture_net_id` rides `net_id()` (the bestiary row),
/// which already carries 224, so no override arm is needed. Measured
/// headroom (tools/atlas_sim.js's skyline packer over the real content
/// dims): the four sheets (40×128, 138×522, 100×378, 40×128) lift the
/// main set 7711 → 7757 px and the full gore+font set 8119 → 8143 px —
/// both under the 8192 strict-GPU bound.
pub(crate) const STYLE44_SHEETS: &[u32] = &[
    // E8 merge: 224 rides d37's D37_SHEETS (the FlyingFish dedupe).
    509, // the Giant Antlion Swarmer
    581, // the Antlion Swarmer
    587, // the Wandering Eye Fish
];

/// W4-c4: the style-16 swimmers' own sheets (`TextureAssets.Npc[type]`),
/// keyed by the vanilla net id in `NpcAssets::npc_sheets` exactly like
/// `STYLE44_SHEETS`. The CorruptGoldfish/Arapaima protocol ids are the
/// port-local 405/406 (the free-port band; the original 229/237 squatted
/// the reserved cs-owned holes), but
/// their DRAW sheets are the vanilla NPC_57/NPC_157 — `texture_net_id`
/// rides `net_id()` (the bestiary row), which carries 57/157, so no
/// override arm is needed. Measured headroom (tools/_w4c4_headroom.js's
/// skyline packer over the real content dims): the eight sheets lift the
/// main set 7757 → 7762 px and the full gore+font set 8143 → 8150 px —
/// both under the 8192 strict-GPU bound. The Orca's NPC_692 (136×992)
/// OVERFLOWS the full set (8226) — its sheet is atlas-deferred (the
/// wyvern precedent, ANALYSIS "The style-16 swimmers"); its AI + stats
/// are fully wired and the draw arm skips until the repack.
pub(crate) const STYLE16_SHEETS: &[u32] = &[
    // E8 merge: 57/241 ride d34/d37's sheet consts; 688 lands with d43
    // (the catchItem/anchor/module keepers stay wired on the vanilla id).
    157, // the Arapaima
    465, // the Vicious Goldfish
    592, // the Gold Goldfish
    607, // the Pupfish
    615, // the Dolphin
];

/// W4-d33 — the dragonfly sheets: one sheet per colour, exactly as the
/// vanilla's `TextureAssets.Npc[type]` — the Black (595), Blue (596),
/// Green (597), Orange (598), Red (599), Yellow (600) and Gold (601)
/// Dragonflies each draw their own `NPC_<id>` art. Keyed by the vanilla
/// net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
pub(crate) const DRAGONFLY_SHEETS: &[u32] = &[595, 596, 597, 598, 599, 600, 601];

/// W4-d33 wiring — the fairy critters' + the windy balloon's sheets: one
/// sheet per kind, exactly as the vanilla's `TextureAssets.Npc[type]`
/// (583/584/585 the 4-row fairy strips, 594 the balloon's 8-column
/// colour strip - `Main.cs:24347`'s `Frame(8, 1, frame.Y)`). Keyed by the
/// vanilla net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
/// d42 batch-2/3's rows, constants-copy (keep-one d37c-E3).
pub(crate) const FAIRY_BALLOON_SHEETS: &[u32] = &[583, 584, 585, 594];
/// W4-c7 — the firefly family's sheets (the aiStyle-64 wiring): one sheet
/// per kind, exactly as the vanilla's `TextureAssets.Npc[type]` — the
/// Firefly (355), the Lightning Bug (358), the Lavafly (654) and the
/// Shimmerfly (677) each draw their own `NPC_<id>` art. Keyed by the
/// vanilla net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
pub(crate) const FIREFLY_SHEETS: &[u32] = &[355, 358, 654, 677];
/// W4-c8 — the crawling-critter family's sheets (the aiStyle-66 wiring):
/// one sheet per kind, exactly as the vanilla's `TextureAssets.Npc[type]`
/// — the eight crawlers plus the TruffleWormDigger (375) each draw their
/// own `NPC_<id>` art. Keyed by the vanilla net id ([`NpcKind::cs_id`] /
/// [`texture_net_id`]) in [`NpcAssets::npc_sheet`].
///
/// W4-c8 final SHEETS census (the d35 lazy-load contract, research/113
/// §10 at `e5558b0a9`): the C# registers ALL `TextureAssets.Npc`
/// `DoNotLoad` (`AssetInitializer.cs:127-129`) and `Main.LoadNPC`
/// (`Main.cs:60726`) fires per DRAWN NPC from `NPC.SetFrameSize`
/// (`NPC.cs:67525-67533` ← `DrawNPCDirect` `Main.cs:22936`, call `:22939`) + the
/// bestiary hover (`UnlockableNPCEntryIcon.cs:185`) + the leashed-critter
/// draws (`LeashedCritter.cs:199`) — NOT on spawn. The port's eager
/// `STATIC_SHEET_NAMES` packing is the documented superset deviation
/// (the E-4b precedent); under the §10.6 step-7 amendment these nine
/// rows leave the eager union and join the per-world RESIDENT+SPAWNABLE
/// NPC page — all nine are in the d35 FINAL 490-name union inventory
/// (357/606 rows 82/83, 374/375 rows 50/51 owned c8; 448/484-487 ride
/// the d40 forecast), and the bestiary-opened superset (8 of the 9 in
/// `BESTIARY_NPC_SHEET_IDS`; 375 folds onto the TruffleWorm card) keeps
/// the atlas immutable in play. Real retail dims (the pinned d35
/// harness, LZX first-frame): 357/448/606 14×16, 374/375 38×144,
/// 484 18×20, 485/486/487 18×72 — 17,424 padded px total (PAD 2), the
/// rows divide evenly by `npcFrameCount` (2/4/4/2/2/4/4/4/2,
/// `Main.cs:2047-2119`). No code change here — the census + the witness.
// E8 merge: the 448/484-487 dups ride d40's D40_SHEETS (the dup drop).
pub(crate) const CRAWLER_SHEETS: &[u32] = &[357, 374, 375, 606];
/// The snail wall-crawler family + its shimmer target (W4-c9): the Snail
/// (359), the Glowing Snail (360), the Magma Snail (655) and the
/// Shimmerfly (677) each draw their own `NPC_<id>` art. Keyed by the
/// vanilla net id ([`NpcKind::net_id`]) in [`NpcAssets::npc_sheet`].
// Union: the Shimmerfly 677 is folded in here (the four-row c9 body);
// c7's FIREFLY_SHEETS keeps its own row for the draw arm.
pub(crate) const SNAIL_SHEETS: &[u32] = &[359, 360, 655, 677];

/// The gold critters (W4-c9): the Gold Bird (442), the Gold Grasshopper
/// (446) and the Gold Mouse (447) each draw their own `NPC_<id>` art.
/// Keyed by the vanilla net id ([`NpcKind::net_id`]) in
/// [`NpcAssets::npc_sheet`].
// E8 merge: the 5 gold sheets ride d40's D40_SHEETS (the dup drop) -
// the const retires empty (the chain link stays for the witness).
pub(crate) const GOLD_CRITTER_SHEETS: &[u32] = &[];
/// W4-c6 style-59 wiring: the Pumpking blade's own sheet
/// (`TextureAssets.Npc[328]`), keyed by the vanilla net id in
/// [`NpcAssets::npc_sheet`] — the bestiary credit folds onto the Pumpking
/// (Hide=true) but the DRAW sheet is its own (the fishron-hazard precedent).
pub(crate) const PUMPKING_BLADE_SHEET: &[u32] = &[328];

/// F459 c2087 — the DD2 Lightning Bug's own sheet (`TextureAssets.Npc[578]`,
/// the `value3` of the afterglow block, `Main.cs:23611`), keyed by its
/// vanilla net id in [`NpcAssets::npc_sheets`]. `NPC_578` already rides
/// `assets.rs`'s `STATIC_SHEET_NAMES`; the `npc_sheets` row was missing, so
/// the draw arm's `npc_sheet(578)` resolved to `None` and the arm no-drew.
pub(crate) const DD2_LIGHTNING_BUG_SHEET: &[u32] = &[578];

/// The man-eater family's sheets (W4-d23, aiStyle 13): Man Eater (43),
/// Snatcher (56), Clinger (101), Angry Trapper (175), Fungi Bulb (259)
/// and Giant Fungi Bulb (260) each draw their own `NPC_<id>` art. Keyed
/// by the vanilla net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
pub(crate) const MANEATER_SHEETS: &[u32] = &[
    43,  // the Man Eater
    56,  // the Snatcher
    101, // the Clinger
    175, // the Angry Trapper
    259, // the Fungi Bulb
    260, // the Giant Fungi Bulb
];

/// The aiStyle-9 spit/flare family's sheets (W4-d23): Vile Spit (112),
/// Vile Spit EoW (666) and Solar Flare (516) each draw their own
/// `NPC_<id>` art. Keyed by the vanilla net id ([`NpcKind::cs_id`]) in
/// [`NpcAssets::npc_sheet`].
pub(crate) const SPIT_FLARE_SHEETS: &[u32] = &[
    112, // the Vile Spit
    666, // the Vile Spit (Eater of Worlds)
    516, // the Solar Flare
];

/// The aiStyle-14 flyer family's sheets (W4-d23): the thirteen wired
/// kinds + the Vampire transform target each draw their own `NPC_<id>`
/// art. Keyed by the vanilla net id ([`NpcKind::cs_id`]) in
/// [`NpcAssets::npc_sheet`].
pub(crate) const FLYER14_SHEETS: &[u32] = &[
    48, 62, 93, 121, 137, 150, 151, 152, 156, 158, 159, 226, 634, 660,
];
/// W4-f18 first-20 port — the critters' own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// [`NpcAssets::npc_sheets`] exactly like `SMALL_KIND_SHEETS`. Batch 1:
/// the Firefly (355), the Butterfly (356), the Worm (357), the Lightning
/// Bug (358) and the Snail (359).
pub(crate) const CRITTER_SHEETS: &[u32] = &[
    355, 356, 357, 358, 359, // batch 1
    360, 361, 362, 363, 364, // batch 2 (the Duck2 363 draws its own sheet)
    365, 366, 367, 374, 375, // batch 3 (the folded 365/375 draw their own)
    377, 378, 379, 380, 430, // batch 4 (the folded 380 draws its own)
];
/// `NPC.SetFrameSize`'s frame height: `TextureAssets.Npc[type].Height() /
/// Main.npcFrameCount[type]` in INTEGER division (`NPC.cs:67525-67533`), so a
/// sheet whose height is not a multiple of its row count loses the leftover
/// pixels at the bottom instead of bleeding them into the last frame.
fn vanilla_row_h(tex: &BgTex, rows: u32) -> f32 {
    (tex.h as i32 / rows.max(1) as i32) as f32
}
/// W4-g8 lane 1 batch 1 — the d22-d33 machines' kinds' own sheets
/// (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `SMALL_KIND_SHEETS`.
pub(crate) const KIND_WIRE_1_SHEETS: &[u32] = &[
    61, // the Vulture
    63, // the Blue Jellyfish
    64, // the Pink Jellyfish
    69, // the Antlion
    70, // the Spike Ball
    75, // the Pixie
    82, // the Wraith
    83, // the Cursed Hammer
    84, // the Enchanted Sword
    85, // the Mimic
];

/// W4-g8 lane 1 batch 2 — the d22-d33 machines' kinds' own sheets
/// (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `KIND_WIRE_1_SHEETS`.
pub(crate) const KIND_WIRE_2_SHEETS: &[u32] = &[
    103, // the Green Jellyfish
    122, // the Gastropod
    164, // the Wall Creeper (walk form)
    165, // the Wall Creeper (wall form)
    169, // the Ice Elemental
    174, // the Herpling
    177, // the Derpling
    179, // the Crimson Axe
    182, // the Floaty Gross
    195, // the Lost Girl
    196, // the Nymph
];

/// W4-g8 lane 1 batch 3 — the CursedSkull + the aiStyle-14 bat/flyer
/// family's own sheets (`TextureAssets.Npc[type]`), keyed by the vanilla
/// net id in `NpcAssets::npc_sheets` exactly like `KIND_WIRE_2_SHEETS`.
pub(crate) const KIND_WIRE_3_SHEETS: &[u32] = &[
    34,  // the Cursed Skull
    62,  // the Demon
    93,  // the Giant Bat
    121, // the Slimer
    137, // the Illuminant Bat
    150, // the Ice Bat
    151, // the Lava Bat
    152, // the Giant Flying Fox
    156, // the Red Devil
    158, // the Vampire Bat
    159, // the Vampire (the Transform target, aiStyle 3)
    226, // the Flying Snake
    634, // the Spore Bat
    660, // the Queen Slime minion
];
/// W4-d125 sheets phase: the Empress of Light's + the Prismatic Lacewing's
/// own sheets, keyed by the vanilla net id in [`NpcAssets::npc_sheet`] like
/// the families. REAL .xnb dims: NPC_636 166x352 (2 rows of 176), NPC_661
/// 24x72 (3 rows of 24) — measured + packed by `tools/_d125_sheets_measure.js`
/// (skyline 8116 px main / 8117 px boot-font on this branch's base, 76/75 px
/// under the strict-GPU bound; the sibling-union reconciliation is the
/// atlas-repack wave's, research/113).
pub(crate) const D125_SHEETS: &[u32] = &[636, 661];

/// W4-g8 lane 1 batch 4 — the last three ≤230 d22-d33 machine members'
/// own sheets (`TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `KIND_WIRE_3_SHEETS`.
pub(crate) const KIND_WIRE_4_SHEETS: &[u32] = &[
    221, // the Squid
    48,  // the Harpy
    156, // the Red Devil
];

/// W4-g8 machine round 3 — the Vampire 159's own sheet (the VampireBat
/// 158's Transform target), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `KIND_WIRE_4_SHEETS`.
pub(crate) const VAMPIRE_SHEET: &[u32] = &[159];
/// W4-d9 wiring (the d40 dragon rows): the Phantasm Dragon's chain + the
/// 521 squidhead draw their own sheets (`TextureAssets.Npc[type]`), keyed
/// by the vanilla net id in [`NpcAssets::npc_sheet`] like the families.
pub(crate) const CULTIST_DRAGON_SHEETS: &[u32] = &[
    454, // the Phantasm Dragon head
    455, 456, 457, 458, // the four body segments
    459, // the tail
    521, // the Ancient Vision (the squidhead)
];
/// W4-d41 — the cavern crawdads'/shellies' own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `WAVE_A_SHEETS`. The 2-variants
/// draw their OWN NPC_495/NPC_497 art (the bestiary credit folds onto the
/// 1-variant, the draw sheet does not — `texture_net_id`).
pub(crate) const CAVERN_SHEETS: &[u32] = &[
    494, 495, 496, 497,
    // W4-d41 — the nine salamander colours (498-506).
    498, 499, 500, 501, 502, 503, 504, 505, 506,
];
/// W4-d41 — the Tomb Crawler chain's + the solar fragments' own sheets
/// (the vanilla's `TextureAssets.Npc[type]`), keyed by the vanilla net id
/// in `NpcAssets::npc_sheets` exactly like `DESERT_SHEETS`.
pub(crate) const TOMB_SOLAR_SHEETS: &[u32] = &[513, 514, 515, 516, 519];

/// W4-d41 — the ancient orbs' + the desert ghouls' own sheets (the
/// vanilla's `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `TOMB_SOLAR_SHEETS`.
pub(crate) const ANCIENT_GHOUL_SHEETS: &[u32] = &[522, 523, 524, 525, 526];

/// W4-d41 — the hallowed ghoul's + the lamias' + the sand poachers' own
/// sheets (the vanilla's `TextureAssets.Npc[type]`), keyed by the vanilla
/// net id in `NpcAssets::npc_sheets` exactly like `ANCIENT_GHOUL_SHEETS`.
pub(crate) const LAMIA_SCORPION_SHEETS: &[u32] = &[527, 528, 529, 530, 531];

/// W4-d41 — the basilisk's + the tortured soul's + the slimes' + the
/// bride's own sheets (the vanilla's `TextureAssets.Npc[type]`), keyed by
/// the vanilla net id in `NpcAssets::npc_sheets` exactly like
/// `LAMIA_SCORPION_SHEETS`.
pub(crate) const BASILISK_SOUL_SHEETS: &[u32] = &[532, 534, 535, 536, 537];

/// W4-d41 — the critters' + the tumbler's own sheets (the vanilla's
/// `TextureAssets.Npc[type]`), keyed by the vanilla net id in
/// `NpcAssets::npc_sheets` exactly like `BASILISK_SOUL_SHEETS`.
pub(crate) const CRITTER_TUMBLER_SHEETS: &[u32] = &[538, 539, 540, 546];
/// W4-e26 — the luck critter sheets (E8 keep-one): one sheet per kind,
/// exactly as the vanilla's `TextureAssets.Npc[type]` — the Frog (361),
/// the Ladybug (604) and the Gold Ladybug (605) each draw their own
/// `NPC_<id>` art. Keyed by the vanilla net id ([`NpcKind::cs_id`]) in
/// [`NpcAssets::npc_sheet`]. The Duck (362) sheet dropped to c10 (the
/// waterfowl owner packs it; research/108 SEAL S1).
pub(crate) const LUCK_CRITTER_SHEETS: &[u32] = &[361, 604, 605];

/// W4-g10 lane 3 — the town pets' sheets: one sheet per kind exactly as the
/// vanilla's `TextureAssets.Npc[type]` — the cat (637), the dog (638), the
/// bunny (656) and the eight town slimes (670/678-684). Keyed by the vanilla
/// net id ([`NpcKind::cs_id`]) in [`NpcAssets::npc_sheet`].
pub(crate) const TOWN_PET_SHEETS: &[u32] = &[
    637, // the town cat
    638, // the town dog
    656, // the town bunny
    670, // Nerdy Slime
    678, // Cool Slime
    679, // Elder Slime
    680, // Clumsy Slime
    681, // Diva Slime
    682, // Surly Slime
    683, // Mystic Slime
    684, // Squire Slime (the copper slime, W4-g10 batch 2)
    676, // the Shimmer Slime (doc-sweep lane 36)
];
/// W4-d43 — the 631-696 kinds' own sheets (`TextureAssets.Npc[type]`), keyed by
/// the vanilla net id in `NpcAssets::npc_sheets` (the SMALL_KIND_SHEETS shape).
pub(crate) const W4_D43_SHEETS: &[u32] = &[
    631, 632, 634, 635, 636, 637, 638, 639, 640, 641, 642, 643, 644, 645,
    646, 647, 648, 649, 650, 651, 652, 653, 654, 655, 656, 657, 658, 659,
    660, 661, 662, 664, 665, 666, 667, 669, 670, 671, 672, 673, 674, 675,
    676, 677, 678, 679, 680, 681, 682, 683, 684, 685, 686, 687, 688, 689,
    690, 691, 692, 693, 694, 695, 696,
];

/// W4-d36 — the census kinds' own sheets (`TextureAssets.Npc[type]`),
/// keyed by the vanilla net id in `NpcAssets::npc_sheets`. The physical
/// atlas packing is the repack wave's (research/108 §5: the union
/// overflows 8192); the draw arms reference the sheets, absent ones
/// render nothing. Batch 0: 141/148/149/153/154; hover batch:
/// 173/176/205; E4: 155; E4b: 162; E4 batch 2: 163/166/167 (163 is the
/// DRAW sheet — the bestiary credit folds onto 238, `texture_net_id`);
/// E4 batch 3: 168/170/171/180/181; E4 batch 4: 185/197/198/199;
/// E4 batch 5 (the SEAL): 201/202/203/204/206.
pub(crate) const D36_SHEETS: &[u32] = &[141, 148, 149, 153, 154, 155, 162, 173, 176, 205, 163, 166, 167, 168, 170, 171, 180, 181, 185, 197, 198, 199, 201, 202, 203, 204, 206];
/// AUDIT 4 c3807 — the retail `Images/NPC_<id>` sheets that were still
/// unpacked: 440 CultistBossClone, 449-452 BoneThrowingSkeleton..4, 476
/// BigMimicJungle, 88-92 the Wyvern segments, 579/591/593/622/623 the folded
/// draw sheets, plus the vanilla placeholder slots 76/146/547 (NPCID
/// None2/None3/DD2AttackerTest), and (audit 4 c19911/c19912) the d35 gaps
/// 86 Unicorn, 104 Werewolf, 109 Clown, 110 SkeletonArcher, 120 ChaosElemental
/// and 140 PossessedArmor, plus the d120 chatter town kinds' draw sheets
/// (241-244 -> 142 SantaClaus, 178 Steampunker, 209 Cyborg; 160 Truffle rides
/// D36_SHEETS) — all already in `STATIC_SHEET_NAMES` (bestiary rows) but
/// never chained into `npc_sheets`. The multi-page atlas packs them all
/// (assets.rs's STATIC_SHEET_NAMES); the C# loads every Images/NPC_<id>
/// (`AssetInitializer.cs:430-433`).
pub(crate) const AUDIT4_NPC_SHEETS: &[u32] = &[
    76, 86, 87, 88, 89, 90, 91, 92, 104, 109, 110, 120, 140, 142, 146, 178, 209, 440,
    449, 450, 451, 452, 476, 547, 579, 591, 593, 622, 623,
];
/// The Pumpkin Moon family's draw (`S1-F-13b`): the sheet's real row
/// (`NPC.SetFrameSize`'s integer-division height over `Main.npcFrameCount[type]`
/// — the kind's own count) at the generic anchor (`Main.cs:26088-26089`) — the
/// shape the martian walker draw carries, one row per kind so no kind reads a
/// neighbour's strip.
fn pumpkin_moon_draw<'a>(
    tex: Option<&'a BgTex>,
    rows: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(0.0, |t| vanilla_row_h(t, rows));
    let fw = tex.map_or(0.0, |t| t.w);
    // `(float)(width / 2)` (`Main.cs:25179`): integer division.
    let half_w = (w as i32 / 2) as f32;
    (
        tex,
        fh,
        [fw, fh],
        [n.x + half_w - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The Moon Lord hand's / free eye's body draw: `DrawNPCDirect` puts the frame
/// at the NPC's CENTRE with a fixed origin (`Main.cs:25331-25412`,
/// `:25519-25606`) instead of the frame-centre origin the generic path uses.
/// The hand mirrors its origin on the left side (`ai[2] != 0`):
/// `origin.X = sheet.Width - origin.X`.
fn ml_origin_draw<'a>(
    tex: Option<&'a BgTex>,
    rows: u32,
    n: &Npc,
    _w: f32,
    _h: f32,
    origin: [f32; 2],
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(40.0, |t| t.h / rows as f32);
    let fw = tex.map_or(40.0, |t| t.w);
    let (cx, cy) = n.center();
    let ox = if n.kind == NpcKind::MoonLordHand && n.ai[2] != 0.0 {
        fw - origin[0]
    } else {
        origin[0]
    };
    (tex, fh, [fw, fh], [cx - ox, cy - origin[1]])
}

/// The Moon Lord's extra parts — the core's two torso halves + inner plate and
/// the hand's base plate (`Main.cs:25326-25328`, `:25379-25384`). The C# draws
/// each at the NPC's Centre from a fixed origin; the second torso half is
/// mirrored (`SpriteEffects.FlipHorizontally`).
///
/// The arm chains (`Extra[14]`/`Extra[15]`), the carried eyes and the head
/// extras ride [`ml_extra_quads`]/[`ml_head_connector_quads`] (I7-12).
fn ml_extra_parts(
    n: &Npc,
    torso: Option<BgTex>,
    plate: Option<BgTex>,
    base: Option<BgTex>,
) -> Vec<(BgTex, [f32; 2], [f32; 2], bool)> {
    let (cx, cy) = n.center();
    let mut out = Vec::new();
    match n.kind {
        NpcKind::MoonLordCore => {
            if let Some(t) = torso {
                let (w, h) = (t.w, t.h);
                // `origin14 = (width, 278)`, `origin15 = (0, 278)` on the same
                // sheet; the second draw is horizontally flipped.
                out.push((t, [cx - w, cy - 278.0], [w, h], false));
                out.push((t, [cx, cy - 278.0], [w, h], true));
            }
            if let Some(t) = plate {
                out.push((t, [cx - 112.0, cy - 101.0], [t.w, t.h], false));
            }
        }
        NpcKind::MoonLordHand => {
            // `Main.cs:25372-25385`: the death state (`ai[0] == -2`) draws
            // the `Extra[26]` ring instead of the base plate — the plate is
            // only in the `else` arm. The ring itself is emitted by the
            // draw-tail block, which owns the Extra[26] sheet.
            if n.ai[0] != -2.0 {
                if let Some(t) = base {
                    let ox = if n.ai[2] != 0.0 { t.w - 26.0 } else { 26.0 };
                    out.push((t, [cx - ox, cy - 42.0], [t.w, t.h], n.sprite_dir > 0));
                }
            }
        }
        _ => {}
    }
    out
}

/// One XNA `SpriteBatch.Draw` with an arbitrary pivot/origin (I7-10/11/12):
/// `pos` is the draw position, `origin` the source-pixel pivot, `size` the
/// source size and `rot` the rotation about the pivot. `flip` mirrors the
/// source horizontally (XNA `SpriteEffects.FlipHorizontally`).
#[derive(Debug, Clone, Copy)]
struct ExtraQuad {
    pos: [f32; 2],
    origin: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    rot: f32,
    flip: bool,
}

/// Rotate a point about `pivot` (XNA `Vector2.RotatedBy(angle, origin)`).
fn rotate_about(point: [f32; 2], pivot: [f32; 2], rot: f32) -> [f32; 2] {
    let (s, c) = rot.sin_cos();
    let (dx, dy) = (point[0] - pivot[0], point[1] - pivot[1]);
    [
        pivot[0] + dx * c - dy * s,
        pivot[1] + dx * s + dy * c,
    ]
}

/// `Utils.Vector2FromElipse` (`Utils.cs:980-996`): normalise the angle
/// vector, divide it by the normalised ellipse radii, re-normalise and
/// scale by `elipseSizes / 2`.
fn vector2_from_elipse(angle: [f32; 2], sizes: [f32; 2]) -> [f32; 2] {
    if (sizes[0] == 0.0 && sizes[1] == 0.0) || (angle[0] == 0.0 && angle[1] == 0.0) {
        return [0.0, 0.0];
    }
    let al = (angle[0] * angle[0] + angle[1] * angle[1]).sqrt();
    if al == 0.0 {
        return [0.0, 0.0];
    }
    let (mut ax, mut ay) = (angle[0] / al, angle[1] / al);
    let sl = (sizes[0] * sizes[0] + sizes[1] * sizes[1]).sqrt();
    if sl != 0.0 {
        let (nx, ny) = (sizes[0] / sl, sizes[1] / sl);
        if nx != 0.0 {
            ax /= nx;
        }
        if ny != 0.0 {
            ay /= ny;
        }
    }
    let l = (ax * ax + ay * ay).sqrt();
    if l == 0.0 {
        return [0.0, 0.0];
    }
    [ax / l * sizes[0] / 2.0, ay / l * sizes[1] / 2.0]
}

/// One row of a vertical strip (the `Extra[25]/[26]/[29]` connector sheets).
fn strip_row_uv(tex: &BgTex, rows: u32, row: u32) -> [f32; 4] {
    let row = row.min(rows.saturating_sub(1)) as f32;
    let dv = (tex.uv[3] - tex.uv[1]) / rows as f32;
    [
        tex.uv[0],
        tex.uv[1] + dv * row,
        tex.uv[2],
        tex.uv[1] + dv * (row + 1.0),
    ]
}

/// I7-12 — the Moon Lord arm chains and the head's face / eye
/// (`Main.cs:25267-25412`, `:25422-25453`). These are the extras drawn
/// AHEAD of the body quad; the hand's carried eye is [`ml_hand_eye_quad`]
/// (between the base plate and the body) and the head's rotating connectors
/// are the separate [`ml_head_connector_quads`] pass (after the body,
/// `:25452-25453`).
///
/// Note on the research verdict: `Extra[14]` is the CORE's arm chain
/// (`type == 398`, `:25311`), `Extra[15]` the HAND's (`:25371`) and
/// `Extra[25]/[26]/[29]` are the HEAD's (`:25422-25453`), not one block.
fn ml_extra_quads(
    n: &Npc,
    npcs: &[Npc],
    core_arm: Option<&BgTex>,
    hand_arm: Option<&BgTex>,
    head_face: Option<&BgTex>,
    eye: Option<&BgTex>,
    connector26: Option<&BgTex>,
) -> Vec<ExtraQuad> {
    let mut out = Vec::new();
    match n.kind {
        NpcKind::MoonLordCore => {
            // `:25298-25311` — two arms from `center + (220, -60)·side` to
            // the matching hand's `Center + (0, 76)`.
            let Some(arm) = core_arm else { return out };
            let (ccx, ccy) = n.center();
            for side in 0..2i32 {
                let dir = if side == 0 { -1.0 } else { 1.0 };
                let Some(hand) = npcs.iter().find(|c| {
                    c.kind == NpcKind::MoonLordHand
                        && c.ai[2] == side as f32
                        && c.carrier_uid == n.uid
                }) else {
                    continue;
                };
                let start = [ccx + 220.0 * dir, ccy - 60.0];
                let (hcx, hcy) = hand.center();
                let v = [(hcx - start[0]) * 0.5, (hcy + 76.0 - start[1]) * 0.5];
                let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
                // `Main.cs:25304`: `(float)Math.Acos(vector32.Length() / 340f)`
                // with NO clamp — |v| > 340 gives NaN rotation (XNA draws nothing).
                let num139 = (len / 340.0).acos() * -dir;
                let origin = if side == 1 {
                    [arm.w - 76.0, 66.0]
                } else {
                    [76.0, 66.0]
                };
                out.push(ExtraQuad {
                    pos: start,
                    origin,
                    size: [arm.w, arm.h],
                    uv: arm.uv,
                    rot: v[1].atan2(v[0]) - num139 - std::f32::consts::FRAC_PI_2,
                    flip: side == 1,
                });
            }
        }
        NpcKind::MoonLordHand => {
            // `:25361-25371` — the hand's arm from its `Center + (0, 76)`
            // toward the core.
            if let Some(arm) = hand_arm {
                if let Some(core) = npcs
                    .iter()
                    .find(|c| c.kind == NpcKind::MoonLordCore && c.uid == n.carrier_uid)
                {
                    let flag0 = n.ai[2] == 0.0;
                    let dir = if flag0 { -1.0 } else { 1.0 };
                    let (core_x, core_y) = core.center();
                    let start = [core_x + 220.0 * dir, core_y - 60.0];
                    let (hx, hy) = n.center();
                    let pos = [hx, hy + 76.0];
                    let v = [(start[0] - pos[0]) * 0.5, (start[1] - pos[1]) * 0.5];
                    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
                    // `Main.cs:25370`: `Math.Acos(v.Length() / 340f)` unclamped (NaN
                    // outside [-1, 1], matching C#).
                    let num142 = (len / 340.0).acos() * -dir;
                    let origin = if flag0 {
                        [60.0, 30.0]
                    } else {
                        [arm.w - 60.0, 30.0]
                    };
                    out.push(ExtraQuad {
                        pos,
                        origin,
                        size: [arm.w, arm.h],
                        uv: arm.uv,
                        rot: v[1].atan2(v[0]) + num142 - std::f32::consts::FRAC_PI_2,
                        flip: n.sprite_dir > 0,
                    });
                }
            }
        }
        NpcKind::MoonLordHead => {
            if n.ai[0] < 0.0 {
                // `:25433-25443` — the death-state ring (`Extra[26]`, the
                // 4-row strip at `ai[2] / 8`).
                if let Some(t) = connector26 {
                    let row = (n.ai[2] / 8.0).max(0.0) as u32;
                    let h = t.h / 4.0;
                    let (cx, cy) = n.center();
                    out.push(ExtraQuad {
                        pos: [cx, cy],
                        origin: [19.0 + 4.0, 34.0 + 4.0],
                        size: [t.w, h],
                        uv: strip_row_uv(t, 4, row),
                        rot: n.rotation,
                        flip: n.sprite_dir > 0,
                    });
                }
            } else {
                // `:25447-25449` — the face overlay and the eye ellipse.
                if let Some(t) = head_face {
                    let (cx, cy) = n.center();
                    out.push(ExtraQuad {
                        pos: [cx, cy],
                        origin: [19.0, 34.0],
                        size: [t.w, t.h],
                        uv: t.uv,
                        rot: n.rotation,
                        flip: n.sprite_dir > 0,
                    });
                }
                if let Some(t) = eye {
                    let a = n.moon_local[0];
                    let el = vector2_from_elipse(
                        [a.cos(), a.sin()],
                        [27.0 * n.moon_local[1], 59.0 * n.moon_local[1]],
                    );
                    let (cx, cy) = n.center();
                    out.push(ExtraQuad {
                        pos: [cx + el[0], cy + el[1]],
                        origin: [t.w * 0.5, t.h * 0.5],
                        size: [t.w, t.h],
                        uv: t.uv,
                        rot: n.rotation,
                        flip: false,
                    });
                }
            }
        }
        _ => {}
    }
    out
}

/// The Moon Lord hand's carried eye (`Main.cs:25382-25383`). Emitted by the
/// call site AFTER the hand's base plate and BEFORE the body, so the plate
/// never covers the iris (C# draws base `:25381` then eye `:25383`). Returns
/// `None` in the `ai[0] == -2` death state (which draws `Extra[26]` instead).
fn ml_hand_eye_quad(n: &Npc, eye: Option<&BgTex>) -> Option<ExtraQuad> {
    if n.kind != NpcKind::MoonLordHand || n.ai[0] == -2.0 {
        return None;
    }
    let t = eye?;
    let a = n.moon_local[0];
    let el = vector2_from_elipse(
        [a.cos(), a.sin()],
        [30.0 * n.moon_local[1], 66.0 * n.moon_local[1]],
    );
    let dir = if n.ai[2] == 0.0 { -1.0 } else { 1.0 };
    let (hx, hy) = n.center();
    Some(ExtraQuad {
        pos: [hx + el[0] - dir, hy + el[1] + 3.0],
        origin: [t.w * 0.5, t.h * 0.5],
        size: [t.w, t.h],
        uv: t.uv,
        rot: 0.0,
        flip: false,
    })
}

/// I7-12 — the Moon Lord head's rotating connectors (`Main.cs:25452-25453`):
/// `Extra[29]` (4 rows at `localAI[3] / 5`) at `Center + (0, 4)` rotated by
/// the head's rotation, then `Extra[25]` (3 rows at `localAI[2] / 7`) at
/// `Center + (0, 214)`. Positions stay raw world here; the caller floors
/// `Center - screenPos + offset` in pre-zoom screen space (C# `Floor()`).
fn ml_head_connector_quads(
    n: &Npc,
    connector25: Option<&BgTex>,
    connector29: Option<&BgTex>,
) -> Vec<ExtraQuad> {
    let mut out = Vec::new();
    if n.kind != NpcKind::MoonLordHead {
        return out;
    }
    let (cx, cy) = n.center();
    if let Some(t) = connector29 {
        let row = (n.moon_local[3] / 5.0).max(0.0) as u32;
        let h = t.h / 4.0;
        let off = rotate_about([cx, cy + 4.0], [cx, cy], n.rotation);
        out.push(ExtraQuad {
            pos: off,
            origin: [t.w * 0.5, h * 0.5],
            size: [t.w, h],
            uv: strip_row_uv(t, 4, row),
            rot: n.rotation,
            flip: n.sprite_dir > 0,
        });
    }
    if let Some(t) = connector25 {
        let row = (n.moon_local[2] / 7.0).max(0.0) as u32;
        let h = t.h / 3.0;
        let off = rotate_about([cx, cy + 214.0], [cx, cy], n.rotation);
        out.push(ExtraQuad {
            pos: off,
            origin: [t.w * 0.5, h * 0.5],
            size: [t.w, h],
            uv: strip_row_uv(t, 3, row),
            rot: n.rotation,
            flip: n.sprite_dir > 0,
        });
    }
    out
}

/// I7-10 — the King Slime's trapped ninja (`Main.cs:23380-23400`): the
/// `Ninja` sheet at the boss's Centre with the velocity sway
/// (`zero.Y -= vy`, `zero.X -= vx·2`, the per-frame Y nudges) and
/// `rotation = vx·0.05`.
fn king_slime_ninja_quad(n: &Npc, tex: &BgTex) -> ExtraQuad {
    let (w, h) = n.size();
    let mut zero = [0.0 - n.vx * 2.0, 0.0 - n.vy];
    match n.frame() {
        1 => zero[1] += 2.0,
        3 => zero[1] -= 2.0,
        4 => zero[1] -= 6.0,
        _ => {}
    }
    ExtraQuad {
        pos: [n.x + w * 0.5 + zero[0], n.y + h * 0.5 + zero[1]],
        origin: [tex.w * 0.5, tex.h * 0.5],
        size: [tex.w, tex.h],
        uv: tex.uv,
        rot: n.vx * 0.05,
        flip: false,
    }
}

/// I7-11 — the ≤50 %-life wing pass (`DrawNPCDirect_QueenSlimeWings`,
/// `Main.cs:22904-22934`, call `:24114`): two `Extra[185]` rows of the `localAI[3] / 6`
/// frame at `0.8` scale, mirrored, with the velocity pitch and the 2-px
/// right-hand X nudge.
fn queen_slime_wing_quads(n: &Npc, tex: &BgTex) -> Vec<ExtraQuad> {
    let row = (n.local_ai[3] / 6.0).max(0.0) as u32;
    let h = tex.h / 4.0;
    let (cx, cy) = n.center();
    let bottom = [n.x + n.size().0 * 0.5, n.y + n.size().1];
    let pitch = n.vy.clamp(-6.0, 6.0) * -0.1;
    let mut out = Vec::new();
    for i in 0..2 {
        let (ox, nudge, flip, extra) = if i == 0 {
            (1.0, 0.0, false, -pitch)
        } else {
            (0.0, 2.0, true, pitch)
        };
        let mut pos = [cx + nudge, cy];
        if n.rotation != 0.0 {
            pos = rotate_about(pos, bottom, n.rotation);
        }
        out.push(ExtraQuad {
            pos,
            // `push_centered` takes the ALREADY-SCALED pivot; XNA multiplies
            // the source-pixel origin by the 0.8 draw scale itself.
            origin: [tex.w * ox * 0.8, h * 0.5 * 0.8],
            size: [tex.w * 0.8, h * 0.8],
            uv: strip_row_uv(tex, 4, row),
            rot: n.rotation + extra,
            flip,
        });
    }
    out
}

/// The Moon Lord head's own draw (`Main.cs:25413-25518`): `NPC_396` is a
/// 573x804 sheet of 3x3 cells (191x268 each) drawn at `scale = 2` from the
/// origin `(191, 130) / 2` with the cell `Frame(3, 3, frame.Y / 3,
/// frame.Y % 3)` — the column is `frame.Y / 3` and the row `frame.Y % 3`
/// (`Main.npcFrameCount[396]` = 1 is only the dead generic path's divisor).
fn moon_lord_head_draw<'a>(
    tex: Option<&'a BgTex>,
    n: &Npc,
    _w: f32,
    _h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let Some(t) = tex else {
        return (None, 268.0, [382.0, 536.0], [n.x, n.y]);
    };
    let (cell_w, cell_h) = (t.w / 3.0, t.h / 3.0);
    // `origin19` is the CELL's pixel origin `(191, 130) / 2` scaled by the
    // draw's `2f`.
    let (cx, cy) = n.center();
    (
        Some(t),
        cell_h,
        [cell_w * 2.0, cell_h * 2.0],
        [cx - 191.0, cy - 130.0],
    )
}

/// The Moon Lord head's 3x3 grid cell (`Main.cs:25451`'s
/// `value40.Frame(3, 3, frame.Y / 3, frame.Y % 3)`): the column is
/// `frame.Y / 3`, the row `frame.Y % 3`.
fn moon_lord_head_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 3.0, span.1 / 3.0);
    let (col, row) = ((cell / 3) as f32, (cell % 3) as f32);
    [
        tex.uv[0] + du * col,
        tex.uv[1] + dv * row,
        tex.uv[0] + du * (col + 1.0),
        tex.uv[1] + dv * (row + 1.0),
    ]
}

/// The `NPC.scale`-driven draws (the stardust cells' ramp, `AI()`'s aiStyle-95
/// arm `NPC.cs:39393`): the vanilla multiplies the sprite by `npc.scale` about
/// its `origin = frame size / 2` (`Main.cs:23124`'s `scale` argument), so the
/// quad grows symmetrically about the frame's centre.
fn scaled_anchor<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    // R-21: `NPC.scale` is applied once for every NPC at the shared final
    // draw, so this is now the generic anchor (the old duplicate scale is
    // gone). Kept as the named seam the call sites document.
    generic_anchor(tex, count, n, w, h)
}

fn generic_anchor<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    // `NPC.SetFrameSize` (`NPC.cs:67525-67533`) slices the frame with INTEGER
    // division (`TextureAssets.Npc[type].Height() / Main.npcFrameCount[type]`);
    // only the DRAW position uses the float `Height() * scale / frameCount`
    // (`Main.cs:26088`). The float here sampled the wrong rows of a sheet whose
    // height is not a multiple of its row count (NPC_677: 110/4 = 27.5 vs the
    // vanilla 27) — `vanilla_row_h` carries the integer height.
    let fh = tex.map_or(40.0, |t| vanilla_row_h(t, count));
    let fw = tex.map_or(18.0, |t| t.w);
    // `(float)(rCurrentNPC.width / 2)` (`Main.cs:25179`): INTEGER division in
    // C#, so an odd width floors (w = 45 -> 22, not 22.5).
    let half_w = (w as i32 / 2) as f32;
    (
        tex,
        fh,
        [fw, fh],
        [n.x + half_w - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The `Top`-anchored dedicated arms (`origin = (fw/2, 0)`): the whole frame
/// sits at the NPC's top, not the box centre (`Main.cs:24365-24373`).
fn top_anchor<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(40.0, |t| t.h / count as f32);
    let fw = tex.map_or(18.0, |t| t.w);
    (tex, fh, [fw, fh], [n.x + w * 0.5 - fw * 0.5, n.y])
}

/// The boss draws (the Eye of Cthulhu and the Twins — the `case 4/125/126`
/// family): the sheet's real rows at the generic anchor with the C#'s
/// `halfSize` override applied as the delta it produces.
fn boss_draw<'a>(
    tex: Option<&'a BgTex>,
    count: u32,
    n: &Npc,
    w: f32,
    h: f32,
) -> (Option<&'a BgTex>, f32, [f32; 2], [f32; 2]) {
    let fh = tex.map_or(166.0, |t| vanilla_row_h(t, count));
    let fw = tex.map_or(110.0, |t| t.w);
    // `(float)(rCurrentNPC.width / 2)` (`Main.cs:25179`): integer division.
    let half_w = (w as i32 / 2) as f32;
    // The C#'s anchor lands the frame's centre at `box_bottom + 4`; the
    // `halfSize` override and the `num47` nudge are applied once for every
    // generic-anchored kind after the match (see `draw_npcs`).
    (
        tex,
        fh,
        [fw, fh],
        [n.x + half_w - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
    )
}

/// The kinds whose draw rides the generic anchor (`Main.cs:25505-25512`)
/// and therefore takes the C#'s collapsed top shift (`generic_anchor_shift_y`).
/// The dedicated `DrawNPCDirect` arms — the towers' Centre anchor
/// (`Main.cs:24159`, the DD2 lane portal rides `tower_draw` too), the
/// saucers' block (`:24586`) and the Deerclops' Bottom anchor (`:26338`) —
/// the Moon Lord's origin/cell draws (`:25413-25518`, `:25331-25412`,
/// `:25519-25606`) and the corner-parked raw-tuple arms compute (or park)
/// their own positions and are excluded: their quads are not the centred
/// base the shift completes, and their C# draws were not part of the
/// audited claims.
fn uses_generic_anchor(kind: NpcKind) -> bool {
    !matches!(
        kind,
        NpcKind::StardustTower
            | NpcKind::NebulaTower
            | NpcKind::SolarTower
            | NpcKind::VortexTower
            | NpcKind::DD2LanePortal
            | NpcKind::MartianSaucer
            | NpcKind::MartianSaucerTurret
            | NpcKind::MartianSaucerCannon
            | NpcKind::MartianSaucerCore
            | NpcKind::Deerclops
            | NpcKind::QueenSlimeBoss
            | NpcKind::EmpressOfLight
            // F533 c2108 (a16-097) - the port-local HallowBoss alias is the
            // same C# `NPCID.HallowBoss` 636 (`data.rs:8839`): it draws via
            // `draw_empress` and must skip the generic anchor shift too.
            | NpcKind::HallowBoss
            | NpcKind::MoonLordHead
            | NpcKind::MoonLordHand
            | NpcKind::MoonLordFreeEye
            | NpcKind::Slime
            | NpcKind::FlyingDutchman
            | NpcKind::AncientCultist
            | NpcKind::DD2DarkMage
            | NpcKind::DD2DarkMageT3
            | NpcKind::DD2Betsy
            | NpcKind::DD2WitherBeast
            | NpcKind::DD2WitherBeastT3
            | NpcKind::DD2WyvernT1
            | NpcKind::DD2WyvernT2
            | NpcKind::DD2WyvernT3
            | NpcKind::DD2KoboldFlyerT2
            | NpcKind::DD2KoboldFlyerT3
            | NpcKind::DD2KoboldWalkerT2
            | NpcKind::DD2KoboldWalkerT3
            | NpcKind::DD2OgreT2
            | NpcKind::DD2OgreT3
            // `Main.cs:25329` — the Moon Lord core's body draws at the NPC's
            // `Center` with `origin = frame.Size() / 2` (the plate and torso
            // halves at `:25326-25328` ride `ml_extra_parts`), no `+4` and no
            // `(height - frame_h)/2` term: the kind must keep the frame-centred
            // arm top and skip `generic_anchor_shift_y`.
            | NpcKind::MoonLordCore
            | NpcKind::DD2EterniaCrystal
            // W4-d33 wiring — the windy balloon's dedicated arm
            // (`Main.cs:24343-24364`) anchors at Top with origin
            // (fw/2, 0), NOT the generic bottom anchor.
            | NpcKind::WindyBalloon
            // `Main.cs:24365-24373` — Bound Town Slime Purple (686) draws
            // at `Top` with the top-centre origin.
            | NpcKind::BoundTownSlimePurple
    )
}

/// The Old One's Army support families whose C# draw is the shared
/// `Main.cs:23609-24002` "afterglow" block: it centres the frame on the
/// NPC (`Center - frame * scale / 2` plus the `halfSize * scale` term, which
/// cancels because `halfSize` is the frame centre) and adds only
/// `num46 + num47 + gfxOffY`. It does NOT take the generic bottom anchor's
/// `+4` / `(h - frame_h)/2` shift. The port's DD2 arms already return the
/// frame-centred top-left, so this only gates the nudge terms.
fn uses_dd2_centre(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::DD2GoblinT1
            | NpcKind::DD2GoblinT2
            | NpcKind::DD2GoblinT3
            | NpcKind::DD2JavelinT1
            | NpcKind::DD2JavelinT2
            | NpcKind::DD2JavelinT3
            | NpcKind::DD2GoblinBomberT1
            | NpcKind::DD2GoblinBomberT2
            | NpcKind::DD2GoblinBomberT3
            | NpcKind::DD2SkeletonT1
            | NpcKind::DD2SkeletonT3
            // F459 c2087 (a16-019) — the DD2 Lightning Bug (578) is in the
            // `Main.cs:23609` afterglow list; its `:23645-23649` case sets
            // `num47 = -2f` and the body draws at the Centre anchor
            // (`:23866-23869`), not the generic bottom anchor.
            | NpcKind::DD2LightningBug
            | NpcKind::DD2WyvernT1
            | NpcKind::DD2WyvernT2
            | NpcKind::DD2WyvernT3
            | NpcKind::DD2KoboldFlyerT2
            | NpcKind::DD2KoboldFlyerT3
            | NpcKind::DD2KoboldWalkerT2
            | NpcKind::DD2KoboldWalkerT3
            | NpcKind::DD2WitherBeast
            | NpcKind::DD2WitherBeastT3
            | NpcKind::DD2DrakinT2
            | NpcKind::DD2DrakinT3
            // `Main.cs:23609-24002`'s shared centred block also owns the
            // Creeper (267, the `case 267` arm at `:25466-25474` draws at
            // `Center + nudge`) and the Prismatic Lacewing (661, inside the
            // afterglow group) — both take the same centre anchor, not the
            // generic bottom one. Audit 4 c19917: the port-local 661 alias
            // EmpressButterfly is the same C# type and rides the same arm.
            | NpcKind::Creeper
            | NpcKind::PrismaticLacewing
            | NpcKind::EmpressButterfly
            // `Main.cs:23609`'s shared trail/afterglow block, which draws the
            // body at `Center - frame*scale/2 + halfSize*scale + nudge`
            // (`:23866-23869`) — the frame-centre anchor, NOT the generic
            // bottom `+4`. The port's arms already return the frame-centred
            // top-left for every kind below (generic_anchor /
            // pumpkin_moon_draw / scaled_anchor), so this only drops the
            // `(h - frame_h)/2 + 4` term. Members: Vortex trio 426-428, the
            // Ancient cultist squidhead 521, Ancient Doom 523, the desert
            // elemental 541, the sand sharks 542-545, Tumbleweed 546,
            // Flying Antlion 581, the Dreadnautilus 618, the Goblin Shark
            // 620 and the fairy critters 583-585.
            | NpcKind::VortexHunter
            | NpcKind::VortexAlien
            | NpcKind::VortexHeadcrab
            | NpcKind::AncientCultistSquidhead
            | NpcKind::AncientDoom
            | NpcKind::SandElemental
            | NpcKind::SandShark
            | NpcKind::SandsharkCorrupt
            | NpcKind::SandsharkCrimson
            | NpcKind::SandsharkHallow
            | NpcKind::Tumbleweed
            | NpcKind::FlyingAntlion
            | NpcKind::BloodNautilus
            | NpcKind::GoblinShark
            | NpcKind::FairyCritterPink
            | NpcKind::FairyCritterGreen
            | NpcKind::FairyCritterBlue
            // `Main.cs:24578-24584` (the fishron hazards) and the `case 370/
            // 372/373` arm (`:25007-25010`) draw at the same frame-centre
            // anchor; 510/454/621's chains (`Main.cs:47159`'s 1.5 bar family)
            // ride the DD2 afterglow block's shape too.
            | NpcKind::DukeFishron
            | NpcKind::DetonatingBubble
            | NpcKind::Sharkron
            | NpcKind::Sharkron2
            | NpcKind::CultistDragonHead
            | NpcKind::CultistDragonBody1
            | NpcKind::CultistDragonBody2
            | NpcKind::CultistDragonBody3
            | NpcKind::CultistDragonBody4
            | NpcKind::CultistDragonTail
            | NpcKind::BloodEelHead
            | NpcKind::BloodEelBody
            | NpcKind::BloodEelTail
            // `Main.cs:24799-24831` (`case 402`), `:24840-24844` (`case 519`)
            // and `:24863-24880` (`case 522`) build the same `Center -
            // frame*scale/2 + halfSize*scale` top; the orb draws with origin
            // `value85.Size() / 2f`.
            | NpcKind::StardustWormHead
            | NpcKind::SolarGoop
            | NpcKind::AncientLight
    )
}

/// Snap a sprite's top-left to an integer screen pixel so nearest sampling keeps
/// the same source texels while the camera moves (no crawling pixel grid).
#[inline]
/// The `snap_to_screen` seam the projectile draw path uses (M4-PROJ-4c) —
/// the same world-pixel → screen snapping the entity draws run.
pub fn snap_to_screen_pub(pos: [f32; 2], camera: Vec2, zoom: f32, screen: Vec2) -> [f32; 2] {
    snap_to_screen(pos, camera, zoom, screen)
}

fn snap_to_screen(pos: [f32; 2], camera: Vec2, zoom: f32, screen: Vec2) -> [f32; 2] {
    // The C# player layers cast the screen-space position with `(int)`
    // (`PlayerDrawLayers.cs:2617-2618`, `:4149`), which TRUNCATES toward zero
    // (`(int)10.6f == 10`), not round-to-nearest.
    let sx = (pos[0] - camera.x) * zoom + screen.x * 0.5;
    let sy = (pos[1] - camera.y) * zoom + screen.y * 0.5;
    [
        camera.x + (sx.trunc() - screen.x * 0.5) / zoom,
        camera.y + (sy.trunc() - screen.y * 0.5) / zoom,
    ]
}

/// The held item's atlas quad and frame size — `Player.GetItemDrawFrame`
/// (`Player.cs:42946-42965`): food items are the middle row of a 3-row sheet
/// (`Frame(1, 3, 0, 1)`, no trim), `Main.itemAnimations[type]` items are their
/// live `DrawAnimationVertical` frame (`Height -= 2`), everything else the
/// full `Item_<id>` rect.
fn held_item_quad(
    lookups: &assets::Lookups,
    kind: u16,
    ticks: u32,
) -> Option<([f32; 4], [f32; 2])> {
    // `PlayerDrawLayers.cs:3072-3076`: the Acorn Slingshot swaps the item
    // sheet for `TextureAssets.Extra[285]` and its full frame.
    if kind == 5629 {
        if let Some((uv, w, h)) = lookups.glow_frame_uv("Extra_285") {
            return Some((uv, [w, h]));
        }
    }
    // `Player.cs:42951-42956`: `if (ItemID.Sets.IsFood[type]) return
    // TextureAssets.Item[type].Frame(1, 3, 0, 1);` — row 1 of 3, no trim.
    if crate::sortdata::IS_FOOD.get(kind) {
        if let Some((uv, w, h)) = lookups.item_icon_frame(kind, 1, 3, 0) {
            return Some((uv, [w, h]));
        }
    } else if let Some((frame_y, rows, trim)) = crate::item::item_anim_frame(kind, ticks as i32)
    {
        // `Player.cs:42957-42965`: `Main.itemAnimations[type].GetFrame(...)`
        // (5644's local-player override 0 is already pinned by
        // `item_anim_frame`, the port's scrying-orb state machine unported).
        if let Some((uv, w, h)) = lookups.item_icon_frame(kind, frame_y, rows, trim) {
            return Some((uv, [w, h]));
        }
    }
    if let Some((uv, w, h)) = lookups.item_icon(kind) {
        return Some((uv, [w, h]));
    }
    if registry::has_projectile(kind) {
        return lookups.shuriken_uv().map(|uv| (uv, [16.0, 16.0]));
    }
    if let Some(wall) = registry::place_wall(kind) {
        return lookups.wall_icon_uv(wall).map(|uv| (uv, [16.0, 16.0]));
    }
    registry::place_tile(kind)
        .and_then(|t| lookups.plain_tex(t))
        .map(|f| (f.uv, [16.0, 16.0]))
}

/// The top-left [`push_layers`] hands the renderer: EVERY layer snaps to the
/// whole screen pixel — dyed or not, rotated or not — because the C# player
/// layers cast the screen-space position to `int` unconditionally and pass
/// the rotation as a separate `DrawData` argument
/// (`PlayerDrawLayers.cs:2617-2618`: `new Vector2((int)(...))` +
/// `drawData.shader = drawinfo.skinDyePacked`, `headRotation` alongside).
fn layer_top_left(s: &LayerSprite, camera: Vec2, zoom: f32, screen: Vec2) -> [f32; 2] {
    snap_to_screen(s.pos, camera, zoom, screen)
}

/// Pushes a builder's sprite list. Every sprite snaps its top-left to an
/// integer screen pixel (the entity-snapping invariant; the C# `(int)` cast is
/// unconditional, the rotation rides as a separate argument). Returns the quad
/// count.
pub(crate) fn push_layers(
    r: &mut SpriteRenderer,
    layers: &[LayerSprite],
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    mounted_rotating: bool,
) -> u32 {
    let first = r.world.len();
    let mut quads = 0;
    for s in layers {
        let pos = layer_top_left(s, camera, zoom, screen);
        if s.dye != 0 {
            // `DrawData.shader` ≠ 0 — the layer draws through its dye pass
            // (`PlayerDrawHelper.SetShaderForData`, `PlayerDrawHelper.cs:29-60`)
            // at the same snapped (or rotated) top-left as the plain path.
            r.push_sprite_dye(pos, s.size, s.uv, s.color, s.rotation, s.dye);
        } else if s.rotation != 0.0 {
            r.push_sprite_rot(pos, s.size, s.uv, s.color, s.rotation);
        } else {
            r.push_sprite(pos, s.size, s.uv, s.color);
        }
        quads += 1;
    }
    // `LegacyPlayerRenderer.DrawPlayerFull` (`LegacyPlayerRenderer.cs:264-269`):
    // a mounted player with a non-zero `fullRotation` begins its whole batch
    // with `MountedSamplerState`; tag this player's pushes so `draw_ranges`
    // binds `player_sampler(draw_to_screen, true)` (`AnisotropicClamp` under
    // `!drawToScreen`, `LinearClamp` otherwise) for their runs.
    if mounted_rotating {
        for inst in &mut r.world[first..] {
            inst.blend |= tr_render::sprite::MOUNTED_SAMPLER_TAG;
        }
    }
    quads
}

/// The per-frame analogue of [`push_layers`] for sprites that must NOT live in
/// the retained `world` range. The G6 `WorldFrameKey` keeps `world` across
/// cache hits (`begin_frame_keep_world` does not clear it), so per-frame world
/// content pushed there would accumulate every frame; the `fx` range is
/// cleared by `begin_frame` and drawn after `world` (`sprite.rs:1967-1997`).
/// The screen-space top-left matches [`push_layers`] exactly: every sprite
/// snaps to the whole screen pixel (the C# `(int)` cast is unconditional).
///
/// The display-doll/hat-rack layers carry their `UpdateDyes` shader ids in
/// `s.dye`, so the `fx` range needs the dye-capable push as well.
pub(crate) fn push_layers_fx(
    r: &mut SpriteRenderer,
    layers: &[LayerSprite],
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let mut quads = 0;
    for s in layers {
        let sx = (s.pos[0] - camera.x) * zoom + screen.x * 0.5;
        let sy = (s.pos[1] - camera.y) * zoom + screen.y * 0.5;
        // C# `(int)` cast = truncation toward zero (`PlayerDrawLayers.cs:2617`),
        // unconditional (the rotation is a separate Draw argument).
        let pos = [sx.trunc(), sy.trunc()];
        let size = [s.size[0] * zoom, s.size[1] * zoom];
        if s.dye != 0 {
            r.push_fx_sprite_dye(pos, size, s.uv, s.color, s.rotation, s.dye);
        } else {
            r.push_fx_sprite_rot(pos, size, s.uv, s.color, s.rotation);
        }
        quads += 1;
    }
    quads
}

/// The starter player through the pure layer builders (`assemble_layers`):
/// `LegacyPlayerRenderer`'s layer order with the held item in its
/// `weaponDrawOrder` slot (`PlayerDrawSet.cs:358`). `held` carries the selected
/// item kind, the remaining swing fraction and the item's prefix (S1-P-i05 —
/// `GetAdjustedItemScale` reads the prefixed instance, `Player.cs:42566`);
/// `None` = empty hand — remote players.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_player(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    lookups: &assets::Lookups,
    player: &Player,
    held: Option<(u16, f32, u16)>,
    // `Player.armor[0..3]` item kinds (head/body/legs, 0 = empty); the layer
    // builders swap the shirt/pants/hair pieces for the armor sheets.
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    local_misc_counter: u32,
    mouse_text_color: u8,
    world: &tr_core::world::World,
) -> u32 {
    // `PlayerDrawLayers` reads `TextureAssets.Players[drawinfo.skinVar, part]`
    // for every body part (`PlayerDrawLayers.cs:1187` and the part arms),
    // with `skinVar = drawPlayer.skinVariant` (`PlayerDrawSet.cs:372`). The
    // port resolved only `Player_0_*`, so every style rendered as the default
    // male body. `ui::char_creation::variant_player_assets` is the draw-time
    // `PlayerDataInitializer` CopyVariant resolver; merge its part sheets over
    // the base set (armor/accessory/mount slots stay the shared tables).
    let variant_assets;
    let assets: &PlayerAssets = if player.skin_variant != 0 {
        let v = crate::ui::char_creation::variant_player_assets(
            r,
            player.skin_variant as i32,
            player.hair,
        );
        let mut m = assets.clone();
        // A variant sheet the atlas did not pack keeps the base `Player_0_*`
        // art (the C# would draw the variant file; the atlas wave packs only
        // variant 0, so the fallback is the documented stand-in rather than
        // an invisible body).
        m.head = v.head.or(m.head);
        m.eye_whites = v.eye_whites.or(m.eye_whites);
        m.eyes = v.eyes.or(m.eyes);
        // The base `torso` is the 80x224 crop (the two columns `torso_cell`
        // reaches — `make_player_assets`); the variant sheet needs the same
        // pixel crop, mapped onto ITS uv rect.
        m.torso = crop_sheet(v.torso, 0.0, 0.0, 80.0, 224.0).or(m.torso);
        m.torso_undershirt = v.torso_undershirt.or(m.torso_undershirt);
        m.undershirt = v.undershirt.or(m.undershirt);
        m.shirt = v.shirt.or(m.shirt);
        m.arm = v.arm.or(m.arm);
        m.under_arm = v.under_arm.or(m.under_arm);
        m.arm_shirt = v.arm_shirt.or(m.arm_shirt);
        // `Players[skinVar, 9]` (ArmHand) and `[skinVar, 15]` (eyelid) are
        // copied by `PlayerDataInitializer.CopyVariant` (`:35-41`); omitting
        // them drew the default `Player_0_9/15` under female/doll bodies.
        m.arm_hand = v.arm_hand.or(m.arm_hand);
        m.eyelid = v.eyelid.or(m.eyelid);
        m.legs = v.legs.or(m.legs);
        m.pants = v.pants.or(m.pants);
        m.shoes = v.shoes.or(m.shoes);
        variant_assets = m;
        &variant_assets
    } else {
        assets
    };
    let layers = player_draw_layers(
        assets, lookups, player, held, armor, light, style, anim_time, local_misc_counter,
        mouse_text_color, world,
    );
    let mounted_rotating = player.mount.is_active() && player.full_rotation != 0.0;
    push_layers(r, &layers, camera, zoom, screen, mounted_rotating)
}

/// Crop a packed sheet handle to a source-pixel rect (the `sky_tex` `crop`
/// argument's arithmetic, applied to an already-resolved handle).
fn crop_sheet(t: Option<BgTex>, x: f32, y: f32, w: f32, h: f32) -> Option<BgTex> {
    t.map(|t| {
        let du = (t.uv[2] - t.uv[0]) / t.w.max(1.0);
        let dv = (t.uv[3] - t.uv[1]) / t.h.max(1.0);
        BgTex {
            uv: [
                t.uv[0] + x * du,
                t.uv[1] + y * dv,
                t.uv[0] + (x + w) * du,
                t.uv[1] + (y + h) * dv,
            ],
            w,
            h,
        }
    })
}

/// `Player.visible_wings()` (`player.rs`, the `UpdateVisibleAccessories` wings
/// arm — `Player.cs:36782-36789` + `UpdateVisibleAccessory` `:36965-36968` +
/// the wet-merman clear `:35928-35931`), mirrored here because the canonical
/// helper is private to `player.rs` (one-word `pub(crate)` there would let this
/// copy go — `BLOCKED-CROSSFILE`). `Main.instance.LoadWings` and the wing
/// layer both read the VISIBLE slot (`PlayerDrawLayers.cs:665/669`), never
/// `wingsLogic`: a hidden functional wing draws nothing while `wingsLogic`
/// still holds the gameplay slot.
fn visible_wings_for_draw(p: &Player) -> i32 {
    // The single `UpdateVisibleAccessories` wing-slot derivation lives on
    // `Player::visible_wings` (`Player.cs:36784`/`:36967`/`:35928`);
    // DrawPlayer_09_Wings reads the VISIBLE slot, not `wingsLogic`
    // (`PlayerDrawLayers.cs:665`).
    p.visible_wings()
}

/// `PlayerDrawSet.cs:318-347`: the seated flag plus the `GetSittingOffsetInfo`
/// pair (`posOffset`, `seatYOffset`). The C# sets `isSitting` from
/// `drawPlayer.sitting.isSitting`, then force-enables it for mounts 17
/// (`GolfCartSomebodySaveMe`), 23 (`WitchBroom`) and 45 (`SpookyWood`)
/// (`:327-338`) WITHOUT re-running the helper, so `posOffset`/`seatYOffset`
/// stay zero in the mount-only case.
pub(crate) fn sitting_draw_state(player: &Player) -> (bool, [f32; 2], i32) {
    let is_sitting = player.sitting
        || (player.mount.is_active()
            && player.mount.data().is_some_and(|d| matches!(d.id, 17 | 23 | 45)));
    if player.sitting {
        (
            is_sitting,
            [player.seat_pos_offset.0, player.seat_pos_offset.1],
            player.seat_y_offset,
        )
    } else {
        (is_sitting, [0.0, 0.0], 0)
    }
}

/// `PlayerSleepingHelper.GetSleepingOffsetInfo`
/// (`PlayerSleepingHelper.cs:33-43`): `visualOffsetOfBedBase * Directions`
/// plus `(0, sleepingIndex * gravDir * -4)`. `Directions` is
/// `(direction, gravDir)`; the port's `gravDir` is 1.0 and the single-player
/// sleeping manager always yields `sleepingIndex == 0` (`Main.sleepingManager`
/// is the multiplayer registry — the `update_sleeping` SP no-op), so the
/// second term is zero.
pub(crate) fn sleeping_pos_offset(player: &Player) -> [f32; 2] {
    let off = super::player_layers::bed_visual_offset(player.sleeping_style);
    [off[0] * player.facing as f32, off[1]]
}

/// `PlayerDrawSet.cs:352-357` + `PlayerDrawLayers.cs:4222`: the sleep pose
/// rotates about `drawinfo.Position - Main.screenPosition + rotationOrigin`.
/// `Position` already carries the sleeping `posOffset2` (`:356`), the
/// `gfxOffY` handed in by `LegacyPlayerRenderer.cs:475`, and `rotationOrigin`
/// is `player.Size / 2` (`:354`, stored in `full_rotation_origin`).
fn sleeping_rotation_pivot(player: &Player, sleep_pos_offset: [f32; 2]) -> [f32; 2] {
    [
        player.x + player.full_rotation_origin.0 + sleep_pos_offset[0],
        player.y + player.full_rotation_origin.1 + player.gfx_off_y + sleep_pos_offset[1],
    ]
}

/// `Player.GetHairColor` (`Player.cs:56615-56618`) and
/// `DrawPlayer_38_EyebrellaCloud` (`PlayerDrawLayers.cs:4172`) sample the
/// light from the RAW `player.position`: the hair at
/// `(position.X + width*0.5, position.Y + height*0.25)` and the eyebrella
/// cloud at `(Top.X, Top.Y - 30)` = `(position.X + width*0.5, position.Y - 30)`
/// (`Entity.Top`, `Entity.cs:86-91`). Neither uses the mount/sit/sleep/gfx
/// adjusted draw `Position`. Returns `(tx, ty_hair, ty_eyebrella)` in tiles.
fn hair_cloud_light_tiles(player: &Player) -> (i32, i32, i32) {
    let tx = ((player.x + player.width * 0.5) / TILE_PX) as i32;
    let ty_hair = ((player.y + player.height * 0.25) / TILE_PX) as i32;
    let ty_eyebrella = ((player.y - 30.0) / TILE_PX) as i32;
    (tx, ty_hair, ty_eyebrella)
}

/// The composite layer set [`draw_player`] pushes. The live player's
/// `PlayerDrawSet.shadow` is the F-1 `ShouldNotDraw` stand-in
/// (`player_layers::draw_shadow_for`); the dodge/armour ghost copies use
/// [`player_draw_layers_with_shadow`] with their `DrawPlayer` shadow argument.
pub(crate) fn player_draw_layers(
    assets: &PlayerAssets,
    lookups: &assets::Lookups,
    player: &Player,
    held: Option<(u16, f32, u16)>,
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    local_misc_counter: u32,
    mouse_text_color: u8,
    world: &tr_core::world::World,
) -> Vec<LayerSprite> {
    // F-1 — `Player.ShouldNotDraw` (`Player.cs:4006-4015`): an invisible player
    // with `itemAnimation == 0` draws nothing (shadow 1 = alpha 0).
    let swing = held.map_or(0.0, |(_, s, _)| s);
    let shadow = super::player_layers::draw_shadow_for(player.invis, swing);
    player_draw_layers_with_shadow(
        assets, lookups, player, held, armor, light, style, anim_time, shadow,
        local_misc_counter, mouse_text_color, world, None,
    )
}

/// [`player_draw_layers`] with an explicit `PlayerDrawSet.shadow`
/// (`PlayerDrawSet.cs:281`). The C# threads the `DrawPlayer` shadow argument
/// into `BoringSetup` (`LegacyPlayerRenderer.cs:142`) for the ghost copies
/// (`:296`, `:457`, `:471`, the dodge/armour afterimages): it tints every
/// layer colour through `GetImmuneAlpha*` (`PlayerDrawSet.cs:441-455`) AND
/// the shadow-only layers early-return on `shadow != 0` / `shadow == 0`
/// (`PlayerDrawLayers.cs:248,262,282,351,389,682,2675,3132,4053,4159`).
#[allow(clippy::too_many_arguments)]
fn player_draw_layers_with_shadow(
    assets: &PlayerAssets,
    lookups: &assets::Lookups,
    player: &Player,
    held: Option<(u16, f32, u16)>,
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    shadow: f32,
    local_misc_counter: u32,
    mouse_text_color: u8,
    world: &tr_core::world::World,
    // `Player.GetHairColor`/`DrawPlayer_38_EyebrellaCloud` sample the RAW
    // `drawPlayer.position` (`Player.cs:56617`, `PlayerDrawLayers.cs:4172`):
    // a ghost copy passes the live player's `(tx, ty_hair, ty_eyebrella)`
    // here while its shifted position drives the body/armour light and the
    // layer placement (`LegacyPlayerRenderer.DrawPlayer` moves only
    // `drawPosition`, never `drawPlayer.position`).
    raw_hair_tiles: Option<(i32, i32, i32)>,
) -> Vec<LayerSprite> {
    // `PlayerDrawLayers.cs:3159-3171`: `num = heldItem.type`, then under
    // `UsingBiomeTorches` item 8/966 remaps to the biome torch / campfire
    // hold style (`Player.BiomeTorchHoldStyle`/`BiomeCampfireHoldStyle`,
    // `Player.cs:40688-40855`). `heldItem`'s own properties stay `item_type`.
    let using_biome_torches = player.using_biome_torches();
    let raw_held_kind = held.map_or(player.frame_inputs.item_type, |(kind, _, _)| kind as i32);
    let drawn_kind = if using_biome_torches && raw_held_kind == 8 {
        crate::player_lights::biome_torch_hold_style(8, true, player.zones, player.y, world) as i32
    } else if using_biome_torches && raw_held_kind == 966 {
        crate::player_lights::biome_campfire_hold_style(966, true, player.zones, player.y, world)
            as i32
    } else {
        raw_held_kind
    };
    // F6-24: body/armour tint = `Lighting.GetColorClamped` (no ×1.2); hair and
    // the held item use `GetColor` (with `GlobalBrightness`, `Lighting.cs:109-
    // 115`). F6-8: the three vertical samples are taken below.
    let swing = held.map_or(0.0, |(_, s, _)| s);
    // `Player.armor[0..3]`'s slot ids (`head`/`body`/`legs`, `Player.cs`): the
    // registry item → slot resolution the C# `Item.equipSlot` fields do at
    // `SetDefaults`. The generated slots are i16 with −1 = none
    // (`Item.cs:48998-49000`); slot 0 is REAL (the Familiar set, ids 269-271).
    // `Player.cs:35765-35767` — the social/vanity armors (slots 10..12)
    // override the visual trio per part; an empty social slot keeps the
    // functional set (slots 0..2), whose stats still apply. Fixes BUG-18:
    // the vanity column used to be invisible and an empty main set drew the
    // character naked even when a cosmetic set was worn.
    let [head_kind, body_kind, legs_kind] =
        super::player_layers::visible_armor_kinds(player, armor);
    // c13276 — `Player.cs:36233-36270`: the werewolf (38/21/20) / merman
    // (39/22/21) looks replace the effective armor slots the draw reads.
    let [head_armor, body_armor, leg_armor] = super::player_layers::transformed_armor_slots(
        player,
        [
            registry::get(head_kind).map_or(-1, |d| d.head_slot),
            registry::get(body_kind).map_or(-1, |d| d.body_slot),
            registry::get(legs_kind).map_or(-1, |d| d.leg_slot),
        ],
    );
    // `Player.cs:37381-37384` (`SetArmorEffectVisuals`): the Spectre social
    // ghost trio (visible armor head 101/156 + body 66 + legs 55) arms
    // `socialGhost`; `PlayerDrawSet.cs:1489-1517` then makes the skin/hair/
    // clothes transparent and clamps the armor alpha to `Main.gFade`.
    let social_ghost =
        (head_armor == 101 || head_armor == 156) && body_armor == 66 && leg_armor == 55;
    // `PlayerDrawSet.cs:318-347`: the seated/sleeping draw inputs — the
    // seat posOffset (`GetSittingOffsetInfo`, stack index 0 in SP) with the
    // torso drop, plus the mounts 17/23/45 `isSitting` forcing (`:327-338`),
    // and the sleep base offset (`GetSleepingOffsetInfo`'s
    // `SetOffsetbyBed` value mirrored to the facing).
    let (sitting, seat_pos_offset, seat_y_offset) = sitting_draw_state(player);
    let (sleep_pos_offset, full_rotation) = if player.sleeping {
        (sleeping_pos_offset(player), player.full_rotation)
    } else {
        ([0.0, 0.0], 0.0)
    };
    // The `.plr` colour triplet → the 0..1 tint the layer builders read.
    let rgb3 = |c: [u8; 3]| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0];
    let rgb4 = |c: [u8; 4]| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0];
    // `PlayerDrawSet.cs:342/428-429`: `Position += (MountXOffset*direction, 0)`
    // then `Position.Y -= HeightOffsetVisual` (= `Mount.PlayerOffset`). The
    // body top-left uses the live hitbox height (`Position.Y + height −
    // bodyFrame.Height + 4`, `PlayerDrawHeadLayers.cs:353`), not the mount's
    // `heightBoost` (the transformation mounts shrink the hitbox).
    let (mount_player_offset, mount_visual_x) = if player.mount.is_active() {
        let d = player.mount.data();
        (
            player.mount.player_offset() as f32,
            d.map_or(0.0, |d| {
                super::player_layers::mount_visual_offset_x(d.id, player.facing as f32)
            }),
        )
    } else {
        (0.0, 0.0)
    };
    // F-2 — `PlayerDrawSet.cs:441-453`: the light samples are taken at
    // `Position.Y + Size.Y * (0.25/0.5/0.75)`. `Position` is the hitbox
    // top-left after the mount/sit/sleep/gfx offsets and the
    // `Position.Y -= HeightOffsetVisual`; it is NOT the sprite-box top
    // (`Position.Y - 10`) and `Size.Y` is `42 + heightBoost` (so the sample
    // moves by `boost/2`, not the whole boost).
    let position_x = player.x + seat_pos_offset[0] + sleep_pos_offset[0] + mount_visual_x;
    let position_y = player.y + player.gfx_off_y + seat_pos_offset[1] + sleep_pos_offset[1]
        - mount_player_offset;
    // `Player.Size.Y` — the LIVE hitbox height the sim maintains. For a
    // normal mount it is `42 + heightBoost` (`Mount.cs:6264-6277`), but the
    // transformation mounts' `PlayerSize` delegates shrink it (Rat 14, Bat
    // 18, Pixie 14 — `DelegateMethods.cs:164-194`), so recomputing
    // `42 + heightBoost` here discarded the sim's `player.height` and
    // mis-sampled the light at `Size.Y * (0.25/0.5/0.75)`
    // (`PlayerDrawSet.cs:441-453`).
    let player_height = player.height;
    let tx = ((position_x + player.width * 0.5) / TILE_PX as f32) as i32;
    let (ty_head, ty_body, ty_legs) =
        super::player_layers::player_light_tiles(position_y, player_height, TILE_PX as f32);
    let light_c = style.shade_plain(light.get(tx, ty_body), tx, ty_body, anim_time);
    let light_bright = style.shade(light.get(tx, ty_body), tx, ty_body, anim_time);
    let light_head = style.shade_plain(light.get(tx, ty_head), tx, ty_head, anim_time);
    let light_legs = style.shade_plain(light.get(tx, ty_legs), tx, ty_legs, anim_time);
    // `Player.GetHairColor` (`Player.cs:56615-56618`) and
    // `DrawPlayer_38_EyebrellaCloud` (`PlayerDrawLayers.cs:4172`) sample their
    // light from the RAW `player.position`, NOT the mount/sit/sleep/gfx
    // adjusted draw `Position` above (`PlayerDrawSet.Position`).
    let (raw_tx, ty_hair, ty_eyebrella) =
        raw_hair_tiles.unwrap_or_else(|| hair_cloud_light_tiles(player));
    // `PlayerDrawSet.cs:441`: `colorHair = GetImmuneAlpha(GetHairColor(), ...)`
    // lights the hair at `((position.X + width*0.5)/16, (position.Y +
    // height*0.25)/16)` (`Player.cs:56617`).
    let light_head_bright =
        style.shade(light.get(raw_tx, ty_hair), raw_tx, ty_hair, anim_time);
    // `DrawPlayer_38_EyebrellaCloud` (`PlayerDrawLayers.cs:4172`):
    // `Lighting.GetColor((drawPlayer.Top + (0,-30)).ToTileCoordinates())`.
    // `Top` is `position + (width/2, 0)` (`Entity.cs:86-91`) from the raw
    // position, so the y sample sits 30 px above the raw hitbox top.
    let light_eyebrella =
        style.shade(light.get(raw_tx, ty_eyebrella), raw_tx, ty_eyebrella, anim_time);
    // `PlayerDrawSet.cs:915-928`: a fullbright display doll (`TEDisplayDoll.cs:
    // 495` `dollPlayer.isFullbright = tile.fullbrightBlock()`) overrides
    // colorHead/colorBodySkin/colorLegs/colorEyes/colorEyeWhites and the armour
    // trio with `Color.White` (the hair keeps its light: colorHair is not
    // overridden there).
    let (light_c, light_head, light_legs, light_eyebrella) =
        if player.is_display_doll_or_inanimate && player.is_fullbright {
            ([1.0; 3], [1.0; 3], [1.0; 3], [1.0; 3])
        } else {
            (light_c, light_head, light_legs, light_eyebrella)
        };
    // F6-23 — the draw-only accessory slots + dyes (`Player.cs:36753-37001`).
    let acc = super::player_layers::visible_accessory_slots(player);
    // `PlayerDrawSet.cs:432-437`: `Mount.currentShader = drawPlayer.mount.Cart
    // ? drawPlayer.cMinecart : drawPlayer.cMount`, and `0` when no mount is
    // active. [`PlayerCompositeState::c_mount`] IS that shader (its doc:
    // `Player.cs:9600-9604` `cMount = miscDyes[3]`), so the cart swap lands
    // here — `apply_dye`'s `PlayerPart::Mount => s.c_mount` stays as-is.
    // `MountData.minecart` is the `Mount.Cart` row flag (`SetAsMinecart`,
    // `Mount.cs:2747-2799`).
    let mount_shader = if player.mount.is_active() {
        if player.mount.data().is_some_and(|d| d.minecart) {
            player.c_minecart
        } else {
            player.c_mount
        }
    } else {
        0
    };
    // `Player.cs:36310-36320` — `PlayerFrame`'s face-suppression /
    // `OverrideHelmet` block (a09-IT04-1). A face item in the OverrideHelmet
    // set (`ArmorIDs.cs:2182`, 2/3/4/19) drops the head armor (`head = -1`)
    // and the face-head slot; every other slot clears `face` unless it draws
    // under the hair (5, `ArmorIDs.cs:2184`). The (287, 23) pair is exempt.
    let mut head_armor = head_armor;
    let mut face = player.face;
    let mut face_head = player.face_head;
    if head_armor > 0 && face > 0 && (head_armor != 287 || face != 23) {
        if crate::id_tables::FACE_OVERRIDE_HELMET.contains(&(face as i32)) {
            head_armor = -1;
            face_head = -1;
        } else if !crate::id_tables::FACE_DRAW_IN_UNDER_HAIR.contains(&(face as i32)) {
            face = -1;
        }
    }
    let state = PlayerCompositeState {
        origin: [
            player.x - 10.0
                + seat_pos_offset[0]
                + sleep_pos_offset[0]
                + mount_visual_x
                + player.body_position[0],
            // `PlayerDrawHeadLayers.cs:353`: `Position.Y + drawPlayer.height -
            // bodyFrame.Height + 4` = `Position.Y + player.height - 52` with
            // the LIVE hitbox height (the mount's `heightBoost` is already
            // folded into `player.height`; transformation mounts shrink it).
            // `Player.bodyPosition` (`Player.cs:17131`, integrated in
            // `UpdateDead`) shifts every layer (the head/leg offsets are
            // integrated too but folded into the body offset here).
            player.y
                + seat_pos_offset[1]
                + sleep_pos_offset[1]
                - mount_player_offset
                + (player.height - 52.0)
                + player.body_position[1],
        ],
        leg_frame: player.leg_frame,
        body_frame: player.body_frame,
        facing: player.facing as f32,
        // `Player.gravDir` (`Player.cs:1940`): threaded from the sim like
        // `PlayerDrawLayers.cs:4196` (`gravDir == -1` flips vertically).
        grav_dir: player.grav_dir,
        // `LegacyPlayerRenderer` receives the player at
        // `position + (0, gfxOffY)` (`LegacyPlayerRenderer.cs:457,468`).
        gfx_off_y: player.gfx_off_y,
        swing,
        hold_style: held.map_or(0, |(kind, _, _)| crate::item::hold_style(kind)),
        // W4-f33 — the Torch God draw-hide gate (`PlayerDrawLayers.cs:3089`):
        // the event flag + the held item's createTile (−1 = none).
        happy_fun_torch_time: player.torch_god.happy_fun_torch_time,
        held_create_tile: held.map_or(-1, |(kind, _, _)| {
            registry::get(kind).map_or(-1, |d| d.tile.map_or(-1, |t| t as i32))
        }),
        // The held item's real useStyle (`Item.useStyle` — the per-style
        // body rows and the held-item draw both read it).
        use_style: held.map_or(1, |(kind, _, _)| crate::item::use_style(kind)),
        item_uv: held
            .and_then(|(_, _, _)| {
                held_item_quad(
                    lookups,
                    drawn_kind.max(0) as u16,
                    (anim_time.max(0.0) * 60.0) as u32,
                )
            })
            .map(|(uv, _)| uv),
        // `Player.itemRotation` — the shooting styles' aim rotation
        // (`Player.cs:47371-47378`), computed by the sim.
        item_rotation: player.frame_inputs.item_rotation,
        // The raw animation counters in ticks (`Player.itemAnimation`,
        // `Player.cs:43378`): the port's swing timer runs in seconds.
        swing_anim_ticks: player.frame_inputs.swing_anim * 60.0,
        swing_max_ticks: player.frame_inputs.swing_anim_max * 60.0,
        use_animation: player.frame_inputs.use_animation,
        // `sItem.type` — the useStyle-1 arm's per-item specials (the claw,
        // the nudges, the BetterMeleeItemLocation set — S1-P-i04) and the
        // useStyle-3 arm's 946/4707 umbrella nudge (S1-P-i05,
        // `Player.cs:51054-51057`).
        item_type: player.frame_inputs.item_type,
        item_size: held
            .and_then(|(_, _, _)| {
                held_item_quad(
                    lookups,
                    drawn_kind.max(0) as u16,
                    (anim_time.max(0.0) * 60.0) as u32,
                )
            })
            .map(|(_, size)| size)
            .unwrap_or([0.0, 0.0]),
        // S1-P-i05: `GetAdjustedItemScale` (`:42566-42574`, the PREFIXED
        // scale — `Item.Prefix` mutates the instance the C# reads).
        item_scale: held.map_or(1.0, |(kind, _, prefix)| {
            crate::player::adjusted_item_scale(
                crate::prefix::prefixed_stats(kind, prefix)
                    .map_or_else(|| crate::registry::get(kind).map_or(1.0, |d| d.scale), |s| s.scale),
                crate::registry::get(kind).is_some_and(|d| d.melee),
                player.melee_scale_glove,
            )
        }),
        light: light_c,
        light_bright,
        light_head,
        light_legs,
        light_head_bright,
        light_eyebrella,
        female: !player.male(),
        owned_projectile_902: player.owned_projectile_counts.get(902).copied().unwrap_or(0),
        // `PlayerDrawSet.cs:1759-1774`: `(merman || forceMerman) && !hideMerman`
        // tilts the head; `Player.cs:17133` integrates the death ragdoll
        // `headRotation` (`UpdateDead`), and `:1771` only clears it while
        // alive, so a dead player keeps the ragdoll value.
        head_rotation: if (player.merman || player.force_merman) && !player.hide_merman {
            (player.vy * player.facing as f32 * 0.1).clamp(-0.3, 0.3)
        } else if player.dead {
            player.head_rotation
        } else {
            0.0
        },
        frozen: player.frozen,
        wet: player.wet,
        held_no_wet: held
            .and_then(|(kind, _, _)| registry::get(kind))
            .map_or(false, |d| d.no_wet),
        just_dropped_an_item: player.just_dropped_an_item,
        can_visually_hold: player.frame_inputs.can_visually_hold,
        // `PlayerDrawSet.cs:386-391`: `PackShader(drawPlayer.hairDye,
        // HairShader)` — the LOCAL hair-shader index (0 = none). The
        // `head == 0` routing to the armor head dye `cHead`
        // (`PlayerDrawHelper.cs:38-42`) happens in `apply_dye`.
        hair_dye: player.hair_dye as u32,
        // `Player.skinDyePacked`: the display doll's anchor tile paint
        // (`TEDisplayDoll.cs:496`), carried on the shader channel as
        // `DYE_TILE_PAINT | paint`; 0 for every other player.
        skin_dye: player.skin_dye_packed,
        back: acc.back,
        backpack: acc.backpack,
        tail: acc.tail,
        front_acc: acc.front,
        waist: acc.waist,
        shoe_acc: acc.shoe,
        balloon: acc.balloon,
        balloon_front: acc.balloon_front,
        has_floating_tube: acc.has_floating_tube,
        has_unicorn_horn: acc.has_unicorn_horn,
        has_angel_halo: acc.has_angel_halo,
        hand_on: acc.hand_on,
        hand_off: acc.hand_off,
        c_back: acc.c_back,
        c_backpack: acc.c_backpack,
        c_tail: acc.c_tail,
        c_front: acc.c_front,
        c_waist: acc.c_waist,
        c_shoe: acc.c_shoe,
        c_flame_waker: acc.c_flame_waker,
        c_balloon: acc.c_balloon,
        c_balloon_front: acc.c_balloon_front,
        c_floating_tube: acc.c_floating_tube,
        c_unicorn_horn: acc.c_unicorn_horn,
        c_angel_halo: acc.c_angel_halo,
        c_hand_on: acc.c_hand_on,
        c_hand_off: acc.c_hand_off,
        c_face: acc.c_face,
        c_face_head: acc.c_face_head,
        c_face_flower: acc.c_face_flower,
        c_beard: acc.c_beard,
        // The live `Main.essScale`/`Main.DiscoR/G/B` are not threaded into
        // the draw call; the boot values are the documented stand-in (the
        // pulse/disco held-item arms still take the exact code path).
        ess_scale: 1.0,
        disco: [1.0, 0.0, 0.0],
        stealth: player.stealth,
        shroomite_stealth: player.shroomite_stealth,
        set_vortex: player.set_vortex,
        local_misc_counter,
        mouse_text_color,
        using_biome_torches,
        drawn_kind,
        is_display_doll_or_inanimate: player.is_display_doll_or_inanimate,
        selected_drawn_projectile: player.selected_drawn_projectile,
        head_armor,
        invis: player.invis,
        body_armor,
        leg_armor,
        wears_robe: player.wears_robe(),
        drawing_football: player.drawing_football,
        // W4-d115 wiring round — the Acc_Neck layer's inputs: the sim's
        // `update_visible_neck_accessory` re-derives both per tick.
        neck: player.neck,
        face,
        face_head,
        // The face-flower family is not a sim field in this port; the draw-only
        // fold (`visible_accessory_slots`) resolves it (`Player.cs:37283`).
        face_flower: acc.face_flower,
        // `Player.beard` (`ArmorIDs.Beard` slot): the visible beard fold, drawn
        // by `DrawPlayer_21_Head` (`PlayerDrawLayers.cs:2428-2444`).
        beard: acc.beard,
        c_neck: player.c_neck,
        // The live `Player.compositeFrontArm`/`compositeBackArm`
        // (`Player.cs:1906`) — the sim assigns them per `useStyle`/`holdStyle`
        // (the S1-G-16 swing parity); the renderer's composite machine
        // consumes them.
        front_arm: player.composite_front,
        back_arm: player.composite_back,
        // `DrawPlayer_02_MountBehindPlayer`/`DrawPlayer_23_MountFront`
        // (`PlayerDrawLayers.cs:211`, `:2912`) — the live mount's inputs.
        mount: if player.mount.is_active() {
            player
                .mount
                .data()
                .map(|d| super::player_layers::MountDraw {
                    id: d.id,
                    frame: player.mount.frame(),
                    frame_extra: player.mount.frame_extra(),
                    player_offset: player.mount.player_offset(),
                    is_idle: player.mount.is_at_idle(),
                    ability_charge_ratio: player.mount.ability_charge_ratio(),
                    drill_outer_ring_rotation: player.mount.drill_data().outer_ring_rotation,
                    drill_diode_rotation: player.mount.drill_data().diode_rotation,
                })
        } else {
            None
        },
        // `Mount.cs:5708`: the Chillet mounts show frame 12 while their own
        // mount petting is active.
        petting_mount: player.petting.is_petting && player.petting.mount,
        // `UpdateDyes`' cache (`Player.cs:9587-9614`): the per-layer dye the
        // builders stamp onto the armor/mount pieces (`apply_dye`).
        c_head: player.c_head,
        c_body: player.c_body,
        c_legs: player.c_legs,
        c_mount: mount_shader,
        c_minecart: player.c_minecart,
        c_wings: player.c_wings,
        sitting,
        seat_y_offset,
        sleeping: player.sleeping,
        full_rotation,
        // The `.plr` appearance colours (`Player.cs:2554-2566`) as the
        // 0..1 tints the layer builders multiply (`colorBodySkin`/
        // `colorShirt`/`colorUnderShirt`/`colorPants`/`colorShoes`/
        // `colorEye`).
        hair_color: rgb3(player.hair_color),
        hair_style: player.hair,
        // `DrawPlayer_09_Wings` inputs (`PlayerDrawLayers.cs:635-644`).
        // `Main.instance.LoadWings(drawPlayer.wings)` / the `wings <= 0`
        // early-out read the VISIBLE slot, not `wingsLogic`
        // (`PlayerDrawLayers.cs:665-669`).
        wings: visible_wings_for_draw(player),
        wing_frame: player.wing_frame,
        wing_animated: {
            // `ShouldDrawWingsThatAreAlwaysAnimated` (`Player.cs:31025-31036`).
            let air = player.vy != 0.0
                && !player.grappling_active
                && (!player.wet || !player.should_float_in_water());
            air && if player.mount.is_active() {
                player.mount.data().map_or(false, |d| d.can_use_wings)
            } else {
                true
            }
        },
        dead: player.dead,
        skin_color: rgb3(player.skin_color),
        shirt_color: rgb3(player.shirt_color),
        under_shirt_color: rgb4(player.under_shirt_color),
        pants_color: rgb3(player.pants_color),
        shoe_color: rgb3(player.shoe_color),
        eye_color: rgb4(player.eye_color),
        // W4-f50 deviation 3 — the Beetle orb draw inputs.
        beetle_orbs: player.beetle_orbs,
        beetle_frame: player.beetle_frame,
        beetle_pos: [
            [player.beetle_pos[0].x, player.beetle_pos[0].y],
            [player.beetle_pos[1].x, player.beetle_pos[1].y],
            [player.beetle_pos[2].x, player.beetle_pos[2].y],
        ],
        beetle_vel: [
            [player.beetle_vel[0].x, player.beetle_vel[0].y],
            [player.beetle_vel[1].x, player.beetle_vel[1].y],
            [player.beetle_vel[2].x, player.beetle_vel[2].y],
        ],
        beetle_set: player.beetle_offense || player.beetle_defense,
        // `DrawPlayer_25_Shield` (`PlayerDrawLayers.cs:2954-3024`): the
        // sim-derived visible shield slot + the raised/parry pose inputs.
        shield: player.shield,
        shield_raised: player.shield_raised,
        shield_parry_time_left: player.shield_parry_time_left,
        // `Main.GlobalTimeWrappedHourly = TotalGameTime.TotalSeconds % 3600`
        // (the draw pass's `anim_time % 3600` convention).
        global_time: anim_time % 3600.0,
        cart_mounted: player.cart_mounted,
        // The `PlayerDrawSet.shadow` argument: the F-1 invis stand-in for the
        // live copy; the ghost copies pass the `DrawPlayer` shadow value.
        shadow,
        misc_counter: player.misc_counter,
        rabbit_order_frame: player.rabbit_order_frame,
        baby_bird: player.baby_bird,
        hat_stacks_4955: {
            let n = (player.equipped[0] == 4955) as i32 + (player.equipped[10] == 4955) as i32;
            n.min(2)
        },
        hat_stacks_205: {
            let n = (player.equipped[0] == 205) as i32 + (player.equipped[10] == 205) as i32;
            n.min(2)
        },
        hat_stacks_5004: {
            let n = (player.equipped[0] == 5004) as i32 + (player.equipped[10] == 5004) as i32;
            n.min(2)
        },
        velocity_y: player.vy,
        velocity_x: player.vx,
        grappling: player.grappling_active,
        carpet_frame: player.carpet_frame,
        portable_stool: player.portable_stool_in_use,
        set_forbidden: player.set_forbidden,
        forbidden_cooldown_locked: player.set_forbidden_cooldown_locked,
        electrified: player.electrified,
        webbed: player.webbed,
        shimmering: player.shimmering,
        ice_barrier: player.ice_barrier,
        ice_barrier_frame: player.ice_barrier_frame,
        eyebrella_cloud: player.eyebrella_cloud,
        pulley: player.pulley,
        pulley_dir: player.pulley_dir,
        pulley_frame: player.pulley_frame,
        solar_shields: player.solar_shields,
        solar_shield_pos: player.solar_shield_pos,
        face_mask: acc.face_mask,
        c_face_mask: acc.c_face_mask,
        coat: acc.coat,
        c_coat: acc.c_coat,
        c_carpet: acc.c_carpet,
        c_portable_stool: acc.c_portable_stool,
        c_shield: acc.c_shield,
        skin_variant: player.skin_variant as i32,
        owned_large_gems: player.owned_large_gems,
        first_fractal_after_image: player.first_fractal_after_image,
        first_fractal_after_image_opacity: player.first_fractal_after_image_opacity,
        eye_frame: player.eye_frame,
        // `Player.bodyRotation` (`Player.cs:1582`): the death ragdoll tilt the
        // dead tick integrates (`:17134`); 0 for a living player (spawn reset
        // `:37934`). `PlayerDrawLayers` passes it as the layer rotation of
        // every body/leg/wing layer.
        body_rotation: player.body_rotation,
        // `Player.socialGhost` (`Player.cs:37381-37384`).
        social_ghost,
        // `Player.yoraiz0rDarkness` (`Player.cs:1996`): the 3581 accessory /
        // dead-tick flag, plus head 267 (`SetArmorEffectVisuals`
        // `:37504-37507`).
        yoraiz0r_darkness: player.yoraiz0r_darkness || head_armor == 267,
        position: [position_x, position_y],
        player_size: [player.width, player_height],
    };
    let mut layers = assemble_layers(&state, assets);
    // `DrawPlayer_TransformDrawData` (`PlayerDrawLayers.cs:4092-4119`): the
    // sleeping pose rotates the whole set around `fullRotationOrigin`
    // (`PlayerSleepingHelper.cs:74` sets it to the hitbox centre).
    if state.sleeping && state.full_rotation != 0.0 {
        let pivot = sleeping_rotation_pivot(player, sleep_pos_offset);
        super::player_layers::apply_player_rotation(&mut layers, pivot, state.full_rotation);
    }
    layers
}

/// `Player.SetArmorEffectVisuals` (`Player.cs:37343-37514`) + the afterimage
/// block (`LegacyPlayerRenderer.cs:286-436`): the armour-set and dash ghosts
/// beyond the dodge pair. The offsets approximate the missing `shadowPos[]`
/// history with the `-velocity*(2+n*2)` trail (recorded deviation), and each
/// outline arm's fade is its own `global_time` saw of the C# `ghostFade`.
fn armor_effect_ghosts(
    player: &Player,
    armor: ArmorKinds,
    anim_time: f32,
    rng: &mut tr_core::unified_random::UnifiedRandom,
) -> Vec<crate::player_dodge_draw::DodgeGhost> {
    fn push_ring(ghosts: &mut Vec<crate::player_dodge_draw::DodgeGhost>, fade: f32) {
        let spread = fade * 5.0;
        for (dx, dy) in [(spread, 0.0), (-spread, 0.0), (0.0, spread), (0.0, -spread)] {
            ghosts.push(crate::player_dodge_draw::DodgeGhost {
                offset: Vec2::new(dx, dy),
                shadow: fade,
            });
        }
    }
    let slot = |kind: u16, f: fn(&crate::registry::ItemDef) -> i16| {
        registry::get(kind).map_or(-1, f)
    };
    // `Player.cs:36103-36105` + `:36283`: `SetArmorEffectVisuals` reads
    // `drawPlayer.head/body/legs`, which `PlayerFrame` sets from the VISIBLE
    // slots (`GetEffectiveArmor(10..12)` first, then `0..2`). Resolve the
    // same visible trio here so a vanity/functional split gates the effects
    // like the C# (the functional `armor` argument alone is wrong).
    let [head_kind, body_kind, legs_kind] = super::player_layers::visible_armor_kinds(player, armor);
    // c13276 — `Player.cs:36233-36270` / `:36283`: `SetArmorEffectVisuals`
    // runs after the werewolf/merman trio overrides.
    let [head, body, legs] = super::player_layers::transformed_armor_slots(
        player,
        [
            slot(head_kind, |d| d.head_slot),
            slot(body_kind, |d| d.body_slot),
            slot(legs_kind, |d| d.leg_slot),
        ],
    );
    let mut flags = (false, false, false, false, false);
    let mut set = |out: bool, forb: bool, shadow: bool, lokis: bool, subtle: bool| {
        flags.0 |= out;
        flags.1 |= forb;
        flags.2 |= shadow;
        flags.3 |= lokis;
        flags.4 |= subtle;
    };
    let set3 = |h: i16, b: i16, l: i16| head == h && body == b && legs == l;
    if set3(111, 73, 62) || set3(134, 95, 79) {
        set(true, false, false, false, true);
    }
    if set3(107, 69, 58) || set3(108, 70, 59) || set3(109, 71, 60) || set3(110, 72, 61) {
        set(false, false, true, false, true);
    }
    if set3(193, 194, 134) {
        set(true, false, false, true, true);
    }
    if set3(200, 198, 142) {
        // `Player.cs:37422-37426`: Stardust armour sets only
        // `armorEffectDrawShadowLokis` + `armorEffectDrawOutlinesForbidden`
        // — the port's Subtle flag added four jitter ghosts the C# never
        // draws.
        set(false, true, false, true, false);
    }
    if set3(171, 177, 112) {
        set(true, false, true, false, false);
    }
    if set3(169, 175, 110) {
        set(false, false, true, false, false);
    }
    if set3(170, 176, 111) {
        set(true, false, false, true, false);
    }
    if set3(189, 190, 130) {
        set(true, false, false, false, false);
    }
    if body == 19 && legs == 18 && matches!(head, 35 | 36 | 37) {
        set(true, false, false, false, false);
    }
    if (body == 24 || body == 229)
        && (legs == 23 || legs == 212)
        && matches!(head, 41 | 42 | 43 | 254 | 255 | 256 | 257 | 258)
    {
        set(true, false, true, false, false);
    }
    if body == 36 && head == 56 {
        set(true, false, false, false, false);
    }
    if body == 67 && legs == 56 && (103..=105).contains(&head) {
        set(false, false, true, false, false);
    }
    if (body == 209 && legs == 159) || set3(5, 5, 5) || set3(74, 48, 44) || set3(76, 49, 45)
        || set3(7, 7, 7) || set3(22, 14, 14)
    {
        set(false, false, true, false, false);
    }
    if body == 17 && legs == 16 && matches!(head, 29 | 30 | 31) {
        set(false, false, true, false, false);
    }
    if (head == 80 || head == 79 || head == 78 || head == 283) && body == 51 && legs == 47 {
        set(false, false, false, false, true);
    }
    // `Player.cs:37473-37477` (this 1.4.6.2 decompile): the armor-slot trio
    // head 4 / body 27 / legs 26 (`ArmorIDs.cs:41/740/1162`:
    // GoldHelmet/FrostBreastplate/FrostLeggings) with THREE effective dyes
    // whose `Item.dye == 30` (`GetEffectiveDye(0..2).dye == 30`) arms the
    // shadow AND the outline. Shader id 30 is the Sky Blue and Black Dye
    // (item 1026, `ItemDef.dye = 30`), NOT the Shadow Dye (2871 = id 56, the
    // old gate). `player.dye_slots[0..2]` is the port's effective armor dye
    // cache (`UpdateDyes`' `c_head/c_body/c_legs` source), so the gate reads
    // the same slots the shader pass does; `registry::get(...).dye` is the
    // `Item.dye` byte `GetShaderIdFromItemId` assigns (`Item.cs:48713`).
    let dye_id = |i: usize| registry::get(player.dye_slots[i]).map_or(0, |d| d.dye);
    if head == 4
        && body == 27
        && legs == 26
        && dye_id(0) == 30
        && dye_id(1) == 30
        && dye_id(2) == 30
    {
        set(true, false, true, false, false);
    }
    // `Player.cs:37445-37452`: the EOC shield trace takes precedence over
    // the `dashDelay < 0` shadow flag (the C# `else if`), and the four
    // dash-mount rows arm their own trails (`:37389-37400`). The port's
    // mount ids map 1:1 to `Mount.Type`.
    if player.eoc_dash <= 0 && player.dash_delay < 0 {
        set(false, false, true, false, false);
    }
    if let Some(m) = player.mount.data().filter(|_| player.mount.is_active()) {
        let vx = player.vx.abs();
        let dash_shadow = match m.id {
            10 => vx > m.dash_speed - m.run_speed / 2.0,
            44 => vx > m.dash_speed - m.run_speed / 4.0,
            45 => vx > m.dash_speed * 0.9,
            // `Player.cs:37385-37388`: `mount.Active && mount.Type == 3 &&
            // velocity.Y != 0f && !SlimeDontHyperJump` arms the shadow. The
            // port's mount id is the `Mount.Type`; only type 3 (the slime
            // mount) carries the row — the 50 slime variant does not.
            3 => {
                // `Player.cs:4111-4121`: SlimeDontHyperJump = mount.Active &&
                // mount.IsConsideredASlimeMount && wetSlime > 0 && !controlJump
                // (mount.Active holds inside this block).
                let slime_dont_hyper_jump = player.mount.is_considered_a_slime_mount()
                    && player.wet_slime > 0
                    && !player.control_jump;
                player.vy != 0.0 && !slime_dont_hyper_jump
            }
            _ => false,
        };
        if dash_shadow {
            set(false, false, true, false, false);
        }
        if m.id == 48 {
            set(true, false, true, false, false);
        }
    }
    // `Player.cs:37410-37413`: the Dead-Cells down-dash arms the shadow.
    if player.is_performing_down_dash() {
        set(false, false, true, false, false);
    }
    // `Player.cs:37508-37513`: stoned/stealthed players clear the outline,
    // shadow and subtle flags (the forbidden/lokis arms stay).
    drop(set);
    if player.stoned || player.stealth != 1.0 {
        flags.0 = false;
        flags.2 = false;
        flags.4 = false;
    }
    // `LegacyPlayerRenderer.cs:300-304`: an invisible player clears the
    // outline, shadow and subtle flags before the afterimage loops (the
    // forbidden/lokis/basilisk/EOC passes stay, as in the C#).
    if player.invis {
        flags.0 = false;
        flags.2 = false;
        flags.4 = false;
    }
    let mut out_ghosts = Vec::new();
    if player.eoc_dash > 0 {
        // `:37445-37448` sets both the EOC shield flag and the 0.5+0.2j
        // alpha copies (`:286-297`), which the velocity trail approximates.
        let n = (player.eoc_dash / 4).min(3);
        for j in 0..n {
            out_ghosts.push(crate::player_dodge_draw::DodgeGhost {
                offset: Vec2::new(
                    -player.vx * (2.0 + j as f32 * 2.0),
                    -player.vy * (2.0 + j as f32 * 2.0),
                ),
                shadow: 0.5 + 0.2 * j as f32,
            });
        }
    }
    let (out, forb, shadow, lokis, subtle) = flags;
    // `Player.cs:37401-37404`: the Basilisk trail arms only while mounted on
    // type 14 above half RunSpeed (the C# flag resets every PlayerFrame,
    // `:36278`); `basilisk_charge` is the copy count alone
    // (`LegacyPlayerRenderer.cs:409`), so a stale charge after dismount must
    // not keep the branch on.
    let basilisk = player
        .mount
        .data()
        .is_some_and(|m| m.id == 14 && player.vx.abs() > player.mount.run_speed() / 2.0);
    if !(out || forb || shadow || lokis || subtle || basilisk) {
        return out_ghosts;
    }
    // `armorEffectDrawOutlines` steps `ghostFade` ±0.075 per draw and the
    // forbidden arm ±0.025 (`LegacyPlayerRenderer.cs:317-405`), one shared
    // state. The port derives each arm from the frame clock (the documented
    // `shadowPos[]`/`ghostFade` approximation) — two separate saws, so the
    // Forbidden pulse no longer rides the 3× faster outline rate.
    let saw = |rate: f32| {
        let phase = ((anim_time * 60.0 * rate) % 1.6) / 1.6;
        let tri = if phase < 0.5 { phase * 2.0 } else { 2.0 - phase * 2.0 };
        0.1 + 0.8 * tri
    };
    let trail = |n: f32| Vec2::new(-player.vx * (2.0 + n * 2.0), -player.vy * (2.0 + n * 2.0));
    if out {
        push_ring(&mut out_ghosts, saw(0.075));
    }
    if forb {
        push_ring(&mut out_ghosts, saw(0.025));
    }
    // `if armorEffectDrawShadowBasilisk { ... } else if armorEffectDrawShadow`
    // (`:407-421`): the basilisk arm suppresses the plain shadow copies.
    if basilisk {
        let n = (player.basilisk_charge * 3.0) as i32;
        for m in 0..n.max(0) {
            out_ghosts.push(crate::player_dodge_draw::DodgeGhost {
                offset: trail(m as f32),
                shadow: 0.5 + 0.2 * m as f32,
            });
        }
    } else if shadow {
        for n in 0..3 {
            out_ghosts.push(crate::player_dodge_draw::DodgeGhost {
                offset: trail(n as f32),
                shadow: 0.5 + 0.2 * n as f32,
            });
        }
    }
    if lokis {
        for n in 0..3 {
            out_ghosts.push(crate::player_dodge_draw::DodgeGhost {
                // `Color.Lerp(shadowPos, position, 0.5)`: the halfway trail.
                offset: trail(n as f32) * 0.5,
                shadow: 0.5 * (1.0 + 0.5 + 0.2 * n as f32),
            });
        }
    }
    if subtle {
        // `LegacyPlayerRenderer.cs:429-436`: 4 copies of
        // `Main.rand.Next(-20, 21) * 0.1` per axis (a per-frame shake). The
        // port reproduces it with the frame-pinned RNG (the `shadowDodgeCount`
        // convention), not the global stream; the stream is shared with the
        // shadow-dodge pair below (`:457`, `:459`) in C# order — subtle's 8
        // draws first, then the 2 `Next(-10, 11)` rolls.
        for _ in 0..4 {
            let jx = rng.next_range(-20, 21) as f32 * 0.1;
            let jy = rng.next_range(-20, 21) as f32 * 0.1;
            out_ghosts.push(crate::player_dodge_draw::DodgeGhost {
                offset: Vec2::new(jx, jy),
                shadow: 0.9,
            });
        }
    }
    out_ghosts
}

/// `DrawPlayer_26_SolarShield` (`:3132`), `DrawPlayer_36_CTG` (`:4053`) and
/// `DrawPlayer_37_BeetleBuff` (`:4132`) all early-return when
/// `drawinfo.shadow != 0`. The CTG/solar layer builders in `player_layers`
/// already check `s.shadow`; `beetle_orb_layers` does not, so the ghost copy
/// filters these parts explicitly. Kept as a helper so the ghost filter is
/// testable without a renderer.
fn retain_ghost_layer(part: super::player_layers::PlayerPart) -> bool {
    !matches!(
        part,
        super::player_layers::PlayerPart::BeetleOrb
            | super::player_layers::PlayerPart::Ctg
            | super::player_layers::PlayerPart::SolarShield
    )
}

/// (`LegacyPlayerRenderer.cs:433-467`): the shadow-dodge pair and the
/// brain-of-confusion ring draw BEFORE the main copy (`:468-475`), each a
/// full `DrawPlayer` at `position + netOffset + offset` with the ghost
/// alpha as the `shadow` parameter. The maths ride `player_dodge_draw`'s
/// pure fns; this fn is their render seam — the ghost copies reuse the
/// live composite assembly at the offset origin, tinted by
/// `GetImmuneAlphaPure`'s `alphaReduction` factor (`Player.cs:54184-54196`:
/// `color *= 1 - shadow`; the port's `immuneAlpha` blink visual is
/// unported, so the `(255 - immuneAlpha)/255` base is 1 and the shimmer
/// term is 0 — recorded deviation, ANALYSIS "The dodge afterimages").
///
/// RNG contract (`:452-453`): ONE `Next(-10,11)` per shadow ghost, the
/// +count copy first. The port pins the stream per frame like the
/// sparkle draws (`Main.rand` is a global stream the port cannot share
/// across passes; the frame-pinned seed keeps two identical runs
/// SHA256-equal). The brain ring is RNG-free.
///
/// The C# calls the step (`:433-448`) inside the same block; the port
/// steps the live field in `App::draw_region` before the render clone
/// (`Player::step_shadow_dodge_draw_counter`), so this fn only READS the
/// stepped counter.
pub(crate) fn draw_dodge_afterimages(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    lookups: &assets::Lookups,
    player: &Player,
    _held: Option<(u16, f32, u16)>,
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    // The frame's pinned seed (the sparkle convention - the caller feeds
    // `frame_count`-derived bits so the alpha rolls replay per frame).
    ghost_seed: u64,
    world: &tr_core::world::World,
    mouse_text_color: u8,
) -> u32 {
    let mut ghosts: Vec<crate::player_dodge_draw::DodgeGhost> = Vec::new();
    // F6-22 — the `armorEffectDraw*` families (`LegacyPlayerRenderer.cs:
    // 286-436`). The C# reads `shadowPos[]` (a 3-slot position history the
    // sim keeps); the port has no history field, so the trail offsets reuse
    // `-velocity * (2 + n*2)` (the `DrawGhost` convention) — a documented
    // approximation. The ghost fade is the deterministic `global_time` saw
    // (the C# steps `ghostFade` ±0.075 outlines / ±0.025 forbidden per draw).
    // One frame-pinned stream for the whole afterimage block, as C# shares one
    // `Main.rand` across the subtle shake (`:429-436`, 8 draws) and the
    // shadow-dodge pair (`:453-460`, 2 draws); the stream order is C#
    // (outlines -> ... -> subtle -> shadow dodge -> brain).
    let mut rng = tr_core::unified_random::UnifiedRandom::new(ghost_seed as i32);
    ghosts.extend(armor_effect_ghosts(player, armor, anim_time, &mut rng));
    if player.shadow_dodge_count > 0.0 {
        if let Some(pair) = crate::player_dodge_draw::shadow_dodge_ghosts(
            player.shadow_dodge_count,
            &mut rng,
        ) {
            ghosts.extend(pair);
        }
    }
    ghosts.extend(crate::player_dodge_draw::brain_dodge_ghosts(
        player.brain_of_confusion_dodge_animation_counter,
    ));
    if ghosts.is_empty() {
        return 0;
    }
    let mut quads = 0;
    // `LegacyPlayerRenderer.DrawPlayer` (`:296/457/459/471`) reuses the SAME
    // `drawPlayer` for every copy and only moves the `position` argument, so
    // the port clones once and shifts `x/y` per ghost instead of deep-cloning
    // `Player` for each one (~20+ copies per frame).
    let mut copy = player.clone();
    // `LegacyPlayerRenderer.DrawPlayerFull` (`:264-269`) selects
    // `MountedSamplerState` once per player batch from the live player, so the
    // ghost copies of a mounted rotating player share that sampler.
    let mounted_rotating = player.mount.is_active() && player.full_rotation != 0.0;
    // The hair/eyebrella light samples stay on the live player's raw position
    // (`Player.cs:56617`: `drawPlayer.position` is never moved by the ghost).
    let raw_hair_tiles = Some(hair_cloud_light_tiles(player));
    for g in ghosts {
        copy.x = player.x + g.offset.x;
        copy.y = player.y + g.offset.y;
        // The ghost is a full `DrawPlayer` at the offset position with the
        // ghost's shadow as the `DrawPlayer` shadow argument
        // (`LegacyPlayerRenderer.cs:296/457/459/471`: `0.5+0.2j`, the
        // brain-ring lerp, the armour `0.5+0.2n`/saw fades). The composite
        // assembly runs unchanged: its shadow-gated layers early-return on
        // `shadow != 0`/`== 0` (`PlayerDrawLayers.cs:248,262,282,351,389,
        // 682,2675,3132,4053,4159`) and `assemble_layers`'s `apply_shadow`
        // applies `GetImmuneAlphaPure`'s `1 - shadow` to every layer colour
        // (`PlayerDrawSet.cs:441-455`), so no separate manual tint is needed.
        // `PlayerDrawLayers.cs:3089`/`:4009`: `shadow != 0` suppresses the
        // held item, so the ghost copies pass an empty hand.
        let mut layers = player_draw_layers_with_shadow(
            assets, lookups, &copy, None, armor, light, style, anim_time, g.shadow,
            player.misc_counter, mouse_text_color, world, raw_hair_tiles,
        );
        // `DrawPlayer_36_CTG` (`:4053`), `DrawPlayer_26_SolarShield` (`:3132`)
        // and `DrawPlayer_37_BeetleBuff` (`:4132`) all early-return on
        // `shadow != 0`. The CTG/solar builders already check `s.shadow`; the
        // Beetle orb builder does not (its own file), so the retain is the
        // portable expression of the `:4132` gate.
        layers.retain(|l| retain_ghost_layer(l.part));
        quads += push_layers(r, &layers, camera, zoom, screen, mounted_rotating);
    }
    quads
}

/// `LegacyPlayerRenderer.DrawGhost` (`LegacyPlayerRenderer.cs:525-526`):
/// `GetImmuneAlpha(Lighting.GetColor(tx, ty, new Color(mtc/2 + 100, ...)), shadow)`
/// followed by the `immuneAlpha.A *= 1 - Math.Max(0.5, shadow - 0.5)` cut.
/// The 3-arg `Lighting.GetColor` returns
/// `new Color(engineColor * oldColor.ToVector3())` (`Lighting.cs:208`):
/// `ToVector3` drops the old alpha and the `Color(Vector3)` ctor sets
/// `A = 255`, so the `mouseTextColor` base multiplies RGB ONLY;
/// `GetImmuneAlpha` (`Player.cs:54879-54901`) then scales all four channels
/// by `num = (255 - immuneAlpha) / 255` (`* (1 - shadow)` when
/// `alphaReduction > 0`).
fn ghost_color(
    light: [f32; 3],
    mouse_text_color: u8,
    immune_alpha: i32,
    shadow: f32,
) -> [f32; 4] {
    let base = (mouse_text_color / 2).saturating_add(100) as f32 / 255.0;
    let scale = if immune_alpha > 125 {
        0.0
    } else {
        let mut s = (255 - immune_alpha) as f32 / 255.0;
        if shadow > 0.0 {
            s *= 1.0 - shadow;
        }
        s
    };
    // `immuneAlpha.A = (byte)((float)(int)immuneAlpha.A * (1f - Math.Max(0.5f, shadow - 0.5f)))`.
    let a = scale * (1.0 - (shadow - 0.5).max(0.5));
    [
        light[0] * base * scale,
        light[1] * base * scale,
        light[2] * base * scale,
        a,
    ]
}

/// `LegacyPlayerRenderer.DrawGhost` (`:514-524`) + `DrawPlayerFull`'s ghost
/// arm (`:274-281`): the hardcore ghost draws the `Images/Ghost` sheet's
/// `ghostFrame` row (4 rows), flipped when facing left, tinted by the centre
/// tile's light lifted to `mouseTextColor/2 + 100` (byte saturating — the
/// vanilla `Color` ctor clamps), through `GetImmuneAlpha`
/// (`Player.cs:54162-54181`: `(255 - immuneAlpha)/255`, the shadow's
/// `1 - alphaReduction` scale, transparent past 125). The three velocity
/// trail copies (`position - velocity*(2 + i*2)`, shadow `0.5 + 0.2*i`) draw
/// first with the alpha's `(1 - max(0.5, shadow - 0.5))` cut, then the body.
/// The XNA origin is the frame centre — the top-left lands at
/// `(int)(pos + frame/2) - frame/2`; the port snaps the same world pixels.
/// `shimmerTransparency` has no port field (S1-E-16) — its arms read 0.
pub(crate) fn draw_ghost(
    r: &mut SpriteRenderer,
    atlas: &Atlas,
    player: &Player,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    mouse_text_color: u8,
) -> u32 {
    let Some(rect) = atlas.sheet("Ghost") else {
        return 0;
    };
    let fw = rect.width as f32;
    let fh = rect.height as f32 / 4.0;
    let row = player.ghost_frame.clamp(0, 3) as u32;
    let uv = [
        rect.x as f32 / atlas.width as f32,
        (rect.y as f32 + row as f32 * fh) / atlas.height as f32,
        (rect.x as f32 + fw) / atlas.width as f32,
        (rect.y as f32 + (row as f32 + 1.0) * fh) / atlas.height as f32,
    ];
    let uv = flip_uv(uv, player.facing != 1);
    // The tint: `Lighting.GetColor(centre tile, new Color(mtc/2 + 100, ...))`
    // — the byte ctor saturates at 255; the light multiplies it per channel.
    // The 3-arg `GetColor` applies no `GlobalBrightness` (`Lighting.cs:198-205`),
    // hence `shade_plain` (F2).
    let (cx, cy) = player.center();
    let (tx, ty) = ((cx / TILE_PX) as i32, (cy / TILE_PX) as i32);
    let l = style.shade_plain(light.get(tx, ty), tx, ty, anim_time);
    let mut quads = 0;
    let mut push = |pos: [f32; 2], shadow: f32| {
        let color = ghost_color(l, mouse_text_color, player.immune_alpha, shadow);
        if color[3] <= 0.0 {
            return;
        }
        // The XNA centre-origin draw: top-left = (int)(pos + frame/2) - frame/2.
        let tl = [
            (pos[0] + fw * 0.5).trunc() - fw * 0.5,
            (pos[1] + fh * 0.5).trunc() - fh * 0.5,
        ];
        r.push_sprite(snap_to_screen(tl, camera, zoom, screen), [fw, fh], uv, color);
        quads += 1;
    };
    // `DrawPlayerFull`'s trail (`:276-280`): three copies behind the velocity.
    for i in 0..3 {
        let back = 2.0 + i as f32 * 2.0;
        push(
            [player.x - player.vx * back, player.y - player.vy * back],
            0.5 + 0.2 * i as f32,
        );
    }
    push([player.x, player.y], 0.0);
    quads
}

/// The 40x56 preview stacks' top-lefts for [`draw_player_preview`]:
/// `(body, torso/back-arm/front-arm)`. `DrawPlayer_ScaleDrawData`
/// (`PlayerDrawLayers.cs:4251-4265`) pivots on
/// `C = Position + Size * (0.5, 1)` (`Player.cs:56765-56766`) and XNA scales
/// the origin too, so the untransformed 40x56 top-left is
/// `C + (dataPos - C) * s - origin * s = pos + (10 - 20s, 42 - 52s)`
/// (`dataPos = pos + (10, 18)`, `origin = bodyVect = (20, 28)`,
/// `PlayerDrawSet.cs:1757`). The composite `OffsetsPlayerHeadgear - 2` shift
/// (`PlayerDrawLayers.cs:1259-1261`) is unscaled data and therefore scales by
/// `s`; `GetCompositeOffset_BackArm` / `_FrontArm` (`:4208-4216`) are added
/// to BOTH position and origin (`:1267-1272`, `:1313-1316`, `:3702-3705`)
/// and cancel at rotation 0, so the torso and both arm stacks share `torso`
/// at every scale. c2099 (a16-002).
fn preview_stack_positions(pos: [f32; 2], scale: f32, body: u32) -> ([f32; 2], [f32; 2]) {
    let body_pos = ui::char_creation::preview_body_top_left(pos, scale);
    let torso_pos = [
        body_pos[0],
        body_pos[1] + headgear_composite_shift(body) * scale,
    ];
    (body_pos, torso_pos)
}

/// `Main.PlayerRenderer.DrawPlayer` in UI space (`UICharacter.cs:118`): the
/// existing frame-UV machinery of [`draw_player`] at a fixed screen rect,
/// full-white light (the preview is unlit), the draft's colours, `scale` =
/// `UICharacter._characterScale` (1.5 creation / 1.0 card), `frame_row` =
/// `UICharacter`'s animation row (0 static, `ui::char_creation::
/// animated_frame_row(time)` animated, `:85-95`). `pos` is
/// `GetPlayerPosition`'s hitbox anchor (`UICharacter.cs:122-130` — the port's
/// `preview_anchor`); the 40x56 art box rides the hitbox through the C#
/// `DrawPlayer_ScaleDrawData` pivot (`pos + (10 - 20s, 42 - 52s)`, equal to
/// the world's `(-10, -10)` at s = 1 — see
/// [`crate::ui::char_creation::preview_body_top_left`]). The preview faces right —
/// `PreparePreview_Main`'s `direction = 1` (`UICharacterCreation.cs:616`).
///
/// The caller passes the variant's own [`PlayerAssets`] (`ui::char_creation::
/// variant_player_assets`) — the world draw ([`draw_player`]) resolves the
/// same chain itself for `player.skinVariant != 0`. `hair_style` selects the
/// `Player_Hair_{hair+1}` strip. `female` selects
/// the +2 composite row (`PlayerDrawSet.cs:2040-2042`) for a caller that does
/// hold a female sheet; the base `Player_0_*` set is variant 0 (male), so the
/// char-select card passes `false`.
pub(crate) fn draw_player_preview(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    pos: [f32; 2],
    scale: f32,
    frame_row: u32,
    colors: &ui::char_creation::PreviewColors,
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

    // `DrawPlayer_ScaleDrawData` (`PlayerDrawLayers.cs:4251-4265`) scales the
    // whole DrawData cache around `C = Position + Size * (0.5, 1)` — the
    // 40x56 art top-left is `pos + (10 - 20s, 42 - 52s)` at every scale
    // ([`preview_stack_positions`]; the s = 1 card preview is unchanged).
    let body = frame_row;
    let (body_pos, torso_pos) = preview_stack_positions(pos, scale, body);
    let size = [40.0 * scale, 56.0 * scale];
    // `PlayerDrawSet.CreateCompositeData` forces `usesCompositeTorso = true`
    // for the fresh player (`PlayerDrawSet.cs:1916-1926`, `body = 0`): the
    // torso is a 9x4 composite sheet, not the bodyFrame strip. Sampling cell
    // (0,0) twice for the torso/undershirt (the old path) put the chest
    // garment on the wrong layer (BUG-15).
    let (torso_cell, front_shoulder_cell, back_shoulder_cell, front_arm, back_arm) =
        composite_preview_cells(female, body);
    // `GetCompositeOffset_BackArm` = (6, 2) and `_FrontArm` = (-5, 0)
    // (`PlayerDrawLayers.cs:4208-4216`, X-mirrored by `direction`) are added
    // to BOTH the draw position and the origin (`:1267-1272`, `:1313-1316`,
    // `:3702-3705`), so at rotation 0 they cancel under `ScaleDrawData`
    // (position scaled around C, origin placed `origin * scale`): the arm
    // stacks share the torso's top-left at every scale. The preview faces
    // right, so the X mirror is 1 (`PreparePreview_Main`'s `direction = 1`,
    // `UICharacterCreation.cs:616`).
    let back_pos = torso_pos;
    let front_pos = torso_pos;
    let mut quads = 0;
    // K4-4 — `DrawPlayer_01_BackHair` (`PlayerDrawLayers.cs:191-209`): a
    // `backHairDraw` style (Player.cs:16913-16918) draws its full 54-px strip
    // BEHIND the body; the front fringe is cropped to 26 px (`PlayerDrawSet.cs:
    // 1770-1788`). The preview faces right and has no head gear, so the
    // `head == -1` branch picks the primary hair texture.
    let preview_hair = assets
        .hair_styles
        .get(hair_style.max(0) as usize)
        .copied()
        .flatten()
        .or(assets.hair);
    let hair_set = hair_settings(-1, -1, -1, hair_style);
    // `PlayerDrawHeadSet.cs:186` (`GetHairDrawOffset`) + `Player.cs:4538-4550`
    // + `PlayerDrawHeadLayers.cs:100/251/393`: both hair layers add
    // `hairOffset` (style 163 `(0,-2)` without hat-hair, 164 `(-2,0) * dir`);
    // the preview faces right (`direction = 1`), and the offset scales with
    // the preview (`DrawPlayer_ScaleDrawData`).
    let hair_off = hair_draw_offset(hair_style, hair_set.hat_hair, 1.0, 1.0);
    let hair_pos = [
        body_pos[0] + hair_off[0] * scale,
        body_pos[1] + hair_off[1] * scale,
    ];
    if let Some(tex) = preview_hair.as_ref() {
        if hair_set.back_hair_draw && !hair_set.hide_hair {
            let uv = flip_uv(hair_uv(tex, body), false);
            r.push_ui_sprite(hair_pos, [40.0 * scale, 54.0 * scale], uv, hair);
            quads += 1;
        }
    }
    let frame_uv = |t: Option<&BgTex>, row: u32| t.map(|t| player_frame_uv(t, row));
    let cell_uv = |t: Option<&BgTex>, cell: (u32, u32)| {
        t.map(|t| player_cell_uv(t, cell.0, cell.1))
    };
    // Takes the renderer and counter as arguments: the hair push below needs
    // `r` directly, and a capturing closure would keep it borrowed.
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

    // `DrawPlayer_12_Skin_Composite` (`PlayerDrawLayers.cs:1211-1257`): torso
    // skin, then the leg skin, then the back-arm stack
    // (`_BackArmShirt`, `:1260-1393`). `assets.undershirt` is part 5
    // (`Hands`, the arm under-skin, skin-tinted); the under-shirt SLEEVE is
    // part 8 (`under_arm`) and the shirt sleeve part 13 (`arm_shirt`).
    part(r, &mut quads, assets.torso.as_ref(), cell_uv(assets.torso.as_ref(), torso_cell), skin, torso_pos);
    part(r, &mut quads, assets.legs.as_ref(), frame_uv(assets.legs.as_ref(), body), skin, body_pos);
    part(r, &mut quads, assets.arm.as_ref(), cell_uv(assets.arm.as_ref(), back_arm), skin, back_pos);
    part(r, &mut quads, assets.undershirt.as_ref(), cell_uv(assets.undershirt.as_ref(), back_arm), skin, back_pos);
    part(r, &mut quads, assets.under_arm.as_ref(), cell_uv(assets.under_arm.as_ref(), back_arm), undershirt, back_pos);
    part(r, &mut quads, assets.arm_shirt.as_ref(), cell_uv(assets.arm_shirt.as_ref(), back_arm), shirt, back_pos);
    // `DrawPlayer_13_Leggings` / `14_Shoes` (`:1412`, `:1709`): legFrame
    // strips, no composite shift.
    part(r, &mut quads, assets.pants.as_ref(), frame_uv(assets.pants.as_ref(), body), pants, body_pos);
    part(r, &mut quads, assets.shoes.as_ref(), frame_uv(assets.shoes.as_ref(), body), shoes, body_pos);
    // `DrawPlayer_17_TorsoComposite` (`:1937-1989`): with no chest armor the
    // shirt sandwich is part 4 (`PlayerTextureID.Undershirt`, `Player_0_4`)
    // plus part 6 (`Shirt`, `Player_0_6`) at the back-shoulder cell and again
    // at the torso cell. THIS is the chest garment, drawn AFTER the legs.
    part(
        r,
        &mut quads,
        assets.torso_undershirt.as_ref(),
        cell_uv(assets.torso_undershirt.as_ref(), back_shoulder_cell),
        undershirt,
        torso_pos,
    );
    part(r, &mut quads, assets.shirt.as_ref(), cell_uv(assets.shirt.as_ref(), back_shoulder_cell), shirt, torso_pos);
    part(
        r,
        &mut quads,
        assets.torso_undershirt.as_ref(),
        cell_uv(assets.torso_undershirt.as_ref(), torso_cell),
        undershirt,
        torso_pos,
    );
    part(r, &mut quads, assets.shirt.as_ref(), cell_uv(assets.shirt.as_ref(), torso_cell), shirt, torso_pos);
    // `DrawPlayer_21_Head` (`:2036-2475`): head, eye whites, eyes, hair. The
    // torso sandwich's `torsoOffset` is 0 for the standing preview.
    part(r, &mut quads, assets.head.as_ref(), frame_uv(assets.head.as_ref(), body), skin, body_pos);
    part(r, &mut quads, assets.eye_whites.as_ref(), frame_uv(assets.eye_whites.as_ref(), body), eye_white, body_pos);
    part(r, &mut quads, assets.eyes.as_ref(), frame_uv(assets.eyes.as_ref(), body), eye, body_pos);
    // The hair rides its own trimmed frame (`PlayerDrawSet.cs:1770-1786`:
    // `Height -= 2`, `Y -= 336` = six body rows up) — the preview animates rows
    // 6..19 (`ui::char_creation::animated_frame_row`), which the body row would
    // map straight past `Player_Hair_*`'s 14 rows. A `backHairDraw` style crops
    // the FRONT fringe to 26 px (K4-4): the rest already drew behind the body.
    if let Some(tex) = preview_hair.as_ref() {
        let hair_h = if hair_set.back_hair_draw { 26.0 } else { 54.0 };
        let uv = flip_uv(hair_uv_height(tex, body, hair_h), false);
        r.push_ui_sprite(hair_pos, [40.0 * scale, hair_h * scale], uv, hair);
        quads += 1;
    }
    // `DrawPlayer_28_ArmOverItemComposite` (`:3713-3715`, `:3784-3826`): with
    // no armour the source loop runs `j = 0..1` with
    // `num2 = compShoulderOverFrontArm ? 1 : 0` / `num3 = !compShoulderOverFrontArm
    // ? 1 : 0`. `compShoulderOverFrontArm` defaults true (`PlayerDrawSet.cs:1937`;
    // rows 1/2/5 clear it, `:1966-1988`), so for the preview rows (0 and 6..19)
    // `j = 0` emits the front-ARM stack first and `j = 1` paints the
    // front-SHOULDER stack over it. c2101 (a16-028).
    let front_arm_stack = |r: &mut SpriteRenderer, quads: &mut u32| {
        part(r, quads, assets.arm.as_ref(), cell_uv(assets.arm.as_ref(), front_arm), skin, front_pos);
        part(r, quads, assets.under_arm.as_ref(), cell_uv(assets.under_arm.as_ref(), front_arm), undershirt, front_pos);
        part(r, quads, assets.arm_shirt.as_ref(), cell_uv(assets.arm_shirt.as_ref(), front_arm), shirt, front_pos);
        part(r, quads, assets.shirt.as_ref(), cell_uv(assets.shirt.as_ref(), front_arm), shirt, front_pos);
    };
    let front_shoulder_stack = |r: &mut SpriteRenderer, quads: &mut u32| {
        part(r, quads, assets.arm.as_ref(), cell_uv(assets.arm.as_ref(), front_shoulder_cell), skin, torso_pos);
        part(r, quads, assets.under_arm.as_ref(), cell_uv(assets.under_arm.as_ref(), front_shoulder_cell), undershirt, torso_pos);
        part(r, quads, assets.arm_shirt.as_ref(), cell_uv(assets.arm_shirt.as_ref(), front_shoulder_cell), shirt, torso_pos);
        part(r, quads, assets.shirt.as_ref(), cell_uv(assets.shirt.as_ref(), front_shoulder_cell), shirt, torso_pos);
    };
    if shoulder_over_front_arm(body) {
        front_arm_stack(r, &mut quads);
        front_shoulder_stack(r, &mut quads);
    } else {
        front_shoulder_stack(r, &mut quads);
        front_arm_stack(r, &mut quads);
    }
    quads
}

/// `Player.GetFaceDrawOffset` (`Player.cs:4552-4641`) — the map head layers'
/// face nudge (the `PlayerDrawHeadLayers` copy; `player_layers::face_draw_offset`
/// is private to that module). The C# helper already multiplies each term by
/// `Directions`, and every `PlayerDrawHeadLayers` caller (`:77`, `:413`,
/// `:423`, `:433`) multiplies by `Directions` a second time, so the net factor
/// is `(dir², grav²) = (1, 1)`: the map-head offset is absolute (never
/// facing-mirrored); the world draw (`PlayerDrawLayers.cs:2707`) keeps the
/// single-`Directions` copy in `player_layers::face_draw_offset`.
fn map_face_draw_offset(face: i16, head: i16) -> [f32; 2] {
    let mut off = [0.0f32, 0.0];
    match face {
        1 | 6 | 8 | 9 => match head {
            268 => off[1] += 6.0,
            270 => off[0] += 8.0,
            _ => {}
        },
        19 => off[1] -= 6.0,
        22 => {
            if head == 283 {
                off[0] += 2.0;
            } else if matches!(
                head,
                3 | 7 | 8 | 9 | 17 | 32 | 49 | 61 | 66 | 70 | 78 | 83 | 86 | 89 | 101
                    | 103 | 104 | 105 | 109 | 110 | 111 | 117 | 120 | 122 | 134 | 152 | 160
                    | 171 | 176 | 177 | 189 | 204 | 237 | 256 | 282
            ) {
                off[1] -= 2.0;
            } else if matches!(head, 37 | 98 | 149) {
                off[1] -= 4.0;
            } else if head == 269 {
                off[1] -= 6.0;
            } else if matches!(head, 119 | 129 | 132 | 135 | 172 | 214 | 240) {
                off[0] += 2.0;
                off[1] -= 2.0;
            } else if head == 275 {
                off[1] += 2.0;
            }
        }
        _ => {}
    }
    off
}

/// `Player.GetFaceHeadOffsetFromHelmet` (`Player.cs:4877-4894`).
fn map_face_head_offset(head: i16, face_head: i16, dir: f32) -> [f32; 2] {
    let mut v = [0.0f32, 0.0];
    if matches!(face_head, 10 | 11 | 12 | 13 | 15 | 16 | 17 | 18) {
        match head {
            20 | 221 => v = [0.0, -2.0],
            196 => v = [2.0, 0.0],
            _ => {}
        }
    }
    [v[0] * dir, v[1]]
}

/// `Player.GetHelmetOffsetAddonFromFaceHead` (`Player.cs:4686-4731`): the
/// face-head addon `GetHelmetDrawOffset` always adds (including `minimap: true`).
fn map_helmet_face_head_addon(head: i16, face_head: i16, dir: f32) -> [f32; 2] {
    let mut v = [0.0f32, 0.0];
    if matches!(face_head, 10 | 11 | 12 | 13 | 15 | 16 | 17 | 18) {
        match head {
            16 | 21 | 24 | 65 | 67 | 94 | 95 | 96 | 159 | 222 | 231 | 250 => v = [2.0, 0.0],
            59 | 64 | 106 | 138 | 181 | 220 => v = [0.0, -2.0],
            26 | 51 | 60 | 81 | 289 => v = [2.0, -2.0],
            97 => v = [-2.0, 0.0],
            117 => v = [-4.0, 0.0],
            _ => {}
        }
    }
    [v[0] * dir, v[1]]
}

/// `Player.GetBeardDrawOffset(minimap: true)` (`Player.cs:4822-4850`): the
/// helmet addon only (the mount addon is skipped for the minimap head).
fn map_beard_draw_offset(head: i16, dir: f32) -> [f32; 2] {
    let x = match head {
        165 => 8.0,
        146 | 148 | 150 | 152 => 2.0,
        _ => 0.0,
    };
    [x * dir, 0.0]
}

/// `ArmorIDs.Head.Sets.PreventBeardDraw` (`ArmorIDs.cs`).
const MAP_PREVENT_BEARD_DRAW: &[i16] = &[
    118, 119, 107, 129, 127, 125, 136, 162, 168, 210, 213, 28, 135, 31, 17, 261, 169, 186, 47,
    22, 105, 102, 120, 137, 199, 207, 260, 132, 155, 179, 108, 153, 164, 172, 208, 241, 271,
    48, 154, 188, 187, 209, 46, 123, 269, 185, 276,
];

/// `ArmorIDs.Beard.Sets.UseHairColor` (`ArmorIDs.cs:2321`).
const MAP_BEARD_USE_HAIR_COLOR: &[i16] = &[2, 3, 4];

/// The visible `Player.beard` slot (`Player.UpdateVisibleAccessories`,
/// `Player.cs:36916-37304`): the last visible accessory's `beardSlot`.
fn map_visible_beard(player: &Player) -> i16 {
    let mut beard = -1i16;
    let mut apply = |kind: u16, out: &mut i16| {
        if let Some(item) = crate::registry::get(kind) {
            if item.beard_slot > 0 {
                *out = item.beard_slot;
            }
        }
    };
    for i in 3..10usize {
        if !player.is_item_slot_unlocked_and_usable(i) || player.hide_visible_accessory[i] {
            continue;
        }
        if player.equipped[i] != 0 {
            apply(player.equipped[i], &mut beard);
        }
    }
    for j in 13..20usize {
        if !player.is_item_slot_unlocked_and_usable(j) {
            continue;
        }
        if player.equipped[j] != 0 {
            apply(player.equipped[j], &mut beard);
        }
    }
    beard
}

/// A packed sheet as [`BgTex`] via the renderer's sheet table (the draw-time
/// twin of `ui::char_creation::sheet_tex`; `Acc_Beard_n` has no `PlayerAssets`
/// field).
fn map_sheet_tex(r: &SpriteRenderer, name: &str) -> Option<BgTex> {
    let uv = *r.sheets.get(name)?;
    let (aw, ah) = (r.atlas_size.0 as f32, r.atlas_size.1 as f32);
    Some(BgTex {
        uv,
        w: (uv[2] - uv[0]) * aw,
        h: (uv[3] - uv[1]) * ah,
    })
}

/// The map head's target-local top-left (`BoringSetup` Position `(42-6,
/// 42-4-HeightMapOffset)` then `-bodyFrameW/2 + width/2`, `height - bodyFrameH
/// + 4`): `(26, 28 - HeightMapOffset)` in the 84x84 target, i.e. `(-16,
/// -14 - HeightMapOffset)` relative to the `(42, 42)` centre (`PlayerDrawHeadSet.cs:
/// 147-155`).
fn map_head_base_local(height_map_offset: i32) -> [f32; 2] {
    [-16.0, -14.0 - height_map_offset as f32]
}

/// Push one `PlayerDrawHeadLayers` quad: the frame row is always 0
/// (`bodyFrameMemory.Y = 0`, `PlayerDrawHeadSet.cs:148-149`) with an explicit
/// `HairFrame`/`bodyFrame` height (55 or 56, 53 for tall head 158).
fn map_push_layer(
    layers: &mut Vec<([f32; 4], [f32; 2], [f32; 2], [f32; 4])>,
    tex: Option<&BgTex>,
    height: f32,
    at: [f32; 2],
    color: [f32; 4],
    flip: bool,
) {
    if let Some(tex) = tex {
        layers.push((
            flip_uv(hair_uv_height(tex, 0, height), flip),
            at,
            [40.0, height],
            color,
        ));
    }
}

/// Push one `PlayerDrawHeadLayers` quad at an explicit source frame row and
/// width: the special head routines (`CapricornMask`, `RabbitOrder`,
/// `BadgersHat`, `DeadCellsBeheadedHead`) read multi-frame `Armor_Head` strips
/// (`Texture2D.Frame(1, n, 0, row)`, one 56-px frame per row) and/or widen the
/// source rect (`HairFrame.Width += 2` for the Capricorn mask).
#[allow(clippy::too_many_arguments)]
fn map_push_frame(
    layers: &mut Vec<([f32; 4], [f32; 2], [f32; 2], [f32; 4])>,
    tex: Option<&BgTex>,
    row: u32,
    width: f32,
    height: f32,
    at: [f32; 2],
    color: [f32; 4],
    flip: bool,
) {
    if let Some(tex) = tex {
        let mut uv = hair_uv_height(tex, row + 6, height);
        if (tex.w - width).abs() > 0.5 {
            uv[2] = uv[0] + (uv[2] - uv[0]) * (width / tex.w);
        }
        layers.push((flip_uv(uv, flip), at, [width, height], color));
    }
}

/// `Main.MapPlayerRenderer.DrawPlayerHead` (`Main.cs:55954`): the local player's
/// 84x84 head icon for the fullscreen map.
///
/// This engine has no render targets, so the `PlayerHeadDrawRenderTargetContent`
/// composite (`BoringSetup` + `PlayerDrawHeadLayers` 00..08, c2102) and the
/// `AnOutlinedDrawRenderTargetContent` black/border rings are reproduced by
/// pushing the same quads straight into the screen-space `ui` range (drawn after
/// `map`/`map_back`, matching vanilla's frame → tiles → head order).
///
/// `pos` is the icon **centre** (`head_icon_pos`). The target is blitted centred
/// with origin `(42, 42)` (`MapHeadRenderer.cs:50`), and the head frame sits at
/// target-local `(26, 28 - HeightMapOffset)` (`PlayerDrawHeadSet.cs:147-155`), so
/// its screen top-left is `pos + ([-16, -14 - HeightMapOffset]) * scale` and its
/// base size is `[40, 56] * scale`. `scale` is `Main.UIScale` (the applied value,
/// `Settings::applied_ui_scale`). `border` is `Main.GetPlayerHeadBordersColor`
/// (White in singleplayer).
///
/// `_alpha` is `DrawPlayerHead`'s opacity argument; the C# 1.4.6.2
/// `MapHeadRenderer.DrawPlayerHead` ignores it and blits the cached target with
/// `Color.White` (`MapHeadRenderer.cs:39-53`), so no quad is faded here.
///
/// Residual approximations: hair-dye shaders are not reproduced; the head-265
/// Badgers Hat omits the `GlobalTimeWrappedHourly` row-3 blink; the head-271
/// TV screen has no world state for `NPC.AnyDanger`, the Corrupt/Crimson
/// zones and the town/party/lantern flags; beard visibility skips the
/// accessory compatibility gate. The special heads 259/265/270/282 and the
/// 109 Extra[276] / 271 GlowMask[309] layers are emitted.
pub(crate) fn draw_player_map_icon(
    r: &mut SpriteRenderer,
    assets: &PlayerAssets,
    player: &Player,
    pos: [f32; 2],
    scale: f32,
    border: [f32; 4],
    _alpha: f32,
) -> u32 {
    // `PlayerDrawHeadSet.cs:129-133` (`BoringSetup`): the LIVE appearance
    // colours — `colorHead = skinColor`, `colorEyes = eyeColor`,
    // `colorHair = GetHairColor(useLighting: false)` — not the stock
    // creation defaults. The icon is unlit (`MapHeadRenderer.cs:50` blits
    // with `Color.White`), so no tile-light multiply.
    let byte = |c: u8| c as f32 / 255.0;
    let skin = [
        byte(player.skin_color[0]),
        byte(player.skin_color[1]),
        byte(player.skin_color[2]),
        1.0,
    ];
    let eye_white = [1.0, 1.0, 1.0, 1.0];
    let eye = [
        byte(player.eye_color[0]),
        byte(player.eye_color[1]),
        byte(player.eye_color[2]),
        1.0,
    ];
    let hair = [
        byte(player.hair_color[0]),
        byte(player.hair_color[1]),
        byte(player.hair_color[2]),
        1.0,
    ];
    let armor_white = [1.0, 1.0, 1.0, 1.0];
    let black = [0.0, 0.0, 0.0, 1.0];
    // `PlayerDrawHeadSet.cs:142-146`: `direction < 0` flips horizontally.
    let flip = player.facing < 0;
    let dir = if player.facing < 0 { -1.0 } else { 1.0 };
    // `TextureAssets.PlayerHair[hair]`/`PlayerHairAlt[hair]`; the style-0
    // `assets.hair`/`hair_alt` are the fallbacks.
    let hair_tex = assets
        .hair_styles
        .get(player.hair.max(0) as usize)
        .copied()
        .flatten()
        .or(assets.hair);
    let hair_alt_tex = assets
        .hair_alt_styles
        .get(player.hair.max(0) as usize)
        .copied()
        .flatten()
        .or(assets.hair_alt);

    // The worn head / face slots the draw reads (`Player.head`/`face`/`faceHead`
    // resolved like the world draw): the effective armor trio, `visible_accessory_slots`
    // for faceFlower/faceMask, and `PlayerFrame`'s `OverrideHelmet` block
    // (`Player.cs:36310-36328`).
    let armor_kinds = super::player_layers::visible_armor_kinds(
        player,
        [player.equipped[0], player.equipped[1], player.equipped[2]],
    );
    let mut head = registry::get(armor_kinds[0]).map_or(-1, |d| d.head_slot);
    let acc = super::player_layers::visible_accessory_slots(player);
    let mut face = player.face;
    let mut face_head = player.face_head;
    if head > 0 && face > 0 && (head != 287 || face != 23) {
        if crate::id_tables::FACE_OVERRIDE_HELMET.contains(&(face as i32)) {
            head = -1;
            face_head = -1;
        } else if !crate::id_tables::FACE_DRAW_IN_UNDER_HAIR.contains(&(face as i32)) {
            face = -1;
        }
    }
    let face_head = alt_face_head(head, face_head);
    let face_mask = acc.face_mask;
    let face_flower = acc.face_flower;
    let beard = map_visible_beard(player);

    // `PlayerDrawHeadSet.cs:185-191`: hair settings (the 5th out is the
    // `drawsBackHairWithoutHeadgear` set the source names
    // `helmetIsOverFullHair`), the hair/helmet offsets and the tall/normal hat
    // classification. `HairFrame` (`:82-90`) is `bodyFrameMemory` with
    // `Height--` = 55; `hairFrame.Y -= 336` clamps to row 0 (`:94-99`).
    let hs = hair_settings(head, face, face_head, player.hair);
    let hair_offset = hair_draw_offset(player.hair, hs.hat_hair, player.facing as f32, player.grav_dir);
    let mut helmet_offset = helmet_draw_offset(head, player.hair, player.facing as f32);
    let addon = map_helmet_face_head_addon(head, face_head, dir);
    helmet_offset[0] += addon[0];
    helmet_offset[1] += addon[1];
    let helmet_is_tall = matches!(head, 14 | 56 | 158);
    let helmet_is_over_full_hair = hs.draws_back_hair_without_headgear;
    let helmet_is_normal = !helmet_is_tall
        && !helmet_is_over_full_hair
        && head > 0
        && head < crate::id_tables::ARMOR_HEAD_COUNT as i16
        && head != 28;

    // Target-local top-left relative to the 84x84 target centre `(42, 42)`.
    let base = map_head_base_local(player.height_map_offset());
    let hair_pos = [
        base[0] + hair_offset[0],
        base[1] + hair_offset[1],
    ];
    let helmet_pos = [
        base[0] + helmet_offset[0],
        base[1] + helmet_offset[1],
    ];
    let mut layers: Vec<([f32; 4], [f32; 2], [f32; 2], [f32; 4])> = Vec::new();

    // `DrawPlayer_00_BackHelmet` (`PlayerDrawHeadLayers.cs:17-28`).
    if head >= 0 && head < crate::id_tables::ARMOR_HEAD_COUNT as i16 {
        let back = crate::id_tables::head_front_to_back(head);
        if back >= 0 {
            let tex = assets.armor_head.get(back as usize).copied().flatten();
            map_push_layer(&mut layers, tex.as_ref(), 55.0, helmet_pos, armor_white, flip);
        }
    }
    // `DrawPlayer_01_FaceSkin` (`PlayerDrawHeadLayers.cs:30-66`).
    let hides = head >= 0 && crate::id_tables::hides_head(head);
    if !hides && face_head > 0 && (face_head as i32) < crate::id_tables::ARMOR_FACE_COUNT {
        let off = map_face_head_offset(head, face_head, dir);
        let tex = assets.acc_face.get(face_head as usize).copied().flatten();
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            armor_white,
            flip,
        );
        if face > 0
            && (face as i32) < crate::id_tables::ARMOR_FACE_COUNT
            && super::player_layers::face_draws_under_hair(face)
        {
            let num = if face == 5 && matches!(face_head, 10..=13) {
                2.0 * dir
            } else {
                0.0
            };
            let tex = assets.acc_face.get(face as usize).copied().flatten();
            map_push_layer(
                &mut layers,
                tex.as_ref(),
                56.0,
                [base[0].trunc() + num, base[1]],
                armor_white,
                flip,
            );
        }
    } else if !hides {
        map_push_layer(&mut layers, assets.head.as_ref(), 56.0, base, skin, flip);
        map_push_layer(&mut layers, assets.eye_whites.as_ref(), 56.0, base, eye_white, flip);
        map_push_layer(&mut layers, assets.eyes.as_ref(), 56.0, base, eye, flip);
        // `PlayerDrawHeadLayers.cs:57-60`: `yoraiz0rDarkness` (item 3581 / head
        // 267, `Player.cs:37315`/`:37506`) overlays the eyes with `Extra[67]`
        // in `colorHead` (skin colour).
        if player.yoraiz0r_darkness {
            let tex = map_sheet_tex(r, "Extra_67");
            map_push_layer(&mut layers, tex.as_ref(), 56.0, base, skin, flip);
        }
        if face > 0
            && (face as i32) < crate::id_tables::ARMOR_FACE_COUNT
            && super::player_layers::face_draws_under_hair(face)
        {
            let tex = assets.acc_face.get(face as usize).copied().flatten();
            map_push_layer(
                &mut layers,
                tex.as_ref(),
                56.0,
                [base[0].trunc(), base[1]],
                armor_white,
                flip,
            );
        }
    }
    // `DrawPlayer_02_DrawArmorWithFullHair` (`PlayerDrawHeadLayers.cs:68-102`).
    let mask_under_head = face_mask > 0
        && (face_mask as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !(head > 0
            && head < crate::id_tables::ARMOR_HEAD_COUNT as i16
            && !crate::id_tables::draw_face_mask_under_head(head));
    if mask_under_head {
        let off = map_face_draw_offset(face_mask, head);
        let tex = assets.acc_face.get(face_mask as usize).copied().flatten();
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            armor_white,
            flip,
        );
    }
    if hs.full_hair {
        let color = if head > 0 && crate::id_tables::head_uses_skin_color(head) {
            skin
        } else {
            armor_white
        };
        let tex = if head >= 0 {
            assets.armor_head.get(head as usize).copied().flatten()
        } else {
            None
        };
        map_push_layer(&mut layers, tex.as_ref(), 55.0, helmet_pos, color, flip);
        if !hs.hide_hair {
            map_push_layer(&mut layers, hair_tex.as_ref(), 55.0, hair_pos, hair, flip);
        }
    }
    // `DrawPlayer_03_HelmetHair` (`PlayerDrawHeadLayers.cs:104-119`): the ALT
    // hair strip at the plain head anchor (no hairOffset).
    if !hs.hide_hair && hs.hat_hair && !player.invis {
        map_push_layer(&mut layers, hair_alt_tex.as_ref(), 55.0, base, hair, flip);
    }
    // `DrawPlayer_04_HatsWithFullHair` (`PlayerDrawHeadLayers.cs:231-265`).
    if head == 259 {
        // `DrawPlayer_04_RabbitOrder` (`PlayerDrawHeadLayers.cs:128-154`): the
        // stacked Rabbit Order hats (`Armor_Head_259`, 27-frame strip) at
        // `DisplayFrame = rabbitOrderFrame.DisplayFrame`, then the hair.
        // `GetHatStacks(4955)` counts the hat in the functional and vanity
        // head slots (the items have max stack 1), capped at 2.
        let stacks = ((player.equipped[0] == 4955) as u8
            + (player.equipped[10] == 4955) as u8)
            .min(2);
        let tex = assets.armor_head.get(259).copied().flatten();
        if let Some(tex) = tex.as_ref() {
            let frame = player.rabbit_order_frame.clamp(0, 26) as u32;
            let frame_h = (tex.h as i32 / 27).max(1) as f32;
            let origin = [tex.w * 0.5, frame_h * 0.5];
            // `DrawPlayer_04_GetHatDrawPosition(drawinfo, (1, -26), 1)`.
            let pos = [base[0] + dir, base[1] - 26.0];
            let num = std::f32::consts::PI / 60.0;
            let num2 = num * player.x % (std::f32::consts::PI * 2.0);
            for k in (0..stacks as i32).rev() {
                // `Vector2.UnitY.RotatedBy(theta).X` = -sin(theta).
                let theta = num2 + num * k as f32;
                let x = -theta.sin() * (k as f32 / 30.0) * 2.0 - (k * 2) as f32 * dir;
                let at = [
                    pos[0] + x - origin[0],
                    pos[1] + (k * -14) as f32 - origin[1],
                ];
                map_push_frame(&mut layers, Some(tex), frame, 40.0, frame_h, at, armor_white, flip);
            }
        }
        if !hs.hide_hair {
            map_push_layer(&mut layers, hair_tex.as_ref(), 55.0, hair_pos, hair, flip);
        }
    } else if helmet_is_over_full_hair {
        if !hs.hide_hair {
            map_push_layer(&mut layers, hair_tex.as_ref(), 55.0, hair_pos, hair, flip);
        }
        if head != 0 {
            let color = if head > 0 && crate::id_tables::head_uses_skin_color(head) {
                skin
            } else {
                armor_white
            };
            let tex = if head >= 0 {
                assets.armor_head.get(head as usize).copied().flatten()
            } else {
                None
            };
            map_push_layer(&mut layers, tex.as_ref(), 56.0, helmet_pos, color, flip);
        }
    }
    // `DrawPlayer_05_TallHats` (`PlayerDrawHeadLayers.cs:267-323`): the
    // `hairFrame.Y == Height * N` cases never fire for `Y = 0`; only head 158's
    // 2-px height trim applies.
    if helmet_is_tall {
        let h = if head == 158 { 53.0 } else { 55.0 };
        let color = if head > 0 && crate::id_tables::head_uses_skin_color(head) {
            skin
        } else {
            armor_white
        };
        let tex = assets.armor_head.get(head as usize).copied().flatten();
        map_push_layer(&mut layers, tex.as_ref(), h, helmet_pos, color, flip);
    }
    // `DrawPlayer_06_NormalHats` (`PlayerDrawHeadLayers.cs:325-381`): the
    // 270/265/282 special routines run ahead of the plain HairFrame arm.
    if head == 270 {
        // `DrawPlayer_04_CapricornMask` (`PlayerDrawHeadLayers.cs:121-126`):
        // `HairFrame.Width += 2` (a 42-px source rect), `colorArmorHead` (no
        // UseSkinColor swap).
        let tex = assets.armor_head.get(270).copied().flatten();
        map_push_frame(&mut layers, tex.as_ref(), 0, 42.0, 55.0, helmet_pos, armor_white, flip);
    } else if head == 265 {
        // `DrawPlayer_04_BadgersHat` (`PlayerDrawHeadLayers.cs:167-203`): the
        // hat stack off `GetHatStacks(5004)` (one per head armor slot, capped
        // at 2) on the 6-frame `Armor_Head_265` strip at `DisplayFrame`.
        let stacks = ((player.equipped[0] == 5004) as u8
            + (player.equipped[10] == 5004) as u8)
            .min(2);
        let tex = assets.armor_head.get(265).copied().flatten();
        if let Some(tex) = tex.as_ref() {
            // Every iteration overwrites `rectangle.Y` (`Frame(1, 6, 0, ..)`
            // itself only supplies the 40x56 cell size).
            let frame_h = (tex.h as i32 / 6).max(1) as f32;
            let origin = [tex.w * 0.5, frame_h * 0.5];
            // `DrawPlayer_04_GetHatDrawPosition(drawinfo, (0, -9), 1)`.
            let pos = [base[0], base[1] - 9.0];
            let num = std::f32::consts::PI / 60.0;
            let num3 = num * player.x % (std::f32::consts::PI * 2.0);
            let num4 = stacks as i32 * 4 + 2;
            let mut num5 = 0i32;
            for k in (0..num4).rev() {
                let (row, num7) = if k == num4 - 1 {
                    (0i32, 2i32)
                } else if k == 0 {
                    (5, 0)
                } else {
                    let r = 1 + num5 % 4;
                    num5 += 1;
                    (r, 0)
                };
                // `flag = (Main.GlobalTimeWrappedHourly + 180f) % 600f < 60f`
                // has no clock on the map-head pass; it only skips the row-3
                // frame during that window.
                let theta = num3 + num * k as f32;
                let x = -theta.sin() * (k as f32 / 10.0) * 4.0 - k as f32 * 0.1 * dir;
                let at = [
                    pos[0] + x - origin[0],
                    pos[1] + (k * -4 + num7) as f32 * num - origin[1],
                ];
                map_push_frame(&mut layers, Some(tex), row as u32, 40.0, frame_h, at, armor_white, flip);
            }
        }
    } else if head == 282 {
        // `DrawPlayer_04_DeadCellsBeheadedHead` (`PlayerDrawHeadLayers.cs:156-165`):
        // the 9-frame `Armor_Head_282` body strip on `miscCounter % 36 / 4`,
        // `bodyFrame` (40x56, not HairFrame) at `helmetOffset`.
        let tex = assets.armor_head.get(282).copied().flatten();
        let row = (player.misc_counter % 36) / 4;
        map_push_frame(&mut layers, tex.as_ref(), row, 40.0, 56.0, helmet_pos, armor_white, flip);
    } else if helmet_is_normal {
        let color = if head > 0 && crate::id_tables::head_uses_skin_color(head) {
            skin
        } else {
            armor_white
        };
        let tex = assets.armor_head.get(head as usize).copied().flatten();
        map_push_layer(&mut layers, tex.as_ref(), 55.0, helmet_pos, color, flip);
        if head == 109 {
            // `PlayerDrawHeadLayers.cs:354-358`: the Extra[276] overlay at `HairFrame`.
            map_push_layer(&mut layers, assets.extra_276.as_ref(), 55.0, helmet_pos, color, flip);
        }
        if head == 271 {
            // `PlayerDrawHeadLayers.cs:363-379`: the GlowMask[309] 6x4 TV screen.
            // `DrawPlayer_Head_GetTVScreen` (`PlayerDrawLayers.cs:2516-2539`):
            // the port Player carries the low-life, graveyard and wet gates;
            // `NPC.AnyDanger`, the Corrupt/Crimson zones and the town/party/
            // lantern flags are world state the map-head pass does not get.
            let screen = if player.hp <= player.stat_life_max2 / 4 {
                1
            } else if player.zone_graveyard {
                0
            } else if player.wet {
                2
            } else {
                3
            };
            if screen != 0 {
                if let Some(glow) = assets
                    .player_glow
                    .iter()
                    .find(|(i, _)| *i == 309)
                    .and_then(|(_, t)| *t)
                {
                    let frame_y = if screen == 5 {
                        if player.eye_frame > 0 { 2 } else { 0 }
                    } else {
                        (player.misc_counter % 20 / 5) as i32
                    };
                    // `GlowMask[309].Frame(6, 4, num, frameY, -2)`.
                    let cell_w = (glow.w as i32 / 6) as f32;
                    let cell_h = (glow.h as i32 / 4) as f32;
                    let w = cell_w - 2.0;
                    let sx = cell_w * screen as f32;
                    let sy = cell_h * frame_y as f32;
                    let du = (glow.uv[2] - glow.uv[0]) / glow.w;
                    let dv = (glow.uv[3] - glow.uv[1]) / glow.h;
                    let uv = flip_uv(
                        [
                            glow.uv[0] + du * sx,
                            glow.uv[1] + dv * sy,
                            glow.uv[0] + du * (sx + w),
                            glow.uv[1] + dv * (sy + cell_h),
                        ],
                        flip,
                    );
                    layers.push((uv, helmet_pos, [w, cell_h], armor_white));
                }
            }
        }
    }
    // `DrawPlayer_07_JustHair` (`PlayerDrawHeadLayers.cs:383-395`).
    if !helmet_is_normal
        && !helmet_is_over_full_hair
        && !helmet_is_tall
        && !hs.hide_hair
    {
        map_push_layer(&mut layers, hair_tex.as_ref(), 55.0, hair_pos, hair, flip);
    }
    // `DrawPlayer_08_FaceAcc` (`PlayerDrawHeadLayers.cs:397-445`).
    let beard_ok = head < 0 || !MAP_PREVENT_BEARD_DRAW.contains(&head);
    if beard > 0 && beard_ok {
        let off = map_beard_draw_offset(head, dir);
        let color = if MAP_BEARD_USE_HAIR_COLOR.contains(&beard) {
            hair
        } else {
            armor_white
        };
        let tex = map_sheet_tex(r, &format!("Acc_Beard_{beard}"));
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            color,
            flip,
        );
    }
    if face > 0
        && (face as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !super::player_layers::face_draws_under_hair(face)
        && (face != 23 || head != 287)
    {
        let off = map_face_draw_offset(face, head);
        let tex = assets.acc_face.get(face as usize).copied().flatten();
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            armor_white,
            flip,
        );
    }
    let mask_flag = face_mask > 0
        && (face_mask as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !(head > 0
            && head < crate::id_tables::ARMOR_HEAD_COUNT as i16
            && (crate::id_tables::prevent_face_mask_draw(head)
                || crate::id_tables::draw_face_mask_under_head(head)));
    if mask_flag {
        let off = map_face_draw_offset(face_mask, head);
        let tex = assets.acc_face.get(face_mask as usize).copied().flatten();
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            armor_white,
            flip,
        );
    }
    let flower_flag = face_flower > 0
        && (face_flower as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !(head > 0
            && head < crate::id_tables::ARMOR_HEAD_COUNT as i16
            && crate::id_tables::prevent_face_flower_draw(head));
    if flower_flag {
        let off = map_face_draw_offset(face_flower, head);
        let tex = assets.acc_face.get(face_flower as usize).copied().flatten();
        map_push_layer(
            &mut layers,
            tex.as_ref(),
            56.0,
            [base[0] + off[0], base[1] + off[1]],
            armor_white,
            flip,
        );
    }
    // `PlayerDrawHeadLayers.cs:436-444`: the Unicorn Horn (`Extra[143]`,
    // `colorArmorHead`) and the Angel Halo (`AccFace[7]`, literal
    // `(200, 200, 200, 200)`) draw at the base anchor after the face layers.
    if acc.has_unicorn_horn {
        map_push_layer(
            &mut layers,
            assets.extra_143.as_ref(),
            56.0,
            base,
            armor_white,
            flip,
        );
    }
    if acc.has_angel_halo {
        let halo = assets.acc_face.get(7).copied().flatten();
        let tint = [
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
        ];
        map_push_layer(&mut layers, halo.as_ref(), 56.0, base, tint, flip);
    }

    let mut quads = 0;
    // One `Draw(helperTarget, offset, tint)` — every layer of the composite, so
    // the union of their alphas is the silhouette the outline rings are built from.
    let mut copy = |r: &mut SpriteRenderer, offset: [f32; 2], tint: Option<[f32; 4]>| {
        for &(uv, at, size, color) in layers.iter() {
            let c = tint.unwrap_or(color);
            let screen_at = [
                pos[0] + (at[0] + offset[0]) * scale,
                pos[1] + (at[1] + offset[1]) * scale,
            ];
            r.push_ui_sprite(screen_at, [size[0] * scale, size[1] * scale], uv, c);
            quads += 1;
        }
    };
    // `AnOutlinedDrawRenderTargetContent.cs:27-62`: the composite and every
    // ring copy are drawn into the 84x84 target, so the target edge clips
    // them; clip the screen-space quads to the icon box (pos +/- 42*scale).
    r.push_clip([
        pos[0] - 42.0 * scale,
        pos[1] - 42.0 * scale,
        84.0 * scale,
        84.0 * scale,
    ]);
    // `AnOutlinedDrawRenderTargetContent.cs:38-49`: 8 black ring copies at Manhattan
    // radius 4 (`num = 2`, `num2 = num * 2 = 4`).
    for offset in [
        [-4.0, 0.0],
        [4.0, 0.0],
        [0.0, -4.0],
        [0.0, 4.0],
        [-2.0, -2.0],
        [-2.0, 2.0],
        [2.0, -2.0],
        [2.0, 2.0],
    ] {
        copy(r, offset, Some(black));
    }
    // `AnOutlinedDrawRenderTargetContent.cs:50-60`: 4 border copies at Manhattan
    // radius 2 (`num2 = num = 2`).
    for offset in [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]] {
        copy(r, offset, Some(border));
    }
    // `AnOutlinedDrawRenderTargetContent.cs:62`: the head composite itself.
    copy(r, [0.0, 0.0], None);
    r.pop_clip();
    quads
}

/// `Main.DrawHealthBar`'s filled width for the Destroyer's shared bar
/// (`Main.cs:47195`, `:22328-22339`, `:22391-22394`). `DrawInterface_14`
/// gates the bar on the OUTER segment's `life != lifeMax` (`:47062`, applied in
/// [`draw_npc_health_bars`]'s loop before the 134-136 arm); once inside, the
/// C# passes the head's (`num5`) life/lifeMax straight to `DrawHealthBar`,
/// which only returns early on `Health <= 0` — so a full head with a damaged
/// segment still draws the full 36-px bar, and `max_life <= 0` with
/// `life > 0` divides to +Infinity (clamped to 1 -> 36 px) / a negative ratio
/// (3 px). `None` is the `:22330-22333` early return; the width is
/// `(int)(36 * clamp(life/max))` floored at 3 (`:22334-22339`,
/// `:22391-22394`).
fn destroyer_bar_filled_width(life: i32, max_life: i32) -> Option<i32> {
    if life <= 0 {
        return None;
    }
    let ratio = (life as f32 / max_life as f32).clamp(0.0, 1.0);
    let mut width = (crate::combat_text::BAR_WIDTH * ratio) as i32;
    if width < 3 {
        width = 3;
    }
    Some(width)
}

/// `Main.DrawHealthBar`'s Y for the entity bars: `Z(Y)` normally, or the
/// `gravDir == -1f && !noFlip` mirror `Z(screenHeight - (Y - screenPosition.Y))`
/// (`Main.cs:22342-22346`) mapped through the zoom matrix like
/// `popup_text::screen_origin` (c1489).
fn health_bar_screen_y(
    wy: f32,
    camera_y: f32,
    zoom: f32,
    screen_y: f32,
    reversed_gravity: bool,
) -> f32 {
    let raw_y = wy - camera_y;
    if reversed_gravity && zoom > 0.0 {
        let half_zoom_y = screen_y * 0.5 / zoom;
        let translation_y = (screen_y * 0.5 - half_zoom_y).round_ties_even();
        (screen_y - raw_y - 2.0 * translation_y - half_zoom_y) * zoom
    } else {
        raw_y * zoom + screen_y * 0.5
    }
}

#[allow(clippy::too_many_arguments)]
/// `Main.DrawInterface_14_EntityHealthBars`'s ordinary arm
/// (`Main.cs:47250-47254`): every NPC with `life != lifeMax` and `ShowLife`
/// (`:47062`) draws `Main.DrawHealthBar` (`:22328-22420`) under its box at
/// `Y = position.Y + height + 10 + NPCAddHeight + gfxOffY` (`num3 = 10f`,
/// `:47150`, `:47253`). The port walks the list after the world pass (the vanilla
/// interface order, `Main.cs:47037`) and uses the retail `Hb1`/`Hb2` strips.
/// This is the ONLY NPC health bar pass — `Main.DrawNPC` (`Main.cs:22891`)
/// draws no bar, and the ad-hoc red strip `draw_npcs` used to paint above
/// the hitbox was the duplicate of the two-bars bug.
pub(crate) fn draw_npc_health_bars(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    npcs: &[Npc],
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    // `Main.expertMode` (`Main.cs:47155`'s `!expertMode || type != 266`).
    expert: bool,
    // `player[myPlayer].Center` (`Main.cs:47166`) — the nearest-segment scan.
    player_center: Option<(f32, f32)>,
    // `Collision.CanHit(player[myPlayer].Center, 1, 1, npc[j].Center, 1, 1)`
    // (`Main.cs:47170`).
    world: &tr_core::World,
    // `Main.destroyerHB` (`Main.cs:366`): the shared 49:50 smoothing state.
    destroyer_hb: &std::cell::Cell<Vec2>,
    // `player[myPlayer].gravDir == -1f` (`Main.cs:22342`): mirrors each bar's
    // Y (the C# `DrawHealthBar` calls here pass `noFlip` false).
    reversed_gravity: bool,
) {
    let (Some(hb1), Some(hb2)) = (
        lookups.ui_health_bar1.as_ref(),
        lookups.ui_health_bar2.as_ref(),
    ) else {
        // PNG-only runs (`Lookups::default()`) draw no bars.
        return;
    };
    // R-23: `for (num = maxNPCs - 1; num >= 0; num--)` (`Main.cs:47057`)
    // — the lowest slot ends up on top. The index rides the worm-head
    // dispatch (`DrawInterface_Healthbar_Worm` scans FORWARD from the head).
    // `destroyer_bar_done` is the C#'s `flag` (`Main.cs:47160`): the
    // 134-136 family draws ONE shared bar per frame.
    let mut destroyer_bar_done = false;
    for (idx, npc) in npcs.iter().enumerate().rev() {
        if !npc_shows_health_bar_expert(npc, expert) {
            continue;
        }
        // `Main.cs:47062`: `if (npc[num2].life != npc[num2].lifeMax &&
        // npc[num2].ShowLife)` — the `life != lifeMax` gate sits on the OUTER
        // NPC (every slot, the Destroyer segments included) BEFORE the 134-136
        // arm. The head's life is never re-gated inside (a full head with a
        // damaged segment still draws the shared bar, `:47195`).
        if npc.hp == npc.max_hp {
            continue;
        }
        // `position += netOffset` (`Main.cs:47061`, restored at `:47339`) —
        // the same smoothed draw position `draw_npcs` uses.
        let n_owned = npc.offset_clone();
        let n: &Npc = if npc.net_offset == Vec2::ZERO {
            npc
        } else {
            &n_owned
        };
        let (w, h) = n.size();
        // `Main.cs:47157-47199`: the Destroyer family's shared smoothed bar —
        // one draw for the whole chain, 1.5x. The C# picks the segment
        // nearest `player[myPlayer].Center` (with `Collision.CanHit`) and
        // smooths its position 49:50 in `Main.destroyerHB`; this pass carries
        // both (the player centre and the `Cell` anchor) from the draw
        // driver.
        if matches!(crate::npc::wire_net_id(n.kind), 134..=136) {
            if destroyer_bar_done {
                continue;
            }
            destroyer_bar_done = true;
            // `Main.cs:47162-47176`: the scan picks the 134-136 segment
            // NEAREST `player[myPlayer].Center` that `Collision.CanHit`
            // reaches; `vector` is that segment's top-left position.
            let (pcx, pcy) = player_center.unwrap_or((camera.x, camera.y));
            let mut num4 = 999_999.0f32;
            let mut best: Option<Vec2> = None;
            for c in npcs.iter().filter(|c| {
                c.hp > 0 && matches!(crate::npc::wire_net_id(c.kind), 134..=136)
            }) {
                let (cw, ch) = c.size();
                let ccx = c.x + cw * 0.5;
                let ccy = c.y + ch * 0.5;
                let d = (pcx - ccx).hypot(pcy - ccy);
                if d < num4
                    && crate::projectile::can_hit(
                        world, pcx, pcy, 1.0, 1.0, ccx, ccy, 1.0, 1.0,
                    )
                {
                    num4 = d;
                    best = Some(Vec2::new(c.x, c.y));
                }
            }
            let nearest = best.unwrap_or(Vec2::ZERO);
            // `if (num4 < (float)screenWidth)` (`:47177`); otherwise
            // `destroyerHB = new Vector2(0f, 0f)` (`:47199`).
            if !(num4 < screen.x) {
                destroyer_hb.set(Vec2::ZERO);
                continue;
            }
            // `:47179-47186` — the 49:50 smoothing, seeded directly while
            // the anchor is still the `(0,0)` sentinel.
            let prev = destroyer_hb.get();
            let smoothed = if prev.x < 100.0 && prev.y < 100.0 {
                nearest
            } else {
                (prev * 49.0 + nearest) / 50.0
            };
            destroyer_hb.set(smoothed);
            // `Main.cs:47188-47191`: `int num5 = num2; if (type != 134 &&
            // npc[num2].realLife != -1) num5 = npc[num2].realLife;` — the bar
            // reads the head's own pool: the outer segment's slot when it IS
            // the head (134) or has no realLife link, else its carrier head
            // (port: `worm_id` + `seg_index == 0`, `Npc::carrier_index`), with
            // NO hp > 0 filter and no fallback to the segment's own pool.
            let head_idx = if crate::npc::wire_net_id(n.kind) == 134 {
                idx
            } else {
                Npc::carrier_index(npcs, idx).unwrap_or(idx)
            };
            let life = npcs[head_idx].hp;
            let max_life = npcs[head_idx].max_hp;
            let scale = 1.5;
            let ratio = life as f32 / max_life.max(1) as f32;
            let rgb = crate::combat_text::bar_color(ratio);
            // `Lighting.Brightness` at the OUTER NPC's centre (`+ gfxOffY`),
            // lifted by `(num6 + 1) / 2` (`Main.cs:47192-47194`).
            let tx = ((n.x + w * 0.5) / TILE_PX) as i32;
            let ty = ((n.y + h * 0.5 + n.gfx_off_y) / TILE_PX) as i32;
            let raw = light.get(tx, ty);
            let brightness =
                (style.brightness * (raw[0] + raw[1] + raw[2]) / 3.0 + 1.0) * 0.5;
            let a = brightness * 0.95;
            let color = [
                (rgb[0] as f32 / 255.0 * a).clamp(0.0, 1.0),
                (rgb[1] as f32 / 255.0 * a).clamp(0.0, 1.0),
                (rgb[2] as f32 / 255.0 * a).clamp(0.0, 1.0),
                a.clamp(0.0, 1.0),
            ];
            // `DrawHealthBar(vector.X + width/2, vector.Y + height/2, ...)`
            // (`Main.cs:47195`) — the smoothed anchor plus the outer NPC's
            // half box.
            let wx = smoothed.x + w * 0.5;
            let wy = smoothed.y + h * 0.5;
            let sx = (wx - camera.x) * zoom + screen.x * 0.5 - 18.0 * scale * zoom;
            let sy = health_bar_screen_y(wy, camera.y, zoom, screen.y, reversed_gravity);
            // `Main.cs:47195`: `DrawHealthBar(..., npc[num5].life,
            // npc[num5].lifeMax, ...)` — the head's pool with only the
            // `Health <= 0` early return (`:22330-22333`), NO `life != lifeMax`
            // re-check (the gate was the outer segment's, `:47062`).
            let Some(bar_w) = destroyer_bar_filled_width(life, max_life) else {
                continue;
            };
            for (is_hb1, src_x, dst_x, width) in crate::combat_text::bar_slices(bar_w) {
                let sheet = if is_hb1 { hb1 } else { hb2 };
                let uv = lookups.health_bar_uv(
                    sheet,
                    src_x,
                    0,
                    width,
                    crate::combat_text::BAR_HEIGHT as u32,
                );
                r.push_ui_sprite(
                    [sx + dst_x as f32 * scale * zoom, sy],
                    [
                        width as f32 * scale * zoom,
                        crate::combat_text::BAR_HEIGHT * scale * zoom,
                    ],
                    uv,
                    color,
                );
            }
            continue;
        }
        let (wx, wy) = if let Some(tail_id) = worm_health_bar_tail(crate::npc::wire_net_id(n.kind) as u16) {
            let (vx, vy) = worm_health_bar_anchor(n, npcs, idx, tail_id);
            // `Main.cs:47372-47373`: `vector = (head.position + tail.position)
            // / 2f`, then `DrawHealthBar(vector.X + head.width/2, vector.Y +
            // head.height/2, ...)`.
            (vx + w * 0.5, vy + h * 0.5)
        } else {
            // `Main.cs:47250-47254`: `X = position.X + width / 2`,
            // `Y = position.Y + height + num3 + gfxOffY`
            // (`num3 = 10 + NPCAddHeight`; the worm arm at `:47372-47373` keeps
            // its midpoint Y without `gfxOffY`).
            (
                n.x + w * 0.5,
                n.y + h + crate::combat_text::BAR_GAP + npc_add_height(n) + n.gfx_off_y,
            )
        };
        let box_ = crate::combat_text::Rect {
            x: n.x,
            y: n.y,
            width: w,
            height: h,
        };
        // `life != lifeMax && ShowLife` (`Main.cs:47062`).
        let Some(bar) = crate::combat_text::health_bar_rect(box_, n.hp, n.max_hp) else {
            continue;
        };
        let scale = npc_health_bar_scale(n.kind);
        let ratio = n.hp as f32 / n.max_hp as f32;
        let rgb = crate::combat_text::bar_color(ratio);
        // `Lighting.Brightness((int)((position.X + width / 2) / 16f),
        // (int)((position.Y + height / 2 + gfxOffY) / 16f))` (`Main.cs:47253`;
        // the worm arm samples the head the same way, `:47373`):
        // `GlobalBrightness * (color.X + color.Y + color.Z) / 3f`
        // (`Lighting.cs:118-122`) — the channel MEAN through the light
        // style, not the max.
        let tx = ((n.x + w * 0.5) / TILE_PX) as i32;
        let ty = ((n.y + h * 0.5 + n.gfx_off_y) / TILE_PX) as i32;
        // R-24: `Lighting.Brightness` (`Lighting.cs:118-122`): the raw
        // `GlobalBrightness * mean` with NO style clamp/levels/perturb
        // (1.2 at full light). The old `style.shade` clamped it to 1.0.
        let raw = light.get(tx, ty);
        let brightness = style.brightness * (raw[0] + raw[1] + raw[2]) / 3.0;
        // `float num9 = 0.95f; num5 = num5 * alpha * num9` (`Main.cs:22362-22365`),
        // then each channel AND the alpha byte clamp into [0, 255]
        // (`:22366-22390`) - with GlobalBrightness 1.2 the product can
        // exceed 1, so the clamp is load-bearing.
        let a = brightness * 0.95;
        let color = [
            (rgb[0] as f32 / 255.0 * a).clamp(0.0, 1.0),
            (rgb[1] as f32 / 255.0 * a).clamp(0.0, 1.0),
            (rgb[2] as f32 / 255.0 * a).clamp(0.0, 1.0),
            a.clamp(0.0, 1.0),
        ];
        // `Main.cs:47252-47253`: `num3 += NPCAddHeight`, then
        // `X = position.X + width / 2`, `Y = position.Y + height + num3 + gfxOffY` —
        // and the interface pass's screen mapping.
        // `Main.cs:22340`'s `float num3 = X - 18f * scale;` runs INSIDE the
        // "Vanilla: Entity Health Bars" layer, which is registered with no
        // scale argument (`Main.cs:45948-45952`) and therefore defaults to
        // `InterfaceScaleType.Game` → `Main.GameViewMatrix.ZoomMatrix`
        // (`UI/GameInterfaceLayer.cs:23-26`): the 18-px offset, the per-slice
        // `dst_x * scale` step and the quad size all grow with RenderZoom,
        // exactly like the anchor here. The old code zoomed only the anchor.
        let sx = (wx - camera.x) * zoom + screen.x * 0.5 - 18.0 * scale * zoom;
        let sy = health_bar_screen_y(wy, camera.y, zoom, screen.y, reversed_gravity);
        // `Main.DrawHealthBar`'s slices (`Main.cs:22395-22418`): below 34
        // filled pixels the C# keeps a 2 px seam (Hb2 columns 2..4 at the
        // fill edge, Hb1 columns 32..34 capping it); at 34+ the two sheets
        // butt. `bar_slices` carries the layout in the C# draw order.
        for (is_hb1, src_x, dst_x, width) in crate::combat_text::bar_slices(bar.width as i32) {
            let sheet = if is_hb1 { hb1 } else { hb2 };
            let uv = lookups.health_bar_uv(sheet, src_x, 0, width, crate::combat_text::BAR_HEIGHT as u32);
            r.push_ui_sprite(
                [sx + dst_x as f32 * scale * zoom, sy],
                [
                    width as f32 * scale * zoom,
                    crate::combat_text::BAR_HEIGHT * scale * zoom,
                ],
                uv,
                color,
            );
        }
    }
}

/// `Main.cs:47205-47248`'s `switch (type)` head → tail dispatch: the twelve
/// worm heads whose bar `DrawInterface_Healthbar_Worm` draws at the head/tail
/// midpoint. `None` for every kind on the ordinary below-box bar
/// (`HealthBarDrawSettings == 1`).
fn worm_health_bar_tail(head_id: u16) -> Option<u16> {
    Some(match head_id {
        7 => 9,
        95 => 97,
        10 => 12,
        87 => 92,
        412 => 414,
        39 => 41,
        98 => 100,
        454 => 459,
        510 => 512,
        621 => 623,
        513 => 515,
        117 => 119,
        _ => return None,
    })
}

/// `Main.DrawInterface_Healthbar_Worm`'s midpoint probe
/// (`Main.cs:47362-47372`): the first NPC AFTER the head in slot order whose
/// type is `tail_id`; when no tail is found the C# leaves `nPC = head`, so the
/// midpoint collapses onto the head's own position.
fn worm_health_bar_anchor(head: &Npc, npcs: &[Npc], from: usize, tail_id: u16) -> (f32, f32) {
    let tail = npcs
        .iter()
        .skip(from + 1)
        .find(|c| c.hp > 0 && crate::npc::wire_net_id(c.kind) as u16 == tail_id)
        .unwrap_or(head);
    ((head.x + tail.x) * 0.5, (head.y + tail.y) * 0.5)
}

/// The `DrawInterface_14_EntityHealthBars` per-NPC gates: active/life `> 0`,
/// `life != lifeMax` (`Main.cs:47062`), `shimmerTransparency == 0f`
/// (`Main.cs:47059`), `ShowLife` (`:47062` — `NPC.cs:6832-6842`: `dontTakeDamage ? dontTakeDamageStillShowLife : true`, and the only
/// `dontTakeDamageStillShowLife = true` default is type 412, the solar
/// crawltipede head, `NPC.cs:15279-15280`), and the cultist's ritual-phase
/// exclusion `(type != 439 && type != 440) || ai[0] != 5f`
/// (`Main.cs:47155`; the expert-Brain term `!expertMode || type != 266`
/// reads the world flag the pass's caller threads in; the `type != 690`
/// StatueMimic term is enforced below).
fn npc_shows_health_bar_expert(n: &Npc, expert: bool) -> bool {
    if n.hp <= 0 || n.shimmer_transparency > 0.0 {
        return false;
    }
    // `Main.cs:47062`: `life != lifeMax` — a full-HP NPC (and a full-HP town
    // NPC, the C# has no town term) draws no bar.
    if n.hp == n.max_hp {
        return false;
    }
    // `Main.cs:47155`: `!expertMode || type != 266` — the Brain of Cthulhu
    // draws no bar in expert/master worlds.
    if expert && n.kind == NpcKind::BrainOfCthulhu {
        return false;
    }
    // `Main.cs:47155`: `type != 690` — the Statue Mimic NEVER shows a bar
    // (the kind IS wired: `NpcKind::StatueMimic => 690`).
    if n.kind == NpcKind::StatueMimic {
        return false;
    }
    if n.dont_take_damage && n.kind != NpcKind::SolarCrawltipedeHead {
        return false;
    }
    // `Main.cs:47155`: the cultist's ritual-phase exclusion covers BOTH
    // 439 (the Lunatic Cultist) and 440 (his clone), not just 439.
    if matches!(n.kind, NpcKind::AncientCultist | NpcKind::CultistBossClone)
        && n.ai[0] == 5.0
    {
        return false;
    }
    // `Main.cs:47261-47297`: the worm/wyvern segment skip list (the segment
    // would otherwise carry a floating bar over the body).
    if matches!(
        crate::npc::wire_net_id(n.kind),
        8 | 9
            | 11
            | 12
            | 40
            | 41
            | 88..=92
            | 96
            | 97
            | 99
            | 100
            | 118
            | 119
            | 413
            | 414
            | 455..=459
            | 511
            | 512
            | 514
            | 515
            | 622
            | 623
    ) {
        return false;
    }
    true
}

/// The `!expertMode` probe the unit tests drive; the live pass calls
/// [`npc_shows_health_bar_expert`] with the world's flag.
#[cfg(test)]
fn npc_shows_health_bar(n: &Npc) -> bool {
    npc_shows_health_bar_expert(n, false)
}

/// The boss-scale 1.5 list of `DrawInterface_14_EntityHealthBars`
/// (`Main.cs:47064-47149`), restricted to the kinds the port ships:
/// 4/35/36/50/113/114/125-131/222/245-249/262/266/551/564/565/576/577/439,
/// plus Duke Fishron 370, the late-game worm heads 87/454/510/621
/// (`Main.cs:47138-47145`) and the Wyvern's 87 arm
/// (`Main.cs:45911-45914`); its dedicated worm health bar
/// (`DrawInterface_Healthbar_Worm(npc, 92, scale)`) is ported by
/// [`worm_health_bar_tail`]/[`worm_health_bar_anchor`] and drawn at the
/// head/tail midpoint in [`draw_npc_health_bars`]. The Destroyer's 134-136
/// arm (`Main.cs:47157-47199`) takes the same 1.5 scale; its shared
/// 49:50-smoothed draw lives in [`draw_npc_health_bars`].
fn npc_health_bar_scale(kind: NpcKind) -> f32 {
    use NpcKind::*;
    match kind {
        EyeOfCthulhu
        | SkeletronHead
        | SkeletronHand
        | KingSlime
        | WallOfFlesh
        | WallOfFleshEye
        | Retinazer
        | Spazmatism
        | SkeletronPrime
        | PrimeCannon
        | PrimeSaw
        | PrimeVice
        | PrimeLaser
        | QueenBee
        | Golem
        | GolemHead
        | GolemFistLeft
        | GolemFistRight
        | GolemHeadFree
        | Plantera
        | BrainOfCthulhu
        | DD2Betsy
        | DD2DarkMage
        | DD2DarkMageT3
        | DD2OgreT2
        | DD2OgreT3
        // S1-D-3 W-9: `type == 439 || type == 370` (`Main.cs:45919`).
        | DukeFishron
        // `Main.cs:45911-45914` — `if (type == 87) scale = 1.5f`.
        | WyvernHead
        // W4-d42 - `Main.cs:45915`: 510/454/621 ride the 1.5 bar.
        | BloodEelHead
        // `Main.cs:45915`: 510 is `DuneSplicerHead` (shipped since the
        // desert-sheets wave); it rides the 1.5 bar with 454/621.
        | DuneSplicerHead
        // W4-d9 wiring: `Main.cs:45915-45918` — `if (type == 510 || type
        // == 454 || type == 621) scale = 1.5f`.
        | CultistDragonHead
        // `Main.cs:47157-47159`: `if (type >= 134 && type <= 136) { scale =
        // 1.5f; ... }` — the Destroyer family rides the shared smoothed bar.
        | TheDestroyer
        | TheDestroyerBody
        | TheDestroyerTail
        | AncientCultist => 1.5,
        _ => 1.0,
    }
}

/// W4-d125 draw phase: the world inputs the HallowBoss draw arm reads
/// (`Main.DrawNPCDirect_HallowBoss`'s `NPC.ShouldEmpressBeEnraged()` at
/// `Main.cs:26615` + the arm-frame picker's `Main.expertMode` at
/// `:26722`). The enrage gate itself rides `npc_ai_empress::
/// should_empress_be_enraged` (the sim's own fn — one source of truth).
/// `hunter_active` is the world's `PerspectivePlayer.detectCreature`
/// (`NPC.CanApplyHunterPotionEffects`, `NPC.cs:92277-92280`) for the
/// Hunter-potion tint floor (`:92370-92399`); the NPC passes without a
/// world context (`None`) keep it off.
#[derive(Clone, Copy)]
pub(crate) struct EmpressDrawCtx {
    pub day_time: bool,
    pub remix_world: bool,
    /// `Main.getGoodWorld` (`SeedFlags::FOR_THE_WORTHY`): the Slime (1)
    /// `GetAlpha` `ai[1] == 8` self-colour arm (`NPC.cs:94719-94722`).
    pub good_world: bool,
    pub empress_rage_mode: bool,
    /// `Main.worldSurface` in TILES (the gate multiplies by 16).
    pub world_surface: f64,
    pub expert: bool,
    pub hunter_active: bool,
}

/// The z-layer a `draw_npcs` call paints (`Main.CacheNPCDraws`,
/// `Main.cs:39109-39180` + the frame order at `:63265-63308`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NpcDrawPass {
    /// `DrawCacheNPCsMoonMoon` (`Main.cs:63271`, before walls/tiles):
    /// the Moon Lord core + both hands + the head, gated on the C#'s
    /// all-parts-found search (`:39127-39164`).
    MoonMoon,
    /// `DrawCacheNPCsBehindNonSolidTiles` (`Main.cs:63279`, after the
    /// walls and before the non-solid tiles): the Eternia Crystal (548).
    BehindNonSolid,
    /// `DrawNPCs(behindTiles: true)` (`Main.cs:22336`): the normal
    /// behind-tiles kinds.
    BehindTiles,
    /// `DrawNPCs(behindTiles: false)` (`Main.cs:63305`): the normal
    /// front pass.
    Front,
    /// `DrawCacheNPCProjectiles` (`Main.cs:63391`, `:57005`): the solar
    /// pillar's flare (516) and goop (519), drawn immediately after the
    /// normal NPC pass (`behindTiles: false`).
    NPCProjectiles,
    /// `DrawCacheNPCsOverPlayers` (`Main.cs:62263`): the attached nebula
    /// brain suckler (`421` with `ai[0] == 5`), drawn after the players.
    OverPlayers,
    /// The chunk-capture path's behind bucket (`capture_entities.rs`):
    /// keeps the pre-J3-4 "all behind-tiles kinds" behaviour.
    CaptureBehind,
    /// The chunk-capture path's front bucket.
    CaptureFront,
}

impl NpcDrawPass {
    /// The C#'s `behindTiles` argument to `DrawNPC` (the black-out scan
    /// runs for every behind bucket).
    fn is_behind(self) -> bool {
        !matches!(
            self,
            NpcDrawPass::Front
                | NpcDrawPass::CaptureFront
                | NpcDrawPass::NPCProjectiles
                | NpcDrawPass::OverPlayers
        )
    }
}

/// `Main.CacheNPCDraws`'s Moon Moon membership AND draw order
/// (`Main.cs:38090-38133`): for every active core (398) with `ai[0] >= 0`,
/// find the two hands (`397`, `ai[2]` 0/1) and the head (`396`) whose carrier
/// is that core; only when all three are found do the core and the three
/// parts draw. The returned order is the C# list order — core, hand0, hand1,
/// head, per core in slot order — because `DrawCachedNPCs` (`:38191`) walks
/// the list FORWARD (B06).
fn moon_moon_cache(npcs: &[Npc]) -> (Vec<bool>, Vec<usize>) {
    let mut mask = vec![false; npcs.len()];
    let mut order = Vec::new();
    for (ci, core) in npcs.iter().enumerate() {
        if core.kind != NpcKind::MoonLordCore || core.ai[0] < 0.0 {
            continue;
        }
        let (mut hand0, mut hand1, mut head) = (None, None, None);
        for (i, n) in npcs.iter().enumerate() {
            if i == ci || n.carrier_uid != core.uid {
                continue;
            }
            match n.kind {
                NpcKind::MoonLordHand if n.ai[2] == 0.0 && hand0.is_none() => hand0 = Some(i),
                NpcKind::MoonLordHand if n.ai[2] == 1.0 && hand1.is_none() => hand1 = Some(i),
                NpcKind::MoonLordHead if head.is_none() => head = Some(i),
                _ => {}
            }
        }
        if let (Some(a), Some(b), Some(c)) = (hand0, hand1, head) {
            for i in [ci, a, b, c] {
                mask[i] = true;
                order.push(i);
            }
        }
    }
    (mask, order)
}

/// The C# selection for one `draw_npcs` pass. `hide` is the
/// `!Main.npc[num].hide` term in `DrawNPCs` (`Main.cs:22333`).
fn npc_in_pass(npc: &Npc, moon_moon: &[bool], idx: usize, pass: NpcDrawPass) -> bool {
    match pass {
        NpcDrawPass::Front => !npc.hide && !npc.behind_tiles,
        NpcDrawPass::BehindTiles => !npc.hide && npc.behind_tiles,
        NpcDrawPass::MoonMoon => moon_moon.get(idx).copied().unwrap_or(false),
        NpcDrawPass::BehindNonSolid => npc.kind == NpcKind::DD2EterniaCrystal,
        // `Main.cs:38135-38141`: `421 && ai[0] == 5` -> OverPlayers; the AI
        // sets `hide = ai[0] == 5` (`NPC.cs:37195`), so it is not in Front.
        NpcDrawPass::OverPlayers => {
            npc.kind == NpcKind::BrainSuckler && npc.ai[0] == 5.0
        }
        // `Main.cs:38138-38141`: `516 || 519` -> NPCProjectiles.
        NpcDrawPass::NPCProjectiles => {
            matches!(npc.kind, NpcKind::SolarFlare | NpcKind::SolarGoop)
        }
        NpcDrawPass::CaptureBehind => npc.behind_tiles,
        NpcDrawPass::CaptureFront => !npc.behind_tiles,
    }
}

/// The non-MoonMoon draw order: `Main.DrawNPCs` walks `maxNPCs - 1 -> 0`
/// (`Main.cs:22748`), so the lowest slot draws last (on top). The dense port
/// Vec stores the Golem body (245) before the head/fists it spawns, while
/// `NPCID.Sets.SearchSpawnSlotsInReverse` (`NPCID.cs:4811`, types 222 and
/// 245) makes the C# `GetAvailableNPCSlot` (`NPC.cs:81776-81807`) hand the
/// body the highest free slot and its `NPC.NewNPC` parts (246/247/248,
/// `NPC.cs:19573-19575`; 249, `:86072`) the lowest, so the body draws first
/// and the parts draw on top. Key the body ahead of everything and its parts
/// behind everything; every other kind keeps the plain reversed walk. The
/// stable sort preserves that reversed order among equal keys. c2104
/// (a16-001).
fn npc_draw_order(npcs: &[Npc]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..npcs.len()).rev().collect();
    order.sort_by_key(|&idx| match npcs[idx].kind {
        NpcKind::Golem => 0u8,
        NpcKind::GolemHead
        | NpcKind::GolemFistLeft
        | NpcKind::GolemFistRight
        | NpcKind::GolemHeadFree => 2,
        _ => 1,
    });
    order
}

/// `NPC.ShouldEmpressBeEnraged`'s remix scan (`NPC.cs:46494-46502`): the
/// FIRST `Main.npc` slot with `type == 636` (no active/life check) and its
/// `Center`. The port's dense list order stands in for the slot order; the
/// draw passes it through `EmpressEnv::remix_scan_center` instead of letting
/// the gate fall back to the drawn boss's own centre. c2088 (a16-219).
fn empress_remix_scan_center(npcs: &[Npc]) -> Option<(f32, f32)> {
    npcs.iter()
        .find(|n| matches!(n.kind, NpcKind::EmpressOfLight | NpcKind::HallowBoss))
        .map(|n| n.center())
}

/// `NPC.GetAlpha`'s Flocko (352) and DD2LanePortal (549) overrides
/// (`NPC.cs:94879-94882`, `:94925-94930`; c2117 / a16-108/109). Every other
/// kind keeps the callers' `base` fallback (unused, returned for totality).
fn npc_get_alpha_f461(kind: NpcKind, c: [f32; 3], fade: f32) -> [f32; 4] {
    match kind {
        // Fixed white A=200: no light and no alpha fade.
        NpcKind::Flocko => [1.0, 1.0, 1.0, 200.0 / 255.0],
        // `Lerp(newColor, White, 0.4)` then `* (newColor.A - alpha) / 255`
        // (`NPC.cs:94925-94930`; the light alpha is 1.0, so the multiplier is
        // `fade`). XNA `Color` stores bytes: `Color.Lerp` casts each lerped
        // channel to a byte and `Color * float` truncates each channel, so
        // the light RGB is quantised, lerped to White in bytes, then faded in
        // bytes (c[0..2] = 0.2/0.4/0.6, fade 0.5 -> 66/81/96, A=127).
        NpcKind::DD2LanePortal => {
            let lerp = |ch: f32| -> u8 {
                let b = (ch * 255.0) as u8 as f32;
                (b + (255.0 - b) * 0.4) as u8
            };
            let q = |v: u8| (v as f32 * fade) as u8 as f32 / 255.0;
            [q(lerp(c[0])), q(lerp(c[1])), q(lerp(c[2])), q(255)]
        }
        _ => [c[0] * fade, c[1] * fade, c[2] * fade, fade],
    }
}

/// F534 c2115 (a16-106) — `NPC.GetAlpha`'s type-72 arm (`NPC.cs:94883-94888`):
/// `num2..4 = newColor.R/G/B` overwrite the faded channels with the RAW light
/// colour (forced White by `Main.cs:23562-23565`'s `type == 72` row), and only
/// `num5 = newColor.A - alpha` carries the fade. So the wheel keeps White RGB
/// while `n.alpha > 0`.
fn blazing_wheel_get_alpha(fade: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, fade]
}

/// F534 c2116 (a16-107) — `NPC.GetAlpha`'s 683/687 arm (`NPC.cs:94760-94769`):
/// `0.4f * Utils.Remap(Utils.WrappedLerp(0.75f, 1f, percent), 0f, 1f, 0.5f, 1f)`
/// with `percent = Main.timeForVisualEffects % 120f / 120f`. `Utils.WrappedLerp`
/// (`Utils.cs:305-313`) doubles the percent and folds it back (`num = 2f - num`
/// past 1f), giving a 0.75 -> 1 -> 0.75 triangle over the 120-tick period.
fn town_slime_yellow_amt(anim_time: f32) -> f32 {
    let percent = (anim_time * 60.0).rem_euclid(120.0) / 120.0;
    let mut num = percent * 2.0;
    if num > 1.0 {
        num = 2.0 - num;
    }
    // MathHelper.Lerp(0.75f, 1f, num)
    let wrapped = 0.75 + (1.0 - 0.75) * num;
    // Utils.Remap(wrapped, 0f, 1f, 0.5f, 1f) = 0.5 + 0.5 * wrapped.
    0.4 * (0.5 + 0.5 * wrapped)
}

/// F534 c2126 (a16-113) — the style-10 family's production `NPC.GetAlpha`
/// overrides (`NPC.cs:94689-94713`, plus `Main.cs:23562-23565`'s
/// `npcColor = White` for `aiStyle == 10 && type != 694`):
/// - 34 Cursed Skull: `Main.cs:23562-23565` forces White; no type arm in
///   `GetAlpha`, so the generic fade rides White -> `[fade; 4]`.
/// - 289 Giant Cursed Skull: same White forcing, then `GetAlpha`'s
///   `NPC.cs:94895-94897` returns the literal `(250, 250, 250, 50)` EARLY
///   (the fade is NOT applied).
/// - 694 Water Bolt Mimic: `GetAlpha`'s `NPC.cs:94700-94712` returns early
///   (no fade): ai[3] 3 -> `newColor` (the light colour); ai[3] 4 ->
///   `Lerp(newColor, White, clamp(frame.Y / 40 / 17))` (the row height is 40,
///   so `frame.Y / 40` is `n.frame`); else -> White.
fn style10_get_alpha(n: &Npc, c: [f32; 3], fade: f32) -> [f32; 4] {
    match n.kind {
        NpcKind::CursedSkull => [fade, fade, fade, fade],
        NpcKind::GiantCursedSkull => [
            250.0 / 255.0,
            250.0 / 255.0,
            250.0 / 255.0,
            50.0 / 255.0,
        ],
        NpcKind::WaterBoltMimic => {
            if n.ai[3] == 3.0 {
                // `return newColor` — the light colour, alpha 255.
                [c[0], c[1], c[2], 1.0]
            } else if n.ai[3] == 4.0 {
                let amt = (n.frame as f32 / 17.0).clamp(0.0, 1.0);
                [
                    c[0] + (1.0 - c[0]) * amt,
                    c[1] + (1.0 - c[1]) * amt,
                    c[2] + (1.0 - c[2]) * amt,
                    1.0,
                ]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            }
        }
        _ => [c[0] * fade, c[1] * fade, c[2] * fade, fade],
    }
}

/// F462 c2118 (a16-017) — `Main.cs:24204` (`type == 657`, the Queen Slime)
/// draws the body with `spriteEffects ^ SpriteEffects.FlipHorizontally` on
/// top of the generic `spriteDirection == 1` flip (`Main.cs:23566-23570`):
/// the XOR cancels the base flip, so the body flips when `spriteDirection != 1`.
fn queen_slime_body_flip(flip_dir: i32) -> bool {
    flip_dir <= 0
}

/// `Main.cs:24111` — the Queen Slime (657) colour
/// `color19 = Color.Lerp(Color.White, npcColor, 0.5f)`: the raw draw colour
/// of the wings/crown (`:24114/24197`) and the input of the body's
/// `GetAlpha(color19)` (`:24204`).
fn queen_slime_color19(c: [f32; 3]) -> [f32; 4] {
    [
        0.5 + 0.5 * c[0],
        0.5 + 0.5 * c[1],
        0.5 + 0.5 * c[2],
        1.0,
    ]
}

/// F462 c2120 (a16-076) — `Main.cs:24696` (`case 493/507/422/517` glow
/// ghosts): `new Color(64, 64, 64, 0) * rCurrentNPC.Opacity` — the alpha-0
/// tint is the additive path in the premultiplied sprite shader
/// (`sprite.wgsl:345-352,368`).
fn pillar_ghost_tint(fade: f32) -> [f32; 4] {
    let g = 64.0 / 255.0 * fade;
    [g, g, g, 0.0]
}

/// F462 c2122 (a16-077) — `Main.cs:26217`/`:26222`: the Prime head's
/// `Bone_Eyes` and the laser limb's `Bone_Laser` draw with
/// `new Color(200, 200, 200, 0)` (additive mask).
const PRIME_GLOW_TINT: [f32; 4] = [
    200.0 / 255.0,
    200.0 / 255.0,
    200.0 / 255.0,
    0.0,
];

/// F462 c2123 (a16-084) — `Main.cs:26161`: the Retinazer's `EyeLaser` glow
/// draws with `new Color(255, 255, 255, 0)` (no alpha fade — additive).
const EYE_LASER_GLOW_TINT: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// F462 c2124 (a16-075) — `Main.cs:26157`: the Destroyer segments' glow
/// strips draw with `new Color(255, 255, 255, 0) *
/// (1f - rCurrentNPC.alpha / 255f)` (alpha 0 = additive). The Probe (139)
/// is a separate arm (`:26165`) with the constant unfaded colour.
fn destroyer_glow_tint(fade: f32) -> [f32; 4] {
    [fade, fade, fade, 0.0]
}

/// A4 p01932 c20017 — `Main.cs:26163-26166`: the Probe (139) is a separate
/// `else if (type == 139)` arm (not part of the 134-136 fade branch) and
/// draws `TextureAssets.Probe` with the constant `new Color(255, 255, 255, 0)`
/// (no `(1 - alpha/255)` fade).
const PROBE_GLOW_TINT: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// A4 p01932 c20017 — `Main.cs:26155-26166`: the Destroyer family (134-136)
/// fades its glow with the body's alpha; the Probe (139) keeps the plain
/// white additive tint regardless of alpha.
fn destroyer_family_glow_tint(is_probe: bool, fade: f32) -> [f32; 4] {
    if is_probe {
        PROBE_GLOW_TINT
    } else {
        destroyer_glow_tint(fade)
    }
}

/// F462 c2124 (a16-111) — `Main.cs:23088-23090`: the Pumpking's cloak anchors
/// at `rCurrentNPC.Center + (0, 80)` and is lit by `Lighting.GetColor` at
/// that point's tile (`(int)x / 16`, `(int)(y / 16f)`).
fn pumpking_cloak_anchor(n: &Npc) -> ([f32; 2], (i32, i32)) {
    let (cx, cy) = n.center();
    let anchor = [cx, cy + 80.0];
    (
        anchor,
        (
            (anchor[0] / TILE_PX) as i32,
            (anchor[1] / TILE_PX) as i32,
        ),
    )
}

/// F491 c2107 (a16-096) — `Main.cs:26301-26304`: the Wraith's nine trail
/// copies. For `i` in `1..10`: the colour is
/// `(110 - i*10, 110 - i*10, 110 - i*10, 110 - i*10)`, i.e. `k = (110 - i*10)/255`
/// on all four channels, and the position is `pos - velocity * i * 0.5`.
fn wraith_eye_trail(i: u32, vx: f32, vy: f32) -> ([f32; 2], [f32; 4]) {
    let k = (110 - i * 10) as f32 / 255.0;
    ([-vx * i as f32 * 0.5, -vy * i as f32 * 0.5], [k, k, k, k])
}

/// F533 c2109 (a16-098) — `Main.cs:25900`: the MagmaSnail (655) draws with
/// `GetAlpha(Color.Orange)`; `NPC.cs:94860-94878` takes `newColor` = Orange
/// `(255, 165, 0)` and floors R/G/B at 255/100/50 with A = 255, i.e. the
/// constant `(255, 165, 50, 255)`.
fn magma_snail_tint() -> [f32; 4] {
    [1.0, 165.0 / 255.0, 50.0 / 255.0, 1.0]
}

/// F533 c2110 (a16-099) — `Main.cs:26007-26041` (`case 685`,
/// BoundTownSlimeOld): the `oldPos[9]` jelly wobble. `anchor` is the C#
/// `vector61` anchor (`origin = halfSize`) at the un-wobbled body position
/// (the caller passes the generic body anchor `pos + size / 2`); the
/// returned `(scale7, rotation)` replace the body's `(scale, rotation)`
/// and the returned anchor has the arm's extra `-2f` Y.
fn bound_town_slime_old_draw(n: &Npc, anchor: [f32; 2]) -> ([f32; 2], f32, [f32; 2]) {
    let mut scale7 = [n.scale, n.scale];
    let mut rot = n.rotation;
    let old = n.old_pos[9];
    if old != Vec2::ZERO && n.vy == 0.0 {
        let v = old - Vec2::new(n.x, n.y);
        let num240 = (v.x / 30.0 * std::f32::consts::TAU).sin();
        let num241 = (v.y / 30.0 * std::f32::consts::TAU).sin();
        let len = v.length();
        // `Utils.Remap(len, 0, 30, 0, 1)` clamps (`GetLerpValue(..., clamped: true)`).
        let num242 = (len / 30.0).clamp(0.0, 1.0);
        scale7[0] += num240 * num242 * 0.25;
        scale7[1] += num241 * num242 * 0.25;
        let num243 = ((len / 20.0).clamp(0.0, 1.0) * std::f32::consts::TAU).sin();
        rot += num243 * std::f32::consts::FRAC_PI_4 * 0.1 * n.sprite_dir as f32;
    }
    (scale7, rot, [anchor[0], anchor[1] - 2.0])
}

/// F533 c2110 (a16-099) — `Main.cs:26026-26039`: when the 685 is grounded
/// the C# floors `vector61` and snaps X onto the 16-px grid when within
/// 2 px (`num245 = vector61.X % 16f`, the C# remainder). `vector61` is in
/// PRE-zoom screen units (camera-relative world px: `position - screenPos`
/// where `screenPos = camera - screen / (2 * zoom)`; the SpriteBatch zoom
/// transform is applied only at Draw), so the floor and `% 16` snap run on
/// `anchor - camera + screen / (2 * zoom)` and the camera is added back.
fn bound_town_slime_old_snap(
    anchor: [f32; 2],
    vy: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> [f32; 2] {
    if vy != 0.0 {
        return anchor;
    }
    let hx = screen.x * 0.5 / zoom;
    let hy = screen.y * 0.5 / zoom;
    let mut fx = (anchor[0] - camera.x + hx).floor();
    let fy = (anchor[1] - camera.y + hy).floor();
    let num245 = fx % 16.0;
    if num245 < 2.0 {
        fx -= num245;
    }
    if num245 > 14.0 {
        fx += 16.0 - num245;
    }
    [camera.x + fx - hx, camera.y + fy - hy]
}

/// F533 c2111 (a16-100) — `Main.cs:23262-23295`: the Librarian Skeleton's
/// (693) `Extra[289]` book-circle ring. Inputs are the sim's `localAI`
/// clock: `localAI[0]` = age since the teleport reset, `localAI[1]` =
/// cycle length (`150` at spawn, `650` after teleport), `localAI[2]` =
/// hit-stun counter (decays 1/tick), `localAI[3]` = latched facing.
/// Returns `(scale, rotation, tint)`; the ring draws at `Top` (the
/// hitbox's top-centre) with origin `sheet.Size() * 0.5` and
/// `SpriteEffects.None`.
fn librarian_skeleton_ring(n: &Npc) -> (f32, f32, [f32; 4]) {
    let num25 = n.local_ai[1];
    let num26 = num25 - 60.0;
    let num27 = n.local_ai[0];
    let mut num28 = 1.0f32;
    let num29 = n.local_ai[3];
    let mut num30 = num27 * 0.016 * num29;
    let num32 = n.local_ai[2] / 10.0;
    let mut num31 = 1.0f32;
    if num32 > 0.0 {
        num28 += num32 * 0.2;
        num31 -= num32 * 0.25;
    }
    // `new Color(num31, num31, num31, num31 / 2f)`: the XNA float ctor
    // truncates each channel to its byte.
    let q = |v: f32| (v * 255.0) as u8 as f32 / 255.0;
    let mut color = [q(num31), q(num31), q(num31), q(num31 * 0.5)];
    if num27 < 60.0 {
        // `Utils.Remap(num27, 0, 60, 0, 1)`.
        let num33 = (num27 / 60.0).clamp(0.0, 1.0);
        num28 = num33 * num33;
        let b = (num28 * 255.0) as u8;
        let bf = b as f32 / 255.0;
        color = [bf, bf, bf, (b / 2) as f32 / 255.0];
    } else if num27 > num26 && num25 > num26 {
        // `Utils.Remap(num27, num26, num25, 0, 1)`.
        let mut num34 = ((num27 - num26) / (num25 - num26)).clamp(0.0, 1.0);
        num34 *= num34;
        num30 += num34 * 1.7 * num29;
        num28 += num34;
        let b = ((1.0 - num34) * 255.0) as u8;
        let bf = b as f32 / 255.0;
        color = [bf, bf, bf, (b / 2) as f32 / 255.0];
    }
    (num28, num30, color)
}

/// F533 c2111 (a16-102) — `Main.cs:24322-24332`: the Foxparks (696) ghost
/// row: the same 6x27 frame rect shifted `Height * 18` down the sheet
/// (`rectangle7.Y += rectangle7.Height * 18`), i.e. the cell's row + 18.
fn foxparks_ghost_uv(tex: &BgTex, cell: u32) -> [f32; 4] {
    let span = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let (du, dv) = (span.0 / 6.0, span.1 / 27.0);
    let (col, row) = (cell / 9, cell % 9);
    let (c, r) = (col as f32, (row + 18) as f32);
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r,
        tex.uv[0] + du * (c + 1.0),
        tex.uv[1] + dv * (r + 1.0),
    ]
}

/// F533 c2111 (a16-102) — `Main.cs:24323-24331`: the two Foxparks ghost
/// offsets. The C# copies the shared static `Main.TileFrameSeed` into a
/// local `seed`, consumes two `Utils.RandomInt(ref seed, -1, 2)` draws per
/// copy and zeroes copy 0's offset (the draws still happen); the local seed
/// is never written back, so every 696 in a frame gets the same 3rd/4th
/// draws of the frame's `TileFrameSeed`. `tr_core::flame::tile_frame_seed_at`
/// reproduces that shared stream.
fn foxparks_ghost_offsets(anim_time: f32) -> [[f32; 2]; 2] {
    let mut seed = tr_core::flame::tile_frame_seed_at(anim_time);
    let mut out = [[0.0f32; 2]; 2];
    for slot in out.iter_mut() {
        let jx = tr_core::flame::random_int(&mut seed, -1, 2) as f32;
        let jy = tr_core::flame::random_int(&mut seed, -1, 2) as f32;
        *slot = [jx, jy];
    }
    out[0] = [0.0, 0.0];
    out
}

/// F533 c2111 (a16-101/102) — `EmoteBubble.Draw`'s pop gate
/// (`EmoteBubble.cs:167`): the first and last 6 ticks of the lifetime draw
/// the closed shell only (`lifeTime < 6 || lifeTimeStart - lifeTime < 6`).
fn temporary_bubble_popping(life_time: i32, life_time_start: i32) -> bool {
    life_time < 6 || life_time_start - life_time < 6
}

/// F533 c2111 (a16-101/102) — `EmoteBubble.DrawTemporaryBubble`
/// (`EmoteBubble.cs:151-159`) + `Draw` (`:161-186`): the 695/696 distress
/// bubble (`emoteId = 0` = `EmoteID.EmotionLove`, `maxLifetime = 60`,
/// `currentLifetime = 60 - (int)ai[1]`). The C# static `_temporaryBubble`
/// is never `Update()`d, so its animation `frame` stays 0. The anchor is
/// the NPC's entity anchor (`GetPosition` `:188-205`): `Top.X = position.X
/// + width/2`, `VisualPosition.Y = position.Y`, plus
/// `(-direction * width) * 0.75, 2`; flipped when `direction != -1`.
/// Returns true when a quad was pushed.
fn draw_temporary_emote_bubble(
    r: &mut SpriteRenderer,
    lookups: Option<&assets::Lookups>,
    n: &Npc,
    w: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> bool {
    let Some(lookups) = lookups else {
        return false;
    };
    let Some(sheet) = lookups.ui_emote_sheet else {
        return false;
    };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    // `value.Frame(8, EMOTE_SHEET_VERTICAL_FRAMES, ...)`: integer division
    // (`Utils.Frame`), the same 34x28 `Extra_48` cells the UI emote draw
    // reads (`ui::emotes`).
    let sw = (sheet.width / 8) as f32;
    let sh = (sheet.height / crate::emotes::SHEET_ROWS as u32) as f32;
    let life_time = 60 - (n.ai[1] as i32);
    let popping = temporary_bubble_popping(life_time, 60);
    let anchor = [n.x + w * 0.5 + (-n.facing as f32 * w) * 0.75, n.y + 2.0];
    // `GetPosition(...).Floor()` (`:203`) in screen space.
    let sx = (anchor[0] - camera.x) * zoom + screen.x * 0.5;
    let sy = (anchor[1] - camera.y) * zoom + screen.y * 0.5;
    let anchor = [
        camera.x + (sx.floor() - screen.x * 0.5) / zoom,
        camera.y + (sy.floor() - screen.y * 0.5) / zoom,
    ];
    let flip = n.facing != -1;
    let mut push_frame = |col: i32, row: i32| {
        let x0 = sheet.x as f32 + sw * col as f32;
        let y0 = sheet.y as f32 + sh * row as f32;
        let uv = flip_uv([x0 / aw, y0 / ah, (x0 + sw) / aw, (y0 + sh) / ah], flip);
        // origin = (frame.Width / 2, frame.Height) (`:206`): the bubble
        // hangs from its bottom centre, scale 1.
        let tl = [anchor[0] - sw * 0.5, anchor[1] - sh];
        r.push_sprite(snap_to_screen(tl, camera, zoom, screen), [sw, sh], uv, [1.0; 4]);
    };
    push_frame(if popping { 0 } else { 1 }, 0);
    if !popping {
        // `emote * 2 % 8 + frame` (frame=0), `1 + emote / 4`; emote 0.
        push_frame(0, 1);
    }
    true
}

/// F533 c2112 (a16-202) — `Main.cs:26594-26597`/`:26607-26610`/
/// `:26627-26630`: the 471/477/479 oldPos trail colour:
/// `0.5 * npcColor * (10 - i) / 20` in byte arithmetic (the C# truncates
/// each channel to a byte). `c` is the light colour (`npcColor` RGB);
/// `npcColor.A` is opaque (255).
fn npc_trail_color(c: [f32; 3], i: i32) -> [f32; 4] {
    let chan = |b: u8| (0.5 * b as f64 * (10 - i) as f64 / 20.0) as u8 as f32 / 255.0;
    [
        chan((c[0] * 255.0) as u8),
        chan((c[1] * 255.0) as u8),
        chan((c[2] * 255.0) as u8),
        chan(255),
    ]
}

/// F533 c2112 (a16-202) — `Main.cs:26611-26617`/`:26631-26637`: the
/// 477/479 trail frame shift (`frame7.Y -= num282 * i`, wrapped up by
/// `frame7.Y += num282 * npcFrameCount[type]` until non-negative).
fn npc_trail_frame_uv(tex: &BgTex, rows: u32, frame: u32, step: u32, flip: bool) -> [f32; 4] {
    let rows = rows.max(1);
    let row = (frame as i64 - step as i64).rem_euclid(rows as i64) as u32;
    flip_uv(strip_row_uv(tex, rows, row), flip)
}

/// F533 c2112 (a16-202) — the 471/477/479 trail anchor
/// (`Main.cs:26598`/`:26618`/`:26638`): the generic top-left with
/// `position` replaced by `oldPos[i]` and only `num47` (no `num46` /
/// `gfxOffY` in the trail draw's anchor).
fn npc_trail_pos(old: Vec2, w: f32, h: f32, fw: f32, fh: f32, scale: f32, num47: f32) -> [f32; 2] {
    [
        old.x + w * 0.5 - fw * scale * 0.5,
        old.y + h - fh * scale + 4.0 + num47,
    ]
}

/// F533 c2112 (a16-202) — a default-`halfSize` (frame-centre) NPC-sheet
/// copy: `p` is the unrotated top-left, `size` the scaled frame, rotated
/// about its centre (`snap_to_screen`'s rounded twin of the body draw).
#[allow(clippy::too_many_arguments)]
fn push_npc_copy_tl(
    r: &mut SpriteRenderer,
    p: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    tint: [f32; 4],
    rot: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    if rot != 0.0 {
        let origin = [size[0] * 0.5, size[1] * 0.5];
        let pivot = snap_to_screen([p[0] + origin[0], p[1] + origin[1]], camera, zoom, screen);
        let (s, co) = rot.sin_cos();
        let top_left = [
            pivot[0] - (origin[0] * co - origin[1] * s),
            pivot[1] - (origin[0] * s + origin[1] * co),
        ];
        r.push_sprite_rot(top_left, size, uv, tint, rot);
    } else {
        r.push_sprite(snap_to_screen(p, camera, zoom, screen), size, uv, tint);
    }
}

/// c19926/c19931 — the `Main.cs:23609-23835` afterglow switch parameters
/// (num52/num53/num54/num55/num57/num58/num59/num60/color10/amount/amount2/
/// color11/value4) for the listed kinds the port models.
struct Afterglow {
    num52: i32,
    num53: i32,
    num54: i32,
    num55: i32,
    value4: f32,
    num57: i32,
    num58: f32,
    num59: f32,
    num60: f32,
    color10: [f32; 4],
    amount: f32,
    amount2: f32,
    color11: [f32; 4],
}

fn lerp4f(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// `NPC.GetAlpha` for the afterglow kinds whose override differs from the
/// default `newColor * (255 - alpha)/255`: 521 (`NPC.cs:94780-94786`),
/// 523 (`:94815-94818`) and the Sand Sharks 542-545 (`:94738-94755`).
fn afterglow_get_alpha(kind: NpcKind, v: [f32; 4], fade: f32) -> [f32; 4] {
    match kind {
        NpcKind::AncientCultistSquidhead => [
            (v[0] + (1.0 - v[0]) * 0.4) * fade,
            (v[1] + (1.0 - v[1]) * 0.4) * fade,
            (v[2] + (1.0 - v[2]) * 0.4) * fade,
            150.0 / 255.0 * fade,
        ],
        NpcKind::AncientDoom => [fade, fade, fade, fade],
        NpcKind::SandShark
        | NpcKind::SandsharkCorrupt
        | NpcKind::SandsharkCrimson
        | NpcKind::SandsharkHallow => {
            let br = ((v[0] * 255.0) as u8 as f32 * fade) as i32;
            let bg = ((v[1] * 255.0) as u8 as f32 * fade) as i32;
            let bb = ((v[2] * 255.0) as u8 as f32 * fade) as i32;
            if br + bg + bb >= 60 {
                [
                    (br * 2).min(255) as f32 / 255.0,
                    (bg * 2).min(255) as f32 / 255.0,
                    (bb * 2).min(255) as f32 / 255.0,
                    fade,
                ]
            } else {
                [v[0] * fade, v[1] * fade, v[2] * fade, fade]
            }
        }
        _ => [v[0] * fade, v[1] * fade, v[2] * fade, v[3] * fade],
    }
}

fn afterglow_is_materialise_kind(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::DD2GoblinT1
            | NpcKind::DD2GoblinT2
            | NpcKind::DD2GoblinT3
            | NpcKind::DD2GoblinBomberT1
            | NpcKind::DD2GoblinBomberT2
            | NpcKind::DD2GoblinBomberT3
            | NpcKind::DD2JavelinT1
            | NpcKind::DD2JavelinT2
            | NpcKind::DD2JavelinT3
            | NpcKind::DD2DrakinT2
            | NpcKind::DD2DrakinT3
            | NpcKind::DD2KoboldWalkerT2
            | NpcKind::DD2KoboldWalkerT3
    )
}

/// c19926/c19931 — `Main.cs:23609-23835`'s per-type switch. `None` = the
/// kind is not in the afterglow condition list.
fn afterglow_params(n: &Npc, c: [f32; 3], anim_time: f32) -> Option<Afterglow> {
    let global = anim_time % 3600.0;
    let cos_pulse = |period: f32| {
        ((global % period) / period * std::f32::consts::TAU).cos() / 2.0 + 0.5
    };
    let mut p = Afterglow {
        num52: 0,
        num53: 0,
        num54: 1,
        num55: 15,
        value4: n.scale,
        num57: 0,
        num58: 0.0,
        num59: 0.0,
        num60: 0.0,
        color10: [1.0, 1.0, 1.0, 1.0],
        amount: 0.0,
        amount2: 0.0,
        color11: [c[0], c[1], c[2], 1.0],
    };
    let hotpink = |a: f32| [1.0, 105.0 / 255.0, 180.0 / 255.0, a / 255.0];
    let gold = [1.0, 215.0 / 255.0, 0.0, 1.0];
    match n.kind {
        // 426/427/428: handled by c19906's Vortex block in `draw_npcs`.
        NpcKind::VortexHunter | NpcKind::VortexAlien | NpcKind::VortexHeadcrab => return None,
        // `case 521` (`:23753-23759`).
        NpcKind::AncientCultistSquidhead => {
            p.num52 = 10;
            p.num53 = 2;
            p.num55 = 10;
            p.value4 = 0.3;
        }
        // `case 523` (`:23760-23769`).
        NpcKind::AncientDoom => {
            p.num57 = 3;
            p.num59 = 10.0 * n.scale;
            p.amount = 0.5;
            p.amount2 = 0.8;
            p.color10 = hotpink(128.0);
            p.num60 = n.local_ai[0];
            p.num58 = n.local_ai[1];
        }
        // `case 541` (`:23706-23712`).
        NpcKind::SandElemental => {
            p.num57 = 4;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4);
            p.color10 = gold;
            p.amount = 0.5;
        }
        // `case 661` (`:23713-23719`). Audit 4 c19916/c19918: both 661
        // kinds (the port-local alias EmpressButterfly included) share the
        // ring salvo + white overlay.
        NpcKind::PrismaticLacewing | NpcKind::EmpressButterfly => {
            p.num57 = 6;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4).max((n.ai[2] / 60.0).clamp(0.0, 1.0));
            p.amount = 0.5;
        }
        // `case 546` (`:23735-23739`).
        NpcKind::Tumbleweed => {
            p.num52 = 8;
            p.num53 = 2;
            p.num55 = 24;
        }
        // `case 542..545` (`:23740-23747`).
        NpcKind::SandShark
        | NpcKind::SandsharkCorrupt
        | NpcKind::SandsharkCrimson
        | NpcKind::SandsharkHallow => {
            p.num52 = 6;
            p.num53 = 3;
            p.num55 = 12;
        }
        // `case 581` (`:23748-23752`).
        NpcKind::FlyingAntlion => {
            p.num52 = 6;
            p.num53 = 2;
            p.num55 = 18;
        }
        // `case 620` (`:23770-23782`).
        NpcKind::GoblinShark => {
            p.num57 = 4;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4);
            p.color10 = gold;
            p.amount = 0.5;
            p.num52 = 6;
            p.num53 = 2;
            p.num55 = 18;
        }
        // `case 618` (`:23783-23834`).
        NpcKind::BloodNautilus => {
            let num61 = 90.0f32;
            let num62 = 180.0f32;
            if n.ai[0] == 1.0 && n.ai[1] < num61 {
                let num64 = num61 / 3.0;
                let num65 = (n.ai[1] % num64) / num64;
                p.num57 = 6;
                p.num59 = 15.0;
                p.num58 = num65 * 0.8 + 0.2;
            }
            if n.ai[0] == 3.0 && n.ai[1] < num62 {
                let num68 = (n.ai[1] % num62) / num62;
                p.num57 = 4;
                p.num59 = 25.0;
                p.num58 = num68;
            }
        }
        // `case 558..560`, `574/575` (`:23630-23644`).
        NpcKind::DD2WyvernT1
        | NpcKind::DD2WyvernT2
        | NpcKind::DD2WyvernT3
        | NpcKind::DD2KoboldFlyerT2
        | NpcKind::DD2KoboldFlyerT3 => {
            if n.ai[0] == 2.0 {
                p.num52 = 6;
                p.num53 = 2;
                p.num55 = 18;
            }
        }
        // `case 566/567/578` (`:23645-23650`): num52 = 0, the -2 num47 is
        // already in [`npc_anchor_nudge`].
        NpcKind::DD2SkeletonT1 | NpcKind::DD2SkeletonT3 | NpcKind::DD2LightningBug => {}
        // The DD2 T1/T2 families' `localAI[3] < 60` materialise ring
        // (`:23695-23704`).
        _ if afterglow_is_materialise_kind(n.kind) => {
            if n.local_ai[3] < 60.0 {
                let num72 = (n.local_ai[3] / 60.0).max(0.0);
                p.num57 = 3;
                p.num58 = 1.0 - num72 * num72;
                p.num59 = 8.0;
                p.color10 = [127.0 / 255.0, 0.0, 1.0, 0.0];
                p.amount2 = 1.0;
                let t = num72 * num72;
                p.color11 = [
                    p.color11[0] * t,
                    p.color11[1] * t,
                    p.color11[2] * t,
                    p.color11[3] * t,
                ];
            }
        }
        _ => return None,
    }
    Some(p)
}

/// c19926/c19931 — the afterglow block's pre-body passes (`Main.cs:23783-
/// 23865`): the Blood Nautilus `ai[0] == 3` `Extra[59]` ring pair, the
/// oldPos trail copies (`num52/num53/num54/num55`) and the `num57` ring.
#[allow(clippy::too_many_arguments)]
fn afterglow_pre_body(
    r: &mut SpriteRenderer,
    n: &Npc,
    assets: &NpcAssets,
    ag: &Afterglow,
    c: [f32; 3],
    fade: f32,
    w: f32,
    h: f32,
    pos: [f32; 2],
    size: [f32; 2],
    size_unscaled: [f32; 2],
    uv: [f32; 4],
    flip: bool,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let mut quads = 0u32;
    let npc_color = [c[0], c[1], c[2], 1.0];
    let nudge = npc_anchor_nudge(n) + n.gfx_off_y;
    let base = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
    // `Main.cs:23796-23832`: the Blood Nautilus `ai[0] == 3` `Extra[59]`
    // rings (scale `vector9 * 1.8` then `* 1.5`).
    if n.kind == NpcKind::BloodNautilus && n.ai[0] == 3.0 && n.ai[1] < 180.0 && ag.num57 > 0 {
        if let Some(t) = assets.extra_59.as_ref() {
            let num68 = (n.ai[1] % 180.0) / 180.0;
            let vec9 = [n.scale, n.scale * (0.5 + num68 * 0.75)];
            let lv = (ag.num58 / 0.5).clamp(0.0, 1.0)
                * ((1.0 - ag.num58) / 0.5).clamp(0.0, 1.0)
                * 0.25;
            let guv = flip_uv(t.uv, flip);
            for pass in 0..2 {
                let f = if pass == 0 { 1.8 } else { 1.5 };
                let sz = [t.w * vec9[0] * f, t.h * vec9[1] * f];
                let col = if pass == 0 {
                    [lv, 0.0, 0.0, 0.0]
                } else {
                    [lv, lv, lv, 0.0]
                };
                for k in 0..ag.num57 {
                    let ang = k as f32 / ag.num57 as f32 * std::f32::consts::TAU
                        + n.rotation
                        + ag.num60;
                    let (s, co) = ang.sin_cos();
                    let pivot = [
                        base[0] + co * ag.num59 * ag.num58,
                        base[1] + s * ag.num59 * ag.num58,
                    ];
                    push_centered(
                        r,
                        pivot,
                        sz,
                        [sz[0] * 0.5, sz[1] * 0.5],
                        guv,
                        col,
                        ang,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
            }
        }
    }
    // `Main.cs:23836-23853`: the oldPos trail copies.
    if ag.num52 > ag.num54 && ag.num53 > 0 {
        let scale2 = n.scale;
        let v = lerp4f(ag.color11, ag.color10, ag.amount);
        let v = afterglow_get_alpha(n.kind, v, fade);
        let mut i = ag.num54;
        while i < ag.num52 {
            let k = (ag.num52 - i) as f32 / ag.num55 as f32;
            let col = [v[0] * k, v[1] * k, v[2] * k, v[3] * k];
            // `MathHelper.Lerp(scale2, value4, 1f - (num52-num73)/num55)`.
            let scale3 = scale2 + (ag.value4 - scale2) * (1.0 - k);
            let old = n.old_pos[i as usize];
            let sz = [size_unscaled[0] * scale3, size_unscaled[1] * scale3];
            let pivot = [old.x + w * 0.5, old.y + h * 0.5 + nudge];
            push_centered(
                r,
                pivot,
                sz,
                [sz[0] * 0.5, sz[1] * 0.5],
                uv,
                col,
                n.rotation,
                camera,
                zoom,
                screen,
            );
            quads += 1;
            i += ag.num53;
        }
    }
    // `Main.cs:23854-23865`: the ring copies around Centre.
    if ag.num57 > 0 {
        let v = lerp4f(npc_color, ag.color10, ag.amount);
        let v = afterglow_get_alpha(n.kind, v, fade);
        let v = lerp4f(v, ag.color10, ag.amount2);
        let dim = 1.0 - ag.num58;
        let col = [v[0] * dim, v[1] * dim, v[2] * dim, v[3] * dim];
        let origin = if n.kind == NpcKind::GoblinShark {
            [size[0] * 0.5 - goblin_shark_x_offset(n), size[1] * 0.5]
        } else {
            [size[0] * 0.5, size[1] * 0.5]
        };
        for k in 0..ag.num57 {
            let ang = k as f32 / ag.num57 as f32 * std::f32::consts::TAU
                + n.rotation
                + ag.num60;
            let (s, co) = ang.sin_cos();
            let off = [co * ag.num59 * ag.num58, s * ag.num59 * ag.num58];
            let pivot = [pos[0] + off[0] + origin[0], pos[1] + off[1] + origin[1]];
            push_centered(
                r, pivot, size, origin, uv, col, n.rotation, camera, zoom, screen,
            );
            quads += 1;
        }
    }
    quads
}

/// c19926/c19931 — the afterglow block's post-body overlays (`Main.cs:
/// 23870-24001`): 427/426 `GlowMask[152]/[153]`, 541 `GlowMask[216]` ring +
/// centre, 661 hsl ring + `White * 0.1`, 546 `Extra[76]`, 618 `Extra[129]`.
#[allow(clippy::too_many_arguments)]
fn afterglow_post_body(
    r: &mut SpriteRenderer,
    n: &Npc,
    assets: &NpcAssets,
    ag: &Afterglow,
    c: [f32; 3],
    fade: f32,
    anim_time: f32,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    frame_h: f32,
    flip: bool,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let mut quads = 0u32;
    let global = anim_time % 3600.0;
    let base = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
    let origin = [size[0] * 0.5, size[1] * 0.5];
    match n.kind {
        // `Main.cs:23894-23910`: the Prismatic Lacewing's hsl ring + the
        // `Color(255,255,255,0) * 0.1` centre copy (both 661 kinds, audit 4
        // c19916/c19918).
        NpcKind::PrismaticLacewing | NpcKind::EmpressButterfly => {
            let t_on = (n.ai[2] / 60.0).clamp(0.0, 1.0);
            let num60 = 3.0 * t_on;
            let num58 = ag.num58;
            let dim = 1.0 - num58 * 0.5;
            let ga = ((127.0 - n.alpha as f32) / 255.0).max(0.0);
            let radius = (2.0 + n.ai[2]) * num58 + 2.0;
            let n57 = ag.num57.max(1);
            for k in 0..ag.num57 {
                let hue = (global + k as f32 / n57 as f32) % 1.0;
                let rgb = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
                let ang = k as f32 / n57 as f32 * std::f32::consts::TAU
                    + n.rotation
                    + num60;
                let (s, co) = ang.sin_cos();
                let pivot = [base[0] + co * radius, base[1] + s * radius];
                let col = [
                    ga * rgb[0] * fade * dim,
                    ga * rgb[1] * fade * dim,
                    ga * rgb[2] * fade * dim,
                    0.0,
                ];
                push_centered(
                    r,
                    pivot,
                    size,
                    origin,
                    uv,
                    col,
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
            push_centered(
                r,
                base,
                size,
                origin,
                uv,
                [0.1, 0.1, 0.1, 0.0],
                n.rotation,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        // `Main.cs:23952-23955`: the Tumbleweed's `Extra[76]` overlay.
        NpcKind::Tumbleweed => {
            if let Some(t) = assets.extra_76.as_ref() {
                let rot = (n.vx * 0.1)
                    .clamp(-std::f32::consts::PI / 8.0, std::f32::consts::PI / 8.0);
                let guv = flip_uv(npc_frame_uv(t, frame_h, n.frame()), flip);
                push_centered(
                    r,
                    base,
                    size,
                    origin,
                    guv,
                    [1.0, 1.0, 1.0, 200.0 / 255.0],
                    rot,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // `Main.cs:23998-24001`: the Blood Nautilus's `Extra[129]` overlay.
        NpcKind::BloodNautilus => {
            if let Some(t) = assets.extra_129.as_ref() {
                let guv = flip_uv(npc_frame_uv(t, frame_h, n.frame()), flip);
                let col = [c[0] * fade, c[1] * fade, c[2] * fade, fade];
                push_centered(
                    r,
                    base,
                    size,
                    origin,
                    guv,
                    col,
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        _ => {}
    }
    quads
}

/// c19928 — `AI_113_WindyBalloon_GetSlaveNPC` (`NPC.cs:48647-48666`): the
/// active type-1 slime still tagged `ai[0] == -999`. The sim links it
/// through `carrier_uid`; the `ai[3]` slot is the tick-stamped fallback.
fn balloon_slave<'a>(npcs: &'a [Npc], n: &Npc) -> Option<&'a Npc> {
    if n.carrier_uid != 0 {
        if let Some(s) = npcs.iter().find(|m| {
            m.uid != 0
                && m.uid == n.carrier_uid
                && m.hp > 0
                && m.kind == NpcKind::Slime
                && m.ai[0] == -999.0
        }) {
            return Some(s);
        }
    }
    let slot = n.ai[3] as i32;
    if slot >= 0 && (slot as usize) < npcs.len() {
        let s = &npcs[slot as usize];
        if s.hp > 0 && s.kind == NpcKind::Slime && s.ai[0] == -999.0 {
            return Some(s);
        }
    }
    None
}

/// c19928 — `Main.DrawNPC_SlimeItem` (`Main.cs:27496-27583`) for the Windy
/// Balloon's cargo slime (the `(int)ai[0] == -999` flag arm): the item
/// `slave.ai[1]` scaled into `14 * slave.scale`, anchored at the slave's
/// centre with the `-1 + 2*row`, `1 - row - 6 - ...` offset terms and the
/// balloon's rotation as `addedRotation`.
#[allow(clippy::too_many_arguments)]
fn draw_npc_slime_item(
    r: &mut SpriteRenderer,
    slave: &Npc,
    npc_color: [f32; 3],
    added_rotation: f32,
    lookups: &assets::Lookups,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let num = slave.ai[1] as i32;
    if num <= 0 {
        return 0;
    }
    let Some((uv, rw, rh)) = lookups.item_icon(num as u16) else {
        return 0;
    };
    let mut num2 = 1.0f32;
    let num3 = 14.0 * slave.scale;
    let num4 = 14.0 * slave.scale;
    let mut num5 = rw;
    let mut num6 = rh;
    if num5 > num3 {
        num2 *= num3 / num5;
        num5 *= num2;
        num6 *= num2;
    }
    if num6 > num4 {
        num2 *= num4 / num6;
        num5 *= num2;
        num6 *= num2;
    }
    // The ballooned slave is frozen at row 0 (`frame.Y = 0`), so `num9 = 0`.
    let mut num7 = -1.0f32;
    let mut num8 = 1.0f32;
    let mut num10 = 0.2f32;
    let mut rot = added_rotation;
    let mut col = [npc_color[0], npc_color[1], npc_color[2], 1.0];
    if slave.vx < 0.0 {
        num10 *= -1.0;
    }
    num8 -= 6.0;
    if num2 >= 0.8 {
        num8 -= 1.0;
    }
    if num2 >= 1.0 {
        num8 -= 3.0;
    }
    if num != 1345 {
        rot = if rot < 0.0 { rot * 5.5 } else { rot * 4.5 };
    } else {
        num8 -= 4.0 * num2;
    }
    if num == 150 {
        rot *= 2.0;
        num8 -= 3.0;
    }
    if num == 1345 {
        rot *= 5.0;
    }
    num7 -= num5 * rot;
    if num == 75 {
        col = [1.0, 1.0, 1.0, 0.0];
        num10 *= 0.3;
        num8 -= 2.0;
    }
    // `GetShimmerColor`.
    let sh = (1.0 - slave.shimmer_transparency).max(0.0);
    let col = [col[0] * sh, col[1] * sh, col[2] * sh, col[3] * sh];
    let (cx, cy) = slave.center();
    let pos = [cx + num7, cy + slave.gfx_off_y + num8];
    let sz = [rw * num2, rh * num2];
    let origin = [sz[0] * 0.5, sz[1] * 0.5];
    let flip = num == 539 && slave.sprite_dir < 0;
    push_centered(
        r,
        pos,
        sz,
        origin,
        flip_uv(uv, flip),
        col,
        num10,
        camera,
        zoom,
        screen,
    );
    1
}

/// F533 c2112 (a16-202) — `Main.cs:25832-25835` (`case 662`): the Pirate
/// Ghost's pulsing `num221 = 4 + 2cos(2π*GlobalTimeWrappedHourly)` and the
/// cyan glow `Color.Cyan * (num221 / 12) * 0.4` with `A /= 4`. XNA's
/// `Color * float` truncates each channel to a byte on EVERY multiply and
/// `A /= 4` is byte integer division: `g1 = (byte)(255 * num221/12)`,
/// `gb = (byte)(g1 * 0.4)`, `A = gb / 4` (t=0 -> 50, 12; t=0.5 -> 16, 4).
fn pirate_ghost_glow(anim_time: f32) -> (f32, [f32; 4]) {
    let global = anim_time % 3600.0;
    let num221 = 4.0 + 2.0 * (std::f32::consts::TAU * global).cos();
    let g1 = (255.0 * (num221 / 12.0)) as u8;
    let gb = (g1 as f32 * 0.4) as u8;
    let gf = gb as f32 / 255.0;
    (num221, [0.0, gf, gf, (gb / 4) as f32 / 255.0])
}

/// F533 c2114 (a16-105) — `NPC.cs:94714-94722`: the Slime (type 1)
/// `GetAlpha` self-colour arms: `ai[1]` in {364, 1104, 365, 1105, 366,
/// 1106} return `this.color` unfaded/unlit, and `ai[1] == 8` does the same
/// on a `Main.getGoodWorld` (For the Worthy) world.
fn slime_returns_own_color(n: &Npc, good_world: bool) -> bool {
    n.kind == NpcKind::Slime
        && (n.ai[1] == 364.0
            || n.ai[1] == 1104.0
            || n.ai[1] == 365.0
            || n.ai[1] == 1105.0
            || n.ai[1] == 366.0
            || n.ai[1] == 1106.0
            || (n.ai[1] == 8.0 && good_world))
}

/// F533 c2114 (a16-105) — `NPC.cs:94714-94717` (`return this.color`)
/// composed with the generic slime `GetColor` overlay
/// (`NPC.cs:94991-94996`: RGB `k * light / 255`, alpha `k.A`):
/// `out = t2 + (1 - t2.A) * t1` (the `GetColor` pass draws SECOND; audit 4
/// c19934) = `k/255 * (light + (1 - k.a/255))`, alpha `k.a * (2 - k.a/255)`.
fn slime_self_color_tint(k: [u8; 4], light: [f32; 3]) -> [f32; 4] {
    let kf = |i: usize| k[i] as f32 / 255.0;
    let a1 = kf(3);
    let f = 1.0 - a1;
    [
        kf(0) * (light[0] + f),
        kf(1) * (light[1] + f),
        kf(2) * (light[2] + f),
        a1 + f * a1,
    ]
}

// The frame arms of the `match n.kind` below must stay a single dispatch: an
// appended arm never reaches the GPU when an earlier arm already covers the
// kind, and the compiler only warns (`unreachable_patterns`). Several M4-NPC
// display fixes were lost that way — the Eye of Cthulhu's six-row strip and the
// goblins' humanoid band each had a faithful arm sitting behind a stale v1
// arm — so a duplicate is a hard error here. c2113 (a16-032): this attribute
// used to sit on `draw_npc_health_bars`, leaving `draw_npcs`'s 42 duplicate
// kinds as warnings; the dead arms were removed and the guard moved here.
/// `Main.cs:24456-24577` (`else if (type == 548)`) — the Eternia Crystal's
/// dedicated draw: `Bottom` anchor, `origin = (fw/2 - 1, fh/2 + 38)`, the two
/// 4-copy pulsing halo rings (`num122 = 0.625 + sin(t·TAU·0.75 [+PI])·0.125`,
/// additive `A = 0`), the `ai[1] == 2` flash and the `alpha < 255`
/// `GlowMask[239]` / `Extra[89]` rune pass. `Filters.Scene["CrystalWin"]`
/// (`:24505-24514`) has no port scene-filter hook (deviation).
#[allow(clippy::too_many_arguments)]
fn draw_eternia_crystal(
    r: &mut SpriteRenderer,
    n: &Npc,
    assets: &NpcAssets,
    tex: &BgTex,
    tint: [f32; 4],
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let mut quads = 0u32;
    let (w, h) = n.size();
    let scale = n.scale;
    // `vector24 = rCurrentNPC.Bottom - screenPos`.
    let bottom = [n.x + w, n.y + h];
    // `origin14 = rectangle11.Size() / 2f; origin14.Y += 30f; origin14.Y += 8f;
    // origin14.X--;` on the full 40x40 `Frame()` (`npcFrameCount[548]` = 1).
    let origin = [(tex.w * 0.5 - 1.0) * scale, (tex.h * 0.5 + 38.0) * scale];
    let size = [tex.w * scale, tex.h * scale];
    // `spriteEffects ^ SpriteEffects.FlipHorizontally`, where `spriteEffects`
    // is the generic flip on `spriteDirection == 1` (`Main.cs:23566-23570`).
    let flip = n.sprite_dir != 1;
    let uv = flip_uv(tex.uv, flip);
    let rot = n.rotation;
    let global = anim_time % 3600.0;
    // `num46 + num47 + gfxOffY` (0 + 0 + gfxOffY for 548).
    let gfx = n.gfx_off_y + npc_anchor_nudge(n);
    let tau = std::f32::consts::TAU;
    // Rear halo: 4 copies, `num122 = 0.625 + sin(t·TAU·0.75 + PI)·0.125`,
    // colour `alpha3` with `A = 0` (additive) `* (1 - num122)`.
    let pulse_rear = 0.625 + (global * tau * 0.75 + std::f32::consts::PI).sin() * 0.125;
    for i in 0..4u32 {
        let a = i as f32 / 4.0 * tau;
        let (sa, ca) = a.sin_cos();
        let k = 1.0 - pulse_rear;
        let col = [tint[0] * k, tint[1] * k, tint[2] * k, 0.0];
        push_centered(
            r,
            [
                bottom[0] + ca * 4.0 * pulse_rear,
                bottom[1] + gfx + sa * 4.0 * pulse_rear,
            ],
            size,
            origin,
            uv,
            col,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    // The body: `Draw(value31, vector24, rectangle11, alpha3, rotation,
    // origin14, scale, spriteEffects ^ FlipHorizontally, 0f)`.
    push_centered(r, bottom, size, origin, uv, tint, rot, camera, zoom, screen);
    quads += 1;
    // `ai[1] == 2`: the white flash (`new Color(1,1,1,0) * min(1, ai[0]/120)`).
    if n.ai[1] == 2.0 {
        let num126 = (n.ai[0] / 120.0).min(1.0);
        push_centered(
            r,
            bottom,
            size,
            origin,
            uv,
            [num126, num126, num126, 0.0],
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    // Front halo: 4 copies, `num122 = 0.625 + sin(t·TAU·0.75)·0.125`,
    // colour `* 0.3 * (1 - num122)`, `A = 0`.
    let pulse_front = 0.625 + (global * tau * 0.75).sin() * 0.125;
    for i in 0..4u32 {
        let a = i as f32 / 4.0 * tau;
        let (sa, ca) = a.sin_cos();
        let k = 0.3 * (1.0 - pulse_front);
        let col = [tint[0] * k, tint[1] * k, tint[2] * k, 0.0];
        push_centered(
            r,
            [
                bottom[0] + ca * 4.0 * pulse_front,
                bottom[1] + gfx + sa * 4.0 * pulse_front,
            ],
            size,
            origin,
            uv,
            col,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    // `if (rCurrentNPC.alpha < 255)`: the GlowMask[239] and Extra[89] rune.
    if n.alpha < 255 {
        let num128 = (global % 3.0) / 3.0;
        let mut num129 = num128;
        if num129 > 0.5 {
            num129 = 1.0 - num128;
        }
        if num129 < 0.0 {
            num129 = 0.0;
        }
        let num130 = (num128 + 0.5) % 1.0;
        let mut num131 = num130;
        if num131 > 0.5 {
            num131 = 1.0 - num130;
        }
        if num131 < 0.0 {
            num131 = 0.0;
        }
        // `position21 = vector24 + new Vector2(0f, -40f)`.
        let pos21 = [bottom[0], bottom[1] - 40.0];
        // `color28 = new Color(140, 50, 255, 0) * 0.6f`.
        let color28 = [140.0 / 255.0 * 0.6, 50.0 / 255.0 * 0.6, 0.6, 0.0];
        if let Some(pre) = assets.glow_crystal.as_ref() {
            let guv = flip_uv(pre.uv, flip);
            let gorigin = [pre.w * 0.5, pre.h * 0.5];
            let mut draw_pre =
                |r: &mut SpriteRenderer, quads: &mut u32, sc: f32, col: [f32; 4]| {
                    push_centered(
                        r,
                        pos21,
                        [pre.w * sc, pre.h * sc],
                        [gorigin[0] * sc, gorigin[1] * sc],
                        guv,
                        col,
                        rot,
                        camera,
                        zoom,
                        screen,
                    );
                    *quads += 1;
                };
            draw_pre(r, &mut quads, scale * 0.75, color28);
            draw_pre(
                r,
                &mut quads,
                scale * 0.75 * (1.0 + num128 * 0.75),
                [
                    color28[0] * num129,
                    color28[1] * num129,
                    color28[2] * num129,
                    0.0,
                ],
            );
            draw_pre(
                r,
                &mut quads,
                scale * 0.75 * (1.0 + num130 * 0.75),
                [
                    color28[0] * num131,
                    color28[1] * num131,
                    color28[2] * num131,
                    0.0,
                ],
            );
        }
        if let Some(rune) = assets.extra_89.as_ref() {
            // `scale6 = new Vector2(0.75f, 1f + num122) * 1.5f` with
            // `num122 = 1f + num130 * 0.75f`.
            let sx = 0.75 * 1.5;
            let mut sy = (1.0 + (1.0 + num130 * 0.75)) * 1.5;
            if n.dont_take_damage_from_hostiles {
                sy *= 0.6;
            }
            // `position21.Y -= 6f`.
            let pos = [bottom[0], bottom[1] - 46.0];
            let ruv = flip_uv(rune.uv, flip);
            let ro = [rune.w * 0.5, rune.h * 0.5];
            push_centered(
                r,
                pos,
                [rune.w * sx, rune.h * sy],
                [ro[0] * sx, ro[1] * sy],
                ruv,
                [
                    color28[0] * num131,
                    color28[1] * num131,
                    color28[2] * num131,
                    0.0,
                ],
                rot + std::f32::consts::FRAC_PI_2,
                camera,
                zoom,
                screen,
            );
            quads += 1;
            let lerp = |a: f32, b: f32| a + (b - a) * 0.5;
            push_centered(
                r,
                pos,
                [rune.w * 1.5, rune.h * 1.5],
                [ro[0] * 1.5, ro[1] * 1.5],
                ruv,
                [
                    lerp(color28[0], 1.0),
                    lerp(color28[1], 1.0),
                    lerp(color28[2], 1.0),
                    lerp(color28[3], 1.0),
                ],
                rot + std::f32::consts::FRAC_PI_2,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
    }
    quads
}

/// `Main.cs:25067-25146` (`case 439/440`) — the Lunatic Cultist's `Extra[30]`
/// overlays drawn AHEAD of the body: the oldPos trail (`ai[0] == -1 && ai[1] in
/// [320, 960)` → 6 copies, `ai[0] == 1` → 4 copies, step 2 from 1, `A = 100`,
/// fade `(num323 - i) / num323`) and the `ai[0] == 5` four-copy radius-70
/// ring. The rect is the `row >= 4` / upper half of `Extra[30]`.
#[allow(clippy::too_many_arguments)]
fn draw_cultist_extra(
    r: &mut SpriteRenderer,
    n: &Npc,
    extra_30: &BgTex,
    c: [f32; 3],
    fade: f32,
    rot: f32,
    flip: bool,
    tex_w: f32,
    frame_h: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    let mut quads = 0u32;
    let (w, h) = n.size();
    let scale = n.scale;
    let half = [tex_w * 0.5, frame_h * 0.5];
    let row = if n.frame() >= 4 { 1u32 } else { 0u32 };
    let ew = extra_30.w;
    let eh = extra_30.h * 0.5;
    let euv = flip_uv(strip_row_uv(extra_30, 2, row), flip);
    // `num46 + num47 + gfxOffY`.
    let nudge = npc_anchor_nudge(n) + n.gfx_off_y;
    let mut amount10 = 0.0f32;
    let mut num323 = 0i32;
    let mut num324 = 0i32;
    let mut num325 = 0i32;
    if n.ai[0] == -1.0 {
        if n.ai[1] >= 320.0 && n.ai[1] < 960.0 {
            amount10 = 0.5;
            num323 = 6;
            num324 = 2;
            num325 = 1;
        }
    } else if n.ai[0] == 1.0 {
        amount10 = 0.5;
        num323 = 4;
        num324 = 2;
        num325 = 1;
    }
    let white = [1.0f32, 1.0, 1.0];
    let mut i = num325;
    while i < num323 {
        let k = (num323 - i) as f32 / num323 as f32;
        let col = [
            (c[0] + (white[0] - c[0]) * amount10) * fade * k,
            (c[1] + (white[1] - c[1]) * amount10) * fade * k,
            (c[2] + (white[2] - c[2]) * amount10) * fade * k,
            100.0 / 255.0,
        ];
        let op = n.old_pos[i as usize];
        let pos = [
            op.x + w * 0.5 - ew * scale * 0.5 + half[0] * scale,
            op.y + h * 0.5 - eh * scale * 0.5 + half[1] * scale + nudge,
        ];
        push_centered(
            r,
            pos,
            [ew * scale, eh * scale],
            [half[0] * scale, half[1] * scale],
            euv,
            col,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
        i += num324;
    }
    let mut num327 = 0i32;
    let mut num328 = 0.0f32;
    let mut num329 = 0.0f32;
    if n.ai[0] == 5.0 && n.ai[1] >= 0.0 && n.ai[1] < 30.0 {
        num327 = 4;
        num328 = 1.0 - (n.ai[1] / 30.0 * std::f32::consts::PI).cos();
        num328 /= 2.0;
        num329 = 70.0;
    }
    let (cx, cy) = n.center();
    for j in 0..num327 {
        let a = j as f32 / num327 as f32 * std::f32::consts::TAU + rot;
        let (sa, ca) = a.sin_cos();
        let k = 1.0 - num328;
        let col = [
            (c[0] + (white[0] - c[0]) * amount10) * fade * k,
            (c[1] + (white[1] - c[1]) * amount10) * fade * k,
            (c[2] + (white[2] - c[2]) * amount10) * fade * k,
            fade * k,
        ];
        // `position32 = Center + rotvec * 70 * num328`; the `- frame*scale/2
        // + halfSize*scale` pair cancels (frame == halfSize * 2).
        let pos = [cx + ca * num329 * num328, cy + sa * num329 * num328 + nudge];
        push_centered(
            r,
            pos,
            [ew * scale, eh * scale],
            [half[0] * scale, half[1] * scale],
            euv,
            col,
            rot,
            camera,
            zoom,
            screen,
        );
        quads += 1;
    }
    quads
}

/// The `Glow_{mask}` sheet key for a census mask id (`npc_glow::NPC_GLOW_RECORDS`).
fn npc_glow_sheet_name(mask: u16) -> Option<&'static str> {
    Some(match mask {
        11 => "Glow_11",
        31 => "Glow_31",
        32 => "Glow_32",
        33 => "Glow_33",
        34 => "Glow_34",
        48 => "Glow_48",
        49 => "Glow_49",
        50 => "Glow_50",
        100 => "Glow_100",
        109 => "Glow_109",
        110 => "Glow_110",
        136 => "Glow_136",
        137 => "Glow_137",
        138 => "Glow_138",
        139 => "Glow_139",
        141 => "Glow_141",
        142 => "Glow_142",
        144 => "Glow_144",
        145 => "Glow_145",
        146 => "Glow_146",
        147 => "Glow_147",
        150 => "Glow_150",
        151 => "Glow_151",
        154 => "Glow_154",
        155 => "Glow_155",
        157 => "Glow_157",
        158 => "Glow_158",
        159 => "Glow_159",
        160 => "Glow_160",
        161 => "Glow_161",
        163 => "Glow_163",
        166 => "Glow_166",
        167 => "Glow_167",
        169 => "Glow_169",
        170 => "Glow_170",
        171 => "Glow_171",
        172 => "Glow_172",
        253 => "Glow_253",
        254 => "Glow_254",
        255 => "Glow_255",
        286 => "Glow_286",
        287 => "Glow_287",
        288 => "Glow_288",
        290 => "Glow_290",
        350 => "Glow_350",
        352 => "Glow_352",
        360 => "Glow_360",
        _ => return None,
    })
}

/// The `Main.DrawNPC` GlowMask tint for one `npc_glow::NpcGlowTint` class
/// (`Main.cs:25511-26892`: literal `new Color(...)` bytes, `Color.White * k`
/// and `GetAlpha` cases).
fn npc_glow_tint(tint: crate::npc_glow::NpcGlowTint, n: &Npc, fade: f32) -> [f32; 4] {
    use crate::npc_glow::NpcGlowTint as T;
    let a0 = (255 - n.alpha) as f32 / 255.0;
    match tint {
        T::Grey255A0 => [a0, a0, a0, 0.0],
        T::Grey128A0 => {
            let v = (128 - (n.alpha / 2)) as f32 / 255.0;
            [v, v, v, 0.0]
        }
        T::Grey127A0 => {
            let v = (127 - (n.alpha / 2)) as f32 / 255.0;
            [v, v, v, 0.0]
        }
        T::Grey255A255 => [a0, a0, a0, a0],
        T::WhiteA0 => [1.0, 1.0, 1.0, 0.0],
        T::WhiteA100 => [1.0, 1.0, 1.0, 100.0 / 255.0],
        T::Grey200A100 => [
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
            100.0 / 255.0,
        ],
        T::Grey200A200 => [
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
        ],
        T::Grey200A0 => [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 0.0],
        T::White200 => [1.0, 1.0, 1.0, 200.0 / 255.0],
        T::Grey200A100Half => [
            100.0 / 255.0,
            100.0 / 255.0,
            100.0 / 255.0,
            50.0 / 255.0,
        ],
        // `Main.cs:26550-26557`: `Color(1,1,1,1) * 0.75f`; while `ai[0] > 0`
        // lerp to White by `clamp((ai[0] + 1) / 60)`, then A to 0; `* Opacity`.
        T::Turret387 => {
            let mut col = [0.75f32; 4];
            if n.ai[0] > 0.0 {
                let amount = ((n.ai[0] + 1.0) / 60.0).clamp(0.0, 1.0);
                for k in 0..4 {
                    col[k] += (1.0 - col[k]) * amount;
                }
                col[3] *= 1.0 - amount;
            }
            [col[0] * fade, col[1] * fade, col[2] * fade, col[3] * fade]
        }
        // `Main.cs:26752-26762`: (255-alpha) grey a0; the 414 tail recolours
        // to `(255-n, n, n, 255-n)` when `localAI[2] != 0` (the <0 +128 form).
        T::Crawltipede => {
            if n.kind == NpcKind::SolarCrawltipedeTail && n.local_ai[2] != 0.0 {
                let mut num303 = n.local_ai[2] as i32;
                if n.local_ai[2] < 0.0 {
                    num303 = 128 + (n.local_ai[2] as i32);
                }
                let num304 = 255 - num303;
                [
                    num304 as f32 / 255.0,
                    num303 as f32 / 255.0,
                    num303 as f32 / 255.0,
                    num304 as f32 / 255.0,
                ]
            } else {
                [a0, a0, a0, 0.0]
            }
        }
        // `Main.cs:26869-26875`: (128 - alpha/2) grey dimmed by `1 - shimmer`.
        T::Grey128A0Shimmer => {
            let mut b = (128 - (n.alpha / 2)) as f32;
            if n.shimmer_transparency > 0.0 {
                b = (b * (1.0 - n.shimmer_transparency)) as u8 as f32;
            }
            let v = b / 255.0;
            [v, v, v, 0.0]
        }
    }
}

/// The generic `Main.DrawNPC` GlowMask overlay pass, driven by the
/// `npc_glow::NPC_GLOW_RECORDS` census (`Main.cs:23873-26888` through
/// `npc_glow::body_glow_plan`): the `Bottom + 4 + num47 + num46 + gfxOffY`
/// anchor with `origin = halfSize` (the 392/394/395 Centre-floored anchor),
/// the per-row tint, the 653 `+3`, 518's `-10` origin and the 4-copy
/// `(64, 64, 64, 0)` ghost rings. The dedicated arms keep their own draws.
#[allow(clippy::too_many_arguments)]
fn draw_npc_glow_overlays(
    r: &mut SpriteRenderer,
    n: &Npc,
    lookups: Option<&assets::Lookups>,
    c: [f32; 3],
    fade: f32,
    w: f32,
    h: f32,
    fw: f32,
    frame_h: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> u32 {
    use crate::npc_glow::{NpcGlowGhosts, body_glow_plan};
    let Some(lookups) = lookups else {
        return 0;
    };
    // `Main.cs:25947-25956`: while 421 is latched onto the player (`ai[0] == 5`)
    // the arm draws at the player's Top and the body-arm switch is skipped.
    if n.kind == NpcKind::BrainSuckler && n.ai[0] == 5.0 {
        return 0;
    }
    let Some(plan) = body_glow_plan(texture_net_id(n.kind), n.variation_index) else {
        return 0;
    };
    let Some(gname) = npc_glow_sheet_name(plan.mask) else {
        return 0;
    };
    let Some((guv, gw, gh)) = lookups.glow_frame_uv(gname) else {
        return 0;
    };
    let scale = n.scale;
    // The C# passes `rCurrentNPC.frame` (the NPC's own pixel rect, `fw x
    // frame_h`) as the source rectangle of the glow texture: map that rect
    // into the glow sheet's UVs.
    let row = n.frame() as f32;
    let (du, dv) = (
        (guv[2] - guv[0]) * (fw / gw.max(1.0)),
        (guv[3] - guv[1]) * (frame_h / gh.max(1.0)),
    );
    let fuv = flip_uv(
        [
            guv[0],
            guv[1] + dv * row,
            guv[0] + du,
            guv[1] + dv * (row + 1.0),
        ],
        n.sprite_dir > 0,
    );
    let size = [fw * scale, frame_h * scale];
    let hs = [fw * 0.5, frame_h * 0.5];
    let origin = [(hs[0] + plan.origin_x) * scale, hs[1] * scale];
    let half_w = (w as i32 / 2) as f32;
    let pivot = if plan.centre_anchor {
        // `Main.cs:25154-25155`: `vec = (Center + (0, gfxOffY)).Floor()`.
        let (cx, cy) = n.center();
        [cx.floor(), (cy + n.gfx_off_y).floor()]
    } else {
        [
            n.x + half_w - fw * scale * 0.5 + hs[0] * scale,
            n.y + h - frame_h * scale
                + plan.y_plus
                + hs[1] * scale
                + npc_anchor_nudge(n)
                + n.gfx_off_y,
        ]
    };
    let tint = npc_glow_tint(plan.tint, n, fade);
    let ghost_tint = [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 0.0];
    let ghosts = if n.kind == NpcKind::SolarSelenian && n.ai[2] < -6.0 {
        NpcGlowGhosts::UnitXAfter
    } else {
        plan.ghosts
    };
    let push_ghost = |r: &mut SpriteRenderer, off: [f32; 2]| {
        push_centered(
            r,
            [pivot[0] + off[0], pivot[1] + off[1]],
            size,
            origin,
            fuv,
            ghost_tint,
            n.rotation,
            camera,
            zoom,
            screen,
        );
    };
    let mut quads = 0u32;
    if ghosts == NpcGlowGhosts::UnitXBefore {
        for i in 0..4u32 {
            let a = i as f32 * std::f32::consts::FRAC_PI_2;
            let (sx, cx) = a.sin_cos();
            push_ghost(r, [cx * plan.ghost_base, sx * plan.ghost_base]);
            quads += 1;
        }
    }
    push_centered(r, pivot, size, origin, fuv, tint, n.rotation, camera, zoom, screen);
    quads += 1;
    match ghosts {
        NpcGlowGhosts::None | NpcGlowGhosts::UnitXBefore => {}
        NpcGlowGhosts::UnitXAfter => {
            for i in 0..4u32 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2;
                let (sx, cx) = a.sin_cos();
                push_ghost(r, [cx * 4.0, sx * 4.0]);
                quads += 1;
            }
        }
        NpcGlowGhosts::Velocity => {
            // `rCurrentNPC.GetAlpha(npcColor).ToVector3() - 0.5` length.
            let ga = |v: f32| ((((v * 255.0) as u8 as f32) * fade) as u8) as f32 / 255.0;
            let len = ((ga(c[0]) - 0.5).powi(2)
                + (ga(c[1]) - 0.5).powi(2)
                + (ga(c[2]) - 0.5).powi(2))
            .sqrt();
            let radius = plan.ghost_base + len * plan.ghost_base;
            for i in 0..4u32 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2;
                let (sx, cx) = a.sin_cos();
                push_ghost(
                    r,
                    [
                        (n.vx * cx - n.vy * sx) * radius,
                        (n.vx * sx + n.vy * cx) * radius,
                    ],
                );
                quads += 1;
            }
        }
    }
    quads
}

#[deny(unreachable_patterns)]
pub(crate) fn draw_npcs(
    r: &mut SpriteRenderer,
    assets: &NpcAssets,
    npcs: &[Npc],
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    pass: NpcDrawPass,
    // W4-d125 draw phase: the HallowBoss arm's `NPC.ShouldEmpressBeEnraged`
    // inputs (`Main.dayTime`/`remixWorld`/`empressRageMode`/`worldSurface`)
    // + the arm-frame picker's `Main.expertMode` (the player-buff mirror,
    // the npc.rs adapter's convention). `None` = no world context (the
    // test/UI callers): the enrage gate rests false, expert false.
    empress_ctx: Option<EmpressDrawCtx>,
    // W4-c39: the party-hat context (`Main.DrawNPCExtras`, `Main.cs:26914`):
    // `BirthdayParty.PartyIsUp`, the moon phase + day flag (the colour hash)
    // and the lookups the Extra_72 hat strip rides.
    party: Option<(bool, i32, bool, &assets::Lookups)>,
    // W4-d70: `MoonLordScreenShaderData.LatestFilterStrength` - the
    // `GetMoonLordColoring` (`Main.cs:26325`) input for the Moon Lord family.
    latest_filter_strength: f32,
    // `Main.cs:24071-24099` - the Statue Mimic's six-cell composite reads
    // `TextureAssets.Tile[105]` (the port's world tile sheet). `None` (the
    // capture/UI callers and a world without a statue) falls back to the
    // NPC_690 sprite.
    lookups: Option<&assets::Lookups>,
) -> u32 {
    let mut quads = 0;
    // `Main.CacheNPCDraws`'s Moon Moon list is rebuilt once per frame;
    // compute it once here (only when this pass needs it). B06: the cached
    // list walks FORWARD (core -> hand0 -> hand1 -> head), unlike the normal
    // `DrawNPCs` reverse slot walk.
    let (moon_moon, moon_order) = if pass == NpcDrawPass::MoonMoon {
        moon_moon_cache(npcs)
    } else {
        (Vec::new(), Vec::new())
    };
    // R-23: `Main.cs:22748` walks `maxNPCs-1 -> 0`, so the lowest slot is
    // drawn last (on top). The ascending walk reversed the overlap order.
    // The cached passes are the exceptions: `DrawCachedNPCs` walks its cached
    // list forward (`Main.cs:38191`), and `CacheNPCDraws` fills the
    // BehindNonSolid list slot-ascending (`Main.cs:39115/39174-39176`), so
    // both MoonMoon and the Eternia Crystal pass keep ascending order
    // (c19875). The Golem family's reverse spawn slot is restored by
    // `npc_draw_order` (c2104).
    let order: Vec<usize> = if pass == NpcDrawPass::MoonMoon {
        moon_order
    } else if pass == NpcDrawPass::BehindNonSolid {
        (0..npcs.len()).collect()
    } else {
        npc_draw_order(npcs)
    };
    // c2088: the HallowBoss draw's remix enrage scan (`NPC.cs:46494-46502`)
    // reads the FIRST type-636 slot, resolved from the live NPC list.
    let empress_scan_center = empress_remix_scan_center(npcs);
    for &idx in &order {
        let npc = &npcs[idx];
        // `Main.cs:22333-22336` - the `hide` + `behindTiles` filter, plus
        // the cache-layer membership (`CacheNPCDraws`, `:38080-38146`).
        if !npc_in_pass(npc, &moon_moon, idx, pass) {
            continue;
        }
        // The C# wraps the whole NPC draw with `position += offset`
        // (`Main.cs:22335`, restored at `:22450`) — the port clones the NPC
        // and adds the accumulator to its position, which every arm derives
        // its anchor from. Zero on the host / single-player.
        let n_owned = npc.offset_clone();
        let n: &Npc = if npc.net_offset == Vec2::ZERO {
            npc
        } else {
            &n_owned
        };
        let (cx, cy) = n.center();
        let tx = (cx / TILE_PX) as i32;
        let ty = (cy / TILE_PX) as i32;
        let l = light.get(tx, ty);
        let c = style.shade(l, tx, ty, anim_time);
        // W4-g78 wiring — the behind-tiles black-out scan
        // (`Main.cs:23362-23377`): BEFORE the tint chain, a behind-tiles
        // NPC whose ±8 px box overlaps ANY zero-brightness cell paints
        // BLACK (`Lighting.Brightness == 0f` — the raw light, NOT the
        // brightness-scaled shade, so the port tests the raw `l` sum; the
        // 113/114 Wall of Flesh pair is exempt). This is the C# order the
        // tint chain then runs on (a blacked-out ichored NPC still goes
        // yellow — the chain's ichor REPLACE lifts it).
        let c = if pass.is_behind()
            && !matches!(n.kind, NpcKind::WallOfFlesh | NpcKind::WallOfFleshEye)
        {
            let (bw, bh) = n.size();
            let x0 = ((n.x - 8.0) / 16.0) as i32;
            let x1 = ((n.x + bw + 8.0) / 16.0) as i32;
            let y0 = ((n.y - 8.0) / 16.0) as i32;
            let y1 = ((n.y + bh + 8.0) / 16.0) as i32;
            let mut blacked = false;
            for lx in x0..=x1 {
                for ly in y0..=y1 {
                    let b = light.get(lx, ly);
                    if b[0] + b[1] + b[2] == 0.0 {
                        blacked = true;
                    }
                }
            }
            if blacked { [0.0, 0.0, 0.0] } else { c }
        } else {
            c
        };
        // W4-g78 wiring — `Main.DrawNPC`'s `npcColor =
        // rCurrentNPC.GetNPCColorTintedByBuffs(npcColor)` (`Main.cs:23379`):
        // the 14-arm debuff tint chain (midas/ichor/poison/… — the family
        // research/76 censused as MISSING) runs on the light colour BEFORE
        // the per-kind draw tints. The C# colour is bytes (`Lighting.GetColor`
        // `Lighting.cs:216-242`: `(int)(v * GlobalBrightness * 255)` clamp
        // 255); the port's `shade` already applied the brightness + clamp,
        // so the byte round-trip is the `pylons.rs::color_bytes` convention.
        // UNCONDITIONAL round-trip (c19876): C# `Main.cs:23379` calls
        // `GetNPCColorTintedByBuffs(npcColor)` for EVERY NPC on the byte
        // colour `Lighting.GetColor` produced. `GetNPCColorTintedByBuffs`
        // itself returns early when `!canDisplayBuffs` (`NPC.cs:92284-92287`),
        // otherwise the chain (identity when no flag is set) runs on the byte
        // colour. `hunter_active` is the perspective player's
        // `detectCreature` (`EmpressDrawCtx::hunter_active`, fed from
        // `player.detect_creature` by the world-draw constructors). The chain
        // is PURE (zero RNG); the G6 `npc_key` hashes the tint-relevant buff
        // bar (`npc.rs::render_key` → `npc_hunter_tint::tint_key`) and, while
        // the potion is armed, `npc_hunter_tint::hunter_key`. The behind-tiles
        // black-out scan (`Main.cs:23362-23377`) that PRECEDES the chain in
        // C# is WIRED above (the same window).
        let c = {
            let hunter_active = empress_ctx.map_or(false, |e| e.hunter_active);
            let f = if hunter_active {
                let friendly = crate::npc_hunter_tint::appears_friendly_to_hunter_potion(n);
                crate::npc_hunter_tint::tint_flags_from_buffs_with(n, true, friendly)
            } else {
                crate::npc_hunter_tint::tint_flags_from_buffs(n)
            };
            if f.can_display_buffs {
                let bytes = [
                    (c[0] * 255.0) as u8,
                    (c[1] * 255.0) as u8,
                    (c[2] * 255.0) as u8,
                    255,
                ];
                let t = crate::npc_hunter_tint::npc_color_tinted_by_buffs(bytes, &f);
                [t[0] as f32 / 255.0, t[1] as f32 / 255.0, t[2] as f32 / 255.0]
            } else {
                c
            }
        };
        // The width + the height: the Golem family's draw anchors the
        // frame off the box's bottom edge (the vanilla's
        // `position.Y + height + 4`, `Main.cs:25513`) and the Deerclops'
        // off `Bottom` (`Main.cs:26337`).
        let (w, h) = n.size();
        // `Main.cs:24071-24099` — the Statue Mimic is NOT an NPC sprite: the
        // arm calls `LoadTiles(105)` and assembles the tile-105 statue from a
        // 2x3 grid of 16x16 cells at `Center - (0, 3)`, indexed by
        // `ai[1] % 55` (X pair) / `ai[1] / 55` (Y triplet, `+3` when
        // `direction == 1`). The NPC_690 arm below stays as the fallback for a
        // world whose Tiles_105 sheet is not packed.
        if n.kind == NpcKind::StatueMimic {
            if let Some(tile) = lookups
                .and_then(|l| l.tiles.get(105))
                .and_then(|t| t.as_ref())
            {
                let num92 = n.ai[1] as i32;
                let num95 = num92 % 55;
                let mut num96 = num92 / 55;
                // c19877-c19880: `Main.cs:24085` tests `direction == 1` (the
                // port's `facing`; AI_126 writes only `facing`, never
                // `sprite_dir`, which stays at its -1 default).
                if n.facing == 1 {
                    num96 += 3;
                }
                let center = snap_to_screen(
                    [n.x + w * 0.5, n.y + h * 0.5 - 3.0],
                    camera,
                    zoom,
                    screen,
                );
                // `rCurrentNPC.GetAlpha(npcColor)` (`NPC.cs:93406-93412`).
                let alpha = 1.0 - n.alpha as f32 / 255.0;
                let statue_tint = [c[0] * alpha, c[1] * alpha, c[2] * alpha, alpha];
                let (s, co) = n.rotation.sin_cos();
                for num97 in 0..2i32 {
                    for num98 in 0..3i32 {
                        let fx = num95 * 2 + num97;
                        let fy = num96 * 3 + num98;
                        if fx < 0 || fy < 0 {
                            continue;
                        }
                        let idx = fy as u32 * tile.cols + fx as u32;
                        let Some(frame) = tile.frames.get(idx as usize) else {
                            continue;
                        };
                        // `origin6 = (1 - num97, 1.5 - num98) * 16`
                        // (`Main.cs:24096`).
                        let origin = [
                            (1 - num97) as f32 * 16.0,
                            (1.5 - num98 as f32) * 16.0,
                        ];
                        let top_left = [
                            center[0] - origin[0] * co + origin[1] * s,
                            center[1] - origin[0] * s - origin[1] * co,
                        ];
                        r.push_sprite_rot(top_left, [16.0, 16.0], frame.uv, statue_tint, n.rotation);
                        quads += 1;
                    }
                }
                continue;
            }
        }
        // c19901/c19903/c19904/c19905 — `Main.cs:24590-24666` (`case 549`,
        // DD2LanePortal): draws its OWN sheet NPC_549 at `Centre` with
        // `origin = (70, 135)`, the `localAI[0]` grow-in scale/alpha, the
        // >=120 second copy, the three `DrawElderEye` draws (`Extra[78]`) and
        // the <120 three-copy ring. The portal is NOT one of the four Lunar
        // pillars (`Main.cs:24677-24681`).
        if n.kind == NpcKind::DD2LanePortal {
            if let Some(tex) = assets.npc_sheet(549) {
                let pd_fade = 1.0 - n.alpha as f32 / 255.0;
                let fh = vanilla_row_h(tex, npc_rows(549));
                let flip = n.sprite_dir > 0;
                let (cx, cy) = n.center();
                let center = [cx, cy];
                let num360 = n.local_ai[0];
                let alpha9 = npc_get_alpha_f461(NpcKind::DD2LanePortal, c, pd_fade);
                let mut scale10 = n.scale;
                if num360 < 120.0 {
                    scale10 *= num360 / 240.0 + 0.5;
                }
                let lerp3 = (num360 / 120.0).clamp(0.0, 1.0);
                let mut num361 = 32.0 + (0.0 - 32.0) * lerp3;
                let mut color48 = alpha9;
                color48[3] = alpha9[3] + (0.0 - alpha9[3]) * lerp3;
                for ch in color48.iter_mut() {
                    *ch *= lerp3;
                }
                if num360 >= 120.0 {
                    color48 = alpha9;
                }
                let psize = [tex.w * scale10, fh * scale10];
                let porigin = [70.0 * scale10, 135.0 * scale10];
                let puv = flip_uv(npc_frame_uv(tex, fh, n.frame()), flip);
                push_centered(
                    r, center, psize, porigin, puv, color48, n.rotation, camera, zoom, screen,
                );
                quads += 1;
                // y4 = (((ai[0] + 54f) % 180f - 120f) / 180f * 2f * TAU)`
                // `.ToRotationVector2().Y`.
                let rem = (n.ai[0] + 54.0) % 180.0;
                let y4 = (((rem - 120.0) / 180.0) * 2.0 * std::f32::consts::TAU).sin();
                if num360 >= 120.0 {
                    num361 = y4 * 0.0;
                    color48[3] *= 0.5;
                    let f = y4 / 2.0 + 0.5;
                    for ch in color48.iter_mut() {
                        *ch *= f;
                    }
                    // `num362 = 1`: one copy (offset `* 0`).
                    push_centered(
                        r, center, psize, porigin, puv, color48, n.rotation, camera, zoom,
                        screen,
                    );
                    quads += 1;
                }
                // Elder-eye cadence (`:24626-24655`).
                let mut num364 = n.ai[0] / 180.0 - 0.76;
                if num364 < 0.0 {
                    num364 += 1.0;
                }
                let mut num365 = 0.0f32;
                let mut num366 = 0.0f32;
                if (0.6..=0.8).contains(&num364) {
                    num365 = ((num364 - 0.6) / 0.2).clamp(0.0, 1.0);
                    num366 = 0.75 + (0.85 - 0.75) * num365;
                }
                if (0.8..=0.93).contains(&num364) {
                    num365 = 1.0 - ((num364 - 0.8) / 0.13);
                    num366 = 1.3 + (0.85 - 1.3) * num365;
                }
                let num369 = ((num360 - 100.0) / 40.0).clamp(0.0, 1.0);
                if let Some((euv, ew, eh)) = lookups.and_then(|l| l.glow_frame_uv("Extra_78")) {
                    let rows = 8.0f32;
                    let row_h = eh / rows;
                    let row = n.frame().min(7) as f32;
                    let dv = (euv[3] - euv[1]) / rows;
                    let ruv = [
                        euv[0],
                        euv[1] + dv * row,
                        euv[2],
                        euv[1] + dv * (row + 1.0),
                    ];
                    let eye_pos = [center[0], center[1] - 150.0];
                    let draw_eye =
                        |r: &mut SpriteRenderer, quads: &mut u32, op: f32, sc: f32, col: [f32; 4]| {
                            push_centered(
                                r,
                                eye_pos,
                                [ew * sc, row_h * sc],
                                [68.0 * sc, 94.0 * sc],
                                ruv,
                                [
                                    col[0] * op,
                                    col[1] * op,
                                    col[2] * op,
                                    col[3] * op,
                                ],
                                0.0,
                                camera,
                                zoom,
                                screen,
                            );
                            *quads += 1;
                        };
                    let op1 = 0.75 * num369;
                    draw_eye(r, &mut quads, op1, 0.75, [1.0, 1.0, 1.0, 1.0]);
                    let k = y4 / 2.0 + 0.5;
                    draw_eye(r, &mut quads, op1, 0.75, [k, k, k, 127.0 / 255.0 * k]);
                    if num365 > 0.0 && num366 > 0.0 {
                        draw_eye(
                            r,
                            &mut quads,
                            num365 * 0.5,
                            num366,
                            [1.0, 1.0, 1.0, 127.0 / 255.0],
                        );
                    }
                }
                if num360 < 120.0 {
                    let num370 =
                        std::f32::consts::TAU * lerp3 * lerp3.powi(2) * 2.0 + lerp3;
                    let mut c2 = color48;
                    c2[3] = alpha9[3] * lerp3.powi(2) * 0.5;
                    for j in 0..3u32 {
                        let a = num370 + std::f32::consts::TAU / 3.0 * j as f32;
                        let (s, co) = a.sin_cos();
                        push_centered(
                            r,
                            [center[0] + co * num361, center[1] + s * num361],
                            psize,
                            porigin,
                            puv,
                            c2,
                            n.rotation,
                            camera,
                            zoom,
                            screen,
                        );
                        quads += 1;
                    }
                }
            }
            continue;
        }
        // c19907 — the SolarDrakomireRider (416) snaps to its mount, the
        // SolarDrakomire (415) at `ai[0]` (`Main.cs:25613-25645`); `None`
        // keeps the rider's own Bottom.
        let rider_mount: Option<&Npc> = if n.kind == NpcKind::SolarDrakomireRider {
            let slot = n.ai[0] as i32;
            if slot >= 0 {
                npcs.get(slot as usize)
                    .filter(|m| m.kind == NpcKind::SolarDrakomire && m.hp > 0)
            } else {
                None
            }
        } else {
            None
        };
        let (tex, frame_h, size, pos) = match n.kind {
            NpcKind::Slime => (
                assets.slime.as_ref(),
                26.0,
                // The 32x26 frame scales with the variant
                // (`SetDefaults_ForNetId`'s size scale) and is anchored at the
                // frame centre over the hitbox centre (`Main.DrawNPC`'s
                // `origin = frame.Size() / 2`).
                [32.0 * n.slime.stats().scale, 26.0 * n.slime.stats().scale],
                [
                    cx - 16.0 * n.slime.stats().scale,
                    cy - 13.0 * n.slime.stats().scale,
                ],
            ),
            // The eye rides the generic anchor like the C#'s generic path
            // (`Main.cs:26088-26089`): NPC_2 is 38x48 — two 24-px rows —
            // and the v2 magic `[n.x - 4, n.y + 2]` drew it 10 px above the
            // C# anchor. The centred base plus `generic_anchor_shift_y`
            // lands the frame's bottom 4 px below the box.
            NpcKind::DemonEye => generic_anchor(assets.eye.as_ref(), 2, n, w, h),
            NpcKind::WanderingEye => (
                assets.wandering_eye.as_ref(),
                // `Main.npcFrameCount[133] = 4` (Main.cs:2047-2119).
                assets.wandering_eye.as_ref().map_or(24.0, |t| t.h / 4.0),
                assets
                    .wandering_eye
                    .as_ref()
                    .map_or([38.0, 24.0], |t| [38.0, t.h / 4.0]),
                [cx - 19.0, cy - 12.0],
            ),
            // The humanoid walkers: the sheet's real row at the generic
            // anchor (the frame centred on the box's centre-X, its centre
            // 4 px below the box's bottom, `Main.cs:26088-26089`); the
            // rows ride each kind's `Main.npcFrameCount` (`npc.rs`'s
            // `humanoid_frame_count`). The Zombie rides the same anchor over
            // NPC_3 — 38x144, three 48-px rows (`Main.npcFrameCount[3]` = 3,
            // `Main.cs:2047-2119`); dividing by 1 squeezed all three rows into
            // one quad.
            NpcKind::Zombie => humanoid_draw(assets.zombie.as_ref(), 3, n, w, h),
            NpcKind::Guide => humanoid_draw(assets.guide.as_ref(), 26, n, w, h),
            NpcKind::Merchant => humanoid_draw(assets.merchant.as_ref(), 25, n, w, h),
            NpcKind::Dryad => humanoid_draw(assets.dryad.as_ref(), 21, n, w, h),
            NpcKind::Nurse => humanoid_draw(assets.nurse.as_ref(), 23, n, w, h),
            NpcKind::ArmsDealer => humanoid_draw(assets.arms_dealer.as_ref(), 25, n, w, h),
            NpcKind::Demolitionist => humanoid_draw(assets.demolitionist.as_ref(), 25, n, w, h),
            NpcKind::Painter => humanoid_draw(assets.painter.as_ref(), 25, n, w, h),
            NpcKind::WitchDoctor => humanoid_draw(assets.witch_doctor.as_ref(), 26, n, w, h),
            NpcKind::Clothier => humanoid_draw(assets.clothier.as_ref(), 23, n, w, h),
            NpcKind::TravellingMerchant => humanoid_draw(
                assets.travelling_merchant.as_ref(),
                26,
                n,
                w,
                h,
            ),
            // The Angler: the same humanoid shape over NPC_369 — 23 rows
            // (`Main.npcFrameCount[369]`, `Main.cs:2047-2119`).
            NpcKind::Angler => humanoid_draw(assets.angler.as_ref(), 23, n, w, h),
            // The Wizard/Mechanic: the same humanoid shape over
            // NPC_108/124 — 23 rows each (`Main.cs:2047-2119`/`:2047-2119`).
            NpcKind::Wizard => humanoid_draw(assets.wizard.as_ref(), 23, n, w, h),
            NpcKind::Mechanic => humanoid_draw(assets.mechanic.as_ref(), 23, n, w, h),
            // The Stylist (23 rows) and the Tax Collector (25 rows,
            // `Main.cs:2047-2119`) ride the same humanoid anchor.
            NpcKind::Stylist => humanoid_draw(assets.stylist.as_ref(), 23, n, w, h),
            NpcKind::TaxCollector => humanoid_draw(assets.tax_collector.as_ref(), 25, n, w, h),
            // The Golfer: the same humanoid shape over NPC_588 — 25 rows
            // (`Main.cs:2047-2119`).
            NpcKind::Golfer => humanoid_draw(assets.golfer.as_ref(), 25, n, w, h),
            // The Zoologist and the Princess: the same humanoid shape over
            // NPC_633/663 — 23 rows each (`Main.cs:2047-2119`/`:2047-2119`).
            NpcKind::Zoologist => humanoid_draw(assets.zoologist.as_ref(), 23, n, w, h),
            NpcKind::Princess => humanoid_draw(assets.princess.as_ref(), 23, n, w, h),
            // The Dye Trader (25 rows) and the Party Girl (23 rows).
            NpcKind::DyeTrader => humanoid_draw(assets.dye_trader.as_ref(), 25, n, w, h),
            NpcKind::PartyGirl => humanoid_draw(assets.party_girl.as_ref(), 23, n, w, h),
            // W4-g10 lane 3 — the town pets ride the same humanoid anchor
            // over their own sheets: the cat/dog's 28 rows, the bunny's 27
            // and the town slimes' 14 (`Main.npcFrameCount`, `Main.cs:2047-2119`/
            // `:2047-2119`/`:2047-2119`; the pet walk/idle bands animate
            // through them in `npc.rs`'s `find_frame` pet arms).
            NpcKind::TownCat => humanoid_draw(assets.npc_sheet(637), 28, n, w, h),
            NpcKind::TownDog => humanoid_draw(assets.npc_sheet(638), 28, n, w, h),
            NpcKind::TownBunny => humanoid_draw(assets.npc_sheet(656), 27, n, w, h),
            NpcKind::TownSlimeBlue => humanoid_draw(assets.npc_sheet(670), 14, n, w, h),
            NpcKind::TownSlimeGreen => humanoid_draw(assets.npc_sheet(678), 14, n, w, h),
            NpcKind::TownSlimeOld => humanoid_draw(assets.npc_sheet(679), 14, n, w, h),
            NpcKind::TownSlimePurple => humanoid_draw(assets.npc_sheet(680), 14, n, w, h),
            NpcKind::TownSlimeRainbow => humanoid_draw(assets.npc_sheet(681), 14, n, w, h),
            NpcKind::TownSlimeRed => humanoid_draw(assets.npc_sheet(682), 14, n, w, h),
            NpcKind::TownSlimeYellow => humanoid_draw(assets.npc_sheet(683), 14, n, w, h),
            NpcKind::TownSlimeCopper => humanoid_draw(assets.npc_sheet(684), 14, n, w, h),
            // The sleeping Golfer: NPC_589's sheet over the flat 18x34
            // body.
            // The six rescue kinds draw their REAL sheet frame at the generic
            // anchor with `SetDefaults`' 0.9 scale (deep_render_npc §1).
            NpcKind::SleepingGolfer => {
                scaled_anchor(assets.sleeping_golfer.as_ref(), 13, n, w, h)
            }
            NpcKind::WebbedStylist => {
                scaled_anchor(assets.webbed_stylist.as_ref(), 1, n, w, h)
            }
            NpcKind::BoundWizard => scaled_anchor(assets.bound_wizard.as_ref(), 1, n, w, h),
            NpcKind::BoundMechanic => {
                scaled_anchor(assets.bound_mechanic.as_ref(), 1, n, w, h)
            }
            NpcKind::SleepingAngler => {
                scaled_anchor(assets.sleeping_angler.as_ref(), 2, n, w, h)
            }
            // The Eye of Cthulhu is drawn by its own arm further down (the
            // 110x996 sheet's six 166-px rows, `Main.npcFrameCount[4]` = 6).
            // The v1 arm that stood here — `t.h / 2` over a 100x110 quad at
            // the box's corner — sampled HALF the sheet into one sprite and
            // silently shadowed the faithful arm.
            // The Queen Bee: the 2-frame 66x66 sheet.
            // NPC_222 is 172x1824 — twelve 152-px rows
            // (`Main.npcFrameCount[222]` = 12, `Main.cs:2047-2119`; the v1
            // divided by 2 and drew a 66x66 quad at the box's corner,
            // sampling a 912-px slice of the sheet as "one frame").
            NpcKind::QueenBee => boss_draw(assets.queen_bee.as_ref(), 12, n, w, h),
            // The Skeletron head: the single-frame 80x102 sheet.
                        // NPC_35 is 114x264 — two 132-px rows (`Main.npcFrameCount[35]` =
            // 2: the portrait row plus the red-hat row); the v1 drew an
            // 80x102 box quad from `t.h`.
            NpcKind::SkeletronHead => boss_draw(assets.skeletron_head.as_ref(), 2, n, w, h),
            // The WoF: the single-frame sheet over the 120x120 hitbox.
                        // NPC_113 is 142x212 — two 106-px rows
            // (`Main.npcFrameCount[113]` = 2, `Main.cs:2047-2119`; the v1 read
            // `t.h` as the frame height and drew a 120x120 box quad).
            NpcKind::WallOfFlesh => boss_draw(assets.wof.as_ref(), 2, n, w, h),
            // The hungry: `Main.npcFrameCount[115] = 3` frames of 30×30; the
            // leech segments: 1 frame of 14×14.
                        // NPC_115 is 44x114 — three 38-px rows
            // (`Main.npcFrameCount[115]` = 3); the v1 kept the row height but
            // drew a 30x30 box quad.
            NpcKind::Hungry => boss_draw(assets.hungry.as_ref(), 3, n, w, h),
            // NPC_117 is 18x30 — one frame (`Main.npcFrameCount[117]` = 1); the
            // v1 drew a 14x14 box quad.
            // F459 c2083 (a16-015) — `NPC_117`/`NPC_118`/`NPC_119` are the
            // three distinct Leech sheets (`NPCID.LeechHead/Body/Tail =
            // 117/118/119`, `NPCID.cs:11305-11309`); the generic draw keys
            // `TextureAssets.Npc[type]` on the type (`Main.cs:26089`).
            // NPC_117/118/119 are all packed in `assets.rs`'s
            // `STATIC_SHEET_NAMES`; the body/tail still fall back to the head
            // sheet when their own field is `None` (decode-failure guard).
            NpcKind::LeechHead | NpcKind::LeechBody | NpcKind::LeechTail => {
                boss_draw(leech_sheet(assets, n.kind), 1, n, w, h)
            }
            // The frost trio: the 4/5/7-frame strips over the 26x40 frames.
            NpcKind::SnowmanGangsta | NpcKind::MisterStabby | NpcKind::SnowBalla => {
                let (tex, frames) = match n.kind {
                    NpcKind::SnowmanGangsta => (assets.snowman_gangsta.as_ref(), 4.0),
                    NpcKind::MisterStabby => (assets.snow_balla.as_ref(), 5.0),
                    _ => (assets.mystery_snowman.as_ref(), 7.0),
                };
                (
                    tex,
                    tex.map_or(40.0, |t| t.h / frames),
                    [26.0, 40.0],
                    [n.x, n.y],
                )
            }
            // The martians: one sheet per kind at the generic anchor — the
            // Officer's 9 rows of 46, the Grunt's 9 of 44, the Engineer's
            // 11 of 46, the Gigazapper's 9 of 46 (`Main.npcFrameCount`,
            // `Main.cs:2047-2119`); the v1 shared NPC_383 across all four and
            // drew the 18x40 box.
            NpcKind::MartianOfficer => martian_draw(assets.martian_officer.as_ref(), 9, n, w, h),
            NpcKind::GrayGrunt => martian_draw(assets.gray_grunt.as_ref(), 9, n, w, h),
            NpcKind::MartianEngineer => {
                martian_draw(assets.martian_engineer.as_ref(), 11, n, w, h)
            }
            NpcKind::GigaZapper => martian_draw(assets.gigazapper.as_ref(), 9, n, w, h),
            // The probe: the 8-frame NPC_399 strip over the 42x72 frames
            // (80-px rows — the v1's box-sized quad sliced the row).
            NpcKind::MartianProbe => martian_draw(assets.martian_probe.as_ref(), 8, n, w, h),
            // The drone: the 2-frame NPC_388 strip over the 40x30 frames.
            NpcKind::MartianDrone => martian_draw(assets.martian_drone.as_ref(), 2, n, w, h),
            // The bubble: `Main.DrawNPCDirect`'s `if (type == 384) break`
            // (`Main.cs:25041-25044`) — the bubble NEVER draws on its own
            // path; the Officer's arm draws NPC_384 as its shield overlay
            // (`Main.cs:25773-25777`, gated on the Officer's ai[2] owner
            // slot). The overlay rides the Officer's AI/draw wave — until
            // then the bubble draws nothing, exactly like the C#'s own
            // pass.
            NpcKind::ForceBubble => (None, 40.0, [18.0, 40.0], [n.x, n.y]),
            // The Tesla Turret: the 2-frame NPC_387 strip over the 20x50
            // frames (`Main.npcFrameCount[387]` = 2). The C#'s
            // GlowMask[32] overlay (`Main.cs:25961-25972`) is unmodelled
            // like every other glow mask in the port.
            NpcKind::MartianTurret => martian_draw(assets.martian_turret.as_ref(), 2, n, w, h),
            // The shooters: `NPC_381`'s 9 rows of 48 / `NPC_382`'s 9 of 46.
            NpcKind::BrainScrambler => {
                martian_draw(assets.brain_scrambler.as_ref(), 9, n, w, h)
            }
            NpcKind::RayGunner => martian_draw(assets.ray_gunner.as_ref(), 9, n, w, h),
            // The rider: the 5-frame NPC_390 strip over the 18x40 frames.
            NpcKind::ScutlixRider => martian_draw(assets.scutlix_rider.as_ref(), 5, n, w, h),
            // The carrier: the 6-frame NPC_391 strip over the 60x40 frames.
            NpcKind::Scutlix => martian_draw(assets.scutlix.as_ref(), 6, n, w, h),
            // The saucer family (`Main.cs:24586-24612`): every mount draws
            // at the CENTRE rotated by the core's inherited rotation — the
            // shell's 4 frames of 96, the turret's 18 of 32, the cannon's
            // 8 of 34, the core's 11 of 40.
            NpcKind::MartianSaucer => saucer_draw(assets.saucer.as_ref(), 4, n, w, h),
            NpcKind::MartianSaucerTurret => {
                saucer_draw(assets.saucer_turret.as_ref(), 18, n, w, h)
            }
            NpcKind::MartianSaucerCannon => {
                saucer_draw(assets.saucer_cannon.as_ref(), 8, n, w, h)
            }
            NpcKind::MartianSaucerCore => saucer_draw(assets.saucer_core.as_ref(), 11, n, w, h),
            // The Dutchman: the 1-frame ship strip + the cannons'
            // 9-frame strip.
            NpcKind::FlyingDutchman => {
                let fw = assets.dutchman.as_ref().map_or(590.0, |t| t.w);
                // `Main.cs:24643-24645`: Centre with `origin =
                // frame.OriginFlip((208, 460), spriteEffects)` — when the
                // sprite is flipped the pivot becomes `frame.Width - 208`,
                // so the unmirrored port shifted the whole ship 174 px.
                let ox = if n.sprite_dir > 0 { fw - 208.0 } else { 208.0 };
                (
                    assets.dutchman.as_ref(),
                    assets.dutchman.as_ref().map_or(534.0, |t| t.h),
                    [590.0, 534.0],
                    [n.x + w * 0.5 - ox, n.y + h * 0.5 - 460.0],
                )
            }
            NpcKind::FlyingDutchmanCannon => (
                assets.dutchman_cannon.as_ref(),
                assets.dutchman_cannon.as_ref().map_or(48.0, |t| t.h / 9.0),
                [48.0, 48.0],
                [n.x, n.y],
            ),
            // The DD2 goblin attackers: ONE sheet per tier — NPC_552 (tier
            // 1) 58x672, NPC_553 (tier 2) 66x672, NPC_554 (tier 3) 66x672,
            // all 14 rows (`Main.npcFrameCount[552..554] = 14`,
            // `Main.cs:2047-2119`). The v1 read NPC_553 for all three and drew
            // every one inside an 18x40 box at the hitbox corner, so the
            // tiers shared one artwork and the art sampled a 48-px slice.
            NpcKind::DD2GoblinT1 | NpcKind::DD2GoblinT2 | NpcKind::DD2GoblinT3 => {
                let t = match n.kind {
                    NpcKind::DD2GoblinT1 => assets.dd2_goblin_t1.as_ref(),
                    NpcKind::DD2GoblinT3 => assets.dd2_goblin_t3.as_ref(),
                    _ => assets.dd2_goblins.as_ref(),
                };
                generic_anchor(t, 14, n, w, h)
            }
            // The bombers: NPC_555/556/557 are 46x986 with 17 rows each
            // (`Main.npcFrameCount[555..557] = 17`) — each tier has its own
            // art (`DrawNPCDirect` reads `TextureAssets.Npc[type]`).
            NpcKind::DD2GoblinBomberT1 | NpcKind::DD2GoblinBomberT2 | NpcKind::DD2GoblinBomberT3 => {
                let t = match n.kind {
                    NpcKind::DD2GoblinBomberT1 => assets.dd2_bombers.as_ref(),
                    NpcKind::DD2GoblinBomberT3 => assets.dd2_bombers_t3.as_ref(),
                    _ => assets.dd2_bombers_t2.as_ref(),
                };
                generic_anchor(t, 17, n, w, h)
            }
            // The skeletons' materialise strips: NPC_566/567 are 48x468 with
            // 9 rows (`Main.npcFrameCount[566] = [567] = 9`) — the v1 read
            // NPC_556 (a bomber) and divided by 14.
            NpcKind::DD2SkeletonT1 | NpcKind::DD2SkeletonT3 => {
                // `TextureAssets.Npc[type]` (`Main.cs:23611`): 566 T1/T2 vs
                // the distinct 567 T3 sheet.
                let t = match n.kind {
                    NpcKind::DD2SkeletonT3 => assets.dd2_skeletons_t3.as_ref(),
                    _ => assets.dd2_skeletons.as_ref(),
                };
                generic_anchor(t, 9, n, w, h)
            }
            // fix15 H36 — the Dark Mage: NPC_564 is a 600x972 5x9 GRID (120x108
            // cells, `Main.npcFrameCount[564]` = 9 rows, the dedicated arm
            // `Main.cs:24374-24418` draws `Frame(5, 9, frame/9, frame%9)`).
            // The v1 divided by the 20-row wyvern count and drew a 34x62
            // corner quad — a fifth-height slice of the wrong cell.
            NpcKind::DD2DarkMage => {
                let fw = assets.dark_mage.as_ref().map_or(120.0, |t| t.w / 5.0);
                let fh = assets.dark_mage.as_ref().map_or(108.0, |t| t.h / 9.0);
                let ox = if n.sprite_dir == 1 { 52.0 } else { fw - 52.0 };
                (
                    assets.dark_mage.as_ref(),
                    fh,
                    [fw, fh],
                    // `Bottom - screenPos` with `origin = (ox, fh - 10)`.
                    [n.x + w * 0.5 - ox, n.y + h - (fh - 10.0)],
                )
            }
            // Betsy: the 11-frame NPC_551 strip over the 190x90 frames. The
            // body anchors on the frame pivot `(150.5, 78)` (`Main.cs:
            // 23591-23595`'s `Lerp((171,44), (230,52), 0.5) + (-50,30)`),
            // and the draw's `spriteEffects2 = spriteEffects ^
            // FlipHorizontally` (`:23537`) cancels the generic flip, so the
            // body faces the sprite's own direction instead of the mirrored
            // one (the arm below keeps the XOR).
            NpcKind::DD2Betsy => {
                // `Main.cs:24031-24034`: when `spriteEffects2` (the generic
                // flip XOR'd with FlipHorizontally, i.e. `spriteDirection != 1`)
                // is flipped, the origin X mirrors to `frame.Width - 150.5` =
                // 151.5 (1-px shift).
                let ox = if n.sprite_dir == 1 { 150.5 } else { 302.0 - 150.5 };
                (
                    assets.betsy.as_ref(),
                    assets.betsy.as_ref().map_or(170.0, |t| t.h / 11.0),
                    [302.0, 170.0],
                    [n.x + w * 0.5 - ox, n.y + h * 0.5 - 78.0],
                )
            }
            // The WitherBeast: 17 rows of 68x54 (`Main.npcFrameCount[568]`).
            NpcKind::DD2WitherBeast => (
                assets.wither_beast.as_ref(),
                assets.wither_beast.as_ref().map_or(54.0, |t| t.h / 17.0),
                [68.0, 54.0],
                [n.x + w * 0.5 - 34.0, n.y + h * 0.5 - 27.0],
            ),
            // The Old One's Army's tier-2/3 families (M4-EVENT-19): their
            // own `Main.npcFrameCount` rows — the wyverns' 5, the gliders'
            // 10, the Dark Mage T3's 20 (the T1's strip), the Wither Beast
            // T3's 17, the drakins' 16, the kobold walkers' 18, the ogres'
            // 10.
            NpcKind::DD2WyvernT1 | NpcKind::DD2WyvernT2 | NpcKind::DD2WyvernT3 => {
                let t = match n.kind {
                    NpcKind::DD2WyvernT1 => assets.dd2_wyverns.as_ref(),
                    NpcKind::DD2WyvernT3 => assets.dd2_wyverns_t3.as_ref(),
                    _ => assets.dd2_wyverns_t2.as_ref(),
                };
                let fh = t.map_or(96.0, |t| t.h / 5.0);
                let fw = t.map_or(84.0, |t| t.w);
                (t, fh, [fw, fh], [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5])
            }
            NpcKind::DD2KoboldFlyerT2 | NpcKind::DD2KoboldFlyerT3 => {
                // `TextureAssets.Npc[type]` (`Main.cs:23611`): 574 T2 vs the
                // distinct 575 T3 sheet.
                let t = match n.kind {
                    NpcKind::DD2KoboldFlyerT3 => assets.dd2_gliders_t3.as_ref(),
                    _ => assets.dd2_gliders.as_ref(),
                };
                (
                    t,
                    t.map_or(114.0, |t| t.h / 10.0),
                    [86.0, 114.0],
                    [n.x + w * 0.5 - 43.0, n.y + h * 0.5 - 57.0],
                )
            }
            NpcKind::DD2DarkMageT3 => {
                let fw = assets.dark_mage_t3.as_ref().map_or(120.0, |t| t.w / 5.0);
                let fh = assets.dark_mage_t3.as_ref().map_or(108.0, |t| t.h / 9.0);
                let ox = if n.sprite_dir == 1 { 52.0 } else { fw - 52.0 };
                (
                    assets.dark_mage_t3.as_ref(),
                    fh,
                    [fw, fh],
                    [n.x + w * 0.5 - ox, n.y + h - (fh - 10.0)],
                )
            }
            NpcKind::DD2WitherBeastT3 => (
                assets.wither_beast_t3.as_ref(),
                assets.wither_beast_t3.as_ref().map_or(54.0, |t| t.h / 17.0),
                [68.0, 54.0],
                [n.x + w * 0.5 - 34.0, n.y + h * 0.5 - 27.0],
            ),
            NpcKind::DD2DrakinT2 | NpcKind::DD2DrakinT3 => {
                let t = match n.kind {
                    NpcKind::DD2DrakinT3 => assets.dd2_drakins_t3.as_ref(),
                    _ => assets.dd2_drakins.as_ref(),
                };
                let fh = t.map_or(70.0, |t| t.h / 16.0);
                let fw = t.map_or(108.0, |t| t.w);
                (t, fh, [fw, fh], [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5])
            }
            NpcKind::DD2KoboldWalkerT2 | NpcKind::DD2KoboldWalkerT3 => {
                // `TextureAssets.Npc[type]` (`Main.cs:23611`): 572 T2 vs the
                // distinct 573 T3 sheet.
                let t = match n.kind {
                    NpcKind::DD2KoboldWalkerT3 => assets.dd2_kobolds_t3.as_ref(),
                    _ => assets.dd2_kobolds.as_ref(),
                };
                (
                    t,
                    t.map_or(56.0, |t| t.h / 18.0),
                    [54.0, 56.0],
                    [n.x + w * 0.5 - 27.0, n.y + h * 0.5 - 28.0],
                )
            }
            NpcKind::DD2OgreT2 | NpcKind::DD2OgreT3 => {
                // `Main.cs:24267-24269` `TextureAssets.Npc[type]`: 576 T2 vs
                // the distinct 577 T3 sheet.
                let t = match n.kind {
                    NpcKind::DD2OgreT3 => assets.dd2_ogres_t3.as_ref(),
                    _ => assets.dd2_ogres.as_ref(),
                };
                (
                    t,
                    t.map_or(174.0, |t| t.h / 10.0),
                    [232.0, 174.0],
                    // B08: the Ogre's own block (`Main.cs:24267-24311`) anchors
                    // at `Bottom` with `origin = (94 | frameWidth - 94, 170)`
                    // (`origin.Y` = frame height 174 - 4 = 170):
                    // top-left = (Bottom.X - origin.X, Bottom.Y - 170).
                    {
                        let ox = if n.sprite_dir == 1 { 94.0 } else { 232.0 - 94.0 };
                        [n.x + w * 0.5 - ox, n.y + h - 170.0]
                    },
                )
            }
            // The tavernkeeper: the NPC_550 town strip over the 18x40 frames —
            // `Main.npcFrameCount[550] = 25` (`Main.cs:2104`) and the port's
            // own row table agrees (`NpcKind::DD2Bartender => 25`,
            // `npc/data.rs`); the arm used to divide by 16 (the old walk
            // band), sampling the sheet 25/16 too low.
            NpcKind::DD2Bartender => {
                // `Main.npcFrameCount[550] = 25` (`Main.cs:2104`); the port's
                // row table agrees (`NpcKind::DD2Bartender => 25`).
                let fh = assets.tavern.as_ref().map_or(40.0, |t| t.h / 25.0);
                // `Main.cs:23431-23434` / `:26088-26089` — Type 550 has no
                // dedicated `DrawNPCDirect` arm, so it takes the generic
                // anchor's frame-centred top (the `+4`/`(h - frame_h)/2` shift
                // rides `generic_anchor_shift_y`).
                (
                    assets.tavern.as_ref(),
                    fh,
                    [18.0, fh],
                    [n.x + w * 0.5 - 9.0, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // The crystal: a single 40x40 frame (`Main.npcFrameCount[548]` = 1).
            // The body itself is drawn by the dedicated `Main.cs:24456-24577`
            // block (`draw_eternia_crystal`: Bottom anchor, origin
            // `(fw/2 - 1, fh/2 + 38)`, the pulsing 4+4 halos and the
            // `alpha < 255` GlowMask[239]/Extra[89] pass) further below.
            NpcKind::DD2EterniaCrystal => (
                assets.crystal.as_ref(),
                assets.crystal.as_ref().map_or(40.0, |t| t.h),
                [40.0, 40.0],
                [n.x + w - 19.0, n.y + h - 58.0],
            ),
            // The Lunatic Cultist: NPC_439's sixteen 46x64 rows
            // (`Main.npcFrameCount[439]` = 16, `Main.cs:2047-2119`; the dedicated
            // arm `Main.cs:25067-25146` draws the frame at `Center` with
            // `origin = halfSize`). The v1 stood him on NPC_422's
            // (LunarTowerVortex) 174x364 art with a 130x270 quad — the bug
            // was a TOWER sprite attacking.
            NpcKind::AncientCultist => {
                let fw = assets.cultist.as_ref().map_or(46.0, |t| t.w);
                let fh = assets.cultist.as_ref().map_or(64.0, |t| t.h / 16.0);
                (
                    assets.cultist.as_ref(),
                    fh,
                    [fw, fh],
                    // `Main.cs:25142-25145`: `Center - frame*scale/2 +
                    // halfSize*scale + (0, num46 + num47 + gfxOffY)` with
                    // `halfSize = frame/2` (the arm excludes the generic shift).
                    [
                        n.x + w * 0.5 - fw * 0.5,
                        n.y + h * 0.5 - fh * 0.5 + npc_anchor_nudge(n) + n.gfx_off_y,
                    ],
                )
            }
            // The four pillars: `Main.cs:24159-24263`'s dedicated arm
            // centres the single 174x364 frame on the NPC's Centre with
            // `origin = halfSize` (the generic bottom anchor would sink
            // the overhanging art 47 px into the ground) — `tower_draw`
            // computes it (the other agent's merge had all four kinds ride
            // the shared `towers` sheet — NPC_493 — at the box's corner).
            NpcKind::StardustTower | NpcKind::NebulaTower | NpcKind::SolarTower | NpcKind::VortexTower => {
                let tex = match n.kind {
                    NpcKind::StardustTower => assets.tower_stardust.as_ref(),
                    NpcKind::NebulaTower => assets.tower_nebula.as_ref(),
                    NpcKind::SolarTower => assets.tower_solar.as_ref(),
                    _ => assets.tower_vortex.as_ref(),
                };
                tower_draw(tex, n, w, h)
            }
            // DD2LanePortal (549) is drawn by the dedicated `case 549` block
            // before this match (`Main.cs:24590-24666`) and `continue`s; this
            // arm keeps the match exhaustive.
            NpcKind::DD2LanePortal => (None, 130.0, [78.0, 130.0], [n.x, n.y]),
            // The pillar families' own sheets (the v1 drew every one of
            // them off ONE sheet — NPC_409 for the whole stardust/solar
            // set, NPC_420/426 for the nebula/vortex trios, NPC_406 for the
            // shards, NPC_425 for the beast AND the vortex soldiers — so
            // only the sheet's first kind ever showed its real art and the
            // rest sampled a wrong row of a foreign sheet). Each arm now
            // reads its own `NPC_<netID>` sheet at the vanilla row count
            // (`Main.npcFrameCount`, `Main.cs:2047-2119`) through the generic
            // anchor (`Main.cs:26088-26089`), and the frame's real size
            // (`NPC.SetFrameSize`, `NPC.cs:67525-67533`) is the quad.
            NpcKind::StardustCellBig => scaled_anchor(assets.npc_sheet(405), 4, n, w, h),
            // The cell's ramp rides `n.scale` (`AI()`'s aiStyle-95 arm,
            // `NPC.cs:39393`) — the strip's own frame height stays put.
            NpcKind::StardustCellSmall => scaled_anchor(assets.npc_sheet(406), 2, n, w, h),
            NpcKind::StardustJellyfishBig => generic_anchor(assets.npc_sheet(407), 5, n, w, h),
            NpcKind::NebulaBeast => generic_anchor(assets.npc_sheet(423), 12, n, w, h),
            // The vortex trio: the hunter 426 (15 rows), the alien 427 (9)
            // and the headcrab 428 (5) — one sheet each.
            NpcKind::VortexHunter => generic_anchor(assets.npc_sheet(426), 15, n, w, h),
            NpcKind::VortexAlien => generic_anchor(assets.npc_sheet(427), 9, n, w, h),
            NpcKind::VortexHeadcrab => generic_anchor(assets.npc_sheet(428), 5, n, w, h),
            // The stardust/solar tower mobs: one sheet per kind
            // (`Main.npcFrameCount`: 409 = 11, 410 = 5, 411 = 11, 415 = 10,
            // 416 = 10, 417 = 15, 418 = 8, 419 = 17, 518 = 10).
            NpcKind::StardustSpiderBig => generic_anchor(assets.npc_sheet(409), 11, n, w, h),
            NpcKind::StardustSpiderSmall => generic_anchor(assets.npc_sheet(410), 5, n, w, h),
            NpcKind::StardustSoldier => generic_anchor(assets.npc_sheet(411), 11, n, w, h),
            NpcKind::SolarDrakomire => generic_anchor(assets.npc_sheet(415), 10, n, w, h),
            NpcKind::SolarDrakomireRider => generic_anchor(assets.npc_sheet(416), 10, n, w, h),
            NpcKind::SolarSroller => generic_anchor(assets.npc_sheet(417), 15, n, w, h),
            NpcKind::SolarCorite => generic_anchor(assets.npc_sheet(418), 8, n, w, h),
            NpcKind::SolarSelenian => generic_anchor(assets.npc_sheet(419), 17, n, w, h),
            NpcKind::SolarSpearman => generic_anchor(assets.npc_sheet(518), 10, n, w, h),
            // The pillar worms: the crawltipede's three 1-row segments
            // (412/413/414, `Main.npcFrameCount` 1 each) and the stardust
            // worm head's single frame (402).
            NpcKind::SolarCrawltipedeHead => generic_anchor(assets.npc_sheet(412), 1, n, w, h),
            NpcKind::SolarCrawltipedeBody => generic_anchor(assets.npc_sheet(413), 1, n, w, h),
            NpcKind::SolarCrawltipedeTail => generic_anchor(assets.npc_sheet(414), 1, n, w, h),
            NpcKind::StardustWormHead => generic_anchor(assets.npc_sheet(402), 1, n, w, h),
            // The nebula trio: the floater 420 (6 rows), the brain suckler
            // 421 (6) and the predictor 424 (12).
            NpcKind::NebulaFloater => generic_anchor(assets.npc_sheet(420), 6, n, w, h),
            NpcKind::BrainSuckler => generic_anchor(assets.npc_sheet(421), 6, n, w, h),
            NpcKind::Predictor => generic_anchor(assets.npc_sheet(424), 12, n, w, h),
            // The vortex rifleman is net 425 (13 rows) and the soldier 429
            // (10 rows) — the v1 drew both off NPC_425 over 13 rows.
            NpcKind::VortexRifleman => generic_anchor(assets.npc_sheet(425), 13, n, w, h),
            NpcKind::VortexSoldier => generic_anchor(assets.npc_sheet(429), 10, n, w, h),
            // The Moon Lord family: the head 396 has a 3x3 GRID sheet drawn
            // by its own block (`Main.cs:25413-25518`) in
            // `moon_lord_head_draw`; the hand 397 (4 rows), the core 398
            // (5), the free eye 400 (4) and the leech 401 (1) ride the
            // generic arm at their `Main.npcFrameCount` rows. The custom
            // blocks' extra parts (arms/eyes/connectors) ride the
            // `ml_extra_quads` / `ml_head_connector_quads` passes (I7-12).
            NpcKind::MoonLordHead => moon_lord_head_draw(assets.npc_sheet(396), n, w, h),
            // The hand's own block (`Main.cs:25331-25412`): the frame is drawn
            // at the NPC's Centre from the origin `(120, 180)` — mirrored to
            // `(width - 120, 180)` for the LEFT hand (`ai[2] != 0`), which is
            // 44 px lower than the frame-centre anchor the generic path used.
            NpcKind::MoonLordHand => ml_origin_draw(assets.npc_sheet(397), 4, n, w, h, [120.0, 180.0]),
            // The core (`Main.cs:25267-25330`) draws its body at the Centre with
            // `origin = frame.Size() / 2` — the generic anchor already does
            // that; its torso halves and inner plate ride the extra pass.
            NpcKind::MoonLordCore => generic_anchor(assets.npc_sheet(398), 5, n, w, h),
            // The free eye (`Main.cs:25519-25606`) uses the fixed origin
            // `(40, 40)` on a 78x120 row, i.e. 20 px higher than the frame
            // centre.
            NpcKind::MoonLordFreeEye => ml_origin_draw(assets.npc_sheet(400), 4, n, w, h, [40.0, 40.0]),
            NpcKind::MoonLordLeechBlob => generic_anchor(assets.npc_sheet(401), 1, n, w, h),
            // The javelin throwers: NPC_561/562/563 are 84x1064 with 14 rows
            // (`Main.npcFrameCount[561..563] = 14`). The C# draws
            // `TextureAssets.Npc[type]` (`Main.cs:23609`/`:23667`), and the three
            // tiers are distinct sheets, so each kind selects its own field.
            NpcKind::DD2JavelinT1 => {
                generic_anchor(assets.dd2_javelins.as_ref(), 14, n, w, h)
            }
            NpcKind::DD2JavelinT2 => {
                generic_anchor(assets.dd2_javelins_t2.as_ref(), 14, n, w, h)
            }
            NpcKind::DD2JavelinT3 => {
                generic_anchor(assets.dd2_javelins_t3.as_ref(), 14, n, w, h)
            }
            // Martian Walker (520): C# has no dedicated body arm — it uses the
            // generic bottom-centred anchor with `NPCAddHeight` +2
            // (`Main.cs:22480-22483`, `:25179`), which `npc_add_height` carries.
            NpcKind::MartianWalker => {
                generic_anchor(assets.martian_walker_big.as_ref(), npc_rows(520), n, w, h)
            }
            // fix15 H36 — the pirates draw their OWN sheets at the art row
            // size: Deckhand NPC_212 40x896 (16 rows of 40x56), CaptainsMate
            // NPC_213 60x896 (16 rows of 60x56), Archer NPC_214 /
            // Corsair NPC_215 / Captain NPC_216 60x1200 (20 rows of 60x60).
            // `Main.npcFrameCount[212..216]` (Main.cs:2047-2119) is the divisor.
            // The generic centred anchor (the C# default key, `Main.cs:26088`)
            // replaces the old corner-parked 18x40 box that cropped the art
            // to a sixth of its size (the H36 "too small" bug).
            NpcKind::PirateDeckhand => {
                generic_anchor(assets.pirates.as_ref(), 16, n, w, h)
            }
            NpcKind::PirateCaptainsMate => {
                generic_anchor(assets.pirate_mate.as_ref(), 16, n, w, h)
            }
            NpcKind::PirateArcher => {
                generic_anchor(assets.pirate_archer.as_ref(), 20, n, w, h)
            }
            NpcKind::PirateCorsair => {
                generic_anchor(assets.pirate_corsair.as_ref(), 20, n, w, h)
            }
            NpcKind::PirateCaptain => {
                generic_anchor(assets.pirate_captain.as_ref(), 20, n, w, h)
            }
            // The Destroyer: the single-frame 48x48 sheet.
                        // NPC_134 is 50x102 — one frame (`Main.npcFrameCount[134]` = 1, no
            // `FindFrame` case); the v1 drew a 48x48 box quad at `t.h`.
            NpcKind::TheDestroyer => boss_draw(assets.destroyer.as_ref(), 1, n, w, h),
            // The Destroyer's segments: the body's 2-row strip
            // (`Main.npcFrameCount[135]` = 2 — the closed/open probe hatch,
            // `FindFrame` case 135 `NPC.cs:73433-73442`), the tail's single
            // frame; the Probe's single frame (`Main.npcFrameCount[139]`
            // = 1). All at the generic anchor (`Main.cs:25505-25512`).
            NpcKind::TheDestroyerBody => generic_anchor(assets.npc_sheet(135), 2, n, w, h),
            NpcKind::TheDestroyerTail => generic_anchor(assets.npc_sheet(136), 1, n, w, h),
            NpcKind::Probe => generic_anchor(assets.npc_sheet(139), 1, n, w, h),
            // The Prime: the head's 6-row strip (NPC_127 is 140x940 —
            // 156-px rows, `Main.npcFrameCount[127]` = 6, `Main.cs:2047-2119`;
            // the v1 read `t.h` and sampled the whole strip as one frame
            // at the box's 80x102).
            NpcKind::SkeletronPrime => prime_draw(assets.prime.as_ref(), 6, n, w, h),
            // The Twins: `Main.npcFrameCount[125/126]` = 6 — NPC_125/126
            // are 110x1200 (200-px rows), and `FindFrame`'s case 125/126
            // (`NPC.cs:76906-76924`) walks the spawn rows 0-2 and the live
            // rows 3-5 (the `ai[0]` hover anchor's +3 offset) over a
            // 20-tick beat. The v1 ran an 8-tick 2-row strip over a
            // 600-px slice of the sheet at the box's corner.
            NpcKind::Retinazer | NpcKind::Spazmatism => {
                let tex = if n.kind == NpcKind::Retinazer {
                    assets.retinazer.as_ref()
                } else {
                    assets.spazmatism.as_ref()
                };
                boss_draw(tex, 6, n, w, h)
            }
            // The Plantera: the 5-frame 86x86 sheet.
            NpcKind::Plantera => (
                // NPC_262 is 116x1232 — eight 154-px rows
                // (`Main.npcFrameCount[262]` = 8, `Main.cs:2047-2119`; the v1
                // divided by 5 and drew an 86x86 box-sized quad at the
                // box's corner).
                boss_draw(assets.plantera.as_ref(), 8, n, w, h)
            ),
            // The Plantera minions (S1-D-3-wire-plantera-minions): each
            // draws its own `TextureAssets.Npc[type]` sheet at
            // `Main.npcFrameCount`'s rows (261 one, 263 four, 264 four,
            // 265 one — `Main.cs:2047-2119`) with the generic centred anchor
            // (`Main.cs:26088-26089`) — the pumpkin/frost arms' shape.
            NpcKind::FungiSpore
            | NpcKind::PlanterasHook
            | NpcKind::PlanterasTentacle
            | NpcKind::Spore => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // The Brain: the single-frame 160x110 sheet.
            NpcKind::BrainOfCthulhu => (
                // NPC_266 is 200x1456 — eight 182-px rows
                // (`Main.npcFrameCount[266]` = 8; the v1 read `t.h` as the
                // frame height, sampling the whole 8-row strip as one
                // 160x110 quad).
                boss_draw(assets.brain.as_ref(), 8, n, w, h)
            ),
            // The Creeper: the single-frame 30x30 sheet.
            NpcKind::Creeper => (
                // NPC_267 is 34x34 — one frame (`Main.npcFrameCount[267]`
                // = 1; the v1's 30x30 was the Creeper's box, not the
                // sheet's frame).
                boss_draw(assets.creeper.as_ref(), 1, n, w, h)
            ),
            // The Goblin Tinkerer: the 3-frame town sheet over NPC_107.
            NpcKind::GoblinTinkerer => humanoid_draw(assets.goblin_tinkerer.as_ref(), 25, n, w, h),
            // The bound goblin: the single tied frame over NPC_105.
            NpcKind::BoundGoblin => scaled_anchor(assets.bound_goblin.as_ref(), 1, n, w, h),
            // The Golem family (the v1 single-frame draws): the body
            // 140x140, the heads 70x70, the fists 40x30 (the SetDefaults
            // boxes; the sheets draw at the box size).
            // The Golem family: the multi-frame draws over the real
            // sheets. `Main.npcFrameCount` 245=7/246=6/247-248=1/249=2
            // (`Main.cs:2047-2119`) — the sheets divide into rows of
            // `t.h / count` (1218/7 = 174, 708/6 = 118, 276/2 = 138,
            // 40/1 = 40) and `npc_frame_uv` selects the row the machines
            // wrote (`FindFrame` cases 245/246/249). The generic draw
            // anchor (`Main.cs:26088-26089`) centers the frame on the
            // box's centre-X and puts the frame's centre 4 px below the
            // box's bottom.
            NpcKind::Golem => {
                let t = assets.golem.as_ref();
                let fh = t.map_or(174.0, |t| t.h / 7.0);
                (
                    t,
                    fh,
                    [186.0, fh],
                    [n.x + w * 0.5 - 93.0, n.y + h * 0.5 - fh * 0.5],
                )
            }
            NpcKind::GolemHead | NpcKind::GolemHeadFree => {
                let (t, count) = if n.kind == NpcKind::GolemHead {
                    (assets.golem_head.as_ref(), 6.0)
                } else {
                    (assets.golem_head_free.as_ref(), 2.0)
                };
                let fh = t.map_or(if count == 6.0 { 118.0 } else { 138.0 }, |t| {
                    t.h / count
                });
                (
                    t,
                    fh,
                    [112.0, fh],
                    [n.x + w * 0.5 - 56.0, n.y + h * 0.5 - fh * 0.5],
                )
            }
            NpcKind::GolemFistLeft | NpcKind::GolemFistRight => {
                let t = golem_fist_sheet(assets, n.kind);
                let fh = t.map_or(40.0, |t| t.h);
                (
                    t,
                    fh,
                    [50.0, fh],
                    [n.x + w * 0.5 - 25.0, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // The Deerclops: `DrawNPCDirect_Deerclops` (`Main.cs:26930-27015`)
            // — the 5x5 grid's cell (218x240 drawn 220x242) anchored at the
            // NPC's Bottom with the origin (106 or 114, 238): the cell's
            // centre lands 4 px against the facing direction and its bottom
            // 4 px below the hitbox (`origin.Y -= 4`).
            NpcKind::Deerclops => {
                let t = assets.deerclops.as_ref();
                let cw = t.map_or(220.0, |t| t.w / 5.0 + 2.0);
                let ch = t.map_or(242.0, |t| t.h / 5.0 + 2.0);
                // R-29: both the 106-px origin and the flip read
                // `spriteDirection` in C# (`Main.cs:26937-26945`).
                let lean = deerclops_lean(n.sprite_dir);
                (
                    t,
                    ch,
                    [cw, ch],
                    [n.x + w * 0.5 + lean - cw * 0.5, n.y + h + 4.0 - ch],
                )
            }
            // The Skeletron's hand: the 52x52 single-frame sheet.
                        // NPC_36 is 58x156 — two 78-px rows (`Main.npcFrameCount[36]` = 2);
            // the v1 drew a 52x52 box quad.
            NpcKind::SkeletronHand => boss_draw(assets.skeletron_hand.as_ref(), 2, n, w, h),
            // The WoF's mirror eye: the 100x100 sheet (the vanilla's
            // `WorldofFleshEye` texture).
                        // NPC_114 is 130x212 — two 106-px rows (`Main.npcFrameCount[114]` = 2).
            NpcKind::WallOfFleshEye => boss_draw(assets.wof_eye.as_ref(), 2, n, w, h),
            // The Prime's limbs (`Main.npcFrameCount` 128/129/130/131 =
            // 1/2/2/1, `Main.cs:2047-2119`): the cannon 38x76, the saw's 2
            // rows of 78, the vice's 2 rows of 70, the laser 40x62 — each
            // at the generic anchor (the v1 read `t.h` as the frame height
            // and pinned every kind to row 0).
            NpcKind::PrimeCannon => prime_draw(assets.prime_cannon.as_ref(), 1, n, w, h),
            NpcKind::PrimeSaw => prime_draw(assets.prime_saw.as_ref(), 2, n, w, h),
            NpcKind::PrimeVice => prime_draw(assets.prime_vice.as_ref(), 2, n, w, h),
            NpcKind::PrimeLaser => prime_draw(assets.prime_laser.as_ref(), 1, n, w, h),
            // The goblins are drawn by the humanoid arm further down (the
            // 16-row strips, `Main.npcFrameCount[26/27/28]` = 16 and
            // `[111]` = 21). The v1 arm that stood here divided the sheet
            // by 3 — its comment claimed `npcFrameCount = 3` — and pinned
            // the quad to magic `[n.x - 10, n.y - 5]` offsets, so a goblin
            // sampled a 1/3 slice of its strip and floated off its box; it
            // also shadowed the faithful arm.
            // The skeleton family: the same humanoid frame shape — the
            // strip's frame height rides the sheet (15 frames).
            NpcKind::Skeleton | NpcKind::UndeadMiner => {
                let tex = if n.kind == NpcKind::Skeleton {
                    assets.skeleton.as_ref()
                } else {
                    assets.undead_miner.as_ref()
                };
                humanoid_draw(tex, 15, n, w, h)
            }
            // The goblin army's fighters: the humanoid strips (the 16-frame
            // family 26/27/28, the archer's 21 (111) and the summoner's 20 —
            // `Main.npcFrameCount` 26/27/28 = 16, 111 = 21, 471 = 20,
            // `Main.cs:2047-2119`) — the frame height rides each sheet, the
            // display box the zombie's 38x48 shape.
            NpcKind::GoblinThief
            | NpcKind::GoblinWarrior
            | NpcKind::GoblinArcher
            | NpcKind::GoblinPeon
            | NpcKind::GoblinSummoner => {
                let (tex, count) = match n.kind {
                    NpcKind::GoblinPeon => (assets.goblin_peon.as_ref(), 16),
                    NpcKind::GoblinThief => (assets.goblin_thief.as_ref(), 16),
                    NpcKind::GoblinWarrior => (assets.goblin_warrior.as_ref(), 16),
                    NpcKind::GoblinArcher => (assets.goblin_archer.as_ref(), 21),
                    _ => (assets.goblin_summoner.as_ref(), 20),
                };
                humanoid_draw(tex, count, n, w, h)
            }
            // The Cave Bat: the 5-frame flap over the 22x18 frames.
            // The casters: the humanoid sheets — the sorcerer's strip is 3
            // frames, the Dark Caster's 6 (`Main.npcFrameCount` 29/32/45,
            // `Main.cs:2047-2119`), the display box the zombie's 38x48 shape.
            NpcKind::GoblinSorcerer | NpcKind::Tim | NpcKind::DarkCaster => {
                let (tex, count) = match n.kind {
                    NpcKind::GoblinSorcerer => (assets.goblin_sorcerer.as_ref(), 3),
                    NpcKind::Tim => (assets.tim.as_ref(), 3),
                    _ => (assets.dark_caster.as_ref(), 6),
                };
                humanoid_draw(tex, count, n, w, h)
            }
            // The Desert Djinn: the 16-frame `NPC_533` strip
            // (`Main.npcFrameCount[533]` = 16, `Main.cs:2047-2119`) — rows 0..7
            // hover, 8..15 cast (`FindFrame` case 533's `+ num * 8` bank,
            // `NPC.cs:69989-69992`).
            NpcKind::DesertDjinn => humanoid_draw(assets.desert_djinn.as_ref(), 16, n, w, h),
            // The Fire Imp: the 10-frame strip (`Main.npcFrameCount[24]`).
            NpcKind::FireImp => humanoid_draw(assets.fire_imp.as_ref(), 10, n, w, h),
            // The spheres: the single-frame sheets at the generic anchor
            // (`Main.cs:25505-25512`, `:26088-26089`): C# has no special arm
            // for types 25/30/33, so the sheet's native frame (`W x H`) draws
            // with the shared `halfSize` origin and the generic bottom shift
            // (c2106 / a16-031). The old 20x16 stretched box + `[x-2, y-2]`
            // raw tuple ignored the sheet width and the `+4` anchor.
            NpcKind::ChaosBall | NpcKind::BurningSphere | NpcKind::WaterSphere => {
                let tex = match n.kind {
                    NpcKind::ChaosBall => assets.chaos_ball.as_ref(),
                    NpcKind::BurningSphere => assets.burning_sphere.as_ref(),
                    _ => assets.water_sphere.as_ref(),
                };
                pumpkin_moon_draw(tex, 1, n, w, h)
            }
            // The swimmers: the 6/6/4-frame strips (`Main.npcFrameCount`
            // 55/58/65, `Main.cs:2047-2119`) over the hitbox.
            NpcKind::Goldfish | NpcKind::Piranha | NpcKind::Shark => {
                // The swimmers: `Main.npcFrameCount` 55/58 = 6, 65 = 4
                // (`Main.cs:2047-2119`) — the sheets divide into 28-px rows
                // (NPC_55/58's 38x168) and 48-px rows (NPC_65's 120x192),
                // the frames wider than the boxes (38/100); the generic
                // anchor centres each frame on the box's centre-X with its
                // centre 4 px below the box's bottom (`Main.cs:26088-26089`).
                let (tex, count) = match n.kind {
                    NpcKind::Goldfish => (assets.goldfish.as_ref(), 6),
                    NpcKind::Piranha => (assets.piranha.as_ref(), 6),
                    _ => (assets.shark.as_ref(), 4),
                };
                let fh = tex.map_or(28.0, |t| t.h / count as f32);
                let fw = tex.map_or(38.0, |t| t.w);
                (
                    tex,
                    fh,
                    [fw, fh],
                    [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // The worms: the single-frame segments rotated along the chain
            // (`rotation = atan2 + 1.57`), drawn only in the open — the
            // vanilla `behindTiles` NPCs render in the behind-tiles pass
            // (Main.cs:22320,22336) — filtered in `draw_npcs`.
            NpcKind::DevourerHead
            | NpcKind::DevourerBody
            | NpcKind::DevourerTail
            | NpcKind::GiantWormHead
            | NpcKind::GiantWormBody
            | NpcKind::GiantWormTail
            | NpcKind::EaterOfWorldsHead
            | NpcKind::EaterOfWorldsBody
            | NpcKind::EaterOfWorldsTail => {
                let tex = match n.kind {
                    NpcKind::DevourerHead => assets.devourer_head.as_ref(),
                    NpcKind::DevourerBody => assets.devourer_body.as_ref(),
                    NpcKind::DevourerTail => assets.devourer_tail.as_ref(),
                    NpcKind::GiantWormHead => assets.giant_worm_head.as_ref(),
                    NpcKind::GiantWormBody => assets.giant_worm_body.as_ref(),
                    NpcKind::GiantWormTail => assets.giant_worm_tail.as_ref(),
                    NpcKind::EaterOfWorldsHead => assets.eow_head.as_ref(),
                    NpcKind::EaterOfWorldsBody => assets.eow_body.as_ref(),
                    _ => assets.eow_tail.as_ref(),
                };
                // The worms are single-frame (`Main.npcFrameCount` 7..15
                // = 1, `Main.cs:2047-2119`): the sheets' frames — NPC_7/8/9
                // 30x48, NPC_10/11/12 18x30, NPC_13/14/15 46x90 — are
                // wider and taller than the segment boxes (22/14/38); the
                // generic anchor centres each frame on the box's centre-X
                // with its centre 4 px below the bottom
                // (`Main.cs:26088-26089`) — the v1 stretched every segment
                // to the box+4 shape. The segments' chain rotation
                // (`atan2 + 1.57`) rides the draw's rotation branch below.
                let fh = tex.map_or(48.0, |t| t.h);
                let fw = tex.map_or(30.0, |t| t.w);
                (
                    tex,
                    fh,
                    [fw, fh],
                    [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // The wyvern family (`S1-D-3` wyvern): single-frame segments
            // (`Main.npcFrameCount` 87..92 = 1, `Main.cs:2047-2119`),
            // rotated along the chain like the worms above. NPC_87..92 are
            // packed by the multi-page atlas (`STATIC_SHEET_NAMES` +
            // `AUDIT4_NPC_SHEETS`, AUDIT 4 c3807), so `npc_sheet` resolves
            // them; the AI is LIVE (`update_wyverns`).
            NpcKind::WyvernHead => generic_anchor(assets.npc_sheet(87), 1, n, w, h),
            NpcKind::WyvernLegs => generic_anchor(assets.npc_sheet(88), 1, n, w, h),
            NpcKind::WyvernBody => generic_anchor(assets.npc_sheet(89), 1, n, w, h),
            NpcKind::WyvernBody2 => generic_anchor(assets.npc_sheet(90), 1, n, w, h),
            NpcKind::WyvernBody3 => generic_anchor(assets.npc_sheet(91), 1, n, w, h),
            NpcKind::WyvernTail => generic_anchor(assets.npc_sheet(92), 1, n, w, h),
            NpcKind::EaterOfSouls | NpcKind::Hornet | NpcKind::MeteorHead => {
                // The hovers: `FindFrame`'s case 6 (`NPC.cs`, the 8-tick
                // advance over `Main.npcFrameCount` — 6 = 2, 42 = 3, 23 =
                // 2, `Main.cs:2047-2119`) matches the port's machine; the
                // sheets' frames are NPC_6 42x80, NPC_42 48x40, NPC_23
                // 26x28 — wider than the boxes (30/34/22) — so the generic
                // anchor centres each frame on the box's centre-X with its
                // centre 4 px below the bottom (`Main.cs:26088-26089`); the
                // v1 stretched the art to the box+4 shape.
                let (tex, count) = match n.kind {
                    NpcKind::Hornet => (assets.hornet.as_ref(), 3),
                    NpcKind::MeteorHead => (assets.meteor_head.as_ref(), 2),
                    _ => (assets.eater_of_souls.as_ref(), 2),
                };
                let fh = tex.map_or(80.0, |t| t.h / count as f32);
                let fw = tex.map_or(42.0, |t| t.w);
                (
                    tex,
                    fh,
                    [fw, fh],
                    [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // The volley bees (S1-D-3 W-3): the case-49 group's draw —
            // `Main.npcFrameCount[210/211] = 4` (`Main.cs:2047-2119`); the
            // generic anchor centres each frame on the box's centre-X
            // with its centre 4 px below the bottom (`Main.cs:26088-26089`).
            NpcKind::Bee | NpcKind::BeeSmall => {
                let ty = texture_net_id(n.kind);
                generic_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            NpcKind::CaveBat | NpcKind::JungleBat | NpcKind::Hellbat | NpcKind::VoodooDemon => {
                // The bats: `Main.npcFrameCount` 49/51/60/66 = 5
                // (`Main.cs:2047-2119`); NPC_49/51/60 are 44x160 (5 rows of
                // 32), NPC_66 86x440 (5 rows of 88); the generic anchor
                // centres each frame on the box's centre-X with its centre
                // 4 px below the bottom (`Main.cs:26088-26089`) — the v1
                // read the row height off the cave bat for EVERY kind and
                // stretched a fixed 26x18 quad.
                let t = match n.kind {
                    NpcKind::JungleBat => assets.jungle_bat.as_ref(),
                    NpcKind::Hellbat => assets.hellbat.as_ref(),
                    NpcKind::VoodooDemon => assets.voodoo_demon.as_ref(),
                    _ => assets.cave_bat.as_ref(),
                };
                let fh = t.map_or(32.0, |t| t.h / 5.0);
                let fw = t.map_or(44.0, |t| t.w);
                (
                    t,
                    fh,
                    [fw, fh],
                    [n.x + w * 0.5 - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // F3 — King Slime rides the generic anchor from its LIVE,
            // HP-scaled box (122x115 at full HP) and scale 1.25, not the
            // pre-scale 98x92 offsets: the old raw tuple drew it ~12 px
            // left / 9 px high and never tracked the live box
            // (`Main.cs:26088-26089`; `NPC.cs:43378-43379`, `:9401`). The
            // sheet is NPC_50, six 120-px rows (174x720), so `generic_anchor`
            // with count 6 yields the same 120-px frame height.
            NpcKind::KingSlime => generic_anchor(assets.king_slime.as_ref(), 6, n, w, h),
            // The Eye of Cthulhu: NPC_4 is 110x996 — six 166-px rows
            // (`Main.npcFrameCount[4]` = 6) whose frames are LARGER than
            // the 100x110 box; the v1 squeezed a 166-px row into a 110-px
            // quad at the box's corner. The boss trio (4/125/126) also
            // overrides `halfSize` to (55, 107) (`Main.cs:23051-23056`),
            // which lands the frame's centre 24 px lower than the
            // sheet-derived origin would (`107 - 166/2`).
            NpcKind::EyeOfCthulhu => boss_draw(assets.eye_of_cthulhu.as_ref(), 6, n, w, h),
            // The servant: `Main.npcFrameCount[5] = 2` frames of 20x20.
                        // NPC_5 is 20x64 — two 32-px frames
            // (`Main.npcFrameCount[5]` = 2); the v1 kept the row height but
            // drew a 20x20 quad.
            NpcKind::ServantOfCthulhu => boss_draw(assets.servant_of_cthulhu.as_ref(), 2, n, w, h),
            // The Pumpkin Moon family (`S1-F-13b` Phase 2): each kind draws
            // its own sheet (the vanilla's `TextureAssets.Npc[type]` — the
            // `PUMPKIN_SHEETS` rows) at `SetFrameSize`'s row height
            // (`NPC.cs:67525-67533`'s integer division over the sheet, the
            // row count the C#'s `Main.npcFrameCount[type]` gives —
            // `Main.cs:2047-2119`: 305-309 six frames, 310-314 fifteen, 315
            // eleven, 325 ten, 326 fourteen, 327 twelve, 329 ten, 330 eight)
            // with the generic centred anchor (`Main.cs:26088-26089`).
            NpcKind::Scarecrow1
            | NpcKind::Scarecrow2
            | NpcKind::Scarecrow3
            | NpcKind::Scarecrow4
            | NpcKind::Scarecrow5
            | NpcKind::Scarecrow6
            | NpcKind::Scarecrow7
            | NpcKind::Scarecrow8
            | NpcKind::Scarecrow9
            | NpcKind::Scarecrow10
            | NpcKind::HeadlessHorseman
            | NpcKind::MourningWood
            | NpcKind::Splinterling
            | NpcKind::Pumpking
            | NpcKind::Hellhound
            | NpcKind::Poltergeist => {
                let ty = n.kind.pumpkin_moon_type().expect("a family kind");
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // The Frost Moon family (`S1-F-13c` slice B): the same generic
            // centre anchor + `SetFrameSize` row height (`FROST_SHEETS`
            // rows). The Ice Queen's `IceQueen` face + four velocity trail
            // ghosts (`:26275-26281`) stay parked like the pumpkin bosses'
            // TreeFace/PumpkingFace faces (ANALYSIS).
            NpcKind::IceQueen
            | NpcKind::ElfCopter
            | NpcKind::Nutcracker
            | NpcKind::NutcrackerSpinning
            | NpcKind::ElfArcher
            | NpcKind::Krampus
            | NpcKind::Flocko => {
                let ty = n.kind.frost_moon_type().expect("a family kind");
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // Audit 4 c19914 — `Main.cs:25853-25856`: the Santa-NK1 (346)
            // below half HP draws `TextureAssets.SantaTank` INSTEAD of its
            // body (the `if` arm replaces the `:26088-26089` default draw)
            // with the same frame6 / halfSize / scale / rotation. The frame
            // geometry stays NPC_346's (`frame6` = `rCurrentNPC.frame`), so
            // `fh`/`fw`/anchor are the body sheet's.
            NpcKind::SantaNK1 => {
                let body = assets.npc_sheet(346);
                let tank = if (n.hp as f64) < (n.max_hp as f64) * 0.5 {
                    assets.santa_tank.as_ref()
                } else {
                    None
                };
                let tex = tank.or(body);
                let rows = npc_rows(346);
                let fh = body.map_or(0.0, |t| vanilla_row_h(t, rows));
                let fw = body.map_or(0.0, |t| t.w);
                let half_w = (w as i32 / 2) as f32;
                (
                    tex,
                    fh,
                    [fw, fh],
                    [n.x + half_w - fw * 0.5, n.y + h * 0.5 - fh * 0.5],
                )
            }
            // S1-D-3ff wave A — the 24 LOW-id kinds draw their OWN sheet
            // (`TextureAssets.Npc[type]` — the `WAVE_A_SHEETS` rows) at
            // `SetFrameSize`'s integer-division row height over
            // `Main.npcFrameCount[type]` (`Main.cs:2047-2119`: the slimes and
            // eyes 2 rows, the walkers 3) with the generic centred anchor
            // (`Main.cs:26088-26089`) — the pumpkin family's shape.
            // W4-g12 doc-sweep: the slimes' C# `scale` rows
            // (1.25/1.1/1.05, `NPC.cs:9017`/`:9566`/`:9750`/`:9890`/
            // `:10801`/`:11384`/`:11394`) now ride `n.scale`
            // (`wave_a_slime_scale`) through `scaled_anchor` below —
            // the sprite grows about the frame centre, the hitbox and
            // the anchor shift keep the unscaled box (the C# shape).
            NpcKind::MotherSlime
            | NpcKind::LavaSlime
            | NpcKind::DungeonSlime
            | NpcKind::CorruptSlime
            | NpcKind::IlluminantSlime
            | NpcKind::IceSlime
            | NpcKind::Crimslime
            | NpcKind::SpikedIceSlime
            | NpcKind::UmbrellaSlime => {
                // W4-g12: `scaled_anchor` grows the quad about the frame
                // centre; combined with `generic_anchor_shift_y`'s
                // `(h - frame_h*scale)/2` term the net top-left is the
                // C#'s `pos.Y + height - frame_h*scale + 4` (the
                // BlazingWheel precedent — the two half-shifts compose
                // to the bottom-anchored scaled draw). IceSlime 147 and
                // UmbrellaSlime 225 carry scale 1 (no `SetDefaults` row).
                let ty = texture_net_id(n.kind);
                scaled_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            NpcKind::CataractEye
            | NpcKind::SleepyEye
            | NpcKind::DialatedEye
            | NpcKind::GreenEye
            | NpcKind::PurpleEye
            | NpcKind::DoctorBones
            | NpcKind::TheGroom
            | NpcKind::BaldZombie
            | NpcKind::ZombieEskimo
            | NpcKind::PincushionZombie
            | NpcKind::SlimedZombie
            | NpcKind::SwampZombie
            | NpcKind::TwiggyZombie
            | NpcKind::FemaleZombie
            | NpcKind::ZombieRaincoat
            // S1-D-3z — the holiday zombies draw their OWN sheet
            // (`TextureAssets.Npc[type]`, the `HOLIDAY_ZOMBIE_SHEETS` rows)
            // at the 3-row strip (`Main.npcFrameCount` 3) with the generic
            // centred anchor — the wave-A walkers' shape. The halloween
            // trio's `scale` rows ride `n.scale` in the draw below.
            | NpcKind::ZombieDoctor
            | NpcKind::ZombieSuperman
            | NpcKind::ZombiePixie
            | NpcKind::ZombieXmas
            | NpcKind::ZombieSweater
            // S1-D-3z — the blood-moon pair draws its OWN sheet
            // (`TextureAssets.Npc[type]`, the `BLOOD_MOON_SHEETS` rows):
            // 489 the 9-row humanoid strip, 490 the 8-row flap strip
            // (`Main.npcFrameCount`, `Main.cs:2047-2119`) with the generic
            // centred anchor — the holiday zombies' shape.
            | NpcKind::BloodZombie
            | NpcKind::Drippler => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // The Frost Moon family (`S1-F-13c` slice A): each kind draws
            // its own sheet (the `SNOW_SHEETS` rows) at `SetFrameSize`'s row
            // height over the C#'s `Main.npcFrameCount[type]`
            // (`Main.cs:2047-2119`: 338-340 fifteen frames, 341 six, 342 three,
            // 343 ten, 344 ten) with the generic centred anchor
            // (`Main.cs:26088-26089`) — the same shape as the pumpkin arm.
            NpcKind::ZombieElf
            | NpcKind::ZombieElfBeard
            | NpcKind::ZombieElfGirl
            | NpcKind::PresentMimic
            | NpcKind::GingerbreadMan
            | NpcKind::Yeti
            | NpcKind::Everscream => {
                let ty = n.kind.frost_moon_type().expect("a family kind");
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // S1-D-3 W-9 fishron wiring — the boss + its three hazards
            // draw their OWN sheets (`FISHRON_SHEETS`) at
            // `Main.npcFrameCount[type]` rows (370 = 8, 371/372/373 =
            // 2/4/4, `Main.cs:2047-2119`) with the generic centred anchor —
            // the wave-A shape. The bubble/sharkron FindFrame pins row 1;
            // the boss's state strip walks rows 0..7.
            NpcKind::DukeFishron
            | NpcKind::DetonatingBubble
            | NpcKind::Sharkron
            | NpcKind::Sharkron2 => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            },
            // The small-kinds wiring wave (S1-D-3-wire-smallkinds): each
            // kind draws its own sheet (`SMALL_KIND_SHEETS`) at
            // `SetFrameSize`'s integer-division row height over
            // `Main.npcFrameCount[type]` (`Main.cs:2047-2119`: 72 four frames,
            // 250 four, 288 three) with the generic centred anchor
            // (`Main.cs:26088-26089`) — the pumpkin arm's shape. The
            // BlazingWheel's 1.2 scale rides `scaled_anchor` (the stardust
            // cells' convention); the wheel + the spirit rotate (the
            // whitelist below). GATE DEDUPE (L-B): the branch's ForceBubble
            // draw arm is dropped — S1-F-13d's arm above keeps the C#'s
            // `if (type == 384) break` (the bubble draws only as the
            // Officer's shield overlay, `Main.cs:25041-25044`).
            NpcKind::BlazingWheel => {
                scaled_anchor(assets.npc_sheet(72), npc_rows(72), n, w, h)
            }
            NpcKind::AngryNimbus => {
                pumpkin_moon_draw(assets.npc_sheet(250), npc_rows(250), n, w, h)
            }
            // W4-d35 (A): the 73/74/75/77/78 draw arms. Sheets phase: all
            // five NPC_73/74/75/77/78 are PACKED (D35_SHEETS, 8188/8188 px
            // main/font — tools/_d35_final_pack.js); the rows divide the
            // real strips (40x896/30x120/54x136/40x840/40x896) at the
            // Main.npcFrameCount counts (16/5/4/15/16, Main.cs:2047-2119).
            NpcKind::GoblinScout => humanoid_draw(assets.npc_sheet(73), 16, n, w, h),
            NpcKind::Bird => generic_anchor(assets.npc_sheet(74), 5, n, w, h),
            NpcKind::Pixie => generic_anchor(assets.npc_sheet(75), 4, n, w, h),
            NpcKind::ArmoredSkeleton => humanoid_draw(assets.npc_sheet(77), 15, n, w, h),
            NpcKind::Mummy => humanoid_draw(assets.npc_sheet(78), 16, n, w, h),
            // W4-d35 (B): the 79/80/82/83/84 draw arms. Sheets phase:
            // NPC_82/83 PACKED (26x200 four rows, 82x492 six rows);
            // NPC_79/80/84 stay DEFERRED (the id-order greedy skips them:
            // +23/+23/+18 px over the 8192 bound) — npc_sheet returns None
            // and the draw skips, the wyvern precedent.
            NpcKind::DarkMummy => humanoid_draw(assets.npc_sheet(79), 16, n, w, h),
            NpcKind::LightMummy => humanoid_draw(assets.npc_sheet(80), 16, n, w, h),
            NpcKind::Wraith => generic_anchor(assets.npc_sheet(82), 4, n, w, h),
            NpcKind::CursedHammer => generic_anchor(assets.npc_sheet(83), 6, n, w, h),
            NpcKind::EnchantedSword => generic_anchor(assets.npc_sheet(84), 6, n, w, h),
            // W4-d35 (C): the 85/86/93/94/95 draw arms. Sheets phase:
            // NPC_93/94/95 PACKED (44x128 four rows, 64x282 three rows,
            // 30x48 one row); NPC_85 (KIND_WIRE_1_SHEETS) and NPC_86
            // (AUDIT4_NPC_SHEETS) now also resolve (audit 4 c19911/c19912).
            NpcKind::Mimic => generic_anchor(assets.npc_sheet(85), 18, n, w, h),
            NpcKind::Unicorn => generic_anchor(assets.npc_sheet(86), 16, n, w, h),
            NpcKind::GiantBat => generic_anchor(assets.npc_sheet(93), 4, n, w, h),
            NpcKind::Corruptor => generic_anchor(assets.npc_sheet(94), 3, n, w, h),
            NpcKind::DiggerHead => generic_anchor(assets.npc_sheet(95), 1, n, w, h),
            // W4-d35 (D): the 96/97/98/99/100 draw arms. Sheets phase: all
            // five PACKED (30x48/30x48/34x48/34x48/34x48, one row each) —
            // the Hide kinds draw their own sheets (texture_net_id's
            // vanilla rows), the fishron-hazard precedent.
            NpcKind::DiggerBody => generic_anchor(assets.npc_sheet(96), 1, n, w, h),
            NpcKind::DiggerTail => generic_anchor(assets.npc_sheet(97), 1, n, w, h),
            NpcKind::SeekerHead => generic_anchor(assets.npc_sheet(98), 1, n, w, h),
            NpcKind::SeekerBody => generic_anchor(assets.npc_sheet(99), 1, n, w, h),
            NpcKind::SeekerTail => generic_anchor(assets.npc_sheet(100), 1, n, w, h),
            // W4-d35 (E): the 101/102/103/104/109 draw arms. Sheets phase:
            // NPC_101/102 PACKED (62x210 five rows, 48x168 six rows);
            // NPC_103 (KIND_WIRE_2_SHEETS) and NPC_104/109 (AUDIT4_NPC_SHEETS)
            // now also resolve (audit 4 c19911/c19912).
            NpcKind::Clinger => generic_anchor(assets.npc_sheet(101), 5, n, w, h),
            NpcKind::AnglerFish => generic_anchor(assets.npc_sheet(102), 6, n, w, h),
            NpcKind::GreenJellyfish => generic_anchor(assets.npc_sheet(103), 7, n, w, h),
            NpcKind::Werewolf => humanoid_draw(assets.npc_sheet(104), 16, n, w, h),
            NpcKind::Clown => humanoid_draw(assets.npc_sheet(109), 12, n, w, h),
            // W4-d35 (F): the 110/112/116/120/121 draw arms. Sheets phase:
            // NPC_112/116/121 PACKED (16x16 one row, 110x300 six rows,
            // 90x168 four rows); NPC_110/120 now resolve via AUDIT4_NPC_SHEETS
            // (audit 4 c19911/c19912).
            NpcKind::SkeletonArcher => humanoid_draw(assets.npc_sheet(110), 20, n, w, h),
            NpcKind::VileSpit => generic_anchor(assets.npc_sheet(112), 1, n, w, h),
            NpcKind::TheHungryII => generic_anchor(assets.npc_sheet(116), 6, n, w, h),
            NpcKind::ChaosElemental => humanoid_draw(assets.npc_sheet(120), 15, n, w, h),
            NpcKind::Slimer => generic_anchor(assets.npc_sheet(121), 4, n, w, h),
            // W4-d35 (G): the 122/137/140 draw arms. Sheets phase: NPC_137
            // PACKED (44x128 four rows); NPC_122 (KIND_WIRE_2_SHEETS) and
            // NPC_140 (AUDIT4_NPC_SHEETS) now also resolve (audit 4 c19911/c19912).
            NpcKind::Gastropod => generic_anchor(assets.npc_sheet(122), 11, n, w, h),
            NpcKind::IlluminantBat => generic_anchor(assets.npc_sheet(137), 4, n, w, h),
            NpcKind::PossessedArmor => humanoid_draw(assets.npc_sheet(140), 15, n, w, h),
            NpcKind::RockGolem => {
                scaled_anchor(assets.npc_sheet(631), npc_rows(631), n, w, h)
            }
            NpcKind::MaggotZombie => {
                pumpkin_moon_draw(assets.npc_sheet(632), npc_rows(632), n, w, h)
            }
            NpcKind::SporeBat => {
                pumpkin_moon_draw(assets.npc_sheet(634), npc_rows(634), n, w, h)
            }
            NpcKind::SporeSkeleton => {
                pumpkin_moon_draw(assets.npc_sheet(635), npc_rows(635), n, w, h)
            }
            // F533 c2108 (a16-097): the port-local HallowBoss alias (636) used
            // to fall through to this bare pumpkin_moon_draw arm; it now shares
            // the dedicated `draw_empress` arm below (C# `case 636`).
            NpcKind::GemSquirrelAmethyst => {
                pumpkin_moon_draw(assets.npc_sheet(639), npc_rows(639), n, w, h)
            }
            NpcKind::GemSquirrelTopaz => {
                pumpkin_moon_draw(assets.npc_sheet(640), npc_rows(640), n, w, h)
            }
            NpcKind::GemSquirrelSapphire => {
                pumpkin_moon_draw(assets.npc_sheet(641), npc_rows(641), n, w, h)
            }
            NpcKind::GemSquirrelEmerald => {
                pumpkin_moon_draw(assets.npc_sheet(642), npc_rows(642), n, w, h)
            }
            NpcKind::GemSquirrelRuby => {
                pumpkin_moon_draw(assets.npc_sheet(643), npc_rows(643), n, w, h)
            }
            NpcKind::GemSquirrelDiamond => {
                pumpkin_moon_draw(assets.npc_sheet(644), npc_rows(644), n, w, h)
            }
            NpcKind::GemSquirrelAmber => {
                pumpkin_moon_draw(assets.npc_sheet(645), npc_rows(645), n, w, h)
            }
            NpcKind::GemBunnyAmethyst => {
                pumpkin_moon_draw(assets.npc_sheet(646), npc_rows(646), n, w, h)
            }
            NpcKind::GemBunnyTopaz => {
                pumpkin_moon_draw(assets.npc_sheet(647), npc_rows(647), n, w, h)
            }
            NpcKind::GemBunnySapphire => {
                pumpkin_moon_draw(assets.npc_sheet(648), npc_rows(648), n, w, h)
            }
            NpcKind::GemBunnyEmerald => {
                pumpkin_moon_draw(assets.npc_sheet(649), npc_rows(649), n, w, h)
            }
            NpcKind::GemBunnyRuby => {
                pumpkin_moon_draw(assets.npc_sheet(650), npc_rows(650), n, w, h)
            }
            NpcKind::GemBunnyDiamond => {
                pumpkin_moon_draw(assets.npc_sheet(651), npc_rows(651), n, w, h)
            }
            NpcKind::GemBunnyAmber => {
                pumpkin_moon_draw(assets.npc_sheet(652), npc_rows(652), n, w, h)
            }
            NpcKind::HellButterfly => {
                pumpkin_moon_draw(assets.npc_sheet(653), npc_rows(653), n, w, h)
            }
            NpcKind::Lavafly => {
                pumpkin_moon_draw(assets.npc_sheet(654), npc_rows(654), n, w, h)
            }
            NpcKind::MagmaSnail => {
                pumpkin_moon_draw(assets.npc_sheet(655), npc_rows(655), n, w, h)
            }
            NpcKind::QueenSlimeBoss => {
                queen_slime_draw(assets.npc_sheet(657), n, w, h)
            }
            NpcKind::QueenSlimeMinionBlue => {
                pumpkin_moon_draw(assets.npc_sheet(658), npc_rows(658), n, w, h)
            }
            NpcKind::QueenSlimeMinionPink => {
                pumpkin_moon_draw(assets.npc_sheet(659), npc_rows(659), n, w, h)
            }
            NpcKind::QueenSlimeMinionPurple => {
                pumpkin_moon_draw(assets.npc_sheet(660), npc_rows(660), n, w, h)
            }
            NpcKind::EmpressButterfly => {
                pumpkin_moon_draw(assets.npc_sheet(661), npc_rows(661), n, w, h)
            }
            NpcKind::PirateGhost => {
                pumpkin_moon_draw(assets.npc_sheet(662), npc_rows(662), n, w, h)
            }
            NpcKind::TorchGod => {
                pumpkin_moon_draw(assets.npc_sheet(664), npc_rows(664), n, w, h)
            }
            NpcKind::ChaosBallTim => {
                pumpkin_moon_draw(assets.npc_sheet(665), npc_rows(665), n, w, h)
            }
            NpcKind::VileSpitEaterOfWorlds => {
                scaled_anchor(assets.npc_sheet(666), npc_rows(666), n, w, h)
            }
            NpcKind::GoldenSlime => {
                pumpkin_moon_draw(assets.npc_sheet(667), npc_rows(667), n, w, h)
            }
            NpcKind::Stinkbug => {
                pumpkin_moon_draw(assets.npc_sheet(669), npc_rows(669), n, w, h)
            }
            NpcKind::ScarletMacaw => {
                pumpkin_moon_draw(assets.npc_sheet(671), npc_rows(671), n, w, h)
            }
            NpcKind::BlueMacaw => {
                pumpkin_moon_draw(assets.npc_sheet(672), npc_rows(672), n, w, h)
            }
            NpcKind::Toucan => {
                pumpkin_moon_draw(assets.npc_sheet(673), npc_rows(673), n, w, h)
            }
            NpcKind::YellowCockatiel => {
                pumpkin_moon_draw(assets.npc_sheet(674), npc_rows(674), n, w, h)
            }
            NpcKind::GrayCockatiel => {
                pumpkin_moon_draw(assets.npc_sheet(675), npc_rows(675), n, w, h)
            }
            // Doc-sweep lane 36 — the ShimmerSlime draws its own 2-frame
            // strip (`Main.npcFrameCount[676]` = 2) at the generic
            // centred anchor (the small-kinds shape).
            NpcKind::ShimmerSlime => {
                pumpkin_moon_draw(assets.npc_sheet(676), npc_rows(676), n, w, h)
            }
            NpcKind::Shimmerfly => {
                pumpkin_moon_draw(assets.npc_sheet(677), npc_rows(677), n, w, h)
            }
            NpcKind::BoundTownSlimeOld => {
                pumpkin_moon_draw(assets.npc_sheet(685), npc_rows(685), n, w, h)
            }
            NpcKind::BoundTownSlimePurple => {
                // `Main.cs:24365-24373` — `type == 686` draws the WHOLE frame
                // at `rCurrentNPC.Top` with origin `(fw/2, 0)`; the port's
                // `generic_anchor` centred it on the box instead.
                top_anchor(assets.npc_sheet(686), npc_rows(686), n, w)
            }
            NpcKind::BoundTownSlimeYellow => {
                pumpkin_moon_draw(assets.npc_sheet(687), npc_rows(687), n, w, h)
            }
            NpcKind::Pufferfish => {
                pumpkin_moon_draw(assets.npc_sheet(688), npc_rows(688), n, w, h)
            }
            NpcKind::OwlMimic => {
                pumpkin_moon_draw(assets.npc_sheet(689), npc_rows(689), n, w, h)
            }
            NpcKind::StatueMimic => {
                pumpkin_moon_draw(assets.npc_sheet(690), npc_rows(690), n, w, h)
            }
            NpcKind::MossZombie => {
                pumpkin_moon_draw(assets.npc_sheet(691), npc_rows(691), n, w, h)
            }
            NpcKind::Orca => {
                pumpkin_moon_draw(assets.npc_sheet(692), npc_rows(692), n, w, h)
            }
            NpcKind::LibrarianSkeleton => {
                pumpkin_moon_draw(assets.npc_sheet(693), npc_rows(693), n, w, h)
            }
            NpcKind::WaterBoltMimic => {
                pumpkin_moon_draw(assets.npc_sheet(694), npc_rows(694), n, w, h)
            }
            NpcKind::PalworldCattivaDistressed => {
                pumpkin_moon_draw(assets.npc_sheet(695), npc_rows(695), n, w, h)
            }
            NpcKind::PalworldFoxsparksDistressed => {
                foxparks_draw(assets.npc_sheet(696), n, w, h)
            }
            NpcKind::DungeonSpirit => {
                pumpkin_moon_draw(assets.npc_sheet(288), npc_rows(288), n, w, h)
            },
            // W4-d40 sheets phase + audit 4 c19995: the 56 kinds of the
            // 421-490 band draw their OWN `NPC_<id>` sheet (`D40_SHEETS`,
            // all 55 packed; the 20 formerly deferred sheets ride the
            // multi-page atlas now) at `SetFrameSize`'s integer-division row
            // height (`NPC.cs:67525-67533`) over `Main.npcFrameCount[type]`
            // (`Main.cs:2047-2119`, `npc_rows`), generic centred anchor
            // (`Main.cs:25633`) — the blood-moon/small-kinds shape.
            // The Hide-fold kinds (ArmedZombie*, BoneThrowingSkeleton*,
            // CultistDragonBody*, MothronEgg, TargetDummy) draw their own
            // sheets via `texture_net_id`'s vanilla rows (the d35
            // DiggerBody/SeekerBody fishron-hazard precedent).
            NpcKind::ArmedZombie
            | NpcKind::ArmedZombieEskimo
            | NpcKind::ArmedZombiePincussion
            | NpcKind::ArmedZombieSlimed
            | NpcKind::ArmedZombieSwamp
            | NpcKind::ArmedZombieTwiggy
            | NpcKind::ArmedZombieCenx
            | NpcKind::CultistTablet
            | NpcKind::CultistDevote
            | NpcKind::CultistBossClone
            | NpcKind::GoldBird
            | NpcKind::GoldBunny
            // E8 merge: GoldButterfly rides the c10 scaled_anchor arm below
            // (the per-spawn scale latch, NPC.cs:44973).
            | NpcKind::GoldFrog
            | NpcKind::GoldGrasshopper
            | NpcKind::GoldMouse
            | NpcKind::GoldWorm
            | NpcKind::BoneThrowingSkeleton
            | NpcKind::BoneThrowingSkeleton2
            | NpcKind::BoneThrowingSkeleton3
            | NpcKind::BoneThrowingSkeleton4
            | NpcKind::SkeletonMerchant
            | NpcKind::CultistDragonHead
            | NpcKind::CultistDragonBody1
            | NpcKind::CultistDragonBody2
            | NpcKind::CultistDragonBody3
            | NpcKind::CultistDragonBody4
            | NpcKind::CultistDragonTail
            | NpcKind::Butcher
            | NpcKind::CreatureFromTheDeep
            | NpcKind::Fritz
            | NpcKind::Nailhead
            | NpcKind::CrimsonBunny
            | NpcKind::Psycho
            | NpcKind::DeadlySphere
            | NpcKind::DrManFly
            | NpcKind::ThePossessed
            | NpcKind::CrimsonPenguin
            | NpcKind::ShadowFlameApparition
            | NpcKind::BigMimicCorruption
            | NpcKind::BigMimicCrimson
            | NpcKind::BigMimicHallow
            | NpcKind::BigMimicJungle
            | NpcKind::Mothron
            | NpcKind::MothronEgg
            | NpcKind::MothronSpawn
            | NpcKind::Medusa
            | NpcKind::GreekSkeleton
            | NpcKind::GraniteGolem
            | NpcKind::GraniteFlyer
            | NpcKind::EnchantedNightcrawler
            | NpcKind::Grubby
            | NpcKind::Sluggy
            | NpcKind::Buggy
            | NpcKind::TargetDummy
            => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d34 kinds 1-70: each kind draws its own sheet at the
            // SetFrameSize row height over Main.npcFrameCount[type], the
            // generic centred anchor (the pumpkin arm's shape).
            NpcKind::AngryBones => {
                humanoid_draw(assets.npc_sheet(31), npc_rows(31), n, w, h)
            }
            NpcKind::CursedSkull => {
                pumpkin_moon_draw(assets.npc_sheet(34), npc_rows(34), n, w, h)
            }
            NpcKind::OldMan => {
                humanoid_draw(assets.npc_sheet(37), npc_rows(37), n, w, h)
            }
            NpcKind::ManEater => {
                pumpkin_moon_draw(assets.npc_sheet(43), npc_rows(43), n, w, h)
            }
            NpcKind::Bunny => {
                pumpkin_moon_draw(assets.npc_sheet(46), npc_rows(46), n, w, h)
            }
            // W4-d34: the Bone Serpent's single-frame segments at the generic
            // anchor (the wyvern shape); the CorruptBunny + Harpy their strips.
            NpcKind::BoneSerpentHead => generic_anchor(assets.npc_sheet(39), 1, n, w, h),
            NpcKind::BoneSerpentBody => generic_anchor(assets.npc_sheet(40), 1, n, w, h),
            NpcKind::BoneSerpentTail => generic_anchor(assets.npc_sheet(41), 1, n, w, h),
            NpcKind::CorruptBunny => {
                pumpkin_moon_draw(assets.npc_sheet(47), npc_rows(47), n, w, h)
            }
            NpcKind::Harpy => {
                pumpkin_moon_draw(assets.npc_sheet(48), npc_rows(48), n, w, h)
            }
            // W4-d34 (phase 3): each kind draws its own sheet at the
            // SetFrameSize row height (the pumpkin arm's shape).
            NpcKind::Snatcher => {
                pumpkin_moon_draw(assets.npc_sheet(56), npc_rows(56), n, w, h)
            }
            NpcKind::CorruptGoldfish => {
                pumpkin_moon_draw(assets.npc_sheet(57), npc_rows(57), n, w, h)
            }
            NpcKind::Vulture => {
                pumpkin_moon_draw(assets.npc_sheet(61), npc_rows(61), n, w, h)
            }
            NpcKind::Demon => {
                pumpkin_moon_draw(assets.npc_sheet(62), npc_rows(62), n, w, h)
            }
            NpcKind::BlueJellyfish => {
                pumpkin_moon_draw(assets.npc_sheet(63), npc_rows(63), n, w, h)
            }
            // W4-d34 (phase 4, merge-side): the Crab draws its own strip at
            // the SetFrameSize row height; the Dungeon Guardian its
            // single-frame head at the generic anchor. PinkJellyfish/
            // Antlion/SpikeBall dropped with the g8-owned dups (367 §1).
            NpcKind::Crab => {
                pumpkin_moon_draw(assets.npc_sheet(67), npc_rows(67), n, w, h)
            }
            NpcKind::DungeonGuardian => {
                generic_anchor(assets.npc_sheet(68), npc_rows(68), n, w, h)
            }

            // W4-d38 b7 — own NPC_333 sheet, generic centred anchor.
            NpcKind::SlimeRibbonWhite => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b7 — own NPC_334 sheet, generic centred anchor.
            NpcKind::SlimeRibbonYellow => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b7 — own NPC_335 sheet, generic centred anchor.
            NpcKind::SlimeRibbonGreen => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b7 — own NPC_336 sheet, generic centred anchor.
            NpcKind::SlimeRibbonRed => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b7 — own NPC_337 sheet, generic centred anchor.
            NpcKind::BunnyXmas => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b6 — own NPC_318 sheet, generic centred anchor.
            NpcKind::DemonEyeSpaceship => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b6 — own NPC_322 sheet, generic centred anchor.
            NpcKind::SkeletonTopHat => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b6 — own NPC_323 sheet, generic centred anchor.
            NpcKind::SkeletonAstonaut => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b6 — own NPC_324 sheet, generic centred anchor.
            NpcKind::SkeletonAlien => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b6 — own NPC_328 sheet, generic centred anchor.
            NpcKind::PumpkingBlade => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b5 — own NPC_302 sheet, generic centred anchor.
            NpcKind::SlimeMasked => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b5 — own NPC_303 sheet, generic centred anchor.
            NpcKind::BunnySlimed => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b5 — own NPC_304 sheet, generic centred anchor.
            NpcKind::HoppinJack => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b5 — own NPC_316 sheet, generic centred anchor.
            NpcKind::Ghost => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b5 — own NPC_317 sheet, generic centred anchor.
            NpcKind::DemonEyeOwl => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b4 — own NPC_297 sheet, generic centred anchor.
            NpcKind::BirdBlue => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b4 — own NPC_298 sheet, generic centred anchor.
            NpcKind::BirdRed => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b4 — own NPC_299 sheet, generic centred anchor.
            NpcKind::Squirrel => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b4 — own NPC_300 sheet, generic centred anchor.
            NpcKind::Mouse => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b4 — own NPC_301 sheet, generic centred anchor.
            NpcKind::Raven => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b3 — own NPC_292 sheet, generic centred anchor.
            NpcKind::TacticalSkeleton => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b3 — own NPC_293 sheet, generic centred anchor.
            NpcKind::SkeletonCommando => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b3 — own NPC_294 sheet, generic centred anchor.
            NpcKind::AngryBonesBig => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b3 — own NPC_295 sheet, generic centred anchor.
            NpcKind::AngryBonesBigMuscle => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b3 — own NPC_296 sheet, generic centred anchor.
            NpcKind::AngryBonesBigHelmet => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b2 — own NPC_286 sheet, generic centred anchor.
            NpcKind::DiabolistWhite => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b2 — own NPC_287 sheet, generic centred anchor.
            NpcKind::BoneLee => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b2 — own NPC_289 sheet, generic centred anchor.
            NpcKind::GiantCursedSkull => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b2 — own NPC_290 sheet, generic centred anchor.
            NpcKind::Paladin => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b2 — own NPC_291 sheet, generic centred anchor.
            NpcKind::SkeletonSniper => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b1 — own NPC_281 sheet, generic centred anchor.
            NpcKind::RaggedCaster => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b1 — own NPC_282 sheet, generic centred anchor.
            NpcKind::RaggedCasterOpenCoat => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b1 — own NPC_283 sheet, generic centred anchor.
            NpcKind::Necromancer => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b1 — own NPC_284 sheet, generic centred anchor.
            NpcKind::NecromancerArmored => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d38 b1 — own NPC_285 sheet, generic centred anchor.
            NpcKind::DiabolistRed => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d37 — the NPCID 211-280 band draws its OWN sheet
            // (`TextureAssets.Npc[type]`, the `D37_SHEETS` rows) at
            // `SetFrameSize`'s integer-division row height over
            // `Main.npcFrameCount[type]` (`Main.cs:2047-2119`) with the generic
            // centred anchor (`Main.cs:26088-26089`) — the wave-A shape.
            NpcKind::CochinealBeetle
            | NpcKind::CyanBeetle
            | NpcKind::LacBeetle
            | NpcKind::SeaSnail
            | NpcKind::Squid
            | NpcKind::FlyingFish
            | NpcKind::FlyingSnake
            | NpcKind::Pirate
            | NpcKind::GoldfishWalker
            | NpcKind::HornetFatty
            | NpcKind::HornetHoney
            | NpcKind::HornetLeafy
            | NpcKind::HornetSpikey
            | NpcKind::HornetStingy
            | NpcKind::JungleCreeper
            | NpcKind::JungleCreeperWall
            | NpcKind::BlackRecluseWall
            | NpcKind::BloodCrawler
            | NpcKind::BloodCrawlerWall
            | NpcKind::BloodFeeder
            | NpcKind::BloodJelly
            | NpcKind::IceGolem
            | NpcKind::RainbowSlime
            | NpcKind::Eyezor
            | NpcKind::Parrot
            | NpcKind::Reaper
            | NpcKind::ZombieMushroom
            | NpcKind::ZombieMushroomHat
            | NpcKind::FungoFish
            | NpcKind::AnomuraFungus
            | NpcKind::MushiLadybug
            | NpcKind::FungiBulb
            | NpcKind::GiantFungiBulb
            | NpcKind::IchorSticker
            | NpcKind::RustyArmoredBonesAxe
            | NpcKind::RustyArmoredBonesFlail
            | NpcKind::RustyArmoredBonesSword
            | NpcKind::RustyArmoredBonesSwordNoArmor
            | NpcKind::BlueArmoredBones
            | NpcKind::BlueArmoredBonesMace
            | NpcKind::BlueArmoredBonesNoPants
            | NpcKind::BlueArmoredBonesSword
            | NpcKind::HellArmoredBones
            | NpcKind::HellArmoredBonesSpikeShield
            | NpcKind::HellArmoredBonesMace
            | NpcKind::HellArmoredBonesSword => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::BloodMummy => {
                generic_anchor(assets.npc_sheet(630), npc_rows(630), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::SeaTurtle => {
                generic_anchor(assets.npc_sheet(625), npc_rows(625), n, w, h)
            }
            NpcKind::Seahorse => {
                generic_anchor(assets.npc_sheet(626), npc_rows(626), n, w, h)
            }
            NpcKind::GoldSeahorse => {
                generic_anchor(assets.npc_sheet(627), npc_rows(627), n, w, h)
            }
            NpcKind::Dandelion => {
                generic_anchor(assets.npc_sheet(628), npc_rows(628), n, w, h)
            }
            NpcKind::IceMimic => {
                generic_anchor(assets.npc_sheet(629), npc_rows(629), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::GoblinShark => {
                generic_anchor(assets.npc_sheet(620), npc_rows(620), n, w, h)
            }
            NpcKind::BloodEelHead => {
                generic_anchor(assets.npc_sheet(621), npc_rows(621), n, w, h)
            }
            NpcKind::BloodEelBody => {
                generic_anchor(assets.npc_sheet(622), npc_rows(622), n, w, h)
            }
            NpcKind::BloodEelTail => {
                generic_anchor(assets.npc_sheet(623), npc_rows(623), n, w, h)
            }
            NpcKind::Gnome => {
                generic_anchor(assets.npc_sheet(624), npc_rows(624), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::Turtle => {
                generic_anchor(assets.npc_sheet(616), npc_rows(616), n, w, h)
            }
            NpcKind::TurtleJungle => {
                generic_anchor(assets.npc_sheet(617), npc_rows(617), n, w, h)
            }
            NpcKind::BloodNautilus => {
                generic_anchor(assets.npc_sheet(618), npc_rows(618), n, w, h)
            }
            NpcKind::BloodSquid => {
                generic_anchor(assets.npc_sheet(619), npc_rows(619), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::Rat => {
                generic_anchor(assets.npc_sheet(610), npc_rows(610), n, w, h)
            }
            NpcKind::Owl => {
                generic_anchor(assets.npc_sheet(611), npc_rows(611), n, w, h)
            }
            NpcKind::WaterStrider => {
                generic_anchor(assets.npc_sheet(612), npc_rows(612), n, w, h)
            }
            NpcKind::GoldWaterStrider => {
                generic_anchor(assets.npc_sheet(613), npc_rows(613), n, w, h)
            }
            NpcKind::ExplosiveBunny => {
                generic_anchor(assets.npc_sheet(614), npc_rows(614), n, w, h)
            }
            // E8 merge: the d42 Seagull2 generic_anchor draw dropped - the
            // c10 waterfowl pumpkin_moon_draw group above owns it (the
            // integer-division SetFrameSize row height, the faithful one).
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::TorchZombie => {
                generic_anchor(assets.npc_sheet(590), npc_rows(590), n, w, h)
            }
            NpcKind::ArmedTorchZombie => {
                generic_anchor(assets.npc_sheet(591), npc_rows(591), n, w, h)
            }
            NpcKind::GoldGoldfishWalker => {
                generic_anchor(assets.npc_sheet(593), npc_rows(593), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::ZombieMerman => {
                generic_anchor(assets.npc_sheet(586), npc_rows(586), n, w, h)
            }
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            NpcKind::DD2LightningBug => {
                generic_anchor(assets.npc_sheet(578), npc_rows(578), n, w, h)
            }
            NpcKind::BartenderUnconscious => {
                generic_anchor(assets.npc_sheet(579), npc_rows(579), n, w, h)
            }
            NpcKind::WalkingAntlion => {
                generic_anchor(assets.npc_sheet(580), npc_rows(580), n, w, h)
            }
            NpcKind::LarvaeAntlion => {
                generic_anchor(assets.npc_sheet(582), npc_rows(582), n, w, h)
            }
            // W4-c3: the WaterBoltMimic draws its own sheet
            // (`STYLE10_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[694]` = 30 (`Main.cs:2047-2119`)
            // with the generic centred anchor - the pumpkin arm's shape.
            // The 34/289 draw arms dropped per E8 (d34/d38's arms above
            // own them); the C#'s `GetAlpha` overrides for ALL THREE are
            // carried by the tint seam below (W4-c3 gap 4, keep-tint-
            // rekeyed per 329 s3 - d34/d38 have no GetAlpha overrides).
            // W4-c4: the style-44 swimmers draw their own sheets
            // (`STYLE44_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (`Main.cs:2047-2119`:
            // 224/587 four frames, 509/581 nine) with the generic centred
            // anchor — the small-kinds arm's shape. All four rotate (the
            // whitelist below): the antlions' AI tilt (`NPC.cs:30963`/
            // `:30996`) and the fish's FindFrame tilt (`:74768`/`:74773`).
            // E8 merge: FlyingFish's draw is d37's group arm above (the
            // identical texture_net_id shape - keep-one).
            NpcKind::GiantFlyingAntlion
            | NpcKind::FlyingAntlion
            | NpcKind::EyeballFlyingFish => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-c4: the style-16 swimmers draw their own sheets
            // (`STYLE16_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (`Main.cs:2047-2119`:
            // 57/157/241/465/592/607/688 six frames, 615 five, 692 sixteen)
            // with the generic centred anchor — the style-44 arm's shape.
            // All nine rotate (the whitelist below): the AI's
            // `vy * direction * 0.1` tilt (`NPC.cs:24008-24019`), the
            // Dolphin's leap tilt (`:23607-23615`) and the Orca's aim
            // (`:23990-24007`). The Orca's sheet is atlas-deferred —
            // `npc_sheet(692)` returns None and the draw skips (the wyvern
            // precedent).
            // E8 merge drops: CorruptGoldfish (d34's arm above),
            // BloodFeeder (d37's group arm above), Pufferfish/Orca (d43).
            NpcKind::Arapaima
            | NpcKind::CrimsonGoldfish
            | NpcKind::GoldGoldfish
            | NpcKind::Pupfish
            | NpcKind::Dolphin => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d33 — the dragonflies draw their own sheets
            // (`DRAGONFLY_SHEETS`) at `SetFrameSize`'s integer-division
            // row height over `Main.npcFrameCount[type]` = 4
            // (`Main.cs:2047-2119`). Scale stays 1 (the row writes no
            // scale) and none rotates (the aiStyle-114 arm writes no
            // rotation) — the generic centred anchor.
            NpcKind::BlackDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(595), npc_rows(595), n, w, h)
            }
            NpcKind::BlueDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(596), npc_rows(596), n, w, h)
            }
            NpcKind::GreenDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(597), npc_rows(597), n, w, h)
            }
            NpcKind::OrangeDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(598), npc_rows(598), n, w, h)
            }
            NpcKind::RedDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(599), npc_rows(599), n, w, h)
            }
            NpcKind::YellowDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(600), npc_rows(600), n, w, h)
            }
            NpcKind::GoldDragonfly => {
                pumpkin_moon_draw(assets.npc_sheet(601), npc_rows(601), n, w, h)
            }
            // W4-d33 wiring — the fairy critters draw their own 4-row
            // sheets (`FAIRY_BALLOON_SHEETS`) at `SetFrameSize`'s
            // integer-division row height over
            // `Main.npcFrameCount[583..585]` = 4 (`Main.cs:2047-2119`); the
            // aiStyle-112 FindFrame arm writes rotation = vx * 0.1
            // (`NPC.cs:69838`) — the rotation whitelist below carries
            // them. Scale stays 1 (the row writes none).
            NpcKind::FairyCritterPink => {
                pumpkin_moon_draw(assets.npc_sheet(583), npc_rows(583), n, w, h)
            }
            NpcKind::FairyCritterGreen => {
                pumpkin_moon_draw(assets.npc_sheet(584), npc_rows(584), n, w, h)
            }
            NpcKind::FairyCritterBlue => {
                pumpkin_moon_draw(assets.npc_sheet(585), npc_rows(585), n, w, h)
            }
            // W4-d33 wiring — the windy balloon's DEDICATED draw arm
            // (`Main.cs:24343-24364`, `else if (type == 594)`): the NPC_594
            // sheet is an 8-COLUMN colour strip (`Frame(8, 1, frame.Y)`
            // `:24347` — the raw ai[2] colour 1..7 picks the column;
            // `Frame(8)` `:24348` the balloon-only first column). The anchor
            // is `Top` (`:24346`) with origin `(frame_w/2, 0)` (`:24349`),
            // rotation = the balloon's vx*0.05, scale = the SLAVE's scale
            // (`:24355`, 1 while slave-less — the C#'s `scale5` default).
            // The slave-tinted balloon double-draw (`nPC.GetAlpha/GetColor`,
            // `:24360-24361`) + the DrawNPC_SlimeItem cargo overlay
            // (`:24358`) are emitted AHEAD of the body in the draw tail
            // (c19928).
            NpcKind::WindyBalloon => {
                let tex = assets.npc_sheet(594);
                // `Utils.Frame` (`Utils.cs`): INTEGER division — the
                // 8-column strip's cell width loses the remainder.
                let fw = tex.map_or(32.0, |t| (t.w as i32 / 8) as f32);
                let fh = tex.map_or(46.0, |t| t.h);
                // `position5 = Top - screenPos`, origin (fw/2, 0): the
                // quad's top-left sits at (Top.X - fw/2, Top.Y).
                (tex, fh, [fw, fh], [n.x + w * 0.5 - fw * 0.5, n.y])
            }
            // W4-c7 — the firefly family draws its own sheet
            // (`FIREFLY_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (355/358/654 four
            // rows, 677 four — `Main.cs:2047-2119`; the FindFrame case-677
            // wrap at 5 is the vanilla's own over-read quirk, kept in
            // `find_frame`). The `NPC.scale` latch (0.75..1.10) rides
            // `scaled_anchor` (the BlazingWheel's convention); only the
            // Shimmerfly rotates (the arm's `vx * 0.3` tail,
            // `NPC.cs:34234-34237` — the whitelist below).
            NpcKind::Firefly => scaled_anchor(assets.npc_sheet(355), npc_rows(355), n, w, h),
            NpcKind::LightningBug => scaled_anchor(assets.npc_sheet(358), npc_rows(358), n, w, h),
            // W4-c8 — the crawling-critter family draws its own sheet
            // (`CRAWLER_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (357/448/484/606 two
            // rows, 374/375/485/486/487 four — `Main.cs:2047-2119`) with the
            // generic centred anchor (`Main.cs:26088-26089`) — the
            // AngryNimbus shape. No kind writes `NPC.scale` (all 1f), so
            // the plain anchor stands; the airborne tilt / digger aim ride
            // the rotation whitelist below.
            // E8 merge: the GoldWorm/EnchantedNightcrawler/Grubby/Sluggy/
            // Buggy draws ride d40's group arm above (the identical
            // texture_net_id shape - keep-one).
            NpcKind::Worm
            | NpcKind::TruffleWorm
            | NpcKind::TruffleWormDigger
            | NpcKind::Maggot => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-c9 — the snail family + its shimmer target draw their
            // own sheets (`SNAIL_SHEETS`) at `Main.npcFrameCount[type]`
            // rows (359/360/655 six, 677 four — `Main.cs:2047-2119`)
            // W4-c9 — the snail family draws its own sheets
            // (`SNAIL_SHEETS`) at `Main.npcFrameCount[type]` rows
            // (359/360/655 six — `Main.cs:2047-2119`; the 677
            // draw deduped to c7's firefly arm)
            // with the generic centred anchor. The 359 scale roll
            // (`Next(80,111) * 0.01f`) and the 677 scale latch
            // (`Next(75,111) * 0.01f`) ride `n.scale` — `scaled_anchor`
            // (the BlazingWheel/stardust-cells convention). All four
            // rotate (the whitelist below).
            // E8 merge: the Shimmerfly draw is c7's scaled_anchor arm
            // above (the dup drop).
            NpcKind::Snail | NpcKind::GlowingSnail => {
                let ty = texture_net_id(n.kind);
                scaled_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // E8 merge: the 5 gold draws ride d40's group arm above (the
            // identical texture_net_id shape - the dup drop; the GoldBird
            // rotation rides the gate below).
            // W4-c10 — the waterfowl family: each kind draws its own
            // sheet (`WATERFOWL_SHEETS`) at `SetFrameSize`'s integer-
            // division row height over `Main.npcFrameCount[type]` = 15
            // (`Main.cs:2047-2119`) with the generic centred anchor — the
            // pumpkin arm's shape. The walkers' 4-tick walk strip and
            // the swimmers' wet/still/flight poses ride `find_frame`
            // (`NPC.cs:73747-73886`); the flight tilt rides the rotation
            // whitelist below.
            NpcKind::Duck
            | NpcKind::Duck2
            | NpcKind::DuckWhite
            | NpcKind::DuckWhite2
            | NpcKind::Seagull
            | NpcKind::Seagull2
            | NpcKind::Grebe
            | NpcKind::Grebe2 => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-c10 roster tail — the twelve critters: each kind draws
            // its own sheet (`CRITTER_TAIL_SHEETS`) at `SetFrameSize`'s
            // integer-division row height over its `Main.npcFrameCount`
            // row (2/5/7/3/13/2/6/2/2/4/4/4, `Main.cs:2047-2119`) with the
            // generic centred anchor — the waterfowl arm's shape. The
            // crawlers' 12-tick / |vx|*5 strips, the bird's flight band,
            // the bunny/mouse hops, the butterfly flap and the frog's
            // wet poses ride `find_frame` (`NPC.cs:72774-72883` /
            // `:73627-73650` / `:76855-76904` / `:72739-72772` /
            // `:76619-76685` / `:70959-70980` / `:76514-76565`); the
            // bird/butterfly/crawler tilts ride the rotation whitelist
            // below. The GoldButterfly's per-spawn scale latch
            // (`ai[3]`, `NPC.cs:44973`) rides `scaled_anchor` (the
            // BlazingWheel convention).
            NpcKind::GoldButterfly => {
                let ty = texture_net_id(n.kind);
                scaled_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // E8 merge: the c10 12-critter draw tail dropped - d40's group arm
            // above owns the gold critters and the EnchantedNightcrawler /
            // Grubby / Sluggy / Buggy (the identical texture_net_id shape).
            // W4-c4: the style-44 swimmers draw their own sheets
            // (`STYLE44_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (`Main.cs:2047-2119`:
            // 224/587 four frames, 509/581 nine) with the generic centred
            // anchor — the small-kinds arm's shape. All four rotate (the
            // whitelist below): the antlions' AI tilt (`NPC.cs:30963`/
            // `:30996`) and the fish's FindFrame tilt (`:74768`/`:74773`).
            // W4-c4: the style-16 swimmers draw their own sheets
            // (`STYLE16_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[type]` (`Main.cs:2047-2119`:
            // 57/157/241/465/592/607/688 six frames, 615 five, 692 sixteen)
            // with the generic centred anchor — the style-44 arm's shape.
            // All nine rotate (the whitelist below): the AI's
            // `vy * direction * 0.1` tilt (`NPC.cs:24008-24019`), the
            // Dolphin's leap tilt (`:23607-23615`) and the Orca's aim
            // (`:23990-24007`). The Orca's sheet is atlas-deferred —
            // `npc_sheet(692)` returns None and the draw skips (the wyvern
            // precedent).
            // W4-c6 style-59 wiring: the blade draws its OWN NPC_328 sheet
            // (`TextureAssets.Npc[328]`, `Main.npcFrameCount[328]` = 1,
            // `Main.cs:2047-2119` col 9) at the generic centred anchor — the
            // pumpkin arm's shape. The visual spin is the rotation (the
            // whitelist below) + the two-link PumpkingArm chain draw
            // (`Main.cs:23093-23128`, `pumpking_blade_chain` below the
            // body arm — drawn ahead of the body quad, as the C#).
            // The man-eater family (W4-d23): each kind draws its own
            // `NPC_<id>` sheet at `Main.npcFrameCount[type]` rows
            // (43/56/175 three, 101 five, 259 four, 260 two —
            // `Main.cs:2047-2119`) with the generic centred anchor
            // (`Main.cs:26088-26089`) — the pumpkin arm's shape. The
            // frame machines rest the bulbs at row 0 (no FindFrame case);
            // the chomp/Clinger strips animate. All six rotate (the
            // aiStyle-13 aim writes, the whitelist below).
            NpcKind::AngryTrapper => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // The aiStyle-9 spit/flare family (W4-d23): each draws its own
            // `NPC_<id>` sheet at `Main.npcFrameCount[type]` rows (112/666
            // one, 516 four — `Main.cs:2047-2119`) with the generic centred
            // anchor. The spits rest at row 0; the flare's strip animates.
            // The 516 AI writes `rotation` every tick (the whitelist below).
            NpcKind::VileSpitEoW | NpcKind::SolarFlare => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // The aiStyle-14 flyer family (W4-d23): each kind draws its
            // own `NPC_<id>` sheet at `Main.npcFrameCount[type]` rows
            // (48 six, 62/156 five, 93/121/137/150/151/152/158/226/660
            // four, 634 five, 159 fifteen — `Main.cs:2047-2119`) with the
            // generic centred anchor — the pumpkin arm's shape. The
            // FindFrame machines animate the flap/counter strips; all
            // fourteen tilt (the vx×0.1 writes, the whitelist below).
            NpcKind::IceBat
            | NpcKind::Lavabat
            | NpcKind::GiantFlyingFox
            | NpcKind::RedDevil
            | NpcKind::VampireBat
            | NpcKind::Vampire => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-c6 style-59 wiring: the blade draws its OWN NPC_328 sheet
            // (`TextureAssets.Npc[328]`, `Main.npcFrameCount[328]` = 1,
            // `Main.cs:2047-2119` col 9) at the generic centred anchor — the
            // pumpkin arm's shape. The visual spin is the rotation (the
            // whitelist below) + the two-link PumpkingArm chain draw
            // (`Main.cs:23093-23128`, `pumpking_blade_chain` below the
            // body arm — drawn ahead of the body quad, as the C#).
            // W4-d25 STYLE-26 wiring: the gallopers' draw arms. **Sheet
            // deferral**: NPC_86/155 are NOT packed — the full-set
            // skyline measurement (tools/atlas_sim.js, the L-8b ref
            // repointed to the merge af957ee4) lands at 8132 with NPC_86
            // alone / 8180 with NPC_155 alone but 8217 with BOTH (> the
            // 8192 strict-GPU bound); `npc_sheet` returns None and the
            // draw skips (the d35 (C) deferral precedent). The packing
            // rides the atlas-repack wave. The Unicorn arm mirrors d35
            // (6ed8c22f) verbatim; the row heights ride the integer
            // `SetFrameSize` division (`Main.npcFrameCount` 86 = 16,
            // 155 = 13, `Main.cs:2047-2119`).
            NpcKind::Wolf => pumpkin_moon_draw(assets.npc_sheet(155), npc_rows(155), n, w, h),
            // W4-d25 STYLE-26 wiring (commit 2): the Tumbleweed's draw arm.
            // **Sheet deferral**: NPC_546 is NOT packed (the full-set bound
            // with NPC_86/155 — the d35 precedent); `npc_sheet` returns
            // None and the draw skips. The single frame (row 0) rides the
            // generic anchor; the rotation rides the whitelist below (the
            // machine's `rotation += vx * 0.05` tail, `NPC.cs:62919-62923`).
            NpcKind::Tumbleweed => generic_anchor(assets.npc_sheet(546), 1, n, w, h),
            // W4-e21 — PartyBunny (540) draws its own 7-row sheet with the
            // generic centred anchor — the small-kinds' shape. Bunny (46) is
            // d34's arm above; this covers the merged PartyBunny variant.
            NpcKind::PartyBunny => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d120 — the chatter kinds' own sheets: disabled by the old
            // 8192 atlas bound, the multi-page atlas packs them and audit 4
            // c19911/c19912 chains them into `npc_sheets` (142/178/209 via
            // AUDIT4_NPC_SHEETS; 160 Truffle via D36_SHEETS).
            NpcKind::SantaClaus | NpcKind::Truffle | NpcKind::Steampunker | NpcKind::Cyborg => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d125 empress wiring — the boss's dedicated draw
            // (`DrawNPCDirect_HallowBoss`, `Main.cs:27083-27269`) runs
            // below as its own pass (the Deerclops precedent: the arm
            // computes its own Centre anchor and skips the generic
            // shift). The body sheet is PACKED (the sheets phase,
            // `D125_SHEETS` — the real 166x352 strip, 2 whole 176-px
            // rows, `Main.npcFrameCount[636]` = 2, `Main.cs:2047-2119`).
            // F533 c2108 (a16-097): both port kinds are `NPCID.HallowBoss` 636
            // (`Main.cs:24668-24670` `case 636: DrawNPCDirect_HallowBoss`).
            NpcKind::EmpressOfLight | NpcKind::HallowBoss => {
                quads += draw_empress(r, assets, n, &c, anim_time, camera, zoom, screen, empress_ctx, empress_scan_center);
                continue;
            }
            // The Prismatic Lacewing — the butterfly group's generic draw
            // at `Main.npcFrameCount[661]` = 3 rows (`Main.cs:2047-2119`),
            // the `vx * 0.3` tilt rides the rotation whitelist below
            // (`FindFrame` case 661, `NPC.cs:72747`). Sheet PACKED (the
            // sheets phase — the real 24x72 strip, 3 whole 24-px rows).
            NpcKind::PrismaticLacewing => {
                pumpkin_moon_draw(assets.npc_sheet(661), npc_rows(661), n, w, h)
            }
            // W4-g5 — the two casters' own NPC_172/NPC_693 sheets (3-frame
            // strips, `Main.npcFrameCount[172/693]` = 3), the generic
            // centred anchor (the pumpkin arm's shape). The RuneWizard's
            // alpha ramp rides the generic `n.alpha` fade below; the
            // LibrarianSkeleton's Extra[289] book-circle overlay
            // (`Main.cs:23262-23295`) is drawn ahead of the body by the
            // F533 c2111 block in the draw tail (gated on `assets.extra_289`).
            NpcKind::RuneWizard => {
                pumpkin_moon_draw(assets.npc_sheet(172), npc_rows(172), n, w, h)
            }
            // W4-g8 lane 1 batch 1 — the d22-d33 machines' kinds draw their
            // OWN sheets (`KIND_WIRE_1_SHEETS`) at `SetFrameSize`'s integer-
            // division row height over `Main.npcFrameCount[type]` with the
            // generic centred anchor (`Main.cs:26088-26089`) — the small-
            // kinds wave's shape. The Spike Ball's 1.5 scale rides
            // `scaled_anchor` (the BlazingWheel convention).
            NpcKind::PinkJellyfish
            | NpcKind::Antlion => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            NpcKind::SpikeBall => {
                scaled_anchor(assets.npc_sheet(70), npc_rows(70), n, w, h)
            }
            // W4-g8 lane 1 batch 2 — the d22-d33 machines' kinds draw their
            // OWN sheets (`KIND_WIRE_2_SHEETS`) at the generic centred
            // anchor — the batch-1 shape.
            NpcKind::WallCreeper
            | NpcKind::WallCreeperWall
            | NpcKind::IceElemental
            | NpcKind::Herpling
            | NpcKind::Derpling
            | NpcKind::CrimsonAxe
            | NpcKind::FloatyGross
            | NpcKind::LostGirl
            | NpcKind::Nymph => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-g8 lane 1 batch 3 — the CursedSkull + the bat/flyer family
            // draw their OWN sheets (`KIND_WIRE_3_SHEETS`) at the generic
            // centred anchor. The Slimer's 1.1 / the Lavabat's 1.15 scale
            // ride `scaled_anchor` (the Spike Ball convention).
            // W4-g8 lane 1 batch 4 — the last three kinds draw their OWN
            // sheets (`KIND_WIRE_4_SHEETS`) at the generic centred anchor.
            // W4-g8 machine round 3 — the Vampire draws its OWN sheet
            // (`VAMPIRE_SHEET`) at the generic centred anchor.
            // The dragonfly / fairy-critter / windy-balloon arms above own
            // these rows; this merge copy was unreachable (W4-f18 dedupe).
            // W4-e21 — the bunny pair draws its own sheet (the
            // `SMALL_KIND_SHEETS` rows 46/540) at `SetFrameSize`'s row height
            // over `Main.npcFrameCount[46/540]` = 7 with the generic centred
            // anchor — the small-kinds' shape.
            // W4-f42 — the sandstorm debris + desert family draw their own
            // sheets (`DESERT_SHEETS`) at `Main.npcFrameCount[type]` rows
            // with the generic centred anchor (the wave-A shape). The
            // Tumbleweed's rotation rides `n.rotation` (the AI tail).
            // W4-d9 wiring (d40 rows): the Phantasm Dragon's chain draws
            // its own sheets (`CULTIST_DRAGON_SHEETS`) at the vanilla row
            // counts (`Main.npcFrameCount` 454 = 3, 455-459 = 1) with the
            // generic centred anchor — the small-kinds shape. The 521
            // squidhead's 4-row strip (`npcFrameCount[521]` = 4) rides the
            // same arm.
            NpcKind::AncientCultistSquidhead => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d39 (research/125) — the Butterfly draws its own sheet
            // (`CRITTER_SHEETS`) at `SetFrameSize`'s integer-division row
            // height over `Main.npcFrameCount[356]` = 24
            // (`Main.cs:2047-2119`) with the generic centred anchor
            // (`Main.cs:26088-26089`). The scale rides `n.scale` (the
            // AI's ai[3] latch) via `scaled_anchor` (the stardust cells'
            // convention); the Butterfly rotates (the whitelist below).
            NpcKind::Butterfly => {
                scaled_anchor(assets.npc_sheet(356), npc_rows(356), n, w, h)
            }
            // W4-d39 — the scorpion pair (4 rows) + the grasshopper
            // (2 rows), unscaled (`SetDefaults` writes no scale row).
            NpcKind::ScorpionBlack => {
                pumpkin_moon_draw(assets.npc_sheet(366), npc_rows(366), n, w, h)
            }
            NpcKind::Scorpion => {
                pumpkin_moon_draw(assets.npc_sheet(367), npc_rows(367), n, w, h)
            }
            NpcKind::Grasshopper => {
                pumpkin_moon_draw(assets.npc_sheet(377), npc_rows(377), n, w, h)
            }
            // W4-d39 batch 3 — the teeth bomb (4 rows; the explosion's
            // 160x160 box rides `size_override`, the frame height stays
            // the SHEET's row height) + the archer pair (12 rows each,
            // their OWN sheets — the white's bestiary fold does not
            // fold the draw, the Sharkron2 precedent).
            NpcKind::ChatteringTeethBomb => {
                pumpkin_moon_draw(assets.npc_sheet(378), npc_rows(378), n, w, h)
            }
            NpcKind::CultistArcherBlue => {
                pumpkin_moon_draw(assets.npc_sheet(379), npc_rows(379), n, w, h)
            }
            NpcKind::CultistArcherWhite => {
                pumpkin_moon_draw(assets.npc_sheet(380), npc_rows(380), n, w, h)
            }
            // W4-d41 — the cavern crawdads/shellies draw their OWN sheets
            // (`CAVERN_SHEETS`) at `Main.npcFrameCount[type]` rows
            // (`Main.cs:2047-2119`: 494/495 eight frames, 496/497 twelve) with
            // the generic centred anchor — the wave-A shape.
            NpcKind::Crawdad | NpcKind::Crawdad2 | NpcKind::GiantShelly | NpcKind::GiantShelly2 => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the salamanders draw their OWN sheets
            // (`CAVERN_SHEETS`) at the 11-row strip
            // (`Main.npcFrameCount[498..506]` = 11, `Main.cs:2047-2119`) with
            // the generic centred anchor — the wave-A shape.
            NpcKind::Salamander
            | NpcKind::Salamander2
            | NpcKind::Salamander3
            | NpcKind::Salamander4
            | NpcKind::Salamander5
            | NpcKind::Salamander6
            | NpcKind::Salamander7
            | NpcKind::Salamander8
            | NpcKind::Salamander9 => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the desert antlions + the Dune Splicer chain draw
            // their OWN sheets (`DESERT_SHEETS`) at `Main.npcFrameCount`
            // rows (`Main.cs:2047-2119`: 508 six, 509 nine, 510-512 one) with
            // the generic centred anchor — the wave-A shape. The chain's
            // segments rotate with the trail (the rotation whitelist).
            NpcKind::GiantWalkingAntlion
            | NpcKind::DuneSplicerHead
            | NpcKind::DuneSplicerBody
            | NpcKind::DuneSplicerTail => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the Tomb Crawler chain + the solar fragments draw
            // their OWN sheets (`TOMB_SOLAR_SHEETS`) at
            // `Main.npcFrameCount` rows (`Main.cs:2047-2119`: 513-515 one,
            // 516 four, 519 one) with the generic centred anchor. The
            // chain's segments rotate with the trail; the flare spins.
            NpcKind::TombCrawlerHead
            | NpcKind::TombCrawlerBody
            | NpcKind::TombCrawlerTail
            | NpcKind::SolarGoop => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the ancient orbs + the desert ghouls draw their
            // OWN sheets (`ANCIENT_GHOUL_SHEETS`) at
            // `Main.npcFrameCount` rows (`Main.cs:2047-2119`: 522 one, 523
            // five, 524-526 eight) with the generic centred anchor.
            NpcKind::AncientLight
            | NpcKind::AncientDoom
            | NpcKind::DesertGhoul
            | NpcKind::DesertGhoulCorruption
            | NpcKind::DesertGhoulCrimson => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the hallowed ghoul + the lamias + the sand
            // poachers draw their OWN sheets (`LAMIA_SCORPION_SHEETS`)
            // at `Main.npcFrameCount` rows (`Main.cs:2047-2119`: 527/528/529
            // eight/nine/nine, 530 five, 531 four) with the generic
            // centred anchor. The wall form rotates with its flight.
            NpcKind::DesertGhoulHallow
            | NpcKind::DesertLamiaLight
            | NpcKind::DesertLamiaDark
            | NpcKind::DesertScorpionWalk
            | NpcKind::DesertScorpionWall => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the basilisk + the tortured soul + the slimes +
            // the bride draw their OWN sheets (`BASILISK_SOUL_SHEETS`)
            // at `Main.npcFrameCount` rows (`Main.cs:2047-2119`: 532 eight,
            // 534 eight, 535 two, 536 three, 537 three) with the generic
            // centred anchor. The spiked slime's 1.1 scale rides
            // `scaled_anchor` (the BlazingWheel convention).
            NpcKind::DesertBeast
            | NpcKind::DemonTaxCollector
            | NpcKind::TheBride
            | NpcKind::SandSlime
            // bestiary-roster — 541-545 draw their own NPC_541..545 sheets
            // (`Main.npcFrameCount`: 541 thirteen rows, 542-545 four) at
            // the generic centred anchor (the W4-d41 desert shape).
            | NpcKind::SandElemental
            | NpcKind::SandShark
            | NpcKind::SandsharkCorrupt
            | NpcKind::SandsharkCrimson
            | NpcKind::SandsharkHallow => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            NpcKind::SlimeSpiked => {
                let ty = texture_net_id(n.kind);
                scaled_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d41 — the critters + the tumbler draw their OWN sheets
            // (`CRITTER_TUMBLER_SHEETS`) at `Main.npcFrameCount` rows
            // (`Main.cs:2047-2119`: 538/539 six, 540 seven, 546 one) with
            // the generic centred anchor. The tumbler rotates with its
            // roll (the rotation whitelist).
            NpcKind::SquirrelRed
            | NpcKind::SquirrelGold => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-e26 — the luck critters draw their own sheets
            // (`LUCK_CRITTER_SHEETS`) at `SetFrameSize`'s integer-division
            // row height over `Main.npcFrameCount[type]` (361 thirteen
            // rows, 604/605 eight — `Main.cs:2047-2119`). The ladybugs'
            // `NPC.scale` latch (0.7..0.9, `NPC.cs:47586`) rides
            // `scaled_anchor` (the BlazingWheel/firefly convention); the
            // Frog keeps scale 1 (the generic anchor). None rotates (the
            // aiStyle-115 arm writes no rotation; the Frog FindFrame case
            // writes none either). The Duck dropped to c10 (E8 keep-one).
            NpcKind::Frog => pumpkin_moon_draw(assets.npc_sheet(361), npc_rows(361), n, w, h),
            NpcKind::LadyBug => scaled_anchor(assets.npc_sheet(604), npc_rows(604), n, w, h),
            NpcKind::GoldLadyBug => scaled_anchor(assets.npc_sheet(605), npc_rows(605), n, w, h),
            // Doc-sweep lane 36 — the ShimmerSlime draws its own 2-frame
            // strip (`Main.npcFrameCount[676]` = 2) at the generic
            // centred anchor (the small-kinds shape).
            // W4-f18 first-20 port — batch 1's critters: the generic
            // anchor (`Main.cs:26088-26089`), the sheet's own row height
            // over `Main.npcFrameCount[type]`. The three scale-rolled
            // kinds (355/356/358/359 — the AI latches `scale` from
            // `Next(75,111)`/`Next(80,111)`) ride `scaled_anchor` (the
            // BlazingWheel's shape); the worm's scale stays 1.
            // W4-f18 batch 2 — the GlowingSnail's scale stays 1 (the 359
            // scale roll is type-359-only, `NPC.cs:34361`); the Frog and
            // the walker ducks are grounded (scale 1); the Duck2's flight
            // scale stays 1 too. All ride the generic anchor.
            // W4-f18 batch 3 — the DuckWhite2 (flight, scale 1), the
            // scorpion pair + the TruffleWorm (grounded, scale 1) and the
            // TruffleWormDigger (the burrower, scale 1) ride the generic
            // anchor.
            // W4-f18 batch 4 — the ArmedZombie rides the generic anchor
            // (scale 1 — it carries no scale-rolled draw). The Grasshopper,
            // ChatteringTeethBomb and cultist archers are already drawn by
            // the W4-d39/c4 arms above; their later copies were unreachable.
            // W4-c9 — the Shimmerfly draws its own sheet (`SNAIL_SHEETS`)
            // at `Main.npcFrameCount[677]` rows (four — `Main.cs:2047-2119`)
            // with the generic centred anchor. The 677 scale latch
            // (`Next(75,111) * 0.01f`) rides `n.scale` — `scaled_anchor`
            // (the BlazingWheel/stardust-cells convention). It rotates
            // (the whitelist below). The snail trio's arm stays c9's.
            // W4-d42 - the roster's draw arms ride the generic anchor over
            // their own NPC_<id> sheets. The sheets are NOT packed yet
            // (the atlas headroom - the wyvern deferral precedent), so
            // `npc_sheet` returns None and the arm no-draws.
            // W4-d36 census batch 0 draw — own sheets at npc_rows, the
            // generic anchor (the repack wave packs the strips).
            NpcKind::ToxicSludge
            | NpcKind::Penguin
            | NpcKind::PenguinBlack
            | NpcKind::GiantTortoise
            | NpcKind::IceTortoise
            // W4-d36 E4b — Frankenstein's own 15-row strip (`Main.cs:2047-2119`).
            | NpcKind::Frankenstein
            // W4-d36 E4 batch 2 — the remaining fighters' own strips
            // (163 = 8, 166 = 13, 167 = 15, `Main.cs:2047-2119`). The Black
            // Recluse's `texture_net_id` row keeps the 163 draw sheet
            // under the 238 credit fold.
            | NpcKind::BlackRecluse
            | NpcKind::SwampThing
            | NpcKind::UndeadViking
            // W4-d36 E4 batch 3 — the five kinds' own strips (168 = 12,
            // 170/171/180 = 14, 181 = 16, `Main.cs:2047-2119`).
            | NpcKind::CorruptPenguin
            | NpcKind::PigronCorruption
            | NpcKind::PigronHallow
            | NpcKind::PigronCrimson
            | NpcKind::FaceMonster
            // W4-d36 E4 batch 4 — the four kinds' own strips (185 = 12,
            // 197 = 15, 198 = 16, 199 = 8, `Main.cs:2047-2119`). The Lihzahrd
            // Crawler's `texture_net_id` row keeps the 199 draw sheet
            // under the 198 credit fold.
            | NpcKind::SnowFlinx
            | NpcKind::ArmoredViking
            | NpcKind::Lihzahrd
            | NpcKind::LihzahrdCrawler => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d36 E4 batch 5 — the SEAL batch's five own strips
            // (201/202 = 15, 203 = 16, 204 = 2, 206 = 20,
            // `Main.cs:2047-2119`). The Spiked Jungle Slime's `scale = 1.15`
            // row (`NPC.cs:11619`) rides `scaled_anchor` (the
            // BlazingWheel convention); the four 1f-scale kinds keep the
            // generic anchor.
            NpcKind::SpikedJungleSlime => {
                let ty = texture_net_id(n.kind);
                scaled_anchor(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            NpcKind::HeadacheSkeleton
            | NpcKind::MisassembledSkeleton
            | NpcKind::PantlessSkeleton
            | NpcKind::IcyMerman => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d36 hover batch draw — own sheets at npc_rows (173 = 2,
            // 176 = 2, 205 = 3, `Main.cs:2047-2119`), the generic anchor (the
            // b0 convention; the repack wave packs the strips).
            NpcKind::Crimera
            | NpcKind::MossHornet
            | NpcKind::Moth => {
                let ty = texture_net_id(n.kind);
                pumpkin_moon_draw(assets.npc_sheet(ty), npc_rows(ty), n, w, h)
            }
            // W4-d11 DOC-SWEEP — the BloodSquid draws its own sheet
            // (`SMALL_KIND_SHEETS`' 619 row) at the 6-frame strip
            // (`Main.npcFrameCount[619]` = 6) with the generic centred
            // anchor — the small-kinds shape.
            // W4-d103 WG-POST RETIRE — the Wraith draws its own NPC_82
            // sheet at `SetFrameSize`'s integer-division row height over
            // `Main.npcFrameCount[82]` = 4 (`Main.cs:2047-2119`) with the
            // generic centred anchor — the small-kinds wave's shape (the
            // g8 constants-copy). The vx*0.1 tilt rides the rotation
            // whitelist below.
            // W4-f42 — the sandstorm debris + desert family draw their own
            // sheets (`DESERT_SHEETS`) at `Main.npcFrameCount[type]` rows
            // with the generic centred anchor (the wave-A shape). The
            // Tumbleweed's rotation rides `n.rotation` (the AI tail).
        };
        let Some(tex) = tex else {
            continue;
        };
        // `Main.cs:23431-23433`'s per-kind anchor nudge (`num47` + `num46`): a
        // flat Y shift the C#'s generic draw (and the towers' dedicated
        // arm) add to the anchor. Applied once, here, for every kind.
        // `Main.cs:23434-23560`'s per-kind anchor overrides, applied once here
        // for every generic-anchored kind: the `halfSize` override shifts
        // the frame by `override − frame_h / 2` and the `num47`/`num46`
        // nudge adds its flat pixels. The kinds with dedicated
        // `DrawNPCDirect` arms (the towers' Centre anchor, the saucers'
        // block, the Deerclops' Bottom anchor) compute their own
        // positions and skip both terms, as in the C#.
        // The C#'s whole Y anchor: `pos.Y + height + 4 + halfSize.Y +
        // num47 + num46 + gfxOffY`, drawn from `halfSize` (the frame's
        // centre). Relative to the frame-centred `pos` the arm produced
        // (`bottom + 4 - frame_h/2`), the missing terms are `halfSize.Y -
        // frame_h/2` (the `:23489-23560` overrides) plus `num45/num46/num47`.
        let anchor_shift = if uses_dd2_centre(n.kind) {
            // The shared DD2 block anchors on `Center`: only the flat
            // `num46/num47` nudge and the step-up accumulator apply — no
            // `+4` and no `(h - frame_h)/2` bottom-anchor term.
            npc_anchor_nudge(n) + n.gfx_off_y
        } else if uses_generic_anchor(n.kind) {
            generic_anchor_shift_y(n, h, frame_h)
        } else {
            0.0
        };
        // W4-c3 — the C#'s `num45` X term (`Main.cs:26088`): only the Water
        // Bolt Mimic writes it (`npc_anchor_nudge_x`); every other kind 0.
        let pos = [pos[0] + npc_anchor_nudge_x(n), pos[1] + anchor_shift];
        // R-21: `Main.cs:26088-26089` multiplies the frame size AND the whole
        // sprite by `rCurrentNPC.scale` for every NPC. The old port only did
        // it in `scaled_anchor`, leaving ~10 % size and `fh*(s-1)/2` Y
        // errors on the other generic arms.
        let scale = n.scale;
        let size_unscaled = size;
        let size = [size[0] * scale, size[1] * scale];
        // Seams that already return the SCALED C# top-left (their C# anchors
        // are not the centre-size form): the saucer family (`Main.cs:25154-25161`,
        // `(Center + gfxOffY).Floor() - origin * scale`), the Queen Slime
        // (`Main.cs:24104-24110`, `Bottom + 2 - origin.Y * scale`) and the
        // Foxparks (`Main.cs:24316-24319`, `Bottom - origin * scale`).
        let pos = if saucer_is(n.kind)
            || matches!(
                n.kind,
                NpcKind::QueenSlimeBoss | NpcKind::PalworldFoxsparksDistressed
            )
        {
            pos
        } else {
            [
                pos[0] - size_unscaled[0] * (scale - 1.0) * 0.5,
                pos[1] - size_unscaled[1] * (scale - 1.0) * 0.5,
            ]
        };
        // `Main.cs:25387-25395`'s `case 518` (Solar Spearman) passes
        // `origin = halfSize + (-10, 0)`, so the drawn top-left sits 10 px
        // (scaled) to the right of the generic centre pivot.
        // F459 c2087 (a16-018) — `Main.cs:23772`'s Goblin Shark origin
        // `-4 * spriteDirection` shifts the drawn top-left the opposite
        // `+4 * spriteDirection * scale`; the pivot stays the frame centre.
        let pos = if n.kind == NpcKind::SolarSpearman {
            [pos[0] + 10.0 * scale, pos[1]]
        } else if n.kind == NpcKind::GoblinShark {
            [pos[0] + goblin_shark_x_offset(n), pos[1]]
        } else if let Some(m) = rider_mount {
            // c19907 — `Main.cs:25619-25633`: the rider swaps its Bottom and
            // gfxOffY for the mount's (the X anchor is the rider's own).
            let (_, mh) = m.size();
            [
                pos[0],
                pos[1] + (m.y + mh - (n.y + h)) + (m.gfx_off_y - n.gfx_off_y),
            ]
        } else {
            pos
        };
        // `Main.DrawNPC` multiplies the light by `npc.color`; the slime
        // variants carry their `SetDefaults` colours (alpha included — the
        // premultiplied pipeline renders the translucency directly).
        // `NPC.GetAlpha`'s `(255 - alpha)/255` (`NPC.cs:93406-93412`)
        // rides every NPC: the Golem family spawns at `alpha = 255` and
        // fades in over 26 ticks (the others start at 0 — a no-op tint).
        let fade = 1.0 - n.alpha as f32 / 255.0;
        let base = if n.kind == NpcKind::Slime {
            // B07: the C# draws the slime TWICE — `GetAlpha(npcColor)`
            // (`Main.cs:25512`, the light*fade pass) and then, because
            // `npc.color != default` (`:25513-25516`), `GetColor(npcColor)`
            // whose type-1 arm is `color * light / 255` (`NPC.cs:93705-93710`).
            // The port's premultiplied sprite pipeline composes the two in one
            // quad: the `GetColor` pass draws SECOND, composited OVER the
            // `GetAlpha` pass (`out = src2 + (1-a2) * src1`; audit 4 c19934), i.e.
            // `rgb = c * (k/255 + (1 - k.a/255) * fade)`,
            // `a   = k.a/255 + (1 - k.a/255) * fade`. The old single
            // `c*k*fade` folded both multiplicands and lost the second draw
            // (0.123 alpha instead of 0.583 for the classic blue slime).
            // `NPC.color` (`GetColor`'s type-1 arm): the SetDefaults variant
            // colour, mutated by the paint tint (`NPC.cs:61272-61388`). A
            // `{0,0,0,0}` field means the variant default.
            let k = if n.color == [0, 0, 0, 0] {
                n.slime.stats().color
            } else {
                n.color
            };
            if slime_returns_own_color(n, empress_ctx.map_or(false, |e| e.good_world)) {
                // F533 c2114 (a16-105) - `NPC.cs:94714-94717`: `GetAlpha`
                // returns `this.color` unfaded/unlit; the generic
                // `GetColor` overlay pass still composes on top.
                slime_self_color_tint(k, c)
            } else if k == [0, 0, 0, 0] {
                // `GetColor` on a default colour emits nothing (`:25513` gate).
                [c[0] * fade, c[1] * fade, c[2] * fade, fade]
            } else {
                let kf = |i: usize| k[i] as f32 / 255.0;
                let ka = kf(3);
                [
                    c[0] * (kf(0) + (1.0 - ka) * fade),
                    c[1] * (kf(1) + (1.0 - ka) * fade),
                    c[2] * (kf(2) + (1.0 - ka) * fade),
                    1.0 - (1.0 - fade) * (1.0 - ka),
                ]
            }
        } else if n.color == [0, 0, 0, 0] {
            // `Main.cs:25513-25516`: the second `GetColor(npcColor)` draw runs
            // only when `npc.color != default`.
            [c[0] * fade, c[1] * fade, c[2] * fade, fade]
        } else {
            // Audit 4 c19935 — `Main.cs:25513-25516` draws a second
            // `GetColor(npcColor)` pass for EVERY kind with `npc.color !=
            // default`, not only the slime. The generic arm of
            // `NPC.cs:94987-95030` is the byte difference
            // `clamp(k - (255 - light))` (only type 1 uses the multiply).
            // XNA AlphaBlend adds an alpha-0 source's RGB, so the SandSlime's
            // (51, 50, 0, 0) row (`NPC.cs:15909`) is an additive tint, not the
            // no-op the old comment claimed. Composed OVER the GetAlpha pass:
            // `out = src2 + (1-a2) * src1`.
            let lb = [
                (c[0] * 255.0).clamp(0.0, 255.0) as i32,
                (c[1] * 255.0).clamp(0.0, 255.0) as i32,
                (c[2] * 255.0).clamp(0.0, 255.0) as i32,
            ];
            let o = |i: usize| {
                ((n.color[i] as i32) - (255 - lb[i])).clamp(0, 255) as f32 / 255.0
            };
            let a2 = n.color[3] as f32 / 255.0;
            let f = 1.0 - a2;
            [
                o(0) + f * c[0] * fade,
                o(1) + f * c[1] * fade,
                o(2) + f * c[2] * fade,
                a2 + f * fade,
            ]
        };
        // W4-c3 gap 4 / F534 c2126 (a16-113) — the style-10 family's `GetAlpha`
        // overrides live in `style10_get_alpha`, the production seam the
        // `w4_c3_the_style10_get_alpha_overrides` test now calls. These are
        // DRAW-VISIBLE: the skulls self-illuminate (the C# returns a fixed
        // colour, NOT light-multiplied), so the light-fold above would hide
        // them in the dark dungeon.
        let base = match n.kind {
            // F534 c2115 (a16-106) — `NPC.cs:94883-94888`: `type == 72`
            // overwrites num2..4 from the raw `newColor` (forced White by
            // `Main.cs:23562-23565`); only num5 = newColor.A - alpha fades.
            NpcKind::BlazingWheel => blazing_wheel_get_alpha(fade),
            // NPC.GetAlpha per-type overrides (deep_render_npc §6).
            // `NPC.cs:93445-93448` 402 StardustWormHead: literal White,
            // the fade is not applied.
            NpcKind::StardustWormHead => [1.0, 1.0, 1.0, 1.0],
            // `NPC.cs:93449-93452` 484: literal (250,250,250,200).
            NpcKind::EnchantedNightcrawler => [
                250.0 / 255.0,
                250.0 / 255.0,
                250.0 / 255.0,
                200.0 / 255.0,
            ],
            // `NPC.cs:93494-93500` 454-459 / 521: Lerp(c, White, 0.4),
            // A=150, then the whole colour `* (255 - alpha)/255`.
            NpcKind::CultistDragonHead
            | NpcKind::CultistDragonBody1
            | NpcKind::CultistDragonBody2
            | NpcKind::CultistDragonBody3
            | NpcKind::CultistDragonBody4
            | NpcKind::CultistDragonTail
            | NpcKind::AncientCultistSquidhead => [
                (c[0] + (1.0 - c[0]) * 0.4) * fade,
                (c[1] + (1.0 - c[1]) * 0.4) * fade,
                (c[2] + (1.0 - c[2]) * 0.4) * fade,
                150.0 / 255.0 * fade,
            ],
            // `NPC.cs:93516-93520` 583-585: Lerp(c, White, 0.5) with the
            // draw colour's alpha left alone (no fade term in the C#).
            NpcKind::FairyCritterPink
            | NpcKind::FairyCritterGreen
            | NpcKind::FairyCritterBlue => [
                c[0] + (1.0 - c[0]) * 0.5,
                c[1] + (1.0 - c[1]) * 0.5,
                c[2] + (1.0 - c[2]) * 0.5,
                1.0,
            ],
            // R-31: the C# draws 676 Shimmer Slime / 681 Town Slime Rainbow
            // through the per-pixel `RainbowTownSlime` misc shader
            // (`Main.cs:25971-26006` — `case 676: case 681:`: GetAlpha(npcColor)
            // + shader). The port has no misc-shader hook and stands in with an
            // HSL hue cycle (deviation recorded in docs/ANALYSIS.md, audit 4
            // c19940); the `GetAlpha` inputs match the C#: 681 returns
            // `Color.Lerp(newColor, White, 0.4f) * Opacity` (`NPC.cs:94756-
            // 94759`, the 40 % white lift), 676 has no arm and keeps the plain
            // light * fade (audit 4 c19939/c19941).
            NpcKind::TownSlimeRainbow => {
                let rgb =
                    tr_core::tile_light::hsl_to_rgb((anim_time * 0.1).rem_euclid(1.0), 1.0, 0.5);
                [
                    (rgb[0] + (1.0 - rgb[0]) * 0.4) * fade,
                    (rgb[1] + (1.0 - rgb[1]) * 0.4) * fade,
                    (rgb[2] + (1.0 - rgb[2]) * 0.4) * fade,
                    fade,
                ]
            }
            NpcKind::ShimmerSlime => {
                let rgb =
                    tr_core::tile_light::hsl_to_rgb((anim_time * 0.1).rem_euclid(1.0), 1.0, 0.5);
                [
                    rgb[0] * fade,
                    rgb[1] * fade,
                    rgb[2] * fade,
                    fade,
                ]
            }
            NpcKind::CursedSkull | NpcKind::GiantCursedSkull | NpcKind::WaterBoltMimic => {
                style10_get_alpha(n, c, fade)
            }
            // F11 — the remaining `NPC.GetAlpha` per-type overrides
            // (`NPC.cs:93406-93660`), ported through the same tint seam.
            // Rows whose C# reassigns from the RAW `newColor` bytes skip the
            // `fade`; rows built on the top-of-function `num2/3/4` keep it.
            // Chaos Ball (30) / Chaos Ball Tim (665): fixed translucent white
            // (`NPC.cs:93547-93550`), no fade and no light.
            NpcKind::ChaosBall | NpcKind::ChaosBallTim => [
                250.0 / 255.0,
                250.0 / 255.0,
                250.0 / 255.0,
                100.0 / 255.0,
            ],
            // Glowing Snail (360): raw RGB floored at (75,175,255), A=255
            // (`NPC.cs:93555-93573`).
            NpcKind::GlowingSnail => [
                (((c[0] * 255.0) as u8 as f32).max(75.0)) / 255.0,
                (((c[1] * 255.0) as u8 as f32).max(175.0)) / 255.0,
                1.0,
                1.0,
            ],
            // Magma Snail (655): `Main.cs:25900` draws with
            // `GetAlpha(Color.Orange)`; `NPC.cs:94860-94878` floors the
            // Orange (255,165,0) bytes at (255,100,50), A=255.
            NpcKind::MagmaSnail => magma_snail_tint(),
            // Duke Fishron (370) phase 1: blue lifted toward 1 by 25 %
            // (`NPC.cs:93538-93546`); R/G/A keep the fade.
            NpcKind::DukeFishron if n.ai[0] != -1.0 && n.ai[0] < 9.0 => {
                let num6 = (fade + (1.0 - fade) * 0.25).min(1.0);
                [c[0] * fade, c[1] * fade, c[2] * num6, fade]
            }
            // Pirate Ghost (662): Lerp(White, Cyan, 0.5), A /= 4, * Opacity
            // (`NPC.cs:93488-93493`).
            NpcKind::PirateGhost => [
                127.0 / 255.0 * fade,
                fade,
                fade,
                63.0 / 255.0 * fade,
            ],
            // Cultist Boss Clone (440): grey 180 (210 in expert) * fade
            // (`NPC.cs:93506-93514`).
            NpcKind::CultistBossClone => {
                let b0 = if empress_ctx.as_ref().map_or(false, |e| e.expert) {
                    210.0
                } else {
                    180.0
                };
                let b = (b0 * fade) as u8 as f32 / 255.0;
                [b, b, b, b]
            }
            // Solar Flare (516): `NPC.cs:93521-93524` returns
            // `new Color(alpha, alpha, alpha, alpha)` — the raw `NPC.alpha`
            // byte in every channel, NOT the light colour and NOT the generic
            // `(255-alpha)/255` fade. 516's `alpha` ramps UP +40 to 220
            // (`NPC.cs:21382-21385`), so the body fades IN to a faint grey;
            // applying `fade` here would dim it in the opposite direction.
            NpcKind::SolarFlare => {
                let a = n.alpha as f32 / 255.0;
                [a, a, a, a]
            }
            // Burning Sphere (25) / Lava Slime (59) / Hellbat (60) /
            // Dungeon Spirit (288): the literal additive (200, 200, 200, 0)
            // (`NPC.cs:94837-94840`, `:94891-94894`) — no light, no fade.
            NpcKind::BurningSphere
            | NpcKind::LavaSlime
            | NpcKind::Hellbat
            | NpcKind::DungeonSpirit => [
                200.0 / 255.0,
                200.0 / 255.0,
                200.0 / 255.0,
                0.0,
            ],
            // Solar Goop (519) + Martian Saucer Core (395): Lerp(c, White,
            // 0.4), no fade (`NPC.cs:94819-94823`).
            NpcKind::MartianSaucerCore | NpcKind::SolarGoop => [
                c[0] + (1.0 - c[0]) * 0.4,
                c[1] + (1.0 - c[1]) * 0.4,
                c[2] + (1.0 - c[2]) * 0.4,
                1.0,
            ],
            // Ancient Light (522) / Ancient Doom (523): white * fade
            // (`NPC.cs:93525-93532`).
            NpcKind::AncientLight | NpcKind::AncientDoom => [fade, fade, fade, fade],
            // Queen Slime minions (658/659/660): Lerp(c, White, 0.4) * Opacity
            // (`NPC.cs:93484-93487`).
            NpcKind::QueenSlimeMinionBlue
            | NpcKind::QueenSlimeMinionPink
            | NpcKind::QueenSlimeMinionPurple => [
                (c[0] + (1.0 - c[0]) * 0.4) * fade,
                (c[1] + (1.0 - c[1]) * 0.4) * fade,
                (c[2] + (1.0 - c[2]) * 0.4) * fade,
                fade,
            ],
            // Town Slime Yellow (683) / Bound (687): Lerp toward (255,255,100)
            // at the WrappedLerp triangle `0.4 * Remap` ramp, * Opacity, blue
            // floored at the faded `newColor.B` (`NPC.cs:94760-94769`).
            NpcKind::TownSlimeYellow | NpcKind::BoundTownSlimeYellow => {
                let amt = town_slime_yellow_amt(anim_time);
                let bb = ((c[2] + (100.0 / 255.0 - c[2]) * amt) * fade) as u8 as f32 / 255.0;
                let bmin = (((c[2] * 255.0) as u8) as f32 * fade) as u8 as f32 / 255.0;
                [
                    (c[0] + (1.0 - c[0]) * amt) * fade,
                    (c[1] + (1.0 - c[1]) * amt) * fade,
                    bb.max(bmin),
                    fade,
                ]
            }
            // Sand Shark family (542-545): the faded byte sum >= 60 doubles
            // all three channels and clamps (`NPC.cs:93453-93470`).
            NpcKind::SandShark
            | NpcKind::SandsharkCorrupt
            | NpcKind::SandsharkCrimson
            | NpcKind::SandsharkHallow => {
                let br = (((c[0] * 255.0) as u8) as f32 * fade) as i32;
                let bg = (((c[1] * 255.0) as u8) as f32 * fade) as i32;
                let bb = (((c[2] * 255.0) as u8) as f32 * fade) as i32;
                if br + bg + bb >= 60 {
                    [
                        (br * 2).min(255) as f32 / 255.0,
                        (bg * 2).min(255) as f32 / 255.0,
                        (bb * 2).min(255) as f32 / 255.0,
                        fade,
                    ]
                } else {
                    base
                }
            }
            // `NPC.cs:93613-93624`: every type 254-261 gets B=255 with
            // R>=100 / G>=150 (the Fungi Bulbs are only two of the eight;
            // the port had the other six kinds draw the plain light tint).
            _ if (254..=261).contains(&n.kind.cs_id()) => {
                let r = (((c[0] * 255.0) as u8 as f32) * fade) as u8 as f32;
                let g = (((c[1] * 255.0) as u8 as f32) * fade) as u8 as f32;
                [
                    r.max(100.0) / 255.0,
                    g.max(150.0) / 255.0,
                    1.0,
                    fade,
                ]
            }
            // Truffle Worm (374) / Digger (375) / Spore Bat (634) / Spore
            // Skeleton (635): B=255, R>=100, G>=150 on the faded channels
            // (`NPC.cs:93625-93636`).
            NpcKind::TruffleWorm
            | NpcKind::TruffleWormDigger
            | NpcKind::SporeBat
            | NpcKind::SporeSkeleton => {
                let r = (((c[0] * 255.0) as u8 as f32) * fade) as u8 as f32;
                let g = (((c[1] * 255.0) as u8 as f32) * fade) as u8 as f32;
                [
                    r.max(100.0) / 255.0,
                    g.max(150.0) / 255.0,
                    1.0,
                    fade,
                ]
            }
            // Blue/Pink/Green Jellyfish (63/64/103) + Pixie (75): raw RGB
            // * 1.5 clamped 255, A = fade (`NPC.cs:93645-93660`).
            NpcKind::BlueJellyfish
            | NpcKind::PinkJellyfish
            | NpcKind::GreenJellyfish
            | NpcKind::Pixie => [
                ((c[0] * 255.0) as u8 as f32 * 1.5).min(255.0) / 255.0,
                ((c[1] * 255.0) as u8 as f32 * 1.5).min(255.0) / 255.0,
                ((c[2] * 255.0) as u8 as f32 * 1.5).min(255.0) / 255.0,
                fade,
            ],
            // Frozen Ice Slime (147) / Spiked Ice Slime (184): grey
            // (200,200,200,100) when `ai[1]` is 1103 or 593
            // (`NPC.cs:93437-93444`); else the plain light tint.
            NpcKind::IceSlime | NpcKind::SpikedIceSlime
                if n.ai[1] == 1103.0 || n.ai[1] == 593.0 =>
            {
                [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 100.0 / 255.0]
            }
            // F2 — Cursed Hammer (83) / Enchanted Sword (84) / Crimson Axe
            // (179) share one self-lit `Color.White` body arm
            // (`Main.cs:24613-24616`): White is passed directly, so no light
            // and no fade.
            NpcKind::CursedHammer | NpcKind::EnchantedSword | NpcKind::CrimsonAxe => {
                [1.0, 1.0, 1.0, 1.0]
            }
            // `NPC.cs:94879-94882`: Flocko (352) draws fixed white with
            // A=200 (no light/fade).
            // `NPC.cs:94925-94930`: DD2LanePortal (549) Lerp(newColor, White,
            // 0.4) then `* (newColor.A - alpha)/255` — the light RGB lerped and
            // the whole colour faded by `fade` (c2117 / a16-108/109).
            NpcKind::Flocko | NpcKind::DD2LanePortal => {
                npc_get_alpha_f461(n.kind, c, fade)
            }
            // Queen Slime (657): `Main.cs:24111` builds `color19 =
            // Lerp(White, npcColor, 0.5)` and draws the body with
            // `GetAlpha(color19)` (`:24204`); `NPC.GetAlpha` has no 657 arm,
            // so the default `(255-alpha)/255` fade rides it.
            NpcKind::QueenSlimeBoss => {
                let c19 = queen_slime_color19(c);
                [c19[0] * fade, c19[1] * fade, c19[2] * fade, fade]
            }
            _ => base,
        };
        // `NPC.cs:94951-94957`: the `GetAlpha` tail multiplies all four
        // channels by `(1 - shimmerTransparency)` when
        // `CurrentlyShimmerTransparent()` (`shimmerTransparency > 0`,
        // `:92253-92264`). Types that early-return before the tail
        // (`:94700-94930`) and draws that bypass `GetAlpha` are exempt.
        let shimmer_fade = (1.0 - n.shimmer_transparency).max(0.0);
        let shimmer_exempt = if n.kind == NpcKind::Slime {
            slime_returns_own_color(n, empress_ctx.map_or(false, |e| e.good_world))
        } else if matches!(n.kind, NpcKind::IceSlime | NpcKind::SpikedIceSlime) {
            n.ai[1] == 1103.0 || n.ai[1] == 593.0
        } else {
            matches!(
                n.kind,
                NpcKind::StardustWormHead
                    | NpcKind::EnchantedNightcrawler
                    | NpcKind::CultistDragonHead
                    | NpcKind::CultistDragonBody1
                    | NpcKind::CultistDragonBody2
                    | NpcKind::CultistDragonBody3
                    | NpcKind::CultistDragonBody4
                    | NpcKind::CultistDragonTail
                    | NpcKind::AncientCultistSquidhead
                    | NpcKind::FairyCritterPink
                    | NpcKind::FairyCritterGreen
                    | NpcKind::FairyCritterBlue
                    | NpcKind::GiantCursedSkull
                    | NpcKind::WaterBoltMimic
                    | NpcKind::ChaosBall
                    | NpcKind::ChaosBallTim
                    | NpcKind::GlowingSnail
                    | NpcKind::MagmaSnail
                    | NpcKind::PirateGhost
                    | NpcKind::CultistBossClone
                    | NpcKind::SolarFlare
                    | NpcKind::SolarGoop
                    | NpcKind::MartianSaucerCore
                    | NpcKind::AncientLight
                    | NpcKind::AncientDoom
                    | NpcKind::QueenSlimeMinionBlue
                    | NpcKind::QueenSlimeMinionPink
                    | NpcKind::QueenSlimeMinionPurple
                    | NpcKind::TownSlimeYellow
                    | NpcKind::BoundTownSlimeYellow
                    // 681 early-returns `Lerp(newColor, White, 0.4) * Opacity`
                    // (`:94756-94759`); 676 (ShimmerSlime) reaches the tail.
                    | NpcKind::TownSlimeRainbow
                    | NpcKind::CursedHammer
                    | NpcKind::EnchantedSword
                    | NpcKind::CrimsonAxe
                    | NpcKind::Flocko
                    | NpcKind::DD2LanePortal
            )
        };
        let base = if shimmer_exempt || n.shimmer_transparency <= 0.0 {
            base
        } else {
            [
                base[0] * shimmer_fade,
                base[1] * shimmer_fade,
                base[2] * shimmer_fade,
                base[3] * shimmer_fade,
            ]
        };
        // c2117 (a16-074): the C# `NPC.GetAlpha` (`NPC.cs:94689-94967`) and
        // `GetNPCColorTintedByBuffs` (`:92282-92401`, called at `Main.cs:23379`)
        // have no hurt/justHit term, and `Main.DrawNPCDirect` never reads
        // `justHit`/`hurtCooldown`: the port's `hurt_cd` is the 0.18 s
        // strike/immunity lockout, not a draw input, so no white-flash tint is
        // applied here.
        let tint = base;
        // W4-d70: `Main.GetMoonLordColoring` (`Main.cs:26919-26928`) — the
        // Moon Lord family (396/397/398/400) draws with `Color.Lerp(White,
        // (183, 255, 255), LatestFilterStrength)` instead of the light colour
        // (`Main.cs:25282/25341/25437/25526` pass it as the draw colour).
        // The call sites hand it straight to `Draw`, bypassing `GetAlpha`, so
        // neither the alpha fade nor the shimmer factor rides it.
        let tint = if matches!(
            n.kind,
            NpcKind::MoonLordHead
                | NpcKind::MoonLordHand
                | NpcKind::MoonLordCore
                | NpcKind::MoonLordFreeEye
        ) {
            let ml = tr_core::scene::moon_lord_coloring(latest_filter_strength);
            [
                ml[0] as f32 / 255.0,
                ml[1] as f32 / 255.0,
                ml[2] as f32 / 255.0,
                1.0,
            ]
        } else if matches!(n.kind, NpcKind::DD2WitherBeast | NpcKind::DD2WitherBeastT3)
            && n.local_ai[3] < 60.0
        {
            // `Main.cs:23695-23703` — while the Wither Beast (568/569)
            // materialises (`localAI[3] < 60`), `color11 = Lerp(Transparent,
            // npcColor, t²)` before `GetAlpha` (`NPC.cs:94695-94699`); the
            // GetAlpha tail shimmer factor (`:94951-94957`) still applies.
            let t = (n.local_ai[3] / 60.0).max(0.0);
            let k = t * t;
            let sh = if n.shimmer_transparency > 0.0 {
                shimmer_fade
            } else {
                1.0
            };
            [
                c[0] * k * fade * sh,
                c[1] * k * fade * sh,
                c[2] * k * fade * sh,
                (k - n.alpha as f32 / 255.0).max(0.0) * sh,
            ]
        } else {
            tint
        };
        // The Deerclops' sheet is a 5x5 grid, not a column: the cell
        // index in `npc.frame` decodes as column `cell / 5`, row
        // `cell % 5`, and the C#'s `spriteEffects ^ FlipHorizontally`
        // `Main.DrawNPC` flips on `spriteDirection == 1` for EVERY NPC
        // (`Main.cs:23124-23128`) — BUG-07: the whitelist read `facing` for
        // the kinds whose `spriteDirection` the AI machines do maintain (the
        // walker's lockstep write in `npc_ai.rs`), which flipped them
        // against the sheet whenever the body turned without moving. The
        // whitelist is gone: one flip source, the vanilla one.
        let flip_dir = n.sprite_dir;
        let uv = if n.kind == NpcKind::Deerclops {
            flip_uv(deerclops_frame_uv(tex, n.frame()), flip_dir < 0)
        } else if n.kind == NpcKind::QueenSlimeBoss {
            // F462 c2118 (a16-017) — `Main.cs:24204`'s
            // `spriteEffects ^ SpriteEffects.FlipHorizontally` cancels the
            // generic `:23566-23570` flip, so the body flips whenever
            // `spriteDirection != 1` (the Betsy/Ogre XOR shape).
            flip_uv(
                queen_slime_frame_uv(tex, n.frame()),
                queen_slime_body_flip(flip_dir),
            )
        } else if n.kind == NpcKind::PalworldFoxsparksDistressed {
            flip_uv(foxparks_frame_uv(tex, n.frame()), flip_dir > 0)
        } else if n.kind == NpcKind::MoonLordHead {
            flip_uv(moon_lord_head_uv(tex, n.frame()), flip_dir > 0)
        } else if n.kind == NpcKind::WindyBalloon {
            // `Main.cs:24347` - `Frame(8, 1, frame.Y)`: the raw ai[2]
            // colour picks the COLUMN on the 8-wide single-row strip
            // (the frame index the FindFrame case wrote).
            flip_uv(balloon_frame_uv(tex, n.frame()), flip_dir > 0)
        } else if matches!(n.kind, NpcKind::DD2DarkMage | NpcKind::DD2DarkMageT3) {
            // fix15 H36 — the dedicated `Frame(5, 9, frame/9, frame%9)`
            // grid (`Main.cs:24374-24378`) + the arm's `spriteEffects ^
            // FlipHorizontally` (`:24418`, cancelling the generic flip when
            // `spriteDirection == 1`).
            flip_uv(dark_mage_frame_uv(tex, n.frame()), flip_dir != 1)
        } else if n.kind == NpcKind::DD2Betsy {
            // `Main.cs:23537`'s `spriteEffects ^ FlipHorizontally` cancels
            // the generic `:23124-23128` flip, so the body faces the other
            // way whenever `spriteDirection != 1`.
            flip_uv(npc_frame_uv(tex, frame_h, n.frame()), flip_dir <= 0)
        } else if matches!(n.kind, NpcKind::DD2OgreT2 | NpcKind::DD2OgreT3) {
            // B08: the Ogre's own block (`Main.cs:24267-24311`) samples the
            // raw cell on the 5x10 grid; its draw XORs the generic flip
            // (`:24311`), so `spriteDirection == 1` draws unflipped.
            flip_uv(ogre_frame_uv(tex, n.frame()), flip_dir != 1)
        } else if matches!(
            n.kind,
            NpcKind::DD2DrakinT2
                | NpcKind::DD2DrakinT3
                | NpcKind::DD2WitherBeast
                | NpcKind::DD2WitherBeastT3
        ) {
            // `Main.cs:23679-23687`: the Drakins (570/571) and Wither Beasts
            // (568/569) `spriteEffects ^= FlipHorizontally` on top of the
            // base flip, so `spriteDirection == 1` draws unflipped (the
            // Betsy/Ogre XOR shape).
            flip_uv(npc_frame_uv(tex, frame_h, n.frame()), flip_dir <= 0)
        } else if n.kind == NpcKind::Shimmerfly {
            // `NPC.cs:73662-73665` — `if (++frame.Y >= 5) frame.Y = 0;`
            // shifts the source rect by `frame_y_px` PIXELS (1..4) inside
            // row 0; the UV v-window is offset by that many pixels.
            let base = npc_frame_uv(tex, frame_h, n.frame());
            let dv = if frame_h > 0.0 {
                (base[3] - base[1]) / frame_h * n.frame_y_px as f32
            } else {
                0.0
            };
            flip_uv(
                [base[0], base[1] + dv, base[2], base[3] + dv],
                flip_dir > 0,
            )
        } else {
            flip_uv(npc_frame_uv(tex, frame_h, n.frame()), flip_dir > 0)
        };
        // `Main.cs:25234-25237`: types 182/289 trim 2 px off the frame's
        // height (the drawn sprite is 2*scale shorter); `:25285` trims one
        // px for the 356 Butterfly. The frame's top-left is kept, so the
        // source rect loses its bottom rows.
        let trim_px = match n.kind {
            NpcKind::FloatyGross | NpcKind::GiantCursedSkull => 2.0,
            NpcKind::Butterfly => 1.0,
            _ => 0.0,
        };
        let (size, uv) = if trim_px > 0.0 && frame_h > 0.0 {
            let dv = (uv[3] - uv[1]) / frame_h;
            (
                [size[0], size[1] - trim_px * scale],
                [uv[0], uv[1], uv[2], uv[3] - trim_px * dv],
            )
        } else {
            (size, uv)
        };
        // `Main.cs:24456-24577` (`else if (type == 548)`): the Eternia Crystal
        // is a dedicated draw (Bottom anchor, 4+4 pulsing halos, ai[1]==2
        // flash, alpha<255 glow/rune) — it replaces the generic body path.
        if n.kind == NpcKind::DD2EterniaCrystal {
            quads += draw_eternia_crystal(
                r, n, assets, tex, tint, anim_time, camera, zoom, screen,
            );
            continue;
        }
        // fix12-boss-draw — the C# `DrawNPCDirect` extras drawn AHEAD of the
        // body quad. The Skeletron Prime limbs' two arm bones
        // (`Main.cs:23219-23261`, the `aiStyle 33..36` block; `BoneArm2` at
        // `:23247`): each limb
        // carries `Arm_Bone_2` links from its centre toward the head, so
        // the hand sprites no longer float free.
        if matches!(
            n.kind,
            NpcKind::PrimeCannon
                | NpcKind::PrimeSaw
                | NpcKind::PrimeVice
                | NpcKind::PrimeLaser
        ) {
            if let Some(arm) = assets.prime_arm.as_ref() {
                // `Main.npc[(int)ai[1]]` is the head. The sim's limb spawn
                // has not written that slot yet (its write-through rides
                // the `World` statics), so fall back to the live head.
                let head_npc = if n.ai[1] >= 0.0 {
                    npcs.get(n.ai[1] as usize)
                        .filter(|c| c.kind == NpcKind::SkeletronPrime && c.hp > 0)
                } else {
                    None
                }
                .or_else(|| {
                    npcs.iter()
                        .find(|c| c.kind == NpcKind::SkeletronPrime && c.hp > 0)
                });
                let head = head_npc.map(|c| {
                    let (cw, ch) = c.size();
                    // `position + (float)(width / 2)` — INTEGER halves
                    // (`:22791-22792`).
                    (
                        c.x + (cw as i32 / 2) as f32,
                        c.y + (ch as i32 / 2) as f32,
                    )
                });
                for (bx, by, rot) in prime_limb_bones(n, head) {
                    let atx = (bx / TILE_PX) as i32;
                    let aty = (by / TILE_PX) as i32;
                    let ac = style.shade(light.get(atx, aty), atx, aty, anim_time);
                    let (hw, hh) = (arm.w * 0.5, arm.h * 0.5);
                    let (s, co) = rot.sin_cos();
                    let top_left = [bx - hw * co + hh * s, by - hw * s - hh * co];
                    r.push_sprite_rot(
                        snap_to_screen(top_left, camera, zoom, screen),
                        [arm.w, arm.h],
                        arm.uv,
                        [ac[0], ac[1], ac[2], 1.0],
                        rot,
                    );
                    quads += 1;
                }
            }
        }
        // F459 c2082 (a16-013) — `DrawNPCDirect`'s `type == 36` Skeletron
        // hand chain (`Main.cs:23129-23177`), drawn AHEAD of the body quad
        // like the Prime limbs' arm bones above: two BoneArm/BoneArm3 quads
        // from `(position.X + width*0.5 - 5*ai[0], position.Y + 20)` toward
        // the head's centre (integer halves), 92/60-px hops, `atan2 - 1.57`
        // rotation, lit by the tile at each anchor (`:23156`).
        if n.kind == NpcKind::SkeletronHand {
            let head = skeletron_hand_head(npcs, n);
            if let Some((_bone, buv, bsize, legs)) = skeletron_hand_chain(
                n,
                assets.skeletron_arm.as_ref(),
                assets.skeletron_arm3.as_ref(),
                Some(head),
            ) {
                let (hw, hh) = (bsize[0] * 0.5, bsize[1] * 0.5);
                for (pos, rot) in legs {
                    let atx = (pos.x / TILE_PX) as i32;
                    let aty = (pos.y / TILE_PX) as i32;
                    let ac = style.shade(light.get(atx, aty), atx, aty, anim_time);
                    let (s, co) = rot.sin_cos();
                    let top_left = [
                        pos.x - hw * co + hh * s,
                        pos.y - hw * s - hh * co,
                    ];
                    r.push_sprite_rot(
                        snap_to_screen(top_left, camera, zoom, screen),
                        bsize,
                        buv,
                        [ac[0], ac[1], ac[2], 1.0],
                        rot,
                    );
                    quads += 1;
                }
            }
        }
        // I7-10 — the King Slime's trapped ninja (`Main.cs:23380-23400`),
        // drawn AHEAD of the body so the slime covers it. `Main.cs:23399`
        // draws the sheet with the raw `npcColor` (no `GetAlpha`, no fade).
        if n.kind == NpcKind::KingSlime {
            if let Some(t) = assets.ninja.as_ref() {
                let q = king_slime_ninja_quad(n, t);
                push_centered(
                    r,
                    q.pos,
                    q.size,
                    q.origin,
                    flip_uv(q.uv, q.flip),
                    [c[0], c[1], c[2], 1.0],
                    q.rot,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // I7-11 — the Queen Slime's wings at ≤50 % life
        // (`Main.cs:24112-24115`, `:24114` — the body is `:24204`), also ahead
        // of the body; drawn
        // with the raw `color19` (`Lerp(White, npcColor, 0.5)`, `:24111`).
        if n.kind == NpcKind::QueenSlimeBoss && n.hp <= n.max_hp / 2 {
            if let Some(t) = assets.queen_slime_wings.as_ref() {
                for q in queen_slime_wing_quads(n, t) {
                    push_centered(
                        r,
                        q.pos,
                        q.size,
                        q.origin,
                        flip_uv(q.uv, q.flip),
                        queen_slime_color19(c),
                        q.rot,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
            }
        }
        // I7-12 — the Moon Lord arm chains, carried eyes and head face
        // (`Main.cs:25267-25412`, `:25422-25453`), ahead of the body.
        for q in ml_extra_quads(
            n,
            npcs,
            assets.ml_core_arm.as_ref(),
            assets.ml_hand_arm.as_ref(),
            assets.ml_head_face.as_ref(),
            assets.ml_eye.as_ref(),
            assets.ml_connector26.as_ref(),
        ) {
            push_centered(
                r,
                q.pos,
                q.size,
                q.origin,
                flip_uv(q.uv, q.flip),
                tint,
                q.rot,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        // fix12-boss-draw (#40) — the Plantera hook (263, `Chain26`) and
        // tentacle (264, `Chain27`) links from the minion's centre to the
        // body (`Main.cs:22805-22831` / `:22833-22865`), also ahead of the body quad.
        if matches!(
            n.kind,
            NpcKind::PlanterasHook | NpcKind::PlanterasTentacle
        ) {
            let chain = if n.kind == NpcKind::PlanterasHook {
                assets.plantera_chain.as_ref()
            } else {
                assets.plantera_tentacle_chain.as_ref()
            };
            if let Some(chain) = chain {
                // `Main.cs:22805` / `:22833` — the stable
                // body link the AI lane stamps at spawn (`carrier_uid`,
                // the `Npc::uid` of the Plantera). Fall back to the
                // single live body when a debug spawn never allocated a
                // uid (the TR_NPC fixture), and skip when no live
                // Plantera exists (the C# `NPC.plantBoss < 0`).
                let body = if n.carrier_uid != 0 {
                    npcs.iter().find(|c| {
                        c.uid != 0
                            && c.uid == n.carrier_uid
                            && c.hp > 0
                            && c.kind == NpcKind::Plantera
                    })
                } else {
                    None
                }
                .or_else(|| {
                    npcs.iter()
                        .find(|c| c.kind == NpcKind::Plantera && c.hp > 0)
                });
                if let Some(body) = body {
                    // The C# start is the minion's `Entity.Center`
                    // (`:22385`/`:22418`); the end is the body's CENTRE for
                    // the fixed rotation and the first step, and the
                    // `Center + netOffset` only for the post-step re-aim
                    // (`Main.cs:22808-22810` vs `:22827-22828`).
                    let from = n.center();
                    let (bcx, bcy) = body.center();
                    let to = (bcx, bcy);
                    let off = (body.net_offset.x, body.net_offset.y);
                    for (lx, ly, rot, h) in plantera_chain_links(from, to, off) {
                        // Zero-length overlap: C# divides 0/0 into a NaN
                        // quad (rasterises nothing); skip it identically.
                        if !lx.is_finite() || !ly.is_finite() {
                            continue;
                        }
                        let atx = (lx / TILE_PX) as i32;
                        let aty = (ly / TILE_PX) as i32;
                        let ac = style.shade(light.get(atx, aty), atx, aty, anim_time);
                        // `Rectangle(0, 0, W, num9)` — the top `h` px of
                        // the link strip; the XNA origin is the FULL
                        // texture centre (`:22408`/`:22441`).
                        let dv = (chain.uv[3] - chain.uv[1]) * (h / chain.h);
                        let luv =
                            [chain.uv[0], chain.uv[1], chain.uv[2], chain.uv[1] + dv];
                        let (s, co) = rot.sin_cos();
                        let pivot = [chain.w * 0.5, chain.h * 0.5];
                        let top_left = [
                            lx - (pivot[0] * co - pivot[1] * s),
                            ly - (pivot[0] * s + pivot[1] * co),
                        ];
                        r.push_sprite_rot(
                            snap_to_screen(top_left, camera, zoom, screen),
                            [chain.w, h],
                            luv,
                            [ac[0], ac[1], ac[2], 1.0],
                            rot,
                        );
                        quads += 1;
                    }
                }
            }
        }
        // F534 c2119 (a16-110) — the PumpkingBlade chain (`Main.cs:23093-23128`,
        // `type == 328`) is UNCONDITIONAL on the NPC's own rotation: the C#
        // runs the two-link PumpkingArm loop just before the body draw, not
        // behind a `rotation != 0` gate (the old `n.rotation != 0.0 &&
        // npc_rotation_allowed` wrapper suppressed the whole chain whenever
        // the blade stood still).
        // W4-c6 style-59 wiring — the blade's two-link PumpkingArm chain
        // (`Main.cs:23093-23128`, drawn AHEAD of the generic body quad).
        // Each link is the FULL sheet, centred on its point, rotated
        // atan2 − 1.57f, tinted by the light AT THE LINK (not the body).
        // `carrier` resolves through `ai[1]`'s slot (the pre-pass's
        // write-through); the -1 sentinel reads the (0,0) empty-slot
        // centre — the C#'s inactive-NPC slot read (no active gate on
        // `Main.npc[(int)ai[1]]`).
        if n.kind == NpcKind::PumpkingBlade {
            if let Some(arm) = assets.pumpking_arm.as_ref() {
                let carrier = if n.ai[1] >= 0.0 {
                    npcs.get(n.ai[1] as usize).map(|c| {
                        let (cw, ch) = c.size();
                        // `position.X + (float)(width / 2)` — the C#'s
                        // INTEGER division inside the cast (`Main.cs:23098`).
                        (c.x + (cw as i32 / 2) as f32, c.y + (ch as i32 / 2) as f32)
                    })
                } else {
                    None
                };
                for (lx, ly, rot) in pumpking_blade_chain(n, carrier) {
                    let atx = (lx / TILE_PX) as i32;
                    let aty = (ly / TILE_PX) as i32;
                    let ac = style.shade(light.get(atx, aty), atx, aty, anim_time);
                    let center = snap_to_screen([lx, ly], camera, zoom, screen);
                    let (hw, hh) = (arm.w * 0.5, arm.h * 0.5);
                    let (s, co) = rot.sin_cos();
                    let top_left =
                        [center[0] - hw * co + hh * s, center[1] - hw * s - hh * co];
                    r.push_sprite_rot(
                        top_left,
                        [arm.w, arm.h],
                        arm.uv,
                        [ac[0], ac[1], ac[2], 1.0],
                        rot,
                    );
                    quads += 1;
                }
            }
        }
        // J3-2: `Main.cs:25512` draws EVERY NPC with
        // `rotation = rCurrentNPC.rotation` (origin `halfSize`); the C#
        // has no per-kind gate. The body's old second whitelist diverged
        // from `npc_rotation_allowed` by ~50 kinds each way and left
        // CursedSkull/GiantCursedSkull/BloodSquid/Pumpking/IceQueen/
        // Flocko/ElfCopter upright. The body rotates on the vanilla
        // condition alone; `npc_rotation_allowed` remains only the
        // rotation-census predicate pinned by the W4-d38/W4-d42 tests.
        // R-27: the Moon Lord's Extra torso halves / core plate / hand base
        // draw BEFORE the core/hand body (`Main.cs:25326-25329`,
        // `:25379-25385`), so the body frame covers them.
        for (t, top_left, size, mirror) in
            ml_extra_parts(n, assets.ml_torso, assets.ml_core_plate, assets.ml_hand_base)
        {
            let euv = flip_uv(t.uv, mirror);
            r.push_sprite(
                snap_to_screen(top_left, camera, zoom, screen),
                size,
                euv,
                tint,
            );
            quads += 1;
        }
        // The Moon Lord hand's death ring (`Main.cs:25372-25378`): in the
        // `ai[0] == -2` state the hand draws `Extra[26]`'s 4-row strip at
        // `ai[1] / 8` (origin `vector38 - (4, 4)` = the base pivot minus
        // 4 px) instead of the base plate.
        if n.kind == NpcKind::MoonLordHand && n.ai[0] == -2.0 {
            if let Some(ring) = assets.ml_connector26.as_ref() {
                let row = (n.ai[1] / 8.0).max(0.0) as u32;
                let rh = ring.h / 4.0;
                let base_w = assets.ml_hand_base.as_ref().map_or(ring.w, |t| t.w);
                let ox = if n.ai[2] != 0.0 {
                    base_w - 26.0
                } else {
                    26.0
                };
                let (cx, cy) = n.center();
                push_centered(
                    r,
                    [cx, cy],
                    [ring.w, rh],
                    [ox - 4.0, 38.0],
                    flip_uv(strip_row_uv(ring, 4, row), flip_dir > 0),
                    tint,
                    0.0,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // The hand's carried eye rides AFTER the base plate and BEFORE the
        // body (`Main.cs:25381-25385`): the plate must not cover it (F11/B7).
        if let Some(q) = ml_hand_eye_quad(n, assets.ml_eye.as_ref()) {
            push_centered(
                r,
                q.pos,
                q.size,
                q.origin,
                flip_uv(q.uv, q.flip),
                tint,
                q.rot,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        // F462 c2124 (a16-111) — `Main.cs:23085-23091` draws the Pumpking's
        // five-row cloak strip AHEAD of the body quad: anchor
        // `Center + (0, 80)`, source row `(int)localAI[1]`, origin
        // `(W/2, H/10)` (the strip row's centre), rotation 0, scale 1, and
        // the colour `Lighting.GetColor` sampled at the ANCHOR tile (not the
        // body's light/GetAlpha chain).
        if n.kind == NpcKind::Pumpking {
            if let Some(cloak) = assets.pumpking_cloak.as_ref() {
                let rows = 5u32;
                let row = (n.local_ai[1].max(0.0) as u32).min(rows - 1);
                let (anchor, (atx, aty)) = pumpking_cloak_anchor(n);
                let ac = style.shade(light.get(atx, aty), atx, aty, anim_time);
                push_centered(
                    r,
                    anchor,
                    [cloak.w, cloak.h / 5.0],
                    [cloak.w * 0.5, cloak.h / 10.0],
                    strip_row_uv(cloak, rows, row),
                    [ac[0], ac[1], ac[2], 1.0],
                    0.0,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // F533 c2111 (a16-100) — `Main.cs:23262-23295`: the Librarian
        // Skeleton's (693) `Extra[289]` book-circle ring, drawn AHEAD of the
        // body at the hitbox `Top` (top-centre) with origin
        // `sheet.Size() * 0.5`, rotation `localAI[0] * 0.016 * localAI[3]`
        // and the localAI[0] spawn/despawn scale+fade ramp.
        if n.kind == NpcKind::LibrarianSkeleton {
            if let Some(ring) = assets.extra_289.as_ref() {
                let (sc, rot, col) = librarian_skeleton_ring(n);
                push_centered(
                    r,
                    [n.x + w * 0.5, n.y],
                    [ring.w * sc, ring.h * sc],
                    [ring.w * sc * 0.5, ring.h * sc * 0.5],
                    ring.uv,
                    col,
                    rot,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // F533 c2112 (a16-202) — `Main.cs:25830-25846` (`case 662`,
        // PirateGhost): the 8-copy velocity trail (`num222` 0.9 -> 0.025,
        // `position - velocity * 10 * num222`, colour `color30 * (1 -
        // num222)`) and the 4-copy glow ring (`UnitX * num221` rotated by
        // `i * pi/2`), drawn AHEAD of the body.
        if n.kind == NpcKind::PirateGhost {
            let (num221, color30) = pirate_ghost_glow(anim_time);
            let mut num222 = 0.9f32;
            while num222 >= 0.0 {
                let p = [
                    pos[0] - n.vx * 10.0 * num222,
                    pos[1] - n.vy * 10.0 * num222,
                ];
                let k = 1.0 - num222;
                // XNA `color30 * (1f - num222)` truncates each Color byte.
                let qb = |v: f32| ((v * 255.0).round() as u8 as f32 * k) as u8 as f32 / 255.0;
                let col = [
                    qb(color30[0]),
                    qb(color30[1]),
                    qb(color30[2]),
                    qb(color30[3]),
                ];
                push_npc_copy_tl(r, p, size, uv, col, n.rotation, camera, zoom, screen);
                quads += 1;
                num222 -= 0.125;
            }
            for j in 0..4u32 {
                let a = j as f32 * std::f32::consts::FRAC_PI_2;
                let (s, c2) = a.sin_cos();
                let p = [pos[0] + num221 * c2, pos[1] + num221 * s];
                push_npc_copy_tl(r, p, size, uv, color30, n.rotation, camera, zoom, screen);
                quads += 1;
            }
        }
        // F533 c2111 (a16-102) — `Main.cs:24313-24341` (`else if (type ==
        // 696)`): the PalworldFoxsparksDistressed is NOT a generic-anchor
        // draw: anchor `Bottom`, origin `(fw/2, fh - 4)`, then the two ghost
        // copies of the `+18`-row rect and the distress emote bubble.
        if n.kind == NpcKind::PalworldFoxsparksDistressed {
            let origin = [size[0] * 0.5, size[1] - 4.0 * scale];
            let base_anchor = [n.x + w * 0.5, n.y + h];
            let ghost_uv = flip_uv(foxparks_ghost_uv(tex, n.frame()), flip_dir > 0);
            let ghost_tint = [fade, fade, fade, 127.0 / 255.0 * fade];
            let offs = foxparks_ghost_offsets(anim_time);
            let copies = [
                ([0.0f32, 0.0f32], uv, tint),
                (offs[0], ghost_uv, ghost_tint),
                (offs[1], ghost_uv, ghost_tint),
            ];
            for (off, cuv, ctint) in copies {
                let a = [base_anchor[0] + off[0], base_anchor[1] + off[1]];
                if n.rotation != 0.0 {
                    let pivot = snap_to_screen(a, camera, zoom, screen);
                    let (s, co) = n.rotation.sin_cos();
                    let tl = [
                        pivot[0] - (origin[0] * co - origin[1] * s),
                        pivot[1] - (origin[0] * s + origin[1] * co),
                    ];
                    r.push_sprite_rot(tl, size, cuv, ctint, n.rotation);
                } else {
                    let tl = [a[0] - origin[0], a[1] - origin[1]];
                    r.push_sprite(snap_to_screen(tl, camera, zoom, screen), size, cuv, ctint);
                }
                quads += 1;
            }
            if n.ai[0] == 2.0 && n.ai[1] < 60.0 {
                if draw_temporary_emote_bubble(r, lookups, n, w, camera, zoom, screen) {
                    quads += 1;
                }
            }
            continue;
        }
        // `Main.cs:23684-23704`, `:23854-23865` — the DD2 Wither Beast
        // (568/569) afterglow ring, drawn AHEAD of the body quad: `num57`
        // copies around Centre at radius `num59 * num58` (4 HotPink copies
        // with A=127 when `localAI[3] >= 60`; 3 additive (127, 0, 255)
        // copies at 8 * (1 - t²) with `amount2 = 1` while `localAI[3] < 60`).
        // The post-body glow mask / materialise circle reads the returned
        // `(num57, num58, color10)`.
        let wb_glow = if matches!(n.kind, NpcKind::DD2WitherBeast | NpcKind::DD2WitherBeastT3)
        {
            let global = anim_time % 3600.0;
            let (num57, num58, num59, color10, amount2): (u32, f32, f32, [f32; 4], f32) =
                if n.local_ai[3] < 60.0 {
                    let t = (n.local_ai[3] / 60.0).max(0.0);
                    (
                        3,
                        1.0 - t * t,
                        8.0,
                        [127.0 / 255.0, 0.0, 1.0, 0.0],
                        1.0,
                    )
                } else {
                    let phase = (global % 1.5) / 1.5 * std::f32::consts::TAU;
                    (
                        4,
                        phase.cos() / 6.0 + 0.75,
                        4.0,
                        [1.0, 105.0 / 255.0, 180.0 / 255.0, 127.0 / 255.0],
                        0.0,
                    )
                };
            let lerp4 = |a: [f32; 4], b: [f32; 4], t: f32| {
                [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                    a[3] + (b[3] - a[3]) * t,
                ]
            };
            let alpha_f = n.alpha as f32 / 255.0;
            // value7 = Lerp(npcColor, color10, amount=0.5); GetAlpha;
            // Lerp(value7, color10, amount2); `*= 1 - num58`.
            let v = lerp4([c[0], c[1], c[2], 1.0], color10, 0.5);
            let v = [
                v[0] * fade,
                v[1] * fade,
                v[2] * fade,
                (v[3] - alpha_f).max(0.0),
            ];
            let v = lerp4(v, color10, amount2);
            let dim = 1.0 - num58;
            let v = [v[0] * dim, v[1] * dim, v[2] * dim, v[3] * dim];
            let base = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
            for k in 0..num57 {
                let ang =
                    k as f32 / num57 as f32 * std::f32::consts::TAU + n.rotation;
                let (s, co) = ang.sin_cos();
                let pivot = [
                    base[0] + co * num59 * num58,
                    base[1] + s * num59 * num58,
                ];
                push_centered(
                    r,
                    pivot,
                    size,
                    [size[0] * 0.5, size[1] * 0.5],
                    uv,
                    v,
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
            Some((num57, num58, color10))
        } else {
            None
        };
        // `Main.cs:25067-25146` (`case 439/440`): the Lunatic Cultist's
        // `Extra[30]` oldPos trail and `ai[0] == 5` ring, drawn before the body.
        if n.kind == NpcKind::AncientCultist {
            if let Some(extra) = assets.extra_30.as_ref() {
                quads += draw_cultist_extra(
                    r,
                    n,
                    extra,
                    c,
                    fade,
                    n.rotation,
                    flip_dir > 0,
                    tex.w,
                    frame_h,
                    camera,
                    zoom,
                    screen,
                );
            }
        }
        // c19906 — `Main.cs:23609-23877` (`case 426/427` in the afterglow
        // block): the VortexHunter (426) / VortexAlien (427) draw the oldPos
        // trail and the 4 pulsing Turquoise halo copies (426 only) AHEAD of
        // the body; the GlowMask[153]/[152] overlays follow after the body.
        if matches!(n.kind, NpcKind::VortexHunter | NpcKind::VortexAlien) {
            let global = anim_time % 3600.0;
            let is_hunter = n.kind == NpcKind::VortexHunter;
            let (num52, num53, num55): (usize, usize, f32) = if is_hunter {
                // 426: num52 = 6, num53 = 2, num55 = num52.
                (6, 2, 6.0)
            } else {
                // 427: num52 = 8, num53 = 2, num55 = num52 * 3.
                (8, 2, 24.0)
            };
            let num57: u32 = if is_hunter { 4 } else { 0 };
            let num59 = 4.0f32;
            let num58: f32 = if is_hunter {
                ((global % 1.2) / 1.2 * std::f32::consts::TAU).cos() / 2.0 + 0.5
            } else {
                0.0
            };
            let turquoise = [64.0 / 255.0, 224.0 / 255.0, 208.0 / 255.0];
            let amount: f32 = if is_hunter { 0.5 } else { 0.0 };
            // `value6 = Lerp(color11 = npcColor, color10 = Turquoise, amount)`
            // then `GetAlpha` (default: rgb * fade, A = 255 - alpha = fade).
            let lerped = [
                c[0] + (turquoise[0] - c[0]) * amount,
                c[1] + (turquoise[1] - c[1]) * amount,
                c[2] + (turquoise[2] - c[2]) * amount,
            ];
            let nudge = npc_anchor_nudge(n);
            let len = n.trail_len.clamp(1, n.old_pos.len());
            let mut i = 1usize;
            while i < num52 && i < len {
                let k = (num52 - i) as f32 / num55;
                let col = [
                    lerped[0] * fade * k,
                    lerped[1] * fade * k,
                    lerped[2] * fade * k,
                    fade * k,
                ];
                let p = [
                    n.old_pos[i].x + w * 0.5 - size[0] * 0.5,
                    n.old_pos[i].y + h * 0.5 - size[1] * 0.5 + nudge + n.gfx_off_y,
                ];
                push_npc_copy_tl(r, p, size, uv, col, n.rotation, camera, zoom, screen);
                quads += 1;
                i += num53;
            }
            if num57 > 0 {
                let (mx, my) = n.center();
                let dim = 1.0 - num58;
                let col = [
                    lerped[0] * fade * dim,
                    lerped[1] * fade * dim,
                    lerped[2] * fade * dim,
                    fade * dim,
                ];
                for k in 0..num57 {
                    let ang =
                        k as f32 / num57 as f32 * std::f32::consts::TAU + n.rotation;
                    let (s, co) = ang.sin_cos();
                    let p = [
                        mx + co * num59 * num58 - size[0] * 0.5,
                        my + s * num59 * num58 - size[1] * 0.5 + nudge + n.gfx_off_y,
                    ];
                    push_npc_copy_tl(r, p, size, uv, col, n.rotation, camera, zoom, screen);
                    quads += 1;
                }
            }
        }
        // c19924 — `Main.cs:23019-23083` (`else if (rCurrentNPC.aiStyle ==
        // 13)`): the vine-chain pass AHEAD of the body quad. From the NPC
        // centre toward `(ai[0]*16 + 8, ai[1]*16 + 8)` in `num7`-px steps
        // (`28`/`40`; 259/260 `12`/`20`), drawing `Chain5` (56), `Chain14`
        // (175), `Chain24` (259), `Chain25` (260) or `Chain4` (43/101). The
        // rect is `(0, 0, ref_w, num7)` and the origin `(ref_w/2, ref_h/2)`
        // — case 56 keeps `Chain4`'s width/origin (the vanilla quirk).
        // Tint = `Lighting.GetColor` at the segment; 259/260 force B=255,
        // R>=100, G>=150.
        if n.kind.ai_style() == 13 {
            let chain = match n.kind {
                NpcKind::Snatcher => assets.chain5.as_ref().map(|t| {
                    let (rw, rh) = assets
                        .wof_chain4
                        .as_ref()
                        .map_or((t.w, t.h), |c| (c.w, c.h));
                    (t, rw, rh)
                }),
                NpcKind::AngryTrapper => assets.chain14.as_ref().map(|t| (t, t.w, t.h)),
                NpcKind::FungiBulb => assets.chain24.as_ref().map(|t| (t, t.w, t.h)),
                NpcKind::GiantFungiBulb => assets.chain25.as_ref().map(|t| (t, t.w, t.h)),
                _ => assets.wof_chain4.as_ref().map(|t| (t, t.w, t.h)),
            };
            if let Some((t, rw, rh)) = chain {
                let mut px = n.x + w * 0.5;
                let mut py = n.y + h * 0.5;
                let mut vx = n.ai[0] * 16.0 + 8.0 - px;
                let mut vy = n.ai[1] * 16.0 + 8.0 - py;
                let rot = vy.atan2(vx) - 1.57;
                let thin = matches!(n.kind, NpcKind::FungiBulb | NpcKind::GiantFungiBulb);
                let mut flag = true;
                let mut guard = 0u32;
                while flag && guard < 4096 {
                    guard += 1;
                    let (mut num7, num8): (i32, i32) = if thin { (12, 20) } else { (28, 40) };
                    let mut num9 = (vx * vx + vy * vy).sqrt();
                    if num9 < num8 as f32 {
                        num7 = (num9 as i32) - num8 + num7;
                        flag = false;
                    }
                    if num9 <= 0.0 {
                        break;
                    }
                    num9 = num7 as f32 / num9;
                    vx *= num9;
                    vy *= num9;
                    px += vx;
                    py += vy;
                    vx = n.ai[0] * 16.0 + 8.0 - px;
                    vy = n.ai[1] * 16.0 + 8.0 - py;
                    if num7 <= 0 {
                        continue;
                    }
                    let ltx = (px as i32) / 16;
                    let lty = (py / 16.0) as i32;
                    let ac = style.shade(light.get(ltx, lty), ltx, lty, anim_time);
                    let col = if thin {
                        [
                            ((ac[0] * 255.0) as u8).max(100) as f32 / 255.0,
                            ((ac[1] * 255.0) as u8).max(150) as f32 / 255.0,
                            1.0,
                            1.0,
                        ]
                    } else {
                        [ac[0], ac[1], ac[2], 1.0]
                    };
                    let du = (t.uv[2] - t.uv[0]) / t.w.max(1.0);
                    let dv = (t.uv[3] - t.uv[1]) / t.h.max(1.0);
                    let hh = (num7 as f32).min(t.h);
                    let ww = rw.min(t.w);
                    let cuv = [t.uv[0], t.uv[1], t.uv[0] + du * ww, t.uv[1] + dv * hh];
                    push_centered(
                        r,
                        [px, py],
                        [rw, num7 as f32],
                        [rw * 0.5, rh * 0.5],
                        cuv,
                        col,
                        rot,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
            }
        }
        // c19932 — `Main.cs:23423-23426` (`if (type == 69)`): the Antlion's
        // extra `TextureAssets.AntLion` (`Images/AntlionBody`) jaw layer,
        // drawn BEFORE the NPC_69 body at `(position.X + width/2,
        // position.Y + height + 14)`, origin `(W/2, H/2)`, rotation
        // `-rotation * 0.3`, scale 1, tint `npcColor` (no GetAlpha fade).
        if n.kind == NpcKind::Antlion {
            if let Some(t) = assets.antlion.as_ref() {
                let pivot = [n.x + (w as i32 / 2) as f32, n.y + h + 14.0];
                let origin = [(t.w as i32 / 2) as f32, (t.h as i32 / 2) as f32];
                push_centered(
                    r,
                    pivot,
                    [t.w, t.h],
                    origin,
                    t.uv,
                    [c[0], c[1], c[2], 1.0],
                    -n.rotation * 0.3,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // c19928 — `Main.cs:24343-24364` (`else if (type == 594)`): the
        // Windy Balloon's slave tinted balloon-only column-0 double draw
        // (`value26 = Frame(8)`, `nPC.GetAlpha/GetColor`, `:24360-24361`)
        // and the `DrawNPC_SlimeItem` cargo overlay (`:24356-24358`), ahead
        // of the body (`:24363`).
        if n.kind == NpcKind::WindyBalloon {
            if let Some(slave) = balloon_slave(npcs, n) {
                let fw = (tex.w as i32 / 8) as f32;
                let fh = tex.h;
                let scale5 = slave.scale;
                let size5 = [fw * scale5, fh * scale5];
                let origin5 = [fw * 0.5 * scale5, 0.0];
                let pivot = [n.x + w * 0.5, n.y];
                if slave.ai[1] > 0.0 {
                    if let Some(lookups) = lookups {
                        quads += draw_npc_slime_item(
                            r,
                            slave,
                            c,
                            n.rotation,
                            lookups,
                            camera,
                            zoom,
                            screen,
                        );
                    }
                }
                // `nPC.GetAlpha(color22)` then `nPC.GetColor(color22)` (the
                // type-1 slime arm: `color * light / 255`) composed as the
                // slime path's single premultiplied quad (the B07 rule).
                let sfade = 1.0 - slave.alpha as f32 / 255.0;
                let k = if slave.color == [0, 0, 0, 0] {
                    slave.slime.stats().color
                } else {
                    slave.color
                };
                let kf = |i: usize| k[i] as f32 / 255.0;
                let col = if k == [0, 0, 0, 0] {
                    [c[0] * sfade, c[1] * sfade, c[2] * sfade, sfade]
                } else {
                    [
                        c[0] * (sfade + kf(0) * (1.0 - sfade)),
                        c[1] * (sfade + kf(1) * (1.0 - sfade)),
                        c[2] * (sfade + kf(2) * (1.0 - sfade)),
                        1.0 - (1.0 - sfade) * (1.0 - kf(3)),
                    ]
                };
                let uv0 = flip_uv(balloon_frame_uv(tex, 0), flip_dir > 0);
                push_centered(
                    r,
                    pivot,
                    size5,
                    origin5,
                    uv0,
                    col,
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // c19926/c19931 — `Main.cs:23609-23865`: the afterglow block's
        // pre-body oldPos copies and ring copies (the body draw below is the
        // block's `:23866-23869` line).
        if let Some(ag) = afterglow_params(n, c, anim_time) {
            quads += afterglow_pre_body(
                r,
                n,
                assets,
                &ag,
                c,
                fade,
                w,
                h,
                pos,
                size,
                size_unscaled,
                uv,
                flip_dir > 0,
                camera,
                zoom,
                screen,
            );
        }
        // F533 c2110 (a16-099) - `Main.cs:26007-26041` (`case 685`): the
        // BoundTownSlimeOld's oldPos[9] jelly wobble + grounded X snap.
        if n.kind == NpcKind::BoundTownSlimeOld {
            let generic_anchor = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
            let (scale7, rot, anchor) = bound_town_slime_old_draw(n, generic_anchor);
            let anchor = bound_town_slime_old_snap(anchor, n.vy, camera, zoom, screen);
            let size7 = [size_unscaled[0] * scale7[0], size_unscaled[1] * scale7[1]];
            let origin7 = [size7[0] * 0.5, size7[1] * 0.5];
            let (s, co) = rot.sin_cos();
            let top_left = [
                anchor[0] - (origin7[0] * co - origin7[1] * s),
                anchor[1] - (origin7[0] * s + origin7[1] * co),
            ];
            r.push_sprite_rot(top_left, size7, uv, tint, rot);
        } else if n.rotation != 0.0 {
            // c19737-c19739 — the saucers (392-395) pivot at the FLOORED
            // `Center + (0, gfxOffY)` with the turret's `-8` in the origin
            // (`saucer_origin`, scaled, `Main.cs:25154-25161`).
            let origin = if saucer_is(n.kind) {
                saucer_origin(n, size_unscaled[0], size_unscaled[1])
            } else if n.kind.is_martian() {
                [size[0] * 0.5, size[1] * 0.5]
            } else {
                // `Main.cs:26089` passes `origin = halfSize` (the sheet frame
                // centre, overridden per kind by `Main.cs:23489-23560`) and
                // `rotation = rCurrentNPC.rotation`. XNA rotates about that
                // origin, so the pivot is the drawn top-left + halfSize: the
                // default is the frame centre, but the boss trio (107 vs 83),
                // the Golem head (21) and the jellyfish/Antlion (+4/+8) rotate
                // about their overridden halfSize (J3-3).
                npc_rotation_origin(n, frame_h, size)
            };
            let pivot = snap_to_screen(
                if saucer_is(n.kind) {
                    saucer_anchor(n)
                } else if n.kind.is_martian() {
                    [n.x + w * 0.5, n.y + h * 0.5]
                } else {
                    [pos[0] + origin[0], pos[1] + origin[1]]
                },
                camera,
                zoom,
                screen,
            );
            let (s, co) = n.rotation.sin_cos();
            let top_left = [
                pivot[0] - (origin[0] * co - origin[1] * s),
                pivot[1] - (origin[0] * s + origin[1] * co),
            ];
            r.push_sprite_rot(top_left, size, uv, tint, n.rotation);
        } else {
            r.push_sprite(snap_to_screen(pos, camera, zoom, screen), size, uv, tint);
        }
        // c19881/c19882 — `Main.cs:25215-25248`: the Flying Dutchman (491)
        // draws its six `Extra[40..45]` overlays (flags/sails/rigging) AFTER
        // the hull quad, at `Center + offset * vector26` rotated by
        // `n.rotation`, frame row from `num132 = (int)localAI[3] / 8`,
        // `vector26.X = -1` when the generic sprite is flipped (the port's
        // `flip_dir > 0`), origin/scale/GetAlpha tint as C#. The attached
        // NPC_492 cannon draws (`:25248-25264`) stay out of scope: the port
        // draws each 492 through its own kind arm (docs/ANALYSIS.md).
        if n.kind == NpcKind::FlyingDutchman {
            let num132 = n.local_ai[3] as i32 / 8;
            let rot = n.rotation;
            let (s, co) = rot.sin_cos();
            let mirror = if flip_dir > 0 { -1.0 } else { 1.0 };
            let mut push_extra = |slot: usize, rows: u32, row: i32, off: [f32; 2], origin_y: u8| {
                let Some(t) = assets.dutchman_extra[slot].as_ref() else {
                    return;
                };
                let row = row.rem_euclid(rows as i32) as u32;
                let fw = t.w;
                let fh = t.h / rows as f32;
                let uv = flip_uv(strip_row_uv(t, rows, row), flip_dir > 0);
                let ox = off[0] * mirror;
                let oy = off[1];
                let pivot = [
                    cx + (ox * co - oy * s),
                    cy + (ox * s + oy * co),
                ];
                let origin = [
                    fw * 0.5 * scale,
                    match origin_y {
                        0 => fh * scale,
                        1 => 10.0 * scale,
                        _ => 0.0,
                    },
                ];
                push_centered(
                    r,
                    pivot,
                    [fw * scale, fh * scale],
                    origin,
                    uv,
                    tint,
                    rot,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            };
            // Extra[40]: 1 copy at (102, -384), origin = frame.Size() * (0.5, 1).
            push_extra(0, 4, num132 % 4, [102.0, -384.0], 0);
            // Extra[41]: 5 copies at (-96 + 34*i, 40), origin = (0.5, 0) + (0, 10).
            for i in 0..5 {
                push_extra(1, 8, num132 % 8, [-96.0 + 34.0 * i as f32, 40.0], 1);
            }
            // Extra[42]: 2 copies at (158 - 106*i, -302), origin = (0.5, 0).
            for i in 0..2 {
                push_extra(2, 4, num132 % 4, [158.0 - 106.0 * i as f32, -302.0], 2);
            }
            // Extra[43]: 2 copies at (42 - 178*i, -444), origin = (0.5, 0).
            for i in 0..2 {
                push_extra(3, 4, num132 % 4, [42.0 - 178.0 * i as f32, -444.0], 2);
            }
            // Extra[44]: 1 copy at (-134, -302), origin = (0.5, 0).
            push_extra(4, 4, num132 % 4, [-134.0, -302.0], 2);
            // Extra[45]: 1 copy at (-60, -330), row (2 + num132) % 4.
            push_extra(5, 4, (2 + num132) % 4, [-60.0, -330.0], 2);
        }
        // c19926/c19931 — `Main.cs:23870-24001`: the afterglow block's
        // post-body overlays (661 hsl ring + White*0.1, 546 Extra[76],
        // 618 Extra[129]; 541's GlowMask[216] and 426/427's glow masks are
        // drawn by their own blocks).
        if let Some(ag) = afterglow_params(n, c, anim_time) {
            quads += afterglow_post_body(
                r,
                n,
                assets,
                &ag,
                c,
                fade,
                anim_time,
                pos,
                size,
                uv,
                frame_h,
                flip_dir > 0,
                camera,
                zoom,
                screen,
            );
        }
        // Audit 4 c19915 — `Main.cs:26282-26289`: the Firefly (355) /
        // Lightning Bug (358) draw a named-sheet glow twin after the body
        // (`TextureAssets.Firefly`/`Lightningbug`, literal (255,255,255,0)),
        // same frame6 / halfSize / anchor / scale / rotation. The 653/654
        // GlowMask[288]/[290] twins ride the generic glow pass.
        if matches!(n.kind, NpcKind::Firefly | NpcKind::LightningBug) {
            let gname = if n.kind == NpcKind::Firefly {
                "Firefly"
            } else {
                "LightningBug"
            };
            if let Some((guv, gw, gh)) = lookups.and_then(|l| l.glow_frame_uv(gname)) {
                let fw = size_unscaled[0];
                let row_y = n.frame() as f32 * frame_h;
                let fuv = flip_uv(
                    [
                        guv[0],
                        guv[1] + (guv[3] - guv[1]) * (row_y / gh.max(1.0)),
                        guv[0] + (guv[2] - guv[0]) * (fw / gw.max(1.0)),
                        guv[1] + (guv[3] - guv[1]) * ((row_y + frame_h) / gh.max(1.0)),
                    ],
                    flip_dir > 0,
                );
                push_npc_copy_tl(
                    r, pos, size, fuv, [1.0, 1.0, 1.0, 0.0], n.rotation, camera, zoom, screen,
                );
                quads += 1;
            }
        }
        // c19906 — `Main.cs:23872-23877`: the VortexHunter (426) /
        // VortexAlien (427) afterglow `GlowMask[153]` / `GlowMask[152]` body
        // overlay (same frame/rotation/halfSize/scale, additive alpha 0).
        if matches!(n.kind, NpcKind::VortexHunter | NpcKind::VortexAlien) {
            let gname = if n.kind == NpcKind::VortexAlien {
                "Glow_152"
            } else {
                "Glow_153"
            };
            if let Some((guv, gw, gh)) = lookups.and_then(|l| l.glow_frame_uv(gname)) {
                let rows = npc_rows(texture_net_id(n.kind)) as f32;
                let row_h = gh / rows;
                let dv = (guv[3] - guv[1]) / rows;
                let r0 = n.frame() as f32;
                let fuv = flip_uv(
                    [
                        guv[0],
                        guv[1] + dv * r0,
                        guv[2],
                        guv[1] + dv * (r0 + 1.0),
                    ],
                    flip_dir > 0,
                );
                let v = if n.kind == NpcKind::VortexAlien {
                    // `new Color(255 - alpha, ..., 0)`.
                    fade
                } else {
                    // `new Color(128 - alpha / 2, ..., 0)` (integer /2).
                    (128 - (n.alpha / 2)) as f32 / 255.0
                };
                let nudge = npc_anchor_nudge(n); // num47 (0 for 426/427)
                let p = [
                    n.x + w * 0.5 - gw * scale * 0.5,
                    n.y + h - row_h * scale + 4.0 + nudge + n.gfx_off_y,
                ];
                push_npc_copy_tl(
                    r,
                    p,
                    [gw * scale, row_h * scale],
                    fuv,
                    [v, v, v, 0.0],
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
        }
        // c19907 — `Main.cs:25634-25643`: the SolarDrakomireRider's optional
        // `GetColor` pass (`rCurrentNPC.color != default`) and the
        // `GlowMask[156]` body + 4 rotated copies.
        if n.kind == NpcKind::SolarDrakomireRider {
            if n.color != [0, 0, 0, 0] {
                let lr = (c[0] * 255.0) as i32;
                let lg = (c[1] * 255.0) as i32;
                let lb = (c[2] * 255.0) as i32;
                let gc = [
                    (lr + n.color[0] as i32 - 255).clamp(0, 255) as f32 / 255.0,
                    (lg + n.color[1] as i32 - 255).clamp(0, 255) as f32 / 255.0,
                    (lb + n.color[2] as i32 - 255).clamp(0, 255) as f32 / 255.0,
                    n.color[3] as f32 / 255.0,
                ];
                push_npc_copy_tl(r, pos, size, uv, gc, n.rotation, camera, zoom, screen);
                quads += 1;
            }
            if let Some((guv, gw, gh)) = lookups.and_then(|l| l.glow_frame_uv("Glow_156")) {
                let rows = npc_rows(416) as f32;
                let row_h = gh / rows;
                let dv = (guv[3] - guv[1]) / rows;
                let r0 = n.frame() as f32;
                let fuv = flip_uv(
                    [
                        guv[0],
                        guv[1] + dv * r0,
                        guv[2],
                        guv[1] + dv * (r0 + 1.0),
                    ],
                    flip_dir > 0,
                );
                let gsize = [gw * scale, row_h * scale];
                let (bx, by, gfx, mvx, mvy) = match rider_mount {
                    Some(m) => {
                        let (_, mh) = m.size();
                        (n.x + w * 0.5, m.y + mh, m.gfx_off_y, m.vx, m.vy)
                    }
                    None => (n.x + w * 0.5, n.y + h, n.gfx_off_y, 0.0, 0.0),
                };
                let nudge = npc_anchor_nudge(n); // num47 (0 for 416)
                let base_p = [
                    bx - gw * scale * 0.5,
                    by - row_h * scale + 4.0 + nudge + gfx,
                ];
                push_npc_copy_tl(
                    r,
                    base_p,
                    gsize,
                    fuv,
                    [fade, fade, fade, fade],
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
                // `num199 = 0.5 + |GetAlpha(npcColor).ToVector3() - 0.5| * 0.5`.
                let gv = [c[0] * fade, c[1] * fade, c[2] * fade];
                let dlen = ((gv[0] - 0.5).powi(2)
                    + (gv[1] - 0.5).powi(2)
                    + (gv[2] - 0.5).powi(2))
                .sqrt();
                let num199 = 0.5 + dlen * 0.5;
                let gcol = [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 0.0];
                for j in 0..4u32 {
                    let a = j as f32 * std::f32::consts::FRAC_PI_2;
                    let (s, co) = a.sin_cos();
                    let off = [
                        (mvx * co - mvy * s) * num199,
                        (mvx * s + mvy * co) * num199,
                    ];
                    push_npc_copy_tl(
                        r,
                        [base_p[0] + off[0], base_p[1] + off[1]],
                        gsize,
                        fuv,
                        gcol,
                        n.rotation,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
            }
        }
        // c19910 — `Main.cs:26521-26542`: the Martian Walker's GlowMask[164]
        // body overlay (the body's own frame/anchor/tint (255,255,255,0))
        // and the Extra[56] + GlowMask[165] head cannon at
        // `Top + (0, 20)` with origin (4, 4) / (W - 4, 4) on the flip and
        // rotation `localAI[3]` (+PI when flipped).
        if n.kind == NpcKind::MartianWalker {
            if let Some((guv, gw, gh)) = lookups.and_then(|l| l.glow_frame_uv("Glow_164")) {
                let fw = size_unscaled[0];
                let r0 = n.frame() as f32;
                let dv0 = if gh > 0.0 { frame_h / gh } else { 0.0 };
                let fuv = [
                    guv[0],
                    guv[1] + (guv[3] - guv[1]) * r0 * dv0,
                    guv[0] + (guv[2] - guv[0]) * (fw / gw.max(1.0)),
                    guv[1] + (guv[3] - guv[1]) * (r0 + 1.0) * dv0,
                ];
                let fuv = flip_uv(fuv, flip_dir > 0);
                push_npc_copy_tl(
                    r,
                    pos,
                    size,
                    fuv,
                    [1.0, 1.0, 1.0, 0.0],
                    n.rotation,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
            }
            let flip = flip_dir > 0;
            if let Some((euv, ew, eh)) = lookups.and_then(|l| l.glow_frame_uv("Extra_56")) {
                let ox = if flip { ew - 4.0 } else { 4.0 };
                let rot = n.local_ai[3] + if flip { std::f32::consts::PI } else { 0.0 };
                let anchor = [n.x + w * 0.5, n.y + 20.0 + n.gfx_off_y];
                push_centered(
                    r,
                    anchor,
                    [ew * scale, eh * scale],
                    [ox * scale, 4.0 * scale],
                    flip_uv(euv, flip),
                    [c[0], c[1], c[2], 1.0],
                    rot,
                    camera,
                    zoom,
                    screen,
                );
                quads += 1;
                if let Some((guv, gw, gh)) = lookups.and_then(|l| l.glow_frame_uv("Glow_165")) {
                    push_centered(
                        r,
                        anchor,
                        [gw * scale, gh * scale],
                        [ox * scale, 4.0 * scale],
                        flip_uv(guv, flip),
                        [1.0, 1.0, 1.0, 0.0],
                        rot,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
            }
        }
        // `Main.cs:23911-23950` — the DD2 Wither Beast's (568/569) post-body
        // passes once `localAI[3] >= 60`: the `GlowMask[224]` ring (num57
        // copies at `4 * num58 + 2` plus the un-dimmed centre copy, additive
        // `color13 = (127 - alpha) · color10`), then the 16-sprite
        // `Extra[89]` materialise circle driven by `localAI[0]`.
        if let Some((num57, num58, color10)) = wb_glow {
            if n.local_ai[3] >= 60.0 {
                let wb_base = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
                if let Some(gt) = assets.glow_224.as_ref() {
                    let ga = ((127.0 - n.alpha as f32) / 255.0).max(0.0);
                    // `new Color(127-alpha,127-alpha,127-alpha,0).MultiplyRGBA(color10)`.
                    let color13 = [
                        ga * color10[0],
                        ga * color10[1],
                        ga * color10[2],
                        0.0,
                    ];
                    let gh = gt.h / 17.0;
                    let guv = flip_uv(npc_frame_uv(gt, gh, n.frame()), flip_dir <= 0);
                    let radius = 4.0 * num58 + 2.0;
                    let dim = 1.0 - num58;
                    for k in 0..num57 {
                        let ang = k as f32 / num57 as f32 * std::f32::consts::TAU
                            + n.rotation;
                        let (s, co) = ang.sin_cos();
                        let pivot = [
                            wb_base[0] + co * radius,
                            wb_base[1] + s * radius,
                        ];
                        // GetAlpha(color13): rgb *= fade, A stays 0.
                        let v = [
                            color13[0] * fade * dim,
                            color13[1] * fade * dim,
                            color13[2] * fade * dim,
                            0.0,
                        ];
                        push_centered(
                            r,
                            pivot,
                            size,
                            [size[0] * 0.5, size[1] * 0.5],
                            guv,
                            v,
                            n.rotation,
                            camera,
                            zoom,
                            screen,
                        );
                        quads += 1;
                    }
                    let v = [
                        color13[0] * fade,
                        color13[1] * fade,
                        color13[2] * fade,
                        0.0,
                    ];
                    push_centered(
                        r,
                        wb_base,
                        size,
                        [size[0] * 0.5, size[1] * 0.5],
                        guv,
                        v,
                        n.rotation,
                        camera,
                        zoom,
                        screen,
                    );
                    quads += 1;
                }
                let num79 = n.local_ai[0];
                if num79 > 0.0 {
                    if let Some(ring) = assets.extra_89.as_ref() {
                        let a = ((num79 * std::f32::consts::TAU / 60.0).cos() * 0.5 + 0.5)
                            * 32.0;
                        let mut color14 = [
                            180.0 / 255.0 * 0.75,
                            90.0 / 255.0 * 0.75,
                            0.75,
                            a / 255.0 * 0.75,
                        ];
                        let mut num80 = 1.0f32;
                        if num79 < 60.0 {
                            let lv = num79 / 60.0;
                            color14 = [
                                color14[0] * lv,
                                color14[1] * lv,
                                color14[2] * lv,
                                color14[3] * lv,
                            ];
                            num80 = 1.0 + (0.5 - 1.0) * (1.0 - lv * lv);
                        }
                        let (cx, cy) = n.center();
                        let num81 = num79 * 0.0041887905;
                        let rsize = [ring.w * num80, ring.h * num80];
                        let rorig = [rsize[0] * 0.5, rsize[1] * 0.5];
                        for k in 0..16u32 {
                            let num84 =
                                num81 + std::f32::consts::TAU * (k as f32 / 16.0);
                            let (s, co) = num84.sin_cos();
                            let p9 = [
                                cx + co * 400.0 * num80,
                                cy + s * 400.0 * num80,
                            ];
                            push_centered(
                                r,
                                p9,
                                rsize,
                                rorig,
                                ring.uv,
                                color14,
                                num84 + std::f32::consts::PI,
                                camera,
                                zoom,
                                screen,
                            );
                            quads += 1;
                        }
                    }
                }
            }
        }
        // Audit 4 c19933 — `Main.cs:23879-23893` (`type == 541`,
        // SandElemental): after the body, the `GlowMask[216]` overlay — a
        // 4-copy ring at radius `(4 * num58 + 2)` (num58 = cos((t % 2.4)/2.4 *
        // TAU)/2 + 0.5, `Main.cs:23706-23712`) with `color12`, then the
        // undimmed centre copy at the body anchor. `color12 = new Color(127 -
        // alpha, ..., 0).MultiplyRGBA(Color.Gold)`, additive (A = 0).
        if n.kind == NpcKind::SandElemental {
            if let Some((guv_full, _gw, _gh)) = lookups.and_then(|l| l.glow_frame_uv("Glow_216")) {
                // The C# draws `GlowMask[216]` with the NPC's own `frame`
                // rect: map the body frame's sheet fractions onto the glow.
                let dvb = (tex.uv[3] - tex.uv[1]).max(f32::EPSILON);
                let gv = guv_full[3] - guv_full[1];
                let guv = flip_uv(
                    [
                        guv_full[0],
                        guv_full[1] + gv * ((uv[1] - tex.uv[1]) / dvb),
                        guv_full[2],
                        guv_full[1] + gv * ((uv[3] - tex.uv[1]) / dvb),
                    ],
                    flip_dir > 0,
                );
                let global = anim_time % 3600.0;
                let num58 = ((global % 2.4) / 2.4 * std::f32::consts::TAU).cos() / 2.0 + 0.5;
                let ga = ((127.0 - n.alpha as f32) / 255.0).max(0.0);
                // `Color.Gold` = (255, 215, 0); MultiplyRGBA multiplies per channel.
                let color12 = [ga, ga * 215.0 / 255.0, 0.0, 0.0];
                let base = [pos[0] + size[0] * 0.5, pos[1] + size[1] * 0.5];
                let half = [size[0] * 0.5, size[1] * 0.5];
                let radius = 4.0 * num58 + 2.0;
                let dim = 1.0 - num58;
                for k in 0..4u32 {
                    let ang = k as f32 / 4.0 * std::f32::consts::TAU + n.rotation;
                    let (s, co) = ang.sin_cos();
                    let pivot = [base[0] + co * radius, base[1] + s * radius];
                    // `GetAlpha(color12)` = rgb * fade, A = 0 - alpha -> 0.
                    let v = [
                        color12[0] * fade * dim,
                        color12[1] * fade * dim,
                        color12[2] * fade * dim,
                        0.0,
                    ];
                    push_centered(r, pivot, size, half, guv, v, n.rotation, camera, zoom, screen);
                    quads += 1;
                }
                push_centered(r, base, size, half, guv, color12, n.rotation, camera, zoom, screen);
                quads += 1;
            }
        }
        // F533 c2112 (a16-202) — `Main.cs:26588-26640`: the after-body
        // oldPos trails of the Goblin Summoner (471, `ai[3] < 0`), Mothron
        // (477, speed > 9) and MothronSpawn (479, speed > 6.5). Each copy
        // uses `oldPos[i]`, colour `0.5 * npcColor * (10 - i) / 20` and the
        // anchor's `num47` only (471/479: 0, 477: 22); 477/479 also shift
        // the frame up `i` rows (`frame7.Y -= frameH * i`, wrapped).
        let trail_gate = match n.kind {
            NpcKind::GoblinSummoner => n.ai[3] < 0.0,
            NpcKind::Mothron => (n.vx * n.vx + n.vy * n.vy).sqrt() > 9.0,
            NpcKind::MothronSpawn => (n.vx * n.vx + n.vy * n.vy).sqrt() > 6.5,
            _ => false,
        };
        if trail_gate {
            let len = n.trail_len.clamp(1, n.old_pos.len());
            let rows = npc_rows(texture_net_id(n.kind));
            let num47 = if n.kind == NpcKind::Mothron { 22.0 } else { 0.0 };
            let frame_shift = matches!(n.kind, NpcKind::Mothron | NpcKind::MothronSpawn);
            for i in 1..len {
                let p = npc_trail_pos(
                    n.old_pos[i],
                    w,
                    h,
                    size_unscaled[0],
                    size_unscaled[1],
                    scale,
                    num47,
                );
                let col = npc_trail_color(c, i as i32);
                let tuv = if frame_shift {
                    npc_trail_frame_uv(tex, rows, n.frame(), i as u32, flip_dir > 0)
                } else {
                    uv
                };
                push_npc_copy_tl(r, p, size, tuv, col, n.rotation, camera, zoom, screen);
                quads += 1;
            }
        }
        // F533 c2111 (a16-101) — `Main.cs:26098-26106`: the
        // PalworldCattivaDistressed (695) distress emote bubble after the
        // body while `ai[0] == 2` and `ai[1] < 60`.
        if n.kind == NpcKind::PalworldCattivaDistressed
            && n.ai[0] == 2.0
            && n.ai[1] < 60.0
        {
            if draw_temporary_emote_bubble(r, lookups, n, w, camera, zoom, screen) {
                quads += 1;
            }
        }
        // The Moon Lord free eye's iris (`Main.cs:25528-25529`): `Extra[19]`
        // at `Center + Vector2FromElipse(localAI[0], 30 * localAI[1])`,
        // rotated with the body and scaled by `localAI[2]` (a plain
        // centre-origin draw, `SpriteEffects.None`). Drawn AFTER the body.
        if n.kind == NpcKind::MoonLordFreeEye {
            if let Some(t) = assets.ml_eye.as_ref() {
                // `AI_081`'s `localAI[0..2]` (angle / iris opening / scale)
                // is packed into the port's `moon_local`.
                let a = n.moon_local[0];
                let el = vector2_from_elipse(
                    [a.cos(), a.sin()],
                    [30.0 * n.moon_local[1], 30.0 * n.moon_local[1]],
                );
                let (cx, cy) = n.center();
                let sc = n.moon_local[2];
                let ox = t.w * 0.5 * sc;
                let oy = t.h * 0.5 * sc;
                let (s, co) = n.rotation.sin_cos();
                let top_left = [
                    cx + el[0] - (ox * co - oy * s),
                    cy + el[1] - (ox * s + oy * co),
                ];
                r.push_sprite_rot(
                    snap_to_screen(top_left, camera, zoom, screen),
                    [t.w * sc, t.h * sc],
                    t.uv,
                    tint,
                    n.rotation,
                );
                quads += 1;
            }
        }
        // I7-12 — the Moon Lord head's rotating connectors
        // (`Main.cs:25452-25453`), drawn AFTER the body quad.
        for q in ml_head_connector_quads(
            n,
            assets.ml_connector25.as_ref(),
            assets.ml_connector29.as_ref(),
        ) {
            // `Main.cs:25452-25453`: `(Center - screenPos + offset).Floor()`
            // in the UNZOOMED screen space (screenPos = camera - screen/2/zoom)
            // before the zoom matrix. Floor there, then map back to world for
            // push_centered (which rotates about the pivot before scaling).
            let p = [
                ((q.pos[0] - camera.x) * zoom + screen.x * 0.5) / zoom,
                ((q.pos[1] - camera.y) * zoom + screen.y * 0.5) / zoom,
            ];
            let pos = [
                camera.x + p[0].floor() - screen.x * 0.5 / zoom,
                camera.y + p[1].floor() - screen.y * 0.5 / zoom,
            ];
            push_centered(
                r,
                pos,
                q.size,
                q.origin,
                flip_uv(q.uv, q.flip),
                tint,
                q.rot,
                camera,
                zoom,
                screen,
            );
            quads += 1;
        }
        // W4-c39 — the birthday-party hat (`Main.DrawNPCExtras`'s
        // `!beforeDraw && n.UsesPartyHat()` block, `Main.cs:27599-27851`,
        // UsesPartyHat check `:27601`, `Frame(20, 1, num2 % 20)` `:27626`):
        // drawn right after the body, in the raw npcColor tint, at the
        // per-type anchor off `n.Bottom`. The colour is the name/slot/moon
        // hash; the strip is Extra_72's 20-column row.
        if let Some((party_up, moon_phase, day_time, lookups)) = party {
            // W4-c39 exec (research/114 §0.3): the DRAW caller supplies the
            // living half (`n.hp > 0`) — the C# `UpdateNPC`-drawn roster is
            // implicitly alive; `UsesPartyHat` itself has no life gate.
            if n.hp > 0 && crate::party_hat::uses_party_hat(n, party_up) {
                let name = if n.given_name.is_empty() {
                    crate::lang::npc_name(n.kind.net_id())
                } else {
                    n.given_name.clone()
                };
                let color = crate::party_hat::party_hat_color(
                    &name,
                    n.slot as i32,
                    moon_phase,
                    day_time,
                );
                if let Some((hat_uv, cell)) = lookups.party_hat_cell(
                    crate::party_hat::hat_frame_column(color),
                ) {
                    let hd = crate::party_hat::hat_draw(n, color, frame_h, cell[0], cell[1]);
                    // The C# `Draw(value, bottom, rectangle, npcColor *
                    // Opacity * num8, 0f, origin, n.scale, spriteEffects)`:
                    // the anchor is `bottom`, the origin the rotation pivot
                    // (rotation 0 here), the scale `n.scale`. The port's
                    // world-range push takes a top-left + size, so back the
                    // origin off and apply the scale.
                    let draw_size = [hd.cell[0] * hd.scale, hd.cell[1] * hd.scale];
                    let top_left = [
                        hd.anchor[0] - hd.origin[0] * hd.scale,
                        hd.anchor[1] - hd.origin[1] * hd.scale,
                    ];
                    // The 2-px trim insets the source rect by 1 px each side
                    // (the C# `Width -= 2; Height -= 2` keeps the top-left).
                    let du = (hat_uv[2] - hat_uv[0]) / cell[0];
                    let dv = (hat_uv[3] - hat_uv[1]) / cell[1];
                    let trimmed = [
                        hat_uv[0],
                        hat_uv[1],
                        hat_uv[2] - 2.0 * du,
                        hat_uv[3] - 2.0 * dv,
                    ];
                    let huv = flip_uv(trimmed, hd.flip);
                    // `npcColor * n.Opacity * (1 - shimmerTransparency)`
                    // (`Main.cs:27876`) — the RAW light `c` (no GetAlpha
                    // override), faded by Opacity = 1 - alpha/255 and shimmer.
                    let shimmer_fade = (1.0 - n.shimmer_transparency).max(0.0);
                    let k = fade * shimmer_fade;
                    let htint = [c[0] * k, c[1] * k, c[2] * k, k];
                    r.push_sprite(
                        snap_to_screen(top_left, camera, zoom, screen),
                        draw_size,
                        huv,
                        htint,
                    );
                    quads += 1;
                }
            }
        }
        // The Lunar pillars' glow ghosts (`Main.cs:24692-24727`, the
        // `case 493/507/422/517` glow copies of the `case 422/493/507/517`
        // tower arm): each tower's arm draws FOUR masked copies of its own
        // sheet at `velocity.RotatedBy(i·π/2) · offset` (the offset 4 +
        // |light − 0.5|·4, the Solar's 2 + ·9 with the extra +X 2), tinted
        // `new Color(64, 64, 64, 0) * Opacity` (alpha 0 = the additive
        // path), rotated with the body's `rotation`/`halfSize`/`scale` and
        // flipped by `spriteEffects` (F462 c2120 / a16-076).
        if matches!(
            n.kind,
            NpcKind::StardustTower
                | NpcKind::NebulaTower
                | NpcKind::SolarTower
                | NpcKind::VortexTower
        ) {
            let gtex = match n.kind {
                NpcKind::StardustTower => assets.glow_stardust.as_ref(),
                NpcKind::NebulaTower => assets.glow_nebula.as_ref(),
                NpcKind::SolarTower => assets.glow_solar.as_ref(),
                _ => assets.glow_vortex.as_ref(),
            };
            if let Some(gtex) = gtex {
                let guv = flip_uv(npc_frame_uv(gtex, frame_h, n.frame()), flip_dir > 0);
                let gtint = pillar_ghost_tint(fade);
                let origin = npc_rotation_origin(n, frame_h, size);
                // `Main.cs:24693`/`:24703`/`:24713`/`:24723`: the radius is
                // `4 + |GetAlpha(npcColor) − 0.5| · 4` (Solar `2 + ·9`), i.e.
                // the byte-truncated faded light RGB (`NPC.cs:94695-94698`).
                let ga = |v: f32| (((v * 255.0) as u8 as f32) * fade) as u8 as f32 / 255.0;
                let light_len = (ga(c[0]) - 0.5)
                    .hypot(ga(c[1]) - 0.5)
                    .hypot(ga(c[2]) - 0.5);
                let base_off = if n.kind == NpcKind::SolarTower {
                    2.0 + light_len * 9.0
                } else {
                    4.0 + light_len * 4.0
                };
                for i in 0..4u32 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2;
                    let (sx, sy) = a.sin_cos();
                    // `Main.cs:24720-24726`: the Solar's extra `Vector2.UnitX
                    // * 2f` is an X-only shift — the port had it on Y.
                    let ghost = [
                        pos[0] + (n.vx * sy - n.vy * sx) * base_off
                            + if n.kind == NpcKind::SolarTower { 2.0 } else { 0.0 },
                        pos[1] + (n.vx * sx + n.vy * sy) * base_off,
                    ];
                    if n.rotation != 0.0 {
                        let pivot = snap_to_screen(
                            [ghost[0] + origin[0], ghost[1] + origin[1]],
                            camera,
                            zoom,
                            screen,
                        );
                        let (s, co) = n.rotation.sin_cos();
                        let top_left = [
                            pivot[0] - (origin[0] * co - origin[1] * s),
                            pivot[1] - (origin[0] * s + origin[1] * co),
                        ];
                        r.push_sprite_rot(top_left, size, guv, gtint, n.rotation);
                    } else {
                        r.push_sprite(
                            snap_to_screen(ghost, camera, zoom, screen),
                            size,
                            guv,
                            gtint,
                        );
                    }
                    quads += 1;
                }
            }
        }
        // The Prime family's glow masks (`Main.cs:26217`/`:26222`): the
        // head's `Bone_Eyes` and the laser limb's `Bone_Laser` draw with
        // `new Color(200, 200, 200, 0)` (the additive path; F462 c2122 /
        // a16-077), plus the Retinazer's `EyeLaser` glow (`Main.cs:26161`,
        // `new Color(255, 255, 255, 0)`; F462 c2123 / a16-084). They ride
        // the body's own frame/rotation/anchor/flip (F462 c2121 / a16-033);
        // the Mech-Queen's chain block and the trail after-images stay the
        // documented deviations. `Main.cs:26169-26217`: while
        // `NPC.IsMechQueenUp` the 127 draws only the Chain12 block, so
        // `Bone_Eyes` is skipped (`n.mech_queen_latch` is the port's
        // IsMechQueenUp latch).
        let glow = match n.kind {
            NpcKind::SkeletronPrime if !n.mech_queen_latch => {
                assets.prime_eyes.as_ref().map(|t| (t, PRIME_GLOW_TINT))
            }
            NpcKind::PrimeLaser => assets.bone_laser.as_ref().map(|t| (t, PRIME_GLOW_TINT)),
            NpcKind::Retinazer => assets.eye_laser.as_ref().map(|t| (t, EYE_LASER_GLOW_TINT)),
            _ => None,
        };
        if let Some((gtex, gtint)) = glow {
            let guv = flip_uv(npc_frame_uv(gtex, frame_h, n.frame()), flip_dir > 0);
            if n.rotation != 0.0 {
                let origin = if n.kind.is_martian() {
                    [size[0] * 0.5, size[1] * 0.5]
                } else {
                    npc_rotation_origin(n, frame_h, size)
                };
                let pivot = snap_to_screen(
                    if n.kind.is_martian() {
                        [n.x + w * 0.5, n.y + h * 0.5]
                    } else {
                        [pos[0] + origin[0], pos[1] + origin[1]]
                    },
                    camera,
                    zoom,
                    screen,
                );
                let (s, co) = n.rotation.sin_cos();
                let top_left = [
                    pivot[0] - (origin[0] * co - origin[1] * s),
                    pivot[1] - (origin[0] * s + origin[1] * co),
                ];
                r.push_sprite_rot(top_left, size, guv, gtint, n.rotation);
            } else {
                r.push_sprite(snap_to_screen(pos, camera, zoom, screen), size, guv, gtint);
            }
            quads += 1;
        }
        // `Main.cs:26155-26166` — the Destroyer segments' and the Probe's
        // glow strips: drawn at the body's OWN anchor/frame/rotation with
        // the body's `rotation`/`halfSize` pivot. The Destroyer segments use
        // `Color(255,255,255,0) * (1 - alpha/255)`; the Probe's arm (`:26165`)
        // draws the constant unfaded `Color(255,255,255,0)`. `Dest[0..2]` is
        // `Dest[type - 134]`, so the family order is HEAD (134) -> Dest1,
        // BODY (135) -> Dest2, TAIL (136) -> Dest3. `Dest` is gated on
        // `npcColor != Black`; the Probe's copy is ungated.
        if matches!(
            n.kind,
            NpcKind::TheDestroyer
                | NpcKind::TheDestroyerBody
                | NpcKind::TheDestroyerTail
                | NpcKind::Probe
        ) {
            let glow = match n.kind {
                NpcKind::TheDestroyer => assets.dest_glow[0].as_ref(),
                NpcKind::TheDestroyerBody => assets.dest_glow[1].as_ref(),
                NpcKind::TheDestroyerTail => assets.dest_glow[2].as_ref(),
                _ => assets.probe_glow.as_ref(),
            };
            if let Some(gtex) = glow {
                let gate = n.kind == NpcKind::Probe || tint[0] + tint[1] + tint[2] > 0.0;
                if gate {
                    let guv = npc_frame_uv(gtex, frame_h, n.frame());
                    let guv = flip_uv(guv, flip_dir > 0);
                    // F462 c2124 (a16-075) — `Main.cs:26157`/`:26165`:
                    // Color(255,255,255,0) * (1 - alpha/255) for the
                    // Destroyer; constant unfaded Color(255,255,255,0) for
                    // the Probe (additive path either way, alpha 0).
                    let gcol = destroyer_family_glow_tint(n.kind == NpcKind::Probe, fade);
                    if n.rotation != 0.0 {
                        let origin = npc_rotation_origin(n, frame_h, size);
                        let pivot = snap_to_screen(
                            [pos[0] + origin[0], pos[1] + origin[1]],
                            camera,
                            zoom,
                            screen,
                        );
                        let (s, co) = n.rotation.sin_cos();
                        let top_left = [
                            pivot[0] - (origin[0] * co - origin[1] * s),
                            pivot[1] - (origin[0] * s + origin[1] * co),
                        ];
                        r.push_sprite_rot(top_left, size, guv, gcol, n.rotation);
                    } else {
                        r.push_sprite(
                            snap_to_screen(pos, camera, zoom, screen),
                            size,
                            guv,
                            gcol,
                        );
                    }
                    quads += 1;
                }
            }
        }
        // `Main.cs:26254-26262` — the Pumpking's white face overlay on the
        // body's own anchor/frame, then nine `110 - i*10` grey copies at
        // `rand.Next(-10, 11) * 0.2` per axis. The face pass uses the RAW
        // `Color.White` (not `GetAlpha`), so the body's alpha fade does not
        // dim it. C# passes `rCurrentNPC.rotation` and `origin = halfSize`
        // for the face AND every copy (`:26256`/`:26261`), so the overlay
        // rides the same rotated-pivot path as the body/Wraith overlay
        // (copy jitter is added to the top-left before the pivot, matching
        // C#'s `+ vector66`). `Main.rand` is a global
        // stream the port cannot share across passes; the jitter rolls from
        // a per-NPC frame-pinned `UnifiedRandom` (the sparkle convention) —
        // recorded deviation in docs/ANALYSIS.md (Pumpking aiStyle-58 gaps,
        // item 5).
        if n.kind == NpcKind::Pumpking {
            if let Some(face) = assets.pumpking_face.as_ref() {
                let fuv = flip_uv(npc_frame_uv(face, frame_h, n.frame()), flip_dir > 0);
                let origin = npc_rotation_origin(n, frame_h, size);
                let mut rng = tr_core::unified_random::UnifiedRandom::new(
                    (n.uid as i32)
                        .wrapping_mul(0x9E37)
                        .wrapping_add(n.frame() as i32),
                );
                for i in 0..10u32 {
                    let (copy_pos, color) = if i == 0 {
                        (pos, [1.0, 1.0, 1.0, 1.0])
                    } else {
                        let k = (110 - i * 10) as f32 / 255.0;
                        let jx = rng.next_range(-10, 11) as f32 * 0.2;
                        let jy = rng.next_range(-10, 11) as f32 * 0.2;
                        ([pos[0] + jx, pos[1] + jy], [k, k, k, k])
                    };
                    if n.rotation != 0.0 {
                        let pivot = snap_to_screen(
                            [copy_pos[0] + origin[0], copy_pos[1] + origin[1]],
                            camera,
                            zoom,
                            screen,
                        );
                        let (s, co) = n.rotation.sin_cos();
                        let top_left = [
                            pivot[0] - (origin[0] * co - origin[1] * s),
                            pivot[1] - (origin[0] * s + origin[1] * co),
                        ];
                        r.push_sprite_rot(top_left, size, fuv, color, n.rotation);
                    } else {
                        r.push_sprite(
                            snap_to_screen(copy_pos, camera, zoom, screen),
                            size,
                            fuv,
                            color,
                        );
                    }
                    quads += 1;
                }
            }
        }
        // F491 c2107 (a16-096) — `Main.cs:26298-26305`: the Wraith (82)
        // draws its `WraithEye` overlay AFTER the body at the SAME
        // anchor/frame/origin/rotation/flip in `Color.White`, then nine
        // `110 - i*10` grey copies (alpha `k` too) at
        // `pos - velocity * i * 0.5` for `i = 1..9`. The sheet is
        // `Images/Wraith_Eyes` (`AssetInitializer.cs:627`).
        if n.kind == NpcKind::Wraith {
            if let Some(weye) = assets.wraith_eye.as_ref() {
                let wuv = flip_uv(npc_frame_uv(weye, frame_h, n.frame()), flip_dir > 0);
                let origin = npc_rotation_origin(n, frame_h, size);
                for i in 0..10u32 {
                    let (copy_pos, color) = if i == 0 {
                        (pos, [1.0, 1.0, 1.0, 1.0])
                    } else {
                        let (off, color) = wraith_eye_trail(i, n.vx, n.vy);
                        ([pos[0] + off[0], pos[1] + off[1]], color)
                    };
                    if n.rotation != 0.0 {
                        let pivot = snap_to_screen(
                            [copy_pos[0] + origin[0], copy_pos[1] + origin[1]],
                            camera,
                            zoom,
                            screen,
                        );
                        let (s, co) = n.rotation.sin_cos();
                        let top_left = [
                            pivot[0] - (origin[0] * co - origin[1] * s),
                            pivot[1] - (origin[0] * s + origin[1] * co),
                        ];
                        r.push_sprite_rot(top_left, size, wuv, color, n.rotation);
                    } else {
                        r.push_sprite(
                            snap_to_screen(copy_pos, camera, zoom, screen),
                            size,
                            wuv,
                            color,
                        );
                    }
                    quads += 1;
                }
            }
        }
        // The generic GlowMask overlays, driven by the `npc_glow::NPC_GLOW_RECORDS`
        // census (`Main.cs:23873-26888`; the plain body arms not drawn above).
        quads += draw_npc_glow_overlays(
            r,
            n,
            lookups,
            c,
            fade,
            w,
            h,
            tex.w,
            frame_h,
            camera,
            zoom,
            screen,
        );
        quads += 1;
        // No health bar here: `Main.DrawNPC` (`Main.cs:22469`) /
        // `DrawNPCDirect` never draw one. The single NPC bar is
        // `DrawInterface_14_EntityHealthBars` (`Main.cs:45810`), ported by
        // [`draw_npc_health_bars`] below the hitbox. The ad-hoc red strip
        // this pass used to paint at `n.y - 9` was the duplicate bar of the
        // two-bars bug (red above, faithful green below).
    }
    quads
}

#[cfg(test)]
mod anchor_tests {
    use super::*;

    /// Audit 4 p01665 — the generic glow pass consumes `npc_glow::NPC_GLOW_RECORDS`:
    /// every census plan's mask resolves to its `Glow_{mask}` sheet key, and the
    /// dedicated arms (427/426/416/520/541) stay outside the generic pass.
    #[test]
    fn p01665_npc_glow_overlays_consume_the_census() {
        for npc in [
            24u16, 392, 395, 394, 399, 405, 411, 412, 413, 414, 415, 417, 418, 419, 518, 533,
            639, 646, 653, 654, 160, 209, 344, 346, 315, 437, 472,
        ] {
            let plan = crate::npc_glow::body_glow_plan(npc, 0).unwrap();
            let name = npc_glow_sheet_name(plan.mask).expect("census mask has a Glow_ key");
            assert_eq!(name, format!("Glow_{}", plan.mask), "npc {npc}");
        }
        for npc in [427u16, 426, 416, 520, 541, 568, 548] {
            assert!(crate::npc_glow::body_glow_plan(npc, 0).is_none(), "npc {npc}");
        }
    }

    /// W4-d42 rotation census (research/238 §7) — `npc_rotation_allowed` is a
    /// test-only CENSUS of the kinds whose ported machines write `rotation`
    /// (the FindFrame arms / the BloodSquid's hover Aim preset), NOT the
    /// draw gate: the body draw takes the rotated path on `n.rotation != 0.0`
    /// alone (C# `Main.cs:26089` passes `rCurrentNPC.rotation` for every
    /// NPC). The seven IN kinds write rotation and the census admits exactly
    /// those seven. The 25 OUT kinds' ported machines write no tilt (the
    /// unwired 111-119 idle stand-ins included — 594/618/626/627 join with
    /// their axis-wiring commits) and stay OUT of the census.
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_d42_the_rotation_gate_consumes_the_writers() {
        // The FindFrame writers: run the real machine arms.
        for (kind, vx, vy) in [
            (NpcKind::DD2LightningBug, 3.0f32, 1.0f32),
            (NpcKind::Owl, 2.5, 1.0),
        ] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.vx = vx;
            n.vy = vy;
            n.find_frame();
            // The vx*0.1 tilt (`NPC.cs:68753-68754` 578, `:69838` the fairies,
            // `:73684` the Owl).
            assert!(
                (n.rotation - vx * 0.1).abs() < 1e-6,
                "{kind:?}: the machine writes vx*0.1"
            );
            assert!(npc_rotation_allowed(kind), "{kind:?}: the census admits it");
            // The census admits a kind whose machine writes rotation, and
            // non-zero rotation is the draw's rotated-path condition
            // (`n.rotation != 0.0` alone — C# `Main.cs:26089`).
            assert!(n.rotation != 0.0 && npc_rotation_allowed(n.kind));
        }
        // The 593 walker's air tilt (`NPC.cs:75957-75959`: vy > 4 only).
        let mut n = Npc::new(NpcKind::GoldGoldfishWalker, 100.0, 100.0, 1, 0.0);
        n.vy = 5.0;
        n.rotation = 0.2;
        n.find_frame();
        assert!((n.rotation - (0.2 - 5.0 * 0.01)).abs() < 1e-6, "the -= vy*0.01 air tilt");
        assert!(npc_rotation_allowed(NpcKind::GoldGoldfishWalker));
        // Grounded zeroes it (`:75926`).
        n.vy = 0.0;
        n.find_frame();
        assert_eq!(n.rotation, 0.0, "the grounded zero");
        // The 603/609 waterfowl's fly tilt (`NPC.cs:73870`/`:73802`): dry +
        // moving = vx*0.1; wet or standing zeroes it (`:73860`/`:73866`).
        for kind in [NpcKind::Seagull2, NpcKind::Grebe2] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.vx = 2.0;
            n.find_frame();
            assert!((n.rotation - 0.2).abs() < 1e-6, "{kind:?}: the fly tilt");
            assert!(npc_rotation_allowed(kind));
            n.wet = true;
            n.find_frame();
            assert_eq!(n.rotation, 0.0, "{kind:?}: the wet zero");
        }
        // The GoblinShark's spin wrap (`NPC.cs:68463-68475`): the wet arm
        // lerps rotation towards the direction-folded atan2 by /5.
        let mut n = Npc::new(NpcKind::GoblinShark, 100.0, 100.0, 1, 0.0);
        n.wet = true;
        n.vx = 3.0;
        n.vy = 1.0;
        n.find_frame();
        let num43 = (1.0f32).atan2(3.0);
        assert!(
            (n.rotation - num43 / 5.0).abs() < 1e-6,
            "the (rot*4 + atan2)/5 lerp from zero"
        );
        assert!(npc_rotation_allowed(NpcKind::GoblinShark));
        // The BloodSquid's hover Aim writer is witnessed in
        // npc_ai::tests::w4_d42_the_blood_squid_hover_writes_the_aim_tilt
        // (the `HoverParams::BLOOD_SQUID` preset, `NPC.cs:50643-50646`).
        assert!(npc_rotation_allowed(NpcKind::BloodSquid));
        // The 25 OUT kinds: the census refuses them (their ported machines
        // never write a rotation). The census is not a draw gate — a forced
        // rotation on an OUT kind would still take the rotated path, as in
        // C# (Main.cs:26089). 594/618/626/627
        // have C# writers (AI_113/117/118) but their port arms are the
        // unwired `{}` stand-ins — they join with the axis wiring.
        for kind in [
            NpcKind::BartenderUnconscious,
            NpcKind::WalkingAntlion,
            NpcKind::LarvaeAntlion,
            NpcKind::ZombieMerman,
            NpcKind::TorchZombie,
            NpcKind::ArmedTorchZombie,
            NpcKind::Seagull,
            NpcKind::Grebe,
            NpcKind::Rat,
            NpcKind::WaterStrider,
            NpcKind::GoldWaterStrider,
            NpcKind::ExplosiveBunny,
            NpcKind::Turtle,
            NpcKind::TurtleJungle,
            NpcKind::BloodNautilus,
            NpcKind::BloodEelHead,
            NpcKind::BloodEelBody,
            NpcKind::BloodEelTail,
            NpcKind::Gnome,
            NpcKind::SeaTurtle,
            NpcKind::Seahorse,
            NpcKind::GoldSeahorse,
            NpcKind::Dandelion,
            NpcKind::IceMimic,
            NpcKind::BloodMummy,
        ] {
            assert!(!npc_rotation_allowed(kind), "{kind:?}: OUT");
        }
    }

    /// fix12-boss-draw (#38) — the Skeletron head's `update_skeletron`
    /// writes `rotation` in every live state (hover `vx / 15`,
    /// `NPC.cs:22051`; spin/enraged `+= facing * 0.3`, `:22178`/`:22265`),
    /// so the draw gate must admit it (and the Dungeon Guardian, which
    /// rides the same aiStyle-10 machine).
    #[test]
    fn fix12_the_skeletron_head_rotates() {
        for kind in [
            NpcKind::SkeletronHead,
            NpcKind::DungeonGuardian,
            NpcKind::Plantera,
            NpcKind::PlanterasHook,
            NpcKind::PlanterasTentacle,
            NpcKind::EyeOfCthulhu,
            NpcKind::ServantOfCthulhu,
            NpcKind::Retinazer,
            NpcKind::Spazmatism,
        ] {
            assert!(npc_rotation_allowed(kind), "{kind:?}: the head rotates");
            let mut n = bare(kind);
            n.rotation = 0.4;
            assert!(
                n.rotation != 0.0 && npc_rotation_allowed(n.kind),
                "{kind:?}: takes the rotated body path"
            );
        }
    }

    /// fix12-boss-draw (#37) — `FindFrame` case 222 (`NPC.cs:74002-74030`):
    /// `localAI[0] == 1` selects the charge rows 0..3 (`:74004-74015`, the
    /// `frame.Y >= num*4` wrap to row 0), the other ticks the flight rows
    /// 4..11 (`:74017-74029`). The port's `find_frame` arm implements the C#
    /// gate itself (`npc.rs`), so `frame` is ALREADY 0..3 while charging and
    /// the draw samples it verbatim. The old test only wrote `n.frame` and
    /// read it back (a tautology); this drives `find_frame()` itself.
    #[test]
    fn the_queen_bee_draw_samples_the_find_frame_rows_verbatim() {
        // Audit 4 c19983 — the charge sweep: find_frame clamps `>= 4` to row 0.
        let mut n = bare(NpcKind::QueenBee);
        n.local_ai[0] = 1.0;
        for start in 0..12u32 {
            for counter in 0..6u32 {
                n.frame = start;
                n.frame_counter = counter as f32;
                n.find_frame();
                assert!(n.frame < 4, "charge row {start}/{counter} -> {}", n.frame);
            }
        }
        n.frame = 3;
        n.frame_counter = 4.0;
        n.find_frame();
        assert_eq!(n.frame, 0, "the charge wrap: 3 -> 4 clamps to row 0");
        // The flight sweep: rows 4..11 (wraps 12 -> 4, lifts < 4 to 4).
        n.local_ai[0] = 0.0;
        for start in 0..12u32 {
            for counter in 0..12u32 {
                n.frame = start;
                n.frame_counter = counter as f32;
                n.find_frame();
                assert!(
                    (4..12).contains(&n.frame),
                    "flight row {start}/{counter} -> {}",
                    n.frame
                );
            }
        }
        n.frame = 11;
        n.frame_counter = 4.0;
        n.find_frame();
        assert_eq!(n.frame, 4, "the flight wrap: 11 -> 12 back to row 4");
    }

    /// fix12-boss-draw (#39) — the Prime limbs' two-bone chain
    /// (`Main.cs:23219-23261`, the `aiStyle 33..36` block; `BoneArm2` is
    /// drawn with `BoneArm`'s 26x98 source rect at `:23247`): link 0's
    /// 92-step along `(dx − 200·ai[0], dy + 130)`, the half-step advance,
    /// link 1's 60-step along `(dx − 50·ai[0], dy + 80)`, and the
    /// `atan2 − 1.57f` rotations.
    #[test]
    fn fix12_the_prime_limb_bones_step_92_then_60() {
        let mut n = bare(NpcKind::PrimeSaw);
        n.ai[0] = 1.0;
        // NPC_129's box is 52x52: start = (100 + 26 − 5, 100 + 20).
        let links = prime_limb_bones(&n, Some((545.0, 250.0)));
        let (sx, sy) = (121.0f32, 120.0f32);
        let dx0 = 545.0 - sx - 200.0;
        let dy0 = 250.0 - sy + 130.0;
        let s0 = 92.0 / ((dx0 * dx0 + dy0 * dy0) as f64).sqrt() as f32;
        let (x0, y0) = (sx + dx0 * s0, sy + dy0 * s0);
        assert!((links[0].0 - x0).abs() < 1e-3, "x0 {}", links[0].0);
        assert!((links[0].1 - y0).abs() < 1e-3, "y0 {}", links[0].1);
        assert!((links[0].2 - ((dy0 as f64).atan2(dx0 as f64) as f32 - 1.57)).abs() < 1e-6);
        let (ax, ay) = (x0 + dx0 * s0 / 2.0, y0 + dy0 * s0 / 2.0);
        let dx1 = 545.0 - ax - 50.0;
        let dy1 = 250.0 - ay + 80.0;
        let s1 = 60.0 / ((dx1 * dx1 + dy1 * dy1) as f64).sqrt() as f32;
        assert!((links[1].0 - (ax + dx1 * s1)).abs() < 1e-3);
        assert!((links[1].1 - (ay + dy1 * s1)).abs() < 1e-3);
        assert!((links[1].2 - ((dy1 as f64).atan2(dx1 as f64) as f32 - 1.57)).abs() < 1e-6);
        // A missing head keeps the C#'s empty-slot (0, 0) read (no NaN).
        let empty = prime_limb_bones(&n, None);
        assert!(empty.iter().all(|l| l.0.is_finite() && l.1.is_finite()));
        // Audit 4 c19984 — the sheet: `TextureAssets.BoneArm2` =
        // `Images/Arm_Bone_2` (26x98, drawn at `Main.cs:23247` with
        // `BoneArm`'s 26x98 source rect).
        assert!(
            crate::assets::STATIC_SHEET_NAMES.contains(&"Arm_Bone_2"),
            "Arm_Bone_2 must be packed for the Prime limbs' arm-bone chain"
        );
        assert!(
            include_str!("entities.rs").contains("prime_arm: npc_tex(atlas, \"Arm_Bone_2\")"),
            "prime_arm must sample the Arm_Bone_2 sheet"
        );
    }

    /// F459 c2082 (a16-013) — the Skeletron hand's `type == 36` BoneArm
    /// chain (`Main.cs:23129-23177`): link 0 steps 92 px along
    /// `(dx - 200*ai[0], dy + 130)`, the half-step advance, link 1 steps
    /// 60 px along `(dx - 50*ai[0], dy + 80)`, both rotated `atan2 - 1.57`
    /// about the hand; the head centre uses INTEGER halves (`:23134-23135`).
    /// `localAI[3] == 1` selects `BoneArm3` (`:23157-23159`) but the source
    /// rect/origin stay `BoneArm`'s frame (26x98 clips the 28x98 arm3).
    #[test]
    fn f459_the_skeletron_hand_chain_steps_92_then_60() {
        let arm = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 26.0,
            h: 98.0,
        };
        // Retail `Arm_Bone_3` is 28x98 — the C# clips it to BoneArm's 26x98.
        let arm3 = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 28.0,
            h: 98.0,
        };
        let mut n = bare(NpcKind::SkeletronHand);
        n.scale = 1.0;
        n.ai[0] = 1.0;
        // Hand box 52x52: start = (100 + 26 - 5, 100 + 20) = (121, 120).
        let head = Some((300.0f32, 200.0f32, 80, 110));
        let (tex, uv, size, legs) =
            skeletron_hand_chain(&n, Some(&arm), Some(&arm3), head).unwrap();
        assert!(std::ptr::eq(tex, &arm), "localAI[3] 0 samples BoneArm");
        assert!((uv[0] - arm.uv[0]).abs() < 1e-6 && (uv[1] - arm.uv[1]).abs() < 1e-6);
        assert!((uv[2] - arm.uv[2]).abs() < 1e-5 && (uv[3] - arm.uv[3]).abs() < 1e-5);
        assert_eq!(size, [26.0, 98.0]);
        // Head centre = (300 + 40, 200 + 55) = (340, 255) — integer halves.
        let (sx, sy) = (121.0f32, 120.0f32);
        let dx0 = 340.0 - sx - 200.0;
        let dy0 = 255.0 - sy + 130.0;
        let s0 = 92.0 / ((dx0 * dx0 + dy0 * dy0) as f64).sqrt() as f32;
        let (x0, y0) = (sx + dx0 * s0, sy + dy0 * s0);
        assert!((legs[0].0.x - x0).abs() < 1e-3, "x0 {}", legs[0].0.x);
        assert!((legs[0].0.y - y0).abs() < 1e-3, "y0 {}", legs[0].0.y);
        let want0 = (dy0 as f64).atan2(dx0 as f64) as f32 - 1.57;
        assert!((legs[0].1 - want0).abs() < 1e-5);
        let (ax, ay) = (x0 + dx0 * s0 / 2.0, y0 + dy0 * s0 / 2.0);
        let dx1 = 340.0 - ax - 50.0;
        let dy1 = 255.0 - ay + 80.0;
        let s1 = 60.0 / ((dx1 * dx1 + dy1 * dy1) as f64).sqrt() as f32;
        assert!((legs[1].0.x - (ax + dx1 * s1)).abs() < 1e-3);
        assert!((legs[1].0.y - (ay + dy1 * s1)).abs() < 1e-3);
        let want1 = (dy1 as f64).atan2(dx1 as f64) as f32 - 1.57;
        assert!((legs[1].1 - want1).abs() < 1e-5);
        // `localAI[3] == 1` selects BoneArm3, clipped to BoneArm's frame.
        n.local_ai[3] = 1.0;
        let (tex3, uv3, size3, _) =
            skeletron_hand_chain(&n, Some(&arm), Some(&arm3), head).unwrap();
        assert!(std::ptr::eq(tex3, &arm3), "localAI[3] 1 samples BoneArm3");
        assert_eq!(size3, [26.0, 98.0], "origin/size stay BoneArm's 26x98");
        assert!((uv3[2] - 26.0 / 28.0).abs() < 1e-5, "clipped to 26/28 uv");
        assert!((uv3[3] - 1.0).abs() < 1e-5);
        // Unpacked BoneArm3 / missing BoneArm -> no chain draw.
        assert!(skeletron_hand_chain(&n, Some(&arm), None, head).is_none());
        n.local_ai[3] = 0.0;
        assert!(skeletron_hand_chain(&n, None, Some(&arm3), head).is_none());
        // No head keeps the C# default slot (0, 0) with zero halves.
        let (_, _, _, empty) = skeletron_hand_chain(&n, Some(&arm), None, None).unwrap();
        assert!(empty
            .iter()
            .all(|(p, r)| p.x.is_finite() && p.y.is_finite() && r.is_finite()));
    }

    /// Audit 4 c19758-c19761 — `Main.cs:23134-23135`: the type-36 chain reads
    /// `Main.npc[(int)ai[1]]` unconditionally (no kind/hp filter, no
    /// live-head fallback). The port's spawn writes the head's `uid + 1`
    /// into `ai[1]` (`world_sim/npcs.rs`), so the slot resolves by uid only.
    #[test]
    fn c19761_the_skeletron_hand_reads_the_ai1_uid_slot_only() {
        let mut head = bare(NpcKind::SkeletronHead);
        head.uid = 41;
        head.x = 300.0;
        head.y = 200.0;
        head.hp = 0;
        let (hw, hh) = head.size();
        let mut decoy = bare(NpcKind::SkeletronHead);
        decoy.uid = 42;
        decoy.x = 900.0;
        decoy.y = 900.0;
        decoy.hp = decoy.max_hp;
        let mut hand = bare(NpcKind::SkeletronHand);
        hand.ai[1] = 42.0; // uid 41 + 1
        let npcs = [decoy, head];
        // The dead linked head still resolves (C# has no hp gate) and the
        // live decoy in slot 0 is NOT the fallback target.
        let got = skeletron_hand_head(&npcs, &hand);
        assert_eq!(got, (300.0, 200.0, hw as i32, hh as i32));
        // An unresolved id keeps the empty-slot (0, 0) read, no fallback scan.
        hand.ai[1] = 999.0;
        assert_eq!(skeletron_hand_head(&npcs, &hand), (0.0, 0.0, 0, 0));
    }

    /// F459 c2083 (a16-015) and c2085 (a16-218) — the per-kind sheet
    /// selects (the C# `TextureAssets.Npc[type]`, `Main.cs:26089`): the
    /// Leech body/tail draw their own `NPC_118`/`NPC_119` sheets (falling
    /// back to the head only while the sheet is `None`), and the Golem's
    /// right fist draws `NPC_248` separately from the left's `NPC_247`.
    #[test]
    fn f459_leech_and_golem_fist_per_kind_sheets() {
        let head = BgTex { uv: [0.0, 0.0, 0.1, 0.1], w: 18.0, h: 30.0 };
        let body = BgTex { uv: [0.1, 0.0, 0.2, 0.1], w: 18.0, h: 30.0 };
        let tail = BgTex { uv: [0.2, 0.0, 0.3, 0.1], w: 18.0, h: 30.0 };
        let a = NpcAssets {
            leech: Some(head),
            leech_body: Some(body),
            leech_tail: None,
            ..Default::default()
        };
        assert!(std::ptr::eq(
            leech_sheet(&a, NpcKind::LeechHead).unwrap(),
            a.leech.as_ref().unwrap()
        ));
        assert!(std::ptr::eq(
            leech_sheet(&a, NpcKind::LeechBody).unwrap(),
            a.leech_body.as_ref().unwrap()
        ));
        // NPC_119 is packed; a None tail still falls back to the head sheet.
        assert!(std::ptr::eq(
            leech_sheet(&a, NpcKind::LeechTail).unwrap(),
            a.leech.as_ref().unwrap()
        ));
        let a = NpcAssets {
            leech_tail: Some(tail),
            ..a
        };
        assert!(std::ptr::eq(
            leech_sheet(&a, NpcKind::LeechTail).unwrap(),
            a.leech_tail.as_ref().unwrap()
        ));
        let fist_l = BgTex { uv: [0.0, 0.0, 0.1, 0.1], w: 50.0, h: 40.0 };
        let fist_r = BgTex { uv: [0.1, 0.0, 0.2, 0.1], w: 50.0, h: 40.0 };
        let a = NpcAssets {
            golem_fist: Some(fist_l),
            ..Default::default()
        };
        assert!(std::ptr::eq(
            golem_fist_sheet(&a, NpcKind::GolemFistLeft).unwrap(),
            a.golem_fist.as_ref().unwrap()
        ));
        // NPC_248 is packed; a None right fist still falls back to NPC_247.
        assert!(std::ptr::eq(
            golem_fist_sheet(&a, NpcKind::GolemFistRight).unwrap(),
            a.golem_fist.as_ref().unwrap()
        ));
        let a = NpcAssets {
            golem_fist_right: Some(fist_r),
            ..a
        };
        assert!(std::ptr::eq(
            golem_fist_sheet(&a, NpcKind::GolemFistRight).unwrap(),
            a.golem_fist_right.as_ref().unwrap()
        ));
        // The packed retail rows: NPC_118/NPC_578 are in STATIC_SHEET_NAMES;
        // NPC_119/NPC_248/Arm_Bone/Arm_Bone_3 wait on the assets.rs row.
        use crate::assets::STATIC_SHEET_NAMES;
        for name in ["NPC_118", "NPC_578"] {
            assert!(STATIC_SHEET_NAMES.contains(&name), "{name} packed");
        }
    }

    /// fix12-boss-draw (#40) — the Plantera chain walk
    /// (`Main.cs:22805-22831`): 16-px links, the `< 32` tail shrinking to
    /// `(int)remaining − 32 + 16`, and the rotation fixed from the FIRST
    /// vector (the C# never re-aims inside the loop). The body's `netOffset`
    /// joins only the post-step re-aim (`:22827-22828`), so a zero offset is
    /// the old bare-centre walk.
    #[test]
    fn fix12_the_plantera_chain_walks_16px_links() {
        let links = plantera_chain_links((100.0, 100.0), (100.0, 200.0), (0.0, 0.0));
        assert_eq!(links.len(), 6, "five 16-px links plus the 4-px tail");
        for (i, l) in links.iter().take(5).enumerate() {
            assert!((l.0 - 100.0).abs() < 1e-4, "link {i} x");
            assert!((l.1 - (116.0 + 16.0 * i as f32)).abs() < 1e-4, "link {i} y");
            assert!((l.3 - 16.0).abs() < 1e-4, "link {i} height");
        }
        let tail = links[5];
        assert!((tail.1 - 184.0).abs() < 1e-4, "the 20-px tail is (int)20−32+16 = 4");
        assert!((tail.3 - 4.0).abs() < 1e-4);
        let want = (100.0f64).atan2(0.0) as f32 - 1.57;
        assert!(links.iter().all(|l| (l.2 - want).abs() < 1e-6));
        // The offset bends only the links AFTER the first step
        // (`Main.cs:22808` vs `:22827`).
        let off = plantera_chain_links((100.0, 100.0), (100.0, 200.0), (8.0, 0.0));
        assert_eq!(off.len(), links.len());
        assert!((off[0].0 - 100.0).abs() < 1e-4, "link 0 ignores netOffset");
        assert!(off[1].0 > off[0].0 + 1.0, "link 1 leans toward +X");
        assert!((off[0].2 - want).abs() < 1e-6, "the rotation stays the bare-centre one");
        // A degenerate overlap still emits the final C# link: dist 0 ->
        // num9 = -16, scale = -16/0 = -inf, position NaN (skipped at the
        // push, like the NaN quad XNA rasterises nothing for).
        let degen = plantera_chain_links((5.0, 5.0), (5.0, 5.0), (0.0, 0.0));
        assert_eq!(degen.len(), 1, "C# draws the final degenerate link");
        assert!((degen[0].3 - (-16.0)).abs() < 1e-4, "num9 = 0 - 32 + 16");
        assert!(!degen[0].0.is_finite() && !degen[0].1.is_finite());
        // A 5-px tail emits a negative-height final link (num9 = 5-32+16 = -11).
        let short = plantera_chain_links((5.0, 5.0), (5.0, 10.0), (0.0, 0.0));
        assert_eq!(short.len(), 1);
        assert!(short[0].3 < 0.0, "negative num9 tail kept as C# draws it");
    }

    /// fix/player-motion-blur — the entity-snapping invariant: an unrotated
    /// sprite's top-left lands on a WHOLE screen pixel at every zoom, even
    /// with a fractional camera and a fractional world position. The C#
    /// equivalent is the layers' `(int)(Position - Main.screenPosition + …)`
    /// truncation (`PlayerDrawLayers.cs:1907/1939`) over the `(int)`-truncated
    /// `Main.screenPosition` (`Main.cs:62646-62647`) under `PointClamp`
    /// (`Camera.cs:44`, `Main.cs:2774-2784`) — whole pixels + nearest sampling
    /// = pixel-perfect motion. The `(int)` cast truncates toward zero, so
    /// the snap moves the sprite by under one screen pixel per axis.
    #[test]
    fn entity_sprites_snap_to_whole_screen_pixels() {
        let screen = Vec2::new(1280.0, 720.0);
        for zoom in [1.0f32, 1.5, 2.0] {
            for cam in [
                Vec2::new(1000.37, 2000.61),
                Vec2::new(-17.5, 3.25),
                Vec2::new(640.0, 360.0),
            ] {
                let pos = [1234.567f32, 2345.891];
                let snapped = snap_to_screen(pos, cam, zoom, screen);
                let sx = (snapped[0] - cam.x) * zoom + screen.x * 0.5;
                let sy = (snapped[1] - cam.y) * zoom + screen.y * 0.5;
                assert!(
                    (sx - sx.round()).abs() < 1e-3 && (sy - sy.round()).abs() < 1e-3,
                    "zoom {zoom}, cam {cam:?}: snapped screen pos ({sx}, {sy}) must be whole pixels"
                );
                let raw_sx = (pos[0] - cam.x) * zoom + screen.x * 0.5;
                let raw_sy = (pos[1] - cam.y) * zoom + screen.y * 0.5;
                // The C# casts with `(int)` (`PlayerDrawLayers.cs:2617-
                // 2618`), which TRUNCATES toward zero: the snapped screen
                // pixel is `raw.trunc()` and the move is strictly under one
                // screen pixel per axis (not the old half-pixel round).
                assert!(
                    (sx - raw_sx.trunc()).abs() < 1e-3 && (sy - raw_sy.trunc()).abs() < 1e-3,
                    "zoom {zoom}, cam {cam:?}: snapped ({sx}, {sy}) must be trunc({raw_sx}, {raw_sy})"
                );
                assert!(
                    (sx - raw_sx).abs() < 1.0 + 1e-3 && (sy - raw_sy).abs() < 1.0 + 1e-3,
                    "the (int) cast never moves a sprite a full screen pixel"
                );
            }
        }
    }

    /// fix/player-motion-blur — the draw reads the RAW fixed-step player, no
    /// between-tick blend: `Main.DrawPlayers` hands `player.position` to the
    /// renderer (`Main.cs:22298` → `LegacyPlayerRenderer.cs:468-475`, no
    /// `oldPosition` lerp anywhere on that path). The removed
    /// `Player::interpolated` moved the sprite to sub-pixel offsets between
    /// the snapped integer camera steps and re-rasterised the nearest-sampled
    /// art on a shifted grid every frame — the "character smears during any
    /// movement" bug. Pin both ends so the blend cannot silently return.
    #[test]
    fn the_player_draw_has_no_between_tick_interpolation() {
        let draw = include_str!("../app/frame/draw.rs");
        assert!(
            !draw.contains(".interpolated("),
            "draw_region must clone the raw fixed-step player, not blend it"
        );
        let player = include_str!("../player.rs");
        assert!(
            !player.contains("pub fn interpolated"),
            "Player::interpolated was removed — the C# has no render blend"
        );
        let follow = include_str!("../world_sim/player.rs");
        assert!(
            !follow.contains(".interpolated("),
            "the camera follow targets the raw position (Main.cs:62567-62570)"
        );
    }

    /// A bare NPC at the spawn point (the port's test helper).
    fn bare(kind: NpcKind) -> Npc {
        Npc::new(kind, 100.0, 100.0, 1, 0.0)
    }

    /// W4-c8 final — the crawler sheets census witness: all nine
    /// `CRAWLER_SHEETS` ids are packed (the `STATIC_SHEET_NAMES` rows +
    /// the `npc_sheets` chain), each kind's `texture_net_id` maps to its
    /// own sheet (the 375 Hide fold draws NPC_375, not NPC_374), and the
    /// real retail dims divide evenly by the `npcFrameCount` rows (the
    /// `SetFrameSize` integer-division contract — no leftover pixels).
    /// The d35 lazy-load contract (research/113 §10): the C# loads these
    /// per DRAW (`LoadNPC` `Main.cs:60726` ← `SetFrameSize`
    /// `NPC.cs:66663`), never on spawn; the port's eager pack is the
    /// documented superset until the §10.6 per-world NPC page lands.
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c8_final_the_crawler_sheets_are_in_the_union_inventory() {
        // Every sheet id has a STATIC_SHEET_NAMES row (the npc_tex
        // debug_assert's contract — a missing row is a silent no-draw).
        for &id in CRAWLER_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} is packed by load_static_sheets"
            );
        }
        // The kind → sheet mapping: the eight crawlers ride cs_id, the
        // digger its own 375 (the bestiary fold does NOT touch the draw).
        for (kind, id) in [
            (NpcKind::Worm, 357u16),
            (NpcKind::TruffleWorm, 374),
            (NpcKind::TruffleWormDigger, 375),
            (NpcKind::GoldWorm, 448),
            (NpcKind::EnchantedNightcrawler, 484),
            (NpcKind::Grubby, 485),
            (NpcKind::Sluggy, 486),
            (NpcKind::Buggy, 487),
            (NpcKind::Maggot, 606),
        ] {
            assert_eq!(texture_net_id(kind), id, "{kind:?} draws NPC_{id}");
            // E8 merge: the 448/484-487 dups ride D40_SHEETS (the c8
            // CRAWLER_SHEETS keeps the 4 own rows).
            assert!(
                CRAWLER_SHEETS.contains(&(id as u32)) || D40_SHEETS.contains(&(id as u32)),
                "NPC_{id} packed by one of the two consts"
            );
        }
        // The real retail dims (the pinned d35 LZX harness, W4-c8 final
        // measurement) vs the frame-count rows: every sheet's height is
        // an exact multiple of its row count (the SetFrameSize integer
        // division loses nothing here).
        for (id, w, h, rows) in [
            (357u16, 14u32, 16u32, 2u32),
            (374, 38, 144, 4),
            (375, 38, 144, 4),
            (448, 14, 16, 2),
            (484, 18, 20, 2),
            (485, 18, 72, 4),
            (486, 18, 72, 4),
            (487, 18, 72, 4),
            (606, 14, 16, 2),
        ] {
            assert_eq!(npc_rows(id), rows, "NPC_{id} frame count (Main.cs:2047-2119)");
            assert_eq!(h % rows, 0, "NPC_{id} {w}x{h} divides by {rows} rows");
        }
        // The bestiary superset: the eight visible crawlers hold sheet
        // slots; the digger 375 folds onto the TruffleWorm card (Hide).
        for &id in &[357u16, 374, 448, 484, 485, 486, 487, 606] {
            assert!(
                crate::assets::BESTIARY_NPC_SHEET_IDS.contains(&id),
                "NPC_{id} has a bestiary sheet slot"
            );
        }
        assert!(
            !crate::assets::BESTIARY_NPC_SHEET_IDS.contains(&375),
            "375 is Hide — no grid card of its own"
        );
    }

    /// A sheet of the given pixel size, packed into the whole atlas UV
    /// square (what `sky_tex` hands the draw arms).
    fn sheet(w: f32, h: f32) -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        }
    }

    /// W4-d125 draw phase: the dedicated HallowBoss arm is wired — the
    /// Empress draws through `draw_empress` (the Centre anchor, the
    /// GetAlpha 636 tint, the phase-2 halo ring), NOT the generic
    /// pumpkin anchor; the halo sheet is packed; the kind skips the
    /// generic anchor shift (its arm computes its own position).
    #[test]
    fn the_empress_draw_arm_is_wired_with_its_halo() {
        // The halo sheet is in the packing list + the asset field exists.
        assert!(
            crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_188"),
            "Extra_188 (the halo ring) must be packed"
        );
        // fix15 H35 — the wings are packed too (the multi-page atlas).
        assert!(
            crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_159"),
            "Extra_159 (the wings) must be packed"
        );
        assert!(
            crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_187"),
            "Extra_187 (the phase-2 wings) must be packed"
        );
        // J4-1/J4-3 — the arm chains and the shader-pass body copy.
        for name in ["Extra_157", "Extra_158", "Extra_160"] {
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&name),
                "{name} must be packed (J4-1/J4-3)"
            );
        }
        let assets = NpcAssets::default();
        assert!(assets.empress_halo.is_none(), "the empty set guards None");
        assert!(assets.empress_wings.is_none());
        assert!(assets.empress_phase2_wings.is_none());
        assert!(assets.empress_arm_left.is_none());
        assert!(assets.empress_arm_right.is_none());
        assert!(assets.empress_body_shader.is_none());
        // The kind is OUT of the generic-anchor set (the dedicated arm
        // computes its own Centre position, the Deerclops precedent).
        assert!(!uses_generic_anchor(NpcKind::EmpressOfLight));
        // The Lacewing keeps the generic anchor (its afterimage ring is
        // the draw-side remainder, research/309).
        assert!(uses_generic_anchor(NpcKind::PrismaticLacewing));
        // The draw arm's source carries the dedicated call (the wiring
        // canary — a lossy merge that drops it fails here).
        let src = include_str!("entities.rs");
        assert!(src.contains("draw_empress(r, assets, n, &c"), "the arm call");
        assert!(src.contains("empress_halo: npc_tex(atlas, \"Extra_188\")"));
        assert!(src.contains("empress_wings: npc_tex(atlas, \"Extra_159\")"));
        assert!(src.contains("empress_phase2_wings: npc_tex(atlas, \"Extra_187\")"));
        assert!(src.contains("empress_arm_left: npc_tex(atlas, \"Extra_158\")"));
        assert!(src.contains("empress_arm_right: npc_tex(atlas, \"Extra_160\")"));
        assert!(src.contains("empress_body_shader: npc_tex(atlas, \"Extra_157\")"));
        // J4-2/J4-4 canaries: the ghost ring is wired and the halo uses the
        // NPC frame half (halfSize), not the halo sheet's own half.
        assert!(src.contains("ed::hallow_boss_ghost_ring("));
        assert!(src.contains("let half = ed::empress_half_size(tex.w, frame_h, scale);"));
        assert!(src.contains("push_centered(r, pos, hsize, half,"));
    }

    /// fix15 H34/H36 — the sheet/kind mappings the owner's playtest caught:
    /// the Lunatic Cultist draws NPC_439 (not the Vortex tower's NPC_422),
    /// the Dark Mage decodes the 5x9 grid, and every pirate sits on the
    /// centred anchor at the real art row size.
    #[test]
    fn fix15_the_cultist_dark_mage_and_pirate_mappings() {
        // H34: `NPCID.CultistBoss` 439 owns NPC_439 (46x1024 = 16 rows of
        // 46x64, `Main.cs:2047-2119`); the tower's 422 is a different sheet.
        assert_eq!(texture_net_id(NpcKind::AncientCultist), 439);
        assert_eq!(npc_rows(439), 16);
        assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"NPC_439"));
        assert_eq!(NpcKind::AncientCultist.size(), (24.0, 50.0));

        // H36 Dark Mage: 564/565 are 5x9 grids (`Main.cs:24374-24378`).
        assert_eq!(npc_rows(564), 9);
        assert_eq!(npc_rows(565), 9);
        let s = sheet(600.0, 972.0);
        let uv = dark_mage_frame_uv(&s, 0);
        assert!((uv[0] - 0.0).abs() < 1e-5 && (uv[1] - 0.0).abs() < 1e-5);
        assert!((uv[2] - 0.2).abs() < 1e-5, "one of five columns");
        assert!((uv[3] - 1.0 / 9.0).abs() < 1e-5, "one of nine rows");
        // Cell 10 = column 1, row 1 (`frame / 9`, `frame % 9`).
        let uv = dark_mage_frame_uv(&s, 10);
        assert!((uv[0] - 0.2).abs() < 1e-5 && (uv[2] - 0.4).abs() < 1e-5);
        assert!((uv[1] - 1.0 / 9.0).abs() < 1e-5);

        // H36 pirates: the real rows divide 212/213 (16) and 214-216 (20),
        // and the four non-captain kinds now have their own packed sheets.
        assert_eq!(npc_rows(212), 16);
        assert_eq!(npc_rows(213), 16);
        assert_eq!(npc_rows(214), 20);
        assert_eq!(npc_rows(215), 20);
        assert_eq!(npc_rows(216), 20);
        for id in [212u16, 213, 214, 215, 216] {
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&format!("NPC_{id}").as_str()),
                "NPC_{id} must be packed"
            );
        }
        // The centred generic anchor is the C# default draw; the old
        // corner-parked 18x40 box cropped the 40x56 / 60x60 art.
        for kind in [
            NpcKind::PirateDeckhand,
            NpcKind::PirateCaptainsMate,
            NpcKind::PirateArcher,
            NpcKind::PirateCorsair,
            NpcKind::PirateCaptain,
        ] {
            assert!(uses_generic_anchor(kind), "{kind:?} generic anchor");
        }
    }

    /// W4-g12 doc-sweep: the wave-A slimes' `NPC.scale` rows
    /// (`NPC.cs:9017`/`:9566`/`:9750`/`:9890`/`:10801`/`:11384`/`:11394`)
    /// reach `Npc::scale` at construction; IceSlime/UmbrellaSlime keep 1.
    #[test]
    fn w4_g12_the_wave_a_slime_scale_rows_arm_the_ctor() {
        for (kind, want) in [
            (NpcKind::MotherSlime, 1.25f32),
            (NpcKind::DungeonSlime, 1.25),
            (NpcKind::LavaSlime, 1.1),
            (NpcKind::CorruptSlime, 1.1),
            (NpcKind::Crimslime, 1.1),
            (NpcKind::SpikedIceSlime, 1.1),
            (NpcKind::IlluminantSlime, 1.05),
            (NpcKind::IceSlime, 1.0),
            (NpcKind::UmbrellaSlime, 1.0),
        ] {
            assert_eq!(bare(kind).scale, want, "{kind:?} scale");
        }
        // I4-4 — `SetDefaults`' tail multiplies base.width/height by the
        // kind's scale (`NPC.cs:17854-17855`): 36x24 x1.25 = 45x30,
        // 24x18 x1.1 = 26x19.
        assert_eq!(bare(NpcKind::MotherSlime).size(), (45.0, 30.0));
        assert_eq!(bare(NpcKind::LavaSlime).size(), (26.0, 19.0));
    }

    /// W4-g12 doc-sweep: the scaled draw's net anchor. `scaled_anchor`
    /// grows the quad about the frame centre; the generic shift's
    /// `(h - frame_h*scale)/2` term then lands the net top at the C#'s
    /// `pos.Y + height - frame_h*scale + 4` (`Main.cs:25179`/`:25202`, the
    /// generic draw with the `scale` argument; `:25633` carries `gfxOffY`) —
    /// the BlazingWheel composition.
    #[test]
    fn w4_g12_the_scaled_slime_quad_lands_at_the_csharp_anchor() {
        let n = bare(NpcKind::MotherSlime);
        let (w, h) = n.size(); // 45x30, already scaled (36x24 * 1.25) by SetDefaults' tail (NPC.cs:17854-17855)
        // NPC_16: 38x50, 2 rows -> frame 38x25.
        let t = sheet(38.0, 50.0);
        let (_, fh, base_size, base_pos) = scaled_anchor(Some(&t), 2, &n, w, h);
        assert_eq!(fh, 25.0);
        let s = 1.25;
        let size = [base_size[0] * s, base_size[1] * s];
        let pos = [
            base_pos[0] - base_size[0] * (s - 1.0) * 0.5,
            base_pos[1] - base_size[1] * (s - 1.0) * 0.5,
        ];
        assert_eq!(size, [38.0 * s, 25.0 * s]);
        // Compose the generic shift (no nudge for the slimes).
        let shift = generic_anchor_shift_y(&n, h, fh);
        let net_top = pos[1] + shift;
        let want = n.y + h - fh * s + 4.0;
        assert!(
            (net_top - want).abs() < 1e-3,
            "net top {net_top} != C# anchor {want}"
        );
        // The x anchor is C#'s `(float)(width / 2)` (INTEGER division,
        // `Main.cs:25179`): MotherSlime's odd 45-px width floors to 22.
        let net_cx = pos[0] + size[0] * 0.5;
        let half_w = (w as i32 / 2) as f32;
        assert!((net_cx - (n.x + half_w)).abs() < 1e-3);
        assert_eq!(w, 45.0);
        assert_eq!(half_w, 22.0);
        // A scale-1 slime (IceSlime) is unchanged by the new arm.
        let ice = bare(NpcKind::IceSlime);
        let (iw, ih) = ice.size();
        let (_, ifh, ibase, ibase_pos) = scaled_anchor(Some(&t), 2, &ice, iw, ih);
        let is = ice.scale;
        let isize = [ibase[0] * is, ibase[1] * is];
        let ipos = [
            ibase_pos[0] - ibase[0] * (is - 1.0) * 0.5,
            ibase_pos[1] - ibase[1] * (is - 1.0) * 0.5,
        ];
        assert_eq!(isize, [38.0, 25.0]);
        assert!(
            ((ipos[1] + generic_anchor_shift_y(&ice, ih, ifh)) - (ice.y + ih - 25.0 + 4.0))
                .abs()
                < 1e-3
        );
    }

    /// The nine 🟡 M4-NPC display rows' arithmetic: every one of these
    /// strips must divide into `Main.npcFrameCount[type]` whole rows, which
    /// is how each arm's row count was chosen. The sizes are the real
    /// `assets/Content/Images/NPC_*.xnb` dimensions, so a wrong divisor
    /// shows up as a fractional row here instead of a squashed sprite in
    /// game. (`npcFrameCount` values are `Main.cs:2047-2119`.)
    #[test]
    fn the_boss_strips_divide_into_their_vanilla_rows() {
        // (kind, sheet w, sheet h, npcFrameCount[type], the arm)
        let cases: &[(NpcKind, f32, f32, u32)] = &[
            (NpcKind::EyeOfCthulhu, 110.0, 996.0, 6),      // NPC_4
            (NpcKind::Retinazer, 110.0, 1200.0, 6),        // NPC_125
            (NpcKind::Spazmatism, 110.0, 1200.0, 6),       // NPC_126
            (NpcKind::QueenBee, 172.0, 1824.0, 12),        // NPC_222
            (NpcKind::SkeletronHead, 114.0, 264.0, 2),     // NPC_35
            (NpcKind::WallOfFlesh, 142.0, 212.0, 2),       // NPC_113
            (NpcKind::WallOfFleshEye, 130.0, 212.0, 2),    // NPC_114
            (NpcKind::Plantera, 116.0, 1232.0, 8),         // NPC_262
            (NpcKind::BrainOfCthulhu, 200.0, 1456.0, 8),   // NPC_266
            (NpcKind::KingSlime, 174.0, 720.0, 6),         // NPC_50
            (NpcKind::PrimeSaw, 38.0, 156.0, 2),           // NPC_129
            (NpcKind::PrimeVice, 40.0, 140.0, 2),          // NPC_130
            (NpcKind::PrimeCannon, 38.0, 76.0, 1),         // NPC_128
            (NpcKind::PrimeLaser, 40.0, 62.0, 1),          // NPC_131
            (NpcKind::GrayGrunt, 40.0, 432.0, 9),          // NPC_385
            (NpcKind::Zombie, 38.0, 144.0, 3),             // NPC_3
            (NpcKind::StardustTower, 174.0, 364.0, 1),     // NPC_493
            (NpcKind::NebulaTower, 174.0, 364.0, 1),       // NPC_507
            (NpcKind::SolarTower, 174.0, 364.0, 1),        // NPC_517
        ];
        for &(kind, w, h, rows) in cases {
            let t = sheet(w, h);
            let npc = bare(kind);
            let (tex, fh, size, _) = boss_draw(Some(&t), rows, &npc, 20.0, 40.0);
            assert!(tex.is_some());
            assert_eq!(
                fh,
                h / rows as f32,
                "{kind:?}: {h} px over {rows} rows must be a whole row"
            );
            assert_eq!(size, [w, fh], "{kind:?}: the frame keeps the sheet width");
            // And the strip the machine walks never leaves those rows.
            assert!(fh.fract() == 0.0, "{kind:?}: a fractional row means a wrong divisor");
        }
    }

    /// W4-d35 sheets phase: the 21 packed strips divide into their
    /// `Main.npcFrameCount[type]` rows (`Main.cs:2047-2119`) — the real
    /// `.xnb` dims measured by the c4 LZX harness (`tools/_d35_dims.js`).
    /// A wrong divisor shows as a fractional row here, a squashed sprite
    /// in game (the boss-strips test's shape).
    #[test]
    fn the_d35_strips_divide_into_their_vanilla_rows() {
        // (kind, sheet w, sheet h, npcFrameCount[type])
        let cases: &[(NpcKind, f32, f32, u32)] = &[
            (NpcKind::GoblinScout, 40.0, 896.0, 16),   // NPC_73
            (NpcKind::Bird, 30.0, 120.0, 5),           // NPC_74
            (NpcKind::Pixie, 54.0, 136.0, 4),          // NPC_75
            (NpcKind::ArmoredSkeleton, 40.0, 840.0, 15), // NPC_77
            (NpcKind::Mummy, 40.0, 896.0, 16),         // NPC_78
            (NpcKind::Wraith, 26.0, 200.0, 4),         // NPC_82
            (NpcKind::CursedHammer, 82.0, 492.0, 6),   // NPC_83
            (NpcKind::GiantBat, 44.0, 128.0, 4),       // NPC_93
            (NpcKind::Corruptor, 64.0, 282.0, 3),      // NPC_94
            (NpcKind::DiggerHead, 30.0, 48.0, 1),      // NPC_95
            (NpcKind::DiggerBody, 30.0, 48.0, 1),      // NPC_96
            (NpcKind::DiggerTail, 30.0, 48.0, 1),      // NPC_97
            (NpcKind::SeekerHead, 34.0, 48.0, 1),      // NPC_98
            (NpcKind::SeekerBody, 34.0, 48.0, 1),      // NPC_99
            (NpcKind::SeekerTail, 34.0, 48.0, 1),      // NPC_100
            (NpcKind::Clinger, 62.0, 210.0, 5),        // NPC_101
            (NpcKind::AnglerFish, 48.0, 168.0, 6),     // NPC_102
            (NpcKind::VileSpit, 16.0, 16.0, 1),        // NPC_112
            (NpcKind::TheHungryII, 110.0, 300.0, 6),   // NPC_116
            (NpcKind::Slimer, 90.0, 168.0, 4),         // NPC_121
            (NpcKind::IlluminantBat, 44.0, 128.0, 4),  // NPC_137
        ];
        for &(kind, w, h, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
            assert!(D35_SHEETS.contains(&(net as u32)), "{kind:?} packed");
            let t = sheet(w, h);
            let npc = bare(kind);
            let (tex, fh, size, _) = generic_anchor(Some(&t), rows, &npc, 20.0, 40.0);
            assert!(tex.is_some());
            assert_eq!(fh, h / rows as f32, "{kind:?}: whole rows");
            assert_eq!(size, [w, fh], "{kind:?}: the frame keeps the sheet width");
            assert!(fh.fract() == 0.0, "{kind:?}: a fractional row means a wrong divisor");
        }
        // The 12 deferred kinds stay OUT of the packing list (the wyvern
        // precedent): their draw arms ask npc_sheet, get None, and skip.
        for id in [79u32, 80, 84, 85, 86, 103, 104, 109, 110, 120, 122, 140] {
            assert!(!D35_SHEETS.contains(&id), "NPC_{id} must stay deferred");
        }
    }

    /// W4-d125 sheets phase: the Empress + Lacewing strips divide into
    /// their vanilla rows over the REAL .xnb dims (the pinned LZX harness,
    /// `tools/_d125_sheets_measure.js`: NPC_636 166x352, NPC_661 24x72),
    /// both sheets are packed (`D125_SHEETS` + `STATIC_SHEET_NAMES`), the
    /// bestiary order table carries both slots, and the row height is
    /// `SetFrameSize`'s integer division (the d35 packing-audit shape).
    #[test]
    fn the_d125_strips_divide_into_their_vanilla_rows() {
        // (kind, sheet w, sheet h, npcFrameCount[type]) — Main.cs:2047-2119
        // (636 = 2) / :2047-2119 (661 = 3).
        let cases: &[(NpcKind, f32, f32, u32)] = &[
            (NpcKind::EmpressOfLight, 166.0, 352.0, 2),   // NPC_636
            (NpcKind::PrismaticLacewing, 24.0, 72.0, 3),  // NPC_661
        ];
        for &(kind, w, h, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
            // This is the D125 wave, not d35's roster.
            assert!(D125_SHEETS.contains(&(net as u32)), "{kind:?} packed");
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&format!("NPC_{net}").as_str()),
                "NPC_{net} is asked for by npc_sheet but never packed"
            );
            assert!(
                crate::assets::BESTIARY_NPC_SHEET_IDS.contains(&net),
                "NPC_{net} has no bestiary sheet slot"
            );
            // `NPC.SetFrameSize` (`NPC.cs:67525-67533`): the row height is
            // the INTEGER `Height() / npcFrameCount[type]` — the anchor seam
            // (`vanilla_row_h`) every d125 kind's arm rides.
            let t = sheet(w, h);
            let fh = vanilla_row_h(&t, rows);
            assert_eq!(fh, h / rows as f32, "{kind:?}: whole rows");
            assert!(fh.fract() == 0.0, "{kind:?}: a fractional row means a wrong divisor");
            // NPC_661 (the Lacewing) is the afterglow block's pumpkin arm
            // (`Main.cs:23609` member, `pumpkin_moon_draw`); the Empress
            // draws through `draw_empress`, whose body rect is the same
            // `SetFrameSize` row (`Main.cs:26632`) — no generic_anchor
            // binding here (the old copy was shadowed/dead).
            if kind == NpcKind::PrismaticLacewing {
                let npc = bare(kind);
                let (tex, p_fh, size, _) = pumpkin_moon_draw(Some(&t), rows, &npc, 100.0, 100.0);
                assert!(tex.is_some());
                assert_eq!(p_fh, fh, "{kind:?}: the draw row matches the frame row");
                assert_eq!(size, [w, fh], "{kind:?}: the frame keeps the sheet width");
            }
        }
        // The d125 roster is the two packed kinds; the 12 deferred ids are a
        // D35_SHEET affair and stay out of the D125 list (this block used to
        // re-check D35_SHEETS verbatim from the d35 test).
        assert_eq!(D125_SHEETS.len(), 2, "D125_SHEETS is the 636/661 pair");
        assert!(D125_SHEETS.contains(&636) && D125_SHEETS.contains(&661));
        // …and the two d125 sheets never leak onto the d35 roster.
        for id in [636u32, 661] {
            assert!(!D35_SHEETS.contains(&id), "NPC_{id} is a d125, not d35, sheet");
        }
    }

    #[test]
    fn the_family_rows_match_between_the_draw_and_the_machine() {
        // The draw arm slices the sheet by its own row literal and `FindFrame`
        // walks `npc_rows(texture_net_id(kind))`; a drift between the two shows
        // as a strip that only animates its first few rows. (396 is the 3x3
        // grid: the generic path divides by `Main.npcFrameCount[396]` = 1.)
        let cases: &[(NpcKind, u32)] = &[
            (NpcKind::StardustWormHead, 1),
            (NpcKind::StardustCellBig, 4),
            (NpcKind::StardustCellSmall, 2),
            (NpcKind::StardustJellyfishBig, 5),
            (NpcKind::StardustSpiderBig, 11),
            (NpcKind::StardustSpiderSmall, 5),
            (NpcKind::StardustSoldier, 11),
            (NpcKind::SolarCrawltipedeHead, 1),
            (NpcKind::SolarCrawltipedeBody, 1),
            (NpcKind::SolarCrawltipedeTail, 1),
            (NpcKind::SolarDrakomire, 10),
            (NpcKind::SolarDrakomireRider, 10),
            (NpcKind::SolarSroller, 15),
            (NpcKind::SolarCorite, 8),
            (NpcKind::SolarSelenian, 17),
            (NpcKind::NebulaFloater, 6),
            (NpcKind::BrainSuckler, 6),
            (NpcKind::NebulaBeast, 12),
            (NpcKind::Predictor, 12),
            (NpcKind::VortexRifleman, 13),
            (NpcKind::VortexHunter, 15),
            (NpcKind::VortexAlien, 9),
            (NpcKind::VortexHeadcrab, 5),
            (NpcKind::VortexSoldier, 10),
            (NpcKind::SolarSpearman, 10),
            (NpcKind::MoonLordHead, 1),
            (NpcKind::MoonLordHand, 4),
            (NpcKind::MoonLordCore, 5),
            (NpcKind::MoonLordFreeEye, 4),
            (NpcKind::MoonLordLeechBlob, 1),
        ];
        for &(kind, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
        }
    }

    #[test]
    fn the_frost_rows_match_between_the_draw_and_the_machine() {
        // The Frost Moon family (`S1-F-13c` slice B): each of the eight draws
        // its own `NPC_<id>` sheet (`FROST_SHEETS`), and `FindFrame` walks
        // `npc_rows(texture_net_id(kind))` — the same drift check as the
        // pillar family above, over the `Main.npcFrameCount` rows
        // (`Main.cs:2047-2119`): 345→6, 346→9, 347→8, 348→9, 349→8, 350→20,
        // 351→10, 352→6.
        let cases: &[(NpcKind, u32)] = &[
            (NpcKind::IceQueen, 6),
            (NpcKind::SantaNK1, 9),
            (NpcKind::ElfCopter, 8),
            (NpcKind::Nutcracker, 9),
            (NpcKind::NutcrackerSpinning, 8),
            (NpcKind::ElfArcher, 20),
            (NpcKind::Krampus, 10),
            (NpcKind::Flocko, 6),
        ];
        for &(kind, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(net, kind.to_u16(), "{kind:?} draws its own sheet");
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
            assert!(
                FROST_SHEETS.contains(&(net as u32)),
                "{kind:?}: NPC_{net} has no by-net-id sheet row"
            );
        }
        // Every frost sheet the draw asks for is packed into the atlas —
        // the M4-NPC-3v audit, frost edition.
        use crate::assets::STATIC_SHEET_NAMES;
        for &id in FROST_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
    }

    /// W4-d40 sheets phase: the 56 kinds' `texture_net_id` routes to
    /// their OWN vanilla id (the Hide-fold/no-entry kinds via the explicit
    /// rows, the own-entry kinds via the wildcard), and `npc_rows` gives
    /// the `Main.npcFrameCount[type]` count (`Main.cs:2047-2119`, verified
    /// == NPC_FRAME_COUNT verbatim). A drift shows as a strip that only
    /// animates its first few rows (the family-rows test's shape).
    #[test]
    fn the_d40_rows_match_between_the_draw_and_the_machine() {
        let cases: &[(NpcKind, u16, u32)] = &[
            (NpcKind::ArmedZombie, 430, 7),
            (NpcKind::ArmedZombieEskimo, 431, 7),
            (NpcKind::ArmedZombiePincussion, 432, 7),
            (NpcKind::ArmedZombieSlimed, 433, 7),
            (NpcKind::ArmedZombieSwamp, 434, 7),
            (NpcKind::ArmedZombieTwiggy, 435, 7),
            (NpcKind::ArmedZombieCenx, 436, 7),
            (NpcKind::CultistTablet, 437, 4),
            (NpcKind::CultistDevote, 438, 4),
            (NpcKind::CultistBossClone, 440, 16),
            (NpcKind::GoldBird, 442, 5),
            (NpcKind::GoldBunny, 443, 7),
            (NpcKind::GoldButterfly, 444, 3),
            (NpcKind::GoldFrog, 445, 13),
            (NpcKind::GoldGrasshopper, 446, 2),
            (NpcKind::GoldMouse, 447, 6),
            (NpcKind::GoldWorm, 448, 2),
            (NpcKind::BoneThrowingSkeleton, 449, 19),
            (NpcKind::BoneThrowingSkeleton2, 450, 19),
            (NpcKind::BoneThrowingSkeleton3, 451, 19),
            (NpcKind::BoneThrowingSkeleton4, 452, 20),
            (NpcKind::SkeletonMerchant, 453, 26),
            (NpcKind::CultistDragonHead, 454, 3),
            (NpcKind::CultistDragonBody1, 455, 1),
            (NpcKind::CultistDragonBody2, 456, 1),
            (NpcKind::CultistDragonBody3, 457, 1),
            (NpcKind::CultistDragonBody4, 458, 1),
            (NpcKind::CultistDragonTail, 459, 1),
            (NpcKind::Butcher, 460, 16),
            (NpcKind::CreatureFromTheDeep, 461, 21),
            (NpcKind::Fritz, 462, 9),
            (NpcKind::Nailhead, 463, 16),
            (NpcKind::CrimsonBunny, 464, 7),
            (NpcKind::Psycho, 466, 18),
            (NpcKind::DeadlySphere, 467, 13),
            (NpcKind::DrManFly, 468, 20),
            (NpcKind::ThePossessed, 469, 12),
            (NpcKind::CrimsonPenguin, 470, 12),
            (NpcKind::ShadowFlameApparition, 472, 6),
            (NpcKind::BigMimicCorruption, 473, 14),
            (NpcKind::BigMimicCrimson, 474, 14),
            (NpcKind::BigMimicHallow, 475, 14),
            (NpcKind::BigMimicJungle, 476, 14),
            (NpcKind::Mothron, 477, 6),
            (NpcKind::MothronEgg, 478, 1),
            (NpcKind::MothronSpawn, 479, 3),
            (NpcKind::Medusa, 480, 25),
            (NpcKind::GreekSkeleton, 481, 19),
            (NpcKind::GraniteGolem, 482, 20),
            (NpcKind::GraniteFlyer, 483, 22),
            (NpcKind::EnchantedNightcrawler, 484, 2),
            (NpcKind::Grubby, 485, 4),
            (NpcKind::Sluggy, 486, 4),
            (NpcKind::Buggy, 487, 4),
            (NpcKind::TargetDummy, 488, 11),
        ];
        for &(kind, id, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(net, id, "{kind:?} draws its own NPC_{id} sheet");
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
        }
    }

    /// W4-d40 sheets phase: the 35 measured strips (the other 20 D40 kinds are
    /// covered by `every_sheet_a_draw_arm_asks_for_is_packed` and the row
    /// counts test) divide into their
    /// `Main.npcFrameCount[type]` rows (`Main.cs:2047-2119`) — the real
    /// `.xnb` dims measured by the c4 LZX harness (`tools/_d40_dims.js`).
    /// `pumpkin_moon_draw` uses `vanilla_row_h` (INTEGER division, the
    /// `NPC.SetFrameSize` form `NPC.cs:67525-67533`), so even the non-dividing
    /// NPC_444 (74/3) loses the leftover 2 px at the bottom instead of
    /// bleeding them into the last frame. A wrong divisor shows as a
    /// fractional row here, a squashed sprite in game.
    #[test]
    fn the_d40_strips_divide_into_their_vanilla_rows() {
        // (kind, sheet w, sheet h, npcFrameCount[type])
        let cases: &[(NpcKind, f32, f32, u32)] = &[
            (NpcKind::ArmedZombie, 88.0, 476.0, 7), // NPC_430
            (NpcKind::ArmedZombieEskimo, 88.0, 476.0, 7), // NPC_431
            (NpcKind::ArmedZombiePincussion, 88.0, 476.0, 7), // NPC_432
            (NpcKind::ArmedZombieSlimed, 88.0, 476.0, 7), // NPC_433
            (NpcKind::ArmedZombieSwamp, 88.0, 476.0, 7), // NPC_434
            (NpcKind::ArmedZombieTwiggy, 88.0, 476.0, 7), // NPC_435
            (NpcKind::ArmedZombieCenx, 88.0, 476.0, 7), // NPC_436
            (NpcKind::CultistTablet, 66.0, 384.0, 4), // NPC_437
            (NpcKind::CultistDevote, 40.0, 216.0, 4), // NPC_438
            (NpcKind::GoldBird, 30.0, 120.0, 5), // NPC_442
            (NpcKind::GoldBunny, 48.0, 280.0, 7), // NPC_443
            (NpcKind::GoldButterfly, 24.0, 74.0, 3), // NPC_444
            (NpcKind::GoldFrog, 26.0, 286.0, 13), // NPC_445
            (NpcKind::GoldGrasshopper, 18.0, 24.0, 2), // NPC_446
            (NpcKind::GoldMouse, 20.0, 96.0, 6), // NPC_447
            (NpcKind::GoldWorm, 14.0, 16.0, 2), // NPC_448
            (NpcKind::CultistDragonHead, 80.0, 312.0, 3), // NPC_454
            (NpcKind::CultistDragonBody1, 80.0, 104.0, 1), // NPC_455
            (NpcKind::CultistDragonBody2, 80.0, 104.0, 1), // NPC_456
            (NpcKind::CultistDragonBody3, 80.0, 104.0, 1), // NPC_457
            (NpcKind::CultistDragonBody4, 80.0, 104.0, 1), // NPC_458
            (NpcKind::CultistDragonTail, 80.0, 104.0, 1), // NPC_459
            (NpcKind::Fritz, 34.0, 342.0, 9), // NPC_462
            (NpcKind::Nailhead, 32.0, 800.0, 16), // NPC_463
            (NpcKind::CrimsonBunny, 34.0, 280.0, 7), // NPC_464
            (NpcKind::ThePossessed, 52.0, 720.0, 12), // NPC_469
            (NpcKind::CrimsonPenguin, 28.0, 504.0, 12), // NPC_470
            (NpcKind::ShadowFlameApparition, 52.0, 252.0, 6), // NPC_472
            (NpcKind::MothronEgg, 38.0, 42.0, 1), // NPC_478
            (NpcKind::GraniteGolem, 48.0, 1120.0, 20), // NPC_482
            (NpcKind::EnchantedNightcrawler, 18.0, 20.0, 2), // NPC_484
            (NpcKind::Grubby, 18.0, 72.0, 4), // NPC_485
            (NpcKind::Sluggy, 18.0, 72.0, 4), // NPC_486
            (NpcKind::Buggy, 18.0, 72.0, 4), // NPC_487
            (NpcKind::TargetDummy, 32.0, 550.0, 11), // NPC_488
        ];
        for &(kind, w, h, rows) in cases {
            let net = texture_net_id(kind);
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
            assert!(D40_SHEETS.contains(&(net as u32)), "{kind:?} packed");
            let t = sheet(w, h);
            let npc = bare(kind);
            let (tex, fh, size, _) = pumpkin_moon_draw(Some(&t), rows, &npc, 20.0, 40.0);
            assert!(tex.is_some());
            // SetFrameSize integer division: the row is floor(h / rows).
            assert_eq!(fh, (h as i32 / rows as i32) as f32, "{kind:?}: integer row");
            assert_eq!(size, [w, fh], "{kind:?}: the frame keeps the sheet width");
        }
        // Audit 4 c19995 — the 20 formerly deferred kinds are packed now
        // (multi-page atlas; their sheets ride STATIC_SHEET_NAMES), so their
        // draw arms resolve `npc_sheet(texture_net_id(kind))` like the rest.
        for id in [440u32, 449u32, 450u32, 451u32, 452u32, 453u32, 460u32, 461u32, 466u32, 467u32, 468u32, 473u32, 474u32, 475u32, 476u32, 477u32, 479u32, 480u32, 481u32, 483u32] {
            assert!(D40_SHEETS.contains(&id), "NPC_{id} must be packed");
            let name = format!("NPC_{id}");
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} must be packed by load_static_sheets"
            );
        }
    }

    #[test]
    fn the_packing_list_has_no_duplicate_sheets() {
        // A duplicate would just be decoded twice and packed twice — a silent
        // atlas bloat, and a sign the list is drifting.
        use crate::assets::STATIC_SHEET_NAMES;
        let mut seen = std::collections::BTreeSet::new();
        let mut dups: Vec<&str> = Vec::new();
        for name in STATIC_SHEET_NAMES {
            if !seen.insert(*name) {
                dups.push(name);
            }
        }
        assert!(dups.is_empty(), "duplicate sheet names: {dups:?}");
    }

    #[test]
    fn every_sheet_a_draw_arm_asks_for_is_packed() {
        // The M4-NPC-3v bug: `NpcAssets::npc_sheets` is built from the atlas by
        // name, and `load_static_sheets`' list was missing `NPC_396-429`/`518`,
        // so the whole lunar family silently drew nothing — the unit tests
        // fabricated their own `BgTex` and could not see it. This audit pins
        // the names the draw arms ask `sky_tex` for to the packing list.
        use crate::assets::STATIC_SHEET_NAMES;
        let packed = |name: &str| STATIC_SHEET_NAMES.contains(&name);
        for &id in PILLAR_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        // W4-d35 sheets phase: the 21 packed kinds' draw arms ask
        // `npc_sheet(id)` too — the same audit (the deferred 12 are NOT in
        // D35_SHEETS, so their None-returning arms stay out of this check).
        for &id in D35_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        for name in [
            ML_TORSO_SHEET,
            ML_CORE_PLATE_SHEET,
            ML_HAND_BASE_SHEET,
            ML_EYE_SHEET,
            ML_CORE_ARM_SHEET,
            ML_HAND_ARM_SHEET,
            ML_HEAD_FACE_SHEET,
            ML_CONNECTOR25_SHEET,
            ML_CONNECTOR26_SHEET,
            ML_CONNECTOR29_SHEET,
            NINJA_SHEET,
            QUEEN_SLIME_WINGS_SHEET,
        ] {
            assert!(packed(name), "{name} is asked for by the boss draw arms");
        }
        // W4-c6 style-59 wiring: the blade's draw arm asks `npc_sheet(328)`
        // — the packing list must carry it (the M4-NPC-3v audit, blade
        // edition).
        for &id in PUMPKING_BLADE_SHEET {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        // The blade's chain-draw sheet (`Main.cs:23121`).
        assert!(
            packed("PumpkingArm"),
            "PumpkingArm is asked for by the blade's chain draw but never packed"
        );
        // W4-d115 wiring round: `make_player_assets` asks `Acc_Neck_{1..14}`
        // for the neck layer (AssetInitializer.cs:223-226, ArmorIDs.Neck.Count
        // = 15 with slot 0 the empty file-less index).
        for slot in 1..crate::id_tables::ARMOR_NECK_COUNT {
            let name = format!("Acc_Neck_{slot}");
            assert!(packed(&name), "{name} is asked for by the neck layer but never packed");
        }
        // Every lunar kind must resolve to a sheet the pillar set carries —
        // `npc_sheet(texture_net_id(kind))` is the draw's only source.
        // W4-d40: enumerate the lunar KINDS by name. `NpcKind::from_u16`
        // decodes the port's PROTOCOL table, where 396..399 are the
        // HellArmoredBones family (`npc/data.rs:926`), so a 396..=429 sweep
        // routed the hell knights through the pillar audit and missed every
        // lunar mob. The lunar band's sheets are vanilla types 396-429.
        for kind in [
            NpcKind::MoonLordHead,
            NpcKind::MoonLordHand,
            NpcKind::MoonLordCore,
            NpcKind::MoonLordFreeEye,
            NpcKind::MoonLordLeechBlob,
            NpcKind::StardustWormHead,
            NpcKind::StardustCellBig,
            NpcKind::StardustCellSmall,
            NpcKind::StardustJellyfishBig,
            NpcKind::StardustSpiderBig,
            NpcKind::StardustSpiderSmall,
            NpcKind::StardustSoldier,
            NpcKind::SolarCrawltipedeHead,
            NpcKind::SolarCrawltipedeBody,
            NpcKind::SolarCrawltipedeTail,
            NpcKind::SolarDrakomire,
            NpcKind::SolarDrakomireRider,
            NpcKind::SolarSroller,
            NpcKind::SolarCorite,
            NpcKind::SolarSelenian,
            NpcKind::SolarSpearman,
            NpcKind::NebulaFloater,
            NpcKind::BrainSuckler,
            NpcKind::NebulaBeast,
            NpcKind::Predictor,
            NpcKind::VortexRifleman,
            NpcKind::VortexHunter,
            NpcKind::VortexAlien,
            NpcKind::VortexHeadcrab,
            NpcKind::VortexSoldier,
        ] {
            let tex_id = texture_net_id(kind);
            assert!(
                PILLAR_SHEETS.contains(&(tex_id as u32)),
                "{kind:?} draws from NPC_{tex_id}, outside PILLAR_SHEETS"
            );
        }
        // W4-d40 sheets phase + audit 4 c19995: all 55 D40 kinds' draw arms
        // ask `npc_sheet(texture_net_id(kind))` too — the same audit (the
        // formerly deferred 20 are in D40_SHEETS now).
        for &id in D40_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        // W4-f42 — the sandstorm debris + desert family: every kind's draw
        // sheet must be packed (the same M4-NPC-3v guard).
        for &id in DESERT_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        // S1-D-3ff d39 wave 1 — the critter band's sheets are packed too
        // (the M4-NPC-3v audit, critter edition).
        for &id in CRITTER_SHEETS {
            let name = format!("NPC_{id}");
            assert!(
                packed(&name),
                "{name} is asked for by `npc_sheet({id})` but never packed"
            );
        }
        for kind in [
            NpcKind::Tumbleweed,
            NpcKind::Vulture,
            NpcKind::Antlion,
            NpcKind::Mummy,
            NpcKind::DarkMummy,
            NpcKind::BloodMummy,
            NpcKind::LightMummy,
            NpcKind::WalkingAntlion,
            NpcKind::FlyingAntlion,
        ] {
            let tex_id = texture_net_id(kind);
            assert!(
                DESERT_SHEETS.contains(&(tex_id as u32)),
                "{kind:?} draws from NPC_{tex_id}, outside DESERT_SHEETS"
            );
        }
    }

    #[test]
    fn the_moon_lord_parts_draw_from_their_own_origins() {
        // The hand (`Main.cs:25331-25412`): body at the NPC's CENTRE from the
        // origin `(120, 180)`, mirrored to `(width - 120, 180)` for the left
        // hand (`ai[2] != 0`). `NPC_397` is 246 px wide, four rows tall.
        let hand_tex = sheet(246.0, 1088.0);
        let mut hand = bare(NpcKind::MoonLordHand);
        let (cx, cy) = hand.center();
        let (_, fh, size, pos) = ml_origin_draw(Some(&hand_tex), 4, &hand, 0.0, 0.0, [120.0, 180.0]);
        assert_eq!(fh, 272.0, "the hand's row height");
        assert_eq!(size, [246.0, 272.0]);
        assert_eq!(pos, [cx - 120.0, cy - 180.0], "the origin, not the frame centre");
        // The left hand mirrors the origin about the sheet's width.
        hand.ai[2] = 1.0;
        let (_, _, _, pos_l) = ml_origin_draw(Some(&hand_tex), 4, &hand, 0.0, 0.0, [120.0, 180.0]);
        assert_eq!(pos_l, [cx - 126.0, cy - 180.0], "(246 - 120, 180)");

        // The free eye (`Main.cs:25519-25606`): origin `(40, 40)` on an 78x120
        // row — 20 px above the frame centre the generic anchor would use.
        let eye_tex = sheet(78.0, 480.0);
        let eye = bare(NpcKind::MoonLordFreeEye);
        let (ecx, ecy) = eye.center();
        let (_, efh, esize, epos) = ml_origin_draw(Some(&eye_tex), 4, &eye, 0.0, 0.0, [40.0, 40.0]);
        assert_eq!(efh, 120.0);
        assert_eq!(esize, [78.0, 120.0]);
        assert_eq!(epos, [ecx - 40.0, ecy - 40.0]);
        assert_eq!(epos[1], ecy - 40.0);

        // The core's extras (`Main.cs:25326-25328`): two torso halves from
        // `(w, 278)` and `(0, 278)` (the second flipped) plus the inner plate
        // from `(112, 101)`.
        let torso = sheet(300.0, 400.0);
        let plate = sheet(200.0, 200.0);
        let core = bare(NpcKind::MoonLordCore);
        let (ccx, ccy) = core.center();
        let parts = ml_extra_parts(&core, Some(torso), Some(plate), None);
        assert_eq!(parts.len(), 3, "two torso halves plus the plate");
        assert_eq!(parts[0].1, [ccx - 300.0, ccy - 278.0], "the right half");
        assert!(!parts[0].3, "drawn unflipped");
        assert_eq!(parts[1].1, [ccx, ccy - 278.0], "the left half mirrors at x = 0");
        assert!(parts[1].3, "the second half is FlipHorizontally");
        assert_eq!(parts[2].1, [ccx - 112.0, ccy - 101.0], "the inner plate");
        assert!(!parts[2].3);

        // The hand's base plate (`Main.cs:25379-25384`) from `(26, 42)`, the
        // origin mirrored on the left hand and the sprite flipped with the
        // body.
        let base = sheet(120.0, 120.0);
        let mut hb = bare(NpcKind::MoonLordHand);
        let (hx, hy) = hb.center();
        let parts = ml_extra_parts(&hb, None, None, Some(base));
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].1, [hx - 26.0, hy - 42.0]);
        hb.ai[2] = 1.0;
        let parts = ml_extra_parts(&hb, None, None, Some(base));
        assert_eq!(parts[0].1, [hx - 94.0, hy - 42.0], "(120 - 26, 42)");
    }

    /// W4-c6 style-59 — the blade's chain geometry (`Main.cs:23093-23128`):
    /// the start (x + 40 − 5·ai[0], y + 20), link 0's 92-step along
    /// (dx − 200·ai[0], dy + 130), the half-step advance, link 1's 60-step
    /// along (dx − 50·ai[0], dy + 80) from the advanced origin, and the
    /// atan2 − 1.57f LITERAL rotations. A `None` carrier reads the (0,0)
    /// empty-slot centre. WRITTEN, NOT RUN.
    #[test]
    fn w4_c6_the_blade_chain_steps_92_then_60_from_the_advanced_origin() {
        // The left blade (ai[0] = -1) at (100, 100): the 80×80 box's
        // start is (100 + 40 + 5, 120) = (145, 120). The carrier centre
        // sits at (545, 250): dx = 400, dy = 250 − 30 − 120 = 100.
        let mut n = bare(NpcKind::PumpkingBlade);
        n.ai[0] = -1.0;
        let links = pumpking_blade_chain(&n, Some((545.0, 250.0)));
        // Link 0: dx = 400 − 200·(−1) = 600, dy = 100 + 130 = 230.
        let len0 = ((600.0f32 * 600.0 + 230.0 * 230.0) as f64).sqrt() as f32;
        let s0 = 92.0 / len0;
        let (x0, y0) = (145.0 + 600.0 * s0, 120.0 + 230.0 * s0);
        assert!((links[0].0 - x0).abs() < 1e-3, "x0 {}", links[0].0);
        assert!((links[0].1 - y0).abs() < 1e-3, "y0 {}", links[0].1);
        let want_rot0 = (230.0f64).atan2(600.0) as f32 - 1.57;
        assert!((links[0].2 - want_rot0).abs() < 1e-6);
        assert!(
            (links[0].2 - (230.0f32.atan2(600.0) - std::f32::consts::FRAC_PI_2)).abs()
                > 1e-4,
            "1.57f is not π/2"
        );
        // The half-advanced origin (:23122-23126): + (dx·s0/2, dy·s0/2).
        let (ox, oy) = (x0 + 600.0 * s0 / 2.0, y0 + 230.0 * s0 / 2.0);
        // Link 1: dx = 545 − ox − 50·(−1), dy = 250 − 30 − oy + 80.
        let dx1 = 545.0 - ox + 50.0;
        let dy1 = 300.0 - oy;
        let s1 = 60.0 / ((dx1 * dx1 + dy1 * dy1) as f64).sqrt() as f32;
        assert!((links[1].0 - (ox + dx1 * s1)).abs() < 1e-3);
        assert!((links[1].1 - (oy + dy1 * s1)).abs() < 1e-3);
        assert!((links[1].2 - ((dy1 as f64).atan2(dx1 as f64) as f32 - 1.57)).abs() < 1e-6);
        // The right blade mirrors the side terms (start x 135, the −200
        // and −50 pushes flip sign).
        n.ai[0] = 1.0;
        let links_r = pumpking_blade_chain(&n, Some((545.0, 250.0)));
        let dx0r = 545.0f32 - 135.0 - 200.0;
        let s0r = 92.0 / ((dx0r * dx0r + 230.0 * 230.0) as f64).sqrt() as f32;
        assert!((links_r[0].0 - (135.0 + dx0r * s0r)).abs() < 1e-3);
        // No carrier: the empty-slot (0,0) centre — dx = −145 + 200 = 55
        // for the left blade, dy = −30 − 120 + 130 = −20.
        n.ai[0] = -1.0;
        let links_n = pumpking_blade_chain(&n, None);
        let sn = 92.0 / ((55.0f32 * 55.0 + 20.0 * 20.0) as f64).sqrt() as f32;
        assert!((links_n[0].0 - (145.0 + 55.0 * sn)).abs() < 1e-3);
        assert!((links_n[0].1 - (120.0 - 20.0 * sn)).abs() < 1e-3);
    }

    #[test]
    fn the_moon_lord_head_draws_its_grid_cell() {
        // `Main.cs:25413-25518`: `NPC_396` (573x804) is a 3x3 grid of 191x268
        // cells drawn at `scale = 2` from the origin `(191, 130) / 2`, the cell
        // `Frame(3, 3, frame.Y / 3, frame.Y % 3)`.
        let t = sheet(573.0, 804.0);
        let n = bare(NpcKind::MoonLordHead);
        let (cx, cy) = n.center();
        // Frame 4 = column 1, row 1 of the grid.
        let mut n2 = n;
        n2.frame = 4;
        let (_, fh, size, pos) = moon_lord_head_draw(Some(&t), &n2, 140.0, 140.0);
        assert_eq!(fh, 268.0, "the cell height, not the whole sheet");
        assert_eq!(size, [382.0, 536.0], "191x268 at the draw's 2x scale");
        assert_eq!(pos, [cx - 191.0, cy - 130.0], "origin (95.5, 65) at 2x");
        let uv = moon_lord_head_uv(&t, 4);
        assert!((uv[0] - 1.0 / 3.0).abs() < 1e-6, "column 1 starts at 1/3");
        assert!((uv[1] - 1.0 / 3.0).abs() < 1e-6, "row 1 starts at 1/3");
        assert!((uv[2] - 2.0 / 3.0).abs() < 1e-6);
        assert!((uv[3] - 2.0 / 3.0).abs() < 1e-6);
        // Cell 0 is the top-left, cell 8 the bottom-right — the C# indexes the
        // COLUMN with `frame.Y / 3` and the ROW with `frame.Y % 3`.
        let uv8 = moon_lord_head_uv(&t, 8);
        assert!((uv8[0] - 2.0 / 3.0).abs() < 1e-6, "cell 8 sits in column 2");
        assert!((uv8[1] - 2.0 / 3.0).abs() < 1e-6, "and row 2");
    }

    /// W4-c3 gap 4 / F534 c2126 (a16-113) — the style-10 family's `GetAlpha`
    /// tint overrides. The test calls the PRODUCTION `style10_get_alpha` seam
    /// (not a local re-computation): the skulls self-illuminate (the C#
    /// returns a fixed colour, NOT the light-multiplied tint), the 694 lerp
    /// rides the book-state. The light colour `c` is a dark dungeon sample
    /// (0.1, 0.1, 0.1) so the self-illumination is visible against it.
    #[test]
    fn w4_c3_the_style10_get_alpha_overrides() {
        let c = [0.1f32, 0.1, 0.1];
        // 34 Cursed Skull: `Main.cs:23562-23565` npcColor = White, the
        // generic fade rides it (alpha 0 -> fade 1 -> White).
        let n = bare(NpcKind::CursedSkull);
        let fade = 1.0 - n.alpha as f32 / 255.0;
        assert_eq!(fade, 1.0, "the 34 spawns at alpha 0");
        let tint34 = style10_get_alpha(&n, c, fade);
        assert_eq!(tint34, [1.0, 1.0, 1.0, 1.0], "the 34 draws White");
        // A faded 34 still keeps the White RGB and fades only alpha.
        let faded34 = style10_get_alpha(&n, c, 0.25);
        assert_eq!(faded34, [0.25, 0.25, 0.25, 0.25]);
        // 289 Giant Cursed Skull: `NPC.cs:94895-94897` returns the literal
        // (250, 250, 250, 50) EARLY (no fade, no light).
        let n289 = bare(NpcKind::GiantCursedSkull);
        let tint289 = style10_get_alpha(&n289, c, fade);
        assert!((tint289[0] - 250.0 / 255.0).abs() < 1e-6);
        assert!((tint289[1] - 250.0 / 255.0).abs() < 1e-6);
        assert!((tint289[2] - 250.0 / 255.0).abs() < 1e-6);
        assert!((tint289[3] - 50.0 / 255.0).abs() < 1e-6);
        // The 289's tint is NOT the light colour (self-illumination) and the
        // fade parameter does not change it.
        assert!(tint289[0] > c[0], "the 289 is brighter than the dark light");
        assert_eq!(style10_get_alpha(&n289, c, 0.1), tint289);
        // 694 Water Bolt Mimic: `NPC.cs:94700-94712`.
        // ai[3] 3 (closed): return newColor (the light colour, alpha 255).
        let mut n694 = bare(NpcKind::WaterBoltMimic);
        n694.ai[3] = 3.0;
        let closed = style10_get_alpha(&n694, c, fade);
        assert_eq!(closed, [0.1, 0.1, 0.1, 1.0], "the closed book keeps the light");
        // ai[3] 4 (wake): Lerp(newColor, White, clamp(frame / 17)).
        n694.ai[3] = 4.0;
        n694.frame = 0;
        let wake0 = style10_get_alpha(&n694, c, fade);
        assert_eq!(wake0, [0.1, 0.1, 0.1, 1.0], "row 0 -> the light colour");
        n694.frame = 17;
        let wake17 = style10_get_alpha(&n694, c, fade);
        assert_eq!(wake17, [1.0, 1.0, 1.0, 1.0], "row 17 -> White");
        n694.frame = 8;
        let wake8 = style10_get_alpha(&n694, c, fade);
        let want8 = 0.1 + 0.9 * 8.0 / 17.0;
        for ch in 0..3 {
            assert!((wake8[ch] - want8).abs() < 1e-6, "channel {ch}");
        }
        assert_eq!(wake8[3], 1.0);
        // else (active): White.
        n694.ai[3] = 0.0;
        let active = style10_get_alpha(&n694, c, fade);
        assert_eq!(active, [1.0, 1.0, 1.0, 1.0], "the active mimic draws White");
        n694.ai[3] = 5.0;
        let active5 = style10_get_alpha(&n694, c, fade);
        assert_eq!(active5, [1.0, 1.0, 1.0, 1.0], "any other ai[3] draws White");
    }

    /// F534 c2115 (a16-106) — BlazingWheel (72): `NPC.cs:94883-94888`
    /// overwrites num2..4 from the raw `newColor` (forced White by
    /// `Main.cs:23562-23565`), so RGB stays White while `n.alpha` fades only
    /// the alpha channel.
    #[test]
    fn blazing_wheel_get_alpha_keeps_white_rgb_and_fades_only_alpha() {
        assert_eq!(blazing_wheel_get_alpha(1.0), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(blazing_wheel_get_alpha(0.6), [1.0, 1.0, 1.0, 0.6]);
        assert_eq!(blazing_wheel_get_alpha(0.0), [1.0, 1.0, 1.0, 0.0]);
    }

    /// F534 c2116 (a16-107) — the 683/687 pulse is the WrappedLerp triangle
    /// (`NPC.cs:94762`, `Utils.cs:305-313`): 0.75 -> 1 -> 0.75 over the
    /// 120-tick period, not a linear sawtooth.
    #[test]
    fn town_slime_yellow_pulse_is_wrapped_lerp_triangle() {
        let amt = town_slime_yellow_amt;
        let low = 0.4 * (0.5 + 0.5 * 0.75);
        let high = 0.4 * (0.5 + 0.5 * 1.0);
        // t = 0 -> percent 0 -> WrappedLerp 0.75.
        assert!((amt(0.0) - low).abs() < 1e-5);
        // Half period (60 ticks = 1.0 s) -> percent 0.5 -> WrappedLerp 1.
        assert!((amt(1.0) - high).abs() < 1e-5);
        // Quarter period -> percent 0.25 -> num 0.5 -> 0.75 + 0.25*0.5.
        let quarter = 0.4 * (0.5 + 0.5 * (0.75 + 0.25 * 0.5));
        assert!((amt(0.5) - quarter).abs() < 1e-5);
        // Three-quarter period (1.5 s) folds back to the same value.
        assert!((amt(1.5) - amt(0.5)).abs() < 1e-5, "symmetric fall");
        // 120 ticks (2.0 s) wraps to the start.
        assert!((amt(2.0) - amt(0.0)).abs() < 1e-5, "120-tick wrap");
        // The old linear ramp gave a different value at 30 ticks (0.25 ->
        // 0.4*(0.5+0.5*(0.75+0.25*0.25))) — the triangle sits above it.
        let old_linear = 0.4 * (0.5 + 0.5 * (0.75 + 0.25 * 0.25));
        assert!(amt(0.5) > old_linear + 1e-3, "not a sawtooth");
    }

    #[test]
    fn the_pillar_families_each_own_their_sheet() {
        // The v1 pointed every stardust/solar/nebula/vortex kind at one shared
        // family sheet (`tower_mobs` = NPC_409, `moon_lord_parts` = NPC_396…),
        // so eight different mobs drew the same strip. Every family kind must
        // now name its own `NPC_<netID>` and take that sheet's row count.
        // The vanilla net ids (`NPCID.cs:11481-11533`, `:11713`).
        let cases: &[(NpcKind, u16)] = &[
            (NpcKind::StardustWormHead, 402),
            (NpcKind::StardustCellBig, 405),
            (NpcKind::StardustCellSmall, 406),
            (NpcKind::StardustJellyfishBig, 407),
            (NpcKind::StardustSpiderBig, 409),
            (NpcKind::StardustSpiderSmall, 410),
            (NpcKind::StardustSoldier, 411),
            (NpcKind::SolarCrawltipedeHead, 412),
            (NpcKind::SolarCrawltipedeBody, 413),
            (NpcKind::SolarCrawltipedeTail, 414),
            (NpcKind::SolarDrakomire, 415),
            (NpcKind::SolarDrakomireRider, 416),
            (NpcKind::SolarSroller, 417),
            (NpcKind::SolarCorite, 418),
            (NpcKind::SolarSelenian, 419),
            (NpcKind::NebulaFloater, 420),
            (NpcKind::BrainSuckler, 421),
            (NpcKind::NebulaBeast, 423),
            (NpcKind::Predictor, 424),
            (NpcKind::VortexRifleman, 425),
            (NpcKind::VortexHunter, 426),
            (NpcKind::VortexAlien, 427),
            (NpcKind::VortexHeadcrab, 428),
            (NpcKind::VortexSoldier, 429),
            (NpcKind::SolarSpearman, 518),
        ];
        for &(kind, net) in cases {
            assert!(
                PILLAR_SHEETS.contains(&(net as u32)),
                "{kind:?}: NPC_{net} is not loaded"
            );
        }
    }

    #[test]
    fn the_eoc_frame_is_one_of_the_sheets_six_rows() {
        // `Main.npcFrameCount[4]` = 6 (`Main.cs:2047-2119`) and NPC_4 measures
        // 110x996, so a frame is 110x166. The stale v1 arm divided the sheet
        // by 2 and drew a 100x110 quad at the box's corner, sampling half the
        // strip into one sprite; it sat in front of the faithful arm and so
        // won. `draw_npcs` now denies that shadowing outright.
        let t = sheet(110.0, 996.0);
        let n = bare(NpcKind::EyeOfCthulhu);
        let (w, h) = n.kind.size();
        let (tex, fh, size, pos) = boss_draw(Some(&t), 6, &n, w, h);
        assert!(tex.is_some());
        assert_eq!(fh, 166.0, "996 / 6 rows");
        // F534 c2127 (a16-203) — `NPC.SetFrameSize` divides integer-wise
        // (`NPC.cs:67525-67533`), so a sheet that does not divide evenly floors.
        let odd = sheet(110.0, 995.0);
        let (_, fh_odd, _, _) = boss_draw(Some(&odd), 6, &n, w, h);
        assert_eq!(fh_odd, 165.0, "995 / 6 truncates to 165");
        assert_eq!(size, [110.0, 166.0], "the frame is wider than the 100x110 box");
        // The generic anchor: the frame's centre lands on the NPC's Centre
        // (`Main.cs:26088-26089`'s `origin = halfSize` cancels the
        // `- frame / 2` term, leaving `Center + num46 + num47`).
        assert_eq!(pos[0], n.x + w * 0.5 - 55.0);
        assert_eq!(pos[1], n.y + h * 0.5 - 83.0);
        // One frame's UV spans exactly 1/6 of the strip.
        let uv = npc_frame_uv(&t, fh, 2);
        assert!((uv[1] - 2.0 / 6.0).abs() < 1e-6, "row 2 starts at 1/3");
        assert!((uv[3] - 3.0 / 6.0).abs() < 1e-6, "and ends at 1/2");
    }

    #[test]
    fn the_goblin_frame_is_one_of_the_humanoid_strips_rows() {
        // `Main.npcFrameCount[26/27/28]` = 16 (`Main.cs:2047-2119`); the stale v1
        // arm divided the strip by 3 and pinned the quad to magic
        // `[n.x - 10, n.y - 5]` offsets. The humanoid arm derives the frame
        // from the sheet and centres it on the box
        let t = sheet(38.0, 768.0);
        let n = bare(NpcKind::GoblinPeon);
        let (w, h) = n.kind.size();
        let (_, fh, size, pos) = humanoid_draw(Some(&t), 16, &n, w, h);
        assert_eq!(fh, 48.0, "768 / 16 rows");
        assert_eq!(size, [38.0, 48.0]);
        assert_eq!(pos[0], n.x + w * 0.5 - 19.0);
        assert_eq!(pos[1], n.y + h * 0.5 - 24.0);
        let uv = npc_frame_uv(&t, fh, 5);
        assert!((uv[1] - 5.0 / 16.0).abs() < 1e-6);
        assert!((uv[3] - 6.0 / 16.0).abs() < 1e-6);
        // The archer's strip is 21 rows (`[111]`), not 16; `NPC.SetFrameSize`
        // (`NPC.cs:67525-67533`: `Height() / Main.npcFrameCount[type]`) truncates
        // integer-wise, so 768 / 21 = 36, not 36.571.
        let (_, fh, _, _) = humanoid_draw(Some(&t), 21, &bare(NpcKind::GoblinArcher), w, h);
        assert_eq!(fh, (768 / 21) as f32);
        assert_eq!(fh, 36.0, "SetFrameSize integer division floors the row");
    }

    /// `Main.cs:23431-23790`'s `num45`/`num46`/`num47` chain — the
    /// `Main.NPCAddHeight` base (`:23433`) plus the `:23435`/`:23489` switch's per-kind terms.
    #[test]
    fn the_anchor_nudges_follow_the_c_sharp_switch() {
        let mut n = bare(NpcKind::Plantera);
        n.scale = 1.0;
        assert_eq!(npc_anchor_nudge(&n), 26.0, "the Plantera head's num47");
        let mut b = bare(NpcKind::BrainOfCthulhu);
        b.scale = 0.5;
        assert_eq!(npc_anchor_nudge(&b), 25.0, "the Brain's 50 * scale");
        // The support group's `num47` is an OVERWRITE (`:23651-23690`), so
        // the base `NPCAddHeight` row never reaches the draw for these
        // kinds: the switch replaces it. (R-22 zeroed the javelineers' /
        // bombers' / kobold walkers' mis-keyed base rows; the overwrite now
        // carries the real -8/-5/-4/-3.)
        // (the T2's -8 is the support group's 561-563 arm at `:23667-23670`;
        // the `num46 = -6` at `:23451-23454` belongs to type 581, not the T2.)
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DD2JavelinT1)), -8.0);
        // R-22: DD2JavelinT3 (563) has NO `NPCAddHeight` arm; the old 4 was
        // the jellyfish row keyed onto it. The support ring's `:23667-23670`
        // overwrite carries the real -8 for all three javelineers.
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DD2JavelinT3)), -8.0);
        // R-22: all three javelineer tiers share the support ring's `:23667-23670`
        // overwrite, which carries the real -8. (The old `NPCAddHeight` T2
        // -6 was the historical 581 mis-map and no longer applies.)
        assert_eq!(
            npc_anchor_nudge(&bare(NpcKind::DD2JavelinT2)),
            -8.0,
            "the T2's -8 overwrite"
        );
        for kind in [
            NpcKind::DD2GoblinBomberT1,
            NpcKind::DD2GoblinBomberT2,
            NpcKind::DD2GoblinBomberT3,
        ] {
            assert_eq!(npc_anchor_nudge(&bare(kind)), -5.0, "{kind:?}");
        }
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DD2WitherBeast)), -3.0);
        // F459 c2087 (a16-018/a16-019) — the afterglow block's overwrite
        // rows: the DD2 Lightning Bug (578) `num47 = -2f`
        // (`Main.cs:23645-23649`) and the Goblin Shark (620) `num47 = -9f`
        // (`Main.cs:23770-23771`).
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DD2LightningBug)), -2.0);
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::GoblinShark)), -9.0);
        // `Main.NPCAddHeight`'s own rows (`Main.cs:22421-22607`): the Twins'
        // 30 (`:22424-22427`), the Eater of Souls' 26, the Devourer's 13
        // (`:22456-22459` — type 3, the
        // Zombie, has NO arm and takes the
        // default 0, `Main.cs:22423`), the hellbat's 10. R-22:
        // the Skeletron head/hand (35/36), the Wall of Flesh (113) and
        // GrayGrunt (385) have NO arm — their old -4/20/-2/4 values were
        // other species' rows.
        for (kind, want) in [
            (NpcKind::Retinazer, 30.0),
            (NpcKind::Spazmatism, 30.0),
            (NpcKind::EaterOfSouls, 26.0),
            (NpcKind::Zombie, 0.0),
            (NpcKind::DevourerHead, 13.0),
            (NpcKind::GiantWormHead, 8.0),
            // `Main.NPCAddHeight` returns `num * scale` (`:22606`), and
            // these kinds carry their SetDefaults scale (I4-4):
            // Hellbat 10*1.1, Destroyer 30*1.25.
            (NpcKind::Hellbat, 10.0 * 1.1),
            (NpcKind::CaveBat, 4.0),
            (NpcKind::Shark, 5.0),
            // R-22: no C# row for 385/35/113/36 — the old 4/-4/-2/20 were
            // the Antlion's/SpikeBall's/Blazing Wheel's/83-84's values.
            (NpcKind::GrayGrunt, 0.0),
            (NpcKind::SkeletronHead, 0.0),
            (NpcKind::WallOfFlesh, 0.0),
            (NpcKind::SkeletronHand, 0.0),
            // J3-1: `Main.cs:22548-22551` maps 87-92 (Wyvern) to 56;
            // Goldfish (55) / Piranha (58) have no arm (default 0,
            // `Main.cs:22423`).
            (NpcKind::WyvernHead, 56.0),
            (NpcKind::WyvernTail, 56.0),
            (NpcKind::Goldfish, 0.0),
            (NpcKind::Piranha, 0.0),
            (NpcKind::TheDestroyer, 30.0 * 1.25),
            // Goblin Archer 111 has NO `NPCAddHeight` arm (the old 14 was
            // the Corruptor's 94 row, keyed by the protocol id).
            (NpcKind::GoblinArcher, 0.0),
            // The town rows: the Clothier's 2 (`:22428-22431` — it is a 2-px
            // row, untouched by the sitting shift) and the vanilla's 124
            // (the port's Mechanic) at 2 (`:23435-23437`), which the sitting
            // ladder then takes to -4.
            (NpcKind::Clothier, 2.0),
            (NpcKind::Mechanic, 2.0),
        ] {
            assert_eq!(npc_anchor_nudge(&bare(kind)), want, "{kind:?}");
        }
        // The `townNPC && ai[0] == 5` sitting row: `NPCAddHeight`'s -4
        // replaces nothing for the Clothier (its 2 is its own row), the
        // C# sums (`num -= 4`), so 2 + -4 = -2.
        let mut sitting = bare(NpcKind::Clothier);
        sitting.ai[0] = 5.0;
        assert!(sitting.kind.is_town_npc(), "the town test must hold");

        assert_eq!(npc_anchor_nudge(&sitting), -2.0, "the Clothier's 2 + -4");
        // The vanilla's 124 (the port's Mechanic): the `:23435-23437` `num46 = 2`
        // then the sitting ladder's `-4 - 2` (`:22590-22596`'s 124 arm) => -4.
        let mut sit_mech = bare(NpcKind::Mechanic);
        sit_mech.ai[0] = 5.0;
        assert_eq!(npc_anchor_nudge(&sit_mech), -4.0, "the Mechanic's 2 - 6");
        // The unoverridden kinds stay at 0 (the towers/saucers/Deerclops
        // compute their own anchors).
        for kind in [NpcKind::Slime, NpcKind::MartianSaucer, NpcKind::Deerclops] {
            assert_eq!(npc_anchor_nudge(&bare(kind)), 0.0, "{kind:?}");
        }
        // W4-c4 merge (E8): the Pufferfish/Orca anchor asserts retire
        // with the kinds (d43 re-pins them - research/148's carry-list).
        // The remaining fish have no anchor row (the default 0).
        for kind in [
            NpcKind::CorruptGoldfish,
            NpcKind::Arapaima,
            NpcKind::BloodFeeder,
            NpcKind::CrimsonGoldfish,
            NpcKind::GoldGoldfish,
            NpcKind::Pupfish,
            NpcKind::Dolphin,
        ] {
            assert_eq!(npc_anchor_nudge(&bare(kind)), 0.0, "{kind:?} no anchor row");
        }
    }

    /// R-22 — `npc_add_height` must key on the vanilla `NPC.type`
    /// (`NpcKind::cs_id()`), NOT the port-local `to_u16` protocol id. Every
    /// value below is `Main.NPCAddHeight` (`Main.cs:22421-22607`) for that
    /// kind's `cs_id`; the table is homogeneous whatever `scale` is, so the
    /// test pins `scale = 1` and reads the raw row. WRITTEN, NOT RUN
    /// (code-only mode).
    #[test]
    fn npc_add_height_is_keyed_by_the_vanilla_type() {
        // (kind, expected) — the rows the old protocol-id table mis-keyed.
        let re_keyed = [
            // The rightful owners of the rows the old table sent elsewhere.
            (NpcKind::Antlion, 4.0),          // 69
            (NpcKind::SpikeBall, -4.0),       // 70
            (NpcKind::BlazingWheel, -2.0),    // 72
            (NpcKind::CursedHammer, 20.0),    // 83
            (NpcKind::EnchantedSword, 20.0),  // 84
            (NpcKind::BlueJellyfish, 4.0),    // 63
            (NpcKind::PinkJellyfish, 4.0),    // 64
            (NpcKind::GreenJellyfish, 4.0),   // 103
            (NpcKind::Angler, 2.0),           // 369 (own row)
            (NpcKind::SleepingAngler, 6.0),   // 376 (own row, was 2)
            // The same root cause: the kind's real C# type has NO arm, so
            // the old protocol-id row is gone and the default 0 applies.
            (NpcKind::MeteorHead, 0.0),        // 23 (was the 6/173 26)
            (NpcKind::GoblinArcher, 0.0),      // 111 (was the 94 14)
            (NpcKind::DD2GoblinBomberT1, 0.0), // 555 (was the 98-100 13)
            (NpcKind::DD2GoblinBomberT2, 0.0), // 556
            (NpcKind::DD2GoblinBomberT3, 0.0), // 557
            (NpcKind::DD2DarkMage, 0.0),       // 564 (was the 412-414 18)
            (NpcKind::DD2DarkMageT3, 0.0),     // 565
            (NpcKind::DD2KoboldFlyerT2, 0.0),  // 574 (was the 169 8)
            (NpcKind::DD2KoboldFlyerT3, 0.0),  // 575
            (NpcKind::DD2DrakinT2, 0.0),       // 570 (was the 174 6)
            (NpcKind::DD2DrakinT3, 0.0),       // 571
            (NpcKind::DD2GoblinT3, 0.0),       // 554 (was the 612/613 2)
            (NpcKind::DD2SkeletonT3, 0.0),     // 567
            (NpcKind::BoundGoblin, 0.0),       // 105 (was the 63/64 4)
            (NpcKind::GoblinTinkerer, 0.0),    // 107 (was the 63/64 4)
            (NpcKind::DD2JavelinT3, 0.0),      // 563 (was the 103 4)
            (NpcKind::GrayGrunt, 0.0),         // 385 (was the 69 4)
            (NpcKind::SkeletronHead, 0.0),     // 35 (was the 70 -4)
            (NpcKind::WallOfFlesh, 0.0),       // 113 (was the 72 -2)
            (NpcKind::SkeletronHand, 0.0),     // 36 (was the 83/84 20)
            // The parrots' post-chain `num += 10` (`:22602-22605`).
            (NpcKind::ScarletMacaw, 10.0),     // 671
            (NpcKind::BlueMacaw, 10.0),        // 672
            (NpcKind::Toucan, 10.0),           // 673
            (NpcKind::YellowCockatiel, 10.0),  // 674
            (NpcKind::GrayCockatiel, 10.0),    // 675
        ];
        for (kind, want) in re_keyed {
            let mut n = bare(kind);
            n.scale = 1.0;
            let got = npc_add_height(&n);
            assert!(
                (got - want).abs() < 1e-4,
                "{kind:?}: NPCAddHeight {got} != the C# row {want}"
            );
        }
        // The retained rows that were already keyed right must not drift.
        let retained = [
            (NpcKind::Retinazer, 30.0),      // 125
            (NpcKind::Spazmatism, 30.0),     // 126
            (NpcKind::Clothier, 2.0),        // 54
            (NpcKind::EaterOfSouls, 26.0),   // 6
            (NpcKind::Crimera, 26.0),        // 173
            (NpcKind::Moth, 8.0),            // 205
            (NpcKind::DevourerHead, 13.0),   // 7
            (NpcKind::GiantWormHead, 8.0),   // 10
            (NpcKind::EaterOfWorldsHead, 26.0), // 13
            (NpcKind::Harpy, 32.0),          // 48
            (NpcKind::CaveBat, 4.0),         // 49
            (NpcKind::Hellbat, 10.0),        // 60
            (NpcKind::Demon, 14.0),          // 62
            (NpcKind::VoodooDemon, 14.0),    // 66
            (NpcKind::IceBat, 10.0),         // 150
            (NpcKind::GiantFlyingFox, 6.0),  // 152
            (NpcKind::Shark, 5.0),           // 65
            (NpcKind::BoneSerpentHead, 26.0), // 39
            (NpcKind::WyvernHead, 56.0),     // 87
            (NpcKind::TheDestroyer, 30.0),   // 134
            (NpcKind::MartianWalker, 2.0),   // 520
            (NpcKind::BartenderUnconscious, -2.0), // 579
            (NpcKind::WaterStrider, 2.0),    // 612
            (NpcKind::Steampunker, 2.0),     // 178
        ];
        for (kind, want) in retained {
            let mut n = bare(kind);
            n.scale = 1.0;
            let got = npc_add_height(&n);
            assert!(
                (got - want).abs() < 1e-4,
                "{kind:?}: the retained row {got} != {want}"
            );
        }
    }

    /// W4-d43 retire — the c4e research/148 keeper folds: the Pufferfish
    /// 688's `num46 += 10` (`Main.cs:23557-23558`, the base arm was
    /// mis-keyed `DD2GoblinT1`) and the Orca 692's wet-dependent anchor
    /// (`Main.cs:23512-23514`, `num46` 10 dry / 6 wet). WRITTEN, NOT RUN
    /// (code-only mode).
    #[test]
    fn w4_d43_the_pufferfish_and_orca_anchor_nudges() {
        // The Pufferfish: +10 regardless of wet (the C# `num46 += 10`
        // has no wet gate).
        let mut puff = bare(NpcKind::Pufferfish);
        assert_eq!(npc_anchor_nudge(&puff), 10.0, "the Pufferfish dry +10");
        puff.wet = true;
        assert_eq!(npc_anchor_nudge(&puff), 10.0, "the Pufferfish wet +10");
        // The mis-keyed base arm must NOT fire on the DD2 goblin: 552-554
        // have no `num46`/`num47` row in the C# support block.
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DD2GoblinT1)), 0.0,
            "the DD2GoblinT1 has no anchor row");
        // The Orca: 10 dry / 6 wet (the C# `!wet ? 10 : 6`).
        let mut orca = bare(NpcKind::Orca);
        assert_eq!(npc_anchor_nudge(&orca), 10.0, "the Orca dry 10");
        orca.wet = true;
        assert_eq!(npc_anchor_nudge(&orca), 6.0, "the Orca wet 6");
    }

    /// J3-3: `halfSize` is the rotation PIVOT, not an anchor shift. The
    /// C# starts at the sheet frame centre and overrides some kinds: EoC
    /// 107 over its 166-px row's 83, the Twins 107 over 200's 100,
    /// Plantera 77 over the real 154-px row's 77 (no pivot change),
    /// PlanterasTentacle (264) 21 (NOT the Golem head: 246/249 have no
    /// override), the jellyfish +4 and the Antlion +8.
    #[test]
    fn the_half_size_override_sets_the_rotation_pivot() {
        let eoc = bare(NpcKind::EyeOfCthulhu);
        assert_eq!(boss_half_size(NpcKind::EyeOfCthulhu, 166.0, false), Some(107.0));
        assert_eq!(npc_rotation_origin(&eoc, 166.0, [110.0, 166.0]), [55.0, 107.0]);
        assert_eq!(boss_half_size(NpcKind::Retinazer, 200.0, false), Some(107.0));
        assert_eq!(boss_half_size(NpcKind::Plantera, 154.0, false), Some(77.0));
        // `case 264` is PlanterasTentacle; 246/249 (Golem heads) are absent
        // from `Main.cs:23435-23560`.
        assert_eq!(boss_half_size(NpcKind::PlanterasTentacle, 34.0, false), Some(21.0));
        assert_eq!(boss_half_size(NpcKind::GolemHead, 118.0, false), None);
        assert_eq!(boss_half_size(NpcKind::GolemHeadFree, 138.0, false), None);
        // c19744 — wet 626/627 (the Seahorse pair): `Main.cs:23500-23511`
        // sets `halfSize = frame.Size() * 0.5 + (0, -4)`; dry keeps the centre.
        assert_eq!(boss_half_size(NpcKind::Seahorse, 40.0, false), None);
        assert_eq!(boss_half_size(NpcKind::Seahorse, 40.0, true), Some(16.0));
        let mut sea = bare(NpcKind::Seahorse);
        sea.wet = true;
        assert_eq!(npc_rotation_origin(&sea, 40.0, [32.0, 40.0]), [16.0, 16.0]);
        // c19747 — `Main.cs:23434` INTEGER halves: an odd 27-px row pivots at 13.
        let odd = bare(NpcKind::Slime);
        assert_eq!(npc_rotation_origin(&odd, 27.0, [32.0, 27.0]), [16.0, 13.0]);
        let tent = bare(NpcKind::PlanterasTentacle);
        assert_eq!(npc_rotation_origin(&tent, 34.0, [34.0, 34.0]), [17.0, 21.0]);
        let golem = bare(NpcKind::GolemHead);
        assert_eq!(npc_rotation_origin(&golem, 118.0, [112.0, 118.0]), [56.0, 59.0]);
        assert_eq!(boss_half_size(NpcKind::BlueJellyfish, 42.0, false), Some(25.0));
        assert_eq!(boss_half_size(NpcKind::Antlion, 24.0, false), Some(20.0));
        assert_eq!(boss_half_size(NpcKind::Slime, 48.0, false), None);
        // The `case 264/268/288` `num47` rows.
        assert_eq!(npc_anchor_nudge(&tent), 2.0, "264 num47 += 2");
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::IchorSticker)), 16.0, "268 num47 += 16");
        assert_eq!(npc_anchor_nudge(&bare(NpcKind::DungeonSpirit)), 6.0, "288 num47 += 6");
        assert_eq!(npc_anchor_nudge(&golem), 0.0, "246 has no row");
        // The default pivot is the frame centre.
        let s = bare(NpcKind::Slime);
        assert_eq!(npc_rotation_origin(&s, 48.0, [32.0, 48.0]), [16.0, 24.0]);
        // The dedicated arms carry their own XNA origin.
        let head = bare(NpcKind::MoonLordHead);
        assert_eq!(
            npc_rotation_origin(&head, 268.0, [382.0, 536.0]),
            [191.0, 130.0]
        );
        let eye = bare(NpcKind::MoonLordFreeEye);
        assert_eq!(npc_rotation_origin(&eye, 40.0, [78.0, 40.0]), [40.0, 40.0]);
        // F459 c2087 (a16-018) — `Main.cs:23772`: the Goblin Shark's origin
        // is `frame.Size() * 0.5 + (-4 * spriteDirection, 0)` (scaled); the
        // drawn top-left takes the opposite `+4 * dir * scale` shift.
        let mut shark = bare(NpcKind::GoblinShark);
        shark.scale = 1.0;
        shark.sprite_dir = 1;
        assert_eq!(
            npc_rotation_origin(&shark, 34.0, [46.0, 34.0]),
            [19.0, 17.0],
            "620: half (23, 17) - 4 on the +1 side"
        );
        assert_eq!(goblin_shark_x_offset(&shark), 4.0);
        shark.sprite_dir = -1;
        assert_eq!(npc_rotation_origin(&shark, 34.0, [46.0, 34.0]), [27.0, 17.0]);
        assert_eq!(goblin_shark_x_offset(&shark), -4.0);
        shark.scale = 2.0;
        assert_eq!(
            npc_rotation_origin(&shark, 34.0, [92.0, 68.0]),
            [54.0, 34.0],
            "scaled: 46 + 8"
        );
        assert_eq!(goblin_shark_x_offset(&shark), -8.0);
        // Pivot-only: the unrotated top shift never sees the override.
        let (w, h) = eoc.size();
        assert_eq!(generic_anchor_shift_y(&eoc, h, 166.0), (h - 166.0) * 0.5 + 4.0);
        let _ = w;
    }

    /// I7-9 — `DrawNPCDirect_Deerclops`'s origin (`Main.cs:26930-26945`):
    /// `spriteDirection == 1` → origin.X 106 (`lean +4` over the 110 half
    /// cell); else `Width - 106` = 114 (`lean -4`). The port had both signs
    /// inverted. WRITTEN, NOT RUN.
    #[test]
    fn i7_9_the_deerclops_lean_follows_the_facing() {
        assert_eq!(deerclops_lean(1), 4.0);
        assert_eq!(deerclops_lean(-1), -4.0);
        let cw = 220.0; // 1090 / 5 + 2
        let n = bare(NpcKind::Deerclops);
        let (cx, _) = n.center();
        assert_eq!(cx + deerclops_lean(1) - cw * 0.5, cx - 106.0);
        assert_eq!(cx + deerclops_lean(-1) - cw * 0.5, cx - 114.0);
    }

    /// I7-10 — the King Slime's ninja (`Main.cs:23380-23399`): the sheet is
    /// centred on the boss with `zero = (-vx·2, -vy)`, the per-frame Y
    /// nudges and `rotation = vx·0.05`. WRITTEN, NOT RUN.
    #[test]
    fn i7_10_the_king_slime_ninja_uses_the_velocity_sway() {
        let tex = sheet(300.0, 300.0);
        let mut n = bare(NpcKind::KingSlime);
        n.vx = 2.0;
        n.vy = 3.0;
        n.frame = 1;
        let q = king_slime_ninja_quad(&n, &tex);
        let (cx, cy) = n.center();
        assert_eq!(q.pos, [cx - 4.0, cy - 3.0 + 2.0], "zero + frame-1 nudge");
        assert_eq!(q.origin, [150.0, 150.0], "the sheet centre");
        assert_eq!(q.size, [300.0, 300.0]);
        assert!((q.rot - 0.1).abs() < 1e-6, "vx * 0.05");
        n.frame = 3;
        let q3 = king_slime_ninja_quad(&n, &tex);
        assert_eq!(q3.pos[1], cy - 3.0 - 2.0);
        n.frame = 4;
        let q4 = king_slime_ninja_quad(&n, &tex);
        assert_eq!(q4.pos[1], cy - 3.0 - 6.0);
    }

    /// I7-11 — the Queen Slime's body is Bottom-anchored (`position.Y += 2`,
    /// `rect.Inflate(0,-2)` → 118 px, origin `(0.5, 1)`) and the wing strip
    /// is the `localAI[3] / 6` row at 0.8 scale. WRITTEN, NOT RUN.
    #[test]
    fn i7_11_the_queen_slime_anchors_at_the_bottom_and_has_wings() {
        let tex = sheet(360.0, 1952.0);
        let n = bare(NpcKind::QueenSlimeBoss);
        let (_, fh, size, pos) = queen_slime_draw(Some(&tex), &n, 114.0, 100.0);
        assert_eq!(fh, 118.0, "122 - 4 (Inflate(0,-2))");
        assert_eq!(size, [180.0, 118.0]);
        let (cx, _) = n.center();
        assert_eq!(pos, [cx - 90.0, n.y + 100.0 + 2.0 - 118.0]);
        // c19732 — scale 2: the seam returns the SCALED C# top-left
        // (`Main.cs:24104-24110`: Bottom + 2, origin (fw/2, fh) * scale).
        let mut s2 = bare(NpcKind::QueenSlimeBoss);
        s2.scale = 2.0;
        let (_, _, _, p2) = queen_slime_draw(Some(&tex), &s2, 114.0, 100.0);
        let (cx2, _) = s2.center();
        assert_eq!(p2, [cx2 - 180.0, s2.y + 100.0 + 2.0 - 236.0]);

        // The inflated source rect: the cell's top +2 px and bottom -2 px.
        let uv = queen_slime_frame_uv(&tex, 0);
        let dv_px = 1.0 / 1952.0;
        assert!((uv[1] - 2.0 * dv_px).abs() < 1e-6);
        assert!((uv[3] - (1.0 / 16.0 - 2.0 * dv_px)).abs() < 1e-6);

        // Wings: two quads, the second mirrored with the 2-px X nudge.
        let wq = queen_slime_wing_quads(&n, &tex);
        assert_eq!(wq.len(), 2);
        assert!(!wq[0].flip && wq[1].flip);
        assert!((wq[0].origin[0] - 288.0).abs() < 1e-3);
        assert!((wq[0].origin[1] - 195.2).abs() < 1e-3);
        assert_eq!(wq[1].origin[0], 0.0);
        assert!((wq[1].origin[1] - 195.2).abs() < 1e-3);
        assert_eq!(wq[1].pos[0], n.center().0 + 2.0);
        assert!((wq[0].size[0] - 288.0).abs() < 1e-3, "w·0.8");
        assert!((wq[0].size[1] - 390.4).abs() < 1e-3, "(h/4)·0.8");
    }

    /// c19735 — `Main.cs:24316-24319`: the Foxparks anchors at `Bottom` with
    /// `origin = (fw/2, fh - 4)` scaled; the seam returns that top-left.
    #[test]
    fn c19735_foxparks_draw_returns_the_csharp_bottom_anchor() {
        let tex = sheet(384.0, 1242.0);
        let mut n = bare(NpcKind::PalworldFoxsparksDistressed);
        n.scale = 2.0;
        let (w, h) = n.size();
        let (_, fh, size, pos) = foxparks_draw(Some(&tex), &n, w, h);
        assert_eq!(fh, 46.0);
        assert_eq!(size, [64.0, 46.0]);
        let (cx, _) = n.center();
        assert_eq!(pos, [cx - 64.0, n.y + h - (46.0 - 4.0) * 2.0]);
    }

    /// c19737-c19739 — `Main.cs:25154-25161`: the saucer anchor is
    /// `(Center + (0, gfxOffY)).Floor()` and `origin = halfSize + (0, -8 if
    /// type == 393)`, both scaled by `npc.scale`; the turret's -8 lives in
    /// the ORIGIN (scaled), floored anchor, not on the position.
    #[test]
    fn c19737_saucer_anchor_floors_and_scales_the_turret_origin() {
        let mut turret = bare(NpcKind::MartianSaucerTurret);
        turret.scale = 2.0;
        turret.x = 100.3;
        turret.y = 100.0;
        turret.gfx_off_y = 2.6;
        let tex = sheet(64.0, 576.0); // 18 rows of 32
        let (_, fh, size, pos) = saucer_draw(Some(&tex), 18, &turret, 40.0, 16.0);
        assert_eq!(fh, 32.0);
        assert_eq!(size, [64.0, 32.0]);
        // Center = (120.3, 100 + 8 = 108); anchor = floor(120.3, 108 + 2.6) = (120, 110);
        // origin = ((64/2)*2, (32/2 - 8)*2) = (64, 16).
        assert_eq!(saucer_anchor(&turret), [120.0, 110.0]);
        assert_eq!(saucer_origin(&turret, 64.0, 32.0), [64.0, 16.0]);
        assert_eq!(pos, [56.0, 94.0]);

        // The plain shell: origin = (fw/2, fh/2) * scale, no -8.
        let mut shell = bare(NpcKind::MartianSaucer);
        shell.scale = 2.0;
        shell.x = 100.3;
        shell.y = 100.0;
        shell.gfx_off_y = 2.6;
        let stex = sheet(150.0, 320.0); // 4 rows of 80
        let (_, sfh, _, spos) = saucer_draw(Some(&stex), 4, &shell, 150.0, 80.0);
        assert_eq!(sfh, 80.0);
        // Center = (175.3, 100 + 40 = 140); anchor = (175, floor(142.6)) = (175, 142);
        // origin = ((150/2)*2, (80/2)*2) = (150, 80).
        assert_eq!(saucer_anchor(&shell), [175.0, 142.0]);
        assert_eq!(spos, [25.0, 62.0]);
    }

    /// I7-12 — the Moon Lord arm chains: `Extra[14]` starts at
    /// `core.Center + (220·side, -60)` with the origin `(76, 66)` mirrored
    /// on the right; `Extra[15]` starts at the hand's `Center + (0, 76)`
    /// with `(60, 30)`; the head connectors are the 4-/3-row strips.
    /// WRITTEN, NOT RUN.
    #[test]
    fn i7_12_the_moon_lord_arms_and_connectors_are_drawn() {
        let arm = sheet(300.0, 150.0);
        let mut core = bare(NpcKind::MoonLordCore);
        core.uid = 7;
        let mut hand = bare(NpcKind::MoonLordHand);
        hand.carrier_uid = 7;
        hand.ai[2] = 0.0;
        let npcs = [core.clone(), hand.clone()];
        let qs = ml_extra_quads(
            &core,
            &npcs,
            Some(&arm),
            None,
            None,
            None,
            None,
        );
        // The hand with ai[2] == 0 is the left one (side 0).
        assert_eq!(qs.len(), 1);
        let (ccx, ccy) = core.center();
        assert_eq!(qs[0].pos, [ccx - 220.0, ccy - 60.0]);
        assert_eq!(qs[0].origin, [76.0, 66.0]);
        assert!(!qs[0].flip);

        let hq = ml_extra_quads(
            &hand,
            &npcs,
            None,
            Some(&arm),
            None,
            None,
            None,
        );
        assert_eq!(hq.len(), 1);
        let (hx, hy) = hand.center();
        assert_eq!(hq[0].pos, [hx, hy + 76.0]);
        assert_eq!(hq[0].origin, [60.0, 30.0]);

        // The connector strips: Extra[29] is 4 rows, Extra[25] 3 rows.
        let c29 = sheet(64.0, 400.0);
        let c25 = sheet(128.0, 300.0);
        let mut head = bare(NpcKind::MoonLordHead);
        head.local_ai[3] = 7.0;
        head.local_ai[2] = 8.0;
        let cq = ml_head_connector_quads(&head, Some(&c25), Some(&c29));
        assert_eq!(cq.len(), 2);
        assert_eq!(cq[0].size, [64.0, 100.0], "Extra[29] / 4 rows");
        assert_eq!(cq[1].size, [128.0, 100.0], "Extra[25] / 3 rows");
        let (cx, cy) = head.center();
        assert_eq!(cq[0].pos, [cx, cy + 4.0]);
        assert_eq!(cq[1].pos, [cx, cy + 214.0]);

        // `Vector2FromElipse`: a unit circle stays on the axis; `(1, 0)`
        // with radii `(30, 66)` lands at `(15, 0)`.
        assert_eq!(vector2_from_elipse([1.0, 0.0], [30.0, 66.0]), [15.0, 0.0]);
        assert_eq!(vector2_from_elipse([0.0, 1.0], [30.0, 66.0]), [0.0, 33.0]);
        assert_eq!(vector2_from_elipse([0.0, 0.0], [30.0, 66.0]), [0.0, 0.0]);
    }

    /// c2099 (a16-002) — `draw_player_preview` follows the C#
    /// `DrawPlayer_ScaleDrawData` pivot (`PlayerDrawLayers.cs:4251-4265`):
    /// `C = anchor + (10, 42)`, `dataPos = anchor + (10, 18)`, `origin =
    /// bodyVect = (20, 28)`; scaling the origin too gives the top-left
    /// `anchor + (10 - 20s, 42 - 52s)` — at s = 1.5 that is `anchor + (-20,
    /// -36)`, 12 px above the old unscaled `18 - 28s` formula. The composite
    /// `OffsetsPlayerHeadgear - 2` shift scales by `s`; the arm offsets are
    /// added to both position and origin (`PlayerDrawLayers.cs:1267-1272`,
    /// `:3702-3705`) and cancel, so both arm stacks sit on the torso anchor.
    #[test]
    fn draw_player_preview_scale_pivots_on_the_ui_anchor() {
        let anchor = [790.0f32, 219.0];
        let (body, torso) = preview_stack_positions(anchor, 1.5, 8);
        // Row 8 is a headgear-zero row (`OffsetsPlayerHeadgear[8].Y == 0`),
        // so the composite shift is the -2 scaled by 1.5 -> -3.
        assert_eq!(body, [770.0, 183.0]);
        assert_eq!(torso, [770.0, 180.0]);
        // s = 1 is the card preview: the old `pos + (-10, -10)` holds.
        let (body1, torso1) = preview_stack_positions(anchor, 1.0, 0);
        assert_eq!(body1, [780.0, 209.0]);
        assert_eq!(torso1, body1);
        // The old unscaled formula lands 24*(s - 1) = 12 px lower at s = 1.5.
        assert_eq!(
            (body[1] - (anchor[1] + 18.0 - 28.0 * 1.5)).abs(),
            12.0
        );
    }

    /// c2084 (a16-200) — FindFrame's eye group writes `rotation` for the
    /// five demon-eye variants 190-194 (`NPC.cs:74942-74979`: `atan2(vy, vx)`
    /// right, `+ 3.14` literal left), so the draw gate must admit them like
    /// DemonEye/WanderingEye.
    #[test]
    fn the_five_eye_variants_are_in_the_rotation_gate() {
        for kind in [
            NpcKind::CataractEye,
            NpcKind::SleepyEye,
            NpcKind::DialatedEye,
            NpcKind::GreenEye,
            NpcKind::PurpleEye,
        ] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.vx = 2.0;
            n.vy = 1.0;
            n.find_frame();
            assert!(
                (n.rotation - 1.0f32.atan2(2.0)).abs() < 1e-6,
                "{kind:?}: right-flight aim"
            );
            assert!(npc_rotation_allowed(kind), "{kind:?}: admitted");
            n.vx = -2.0;
            n.find_frame();
            assert!(
                (n.rotation - (1.0f32.atan2(-2.0) + 3.14)).abs() < 1e-6,
                "{kind:?}: left-flight aim + 3.14"
            );
            assert!(npc_rotation_allowed(kind), "{kind:?}: still admitted");
        }
    }
}

/// The task/offsets pins: the three audit claims the branch fixes, each
/// recomputed against the C# source before the fix was written.
#[cfg(test)]
mod offset_fix {
    use super::*;

    fn bare(kind: NpcKind) -> Npc {
        Npc::new(kind, 100.0, 100.0, 1, 0.0)
    }

    fn sheet(w: f32, h: f32) -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        }
    }

    /// CLAIM-1: `Main.cs:25633` positions the frame at
    /// `pos.Y + height - frame_h * scale + 4 + num47 + num46` because the
    /// Draw's `origin = halfSize` cancels the formula's `+ halfSize.Y *
    /// scale` term — pivot-only. Type 4 has no `num47`/`num46` arms, so the
    /// EoC top is 110 - 166 + 4 = -52; the v2 model drew it at
    /// -28 + (107 - 83) = -4, 48 px too low.
    #[test]
    fn eoc_top_matches_the_csharp_formula() {
        let n = bare(NpcKind::EyeOfCthulhu);
        let (w, h) = n.kind.size();
        let t = sheet(110.0, 996.0);
        let (_, fh, _, pos) = boss_draw(Some(&t), 6, &n, w, h);
        let top = pos[1] + generic_anchor_shift_y(&n, h, fh);
        assert!(
            (top - n.y - (-52.0)).abs() < 1e-4,
            "EoC top offset {:+} px, the C# anchor wants -52",
            top - n.y
        );
    }

    /// CLAIM-2: `Main.NPCAddHeight`'s default is 0 (`Main.cs:22423`) and the
    /// 13f arm (`Main.cs:22456-22459`) covers the Devourer's 7/8/9 only
    /// (`NPCID.cs:11085-11089`); Zombie is 3 (`NPCID.cs:10531`) and has no
    /// arm of its own.
    #[test]
    fn zombie_has_no_npc_add_height() {
        assert!(
            (npc_add_height(&bare(NpcKind::Zombie)) - 0.0).abs() < 1e-4,
            "Zombie's NPCAddHeight must be the default 0, got {}",
            npc_add_height(&bare(NpcKind::Zombie))
        );
        assert!(
            (npc_add_height(&bare(NpcKind::DevourerHead)) - 13.0).abs() < 1e-4,
            "the Devourer keeps its 13"
        );
    }

    /// CLAIM-3 (the guide half): the town NPC's drawn top follows the same
    /// collapse — 40 - 56 + 4 = -12; the v2 model drew -8, 4 px too low.
    #[test]
    fn town_npc_top_uses_the_csharp_formula() {
        let n = bare(NpcKind::Guide);
        let (w, h) = n.kind.size();
        let t = sheet(40.0, 1456.0);
        let (_, fh, _, pos) = humanoid_draw(Some(&t), 26, &n, w, h);
        let top = pos[1] + generic_anchor_shift_y(&n, h, fh);
        assert!(
            (top - n.y - (-12.0)).abs() < 1e-4,
            "Guide top offset {:+} px, the C# anchor wants -12",
            top - n.y
        );
    }

    /// `Main.cs:47057-47062` + `NPC.cs:6863-6873`: the health-bar gate is
    /// active/shimmer/`ShowLife` — `dontTakeDamage` hides the bar unless the
    /// kind defaults `dontTakeDamageStillShowLife` (only 412, the solar
    /// crawltipede head, `NPC.cs:15279-15280`). A damaged town NPC DOES
    /// show its bar (the C# gate has no townNPC term).
    #[test]
    fn the_health_bar_gate_follows_show_life() {
        let mut n = bare(NpcKind::Slime);
        assert!(
            !npc_shows_health_bar(&n),
            "full HP shows nothing (life != lifeMax, Main.cs:47062)"
        );
        n.hp = n.max_hp - 1;
        assert!(npc_shows_health_bar(&n), "a damaged ordinary mob shows");
        n.hp = 0;
        assert!(!npc_shows_health_bar(&n), "dead shows nothing");
        n.hp = 10;
        n.shimmer_transparency = 0.5;
        assert!(!npc_shows_health_bar(&n), "shimmered shows nothing");
        n.shimmer_transparency = 0.0;
        n.dont_take_damage = true;
        assert!(!npc_shows_health_bar(&n), "ShowLife is false under dontTakeDamage");
        n.kind = NpcKind::SolarCrawltipedeHead;
        assert!(npc_shows_health_bar(&n), "412 keeps dontTakeDamageStillShowLife");
        // The cultist's ritual phase (`Main.cs:47155`'s ai[0] == 5 term).
        let mut c = bare(NpcKind::AncientCultist);
        c.hp = c.max_hp - 1;
        assert!(npc_shows_health_bar(&c));
        c.ai[0] = 5.0;
        assert!(!npc_shows_health_bar(&c), "the ritual clone draws no bar");
        // A damaged town NPC keeps its bar — the C# gate is life != lifeMax
        // && ShowLife, nothing about townNPC (`Main.cs:47062`).
        let mut g = bare(NpcKind::Guide);
        assert!(!npc_shows_health_bar(&g), "a full-HP town NPC shows no bar");
        g.hp = g.max_hp - 1;
        assert!(npc_shows_health_bar(&g), "a damaged town NPC shows its bar");
        // `Main.cs:47155`: `!expertMode || type != 266` — the Brain of
        // Cthulhu loses its bar in expert/master worlds.
        let mut b = bare(NpcKind::BrainOfCthulhu);
        b.hp = b.max_hp - 1;
        // `NPC.cs:12480` SetDefaults sets `dontTakeDamage = true` (the
        // Creeper shield, ShowLife false); the AI clears it once the
        // creepers are gone, which is when the bar shows.
        assert!(!npc_shows_health_bar(&b), "shielded Brain hides its bar");
        b.dont_take_damage = false;
        assert!(npc_shows_health_bar(&b));
        assert!(!npc_shows_health_bar_expert(&b, true));
        // c19858: the skip list / worm dispatch key on the vanilla NPC.type
        // (`wire_net_id`), NOT the folded bestiary `cs_id` (DevourerBody's
        // cs_id is the head's 7, its type is 8): the folded body is skipped,
        // the Destroyer body (135) and the Probe (139) are not.
        assert!(!npc_shows_health_bar(&bare(NpcKind::DevourerBody)));
        assert!(!npc_shows_health_bar(&bare(NpcKind::GiantWormBody)));
        let mut d = bare(NpcKind::TheDestroyerBody);
        d.hp = d.max_hp - 1;
        assert!(npc_shows_health_bar(&d));
        let mut p = bare(NpcKind::Probe);
        p.hp = p.max_hp - 1;
        assert!(npc_shows_health_bar(&p));
        assert_eq!(worm_health_bar_tail(7), Some(9));
        assert_eq!(worm_health_bar_tail(8), None);
    }

    /// `Main.cs:47064-47149`: the boss-scale 1.5 list covers every shipped
    /// boss id, not just King Slime and the Eye; ordinary mobs stay 1.
    #[test]
    fn the_boss_health_bar_scale_list_matches_the_shipped_kinds() {
        for kind in [
            NpcKind::EyeOfCthulhu,      // 4
            NpcKind::SkeletronHead,     // 35
            NpcKind::SkeletronHand,     // 36
            NpcKind::KingSlime,         // 50
            NpcKind::WallOfFlesh,       // 113
            NpcKind::WallOfFleshEye,    // 114
            NpcKind::Retinazer,         // 125
            NpcKind::Spazmatism,        // 126
            NpcKind::SkeletronPrime,    // 127
            NpcKind::PrimeCannon,       // 128
            NpcKind::PrimeSaw,          // 129
            NpcKind::PrimeVice,         // 130
            NpcKind::PrimeLaser,        // 131
            NpcKind::QueenBee,          // 222
            NpcKind::Golem,             // 245
            NpcKind::GolemHead,         // 246
            NpcKind::GolemFistLeft,     // 247
            NpcKind::GolemFistRight,    // 248
            NpcKind::GolemHeadFree,     // 249
            NpcKind::Plantera,          // 262
            NpcKind::BrainOfCthulhu,    // 266
            NpcKind::DukeFishron,       // 370 (S1-D-3 W-9)
            NpcKind::AncientCultist,    // 439
            NpcKind::DD2Betsy,          // 551
            NpcKind::DD2DarkMage,       // 564
            NpcKind::DD2DarkMageT3,     // 565
            NpcKind::DD2OgreT2,         // 576
            NpcKind::DD2OgreT3,         // 577
            NpcKind::WyvernHead,        // 87 (`Main.cs:47138-47140`)
            NpcKind::BloodEelHead,      // 454 (`Main.cs:47141-47145`)
            NpcKind::DuneSplicerHead,   // 510
            NpcKind::CultistDragonHead, // 621
        ] {
            assert_eq!(npc_health_bar_scale(kind), 1.5, "{kind:?}");
        }
        assert_eq!(npc_health_bar_scale(NpcKind::Slime), 1.0);
        assert_eq!(npc_health_bar_scale(NpcKind::Zombie), 1.0);
        assert_eq!(npc_health_bar_scale(NpcKind::Guide), 1.0);
        // The Destroyer family's bar is 1.5x (`Main.cs:47157-47159`); the
        // shared smoothed draw itself is [`draw_npc_health_bars`]'s arm.
        assert_eq!(npc_health_bar_scale(NpcKind::TheDestroyer), 1.5);
        assert_eq!(npc_health_bar_scale(NpcKind::TheDestroyerBody), 1.5);
        assert_eq!(npc_health_bar_scale(NpcKind::TheDestroyerTail), 1.5);
    }
}

/// W4-d38 sheets phase — the frame-strip witnesses for the wave's kinds:
/// every draw arm's sheet is packed (`STATIC_SHEET_NAMES` + the `D38_*` rows
/// feeding `npc_sheets`), every kind's row count matches the verbatim
/// `Main.npcFrameCount` table (`Main.cs:2047-2119`), and the REAL retail dims
/// (measured by tools/_d38_dims.py through atlas_sim's LZX/XNB reader) divide
/// into whole `SetFrameSize` rows (`NPC.cs:67525-67533` integer division).
/// WRITTEN, NOT RUN (code-only mode).
#[cfg(test)]
mod d38_sheet_tests {
    use super::*;

    /// (kind, real sheet w, real sheet h, rows) — the dims decoded from
    /// `assets/Content/Images/NPC_<id>.xnb` (tools/_d38_dims.json).
    const STRIPS: &[(NpcKind, f32, f32, u32)] = &[
        (NpcKind::RaggedCaster, 40.0, 168.0, 3),
        (NpcKind::RaggedCasterOpenCoat, 40.0, 168.0, 3),
        (NpcKind::Necromancer, 40.0, 168.0, 3),
        (NpcKind::NecromancerArmored, 44.0, 168.0, 3),
        (NpcKind::DiabolistRed, 42.0, 168.0, 3),
        (NpcKind::DiabolistWhite, 40.0, 170.0, 3), // 170/3 = 56 r2 (the C# drops the 2 px tail)
        (NpcKind::BoneLee, 44.0, 896.0, 16),
        (NpcKind::GiantCursedSkull, 52.0, 384.0, 6),
        (NpcKind::Paladin, 66.0, 816.0, 12),
        (NpcKind::SkeletonSniper, 68.0, 1260.0, 21),
        (NpcKind::TacticalSkeleton, 60.0, 1260.0, 21),
        (NpcKind::SkeletonCommando, 60.0, 1200.0, 20),
        (NpcKind::AngryBonesBig, 40.0, 896.0, 16),
        (NpcKind::AngryBonesBigMuscle, 40.0, 840.0, 15),
        (NpcKind::AngryBonesBigHelmet, 40.0, 840.0, 15),
        (NpcKind::BirdBlue, 30.0, 120.0, 5),
        (NpcKind::BirdRed, 30.0, 120.0, 5),
        (NpcKind::Squirrel, 50.0, 192.0, 6),
        (NpcKind::Mouse, 20.0, 96.0, 6),
        (NpcKind::Raven, 44.0, 270.0, 5),
        (NpcKind::SlimeMasked, 40.0, 56.0, 2),
        (NpcKind::BunnySlimed, 48.0, 280.0, 7),
        (NpcKind::HoppinJack, 48.0, 80.0, 2),
        (NpcKind::Ghost, 40.0, 224.0, 4),
        (NpcKind::DemonEyeOwl, 48.0, 64.0, 2),
        (NpcKind::DemonEyeSpaceship, 40.0, 64.0, 2),
        (NpcKind::SkeletonTopHat, 32.0, 896.0, 16),
        (NpcKind::SkeletonAstonaut, 42.0, 840.0, 15),
        (NpcKind::SkeletonAlien, 36.0, 896.0, 16),
        (NpcKind::PumpkingBlade, 106.0, 86.0, 1),
        (NpcKind::SlimeRibbonWhite, 38.0, 76.0, 2),
        (NpcKind::SlimeRibbonYellow, 38.0, 76.0, 2),
        (NpcKind::SlimeRibbonGreen, 38.0, 76.0, 2),
        (NpcKind::SlimeRibbonRed, 38.0, 76.0, 2),
        (NpcKind::BunnyXmas, 48.0, 280.0, 7),
    ];

    /// Every wave kind draws its OWN sheet, the row count is the verbatim
    /// `Main.npcFrameCount` value, and the real strip divides into whole rows
    /// (`NPC.SetFrameSize`'s integer division — the 286 tail is the ONE
    /// non-multiple, kept as the C# drops it).
    #[test]
    fn w4_d38_the_strips_divide_into_their_vanilla_rows() {
        assert_eq!(STRIPS.len(), 35, "the wave so far");
        for &(kind, w, h, rows) in STRIPS {
            let net = texture_net_id(kind);
            // The blade's `cs_id` folds onto the Pumpking's 327 (the S1-F-3
            // invariant, `npc/data.rs:8618-8623`); its own DRAW sheet is
            // NPC_328 (`to_u16`/`texture_net_id`), so pin that explicitly.
            if kind == NpcKind::PumpkingBlade {
                assert_eq!(net, 328, "PumpkingBlade draws its own sheet");
            } else {
                assert_eq!(net, kind.cs_id(), "{kind:?} draws its own sheet");
            }
            assert_eq!(npc_rows(net), rows, "{kind:?}: NPC_{net} rows");
            let t = BgTex { uv: [0.0, 0.0, 1.0, 1.0], w, h };
            let fh = vanilla_row_h(&t, rows);
            assert_eq!(fh, (h as i32 / rows as i32) as f32, "{kind:?} row height");
            if net != 286 {
                assert_eq!(h as i32 % rows as i32, 0, "{kind:?}: whole rows");
            } else {
                assert_eq!(h as i32 % rows as i32, 2, "NPC_286's 2 px tail");
            }
            // The draw arm's own arithmetic: pumpkin_moon_draw keeps the
            // sheet width and centres the row on the box.
            let n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            let (bw, bh) = kind.size();
            let (_, dfh, size, pos) = pumpkin_moon_draw(Some(&t), rows, &n, bw, bh);
            assert_eq!(dfh, fh, "{kind:?}: draw row == SetFrameSize row");
            assert_eq!(size, [w, fh], "{kind:?}: the frame keeps the sheet width");
            // `Main.cs:25179`: `(float)(rCurrentNPC.width / 2)` — integer
            // division (`HoppinJack`'s 37-wide box halves to 18, not 18.5).
            let half_w = (bw as i32 / 2) as f32;
            assert_eq!(pos, [100.0 + half_w - w * 0.5, 100.0 + bh * 0.5 - fh * 0.5]);
            // The frame the machine walks stays inside the strip.
            let uv = npc_frame_uv(&t, fh, rows - 1);
            assert!(uv[3] <= 1.0 + 1e-6, "{kind:?}: the last row stays in-bounds");
        }
    }

    /// The M4-NPC-3v audit, d38 edition: every sheet the wave's draw arms ask
    /// `npc_sheet` for is in the packing list, and the `D38_*` rows feeding
    /// `npc_sheets` are exactly the wave's 35 net ids.
    #[test]
    fn w4_d38_every_draw_sheet_is_packed() {
        use crate::assets::STATIC_SHEET_NAMES;
        let all: Vec<u32> = D38_B1_SHEETS.iter().chain(D38_B2_SHEETS)
            .chain(D38_B3_SHEETS).chain(D38_B4_SHEETS).chain(D38_B5_SHEETS)
            .chain(D38_B6_SHEETS).chain(D38_B7_SHEETS).copied().collect();
        assert_eq!(all.len(), 35);
        for &id in &all {
            let name = format!("NPC_{id}");
            assert!(STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} has a D38 row but is never packed");
        }
        for &(kind, _, _, _) in STRIPS {
            let net = texture_net_id(kind);
            assert!(all.contains(&(net as u32)), "NPC_{net} has no D38 row");
        }
    }

    /// W4-d38 crossnote — the rotation census matches the writers:
    /// the eight IN kinds' ported machines write `rotation` (the writers
    /// the sheets phase cited), `find_frame`/the AI step leaves it non-zero,
    /// and `npc_rotation_allowed` (the test-only rotation census, NOT the
    /// draw gate) admits exactly those eight — so their bodies take the
    /// `push_sprite_rot` centre-rotation path on `n.rotation != 0.0`
    /// (the draw rotates every kind on that condition alone, C#
    /// `Main.cs:26089`). The 27 OUT kinds' machines write no tilt and stay
    /// OUT of the census (the census in docs/ANALYSIS.md).
    #[test]
    fn w4_d38_crossnote_the_rotation_gate_consumes_the_writers() {
        // The FindFrame writers: run the real machine arms.
        for (kind, vx, vy) in [
            (NpcKind::DemonEyeOwl, 3.0f32, 1.0f32),
            (NpcKind::DemonEyeSpaceship, -3.0, 1.0),
            (NpcKind::Ghost, 2.0, 0.0),
            (NpcKind::BirdBlue, 2.0, 1.0),
            (NpcKind::BirdRed, -2.0, 1.0),
            (NpcKind::Raven, 2.0, 1.0),
        ] {
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.vx = vx;
            n.vy = vy;
            n.find_frame();
            assert_ne!(n.rotation, 0.0, "{kind:?}: the machine writes a tilt");
            assert!(npc_rotation_allowed(kind), "{kind:?}: the census admits it");
            // The eyes' atan2 (+3.14 left, NPC.cs:74019-74031); the
            // ghost/birds/raven's vx*0.1 (:74858/:73634/:73589).
            let want = match kind {
                NpcKind::DemonEyeOwl | NpcKind::DemonEyeSpaceship => {
                    if vx > 0.0 { vy.atan2(vx) } else { vy.atan2(vx) + 3.14 }
                }
                _ => vx * 0.1,
            };
            assert!((n.rotation - want).abs() < 1e-6, "{kind:?} tilt value");
            // The census admits a kind whose machine writes rotation, and
            // non-zero rotation is the draw's rotated-path condition
            // (`n.rotation != 0.0` alone; the census is not a draw gate).
            assert!(n.rotation != 0.0 && npc_rotation_allowed(n.kind));
        }
        // The AI-machine writers (the style-10 skull's aim and the style-59
        // blade's atan2+1.57) — the gate admits both; the writers themselves
        // are witnessed in npc_ai_style10::the_rotation_follows_the_aim… and
        // npc_ai_style59::the_ladder_push_and_rotation_gate (the 1.57f
        // literal, not π/2).
        for kind in [NpcKind::GiantCursedSkull, NpcKind::PumpkingBlade] {
            assert!(npc_rotation_allowed(kind), "{kind:?}: IN");
        }
        // The 27 OUT kinds: the census refuses them (their machines never
        // write a rotation). The census is not a draw gate — a forced value
        // on an OUT kind would still reach a rotated draw, exactly as in C#
        // (Main.cs:26089 passes rCurrentNPC.rotation for every NPC).
        for &(kind, _, _, _) in STRIPS {
            if matches!(
                kind,
                NpcKind::GiantCursedSkull | NpcKind::BirdBlue | NpcKind::BirdRed
                    | NpcKind::Raven | NpcKind::DemonEyeOwl
                    | NpcKind::DemonEyeSpaceship | NpcKind::Ghost
                    | NpcKind::PumpkingBlade
            ) {
                continue;
            }
            assert!(!npc_rotation_allowed(kind), "{kind:?}: OUT");
        }
        assert_eq!(STRIPS.iter().filter(|&&(k, _, _, _)| npc_rotation_allowed(k)).count(), 8);
    }
}

#[cfg(test)]
mod hide_layer_tests {
    use super::*;

    fn mk(kind: NpcKind, uid: u32) -> Npc {
        let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
        n.uid = uid;
        n
    }

    /// J3-4: the five ported `hide = true` `SetDefaults` rows (`NPC.cs:14098`/
    /// `:14116`/`:14138`/`:14173`/`:16010`). The sixth C# row (492, cited in
    /// [`flying_dutchman_cannon_hide_is_a_documented_deviation`]) is a
    /// recorded deviation, not a parity row.
    #[test]
    fn hidden_kinds_match_the_csharp_set_defaults() {
        use NpcKind::*;
        for kind in [
            MoonLordHead,
            MoonLordHand,
            MoonLordCore,
            MoonLordLeechBlob,
            DD2EterniaCrystal,
        ] {
            assert!(kind.hide_default(), "{kind:?}: the C# hide row");
            assert!(mk(kind, 1).hide, "{kind:?}: ctor carries it");
        }
        for kind in [Slime, Zombie, Antlion, WallOfFlesh, MoonLordFreeEye] {
            assert!(!kind.hide_default(), "{kind:?}: visible");
            assert!(!mk(kind, 1).hide, "{kind:?}: ctor default false");
        }
    }

    /// Documented deviation (docs/ANALYSIS.md, "492 FlyingDutchmanCannon"):
    /// C# `SetDefaults` sets `hide = true` for 492 (`NPC.cs:14703`), but the
    /// port draws 492 through its own dedicated arm instead of inside the
    /// 491 ship arm, so `hide_default()` omits it on purpose (`npc/data.rs`).
    #[test]
    fn flying_dutchman_cannon_hide_is_a_documented_deviation() {
        use NpcKind::*;
        assert!(
            !FlyingDutchmanCannon.hide_default(),
            "port deviation: 492 is drawn by its own arm, so hide stays false"
        );
        assert!(!mk(FlyingDutchmanCannon, 1).hide, "ctor keeps it visible");
    }

    /// J3-4: `Main.cs:39109-39179` - the Moon Moon list needs an active
    /// core (`ai[0] >= 0`) plus BOTH hands (`ai[2]` 0/1) and the head,
    /// all carrying the core's `ai[3]` link.
    #[test]
    fn moon_moon_needs_the_core_and_all_three_parts() {
        use NpcKind::*;
        let mut core = mk(MoonLordCore, 7);
        core.ai[0] = 0.0;
        let mut h0 = mk(MoonLordHand, 8);
        h0.ai[2] = 0.0;
        h0.carrier_uid = 7;
        let mut h1 = mk(MoonLordHand, 9);
        h1.ai[2] = 1.0;
        h1.carrier_uid = 7;
        let mut head = mk(MoonLordHead, 10);
        head.carrier_uid = 7;
        let all = vec![core.clone(), h0.clone(), h1.clone(), head.clone()];
        let (mask, order) = moon_moon_cache(&all);
        assert!(mask.iter().all(|b| *b), "all four parts draw");
        // B06: `DrawCacheNPCsMoonMoon` appends core -> hand0 -> hand1 -> head
        // (`Main.cs:39151-39162`) and `DrawCachedNPCs` walks it FORWARD.
        assert_eq!(order, vec![0, 1, 2, 3]);
        // The spawn-in (`ai[0] == -1`) holds the parts back.
        let mut spawning = core.clone();
        spawning.ai[0] = -1.0;
        let mask = moon_moon_cache(&[spawning, h0.clone(), h1.clone(), head.clone()]).0;
        assert!(mask.iter().all(|b| !*b), "ai[0] < 0 draws nothing");
        // A missing head leaves the core out (`num4 == -1`).
        let mask = moon_moon_cache(&[core.clone(), h0.clone(), h1.clone()]).0;
        assert!(mask.iter().all(|b| !*b), "no head: no Moon Moon list");
        // A hand linked to a different core does not qualify.
        let mut stray = h1.clone();
        stray.carrier_uid = 99;
        let mask = moon_moon_cache(&[core, h0, stray, head]).0;
        assert!(mask.iter().all(|b| !*b), "foreign carrier");
        // A uid-less core (the lunar.rs push / a debug spawn) still links:
        // the spawn drain copies the core's 0 uid into every part's
        // carrier_uid, and there is only one Moon Lord.
        let mut c0 = mk(MoonLordCore, 0);
        c0.ai[0] = 0.0;
        let mut p0 = mk(MoonLordHand, 11);
        p0.ai[2] = 0.0;
        p0.carrier_uid = 0;
        let mut p1 = mk(MoonLordHand, 12);
        p1.ai[2] = 1.0;
        p1.carrier_uid = 0;
        let mut ph = mk(MoonLordHead, 13);
        ph.carrier_uid = 0;
        let mask = moon_moon_cache(&[c0, p0, p1, ph]).0;
        assert!(mask.iter().all(|b| *b), "uid-less core still draws");
    }

    /// J3-4: the per-pass membership (`!hide` + `behindTiles` + the cache
    /// classification).
    #[test]
    fn npc_draw_pass_membership() {
        use NpcKind::*;
        let crystal = mk(DD2EterniaCrystal, 1);
        assert!(npc_in_pass(&crystal, &[], 0, NpcDrawPass::BehindNonSolid));
        assert!(!npc_in_pass(&crystal, &[], 0, NpcDrawPass::Front));
        assert!(!npc_in_pass(&crystal, &[], 0, NpcDrawPass::BehindTiles));
        let leech = mk(MoonLordLeechBlob, 2);
        for pass in [
            NpcDrawPass::Front,
            NpcDrawPass::BehindTiles,
            NpcDrawPass::BehindNonSolid,
        ] {
            assert!(!npc_in_pass(&leech, &[], 0, pass), "401 draws nowhere");
        }
        let zombie = mk(Zombie, 3);
        assert!(npc_in_pass(&zombie, &[], 0, NpcDrawPass::Front));
        assert!(!npc_in_pass(&zombie, &[], 0, NpcDrawPass::BehindTiles));
        let wof = mk(WallOfFlesh, 4);
        assert!(npc_in_pass(&wof, &[], 0, NpcDrawPass::BehindTiles));
        assert!(!npc_in_pass(&wof, &[], 0, NpcDrawPass::Front));
        // The chunk-capture buckets keep the pre-J3-4 all-behind split.
        assert!(npc_in_pass(&wof, &[], 0, NpcDrawPass::CaptureBehind));
        assert!(npc_in_pass(&zombie, &[], 0, NpcDrawPass::CaptureFront));
        // `Main.cs:39166-39177`: the two extra cache passes.
        let mut suckler = mk(BrainSuckler, 5);
        suckler.ai[0] = 5.0;
        // The AI (`NPC.cs:37195`) hides the attached suckler; mirror it.
        suckler.hide = true;
        assert!(npc_in_pass(&suckler, &[], 0, NpcDrawPass::OverPlayers));
        assert!(!npc_in_pass(&suckler, &[], 0, NpcDrawPass::Front));
        // The C# gate is `type == 421 && ai[0] == 5f` (`Main.cs:39166`), not
        // `hide`: an attached suckler whose hide is false still draws over
        // players, and a hidden suckler with ai[0] != 5 does not. The
        // Front pass itself (`Main.cs:22748-22754`) only tests
        // `!hide && behindTiles == behindTiles`, so that hand-made
        // ai[0] == 5 / hide == false NPC stays in Front too (the real AI
        // latches hide, `NPC.cs:37195`).
        let mut visible = mk(BrainSuckler, 9);
        visible.ai[0] = 5.0;
        visible.hide = false;
        assert!(npc_in_pass(&visible, &[], 0, NpcDrawPass::OverPlayers));
        assert!(npc_in_pass(&visible, &[], 0, NpcDrawPass::Front));
        let mut hidden = mk(BrainSuckler, 10);
        hidden.ai[0] = 0.0;
        hidden.hide = true;
        assert!(!npc_in_pass(&hidden, &[], 0, NpcDrawPass::OverPlayers));
        let unattached = mk(BrainSuckler, 6);
        assert!(!npc_in_pass(&unattached, &[], 0, NpcDrawPass::OverPlayers));
        let flare = mk(SolarFlare, 7);
        let goop = mk(SolarGoop, 8);
        assert!(npc_in_pass(&flare, &[], 0, NpcDrawPass::NPCProjectiles));
        assert!(npc_in_pass(&goop, &[], 0, NpcDrawPass::NPCProjectiles));
        assert!(!npc_in_pass(&zombie, &[], 0, NpcDrawPass::NPCProjectiles));
        assert!(!npc_in_pass(&flare, &[], 0, NpcDrawPass::OverPlayers));
        assert!(NpcDrawPass::MoonMoon.is_behind());
        assert!(!NpcDrawPass::Front.is_behind());
        assert!(!NpcDrawPass::CaptureFront.is_behind());
        assert!(!NpcDrawPass::NPCProjectiles.is_behind());
        assert!(!NpcDrawPass::OverPlayers.is_behind());
    }

    /// deep_render_npc §2/§5: the Old One's Army families use the shared
    /// Centre-anchor block (`Main.cs:23609-24002`), so they must take only
    /// the flat `num46/num47` nudge, never the generic bottom `+4`.
    #[test]
    fn dd2_support_kinds_ride_the_centre_anchor() {
        use NpcKind::*;
        for kind in [
            DD2GoblinT1,
            DD2GoblinT2,
            DD2GoblinT3,
            DD2JavelinT1,
            DD2JavelinT2,
            DD2JavelinT3,
            DD2GoblinBomberT1,
            DD2GoblinBomberT2,
            DD2GoblinBomberT3,
            DD2SkeletonT1,
            DD2SkeletonT3,
            // F459 c2087 (a16-019): the DD2 Lightning Bug (578).
            DD2LightningBug,
            DD2WyvernT1,
            DD2WyvernT2,
            DD2WyvernT3,
            DD2KoboldFlyerT2,
            DD2KoboldFlyerT3,
            DD2KoboldWalkerT2,
            DD2KoboldWalkerT3,
            DD2WitherBeast,
            DD2WitherBeastT3,
            DD2DrakinT2,
            DD2DrakinT3,
        ] {
            assert!(uses_dd2_centre(kind), "{kind:?}");
        }
        // The dedicated arms (Betsy/Ogre/Dark Mage) compute their own anchor.
        for kind in [DD2Betsy, DD2OgreT2, DD2OgreT3, DD2DarkMage, DD2DarkMageT3] {
            assert!(!uses_dd2_centre(kind), "{kind:?}");
        }
        // The support block's `num47` rows still apply.
        assert_eq!(npc_anchor_nudge(&mk(DD2SkeletonT1, 0)), -2.0);
        assert_eq!(npc_anchor_nudge(&mk(DD2WitherBeastT3, 1)), -3.0);
        assert_eq!(npc_anchor_nudge(&mk(DD2GoblinT2, 2)), 0.0);
        // F459 c2087 (a16-019): the `case 566/567/578` overwrite.
        assert_eq!(npc_anchor_nudge(&mk(DD2LightningBug, 0)), -2.0);
    }

    /// c2104 (a16-001) — `NPCID.Sets.SearchSpawnSlotsInReverse`
    /// (`NPCID.cs:4811`) gives the Golem body 245 the highest spawn slot and
    /// its parts 246-249 the lowest (`NPC.GetAvailableNPCSlot`,
    /// `NPC.cs:81776-81807`), so the C# `maxNPCs-1 -> 0` walk
    /// (`Main.cs:22748`) draws the body first and the head/fists on top. The
    /// dense port Vec stores the body before the parts, so `npc_draw_order`
    /// keys the body ahead and the parts behind.
    #[test]
    fn golem_body_draws_before_its_head_and_fists() {
        use NpcKind::*;
        let npcs = vec![
            mk(Zombie, 1),
            mk(Golem, 2),
            mk(GolemFistLeft, 3),
            mk(GolemFistRight, 4),
            mk(GolemHead, 5),
            mk(GolemHeadFree, 6),
        ];
        let order = npc_draw_order(&npcs);
        assert_eq!(order.len(), 6);
        let pos = |kind: NpcKind| {
            order
                .iter()
                .position(|&i| npcs[i].kind == kind)
                .unwrap_or(usize::MAX)
        };
        let body = pos(Golem);
        assert_eq!(body, 0, "the body is the topmost slot");
        for part in [GolemFistLeft, GolemFistRight, GolemHead, GolemHeadFree] {
            assert!(
                body < pos(part),
                "{part:?} draws after the Golem body"
            );
        }
        // The unrelated zombie keeps its place between the two groups.
        assert_eq!(pos(Zombie), 1);
    }

    /// c2088 (a16-219) — `NPC.ShouldEmpressBeEnraged`'s remix arm scans the
    /// FIRST `Main.npc` slot with `type == 636` (`NPC.cs:46494-46502`); the
    /// draw feeds that slot's centre as `EmpressEnv::remix_scan_center`.
    #[test]
    fn empress_remix_scan_uses_the_first_636_slot() {
        use NpcKind::*;
        let first = mk(EmpressOfLight, 1);
        let expected = first.center();
        let mut second = mk(EmpressOfLight, 2);
        second.x += 400.0;
        second.y += 4000.0;
        let list = vec![mk(Zombie, 3), first, second];
        assert_eq!(empress_remix_scan_center(&list), Some(expected));
        let no_empress = vec![mk(Zombie, 4), mk(Golem, 5)];
        assert_eq!(empress_remix_scan_center(&no_empress), None);
    }
}

/// F460 — rendered-behaviour witnesses for the six `entities.rs` clusters.
#[cfg(test)]
mod f460_tests {
    use super::super::player_layers::PlayerPart;
    use super::*;
    use tr_core::lighting::LightMode;

    fn world() -> tr_core::World {
        tr_core::World::new("f460".into(), 200, 800)
    }

    /// `armor_effect_ghosts` over a fresh frame-pinned RNG (`LegacyPlayerRenderer.cs:429-460`
    /// shares one `Main.rand` across the subtle shake and the shadow-dodge pair).
    fn ghosts(
        p: &Player,
        armor: ArmorKinds,
        t: f32,
        seed: i32,
    ) -> Vec<crate::player_dodge_draw::DodgeGhost> {
        armor_effect_ghosts(
            p,
            armor,
            t,
            &mut tr_core::unified_random::UnifiedRandom::new(seed),
        )
    }

    fn tex() -> Option<BgTex> {
        Some(BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 16.0,
            h: 16.0,
        })
    }

    /// c2089 (a16-020) — every bestiary-credit fold in `try_entry_for_npc`
    /// still draws its OWN `TextureAssets.Npc[type]` sheet (`NPCID.cs`
    /// constants: `:11085-11101`, `:11305-11309`, `:11563-11569`, `:12449`):
    /// the wildcard `kind.net_id()` returned the folded head (7/10/13/117/
    /// 245...), so each fold-input kind maps to its own `NPC_<id>`.
    #[test]
    fn f460_every_folded_kind_keeps_its_own_texture_sheet() {
        use NpcKind::*;
        let folded: &[(NpcKind, u16)] = &[
            (DevourerBody, 8),
            (DevourerTail, 9),
            (GiantWormBody, 11),
            (GiantWormTail, 12),
            (BoneSerpentBody, 40),
            (BoneSerpentTail, 41),
            (EaterOfWorldsBody, 14),
            (EaterOfWorldsTail, 15),
            (TheDestroyerBody, 135),
            (TheDestroyerTail, 136),
            (LeechBody, 118),
            (LeechTail, 119),
            (WyvernLegs, 88),
            (WyvernBody, 89),
            (WyvernBody2, 90),
            (WyvernBody3, 91),
            (WyvernTail, 92),
            (VileSpit, 112),
            (DiggerBody, 96),
            (DiggerTail, 97),
            (SeekerBody, 99),
            (SeekerTail, 100),
            (GolemHead, 246),
            (GolemFistLeft, 247),
            (GolemFistRight, 248),
            (GolemHeadFree, 249),
            (DetonatingBubble, 371),
            (Sharkron2, 373),
            (GoldfishWalker, 230),
            (JungleCreeper, 236),
            (BloodCrawler, 239),
            (ArmedZombie, 430),
            (ArmedZombieEskimo, 431),
            (ArmedZombiePincussion, 432),
            (ArmedZombieSlimed, 433),
            (ArmedZombieSwamp, 434),
            (ArmedZombieTwiggy, 435),
            (ArmedZombieCenx, 436),
            (BoneThrowingSkeleton, 449),
            (CultistDragonBody1, 455),
            (CultistDragonBody2, 456),
            (CultistDragonBody3, 457),
            (CultistDragonBody4, 458),
            (CultistDragonTail, 459),
            (MothronEgg, 478),
            (BartenderUnconscious, 579),
            (ArmedTorchZombie, 591),
            (GoldGoldfishWalker, 593),
            (Seagull2, 603),
            (Grebe2, 609),
            (BloodEelBody, 622),
            (BloodEelTail, 623),
            (Duck2, 363),
            (DuckWhite2, 365),
            (TruffleWormDigger, 375),
            (CultistArcherWhite, 380),
            (LihzahrdCrawler, 199),
            (BlackRecluse, 163),
            (Crawdad2, 495),
            (GiantShelly2, 497),
            (Salamander, 498),
            (Salamander3, 500),
            (Salamander4, 501),
            (Salamander5, 502),
            (Salamander6, 503),
            (Salamander7, 504),
            (Salamander8, 505),
            (Salamander9, 506),
            (BoneThrowingSkeleton2, 450),
            (BoneThrowingSkeleton3, 451),
            (BoneThrowingSkeleton4, 452),
            (OwlMimic, 689),
        ];
        for &(kind, own) in folded {
            assert_eq!(
                texture_net_id(kind),
                own,
                "{kind:?} draws its own NPC_{own}"
            );
        }
        // The credit fold itself is unchanged: only the DRAW sheet is fixed.
        // `net_id()` is `NPC.netID`: the Golem parts are not remapped by
        // `ContentSamples.ModifyNPCIds`, so they read their own vanilla type
        // (246/248), while the worm segments still fold onto their heads
        // (Devourer 7, Leech 117) — the bestiary credit fold.
        assert_eq!(GolemHead.net_id(), 246);
        assert_eq!(GolemFistRight.net_id(), 248);
        assert_eq!(DevourerBody.net_id(), 7);
        assert_eq!(LeechTail.net_id(), 117);
    }

    /// c2091 (a16-073) / c20014 — `PlayerDrawLayers.cs:2617-2618`: every layer
    /// (dyed or not, rotated or not) uses the `(int)`-cast screen position —
    /// truncation toward zero, never round-to-nearest — and the rotation is a
    /// separate `DrawData` argument (no rotation exemption).
    #[test]
    fn f460_dyed_unrotated_layer_snaps_to_screen_pixels() {
        let screen = Vec2::new(1280.0, 720.0);
        let cam = Vec2::new(1000.37, 2000.61);
        let zoom = 1.5;
        let base = LayerSprite {
            part: PlayerPart::Head,
            pos: [1234.567, 2345.891],
            size: [40.0, 56.0],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0, 1.0, 1.0, 1.0],
            rotation: 0.0,
            dye: 5,
        };
        let snapped = layer_top_left(&base, cam, zoom, screen);
        assert_eq!(snapped, snap_to_screen(base.pos, cam, zoom, screen));
        assert_ne!(snapped, base.pos, "fractional world position must snap");
        let raw_sx = (base.pos[0] - cam.x) * zoom + screen.x * 0.5;
        let raw_sy = (base.pos[1] - cam.y) * zoom + screen.y * 0.5;
        let sx = (snapped[0] - cam.x) * zoom + screen.x * 0.5;
        let sy = (snapped[1] - cam.y) * zoom + screen.y * 0.5;
        // `(int)` truncation: raw sy 877.9215 -> 877, not round()'s 878.
        assert!((sx - raw_sx.trunc()).abs() < 1e-3, "sx {sx} vs {}", raw_sx.trunc());
        assert!((sy - raw_sy.trunc()).abs() < 1e-3, "sy {sy} vs {}", raw_sy.trunc());
        assert!(
            (sy - raw_sy.round()).abs() > 0.5,
            "truncates toward zero, not round-to-nearest (sy {sy})"
        );
        // Rotated (dyed) layers snap too: the `(int)` cast is unconditional
        // and the rotation rides as a separate argument.
        let rotated = LayerSprite {
            rotation: 0.3,
            ..base
        };
        assert_eq!(layer_top_left(&rotated, cam, zoom, screen), snapped);
        assert_ne!(layer_top_left(&rotated, cam, zoom, screen), rotated.pos);
    }

    /// c2092 (a16-021, a16-022) — `PlayerDrawSet.cs:318-338` forces `isSitting`
    /// for mounts 17/23/45 with the seat offsets left zero; `:352-357` +
    /// `PlayerDrawLayers.cs:4222` rotate the sleep pose about
    /// `Position + rotationOrigin`, where `Position` includes the sleeping
    /// `posOffset2` (`PlayerSleepingHelper.cs:37`).
    #[test]
    fn f460_mount_sitting_and_sleep_rotation_pivot_match_the_draw_set() {
        let w = world();
        let p = Player::spawn(&w);
        assert_eq!(sitting_draw_state(&p), (false, [0.0, 0.0], 0));
        for id in [17, 23, 45] {
            let mut m = p.clone();
            assert!(m.set_mount(id, false), "mount {id} equips");
            assert_eq!(
                sitting_draw_state(&m),
                (true, [0.0, 0.0], 0),
                "mount {id} forces isSitting without seat offsets (PlayerDrawSet.cs:327-338)"
            );
        }
        let mut other = p.clone();
        assert!(other.set_mount(0, false), "Rudolph equips");
        assert_eq!(sitting_draw_state(&other), (false, [0.0, 0.0], 0));
        // Chair sitting keeps its GetSittingOffsetInfo pair.
        let mut chair = p.clone();
        chair.sitting = true;
        chair.seat_pos_offset = (3.0, -2.0);
        chair.seat_y_offset = -4;
        assert_eq!(sitting_draw_state(&chair), (true, [3.0, -2.0], -4));

        // Sleep offset: the SetOffsetbyBed row mirrored to the facing.
        let mut s = Player::spawn(&w);
        s.sleeping = true;
        s.sleeping_style = 15; // [-7, -3]
        s.facing = 1;
        assert_eq!(sleeping_pos_offset(&s), [-7.0, -3.0]);
        s.facing = -1;
        assert_eq!(sleeping_pos_offset(&s), [7.0, -3.0]);
        // Pivot = (position + gfxOffY + posOffset2) + Size/2.
        s.x = 100.0;
        s.y = 200.0;
        s.gfx_off_y = 5.0;
        s.full_rotation_origin = (10.0, 21.0);
        let off = sleeping_pos_offset(&s);
        assert_eq!(off, [7.0, -3.0]);
        assert_eq!(sleeping_rotation_pivot(&s, off), [117.0, 223.0]);
    }

    /// c2095 (a16-023) — `Player.cs:36103-36105` + `:36283`:
    /// `SetArmorEffectVisuals` reads the visible `head/body/legs`, which take
    /// the social/vanity slots first; the functional-only argument must not
    /// hide a vanity set's ghosts.
    #[test]
    fn f460_armor_effect_ghosts_follow_the_visible_armor_slots() {
        let w = world();
        let mut p = Player::spawn(&w);
        p.stealth = 1.0;
        // Functional Shadow set -> 3 trail ghosts (head/body/legs slots 5).
        assert_eq!(ghosts(&p, [102, 101, 100], 0.0, 9).len(), 3);
        // Empty functional slots -> no ghosts...
        assert!(ghosts(&p, [0, 0, 0], 0.0, 9).is_empty());
        // ...but the SAME set in the vanity slots still arms the effect.
        p.equipped[10] = 102; // Shadow Helmet (head slot 5)
        p.equipped[11] = 101; // Shadow Scalemail (body slot 5)
        p.equipped[12] = 100; // Shadow Greaves (legs slot 5)
        let vanity = ghosts(&p, [0, 0, 0], 0.0, 9);
        assert_eq!(
            vanity.len(),
            3,
            "visible/vanity set arms the shadow trails (Player.cs:36103)"
        );
    }

    /// c19822 — `LegacyPlayerRenderer.cs:429-460`: the subtle shake's 8
    /// `Next(-20, 21)` draws and the shadow-dodge pair's 2 `Next(-10, 11)`
    /// draws share ONE continuing `Main.rand` stream (subtle first, then
    /// shadow dodge); the port must not reseed for the shadow-dodge pair.
    #[test]
    fn c19822_shadow_dodge_alpha_continues_the_subtle_stream() {
        let w = world();
        let mut p = Player::spawn(&w);
        p.stealth = 1.0;
        // D-Town set: head 111 / body 73 / legs 62 -> armorEffectDrawShadowSubtle.
        let subtle_set = [1580, 1581, 1582];
        let mut rng = tr_core::unified_random::UnifiedRandom::new(9);
        let subtle = armor_effect_ghosts(&p, subtle_set, 0.0, &mut rng);
        assert_eq!(
            subtle.len(),
            8,
            "the outline ring (4) plus subtle's 4 jitter copies"
        );
        let pair = crate::player_dodge_draw::shadow_dodge_ghosts(2.0, &mut rng).unwrap();
        let mut want = tr_core::unified_random::UnifiedRandom::new(9);
        for _ in 0..8 {
            let _ = want.next_range(-20, 21);
        }
        let a = 0.5 + want.next_range(-10, 11) as f32 * 0.005;
        let b = 0.5 + want.next_range(-10, 11) as f32 * 0.005;
        assert_eq!(pair[0].shadow, a, "+count copy rides the continuing stream");
        assert_eq!(pair[1].shadow, b, "-count copy follows");
    }

    /// p00764 — `SetArmorEffectVisuals` gates: invis clears outline/shadow/
    /// subtle (`LegacyPlayerRenderer.cs:300-304`), the slime mount 3 shadow
    /// requires `!SlimeDontHyperJump` (`Player.cs:37385`, `:4111-4121`), the
    /// Dead-Cells down-dash arms the shadow (`:37410-37413`), and the
    /// Basilisk trail requires an active mount 14 above `RunSpeed/2`
    /// (`:37401-37404`), not a stale charge.
    #[test]
    fn p00764_armor_effect_visuals_gates() {
        let w = world();
        let shadow_set = [102, 101, 100];
        let mut p = Player::spawn(&w);
        p.stealth = 1.0;
        // Invis clears the outline/shadow/subtle flags.
        assert_eq!(ghosts(&p, shadow_set, 0.0, 9).len(), 3);
        p.invis = true;
        assert!(ghosts(&p, shadow_set, 0.0, 9).is_empty());
        p.invis = false;

        // Down-dash arms the shadow.
        p.is_performing_jump_down_dash = true;
        assert_eq!(ghosts(&p, [0, 0, 0], 0.0, 9).len(), 3);
        p.is_performing_jump_down_dash = false;

        // Slime mount type 3, wet and jump released -> SlimeDontHyperJump
        // suppresses the shadow; holding jump arms it.
        assert!(p.mount.set_mount(3, false).is_some());
        p.vy = 1.0;
        p.wet_slime = 5;
        p.control_jump = false;
        assert!(ghosts(&p, [0, 0, 0], 0.0, 9).is_empty());
        p.control_jump = true;
        assert_eq!(ghosts(&p, [0, 0, 0], 0.0, 9).len(), 3);

        // Basilisk: a stale charge without the type-14 mount draws nothing.
        let _ = p.mount.dismount();
        p.basilisk_charge = 1.0;
        assert!(ghosts(&p, [0, 0, 0], 0.0, 9).is_empty());
        // Active mount 14 above RunSpeed/2 -> 3 copies from basiliskCharge*3.
        assert!(p.mount.set_mount(14, false).is_some());
        p.vx = p.mount.run_speed() / 2.0;
        assert!(ghosts(&p, [0, 0, 0], 0.0, 9).is_empty());
        p.vx = p.mount.run_speed() / 2.0 + 1.0;
        assert_eq!(ghosts(&p, [0, 0, 0], 0.0, 9).len(), 3);
    }

    /// c2097 (a16-025) — the ghost copies pass the `DrawPlayer` shadow into
    /// the draw set (`LegacyPlayerRenderer.cs:296/457/471`), so the
    /// shadow-gated layers drop and every colour is scaled by `1 - shadow`
    /// (`PlayerDrawSet.cs:441-455`); the CTG/solar/beetle early-returns are
    /// the same `shadow != 0` gates (`PlayerDrawLayers.cs:3132/4053/4132`).
    #[test]
    fn f460_ghost_shadow_drops_the_shadow_gated_layers() {
        let w = world();
        let mut p = Player::spawn(&w);
        p.portable_stool_in_use = true;
        p.electrified = true;
        p.set_forbidden = true;
        p.webbed = true;
        p.vy = 1.0;
        p.eyebrella_cloud = true;
        p.solar_shields = 1;
        p.owned_large_gems = 1;
        p.beetle_offense = true;
        p.beetle_orbs = 1;
        p.misc_counter = 0;
        let a = PlayerAssets {
            portable_stool: tex(),
            electrified: tex(),
            forbidden_ring: tex(),
            forbidden_glow: tex(),
            webbed_back: tex(),
            webbed_front: tex(),
            eyebrella_cloud: tex(),
            solar_shields: [tex(), None, None],
            gems: [tex(), None, None, None, None, None, None],
            beetle_orb: tex(),
            ..Default::default()
        };
        let lookups = crate::assets::Lookups::default();
        let light = LightMap::new();
        let style = LightStyle::for_mode(LightMode::Color);
        let live = player_draw_layers_with_shadow(
            &a, &lookups, &p, None, [0, 0, 0], &light, &style, 0.0, 0.0, 0, 255, &w, None,
        );
        let live_parts: Vec<PlayerPart> = live.iter().map(|l| l.part).collect();
        for part in [
            PlayerPart::PortableStool,
            PlayerPart::ElectrifiedBack,
            PlayerPart::ForbiddenRing,
            PlayerPart::WebbedBack,
            PlayerPart::Eyebrella,
            PlayerPart::SolarShield,
            PlayerPart::Ctg,
            PlayerPart::BeetleOrb,
        ] {
            assert!(live_parts.contains(&part), "shadow 0 keeps {part:?}");
        }
        let ghost = player_draw_layers_with_shadow(
            &a, &lookups, &p, None, [0, 0, 0], &light, &style, 0.0, 0.5, 0, 255, &w, None,
        );
        let ghost_parts: Vec<PlayerPart> = ghost.iter().map(|l| l.part).collect();
        for part in [
            PlayerPart::PortableStool,
            PlayerPart::ElectrifiedBack,
            PlayerPart::ForbiddenRing,
            PlayerPart::WebbedBack,
            PlayerPart::Eyebrella,
            PlayerPart::SolarShield,
            PlayerPart::Ctg,
        ] {
            assert!(!ghost_parts.contains(&part), "shadow 0.5 drops {part:?}");
        }
        // BeetleOrb is dropped by the ghost filter (BeetleBuff's :4132 gate).
        assert!(!retain_ghost_layer(PlayerPart::BeetleOrb));
        assert!(!retain_ghost_layer(PlayerPart::Ctg));
        assert!(!retain_ghost_layer(PlayerPart::SolarShield));
        assert!(retain_ghost_layer(PlayerPart::Head));
    }

    /// c2098 (a16-026) — `LegacyPlayerRenderer.DrawGhost`
    /// (`LegacyPlayerRenderer.cs:525-526`): the `mouseTextColor` base scales
    /// RGB only (`Lighting.GetColor`'s `ToVector3` drops the old alpha and
    /// the `Color(Vector3)` ctor sets A = 255), so the ghost alpha is the
    /// immune/shadow factor times the `1 - Math.Max(0.5, shadow - 0.5)` cut.
    #[test]
    fn f460_ghost_alpha_does_not_scale_by_mouse_text_base() {
        let light = [0.8, 0.6, 0.4];
        let mtc = 200u8;
        let base = (mtc / 2 + 100) as f32 / 255.0; // 200/255
        // Body copy (shadow 0, immune 0): A = 1 * 1 * 0.5, RGB = light*base.
        let body = ghost_color(light, mtc, 0, 0.0);
        assert!((body[0] - light[0] * base).abs() < 1e-6);
        assert!((body[1] - light[1] * base).abs() < 1e-6);
        assert!((body[2] - light[2] * base).abs() < 1e-6);
        assert!(
            (body[3] - 0.5).abs() < 1e-6,
            "A must not carry the mtc base: {}",
            body[3]
        );
        // Trail copy (shadow 0.5, immune 0): num = 0.5, cut = 0.5 -> A = 0.25.
        let trail = ghost_color(light, mtc, 0, 0.5);
        assert!((trail[0] - light[0] * base * 0.5).abs() < 1e-6);
        assert!((trail[3] - 0.25).abs() < 1e-6, "trail A {}", trail[3]);
        // immuneAlpha > 125 is fully transparent.
        let t = ghost_color(light, mtc, 130, 0.0);
        assert_eq!(t, [0.0, 0.0, 0.0, 0.0]);
        // immuneAlpha 51: num = 204/255, body cut 0.5.
        let immune = ghost_color(light, mtc, 51, 0.0);
        assert!((immune[3] - (204.0 / 255.0) * 0.5).abs() < 1e-6);
    }
}

#[cfg(test)]
mod f461_tests {
    use super::*;

    fn bare(kind: NpcKind) -> Npc {
        Npc::new(kind, 100.0, 100.0, 1, 0.0)
    }

    fn sheet(w: f32, h: f32) -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        }
    }

    /// c2106 (a16-031) — `Main.cs:26088-26089`: ChaosBall/BurningSphere/
    /// WaterSphere have no special draw arm; the generic block draws the
    /// sheet's native WxH frame at `[x + w/2 - W/2, y + h - H + 4]` (origin
    /// halfSize, scale 1), i.e. `pumpkin_moon_draw(tex, 1, ...)` plus the
    /// shared `generic_anchor_shift_y` bottom shift.
    #[test]
    fn f461_spheres_use_the_generic_anchor() {
        for kind in [
            NpcKind::ChaosBall,
            NpcKind::BurningSphere,
            NpcKind::WaterSphere,
        ] {
            assert!(uses_generic_anchor(kind), "{kind:?} rides the shared shift");
            let n = bare(kind);
            assert_eq!(n.scale, 1.0, "{kind:?} default scale");
            let (w, h) = n.size();
            let tex = sheet(20.0, 20.0);
            let (_, fh, size, pos) = pumpkin_moon_draw(Some(&tex), 1, &n, w, h);
            assert_eq!(fh, 20.0);
            assert_eq!(size, [20.0, 20.0]);
            let x = pos[0] + npc_anchor_nudge_x(&n);
            let top = pos[1] + generic_anchor_shift_y(&n, h, fh);
            assert!((x - (n.x + w * 0.5 - 10.0)).abs() < 1e-4, "{kind:?} x {x}");
            assert!(
                (top - (n.y + h - 20.0 + 4.0)).abs() < 1e-4,
                "{kind:?} top {top}"
            );
        }
    }

    /// c2117 (a16-108/109) — `NPC.GetAlpha`'s Flocko (352) and DD2LanePortal
    /// (549) arms (`NPC.cs:94879-94882`, `:94925-94930`).
    #[test]
    fn f461_flocko_and_lane_portal_get_alpha() {
        let c = [0.2f32, 0.4, 0.6];
        let fade = 0.5f32;
        let flocko = npc_get_alpha_f461(NpcKind::Flocko, c, fade);
        assert_eq!(flocko, [1.0, 1.0, 1.0, 200.0 / 255.0]);
        let portal = npc_get_alpha_f461(NpcKind::DD2LanePortal, c, fade);
        for (i, want) in [66.0 / 255.0, 81.0 / 255.0, 96.0 / 255.0].into_iter().enumerate() {
            assert!((portal[i] - want).abs() < 1e-6, "channel {i}: {}", portal[i]);
        }
        assert!((portal[3] - 127.0 / 255.0).abs() < 1e-6, "A {}", portal[3]);
    }

    /// c2102 (a16-029/a16-093) — the `PlayerDrawHeadLayers` helpers ported for
    /// the map head icon (`Player.cs:4552-4950`, `PlayerDrawHeadSet.cs:147-155`).
    #[test]
    fn f461_map_head_offsets_and_base() {
        // HeightMapOffset lifts the head anchor (`PlayerDrawHeadSet.cs:155`).
        assert_eq!(map_head_base_local(0), [-16.0, -14.0]);
        assert_eq!(map_head_base_local(34), [-16.0, -48.0]);
        // GetFaceHeadOffsetFromHelmet (`Player.cs:4877-4894`), mirrored by dir.
        assert_eq!(map_face_head_offset(20, 10, 1.0), [0.0, -2.0]);
        assert_eq!(map_face_head_offset(221, 17, -1.0), [0.0, -2.0]);
        assert_eq!(map_face_head_offset(196, 13, -1.0), [-2.0, 0.0]);
        assert_eq!(map_face_head_offset(196, 1, 1.0), [0.0, 0.0]);
        // GetHelmetOffsetAddonFromFaceHead (`Player.cs:4686-4731`).
        assert_eq!(map_helmet_face_head_addon(16, 12, 1.0), [2.0, 0.0]);
        assert_eq!(map_helmet_face_head_addon(59, 10, -1.0), [0.0, -2.0]);
        assert_eq!(map_helmet_face_head_addon(26, 18, 1.0), [2.0, -2.0]);
        assert_eq!(map_helmet_face_head_addon(117, 11, 1.0), [-4.0, 0.0]);
        // GetBeardDrawOffset(minimap: true) (`Player.cs:4822-4850`).
        assert_eq!(map_beard_draw_offset(165, 1.0), [8.0, 0.0]);
        assert_eq!(map_beard_draw_offset(146, -1.0), [-2.0, 0.0]);
        assert_eq!(map_beard_draw_offset(1, 1.0), [0.0, 0.0]);
        // GetFaceDrawOffset (`Player.cs:4552-4641`): face 19 y -6, face 22
        // +2 x on head 283, face 22 y -2 on the listed heads. The C#
        // `GetFaceDrawOffset(...) * Directions` (PlayerDrawHeadLayers.cs:77,
        // :413, :423, :433) is `GetFaceDrawOffset` (already `* Directions`)
        // times `Directions` again = absolute, so facing does not mirror it.
        assert_eq!(map_face_draw_offset(19, 1), [0.0, -6.0]);
        assert_eq!(map_face_draw_offset(22, 283), [2.0, 0.0]);
        assert_eq!(map_face_draw_offset(22, 3), [0.0, -2.0]);
        assert_eq!(map_face_draw_offset(1, 270), [8.0, 0.0]);
        assert_eq!(map_face_draw_offset(22, 240), [2.0, -2.0]);
    }

    /// c2101 (a16-028) — the front-arm/front-shoulder order gate
    /// (`PlayerDrawLayers.cs:3713-3715`, `PlayerDrawSet.cs:1937-1988`).
    #[test]
    fn f461_preview_shoulder_gate_matches_the_preview_rows() {
        // Rows 3 and 4 (jump/fall) keep the default true (`PlayerDrawSet.cs:1974-1983`).
        for row in [0u32, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19] {
            assert!(
                shoulder_over_front_arm(row),
                "row {row} draws the shoulder over the arm"
            );
        }
        for row in [1u32, 2, 5] {
            assert!(
                !shoulder_over_front_arm(row),
                "row {row} draws the shoulder under the arm"
            );
        }
    }
}

#[cfg(test)]
mod f462_tests {
    use super::*;

    fn bare(kind: NpcKind) -> Npc {
        Npc::new(kind, 100.0, 100.0, 1, 0.0)
    }

    fn sheet(w: f32, h: f32) -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        }
    }

    /// c2118 (a16-017) — `Main.cs:24204` (`type == 657`) draws the body with
    /// `spriteEffects ^ SpriteEffects.FlipHorizontally` over the generic
    /// `spriteDirection == 1` flip (`Main.cs:23566-23570`), so the body flips
    /// when `spriteDirection != 1`.
    #[test]
    fn f462_queen_slime_body_flip_is_inverted() {
        assert!(
            !queen_slime_body_flip(1),
            "spriteDirection 1: Flip ^ Flip = None"
        );
        assert!(queen_slime_body_flip(-1), "spriteDirection -1 flips");
        assert!(queen_slime_body_flip(0), "spriteDirection 0 flips");
        let t = sheet(360.0, 1952.0);
        let n = bare(NpcKind::QueenSlimeBoss);
        let base = queen_slime_frame_uv(&t, n.frame());
        let flipped = flip_uv(base, queen_slime_body_flip(-1));
        let straight = flip_uv(base, queen_slime_body_flip(1));
        assert_eq!(flipped, [base[2], base[1], base[0], base[3]]);
        assert_eq!(straight, base);
    }

    /// A4 p00770 — `Main.cs:24111`: the Queen Slime's `color19` is
    /// `Color.Lerp(Color.White, npcColor, 0.5f)` (opaque), used raw for the
    /// wings (`:24114`) and through `GetAlpha` for the body (`:24204`).
    #[test]
    fn p00770_queen_slime_color19_lerps_white_and_npc_color() {
        assert_eq!(queen_slime_color19([0.0, 0.0, 0.0]), [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(queen_slime_color19([1.0, 1.0, 1.0]), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(queen_slime_color19([0.2, 0.4, 1.0]), [0.6, 0.7, 1.0, 1.0]);
    }

    /// c2120 (a16-076) — `Main.cs:24696`: the pillar glow ghosts draw with
    /// `new Color(64, 64, 64, 0) * rCurrentNPC.Opacity` (alpha 0 = the
    /// additive shader path), at the body's rotation/halfSize pivot.
    #[test]
    fn f462_pillar_ghost_tint_is_additive_64_grey() {
        let t = pillar_ghost_tint(1.0);
        for i in 0..3 {
            assert!((t[i] - 64.0 / 255.0).abs() < 1e-6, "rgb {i} {}", t[i]);
        }
        assert_eq!(t[3], 0.0, "alpha 0 = additive path");
        let half = pillar_ghost_tint(0.5);
        assert!((half[0] - 32.0 / 255.0).abs() < 1e-6, "Opacity scale");
        assert_eq!(half[3], 0.0);
        let n = bare(NpcKind::SolarTower);
        assert_eq!(npc_rotation_origin(&n, 364.0, [174.0, 364.0]), [87.0, 182.0]);
    }

    /// c2121/c2122 (a16-033/a16-077) — `Main.cs:26217`/`:26222` draw the
    /// Prime `Bone_Eyes`/`Bone_Laser` glow with `new Color(200, 200, 200, 0)`
    /// and the body `spriteEffects` flip; `Main.cs:26161` draws the
    /// Retinazer's `EyeLaser` with `new Color(255, 255, 255, 0)`; c2124
    /// `Main.cs:26157` draws the Destroyer segments' glow with
    /// `new Color(255, 255, 255, 0) * (1 - alpha/255)`, while the Probe (139)
    /// is a separate arm (`Main.cs:26163-26166`) with the plain unfaded
    /// `Color(255, 255, 255, 0)` (A4 p01932 c20017).
    #[test]
    fn f462_glow_tints_are_additive() {
        assert_eq!(PRIME_GLOW_TINT[3], 0.0, "alpha 0 = additive");
        for i in 0..3 {
            assert!((PRIME_GLOW_TINT[i] - 200.0 / 255.0).abs() < 1e-6);
        }
        assert_eq!(EYE_LASER_GLOW_TINT, [1.0, 1.0, 1.0, 0.0]);
        let fade = 1.0 - 51.0 / 255.0;
        let d = destroyer_glow_tint(fade);
        for i in 0..3 {
            assert!((d[i] - fade).abs() < 1e-6);
        }
        assert_eq!(d[3], 0.0);
        // The Probe (139) never takes the Destroyer alpha fade: at alpha 0
        // (fade 1) and alpha 255 (fade 0) it stays the plain white additive
        // tint, unlike the 134-136 segments (p01932 c20017).
        assert_eq!(destroyer_family_glow_tint(true, 1.0), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(destroyer_family_glow_tint(true, 0.0), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(destroyer_family_glow_tint(false, 0.0), [0.0, 0.0, 0.0, 0.0]);
        let seg = destroyer_family_glow_tint(false, fade);
        for i in 0..3 {
            assert!((seg[i] - fade).abs() < 1e-6);
        }
        // The glow UV follows the body's `sprite_dir == 1` flip.
        let t = sheet(140.0, 940.0);
        let base = npc_frame_uv(&t, 940.0 / 6.0, 0);
        let flip_dir = 1i32;
        assert_eq!(
            flip_uv(base, flip_dir > 0),
            [base[2], base[1], base[0], base[3]]
        );
        let flip_dir = -1i32;
        assert_eq!(flip_uv(base, flip_dir > 0), base);
    }

    /// c2124 (a16-111) — `Main.cs:23088-23090`: the Pumpking cloak anchors
    /// at `Center + (0, 80)` and samples `Lighting.GetColor` at that tile.
    #[test]
    fn f462_pumpking_cloak_anchors_below_the_centre() {
        let n = bare(NpcKind::Pumpking);
        let (w, h) = n.size();
        let (cx, cy) = n.center();
        let (anchor, (tx, ty)) = pumpking_cloak_anchor(&n);
        assert_eq!(anchor, [cx, cy + 80.0]);
        assert_eq!(
            (tx, ty),
            ((cx / TILE_PX) as i32, ((cy + 80.0) / TILE_PX) as i32)
        );
        assert!((anchor[0] - (n.x + w * 0.5)).abs() < 1e-4);
        assert!((anchor[1] - (n.y + h * 0.5 + 80.0)).abs() < 1e-4);
    }

    /// c2123 (a16-084) — the Retinazer's `EyeLaser` sheet (`Images/Eye_Laser`,
    /// AssetInitializer.cs:874) and the other AUDIT 3 follow-up sheets are
    /// packed in `assets.rs`'s `STATIC_SHEET_NAMES`, and `make_npc_assets`
    /// looks every one of them up under its exact packed name, so each field
    /// resolves to `Some` from the atlas (the old test only pinned
    /// `NpcAssets::default().eye_laser.is_none()`, which passed no matter
    /// what name the loader asked for — the `"EyeLaser"` typo).
    #[test]
    fn f462_followup_npc_sheets_resolve_from_the_packed_atlas() {
        let names = [
            "Wraith_Eyes",
            "Eye_Laser",
            "Arm_Bone",
            "Arm_Bone_3",
            "NPC_119",
            "NPC_248",
            "Extra_289",
        ];
        let images: Vec<tr_render::AtlasImage> = names
            .iter()
            .map(|name| tr_render::AtlasImage {
                name: (*name).to_string(),
                width: 4,
                height: 4,
                rgba: vec![0; 4 * 4 * 4],
                layout: tr_render::SheetLayout::Raw,
            })
            .collect();
        let atlas = Atlas::build(images, 256);
        let a = make_npc_assets(&atlas);
        for (name, present) in [
            ("Wraith_Eyes", a.wraith_eye.is_some()),
            ("Eye_Laser", a.eye_laser.is_some()),
            ("Arm_Bone", a.skeletron_arm.is_some()),
            ("Arm_Bone_3", a.skeletron_arm3.is_some()),
            ("NPC_119", a.leech_tail.is_some()),
            ("NPC_248", a.golem_fist_right.is_some()),
            ("Extra_289", a.extra_289.is_some()),
        ] {
            assert!(present, "{name} must resolve from the packed atlas");
        }
    }
}

#[cfg(test)]
mod f491_tests {
    use super::*;

    fn world() -> tr_core::World {
        tr_core::World::new("f491".into(), 200, 800)
    }

    /// `armor_effect_ghosts` over a fresh frame-pinned RNG.
    fn ghosts(
        p: &Player,
        armor: ArmorKinds,
        t: f32,
        seed: i32,
    ) -> Vec<crate::player_dodge_draw::DodgeGhost> {
        armor_effect_ghosts(
            p,
            armor,
            t,
            &mut tr_core::unified_random::UnifiedRandom::new(seed),
        )
    }

    /// c2093 (a16-201) — `Player.cs:56615-56618` (`GetHairColor`) and
    /// `PlayerDrawLayers.cs:4172` (`DrawPlayer_38_EyebrellaCloud`): both
    /// sample from the RAW `player.position` `(x, y)`, not the mount/sit/sleep/
    /// gfx-adjusted draw `Position`.
    #[test]
    fn c2093_hair_and_cloud_light_sample_the_raw_position() {
        let w = world();
        let mut p = Player::spawn(&w);
        p.x = 160.0;
        p.y = 160.0;
        p.gfx_off_y = 40.0;
        let (tx, ty_hair, ty_eyebrella) = hair_cloud_light_tiles(&p);
        let raw_tx = ((p.x + p.width * 0.5) / TILE_PX) as i32;
        let raw_hair = ((p.y + p.height * 0.25) / TILE_PX) as i32;
        let raw_eyebrella = ((p.y - 30.0) / TILE_PX) as i32;
        assert_eq!(tx, raw_tx);
        assert_eq!(ty_hair, raw_hair);
        assert_eq!(ty_eyebrella, raw_eyebrella);
        // The adjusted draw position (`+ gfx_off_y`) must NOT leak in.
        let adjusted_y = p.y + p.gfx_off_y;
        assert_ne!(
            ty_hair,
            ((adjusted_y + p.height * 0.25) / TILE_PX) as i32
        );
    }

    /// c2094 (a16-091) — `Player.cs:37473-37477`: the armor-slot trio
    /// head 4 / body 27 / legs 26 arms shadow+outline only with three
    /// effective dyes whose `Item.dye == 30` (Sky Blue and Black Dye, item
    /// 1026), not the Shadow Dye (2871, shader id 56).
    #[test]
    fn c2094_shadow_set_gate_checks_dye_shader_id_30() {
        let w = world();
        let mut p = Player::spawn(&w);
        p.stealth = 1.0;
        // Items: Gold Helmet (headSlot 4), Frost Breastplate (bodySlot 27),
        // Frost Leggings (legSlot 26) — `ArmorIDs.cs:41/740/1162`.
        let armor = [92, 685, 686];
        assert_eq!(registry::get(92).map_or(-1, |d| d.head_slot as i32), 4);
        assert_eq!(registry::get(685).map_or(-1, |d| d.body_slot as i32), 27);
        assert_eq!(registry::get(686).map_or(-1, |d| d.leg_slot as i32), 26);
        assert_eq!(registry::get(1026).map_or(-1, |d| d.dye), 30);
        assert_eq!(registry::get(2871).map_or(-1, |d| d.dye), 56);
        p.dye_slots[0] = 1026;
        p.dye_slots[1] = 1026;
        p.dye_slots[2] = 1026;
        assert!(!ghosts(&p, armor, 0.0, 7).is_empty());
        // Shadow Dye is shader id 56, not 30: no shadow/outline.
        p.dye_slots = [2871; 10];
        assert!(ghosts(&p, armor, 0.0, 7).is_empty());
    }

    /// c2103 (a16-220) — `Main.cs:47062`/`:47195` + `:22328-22339`: the
    /// Destroyer's shared bar is gated on the OUTER segment's
    /// `life != lifeMax`; DrawHealthBar then reads the head's life/max with
    /// only the `Health <= 0` early return, so a full head still draws 36 px.
    #[test]
    fn c2103_destroyer_bar_width_accepts_a_full_head() {
        assert_eq!(destroyer_bar_filled_width(1000, 1000), Some(36));
        assert_eq!(destroyer_bar_filled_width(500, 1000), Some(18));
        assert_eq!(destroyer_bar_filled_width(10, 1000), Some(3));
        assert_eq!(destroyer_bar_filled_width(2000, 1000), Some(36));
        assert_eq!(destroyer_bar_filled_width(0, 1000), None);
        assert_eq!(destroyer_bar_filled_width(-5, 1000), None);
        assert_eq!(destroyer_bar_filled_width(100, 0), Some(36));
    }

    /// c2107 (a16-096) — `Main.cs:26301-26304`: the Wraith's nine trail
    /// copies use `(110 - i*10)` grey on all four channels and
    /// `-velocity * i * 0.5`, i = 1..9.
    #[test]
    fn c2107_wraith_eye_trails_match_the_draw_loop() {
        let (off1, c1) = wraith_eye_trail(1, 4.0, -2.0);
        assert_eq!(off1, [-2.0, 1.0]);
        assert_eq!(c1, [100.0 / 255.0; 4]);
        let (off9, c9) = wraith_eye_trail(9, 4.0, -2.0);
        assert_eq!(off9, [-18.0, 9.0]);
        assert_eq!(c9, [20.0 / 255.0; 4]);
    }
}

#[cfg(test)]
mod f533_tests {
    use super::*;
    use glam::Vec2;

    /// F533 c2108 (a16-097): both port kinds are `NPCID.HallowBoss` 636 and
    /// must take `draw_empress` + skip the generic anchor shift; the remix
    /// 636 scan sees the alias too.
    #[test]
    fn c2108_hallow_boss_alias_shares_the_empress_draw() {
        assert!(!uses_generic_anchor(NpcKind::EmpressOfLight));
        assert!(
            !uses_generic_anchor(NpcKind::HallowBoss),
            "HallowBoss alias rides draw_empress, not the generic anchor"
        );
        // A4 p01932 c20031 — behavioural check instead of the old
        // `include_str!("entities.rs")` match-arm grep: both kinds are the
        // same `NPCID.HallowBoss` 636 sheet and the same kind predicates route
        // them off the generic path, so both reach `draw_empress`.
        assert_eq!(texture_net_id(NpcKind::HallowBoss), 636);
        assert_eq!(texture_net_id(NpcKind::EmpressOfLight), 636);
        assert_eq!(npc_rows(texture_net_id(NpcKind::HallowBoss)), 2);
        assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"NPC_636"));
        for kind in [NpcKind::EmpressOfLight, NpcKind::HallowBoss] {
            assert!(
                !uses_generic_anchor(kind),
                "{kind:?} rides draw_empress, not the generic anchor"
            );
            assert_eq!(texture_net_id(kind), texture_net_id(NpcKind::EmpressOfLight));
        }
        let n = Npc::new(NpcKind::HallowBoss, 100.0, 200.0, 1, 0.0);
        let c = empress_remix_scan_center(std::slice::from_ref(&n)).unwrap();
        assert_eq!(c, n.center());
        let e = Npc::new(NpcKind::EmpressOfLight, 5.0, 6.0, 1, 0.0);
        assert!(empress_remix_scan_center(std::slice::from_ref(&e)).is_some());
    }

    /// F533 c2109 (a16-098): `Main.cs:25882-25901` — the MagmaSnail (655)
    /// ±3.14 / 1.57 / 4.71 wall offsets gated on `ai[2] == 0`, and the
    /// `GetAlpha(Color.Orange)` tint.
    #[test]
    fn c2109_magma_snail_wall_nudges_and_orange_tint() {
        let mut n = Npc::new(NpcKind::MagmaSnail, 100.0, 100.0, 1, 0.0);
        assert_eq!(npc_anchor_nudge(&n), 0.0);
        assert_eq!(npc_anchor_nudge_x(&n), 0.0);
        n.rotation = 3.14;
        assert_eq!(npc_anchor_nudge(&n), 2.0);
        n.rotation = -3.14;
        assert_eq!(npc_anchor_nudge(&n), 2.0);
        n.rotation = 1.57;
        n.facing = -1;
        assert_eq!(npc_anchor_nudge_x(&n), 1.0);
        n.facing = 1;
        assert_eq!(npc_anchor_nudge_x(&n), -1.0);
        n.rotation = 4.71;
        assert_eq!(npc_anchor_nudge_x(&n), -1.0);
        n.facing = -1;
        assert_eq!(npc_anchor_nudge_x(&n), 1.0);
        n.ai[2] = 1.0;
        assert_eq!(npc_anchor_nudge(&n), 0.0, "ai[2] != 0 gates num47");
        assert_eq!(npc_anchor_nudge_x(&n), 0.0, "ai[2] != 0 gates num227");
        let t = magma_snail_tint();
        assert_eq!(t[0], 1.0);
        assert!((t[1] - 165.0 / 255.0).abs() < 1e-6);
        assert!((t[2] - 50.0 / 255.0).abs() < 1e-6);
        assert_eq!(t[3], 1.0);
    }

    /// c19929/c19930 — `Main.cs:25862-25880` (`else if (type == 360)`): the
    /// Glowing Snail carries the MagmaSnail's ±3.14 `num47 = 2` and ±1 X
    /// `num226` wall nudges, gated on `ai[2] == 0`.
    #[test]
    fn c19929_glowing_snail_wall_nudges() {
        let mut n = Npc::new(NpcKind::GlowingSnail, 100.0, 100.0, 1, 0.0);
        assert_eq!(npc_anchor_nudge(&n), 0.0);
        assert_eq!(npc_anchor_nudge_x(&n), 0.0);
        n.rotation = 3.14;
        assert_eq!(npc_anchor_nudge(&n), 2.0);
        n.rotation = -3.14;
        assert_eq!(npc_anchor_nudge(&n), 2.0);
        n.rotation = 1.57;
        n.facing = -1;
        assert_eq!(npc_anchor_nudge_x(&n), 1.0);
        n.facing = 1;
        assert_eq!(npc_anchor_nudge_x(&n), -1.0);
        n.rotation = 4.71;
        assert_eq!(npc_anchor_nudge_x(&n), -1.0);
        n.facing = -1;
        assert_eq!(npc_anchor_nudge_x(&n), 1.0);
        n.ai[2] = 1.0;
        assert_eq!(npc_anchor_nudge(&n), 0.0, "ai[2] != 0 gates num47");
        assert_eq!(npc_anchor_nudge_x(&n), 0.0, "ai[2] != 0 gates num226");
    }

    /// c19926/c19931 — the afterglow switch params (`Main.cs:23628-23835`)
    /// for the highlighted kinds.
    #[test]
    fn c19931_afterglow_params_match_the_switch() {
        let p521 = afterglow_params(
            &Npc::new(NpcKind::AncientCultistSquidhead, 0.0, 0.0, 1, 0.0),
            [0.5, 0.5, 0.5],
            0.0,
        )
        .unwrap();
        assert_eq!((p521.num52, p521.num53, p521.num55, p521.value4), (10, 2, 10, 0.3));
        let p661 = afterglow_params(
            &Npc::new(NpcKind::PrismaticLacewing, 0.0, 0.0, 1, 0.0),
            [0.5, 0.5, 0.5],
            0.0,
        )
        .unwrap();
        assert_eq!((p661.num57, p661.num59), (6, 6.0));
        assert!((p661.num58 - 1.0).abs() < 1e-6, "cos pulse peaks at t=0");
        let p546 = afterglow_params(
            &Npc::new(NpcKind::Tumbleweed, 0.0, 0.0, 1, 0.0),
            [0.5, 0.5, 0.5],
            0.0,
        )
        .unwrap();
        assert_eq!((p546.num52, p546.num53, p546.num55), (8, 2, 24));
        let p620 = afterglow_params(
            &Npc::new(NpcKind::GoblinShark, 0.0, 0.0, 1, 0.0),
            [0.5, 0.5, 0.5],
            0.0,
        )
        .unwrap();
        assert_eq!((p620.num52, p620.num53, p620.num55, p620.num57), (6, 2, 18, 4));
        assert!(
            afterglow_params(&Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0), [0.5; 3], 0.0)
                .is_none()
        );
    }

    /// F533 c2110 (a16-099): `Main.cs:26007-26041` — the 685 oldPos[9]
    /// wobble, the `-2f` Y and the grounded floor + 16-px X snap.
    #[test]
    fn c2110_bound_town_slime_old_wobble_and_snap() {
        let mut n = Npc::new(NpcKind::BoundTownSlimeOld, 100.0, 100.0, 1, 0.0);
        n.scale = 1.0;
        n.sprite_dir = 1;
        let (scale, rot, anchor) = bound_town_slime_old_draw(&n, [120.0, 140.0]);
        assert_eq!(scale, [1.0, 1.0], "no oldPos history -> n.scale");
        assert_eq!(rot, n.rotation);
        assert_eq!(anchor, [120.0, 138.0], "the arm's extra -2f Y");
        let (_, _, anchor) = bound_town_slime_old_draw(&n, [120.0, 140.0]);
        assert_eq!(anchor, [120.0, 138.0]);

        n.old_pos[9] = Vec2::new(n.x + 7.5, n.y);
        let (scale, rot, anchor) = bound_town_slime_old_draw(&n, [120.0, 140.0]);
        // A4 p01932 c20032 — independent C# literals (`Main.cs:26017-26023`):
        // len 7.5 -> sin(7.5/30*2pi) = 1, remap = 0.25 -> 1 + 0.25*0.25 = 1.0625;
        // rot = sin(7.5/20*2pi) * (pi/4) * 0.1 = 0.70710678 * 0.078539816 =
        // 0.05553604.
        assert!((scale[0] - 1.0625).abs() < 1e-6, "sx {}", scale[0]);
        assert_eq!(scale[1], 1.0, "dy 0 -> sin 0");
        assert!(
            (rot - 0.05553604).abs() < 1e-5,
            "rot {}",
            rot
        );
        assert_eq!(anchor, [120.0, 138.0], "anchor is not snapped by the pure transform");

        n.vy = 2.0;
        let (scale, rot, _) = bound_town_slime_old_draw(&n, [120.0, 140.0]);
        assert_eq!(scale, [1.0, 1.0], "airborne: no wobble");
        assert_eq!(rot, n.rotation);

        let z = Vec2::ZERO;
        assert_eq!(bound_town_slime_old_snap([33.5, 40.7], 0.0, z, 1.0, z), [32.0, 40.0]);
        assert_eq!(bound_town_slime_old_snap([47.5, 40.7], 0.0, z, 1.0, z), [48.0, 40.0]);
        assert_eq!(bound_town_slime_old_snap([18.5, 40.7], 0.0, z, 1.0, z), [18.0, 40.0]);
        assert_eq!(
            bound_town_slime_old_snap([33.5, 40.7], 1.0, z, 1.0, z),
            [33.5, 40.7],
            "vy != 0 keeps the unfloored anchor"
        );
        // Zoom 2: the floor + %16 snap run in pre-zoom screen units
        // (`vector61`), not zoomed backbuffer pixels: (20.25 - 0) + 0 = 20.25
        // -> floor 20 -> %16 = 4 (> 2 and < 14, kept) on X; Y floor(20.7).
        let screen = Vec2::new(0.0, 0.0);
        assert_eq!(
            bound_town_slime_old_snap([20.25, 20.7], 0.0, z, 2.0, screen),
            [20.0, 20.0]
        );
    }

    /// F533 c2111 (a16-100): `Main.cs:23262-23295` — the 693 Extra[289]
    /// ring's spawn/despawn ramp, hit-stun fade and rotation; Extra_289 is
    /// packed in `assets.rs`'s `STATIC_SHEET_NAMES`.
    #[test]
    fn c2111_librarian_skeleton_ring_ramp() {
        let mut n = Npc::new(NpcKind::LibrarianSkeleton, 100.0, 100.0, 1, 0.0);
        // A4 p01932 c20032 — precomputed C# vectors (`Main.cs:23262-23295`,
        // XNA byte-truncated `new Color(float, ...)`), not the helper formulas.
        n.local_ai = [10.0, 150.0, 0.0, 1.0];
        let (sc, rot, col) = librarian_skeleton_ring(&n);
        assert!((sc - 0.027777778).abs() < 1e-6, "fade-in scale {}", sc);
        assert!((rot - 0.16).abs() < 1e-6, "rot {}", rot);
        assert!((col[0] - 7.0 / 255.0).abs() < 1e-6, "fade-in R {}", col[0]);
        assert!((col[3] - 3.0 / 255.0).abs() < 1e-6, "fade-in A {}", col[3]);

        n.local_ai = [80.0, 150.0, 2.0, -1.0];
        let (sc, rot, col) = librarian_skeleton_ring(&n);
        assert!((sc - 1.04).abs() < 1e-6, "stun scale {}", sc);
        assert!((rot - (-1.28)).abs() < 1e-5, "stun rot {}", rot);
        assert!((col[0] - 242.0 / 255.0).abs() < 1e-6, "stun R {}", col[0]);
        assert!((col[3] - 121.0 / 255.0).abs() < 1e-6, "stun A {}", col[3]);

        n.local_ai = [120.0, 150.0, 0.0, 1.0];
        let (sc, rot, col) = librarian_skeleton_ring(&n);
        assert!((sc - 1.25).abs() < 1e-6, "fade-out scale {}", sc);
        assert!((rot - 2.345).abs() < 1e-5, "fade-out rot {}", rot);
        assert!((col[0] - 191.0 / 255.0).abs() < 1e-6, "fade-out R {}", col[0]);
        assert!((col[3] - 95.0 / 255.0).abs() < 1e-6, "fade-out A {}", col[3]);

        // A4 p01932 c20018 — Extra_289 is packed and resolved by the atlas
        // test above (the old `NpcAssets::default().extra_289.is_none()` only
        // pinned the derived Default).
        assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_289"));
    }

    /// F533 c2111 (a16-101/102): `Main.cs:24322-24341` — the Foxparks ghost
    /// row (`+18` rows), the deterministic copy-0-zero/jitter offsets and the
    /// `EmoteBubble.Draw` 6-tick pop gate.
    #[test]
    fn c2111_foxparks_ghost_row_offsets_and_bubble_gate() {
        let tex = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 384.0,
            h: 1242.0,
        };
        let g = foxparks_ghost_uv(&tex, 0);
        assert!(g[0].abs() < 1e-6);
        assert!((g[1] - 18.0 / 27.0).abs() < 1e-6, "row 0 + 18: {}", g[1]);
        assert!((g[2] - 1.0 / 6.0).abs() < 1e-6);
        assert!((g[3] - 19.0 / 27.0).abs() < 1e-6);
        let g = foxparks_ghost_uv(&tex, 21);
        assert!((g[0] - 2.0 / 6.0).abs() < 1e-6, "col 21/9 = 2");
        assert!((g[1] - 21.0 / 27.0).abs() < 1e-6, "row 3 + 18");
        assert!((g[2] - 3.0 / 6.0).abs() < 1e-6);
        assert!((g[3] - 22.0 / 27.0).abs() < 1e-6);

        // `Main.cs:24323-24331`: a local copy of `Main.TileFrameSeed`, two
        // discarded pulls for copy 0, then the 3rd/4th draws — the same for
        // every 696 in the frame (not keyed by uid/frame).
        let mut seed = tr_core::flame::tile_frame_seed_at(0.5);
        let _ = tr_core::flame::random_int(&mut seed, -1, 2);
        let _ = tr_core::flame::random_int(&mut seed, -1, 2);
        let exp = [
            tr_core::flame::random_int(&mut seed, -1, 2) as f32,
            tr_core::flame::random_int(&mut seed, -1, 2) as f32,
        ];
        let o = foxparks_ghost_offsets(0.5);
        assert_eq!(o[0], [0.0, 0.0], "copy 0 is zeroed after the draws");
        assert_eq!(o[1], exp, "copy 1 = 3rd/4th pull of the frame's TileFrameSeed");
        assert_eq!(o, foxparks_ghost_offsets(0.5), "same for every 696 in a frame");

        assert!(temporary_bubble_popping(60, 60));
        assert!(temporary_bubble_popping(55, 60));
        assert!(!temporary_bubble_popping(54, 60));
        assert!(!temporary_bubble_popping(6, 60));
        assert!(temporary_bubble_popping(5, 60));
        assert!(temporary_bubble_popping(1, 60));
    }

    /// F533 c2112 (a16-202): `Main.cs:25830-25846` / `:26588-26640` — the
    /// 471/477/479 trail colour/frame shift/anchor and the 662 glow.
    #[test]
    fn c2112_trails_colour_frame_shift_and_pos() {
        let c = [1.0, 0.5, 0.25];
        let col = npc_trail_color(c, 1);
        let exp_r = (0.5 * 255.0f64 * 9.0 / 20.0) as u8;
        let exp_g = (0.5 * 127.0f64 * 9.0 / 20.0) as u8;
        let exp_b = (0.5 * 63.0f64 * 9.0 / 20.0) as u8;
        assert!((col[0] - exp_r as f32 / 255.0).abs() < 1e-6);
        assert!((col[1] - exp_g as f32 / 255.0).abs() < 1e-6);
        assert!((col[2] - exp_b as f32 / 255.0).abs() < 1e-6);
        assert!((col[3] - exp_r as f32 / 255.0).abs() < 1e-6, "alpha = 255 ramp");

        let tex = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 48.0,
            h: 192.0,
        };
        let uv = npc_trail_frame_uv(&tex, 6, 0, 1, false);
        assert!((uv[1] - 5.0 / 6.0).abs() < 1e-6, "row 0 - 1 wraps to 5");
        assert!((uv[3] - 1.0).abs() < 1e-6);
        let uv = npc_trail_frame_uv(&tex, 6, 4, 1, false);
        assert!((uv[1] - 3.0 / 6.0).abs() < 1e-6);
        assert!((uv[3] - 4.0 / 6.0).abs() < 1e-6);

        let p = npc_trail_pos(Vec2::new(10.0, 20.0), 40.0, 60.0, 32.0, 50.0, 1.5, 22.0);
        assert!((p[0] - (10.0 + 20.0 - 24.0)).abs() < 1e-6, "x {}", p[0]);
        assert!((p[1] - (20.0 + 60.0 - 75.0 + 4.0 + 22.0)).abs() < 1e-6, "y {}", p[1]);

        let (n0, col0) = pirate_ghost_glow(0.0);
        assert!((n0 - 6.0).abs() < 1e-6);
        assert!((col0[1] - 50.0 / 255.0).abs() < 1e-6);
        assert!((col0[3] - 12.0 / 255.0).abs() < 1e-6);
        // `GlobalTimeWrappedHourly` is in seconds (`% 3600`), so the cosine
        // period is one second: 0.5 s is the trough (`4 + 2*cos(pi) = 2`).
        let (n_half, col_half) = pirate_ghost_glow(0.5);
        assert!((n_half - 2.0).abs() < 1e-4);
        assert!((col_half[1] - 16.0 / 255.0).abs() < 1e-5);
        assert!((col_half[3] - 4.0 / 255.0).abs() < 1e-5);
        let (n_wrap, _) = pirate_ghost_glow(3600.0);
        assert!((n_wrap - 6.0).abs() < 1e-4, "GlobalTimeWrappedHourly wrap");

        for kind in [
            NpcKind::GoblinSummoner,
            NpcKind::Mothron,
            NpcKind::MothronSpawn,
        ] {
            let n = Npc::new(kind, 0.0, 0.0, 1, 0.0);
            assert_eq!(n.trail_len, 10, "{kind:?} default TrailCacheLength");
        }
    }

    /// F533 c2114 (a16-105): `NPC.cs:94714-94722` — the Slime (type 1)
    /// GetAlpha self-colour `ai[1]` arms (including the `ai[1] == 8` +
    /// `Main.getGoodWorld` arm) and the two-pass tint composition.
    #[test]
    fn c2114_slime_self_color_arms() {
        let mut n = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        for v in [364.0f32, 1104.0, 365.0, 1105.0, 366.0, 1106.0] {
            n.ai[1] = v;
            assert!(slime_returns_own_color(&n, false), "ai[1] {v}");
            assert!(slime_returns_own_color(&n, true), "ai[1] {v} good world");
        }
        n.ai[1] = 8.0;
        assert!(
            slime_returns_own_color(&n, true),
            "ai[1] == 8 + Main.getGoodWorld returns this.color"
        );
        assert!(
            !slime_returns_own_color(&n, false),
            "ai[1] == 8 without getGoodWorld"
        );
        n.ai[1] = 0.0;
        assert!(!slime_returns_own_color(&n, true));
        let mut m = Npc::new(NpcKind::MagmaSnail, 100.0, 100.0, 1, 0.0);
        m.ai[1] = 364.0;
        assert!(!slime_returns_own_color(&m, true), "type 1 only");

        let k = [0u8, 80, 255, 100];
        let light = [0.5f32, 0.25, 1.0];
        let t = slime_self_color_tint(k, light);
        // A4 p01932 c20032 — precomputed C# vector (`NPC.cs:94714-94717` +
        // `:94991-94996`): a1 = 100/255, f = 155/255; R = 0, G = (80/255)*
        // (0.25 + 155/255) = 0.26912726, B = 1.0 * (1 + 155/255) = 1.60784314,
        // A = a1 + f*a1 = 41000/65025 = 0.63052672.
        assert!(t[0].abs() < 1e-6, "r {}", t[0]);
        assert!((t[1] - 0.26912726).abs() < 1e-5, "g {}", t[1]);
        assert!((t[2] - 1.60784314).abs() < 1e-5, "b {}", t[2]);
        assert!((t[3] - 0.63052672).abs() < 1e-5, "a {}", t[3]);
    }
}
