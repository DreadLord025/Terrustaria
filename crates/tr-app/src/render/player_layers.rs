//! Pure composite tables for the player draw: the frame cells, the shoulder
//! order, the head-gear bob and the weapon slot of `PlayerDrawSet` /
//! `PlayerDrawLayers`. No render types — the builders turn these tables
//! into `LayerSprite` lists and the render passes only push them.

use glam::Vec2;

use super::BgTex;
use super::entities::PlayerAssets;
use crate::player::CompositeArmState;
use crate::player::CompositeStretch;

/// `Main.player[whoAmI].name` for the local player's Fairy Queen mount colour
/// (`Mount.cs:5820` -> `Projectile.cs:21695-21705`), resolved to the dev-name
/// switch keys as a `'static` literal (`fairy_queen_dev_name`): set once per
/// draw frame by `App::draw_region` from `app.player_name`; `None` = a
/// non-dev name, which takes the generic HSL path.
thread_local! {
    static FAIRY_PLAYER_NAME: std::cell::Cell<Option<&'static str>> =
        std::cell::Cell::new(None);
}

/// Publish the local player's name for the Fairy Queen dev-name switch.
pub(crate) fn set_fairy_player_name(name: &str) {
    let dev = crate::mount_dust::fairy_queen_dev_name(name);
    FAIRY_PLAYER_NAME.with(|c| c.set(dev));
}

/// The local player's dev-name key (`None` = the generic colour path).
pub(crate) fn fairy_player_name() -> Option<&'static str> {
    FAIRY_PLAYER_NAME.with(|c| c.get())
}

/// The starter palette of `Player_0_*` (`colorBodySkin`/`colorShirt`/... from
/// the default skin; the M3-EQUIP equipment palette will replace these).
pub(crate) const SKIN: [f32; 3] = [1.0, 125.0 / 255.0, 90.0 / 255.0];
pub(crate) const SHIRT: [f32; 3] = [175.0 / 255.0, 165.0 / 255.0, 140.0 / 255.0];
/// `underShirtColor` (`Player.cs:2562`, (160,180,215)): the under-shirt sleeve
/// `Players[8]` on both arm stacks.
pub(crate) const UNDER_SHIRT: [f32; 3] = [160.0 / 255.0, 180.0 / 255.0, 215.0 / 255.0];
pub(crate) const PANTS: [f32; 3] = [1.0, 230.0 / 255.0, 175.0 / 255.0];
pub(crate) const SHOES: [f32; 3] = [160.0 / 255.0, 105.0 / 255.0, 60.0 / 255.0];
/// `colorArmorHead/Body/Legs` with empty dye slots (`PlayerDrawSet.cs:860` and
/// the `Color.White` fallbacks): the armor sheets are dyed art, plain white.
pub(crate) const ARMOR_WHITE: [f32; 3] = [1.0, 1.0, 1.0];
/// `Player.hairColor`'s default (`Player.cs:2554`, `new Color(215, 90, 55)`)
/// as the 0..1 tint — W4-f37: the live tint rides
/// [`PlayerCompositeState::hair_color`]; this constant is the default the
/// state seeds from (and the render-key gate's compare).
pub(crate) const HAIR: [f32; 3] = [215.0 / 255.0, 90.0 / 255.0, 55.0 / 255.0];
pub(crate) const EYE_WHITE: [f32; 3] = [1.0, 1.0, 1.0];
pub(crate) const EYES: [f32; 3] = [105.0 / 255.0, 90.0 / 255.0, 75.0 / 255.0];

/// `PlayerFrame`'s effective armor trio (`Player.cs:35765-35767`):
/// `head = (GetEffectiveArmor(10).headSlot >= 0) ? slot 10 : slot 0`, and
/// likewise body 11/1 and legs 12/2. The social/vanity column therefore
/// overrides the VISUAL layer per body part, while the functional set in
/// slots 0..2 keeps granting its stats (`UpdateEquips`, `:12892-13015`).
///
/// `live` is the caller's `Player.armor[0..3]` kind trio; the social kinds
/// come from the live `Player.equipped[10..12]` snapshot the sim syncs from
/// `App.equip.armor` every tick (`world_sim/player.rs:1387-1392`). A social
/// slot holding a non-armor item (slot id `-1`) falls back like the C#
/// (`>= 0` test), so the character is never stripped by an empty vanity
/// piece.
pub(crate) fn visible_armor_kinds(
    player: &crate::player::Player,
    live: [u16; 3],
) -> [u16; 3] {
    let social = [
        crate::registry::get(player.equipped[10]).map_or(-1, |d| d.head_slot),
        crate::registry::get(player.equipped[11]).map_or(-1, |d| d.body_slot),
        crate::registry::get(player.equipped[12]).map_or(-1, |d| d.leg_slot),
    ];
    [
        if social[0] >= 0 { player.equipped[10] } else { live[0] },
        if social[1] >= 0 { player.equipped[11] } else { live[1] },
        if social[2] >= 0 { player.equipped[12] } else { live[2] },
    ]
}

/// `Player.cs:36233-36270` — the werewolf (head/body/legs = 38/21/20) and
/// merman (39/22/21) looks overwrite the effective armor SLOTS the draw and
/// the armor-set visuals read (the `PlayerFrame` trio after the social
/// override). The input is the resolved `[head, body, legs]` slot trio; the
/// `flag3` face clears (`:36303-36309`) are applied by the sim's
/// `update_frames` on `Player.face`/`face_head`/`face_mask`.
pub(crate) fn transformed_armor_slots(
    player: &crate::player::Player,
    armor: [i16; 3],
) -> [i16; 3] {
    // `Player.cs:36112-36150`: the three `SetMatch` passes run before the
    // werewolf/merman look overwrites the trio.
    let mut out = set_match_armor_slots(player, armor);
    if (player.were_wolf || player.force_werewolf) && !player.hide_wolf {
        out = [38, 21, 20];
    }
    if (player.merman || player.force_merman) && !player.hide_merman {
        out = [39, 22, 21];
    }
    out
}

/// `Player.SetMatch` (`Player.cs:37516-37759`): one `ArmorSlotRequested` pass
/// (`1` = body→legs, `2` = legs→legs, `0` = head). Returns `-1` when nothing
/// matches. `wearsRobe` (`somethingSpecial` of pass 1) is decided separately by
/// `Player::wears_robe`.
fn set_match(
    head: i16,
    body: i16,
    legs: i16,
    male: bool,
    armor_slot_requested: i32,
    tv_mount: bool,
) -> i16 {
    let num: i16 = match armor_slot_requested {
        1 => body,
        2 => legs,
        _ => head,
    };
    if armor_slot_requested == 0 && num == 201 {
        // `:37528-37538`: any other mount keeps the 201/202 gender swap; on
        // the Velociraptor (mount 54) head 201 is pinned to 201.
        return if !tv_mount && !male { 202 } else { 201 };
    }
    if armor_slot_requested == 1 {
        return match num {
            15 => 88,
            36 => 89,
            41 => 97,
            42 => 90,
            58 => 91,
            59 => 92,
            60 => 93,
            61 => 94,
            62 => 95,
            63 => 96,
            77 => 121,
            165 => if male { 118 } else { 99 },
            166 => if male { 119 } else { 100 },
            167 => if male { 101 } else { 102 },
            180 => 115,
            181 => 116,
            183 => if male { 136 } else { 123 },
            191 => 131,
            93 => 165,
            90 => 166,
            88 => 168,
            81 if legs == -1 || legs == 0 => 169,
            213 => 187,
            215 => 189,
            219 => 196,
            221 => 199,
            223 => 204,
            231 => 214,
            232 => 215,
            233 => 216,
            241 => 229,
            256 => 244,
            _ => -1,
        };
    }
    if armor_slot_requested == 2 {
        return match num {
            83 if male => 117,
            84 if male => 120,
            132 if male => 135,
            57 if male => 137,
            180 if !male => 179,
            184 if !male => 183,
            146 => if male { 146 } else { 147 },
            154 => if male { 155 } else { 154 },
            158 if male => 157,
            191 if !male => 192,
            193 if !male => 194,
            197 if !male => 198,
            203 if !male => 202,
            208 if !male => 207,
            219 if !male => 220,
            232 if !male => 233,
            236 if !male => 248,
            249 if !male => 250,
            _ => -1,
        };
    }
    -1
}

/// `PlayerFrame`'s three `SetMatch` passes (`Player.cs:36112-36150`):
/// `ArmorSlotRequested = 1` (body → legs, e.g. body 191 → legs 131),
/// `2` (legs self-match, e.g. 197 → 198 on the female body) and `0` (head
/// 201 → 201/202; the Velociraptor mount 54 pins 201).
pub(crate) fn set_match_armor_slots(
    player: &crate::player::Player,
    armor: [i16; 3],
) -> [i16; 3] {
    let [mut head, body, mut legs] = armor;
    let male = player.male();
    let tv_mount = player.mount.is_active() && player.mount.kind() == 54;
    let m = set_match(head, body, legs, male, 1, tv_mount);
    if m != -1 {
        legs = m;
    }
    let m = set_match(head, body, legs, male, 2, tv_mount);
    if m != -1 {
        legs = m;
    }
    let m = set_match(head, body, legs, male, 0, tv_mount);
    if m != -1 {
        head = m;
    }
    [head, body, legs]
}

/// `Player.ItemIsVisuallyIncompatible` (`Player.cs:36835-36858`): an accessory
/// slot keeps no art when its item clashes with the current composite arm,
/// held food, body-96 tail layer, frog-leg legs or body-93/83 balloon.
fn item_is_visually_incompatible(
    player: &crate::player::Player,
    item: &crate::registry::ItemDef,
) -> bool {
    let armor = visible_armor_kinds(
        player,
        [player.equipped[0], player.equipped[1], player.equipped[2]],
    );
    let body_slot = crate::registry::get(armor[1]).map_or(-1, |d| d.body_slot);
    let legs_slot = crate::registry::get(armor[2]).map_or(-1, |d| d.leg_slot);
    // `:36837-36840`: a raised back arm hides every shield slot item.
    if player.composite_back.enabled && item.shield_slot > 0 {
        return true;
    }
    // `:36841-36844`.
    if item.shield_slot > 0 && crate::sortdata::IS_FOOD.get(player.held_item_kind) {
        return true;
    }
    // `:36845-36848`: body 96 hides the tail-layer back items.
    if body_slot == 96
        && item.back_slot > 0
        && (item.back_slot as i32) < crate::id_tables::ARMOR_BACK_COUNT
        && crate::id_tables::back_draw_in_tail(item.back_slot)
    {
        return true;
    }
    // `:36849-36852`: `ArmorIDs.Legs.Sets.IncompatibleWithFrogLeg`
    // (`ArmorIDs.cs:1153`) + shoe 15.
    if legs_slot > 0
        && matches!(legs_slot, 106 | 143 | 217 | 222 | 226 | 228 | 138)
        && item.shoe_slot == 15
    {
        return true;
    }
    // `:36853-36856`.
    if item.balloon_slot == 18 && matches!(body_slot, 93 | 83) {
        return true;
    }
    false
}

/// The visible accessory slots and their dye shaders (`Player.cs:
/// 36753-36833` + `:36869-37001`). The sim already re-derives `neck`/`face`/
/// `face_head`; this fold also resolves the draw-only families the renderer
/// needs (back/tail/backpack/front/waist/shoe/balloon/hand-on/hand-off) and
/// carries each winning slot's `UpdateDye` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AccessorySlots {
    pub back: i16,
    pub backpack: i16,
    pub tail: i16,
    pub front: i16,
    pub waist: i16,
    pub shoe: i16,
    pub balloon: i16,
    pub balloon_front: i16,
    /// `Player.hasFloatingTube` (`Player.cs:2714`, `:37320-37326`): a visible
    /// Floating Tube (item 4404) arms the `Extra[105]` overlay
    /// (`PlayerDrawSet.cs:1797`).
    pub has_floating_tube: bool,
    /// `Player.leinforsHair` (`Player.cs:2004`, `:37317-37320`): a visible
    /// Leinfors Accessory (item 3929) arms the `07_LeinforsHairShampoo`
    /// dust pass (`PlayerDrawLayers.cs:398-433`).
    pub leinfors_hair: bool,
    /// `Player.hasUnicornHorn`/`hasAngelHalo` (`Player.cs:1998-2000`,
    /// `:37325-37332`): visible items 4563 / 1987.
    pub has_unicorn_horn: bool,
    pub has_angel_halo: bool,
    /// `Player.yoraiz0rDarkness` (`Player.cs:1996`, `:37313-37316`): a visible
    /// Yoraiz0r's Scowl (item 3581) arms the `Extra[67]` overlay
    /// (`PlayerDrawLayers.cs:2626-2632`). The world state also ORs head 267 in
    /// (`SetArmorEffectVisuals` `:37504-37507`); the card preview reads this
    /// field because its `preview_accessory_slots` has no `Player` to latch on.
    pub yoraiz0r_darkness: bool,
    pub hand_on: i16,
    pub hand_off: i16,
    pub face: i16,
    pub face_head: i16,
    /// `Player.faceFlower` (`Player.cs`): the visible face-flower accessory
    /// (`ArmorIDs.Face.Sets.DrawInFaceFlowerLayer`, slots 1/6/9/8), drawn by
    /// `22_FaceAcc` (`render/player_layers.rs`, `PlayerDrawLayers.cs:2840-2859`).
    pub face_flower: i16,
    /// `Player.beard` (`ArmorIDs.Beard` slot, 0 = none): the visible beard
    /// accessory (`Player.cs:36916-37304`).
    pub beard: i16,
    /// `Player.faceMask` (`Player.cs:1692`): the face slot in the mask layer.
    pub face_mask: i16,
    /// `Player.coat` (`Player.cs:1670`): 251 when item 5587 is visible.
    pub coat: i16,
    /// The visible shield-slot item's `ArmorIDs.Shield` slot (the `cShield`
    /// dye source, `UpdateItemDye` `:9680-9682`).
    pub shield: i16,
    pub c_back: u32,
    pub c_backpack: u32,
    pub c_tail: u32,
    pub c_front: u32,
    pub c_waist: u32,
    pub c_shoe: u32,
    /// `Player.cFlameWaker` (`Player.cs:2972`, `:9728-9743`): the dye cache
    /// for Flame Waker Boots (4822) and Hellfire Treads (4874), drawn by
    /// `DrawPlayer_14_Shoes` for shoe slots 22/23 (`PlayerDrawLayers.cs:1763-1767`).
    pub c_flame_waker: u32,
    pub c_balloon: u32,
    /// `Player.cBalloonFront` (`Player.cs:9779-9789`): the slot-18 front
    /// balloon's dye cache.
    pub c_balloon_front: u32,
    /// `Player.cFloatingTube` (`Player.cs:2940`, `:9800-9803`): the Floating
    /// Tube overlay's dye cache.
    pub c_floating_tube: u32,
    /// `Player.cUnicornHorn`/`cAngelHalo` (`Player.cs:9806-9813`).
    pub c_unicorn_horn: u32,
    pub c_angel_halo: u32,
    pub c_hand_on: u32,
    pub c_hand_off: u32,
    pub c_face: u32,
    pub c_face_head: u32,
    /// `Player.cFaceFlower` (`Player.cs:9693`) — the face-flower dye cache.
    pub c_face_flower: u32,
    /// `Player.cBeard` (`Player.cs:9777`) — the beard dye cache.
    pub c_beard: u32,
    pub c_face_mask: u32,
    pub c_coat: u32,
    pub c_shield: u32,
    /// `Player.cCarpet` / `cPortableStool` (`Player.cs:9794-9805`): the
    /// Flying Carpet (934) and Portable Stool (4341/5126) dye caches.
    pub c_carpet: u32,
    pub c_portable_stool: u32,
}

impl Default for AccessorySlots {
    fn default() -> Self {
        Self {
            back: -1,
            backpack: -1,
            tail: -1,
            front: -1,
            waist: -1,
            shoe: -1,
            balloon: -1,
            balloon_front: -1,
            has_floating_tube: false,
            leinfors_hair: false,
            has_unicorn_horn: false,
            has_angel_halo: false,
            yoraiz0r_darkness: false,
            hand_on: -1,
            hand_off: -1,
            face: -1,
            face_head: -1,
            face_flower: -1,
            beard: -1,
            face_mask: -1,
            coat: -1,
            shield: -1,
            c_back: 0,
            c_backpack: 0,
            c_tail: 0,
            c_front: 0,
            c_waist: 0,
            c_shoe: 0,
            c_flame_waker: 0,
            c_balloon: 0,
            c_balloon_front: 0,
            c_floating_tube: 0,
            c_unicorn_horn: 0,
            c_angel_halo: 0,
            c_carpet: 0,
            c_portable_stool: 0,
            c_hand_on: 0,
            c_hand_off: 0,
            c_face: 0,
            c_face_head: 0,
            c_face_flower: 0,
            c_beard: 0,
            c_face_mask: 0,
            c_coat: 0,
            c_shield: 0,
        }
    }
}

/// `Player.UpdateVisibleAccessories` (`Player.cs:37092-37173`) +
/// `UpdateVisibleAccessory` (`:37209-...`): the LAST visible slot wins per
/// family. The functional loop skips a hidden slot entirely (`:37129`); the
/// vanity loop (13..20) has no hide gate (`:37134-37143`). `back` clears
/// `front` when it draws in the cape layer (`:37237-37241`) and a sitting
/// player hides the back (`:37247-37250`). The `c*` dye caches are NOT part
/// of this pass: `UpdateDyes`/`UpdateItemDye` (`:9674-9826`) fold them over
/// every unlocked armor row independently of `ItemIsVisuallyIncompatible`
/// (which only gates the slot ids here, `:37117`/`:37139`).
pub(crate) fn visible_accessory_slots(player: &crate::player::Player) -> AccessorySlots {
    let mut out = AccessorySlots::default();
    // `Player.cs:36106-36108` + `:17039` + `:31414-31435`: `PlayerFrame` calls
    // `UpdateVisibleAccessories()` only `if (!dead)`, and `UpdateDead` runs
    // `ResetVisibleAccessories()` (every visible slot back to −1). A dead
    // player's ragdoll therefore exposes no accessory slots/flags.
    if player.dead {
        return out;
    }
    // `UpdateItemDye` (`Player.cs:9685-9826`) for the tracked `c*` caches:
    // the last non-air row that passes the hidden-functional early return
    // (`:9691-9700`) overwrites its family's cache, whether or not the item
    // is visually incompatible.
    fn fold_dyes(
        out: &mut AccessorySlots,
        kind: u16,
        item: &crate::registry::ItemDef,
        c: u32,
    ) {
        if item.hand_on_slot > 0 {
            out.c_hand_on = c;
        }
        if item.hand_off_slot > 0 {
            out.c_hand_off = c;
        }
        if item.back_slot > 0 {
            if crate::id_tables::back_draw_in_backpack(item.back_slot) {
                out.c_backpack = c;
            } else if crate::id_tables::back_draw_in_tail(item.back_slot) {
                out.c_tail = c;
            } else {
                out.c_back = c;
            }
        }
        if item.front_slot > 0 {
            out.c_front = c;
        }
        // `Player.cs:9728-9743`: 4874 (Hellfire Treads) folds both
        // `cFlameWaker` and `cShoe`; 4822 (Flame Waker Boots) folds only
        // `cFlameWaker`; every other shoe item folds `cShoe`.
        if item.shoe_slot > 0 && (item.shoe_slot as i32) < crate::id_tables::ARMOR_SHOE_COUNT {
            if kind == 4874 {
                out.c_flame_waker = c;
                out.c_shoe = c;
            } else if kind == 4822 {
                out.c_flame_waker = c;
            } else {
                out.c_shoe = c;
            }
        }
        if item.waist_slot > 0 {
            out.c_waist = c;
        }
        if item.shield_slot > 0 {
            out.c_shield = c;
        }
        if item.face_slot > 0 {
            match crate::id_tables::face_slot_layer(item.face_slot as i32) {
                crate::id_tables::FaceSlotLayer::FaceHead => out.c_face_head = c,
                crate::id_tables::FaceSlotLayer::FaceMask => out.c_face_mask = c,
                crate::id_tables::FaceSlotLayer::Face => out.c_face = c,
                crate::id_tables::FaceSlotLayer::FaceFlower => out.c_face_flower = c,
            }
        }
        // `Player.cs:9775-9778`: `beardSlot > 0 && < ArmorIDs.Beard.Count` folds
        // `cBeard`.
        if item.beard_slot > 0 && (item.beard_slot as i32) < crate::id_tables::ARMOR_BEARD_COUNT {
            out.c_beard = c;
        }
        // `:9822-9825`: item 5587 folds the carried coat 251's dye cache.
        if kind == 5587 {
            out.c_coat = c;
        }
        // `Player.cs:9800-9803`: item 4404 folds `cFloatingTube`.
        if kind == 4404 {
            out.c_floating_tube = c;
        }
        // `Player.cs:9794-9805`: item 934 folds `cCarpet`, items 4341/5126
        // fold `cPortableStool`.
        if kind == 934 {
            out.c_carpet = c;
        }
        if matches!(kind, 4341 | 5126) {
            out.c_portable_stool = c;
        }
        // `Player.cs:9806-9813`: items 4563/1987 fold `cUnicornHorn`/`cAngelHalo`.
        if kind == 4563 {
            out.c_unicorn_horn = c;
        }
        if kind == 1987 {
            out.c_angel_halo = c;
        }
        if item.balloon_slot > 0
            && (item.balloon_slot as i32) < crate::id_tables::ARMOR_BALLOON_COUNT
        {
            // `Player.cs:9779-9789`: the front-layer slot (18,
            // `DrawInFrontOfBackArmLayer`) folds into its own `cBalloonFront`.
            if crate::id_tables::balloon_draws_in_front(item.balloon_slot) {
                out.c_balloon_front = c;
            } else {
                out.c_balloon = c;
            }
        }
    }
    // `:9674-9681`: `UpdateDyes` walks the 20 armor slots in order (the
    // functional 3..10 then the vanity 13..20; the port's arrays mirror
    // C#'s 0..10 / 10..20 rows) and calls `UpdateItemDye` on each non-air
    // unlocked row. The only early return is the hidden-functional gate
    // (`:9691-9700`: `!num && flag`), whose `num` carve-outs (wingSlot > 0
    // or type 934/4341/5126/4563/1987) own no tracked cache.
    for i in 3..10usize {
        if !player.is_item_slot_unlocked_and_usable(i) || player.equipped[i] == 0 {
            continue;
        }
        if let Some(item) = crate::registry::get(player.equipped[i]) {
            let carve_out = item.wing_slot > 0
                || matches!(player.equipped[i], 934 | 4341 | 5126 | 4563 | 1987);
            if !player.hide_visible_accessory[i] || carve_out {
                let c = crate::dye::shader_id_for(player.dye_slots[i]);
                fold_dyes(&mut out, player.equipped[i], item, c);
            }
        }
    }
    for j in 13..20usize {
        if !player.is_item_slot_unlocked_and_usable(j) || player.equipped[j] == 0 {
            continue;
        }
        if let Some(item) = crate::registry::get(player.equipped[j]) {
            let c = crate::dye::shader_id_for(player.dye_slots[j - 10]);
            fold_dyes(&mut out, player.equipped[j], item, c);
        }
    }
    // `UpdateVisibleAccessories` (`:37117`/`:37139`) + `UpdateVisibleAccessory`
    // (`:37209`): the visible slot ids. A visually incompatible item keeps
    // its folded dye cache but exposes no slot id.
    let mut apply = |kind: u16, out: &mut AccessorySlots| {
        let Some(item) = crate::registry::get(kind) else {
            return;
        };
        if item_is_visually_incompatible(player, item) {
            return;
        }
        if item.hand_on_slot > 0 {
            out.hand_on = item.hand_on_slot;
        }
        if item.hand_off_slot > 0 {
            out.hand_off = item.hand_off_slot;
        }
        if item.back_slot > 0 {
            if crate::id_tables::back_draw_in_backpack(item.back_slot) {
                out.backpack = item.back_slot;
            } else if crate::id_tables::back_draw_in_tail(item.back_slot) {
                out.tail = item.back_slot;
            } else {
                out.back = item.back_slot;
                out.front = -1;
            }
        }
        if item.front_slot > 0 {
            out.front = item.front_slot;
        }
        if item.shoe_slot > 0 {
            let mut shoe = item.shoe_slot;
            if !player.male() {
                let female = crate::id_tables::male_to_female_shoe(shoe);
                if female > 0 {
                    shoe = female;
                }
            }
            out.shoe = shoe;
        }
        if item.waist_slot > 0 {
            out.waist = item.waist_slot;
        }
        if item.face_slot > 0 {
            match crate::id_tables::face_slot_layer(item.face_slot as i32) {
                crate::id_tables::FaceSlotLayer::FaceHead => out.face_head = item.face_slot,
                crate::id_tables::FaceSlotLayer::FaceMask => out.face_mask = item.face_slot,
                crate::id_tables::FaceSlotLayer::Face => out.face = item.face_slot,
                // `Player.cs:37283`: `faceFlower = item.faceSlot` — the
                // face-flower family (Nature's Gift, the Roses, Arcane
                // Flower) is its own slot, drawn by `22_FaceAcc` (`:2849-2859`).
                crate::id_tables::FaceSlotLayer::FaceFlower => out.face_flower = item.face_slot,
            }
        }
        // `Player.cs:37280-37283`: `beard = item.beardSlot` when > 0.
        if item.beard_slot > 0 {
            out.beard = item.beard_slot;
        }
        // `:37337-37340`: item 5587 arms the carried coat 251.
        if kind == 5587 {
            out.coat = 251;
        }
        // `Player.cs:37320-37326`: a visible Floating Tube arms
        // `hasFloatingTube` (`PlayerDrawSet.cs:1797`).
        if kind == 4404 {
            out.has_floating_tube = true;
        }
        // `Player.cs:37317-37320`: item 3929 arms `leinforsHair`.
        if kind == 3929 {
            out.leinfors_hair = true;
        }
        // `Player.cs:37313-37316`: item 3581 (Yoraiz0r's Scowl) arms
        // `yoraiz0rDarkness` (A07-0101).
        if kind == 3581 {
            out.yoraiz0r_darkness = true;
        }
        // `Player.cs:37325-37332`: a visible Unicorn Horn (4563) / Angel Halo
        // (1987) arms the 22_FaceAcc extra layers.
        if kind == 4563 {
            out.has_unicorn_horn = true;
        }
        if kind == 1987 {
            out.has_angel_halo = true;
        }
        if item.shield_slot > 0 {
            out.shield = item.shield_slot;
        }
        if item.balloon_slot > 0 {
            if crate::id_tables::balloon_draws_in_front(item.balloon_slot) {
                out.balloon_front = item.balloon_slot;
            } else {
                out.balloon = item.balloon_slot;
            }
        }
    };
    for i in 3..10usize {
        if !player.is_item_slot_unlocked_and_usable(i) {
            continue;
        }
        if player.hide_visible_accessory[i] || player.equipped[i] == 0 {
            continue;
        }
        apply(player.equipped[i], &mut out);
    }
    for j in 13..20usize {
        if !player.is_item_slot_unlocked_and_usable(j) {
            continue;
        }
        if player.equipped[j] != 0 {
            apply(player.equipped[j], &mut out);
        }
    }
    // `Player.cs:9658` + `:9674-9696`: `cShieldFallback`. `UpdateDye` walks the
    // 20 armor slots in order and records the shield row's dye — overwriting it
    // for a visible row (any accessory row has `flag = false`) but only seeding
    // it from a HIDDEN functional row (`flag = i < 10 && hideVisibleAccessory[
    // i % 10]`, so it wins only while the value is still `-1`). `:37101-37116`
    // then hands that dye to a shield slot the visible pass never reached (the
    // Shield-of-Cthulhu dash / the raised guard over a hidden shield). The port
    // scans the same `equipped` array its shield-slot fold and the sim's
    // `update_visible_shield` read (no loadout sharing in this fold).
    let mut c_shield_fallback: Option<u32> = None;
    let seed_shield_dye =
        |kind: u16, dye: u16, hidden_functional: bool, fallback: &mut Option<u32>| {
            let Some(item) = crate::registry::get(kind) else {
                return;
            };
            if item.shield_slot > 0 && (fallback.is_none() || !hidden_functional) {
                *fallback = Some(crate::dye::shader_id_for(dye));
            }
        };
    for i in 3..10usize {
        if player.is_item_slot_unlocked_and_usable(i) && player.equipped[i] != 0 {
            seed_shield_dye(
                player.equipped[i],
                player.dye_slots[i],
                player.hide_visible_accessory[i],
                &mut c_shield_fallback,
            );
        }
    }
    for j in 13..20usize {
        if player.is_item_slot_unlocked_and_usable(j) && player.equipped[j] != 0 {
            // The vanity rows have `isNotInVanitySlot == false`, so `flag` is
            // false and they always overwrite the fallback value.
            seed_shield_dye(
                player.equipped[j],
                player.dye_slots[j - 10],
                false,
                &mut c_shield_fallback,
            );
        }
    }
    if (player.eoc_dash > 0 || player.shield_raised) && out.shield <= 0 {
        if let Some(dye) = c_shield_fallback {
            out.c_shield = dye;
        }
    }
    // `Player.cs:37145-37150`: the held Bouncing Shield draws slot 9 with a
    // CLEARED shield dye until its thrown projectile (866) is live. The sim's
    // own `update_visible_shield` cannot express the dye (the `Player` struct
    // carries no `cShield`), so the layer pass applies both halves.
    if player.held_item_kind == 4760
        && player.owned_projectile_counts.get(866).copied().unwrap_or(0) < 1
    {
        out.shield = 9;
        out.c_shield = 0;
    }
    // `Player.cs:37247-37250`: sitting clears `back` inside each
    // `UpdateVisibleAccessory` call; the cBack cache comes from `UpdateDyes`
    // (`:9674-9681`), not the visible pass.
    if player.sitting {
        out.back = -1;
    }
    // `Player.cs:37151-37172`: the mounts 57..=60 force their shoe layer and
    // use the mount dye cache (`cShoe = cMount`).
    if player.mount.is_active() {
        let id = player.mount.kind();
        if matches!(id, 57..=60) {
            out.shoe = (27 + (id - 57)) as i16;
            out.c_shoe = player.c_mount;
        }
    }
    // `Player.cs:36151-36218`: the `PlayerFrame` post-pass after
    // `UpdateVisibleAccessories` — the body-set gates and the included capes.
    let armor = visible_armor_kinds(
        player,
        [player.equipped[0], player.equipped[1], player.equipped[2]],
    );
    let body = crate::registry::get(armor[1]).map_or(-1, |d| d.body_slot);
    // `:36151-36155`.
    if body == 93 {
        out.shield = 0;
        out.hand_off = 0;
    }
    // `:36156-36160`: `DisableHandOnAndOffAccDraw` (`ArmorIDs.cs:681` = {83}).
    if body == 83 {
        out.hand_on = 0;
        out.hand_off = 0;
    }
    // `:36161-36164`: `DisableBeltAccDraw` (`ArmorIDs.cs:683` = {82, 83}) +
    // `IsABelt` (`ArmorIDs.cs:1947` = {5, 10, 12, 17}, `waist_uses_torso_framing`).
    if body > 0
        && out.waist > 0
        && matches!(body, 82 | 83)
        && crate::id_tables::waist_uses_torso_framing(out.waist)
    {
        out.waist = 0;
    }
    let mut body_front_cape = false;
    let mut body_back_cape = false;
    if !player.dead && body >= 0 {
        let c_body = player.c_body;
        // `:36169-36187`: the body's included back cape (`IncludedCapeBack` /
        // `IncludedCapeBackFemale`, `ArmorIDs.cs:649-651`).
        let back_cape = crate::id_tables::body_included_cape_back(body, !player.male());
        if back_cape != -1 {
            if crate::id_tables::back_draw_in_backpack(back_cape) {
                out.backpack = back_cape;
                out.c_backpack = c_body;
            } else if crate::id_tables::back_draw_in_tail(back_cape) {
                out.tail = back_cape;
                out.c_tail = c_body;
            } else if out.back == -1 {
                out.back = back_cape;
                out.c_back = c_body;
            }
        }
        // `:36188-36194`: `IncludedCapeFront` (`ArmorIDs.cs:653`).
        let front_cape = crate::id_tables::body_included_cape_front(body);
        if front_cape != -1 && out.front == -1 {
            out.front = front_cape;
            out.c_front = c_body;
            body_front_cape = true;
        }
        // `:36195-36218`: `IncludeCapeFrontAndBack` (`ArmorIDs.cs:655-671`).
        if let Some((front_cape, back_cape)) =
            crate::id_tables::body_include_cape_front_and_back(body)
        {
            if out.back == -1 && out.front == -1 {
                out.front = front_cape;
                out.c_front = c_body;
                body_front_cape = true;
                if crate::id_tables::back_draw_in_backpack(back_cape) {
                    out.backpack = back_cape;
                    out.c_backpack = c_body;
                } else if crate::id_tables::back_draw_in_tail(back_cape) {
                    out.tail = back_cape;
                    out.c_tail = c_body;
                } else if !player.sitting {
                    out.back = back_cape;
                    out.c_back = c_body;
                    body_back_cape = true;
                }
            }
        }
    }
    // `A07-0208 / Player.cs:36220-36223`: Chippy's Cloak (back 38) hides while
    // the always-animated wing set 48 draws airborne. `wings` is the visible
    // wing slot the `UpdateVisibleAccessories` pass left (`visible_wings`).
    if out.back == 38
        && player.visible_wings() == 48
        && player.should_draw_wings_that_are_always_animated(false)
    {
        out.back = -1;
    }
    // `A07-0080 / Player.cs:36224-36231`: legs 67 (Creeper Pants) and 140
    // (Djinn's Curse / Moon Lord legs) clear the shoe slot after the
    // `SetMatch` leg rewrites and before the werewolf/merman look overwrites
    // the trio. `c_shoe` stays (the C# only writes `shoe = 0`).
    let legs = set_match_armor_slots(
        player,
        [
            crate::registry::get(armor[0]).map_or(-1, |d| d.head_slot),
            body,
            crate::registry::get(armor[2]).map_or(-1, |d| d.leg_slot),
        ],
    )[2];
    if legs == 67 || legs == 140 {
        out.shoe = 0;
    }
    // `Player.cs:36238-36245` / `:36256-36263`: behind the werewolf/merman
    // look the body-supplied capes (`flag`/`flag2`) drop out.
    if ((player.were_wolf || player.force_werewolf) && !player.hide_wolf)
        || ((player.merman || player.force_merman) && !player.hide_merman)
    {
        if body_front_cape {
            out.front = -1;
        }
        if body_back_cape {
            out.back = -1;
        }
        // `:36303-36309` (`flag3`): the face layers clear with the look.
        out.face = -1;
        out.face_head = -1;
        out.face_mask = -1;
        out.face_flower = -1;
    }
    out
}

/// `Player.GetLegsDrawOffset` (`Player.cs:4912-4920`): legs 226's −6 x.
pub(crate) fn legs_draw_offset(legs: i16, facing: f32) -> [f32; 2] {
    if legs == 226 {
        let dir = if facing < 0.0 { -1.0 } else { 1.0 };
        [-6.0 * dir, 0.0]
    } else {
        [0.0, 0.0]
    }
}

/// `PlayerDrawLayers.cs:4417-4424`: `IsArmorDrawnWhenInvisible(torsoID)` -
/// only bodies 21/22 disappear with the invisible player; every other armor
/// sheet (including the carried coat 251) stays drawn.
fn armor_drawn_when_invisible(slot: i16, invis: bool) -> bool {
    !invis || !matches!(slot, 21 | 22)
}

/// `Player.GetHairSettings` (`Player.cs:16890-17021`): the five hair booleans
/// the head/back-hair layers read. `hideHair` also flips on a
/// `PreventHairDraw` face accessory (`:16905-16908`, slots 2/3/4/19) and on
/// any non-zero `faceHead` while a head slot is worn (`:16909-16912`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HairSettings {
    pub(crate) full_hair: bool,
    pub(crate) hat_hair: bool,
    pub(crate) hide_hair: bool,
    pub(crate) back_hair_draw: bool,
    pub(crate) draws_back_hair_without_headgear: bool,
}

/// The `fullHair` head-slot set (`Player.cs:16797-16837`).
const FULL_HAIR: [i16; 40] = [
    10, 12, 28, 42, 62, 97, 106, 113, 116, 119, 133, 138, 139, 163, 178, 181, 191, 198, 217, 218,
    220, 222, 224, 225, 228, 229, 230, 232, 235, 238, 242, 243, 244, 245, 272, 273, 274, 277, 284,
    290,
];

/// The `hatHair` head-slot set (`Player.cs:16839-16902`).
const HAT_HAIR: [i16; 63] = [
    13, 14, 15, 16, 18, 21, 24, 25, 26, 29, 40, 44, 51, 56, 59, 60, 63, 64, 65, 67, 68, 69, 81, 92,
    94, 95, 100, 114, 121, 126, 130, 136, 140, 143, 145, 158, 159, 161, 182, 184, 190, 195, 215,
    216, 219, 223, 226, 227, 231, 233, 234, 262, 263, 264, 265, 267, 275, 279, 280, 281, 286, 289,
    292,
];

/// `Player.cs:16913-16918`: the long-hair styles that split into a 26-px front
/// fringe plus the full strip behind the body.
pub(crate) fn back_hair_draw(hair: i32) -> bool {
    if hair == 133 || hair == 134 || hair == 146 || hair == 162 || hair == 6 {
        return true;
    }
    hair > 50
        && (hair < 56 || hair > 63)
        && (hair < 74 || hair > 77)
        && (hair < 88 || hair > 89)
        && hair != 94
        && hair != 100
        && hair != 104
        && hair != 112
        && hair < 116
}

/// `Player.GetHairSettings` (`Player.cs:16890-17021`). `face`/`face_head` are
/// the worn face accessory's `ArmorIDs.Face` slot and its face-head twin
/// (`Player.cs:1688/1696`); both are −1 when none is worn.
pub(crate) fn hair_settings(head_armor: i16, face: i16, face_head: i16, hair: i32) -> HairSettings {
    let mut out = HairSettings::default();
    match head_armor {
        0 | 259 => out.draws_back_hair_without_headgear = true,
        h if FULL_HAIR.contains(&h) => out.full_hair = true,
        h if HAT_HAIR.contains(&h) => out.hat_hair = true,
        _ => {}
    }
    // `:16905-16908`: `face > -1 && PreventHairDraw[face]` hides the hair.
    if face > -1 && crate::id_tables::FACE_PREVENT_HAIR_DRAW.contains(&(face as i32)) {
        out.hide_hair = true;
    }
    // `:16909-16912`: any face-head item hides the hair unless `head == 0`
    // (the port's head slot 0 is the Familiar Wig's, `Player.cs` slot 0).
    if face_head > -1 && head_armor != 0 {
        out.hide_hair = true;
    }
    out.back_hair_draw = back_hair_draw(hair);
    out
}


/// Which player part a sprite belongs to — the test seam for layer order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerPart {
    /// The mount's back/front sprite (`Mount.Draw`, `Mount.cs:5501-5935`).
    Mount,
    TorsoSkin,
    LegsSkin,
    BackArmSkin,
    BackUnder,
    /// `Players[8]` on the back arm, the under-shirt sleeve
    /// (`PlayerDrawLayers.cs:1357`, `colorUnderShirt`).
    BackUnderArm,
    BackSleeve,
    Pants,
    Shoes,
    Shirt,
    /// `Players[skinVar, 4]` (`colorUnderShirt`) at the composite torso cells
    /// (`PlayerDrawLayers.cs:2024-2027`, the `!flag` branch of
    /// `DrawPlayer_17_TorsoComposite`).
    TorsoUnderShirt,
    /// W4-d115 wiring round — `DrawPlayer_20_NeckAcc`
    /// (`PlayerDrawLayers.cs:2083-2091`): the `AccNeck[neck]` sprite at
    /// the torso anchor, between the waist layer and the head
    /// (`LegacyPlayerRenderer.cs:210-214`).
    NeckAcc,
    /// `DrawPlayer_10_BackAcc` (`PlayerDrawLayers.cs:590-653`): the
    /// `AccBack[back]` sprite at the body anchor behind the body
    /// (`LegacyPlayerRenderer.cs:185`). The capes/wings family.
    BackAcc,
    /// `DrawPlayer_08_Backpacks`'s backpack arm (`PlayerDrawLayers.cs:
    /// 466-472`): `AccBack[backpack]`, drawn before the wings
    /// (`LegacyPlayerRenderer.cs:178`).
    Backpack,
    /// `DrawPlayer_08_1_Tails` (`PlayerDrawLayers.cs:568-589`): the
    /// `AccBack[tail]` sprite (`:180`).
    Tail,
    /// `DrawPlayer_19_WaistAcc` (`PlayerDrawLayers.cs:2011-2024`):
    /// `AccWaist[waist]` at the leg (or torso) frame anchor (`:210`).
    WaistAcc,
    /// `DrawPlayer_22_FaceAcc` (`PlayerDrawLayers.cs:2803-2885`): the
    /// `AccFace[face]` sprite over the head (`:219`).
    FaceAcc,
    /// `DrawPlayer_22_FaceAcc`'s face-flower arm
    /// (`PlayerDrawLayers.cs:2840-2859`): `AccFace[faceFlower]` with
    /// `cFaceFlower`, the `PreventFaceFlowerDraw` head gate.
    FaceFlower,
    /// `DrawPlayer_18_OffhandAcc` (`PlayerDrawLayers.cs:2046-2055`):
    /// `AccHandsOff[handoff]` at the body anchor (`:209`).
    HandOffAcc,
    /// `DrawPlayer_29_OnhandAcc` (`PlayerDrawLayers.cs:3859-3868`):
    /// `AccHandsOn[handon]` over the front arm (`:240`).
    HandOnAcc,
    /// `DrawPlayer_11_Balloons` (`PlayerDrawLayers.cs:1140-1171`): the
    /// `AccBalloon[balloon]` sprite behind the body (`:188`).
    Balloon,
    /// `DrawPlayer_12_1_BalloonFronts` (`PlayerDrawLayers.cs:1107-1138`): the
    /// front-layer balloon (slot 18) with its own `cBalloonFront` dye.
    BalloonFront,
    /// `DrawPlayer_12_Skin_Composite`'s Floating Tube overlay
    /// (`TextureAssets.Extra[105]`, `PlayerDrawLayers.cs:1273-1279`,
    /// `:2037-2043`).
    FloatingTube,
    /// Body 71's `Extra[277]` composite companion (`PlayerDrawLayers.cs:
    /// 1355-1362`, `:1369-1376`, `:2012-2019`, `:3747-3762`), shader 0.
    Body71Extra,
    /// Body 71 + legs 60's `Extra[275]` front-shoulder companion
    /// (`PlayerDrawLayers.cs:3754-3761`), shader `cLegs`.
    Body71LegsExtra,
    /// Legs 60's second `Extra[278]` sprite (`PlayerDrawLayers.cs:1473-1477`,
    /// `:1549-1555`), shader 0.
    Legs60Extra,
    /// `DrawPlayer_01_2_JimsCloak` (`PlayerDrawLayers.cs:339-347`): legs 60's
    /// `Extra[153]` cloak at the leg anchor, shader `cLegs`.
    JimsCloak,
    /// `DrawPlayer_JimsDroneRadio` (`PlayerDrawLayers.cs:2056-2066`): the
    /// `Extra[261]` drone/radio sprite while holding 5451/5738 at rest,
    /// shader `cWaist`.
    DroneRadio,
    /// `DrawPlayer_08_Backpacks`'s special backpack sprites
    /// (`PlayerDrawLayers.cs:446-565`): the full-armor-set `Extra[212]`/
    /// `Extra[213]` and `BackPack[1..9]` arms, which carry their own shader
    /// (`cBody` on the set/turtle/body arms, 0 on the held-item arms).
    BackpackSpecial,
    /// `Player.drawingFootball`'s carried `Projectile[861]` sprite
    /// (`PlayerDrawLayers.cs:1429-1437`), shader 0.
    Football,
    /// `DrawPlayer_32_FrontAcc_FrontPart`/`_BackPart`
    /// (`PlayerDrawLayers.cs:3908-3993`): `AccFront[front]` split around
    /// the shield/arm stack (`:230`/`:244`).
    FrontAcc,
    /// `DrawPlayer_14_Shoes`' accessory arm (`PlayerDrawLayers.cs:
    /// 1709-1727`): `AccShoes[shoe]` at the leg anchor.
    AccShoes,
    Head,
    EyeWhites,
    Eyes,
    Hair,
    /// `DrawPlayer_21_Head`'s beard layer (`PlayerDrawLayers.cs:2428-2444`):
    /// `AccBeard[beard]` at the head anchor (`GetBeardDrawOffset`), shader
    /// `cBeard`.
    Beard,
    /// `DrawPlayer_01_BackHair` (`PlayerDrawLayers.cs:199-218`): the long-hair
    /// body strip — the back half of a `backHairDraw` style, drawn behind the
    /// body (`LegacyPlayerRenderer.cs:184`) with the full 54-px frame while
    /// the front layer keeps only its 26-px fringe (`PlayerDrawSet.cs:1787`).
    BackHair,
    /// `DrawPlayer_21_Head`'s helmet branch (`PlayerDrawLayers.cs:2264-2276`):
    /// the `ArmorHead[head]` sprite over the face.
    Helmet,
    /// `DrawPlayer_22_FaceAcc`'s Unicorn Horn (`PlayerDrawLayers.cs:2860-2870`):
    /// `Extra[143]` with `cUnicornHorn`.
    UnicornHorn,
    /// `DrawPlayer_22_FaceAcc`'s Angel Halo (`PlayerDrawLayers.cs:2871-2884`):
    /// `AccFace[7]` with `cAngelHalo`.
    AngelHalo,
    /// `DrawPlayer_21_Head`'s glow-mask / special overlays (`:2175`, `:2200`,
    /// `:2357-2418`) stamped with `cHead`.
    HelmetGlow,
    /// `DrawPlayer_21_Head`'s skin-dyed overlays (`:2344-2349`,
    /// `:2445-2451`, `:2626-2632`) stamped with `skinDyePacked`: head 292
    /// `Extra[300]`, head 205 `Extra[77]` and the Yoraiz0r's Scowl.
    HelmetOverlay,
    /// `DrawPlayer_21_Head`'s plain overlays (`:2350-2356`, `:2452-2486`,
    /// `:2487-2513`) whose `DrawData` leaves `shader = 0`: head 109
    /// `Extra[276]`, head 214 `Extra[90]`, head 137 JackHat and the
    /// baby-bird `Extra[100]` (A07-0215).
    HelmetOverlayNoDye,
    /// `DrawPlayer_09_Wings` (`PlayerDrawLayers.cs:655-1105`): the worn
    /// wing strip's animated band (plus its glow-mask overlay).
    Wings,
    /// The composite chest armor pieces (`12_Skin_Composite` /
    /// `17_TorsoComposite` / `28_ArmOverItemComposite`, `PlayerDrawLayers.cs:
    /// 1298-1320,1952-1958,3661-3706`), one per body cell family.
    BackShoulderArmor,
    BackArmArmor,
    ArmorTorso,
    FrontArmArmor,
    FrontShoulderArmor,
    /// The carried coat's composite arm/shoulder piece
    /// (`ArmorBodyComposite[coat]`, `PlayerDrawLayers.cs:3828-3848`) stamped
    /// with `cCoat`.
    FrontArmCoat,
    FrontShoulderCoat,
    /// `DrawPlayer_12_SkinComposite_BackArmShirt`'s carried-coat composite
    /// pieces (`ArmorBodyComposite[coat]`, `PlayerDrawLayers.cs:1406-1420`)
    /// stamped with `cCoat`: the back shoulder (skipped while
    /// `hideCompositeShoulders`, which `coat > 0` always raises) and the back
    /// arm.
    BackShoulderCoat,
    BackArmCoat,
    /// `DrawPlayer_17_TorsoComposite`'s carried-coat torso piece
    /// (`ArmorBodyComposite[coat]`, `PlayerDrawLayers.cs:2029-2035`), `cCoat`.
    TorsoCoat,
    FrontArmSkin,
    /// `Players[8]` between the skin arm and the sleeve
    /// (`PlayerDrawLayers.cs:3698`).
    FrontArmUnder,
    FrontSleeve,
    FrontShirt,
    FrontShoulderSkin,
    FrontShoulderUnder,
    FrontShoulderSleeve,
    FrontShoulderShirt,
    /// `DrawPlayer_25_Shield` (`PlayerDrawLayers.cs:3057-3128`): the visible
    /// shield's `Acc_Shield_{slot}` frame — the raised ghosts, the body
    /// sprite and the parry echo all share the part tag.
    Shield,
    HeldItem,
    /// The display doll's held-projectile preview slot (`TEDisplayDoll.cs:
    /// 485-493` `OverrideHeldProjectile` -> `PlayerDrawSet.cs:274-277`
    /// `SelectedDrawnProjectile`, drawn at `DrawPlayer_27_HeldItem` /
    /// `DrawPlayer_31_ProjectileOverArm`, `PlayerDrawLayers.cs:3154/3891`).
    HeldProj,
    /// `DrawPlayer_37_BeetleBuff` (`PlayerDrawLayers.cs:4130-4155`): the
    /// Beetle orb sprites — 5 trail ghosts + 1 body per live orb.
    BeetleOrb,
    /// A07-0219 / `PlayerDrawLayers.cs:2887-2901,2964-3008`: the
    /// `DrawTiedBalloons` (`Extra[141]`, mount 34) and `DrawMeowcartTrail`
    /// (`Projectile[250]`, mount 33) sprites `DrawPlayer_02_MountBehindPlayer`
    /// adds before the mount passes; plain `shader = 0`.
    MountTrail,
    /// `DrawPlayer_01_3_BackHead` (`PlayerDrawLayers.cs:319-338`): the
    /// `ArmorHead[FrontToBackID[head]]` back layer for the six two-layer
    /// helmets.
    BackHead,
    /// `DrawPlayer_ChippysHeadband` (`PlayerDrawLayers.cs:333-336`,
    /// `:2690-2773`, A07-0099): the face-23 Chippy's Headband `Extra[279]`
    /// strip `01_3_BackHead` draws after the back-head helmet (`cFace` dye,
    /// `colorArmorHead` tint).
    ChippysHeadband,
    /// `DrawPlayer_03_Carpet` (`:230-245`): `TextureAssets.FlyingCarpet`.
    Carpet,
    /// `DrawPlayer_03_PortableStool` (`:246-259`): `Extra[102]`.
    PortableStool,
    /// `DrawPlayer_04_ElectrifiedDebuffBack` (`:260-279`) / `_34_...Front`
    /// (`:4020-4039`): the `GlowMask[25]` lightning strip.
    ElectrifiedBack,
    ElectrifiedFront,
    /// `DrawPlayer_05_ForbiddenSetRing` (`:280-318`).
    ForbiddenRing,
    /// `DrawPlayer_05_2_SafemanSun` (`:349-386`).
    SafemanSun,
    /// `DrawPlayer_06_WebbedDebuffBack` (`:387-397`).
    WebbedBack,
    /// `DrawPlayer_13_ArmorBackCoat` (`:1440-1456`).
    ArmorBackCoat,
    /// `DrawPlayer_15_SkinLongCoat` (`:1779-1792`).
    SkinLongCoat,
    /// `DrawPlayer_16_ArmorLongCoat` (`:1793-1824`).
    ArmorLongCoat,
    /// `DrawPlayer_21_1_Magiluminescence` (`:2673-2689`): `GlowMask[310]`.
    Magilum,
    /// `DrawPlayer_24_Pulley` (`:3034-3056`): `TextureAssets.Pulley`.
    Pulley,
    /// `DrawPlayer_26_SolarShield` (`:3130-3147`): `Extra[61..63]`.
    SolarShield,
    /// `DrawPlayer_33_FrozenOrWebbedDebuff` (`:3995-4019`).
    FrozenDebuff,
    WebbedDebuff,
    /// `DrawPlayer_35_IceBarrier` (`:4040-4050`).
    IceBarrier,
    /// `DrawPlayer_36_CTG` (`:4051-4129`): the orbiting large gems.
    Ctg,
    /// `DrawPlayer_38_EyebrellaCloud` (`:4157-4207`).
    Eyebrella,
    /// `DrawPlayer_21_Head_TheFace_Eyelid` (`:2642-2672`):
    /// `Players[skinVar, 15]`.
    Eyelid,
    /// `DrawPlayer_21_Head_TheFace`'s face-head layer (`:2526-2531`): the
    /// `AccFace[faceHead]` sprite tinted with its own `cFaceHead`.
    FaceHead,
    /// `DrawPlayer_21_Head`'s under-head face mask (`:2069-2084`).
    FaceMask,
    /// `DrawPlayer_32_FrontAcc_FrontPart` (`:3786-3827`): the front
    /// accessory's left half, split from the back half.
    FrontAccFront,
}

/// One drawable sprite produced by a layer builder: position and size in world
/// pixels, an atlas UV quad, a pre-multiplied tint and a top-left rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LayerSprite {
    pub(crate) part: PlayerPart,
    pub(crate) pos: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) uv: [f32; 4],
    pub(crate) color: [f32; 4],
    pub(crate) rotation: f32,
    /// The dye pass this layer draws with (0 = plain) — `DrawData.shader`'s
    /// source, the `c*` cache value `PlayerDrawHelper.SetShaderForData`
    /// unpacks (`PlayerDrawHelper.cs:29-60`). Assigned by `apply_dye` after
    /// assembly; only the per-extension long coats and the forbidden ring
    /// stamp their own value.
    pub(crate) dye: u32,
}

/// `PlayerDrawSet.UpdateCompositeArm` (`PlayerDrawSet.cs:2252-2271`): an
/// enabled arm frames from the composite column — front `targetX` 7, back 8
/// (`:2041-2042`) — at the stretch row, rotating by `data.rotation`; a
/// disabled arm keeps the body-frame cell (`front_arm_cell` / `back_arm_cell`,
/// the `frameIndex.Y = frameIndex2.Y + 2` of `:2040`) and does not rotate.
pub(crate) fn update_composite_arm(
    data: CompositeArmState,
    frame: u32,
    is_back: bool,
) -> ((u32, u32), f32) {
    match data.enabled {
        true => {
            let column = if is_back { 8 } else { 7 };
            ((column, data.stretch.row()), data.rotation)
        }
        false => {
            let cell = if is_back {
                back_arm_cell(frame)
            } else {
                front_arm_cell(frame)
            };
            (cell, 0.0)
        }
    }
}

/// `PlayerDrawLayers.GetCompositeOffset_BackArm` (`PlayerDrawLayers.cs:4208-4211`):
/// (+6, +2) before the direction mirror.
pub(crate) const COMPOSITE_PIVOT_BACK: [f32; 2] = [6.0, 2.0];

/// `PlayerDrawLayers.GetCompositeOffset_FrontArm` (`:4213-4216`): (−5, 0)
/// before the mirror.
pub(crate) const COMPOSITE_PIVOT_FRONT: [f32; 2] = [-5.0, 0.0];

/// `PlayerDrawSet.headVect` (`PlayerDrawSet.cs:1753`): the head/eyes/hair/
/// helmet XNA origin `(legFrame.Width/2, legFrame.Height*0.4)` = (20, 22.4).
/// `part_pos`'s origin is the body `(20, 28)`, so the head pivot offset is
/// `(0, 22.4 - 28)`.
pub(crate) const HEAD_PIVOT: [f32; 2] = [0.0, -5.6];

/// `PlayerDrawSet.cs:1921-1922`: `ArmorIDs.HandOff.Sets.UsesNewFramingCode`
/// (`ArmorIDs.cs:1665-1671`) is true for every worn slot 1..18, so a worn
/// off-hand accessory always takes the composite sheet.
pub(crate) fn uses_composite_back_hand_acc(hand_off: i16) -> bool {
    hand_off > 0 && (hand_off as i32) < crate::id_tables::ARMOR_HANDOFF_COUNT
}

/// `PlayerDrawSet.cs:1952-2038`: `UsesNewFramingCode[handon]` — except the
/// `UsesOldFramingTexturesForWalking` slots 8/12/17 (`ArmorIDs.cs:1585`),
/// which draw the legacy sheet on the walking rows (`flag3` stays false from
/// body-frame row 6 on; rows 0..5 force the composite arm).
pub(crate) fn uses_composite_front_hand_acc(hand_on: i16, body_frame: u32) -> bool {
    if !(hand_on > 0 && (hand_on as i32) < crate::id_tables::ARMOR_HANDON_COUNT) {
        return false;
    }
    let old_walking = matches!(hand_on, 8 | 12 | 17);
    !old_walking || body_frame <= 5
}

/// The pivot offset with `GetCompositeOffset_*`'s direction mirror applied
/// (X flips with `direction`, Y with `gravDir`, `PlayerDrawLayers.cs:4208-4216`
/// — `playerEffect` carries `FlipVertically` whenever `gravDir != 1`).
pub(crate) fn composite_pivot(is_back: bool, dir: f32, grav_dir: f32) -> [f32; 2] {
    let raw = if is_back {
        COMPOSITE_PIVOT_BACK
    } else {
        COMPOSITE_PIVOT_FRONT
    };
    let grav = if grav_dir < 0.0 { -1.0 } else { 1.0 };
    [raw[0] * dir, raw[1] * grav]
}

/// The per-frame inputs every layer builder reads (parameter object — the
/// cc-routine-and-class-design 7±2 cap).
/// The mount draw inputs (`Mount.Draw` `Mount.cs:5501-5935`): the mount id
/// (the row lookup for geometry + the assets' sheet tables), the animator's
/// frame and the per-frame player offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MountDraw {
    pub(crate) id: i32,
    pub(crate) frame: i32,
    /// `Mount._frameExtra` (`Mount.cs:5252` etc.): the second animation band
    /// the extra strips read (Scutlix eyes 6..10, the Bee wings, the
    /// Santank turret, the golf/mole cart extras, and the Wolf/Velociraptor
    /// `drawType 3` overrides, `Mount.cs:5571-5685`).
    pub(crate) frame_extra: i32,
    pub(crate) player_offset: i32,
    /// `Mount.IsAtIdle` (:594-608) — Rudolph hides its front strip while
    /// idle (`Mount.cs:5520-5523`).
    pub(crate) is_idle: bool,
    /// `Mount._abilityCharge / _data.abilityChargeMax` (`Mount.cs:5799-5808`):
    /// the Scutlix (mount 9) drawType 3 gate (`== 0` draws nothing) and its
    /// White-scaled `A = 0` tint.
    pub(crate) ability_charge_ratio: f32,
    /// `DrillMountData.outerRingRotation` (`Mount.cs:5873-5885`): the Drill
    /// (8) drawType 0 rotation (`Mount.cs:5879`).
    pub(crate) drill_outer_ring_rotation: f32,
    /// `DrillMountData.diodeRotation` (`Mount.cs:5882`): the Drill (8)
    /// drawType 3 rotation (`diodeRotation - fullRotation`).
    pub(crate) drill_diode_rotation: f32,
}

/// `PlayerDrawSet.SelectedDrawnProjectile` (`PlayerDrawSet.cs:262`): the
/// `Main.projectile[drawPlayer.heldProj]` snapshot the 5462 charged-shot
/// glow/muzzle block reads (`PlayerDrawLayers.cs:3259-3266`, `:3511-3539`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SelectedDrawnProjectile {
    pub(crate) active: bool,
    pub(crate) kind: i32,
    pub(crate) ai1: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerCompositeState {
    /// Top-left of the 40x56 sprite box (`player.x - 10, player.y - 10`).
    pub(crate) origin: [f32; 2],
    /// `Player.gfxOffY`: the step/slope visual ease. `LegacyPlayerRenderer`
    /// receives the player at `position + (0, gfxOffY)`
    /// (`LegacyPlayerRenderer.cs:457,468`), so every body part and the held
    /// item anchor ride it — without it the sprite pops vertically on steps.
    pub(crate) gfx_off_y: f32,
    pub(crate) leg_frame: u32,
    pub(crate) body_frame: u32,
    pub(crate) facing: f32,
    /// `Player.gravDir`: 1 normally, −1 under the Gravitation Flips. The wing
    /// anchors (`PlayerDrawLayers.cs:661`), the composite pivots (`:4208-4216`)
    /// and the balloon-front origin (`:1135`) read it.
    pub(crate) grav_dir: f32,
    /// `Player.itemAnimation / itemAnimationMax` — the remaining use fraction
    /// (1 at the swing start, 0 at rest); 0 = idle.
    pub(crate) swing: f32,
    /// `Item.holdStyle` of the held kind: 1 draws the item in the hand at rest
    /// (`PlayerDrawLayers.cs:3183` `flag2 = holdStyle != 0`).
    pub(crate) hold_style: u8,
    /// `Player.happyFunTorchTime` (`PlayerDrawLayers.cs:3194`, W4-f33): during
    /// the Torch God event a held torch (`createTile == 4`) at rest
    /// (`itemAnimation == 0`) draws nothing — the favor burn hides the sprite.
    pub(crate) happy_fun_torch_time: bool,
    /// The held item's `createTile` (`Item.createTile`, −1 = none) — the
    /// draw-hide gate's torch test (`PlayerDrawLayers.cs:3194`).
    pub(crate) held_create_tile: i32,
    /// Vanilla `useStyle` stand-in: 1 = swing (default), 8 = thrust, 9 = bow.
    pub(crate) use_style: u8,
    /// `Player.itemRotation` — the shooting styles' aim rotation
    /// (`Player.cs:47371-47378`: `atan2(aimY * direction, aimX * direction) -
    /// fullRotation`). The useStyle 5 item rides it.
    pub(crate) item_rotation: f32,
    /// The raw animation counters — `Player.itemAnimation` in ticks
    /// (`Player.cs:43378`). The port's swing timer runs in seconds, so the
    /// draw scales it back to the C#'s ticks.
    pub(crate) swing_anim_ticks: f32,
    /// `Player.itemAnimationMax` in ticks.
    pub(crate) swing_max_ticks: f32,
    /// `Item.useAnimation` in ticks — the useStyle 8's wind-up gate.
    pub(crate) use_animation: i32,
    /// `sItem.type` — the useStyle-1 arm's per-item specials: the Bladed
    /// Glove claw (1827), the fishing-hammer/Keybrand nudges, the Breaker
    /// Blade's `UsesBetterMeleeItemLocation` offset (`Player.cs:50693-
    /// 50857`, S1-P-i04); the useStyle-3 arm's 946/4707 umbrella nudge
    /// (`:51054-51057`, S1-P-i05). 0 = empty hand.
    pub(crate) item_type: i32,
    /// The held item's atlas quad and frame size, `None` = empty hand.
    pub(crate) item_uv: Option<[f32; 4]>,
    pub(crate) item_size: [f32; 2],
    /// `GetAdjustedItemScale(sItem)` (`Player.cs:42566-42574`) — the
    /// prefixed `Item.scale` (the `meleeScaleGlove` arm has no port
    /// granter). The useStyle-3 extension reads it (`:51043`).
    pub(crate) item_scale: f32,
    /// The light tint at the player tile (`style.shade(...)` output) for the
    /// **body/armour** layers: vanilla's `Lighting.GetColorClamped` skips the
    /// `GlobalBrightness` ×1.2 (`Lighting.cs:211-220`), unlike `GetColor`.
    pub(crate) light: [f32; 3],
    /// The ×1.2 `GlobalBrightness` variant (`Lighting.GetColor`,
    /// `Lighting.cs:216-242`) used only by the hair and held-item layers
    /// (`PlayerDrawSet.cs:440`, `PlayerDrawLayers.cs:3083`).
    pub(crate) light_bright: [f32; 3],
    /// The live mount's draw inputs, `None` = unmounted.
    pub(crate) mount: Option<MountDraw>,
    /// `player.petting.isPetting && player.petting.mount` — the Chillet
    /// mounts' petting frame override (`Mount.cs:5703-5711`).
    pub(crate) petting_mount: bool,
    /// `Player.MountFishronSpecialCounter` (`Player.cs:3004`): the Cute
    /// Fishron's 60/420-tick special window, clamped `/ 60` into the mount
    /// 12 `drawType 0` glow tint (`Mount.cs:5852`, A07-0214).
    pub(crate) mount_fishron_special_counter: f32,
    /// `Colors.CurrentLiquidColor` (`Colors.cs:97-120`): the cross-faded
    /// current liquid colour for the mount 12 `drawType 0` glow
    /// (`Mount.cs:5853`, A07-0214). `[0,0,0,0]` = `Color.Transparent`.
    pub(crate) current_liquid_color: [u8; 4],
    /// `Player.head` — the equipped helmet's armor slot (−1 = none); a set
    /// slot suppresses the hair (`Head.Sets.HidesHead`,
    /// `DataStructures/PlayerDrawLayers.cs:2578`). Slot 0 is real (Familiar Wig). Slot 195
    /// (the Party Hat) draws the ALT hair under the hat instead (hatHair).
    pub(crate) head_armor: i16,
    /// `Player.invis` (the Invisibility buff): the hatHair arm's `!invis`
    /// gate (`PlayerDrawLayers.cs:2104`) — W4-f41.
    pub(crate) invis: bool,
    /// `Player.body` — the chest armor's slot; the composite `Armor/Armor_{n}`
    /// sheet replaces the shirt torso and both arm stacks' sleeve pieces.
    pub(crate) body_armor: i16,
    /// `Player.legs` — the leg armor's slot; replaces the pants sprite.
    pub(crate) leg_armor: i16,
    /// `Player.wearsRobe` (`Player.cs:36110-36120`): a robe body keeps the
    /// armor legs drawn past the shoe-15 override (`PlayerDrawLayers.cs:1466`,
    /// `:1540`).
    pub(crate) wears_robe: bool,
    /// `Player.drawingFootball` (`Player.cs:36078-36086`): the carried
    /// Projectile[861] sprite on the back arm (`PlayerDrawLayers.cs:1429-1437`).
    pub(crate) drawing_football: bool,
    /// W4-d115 wiring round — `Player.neck` (`Player.cs:1686`): the
    /// visible neck accessory's slot (−1 = none, 1..14 = `ArmorIDs.Neck`);
    /// `DrawPlayer_20_NeckAcc` gates `0 < neck < 15`
    /// (`PlayerDrawLayers.cs:2028`).
    pub(crate) neck: i32,
    /// `Player.face` (`Player.cs:1688`) — the worn face accessory's
    /// `ArmorIDs.Face` slot (−1 = none); `GetHairSettings` hides the hair
    /// for `PreventHairDraw` slots (`:16905-16908`).
    pub(crate) face: i16,
    /// `Player.faceHead` (`Player.cs:1696`) — the face-head-layer slot
    /// (−1 = none); hides the hair under any head armor (`:16909-16912`).
    pub(crate) face_head: i16,
    /// `Player.faceFlower` (`Player.cs:1690`): the face-flower accessory's
    /// `ArmorIDs.Face` slot (−1 = none), drawn by `22_FaceAcc`
    /// (`PlayerDrawLayers.cs:2840-2859`).
    pub(crate) face_flower: i16,
    /// `Player.beard` (`ArmorIDs.Beard` slot, 0 = none): the visible beard
    /// accessory (`Player.UpdateVisibleAccessories`, `Player.cs:36916-37304`),
    /// drawn by `DrawPlayer_21_Head`'s beard block (`PlayerDrawLayers.cs:
    /// 2428-2444`).
    pub(crate) beard: i16,
    /// `Player.cBeard` — the beard layer's dye shader (0 = plain).
    pub(crate) c_beard: u32,
    /// `Player.cNeck` — the neck layer's dye shader (0 = plain).
    pub(crate) c_neck: u32,
    /// `Player.Male` (`Player.cs:2536`): `GetHairSettings`/`CreateCompositeData`
    /// shift the torso and both shoulder cells two rows down for a female
    /// (`PlayerDrawSet.cs:2037-2042`).
    pub(crate) female: bool,
    /// `Player.ownedProjectileCounts[902]` (`Player.cs`): the 4818
    /// (`DrawPlayer_08_Backpacks`, `PlayerDrawLayers.cs:470`) held-item
    /// backpack gate (`== 0`).
    pub(crate) owned_projectile_902: i32,
    /// `Player.headRotation` (`PlayerDrawSet.cs:1754-1768`): only the merman
    /// transformation tilts the head (`velocity.Y * direction * 0.1`, clamp
    /// ±0.3); every other living player keeps 0.
    pub(crate) head_rotation: f32,
    /// The head/body/feet `Lighting.GetColorClamped` samples
    /// (`PlayerDrawSet.cs:441-453`): `Position.Y + height * (0.25/0.5/0.75)`.
    /// `light` above stays the body sample (the armour tint); `light_head`
    /// lights the face/eyes/helmet and `light_legs` the pants/shoes.
    pub(crate) light_head: [f32; 3],
    pub(crate) light_legs: [f32; 3],
    /// The hair's `Lighting.GetColor` sample at the head tile (`Player.cs:
    /// 55888-55892`): the ×1.2 `GlobalBrightness` variant of `light_head`.
    pub(crate) light_head_bright: [f32; 3],
    /// `DrawPlayer_38_EyebrellaCloud`'s `Lighting.GetColor(Top + (0,-30))`
    /// sample (`PlayerDrawLayers.cs:4047`) — the ×1.2 `GetColor` variant
    /// 30 px above the hitbox top.
    pub(crate) light_eyebrella: [f32; 3],
    /// `PlayerDrawLayers.cs:3194`'s held-item gates: `frozen`, `dead`,
    /// `wet && heldItem.noWet`, `JustDroppedAnItem`.
    pub(crate) frozen: bool,
    pub(crate) wet: bool,
    /// `heldItem.noWet` (`Item.noWet`).
    pub(crate) held_no_wet: bool,
    /// `Player.JustDroppedAnItem` (`Player.cs:2426`).
    pub(crate) just_dropped_an_item: bool,
    /// `Player.CanVisuallyHoldItem(heldItem)` (`Player.cs:50196`): disables
    /// the rest-hold `flag2` (mount 55/56/61, petting, umbrella while
    /// airborne/pulley), the `PlayerDrawLayers.cs:3184-3187` gate.
    pub(crate) can_visually_hold: bool,
    /// `PlayerDrawSet.hairDyePacked` (`PlayerDrawSet.cs:386-391`): the hair
    /// shader id (0 = plain). The port's `dye` channel carries it.
    pub(crate) hair_dye: u32,
    /// `Player.skinDyePacked` (`Player.cs:2552`): 0 in the decompile — the
    /// field is never assigned, so the skin layers stay plain.
    pub(crate) skin_dye: u32,
    /// `Player.{back,backpack,tail,front,waist,shoe,balloon,balloonFront,
    /// handon,handoff}` (`Player.cs:1680-1700`) resolved by
    /// [`visible_accessory_slots`]. −1 = none.
    pub(crate) back: i16,
    pub(crate) backpack: i16,
    pub(crate) tail: i16,
    pub(crate) front_acc: i16,
    pub(crate) waist: i16,
    pub(crate) shoe_acc: i16,
    pub(crate) balloon: i16,
    pub(crate) balloon_front: i16,
    /// `Player.hasFloatingTube` (`Player.cs:2714`, `:37320-37326`): the
    /// Floating Tube overlay (`Extra[105]`) draws when set (`PlayerDrawSet.cs:
    /// 1797`).
    pub(crate) has_floating_tube: bool,
    /// `Player.hasUnicornHorn`/`hasAngelHalo` (`Player.cs:37325-37332`): the
    /// 22_FaceAcc `Extra[143]` horn and `AccFace[7]` halo (`:2860-2884`).
    pub(crate) has_unicorn_horn: bool,
    pub(crate) has_angel_halo: bool,
    pub(crate) hand_on: i16,
    pub(crate) hand_off: i16,
    /// `Player.cBack/cBackpack/cTail/cFront/cWaist/cShoe/cBalloon/cHandOn/
    /// cHandOff/cFace/cFaceHead` — each accessory layer's dye shader.
    pub(crate) c_back: u32,
    pub(crate) c_backpack: u32,
    pub(crate) c_tail: u32,
    pub(crate) c_front: u32,
    pub(crate) c_waist: u32,
    pub(crate) c_shoe: u32,
    /// `Player.cFlameWaker` (`Player.cs:9728-9743`): the shoe 22/23 dye
    /// (`PlayerDrawLayers.cs:1763-1767`).
    pub(crate) c_flame_waker: u32,
    pub(crate) c_balloon: u32,
    /// `Player.cBalloonFront` (`Player.cs:9779-9789`): the slot-18 front
    /// balloon's dye shader.
    pub(crate) c_balloon_front: u32,
    /// `Player.cFloatingTube` (`Player.cs:2940`, `:9800-9803`): the Floating
    /// Tube overlay's dye shader.
    pub(crate) c_floating_tube: u32,
    /// `Player.cUnicornHorn`/`cAngelHalo` (`Player.cs:9806-9813`).
    pub(crate) c_unicorn_horn: u32,
    pub(crate) c_angel_halo: u32,
    pub(crate) c_hand_on: u32,
    pub(crate) c_hand_off: u32,
    pub(crate) c_face: u32,
    pub(crate) c_face_head: u32,
    /// `Player.cFaceFlower` (`Player.cs:9693`) — the face-flower layer's dye
    /// shader (`PlayerDrawLayers.cs:2857`).
    pub(crate) c_face_flower: u32,
    /// `Main.essScale` (`Main.cs:62264-62277`): the held-item icon pulse
    /// (`UI/ItemSlot.cs:3785-3826`) and `Main.DiscoR/G/B` for the disco arm
    /// (`:3766-3781`). 1.0 / the boot red when the caller has no live value.
    pub(crate) ess_scale: f32,
    pub(crate) disco: [f32; 3],
    /// `Player.stealth` (`Player.cs:4259`): the `GetItemLight`/`GetAlpha`
    /// `lightScalar` (`UI/ItemSlot.cs:3785-3826`).
    pub(crate) stealth: f32,
    /// `Player.shroomiteStealth` / `Player.setVortex`: the
    /// `DrawPlayer_27_HeldItem_ApplyStealthToColor` gates
    /// (`PlayerDrawLayers.cs:3589-3613`); `stealth` above is the scalar.
    pub(crate) shroomite_stealth: bool,
    pub(crate) set_vortex: bool,
    /// `Main.LocalPlayer.miscCounter` (`PlayerDrawLayers.cs:3213`): item 5669
    /// reads the LOCAL player's counter even for remote / display-doll copies.
    pub(crate) local_misc_counter: u32,
    /// `Main.mouseTextColor` (`PlayerDrawSet.cs:770-772`): the legs-222 glow
    /// pulse `((mouseTextColor/255)^2)` (and the other per-frame pulse arms).
    pub(crate) mouse_text_color: u8,
    /// `Player.UsingBiomeTorches` (`PlayerDrawLayers.cs:3160`).
    pub(crate) using_biome_torches: bool,
    /// The drawn kind after the `UsingBiomeTorches` 8/966 remap
    /// (`PlayerDrawLayers.cs:3159-3171` `num`); equals `item_type` otherwise.
    pub(crate) drawn_kind: i32,
    /// `Player.isDisplayDollOrInanimate` (`Player.cs:1550`): the display
    /// doll / hat-rack synthetic players — the 1827/3352 held-item and
    /// bladed-glove `(W-6|6, H-6)` vector3 origin override
    /// (`PlayerDrawLayers.cs:3204-3210`, `:3877-3880`).
    pub(crate) is_display_doll_or_inanimate: bool,
    /// A07-0112 — `Player.HandPosition` (`Player.cs:4176-4203`) for the
    /// display doll / hat rack: `Some` = the on-hand point, `None` = no
    /// hand position (`DelegateMethods.Mount.NoPosition` mounts 52/54/55/56/61
    /// or a non-doll). `ItemCheck_ApplyUseStyle` (`Player.cs:51391-51394`)
    /// puts the held item at `HandPosition ?? Center` with the swing rotation
    /// for the `UsesHandPositionForItemLocationOnDisplayDolls` set
    /// (65/724/1827/3352, `ItemID.cs:78`).
    pub(crate) hand_position_override: Option<[f32; 2]>,
    /// `PlayerDrawSet.SelectedDrawnProjectile` (`PlayerDrawSet.cs:262`).
    pub(crate) selected_drawn_projectile: Option<SelectedDrawnProjectile>,
    /// `Player.compositeFrontArm` (`Player.cs:1906`).
    pub(crate) front_arm: CompositeArmState,
    /// `Player.compositeBackArm`.
    pub(crate) back_arm: CompositeArmState,
    /// `UpdateDyes`' cache for the layers with draw consumers: `cHead/
    /// cBody/cLegs` read the dye slots directly (`Player.cs:9593-9595`) and
    /// `cMount` mirrors `miscDyes[3].dye` (`:9600-9604` — `Mount.currentShader`,
    /// `PlayerDrawSet.cs:432-437`). 0 = plain.
    pub(crate) c_head: u32,
    pub(crate) c_body: u32,
    pub(crate) c_legs: u32,
    pub(crate) c_mount: u32,
    /// `Player.cMinecart` — the cart mounts' dye shader (`PlayerDrawSet.cs:433`,
    /// `Mount.currentShader = mount.Cart ? cMinecart : cMount`). Read by
    /// [`apply_dye`] for [`PlayerPart::Mount`] when [`MountDraw::cart`] is set.
    pub(crate) c_minecart: u32,
    /// `Player.cWings` — the worn wing's dye shader (`Player.cs:9721-9724`).
    /// `apply_dye` stamps it onto the [`PlayerPart::Wings`] strips.
    pub(crate) c_wings: u32,
    /// `PlayerSittingHelper.isSitting` (`PlayerSittingHelper.cs:18`) — the
    /// legs re-slice and the torso drop switch on it.
    pub(crate) sitting: bool,
    /// `GetSittingOffsetInfo`'s `seatAdjustment` (`PlayerSittingHelper.cs:
    /// 23-24`): `-4 + (int)offsetForSeat.Y` — the torso/head drop
    /// (`PlayerDrawSet.cs:345`'s `torsoOffset`, consumed by the torso
    /// sandwich `LegacyPlayerRenderer.cs:205-225` and the composite sites
    /// `PlayerDrawLayers.cs:1216,1266`).
    pub(crate) seat_y_offset: i32,
    /// `PlayerSleepingHelper.isSleeping` (`:13`) — arms the pose rotation.
    pub(crate) sleeping: bool,
    /// `Player.fullRotation` (`PlayerSleepingHelper.cs:73`): `PI/2 *
    /// (-direction)` while asleep.
    pub(crate) full_rotation: f32,
    /// `Player.hairColor` (`Player.cs:2554`) as the 0..1 tint the hair
    /// layer multiplies — W4-f37: the hair window's HSL sliders write it
    /// (`Main.cs:44091-44092`), the default (215, 90, 55) reproduces the
    /// former [`HAIR`] constant bit-for-bit.
    pub(crate) hair_color: [f32; 3],
    /// `Player.hair` (`Player.cs:2568`): the hairstyle index the draw reads
    /// for `TextureAssets.PlayerHair[hair]` (the file is `Player_Hair_{i+1}`,
    /// `AssetInitializer.cs:155-158`).
    pub(crate) hair_style: i32,
    /// `Player.wings` (`Player.cs:1340`): the worn wing's `ArmorIDs.Wing`
    /// slot, 0 = none. The sim's `wings_logic` is the same id.
    pub(crate) wings: i32,
    /// `Player.wingFrame` (`Player.cs:1340`) — the animated band the wing
    /// machine (`UpdateWings`) advances.
    pub(crate) wing_frame: i32,
    /// `ShouldDrawWingsThatAreAlwaysAnimated` (`Player.cs:31025-31036`): the
    /// `ArmorIDs.Wing.Sets.AlwaysAnimated` styles (22/28/45/34/48/39/40/44)
    /// draw only while airborne and not grappling/floating.
    pub(crate) wing_animated: bool,
    /// `Player.dead` — `DrawPlayer_09_Wings` returns early (`:637`).
    pub(crate) dead: bool,
    /// `Player.skinColor` (`Player.cs:2556`) as the 0..1 `colorBodySkin`
    /// tint (`PlayerDrawLayers.cs:798/1088`).
    pub(crate) skin_color: [f32; 3],
    /// `Player.shirtColor` (`Player.cs:2560`), `colorShirt` (`:870/1164`).
    pub(crate) shirt_color: [f32; 3],
    /// `Player.underShirtColor` (`Player.cs:2562`), `colorUnderShirt`
    /// (`:861/1155`).
    pub(crate) under_shirt_color: [f32; 3],
    /// `Player.pantsColor` (`Player.cs:2564`), `colorPants` (`:914`).
    pub(crate) pants_color: [f32; 3],
    /// `Player.shoeColor` (`Player.cs:2566`), `colorShoes` (`:934/944`).
    pub(crate) shoe_color: [f32; 3],
    /// `Player.eyeColor` (`Player.cs:2558`), `colorEye` (`:1031`).
    pub(crate) eye_color: [f32; 3],
    /// W4-f50 deviation 3 — `DrawPlayer_37_BeetleBuff`
    /// (`PlayerDrawLayers.cs:4130-4155`): the live orb count, the 3-frame
    /// wing cycle and the per-orb orbit position/velocity. The layer draws
    /// only while a Beetle set is worn (`beetleOffense || beetleDefense`)
    /// and the player is not a shadow draw.
    pub(crate) beetle_orbs: i32,
    pub(crate) beetle_frame: i32,
    pub(crate) beetle_pos: [[f32; 2]; 3],
    pub(crate) beetle_vel: [[f32; 2]; 3],
    pub(crate) beetle_set: bool,
    /// `Player.shield` (`Player.cs:1584`): the visible shield's
    /// `ArmorIDs.Shield` slot, −1/0 = none (`DrawPlayer_25_Shield`'s
    /// `<= 0 || >= Count` guard, `PlayerDrawLayers.cs:3059`).
    pub(crate) shield: i16,
    /// `Player.shieldRaised` — the −4y lift, the 4 orbiting ghosts and the
    /// sin pulse (`PlayerDrawLayers.cs:2961-3003`).
    pub(crate) shield_raised: bool,
    /// `Player.shieldParryTimeLeft` — the echo's push/fade fraction
    /// (`/20`, `PlayerDrawLayers.cs:3107-3123`).
    pub(crate) shield_parry_time_left: i32,
    /// `Main.GlobalTimeWrappedHourly` — the ghosts' orbit phase and the
    /// pulse's sine (`PlayerDrawLayers.cs:2980/:2998`).
    pub(crate) global_time: f32,
    /// `mount.Cart` — the layer's last-two reverse (`:3124-3127`).
    pub(crate) cart_mounted: bool,
    /// `PlayerDrawSet.shadow` (`Player.cs:54162-54196`): the `GetImmuneAlpha*`
    /// alphaReduction. `1.0` makes the whole set transparent — the F-1 invis
    /// fix (`invis && itemAnimation == 0`, `Player.ShouldNotDraw`
    /// `Player.cs:4006-4015`).
    pub(crate) shadow: f32,
    /// `Player.miscCounter` (`Player.cs`): the per-tick animation clock the
    /// electrified/forbidden/CTG/eyebrella layers read.
    pub(crate) misc_counter: u32,
    /// `Player.rabbitOrderFrame.DisplayFrame`: the rabbit-order egg frame for
    /// heads 259/265 (`PlayerDrawLayers.cs:2238/2280`).
    pub(crate) rabbit_order_frame: i32,
    /// `Player.babyBird` (`PlayerDrawLayers.cs:2240`, `:2487-2513`).
    pub(crate) baby_bird: bool,
    /// `GetHatStacks` (`PlayerDrawLayers.cs:2541-2559`): the 0..2 stack count
    /// of the stackable vanity hats 4955 (259), 205 (13), 5004 (265).
    pub(crate) hat_stacks_4955: i32,
    pub(crate) hat_stacks_205: i32,
    pub(crate) hat_stacks_5004: i32,
    /// `Player.velocity.Y`: the webbed-back/-front split (`:380`, `:3887`).
    pub(crate) velocity_y: f32,
    /// `Player.velocity.X`: the style-40 comet band's `velocity * -1.5`
    /// term (`PlayerDrawLayers.cs:869`).
    pub(crate) velocity_x: f32,
    /// A07-0219 / `Player.cs:4306-4314`: `GetAdvancedShadow(i).Position` for
    /// i = 0..=30 (the ring slots `DrawMeowcartTrail` / `DrawPlayer_ChippysHeadband`
    /// read, `PlayerDrawLayers.cs:2968-2997`, `:2713`).
    pub(crate) advanced_shadow_pos: [[f32; 2]; 31],
    /// A07-0219 / `Player.cs:1884`: `availableAdvancedShadowsCount`.
    pub(crate) advanced_shadow_count: i32,
    /// A07-0219 / `Player.cs:3324-3334`: `Player.MountedCenter` — the
    /// `DrawTiedBalloons` anchor (`PlayerDrawLayers.cs:2898`).
    pub(crate) mounted_center: [f32; 2],
    /// `Player.grappling[0] >= 0`: the style-22 flame trail draws only when
    /// `grappling[0] == -1` (`PlayerDrawLayers.cs:682`).
    pub(crate) grappling: bool,
    /// `Player.carpetFrame` (`Player.cs:1094`): −1 = not gliding.
    pub(crate) carpet_frame: i32,
    /// `Player.portableStoolInfo.IsInUse` (`Player.cs:3245`).
    pub(crate) portable_stool: bool,
    /// `Player.setForbidden` (`Player.cs:2810`).
    pub(crate) set_forbidden: bool,
    /// `Player.setForbiddenCooldownLocked` (`Player.cs`): the dim ring arm.
    pub(crate) forbidden_cooldown_locked: bool,
    /// `Player.electrified` (`Player.cs:1118`).
    pub(crate) electrified: bool,
    /// `Player.webbed` (`Player.cs:1862`).
    pub(crate) webbed: bool,
    /// `Player.shimmering` (`Player.cs:334`): suppresses the frozen wrap.
    pub(crate) shimmering: bool,
    /// `Player.iceBarrier`/`iceBarrierFrame` (`Player.cs:18446`/`:10469`).
    pub(crate) ice_barrier: bool,
    pub(crate) ice_barrier_frame: i32,
    /// `Player.eyebrellaCloud` (`Player.cs:2008`).
    pub(crate) eyebrella_cloud: bool,
    /// `Player.pulley`/`pulleyDir`/`pulleyFrame` (`Player.cs:1070-1076`).
    pub(crate) pulley: bool,
    pub(crate) pulley_dir: u8,
    pub(crate) pulley_frame: i32,
    /// `Player.solarShields`/`solarShieldPos` (`Player.cs:910-915`).
    pub(crate) solar_shields: i32,
    pub(crate) solar_shield_pos: [[f32; 2]; 3],
    /// `Player.faceMask` (`Player.cs:1692`) and its dye.
    pub(crate) face_mask: i16,
    pub(crate) c_face_mask: u32,
    /// `Player.coat` (`Player.cs:1670`) and its dye.
    pub(crate) coat: i16,
    pub(crate) c_coat: u32,
    /// `Player.cShield` (`Player.cs:2936`): the shield layer's dye.
    pub(crate) c_shield: u32,
    /// `Player.cCarpet` / `cPortableStool` (`Player.cs:9794-9805`): the
    /// Flying Carpet and Portable Stool dye shaders (`apply_dye`).
    pub(crate) c_carpet: u32,
    pub(crate) c_portable_stool: u32,
    /// `Player.skinVariant` (`Player.cs`): the `15_SkinLongCoat` gate and the
    /// `Player_{variant}_14` sheet.
    pub(crate) skin_variant: i32,
    /// `Player.ownedLargeGems` (`Player.cs:906`): the CTG 7-bit mask.
    pub(crate) owned_large_gems: u8,
    /// `Player.isFirstFractalAfterImage`/opacity (`:4151-4170`).
    pub(crate) first_fractal_after_image: bool,
    pub(crate) first_fractal_after_image_opacity: f32,
    /// `Player.eyeHelper.EyeFrameToShow`: the eyelid strip frame.
    pub(crate) eye_frame: i32,
    /// `DrawPlayer_Head_GetTVScreen` (`PlayerDrawLayers.cs:2516-2539`) for the
    /// head-271 TV screen frame: 0 off, 1 low life, 2 wet, 3 default, 4
    /// danger, 5 town/party/lantern. Filled by [`head_tv_screen_for`].
    pub(crate) tv_screen: i32,
    /// `Player.bodyRotation` — stock 0 for a living player (`ResetEffects`);
    /// the death ragdoll integrates it in `UpdateDead` (`Player.cs:17134`).
    pub(crate) body_rotation: f32,
    /// `Player.socialGhost` (`Player.cs:1536`, set by `SetArmorEffectVisuals`
    /// `:37381-37384` for the visible trio head 101/156 + body 66 + legs 55):
    /// the skin/hair/eye/shirt/pants/shoes/legs colours become transparent and
    /// the armor-head/body/legs alpha clamps to `Main.gFade`
    /// (`PlayerDrawSet.cs:1489-1517`).
    pub(crate) social_ghost: bool,
    /// `Player.yoraiz0rDarkness` (`Player.cs:1996`): the head block draws
    /// `Extra[67]` after the eyes with `skinDyePacked`
    /// (`PlayerDrawLayers.cs:2626-2632`).
    pub(crate) yoraiz0r_darkness: bool,
    /// `PlayerDrawSet.Position` (`PlayerDrawSet.cs:341-429`): the hitbox
    /// top-left after the mount/sit/sleep/gfx offsets and the
    /// `Position.Y -= HeightOffsetVisual`. This is the anchor the C# uses for
    /// the absolute-position layers (carpet, stool, pulley, solar shield, CTG,
    /// Eyebrella) and the light samples.
    pub(crate) position: [f32; 2],
    /// `drawPlayer.Size` (`PlayerDrawSet.cs:444-445`): `(width, 42 +
    /// heightBoost)` — the light-sample height.
    pub(crate) player_size: [f32; 2],
    /// A07-0094 — `Player.wind_for_visuals` (`Main.WindForVisuals`,
    /// `Main.cs:2823`) and `Player.wind_in_place` (`WorldGen.InAPlaceWithWind(
    /// Center.ToTileCoordinates(), 1, 1)`): the Witch Broom (23) trinket's
    /// wind sway (`Mount.cs:3591-3604`).
    pub(crate) wind_for_visuals: f32,
    pub(crate) wind_in_place: bool,
    /// A07-0094 — `DrillMountData.beams[i].curTileTarget` (`Mount.cs:6103-6135`):
    /// the Drill's (8) drawType 3 mining-beam tile targets (`(-1, -1)` = none).
    pub(crate) mount_beams: [(i32, i32); 8],
    /// A07-0094 — `ExtraFrameMountData.frame` (`Mount.cs:5928-5965`): the
    /// Pirate Minecart's (35) drawType 2 `Extra[142]` frame.
    pub(crate) mount_pirate_frame: i32,
}

/// A07-0094 — the [`LayerSprite::uv`] sentinel for `TextureAssets.MagicPixel`
/// quads (the Drill's beam lines): `push_layers`/`push_layers_fx` map it to the
/// renderer's built-in white pixel (`r.white_uv()`).
pub(crate) const LAYER_WHITE_UV: [f32; 4] = [-1.0, -1.0, -1.0, -1.0];

/// `WeaponDrawOrder` (`PlayerDrawSet.cs:358`): which of the three
/// `DrawPlayer_27_HeldItem` call slots the held item occupies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeaponDrawOrder {
    BehindBackArm,
    BehindFrontArm,
    OverFrontArm,
}

/// The front-arm composite cell per body frame — the `frameIndex2` switch of
/// `PlayerDrawSet.CreateCompositeData` (`PlayerDrawSet.cs:1958-2030`), with the
/// out-of-range rows keeping the untouched default (0,0): the C# switch has no
/// default arm, so `frameIndex2` stays `default` (`:1935`) and the back cell
/// derives (0,2) (`frameIndex.Y = frameIndex2.Y + 2`, `:2034`).
pub(crate) fn front_arm_cell(frame: u32) -> (u32, u32) {
    match frame {
        0 => (2, 0),
        1 => (3, 0),
        2 => (4, 0),
        3 => (5, 0),
        4 => (6, 0),
        5 => (2, 1),
        6 => (3, 1),
        7..=10 => (4, 1),
        11..=13 => (3, 1),
        14 => (5, 1),
        15..=16 => (6, 1),
        17 => (5, 1),
        18..=19 => (3, 1),
        _ => (0, 0),
    }
}

/// The back arm reuses the front cell two rows down
/// (`frameIndex.Y = frameIndex2.Y + 2`, `PlayerDrawSet.cs:2034`).
pub(crate) fn back_arm_cell(frame: u32) -> (u32, u32) {
    let (col, row) = front_arm_cell(frame);
    (col, row + 2)
}

/// Front shoulder cell — `pt2 = (0, 1)` (`PlayerDrawSet.cs:1939`).
pub(crate) const FRONT_SHOULDER_CELL: (u32, u32) = (0, 1);

/// Back shoulder cell — `pt = (1, 1)` (`PlayerDrawSet.cs:1938`).
pub(crate) const BACK_SHOULDER_CELL: (u32, u32) = (1, 1);

/// Torso skin cell — `pt3 = default` with the case-5 override to column 1
/// (`PlayerDrawSet.cs:1940,1975`).
pub(crate) fn torso_cell(frame: u32) -> (u32, u32) {
    if frame == 5 { (1, 0) } else { (0, 0) }
}

/// `compShoulderOverFrontArm`: when true the shoulder stack draws after (over)
/// the arm stack. Default true; rows 1, 2 and 5 clear it
/// (`PlayerDrawSet.cs:1956,1961,1966,1971,1976`).
pub(crate) fn shoulder_over_front_arm(frame: u32) -> bool {
    !matches!(frame, 1 | 2 | 5)
}

/// [`shoulder_over_front_arm`] plus the body-190 reset
/// (`DataStructures/PlayerDrawSet.cs:2034-2037`, `ArmorIDs.cs:679`): the chest armour whose
/// shoulders stay behind the arm overrides the row rule.
pub(crate) fn shoulder_over_front_arm_for(frame: u32, body_armor: i16) -> bool {
    if body_armor > 0 && crate::id_tables::shoulders_always_in_the_back(body_armor) {
        false
    } else {
        shoulder_over_front_arm(frame)
    }
}

/// `CreateCompositeData_DetermineShoulderOffsets` (`PlayerDrawSet.cs:
/// 2050-2239`): the front shoulder's per-body/frame X nudge (raw pixels,
/// multiplied by `direction` at `:2026-2027`; the C# never assigns
/// `backShoulderOffset`). Only the seven targeted bodies move.
pub(crate) fn front_shoulder_offset_x(body_armor: i16, frame: i32) -> f32 {
    match body_armor {
        55 | 71 => match frame {
            6 => -2.0,
            7..=10 => -4.0,
            11..=14 | 18 | 19 => -2.0,
            _ => 0.0,
        },
        204 => match frame {
            7..=9 => -2.0,
            15..=17 => 2.0,
            _ => 0.0,
        },
        183 => match frame {
            6 => -2.0,
            7..=10 => -4.0,
            11..=13 | 18 | 19 => -2.0,
            15 | 16 => 2.0,
            _ => 0.0,
        },
        201 => match frame {
            7..=10 => -2.0,
            15 | 16 => 2.0,
            _ => 0.0,
        },
        101 => match frame {
            7..=10 => -2.0,
            14..=17 => 2.0,
            _ => 0.0,
        },
        207 => match frame {
            6..=14 | 18 | 19 => -2.0,
            _ => 0.0,
        },
        _ => 0.0,
    }
}

/// `ArmorIDs.Body.Sets.showsShouldersWhileJumping` (`ID/ArmorIDs.cs:714`) — the
/// body ids whose composite shoulders stay visible while jumping. The set is
/// unordered; the list is sorted for readability.
const SHOWS_SHOULDERS_WHILE_JUMPING: [i16; 34] = [
    24, 46, 54, 55, 56, 65, 66, 67, 69, 70, 71, 73, 75, 92, 95, 105, 106, 175, 176, 177, 182, 183,
    187, 190, 194, 197, 198, 201, 204, 226, 227, 229, 239, 259,
];

/// `PlayerDrawSet.cs:1933-1937` + `:1984-1987`: `flag` starts true and is
/// only overwritten when `drawPlayer.body > 0` (`:1940-1943`), so body slot 0
/// (and any negative slot) keeps the default-true flag; on body row 5 an
/// armor that does NOT show its shoulders while jumping raises
/// `hideCompositeShoulders` (`:1990-1993` clears the flag). The coat /
/// front-arm arms that raise it on every row live in
/// [`hide_composite_shoulders_with`]. The vanilla then skips the shoulder
/// pieces (`PlayerDrawLayers.cs:1307` the back shoulder, `:3624` the front
/// shoulder). Row 5 is the falling pose, so a worn chest armor loses its
/// shoulders on every fall.
pub(crate) fn hide_composite_shoulders(body_frame: u32, body_armor: i16) -> bool {
    if body_frame != 5 || body_armor <= 0 {
        return false;
    }
    !SHOWS_SHOULDERS_WHILE_JUMPING.contains(&body_armor)
}

/// `PlayerDrawSet.cs:1938-1945`: the coat (`drawPlayer.coat > 0`) and a front
/// accessory in `ArmorIDs.Front.Sets.HidesCompositeShoulders` raise
/// `hideCompositeShoulders` on EVERY body frame; the body-row-5
/// `!showsShouldersWhileJumping` arm is the one [`hide_composite_shoulders`]
/// already covers. `front` is the `ArmorIDs.Front` slot.
pub(crate) fn hide_composite_shoulders_with(
    body_frame: u32,
    body_armor: i16,
    coat: i16,
    front: i16,
) -> bool {
    // `ArmorIDs.cs:1921`: `CreateBoolSet(false, 8, 11, 15, 16, 17)`.
    if coat > 0 || matches!(front, 8 | 11 | 15 | 16 | 17) {
        return true;
    }
    hide_composite_shoulders(body_frame, body_armor)
}

/// The raw `OffsetsPlayerHeadgear` table row — Y is 0 exactly at rows 7-9 and
/// 14-16, 2 elsewhere (`Main.cs:534-556`).
pub(crate) fn headgear_offset(frame: u32) -> f32 {
    crate::player::offsets_player_headgear_y(frame as usize)
}

/// The shift the composite consumers apply (`PlayerDrawLayers.cs:1257-1261`,
/// `:1263-1265`, `:1940-1942`, `:3579-3581`): `vector2.Y -= 2; vector +=
/// vector2 * -(FlipVertically).ToDirectionInt()`. `ToDirectionInt(false)` is
/// `-1` (`Utils.cs:2010-2017`), so for the un-flipped player the multiplier is
/// `+1` and the shift is `OffsetsPlayerHeadgear.Y - 2` — the torso and both arm
/// stacks sit 2 px HIGHER on the zero-headgear rows (7-9/14-16, the walk-bob
/// peaks where the head frame's art rides 2 px up) and unshifted elsewhere;
/// legs and head never shift. The port used to compute `2 - Y`, dropping the
/// torso 2 px on those rows and opening a background band under the chin.
pub(crate) fn headgear_composite_shift(frame: u32) -> f32 {
    headgear_offset(frame) - 2.0
}

/// The composite cells a preview reads (`PlayerDrawSet.cs:1937-2047`):
/// `(torso, front shoulder, back shoulder, front arm, back arm)`.
/// `pt3 = (0,0)`, `pt2 = (0,1)`, `pt = (1,1)`; a female preview shifts the
/// torso/shoulder cells two rows down (`:2040-2042`), while the arms come
/// from [`front_arm_cell`]`(body)` and its `+2` back-arm twin (`:2034`).
///
/// Shared by the UI previews (`render::entities::draw_player_preview`) and
/// the creation screen so the chest garment is never sampled from the wrong
/// row (BUG-15).
pub(crate) fn composite_preview_cells(
    female: bool,
    body: u32,
) -> ((u32, u32), (u32, u32), (u32, u32), (u32, u32), (u32, u32)) {
    let shift = if female { 2 } else { 0 };
    let (torso_col, torso_row) = torso_cell(body);
    let (arm_col, arm_row) = front_arm_cell(body);
    (
        (torso_col, torso_row + shift),
        (0, 1 + shift),
        (1, 1 + shift),
        (arm_col, arm_row),
        (arm_col, arm_row + 2),
    )
}

/// The held-item slot for the starter player: `weaponDrawOrder` defaults to
/// `BehindFrontArm` (`PlayerDrawSet.cs:358`); the 4952 pet and golf-club
/// overrides (`359-365`) are out of scope.
pub(crate) fn weapon_draw_order() -> WeaponDrawOrder {
    WeaponDrawOrder::BehindFrontArm
}

/// `PlayerDrawSet.AdjustmentsFor*Mount` (`PlayerDrawSet.cs:1819-1908`): the
/// ride overrides the default weapon slot. The wolf (52), rat (55), bat (56)
/// and pixie (61) put the item behind the back arm; the velociraptor (54)
/// keeps the default front-arm slot except during the useStyle-8 throw
/// (`:1884-1888`). Every other mount keeps `PlayerDrawSet.cs:358`.
pub(crate) fn weapon_draw_order_for(s: &PlayerCompositeState) -> WeaponDrawOrder {
    // `PlayerDrawSet.cs:358-366`: the 4952 pet draws behind the back arm and
    // the golf club at the top of its swing (`itemAnimation >
    // itemAnimationMax`) draws over the front arm. `GolfHelper.cs:291-301`
    // holds the club ids.
    let mut order = WeaponDrawOrder::BehindFrontArm;
    if s.item_type == 4952 {
        order = WeaponDrawOrder::BehindBackArm;
    }
    if is_golf_club(s.item_type) && s.swing_anim_ticks > s.swing_max_ticks {
        order = WeaponDrawOrder::OverFrontArm;
    }
    let Some(m) = s.mount else {
        return order;
    };
    match m.id {
        52 | 55 | 56 | 61 => WeaponDrawOrder::BehindBackArm,
        54 => {
            if s.use_style == 8 && s.swing > 0.0 {
                WeaponDrawOrder::OverFrontArm
            } else {
                WeaponDrawOrder::BehindFrontArm
            }
        }
        _ => order,
    }
}

/// `GolfHelper.IsPlayerHoldingClub` (`GolfHelper.cs:291-301`): 4039 and the
/// 4092..4094 / 4587..4598 club ranges.
fn is_golf_club(kind: i32) -> bool {
    kind == 4039 || (4092..=4094).contains(&kind) || (4587..=4598).contains(&kind)
}

/// UV of one 40x56 frame in a player part strip.
///
/// The row count rounds **up**: the head/eye-whites/eyes strips are 1118 px
/// tall, i.e. 19 full rows plus a 54-px row 19 (`Player_0_0`), so a `floor`
/// count clamped the walk cycle's fastest band (row 19) back onto row 18 and
/// the head lagged the legs by one frame. Row 19 keeps the full 56-px source
/// rect (C# draws y 1064..1120 on the 1118-px strip): the quad is not squeezed
/// onto the 54-px row; the 2-px overrun lands in the atlas's transparent
/// padding instead of the neighbouring sheet.
pub(crate) fn player_frame_uv(tex: &BgTex, row: u32) -> [f32; 4] {
    let rows = (tex.h / 56.0).ceil().max(1.0);
    let r = (row as f32).min(rows - 1.0);
    let dv = (tex.uv[3] - tex.uv[1]) * (56.0 / tex.h);
    let v0 = tex.uv[1] + dv * r;
    [tex.uv[0], v0, tex.uv[2], v0 + dv]
}

/// `PlayerDrawSet.cs:1775-1794`: the hair frame is the body frame shifted up
/// six rows (`bodyFrame.Y -= 336`) and cropped 2 px (`Height -= 2`). The
/// `Player_Hair_*` strips are 14 rows (784 px), so body rows 0..6 land on hair
/// row 0 and rows 7..19 on hair rows 1..13.
pub(crate) fn hair_row(body_frame: u32) -> u32 {
    body_frame.saturating_sub(6)
}

/// The hair source rect: one 40x54 frame at [`hair_row`] (`hairBackFrame`).
pub(crate) fn hair_uv(tex: &BgTex, body_frame: u32) -> [f32; 4] {
    hair_uv_height(tex, body_frame, 54.0)
}

/// [`hair_uv`] at an explicit art height: `hairBackFrame` keeps the full
/// 54 px, while `hairFrontFrame.Height = 26` crops the fringe
/// (`PlayerDrawSet.cs:1787`). The crop is taken off the top of the 56-px
/// cell, exactly like the C# source rect.
pub(crate) fn hair_uv_height(tex: &BgTex, body_frame: u32, height: f32) -> [f32; 4] {
    let uv = player_frame_uv(tex, hair_row(body_frame));
    let dv = (uv[3] - uv[1]) * (height / 56.0);
    [uv[0], uv[1], uv[2], uv[1] + dv]
}

/// The helmet source rect: the normal-hat branch draws `bodyFrame` with
/// `Height -= 4` (`PlayerDrawLayers.cs:2254-2261`), a 40x52 crop.
pub(crate) fn helmet_uv(tex: &BgTex, body_frame: u32) -> [f32; 4] {
    let uv = player_frame_uv(tex, body_frame);
    let dv = (uv[3] - uv[1]) * (4.0 / 56.0);
    [uv[0], uv[1], uv[2], uv[3] - dv]
}

/// UV of a 40x56 composite cell in a 9x4 player part sheet.
pub(crate) fn player_cell_uv(tex: &BgTex, col: u32, row: u32) -> [f32; 4] {
    let cols = (tex.w / 40.0).floor().max(1.0);
    let rows = (tex.h / 56.0).floor().max(1.0);
    let du = (tex.uv[2] - tex.uv[0]) / cols;
    let dv = (tex.uv[3] - tex.uv[1]) / rows;
    let c = (col as f32).min(cols - 1.0);
    let r = (row as f32).min(rows - 1.0);
    [
        tex.uv[0] + du * c,
        tex.uv[1] + dv * r,
        tex.uv[0] + du * (c + 1.0),
        tex.uv[1] + dv * (r + 1.0),
    ]
}

/// Mirrors a UV quad horizontally (`SpriteEffects.FlipHorizontally`).
pub(crate) fn flip_uv(uv: [f32; 4], flip: bool) -> [f32; 4] {
    if flip {
        [uv[2], uv[1], uv[0], uv[3]]
    } else {
        uv
    }
}

/// Mirrors a UV quad vertically (`SpriteEffects.FlipVertically`).
pub(crate) fn flip_uv_v(uv: [f32; 4], flip: bool) -> [f32; 4] {
    if flip {
        [uv[0], uv[3], uv[2], uv[1]]
    } else {
        uv
    }
}

/// W4-f50 deviation 3 — `DrawPlayer_37_BeetleBuff`
/// (`PlayerDrawLayers.cs:4016-4023`): the trail ghost's tint scale
/// `0.5f - j * 0.1f` applied to every byte channel (`(byte)((float)(int)
/// channel * num)` — the float product truncated, then the byte wrap).
pub(crate) fn beetle_ghost_scale(j: u32) -> f32 {
    0.5 - j as f32 * 0.1
}

/// The ghost tint (`PlayerDrawLayers.cs:4018-4023`): the base armour-body
/// colour's BYTES scaled by [`beetle_ghost_scale`] — `(byte)((float)(int)
/// channel * num)`, the float product truncated then the byte wrap. The
/// input/output are sRGB bytes (the C# `Color` channels); the draw side
/// converts to linear when it stamps the sprite.
pub(crate) fn beetle_ghost_color(base: [u8; 4], j: u32) -> [u8; 4] {
    let num = beetle_ghost_scale(j);
    [
        (base[0] as f32 * num) as u8,
        (base[1] as f32 * num) as u8,
        (base[2] as f32 * num) as u8,
        (base[3] as f32 * num) as u8,
    ]
}

/// The BeetleOrb sheet's frame rect (`PlayerDrawLayers.cs:4025`):
/// `Rectangle(0, Height/3 * beetleFrame + 1, Width, Height/3 - 2)` — the
/// 3-row wing cycle, 1 px down and 2 px cropped. INTEGER division on the
/// sheet height (the C# `Height()` is an int).
pub(crate) fn beetle_orb_uv(tex: &BgTex, frame: i32) -> [f32; 4] {
    let h = tex.h as i32;
    let row_h = h / 3;
    let y0 = row_h * frame + 1;
    let cell_h = row_h - 2;
    let du = tex.uv[2] - tex.uv[0];
    let dv = tex.uv[3] - tex.uv[1];
    [
        tex.uv[0],
        tex.uv[1] + dv * (y0 as f32 / tex.h),
        tex.uv[0] + du,
        tex.uv[1] + dv * ((y0 + cell_h) as f32 / tex.h),
    ]
}

/// The orb sprite's draw position (`PlayerDrawLayers.cs:4025`/`:4028`):
/// the integer-truncated player centre + `beetlePos[i]` + the ghost's
/// `-beetleVel[i] * j` trail offset, minus the origin `(Width/2,
/// Height/6)` (INTEGER division — the C# `new Vector2(W/2, H/6)`).
pub(crate) fn beetle_orb_pos(
    center: [f32; 2],
    beetle_pos: [f32; 2],
    beetle_vel: [f32; 2],
    j: u32,
    tex: &BgTex,
) -> [f32; 2] {
    let origin = [
        (tex.w as i32 / 2) as f32,
        (tex.h as i32 / 6) as f32,
    ];
    [
        center[0].trunc() + beetle_pos[0] - beetle_vel[0] * j as f32 - origin[0],
        center[1].trunc() + beetle_pos[1] - beetle_vel[1] * j as f32 - origin[1],
    ]
}

/// `TextureAssets.Wings.Length` (`ArmorIDs.cs:2240`, `Wing.Count = 52`).
pub(crate) const WING_SHEETS: usize = 52;

/// The styles whose `DrawPlayer_09_Wings` arm calls
/// `ShouldDrawWingsThatAreAlwaysAnimated` (`PlayerDrawLayers.cs:653/683/702/
/// 727/805/866`). `ArmorIDs.Wing.Sets.AlwaysAnimated` also lists 40/44, but
/// those layer arms do NOT gate on it (only the WingFrame machine does), so
/// they must draw while grounded.
const ALWAYS_ANIMATED_WINGS: [i32; 6] = [22, 28, 45, 34, 48, 39];

/// `TextureAssets.GlowMask[id]` (`Images/Glow_{id}`) ids the wing layer
/// overlays (`PlayerDrawLayers.cs:985/1002/1004/1035/1009/970/782`).
pub(crate) const WING_GLOW_IDS: [u16; 7] = [92, 181, 183, 213, 251, 272, 366];

/// The non-wing `GlowMask` overlays the body/leg/held-item layers read:
/// `PlayerDrawSet.legsGlowMask` (17/187/199/212/249/250/274/303/306/307,
/// `PlayerDrawSet.cs:746-806`), the long-coat 363 and held-item 195/218/220,
/// the Shimmer Cloak's 331/332 (`PlayerDrawLayers.cs:3926-3977`, `:630-651`)
/// and the
/// `Item.glow_mask` sheets of the drawable (non-`noUseGraphic`, `useStyle`/
/// `holdStyle` non-zero) held items the `PlayerDrawLayers.cs:3499-3510` glow
/// pass reads: 5/10/36/38/93/98/129/178/194/196/197/198/218/227/234/238/244/
/// 328/355/372/373 (incl. the 3870 staff's 238, `:3437-3441`); 308 is head
/// 269's FrontShoulder overlay (`:107-117`, `:3800-3810`, A07-0091). The atlas
/// packer and `make_player_assets` both walk this list.
pub(crate) const PLAYER_GLOW_IDS: [u16; 61] = [
    5, 10, 15, 16, 17, 36, 38, 41, 93, 96, 98, 129, 178, 184, 187, 194, 195, 196, 197, 198, 199,
    208, 209, 212, 218, 220, 227, 234, 238, 240, 242, 244, 245, 249, 250, 256, 273, 274, 301, 302,
    303, 304, 305, 306, 307, 308, 309, 328, 331, 332, 355, 357, 363, 364, 365, 367, 372, 373, 375,
    376, 378,
];

/// Look up a `GlowMask[id]` sheet from [`PlayerAssets::player_glow`].
fn player_glow_tex(a: &PlayerAssets, id: u16) -> Option<BgTex> {
    a.player_glow
        .iter()
        .find(|(i, _)| *i == id)
        .and_then(|(_, t)| *t)
}

/// One vertical wing band: `Rectangle(0, H/rows * wingFrame, W, H/rows)`
/// (`PlayerDrawLayers.cs:959`). INTEGER division on the sheet height.
pub(crate) fn wing_uv(tex: &BgTex, rows: i32, frame: i32) -> [f32; 4] {
    let rows = rows.max(1);
    let band = (tex.h as i32 / rows) as f32;
    let y0 = band * frame.max(0) as f32;
    let du = tex.uv[2] - tex.uv[0];
    let dv = tex.uv[3] - tex.uv[1];
    [
        tex.uv[0],
        tex.uv[1] + dv * (y0 / tex.h),
        tex.uv[0] + du,
        tex.uv[1] + dv * ((y0 + band) / tex.h),
    ]
}

/// The wing band's centre-of-draw origin (`W/2, H/rows/2`,
/// `PlayerDrawLayers.cs:923`; the glow/wing arms `:994`, `:1020`, `:1038`,
/// `:1045` repeat the same integer expression): every division is C# int
/// arithmetic — `Height() / rows` then `/ 2` truncates an odd band (`7 -> 3`),
/// not 3.5. The port subtracts it from the C# draw position to obtain the
/// sprite's top-left.
pub(crate) fn wing_origin(tex: &BgTex, rows: i32) -> [f32; 2] {
    [
        (tex.w as i32 / 2) as f32,
        (tex.h as i32 / rows.max(1) / 2) as f32,
    ]
}

/// The C# `vector` the wing anchors hang off (`PlayerDrawLayers.cs:644`):
/// `Position + (width/2, height - bodyFrame.Height/2) + (0,7)`. Expressed in
/// body-top-left (`origin`) terms both `heightBoost` and `PlayerOffset`
/// cancel, leaving `origin + (20, 31)`.
pub(crate) fn wing_vector(origin: [f32; 2]) -> [f32; 2] {
    [origin[0] + 20.0, origin[1] + 31.0]
}

/// `DrawPlayer_09_Wings` (`PlayerDrawLayers.cs:655-1105`). The C# draws one
/// animated band per style (plus a handful of style-specific overlays); the
/// port mirrors the band geometry, the per-style row count/offset/tint, the
/// glow-mask overlay, the style-22 `ItemFlame[1866]` trail, the style-40
/// comet sub-bands and the style-44 `PlayerRainbowWings` overlay (the
/// `Extra[171]` sheet; the `HallowBoss` misc-shader hue pass is not available
/// — `docs/ANALYSIS.md` "Wing sub-effects").
fn wing_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if s.wings <= 0 || s.dead {
        return Vec::new();
    }
    if ALWAYS_ANIMATED_WINGS.contains(&s.wings) && !s.wing_animated {
        return Vec::new();
    }
    let Some(tex) = a.wings.get(s.wings as usize).copied().flatten() else {
        return Vec::new();
    };
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    // `PlayerDrawLayers.cs:661`: `directions = drawPlayer.Directions =
    // (direction, gravDir)` — every per-style anchor offset multiplies BOTH
    // components (`:681/711/736/804/823/839/906/993`).
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    // `PlayerDrawSet.Position` includes `gfxOffY` (`LegacyPlayerRenderer.cs:
    // 468`), so the wing anchor rides it too (all other layers do).
    let base = wing_vector([s.origin[0], s.origin[1] + s.gfx_off_y]);
    // `A07-0081 / PlayerDrawLayers.cs:763,839`: styles 34 and 48 anchor on
    // `drawinfo.Position + drawPlayer.Size / 2f` (the live hitbox size
    // `42 + heightBoost`), NOT on `vector` (whose Y folds `height - 21` and
    // cancels `heightBoost`). `Position` already carries `gfxOffY`.
    let center = [
        s.position[0] + s.player_size[0] * 0.5,
        s.position[1] + s.player_size[1] * 0.5,
    ];
    let mut out = Vec::new();
    // `drawinfo.stealth *= drawinfo.stealth` (`PlayerDrawLayers.cs:758/851/
    // 966/972`): the translucent arms scale by stealth squared. A07-0054:
    // `drawinfo.stealth` is the derived `draw_stealth(s)`, not raw Player.stealth.
    let ds = draw_stealth(s);
    let stealth2 = ds * ds;
    if s.wings == 40 {
        // `PlayerDrawLayers.cs:849-895` — the style-40 comet: a 14-row sheet
        // (`Frame(1, 14, 0, k)`, 2-px crop), 6 sub-bands grounded
        // (`velocity.Y == 0`: k 8..14, modulus 3) or 8 airborne (k 0..8,
        // modulus 4), each offset by the rotating
        // `(0, 0.5).RotatedBy(...) * (num10 + 1)` vector and the
        // `velocity * -1.5 * (num10 / num9)` drift, tinted
        // `(250,250,250,100)·stealth²` (`apply_shadow` supplies (1-shadow)).
        // The C# `j` loop runs `0..1` (`:857`), so only the j = 0 arm exists.
        let band = (tex.h as i32 / 14) as f32;
        let color = [
            250.0 / 255.0 * stealth2,
            250.0 / 255.0 * stealth2,
            250.0 / 255.0 * stealth2,
            100.0 / 255.0 * stealth2,
        ];
        let anchor = [base[0] - 4.0 * dir, base[1]];
        let velocity = [-1.5 * s.velocity_x, -1.5 * s.velocity_y];
        let (num7, num8, num9) = if s.velocity_y == 0.0 {
            (8i32, 14i32, 3i32)
        } else {
            (0i32, 8i32, 4i32)
        };
        let norm = s.misc_counter as f32 / 300.0; // `miscCounterNormalized`
        let size = [tex.w - 2.0, band - 2.0];
        let origin = [size[0] / 2.0, size[1] / 2.0];
        for k in num7..num8 {
            let num10 = (k - num7) % num9;
            let ang = (norm * (2.0 + num10 as f32) + num10 as f32 * 0.5)
                * std::f32::consts::TAU;
            let (sn, cs) = ang.sin_cos();
            // `new Vector2(0f, 0.5f).RotatedBy(ang) * (num10 + 1)`
            let orbit = [
                -0.5 * sn * (num10 + 1) as f32,
                0.5 * cs * (num10 + 1) as f32,
            ];
            let drift = num10 as f32 / num9 as f32;
            let mut uv = wing_uv(&tex, 14, k);
            let du = uv[2] - uv[0];
            let dv = uv[3] - uv[1];
            uv[2] = uv[0] + du * (size[0] / tex.w);
            uv[3] = uv[1] + dv * (size[1] / band);
            out.push(LayerSprite {
                part: PlayerPart::Wings,
                pos: [
                    anchor[0] + orbit[0] + velocity[0] * drift + dir * 3.0 - origin[0],
                    anchor[1] + orbit[1] + velocity[1] * drift - origin[1],
                ],
                size,
                // A07: `playerEffect` carries `FlipVertically` under gravDir −1.
                uv: flip_uv_v(flip_uv(uv, dir < 0.0), grav < 0.0),
                color,
                rotation: 0.0,
                dye: 0,
            });
        }
        return out;
    }
    // (rows, anchor, crop2, tint) per style. The default arm
    // (`:897-961`) is rows 4 at `vector + (-9,2)` tinted `colorArmorBody`.
    let (rows, anchor, crop2, mut color) = match s.wings {
        // `:651-680` — the Flame Wings' 7-row band at (-9,26); the 7
        // `ItemFlame[1866]` trail sprites (`:682-698`) are emitted below.
        22 => (7, [base[0] - 9.0 * dir, base[1] + 26.0 * grav], false, body_color(s)),
        // `:681-699` — Ghost Wings: 4 rows at (0,19), 2-px crop,
        // `Color.Lerp(colorArmorBody, White, 1)` = white; the `Extra[38]`
        // overlay is emitted below.
        28 => (4, [base[0], base[1] + 19.0 * grav], true, [1.0, 1.0, 1.0, 1.0]),
        // `:700-724` — Starboard Rainbow: 6 rows at (0,22), white.
        45 => (6, [base[0], base[1] + 22.0 * grav], false, [1.0, 1.0, 1.0, 1.0]),
        // `:725-743` — 6 rows, `Position + Size/2 - 4·dir`,
        // `(250,250,250,100·stealth)`.
        34 => (
            6,
            [center[0] - 4.0 * dir, center[1]],
            true,
            [
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                100.0 / 255.0 * stealth2,
            ],
        ),
        // `:773-787` — Luna: 8 rows at `(0, 8/6)` with the -4 x pull,
        // `GetLunaGlowColor(scaleByShadow: true) * stealth²·(1−shadow)`:
        // `(1,1,1,100/255)·[0.85..1]` from `miscCounter`, two `(1−shadow)`
        // factors (the `GetImmuneAlphaPure` one rides `apply_shadow`).
        // `:780` anchors on `Position` (which
        // includes `gfxOffY`, `LegacyPlayerRenderer.cs:457/468`):
        // `base[1]` is `Position.Y + 21`, so the C#'
        // `Position.Y + height - bodyFrame.Height/2 + vector7` is
        // `base[1] - 7 + vector7`.
        51 => (
            8,
            [
                base[0] - 4.0 * dir,
                base[1] - 7.0 + if s.grav_dir < 0.0 { 8.0 } else { 6.0 },
            ],
            true,
            {
                let v = luna_glow_scale(s) * stealth2 * (1.0 - s.shadow.clamp(0.0, 1.0));
                [v, v, v, 100.0 / 255.0 * v]
            },
        ),
        // `:760-786` / `:787-802` — 11 rows at (1,1)+headgear(-2), -4 x pull.
        47 | 49 => (
            11,
            [
                base[0] + (1.0 - 4.0) * dir,
                base[1] + (headgear_offset(s.body_frame) - 1.0) * grav,
            ],
            true,
            body_color(s),
        ),
        // `:803-819` — 8 rows at `Position + Size/2 + (4,0)·Directions - 4·dir`.
        48 => (8, [center[0] + 4.0 * dir - 4.0 * dir, center[1]], true, body_color(s)),
        // `:883-896` — 11 rows at the vector, -4 x pull.
        50 => (11, [base[0] - 4.0 * dir, base[1]], false, body_color(s)),
        // `:864-882` — 6 rows at (-6,-7).
        39 => (6, [base[0] - 6.0 * dir, base[1] - 7.0 * grav], true, body_color(s)),
        // `:820-863` — the 14-row comet band is handled by the early
        // `s.wings == 40` branch above (6/8 sub-bands).
        // `:897-961` default arm.
        id => {
            let (rows, ox, oy) = match id {
                43 => (7, -5.0, -7.0),
                44 => (7, 0.0, 0.0),
                5 => (4, 4.0, -4.0),
                27 => (4, 3.0, 0.0),
                41 => (4, -1.0, 0.0),
                12 => (4, -1.0, -1.0),
                _ => (4, 0.0, 0.0),
            };
            (
                rows,
                [base[0] + (ox - 9.0) * dir, base[1] + (oy + 2.0) * grav],
                false,
                body_color(s),
            )
        }
    };
    // `:929-957`: the translucent/fading styles override the alpha. Styles
    // 9/29/10 scale the WHOLE colour by `stealth²·(1−shadow)` in the C#
    // (`:964-974`); the `(1−shadow)` factor rides the whole-set
    // [`apply_shadow`] pass exactly like `GetImmuneAlphaPure`, so only the
    // `stealth²` is baked here. 31/32 scale only the alpha by `stealth`
    // (`:980-987`). 11 clamps its alpha to `Main.gFade` (`:976-979`).
    match s.wings {
        9 | 29 => {
            color = [
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                100.0 / 255.0 * stealth2,
            ]
        }
        10 => {
            color = [
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                250.0 / 255.0 * stealth2,
                175.0 / 255.0 * stealth2,
            ]
        }
        // `:953-957` — alpha `160*stealth`, then the whole colour `*= 0.9` (the
        // multiply scales alpha too: 160*0.9 = 144 at stealth 1).
        6 => {
            color[3] = 160.0 / 255.0 * ds;
            for c in &mut color {
                *c *= 0.9;
            }
        }
        31 => color[3] = 220.0 / 255.0 * ds,
        32 => color[3] = 127.0 / 255.0 * ds,
        // `:976-979`: `if (wings == 11 && color9.A > Main.gFade) color9.A =
        // Main.gFade`. `color9.A` already carries `(1−shadow)` through
        // `GetImmuneAlphaPure`, i.e. `apply_shadow`; pre-divide so the pass
        // lands on `min(1−shadow, gFade/255)`.
        11 => {
            let keep = 1.0 - s.shadow.clamp(0.0, 1.0);
            let gf = crate::item::main_g_fade(s.global_time) as f32 / 255.0;
            color[3] = if keep <= 0.0 {
                0.0
            } else {
                keep.min(gf).min(1.0) / keep
            };
        }
        _ => {}
    }
    let band = (tex.h as i32 / rows) as f32;
    // `:713`: Ghost Wings (28) sample `miscCounter / 5 % 4` (the always-
    // animated `ShouldDrawWingsThatAreAlwaysAnimated` path returns before
    // `UpdateWings` ever writes `wingFrame`); every other style uses the
    // wing machine's `wingFrame`.
    let frame = if s.wings == 28 {
        (s.misc_counter / 5 % 4) as i32
    } else {
        s.wing_frame
    };
    let mut uv = wing_uv(&tex, rows, frame);
    let mut size = [tex.w, band];
    let mut origin = wing_origin(&tex, rows);
    if crop2 {
        // `Rectangle.Width -= 2; Height -= 2; origin = rect.Size()/2`
        // (`:689-691/736-738`): crop BOTH axes and recentre the cropped rect —
        // the source v-span shrinks with the height drop too.
        let du = uv[2] - uv[0];
        let dv = uv[3] - uv[1];
        uv[2] = uv[0] + du * ((tex.w - 2.0) / tex.w);
        uv[3] = uv[1] + dv * ((band - 2.0) / band);
        size = [tex.w - 2.0, band - 2.0];
        origin = [(tex.w - 2.0) / 2.0, (band - 2.0) / 2.0];
    }
    let main_pos = [anchor[0] - origin[0], anchor[1] - origin[1]];
    let base_layer = LayerSprite {
        part: PlayerPart::Wings,
        pos: main_pos,
        size,
        // C0452 / `PlayerDrawLayers.cs:994`: `drawinfo.playerEffect`.
        uv: flip_uv_v(flip_uv(uv, dir < 0.0), grav < 0.0),
        color,
        rotation: 0.0,
        dye: 0,
    };
    if s.wings == 22 && s.shadow == 0.0 && !s.grappling {
        // `:682-698` — the 7 `ItemFlame[1866]` trail sprites: each tinted
        // `(250-10i, …, 150-10i)` scaled by the cumulatively squared
        // `stealth` (`:686-690`, `stealth *= stealth; stealth *= 1-shadow`),
        // source rect the 7-row Wings band with `Height - 2` (`:695`),
        // origin `(W/2, H/14)`. The port draws the `itemFlamePos` jitter at
        // zero (the C# `PrepareDrawForFrame` RNG, ANALYSIS) and skips when
        // the sheet is absent.
        if let Some(fl) = a.item_flame_1866 {
            let band_h = (tex.h as i32 / 7) as f32;
            let f_origin = [(tex.w as i32 / 2) as f32, (tex.h as i32 / 14) as f32];
            let mut f = ds;
            for i in 0..7usize {
                f = f * f * (1.0 - s.shadow);
                let rgb = ((250 - 10 * i) as f32 * f) as u8;
                let alpha = ((150 - 10 * i) as f32 * f) as u8;
                let mut f_uv = wing_uv(&fl, 7, frame);
                let dv = f_uv[3] - f_uv[1];
                f_uv[3] = f_uv[1] + dv * ((band_h - 2.0) / band_h);
                out.push(LayerSprite {
                    part: PlayerPart::Wings,
                    pos: [anchor[0].floor() - f_origin[0], anchor[1].floor() - f_origin[1]],
                    size: [tex.w, band_h - 2.0],
                    uv: flip_uv_v(flip_uv(f_uv, dir < 0.0), grav < 0.0),
                    color: [
                        rgb as f32 / 255.0,
                        rgb as f32 / 255.0,
                        rgb as f32 / 255.0,
                        alpha as f32 / 255.0,
                    ],
                    rotation: 0.0,
                    dye: 0,
                });
            }
        }
    }
    out.push(base_layer);
    if s.wings == 44 {
        // `:1024-1035` — the `PlayerRainbowWings` overlay: the C# draws the
        // `Extra[171]` sheet through the `HallowBoss` misc shader into a
        // render target and then draws it at the same `vector18.Floor()`
        // rect (H/7 band) tinted `White * stealth * (1-shadow)` (`apply_shadow`
        // supplies the `(1-shadow)`), `shader = cWings` (via `apply_dye`).
        if let Some(ov) = a.extra_171 {
            let o_band = (ov.h as i32 / 7) as f32;
            let o_origin = wing_origin(&ov, 7);
            out.push(LayerSprite {
                part: PlayerPart::Wings,
                pos: [anchor[0] - o_origin[0], anchor[1] - o_origin[1]],
                size: [ov.w, o_band],
                uv: flip_uv_v(flip_uv(wing_uv(&ov, 7, frame), dir < 0.0), grav < 0.0),
                color: [ds, ds, ds, ds],
                rotation: 0.0,
                dye: 0,
            });
        }
    }
    if s.wings == 50 {
        // `:926-929`: the white immune second band over the armored one —
        // `GetImmuneAlphaPure(White, shadow) * stealth² * (1−shadow)`.
        let f = stealth2 * (1.0 - s.shadow);
        let mut band2 = out[out.len() - 1];
        band2.color = [f, f, f, f];
        out.push(band2);
    }
    let tau = std::f32::consts::TAU;
    if s.wings == 45 && s.shadow == 0.0 {
        // `:741-751`: four orbit copies around the base band at the
        // `num5 = cos(2π·miscCounter/75)·4` radius, tinted
        // `(70,70,70,0) * (num5/8 + 0.5) * 0.4` (alpha stays 0); gated on
        // `shadow == 0`. `DrawStarboardRainbowTrail` (`:732/2903`) still needs
        // the advanced-shadow history + Projectile[250] and stays a
        // documented approximation (ANALYSIS "Wing sub-effects").
        let num5 = (tau * s.misc_counter as f32 / 75.0).cos() * 4.0;
        let f = (num5 / 8.0 + 0.5) * 0.4;
        let c = 70.0 / 255.0 * f;
        for n in 0..4 {
            let ang = n as f32 * (std::f32::consts::PI / 2.0);
            let (sn, cs) = ang.sin_cos();
            let mut copy = base_layer;
            copy.pos = [main_pos[0] + num5 * cs, main_pos[1] + num5 * sn];
            copy.color = [c, c, c, 0.0];
            out.push(copy);
        }
    }
    if s.wings == 23 {
        // `:1010-1017`: the `Flames[8]` sheet over the base band, tinted
        // `200·stealth²·(1−shadow)` on all four channels (`apply_shadow`
        // supplies the `(1−shadow)`).
        if let Some(fl) = a.flame_8 {
            let f_band = (fl.h as i32 / 4) as f32;
            let f_uv = flip_uv_v(flip_uv(wing_uv(&fl, 4, frame), dir < 0.0), grav < 0.0);
            let f_origin = wing_origin(&fl, 4);
            let dim = 200.0 / 255.0 * stealth2;
            out.push(LayerSprite {
                part: PlayerPart::Wings,
                pos: [anchor[0] - f_origin[0], anchor[1] - f_origin[1]],
                size: [fl.w, f_band],
                uv: f_uv,
                color: [dim, dim, dim, dim],
                rotation: 0.0,
                dye: 0,
            });
        }
    }
    if s.wings == 28 {
        // `:719-722`: `TextureAssets.Extra[38]` over the same cropped
        // rectangle/frame, tinted `Lerp(colorArmorBody, White, 0.5)`.
        if let Some(ex) = a.extra_38 {
            let e_band = (ex.h as i32 / 4) as f32;
            let mut e_uv = wing_uv(&ex, 4, frame);
            let du = e_uv[2] - e_uv[0];
            let dv = e_uv[3] - e_uv[1];
            e_uv[2] = e_uv[0] + du * ((ex.w - 2.0) / ex.w);
            e_uv[3] = e_uv[1] + dv * ((e_band - 2.0) / e_band);
            let e_size = [ex.w - 2.0, e_band - 2.0];
            let e_origin = [e_size[0] / 2.0, e_size[1] / 2.0];
            // `Lerp(colorArmorBody, White, 0.5)` (`color_armor_body` carries the
            // A07-0085 body 177/190 override and the A07-0088 knife scaling).
            let bc = body_color(s);
            out.push(LayerSprite {
                part: PlayerPart::Wings,
                pos: [anchor[0] - e_origin[0], anchor[1] - e_origin[1]],
                size: e_size,
                uv: flip_uv_v(flip_uv(e_uv, dir < 0.0), grav < 0.0),
                color: [
                    (bc[0] + 1.0) * 0.5,
                    (bc[1] + 1.0) * 0.5,
                    (bc[2] + 1.0) * 0.5,
                    1.0,
                ],
                rotation: 0.0,
                dye: 0,
            });
        }
    }
    if s.wings == 29 {
        // `:1064-1068`: a second base band at scale 1.06, tinted
        // `(255,255,255,0) * stealth²·(1−shadow) * 0.5` — alpha stays 0.
        // `stealth` is already squared in the 9|29 arm above (`:964-968`),
        // and `(1−shadow)` is supplied by the whole-set `apply_shadow`.
        let mut dup = base_layer;
        dup.size = [size[0] * 1.06, size[1] * 1.06];
        dup.pos = [anchor[0] - dup.size[0] / 2.0, anchor[1] - dup.size[1] / 2.0];
        dup.color = [0.5 * stealth2, 0.5 * stealth2, 0.5 * stealth2, 0.0];
        out.push(dup);
    }
    if s.wings == 31 {
        // `:1083-1098`: four orbit copies (×0.5) at
        // `(cos(2π·misc/60)·0.5 + 0.5, 0).RotatedBy(n·π/2)` plus one central
        // copy (×1.0), tinted `Lerp(HotPink, Crimson,
        // cos(2π·misc/100)·0.4 + 0.5)` with A = 0 and scaled by `stealth`
        // (`apply_shadow` supplies `(1−shadow)`).
        let misc = s.misc_counter as f32;
        let t = (tau * misc / 100.0).cos() * 0.4 + 0.5;
        let hot = [1.0, 105.0 / 255.0, 180.0 / 255.0];
        let crimson = [220.0 / 255.0, 20.0 / 255.0, 60.0 / 255.0];
        let rgb = [
            hot[0] + (crimson[0] - hot[0]) * t,
            hot[1] + (crimson[1] - hot[1]) * t,
            hot[2] + (crimson[2] - hot[2]) * t,
        ];
        let orbit = (tau * misc / 60.0).cos() * 0.5 + 0.5;
        for n in 0..4 {
            let ang = n as f32 * (std::f32::consts::PI / 2.0);
            let (sn, cs) = ang.sin_cos();
            let mut copy = base_layer;
            copy.pos = [main_pos[0] + orbit * cs, main_pos[1] + orbit * sn];
            copy.color = [
                rgb[0] * ds * 0.5,
                rgb[1] * ds * 0.5,
                rgb[2] * ds * 0.5,
                0.0,
            ];
            out.push(copy);
        }
        let mut center = base_layer;
        center.color = [
            rgb[0] * ds,
            rgb[1] * ds,
            rgb[2] * ds,
            0.0,
        ];
        out.push(center);
    }
    // The glow-mask overlays (`:983-1067`), same band/geometry. The 43 glow
    // copies are gated on `shadow == 0` (`:997`); 47 reuses the 2-px cropped
    // `rectangle4` (`:805-811`); 36 adds the 1.06 base plus the four orbiting
    // copies (`:1070-1081`).
    if let Some(glow_id) = wing_glow_id(s.wings) {
        if let Some(glow) = a
            .wing_glow
            .iter()
            .find(|(id, _)| *id == glow_id)
            .and_then(|(_, t)| *t)
        {
            let glow_rows = match s.wings {
                43 => 7,
                47 => 11,
                _ => 4,
            };
            let g_band = (glow.h as i32 / glow_rows) as f32;
            let mut g_uv = wing_uv(&glow, glow_rows, frame);
            let mut g_size = [glow.w, g_band];
            let mut g_origin = wing_origin(&glow, glow_rows);
            if s.wings == 47 {
                // `:805-811`: `rectangle4.Width -= 2; Height -= 2; origin =
                // rectangle4.Size() / 2f` — the glow reuses the base band's
                // 2-px crop and recentred origin.
                let du = g_uv[2] - g_uv[0];
                let dv = g_uv[3] - g_uv[1];
                g_uv[2] = g_uv[0] + du * ((glow.w - 2.0) / glow.w);
                g_uv[3] = g_uv[1] + dv * ((g_band - 2.0) / g_band);
                g_size = [glow.w - 2.0, g_band - 2.0];
                g_origin = [g_size[0] / 2.0, g_size[1] / 2.0];
            }
            let g_uv = flip_uv_v(flip_uv(g_uv, dir < 0.0), grav < 0.0);
            let g_color = wing_glow_color(s);
            if s.wings == 36 {
                // `:1070-1081`: the alpha-0 base copy at scale 1.06, then four
                // copies of `GlowMask[213]` rotated by `m*PI/2` around
                // `(0, 2 - 2*shadow)`, tinted `(127,127,127,127) * stealth`
                // (`apply_shadow` supplies the `(1-shadow)`).
                let scaled = [g_size[0] * 1.06, g_size[1] * 1.06];
                out.push(LayerSprite {
                    part: PlayerPart::Wings,
                    pos: [anchor[0] - scaled[0] / 2.0, anchor[1] - scaled[1] / 2.0],
                    size: scaled,
                    uv: g_uv,
                    color: g_color,
                    rotation: 0.0,
                    dye: 0,
                });
                let spin_y = 2.0 - s.shadow * 2.0;
                let c = 127.0 / 255.0 * ds;
                for m in 0..4i32 {
                    let ang = std::f32::consts::PI / 2.0 * m as f32;
                    let (sn, cs) = ang.sin_cos();
                    out.push(LayerSprite {
                        part: PlayerPart::Wings,
                        pos: [
                            anchor[0] - spin_y * sn - g_origin[0],
                            anchor[1] + spin_y * cs - g_origin[1],
                        ],
                        size: g_size,
                        uv: g_uv,
                        color: [c, c, c, c],
                        rotation: 0.0,
                        dye: 0,
                    });
                }
            } else {
                // 43 draws two jittered copies (`:997-1008`, `shadow == 0`
                // only); the port draws them at the same anchor (RNG jitter
                // omitted, ANALYSIS).
                let copies = if s.wings == 43 {
                    if s.shadow == 0.0 { 2 } else { 0 }
                } else {
                    1
                };
                let mut sz = g_size;
                let mut pos = [anchor[0] - g_origin[0], anchor[1] - g_origin[1]];
                if s.wings == 32 {
                    // `:1101`: `GlowMask[183]` at scale 1.06 (origin W/2, H/8).
                    sz = [g_size[0] * 1.06, g_size[1] * 1.06];
                    pos = [anchor[0] - sz[0] / 2.0, anchor[1] - sz[1] / 2.0];
                }
                for _ in 0..copies {
                    out.push(LayerSprite {
                        part: PlayerPart::Wings,
                        pos,
                        size: sz,
                        uv: g_uv,
                        color: g_color,
                        rotation: 0.0,
                        dye: 0,
                    });
                }
            }
        }
    }
    out
}

/// `colorArmorBody` in the state's no-GlobalBrightness form.
fn body_color(s: &PlayerCompositeState) -> [f32; 4] {
    color_armor_body(s)
}

/// A07-0085 / `PlayerDrawSet.cs:582-593`: `colorArmorHead` — heads 171/189
/// override the light sample with `GetImmuneAlphaPure((250,250,250,255),
/// shadow)` (`b = (byte)(62.5 * (1 + 3)) = 250`). Shadow rides `apply_shadow`.
fn color_armor_head(s: &PlayerCompositeState) -> [f32; 4] {
    let c = match s.head_armor {
        171 | 189 => [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0],
        _ => tint(s.light_head, ARMOR_WHITE),
    };
    armor_stealth_color(s, c)
}

/// A07-0085 / `PlayerDrawSet.cs:689-731`: `colorArmorBody` — bodies 177/190
/// override the light sample with `GetImmuneAlphaPure((250,250,250,255),
/// shadow)` (`b = (byte)(62.5 * (1 + 3)) = 250`).
fn color_armor_body(s: &PlayerCompositeState) -> [f32; 4] {
    let c = match s.body_armor {
        177 | 190 => [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0],
        _ => tint(s.light, ARMOR_WHITE),
    };
    armor_stealth_color(s, c)
}

/// A07-0088 / A07-0089 / `PlayerDrawSet.cs:1563-1624`: holding the Psycho
/// Knife (3106) or active shroomite stealth rewrites `colorArmorHead`/`Body`/
/// `Legs` per channel in byte space: R/G/A *= num (`max(stealth, 0.03)`,
/// clamped to >= 0, then shadow-clamped) and B *= numB =
/// `(1 + 10 * raw) / 11`.
///
/// A07-0090 / `PlayerDrawSet.cs:1647-1666`: vortex stealth multiplies each
/// armor colour by `Lerp(One, (0, 0.12, 0.16, 0), 1 - num29)` via
/// `MultiplyRGBA` (`num29 = max(stealth, 0.03)`, shadow-clamped).
///
/// The branches are else-if in the C#: 3106 beats shroomite beats vortex.
fn armor_stealth_color(s: &PlayerCompositeState, color: [f32; 4]) -> [f32; 4] {
    if !(s.item_type == 3106 || s.shroomite_stealth || s.set_vortex) {
        return color;
    }
    let to_bytes = |c: [f32; 4]| -> [u8; 4] {
        [
            (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    };
    let from_bytes = |b: [u8; 4]| -> [f32; 4] {
        [
            b[0] as f32 / 255.0,
            b[1] as f32 / 255.0,
            b[2] as f32 / 255.0,
            b[3] as f32 / 255.0,
        ]
    };
    if s.item_type == 3106 || s.shroomite_stealth {
        let raw = if (s.stealth as f64) < 0.03 {
            0.03
        } else {
            s.stealth
        };
        let num_b = (1.0 + raw * 10.0) / 11.0;
        let mut num = raw;
        if num < 0.0 {
            num = 0.0;
        }
        if !(num < 1.0 - s.shadow) && s.shadow > 0.0 {
            num = s.shadow * 0.5;
        }
        let b = to_bytes(color);
        return from_bytes([
            (b[0] as f32 * num) as i32 as u8,
            (b[1] as f32 * num) as i32 as u8,
            (b[2] as f32 * num_b) as i32 as u8,
            (b[3] as f32 * num) as i32 as u8,
        ]);
    }
    let mut num29 = if (s.stealth as f64) < 0.03 {
        0.03
    } else {
        s.stealth
    };
    if num29 < 0.0 {
        num29 = 0.0;
    }
    if !(num29 < 1.0 - s.shadow) && s.shadow > 0.0 {
        num29 = s.shadow * 0.5;
    }
    let t = 1.0 - num29;
    // `new Color(Vector4.Lerp(Vector4.One, (0, 0.12, 0.16, 0), 1 - num29))`.
    let second = [
        (num29 * 255.0) as i32 as u8,
        ((1.0 - 0.88 * t) * 255.0) as i32 as u8,
        ((1.0 - 0.84 * t) * 255.0) as i32 as u8,
        (num29 * 255.0) as i32 as u8,
    ];
    from_bytes(crate::render::special_tiles::xna_multiply_rgba(
        to_bytes(color),
        second,
    ))
}

/// A07-0084 / `PlayerDrawSet.cs:1562-1688`: the squared stealth multiplier
/// of the `Color.Multiply(color, num²)` families (glow colours, floating
/// tube, display-doll skin, body colours). `num` is `num25`/`num27`/`num29`:
/// `max(stealth, 0.03)` then the shadow clamp `!(n < 1 - shadow) && shadow > 0
/// -> n = shadow * 0.5`. No stealth branch = 1.0.
fn stealth_color_scale(s: &PlayerCompositeState) -> f32 {
    if !(s.item_type == 3106 || s.shroomite_stealth || s.set_vortex) {
        return 1.0;
    }
    let mut n = if (s.stealth as f64) < 0.03 {
        0.03
    } else {
        s.stealth
    };
    if n < 0.0 {
        n = 0.0;
    }
    if !(n < 1.0 - s.shadow) && s.shadow > 0.0 {
        n = s.shadow * 0.5;
    }
    n * n
}

/// `Color.Multiply(color, scale)` in XNA byte space (`A07-0084`/`A07-0086`):
/// when no stealth branch is active the colour is returned untouched. The
/// float -> byte step rounds so a port colour stored as `k / 255.0` recovers
/// the exact byte `k` before the truncating XNA multiply.
fn stealth_color_mul(s: &PlayerCompositeState, color: [f32; 4]) -> [f32; 4] {
    let scale = stealth_color_scale(s);
    if scale == 1.0 {
        return color;
    }
    let b = [
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    let out = crate::render::special_tiles::xna_scale_color(b, scale);
    [
        out[0] as f32 / 255.0,
        out[1] as f32 / 255.0,
        out[2] as f32 / 255.0,
        out[3] as f32 / 255.0,
    ]
}

/// A07-0086 / `PlayerDrawSet.cs:1583-1593`: the ten body colours
/// (`colorEyeWhites`..`colorLegs`) are `Color.Multiply(color, num²)`; this is
/// `tint(light, part)` followed by that multiply (including alpha).
fn body_tint(s: &PlayerCompositeState, c: [f32; 3], part: [f32; 3]) -> [f32; 4] {
    stealth_color_mul(s, tint(c, part))
}

/// `GetLunaGlowColor`'s `miscCounter` remap (`PlayerDrawLayers.cs:189-191`):
/// `Remap(WrappedLerp(0, 1, (miscCounter % 100) / 100), 0, 1, 0.85, 1)`.
fn luna_glow_scale(s: &PlayerCompositeState) -> f32 {
    let t = (s.misc_counter % 100) as f32 / 100.0;
    // `Utils.WrappedLerp(0, 1, t)` (`Utils.cs:305-313`).
    let mut num = t * 2.0;
    if num > 1.0 {
        num = 2.0 - num;
    }
    0.85 + 0.15 * num
}

/// The glow overlay's tint per style (`PlayerDrawLayers.cs:985/1002/1008/1035/
/// 1064/970/782`). 32/36 multiply a zero-alpha colour; 38 is `ArkhalisColor`
/// (`underShirtColor` with `A = 180`, `PlayerDrawSet.cs:519-520`) — its
/// alpha-0 `shadowPos` trail is omitted (invisible under the normal shader,
/// recorded in `docs/ANALYSIS.md`). The explicit `(1−shadow)` factor of each
/// arm rides the whole-set `apply_shadow` pass (like `GetImmuneAlphaPure`),
/// except 43 which is drawn only at shadow 0.
fn wing_glow_color(s: &PlayerCompositeState) -> [f32; 4] {
    // A07-0054: derived `drawinfo.stealth`.
    let ds = draw_stealth(s);
    let stealth2 = ds * ds;
    match s.wings {
        // `:1020/1038`: `(255,255,255,127) * stealth * (1−shadow)`.
        27 | 30 => [
            ds,
            ds,
            ds,
            127.0 / 255.0 * ds,
        ],
        // `:1072/1101`: zero-alpha colour scaled by `stealth`.
        32 | 36 => [ds, ds, ds, 0.0],
        // `:1044`: `ArkhalisColor * stealth * (1−shadow)`.
        38 => {
            let u = s.under_shirt_color;
            [
                u[0] * ds,
                u[1] * ds,
                u[2] * ds,
                180.0 / 255.0 * ds,
            ]
        }
        // `:999-1005`: `Color.Multiply(new Color(230,230,230,60), scale2)`
        // with `scale2 = stealth²` under `shadow == 0` (caller-gated).
        43 => [
            230.0 / 255.0 * stealth2,
            230.0 / 255.0 * stealth2,
            230.0 / 255.0 * stealth2,
            60.0 / 255.0 * stealth2,
        ],
        // `:792-799`: `GetChickenBonesGlowColor(wings: true)` is white with
        // `(1−shadow)` via `GetImmuneAlphaPure`; `A = 180` only when the
        // squared/scaled stealth equals 1 (`s == 1 && shadow == 0`); then the
        // whole colour is multiplied by `stealth²·(1−shadow)`. `apply_shadow`
        // supplies the `GetImmuneAlphaPure` `(1−shadow)`.
        47 => {
            let f = stealth2 * (1.0 - s.shadow.clamp(0.0, 1.0));
            let a = if ds == 1.0 && s.shadow == 0.0 {
                180.0 / 255.0
            } else {
                0.0
            };
            [f, f, f, a]
        }
        _ => [1.0, 1.0, 1.0, 1.0],
    }
}

/// The `GlowMask` id a wing style overlays (`PlayerDrawLayers.cs:983-1067`).
fn wing_glow_id(wings: i32) -> Option<u16> {
    match wings {
        27 => Some(92),
        30 => Some(181),
        32 => Some(183),
        36 => Some(213),
        38 => Some(251),
        43 => Some(272),
        47 => Some(366),
        _ => None,
    }
}

fn tint(c: [f32; 3], part: [f32; 3]) -> [f32; 4] {
    [c[0] * part[0], c[1] * part[1], c[2] * part[2], 1.0]
}

/// `PlayerDrawSet.torsoOffset` (`PlayerDrawSet.cs:343-347`): the seated drop
/// the `TorsoPlus/Minus` pair applies to `Position` AND `ItemLocation`
/// (`PlayerDrawLayers.cs:18-28`). Everything between `LegacyPlayerRenderer`
/// `:205-246` rides it: the arm stacks, the shield, the held item and the
/// mount front.
pub(crate) fn seat_drop(s: &PlayerCompositeState) -> f32 {
    if s.sitting {
        s.seat_y_offset as f32
    } else {
        0.0
    }
}

/// The sprite box: every player part is the 40x56 sheet frame anchored at
/// `(x - 10, y - 10)` so it straddles the 20x42 hitbox like the original.
/// One body part, skipped when its sheet is missing (`Main.spriteBatch.Draw`
/// ignores null textures — DW-2.5's dirty case).
/// The sprite top-left for one part: the 40x56 box at `origin + shift`, or —
/// when a composite pivot offset and rotation are given — rotated around
/// `center + offset` (XNA rotates around the draw origin; at rotation 0 this
/// collapses to the plain top-left).
fn part_pos(
    s: &PlayerCompositeState,
    shift: f32,
    pivot_offset: [f32; 2],
    rotation: f32,
) -> [f32; 2] {
    // `LegacyPlayerRenderer` receives the player at
    // `position + (0, gfxOffY)` (`LegacyPlayerRenderer.cs:457,468`).
    // `PlayerDrawSet.cs:1718-1735`: under `gravDir != 1` the body/leg/head
    // position each drops +6 px.
    let grav_y = if s.grav_dir < 0.0 && !s.dead { 6.0 } else { 0.0 };
    let base_pos = [s.origin[0], s.origin[1] + s.gfx_off_y + shift + grav_y];
    let origin_c = [20.0 + pivot_offset[0], 28.0 + pivot_offset[1]];
    let pivot_pos = [base_pos[0] + origin_c[0], base_pos[1] + origin_c[1]];
    let (sin, cos) = rotation.sin_cos();
    [
        pivot_pos[0] - (origin_c[0] * cos - origin_c[1] * sin),
        pivot_pos[1] - (origin_c[0] * sin + origin_c[1] * cos),
    ]
}

fn push_part(
    out: &mut Vec<LayerSprite>,
    part: PlayerPart,
    tex: Option<BgTex>,
    uv: impl Fn(&BgTex) -> [f32; 4],
    pos: [f32; 2],
    rotation: f32,
    color: [f32; 4],
) {
    push_part_h(out, part, tex, uv, pos, rotation, color, 56.0);
}

/// `Player.GetFaceDrawOffset` (`Player.cs:4563-4652`): the face accessory's
/// per-slot pixel nudge (the head-dependent arms included). `Directions` is
/// `(direction, gravDir=1)`.
fn face_draw_offset(face: i16, head: i16, dir: f32, grav_dir: f32) -> [f32; 2] {
    let dir = if dir < 0.0 { -1.0 } else { 1.0 };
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
            } else if matches!(
                head,
                119 | 129 | 132 | 135 | 172 | 214 | 240
            ) {
                off[0] += 2.0;
                off[1] -= 2.0;
            } else if head == 275 {
                off[1] += 2.0;
            }
        }
        _ => {}
    }
    [off[0] * dir, off[1] * grav_dir]
}

/// The face accessory's draw position: the head anchor plus
/// [`face_draw_offset`].
fn face_pos(s: &PlayerCompositeState, shift: f32) -> [f32; 2] {
    let base = part_pos(s, shift, HEAD_PIVOT, s.head_rotation);
    let off = face_draw_offset(s.face, s.head_armor, s.facing, s.grav_dir);
    [base[0] + off[0], base[1] + off[1]]
}

/// `ArmorIDs.Head.Sets.UseAltFaceHeadDraw` (`ID/ArmorIDs.cs:28`): the helmets
/// whose face-head accessory draws from the ALT (`AltFaceHead`) slot.
const USE_ALT_FACE_HEAD_DRAW: [i16; 156] = [
    3, 4, 6, 7, 8, 9, 12, 17, 22, 27, 28, 30, 31, 32, 35, 36, 37, 38, 39, 40, 42, 43, 45, 46, 47,
    48, 49, 50, 57, 58, 61, 66, 69, 70, 72, 73, 74, 75, 76, 77, 78, 79, 80, 82, 83, 84, 85, 86, 87,
    88, 89, 90, 91, 93, 98, 101, 102, 103, 104, 105, 107, 108, 109, 110, 111, 112, 115, 118, 120,
    122, 123, 124, 127, 128, 129, 131, 132, 134, 135, 136, 137, 141, 142, 146, 147, 148, 149, 150,
    151, 152, 153, 154, 155, 156, 157, 160, 162, 164, 165, 168, 169, 170, 171, 172, 173, 174, 175,
    176, 177, 178, 179, 180, 185, 186, 187, 188, 189, 192, 193, 194, 196, 200, 201, 202, 204, 205,
    207, 208, 209, 210, 211, 213, 214, 230, 236, 237, 239, 240, 241, 251, 254, 255, 256, 257, 258,
    260, 261, 266, 268, 269, 270, 271, 283, 287, 291, 292,
];

/// `Player.cs:36322-36328`: a `UseAltFaceHeadDraw` helmet remaps the face-head
/// slot through `ArmorIDs.Face.Sets.AltFaceHead`
/// (`CreateIntSet(-1, 12,17, 10,15, 13,18, 11,16)`, `ArmorIDs.cs:2192`).
pub(crate) fn alt_face_head(head: i16, face_head: i16) -> i16 {
    if head > 0 && face_head > 0 && USE_ALT_FACE_HEAD_DRAW.contains(&head) {
        match face_head {
            12 => 17,
            10 => 15,
            13 => 18,
            11 => 16,
            other => other,
        }
    } else {
        face_head
    }
}

/// `Player.GetFaceHeadOffsetFromHelmet` (`Player.cs:4877-4894`): a face-head
/// accessory (slots 10..13 and their AltFaceHead twins 15..18) shifts under
/// helmet 20/221 by `(0, -2)` and under helmet 196 by `(2, 0)`, both times
/// `Directions = (direction, gravDir)`.
pub(crate) fn face_head_offset_from_helmet(
    face_head: i16,
    head_armor: i16,
    facing: f32,
    grav_dir: f32,
) -> [f32; 2] {
    if !matches!(face_head, 10 | 11 | 12 | 13 | 15 | 16 | 17 | 18) {
        return [0.0, 0.0];
    }
    let dir = if facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if grav_dir < 0.0 { -1.0 } else { 1.0 };
    match head_armor {
        20 | 221 => [0.0, -2.0 * grav],
        196 => [2.0 * dir, 0.0],
        _ => [0.0, 0.0],
    }
}

/// `ArmorIDs.Face.Sets.DrawInFaceUnderHairLayer`
/// (`CreateBoolSet(false, 5)`, `ArmorIDs.cs:2184`): the Blindfold draws inside
/// `DrawPlayer_21_Head_TheFace` (`PlayerDrawLayers.cs:2574-2641`) instead of
/// the late `22_FaceAcc` (`:2809`).
pub(crate) fn face_draws_under_hair(face: i16) -> bool {
    face == 5
}

/// `Player.GetHairDrawOffset` (`Player.cs:4538-4550`): hair 163 (without the
/// hat-hair arm) sits 2 px up (`(0,-2) * Directions`, so Y flips under
/// gravDir = −1), 164 2 px towards the facing.
pub(crate) fn hair_draw_offset(
    hair: i32,
    hat_hair: bool,
    facing: f32,
    grav_dir: f32,
) -> [f32; 2] {
    let dir = if facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if grav_dir < 0.0 { -1.0 } else { 1.0 };
    if !hat_hair && hair == 163 {
        return [0.0, -2.0 * grav];
    }
    if hair == 164 {
        return [-2.0 * dir, 0.0];
    }
    [0.0, 0.0]
}

/// `Player.GetHelmetDrawOffset(minimap: true)` (`Player.cs:4643-4684`) minus
/// the mount addon: the per-head helmet nudge (`Directions` = `(direction,
/// gravDir)`; gravDir is 1 here — the preview caller adds the face-head
/// addon itself via `entities.rs`'s `map_helmet_face_head_addon`).
pub(crate) fn helmet_draw_offset(head: i16, hair: i32, facing: f32) -> [f32; 2] {
    helmet_draw_offset_full(head, hair, -1, -1, facing, 1.0)
}

/// `Player.GetHelmetDrawOffset` (`Player.cs:4643-4684`): the head 270/268/
/// 222/272/275 nudge plus `GetHelmetOffsetAddonFromFaceHead` (`:4686-4731`)
/// and `GetHelmetOffsetAddonFromMount` (`:4733-4820`, mount 54 only). Every
/// component is multiplied by `Directions = (direction, gravDir)`.
pub(crate) fn helmet_draw_offset_full(
    head: i16,
    hair: i32,
    face_head: i16,
    mount_id: i32,
    facing: f32,
    grav_dir: f32,
) -> [f32; 2] {
    let dir = if facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if grav_dir < 0.0 { -1.0 } else { 1.0 };
    let mut off = match head {
        270 => {
            let mut o = [-10.0 * dir, 0.0];
            if dir < 0.0 {
                o[0] -= 2.0;
            }
            o
        }
        268 => [0.0, -6.0 * grav],
        222 => {
            let y = if matches!(hair, 15 | 76 | 108) { 4.0 } else { 0.0 };
            [0.0, y * grav]
        }
        272 => {
            if matches!(hair, 15 | 76 | 108) {
                [0.0, 4.0 * grav]
            } else {
                [0.0, 0.0]
            }
        }
        275 => [0.0, -4.0 * grav],
        _ => [0.0, 0.0],
    };
    // `:4686-4731`: the face-head addon (slots 10..13 and their AltFaceHead
    // twins 15..18).
    if matches!(face_head, 10 | 11 | 12 | 13 | 15 | 16 | 17 | 18) {
        let add = match head {
            16 | 21 | 24 | 65 | 67 | 94 | 95 | 96 | 159 | 222 | 231 | 250 => [2.0 * dir, 0.0],
            59 | 64 | 106 | 138 | 181 | 220 => [0.0, -2.0 * grav],
            26 | 51 | 60 | 81 | 289 => [2.0 * dir, -2.0 * grav],
            97 => [-2.0 * dir, 0.0],
            117 => [-4.0 * dir, 0.0],
            _ => [0.0, 0.0],
        };
        off[0] += add[0];
        off[1] += add[1];
    }
    // `:4733-4820`: the mount addon (mount 54 only).
    let add = helmet_offset_addon_from_mount(head, mount_id, facing, grav_dir);
    off[0] += add[0];
    off[1] += add[1];
    off
}

/// `Player.GetHelmetOffsetAddonFromMount` (`Player.cs:4733-4820`): the mount
/// 54 per-head addon multiplied by `Directions = (direction, gravDir)`.
pub(crate) fn helmet_offset_addon_from_mount(
    head: i16,
    mount_id: i32,
    facing: f32,
    grav_dir: f32,
) -> [f32; 2] {
    if mount_id != 54 {
        return [0.0, 0.0];
    }
    let dir = if facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if grav_dir < 0.0 { -1.0 } else { 1.0 };
    match head {
        13 | 15 | 16 | 59 | 60 | 63 | 64 | 81 | 126 | 231 | 279 => [0.0, -2.0 * grav],
        2 | 5 | 10 | 12 | 25 | 84 | 85 | 116 | 117 | 138 | 141 | 143 | 160 | 178 | 183 | 191
        | 194 | 197 | 217 | 218 | 233 | 245 | 265 | 274 | 277 => [-2.0 * dir, 0.0],
        163 | 228 | 229 | 235 => [-2.0 * dir, 2.0 * grav],
        222 | 242 | 243 | 244 => [0.0, 2.0 * grav],
        73 | 91 | 227 | 280 => [-2.0 * dir, -2.0 * grav],
        195 => [-4.0 * dir, -2.0 * grav],
        241 => [-4.0 * dir, -14.0 * grav],
        272 => [-4.0 * dir, 4.0 * grav],
        203 => [0.0, -4.0 * grav],
        267 => [-2.0 * dir, -4.0 * grav],
        _ => [0.0, 0.0],
    }
}

/// [`push_part`] for the two layers the C# crops: the hair (`Height -= 2`) and
/// the helmet (`Height -= 4`). The quad takes the cropped height so the art
/// keeps its 1:1 pixel scale.
#[allow(clippy::too_many_arguments)]
fn push_part_h(
    out: &mut Vec<LayerSprite>,
    part: PlayerPart,
    tex: Option<BgTex>,
    uv: impl Fn(&BgTex) -> [f32; 4],
    pos: [f32; 2],
    rotation: f32,
    color: [f32; 4],
    height: f32,
) {
    if let Some(tex) = tex {
        out.push(LayerSprite {
            part,
            pos,
            size: [40.0, height],
            uv: uv(&tex),
            color,
            rotation,
            dye: 0,
        });
    }
}

/// [`push_part_h`] with an explicit sprite size (the head function's 42-px
/// 270 frame and the rabbit-order frame strips).
#[allow(clippy::too_many_arguments)]
fn push_head_sprite(
    out: &mut Vec<LayerSprite>,
    part: PlayerPart,
    tex: Option<BgTex>,
    uv: impl Fn(&BgTex) -> [f32; 4],
    pos: [f32; 2],
    rotation: f32,
    color: [f32; 4],
    size: [f32; 2],
) {
    if let Some(tex) = tex {
        out.push(LayerSprite {
            part,
            pos,
            size,
            uv: uv(&tex),
            color,
            rotation,
            dye: 0,
        });
    }
}

/// A 40x56 player frame row cropped like the C# `bodyFrame` copies: `dy_px`
/// shifts the source rect's top edge (negative = up, `bodyFrame.Y -= 2`) and
/// `h_px` is the kept height (`Height -= 8` -> 48, `-= 4` -> 52, full 56).
fn head_frame_uv(tex: &BgTex, row: u32, dy_px: f32, h_px: f32) -> [f32; 4] {
    let full = player_frame_uv(tex, row);
    let dv = (full[3] - full[1]) / 56.0;
    let v0 = full[1] + dv * dy_px;
    [full[0], v0, full[2], v0 + dv * h_px]
}

/// `Main.mouseTextColor` pulse: `n = (mouseTextColor / 255)^2`
/// (`PlayerDrawSet.cs:557-559`, `:617-619`, `:675-677`).
fn mouse_text_pulse(s: &PlayerCompositeState) -> f32 {
    let m = s.mouse_text_color as f32 / 255.0;
    m * m
}

/// `DrawPlayer_Head_GetTVScreen` (`PlayerDrawLayers.cs:2516-2539`): the full
/// priority chain for the head-271 TV frame: 4 = danger (`NPC.AnyDanger()`),
/// 1 = low life, 0 = off (evil/graveyard zone), 2 = wet, 5 = town/party/
/// lantern, 3 = default.
pub(crate) fn head_tv_screen(
    danger: bool,
    low_life: bool,
    evil_zone: bool,
    wet: bool,
    town_screen: bool,
) -> i32 {
    if danger {
        4
    } else if low_life {
        1
    } else if evil_zone {
        0
    } else if wet {
        2
    } else if town_screen {
        5
    } else {
        3
    }
}

/// `DrawPlayer_Head_GetTVScreen` (`PlayerDrawLayers.cs:2516-2539`) for the
/// head-271 TV frame: 0 = off (corrupt/crimson/graveyard), 1 = low life,
/// 2 = wet, 3 = default, 4 = danger, 5 = town/party/lantern. The zone flags
/// ride `Player.zones` (the `SceneMetrics` copy); `NPC.AnyDanger()` and the
/// town/party/lantern flags are world state the draw call does not get yet
/// (the same stand-in as the map-head icon) — [`head_tv_screen`] carries the
/// complete chain for the caller that can supply them.
pub(crate) fn head_tv_screen_for(player: &crate::player::Player) -> i32 {
    let evil_zone = player.zones.corrupt || player.zones.crimson || player.zone_graveyard;
    head_tv_screen(
        false,
        player.hp <= player.stat_life_max2 / 4,
        evil_zone,
        player.wet,
        false,
    )
}

/// `PlayerDrawSet.cs:521-640`: `(headGlowMask, headGlowColor)` for the head
/// slot. `-1` = no glow overlay. A07-0082/A07-0083: the mouse-text pulse
/// (268/282), the Chicken-Bones glow (284 → 365) and the Luna glow (292 → 378).
fn head_glow_info(s: &PlayerCompositeState) -> (i32, [f32; 4]) {
    let g = |v: f32, a: f32| [v, v, v, a];
    let n = mouse_text_pulse(s);
    let (id, c) = match s.head_armor {
        169 => (15, g(250.0 / 255.0, 0.0)),
        216 => (256, g(127.0 / 255.0, 0.0)),
        210 => (242, g(127.0 / 255.0, 0.0)),
        214 => (245, [s.under_shirt_color[0], s.under_shirt_color[1], s.under_shirt_color[2], 180.0 / 255.0]),
        240 => (273, g(230.0 / 255.0, 60.0 / 255.0)),
        267 => (301, g(230.0 / 255.0, 60.0 / 255.0)),
        // `:557-559`: `new Color(255, 255, 255) * n` — the alpha pulses too.
        268 => (302, g(n, n)),
        269 => (304, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 1.0]),
        270 => (305, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0]),
        // `:571-575`: head 271's TV screen (`Color.White`; the frame arm is in
        // the head layer).
        271 => (309, g(1.0, 1.0)),
        170 => (16, g(250.0 / 255.0, 0.0)),
        189 => (184, g(250.0 / 255.0, 0.0)),
        175 => (41, g(1.0, 0.0)),
        193 => (209, g(1.0, 127.0 / 255.0)),
        109 => (208, g(1.0, 0.0)),
        178 => (96, g(1.0, 0.0)),
        // `:617-619`: `new Color(255, 255, 255, 0) * n`.
        282 => (357, g(n, 0.0)),
        // `:621-625`: `GetChickenBonesGlowColor(scaleByShadow: false)`.
        284 => (365, chicken_bones_glow(s)),
        // `:636-640`: `GetLunaGlowColor(scaleByShadow: false)`.
        292 => {
            let v = luna_glow_scale(s);
            (378, [v, v, v, 100.0 / 255.0 * v])
        }
        285 => (367, g(1.0, 0.0)),
        291 => (375, g(1.0, 1.0)),
        _ => (-1, [0.0, 0.0, 0.0, 0.0]),
    };
    // A07-0084: headGlowColor = Color.Multiply(headGlowColor, num²)
    // (`PlayerDrawSet.cs:1596`).
    (id, stealth_color_mul(s, c))
}

/// `PlayerSleepingHelper.SetOffsetbyBed` (`PlayerSleepingHelper.cs:226-279`),
/// verbatim: the per-bed-style visual offset of the bed base, keyed by
/// `frameY / 36`; unlisted styles take the default.
pub(crate) fn bed_visual_offset(bed_style: u32) -> [f32; 2] {
    match bed_style {
        8 => [-11.0, 1.0],
        10 => [-9.0, -1.0],
        11 => [-11.0, 1.0],
        13 => [-11.0, -3.0],
        15 | 16 | 17 => [-7.0, -3.0],
        18 => [-9.0, -3.0],
        19 => [-3.0, -1.0],
        20 => [-9.0, -5.0],
        21 => [-9.0, 5.0],
        22 => [-7.0, 1.0],
        23 => [-5.0, -1.0],
        24 | 25 => [-7.0, 1.0],
        27 => [-9.0, 3.0],
        28 => [-9.0, 5.0],
        29 => [-11.0, -1.0],
        30 => [-9.0, 3.0],
        31 => [-7.0, 5.0],
        32 => [-7.0, -1.0],
        34 | 35 | 36 | 37 => [-13.0, 1.0],
        38 => [-11.0, -3.0],
        _ => [-9.0, 1.0],
    }
}

/// `DrawSittingLegs`' slice geometry (`DataStructures/PlayerDrawLayers.cs:1585-1756`) for one
/// leg texture: the per-`legIndex` parameter table (`:1557-1670`) plus the
/// `num3+1` strip loop (`:1672-1706`). Returns
/// `(x_offset, y_offset, cell_y, cell_h, source_row)` per strip in draw order
/// (bottom block first, knee slices over it). All X offsets are pre-facing.
pub(crate) fn sitting_leg_strips(
    seat_y_offset: f32,
    leg_index: i16,
    skin: bool,
    body_armor: i16,
    leg_row: u32,
) -> Vec<(f32, f32, f32, f32, u32)> {
    let (mut num, mut num2, mut num3, mut num4, mut num5) =
        (2.0f32, 42.0f32, 2i32, 2.0f32, 0.0f32);
    let (mut num6, mut num7, mut num8, mut num9) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut row = leg_row;
    let mut flag3 = false;
    let mut y_add = 0.0f32;
    let mut seat_undo = false;
    let mut x_shift = 0.0f32;
    if leg_index == 169 || !skin {
        match leg_index {
            217 => {
                num = 0.0;
                num4 = 0.0;
                num5 = 0.0;
                num3 = 1;
                num2 = 0.0;
                flag3 = true;
            }
            149 | 171 | 172 => {
                num = -6.0;
                num4 = 2.0;
                num5 = 2.0;
                num3 = 4;
                num2 = 6.0;
                y_add += 6.0;
                seat_undo = true;
            }
            169 => {
                if skin {
                    num = -6.0;
                    num4 = 2.0;
                    num5 = 2.0;
                    num3 = 4;
                    num2 = 6.0;
                    y_add += 6.0;
                } else {
                    num = 0.0;
                    num4 = 0.0;
                    num5 = 0.0;
                    num3 = 1;
                    num2 = 0.0;
                    seat_undo = true;
                }
            }
            238 | 239 => {
                num = 2.0;
                num4 = 2.0;
                num5 = -2.0;
                num2 = 42.0;
                seat_undo = true;
            }
            214 | 215 | 216 => {
                num = -6.0;
                num4 = 2.0;
                num5 = 2.0;
                num3 = 4;
                num2 = 6.0;
                y_add += 6.0;
            }
            106 | 143 | 226 => {
                num = 0.0;
                num4 = 0.0;
                num2 = 6.0;
                y_add += 4.0;
                row = 5;
            }
            222 => x_shift -= 2.0,
            223 => {
                x_shift -= 2.0;
                seat_undo = true;
            }
            132 => {
                num = -2.0;
                num7 = 2.0;
            }
            193 | 194 => {
                if body_armor == 218 {
                    num = -2.0;
                    num7 = 2.0;
                    y_add += 2.0;
                }
            }
            177 | 178 | 181 | 182 | 200 | 201 | 206 => {
                num = 0.0;
                num4 = 0.0;
                num5 = 0.0;
                num3 = 1;
                num2 = 0.0;
                num8 = 4.0;
                num9 = 6.0;
            }
            _ => {}
        }
    }
    let mut out = Vec::with_capacity(num3 as usize + 1);
    for num10 in (0..=num3).rev() {
        let n = num10 as f32;
        let mut x_off = num + num4 * n + num6 + num8 + x_shift;
        if num10 != 0 {
            x_off += num7;
        }
        let y_off = -2.0 + seat_y_offset + y_add - if seat_undo { seat_y_offset } else { 0.0 }
            + 2.0
            + num2
            + num5
            + num9;
        let (cell_y, cell_h) = if flag3 {
            (0.0, 56.0)
        } else {
            let cy = n * 2.0 + num2;
            let ch = if num10 != num3 {
                2.0
            } else {
                56.0 - num2 - n * 2.0
            };
            (cy, ch)
        };
        out.push((x_off, y_off, cell_y, cell_h, row));
    }
    out
}

/// One leg texture's seated draw (`DrawSittingLegs`' call sites: the leg
/// skin `PlayerDrawLayers.cs:1154-1157`/`:1266-1270`, the leggings
/// `:1427-1455`, the shoes `:1719-1721` and the long coats `:1403`/`:1736`/
/// `:1767`). `offset` is `DrawSittingLegs`' `offset` parameter — the shoe
/// lift `GetShoeDrawOffset` (`Player.cs:4922-4932`, `(0, 2)` for shoe 27-30).
#[allow(clippy::too_many_arguments)]
fn push_sitting_legs(
    out: &mut Vec<LayerSprite>,
    part: PlayerPart,
    tex: Option<BgTex>,
    s: &PlayerCompositeState,
    color: [f32; 4],
    leg_index: i16,
    skin: bool,
    offset: [f32; 2],
    dye: u32,
) {
    let Some(tex) = tex else { return };
    // `DrawSittingLegs` (`PlayerDrawLayers.cs:1587/1592`): `vector += legsOffset`
    // with `legsOffset = drawinfo.legsOffset = drawPlayer.GetLegsDrawOffset()`
    // (`PlayerDrawSet.cs:1821`, `Player.cs:4907-4915`), read from
    // `drawPlayer.legs` (`s.leg_armor`) - NOT the `legIndex` argument, which
    // the long-coat callers pass as the extension id.
    let legs_offset = legs_draw_offset(s.leg_armor, s.facing);
    let base = part_pos(s, 0.0, [0.0, 0.0], 0.0);
    let anchor = [
        base[0] + legs_offset[0] + offset[0],
        base[1] + legs_offset[1] + offset[1],
    ];
    for (x_off, y_off, cell_y, cell_h, row) in
        sitting_leg_strips(s.seat_y_offset as f32, leg_index, skin, s.body_armor, s.leg_frame)
    {
        out.push(LayerSprite {
            part,
            pos: [anchor[0] + x_off * s.facing, anchor[1] + y_off],
            size: [40.0, cell_h],
            uv: player_leg_strip_uv(&tex, row, cell_y, cell_h),
            color,
            rotation: 0.0,
            dye,
        });
    }
}

/// The strip sub-rect of one 40x56 cell row: `[y0, y0 + h)` in cell pixels.
fn player_leg_strip_uv(tex: &BgTex, row: u32, cell_y: f32, cell_h: f32) -> [f32; 4] {
    let full = player_frame_uv(tex, row);
    let dv = full[3] - full[1];
    let v0 = full[1] + dv * (cell_y / 56.0);
    [full[0], v0, full[2], v0 + dv * (cell_h / 56.0)]
}

/// UV of a raw pixel rect inside a sheet (`Rectangle(x, y, w, h)`).
fn sheet_px_uv(tex: &BgTex, x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    let du = (tex.uv[2] - tex.uv[0]) / tex.w.max(1.0);
    let dv = (tex.uv[3] - tex.uv[1]) / tex.h.max(1.0);
    [
        tex.uv[0] + x * du,
        tex.uv[1] + y * dv,
        tex.uv[0] + (x + w) * du,
        tex.uv[1] + (y + h) * dv,
    ]
}

/// `DrawPlayer_TransformDrawData` (`PlayerDrawLayers.cs:4218-4249`): the
/// sleeping pose rotates every sprite's position around the player's
/// `fullRotationOrigin` and adds the rotation to each sprite's own. The
/// `ignorePlayerRotation` opt-outs (`:4240`) skip that transform — the
/// EyebrellaCloud sprites (`:4198`, `:4203`) — while the mount strip
/// (`Mount.cs:6131`) is unreachable asleep (the sleep dismounts).
pub(crate) fn apply_player_rotation(sprites: &mut [LayerSprite], pivot: [f32; 2], rotation: f32) {
    if rotation == 0.0 {
        return;
    }
    let (sin, cos) = rotation.sin_cos();
    for sp in sprites.iter_mut() {
        // `PlayerDrawLayers.cs:4240`: `if (!value.ignorePlayerRotation)`.
        if sp.part == PlayerPart::Eyebrella {
            continue;
        }
        let dx = sp.pos[0] - pivot[0];
        let dy = sp.pos[1] - pivot[1];
        sp.pos = [
            pivot[0] + dx * cos - dy * sin,
            pivot[1] + dx * sin + dy * cos,
        ];
        sp.rotation += rotation;
    }
}

/// `PlayerDrawSet.legsGlowMask`/`legsGlowColor` (`PlayerDrawSet.cs:746-806`):
/// the leg-armor glow overlay's sheet id and base tint (shadow is applied by
/// the whole-set [`apply_shadow`] pass, so it is not baked in here).
fn legs_glow(
    leg_armor: i16,
    under_shirt_color: [f32; 3],
    mouse_text_color: u8,
) -> Option<(u16, [f32; 4])> {
    let arkhalis = [
        under_shirt_color[0],
        under_shirt_color[1],
        under_shirt_color[2],
        180.0 / 255.0,
    ];
    match leg_armor {
        // `:748` (b = 62.5 * (1 + num3), num3 = 3).
        111 => Some((17, [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 0.0])),
        157 => Some((249, arkhalis)),
        158 => Some((250, arkhalis)),
        // `:764`.
        210 => Some((274, [230.0 / 255.0, 230.0 / 255.0, 230.0 / 255.0, 60.0 / 255.0])),
        // `:769-772`: `new Color(255,255,255) * ((mouseTextColor/255)^2)`.
        222 => {
            let m = mouse_text_color as f32 / 255.0;
            let n = m * m;
            Some((303, [n, n, n, n]))
        }
        225 => Some((306, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0])),
        226 => Some((307, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0])),
        // `:786`.
        110 => Some((199, [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 0.0])),
        // `:797`.
        134 => Some((212, [1.0, 1.0, 1.0, 127.0 / 255.0])),
        // `:800-805`: `byte b14 = (byte)(127 * (1 + num5))` with `num5 = 3`
        // (`:518`): `127 * 4 = 508` wraps to the byte `252`.
        130 => Some((187, [252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 0.0])),
        _ => None,
    }
}

/// `PlayerDrawSet.colorArmorLegs` (`PlayerDrawSet.cs:454`): the 0.75-height
/// light sample, overridden by legs 112 (`:790-794`) and 130 (`:800-806`)
/// with `GetImmuneAlphaPure(new Color(b, b, b, 255), shadow)` where
/// `b13 = (byte)(62.5 * (1 + num4)) = 250` and
/// `b14 = (byte)(127 * (1 + num5)) = 252`. The shadow alpha rides the
/// whole-set [`apply_shadow`] pass.
fn color_armor_legs(s: &PlayerCompositeState) -> [f32; 4] {
    let c = match s.leg_armor {
        112 => [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0],
        130 => [252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 1.0],
        _ => tint(s.light_legs, ARMOR_WHITE),
    };
    armor_stealth_color(s, c)
}

/// `GetChickenBonesGlowColor(ref drawinfo, scaleByShadow: true)`
/// (`PlayerDrawLayers.cs:164-180`): white, scaled by the `miscCounter` triangle
/// `Remap(WrappedLerp(0,1,(miscCounter%100)/100), 0, 1, 0.8, 1)`.
fn chicken_bones_glow(s: &PlayerCompositeState) -> [f32; 4] {
    let t = (s.misc_counter % 100) as f32 / 100.0;
    // `Utils.WrappedLerp(0, 1, t)` (`Utils.cs:305-313`): `percent * 2` folded
    // back at 1 (`2 - num` past the half-way point), then `Lerp(0, 1, num)`.
    let mut num = t * 2.0;
    if num > 1.0 {
        num = 2.0 - num;
    }
    let v = 0.8 + 0.2 * num; // `Utils.Remap(num, 0, 1, 0.8, 1)`.
    [v, v, v, 0.0]
}

/// `DrawLongCoat`'s ChickenBonesRobe glow (`PlayerDrawLayers.cs:1825-1837`):
/// `GetChickenBonesGlowColor(scaleByShadow: true)` multiplies `(255,255,255,0)`
/// by the `miscCounter` triangle, then `GetImmuneAlphaPure` (`Player.cs:54903-
/// 54915`) by one `(1 - shadow)`, then `num = stealth² · (1 - shadow)`
/// (`:1833-1834`) by a SECOND one — every step is XNA's byte-truncating
/// `Color.Multiply` (255 → 191 → 35). The whole-set [`apply_shadow`] pass
/// still multiplies every layer by `(1 - shadow)` (as for `GetImmuneAlpha`),
/// so pre-divide by it (the wings-11 convention) and the assembled colour
/// lands on the C# byte colour.
fn chicken_bones_robe_glow(s: &PlayerCompositeState) -> [f32; 4] {
    let keep = 1.0 - s.shadow.clamp(0.0, 1.0);
    if keep <= 0.0 {
        return [0.0; 4];
    }
    // `GetChickenBonesGlowColor` (`:173-174`): `(255,255,255,0) * v`.
    let v = chicken_bones_glow(s)[0];
    let c1 = crate::render::special_tiles::xna_scale_color([255, 255, 255, 0], v);
    // `GetImmuneAlphaPure` (`Player.cs:54903-54915`): `Color.Multiply(c1, keep)`.
    let c2 = crate::render::special_tiles::xna_scale_color(c1, keep);
    // `DrawLongCoat` (`:1833-1835`): `Color.Multiply(c2, stealth² * (1 - shadow))`.
    // A07-0054: derived `drawinfo.stealth`.
    let ds = draw_stealth(s);
    let n = ds * ds * keep;
    let c3 = crate::render::special_tiles::xna_scale_color(c2, n);
    let f = |b: u8| b as f32 / 255.0 / keep;
    [f(c3[0]), f(c3[1]), f(c3[2]), f(c3[3])]
}

/// `PlayerDrawSet.cs:641-745`: the `bodyGlowColor`/`armGlowColor` a composite
/// body sets for its `DrawCompositeArmorPiece` overlays (body 175/237 are
/// body-only; 208/227/238/260/239/190/176/194/179 both). Body 237 pulses with
/// `Main.mouseTextColor` (`(mouse/255)^2`, alpha included). Returns the 0..1
/// tint.
fn composite_glow_color(
    s: &PlayerCompositeState,
    body_index: i16,
    torso: bool,
) -> Option<[f32; 4]> {
    let c = match body_index {
        175 if torso => [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 0.0],
        208 => {
            let u = s.under_shirt_color;
            [u[0], u[1], u[2], 180.0 / 255.0]
        }
        227 => [230.0 / 255.0, 230.0 / 255.0, 230.0 / 255.0, 60.0 / 255.0],
        // `:675-677`: `new Color(255, 255, 255) * n` — the alpha pulses too.
        237 if torso => {
            let n = mouse_text_pulse(s);
            [n, n, n, n]
        }
        238 | 260 => [1.0, 1.0, 1.0, 1.0],
        239 => [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0],
        190 | 176 => [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 0.0],
        194 => [1.0, 1.0, 1.0, 127.0 / 255.0],
        179 => [1.0, 1.0, 1.0, 0.0],
        _ => return None,
    };
    // A07-0084: bodyGlowColor / armGlowColor = Color.Multiply(color, num²)
    // (`PlayerDrawSet.cs:1597-1598`).
    Some(stealth_color_mul(s, c))
}

/// A07-0091 / `PlayerDrawLayers.cs:107-117` (composite armor `FrontShoulder`)
/// and `:3800-3810` (no-armor shoulder): head 269 draws `Extra[214]` (tinted
/// `colorArmorHead`) and `GlowMask[308]` (tinted `headGlowColor`) at the head
/// anchor — helmet offset + mount head nudge — rotated by `headRotation` with
/// the default `playerEffect` flips, both stamped `cHead` (`HelmetGlow`'s dye).
fn push_head_269_shoulder(
    out: &mut Vec<LayerSprite>,
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    grav_flip: bool,
) {
    if s.head_armor != 269 {
        return;
    }
    let face_head = alt_face_head(s.head_armor, s.face_head);
    let helmet_off = helmet_draw_offset_full(
        s.head_armor,
        s.hair_style,
        face_head,
        s.mount.map_or(-1, |m| m.id),
        s.facing,
        s.grav_dir,
    );
    let mount_pos = mount_head_offset(s);
    let mut pos = part_pos(s, seat_drop(s), HEAD_PIVOT, s.head_rotation);
    pos[0] += helmet_off[0] + mount_pos[0];
    pos[1] += helmet_off[1] + mount_pos[1];
    let flip = s.facing < 0.0;
    let uv = |t: &BgTex| flip_uv_v(flip_uv(player_frame_uv(t, s.body_frame), flip), grav_flip);
    let (_, glow_color) = head_glow_info(s);
    push_part_h(
        out,
        PlayerPart::HelmetGlow,
        a.extra_214,
        |t| uv(t),
        pos,
        s.head_rotation,
        color_armor_head(s),
        56.0,
    );
    push_part_h(
        out,
        PlayerPart::HelmetGlow,
        player_glow_tex(a, 308),
        |t| uv(t),
        pos,
        s.head_rotation,
        glow_color,
        56.0,
    );
}

/// `DrawCompositeArmorPiece` (`PlayerDrawLayers.cs:40-162`): the base
/// composite armor piece plus its `armGlowColor`/`bodyGlowColor` clone at
/// `sourceRect.Y += 224` (four rows down; body 227 draws two copies — the
/// layer pass is RNG-free so both share the position) and the body 251/259
/// `GlowMask[364]/[376]` overlays.
#[allow(clippy::too_many_arguments)]
fn push_composite_armor_piece(
    out: &mut Vec<LayerSprite>,
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    part: PlayerPart,
    tex: Option<BgTex>,
    cell: (u32, u32),
    pos: [f32; 2],
    rotation: f32,
    torso: bool,
    front_arm: bool,
    body_index: i16,
    flip: bool,
    grav_flip: bool,
) {
    let Some(tex) = tex else { return };
    let uv = |t: &BgTex, cell_y: u32| {
        flip_uv_v(flip_uv(player_cell_uv(t, cell.0, cell_y), flip), grav_flip)
    };
    push_part(
        out,
        part,
        Some(tex),
        |t| uv(t, cell.1),
        pos,
        rotation,
        color_armor_body(s),
    );
    // C0452: `armGlowColor`/`bodyGlowColor` are cached from `drawPlayer.body`
    // (`PlayerDrawSet.cs:641-745`), not recomputed from the coat id passed as
    // `bodyIndex` (`PlayerDrawLayers.cs:1411-1419`/`:3835-3845`).
    if let Some(color) = composite_glow_color(s, s.body_armor, torso) {
        let copies = if body_index == 227 { 2 } else { 1 };
        for _ in 0..copies {
            push_part(
                out,
                part,
                Some(tex),
                |t| uv(t, cell.1 + 4),
                pos,
                rotation,
                color,
            );
        }
    }
    // `PlayerDrawLayers.cs:118-135`: body 205's front arm draws four
    // `GlowMask[240]` copies jittered by the seeded `Utils.RandomInt` stream
    // (`seed = miscCounter / 4`), tint `GetImmuneAlphaPure((100,100,100,0))`.
    if front_arm && body_index == 205 {
        if let Some(glow) = player_glow_tex(a, 240) {
            let mut seed = (s.misc_counter / 4) as u64;
            let c = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 0.0];
            for _ in 0..4 {
                let dx = tr_core::flame::random_int(&mut seed, -10, 11) as f32 * 0.2;
                let dy = tr_core::flame::random_int(&mut seed, -10, 1) as f32 * 0.15;
                push_part(
                    out,
                    part,
                    Some(glow),
                    |t| uv(t, cell.1 + 4),
                    [pos[0] + dx, pos[1] + dy],
                    rotation,
                    c,
                );
            }
        }
    }
    // A07-0091 / `PlayerDrawLayers.cs:107-117`: a composite piece drawn in the
    // FrontShoulder context carries head 269's Extra[214] + GlowMask[308].
    if matches!(
        part,
        PlayerPart::FrontShoulderArmor | PlayerPart::FrontShoulderCoat
    ) {
        push_head_269_shoulder(out, s, a, grav_flip);
    }
    match body_index {
        251 => {
            if let Some(glow) = player_glow_tex(a, 364) {
                let c = chicken_bones_robe_glow(s);
                push_part(
                    out,
                    part,
                    Some(glow),
                    |t| uv(t, cell.1),
                    pos,
                    rotation,
                    c,
                );
            }
        }
        259 => {
            if let Some(glow) = player_glow_tex(a, 376) {
                // A07-0054: derived `drawinfo.stealth`.
                let ds = draw_stealth(s);
                let n = ds * ds * (1.0 - s.shadow.clamp(0.0, 1.0));
                push_part(
                    out,
                    part,
                    Some(glow),
                    |t| uv(t, cell.1),
                    pos,
                    rotation,
                    [n, n, n, n],
                );
            }
        }
        _ => {}
    }
}

/// `DrawPlayer_12_Skin_Composite` → `13_Leggings` → `14_Shoes` →
/// `17_TorsoComposite` → `21_Head` (`LegacyPlayerRenderer.cs:195-215`): the
/// body parts in original order. The composite torso/arm sprites take the
/// head-gear shift (`PlayerDrawLayers.cs:1257-1261` — `Y - 2`, i.e. 2 px UP on
/// the zero rows); legs and head do not.
pub(crate) fn body_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    let mut out = Vec::with_capacity(12);
    let flip = s.facing < 0.0;
    // `PlayerDrawSet.cs:1699-1736`: `gravDir != 1` raises `FlipVertically`
    // and the headgear composite shift negates (`PlayerDrawLayers.cs:
    // 1305-1307`, `:1992-1994`).
    let grav_flip = s.grav_dir < 0.0;
    // `PlayerDrawSet.cs:343-347`: while seated the torso sandwich layers
    // (torso, back arm, head — `LegacyPlayerRenderer.cs:183-225`) ride
    // `torsoOffset = seatYOffset`; the legs re-slice carries its own drop.
    let seat_drop = if s.sitting {
        s.seat_y_offset as f32
    } else {
        0.0
    };
    let shift =
        headgear_composite_shift(s.body_frame) * if grav_flip { -1.0 } else { 1.0 } + seat_drop;
    // `PlayerDrawSet.cs:2037-2042`: `!drawPlayer.Male` shifts the torso and
    // both shoulder cells two rows down (the arm cells do not move).
    let female_shift = if s.female { 2 } else { 0 };
    let torso_cell = torso_cell(s.body_frame);
    let torso_cell = (torso_cell.0, torso_cell.1 + female_shift);
    // `DrawPlayer_12_Skin_Composite` (`PlayerDrawLayers.cs:1273-1279`): the
    // Floating Tube overlay (`Extra[105]`, cell `(0,0,40,56)`) draws right
    // before the torso skin when `drawFloatingTube`.
    if s.has_floating_tube && !s.invis && !crate::id_tables::hides_top_skin(s.body_armor) {
        push_part(
            &mut out,
            PlayerPart::FloatingTube,
            a.extra_105,
            |t| flip_uv(player_frame_uv(t, 0), flip),
            part_pos(s, shift, [0.0, 0.0], 0.0),
            0.0,
            stealth_color_mul(s, tint(s.light_legs, ARMOR_WHITE)),
        );
    }
    // 12_Skin_Composite: torso skin, leg skin, back-arm stack.
    push_part(
        &mut out,
        PlayerPart::TorsoSkin,
        if s.invis || crate::id_tables::hides_top_skin(s.body_armor) {
            None
        } else {
            a.torso
        },
        |t| {
            flip_uv(
                player_cell_uv(t, torso_cell.0, torso_cell.1),
                flip,
            )
        },
        part_pos(s, shift, [0.0, 0.0], 0.0),
        0.0,
        body_tint(s, s.light, s.skin_color),
    );
    // `DrawPlayer_12_Skin`'s bottom-skin block (`PlayerDrawLayers.cs:1150-1157`):
    // seated the leg-skin piece goes through `DrawSittingLegs`. The layer is
    // gated on `!hidesBottomSkin && !IsBottomOverridden` (`:1152`, `:1243`);
    // `hidesBottomSkin` and the override sets come from the effective
    // body/legs slots (`DataStructures/PlayerDrawSet.cs:1796`,
    // `DataStructures/PlayerDrawLayers.cs:1218-1251`).
    let bottom_overridden = crate::id_tables::shoe_overrides_legs(s.shoe_acc)
        || crate::id_tables::legs_override_pants(s.leg_armor, s.shoe_acc);
    let hides_bottom = crate::id_tables::hides_bottom_skin(s.body_armor, s.leg_armor);
    if !s.invis && !bottom_overridden && !hides_bottom {
        if s.sitting {
            push_sitting_legs(
                &mut out,
                PlayerPart::LegsSkin,
                a.legs,
                s,
                body_tint(s, s.light_legs, s.skin_color),
                s.leg_armor,
                true,
                [0.0, 0.0],
                0,
            );
        } else {
            push_part(
                &mut out,
                PlayerPart::LegsSkin,
                a.legs,
                |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                part_pos(s, 0.0, [0.0, 0.0], 0.0),
                0.0,
                body_tint(s, s.light_legs, s.skin_color),
            );
        }
    }
    // `UpdateCompositeArm` (`PlayerDrawSet.cs:2252`): the back arm switches to
    // the composite column (8, stretch row) and rotation when enabled.
    let (back_cell, back_rotation) = update_composite_arm(s.back_arm, s.body_frame, true);
    let back_pos = part_pos(s, shift, composite_pivot(true, s.facing, s.grav_dir), back_rotation);
    push_part(
        &mut out,
        PlayerPart::BackArmSkin,
        if s.invis || crate::id_tables::hides_top_skin(s.body_armor) {
            None
        } else {
            a.arm
        },
        |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
        back_pos,
        back_rotation,
        body_tint(s, s.light, s.skin_color),
    );
    // The under-skin layer (`Players[skinVar, 5]`, body-skin tint) rides on
    // BOTH armor paths, right behind the arm skin: with a chest armor the
    // `flag2 && missingArm` block draws it (`PlayerDrawLayers.cs:1338`), and
    // without one the `!flag6` block draws it (`:1392`) - not the `:1294`
    // line the old citation named. `missingArm` is true for every body id but
    // 83 (`PlayerDrawSet.cs:377-384`). The
    // pre-fix draw skipped it under armor, so the armor's under-arm art showed
    // through where the vanilla paints the skin.
    push_part(
        &mut out,
        PlayerPart::BackUnder,
        if s.invis || crate::id_tables::hides_top_skin(s.body_armor) {
            None
        } else {
            a.undershirt
        },
        |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
        back_pos,
        back_rotation,
        body_tint(s, s.light, s.skin_color),
    );
    // The under-shirt sleeve (`Players[8]`, `colorUnderShirt`) and the shirt
    // sleeve (`Players[13]`) live in the `!flag3` block inside `if (flag)`
    // (`PlayerDrawLayers.cs:1318-1319`, `:1379-1404`): both `invis` and a
    // chest armor drop them.
    push_part(
        &mut out,
        PlayerPart::BackUnderArm,
        if s.invis || s.body_armor > 0 { None } else { a.under_arm },
        |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
        back_pos,
        back_rotation,
        body_tint(s, s.light, s.under_shirt_color),
    );
    // `PlayerDrawLayers.cs:1402`: `DrawPlayer_12_1_BalloonFronts` sits between
    // the `Players[8]` under-shirt sleeve and the `Players[13]` shirt sleeve.
    if !s.invis && s.body_armor <= 0 {
        if let Some(balloon_front) = balloon_front_layer(s, a) {
            out.push(balloon_front);
        }
    }
    push_part(
        &mut out,
        PlayerPart::BackSleeve,
        if s.invis || s.body_armor > 0 { None } else { a.arm_shirt },
        |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
        back_pos,
        back_rotation,
        body_tint(s, s.light, s.shirt_color),
    );
    // The armor pieces close the back-arm stack: the back shoulder at the
    // body anchor and the back arm over the skin arm
    // (`PlayerDrawLayers.cs:1304-1333`, the `DrawCompositeArmorPiece` calls
    // at `:1309` and `:1322`). The shoulder is skipped when
    // `hideCompositeShoulders` is raised (`:1307`). The whole block is gated
    // `if (!invis || IsArmorDrawnWhenInvisible(body))` (`:1346`).
    if s.body_armor > 0 && armor_drawn_when_invisible(s.body_armor, s.invis) {
        if !hide_composite_shoulders_with(s.body_frame, s.body_armor, s.coat, s.front_acc) {
            push_composite_armor_piece(
                &mut out,
                s,
                a,
                PlayerPart::BackShoulderArmor,
                a.armor_body.get(s.body_armor as usize).copied().flatten(),
                (BACK_SHOULDER_CELL.0, BACK_SHOULDER_CELL.1 + female_shift),
                part_pos(s, shift, [0.0, 0.0], 0.0),
                0.0,
                false,
                false,
                s.body_armor,
                flip,
                false,
            );
            // `PlayerDrawLayers.cs:1355-1362`: body 71's `Extra[277]`.
            if s.body_armor == 71 {
                push_part(
                    &mut out,
                    PlayerPart::Body71Extra,
                    a.extra_277,
                    |t| {
                        flip_uv(
                            player_cell_uv(
                                t,
                                BACK_SHOULDER_CELL.0,
                                BACK_SHOULDER_CELL.1 + female_shift,
                            ),
                            flip,
                        )
                    },
                    part_pos(s, shift, [0.0, 0.0], 0.0),
                    0.0,
                    color_armor_body(s),
                );
            }
        }
        // `PlayerDrawLayers.cs:1364`: `DrawPlayer_12_1_BalloonFronts` sits
        // between the back shoulder and the back arm composite pieces.
        if let Some(balloon_front) = balloon_front_layer(s, a) {
            out.push(balloon_front);
        }
        push_composite_armor_piece(
            &mut out,
            s,
            a,
            PlayerPart::BackArmArmor,
            a.armor_body.get(s.body_armor as usize).copied().flatten(),
            back_cell,
            back_pos,
            back_rotation,
            false,
            false,
            s.body_armor,
            flip,
            false,
        );
        // `PlayerDrawLayers.cs:1369-1376`: body 71's `Extra[277]`.
        if s.body_armor == 71 {
            push_part(
                &mut out,
                PlayerPart::Body71Extra,
                a.extra_277,
                |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
                back_pos,
                back_rotation,
                color_armor_body(s),
            );
        }
    }
    // `PlayerDrawLayers.cs:1406-1420`: the carried coat's back composite
    // pieces (`flag4 && (!invis || IsArmorDrawnWhenInvisible(coat))`): the
    // shoulder (skipped while `hideCompositeShoulders`, which `coat > 0`
    // always raises, `PlayerDrawSet.cs:1944-1947`) and the back arm, both
    // stamped `cCoat`.
    if s.coat > 0
        && (s.coat as i32) < crate::id_tables::ARMOR_BODY_COUNT
        && armor_drawn_when_invisible(s.coat, s.invis)
    {
        let coat_tex = a.armor_body.get(s.coat as usize).copied().flatten();
        if !hide_composite_shoulders_with(s.body_frame, s.body_armor, s.coat, s.front_acc) {
            push_composite_armor_piece(
                &mut out,
                s,
                a,
                PlayerPart::BackShoulderCoat,
                coat_tex,
                (BACK_SHOULDER_CELL.0, BACK_SHOULDER_CELL.1 + female_shift),
                part_pos(s, shift, [0.0, 0.0], 0.0),
                0.0,
                false,
                false,
                s.coat,
                flip,
                false,
            );
        }
        push_composite_armor_piece(
            &mut out,
            s,
            a,
            PlayerPart::BackArmCoat,
            coat_tex,
            back_cell,
            back_pos,
            back_rotation,
            false,
            false,
            s.coat,
            flip,
            false,
        );
    }
    // `PlayerDrawLayers.cs:1420-1428` — the composite off-hand accessory
    // closes the back-arm stack at `compBackArmFrame` (every worn slot,
    // `usesCompositeBackHandAcc`).
    if uses_composite_back_hand_acc(s.hand_off) {
        push_part(
            &mut out,
            PlayerPart::HandOffAcc,
            a.acc_hand_off_composite
                .get(s.hand_off as usize)
                .copied()
                .flatten(),
            |t| flip_uv(player_cell_uv(t, back_cell.0, back_cell.1), flip),
            back_pos,
            back_rotation,
            color_armor_body(s),
        );
    }
    // `PlayerDrawLayers.cs:1429-1437`: `drawingFootball` draws the carried
    // `Projectile[861]` sprite on the back arm, after the off-hand accessory.
    if s.drawing_football {
        if let Some(tex) = a.projectile_861 {
            let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
            let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
            // `vector3`: the back-arm draw anchor. `back_pos` is the rotated
            // top-left around the composite pivot `(20, 28) + offset`.
            let pivot = composite_pivot(true, s.facing, s.grav_dir);
            let origin_c = [20.0 + pivot[0], 28.0 + pivot[1]];
            let (bs, bc) = back_rotation.sin_cos();
            let vector3 = [
                back_pos[0] + origin_c[0] * bc - origin_c[1] * bs,
                back_pos[1] + origin_c[0] * bs + origin_c[1] * bc,
            ];
            let frame_w = tex.w;
            let frame_h = (tex.h as i32 / 4) as f32;
            // C0452: body_layers' final `grav_flip` pass owns the vertical flip
            // (`PlayerDrawLayers.cs:1436`), so this layer flips only horizontally.
            let uv = flip_uv(sheet_px_uv(&tex, 0.0, 0.0, frame_w, frame_h), flip);
            // A07-0209 / `PlayerDrawLayers.cs:1309,1436`: the football sprite
            // rotates by `bodyRotation`, NOT the composite back-arm `rotation`.
            let rotation = s.body_rotation + std::f32::consts::FRAC_PI_4 * dir;
            let size = [frame_w * 0.8, frame_h * 0.8];
            let origin = [size[0] * 0.5, size[1] * 0.5];
            let (sn, cs) = rotation.sin_cos();
            out.push(LayerSprite {
                part: PlayerPart::Football,
                pos: [
                    vector3[0] - 2.0 * dir - (origin[0] * cs - origin[1] * sn),
                    vector3[1] + 4.0 * grav - (origin[0] * sn + origin[1] * cs),
                ],
                size,
                uv,
                color: color_armor_body(s),
                rotation,
                dye: 0,
            });
        }
    }
    // 13_Leggings / 14_Shoes (`PlayerDrawLayers.cs:1412-1534`): `legs > 0`
    // draws the armor legs texture ALONE (no `Players[11/12]` pants/shoes,
    // `:1492-1500`), tinted `colorArmorLegs`; with no leg armor the default
    // pants+shoes draw (`:1527-1533`), suppressed by the shoe-15 override.
    // `GetLegsDrawOffset` (`Player.cs:4907-4915`) shifts legs 226 by −6 x.
    let legs_offset = legs_draw_offset(s.leg_armor, s.facing);
    let leg_base = part_pos(s, 0.0, [0.0, 0.0], 0.0);
    let leg_pos = [leg_base[0] + legs_offset[0], leg_base[1] + legs_offset[1]];
    // A07-0087 / `LegacyPlayerRenderer.cs:195-204`: a robe body (`wearsRobe`
    // && body != 166) draws `14_Shoes` BEFORE `13_Leggings`; every other body
    // draws the leggings first.
    let shoes_before_legs = s.wears_robe && s.body_armor != 166;
    // `DrawPlayer_14_Shoes` (`PlayerDrawLayers.cs:1709-1727`): the accessory
    // shoe layer, gated `shoe > 0 && < Count && !ShouldOverrideLegs_CheckPants`;
    // `GetShoeDrawOffset` (`Player.cs:4917-4925`) lifts shoes 27-30 by
    // `(0, 2) * Directions` = `(0, 2 * gravDir)`.
    let push_acc_shoes = |out: &mut Vec<LayerSprite>| {
        if s.shoe_acc > 0
            && (s.shoe_acc as i32) < crate::id_tables::ARMOR_SHOE_COUNT
            && !crate::id_tables::legs_override_pants(s.leg_armor, s.shoe_acc)
        {
            let shoe_off = if matches!(s.shoe_acc, 27 | 28 | 29 | 30) {
                2.0 * if s.grav_dir < 0.0 { -1.0 } else { 1.0 }
            } else {
                0.0
            };
            // `DrawPlayer_14_Shoes` (`:1724`) does NOT add `legsOffset` (unlike
            // `13_Leggings`, `:1498`): the shoe anchor is the bare body position
            // plus the `GetShoeDrawOffset` lift.
            let shoe_pos = [leg_base[0], leg_base[1] + shoe_off];
            if s.sitting {
                push_sitting_legs(
                    &mut *out,
                    PlayerPart::AccShoes,
                    a.acc_shoe.get(s.shoe_acc as usize).copied().flatten(),
                    s,
                    color_armor_legs(s),
                    s.leg_armor,
                    false,
                    [0.0, shoe_off],
                    0,
                );
            } else {
                push_part(
                    &mut *out,
                    PlayerPart::AccShoes,
                    a.acc_shoe.get(s.shoe_acc as usize).copied().flatten(),
                    |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                    shoe_pos,
                    0.0,
                    color_armor_legs(s),
                );
            }
        }
    };
    if shoes_before_legs {
        push_acc_shoes(&mut out);
    }
    // `PlayerDrawLayers.cs:1466/1540`: the armor-leg draw is gated on
    // `(!ShouldOverrideLegs_CheckShoes || wearsRobe)`: a robe body keeps the
    // armor legs drawn past the shoe-15 (Frog Leg) override.
    // `PlayerDrawLayers.cs:1504-1538`: Moon Lord legs (140) ignore the armor
    // sheet and draw the animated `Extra[73]` 16x24 cell instead. The C# arm
    // runs before the generic armor-leg branch (and even while seated, because
    // the seated arm at `:1464` excludes legs 140).
    if s.leg_armor == 140 {
        if !s.invis && s.mount.is_none() {
            if let Some(tex) = a.extra_73 {
                // `PlayerDrawLayers.cs:1509-1515`: `flag = legFrame.Y !=
                // legFrame.Height` — `legFrame.Y` is the row index times 56
                // and `Height` is 56, so the row is off the airborne row 1
                // (`Player.cs:36963-36976`: row 1 when `velocity.Y != 0`,
                // row 0 at rest, row 7 for the zero-offset headgear rows);
                // `Main.gameMenu` is never true in-world.
                let flag = s.leg_frame != 1;
                let num = if flag {
                    s.misc_counter / 4 % 8
                } else {
                    s.misc_counter / 3 % 8
                };
                let mut num2 = 12.0 - headgear_offset(s.body_frame);
                if s.grav_dir == -1.0 {
                    num2 -= 6.0;
                }
                let center = [
                    s.position[0] + s.player_size[0] * 0.5,
                    s.position[1]
                        + s.player_size[1] * (0.5 + 0.5 * s.grav_dir)
                        - num2 * s.grav_dir,
                ];
                let mut pos = [center[0], center[1]];
                if s.sitting {
                    pos[1] += s.seat_y_offset as f32;
                }
                // C0452: body_layers' final `grav_flip` pass owns the vertical
                // flip (`PlayerDrawLayers.cs:1535`).
                let uv = flip_uv(
                    sheet_px_uv(
                        &tex,
                        if flag { 18.0 } else { 0.0 },
                        num as f32 * 26.0,
                        16.0,
                        24.0,
                    ),
                    flip,
                );
                // DrawData origin `rect.Size() * (0.5, 0.5 - gravDir*0.5)`.
                let origin_y = if s.grav_dir == -1.0 { 24.0 } else { 0.0 };
                out.push(LayerSprite {
                    part: PlayerPart::Pants,
                    pos: [(pos[0] - 8.0).floor(), (pos[1] - origin_y).floor()],
                    size: [16.0, 24.0],
                    uv,
                    color: color_armor_legs(s),
                    rotation: 0.0,
                    dye: s.c_legs,
                });
            }
        }
    } else if s.leg_armor > 0
        && s.leg_armor != 169
        && (!crate::id_tables::shoe_overrides_legs(s.shoe_acc) || s.wears_robe)
        // `PlayerDrawLayers.cs:1468/1542`: the armor legs do not draw while
        // the player is invisible.
        && !s.invis
    {
        let legs_tex = a.armor_legs.get(s.leg_armor as usize).copied().flatten();
        let legs_tint = color_armor_legs(s);
        if s.sitting {
            push_sitting_legs(&mut out, PlayerPart::Pants, legs_tex, s, legs_tint, s.leg_armor, false, [0.0, 0.0], s.c_legs);
            // `DrawSittingLegs`' `case 238/239` sets `flag = true`; the strip
            // loop's `DrawLongCoat` adds the `GlowMask[363]` copy for 238
            // (`PlayerDrawLayers.cs:1654-1662`, `:1747-1750`, `:1828-1837`).
            if s.leg_armor == 238 {
                if let Some(glow) = player_glow_tex(a, 363) {
                    let c = chicken_bones_robe_glow(s);
                    push_sitting_legs(
                        &mut out,
                        PlayerPart::Pants,
                        Some(glow),
                        s,
                        c,
                        s.leg_armor,
                        false,
                        [0.0, 0.0],
                        s.c_legs,
                    );
                }
            }
        } else {
            push_part(
                &mut out,
                PlayerPart::Pants,
                legs_tex,
                |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                leg_pos,
                0.0,
                legs_tint,
            );
        }
        // `PlayerDrawLayers.cs:1473-1477` / `:1549-1555`: legs 60 adds the
        // second `Extra[278]` sprite at the same rect, shader 0.
        if s.leg_armor == 60 {
            if let Some(tex) = a.extra_278 {
                if s.sitting {
                    push_sitting_legs(
                        &mut out,
                        PlayerPart::Legs60Extra,
                        Some(tex),
                        s,
                        legs_tint,
                        s.leg_armor,
                        false,
                        [0.0, 0.0],
                        0,
                    );
                } else {
                    push_part(
                        &mut out,
                        PlayerPart::Legs60Extra,
                        Some(tex),
                        |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                        leg_pos,
                        0.0,
                        legs_tint,
                    );
                }
            }
        }
        // `PlayerDrawLayers.cs:1478-1496` / `:1556-1574`: the leg-armor glow
        // mask after the armor. Mask 274 (legs 210) draws TWICE; the C#
        // `Main.rand.Next(-10, 10) * 0.125` jitter is omitted (the layer pass
        // has no RNG, same as the wings-43 / body-227 two-copy arms), so both
        // copies share the anchor.
        if let Some((mask_id, glow_color)) =
            legs_glow(s.leg_armor, s.under_shirt_color, s.mouse_text_color)
        {
            // A07-0084: legsGlowColor = Color.Multiply(legsGlowColor, num²)
            // (`PlayerDrawSet.cs:1599`).
            let glow_color = stealth_color_mul(s, glow_color);
            if let Some(tex) = player_glow_tex(a, mask_id) {
                let copies = if mask_id == 274 { 2 } else { 1 };
                for _ in 0..copies {
                    if s.sitting {
                        push_sitting_legs(
                            &mut out,
                            PlayerPart::Pants,
                            Some(tex),
                            s,
                            glow_color,
                            s.leg_armor,
                            false,
                            [0.0, 0.0],
                            s.c_legs,
                        );
                    } else {
                        push_part(
                            &mut out,
                            PlayerPart::Pants,
                            Some(tex),
                            |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                            leg_pos,
                            0.0,
                            glow_color,
                        );
                    }
                }
            }
        }
    } else if s.leg_armor <= 0
        && !crate::id_tables::shoe_overrides_legs(s.shoe_acc)
        // `PlayerDrawLayers.cs:1576`: the plain pants/shoes arm is
        // `!invis`-gated.
        && !s.invis
    {
        if s.sitting {
            push_sitting_legs(
                &mut out,
                PlayerPart::Pants,
                a.pants,
                s,
                body_tint(s, s.light_legs, s.pants_color),
                s.leg_armor,
                true,
                [0.0, 0.0],
                0,
            );
            push_sitting_legs(
                &mut out,
                PlayerPart::Shoes,
                a.shoes,
                s,
                body_tint(s, s.light_legs, s.shoe_color),
                s.leg_armor,
                true,
                [0.0, 0.0],
                0,
            );
        } else {
            push_part(
                &mut out,
                PlayerPart::Pants,
                a.pants,
                |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                leg_pos,
                0.0,
                body_tint(s, s.light_legs, s.pants_color),
            );
            push_part(
                &mut out,
                PlayerPart::Shoes,
                a.shoes,
                |t| flip_uv(player_frame_uv(t, s.leg_frame), flip),
                leg_pos,
                0.0,
                body_tint(s, s.light_legs, s.shoe_color),
            );
        }
    }
    if !shoes_before_legs {
        push_acc_shoes(&mut out);
    }
    // `LegacyPlayerRenderer.cs:205-208`: 15_SkinLongCoat + 16_ArmorLongCoat
    // ride the extra_TorsoPlus/Minus pair between the legs/shoes and 17_Torso.
    out.extend(skin_long_coat_layers(s, a));
    out.extend(long_coat_layers(s, a, false));
    // 17_Torso (`PlayerDrawLayers.cs:1928-1934` → `17_TorsoComposite`
    // `:1989-2028`): a worn chest armor draws its composite torso cell; a bare
    // chest (`body < 1` → `usesCompositeTorso`, `PlayerDrawSet.cs:1923-1926`)
    // takes the `!flag` branch, which pushes `Players[skinVar,4]`
    // (under-shirt) and `Players[skinVar,6]` (shirt) at BOTH the
    // back-shoulder cell and the torso cell (`:2024-2027`) — the pre-fix port
    // collapsed them into a single shirt sprite at the torso cell.
    let torso_pos = part_pos(s, shift, [0.0, 0.0], 0.0);
    // `PlayerDrawSet.cs:1920-1926`: `usesCompositeTorso` is
    // `body > 0 && body < ArmorIDs.Body.Count && ArmorIDs.Body.Sets.UsesNewFramingCode[body]`
    // (`body < 1` forces it true). A non-composite body (107..=164) takes the
    // legacy `DrawPlayer_17_Torso` arm (`PlayerDrawLayers.cs:1928-1946`).
    let uses_composite_torso = s.body_armor < 1
        || ((s.body_armor as i32) < crate::id_tables::ARMOR_BODY_COUNT
            && crate::id_tables::body_uses_new_framing(s.body_armor));
    // `PlayerDrawLayers.cs:2005`: the composite torso piece is gated on
    // `!invis || IsArmorDrawnWhenInvisible(body)`; bodies 21/22 disappear
    // with the invisible player.
    if s.body_armor > 0 && uses_composite_torso && armor_drawn_when_invisible(s.body_armor, s.invis) {
        push_composite_armor_piece(
            &mut out,
            s,
            a,
            PlayerPart::ArmorTorso,
            a.armor_body.get(s.body_armor as usize).copied().flatten(),
            torso_cell,
            torso_pos,
            0.0,
            true,
            false,
            s.body_armor,
            flip,
            false,
        );
        // `PlayerDrawLayers.cs:2012-2019`: body 71 draws a second composite
        // torso piece from `TextureAssets.Extra[277]` with `shader = 0`.
        if s.body_armor == 71 {
            push_part(
                &mut out,
                PlayerPart::Body71Extra,
                a.extra_277,
                |t| flip_uv(player_cell_uv(t, torso_cell.0, torso_cell.1), flip),
                torso_pos,
                0.0,
                color_armor_body(s),
            );
        }
    } else if s.body_armor > 0 && !uses_composite_torso {
        // `PlayerDrawLayers.cs:1928-1946`: the non-composite torso draws the
        // legacy `ArmorBody[body]` (male) / `FemaleBody[body]` (female) sheet
        // at the plain body frame (`bodyFrame`), tinted `colorArmorBody`;
        // the `armorAdjust` X shift is 0 unless a front accessory (1..4) is
        // worn (`PlayerDrawLayers.cs:593-619`). Body 21/22 stay hidden while
        // invisible.
        if !s.invis || (s.body_armor != 21 && s.body_armor != 22) {
            let legacy = if s.female {
                a.female_body.get(s.body_armor as usize).copied().flatten()
            } else {
                a.armor_body_legacy.get(s.body_armor as usize).copied().flatten()
            };
            push_part(
                &mut out,
                PlayerPart::ArmorTorso,
                legacy,
                |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                torso_pos,
                0.0,
                color_armor_body(s),
            );
        }
    } else if !s.invis {
        let shoulder_cell = (BACK_SHOULDER_CELL.0, BACK_SHOULDER_CELL.1 + female_shift);
        for (part, tex, cell, color) in [
            (
                PlayerPart::TorsoUnderShirt,
                a.torso_undershirt,
                shoulder_cell,
                body_tint(s, s.light, s.under_shirt_color),
            ),
            (
                PlayerPart::Shirt,
                a.shirt,
                shoulder_cell,
                body_tint(s, s.light, s.shirt_color),
            ),
            (
                PlayerPart::TorsoUnderShirt,
                a.torso_undershirt,
                torso_cell,
                body_tint(s, s.light, s.under_shirt_color),
            ),
            (
                PlayerPart::Shirt,
                a.shirt,
                torso_cell,
                body_tint(s, s.light, s.shirt_color),
            ),
        ] {
            push_part(
                &mut out,
                part,
                tex,
                |t| flip_uv(player_cell_uv(t, cell.0, cell.1), flip),
                torso_pos,
                0.0,
                color,
            );
        }
    }
    // `PlayerDrawLayers.cs:2029-2035`: the carried coat's torso composite
    // piece (`ArmorBodyComposite[coat]`, `cCoat`), gated like the body armor
    // (`!invis || IsArmorDrawnWhenInvisible(coat)`).
    if s.coat > 0
        && (s.coat as i32) < crate::id_tables::ARMOR_BODY_COUNT
        && armor_drawn_when_invisible(s.coat, s.invis)
    {
        push_composite_armor_piece(
            &mut out,
            s,
            a,
            PlayerPart::TorsoCoat,
            a.armor_body.get(s.coat as usize).copied().flatten(),
            torso_cell,
            torso_pos,
            0.0,
            true,
            false,
            s.coat,
            flip,
            false,
        );
    }
    // `PlayerDrawLayers.cs:2037-2043`: after the coat torso piece,
    // `drawFloatingTube` draws `TextureAssets.Extra[105]` cell (0, 56, 40, 56)
    // with `floatingTubeColor` (= colorArmorLegs) and `cFloatingTube`.
    if s.has_floating_tube {
        push_part(
            &mut out,
            PlayerPart::FloatingTube,
            a.extra_105,
            |t| flip_uv(sheet_px_uv(t, 0.0, 56.0, 40.0, 56.0), flip),
            torso_pos,
            0.0,
            stealth_color_mul(s, tint(s.light_legs, ARMOR_WHITE)),
        );
    }
    // `DrawPlayer_18_OffhandAcc` (`PlayerDrawLayers.cs:2046-2055`): the
    // LEGACY `AccHandsOff[handoff]` at the body anchor, only when the
    // composite sheet is not in use (`!usesCompositeBackHandAcc`, `:1993`);
    // `colorArmorBody`, cHandOff.
    if !uses_composite_back_hand_acc(s.hand_off)
        && s.hand_off > 0
        && (s.hand_off as i32) < crate::id_tables::ARMOR_HANDOFF_COUNT
    {
        push_part(
            &mut out,
            PlayerPart::HandOffAcc,
            a.acc_hand_off.get(s.hand_off as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            part_pos(s, seat_drop, [0.0, 0.0], 0.0),
            0.0,
            color_armor_body(s),
        );
    }
    // `DrawPlayer_19_WaistAcc` (`PlayerDrawLayers.cs:2011-2024`):
    // `AccWaist[waist]` at the LEG frame anchor (or the body frame for
    // `UsesTorsoFraming`, `ArmorIDs.cs:1945`), `colorArmorLegs`, cWaist.
    if s.waist > 0 && (s.waist as i32) < crate::id_tables::ARMOR_WAIST_COUNT {
        let torso_framing = crate::id_tables::waist_uses_torso_framing(s.waist);
        push_part(
            &mut out,
            PlayerPart::WaistAcc,
            a.acc_waist.get(s.waist as usize).copied().flatten(),
            |t| {
                flip_uv(
                    player_frame_uv(
                        t,
                        if torso_framing { s.body_frame } else { s.leg_frame },
                    ),
                    flip,
                )
            },
            part_pos(s, seat_drop, [0.0, 0.0], 0.0),
            0.0,
            color_armor_legs(s),
        );
    }
    // W4-d115 wiring round — 20_NeckAcc (`PlayerDrawLayers.cs:2083-2091`,
    // `LegacyPlayerRenderer.cs:210-211`: after 19_WaistAcc, before
    // 21_Head): `AccNeck[neck]` draws the BODY frame at the torso anchor
    // (`(int)(Position.X − screenX − bodyFrame.Width/2 + width/2)`,
    // `(int)(Position.Y − screenY + height − bodyFrame.Height + 4)` +
    // `bodyPosition` + `(bodyFrame.Width/2, bodyFrame.Height/2)` — the
    // port's 40x56 box collapses it to the plain torso anchor), tinted
    // `colorArmorBody` (the armor-white light tint), `bodyRotation` (0 —
    // `ResetEffects` `:37586`, the sleeping pose rotates the whole set
    // afterwards), `playerEffect` flip. The gate is `neck > 0 && neck <
    // ArmorIDs.Neck.Count` (`:2028`). The torso sandwich's `torsoOffset`
    // rides it (the seated drop — the layer sits inside the
    // TorsoPlus/Minus pair, `:205-215`).
    if s.neck > 0 && s.neck < crate::id_tables::ARMOR_NECK_COUNT {
        push_part(
            &mut out,
            PlayerPart::NeckAcc,
            a.acc_neck.get(s.neck as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            // `DrawPlayer_20_NeckAcc` uses the raw body anchor — the headgear
            // composite shift does NOT apply (only the seated drop does).
            part_pos(s, seat_drop, [0.0, 0.0], 0.0),
            0.0,
            color_armor_body(s),
        );
    }
    // `PlayerDrawLayers.cs:2578`/`:2592-2615`: a `HidesHead` helmet skips the
    // whole face block (skin, whites, eyes, eyelid) and the faceHead arm.
    let hides_face = s.head_armor >= 0 && crate::id_tables::hides_head(s.head_armor);
    // `Player.cs:36322-36328`: a `UseAltFaceHeadDraw` helmet remaps the
    // face-head slot through `AltFaceHead` before the draw reads it.
    let face_head = alt_face_head(s.head_armor, s.face_head);
    // `Player.cs:4643-4684`: the helmet nudge (base + face-head + mount-54
    // addons) also rides both faceMask draws (`PlayerDrawLayers.cs:2139` and
    // `:2836`).
    let helmet_off = helmet_draw_offset_full(
        s.head_armor,
        s.hair_style,
        face_head,
        s.mount.map_or(-1, |m| m.id),
        s.facing,
        s.grav_dir,
    );
    // `PlayerDrawLayers.cs:2095-2097`: `pos = ApplyHeadOffsetFromMount(ref pos)`;
    // `helmetOffset = drawinfo.helmetOffset + pos`. The mount head nudge rides
    // the helmet, hair, face-head, masks, eyelid and the 22_FaceAcc layers; the
    // skin head/eye chain (`:2617-2623`) does not add it.
    let mount_pos = mount_head_offset(s);
    // `PlayerDrawLayers.cs:2579-2614`: on the Velociraptor (mount 54,
    // `mountHandlesHeadDraw`) `DrawPlayer_21_Head_TheFace` takes the FIRST
    // branch — eyelid + under-hair face only; the faceHead arm (`:2592`) and
    // the skin head/eyes arm (`:2615`) are unreachable, so `faceHead` never
    // draws on mount 54.
    let mount_head = mount_handles_head(s);
    // `:2526-2531`: the faceHead accessory draws at the head anchor under the
    // helmet, unless a HidesHead head is worn.
    // `:2592-2614`: `DrawPlayer_21_Head_TheFace` is an if/else-if chain — the
    // faceHead arm REPLACES the skin head/eye chain (`Players[skinVar, 0..2]`,
    // `:2617-2625`); only the no-faceHead arm (`:2615-2639`) draws them.
    let has_face_head = !mount_head
        && !hides_face
        && face_head > 0
        && (face_head as i32) < crate::id_tables::ARMOR_FACE_COUNT;
    if has_face_head {
        // `PlayerDrawLayers.cs:2594-2595`: `vector = GetFaceHeadOffsetFromHelmet() + pos`.
        let fh_off = face_head_offset_from_helmet(face_head, s.head_armor, s.facing, s.grav_dir);
        let mut fh_pos = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
        fh_pos[0] += fh_off[0] + mount_pos[0];
        fh_pos[1] += fh_off[1] + mount_pos[1];
        push_part(
            &mut out,
            PlayerPart::FaceHead,
            a.acc_face.get(face_head as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            fh_pos,
            s.head_rotation,
            color_armor_head(s),
        );
        // `:2598-2613`: an under-hair face (the Blindfold, slot 5) draws here
        // too — never in the late `22_FaceAcc` (`:2809`). Slot 5 gains a 2-px
        // X nudge while a faceHead 10..=13 is worn (`:2602-2610`).
        if face_draws_under_hair(s.face) && s.face > 0 {
            let mut base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
            base[0] += mount_pos[0];
            base[1] += mount_pos[1];
            if matches!(face_head, 10..=13) {
                base[0] += 2.0 * if s.facing < 0.0 { -1.0 } else { 1.0 };
            }
            push_part(
                &mut out,
                PlayerPart::FaceAcc,
                a.acc_face.get(s.face as usize).copied().flatten(),
                |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                base,
                s.head_rotation,
                color_armor_head(s),
            );
        }
    }
    // 21_Head: head, eye whites, eyes, hair — the whole block sits inside
    // the torso sandwich (`LegacyPlayerRenderer.cs:205-225`), so the seated
    // drop rides along; the head rotation pivots around `headVect`.
    push_part(
        &mut out,
        PlayerPart::Head,
        if hides_face || s.invis || has_face_head || mount_head { None } else { a.head },
        |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
        part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation),
        s.head_rotation,
        body_tint(s, s.light_head, s.skin_color),
    );
    push_part(
        &mut out,
        PlayerPart::EyeWhites,
        if hides_face || s.invis || has_face_head || mount_head { None } else { a.eye_whites },
        |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
        part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation),
        s.head_rotation,
        body_tint(s, s.light_head, EYE_WHITE),
    );
    push_part(
        &mut out,
        PlayerPart::Eyes,
        if hides_face || s.invis || has_face_head || mount_head { None } else { a.eyes },
        |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
        part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation),
        s.head_rotation,
        body_tint(s, s.light_head, s.eye_color),
    );
    // `:2554` — the eyelid strip rides right after the eyes (inside the
    // no-faceHead arm only, `:2625`); on mount 54 the mount branch draws it
    // first (`:2581-2583`) regardless of `HidesHead` or `faceHead`.
    if mount_head || (!hides_face && !has_face_head) {
        if let Some(eye) = eyelid_layer(s, a) {
            out.push(eye);
        }
    }
    // `PlayerDrawLayers.cs:2626-2632`: the Yoraiz0r's Scowl darkness overlay
    // (`Extra[67]`, `colorHead`, `skinDyePacked`) draws right after the eyelid
    // in the skin-head branch (`!invis && !faceHead`), keyed on
    // `drawPlayer.yoraiz0rDarkness` (`Player.cs:37504-37507` head 267,
    // `:37313-37316` accessory 3581).
    if s.yoraiz0r_darkness && !s.invis && !mount_head && !hides_face && !has_face_head {
        push_part(
            &mut out,
            PlayerPart::HelmetOverlay,
            a.extra_67,
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation),
            s.head_rotation,
            body_tint(s, s.light_head, s.skin_color),
        );
    }
    // `:2633-2638`: the skin-head arm also draws the `DrawInFaceUnderHairLayer`
    // face (the Blindfold, slot 5) after the eyes/eyelid — the faceHead arm
    // above is its only other home (`:2598-2613`). On mount 54 the mount
    // branch (`:2585`) gates the same slot on `CanDrawOnVelociraptorMount[face]`.
    let under_hair_face = face_draws_under_hair(s.face)
        && s.face > 0
        && if mount_head {
            crate::id_tables::can_draw_face_on_velociraptor(s.face)
        } else {
            !hides_face && !s.invis && !has_face_head
        };
    if under_hair_face {
        let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
        push_part(
            &mut out,
            PlayerPart::FaceAcc,
            a.acc_face.get(s.face as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [base[0] + mount_pos[0], base[1] + mount_pos[1]],
            s.head_rotation,
            color_armor_head(s),
        );
    }
    // `:2069-2084` — the face mask drawn UNDER the hair for the
    // `DrawFaceMaskUnderHeadLayer` heads (the `22_FaceAcc` arm handles the
    // rest). `:2126-2130`: `flag5` is cleared only when
    // `head > 0 && head < ArmorIDs.Head.Count && !DrawFaceMaskUnderHeadLayer[head]`,
    // so head <= 0 (no helmet) keeps the mask in this layer too.
    // `:2131-2134` gates it on `CanDrawOnVelociraptorMount[faceMask]`
    // on mount 54.
    if s.face_mask > 0
        && (s.face_mask as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && (s.head_armor <= 0
            || s.head_armor as i32 >= crate::id_tables::ARMOR_HEAD_COUNT
            || crate::id_tables::draw_face_mask_under_head(s.head_armor))
        && (!mount_head || crate::id_tables::can_draw_face_on_velociraptor(s.face_mask))
    {
        let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
        let off = face_draw_offset(s.face_mask, s.head_armor, s.facing, s.grav_dir);
        push_part(
            &mut out,
            PlayerPart::FaceMask,
            a.acc_face.get(s.face_mask as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [
                base[0] + off[0] + helmet_off[0] + mount_pos[0],
                base[1] + off[1] + helmet_off[1] + mount_pos[1],
            ],
            s.head_rotation,
            color_armor_head(s),
        );
    }
    // 21_Head: head, eye whites, eyes, hair. The hair rides its own trimmed
    // front frame (`hairFrontFrame`, `PlayerDrawSet.cs:1766-1788`): 54 px
    // normally, 26 px for a `backHairDraw` style (the rest is the
    // `01_BackHair` strip behind the body). `GetHairSettings` decides which
    // strip: `PlayerHair` for `fullHair`/no headgear, the ALT strip for
    // `hatHair` (`PlayerDrawLayers.cs:2085-2109/2357-2362`).
    let hs = hair_settings(s.head_armor, s.face, s.face_head, s.hair_style);
    // `TextureAssets.PlayerHair[hair]` (`AssetInitializer.cs:155-158`): the
    // live hair style selects the strip; `a.hair` is the style-0 fallback
    // (and the fixture stand-in).
    let hair_tex = a
        .hair_styles
        .get(s.hair_style.max(0) as usize)
        .copied()
        .flatten()
        .or(a.hair);
    let hair_alt_tex = a
        .hair_alt_styles
        .get(s.hair_style.max(0) as usize)
        .copied()
        .flatten()
        .or(a.hair_alt);
    let flag4 = head_layers_visible(s);
    let head = s.head_armor;
    let flag = matches!(head, 14 | 56 | 114 | 158 | 69 | 180);
    let flag2 = head == 28;
    let flag3 = matches!(head, 38 | 39);
    let hair_height = if hs.back_hair_draw { 26.0 } else { 54.0 };
    // C0452 / `PlayerDrawSet.cs:1689-1691,1785-1789`: `hideHair` also flips on
    // `hideEntirePlayerExceptHelmetsAndFaceAccessories` (mount 54) and zeroes
    // `hairFrontFrame.Height`/`hairBackFrame.Height` — the front hair arms
    // draw nothing at all.
    let hide_hair = hs.hide_hair || mount_hide_mode(s) == 2;
    // `PlayerDrawLayers.cs:2125` (`position += drawinfo.hairOffset`): hair
    // styles 163/164 step 2 px off the head anchor (`Player.cs:4538-4550`).
    let hair_off = hair_draw_offset(s.hair_style, hs.hat_hair, s.facing, s.grav_dir);
    let mut hair_pos = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
    // C0452 / `PlayerDrawLayers.cs:2120-2124`: under `FlipVertically` the head
    // `position` drops by `bodyFrame.Height - hairFrontFrame.Height`
    // (56 - 26/54) so the vertically flipped hair stays aligned.
    if grav_flip {
        hair_pos[1] += 56.0 - hair_height;
    }
    hair_pos[0] += hair_off[0] + mount_pos[0];
    hair_pos[1] += hair_off[1] + mount_pos[1];
    // `DrawPlayer_21_Head` (`PlayerDrawLayers.cs:2093-2514`): the helmet
    // branch ladder — fullHair (full 56-px frame), hatHair alt hair, the
    // 270/282 specials, the flag heads (48-px frame + Y/origin nudge), the
    // 259 rabbit-order stack, the 13/265 stack loops, the generic 52-px
    // frame, and the 205/214/137 overlays.
    let hdir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let hgrav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let head_anchor = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
    let helmet_offset = [helmet_off[0] + mount_pos[0], helmet_off[1] + mount_pos[1]];
    let helmet_head = |dx: f32, dy: f32| -> [f32; 2] {
        [
            head_anchor[0] + helmet_offset[0] + dx,
            head_anchor[1] + helmet_offset[1] + dy,
        ]
    };
    let armor_head_tex = |h: i16| -> Option<BgTex> {
        match h {
            101 => a.armor_head_spectre_hood,
            156 => a.armor_head_spectre_mask,
            195 => a.armor_head_party_hat,
            _ => a.armor_head.get(h.max(0) as usize).copied().flatten(),
        }
    };
    let armor_head_color = color_armor_head(s);
    let skin_head_color = body_tint(s, s.light_head, s.skin_color);
    let head_color = if head > 0 && crate::id_tables::head_uses_skin_color(head) {
        skin_head_color
    } else {
        armor_head_color
    };
    // `DrawPlayer_21_Head_GetSpecialHatDrawPosition` (`:2561-2572`): the
    // floored hat anchor (`Position + anchor + helmetOffset + hatOffset *
    // Directions + headgear vector + headVect`, +12 when gravDir is −1).
    let special_hat_pos = |hat: [f32; 2]| -> [f32; 2] {
        let row = (s.body_frame as usize).min(19);
        let vec_y = crate::player::offsets_player_headgear_y(row) * hgrav;
        let mut x = (head_anchor[0] + helmet_offset[0] + hat[0] * hdir).floor();
        let mut y = (head_anchor[1] + helmet_offset[1] + hat[1] * hgrav + vec_y).floor();
        x += 20.0;
        y += 22.4;
        if s.grav_dir == -1.0 {
            y += 12.0;
        }
        [x.floor(), y.floor()]
    };
    if flag4 && hs.full_hair {
        // `:2143-2160`: full 56-px ArmorHead frame, then the normal hair.
        push_head_sprite(
            &mut out,
            PlayerPart::Helmet,
            armor_head_tex(head),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            helmet_head(0.0, 0.0),
            s.head_rotation,
            head_color,
            [40.0, 56.0],
        );
        if !s.invis && !hide_hair {
            push_part_h(
                &mut out,
                PlayerPart::Hair,
                hair_tex,
                |t| flip_uv(hair_uv_height(t, s.body_frame, hair_height), flip),
                hair_pos,
                s.head_rotation,
                body_tint(s, s.light_head_bright, s.hair_color),
                hair_height,
            );
        }
    }
    if flag4 && hs.hat_hair && !s.invis && !hide_hair {
        // `:2162-2167`: the ALT hair strip under a hatHair head.
        push_part_h(
            &mut out,
            PlayerPart::Hair,
            hair_alt_tex,
            |t| flip_uv(hair_uv_height(t, s.body_frame, hair_height), flip),
            hair_pos,
            s.head_rotation,
            body_tint(s, s.light_head_bright, s.hair_color),
            hair_height,
        );
    }
    if flag4 && head == 270 {
        // `:2168-2178`: source width +2 (`Width += 2`) plus the 305 glow.
        let uv270 = |t: &BgTex| {
            let u = player_frame_uv(t, s.body_frame);
            let du = (u[2] - u[0]) / 40.0;
            flip_uv([u[0], u[1], u[2] + du * 2.0, u[3]], flip)
        };
        push_head_sprite(
            &mut out,
            PlayerPart::Helmet,
            armor_head_tex(head),
            uv270,
            helmet_head(0.0, 0.0),
            s.head_rotation,
            armor_head_color,
            [42.0, 56.0],
        );
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetGlow,
            player_glow_tex(a, 305),
            uv270,
            helmet_head(0.0, 0.0),
            s.head_rotation,
            // A07-0084: headGlowColor *= stealth² (`PlayerDrawSet.cs:1596`).
            stealth_color_mul(s, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 150.0 / 255.0]),
            [42.0, 56.0],
        );
    } else if flag4 && head == 282 {
        // `:2179-2203`: the 4-rows-per-frame glow sprite animation + 357 glow.
        let num4 = (s.misc_counter % 36 / 4) as u32;
        let row = (s.body_frame as usize).min(19);
        let mut vy = crate::player::offsets_player_headgear_y(row) - 2.0;
        if s.grav_dir < 0.0 {
            vy = -vy;
        }
        push_head_sprite(
            &mut out,
            PlayerPart::Helmet,
            armor_head_tex(head),
            |t| flip_uv(player_frame_uv(t, num4), flip),
            helmet_head(0.0, vy),
            s.head_rotation,
            armor_head_color,
            [40.0, 56.0],
        );
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetGlow,
            player_glow_tex(a, 357),
            |t| flip_uv(head_frame_uv(t, 0, 0.0, 56.0), flip),
            helmet_head(0.0, vy),
            s.head_rotation,
            // `A07-0082 / PlayerDrawLayers.cs:2200`: `drawinfo.headGlowColor`
            // = `new Color(255, 255, 255, 0) * n`, not a constant white;
            // A07-0084: times stealth² (`PlayerDrawSet.cs:1596`).
            {
                let n = mouse_text_pulse(s);
                stealth_color_mul(s, [n, n, n, 0.0])
            },
            [40.0, 56.0],
        );
    } else if flag4 && flag {
        // `:2204-2233`: the six flag heads crop 8 px (48-px frame) and nudge
        // the frame Y / headVect origin.
        let (dy_px, origin_y, crop) = if s.grav_dir == 1.0 {
            if s.body_frame != 0 { (2.0, -2.0, 48.0) } else { (0.0, 0.0, 48.0) }
        } else if s.body_frame != 0 {
            (2.0, 10.0, 48.0)
        } else {
            (0.0, 0.0, 56.0)
        };
        let pivot = [0.0, HEAD_PIVOT[1] - origin_y];
        let pos = part_pos(s, seat_drop, pivot, s.head_rotation);
        push_head_sprite(
            &mut out,
            PlayerPart::Helmet,
            armor_head_tex(head),
            |t| flip_uv(head_frame_uv(t, s.body_frame, -dy_px, crop), flip),
            [pos[0] + helmet_offset[0], pos[1] + helmet_offset[1] + origin_y],
            s.head_rotation,
            head_color,
            [40.0, crop],
        );
    } else if flag4 && head == 259 {
        // `:2234-2258`: the 27-frame rabbit-order head stack (item 4955).
        if let Some(tex) = armor_head_tex(head) {
            let fh = tex.h / 27.0;
            let origin = [tex.w / 2.0, fh / 2.0];
            let frame = s.rabbit_order_frame.rem_euclid(27);
            let num6 = if s.baby_bird { 1.0 } else { 0.0 };
            let base = special_hat_pos([1.0 + num6 * 2.0, -26.0 - 6.0 * num6]);
            let hat_stacks = s.hat_stacks_4955.clamp(0, 2);
            let num7 = std::f32::consts::PI / 60.0;
            let raw_x = s.origin[0] + 10.0;
            let num8 = (num7 * raw_x) % (std::f32::consts::PI * 2.0);
            for num9 in (0..hat_stacks).rev() {
                let ang = num8 + num7 * num9 as f32;
                let x = -ang.sin() * (num9 as f32 / 30.0) * 2.0
                    - num9 as f32 * 2.0 * hdir;
                let p = [
                    base[0] + x - origin[0],
                    base[1] + (num9 as f32 * -14.0) * hgrav - origin[1],
                ];
                push_head_sprite(
                    &mut out,
                    PlayerPart::Helmet,
                    Some(tex),
                    |t| flip_uv(strip_uv(t, frame, 27), flip),
                    p,
                    s.head_rotation,
                    armor_head_color,
                    [tex.w, fh],
                );
            }
        }
        if !s.invis && !hide_hair {
            push_part_h(
                &mut out,
                PlayerPart::Hair,
                hair_tex,
                |t| flip_uv(hair_uv_height(t, s.body_frame, hair_height), flip),
                hair_pos,
                s.head_rotation,
                body_tint(s, s.light_head_bright, s.hair_color),
                hair_height,
            );
        }
    } else if flag4 && head > 0 && (head as i32) < crate::id_tables::ARMOR_HEAD_COUNT && !flag2 {
        // `:2259-2421`: `!(invis & flag3)` gates the whole normal arm.
        if !(s.invis && flag3) {
            if head == 13 {
                // `:2263-2275`: the stacked hat (item 205) copies.
                let hat_stacks = s.hat_stacks_205.clamp(0, 2);
                let num10 = std::f32::consts::PI / 60.0;
                let raw_x = s.origin[0] + 10.0;
                let num11 = (num10 * raw_x) % (std::f32::consts::PI * 2.0);
                for i in 0..hat_stacks {
                    let ang = num11 + num10 * i as f32;
                    let x = -ang.sin() * (i as f32 / 30.0) * 2.0;
                    push_head_sprite(
                        &mut out,
                        PlayerPart::Helmet,
                        armor_head_tex(head),
                        |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                        helmet_head(x, -(4 * i) as f32),
                        s.head_rotation,
                        armor_head_color,
                        [40.0, 56.0],
                    );
                }
            } else if head == 265 {
                // `:2276-2313`: the 6-frame rabbit-order hat stack (item 5004).
                if let Some(tex) = armor_head_tex(head) {
                    let fh = tex.h / 6.0;
                    let origin = [tex.w / 2.0, fh / 2.0];
                    let base = special_hat_pos([0.0, -9.0]);
                    let hat_stacks = s.hat_stacks_5004.clamp(0, 2);
                    let num13 = std::f32::consts::PI / 60.0;
                    let raw_x = s.origin[0] + 10.0;
                    let num14 = (num13 * raw_x) % (std::f32::consts::PI * 2.0);
                    let num15 = hat_stacks * 4 + 2;
                    let mut num16 = 0;
                    let flag6 = (s.global_time + 180.0) % 600.0 < 60.0;
                    for num17 in (0..num15).rev() {
                        let (frame, num18) = if num17 == num15 - 1 {
                            (0, 2)
                        } else if num17 == 0 {
                            (5, 0)
                        } else {
                            let f = 1 + (num16 % 4);
                            num16 += 1;
                            (f, 0)
                        };
                        if frame == 3 && flag6 {
                            continue;
                        }
                        let ang = num14 + num13 * num17 as f32;
                        let x2 = -ang.sin() * (num17 as f32 / 10.0) * 4.0
                            - num17 as f32 * 0.1 * hdir;
                        let p = [
                            base[0] + x2 - origin[0],
                            base[1] + (num17 as f32 * -4.0 + num18 as f32) * hgrav
                                - origin[1],
                        ];
                        push_head_sprite(
                            &mut out,
                            PlayerPart::Helmet,
                            Some(tex),
                            |t| flip_uv(strip_uv(t, frame, 6), flip),
                            p,
                            s.head_rotation,
                            armor_head_color,
                            [tex.w, fh],
                        );
                    }
                }
            } else {
                // `:2314-2419`: the generic head — 52-px crop, UseSkinColor,
                // 288 Extra[284], 292 Extra[300], 109 Extra[276], glow masks
                // and the 211 glow copies.
                let hv_shift = if s.grav_dir == 1.0 { 0.0 } else { 4.0 };
                let pivot = [0.0, HEAD_PIVOT[1] + if s.grav_dir == 1.0 { 0.0 } else { -4.0 }];
                let pos = part_pos(s, seat_drop, pivot, s.head_rotation);
                let pos = [
                    pos[0] + helmet_offset[0],
                    pos[1] + helmet_offset[1] + hv_shift,
                ];
                let color3 = if crate::id_tables::head_uses_skin_color(head) {
                    skin_head_color
                } else {
                    armor_head_color
                };
                let mut value3 = armor_head_tex(head);
                if s.mount.map_or(false, |m| m.id == 54) && head == 288 {
                    value3 = a.extra_284;
                }
                push_head_sprite(
                    &mut out,
                    PlayerPart::Helmet,
                    value3,
                    |t| flip_uv(head_frame_uv(t, s.body_frame, 0.0, 52.0), flip),
                    pos,
                    s.head_rotation,
                    color3,
                    [40.0, 52.0],
                );
                if head == 292 {
                    push_head_sprite(
                        &mut out,
                        PlayerPart::HelmetOverlay,
                        a.extra_300,
                        |t| flip_uv(head_frame_uv(t, s.body_frame, 0.0, 52.0), flip),
                        pos,
                        s.head_rotation,
                        skin_head_color,
                        [40.0, 52.0],
                    );
                }
                if head == 109 {
                    push_head_sprite(
                        &mut out,
                        PlayerPart::HelmetOverlayNoDye,
                        a.extra_276,
                        |t| flip_uv(head_frame_uv(t, s.body_frame, 0.0, 52.0), flip),
                        pos,
                        s.head_rotation,
                        color3,
                        [40.0, 52.0],
                    );
                }
                let (glow_id, glow_color) = head_glow_info(s);
                if glow_id == 309 {
                    // `A07-0083 / PlayerDrawLayers.cs:2359-2388`: head 271's
                    // `GlowMask[309]` TV screen — `Frame(6, 4, screen, frameY,
                    // -2)` (6 columns, 4 rows, width −2) shifted by the
                    // headgear `(0, Y−2)` vector, with the `screen == 5` eye
                    // frame override.
                    let screen = s.tv_screen;
                    if screen != 0 {
                        let row = s.body_frame as usize;
                        let row = if row >= 20 { 0 } else { row };
                        let v5y = (crate::player::offsets_player_headgear_y(row) - 2.0)
                            * if grav_flip { -1.0 } else { 1.0 };
                        let frame_y = if screen == 5 {
                            if s.eye_frame > 0 { 2 } else { 0 }
                        } else {
                            (s.misc_counter % 20 / 5) as i32
                        };
                        if let Some(t) = player_glow_tex(a, 309) {
                            let cw = (t.w as i32 / 6) as f32;
                            let ch = (t.h as i32 / 4) as f32;
                            let w = cw - 2.0;
                            let sx = cw * screen as f32;
                            let sy = ch * frame_y as f32;
                            push_head_sprite(
                                &mut out,
                                PlayerPart::HelmetGlow,
                                Some(t),
                                |t| flip_uv(sheet_px_uv(t, sx, sy, w, ch), flip),
                                [pos[0], pos[1] + v5y],
                                s.head_rotation,
                                glow_color,
                                [w, ch],
                            );
                        }
                    }
                } else if glow_id != -1 {
                    let copies = if glow_id == 273 { 2 } else { 1 };
                    for _ in 0..copies {
                        push_head_sprite(
                            &mut out,
                            PlayerPart::HelmetGlow,
                            player_glow_tex(a, glow_id as u16),
                            |t| flip_uv(head_frame_uv(t, s.body_frame, 0.0, 52.0), flip),
                            pos,
                            s.head_rotation,
                            glow_color,
                            [40.0, 52.0],
                        );
                    }
                }
                if head == 211 {
                    // `PlayerDrawLayers.cs:2405-2418`: four `GlowMask[241]`
                    // copies jittered by the seeded `Utils.RandomInt` stream
                    // (`seed = miscCounter / 4 + 100`).
                    let glow_color = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 0.0];
                    let mut seed = (s.misc_counter / 4 + 100) as u64;
                    for _ in 0..4 {
                        let dx = tr_core::flame::random_int(&mut seed, -10, 11) as f32 * 0.2;
                        let dy = tr_core::flame::random_int(&mut seed, -14, 1) as f32 * 0.15;
                        push_head_sprite(
                            &mut out,
                            PlayerPart::HelmetGlow,
                            player_glow_tex(a, 241),
                            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                            helmet_head(dx, dy),
                            s.head_rotation,
                            glow_color,
                            [40.0, 56.0],
                        );
                    }
                }
            }
        }
    } else if flag4
        && !s.invis
        && !hide_hair
        && (s.face < 0
            || !crate::id_tables::FACE_PREVENT_HAIR_DRAW.contains(&(s.face as i32)))
    {
        // `:2422-2427`: the normal hair arm (head 28 or no headgear).
        push_part_h(
            &mut out,
            PlayerPart::Hair,
            hair_tex,
            |t| flip_uv(hair_uv_height(t, s.body_frame, hair_height), flip),
            hair_pos,
            s.head_rotation,
            body_tint(s, s.light_head_bright, s.hair_color),
            hair_height,
        );
    }
    if flag4 && head == 205 {
        // `:2445-2451`: the 205 robe hood Extra[77], `colorHead`/skin dye.
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetOverlay,
            a.extra_77,
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            helmet_head(0.0, 0.0),
            s.head_rotation,
            skin_head_color,
            [40.0, 56.0],
        );
    }
    if flag4 && head == 214 && !s.invis {
        // `:2452-2471`: the helmet fade Extra[90], frame row 0.
        let num22 = s.misc_counter as f32 / 300.0;
        let c200 = [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 0.0];
        let transparent = [0.0, 0.0, 0.0, 0.0];
        let mut color = [0.0, 0.0, 0.0, 0.0];
        if num22 >= 0.8 {
            let t = ((num22 - 0.8) / (0.9 - 0.8)).clamp(0.0, 1.0);
            color = lerp4(transparent, c200, t);
        }
        if num22 >= 0.9 {
            let t = ((num22 - 1.0) / (0.9 - 1.0)).clamp(0.0, 1.0);
            color = lerp4(transparent, c200, t);
        }
        for ch in &mut color {
            *ch *= draw_stealth(s);
        }
        let row = (s.body_frame as usize).min(19);
        let og_y = crate::player::offsets_player_headgear_y(row);
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetOverlayNoDye,
            a.extra_90,
            |t| flip_uv(head_frame_uv(t, 0, 0.0, 56.0), flip),
            helmet_head(0.0, -og_y),
            s.head_rotation,
            color,
            [40.0, 56.0],
        );
    }
    if flag4 && head == 137 {
        // `:2472-2486`: the JackHat plus its 7 flame copies (the port has no
        // itemFlamePos table, so the offsets are zero).
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetOverlayNoDye,
            a.jack_hat,
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            helmet_head(0.0, 0.0),
            s.head_rotation,
            [1.0, 1.0, 1.0, 1.0],
            [40.0, 56.0],
        );
        for l in 0..7i32 {
            let v = (110 - l * 10) as f32 / 255.0;
            push_head_sprite(
                &mut out,
                PlayerPart::HelmetOverlayNoDye,
                a.jack_hat,
                |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                helmet_head(0.0, 0.0),
                s.head_rotation,
                [v, v, v, v],
                [40.0, 56.0],
            );
        }
    }
    if s.baby_bird {
        // `:2487-2513`: the baby-bird Extra[100] overlay.
        let mut pos2 = [0.0f32, 0.0];
        match s.mount.map_or(-1, |m| m.id) {
            52 => pos2 = [0.0, 6.0 * hgrav],
            54 => {
                let m = mount_head_offset(s);
                pos2 = [m[0] - 2.0 * hdir, m[1] + 2.0 * hgrav];
            }
            _ => {}
        }
        let row = (s.body_frame as usize).min(19);
        let og_y = crate::player::offsets_player_headgear_y(row) * hgrav;
        push_head_sprite(
            &mut out,
            PlayerPart::HelmetOverlayNoDye,
            a.extra_100,
            |t| flip_uv(head_frame_uv(t, 0, 0.0, 56.0), flip),
            [head_anchor[0] + pos2[0], head_anchor[1] + pos2[1] + og_y],
            s.head_rotation,
            armor_head_color,
            [40.0, 56.0],
        );
    }
    // `DrawPlayer_21_Head` (`PlayerDrawLayers.cs:2428-2444`): the beard layer.
    //   bool flag7 = head < 0 || !ArmorIDs.Head.Sets.PreventBeardDraw[head];
    //   if (mount.Active && mount.Type == 54) flag7 = true;
    //   if ((beard > 0) & flag7) draws AccBeard[beard] at the head anchor +
    //   GetBeardDrawOffset() + mount head offset, bodyFrame, colorArmorHead
    //   (colorHair for UseHairColor beards), shader cBeard.
    let beard_ok = s.head_armor < 0
        || !crate::id_tables::prevent_beard_draw(s.head_armor)
        || s.mount.map_or(false, |m| m.id == 54);
    if s.beard > 0 && beard_ok {
        // `Player.GetBeardOffsetAddonFromHelmet` (`Player.cs:4834-4852`):
        // heads 165 (+8 px) and 146/148/150/152 (+2 px) shift the beard
        // along `Directions.X`.
        let helmet_add = match s.head_armor {
            165 => 8.0,
            146 | 148 | 150 | 152 => 2.0,
            _ => 0.0,
        } * hdir;
        // C0452 / `Player.GetBeardOffsetAddonFromMount` (`Player.cs:4854-4874`):
        // the Velociraptor (mount 54) adds `(8, 4) * Directions` for beards
        // 1..=4, plus the per-frame sub-nudges: Frame 6 adds `(0, 2)` and
        // Frame 7 adds `(-2, 4)` (all `* Directions`).
        let mount_add = if let Some(m) = s.mount {
            if m.id == 54 && (1..=4).contains(&s.beard) {
                let mut add = [8.0 * hdir, 4.0 * hgrav];
                if m.frame == 6 {
                    add[1] += 2.0 * hgrav;
                } else if m.frame == 7 {
                    add[0] += -2.0 * hdir;
                    add[1] += 4.0 * hgrav;
                }
                add
            } else {
                [0.0, 0.0]
            }
        } else {
            [0.0, 0.0]
        };
        let beard_color = if crate::id_tables::beard_uses_hair_color(s.beard) {
            body_tint(s, s.light_head_bright, s.hair_color)
        } else {
            armor_head_color
        };
        push_part(
            &mut out,
            PlayerPart::Beard,
            a.acc_beard.get(s.beard as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [
                head_anchor[0] + helmet_add + mount_add[0] + mount_pos[0],
                head_anchor[1] + mount_add[1] + mount_pos[1],
            ],
            s.head_rotation,
            beard_color,
        );
    }
    // `:216` 21_1_Magiluminescence — after the head, before 22_FaceAcc.
    if let Some(mag) = magilum_layer(s, a) {
        out.push(mag);
    }
    // `DrawPlayer_GetMountOffsetForFaceAcc` (`PlayerDrawLayers.cs:2775-2801`):
    // mount 52 offsets by `(28, -2) * Directions`; mounts 54/55/56/61 add
    // `ApplyHeadOffsetFromMount - GetHelmetOffsetAddonFromMount` (the addon is
    // mount-54 only, so zero elsewhere). `isVelociraptor` is mount 54; with a
    // Rock Golem head (241) the addon is added back on the Velociraptor
    // (`:2812-2815`, `:2832-2835`, `:2852-2854`).
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let face_is_velociraptor = s.mount.map_or(false, |m| m.id == 54);
    let mount_addon = |head: i16| -> [f32; 2] {
        match head {
            13 | 15 | 16 | 59 | 60 | 63 | 64 | 81 | 126 | 231 | 279 => [0.0, -2.0 * grav],
            2 | 5 | 10 | 12 | 25 | 84 | 85 | 116 | 117 | 138 | 141 | 143 | 160 | 178 | 183 | 191
            | 194 | 197 | 217 | 218 | 233 | 245 | 265 | 274 | 277 => [-2.0 * dir, 0.0],
            163 | 228 | 229 | 235 => [-2.0 * dir, 2.0 * grav],
            222 | 242 | 243 | 244 => [0.0, 2.0 * grav],
            73 | 91 | 227 | 280 => [-2.0 * dir, -2.0 * grav],
            195 => [-4.0 * dir, -2.0 * grav],
            241 => [-4.0 * dir, -14.0 * grav],
            272 => [-4.0 * dir, 4.0 * grav],
            203 => [0.0, -4.0 * grav],
            267 => [-2.0 * dir, -4.0 * grav],
            _ => [0.0, 0.0],
        }
    };
    let face_mount_vec = match s.mount.map(|m| m.id) {
        Some(52) => [28.0 * dir, -2.0 * grav],
        Some(54) => {
            let addon = mount_addon(s.head_armor);
            [mount_pos[0] - addon[0], mount_pos[1] - addon[1]]
        }
        Some(55 | 56 | 61) => mount_pos,
        _ => [0.0, 0.0],
    };
    let face_extra_addon = if face_is_velociraptor && s.head_armor == 241 {
        mount_addon(s.head_armor)
    } else {
        [0.0, 0.0]
    };
    // `DrawPlayer_22_FaceAcc` (`PlayerDrawLayers.cs:2803-2885`): the normal
    // face accessory over the head, tinted `colorArmorHead`, cFace. The
    // gate is `face > 0 && face < ArmorIDs.Face.Count`, and it skips the
    // `DrawInFaceUnderHairLayer` slots (`:2809`) plus `face 23` on head 287;
    // the pixel nudges of `GetFaceDrawOffset` (`Player.cs:4552-4652`) are
    // applied in `face_pos`.
    if s.face > 0
        && (s.face as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !face_draws_under_hair(s.face)
        && (!mount_head || crate::id_tables::can_draw_face_on_velociraptor(s.face))
        && (s.face != 23 || s.head_armor != 287)
    {
        let fp = face_pos(s, seat_drop);
        push_part(
            &mut out,
            PlayerPart::FaceAcc,
            a.acc_face.get(s.face as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [
                fp[0] + face_mount_vec[0] + face_extra_addon[0],
                fp[1] + face_mount_vec[1] + face_extra_addon[1],
            ],
            s.head_rotation,
            color_armor_head(s),
        );
    }
    // `:2820-2828` — the face mask the head layer does NOT own; a
    // `PreventFaceMaskDraw` head skips it here too.
    if s.face_mask > 0
        && (s.face_mask as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !crate::id_tables::draw_face_mask_under_head(s.head_armor)
        && !crate::id_tables::prevent_face_mask_draw(s.head_armor)
        && (!mount_head || crate::id_tables::can_draw_face_on_velociraptor(s.face_mask))
    {
        let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
        let off = face_draw_offset(s.face_mask, s.head_armor, s.facing, s.grav_dir);
        push_part(
            &mut out,
            PlayerPart::FaceMask,
            a.acc_face.get(s.face_mask as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [
                base[0] + off[0] + helmet_off[0] + face_mount_vec[0] + face_extra_addon[0],
                base[1] + off[1] + helmet_off[1] + face_mount_vec[1] + face_extra_addon[1],
            ],
            s.head_rotation,
            color_armor_head(s),
        );
    }
    // `PlayerDrawLayers.cs:2840-2859` — the face-flower accessory
    // (`Player.faceFlower`, slots 1/6/8/9 = `DrawInFaceFlowerLayer`). Same
    // anchor/offset shape as the mask arm (the C# adds `helmetOffset`), with
    // its own `cFaceFlower` shader; the `PreventFaceFlowerDraw` heads
    // (`ArmorIDs.cs:22` = 92/275) skip it.
    if s.face_flower > 0
        && (s.face_flower as i32) < crate::id_tables::ARMOR_FACE_COUNT
        && !crate::id_tables::prevent_face_flower_draw(s.head_armor)
        && (!mount_head || crate::id_tables::can_draw_face_on_velociraptor(s.face_flower))
    {
        let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
        let off = face_draw_offset(s.face_flower, s.head_armor, s.facing, s.grav_dir);
        push_part(
            &mut out,
            PlayerPart::FaceFlower,
            a.acc_face.get(s.face_flower as usize).copied().flatten(),
            |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
            [
                base[0] + off[0] + helmet_off[0] + face_mount_vec[0] + face_extra_addon[0],
                base[1] + off[1] + helmet_off[1] + face_mount_vec[1] + face_extra_addon[1],
            ],
            s.head_rotation,
            color_armor_head(s),
        );
    }
    // `PlayerDrawLayers.cs:2860-2870`: the Unicorn Horn overlay (`Extra[143]`,
    // `cUnicornHorn`) rides the 22_FaceAcc mount vector plus the rock-golem
    // head addon on the Velociraptor.
    if s.has_unicorn_horn {
        if let Some(tex) = a.extra_143 {
            let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
            push_part(
                &mut out,
                PlayerPart::UnicornHorn,
                Some(tex),
                |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                [
                    base[0] + face_mount_vec[0] + face_extra_addon[0],
                    base[1] + face_mount_vec[1] + face_extra_addon[1],
                ],
                0.0,
                color_armor_head(s),
            );
        }
    }
    // `PlayerDrawLayers.cs:2871-2884`: the Angel Halo (`AccFace[7]`), tinted
    // `GetImmuneAlphaPure((200,200,200,150), shadow) * stealth`, `cAngelHalo`;
    // the rock-golem addon also adds `(-4,-14) * Directions`.
    if s.has_angel_halo {
        let mut extra = face_extra_addon;
        if face_is_velociraptor && s.head_armor == 241 {
            extra[0] += -4.0 * dir;
            extra[1] += -14.0 * grav;
        }
        if let Some(tex) = a.acc_face[7] {
            let k = draw_stealth(s);
            let base = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
            push_part(
                &mut out,
                PlayerPart::AngelHalo,
                Some(tex),
                |t| flip_uv(player_frame_uv(t, s.body_frame), flip),
                [
                    base[0] + face_mount_vec[0] + extra[0],
                    base[1] + face_mount_vec[1] + extra[1],
                ],
                0.0,
                [
                    200.0 / 255.0 * k,
                    200.0 / 255.0 * k,
                    200.0 / 255.0 * k,
                    150.0 / 255.0 * k,
                ],
            );
        }
    }
    // `PlayerDrawSet.cs:1699-1736`: every player DrawData carries
    // `playerEffect = FlipVertically` when `gravDir != 1` — mirror the body
    // stack's source rects vertically (horizontal already applied per layer).
    if grav_flip {
        for l in &mut out {
            l.uv = flip_uv_v(l.uv, true);
        }
    }
    out
}

/// `PlayerDrawSet.cs:375-376`: `missingHand` — the body slots whose front hand
/// is the separate `Players[skinVar, 9]` sheet (the list is one long
/// `drawPlayer.body == N || ...` chain; sorted here, duplicates dropped).
fn missing_hand_for_body(body: i16) -> bool {
    matches!(
        body,
        10 | 11 | 12 | 13 | 14 | 15 | 16 | 20 | 36 | 38 | 39 | 40 | 41 | 42 | 43 | 44 | 45
            | 50 | 52 | 53 | 57 | 58 | 59 | 60 | 61 | 62 | 63 | 64 | 68 | 74 | 76 | 77 | 78
            | 81 | 85 | 86 | 87 | 88 | 98 | 99 | 100 | 103 | 104 | 165 | 166 | 167 | 168 | 169
            | 171 | 180 | 181 | 182 | 183 | 184 | 185 | 186 | 187 | 188 | 189 | 191 | 192 | 196
            | 197 | 198 | 199 | 202 | 203 | 209 | 210 | 211 | 213
    )
}

/// One arm composite pass: skin(7) + sleeve(13) + shirt(6) at one cell
/// (`PlayerDrawLayers.cs:3661-3706`, `Players[8]` skipped — no starter colour).
/// `cell`/`rotation` come from `update_composite_arm`; a rotation pivots the
/// sprite around `center + composite_pivot` (XNA rotates around the draw
/// origin — `pos = pivot − R·(size/2 + offset)`; at rotation 0 this collapses
/// to the plain top-left, so disabled arms render exactly as before).
fn arm_stack(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    base: PlayerPart,
    cell: (u32, u32),
    rotation: f32,
    pivot_offset: [f32; 2],
) -> Vec<LayerSprite> {
    let flip = s.facing < 0.0;
    let grav_flip = s.grav_dir < 0.0;
    let shift =
        headgear_composite_shift(s.body_frame) * if grav_flip { -1.0 } else { 1.0 } + seat_drop(s);
    let shoulder = base == PlayerPart::FrontShoulderSkin;
    // `PlayerDrawSet.cs:2037-2042`: a female player's shoulder cell is two
    // rows down; the arm cells keep their row.
    let cell = if shoulder && s.female {
        (cell.0, cell.1 + 2)
    } else {
        cell
    };
    // The armor arm/shoulder cell rides the skin piece (`PlayerDrawLayers.cs:
    // 3661-3706` armor branch); the sleeve and shirt are armor-only skips.
    // Both front armor pieces sit behind `!invis || IsArmorDrawnWhenInvisible(body)`
    // (`:3719`).
    let armor_tex = if s.body_armor > 0 && armor_drawn_when_invisible(s.body_armor, s.invis) {
        a.armor_body.get(s.body_armor as usize).copied().flatten()
    } else {
        None
    };
    // `PlayerDrawLayers.cs:3795`: the no-armor SHOULDER under-shirt/sleeve/
    // shirt trio is skipped with `hideCompositeShoulders` (the arm trio at
    // `:3822-3824` is not).
    let hide_shoulder =
        shoulder && hide_composite_shoulders_with(s.body_frame, s.body_armor, s.coat, s.front_acc);
    let mut out = Vec::with_capacity(6);
    for (part, tex, color) in [
        (
            base,
            // `DrawPlayer_28_ArmOverItemComposite`'s armor branch
            // (`PlayerDrawLayers.cs:3600-3661`) paints the skin arm
            // (`Players[7]` at the ARM frame, `:3611` - drawn because
            // `missingArm` is true for every body id but 83, `PlayerDrawSet.cs:
            // 377-384`) and the hand (`Players[9]`, `:3618`), but never a skin
            // piece at the SHOULDER frame: the shoulder skin
            // (`Players[7]` at `compFrontShoulderFrame`) only exists in the
            // no-armor branch (`:3670`). Under a chest armor the shoulder
            // slot carries the armor piece alone - the pre-fix draw kept the
            // skin, so a bare shoulder stripe showed through the armor.
            // `PlayerDrawLayers.cs:3716-3739`: under a chest armor the
            // `Players[7]` skin arm is drawn only in the front-arm iteration,
            // gated on `!invis`, `!hidesTopSkin` (`flag2`,
            // `PlayerDrawSet.cs:1795`) and `missingArm` (`PlayerDrawSet.cs:
            // 377-385`, false only for body 83). The no-armor branch
            // (`:3782-3820`) keeps the same `!invis && !hidesTopSkin` gate.
            if s.invis
                || (shoulder && s.body_armor > 0)
                || (s.body_armor > 0
                    && (s.body_armor == 83
                        || crate::id_tables::hides_top_skin(s.body_armor)))
            {
                None
            } else {
                a.arm
            },
            body_tint(s, s.light, s.skin_color),
        ),
        (
            // `PlayerDrawLayers.cs:3651`/`:3735` — the `Players[9]` hand under
            // `missingHand` (the arm stack only, never the shoulder pass). It
            // uses the same cell/rotation/nudge as the skin arm and the same
            // `skinDyePacked` shader, so it carries the `FrontArmSkin` identity.
            PlayerPart::FrontArmSkin,
            if shoulder || s.invis || !missing_hand_for_body(s.body_armor) {
                None
            } else {
                a.arm_hand
            },
            body_tint(s, s.light, s.skin_color),
        ),
        (
            if shoulder {
                PlayerPart::FrontShoulderArmor
            } else {
                PlayerPart::FrontArmArmor
            },
            // The shoulder piece is skipped when `hideCompositeShoulders` is
            // raised (`PlayerDrawLayers.cs:3624`).
            if hide_shoulder { None } else { armor_tex },
            color_armor_body(s),
        ),
        (
            if shoulder {
                PlayerPart::FrontShoulderUnder
            } else {
                PlayerPart::FrontArmUnder
            },
            // `:3782`: the whole no-armor under/sleeve/shirt branch is
            // `else if (!drawinfo.drawPlayer.invis)`.
            if s.invis || s.body_armor > 0 || hide_shoulder {
                None
            } else {
                a.under_arm
            },
            body_tint(s, s.light, s.under_shirt_color),
        ),
        (
            if shoulder {
                PlayerPart::FrontShoulderSleeve
            } else {
                PlayerPart::FrontSleeve
            },
            if s.invis || s.body_armor > 0 || hide_shoulder {
                None
            } else {
                a.arm_shirt
            },
            body_tint(s, s.light, s.shirt_color),
        ),
        (
            if shoulder {
                PlayerPart::FrontShoulderShirt
            } else {
                PlayerPart::FrontShirt
            },
            if s.invis || s.body_armor > 0 || hide_shoulder {
                None
            } else {
                a.shirt
            },
            body_tint(s, s.light, s.shirt_color),
        ),
    ] {
        let Some(tex) = tex else { continue };
        let pos = part_pos(s, shift, pivot_offset, rotation);
        if matches!(
            part,
            PlayerPart::FrontShoulderArmor | PlayerPart::FrontArmArmor
        ) {
            let body_index =
                if matches!(part, PlayerPart::FrontShoulderCoat | PlayerPart::FrontArmCoat) {
                    s.coat
                } else {
                    s.body_armor
                };
            push_composite_armor_piece(
                &mut out,
                s,
                a,
                part,
                Some(tex),
                cell,
                pos,
                rotation,
                false,
                !shoulder,
                body_index,
                flip,
                grav_flip,
            );
        } else {
            out.push(LayerSprite {
                part,
                pos,
                size: [40.0, 56.0],
                uv: flip_uv_v(flip_uv(player_cell_uv(&tex, cell.0, cell.1), flip), grav_flip),
                color,
                rotation,
                dye: 0,
            });
        }
        // `PlayerDrawLayers.cs:3747-3762` / `:3770-3777`: body 71 draws the
        // `Extra[277]` companion on the front shoulder and front arm (shader
        // 0); with legs 60 the front shoulder also draws `Extra[275]` with
        // `shader = cLegs`.
        if part == PlayerPart::FrontShoulderArmor && s.body_armor == 71 {
            if let Some(extra) = a.extra_277 {
                out.push(LayerSprite {
                    part: PlayerPart::Body71Extra,
                    pos,
                    size: [40.0, 56.0],
                    uv: flip_uv_v(flip_uv(player_cell_uv(&extra, cell.0, cell.1), flip), grav_flip),
                    color: color_armor_body(s),
                    rotation,
                    dye: 0,
                });
            }
            if s.leg_armor == 60 {
                if let Some(extra) = a.extra_275 {
                    out.push(LayerSprite {
                        part: PlayerPart::Body71LegsExtra,
                        pos,
                        size: [40.0, 56.0],
                        uv: flip_uv_v(flip_uv(player_cell_uv(&extra, cell.0, cell.1), flip), grav_flip),
                        color: color_armor_body(s),
                        rotation,
                        dye: 0,
                    });
                }
            }
        }
        if part == PlayerPart::FrontArmArmor && s.body_armor == 71 {
            if let Some(extra) = a.extra_277 {
                out.push(LayerSprite {
                    part: PlayerPart::Body71Extra,
                    pos,
                    size: [40.0, 56.0],
                    uv: flip_uv_v(flip_uv(player_cell_uv(&extra, cell.0, cell.1), flip), grav_flip),
                    color: color_armor_body(s),
                    rotation,
                    dye: 0,
                });
            }
        }
    }
    // A07-0091 / `PlayerDrawLayers.cs:3800-3810`: the no-armor shoulder pass
    // draws head 269's Extra[214] + GlowMask[308] inside the
    // `!hideCompositeShoulders` block after the shirt trio.
    if shoulder && s.body_armor <= 0 && !s.invis && !hide_shoulder {
        push_head_269_shoulder(&mut out, s, a, grav_flip);
    }
    out
}

/// The front-arm layer of `DrawPlayer_28_ArmOverItemComposite`'s no-armor
/// branch (`PlayerDrawLayers.cs:3661-3706`): the arm and shoulder stacks, arm
/// first when `compShoulderOverFrontArm` (default true), shoulder first
/// otherwise.
pub(crate) fn front_arm_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    // `28_ArmOverItemComposite`: the arm stack rotates by
    // `compositeFrontArm.rotation` around the front pivot; the shoulder stack
    // keeps the plain body rotation.
    let (cell, rotation) = update_composite_arm(s.front_arm, s.body_frame, false);
    let mut arm = arm_stack(
        s,
        a,
        PlayerPart::FrontArmSkin,
        cell,
        rotation,
        composite_pivot(false, s.facing, s.grav_dir),
    );
    // `PlayerDrawLayers.cs:3604-3608`: an enabled composite front arm (column
    // 7) shifts the arm stack one pixel towards the facing and one down
    // (`vector += (+/-1, +/-1)`); the shoulder keeps its own anchor, built
    // before the nudge.
    if cell.0 >= 7 {
        // `PlayerDrawLayers.cs:3708`: the Y nudge follows `FlipVertically`
        // (set exactly when `gravDir == -1`, `PlayerDrawSet.cs:1718-1728`).
        let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
        for sprite in arm.iter_mut() {
            sprite.pos[0] += s.facing;
            sprite.pos[1] += grav;
        }
    }
    let shoulder = arm_stack(
        s,
        a,
        PlayerPart::FrontShoulderSkin,
        FRONT_SHOULDER_CELL,
        0.0,
        composite_pivot(false, s.facing, s.grav_dir),
    );
    // `PlayerDrawSet.cs:2026-2027`: the per-body front shoulder offset table
    // multiplied by `direction`.
    let shoulder_off = front_shoulder_offset_x(s.body_armor, s.body_frame as i32) * s.facing;
    let mut shoulder = shoulder;
    if shoulder_off != 0.0 {
        for sp in &mut shoulder {
            sp.pos[0] += shoulder_off;
        }
    }
    let shoulder_over = shoulder_over_front_arm_for(s.body_frame, s.body_armor);
    let mut out = Vec::with_capacity(9);
    if shoulder_over {
        out.extend(arm);
        out.extend(shoulder);
    } else {
        out.extend(shoulder);
        out.extend(arm);
    }
    // `PlayerDrawLayers.cs:3828-3848`: the carried coat's composite pieces
    // draw AFTER both body passes (arm/shoulder order follows
    // `compShoulderOverFrontArm`), the shoulder one gated by
    // `hideCompositeShoulders`.
    let coat_tex = if s.coat > 0
        && (s.coat as i32) < crate::id_tables::ARMOR_BODY_COUNT
        && armor_drawn_when_invisible(s.coat, s.invis)
    {
        a.armor_body.get(s.coat as usize).copied().flatten()
    } else {
        None
    };
    if let Some(tex) = coat_tex {
        let flip = s.facing < 0.0;
        let grav_flip = s.grav_dir < 0.0;
        let shift = headgear_composite_shift(s.body_frame) * if grav_flip { -1.0 } else { 1.0 }
            + seat_drop(s);
        let pivot = composite_pivot(false, s.facing, s.grav_dir);
        let mut arm_pos = part_pos(s, shift, pivot, rotation);
        if cell.0 >= 7 {
            arm_pos[0] += s.facing;
            arm_pos[1] += if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
        }
        let mut shoulder_pos = part_pos(s, shift, pivot, 0.0);
        shoulder_pos[0] += shoulder_off;
        let shoulder_cell = if s.female {
            (FRONT_SHOULDER_CELL.0, FRONT_SHOULDER_CELL.1 + 2)
        } else {
            FRONT_SHOULDER_CELL
        };
        let hide_shoulders =
            hide_composite_shoulders_with(s.body_frame, s.body_armor, s.coat, s.front_acc);
        let push_shoulder = |out: &mut Vec<LayerSprite>| {
            if !hide_shoulders {
                push_composite_armor_piece(
                    out,
                    s,
                    a,
                    PlayerPart::FrontShoulderCoat,
                    Some(tex),
                    shoulder_cell,
                    shoulder_pos,
                    0.0,
                    false,
                    false,
                    s.coat,
                    flip,
                    grav_flip,
                );
            }
        };
        let push_arm = |out: &mut Vec<LayerSprite>| {
            push_composite_armor_piece(
                out,
                s,
                a,
                PlayerPart::FrontArmCoat,
                Some(tex),
                cell,
                arm_pos,
                rotation,
                false,
                true,
                s.coat,
                flip,
                grav_flip,
            );
        };
        if shoulder_over {
            push_arm(&mut out);
            push_shoulder(&mut out);
        } else {
            push_shoulder(&mut out);
            push_arm(&mut out);
        }
    }
    // `PlayerDrawLayers.cs:3849-3856`: `AccHandsOnComposite` draws for every
    // valid handon (`usesCompositeFrontHandAcc` gates only the legacy
    // `29_OnhandAcc`, `:3861`). Closes the front arm stack at
    // `compFrontArmFrame`.
    if s.hand_on > 0 && (s.hand_on as i32) < crate::id_tables::ARMOR_HANDON_COUNT {
        let hand = a
            .acc_hand_on_composite
            .get(s.hand_on as usize)
            .copied()
            .flatten();
        if let Some(tex) = hand {
            let flip = s.facing < 0.0;
            let grav_flip = s.grav_dir < 0.0;
            let shift = headgear_composite_shift(s.body_frame) * if grav_flip { -1.0 } else { 1.0 }
                + seat_drop(s);
            let pivot = composite_pivot(false, s.facing, s.grav_dir);
            let mut arm_pos = part_pos(s, shift, pivot, rotation);
            if cell.0 >= 7 {
                arm_pos[0] += s.facing;
                arm_pos[1] += if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
            }
            out.push(LayerSprite {
                part: PlayerPart::HandOnAcc,
                pos: arm_pos,
                size: [40.0, 56.0],
                uv: flip_uv_v(flip_uv(player_cell_uv(&tex, cell.0, cell.1), flip), grav_flip),
                color: color_armor_body(s),
                rotation,
                dye: 0,
            });
        }
    }
    out
}

/// `Player.ItemCheck` useStyle-1 swing rotation (`Player.cs:50848`):
/// `itemRotation = (itemAnimation / itemAnimationMax - 0.5) * (-direction) * 3.5
/// - direction * 0.3`. `itemAnimation` counts down from `itemAnimationMax`, so
/// `remaining` is 1 at the swing start (arm raised behind, `-2.05·dir`) and 0
/// at the end (forward-down, `+1.45·dir`) — a 3.5 rad sweep.
fn item_rotation(remaining: f32, direction: f32) -> f32 {
    (remaining - 0.5) * -direction * 3.5 - direction * 0.3
}

/// The useStyle-1 swing thirds' `itemLocation` — the shared
/// `melee_swing` port of `ItemCheck_ApplyUseStyle`'s generic arm
/// (`Player.cs:50712-50864`, S1-P-i04): the width/height `num` cascades, the
/// per-item nudges (the fishing hammers 2330/2320/2341, the Keybrand 671),
/// the `UsesBetterMeleeItemLocation` offset (the Breaker Blade 426,
/// `ItemID.cs:348`) and the Bladed Glove claw arm (1827,
/// `Main.cs:6793-6795`). The draw feeds the RAW tick counters
/// (`swing_anim_ticks`/`swing_max_ticks`) so the third boundaries compare
/// in double exactly like the C# (`(double)itemAnimation <
/// (double)itemAnimationMax * 0.333`, `:50715/:50746`) — the old f32
/// `remaining < 0.333` compare drifted on the boundary ticks.
/// `mountOffset` is 0 in the draw (no mount Y offset); the `gravDir == -1`
/// mirror (`Player.cs:51568-51572`) is applied by `use_item_placement`.
#[allow(clippy::too_many_arguments)]
fn item_location(
    anim: i32,
    max: i32,
    direction: f32,
    pos_x: f32,
    pos_y: f32,
    frame_w: f32,
    frame_h: f32,
    item_type: i32,
) -> [f32; 2] {
    let dir = if direction < 0.0 { -1 } else { 1 };
    let (loc, _) = crate::melee_swing::swing_item_placement(
        item_type,
        anim,
        max,
        dir,
        1.0,
        [pos_x, pos_y],
        crate::player::WIDTH,
        crate::player::HEIGHT,
        frame_w,
        frame_h,
        0.0,
    );
    loc
}

/// `Player.GetFrontHandPosition` (`Player.cs:51320-51379`): the composite
/// front hand's world position for a stretch + rotation. The stretch picks
/// the arm's reach (Full 10 / ThreeQuarters 8 / Quarter 6 / None 4) and the
/// direction shifts the hand off the shoulder.
fn front_hand_position(
    stretch: CompositeStretch,
    rotation: f32,
    dir: f32,
    mounted_center: [f32; 2],
) -> [f32; 2] {
    let num = rotation + std::f32::consts::FRAC_PI_2;
    let (sin, cos) = num.sin_cos();
    let reach = match stretch {
        CompositeStretch::Full => 10.0,
        CompositeStretch::ThreeQuarters => 8.0,
        CompositeStretch::Quarter => 6.0,
        CompositeStretch::None => 4.0,
    };
    let mut v = [cos * reach, sin * reach];
    // `(0, ±3).RotatedBy(rotation + PI/2)` — the XNA rotation matrix.
    let (rsin, rcos) = num.sin_cos();
    let tilt = if dir < 0.0 { -3.0 } else { 3.0 };
    v[0] += -tilt * rsin;
    v[1] += tilt * rcos;
    if dir < 0.0 {
        v[0] += 4.0;
        v[1] -= 2.0;
    } else {
        v[0] -= 4.0;
        v[1] -= 2.0;
    }
    [mounted_center[0] + v[0], mounted_center[1] + v[1]]
}

/// The composite stretch's item offset table (`Player.cs:51668-51683` for the
/// eat style, `:51724-51739` for the mow style): the `num11`/`num13` anchor
/// distance per stretch (Full 8 / ThreeQuarters 6 / Quarter 4 / None 2).
fn stretch_item_offset(stretch: CompositeStretch) -> f32 {
    match stretch {
        CompositeStretch::Full => 8.0,
        CompositeStretch::ThreeQuarters => 6.0,
        CompositeStretch::Quarter => 4.0,
        CompositeStretch::None => 2.0,
    }
}

/// `ItemCheck_ApplyHoldStyle`'s rest anchors (`Player.cs:50935-51288`): the
/// held item's `itemLocation` + `itemRotation` per hold style. The port's
/// frame: `pos_x`/`pos_y` are `base.position`, `center_x` is
/// `base.Center.X` and `mounted_y` is `MountedCenter.Y` (`position.Y +
/// height/2`, the player's height 42).
fn hold_item_placement(s: &PlayerCompositeState, dir: f32, w: f32, h: f32) -> ([f32; 2], f32) {
    let pos_x = s.origin[0] + 10.0;
    let pos_y = s.origin[1] + 10.0;
    let center_x = s.origin[0] + 20.0;
    let mounted_y = s.origin[1] + 31.0;
    let headgear = headgear_offset(s.body_frame);
    let (mut loc, mut rot) = match s.hold_style {
        // `:50971-51169` (holdStyle 1): the per-item rest anchors. The generic
        // arm is `position + (width/2 + (frame.W/2 + 2)*dir, 24)`; 930/968/
        // 856/fishing rod/food/1304/3002/282-286-3112-4776-5643/3476/3779/
        // 4952/353 override it (`:50977-51152`).
        1 => {
            if s.item_type == 930 {
                // `:50977-50990` + `:51120-51123`.
                ([pos_x + 10.0 - 2.0 * dir, pos_y + 9.0], 0.0)
            } else if s.item_type == 968 {
                // `:51045-51047` + the generic Y.
                ([pos_x + 10.0 + 8.0 * dir, pos_y + 24.0], 0.0)
            } else if s.item_type == 856 {
                // `:51088-51090` + `:51116-51119`.
                ([pos_x + 10.0 + 4.0 * dir, pos_y + 34.0], 0.0)
            } else if s.item_type == 353 {
                // `:51143-51147` (ahead of the food arm).
                ([center_x + 6.0 * dir, mounted_y + 11.0], 0.0)
            } else if crate::sortdata::IS_FOOD.get(s.item_type.max(0) as u16) {
                // `:51148-51152`: `MountedCenter.Y + (int)(frame.Height / 2)`.
                ([center_x + 4.0 * dir, mounted_y + (h as i32 / 2) as f32], 0.0)
            } else if s.item_type == 3476 {
                // `:51128-51132`.
                ([center_x + 14.0 * dir, mounted_y], 0.0)
            } else if s.item_type == 3779 {
                // `:51133-51137`.
                ([center_x + 6.0 * dir, mounted_y + 6.0], 0.0)
            } else if s.item_type == 4952 {
                // `:51138-51142`.
                ([center_x + 2.0 * dir, mounted_y + 26.0], 0.0)
            } else {
                let mut x = pos_x + 10.0 + (w * 0.5 + 2.0) * dir;
                let mut y = pos_y + 24.0;
                if s.item_type == 1304 {
                    // `:51111-51115`.
                    x = pos_x + 10.0 + 6.0 * dir;
                    y += 2.0;
                } else if matches!(
                    s.item_type,
                    282 | 286 | 3112 | 4776 | 5643
                ) {
                    // `:51099-51103`: the `Y += 4f` there is dead - `:51110`
                    // overwrites Y unconditionally after this block. Only the
                    // X nudge survives.
                    x -= 2.0 * dir;
                } else if s.item_type == 3002 {
                    // `:51104-51108`: the `Y += 2f` is overwritten at `:51110`
                    // too; only the X nudge survives.
                    x -= 4.0 * dir;
                } else if s.item_type == 856 {
                    // unreachable (handled above) — kept for the table shape.
                } else if item_fishing_pole(s.item_type) != 0 {
                    // `:51092-51095` + `:51124-51127`.
                    x = pos_x + 10.0 + ((w * 0.18) as i32) as f32 * dir;
                    y += 4.0;
                }
                ([x, y], 0.0)
            }
        }
        // `:51170-51206` (holdStyle 2): the umbrella pair (946/4707 — the only
        // holdStyle-2 items) overrides the generic arm: rotation 0, the item
        // held overhead at `position + (width/2 - 16*dir, 22)` (`:51174-51176`).
        // The generic else (`:51195-51205`) holds it beside the head, turned a
        // quarter (`position + (width/2 + 6*dir, 16)`, `-0.79*dir`).
        // (g67 `01ba6c7a` fold, research/134 R7.)
        2 => {
            if s.item_type == 946 || s.item_type == 4707 {
                ([pos_x + 10.0 - 16.0 * dir, pos_y + 22.0], 0.0)
            } else {
                ([pos_x + 10.0 + 6.0 * dir, pos_y + 16.0], -0.79 * dir)
            }
        }
        // `:51207-51215` (holdStyle 3): the item is centred on the body.
        3 => ([pos_x + 10.0 - dir * 2.0, mounted_y - h * 0.5], 0.0),
        // `:51216-51246` (holdStyle 4, the umbrella): the item rides the
        // `num9` rotation around the body centre.
        4 => {
            let mut rot = 10.0f32.atan2(10.0 * dir) + std::f32::consts::FRAC_PI_4;
            if dir < 0.0 {
                rot += std::f32::consts::FRAC_PI_2;
            }
            let mut num9 = rot - std::f32::consts::FRAC_PI_4 + std::f32::consts::PI;
            if dir > 0.0 {
                num9 += std::f32::consts::FRAC_PI_2;
            }
            let (sin, cos) = (num9 + std::f32::consts::FRAC_PI_2).sin_cos();
            // `:51241`: `itemLocation = MountedCenter.Floor() + vector`.
            (
                [center_x.floor() + cos * 2.0, mounted_y.floor() + sin * 2.0],
                rot,
            )
        }
        // `:51247-51262` (holdStyle 5): the item hangs at the hip.
        5 => ([center_x - 8.0 * dir, pos_y + 40.0 + headgear], 0.0),
        // `:51263-51276` (holdStyle 6): the item is centred on the body.
        6 => ([center_x + 8.0 * dir, pos_y + 40.0 - 2.0 + headgear], 0.0),
        // `:51277-51287` (holdStyle 8): the item hangs at the hip.
        8 => ([center_x + 6.0 * dir, pos_y + 30.0 - 2.0 + headgear], 0.0),
        // The generic arm (the holdStyles the port does not place).
        _ => ([pos_x + 10.0 + (w * 0.5 + 2.0) * dir, pos_y + 24.0], 0.0),
    };
    // `Player.cs:51160-51168`, `:51181-51204`, `:51244/51260/51274/51286`
    // (`FlipItemLocationAndRotationForGravity`, `:52371-52379`): under reversed
    // gravity the held item mirrors about `Bottom.Y = position.Y + height`
    // and the rotation negates (holdStyle 3 has no flip, `:51207-51215`).
    if s.grav_dir < 0.0 && matches!(s.hold_style, 1 | 2 | 4 | 5 | 6 | 8) {
        rot = -rot;
        // A07-0211 / `Player.cs:51163` + `Mount.cs:6344`: the mirror uses the
        // live hitbox height (`42 + heightBoost`), not the constant 42.
        loc[1] = pos_y + s.player_size[1] + (pos_y - loc[1]);
        if s.hold_style == 1 && s.item_type == 930 {
            // `:51164-51166`.
            loc[1] -= 24.0;
        }
    }
    (loc, rot)
}

/// `ItemCheck_ApplyUseStyle`'s swing anchors (`Player.cs:51382-52107`): the
/// held item's `itemLocation` + `itemRotation` per use style. `remaining` is
/// `itemAnimation / itemAnimationMax` (1 at the swing start, 0 at the end).
fn use_item_placement(s: &PlayerCompositeState, dir: f32, w: f32, h: f32) -> ([f32; 2], f32) {
    let pos_x = s.origin[0] + 10.0;
    let pos_y = s.origin[1] + 10.0;
    let center_x = s.origin[0] + 20.0;
    let mounted_center = [center_x, s.origin[1] + 31.0];
    let mounted_y = mounted_center[1];
    let headgear = headgear_offset(s.body_frame);
    let remaining = s.swing;
    let (mut loc, mut rot) = match s.use_style {
        // `:51649-51690` (EatFood): the item rides the front hand — the
        // `num11` table follows the composite arm's stretch.
        2 => (
            [
                center_x + (stretch_item_offset(s.front_arm.stretch) + 10.0
                    - (w as i32 / 2) as f32) * dir,
                mounted_y + ((h as i32 / 2) - 4) as f32,
            ],
            0.0,
        ),
        // `:51745-51778` (Thrust, S1-P-i05): the item extends forward
        // through the stab — the verbatim shared port
        // (`player.rs::thrust_item_placement`): the 0.666 wind-up gate,
        // the `GetAdjustedItemScale` factor, the snap-to-±8 clamps and
        // the 946/4707 umbrella nudge. The draw's frame size IS
        // `Item.GetDrawHitbox`'s stand-in (the atlas icon quad).
        // `mountOffset` = `HeightOffsetHitboxCenter` stands at 0 (the
        // port has no mount height offsets); the item kind rides
        // `item_type` on the state.
        3 => crate::player::thrust_item_placement(
            pos_x,
            pos_y,
            20.0,
            dir,
            remaining,
            w,
            s.item_scale,
            0.0,
            s.item_type,
        ),
        // `:51779-51804` (HoldUp): the item is held up beside the shoulder
        // (`(frame.W/2 - 9 - itemRotation*14*dir - 4 - num15)*dir`,
        // `frame.H/2 + 4 + num16`), num15 = 10 for 3601/5114/5120 and
        // num16 = −2 for 5114.
        4 => {
            let num15 = if matches!(s.item_type, 3601 | 5114 | 5120) {
                10.0
            } else {
                0.0
            };
            let num16 = if s.item_type == 5114 { -2.0 } else { 0.0 };
            (
                [
                    pos_x + 10.0 + (w * 0.5 - 9.0 - 4.0 - num15) * dir,
                    pos_y + h * 0.5 + 4.0 + num16,
                ],
                0.0,
            )
        }
        // `:51807-51812` (Shoot): the Spirit Flame 3779 is pinned upright at
        // `Center + (6*dir, 0)` on `MountedCenter.Y + 6` with rotation 0 -
        // ahead of the staff/generic arms (it is not `Item.staff`).
        5 if s.item_type == 3779 => ([center_x + 6.0 * dir, mounted_center[1] + 6.0], 0.0),
        // `:51813-51840` (Shoot): the Mystic Coil Snake 4262 mirrors that at
        // `Center - (6*dir, 0)` on `MountedCenter.Y - 6`, rotation 0.
        5 if s.item_type == 4262 => ([center_x - 6.0 * dir, mounted_center[1] - 6.0], 0.0),
        // `:51805-51888` (Shoot): the generic arm — the item hangs off the
        // body's centre, turned by the aim (`Player.itemRotation`).
        // `:51841-51850` (Shoot): the staff arm anchors at `MountedCenter`
        // pushed `num18` along the aim (`6`, the Staff of Regrowth 3476
        // `14`), each component floored - NOT the generic hand anchor below.
        5 if is_staff(s.item_type) => {
            let mut loc = mounted_center;
            let num18 = if s.item_type == 3476 { 14.0 } else { 6.0 };
            loc[0] += (s.item_rotation.cos() * num18 * dir).floor();
            loc[1] += (s.item_rotation.sin() * num18 * dir).floor();
            (loc, s.item_rotation)
        }
        // `:51851-51855` (Shoot): the generic arm - the item hangs off the
        // body's centre, turned by the aim (`Player.itemRotation`).
        5 => (
            [pos_x + 10.0 - dir * 2.0, mounted_y - h * 0.5],
            s.item_rotation,
        ),
        // `:51624-51648` (DrinkLong): the bottle rises with the drink. The Y
        // multiplier is 4 only while `num9 >= 0.5`; the tail of the drink uses
        // x1 (`:51635` vs `:51640`).
        6 => {
            let num9 = ((1.0 - remaining) * 6.0).min(1.0);
            let rot = (1.0 - num9) * dir * 2.0 - 1.4 * dir;
            let mul = if num9 >= 0.5 { 12.0 } else { 16.0 };
            let y_mul = if num9 >= 0.5 { 4.0 } else { 1.0 };
            (
                [
                    pos_x + 10.0 + ((w * 0.5 - 9.0 - rot * mul * dir) * dir),
                    pos_y + 38.0 + rot * dir * y_mul,
                ],
                rot,
            )
        }
        // `:51574-51592` (DrinkOld): the bottle tips over the head.
        7 => {
            let rot = remaining * dir * 2.0 - 1.4 * dir;
            if remaining < 0.5 {
                (
                    [
                        pos_x + 10.0 + ((w * 0.5 - 9.0 - rot * 12.0 * dir) * dir),
                        pos_y + 38.0 + rot * dir * 4.0,
                    ],
                    rot,
                )
            } else {
                (
                    [
                        pos_x + 10.0 + ((w * 0.5 - 9.0 - rot * 16.0 * dir) * dir),
                        pos_y + 38.0 + rot * dir,
                    ],
                    rot,
                )
            }
        }
        // `:51593-51623` (DrinkLiquid/bow): the bow rides the front hand —
        // `GetFrontHandPosition`, pulled back by the draw's lerp.
        9 => {
            let progress = 1.0 - remaining;
            let lerp = (progress / 0.7).clamp(0.0, 1.0);
            let rot = lerp * -dir * 2.0 + 0.7 * dir;
            let num6 = std::f32::consts::PI * 2.0 / 5.0;
            let num7 = (0.0 - num6) * 0.5 + (1.0 - lerp) * num6 + std::f32::consts::PI / 10.0;
            let mut num8 = num7 - std::f32::consts::FRAC_PI_2;
            if dir < 0.0 {
                num8 = -num8;
            }
            let hand = front_hand_position(CompositeStretch::Full, num8, dir, mounted_center);
            let scale = 1.5 + (1.2 - 1.5) * lerp;
            let mut loc = [
                mounted_center[0] + (hand[0] - mounted_center[0]) * scale,
                mounted_center[1] + (hand[1] - mounted_center[1]) * scale,
            ];
            loc[0] += dir * (8.0 + (2.0 - 8.0) * lerp);
            (loc, rot)
        }
        // `:51691-51744` (MowTheLawn): the mower rides the front hand — the
        // `num13` table follows the composite arm's stretch.
        11 => (
            [
                center_x + (stretch_item_offset(s.front_arm.stretch) + 22.0
                    - (w as i32 / 2) as f32) * dir,
                mounted_y + (h as i32 / 2) as f32 - 8.0,
            ],
            0.0,
        ),
        // `:51993-52069` (Guitar): the instrument hangs at the hip.
        12 => ([center_x - 8.0 * dir, pos_y + 40.0 + headgear], 0.0),
        // `:52070-52083` (useStyle 14): the item sits at the body's centre.
        14 => ([center_x + 6.0 * dir, pos_y + 40.0 - 8.0 + headgear], 0.0),
        // `:52084-52099` (useStyle 15): the item sits at the body's centre.
        // The Petalstorm 6154 nudges `(-4*dir, +4)` after the headgear shift
        // (`:52090-52093`).
        15 => {
            let mut loc = [center_x + 6.0 * dir, pos_y + 30.0 - 2.0 + headgear];
            if s.item_type == 6154 {
                loc[0] += dir * -4.0;
                loc[1] += 4.0;
            }
            (loc, 0.0)
        }
        // `:51913-51992` (useStyle 8, the throw): three phases. The wind-up
        // (the first tick, `itemAnimation` at the item's `useAnimation`) pulls
        // the item back over the shoulder; the swing arc carries it forward.
        8 => {
            let anim = s.swing_anim_ticks;
            let use_anim = s.use_animation as f32;
            if anim >= use_anim - 1.0 && anim <= use_anim {
                // `:51917-51940`: the wind-up.
                let mut item_rot = 10.0f32.atan2(10.0 * dir) + std::f32::consts::FRAC_PI_4;
                if dir < 0.0 {
                    item_rot += std::f32::consts::FRAC_PI_2;
                }
                let mut num22 = item_rot - std::f32::consts::FRAC_PI_4 + std::f32::consts::PI;
                if dir > 0.0 {
                    num22 += std::f32::consts::FRAC_PI_2;
                }
                let (sin, cos) = (num22 + std::f32::consts::FRAC_PI_2).sin_cos();
                (
                    [
                        (mounted_center[0] - cos * 2.0).floor(),
                        (mounted_center[1] - sin * 2.0).floor(),
                    ],
                    item_rot,
                )
            } else if anim > use_anim {
                // `:51942-51960`: the follow-through after the use window —
                // `num23 = -GetLerpValue(itemAnimationMax, itemAnimationMax*5,
                // itemAnimation, clamped)`, the aim snap and the (10·dir,
                // -6·num23) nudge, whole position floored.
                let max = s.swing_max_ticks.max(1.0);
                let num23 = -(((anim - max) / (max * 4.0)).clamp(0.0, 1.0));
                let item_rot = std::f32::consts::FRAC_PI_2 * -dir
                    + std::f32::consts::PI
                    + std::f32::consts::PI * num23 * -dir;
                (
                    [
                        (mounted_center[0] + 10.0 * dir).floor(),
                        (mounted_center[1] + num23 * -6.0).floor(),
                    ],
                    item_rot,
                )
            } else {
                // `:51962-51987`: the swing arc.
                let num26 = 1.0 - anim / s.swing_max_ticks.max(1.0);
                let num27 = -(std::f32::consts::PI / 10.0)
                    * if dir < 0.0 { -1.0 } else { 1.0 }
                    * (1.0 - num26 * 2.2);
                let item_rot =
                    (num26 * std::f32::consts::PI * 1.6 - std::f32::consts::FRAC_PI_2) * -dir
                        + std::f32::consts::PI;
                let mut num28 = (num26 * std::f32::consts::PI * 0.6
                    + std::f32::consts::PI * 2.0 / 5.0)
                    * -dir
                    + std::f32::consts::PI
                    - std::f32::consts::FRAC_PI_4
                    + std::f32::consts::PI;
                if dir > 0.0 {
                    num28 += std::f32::consts::FRAC_PI_2;
                }
                let (sin, cos) = (num28 + std::f32::consts::FRAC_PI_2).sin_cos();
                let reach = -5.0 * (1.0 - num26);
                (
                    [
                        (mounted_center[0] + cos * reach).floor(),
                        (mounted_center[1] + sin * reach).floor(),
                    ],
                    item_rot,
                )
            }
        }
        // `:51889-51912` (useStyle 13, the rapier): the branch sets no
        // location — the item keeps the hold-style anchor and is turned by
        // the aim (`itemRotation`, `:47378`).
        13 => {
            let (loc, _) = hold_item_placement(s, dir, w, h);
            (loc, s.item_rotation)
        }
        // `Player.cs:52100-52106` (useStyle 16): the Unicorn on a Stick keeps
        // the at-rest hold placement for the whole use.
        16 => hold_item_placement(s, dir, w, h),
        // The default arc — useStyle 1 (`:51389-51573`): the third-walk +
        // the `(anim/max - 0.5) * -dir * 3.5 - dir * 0.3` rotation, through
        // the shared `melee_swing` module (S1-P-i04 — the raw tick counters,
        // the per-item nudges, the claw arm).
        _ => {
            // A07-0112 / `Player.cs:51389-51395` + `ItemID.cs:78`: on a display
            // doll / inanimate, useStyle-1 items in
            // `UsesHandPositionForItemLocationOnDisplayDolls` (65/724/1827/3352)
            // anchor at `HandPosition ?? Center` with the swing rotation.
            if s.use_style == 1
                && s.is_display_doll_or_inanimate
                && matches!(s.item_type, 65 | 724 | 1827 | 3352)
            {
                (
                    s.hand_position_override.unwrap_or([center_x, mounted_y]),
                    item_rotation(remaining, dir),
                )
            } else {
                (
                    item_location(
                        s.swing_anim_ticks.round() as i32,
                        (s.swing_max_ticks.round() as i32).max(1),
                        dir,
                        // `base.position` — the module adds `width * 0.5` itself
                        // (`Player.cs:51423-51452`).
                        pos_x,
                        pos_y,
                        w,
                        h,
                        s.item_type,
                    ),
                    item_rotation(remaining, dir),
                )
            }
        }
    };
    // `Player.cs:51568-51572`, `:51587-51591`, `:51618-51622`, `:51643-51647`,
    // `:51685-51689`, `:51739-51743`, `:51773-51777`, `:51799-51803` and
    // `FlipItemLocationAndRotationForGravity` (`:52371-52379`, the
    // useStyle 8/12/14/15 arms): under reversed gravity the item mirrors
    // about `Bottom.Y = position.Y + height` and the rotation negates.
    // useStyle 5 (`:51805-51888`) and 13 (`:51889-51912`) never touch
    // `itemLocation`/`itemRotation` here; 16 delegates to
    // `ItemCheck_ApplyHoldStyle` (`:52100-52106`), which already mirrored.
    if s.grav_dir < 0.0 && !matches!(s.use_style, 5 | 13 | 16) {
        rot = -rot;
        // A07-0211 / `Player.cs:51571,52377` + `Mount.cs:6344`: live height.
        loc[1] = pos_y + s.player_size[1] + (pos_y - loc[1]);
    }
    (loc, rot)
}

/// `DrawPlayer_27_HeldItem` (`PlayerDrawLayers.cs:3148-3588`): the held item
/// pivots on `itemLocation` — the useStyle/holdStyle anchors from
/// `Player.ItemCheck` (`Player.cs:50935-51288` at rest, `:51382-52107` while
/// swinging) — with rotation `itemRotation`, plus `gfxOffY`
/// (`PlayerDrawSet.cs:368`). The C# draw origin
/// `(width*0.5 - width*0.5*direction, height)` (`:3161`) places the pivot on
/// the quad's bottom-left/bottom-right corner; the `direction < 0` flip swaps
/// only the UVs inside that quad (XNA flips the image, not the geometry).
/// useStyle 8 thrusts with a quarter-turn near-top grip (`:3181-3188`) and
/// useStyle 9 holds a bow at `(0.5, 0.4)` of the frame (`:3162-3174`). The
/// empty hand returns no sprite.
/// `Item.staff` (`Main.cs:6758-6791`): the 39 held kinds whose useStyle-5
/// draw takes the staff arm (`PlayerDrawLayers.cs:3269-3336`) instead of the
/// generic `Main.DrawPlayerItemPos` arm (`:3342-3350`).
fn is_staff(kind: i32) -> bool {
    matches!(
        kind,
        683 | 723
            | 726
            | 739
            | 740
            | 741
            | 742
            | 743
            | 744
            | 788
            | 1296
            | 1308
            | 1326
            | 1444
            | 1445
            | 1446
            | 1801
            | 1930
            | 1931
            | 2188
            | 2750
            | 3006
            | 3051
            | 3209
            | 3210
            | 3377
            | 3476
            | 3569
            | 3571
            | 3787
            | 3852
            | 3870
            | 4062
            | 5065
            | 6152
            | 6153
            | 6154
            | 6155
            | 6173
    )
}

/// `Main.DrawPlayerItemPos` (`Main.cs:3473-3815`): the useStyle-5 generic
/// arm's grip offset. `result` starts at the frame's half size, the case
/// table rewrites `result.X` (=`num`) and nudges `result.Y` by `gravdir`.
/// This is the arm that puts a bow's grip at the sheet's vertical centre -
/// the old generic `origin.Y = frame.Height` drew the whole sprite one
/// frame-height too high.
fn draw_player_item_pos(item_type: i32, w: f32, h: f32, grav: f32) -> [f32; 2] {
    let _ = w;
    let mut num = 10.0f32;
    let mut y = h * 0.5;
    match item_type {
        95 => {
            num = 6.0;
            y += 2.0;
        }
        5629 => {
            num = 4.0;
            y -= 2.0;
        }
        1295 => num = 4.0,
        5464 => num -= 8.0,
        3611 => num = 2.0,
        5495 => num = -2.0,
        3350 => num = 2.0,
        2624 => num = 4.0,
        3018 => num = 2.0,
        3007 => {
            num = 4.0;
            y -= 1.0;
        }
        3107 => {
            num = 4.0;
            y += 2.0;
        }
        3008 => {
            num = -7.0;
            y += 2.0;
        }
        1255 => num = 6.0,
        2269 => {
            num = 2.0;
            y += 2.0;
        }
        1265 => {
            num = -8.0;
            y += 4.0;
        }
        2272 => {
            num = 0.0;
            y += 4.0;
        }
        3029 => num = 4.0,
        4381 => num = 4.0,
        2796 => {
            num = -28.0;
            y += 2.0;
        }
        2797 => num = 0.0,
        2610 => num = 0.0,
        2623 => {
            num = -30.0;
            y -= 4.0;
        }
        3546 => {
            num = -14.0;
            y -= 6.0;
        }
        1835 => {
            num = -2.0;
            y += 2.0;
        }
        _ => match item_type {
            // `Main.cs:3277`: the inner default switch. `2624` is repeated
            // here in the C# but its top-level case already caught it.
            3859 => num = -2.0,
            2888 => num = 6.0,
            2223 => {
                num = 2.0;
                y -= 2.0;
            }
            1782 => {
                num = 0.0;
                y += 4.0;
            }
            1929 => {
                num = 0.0;
                y += 2.0;
            }
            2270 => num = -4.0,
            1784 => {
                num = 0.0;
                y += 4.0;
            }
            1000 => num = 6.0,
            1178 => num = 4.0,
            1319 => num = 0.0,
            1297 => num = -8.0,
            1121 => {
                num = 6.0;
                y -= 2.0;
            }
            1314 => num = 2.0,
            1258 => {
                num = 2.0;
                y -= 2.0;
            }
            1155 => {
                num = -10.0;
                y -= 2.0;
            }
            1156 => num = -2.0,
            4703 => {
                num = -3.0;
                y -= 2.0;
            }
            5117 => num = -1.0,
            96 => {
                num = -8.0;
                y += 2.0;
            }
            1870 => {
                num = -8.0;
                y += 2.0;
            }
            1260 => {
                num = -8.0;
                y += 2.0;
            }
            1254 => {
                num = -6.0;
                y += 2.0;
            }
            98 => {
                num = -5.0;
                y -= 2.0;
            }
            534 => {
                num = -2.0;
                y += 1.0;
            }
            679 => {
                num = 0.0;
                y += 2.0;
            }
            964 => num = 0.0,
            533 => {
                num = -7.0;
                y -= 2.0;
            }
            1553 => {
                num = -10.0;
                y -= 2.0;
            }
            506 => {
                num = 0.0;
                y -= 2.0;
            }
            1910 => {
                num = 0.0;
                y -= 2.0;
            }
            494 | 508 => num = -2.0,
            434 => {
                num = 0.0;
                y -= 2.0;
            }
            514 => {
                num = 0.0;
                y += 3.0;
            }
            435 | 436 | 481 | 578 | 1187 | 1194 | 1201 | 1229 => {
                num = -2.0;
                y -= 2.0;
            }
            197 => {
                num = -5.0;
                y += 4.0;
            }
            4060 => {
                num = -2.0;
                y += 4.0;
            }
            126 => {
                num = 4.0;
                y += 4.0;
            }
            800 => {
                num = 4.0;
                y += 2.0;
            }
            127 => {
                num = 4.0;
                y += 2.0;
            }
            157 => {
                num = 6.0;
                y += 2.0;
            }
            160 => num = -8.0,
            164 | 219 => {
                num = 0.0;
                y += 2.0;
            }
            165 | 272 => {
                num = 4.0;
                y += 4.0;
            }
            3870 => {
                num = 4.0;
                y += 4.0;
            }
            266 => {
                num = 0.0;
                y += 2.0;
            }
            281 => {
                num = 6.0;
                y -= 6.0;
            }
            986 => {
                num = 6.0;
                y -= 10.0;
            }
            682 => num = 4.0,
            4953 => num = -4.0,
            758 => num -= 20.0,
            759 => {
                num -= 18.0;
                y += 2.0;
            }
            5460 => {
                num -= 10.0;
                y -= 6.0;
            }
            760 => {
                num -= 12.0;
                y += 2.0;
            }
            1946 => {
                num -= 12.0;
                y += 2.0;
            }
            779 => {
                num = 0.0;
                y += 2.0;
            }
            5134 => {
                num = 0.0;
                y += 2.0;
            }
            905 => num = -5.0,
            930 => {
                num = 4.0;
                y += 2.0;
            }
            3788 => {
                num = 2.0;
                y += 2.0;
            }
            5668 => num = -13.0,
            _ => {}
        },
    }
    // Every `result.Y += delta * gravdir` arm mirrors about the frame's
    // half-height when `gravdir == -1`.
    if grav < 0.0 {
        y = h - y;
    }
    [num, y]
}

/// `ItemID.Sets.Yoyo` (`ItemID.cs:1352`).
const YOYO_ITEMS: [i32; 21] = [
    3262, 3278, 3279, 3280, 3281, 3282, 3283, 3284, 3285, 3286, 3287, 3288, 3289, 3290, 3291, 3292,
    3315, 3316, 3317, 3389, 5294,
];

/// `ItemID.Sets.IsAKite` (`ItemID.cs:411`).
const KITE_ITEMS: [i32; 24] = [
    4367, 4368, 4369, 4370, 4371, 4379, 4610, 4611, 4612, 4613, 4648, 4649, 4650, 4651, 4669, 4670,
    4671, 4674, 4675, 4676, 4677, 4681, 4683, 4684,
];

pub(crate) fn is_yoyo_item(kind: i32) -> bool {
    YOYO_ITEMS.contains(&kind)
}

pub(crate) fn is_kite_item(kind: i32) -> bool {
    KITE_ITEMS.contains(&kind)
}

fn item_fishing_pole(kind: i32) -> i32 {
    crate::registry::get(kind as u16).map_or(0, |d| d.fishing_pole)
}

/// `Player.ApplyItemPositionOffsetFromMount` (`Player.cs:52109-52266`): the
/// velociraptor (54) item nudge. `pos` is the `ItemLocation` built from the
/// PRE-`VisualPositionOffset` `Position` (the caller already removed the
/// horizontal visual shift); the per-useStyle/holdStyle table adds the
/// mount-specific `zero`.
fn apply_item_position_offset_from_mount(
    s: &PlayerCompositeState,
    dir: f32,
    pos: [f32; 2],
) -> [f32; 2] {
    let anim = s.swing > 0.0;
    let hold = !anim && s.hold_style > 0;
    if !anim && !hold {
        return pos;
    }
    let row = s.body_frame as i32;
    let use_style = s.use_style as i32;
    let fishing = item_fishing_pole(s.item_type) != 0;
    let mut zero = [0.0f32, 0.0];
    // `Player.Directions = new Vector2(direction, gravDir)` (`Player.cs:3836`):
    // every offset is `new Vector2(x, y) * Directions`, so Y carries gravDir.
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let add = |zero: &mut [f32; 2], x: f32, y: f32| {
        zero[0] += x;
        zero[1] += y * grav;
    };
    if use_style == 2 {
        // `:51416-51426`.
        add(
            &mut zero,
            dir * if anim { 7.0 } else { 3.0 },
            if anim { -4.0 } else { 2.0 },
        );
    } else if fishing {
        // `:51427-51430`: the fishing pole's −2 x.
        add(&mut zero, dir * -2.0, 0.0);
    } else if use_style == 9 {
        // `:51431-51441`.
        add(
            &mut zero,
            dir * if anim { 14.0 } else { 3.0 },
            if anim { -10.0 } else { 2.0 },
        );
    } else if use_style == 11 {
        // `:51442-51452`.
        add(&mut zero, dir * if anim { 4.0 } else { 1.0 }, 0.0);
    } else if use_style == 8 {
        // `:51453-51456`.
        add(&mut zero, dir * 6.0, 0.0);
    } else if use_style == 14 {
        // `:51457-51467`.
        add(
            &mut zero,
            dir * if anim { -6.0 } else { -10.0 },
            if anim { 6.0 } else { 10.0 },
        );
    } else if is_kite_item(s.item_type) {
        // `:51468-51471`.
        add(&mut zero, dir * 4.0, -4.0);
    } else if s.hold_style == 5 {
        // `:51472-51475`.
        add(&mut zero, dir * 6.0, 0.0);
    } else if s.hold_style == 1 && !anim {
        // `:51476-51479`.
        add(&mut zero, dir * 1.0, 4.0);
    } else if s.hold_style == 2 {
        // `:51480-51490`: the 186 swing rotates (−4, 0) about `Player.Center`
        // (the un-shifted hitbox centre, `Entity.cs:54`) — `origin` carries
        // the mount's `VisualPositionOffset`, so cancel it and take the half
        // height boost like the C# `Size/2`.
        if anim && s.item_type == 186 {
            let visual_x = s
                .mount
                .map_or(0.0, |m| mount_visual_offset_x(m.id, s.facing));
            let centre = [
                s.origin[0] + 20.0 - visual_x,
                s.origin[1] + 31.0 - (s.player_size[1] - 42.0) * 0.5,
            ];
            let angle = (pos[1] - centre[1]).atan2(pos[0] - centre[0]);
            let v = crate::bow_launch::rotated_by(Vec2::new(-4.0, 0.0), angle as f64);
            zero[0] += v.x;
            zero[1] += v.y;
        } else {
            add(&mut zero, dir * 6.0, 0.0);
        }
    } else if is_yoyo_item(s.item_type) {
        // `:51491-51505`.
        match row {
            2 => add(&mut zero, dir * 10.0, -10.0),
            3 => add(&mut zero, dir * 8.0, 0.0),
            4 => add(&mut zero, dir * 2.0, 2.0),
            _ => {}
        }
    } else if s.item_type == 3542 {
        // `:51506-51520`.
        match row {
            2 => add(&mut zero, dir * -10.0, 0.0),
            3 | 4 => add(&mut zero, dir * 10.0, 0.0),
            _ => {}
        }
    } else if use_style == 5 {
        // `:51521-51524`.
        add(&mut zero, dir * 4.0, 0.0);
    } else {
        // `:51525-51539`: the body-row arm.
        match row {
            1 => add(&mut zero, dir * 1.0, -1.0),
            2 => add(&mut zero, dir * 4.0, 2.0),
            3 => add(&mut zero, dir * 2.0, 0.0),
            _ => {}
        }
    }
    [pos[0] + zero[0], pos[1] + zero[1]]
}

/// `PlayerDrawSet.AdjustmentsForWolfMount`'s `ItemLocation` block
/// (`PlayerDrawSet.cs:1819-1875`): the wolf (52) re-anchors the item to
/// `Position + (10 + direction*14, 12)` (`vector2`) or nudges the base
/// `ItemLocation`. `item_loc` is the pre-`VisualPositionOffset` `ItemLocation`
/// (the caller removed the −10·direction visual shift).
fn adjustments_for_wolf_mount(
    s: &PlayerCompositeState,
    dir: f32,
    item_loc: [f32; 2],
) -> [f32; 2] {
    let Some(m) = s.mount else {
        return item_loc;
    };
    let row = match crate::mount::mount_data(m.id) {
        Some(r) => r,
        None => return item_loc,
    };
    // `Position` (the pre-visual draw top-left): the port's `origin` is
    // `player.x − 10 + visual_x`, so recover `player.x` and `player.y`.
    let visual_x = mount_visual_offset_x(m.id, s.facing);
    let pos_x = s.origin[0] + 10.0 - visual_x;
    let pos_y = s.origin[1] + 10.0 - row.height_boost as f32 + m.player_offset as f32;
    // `:1823-1824`: `vector = (10 + direction*14, 12)`, `vector2 = Position + vector`.
    let vector2 = [pos_x + 10.0 + dir * 14.0, pos_y + 12.0 + s.gfx_off_y];
    let anim = s.swing > 0.0;
    let use_style = s.use_style as i32;
    let fishing = item_fishing_pole(s.item_type) != 0;
    let mut loc = item_loc;
    if use_style == 2 {
        // `:1837-1840`.
        loc[0] += dir * 14.0;
        loc[1] -= 4.0;
    } else if !fishing {
        if use_style == 9 {
            // `:1843-1846`.
            loc[0] += dir * if anim { 18.0 } else { 14.0 };
            loc[1] += if anim { -4.0 } else { -18.0 };
        } else if s.hold_style == 5 {
            // `:1847-1850`.
            loc[0] += dir * 17.0;
            loc[1] -= 8.0;
        } else if s.hold_style == 1 && !anim {
            // `:1851-1854`.
            loc[0] += dir * 14.0;
            loc[1] -= 6.0;
        } else if s.hold_style == 2 && !anim {
            // `:1855-1858`.
            loc[0] += dir * 17.0;
            loc[1] += 4.0;
        } else if use_style == 8 {
            // `:1859-1862`.
            loc = [vector2[0] + dir * 12.0, vector2[1] + 2.0];
        } else if use_style == 14 {
            // `:1863-1866`.
            loc[0] += dir * 5.0;
            loc[1] -= 2.0;
        } else if use_style == 5 || s.selected_drawn_projectile.is_some() {
            // `:1867-1870`: `useStyle == 5 || SelectedDrawnProjectile != null`
            // (`PlayerDrawSet.cs:1833`).
            loc[0] += dir * 4.0;
            loc[1] -= 4.0;
        } else {
            // `:1871-1874`.
            loc = vector2;
        }
    }
    loc
}

/// The ride's `ItemLocation` adjustments: both functions are applied by
/// `PlayerDrawSet` on the PRE-`VisualPositionOffset` item anchor (the C#
/// builds `ItemLocation` at `:368` before the mount shifts the `Position`).
fn mount_item_anchor_adjust(s: &PlayerCompositeState, dir: f32, anchor: [f32; 2]) -> [f32; 2] {
    let Some(m) = s.mount else {
        return anchor;
    };
    let visual_x = mount_visual_offset_x(m.id, s.facing);
    let item_loc = [anchor[0] - visual_x, anchor[1]];
    match m.id {
        52 => adjustments_for_wolf_mount(s, dir, item_loc),
        54 => apply_item_position_offset_from_mount(s, dir, item_loc),
        _ => item_loc,
    }
}

/// `DrawPlayer_27_HeldItem`'s per-item `vector2`/`color` switch
/// (`PlayerDrawLayers.cs:3094-3159`): the Breaker Blade family's draw nudge
/// (426/797/1506/5096/5097), the 104/5094/5095 pair, 204, 3349, the 3823/
/// 3827 vanity pair, the 46 rainbow sword's alpha ramp, the 5669-5671 colour
/// arms and `vector2` values. `item_color_pre` is the pre-GetItemLight
/// `drawinfo.itemColor` the 46 and 3827 arms read. The 5466 display-doll
/// `vector3` origin override is applied by `held_item_layers_inner`.
/// `PlayerDrawLayers.cs:3159-3171` `num`: the drawn kind after the
/// `UsingBiomeTorches` 8/966 remap; `s.item_type` stays the held item's own
/// kind (`heldItem.type`) for its properties.
fn held_drawn_kind(s: &PlayerCompositeState) -> i32 {
    if s.using_biome_torches && matches!(s.item_type, 8 | 966) {
        s.drawn_kind
    } else {
        s.item_type
    }
}

fn item_draw_offset_color(
    s: &PlayerCompositeState,
    dir: f32,
    item_color_pre: [f32; 4],
) -> ([f32; 2], [f32; 4]) {
    // `:3199`: the local glow colour starts `Color.White`.
    let mut color = [1.0, 1.0, 1.0, 1.0];
    let mut off = [0.0f32, 0.0];
    // `Player.Directions = (direction, gravDir)` (`Player.cs:3836`): every
    // `vector2 = new Vector2(x, y) * Directions` flips its Y with gravity.
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    match held_drawn_kind(s) {
        // `:3114-3118`.
        104 | 5094 | 5095 => off = [4.0 * dir, -4.0 * grav],
        // `:3119-3125`.
        426 | 797 | 1506 | 5096 | 5097 => off = [6.0 * dir, -6.0 * grav],
        // `:3126-3128`: `Color.Lerp(Transparent, (255,255,255,127)*0.7,
        // Remap(itemColor.Length/1.731, 0.3, 0.5, 1, 0))`.
        46 => {
            let len = (item_color_pre[0] * item_color_pre[0]
                + item_color_pre[1] * item_color_pre[1]
                + item_color_pre[2] * item_color_pre[2])
                .sqrt()
                / 1.731;
            // `Utils.Remap(len, 0.3, 0.5, 1, 0)` = `1 - t` (clamped=true default);
            // then `Color.Lerp(Color.Transparent, target, amount)` with
            // `Color.Transparent == (0, 0, 0, 0)` (A07-0092): every channel
            // interpolates 0 -> target byte.
            let t = ((len - 0.3) / 0.2).clamp(0.0, 1.0);
            let amount = 1.0 - t;
            // `new Color(255, 255, 255, 127) * 0.7f` truncates each byte:
            // `(178, 178, 178, 88)`.
            let target = [
                178.0 / 255.0,
                178.0 / 255.0,
                178.0 / 255.0,
                88.0 / 255.0,
            ];
            color = lerp_color_bytes([0.0, 0.0, 0.0, 0.0], target, amount);
        }
        // `:3129-3131`.
        204 => off = [4.0 * dir, -6.0 * grav],
        // `:3132-3134`.
        3349 => off = [2.0 * dir, -2.0 * grav],
        // `:3135-3137`.
        3823 => off = [7.0 * dir, -7.0 * grav],
        // `:3138-3142`: `Color.Lerp(GetAlpha(itemColor), White, 0.6)`, A = 66.
        3827 => {
            off = [13.0 * dir, -13.0 * grav];
            let alpha = item_alpha_color(s, item_color_pre);
            let mut c = lerp_color_bytes(alpha, [1.0, 1.0, 1.0, 1.0], 0.6);
            c[3] = 66.0 / 255.0;
            color = c;
        }
        // `:3143-3155`: the 5462 glow is transparent until its 1040 projectile
        // reports the phase: `Color.Lerp(value2: (255, 140, 0, 5), value1:
        // Color.Transparent, Remap(ai[1], 0, 30, 0, 1))` — value1 is
        // Transparent `(0, 0, 0, 0)` so the result is target * amount
        // (A07-0092).
        5462 => {
            off = [12.0 * dir, -14.0 * grav];
            color = [0.0, 0.0, 0.0, 0.0];
            if let Some(p) = s.selected_drawn_projectile {
                if p.active && p.kind == 1040 {
                    let amount = (p.ai1 / 30.0).clamp(0.0, 1.0);
                    let l = |b: u8| -> f32 { (b as f32 * amount) as i32 as u8 as f32 / 255.0 };
                    color = [l(255), l(140), 0.0, l(5)];
                }
            }
        }
        // `:3209-3212` (5669): `Utils.WrappedLerp(0.5, 1, LocalPlayer.
        // miscCounter % 100 / 100)` toward `(180, 85, 30)`, then
        // `color.A = (byte)heldItem.alpha`; the counter is ALWAYS the local
        // player's (`Main.LocalPlayer.miscCounter`), not the drawn copy's.
        5669 => {
            let percent = (s.local_misc_counter % 100) as f32 / 100.0;
            let mut num = percent * 2.0;
            if num > 1.0 {
                num = 2.0 - num;
            }
            let amount = 0.5 + (1.0 - 0.5) * num;
            let target = [180.0 / 255.0, 85.0 / 255.0, 30.0 / 255.0, 1.0];
            let mut c = lerp_color_bytes([1.0, 1.0, 1.0, 1.0], target, amount);
            let alpha = crate::registry::get(s.item_type.max(0) as u16).map_or(0, |d| d.alpha);
            c[3] = (alpha as u8) as f32 / 255.0;
            color = c;
        }
        // `:3218-3220`: `Item.GetPhaseColor(heldItem.shoot)`.
        5670 | 5671 => {
            let shoot = crate::registry::get(s.item_type.max(0) as u16)
                .and_then(|d| d.projectile)
                .unwrap_or(0);
            // `Item.cs:41289`: the rainbow phase reads `Main.LocalPlayer.
            // miscCounterNormalized`, not the drawn player's counter.
            let c = crate::ui::slot::phase_color(shoot, s.local_misc_counter, false);
            color = [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                c[3] as f32 / 255.0,
            ];
        }
        _ => {}
    }
    (off, color)
}

/// `Color.Lerp(a, b, amount)` in XNA byte space: each channel is
/// `(byte)(a + (b - a) * amount)`.
fn lerp_color_bytes(a: [f32; 4], b: [f32; 4], amount: f32) -> [f32; 4] {
    let bytes = |c: [f32; 4]| -> [u8; 4] {
        [
            (c[0] * 255.0) as i32 as u8,
            (c[1] * 255.0) as i32 as u8,
            (c[2] * 255.0) as i32 as u8,
            (c[3] * 255.0) as i32 as u8,
        ]
    };
    let (a, b) = (bytes(a), bytes(b));
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as i32 as u8;
    let out = [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3])];
    [
        out[0] as f32 / 255.0,
        out[1] as f32 / 255.0,
        out[2] as f32 / 255.0,
        out[3] as f32 / 255.0,
    ]
}

/// `heldItem.GetAlpha(drawinfo.itemColor)` (`PlayerDrawLayers.cs:3435`,
/// `:3451`, `:3465`, `:3492`, `:3883` -> `Item.GetAlpha`,
/// `Item.cs:41361-41533`). The colour is converted to the C# byte channels
/// (the port's tints are 0..1 floats), tinted in `te_furniture::item_get_alpha`
/// with the generated `ItemDef.alpha` (`Item.alpha`), the steady-state
/// `Main.gFade` triangle at `global_time` (`item::main_g_fade`) and the 0..1
/// state `disco` triplet as `Main.DiscoR/G/B`.
fn item_alpha_color(s: &PlayerCompositeState, color: [f32; 4]) -> [f32; 4] {
    let kind = s.item_type.max(0) as u16;
    let item_alpha = crate::registry::get(kind).map_or(0, |d| d.alpha);
    let to_bytes = |c: [f32; 4]| -> [u8; 4] {
        [
            (c[0] * 255.0) as i32 as u8,
            (c[1] * 255.0) as i32 as u8,
            (c[2] * 255.0) as i32 as u8,
            (c[3] * 255.0) as i32 as u8,
        ]
    };
    let disco = [
        (s.disco[0].clamp(0.0, 1.0) * 255.0) as i32 as u8,
        (s.disco[1].clamp(0.0, 1.0) * 255.0) as i32 as u8,
        (s.disco[2].clamp(0.0, 1.0) * 255.0) as i32 as u8,
    ];
    let out = crate::render::te_furniture::item_get_alpha(
        kind,
        item_alpha,
        crate::item::main_g_fade(s.global_time),
        disco,
        to_bytes(color),
    );
    [
        out[0] as f32 / 255.0,
        out[1] as f32 / 255.0,
        out[2] as f32 / 255.0,
        out[3] as f32 / 255.0,
    ]
}

/// `ItemSlot.GetItemLight` (`UI/ItemSlot.cs:3785-3826`): the held item's own
/// glow tint. 662/663/5444/5450/5643/5128 take `Main.DiscoR/G/B`; the
/// `ItemIconPulse` set scales every byte channel by `Main.essScale`
/// (truncated, then re-divided); 58/184/4143 use `essScale*0.25 + 0.75`.
/// `lightScalar` is `Player.stealth`.
pub(crate) fn get_item_light(
    color: [f32; 4],
    kind: i32,
    ess_scale: f32,
    disco: [f32; 3],
    light_scalar: f32,
) -> [f32; 4] {
    if kind < 0 || crate::registry::get(kind as u16).is_none() {
        return color;
    }
    let mut c = color;
    let mut scale = 1.0f32;
    if matches!(kind, 662 | 663 | 5444 | 5450 | 5643 | 5128) {
        c = [disco[0], disco[1], disco[2], 1.0];
        for v in &mut c {
            *v *= light_scalar;
        }
        return c;
    } else if crate::id_tables::item_icon_pulse(kind as u16) {
        scale = ess_scale;
    } else if matches!(kind, 58 | 184 | 4143) {
        scale = ess_scale * 0.25 + 0.75;
    } else {
        return c;
    }
    // `(byte)(channel * scale)` on the 0..255 bytes; the port's colours are
    // the normalized channel, so the truncation is re-applied there.
    for v in &mut c[..4] {
        let byte = (*v * 255.0 * scale) as i32 as u8;
        *v = byte as f32 / 255.0;
        *v *= light_scalar;
    }
    c
}

/// The `Player.ItemDraw` anchor both `DrawPlayer_27_HeldItem` and
/// `DrawPlayer_30_BladedGlove` centre on: `ItemLocation`
/// (`PlayerDrawSet.cs:368`) plus the mount/wolf adjustments
/// (`PlayerDrawSet.cs:392-412`). The seated `torsoOffset` is NOT part of
/// `ItemLocation`; it is added only inside the `TorsoPlus/Minus` span
/// (`PlayerDrawLayers.cs:18-28`) by the caller. Returns the facing, the anchor
/// and the un-adjusted base rotation.
fn held_item_anchor(s: &PlayerCompositeState) -> (f32, [f32; 2], f32) {
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let (w, h) = (s.item_size[0], s.item_size[1]);
    let (mut loc, rotation) = if s.swing <= 0.0 {
        hold_item_placement(s, dir, w, h)
    } else {
        // The per-style held-item placement — `Player.ItemDraw`'s
        // useStyle branches (`Player.cs:51382-52107`).
        use_item_placement(s, dir, w, h)
    };
    // `Player.cs:50668` — `ItemCheck_EmitHeldItemLight` mutates the
    // `Player.itemLocation` field: `itemLocation.X -= direction * 4` for the
    // held Peace Candle 3117 (`:50666` `sItem.type == 3117 && !wet && !pulley`),
    // after the frame anchor was computed and before `DoDraw` reads it. The
    // drawn sprite carries the same -4*dir X nudge.
    if s.item_type == 3117 && !s.wet && !s.pulley {
        loc[0] -= 4.0 * dir;
    }
    let mut anchor = [loc[0], loc[1] + s.gfx_off_y];
    // `PlayerDrawSet.cs:368` + `:392-412`: `ItemLocation` is built BEFORE the
    // mount `VisualPositionOffset` and the wolf/velociraptor adjustments.
    anchor = mount_item_anchor_adjust(s, dir, anchor);
    // `DrawPlayer_extra_TorsoPlus/Minus` (`PlayerDrawLayers.cs:18-28`): the
    // seated `torsoOffset` reaches `ItemLocation.Y` only inside the TorsoPlus
    // span - the BehindFrontArm call slot (`LegacyPlayerRenderer.cs:205-238`)
    // and the bladed glove (`:241`); `assemble_layers` adds it per slot.
    (dir, anchor, rotation)
}

/// `:3188-3191`: the held-item base colour — item 678 forces `Color.White`,
/// every other item starts at the body-centre light — then
/// `ItemSlot.GetItemLight` (`:3222`).
fn held_item_base_color(s: &PlayerCompositeState) -> [f32; 4] {
    if s.item_type == 678 {
        [1.0, 1.0, 1.0, 1.0]
    } else {
        [s.light_bright[0], s.light_bright[1], s.light_bright[2], 1.0]
    }
}

/// A07-0054 / `PlayerDrawSet.cs:1562-1688`: the derived `drawinfo.stealth`
/// the layer builders multiply by. `s.stealth` itself stays the raw
/// `Player.stealth` for the held-item `ApplyStealthToColor`/`GetItemLight`
/// scalar (`held_item_stealth_color`, `held_item_color`).
/// - held 3106 / shroomite: `n = max(stealth, 0.03)`, `(1 + 10n) / 11` (the
///   C# shadow clamp only feeds the colour fields, not `stealth`);
/// - vortex: `n = max(stealth, 0.03)`, then the shadow clamp
///   `!(n < 1 - shadow) && shadow > 0 → n = shadow * 0.5`, `stealth = n`;
/// - otherwise 1.0.
pub(crate) fn draw_stealth(s: &PlayerCompositeState) -> f32 {
    // A07-0220 / `PlayerDrawSet.cs:1694-1698`: `hideEntirePlayer` (mounts
    // 52/55/56/61) forces `stealth = 1f` AFTER the shroomite/vortex block, so
    // the hard-coded-colour layers (Angel Halo) are not dimmed by stealth.
    if mount_hide_mode(s) == 1 {
        return 1.0;
    }
    let floor03 = |v: f32| if (v as f64) < 0.03 { 0.03 } else { v };
    if s.item_type == 3106 || s.shroomite_stealth {
        let n = floor03(s.stealth);
        (1.0 + n * 10.0) / 11.0
    } else if s.set_vortex {
        let mut n = floor03(s.stealth);
        if n < 0.0 {
            n = 0.0;
        }
        if !(n < 1.0 - s.shadow) && s.shadow > 0.0 {
            n = s.shadow * 0.5;
        }
        n
    } else {
        1.0
    }
}

/// `DrawPlayer_27_HeldItem_ApplyStealthToColor` (`PlayerDrawLayers.cs:3589-3613`):
/// Shroomite stealth scales R/G/A by `max(stealth, 0.03)` and B by
/// `(1 + 10*s) / 11`; Vortex stealth then multiplies by
/// `Lerp(One, (0, 0.12, 0.16, 0), 1 - s)`. Both arms fire only while the
/// ranged-use (`flag = drawUseStyle && ranged`) or rest-hold
/// (`flag2 = !drawUseStyle && drawHoldStyle`) gate holds.
fn held_item_stealth_color(
    s: &PlayerCompositeState,
    color: [f32; 4],
    draw_use_style: bool,
    draw_hold_style: bool,
    ranged: bool,
) -> [f32; 4] {
    let flag = draw_use_style && ranged;
    let flag2 = !draw_use_style && draw_hold_style;
    if !(flag || flag2) {
        return color;
    }
    let to_bytes = |c: [f32; 4]| -> [u8; 4] {
        [
            (c[0] * 255.0) as i32 as u8,
            (c[1] * 255.0) as i32 as u8,
            (c[2] * 255.0) as i32 as u8,
            (c[3] * 255.0) as i32 as u8,
        ]
    };
    let mut bytes = to_bytes(color);
    if s.shroomite_stealth {
        let num = s.stealth.max(0.03);
        let num2 = (1.0 + num * 10.0) / 11.0;
        bytes = [
            (bytes[0] as f32 * num) as i32 as u8,
            (bytes[1] as f32 * num) as i32 as u8,
            (bytes[2] as f32 * num2) as i32 as u8,
            (bytes[3] as f32 * num) as i32 as u8,
        ];
    }
    if s.set_vortex {
        let num3 = s.stealth.max(0.03);
        let t = 1.0 - num3;
        // `Vector4.Lerp(Vector4.One, new Vector4(0f, 0.12f, 0.16f, 0f), 1f - num3)`.
        let m = [
            (num3 * 255.0) as i32 as u8,
            ((1.0 - 0.88 * t) * 255.0) as i32 as u8,
            ((1.0 - 0.84 * t) * 255.0) as i32 as u8,
            (num3 * 255.0) as i32 as u8,
        ];
        bytes = crate::render::special_tiles::xna_multiply_rgba(bytes, m);
    }
    [
        bytes[0] as f32 / 255.0,
        bytes[1] as f32 / 255.0,
        bytes[2] as f32 / 255.0,
        bytes[3] as f32 / 255.0,
    ]
}

/// `:3188-3191` base colour -> `ApplyStealthToColor` (`:3193`) ->
/// `ItemSlot.GetItemLight` (`:3334`/`:3222`) -> `heldItem.GetAlpha(itemColor)`
/// (`:3492`, `:3883`).
fn held_item_color(s: &PlayerCompositeState) -> [f32; 4] {
    let base = held_item_base_color(s);
    let ranged =
        crate::registry::get(s.item_type.max(0) as u16).is_some_and(|d| d.ranged);
    let resting = s.swing <= 0.0;
    let flag = !resting && s.use_style != 0;
    let flag2 = s.hold_style != 0 && !s.pulley && s.can_visually_hold;
    let base = held_item_stealth_color(s, base, flag, flag2, ranged);
    let lit = get_item_light(base, s.item_type, s.ess_scale, s.disco, s.stealth);
    item_alpha_color(s, lit)
}

pub(crate) fn held_item_layers(s: &PlayerCompositeState) -> Vec<LayerSprite> {
    held_item_layers_inner(s, None)
}

/// [`held_item_layers`] with the player assets: the full
/// `DrawPlayer_27_HeldItem` pass list (`Item.color`, glow-mask / 3870 / 3788
/// overlays) the assembled draw uses.
pub(crate) fn held_item_layers_with(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
) -> Vec<LayerSprite> {
    held_item_layers_inner(s, Some(a))
}

fn held_item_layers_inner(
    s: &PlayerCompositeState,
    a: Option<&PlayerAssets>,
) -> Vec<LayerSprite> {
    // `PlayerDrawLayers.cs:3045` + `Mount.cs:5137-5145`: mounts 55/56/61
    // (`MountID.Sets.DontHoldItems`) set `IsAllowedToHoldItems = false`, so
    // neither the swing nor the rest arm draws the held item - not even the
    // residual mount-item use animation. Mount 52 (the wolf) is NOT in the
    // set and keeps its item (its `hide_mode` whitelist is for that case).
    if s.mount.is_some_and(|m| crate::mount::dont_hold_items(m.id)) {
        return Vec::new();
    }
    // Guards of the original (`:3045`, `:3077-3092`), flattened to guard
    // clauses: `flag` = the swing (`itemAnimation > 0 && useStyle != 0`),
    // `flag2` = the rest hold (`holdStyle != 0 && !pulley`, then
    // `CanVisuallyHoldItem`). `JustDroppedAnItem`/`frozen`/`dead`/`wet &&
    // noWet` all return before the switch.
    let Some(uv) = s.item_uv else {
        return Vec::new();
    };
    let resting = s.swing <= 0.0;
    let flag = !resting && s.use_style != 0;
    // `PlayerDrawLayers.cs:3183`: `holdStyle != 0 && !pulley`, then the
    // `CanVisuallyHoldItem` override. Hanging on a rope suppresses the item.
    let flag2 = s.hold_style != 0 && !s.pulley && s.can_visually_hold;
    // `PlayerDrawLayers.cs:3194`: `shadow != 0`, `frozen`, `!(flag | flag2)`,
    // `num <= 0` (`heldItem.type`), `dead`, `noUseGraphic` and the wet/noWet
    // and Torch-God gates all return before any held sprite is emitted.
    if s.shadow != 0.0 || s.item_type <= 0 || s.item_size[0] <= 0.0 || !(flag || flag2) {
        return Vec::new();
    }
    if s.just_dropped_an_item || s.frozen || s.dead {
        return Vec::new();
    }
    if s.wet && s.held_no_wet {
        return Vec::new();
    }
    // `PlayerDrawLayers.cs:3194` (W4-f33): the Torch God event hides a held
    // torch at rest — `happyFunTorchTime && createTile == 4 &&
    // itemAnimation == 0`. The swing (`itemAnimation > 0`) keeps the sprite.
    if s.happy_fun_torch_time && s.held_create_tile == 4 && resting {
        return Vec::new();
    }
    // W4-f40 DOC-SWEEP — `heldItem.noUseGraphic` (`PlayerDrawLayers.cs:3194`):
    // the release lanterns/doves, boomerangs, spears, whips, kites, golf
    // balls, bombs and captured critters draw NO held sprite — the use
    // animation still runs (the arm swings, the shot fires), the projectile
    // is the visual. The gate reads the held kind (`s.item_type`, the C#
    // `heldItem.type`), not the swing phase.
    if crate::item::no_use_graphic(s.item_type as u16) {
        return Vec::new();
    }
    let (dir, mut anchor, mut rotation) = held_item_anchor(s);
    // `:3175`/`:3338-3361`: the 3476/4049 special switch reads the untruncated
    // `ItemLocation` before the useStyle arms rewrite the anchor/origin.
    let item_loc_anchor = anchor;
    let item_flip = dir < 0.0;
    let (w, h) = (s.item_size[0], s.item_size[1]);
    // `:3172`: `adjustedItemScale = drawPlayer.GetAdjustedItemScale(heldItem)`,
    // passed to every held-item `DrawData` (origin and destination scale).
    let scale = s.item_scale;
    let (ws, hs) = (w * scale, h * scale);
    let kind = s.item_type.max(0) as u16;
    let def = crate::registry::get(kind);
    let ranged = def.is_some_and(|d| d.ranged);
    // `:3159-3171`: `num` — the drawn kind after the `UsingBiomeTorches`
    // 8/966 remap (the held item's own properties still read `s.item_type`).
    let drawn_kind = held_drawn_kind(s);
    // `:3188-3193`: the pre-GetItemLight item colour (678 -> White) through
    // `DrawPlayer_27_HeldItem_ApplyStealthToColor`.
    let base_color = held_item_base_color(s);
    let base_color = held_item_stealth_color(s, base_color, flag, flag2, ranged);
    // `DrawPlayer_27_HeldItem` switch (`:3094-3159`): the per-item `vector2`
    // and the local glow `color` (`:3199-3272`), stealthed at `:3272`.
    let (item_off, glow_color) = item_draw_offset_color(s, dir, base_color);
    let glow_color = held_item_stealth_color(s, glow_color, flag, flag2, ranged);
    // `:3334`: `ItemSlot.GetItemLight(ref drawinfo.itemColor, heldItem, ...)`.
    let lit_color = get_item_light(base_color, s.item_type, s.ess_scale, s.disco, s.stealth);
    // `:3435` / `:3465` / `:3492` / `:3883`: the base pass colour is
    // `heldItem.GetAlpha(drawinfo.itemColor)`.
    let item_color = item_alpha_color(s, lit_color);
    // `PlayerDrawLayers.cs:3362-3379`: the Spirit Flame's special draw — the
    // item sheet full frame with origin `Size()/2` at
    // `Floor(ItemLocation + (W/2*dir, 0))`, four orbiting `GlowMask[218]`
    // ring copies, and the `(0.5,0.5,0.5,0.8)` MultiplyRGBA tint on the item.
    if drawn_kind == 3779 {
        let flip = dir < 0.0;
        // A07-0093 / `PlayerDrawSet.cs:1722-1728`: the default `itemEffect`
        // also carries `FlipVertically` under reversed gravity.
        let grav_flip = s.grav_dir < 0.0;
        // `rectangle2 = texture2D.Frame()`; `vector5 = (Width/2*dir, 0)`.
        let v5 = [(w as i32 / 2) as f32 * dir, 0.0];
        // `(ItemLocation - screenPosition + vector5).Floor()`.
        let base_pos = [(anchor[0] + v5[0]).floor(), (anchor[1] + v5[1]).floor()];
        let origin2 = [w * 0.5, h * 0.5];
        let (sin_r, cos_r) = rotation.sin_cos();
        let to_tl = [
            -(origin2[0] * scale * cos_r - origin2[1] * scale * sin_r),
            -(origin2[0] * scale * sin_r + origin2[1] * scale * cos_r),
        ];
        let mut out = Vec::new();
        if let Some(glow) = a.and_then(|a| player_glow_tex(a, 218)) {
            // `num4 = (miscCounter/75f * 2PI).ToRotationVector2().X`.
            let num4 = (s.misc_counter as f32 / 75.0 * std::f32::consts::TAU).cos();
            // `new Color(120,40,222,0) * (num4/2f*0.3f + 0.85f) * 0.5f`.
            let c1 = crate::render::special_tiles::xna_scale_color(
                [120, 40, 222, 0],
                num4 / 2.0 * 0.3 + 0.85,
            );
            let c2 = crate::render::special_tiles::xna_scale_color(c1, 0.5);
            let color = [
                c2[0] as f32 / 255.0,
                c2[1] as f32 / 255.0,
                c2[2] as f32 / 255.0,
                c2[3] as f32 / 255.0,
            ];
            // `GlowMask[218]` at `Floor(...) + (num5 * PI/2).ToRotationVector2() * 2`
            // (`num4 = 2f` reassigned before the loop).
            let uv_glow = flip_uv_v(flip_uv(sheet_px_uv(&glow, 0.0, 0.0, w, h), flip), grav_flip);
            for k in 0..4u32 {
                let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                let (sn, cs) = ang.sin_cos();
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: [
                        base_pos[0] + cs * 2.0 + to_tl[0],
                        base_pos[1] + sn * 2.0 + to_tl[1],
                    ],
                    size: [ws, hs],
                    uv: uv_glow,
                    color,
                    rotation,
                    dye: 0,
                });
            }
        }
        // `heldItem.GetAlpha(itemColor).MultiplyRGBA(new Color(new Vector4(0.5f, 0.5f, 0.5f, 0.8f)))`.
        let ga = [
            (item_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (item_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (item_color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            (item_color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        ];
        // `new Color(new Vector4(0.5f, 0.5f, 0.5f, 0.8f))`: truncating `* 255`.
        let m = crate::render::special_tiles::xna_multiply_rgba(ga, [127, 127, 127, 204]);
        out.push(LayerSprite {
            part: PlayerPart::HeldItem,
            pos: [base_pos[0] + to_tl[0], base_pos[1] + to_tl[1]],
            size: [ws, hs],
            uv: flip_uv_v(flip_uv(uv, flip), grav_flip),
            color: [
                m[0] as f32 / 255.0,
                m[1] as f32 / 255.0,
                m[2] as f32 / 255.0,
                m[3] as f32 / 255.0,
            ],
            rotation,
            dye: 0,
        });
        return out;
    }
    // `:3161`: `(width*0.5 - width*0.5*direction, height)`; useStyle tweaks.
    let mut origin = [w * 0.5 - w * 0.5 * dir, h];
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    match s.use_style {
        // `PlayerDrawLayers.cs:3267-3357`: the useStyle-5 draw. The staff
        // arm rotates by `itemRotation + PI/4*dir` around the bottom corner
        // (`origin (0,h)`; facing left swaps it to `(w,h)` and pulls X back
        // by `w`); the generic arm (bows, guns, non-staff magic weapons)
        // reads the grip from `Main.DrawPlayerItemPos` (`:3342-3350`):
        // position Y = the item's own grip offset, origin `(-num9, h/2)`
        // (mirrored `(w+num9, h/2)` facing left). The old default origin
        // `(0, h)` drew a 28-px bow 18 px too high - the floating bow.
        5 => {
            if is_staff(drawn_kind) {
                let mut num6 = s.item_rotation + 0.785 * dir;
                let mut num7 = 0.0f32;
                let mut num8 = 0.0f32;
                let mut origin4 = [0.0f32, h];
                match drawn_kind {
                    // `:3280-3283`.
                    3210 => {
                        num7 = 8.0 * -dir;
                        num8 = 2.0 * grav;
                    }
                    // `:3284-3288`: the quarter-turn vector, int-truncated. The
                    // angle is `itemRotation + PI/4*dir`, NOT the staff arm's
                    // `num6` (`itemRotation + 0.785*dir`, i.e. + PI/2*dir).
                    3870 => {
                        let (sin, cos) =
                            (s.item_rotation + std::f32::consts::FRAC_PI_4 * dir).sin_cos();
                        num7 = (cos * (-dir * 1.5) * 3.0) as i32 as f32;
                        num8 = (sin * grav * 3.0) as i32 as f32;
                    }
                    // `:3289-3292`.
                    3787 => num8 = (8.0 * grav * num6.cos()) as i32 as f32,
                    // `:3293-3297`.
                    6152 => {
                        let v = crate::bow_launch::rotated_by(
                            Vec2::new(-16.0 * dir, -4.0 * grav),
                            s.item_rotation as f64,
                        );
                        num7 = v.x;
                        num8 = v.y;
                    }
                    // `:3298-3302`.
                    3209 => {
                        let v = crate::bow_launch::rotated_by(
                            Vec2::new(-8.0 * dir, 0.0),
                            s.item_rotation as f64,
                        );
                        num7 = v.x;
                        num8 = v.y;
                    }
                    _ => {}
                }
                // `:3303-3319`: under reversed gravity the corner flips and
                // `num6` turns ±1.57; facing left swaps the corner and pulls
                // X back by `w`.
                if grav == -1.0 {
                    if dir < 0.0 {
                        num6 += 1.57;
                        origin4 = [w, 0.0];
                        num7 -= w;
                    } else {
                        num6 -= 1.57;
                        origin4 = [0.0, 0.0];
                    }
                } else if dir < 0.0 {
                    origin4 = [w, h];
                    num7 -= w;
                }
                rotation = num6;
                // `:3435`: `(int)(ItemLocation.X - screenPosition.X + origin5.X + num7)`.
                anchor = [
                    ((anchor[0] + origin4[0] + num7) as i32) as f32,
                    ((anchor[1] + num8) as i32) as f32,
                ];
                origin = origin4;
            } else if drawn_kind == 5118 {
                // `:3332-3341`: the charged blaster's own grip.
                rotation = s.item_rotation + 1.57 * dir;
                let v = crate::bow_launch::rotated_by(
                    Vec2::new(10.0 * dir, 4.0 * grav),
                    s.item_rotation as f64,
                );
                // `:3451`: `(int)(ItemLocation.X -... + spinningpoint.X)`.
                anchor = [
                    ((anchor[0] + v.x) as i32) as f32,
                    ((anchor[1] + v.y + h * 0.5) as i32) as f32,
                ];
                origin = [w * 0.5, h];
            } else {
                // `:3342-3350`: `Main.DrawPlayerItemPos`' grip.
                let grip = draw_player_item_pos(drawn_kind, w, h, grav);
                let num9 = grip[0] as i32 as f32;
                // `:3465`: `(int)(ItemLocation.Y - screenPosition.Y + vector11.Y)`
                // (`vector11.X` is 0, `vector11.Y` is the grip Y).
                anchor = [
                    (anchor[0] as i32) as f32,
                    ((anchor[1] + grip[1]) as i32) as f32,
                ];
                let half_h = ((h as i32) / 2) as f32;
                origin = if dir < 0.0 {
                    [w + num9, half_h]
                } else {
                    [-num9, half_h]
                };
            }
        }
        // `:3162-3174`: while animating, useStyle 9 grips at `(0.5, 0.4)` of
        // the frame; the eating/drinking items (Teacup 5009, CoffeeCup 5042,
        // RockCandy 5645) grip at `(0.26, 0.5)`, mirrored to `0.74` facing
        // left. At rest the default `(0.5W − 0.5W·dir, H)` origin is kept.
        9 if !resting => {
            let mut vector4 = [0.5f32, 0.4];
            if matches!(s.item_type, 5009 | 5042 | 5645) {
                vector4 = [0.26, 0.5];
                if dir < 0.0 {
                    vector4[0] = 1.0 - vector4[0];
                }
            }
            origin = [w * vector4[0], h * vector4[1]];
        }
        _ => {}
    }
    // `:3265-3269`: under reversed gravity the origin mirrors vertically
    // (`if (gravDir == -1f) origin.Y = rectangle.Height - origin.Y`). The
    // useStyle-5 arm draws from its own `origin5`/`origin7` (`:3381-3491`)
    // and never reads this `origin`, so it is skipped there.
    if grav < 0.0 && s.use_style != 5 {
        origin[1] = h - origin[1];
    }
    // `:3179`: `origin += vector2` — EXCEPT useStyle 5, whose draw arms read
    // origin4/origin7 only (`:3381-3491`), so the per-item `vector2`
    // (`Player.cs:52109-52266`, e.g. the 3349 (2,−2) nudge) never moves it.
    if s.use_style != 5 {
        // `:3175`: `vector = new Vector2((int)(ItemLocation.X - screenPosition.X),
        // (int)(ItemLocation.Y - screenPosition.Y))` — the screen anchor
        // truncates to whole pixels before the rotated top-left is computed.
        anchor = [(anchor[0] as i32) as f32, (anchor[1] as i32) as f32];
        origin[0] += item_off[0];
        origin[1] += item_off[1];
    }
    // `:3293-3302`: a useStyle-8 item always takes the quarter-turn
    // near-top grip — the C# block sits after `origin += vector2` and the
    // `flag | flag2` gate, not behind the swing (`itemAnimation > 0`), so a
    // club held at rest (holdStyle 1) is turned 90 degrees with the
    // `(2*dir, 2)` origin.
    if s.use_style == 8 {
        rotation -= std::f32::consts::FRAC_PI_2 * dir;
        origin[1] = 2.0;
        origin[0] += 2.0 * dir;
    }
    // `:3204-3210`: items 1827 (Bladed Glove) and 3352 on a display doll or
    // inanimate take the same vector3 grip override; `:3268-3270`: item 5466
    // (Dead Cells Swarm Grenade) always overrides the grip origin with
    // `vector3 = ((direction == -1) ? W - 6 : 6, H - 6)`, applied after
    // `origin += vector2` (`:3303-3306`).
    if drawn_kind == 5466
        || (s.is_display_doll_or_inanimate && matches!(drawn_kind, 1827 | 3352))
    {
        origin = [if dir < 0.0 { w - 6.0 } else { 6.0 }, h - 6.0];
    }
    // `PlayerDrawSet.cs:1699-1736`: the base `itemEffect` — direction sets
    // `FlipHorizontally`, gravDir −1 sets `FlipVertically`.
    let mut flip_h = dir < 0.0;
    let mut flip_v = grav < 0.0;
    // `PlayerDrawSet.cs:1737-1755`: the per-item `itemEffect` XOR — 4343/4344
    // toggle the horizontal flip, 3182/3184/3185/3782 both, 5118 both under
    // reversed gravity.
    if matches!(s.item_type, 4343 | 4344) {
        flip_h = !flip_h;
    } else if matches!(s.item_type, 3182 | 3184 | 3185 | 3782) {
        flip_h = !flip_h;
        flip_v = !flip_v;
    } else if s.item_type == 5118 && grav < 0.0 {
        flip_h = !flip_h;
        flip_v = !flip_v;
    }
    // `:3307-3328`: the 425/507 vanity swords override `itemEffect` by
    // gravDir: +1 → FlipVertically (+Horizontally facing left); −1 → None
    // (FlipHorizontally facing left).
    if matches!(drawn_kind, 425 | 507) {
        flip_v = grav > 0.0;
    }
    // `:3329-3333`: the umbrella pair drops 22 px against gravity and takes
    // the `-1.57 * (-direction) * gravDir` rotation once its item rotation is
    // non-zero.
    if matches!(drawn_kind, 946 | 4707) && rotation != 0.0 {
        anchor[1] -= 22.0 * grav;
        rotation = 1.57 * dir * grav;
    }
    // `:3222`: `ItemSlot.GetItemLight` + `heldItem.GetAlpha` are folded into
    // `held_item_color` / `item_alpha_color`.
    // `:3338-3361`: the Nebula Arcanum (3476) and Lawn Mower (4049) special
    // draws — the `Extra[64]` / `Extra[92]` frame strips replace the ordinary
    // item sprite (the C# `return`s without drawing it).
    if matches!(drawn_kind, 3476 | 4049) {
        // The C# cases sit before the `useStyle == 5` arm: the raw
        // `ItemLocation` anchor and the default `itemEffect` flip apply.
        let anchor = item_loc_anchor;
        let flip_h = item_flip;
        // A07-0093 / `PlayerDrawSet.cs:1722-1728`: FlipVertically under gravDir -1.
        let flip_v = s.grav_dir < 0.0;
        let mut out = Vec::new();
        let (sin_r, cos_r) = s.item_rotation.sin_cos();
        let color_f32 = |c: [u8; 4]| -> [f32; 4] {
            [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                c[3] as f32 / 255.0,
            ]
        };
        if drawn_kind == 3476 {
            if let Some(extra) = a.and_then(|a| a.extra_64) {
                let fw = extra.w;
                let fh = (extra.h / 9.0).floor();
                let row = (s.misc_counter % 54) / 6;
                let v6 = [(fw as i32 / 2) as f32 * dir, 0.0];
                let pos0 = [(anchor[0] + v6[0]).floor(), (anchor[1] + v6[1]).floor()];
                let o = [fw * 0.5 * scale, fh * 0.5 * scale];
                let tl = [
                    pos0[0] - (o[0] * cos_r - o[1] * sin_r),
                    pos0[1] - (o[0] * sin_r + o[1] * cos_r),
                ];
                let uv_e = flip_uv_v(
                    flip_uv(sheet_px_uv(&extra, 0.0, row as f32 * fh, fw, fh), flip_h),
                    flip_v,
                );
                let ga = [
                    (item_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (item_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (item_color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (item_color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                ];
                let m =
                    crate::render::special_tiles::xna_multiply_rgba(ga, [127, 127, 127, 204]);
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: tl,
                    size: [fw * scale, fh * scale],
                    uv: uv_e,
                    color: color_f32(m),
                    rotation: s.item_rotation,
                    dye: 0,
                });
                if let Some(glow) = a.and_then(|a| player_glow_tex(a, 195)) {
                    let alpha = def.map_or(0, |d| d.alpha).clamp(0, 255) as u8;
                    let gc = crate::render::special_tiles::xna_scale_color(
                        [250, 250, 250, alpha],
                        0.5,
                    );
                    let uv_g = flip_uv_v(
                        flip_uv(sheet_px_uv(&glow, 0.0, row as f32 * fh, fw, fh), flip_h),
                        flip_v,
                    );
                    out.push(LayerSprite {
                        part: PlayerPart::HeldItem,
                        pos: tl,
                        size: [fw * scale, fh * scale],
                        uv: uv_g,
                        color: color_f32(gc),
                        rotation: s.item_rotation,
                        dye: 0,
                    });
                }
            }
        } else if let Some(extra) = a.and_then(|a| a.extra_92) {
            let fw = extra.w;
            let fh = (extra.h / 4.0).floor();
            let row = (s.misc_counter % 20) / 5;
            let v7 = [
                (fw as i32 / 2) as f32 * dir - 10.0 * dir,
                8.0 * if s.grav_dir < 0.0 { -1.0 } else { 1.0 },
            ];
            let pos0 = [(anchor[0] + v7[0]).floor(), (anchor[1] + v7[1]).floor()];
            let o = [fw * 0.5 * scale, fh * 0.5 * scale];
            let tl = [
                pos0[0] - (o[0] * cos_r - o[1] * sin_r),
                pos0[1] - (o[0] * sin_r + o[1] * cos_r),
            ];
            let uv_e = flip_uv_v(
                flip_uv(sheet_px_uv(&extra, 0.0, row as f32 * fh, fw, fh), flip_h),
                flip_v,
            );
            out.push(LayerSprite {
                part: PlayerPart::HeldItem,
                pos: tl,
                size: [fw * scale, fh * scale],
                uv: uv_e,
                color: item_color,
                rotation: s.item_rotation,
                dye: 0,
            });
        }
        return out;
    }
    let (sin, cos) = rotation.sin_cos();
    let top_left = [
        anchor[0] - (origin[0] * scale * cos - origin[1] * scale * sin),
        anchor[1] - (origin[0] * scale * sin + origin[1] * scale * cos),
    ];
    let base_uv = flip_uv_v(flip_uv(uv, flip_h), flip_v);
    let mut out = vec![LayerSprite {
        part: PlayerPart::HeldItem,
        pos: top_left,
        size: [ws, hs],
        uv: base_uv,
        color: item_color,
        rotation,
        dye: 0,
    }];
    // `:3437-3441`: the Apprentice Staff T3 (3870) glow overlay; the C#
    // staff arm returns right after it (`:3442`).
    if s.use_style == 5 && is_staff(drawn_kind) {
        if drawn_kind == 3870 {
            if let Some(glow) = a.and_then(|a| player_glow_tex(a, 238)) {
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: top_left,
                    size: [ws, hs],
                    uv: flip_uv_v(
                        flip_uv(sheet_px_uv(&glow, 0.0, 0.0, w, h), flip_h),
                        flip_v,
                    ),
                    color: [1.0, 1.0, 1.0, 127.0 / 255.0],
                    rotation,
                    dye: 0,
                });
            }
        }
        return out;
    }
    // `:3444-3453`: the charged blaster (5118) draws its single base pass.
    if s.use_style == 5 && drawn_kind == 5118 {
        return out;
    }
    // `:3467-3471` (useStyle-5 generic) / `:3494-3498` (default): the
    // `heldItem.color != default(Color)` second pass with `Item.GetColor`
    // over the un-GetAlpha'd `drawinfo.itemColor`.
    let second = crate::render::te_furniture::te_item_color(
        kind,
        crate::ui::PlayerColors::from_tints(
            s.hair_color,
            s.skin_color,
            s.shirt_color,
            s.pants_color,
        ),
    );
    if second != [0, 0, 0, 0] {
        let lit_bytes = [
            (lit_color[0] * 255.0) as i32 as u8,
            (lit_color[1] * 255.0) as i32 as u8,
            (lit_color[2] * 255.0) as i32 as u8,
            (lit_color[3] * 255.0) as i32 as u8,
        ];
        let c = crate::render::te_furniture::item_get_color(second, lit_bytes);
        out.push(LayerSprite {
            part: PlayerPart::HeldItem,
            pos: top_left,
            size: [ws, hs],
            uv: base_uv,
            color: [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                c[3] as f32 / 255.0,
            ],
            rotation,
            dye: 0,
        });
    }
    if s.use_style == 5 {
        // `:3472-3478`: the useStyle-5 generic glow pass uses the local
        // `color3 = Color.White` through `ApplyStealthToColor` (`:3474-3475`).
        if let Some(g) = def.filter(|d| d.glow_mask >= 0) {
            if let Some(glow) = a.and_then(|a| player_glow_tex(a, g.glow_mask as u16)) {
                let color3 =
                    held_item_stealth_color(s, [1.0, 1.0, 1.0, 1.0], flag, flag2, ranged);
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: top_left,
                    size: [ws, hs],
                    uv: flip_uv_v(
                        flip_uv(sheet_px_uv(&glow, 0.0, 0.0, w, h), flip_h),
                        flip_v,
                    ),
                    color: color3,
                    rotation,
                    dye: 0,
                });
            }
        }
        // `:3479-3489`: the Onyx Blaster (3788) draws four orb copies of
        // `GlowMask[220]` around the grip, tinted
        // `new Color(80,40,252,0) * (num10/2*0.3 + 0.85) * 0.5` through
        // `ApplyStealthToColor` (`:3483`).
        if drawn_kind == 3788 {
            if let Some(glow) = a.and_then(|a| player_glow_tex(a, 220)) {
                let angle = (s.misc_counter as f32 / 75.0) * std::f32::consts::TAU;
                let num10 = angle.cos();
                let f1 = num10 / 2.0 * 0.3 + 0.85;
                let scale_byte = |v: u8| -> f32 {
                    let c1 = (v as f32 * f1) as i32 as u8;
                    let c2 = (c1 as f32 * 0.5) as i32 as u8;
                    c2 as f32 / 255.0
                };
                let color = [
                    scale_byte(80),
                    scale_byte(40),
                    scale_byte(252),
                    scale_byte(0),
                ];
                let color = held_item_stealth_color(s, color, flag, flag2, ranged);
                let (sin_r, cos_r) = rotation.sin_cos();
                let ox = origin[0] * scale * cos_r - origin[1] * scale * sin_r;
                let oy = origin[0] * scale * sin_r + origin[1] * scale * cos_r;
                let uv_orb = flip_uv_v(flip_uv(glow.uv, flip_h), flip_v);
                for k in 0..4u32 {
                    let a2 = k as f32 * std::f32::consts::FRAC_PI_2 + rotation;
                    let (s2, c2) = a2.sin_cos();
                    out.push(LayerSprite {
                        part: PlayerPart::HeldItem,
                        pos: [
                            anchor[0] + c2 * num10 - ox,
                            anchor[1] + s2 * num10 - oy,
                        ],
                        size: [glow.w * scale, glow.h * scale],
                        uv: uv_orb,
                        color,
                        rotation,
                        dye: 0,
                    });
                }
            }
        }
        return out;
    }
    // `:3499-3510`: the glowMask pass with the switch `color`; the rainbow
    // phaseblade/phasesaber pair (5670/5671) draws it once with
    // `GetPhaseColor(shoot)` and again with `drawColor: true` (A = 127).
    if let Some(g) = def.filter(|d| d.glow_mask >= 0) {
        if let Some(glow) = a.and_then(|a| player_glow_tex(a, g.glow_mask as u16)) {
            let glow_uv = flip_uv_v(
                flip_uv(sheet_px_uv(&glow, 0.0, 0.0, w, h), flip_h),
                flip_v,
            );
            let mut colors = vec![glow_color];
            if matches!(drawn_kind, 5670 | 5671) {
                let shoot = def.and_then(|d| d.projectile).unwrap_or(0);
                // `Item.cs:41289`: the LOCAL player's counter (`Main.LocalPlayer`).
                let c = crate::ui::slot::phase_color(shoot, s.local_misc_counter, true);
                let c = [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ];
                // `:3505-3506`: the second `drawColor` glow is stealthed too.
                colors.push(held_item_stealth_color(s, c, flag, flag2, ranged));
            }
            for color in colors {
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: top_left,
                    size: [ws, hs],
                    uv: glow_uv,
                    color,
                    rotation,
                    dye: 0,
                });
            }
        }
    }
    // `:3511-3539`: item 5462's charged-shot muzzle — while the selected
    // drawn projectile is active type 1040 a four-copy `GlowMask` ring sits
    // behind the grip and two `Extra[174]` bursts sit 37 px along the aim.
    if s.item_type == 5462 {
        if let Some(p) = s.selected_drawn_projectile {
            if p.active && p.kind == 1040 {
                let from_value = p.ai1;
                let remap = |v: f32, f0: f32, f1: f32, t0: f32, t1: f32| -> f32 {
                    let t = ((v - f0) / (f1 - f0)).clamp(0.0, 1.0);
                    t0 + (t1 - t0) * t
                };
                let amount = remap(from_value, 0.0, 30.0, 0.0, 1.0);
                let l_byte = |a: u8, b: u8| -> u8 {
                    (a as f32 + (b as f32 - a as f32) * amount) as i32 as u8
                };
                // `:3517`: `Color.Lerp(value2: new Color(255, 180, 60, 0),
                // value1: Color.Transparent, amount)` — value1 is (0,0,0,0),
                // so each channel ramps 0 -> target (A07-0092).
                let ring_bytes = [
                    l_byte(0, 255),
                    l_byte(0, 180),
                    l_byte(0, 60),
                    l_byte(0, 0),
                ];
                let num12 = remap(from_value, 20.0, 26.0, 0.0, 1.0)
                    * remap(from_value, 26.0, 32.0, 1.0, 0.0);
                let num13 = remap(from_value, 23.0, 29.0, 0.0, 1.0);
                let num13 = 1.0 - (1.0 - num13) * (1.0 - num13);
                let num14 = num13;
                let num15 = scale * (1.0 + num14 * 0.3);
                // `color * num12` (`new Color(...) * float`, truncating).
                let sc = |bytes: [u8; 4]| -> [f32; 4] {
                    let s2 = crate::render::special_tiles::xna_scale_color(bytes, num12);
                    [
                        s2[0] as f32 / 255.0,
                        s2[1] as f32 / 255.0,
                        s2[2] as f32 / 255.0,
                        s2[3] as f32 / 255.0,
                    ]
                };
                let (sin_r, cos_r) = rotation.sin_cos();
                if let Some(glow) = def
                    .filter(|d| d.glow_mask >= 0)
                    .and_then(|d| a.and_then(|a| player_glow_tex(a, d.glow_mask as u16)))
                {
                    let v = crate::bow_launch::rotated_by(
                        Vec2::new(dir, -grav),
                        rotation as f64,
                    );
                    let dist = num15 * 4.0 + 3.0;
                    let position = [anchor[0] - v.x * dist, anchor[1] - v.y * dist];
                    let ox = origin[0] * num15;
                    let oy = origin[1] * num15;
                    let tl = [
                        position[0] - (ox * cos_r - oy * sin_r),
                        position[1] - (ox * sin_r + oy * cos_r),
                    ];
                    let uv_g = flip_uv_v(
                        flip_uv(sheet_px_uv(&glow, 0.0, 0.0, w, h), flip_h),
                        flip_v,
                    );
                    let gcol = sc(ring_bytes);
                    for _ in 0..4u32 {
                        out.push(LayerSprite {
                            part: PlayerPart::HeldItem,
                            pos: tl,
                            size: [w * num15, h * num15],
                            uv: uv_g,
                            color: gcol,
                            rotation,
                            dye: 0,
                        });
                    }
                }
                if let Some(extra) = a.and_then(|a| a.extra_174) {
                    let v = crate::bow_launch::rotated_by(
                        Vec2::new(37.0 * dir, -37.0 * grav),
                        rotation as f64,
                    );
                    let position2 = [anchor[0] + v.x * scale, anchor[1] + v.y * scale];
                    let num18 = (1.0 - num14) * 0.85;
                    let fw = extra.w;
                    let fh = extra.h;
                    let uv_full = flip_uv_v(flip_uv(extra.uv, flip_h), flip_v);
                    for (s18, col) in [
                        (num18, sc(ring_bytes)),
                        (num18 * 0.92, sc([255, 255, 255, 255])),
                    ] {
                        let o = [fw * 0.5 * s18, fh * 0.5 * s18];
                        out.push(LayerSprite {
                            part: PlayerPart::HeldItem,
                            pos: [position2[0] - o[0], position2[1] - o[1]],
                            size: [fw * s18, fh * s18],
                            uv: uv_full,
                            color: col,
                            rotation: 0.0,
                            dye: 0,
                        });
                    }
                }
            }
        }
    }
    // A09-0163 / `PlayerDrawLayers.cs:3540-3586`: the `heldItem.flame` ItemFlame
    // pass — 7 tinted copies (3 for 4952) of `TextureAssets.ItemFlame[num]` at
    // the item placement, shifted by `player.itemFlamePos[i]`. The port has no
    // itemFlamePos table (its Main.rand jitter is zeroed — the documented
    // deviation in docs/ANALYSIS.md:96231-96233), so every copy sits at the
    // same `vector` anchor. `drawinfo.shadow != 0` already returned at the top
    // of this function (`s.shadow != 0.0`).
    if def.is_some_and(|d| d.flame) {
        if let Some(flame) = a.and_then(|a| a.item_flames.get(&(drawn_kind as u16)).copied()) {
            let mut color5 = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 0.0];
            let mut count = 7u32;
            let mut num21 = 0.0f32;
            match drawn_kind {
                // `Main.DiscoR/G/B` from the 0..1 `s.disco` state, byte-truncated.
                3045 => {
                    color5 = [
                        (s.disco[0].clamp(0.0, 1.0) * 255.0) as i32 as u8 as f32 / 255.0,
                        (s.disco[1].clamp(0.0, 1.0) * 255.0) as i32 as u8 as f32 / 255.0,
                        (s.disco[2].clamp(0.0, 1.0) * 255.0) as i32 as u8 as f32 / 255.0,
                        0.0,
                    ];
                }
                5293 => color5 = [50.0 / 255.0, 50.0 / 255.0, 100.0 / 255.0, 20.0 / 255.0],
                5353 => color5 = [1.0, 1.0, 1.0, 200.0 / 255.0],
                // `num19 = 3`, `num20 = 0.6` (num20 only scales the zeroed
                // itemFlamePos offsets, so it has no effect here).
                4952 => {
                    count = 3;
                    color5 = [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0, 0.0];
                }
                5322 => {
                    color5 = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 150.0 / 255.0];
                    num21 = -2.0 * dir;
                }
                _ => {}
            }
            // `DrawPlayer_27_HeldItem_ApplyStealthToColor(ref drawinfo, heldItem, flag, flag2, ref color5)`.
            let color5 = held_item_stealth_color(s, color5, flag, flag2, ranged);
            let flame_uv = flip_uv_v(
                flip_uv(sheet_px_uv(&flame, 0.0, 0.0, w, h), flip_h),
                flip_v,
            );
            let (sin_r, cos_r) = rotation.sin_cos();
            let to_tl = [
                -(origin[0] * scale * cos_r - origin[1] * scale * sin_r),
                -(origin[0] * scale * sin_r + origin[1] * scale * cos_r),
            ];
            for _ in 0..count {
                // `new Vector2((int)(vector.X + num22 + num21), (int)(vector.Y + num23))`
                // with num22 = num23 = 0 (itemFlamePos zeroed).
                let px = (anchor[0] + num21) as i32 as f32;
                let py = anchor[1] as i32 as f32;
                out.push(LayerSprite {
                    part: PlayerPart::HeldItem,
                    pos: [px + to_tl[0], py + to_tl[1]],
                    size: [ws, hs],
                    uv: flame_uv,
                    color: color5,
                    rotation,
                    dye: 0,
                });
            }
        }
    }
    out
}

/// `DrawPlayer_30_BladedGlove` (`PlayerDrawLayers.cs:3869-3888`): the claw
/// item (`Item.claw`, only 1827 — `Main.cs:6793-6795`) is drawn a second time
/// at `ItemLocation` with the plain `(0.5W − 0.5W·dir, H)` origin, i.e. no
/// use-style arc. It sits inside the `TorsoPlus/Minus` pair
/// (`LegacyPlayerRenderer.cs:205-246`), so the seated drop is applied here.
fn bladed_glove_layer(s: &PlayerCompositeState) -> Option<LayerSprite> {
    // `:3751`: `type > -1 && Item.claw[type] && shadow == 0`.
    if s.shadow != 0.0 || !(s.item_type > 0 && crate::melee_swing::is_claw(s.item_type)) {
        return None;
    }
    let uv = s.item_uv?;
    // `:3758`: `!frozen && (itemAnimation > 0 || (holdStyle != 0 && !pulley))
    // && type > 0 && !dead && !noUseGraphic && (!wet || !noWet)`.
    let claw_gate = !s.frozen
        && (s.swing > 0.0 || (s.hold_style != 0 && !s.pulley))
        && !s.dead
        && !crate::item::no_use_graphic(s.item_type as u16)
        && (!s.wet || !s.held_no_wet);
    if !claw_gate {
        return None;
    }
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let (w, h) = (s.item_size[0], s.item_size[1]);
    let scale = s.item_scale;
    let (_, mut anchor, _) = held_item_anchor(s);
    // The claw call (`LegacyPlayerRenderer.cs:241`) sits inside the
    // TorsoPlus/Minus pair (`:205-246`), so the seated torsoOffset applies.
    anchor[1] += seat_drop(s);
    // `PlayerDrawLayers.cs:3883`: `new Vector2((int)(ItemLocation.X -
    // screenPosition.X), (int)(ItemLocation.Y - screenPosition.Y))` — the
    // claw anchor is int-truncated toward zero before the rotated origin
    // subtraction.
    let anchor = [(anchor[0] as i32) as f32, (anchor[1] as i32) as f32];
    // `:3876`: `origin = (W*0.5 − W*0.5*dir, gravDir != -1f ? H : 0)`;
    // `:3877-3880`: a display doll / inanimate takes the vector3 grip.
    let origin = if s.is_display_doll_or_inanimate {
        [
            if dir < 0.0 { w - 6.0 } else { 6.0 },
            h - 6.0,
        ]
    } else {
        [
            w * 0.5 - w * 0.5 * dir,
            if s.grav_dir != -1.0 { h } else { 0.0 },
        ]
    };
    let rotation = s.item_rotation;
    let (sin, cos) = rotation.sin_cos();
    Some(LayerSprite {
        part: PlayerPart::HeldItem,
        pos: [
            anchor[0] - (origin[0] * scale * cos - origin[1] * scale * sin),
            anchor[1] - (origin[0] * scale * sin + origin[1] * scale * cos),
        ],
        size: [w * scale, h * scale],
        // A07-0096 / `PlayerDrawLayers.cs:3883`: `drawinfo.itemEffect`
        // (`PlayerDrawSet.cs:1699-1736` — `FlipVertically` under `gravDir == -1`;
        // item 1827 is not in the `:1737-1755` XOR set).
        uv: flip_uv_v(flip_uv(uv, dir < 0.0), s.grav_dir == -1.0),
        color: held_item_color(s),
        rotation,
        dye: 0,
    })
}

/// `Mount.Draw`'s per-type `drawType 3` frame override — the Wolf (`52`,
/// `Mount.cs:5681-5709`): while using an item the extra strip follows the
/// body row (clamped 1..4), with the `useStyle 13` / row-3 / row-0 fallback
/// to `_frame` and the `useStyle 12` half-swing pin to frame 3.
fn wolf_extra_frame(s: &PlayerCompositeState, frame: i32) -> i32 {
    if s.swing <= 0.0 {
        return frame;
    }
    let row = s.body_frame as i32;
    let use_style = s.use_style as i32;
    let mut num3 = row.clamp(1, 4);
    if num3 == 3 || row == 0 || use_style == 13 {
        num3 = frame;
    }
    if use_style == 12 && s.swing > 0.5 {
        num3 = 3;
    }
    num3
}

/// `Mount.Draw`'s per-type `drawType 3` frame override — the Velociraptor
/// (`54`, `Mount.cs:5642-5685`): body-row band while using, the `useStyle`
/// 12/8/11 -> 3 and 2/9/4/14 -> 2 pins, else the holdStyle 1/6 -> 3 and
/// 2 -> 2 rest bands.
fn velociraptor_extra_frame(s: &PlayerCompositeState, frame: i32) -> i32 {
    if s.swing <= 0.0 {
        return match s.hold_style {
            1 | 6 => 3,
            2 => 2,
            _ => frame,
        };
    }
    let row = s.body_frame as i32;
    let use_style = s.use_style as i32;
    let mut num3 = row.clamp(1, 4);
    if use_style == 12 && s.swing > 0.5 {
        num3 = 3;
    }
    if matches!(use_style, 2 | 9 | 4 | 14) {
        num3 = 2;
    }
    if matches!(use_style, 8 | 11) {
        num3 = 3;
    }
    num3
}

/// The `num3` the drawType's rect samples (`Mount.cs:5562-5716`): the four
/// passes (0/1/2/3) pick `_frame` or `_frameExtra` per mount type.
fn mount_frame_index(s: &PlayerCompositeState, m: MountDraw, draw_type: u8) -> i32 {
    let f = m.frame;
    let fe = m.frame_extra;
    match m.id {
        // `:5571-5578`: Scutlix — the eyes/eye-glow ride `_frameExtra`.
        9 => match draw_type {
            0 => f,
            2 | 3 => fe,
            _ => 0,
        },
        // `:5580-5587`: Santank.
        46 => match draw_type {
            2 => f,
            3 => fe,
            _ => 0,
        },
        // `:5656-5663`: Bee — the wings strip rides `_frameExtra`.
        5 => match draw_type {
            0 => f,
            1 => fe,
            _ => 0,
        },
        // `:5596-5612`: Golf cart.
        17 => match draw_type {
            0 => f,
            1 => fe,
            _ => 0,
        },
        // `:5686-5702`: Digging Molecart.
        39 => match draw_type {
            2 => f,
            3 => fe,
            _ => 0,
        },
        // `:5568-5570`: the Witch Broom's only band.
        23 => f,
        52 => {
            if draw_type == 3 {
                wolf_extra_frame(s, f)
            } else {
                f
            }
        }
        54 => {
            if draw_type == 3 {
                velociraptor_extra_frame(s, f)
            } else {
                f
            }
        }
        // `:5703-5712`: Chillet family — a sub-4 `_frame` shows the petting
        // frame 12 while the player is petting the mount; otherwise `_frame`.
        62 | 63 | 64 | 65 => {
            if f < 4 && s.petting_mount {
                12
            } else {
                f
            }
        }
        _ => f,
    }
}

/// The per-drawType frame count (`num4`): the C# overrides 17 -> 4 and the
/// Molecart's front extra -> 6 (`Mount.cs:5596-5612`, `:5686-5702`); every
/// other pass uses `MountData.totalFrames`.
fn mount_frame_count(row: &crate::mount::MountData, id: i32, draw_type: u8) -> i32 {
    // Only the override's own passes use the local `num4`; the other passes
    // keep `MountData.totalFrames` (the review's latent-mine fix).
    match id {
        17 => {
            if matches!(draw_type, 0 | 1) {
                4
            } else {
                row.total_frames.max(1)
            }
        }
        39 => match draw_type {
            2 => 3,
            3 => 6,
            _ => row.total_frames.max(1),
        },
        _ => row.total_frames.max(1),
    }
}

/// The shared `Mount.Draw` pass inputs (`Mount.cs:5568-5904`) after the
/// early-return gates: the pass sheet and band, the truncated screen anchor,
/// the row `Origin`, the `spriteEffects` pair, the `num9` rotation and the
/// final `drawColor`. Read by [`mount_strip`] and the per-type overlays of
/// [`mount_extra_layers`] (A07-0094).
#[derive(Clone, Copy)]
struct MountPass {
    idx: usize,
    row: &'static crate::mount::MountData,
    tex: BgTex,
    frames: i32,
    frame: i32,
    band_px: f32,
    band_h: f32,
    cx: f32,
    cy: f32,
    origin: [f32; 2],
    dir: f32,
    flip_h: bool,
    flip_v: bool,
    rotation: f32,
    color: [f32; 4],
}

/// `Mount.Draw`'s per-pass inputs: every early `return`/`None` of
/// `Mount.cs:5509-5904` (empty sheet, Rudolph idle front, the 0/9 fragment-3
/// shadow gate, Scutlix's empty charge) is kept so the overlays skip with the
/// base pass.
fn mount_pass(s: &PlayerCompositeState, a: &PlayerAssets, draw_type: u8) -> Option<MountPass> {
    let m = s.mount?;
    let idx = crate::mount::mount_index(m.id)?;
    let row = crate::mount::mount_data(m.id)?;
    // An empty sheet name is the C# `Asset<Texture2D>.Empty` default — the
    // drawType draws nothing (`Mount.cs:5509-5535`).
    let (tex_slot, sheet): (&Option<BgTex>, &str) = match draw_type {
        0 => (&a.mount_back[idx], row.back_sheet),
        1 => (&a.mount_back_extra[idx], row.back_extra_sheet),
        2 => (&a.mount_front[idx], row.front_sheet),
        _ => (&a.mount_front_extra[idx], row.front_extra_sheet),
    };
    if sheet.is_empty() {
        return None;
    }
    let tex = *tex_slot.as_ref()?;
    // `Mount.cs:5618-5621`: Rudolph's and Scutlix's extra strip (drawType
    // 3) does not draw while `shadow != 0`.
    if matches!(m.id, 0 | 9) && draw_type == 3 && s.shadow != 0.0 {
        return None;
    }
    // `:5520-5523`: Rudolph hides its FRONT strip (drawType 2) while idle;
    // the front extra (drawType 3) still draws.
    if draw_type == 2 && m.id == 0 && m.is_idle {
        return None;
    }
    let frames = mount_frame_count(row, m.id, draw_type);
    // `Mount.cs:5785-5790`: `int num7 = num5 / num4` (INTEGER division),
    // `Rectangle(0, num7 * num3, textureWidth, num7)` and `Height -= 2`.
    let band_px = (tex.h as i32 / frames).max(0) as f32;
    let band_h = band_px - 2.0;
    let frame = mount_frame_index(s, m, draw_type).clamp(0, frames - 1);
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    // `Mount.cs:5622-5629`: `Position += (drawPlayer.width / 2 + XOffset *
    // direction, drawPlayer.height / 2 + YOffset + PlayerOffset)` on the
    // already-`HeightOffsetVisual`-shifted `drawinfo.Position`. `width` and
    // `height` are the LIVE hitbox (the `PlayerSize` delegates shrink Rat to
    // 14x14, Bat to 20x18 and Pixie to 8x14, `Mount.cs:6317-6330`,
    // `DelegateMethods.cs:165-175,191-195`), not `20 x (42 + heightBoost)`.
    // `Mount.cs:5628-5629`: `(int)(Position.X - screenPosition.X +
    // (float)(drawPlayer.width / 2) + num)` — the hitbox half is an integer
    // division and the summed centre truncates toward zero before the origin
    // subtraction.
    let half_w = (s.player_size[0] * 0.5).floor();
    let half_h = (s.player_size[1] * 0.5).floor();
    let cx = (s.position[0] + half_w + row.x_offset as f32 * dir).trunc();
    let cy = (s.position[1]
        + half_h
        + row.y_offset as f32
        + m.player_offset as f32
        // `DrawPlayer_23_MountFront` sits inside the TorsoPlus/Minus pair
        // (`LegacyPlayerRenderer.cs:205-234`), so the seated drop rides the
        // front passes (2/3) only; drawType 0/1 are outside it.
        + if draw_type >= 2 { seat_drop(s) } else { 0.0 })
        .trunc();
    // C0457 / `Mount.cs:626`: `Origin` =
    // `(textureWidth / 2, textureHeight / (2 * totalFrames))` — reads the row's
    // `_data.totalFrames` (3 for the Digging Molecart front-extra strip), NOT
    // the per-pass frame-count override `num4` (6) that slices the bands.
    let origin = [tex.w / 2.0, tex.h / (2.0 * row.total_frames.max(1) as f32)];
    // `Mount.cs:5791-5824`: the per-type `drawColor` overrides; type 61's
    // `drawType 3` reads the local player's `whoAmI` name.
    // A07-0086 / `PlayerDrawSet.cs:1594`: `colorMount = Color.Multiply(colorMount, num²)`
    // (A07-0095 is covered by this same multiply).
    let base = stealth_color_mul(s, [s.light[0], s.light[1], s.light[2], 1.0]);
    let mut color = base;
    match (m.id, draw_type) {
        (0, 3) => color = [1.0, 1.0, 1.0, 1.0],
        // `:5799-5808`: Scutlix (9) drawType 3 — draw nothing while
        // `_abilityCharge == 0`, else `Color.Multiply(Color.White, charge /
        // abilityChargeMax)` with `A = 0` (byte-truncated like `Color.Multiply`).
        (9, 3) => {
            if m.ability_charge_ratio <= 0.0 {
                return None;
            }
            let r = ((255.0 * m.ability_charge_ratio).min(255.0) as i32) as f32 / 255.0;
            color = [r, r, r, 0.0];
        }
        (7, 3) => {
            // A07-0213 / `:5810-5815`: `new Color(250, 250, 250, 255) * stealth
            // * (1 - shadow)` — a single `(1 - shadow)`; this override replaces
            // `drawColor` wholesale, so the pass comes from `apply_shadow`.
            // C0943: Mount.Draw reads the RAW `drawPlayer.stealth` (0..1), not
            // the PlayerDrawSet-derived `drawinfo.stealth` (`draw_stealth`).
            let sc = s.stealth;
            let c = 250.0 / 255.0 * sc;
            color = [c, c, c, sc];
        }
        (61, _) => {
            // `:5816-5824`: `new Color(drawColor.ToVector4() * 0.5 + 0.5)`;
            // drawType 3 replaces it with
            // `GetFairyQueenWeaponsColorFull(whoAmI, Center, 0.41, 1, 0.15, 1, 0.7)`
            // with `A *= 0.65`, then `drawColor *= stealth * (1 - shadow)`.
            let mut c = [
                base[0] * 0.5 + 0.5,
                base[1] * 0.5 + 0.5,
                base[2] * 0.5 + 0.5,
                base[3] * 0.5 + 0.5,
            ];
            if draw_type == 3 {
                // `:5820`: `GetFairyQueenWeaponsColorFull(drawPlayer.whoAmI,
                // ...)` -> `Main.player[whoAmI]`: the dev-name switch reads the
                // local player's name (`App.player_name`, published each frame
                // by `set_fairy_player_name`); a non-dev name is the generic
                // HSL path (`Projectile.cs:21695-21705`).
                let center = player_center(s);
                let p = Vec2::new(center[0], center[1]);
                let fq = crate::mount_dust::fairy_queen_weapons_color_full(
                    fairy_player_name().unwrap_or("Player"),
                    true,
                    p,
                    p,
                    0.41,
                    1.0,
                    0.15,
                    1.0,
                    0.7,
                );
                c = [
                    fq.r as f32 / 255.0,
                    fq.g as f32 / 255.0,
                    fq.b as f32 / 255.0,
                    fq.a as f32 / 255.0 * 0.65,
                ];
            }
            let sc = s.stealth * (1.0 - s.shadow);
            color = [c[0] * sc, c[1] * sc, c[2] * sc, c[3] * sc];
        }
        _ => {}
    }
    // `Mount.cs:5895-5904`: the `spriteEffects` override — type 7 is never
    // flipped and type 8 only flips the right-facing front pass (both replace
    // `playerEffect`, so neither gets `FlipVertically`); every other type
    // keeps `playerEffect`, whose `FlipVertically` is set whenever
    // `gravDir == -1` (`PlayerDrawSet.cs:1718-1729` — A07-0096); then `Cart`
    // (every `MountData.minecart` row) resets to `playerEffect` and toggles
    // `FlipHorizontally` when `Math.Sign(drawPlayer.velocity.X) == -direction`.
    let flip_v = !matches!(m.id, 7 | 8) && s.grav_dir == -1.0;
    let base_flip = match m.id {
        7 => false,
        8 => dir > 0.0 && draw_type == 2,
        _ => dir < 0.0,
    };
    let flip_h = if row.minecart {
        let vx_sign = if s.velocity_x > 0.0 {
            1.0
        } else if s.velocity_x < 0.0 {
            -1.0
        } else {
            0.0
        };
        let player_flip = dir < 0.0;
        if vx_sign == -dir {
            !player_flip
        } else {
            player_flip
        }
    } else {
        base_flip
    };
    // `Mount.cs:5870-5890`: the `num9` rotation switch — type 7 rides
    // `drawPlayer.fullRotation`; the Drill (8) drawType 0 the outer-ring
    // rotation and drawType 3 `diodeRotation - fullRotation`.
    let rotation = match (m.id, draw_type) {
        (8, 0) => m.drill_outer_ring_rotation,
        (8, 3) => m.drill_diode_rotation - s.full_rotation,
        (7, _) => s.full_rotation,
        _ => 0.0,
    };
    Some(MountPass {
        idx,
        row,
        tex,
        frames,
        frame,
        band_px,
        band_h,
        cx,
        cy,
        origin,
        dir,
        flip_h,
        flip_v,
        rotation,
        color,
    })
}

/// `anchor - R(rotation) * origin`: the top-left of an XNA
/// `Draw(position, ..., rotation, origin, scale)` quad (the rotated-sprite
/// contract of `push_layers`).
fn mount_top_left(anchor: [f32; 2], origin: [f32; 2], rotation: f32) -> [f32; 2] {
    if rotation == 0.0 {
        [anchor[0] - origin[0], anchor[1] - origin[1]]
    } else {
        let (sin_r, cos_r) = rotation.sin_cos();
        [
            anchor[0] - (origin[0] * cos_r - origin[1] * sin_r),
            anchor[1] - (origin[0] * sin_r + origin[1] * cos_r),
        ]
    }
}

/// A07-0219 / `DrawPlayer_02_MountBehindPlayer` (`PlayerDrawLayers.cs:219-228`):
/// `DrawTiedBalloons` (`:2887-2901`, mount 34, `Extra[141]` 3-frame sheet at
/// `MountedCenter + (0, 4)`) and `DrawMeowcartTrail` (`:2964-3008`, mount 33,
/// `Projectile[250]` ribbon over the 20 newest advanced-shadow slots). Both run
/// before the mount `drawType` 0/1 passes and carry no dye shader.
fn mount_behind_trail_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    let Some(m) = s.mount else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if m.id == 34 {
        if let Some(tex) = a.extra_141 {
            let band = tex.h / 3.0;
            // `:2894`: `(int)(GlobalTimeWrappedHourly * 3f + position.X / 50f)
            // % 3`; `position.X` = `MountedCenter.X - width / 2`.
            let px = s.mounted_center[0] - s.player_size[0] * 0.5;
            let frame = ((s.global_time * 3.0 + px / 50.0).trunc() as i32).rem_euclid(3);
            let dv = (tex.uv[3] - tex.uv[1]) / 3.0;
            let uv = [
                tex.uv[0],
                tex.uv[1] + dv * frame as f32,
                tex.uv[2],
                tex.uv[1] + dv * (frame + 1) as f32,
            ];
            let anchor = [s.mounted_center[0], s.mounted_center[1] + 4.0];
            // `value.Frame(1, 3, 0, frameY)`: `origin = (frameWidth / 2 int,
            // frameHeight)`.
            let origin = [(tex.w as i32 / 2) as f32, band];
            let rotation = -s.velocity_x * 0.1 - s.full_rotation;
            out.push(LayerSprite {
                part: PlayerPart::MountTrail,
                pos: mount_top_left(anchor, origin, rotation),
                size: [tex.w, band],
                uv: flip_uv_v(flip_uv(uv, s.facing < 0.0), s.grav_dir < 0.0),
                // `colorMount` = `colorArmorBody` (`PlayerDrawSet.cs:453`), the
                // same body-light tint the mount strips use.
                color: [s.light[0], s.light[1], s.light[2], 1.0],
                rotation,
                dye: 0,
            });
        }
    }
    // `:2966`: `mount.Type == 33 && !(shadow > 0f)`.
    if m.id == 33 && s.shadow <= 0.0 {
        if let Some(tex) = a.projectile_250 {
            // `:2968`: `Math.Min(availableAdvancedShadowsCount - 1, 20)`.
            let num = (s.advanced_shadow_count - 1).min(20);
            if num > 0 {
                let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
                let mut num2 = 0.0f32;
                for k in (1..=num).rev() {
                    let p1 = s.advanced_shadow_pos[k as usize];
                    let p2 = s.advanced_shadow_pos[(k - 1) as usize];
                    num2 += ((p1[0] - p2[0]).powi(2) + (p1[1] - p2[1]).powi(2)).sqrt();
                }
                let num4 = (num2 / 160.0).clamp(0.0, 1.0);
                // `:2986`: `vector3` is overwritten with `Vector2.Zero`, so
                // only `vector4 = RotatedRelativePoint(Center + vector2) -
                // position` survives. A mounted player never sleeps
                // (`fullRotation == 0`, not sitting), so `RotatedRelativePoint`
                // with the default `addGfxOffY` is `pos + (0, gfxOffY)`;
                // `Center - position` is `(w/2, h/2)` and `vector2` is
                // `(-direction * 10, 15)` (`:2981-2987`).
                let vector4 = [
                    s.player_size[0] * 0.5 - dir * 10.0,
                    s.player_size[1] * 0.5 + 15.0 + s.gfx_off_y,
                ];
                for k in (1..=num).rev() {
                    let p1 = s.advanced_shadow_pos[k as usize];
                    let p2 = s.advanced_shadow_pos[(k - 1) as usize];
                    let pos = [p1[0] + vector4[0], p1[1] + vector4[1]];
                    let pos2 = [p2[0] + vector4[0], p2[1] + vector4[1]];
                    // `:2998-3004`: rotation = `(pos2 - pos).ToRotation() - PI/2`,
                    // scale = `(1.5, dist / Value.Height)`, origin = `(W/2, 0)`,
                    // tint = `Color.White (A = 127) * (1 - k/num)^2 * num4`.
                    let rotation = (pos2[1] - pos[1]).atan2(pos2[0] - pos[0])
                        - std::f32::consts::FRAC_PI_2;
                    let dist = ((pos2[0] - pos[0]).powi(2) + (pos2[1] - pos[1]).powi(2)).sqrt();
                    let num7 = 1.0 - k as f32 / num as f32;
                    let f = num7 * num7 * num4;
                    // `Vector2 origin = new Vector2(value.Width / 2, 0f)` then
                    // scaled by `scale.X = 1.5`.
                    let origin = [(tex.w as i32 / 2) as f32 * 1.5, 0.0];
                    out.push(LayerSprite {
                        part: PlayerPart::MountTrail,
                        pos: mount_top_left(pos, origin, rotation),
                        size: [tex.w * 1.5, dist],
                        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir < 0.0),
                        color: [f, f, f, 127.0 / 255.0 * f],
                        rotation,
                        dye: 0,
                    });
                }
            }
        }
    }
    out
}

/// One of the four mount passes (`Mount.Draw` `Mount.cs:5501-5735`): a
/// vertical-strip frame, `frameH = textureHeight / num4`, the drawn band
/// cropped by the vanilla `Height -= 2` (`:5722`). The frame center lands at
/// `player.center + (xOffset * direction, yOffset + PlayerOffset)`
/// (`:5554-5561`, origin `:622`). Draw types: 0 back, 1 back extra, 2 front,
/// 3 front extra (`:5509-5535`); the extra strips carry the Wolf's
/// `Extra_254`, the Scutlix eye glow, the Bee wings and the Santank turret.
fn mount_strip(s: &PlayerCompositeState, a: &PlayerAssets, draw_type: u8) -> Option<LayerSprite> {
    let m = s.mount?;
    // `Mount.cs:5975-5991`, `:5993`: the Coffin (38) drawType 0 draws
    // `Extra[151]` in place of the base strip (`flag2 = true`) and skips the
    // glow add; [`mount_extra_layers`] emits that overlay.
    if m.id == 38 && draw_type == 0 {
        return None;
    }
    let p = mount_pass(s, a, draw_type)?;
    let y0 = p.band_px * p.frame as f32;
    let v0 = p.tex.uv[1] + (p.tex.uv[3] - p.tex.uv[1]) * (y0 / p.tex.h);
    let uv = [
        p.tex.uv[0],
        v0,
        p.tex.uv[2],
        v0 + (p.tex.uv[3] - p.tex.uv[1]) * (p.band_h / p.tex.h),
    ];
    Some(LayerSprite {
        part: PlayerPart::Mount,
        // `Mount.cs:5891`: `Origin` = `(textureWidth / 2, textureHeight / (2 *
        // totalFrames))`; the layer's top-left is the anchor minus
        // `R(rotation) * origin`.
        pos: mount_top_left([p.cx, p.cy], p.origin, p.rotation),
        size: [p.tex.w, p.band_h],
        // A07-0096 / `Mount.cs:5895-5900`: `playerEffect` carries
        // `FlipVertically` under `gravDir == -1` for every type but 7/8.
        uv: flip_uv_v(flip_uv(uv, p.flip_h), p.flip_v),
        color: p.color,
        rotation: p.rotation,
        dye: 0,
    })
}

/// The `n`-frame vertical strip's band UV (`Rectangle(0, bandPx * frame,
/// width, bandPx - 2)`) on the sheet's own dimensions; returns
/// `(uv, bandPx, bandH)` (`Mount.cs:5804-5809`, `:5965-5969`).
fn mount_strip_band(tex: BgTex, frames: i32, frame: i32) -> ([f32; 4], f32, f32) {
    let frames = frames.max(1);
    let band_px = (tex.h as i32 / frames).max(0) as f32;
    let band_h = band_px - 2.0;
    let f = frame.clamp(0, frames - 1);
    let y0 = band_px * f as f32;
    let v0 = tex.uv[1] + (tex.uv[3] - tex.uv[1]) * (y0 / tex.h);
    (
        [
            tex.uv[0],
            v0,
            tex.uv[2],
            v0 + (tex.uv[3] - tex.uv[1]) * (band_h / tex.h),
        ],
        band_px,
        band_h,
    )
}

/// A07-0094 / `Mount.Draw`'s per-type switches (`Mount.cs:5906-6138`): the
/// overlays are returned as `(before_base, after_glow)` — the first switch
/// (50/35/38) adds before the base strip, the second (50/45/17/23/8) after
/// the base + glow pair. Coffin (38) drawType 0 replaces the base pass
/// (`flag2`, see [`mount_strip`]).
fn mount_extra_layers(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    draw_type: u8,
) -> (Vec<LayerSprite>, Vec<LayerSprite>) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    let Some(m) = s.mount else {
        return (before, after);
    };
    if !matches!(
        (m.id, draw_type),
        (50, 0) | (35, 2) | (38, 0) | (45, 0) | (17, 1) | (23, 0) | (8, 3)
    ) {
        return (before, after);
    }
    let Some(p) = mount_pass(s, a, draw_type) else {
        return (before, after);
    };
    let sprite = |anchor: [f32; 2],
                  origin: [f32; 2],
                  size: [f32; 2],
                  uv: [f32; 4],
                  color: [f32; 4],
                  rotation: f32| LayerSprite {
        part: PlayerPart::Mount,
        pos: mount_top_left(anchor, origin, rotation),
        size,
        uv,
        color,
        rotation,
        dye: 0,
    };
    match (m.id, draw_type) {
        // `Mount.cs:5908-5921` + `:6007-6025`: Queen Slime (50) drawType 0 —
        // `Extra[207]` at `Position + (0, 8 - PlayerOffset + 20)` BEFORE the
        // base strip, then `Extra[205]` at `Position` and `Extra[206]` at the
        // same `+ (0, 28 - PlayerOffset)` after it. `Extra[207]`/`[206]` read
        // `_frameExtra` (the 4-frame flight fan, `:4089-4110`); `Extra[205]`
        // repeats the base band (`_frame`).
        (50, 0) => {
            let y_extra = [p.cx, p.cy + 28.0 - m.player_offset as f32];
            let fe = m.frame_extra.clamp(0, p.frames - 1);
            let frac_uv = |tex: &BgTex, frame: i32| {
                let y_px = p.band_px * frame as f32;
                let dv = tex.uv[3] - tex.uv[1];
                let v0 = tex.uv[1] + dv * (y_px / p.tex.h);
                [tex.uv[0], v0, tex.uv[2], v0 + dv * (p.band_h / p.tex.h)]
            };
            if let Some(tex) = a.extra_207 {
                let uv = flip_uv_v(flip_uv(frac_uv(&tex, fe), p.flip_h), p.flip_v);
                before.push(sprite(
                    y_extra,
                    p.origin,
                    [p.tex.w, p.band_h],
                    uv,
                    p.color,
                    p.rotation,
                ));
            }
            if let Some(tex) = a.extra_205 {
                let uv = flip_uv_v(flip_uv(frac_uv(&tex, p.frame), p.flip_h), p.flip_v);
                after.push(sprite(
                    [p.cx, p.cy],
                    p.origin,
                    [p.tex.w, p.band_h],
                    uv,
                    p.color,
                    p.rotation,
                ));
            }
            if let Some(tex) = a.extra_206 {
                let uv = flip_uv_v(flip_uv(frac_uv(&tex, fe), p.flip_h), p.flip_v);
                after.push(sprite(
                    y_extra,
                    p.origin,
                    [p.tex.w, p.band_h],
                    uv,
                    p.color,
                    p.rotation,
                ));
            }
        }
        // `Mount.cs:5922-5974`: Pirate Minecart (35) drawType 2 —
        // `Extra[142]` (`Frame(1, 8, 0, extraFrameMountData.frame)`) at
        // `Position + (-36|+36, -26)` BEFORE the base strip; `+36` when
        // `spriteEffects` has `FlipHorizontally`.
        (35, 2) => {
            if let Some(tex) = a.extra_142 {
                let (uv, _bp, bh) = mount_strip_band(tex, 8, s.mount_pirate_frame);
                let dx = if p.flip_h { 36.0 } else { -36.0 };
                let uv = flip_uv_v(flip_uv(uv, p.flip_h), p.flip_v);
                before.push(sprite(
                    [p.cx + dx, p.cy - 26.0],
                    p.origin,
                    [tex.w, bh],
                    uv,
                    p.color,
                    p.rotation,
                ));
            }
        }
        // `Mount.cs:5975-5991`: Coffin (38) drawType 0 — `Extra[151]` (full
        // frame) at `Position + (0|22, -10)` (the `22` under
        // `FlipHorizontally`) replaces the base strip.
        (38, 0) => {
            if let Some(tex) = a.extra_151 {
                let dx = if p.flip_h { 22.0 } else { 0.0 };
                let uv = flip_uv_v(flip_uv(tex.uv, p.flip_h), p.flip_v);
                before.push(sprite(
                    [p.cx + dx, p.cy - 10.0],
                    p.origin,
                    [tex.w, tex.h],
                    uv,
                    p.color,
                    p.rotation,
                ));
            }
        }
        // `Mount.cs:6026-6050`: Spooky Wood (45) drawType 0, shadow 0 — two
        // afterimages of the glow sheet's frame 3 (`Rectangle(0, num7 * 3,
        // textureWidth, num7)`), tinted `(255,220,220,200)` at scale 1.1 while
        // `|vx| > DashSpeed * 0.9`, else the glow tint `drawColor * 0.25 +
        // 0.75` at scale 1. The C# jitters each copy by `Main.rand.Next(-10,
        // 11) * 0.1` on both axes; the port's layer pass is RNG-free, so the
        // copies share `Position`.
        (45, 0) if s.shadow == 0.0 => {
            if let Some(tex) = a.mount_back_glow[p.idx] {
                let dash = s.velocity_x.abs() > p.row.dash_speed * 0.9;
                let (color, scale) = if dash {
                    ([1.0, 220.0 / 255.0, 220.0 / 255.0, 200.0 / 255.0], 1.1f32)
                } else {
                    (
                        [
                            p.color[0] * 0.25 + 0.75,
                            p.color[1] * 0.25 + 0.75,
                            p.color[2] * 0.25 + 0.75,
                            p.color[3] * 0.25 + 0.75,
                        ],
                        1.0f32,
                    )
                };
                let dv = tex.uv[3] - tex.uv[1];
                let v0 = tex.uv[1] + dv * (p.band_px * 3.0 / p.tex.h);
                let uv = [
                    tex.uv[0],
                    v0,
                    tex.uv[2],
                    v0 + dv * (p.band_h / p.tex.h),
                ];
                let uv = flip_uv_v(flip_uv(uv, p.flip_h), p.flip_v);
                let origin = [p.origin[0] * scale, p.origin[1] * scale];
                for _ in 0..2 {
                    after.push(sprite(
                        [p.cx, p.cy],
                        origin,
                        [tex.w * scale, p.band_h * scale],
                        uv,
                        color,
                        p.rotation,
                    ));
                }
            }
        }
        // `Mount.cs:6051-6064`: Golf Cart (17) drawType 1 — the extra sheet's
        // frame 3 re-added as `White * 1` with `A = 0` (the cart's light
        // quad). `ShouldGolfCartEmitLight()` is always true (`:4713-4716`).
        (17, 1) => {
            let (uv, _bp, bh) = mount_strip_band(p.tex, 4, 3);
            let uv = flip_uv_v(flip_uv(uv, p.flip_h), p.flip_v);
            after.push(sprite(
                [p.cx, p.cy],
                p.origin,
                [p.tex.w, bh],
                uv,
                [1.0, 1.0, 1.0, 0.0],
                p.rotation,
            ));
        }
        // `Mount.cs:6066-6092`: Witch Broom (23) drawType 0 — the 2-frame
        // `Extra[114]` trinket (frame 0 at `Position + (29 * direction, -4)`,
        // origin `((frameW - 2) / 2, 0)`) at `GetWitchBroomTrinketRotation`,
        // then its four zero-alpha orbit copies (frame 1, `color4` alpha 0)
        // around the same anchor at radius `cos(miscCounter / 75 * 2π)`.
        (23, 0) => {
            if let Some(tex) = a.extra_114 {
                let fw = tex.w * 0.5;
                let w2 = fw - 2.0;
                let origin = [w2 * 0.5, 0.0];
                let vx = [p.cx + 29.0 * p.dir, p.cy - 4.0];
                let rot = crate::mount_dust::witch_broom_trinket_rotation(
                    s.velocity_x,
                    s.misc_counter,
                    s.wind_for_visuals,
                    s.wind_in_place,
                );
                let du = (tex.uv[2] - tex.uv[0]) / tex.w;
                let frame_uv = |x_px: f32| {
                    [
                        tex.uv[0] + du * x_px,
                        tex.uv[1],
                        tex.uv[0] + du * (x_px + w2),
                        tex.uv[3],
                    ]
                };
                let uv0 = flip_uv_v(flip_uv(frame_uv(0.0), p.flip_h), p.flip_v);
                after.push(sprite(
                    [vx[0].floor(), vx[1].floor()],
                    origin,
                    [w2, tex.h],
                    uv0,
                    p.color,
                    rot,
                ));
                let tau = std::f32::consts::TAU;
                let num13 = (s.misc_counter as f32 / 75.0 * tau).cos();
                let k = (num13 / 8.0 + 0.5) * 0.8;
                let color4 = [
                    80.0 / 255.0 * k,
                    70.0 / 255.0 * k,
                    40.0 / 255.0 * k,
                    0.0,
                ];
                let uv1 = flip_uv_v(flip_uv(frame_uv(fw), p.flip_h), p.flip_v);
                for l in 0..4u32 {
                    let ang = l as f32 * (std::f32::consts::PI / 2.0);
                    let (sn, cs) = ang.sin_cos();
                    let anchor = [
                        (vx[0] + cs * num13).floor(),
                        (vx[1] + sn * num13).floor(),
                    ];
                    after.push(sprite(
                        anchor,
                        origin,
                        [w2, tex.h],
                        uv1,
                        color4,
                        rot,
                    ));
                }
            }
        }
        // `Mount.cs:6093-6137`: Drill (8) drawType 3 — for every latched beam
        // (`curTileTarget != (-1, -1)`) two `MagicPixel` quads from the rotated
        // `drillDiodePoint1`/`drillDiodePoint2` (`(36, -6)`/`(36, 8)`) to the
        // target tile centre: CornflowerBlue then LightGreen, `A = 128`,
        // `* 0.5`, scale `(2, length)`, rotation `atan2 - π/2`, no effects.
        (8, 3) => {
            let (sin_d, cos_d) = m.drill_diode_rotation.sin_cos();
            for &(tx, ty) in s.mount_beams.iter() {
                if (tx, ty) == (-1, -1) {
                    continue;
                }
                let target = [tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0];
                for j in 0..2 {
                    let raw = if j == 0 {
                        [36.0f32, -6.0]
                    } else {
                        [36.0f32, 8.0]
                    };
                    let v6 = [
                        raw[0] * cos_d - raw[1] * sin_d,
                        raw[0] * sin_d + raw[1] * cos_d,
                    ];
                    let v = [target[0] - p.cx - v6[0], target[1] - p.cy - v6[1]];
                    let rot = v[1].atan2(v[0]) - std::f32::consts::FRAC_PI_2;
                    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
                    let rgb = if j == 0 {
                        [100.0f32, 149.0, 237.0]
                    } else {
                        [144.0f32, 238.0, 144.0]
                    };
                    let color = [
                        rgb[0] / 255.0 * 0.5,
                        rgb[1] / 255.0 * 0.5,
                        rgb[2] / 255.0 * 0.5,
                        128.0 / 255.0 * 0.5,
                    ];
                    after.push(LayerSprite {
                        part: PlayerPart::Mount,
                        pos: [p.cx + v6[0], p.cy + v6[1]],
                        size: [2.0, len],
                        uv: LAYER_WHITE_UV,
                        color,
                        rotation: rot,
                        dye: 0,
                    });
                }
            }
        }
        _ => {}
    }
    (before, after)
}

/// The back (drawType 0) / front (drawType 2) pass — the wrapper the tests
/// and the body order share; the extra passes go through [`mount_strip`].
fn mount_layer(s: &PlayerCompositeState, a: &PlayerAssets, front: bool) -> Option<LayerSprite> {
    mount_strip(s, a, if front { 2 } else { 0 })
}

/// `Colors.CurrentLiquidColor` (`Colors.cs:75-120`): the first of the eleven
/// liquid styles (`i < 11`) with `Main.liquidAlpha[i] > 0` seeds the colour,
/// the rest `Color.Lerp` into it; `Color.Transparent` `(0,0,0,0)` when no
/// style is fading in. A07-0214.
pub(crate) fn current_liquid_color(liquid_alpha: &[f32; 15]) -> [u8; 4] {
    // `Colors._liquidColors[0..11]` (`Colors.cs:75-89`), all opaque.
    const LIQUID_COLORS: [[u8; 4]; 11] = [
        [9, 61, 191, 255],
        [253, 32, 3, 255],
        [59, 29, 131, 255],
        [7, 145, 142, 255],
        [171, 11, 209, 255],
        [9, 137, 191, 255],
        [168, 106, 32, 255],
        [36, 60, 148, 255],
        [65, 59, 101, 255],
        [200, 0, 0, 255],
        [177, 54, 79, 255],
    ];
    let mut color = [0u8, 0, 0, 0];
    let mut first = true;
    for i in 0..11 {
        if liquid_alpha[i] > 0.0 {
            if first {
                first = false;
                color = LIQUID_COLORS[i];
            } else {
                // `Color.Lerp(color, _liquidColors[i], main.liquidAlpha[i])`:
                // `MathHelper.Clamp(amount, 0, 1)` then
                // `(int)(from + (to - from) * amount)`.
                let a = liquid_alpha[i].clamp(0.0, 1.0);
                let lerp = |x: u8, y: u8| -> u8 {
                    ((x as f32 + (y as f32 - x as f32) * a) as i32).clamp(0, 255) as u8
                };
                color = [
                    lerp(color[0], LIQUID_COLORS[i][0]),
                    lerp(color[1], LIQUID_COLORS[i][1]),
                    lerp(color[2], LIQUID_COLORS[i][2]),
                    lerp(color[3], LIQUID_COLORS[i][3]),
                ];
            }
        }
    }
    color
}

/// `Mount.Draw`'s second (`texture2D2`) glow pass (`Mount.cs:5574-5596`,
/// `:5826-5869`, `:5998-6002`): the same frame/uv/flip/position as the base
/// strip, tinted `drawColor.ToVector4() * 0.25 + 0.75` — with the 56/45/11/
/// 12/24 per-type overrides — times `drawColor.A / 255`. `None` when the row
/// names no glow sheet, the atlas lacks it, or the base strip itself does
/// not draw (the C# `return`/`flag2` gates).
fn mount_glow_strip(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    draw_type: u8,
) -> Option<LayerSprite> {
    let base = mount_strip(s, a, draw_type)?;
    let m = s.mount?;
    let idx = crate::mount::mount_index(m.id)?;
    let row = crate::mount::mount_data(m.id)?;
    let (slot, sheet): (&Option<BgTex>, &str) = match draw_type {
        0 => (&a.mount_back_glow[idx], row.back_glow_sheet),
        1 => (&a.mount_back_extra_glow[idx], row.back_extra_glow_sheet),
        2 => (&a.mount_front_glow[idx], row.front_glow_sheet),
        _ => (&a.mount_front_extra_glow[idx], row.front_extra_glow_sheet),
    };
    if sheet.is_empty() {
        return None;
    }
    slot.as_ref()?;
    let dc = base.color;
    // `:5826`: `new Color(drawColor.ToVector4() * 0.25f + new Vector4(0.75f))`.
    let mut c = [
        dc[0] * 0.25 + 0.75,
        dc[1] * 0.25 + 0.75,
        dc[2] * 0.25 + 0.75,
        dc[3] * 0.25 + 0.75,
    ];
    // `:5827-5869`: the glow tint overrides. Type 12's `drawType 0` swaps in
    // `Colors.CurrentLiquidColor` (`Mount.cs:5849-5861`, A07-0214).
    match (m.id, draw_type) {
        (56, 2) => c = [1.0, 1.0, 1.0, 0.0],
        (45, 2) => c = [150.0 / 255.0, 110.0 / 255.0, 110.0 / 255.0, 100.0 / 255.0],
        (11, 2) => c = [1.0, 1.0, 1.0, 127.0 / 255.0],
        (12, 0) => {
            // `Mount.cs:5852-5859`:
            // `float num8 = MathHelper.Clamp(drawPlayer.MountFishronSpecialCounter / 60f, 0f, 1f);`
            // `color = Colors.CurrentLiquidColor; if (color == Color.Transparent) color = Color.White;`
            // `color.A = 127; color *= num8;` (byte-truncating `Color * float`).
            let num8 = (s.mount_fishron_special_counter / 60.0).clamp(0.0, 1.0);
            let mut lc = s.current_liquid_color;
            if lc == [0, 0, 0, 0] {
                lc = [255, 255, 255, 255];
            }
            lc[3] = 127;
            let scaled = crate::render::special_tiles::xna_scale_color(lc, num8);
            c = [
                scaled[0] as f32 / 255.0,
                scaled[1] as f32 / 255.0,
                scaled[2] as f32 / 255.0,
                scaled[3] as f32 / 255.0,
            ];
        }
        (24, 2) => {
            // `Color.SkyBlue * 0.5f` = (135,206,235,255) * 0.5 (byte-truncated
            // `Color * float`), then `A = 20`.
            c = [67.0 / 255.0, 103.0 / 255.0, 117.0 / 255.0, 20.0 / 255.0];
        }
        _ => {}
    }
    // `:6000`: `color * ((float)(int)drawColor.A / 255f)`.
    let alpha = dc[3];
    Some(LayerSprite {
        part: PlayerPart::Mount,
        color: [c[0] * alpha, c[1] * alpha, c[2] * alpha, c[3] * alpha],
        ..base
    })
}

/// The per-layer dye assignment (`DrawData.shader`'s sources): the helmet
/// pieces take `cHead`, the composite torso/shoulder/arm armor pieces
/// `cBody`, the armor legs `cLegs` and the mount strips `cMount`
/// (`Mount.currentShader`). The body-skin pieces take `skinDyePacked` and the
/// shirt/held-item pieces draw plain (the C# shirt passes `shader = 0`
/// explicitly, `PlayerDrawLayers.cs:1504`).
fn apply_dye(layers: &mut [LayerSprite], s: &PlayerCompositeState) {
    for l in layers {
        // The long-coat builders pick cBody vs cCoat per extension and the
        // forbidden ring stamps `cBody` on the body sprite but 0 on its four
        // glow motes (`PlayerDrawLayers.cs:300-305`), so keep their stamps.
        if matches!(
            l.part,
            PlayerPart::ArmorLongCoat
                | PlayerPart::ArmorBackCoat
                | PlayerPart::ForbiddenRing
                | PlayerPart::BackpackSpecial
        ) {
            continue;
        }
        l.dye = match l.part {
            PlayerPart::Helmet => {
                if s.head_armor > 0 && crate::id_tables::head_uses_skin_color(s.head_armor) {
                    s.skin_dye
                } else {
                    s.c_head
                }
            }
            // `PlayerDrawLayers.cs:1238-1241,1289-1292,1296-1299`: the body-skin
            // pieces (torso `Players[3]`, legs `Players[10]`, back arm
            // `Players[7]`, under-skin `Players[5]`) draw with
            // `shader = skinDyePacked`. The head skin (`Players[0]`, `:2557`)
            // takes it too.
            PlayerPart::TorsoSkin
            | PlayerPart::LegsSkin
            | PlayerPart::BackArmSkin
            | PlayerPart::BackUnder
            | PlayerPart::FrontArmSkin
            | PlayerPart::FrontShoulderSkin
            | PlayerPart::Head => s.skin_dye,
            PlayerPart::ArmorTorso
            | PlayerPart::BackShoulderArmor
            | PlayerPart::BackArmArmor
            | PlayerPart::FrontArmArmor
            | PlayerPart::FrontShoulderArmor => s.c_body,
            // `PlayerDrawLayers.cs:3837/3844` + `:1413/1418` + `:2034`: the
            // carried coat's composite pieces take `cCoat`.
            PlayerPart::FrontArmCoat
            | PlayerPart::FrontShoulderCoat
            | PlayerPart::BackShoulderCoat
            | PlayerPart::BackArmCoat
            | PlayerPart::TorsoCoat => s.c_coat,
            PlayerPart::Pants => {
                // `PlayerDrawLayers.cs:1498-1500` vs `:1527-1533`: the armor
                // legs carry `cLegs`; the plain `Players[11]` pants have no
                // shader at all.
                if s.leg_armor > 0 {
                    s.c_legs
                } else {
                    0
                }
            },
            PlayerPart::NeckAcc | PlayerPart::Magilum => s.c_neck,
            PlayerPart::Mount => {
                // `PlayerDrawSet.cs:433`: `Mount.currentShader = mount.Cart ?
                // cMinecart : cMount` — the cart rows carry `minecart` in the
                // mount table (`mount.rs`, `Mount.SetAsMinecart`).
                if s.mount
                    .is_some_and(|m| crate::mount::mount_data(m.id).is_some_and(|d| d.minecart))
                {
                    s.c_minecart
                } else {
                    s.c_mount
                }
            }
            // `DrawPlayer_09_Wings`' `shader = drawinfo.cWings`
            // (`PlayerDrawLayers.cs:672` and the whole wing band).
            PlayerPart::Wings => s.c_wings,
            // `PlayerDrawSet.cs:386-391` + `PlayerDrawHelper.cs:38-48`:
            // the hair shader is `hairDyePacked = PackShader(hairDye,
            // HairShader)` = 1000 + index — NOT an armor-dye id. With the
            // Familiar Wig (`drawPlayer.head == 0`) the HairShader case applies
            // `Armor.Apply(cHead)` (`:39-42`); for any other head (including
            // `-1`, no headgear) it applies `Hair.Apply(localShaderIndex)`
            // (`:44-48`), the separate hair-shader table (`DyeInitializer.cs:
            // 143-421`: legacy CPU colour transforms + the ArmorTwilight pass),
            // which the port has not ported yet. A07-0097: the HairShader index
            // used to ride the armor-dye channel, tinting the hair with an
            // unrelated armor row; the non-wig arm stays plain until the hair
            // pass exists.
            PlayerPart::Hair | PlayerPart::BackHair => {
                if s.head_armor == 0 {
                    s.c_head
                } else {
                    // The hair pass (`HairShader` 1000 + `s.hair_dye`) is not
                    // ported yet: keep the id referenced but feed no armor row.
                    let _hair_shader = s.hair_dye;
                    0
                }
            }
            PlayerPart::Beard => s.c_beard,
            PlayerPart::FaceAcc => s.c_face,
            PlayerPart::FaceFlower => s.c_face_flower,
            PlayerPart::UnicornHorn => s.c_unicorn_horn,
            PlayerPart::AngelHalo => s.c_angel_halo,
            PlayerPart::HelmetGlow => s.c_head,
            // `PlayerDrawLayers.cs:2347` (head 292) / `:2448` (head 205) /
            // `:2629` (Scowl) set `shader = skinDyePacked`; the other helmet
            // overlays leave the default `shader = 0` (A07-0215).
            PlayerPart::HelmetOverlay => s.skin_dye,
            PlayerPart::HelmetOverlayNoDye => 0,
            PlayerPart::FaceHead => s.c_face_head,
            PlayerPart::FaceMask => s.c_face_mask,
            PlayerPart::BackAcc => s.c_back,
            PlayerPart::Backpack => s.c_backpack,
            PlayerPart::JimsCloak => s.c_legs,
            PlayerPart::DroneRadio => s.c_waist,
            PlayerPart::Tail => s.c_tail,
            PlayerPart::WaistAcc => s.c_waist,
            PlayerPart::HandOffAcc => s.c_hand_off,
            PlayerPart::HandOnAcc => s.c_hand_on,
            PlayerPart::FrontAcc | PlayerPart::FrontAccFront => s.c_front,
            PlayerPart::Balloon => s.c_balloon,
            PlayerPart::BalloonFront => s.c_balloon_front,
            PlayerPart::FloatingTube => s.c_floating_tube,
            // `PlayerDrawLayers.cs:241`/`:255`: the Flying Carpet and Portable
            // Stool carry `cCarpet` / `cPortableStool`.
            PlayerPart::Carpet => s.c_carpet,
            PlayerPart::PortableStool => s.c_portable_stool,
            PlayerPart::Body71Extra => 0,
            PlayerPart::Legs60Extra => 0,
            PlayerPart::Body71LegsExtra => s.c_legs,
            // `PlayerDrawLayers.cs:1763-1767`: shoes 22/23 take `cFlameWaker`,
            // all others `cShoe`.
            PlayerPart::AccShoes => {
                if matches!(s.shoe_acc, 22 | 23) {
                    s.c_flame_waker
                } else {
                    s.c_shoe
                }
            }
            // `:320` back head (`cHead`), `:368` Safeman sun (`cHead`),
            // `:4076` Eyebrella (`cHead`); `:3038` the solar shield
            // (`cBody`); `:2595` the eyelid (`skinDyePacked`).
            PlayerPart::BackHead | PlayerPart::SafemanSun | PlayerPart::Eyebrella => s.c_head,
            // `PlayerDrawLayers.cs:2771`: `DrawPlayer_ChippysHeadband` sets
            // `item.shader = drawinfo.cFace` (A07-0099).
            PlayerPart::ChippysHeadband => s.c_face,
            PlayerPart::SolarShield => s.c_body,
            PlayerPart::Shield => s.c_shield,
            // `:2587`: the Velociraptor's eyelid rides `cMount`.
            PlayerPart::Eyelid => {
                if mount_handles_head(s) {
                    s.c_mount
                } else {
                    s.skin_dye
                }
            }
            _ => 0,
        };
    }
}

/// W4-f50 deviation 3 — `DrawPlayer_37_BeetleBuff`
/// (`PlayerDrawLayers.cs:4130-4155`): per live orb, 5 trail ghosts (j =
/// 0..4, the tint scaled `0.5 - j*0.1`, the position offset `-beetleVel *
/// j`) then the full-tint body, all on the 3-frame wing sheet. The gate
/// (`:4132`): a Beetle set worn AND `shadow == 0` (A07-0098 — the ghost
/// copies pass `shadow != 0` and draw no orbs). The sprites centre on the
/// integer-truncated player centre + `beetlePos[i]`, origin `(W/2, H/6)`.
/// `DrawPlayer_10_BackAcc` / `08_Backpacks` / `08_1_Tails` / `18_OffhandAcc`
/// / `29_OnhandAcc` (`PlayerDrawLayers.cs:444-653`, `:2046-2055`,
/// `:3859-3868`): the shared body-frame accessory sprite at the sheet anchor.
/// `shift` is 0 except for the layers inside the `TorsoPlus/Minus` pair.
#[allow(clippy::too_many_arguments)]
fn body_acc_layer(
    s: &PlayerCompositeState,
    slot: i16,
    count: i32,
    part: PlayerPart,
    tex: Option<BgTex>,
    shift: f32,
    frame: u32,
    color: [f32; 4],
) -> Option<LayerSprite> {
    if slot <= 0 || (slot as i32) >= count {
        return None;
    }
    let tex = tex?;
    let flip = s.facing < 0.0;
    Some(LayerSprite {
        part,
        pos: part_pos(s, shift, [0.0, 0.0], 0.0),
        size: [40.0, 56.0],
        // A07-0096 / `PlayerDrawLayers.cs:584,627`: `playerEffect`.
        uv: flip_uv_v(
            flip_uv(player_frame_uv(&tex, frame), flip),
            s.grav_dir == -1.0,
        ),
        color,
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_01_2_JimsCloak` (`PlayerDrawLayers.cs:339-347`): legs 60 draws
/// `Extra[153]` at the leg anchor unless sitting/invisible or the shoe-15
/// override applies without a robe, tinted `colorArmorLegs`, shader `cLegs`.
fn jims_cloak_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.leg_armor != 60
        || s.sitting
        || s.invis
        || (crate::id_tables::shoe_overrides_legs(s.shoe_acc) && !s.wears_robe)
    {
        return None;
    }
    let tex = a.extra_153?;
    let flip = s.facing < 0.0;
    Some(LayerSprite {
        part: PlayerPart::JimsCloak,
        pos: part_pos(s, 0.0, [0.0, 0.0], 0.0),
        size: [40.0, 56.0],
        uv: flip_uv_v(
            flip_uv(player_frame_uv(&tex, s.leg_frame), flip),
            s.grav_dir == -1.0,
        ),
        color: color_armor_legs(s),
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_JimsDroneRadio` (`PlayerDrawLayers.cs:2056-2066`): holding the
/// Jims Drone (5451) or its visor pair (5738) at rest draws `Extra[261]` at
/// the body frame, `+2·direction` x, tinted `colorArmorLegs`, shader `cWaist`.
fn drone_radio_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if !matches!(s.item_type, 5451 | 5738) || s.swing != 0.0 {
        return None;
    }
    let tex = a.extra_261?;
    let flip = s.facing < 0.0;
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let mut pos = part_pos(s, seat_drop(s), [0.0, 0.0], 0.0);
    pos[0] += 2.0 * dir;
    Some(LayerSprite {
        part: PlayerPart::DroneRadio,
        pos,
        size: [40.0, 56.0],
        uv: flip_uv_v(
            flip_uv(player_frame_uv(&tex, s.body_frame), flip),
            s.grav_dir == -1.0,
        ),
        color: color_armor_legs(s),
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_08_Backpacks` (`PlayerDrawLayers.cs:444-566`): the full-armor-set
/// `Extra[212]` (266/235/218) and `Extra[213]` (268/237/222) backpacks, the
/// held 4818 `BackPack[8]` arm, the plain `AccBack[backpack]` sprite, and the
/// secret-backpack else-branch (`BackPack[1..9]` for turtle / body 106 / 170
/// and the held 1178/779/5134/1295/1910 items).
fn backpack_layers(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    body_light: [f32; 4],
    backpack_ok: bool,
) -> Vec<LayerSprite> {
    let mut out = Vec::new();
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let flip = s.facing < 0.0;
    let grav_flip = s.grav_dir == -1.0;
    let base_x = s.position[0] + (s.player_size[0] as i32 / 2) as f32;
    let base_y = s.position[1] + s.player_size[1] - 28.0;
    // `DrawPlayer_08_PlayerVisuallyHasFullArmorSet` (`:435-442`).
    let full_set = |head: i16, body: i16, legs: i16| {
        s.head_armor == head && s.body_armor == body && s.leg_armor == legs
    };
    // `:446-457` / `:458-469`: the two full-set backpacks, 1x5 animated frames
    // at `(miscCounter % 25) / 5`, `GetImmuneAlphaPure((250,250,250,200),
    // shadow) * stealth` (the whole-set `apply_shadow` supplies `(1-shadow)`),
    // origin `bodyVect`, shader `cBody`.
    for (is_first, tex, dx, dy) in [
        (true, a.extra_212, -2.0 - 2.0 * dir, 0.0),
        (false, a.extra_213, -9.0 + dir, -4.0 * grav),
    ] {
        let ok = if is_first {
            full_set(266, 235, 218)
        } else {
            full_set(268, 237, 222)
        };
        if !ok {
            continue;
        }
        let Some(tex) = tex else { continue };
        let row = (s.misc_counter % 25) / 5;
        let frame_h = tex.h / 5.0;
        let pos = [
            (base_x + dx).floor() - 20.0,
            (base_y + dy).floor() - 28.0,
        ];
        let sc = draw_stealth(s);
        out.push(LayerSprite {
            part: PlayerPart::BackpackSpecial,
            pos,
            size: [tex.w, frame_h],
            uv: flip_uv_v(
                flip_uv(
                    sheet_px_uv(&tex, 0.0, row as f32 * frame_h, tex.w, frame_h),
                    flip,
                ),
                grav_flip,
            ),
            color: [
                250.0 / 255.0 * sc,
                250.0 / 255.0 * sc,
                250.0 / 255.0 * sc,
                200.0 / 255.0 * sc,
            ],
            rotation: s.body_rotation,
            dye: s.c_body,
        });
    }
    // `:470-478`: the held 4818 backpack while its 902 projectile is not live.
    if s.item_type == 4818 && s.owned_projectile_902 == 0 {
        if let Some(tex) = a.backpacks.get(8).copied().flatten() {
            let anchor = body_anchor(s);
            out.push(LayerSprite {
                part: PlayerPart::BackpackSpecial,
                pos: [anchor[0] - 20.0, anchor[1] - 28.0],
                size: [40.0, 56.0],
                uv: flip_uv_v(
                    flip_uv(player_frame_uv(&tex, s.body_frame), flip),
                    grav_flip,
                ),
                color: body_light,
                rotation: s.body_rotation,
                dye: 0,
            });
        }
    }
    // `:479-487`: the visible backpack arm; `:488-565` is its else-branch.
    if s.backpack > 0
        && (s.backpack as i32) < crate::id_tables::ARMOR_BACK_COUNT
        && backpack_ok
    {
        if let Some(bp) = body_acc_layer(
            s,
            s.backpack,
            crate::id_tables::ARMOR_BACK_COUNT,
            PlayerPart::Backpack,
            a.acc_back.get(s.backpack.max(0) as usize).copied().flatten(),
            0.0,
            s.body_frame,
            body_light,
        ) {
            out.push(bp);
        }
        return out;
    }
    // `:490-493`: the secret-backpack gate.
    let turtle = s.head_armor == 99 && s.body_armor == 65 && s.leg_armor == 54;
    if !matches!(s.item_type, 1178 | 779 | 5134 | 1295 | 1910)
        && !turtle
        && s.body_armor != 106
        && s.body_armor != 170
    {
        return out;
    }
    let mut num2: i32 = 1;
    let num3: f32 = -4.0;
    let num4: f32 = -8.0;
    let mut shader: u32 = 0;
    if turtle {
        num2 = 4;
        shader = s.c_body;
    } else if s.body_armor == 106 {
        num2 = 6;
        shader = s.c_body;
    } else if s.body_armor == 170 {
        num2 = 7;
        shader = s.c_body;
    } else {
        num2 = match s.item_type {
            1178 => 1,
            779 => 2,
            5134 => 9,
            1295 => 3,
            1910 => 5,
            _ => 1,
        };
    }
    let Some(tex) = a.backpacks.get(num2.max(0) as usize).copied().flatten() else {
        return out;
    };
    match num2 {
        7 => {
            // `:542-548`: `BackPack[7]` at vec5, bodyFrame-Y strip, origin
            // `(W * 0.5, bodyVect.Y)`.
            let anchor = body_anchor(s);
            out.push(LayerSprite {
                part: PlayerPart::BackpackSpecial,
                pos: [anchor[0] - tex.w * 0.5, anchor[1] - 28.0],
                size: [tex.w, 56.0],
                uv: flip_uv_v(
                    flip_uv(
                        sheet_px_uv(&tex, 0.0, s.body_frame as f32 * 56.0, tex.w, 56.0),
                        flip,
                    ),
                    grav_flip,
                ),
                color: body_light,
                rotation: s.body_rotation,
                dye: shader,
            });
        }
        4 | 6 => {
            // `:549-556`: `BackPack[4/6]` at vec5 with the bodyFrame cell,
            // origin `bodyVect`.
            let anchor = body_anchor(s);
            out.push(LayerSprite {
                part: PlayerPart::BackpackSpecial,
                pos: [anchor[0] - 20.0, anchor[1] - 28.0],
                size: [40.0, 56.0],
                uv: flip_uv_v(
                    flip_uv(player_frame_uv(&tex, s.body_frame), flip),
                    grav_flip,
                ),
                color: body_light,
                rotation: s.body_rotation,
                dye: shader,
            });
        }
        _ => {
            // `:557-563`: vec6 anchor, whole-texture rect, origin `(W/2, H/2)`.
            let vec6 = [
                (base_x + (-9.0 + num3) * dir).floor(),
                (base_y + (2.0 + num4) * grav + 8.0).floor(),
            ];
            out.push(LayerSprite {
                part: PlayerPart::BackpackSpecial,
                pos: [vec6[0] - tex.w * 0.5, vec6[1] - tex.h * 0.5],
                size: [tex.w, tex.h],
                uv: flip_uv_v(flip_uv(tex.uv, flip), grav_flip),
                color: body_light,
                rotation: s.body_rotation,
                dye: shader,
            });
        }
    }
    out
}

/// `Main.OffsetsPlayerOffhand` (`Main.cs:66592-66614`): the balloon anchor's
/// per-body-row hand offset.
pub(crate) const OFFHAND_OFFSET: [[f32; 2]; 20] = [
    [14.0, 20.0],
    [14.0, 20.0],
    [14.0, 20.0],
    [14.0, 18.0],
    [14.0, 20.0],
    [16.0, 4.0],
    [16.0, 16.0],
    [18.0, 14.0],
    [18.0, 14.0],
    [18.0, 14.0],
    [16.0, 16.0],
    [16.0, 16.0],
    [16.0, 16.0],
    [16.0, 16.0],
    [14.0, 14.0],
    [14.0, 14.0],
    [12.0, 14.0],
    [14.0, 16.0],
    [16.0, 16.0],
    [16.0, 16.0],
];

/// `DrawPlayer_11_Balloons` (`PlayerDrawLayers.cs:1140-1171`): the balloon
/// slot 18 takes the torso frame at the body anchor; every other slot rides
/// `OffsetsPlayerOffhand` with the 4-row animation strip and origin
/// `(26 + 4·direction, 28 + gravDir·6)`. The `DateTime` frame uses the caller's
/// `global_time` (milliseconds) - the deterministic port stand-in.
fn balloon_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.balloon <= 0 || (s.balloon as i32) >= crate::id_tables::ARMOR_BALLOON_COUNT {
        return None;
    }
    let tex = a.acc_balloon.get(s.balloon as usize).copied().flatten()?;
    let flip = s.facing < 0.0;
    if crate::id_tables::balloon_uses_torso_framing(s.balloon) {
        return Some(LayerSprite {
            part: PlayerPart::Balloon,
            pos: part_pos(s, 0.0, [0.0, 0.0], 0.0),
            size: [40.0, 56.0],
            // A07-0096 / `PlayerDrawLayers.cs:1149`: `playerEffect`.
            uv: flip_uv_v(
                flip_uv(player_frame_uv(&tex, s.body_frame), flip),
                s.grav_dir == -1.0,
            ),
            color: color_armor_body(s),
            rotation: 0.0,
            dye: 0,
        });
    }
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let row = (s.body_frame as usize).min(19);
    let mut v = OFFHAND_OFFSET[row];
    if s.facing < 0.0 {
        v[0] = s.player_size[0] - v[0];
    }
    if s.grav_dir != 1.0 {
        v[1] -= s.player_size[1];
    }
    let band = tex.h / 4.0;
    let frame = ((s.global_time * 1000.0) as i64 % 800 / 200) as f32;
    let dv = (tex.uv[3] - tex.uv[1]) / 4.0;
    let uv = [
        tex.uv[0],
        tex.uv[1] + dv * frame,
        tex.uv[2],
        tex.uv[1] + dv * (frame + 1.0),
    ];
    let anchor = [
        (s.position[0] + v[0]).floor(),
        (s.position[1] + v[1] * grav + (s.player_size[1] - 42.0)).floor(),
    ];
    let origin = [26.0 + 4.0 * dir, 28.0 + grav * 6.0];
    Some(LayerSprite {
        part: PlayerPart::Balloon,
        pos: [anchor[0] - origin[0], anchor[1] - origin[1]],
        size: [tex.w, band],
        // A07-0096 / `PlayerDrawLayers.cs:1168`: `playerEffect`.
        uv: flip_uv_v(flip_uv(uv, flip), s.grav_dir == -1.0),
        color: color_armor_body(s),
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_12_1_BalloonFronts` (`PlayerDrawLayers.cs:1107-1138`): the
/// front-layer balloon (slot 18) with its own `cBalloonFront` dye. The torso
/// framing arm draws at the body anchor; every other slot takes the 4-row
/// offhand strip with origin `(26 + 4·direction, 28 + gravDir·6)`.
fn balloon_front_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.balloon_front <= 0 || (s.balloon_front as i32) >= crate::id_tables::ARMOR_BALLOON_COUNT {
        return None;
    }
    let tex = a.acc_balloon.get(s.balloon_front as usize).copied().flatten()?;
    let flip = s.facing < 0.0;
    // C0452: C# draws at raw `drawinfo.Position + bodyVect` (no torsoOffset /
    // headgear composite shift — `DrawPlayer_12_1_BalloonFronts` sits outside
    // the TorsoPlus/Minus span, `LegacyPlayerRenderer.cs:194`).
    if crate::id_tables::balloon_uses_torso_framing(s.balloon_front) {
        return Some(LayerSprite {
            part: PlayerPart::BalloonFront,
            pos: part_pos(s, 0.0, [0.0, 0.0], 0.0),
            size: [40.0, 56.0],
            // A07-0096 / `PlayerDrawLayers.cs:1116`: `playerEffect` (the
            // vertical flip is applied by body_layers' final pass).
            uv: flip_uv(player_frame_uv(&tex, s.body_frame), flip),
            color: color_armor_body(s),
            rotation: 0.0,
            dye: 0,
        });
    }
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let row = (s.body_frame as usize).min(19);
    let mut v = OFFHAND_OFFSET[row];
    if s.facing < 0.0 {
        v[0] = s.player_size[0] - v[0];
    }
    if s.grav_dir != 1.0 {
        v[1] -= s.player_size[1];
    }
    let band = tex.h / 4.0;
    let frame = ((s.global_time * 1000.0) as i64 % 800 / 200) as f32;
    let dv = (tex.uv[3] - tex.uv[1]) / 4.0;
    let uv = [
        tex.uv[0],
        tex.uv[1] + dv * frame,
        tex.uv[2],
        tex.uv[1] + dv * (frame + 1.0),
    ];
    let anchor = [
        (s.position[0] + v[0]).floor(),
        (s.position[1] + v[1] * grav + (s.player_size[1] - 42.0)).floor(),
    ];
    let origin = [26.0 + 4.0 * dir, 28.0 + grav * 6.0];
    Some(LayerSprite {
        part: PlayerPart::BalloonFront,
        pos: [anchor[0] - origin[0], anchor[1] - origin[1]],
        size: [tex.w, band],
        // A07-0096 / `PlayerDrawLayers.cs:1135`: `playerEffect` (the vertical
        // flip is applied by body_layers' final pass).
        uv: flip_uv(uv, flip),
        color: color_armor_body(s),
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_32_FrontAcc_BackPart`/`_FrontPart` (`PlayerDrawLayers.cs:
/// 3908-3993`): the front accessory's 40-px body frame split into two 20-px
/// halves around the arm stack — see [`front_acc_back_half`] /
/// [`front_acc_front_half`]. The old full-frame draw is replaced.
fn beetle_orb_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    let mut out = Vec::new();
    // A07-0098 / `PlayerDrawLayers.cs:4132`: `(!beetleOffense &&
    // !beetleDefense) || shadow != 0` returns — the orbs never draw in
    // shadow/ghost copies.
    if !s.beetle_set || s.shadow != 0.0 {
        return out;
    }
    let Some(tex) = a.beetle_orb else {
        return out;
    };
    let uv = beetle_orb_uv(&tex, s.beetle_frame);
    // `PlayerDrawLayers.cs:4025`: the orb centre is `Position + Size/2` with
    // `Size.Y = 42 + heightBoost` (`Player.cs:29211`) — HALF the mount boost,
    // not the whole one. `origin` already carries the full boost
    // (`origin.y = Position.y − 10 + boost`), so subtracting `boost/2` lands
    // exactly on the hitbox centre (`origin + (20, 31)` at boost 0) because
    // `origin.y + gfx_off_y = Position.y − 10 + boost`.
    let center = [
        s.origin[0] + 20.0,
        s.origin[1] + 31.0 + s.gfx_off_y - (s.player_size[1] - 42.0) * 0.5,
    ];
    let size = [tex.w, (tex.h as i32 / 3 - 2) as f32];
    let flip = s.facing < 0.0;
    for i in 0..s.beetle_orbs.max(0) as usize {
        let bp = s.beetle_pos[i];
        let bv = s.beetle_vel[i];
        // The 5 trail ghosts.
        let cb = color_armor_body(s);
        for j in 0..5u32 {
            let ghost = beetle_ghost_color([255, 255, 255, 255], j);
            let color = [
                cb[0] * ghost[0] as f32 / 255.0,
                cb[1] * ghost[1] as f32 / 255.0,
                cb[2] * ghost[2] as f32 / 255.0,
                ghost[3] as f32 / 255.0,
            ];
            out.push(LayerSprite {
                part: PlayerPart::BeetleOrb,
                pos: beetle_orb_pos(center, bp, bv, j, &tex),
                size,
                // A07-0096 / `PlayerDrawLayers.cs:4149`: `playerEffect`.
                uv: flip_uv_v(flip_uv(uv, flip), s.grav_dir == -1.0),
                color,
                rotation: 0.0,
                dye: 0,
            });
        }
        // The full-tint body.
        out.push(LayerSprite {
            part: PlayerPart::BeetleOrb,
            pos: beetle_orb_pos(center, bp, bv, 0, &tex),
            size,
            // A07-0096 / `PlayerDrawLayers.cs:4152`: `playerEffect`.
            uv: flip_uv_v(flip_uv(uv, flip), s.grav_dir == -1.0),
            color: color_armor_body(s),
            rotation: 0.0,
            dye: 0,
        });
    }
    out
}

/// `DrawPlayer_25_Shield` (`PlayerDrawLayers.cs:3057-3128`): the visible
/// shield's body-frame slice of `Acc_Shield[shield]`, drawn at the body
/// anchor with the raised pose's −4y lift (`gravDir` is always 1 in the
/// port). While raised: 4 alpha-0 ghost copies orbit the anchor at radius
/// `2.5 + 1.5·sin(2π·GlobalTimeWrappedHourly)`, quarter-turn apart, tint
/// `×(0.45 − 0.15·sin)`; the `sin(π·t)` pulse overlay is built but never
/// added to the cache in the C# (`:3001-3002`, dead code — skipped);
/// inside the parry window an echo pushes from the anchor away from the
/// player centre by `1.5·(parryTimeLeft/20)`, scales `1 + 1.5·fraction`
/// and fades `×(1 − fraction)`. `bodyPosition`/`bodyRotation` are stock
/// zero for the alive player (`PlayerDrawSet.cs:1706-1711`); `bodyVect`
/// is the frame centre (`PlayerDrawSet.cs:1752`), so the anchor collapses
/// to the 40×56 sheet box at `(x − 10, y − 10 + gfxOffY)` (the `height −
/// bodyFrame.Height + 4` term). The cart's last-two reverse
/// (`:3124-3127`) swaps the final two entries of the GLOBAL cache, so it runs
/// in [`assemble_layers`] after these sprites are appended. The `cShield`
/// dye rides `Player.cShield` (`apply_dye`), exactly like the C#
/// `item.shader = drawinfo.cShield` (`:3096`/`:3121`).
pub(crate) fn shield_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    // `:3057-3062`: `shield <= 0 || shield >= ArmorIDs.Shield.Count` (13).
    if s.shield <= 0 || s.shield >= 13 {
        return Vec::new();
    }
    let Some(tex) = a.acc_shield[s.shield as usize] else {
        return Vec::new();
    };
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    // The body anchor: the C#'s `height − bodyFrame.Height + 4` term
    // (`42 − 56 + 4 = −10`) plus the `bodyFrame/2` origin shift collapses
    // to the plain 40×56 sheet box at `(x − 10, y − 10 + gfxOffY)` — the
    // same anchor `part_pos(s, 0)` gives every body part. The
    // `bodyFrame.Width != texture.Width` re-slice (`:2968-2976`) is a
    // no-op: every `Acc_Shield_*` strip is 40 px wide like the body frame.
    // `25_Shield` sits inside the TorsoPlus/Minus pair (`LegacyPlayerRenderer
    // .cs:205-234`), so the seated drop rides it.
    let anchor = part_pos(s, seat_drop(s), [0.0, 0.0], 0.0);
    // The raised lift (`:2960-2964`): `zero.Y -= 4f * gravDir`.
    let lift = if s.shield_raised {
        crate::player_dodge_draw::shield_raise_lift(s.grav_dir)
    } else {
        0.0
    };
    let center = [anchor[0] + 20.0, anchor[1] + 28.0 + lift];
    // A07-0096 / `PlayerDrawLayers.cs:3090,3095,3120`: `playerEffect`.
    let uv = |t: &BgTex| {
        flip_uv_v(
            flip_uv(player_frame_uv(t, s.body_frame), dir < 0.0),
            s.grav_dir == -1.0,
        )
    };
    let mut out = Vec::with_capacity(7);
    if s.shield_raised {
        // `:2978-2990`: the four ghosts — `colorArmorBody.A = 0`, the RGB
        // scaled by `0.45 − 0.15·sin(2πt)`; each sits at the anchor plus
        // `(x, 0).RotatedBy(k/4·2π)`. The pulse maths is the shared helper
        // (`PlayerDrawLayers.cs:3083` — the sine runs in double, then casts).
        let (radius, scale, _breathe) =
            crate::player_dodge_draw::shield_raise_pulses(s.global_time);
        let cb = color_armor_body(s);
        let ghost = [cb[0] * scale, cb[1] * scale, cb[2] * scale, 0.0];
        for k in 0..4 {
            let angle = k as f32 / 4.0 * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            out.push(LayerSprite {
                part: PlayerPart::Shield,
                pos: [center[0] + radius * cos - 20.0, center[1] + radius * sin - 28.0],
                size: [40.0, 56.0],
                uv: uv(&tex),
                color: ghost,
                rotation: 0.0,
                dye: 0,
            });
        }
    }
    // `:2992-2994`: the body sprite, full `colorArmorBody`.
    out.push(LayerSprite {
        part: PlayerPart::Shield,
        pos: [center[0] - 20.0, center[1] - 28.0],
        size: [40.0, 56.0],
        uv: uv(&tex),
        color: color_armor_body(s),
        rotation: 0.0,
        dye: 0,
    });
    if s.shield_raised {
        // `:2995-3003`: the pulse overlay — the C# builds the DrawData
        // (`colorArmorBody2` alpha + RGB `×(0.5 + 0.5·sin(πt))`) but NEVER
        // `DrawDataCache.Add`s it: the block ends at `:3002` with no Add,
        // so the vanilla draws nothing here. Ported faithfully as a skip
        // (the dead-code census, docs/research/98-doc-sweep-shields.md).
    }
    if s.shield_raised && s.shield_parry_time_left > 0 {
        // `:3107-3123`: the parry echo — `num4 = parryTimeLeft / 20`,
        // `num5 = 1.5·num4`; the anchor pushes away from the player centre
        // (`drawinfo.Position + Size/2`, the hitbox centre) by `num5`, the
        // scale grows `1 + num5`, alpha and RGB fade `×(1 − num4)`. The fade
        // pair is the shared `shield_parry_ghost` helper (same maths, C#
        // `:3107-3122`).
        if let Some((num5, scale, fade)) =
            crate::player_dodge_draw::shield_parry_ghost(s.shield_parry_time_left)
        {
            // `:3011`: `drawinfo.Position + drawPlayer.Size/2` — the hitbox centre,
            // i.e. HALF the mount `heightBoost` (`origin` carries the whole one;
            // see `beetle_orb_layers`).
            let hit_center = [
                s.origin[0] + 20.0,
                s.origin[1] + s.gfx_off_y + 31.0 - (s.player_size[1] - 42.0) * 0.5,
            ];
            let echo_center = [
                center[0] + (center[0] - hit_center[0]) * num5,
                center[1] + (center[1] - hit_center[1]) * num5,
            ];
            out.push(LayerSprite {
                part: PlayerPart::Shield,
                // The scale grows about the frame centre (bodyVect).
                pos: [
                    echo_center[0] - 20.0 * scale,
                    echo_center[1] - 28.0 * scale,
                ],
                size: [40.0 * scale, 56.0 * scale],
                uv: uv(&tex),
                // `:3014-3015`: `A *= (1 − num4)` THEN `color *= (1 − num4)` —
                // XNA's Color×float scales ALL four channels, so the alpha
                // lands `(1 − num4)²` while the RGB lands `(1 − num4)`.
                color: {
                    let cb = color_armor_body(s);
                    [
                        cb[0] * fade,
                        cb[1] * fade,
                        cb[2] * fade,
                        fade * fade,
                    ]
                },
                rotation: 0.0,
                dye: 0,
            });
        }
    }
    // `:3124-3127`: `mount.Cart` reverses the last two entries of the whole
    // draw cache — [`assemble_layers`] performs it on the composite list.
    out
}

/// The full player composition: body, then the held item in its
/// `weaponDrawOrder` slot, then the front arm — the
/// `LegacyPlayerRenderer.cs:185-255` sequence for the starter player. The
/// mount rides the vanilla layer order: `DrawPlayer_02_MountBehindPlayer`
/// (`PlayerDrawLayers.cs:211`, behind everything) and
/// `DrawPlayer_23_MountFront` (`PlayerDrawLayers.cs:3010`, called at
/// `LegacyPlayerRenderer.cs:227` before `25_Shield` and `28_ArmOverItem`).
/// `DrawPlayer_01_BackHair` (`PlayerDrawLayers.cs:199-218`): the half of a
/// `backHairDraw` style that sits behind the body. Its source rect is
/// `hairBackFrame` — the full 54-px frame (`PlayerDrawSet.cs:1779`); the
/// anchor is the head anchor (`part_pos`). `PlayerHair` for
/// no-headgear/`fullHair`/`drawsBackHairWithoutHeadgear`, the ALT strip for
/// `hatHair`, nothing otherwise.
fn back_hair_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    let hs = hair_settings(s.head_armor, s.face, s.face_head, s.hair_style);
    // C0452 / `PlayerDrawSet.cs:1689-1691,1785-1789`: mount 54's
    // `hideEntirePlayerExceptHelmetsAndFaceAccessories` sets `hideHair`, so
    // `DrawPlayer_01_BackHair` (`PlayerDrawLayers.cs:201`) skips the strip.
    if hs.hide_hair || mount_hide_mode(s) == 2 || !hs.back_hair_draw {
        return None;
    }
    let style = s.hair_style.max(0) as usize;
    let tex = if s.head_armor < 0 || hs.full_hair || hs.draws_back_hair_without_headgear {
        a.hair_styles
            .get(style)
            .copied()
            .flatten()
            .or(a.hair)?
    } else if hs.hat_hair {
        a.hair_alt_styles
            .get(style)
            .copied()
            .flatten()
            .or(a.hair_alt)?
    } else {
        return None;
    };
    let flip = s.facing < 0.0;
    let seat_drop = if s.sitting {
        s.seat_y_offset as f32
    } else {
        0.0
    };
    // `PlayerDrawLayers.cs:203`: the back hair ends with the same
    // `hairOffset` the front layer takes (`Player.cs:4538-4550`).
    let hair_off = hair_draw_offset(s.hair_style, hs.hat_hair, s.facing, s.grav_dir);
    let mut pos = part_pos(s, seat_drop, HEAD_PIVOT, s.head_rotation);
    pos[0] += hair_off[0];
    pos[1] += hair_off[1];
    Some(LayerSprite {
        part: PlayerPart::BackHair,
        pos,
        size: [40.0, 54.0],
        // A07-0096 / `PlayerDrawLayers.cs:206,212`: `playerEffect`.
        uv: flip_uv_v(
            flip_uv(hair_uv(&tex, s.body_frame), flip),
            s.grav_dir == -1.0,
        ),
        color: body_tint(s, s.light_head_bright, s.hair_color),
        rotation: s.head_rotation,
        dye: 0,
    })
}

/// `PlayerDrawSet.AdjustmentsForWolfMount` / `...Velociraptor` / `...Rat` /
/// `...Bat` / `...Pixie` (`PlayerDrawSet.cs:1819-1908`): 52/55/56/61 hide the
/// whole player, 54 hides everything but the head/helmet.
fn mount_hide_mode(s: &PlayerCompositeState) -> u8 {
    match s.mount.map_or(-1, |m| m.id) {
        52 | 55 | 56 | 61 => 1,
        54 => 2,
        _ => 0,
    }
}

/// Per-mount `VisualPositionOffset` (`PlayerDrawSet.cs:1825/1882`) — the
/// horizontal `Position` shift applied before the body anchor is built.
pub(crate) fn mount_visual_offset_x(id: i32, facing: f32) -> f32 {
    let dir = if facing < 0.0 { -1.0 } else { 1.0 };
    match id {
        52 => -10.0 * dir,
        54 => -14.0 * dir,
        _ => 0.0,
    }
}

/// `Mount.mountHandlesHeadDraw` (`PlayerDrawSet.cs:1806-1812`): only the
/// Velociraptor (54) owns the head; `DrawPlayer_23_MountFront` then re-draws
/// `21_Head`/`22_FaceAcc` AFTER the mount front (`:2919-2929`).
pub(crate) fn mount_handles_head(s: &PlayerCompositeState) -> bool {
    s.mount.map_or(false, |m| m.id == 54)
}

/// `PlayerDrawLayers.cs:2102-2117`: `flag4` — the head/hair visibility gate.
/// False on the Velociraptor (mount 54) when a head slot is set outside
/// `CanDrawOnVelociraptorMount` (`head >= 0`), and on the
/// `MountID.Sets.PlayerIsHidden` mounts (52/55/56/61).
fn head_layers_visible(s: &PlayerCompositeState) -> bool {
    match s.mount {
        Some(m) if m.id == 54 => {
            s.head_armor < 0 || crate::id_tables::can_draw_head_on_velociraptor(s.head_armor)
        }
        Some(m) => !matches!(m.id, 52 | 55 | 56 | 61),
        None => true,
    }
}


/// `PlayerDrawSet.Position + Size/2` — the C# hitbox centre the CTG/solar
/// layers truncate from.
fn player_center(s: &PlayerCompositeState) -> [f32; 2] {
    [
        s.position[0] + s.player_size[0] * 0.5,
        s.position[1] + s.player_size[1] * 0.5,
    ]
}

/// The C# body anchor `Position + (width/2, height − 24)` (the
/// `height − bodyFrame.Height + 4` term plus the `bodyFrame/2` origin).
/// `PlayerDrawLayers.cs:273` (and `:299`, `:362`, `:4006`) casts the
/// pre-bodyPosition terms with `(int)` (truncation toward zero); the port
/// reproduces that here (`width / 2` is integer division in C#).
fn body_anchor(s: &PlayerCompositeState) -> [f32; 2] {
    [
        (s.position[0] + (s.player_size[0] as i32 / 2) as f32).trunc(),
        (s.position[1] + s.player_size[1] - 24.0).trunc(),
    ]
}

/// A vertical `count`-frame strip's source quad.
fn strip_uv(tex: &BgTex, frame: i32, count: i32) -> [f32; 4] {
    let n = count.max(1) as f32;
    let dv = (tex.uv[3] - tex.uv[1]) / n;
    let f = frame.rem_euclid(count.max(1)) as f32;
    [
        tex.uv[0],
        tex.uv[1] + dv * f,
        tex.uv[2],
        tex.uv[1] + dv * (f + 1.0),
    ]
}

/// A 40-px body frame's left/right 20-px half (`32_FrontAcc_*`).
fn half_frame_uv(tex: &BgTex, row: u32, right: bool) -> [f32; 4] {
    let full = player_frame_uv(tex, row);
    let du = (full[2] - full[0]) * 0.5;
    if right {
        [full[0] + du, full[1], full[2], full[3]]
    } else {
        [full[0], full[1], full[0] + du, full[3]]
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// `Color.Lerp(a, b, t)` on the 0..1 channels.
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// `DrawPlayer_03_Carpet` (`PlayerDrawLayers.cs:230-245`): the glide pose's
/// 6-frame `FlyingCarpet` strip at `Position + (width/2, height/2 + 28)`.
fn carpet_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.carpet_frame < 0 {
        return None;
    }
    let tex = a.flying_carpet?;
    let num = if s.grav_dir == -1.0 { 10.0 } else { 0.0 };
    let px = ((s.position[0] + s.player_size[0] * 0.5) as i32) as f32;
    let py = ((s.position[1] + s.player_size[1] * 0.5 + 28.0 * s.grav_dir + num) as i32) as f32;
    let origin = [tex.w / 2.0, tex.h / 8.0];
    Some(LayerSprite {
        part: PlayerPart::Carpet,
        pos: [px - origin[0], py - origin[1]],
        size: [tex.w, tex.h / 6.0],
        // A07-0096 / `PlayerDrawLayers.cs:240`: `playerEffect`.
        uv: flip_uv_v(
            flip_uv(strip_uv(&tex, s.carpet_frame, 6), s.facing < 0.0),
            s.grav_dir == -1.0,
        ),
        // `PlayerDrawLayers.cs:226,232`: `colorArmorLegs` (the 0.75-height
        // light sample), not the body's `colorArmorBody`.
        color: color_armor_legs(s),
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_03_PortableStool` (`:246-259`): `Extra[102]` at
/// `Position + (width/2, height + 28)`.
fn portable_stool_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if !s.portable_stool || s.shadow != 0.0 {
        return None;
    }
    let tex = a.portable_stool?;
    let px = ((s.position[0] + s.player_size[0] * 0.5) as i32) as f32;
    let py = ((s.position[1] + s.player_size[1] + 28.0) as i32) as f32;
    Some(LayerSprite {
        part: PlayerPart::PortableStool,
        pos: [px - tex.w / 2.0, py - tex.h],
        size: [tex.w, tex.h],
        // A07-0096 / `PlayerDrawLayers.cs:254`: `playerEffect`.
        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color: color_armor_legs(s),
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_04_ElectrifiedDebuffBack` / `_34_...Front`
/// (`:260-279`, `:4020-4039`): the 7-frame lightning strip, two phase
/// samples (`num`, `num+3`) with the back/front halves picking opposite
/// frames; `colorElectricity = (255,255,255,100)`.
fn electrified_layers(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    front: bool,
) -> Vec<LayerSprite> {
    if !s.electrified || s.shadow != 0.0 {
        return Vec::new();
    }
    let Some(tex) = a.electrified else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut num = (s.misc_counter / 5) as i32;
    // `PlayerDrawLayers.cs:20` (`DrawPlayer_extra_TorsoPlus`): the BACK pass
    // sits inside the TorsoPlus/Minus pair, so the seated `torsoOffset` rides
    // it; the front pass (`:4020-4039`) does not.
    let mut anchor = body_anchor(s);
    if !front {
        anchor[1] += seat_drop(s);
    }
    for _ in 0..2 {
        num = num.rem_euclid(7);
        let draw = if front {
            num > 1 && num < 5
        } else {
            num <= 1 || num >= 5
        };
        if draw {
            let origin = [tex.w / 2.0, tex.h / 14.0];
            out.push(LayerSprite {
                part: if front {
                    PlayerPart::ElectrifiedFront
                } else {
                    PlayerPart::ElectrifiedBack
                },
                pos: [anchor[0] - origin[0], anchor[1] - origin[1]],
                size: [tex.w, tex.h / 7.0],
                // A07-0096 / `PlayerDrawLayers.cs:273,4033`: `playerEffect`.
                uv: flip_uv_v(
                    flip_uv(strip_uv(&tex, num, 7), s.facing < 0.0),
                    s.grav_dir == -1.0,
                ),
                color: [1.0, 1.0, 1.0, 100.0 / 255.0],
                rotation: s.body_rotation,
                dye: 0,
            });
        }
        num += 3;
    }
    out
}

/// `DrawPlayer_05_ForbiddenSetRing` (`:280-318`): the body ring plus its
/// four `GlowMask[217]` motes.
fn forbidden_ring_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if !s.set_forbidden || s.shadow != 0.0 {
        return Vec::new();
    }
    let (Some(ring), Some(glow)) = (a.forbidden_ring, a.forbidden_glow) else {
        return Vec::new();
    };
    // `PlayerDrawSet.cs:1689-1698`: the mount-hide adjustments blank
    // `colorArmorBody` to `Color.Transparent`, so `Lerp(Transparent, White,
    // 0.7f)` (`PlayerDrawLayers.cs:284`) is the fixed 178-gray/alpha tint.
    let mut color = if mount_hide_mode(s) != 0 {
        [178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0]
    } else {
        lerp4(color_armor_body(s), [1.0, 1.0, 1.0, 1.0], 0.7)
    };
    let locked = s.forbidden_cooldown_locked;
    let tau = std::f32::consts::TAU;
    let mut num = (((s.misc_counter as f32 / 300.0) * tau).sin() * 6.0) as i32;
    let mut num2 = ((s.misc_counter as f32 / 75.0) * tau).cos() * 4.0;
    let mut color2 = [80.0 / 255.0, 70.0 / 255.0, 40.0 / 255.0, 0.0];
    let m = (num2 / 8.0 + 0.5) * 0.8;
    color2 = [color2[0] * m, color2[1] * m, color2[2] * m, color2[3] * m];
    if locked {
        num = 0;
        num2 = 2.0;
        color2 = [
            80.0 / 255.0 * 0.3,
            70.0 / 255.0 * 0.3,
            40.0 / 255.0 * 0.3,
            0.0,
        ];
        color[0] *= 0.5;
        color[1] *= 0.5;
        color[2] *= 1.0;
    }
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let mut anchor = body_anchor(s);
    // `PlayerDrawLayers.cs:20`: `05_ForbiddenSetRing` draws inside the
    // `DrawPlayer_extra_TorsoPlus/Minus` pair (`LegacyPlayerRenderer.cs:171`).
    anchor[1] += seat_drop(s);
    let (n3, n4) = if s.head_armor == 238 { (14.0, 24.0) } else { (10.0, 20.0) };
    anchor[0] += -dir * n3;
    anchor[1] += -n4 * s.grav_dir + num as f32 * s.grav_dir;
    let mut out = Vec::new();
    out.push(LayerSprite {
        part: PlayerPart::ForbiddenRing,
        pos: [anchor[0] - ring.w / 2.0, anchor[1] - ring.h / 2.0],
        size: [ring.w, ring.h],
        // A07-0096 / `PlayerDrawLayers.cs:309`: `playerEffect`.
        uv: flip_uv_v(flip_uv(ring.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color,
        rotation: s.body_rotation,
        // `PlayerDrawLayers.cs:300`: the ring body uses `shader = cBody`; the
        // four glow motes below stay plain.
        dye: s.c_body,
    });
    for k in 0..4 {
        let a_ang = k as f32 * std::f32::consts::FRAC_PI_2;
        let (sn, cs) = a_ang.sin_cos();
        let p = [anchor[0] + cs * num2, anchor[1] + sn * num2];
        out.push(LayerSprite {
            part: PlayerPart::ForbiddenRing,
            // `:313`: the mote origin is the RING sheet's half (`value.Size()
            // / 2f`), not the glow sheet's.
            pos: [p[0] - ring.w / 2.0, p[1] - ring.h / 2.0],
            size: [glow.w, glow.h],
            // A07-0096 / `PlayerDrawLayers.cs:312`: `playerEffect`.
            uv: flip_uv_v(flip_uv(glow.uv, s.facing < 0.0), s.grav_dir == -1.0),
            color: color2,
            rotation: s.body_rotation,
            dye: 0,
        });
    }
    out
}

/// `DrawPlayer_05_2_SafemanSun` (`:349-386`): head 238's sun ring.
fn safeman_sun_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if s.head_armor != 238 || s.shadow != 0.0 {
        return Vec::new();
    }
    let Some(tex) = a.safeman_sun else {
        return Vec::new();
    };
    // `PlayerDrawSet.cs:1689-1698` + `PlayerDrawLayers.cs:355`: with a hide
    // mount `colorArmorBody` is `Color.Transparent`, so `Lerp(Transparent,
    // White, 0.7f)` is the fixed 178-gray/alpha tint.
    let color = if mount_hide_mode(s) != 0 {
        [178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0]
    } else {
        lerp4(color_armor_body(s), [1.0, 1.0, 1.0, 1.0], 0.7)
    };
    let tau = std::f32::consts::TAU;
    let num = (((s.misc_counter as f32 / 300.0) * tau).sin() * 6.0) as i32;
    let num2 = ((s.misc_counter as f32 / 75.0) * tau).cos() * 4.0;
    let mut color2 = [80.0 / 255.0, 70.0 / 255.0, 40.0 / 255.0, 0.0];
    let m = (num2 / 8.0 + 0.5) * 0.8;
    color2 = [color2[0] * m, color2[1] * m, color2[2] * m, color2[3] * m];
    let mut n3 = 8.0;
    let mut n4 = 20.0;
    n3 += 4.0;
    n4 += 4.0;
    if let Some(m) = s.mount {
        if matches!(m.id, 55 | 56 | 61) {
            n4 -= 22.0;
        }
    }
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let mut anchor = body_anchor(s);
    // `PlayerDrawLayers.cs:20`: the Safeman sun draws inside the
    // `DrawPlayer_extra_TorsoPlus/Minus` pair.
    anchor[1] += seat_drop(s);
    anchor[0] += -dir * n3;
    anchor[1] += -n4 * s.grav_dir + num as f32 * s.grav_dir;
    let mut out = Vec::new();
    out.push(LayerSprite {
        part: PlayerPart::SafemanSun,
        pos: [anchor[0] - tex.w / 2.0, anchor[1] - tex.h / 2.0],
        size: [tex.w, tex.h],
        // A07-0096 / `PlayerDrawLayers.cs:372`: `playerEffect`.
        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color,
        rotation: s.body_rotation,
        dye: 0,
    });
    for k in 0..4 {
        let a_ang = k as f32 * std::f32::consts::FRAC_PI_2;
        let (sn, cs) = a_ang.sin_cos();
        let p = [anchor[0] + cs * num2, anchor[1] + sn * num2];
        out.push(LayerSprite {
            part: PlayerPart::SafemanSun,
            pos: [p[0] - tex.w / 2.0, p[1] - tex.h / 2.0],
            size: [tex.w, tex.h],
            // A07-0096 / `PlayerDrawLayers.cs:377`: `playerEffect`.
            uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
            color: color2,
            rotation: s.body_rotation,
            dye: 0,
        });
    }
    out
}

/// `DrawPlayer_06_WebbedDebuffBack` (`:387-397`) / `33`'s webbed arm
/// (`:3887-3894`): the descending / standing web wrap (`colorArmorBody*0.75`).
fn webbed_layer(s: &PlayerCompositeState, a: &PlayerAssets, back: bool) -> Option<LayerSprite> {
    if !s.webbed || s.shadow != 0.0 {
        return None;
    }
    // `PlayerDrawLayers.cs:3997-4009`: the front wrap is the `else if` of the
    // frozen arm and lives inside `if (!shimmering)`.
    if !back && (s.frozen || s.shimmering) {
        return None;
    }
    if back && s.velocity_y == 0.0 {
        return None;
    }
    if !back && s.velocity_y != 0.0 {
        return None;
    }
    let tex = if back { a.webbed_back? } else { a.webbed_front? };
    let mut anchor = body_anchor(s);
    if back {
        // `PlayerDrawLayers.cs:20`: the back pass draws inside the
        // TorsoPlus/Minus pair.
        anchor[1] += seat_drop(s);
    } else {
        anchor[1] += s.player_size[1] / 2.0;
    }
    let cb = color_armor_body(s);
    let color = [
        cb[0] * 0.75,
        cb[1] * 0.75,
        cb[2] * 0.75,
        0.75,
    ];
    Some(LayerSprite {
        part: if back {
            PlayerPart::WebbedBack
        } else {
            PlayerPart::WebbedDebuff
        },
        pos: [anchor[0] - tex.w / 2.0, anchor[1] - tex.h / 2.0],
        size: [tex.w, tex.h],
        // A07-0096 / `PlayerDrawLayers.cs:394,4014`: `playerEffect`.
        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color,
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_01_3_BackHead` (`:319-338`): the six two-layer helmets'
/// `ArmorHead[FrontToBackID[head]]` sprite behind the head.
fn back_head_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    let back = crate::id_tables::head_front_to_back(s.head_armor);
    if back < 0 {
        return None;
    }
    let tex = a.armor_head.get(back as usize).copied().flatten()?;
    let flip = s.facing < 0.0;
    // `PlayerDrawLayers.cs:326-328`: `pos = drawinfo.helmetOffset;
    // ApplyHeadOffsetFromMount(ref pos)` — the same helmet/face-head/mount
    // nudge the front Helmet layer adds (`:2095-2097`).
    let face_head = alt_face_head(s.head_armor, s.face_head);
    let helmet_off = helmet_draw_offset_full(
        s.head_armor,
        s.hair_style,
        face_head,
        s.mount.map_or(-1, |m| m.id),
        s.facing,
        s.grav_dir,
    );
    let mount_pos = mount_head_offset(s);
    let mut pos = part_pos(s, seat_drop(s), HEAD_PIVOT, s.head_rotation);
    pos[0] += helmet_off[0] + mount_pos[0];
    pos[1] += helmet_off[1] + mount_pos[1];
    Some(LayerSprite {
        part: PlayerPart::BackHead,
        pos,
        size: [40.0, 56.0],
        // A07-0096 / `PlayerDrawLayers.cs:328`: `playerEffect`.
        uv: flip_uv_v(
            flip_uv(player_frame_uv(&tex, s.body_frame), flip),
            s.grav_dir == -1.0,
        ),
        color: color_armor_head(s),
        rotation: s.head_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_GetMountOffsetForFaceAcc` (`PlayerDrawLayers.cs:2775-2801`):
/// mount 52 offsets by `(28, -2) * Directions`; mounts 54/55/56/61 add
/// `ApplyHeadOffsetFromMount - GetHelmetOffsetAddonFromMount` (the addon is
/// mount-54 only, so zero elsewhere).
fn face_acc_mount_offset(s: &PlayerCompositeState) -> [f32; 2] {
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let mount_id = s.mount.map_or(-1, |m| m.id);
    match mount_id {
        52 => [28.0 * dir, -2.0 * grav],
        54 => {
            let m = mount_head_offset(s);
            let a = helmet_offset_addon_from_mount(s.head_armor, mount_id, s.facing, s.grav_dir);
            [m[0] - a[0], m[1] - a[1]]
        }
        55 | 56 | 61 => mount_head_offset(s),
        _ => [0.0, 0.0],
    }
}

/// `Utils.MultiLerp` (`Utils.cs:279-290`): piecewise linear interpolation over
/// `values`; the segment index walks while `percent / limit > 1` and the local
/// amount is `(percent - step * i) / step`.
fn multi_lerp(percent: f32, values: &[f32]) -> f32 {
    let step = 1.0 / (values.len() as f32 - 1.0);
    let mut limit = step;
    let mut idx = 0usize;
    while percent / limit > 1.0 && idx < values.len() - 2 {
        limit += step;
        idx += 1;
    }
    let t = (percent - step * idx as f32) / step;
    let (a, b) = (values[idx], values[idx + 1]);
    a + (b - a) * t
}

/// `DrawPlayer_ChippysHeadband` (`PlayerDrawLayers.cs:2690-2773`, A07-0099):
/// the face slot 23 (Chippy's Headband, item 5628) `Extra[279]` strip that
/// `DrawPlayer_01_3_BackHead` (`:333-336`) draws after the back-head helmet.
/// 13 frames: frame 0 at rest, frames 1..=6 / 7..=12 cycle with the trailing
/// shadow stretch; the rotation is the last shadow angle plus the wind term.
/// The trail reads the `<= 20` ring slots `PlayerCompositeState` carries
/// (`advanced_shadow_pos`, `advanced_shadow_count`; C# loops up to 30) and
/// the angle origin is `s.position`; `headPosition` is omitted like every
/// other head layer (the state carries no ragdoll head offset yet).
fn chippys_headband_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.face != 23 {
        return None;
    }
    let tex = a.extra_279?;
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let grav = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    // `:2692-2712`: `Extra[279]` 13-row sheet, `GetFaceDrawOffset(face)` +
    // the velociraptor/Rock-Golem addon + `GetMountOffsetForFaceAcc`.
    let frame_h = (tex.h as i32 / 13) as f32;
    let mount_id = s.mount.map_or(-1, |m| m.id);
    let is_velociraptor = mount_id == 54;
    let mut face_off = face_draw_offset(s.face, s.head_armor, s.facing, s.grav_dir);
    if is_velociraptor && s.head_armor == 241 {
        let a = helmet_offset_addon_from_mount(s.head_armor, mount_id, s.facing, s.grav_dir);
        face_off[0] += a[0];
        face_off[1] += a[1];
    }
    let mount_vec = face_acc_mount_offset(s);
    face_off[0] += mount_vec[0];
    face_off[1] += mount_vec[1];
    // `:2713-2725`: the trail stretch = `clamp(sum of consecutive shadow
    // distances, slots 1..=min(count-1, 30), /160, 0..1)`, and `num10` is the
    // angle from `drawPlayer.position` to shadow 1 (`Vector2.AngleFrom`).
    let n = (s.advanced_shadow_count - 1).min(30);
    let mut len = 0.0f32;
    let mut trail_angle = 0.0f32;
    for k in (1..=n).rev() {
        let a1 = s.advanced_shadow_pos[k as usize];
        let b1 = s.advanced_shadow_pos[(k - 1) as usize];
        if k == 1 {
            trail_angle = (s.position[1] - a1[1]).atan2(s.position[0] - a1[0]);
        }
        len += ((a1[0] - b1[0]).powi(2) + (a1[1] - b1[1]).powi(2)).sqrt();
    }
    let stretch = (len / 160.0).clamp(0.0, 1.0);
    // `:2726-2747`: `num7 = -WindForVisuals * 0.45 * Directions.Y *
    // MultiLerp(miscCounter % 100 / 100, ...)`; `num6` picks the band
    // (`>= 0.8` -> 2, `>= 0.4` -> 1, else 0) and the frame cycles 1..=6 /
    // 7..=12 on `miscCounter` (`(int)Utils.Lerp(lo, hi, t)` truncates).
    const WIND_LERP: [f32; 10] = [0.3, 0.5, 0.8, 1.0, 0.8, 1.0, 0.7, 0.6, 0.8, 0.3];
    let wind = -s.wind_for_visuals
        * 0.45
        * grav
        * multi_lerp((s.misc_counter % 100) as f32 / 100.0, &WIND_LERP);
    let frame = if stretch >= 0.8 {
        let t = (s.misc_counter % 18) as f32 / 18.0;
        (7.0 + (12.0 - 7.0) * t) as i32
    } else if stretch >= 0.4 {
        let t = (s.misc_counter % 24) as f32 / 24.0;
        (1.0 + (6.0 - 1.0) * t) as i32
    } else {
        0
    };
    // `:2748-2754`: `num5 = num10` (+PI facing left) + wind, `%= 2π`.
    let mut rot = trail_angle;
    if rot != 0.0 && dir < 0.0 {
        rot += std::f32::consts::PI;
    }
    rot += wind;
    rot %= std::f32::consts::TAU;
    // `:2756-2764`: `vector2 = (26,22)`, X 46 facing left, Y `56 - Y` under
    // inverted gravity.
    let mut origin = [26.0f32, 22.0];
    if dir < 0.0 {
        origin[0] = 46.0;
    }
    if grav < 0.0 {
        origin[1] = 56.0 - origin[1];
    }
    // `:2765-2770`: the truncated body anchor + origin + `(1,-2)*Directions`
    // + `OffsetsPlayerHeadgear[row]` shifted `Y -= 2` and mirrored by
    // `Directions.Y`.
    let bx = (s.position[0] - tex.w / 2.0 + s.player_size[0] / 2.0).trunc();
    // C0452: `DrawPlayer_01_3_BackHead` sits inside the TorsoPlus/Minus span
    // (`LegacyPlayerRenderer.cs:183-187`), so `drawinfo.Position` carries the
    // seated `torsoOffset`; `vector3` also adds `drawPlayer.headPosition`
    // (`PlayerDrawSet.cs:1732-1734`: +6 Y under gravDir −1 while alive).
    let by = (s.position[1] + seat_drop(s) + s.player_size[1] - frame_h + 4.0).trunc();
    let head_pos_y = if s.grav_dir < 0.0 && !s.dead { 6.0 } else { 0.0 };
    face_off[0] += 1.0 * dir;
    face_off[1] += -2.0 * grav;
    let row = (s.body_frame as usize).min(19);
    let hg_y = (crate::player::offsets_player_headgear_y(row) - 2.0) * grav;
    let p = [
        bx + face_off[0] + origin[0],
        by + head_pos_y + face_off[1] + origin[1] + hg_y,
    ];
    // `LayerSprite` rotates around its top-left while XNA rotates around
    // `origin`: top-left = P - R(rot)·origin.
    let (sin, cos) = rot.sin_cos();
    let top_left = [
        p[0] - (origin[0] * cos - origin[1] * sin),
        p[1] - (origin[0] * sin + origin[1] * cos),
    ];
    Some(LayerSprite {
        part: PlayerPart::ChippysHeadband,
        pos: top_left,
        size: [tex.w, frame_h],
        uv: flip_uv_v(flip_uv(wing_uv(&tex, 13, frame), dir < 0.0), grav < 0.0),
        color: color_armor_head(s),
        rotation: rot,
        dye: 0,
    })
}

/// `DrawPlayer_13_ArmorBackCoat`/`16_ArmorLongCoat` (`:1440-1456`,
/// `:1793-1824`): the `ArmorLegs[extension]` long-coat strip at the leg
/// anchor. `back` selects the carried-coat (`coat`) arm; otherwise the body
/// and coat extensions both draw.
fn long_coat_layers(s: &PlayerCompositeState, a: &PlayerAssets, back: bool) -> Vec<LayerSprite> {
    let mut out = Vec::new();
    if back {
        let ext = crate::id_tables::matching_body_extension_back(s.coat);
        push_long_coat(&mut out, s, a, back, ext, s.c_coat);
    } else {
        let ext = crate::id_tables::matching_body_extension(s.body_armor, !s.female);
        push_long_coat(&mut out, s, a, back, ext, s.c_body);
        let ext = crate::id_tables::matching_body_extension(s.coat, !s.female);
        push_long_coat(&mut out, s, a, back, ext, s.c_coat);
    }
    out
}

fn push_long_coat(
    out: &mut Vec<LayerSprite>,
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    back: bool,
    ext: i16,
    dye: u32,
) {
    if ext <= 0 {
        return;
    }
    let Some(tex) = a.armor_legs.get(ext as usize).copied().flatten() else {
        return;
    };
    let part = if back {
        PlayerPart::ArmorBackCoat
    } else {
        PlayerPart::ArmorLongCoat
    };
    let color = color_armor_body(s);
    if s.sitting && !crate::id_tables::does_not_support_sitting_draw(ext) {
        // `PlayerDrawLayers.cs:1448`: the carried back coat passes
        // `(0, seatYOffset)` as `DrawSittingLegs`' offset (the front coat at
        // `:1793-1824` keeps the default (0,0)).
        let seat = if back { s.seat_y_offset as f32 } else { 0.0 };
        push_sitting_legs(out, part, Some(tex), s, color, ext, false, [0.0, seat], dye);
        // `DrawLongCoat` (`:1825-1838`): the ChickenBonesRobe extension 238
        // adds the `GlowMask[363]` copy with the ChickenBones glow tint ×
        // `stealth² · (1 - shadow)` on top of the glow's own `(1 - shadow)`
        // (`GetImmuneAlphaPure`; the whole-set `apply_shadow` supplies it).
        if ext == 238 {
            if let Some(glow) = player_glow_tex(a, 363) {
                let c = chicken_bones_robe_glow(s);
                push_sitting_legs(out, part, Some(glow), s, c, ext, false, [0.0, seat], dye);
            }
        }
        return;
    }
    let flip = s.facing < 0.0;
    // `LegacyPlayerRenderer.cs:205-207`: 16_ArmorLongCoat draws inside the
    // `TorsoPlus/Minus` span, so the seated `torsoOffset` rides the tall
    // branch too (13_ArmorBackCoat at `:193` sits outside it).
    let shift = if back { 0.0 } else { seat_drop(s) };
    // C0452: the front coat (`16_ArmorLongCoat`) rides body_layers' final
    // `grav_flip` pass; the back coat (`13_ArmorBackCoat`) is pushed straight
    // into `assemble_layers` (`LegacyPlayerRenderer.cs:193`) and flips here.
    let grav_flip = back && s.grav_dir == -1.0;
    out.push(LayerSprite {
        part,
        pos: part_pos(s, shift, [0.0, 0.0], 0.0),
        size: [40.0, 56.0],
        uv: flip_uv_v(flip_uv(player_frame_uv(&tex, s.leg_frame), flip), grav_flip),
        color,
        rotation: 0.0,
        dye,
    });
    // `DrawLongCoat`'s extension-238 glow (`:1828-1837`).
    if ext == 238 {
        if let Some(glow) = player_glow_tex(a, 363) {
            out.push(LayerSprite {
                part,
                pos: part_pos(s, shift, [0.0, 0.0], 0.0),
                size: [40.0, 56.0],
                uv: flip_uv_v(flip_uv(player_frame_uv(&glow, s.leg_frame), flip), grav_flip),
                color: chicken_bones_robe_glow(s),
                rotation: 0.0,
                dye,
            });
        }
    }
}

/// `DrawPlayer_15_SkinLongCoat` (`:1779-1792`): the `Player_{skinVar}_14`
/// coat for skin variants 3/7/8 with no body armour.
fn skin_long_coat_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if !matches!(s.skin_variant, 3 | 7 | 8) || s.body_armor > 0 || s.invis {
        return Vec::new();
    }
    let Some(tex) = a.long_coat.get(s.skin_variant as usize).copied().flatten() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let color = body_tint(s, s.light, s.shirt_color);
    if s.sitting {
        push_sitting_legs(&mut out, PlayerPart::SkinLongCoat, Some(tex), s, color, s.leg_armor, true, [0.0, 0.0], 0);
        return out;
    }
    let flip = s.facing < 0.0;
    out.push(LayerSprite {
        part: PlayerPart::SkinLongCoat,
        pos: part_pos(s, 0.0, [0.0, 0.0], 0.0),
        size: [40.0, 56.0],
        // C0452: body_layers' final `grav_flip` pass owns the vertical flip.
        uv: flip_uv(player_frame_uv(&tex, s.leg_frame), flip),
        color,
        rotation: 0.0,
        dye: 0,
    });
    out
}

/// `DrawPlayer_21_1_Magiluminescence` (`:2673-2689`): neck 11's `Glow[310]`
/// aura; the blend collapses to transparent at full light.
fn magilum_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.shadow != 0.0 || s.neck != 11 {
        return None;
    }
    let tex = a.magilum?;
    let t = clamp01((s.light[0] + s.light[1] + s.light[2]) / 3.0);
    let color = lerp4(
        [140.0 / 255.0, 140.0 / 255.0, 35.0 / 255.0, 12.0 / 255.0],
        [0.0, 0.0, 0.0, 0.0],
        t,
    );
    if color == [0.0, 0.0, 0.0, 0.0] {
        return None;
    }
    // `PlayerDrawLayers.cs:2673-2688` (`:2673-2689` in the cited list): the
    // `bodyFrame` 40x56 cell at the body anchor (`Position + (width/2,
    // height - 24)`) minus the `bodyVect` (20, 28) pivot. The call sits
    // inside the `TorsoPlus/Minus` pair (`LegacyPlayerRenderer.cs:205-216`),
    // so the seated `torsoOffset` rides it.
    let flip = s.facing < 0.0;
    let mut anchor = body_anchor(s);
    anchor[1] += seat_drop(s);
    Some(LayerSprite {
        part: PlayerPart::Magilum,
        pos: [anchor[0] - 20.0, anchor[1] - 28.0],
        size: [40.0, 56.0],
        // C0452: body_layers' final `grav_flip` pass owns the vertical flip.
        uv: flip_uv(player_frame_uv(&tex, s.body_frame), flip),
        color,
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_24_Pulley` (`:3034-3055`): the rope-climb pulley sprite while
/// `pulley && itemAnimation == 0`.
fn pulley_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if !s.pulley || s.swing != 0.0 {
        return None;
    }
    let tex = a.pulley?;
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let mut px = s.position[0] + s.player_size[0] / 2.0 - 9.0 * dir;
    let py;
    let rotation;
    // `LegacyPlayerRenderer.cs:205-246`: 24_Pulley sits inside the
    // `TorsoPlus/Minus` span, so `Position.Y` carries the seated `torsoOffset`.
    if s.pulley_dir == 2 {
        py = s.position[1] + seat_drop(s) + s.player_size[1] / 2.0 + 2.0 * s.grav_dir
            - 25.0 * s.grav_dir;
        rotation = 0.0;
    } else {
        px += 10.0 * dir;
        py = s.position[1] + seat_drop(s) + s.player_size[1] / 2.0 + 2.0 * s.grav_dir
            - 26.0 * s.grav_dir;
        rotation = 0.35 * -dir;
    }
    let origin = [tex.w / 2.0, tex.h / 4.0];
    // XNA rotates about `origin`: the pre-rotation top-left is
    // `anchor - R(rotation) * origin`.
    let (sin_r, cos_r) = rotation.sin_cos();
    Some(LayerSprite {
        part: PlayerPart::Pulley,
        pos: [
            ((px as i32) as f32) - (origin[0] * cos_r - origin[1] * sin_r),
            ((py as i32) as f32) - (origin[0] * sin_r + origin[1] * cos_r),
        ],
        size: [tex.w, tex.h / 2.0],
        uv: flip_uv_v(
            flip_uv(strip_uv(&tex, s.pulley_frame, 2), s.facing < 0.0),
            s.grav_dir == -1.0,
        ),
        color: color_armor_head(s),
        rotation,
        dye: 0,
    })
}

/// `DrawPlayer_26_SolarShield` (`:3130-3146`): the Solar Flare shield's
/// `Extra[61..63]` sprite at the orb position.
fn solar_shield_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.solar_shields <= 0 || s.shadow != 0.0 || s.dead {
        return None;
    }
    let idx = (s.solar_shields - 1).clamp(0, 2) as usize;
    let tex = a.solar_shields[idx]?;
    let pos = s.solar_shield_pos[0];
    let mut num = (pos[1] * 0.5).atan2(pos[0]);
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    if dir == -1.0 {
        num += std::f32::consts::PI;
    }
    let rotation = num + std::f32::consts::PI / 50.0 * dir;
    // `PlayerDrawLayers.cs:30-38` + `LegacyPlayerRenderer.cs:232-234`: the
    // `extra_MountPlus/Minus` pair wraps 26_SolarShield, adding
    // `(int)mountOffSet / 2` to `Position.Y`. `mountOffSet` is
    // `HeightOffsetVisual` (`PlayerDrawSet.cs:429`; `Player.cs:3224-3236`) =
    // the mount's `PlayerOffset` (the portable stool's `VisualYOffset` is not
    // modelled on the state).
    let mount_half = (s.mount.map_or(0, |m| m.player_offset) / 2) as f32;
    // `:3142`: the centre is the per-component truncated `(int)(Position +
    // width/2)` / `(int)(Position + height/2)` (int division of the hitbox
    // size) and only then `+ solarShieldPos[0]`.
    let center = [
        ((s.position[0] + (s.player_size[0] as i32 / 2) as f32) as i32) as f32,
        // `LegacyPlayerRenderer.cs:205-246`: 26_SolarShield sits inside the
        // `TorsoPlus/Minus` span, so `Position.Y` carries the seated `torsoOffset`.
        ((s.position[1] + seat_drop(s) + mount_half + (s.player_size[1] as i32 / 2) as f32) as i32)
            as f32,
    ];
    let p = [center[0] + pos[0], center[1] + pos[1]];
    Some(LayerSprite {
        part: PlayerPart::SolarShield,
        pos: [p[0] - tex.w / 2.0, p[1] - tex.h / 2.0],
        size: [tex.w, tex.h],
        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color: [1.0, 1.0, 1.0, 127.0 / 255.0],
        rotation,
        dye: 0,
    })
}

/// `DrawPlayer_33_FrozenOrWebbedDebuff`'s frozen arm (`:3877-3886`): the
/// `Frozen` wrap at `colorArmorBody * 0.55`.
fn frozen_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if s.shimmering || !s.frozen || s.shadow != 0.0 {
        return None;
    }
    let tex = a.frozen?;
    let anchor = body_anchor(s);
    let cb = color_armor_body(s);
    let color = [
        cb[0] * 0.55,
        cb[1] * 0.55,
        cb[2] * 0.55,
        0.55,
    ];
    Some(LayerSprite {
        part: PlayerPart::FrozenDebuff,
        pos: [anchor[0] - tex.w / 2.0, anchor[1] - tex.h / 2.0],
        size: [tex.w, tex.h],
        uv: flip_uv_v(flip_uv(tex.uv, s.facing < 0.0), s.grav_dir == -1.0),
        color,
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_35_IceBarrier` (`:4040-4050`): the 12-frame `IceBarrier`
/// strip, origin taken from `TextureAssets.Frozen` (the C# quirk).
fn ice_barrier_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    if !s.ice_barrier || s.shadow != 0.0 {
        return None;
    }
    let tex = a.ice_barrier?;
    let frame = a.frozen?;
    let h = tex.h / 12.0;
    let anchor = body_anchor(s);
    Some(LayerSprite {
        part: PlayerPart::IceBarrier,
        pos: [anchor[0] - frame.w / 2.0, anchor[1] - frame.h / 2.0],
        size: [tex.w, h],
        uv: flip_uv_v(
            flip_uv(strip_uv(&tex, s.ice_barrier_frame, 12), s.facing < 0.0),
            s.grav_dir == -1.0,
        ),
        color: [1.0, 1.0, 1.0, 1.0],
        rotation: 0.0,
        dye: 0,
    })
}

/// `DrawPlayer_36_CTG` (`:4051-4127`): the orbiting large-gem ring above the
/// player. `Main.mouseTextColor` is `s.mouse_text_color`.
fn ctg_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if s.shadow != 0.0 || s.owned_large_gems == 0 {
        return Vec::new();
    }
    let mut count = 0.0f32;
    for i in 0..7 {
        if s.owned_large_gems & (1 << i) != 0 {
            count += 1.0;
        }
    }
    if count <= 0.0 {
        return Vec::new();
    }
    let num2 = 1.0 - count * 0.06;
    let mut num3 = (count - 1.0) * 4.0;
    num3 += match count as i32 {
        2 => 10.0,
        3 => 8.0,
        4 | 5 => 6.0,
        6 => 2.0,
        _ => 0.0,
    };
    let tau = std::f32::consts::TAU;
    let num4 = s.misc_counter as f32 / 300.0 * tau;
    let num5 = tau / count;
    let mut num6 = 0.0f32;
    // `PlayerDrawLayers.cs:4102-4104`: `num7 = 38f - HeightOffsetVisual`,
    // then `vector2 = ((int)(Center.X), (int)(Position.Y - num7))` —
    // `Center.X` = `Position.X + (float)(width / 2)` (`PlayerDrawSet.cs:264`)
    // and `drawinfo.Position.Y` already carries `- HeightOffsetVisual`
    // (`PlayerDrawSet.cs:429-430`), so the two cancel; `vector2 -=
    // VisualPositionOffset` after the truncation. The port's `position`
    // carries the mount's `PlayerOffset` shift and the visual offset.
    let player_offset = s.mount.map_or(0, |m| m.player_offset) as f32;
    let visual_x = s
        .mount
        .map_or(0.0, |m| mount_visual_offset_x(m.id, s.facing));
    let center = [
        ((s.position[0] + (s.player_size[0] as i32 / 2) as f32) as i32) as f32 - visual_x,
        ((s.position[1] - 38.0 + player_offset) as i32) as f32,
    ];
    let mouse = s.mouse_text_color;
    let mut out = Vec::new();
    for j in 0..7 {
        if s.owned_large_gems & (1 << j) == 0 {
            num6 += 1.0;
            continue;
        }
        let ang = num4 + num5 * (j as f32 - num6);
        let (sn, cs) = ang.sin_cos();
        let Some(gem) = a.gems[j as usize] else {
            continue;
        };
        // `PlayerDrawLayers.cs:4120`: `((float)(int)Main.mouseTextColor / 1000f + 0.8f) * num8`.
        let scale = (mouse as f32 / 1000.0 + 0.8) * num2;
        let p = [center[0] + cs * num3, center[1] + sn * num3];
        // `new Color(250, 250, 250, Main.mouseTextColor / 2)`: the alpha is the
        // C# integer division before the byte normalisation.
        let alpha = ((mouse as i32) / 2) as f32 / 255.0;
        out.push(LayerSprite {
            part: PlayerPart::Ctg,
            pos: [
                p[0] - gem.w / 2.0 * scale,
                p[1] - gem.h / 2.0 * scale,
            ],
            size: [gem.w * scale, gem.h * scale],
            uv: gem.uv,
            color: [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, alpha],
            rotation: 0.0,
            dye: 0,
        });
    }
    out
}

/// `Player.ApplyHeadOffsetFromMount` (`Player.cs:52268-52369`): the per-mount
/// head nudge the face/head layers add to their draw position. The table is
/// the same one `Player::apply_head_offset_from_mount` (`player.rs`) ports:
/// mounts 61/56/55/54, each with its frame ladder; `Directions = (dir,
/// gravDir)` (`Player.cs:3836`), so the Y half flips under inverted gravity.
fn mount_head_offset(s: &PlayerCompositeState) -> [f32; 2] {
    let Some(m) = s.mount else {
        return [0.0, 0.0];
    };
    let d = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let g = if s.grav_dir < 0.0 { -1.0 } else { 1.0 };
    let dirs = |v: [f32; 2]| [v[0] * d, v[1] * g];
    let add = |a: [f32; 2], b: [f32; 2]| [a[0] + b[0], a[1] + b[1]];
    let frame = m.frame;
    match m.id {
        // mount 61.
        61 => dirs([-2.0, 20.0]),
        // mount 56.
        56 => {
            let mut v = dirs([6.0, 18.0]);
            if matches!(frame, 1 | 2 | 6 | 7 | 8 | 9) {
                v = add(v, dirs([0.0, 2.0]));
            }
            v
        }
        // mount 55.
        55 => {
            let mut v = dirs([0.0, 18.0]);
            v = add(
                v,
                match frame {
                    1 => dirs([-2.0, 0.0]),
                    2 | 3 => dirs([-4.0, -2.0]),
                    4..=11 => dirs([4.0, 2.0]),
                    12 | 13 => dirs([6.0, 0.0]),
                    14 => dirs([6.0, 2.0]),
                    15 => dirs([4.0, 2.0]),
                    _ => [0.0, 0.0],
                },
            );
            v
        }
        // mount 54.
        54 => {
            let mut v = dirs([23.0, -8.0]);
            v = add(
                v,
                match frame {
                    5 => dirs([0.0, 4.0]),
                    6 => dirs([2.0, 2.0]),
                    7 => dirs([2.0, 0.0]),
                    8 | 9 | 11 | 12 | 13 | 15 => dirs([4.0, 4.0]),
                    10 | 14 => dirs([4.0, 2.0]),
                    16..=20 => dirs([4.0, 4.0]),
                    _ => [0.0, 0.0],
                },
            );
            v
        }
        _ => [0.0, 0.0],
    }
}

/// `DrawPlayer_38_EyebrellaCloud` (`:4157-4207`): the `Projectile_238`
/// 6-frame cloud, 3 copies at the MountedCenter-derived anchor.
fn eyebrella_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    if !s.eyebrella_cloud || s.shadow != 0.0 {
        return Vec::new();
    }
    let Some(tex) = a.eyebrella_cloud else {
        return Vec::new();
    };
    let frame = ((s.misc_counter % 18) / 6) as i32;
    let origin = [tex.w / 2.0, tex.h / 6.0 / 2.0];
    // `:4165-4171`: `pos = (0, -70)`; `ApplyHeadOffsetFromMount(ref pos)`;
    // mount 54 adds `(-14, 0) * Directions`; then
    // `vector = MountedCenter - (0, height * 0.5) + pos - screen`.
    let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
    let mut pos = [0.0f32, -70.0];
    let head_off = mount_head_offset(s);
    pos[0] += head_off[0];
    pos[1] += head_off[1];
    if s.mount.map_or(false, |m| m.id == 54) {
        pos[0] += -14.0 * dir;
    }
    // `Player.MountedCenter` (`Player.cs:3324-3334`):
    // `position + (width/2, BaseHeight/2 + HeightOffsetHitboxCenter)`. With
    // `BaseHeight = height - heightBoost` (`:3322`) and
    // `HeightOffsetHitboxCenter = -PlayerOffset + heightBoost`
    // (`Mount.cs:427-437`), `MountedCenter.Y - height * 0.5 = position.Y +
    // heightBoost/2 - PlayerOffset`. The port's `position` is the draw
    // `Position` (`player.position + gfx + seat/sleep + VisualPositionOffset
    // - PlayerOffset`), so undo the gfx and visual shifts; the seated/sleep
    // hitbox offsets are not exposed on the state.
    let visual_x = s
        .mount
        .map_or(0.0, |m| mount_visual_offset_x(m.id, s.facing));
    let boost = s
        .mount
        .and_then(|m| crate::mount::mount_data(m.id))
        .map_or(0, |d| d.height_boost) as f32;
    let cx = s.position[0] - visual_x + (s.player_size[0] as i32 / 2) as f32 + pos[0];
    let cy = s.position[1] - s.gfx_off_y + boost * 0.5 + pos[1];
    // `:4047`: `Lighting.GetColor((Top + (0,-30)).ToTileCoordinates())`, not
    // the body sample.
    let raw = |c: f32| (c.min(170.0 / 255.0) * 255.0) as u8;
    let color = [
        raw(s.light_eyebrella[0]) as f32 / 255.0,
        raw(s.light_eyebrella[1]) as f32 / 255.0,
        raw(s.light_eyebrella[2]) as f32 / 255.0,
        100.0 / 255.0,
    ];
    let num2 = (s.misc_counter % 50) as f32 / 50.0;
    let mut out = Vec::new();
    let uv = strip_uv(&tex, frame, 6);
    for i in 0..2 {
        let off = if i == 0 { -3.0 } else { 3.0 };
        let sign = if i == 0 { 1.0 } else { -1.0 };
        let ang = num2 * std::f32::consts::TAU * sign;
        let (sn, cs) = ang.sin_cos();
        // `(off, 0).RotatedBy(ang)`.
        let p = [cx + off * cs, cy + off * sn];
        out.push(LayerSprite {
            part: PlayerPart::Eyebrella,
            pos: [p[0] - origin[0], p[1] - origin[1]],
            size: [tex.w, tex.h / 6.0],
            uv: flip_uv_v(uv, s.grav_dir == -1.0),
            color: [color[0] * 0.65, color[1] * 0.65, color[2] * 0.65, color[3] * 0.65],
            rotation: 0.0,
            dye: 0,
        });
    }
    out.push(LayerSprite {
        part: PlayerPart::Eyebrella,
        pos: [cx - origin[0], cy - origin[1]],
        size: [tex.w, tex.h / 6.0],
        uv: flip_uv_v(uv, s.grav_dir == -1.0),
        color,
        rotation: 0.0,
        dye: 0,
    });
    out
}

/// `DrawPlayer_32_FrontAcc_BackPart` (`:3829-3871`): the right half of the
/// front accessory, behind the shield.
fn front_acc_back_half(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    let front = s.front_acc;
    if front <= 0 || (front as i32) >= crate::id_tables::ARMOR_FRONT_COUNT {
        return None;
    }
    if crate::id_tables::front_dont_draw_if_scarf_or_cape(front)
        && ((s.neck > 0 && crate::id_tables::neck_is_scarf(s.neck as i16))
            || (s.back > 0 && crate::id_tables::back_is_cape(s.back)))
    {
        return None;
    }
    let tex = a.acc_front.get(front as usize).copied().flatten()?;
    let flip = s.facing < 0.0;
    let mut anchor = body_anchor(s);
    // `:205`/`:230`: `32_FrontAcc_BackPart` draws inside the `extra_TorsoPlus`
    // span, so the seated `torsoOffset` rides it (the `:223` neck-layer call
    // is the only one wrapped in Minus/Plus).
    anchor[1] += seat_drop(s);
    // `GetFrontDrawOffset` (`Player.cs:4896-4905`) is part of the shared
    // `vector` in BOTH `_FrontPart` and `_BackPart`: front 13 → −2 x × facing.
    // Applying it to only the front half would misalign the pair.
    if front == 13 {
        anchor[0] += -2.0 * if flip { -1.0 } else { 1.0 };
    }
    // The right half: origin.x 0 when not flipped, 20 when flipped.
    let left = if flip {
        [anchor[0] - 20.0, anchor[1] - 28.0]
    } else {
        [anchor[0], anchor[1] - 28.0]
    };
    Some(LayerSprite {
        part: PlayerPart::FrontAcc,
        pos: left,
        size: [20.0, 56.0],
        uv: flip_uv_v(
            flip_uv(half_frame_uv(&tex, s.body_frame, true), s.facing < 0.0),
            s.grav_dir == -1.0,
        ),
        color: color_armor_body(s),
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `DrawPlayer_32_FrontAcc_FrontPart` (`:3786-3827`): the left half, drawn
/// in the front slot (or the neck-acc slot for front 6/13).
fn front_acc_front_half(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    let front = s.front_acc;
    if front <= 0 || (front as i32) >= crate::id_tables::ARMOR_FRONT_COUNT {
        return None;
    }
    if crate::id_tables::front_dont_draw_if_scarf_or_cape(front)
        && ((s.neck > 0 && crate::id_tables::neck_is_scarf(s.neck as i16))
            || (s.back > 0 && crate::id_tables::back_is_cape(s.back)))
    {
        return None;
    }
    let tex = a.acc_front.get(front as usize).copied().flatten()?;
    let flip = s.facing < 0.0;
    let mut anchor = body_anchor(s);
    // `GetFrontDrawOffset` (`Player.cs:4896-4905`): front 13 → −2 x.
    if front == 13 {
        anchor[0] += -2.0 * if flip { -1.0 } else { 1.0 };
    }
    let left = if flip {
        [anchor[0], anchor[1] - 28.0]
    } else {
        [anchor[0] - 20.0, anchor[1] - 28.0]
    };
    Some(LayerSprite {
        part: PlayerPart::FrontAccFront,
        pos: left,
        size: [20.0, 56.0],
        uv: flip_uv_v(
            flip_uv(half_frame_uv(&tex, s.body_frame, false), s.facing < 0.0),
            s.grav_dir == -1.0,
        ),
        color: color_armor_body(s),
        rotation: s.body_rotation,
        dye: 0,
    })
}

/// `PlayerDrawSet.drawFrontAccInNeckAccLayer` (`PlayerDrawSet.cs:1794-1804`).
fn front_acc_in_neck_layer(s: &PlayerCompositeState) -> bool {
    let front = s.front_acc;
    if front <= 0 {
        return false;
    }
    if crate::id_tables::front_draws_in_neck_layer_always(front) {
        return true;
    }
    s.body_frame == 5 && crate::id_tables::front_draws_in_neck_layer_row5(front)
}

/// `DrawPlayer_32_FrontAcc_FrontPart` / `_BackPart`'s Shimmer Cloak glitter
/// (`PlayerDrawLayers.cs:3926-3948`, `:3970-3992`): `front == 12` loops
/// `rectangle.Width / 2` (= 10) times drawing 2-px `GlowMask[331]` strips
/// over the half at `base_pos + (num2 + i * num4, 0)`, source
/// `Rectangle(rectangle.X + 2i, bodyFrame.Y, 2, 56)`, tinted
/// `GetImmuneAlpha(GetShimmerGlitterColor(true, i/16f, 0), shadow) *
/// colorArmorBody.A / 255`. The port's whole-set `apply_shadow` supplies the
/// `colorArmorBody.A / 255` factor, so the colour set here carries the
/// `GetImmuneAlpha` `(1 - shadow)` factor once (RGB, alpha stays 0).
fn front_acc_shimmer_strips(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    right_half: bool,
    base_pos: [f32; 2],
) -> Vec<LayerSprite> {
    if s.front_acc != 12 {
        return Vec::new();
    }
    let Some(glow) = player_glow_tex(a, 331) else {
        return Vec::new();
    };
    let flip = s.facing < 0.0;
    // `rectangle.Width / 2` for the 20-px half; `num2`/`num4` reverse the
    // destination order when the playerEffect flips horizontally.
    let (num2, num4) = if flip { (18.0f32, -2.0f32) } else { (0.0f32, 2.0f32) };
    let keep = 1.0 - s.shadow.clamp(0.0, 1.0);
    // `Main.timeForVisualEffects` = `(anim_time * 60) % 216000` (the
    // `global_time = anim_time % 3600` fold is equivalent here).
    let tve = (s.global_time as f64 * 60.0) % 216000.0;
    let half_x = if right_half { 20.0 } else { 0.0 };
    let y = s.body_frame as f32 * 56.0;
    let mut out = Vec::with_capacity(10);
    for i in 0..10usize {
        // `GetShimmerGlitterColor(top: true, (float)i / 16f, 0f)`.
        let x = i as f32 / 16.0;
        let combined = (x as f64 + tve / 30.0) / 6.0;
        let hue = (combined as f32) % 1.0;
        let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
        // `new Color(ToVector4() * 0.5f)` — the truncating 0.5 byte scale,
        // alpha 0; then the `GetImmuneAlpha` `(1 - shadow)` byte truncation.
        let g = |ch: u8| ((ch as f32 * 0.5) as u8 as f32 * keep) / 255.0;
        let raw_uv = sheet_px_uv(&glow, half_x + 2.0 * i as f32, y, 2.0, 56.0);
        out.push(LayerSprite {
            part: if right_half {
                PlayerPart::FrontAcc
            } else {
                PlayerPart::FrontAccFront
            },
            pos: [base_pos[0] + num2 + i as f32 * num4, base_pos[1]],
            size: [2.0, 56.0],
            uv: flip_uv_v(flip_uv(raw_uv, flip), s.grav_dir == -1.0),
            color: [g(c[0]), g(c[1]), g(c[2]), 0.0],
            rotation: s.body_rotation,
            dye: 0,
        });
    }
    out
}

/// `DrawPlayer_10_BackAcc`'s Shimmer Cloak glitter (`PlayerDrawLayers.cs:630-651`):
/// `back == 36` loops `bodyFrame.Width / 2` (= 20) times drawing 2-px
/// `GlowMask[332]` strips over the base `AccBack[36]` sprite at
/// `vec + (num2 + i * num4, 0)`, source `Rectangle(2i, bodyFrame.Y, 2, 56)`,
/// tinted `GetImmuneAlpha(GetShimmerGlitterColor(true, i/16f, 0), shadow) *
/// colorArmorBody.A / 255`. The port's whole-set `apply_shadow` supplies the
/// `colorArmorBody.A / 255` factor, so the colour carries the `GetImmuneAlpha`
/// `(1 - shadow)` byte truncation once (RGB, alpha stays 0) — the same form as
/// [`front_acc_shimmer_strips`].
fn back_acc_shimmer_strips(
    s: &PlayerCompositeState,
    a: &PlayerAssets,
    base_pos: [f32; 2],
) -> Vec<LayerSprite> {
    let Some(glow) = player_glow_tex(a, 332) else {
        return Vec::new();
    };
    let flip = s.facing < 0.0;
    // `bodyFrame.Width / 2` for the 40-px sheet; `num2`/`num4` reverse the
    // destination order when the playerEffect flips horizontally.
    let (num2, num4) = if flip { (38.0f32, -2.0f32) } else { (0.0f32, 2.0f32) };
    let keep = 1.0 - s.shadow.clamp(0.0, 1.0);
    let tve = (s.global_time as f64 * 60.0) % 216000.0;
    let y = s.body_frame as f32 * 56.0;
    let mut out = Vec::with_capacity(20);
    for i in 0..20usize {
        // `GetShimmerGlitterColor(top: true, (float)i / 16f, 0f)`.
        let x = i as f32 / 16.0;
        let combined = (x as f64 + tve / 30.0) / 6.0;
        let hue = (combined as f32) % 1.0;
        let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
        // `new Color(ToVector4() * 0.5f)` — the truncating 0.5 byte scale,
        // alpha 0; then the `GetImmuneAlpha` `(1 - shadow)` byte truncation.
        let g = |ch: u8| ((ch as f32 * 0.5) as u8 as f32 * keep) / 255.0;
        let raw_uv = sheet_px_uv(&glow, 2.0 * i as f32, y, 2.0, 56.0);
        out.push(LayerSprite {
            part: PlayerPart::BackAcc,
            pos: [base_pos[0] + num2 + i as f32 * num4, base_pos[1]],
            size: [2.0, 56.0],
            // A07-0218 / `PlayerDrawLayers.cs:648`: the strip DrawData carries
            // `drawinfo.playerEffect`, which flips vertically under gravDir -1
            // (`PlayerDrawSet.cs:1722`) — same as `front_acc_shimmer_strips`.
            uv: flip_uv_v(flip_uv(raw_uv, flip), s.grav_dir == -1.0),
            color: [g(c[0]), g(c[1]), g(c[2]), 0.0],
            rotation: s.body_rotation,
            dye: 0,
        });
    }
    out
}

/// `DrawPlayer_21_Head_TheFace_Eyelid` (`:2642-2672`): the
/// `Players[skinVar, 15]` 3-frame blink strip under the head's face.
fn eyelid_layer(s: &PlayerCompositeState, a: &PlayerAssets) -> Option<LayerSprite> {
    // The non-mount arm sits inside `else if (!invis && !flag)`
    // (`PlayerDrawLayers.cs:2615-2625`); the mount branch (`:2579-2590`) has
    // no `invis` guard and draws the lid unconditionally (`:2581-2583`).
    if s.invis && !mount_handles_head(s) {
        return None;
    }
    let tex = a.eyelid?;
    // `:2650-2651`: `vector.Y -= 2f; vector *= -((FlipVertically) ? -1 : 1)`
    // — the headgear shift follows `gravDir` (`playerEffect` has
    // FlipVertically exactly when gravDir == -1).
    let grav_flip = s.grav_dir == -1.0;
    let off = (headgear_offset(s.body_frame) - 2.0) * if grav_flip { -1.0 } else { 1.0 };
    let mut pos = part_pos(s, seat_drop(s), HEAD_PIVOT, s.head_rotation);
    pos[1] += off;
    // `:2648`/`:2666`: `pos = ApplyHeadOffsetFromMount()` rides the eyelid.
    let mount_pos = mount_head_offset(s);
    pos[0] += mount_pos[0];
    pos[1] += mount_pos[1];
    let flip = s.facing < 0.0;
    // `:2584-2588`: on the Velociraptor (mount 54, where
    // `mountHandlesHeadDraw` AND `mountDrawsEyelid` are set) the lid re-lights
    // at `MountedCenter` with the mount skin tone. Mount 54's `PlayerOffset`
    // and `heightBoost` are both 0 (`mount.rs` VELOCIRAPTOR), so its
    // `MountedCenter` is `Position + Size*0.5` — exactly `s.light`. The dye
    // arm in `apply_dye` selects `cMount` for the same mount.
    let raptor = mount_handles_head(s);
    let mut color = if raptor {
        tint(s.light, [158.0 / 255.0, 92.0 / 255.0, 67.0 / 255.0])
    } else {
        body_tint(s, s.light_head, s.skin_color)
    };
    let mut frame = s.eye_frame;
    // `:2589-2593`: the head-288 mask is painted black on frame 2.
    if raptor && s.head_armor == 288 {
        color = [0.0, 0.0, 0.0, 1.0];
        frame = 2;
    }
    Some(LayerSprite {
        part: PlayerPart::Eyelid,
        pos,
        // `:2665-2666`: `val.Frame(1, 3, 0, frameY)` — one 40x56 frame of
        // the 40x168 `Players[skinVar, 15]` strip. C0452: body_layers' final
        // `grav_flip` pass owns the vertical flip (`playerEffect`).
        size: [40.0, 56.0],
        uv: flip_uv(strip_uv(&tex, frame, 3), flip),
        color,
        rotation: s.head_rotation,
        dye: 0,
    })
}

/// The F-1 `GetImmuneAlpha` alphaReduction: `1.0` makes every layer fully
/// transparent (the `invis && itemAnimation == 0` draw gate).
fn apply_shadow(layers: &mut [LayerSprite], shadow: f32) {
    if shadow <= 0.0 {
        return;
    }
    // `GetImmuneAlphaPure` -> `Color.Multiply(newColor, num)` scales ALL four
    // channels; at `shadow == 1` the layer is fully transparent.
    let keep = 1.0 - shadow.clamp(0.0, 1.0);
    for l in layers {
        l.color[0] *= keep;
        l.color[1] *= keep;
        l.color[2] *= keep;
        l.color[3] *= keep;
    }
}

/// `PlayerDrawSet.cs:1489-1517`: `if (drawPlayer.socialGhost)` — the ten
/// body colours (`colorEyeWhites`/`colorEyes`/`colorHair`/`colorHead`/
/// `colorBodySkin`/`colorShirt`/`colorUnderShirt`/`colorPants`/`colorShoes`/
/// `colorLegs`) become `Color.Transparent` and the armor-head/body/legs alpha
/// clamps to `Main.gFade` (the `Wings == 11` arm at `:2144-2150` already
/// reads the same `main_g_fade` clock). Runs after the `apply_shadow` multiply
/// like the C# `SetColors` block (`self.color = [0,0,0,0]` holds the
/// premultiplied-zero rule).
fn apply_social_ghost(layers: &mut [LayerSprite], s: &PlayerCompositeState) {
    if !s.social_ghost {
        return;
    }
    let gf = crate::item::main_g_fade(s.global_time) as f32 / 255.0;
    for l in layers {
        match l.part {
            // `PlayerDrawSet.cs:1493`: `colorHair = Color.Transparent`; the
            // hair-coloured beard rows read `colorHair`.
            PlayerPart::Beard if crate::id_tables::beard_uses_hair_color(s.beard) => {
                l.color = [0.0, 0.0, 0.0, 0.0];
            }
            // `colorEyeWhites`/`colorEyes`/`colorHair`/`colorHead`/
            // `colorBodySkin`/`colorShirt`/`colorUnderShirt`/`colorPants`/
            // `colorShoes`/`colorLegs` -> Transparent.
            PlayerPart::Head
            | PlayerPart::EyeWhites
            | PlayerPart::Eyes
            | PlayerPart::Hair
            | PlayerPart::BackHair
            | PlayerPart::TorsoSkin
            | PlayerPart::LegsSkin
            | PlayerPart::BackArmSkin
            | PlayerPart::BackUnder
            | PlayerPart::BackUnderArm
            | PlayerPart::BackSleeve
            | PlayerPart::Pants
            | PlayerPart::Shoes
            | PlayerPart::Shirt
            | PlayerPart::TorsoUnderShirt
            | PlayerPart::FrontArmSkin
            | PlayerPart::FrontArmUnder
            | PlayerPart::FrontSleeve
            | PlayerPart::FrontShirt
            | PlayerPart::FrontShoulderSkin
            | PlayerPart::FrontShoulderUnder
            | PlayerPart::FrontShoulderSleeve
            | PlayerPart::FrontShoulderShirt
            | PlayerPart::SkinLongCoat
            | PlayerPart::Eyelid
            | PlayerPart::HelmetOverlay
            | PlayerPart::HelmetOverlayNoDye => l.color = [0.0, 0.0, 0.0, 0.0],
            // `colorArmorHead`/`colorArmorBody`/`colorArmorLegs` (plus the
            // accessory/wardrobe layers tinted `colorArmorBody`) -> alpha
            // clamped to `Main.gFade`.
            PlayerPart::Helmet
            | PlayerPart::HelmetGlow
            | PlayerPart::BackHead
            | PlayerPart::ChippysHeadband
            | PlayerPart::Pulley
            | PlayerPart::FaceAcc
            | PlayerPart::FaceHead
            | PlayerPart::FaceMask
            | PlayerPart::FaceFlower
            | PlayerPart::UnicornHorn
            | PlayerPart::AngelHalo
            | PlayerPart::ArmorTorso
            | PlayerPart::BackShoulderArmor
            | PlayerPart::BackArmArmor
            | PlayerPart::FrontArmArmor
            | PlayerPart::FrontShoulderArmor
            | PlayerPart::ArmorBackCoat
            | PlayerPart::ArmorLongCoat
            | PlayerPart::FrontArmCoat
            | PlayerPart::FrontShoulderCoat
            | PlayerPart::BackShoulderCoat
            | PlayerPart::BackArmCoat
            | PlayerPart::TorsoCoat
            | PlayerPart::Wings
            | PlayerPart::BackAcc
            | PlayerPart::Backpack
            | PlayerPart::BackpackSpecial
            | PlayerPart::JimsCloak
            | PlayerPart::Tail
            | PlayerPart::WaistAcc
            | PlayerPart::HandOffAcc
            | PlayerPart::HandOnAcc
            | PlayerPart::Balloon
            | PlayerPart::BalloonFront
            | PlayerPart::FrontAcc
            | PlayerPart::FrontAccFront
            | PlayerPart::AccShoes
            | PlayerPart::NeckAcc
            | PlayerPart::Body71Extra
            | PlayerPart::Body71LegsExtra
            | PlayerPart::Shield
            | PlayerPart::Beard => {
                if l.color[3] > gf {
                    l.color[3] = gf;
                }
            }
            _ => {}
        }
    }
}

/// The F-1 gate: `Player.ShouldNotDraw` (`Player.cs:3989-4003`) — an invisible
/// player that is not using an item draws nothing (the port expresses it as
/// `shadow = 1` on every layer, visually transparent).
pub(crate) fn draw_shadow_for(invis: bool, item_animation: f32) -> f32 {
    if invis && item_animation == 0.0 {
        1.0
    } else {
        0.0
    }
}

/// The F-2 fix — `PlayerDrawSet.cs:441-453`: the `GetColorClamped` samples
/// take `Position.Y + Size.Y * (0.25/0.5/0.75)`, NOT the sprite-box top
/// (`Position.Y - 10`) and NOT the whole `heightBoost` (it is inside
/// `Size.Y = 42 + boost`, so the sample moves by `boost/2`). Returns the
/// `head`/`body`/`legs` tile Y indices.
pub(crate) fn player_light_tiles(
    position_y: f32,
    player_height: f32,
    tile_px: f32,
) -> (i32, i32, i32) {
    let f = |frac: f32| ((position_y + player_height * frac) / tile_px) as i32;
    (f(0.25), f(0.5), f(0.75))
}

/// `DrawPlayer_MakeIntoFirstFractalAfterImage` (`PlayerDrawLayers.cs:4282-4301`):
/// the whole-set alpha post-pass. `Color * float` truncates each channel to a
/// byte before the `A = (byte)(A * 0.8f)` step (`:4298-4299`), so the port
/// quantizes through bytes instead of staying in normalized floats.
fn apply_first_fractal(layers: &mut [LayerSprite], s: &PlayerCompositeState) {
    if !s.first_fractal_after_image {
        return;
    }
    let op = s.first_fractal_after_image_opacity;
    let q = |c: f32| (c * 255.0).clamp(0.0, 255.0) as u8;
    for l in layers {
        let r = (q(l.color[0]) as f32 * op) as u8;
        let g = (q(l.color[1]) as f32 * op) as u8;
        let b = (q(l.color[2]) as f32 * op) as u8;
        let a = (q(l.color[3]) as f32 * op) as u8;
        let a = (a as f32 * 0.8) as u8;
        l.color = [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ];
    }
}


pub(crate) fn assemble_layers(s: &PlayerCompositeState, a: &PlayerAssets) -> Vec<LayerSprite> {
    // `LegacyPlayerRenderer.cs:300-316` + `Player.cs:25903-25912`: while
    // using an item (`itemAnimation != 0`) an invisible player's `aggro` stays
    // `-250 > -750`, so the renderer clears `invis` for the WHOLE layer pass —
    // skin, armour, hair and legs draw normally, not just the held item.
    if s.invis && s.swing > 0.0 {
        let mut visible = *s;
        visible.invis = false;
        return assemble_layers(&visible, a);
    }
    let mut body = body_layers(s, a);
    let arms = front_arm_layers(s, a);
    let mut item = held_item_layers_with(s, a);
    let shield = shield_layers(s, a);
    // `DrawPlayer_02_MountBehindPlayer` (`PlayerDrawLayers.cs:217-218`) draws
    // drawType 0 then 1 (back, back extra); `DrawPlayer_23_MountFront`
    // (`:2918-2932`) draws 2, the mount-54 head, then 3 unless type 54 —
    // type 54's drawType 3 rides `DrawPlayer_28_ArmOverItem` (`:3615-3620`).
    let mount_back = mount_strip(s, a, 0);
    // `Mount.cs:5998-6002`: the glow pass (`texture2D2`) is the DrawData
    // added immediately after its base strip.
    let mount_back_glow = mount_glow_strip(s, a, 0);
    let mount_back_extra = mount_strip(s, a, 1);
    let mount_back_extra_glow = mount_glow_strip(s, a, 1);
    let mount_front = mount_strip(s, a, 2);
    let mount_front_glow = mount_glow_strip(s, a, 2);
    let mount_front_extra = mount_strip(s, a, 3);
    let mount_front_extra_glow = mount_glow_strip(s, a, 3);
    // A07-0094 / `Mount.cs:5906-6138`: the per-type overlays each pass adds
    // around its base + glow pair (`(before_base, after_glow)`).
    let (mount_back_before, mount_back_after) = mount_extra_layers(s, a, 0);
    let (mount_back_extra_before, mount_back_extra_after) = mount_extra_layers(s, a, 1);
    let (mount_front_before, mount_front_after) = mount_extra_layers(s, a, 2);
    let (mount_front_extra_before, mount_front_extra_after) = mount_extra_layers(s, a, 3);
    let head_handled = mount_handles_head(s);
    // `PlayerDrawSet.cs:1806-1812` + `PlayerDrawLayers.cs:2919-2929`: mount
    // 54 owns the head, so the head/helmet block moves AFTER the mount front.
    let mut head_layers = Vec::new();
    if head_handled {
        let (head, rest): (Vec<_>, Vec<_>) = body.into_iter().partition(|l| {
            matches!(
                l.part,
                PlayerPart::Head
                    | PlayerPart::EyeWhites
                    | PlayerPart::Eyes
                    | PlayerPart::Hair
                    | PlayerPart::Helmet
                    | PlayerPart::HelmetGlow
                    | PlayerPart::HelmetOverlay
                    | PlayerPart::HelmetOverlayNoDye
                    | PlayerPart::FaceAcc
                    | PlayerPart::FaceFlower
                    | PlayerPart::FaceHead
                    | PlayerPart::FaceMask
                    | PlayerPart::Eyelid
                    | PlayerPart::UnicornHorn
                    | PlayerPart::AngelHalo
                    // A07-0100 / `PlayerDrawLayers.cs:3017-3020`: on mount 54
                    // (`mountHandlesHeadDraw`) `DrawPlayer_21_Head` runs after
                    // the mount front and it owns the beard (`:2428-2444`), so
                    // the beard layer moves with the head stack.
                    | PlayerPart::Beard
            )
        });
        body = rest;
        head_layers = head;
    }
    let mut out = Vec::with_capacity(body.len() + arms.len() + item.len() + shield.len() + 12);
    // `LegacyPlayerRenderer.cs:165-167`: `01_2_JimsCloak` runs inside the
    // TorsoPlus/Minus pair, before `02_MountBehindPlayer`.
    if let Some(cloak) = jims_cloak_layer(s, a) {
        out.push(cloak);
    }
    // `:217-218`: drawType 0 then 1, both behind everything.
    // `Mount.cs:5995-6003`: the second `Add(item)` sits OUTSIDE the
    // `texture2D2 != null` branch, so each pass adds two DrawData: the base
    // strip and the glow strip - or, with no glow texture, the base again.
    // A07-0094: the pass's `before` overlays precede the base strip and its
    // `after` overlays follow the glow (Coffin 38 drawType 0 has no base:
    // `Extra[151]` is the only `before` layer and the base is skipped).
    // A07-0219 / `PlayerDrawLayers.cs:221-226`: `DrawMeowcartTrail` and
    // `DrawTiedBalloons` run first, before `mount.Draw(0)`.
    out.extend(mount_behind_trail_layers(s, a));
    out.extend(mount_back_before);
    if let Some(back) = mount_back {
        out.push(back);
        out.push(mount_back_glow.unwrap_or(back));
        out.extend(mount_back_after);
    }
    out.extend(mount_back_extra_before);
    if let Some(back_extra) = mount_back_extra {
        out.push(back_extra);
        out.push(mount_back_extra_glow.unwrap_or(back_extra));
        out.extend(mount_back_extra_after);
    }
    // `LegacyPlayerRenderer.cs:169-176`: 03_Carpet/03_PortableStool then the
    // debuff-back family (04 electrified, 05 forbidden, 05_2 Safeman, 06
    // webbed), all behind the body and before the backpacks.
    if let Some(carpet) = carpet_layer(s, a) {
        out.push(carpet);
    }
    if let Some(stool) = portable_stool_layer(s, a) {
        out.push(stool);
    }
    out.extend(electrified_layers(s, a, false));
    out.extend(forbidden_ring_layers(s, a));
    out.extend(safeman_sun_layers(s, a));
    if let Some(webbed) = webbed_layer(s, a, true) {
        out.push(webbed);
    }
    let body_light = color_armor_body(s);
    // `LegacyPlayerRenderer.cs:178` backpacks, `:180` tails: both behind the
    // wings. The tail adds the female +2 x and the sitting −2 y
    // (`PlayerDrawLayers.cs:555-565`).
    // `PlayerDrawLayers.cs:466`: the backpack draws only unmounted or on the
    // mounts whose `MountID.Sets.DoesNotOverrideBackpackDraw` is set
    // (`MountID.cs:40` = 57..=60).
    let backpack_ok = match s.mount {
        None => true,
        Some(m) => matches!(m.id, 57 | 58 | 59 | 60),
    };
    out.extend(backpack_layers(s, a, body_light, backpack_ok));
    if let Some(mut tail) = body_acc_layer(
        s,
        s.tail,
        crate::id_tables::ARMOR_BACK_COUNT,
        PlayerPart::Tail,
        a.acc_back.get(s.tail.max(0) as usize).copied().flatten(),
        seat_drop(s),
        s.body_frame,
        body_light,
    ) {
        // `PlayerDrawLayers.cs:577-580`: `if (!drawPlayer.Male)` =
        // `if s.female` (s.female is `!player.male()`).
        if s.female {
            tail.pos[0] += 2.0 * if s.facing < 0.0 { -1.0 } else { 1.0 };
        }
        if s.sitting {
            tail.pos[1] -= 2.0;
        }
        if !s.mount.is_some() {
            out.push(tail);
        }
    }
    // `LegacyPlayerRenderer.cs:182` wings, `:184` back hair: both behind the
    // body, wings first.
    out.extend(wing_layers(s, a));
    if let Some(bh) = back_hair_layer(s, a) {
        out.push(bh);
    }
    // `:185` 10_BackAcc (inside the TorsoPlus/Minus pair).
    if let Some(back) = body_acc_layer(
        s,
        s.back,
        crate::id_tables::ARMOR_BACK_COUNT,
        PlayerPart::BackAcc,
        a.acc_back.get(s.back.max(0) as usize).copied().flatten(),
        seat_drop(s),
        s.body_frame,
        body_light,
    ) {
        // `PlayerDrawLayers.cs:630-651`: ShimmerCloak (back 36) adds its
        // shimmer-glitter `GlowMask[332]` strips after the base sprite.
        let strips = if s.back == 36 {
            back_acc_shimmer_strips(s, a, back.pos)
        } else {
            Vec::new()
        };
        out.push(back);
        out.extend(strips);
    }
    // `:188` 11_Balloons (outside the torso pair). `01_3_BackHead` draws the
    // back-head helmet and then the face-23 Chippy's Headband
    // (`PlayerDrawLayers.cs:319-337`, A07-0099) before the balloons.
    if let Some(bh) = back_head_layer(s, a) {
        out.push(bh);
    }
    if let Some(hb) = chippys_headband_layer(s, a) {
        out.push(hb);
    }
    if let Some(balloon) = balloon_layer(s, a) {
        out.push(balloon);
    }
    // `PlayerDrawSet.cs:1819-1908`: the wolf/velociraptor/rat/bat/pixie
    // weapon-slot overrides (plus the 4952/golf defaults).
    let order = weapon_draw_order_for(s);
    if order == WeaponDrawOrder::BehindBackArm {
        out.extend(item.iter().copied());
    }
    // `:193` 13_ArmorBackCoat: the carried coat's back strip, behind 12_Skin.
    out.extend(long_coat_layers(s, a, true));
    out.extend(body);
    // `:223` 32_FrontAcc_FrontPart when the front accessory draws in the
    // neck-acc layer (front 13 always, front 6 on body row 5), for every
    // mount that does NOT handle the head draw.
    if !head_handled && front_acc_in_neck_layer(s) {
        if let Some(front) = front_acc_front_half(s, a) {
            let strips = front_acc_shimmer_strips(s, a, false, front.pos);
            out.push(front);
            out.extend(strips);
        }
    }
    // `DrawPlayer_23_MountFront` (`LegacyPlayerRenderer.cs:227`) sits BEFORE
    // `25_Shield` (:231), the held item (:237) and the front-arm composite
    // (:239) — the arm/weapon overlay the mount, not the reverse.
    if let Some(front) = mount_front {
        out.extend(mount_front_before);
        out.push(front);
        out.push(mount_front_glow.unwrap_or(front));
        out.extend(mount_front_after);
    } else {
        out.extend(mount_front_before);
    }
    let mount_is_54 = s.mount.map_or(false, |m| m.id == 54);
    if !mount_is_54 {
        out.extend(mount_front_extra_before.iter().copied());
        if let Some(extra) = mount_front_extra {
            out.push(extra);
            out.push(mount_front_extra_glow.unwrap_or(extra));
            out.extend(mount_front_extra_after.iter().copied());
        }
    }
    if head_handled {
        out.extend(head_layers);
        // `PlayerDrawLayers.cs:3021-3026`: inside `23_MountFront` (mount 54,
        // `mountHandlesHeadDraw`) the neck-layer `32_FrontAcc_FrontPart` is
        // drawn AFTER `21_Head` and `22_FaceAcc`, in the TorsoMinus/Plus
        // pair (so no torsoOffset).
        if front_acc_in_neck_layer(s) {
            if let Some(front) = front_acc_front_half(s, a) {
                let strips = front_acc_shimmer_strips(s, a, false, front.pos);
                out.push(front);
                out.extend(strips);
            }
        }
    }
    // `:228` 24_Pulley, then `:229` `DrawPlayer_JimsDroneRadio`, then `:230`
    // 32_FrontAcc_BackPart (the right half).
    if let Some(pulley) = pulley_layer(s, a) {
        out.push(pulley);
    }
    if let Some(radio) = drone_radio_layer(s, a) {
        out.push(radio);
    }
    if let Some(front) = front_acc_back_half(s, a) {
        let strips = front_acc_shimmer_strips(s, a, true, front.pos);
        out.push(front);
        out.extend(strips);
    }
    // `DrawPlayer_25_Shield` (`:231`) is drawn on every order; the port used
    // to lose it for the two non-default orders (F6-13 latent).
    out.extend(shield.iter().copied());
    // `:3124-3126`: `mount.Cart` reverses the last two entries of the global
    // draw cache — here, after the shield sprites joined the composite list.
    // The C# swap sits after `25_Shield`'s `shield <= 0` early return, so an
    // empty shield slot leaves the cache untouched.
    if s.cart_mounted && s.shield > 0 && s.shield < 13 && out.len() >= 2 {
        let n = out.len();
        out.swap(n - 2, n - 1);
    }
    // `:232-234` extra_MountPlus / 26_SolarShield / extra_MountMinus.
    if let Some(solar) = solar_shield_layer(s, a) {
        out.push(solar);
    }
    if order == WeaponDrawOrder::BehindFrontArm {
        // `DrawPlayer_extra_TorsoPlus` (`PlayerDrawLayers.cs:18-28`) wraps the
        // 27_HeldItem call at `LegacyPlayerRenderer.cs:237` (the span
        // `:205-246`), so only this slot carries the seated torsoOffset.
        let drop = seat_drop(s);
        if drop != 0.0 {
            for sp in item.iter_mut() {
                sp.pos[1] += drop;
            }
        }
        out.extend(item.iter().copied());
    }
    out.extend(arms);
    // `DrawPlayer_28_ArmOverItem` (`PlayerDrawLayers.cs:3615-3620`, call site
    // `LegacyPlayerRenderer.cs:239`): on mount 54 the mount's drawType 3 is
    // the function's FIRST statement — BEFORE `29_OnhandAcc` (`:240`),
    // `30_BladedGlove` (`:241`) and `32_FrontAcc_FrontPart` (`:244`), and
    // before a `27_HeldItem` in the `OverFrontArm` slot (`:249`). The Bladed
    // Glove's second claw copy (HeldItem part, not blanked on mount 54) must
    // draw OVER the `Extra_272` strip.
    if mount_is_54 {
        out.extend(mount_front_extra_before.iter().copied());
        if let Some(extra) = mount_front_extra {
            out.push(extra);
            out.push(mount_front_extra_glow.unwrap_or(extra));
            out.extend(mount_front_extra_after.iter().copied());
        }
    }
    // `LegacyPlayerRenderer.cs:240` 29_OnhandAcc (inside the torso pair) —
    // only when the composite front-hand sheet is not in use
    // (`!usesCompositeFrontHandAcc`, `PlayerDrawLayers.cs:3740`).
    if !uses_composite_front_hand_acc(s.hand_on, s.body_frame) {
        if let Some(onhand) = body_acc_layer(
            s,
            s.hand_on,
            crate::id_tables::ARMOR_HANDON_COUNT,
            PlayerPart::HandOnAcc,
            a.acc_hand_on.get(s.hand_on.max(0) as usize).copied().flatten(),
            seat_drop(s),
            s.body_frame,
            body_light,
        ) {
            out.push(onhand);
        }
    }
    // `:241-243` 30_BladedGlove: the claw item's second, hand-aligned copy
    // (a no-op for every non-claw held item), then `:244`
    // 32_FrontAcc_FrontPart when it does NOT ride the neck-acc layer.
    if let Some(claw) = bladed_glove_layer(s) {
        out.push(claw);
    }
    if !front_acc_in_neck_layer(s) {
        if let Some(mut front) = front_acc_front_half(s, a) {
            // `:224`/`:244`: this call sits inside the `TorsoPlus` span; only
            // the neck-layer call at `:223` is wrapped in Minus/Plus.
            front.pos[1] += seat_drop(s);
            let strips = front_acc_shimmer_strips(s, a, false, front.pos);
            out.push(front);
            out.extend(strips);
        }
    }
    if order == WeaponDrawOrder::OverFrontArm {
        out.extend(item.iter().copied());
    }
    // `:251-256` 31_ProjectileOverArm (a draw-index marker only), then the
    // 33-36 debuff/barrier tail: frozen/webbed wrap, electrified front, ice
    // barrier and the CTG gem ring.
    if let Some(frozen) = frozen_layer(s, a) {
        out.push(frozen);
    }
    if let Some(webbed) = webbed_layer(s, a, false) {
        out.push(webbed);
    }
    out.extend(electrified_layers(s, a, true));
    if let Some(ice) = ice_barrier_layer(s, a) {
        out.push(ice);
    }
    out.extend(ctg_layers(s, a));
    // W4-f50 deviation 3 — `DrawPlayer_37_BeetleBuff` rides after the mount
    // front (the layer list's tail, `PlayerDrawLayers.cs` order).
    out.extend(beetle_orb_layers(s, a));
    // `:257` 38_EyebrellaCloud (the fractal post-pass follows after assembly).
    out.extend(eyebrella_layers(s, a));
    // `PlayerDrawSet.cs:1684-1693`: the ride adjustments do NOT delete layers —
    // they overwrite the body/armour tints with `Color.Transparent`, so the
    // hard-coded-colour overlays (CTG, solar shield, electrified, forbidden
    // ring, Safeman sun, Eyebrella, ice barrier) keep drawing. `Color.Transparent`
    // is `(0,0,0,0)` — rgb too, not just alpha: the renderer blends premultiplied
    // (`One, OneMinusSrcAlpha`) and the fragment carries `tint.rgb` irrespective
    // of alpha (`sprite.wgsl:345-368`), so an alpha-0/nonzero-rgb quad would ADD
    // the body. Mount 54 keeps only the `CanDrawOnVelociraptorMount`
    // helmet/face set and the eyelid; the rest become fully transparent.
    let hide = mount_hide_mode(s);
    if hide != 0 {
        for l in out.iter_mut() {
            let keep = match l.part {
                PlayerPart::Mount | PlayerPart::HeldItem | PlayerPart::HeldProj => true,
                PlayerPart::Ctg
                | PlayerPart::SolarShield
                | PlayerPart::ElectrifiedFront
                | PlayerPart::ElectrifiedBack
                | PlayerPart::ForbiddenRing
                | PlayerPart::SafemanSun
                | PlayerPart::Eyebrella
                | PlayerPart::IceBarrier => true,
                // A07-0220 / `PlayerDrawLayers.cs:2871-2884`: the Angel Halo
                // tint is hard-coded `GetImmuneAlphaPure((200,200,200,150),
                // shadow) * stealth`, not a blanked `color*` cache, so the
                // `hideEntirePlayer` mounts (52/55/56/61) still draw it.
                PlayerPart::AngelHalo => true,
                _ if hide == 1 => false,
                // `DataStructures/PlayerDrawLayers.cs:2106-2111`: mount 54 keeps only the
                // `CanDrawOnVelociraptorMount` helmets.
                PlayerPart::Helmet
                | PlayerPart::HelmetGlow
                | PlayerPart::HelmetOverlay
                | PlayerPart::HelmetOverlayNoDye => {
                    s.head_armor > 0 && crate::id_tables::can_draw_head_on_velociraptor(s.head_armor)
                }
                // Each face part checks its own slot against
                // `CanDrawOnVelociraptorMount` (`PlayerDrawLayers.cs:2585` the
                // head-layer under-hair face, `:2809` face, `:2825` faceMask,
                // `:2845` faceFlower in `22_FaceAcc`). A `FaceHead` never
                // draws on mount 54 (`:2592` is the else-if the mount branch
                // skips).
                PlayerPart::FaceAcc => {
                    s.face > 0 && crate::id_tables::can_draw_face_on_velociraptor(s.face)
                }
                PlayerPart::FaceFlower => {
                    s.face_flower > 0
                        && crate::id_tables::can_draw_face_on_velociraptor(s.face_flower)
                }
                PlayerPart::FaceMask => {
                    s.face_mask > 0
                        && crate::id_tables::can_draw_face_on_velociraptor(s.face_mask)
                }
                PlayerPart::FaceHead => false,
                // `DrawPlayer_01_3_BackHead` (`:319-332`) and
                // `DrawPlayer_24_Pulley` (`:3034-3055`) both draw with
                // `colorArmorHead`, which
                // `hideEntirePlayerExceptHelmetsAndFaceAccessories`
                // (`PlayerDrawSet.cs:1689-1693`) never blanks — both stay
                // visible on mount 54. The Chippy's Headband also tints
                // `colorArmorHead` (`:2770`), so it stays visible there too.
                PlayerPart::BackHead | PlayerPart::Pulley | PlayerPart::ChippysHeadband => true,
                // `DrawPlayer_22_FaceAcc`'s Unicorn Horn uses `colorArmorHead`
                // (never blanked by the mount-54 hide, blanked by
                // `hideEntirePlayer`), no mount gate
                // (`PlayerDrawLayers.cs:2860-2870`); the Angel Halo stays in
                // both modes (kept above).
                PlayerPart::UnicornHorn => true,
                // A07-0220 / `PlayerDrawLayers.cs:2143-2167`: on mount 54
                // `hideHair` only gates `01_BackHair`; `colorHair` is not
                // blanked by `hideEntirePlayerExceptHelmetsAndFaceAccessories`
                // (`PlayerDrawSet.cs:1689-1693`), so `21_Head`'s fullHair /
                // hatHair front hair (and the bare-head hair arm) still draw.
                // C0452: `hideEntirePlayerExceptHelmetsAndFaceAccessories`
                // sets `hideHair` (`:1689-1691`, `:1785-1789`), zeroing
                // `hairFrontFrame.Height`, so no Hair layer is pushed on 54 at
                // all — the keep entry stays as a harmless belt-and-braces.
                PlayerPart::Hair => true,
                // `PlayerDrawLayers.cs:2428-2432`: mount 54 forces the beard
                // gate (`flag7 = true`) and the beard block is not gated by
                // the head `flag4`.
                PlayerPart::Beard => true,
                // `PlayerDrawSet.cs:1811` `mountDrawsEyelid` keeps the eyelid.
                PlayerPart::Eyelid => true,
                _ => false,
            };
            if !keep {
                l.color = [0.0, 0.0, 0.0, 0.0];
            }
        }
    }
    apply_dye(&mut out, s);
    apply_shadow(&mut out, s.shadow);
    apply_social_ghost(&mut out, s);
    // `PlayerDrawLayers.cs:2659-2663`: the Velociraptor head-288 mask assigns
    // `Color.Black` AFTER `GetImmuneAlpha(..., shadow)`, so the shadow pass
    // never fades it — restore the opaque colour after the whole-set fold.
    if mount_handles_head(s) && s.head_armor == 288 {
        for l in out.iter_mut() {
            if l.part == PlayerPart::Eyelid {
                l.color = [0.0, 0.0, 0.0, 1.0];
            }
        }
    }
    apply_first_fractal(&mut out, s);
    out
}

/// The idle, fully unequipped `PlayerCompositeState` the character-card
/// preview builds from before applying the saved look (`UICharacter.cs:97-120`
/// with `ResetEffects`/`ResetVisibleAccessories`): the defaults of the test
/// `state()` fixture, the same clear fields `Player.ResetEffects` leaves.
pub(crate) fn preview_base_state() -> PlayerCompositeState {
    const HAIR: [f32; 3] = [215.0 / 255.0, 90.0 / 255.0, 55.0 / 255.0];
    const SKIN: [f32; 3] = [255.0 / 255.0, 125.0 / 255.0, 90.0 / 255.0];
    const SHIRT: [f32; 3] = [175.0 / 255.0, 165.0 / 255.0, 140.0 / 255.0];
    const UNDER_SHIRT: [f32; 3] = [160.0 / 255.0, 180.0 / 255.0, 215.0 / 255.0];
    const PANTS: [f32; 3] = [255.0 / 255.0, 230.0 / 255.0, 175.0 / 255.0];
    const SHOES: [f32; 3] = [160.0 / 255.0, 105.0 / 255.0, 60.0 / 255.0];
    const EYES: [f32; 3] = [105.0 / 255.0, 90.0 / 255.0, 75.0 / 255.0];
    PlayerCompositeState {
        origin: [0.0, 0.0],
        gfx_off_y: 0.0,
        hold_style: 0,
        leg_frame: 0,
        body_frame: 0,
        facing: 1.0,
        grav_dir: 1.0,
        mouse_text_color: 255,
        swing: 0.0,
        use_style: 1,
        item_rotation: 0.0,
        swing_anim_ticks: 0.0,
        swing_max_ticks: 1.0,
        use_animation: 0,
        item_type: 0,
        item_uv: None,
        item_size: [0.0, 0.0],
        item_scale: 1.0,
        light: [1.0, 1.0, 1.0],
        light_bright: [1.0, 1.0, 1.0],
        light_head: [1.0, 1.0, 1.0],
        light_legs: [1.0, 1.0, 1.0],
        light_head_bright: [1.0, 1.0, 1.0],
        light_eyebrella: [1.0, 1.0, 1.0],
        female: false,
        owned_projectile_902: 0,
        head_rotation: 0.0,
        frozen: false,
        wet: false,
        held_no_wet: false,
        just_dropped_an_item: false,
        can_visually_hold: true,
        hair_dye: 0,
        skin_dye: 0,
        back: -1,
        backpack: -1,
        tail: -1,
        front_acc: -1,
        waist: -1,
        shoe_acc: -1,
        balloon: -1,
        balloon_front: -1,
        has_floating_tube: false,
        has_unicorn_horn: false,
        has_angel_halo: false,
        hand_on: -1,
        hand_off: -1,
        c_back: 0,
        c_backpack: 0,
        c_tail: 0,
        c_front: 0,
        c_waist: 0,
        c_shoe: 0,
        c_flame_waker: 0,
        c_balloon: 0,
        c_balloon_front: 0,
        c_floating_tube: 0,
        c_unicorn_horn: 0,
        c_angel_halo: 0,
        c_carpet: 0,
        c_portable_stool: 0,
        c_hand_on: 0,
        c_hand_off: 0,
        c_face: 0,
        c_face_head: 0,
        c_face_flower: 0,
        c_beard: 0,
        ess_scale: 1.0,
        disco: [1.0, 0.0, 0.0],
        stealth: 1.0,
        shroomite_stealth: false,
        set_vortex: false,
        local_misc_counter: 0,
        using_biome_torches: false,
        drawn_kind: 0,
        is_display_doll_or_inanimate: false,
        hand_position_override: None,
        selected_drawn_projectile: None,
        head_armor: -1,
        invis: false,
        body_armor: -1,
        leg_armor: -1,
        wears_robe: false,
        drawing_football: false,
        neck: -1,
        face: -1,
        face_head: -1,
        face_flower: -1,
        beard: -1,
        c_neck: 0,
        c_wings: 0,
        front_arm: CompositeArmState::DISABLED,
        back_arm: CompositeArmState::DISABLED,
        mount: None,
        petting_mount: false,
        mount_fishron_special_counter: 0.0,
        current_liquid_color: [0, 0, 0, 0],
        c_head: 0,
        c_body: 0,
        c_legs: 0,
        c_mount: 0,
        c_minecart: 0,
        sitting: false,
        seat_y_offset: 0,
        sleeping: false,
        full_rotation: 0.0,
        hair_color: HAIR,
        hair_style: 0,
        wings: 0,
        wing_frame: 0,
        wing_animated: false,
        dead: false,
        skin_color: SKIN,
        shirt_color: SHIRT,
        under_shirt_color: UNDER_SHIRT,
        pants_color: PANTS,
        shoe_color: SHOES,
        eye_color: EYES,
        beetle_orbs: 0,
        beetle_frame: 0,
        beetle_pos: [[0.0; 2]; 3],
        beetle_vel: [[0.0; 2]; 3],
        beetle_set: false,
        shield: -1,
        shield_raised: false,
        shield_parry_time_left: 0,
        global_time: 0.0,
        cart_mounted: false,
        happy_fun_torch_time: false,
        held_create_tile: -1,
        shadow: 0.0,
        misc_counter: 0,
        rabbit_order_frame: 0,
        baby_bird: false,
        hat_stacks_4955: 0,
        hat_stacks_205: 0,
        hat_stacks_5004: 0,
        velocity_y: 0.0,
        velocity_x: 0.0,
        advanced_shadow_pos: [[0.0; 2]; 31],
        advanced_shadow_count: 0,
        mounted_center: [0.0, 0.0],
        grappling: false,
        carpet_frame: -1,
        portable_stool: false,
        set_forbidden: false,
        forbidden_cooldown_locked: false,
        electrified: false,
        webbed: false,
        shimmering: false,
        ice_barrier: false,
        ice_barrier_frame: 0,
        eyebrella_cloud: false,
        pulley: false,
        pulley_dir: 0,
        pulley_frame: 0,
        solar_shields: 0,
        solar_shield_pos: [[0.0; 2]; 3],
        face_mask: -1,
        c_face_mask: 0,
        coat: -1,
        c_coat: 0,
        c_shield: 0,
        skin_variant: 0,
        owned_large_gems: 0,
        first_fractal_after_image: false,
        first_fractal_after_image_opacity: 1.0,
        eye_frame: 0,
        tv_screen: 3,
        body_rotation: 0.0,
        social_ghost: false,
        yoraiz0r_darkness: false,
        position: [10.0, 10.0],
        player_size: [20.0, 42.0],
        wind_for_visuals: 0.0,
        wind_in_place: false,
        mount_beams: [(-1, -1); 8],
        mount_pirate_frame: 0,
    }
}

/// The `Player.UpdateVisibleAccessories`/`UpdateDyes`/`PlayerFrame` slot fold
/// for the card preview (`Player.cs:36151-37330`) from the `.plr` arrays: the
/// functional `3..10` slots (skipping `hideVisibleAccessory`) then the vanity
/// `13..20` slots, each folding its dye cache (`UpdateItemDye`) and exposing
/// its visible slot; then the body-set gates and included capes. Mirrors
/// [`visible_accessory_slots`] without the live `Player` state the preview
/// does not have (no held item, no mount, nothing sitting/dead).
pub(crate) fn preview_accessory_slots(
    equipped: &[u16; 20],
    dye_kinds: &[u16; 10],
    hide_visible: &[bool; 10],
    female: bool,
) -> AccessorySlots {
    let mut out = AccessorySlots::default();
    // `PlayerFrame`'s effective trio (`Player.cs:36103-36105`): the social
    // override wins per part while its slot id is >= 0.
    // `ItemIsVisuallyIncompatible` (`:37175-37198`) reads the RAW effective
    // `body`/`legs` slots, i.e. before any `SetMatch` rewrite (A07-0102).
    let social_body = crate::registry::get(equipped[11]).map_or(-1, |d| d.body_slot);
    let body_kind = if social_body >= 0 { equipped[11] } else { equipped[1] };
    let body_slot = crate::registry::get(body_kind).map_or(-1, |d| d.body_slot);
    let social_legs = crate::registry::get(equipped[12]).map_or(-1, |d| d.leg_slot);
    let legs_kind = if social_legs >= 0 { equipped[12] } else { equipped[2] };
    let legs_slot = crate::registry::get(legs_kind).map_or(-1, |d| d.leg_slot);
    let mut apply = |kind: u16, c: u32, out: &mut AccessorySlots| {
        let Some(item) = crate::registry::get(kind) else {
            return;
        };
        // `UpdateItemDye` (`:9685-9826`) dye caches.
        if item.hand_on_slot > 0 {
            out.c_hand_on = c;
        }
        if item.hand_off_slot > 0 {
            out.c_hand_off = c;
        }
        if item.back_slot > 0 {
            if crate::id_tables::back_draw_in_backpack(item.back_slot) {
                out.c_backpack = c;
            } else if crate::id_tables::back_draw_in_tail(item.back_slot) {
                out.c_tail = c;
            } else {
                out.c_back = c;
            }
        }
        if item.front_slot > 0 {
            out.c_front = c;
        }
        if item.shoe_slot > 0 && (item.shoe_slot as i32) < crate::id_tables::ARMOR_SHOE_COUNT {
            if kind == 4874 {
                out.c_flame_waker = c;
                out.c_shoe = c;
            } else if kind == 4822 {
                out.c_flame_waker = c;
            } else {
                out.c_shoe = c;
            }
        }
        if item.waist_slot > 0 {
            out.c_waist = c;
        }
        if item.shield_slot > 0 {
            out.c_shield = c;
        }
        if item.face_slot > 0 {
            match crate::id_tables::face_slot_layer(item.face_slot as i32) {
                crate::id_tables::FaceSlotLayer::FaceHead => out.c_face_head = c,
                crate::id_tables::FaceSlotLayer::FaceMask => out.c_face_mask = c,
                crate::id_tables::FaceSlotLayer::Face => out.c_face = c,
                crate::id_tables::FaceSlotLayer::FaceFlower => out.c_face_flower = c,
            }
        }
        if item.beard_slot > 0 && (item.beard_slot as i32) < crate::id_tables::ARMOR_BEARD_COUNT {
            out.c_beard = c;
        }
        if kind == 5587 {
            out.c_coat = c;
        }
        if kind == 4404 {
            out.c_floating_tube = c;
        }
        if kind == 934 {
            out.c_carpet = c;
        }
        if matches!(kind, 4341 | 5126) {
            out.c_portable_stool = c;
        }
        if kind == 4563 {
            out.c_unicorn_horn = c;
        }
        if kind == 1987 {
            out.c_angel_halo = c;
        }
        if item.balloon_slot > 0
            && (item.balloon_slot as i32) < crate::id_tables::ARMOR_BALLOON_COUNT
        {
            if crate::id_tables::balloon_draws_in_front(item.balloon_slot) {
                out.c_balloon_front = c;
            } else {
                out.c_balloon = c;
            }
        }
        // `Player.cs:37117-37120` / `:37139`: `ItemIsVisuallyIncompatible`
        // gates the visible slots while the dye caches above still fold
        // (`UpdateDyes` ignores the gate, A07-0102). The two shield arms
        // (composite back arm / held food, `:37177-37184`) are unreachable on
        // the card preview: its player has no held item and `compositeBackArm`
        // stays disabled.
        if body_slot == 96
            && item.back_slot > 0
            && (item.back_slot as i32) < crate::id_tables::ARMOR_BACK_COUNT
            && crate::id_tables::back_draw_in_tail(item.back_slot)
        {
            return;
        }
        if legs_slot > 0
            && matches!(legs_slot, 106 | 143 | 217 | 222 | 226 | 228 | 138)
            && item.shoe_slot == 15
        {
            return;
        }
        if item.balloon_slot == 18 && matches!(body_slot, 93 | 83) {
            return;
        }
        // `UpdateVisibleAccessory` (`:37209-37340`) visible slot ids.
        if item.hand_on_slot > 0 {
            out.hand_on = item.hand_on_slot;
        }
        if item.hand_off_slot > 0 {
            out.hand_off = item.hand_off_slot;
        }
        if item.back_slot > 0 {
            if crate::id_tables::back_draw_in_backpack(item.back_slot) {
                out.backpack = item.back_slot;
            } else if crate::id_tables::back_draw_in_tail(item.back_slot) {
                out.tail = item.back_slot;
            } else {
                out.back = item.back_slot;
                out.front = -1;
            }
        }
        if item.front_slot > 0 {
            out.front = item.front_slot;
        }
        if item.shoe_slot > 0 {
            let mut shoe = item.shoe_slot;
            if female {
                let f = crate::id_tables::male_to_female_shoe(shoe);
                if f > 0 {
                    shoe = f;
                }
            }
            out.shoe = shoe;
        }
        if item.waist_slot > 0 {
            out.waist = item.waist_slot;
        }
        if item.face_slot > 0 {
            match crate::id_tables::face_slot_layer(item.face_slot as i32) {
                crate::id_tables::FaceSlotLayer::FaceHead => out.face_head = item.face_slot,
                crate::id_tables::FaceSlotLayer::FaceMask => out.face_mask = item.face_slot,
                crate::id_tables::FaceSlotLayer::Face => out.face = item.face_slot,
                crate::id_tables::FaceSlotLayer::FaceFlower => out.face_flower = item.face_slot,
            }
        }
        if item.beard_slot > 0 {
            out.beard = item.beard_slot;
        }
        if kind == 5587 {
            out.coat = 251;
        }
        if kind == 4404 {
            out.has_floating_tube = true;
        }
        // A07-0221 / `Player.cs:37317-37320`: a visible Leinfors Accessory
        // (3929) arms `leinforsHair` in the preview too.
        if kind == 3929 {
            out.leinfors_hair = true;
        }
        // `Player.cs:37313-37316` (A07-0101): a visible Yoraiz0r's Scowl
        // (3581) arms `yoraiz0rDarkness`; `draw_card_character` also ORs in
        // head 267 (`SetArmorEffectVisuals` `:37504-37507`).
        if kind == 3581 {
            out.yoraiz0r_darkness = true;
        }
        if kind == 4563 {
            out.has_unicorn_horn = true;
        }
        if kind == 1987 {
            out.has_angel_halo = true;
        }
        if item.shield_slot > 0 {
            out.shield = item.shield_slot;
        }
        if item.balloon_slot > 0 {
            if crate::id_tables::balloon_draws_in_front(item.balloon_slot) {
                out.balloon_front = item.balloon_slot;
            } else {
                out.balloon = item.balloon_slot;
            }
        }
    };
    let dye_of = |i: usize| crate::dye::shader_id_for(dye_kinds[i.min(9)]);
    for i in 3..10usize {
        if hide_visible[i] || equipped[i] == 0 {
            continue;
        }
        apply(equipped[i], dye_of(i), &mut out);
    }
    for j in 13..20usize {
        if equipped[j] != 0 {
            apply(equipped[j], dye_of(j - 10), &mut out);
        }
    }
    // `PlayerFrame`'s effective armor trio (`Player.cs:35765-35767`).
    let social_body = crate::registry::get(equipped[11]).map_or(-1, |d| d.body_slot);
    let body_kind = if social_body >= 0 { equipped[11] } else { equipped[1] };
    let body = crate::registry::get(body_kind).map_or(-1, |d| d.body_slot);
    if body == 93 {
        out.shield = 0;
        out.hand_off = 0;
    }
    if body == 83 {
        out.hand_on = 0;
        out.hand_off = 0;
    }
    if body > 0
        && out.waist > 0
        && matches!(body, 82 | 83)
        && crate::id_tables::waist_uses_torso_framing(out.waist)
    {
        out.waist = 0;
    }
    let c_body = dye_of(1);
    if body >= 0 {
        let back_cape = crate::id_tables::body_included_cape_back(body, female);
        if back_cape != -1 {
            if crate::id_tables::back_draw_in_backpack(back_cape) {
                out.backpack = back_cape;
                out.c_backpack = c_body;
            } else if crate::id_tables::back_draw_in_tail(back_cape) {
                out.tail = back_cape;
                out.c_tail = c_body;
            } else if out.back == -1 {
                out.back = back_cape;
                out.c_back = c_body;
            }
        }
        let front_cape = crate::id_tables::body_included_cape_front(body);
        if front_cape != -1 && out.front == -1 {
            out.front = front_cape;
            out.c_front = c_body;
        }
        if let Some((front_cape, back_cape)) =
            crate::id_tables::body_include_cape_front_and_back(body)
        {
            if out.back == -1 && out.front == -1 {
                out.front = front_cape;
                out.c_front = c_body;
                if crate::id_tables::back_draw_in_backpack(back_cape) {
                    out.backpack = back_cape;
                    out.c_backpack = c_body;
                } else if crate::id_tables::back_draw_in_tail(back_cape) {
                    out.tail = back_cape;
                    out.c_tail = c_body;
                } else {
                    out.back = back_cape;
                    out.c_back = c_body;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_the_frame_chain_can_emit_has_draw_tables() {
        // M2-DRAW-3 made the chain emit rows the old three-arm approximation
        // never produced (1, 2, 4, 6, 10, 11, 19 ...). Every consumer table is
        // keyed on the row, so walk all 20 `PlayerFrame` rows and pin the C#
        // values: the front-arm switch (`PlayerDrawSet.cs:1952-2023`), the
        // shoulder-over-arm clears at 1/2/5 (`:1961,1966,1976`), the torso
        // column-1 override at row 5 (`:1975`) and the headgear Y table
        // (`Main.cs:534-556`).
        for row in 0..=19u32 {
            let (col, line) = front_arm_cell(row);
            assert!(col >= 2 && col <= 6, "row {row} arm column {col}");
            assert!(line <= 1, "row {row} arm line {line}");
            let (bcol, bline) = back_arm_cell(row);
            assert_eq!((bcol, bline), (col, line + 2), "row {row} back arm");
            assert_eq!(
                shoulder_over_front_arm(row),
                !matches!(row, 1 | 2 | 5),
                "row {row} shoulder order"
            );
            assert_eq!(
                torso_cell(row),
                if row == 5 { (1, 0) } else { (0, 0) },
                "row {row} torso cell"
            );
            let expect_y = if matches!(row, 7..=9 | 14..=16) { 0.0 } else { 2.0 };
            assert_eq!(headgear_offset(row), expect_y, "row {row} headgear Y");
            assert_eq!(
                headgear_composite_shift(row),
                expect_y - 2.0,
                "row {row} composite shift"
            );
        }
    }

    #[test]
    fn s1_g_17_the_swing_thirds_keep_the_csharp_x_sign() {
        // `Player.cs:50742` (the swing end) and `:50773` (the middle third)
        // ADD `(frame.W*0.5 - num) * direction` to `position.X + width*0.5`;
        // only the swing start (`:50829`) SUBTRACTS it. The port used to
        // subtract in the middle third too — the item jumped to the other
        // side of the body mid-swing.
        let w = 40.0;
        // The raw tick counters (max 20): anim 4 = the END third (4 < 6.66),
        // 10 = the middle, 16 = the start (16 >= 13.32) — the same fractions
        // the old normalised compare used, now on the C#'s double thresholds.
        // `pos_x` is `base.position.X` (90): the module adds `width*0.5` =
        // 10 itself, so the old test's 100 base is preserved.
        let end = item_location(4, 20, 1.0, 90.0, 200.0, w, 16.0, 0);
        let middle = item_location(10, 20, 1.0, 90.0, 200.0, w, 16.0, 0);
        let start = item_location(16, 20, 1.0, 90.0, 200.0, w, 16.0, 0);
        // The end third: `num = 14` (W > 32) -> `100 + (20 - 14)`.
        assert!((end[0] - 106.0).abs() < 1e-6, "{:?}", end);
        // The middle third: `num = 18` -> `100 + (20 - 18)`.
        assert!((middle[0] - 102.0).abs() < 1e-6, "{:?}", middle);
        // The start third: `num = 14` -> `100 - (20 - 14)`.
        assert!((start[0] - 94.0).abs() < 1e-6, "{:?}", start);
        // The Y rows: the end `+24`, the middle `+10` (H <= 32), the start
        // `+10`.
        assert!((end[1] - 224.0).abs() < 1e-6, "{:?}", end);
        assert!((middle[1] - 210.0).abs() < 1e-6, "{:?}", middle);
        assert!((start[1] - 210.0).abs() < 1e-6, "{:?}", start);
    }

    /// S1-P-i04 — the third boundaries compare the RAW counters in double
    /// (`Player.cs:50715/:50746`), not the f32 fraction: max 20 → the end
    /// third holds through anim 6 (6 < 6.66), the middle through 13
    /// (13 < 13.32). The old `remaining < 0.333` f32 compare put anim 6.66
    /// on the wrong side of the boundary.
    #[test]
    fn s1_p_i04_the_third_boundaries_ride_the_raw_counters() {
        // 40x16 frame, base X 90 (+10 half-width = 100): end num 14 → 106,
        // middle num 18 → 102, start num 14 → 94.
        let at = |anim: i32| item_location(anim, 20, 1.0, 90.0, 200.0, 40.0, 16.0, 0)[0];
        assert!((at(6) - 106.0).abs() < 1e-6, "anim 6 is still the END third");
        assert!((at(7) - 102.0).abs() < 1e-6, "anim 7 is the middle");
        assert!((at(13) - 102.0).abs() < 1e-6, "anim 13 is still the middle");
        assert!((at(14) - 94.0).abs() < 1e-6, "anim 14 is the start");
    }

    /// S1-P-i04 — the per-item specials the S1-G-17 port left out: the
    /// Keybrand's nudges (`Player.cs:50738-50741` etc.), the Breaker Blade's
    /// `UsesBetterMeleeItemLocation` offset (`:50854-50857`, `ItemID.cs:348`)
    /// and the Bladed Glove's claw arm (`:50693-50711`, `Main.cs:6793-6795`).
    #[test]
    fn s1_p_i04_the_per_item_swing_specials_reach_the_draw() {
        // The Keybrand (671), 40x40 frame, max 20: the END third's num
        // 14 + 12 = 26 → X = 100 + (20 - 26) = 94 (the generic arm gave 106).
        let loc = item_location(4, 20, 1.0, 90.0, 200.0, 40.0, 40.0, 671);
        assert!((loc[0] - 94.0).abs() < 1e-6, "{loc:?}");
        // The Breaker Blade (426), 60x70 frame, max 35: END num 24 (>=52) →
        // X = 100 + (30 - 24) = 106, Y = 224; the zero (-4, 1) nudge →
        // (102, 225).
        let loc = item_location(7, 35, 1.0, 90.0, 200.0, 60.0, 70.0, 426);
        assert!((loc[0] - 102.0).abs() < 1e-6, "{loc:?}");
        assert!((loc[1] - 225.0).abs() < 1e-6, "{loc:?}");
        // The Bladed Glove (1827), 24x28 frame, max 8: the claw END arm
        // (`:50697-50698`) X = 100 + (12 - 10) = 102, Y = 200 + 26 = 226.
        let loc = item_location(2, 8, 1.0, 90.0, 200.0, 24.0, 28.0, 1827);
        assert!((loc[0] - 102.0).abs() < 1e-6, "{loc:?}");
        assert!((loc[1] - 226.0).abs() < 1e-6, "{loc:?}");
        // The claw START arm (`:50707-50708`): X = 100 - (12 - 6) = 94,
        // Y = 220.
        let loc = item_location(7, 8, 1.0, 90.0, 200.0, 24.0, 28.0, 1827);
        assert!((loc[0] - 94.0).abs() < 1e-6, "{loc:?}");
        assert!((loc[1] - 220.0).abs() < 1e-6, "{loc:?}");
    }

    #[test]
    fn s1_g_17_the_shoot_style_rides_the_item_rotation() {
        // `Player.cs:51139-51140` (the generic arm): the item hangs at
        // `position.X + width*0.5 - direction*2`, `MountedCenter.Y -
        // frame.H*0.5`; the rotation is `Player.itemRotation` (the aim,
        // `:47371-47378`).
        let mut s = state();
        s.use_style = 5;
        s.swing = 0.5;
        s.item_rotation = 0.75;
        let (loc, rot) = use_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - 0.75).abs() < 1e-6, "the item follows the aim");
        assert!((loc[0] - 118.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 21.0 - 8.0)).abs() < 1e-6, "{:?}", loc);
    }

    #[test]
    fn s1_g_17_the_hold_styles_place_the_item_per_style() {
        // `Player.cs:50550-50584`: the holdStyle 5 hangs the item at
        // `Center.X - 8*dir`, `position.Y + 40 + headgear`; the holdStyle 6
        // centres it at `Center.X + 8*dir`, `position.Y + 40 - 2 + headgear`;
        // the holdStyle 8 at `Center.X + 6*dir`, `position.Y + 30 - 2`.
        let mut s = state();
        s.body_frame = 0; // the headgear offset is 2 outside the zero rows
        s.hold_style = 5;
        let (loc, rot) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - 0.0).abs() < 1e-6);
        assert!((loc[0] - 112.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 40.0 + 2.0)).abs() < 1e-6, "{:?}", loc);
        s.hold_style = 6;
        let (loc, _) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((loc[0] - 128.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 40.0 - 2.0 + 2.0)).abs() < 1e-6, "{:?}", loc);
        s.hold_style = 8;
        let (loc, _) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((loc[0] - 126.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 30.0 - 2.0 + 2.0)).abs() < 1e-6, "{:?}", loc);
    }

    /// p01944 — the held-item `gravDir == -1` mirrors (`Player.cs:51160-51168`,
    /// `:52371-52379`, `:51568-51572`, `:51685-51689`, `:51739-51743`) and the
    /// useStyle 2/11 integer frame halves (`:51684`, `:51738`).
    #[test]
    fn p01944_held_item_gravity_mirror_and_int_frame_halves() {
        // holdStyle 5 at gravDir -1: y = pos_y + 40 + headgear (2) = 252 is
        // mirrored about position.Y + height = 252 -> 210.
        let mut s = state();
        s.body_frame = 0;
        s.hold_style = 5;
        s.grav_dir = -1.0;
        let (loc, rot) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - 0.0).abs() < 1e-6);
        assert!((loc[0] - 112.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 210.0).abs() < 1e-6, "{:?}", loc);
        // holdStyle 2 umbrella: y = 210 + 22 = 232 -> 252 + (210 - 232) = 230.
        s.hold_style = 2;
        s.item_type = 946;
        let (loc, _) = hold_item_placement(&s, 1.0, 44.0, 44.0);
        assert!((loc[0] - 104.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 230.0).abs() < 1e-6, "{:?}", loc);
        // useStyle 2 with an odd 21x31 frame: int half 10/15, not 10.5/15.5.
        let mut u = state();
        u.use_style = 2;
        u.swing = 0.5;
        u.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.0,
        };
        let (loc, _) = use_item_placement(&u, 1.0, 21.0, 31.0);
        assert!((loc[0] - 128.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 242.0).abs() < 1e-6, "{:?}", loc);
        u.grav_dir = -1.0;
        let (loc, _) = use_item_placement(&u, 1.0, 21.0, 31.0);
        assert!((loc[0] - 128.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 220.0).abs() < 1e-6, "{:?}", loc);
        // useStyle 11: x = 120 + (8 + 22 - 10) = 140, y = 231 + 15 - 8 = 238.
        u.use_style = 11;
        u.grav_dir = 1.0;
        let (loc, _) = use_item_placement(&u, 1.0, 21.0, 31.0);
        assert!((loc[0] - 140.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 238.0).abs() < 1e-6, "{:?}", loc);
        u.grav_dir = -1.0;
        let (loc, _) = use_item_placement(&u, 1.0, 21.0, 31.0);
        assert!((loc[1] - 224.0).abs() < 1e-6, "{:?}", loc);
        // useStyle 1 default arm at gravDir -1: loc (126, 234) mirrors to
        // (126, 228) and the 0.75 rotation negates.
        let mut sw = state();
        sw.use_style = 1;
        sw.item_type = 0;
        sw.swing = 0.2;
        sw.swing_anim_ticks = 4.0;
        sw.swing_max_ticks = 20.0;
        sw.grav_dir = -1.0;
        let (loc, rot) = use_item_placement(&sw, 1.0, 40.0, 16.0);
        assert!((loc[0] - 126.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 228.0).abs() < 1e-6, "{:?}", loc);
        assert!((rot + 0.75).abs() < 1e-6, "{rot}");
    }

    #[test]
    fn a07_0112_display_doll_uses_hand_position_for_use_style_1_set() {
        // `Player.cs:51389-51395` + `ItemID.cs:78`: on a display doll /
        // inanimate, useStyle-1 items 65/724/1827/3352 anchor at
        // `HandPosition ?? Center` with the swing rotation instead of the
        // claw (1827) / generic arc.
        let mut s = state();
        s.use_style = 1;
        s.is_display_doll_or_inanimate = true;
        s.hand_position_override = Some([140.5, 222.25]);
        s.swing = 0.25;
        s.swing_anim_ticks = 5.0;
        s.swing_max_ticks = 20.0;
        for item_type in [65, 724, 1827, 3352] {
            s.item_type = item_type;
            let (loc, rot) = use_item_placement(&s, 1.0, 24.0, 28.0);
            assert_eq!(loc, [140.5, 222.25], "kind {item_type}");
            let expect_rot = (0.25 - 0.5) * -3.5 - 0.3;
            assert!((rot - expect_rot).abs() < 1e-6, "kind {item_type} rot {rot}");
        }
        // HandPosition None (NoPosition mount 52/54/55/56/61) -> Center =
        // origin + (20, 31) = (120, 231).
        s.item_type = 1827;
        s.hand_position_override = None;
        let (loc, _) = use_item_placement(&s, 1.0, 24.0, 28.0);
        assert_eq!(loc, [120.0, 231.0]);
        // Non-doll players keep the claw third-phase placement (anim 5 of 20
        // is the first third: x = 110 + 10 + (12 - 10) = 122, y = 210 + 26).
        s.is_display_doll_or_inanimate = false;
        s.hand_position_override = Some([140.5, 222.25]);
        let (loc, _) = use_item_placement(&s, 1.0, 24.0, 28.0);
        assert_eq!(loc, [122.0, 236.0]);
        // A kind outside the set ignores the override even on a doll.
        s.is_display_doll_or_inanimate = true;
        s.item_type = 66;
        let (loc, _) = use_item_placement(&s, 1.0, 24.0, 28.0);
        assert_ne!(loc, [140.5, 222.25]);
    }

    /// W4-g67 (folded `01ba6c7a`, research/134 R7) — the umbrella holdStyle-2
    /// override (`Player.cs:50476-50480`): the 946/4707 pair holds the item
    /// overhead at `position + (width/2 - 16*dir, 22)` with rotation 0, NOT the
    /// generic beside-the-head quarter-turn. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g67_umbrella_hold_places_the_item_overhead() {
        let mut s = state();
        s.body_frame = 0;
        s.hold_style = 2;
        // Right-facing umbrella: x = pos_x + 10 - 16 = 110 + 10 - 16 = 104,
        // y = pos_y + 22 = 210 + 22 = 232, rotation 0.
        s.item_type = 946;
        let (loc, rot) = hold_item_placement(&s, 1.0, 44.0, 44.0);
        assert!((rot - 0.0).abs() < 1e-6, "the umbrella hold is unrotated");
        assert!((loc[0] - 104.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - 232.0).abs() < 1e-6, "{:?}", loc);
        // Left-facing mirrors the X offset: x = 110 + 10 + 16 = 136.
        let (loc, _) = hold_item_placement(&s, -1.0, 44.0, 44.0);
        assert!((loc[0] - 136.0).abs() < 1e-6, "{:?}", loc);
        // The Tragic Umbrella (4707) shares the override.
        s.item_type = 4707;
        let (loc, rot) = hold_item_placement(&s, 1.0, 44.0, 44.0);
        assert!((rot - 0.0).abs() < 1e-6);
        assert!((loc[0] - 104.0).abs() < 1e-6, "{:?}", loc);
        // A non-umbrella holdStyle-2 item keeps the generic quarter-turn arm.
        s.item_type = 0;
        let (loc, rot) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - (-0.79)).abs() < 1e-6, "the generic arm turns a quarter");
        assert!((loc[0] - (110.0 + 10.0 + 6.0)).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (210.0 + 16.0)).abs() < 1e-6, "{:?}", loc);
    }

    #[test]
    fn s1_g_17_the_eat_style_rides_the_composite_stretch() {
        // `Player.cs:50955-50971`: the item rides the front hand — the
        // `num11` table (Full 8 / ThreeQuarters 6 / Quarter 4 / None 2) and
        // `MountedCenter + ((num11 + 10 - frame.W/2) * dir, frame.H/2 - 4)`.
        let mut s = state();
        s.use_style = 2;
        s.swing = 0.5;
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.0,
        };
        let (loc, rot) = use_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - 0.0).abs() < 1e-6);
        // `Center.X + (8 + 10 - 8) = 130`.
        assert!((loc[0] - 130.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 21.0 + 8.0 - 4.0)).abs() < 1e-6, "{:?}", loc);
        // The relaxed row: `num11 = 2` -> `Center.X + 4`.
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::None,
            rotation: 0.0,
        };
        let (loc, _) = use_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((loc[0] - 124.0).abs() < 1e-6, "{:?}", loc);
    }

    /// S1-P-i05 — the render's useStyle-3 arm delegates to the shared
    /// verbatim port (`player.rs::thrust_item_placement`,
    /// `Player.cs:51031-51063`): the 0.666 wind-up gate, the scaled
    /// extension, the snap clamps and the umbrella nudge all ride the
    /// state's `item_type`/`item_scale`. WRITTEN NOT RUN.
    #[test]
    fn s1_p_i05_the_render_thrust_rides_the_shared_port() {
        let mut s = state();
        s.use_style = 3;
        s.item_type = 946;
        s.item_scale = 1.0;
        // The wind-up: offscreen + the cocked rotation.
        s.swing = 0.9;
        let (loc, rot) = use_item_placement(&s, 1.0, 44.0, 44.0);
        assert_eq!(loc, [-1000.0, -1000.0]);
        assert!((rot - -1.3).abs() < 1e-6);
        // Mid-stab: the shared port's value — pos (110, 210) (the state
        // origin (100, 200) + 10), width 20: loc.X = 110 + 10 + 18 -
        // 16.4 - 6 = 115.6, loc.Y = 234.
        s.swing = 0.5;
        let (loc, rot) = use_item_placement(&s, 1.0, 44.0, 44.0);
        assert!((loc[0] - 115.6).abs() < 1e-4, "{:?}", loc);
        assert!((loc[1] - 234.0).abs() < 1e-6, "{:?}", loc);
        assert!((rot - 0.8).abs() < 1e-6);
        // The scale rides the state (a prefixed umbrella): num14 =
        // 0.5*44*1.1*1.2 - 10 = 19.04 -> loc.X = 138 - 19.04 - 6 = 112.96.
        s.item_scale = 1.1;
        let (loc, _) = use_item_placement(&s, 1.0, 44.0, 44.0);
        assert!((loc[0] - 112.96).abs() < 1e-3, "{:?}", loc);
        // Facing left mirrors through the shared port.
        s.item_scale = 1.0;
        let (loc, rot) = use_item_placement(&s, -1.0, 44.0, 44.0);
        assert!((loc[0] - (120.0 - 18.0 + 16.4 + 6.0)).abs() < 1e-4, "{:?}", loc);
        assert!((rot - -0.8).abs() < 1e-6);
    }

    #[test]
    fn s1_g_18_the_throw_style_rides_its_wind_up_and_arc() {
        // `Player.cs:51199-51224` (the wind-up) and `:51246-51271` (the
        // swing arc): the wind-up fires while `itemAnimation` is at the
        // item's `useAnimation`; the arc follows `num26 = 1 -
        // itemAnimation/itemAnimationMax`.
        let mut s = state();
        s.use_style = 8;
        s.swing = 1.0;
        s.swing_anim_ticks = 15.0;
        s.swing_max_ticks = 15.0;
        s.use_animation = 15;
        let (loc, rot) = use_item_placement(&s, 1.0, 16.0, 16.0);
        // The wind-up's rotation: `atan2(10, 10) + PI/4`.
        let expect_rot = (10.0f32).atan2(10.0) + std::f32::consts::FRAC_PI_4;
        assert!((rot - expect_rot).abs() < 1e-5, "{}", rot);
        // `num22 = itemRotation - PI/4 + PI (+ PI/2 when facing right)`, the
        // item at `MountedCenter + (num22 + PI/2).ToRotationVector2() * -2`.
        let num22 = expect_rot - std::f32::consts::FRAC_PI_4 + std::f32::consts::PI
            + std::f32::consts::FRAC_PI_2;
        let (sin, cos) = (num22 + std::f32::consts::FRAC_PI_2).sin_cos();
        // `Player.cs:51222`: `itemLocation = (MountedCenter + vector5).Floor()`.
        assert!(
            (loc[0] - (120.0 - cos * 2.0).floor()).abs() < 1e-4,
            "{:?}",
            loc
        );
        assert!(
            (loc[1] - (231.0 - sin * 2.0).floor()).abs() < 1e-4,
            "{:?}",
            loc
        );
        // The arc: the counter below the wind-up window (`itemAnimation` at
        // `useAnimation - 1` still holds the wind-up, `:51199`).
        s.swing_anim_ticks = 13.0;
        s.swing = 13.0 / 15.0;
        let (loc, rot) = use_item_placement(&s, 1.0, 16.0, 16.0);
        let num26 = 1.0 - 13.0 / 15.0;
        let expect_rot = (num26 * std::f32::consts::PI * 1.6 - std::f32::consts::FRAC_PI_2)
            * -1.0
            + std::f32::consts::PI;
        assert!((rot - expect_rot).abs() < 1e-5, "{}", rot);
        // The arc's reach: `-5 * (1 - num26)` along `num28 + PI/2`.
        let mut num28 = (num26 * std::f32::consts::PI * 0.6 + std::f32::consts::PI * 2.0 / 5.0)
            * -1.0
            + std::f32::consts::PI
            - std::f32::consts::FRAC_PI_4
            + std::f32::consts::PI
            + std::f32::consts::FRAC_PI_2;
        let (sin, cos) = (num28 + std::f32::consts::FRAC_PI_2).sin_cos();
        let reach = -5.0 * (1.0 - num26);
        // `Player.cs:51987`: `itemLocation = (MountedCenter + vector8).Floor()`
        // — BOTH components of the summed vector are floored.
        assert!(
            (loc[0] - (120.0 + cos * reach).floor()).abs() < 1e-4,
            "{:?}",
            loc
        );
        assert!(
            (loc[1] - (231.0 + sin * reach).floor()).abs() < 1e-4,
            "{:?}",
            loc
        );
        // Facing left the wind-up's rotation is the mirrored vector:
        // `atan2(10, -10) + PI/4 + PI/2` (`Player.cs:51202-51203`).
        let mut sl = s;
        sl.facing = -1.0;
        sl.swing_anim_ticks = 15.0;
        sl.swing = 1.0;
        let (loc_left, rot_left) = use_item_placement(&sl, -1.0, 16.0, 16.0);
        let expect_left = 10.0f32.atan2(-10.0) + std::f32::consts::FRAC_PI_4
            + std::f32::consts::FRAC_PI_2;
        assert!(
            (rot_left - expect_left).abs() < 1e-5,
            "{} vs {}",
            rot_left,
            expect_left
        );
        // The item's anchor: `MountedCenter + (num22 + PI/2) * -2` with
        // `num22 = itemRotation - PI/4 + PI` (the direction term is only
        // added when facing right, `:51215-51218`).
        let num22 = expect_left - std::f32::consts::FRAC_PI_4 + std::f32::consts::PI;
        let (sin_l, cos_l) = (num22 + std::f32::consts::FRAC_PI_2).sin_cos();
        // `Player.cs:51222`: the whole `MountedCenter + vector5` is floored.
        assert!(
            (loc_left[0] - (120.0 - cos_l * 2.0).floor()).abs() < 1e-4,
            "{:?}",
            loc_left
        );
        assert!(
            (loc_left[1] - (231.0 - sin_l * 2.0).floor()).abs() < 1e-4,
            "{:?}",
            loc_left
        );
    }

    #[test]
    fn s1_g_18_the_rapier_keeps_the_hold_anchor() {
        // `Player.cs:51174-51196`: the useStyle 13 branch sets no location —
        // the item keeps the hold-style anchor and is turned by the aim.
        let mut s = state();
        s.use_style = 13;
        s.hold_style = 1;
        s.swing = 0.5;
        s.item_rotation = 0.4;
        let (loc, rot) = use_item_placement(&s, 1.0, 16.0, 16.0);
        assert!((rot - 0.4).abs() < 1e-6, "the rapier turns with the aim");
        // The holdStyle-1 anchor: `position.X + width/2 + (frame.W/2 + 2)*dir`.
        assert!((loc[0] - 130.0).abs() < 1e-6, "{:?}", loc);
        assert!((loc[1] - (200.0 + 10.0 + 24.0)).abs() < 1e-6, "{:?}", loc);
    }

    #[test]
    fn the_composite_pivots_and_offsets_are_the_c_sharp_pairs() {
        // `GetCompositeOffset_BackArm` (`PlayerDrawLayers.cs:4208-4211`) and
        // `_FrontArm` (`:4087-4090`) applied to both the position and the
        // origin (`:1272-1277`, `:1296-1298`), so the arm anchor rides the
        // unrotated pivot — the port's `part_pos` adds `origin_c` to the
        // position on purpose.
        assert_eq!(composite_pivot(true, 1.0, 1.0), [6.0, 2.0]);
        assert_eq!(composite_pivot(true, -1.0, 1.0), [-6.0, 2.0]);
        assert_eq!(composite_pivot(false, 1.0, 1.0), [-5.0, 0.0]);
        assert_eq!(composite_pivot(false, -1.0, 1.0), [5.0, 0.0]);
        // `FlipVertically` (`gravDir = -1`) flips the back-arm Y (`:4208-4211`).
        assert_eq!(composite_pivot(true, 1.0, -1.0), [6.0, -2.0]);
        assert_eq!(composite_pivot(true, -1.0, -1.0), [-6.0, -2.0]);
    }

    #[test]
    fn test_dw_1_2_front_arm_cell_matches_c_switch() {
        // `PlayerDrawSet.cs:1952-2023`, one case per row.
        let expected: [(u32, u32); 20] = [
            (2, 0),
            (3, 0),
            (4, 0),
            (5, 0),
            (6, 0),
            (2, 1),
            (3, 1),
            (4, 1),
            (4, 1),
            (4, 1),
            (4, 1),
            (3, 1),
            (3, 1),
            (3, 1),
            (5, 1),
            (6, 1),
            (6, 1),
            (5, 1),
            (3, 1),
            (3, 1),
        ];
        for (frame, cell) in expected.iter().enumerate() {
            assert_eq!(front_arm_cell(frame as u32), *cell, "frame {frame}");
        }
        // Out-of-range rows keep the untouched `frameIndex2 = default` (0,0)
        // — the C# switch (`PlayerDrawSet.cs:1958-2030`) has no default arm.
        assert_eq!(front_arm_cell(20), (0, 0));
        // The back arm is the same cell two rows down (`:2034`).
        assert_eq!(back_arm_cell(0), (2, 2));
        assert_eq!(back_arm_cell(7), (4, 3));
    }

    #[test]
    fn test_dw_1_3_headgear_raw_table_and_composite_shift() {
        // Raw `OffsetsPlayerHeadgear` (`Main.cs:534-556`): zero rows.
        for frame in [7u32, 8, 9, 14, 15, 16] {
            assert_eq!(headgear_offset(frame), 0.0, "raw frame {frame}");
        }
        // Every other row is 2.
        for frame in [0u32, 6, 10, 13, 17, 19] {
            assert_eq!(headgear_offset(frame), 2.0, "raw frame {frame}");
        }
        // Composite consumers shift by `y - 2` (`PlayerDrawLayers.cs:1257-1261`:
        // `vector2.Y -= 2` then `* -ToDirectionInt(false) = * 1`): the zero rows
        // lift the torso 2 px, the 2-rows stay put.
        assert_eq!(headgear_composite_shift(7), -2.0);
        assert_eq!(headgear_composite_shift(0), 0.0);
    }

    /// BUG-15/18 shared preview cells (`PlayerDrawSet.cs:1937-2047`): the
    /// fresh player's torso/shoulders are composite cells, female styles
    /// shift them +2 rows, and the arms come from `front_arm_cell` (`+2` for
    /// the back arm). The old preview sampled (0,0) for both torso layers,
    /// which is why the chest garment could land on the wrong row.
    #[test]
    fn preview_composite_cells_are_the_fresh_player_cells() {
        // Male: torso (0,0), front shoulder (0,1), back shoulder (1,1).
        assert_eq!(composite_preview_cells(false, 0), ((0, 0), (0, 1), (1, 1), (2, 0), (2, 2)));
        // Female: the torso + both shoulder cells sit two rows lower
        // (`:2040-2042`); the arm cells do not shift.
        assert_eq!(composite_preview_cells(true, 0), ((0, 2), (0, 3), (1, 3), (2, 0), (2, 2)));
        // Walking rows keep the `front_arm_cell` table (`:2034`) and its +2
        // back-arm twin.
        let (arm_col, arm_row) = front_arm_cell(5);
        let cells = composite_preview_cells(false, 5);
        assert_eq!((cells.3, cells.4), ((arm_col, arm_row), (arm_col, arm_row + 2)));
    }

    #[test]
    fn test_dw_1_4_shoulder_order_and_weapon_slot() {
        // Rows 1, 2, 5 clear the flag; 3, 4 set it; the rest default true.
        assert!(!shoulder_over_front_arm(1));
        assert!(!shoulder_over_front_arm(2));
        assert!(!shoulder_over_front_arm(5));
        assert!(shoulder_over_front_arm(3));
        assert!(shoulder_over_front_arm(4));
        assert!(shoulder_over_front_arm(0));
        assert!(shoulder_over_front_arm(19));
        // The starter's weapon slot is the default (`PlayerDrawSet.cs:358`).
        assert_eq!(weapon_draw_order(), WeaponDrawOrder::BehindFrontArm);
    }

    #[test]
    fn torso_cell_overrides_frame_5() {
        assert_eq!(torso_cell(0), (0, 0));
        assert_eq!(torso_cell(5), (1, 0));
        assert_eq!(torso_cell(19), (0, 0));
        assert_eq!(FRONT_SHOULDER_CELL, (0, 1));
        assert_eq!(BACK_SHOULDER_CELL, (1, 1));
    }

    #[test]
    fn test_dw_1_1_enabled_cells() {
        // An enabled arm frames from the composite column — front 7, back 8 —
        // at the stretch row (`PlayerDrawSet.cs:2254-2268`, targetX `:2035-2036`).
        let data = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.5,
        };
        assert_eq!(update_composite_arm(data, 0, false), ((7, 0), 0.5));
        assert_eq!(update_composite_arm(data, 0, true), ((8, 0), 0.5));
        let stretches = [
            (CompositeStretch::Full, 0),
            (CompositeStretch::ThreeQuarters, 1),
            (CompositeStretch::Quarter, 2),
            (CompositeStretch::None, 3),
        ];
        for (stretch, row) in stretches {
            let d = CompositeArmState {
                enabled: true,
                stretch,
                rotation: 0.0,
            };
            assert_eq!(update_composite_arm(d, 3, false).0, (7, row));
        }
    }

    #[test]
    fn test_dw_1_2_disabled_frame_cells() {
        // Disabled arms keep the body-frame cells and do not rotate — the
        // M2-DRAW-1 behaviour (`PlayerDrawSet.cs:2269-2270`, `:2034`).
        let disabled = CompositeArmState::DISABLED;
        assert_eq!(
            update_composite_arm(disabled, 0, false),
            (front_arm_cell(0), 0.0)
        );
        assert_eq!(
            update_composite_arm(disabled, 7, true),
            (back_arm_cell(7), 0.0)
        );
        assert_eq!(front_arm_cell(0), (2, 0));
        assert_eq!(back_arm_cell(7), (4, 3));
    }

    #[test]
    fn test_dw_1_3_pivots_and_mirror() {
        // Raw constants (`PlayerDrawLayers.cs:4208-4216`).
        assert_eq!(COMPOSITE_PIVOT_BACK, [6.0, 2.0]);
        assert_eq!(COMPOSITE_PIVOT_FRONT, [-5.0, 0.0]);
        // `GetCompositeOffset_*` mirror X by direction, Y by gravity.
        assert_eq!(composite_pivot(true, 1.0, 1.0), [6.0, 2.0]);
        assert_eq!(composite_pivot(true, -1.0, 1.0), [-6.0, 2.0]);
        assert_eq!(composite_pivot(false, 1.0, 1.0), [-5.0, 0.0]);
        assert_eq!(composite_pivot(false, -1.0, 1.0), [5.0, 0.0]);
        assert_eq!(composite_pivot(true, 1.0, -1.0), [6.0, -2.0]);
    }

    #[test]
    fn test_dw_2_1_enabled_arm_cells_and_rotation() {
        let a = fixture();
        let mut s = state();
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.75,
        };
        s.back_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Quarter,
            rotation: -0.4,
        };
        // Front arm: composite column 7 of the 9-column sheet.
        let layers = front_arm_layers(&s, &a);
        let arm = layers
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        assert!((arm.rotation - 0.75).abs() < 1e-6);
        assert!((arm.uv[0] - 7.0 / 9.0).abs() < 1e-4, "{:?}", arm.uv);
        assert!((arm.uv[2] - 8.0 / 9.0).abs() < 1e-4);
        // Back arm: composite column 8.
        let body = body_layers(&s, &a);
        let back = body
            .iter()
            .find(|l| l.part == PlayerPart::BackArmSkin)
            .unwrap();
        assert!((back.rotation - -0.4).abs() < 1e-6);
        assert!((back.uv[0] - 8.0 / 9.0).abs() < 1e-4, "{:?}", back.uv);
    }

    #[test]
    fn test_dw_2_2_pivot_math() {
        let a = fixture();
        let mut s = state();
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.75,
        };
        let layers = front_arm_layers(&s, &a);
        let arm = layers
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        // pivot = center + front offset = (100+20-5, 200+28+0);
        // origin_c = (20-5, 28); pos = pivot - R*origin_c, plus the
        // column-7 nudge `(facing, +1)` (`PlayerDrawLayers.cs:3706-3709`).
        let (sin, cos) = 0.75f32.sin_cos();
        let expected = [
            115.0 - (15.0 * cos - 28.0 * sin) + 1.0,
            228.0 - (15.0 * sin + 28.0 * cos) + 1.0,
        ];
        assert!((arm.pos[0] - expected[0]).abs() < 1e-4, "{:?}", arm.pos);
        assert!((arm.pos[1] - expected[1]).abs() < 1e-4);
        // rotation = 0 collapses to the plain top-left.
        s.front_arm.rotation = 0.0;
        let layers0 = front_arm_layers(&s, &a);
        let arm0 = layers0
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        // The enabled arm keeps its column-7 nudge even at rotation 0.
        assert_eq!(arm0.pos, [101.0, 201.0]);
    }

    #[test]
    fn test_dw_2_3_idle_parity() {
        let a = fixture();
        let s = state();
        // Disabled arms: every sprite sits at the plain top-left with no
        // rotation — the M2-DRAW-1 geometry, untouched.
        for l in body_layers(&s, &a)
            .iter()
            .chain(front_arm_layers(&s, &a).iter())
        {
            assert_eq!(l.rotation, 0.0, "{:?}", l.part);
            assert_eq!(l.pos, [100.0, 200.0], "{:?}", l.part);
        }
    }

    #[test]
    fn test_dw_2_5_enabled_dirty_inputs() {
        let a = fixture();
        // Enabled arm with missing textures: nothing is pushed.
        let mut s = state();
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.75,
        };
        let empty = PlayerAssets::default();
        assert!(front_arm_layers(&s, &empty).is_empty());
        // facing -1 mirrors the pivot: pivot x = origin + 20 + 5.
        let mut sm = state();
        sm.facing = -1.0;
        sm.front_arm = s.front_arm;
        let layersm = front_arm_layers(&sm, &a);
        let arm = layersm
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        let (sin, cos) = 0.75f32.sin_cos();
        // Mirrored pivot (125) plus the `(-1, +1)` nudge of the enabled arm.
        let expected = [
            125.0 - (25.0 * cos - 28.0 * sin) - 1.0,
            228.0 - (25.0 * sin + 28.0 * cos) + 1.0,
        ];
        assert!((arm.pos[0] - expected[0]).abs() < 1e-4, "{:?}", arm.pos);
        assert!((arm.pos[1] - expected[1]).abs() < 1e-4);
    }

    fn sheet() -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 360.0,
            h: 224.0,
        }
    }

    /// `PlayerDrawLayers.cs:2428-2444`: the beard layer draws only for a
    /// visible `beard` slot not blocked by `ArmorIDs.Head.Sets.PreventBeardDraw`
    /// (mount 54 forces the gate open), tinted `colorArmorHead` — or
    /// `colorHair` for the `UseHairColor` beards 2..4 — with shader `cBeard`.
    #[test]
    fn beard_layer_draws_at_the_head_anchor_with_dye() {
        let mut a = fixture();
        a.acc_beard[2] = Some(sheet());
        let mut s = state();
        s.beard = 2; // WilsonBeardShort -> UseHairColor
        s.light_head = [0.8, 0.8, 0.8];
        s.light_head_bright = [0.5, 0.5, 0.5];
        s.hair_color = [1.0, 0.0, 0.0];
        s.c_beard = 7;
        let body = body_layers(&s, &a);
        let beard = body
            .iter()
            .find(|l| l.part == PlayerPart::Beard)
            .expect("beard layer");
        assert!((beard.color[0] - 0.5).abs() < 1e-6, "colorHair tint: {:?}", beard.color);
        assert!((beard.color[1] - 0.0).abs() < 1e-6);
        // `cBeard` rides `apply_dye` in `assemble_layers`.
        let all = assemble_layers(&s, &a);
        let dyed = all.iter().find(|l| l.part == PlayerPart::Beard).expect("beard layer");
        assert_eq!(dyed.dye, 7);
        // `UseHairColor` false (beard 1) -> colorArmorHead (light_head, white).
        s.beard = 1;
        a.acc_beard[1] = Some(sheet());
        let body = body_layers(&s, &a);
        let beard = body.iter().find(|l| l.part == PlayerPart::Beard).expect("beard layer 1");
        assert!((beard.color[0] - 0.8).abs() < 1e-6, "colorArmorHead tint: {:?}", beard.color);
        // `PreventBeardDraw[118]` hides the beard.
        s.head_armor = 118;
        assert!(body_layers(&s, &a).iter().all(|l| l.part != PlayerPart::Beard));
        // No beard slot -> no layer.
        s.head_armor = -1;
        s.beard = -1;
        assert!(body_layers(&s, &a).iter().all(|l| l.part != PlayerPart::Beard));
    }

    /// `PlayerDrawSet.cs:1920-1926` + `PlayerDrawLayers.cs:1928-1946`: a body
    /// slot outside `ArmorIDs.Body.Sets.UsesNewFramingCode` (107..=164) draws
    /// the legacy `ArmorBody[body]` (male) / `FemaleBody[body]` (female)
    /// sheet; a composite slot draws `Armor/Armor_{n}` instead.
    #[test]
    fn non_composite_body_armor_draws_the_legacy_sheet() {
        let mut a = fixture();
        a.armor_body_legacy = vec![None; 200];
        a.female_body = vec![None; 200];
        a.armor_body_legacy[107] = Some(sheet());
        a.female_body[107] = Some(sheet());
        assert!(!crate::id_tables::body_uses_new_framing(107));
        assert!(crate::id_tables::body_uses_new_framing(1));
        let mut s = state();
        s.body_armor = 107;
        let body = body_layers(&s, &a);
        assert!(
            body.iter().any(|l| l.part == PlayerPart::ArmorTorso),
            "legacy body armor draws the ArmorTorso layer"
        );
        assert!(body.iter().all(|l| l.part != PlayerPart::TorsoUnderShirt));
        s.female = true;
        let body = body_layers(&s, &a);
        let uv = body
            .iter()
            .find(|l| l.part == PlayerPart::ArmorTorso)
            .expect("female legacy torso")
            .uv;
        assert_eq!(
            uv,
            [0.0, 0.0, 1.0, 56.0 / 224.0],
            "plain body frame row 0 (56-px row of the 360x224 dummy sheet)"
        );
    }

    fn fixture() -> PlayerAssets {
        PlayerAssets {
            projectile_861: None,
            projectile_250: None,
            extra_141: None,
            head: Some(sheet()),
            eye_whites: Some(sheet()),
            eyes: Some(sheet()),
            torso: Some(sheet()),
            torso_undershirt: Some(sheet()),
            shirt: Some(sheet()),
            arm: Some(sheet()),
            undershirt: Some(sheet()),
            under_arm: Some(sheet()),
            arm_shirt: Some(sheet()),
            arm_hand: Some(sheet()),
            legs: Some(sheet()),
            pants: Some(sheet()),
            shoes: Some(sheet()),
            hair: Some(sheet()),
            hair_styles: Vec::new(),
            hair_alt: Some(sheet()),
            hair_alt_styles: Vec::new(),
            wings: Vec::new(),
            wing_glow: Vec::new(),
            player_glow: Vec::new(),
            extra_73: None,
            extra_64: None,
            extra_92: None,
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
            extra_171: None,
            extra_174: None,
            item_flame_1866: None,
            item_flames: std::collections::HashMap::new(),
            extra_105: None,
            extra_67: None,
            extra_279: None,
            extra_153: None,
            extra_261: None,
            extra_114: None,
            extra_142: None,
            extra_151: None,
            extra_205: None,
            extra_206: None,
            extra_207: None,
            extra_212: None,
            extra_213: None,
            backpacks: [None; 10],
            extra_277: None,
            extra_275: None,
            armor_head: Vec::new(),
            armor_body: Vec::new(),
            armor_body_legacy: Vec::new(),
            female_body: Vec::new(),
            armor_legs: Vec::new(),
            armor_head_spectre_hood: None,
            armor_head_spectre_mask: None,
            armor_head_party_hat: Some(sheet()),
            acc_neck: [None; 15],
            mount_back: [Some(sheet()); crate::mount::MOUNT_COUNT],
            mount_front: [Some(sheet()); crate::mount::MOUNT_COUNT],
            mount_back_extra: [Some(sheet()); crate::mount::MOUNT_COUNT],
            mount_front_extra: [Some(sheet()); crate::mount::MOUNT_COUNT],
            // No glow sheet by default: the fixture pose draws only the base
            // strips (glow rows are asserted through `mount_glow_strip`).
            mount_back_glow: [None; crate::mount::MOUNT_COUNT],
            mount_back_extra_glow: [None; crate::mount::MOUNT_COUNT],
            mount_front_glow: [None; crate::mount::MOUNT_COUNT],
            mount_front_extra_glow: [None; crate::mount::MOUNT_COUNT],
            beetle_orb: None,
            acc_shield: std::array::from_fn(|slot| {
                if slot == 0 { None } else { Some(sheet()) }
            }),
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

    fn state() -> PlayerCompositeState {
        PlayerCompositeState {
            origin: [100.0, 200.0],
            gfx_off_y: 0.0,
            hold_style: 0,
            leg_frame: 0,
            body_frame: 0,
            facing: 1.0,
            grav_dir: 1.0,
            mouse_text_color: 255,
            swing: 0.0,
            use_style: 1,
            item_rotation: 0.0,
            swing_anim_ticks: 0.0,
            swing_max_ticks: 1.0,
            use_animation: 0,
            item_type: 24,
            item_uv: None,
            item_size: [16.0, 16.0],
            item_scale: 1.0,
            light: [1.0, 1.0, 1.0],
            light_bright: [1.0, 1.0, 1.0],
            light_head: [1.0, 1.0, 1.0],
            light_legs: [1.0, 1.0, 1.0],
            light_head_bright: [1.0, 1.0, 1.0],
            light_eyebrella: [1.0, 1.0, 1.0],
            female: false,
            owned_projectile_902: 0,
            head_rotation: 0.0,
            frozen: false,
            wet: false,
            held_no_wet: false,
            just_dropped_an_item: false,
            can_visually_hold: true,
            hair_dye: 0,
            skin_dye: 0,
            back: -1,
            backpack: -1,
            tail: -1,
            front_acc: -1,
            waist: -1,
            shoe_acc: -1,
            balloon: -1,
            balloon_front: -1,
            has_floating_tube: false,
            has_unicorn_horn: false,
            has_angel_halo: false,
            hand_on: -1,
            hand_off: -1,
            c_back: 0,
            c_backpack: 0,
            c_tail: 0,
            c_front: 0,
            c_waist: 0,
            c_shoe: 0,
            c_flame_waker: 0,
            c_balloon: 0,
            c_balloon_front: 0,
            c_floating_tube: 0,
            c_unicorn_horn: 0,
            c_angel_halo: 0,
            c_carpet: 0,
            c_portable_stool: 0,
            c_hand_on: 0,
            c_hand_off: 0,
            c_face: 0,
            c_face_head: 0,
            c_face_flower: 0,
            c_beard: 0,
            ess_scale: 1.0,
            disco: [1.0, 0.0, 0.0],
            stealth: 1.0,
            shroomite_stealth: false,
            set_vortex: false,
            local_misc_counter: 0,
            using_biome_torches: false,
            drawn_kind: 0,
            is_display_doll_or_inanimate: false,
            hand_position_override: None,
            selected_drawn_projectile: None,
            head_armor: -1,
            invis: false,
            body_armor: -1,
            leg_armor: -1,
            wears_robe: false,
            drawing_football: false,
            neck: -1,
            face: -1,
            face_head: -1,
            face_flower: -1,
            beard: -1,
            c_neck: 0,
            c_wings: 0,
            front_arm: CompositeArmState::DISABLED,
            back_arm: CompositeArmState::DISABLED,
            mount: None,
            petting_mount: false,
            mount_fishron_special_counter: 0.0,
            current_liquid_color: [0, 0, 0, 0],
            c_head: 0,
            c_body: 0,
            c_legs: 0,
            c_mount: 0,
            c_minecart: 0,
            sitting: false,
            seat_y_offset: 0,
            sleeping: false,
            full_rotation: 0.0,
            hair_color: HAIR,
            hair_style: 0,
            wings: 0,
            wing_frame: 0,
            wing_animated: false,
            dead: false,
            skin_color: SKIN,
            shirt_color: SHIRT,
            under_shirt_color: UNDER_SHIRT,
            pants_color: PANTS,
            shoe_color: SHOES,
            eye_color: EYES,
            beetle_orbs: 0,
            beetle_frame: 0,
            beetle_pos: [[0.0; 2]; 3],
            beetle_vel: [[0.0; 2]; 3],
            beetle_set: false,
            shield: -1,
            shield_raised: false,
            shield_parry_time_left: 0,
            global_time: 0.0,
            cart_mounted: false,
            happy_fun_torch_time: false,
            held_create_tile: -1,
            shadow: 0.0,
            misc_counter: 0,
            rabbit_order_frame: 0,
            baby_bird: false,
            hat_stacks_4955: 0,
            hat_stacks_205: 0,
            hat_stacks_5004: 0,
            velocity_y: 0.0,
            velocity_x: 0.0,
            advanced_shadow_pos: [[0.0; 2]; 31],
            advanced_shadow_count: 0,
            mounted_center: [0.0, 0.0],
            grappling: false,
            carpet_frame: -1,
            portable_stool: false,
            set_forbidden: false,
            forbidden_cooldown_locked: false,
            electrified: false,
            webbed: false,
            shimmering: false,
            ice_barrier: false,
            ice_barrier_frame: 0,
            eyebrella_cloud: false,
            pulley: false,
            pulley_dir: 0,
            pulley_frame: 0,
            solar_shields: 0,
            solar_shield_pos: [[0.0; 2]; 3],
            face_mask: -1,
            c_face_mask: 0,
            coat: -1,
            c_coat: 0,
            c_shield: 0,
            skin_variant: 0,
            owned_large_gems: 0,
            first_fractal_after_image: false,
            first_fractal_after_image_opacity: 1.0,
            eye_frame: 0,
            tv_screen: 3,
            body_rotation: 0.0,
            social_ghost: false,
            yoraiz0r_darkness: false,
            position: [90.0, 190.0],
            player_size: [20.0, 42.0],
            wind_for_visuals: 0.0,
            wind_in_place: false,
            mount_beams: [(-1, -1); 8],
            mount_pirate_frame: 0,
        }
    }

    /// Bug 29 — the armor item ids resolve to the vanilla sheet slots. The
    /// Ebonwood trio (730/731/732, `itemdata.rs`) maps to head 53 / body 33 /
    /// legs 32, i.e. `Armor_Head_53` / `Armor/Armor_33` / `Armor_Legs_32`
    /// (`AssetInitializer.cs:163-186`, file number == slot). The draw then
    /// indexes `PlayerAssets::armor_*` by those slots
    /// (`body_layers`/`arm_stack`); before the fix the arrays only had slots
    /// 1..4, so the clothing was suppressed with no sheet to draw.
    #[test]
    fn bug29_armor_item_ids_resolve_to_the_sheet_slots() {
        assert_eq!(crate::registry::get(730).unwrap().head_slot, 53);
        assert_eq!(crate::registry::get(731).unwrap().body_slot, 33);
        assert_eq!(crate::registry::get(732).unwrap().leg_slot, 32);
        // And the copper/iron/silver/gold family keeps its 1..4 slots.
        assert_eq!(crate::registry::get(89).unwrap().head_slot, 1);
        assert_eq!(crate::registry::get(92).unwrap().head_slot, 4);
    }

    /// BUG-18 — the vanity/social armor column (slots 10/11/12) overrides
    /// the drawn trio per body part (`PlayerFrame`, `Player.cs:36103-36105`):
    /// `Player.head = GetEffectiveArmor(10).headSlot >= 0 ? 10 : 0`, etc.
    /// Equipping only the social set must still draw a fully clothed player
    /// (the pre-fix path read slots 0..2 alone and drew the naked skin).
    #[test]
    fn bug18_the_vanity_armor_column_overrides_the_drawn_set() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        // Functional copper set: items 89/80/76 → sheet slots 1/1/1.
        p.equipped[0] = 89;
        p.equipped[1] = 80;
        p.equipped[2] = 76;
        assert_eq!(visible_armor_kinds(&p, [89, 80, 76]), [89, 80, 76]);
        // Social Ebonwood set: 730/731/732 → head 53 / body 33 / legs 32.
        p.equipped[10] = 730;
        p.equipped[11] = 731;
        p.equipped[12] = 732;
        assert_eq!(
            visible_armor_kinds(&p, [89, 80, 76]),
            [730, 731, 732],
            "the cosmetic column wins the visual layers"
        );
        // Strip the functional set: the social set still clothes the player.
        p.equipped[0] = 0;
        p.equipped[1] = 0;
        p.equipped[2] = 0;
        assert_eq!(
            visible_armor_kinds(&p, [0, 0, 0]),
            [730, 731, 732],
            "an empty main set must not draw the character naked"
        );
        // Per-part fallback: an empty social head keeps the functional head.
        p.equipped[10] = 0;
        p.equipped[0] = 89;
        assert_eq!(visible_armor_kinds(&p, [89, 0, 0]), [89, 731, 732]);
        // A non-armor item in a social slot has slot id -1 → fallback too.
        p.equipped[11] = 2; // Dirt Block: bodySlot -1
        assert_eq!(visible_armor_kinds(&p, [89, 80, 0]), [89, 80, 732]);
    }

    /// c13276 — `Player.cs:36233-36270`: the werewolf (38/21/20) and merman
    /// (39/22/21) looks override the effective armor trio.
    #[test]
    fn c13276_werewolf_and_merman_looks_override_the_armor_trio() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        assert_eq!(transformed_armor_slots(&p, [1, 1, 1]), [1, 1, 1]);
        p.were_wolf = true;
        assert_eq!(transformed_armor_slots(&p, [1, 1, 1]), [38, 21, 20]);
        p.hide_wolf = true;
        assert_eq!(transformed_armor_slots(&p, [1, 1, 1]), [1, 1, 1]);
        p.hide_wolf = false;
        p.were_wolf = false;
        p.merman = true;
        assert_eq!(transformed_armor_slots(&p, [1, 1, 1]), [39, 22, 21]);
        p.hide_merman = true;
        assert_eq!(transformed_armor_slots(&p, [1, 1, 1]), [1, 1, 1]);
    }

    /// A16-p01-2 — `Player.cs:9658`/`:9674-9696` + `:37101-37116`: the
    /// `cShieldFallback` dye. A HIDDEN functional shield seeds the fallback
    /// and the eocDash / raised arms hand its dye to the shield slot the
    /// visible pass never reached; a visible shield keeps its own dye.
    #[test]
    fn a16_p01_2_the_hidden_shield_dye_falls_back_while_dashing() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        // Ankh Shield (1613 → `ArmorIDs.Shield` slot 4), hidden, slot 3.
        assert_eq!(crate::registry::get(1613).unwrap().shield_slot, 4);
        p.equipped[3] = 1613;
        p.dye_slots[3] = 1037; // Red Dye — a registered shader
        p.hide_visible_accessory[3] = true;
        let idle = visible_accessory_slots(&p);
        assert_eq!(idle.shield, -1, "a hidden shield has no visible slot");
        assert_eq!(idle.c_shield, 0, "no fallback outside the dash/raise poses");
        let want = crate::dye::shader_id_for(1037);
        assert_ne!(want, 0, "the fixture dye must resolve to a shader");
        // `:37101`: the Shield-of-Cthulhu dash.
        p.eoc_dash = 10;
        assert_eq!(visible_accessory_slots(&p).c_shield, want);
        // `:37109`: the raised guard.
        p.eoc_dash = 0;
        p.shield_raised = true;
        assert_eq!(visible_accessory_slots(&p).c_shield, want);
        // Un-hiding the slot restores the visible path (its own dye again).
        p.hide_visible_accessory[3] = false;
        let shown = visible_accessory_slots(&p);
        assert_eq!(shown.shield, 4);
        assert_eq!(shown.c_shield, want);
    }

    /// The same fixture with a full armor set in slot 1 (copper).
    fn armored() -> (PlayerAssets, PlayerCompositeState) {
        let tex = || Some(sheet());
        // Slot 1 = the copper/iron/silver/gold family (the only slots the
        // armor tests need); the production asset set covers every slot.
        let armor = || vec![None, tex()];
        (
            PlayerAssets {
                armor_head: armor(),
                armor_body: armor(),
                armor_legs: armor(),
                ..fixture()
            },
            PlayerCompositeState {
                head_armor: 1,
                body_armor: 1,
                leg_armor: 1,
                ..state()
            },
        )
    }

    fn parts(sprites: &[LayerSprite]) -> Vec<PlayerPart> {
        sprites.iter().map(|s| s.part).collect()
    }

    #[test]
    fn test_dw_2_1_builders_are_render_free() {
        // The builders are exercised here directly: no `SpriteRenderer` in the
        // signature, no GPU state — the proof is the call itself.
        let s = state();
        let a = fixture();
        assert!(!body_layers(&s, &a).is_empty());
        assert!(!front_arm_layers(&s, &a).is_empty());
        assert!(assemble_layers(&s, &a).len() >= 18);
    }

    #[test]
    fn test_equip_1_armor_layers_replace_the_skin_pieces() {
        // A full early-metal set: the composite torso/back-shoulder/back-arm
        // pieces replace the shirt and sleeve (`PlayerDrawLayers.cs:1298-1320,
        // 1952-1958`), the helmet replaces the hair (`:2512`), the leg armor
        // replaces the pants (`:1498`). Armor always draws over its skin.
        let (a, s) = armored();
        let body = body_layers(&s, &a);
        let idx = |p: PlayerPart| body.iter().position(|sp| sp.part == p);
        assert!(parts(&body).contains(&PlayerPart::ArmorTorso));
        assert!(parts(&body).contains(&PlayerPart::BackShoulderArmor));
        assert!(parts(&body).contains(&PlayerPart::BackArmArmor));
        assert!(parts(&body).contains(&PlayerPart::Helmet));
        assert!(!parts(&body).contains(&PlayerPart::Shirt));
        assert!(!parts(&body).contains(&PlayerPart::BackSleeve));
        assert!(!parts(&body).contains(&PlayerPart::Hair));
        // Armor over skin: torso, then back shoulder, then back arm.
        assert!(idx(PlayerPart::TorsoSkin) < idx(PlayerPart::ArmorTorso));
        assert!(idx(PlayerPart::BackArmSkin) < idx(PlayerPart::BackArmArmor));
        let arms = front_arm_layers(&s, &a);
        assert!(parts(&arms).contains(&PlayerPart::FrontArmArmor));
        assert!(parts(&arms).contains(&PlayerPart::FrontShoulderArmor));
        assert!(!parts(&arms).contains(&PlayerPart::FrontShirt));
        assert!(!parts(&arms).contains(&PlayerPart::FrontSleeve));
        // The unarmored builders keep the vanilla no-armor set.
        let plain = body_layers(&state(), &fixture());
        assert!(parts(&plain).contains(&PlayerPart::Shirt));
        assert!(parts(&plain).contains(&PlayerPart::Hair));
        assert!(!parts(&plain).contains(&PlayerPart::Helmet));
    }

    /// BUG-8 look lane — the `.plr` appearance colours (`Player.cs:2554-2566`)
    /// now ride the composite/legacy builders: `colorBodySkin`/`colorShirt`/
    /// `colorUnderShirt`/`colorPants`/`colorShoes`/`colorEye` are the live
    /// fields, not the old fixed SKIN/SHIRT/... palette. With full-white
    /// light the sprite colour IS the state tint (`tint` is the multiply).
    #[test]
    fn the_layer_tints_follow_the_player_colors() {
        let mut s = state();
        s.skin_color = [0.11, 0.22, 0.33];
        s.shirt_color = [0.44, 0.55, 0.66];
        s.under_shirt_color = [0.21, 0.31, 0.41];
        s.pants_color = [0.77, 0.88, 0.99];
        s.shoe_color = [0.12, 0.23, 0.34];
        s.eye_color = [0.45, 0.56, 0.67];
        let body = body_layers(&s, &fixture());
        let color = |p: PlayerPart| body.iter().find(|l| l.part == p).unwrap().color;
        let close = |a: [f32; 4], b: [f32; 3]| {
            (a[0] - b[0]).abs() < 1e-6
                && (a[1] - b[1]).abs() < 1e-6
                && (a[2] - b[2]).abs() < 1e-6
                && (a[3] - 1.0).abs() < 1e-6
        };
        assert!(close(color(PlayerPart::TorsoSkin), s.skin_color));
        assert!(close(color(PlayerPart::LegsSkin), s.skin_color));
        assert!(close(color(PlayerPart::Head), s.skin_color));
        assert!(close(color(PlayerPart::Shirt), s.shirt_color));
        assert!(close(color(PlayerPart::Pants), s.pants_color));
        assert!(close(color(PlayerPart::Shoes), s.shoe_color));
        assert!(close(color(PlayerPart::Eyes), s.eye_color));
        assert!(close(color(PlayerPart::BackUnderArm), s.under_shirt_color));
    }

    /// `Player.hair` selects `TextureAssets.PlayerHair[hair]`
    /// (`AssetInitializer.cs:155-158`, file `Player_Hair_{hair+1}`): a live
    /// hairstyle index chooses that strip; an empty slot falls back to the
    /// style-0/default `a.hair`.
    #[test]
    fn the_hair_layer_uses_the_live_hair_style() {
        let mut a = fixture();
        let style7 = BgTex {
            uv: [0.5, 0.0, 0.6, 1.0],
            w: 40.0,
            h: 784.0,
        };
        a.hair_styles = vec![None; 8];
        a.hair_styles[7] = Some(style7);
        let mut s = state();
        s.hair_style = 7;
        let body = body_layers(&s, &a);
        let hair = body.iter().find(|l| l.part == PlayerPart::Hair).unwrap();
        assert_eq!(hair.uv, hair_uv(&style7, s.body_frame));
        // No sheet at the requested index → the default `a.hair` strip.
        s.hair_style = 3;
        let body = body_layers(&s, &a);
        let hair = body.iter().find(|l| l.part == PlayerPart::Hair).unwrap();
        let default = a.hair.as_ref().unwrap();
        assert_eq!(hair.uv, hair_uv(default, s.body_frame));
    }

    /// W4-f41 final sweep — the player-worn Party Hat (head 195, item 3732
    /// `headSlot = 195`, `Item.cs:28015-28019`): `GetHairSettings` puts 195
    /// in the `hatHair` set (`Player.cs:16880/16902`), so the ALT hair strip
    /// draws UNDER the hat (`PlayerDrawLayers.cs:2104-2109`) and the hat
    /// takes the normal-hat 52-px crop over it (`:2254-2281`) — unlike the
    /// metal helmets, the hair is NOT suppressed. The `!invis` gate drops
    /// the hair (`:2104`), the hat itself stays. The dye rides cHead
    /// (`:2280`).
    #[test]
    fn w4_f41_the_party_hat_draws_the_alt_hair_under_it() {
        let a = fixture();
        let mut s = state();
        s.head_armor = 195;
        let body = body_layers(&s, &a);
        let hair = body.iter().position(|sp| sp.part == PlayerPart::Hair);
        let helmet = body.iter().position(|sp| sp.part == PlayerPart::Helmet);
        assert!(hair.is_some(), "hatHair draws the hair (the ALT strip)");
        assert!(helmet.is_some(), "the hat draws over it");
        assert!(hair.unwrap() < helmet.unwrap(), "hair under the hat");
        // The hair keeps its 40x54 crop, the hat the 40x52 normal-hat crop.
        assert_eq!(body[hair.unwrap()].size, [40.0, 54.0]);
        assert_eq!(body[helmet.unwrap()].size, [40.0, 52.0]);
        // The hat's UV comes from the party_hat sheet, not armor_head[195]
        // (the fixture's armor vec is empty — the dedicated field).
        assert!(a.armor_head.get(195).is_none());
        // Invisibility drops the hair, keeps the hat (`:2104`'s !invis).
        s.invis = true;
        let invis = body_layers(&s, &a);
        assert!(!parts(&invis).contains(&PlayerPart::Hair));
        assert!(parts(&invis).contains(&PlayerPart::Helmet));
        // The dye cache: the hat takes cHead like every helmet.
        s.invis = false;
        s.c_head = 7;
        for l in assemble_layers(&s, &a) {
            if l.part == PlayerPart::Helmet {
                assert_eq!(l.dye, 7, "the hat rides cHead (:2280)");
            }
        }
        // The metal helmet keeps the suppression contract (no hair).
        let (a2, s2) = armored();
        assert!(!parts(&body_layers(&s2, &a2)).contains(&PlayerPart::Hair));
    }

    #[test]
    fn w4_d6_the_spectre_hood_and_mask_swap_the_helmet_sheet() {
        // W4-d6 residual 6 — `PlayerDrawLayers.cs:2267`:
        // `TextureAssets.ArmorHead[drawPlayer.head]` — the Hood (item
        // 1503, head slot 101) and the Mask (item 2189, slot 156) each
        // draw their OWN sheet through the normal-hat branch; the
        // registry's head_slot rows (`itemdata.rs`, generated from
        // `Item.cs`'s equipType/equipSlot) carry the swap. Both ids sit
        // in NEITHER GetHairSettings list (`Player.cs:16791-16904`) —
        // the hair stays suppressed like the 1..4 metal hats.
        assert_eq!(crate::registry::get(1503).unwrap().head_slot, 101);
        assert_eq!(crate::registry::get(2189).unwrap().head_slot, 156);
        let hood = BgTex { uv: [0.0, 0.0, 0.5, 1.0], w: 40.0, h: 1120.0 };
        let mask = BgTex { uv: [0.5, 0.0, 1.0, 1.0], w: 40.0, h: 1120.0 };
        let a = PlayerAssets {
            armor_head: vec![None, Some(sheet()), Some(sheet()), Some(sheet()), Some(sheet())],
            armor_head_spectre_hood: Some(hood),
            armor_head_spectre_mask: Some(mask),
            ..fixture()
        };
        let helmet = |slot: i16| {
            let s = PlayerCompositeState { head_armor: slot, ..state() };
            body_layers(&s, &a)
                .into_iter()
                .find(|sp| sp.part == PlayerPart::Helmet)
        };
        let h = helmet(101).expect("the hood draws");
        assert_eq!(h.uv, flip_uv(helmet_uv(&hood, 0), false), "the 101 sheet");
        let m = helmet(156).expect("the mask draws");
        assert_eq!(m.uv, flip_uv(helmet_uv(&mask, 0), false), "the 156 sheet");
        assert_ne!(h.uv, m.uv, "the swap changes the pixels");
        // The hair stays suppressed under both (the normal-hat branch).
        for slot in [101, 156] {
            let s = PlayerCompositeState { head_armor: slot, ..state() };
            assert!(!parts(&body_layers(&s, &a)).contains(&PlayerPart::Hair));
        }
        // A slot inside the `armor_head` table is looked up from it, while a
        // slot beyond its end is skipped by the bounds guard.
        assert!(
            helmet(1).is_some(),
            "the control slot 1 is looked up in armor_head"
        );
        assert!(helmet(66).is_none(), "slot 66 is beyond the armor_head table");
        let bare = PlayerAssets { armor_head_spectre_hood: None, ..fixture() };
        let s = PlayerCompositeState { head_armor: 101, ..state() };
        assert!(
            !parts(&body_layers(&s, &bare)).contains(&PlayerPart::Helmet),
            "a missing sheet skips the draw"
        );
    }

    #[test]
    fn s1_g_15_the_back_arm_keeps_the_under_skin_layer_under_a_chest_armor() {
        // `PlayerDrawLayers.cs:1338/1392`: the `Players[5]` under-skin layer
        // is drawn on the ARMOR path too - the `flag2 && missingArm` block
        // paints it behind the arm skin, and `missingArm` is true for every
        // body id but 83 (`PlayerDrawSet.cs:377-384`). The pre-fix draw
        // skipped it under armor, so the armor's under-arm art showed through
        // where the vanilla paints the skin.
        let (a, s) = armored();
        let body = body_layers(&s, &a);
        let idx = |p: PlayerPart| body.iter().position(|sp| sp.part == p);
        assert!(parts(&body).contains(&PlayerPart::BackUnder));
        assert!(idx(PlayerPart::BackArmSkin) < idx(PlayerPart::BackUnder));
        assert!(idx(PlayerPart::BackUnder) < idx(PlayerPart::BackShoulderArmor));
        assert!(idx(PlayerPart::BackShoulderArmor) < idx(PlayerPart::BackArmArmor));
        // The under-shirt sleeve and the shirt sleeve stay armor-only skips
        // (`PlayerDrawLayers.cs:1355-1360`, the `!flag3` block).
        assert!(!parts(&body).contains(&PlayerPart::BackUnderArm));
        assert!(!parts(&body).contains(&PlayerPart::BackSleeve));
    }

    #[test]
    fn s1_g_15_the_front_shoulder_skin_drops_under_a_chest_armor() {
        // `DrawPlayer_28_ArmOverItemComposite`'s armor branch
        // (`PlayerDrawLayers.cs:3600-3661`) paints the skin arm at the ARM
        // frame (`:3611`) and the armor pieces; the shoulder-frame skin
        // (`Players[7]` at `compFrontShoulderFrame`) only exists in the
        // no-armor branch (`:3670`). The pre-fix draw kept it, so a bare
        // shoulder stripe showed through the armor.
        let (a, s) = armored();
        let arms = front_arm_layers(&s, &a);
        assert!(!parts(&arms).contains(&PlayerPart::FrontShoulderSkin));
        assert!(parts(&arms).contains(&PlayerPart::FrontArmSkin));
        let idx = |p: PlayerPart| arms.iter().position(|sp| sp.part == p);
        // Row 0 keeps `compShoulderOverFrontArm`: the C#'s `i` loop draws the
        // arm skin and then the armor arm (`i == num3 == 0`), and the armor
        // shoulder last (`i == num2 == 1`).
        assert!(idx(PlayerPart::FrontArmSkin) < idx(PlayerPart::FrontArmArmor));
        assert!(idx(PlayerPart::FrontArmArmor) < idx(PlayerPart::FrontShoulderArmor));
        // Row 1 clears it: the armor shoulder (`i == num2 == 0`) comes first.
        let s1 = PlayerCompositeState { body_frame: 1, ..s };
        let arms1 = front_arm_layers(&s1, &a);
        let idx1 = |p: PlayerPart| arms1.iter().position(|sp| sp.part == p);
        assert!(!parts(&arms1).contains(&PlayerPart::FrontShoulderSkin));
        assert!(idx1(PlayerPart::FrontShoulderArmor) < idx1(PlayerPart::FrontArmSkin));
        assert!(idx1(PlayerPart::FrontArmSkin) < idx1(PlayerPart::FrontArmArmor));
    }

    #[test]
    fn s1_g_15_the_shoulders_hide_on_the_falling_row_under_a_chest_armor() {
        // `PlayerDrawSet.cs:1933-1937` + `:1984-1987`: on body row 5 an armor
        // that does not show its shoulders while jumping raises
        // `hideCompositeShoulders`, and the vanilla then skips the shoulder
        // pieces (`PlayerDrawLayers.cs:1307` the back shoulder, `:3624` the
        // front one). None of the port's armor ids (1-4) is in
        // `showsShouldersWhileJumping` (`ID/ArmorIDs.cs:714`), so a worn
        // chest armor loses its shoulders on the falling row.
        assert!(hide_composite_shoulders(5, 1));
        assert!(!hide_composite_shoulders(0, 1));
        assert!(!hide_composite_shoulders(5, -1));
        // `PlayerDrawSet.cs:1939-1943`: `flag` starts true and is only set
        // from `showsShouldersWhileJumping` when `body > 0`, so body slot 0
        // keeps the flag and `case 5` (`:1990-1993`) does not hide shoulders.
        assert!(!hide_composite_shoulders(5, 0));
        let (a, s) = armored();
        let s5 = PlayerCompositeState { body_frame: 5, ..s };
        let body = body_layers(&s5, &a);
        assert!(!parts(&body).contains(&PlayerPart::BackShoulderArmor));
        assert!(parts(&body).contains(&PlayerPart::BackArmArmor));
        let arms = front_arm_layers(&s5, &a);
        assert!(!parts(&arms).contains(&PlayerPart::FrontShoulderArmor));
        assert!(parts(&arms).contains(&PlayerPart::FrontArmArmor));
    }

    #[test]
    fn test_dw_2_2_body_layer_order() {
        let s = state();
        let a = fixture();
        // `PlayerDrawLayers.cs:2022-2027`: a bare-chested player
        // (`usesCompositeTorso`) draws `Players[4]`/`Players[6]` at the
        // back-shoulder cell and again at the torso cell.
        assert_eq!(
            parts(&body_layers(&s, &a)),
            vec![
                PlayerPart::TorsoSkin,
                PlayerPart::LegsSkin,
                PlayerPart::BackArmSkin,
                PlayerPart::BackUnder,
                PlayerPart::BackUnderArm,
                PlayerPart::BackSleeve,
                PlayerPart::Pants,
                PlayerPart::Shoes,
                PlayerPart::TorsoUnderShirt,
                PlayerPart::Shirt,
                PlayerPart::TorsoUnderShirt,
                PlayerPart::Shirt,
                PlayerPart::Head,
                PlayerPart::EyeWhites,
                PlayerPart::Eyes,
                PlayerPart::Hair,
            ]
        );
    }

    /// W4-d115 wiring round — the Acc_Neck layer
    /// (`DrawPlayer_20_NeckAcc`, `PlayerDrawLayers.cs:2083-2091`): the
    /// gate is `0 < neck < 15`, the sprite draws the BODY frame at the
    /// torso anchor between the shirt torso and the head
    /// (`LegacyPlayerRenderer.cs:208-214`), tinted `colorArmorBody`
    /// (armor-white × light) and flipped with `playerEffect`; the dye
    /// rides `cNeck` (`apply_dye`).
    #[test]
    fn w4_d115_wiring_the_neck_layer_gates_and_slots_between_torso_and_head() {
        let mut a = fixture();
        a.acc_neck[2] = Some(sheet()); // the Cross Necklace's slot
        let mut s = state();
        // No neck: nothing draws (the :2028 gate).
        assert!(!parts(&body_layers(&s, &a)).contains(&PlayerPart::NeckAcc));
        s.neck = 2;
        let layers = body_layers(&s, &a);
        let ps = parts(&layers);
        let shirt = ps.iter().position(|p| *p == PlayerPart::Shirt).unwrap();
        let neck = ps.iter().position(|p| *p == PlayerPart::NeckAcc).unwrap();
        let head = ps.iter().position(|p| *p == PlayerPart::Head).unwrap();
        assert!(shirt < neck && neck < head, "20_NeckAcc sits 17_Torso < 20 < 21_Head");
        let layer = &layers[neck];
        // The torso anchor: the same box position as the shirt torso.
        let torso = &layers[shirt];
        assert_eq!(layer.pos, torso.pos, "the body-frame anchor (:2030)");
        assert_eq!(layer.size, [40.0, 56.0]);
        // colorArmorBody = the armor-white light tint (state light 1,1,1).
        assert_eq!(layer.color, [1.0, 1.0, 1.0, 1.0]);
        // The flip mirrors the UVs (playerEffect, :2030).
        s.facing = -1.0;
        let flipped = body_layers(&s, &a);
        let fl = &flipped[parts(&flipped).iter().position(|p| *p == PlayerPart::NeckAcc).unwrap()];
        assert!(fl.uv[0] > fl.uv[2], "the left-facing mirror");
        // Out-of-range slots never draw (the < Count gate).
        s.neck = 15;
        assert!(!parts(&body_layers(&s, &a)).contains(&PlayerPart::NeckAcc));
        s.neck = 0;
        assert!(!parts(&body_layers(&s, &a)).contains(&PlayerPart::NeckAcc));
        // The dye rides cNeck through apply_dye.
        s.neck = 2;
        s.c_neck = 7;
        let mut full = assemble_layers(&s, &a);
        let n = full.iter_mut().find(|l| l.part == PlayerPart::NeckAcc).unwrap();
        assert_eq!(n.dye, 7, "item.shader = drawinfo.cNeck (:2031)");
    }

    #[test]
    fn test_dw_2_3_arm_stacks() {
        let a = fixture();
        // Frame 0 keeps the default: arm stack, then shoulder over it. Each
        // stack is skin, `Players[8]`, sleeve, shirt (`:3661-3706`).
        let s0 = state();
        assert_eq!(
            parts(&front_arm_layers(&s0, &a)),
            vec![
                PlayerPart::FrontArmSkin,
                PlayerPart::FrontArmUnder,
                PlayerPart::FrontSleeve,
                PlayerPart::FrontShirt,
                PlayerPart::FrontShoulderSkin,
                PlayerPart::FrontShoulderUnder,
                PlayerPart::FrontShoulderSleeve,
                PlayerPart::FrontShoulderShirt,
            ]
        );
        // Frames 1/2/5 clear `compShoulderOverFrontArm`: shoulder first.
        let s1 = PlayerCompositeState {
            body_frame: 1,
            ..state()
        };
        assert_eq!(
            parts(&front_arm_layers(&s1, &a))[..4],
            [
                PlayerPart::FrontShoulderSkin,
                PlayerPart::FrontShoulderUnder,
                PlayerPart::FrontShoulderSleeve,
                PlayerPart::FrontShoulderShirt,
            ]
        );
    }

    #[test]
    fn test_dw_2_4_held_item_origins() {
        use std::f32::consts::FRAC_PI_2;
        let a = fixture();
        // Default useStyle 1 at the swing start (`swing = 1.0`,
        // `remaining = 1`): `itemRotation = (1 - 0.5) * (-1) * 3.5 - 0.3 =
        // -2.05` (`Player.cs:50858`); `itemLocation` start third for a 16x16
        // frame = `position - (8 - 6, -10)` = (100+20-2, 200+10+10) =
        // (118, 220) (`Player.cs:51423-51566`); grip origin `(0, 16)`
        // (`PlayerDrawLayers.cs:3161`).
        let mut s = state();
        s.swing = 1.0; // itemAnimation == itemAnimationMax: the swing start
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        let rotation = -2.05f32;
        let (sin, cos) = rotation.sin_cos();
        let expected = [118.0 + 16.0 * sin, 220.0 - 16.0 * cos];
        let item = &held_item_layers(&s)[0];
        assert!((item.pos[0] - expected[0]).abs() < 1e-4, "{:?}", item.pos);
        assert!((item.pos[1] - expected[1]).abs() < 1e-4, "{:?}", item.pos);
        assert!((item.rotation - rotation).abs() < 1e-5);

        // The gfxOffY ease rides the anchor (`PlayerDrawSet.cs:368`).
        let mut sg = s;
        sg.gfx_off_y = 5.0;
        let itemg = &held_item_layers(&sg)[0];
        assert!((itemg.pos[1] - (expected[1] + 5.0)).abs() < 1e-4);

        // useStyle 8: the throw's wind-up phase — the item's rotation is
        // `atan2(10, 10) + PI/4` (`Player.cs:51201`) and the draw takes the
        // quarter turn, `origin.Y = 2`, `origin.X += 2*dir`
        // (`PlayerDrawLayers.cs:3181-3188`); the anchor is the wind-up's
        // `MountedCenter + (num22 + PI/2).ToRotationVector2() * -2`.
        let mut s8 = s;
        s8.use_style = 8;
        // The wind-up gate compares the raw counters (`:51199`): anim at
        // useAnimation.
        s8.use_animation = 20;
        let item_rot8 = 10.0f32.atan2(10.0) + std::f32::consts::FRAC_PI_4;
        let num22 = item_rot8 - std::f32::consts::FRAC_PI_4
            + std::f32::consts::PI
            + FRAC_PI_2;
        let (sin8, cos8) = (num22 + FRAC_PI_2).sin_cos();
        let rotation8 = item_rot8 - FRAC_PI_2;
        // `Player.cs:51222` floors the whole `MountedCenter + vector5`; the
        // draw then subtracts origin (2,2) (`PlayerDrawLayers.cs:3188-3189`).
        let expected8 = [
            (120.0 - cos8 * 2.0).floor() - 2.0,
            (231.0 - sin8 * 2.0).floor() - 2.0,
        ];
        let item8 = &held_item_layers(&s8)[0];
        assert!((item8.rotation - rotation8).abs() < 1e-5);
        assert!((item8.pos[0] - expected8[0]).abs() < 1e-4);
        assert!((item8.pos[1] - expected8[1]).abs() < 1e-4);

        // useStyle 9: the bow hold `(0.5, 0.4)` of the frame
        // (useStyle 9 hold: `PlayerDrawLayers.cs:3274-3285`); the rotation is the
        // style's own - at the swing start `lerpValue = 0`, so
        // `itemRotation = 0.7 * direction`
        // (`Player.cs:50888`), not the useStyle-1 sweep.
        let mut s9 = s;
        s9.use_style = 9;
        let item9 = &held_item_layers(&s9)[0];
        assert!((item9.rotation - 0.7).abs() < 1e-5);

        // Facing left mirrors the item UVs and puts the pivot on the drawn
        // sprite's bottom-left (`origin.x -> width - origin.x`).
        let mut sl = s;
        sl.facing = -1.0;
        let iteml = &held_item_layers(&sl)[0];
        assert!(
            iteml.uv[0] > iteml.uv[2],
            "mirrored item quad {:?}",
            iteml.uv
        );

        // The slot: the item sits between the body (last part Hair) and the
        // front arm (`LegacyPlayerRenderer.cs:237-239`).
        let all = parts(&assemble_layers(&s, &a));
        let hair = all.iter().position(|p| *p == PlayerPart::Hair).unwrap();
        assert_eq!(all[hair + 1], PlayerPart::HeldItem);
        assert_eq!(all[hair + 2], PlayerPart::FrontArmSkin);
    }

    /// A09-0163 — `PlayerDrawLayers.cs:3540-3586`: an `Item.flame` held item
    /// emits its `ItemFlame_<id>` copies after the base sprite — 7 by default
    /// (100,100,100,0), 3 for 4952 (50,50,50,0), 5322 shifted by -2*dir with
    /// alpha 150, 3045 tinted by `Main.DiscoR/G/B` (A 0). The port zeroes
    /// `itemFlamePos`, so every copy shares the base anchor.
    #[test]
    fn a09_0163_held_item_flame_pass_emits_item_flame_copies() {
        let mut a = fixture();
        let flame_sheet = BgTex { uv: [0.0, 0.0, 0.01, 0.01], w: 16.0, h: 16.0 };
        for id in [8u16, 4952, 5322, 3045] {
            a.item_flames.insert(id, flame_sheet);
        }
        let mut s = state();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_type = 8; // Torch: Item.flame = true
        s.disco = [1.0, 0.5, 0.25];
        // Without a bound ItemFlame sheet only the base sprite is emitted.
        let base = held_item_layers_with(&s, &fixture());
        assert_eq!(base.len(), 1, "no flame sheet -> no flame copies");
        let out = held_item_layers_with(&s, &a);
        assert_eq!(out.len(), 8, "base + 7 ItemFlame copies");
        for l in &out[1..] {
            assert_eq!(l.pos, out[0].pos, "zeroed itemFlamePos sits on the anchor");
            assert_eq!(l.uv, [0.0, 0.0, 0.01, 0.01]);
            let want = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 0.0];
            assert!(
                l.color.iter().zip(want).all(|(c, w)| (c - w).abs() < 1e-6),
                "{:?}",
                l.color
            );
        }
        // 4952: num19 = 3, color (50,50,50,0).
        s.item_type = 4952;
        let out = held_item_layers_with(&s, &a);
        assert_eq!(out.len(), 4, "base + 3 copies (num19 = 3)");
        let c = out[1].color;
        let q = 50.0 / 255.0;
        assert!(
            (c[0] - q).abs() < 1e-6 && c[1] == c[0] && c[2] == c[0] && c[3] == 0.0,
            "{c:?}"
        );
        // 5322: color (100,100,100,150), x shifted by -2*dir.
        s.item_type = 5322;
        let out = held_item_layers_with(&s, &a);
        assert_eq!(out.len(), 8);
        assert!((out[1].color[3] - 150.0 / 255.0).abs() < 1e-6);
        assert!(
            (out[1].pos[0] - (out[0].pos[0] - 2.0)).abs() < 1e-4,
            "{:?} vs {:?}",
            out[1].pos,
            out[0].pos
        );
        assert_eq!(out[1].pos[1], out[0].pos[1]);
        // 3045: Main.DiscoR/G/B = byte-truncated s.disco * 255, A = 0.
        s.item_type = 3045;
        let out = held_item_layers_with(&s, &a);
        assert_eq!(out.len(), 8);
        let c = out[1].color;
        assert!(
            (c[0] - 1.0).abs() < 1e-6
                && (c[1] - 127.0 / 255.0).abs() < 1e-6
                && (c[2] - 63.0 / 255.0).abs() < 1e-6
                && c[3] == 0.0,
            "{c:?}"
        );
    }

    /// `DrawPlayer_27_HeldItem`'s useStyle-5 generic arm
    /// (`PlayerDrawLayers.cs:3342-3350` + `Main.DrawPlayerItemPos`
    /// `Main.cs:3473-3815`): the bow's grip is `frame.Size()/2` (num 10,
    /// `y = h/2`) and the origin is `(-num9, h/2)` (mirrored `(w+num9,
    /// h/2)` facing left), NOT the old `(0, h)` bottom corner. For a Copper
    /// Bow (3504, 12x28) at the state() frame: `ItemLocation =
    /// (position.X+10-2, MountedCenter.Y-14) = (118, 217)`, the grip adds
    /// `(0, 14)` and the origin `(-10, 14)` puts the sprite's top-left at
    /// `(128, 217)` - centred on the mounted centre, not 28 px above it.
    #[test]
    fn use_style_5_bow_grip_centres_the_sprite_on_the_mount_centre() {
        let mut s = state();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.use_style = 5;
        s.item_type = 3504; // Copper Bow
        s.item_size = [12.0, 28.0];
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        let bow = &held_item_layers(&s)[0];
        assert!((bow.pos[0] - 128.0).abs() < 1e-4, "{:?}", bow.pos);
        assert!((bow.pos[1] - 217.0).abs() < 1e-4, "{:?}", bow.pos);
        assert_eq!(bow.size, [12.0, 28.0]);
        // Facing left: ItemLocation.X = 122, origin (w+10, h/2) = (22, 14).
        let mut sl = s;
        sl.facing = -1.0;
        let bowl = &held_item_layers(&sl)[0];
        assert!((bowl.pos[0] - 100.0).abs() < 1e-4, "{:?}", bowl.pos);
        assert!((bowl.pos[1] - 217.0).abs() < 1e-4, "{:?}", bowl.pos);
        // The sprite is vertically centred on MountedCenter.Y (231), the
        // playtest "floating bow" symptom (the old bottom origin put it at
        // y = 203).
        assert!(
            (bow.pos[1] + 14.0 - 231.0).abs() < 1e-4,
            "grip at the mounted centre"
        );
    }

    #[test]
    fn rest_hold_anchors_the_torch_at_the_hand() {
        // `Player.cs:50971-51168` (holdStyle == 1): the generic anchor is
        // `position.X + width/2 + (frame.W/2 + 2) * direction`,
        // `position.Y + 24`, with `itemRotation = 0`. A 20x28 torch facing
        // right: anchor = (100+20+12, 200+10+24) = (132, 234); the grip
        // origin `(0, 28)` puts the quad's bottom-left at the anchor.
        let mut s = state();
        s.swing = 0.0;
        s.hold_style = 1;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [20.0, 28.0];
        let item = &held_item_layers(&s)[0];
        assert!((item.pos[0] - 132.0).abs() < 1e-4, "{:?}", item.pos);
        assert!(
            (item.pos[1] - (234.0 - 28.0)).abs() < 1e-4,
            "{:?}",
            item.pos
        );
        assert_eq!(item.rotation, 0.0);
        // Facing left mirrors the UVs and the quad spans left of the anchor.
        let mut sl = s;
        sl.facing = -1.0;
        let iteml = &held_item_layers(&sl)[0];
        assert!(iteml.uv[0] > iteml.uv[2]);
        assert!(
            (iteml.pos[0] - (100.0 + 20.0 - 12.0 - 20.0)).abs() < 1e-4,
            "{:?}",
            iteml.pos
        );
        // Without holdStyle the hand is empty at rest.
        let mut sn = state();
        sn.swing = 0.0;
        sn.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        assert!(held_item_layers(&sn).is_empty());
    }

    #[test]
    fn w4_f33_the_torch_god_event_hides_the_resting_torch_sprite() {
        // `PlayerDrawLayers.cs:3194` — `happyFunTorchTime && createTile == 4
        // && itemAnimation == 0`: during the event a held torch at rest
        // draws nothing; the swing keeps the sprite, and a non-torch item
        // is unaffected.
        let mut s = state();
        s.swing = 0.0; // at rest (itemAnimation == 0)
        s.hold_style = 1;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [20.0, 28.0];
        s.held_create_tile = 4; // a torch
        // Baseline: the resting torch draws.
        assert_eq!(held_item_layers(&s).len(), 1);
        // The event runs → the sprite hides.
        s.happy_fun_torch_time = true;
        assert!(held_item_layers(&s).is_empty());
        // Mid-swing (itemAnimation > 0) the sprite stays even in the event.
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        assert_eq!(held_item_layers(&s).len(), 1);
        // A non-torch item (createTile != 4) is unaffected at rest.
        s.swing = 0.0;
        s.held_create_tile = -1;
        assert_eq!(held_item_layers(&s).len(), 1);
    }

    #[test]
    fn test_dye_follows_the_c_cache() {
        // `apply_dye` stamps the `DrawData.shader` sources: the helmet takes
        // cHead, the composite torso/shoulder/arm armor cBody, the armor legs
        // cLegs and the mount strips cMount; skin/shirt/held-item pieces stay
        // plain (the C# skin passes `shader = 0`, `PlayerDrawLayers.cs:1504`).
        let tex = || Some(sheet());
        let armor = || vec![None, tex()];
        let a = PlayerAssets {
            armor_head: armor(),
            armor_body: armor(),
            armor_legs: armor(),
            ..fixture()
        };
        let mut s = state();
        s.head_armor = 1;
        s.body_armor = 1;
        s.leg_armor = 1;
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            player_offset: 0,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.c_head = 7;
        s.c_body = 5;
        s.c_legs = 3;
        s.c_mount = 9;
        for l in assemble_layers(&s, &a) {
            let expected = match l.part {
                PlayerPart::Helmet => 7,
                PlayerPart::ArmorTorso
                | PlayerPart::BackShoulderArmor
                | PlayerPart::BackArmArmor
                | PlayerPart::FrontArmArmor
                | PlayerPart::FrontShoulderArmor => 5,
                PlayerPart::Pants => 3,
                PlayerPart::Mount => 9,
                _ => 0,
            };
            assert_eq!(l.dye, expected, "part {:?}", l.part);
        }
        // Zero cache → the plain path everywhere (DW-3.3's pixel identity).
        let mut plain = state();
        plain.head_armor = 1;
        plain.body_armor = 1;
        plain.leg_armor = 1;
        for l in assemble_layers(&plain, &a) {
            assert_eq!(l.dye, 0, "part {:?}", l.part);
        }
    }

    /// F6-6 - `PlayerDrawSet.cs:2043-2048`: a female player's torso and both
    /// shoulder composite cells shift two rows down; the arm cells do not.
    #[test]
    fn f6_6_female_shifts_the_torso_and_both_shoulders_two_rows() {
        let (a, s) = armored();
        let male = body_layers(&s, &a);
        let mut sf = s;
        sf.female = true;
        let female = body_layers(&sf, &a);
        let uv1 = |v: &[LayerSprite], p: PlayerPart| {
            v.iter().find(|l| l.part == p).unwrap().uv[1]
        };
        // 4-row sheets: row 0 v=0, row 2 v=0.5; back shoulder row 1 -> 1.25?
        // (row 3 of 4 = 0.75).
        assert!((uv1(&male, PlayerPart::TorsoSkin) - 0.0).abs() < 1e-6);
        assert!((uv1(&female, PlayerPart::TorsoSkin) - 0.5).abs() < 1e-6);
        assert!((uv1(&male, PlayerPart::BackShoulderArmor) - 0.25).abs() < 1e-6);
        assert!((uv1(&female, PlayerPart::BackShoulderArmor) - 0.75).abs() < 1e-6);
        // The front shoulder armour: (0,1) -> (0,3) on a 4-row sheet.
        let male_arms = front_arm_layers(&s, &a);
        let female_arms = front_arm_layers(&sf, &a);
        let f = |v: &[LayerSprite]| {
            v.iter()
                .find(|l| l.part == PlayerPart::FrontShoulderArmor)
                .unwrap()
                .uv[1]
        };
        assert!((f(&male_arms) - 0.25).abs() < 1e-6);
        assert!((f(&female_arms) - 0.75).abs() < 1e-6);
    }

    /// F6-7 — `HidesHead` (`ArmorIDs.cs:18`; `PlayerDrawLayers.cs:2578`,
    /// `PlayerDrawHeadLayers.cs:32`; `GetHatStacks` at `:2541-2549`): head 38 hides
    /// the whole face block; 39 (a normal hat) keeps it.
    #[test]
    fn f6_7_hides_head_suppresses_the_face_block() {
        let a = fixture();
        let hidden = PlayerCompositeState {
            head_armor: 38,
            ..state()
        };
        let got = parts(&body_layers(&hidden, &a));
        assert!(!got.contains(&PlayerPart::Head));
        assert!(!got.contains(&PlayerPart::EyeWhites));
        assert!(!got.contains(&PlayerPart::Eyes));
        let shown = PlayerCompositeState {
            head_armor: 39,
            ..state()
        };
        let got = parts(&body_layers(&shown, &a));
        assert!(got.contains(&PlayerPart::Head));
        assert!(got.contains(&PlayerPart::EyeWhites));
        assert!(got.contains(&PlayerPart::Eyes));
    }

    /// F6-12 — `PlayerDrawSet.cs:1917-1950` + `PlayerDrawLayers.cs:1278/
    /// 1492/2198`: armor slot 0 is "no armour" for the body/legs layers.
    #[test]
    fn f6_12_armor_slot_zero_is_no_armour() {
        let a = fixture();
        let s = PlayerCompositeState {
            body_armor: 0,
            leg_armor: 0,
            ..state()
        };
        let body = body_layers(&s, &a);
        let ps = parts(&body);
        assert!(ps.contains(&PlayerPart::Shirt), "slot 0 draws the shirt");
        assert!(!ps.contains(&PlayerPart::ArmorTorso));
        assert!(ps.contains(&PlayerPart::Pants), "slot 0 draws the pants");
        assert!(ps.contains(&PlayerPart::Shoes));
    }

    /// F6-13 — `PlayerDrawSet.cs:358-366`: 4952 draws behind the back arm and
    /// the golf club mid-swing draws over the front arm.
    #[test]
    fn f6_13_4952_and_golf_weapon_orders() {
        let s = PlayerCompositeState {
            item_type: 4952,
            ..state()
        };
        assert_eq!(weapon_draw_order_for(&s), WeaponDrawOrder::BehindBackArm);
        let golf = PlayerCompositeState {
            item_type: 4039,
            swing_anim_ticks: 20.0,
            swing_max_ticks: 15.0,
            ..state()
        };
        assert_eq!(weapon_draw_order_for(&golf), WeaponDrawOrder::OverFrontArm);
        let not_swinging = PlayerCompositeState {
            item_type: 4039,
            swing_anim_ticks: 10.0,
            swing_max_ticks: 15.0,
            ..state()
        };
        assert_eq!(
            weapon_draw_order_for(&not_swinging),
            WeaponDrawOrder::BehindFrontArm
        );
    }

    /// F6-14 — the per-item offset switch (`PlayerDrawLayers.cs:3202-3271`)
    /// and the 425/507 vertical flip (`:3307-3328`).
    #[test]
    fn f6_14_item_offsets_and_the_vanity_flips() {
        let mut base = state();
        base.swing = 1.0;
        base.swing_anim_ticks = 20.0;
        base.swing_max_ticks = 20.0;
        base.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        base.item_size = [60.0, 70.0];
        let plain = held_item_layers(&base)[0];
        let mut breaker = base;
        breaker.item_type = 426;
        let bb = held_item_layers(&breaker)[0];
        // 426: `UsesBetterMeleeItemLocation` adds `(4, -2) * Directions` to
        // `ItemLocation` (`Player.cs:51560-51565`) and the origin gains
        // `(6, -6) * Directions` (`:3227-3232`, applied at `:3291`), so the
        // top-left moves by `(4, -2) - Rot(rotation) * (6, -6)`.
        let (rsin, rcos) = bb.rotation.sin_cos();
        let expected = [
            plain.pos[0] + 4.0 - (6.0 * rcos - (-6.0) * rsin),
            plain.pos[1] - 2.0 - (6.0 * rsin + (-6.0) * rcos),
        ];
        assert!(
            (bb.pos[0] - expected[0]).abs() < 1e-4 && (bb.pos[1] - expected[1]).abs() < 1e-4,
            "426 gets the (6,-6) origin nudge: {:?} vs {:?}",
            bb.pos,
            expected
        );
        let mut flip = base;
        flip.item_type = 425;
        let f = held_item_layers(&flip)[0];
        assert!(f.uv[1] > f.uv[3], "425 flips vertically");
        flip.item_type = 507;
        let f507 = held_item_layers(&flip)[0];
        assert!(f507.uv[1] > f507.uv[3], "507 flips vertically");
        // GetItemLight (UI/ItemSlot.cs:3785-3826): the pulse truncates by ess.
        let c = get_item_light([1.0, 1.0, 1.0, 1.0], 520, 0.5, [1.0, 0.0, 0.0], 1.0);
        assert!((c[0] - 127.0 / 255.0).abs() < 1e-6, "{c:?}");
        let d = get_item_light([1.0, 1.0, 1.0, 1.0], 662, 1.0, [1.0, 0.5, 0.0], 1.0);
        assert_eq!(d, [1.0, 0.5, 0.0, 1.0]);
    }

    /// F6-15 — `PlayerDrawLayers.cs:3194`: frozen, dead, wet+noWet and
    /// JustDroppedAnItem all suppress the held sprite.
    #[test]
    fn f6_15_frozen_dead_wet_and_drop_gates() {
        let swinging = |s: &mut PlayerCompositeState| {
            s.swing = 1.0;
            s.swing_anim_ticks = 20.0;
            s.swing_max_ticks = 20.0;
            s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        };
        let mut s = state();
        swinging(&mut s);
        assert_eq!(held_item_layers(&s).len(), 1);
        s.frozen = true;
        assert!(held_item_layers(&s).is_empty());
        s.frozen = false;
        s.dead = true;
        assert!(held_item_layers(&s).is_empty());
        s.dead = false;
        s.wet = true;
        s.held_no_wet = true;
        assert!(held_item_layers(&s).is_empty());
        s.held_no_wet = false;
        assert_eq!(held_item_layers(&s).len(), 1);
        s.just_dropped_an_item = true;
        assert!(held_item_layers(&s).is_empty());
    }

    /// F6-16 — `Player.cs:50971-51169` holdStyle-1 specials and the
    /// `Player.cs:51779-51804` useStyle-4 num15/num16.
    #[test]
    fn f6_16_hold_style_one_specials_and_hold_up_offsets() {
        let mut s = state();
        s.hold_style = 1;
        s.body_frame = 0;
        s.item_size = [20.0, 28.0];
        s.item_type = 930;
        let (loc, _) = hold_item_placement(&s, 1.0, 20.0, 28.0);
        assert!((loc[0] - 118.0).abs() < 1e-6, "{loc:?}");
        assert!((loc[1] - 219.0).abs() < 1e-6, "{loc:?}");
        s.item_type = 3476;
        let (loc, _) = hold_item_placement(&s, 1.0, 20.0, 28.0);
        assert!((loc[0] - 134.0).abs() < 1e-6, "{loc:?}");
        assert!((loc[1] - 231.0).abs() < 1e-6, "{loc:?}");
        // useStyle 4: 5114 gets num15 10 / num16 -2.
        let mut u = state();
        u.use_style = 4;
        u.swing = 0.5;
        u.item_type = 5114;
        let (loc, _) = use_item_placement(&u, 1.0, 20.0, 30.0);
        // `Player.cs:51797`: X = position.X + width*0.5 + (frame.W/2 - 9 -
        // rot*14*dir - 4 - num15)*dir. `pos_x` (= player.x = position.X = 110)
        // plus the 20-wide body's `width*0.5` (10) plus the item offset.
        assert!((loc[0] - (110.0 + 10.0 + (10.0 - 9.0 - 4.0 - 10.0))).abs() < 1e-6);
        // `Player.cs:51798`: Y = position.Y + frame.H/2 + 4 + mountOffset + num16.
        assert!((loc[1] - (210.0 + 15.0 + 4.0 - 2.0)).abs() < 1e-6);
    }

    /// F6-19/F6-20 — the per-body front-shoulder offsets and body 190's
    /// shoulders-in-back reset (`PlayerDrawSet.cs:2056-2239`).
    #[test]
    fn f6_19_20_shoulder_offsets_and_body_190() {
        assert_eq!(front_shoulder_offset_x(55, 7), -4.0);
        assert_eq!(front_shoulder_offset_x(204, 15), 2.0);
        assert_eq!(front_shoulder_offset_x(101, 7), -2.0);
        assert_eq!(front_shoulder_offset_x(55, 0), 0.0);
        assert!(!shoulder_over_front_arm_for(3, 190));
        assert!(shoulder_over_front_arm_for(3, 189));
        assert!(!shoulder_over_front_arm_for(1, 189));
    }

    /// F6-10 — `TorsoPlus/Minus` (`PlayerDrawLayers.cs:18-28`): the seat
    /// drop rides the arm stack, shield, held item and mount front.
    #[test]
    fn f6_10_seat_drop_rides_the_front_layers() {
        let a = fixture();
        let mut s = state();
        s.sitting = true;
        s.seat_y_offset = -4;
        let plain = state();
        let y_of = |v: &[LayerSprite], p: PlayerPart| {
            v.iter().find(|l| l.part == p).unwrap().pos[1]
        };
        let arm = front_arm_layers(&s, &a);
        let arm_plain = front_arm_layers(&plain, &a);
        assert!((y_of(&arm, PlayerPart::FrontArmSkin)
            - (y_of(&arm_plain, PlayerPart::FrontArmSkin) - 4.0))
            .abs()
            < 1e-4);
        // Shield: needs a sheet.
        let mut a2 = fixture();
        a2.acc_shield[1] = Some(sheet());
        let sh = PlayerCompositeState { shield: 1, ..s };
        let sh_plain = PlayerCompositeState { shield: 1, ..plain };
        assert!(
            (y_of(&shield_layers(&sh, &a2), PlayerPart::Shield)
                - (y_of(&shield_layers(&sh_plain, &a2), PlayerPart::Shield) - 4.0))
                .abs()
                < 1e-4
        );
        // Held item: `DrawPlayer_extra_TorsoPlus` (`PlayerDrawLayers.cs:18-28`,
        // `LegacyPlayerRenderer.cs:205-246`) wraps the 27_HeldItem call at
        // `:237` (BehindFrontArm) and the 30_BladedGlove at `:241`, but NOT
        // the BehindBackArm (`:189-192`) or OverFrontArm (`:246-250`) slots.
        let with_item = |base: PlayerCompositeState| {
            let mut it = base;
            it.hold_style = 1;
            it.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
            it.item_size = [20.0, 28.0];
            it
        };
        let it = with_item(s);
        let it_plain = with_item(plain);
        let item_y = |st: &PlayerCompositeState| {
            assemble_layers(st, &a)
                .iter()
                .find(|l| l.part == PlayerPart::HeldItem)
                .unwrap()
                .pos[1]
        };
        assert!(
            (item_y(&it) - (item_y(&it_plain) - 4.0)).abs() < 1e-4,
            "BehindFrontArm (default) carries the seated torsoOffset"
        );
        // 4952 takes the BehindBackArm slot (`PlayerDrawSet.cs:359-361`):
        // outside the TorsoPlus span, so no seat drop.
        let it_back = PlayerCompositeState {
            item_type: 4952,
            ..it
        };
        let it_back_plain = PlayerCompositeState {
            item_type: 4952,
            ..it_plain
        };
        assert!(
            (item_y(&it_back) - item_y(&it_back_plain)).abs() < 1e-4,
            "BehindBackArm is outside TorsoPlus/Minus"
        );
        // A golf club at the top of its swing takes OverFrontArm
        // (`PlayerDrawSet.cs:362-365`): after the TorsoMinus at `:246`, so no
        // seat drop either.
        let golf = |base: PlayerCompositeState| PlayerCompositeState {
            item_type: 4039,
            use_style: 8,
            swing: 1.0,
            swing_anim_ticks: 12.0,
            swing_max_ticks: 10.0,
            ..base
        };
        let it_over = golf(it);
        let it_over_plain = golf(it_plain);
        assert!(
            (item_y(&it_over) - item_y(&it_over_plain)).abs() < 1e-4,
            "OverFrontArm is outside TorsoPlus/Minus"
        );
    }

    /// F6-8 — the separate head/body/leg lighting samples
    /// (`PlayerDrawSet.cs:441-453`).
    #[test]
    fn f6_8_head_and_legs_take_their_own_light() {
        let a = fixture();
        let s = PlayerCompositeState {
            light: [0.5, 0.5, 0.5],
            light_head: [0.25, 0.25, 0.25],
            light_legs: [0.75, 0.75, 0.75],
            light_head_bright: [0.9, 0.9, 0.9],
            hair_color: [1.0, 1.0, 1.0],
            ..state()
        };
        let body = body_layers(&s, &a);
        let col = |p: PlayerPart| body.iter().find(|l| l.part == p).unwrap().color;
        assert!((col(PlayerPart::TorsoSkin)[0] - 0.5).abs() < 1e-6);
        assert!((col(PlayerPart::Head)[0] - 0.25).abs() < 1e-6);
        assert!((col(PlayerPart::LegsSkin)[0] - 0.75).abs() < 1e-6);
        assert!((col(PlayerPart::Hair)[0] - 0.9).abs() < 1e-6);
    }

    /// F6-11 - `IsBottomOverridden` (`PlayerDrawLayers.cs:1205-1216`): the
    /// override leg set and shoe 15 suppress the skin/pants/shoes stack; the
    /// shoe-15 `AccShoes` layer takes over.
    #[test]
    fn f6_11_leg_override_and_acc_shoes() {
        let (mut a, mut s) = armored();
        a.acc_shoe[15] = Some(sheet());
        s.body_armor = -1;
        s.leg_armor = 55;
        let body = body_layers(&s, &a);
        let ps = parts(&body);
        assert!(!ps.contains(&PlayerPart::LegsSkin), "override hides the skin");
        assert!(!ps.contains(&PlayerPart::Shoes), "override hides the shoes");
        let mut shoe = s;
        shoe.leg_armor = -1;
        shoe.shoe_acc = 15;
        let body = body_layers(&shoe, &a);
        let ps = parts(&body);
        assert!(!ps.contains(&PlayerPart::LegsSkin));
        assert!(!ps.contains(&PlayerPart::Pants));
        assert!(!ps.contains(&PlayerPart::Shoes));
        assert!(ps.contains(&PlayerPart::AccShoes));
    }

    /// F6-17 / A07-0097 - `PlayerDrawSet.cs:386-391`: the hair layer's shader
    /// is `hairDyePacked = PackShader(hairDye, HairShader)` (1000 + index), NOT
    /// an armor-dye id. With the Familiar Wig (`head == 0`) `PlayerDrawHelper.
    /// cs:38-42` applies the `cHead` armor dye; for any other head (`head == -1`
    /// or a helmet) the HairShader arm (`:44-48`) is the separate hair-shader
    /// table, which the port has not ported — the hair stays plain (dye 0)
    /// instead of indexing an unrelated armor-dye row.
    #[test]
    fn f6_17_hair_dye_reaches_the_hair_layer() {
        let a = fixture();
        // Full-hair helmet (head 10, `fullHair`): the hair strip still draws
        // under the helmet, but the HairShader index must not ride the armor
        // dye channel (A07-0097).
        let s = PlayerCompositeState {
            hair_dye: 7,
            head_armor: 10,
            c_head: 5,
            ..state()
        };
        let hair = assemble_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .expect("hair layer");
        assert_eq!(
            hair.dye, 0,
            "hairDye 7 is a HairShader index, not armor dye 7"
        );
        // Familiar Wig (`head == 0`): the HairShader case falls back to
        // `Armor.Apply(cHead)`.
        let s = PlayerCompositeState {
            hair_dye: 7,
            head_armor: 0,
            c_head: 5,
            ..state()
        };
        let hair = assemble_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .expect("hair layer");
        assert_eq!(hair.dye, 5);
        // No headgear (`head == -1`): `head != 0`, the HairShader arm — plain
        // until the hair table is ported.
        let s = PlayerCompositeState {
            hair_dye: 7,
            head_armor: -1,
            c_head: 5,
            ..state()
        };
        let hair = assemble_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .expect("hair layer");
        assert_eq!(hair.dye, 0);
    }

    /// F6-23 — the slot-driven accessory layers and their dyes
    /// (`PlayerDrawLayers.cs:444-653`, `:1140-1171`, `:1991-2024`,
    /// `:2803-2885`, `:3738-3872`).
    #[test]
    fn f6_23_accessory_families_draw_and_take_their_dyes() {
        let mut a = fixture();
        a.acc_back[2] = Some(sheet());
        a.acc_waist[3] = Some(sheet());
        a.acc_face[4] = Some(sheet());
        a.acc_hand_on[5] = Some(sheet());
        // `PlayerDrawSet.cs:1957-1963` + `:1923-1926`: with no body armor the
        // composite torso is forced, and body-frame row 0 sets `flag3`, so
        // `usesCompositeFrontHandAcc` is true and `27_ArmOverItemComposite`
        // (`PlayerDrawLayers.cs:3849-3856`) draws `AccHandsOnComposite[5]`.
        a.acc_hand_on_composite[5] = Some(sheet());
        a.acc_hand_off[6] = Some(sheet());
        // Every worn off-hand slot takes `UsesNewFramingCode`
        // (`ArmorIDs.cs:1665-1671`), so `12_SkinComposite_BackArmShirt`
        // (`PlayerDrawLayers.cs:1421-1428`) draws `AccHandsOffComposite[6]`.
        a.acc_hand_off_composite[6] = Some(sheet());
        a.acc_shoe[7] = Some(sheet());
        a.acc_front[9] = Some(sheet());
        a.acc_balloon[8] = Some(sheet());
        a.acc_shield[1] = Some(sheet());
        let s = PlayerCompositeState {
            back: 2,
            waist: 3,
            face: 4,
            hand_on: 5,
            hand_off: 6,
            shoe_acc: 7,
            front_acc: 9,
            balloon: 8,
            shield: 1,
            c_back: 11,
            c_waist: 12,
            c_face: 13,
            c_hand_on: 14,
            c_hand_off: 15,
            c_shoe: 16,
            c_front: 17,
            c_balloon: 18,
            ..state()
        };
        let out = assemble_layers(&s, &a);
        let dye = |p: PlayerPart| out.iter().find(|l| l.part == p).map(|l| l.dye);
        assert_eq!(dye(PlayerPart::BackAcc), Some(11));
        assert_eq!(dye(PlayerPart::WaistAcc), Some(12));
        assert_eq!(dye(PlayerPart::FaceAcc), Some(13));
        assert_eq!(dye(PlayerPart::HandOnAcc), Some(14));
        assert_eq!(dye(PlayerPart::HandOffAcc), Some(15));
        assert_eq!(dye(PlayerPart::AccShoes), Some(16));
        assert_eq!(dye(PlayerPart::FrontAcc), Some(17));
        assert_eq!(dye(PlayerPart::Balloon), Some(18));
        // The order: back acc before the body, waist/offhand after the torso,
        // face after the head, hand-on after the arm, front acc before the
        // shield.
        let idx = |p: PlayerPart| out.iter().position(|l| l.part == p).unwrap();
        assert!(idx(PlayerPart::BackAcc) < idx(PlayerPart::TorsoSkin));
        assert!(idx(PlayerPart::TorsoSkin) < idx(PlayerPart::HandOffAcc));
        assert!(idx(PlayerPart::HandOffAcc) < idx(PlayerPart::WaistAcc));
        assert!(idx(PlayerPart::Head) < idx(PlayerPart::FaceAcc));
        assert!(idx(PlayerPart::FrontAcc) < idx(PlayerPart::Shield));
        assert!(idx(PlayerPart::FrontArmSkin) < idx(PlayerPart::HandOnAcc));
    }

    #[test]
    fn test_dw_2_5_dirty_inputs() {
        let a = fixture();
        // swing = 0: no item layer anywhere.
        let s = state();
        assert!(!parts(&assemble_layers(&s, &a)).contains(&PlayerPart::HeldItem));
        // Missing textures: empty list instead of a panic.
        let empty = PlayerAssets::default();
        assert!(body_layers(&state(), &empty).is_empty());
        assert!(front_arm_layers(&state(), &empty).is_empty());
        // Unknown useStyle falls through to the default origin without panic.
        let mut sx = state();
        sx.swing = 1.0;
        sx.swing_anim_ticks = 20.0;
        sx.swing_max_ticks = 20.0;
        sx.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        sx.use_style = 255;
        assert_eq!(held_item_layers(&sx).len(), 1);
        // Facing -1 mirrors the UVs.
        let mut sf = state();
        sf.facing = -1.0;
        let torso = &body_layers(&sf, &a)[0];
        assert!(torso.uv[0] > torso.uv[2], "mirrored quad {:?}", torso.uv);
    }

    /// W4-f40 DOC-SWEEP — `Item.noUseGraphic` (`PlayerDrawLayers.cs:3194`):
    /// the held-item draw suppresses for the census kinds even mid-swing
    /// (the use animation runs, the projectile is the visual). The Release
    /// Lantern 4702 / Release Doves 4682, a boomerang (284), a spear (3094),
    /// a whip (4680) and a captured critter (2001) all draw nothing; a plain
    /// sword (24, not in the census) still draws. The gate reads the held
    /// kind, not the swing phase — a resting `holdStyle != 0` noUseGraphic
    /// item is suppressed too.
    #[test]
    fn w4_f40_no_use_graphic_suppresses_the_held_sprite() {
        let swinging = |kind: i32| {
            let mut s = state();
            s.swing = 1.0;
            s.swing_anim_ticks = 20.0;
            s.swing_max_ticks = 20.0;
            s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
            s.item_type = kind;
            s
        };
        // The seven modern metal shortswords call `SetDefaults1(6)`
        // (`Item.cs:1452-1462`, `noUseGraphic = true`): their thrown
        // projectile (938-944) is the visual. 3483 Platinum, 3489 Tungsten,
        // 3495 Lead, 3501 Tin, 3507 Copper, 3513 Silver, 3519 Gold.
        for kind in [
            4702, 4682, 284, 3094, 4680, 2001, 3483, 3489, 3495, 3501, 3507, 3513, 3519,
        ] {
            assert!(
                held_item_layers(&swinging(kind)).is_empty(),
                "kind {kind} is noUseGraphic — no held sprite mid-swing"
            );
        }
        // The contrast: a plain broadsword (24) draws.
        assert_eq!(held_item_layers(&swinging(24)).len(), 1, "a drawn sword");
        // Copper Broadsword 3508 (useStyle 1, no `noUseGraphic`) still draws:
        // the census addition must not spill onto its sibling.
        assert_eq!(
            held_item_layers(&swinging(3508)).len(),
            1,
            "a drawn broadsword"
        );
        // The rest-hold gate: a noUseGraphic item with holdStyle != 0 is
        // suppressed at rest too (the C# `flag2` hold arm still hits `:3194`).
        let mut rest = state();
        rest.swing = 0.0;
        rest.hold_style = 1;
        rest.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        rest.item_type = 4702;
        assert!(held_item_layers(&rest).is_empty(), "rest hold suppressed too");
    }

    #[test]
    fn test_dw_2_6_headgear_bob_scope() {
        let a = fixture();
        // Frame 7: the zero row — the head frame's art rides 2 px up, so the
        // torso/arms follow 2 px UP (`Y - 2 = -2`, `PlayerDrawLayers.cs:1257-1261`);
        // legs and head do not move.
        let s7 = PlayerCompositeState {
            body_frame: 7,
            ..state()
        };
        let body = body_layers(&s7, &a);
        let by = |p: PlayerPart| body.iter().find(|s| s.part == p).unwrap().pos[1];
        assert_eq!(by(PlayerPart::TorsoSkin), 198.0);
        assert_eq!(by(PlayerPart::BackArmSkin), 198.0);
        assert_eq!(by(PlayerPart::LegsSkin), 200.0);
        assert_eq!(by(PlayerPart::Head), 200.0);
        // Frame 0: no shift anywhere.
        let body0 = body_layers(&state(), &a);
        assert!(body0.iter().all(|s| (s.pos[1] - 200.0).abs() < 1e-6));
    }

    #[test]
    fn mount_layers_order_behind_and_in_front() {
        // DW-5.1 - `PlayerDrawLayers.cs:211` (behind everything) and `:3010`
        // `DrawPlayer_23_MountFront` (called at `LegacyPlayerRenderer.cs:227`,
        // before `25_Shield` and `28_ArmOverItem`).
        let a = fixture();
        let mut s = state();
        s.mount = Some(MountDraw {
            id: 10,
            frame: 3,
            player_offset: 30,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        assert_eq!(
            out.first().unwrap().part,
            PlayerPart::Mount,
            "back layer first"
        );
        // The Unicorn has no front strip (`Mount.cs:1481-1484` - only the
        // back texture), so only the back pass draws: base + the second
        // `Add(item)` with no glow texture (`Mount.cs:5995-6003`).
        assert_eq!(
            out.iter().filter(|sp| sp.part == PlayerPart::Mount).count(),
            2
        );
        // Rudolph draws the front strip over the arms (idle hides it).
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            player_offset: 30,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        assert_eq!(out.first().unwrap().part, PlayerPart::Mount, "back first");
        // F6-2 — the mount front is no longer the tail: it sits after the
        // body but before the shield/held item/front arm.
        let front = out
            .iter()
            .rposition(|sp| sp.part == PlayerPart::Mount)
            .expect("front strip");
        let arm = out
            .iter()
            .position(|sp| sp.part == PlayerPart::FrontArmSkin)
            .expect("front arm");
        assert!(front < arm, "mount front under the front-arm composite");
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            player_offset: 30,
            frame_extra: 0,
            is_idle: true,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        // The drawType-2 front hides while idle, but drawType 3 (the
        // `Rudolph_2` nose) still draws (`Mount.cs:5520-5523` returns only
        // inside `case 2`).
        assert_eq!(
            out.iter().filter(|sp| sp.part == PlayerPart::Mount).count(),
            4,
            "the front hides while idle; the back and front extra stay (2 DrawData each)"
        );
        let s = state();
        assert!(
            assemble_layers(&s, &a)
                .iter()
                .all(|sp| sp.part != PlayerPart::Mount)
        );
    }

    #[test]
    fn mount_frame_math_matches_the_c_draw() {
        // DW-5.2 - `Mount.cs:5622-5629` position, `:5717-5722` the frame
        // band (`frameH = textureHeight / totalFrames`, `Height -= 2`), the
        // flip mirrors both the UV and the `xOffset * direction` offset.
        let a = fixture(); // sheet(): uv [0,0,1,1], 360x224
        let mut s = state();
        // The `entities.rs` invariants for the unicorn row (heightBoost 34):
        // origin [100, 200] = position - (10, 10) + heightBoost, and the
        // live hitbox is 20 x (42 + 34).
        s.position = [110.0, 176.0];
        s.player_size = [20.0, 76.0];
        s.mount = Some(MountDraw {
            id: 10,
            frame: 3,
            player_offset: 30,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let sprite = mount_layer(&s, &a, false).expect("the unicorn draws its back strip");
        // frameH = 224 / 16 = 14; the drawn band is 12 tall.
        assert_eq!(sprite.size, [360.0, 12.0]);
        // The band: v from 3/16 to 3/16 + 12/224.
        let dv = 1.0 / 16.0;
        assert!((sprite.uv[1] - dv * 3.0).abs() < 1e-6);
        assert!((sprite.uv[3] - (dv * 3.0 + 12.0 / 224.0)).abs() < 1e-6);
        // The center (`Mount.cs:5622-5629`): Position + (width/2 + xOffset(5)
        // * dir(1), height/2 + yOffset(1) + PlayerOffset(30)).
        let cx = 110.0 + 10.0 + 5.0;
        let cy = 176.0 + 38.0 + 1.0 + 30.0;
        assert!((sprite.pos[0] - (cx - 180.0)).abs() < 1e-5);
        assert!(
            (sprite.pos[1] - (cy - 7.0)).abs() < 1e-5,
            "the frame center anchors the quad"
        );
        // Facing away: the offset mirrors and the UV flips.
        s.facing = -1.0;
        let flipped = mount_layer(&s, &a, false).unwrap();
        assert!((flipped.pos[0] - (110.0 + 10.0 - 5.0 - 180.0)).abs() < 1e-5);
        assert_eq!(flipped.uv[0], sprite.uv[2], "the UV mirrors");
        // The empty-back rows (Pogo 43 draws front only) skip the back pass.
        let mut s = state();
        s.mount = Some(MountDraw {
            id: 43,
            frame: 0,
            player_offset: 14,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        assert!(mount_layer(&s, &a, false).is_none(), "no back sheet");
        assert!(mount_layer(&s, &a, true).is_some(), "the front strip draws");
    }

    /// A16 c2167 (a16-005) — `Mount.Draw` anchors on the live hitbox
    /// (`Mount.cs:5622-5629`; the `PlayerSize` delegates shrink Rat to
    /// 14x14, Bat to 20x18, Pixie to 8x14, `:6317-6330`,
    /// `DelegateMethods.cs:165-175,191-195`), not `20 x (42 + heightBoost)`.
    #[test]
    fn a16_mount_strip_anchor_uses_the_live_hitbox() {
        let a = fixture();
        let mut s = state();
        s.position = [100.0, 200.0];
        // Rat (55): front strip `Extra_273`, xOffset 0, yOffset -2, 16 frames.
        s.player_size = [14.0, 14.0];
        s.mount = Some(MountDraw {
            id: 55,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let rat = mount_strip(&s, &a, 2).expect("the rat front strip");
        // cx = 100 + 14/2 + 0; cy = 200 + 14/2 - 2; origin (180, frameH/2=7).
        assert!((rat.pos[0] - (107.0 - 180.0)).abs() < 1e-5);
        assert!((rat.pos[1] - (205.0 - 7.0)).abs() < 1e-5);
        // Seated: the torsoOffset drop rides the front passes only.
        s.sitting = true;
        s.seat_y_offset = -4;
        let seated = mount_strip(&s, &a, 2).unwrap();
        assert!((seated.pos[1] - (201.0 - 7.0)).abs() < 1e-5);
        s.sitting = false;
        s.seat_y_offset = 0;
        // Bat (56): front strip `Extra_274`, xOffset -4, yOffset -1.
        s.player_size = [20.0, 18.0];
        s.mount = Some(MountDraw {
            id: 56,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let bat = mount_strip(&s, &a, 2).expect("the bat front strip");
        assert!((bat.pos[0] - (100.0 + 10.0 - 4.0 - 180.0)).abs() < 1e-5);
        assert!((bat.pos[1] - (200.0 + 9.0 - 1.0 - 7.0)).abs() < 1e-5);
        // Pixie (61): front strip `Extra_290`, xOffset -2, yOffset -1.
        s.player_size = [8.0, 14.0];
        s.mount = Some(MountDraw {
            id: 61,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let pixie = mount_strip(&s, &a, 2).expect("the pixie front strip");
        // frameH = 224 / 4 = 56; cx = 100 + 4 - 2; cy = 200 + 7 - 1.
        assert!((pixie.pos[0] - (100.0 + 4.0 - 2.0 - 180.0)).abs() < 1e-5);
        assert!((pixie.pos[1] - (200.0 + 7.0 - 1.0 - 28.0)).abs() < 1e-5);
    }

    /// A16 c2167 (a16-049, a16-051) — the per-type `drawColor` /
    /// `spriteEffects` overrides and the drawType 3 shadow skip
    /// (`Mount.cs:5618-5621`, `:5791-5824`, `:5895-5904`).
    #[test]
    fn a16_mount_strip_per_type_color_and_effects() {
        let a = fixture();
        let mut s = state();
        // Pixie (61) base: `new Color(drawColor * 0.5 + 0.5) * stealth`.
        s.player_size = [8.0, 14.0];
        s.light = [0.4, 0.5, 0.6];
        s.stealth = 1.0;
        s.mount = Some(MountDraw {
            id: 61,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let base = mount_strip(&s, &a, 2).expect("pixie front");
        assert!((base.color[0] - 0.7).abs() < 1e-5);
        assert!((base.color[1] - 0.75).abs() < 1e-5);
        assert!((base.color[2] - 0.8).abs() < 1e-5);
        assert!((base.color[3] - 1.0).abs() < 1e-5);
        // Pixie drawType 3: the Fairy Queen colour with `A *= 0.65`; the C#
        // passes `drawPlayer.whoAmI` (`Mount.cs:5820`), so the local player's
        // name (`Projectile.cs:21695-21736`) selects a dev-name branch.
        let center = player_center(&s);
        let p = glam::Vec2::new(center[0], center[1]);
        let fq = crate::mount_dust::fairy_queen_weapons_color_full(
            "Player", true, p, p, 0.41, 1.0, 0.15, 1.0, 0.7,
        );
        set_fairy_player_name("");
        let extra = mount_strip(&s, &a, 3).expect("pixie extra");
        set_fairy_player_name("Leinfors");
        let extra_dev = mount_strip(&s, &a, 3).expect("pixie extra (dev name)");
        set_fairy_player_name("");
        let fq_dev = crate::mount_dust::fairy_queen_weapons_color_full(
            "Leinfors", true, p, p, 0.41, 1.0, 0.15, 1.0, 0.7,
        );
        assert!((extra.color[0] - fq.r as f32 / 255.0).abs() < 1e-6);
        assert!((extra.color[3] - (fq.a as f32 / 255.0 * 0.65)).abs() < 1e-6);
        assert!((extra_dev.color[0] - fq_dev.r as f32 / 255.0).abs() < 1e-6);
        assert!(
            (extra_dev.color[3] - (fq_dev.a as f32 / 255.0 * 0.65)).abs() < 1e-6
        );
        assert!(
            (extra_dev.color[0] - extra.color[0]).abs() > 1e-4,
            "the Leinfors dev-name branch changes the hue"
        );
        // Type 7 drawType 3: `(250,250,250,255) * stealth * (1 - shadow)`.
        s.light = [1.0, 1.0, 1.0];
        // A07-0054: layer colours read the derived `drawinfo.stealth`; with
        // set_vortex + shadow 0 it equals the raw 0.5.
        s.set_vortex = true;
        s.stealth = 0.5;
        s.mount = Some(MountDraw {
            id: 7,
            frame: 0,
            frame_extra: 0,
            player_offset: 16,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let glow = mount_strip(&s, &a, 3).expect("UFO glow");
        let c = 250.0 / 255.0 * 0.5;
        assert!((glow.color[0] - c).abs() < 1e-6);
        assert!((glow.color[3] - 0.5).abs() < 1e-6);
        // Type 7 never flips (`SpriteEffects.None`), even facing left.
        s.facing = -1.0;
        let ufo = mount_strip(&s, &a, 2).expect("UFO front");
        assert!(ufo.uv[0] < ufo.uv[2], "type 7 keeps the unflipped UV");
        // Type 8 flips only the right-facing front pass (`:5898`).
        s.facing = 1.0;
        s.mount = Some(MountDraw {
            id: 8,
            frame: 0,
            frame_extra: 0,
            player_offset: 4,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let front = mount_strip(&s, &a, 2).expect("drill seat");
        assert!(front.uv[0] > front.uv[2], "type 8 right-facing front flips");
        let ring = mount_strip(&s, &a, 0).expect("drill ring");
        assert!(ring.uv[0] < ring.uv[2], "type 8 back stays unflipped");
        // `(type == 0 || type == 9) && drawType == 3 && shadow != 0` returns.
        s.facing = 1.0;
        s.shadow = 1.0;
        for id in [0, 9] {
            s.mount = Some(MountDraw {
                id,
                frame: 0,
                frame_extra: 0,
                player_offset: 0,
                is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
                ability_charge_ratio: 0.0,
            });
            assert!(
                mount_strip(&s, &a, 3).is_none(),
                "mount {id} drawType 3 skips at shadow != 0"
            );
        }
    }

    /// Audit 4 c20325 / c20324 / c20327 — `Mount.Draw`'s Scutlix (mount 9)
    /// drawType 3 gate and tint (`Mount.cs:5799-5808`) and the glow-mask
    /// second pass (`:5574-5596`, `:5826`, `:5998-6002`).
    #[test]
    fn c20325_mount_glow_pass_and_scutlix_charge_gate() {
        let mut a = fixture();
        let mut s = state();
        s.light = [0.4, 0.5, 0.6];
        let base_m = MountDraw {
            id: 9,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        };
        s.mount = Some(base_m);
        // `:5802-5805`: `_abilityCharge == 0` -> `return` (no drawType 3).
        assert!(mount_strip(&s, &a, 3).is_none(), "charge 0 hides the eye strip");
        assert!(mount_strip(&s, &a, 2).is_some(), "the body strip still draws");
        // `:5806-5807`: `Color.White * (charge / max)`, `A = 0`.
        s.mount = Some(MountDraw { ability_charge_ratio: 0.25, ..base_m });
        let eye = mount_strip(&s, &a, 3).expect("the charged eye strip");
        assert!((eye.color[0] - 63.0 / 255.0).abs() < 1e-6, "255 * 0.25 truncated");
        assert_eq!(eye.color[3], 0.0);
        // Glow pass: the Drill (8) front glow `Mount_Glow_DrillSeat`.
        s.mount = Some(MountDraw { id: 8, ..base_m });
        let sheet = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 400.0, h: 224.0 });
        a.mount_front_glow = std::array::from_fn(|_| sheet);
        let glow = mount_glow_strip(&s, &a, 2).expect("the drill seat glow");
        let strip = mount_strip(&s, &a, 2).unwrap();
        assert_eq!(glow.uv, strip.uv);
        assert_eq!(glow.pos, strip.pos);
        // `:5826`: `drawColor * 0.25 + 0.75`, times `drawColor.A / 255`.
        assert!((glow.color[0] - (0.4 * 0.25 + 0.75)).abs() < 1e-6);
        assert!((glow.color[1] - (0.5 * 0.25 + 0.75)).abs() < 1e-6);
        assert!((glow.color[3] - 1.0).abs() < 1e-6);
        // Missing glow asset -> no second pass.
        a.mount_front_glow = std::array::from_fn(|_| None);
        assert!(mount_glow_strip(&s, &a, 2).is_none());
    }

    #[test]
    fn the_seated_legs_draw_three_resliced_strips() {
        // DW-2.1 - `DrawSittingLegs` (`DataStructures/PlayerDrawLayers.cs:1585-1756`,
        // `:1585-1756`): each leg texture becomes three strips of the
        // standing cell — the 10-px bottom block (cell rows 46..56) fanned
        // +4 px along the facing over two 2-px knee slices (44..46 at +2,
        // 42..44 at +0) — dropped 42 px below the sheet anchor.
        let a = fixture();
        let mut s = state();
        s.sitting = true;
        s.seat_y_offset = -4;
        let base_y = s.origin[1] + s.gfx_off_y;
        for facing in [1.0, -1.0] {
            s.facing = facing;
            let out = body_layers(&s, &a);
            let pants: Vec<_> = out
                .iter()
                .filter(|sp| sp.part == PlayerPart::Pants)
                .collect();
            assert_eq!(pants.len(), 3, "three strips per leg texture");
            // Draw order: bottom block (num10 = 2) first, knee slices over.
            let expect = [
                (2.0 + 2.0 * 2.0, 10.0),
                (2.0 + 2.0 * 1.0, 2.0),
                (2.0 + 2.0 * 0.0, 2.0),
            ];
            for (sp, (x_fan, cell_h)) in pants.iter().zip(expect) {
                assert_eq!(sp.size, [40.0, cell_h]);
                assert!((sp.pos[0] - (s.origin[0] + x_fan * facing)).abs() < 1e-4);
                assert!((sp.pos[1] - (base_y + 42.0 + s.seat_y_offset as f32)).abs() < 1e-4);
            }
            // The v-spans track the cell sub-rects: the 10-px block spans
            // five times a 2-px slice, and the block sits lowest in the cell
            // (the largest v).
            let v = |sp: &LayerSprite| sp.uv[3] - sp.uv[1];
            assert!((v(pants[0]) - v(pants[1]) * 5.0).abs() < 1e-6);
            assert!(pants[0].uv[1] > pants[1].uv[1]);
            assert!(pants[1].uv[1] > pants[2].uv[1]);
        }
    }

    #[test]
    fn the_seat_drop_shifts_the_torso_sandwich_only() {
        // DW-2.2 — `PlayerDrawSet.cs:343-347` + the sandwich
        // (`LegacyPlayerRenderer.cs:183-225`): the torso skin, the back arm
        // and the head drop by `seatAdjustment`; the front arm does not.
        let a = fixture();
        let mut s = state();
        s.sitting = true;
        s.seat_y_offset = -4;
        let out = body_layers(&s, &a);
        let drop = |part: PlayerPart| -> f32 {
            let plain = body_layers(&state(), &a);
            let y = |v: &[LayerSprite]| v.iter().find(|sp| sp.part == part).unwrap().pos[1];
            y(&out) - y(&plain)
        };
        assert!((drop(PlayerPart::TorsoSkin) - (-4.0)).abs() < 1e-4);
        assert!((drop(PlayerPart::BackArmSkin) - (-4.0)).abs() < 1e-4);
        assert!((drop(PlayerPart::Head) - (-4.0)).abs() < 1e-4);
        // The front arm draws in `28_ArmOverItemComposite` — outside the
        // sandwich (`LegacyPlayerRenderer.cs:205-225` ends before it).
        let arm_y = |sitting: bool, seat: i32| {
            let mut st = state();
            st.sitting = sitting;
            st.seat_y_offset = seat;
            front_arm_layers(&st, &a)
                .iter()
                .find(|sp| sp.part == PlayerPart::FrontArmSkin)
                .unwrap()
                .pos[1]
        };
        // F6-10: `28_ArmOverItemComposite` sits inside the TorsoPlus/Minus
        // pair (`LegacyPlayerRenderer.cs:205-239`), so the front arm drops
        // with the torso now.
        assert!(
            (arm_y(true, -4) - (arm_y(false, 0) - 4.0)).abs() < 1e-4,
            "the front arm rides the seat drop"
        );
        // The bench's `seatDownOffset` (0, -1) gives `seatAdjustment` -5
        // (`PlayerSittingHelper.cs:23-24`): `-4 + (int)(-1)`.
        let mut s = state();
        s.sitting = true;
        s.seat_y_offset = -5;
        let out = body_layers(&s, &a);
        let torso = out
            .iter()
            .find(|sp| sp.part == PlayerPart::TorsoSkin)
            .unwrap();
        assert!((torso.pos[1] - (s.origin[1] + s.gfx_off_y - 5.0)).abs() < 1e-4);
    }

    #[test]
    fn the_bed_offset_table_is_verbatim() {
        // DW-2.3 - `SetOffsetbyBed` (`GameContent/PlayerSleepingHelper.cs:227-280`).
        assert_eq!(bed_visual_offset(0), [-9.0, 1.0], "the default arm");
        assert_eq!(bed_visual_offset(8), [-11.0, 1.0]);
        assert_eq!(bed_visual_offset(13), [-11.0, -3.0]);
        assert_eq!(bed_visual_offset(16), [-7.0, -3.0]);
        assert_eq!(bed_visual_offset(19), [-3.0, -1.0]);
        assert_eq!(bed_visual_offset(21), [-9.0, 5.0]);
        assert_eq!(bed_visual_offset(24), [-7.0, 1.0]);
        assert_eq!(bed_visual_offset(36), [-13.0, 1.0]);
        assert_eq!(bed_visual_offset(38), [-11.0, -3.0]);
        assert_eq!(bed_visual_offset(999), [-9.0, 1.0], "unlisted → default");
    }

    #[test]
    fn the_sleep_rotation_spins_the_set_around_the_pivot() {
        // DW-2.3 — `DrawPlayer_TransformDrawData` (`PlayerDrawLayers.cs:
        // 4218-4249`): every sprite without `ignorePlayerRotation` has its
        // position rotated around the pivot and its own rotation gains the
        // full rotation; the EyebrellaCloud sprites (`:4198`, `:4203`) opt out.
        let mut sprites = vec![
            LayerSprite {
                part: PlayerPart::TorsoSkin,
                pos: [110.0, 210.0],
                size: [40.0, 56.0],
                uv: [0.0, 0.0, 1.0, 1.0],
                color: [1.0; 4],
                rotation: 0.0,
                dye: 0,
            },
            LayerSprite {
                part: PlayerPart::Eyebrella,
                pos: [120.0, 220.0],
                size: [40.0, 10.0],
                uv: [0.0, 0.0, 1.0, 1.0],
                color: [1.0; 4],
                rotation: 0.0,
                dye: 0,
            },
        ];
        let pivot = [100.0, 200.0];
        let rot = std::f32::consts::FRAC_PI_2;
        apply_player_rotation(&mut sprites, pivot, rot);
        let sp = &sprites[0];
        // (10, 10) rotated 90° → (-10, 10) around the pivot.
        assert!((sp.pos[0] - (pivot[0] - 10.0)).abs() < 1e-4);
        assert!((sp.pos[1] - (pivot[1] + 10.0)).abs() < 1e-4);
        assert!((sp.rotation - rot).abs() < 1e-6);
        // `ignorePlayerRotation` (`:4240`): the EyebrellaCloud sprite stays put.
        let cloud = &sprites[1];
        assert_eq!(cloud.pos, [120.0, 220.0]);
        assert_eq!(cloud.rotation, 0.0);
        // The zero rotation pass is a no-op (the standing player).
        apply_player_rotation(&mut sprites, pivot, 0.0);
        assert!((sprites[0].rotation - rot).abs() < 1e-6);
    }

    #[test]
    fn the_hair_frame_is_the_body_frame_shifted_six_rows() {
        // `PlayerDrawSet.cs:1775-1794`: `hairFrame = bodyFrame; Height -= 2;
        // Y -= 336` — the `Player_Hair_*` strips are 14 rows (784 px), so body
        // rows 0..6 share hair row 0 and row 19 lands on row 13. Drawing the
        // body row directly (the pre-fix draw) walked the hair out of its own
        // strip on every pose but standing.
        assert_eq!(hair_row(0), 0);
        assert_eq!(hair_row(5), 0);
        assert_eq!(hair_row(6), 0);
        assert_eq!(hair_row(7), 1);
        assert_eq!(hair_row(10), 4);
        assert_eq!(hair_row(19), 13);
        // The hair strip itself: 40x784 = 14 frames of 56.
        let hair = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 40.0,
            h: 784.0,
        };
        let uv = hair_uv(&hair, 19);
        // Row 13 of 14, cropped 2 px of its 56 (`Height -= 2`).
        assert!((uv[1] - 13.0 / 14.0).abs() < 1e-6);
        assert!((uv[3] - (13.0 / 14.0 + 54.0 / 784.0)).abs() < 1e-6);
        // The drawn hair sprite keeps the 40x54 art box.
        let layers = body_layers(&state(), &fixture());
        let h = layers.iter().find(|s| s.part == PlayerPart::Hair).unwrap();
        assert_eq!(h.size, [40.0, 54.0]);
    }

    #[test]
    fn the_last_player_part_row_is_reachable() {
        // `Player_0_0`/`_0_1`/`_0_2` are 1118 px = 19 full rows + a 54-px row
        // 19. A `floor(h/56)` row count clamped the walk cycle's fastest band
        // (row 19) back to row 18, so the head lagged the legs by one frame.
        let head = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 40.0,
            h: 1118.0,
        };
        let uv18 = player_frame_uv(&head, 18);
        let uv19 = player_frame_uv(&head, 19);
        assert!((uv18[1] - 18.0 * 56.0 / 1118.0).abs() < 1e-6);
        assert!((uv19[1] - 19.0 * 56.0 / 1118.0).abs() < 1e-6);
        // C# draws the 56-px source rect y 1064..1120 on the 1118-px strip
        // (`PlayerDrawLayers.cs:1200`/`:1293`); the port keeps that 56-px
        // span (row 19 is not squeezed into 54 px) and the 2-px overrun lands
        // in the atlas's 2-px transparent PAD, not the neighbour sheet.
        assert!((uv19[3] - 1120.0 / 1118.0).abs() < 1e-6);
        assert!((uv19[3] - uv19[1] - 56.0 / 1118.0).abs() < 1e-6);
        // A well-formed 20x56 strip still reaches row 19 exactly.
        let strip = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 40.0,
            h: 1120.0,
        };
        assert!((player_frame_uv(&strip, 19)[1] - 19.0 / 20.0).abs() < 1e-6);
        assert!((player_frame_uv(&strip, 19)[3] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_torso_column_one_override_is_reachable() {
        // `PlayerDrawSet.cs:1940,1975`: the row-5 torso cell is column 1. The
        // sheet is 9x4 but the port crops it to the columns the draw can
        // reach — one column made the override collapse onto column 0.
        let sheet = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 80.0,
            h: 224.0,
        };
        let cell = torso_cell(5);
        assert_eq!(cell, (1, 0));
        let uv = player_cell_uv(&sheet, cell.0, cell.1);
        assert!((uv[0] - 0.5).abs() < 1e-6, "column 1 of 2: {uv:?}");
        assert!((uv[2] - 1.0).abs() < 1e-6);
        assert_eq!(torso_cell(4), (0, 0));
    }

    #[test]
    fn the_enabled_front_arm_carries_the_one_pixel_nudge() {
        // `PlayerDrawLayers.cs:3706-3709`: an enabled composite front arm
        // (column 7) shifts the arm stack one pixel along the facing and one
        // down; the shoulder keeps its anchor. The API exposes the nudge
        // through the arm sprite positions only.
        let a = fixture();
        let mut s = state();
        s.front_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: 0.0,
        };
        let layers = front_arm_layers(&s, &a);
        let arm = layers
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        let shoulder = layers
            .iter()
            .find(|l| l.part == PlayerPart::FrontShoulderSkin)
            .unwrap();
        // Row 0 carries no head-gear shift: the arm sits on `origin` plus the
        // nudge, the shoulder on `origin` itself.
        assert!((arm.pos[0] - 101.0).abs() < 1e-6, "{:?}", arm.pos);
        assert!((arm.pos[1] - 201.0).abs() < 1e-6, "{:?}", arm.pos);
        assert!(
            (shoulder.pos[0] - 100.0).abs() < 1e-6,
            "no nudge on the shoulder"
        );
        assert!(
            (shoulder.pos[1] - 200.0).abs() < 1e-6,
            "no nudge on the shoulder"
        );
        // Facing left mirrors the nudge, the Y stays down.
        let mut sl = state();
        sl.facing = -1.0;
        sl.front_arm = s.front_arm;
        let left = front_arm_layers(&sl, &a);
        let arm = left
            .iter()
            .find(|l| l.part == PlayerPart::FrontArmSkin)
            .unwrap();
        assert!((arm.pos[0] - 99.0).abs() < 1e-6, "{:?}", arm.pos);
        assert!((arm.pos[1] - 201.0).abs() < 1e-6, "{:?}", arm.pos);
    }

    #[test]
    fn w4_f50_the_beetle_orb_layer_draws_five_ghosts_and_a_body_per_orb() {
        // `DrawPlayer_37_BeetleBuff` (`PlayerDrawLayers.cs:4130-4155`):
        // per live orb, 5 trail ghosts (the tint scaled 0.5 - j*0.1, the
        // position offset -beetleVel*j) then the full-tint body. Deviation 3.
        let orb = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 20.0,
            h: 60.0,
        };
        let a = PlayerAssets {
            beetle_orb: Some(orb),
            ..fixture()
        };
        let mut s = state();
        s.beetle_set = true;
        s.beetle_orbs = 2;
        s.beetle_frame = 1;
        s.beetle_pos[0] = [5.0, -3.0];
        s.beetle_vel[0] = [1.0, 2.0];
        let out = beetle_orb_layers(&s, &a);
        // 2 orbs × (5 ghosts + 1 body) = 12 sprites.
        assert_eq!(out.len(), 12);
        assert!(out.iter().all(|sp| sp.part == PlayerPart::BeetleOrb));
        // The frame rect: Height/3 = 20, frame 1 → y0 = 21, cell_h = 18.
        // v from 21/60 to 39/60.
        assert!((out[0].uv[1] - 21.0 / 60.0).abs() < 1e-6);
        assert!((out[0].uv[3] - 39.0 / 60.0).abs() < 1e-6);
        assert_eq!(out[0].size, [20.0, 18.0]);
        // The ghost tint scales: j=0 → 0.5, j=4 → 0.1. White base 255 →
        // (byte)(255*0.5) = 127, (byte)(255*0.1) = 25.
        assert_eq!(beetle_ghost_color([255, 255, 255, 255], 0), [127, 127, 127, 127]);
        assert_eq!(beetle_ghost_color([255, 255, 255, 255], 4), [25, 25, 25, 25]);
        // The body (index 5) keeps the full tint.
        assert_eq!(out[5].color, [1.0, 1.0, 1.0, 1.0]);
        // The ghost position offset: -beetleVel*j. Orb 0's j=1 ghost sits
        // one vel-step behind the body.
        let body_pos = out[5].pos;
        let ghost1_pos = out[1].pos;
        assert!((ghost1_pos[0] - (body_pos[0] - 1.0)).abs() < 1e-6);
        assert!((ghost1_pos[1] - (body_pos[1] - 2.0)).abs() < 1e-6);
        // The origin (W/2, H/6) = (10, 10): the body centres on the integer
        // player centre + beetlePos. origin [100,200] → centre [120,231]
        // (the hitbox centre, `Position + (width/2, height/2)`).
        assert!((body_pos[0] - (120.0 + 5.0 - 10.0)).abs() < 1e-6);
        assert!((body_pos[1] - (231.0 - 3.0 - 10.0)).abs() < 1e-6);
        // Without the set, nothing draws.
        s.beetle_set = false;
        assert!(beetle_orb_layers(&s, &a).is_empty());
        // Without the sheet, nothing draws.
        s.beetle_set = true;
        let a2 = PlayerAssets { beetle_orb: None, ..fixture() };
        assert!(beetle_orb_layers(&s, &a2).is_empty());
    }

    /// A07-0209 — `PlayerDrawLayers.cs:1309,1429-1437`: the carried football
    /// (`Projectile[861]`) rotates by `bodyRotation + PI/4 * direction`, not
    /// by the composite back-arm `rotation = bodyRotation +
    /// compositeBackArmRotation` (ShouldDrawFootball sets
    /// `compositeBackArmRotation = -PI/10 * direction`).
    #[test]
    fn a07_0209_football_rotates_by_body_rotation_not_back_arm() {
        let a = PlayerAssets {
            projectile_861: Some(BgTex {
                uv: [0.0, 0.0, 1.0, 1.0],
                w: 20.0,
                h: 80.0,
            }),
            ..fixture()
        };
        let mut s = state();
        s.drawing_football = true;
        s.body_rotation = 0.25;
        s.back_arm = CompositeArmState {
            enabled: true,
            stretch: CompositeStretch::Full,
            rotation: -(std::f32::consts::PI / 10.0) * s.facing,
        };
        let body = body_layers(&s, &a);
        let back = body
            .iter()
            .find(|l| l.part == PlayerPart::BackArmSkin)
            .expect("back arm skin");
        let football = body
            .iter()
            .find(|l| l.part == PlayerPart::Football)
            .expect("football");
        let dir = s.facing;
        let grav = s.grav_dir;
        let want_rot = s.body_rotation + std::f32::consts::FRAC_PI_4 * dir;
        assert!(
            (football.rotation - want_rot).abs() < 1e-6,
            "football rotation {} vs body-rotation form {}",
            football.rotation,
            want_rot
        );
        // The top-left origin term rotates with the SAME angle: rebuild
        // `vector3` from the back-arm anchor (`back.pos` + R(back.rotation) *
        // origin_c) and the plain `(20, 28) + composite pivot` frame.
        let pivot = composite_pivot(true, s.facing, s.grav_dir);
        let origin_c = [20.0 + pivot[0], 28.0 + pivot[1]];
        let (bs, bc) = back.rotation.sin_cos();
        let vector3 = [
            back.pos[0] + origin_c[0] * bc - origin_c[1] * bs,
            back.pos[1] + origin_c[0] * bs + origin_c[1] * bc,
        ];
        let (sn, cs) = want_rot.sin_cos();
        // frame 20x20 at scale 0.8 → origin (8, 8).
        let want_pos = [
            vector3[0] - 2.0 * dir - (8.0 * cs - 8.0 * sn),
            vector3[1] + 4.0 * grav - (8.0 * sn + 8.0 * cs),
        ];
        assert!((football.pos[0] - want_pos[0]).abs() < 1e-4, "{:?} vs {:?}", football.pos, want_pos);
        assert!((football.pos[1] - want_pos[1]).abs() < 1e-4, "{:?} vs {:?}", football.pos, want_pos);
        // The old back-arm-angle form would have differed by PI/10.
        assert!((football.rotation - (back.rotation + std::f32::consts::FRAC_PI_4 * dir)).abs() > 0.3);
    }

    /// A07-0211 — `Player.cs:51163,51571,52373-52378` + `Mount.cs:6344`: the
    /// reversed-gravity item mirror uses the LIVE hitbox height (`42 +
    /// heightBoost`), carried on the state as `player_size[1]`.
    #[test]
    fn a07_0211_gravity_mirror_uses_live_hitbox_height() {
        let pos_y = 200.0 + 10.0; // state origin[1] + 10
        // holdStyle 1 generic anchor: Y = pos_y + 24.
        let mut s = state();
        s.hold_style = 1;
        s.item_type = 24;
        s.grav_dir = -1.0;
        s.player_size = [20.0, 62.0]; // Rudolph: 42 + heightBoost 20
        let (loc, _) = hold_item_placement(&s, 1.0, 16.0, 16.0);
        let want = pos_y + 62.0 + (pos_y - (pos_y + 24.0));
        assert!((loc[1] - want).abs() < 1e-4, "hold mirror {} vs {}", loc[1], want);
        // Old constant 42 would have given 228 instead of 248.
        assert!((loc[1] - (pos_y + 42.0 + (pos_y - (pos_y + 24.0)))).abs() > 1.0);
        // useStyle 1 swing arm (`use_item_placement`).
        let mut u = state();
        u.use_style = 1;
        u.player_size = [20.0, 62.0];
        u.swing = 0.5;
        u.swing_anim_ticks = 10.0;
        u.swing_max_ticks = 20.0;
        u.grav_dir = 1.0;
        let (up, _) = use_item_placement(&u, 1.0, 16.0, 16.0);
        u.grav_dir = -1.0;
        let (down, _) = use_item_placement(&u, 1.0, 16.0, 16.0);
        let want_u = pos_y + 62.0 + (pos_y - up[1]);
        assert!((down[1] - want_u).abs() < 1e-4, "use mirror {} vs {}", down[1], want_u);
    }

    /// A07-0213 — `Mount.cs:5810-5814`: the type 7 (UFO) drawType 3 glow
    /// colour is `(250,250,250,255) * stealth * (1 - shadow)` ONCE (the
    /// override replaces `drawColor` outright, bypassing `GetImmuneAlpha`),
    /// so the strip's own colour carries no shadow and the whole-set
    /// `apply_shadow` supplies the single `(1 - shadow)`.
    #[test]
    fn a07_0213_mount7_extra_shadow_applied_once() {
        let a = fixture();
        let mut s = state();
        s.light = [1.0, 1.0, 1.0];
        s.shroomite_stealth = true; // derived draw_stealth differs; C0943 uses raw stealth
        s.stealth = 0.5;
        s.shadow = 0.0;
        s.mount = Some(MountDraw {
            id: 7,
            frame: 0,
            frame_extra: 0,
            player_offset: 16,
            is_idle: false,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let ds = s.stealth;
        let strip0 = mount_strip(&s, &a, 3).expect("UFO glow");
        let c = 250.0 / 255.0 * ds;
        assert!((strip0.color[0] - c).abs() < 1e-6);
        assert!((strip0.color[3] - ds).abs() < 1e-6);
        // With shadow 0.5 the strip colour is UNCHANGED (single factor comes
        // from the layer pass, not baked into the strip twice).
        s.shadow = 0.5;
        let strip = mount_strip(&s, &a, 3).expect("UFO glow");
        assert!((strip.color[0] - c).abs() < 1e-6, "{:?}", strip.color);
        assert!((strip.color[3] - ds).abs() < 1e-6, "{:?}", strip.color);
        // The whole-set shadow pass then yields opacity ds * (1 - 0.5).
        let mut one = [strip];
        apply_shadow(&mut one, s.shadow);
        assert!((one[0].color[3] - ds * 0.5).abs() < 1e-6, "single (1-shadow) factor");
        assert!((one[0].color[0] - c * 0.5).abs() < 1e-6);
    }

    /// A07-0094 — `Mount.Draw`'s per-type overlays (`Mount.cs:5906-6138`):
    /// Coffin 38, Pirate Minecart 35, Queen Slime 50, Spooky Wood 45, Golf
    /// Cart 17, Witch Broom 23 and Drill 8.
    #[test]
    fn a07_0094_mount_per_type_extras() {
        let md = |id: i32, frame: i32, frame_extra: i32, player_offset: i32| MountDraw {
            id,
            frame,
            frame_extra,
            player_offset,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        };
        let anchor = |s: &PlayerCompositeState, draw_type: u8| -> [f32; 2] {
            let m = s.mount.unwrap();
            let row = crate::mount::mount_data(m.id).unwrap();
            let dir = if s.facing < 0.0 { -1.0 } else { 1.0 };
            let cx = (s.position[0]
                + (s.player_size[0] * 0.5).floor()
                + row.x_offset as f32 * dir)
                .trunc();
            let cy = (s.position[1]
                + (s.player_size[1] * 0.5).floor()
                + row.y_offset as f32
                + m.player_offset as f32
                + if draw_type >= 2 { seat_drop(s) } else { 0.0 })
                .trunc();
            [cx, cy]
        };
        let mounts = |out: Vec<LayerSprite>| -> Vec<LayerSprite> {
            out.into_iter().filter(|l| l.part == PlayerPart::Mount).collect()
        };
        let near = |x: f32, y: f32| (x - y).abs() < 1e-4;

        let mut a = fixture();

        // --- Coffin (38) drawType 0: Extra[151] replaces the base strip. ---
        a.extra_151 = Some(BgTex { uv: [0.1, 0.2, 0.9, 0.8], w: 200.0, h: 100.0 });
        let mut s = state();
        s.light = [0.5, 0.5, 0.5];
        s.mount = Some(md(38, 0, 0, 0));
        assert!(mount_strip(&s, &a, 0).is_none(), "38/0 base is replaced");
        assert!(mount_glow_strip(&s, &a, 0).is_none(), "38/0 glow skipped");
        let out = mounts(assemble_layers(&s, &a));
        // DrawType 0 replaces its base with Extra[151]; the front pass (2,
        // `Extra_150`) still draws its base + glow-or-base pair.
        assert_eq!(out.len(), 3, "38/0: Extra[151] + front pair");
        let c = out[0];
        assert_eq!(c.size, [200.0, 100.0]);
        assert_eq!(c.uv, [0.1, 0.2, 0.9, 0.8]);
        // Mount.Origin from the row's base data: 360x224 sheet, 3 frames.
        let origin38 = [360.0 / 2.0, 224.0 / 6.0];
        let an = anchor(&s, 0);
        assert!(near(c.pos[0], an[0] - origin38[0]), "{:?}", c.pos);
        assert!(near(c.pos[1], an[1] - 10.0 - origin38[1]), "{:?}", c.pos);
        // gravDir -1 flips the whole sprite vertically (A07-0096).
        s.grav_dir = -1.0;
        let cf = mounts(assemble_layers(&s, &a));
        assert_eq!(cf.len(), 3);
        assert_eq!(cf[0].uv, [0.1, 0.8, 0.9, 0.2]);
        s.grav_dir = 1.0;
        // Facing left (velocity 0): FlipHorizontally -> dx = 22.
        s.facing = -1.0;
        let cl = mounts(assemble_layers(&s, &a));
        assert_eq!(cl.len(), 3);
        assert_eq!(cl[0].uv, [0.9, 0.2, 0.1, 0.8]);
        let anl = anchor(&s, 0);
        assert!(near(cl[0].pos[0], anl[0] + 22.0 - origin38[0]), "{:?}", cl[0].pos);

        // --- Queen Slime (50) drawType 0: Extra[207] before, Extra[205]/[206] after. ---
        a.extra_205 = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        a.extra_206 = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        a.extra_207 = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        s = state();
        s.light = [0.5, 0.25, 0.75];
        s.mount = Some(md(50, 2, 1, 10));
        let out = mounts(assemble_layers(&s, &a));
        // Extra[207], base, base (no glow sheet -> base again), Extra[205], Extra[206].
        assert_eq!(out.len(), 5, "50/0: Extra[207] + base x2 + Extra[205]/[206]");
        let an = anchor(&s, 0);
        let origin50 = [360.0 / 2.0, 224.0 / 16.0];
        let band50 = 224.0 / 8.0 - 2.0;
        let e207 = out[0];
        assert_eq!(e207.size, [360.0, band50]);
        assert!(near(e207.uv[1], 28.0 / 224.0), "{:?}", e207.uv);
        assert!(near(e207.uv[3], (28.0 + band50) / 224.0), "{:?}", e207.uv);
        assert!(near(e207.pos[0], an[0] - origin50[0]));
        assert!(near(e207.pos[1], an[1] + 28.0 - 10.0 - origin50[1]));
        assert_eq!(e207.color, [0.5, 0.25, 0.75, 1.0]);
        let e205 = out[3];
        assert_eq!(e205.size, [360.0, band50]);
        assert!(near(e205.uv[1], 56.0 / 224.0), "{:?}", e205.uv);
        assert!(near(e205.uv[3], (56.0 + band50) / 224.0), "{:?}", e205.uv);
        assert!(near(e205.pos[0], an[0] - origin50[0]));
        assert!(near(e205.pos[1], an[1] - origin50[1]));
        let e206 = out[4];
        assert!(near(e206.uv[1], 28.0 / 224.0), "{:?}", e206.uv);
        assert!(near(e206.pos[1], an[1] + 28.0 - 10.0 - origin50[1]));
        assert_eq!(e206.color, [0.5, 0.25, 0.75, 1.0]);

        // --- Pirate Minecart (35) drawType 2: Extra[142] frame before base. ---
        a.extra_142 = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 80.0, h: 160.0 });
        s = state();
        s.light = [1.0, 1.0, 1.0];
        s.mount = Some(md(35, 0, 0, 0));
        s.mount_pirate_frame = 3;
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 3, "35/2: Extra[142] + front x2 (no glow sheet)");
        let an = anchor(&s, 2);
        let origin35 = [360.0 / 2.0, 224.0 / 6.0];
        let e142 = out[0];
        assert_eq!(e142.size, [80.0, 18.0]);
        assert!(near(e142.uv[1], 60.0 / 160.0), "{:?}", e142.uv);
        assert!(near(e142.uv[3], 78.0 / 160.0), "{:?}", e142.uv);
        assert!(near(e142.pos[0], an[0] - 36.0 - origin35[0]), "{:?}", e142.pos);
        assert!(near(e142.pos[1], an[1] - 26.0 - origin35[1]), "{:?}", e142.pos);
        s.facing = -1.0;
        let out = mounts(assemble_layers(&s, &a));
        let e142l = out[0];
        let anl = anchor(&s, 2);
        assert!(near(e142l.pos[0], anl[0] + 36.0 - origin35[0]), "{:?}", e142l.pos);
        assert!(e142l.uv[0] > e142l.uv[2], "mirrored horizontally");

        // --- Golf Cart (17) drawType 1: alpha-0 light quad of frame 3. ---
        s = state();
        s.mount = Some(md(17, 0, 2, 0));
        let out = mounts(assemble_layers(&s, &a));
        // DrawType 0 (`Extra_97`) pair, drawType 1 (`Extra_96`) pair, light quad.
        assert_eq!(out.len(), 5, "17/1: back pair + extra base pair + light quad");
        let light = out[4];
        let an = anchor(&s, 1);
        let origin17 = [360.0 / 2.0, 224.0 / 8.0];
        assert_eq!(light.size, [360.0, 54.0]);
        assert!(near(light.uv[1], 168.0 / 224.0), "{:?}", light.uv);
        assert!(near(light.uv[3], (168.0 + 54.0) / 224.0), "{:?}", light.uv);
        assert!(near(light.pos[0], an[0] - origin17[0]));
        assert!(near(light.pos[1], an[1] - origin17[1]));
        assert_eq!(light.color, [1.0, 1.0, 1.0, 0.0]);

        // --- Witch Broom (23) drawType 0: trinket + 4 zero-alpha orbs. ---
        a.extra_114 = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 100.0, h: 50.0 });
        s = state();
        s.light = [1.0, 1.0, 1.0];
        s.mount = Some(md(23, 0, 0, 0));
        s.misc_counter = 0;
        s.velocity_x = 0.0;
        s.wind_for_visuals = 0.0;
        s.wind_in_place = false;
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 7, "23/0: base x2 + trinket + 4 orbs");
        let an = anchor(&s, 0);
        let trinket = out[2];
        assert_eq!(trinket.size, [48.0, 50.0]);
        assert_eq!(trinket.uv, [0.0, 0.0, 0.48, 1.0]);
        assert!(near(trinket.pos[0], an[0] + 29.0 - 24.0), "{:?}", trinket.pos);
        assert!(near(trinket.pos[1], an[1] - 4.0), "{:?}", trinket.pos);
        assert_eq!(trinket.rotation, 0.0);
        assert_eq!(trinket.color, [1.0, 1.0, 1.0, 1.0]);
        for (l, orb) in out[3..].iter().enumerate() {
            assert_eq!(orb.size, [48.0, 50.0]);
            assert!(near(orb.uv[0], 0.5) && near(orb.uv[2], 0.98), "{:?}", orb.uv);
            assert_eq!(orb.color[3], 0.0, "color4 = new Color(80,70,40,0) * .. has A = 0");
            assert!(near(orb.color[0], 80.0 / 255.0 * 0.5), "{:?}", orb.color);
            let (dx, dy) = match l {
                0 => (1.0, 0.0),
                1 => (0.0, 1.0),
                2 => (-1.0, 0.0),
                _ => (0.0, -1.0),
            };
            assert!(near(orb.pos[0], an[0] + 29.0 + dx - 24.0), "{l}: {:?}", orb.pos);
            assert!(near(orb.pos[1], an[1] - 4.0 + dy), "{l}: {:?}", orb.pos);
        }

        // --- Spooky Wood (45) drawType 0: two glow afterimages. ---
        let idx45 = crate::mount::mount_index(45).expect("mount 45 row");
        a.mount_back_glow[idx45] =
            Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        s = state();
        s.light = [1.0, 1.0, 1.0];
        s.mount = Some(md(45, 0, 0, 0));
        s.velocity_x = 0.0;
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 4, "45/0: base + glow + 2 afterimages");
        let an = anchor(&s, 0);
        let origin45 = [360.0 / 2.0, 224.0 / 16.0];
        let band45 = 224.0 / 8.0 - 2.0;
        for copy in &out[2..] {
            assert_eq!(copy.size, [360.0, band45]);
            assert!(near(copy.uv[1], 84.0 / 224.0), "{:?}", copy.uv);
            assert!(near(copy.uv[3], (84.0 + band45) / 224.0), "{:?}", copy.uv);
            assert!(near(copy.pos[0], an[0] - origin45[0]));
            assert!(near(copy.pos[1], an[1] - origin45[1]));
            assert!(
                near(copy.color[0], 1.0) && near(copy.color[3], 1.0),
                "{:?}",
                copy.color
            );
        }
        s.velocity_x = 20.0;
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 4);
        for copy in &out[2..] {
            assert!(near(copy.size[0], 360.0 * 1.1), "{:?}", copy.size);
            assert!(near(copy.size[1], band45 * 1.1), "{:?}", copy.size);
            assert!(near(copy.pos[0], an[0] - origin45[0] * 1.1), "{:?}", copy.pos);
            assert!(near(copy.pos[1], an[1] - origin45[1] * 1.1), "{:?}", copy.pos);
            assert!(near(copy.color[1], 220.0 / 255.0), "{:?}", copy.color);
            assert!(near(copy.color[3], 200.0 / 255.0), "{:?}", copy.color);
        }
        s.velocity_x = 0.0;
        s.shadow = 0.5;
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 2, "45/0 draws no afterimages under shadow");

        // --- Drill (8) drawType 3: two MagicPixel beams per latched beam. ---
        s = state();
        s.mount = Some(md(8, 0, 0, 0));
        s.mount_beams[0] = (10, 20);
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 8, "8/3: base passes x2 each + 2 beams");
        let an = anchor(&s, 3);
        let b0 = out[6];
        let b1 = out[7];
        assert_eq!(b0.uv, LAYER_WHITE_UV);
        assert_eq!(b1.uv, LAYER_WHITE_UV);
        let target = [10.0 * 16.0 + 8.0, 20.0 * 16.0 + 8.0];
        for (j, b) in [b0, b1].iter().enumerate() {
            let raw = if j == 0 { [36.0f32, -6.0] } else { [36.0f32, 8.0] };
            assert!(near(b.pos[0], an[0] + raw[0]), "{j}: {:?}", b.pos);
            assert!(near(b.pos[1], an[1] + raw[1]), "{j}: {:?}", b.pos);
            let v = [target[0] - an[0] - raw[0], target[1] - an[1] - raw[1]];
            let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
            assert!(near(b.size[0], 2.0));
            assert!(near(b.size[1], len), "{} vs {len}", b.size[1]);
            let want_rot = v[1].atan2(v[0]) - std::f32::consts::FRAC_PI_2;
            assert!((b.rotation - want_rot).abs() < 1e-5);
        }
        assert!(
            near(b0.color[0], 100.0 / 255.0 * 0.5)
                && near(b0.color[2], 237.0 / 255.0 * 0.5)
                && near(b0.color[3], 128.0 / 255.0 * 0.5),
            "{:?}",
            b0.color
        );
        assert!(
            near(b1.color[0], 144.0 / 255.0 * 0.5)
                && near(b1.color[1], 238.0 / 255.0 * 0.5)
                && near(b1.color[3], 128.0 / 255.0 * 0.5),
            "{:?}",
            b1.color
        );
        s.mount_beams[0] = (-1, -1);
        let out = mounts(assemble_layers(&s, &a));
        assert_eq!(out.len(), 6, "8/3: no latched beam, no beam quads");
    }

    /// A07-0095 — `PlayerDrawSet.cs:453,1594,1636,1678`: `colorMount =
    /// colorArmorBody` is multiplied by `num²` (`num25`/`num27`/`num29`) in the
    /// stealth branches (fixed through A07-0086's shared `stealth_color_mul`
    /// in `mount_pass`). The scalar is the shadow-clamped `n`, NOT the derived
    /// `draw_stealth` field.
    #[test]
    fn a07_0095_mount_color_scaled_by_stealth_squared() {
        let a = fixture();
        let mut s = state();
        s.light = [1.0, 1.0, 1.0];
        s.mount = Some(MountDraw {
            id: 10,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        // Unicorn (10) only has a back sheet; drawType 0 is its drawing pass.
        let plain = mount_strip(&s, &a, 0).unwrap();
        assert_eq!(plain.color, [1.0, 1.0, 1.0, 1.0]);
        // Shroomite stealth 0.5, shadow 0: n = 0.5, 255 * 0.25 = 63.
        s.shroomite_stealth = true;
        s.stealth = 0.5;
        let m = mount_strip(&s, &a, 0).unwrap();
        assert!((m.color[0] - 63.0 / 255.0).abs() < 1e-6, "{:?}", m.color);
        assert!((m.color[3] - 63.0 / 255.0).abs() < 1e-6, "{:?}", m.color);
        // Shadow clamp: 0.5 >= 1 - 0.9 -> n = 0.45, n² = 0.2025 -> 51.
        s.shadow = 0.9;
        let m = mount_strip(&s, &a, 0).unwrap();
        assert!((m.color[0] - 51.0 / 255.0).abs() < 1e-6, "{:?}", m.color);
        assert!((m.color[3] - 51.0 / 255.0).abs() < 1e-6, "{:?}", m.color);
        let mut a2 = fixture();
        let sheet = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 360.0, h: 224.0 });
        a2.mount_front_glow = std::array::from_fn(|_| sheet);
        // The Drill (8) row names a front glow sheet (`Mount_Glow_DrillSeat`)
        // and has no per-type drawColor override.
        s.mount.as_mut().unwrap().id = 8;
        let glow = mount_glow_strip(&s, &a2, 2).expect("glow");
        let want = (51.0 / 255.0 * 0.25 + 0.75) * (51.0 / 255.0);
        assert!(
            (glow.color[0] - want).abs() < 1e-4,
            "{} vs {want}",
            glow.color[0]
        );
    }

    /// A07-0096 — `PlayerDrawSet.cs:1718-1729`: `playerEffect` carries
    /// `FlipVertically` under `gravDir == -1`; every layer whose C# call passes
    /// `playerEffect`/`itemEffect` must flip its UV quad vertically (and leave
    /// the horizontal axis alone), while mount types 7/8 replace
    /// `playerEffect` with `SpriteEffects.None` / horizontal-only.
    #[test]
    fn a07_0096_uv_layers_flip_vertically_under_grav_dir() {
        let mut a = fixture();
        a.acc_back[2] = Some(sheet());
        a.acc_balloon[1] = Some(sheet());
        a.beetle_orb = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 36.0, h: 96.0 });
        a.flying_carpet = Some(sheet());
        a.portable_stool = Some(sheet());
        a.electrified = Some(sheet());
        a.forbidden_ring = Some(sheet());
        a.forbidden_glow = Some(sheet());
        a.safeman_sun = Some(sheet());
        a.webbed_front = Some(sheet());
        a.armor_head = vec![Some(sheet()); 300];
        a.player_glow = vec![(331, Some(sheet())), (332, Some(sheet()))];
        let with_grav = |s: PlayerCompositeState, g: f32| -> PlayerCompositeState {
            let mut t = s;
            t.grav_dir = g;
            t
        };
        let assert_vflip = |name: &str, base: &[f32; 4], inv: &[f32; 4]| {
            assert!(
                (base[1] - inv[3]).abs() < 1e-6
                    && (base[3] - inv[1]).abs() < 1e-6
                    && (base[0] - inv[0]).abs() < 1e-6
                    && (base[2] - inv[2]).abs() < 1e-6,
                "{name}: expected vertical flip, got {base:?} vs {inv:?}"
            );
        };

        // Mount strip: every type but 7/8 keeps playerEffect.
        let mut s = state();
        s.mount = Some(MountDraw {
            id: 10,
            frame: 0,
            frame_extra: 0,
            player_offset: 30,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        // Unicorn (10) draws only its back sheet (drawType 0).
        let n = mount_strip(&s, &a, 0).unwrap();
        let i = mount_strip(&with_grav(s, -1.0), &a, 0).unwrap();
        assert_vflip("mount_strip (10)", &n.uv, &i.uv);
        for id in [7, 8] {
            s.mount.as_mut().unwrap().id = id;
            let n = mount_strip(&s, &a, 2).unwrap();
            let i = mount_strip(&with_grav(s, -1.0), &a, 2).unwrap();
            assert_eq!(n.uv, i.uv, "mount {id} replaces playerEffect (no FlipVertically)");
        }

        // body_acc_layer through assemble_layers (Tail/BackAcc/backpack/hands).
        let mut s = state();
        s.back = 2;
        let n = assemble_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::BackAcc)
            .unwrap();
        let i = assemble_layers(&with_grav(s, -1.0), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::BackAcc)
            .unwrap();
        assert_vflip("body_acc_layer (BackAcc)", &n.uv, &i.uv);

        // balloon_layer + balloon_front_layer.
        let mut s = state();
        s.balloon = 1;
        let n = balloon_layer(&s, &a).unwrap();
        let i = balloon_layer(&with_grav(s, -1.0), &a).unwrap();
        assert_vflip("balloon_layer", &n.uv, &i.uv);
        // C0452: balloon_front_layer is only composed inside body_layers, whose
        // final `grav_flip` pass supplies the vertical flip.
        let mut s = state();
        s.balloon_front = 1;
        let n = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::BalloonFront)
            .unwrap();
        let i = body_layers(&with_grav(s, -1.0), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::BalloonFront)
            .unwrap();
        assert_vflip("balloon_front_layer", &n.uv, &i.uv);

        // beetle_orb_layers (5 ghosts + body).
        let mut s = state();
        s.beetle_set = true;
        s.beetle_orbs = 1;
        let n = beetle_orb_layers(&s, &a);
        let i = beetle_orb_layers(&with_grav(s, -1.0), &a);
        assert_eq!(n.len(), 6);
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("beetle_orb_layers", &n.uv, &i.uv);
        }

        // shield_layers.
        let mut s = state();
        s.shield = 1;
        let n = shield_layers(&s, &a);
        let i = shield_layers(&with_grav(s, -1.0), &a);
        assert!(!n.is_empty());
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("shield_layers", &n.uv, &i.uv);
        }

        // carpet_layer / portable_stool_layer.
        let mut s = state();
        s.carpet_frame = 0;
        let n = carpet_layer(&s, &a).unwrap();
        let i = carpet_layer(&with_grav(s, -1.0), &a).unwrap();
        assert_vflip("carpet_layer", &n.uv, &i.uv);
        let mut s = state();
        s.portable_stool = true;
        let n = portable_stool_layer(&s, &a).unwrap();
        let i = portable_stool_layer(&with_grav(s, -1.0), &a).unwrap();
        assert_vflip("portable_stool_layer", &n.uv, &i.uv);

        // electrified_layers (back pass).
        let mut s = state();
        s.electrified = true;
        s.misc_counter = 0;
        let n = electrified_layers(&s, &a, false);
        let i = electrified_layers(&with_grav(s, -1.0), &a, false);
        assert!(!n.is_empty());
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("electrified_layers", &n.uv, &i.uv);
        }

        // forbidden_ring_layers (ring + 4 motes) and safeman_sun_layers.
        let mut s = state();
        s.set_forbidden = true;
        let n = forbidden_ring_layers(&s, &a);
        let i = forbidden_ring_layers(&with_grav(s, -1.0), &a);
        assert_eq!(n.len(), 5);
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("forbidden_ring_layers", &n.uv, &i.uv);
        }
        let mut s = state();
        s.head_armor = 238;
        let n = safeman_sun_layers(&s, &a);
        let i = safeman_sun_layers(&with_grav(s, -1.0), &a);
        assert_eq!(n.len(), 5);
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("safeman_sun_layers", &n.uv, &i.uv);
        }

        // webbed_layer (front, velocity.Y == 0).
        let mut s = state();
        s.webbed = true;
        s.velocity_y = 0.0;
        let n = webbed_layer(&s, &a, false).unwrap();
        let i = webbed_layer(&with_grav(s, -1.0), &a, false).unwrap();
        assert_vflip("webbed_layer", &n.uv, &i.uv);

        // back_hair_layer: find a backHairDraw style in the default hair set.
        let mut s = state();
        let mut found = false;
        for style in 0..64i32 {
            s.hair_style = style;
            if let Some(n) = back_hair_layer(&s, &a) {
                let i = back_hair_layer(&with_grav(s, -1.0), &a).unwrap();
                assert_vflip("back_hair_layer", &n.uv, &i.uv);
                found = true;
                break;
            }
        }
        assert!(found, "a backHairDraw hair style exists");

        // back_head_layer: any slot with a FrontToBackID.
        let mut s = state();
        let head = (0..300i16)
            .find(|&slot| {
                let b = crate::id_tables::head_front_to_back(slot);
                b >= 0 && (b as usize) < 300
            })
            .expect("a front-to-back helmet slot");
        s.head_armor = head;
        let n = back_head_layer(&s, &a).unwrap();
        let i = back_head_layer(&with_grav(s, -1.0), &a).unwrap();
        assert_vflip("back_head_layer", &n.uv, &i.uv);

        // bladed_glove_layer (itemEffect).
        let mut s = state();
        s.item_type = 1827;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [16.0, 16.0];
        s.swing = 1.0;
        let n = bladed_glove_layer(&s).unwrap();
        let i = bladed_glove_layer(&with_grav(s, -1.0)).unwrap();
        assert_vflip("bladed_glove_layer", &n.uv, &i.uv);

        // back_acc_shimmer_strips.
        let s = state();
        let n = back_acc_shimmer_strips(&s, &a, [0.0, 0.0]);
        let i = back_acc_shimmer_strips(&with_grav(s, -1.0), &a, [0.0, 0.0]);
        assert_eq!(n.len(), 20);
        for (n, i) in n.iter().zip(&i) {
            assert_vflip("back_acc_shimmer_strips", &n.uv, &i.uv);
        }
    }

    /// A07-0097 — `PlayerDrawHelper.cs:38-48`: a hair dye is a `HairShader`
    /// index (`1000 + i`), not an armor-dye id; only the Familiar Wig
    /// (`head == 0`) arm reads `cHead`, the hair-shader table itself is not
    /// ported, so the hair layer never takes an armor dye row.
    #[test]
    fn a07_0097_hair_dye_never_feeds_the_armor_dye_table() {
        let mut a = fixture();
        a.hair_alt_styles = vec![Some(sheet())];
        let s = PlayerCompositeState {
            hair_dye: 12, // hairDye 12 = Twilight Hair Dye (old tint: armor row 12)
            head_armor: -1,
            c_head: 5,
            ..state()
        };
        let out = assemble_layers(&s, &a);
        for l in out.iter().filter(|l| matches!(l.part, PlayerPart::Hair | PlayerPart::BackHair)) {
            assert_eq!(l.dye, 0, "{:?} must not index the armor-dye table", l.part);
        }
        assert!(out.iter().any(|l| l.part == PlayerPart::Hair));
        // Familiar Wig: Armor.Apply(cHead) per PlayerDrawHelper.cs:39-42.
        let s = PlayerCompositeState {
            hair_dye: 12,
            head_armor: 0,
            c_head: 5,
            ..state()
        };
        let hair = assemble_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .unwrap();
        assert_eq!(hair.dye, 5);
    }

    /// A07-0098 — `PlayerDrawLayers.cs:4132`: the Beetle orbs gate on
    /// `shadow == 0`; ghost/afterimage copies (`shadow != 0`) draw no orbs.
    #[test]
    fn a07_0098_beetle_orbs_gated_by_shadow() {
        let mut a = fixture();
        a.beetle_orb = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 36.0, h: 96.0 });
        let mut s = state();
        s.beetle_set = true;
        s.beetle_orbs = 1;
        s.light = [1.0, 1.0, 1.0];
        assert_eq!(beetle_orb_layers(&s, &a).len(), 6, "5 trail ghosts + body");
        assert_eq!(
            assemble_layers(&s, &a)
                .iter()
                .filter(|l| l.part == PlayerPart::BeetleOrb)
                .count(),
            6
        );
        for shadow in [0.5f32, 0.8, 1.0] {
            s.shadow = shadow;
            assert!(
                beetle_orb_layers(&s, &a).is_empty(),
                "shadow {shadow} hides the orbs"
            );
            assert!(
                assemble_layers(&s, &a)
                    .iter()
                    .all(|l| l.part != PlayerPart::BeetleOrb),
                "no orb in the shadow/ghost composite at shadow {shadow}"
            );
        }
        s.shadow = 0.0;
        s.beetle_set = false;
        assert!(beetle_orb_layers(&s, &a).is_empty());
    }

    /// C0451/C0454 — `DrawPlayer_Head_GetTVScreen` (`PlayerDrawLayers.cs:2516-2539`):
    /// the full priority chain 4 > 1 > 0 > 2 > 5 > 3, and the live-player
    /// selector now reads the Corrupt/Crimson zone copies (`Player.zones`).
    #[test]
    fn a5_c0451_tv_screen_full_chain_and_evil_zones() {
        assert_eq!(head_tv_screen(false, false, false, false, false), 3);
        assert_eq!(head_tv_screen(false, false, false, false, true), 5);
        assert_eq!(head_tv_screen(false, false, false, true, true), 2);
        assert_eq!(head_tv_screen(false, false, true, true, true), 0);
        assert_eq!(head_tv_screen(false, true, true, true, true), 1);
        assert_eq!(head_tv_screen(true, true, true, true, true), 4);
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.stat_life_max2 = 100;
        p.hp = 80;
        p.zone_graveyard = false;
        p.wet = false;
        p.zones.corrupt = false;
        p.zones.crimson = false;
        assert_eq!(head_tv_screen_for(&p), 3);
        p.zones.corrupt = true;
        assert_eq!(head_tv_screen_for(&p), 0, "Corruption shows screen 0");
        p.zones.corrupt = false;
        p.zones.crimson = true;
        assert_eq!(head_tv_screen_for(&p), 0, "Crimson shows screen 0");
        p.zones.crimson = false;
        p.zone_graveyard = true;
        assert_eq!(head_tv_screen_for(&p), 0, "graveyard shows screen 0");
        p.zone_graveyard = false;
        p.wet = true;
        assert_eq!(head_tv_screen_for(&p), 2);
        p.wet = false;
        p.hp = 25;
        p.zones.crimson = true;
        assert_eq!(head_tv_screen_for(&p), 1, "low life outranks the evil zones");
    }

    /// C0452 (hair + single grav flip) — `PlayerDrawSet.cs:1689-1691,1785-1789`
    /// and `PlayerDrawLayers.cs:2118-2125`: hideHair on mount 54, the
    /// FlipVertically hair Y compensation, and exactly one vertical flip for
    /// wings / composite armor arms / football / Moon-Lord legs / magilum.
    #[test]
    fn a5_c0452_hair_and_single_vertical_flip() {
        let mut a = fixture();
        a.wings = vec![None; 52];
        a.wings[22] = Some(sheet());
        a.armor_body = vec![None; 260];
        a.armor_body[1] = Some(sheet());
        a.extra_73 = Some(sheet());
        a.projectile_861 = Some(sheet());
        a.magilum = Some(sheet());
        let with_grav = |mut s: PlayerCompositeState| -> PlayerCompositeState {
            s.grav_dir = -1.0;
            s
        };

        // Hair: gravDir −1 adds the +6 headPosition and +2 (56 − 54) frame
        // compensation (`:2120-2124`), with exactly one UV vertical flip.
        let s = state();
        let natural = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .expect("front hair");
        let flipped = body_layers(&with_grav(s), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .expect("flipped front hair");
        assert!(
            (flipped.pos[1] - natural.pos[1] - 8.0).abs() < 1e-4,
            "hair Y compensation: {:?} vs {:?}",
            flipped.pos,
            natural.pos
        );
        assert_eq!(flipped.uv, flip_uv_v(natural.uv, true));

        // Wings carry playerEffect: vertical flip under gravDir −1.
        let mut s = state();
        s.wings = 22;
        s.wing_animated = true;
        let up = wing_layers(&s, &a);
        let down = wing_layers(&with_grav(s), &a);
        assert!(!up.is_empty());
        for (n, g) in up.iter().zip(&down) {
            assert_eq!(g.uv, flip_uv_v(n.uv, true), "wing layer must flip once");
        }

        // Composite armor arms (front_arm_layers, not covered by body_layers'
        // final pass) flip vertically through push_composite_armor_piece.
        let mut s = state();
        s.body_armor = 1;
        let n_arm = front_arm_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::FrontArmArmor)
            .expect("FrontArmArmor");
        let g_arm = front_arm_layers(&with_grav(s), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::FrontArmArmor)
            .expect("FrontArmArmor grav");
        assert_ne!(n_arm.uv, g_arm.uv);
        assert_eq!(g_arm.uv, flip_uv_v(n_arm.uv, true));

        // football / Moon-Lord legs 140 / magilum flip ONCE (previously the
        // helper flip + body_layers final pass cancelled out).
        let mut s = state();
        s.drawing_football = true;
        let n = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Football)
            .expect("football");
        let g = body_layers(&with_grav(s), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Football)
            .expect("football grav");
        assert_eq!(g.uv, flip_uv_v(n.uv, true), "football flips once");

        let mut s = state();
        s.leg_armor = 140;
        let n = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Pants)
            .expect("legs 140");
        let g = body_layers(&with_grav(s), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Pants)
            .expect("legs 140 grav");
        assert_eq!(g.uv, flip_uv_v(n.uv, true), "legs 140 flips once");

        let mut s = state();
        s.neck = 11;
        s.light = [0.0, 0.0, 0.0];
        let n = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Magilum)
            .expect("magilum");
        let g = body_layers(&with_grav(s), &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Magilum)
            .expect("magilum grav");
        assert_eq!(g.uv, flip_uv_v(n.uv, true), "magilum flips once");
    }

    /// C0452 (wing 29 tint, Chippy offsets, Velociraptor beard frames,
    /// composite glow from `drawPlayer.body`).
    #[test]
    fn a5_c0452_wing29_chippy_beard_and_composite_glow() {
        let mt = |id: i32, frame: i32| MountDraw {
            id,
            frame,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        };
        let mut a = fixture();
        a.wings = vec![None; 52];
        a.wings[29] = Some(sheet());
        a.extra_279 = Some(sheet());
        a.acc_beard[1] = Some(sheet());
        a.armor_body = vec![None; 260];
        a.armor_body[251] = Some(sheet());

        // Wing 29 duplicate: `(255,255,255,0) * stealth² * (1-shadow) * 0.5`
        // with `drawinfo.stealth` = (1 + 10*0.5) / 11 under shroomite stealth.
        let mut s = state();
        s.wings = 29;
        s.shroomite_stealth = true;
        s.stealth = 0.5;
        s.shadow = 0.0;
        let w = wing_layers(&s, &a);
        assert_eq!(w.len(), 2);
        let st2 = (6.0f32 / 11.0).powi(2);
        assert!(
            (w[1].color[0] - 0.5 * st2).abs() < 1e-5
                && (w[1].color[1] - 0.5 * st2).abs() < 1e-5
                && (w[1].color[2] - 0.5 * st2).abs() < 1e-5
                && w[1].color[3] == 0.0,
            "{:?}",
            w[1].color
        );

        // Chippy's Headband: seated torsoOffset and the +6 grav headPosition.
        let mut s = state();
        s.face = 23;
        let base = chippys_headband_layer(&s, &a).expect("chippy");
        s.sitting = true;
        s.seat_y_offset = -4;
        let seated = chippys_headband_layer(&s, &a).expect("chippy seated");
        assert!(
            (seated.pos[1] - (base.pos[1] - 4.0)).abs() < 1e-4,
            "seat_drop: {:?} vs {:?}",
            seated.pos,
            base.pos
        );
        s.sitting = false;
        s.seat_y_offset = 0;
        s.grav_dir = -1.0;
        let grav = chippys_headband_layer(&s, &a).expect("chippy grav");
        // +6 headPosition + 4 from `(1,-2) * Directions` flip (the origin flip
        // cancels out against the mirrored rotation pivot).
        assert!(
            (grav.pos[1] - (base.pos[1] + 10.0)).abs() < 1e-4,
            "grav headPosition: {:?} vs {:?}",
            grav.pos,
            base.pos
        );

        // Velociraptor beard sub-nudges from Mount.Frame 6 / 7.
        let beard_pos = |frame: i32| -> [f32; 2] {
            let mut s = state();
            s.beard = 1;
            s.mount = Some(mt(54, frame));
            body_layers(&s, &a)
                .into_iter()
                .find(|l| l.part == PlayerPart::Beard)
                .expect("beard")
                .pos
        };
        let f0 = beard_pos(0);
        let f6 = beard_pos(6);
        let f7 = beard_pos(7);
        // Mount.Frame 6: beard +(0,2) + mount head offset (2,2) -> +(2,4).
        // Mount.Frame 7: beard +(-2,4) + mount head offset (2,0) -> +(0,4).
        assert!(
            (f6[0] - (f0[0] + 2.0)).abs() < 1e-4 && (f6[1] - (f0[1] + 4.0)).abs() < 1e-4,
            "frame 6: {f6:?} vs {f0:?}"
        );
        assert!(
            (f7[0] - f0[0]).abs() < 1e-4 && (f7[1] - (f0[1] + 4.0)).abs() < 1e-4,
            "frame 7: {f7:?} vs {f0:?}"
        );

        // The coat composite piece uses the body-227 armGlowColor cache, not
        // the coat id's own (absent) glow entry.
        let mut s = state();
        s.body_armor = 227;
        s.coat = 251;
        let mut out = Vec::new();
        push_composite_armor_piece(
            &mut out,
            &s,
            &a,
            PlayerPart::FrontArmCoat,
            Some(sheet()),
            (0, 0),
            [0.0, 0.0],
            0.0,
            false,
            true,
            s.coat,
            false,
            false,
        );
        assert_eq!(out.len(), 2, "coat base + body-227 armGlowColor clone");
        assert!((out[1].color[0] - 230.0 / 255.0).abs() < 1e-4, "{:?}", out[1].color);
        assert!((out[1].color[3] - 60.0 / 255.0).abs() < 1e-4, "{:?}", out[1].color);
    }

    /// C0456 — `PlayerDrawLayers.cs:2405-2418`: head 211's four `GlowMask[241]`
    /// copies jitter on the seeded `Utils.RandomInt` stream
    /// (`seed = miscCounter / 4 + 100`), not stacked at one point.
    #[test]
    fn a5_c0456_head211_glow_seeded_jitter() {
        let mut a = fixture();
        a.armor_head = vec![None; 300];
        a.armor_head[211] = Some(sheet());
        a.player_glow = vec![(241, Some(sheet()))];
        let mut s = state();
        s.head_armor = 211;
        s.body_frame = 0;
        s.misc_counter = 8; // seed = 8 / 4 + 100 = 102
        let out = body_layers(&s, &a);
        let glows: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::HelmetGlow)
            .collect();
        assert_eq!(glows.len(), 4);
        let mut seed = 102u64;
        let mut want = Vec::new();
        for _ in 0..4 {
            let dx = tr_core::flame::random_int(&mut seed, -10, 11) as f32 * 0.2;
            let dy = tr_core::flame::random_int(&mut seed, -14, 1) as f32 * 0.15;
            want.push([dx, dy]);
        }
        assert!(
            glows.windows(2).any(|w| (w[0].pos[0] - w[1].pos[0]).abs() > 1e-3
                || (w[0].pos[1] - w[1].pos[1]).abs() > 1e-3),
            "the four copies must not stack at one point"
        );
        let base = [
            glows[0].pos[0] - want[0][0],
            glows[0].pos[1] - want[0][1],
        ];
        for (g, off) in glows.iter().zip(&want) {
            assert!((g.pos[0] - (base[0] + off[0])).abs() < 1e-4, "{:?} vs {off:?}", g.pos);
            assert!((g.pos[1] - (base[1] + off[1])).abs() < 1e-4, "{:?} vs {off:?}", g.pos);
        }
    }

    /// C0457 — `Mount.cs:626`: `Origin.Y` uses `_data.totalFrames` (3 for the
    /// Digging Molecart), not the drawType-3 band-count override (6).
    #[test]
    fn a5_c0457_molecart_front_extra_origin_uses_total_frames() {
        let a = fixture();
        let mut s = state();
        s.mount = Some(MountDraw {
            id: 39,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let p = mount_pass(&s, &a, 3).expect("Molecart front-extra pass");
        let row = crate::mount::mount_data(39).expect("mount 39 row");
        assert_eq!(row.total_frames, 3);
        assert_eq!(p.frames, 6, "drawType 3 still slices 6 bands");
        let want = p.tex.h / (2.0 * row.total_frames as f32);
        let wrong = p.tex.h / (2.0 * p.frames as f32);
        assert!((p.origin[1] - want).abs() < 1e-4, "origin {:?} vs {want}", p.origin);
        assert!((p.origin[1] - wrong).abs() > 1.0, "must not use the 6-band count");
    }
}


/// player-draw audit (task/player-draw): pure-function tests pinning the C#
/// draw rules (`LegacyPlayerRenderer.cs:163-259` layer order,
/// `Main.cs:534-556` headgear offsets, `PlayerDrawLayers.cs:1257-1261`
/// composite shift). t1-t3 pin order/offsets; t4 pins the packed sheets the
/// vanilla arms draw.
#[cfg(test)]
mod player_draw_tests {
    use super::*;

    fn dummy(w: f32, h: f32) -> Option<BgTex> {
        Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w, h })
    }

    fn assets_all() -> PlayerAssets {
        PlayerAssets {
            projectile_861: None,
            projectile_250: None,
            extra_141: None,
            head: dummy(40.0, 1120.0),
            eye_whites: dummy(40.0, 1120.0),
            eyes: dummy(40.0, 1120.0),
            torso: dummy(80.0, 224.0),
            torso_undershirt: dummy(360.0, 224.0),
            shirt: dummy(80.0, 224.0),
            arm: dummy(360.0, 224.0),
            undershirt: dummy(80.0, 224.0),
            under_arm: dummy(360.0, 224.0),
            arm_shirt: dummy(360.0, 224.0),
            arm_hand: dummy(40.0, 1120.0),
            legs: dummy(40.0, 1120.0),
            pants: dummy(40.0, 1120.0),
            shoes: dummy(40.0, 1120.0),
            hair: dummy(40.0, 784.0),
            hair_styles: Vec::new(),
            hair_alt: dummy(40.0, 784.0),
            hair_alt_styles: Vec::new(),
            wings: Vec::new(),
            wing_glow: Vec::new(),
            player_glow: Vec::new(),
            extra_73: None,
            extra_64: None,
            extra_92: None,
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
            extra_171: None,
            extra_174: None,
            item_flame_1866: None,
            item_flames: std::collections::HashMap::new(),
            extra_105: None,
            extra_67: None,
            extra_279: None,
            extra_153: None,
            extra_261: None,
            extra_114: None,
            extra_142: None,
            extra_151: None,
            extra_205: None,
            extra_206: None,
            extra_207: None,
            extra_212: None,
            extra_213: None,
            backpacks: [None; 10],
            extra_277: None,
            extra_275: None,
            armor_head: Vec::new(),
            armor_body: Vec::new(),
            armor_body_legacy: Vec::new(),
            female_body: Vec::new(),
            armor_legs: Vec::new(),
            armor_head_spectre_hood: None,
            armor_head_spectre_mask: None,
            armor_head_party_hat: dummy(40.0, 1120.0),
            acc_neck: [None; 15],
            mount_back: std::array::from_fn(|_| None),
            mount_front: std::array::from_fn(|_| None),
            mount_back_extra: std::array::from_fn(|_| None),
            mount_front_extra: std::array::from_fn(|_| None),
            mount_back_glow: std::array::from_fn(|_| None),
            mount_back_extra_glow: std::array::from_fn(|_| None),
            mount_front_glow: std::array::from_fn(|_| None),
            mount_front_extra_glow: std::array::from_fn(|_| None),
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

    fn state(body_frame: u32, facing: f32) -> PlayerCompositeState {
        PlayerCompositeState {
            origin: [1000.0, 1000.0],
            gfx_off_y: 0.0,
            leg_frame: body_frame,
            body_frame,
            facing,
            grav_dir: 1.0,
            mouse_text_color: 255,
            swing: 0.0,
            hold_style: 0,
            use_style: 0,
            item_rotation: 0.0,
            swing_anim_ticks: 0.0,
            swing_max_ticks: 1.0,
            use_animation: 0,
            item_type: 24,
            item_uv: None,
            item_size: [0.0, 0.0],
            item_scale: 1.0,
            light: [1.0, 1.0, 1.0],
            light_bright: [1.0, 1.0, 1.0],
            light_head: [1.0, 1.0, 1.0],
            light_legs: [1.0, 1.0, 1.0],
            light_head_bright: [1.0, 1.0, 1.0],
            light_eyebrella: [1.0, 1.0, 1.0],
            female: false,
            owned_projectile_902: 0,
            head_rotation: 0.0,
            frozen: false,
            wet: false,
            held_no_wet: false,
            just_dropped_an_item: false,
            can_visually_hold: true,
            hair_dye: 0,
            skin_dye: 0,
            back: -1,
            backpack: -1,
            tail: -1,
            front_acc: -1,
            waist: -1,
            shoe_acc: -1,
            balloon: -1,
            balloon_front: -1,
            has_floating_tube: false,
            has_unicorn_horn: false,
            has_angel_halo: false,
            hand_on: -1,
            hand_off: -1,
            c_back: 0,
            c_backpack: 0,
            c_tail: 0,
            c_front: 0,
            c_waist: 0,
            c_shoe: 0,
            c_flame_waker: 0,
            c_balloon: 0,
            c_balloon_front: 0,
            c_floating_tube: 0,
            c_unicorn_horn: 0,
            c_angel_halo: 0,
            c_carpet: 0,
            c_portable_stool: 0,
            c_hand_on: 0,
            c_hand_off: 0,
            c_face: 0,
            c_face_head: 0,
            c_face_flower: 0,
            c_beard: 0,
            ess_scale: 1.0,
            disco: [1.0, 0.0, 0.0],
            stealth: 1.0,
            shroomite_stealth: false,
            set_vortex: false,
            local_misc_counter: 0,
            using_biome_torches: false,
            drawn_kind: 0,
            is_display_doll_or_inanimate: false,
            hand_position_override: None,
            selected_drawn_projectile: None,
            mount: None,
            petting_mount: false,
            mount_fishron_special_counter: 0.0,
            current_liquid_color: [0, 0, 0, 0],
            head_armor: -1,
            invis: false,
            body_armor: -1,
            leg_armor: -1,
            wears_robe: false,
            drawing_football: false,
            neck: -1,
            face: -1,
            face_head: -1,
            face_flower: -1,
            beard: -1,
            c_neck: 0,
            c_wings: 0,
            front_arm: crate::player::CompositeArmState::DISABLED,
            back_arm: crate::player::CompositeArmState::DISABLED,
            c_head: 0,
            c_body: 0,
            c_legs: 0,
            c_mount: 0,
            c_minecart: 0,
            sitting: false,
            seat_y_offset: 0,
            sleeping: false,
            full_rotation: 0.0,
            hair_color: HAIR,
            hair_style: 0,
            wings: 0,
            wing_frame: 0,
            wing_animated: false,
            dead: false,
            skin_color: SKIN,
            shirt_color: SHIRT,
            under_shirt_color: UNDER_SHIRT,
            pants_color: PANTS,
            shoe_color: SHOES,
            eye_color: EYES,
            beetle_orbs: 0,
            beetle_frame: 0,
            beetle_pos: [[0.0; 2]; 3],
            beetle_vel: [[0.0; 2]; 3],
            beetle_set: false,
            shield: -1,
            shield_raised: false,
            shield_parry_time_left: 0,
            global_time: 0.0,
            cart_mounted: false,
            happy_fun_torch_time: false,
            held_create_tile: -1,
            shadow: 0.0,
            misc_counter: 0,
            rabbit_order_frame: 0,
            baby_bird: false,
            hat_stacks_4955: 0,
            hat_stacks_205: 0,
            hat_stacks_5004: 0,
            velocity_y: 0.0,
            velocity_x: 0.0,
            advanced_shadow_pos: [[0.0; 2]; 31],
            advanced_shadow_count: 0,
            mounted_center: [0.0, 0.0],
            grappling: false,
            carpet_frame: -1,
            portable_stool: false,
            set_forbidden: false,
            forbidden_cooldown_locked: false,
            electrified: false,
            webbed: false,
            shimmering: false,
            ice_barrier: false,
            ice_barrier_frame: 0,
            eyebrella_cloud: false,
            pulley: false,
            pulley_dir: 0,
            pulley_frame: 0,
            solar_shields: 0,
            solar_shield_pos: [[0.0; 2]; 3],
            face_mask: -1,
            c_face_mask: 0,
            coat: -1,
            c_coat: 0,
            c_shield: 0,
            skin_variant: 0,
            owned_large_gems: 0,
            first_fractal_after_image: false,
            first_fractal_after_image_opacity: 1.0,
            eye_frame: 0,
            tv_screen: 3,
            body_rotation: 0.0,
            social_ghost: false,
            yoraiz0r_darkness: false,
            position: [90.0, 190.0],
            player_size: [20.0, 42.0],
            wind_for_visuals: 0.0,
            wind_in_place: false,
            mount_beams: [(-1, -1); 8],
            mount_pirate_frame: 0,
        }
    }

    /// t1 — C# order: inside 12_Skin_Composite the skin torso draws BEFORE
    /// the back arm (`PlayerDrawLayers.cs:1238` -> `:1257`); the whole
    /// 12_Skin block draws BEFORE the shirt torso 17_Torso and the head
    /// (`LegacyPlayerRenderer.cs:194/208/214`); the FRONT arm is
    /// 28_ArmOverItem AFTER torso AND head (`:239`) — one arm in front at
    /// idle, for both directions.
    #[test]
    fn t1_player_arm_layer_order_matches_csharp() {
        for facing in [1.0f32, -1.0f32] {
            let layers = assemble_layers(&state(0, facing), &assets_all());
            let idx = |p: PlayerPart| {
                layers
                    .iter()
                    .position(|l| l.part == p)
                    .unwrap_or_else(|| panic!("part {:?} missing at facing {}", p, facing))
            };
            let back = idx(PlayerPart::BackArmSkin);
            let torso = idx(PlayerPart::TorsoSkin);
            let shirt = idx(PlayerPart::Shirt);
            let head = idx(PlayerPart::Head);
            let front = idx(PlayerPart::FrontArmSkin);
            assert!(
                torso < back,
                "C# PlayerDrawLayers.cs:1238->1257: the skin torso draws BEFORE the back arm (facing {})",
                facing
            );
            assert!(
                back < shirt,
                "C# LegacyPlayerRenderer.cs:194->208: the back arm draws BEFORE the shirt torso (facing {})",
                facing
            );
            assert!(
                torso < head && shirt < head,
                "C# :208/:214 the torso draws BEFORE the head (facing {})",
                facing
            );
            assert!(
                head < front,
                "C# :239 the FRONT arm draws AFTER the head — one arm in front (facing {})",
                facing
            );
            let shoulder = idx(PlayerPart::FrontShoulderSkin);
            assert!(
                front < shoulder,
                "C# PlayerDrawSet.cs:1955-1956 compShoulderOverFrontArm=true at row 0: the shoulder over the arm (facing {})",
                facing
            );
        }
    }

    /// t2 — C# per-frame Y offsets: the head never moves
    /// (`PlayerDrawLayers.cs:2061-2068` — no headgear shift), the legs never
    /// shift, the torso and arms sit `OffsetsPlayerHeadgear.Y - 2` higher
    /// (`:1257-1261`: `vector2.Y -= 2` then `* -ToDirectionInt(false) = * 1`;
    /// `Main.cs:534-556`: rows 7-9/14-16 are 0, else 2).
    #[test]
    fn t2_player_frame_offsets_match_csharp() {
        for row in 0..20u32 {
            let s = state(row, 1.0);
            let body = body_layers(&s, &assets_all());
            let pos_of = |p: PlayerPart| {
                body.iter()
                    .position(|l| l.part == p)
                    .and_then(|i| body.get(i))
                    .unwrap_or_else(|| panic!("part {:?} missing at row {}", p, row))
                    .pos[1]
            };
            let head_y = pos_of(PlayerPart::Head);
            let torso_y = pos_of(PlayerPart::TorsoSkin);
            let legs_y = pos_of(PlayerPart::LegsSkin);
            let back_y = pos_of(PlayerPart::BackArmSkin);
            assert_eq!(head_y, 1000.0, "C# :2061-2068 the head never shifts (row {})", row);
            assert_eq!(legs_y, 1000.0, "the legs never shift (row {})", row);
            let zero_headgear = matches!(row, 7..=9 | 14..=16);
            let want = if zero_headgear { 998.0 } else { 1000.0 };
            assert_eq!(
                torso_y, want,
                "C# Main.cs:534-556 + :1257-1261 torso shift row {}",
                row
            );
            assert_eq!(back_y, want, "the back arm rides the torso's shift (row {})", row);
        }
    }

    /// t3 — no head/torso gap across the walk band (rows 7..=19): on the
    /// zero-headgear rows the torso sits 2 px ABOVE the head anchor (the
    /// vanilla compensation — the head frame's art rides 2 px up there), so
    /// the shirt always meets the chin; the diff number is pinned per row.
    #[test]
    fn t3_no_head_torso_gap() {
        for row in 7..=19u32 {
            let s = state(row, 1.0);
            let body = body_layers(&s, &assets_all());
            let pos_of = |p: PlayerPart| {
                body.iter()
                    .position(|l| l.part == p)
                    .and_then(|i| body.get(i))
                    .unwrap()
                    .pos[1]
            };
            let diff = pos_of(PlayerPart::TorsoSkin) - pos_of(PlayerPart::Head);
            let zero_headgear = matches!(row, 7..=9 | 14..=16);
            assert_eq!(
                diff,
                if zero_headgear { -2.0 } else { 0.0 },
                "C# walk row {}: head-torso offset must be exactly the vanilla shift (no empty band)",
                row
            );
            assert!(
                pos_of(PlayerPart::Head) + 56.0 >= pos_of(PlayerPart::TorsoSkin) + 28.0,
                "the head frame bottom must overlap the torso's top half (row {})",
                row
            );
        }
    }

    /// t4 — the packed sheet list must carry every piece the vanilla arm
    /// stacks draw: the under-shirt torso (`Players[skinVar, 5]`,
    /// `PlayerDrawLayers.cs:1346-1353`), the under-arm sleeve (`Players[8]`,
    /// `:1355-1360`/`:3698`) and the shirt sleeve (`Players[13]`,
    /// `:1362`/`:3702`). `make_player_assets` requests all three
    /// (entities.rs:111-113); a missing atlas entry leaves them `None` and
    /// those pieces never draw.
    #[test]
    fn t4_player_sleeve_sheets_are_packed() {
        for name in ["Player_0_5", "Player_0_8", "Player_0_13"] {
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&name),
                "C# PlayerDrawLayers.cs:1346-1362/3698-3705 draws Players[skinVar, {name}] — it must be packed into the atlas"
            );
        }
    }

    fn shield_assets() -> PlayerAssets {
        let mut a = assets_all();
        a.acc_shield = std::array::from_fn(|slot| {
            if slot == 0 { None } else { dummy(40.0, 1120.0) }
        });
        a
    }

    /// W4-f48 lane 20 — `DrawPlayer_25_Shield`'s guard + slot
    /// (`PlayerDrawLayers.cs:3057-3062`): `shield <= 0 || >= 13` draws
    /// nothing; a live slot draws the body sprite at the plain body anchor
    /// (the `height − bodyFrame.Height + 4` collapse), full tint.
    #[test]
    fn w4_f48_shield_layer_guard_and_body_anchor() {
        let a = shield_assets();
        for slot in [-1i16, 0, 13, 99] {
            let s = PlayerCompositeState { shield: slot, ..state(0, 1.0) };
            assert!(shield_layers(&s, &a).is_empty(), "slot {slot} draws nothing");
        }
        let s = PlayerCompositeState { shield: 1, ..state(0, 1.0) };
        let out = shield_layers(&s, &a);
        assert_eq!(out.len(), 1, "the idle shield is one sprite");
        assert_eq!(out[0].part, PlayerPart::Shield);
        // The body anchor: origin (1000,1000) — no +4 shift (the C#'s
        // `42 − 56 + 4 = −10` + the +28 bodyVect cancel to the sheet box).
        assert_eq!(out[0].pos, [1000.0, 1000.0]);
        assert_eq!(out[0].size, [40.0, 56.0]);
        assert_eq!(out[0].color, [1.0, 1.0, 1.0, 1.0]);
        // Facing −1 mirrors the quad.
        let sf = PlayerCompositeState { shield: 1, ..state(0, -1.0) };
        let f = &shield_layers(&sf, &a)[0];
        assert!(f.uv[0] > f.uv[2], "mirrored quad {:?}", f.uv);
        // A missing sheet skips (the null-texture guard).
        let s9 = PlayerCompositeState { shield: 9, ..state(0, 1.0) };
        let mut a9 = shield_assets();
        a9.acc_shield[9] = None;
        assert!(shield_layers(&s9, &a9).is_empty());
    }

    /// W4-f48 lane 20 — the raised pose (`PlayerDrawLayers.cs:3064-3097`):
    /// the −4y lift, the four alpha-0 ghosts at radius `2.5 + 1.5·sin(2πt)`
    /// quarter-turn apart, tint `×(0.45 − 0.15·sin)`. At t = 0 the sine is
    /// 0: radius 2.5, scale 0.45, ghosts at +x/+y/−x/−y of the lifted
    /// centre. The pulse overlay is dead code in the C# (no cache Add) —
    /// 4 ghosts + 1 body = 5 sprites, not 6.
    #[test]
    fn w4_f48_shield_raised_lifts_and_orbits_four_ghosts() {
        let a = shield_assets();
        let s = PlayerCompositeState {
            shield: 5,
            shield_raised: true,
            global_time: 0.0,
            ..state(0, 1.0)
        };
        let out = shield_layers(&s, &a);
        assert_eq!(out.len(), 5, "4 ghosts + body, no pulse (dead code)");
        // The lifted centre: (1020, 1028 − 4) = (1020, 1024).
        let center = [1020.0f32, 1024.0f32];
        for (k, (off_x, off_y)) in [(2.5f32, 0.0f32), (0.0, 2.5), (-2.5, 0.0), (0.0, -2.5)]
            .into_iter()
            .enumerate()
        {
            let g = &out[k];
            assert_eq!(g.color, [0.45, 0.45, 0.45, 0.0], "ghost {k} alpha-0 tint");
            assert!((g.pos[0] - (center[0] + off_x - 20.0)).abs() < 1e-3);
            assert!((g.pos[1] - (center[1] + off_y - 28.0)).abs() < 1e-3);
        }
        // The body sprite rides the lift too, full tint.
        assert_eq!(out[4].pos, [1000.0, 996.0]);
        assert_eq!(out[4].color, [1.0, 1.0, 1.0, 1.0]);
        // t = 0.25: sin(π/2) = 1 → radius 4, scale 0.3.
        let s2 = PlayerCompositeState { global_time: 0.25, ..s };
        let out2 = shield_layers(&s2, &a);
        assert!((out2[0].pos[0] - (center[0] + 4.0 - 20.0)).abs() < 1e-3);
        assert!((out2[0].color[0] - 0.3).abs() < 1e-6, "0.45 − 0.15");
        assert_eq!(out2[0].color[3], 0.0);
    }

    /// W4-f48 lane 20 — the parry echo (`PlayerDrawLayers.cs:3107-3123`):
    /// `num4 = parryTimeLeft/20`, push `×1.5·num4` away from the hitbox
    /// centre, scale `1 + 1.5·num4`, RGB fade `×(1−num4)`, alpha
    /// `×(1−num4)²` (the double multiply). At parryTimeLeft 10: num4 0.5,
    /// num5 0.75, scale 1.75, fade 0.5. The lifted centre (1020, 1024) vs
    /// the hitbox centre (1020, 1031): the push is (0, −5.25).
    #[test]
    fn w4_f48_shield_parry_echo_pushes_scales_and_fades() {
        let a = shield_assets();
        let s = PlayerCompositeState {
            shield: 9,
            shield_raised: true,
            shield_parry_time_left: 10,
            ..state(0, 1.0)
        };
        let out = shield_layers(&s, &a);
        assert_eq!(out.len(), 6, "4 ghosts + body + echo");
        let echo = &out[5];
        // Centre (1020, 1024 − 5.25) = (1020, 1018.75); the scaled
        // top-left = centre − (20, 28)·1.75.
        assert!((echo.pos[0] - (1020.0 - 35.0)).abs() < 1e-3);
        assert!((echo.pos[1] - (1018.75 - 49.0)).abs() < 1e-3);
        assert_eq!(echo.size, [70.0, 98.0]);
        assert_eq!(echo.color, [0.5, 0.5, 0.5, 0.25]);
        // No window: no echo (5 sprites).
        let s0 = PlayerCompositeState { shield_parry_time_left: 0, ..s };
        assert_eq!(shield_layers(&s0, &a).len(), 5);
        // Not raised: the echo refuses even with a live window.
        let su = PlayerCompositeState { shield_raised: false, ..s };
        assert_eq!(shield_layers(&su, &a).len(), 1);
    }

    /// W4-f48 lane 20 — the layer slot (`LegacyPlayerRenderer.cs:228-238`):
    /// `DrawPlayer_25_Shield` sits after the body stack and BEFORE the
    /// BehindFrontArm held item; the cart's last-two reverse
    /// (`PlayerDrawLayers.cs:3124-3127`) swaps the final two shield
    /// entries (body + echo).
    #[test]
    fn w4_f48_shield_slots_before_the_held_item_and_cart_reverses() {
        let mut a = shield_assets();
        a.acc_shield[1] = dummy(40.0, 1120.0);
        let mut s = PlayerCompositeState {
            shield: 1,
            shield_raised: true,
            shield_parry_time_left: 10,
            // `hold_style != 0` keeps the item in the hand at rest
            // (`PlayerDrawLayers.cs:3183`); without it the held-item
            // layer is empty and the slot order has nothing to compare.
            hold_style: 1,
            item_uv: Some([0.0, 0.0, 1.0, 1.0]),
            item_size: [16.0, 16.0],
            ..state(0, 1.0)
        };
        let out = assemble_layers(&s, &a);
        let shield_last = out.iter().rposition(|l| l.part == PlayerPart::Shield).unwrap();
        let item = out.iter().position(|l| l.part == PlayerPart::HeldItem).unwrap();
        assert!(shield_last < item, "the shield draws before the held item");
        // The cart reverse (`PlayerDrawLayers.cs:3124-3127`) swaps the last two
        // entries of the GLOBAL draw cache — `assemble_layers` performs it
        // after the shield sprites join the composite list.
        let shield_of = |v: &[LayerSprite]| -> Vec<LayerSprite> {
            v.iter()
                .filter(|l| l.part == PlayerPart::Shield)
                .copied()
                .collect()
        };
        let plain = shield_of(&assemble_layers(&s, &a));
        s.cart_mounted = true;
        let cart = shield_of(&assemble_layers(&s, &a));
        assert_eq!(cart[4], plain[5], "the echo moves ahead of the body");
        assert_eq!(cart[5], plain[4]);
        // The packed-sheet census: all twelve strips ride the atlas.
        for slot in 1..=12 {
            let name = format!("Acc_Shield_{slot}");
            assert!(
                crate::assets::STATIC_SHEET_NAMES.contains(&name.as_str()),
                "{name} must be packed"
            );
        }
    }

    /// F6-1 — the wing band geometry: rows/offset/frame and the
    /// no-`GlobalBrightness` tint of `colorArmorBody`.
    #[test]
    fn f6_1_wings_draw_the_animated_band_at_the_body_anchor() {
        let mut a = assets_all();
        a.wings = vec![None; 45];
        a.wings[1] = dummy(360.0, 224.0); // 360x224 → 4 rows of 56
        a.wings[22] = dummy(360.0, 224.0);
        a.wings[40] = dummy(360.0, 224.0);
        a.wings[44] = dummy(360.0, 224.0);
        a.item_flame_1866 = dummy(360.0, 224.0);
        a.extra_171 = dummy(360.0, 224.0);
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        s.wings = 1;
        s.wing_frame = 2;
        s.light = [0.4, 0.4, 0.4];
        s.light_bright = [1.0, 1.0, 1.0];
        let w = wing_layers(&s, &a);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].part, PlayerPart::Wings);
        // `Rectangle(0, H/4*frame, W, H/4)` and `Height -= 2` crop is only
        // for the special arms; the default band is the full 56.
        assert_eq!(w[0].size, [360.0, 56.0]);
        assert!((w[0].uv[1] - 0.5).abs() < 1e-6);
        assert!((w[0].uv[3] - 0.75).abs() < 1e-6);
        // vector = origin + (20,31); default arm adds (-9, 2); origin is the
        // band centre (W/2, H/8).
        assert!((w[0].pos[0] - (100.0 + 20.0 - 9.0 - 180.0)).abs() < 1e-5);
        assert!((w[0].pos[1] - (200.0 + 31.0 + 2.0 - 28.0)).abs() < 1e-5);
        // F6-24: the wing tint is `colorArmorBody`, i.e. the raw light.
        assert!((w[0].color[0] - 0.4).abs() < 1e-6);
        // The AlwaysAnimated styles (22) hide while grounded; 40/44 are in
        // the ArmorIDs table but their layer arms do NOT gate on it.
        s.wings = 22;
        s.wing_animated = false;
        assert!(wing_layers(&s, &a).is_empty());
        s.wing_animated = true;
        // `PlayerDrawLayers.cs:682-702`: 7 `ItemFlame[1866]` trail sprites
        // (shadow 0, not grappling) ahead of the base band.
        let w22 = wing_layers(&s, &a);
        assert_eq!(w22.len(), 8, "7 ItemFlame[1866] trail sprites + base band");
        for l in &w22[..7] {
            assert_eq!(l.size, [360.0, 30.0], "Wings H/7 - 2 source rect");
        }
        assert_eq!(w22[7].size, [360.0, 32.0], "the 7-row base band");
        assert!((w22[0].color[0] - 250.0 / 255.0).abs() < 1e-6);
        assert!((w22[0].color[3] - 150.0 / 255.0).abs() < 1e-6);
        assert!((w22[6].color[0] - 190.0 / 255.0).abs() < 1e-6);
        // Grappling suppresses the trail (`:682`).
        s.grappling = true;
        assert_eq!(wing_layers(&s, &a).len(), 1, "grappling drops the trail");
        s.grappling = false;
        // 40: the comet loop draws 6 sub-bands grounded (k 8..14), 8 airborne.
        s.wings = 40;
        s.wing_animated = false;
        let w40 = wing_layers(&s, &a);
        assert_eq!(w40.len(), 6, "40 draws 6 comet sub-bands while grounded");
        assert_eq!(w40[0].size, [358.0, 14.0], "14-row band, 2-px crop");
        assert!(
            (w40[0].uv[1] - 8.0 * 16.0 / 224.0).abs() < 1e-6,
            "{:?}",
            w40[0].uv
        );
        s.velocity_y = 1.0;
        assert_eq!(wing_layers(&s, &a).len(), 8, "8 sub-bands airborne");
        s.velocity_y = 0.0;
        // 44's base band: the default arm (7 rows, anchor `vector + (-9, 2)`,
        // `colorArmorBody`) at this fixture's 360x224 sheet → 32-px band,
        // origin `(180, 16)`, frame 2 spans v 2/7..3/7; plus the
        // `PlayerRainbowWings` overlay (`PlayerDrawLayers.cs:1024-1035`) from
        // the `Extra[171]` sheet.
        s.wings = 44;
        let w44 = wing_layers(&s, &a);
        assert_eq!(w44.len(), 2, "base band + PlayerRainbowWings overlay");
        assert_eq!(w44[0].part, PlayerPart::Wings);
        assert_eq!(w44[0].size, [360.0, 32.0], "44 uses the 7-row band");
        assert!((w44[0].uv[1] - 2.0 / 7.0).abs() < 1e-6, "{:?}", w44[0].uv);
        assert!((w44[0].uv[3] - 3.0 / 7.0).abs() < 1e-6, "{:?}", w44[0].uv);
        assert!(
            (w44[0].pos[0] - (100.0 + 20.0 - 9.0 - 180.0)).abs() < 1e-5,
            "{:?}",
            w44[0].pos
        );
        assert!(
            (w44[0].pos[1] - (200.0 + 31.0 + 2.0 - 16.0)).abs() < 1e-5,
            "{:?}",
            w44[0].pos
        );
        assert!((w44[0].color[0] - 0.4).abs() < 1e-6, "colorArmorBody tint");
        assert_eq!(w44[0].color[3], 1.0);
        // The overlay sprite: same anchor/band, `White * stealth`.
        assert_eq!(w44[1].part, PlayerPart::Wings);
        assert_eq!(w44[1].size, [360.0, 32.0], "overlay 7-row band");
        assert!((w44[1].uv[1] - 2.0 / 7.0).abs() < 1e-6, "{:?}", w44[1].uv);
        assert_eq!(w44[1].color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(w44[1].pos, w44[0].pos);
    }

    /// Audit 4 (p00775) — the wing arms fixed against `PlayerDrawLayers.cs`:
    /// Ghost Wings (28) row from `miscCounter/5%4` plus the `Extra[38]`
    /// `Lerp(colorArmorBody, White, 0.5)` overlay; style 11 alpha clamped to
    /// `Main.gFade`; 27/30 glow × stealth; 43 glow × stealth² at shadow 0
    /// only; 31's 4 orbit + 1 centre copies; 45's 4 orbit copies at shadow 0;
    /// 29's 1.06 alpha-0 duplicate; 23's Flames[8] overlay; 51/47 stealth
    /// factors.
    #[test]
    fn p00775_wing_overlays_frames_and_stealth_factors() {
        let mut a = assets_all();
        a.wings = vec![None; 52];
        for id in [11, 23, 27, 28, 29, 31, 43, 45, 47, 51] {
            a.wings[id] = dummy(360.0, 224.0);
        }
        a.extra_38 = dummy(360.0, 224.0);
        a.flame_8 = dummy(360.0, 224.0);
        a.wing_glow = vec![
            (92, dummy(360.0, 224.0)),
            (272, dummy(360.0, 224.0)),
            (366, dummy(360.0, 224.0)),
        ];
        let mut s = state(0, 1.0);
        s.light = [0.4, 0.4, 0.4];
        s.shadow = 0.0;
        // A07-0054: layer colours read the derived `drawinfo.stealth`; with
        // set_vortex + shadow 0 it equals the raw 0.5 / 1.0 used below.
        s.set_vortex = true;
        // 28: frame from miscCounter / 5 % 4, not wingFrame; + Extra[38].
        // Ghost Wings gate on ShouldDrawWingsThatAreAlwaysAnimated
        // (`PlayerDrawLayers.cs:707`), so arm the airborne flag first.
        s.wing_animated = true;
        s.wings = 28;
        s.wing_frame = 0;
        s.misc_counter = 12; // 12 / 5 = 2
        let w28 = wing_layers(&s, &a);
        assert_eq!(w28.len(), 2, "band + Extra[38]");
        assert!((w28[0].uv[1] - 2.0 / 4.0).abs() < 1e-6, "{:?}", w28[0].uv);
        let lerp = (0.4 + 1.0) * 0.5;
        assert!((w28[1].color[0] - lerp).abs() < 1e-6, "{:?}", w28[1].color);
        assert_eq!(w28[1].size, w28[0].size);
        // 11: alpha clamp to Main.gFade (steady-state 100..151) at shadow 0.
        s.wings = 11;
        let w11 = wing_layers(&s, &a);
        let g_fade = crate::item::main_g_fade(s.global_time) as f32 / 255.0;
        assert!((w11[0].color[3] - g_fade).abs() < 1e-6, "{:?}", w11[0].color);
        assert!(w11[0].color[3] < 0.6, "wing 11 is always translucent");
        // 31: base + 4 orbit copies + 1 centre copy (`:1083-1098`).
        s.wings = 31;
        s.stealth = 1.0;
        assert_eq!(wing_layers(&s, &a).len(), 6);
        // 45: base + 4 orbit copies at shadow 0; none at shadow > 0.
        s.wings = 45;
        s.wing_animated = true;
        assert_eq!(wing_layers(&s, &a).len(), 5);
        s.shadow = 0.5;
        assert_eq!(wing_layers(&s, &a).len(), 1, "shadow != 0 drops the orbits");
        s.shadow = 0.0;
        // 23: base + Flames[8] overlay tinted 200/255 * stealth².
        s.wings = 23;
        s.stealth = 0.5;
        let w23 = wing_layers(&s, &a);
        assert_eq!(w23.len(), 2);
        assert!((w23[1].color[0] - 200.0 / 255.0 * 0.25).abs() < 1e-6);
        // 27 glow scales by stealth; 43 glow scales by stealth² and is
        // gated on shadow == 0.
        s.wings = 27;
        let w27 = wing_layers(&s, &a);
        assert_eq!(w27.len(), 2);
        assert!((w27[1].color[3] - 127.0 / 255.0 * 0.5).abs() < 1e-6);
        s.wings = 43;
        s.stealth = 1.0;
        assert_eq!(wing_layers(&s, &a).len(), 3, "band + 2 glow copies");
        s.shadow = 0.5;
        assert_eq!(wing_layers(&s, &a).len(), 1, "43 glow needs shadow == 0");
        s.shadow = 0.0;
        // 29: base + alpha-0 1.06 duplicate.
        s.wings = 29;
        let w29 = wing_layers(&s, &a);
        assert_eq!(w29.len(), 2);
        assert_eq!(w29[1].color, [0.5, 0.5, 0.5, 0.0]);
        assert!((w29[1].size[0] - 360.0 * 1.06).abs() < 1e-3);
        // 47 glow: white * stealth² with A = 180 only at stealth 1/shadow 0.
        s.wings = 47;
        let w47 = wing_layers(&s, &a);
        assert_eq!(w47.last().unwrap().color, [1.0, 1.0, 1.0, 180.0 / 255.0]);
        s.stealth = 0.5;
        let w47s = wing_layers(&s, &a);
        assert_eq!(w47s.last().unwrap().color, [0.25, 0.25, 0.25, 0.0]);
        // 51: tint follows the Luna miscCounter remap * stealth².
        s.wings = 51;
        s.stealth = 1.0;
        s.misc_counter = 50; // WrappedLerp peak -> 1.0
        let w51 = wing_layers(&s, &a);
        assert!((w51[0].color[0] - 1.0).abs() < 1e-6, "{:?}", w51[0].color);
        assert!((w51[0].color[3] - 100.0 / 255.0).abs() < 1e-6);
    }

    /// Audit 4 (p01941) — wing glow overlays: 47 reuses the 2-px cropped
    /// `rectangle4` (`:805-811`), 36 draws the 1.06 base + four orbiting
    /// `GlowMask[213]` copies (`:1070-1081`), 38 uses `ArkhalisColor * stealth`
    /// (`:1044`).
    #[test]
    fn p01941_wing_glow_47_crop_36_orbit_38_arkhalis() {
        let mut a = assets_all();
        a.wings = vec![None; 52];
        for id in [36, 38, 47] {
            a.wings[id] = dummy(360.0, 224.0);
        }
        a.wing_glow = vec![
            (213, dummy(360.0, 224.0)),
            (251, dummy(360.0, 224.0)),
            (366, dummy(360.0, 224.0)),
        ];
        let mut s = state(0, 1.0);
        s.origin = [1000.0, 2000.0];
        s.light = [0.4, 0.4, 0.4];
        // A07-0054: derived `drawinfo.stealth` = 0.5 with set_vortex + shadow 0.
        s.set_vortex = true;
        s.stealth = 0.5;
        s.shadow = 0.0;
        // 47: the glow reuses the 2-px cropped rectangle and origin
        // `((W-2)/2, (band-2)/2)` (360x224 / 11 rows = 20 px band).
        s.wings = 47;
        let w47 = wing_layers(&s, &a);
        assert_eq!(w47.len(), 2);
        let g47 = *w47.last().unwrap();
        assert_eq!(g47.size, [358.0, 18.0]);
        assert_eq!(w47[0].size, g47.size, "base and glow share rectangle4");
        assert!((g47.uv[2] - 358.0 / 360.0).abs() < 1e-6, "{:?}", g47.uv);
        assert!((g47.uv[3] - 18.0 / 224.0).abs() < 1e-6, "{:?}", g47.uv);
        assert_eq!(g47.pos, w47[0].pos, "origin ((W-2)/2, (band-2)/2)");
        // 38: ArkhalisColor (underShirtColor, A = 180) * stealth.
        s.wings = 38;
        s.under_shirt_color = [0.2, 0.4, 0.6];
        let w38 = wing_layers(&s, &a);
        assert_eq!(w38.len(), 2);
        let g38 = w38[1].color;
        assert!((g38[0] - 0.1).abs() < 1e-6, "{:?}", g38);
        assert!((g38[1] - 0.2).abs() < 1e-6, "{:?}", g38);
        assert!((g38[2] - 0.3).abs() < 1e-6, "{:?}", g38);
        assert!((g38[3] - 180.0 / 255.0 * 0.5).abs() < 1e-6, "{:?}", g38);
        // 36: alpha-0 base at scale 1.06 + four orbit copies at
        // `(0, 2 - 2*shadow).RotatedBy(m*PI/2)` around the anchor, tinted
        // `(127,127,127,127) * stealth`.
        s.wings = 36;
        let w36 = wing_layers(&s, &a);
        assert_eq!(w36.len(), 6, "band + 1.06 base glow + 4 orbit copies");
        assert!(
            (w36[1].size[0] - 360.0 * 1.06).abs() < 1e-3,
            "{:?}",
            w36[1].size
        );
        assert_eq!(w36[1].color[3], 0.0);
        let cx = w36[0].pos[0] + w36[0].size[0] / 2.0;
        let cy = w36[0].pos[1] + w36[0].size[1] / 2.0;
        let c = 127.0 / 255.0 * 0.5;
        let offsets = [[0.0, 2.0], [-2.0, 0.0], [0.0, -2.0], [2.0, 0.0]];
        for (i, off) in offsets.iter().enumerate() {
            let l = w36[2 + i];
            assert_eq!(l.color, [c, c, c, c]);
            let lcx = l.pos[0] + 180.0;
            let lcy = l.pos[1] + 28.0;
            assert!((lcx - (cx + off[0])).abs() < 1e-5, "{i}: {lcx} vs {}", cx + off[0]);
            assert!((lcy - (cy + off[1])).abs() < 1e-5, "{i}: {lcy} vs {}", cy + off[1]);
        }
        // At shadow 0.5 the orbit collapses to `(0, 1)`.
        s.shadow = 0.5;
        let w36s = wing_layers(&s, &a);
        assert!((w36s[3].pos[0] + 180.0 - (cx - 1.0)).abs() < 1e-5);
    }

    /// c2150 (a16-224) — `PlayerDrawLayers.cs:923`: `new Vector2(Width() / 2,
    /// Height() / rows / 2)` is C# integer arithmetic, so an odd band height
    /// (`H = 70, rows = 10` -> band 7) truncates the Y origin to 3, not 3.5.
    #[test]
    fn wing_origin_integer_divides_the_band_height() {
        let odd = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 100.0,
            h: 70.0,
        };
        assert_eq!(wing_origin(&odd, 10), [50.0, 3.0]);
        let even = BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 360.0,
            h: 224.0,
        };
        assert_eq!(wing_origin(&even, 4), [180.0, 28.0]);
        // A bad row count clamps to 1 (`rows.max(1)`).
        assert_eq!(wing_origin(&odd, 0), [50.0, 35.0]);
    }

    /// F6-2 — the mount front sits above the body but under the shield, the
    /// held item and the front-arm composite.
    #[test]
    fn f6_2_mount_front_draws_under_the_shield_and_front_arm() {
        let mut a = assets_all();
        a.mount_back = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.mount_front = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.acc_shield[1] = dummy(40.0, 1120.0);
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            player_offset: 30,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.shield = 1;
        let out = assemble_layers(&s, &a);
        let front = out
            .iter()
            .rposition(|sp| sp.part == PlayerPart::Mount)
            .unwrap();
        let shield = out
            .iter()
            .position(|sp| sp.part == PlayerPart::Shield)
            .unwrap();
        let arm = out
            .iter()
            .position(|sp| sp.part == PlayerPart::FrontArmSkin)
            .unwrap();
        assert!(front < shield, "mount front under the shield");
        assert!(shield < arm, "shield under the front-arm composite");
    }

    /// F6-4 — `backHairDraw` splits the 54-px hair: a 26-px fringe in front
    /// and the full strip behind the body.
    #[test]
    fn f6_4_back_hair_splits_into_a_front_fringe_and_a_back_strip() {
        let a = assets_all();
        let mut s = state(0, 1.0);
        s.hair_style = 51; // backHairDraw (`Player.cs:17016`)
        s.head_armor = -1;
        let body = body_layers(&s, &a);
        let hair = body.iter().find(|l| l.part == PlayerPart::Hair).unwrap();
        assert_eq!(hair.size, [40.0, 26.0], "the front keeps the 26-px fringe");
        assert!(
            back_hair_layer(&s, &a).is_some(),
            "the rest draws as 01_BackHair"
        );
        let out = assemble_layers(&s, &a);
        let back = out
            .iter()
            .position(|l| l.part == PlayerPart::BackHair)
            .expect("back strip");
        let torso = out
            .iter()
            .position(|l| l.part == PlayerPart::TorsoSkin)
            .unwrap();
        let front = out.iter().position(|l| l.part == PlayerPart::Hair).unwrap();
        assert!(back < torso && torso < front, "behind the body");
        // A short style keeps the full 54-px front and no back strip.
        s.hair_style = 0;
        assert!(back_hair_layer(&s, &a).is_none());
        let hair = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Hair)
            .unwrap();
        assert_eq!(hair.size, [40.0, 54.0]);
    }

    /// F6-21 — mounts 52/55/56/61 hide the whole player, 54 keeps only the
    /// head/helmet and draws it AFTER the mount front.
    #[test]
    fn f6_21_ride_mounts_hide_the_body() {
        let mut a = assets_all();
        a.mount_back = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.mount_front = std::array::from_fn(|_| dummy(360.0, 224.0));
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        s.mount = Some(MountDraw {
            id: 52,
            frame: 0,
            player_offset: 0,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        // `PlayerDrawSet.cs:1689-1693`: `hideEntirePlayer` sets the body/armour
        // tints to `Color.Transparent` (0,0,0,0) but KEEPS the layers in the
        // draw cache. Only the mount (and its hard-coded-colour overlays) stay
        // opaque. Assert that the body layers are PRESENT and transparent:
        // `all()` over an empty iterator would pass vacuously if a layer were
        // dropped instead of blanked.
        assert!(
            out.iter()
                .all(|l| l.part == PlayerPart::Mount || l.color == [0.0, 0.0, 0.0, 0.0]),
            "the Wolf hides the whole player: {:?}",
            out.iter().map(|l| (l.part, l.color)).collect::<Vec<_>>()
        );
        for part in [
            PlayerPart::TorsoSkin,
            PlayerPart::Head,
            PlayerPart::LegsSkin,
        ] {
            let v: Vec<_> = out.iter().filter(|l| l.part == part).collect();
            assert!(
                !v.is_empty(),
                "the Wolf keeps the {part:?} layer in the cache (blanked, not removed)"
            );
            assert!(
                v.iter().all(|l| l.color == [0.0, 0.0, 0.0, 0.0]),
                "{part:?} must be fully transparent: {:?}",
                v.iter().map(|l| l.color).collect::<Vec<_>>()
            );
        }
        // `PlayerDrawLayers.cs:2102-2117`/`:2143`/`:2162`/`:2422`: `flag4` is
        // false on the Wolf (`MountID.Sets.PlayerIsHidden[52]`), so the head
        // layer adds neither the helmet nor any hair arm.
        assert!(
            !out.iter().any(|l| l.part == PlayerPart::Hair),
            "flag4 drops the hair arm on the Wolf"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::Mount && l.color != [0.0, 0.0, 0.0, 0.0]),
            "the mount itself stays opaque"
        );
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            player_offset: 0,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        // A helmet is the only player layer 54 leaves visible.
        a.armor_head = vec![None, None, None, None, None, dummy(40.0, 1120.0)];
        s.head_armor = 5;
        let out = assemble_layers(&s, &a);
        // 54's `hideEntirePlayerExceptHelmetsAndFaceAccessories`
        // (`PlayerDrawSet.cs:1689-1693`) makes the head/eyes/hair transparent
        // (hideHair) while leaving the helmet/face set drawn (`:2049-2055`).
        // `hidden` requires the layer to EXIST (blanked, not dropped): the
        // vacuous `all()` over an empty iterator would also pass if a layer
        // vanished from the cache.
        let hidden = |p: PlayerPart| {
            let v: Vec<_> = out.iter().filter(|l| l.part == p).collect();
            assert!(
                !v.is_empty(),
                "{p:?} must still be in the draw cache on mount 54 (blanked, not dropped)"
            );
            v.iter().all(|l| l.color == [0.0, 0.0, 0.0, 0.0])
        };
        // `DrawPlayer_21_Head_TheFace` (`PlayerDrawLayers.cs:2579-2639`): on the
        // Velociraptor (`mountHandlesHeadDraw`) the first branch runs and the
        // skin head/eye-whites/eyes arm is an else-if, so those three layers
        // are never pushed.
        for part in [PlayerPart::Head, PlayerPart::EyeWhites, PlayerPart::Eyes] {
            assert!(
                !out.iter().any(|l| l.part == part),
                "{part:?} must not be pushed on mount 54"
            );
        }
        assert!(hidden(PlayerPart::TorsoSkin));
        assert!(hidden(PlayerPart::LegsSkin));
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::Helmet && l.color != [0.0, 0.0, 0.0, 0.0]),
            "the helmet stays"
        );
        let front = out
            .iter()
            .rposition(|l| l.part == PlayerPart::Mount)
            .unwrap();
        let helmet = out
            .iter()
            .position(|l| l.part == PlayerPart::Helmet)
            .unwrap();
        assert!(helmet > front, "54 re-draws the helmet over the mount front");
        // C0452: on 54 `hideEntirePlayerExceptHelmetsAndFaceAccessories` sets
        // `hideHair` (`PlayerDrawSet.cs:1689-1691`, `:1785-1789`), zeroing
        // `hairFrontFrame.Height`: even a bare head draws no front hair.
        // (The old test encoded the buggy "hideHair only gates 01_BackHair"
        // reading; `colorHair` is indeed not blanked, but the frame is empty.)
        s.head_armor = -1;
        let bare = assemble_layers(&s, &a);
        assert!(
            bare.iter().all(|l| l.part != PlayerPart::Hair),
            "54 hides the 21_Head front hair via hideHair (hairFrontFrame.Height = 0)"
        );
    }

    /// audit4 p00778 — `DrawPlayer_21_Head` (`PlayerDrawLayers.cs:2102-2117`,
    /// `:2143`, `:2259-2262`, `:2579-2639`) and its sprite rotation
    /// (`:2595`/`:2617-2623`): `flag4` hides the hair/helmet on mount 54 and
    /// the `PlayerIsHidden` mounts, the Velociraptor never pushes the skin
    /// head/eye layers, invis skips helmets 38/39, and the head layers rotate
    /// by `headRotation`.
    #[test]
    fn a4_p00778_head_flag4_mount_gate_invis_and_rotation() {
        let mut a = assets_all();
        a.armor_head = vec![None; 40];
        a.armor_head[5] = dummy(40.0, 1120.0);
        a.armor_head[38] = dummy(40.0, 1120.0);
        let mut s = state(0, 1.0);
        s.head_armor = -1;
        s.hair_style = 0;
        let mount54 = MountDraw {
            id: 54,
            frame: 0,
            player_offset: 0,
            frame_extra: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        };
        s.mount = Some(mount54);
        // Velociraptor: the mount branch replaces the skin head/eyes arm.
        let out = body_layers(&s, &a);
        for part in [PlayerPart::Head, PlayerPart::EyeWhites, PlayerPart::Eyes] {
            assert!(
                !out.iter().any(|l| l.part == part),
                "{part:?} must not draw on mount 54"
            );
        }
        // No head slot (`-1`): flag4 stays true, but mount 54's hideHair
        // (`PlayerDrawSet.cs:1689-1691,1785-1789`) zeroes the hair frame.
        assert!(!out.iter().any(|l| l.part == PlayerPart::Hair));
        // Head slots 0 / 28 are outside `CanDrawOnVelociraptorMount`: flag4
        // clears and neither the hair nor the helmet draws.
        for head in [0i16, 28] {
            s.head_armor = head;
            let out = body_layers(&s, &a);
            assert!(
                !out.iter().any(|l| l.part == PlayerPart::Hair),
                "flag4 drops the hair for head {head} on mount 54"
            );
            assert!(
                !out.iter().any(|l| l.part == PlayerPart::Helmet),
                "flag4 drops the helmet for head {head} on mount 54"
            );
        }
        // `PlayerIsHidden` mounts (Wolf 52): flag4 drops the front hair.
        s.mount = Some(MountDraw { id: 52, ..mount54 });
        let out = body_layers(&s, &a);
        assert!(!out.iter().any(|l| l.part == PlayerPart::Hair));
        s.mount = None;
        // `!(invis & flag3)`: heads 38/39 skip the helmet only while invis.
        s.head_armor = 38;
        s.invis = true;
        assert!(
            !body_layers(&s, &a)
                .iter()
                .any(|l| l.part == PlayerPart::Helmet)
        );
        s.invis = false;
        assert!(
            body_layers(&s, &a)
                .iter()
                .any(|l| l.part == PlayerPart::Helmet)
        );
        // headRotation reaches the head/eyes/hair DrawData rotations.
        s.head_armor = -1;
        s.head_rotation = 0.25;
        let out = body_layers(&s, &a);
        for part in [
            PlayerPart::Head,
            PlayerPart::EyeWhites,
            PlayerPart::Eyes,
            PlayerPart::Hair,
        ] {
            let l = out.iter().find(|l| l.part == part).expect("layer");
            assert_eq!(l.rotation, 0.25, "{part:?} rotation");
        }
    }

    /// F6-24 — only hair and the held item take the `GlobalBrightness` ×1.2;
    /// the body/armour tint uses the raw engine light.
    #[test]
    fn f6_24_body_skips_the_global_brightness_factor() {
        let a = assets_all();
        let mut s = state(0, 1.0);
        s.head_armor = -1;
        s.hair_style = 0;
        s.light = [0.5, 0.5, 0.5];
        s.light_bright = [0.6, 0.6, 0.6];
        s.light_head = [0.5, 0.5, 0.5];
        s.light_legs = [0.5, 0.5, 0.5];
        s.light_head_bright = [0.6, 0.6, 0.6];
        s.skin_color = [1.0, 0.0, 0.0];
        s.hair_color = [1.0, 0.0, 0.0];
        let body = body_layers(&s, &a);
        let head = body.iter().find(|l| l.part == PlayerPart::Head).unwrap();
        let hair = body.iter().find(|l| l.part == PlayerPart::Hair).unwrap();
        assert!((head.color[0] - 0.5).abs() < 1e-6, "body: no ×1.2");
        assert!((hair.color[0] - 0.6).abs() < 1e-6, "hair: ×1.2");
    }

    /// f6-mounts-p2 — `Mount.Draw` drawType 1/3: the extra strips load and
    /// sample `_frameExtra` / the body row per mount type (`Mount.cs:5568-
    /// 5784`), and Rudolph's drawType 3 uses `Color.White` (`:5793-5797`).
    #[test]
    fn f6m_extra_mount_strips_pick_the_vanilla_frame_and_tint() {
        let mut a = assets_all();
        a.mount_back = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.mount_front = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.mount_back_extra = std::array::from_fn(|_| dummy(360.0, 224.0));
        a.mount_front_extra = std::array::from_fn(|_| dummy(360.0, 224.0));
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        s.light = [0.4, 0.5, 0.6];
        // Bee (5): drawType 1 (the wings) samples `_frameExtra` with the row's
        // 12-frame strip (`Mount.cs:5656-5663`).
        s.mount = Some(MountDraw {
            id: 5,
            frame: 2,
            frame_extra: 3,
            player_offset: 4,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let bee = mount_strip(&s, &a, 1).expect("the bee wings strip");
        assert_eq!(bee.part, PlayerPart::Mount);
        // `Mount.cs:5785-5790`: `num7 = 224 / 12 = 18` (integer division),
        // band 18 - 2 = 16, row y = 18 * 3 = 54 -> v = 54/224.
        assert!((bee.size[1] - 16.0).abs() < 1e-5);
        assert!((bee.uv[1] - 54.0 / 224.0).abs() < 1e-6, "frameExtra 3");
        // Wolf (52): drawType 3 follows the body row, clamped 1..4, while
        // using (`Mount.cs:5681-5709`), falling back to `_frame` at style 13.
        s.mount = Some(MountDraw {
            id: 52,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.body_frame = 2;
        s.swing = 0.5;
        s.use_style = 1;
        let wolf = mount_strip(&s, &a, 3).expect("wolf Extra_254");
        // `Mount.cs:5785`: `224 / 15 = 14` integer; row 2 at y = 28 -> v = 28/224.
        assert!((wolf.uv[1] - 28.0 / 224.0).abs() < 1e-6, "body row 2");
        s.use_style = 13;
        let wolf13 = mount_strip(&s, &a, 3).unwrap();
        assert!((wolf13.uv[1] - 0.0).abs() < 1e-6, "useStyle 13 -> _frame");
        // Rudolph (0): drawType 2 hides while idle, drawType 3 (the nose)
        // stays and tints `Color.White`.
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: true,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.swing = 0.0;
        s.use_style = 1;
        assert!(mount_strip(&s, &a, 2).is_none(), "idle front hides");
        let nose = mount_strip(&s, &a, 3).expect("idle nose stays");
        assert_eq!(&nose.color[..3], &[1.0, 1.0, 1.0], "drawType 3 is White");
        // The Unicorn (10) has no extra sheets at all.
        s.mount = Some(MountDraw {
            id: 10,
            frame: 3,
            frame_extra: 0,
            player_offset: 30,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        assert!(mount_strip(&s, &a, 1).is_none(), "no back extra");
        assert!(mount_strip(&s, &a, 3).is_none(), "no front extra");
    }

    /// f6-mounts-p2 — the four passes in the layer order: back extra right
    /// after back (`PlayerDrawLayers.cs:225-226`), front extra before the
    /// head/arms (drawType 3 in `23_MountFront`, `:3028-3031`), except the
    /// Velociraptor whose drawType 3 waits for `28_ArmOverItem`
    /// (`:3615-3620`).
    #[test]
    fn f6m_extra_strips_sit_in_the_vanilla_passes() {
        let mut a = assets_all();
        a.mount_back = std::array::from_fn(|_| dummy(300.0, 224.0));
        a.mount_front = std::array::from_fn(|_| dummy(400.0, 224.0));
        a.mount_back_extra = std::array::from_fn(|_| dummy(100.0, 224.0));
        a.mount_front_extra = std::array::from_fn(|_| dummy(200.0, 224.0));
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        // Bee (5) is the back-extra row: drawType 0 then 1.
        s.mount = Some(MountDraw {
            id: 5,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        let widths: Vec<f32> = out
            .iter()
            .filter(|l| l.part == PlayerPart::Mount)
            .map(|l| l.size[0])
            .collect();
        assert_eq!(
            widths,
            vec![300.0, 300.0, 100.0, 100.0],
            "back then back extra; each pass adds base + glow/duplicate (Mount.cs:5995-6003)"
        );
        // Rudolph (0) is the front-extra row: 0, 2 then 3.
        s.mount = Some(MountDraw {
            id: 0,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let out = assemble_layers(&s, &a);
        let widths: Vec<f32> = out
            .iter()
            .filter(|l| l.part == PlayerPart::Mount)
            .map(|l| l.size[0])
            .collect();
        assert_eq!(
            widths,
            vec![300.0, 300.0, 400.0, 400.0, 200.0, 200.0],
            "back, front, front extra — each pass base + glow/duplicate"
        );
        // Mount 54: drawType 3 is the FIRST thing `28_ArmOverItem` draws
        // (`PlayerDrawLayers.cs:3615-3620`), so a `27_HeldItem` in the
        // `OverFrontArm` slot (the useStyle-8 throw) draws OVER it.
        a.armor_head = vec![None, None, None, None, None, dummy(40.0, 1120.0)];
        s.head_armor = 5;
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.use_style = 8;
        s.swing = 0.5;
        s.swing_anim_ticks = 1.0;
        s.swing_max_ticks = 2.0;
        s.use_animation = 2;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [24.0, 24.0];
        s.item_type = 24;
        assert_eq!(
            weapon_draw_order_for(&s),
            WeaponDrawOrder::OverFrontArm,
            "useStyle 8 mid-swing throws over the front arm"
        );
        let out = assemble_layers(&s, &a);
        let pos = |w: f32| {
            out.iter()
                .position(|l| l.part == PlayerPart::Mount && l.size[0] == w)
                .unwrap()
        };
        let helmet = out
            .iter()
            .position(|l| l.part == PlayerPart::Helmet)
            .expect("the helmet stays");
        assert!(pos(400.0) < helmet, "the front under the helmet");
        let item = out
            .iter()
            .position(|l| l.part == PlayerPart::HeldItem)
            .expect("the throw draws");
        assert!(
            pos(200.0) < item,
            "54's drawType 3 is under the OverFrontArm item (28 before 27)"
        );
    }

    /// a16-143 (c2179) — `PlayerDrawLayers.cs:3615-3620` + call sites
    /// `LegacyPlayerRenderer.cs:237-244`: `28_ArmOverItem`'s first statement is
    /// mount 54's `mount.Draw(..., 3)`, so the `Extra_272` strip draws BEFORE
    /// `29_OnhandAcc` (`:240`), `30_BladedGlove` (`:241`) and
    /// `32_FrontAcc_FrontPart` (`:244`). The handled claw copy uses the item
    /// colour and survives the 54 hide pass, so it draws OVER the strip.
    #[test]
    fn a16_c2179_mount54_drawtype3_precedes_onhand_claw_and_front_acc() {
        let mut a = assets_all();
        a.mount_back = std::array::from_fn(|_| dummy(300.0, 224.0));
        a.mount_front = std::array::from_fn(|_| dummy(400.0, 224.0));
        a.mount_front_extra = std::array::from_fn(|_| dummy(200.0, 224.0));
        a.acc_hand_on[8] = dummy(40.0, 1120.0);
        a.acc_front[1] = dummy(40.0, 1120.0);
        a.armor_head = vec![None, None, None, None, None, dummy(40.0, 1120.0)];
        // Body row 6 turns slot 8 into the legacy on-hand sheet
        // (`UsesOldFramingTexturesForWalking`, `uses_composite_front_hand_acc`).
        let mut s = state(6, 1.0);
        s.origin = [100.0, 200.0];
        s.head_armor = 5;
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.hand_on = 8;
        s.front_acc = 1;
        // Bladed Glove (item 1827, `Item.claw`): the second claw copy draws
        // mid-swing (`bladed_glove_layer`).
        s.item_type = 1827;
        s.swing = 0.5;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [24.0, 24.0];
        s.item_rotation = 0.0;
        s.use_style = 1;
        assert_eq!(
            weapon_draw_order_for(&s),
            WeaponDrawOrder::BehindFrontArm,
            "mount 54 keeps the default front-arm slot for useStyle 1"
        );
        let out = assemble_layers(&s, &a);
        let extra = out
            .iter()
            .position(|l| l.part == PlayerPart::Mount && l.size[0] == 200.0)
            .expect("54's drawType 3 strip");
        let held: Vec<usize> = out
            .iter()
            .enumerate()
            .filter(|(_, l)| l.part == PlayerPart::HeldItem)
            .map(|(i, _)| i)
            .collect();
        assert!(
            held.len() >= 2,
            "27_HeldItem + 30_BladedGlove claw copy: {held:?}"
        );
        assert!(
            held[0] < extra,
            "27_HeldItem (BehindFrontArm, :237) precedes 28_ArmOverItem (:239)"
        );
        assert!(
            extra < *held.last().unwrap(),
            "30_BladedGlove (:241) draws OVER the 54 strip (:239)"
        );
        // The composite `AccHandsOnComposite` piece on mount 54 is blanked by
        // the hide pass; the visible one is the legacy `29_OnhandAcc` sheet.
        let onhand = out
            .iter()
            .rposition(|l| l.part == PlayerPart::HandOnAcc)
            .expect("29_OnhandAcc");
        let front = out
            .iter()
            .position(|l| l.part == PlayerPart::FrontAccFront)
            .expect("32_FrontAcc_FrontPart");
        assert!(extra < onhand, "29_OnhandAcc (:240) follows 28_ArmOverItem");
        assert!(
            extra < front,
            "32_FrontAcc_FrontPart (:244) follows 28_ArmOverItem"
        );
    }

    /// f6-mounts-p2 — the wolf/velociraptor `ItemLocation` adjustments and
    /// the `weaponDrawOrder` overrides (`PlayerDrawSet.cs:1819-1908`,
    /// `Player.cs:52109-52266`).
    #[test]
    fn f6m_mount_item_placement_and_weapon_order_match_the_csharp() {
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        // Wolf (52): `VisualPositionOffset = (-10, 0)`; `vector2` is
        // `Position + (24, 12)`, and useStyle 2 adds (14, -4) mid-swing.
        s.mount = Some(MountDraw {
            id: 52,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.swing = 0.5;
        s.use_style = 2;
        let wolf = adjustments_for_wolf_mount(&s, 1.0, [50.0, 60.0]);
        assert!(
            (wolf[0] - 64.0).abs() < 1e-6 && (wolf[1] - 56.0).abs() < 1e-6,
            "wolf useStyle 2: {wolf:?}"
        );
        assert_eq!(weapon_draw_order_for(&s), WeaponDrawOrder::BehindBackArm);
        // useStyle 8 resets to `vector2 + (12, 2)` = (156, 224).
        s.use_style = 8;
        let wolf8 = adjustments_for_wolf_mount(&s, 1.0, [50.0, 60.0]);
        assert!(
            (wolf8[0] - 156.0).abs() < 1e-6 && (wolf8[1] - 224.0).abs() < 1e-6,
            "wolf useStyle 8: {wolf8:?}"
        );
        // `PlayerDrawSet.cs:1833`: `useStyle == 5 || SelectedDrawnProjectile !=
        // null` also takes the `(dir*4, -4)` arm (item 5462's useStyle 1 shot).
        s.use_style = 1;
        s.hold_style = 0;
        s.item_type = 5462;
        s.selected_drawn_projectile = Some(SelectedDrawnProjectile {
            active: true,
            kind: 1040,
            ai1: 10.0,
        });
        let wolf_proj = adjustments_for_wolf_mount(&s, 1.0, [50.0, 60.0]);
        assert!(
            (wolf_proj[0] - 54.0).abs() < 1e-6 && (wolf_proj[1] - 56.0).abs() < 1e-6,
            "wolf held projectile (5462): {wolf_proj:?}"
        );
        s.selected_drawn_projectile = None;
        // c20290: `Directions = (direction, gravDir)` — under gravDir −1 the
        // 5462 `vector2` (12, −14) flips its Y to +14. The 5462 arm is keyed
        // by the drawn item kind, so keep the item on 5462 for this probe.
        s.item_type = 5462;
        s.grav_dir = -1.0;
        let (off_up, _) = item_draw_offset_color(&s, 1.0, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(off_up, [12.0, 14.0], "5462 offset under gravDir -1");
        s.item_type = 0;
        s.grav_dir = 1.0;
        // Velociraptor (54): `ApplyItemPositionOffsetFromMount`, useStyle 2
        // adds (7, -4) mid-swing; the weapon slot stays BehindFrontArm.
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        s.use_style = 2;
        s.swing = 0.5;
        let raptor = apply_item_position_offset_from_mount(&s, 1.0, [50.0, 60.0]);
        assert!(
            (raptor[0] - 57.0).abs() < 1e-6 && (raptor[1] - 56.0).abs() < 1e-6,
            "54 useStyle 2: {raptor:?}"
        );
        assert_eq!(weapon_draw_order_for(&s), WeaponDrawOrder::BehindFrontArm);
        // useStyle 8 mid-swing moves the item over the front arm.
        s.use_style = 8;
        assert_eq!(weapon_draw_order_for(&s), WeaponDrawOrder::OverFrontArm);
        let raptor8 = apply_item_position_offset_from_mount(&s, 1.0, [50.0, 60.0]);
        assert!((raptor8[0] - 56.0).abs() < 1e-6, "54 useStyle 8 +6x");
        // At rest with no holdStyle there is no offset (`:51396-51399`).
        s.swing = 0.0;
        s.hold_style = 0;
        assert_eq!(
            apply_item_position_offset_from_mount(&s, 1.0, [50.0, 60.0]),
            [50.0, 60.0]
        );
    }

    /// f6-mounts-p2 — `GetHairSettings`' face arms (`Player.cs:17007-17014`):
    /// a `PreventHairDraw` face slot hides the hair, and any faceHead hides
    /// it under a worn head slot (but not under `head == 0`).
    #[test]
    fn f6m_face_accessories_hide_the_hair() {
        use crate::id_tables::{FaceSlotLayer, FACE_PREVENT_HAIR_DRAW};
        // DivingGear (face 4) is in PreventHairDraw.
        assert!(FACE_PREVENT_HAIR_DRAW.contains(&4));
        assert!(hair_settings(-1, 4, -1, 0).hide_hair, "DivingGear hides");
        assert!(!hair_settings(-1, 7, -1, 0).hide_hair, "AngelHalo does not");
        // A faceHead hides under any head slot (head != 0, including −1).
        assert!(hair_settings(-1, -1, 10, 0).hide_hair);
        assert!(hair_settings(5, -1, 10, 0).hide_hair);
        assert!(
            !hair_settings(0, -1, 10, 0).hide_hair,
            "head slot 0 (the Familiar Wig) keeps the hair"
        );
        assert_eq!(FaceSlotLayer::FaceHead, crate::id_tables::face_slot_layer(12));
        // The layer actually disappears: a face-4 player draws no front hair
        // and no `01_BackHair` strip.
        let a = assets_all();
        let mut s = state(0, 1.0);
        s.hair_style = 51; // backHairDraw
        s.face = 4;
        let body = body_layers(&s, &a);
        assert!(
            body.iter().all(|l| l.part != PlayerPart::Hair),
            "the face-4 hair frame is hidden"
        );
        assert!(back_hair_layer(&s, &a).is_none(), "no back hair either");
    }

    /// f6-mounts-p2 — `apply_dye` stamps `cWings` on the wing strips
    /// (`PlayerDrawLayers.cs:696`/`:701`, `Player.cs:9792`).
    #[test]
    fn f6m_wings_take_the_cwings_dye() {
        let mut a = assets_all();
        a.wings = vec![None; 45];
        a.wings[1] = dummy(360.0, 224.0);
        let mut s = state(0, 1.0);
        s.origin = [100.0, 200.0];
        s.wings = 1;
        s.wing_frame = 2;
        s.c_wings = 7;
        let out = assemble_layers(&s, &a);
        let wing = out
            .iter()
            .find(|l| l.part == PlayerPart::Wings)
            .expect("the wing band");
        assert_eq!(wing.dye, 7, "the wing strip carries cWings");
    }
}

#[cfg(test)]
mod w5_player_visual_tests {
    use super::*;

    fn tex(w: f32, h: f32) -> Option<BgTex> {
        Some(BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        })
    }

    fn base_assets() -> PlayerAssets {
        PlayerAssets::default()
    }

    fn base() -> PlayerCompositeState {
        PlayerCompositeState {
            origin: [90.0, 190.0],
            gfx_off_y: 0.0,
            leg_frame: 0,
            body_frame: 0,
            facing: 1.0,
            grav_dir: 1.0,
            mouse_text_color: 255,
            swing: 0.0,
            hold_style: 0,
            use_style: 1,
            item_rotation: 0.0,
            swing_anim_ticks: 0.0,
            swing_max_ticks: 1.0,
            use_animation: 0,
            item_type: 24,
            item_uv: None,
            item_size: [0.0, 0.0],
            item_scale: 1.0,
            light: [1.0, 1.0, 1.0],
            light_bright: [1.0, 1.0, 1.0],
            light_head: [1.0, 1.0, 1.0],
            light_legs: [1.0, 1.0, 1.0],
            light_head_bright: [1.0, 1.0, 1.0],
            light_eyebrella: [1.0, 1.0, 1.0],
            female: false,
            owned_projectile_902: 0,
            head_rotation: 0.0,
            frozen: false,
            wet: false,
            held_no_wet: false,
            just_dropped_an_item: false,
            can_visually_hold: true,
            hair_dye: 0,
            skin_dye: 0,
            back: -1,
            backpack: -1,
            tail: -1,
            front_acc: -1,
            waist: -1,
            shoe_acc: -1,
            balloon: -1,
            balloon_front: -1,
            has_floating_tube: false,
            has_unicorn_horn: false,
            has_angel_halo: false,
            hand_on: -1,
            hand_off: -1,
            c_back: 0,
            c_backpack: 0,
            c_tail: 0,
            c_front: 0,
            c_waist: 0,
            c_shoe: 0,
            c_flame_waker: 0,
            c_balloon: 0,
            c_balloon_front: 0,
            c_floating_tube: 0,
            c_unicorn_horn: 0,
            c_angel_halo: 0,
            c_carpet: 0,
            c_portable_stool: 0,
            c_hand_on: 0,
            c_hand_off: 0,
            c_face: 0,
            c_face_head: 0,
            c_face_flower: 0,
            c_beard: 0,
            ess_scale: 1.0,
            disco: [1.0, 0.0, 0.0],
            stealth: 1.0,
            shroomite_stealth: false,
            set_vortex: false,
            local_misc_counter: 0,
            using_biome_torches: false,
            drawn_kind: 0,
            is_display_doll_or_inanimate: false,
            hand_position_override: None,
            selected_drawn_projectile: None,
            head_armor: -1,
            invis: false,
            body_armor: -1,
            leg_armor: -1,
            wears_robe: false,
            drawing_football: false,
            neck: -1,
            face: -1,
            face_head: -1,
            face_flower: -1,
            beard: -1,
            c_neck: 0,
            c_wings: 0,
            front_arm: CompositeArmState::DISABLED,
            back_arm: CompositeArmState::DISABLED,
            mount: None,
            petting_mount: false,
            mount_fishron_special_counter: 0.0,
            current_liquid_color: [0, 0, 0, 0],
            c_head: 3,
            c_body: 4,
            c_legs: 5,
            c_mount: 0,
            c_minecart: 0,
            sitting: false,
            seat_y_offset: 0,
            sleeping: false,
            full_rotation: 0.0,
            hair_color: HAIR,
            hair_style: 0,
            wings: 0,
            wing_frame: 0,
            wing_animated: false,
            dead: false,
            skin_color: SKIN,
            shirt_color: SHIRT,
            under_shirt_color: UNDER_SHIRT,
            pants_color: PANTS,
            shoe_color: SHOES,
            eye_color: EYES,
            beetle_orbs: 0,
            beetle_frame: 0,
            beetle_pos: [[0.0; 2]; 3],
            beetle_vel: [[0.0; 2]; 3],
            beetle_set: false,
            shield: -1,
            shield_raised: false,
            shield_parry_time_left: 0,
            global_time: 0.0,
            cart_mounted: false,
            happy_fun_torch_time: false,
            held_create_tile: -1,
            shadow: 0.0,
            misc_counter: 0,
            rabbit_order_frame: 0,
            baby_bird: false,
            hat_stacks_4955: 0,
            hat_stacks_205: 0,
            hat_stacks_5004: 0,
            velocity_y: 0.0,
            velocity_x: 0.0,
            advanced_shadow_pos: [[0.0; 2]; 31],
            advanced_shadow_count: 0,
            mounted_center: [0.0, 0.0],
            grappling: false,
            carpet_frame: -1,
            portable_stool: false,
            set_forbidden: false,
            forbidden_cooldown_locked: false,
            electrified: false,
            webbed: false,
            shimmering: false,
            ice_barrier: false,
            ice_barrier_frame: 0,
            eyebrella_cloud: false,
            pulley: false,
            pulley_dir: 0,
            pulley_frame: 0,
            solar_shields: 0,
            solar_shield_pos: [[0.0; 2]; 3],
            face_mask: -1,
            c_face_mask: 0,
            coat: -1,
            c_coat: 0,
            c_shield: 0,
            skin_variant: 0,
            owned_large_gems: 0,
            first_fractal_after_image: false,
            first_fractal_after_image_opacity: 1.0,
            eye_frame: 0,
            tv_screen: 3,
            body_rotation: 0.0,
            social_ghost: false,
            yoraiz0r_darkness: false,
            position: [100.0, 200.0],
            player_size: [20.0, 42.0],
            wind_for_visuals: 0.0,
            wind_in_place: false,
            mount_beams: [(-1, -1); 8],
            mount_pirate_frame: 0,
        }
    }

    fn ids(layers: &[LayerSprite], part: PlayerPart) -> Vec<usize> {
        layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.part == part)
            .map(|(i, _)| i)
            .collect()
    }

    fn first(layers: &[LayerSprite], part: PlayerPart) -> usize {
        ids(layers, part)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("missing {part:?}"))
    }

    #[test]
    fn f2_light_samples_use_position_and_half_the_height_boost() {
        // `PlayerDrawSet.cs:444-445`: `(int)((Position.Y + Size.Y*0.5)/16)`.
        // 42-high, Position.Y 100 → head 6 / body 7 / legs 8.
        assert_eq!(player_light_tiles(100.0, 42.0, 16.0), (6, 7, 8));
        // A 20-boost mount makes Size.Y 62; the body sample is
        // `(100 + 31)/16 = 8` (131/16) — only HALF the boost. The pre-fix
        // whole-boost formula `(100 + 20 + 21)/16` is 141/16, which also
        // floors to 8 here, but it tracks the un-halved boost and would drift
        // by up to 19 px before the floor. The sprite-box-top variant samples
        // `(90 + 31)/16 = 7` for the body — the pre-fix bug.
        assert_eq!(player_light_tiles(100.0, 62.0, 16.0), (7, 8, 9));
        // The sprite-box top (Position.Y − 10) gives 6 for the body — the bug.
        assert_ne!(player_light_tiles(90.0, 42.0, 16.0).1, 7);
    }

    #[test]
    fn f1_should_not_draw_only_when_invisible_and_idle() {
        assert_eq!(draw_shadow_for(true, 0.0), 1.0);
        assert_eq!(draw_shadow_for(true, 5.0), 0.0);
        assert_eq!(draw_shadow_for(false, 0.0), 0.0);
    }

    #[test]
    fn f1_invisible_idle_player_is_alpha_zero_but_using_item_is_drawn() {
        let mut a = base_assets();
        a.head = tex(40.0, 1120.0);
        a.torso = tex(80.0, 224.0);
        a.legs = tex(40.0, 1120.0);
        a.pants = tex(40.0, 1120.0);
        a.shoes = tex(40.0, 1120.0);
        let mut s = base();
        s.invis = true;
        s.shadow = draw_shadow_for(true, s.swing);
        let idle = assemble_layers(&s, &a);
        assert!(
            idle.iter().all(|l| l.color[3] == 0.0),
            "invis + itemAnimation 0 draws nothing (all alpha 0)"
        );
        // `LegacyPlayerRenderer.cs:300-316` + `Player.cs:25903-25912`: while
        // using an item (`itemAnimation != 0`, aggro = -250 > -750) the
        // renderer clears `invis` for the whole DrawPlayer pass, so the full
        // player draws — skin, armour, hair and legs, not just HeldItem.
        s.swing = 0.5;
        s.shadow = draw_shadow_for(true, s.swing);
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [16.0, 16.0];
        let using = assemble_layers(&s, &a);
        assert!(
            using.iter().any(|l| l.color[3] > 0.0),
            "using an item keeps the player visible"
        );
        for part in [
            PlayerPart::Head,
            PlayerPart::TorsoSkin,
            PlayerPart::LegsSkin,
        ] {
            let v: Vec<_> = using.iter().filter(|l| l.part == part).collect();
            assert!(!v.is_empty(), "{part:?} draws while using an item");
            assert!(
                v.iter().all(|l| l.color[3] > 0.0),
                "{part:?} is visible while using an item: {:?}",
                v.iter().map(|l| l.color).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn f3_carpet_and_pulley_anchor_on_the_hitbox_position() {
        let mut a = base_assets();
        a.flying_carpet = tex(80.0, 48.0);
        a.pulley = tex(24.0, 48.0);
        let mut s = base();
        s.carpet_frame = 0;
        let carpet = carpet_layer(&s, &a).expect("the glide carpet");
        // x = (int)(100 + 10) − 40 = 70; y = (int)(200 + 21 + 28) − 6 = 243.
        assert_eq!(carpet.pos, [70.0, 243.0]);
        s.pulley = true;
        s.pulley_dir = 2;
        let pulley = pulley_layer(&s, &a).expect("the pulley");
        // dir 2: x = 100 + 10 − 9 = 101, origin 12 → 89;
        // y = 200 + 21 + 2 − 25 = 198, origin 12 → 186.
        assert_eq!(pulley.pos, [89.0, 186.0]);
    }

    #[test]
    fn med_balloon_uses_the_hitbox_not_the_sprite_box() {
        let mut a = base_assets();
        a.acc_balloon[1] = tex(40.0, 1120.0);
        let mut s = base();
        s.balloon = 1;
        s.body_frame = 0;
        let b = balloon_layer(&s, &a).expect("balloon");
        // `OffsetsPlayerOffhand[0] = (14, 20)`, origin `(26+4, 28+6)`.
        // x = 100 + 14 − 30 = 84; y = 200 + 20 − 34 = 186.
        assert_eq!(b.pos, [84.0, 186.0]);
        // Facing left mirrors against the live width (`drawPlayer.width`):
        // width 14 → v.x = 14 − 14 = 0, origin.x = 22 → x = 100 − 22 = 78.
        s.facing = -1.0;
        s.player_size = [14.0, 42.0];
        let left = balloon_layer(&s, &a).expect("left balloon");
        assert_eq!(left.pos[0], 78.0);
        // gravDir = -1: v.y = 20 − 42 = −22, anchor.y = floor(200 + 22) = 222,
        // origin.y = 28 − 6 = 22 → pos.y = 200.
        s.facing = 1.0;
        s.player_size = [20.0, 42.0];
        s.grav_dir = -1.0;
        let grav_up = balloon_layer(&s, &a).expect("flipped balloon");
        assert_eq!(grav_up.pos[1], 200.0);
    }

    #[test]
    fn body_anchor_truncates_like_the_csharp_int_cast() {
        let mut s = base();
        s.position = [100.6, 200.7];
        assert_eq!(body_anchor(&s), [110.0, 218.0]);
    }

    #[test]
    fn c20152_balloon_front_layer_draws_slot_18_from_the_torso_frame() {
        let mut a = base_assets();
        a.acc_balloon[18] = tex(40.0, 1120.0);
        let mut s = base();
        s.balloon_front = 18;
        s.body_frame = 0;
        s.c_balloon_front = 23;
        let out = assemble_layers(&s, &a);
        let front = out
            .iter()
            .find(|l| l.part == PlayerPart::BalloonFront)
            .expect("the front balloon layer");
        // Slot 18 uses the torso framing: body anchor `(90, 190)`, 40x56,
        // and the `cBalloonFront` dye.
        assert_eq!(front.pos, [90.0, 190.0]);
        assert_eq!(front.size, [40.0, 56.0]);
        assert_eq!(front.dye, 23);
    }

    #[test]
    fn med_sitting_legs_use_the_per_leg_parameter_table() {
        // default: num3 = 2 → three strips.
        assert_eq!(sitting_leg_strips(0.0, 0, true, -1, 0).len(), 3);
        // 217: flag3, num3 = 1 → two strips, full 56-px frame each.
        let rows217 = sitting_leg_strips(0.0, 217, false, -1, 0);
        assert_eq!(rows217.len(), 2);
        assert_eq!(rows217[0].3, 56.0, "217 keeps the full frame");
        // 214/215/216: num3 = 4 → five strips.
        assert_eq!(sitting_leg_strips(0.0, 214, false, -1, 0).len(), 5);
        // 106/143/226: the frame rebases to row 5.
        let r = sitting_leg_strips(0.0, 106, false, -1, 0);
        assert_eq!(r.len(), 3);
        assert!(r.iter().all(|t| t.4 == 5));
        // 149/171/172: four-plus-one knee strips and the seat undo.
        let r = sitting_leg_strips(10.0, 149, false, -1, 0);
        assert_eq!(r.len(), 5);
        // 177-family: num3 = 1 → two strips with num8/num9.
        assert_eq!(sitting_leg_strips(0.0, 177, false, -1, 0).len(), 2);
        // 169 with skin uses the 149-like arm; without skin the retracted one.
        assert_eq!(sitting_leg_strips(0.0, 169, true, -1, 0).len(), 5);
        assert_eq!(sitting_leg_strips(0.0, 169, false, -1, 0).len(), 2);
    }

    #[test]
    fn med_long_coat_and_back_head_tables_are_the_c_sharp_rows() {
        assert_eq!(crate::id_tables::matching_body_extension(200, true), 149);
        assert_eq!(crate::id_tables::matching_body_extension(52, true), 171);
        assert_eq!(crate::id_tables::matching_body_extension(52, false), 172);
        assert_eq!(crate::id_tables::matching_body_extension(210, true), 178);
        assert_eq!(crate::id_tables::matching_body_extension(210, false), 177);
        assert_eq!(crate::id_tables::matching_body_extension(222, true), 201);
        assert_eq!(crate::id_tables::matching_body_extension(222, false), 200);
        assert_eq!(crate::id_tables::matching_body_extension_back(251), 239);
        assert_eq!(crate::id_tables::matching_body_extension_back(250), -1);
        // `FrontToBackID` pairs.
        for (front, back) in [
            (242, 246),
            (243, 247),
            (244, 248),
            (245, 249),
            (133, 252),
            (224, 253),
        ] {
            assert_eq!(crate::id_tables::head_front_to_back(front), back);
        }
        assert_eq!(crate::id_tables::head_front_to_back(1), -1);
        assert!(crate::id_tables::does_not_support_sitting_draw(195));
        assert!(!crate::id_tables::does_not_support_sitting_draw(194));
    }

    #[test]
    fn med_face_head_and_shield_take_their_own_dyes() {
        let mut a = base_assets();
        a.acc_face[1] = tex(40.0, 1120.0);
        a.acc_shield[1] = tex(40.0, 1120.0);
        let mut s = base();
        s.face_head = 1;
        s.c_face_head = 9;
        s.shield = 1;
        s.c_shield = 7;
        let layers = assemble_layers(&s, &a);
        let fh = layers
            .iter()
            .find(|l| l.part == PlayerPart::FaceHead)
            .expect("the face-head layer");
        assert_eq!(fh.dye, 9, "cFaceHead, not cFace");
        let sh = layers
            .iter()
            .find(|l| l.part == PlayerPart::Shield)
            .expect("the shield layer");
        assert_eq!(sh.dye, 7, "cShield");
    }

    #[test]
    fn med_front_acc_splits_into_two_20px_halves() {
        let mut a = base_assets();
        a.acc_front[1] = tex(40.0, 1120.0);
        // The split is drawn around 25_Shield; `shield_layers` early-returns
        // when the slot is empty, so equip a real shield to place the anchor.
        a.acc_shield[1] = tex(40.0, 1120.0);
        let mut s = base();
        s.front_acc = 1;
        s.c_front = 5;
        s.shield = 1;
        let back = front_acc_back_half(&s, &a).expect("right half");
        let front = front_acc_front_half(&s, &a).expect("left half");
        assert_eq!(back.size, [20.0, 56.0]);
        assert_eq!(front.size, [20.0, 56.0]);
        // Not flipped: the right half sits at player.x + 10 = 110.
        assert_eq!(back.pos[0], 110.0);
        // The left half sits at player.x − 10 = 90.
        assert_eq!(front.pos[0], 90.0);
        let layers = assemble_layers(&s, &a);
        let b = first(&layers, PlayerPart::FrontAcc);
        let f = first(&layers, PlayerPart::FrontAccFront);
        let sh = first(&layers, PlayerPart::Shield);
        assert!(b < sh, "BackPart before 25_Shield");
        assert!(sh < f, "FrontPart after the shield");
    }

    #[test]
    fn f3_electrified_back_and_front_pick_opposite_frames() {
        let mut a = base_assets();
        a.electrified = tex(40.0, 140.0);
        let mut s = base();
        s.electrified = true;
        s.misc_counter = 0;
        // num = 0 (back), then 3 (front): one sprite each.
        let layers = assemble_layers(&s, &a);
        assert_eq!(ids(&layers, PlayerPart::ElectrifiedBack).len(), 1);
        assert_eq!(ids(&layers, PlayerPart::ElectrifiedFront).len(), 1);
    }

    #[test]
    fn f3_magilum_is_transparent_at_full_light() {
        let mut a = base_assets();
        a.magilum = tex(40.0, 1120.0);
        let mut s = base();
        s.neck = 11;
        s.light = [1.0, 1.0, 1.0];
        assert!(magilum_layer(&s, &a).is_none(), "full light → Transparent");
        s.light = [0.0, 0.0, 0.0];
        assert!(magilum_layer(&s, &a).is_some(), "dark → the aura draws");
    }

    /// A16 c2171 (a16-006, a16-053) — `PlayerDrawLayers.cs:2673-2688`: the
    /// aura draws the `bodyFrame` 40x56 cell (not the whole `Glow_310` sheet)
    /// at `bodyVect` (20, 28) off the body anchor, and rides the seated
    /// `TorsoPlus/Minus` drop (`LegacyPlayerRenderer.cs:205-216`).
    #[test]
    fn a16_magilum_uses_the_body_frame_cell_and_seat_drop() {
        let mut a = base_assets();
        a.magilum = tex(40.0, 1120.0);
        let mut s = base();
        s.neck = 11;
        s.light = [0.0, 0.0, 0.0];
        s.body_frame = 9;
        s.facing = -1.0;
        let m = magilum_layer(&s, &a).expect("dark aura");
        assert_eq!(m.size, [40.0, 56.0]);
        let tex = a.magilum.unwrap();
        assert_eq!(m.uv, flip_uv(player_frame_uv(&tex, 9), true));
        let anchor = body_anchor(&s);
        assert!((m.pos[0] - (anchor[0] - 20.0)).abs() < 1e-6);
        assert!((m.pos[1] - (anchor[1] - 28.0)).abs() < 1e-6);
        s.sitting = true;
        s.seat_y_offset = -4;
        let seated = magilum_layer(&s, &a).expect("seated aura");
        assert!((seated.pos[1] - (m.pos[1] - 4.0)).abs() < 1e-6);
    }

    /// A16 c2156 (a16-004) — `PlayerDrawLayers.cs:1509-1515`: Moon Lord legs
    /// (140) take `flag = legFrame.Y != legFrame.Height` = row != 1 — row 0
    /// and row 7 use column 18 with `miscCounter / 4`, row 1 column 0 with
    /// `miscCounter / 3` (`Player.cs:36963-36976`).
    #[test]
    fn a16_moon_lord_legs_frame_flag_follows_the_airborne_row() {
        let mut a = base_assets();
        a.extra_73 = tex(360.0, 224.0);
        let mut s = base();
        s.leg_armor = 140;
        s.misc_counter = 12;
        let legs = |s: &PlayerCompositeState| {
            body_layers(s, &a)
                .into_iter()
                .find(|l| l.part == PlayerPart::Pants)
                .expect("the Extra_73 legs")
        };
        // Row 0: flag true → col 18, num = 12 / 4 = 3.
        s.leg_frame = 0;
        let l0 = legs(&s);
        assert_eq!(l0.size, [16.0, 24.0]);
        assert!((l0.uv[0] - 18.0 / 360.0).abs() < 1e-6);
        assert!((l0.uv[1] - 3.0 * 26.0 / 224.0).abs() < 1e-6);
        // Row 1 (airborne): flag false → col 0, num = 12 / 3 = 4.
        s.leg_frame = 1;
        let l1 = legs(&s);
        assert_eq!(l1.uv[0], 0.0);
        assert!((l1.uv[1] - 4.0 * 26.0 / 224.0).abs() < 1e-6);
        // Row 7 (zero-offset headgear): flag true → col 18, /4.
        s.leg_frame = 7;
        let l7 = legs(&s);
        assert!((l7.uv[0] - 18.0 / 360.0).abs() < 1e-6);
        assert!((l7.uv[1] - 3.0 * 26.0 / 224.0).abs() < 1e-6);
    }

    #[test]
    fn f3_use_normal_layers_ride_the_c_sharp_order() {
        let mut a = base_assets();
        a.flying_carpet = tex(80.0, 48.0);
        a.electrified = tex(40.0, 140.0);
        a.forbidden_ring = tex(40.0, 40.0);
        a.forbidden_glow = tex(16.0, 16.0);
        a.webbed_back = tex(40.0, 40.0);
        a.magilum = tex(40.0, 1120.0);
        a.pulley = tex(24.0, 48.0);
        a.frozen = tex(40.0, 40.0);
        a.ice_barrier = tex(40.0, 120.0);
        a.eyebrella_cloud = tex(80.0, 480.0);
        a.gems[0] = tex(16.0, 16.0);
        a.acc_back[1] = tex(40.0, 1120.0);
        a.acc_balloon[1] = tex(40.0, 1120.0);
        a.acc_front[1] = tex(40.0, 1120.0);
        a.acc_face[1] = tex(40.0, 1120.0);
        a.acc_shield[1] = tex(40.0, 1120.0);
        a.safeman_sun = tex(40.0, 40.0);
        a.torso = tex(80.0, 224.0);
        a.armor_head = (0..293)
            .map(|i| if i == 242 || i == 246 { tex(40.0, 1120.0) } else { None })
            .collect();
        a.armor_legs = (0..600)
            .map(|i| {
                if i == 149 || i == 238 || i == 239 {
                    tex(40.0, 1120.0)
                } else {
                    None
                }
            })
            .collect();
        a.long_coat[3] = tex(40.0, 1120.0);
        a.solar_shields[0] = tex(40.0, 40.0);
        let mut s = base();
        s.light = [0.2, 0.2, 0.2];
        s.head_armor = 242;
        s.carpet_frame = 0;
        s.electrified = true;
        s.set_forbidden = true;
        s.webbed = true;
        s.velocity_y = 1.0;
        s.backpack = 1;
        s.back = 1;
        s.balloon = 1;
        s.face = 1;
        s.body_armor = 200;
        s.coat = 251;
        s.skin_variant = 3;
        s.neck = 11;
        s.front_acc = 1;
        s.shield = 1;
        s.solar_shields = 1;
        s.frozen = true;
        s.ice_barrier = true;
        s.owned_large_gems = 1;
        s.eyebrella_cloud = true;
        s.pulley = true;
        s.swing = 0.0;
        let out = assemble_layers(&s, &a);
        let i = |p| first(&out, p);
        // 03 carpet + the debuff-back family before the backpacks.
        assert!(i(PlayerPart::Carpet) < i(PlayerPart::Backpack));
        assert!(i(PlayerPart::ElectrifiedBack) < i(PlayerPart::Backpack));
        assert!(i(PlayerPart::ForbiddenRing) < i(PlayerPart::Backpack));
        assert!(i(PlayerPart::WebbedBack) < i(PlayerPart::Backpack));
        // 01_3_BackHead after 10_BackAcc, before 11_Balloons.
        assert!(i(PlayerPart::BackAcc) < i(PlayerPart::BackHead));
        assert!(i(PlayerPart::BackHead) < i(PlayerPart::Balloon));
        // 13_ArmorBackCoat before 12_Skin; 16_ArmorLongCoat before the torso.
        assert!(i(PlayerPart::ArmorBackCoat) < i(PlayerPart::TorsoSkin));
        assert!(i(PlayerPart::ArmorLongCoat) > i(PlayerPart::TorsoSkin));
        // 21_1_Magilum after the head, before 22_FaceAcc.
        assert!(i(PlayerPart::Magilum) > i(PlayerPart::Helmet));
        assert!(i(PlayerPart::Magilum) < i(PlayerPart::FaceAcc));
        // 24_Pulley before the front-acc back half and 25_Shield.
        assert!(i(PlayerPart::Pulley) < i(PlayerPart::FrontAcc));
        assert!(i(PlayerPart::FrontAcc) < i(PlayerPart::Shield));
        // 26_SolarShield after 25_Shield.
        assert!(i(PlayerPart::Shield) < i(PlayerPart::SolarShield));
        // 33-36 after the held item/front arm; 38 Eyebrella is the tail.
        assert!(i(PlayerPart::SolarShield) < i(PlayerPart::FrozenDebuff));
        assert!(i(PlayerPart::FrozenDebuff) < i(PlayerPart::IceBarrier));
        assert!(i(PlayerPart::IceBarrier) < i(PlayerPart::Ctg));
        assert_eq!(out.last().map(|l| l.part), Some(PlayerPart::Eyebrella));
        // 15_SkinLongCoat needs no body armour: a second, coat-only state.
        a.shirt = tex(80.0, 224.0);
        let mut s2 = base();
        s2.skin_variant = 3;
        let out2 = assemble_layers(&s2, &a);
        let j = |p| first(&out2, p);
        assert!(j(PlayerPart::SkinLongCoat) < j(PlayerPart::Shirt));
    }

    #[test]
    fn f3_first_fractal_post_pass_fades_every_layer() {
        let mut a = base_assets();
        a.head = tex(40.0, 1120.0);
        let mut s = base();
        s.first_fractal_after_image = true;
        s.first_fractal_after_image_opacity = 0.5;
        let out = assemble_layers(&s, &a);
        // `(byte)((int)(255 * 0.5) * 0.8f)` = `(byte)(127 * 0.8f)` = 101.
        assert!(out.iter().all(|l| (l.color[3] - 101.0 / 255.0).abs() < 1e-6));
    }

    /// F463 c2155 — `PlayerDrawLayers.cs:1318-1319`/`:1379-1404`: the back
    /// under-shirt sleeve (`Players[8]`) and shirt sleeve (`Players[13]`) are
    /// inside `if (flag)` (`flag = !invis`), so `invis` drops them. The
    /// carried coat 251 (`:1406-1420`, `:2029-2035`) draws its back arm and
    /// torso composite pieces (`ArmorBodyComposite[251]`, `cCoat`); the back
    /// shoulder stays skipped while `hideCompositeShoulders` (`coat > 0`
    /// raises it, `PlayerDrawSet.cs:1944-1947`).
    #[test]
    fn f463_c2155_back_sleeves_invis_gate_and_carried_coat_composites() {
        let mut a = base_assets();
        a.torso = tex(80.0, 224.0);
        a.arm = tex(360.0, 224.0);
        a.undershirt = tex(80.0, 224.0);
        a.under_arm = tex(360.0, 224.0);
        a.arm_shirt = tex(360.0, 224.0);
        let parts = |v: &[LayerSprite]| -> Vec<PlayerPart> {
            v.iter().map(|l| l.part).collect()
        };
        let mut s = base();
        s.invis = true;
        let body = body_layers(&s, &a);
        assert!(!parts(&body).contains(&PlayerPart::BackUnderArm));
        assert!(!parts(&body).contains(&PlayerPart::BackSleeve));
        s.invis = false;
        let body = body_layers(&s, &a);
        assert!(parts(&body).contains(&PlayerPart::BackUnderArm));
        assert!(parts(&body).contains(&PlayerPart::BackSleeve));

        let mut a2 = base_assets();
        a2.armor_body = (0..crate::id_tables::ARMOR_BODY_COUNT as usize)
            .map(|i| if i == 251 { tex(360.0, 224.0) } else { None })
            .collect();
        let mut sc = base();
        sc.coat = 251;
        sc.c_coat = 7;
        let body = body_layers(&sc, &a2);
        let ps = parts(&body);
        assert!(ps.contains(&PlayerPart::BackArmCoat));
        assert!(ps.contains(&PlayerPart::TorsoCoat));
        assert!(
            !ps.contains(&PlayerPart::BackShoulderCoat),
            "hideCompositeShoulders is true whenever coat > 0"
        );
        // `IsArmorDrawnWhenInvisible(251)` is true (`:4417-4424`): the coat
        // still draws while invisible.
        sc.invis = true;
        let invisible = body_layers(&sc, &a2);
        assert!(parts(&invisible).contains(&PlayerPart::BackArmCoat));
        assert!(parts(&invisible).contains(&PlayerPart::TorsoCoat));
        sc.invis = false;
        let full = assemble_layers(&sc, &a2);
        for p in [PlayerPart::BackArmCoat, PlayerPart::TorsoCoat] {
            let l = full.iter().find(|l| l.part == p).unwrap();
            assert_eq!(l.dye, 7, "cCoat via apply_dye ({p:?})");
        }
    }

    /// F463 c2157 — `DrawSittingLegs` (`PlayerDrawLayers.cs:1587/1592`):
    /// `vector += legsOffset` where `legsOffset = drawinfo.legsOffset =
    /// drawPlayer.GetLegsDrawOffset()` (`PlayerDrawSet.cs:1821`,
    /// `Player.cs:4907-4915`, legs 226 = `-6 * direction`). The offset
    /// follows `drawPlayer.legs` (`s.leg_armor`), not the `legIndex` strip
    /// key (which the long-coat callers set to the extension id).
    #[test]
    fn f463_c2157_sitting_legs_apply_the_legs_draw_offset() {
        let legs_tex = tex(40.0, 1120.0);
        let mut s = base();
        s.facing = 1.0;
        let mut out_plain = Vec::new();
        push_sitting_legs(
            &mut out_plain,
            PlayerPart::Pants,
            legs_tex,
            &s,
            [1.0; 4],
            226,
            false,
            [0.0, 0.0],
            0,
        );
        s.leg_armor = 226;
        let mut out_226 = Vec::new();
        push_sitting_legs(
            &mut out_226,
            PlayerPart::Pants,
            legs_tex,
            &s,
            [1.0; 4],
            226,
            false,
            [0.0, 0.0],
            0,
        );
        assert_eq!(out_plain.len(), out_226.len());
        for (p0, p1) in out_plain.iter().zip(&out_226) {
            assert!((p1.pos[0] - (p0.pos[0] - 6.0)).abs() < 1e-4);
            assert!((p1.pos[1] - p0.pos[1]).abs() < 1e-4);
        }
        // Facing left mirrors the -6 to +6.
        let mut sl = base();
        sl.facing = -1.0;
        sl.leg_armor = 226;
        let mut out_left = Vec::new();
        push_sitting_legs(
            &mut out_left,
            PlayerPart::Pants,
            legs_tex,
            &sl,
            [1.0; 4],
            226,
            false,
            [0.0, 0.0],
            0,
        );
        let mut sl0 = sl;
        sl0.leg_armor = -1;
        let mut out_left0 = Vec::new();
        push_sitting_legs(
            &mut out_left0,
            PlayerPart::Pants,
            legs_tex,
            &sl0,
            [1.0; 4],
            226,
            false,
            [0.0, 0.0],
            0,
        );
        for (p0, p1) in out_left0.iter().zip(&out_left) {
            assert!((p1.pos[0] - (p0.pos[0] + 6.0)).abs() < 1e-4);
        }
        // Long-coat strip (`legIndex` 239) still rides `drawPlayer.legs` 226.
        let mut coat0 = Vec::new();
        push_sitting_legs(
            &mut coat0,
            PlayerPart::ArmorBackCoat,
            legs_tex,
            &sl0,
            [1.0; 4],
            239,
            false,
            [0.0, 0.0],
            0,
        );
        let mut coat1 = Vec::new();
        push_sitting_legs(
            &mut coat1,
            PlayerPart::ArmorBackCoat,
            legs_tex,
            &sl,
            [1.0; 4],
            239,
            false,
            [0.0, 0.0],
            0,
        );
        assert_eq!(coat0.len(), coat1.len());
        assert!(!coat0.is_empty());
        assert!((coat1[0].pos[0] - (coat0[0].pos[0] + 6.0)).abs() < 1e-4);
    }

    /// F463 c2161/c2162 — `DrawPlayer_28_ArmOverItemComposite`
    /// (`PlayerDrawLayers.cs:3716-3739`, `:3782-3826`):
    /// `flag2 = !hidesTopSkin` (`PlayerDrawSet.cs:1795`: bodies
    /// 82/83/93/21/22) and `missingArm` (`PlayerDrawSet.cs:377-385`, false
    /// only for 83) gate the front-arm skin `Players[7]` under armour; the
    /// whole no-armor arm/shoulder stack is `else if (!invis)`.
    #[test]
    fn f463_c2161_c2162_arm_stack_invis_and_hides_top_skin_gates() {
        let mut a = base_assets();
        a.arm = tex(360.0, 224.0);
        a.under_arm = tex(360.0, 224.0);
        a.arm_shirt = tex(360.0, 224.0);
        a.shirt = tex(80.0, 224.0);
        a.arm_hand = tex(40.0, 1120.0);
        a.armor_body = (0..crate::id_tables::ARMOR_BODY_COUNT as usize)
            .map(|i| if i <= 100 { tex(360.0, 224.0) } else { None })
            .collect();
        let parts = |v: &[LayerSprite]| -> Vec<PlayerPart> {
            v.iter().map(|l| l.part).collect()
        };
        let mut s = base();
        s.body_armor = 82;
        let arms = front_arm_layers(&s, &a);
        assert!(
            !parts(&arms).contains(&PlayerPart::FrontArmSkin),
            "hidesTopSkin body 82 drops the skin arm"
        );
        assert!(parts(&arms).contains(&PlayerPart::FrontArmArmor));
        s.body_armor = 83;
        let arms = front_arm_layers(&s, &a);
        assert!(
            !parts(&arms).contains(&PlayerPart::FrontArmSkin),
            "body 83 missingArm=false"
        );
        s.body_armor = 1;
        let arms = front_arm_layers(&s, &a);
        assert!(parts(&arms).contains(&PlayerPart::FrontArmSkin));
        s.invis = true;
        let arms = front_arm_layers(&s, &a);
        assert!(!parts(&arms).contains(&PlayerPart::FrontArmSkin));
        // No armor + invis: nothing from the `else if (!invis)` branch.
        s.body_armor = -1;
        let arms = front_arm_layers(&s, &a);
        let ps = parts(&arms);
        for p in [
            PlayerPart::FrontArmSkin,
            PlayerPart::FrontArmUnder,
            PlayerPart::FrontSleeve,
            PlayerPart::FrontShirt,
            PlayerPart::FrontShoulderSkin,
            PlayerPart::FrontShoulderUnder,
            PlayerPart::FrontShoulderSleeve,
            PlayerPart::FrontShoulderShirt,
        ] {
            assert!(!ps.contains(&p), "invis drops {p:?}");
        }
    }

    /// F463 c2164 — `PlayerDrawLayers.cs:3435/3465/3492/3883` draws the held
    /// item with `heldItem.GetAlpha(drawinfo.itemColor)` (`Item.cs:41361-41533`).
    #[test]
    fn f463_c2164_held_item_applies_item_get_alpha() {
        let mut s = base();
        s.hold_style = 1;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [16.0, 16.0];
        s.light_bright = [0.2, 0.2, 0.2];
        // 75 Fallen Star: `:41378-41383` fixed White.
        s.item_type = 75;
        assert_eq!(held_item_color(&s), [1.0, 1.0, 1.0, 1.0]);
        // 58 Heart: `:41415-41421` fixed (200,200,200,200).
        s.item_type = 58;
        let c = held_item_color(&s);
        for ch in c {
            assert!((ch - 200.0 / 255.0).abs() < 1e-6, "{c:?}");
        }
        // 23 Gel: `Item.alpha = 175`; default arm `:41515-41531` scales RGB by
        // (255-175)/255 = 80/255 and alpha = 255 - 175 = 80.
        s.item_type = 23;
        s.light_bright = [1.0, 1.0, 1.0];
        let c = held_item_color(&s);
        for ch in c {
            assert!((ch - 80.0 / 255.0).abs() < 1e-6, "{c:?}");
        }
        let layer = held_item_layers(&s)[0];
        assert!(
            (layer.color[3] - 80.0 / 255.0).abs() < 1e-6,
            "{:?}",
            layer.color
        );
    }

    /// F463 c2165 — `DrawPlayer_27_HeldItem`'s secondary passes: 5466 origin
    /// override (`:3268-3270`), the `Item.GetColor` pass (`:3494-3498`), the
    /// GlowMask pass with the 5670/5671 phase colours (`:3499-3510`), the
    /// staff 3870 GlowMask[238] (`:3437-3441`) and the 3788 four-orb
    /// GlowMask[220] ring (`:3479-3489`).
    #[test]
    fn f463_c2165_held_item_origin_color_and_extra_passes() {
        // `:3268-3270`: 5466 overrides origin to (6, H-6) at dir 1, so the
        // top-left moves (-6, +6) from the plain (0, H) origin.
        let mut s = base();
        s.hold_style = 1;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [20.0, 28.0];
        let plain = held_item_layers(&s)[0];
        s.item_type = 5466;
        let grenade = held_item_layers(&s)[0];
        assert!((grenade.pos[0] - (plain.pos[0] - 6.0)).abs() < 1e-4);
        assert!((grenade.pos[1] - (plain.pos[1] + 6.0)).abs() < 1e-4);

        // `:3494-3498`: item 22 Iron Bar (`Item.cs:1600` color
        // (160,145,130,110)) adds the `Item.GetColor` copy.
        let mut s = base();
        s.hold_style = 1;
        s.item_type = 22;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [16.0, 16.0];
        s.light_bright = [0.5, 0.5, 0.5];
        let layers = held_item_layers(&s);
        assert_eq!(layers.len(), 2, "base + Item.GetColor pass");
        // lit = (127,127,127,255); GetColor(22) = (32,17,2,110) — alpha is
        // `110 - (255 - 255) = 110` (`Item.cs:41540`).
        let c = layers[1].color;
        assert!((c[0] - 32.0 / 255.0).abs() < 1e-6, "{c:?}");
        assert!((c[1] - 17.0 / 255.0).abs() < 1e-6, "{c:?}");
        assert!((c[2] - 2.0 / 255.0).abs() < 1e-6, "{c:?}");
        assert!((c[3] - 110.0 / 255.0).abs() < 1e-6, "{c:?}");

        // `:3499-3510`: 5670 Rainbow Phaseblade (glow_mask 372, shoot 1101)
        // draws two glow copies: the switch colour and `drawColor` A=127.
        let glow = Some(BgTex {
            uv: [0.25, 0.5, 0.5, 1.0],
            w: 32.0,
            h: 32.0,
        });
        let mut a = base_assets();
        a.player_glow = vec![(372, glow), (373, glow)];
        let mut s = base();
        s.hold_style = 1;
        s.item_type = 5670;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [32.0, 32.0];
        // `Item.cs:41289` seeds the multi-lerp from `Main.LocalPlayer.
        // miscCounterNormalized`, not the drawn player's counter: keep the two
        // different so the source is witnessed.
        s.misc_counter = 150;
        s.local_misc_counter = 0;
        let layers = held_item_layers_with(&s, &a);
        assert_eq!(layers.len(), 3, "base + two GlowMask[372] passes");
        let g1 = layers[1];
        let g2 = layers[2];
        // `Item.GetPhaseColorDirect` (`Item.cs:41302-41359`): `new Color(float,
        // float, float)` rounds (banker's) 0.1*255 = 25.5 -> 26 and
        // 0.5*255 = 127.5 -> 128, so `MultiLerp(0)` is (26, 128, 255, 255).
        assert!((g1.color[0] - 26.0 / 255.0).abs() < 1e-6, "{:?}", g1.color);
        assert!((g1.color[1] - 128.0 / 255.0).abs() < 1e-6);
        assert!((g1.color[2] - 1.0).abs() < 1e-6);
        assert!((g1.color[3] - 1.0).abs() < 1e-6);
        assert!((g2.color[3] - 127.0 / 255.0).abs() < 1e-6, "{:?}", g2.color);
        assert_eq!(g1.uv, [0.25, 0.5, 0.5, 1.0]);

        // `:3437-3441`: staff 3870 Apprentice Staff T3 adds GlowMask[238]
        // (white, A=127) at the base sprite's position/rotation.
        let mut a = base_assets();
        a.player_glow = vec![(
            238,
            Some(BgTex {
                uv: [0.1, 0.2, 0.3, 0.4],
                w: 40.0,
                h: 40.0,
            }),
        )];
        let mut s = base();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.use_style = 5;
        s.item_type = 3870;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [40.0, 40.0];
        let layers = held_item_layers_with(&s, &a);
        assert_eq!(layers.len(), 2, "base + GlowMask[238]");
        assert_eq!(layers[1].pos, layers[0].pos);
        assert_eq!(layers[1].size, [40.0, 40.0]);
        assert_eq!(layers[1].rotation, layers[0].rotation);
        for (got, want) in layers[1].uv.iter().zip([0.1f32, 0.2, 0.3, 0.4]) {
            assert!((got - want).abs() < 1e-6, "glow uv {got} != {want}");
        }
        assert!((layers[1].color[0] - 1.0).abs() < 1e-6);
        assert!((layers[1].color[1] - 1.0).abs() < 1e-6);
        assert!((layers[1].color[2] - 1.0).abs() < 1e-6);
        assert!((layers[1].color[3] - 127.0 / 255.0).abs() < 1e-6);

        // `:3479-3489`: Onyx Blaster 3788 draws four GlowMask[220] orbs;
        // miscCounter 0 -> num10 = 1 -> (80,40,252,0) * 1.0 * 0.5 =
        // (40, 20, 126, 0).
        let mut a = base_assets();
        a.player_glow = vec![(
            220,
            Some(BgTex {
                uv: [0.0, 0.0, 0.5, 1.0],
                w: 80.0,
                h: 40.0,
            }),
        )];
        let mut s = base();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.use_style = 5;
        s.item_type = 3788;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [50.0, 20.0];
        s.misc_counter = 0;
        let layers = held_item_layers_with(&s, &a);
        assert_eq!(layers.len(), 5, "base + four GlowMask[220] orbs");
        let orb = layers[1];
        assert!((orb.color[0] - 40.0 / 255.0).abs() < 1e-6, "{:?}", orb.color);
        assert!((orb.color[1] - 20.0 / 255.0).abs() < 1e-6);
        assert!((orb.color[2] - 126.0 / 255.0).abs() < 1e-6);
        assert_eq!(orb.color[3], 0.0);
        assert_eq!(orb.size, [80.0, 40.0]);
        assert_eq!(orb.uv, [0.0, 0.0, 0.5, 1.0]);
        for k in 2..5 {
            assert_ne!(layers[k].pos, orb.pos);
        }
    }

    /// F464 c2166 (a16-048) — `PlayerDrawLayers.cs:3293-3302`: the
    /// `useStyle == 8` quarter-turn and `(2*dir, 2)` origin are NOT gated on
    /// the swing; a club held at rest (`holdStyle 1`, `itemAnimation == 0`)
    /// is drawn turned 90 degrees.
    #[test]
    fn f464_c2166_use_style_8_turns_at_rest() {
        let mut s = base();
        s.swing = 0.0;
        s.hold_style = 1;
        s.use_style = 8;
        s.item_uv = Some([0.0, 0.0, 1.0, 1.0]);
        s.item_size = [20.0, 28.0];
        let item = &held_item_layers(&s)[0];
        // holdStyle 1 generic anchor: (100 + 10 + (10 + 2), 200 + 24) = (122, 224).
        // origin = (2, 2), rotation = -PI/2 -> rotated origin (2, -2);
        // top-left = anchor - rotated origin = (120, 226).
        assert!(
            (item.rotation + std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "rotation {:?}",
            item.rotation
        );
        assert!((item.pos[0] - 120.0).abs() < 1e-4, "{:?}", item.pos);
        assert!((item.pos[1] - 226.0).abs() < 1e-4, "{:?}", item.pos);
    }

    /// F464 c2166 (a16-047, 3779 arm) — `PlayerDrawLayers.cs:3362-3379`: the
    /// Spirit Flame draws the full item frame at
    /// `Floor(ItemLocation + (W/2*dir, 0))` with origin `Size()/2`, four
    /// orbiting `GlowMask[218]` copies (`(120,40,222,0) * (cos*... + 0.85) *
    /// 0.5`) and the `MultiplyRGBA((0.5,0.5,0.5,0.8))` item tint.
    #[test]
    fn f464_c2166_spirit_flame_3779_special_draw() {
        let mut a = base_assets();
        a.player_glow = vec![(218, tex(32.0, 32.0))];
        let mut s = base();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.use_style = 5;
        s.item_type = 3779;
        s.item_uv = Some([0.0, 0.0, 0.5, 1.0]);
        s.item_size = [32.0, 32.0];
        s.misc_counter = 0;
        let layers = held_item_layers_with(&s, &a);
        assert_eq!(layers.len(), 5, "4 GlowMask[218] ring copies + the item frame");
        // `ItemLocation` = Center + (6, 6) = (110 + 6, 221 + 6) = (116, 227);
        // vector5 = (16, 0); base = (132, 227); origin2 = (16, 16) -> TL (116, 211).
        let base_layer = &layers[4];
        assert!((base_layer.pos[0] - 116.0).abs() < 1e-4, "{:?}", base_layer.pos);
        assert!((base_layer.pos[1] - 211.0).abs() < 1e-4, "{:?}", base_layer.pos);
        assert_eq!(base_layer.size, [32.0, 32.0]);
        assert_eq!(base_layer.uv, [0.0, 0.0, 0.5, 1.0]);
        assert!((base_layer.color[0] - 127.0 / 255.0).abs() < 1e-6);
        assert!((base_layer.color[1] - 127.0 / 255.0).abs() < 1e-6);
        assert!((base_layer.color[2] - 127.0 / 255.0).abs() < 1e-6);
        assert!((base_layer.color[3] - 204.0 / 255.0).abs() < 1e-6);
        // miscCounter 0 -> num4 = 1 -> f1 = 1.0 -> (120,40,222,0)*0.5 =
        // (60, 20, 111, 0); k = 0 offset (2, 0) -> TL (118, 211).
        let g0 = &layers[0];
        assert!((g0.pos[0] - 118.0).abs() < 1e-4, "{:?}", g0.pos);
        assert!((g0.pos[1] - 211.0).abs() < 1e-4, "{:?}", g0.pos);
        assert!((g0.color[0] - 60.0 / 255.0).abs() < 1e-6, "{:?}", g0.color);
        assert!((g0.color[1] - 20.0 / 255.0).abs() < 1e-6);
        assert!((g0.color[2] - 111.0 / 255.0).abs() < 1e-6);
        assert_eq!(g0.color[3], 0.0);
        // Facing left: vector5 = (-16, 0), ItemLocation = Center - (6, 0)
        // -> base = (110 - 6 - 16, 227) = (88, 227), TL x = 88 - 16 = 72;
        // the item and glow source quads flip horizontally.
        s.facing = -1.0;
        let left = held_item_layers_with(&s, &a);
        assert_eq!(left.len(), 5);
        assert!((left[4].pos[0] - 72.0).abs() < 1e-4, "{:?}", left[4].pos);
        assert_eq!(left[4].uv, [0.5, 0.0, 0.0, 1.0]);
        assert_eq!(left[0].uv, [1.0, 0.0, 0.0, 1.0]);
    }

    /// F464 c2172 (a16-054) — `PlayerDrawLayers.cs:30-38` + `:3130-3146`:
    /// 26_SolarShield rides the `extra_MountPlus` `(int)mountOffSet / 2`
    /// (`HeightOffsetVisual` = the mount's `PlayerOffset`) and truncates the
    /// centre `(Position + width/2, Position + height/2)` to ints.
    #[test]
    fn f464_c2172_solar_shield_mount_half_and_centre_truncation() {
        let mut a = base_assets();
        a.solar_shields[0] = tex(40.0, 40.0);
        let mut s = base();
        s.solar_shields = 1;
        s.position = [100.7, 200.6];
        s.solar_shield_pos[0] = [5.0, 7.0];
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 30,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let l = solar_shield_layer(&s, &a).expect("solar shield");
        // mount_half = (int)30 / 2 = 15; centre = ((int)(100.7 + 10),
        // (int)(200.6 + 15 + 21)) = (110, 236); p = (115, 243);
        // origin = Size()/2 = (20, 20) -> pos (95, 223).
        assert!((l.pos[0] - 95.0).abs() < 1e-6, "{:?}", l.pos);
        assert!((l.pos[1] - 223.0).abs() < 1e-6, "{:?}", l.pos);
        // `height / 2` is integer division: a 43-high hitbox still adds 21.
        s.player_size = [20.0, 43.0];
        let odd = solar_shield_layer(&s, &a).expect("solar shield odd height");
        assert!((odd.pos[1] - 223.0).abs() < 1e-6, "{:?}", odd.pos);
        // Unmounted: no mount half; centre y = (int)(200.6 + 21) = 221.
        s.mount = None;
        s.player_size = [20.0, 42.0];
        let plain = solar_shield_layer(&s, &a).expect("solar shield unmounted");
        assert!((plain.pos[1] - (221.0 + 7.0 - 20.0)).abs() < 1e-6, "{:?}", plain.pos);
    }

    /// F464 c2173 (a16-055) — `PlayerDrawLayers.cs:3926-3948`/`:3970-3992`:
    /// front 12 (Shimmer Cloak) draws ten 2-px `GlowMask[331]` strips after
    /// each 20-px half, coloured by
    /// `GetShimmerGlitterColor(top:true, i/16f, 0)` at alpha 0, shader cFront.
    #[test]
    fn f464_c2173_front_12_shimmer_glitter_strips() {
        let mut a = base_assets();
        a.acc_front[12] = tex(40.0, 1120.0);
        a.player_glow = vec![(331, tex(40.0, 1120.0))];
        let mut s = base();
        s.front_acc = 12;
        s.c_front = 5;
        s.body_frame = 0;
        s.global_time = 0.0;
        let layers = assemble_layers(&s, &a);
        let backs: Vec<&LayerSprite> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAcc)
            .collect();
        let fronts: Vec<&LayerSprite> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAccFront)
            .collect();
        assert_eq!(backs.len(), 11, "back half + 10 strips");
        assert_eq!(fronts.len(), 11, "front half + 10 strips");
        let close = |a: [f32; 4], b: [f32; 4]| {
            for k in 0..4 {
                assert!((a[k] - b[k]).abs() < 1e-6, "{a:?} vs {b:?}");
            }
        };
        // Back half (right 20 px) at (110, 190); strip 0 source x 20..22,
        // strip 9 x 38..40, all 56 px tall, on the body row 0.
        let b0 = backs[1];
        assert_eq!(b0.size, [2.0, 56.0]);
        assert_eq!(b0.pos, [110.0, 190.0]);
        close(b0.uv, [0.5, 0.0, 0.55, 0.05]);
        assert_eq!(backs[10].pos, [128.0, 190.0]);
        assert!((backs[10].uv[0] - 0.95).abs() < 1e-6);
        assert!((backs[10].uv[2] - 1.0).abs() < 1e-6);
        // Front half (left 20 px) at (90, 190); strip 0 source x 0..2.
        let f0 = fronts[1];
        assert_eq!(f0.pos, [90.0, 190.0]);
        close(f0.uv, [0.0, 0.0, 0.05, 0.05]);
        assert!((fronts[10].uv[0] - 0.45).abs() < 1e-6);
        assert!((fronts[10].uv[2] - 0.5).abs() < 1e-6);
        // i = 0, tve = 0 -> hue 0 -> hsl(0,1,0.5) = (255,0,0); * 0.5 = 127;
        // alpha 0 (premultiplied additive glitter), cFront dye, shadow 0.
        assert!((b0.color[0] - 127.0 / 255.0).abs() < 1e-6, "{:?}", b0.color);
        assert_eq!(b0.color[1], 0.0);
        assert_eq!(b0.color[2], 0.0);
        assert_eq!(b0.color[3], 0.0);
        assert!(backs.iter().all(|l| l.dye == 5));
        assert!(fronts.iter().all(|l| l.dye == 5));
        // Facing left: num2 = 18, num4 = -2 -> strip 0 left edge at
        // base.x + 18 (108 for the back half at 90, 128 for the front half
        // at 110) and the source quads mirrored.
        s.facing = -1.0;
        let flipped = assemble_layers(&s, &a);
        let fb: Vec<&LayerSprite> = flipped
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAcc)
            .collect();
        let ff: Vec<&LayerSprite> = flipped
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAccFront)
            .collect();
        assert_eq!(fb[1].pos, [108.0, 190.0]);
        assert_eq!(fb[10].pos, [90.0, 190.0]);
        close(fb[1].uv, [0.55, 0.0, 0.5, 0.05]);
        assert_eq!(ff[1].pos, [128.0, 190.0]);
        assert_eq!(ff[10].pos, [110.0, 190.0]);
        close(ff[1].uv, [0.05, 0.0, 0.0, 0.05]);
        // Seated: both halves sit inside the TorsoPlus span -> the strips
        // carry the same `seat_drop` (-4) as their base half.
        let mut seated = base();
        seated.front_acc = 12;
        seated.c_front = 5;
        seated.sitting = true;
        seated.seat_y_offset = -4;
        let ls = assemble_layers(&seated, &a);
        let sb: Vec<&LayerSprite> = ls
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAcc)
            .collect();
        let sf: Vec<&LayerSprite> = ls
            .iter()
            .filter(|l| l.part == PlayerPart::FrontAccFront)
            .collect();
        assert_eq!(sb[0].pos[1], 186.0);
        assert_eq!(sb[1].pos[1], 186.0);
        assert_eq!(sf[0].pos[1], 186.0);
        assert_eq!(sf[1].pos[1], 186.0);
    }

    /// c20348 — `PlayerDrawLayers.cs:630-651`: back 36 (ShimmerCloak) draws
    /// twenty 2-px `GlowMask[332]` strips after the base AccBack sprite at
    /// `base.pos + (2i, 0)` (reversed `(38 - 2i)` + mirrored uv when facing
    /// left), source 2x56 on the body row, alpha 0, cBack dye.
    #[test]
    fn c20348_back_36_shimmer_glitter_strips() {
        let mut a = base_assets();
        a.acc_back[36] = tex(40.0, 1120.0);
        let mut s = base();
        s.back = 36;
        s.c_back = 5;
        s.body_frame = 0;
        s.global_time = 0.0;
        // No GlowMask[332] sheet: the base sprite only.
        let bare = assemble_layers(&s, &a);
        let n_bare = bare.iter().filter(|l| l.part == PlayerPart::BackAcc).count();
        assert_eq!(n_bare, 1, "base only without the GlowMask[332] sheet");
        a.player_glow = vec![(332, tex(40.0, 1120.0))];
        let layers = assemble_layers(&s, &a);
        let backs: Vec<&LayerSprite> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::BackAcc)
            .collect();
        assert_eq!(backs.len(), 21, "base + 20 strips");
        let base_pos = backs[0].pos;
        assert_eq!(backs[1].size, [2.0, 56.0]);
        assert_eq!(backs[1].pos, base_pos);
        assert_eq!(backs[20].pos, [base_pos[0] + 38.0, base_pos[1]]);
        // i = 0, tve = 0 -> hue 0 -> hsl(0,1,0.5) = (255,0,0); * 0.5 = 127;
        // alpha 0, source x 0..2 on the body row 0.
        assert!((backs[1].uv[0] - 0.0).abs() < 1e-6);
        assert!((backs[1].uv[2] - 0.05).abs() < 1e-6);
        assert_eq!(backs[1].uv[1], 0.0);
        assert!((backs[1].color[0] - 127.0 / 255.0).abs() < 1e-6, "{:?}", backs[1].color);
        assert_eq!(backs[1].color[1], 0.0);
        assert_eq!(backs[1].color[3], 0.0);
        assert!(backs.iter().all(|l| l.dye == 5));
        // Facing left: num2 = 38, num4 = -2, mirrored quads.
        s.facing = -1.0;
        let flipped = assemble_layers(&s, &a);
        let fb: Vec<&LayerSprite> = flipped
            .iter()
            .filter(|l| l.part == PlayerPart::BackAcc)
            .collect();
        assert_eq!(fb[1].pos, [base_pos[0] + 38.0, base_pos[1]]);
        assert_eq!(fb[20].pos, base_pos);
        assert!((fb[1].uv[0] - 0.05).abs() < 1e-6);
    }

    /// c20342/c20344 — `Mount.cs:5901-5904`: a `Mount.Cart` row flips by
    /// `playerEffect` toggled when `sign(velocity.X) == -direction`.
    #[test]
    fn c20344_cart_reverse_direction_flip() {
        let mut a = base_assets();
        let idx = crate::mount::mount_index(13).expect("mincart wood row");
        a.mount_front[idx] = tex(360.0, 224.0);
        let mut s = base();
        s.mount = Some(MountDraw {
            id: 13,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let flipped = |spr: &LayerSprite| spr.uv[0] > spr.uv[2];
        // Facing right: at rest / moving right keep the unflipped effect.
        s.facing = 1.0;
        s.velocity_x = 0.0;
        assert!(!flipped(&mount_strip(&s, &a, 2).expect("front")));
        s.velocity_x = 1.0;
        assert!(!flipped(&mount_strip(&s, &a, 2).expect("front")));
        // Backing up (velocity.X < 0) toggles FlipHorizontally.
        s.velocity_x = -1.0;
        assert!(flipped(&mount_strip(&s, &a, 2).expect("front")));
        // Facing left: moving left keeps the horizontal flip; moving right
        // toggles it off.
        s.facing = -1.0;
        s.velocity_x = -1.0;
        assert!(flipped(&mount_strip(&s, &a, 2).expect("front")));
        s.velocity_x = 1.0;
        assert!(!flipped(&mount_strip(&s, &a, 2).expect("front")));
    }

    /// c20340/c20341 — `Mount.cs:5820`: the Fairy Queen (61) drawType 3
    /// colour reads the local player's dev name (`App.player_name`).
    #[test]
    fn c20340_fairy_queen_reads_the_local_player_name() {
        let mut a = base_assets();
        let idx = crate::mount::mount_index(61).expect("pixie row");
        a.mount_front_extra[idx] = tex(360.0, 224.0);
        let mut s = base();
        s.mount = Some(MountDraw {
            id: 61,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let center = player_center(&s);
        let p = glam::Vec2::new(center[0], center[1]);
        set_fairy_player_name("Redigit");
        let extra = mount_strip(&s, &a, 3).expect("pixie extra");
        let fq = crate::mount_dust::fairy_queen_weapons_color_full(
            "Redigit", true, p, p, 0.41, 1.0, 0.15, 1.0, 0.7,
        );
        assert!((extra.color[0] - fq.r as f32 / 255.0).abs() < 1e-6, "{:?}", extra.color);
        assert!((extra.color[3] - (fq.a as f32 / 255.0 * 0.65)).abs() < 1e-6);
        // A non-dev name takes the generic path.
        set_fairy_player_name("Player");
        assert_eq!(fairy_player_name(), None);
        let generic = mount_strip(&s, &a, 3).expect("pixie extra");
        assert_ne!(generic.color[0], extra.color[0]);
    }

    /// F464 c2173 (a16-079) — `PlayerDrawLayers.cs:4165-4171`:
    /// 38_EyebrellaCloud builds its anchor from
    /// `MountedCenter - (0, height*0.5) + pos` with `pos = (0,-70)` passed
    /// through `ApplyHeadOffsetFromMount`, plus `(-14,0)*Directions` on
    /// mount 54; the old arm used `Position` and skipped the mount offset.
    #[test]
    fn f464_c2173_eyebrella_mount_offset_and_mounted_center() {
        let mut a = base_assets();
        a.eyebrella_cloud = tex(80.0, 480.0);
        let mut s = base();
        s.eyebrella_cloud = true;
        s.position = [100.0, 200.0];
        // Unmounted: pos = (0, -70), MountedCenter - height/2 = position +
        // (width/2, 0) -> anchor (110, 130); origin (40, 40) -> (70, 90).
        let plain = eyebrella_layers(&s, &a);
        assert_eq!(plain.len(), 3);
        assert_eq!(plain[2].pos, [70.0, 90.0]);
        // Rat (55) frame 0: ApplyHeadOffsetFromMount = (0, 18) -> pos
        // (0, -52); anchor (110, 148) -> pos (70, 108).
        s.mount = Some(MountDraw {
            id: 55,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let rat = eyebrella_layers(&s, &a);
        assert_eq!(rat[2].pos, [70.0, 108.0]);
        // Rat frame 4: table arm (4, 2) -> head offset (4, 20) -> pos (4, -50);
        // anchor (114, 150) -> pos (74, 110).
        s.mount = Some(MountDraw {
            id: 55,
            frame: 4,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let rat4 = eyebrella_layers(&s, &a);
        assert_eq!(rat4[2].pos, [74.0, 110.0]);
        // Velociraptor (54) frame 0: head offset (23,-8) + the extra
        // (-14,0) -> pos (9, -78). The port's position carries the (-14,0)
        // VisualPositionOffset, so with position (86, 200) player.x = 100:
        // anchor x = 86 + 14 + 10 + 9 = 119, y = 200 - 78 = 122 ->
        // pos (79, 82). gfxOffY does not ride MountedCenter (`player.position`).
        s.position = [86.0, 200.0];
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let raptor = eyebrella_layers(&s, &a);
        assert_eq!(raptor[2].pos, [79.0, 82.0]);
        s.gfx_off_y = 5.0;
        let eased = eyebrella_layers(&s, &a);
        assert_eq!(eased[2].pos, [79.0, 77.0]);
    }

    /// F464 c2173 (a16-206) — `PlayerDrawLayers.cs:4102-4104`: the CTG ring
    /// centre is `((int)(Center.X), (int)(Position.Y - num7))` then
    /// `-= VisualPositionOffset`; the port did not truncate either component.
    #[test]
    fn f464_c2173_ctg_centre_is_int_truncated() {
        let mut a = base_assets();
        a.gems[0] = tex(16.0, 16.0);
        let mut s = base();
        s.owned_large_gems = 1;
        s.position = [100.7, 200.6];
        s.misc_counter = 0;
        let out = ctg_layers(&s, &a);
        assert_eq!(out.len(), 1);
        // centre = ((int)(100.7 + 10), (int)(200.6 - 38)) = (110, 162);
        // count = 1 -> num3 = 0 -> the gem sits at the centre; origin 8,
        // scale = (255/1000 + 0.8) * (1 - 0.06) = 0.9917.
        let scale = (255.0 / 1000.0 + 0.8) * (1.0 - 0.06);
        let expect = [110.0 - 8.0 * scale, 162.0 - 8.0 * scale];
        assert!((out[0].pos[0] - expect[0]).abs() < 1e-4, "{:?}", out[0].pos);
        assert!((out[0].pos[1] - expect[1]).abs() < 1e-4, "{:?}", out[0].pos);
        // Mount 54's VisualPositionOffset (-14, 0) is subtracted after the
        // truncation: position (86.7, 200.6) -> (int)(96.7) + 14 = 110.
        s.position = [86.7, 200.6];
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        });
        let m = ctg_layers(&s, &a);
        assert!((m[0].pos[0] - expect[0]).abs() < 1e-4, "{:?}", m[0].pos);
        assert!((m[0].pos[1] - expect[1]).abs() < 1e-4, "{:?}", m[0].pos);
    }

    /// c20378-c20386 — the seated `torsoOffset` on 26_SolarShield/24_Pulley
    /// (`LegacyPlayerRenderer.cs:205-246`), the rotated pulley pivot, the
    /// `FlipVertically` playerEffect under `gravDir == -1` and the CTG
    /// `Main.mouseTextColor` scale/alpha pulse (`PlayerDrawLayers.cs:4120`).
    #[test]
    fn c20378_c20386_seat_drop_pulley_pivot_grav_flip_and_ctg_pulse() {
        let mut a = base_assets();
        a.pulley = tex(24.0, 48.0);
        a.solar_shields[0] = tex(40.0, 40.0);
        a.frozen = tex(40.0, 56.0);
        a.ice_barrier = tex(40.0, 672.0);
        a.gems[0] = tex(16.0, 16.0);
        let mut s = base();
        // Seated solar shield: centre y = (int)(200 + (-4) + 21) = 217.
        s.solar_shields = 1;
        s.sitting = true;
        s.seat_y_offset = -4;
        let solar = solar_shield_layer(&s, &a).expect("solar shield");
        assert!((solar.pos[1] - 197.0).abs() < 1e-6, "{:?}", solar.pos);
        // Pulley dir 1: rotation -0.35; TL = anchor - R(rot) * origin.
        s.sitting = false;
        s.pulley = true;
        s.pulley_dir = 1;
        let p = pulley_layer(&s, &a).expect("pulley");
        let rot = 0.35f32 * -1.0;
        let (sn, cs) = rot.sin_cos();
        let want = [
            111.0 - (12.0 * cs - 12.0 * sn),
            197.0 - (12.0 * sn + 12.0 * cs),
        ];
        assert!((p.pos[0] - want[0]).abs() < 1e-4, "{:?} vs {want:?}", p.pos);
        assert!((p.pos[1] - want[1]).abs() < 1e-4, "{:?} vs {want:?}", p.pos);
        // Seated pulley dir 2: py = 200 - 4 + 21 + 2 - 25 = 194.
        s.pulley_dir = 2;
        s.sitting = true;
        let ps = pulley_layer(&s, &a).expect("seated pulley");
        assert_eq!(ps.pos, [89.0, 182.0]);
        // gravDir -1: frozen/ice barrier quads mirror vertically.
        s.pulley = false;
        s.sitting = false;
        s.frozen = true;
        s.grav_dir = -1.0;
        let frozen_uv = a.frozen.unwrap().uv;
        let fr = frozen_layer(&s, &a).expect("frozen");
        assert_eq!(fr.uv, flip_uv_v(frozen_uv, true));
        s.ice_barrier = true;
        let ice_tex = a.ice_barrier.unwrap();
        let ice = ice_barrier_layer(&s, &a).expect("ice barrier");
        assert_eq!(ice.uv, flip_uv_v(strip_uv(&ice_tex, 0, 12), true));
        // CTG gems read mouse_text_color: scale + integer /2 alpha.
        s.frozen = false;
        s.ice_barrier = false;
        s.grav_dir = 1.0;
        s.owned_large_gems = 1;
        s.mouse_text_color = 255;
        let g255 = ctg_layers(&s, &a);
        assert!((g255[0].color[3] - 127.0 / 255.0).abs() < 1e-6, "{:?}", g255[0].color);
        s.mouse_text_color = 190;
        let g190 = ctg_layers(&s, &a);
        assert!((g190[0].color[3] - 95.0 / 255.0).abs() < 1e-6, "{:?}", g190[0].color);
        assert!(g190[0].size[0] < g255[0].size[0], "scale pulses with mouseTextColor");
    }

    /// F464 c2174 (a01-053, a16-207) — `PlayerDrawLayers.cs:2642-2671`: the
    /// eyelid is one full 40x56 frame of the 40x168 sheet (`Frame(1,3)`),
    /// not a 56/3-tall quad, and its `(0, headgear - 2)` shift and vertical
    /// flip follow `gravDir` (`playerEffect`).
    #[test]
    fn f464_c2174_eyelid_full_frame_and_grav_flip() {
        let mut a = base_assets();
        a.eyelid = tex(40.0, 168.0);
        let mut s = base();
        s.body_frame = 7; // `OffsetsPlayerHeadgear[7]` Y = 0 -> shift -2.
        s.eye_frame = 2;
        let l = eyelid_layer(&s, &a).expect("eyelid");
        assert_eq!(l.size, [40.0, 56.0], "a full 40x56 frame, not 56/3");
        let t = a.eyelid.unwrap();
        assert_eq!(l.uv, strip_uv(&t, 2, 3));
        assert!((l.uv[1] - 2.0 / 3.0).abs() < 1e-6, "{:?}", l.uv);
        assert!(
            (l.pos[0] - 90.0).abs() < 1e-4 && (l.pos[1] - 188.0).abs() < 1e-4,
            "{:?}",
            l.pos
        );
        // gravDir = -1: the shift negates ((0 - 2) * -1 = +2) and the frame
        // flips vertically exactly once through body_layers' final pass.
        s.grav_dir = -1.0;
        let g = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Eyelid)
            .expect("eyelid grav");
        assert_eq!(g.size, [40.0, 56.0]);
        assert_eq!(g.uv, flip_uv_v(strip_uv(&t, 2, 3), true));
        assert!(
            (g.pos[0] - 90.0).abs() < 1e-4 && (g.pos[1] - 198.0).abs() < 1e-4,
            "{:?}",
            g.pos
        );
    }

    /// c20402 — `Player.cs:37317-37320`: a visible Leinfors Accessory (3929)
    /// arms `leinforsHair`, the `DrawPlayer_07_LeinforsHairShampoo` gate
    /// (`PlayerDrawLayers.cs:400`); a hidden row does not.
    #[test]
    fn c20402_leinfors_hair_tracks_the_visible_3929_accessory() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        assert!(!visible_accessory_slots(&p).leinfors_hair);
        p.equipped[3] = 3929;
        assert!(visible_accessory_slots(&p).leinfors_hair);
        p.hide_visible_accessory[3] = true;
        assert!(!visible_accessory_slots(&p).leinfors_hair);
    }

    /// A07-0101 — `Player.cs:37313-37316`: the card-preview accessory fold
    /// arms `yoraiz0r_darkness` for a visible Yoraiz0r's Scowl (3581), in a
    /// visible functional slot or any vanity slot; hidden functional slots and
    /// every other item leave it clear.
    #[test]
    fn a07_0101_preview_yoraiz0r_darkness_from_scowl_3581() {
        let mut equipped = [0u16; 20];
        let dye = [0u16; 10];
        let hide = [false; 10];
        assert!(!preview_accessory_slots(&equipped, &dye, &hide, false).yoraiz0r_darkness);
        equipped[3] = 3581;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        assert!(acc.yoraiz0r_darkness, "visible functional 3581");
        // A hidden functional slot is skipped (`:37129`), the vanity rows are not.
        let mut hide3 = [false; 10];
        hide3[3] = true;
        assert!(!preview_accessory_slots(&equipped, &dye, &hide3, false).yoraiz0r_darkness);
        equipped[3] = 0;
        equipped[13] = 3581;
        let acc = preview_accessory_slots(&equipped, &dye, &hide3, false);
        assert!(acc.yoraiz0r_darkness, "vanity 3581 always counts");
        // 3929 (Leinfors' Luxury Shampoo) arms leinfors_hair the same way.
        equipped[13] = 3929;
        assert!(preview_accessory_slots(&equipped, &dye, &hide3, false).leinfors_hair);
        // The base preview state starts cleared; the card wiring arms it.
        assert!(!preview_base_state().yoraiz0r_darkness);
    }

    /// A07-0102 — `Player.cs:37117-37120` / `:37139` + `:37175-37198`:
    /// `ItemIsVisuallyIncompatible` gates the preview's visible slots (body 96
    /// + tail-layer back, frog-leg legs + shoe 15, body 93/83 + balloon 18)
    /// while the `UpdateDyes` caches still fold.
    #[test]
    fn a07_0102_preview_accessory_slots_apply_visual_incompatibility() {
        let mut dye = [0u16; 10];
        dye[3] = 1007; // Red Dye
        let hide = [false; 10];
        let c3 = crate::dye::shader_id_for(1007);
        // body 96 (1839 Space Creature Shirt) hides tail-layer back 25 (4769 Dog Tail).
        let mut equipped = [0u16; 20];
        equipped[1] = 1839;
        equipped[3] = 4769;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        // Body 96's own included tail cape 18 (`PlayerFrame` `:36169-36187`)
        // takes over; the tail accessory 25 is dropped by the gate. (Without
        // body 96 the accessory wins with its own dye.)
        assert_eq!(acc.tail, 18, "body 96 drops the tail-layer back accessory");
        equipped[1] = 0;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        assert_eq!(acc.tail, 25, "Dog Tail with no body 96");
        assert_eq!(acc.c_tail, c3, "the dye cache folds");
        // The same body 96 in the SOCIAL body slot (11) gates too.
        equipped[11] = 1839;
        assert_eq!(preview_accessory_slots(&equipped, &dye, &hide, false).tail, 18);
        equipped[11] = 0;
        // legs 106 (2419 Mermaid Tail, raw before SetMatch) + shoe 15 (2423 Frog Leg).
        let mut equipped = [0u16; 20];
        equipped[2] = 2419;
        equipped[3] = 2423;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        assert_eq!(acc.shoe, -1, "frog-leg shoe under Mermaid Tail legs");
        assert_eq!(acc.c_shoe, c3);
        equipped[2] = 0;
        assert_eq!(preview_accessory_slots(&equipped, &dye, &hide, false).shoe, 15);
        // body 93 (1820 Reaper Robe) + balloon 18 (5076 Royal Scepter).
        let mut equipped = [0u16; 20];
        equipped[1] = 1820;
        equipped[3] = 5076;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        assert_eq!(acc.balloon_front, -1, "balloon 18 under body 93");
        assert_eq!(acc.c_balloon_front, c3);
        equipped[1] = 0;
        let acc = preview_accessory_slots(&equipped, &dye, &hide, false);
        assert_eq!(acc.balloon_front, 18);
    }

    /// A07-0208 — `Player.cs:36220-36223`: back 38 (Chippy's Cloak) hides
    /// while wings 48 draw through `ShouldDrawWingsThatAreAlwaysAnimated`
    /// (airborne, not grappling, not floating, mount.CanUseWings).
    #[test]
    fn a07_0208_chippys_cloak_back_38_hides_with_wings_48_airborne() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.equipped[3] = 5627; // Chippy's Cloak: back 38 + wing 48
        assert_eq!(visible_accessory_slots(&p).back, 38, "grounded keeps the cloak");
        p.vy = 1.0;
        assert_eq!(p.visible_wings(), 48);
        assert_eq!(visible_accessory_slots(&p).back, -1, "airborne hides back 38");
        p.grappling_active = true;
        assert_eq!(visible_accessory_slots(&p).back, 38, "grappling keeps it");
        p.grappling_active = false;
        p.wet = true;
        p.can_float_in_water = true;
        assert_eq!(visible_accessory_slots(&p).back, 38, "floating keeps it");
        p.wet = false;
        p.can_float_in_water = false;
        assert_eq!(visible_accessory_slots(&p).back, -1, "airborne again");
        // Grappling clears the wing-animated gate even with the wing worn.
        p.grappling_active = true;
        assert_eq!(visible_accessory_slots(&p).back, 38, "grappling keeps back");
    }

    /// A07-0099 — `PlayerDrawLayers.cs:333-336`, `:2690-2773`: face slot 23
    /// (Chippy's Headband) draws the 13-frame `Extra[279]` sheet through
    /// `01_3_BackHead`, tinted `colorArmorHead` and dyed `cFace`.
    #[test]
    fn a07_0099_chippys_headband_layer_draws_extra_279_for_face_23() {
        let mut a = base_assets();
        a.extra_279 = tex(72.0, 40.0 * 13.0);
        assert!(
            crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_279"),
            "Extra_279 must ride the static atlas pack list"
        );
        let mut s = base();
        s.position = [110.0, 210.0];
        s.player_size = [20.0, 42.0];
        s.face = 23;
        s.head_armor = -1;
        s.c_face = 7;
        // At rest (no trail, facing right): frame 0, rotation 0.
        let hb = chippys_headband_layer(&s, &a).expect("face 23 headband");
        assert_eq!(hb.part, PlayerPart::ChippysHeadband);
        assert_eq!(hb.size, [72.0, 40.0], "one of the 13 sheet rows");
        assert_eq!(hb.rotation, 0.0);
        // bx = trunc(110 - 36 + 10) = 84, by = trunc(210 + 42 - 40 + 4) = 216;
        // P = (84 + 1 + 26, 216 - 2 + 22) = (111, 236); origin (26,22) at
        // rotation 0 -> top-left (85, 214).
        assert_eq!(hb.pos, [85.0, 214.0]);
        assert_eq!(hb.color, color_armor_head(&s));
        assert_eq!(hb.uv, [0.0, 0.0, 1.0, 1.0 / 13.0]);
        // MultiLerp (`Utils.cs:279-290`): endpoints 0.3/0.3, midpoint 0.9.
        const WIND: [f32; 10] = [0.3, 0.5, 0.8, 1.0, 0.8, 1.0, 0.7, 0.6, 0.8, 0.3];
        assert!((multi_lerp(0.0, &WIND) - 0.3).abs() < 1e-6);
        assert!((multi_lerp(0.5, &WIND) - 0.9).abs() < 1e-6);
        assert!((multi_lerp(1.0, &WIND) - 0.3).abs() < 1e-6);
        assert!((multi_lerp(0.25, &[0.0, 1.0]) - 0.25).abs() < 1e-6);
        // Trail stretch 80/160 = 0.5 -> frames 1..=6: misc 12 -> 1 + 5*0.5 = 3.5 -> 3.
        s.advanced_shadow_count = 2;
        s.advanced_shadow_pos[0] = [0.0, 0.0];
        s.advanced_shadow_pos[1] = [80.0, 0.0];
        s.misc_counter = 12;
        let hb = chippys_headband_layer(&s, &a).expect("moving headband");
        assert!((hb.uv[1] - 3.0 / 13.0).abs() < 1e-6, "uv {:?}", hb.uv);
        assert!((hb.uv[3] - 4.0 / 13.0).abs() < 1e-6, "uv {:?}", hb.uv);
        // Trail stretch 130/160 = 0.8125 >= 0.8 -> frames 7..=12: misc 9 -> 9.5 -> 9.
        s.advanced_shadow_pos[1] = [130.0, 0.0];
        s.misc_counter = 9;
        let hb = chippys_headband_layer(&s, &a).expect("fast headband");
        assert!((hb.uv[1] - 9.0 / 13.0).abs() < 1e-6, "uv {:?}", hb.uv);
        // Facing left mirrors the origin X to 46 and the source rect.
        s.advanced_shadow_count = 0;
        s.misc_counter = 0;
        s.facing = -1.0;
        let hb = chippys_headband_layer(&s, &a).expect("facing left");
        assert_eq!(hb.uv, [1.0, 0.0, 0.0, 1.0 / 13.0]);
        assert_eq!(hb.pos, [83.0, 214.0]);
        // A non-zero trail angle adds PI facing left (`:2749-2754`).
        s.advanced_shadow_count = 2;
        s.advanced_shadow_pos[0] = [0.0, 0.0];
        s.advanced_shadow_pos[1] = [110.0 - 0.25f32.cos(), 210.0 - 0.25f32.sin()];
        let hb = chippys_headband_layer(&s, &a).expect("trail angle");
        assert!(
            (hb.rotation - (0.25 + std::f32::consts::PI)).abs() < 1e-4,
            "rotation {}",
            hb.rotation
        );
        // Wind term: `-WindForVisuals * 0.45 * Directions.Y * MultiLerp`; at
        // misc 50 (percent 0.5) MultiLerp is 0.9 -> -0.45 * 0.9 = -0.405.
        s.facing = 1.0;
        s.advanced_shadow_count = 0;
        s.wind_for_visuals = 1.0;
        s.misc_counter = 50;
        let hb = chippys_headband_layer(&s, &a).expect("wind");
        assert!((hb.rotation - (-0.405)).abs() < 1e-4, "rotation {}", hb.rotation);
        s.wind_for_visuals = 0.0;
        s.misc_counter = 0;
        // Through assemble_layers the layer takes the cFace dye and needs no
        // helmet; the FaceAcc layer is absent (head 287 skips 22_FaceAcc).
        let layers = assemble_layers(&s, &a);
        let assembled = layers
            .iter()
            .find(|l| l.part == PlayerPart::ChippysHeadband)
            .expect("assembled headband");
        assert_eq!(assembled.dye, 7, "item.shader = drawinfo.cFace");
        assert!(!layers.iter().any(|l| l.part == PlayerPart::FaceAcc));
        s.face = 1;
        assert!(chippys_headband_layer(&s, &a).is_none());
        assert!(assemble_layers(&s, &a)
            .iter()
            .all(|l| l.part != PlayerPart::ChippysHeadband));
    }

    /// A07-0100 — `PlayerDrawLayers.cs:3017-3020` + `:2428-2444`: mount 54's
    /// `23_MountFront` re-runs `21_Head` after the mount front, beard included,
    /// so the Beard layer must sit after the mount layers.
    #[test]
    fn a07_0100_mount_54_beard_draws_after_mount_front() {
        let mut a = base_assets();
        let sheet = || BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w: 40.0,
            h: 56.0,
        };
        a.acc_beard[1] = Some(sheet());
        let idx54 = crate::mount::mount_index(54).expect("mount 54 row");
        a.mount_back = std::array::from_fn(|i| if i == idx54 { Some(sheet()) } else { None });
        a.mount_back_extra =
            std::array::from_fn(|i| if i == idx54 { Some(sheet()) } else { None });
        a.mount_front = std::array::from_fn(|i| if i == idx54 { Some(sheet()) } else { None });
        let mut s = base();
        s.beard = 1;
        // Without a mount the beard still draws (body stack).
        assert!(assemble_layers(&s, &a)
            .iter()
            .any(|l| l.part == PlayerPart::Beard));
        s.mount = Some(MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let layers = assemble_layers(&s, &a);
        let mount_last = layers
            .iter()
            .rposition(|l| l.part == PlayerPart::Mount)
            .expect("mount layers");
        let beard = layers
            .iter()
            .position(|l| l.part == PlayerPart::Beard)
            .expect("beard layer");
        assert!(
            beard > mount_last,
            "beard {beard} must draw after the last mount layer {mount_last} on mount 54"
        );
    }

    /// a16-129 (c2147) — `Player.cs:9674-9681` + `:9685-9826`: `UpdateDyes`
    /// folds the `c*` caches in `UpdateItemDye` over all 20 rows with no
    /// `ItemIsVisuallyIncompatible` gate; compatibility only decides the
    /// visible slot ids (`:37117`/`:37139`).
    #[test]
    fn a16_c2147_dye_caches_fold_for_visually_incompatible_items() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        // Slot 3: Feral Claws (211 → handOn 5 / handOff 9), visible.
        assert_eq!(crate::registry::get(211).unwrap().hand_on_slot, 5);
        assert_eq!(crate::registry::get(211).unwrap().hand_off_slot, 9);
        // Slot 4: Ankh Shield (1613 → shield 4), rejected as visually
        // incompatible with a composite back arm (`:37177-37180`).
        assert_eq!(crate::registry::get(1613).unwrap().shield_slot, 4);
        p.equipped[3] = 211;
        p.dye_slots[3] = 1007; // Red Dye
        p.equipped[4] = 1613;
        p.dye_slots[4] = 1038; // Bright Red Dye
        p.composite_back.enabled = true;
        let out = visible_accessory_slots(&p);
        assert_eq!(out.hand_on, 5, "the visible row keeps its slot id");
        assert_eq!(out.hand_off, 9);
        assert_eq!(out.shield, -1, "the incompatible row exposes no slot id");
        assert_eq!(
            out.c_shield,
            crate::dye::shader_id_for(1038),
            "UpdateItemDye still folds the incompatible row's dye"
        );
        assert_ne!(
            out.c_shield,
            crate::dye::shader_id_for(1007),
            "the shield cache takes the later row's dye, not the earlier one"
        );
        // A hidden functional row hits UpdateItemDye's early return before
        // the caches (`:9691-9700`); it exposes no slot id and no dye.
        p.hide_visible_accessory[3] = true;
        let hidden = visible_accessory_slots(&p);
        assert_eq!(hidden.hand_on, -1);
        assert_eq!(hidden.c_hand_on, 0);
    }

    /// c20152/c20153/c20156 — `Player.cs:9779-9789` (slot 18 folds
    /// `cBalloonFront`) and `:36151-36218` (the `PlayerFrame` post-pass:
    /// body-set gates + included capes).
    #[test]
    fn c20152_front_balloon_dye_and_body_post_pass() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        // Royal Scepter (5076) has balloonSlot 18 → balloonFront.
        assert_eq!(crate::registry::get(5076).unwrap().balloon_slot, 18);
        p.equipped[3] = 5076;
        p.dye_slots[3] = 1007; // Red Dye
        let out = visible_accessory_slots(&p);
        let want = crate::dye::shader_id_for(1007);
        assert_eq!(out.balloon_front, 18);
        assert_eq!(out.balloon, -1);
        assert_eq!(out.c_balloon_front, want, "slot 18 folds cBalloonFront");
        assert_eq!(out.c_balloon, 0, "the back-balloon cache stays untouched");
        // Hallowed Plate Mail (551, body 24, `ArmorIDs.cs:649`) includes back
        // cape 29 stamped with cBody.
        p.equipped[1] = 551;
        p.c_body = crate::dye::shader_id_for(1037);
        let cape = visible_accessory_slots(&p);
        assert_eq!(cape.back, 29);
        assert_eq!(cape.c_back, crate::dye::shader_id_for(1037));
        // Reaper Robe (1820, body 93, `Player.cs:36151-36155`) clears shield
        // and handoff.
        p.equipped[1] = 1820;
        let d93 = visible_accessory_slots(&p);
        assert_eq!(d93.shield, 0);
        assert_eq!(d93.hand_off, 0);
    }

    /// c20140/c20142-c20146 — `Player.cs:9728-9743`: 4874 (Hellfire Treads)
    /// folds both `cFlameWaker` and `cShoe`, 4822 (Flame Waker Boots) folds
    /// only `cFlameWaker`, and the other shoes fold `cShoe`;
    /// `PlayerDrawLayers.cs:1763-1767` draws shoes 22/23 with `cFlameWaker`.
    #[test]
    fn c20140_shoe_dye_fold_splits_flame_waker() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        assert_eq!(crate::registry::get(4822).unwrap().shoe_slot, 22);
        assert_eq!(crate::registry::get(4874).unwrap().shoe_slot, 23);
        assert_eq!(crate::registry::get(2423).unwrap().shoe_slot, 15);
        p.equipped[3] = 4822;
        p.dye_slots[3] = 1007; // Red Dye
        let out = visible_accessory_slots(&p);
        let red = crate::dye::shader_id_for(1007);
        assert_eq!(out.c_flame_waker, red);
        assert_eq!(out.c_shoe, 0, "4822 leaves cShoe untouched");
        p.equipped[3] = 4874;
        p.dye_slots[3] = 1038; // Bright Red Dye
        let out = visible_accessory_slots(&p);
        let bright = crate::dye::shader_id_for(1038);
        assert_eq!(out.c_flame_waker, bright);
        assert_eq!(out.c_shoe, bright);
        // A later Frog Leg (shoe 15) folds only cShoe and keeps cFlameWaker.
        p.equipped[4] = 2423;
        p.dye_slots[4] = 1007;
        let out = visible_accessory_slots(&p);
        assert_eq!(out.c_flame_waker, bright);
        assert_eq!(out.c_shoe, red);
    }

    /// a16-131 (c2152) — `PlayerDrawLayers.cs:773-787`: Luna's anchor is
    /// `Position + (width/2, height - bodyFrame.Height/2) + (0, 8/6) - 4·dir`,
    /// and `Position` carries `gfxOffY` (`LegacyPlayerRenderer.cs:457/468`).
    #[test]
    fn a16_c2152_luna_wing_anchor_includes_gfx_off_y() {
        let mut a = base_assets();
        a.wings = vec![None; 52];
        a.wings[51] = tex(360.0, 224.0); // 8 rows of 28
        let mut s = base();
        s.wings = 51;
        s.gfx_off_y = 5.0;
        let out = wing_layers(&s, &a);
        assert_eq!(out.len(), 1);
        // base = origin + gfx + (20, 31) = (110, 226); anchor x = 110 - 4 =
        // 106, anchor y = 226 - 7 + 6 = 225 (the pre-fix arm read raw origin
        // and dropped gfxOffY); crop2 origin = (179, 13).
        assert_eq!(out[0].size, [358.0, 26.0]);
        assert!((out[0].pos[0] - (106.0 - 179.0)).abs() < 1e-4, "{:?}", out[0].pos);
        assert!((out[0].pos[1] - (225.0 - 13.0)).abs() < 1e-4, "{:?}", out[0].pos);
        // gravDir −1 takes the +8 arm.
        s.grav_dir = -1.0;
        let grav = wing_layers(&s, &a);
        assert!((grav[0].pos[1] - (227.0 - 13.0)).abs() < 1e-4, "{:?}", grav[0].pos);
    }

    /// c20165/c20166 — `PlayerDrawLayers.cs:661/681`: every wing anchor
    /// offset is multiplied by `Directions = (direction, gravDir)`, so its Y
    /// flips under inverted gravity.
    #[test]
    fn c20165_wing_anchors_flip_y_under_inverted_gravity() {
        let mut a = base_assets();
        a.wings = vec![None; 52];
        a.wings[22] = tex(360.0, 224.0);
        let mut s = base();
        s.wings = 22;
        s.wing_animated = true;
        s.gfx_off_y = 0.0;
        let up = wing_layers(&s, &a);
        s.grav_dir = -1.0;
        let down = wing_layers(&s, &a);
        // Style 22's offset (+26·grav) reverses: 52 px apart, same X.
        assert!(
            (up[0].pos[1] - down[0].pos[1] - 52.0).abs() < 1e-4,
            "up {:?} down {:?}",
            up[0].pos,
            down[0].pos
        );
        assert!((up[0].pos[0] - down[0].pos[0]).abs() < 1e-4);
    }

    /// a16-132 (c2153) — `Player.cs:4643-4684`: GetHelmetDrawOffset adds
    /// `GetHelmetOffsetAddonFromFaceHead` (`:4686-4731`) and, when not the
    /// minimap, `GetHelmetOffsetAddonFromMount` (`:4733-4820` for mount 54).
    #[test]
    fn a16_c2153_helmet_draw_offset_includes_face_head_and_mount_addons() {
        // Base head 268: (0, -6) * Directions.
        assert_eq!(helmet_draw_offset_full(268, 0, -1, -1, 1.0, 1.0), [0.0, -6.0]);
        assert_eq!(helmet_draw_offset_full(268, 0, -1, -1, 1.0, -1.0), [0.0, 6.0]);
        // Face-head addon: faceHead 10 with head 16 -> (2, 0) * Directions.
        assert_eq!(helmet_draw_offset_full(16, 0, 10, -1, 1.0, 1.0), [2.0, 0.0]);
        assert_eq!(helmet_draw_offset_full(16, 0, 10, -1, -1.0, 1.0), [-2.0, 0.0]);
        // Mount 54 head 222 -> (0, 2) * Directions, plus the faceHead-10
        // (2, 0) addon and base (0, 4) from hair 15 -> (2, 6).
        assert_eq!(helmet_draw_offset_full(222, 15, 10, 54, 1.0, 1.0), [2.0, 6.0]);
        assert_eq!(helmet_draw_offset_full(222, 15, 10, 54, 1.0, -1.0), [2.0, -6.0]);
        // Mount 54 head 241 -> (-4, -14) * Directions; not on mount 55.
        assert_eq!(helmet_draw_offset_full(241, 0, -1, 54, 1.0, 1.0), [-4.0, -14.0]);
        assert_eq!(helmet_draw_offset_full(241, 0, -1, 55, 1.0, 1.0), [0.0, 0.0]);
        // Head 270 base at direction −1: (-10,0)*dir then X -= 2.
        assert_eq!(helmet_draw_offset(270, 0, -1.0), [8.0, 0.0]);
    }

    /// a16-057/a16-144 (c2180) — `PlayerDrawLayers.cs:2579-2611`,
    /// `:2809`/`:2825`/`:2845`, `PlayerDrawSet.cs:1689-1693`: on mount 54
    /// `DrawPlayer_21_Head_TheFace` takes the mount branch (eyelid + gated
    /// under-hair face only — `FaceHead` never draws), each face layer checks
    /// its OWN slot against `CanDrawOnVelociraptorMount`, and BackHead /
    /// Pulley keep drawing with `colorArmorHead`.
    #[test]
    fn a16_c2180_mount_54_keep_mask_uses_the_own_face_slot() {
        let mut a = base_assets();
        a.eyelid = tex(40.0, 168.0);
        a.pulley = tex(24.0, 48.0);
        for slot in [1usize, 4, 5, 7, 10, 22] {
            a.acc_face[slot] = tex(40.0, 1120.0);
        }
        a.armor_head = (0..293)
            .map(|i| if i == 242 || i == 246 { tex(40.0, 1120.0) } else { None })
            .collect();
        let mount54 = MountDraw {
            id: 54,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
                    drill_outer_ring_rotation: 0.0,
                    drill_diode_rotation: 0.0,
            ability_charge_ratio: 0.0,
        };
        let visible = |l: &LayerSprite| l.color != [0.0, 0.0, 0.0, 0.0];
        // Case A: face 7 (allowed), faceHead 10, faceMask 22 (not allowed),
        // helmet 242 (allowed, with its 246 back head), pulley.
        let mut s = base();
        s.origin = [100.0, 200.0];
        s.mount = Some(mount54);
        s.head_armor = 242;
        s.face = 7;
        s.face_head = 10;
        s.face_mask = 22;
        s.pulley = true;
        let out = assemble_layers(&s, &a);
        assert!(
            !out.iter()
                .any(|l| l.part == PlayerPart::FaceHead && visible(l)),
            "FaceHead never draws on mount 54"
        );
        assert!(
            !out.iter()
                .any(|l| l.part == PlayerPart::FaceMask && visible(l)),
            "faceMask 22 is not in CanDrawOnVelociraptorMount"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::FaceAcc && visible(l)),
            "face 7 is allowed"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::Eyelid && visible(l)),
            "mountDrawsEyelid draws the lid"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::Helmet && visible(l)),
            "helmet 242 is allowed"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::BackHead && visible(l)),
            "01_3_BackHead draws with colorArmorHead"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::Pulley && visible(l)),
            "24_Pulley draws with colorArmorHead"
        );
        // Case B: under-hair Blindfold (5, not allowed) + allowed faceFlower
        // (1): the Blindfold stays hidden; the flower draws.
        let mut sb = base();
        sb.origin = [100.0, 200.0];
        sb.mount = Some(mount54);
        sb.face = 5;
        sb.face_flower = 1;
        let outb = assemble_layers(&sb, &a);
        assert!(
            !outb
                .iter()
                .any(|l| l.part == PlayerPart::FaceAcc && visible(l)),
            "Blindfold 5 is not allowed on mount 54"
        );
        assert!(
            outb.iter()
                .any(|l| l.part == PlayerPart::FaceFlower && visible(l)),
            "faceFlower 1 is allowed"
        );
        assert!(outb
            .iter()
            .any(|l| l.part == PlayerPart::Eyelid && visible(l)));
    }

    /// a16-133/a16-134 (c2154) — `PlayerDrawSet.cs:800-806`: legs 130's
    /// `byte b14 = (byte)(127 * (1 + num5))` with `num5 = 3` (`:518`) is
    /// `508` wrapped to `252` (not `250`); legs 112/130 override
    /// `colorArmorLegs` (`:790-794`, `:800-806`). `GetChickenBonesGlowColor`
    /// (`PlayerDrawLayers.cs:173`) folds `Utils.WrappedLerp(0, 1, t)`
    /// (`Utils.cs:305-313`) into a triangle wave, not a sawtooth.
    #[test]
    fn a16_c2154_legs_glow_130_byte_wrap_and_chicken_bones_triangle() {
        let glow = legs_glow(130, [1.0, 1.0, 1.0], 255).expect("legs 130 glow");
        assert_eq!(glow.0, 187);
        assert_eq!(glow.1, [252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 0.0]);
        // c20213/c20214/c20215 — legs 222 glow pulses as (mouseTextColor/255)^2.
        let g222 = legs_glow(222, [1.0, 1.0, 1.0], 128).expect("legs 222 glow");
        assert_eq!(g222.0, 303);
        let n222 = (128.0f32 / 255.0) * (128.0f32 / 255.0);
        assert!((g222.1[0] - n222).abs() < 1e-6 && (g222.1[3] - n222).abs() < 1e-6);
        // c20204/c20205/c20206 — hair 163 offset is `(0,-2) * Directions`.
        assert_eq!(hair_draw_offset(163, false, 1.0, 1.0), [0.0, -2.0]);
        assert_eq!(hair_draw_offset(163, false, 1.0, -1.0), [0.0, 2.0]);
        assert_eq!(hair_draw_offset(164, false, -1.0, -1.0), [2.0, 0.0]);
        // 112/130 override the leg-armor tint with the grey byte.
        let mut s = base();
        s.light_legs = [0.5, 0.5, 0.5];
        s.leg_armor = 112;
        assert_eq!(
            color_armor_legs(&s),
            [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0]
        );
        s.leg_armor = 130;
        assert_eq!(
            color_armor_legs(&s),
            [252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 1.0]
        );
        s.leg_armor = 1;
        assert_eq!(color_armor_legs(&s), [0.5, 0.5, 0.5, 1.0]);
        let mut a = base_assets();
        a.armor_legs = (0..600)
            .map(|i| if i == 130 { tex(40.0, 1120.0) } else { None })
            .collect();
        s.leg_armor = 130;
        let pants = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::Pants)
            .expect("legs 130 armor");
        assert_eq!(
            pants.color,
            [252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 1.0],
            "the armor legs tint uses the 252-grey override, not the light"
        );
        // WrappedLerp triangle: t = 0 -> 0.8, 0.25 -> 0.9, 0.5 -> 1.0,
        // 0.75 -> 0.9; at 0.25 the sawtooth port would have given 0.85.
        for (misc, want) in [(0u32, 0.8f32), (25, 0.9), (50, 1.0), (75, 0.9)] {
            s.misc_counter = misc;
            let c = chicken_bones_glow(&s);
            assert!((c[0] - want).abs() < 1e-6, "misc {misc}: {c:?}");
            assert_eq!(c[1], c[0]);
            assert_eq!(c[2], c[0]);
            assert_eq!(c[3], 0.0);
        }
    }

    /// a16-225 (c2170) — `PlayerDrawLayers.cs:1825-1838`: `DrawLongCoat`'s
    /// ChickenBonesRobe (extension 238) glow multiplies
    /// `GetChickenBonesGlowColor(scaleByShadow: true)` (`GetImmuneAlphaPure`,
    /// `Player.cs:54903-54915`: one `(1 - shadow)`) by
    /// `num = stealth² · (1 - shadow)` (`:1833-1834`). Every step is XNA's
    /// byte-truncating `Color.Multiply`: 255 → 191 → 35, so the assembled RGB
    /// is 35/255. `apply_shadow` still supplies the `GetImmuneAlphaPure`
    /// `(1 - shadow)` factor, so `body_layers` returns the colour pre-divided
    /// by it and the assembled layer lands on the C# byte colour.
    #[test]
    fn a16_c2170_chicken_bones_robe_glow_scales_by_shadow_twice() {
        let mut a = base_assets();
        a.armor_legs = (0..600)
            .map(|i| if i == 238 || i == 251 { tex(40.0, 1120.0) } else { None })
            .collect();
        a.player_glow = vec![(363, tex(40.0, 1120.0))];
        let mut s = base();
        s.misc_counter = 50; // the WrappedLerp triangle peaks at 1.0
        // A07-0054: derived `drawinfo.stealth` = raw 0.5 (vortex, shadow 0.25
        // does not clamp because 0.5 < 1 - 0.25).
        s.set_vortex = true;
        s.stealth = 0.5;
        s.shadow = 0.25;
        let keep = 1.0 - 0.25;
        // C# byte chain: 255 * 1.0 = 255, * 0.75 = 191, * (0.25 * 0.75) = 35.
        let want_byte: f32 = 35.0 / 255.0;
        let want: f32 = want_byte / keep; // pre-`apply_shadow` value
        // Sitting leg armour 238 (`DrawSittingLegs` `case 238` -> `DrawLongCoat`,
        // `:1654-1662`/`:1747-1750`): the glow strips are the alpha-0 Pants.
        s.leg_armor = 238;
        s.sitting = true;
        let out = body_layers(&s, &a);
        let glow: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::Pants && l.color[3] == 0.0)
            .collect();
        assert!(!glow.is_empty(), "legs 238 adds the GlowMask[363] copy");
        assert!(
            (glow[0].color[0] - want).abs() < 1e-6,
            "DrawLongCoat bakes the C# byte colour pre-apply_shadow: {:?}",
            glow[0].color
        );
        // Through `assemble_layers` the whole-set `apply_shadow` adds the
        // GetImmuneAlphaPure (1 - shadow), landing on the C# 35/255.
        let out = assemble_layers(&s, &a);
        let glow: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::Pants && l.color[3] == 0.0)
            .collect();
        assert!(!glow.is_empty());
        assert!(
            (glow[0].color[0] - want_byte).abs() < 1e-6,
            "assembled byte colour 35/255: {:?}",
            glow[0].color
        );
        // Standing long coat: body 251 -> extension 238 (`matching_body_extension`).
        s.sitting = false;
        s.leg_armor = -1;
        s.body_armor = 251;
        let out = body_layers(&s, &a);
        let standing = out
            .iter()
            .find(|l| l.part == PlayerPart::ArmorLongCoat && l.color[3] == 0.0)
            .expect("the long-coat 363 glow");
        assert!(
            (standing.color[0] - want).abs() < 1e-6,
            "{:?}",
            standing.color
        );
        // Seated long coat (`DrawPlayer_16_ArmorLongCoat` sitting branch ->
        // DrawSittingLegs -> DrawLongCoat).
        s.sitting = true;
        let out = body_layers(&s, &a);
        let seated = out
            .iter()
            .find(|l| l.part == PlayerPart::ArmorLongCoat && l.color[3] == 0.0)
            .expect("the seated long-coat 363 glow");
        assert!((seated.color[0] - want).abs() < 1e-6, "{:?}", seated.color);
    }

    /// A07-0054 — `PlayerDrawSet.cs:1562-1688`: the layer builders read the
    /// derived `drawinfo.stealth` (`draw_stealth`), while raw `Player.stealth`
    /// stays the held-item `ApplyStealthToColor` / `GetItemLight` scalar.
    #[test]
    fn a07_0054_draw_stealth_derives_from_hold_and_shadow() {
        let mut s = base();
        s.stealth = 0.5;
        s.shadow = 0.0;
        // No stealth source -> drawinfo.stealth stays 1.
        assert_eq!(draw_stealth(&s), 1.0);
        // Held Psycho Knife (3106): floor 0.03, (1 + 10n) / 11; the shadow
        // clamp only feeds the colour fields, NOT `stealth` (num26 precedes it).
        s.item_type = 3106;
        let want = (1.0 + 10.0 * 0.5) / 11.0;
        assert!((draw_stealth(&s) - want).abs() < 1e-6);
        s.shadow = 0.9;
        assert!((draw_stealth(&s) - want).abs() < 1e-6);
        s.stealth = 0.0;
        let floor = (1.0 + 10.0 * 0.03) / 11.0;
        assert!((draw_stealth(&s) - floor).abs() < 1e-6);
        // Shroomite: the same formula, also no shadow clamp on `stealth`.
        s.item_type = 0;
        s.shroomite_stealth = true;
        s.shadow = 0.0;
        s.stealth = 0.25;
        let sh = (1.0 + 10.0 * 0.25) / 11.0;
        assert!((draw_stealth(&s) - sh).abs() < 1e-6);
        s.shadow = 0.9;
        assert!((draw_stealth(&s) - sh).abs() < 1e-6);
        // Vortex: floor 0.03, then `!(n < 1 - shadow) && shadow > 0 -> n = shadow * 0.5`.
        s.shroomite_stealth = false;
        s.set_vortex = true;
        s.shadow = 0.0;
        s.stealth = 0.5;
        assert!((draw_stealth(&s) - 0.5).abs() < 1e-6);
        s.stealth = 0.0;
        assert!((draw_stealth(&s) - 0.03).abs() < 1e-6);
        s.stealth = 0.5;
        s.shadow = 0.6; // 0.5 >= 1 - 0.6 -> shadow * 0.5 = 0.3
        assert!((draw_stealth(&s) - 0.3).abs() < 1e-6);
        // Layer colour uses the derived value: wing 27 glow scales by it.
        s.shadow = 0.0;
        s.set_vortex = false;
        s.item_type = 3106;
        s.stealth = 0.5;
        s.wings = 27;
        let glow = wing_glow_color(&s);
        assert!((glow[3] - 127.0 / 255.0 * want).abs() < 1e-6, "{glow:?}");
        // The held-item scalar keeps the RAW Player.stealth.
        let lit = held_item_stealth_color(&s, [1.0, 1.0, 1.0, 1.0], true, false, true);
        assert_eq!(lit, [1.0, 1.0, 1.0, 1.0], "3106 alone does not scale the item");
        s.shroomite_stealth = true;
        let lit = held_item_stealth_color(&s, [1.0, 1.0, 1.0, 1.0], true, false, true);
        assert!((lit[0] - 0.5).abs() <= 1.0 / 255.0, "raw 0.5 R = {lit:?}");
        assert!((lit[2] - want).abs() <= 1.0 / 255.0, "raw 0.5 B = (1 + 5) / 11: {lit:?}");
    }

    /// a16-135 (c2158) — `PlayerDrawLayers.cs:1346/2005/3719`: the composite
    /// body armor pieces are gated `!invis || IsArmorDrawnWhenInvisible(body)`
    /// (`:4417-4424`: false only for torsoID 21/22).
    #[test]
    fn a16_c2158_composite_armor_hides_with_invis_for_bodies_21_22() {
        let mut a = base_assets();
        a.armor_body = (0..crate::id_tables::ARMOR_BODY_COUNT as usize)
            .map(|i| {
                if i == 1 || i == 21 || i == 22 {
                    tex(40.0, 1120.0)
                } else {
                    None
                }
            })
            .collect();
        let parts = |v: &[LayerSprite]| -> Vec<PlayerPart> {
            v.iter().map(|l| l.part).collect()
        };
        for body in [21i16, 22] {
            let mut s = base();
            s.body_armor = body;
            s.invis = true;
            let bp = parts(&body_layers(&s, &a));
            for p in [
                PlayerPart::ArmorTorso,
                PlayerPart::BackShoulderArmor,
                PlayerPart::BackArmArmor,
            ] {
                assert!(!bp.contains(&p), "body {body} invis drops {p:?}");
            }
            let ap = parts(&front_arm_layers(&s, &a));
            for p in [PlayerPart::FrontArmArmor, PlayerPart::FrontShoulderArmor] {
                assert!(!ap.contains(&p), "body {body} invis drops {p:?}");
            }
        }
        // Every other body keeps its composite armor while invisible.
        let mut s = base();
        s.body_armor = 1;
        s.invis = true;
        let bp = parts(&body_layers(&s, &a));
        for p in [
            PlayerPart::ArmorTorso,
            PlayerPart::BackShoulderArmor,
            PlayerPart::BackArmArmor,
        ] {
            assert!(bp.contains(&p), "body 1 invis keeps {p:?}");
        }
        let ap = parts(&front_arm_layers(&s, &a));
        assert!(ap.contains(&PlayerPart::FrontArmArmor));
        assert!(ap.contains(&PlayerPart::FrontShoulderArmor));
    }

    /// a16-136 (c2159) — `Player.cs:4877-4894`: `GetFaceHeadOffsetFromHelmet`
    /// shifts faceHead 10..13/15..18 by `(0, -2)` under head 20/221 and by
    /// `(2, 0)` under head 196, both times `Directions = (direction, gravDir)`.
    #[test]
    fn a16_c2159_face_head_offset_from_helmet() {
        for fh in [10i16, 11, 12, 13, 15, 16, 17, 18] {
            assert_eq!(face_head_offset_from_helmet(fh, 20, 1.0, 1.0), [0.0, -2.0]);
            assert_eq!(face_head_offset_from_helmet(fh, 221, 1.0, 1.0), [0.0, -2.0]);
            assert_eq!(face_head_offset_from_helmet(fh, 221, 1.0, -1.0), [0.0, 2.0]);
            assert_eq!(face_head_offset_from_helmet(fh, 196, 1.0, 1.0), [2.0, 0.0]);
            assert_eq!(face_head_offset_from_helmet(fh, 196, -1.0, 1.0), [-2.0, 0.0]);
            assert_eq!(face_head_offset_from_helmet(fh, 3, 1.0, 1.0), [0.0, 0.0]);
        }
        // Face 14 is not in the C# list; any other faceHead id is unaffected.
        assert_eq!(face_head_offset_from_helmet(14, 20, 1.0, 1.0), [0.0, 0.0]);
        assert_eq!(face_head_offset_from_helmet(1, 20, 1.0, 1.0), [0.0, 0.0]);
        // The FaceHead layer carries the offset (head 20: dy -2; head 196 is
        // a UseAltFaceHeadDraw helmet, so faceHead 12 remaps to 17 and dx +2).
        let mut a = base_assets();
        a.acc_face[12] = tex(40.0, 1120.0);
        a.acc_face[17] = tex(40.0, 1120.0);
        let mut s = base();
        s.face_head = 12;
        let plain = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::FaceHead)
            .expect("faceHead 12");
        s.head_armor = 20;
        let under20 = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::FaceHead)
            .expect("faceHead under head 20");
        assert_eq!(under20.pos, [plain.pos[0], plain.pos[1] - 2.0]);
        s.head_armor = 196;
        let under196 = body_layers(&s, &a)
            .into_iter()
            .find(|l| l.part == PlayerPart::FaceHead)
            .expect("faceHead 12 -> 17 under head 196");
        assert_eq!(under196.pos, [plain.pos[0] + 2.0, plain.pos[1]]);
    }

    /// a16-137 (c2160) — `PlayerDrawLayers.cs:2126-2139`: the head-layer face
    /// mask is cleared only for a worn head (`0 < head < Count`) whose
    /// `DrawFaceMaskUnderHeadLayer` is false; with no helmet (`head <= 0`)
    /// `flag5` stays true, so the mask draws in the head layer as well as in
    /// `22_FaceAcc` (`:2820-2839`).
    #[test]
    fn a16_c2160_head_layer_face_mask_without_helmet() {
        let mut a = base_assets();
        a.acc_face[1] = tex(40.0, 1120.0);
        a.armor_head = (0..crate::id_tables::ARMOR_HEAD_COUNT as usize)
            .map(|i| {
                if i == 5 || i == 26 {
                    tex(40.0, 1120.0)
                } else {
                    None
                }
            })
            .collect();
        let mut s = base();
        s.face_mask = 1;
        // No helmet (head -1): head layer + 22_FaceAcc.
        let masks = body_layers(&s, &a)
            .iter()
            .filter(|l| l.part == PlayerPart::FaceMask)
            .count();
        assert_eq!(masks, 2, "no helmet keeps the mask in both face layers");
        // Head 5 is not DrawFaceMaskUnderHeadLayer: only 22_FaceAcc.
        s.head_armor = 5;
        let normal = body_layers(&s, &a);
        let mask_i = normal
            .iter()
            .position(|l| l.part == PlayerPart::FaceMask)
            .expect("mask");
        let helmet_i = normal
            .iter()
            .position(|l| l.part == PlayerPart::Helmet)
            .expect("helmet 5");
        assert_eq!(
            normal.iter().filter(|l| l.part == PlayerPart::FaceMask).count(),
            1
        );
        assert!(mask_i > helmet_i, "22_FaceAcc draws the mask after the helmet");
        // Head 26 is DrawFaceMaskUnderHeadLayer: the head layer draws it
        // (before the hair/helmet) and 22_FaceAcc skips it (`:2821`).
        s.head_armor = 26;
        let under = body_layers(&s, &a);
        let mask_i = under
            .iter()
            .position(|l| l.part == PlayerPart::FaceMask)
            .expect("mask");
        let helmet_i = under
            .iter()
            .position(|l| l.part == PlayerPart::Helmet)
            .expect("helmet 26");
        assert_eq!(
            under.iter().filter(|l| l.part == PlayerPart::FaceMask).count(),
            1
        );
        assert!(mask_i < helmet_i, "under-head mask draws before the helmet");
    }

    /// A07-0079 — `Player.cs:36112-36150` + `SetMatch` `:37516-37759`: the
    /// three passes (body→legs, legs→legs, head) run before the
    /// werewolf/merman look overwrites the trio.
    #[test]
    fn a07_0079_set_match_rewrites_the_world_armor_slots() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        // Male: body 191 (The Bride Dress) → legs 131; body 165 → 118; body 81
        // rewrites only an empty leg slot.
        assert_eq!(set_match_armor_slots(&p, [-1, 191, -1]), [-1, 191, 131]);
        assert_eq!(transformed_armor_slots(&p, [-1, 191, -1]), [-1, 191, 131]);
        assert_eq!(transformed_armor_slots(&p, [-1, 165, -1]), [-1, 165, 118]);
        assert_eq!(transformed_armor_slots(&p, [-1, 81, -1]), [-1, 81, 169]);
        assert_eq!(transformed_armor_slots(&p, [-1, 81, 0]), [-1, 81, 169]);
        assert_eq!(transformed_armor_slots(&p, [-1, 81, 5]), [-1, 81, 5]);
        // Female: head 201 → 202, body 165 → legs 99, legs 197 → 198.
        p.skin_variant = 9;
        assert!(!p.male());
        assert_eq!(transformed_armor_slots(&p, [201, 165, -1]), [202, 165, 99]);
        assert_eq!(transformed_armor_slots(&p, [201, -1, 197]), [202, -1, 198]);
        // Male keeps head 201 and the body-165 male legs 118.
        p.skin_variant = 0;
        assert_eq!(transformed_armor_slots(&p, [201, 165, 197]), [201, 165, 118]);
        // The werewolf look wins over the SetMatch trio (`:36233-36247`).
        p.were_wolf = true;
        assert_eq!(transformed_armor_slots(&p, [-1, 191, -1]), [38, 21, 20]);
    }

    /// A07-0080 — `Player.cs:36224-36231`: legs 67 and 140 clear the shoe
    /// slot (after the SetMatch legs rewrites, before the werewolf look).
    #[test]
    fn a07_0080_legs_67_and_140_clear_the_shoe_slot() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        assert_eq!(crate::registry::get(1748).unwrap().leg_slot, 67);
        assert_eq!(crate::registry::get(3770).unwrap().leg_slot, 140);
        assert_eq!(crate::registry::get(2423).unwrap().shoe_slot, 15);
        p.equipped[2] = 1748; // Creeper Pants (legs 67)
        p.equipped[3] = 2423; // Frog Leg (shoe 15)
        assert_eq!(visible_accessory_slots(&p).shoe, 0, "legs 67 clears shoe");
        p.equipped[2] = 3770; // Djinn's Curse (legs 140, Moon Lord legs)
        assert_eq!(visible_accessory_slots(&p).shoe, 0, "legs 140 clears shoe");
        p.equipped[2] = 76; // copper leggings (legs 1)
        assert_eq!(visible_accessory_slots(&p).shoe, 15, "other legs keep shoe");
        // The clear runs before the werewolf look: legs 140 still clears.
        p.equipped[2] = 3770;
        p.were_wolf = true;
        assert_eq!(visible_accessory_slots(&p).shoe, 0);
    }

    /// A07-0081 — `PlayerDrawLayers.cs:763,839`: wings 34 and 48 anchor on
    /// `Position + Size/2` (the live height), not on the `height - 21`
    /// `wing_vector`, so a `heightBoost` mount does not drop them by boost/2.
    #[test]
    fn a07_0081_wings_34_and_48_anchor_on_position_plus_size_half() {
        let mut a = base_assets();
        a.wings = vec![None; 52];
        a.wings[34] = tex(360.0, 168.0); // 6 rows of 28
        a.wings[48] = tex(360.0, 224.0); // 8 rows of 28
        let mut s = base();
        s.position = [100.0, 200.0];
        s.player_size = [20.0, 62.0]; // heightBoost +20
        s.origin = [90.0, 210.0]; // Position.Y + height - 52
        s.gfx_off_y = 0.0;
        s.wing_animated = true;
        let cx = 100.0 + 10.0;
        let cy = 200.0 + 31.0;
        s.wings = 34;
        let out = wing_layers(&s, &a);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].size, [358.0, 26.0]);
        assert!(
            (out[0].pos[0] - (cx - 4.0 - 358.0 / 2.0)).abs() < 1e-4,
            "{:?}",
            out[0].pos
        );
        assert!(
            (out[0].pos[1] - (cy - 26.0 / 2.0)).abs() < 1e-4,
            "{:?}",
            out[0].pos
        );
        s.wings = 48;
        let out = wing_layers(&s, &a);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].size, [358.0, 26.0]);
        assert!(
            (out[0].pos[0] - (cx + 4.0 - 4.0 - 358.0 / 2.0)).abs() < 1e-4,
            "{:?}",
            out[0].pos
        );
        assert!(
            (out[0].pos[1] - (cy - 26.0 / 2.0)).abs() < 1e-4,
            "{:?}",
            out[0].pos
        );
    }

    /// A07-0082 — `PlayerDrawSet.cs:554-560, 614-619, 673-678`: heads 268,
    /// 282 and body 237 pulse with `Main.mouseTextColor` (`n = (m/255)^2`);
    /// 268 and 237 use `new Color(255,255,255)` so alpha pulses too.
    #[test]
    fn a07_0082_mouse_text_pulse_drives_heads_268_282_and_body_237() {
        let n = (128.0f32 / 255.0).powi(2);
        let mut s = base();
        s.mouse_text_color = 128;
        s.head_armor = 268;
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 302);
        for v in c {
            assert!((v - n).abs() < 1e-5, "268 {c:?}");
        }
        s.head_armor = 282;
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 357);
        assert!((c[0] - n).abs() < 1e-5 && c[3].abs() < 1e-6, "282 {c:?}");
        let body = composite_glow_color(&s, 237, true).unwrap();
        for v in body {
            assert!((v - n).abs() < 1e-5, "237 {body:?}");
        }
        // At mouseTextColor 255 the pulse is the old constant white.
        s.mouse_text_color = 255;
        s.head_armor = 268;
        assert_eq!(head_glow_info(&s).1, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(composite_glow_color(&s, 237, true).unwrap(), [1.0, 1.0, 1.0, 1.0]);
        // The special 282 head-layer glow (`PlayerDrawLayers.cs:2200`) also
        // reads the pulsed `headGlowColor`.
        let mut a = base_assets();
        a.armor_head = vec![None; 300];
        a.armor_head[282] = tex(40.0, 1008.0);
        a.player_glow = vec![(357, tex(40.0, 56.0))];
        s.head_armor = 282;
        s.mouse_text_color = 128;
        let layers = body_layers(&s, &a);
        let glow = layers
            .iter()
            .find(|l| l.part == PlayerPart::HelmetGlow)
            .expect("357 glow");
        assert!((glow.color[0] - n).abs() < 1e-5, "{:?}", glow.color);
        assert_eq!(glow.color[3], 0.0);
    }

    /// A07-0083 — `PlayerDrawSet.cs:571-575, 621-640`: heads 271/284/292
    /// carry GlowMask 309/365/378; 271 draws the 6x4 TV-screen frame
    /// (`PlayerDrawLayers.cs:2359-2388`) and 365 is in `PLAYER_GLOW_IDS`.
    #[test]
    fn a07_0083_head_glow_271_284_292_and_tv_screen_frame() {
        assert!(PLAYER_GLOW_IDS.contains(&365));
        assert!(PLAYER_GLOW_IDS.contains(&309) && PLAYER_GLOW_IDS.contains(&378));
        let mut s = base();
        s.head_armor = 271;
        assert_eq!(head_glow_info(&s), (309, [1.0, 1.0, 1.0, 1.0]));
        s.head_armor = 284;
        s.misc_counter = 50; // triangle peak → 1.0
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 365);
        assert!((c[0] - 1.0).abs() < 1e-6 && c[3] == 0.0, "{c:?}");
        s.misc_counter = 0;
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 365);
        assert!((c[0] - 0.8).abs() < 1e-6, "{c:?}");
        s.head_armor = 292;
        s.misc_counter = 50;
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 378);
        assert!(
            (c[0] - 1.0).abs() < 1e-6 && (c[3] - 100.0 / 255.0).abs() < 1e-6,
            "{c:?}"
        );
        // TV screen: head 271, 6x4 GlowMask[309], Frame(6,4,screen,frameY,-2).
        let mut a = base_assets();
        a.armor_head = vec![None; 300];
        a.armor_head[271] = tex(40.0, 1120.0);
        let glow_tex = tex(240.0, 208.0).unwrap(); // 6 cols x 4 rows of 40x52
        a.player_glow = vec![(309, Some(glow_tex))];
        s.head_armor = 271;
        s.body_frame = 0;
        s.misc_counter = 7; // frameY = 7 % 20 / 5 = 1
        s.tv_screen = 0;
        assert!(
            body_layers(&s, &a)
                .iter()
                .all(|l| l.part != PlayerPart::HelmetGlow),
            "screen 0 draws no TV"
        );
        s.tv_screen = 1;
        let layers = body_layers(&s, &a);
        let glow = layers
            .iter()
            .find(|l| l.part == PlayerPart::HelmetGlow)
            .expect("TV glow");
        let helmet = layers
            .iter()
            .find(|l| l.part == PlayerPart::Helmet)
            .expect("helmet");
        assert_eq!(glow.size, [38.0, 52.0]);
        assert_eq!(
            glow.uv,
            flip_uv(sheet_px_uv(&glow_tex, 40.0, 52.0, 38.0, 52.0), false)
        );
        assert!(
            (glow.pos[0] - helmet.pos[0]).abs() < 1e-4
                && (glow.pos[1] - helmet.pos[1]).abs() < 1e-4,
            "body_frame 0 → headgear (0,2) − 2 = (0,0): {:?} vs {:?}",
            glow.pos,
            helmet.pos
        );
        // screen 5: frameY from the eye helper (2 when EyeFrameToShow > 0).
        s.tv_screen = 5;
        s.eye_frame = 2;
        let layers = body_layers(&s, &a);
        let glow = layers
            .iter()
            .find(|l| l.part == PlayerPart::HelmetGlow)
            .expect("TV glow 5");
        assert_eq!(
            glow.uv,
            flip_uv(sheet_px_uv(&glow_tex, 200.0, 104.0, 38.0, 52.0), false)
        );
        // Row 7 has headgear Y=0 → v5y = −2.
        s.tv_screen = 3;
        s.body_frame = 7;
        let layers = body_layers(&s, &a);
        let glow = layers
            .iter()
            .find(|l| l.part == PlayerPart::HelmetGlow)
            .expect("TV glow row 7");
        let helmet = layers
            .iter()
            .find(|l| l.part == PlayerPart::Helmet)
            .expect("helmet row 7");
        assert!(
            (glow.pos[1] - (helmet.pos[1] - 2.0)).abs() < 1e-4,
            "v5y = (0 − 2): {:?} vs {:?}",
            glow.pos,
            helmet.pos
        );
    }

    /// A07-0089 / `PlayerDrawSet.cs:1605-1624`: shroomite stealth scales
    /// `colorArmorHead`/`Body`/`Legs` in byte space: R/G/A *= num27
    /// (floor 0.03, shadow-clamped) and B *= num28 = (1 + 10 * raw) / 11.
    #[test]
    fn a07_0089_shroomite_stealth_recolors_armor() {
        let bytes = |c: [f32; 4]| -> [u8; 4] {
            [
                (c[0] * 255.0).round() as u8,
                (c[1] * 255.0).round() as u8,
                (c[2] * 255.0).round() as u8,
                (c[3] * 255.0).round() as u8,
            ]
        };
        let mut s = base();
        s.shroomite_stealth = true;
        s.stealth = 0.5;
        s.shadow = 0.0;
        s.light_head = [0.8, 0.8, 0.8];
        s.light = [1.0, 1.0, 1.0];
        s.light_legs = [0.4, 0.4, 0.4];
        // num27 = 0.5, num28 = 6/11 (armor alpha starts at 255):
        // head 204 * 0.5 = 102, 204 * 6/11 = 111.27 -> 111, A 255 * 0.5 = 127;
        // body 255 * 0.5 = 127, 255 * 6/11 = 139.09 -> 139;
        // legs 102 * 0.5 = 51, 102 * 6/11 = 55.63 -> 55.
        assert_eq!(bytes(color_armor_head(&s)), [102, 102, 111, 127]);
        assert_eq!(bytes(color_armor_body(&s)), [127, 127, 139, 127]);
        assert_eq!(bytes(color_armor_legs(&s)), [51, 51, 55, 127]);
        // Floor 0.03: num27 = 0.03, num28 = 1.3/11 = 0.11818...
        // 255 * 0.03 = 7.65 -> 7; 255 * 0.11818 = 30.13 -> 30.
        s.stealth = 0.0;
        s.light_head = [1.0, 1.0, 1.0];
        assert_eq!(bytes(color_armor_head(&s)), [7, 7, 30, 7]);
        // Shadow clamp: stealth 0.5 with shadow 0.6 -> num27 = shadow*0.5 =
        // 0.3, but num28 stays 6/11 (computed before the clamp).
        s.stealth = 0.5;
        s.shadow = 0.6;
        s.light_head = [0.8, 0.8, 0.8];
        // Head alpha: 255 * 0.3 = 76.5 -> 76.
        assert_eq!(bytes(color_armor_head(&s)), [61, 61, 111, 76]);
        // Shroomite is else-if ahead of vortex: no double transform.
        s.shadow = 0.0;
        s.set_vortex = true;
        assert_eq!(bytes(color_armor_body(&s)), [127, 127, 139, 127]);
        // Inactive: plain light tint.
        s.set_vortex = false;
        s.shroomite_stealth = false;
        assert_eq!(bytes(color_armor_head(&s)), [204, 204, 204, 255]);
    }

    /// A07-0090 / `PlayerDrawSet.cs:1647-1666`: vortex stealth multiplies the
    /// armor colours by `secondColor = Lerp(One, (0, 0.12, 0.16, 0), 1 - n)`
    /// (n = floor 0.03, shadow-clamped) with byte-space `MultiplyRGBA`.
    #[test]
    fn a07_0090_vortex_stealth_multiplies_armor_colors() {
        let bytes = |c: [f32; 4]| -> [u8; 4] {
            [
                (c[0] * 255.0).round() as u8,
                (c[1] * 255.0).round() as u8,
                (c[2] * 255.0).round() as u8,
                (c[3] * 255.0).round() as u8,
            ]
        };
        let mut s = base();
        s.set_vortex = true;
        s.stealth = 0.5;
        s.shadow = 0.0;
        s.light = [1.0, 1.0, 1.0];
        s.light_head = [0.8, 0.8, 0.8];
        s.light_legs = [0.4, 0.4, 0.4];
        // n = 0.5 -> t = 0.5: secondColor = (127, 142, 147, 127) bytes.
        assert_eq!(bytes(color_armor_body(&s)), [127, 142, 147, 127]);
        // 204 * 127 / 255 = 101; * 142 / 255 = 113; * 147 / 255 = 117;
        // A 255 * 127 / 255 = 127.
        assert_eq!(bytes(color_armor_head(&s)), [101, 113, 117, 127]);
        // 102 * 127 / 255 = 50; * 142 / 255 = 56; * 147 / 255 = 58.
        assert_eq!(bytes(color_armor_legs(&s)), [50, 56, 58, 127]);
        // Shadow clamp: shadow 0.6 with stealth 0.5 -> n = 0.3, t = 0.7:
        // secondColor = (76, 97, 105, 76) bytes.
        s.shadow = 0.6;
        assert_eq!(bytes(color_armor_body(&s)), [76, 97, 105, 76]);
        // Floor 0.03: n = 0.03, t = 0.97 -> (7, 37, 47, 7).
        s.shadow = 0.0;
        s.stealth = 0.0;
        assert_eq!(bytes(color_armor_body(&s)), [7, 37, 47, 7]);
        // Inactive: plain light tint.
        s.set_vortex = false;
        assert_eq!(bytes(color_armor_body(&s)), [255, 255, 255, 255]);
    }

    /// A07-0091 / `PlayerDrawLayers.cs:107-117`, `:3800-3810`: head 269's
    /// `Extra[214]` + `GlowMask[308]` draw in both FrontShoulder contexts
    /// (bare torso and composite armor), tinted colorArmorHead/headGlowColor.
    #[test]
    fn a07_0091_head_269_frontshoulder_extra214_and_glow308() {
        assert!(PLAYER_GLOW_IDS.contains(&308));
        let mut a = base_assets();
        a.extra_214 = tex(40.0, 56.0);
        let glow_tex = tex(40.0, 56.0).unwrap();
        a.player_glow = vec![(308, Some(glow_tex))];
        a.armor_body = vec![None; 2];
        a.armor_body[1] = tex(40.0, 56.0);
        let mut s = base();
        s.head_armor = 269;
        s.body_armor = 0;
        s.light_head = [0.8, 0.8, 0.8];
        // Bare torso: no-armor shoulder pass (body_armor == 0, !invis).
        let layers = front_arm_layers(&s, &a);
        let pair: Vec<&LayerSprite> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::HelmetGlow)
            .collect();
        assert_eq!(pair.len(), 2, "Extra[214] + GlowMask[308]");
        assert_eq!(pair[0].size, [40.0, 56.0]);
        assert_eq!(pair[1].size, [40.0, 56.0]);
        for k in 0..3 {
            assert!(
                (pair[0].color[k] - 204.0 / 255.0).abs() < 1e-6,
                "Extra[214] colorArmorHead: {:?}",
                pair[0].color
            );
            assert!(
                (pair[1].color[k] - 200.0 / 255.0).abs() < 1e-6,
                "GlowMask[308] headGlowColor: {:?}",
                pair[1].color
            );
        }
        assert_eq!(pair[0].color[3], 1.0);
        assert_eq!(pair[1].color[3], 1.0);
        let want_pos = part_pos(&s, seat_drop(&s), HEAD_PIVOT, s.head_rotation);
        assert_eq!(pair[0].pos, want_pos);
        assert_eq!(pair[1].pos, want_pos);
        assert_eq!(
            pair[0].uv,
            flip_uv(player_frame_uv(&a.extra_214.unwrap(), 0), false)
        );
        assert_eq!(pair[1].uv, flip_uv(player_frame_uv(&glow_tex, 0), false));
        // Composite armor FrontShoulder: body_armor 1 emits the pair right
        // after the FrontShoulderArmor piece.
        s.body_armor = 1;
        let layers = front_arm_layers(&s, &a);
        let sh_idx = layers
            .iter()
            .position(|l| l.part == PlayerPart::FrontShoulderArmor)
            .expect("composite shoulder");
        assert_eq!(layers[sh_idx + 1].part, PlayerPart::HelmetGlow);
        assert_eq!(layers[sh_idx + 2].part, PlayerPart::HelmetGlow);
        // Reversed gravity flips both UVs vertically (playerEffect).
        s.grav_dir = -1.0;
        let layers = front_arm_layers(&s, &a);
        let pair_g: Vec<&LayerSprite> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::HelmetGlow)
            .collect();
        assert_eq!(pair_g.len(), 2);
        assert_eq!(pair_g[0].uv, flip_uv_v(pair[0].uv, true));
        assert_eq!(pair_g[1].uv, flip_uv_v(pair[1].uv, true));
        s.grav_dir = 1.0;
        // Invisible bare torso skips the no-armor pair; other heads never emit.
        s.body_armor = 0;
        s.invis = true;
        assert!(front_arm_layers(&s, &a)
            .iter()
            .all(|l| l.part != PlayerPart::HelmetGlow));
        s.invis = false;
        s.head_armor = 1;
        s.body_armor = 1;
        assert!(front_arm_layers(&s, &a)
            .iter()
            .all(|l| l.part != PlayerPart::HelmetGlow));
    }

    /// A07-0092 / `PlayerDrawLayers.cs:3234-3238,3255-3266,3517`: `Color.Lerp`
    /// starts from `Color.Transparent == (0, 0, 0, 0)`, not (255, 255, 255, 0).
    #[test]
    fn a07_0092_transparent_lerp_for_item_46_and_5462_glow() {
        let bytes = |c: [f32; 4]| -> [i32; 4] {
            [
                (c[0] * 255.0).round() as i32,
                (c[1] * 255.0).round() as i32,
                (c[2] * 255.0).round() as i32,
                (c[3] * 255.0).round() as i32,
            ]
        };
        // Item 46: amount = Remap(len/1.731, 0.3, 0.5, 1, 0); for
        // itemColor = (0.4, 0.4, 0.4) amount ~= 0.49878.
        let mut s = base();
        s.item_type = 46;
        let (_, c46) = item_draw_offset_color(&s, 1.0, [0.4, 0.4, 0.4, 1.0]);
        let b = bytes(c46);
        // 0 -> 178..88: R/G/B = floor(178*0.49878) = 88, A = floor(88*0.49878) = 43.
        for k in 0..3 {
            assert!((b[k] - 88).abs() <= 1, "item 46 RGB: {b:?}");
        }
        assert!((b[3] - 43).abs() <= 1, "item 46 A: {b:?}");
        // Extremes: amount 1 (dark) -> target; amount 0 (bright) -> transparent.
        let (_, t1) = item_draw_offset_color(&s, 1.0, [0.1, 0.1, 0.1, 1.0]);
        assert_eq!(bytes(t1), [178, 178, 178, 88]);
        let (_, t0) = item_draw_offset_color(&s, 1.0, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(bytes(t0), [0, 0, 0, 0]);
        // Item 5462 local glow: Lerp(value2=(255,140,0,5), value1=Transparent,
        // ai1/30).
        s.item_type = 5462;
        let (_, g0) = item_draw_offset_color(
            &s,
            1.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        assert_eq!(bytes(g0), [0, 0, 0, 0], "no projectile -> Transparent");
        s.selected_drawn_projectile = Some(SelectedDrawnProjectile {
            active: true,
            kind: 1040,
            ai1: 0.0,
        });
        let (_, g00) = item_draw_offset_color(&s, 1.0, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(bytes(g00), [0, 0, 0, 0], "amount 0");
        s.selected_drawn_projectile.as_mut().unwrap().ai1 = 15.0;
        let (_, g15) = item_draw_offset_color(&s, 1.0, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(bytes(g15), [127, 70, 0, 2], "amount 0.5");
        s.selected_drawn_projectile.as_mut().unwrap().ai1 = 30.0;
        let (_, g30) = item_draw_offset_color(&s, 1.0, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(bytes(g30), [255, 140, 0, 5], "amount 1");
        // 5462 ring (C# :3517): Lerp((255,180,60,0), Transparent, ai1/30).
        let mut a = base_assets();
        a.player_glow = vec![(355, tex(16.0, 16.0))];
        let mut h = base();
        h.item_type = 5462;
        h.item_uv = Some([0.0, 0.0, 0.5, 0.5]);
        h.item_size = [16.0, 16.0];
        h.swing = 1.0;
        h.use_style = 1;
        h.swing_anim_ticks = 20.0;
        h.swing_max_ticks = 20.0;
        h.misc_counter = 0;
        h.selected_drawn_projectile = Some(SelectedDrawnProjectile {
            active: true,
            kind: 1040,
            ai1: 30.0,
        });
        let layers = held_item_layers_with(&h, &a);
        // Base item, GlowMask[355] pass, 4 ring copies (Extra[174] absent).
        assert_eq!(layers.len(), 6, "{:?}", layers.iter().map(|l| l.part).collect::<Vec<_>>());
        assert_eq!(bytes(layers[1].color), [255, 140, 0, 5]);
        // ring_bytes at amount 1 = (255,180,60,0) (Transparent -> target);
        // num12 = remap(30, 26, 32, 1, 0) = 1/3, then `Color * num12` truncates.
        let t = (30.0f32 - 26.0) / 6.0;
        let num12 = 1.0 + (0.0 - 1.0) * t;
        let want = crate::render::special_tiles::xna_scale_color([255, 180, 60, 0], num12);
        let rb = bytes(layers[2].color);
        assert_eq!(
            rb,
            [want[0] as i32, want[1] as i32, want[2] as i32, want[3] as i32],
            "ring glow color: {rb:?} want {want:?}"
        );
        // Green/blue must drop (the old reversed lerp flattened RGB to 255).
        assert!(want[1] < want[0] && want[2] < want[1], "{want:?}");
    }

    /// A07-0093 / `PlayerDrawLayers.cs:3344,3358,3376` + `PlayerDrawSet.cs:
    /// 1722-1728`: 3476/4049/3779 special held draws carry the default
    /// `itemEffect`, i.e. FlipVertically under reversed gravity.
    #[test]
    fn a07_0093_special_held_item_draws_flip_under_reversed_gravity() {
        // 3779 Spirit Flame: ring GlowMask[218] + item frame.
        let mut a = base_assets();
        a.player_glow = vec![(218, tex(32.0, 32.0))];
        let mut s = base();
        s.swing = 1.0;
        s.swing_anim_ticks = 20.0;
        s.swing_max_ticks = 20.0;
        s.use_style = 5;
        s.item_type = 3779;
        s.item_uv = Some([0.0, 0.0, 0.5, 1.0]);
        s.item_size = [32.0, 32.0];
        s.misc_counter = 0;
        s.grav_dir = -1.0;
        let layers = held_item_layers_with(&s, &a);
        assert_eq!(layers.len(), 5);
        // base uv [0,0,0.5,1] flipped vertically -> [0,1,0.5,0].
        assert_eq!(layers[4].uv, [0.0, 1.0, 0.5, 0.0]);
        // glow sheet [0,0,1,1] flipped vertically -> [0,1,1,0].
        assert_eq!(layers[0].uv, [0.0, 1.0, 1.0, 0.0]);
        // Facing left too: horizontal + vertical flip.
        s.facing = -1.0;
        let left = held_item_layers_with(&s, &a);
        assert_eq!(left[4].uv, [0.5, 1.0, 0.0, 0.0]);
        assert_eq!(left[0].uv, [1.0, 1.0, 0.0, 0.0]);
        // 3476 Nebula Arcanum: Extra[64] strip + GlowMask[195].
        let mut a = base_assets();
        let extra64 = tex(16.0, 90.0).unwrap();
        a.extra_64 = Some(extra64);
        a.player_glow = vec![(195, tex(16.0, 90.0))];
        let mut s = base();
        s.swing = 1.0;
        s.use_style = 1;
        s.item_type = 3476;
        s.item_uv = Some([0.0, 0.0, 0.5, 0.5]);
        s.item_size = [16.0, 16.0];
        s.misc_counter = 0;
        let up = held_item_layers_with(&s, &a);
        assert_eq!(up.len(), 2);
        let plain = flip_uv(sheet_px_uv(&extra64, 0.0, 0.0, 16.0, 10.0), false);
        assert_eq!(up[0].uv, plain);
        assert_eq!(up[1].uv, plain);
        s.grav_dir = -1.0;
        let down = held_item_layers_with(&s, &a);
        assert_eq!(down.len(), 2);
        assert_eq!(down[0].uv, flip_uv_v(plain, true));
        assert_eq!(down[1].uv, flip_uv_v(plain, true));
        // 4049 Lawn Mower: Extra[92].
        let mut a = base_assets();
        let extra92 = tex(16.0, 40.0).unwrap();
        a.extra_92 = Some(extra92);
        let mut m = base();
        m.swing = 1.0;
        m.use_style = 1;
        m.item_type = 4049;
        m.item_uv = Some([0.0, 0.0, 0.5, 0.5]);
        m.item_size = [16.0, 16.0];
        m.misc_counter = 0;
        let plain92 = flip_uv(sheet_px_uv(&extra92, 0.0, 0.0, 16.0, 10.0), false);
        let up = held_item_layers_with(&m, &a);
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].uv, plain92);
        m.grav_dir = -1.0;
        let down = held_item_layers_with(&m, &a);
        assert_eq!(down.len(), 1);
        assert_eq!(down[0].uv, flip_uv_v(plain92, true));
    }

    /// A07-0084 — `PlayerDrawSet.cs:1595-1603`: glow colours, floating tube
    /// and display-doll/body colours fall with `num²` (the squared
    /// floor/shadow-clamped stealth of the active branch).
    #[test]
    fn a07_0084_stealth_squared_scales_glow_tube_and_doll_colors() {
        let mut s = base();
        s.item_type = 3106; // Psycho Knife branch: num25 = stealth
        s.stealth = 0.5;
        s.shadow = 0.0;
        let e = |v: f32| -> f32 {
            let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let o = (b as f32 * 0.25) as i32 as u8;
            o as f32 / 255.0
        };
        // The multiplier is num25², not drawinfo.stealth (num26)².
        assert_eq!(stealth_color_scale(&s), 0.25);
        assert_eq!(e(1.0), 63.0 / 255.0, "255 * 0.25 truncates to 63");
        // headGlowColor (head 169 -> (250,250,250,0)) * 0.25.
        s.head_armor = 169;
        let (id, c) = head_glow_info(&s);
        assert_eq!(id, 15);
        assert_eq!(
            c,
            [e(250.0 / 255.0), e(250.0 / 255.0), e(250.0 / 255.0), 0.0],
            "{c:?}"
        );
        // bodyGlowColor / armGlowColor: body 175 (250,250,250,0) and body 227
        // (230,230,230,60).
        let g = composite_glow_color(&s, 175, true).unwrap();
        assert_eq!(
            g,
            [e(250.0 / 255.0), e(250.0 / 255.0), e(250.0 / 255.0), 0.0],
            "{g:?}"
        );
        let g = composite_glow_color(&s, 227, false).unwrap();
        assert_eq!(
            g,
            [e(230.0 / 255.0), e(230.0 / 255.0), e(230.0 / 255.0), e(60.0 / 255.0)],
            "{g:?}"
        );
        // Shadow clamp: `!(num < 1 - shadow) && shadow > 0 -> num = shadow * 0.5`.
        s.shadow = 0.8; // 0.5 >= 0.2 -> num = 0.4, num² = 0.16
        assert!((stealth_color_scale(&s) - 0.16).abs() < 1e-6);
        assert!(
            (composite_glow_color(&s, 175, true).unwrap()[0] - 40.0 / 255.0).abs()
                <= 1.0 / 255.0,
            "250 * 0.16 = 40 (within one byte): {:?}",
            composite_glow_color(&s, 175, true)
        );
        // Shroomite / Vortex branches also use their own num² (num27/num29).
        let mut v = s;
        v.shadow = 0.0;
        v.item_type = 24;
        v.shroomite_stealth = true;
        assert_eq!(stealth_color_scale(&v), 0.25);
        v.shroomite_stealth = false;
        v.set_vortex = true;
        assert_eq!(stealth_color_scale(&v), 0.25);
        v.shadow = 0.6; // 0.5 >= 0.4 -> num = 0.3 -> 0.09
        assert!((stealth_color_scale(&v) - 0.09).abs() < 1e-6);
        // Floating tube (`floatingTubeColor` = 0.75-height light sample) at
        // both draw sites.
        s.shadow = 0.0;
        s.light_legs = [0.8, 0.6, 0.4];
        s.has_floating_tube = true;
        let mut a = base_assets();
        a.extra_105 = tex(40.0, 112.0);
        let layers = body_layers(&s, &a);
        let tubes: Vec<_> = layers
            .iter()
            .filter(|l| l.part == PlayerPart::FloatingTube)
            .collect();
        assert_eq!(tubes.len(), 2, "12_Skin_Composite + 17_Torso tube");
        for t in &tubes {
            assert_eq!(
                t.color,
                [e(0.8), e(0.6), e(0.4), e(1.0)],
                "tube colour: {:?}",
                t.color
            );
        }
        // Display-doll skin / body colours follow the same multiply
        // (colorDisplayDollSkin *= num²): head layer with white skin.
        s.head_armor = -1;
        s.is_display_doll_or_inanimate = true;
        s.skin_color = [1.0, 1.0, 1.0];
        s.light_head = [1.0, 1.0, 1.0];
        a.head = tex(40.0, 1120.0);
        let layers = body_layers(&s, &a);
        let head = layers
            .iter()
            .find(|l| l.part == PlayerPart::Head)
            .expect("head layer");
        assert_eq!(head.color, [e(1.0), e(1.0), e(1.0), e(1.0)]);
        // No stealth branch: glow colours stay untouched.
        s.item_type = 24;
        s.head_armor = 169;
        assert_eq!(head_glow_info(&s).1[0], 250.0 / 255.0);
        assert_eq!(
            composite_glow_color(&s, 227, false).unwrap()[0],
            230.0 / 255.0
        );
    }

    /// A07-0085 — `PlayerDrawSet.cs:582-593, 689-731`: heads 171/189 and
    /// bodies 177/190 override colorArmorHead/colorArmorBody with
    /// `GetImmuneAlphaPure((250,250,250,255), shadow)`, ignoring the light.
    #[test]
    fn a07_0085_armor_head_body_overrides_heads_171_189_bodies_177_190() {
        let mut s = base();
        s.light = [0.2, 0.3, 0.4];
        s.light_head = [0.1, 0.2, 0.3];
        // No override: raw light samples.
        assert_eq!(color_armor_body(&s), [0.2, 0.3, 0.4, 1.0]);
        assert_eq!(color_armor_head(&s), [0.1, 0.2, 0.3, 1.0]);
        for h in [171i16, 189] {
            s.head_armor = h;
            let c = color_armor_head(&s);
            assert_eq!(
                c,
                [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0],
                "head {h}"
            );
        }
        s.head_armor = 170;
        assert_eq!(color_armor_head(&s), [0.1, 0.2, 0.3, 1.0]);
        for b in [177i16, 190] {
            s.body_armor = b;
            let c = color_armor_body(&s);
            assert_eq!(
                c,
                [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0],
                "body {b}"
            );
            assert_eq!(body_color(&s), c, "wings/accessories read colorArmorBody");
        }
        s.body_armor = 176;
        assert_eq!(color_armor_body(&s), [0.2, 0.3, 0.4, 1.0]);
        // body_layers: helmet 171 and composite torso 190 use the override at
        // dark light; a shield (also colorArmorBody) follows body 177.
        let mut a = base_assets();
        a.armor_head = vec![None; 300];
        a.armor_head[171] = tex(40.0, 1120.0);
        a.armor_body = (0..crate::id_tables::ARMOR_BODY_COUNT as usize)
            .map(|i| if i == 190 { tex(40.0, 1120.0) } else { None })
            .collect();
        a.acc_shield[1] = tex(40.0, 1120.0);
        s.head_armor = 171;
        s.body_armor = 190;
        s.shield = 1;
        let layers = body_layers(&s, &a);
        let want = [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0, 1.0];
        let helmet = layers
            .iter()
            .find(|l| l.part == PlayerPart::Helmet)
            .expect("helmet 171");
        assert_eq!(helmet.color, want);
        let torso = layers
            .iter()
            .find(|l| l.part == PlayerPart::ArmorTorso)
            .expect("torso 190");
        assert_eq!(torso.color, want);
        s.body_armor = 177;
        let shield = shield_layers(&s, &a);
        assert_eq!(shield[0].color, want, "shield tint = colorArmorBody");
    }

    /// A07-0086 — `PlayerDrawSet.cs:1583-1593`: the ten body colours are
    /// `Color.Multiply(color, num²)` (byte truncation, alpha included).
    #[test]
    fn a07_0086_stealth_squared_scales_body_skin_clothes_hair_eyes() {
        let mut a = base_assets();
        a.head = tex(40.0, 1120.0);
        a.torso = tex(40.0, 1120.0);
        a.legs = tex(40.0, 1120.0);
        a.arm = tex(40.0, 1120.0);
        a.undershirt = tex(40.0, 1120.0);
        a.under_arm = tex(40.0, 1120.0);
        a.arm_shirt = tex(40.0, 1120.0);
        a.arm_hand = tex(40.0, 1120.0);
        a.shirt = tex(40.0, 1120.0);
        a.torso_undershirt = tex(40.0, 1120.0);
        a.pants = tex(40.0, 1120.0);
        a.shoes = tex(40.0, 1120.0);
        a.hair = tex(40.0, 1120.0);
        a.hair_alt = tex(40.0, 1120.0);
        a.eye_whites = tex(40.0, 1120.0);
        a.eyes = tex(40.0, 1120.0);
        a.long_coat[3] = tex(40.0, 1120.0);
        let mut s = base();
        s.skin_variant = 3; // SkinLongCoat arm
        s.skin_color = [1.0, 0.5, 0.25];
        s.shirt_color = [0.5, 0.5, 0.5];
        s.under_shirt_color = [0.8, 0.8, 0.8];
        s.pants_color = [0.6, 0.6, 0.6];
        s.shoe_color = [0.4, 0.4, 0.4];
        s.hair_color = [0.6, 0.6, 0.6];
        s.eye_color = [0.5, 0.5, 0.5];
        let col = |ls: &[LayerSprite], p: PlayerPart| -> [f32; 4] {
            ls.iter()
                .find(|l| l.part == p)
                .unwrap_or_else(|| panic!("missing {p:?}"))
                .color
        };
        // No stealth branch: raw tints (exact, unchanged).
        let body = body_layers(&s, &a);
        assert_eq!(col(&body, PlayerPart::TorsoSkin), [1.0, 0.5, 0.25, 1.0]);
        assert_eq!(col(&body, PlayerPart::Shirt), [0.5, 0.5, 0.5, 1.0]);
        // Held Psycho Knife, stealth 0.5, shadow 0: num25² = 0.25.
        s.item_type = 3106;
        s.stealth = 0.5;
        s.shadow = 0.0;
        let e = |v: f32| -> f32 {
            let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let o = (b as f32 * 0.25) as i32 as u8;
            o as f32 / 255.0
        };
        let body = body_layers(&s, &a);
        let arms = front_arm_layers(&s, &a);
        // colorBodySkin / colorLegs (skinColor * light).
        let skin = [e(1.0), e(0.5), e(0.25), e(1.0)];
        assert_eq!(col(&body, PlayerPart::TorsoSkin), skin);
        assert_eq!(col(&body, PlayerPart::LegsSkin), skin);
        assert_eq!(col(&body, PlayerPart::BackArmSkin), skin);
        assert_eq!(col(&body, PlayerPart::BackUnder), skin);
        assert_eq!(col(&body, PlayerPart::Head), skin);
        assert_eq!(col(&arms, PlayerPart::FrontArmSkin), skin);
        assert_eq!(col(&arms, PlayerPart::FrontShoulderSkin), skin);
        // colorUnderShirt / colorShirt / colorPants / colorShoes.
        let under = [e(0.8), e(0.8), e(0.8), e(1.0)];
        assert_eq!(col(&body, PlayerPart::BackUnderArm), under);
        assert_eq!(col(&body, PlayerPart::TorsoUnderShirt), under);
        assert_eq!(col(&arms, PlayerPart::FrontArmUnder), under);
        assert_eq!(col(&arms, PlayerPart::FrontShoulderUnder), under);
        let shirt = [e(0.5), e(0.5), e(0.5), e(1.0)];
        assert_eq!(col(&body, PlayerPart::Shirt), shirt);
        assert_eq!(col(&body, PlayerPart::BackSleeve), shirt);
        assert_eq!(col(&body, PlayerPart::SkinLongCoat), shirt);
        assert_eq!(col(&arms, PlayerPart::FrontSleeve), shirt);
        assert_eq!(col(&arms, PlayerPart::FrontShirt), shirt);
        assert_eq!(col(&arms, PlayerPart::FrontShoulderSleeve), shirt);
        assert_eq!(col(&arms, PlayerPart::FrontShoulderShirt), shirt);
        let pants = [e(0.6), e(0.6), e(0.6), e(1.0)];
        assert_eq!(col(&body, PlayerPart::Pants), pants);
        let shoes = [e(0.4), e(0.4), e(0.4), e(1.0)];
        assert_eq!(col(&body, PlayerPart::Shoes), shoes);
        // colorEyeWhites / colorEyes / colorHair.
        assert_eq!(
            col(&body, PlayerPart::EyeWhites),
            [e(1.0), e(1.0), e(1.0), e(1.0)]
        );
        assert_eq!(
            col(&body, PlayerPart::Eyes),
            [e(0.5), e(0.5), e(0.5), e(1.0)]
        );
        assert_eq!(
            col(&body, PlayerPart::Hair),
            [e(0.6), e(0.6), e(0.6), e(1.0)]
        );
        // Armor legs are NOT in the body stealth² family: colorArmorLegs uses
        // the per-channel knife rule (R/G/A * num25, B * num26).
        a.armor_legs = vec![None; crate::id_tables::ARMOR_LEGS_COUNT as usize];
        a.armor_legs[12] = tex(40.0, 1120.0);
        s.leg_armor = 12;
        let body = body_layers(&s, &a);
        assert_eq!(
            col(&body, PlayerPart::Pants),
            [127.0 / 255.0, 127.0 / 255.0, 139.0 / 255.0, 127.0 / 255.0]
        );
        // Shroomite and Vortex branches use their own num² (0.25 here).
        s.leg_armor = -1;
        s.item_type = 24;
        s.shroomite_stealth = true;
        let body = body_layers(&s, &a);
        assert_eq!(col(&body, PlayerPart::TorsoSkin), skin);
        s.shroomite_stealth = false;
        s.set_vortex = true;
        let body = body_layers(&s, &a);
        assert_eq!(col(&body, PlayerPart::TorsoSkin), skin);
    }

    /// A07-0087 — `LegacyPlayerRenderer.cs:195-204`: a robe body
    /// (`wearsRobe && body != 166`) draws 14_Shoes BEFORE 13_Leggings.
    #[test]
    fn a07_0087_robe_draws_acc_shoes_before_leggings() {
        let mut a = base_assets();
        a.pants = tex(40.0, 1120.0);
        a.shoes = tex(40.0, 1120.0);
        a.armor_legs = vec![None; crate::id_tables::ARMOR_LEGS_COUNT as usize];
        a.armor_legs[12] = tex(40.0, 1120.0);
        a.acc_shoe[1] = tex(40.0, 1120.0);
        let order = |s: &PlayerCompositeState| -> Vec<PlayerPart> {
            body_layers(s, &a)
                .iter()
                .filter(|l| matches!(l.part, PlayerPart::Pants | PlayerPart::AccShoes))
                .map(|l| l.part)
                .collect()
        };
        let mut s = base();
        s.shoe_acc = 1;
        // No robe: 13_Leggings (plain Pants) then 14_Shoes (AccShoes).
        assert_eq!(order(&s), vec![PlayerPart::Pants, PlayerPart::AccShoes]);
        // Robe body (wears_robe, body != 166): shoes first.
        s.wears_robe = true;
        assert_eq!(order(&s), vec![PlayerPart::AccShoes, PlayerPart::Pants]);
        // Armor legs (Pants) still draw after the robe's shoes.
        s.leg_armor = 12;
        assert_eq!(order(&s), vec![PlayerPart::AccShoes, PlayerPart::Pants]);
        // body == 166 keeps leggings first even with wears_robe.
        s.body_armor = 166;
        assert_eq!(order(&s), vec![PlayerPart::Pants, PlayerPart::AccShoes]);
        s.body_armor = -1;
        // Non-robe armor legs: leggings then shoes.
        s.wears_robe = false;
        assert_eq!(order(&s), vec![PlayerPart::Pants, PlayerPart::AccShoes]);
    }

    /// A07-0088 — `PlayerDrawSet.cs:1563-1582`: holding the Psycho Knife
    /// (3106) scales colorArmorHead/Body/Legs R/G/A by num25 (floor 0.03,
    /// shadow clamp) and B by num26 = (1 + 10*raw)/11 in byte space.
    #[test]
    fn a07_0088_psycho_knife_per_channel_armor_colors() {
        let mut s = base();
        s.light = [1.0, 1.0, 1.0];
        s.light_head = [1.0, 1.0, 1.0];
        s.light_legs = [1.0, 1.0, 1.0];
        // Outside 3106 the armour colours are untouched.
        assert_eq!(color_armor_head(&s), [1.0, 1.0, 1.0, 1.0]);
        s.item_type = 3106;
        s.stealth = 0.5;
        s.shadow = 0.0;
        // 255 * num25(0.5) = 127; B 255 * (1 + 5)/11 = 139.09 -> 139.
        let want = [127.0 / 255.0, 127.0 / 255.0, 139.0 / 255.0, 127.0 / 255.0];
        assert_eq!(color_armor_head(&s), want);
        assert_eq!(color_armor_body(&s), want);
        assert_eq!(color_armor_legs(&s), want);
        assert_eq!(body_color(&s), want, "wings read the knife-scaled body colour");
        // Head 189 / body 177 / legs 112 override to (250,250,250,255)
        // (`PlayerDrawSet.cs:587/592/703/730/793`), then scale: 250 * 0.5 =
        // 125; B 250 * 6/11 = 136.36 -> 136; A 255 * 0.5 = 127.
        s.head_armor = 189;
        s.body_armor = 177;
        s.leg_armor = 112;
        let want250 = [125.0 / 255.0, 125.0 / 255.0, 136.0 / 255.0, 127.0 / 255.0];
        assert_eq!(color_armor_head(&s), want250);
        assert_eq!(color_armor_body(&s), want250);
        assert_eq!(color_armor_legs(&s), want250);
        // Legs 130 overrides to (252,252,252,255): 252 * 0.5 = 126; B
        // 252 * 6/11 -> 137; A 255 * 0.5 = 127.
        s.leg_armor = 130;
        assert_eq!(
            color_armor_legs(&s),
            [126.0 / 255.0, 126.0 / 255.0, 137.0 / 255.0, 127.0 / 255.0]
        );
        // Floor 0.03: stealth 0 -> num25 0.03, num26 (1 + 0.3)/11.
        s.head_armor = -1;
        s.body_armor = -1;
        s.leg_armor = -1;
        s.stealth = 0.0;
        assert_eq!(
            color_armor_head(&s),
            [7.0 / 255.0, 7.0 / 255.0, 30.0 / 255.0, 7.0 / 255.0]
        );
        // Shadow clamp: raw 0.9 with shadow 0.5 -> 0.9 >= 0.5 -> num25 = 0.25,
        // while num26 still uses the un-clamped 0.9: 10/11 -> B = 231.8 -> 231.
        s.stealth = 0.9;
        s.shadow = 0.5;
        assert_eq!(
            color_armor_head(&s),
            [63.0 / 255.0, 63.0 / 255.0, 231.0 / 255.0, 63.0 / 255.0]
        );
        // body_layers: helmet 171 and composite torso 177 read the scaled
        // colors through color_armor_head/color_armor_body (both override to
        // 250 first, then the knife scales them).
        let mut a = base_assets();
        a.armor_head = vec![None; 300];
        a.armor_head[171] = tex(40.0, 1120.0);
        a.armor_body = (0..crate::id_tables::ARMOR_BODY_COUNT as usize)
            .map(|i| if i == 177 { tex(40.0, 1120.0) } else { None })
            .collect();
        s.head_armor = 171;
        s.body_armor = 177;
        s.stealth = 0.5;
        s.shadow = 0.0;
        let layers = body_layers(&s, &a);
        let helmet = layers
            .iter()
            .find(|l| l.part == PlayerPart::Helmet)
            .expect("helmet 171");
        assert_eq!(helmet.color, want250);
        let torso = layers
            .iter()
            .find(|l| l.part == PlayerPart::ArmorTorso)
            .expect("torso 177");
        assert_eq!(torso.color, want250);
    }

    /// A07-0214 — `Colors.CurrentLiquidColor` (`Colors.cs:75-120`) and
    /// `Mount.Draw` case 12 drawType 0 (`Mount.cs:5849-5861`): the Cute
    /// Fishron back glow swaps in the cross-faded liquid colour (White when
    /// transparent), `A = 127`, times `clamp(counter / 60, 0, 1)`.
    #[test]
    fn a07_0214_current_liquid_color_and_fishron_glow() {
        // No liquid alpha -> `Color.Transparent` `(0,0,0,0)`.
        assert_eq!(current_liquid_color(&[0.0; 15]), [0, 0, 0, 0]);
        // Only style 0 (water, `Colors.cs:77` `(9,61,191)`).
        let mut la = [0.0f32; 15];
        la[0] = 1.0;
        assert_eq!(current_liquid_color(&la), [9, 61, 191, 255]);
        // Styles beyond index 10 are never read (`for i < 11`).
        let mut la = [0.0f32; 15];
        la[11] = 1.0;
        la[13] = 1.0;
        assert_eq!(current_liquid_color(&la), [0, 0, 0, 0]);
        // Second positive style lerps by its alpha: water (9,61,191) -> lava
        // (253,32,3) at 0.5 = (131,46,97) (XNA Color.Lerp truncates).
        let mut la = [0.0f32; 15];
        la[0] = 1.0;
        la[1] = 0.5;
        assert_eq!(current_liquid_color(&la), [131, 46, 97, 255]);
        // Mount 12 drawType 0 glow.
        let mut a = base_assets();
        let mut s = base();
        s.light = [0.5, 0.5, 0.5];
        s.mount = Some(MountDraw {
            id: 12,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let idx = crate::mount::mount_index(12).expect("Cute Fishron row");
        let sheet = Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 400.0, h: 400.0 });
        a.mount_back[idx] = sheet;
        a.mount_back_glow[idx] = sheet;
        // counter 0 -> num8 0 -> all channels 0.
        s.mount_fishron_special_counter = 0.0;
        s.current_liquid_color = [9, 61, 191, 255];
        let glow = mount_glow_strip(&s, &a, 0).expect("fishron back glow");
        assert_eq!(glow.color, [0.0, 0.0, 0.0, 0.0]);
        // counter 60 -> num8 1: `(9,61,191,127) * 1`, times drawColor.A/255.
        s.mount_fishron_special_counter = 60.0;
        let glow = mount_glow_strip(&s, &a, 0).expect("fishron back glow 60");
        for (got, want) in glow.color.iter().zip([9.0 / 255.0, 61.0 / 255.0, 191.0 / 255.0, 127.0 / 255.0]) {
            assert!((got - want).abs() < 1e-6, "{:?}", glow.color);
        }
        // counter 30 -> num8 0.5: byte-truncated `Color * 0.5`
        // ((9,61,191,127) * 0.5 = (4,30,95,63)).
        s.mount_fishron_special_counter = 30.0;
        let glow = mount_glow_strip(&s, &a, 0).expect("fishron back glow 30");
        for (got, want) in glow.color.iter().zip([4.0 / 255.0, 30.0 / 255.0, 95.0 / 255.0, 63.0 / 255.0]) {
            assert!((got - want).abs() < 1e-6, "{:?}", glow.color);
        }
        // No liquid (Transparent) -> `Color.White` fallback before `A = 127`.
        s.mount_fishron_special_counter = 60.0;
        s.current_liquid_color = [0, 0, 0, 0];
        let glow = mount_glow_strip(&s, &a, 0).expect("fishron white glow");
        for (got, want) in glow.color.iter().zip([1.0, 1.0, 1.0, 127.0 / 255.0]) {
            assert!((got - want).abs() < 1e-6, "{:?}", glow.color);
        }
    }

    /// A07-0215 — `PlayerDrawLayers.cs:2347/2354/2448/2452-2486/2512`: only
    /// head 292 `Extra[300]`, head 205 `Extra[77]` and the Yoraiz0r Scowl
    /// carry `shader = skinDyePacked`; heads 109 `Extra[276]`, 214
    /// `Extra[90]`, 137 JackHat and the baby-bird `Extra[100]` stay shader 0.
    #[test]
    fn a07_0215_helmet_overlay_skin_dye_only_for_292_205_and_scowl() {
        let mut a = base_assets();
        let sheet = tex(40.0, 1120.0);
        a.armor_head = vec![None; 300];
        for h in [109, 137, 205, 214, 292] {
            a.armor_head[h] = sheet;
        }
        a.extra_300 = sheet;
        a.extra_276 = sheet;
        a.extra_77 = sheet;
        a.extra_90 = sheet;
        a.jack_hat = sheet;
        a.extra_100 = sheet;
        a.extra_67 = sheet;
        let mut s = base();
        s.skin_dye = 7;
        for (head, want) in [(292i16, 7u32), (205, 7), (109, 0), (214, 0), (137, 0)] {
            s.head_armor = head;
            let assembled = assemble_layers(&s, &a);
            let ov: Vec<u32> = assembled
                .iter()
                .filter(|l| {
                    matches!(l.part, PlayerPart::HelmetOverlay | PlayerPart::HelmetOverlayNoDye)
                })
                .map(|l| l.dye)
                .collect();
            assert!(!ov.is_empty(), "head {head} draws its overlay");
            assert!(ov.iter().all(|&d| d == want), "head {head}: {ov:?}");
        }
        // Baby-bird Extra[100]: shader 0.
        s.head_armor = -1;
        s.baby_bird = true;
        let assembled = assemble_layers(&s, &a);
        assert!(
            assembled
                .iter()
                .any(|l| l.part == PlayerPart::HelmetOverlayNoDye && l.dye == 0),
            "baby-bird overlay stays undyed"
        );
        // Yoraiz0r's Scowl (`PlayerDrawLayers.cs:2626-2631`): skinDyePacked.
        s.baby_bird = false;
        s.yoraiz0r_darkness = true;
        let assembled = assemble_layers(&s, &a);
        assert!(
            assembled.iter().any(|l| l.part == PlayerPart::HelmetOverlay && l.dye == 7),
            "the Scowl keeps skinDyePacked"
        );
    }

    /// A07-0218 — `PlayerDrawLayers.cs:648`: the Shimmer Cloak back strips
    /// carry `drawinfo.playerEffect`, which flips vertically under gravDir -1
    /// (`PlayerDrawSet.cs:1722`) like the front strips.
    #[test]
    fn a07_0218_back_shimmer_strips_flip_vertically_under_grav_dir() {
        let mut a = base_assets();
        a.acc_back[36] = tex(40.0, 1120.0);
        a.player_glow = vec![(332, tex(40.0, 1120.0))];
        let mut s = base();
        s.back = 36;
        s.c_back = 5;
        s.body_frame = 0;
        s.global_time = 0.0;
        let strips = |s: &PlayerCompositeState| -> Vec<[f32; 4]> {
            assemble_layers(s, &a)
                .iter()
                .filter(|l| l.part == PlayerPart::BackAcc && l.size == [2.0, 56.0])
                .map(|l| l.uv)
                .collect()
        };
        let normal = strips(&s);
        assert_eq!(normal.len(), 20);
        s.grav_dir = -1.0;
        let inverted = strips(&s);
        assert_eq!(inverted.len(), 20);
        for (n, v) in normal.iter().zip(&inverted) {
            assert!((n[1] - v[3]).abs() < 1e-6 && (n[3] - v[1]).abs() < 1e-6, "{n:?} vs {v:?}");
            assert!((n[0] - v[0]).abs() < 1e-6 && (n[2] - v[2]).abs() < 1e-6, "{n:?} vs {v:?}");
        }
    }

    /// A07-0216 (REFUTED) — `DrawSittingLegs` (`PlayerDrawLayers.cs:1654-1662`,
    /// `:1747-1750`) sets `flag = true` for legIndex 238/239 and calls
    /// `DrawLongCoat`, which adds the `GlowMask[363]` copy (`:1828-1837`), so
    /// the seated long-coat extension 238 DOES draw the glow in C#.
    #[test]
    fn a07_0216_sitting_long_coat_238_keeps_the_draw_long_coat_glow() {
        let mut a = base_assets();
        a.armor_legs = vec![None; 300];
        a.armor_legs[238] = tex(40.0, 1120.0);
        a.player_glow = vec![(363, tex(40.0, 1120.0))];
        let mut s = base();
        s.sitting = true;
        s.body_armor = 251;
        let out = body_layers(&s, &a);
        let base: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::ArmorLongCoat && l.color[3] > 0.0)
            .collect();
        let glow: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::ArmorLongCoat && l.color[3] == 0.0)
            .collect();
        assert!(!base.is_empty(), "the seated coat body strips");
        assert_eq!(
            glow.len(),
            base.len(),
            "each strip gets its GlowMask[363] copy (DrawLongCoat)"
        );
    }

    /// A07-0217 (REFUTED) — `PlayerDrawLayers.cs:646-647` (and `:3942-3943`,
    /// `:3986-3987`): `GetImmuneAlpha(glitter, shadow)` applies `(1 - shadow)`
    /// AND `immuneAlpha *= colorArmorBody.A / 255` applies it again because
    /// `colorArmorBody = GetImmuneAlphaPure(light, shadow)` (`PlayerDrawSet.cs:452`)
    /// already has `A = trunc(255 * (1 - shadow))`. The port's embedded `keep`
    /// + whole-set `apply_shadow` is that same double factor.
    #[test]
    fn a07_0217_shimmer_strips_keep_the_double_shadow_factor() {
        let mut a = base_assets();
        a.acc_back[36] = tex(40.0, 1120.0);
        a.player_glow = vec![(332, tex(40.0, 1120.0))];
        let mut s = base();
        s.back = 36;
        s.body_frame = 0;
        s.global_time = 0.0;
        s.shadow = 0.5;
        let layers = assemble_layers(&s, &a);
        let strip = layers
            .iter()
            .find(|l| l.part == PlayerPart::BackAcc && l.size == [2.0, 56.0])
            .expect("first glitter strip");
        // hsl(0,1,0.5) = (255,0,0); *0.5 = 127; GetImmuneAlpha * 0.5 = 63.5;
        // * colorArmorBody.A(127)/255 = 63.5 * 0.5 = 31.75 (C# truncates the
        // two Color.Multiply steps to 63 then 31 — sub-LSB float difference).
        assert!(
            (strip.color[0] - 127.0 * 0.25 / 255.0).abs() < 1e-7,
            "{:?}",
            strip.color
        );
        assert_eq!(strip.color[3], 0.0);
    }

    /// A07-0219 / `PlayerDrawLayers.cs:219-228,2887-2901,2964-3008`:
    /// `DrawTiedBalloons` (mount 34, `Extra[141]` 3-frame sheet at
    /// `MountedCenter + (0,4)`) and `DrawMeowcartTrail` (mount 33,
    /// `Projectile[250]` ribbon over the advanced-shadow ring) draw before the
    /// mount `drawType` 0/1 passes, with shader 0.
    #[test]
    fn a07_0219_mount_behind_draws_tied_balloons_and_meowcart_trail() {
        let mount = |id: i32| MountDraw {
            id,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        };
        let mut a = base_assets();
        a.extra_141 = tex(64.0, 192.0);
        a.projectile_250 = tex(16.0, 16.0);
        // Mount 33 is a minecart: only its front sheet (`Extra_125`) draws.
        a.mount_back = std::array::from_fn(|_| tex(200.0, 1000.0));
        a.mount_front = std::array::from_fn(|_| tex(200.0, 1000.0));

        // Mount 34: Tied Balloons. `mounted_center = (300, 200)` -> player.x =
        // 290 -> `position.X / 50 = 5.8` -> frame 5 % 3 = 2.
        let mut s = base();
        s.mount = Some(mount(34));
        s.player_size = [20.0, 42.0];
        s.mounted_center = [300.0, 200.0];
        s.light = [0.5, 0.75, 1.0];
        s.global_time = 0.0;
        s.velocity_x = 10.0;
        let out = assemble_layers(&s, &a);
        let bal: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::MountTrail)
            .collect();
        assert_eq!(bal.len(), 1, "mount 34 draws one tied-balloons sprite");
        assert_eq!(bal[0].size, [64.0, 64.0]);
        assert!((bal[0].uv[1] - 2.0 / 3.0).abs() < 1e-6);
        assert!((bal[0].uv[3] - 1.0).abs() < 1e-6);
        assert!((bal[0].rotation - (-1.0)).abs() < 1e-5);
        // origin = (W/2, frameH) = (32, 64), anchor = (300, 204):
        // pos = anchor - R(-1) * origin.
        let (sn, cs) = (-1.0f32).sin_cos();
        let want = [
            300.0 - (32.0 * cs - 64.0 * sn),
            204.0 - (32.0 * sn + 64.0 * cs),
        ];
        assert!(
            (bal[0].pos[0] - want[0]).abs() < 1e-3 && (bal[0].pos[1] - want[1]).abs() < 1e-3,
            "balloons pos {:?} vs {:?}",
            bal[0].pos,
            want
        );
        assert_eq!(bal[0].dye, 0);
        assert_eq!(bal[0].color, [0.5, 0.75, 1.0, 1.0], "colorMount = body light");

        // Mount 33: Meowcart trail. Ring slots 0..2 at x = 100, 90, 80;
        // vector4 = (w/2 - dir*10, h/2 + 15) = (0, 36).
        let mut s = base();
        s.mount = Some(mount(33));
        s.player_size = [20.0, 42.0];
        s.advanced_shadow_count = 3;
        s.advanced_shadow_pos[0] = [100.0, 200.0];
        s.advanced_shadow_pos[1] = [90.0, 200.0];
        s.advanced_shadow_pos[2] = [80.0, 200.0];
        let out = assemble_layers(&s, &a);
        let trail: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::MountTrail)
            .collect();
        assert_eq!(trail.len(), 2, "num = min(count - 1, 20) = 2 segments");
        // Oldest segment (k = 2) is fully faded; newest (k = 1) carries
        // (1 - 1/2)^2 * (20 / 160) = 0.03125.
        assert_eq!(trail[0].color, [0.0, 0.0, 0.0, 0.0]);
        let f = 0.25 * (20.0 / 160.0);
        assert!((trail[1].color[0] - f).abs() < 1e-6);
        assert!((trail[1].color[3] - 127.0 / 255.0 * f).abs() < 1e-6);
        assert!((trail[1].rotation + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!(
            (trail[1].size[0] - 24.0).abs() < 1e-5,
            "scale x = 1.5: {:?}",
            trail[1].size
        );
        assert!((trail[1].size[1] - 10.0).abs() < 1e-5, "length = 10");
        // anchor = (90, 236), origin = (12, 0), rot = -PI/2:
        // pos = anchor - R(-PI/2) * origin = (90, 248).
        assert!(
            (trail[1].pos[0] - 90.0).abs() < 1e-3 && (trail[1].pos[1] - 248.0).abs() < 1e-3,
            "trail pos {:?}",
            trail[1].pos
        );
        assert_eq!(trail[1].dye, 0);
        let first_trail = out
            .iter()
            .position(|l| l.part == PlayerPart::MountTrail)
            .unwrap();
        let first_mount = out
            .iter()
            .position(|l| l.part == PlayerPart::Mount)
            .expect("mount strip");
        assert!(
            first_trail < first_mount,
            "trail precedes the mount drawType 0 strip"
        );

        // `shadow > 0` suppresses the Meowcart trail (`:2966`).
        s.shadow = 1.0;
        let out = assemble_layers(&s, &a);
        assert!(!out.iter().any(|l| l.part == PlayerPart::MountTrail));

        // Mount 34 without the Extra[141] sheet draws nothing.
        a.extra_141 = None;
        let mut s = base();
        s.mount = Some(mount(34));
        let out = assemble_layers(&s, &a);
        assert!(!out.iter().any(|l| l.part == PlayerPart::MountTrail));
    }

    /// A07-0220 / `PlayerDrawSet.cs:1689-1698` + `PlayerDrawLayers.cs:2143-2167,
    /// 2860-2884`: on mount 54 `hideEntirePlayerExceptHelmetsAndFaceAccessories`
    /// sets `hideHair` (`:1689-1691`) and zeroes `hairFrontFrame.Height`
    /// (`:1785-1789`), so the `21_Head` front hair (fullHair / hatHair) draws
    /// nothing (C0452); on the `hideEntirePlayer` mounts (52/55/56/61) the
    /// hard-coded-colour Angel Halo still draws while the
    /// `colorArmorHead`-tinted Unicorn Horn is blanked.
    #[test]
    fn a07_0220_mount54_keeps_hair_and_ride_mounts_keep_angel_halo() {
        let mut a = base_assets();
        a.hair = tex(40.0, 1120.0);
        a.hair_alt = tex(40.0, 1120.0);
        a.armor_head = (0..300)
            .map(|i| {
                if i == 242 || i == 265 {
                    tex(40.0, 1120.0)
                } else {
                    None
                }
            })
            .collect();
        a.acc_face[7] = tex(40.0, 1120.0);
        a.extra_143 = tex(40.0, 1120.0);
        let mount = |id: i32| MountDraw {
            id,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        };
        let visible = |l: &&LayerSprite| l.color != [0.0, 0.0, 0.0, 0.0];
        let mut s = base();
        s.mount = Some(mount(54));
        s.has_angel_halo = true;
        // 242 is fullHair and in CanDrawOnVelociraptorMount, but mount 54's
        // hideEntirePlayerExceptHelmetsAndFaceAccessories sets hideHair
        // (`PlayerDrawSet.cs:1689-1691`) and zeroes hairFrontFrame.Height
        // (`:1785-1789`) — C0452: no front hair draws on 54.
        s.head_armor = 242;
        let out = assemble_layers(&s, &a);
        assert!(
            !out.iter().any(|l| l.part == PlayerPart::Hair),
            "fullHair head 242 draws no 21_Head front hair on 54 (hideHair)"
        );
        // 265 is hatHair and in CanDrawOnVelociraptorMount: same hideHair gate.
        s.head_armor = 265;
        let out = assemble_layers(&s, &a);
        assert!(
            !out.iter().any(|l| l.part == PlayerPart::Hair),
            "hatHair head 265 draws no ALT hair strip on 54 (hideHair)"
        );
        assert!(
            out.iter()
                .any(|l| l.part == PlayerPart::AngelHalo && visible(&l)),
            "Angel Halo stays visible on 54"
        );

        // Mount 52 (Wolf, hideEntirePlayer): the large hard-coded halo wins,
        // the colorArmorHead horn is blanked.
        let mut w = base();
        w.mount = Some(mount(52));
        w.has_angel_halo = true;
        w.has_unicorn_horn = true;
        // `PlayerDrawSet.cs:1696`: `hideEntirePlayer` resets `stealth = 1f`, so
        // an active shroomite/vortex stealth must not dim the halo.
        w.shroomite_stealth = true;
        w.stealth = 0.25;
        let out = assemble_layers(&w, &a);
        let halo = out
            .iter()
            .find(|l| l.part == PlayerPart::AngelHalo)
            .expect("Angel Halo layer present on the Wolf");
        assert!(
            visible(&halo),
            "Angel Halo keeps its hard-coded (200,200,200,150) on mount 52: {:?}",
            halo.color
        );
        assert!((halo.color[0] - 200.0 / 255.0).abs() < 1e-4);
        assert!((halo.color[3] - 150.0 / 255.0).abs() < 1e-4);
        let horn: Vec<_> = out
            .iter()
            .filter(|l| l.part == PlayerPart::UnicornHorn)
            .collect();
        assert!(
            !horn.is_empty() && horn.iter().all(|l| l.color == [0.0, 0.0, 0.0, 0.0]),
            "Unicorn Horn (colorArmorHead) is blanked by hideEntirePlayer"
        );
    }

    /// A07-0221 / `Player.cs:37317-37320`: `preview_accessory_slots` arms
    /// `leinfors_hair` for a visible Leinfors Accessory (3929) in a functional
    /// or vanity row, and not for a hidden row.
    #[test]
    fn a07_0221_preview_leinfors_hair_tracks_visible_3929() {
        let mut equipped = [0u16; 20];
        let dyes = [0u16; 10];
        let hidden = [false; 10];
        assert!(!preview_accessory_slots(&equipped, &dyes, &hidden, false).leinfors_hair);
        equipped[3] = 3929;
        assert!(preview_accessory_slots(&equipped, &dyes, &hidden, false).leinfors_hair);
        let mut hide = [false; 10];
        hide[3] = true;
        assert!(!preview_accessory_slots(&equipped, &dyes, &hide, false).leinfors_hair);
        equipped[3] = 0;
        equipped[13] = 3929;
        assert!(preview_accessory_slots(&equipped, &dyes, &hide, false).leinfors_hair);
    }
}

#[cfg(test)]
mod a5_low84_tests {
    use super::*;

    fn dummy_tex(w: f32, h: f32) -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h,
        }
    }

    /// C0939 — `PlayerDrawLayers.cs:2713`: Chippy's Headband sums up to 30
    /// shadow segments (`Min(availableAdvancedShadowsCount - 1, 30)`), not 20.
    #[test]
    fn a5_c0939_chippys_headband_uses_30_shadow_segments() {
        let mut a = PlayerAssets::default();
        a.extra_279 = Some(dummy_tex(72.0, 40.0 * 13.0));
        let mut s = preview_base_state();
        s.face = 23;
        s.head_armor = -1;
        s.misc_counter = 0;
        s.advanced_shadow_count = 32; // min(32 - 1, 30) = 30
        for i in 0..31 {
            s.advanced_shadow_pos[i] = [i as f32 * 5.0, 0.0];
        }
        let hb = chippys_headband_layer(&s, &a).expect("face 23 headband");
        // 30 segments * 5 px = 150 px -> stretch 150/160 = 0.9375 >= 0.8 ->
        // band 7..=12; misc 0 -> frame 7. A 20-segment cap gives 100/160 =
        // 0.625 -> frame 1.
        assert!((hb.uv[1] - 7.0 / 13.0).abs() < 1e-5, "uv {:?}", hb.uv);
        assert!((hb.uv[3] - 8.0 / 13.0).abs() < 1e-5, "uv {:?}", hb.uv);
    }

    /// C0942 — `Player.cs:36106-36108`, `:17039`, `:31414-31435`: a dead
    /// player resets visible accessories and never runs UpdateVisibleAccessories.
    #[test]
    fn a5_c0942_dead_player_has_no_visible_accessories() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.equipped[3] = 5627; // Chippy's Cloak: back 38
        assert_eq!(visible_accessory_slots(&p).back, 38);
        p.dead = true;
        let out = visible_accessory_slots(&p);
        assert_eq!(
            out,
            AccessorySlots::default(),
            "dead player resets visible slots"
        );
        assert_eq!(out.back, -1);
    }

    /// C0943 — `Mount.cs:5813`/`:5823`: Mount.Draw scales by the raw
    /// `Player.stealth`, not the PlayerDrawSet-derived `draw_stealth`.
    #[test]
    fn a5_c0943_mount_stealth_uses_raw_player_stealth() {
        let mut a = PlayerAssets::default();
        let idx7 = crate::mount::mount_index(7).unwrap();
        let idx61 = crate::mount::mount_index(61).unwrap();
        a.mount_front_extra[idx7] = Some(dummy_tex(64.0, 64.0));
        a.mount_front[idx61] = Some(dummy_tex(64.0, 64.0));
        let mut s = preview_base_state();
        s.stealth = 0.5;
        s.item_type = 3106; // draw_stealth = (1 + 10*0.5)/11 = 6/11
        s.shadow = 0.0;
        s.light = [1.0, 1.0, 1.0];
        let derived = draw_stealth(&s);
        assert!((derived - 6.0 / 11.0).abs() < 1e-5);
        // Mount 7 drawType 3: new Color(250,250,250,255) * raw stealth.
        s.mount = Some(MountDraw {
            id: 7,
            frame: 0,
            frame_extra: 0,
            player_offset: 0,
            is_idle: false,
            ability_charge_ratio: 0.0,
            drill_outer_ring_rotation: 0.0,
            drill_diode_rotation: 0.0,
        });
        let p7 = mount_pass(&s, &a, 3).expect("UFO extra pass");
        assert!(
            (p7.color[0] - 250.0 / 255.0 * 0.5).abs() < 1e-5,
            "color {:?}",
            p7.color
        );
        assert!((p7.color[3] - 0.5).abs() < 1e-5);
        // Mount 61: drawColor *= raw stealth * (1 - shadow).
        s.mount = Some(MountDraw {
            id: 61,
            ..s.mount.unwrap()
        });
        let base = stealth_color_mul(&s, [1.0, 1.0, 1.0, 1.0]);
        let p61 = mount_pass(&s, &a, 2).expect("Pixie front pass");
        let want = (base[0] * 0.5 + 0.5) * 0.5;
        assert!(
            (p61.color[0] - want).abs() < 1e-5,
            "color {:?} want {want}",
            p61.color
        );
        assert!(
            (p61.color[0] - (base[0] * 0.5 + 0.5) * derived).abs() > 1e-3,
            "must not use derived draw_stealth"
        );
    }
}
