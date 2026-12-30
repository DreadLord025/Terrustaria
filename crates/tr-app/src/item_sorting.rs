//! The chest Sort button's engine — a 1:1 port of `Terraria/UI/ItemSorting.cs`
//! (the repo's `decompiled` 1.4.6.2 source; all `ItemSorting.cs` line
//! citations below are that file), the 52-layer sorter behind `ChestUI`
//! button id 4 (`ChestUI.cs:227`, `:282-308`).
//!
//! Structure mirrors the source: [`SETUP_LAYERS`] is the fixed layer list
//! `SetupWhiteLists` runs (`ItemSorting.cs:1272-1354`), [`sort_order`] is
//! `SetupSortingPriorities` (`:1381-1434`) with the damage-ranked weapon order
//! (`:1356-1379`), and [`sort`] is `ItemSorting.Sort` (`:1436-1541`).
//!
//! Faithfulness notes (all verified against the source):
//! * `Item.OriginalRarity/Damage/Defense` are `ContentSamples.ItemsByType[type]`
//!   (`Item.cs:365-369`), i.e. the pre-prefix `SetDefaults` values — the
//!   generator's `ItemDef` `rare`/`damage`/`defense`.
//! * `Item.Name` is `Lang.GetItemNameValue(type)` (`lang::item_name`); the port
//!   compares the localized name ordinally, ignoring case
//!   (`string.Compare(..., OrdinalIgnoreCase)`).
//! * World chest slots can never be favorited (`can_favorite_at` excludes
//!   ctx 3, `app/clicks.rs`), so [`sort_chest`]'s `!favorited` term is always
//!   true; the void vault (bank4, ctx 32) can be favorited, and its bank Sort
//!   arm passes `p.vault_favorites` to [`sort_fav`].
//! * `Validate` (`ItemSortingLayer.Validate`, `:23-29`) keeps only the item
//!   types the layer claimed in the synthetic full-inventory sweep. Because each
//!   type is claimed by exactly one layer, that is a per-type "first claiming
//!   layer" index — [`layer_of_table`] precomputes it once. The C# build asserts
//!   the `LastNotTrash` whitelist is empty (`:1353`); the port's
//!   `setup_whitelists_covers_every_item` test asserts the same invariant.
//! * `withFeedback` drives `ItemSlot.SetGlow` (`:1528-1531`); the resulting
//!   order is identical without it. Both the chest path and the
//!   player-inventory path (`sort_inventory`) return the glow pairs for the
//!   caller's `slot_glow` (the inventory arm passes `chest = false`), and
//!   `FillAmmoFromInventory`'s four `SetGlow(i, 0.31f)` arm calls (`:1639`)
//!   ride the same vector ahead of the Sort feedback.

use std::cmp::Ordering;
use std::sync::OnceLock;

use crate::buffs;
use crate::item::{ItemSlot, EMPTY_SLOT};
use crate::itemdata::ItemDef;
use crate::lang;
use crate::projectile_id::is_hook_projectile;
use crate::sortdata::{
    IntSet, IS_BASIC_FISH, IS_FISHING_CRATE, IS_FOOD, MOUNT_CART,
    SORTING_PRIORITY_EXTRACTIBLES, SORTING_PRIORITY_FOOD_BUFFS, SORTING_PRIORITY_MATERIALS,
    SORTING_PRIORITY_MISC_ACORNS, SORTING_PRIORITY_MISC_BOSS_BAGS, SORTING_PRIORITY_MISC_GEMS,
    SORTING_PRIORITY_MISC_HERBS_AND_SEEDS, SORTING_PRIORITY_MISC_IMPORTANTS,
    SORTING_PRIORITY_PAINTING, SORTING_PRIORITY_POTIONS_BUFFS,
    SORTING_PRIORITY_POTIONS_DYE_MATERIAL, SORTING_PRIORITY_ROPES, SORTING_PRIORITY_TERRAFORMING,
    SORTING_PRIORITY_TOOLS_FISHING, SORTING_PRIORITY_TOOLS_GOLF,
    SORTING_PRIORITY_TOOLS_INSTRUMENTS, SORTING_PRIORITY_TOOLS_KEYS, SORTING_PRIORITY_TOOLS_KITES,
    SORTING_PRIORITY_TOOLS_MISC, SORTING_PRIORITY_WEAPONS_RANGED, SORTING_PRIORITY_WIRING,
    TILE_FRAME_IMPORTANT,
};

/// `ItemID.Count` (`ItemID.cs`). The sort tables are indexed by item id.
const ITEM_COUNT: usize = 6196;
/// `BuffID.Count` (`BuffID.cs:45`'s neighbour).
const BUFF_COUNT: i32 = 401;

/// `ContentSamples.ItemsByType[type]` — the variant-free sample behind
/// `Item.OriginalRarity/Damage/Defense` (`Item.cs:358-362`). Live `rare`/
/// `value` reads go through [`live_def`] (A10-0017).
#[inline]
fn def(kind: u16) -> &'static ItemDef {
    crate::itemdata::ITEMS
        .get(kind as usize)
        .unwrap_or(&crate::itemdata::ITEMS[0])
}

/// A10-0017 — `Item.SetDefaults(kind)`'s live effective row: the generated
/// row with the world's item variant layered on top (`registry::item`), as
/// `inv[i].rare` / `inv[i].value` read in C# (`ItemSorting.cs:1036/1047/1132`).
/// Unlike [`def`], which stays the variant-free `ContentSamples` sample the
/// `OriginalRarity` compares need (`Item.cs:358-362`).
#[inline]
fn live_def(kind: u16) -> &'static ItemDef {
    crate::registry::item(kind).unwrap_or_else(|| def(kind))
}

/// `ItemSlot.IsAir` for the port's shape: `type == 0 || stack == 0`.
#[inline]
fn is_empty(s: &ItemSlot) -> bool {
    s.kind == 0 || s.count == 0
}

/// `Item.CanStack` (`Item.cs:49865-49871`): same type AND same prefix.
#[inline]
fn can_stack(a: &ItemSlot, b: &ItemSlot) -> bool {
    a.kind == b.kind && a.prefix == b.prefix
}

/// `ItemSorting.CompareWithPrioritySet` (`ItemSorting.cs:1155-1174`). `kind` is
/// always `>= 0`, so the `typeOne/typeTwo < 0` early-out never fires; the set
/// *value* `< 0` branches are the whole behaviour.
fn compare_with_priority_set(set: &IntSet, ka: u16, kb: u16) -> Ordering {
    let va = set.get(ka);
    let vb = set.get(kb);
    if va >= 0 && vb < 0 {
        return Ordering::Less;
    }
    if va < 0 && vb >= 0 {
        return Ordering::Greater;
    }
    if va < 0 && vb < 0 {
        return Ordering::Equal;
    }
    va.cmp(&vb)
}

/// .NET's `StringComparison.OrdinalIgnoreCase` invariant fold: every UTF-16
/// code unit whose invariant simple upper-case (`char.ToUpperInvariant`, one
/// unit to one unit) differs from itself, as sorted `(lower, upper)` pairs —
/// the behaviour .NET 1.4.6.2 compares with. Surrogates and the unmapped code
/// units (`ß`, `ı`, final `ς`, `ẞ`, ...) are absent and stay unchanged;
/// `U+1F80` folds 1:1 to `U+1F88`.
static ORDINAL_UPPER: [(u16, u16); 973] = [
    (0x0061, 0x0041), (0x0062, 0x0042), (0x0063, 0x0043), (0x0064, 0x0044), (0x0065, 0x0045), (0x0066, 0x0046), (0x0067, 0x0047), (0x0068, 0x0048),
    (0x0069, 0x0049), (0x006A, 0x004A), (0x006B, 0x004B), (0x006C, 0x004C), (0x006D, 0x004D), (0x006E, 0x004E), (0x006F, 0x004F), (0x0070, 0x0050),
    (0x0071, 0x0051), (0x0072, 0x0052), (0x0073, 0x0053), (0x0074, 0x0054), (0x0075, 0x0055), (0x0076, 0x0056), (0x0077, 0x0057), (0x0078, 0x0058),
    (0x0079, 0x0059), (0x007A, 0x005A), (0x00E0, 0x00C0), (0x00E1, 0x00C1), (0x00E2, 0x00C2), (0x00E3, 0x00C3), (0x00E4, 0x00C4), (0x00E5, 0x00C5),
    (0x00E6, 0x00C6), (0x00E7, 0x00C7), (0x00E8, 0x00C8), (0x00E9, 0x00C9), (0x00EA, 0x00CA), (0x00EB, 0x00CB), (0x00EC, 0x00CC), (0x00ED, 0x00CD),
    (0x00EE, 0x00CE), (0x00EF, 0x00CF), (0x00F0, 0x00D0), (0x00F1, 0x00D1), (0x00F2, 0x00D2), (0x00F3, 0x00D3), (0x00F4, 0x00D4), (0x00F5, 0x00D5),
    (0x00F6, 0x00D6), (0x00F8, 0x00D8), (0x00F9, 0x00D9), (0x00FA, 0x00DA), (0x00FB, 0x00DB), (0x00FC, 0x00DC), (0x00FD, 0x00DD), (0x00FE, 0x00DE),
    (0x00FF, 0x0178), (0x0101, 0x0100), (0x0103, 0x0102), (0x0105, 0x0104), (0x0107, 0x0106), (0x0109, 0x0108), (0x010B, 0x010A), (0x010D, 0x010C),
    (0x010F, 0x010E), (0x0111, 0x0110), (0x0113, 0x0112), (0x0115, 0x0114), (0x0117, 0x0116), (0x0119, 0x0118), (0x011B, 0x011A), (0x011D, 0x011C),
    (0x011F, 0x011E), (0x0121, 0x0120), (0x0123, 0x0122), (0x0125, 0x0124), (0x0127, 0x0126), (0x0129, 0x0128), (0x012B, 0x012A), (0x012D, 0x012C),
    (0x012F, 0x012E), (0x0133, 0x0132), (0x0135, 0x0134), (0x0137, 0x0136), (0x013A, 0x0139), (0x013C, 0x013B), (0x013E, 0x013D), (0x0140, 0x013F),
    (0x0142, 0x0141), (0x0144, 0x0143), (0x0146, 0x0145), (0x0148, 0x0147), (0x014B, 0x014A), (0x014D, 0x014C), (0x014F, 0x014E), (0x0151, 0x0150),
    (0x0153, 0x0152), (0x0155, 0x0154), (0x0157, 0x0156), (0x0159, 0x0158), (0x015B, 0x015A), (0x015D, 0x015C), (0x015F, 0x015E), (0x0161, 0x0160),
    (0x0163, 0x0162), (0x0165, 0x0164), (0x0167, 0x0166), (0x0169, 0x0168), (0x016B, 0x016A), (0x016D, 0x016C), (0x016F, 0x016E), (0x0171, 0x0170),
    (0x0173, 0x0172), (0x0175, 0x0174), (0x0177, 0x0176), (0x017A, 0x0179), (0x017C, 0x017B), (0x017E, 0x017D), (0x0180, 0x0243), (0x0183, 0x0182),
    (0x0185, 0x0184), (0x0188, 0x0187), (0x018C, 0x018B), (0x0192, 0x0191), (0x0195, 0x01F6), (0x0199, 0x0198), (0x019A, 0x023D), (0x019E, 0x0220),
    (0x01A1, 0x01A0), (0x01A3, 0x01A2), (0x01A5, 0x01A4), (0x01A8, 0x01A7), (0x01AD, 0x01AC), (0x01B0, 0x01AF), (0x01B4, 0x01B3), (0x01B6, 0x01B5),
    (0x01B9, 0x01B8), (0x01BD, 0x01BC), (0x01BF, 0x01F7), (0x01C6, 0x01C4), (0x01C9, 0x01C7), (0x01CC, 0x01CA), (0x01CE, 0x01CD), (0x01D0, 0x01CF),
    (0x01D2, 0x01D1), (0x01D4, 0x01D3), (0x01D6, 0x01D5), (0x01D8, 0x01D7), (0x01DA, 0x01D9), (0x01DC, 0x01DB), (0x01DD, 0x018E), (0x01DF, 0x01DE),
    (0x01E1, 0x01E0), (0x01E3, 0x01E2), (0x01E5, 0x01E4), (0x01E7, 0x01E6), (0x01E9, 0x01E8), (0x01EB, 0x01EA), (0x01ED, 0x01EC), (0x01EF, 0x01EE),
    (0x01F3, 0x01F1), (0x01F5, 0x01F4), (0x01F9, 0x01F8), (0x01FB, 0x01FA), (0x01FD, 0x01FC), (0x01FF, 0x01FE), (0x0201, 0x0200), (0x0203, 0x0202),
    (0x0205, 0x0204), (0x0207, 0x0206), (0x0209, 0x0208), (0x020B, 0x020A), (0x020D, 0x020C), (0x020F, 0x020E), (0x0211, 0x0210), (0x0213, 0x0212),
    (0x0215, 0x0214), (0x0217, 0x0216), (0x0219, 0x0218), (0x021B, 0x021A), (0x021D, 0x021C), (0x021F, 0x021E), (0x0223, 0x0222), (0x0225, 0x0224),
    (0x0227, 0x0226), (0x0229, 0x0228), (0x022B, 0x022A), (0x022D, 0x022C), (0x022F, 0x022E), (0x0231, 0x0230), (0x0233, 0x0232), (0x023C, 0x023B),
    (0x0242, 0x0241), (0x0247, 0x0246), (0x0249, 0x0248), (0x024B, 0x024A), (0x024D, 0x024C), (0x024F, 0x024E), (0x0250, 0x2C6F), (0x0251, 0x2C6D),
    (0x0253, 0x0181), (0x0254, 0x0186), (0x0256, 0x0189), (0x0257, 0x018A), (0x0259, 0x018F), (0x025B, 0x0190), (0x0260, 0x0193), (0x0263, 0x0194),
    (0x0268, 0x0197), (0x0269, 0x0196), (0x026B, 0x2C62), (0x026F, 0x019C), (0x0271, 0x2C6E), (0x0272, 0x019D), (0x0275, 0x019F), (0x027D, 0x2C64),
    (0x0280, 0x01A6), (0x0283, 0x01A9), (0x0288, 0x01AE), (0x0289, 0x0244), (0x028A, 0x01B1), (0x028B, 0x01B2), (0x028C, 0x0245), (0x0292, 0x01B7),
    (0x0371, 0x0370), (0x0373, 0x0372), (0x0377, 0x0376), (0x037B, 0x03FD), (0x037C, 0x03FE), (0x037D, 0x03FF), (0x03AC, 0x0386), (0x03AD, 0x0388),
    (0x03AE, 0x0389), (0x03AF, 0x038A), (0x03B1, 0x0391), (0x03B2, 0x0392), (0x03B3, 0x0393), (0x03B4, 0x0394), (0x03B5, 0x0395), (0x03B6, 0x0396),
    (0x03B7, 0x0397), (0x03B8, 0x0398), (0x03B9, 0x0399), (0x03BA, 0x039A), (0x03BB, 0x039B), (0x03BC, 0x039C), (0x03BD, 0x039D), (0x03BE, 0x039E),
    (0x03BF, 0x039F), (0x03C0, 0x03A0), (0x03C1, 0x03A1), (0x03C3, 0x03A3), (0x03C4, 0x03A4), (0x03C5, 0x03A5), (0x03C6, 0x03A6), (0x03C7, 0x03A7),
    (0x03C8, 0x03A8), (0x03C9, 0x03A9), (0x03CA, 0x03AA), (0x03CB, 0x03AB), (0x03CC, 0x038C), (0x03CD, 0x038E), (0x03CE, 0x038F), (0x03D7, 0x03CF),
    (0x03D9, 0x03D8), (0x03DB, 0x03DA), (0x03DD, 0x03DC), (0x03DF, 0x03DE), (0x03E1, 0x03E0), (0x03E3, 0x03E2), (0x03E5, 0x03E4), (0x03E7, 0x03E6),
    (0x03E9, 0x03E8), (0x03EB, 0x03EA), (0x03ED, 0x03EC), (0x03EF, 0x03EE), (0x03F2, 0x03F9), (0x03F8, 0x03F7), (0x03FB, 0x03FA), (0x0430, 0x0410),
    (0x0431, 0x0411), (0x0432, 0x0412), (0x0433, 0x0413), (0x0434, 0x0414), (0x0435, 0x0415), (0x0436, 0x0416), (0x0437, 0x0417), (0x0438, 0x0418),
    (0x0439, 0x0419), (0x043A, 0x041A), (0x043B, 0x041B), (0x043C, 0x041C), (0x043D, 0x041D), (0x043E, 0x041E), (0x043F, 0x041F), (0x0440, 0x0420),
    (0x0441, 0x0421), (0x0442, 0x0422), (0x0443, 0x0423), (0x0444, 0x0424), (0x0445, 0x0425), (0x0446, 0x0426), (0x0447, 0x0427), (0x0448, 0x0428),
    (0x0449, 0x0429), (0x044A, 0x042A), (0x044B, 0x042B), (0x044C, 0x042C), (0x044D, 0x042D), (0x044E, 0x042E), (0x044F, 0x042F), (0x0450, 0x0400),
    (0x0451, 0x0401), (0x0452, 0x0402), (0x0453, 0x0403), (0x0454, 0x0404), (0x0455, 0x0405), (0x0456, 0x0406), (0x0457, 0x0407), (0x0458, 0x0408),
    (0x0459, 0x0409), (0x045A, 0x040A), (0x045B, 0x040B), (0x045C, 0x040C), (0x045D, 0x040D), (0x045E, 0x040E), (0x045F, 0x040F), (0x0461, 0x0460),
    (0x0463, 0x0462), (0x0465, 0x0464), (0x0467, 0x0466), (0x0469, 0x0468), (0x046B, 0x046A), (0x046D, 0x046C), (0x046F, 0x046E), (0x0471, 0x0470),
    (0x0473, 0x0472), (0x0475, 0x0474), (0x0477, 0x0476), (0x0479, 0x0478), (0x047B, 0x047A), (0x047D, 0x047C), (0x047F, 0x047E), (0x0481, 0x0480),
    (0x048B, 0x048A), (0x048D, 0x048C), (0x048F, 0x048E), (0x0491, 0x0490), (0x0493, 0x0492), (0x0495, 0x0494), (0x0497, 0x0496), (0x0499, 0x0498),
    (0x049B, 0x049A), (0x049D, 0x049C), (0x049F, 0x049E), (0x04A1, 0x04A0), (0x04A3, 0x04A2), (0x04A5, 0x04A4), (0x04A7, 0x04A6), (0x04A9, 0x04A8),
    (0x04AB, 0x04AA), (0x04AD, 0x04AC), (0x04AF, 0x04AE), (0x04B1, 0x04B0), (0x04B3, 0x04B2), (0x04B5, 0x04B4), (0x04B7, 0x04B6), (0x04B9, 0x04B8),
    (0x04BB, 0x04BA), (0x04BD, 0x04BC), (0x04BF, 0x04BE), (0x04C2, 0x04C1), (0x04C4, 0x04C3), (0x04C6, 0x04C5), (0x04C8, 0x04C7), (0x04CA, 0x04C9),
    (0x04CC, 0x04CB), (0x04CE, 0x04CD), (0x04CF, 0x04C0), (0x04D1, 0x04D0), (0x04D3, 0x04D2), (0x04D5, 0x04D4), (0x04D7, 0x04D6), (0x04D9, 0x04D8),
    (0x04DB, 0x04DA), (0x04DD, 0x04DC), (0x04DF, 0x04DE), (0x04E1, 0x04E0), (0x04E3, 0x04E2), (0x04E5, 0x04E4), (0x04E7, 0x04E6), (0x04E9, 0x04E8),
    (0x04EB, 0x04EA), (0x04ED, 0x04EC), (0x04EF, 0x04EE), (0x04F1, 0x04F0), (0x04F3, 0x04F2), (0x04F5, 0x04F4), (0x04F7, 0x04F6), (0x04F9, 0x04F8),
    (0x04FB, 0x04FA), (0x04FD, 0x04FC), (0x04FF, 0x04FE), (0x0501, 0x0500), (0x0503, 0x0502), (0x0505, 0x0504), (0x0507, 0x0506), (0x0509, 0x0508),
    (0x050B, 0x050A), (0x050D, 0x050C), (0x050F, 0x050E), (0x0511, 0x0510), (0x0513, 0x0512), (0x0515, 0x0514), (0x0517, 0x0516), (0x0519, 0x0518),
    (0x051B, 0x051A), (0x051D, 0x051C), (0x051F, 0x051E), (0x0521, 0x0520), (0x0523, 0x0522), (0x0561, 0x0531), (0x0562, 0x0532), (0x0563, 0x0533),
    (0x0564, 0x0534), (0x0565, 0x0535), (0x0566, 0x0536), (0x0567, 0x0537), (0x0568, 0x0538), (0x0569, 0x0539), (0x056A, 0x053A), (0x056B, 0x053B),
    (0x056C, 0x053C), (0x056D, 0x053D), (0x056E, 0x053E), (0x056F, 0x053F), (0x0570, 0x0540), (0x0571, 0x0541), (0x0572, 0x0542), (0x0573, 0x0543),
    (0x0574, 0x0544), (0x0575, 0x0545), (0x0576, 0x0546), (0x0577, 0x0547), (0x0578, 0x0548), (0x0579, 0x0549), (0x057A, 0x054A), (0x057B, 0x054B),
    (0x057C, 0x054C), (0x057D, 0x054D), (0x057E, 0x054E), (0x057F, 0x054F), (0x0580, 0x0550), (0x0581, 0x0551), (0x0582, 0x0552), (0x0583, 0x0553),
    (0x0584, 0x0554), (0x0585, 0x0555), (0x0586, 0x0556), (0x1D79, 0xA77D), (0x1D7D, 0x2C63), (0x1E01, 0x1E00), (0x1E03, 0x1E02), (0x1E05, 0x1E04),
    (0x1E07, 0x1E06), (0x1E09, 0x1E08), (0x1E0B, 0x1E0A), (0x1E0D, 0x1E0C), (0x1E0F, 0x1E0E), (0x1E11, 0x1E10), (0x1E13, 0x1E12), (0x1E15, 0x1E14),
    (0x1E17, 0x1E16), (0x1E19, 0x1E18), (0x1E1B, 0x1E1A), (0x1E1D, 0x1E1C), (0x1E1F, 0x1E1E), (0x1E21, 0x1E20), (0x1E23, 0x1E22), (0x1E25, 0x1E24),
    (0x1E27, 0x1E26), (0x1E29, 0x1E28), (0x1E2B, 0x1E2A), (0x1E2D, 0x1E2C), (0x1E2F, 0x1E2E), (0x1E31, 0x1E30), (0x1E33, 0x1E32), (0x1E35, 0x1E34),
    (0x1E37, 0x1E36), (0x1E39, 0x1E38), (0x1E3B, 0x1E3A), (0x1E3D, 0x1E3C), (0x1E3F, 0x1E3E), (0x1E41, 0x1E40), (0x1E43, 0x1E42), (0x1E45, 0x1E44),
    (0x1E47, 0x1E46), (0x1E49, 0x1E48), (0x1E4B, 0x1E4A), (0x1E4D, 0x1E4C), (0x1E4F, 0x1E4E), (0x1E51, 0x1E50), (0x1E53, 0x1E52), (0x1E55, 0x1E54),
    (0x1E57, 0x1E56), (0x1E59, 0x1E58), (0x1E5B, 0x1E5A), (0x1E5D, 0x1E5C), (0x1E5F, 0x1E5E), (0x1E61, 0x1E60), (0x1E63, 0x1E62), (0x1E65, 0x1E64),
    (0x1E67, 0x1E66), (0x1E69, 0x1E68), (0x1E6B, 0x1E6A), (0x1E6D, 0x1E6C), (0x1E6F, 0x1E6E), (0x1E71, 0x1E70), (0x1E73, 0x1E72), (0x1E75, 0x1E74),
    (0x1E77, 0x1E76), (0x1E79, 0x1E78), (0x1E7B, 0x1E7A), (0x1E7D, 0x1E7C), (0x1E7F, 0x1E7E), (0x1E81, 0x1E80), (0x1E83, 0x1E82), (0x1E85, 0x1E84),
    (0x1E87, 0x1E86), (0x1E89, 0x1E88), (0x1E8B, 0x1E8A), (0x1E8D, 0x1E8C), (0x1E8F, 0x1E8E), (0x1E91, 0x1E90), (0x1E93, 0x1E92), (0x1E95, 0x1E94),
    (0x1EA1, 0x1EA0), (0x1EA3, 0x1EA2), (0x1EA5, 0x1EA4), (0x1EA7, 0x1EA6), (0x1EA9, 0x1EA8), (0x1EAB, 0x1EAA), (0x1EAD, 0x1EAC), (0x1EAF, 0x1EAE),
    (0x1EB1, 0x1EB0), (0x1EB3, 0x1EB2), (0x1EB5, 0x1EB4), (0x1EB7, 0x1EB6), (0x1EB9, 0x1EB8), (0x1EBB, 0x1EBA), (0x1EBD, 0x1EBC), (0x1EBF, 0x1EBE),
    (0x1EC1, 0x1EC0), (0x1EC3, 0x1EC2), (0x1EC5, 0x1EC4), (0x1EC7, 0x1EC6), (0x1EC9, 0x1EC8), (0x1ECB, 0x1ECA), (0x1ECD, 0x1ECC), (0x1ECF, 0x1ECE),
    (0x1ED1, 0x1ED0), (0x1ED3, 0x1ED2), (0x1ED5, 0x1ED4), (0x1ED7, 0x1ED6), (0x1ED9, 0x1ED8), (0x1EDB, 0x1EDA), (0x1EDD, 0x1EDC), (0x1EDF, 0x1EDE),
    (0x1EE1, 0x1EE0), (0x1EE3, 0x1EE2), (0x1EE5, 0x1EE4), (0x1EE7, 0x1EE6), (0x1EE9, 0x1EE8), (0x1EEB, 0x1EEA), (0x1EED, 0x1EEC), (0x1EEF, 0x1EEE),
    (0x1EF1, 0x1EF0), (0x1EF3, 0x1EF2), (0x1EF5, 0x1EF4), (0x1EF7, 0x1EF6), (0x1EF9, 0x1EF8), (0x1EFB, 0x1EFA), (0x1EFD, 0x1EFC), (0x1EFF, 0x1EFE),
    (0x1F00, 0x1F08), (0x1F01, 0x1F09), (0x1F02, 0x1F0A), (0x1F03, 0x1F0B), (0x1F04, 0x1F0C), (0x1F05, 0x1F0D), (0x1F06, 0x1F0E), (0x1F07, 0x1F0F),
    (0x1F10, 0x1F18), (0x1F11, 0x1F19), (0x1F12, 0x1F1A), (0x1F13, 0x1F1B), (0x1F14, 0x1F1C), (0x1F15, 0x1F1D), (0x1F20, 0x1F28), (0x1F21, 0x1F29),
    (0x1F22, 0x1F2A), (0x1F23, 0x1F2B), (0x1F24, 0x1F2C), (0x1F25, 0x1F2D), (0x1F26, 0x1F2E), (0x1F27, 0x1F2F), (0x1F30, 0x1F38), (0x1F31, 0x1F39),
    (0x1F32, 0x1F3A), (0x1F33, 0x1F3B), (0x1F34, 0x1F3C), (0x1F35, 0x1F3D), (0x1F36, 0x1F3E), (0x1F37, 0x1F3F), (0x1F40, 0x1F48), (0x1F41, 0x1F49),
    (0x1F42, 0x1F4A), (0x1F43, 0x1F4B), (0x1F44, 0x1F4C), (0x1F45, 0x1F4D), (0x1F51, 0x1F59), (0x1F53, 0x1F5B), (0x1F55, 0x1F5D), (0x1F57, 0x1F5F),
    (0x1F60, 0x1F68), (0x1F61, 0x1F69), (0x1F62, 0x1F6A), (0x1F63, 0x1F6B), (0x1F64, 0x1F6C), (0x1F65, 0x1F6D), (0x1F66, 0x1F6E), (0x1F67, 0x1F6F),
    (0x1F70, 0x1FBA), (0x1F71, 0x1FBB), (0x1F72, 0x1FC8), (0x1F73, 0x1FC9), (0x1F74, 0x1FCA), (0x1F75, 0x1FCB), (0x1F76, 0x1FDA), (0x1F77, 0x1FDB),
    (0x1F78, 0x1FF8), (0x1F79, 0x1FF9), (0x1F7A, 0x1FEA), (0x1F7B, 0x1FEB), (0x1F7C, 0x1FFA), (0x1F7D, 0x1FFB), (0x1F80, 0x1F88), (0x1F81, 0x1F89),
    (0x1F82, 0x1F8A), (0x1F83, 0x1F8B), (0x1F84, 0x1F8C), (0x1F85, 0x1F8D), (0x1F86, 0x1F8E), (0x1F87, 0x1F8F), (0x1F90, 0x1F98), (0x1F91, 0x1F99),
    (0x1F92, 0x1F9A), (0x1F93, 0x1F9B), (0x1F94, 0x1F9C), (0x1F95, 0x1F9D), (0x1F96, 0x1F9E), (0x1F97, 0x1F9F), (0x1FA0, 0x1FA8), (0x1FA1, 0x1FA9),
    (0x1FA2, 0x1FAA), (0x1FA3, 0x1FAB), (0x1FA4, 0x1FAC), (0x1FA5, 0x1FAD), (0x1FA6, 0x1FAE), (0x1FA7, 0x1FAF), (0x1FB0, 0x1FB8), (0x1FB1, 0x1FB9),
    (0x1FB3, 0x1FBC), (0x1FC3, 0x1FCC), (0x1FD0, 0x1FD8), (0x1FD1, 0x1FD9), (0x1FE0, 0x1FE8), (0x1FE1, 0x1FE9), (0x1FE5, 0x1FEC), (0x1FF3, 0x1FFC),
    (0x214E, 0x2132), (0x2170, 0x2160), (0x2171, 0x2161), (0x2172, 0x2162), (0x2173, 0x2163), (0x2174, 0x2164), (0x2175, 0x2165), (0x2176, 0x2166),
    (0x2177, 0x2167), (0x2178, 0x2168), (0x2179, 0x2169), (0x217A, 0x216A), (0x217B, 0x216B), (0x217C, 0x216C), (0x217D, 0x216D), (0x217E, 0x216E),
    (0x217F, 0x216F), (0x2184, 0x2183), (0x24D0, 0x24B6), (0x24D1, 0x24B7), (0x24D2, 0x24B8), (0x24D3, 0x24B9), (0x24D4, 0x24BA), (0x24D5, 0x24BB),
    (0x24D6, 0x24BC), (0x24D7, 0x24BD), (0x24D8, 0x24BE), (0x24D9, 0x24BF), (0x24DA, 0x24C0), (0x24DB, 0x24C1), (0x24DC, 0x24C2), (0x24DD, 0x24C3),
    (0x24DE, 0x24C4), (0x24DF, 0x24C5), (0x24E0, 0x24C6), (0x24E1, 0x24C7), (0x24E2, 0x24C8), (0x24E3, 0x24C9), (0x24E4, 0x24CA), (0x24E5, 0x24CB),
    (0x24E6, 0x24CC), (0x24E7, 0x24CD), (0x24E8, 0x24CE), (0x24E9, 0x24CF), (0x2C30, 0x2C00), (0x2C31, 0x2C01), (0x2C32, 0x2C02), (0x2C33, 0x2C03),
    (0x2C34, 0x2C04), (0x2C35, 0x2C05), (0x2C36, 0x2C06), (0x2C37, 0x2C07), (0x2C38, 0x2C08), (0x2C39, 0x2C09), (0x2C3A, 0x2C0A), (0x2C3B, 0x2C0B),
    (0x2C3C, 0x2C0C), (0x2C3D, 0x2C0D), (0x2C3E, 0x2C0E), (0x2C3F, 0x2C0F), (0x2C40, 0x2C10), (0x2C41, 0x2C11), (0x2C42, 0x2C12), (0x2C43, 0x2C13),
    (0x2C44, 0x2C14), (0x2C45, 0x2C15), (0x2C46, 0x2C16), (0x2C47, 0x2C17), (0x2C48, 0x2C18), (0x2C49, 0x2C19), (0x2C4A, 0x2C1A), (0x2C4B, 0x2C1B),
    (0x2C4C, 0x2C1C), (0x2C4D, 0x2C1D), (0x2C4E, 0x2C1E), (0x2C4F, 0x2C1F), (0x2C50, 0x2C20), (0x2C51, 0x2C21), (0x2C52, 0x2C22), (0x2C53, 0x2C23),
    (0x2C54, 0x2C24), (0x2C55, 0x2C25), (0x2C56, 0x2C26), (0x2C57, 0x2C27), (0x2C58, 0x2C28), (0x2C59, 0x2C29), (0x2C5A, 0x2C2A), (0x2C5B, 0x2C2B),
    (0x2C5C, 0x2C2C), (0x2C5D, 0x2C2D), (0x2C5E, 0x2C2E), (0x2C61, 0x2C60), (0x2C65, 0x023A), (0x2C66, 0x023E), (0x2C68, 0x2C67), (0x2C6A, 0x2C69),
    (0x2C6C, 0x2C6B), (0x2C73, 0x2C72), (0x2C76, 0x2C75), (0x2C81, 0x2C80), (0x2C83, 0x2C82), (0x2C85, 0x2C84), (0x2C87, 0x2C86), (0x2C89, 0x2C88),
    (0x2C8B, 0x2C8A), (0x2C8D, 0x2C8C), (0x2C8F, 0x2C8E), (0x2C91, 0x2C90), (0x2C93, 0x2C92), (0x2C95, 0x2C94), (0x2C97, 0x2C96), (0x2C99, 0x2C98),
    (0x2C9B, 0x2C9A), (0x2C9D, 0x2C9C), (0x2C9F, 0x2C9E), (0x2CA1, 0x2CA0), (0x2CA3, 0x2CA2), (0x2CA5, 0x2CA4), (0x2CA7, 0x2CA6), (0x2CA9, 0x2CA8),
    (0x2CAB, 0x2CAA), (0x2CAD, 0x2CAC), (0x2CAF, 0x2CAE), (0x2CB1, 0x2CB0), (0x2CB3, 0x2CB2), (0x2CB5, 0x2CB4), (0x2CB7, 0x2CB6), (0x2CB9, 0x2CB8),
    (0x2CBB, 0x2CBA), (0x2CBD, 0x2CBC), (0x2CBF, 0x2CBE), (0x2CC1, 0x2CC0), (0x2CC3, 0x2CC2), (0x2CC5, 0x2CC4), (0x2CC7, 0x2CC6), (0x2CC9, 0x2CC8),
    (0x2CCB, 0x2CCA), (0x2CCD, 0x2CCC), (0x2CCF, 0x2CCE), (0x2CD1, 0x2CD0), (0x2CD3, 0x2CD2), (0x2CD5, 0x2CD4), (0x2CD7, 0x2CD6), (0x2CD9, 0x2CD8),
    (0x2CDB, 0x2CDA), (0x2CDD, 0x2CDC), (0x2CDF, 0x2CDE), (0x2CE1, 0x2CE0), (0x2CE3, 0x2CE2), (0x2D00, 0x10A0), (0x2D01, 0x10A1), (0x2D02, 0x10A2),
    (0x2D03, 0x10A3), (0x2D04, 0x10A4), (0x2D05, 0x10A5), (0x2D06, 0x10A6), (0x2D07, 0x10A7), (0x2D08, 0x10A8), (0x2D09, 0x10A9), (0x2D0A, 0x10AA),
    (0x2D0B, 0x10AB), (0x2D0C, 0x10AC), (0x2D0D, 0x10AD), (0x2D0E, 0x10AE), (0x2D0F, 0x10AF), (0x2D10, 0x10B0), (0x2D11, 0x10B1), (0x2D12, 0x10B2),
    (0x2D13, 0x10B3), (0x2D14, 0x10B4), (0x2D15, 0x10B5), (0x2D16, 0x10B6), (0x2D17, 0x10B7), (0x2D18, 0x10B8), (0x2D19, 0x10B9), (0x2D1A, 0x10BA),
    (0x2D1B, 0x10BB), (0x2D1C, 0x10BC), (0x2D1D, 0x10BD), (0x2D1E, 0x10BE), (0x2D1F, 0x10BF), (0x2D20, 0x10C0), (0x2D21, 0x10C1), (0x2D22, 0x10C2),
    (0x2D23, 0x10C3), (0x2D24, 0x10C4), (0x2D25, 0x10C5), (0xA641, 0xA640), (0xA643, 0xA642), (0xA645, 0xA644), (0xA647, 0xA646), (0xA649, 0xA648),
    (0xA64B, 0xA64A), (0xA64D, 0xA64C), (0xA64F, 0xA64E), (0xA651, 0xA650), (0xA653, 0xA652), (0xA655, 0xA654), (0xA657, 0xA656), (0xA659, 0xA658),
    (0xA65B, 0xA65A), (0xA65D, 0xA65C), (0xA65F, 0xA65E), (0xA663, 0xA662), (0xA665, 0xA664), (0xA667, 0xA666), (0xA669, 0xA668), (0xA66B, 0xA66A),
    (0xA66D, 0xA66C), (0xA681, 0xA680), (0xA683, 0xA682), (0xA685, 0xA684), (0xA687, 0xA686), (0xA689, 0xA688), (0xA68B, 0xA68A), (0xA68D, 0xA68C),
    (0xA68F, 0xA68E), (0xA691, 0xA690), (0xA693, 0xA692), (0xA695, 0xA694), (0xA697, 0xA696), (0xA723, 0xA722), (0xA725, 0xA724), (0xA727, 0xA726),
    (0xA729, 0xA728), (0xA72B, 0xA72A), (0xA72D, 0xA72C), (0xA72F, 0xA72E), (0xA733, 0xA732), (0xA735, 0xA734), (0xA737, 0xA736), (0xA739, 0xA738),
    (0xA73B, 0xA73A), (0xA73D, 0xA73C), (0xA73F, 0xA73E), (0xA741, 0xA740), (0xA743, 0xA742), (0xA745, 0xA744), (0xA747, 0xA746), (0xA749, 0xA748),
    (0xA74B, 0xA74A), (0xA74D, 0xA74C), (0xA74F, 0xA74E), (0xA751, 0xA750), (0xA753, 0xA752), (0xA755, 0xA754), (0xA757, 0xA756), (0xA759, 0xA758),
    (0xA75B, 0xA75A), (0xA75D, 0xA75C), (0xA75F, 0xA75E), (0xA761, 0xA760), (0xA763, 0xA762), (0xA765, 0xA764), (0xA767, 0xA766), (0xA769, 0xA768),
    (0xA76B, 0xA76A), (0xA76D, 0xA76C), (0xA76F, 0xA76E), (0xA77A, 0xA779), (0xA77C, 0xA77B), (0xA77F, 0xA77E), (0xA781, 0xA780), (0xA783, 0xA782),
    (0xA785, 0xA784), (0xA787, 0xA786), (0xA78C, 0xA78B), (0xFF41, 0xFF21), (0xFF42, 0xFF22), (0xFF43, 0xFF23), (0xFF44, 0xFF24), (0xFF45, 0xFF25),
    (0xFF46, 0xFF26), (0xFF47, 0xFF27), (0xFF48, 0xFF28), (0xFF49, 0xFF29), (0xFF4A, 0xFF2A), (0xFF4B, 0xFF2B), (0xFF4C, 0xFF2C), (0xFF4D, 0xFF2D),
    (0xFF4E, 0xFF2E), (0xFF4F, 0xFF2F), (0xFF50, 0xFF30), (0xFF51, 0xFF31), (0xFF52, 0xFF32), (0xFF53, 0xFF33), (0xFF54, 0xFF34), (0xFF55, 0xFF35),
    (0xFF56, 0xFF36), (0xFF57, 0xFF37), (0xFF58, 0xFF38), (0xFF59, 0xFF39), (0xFF5A, 0xFF3A),
];

/// `string.Compare(..., StringComparison.OrdinalIgnoreCase)`'s key: invariant
/// simple upper-case folding over UTF-16 code units, compared ordinally
/// (code-unit order). Surrogate pairs are two code units and are not folded,
/// as .NET leaves them; the active culture is not consulted for the fold even
/// though the names come from it: Cyrillic `ё` (U+0451) folds to `Ё` (U+0401)
/// and sorts before `я`/`Я` (U+042F), as C# does.
fn ordinal_ignore_case_units(s: &str) -> Vec<u16> {
    s.encode_utf16()
        .map(|u| {
            ORDINAL_UPPER
                .binary_search_by_key(&u, |&(lower, _)| lower)
                .map_or(u, |i| ORDINAL_UPPER[i].1)
        })
        .collect()
}

/// `string.Compare(inv[x].Name, inv[y].Name, OrdinalIgnoreCase)`
/// (`ItemSorting.cs:1068`, `:1088`, `:1111`) — ordinal, case-insensitive over
/// UTF-16 code units; `Item.Name` is `Lang.GetItemNameValue(type)`
/// (`Item.cs:331`), i.e. the active culture's localized name (not only ASCII).
fn cmp_name(a: &ItemSlot, b: &ItemSlot) -> Ordering {
    ordinal_ignore_case_units(&lang::item_name(a.kind))
        .cmp(&ordinal_ignore_case_units(&lang::item_name(b.kind)))
}

/// One sorting layer: `ItemSortingLayer` (`ItemSorting.cs:11-35`) — a name, the
/// `Where` filter, and the `SortIndicesStable` comparison.
struct Layer {
    name: &'static str,
    /// `itemsToSort.Where(...)` (`ItemSorting.cs:41` etc.) — the filter, on a
    /// single slot (the sort reads only per-item fields, never the vector).
    filter: fn(&ItemSlot) -> bool,
    /// The `Comparison<int>` passed to `SortIndicesStable` (`:47` etc.). The
    /// stable-sort index tie-break (`:1142-1153`) is added by [`sort_indices_stable`].
    compare: fn(&ItemSlot, &ItemSlot) -> Ordering,
}

macro_rules! rarity_desc {
    () => {
        |a: &ItemSlot, b: &ItemSlot| def(b.kind).rare.cmp(&def(a.kind).rare)
    };
}

/// `ItemSorting.LayerCount` (`ItemSorting.cs:1270`, `_layerCount = list.Count`
/// `:1338`): the 52 setup layers — the quick-stack `DestinationHelper`'s
/// `categoryScores` array length (`QuickStacking.cs:32`).
pub const SETUP_LAYER_COUNT: usize = 52;

/// The 52 layers in `SetupWhiteLists` order (`ItemSorting.cs:1278-1329`) — the
/// order `Validate`'s whitelists and [`layer_of_table`] are built in. The live
/// `Sort` reorders only the four weapon layers (see [`sort_order`]).
static SETUP_LAYERS: [Layer; 52] = [
    // 0 — Weapons - Melee (`:39-58`)
    Layer {
        name: "Weapons - Melee",
        filter: |s| {
            let d = def(s.kind);
            d.damage > 0
                && !d.consumable
                && d.ammo == 0
                && d.melee
                && d.pick < 1
                && d.hammer < 1
                && d.axe < 1
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 1 — Weapons - Ranged (`:59-82`)
    Layer {
        name: "Weapons - Ranged",
        filter: |s| {
            let d = def(s.kind);
            (d.damage > 0 && !d.consumable && d.ammo == 0 && d.ranged)
                || SORTING_PRIORITY_WEAPONS_RANGED.get(s.kind) > -1
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            compare_with_priority_set(&SORTING_PRIORITY_WEAPONS_RANGED, a.kind, b.kind)
                .then(db.rare.cmp(&da.rare))
                .then(db.damage.cmp(&da.damage))
        },
    },
    // 2 — Weapons - Magic (`:83-102`)
    Layer {
        name: "Weapons - Magic",
        filter: |s| {
            let d = def(s.kind);
            d.damage > 0 && !d.consumable && d.ammo == 0 && d.magic
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 3 — Weapons - Minions (`:103-122`)
    Layer {
        name: "Weapons - Minions",
        filter: |s| {
            let d = def(s.kind);
            d.damage > 0 && !d.consumable && d.summon
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 4 — Weapons - Assorted (`:123-142`)
    Layer {
        name: "Weapons - Assorted",
        filter: |s| {
            let d = def(s.kind);
            d.damage > 0 && d.ammo == 0 && d.pick == 0 && d.axe == 0 && d.hammer == 0
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 5 — Weapons - Ammo (`:143-162`)
    Layer {
        name: "Weapons - Ammo",
        filter: |s| {
            let d = def(s.kind);
            d.ammo > 0 && d.damage > 0
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 6 — Tools - Picksaws (`:163-174`)
    Layer {
        name: "Tools - Picksaws",
        filter: |s| {
            let d = def(s.kind);
            d.pick > 0 && d.axe > 0
        },
        compare: |a, b| def(a.kind).pick.cmp(&def(b.kind).pick),
    },
    // 7 — Tools - Hamaxes (`:175-186`)
    Layer {
        name: "Tools - Hamaxes",
        filter: |s| {
            let d = def(s.kind);
            d.hammer > 0 && d.axe > 0
        },
        compare: |a, b| def(a.kind).axe.cmp(&def(b.kind).axe),
    },
    // 8 — Tools - Pickaxes (`:187-198`)
    Layer {
        name: "Tools - Pickaxes",
        filter: |s| def(s.kind).pick > 0,
        compare: |a, b| def(a.kind).pick.cmp(&def(b.kind).pick),
    },
    // 9 — Tools - Axes (`:199-210`)
    Layer {
        name: "Tools - Axes",
        filter: |s| def(s.kind).axe > 0,
        compare: |a, b| def(a.kind).axe.cmp(&def(b.kind).axe),
    },
    // 10 — Tools - Hammers (`:211-222`)
    Layer {
        name: "Tools - Hammers",
        filter: |s| def(s.kind).hammer > 0,
        compare: |a, b| def(a.kind).hammer.cmp(&def(b.kind).hammer),
    },
    // 11 — Tools - Terraforming (`:223-242`)
    Layer {
        name: "Tools - Terraforming",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TERRAFORMING.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TERRAFORMING
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TERRAFORMING.get(b.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 12 — Tools - Fishing (`:243-289`)
    Layer {
        name: "Tools - Fishing",
        filter: |s| {
            let d = def(s.kind);
            d.fishing_pole > 0
                || d.bait > 0
                || d.quest_item
                || (s.kind > 0
                    && (IS_FISHING_CRATE.get(s.kind)
                        || IS_BASIC_FISH.get(s.kind)
                        || SORTING_PRIORITY_TOOLS_FISHING.get(s.kind) > -1))
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            let mut ord =
                compare_with_priority_set(&SORTING_PRIORITY_TOOLS_FISHING, a.kind, b.kind);
            if ord == Ordering::Equal {
                ord = db.fishing_pole.cmp(&da.fishing_pole);
            }
            if ord == Ordering::Equal {
                ord = db.bait.cmp(&da.bait);
            }
            if ord == Ordering::Equal {
                ord = db.quest_item.cmp(&da.quest_item);
            }
            if ord == Ordering::Equal && b.kind > 0 && a.kind > 0 {
                if ord == Ordering::Equal {
                    ord = IS_FISHING_CRATE
                        .get(b.kind)
                        .cmp(&IS_FISHING_CRATE.get(a.kind));
                }
                if ord == Ordering::Equal {
                    ord = IS_BASIC_FISH.get(b.kind).cmp(&IS_BASIC_FISH.get(a.kind));
                }
            }
            if ord == Ordering::Equal {
                ord = db.rare.cmp(&da.rare);
            }
            if ord == Ordering::Equal {
                ord = b.count.cmp(&a.count);
            }
            ord
        },
    },
    // 13 — Tools - Golf (`:290-313`)
    Layer {
        name: "Tools - Golf",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TOOLS_GOLF.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TOOLS_GOLF
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TOOLS_GOLF.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 14 — Tools - Instruments (`:314-337`)
    Layer {
        name: "Tools - Instruments",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TOOLS_INSTRUMENTS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TOOLS_INSTRUMENTS
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TOOLS_INSTRUMENTS.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 15 — Tools - Keys (`:338-361`)
    Layer {
        name: "Tools - Keys",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TOOLS_KEYS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TOOLS_KEYS
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TOOLS_KEYS.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 16 — Tools - Kites (`:362-385`)
    Layer {
        name: "Tools - Kites",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TOOLS_KITES.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TOOLS_KITES
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TOOLS_KITES.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 17 — Weapons - Ammo Leftovers (`:386-405`)
    Layer {
        name: "Weapons - Ammo Leftovers",
        filter: |s| {
            let d = def(s.kind);
            d.ammo > 0
                && (s.kind as usize) < ITEM_COUNT
                && !IS_FOOD.get(s.kind)
                && SORTING_PRIORITY_MISC_ACORNS.get(s.kind) == -1
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(db.damage.cmp(&da.damage))
        },
    },
    // 18 — Tools - Misc (`:406-429`)
    Layer {
        name: "Tools - Misc",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_TOOLS_MISC.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_TOOLS_MISC
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_TOOLS_MISC.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 19 — Armor - Combat (`:430-453`)
    Layer {
        name: "Armor - Combat",
        filter: |s| {
            let d = def(s.kind);
            (d.body_slot >= 0 || d.head_slot >= 0 || d.leg_slot >= 0) && !d.vanity
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare
                .cmp(&da.rare)
                .then(db.defense.cmp(&da.defense))
                .then(a.kind.cmp(&b.kind))
        },
    },
    // 20 — Armor - Vanity (`:454-473`)
    Layer {
        name: "Armor - Vanity",
        filter: |s| {
            let d = def(s.kind);
            (d.body_slot >= 0 || d.head_slot >= 0 || d.leg_slot >= 0) && d.vanity
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 21 — Armor - Accessories (`:474-501`)
    Layer {
        name: "Armor - Accessories",
        filter: |s| def(s.kind).accessory,
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            da.vanity
                .cmp(&db.vanity)
                .then(db.rare.cmp(&da.rare))
                .then(db.defense.cmp(&da.defense))
                .then(a.kind.cmp(&b.kind))
        },
    },
    // 22 — Equip - Grapple (`:502-521`)
    Layer {
        name: "Equip - Grapple",
        filter: |s| {
            // `Main.projHook` is the `Projectile.aiStyle == 7` set
            // (`Main.cs:6905-6907`); read the aiStyle-7 predicate, not the
            // stale hand table (a13-equip-01-1).
            is_hook_projectile(def(s.kind).projectile.unwrap_or(0) as i32)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 23 — Equip - Mount (`:522-541`)
    Layer {
        name: "Equip - Mount",
        filter: |s| {
            let d = def(s.kind);
            d.mount_type != -1 && !MOUNT_CART.get(d.mount_type as u16)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 24 — Equip - Cart (`:542-561`)
    Layer {
        name: "Equip - Cart",
        filter: |s| {
            let d = def(s.kind);
            d.mount_type != -1 && MOUNT_CART.get(d.mount_type as u16)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 25 — Equip - Light Pet (`:562-581`)
    Layer {
        name: "Equip - Light Pet",
        filter: |s| {
            let d = def(s.kind);
            d.buff_type > 0 && buffs::is_light_pet(d.buff_type)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 26 — Equip - Vanity Pet (`:582-601`)
    Layer {
        name: "Equip - Vanity Pet",
        filter: |s| {
            let d = def(s.kind);
            d.buff_type > 0 && buffs::is_vanity_pet(d.buff_type)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare.cmp(&da.rare).then(a.kind.cmp(&b.kind))
        },
    },
    // 27 — Potions - Dyes (`:730-757`)
    Layer {
        name: "Potions - Dyes",
        filter: |s| {
            let d = def(s.kind);
            d.dye > 0
                || ((s.kind as usize) < ITEM_COUNT
                    && SORTING_PRIORITY_POTIONS_DYE_MATERIAL.get(s.kind) > -1)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare
                .cmp(&da.rare)
                .then(db.dye.cmp(&da.dye))
                .then(compare_with_priority_set(
                    &SORTING_PRIORITY_POTIONS_DYE_MATERIAL,
                    a.kind,
                    b.kind,
                ))
                .then(b.count.cmp(&a.count))
        },
    },
    // 28 — Potions - Hair Dyes (`:758-781`)
    Layer {
        name: "Potions - Hair Dyes",
        filter: |s| def(s.kind).hair_dye >= 0,
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.rare
                .cmp(&da.rare)
                .then(db.hair_dye.cmp(&da.hair_dye))
                .then(b.count.cmp(&a.count))
        },
    },
    // 29 — Potions - Life (`:602-621`)
    Layer {
        name: "Potions - Life",
        filter: |s| {
            let d = def(s.kind);
            d.consumable && d.heal_life > 0 && d.heal_mana < 1 && s.kind != 5
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.heal_life.cmp(&da.heal_life).then(b.count.cmp(&a.count))
        },
    },
    // 30 — Potions - Just The Mushroom (`:622-633`)
    Layer {
        name: "Potions - Just The Mushroom",
        filter: |s| s.kind == 5,
        compare: |a, b| b.count.cmp(&a.count),
    },
    // 31 — Potions - Mana (`:634-653`)
    Layer {
        name: "Potions - Mana",
        filter: |s| {
            let d = def(s.kind);
            d.consumable && d.heal_life < 1 && d.heal_mana > 0
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.heal_mana.cmp(&da.heal_mana).then(b.count.cmp(&a.count))
        },
    },
    // 32 — Potions - Elixirs (`:654-673`)
    Layer {
        name: "Potions - Elixirs",
        filter: |s| {
            let d = def(s.kind);
            d.consumable && d.heal_life > 0 && d.heal_mana > 0
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            db.heal_life.cmp(&da.heal_life).then(b.count.cmp(&a.count))
        },
    },
    // 33 — Potions - Buffs (`:674-701`)
    Layer {
        name: "Potions - Buffs",
        filter: |s| {
            let d = def(s.kind);
            (d.consumable
                && d.buff_type > 0
                && (s.kind as usize) < ITEM_COUNT
                && !IS_FOOD.get(s.kind))
                || SORTING_PRIORITY_POTIONS_BUFFS.get(s.kind) > -1
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            compare_with_priority_set(&SORTING_PRIORITY_POTIONS_BUFFS, a.kind, b.kind)
                .then(db.rare.cmp(&da.rare))
                .then(a.kind.cmp(&b.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 34 — Potions - Food (`:702-729`)
    Layer {
        name: "Potions - Food",
        filter: |s| {
            let d = def(s.kind);
            d.consumable && d.buff_type > 0 && (s.kind as usize) < ITEM_COUNT && IS_FOOD.get(s.kind)
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            let mut ord = if db.buff_type >= 0 && db.buff_type < BUFF_COUNT {
                SORTING_PRIORITY_FOOD_BUFFS
                    .get(db.buff_type as u16)
                    .cmp(&SORTING_PRIORITY_FOOD_BUFFS.get(da.buff_type as u16))
            } else {
                Ordering::Equal
            };
            if ord == Ordering::Equal {
                ord = db.rare.cmp(&da.rare);
            }
            if ord == Ordering::Equal {
                ord = a.kind.cmp(&b.kind);
            }
            if ord == Ordering::Equal {
                ord = b.count.cmp(&a.count);
            }
            ord
        },
    },
    // 35 — Misc - Importants (`:782-801`)
    Layer {
        name: "Misc - Importants",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MISC_IMPORTANTS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MISC_IMPORTANTS
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_MISC_IMPORTANTS.get(b.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 36 — Misc - Painting (`:882-909`)
    Layer {
        name: "Misc - Painting",
        filter: |s| {
            let d = def(s.kind);
            (s.kind > 0 && SORTING_PRIORITY_PAINTING.get(s.kind) > -1) || d.paint > 0
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            SORTING_PRIORITY_PAINTING
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_PAINTING.get(a.kind))
                .then(da.paint.cmp(&db.paint))
                .then(da.paint_coating.cmp(&db.paint_coating))
                .then(b.count.cmp(&a.count))
        },
    },
    // 37 — Misc - Wiring (`:802-829`)
    Layer {
        name: "Misc - Wiring",
        filter: |s| {
            let d = def(s.kind);
            (s.kind > 0 && SORTING_PRIORITY_WIRING.get(s.kind) > -1) || d.mech
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            SORTING_PRIORITY_WIRING
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_WIRING.get(a.kind))
                .then(db.rare.cmp(&da.rare))
                .then(b.kind.cmp(&a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 38 — Misc - Materials (`:830-849`)
    Layer {
        name: "Misc - Materials",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MATERIALS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MATERIALS
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_MATERIALS.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 39 — Misc - Just The Glowing Mushroom (`:850-861`)
    Layer {
        name: "Misc - Just The Glowing Mushroom",
        filter: |s| s.kind == 183,
        compare: |a, b| b.count.cmp(&a.count),
    },
    // 40 — Misc - Ropes (`:910-929`)
    Layer {
        name: "Misc - Ropes",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_ROPES.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_ROPES
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_ROPES.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 41 — Misc - Herbs And Seeds (`:930-949`)
    Layer {
        name: "Misc - Herbs And Seeds",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MISC_HERBS_AND_SEEDS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MISC_HERBS_AND_SEEDS
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_MISC_HERBS_AND_SEEDS.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 42 — Misc - Acorns (`:970-989`)
    Layer {
        name: "Misc - Acorns",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MISC_ACORNS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MISC_ACORNS
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_MISC_ACORNS.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 43 — Misc - Gems (`:950-969`)
    Layer {
        name: "Misc - Gems",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MISC_GEMS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MISC_GEMS
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_MISC_GEMS.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 44 — Misc - Boss Bags (`:990-1013`)
    Layer {
        name: "Misc - Boss Bags",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_MISC_BOSS_BAGS.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_MISC_BOSS_BAGS
                .get(a.kind)
                .cmp(&SORTING_PRIORITY_MISC_BOSS_BAGS.get(b.kind))
                .then(def(b.kind).rare.cmp(&def(a.kind).rare))
                .then(b.count.cmp(&a.count))
        },
    },
    // 45 — Misc - Critters (`:1014-1033`)
    Layer {
        name: "Misc - Critters",
        filter: |s| def(s.kind).make_npc > 0,
        compare: |a, b| {
            def(a.kind)
                .make_npc
                .cmp(&def(b.kind).make_npc)
                .then(b.count.cmp(&a.count))
        },
    },
    // 46 — Misc - Extractinator (`:862-881`)
    Layer {
        name: "Misc - Extractinator",
        filter: |s| s.kind > 0 && SORTING_PRIORITY_EXTRACTIBLES.get(s.kind) > -1,
        compare: |a, b| {
            SORTING_PRIORITY_EXTRACTIBLES
                .get(b.kind)
                .cmp(&SORTING_PRIORITY_EXTRACTIBLES.get(a.kind))
                .then(b.count.cmp(&a.count))
        },
    },
    // 47 — Last - Materials (`:1034-1057`)
    Layer {
        name: "Last - Materials",
        filter: |s| {
            let d = def(s.kind);
            // `inv[i].rare` is the live (prefix-modified) value, not the
            // content sample (`ItemSorting.cs:1036`).
            let rare = crate::prefix::prefixed_stats_of(live_def(s.kind), s.prefix).rare;
            d.tile.is_none() && d.wall.map_or(true, |w| w < 1) && rare != -1
        },
        compare: |a, b| {
            let (da, db) = (def(a.kind), def(b.kind));
            // `OriginalRarity` is the content sample (`:1044`); `value` is the
            // live prefix-scaled instance value (`:1047`) off the variant row
            // (A10-0017).
            let (va, vb) = (
                crate::prefix::prefixed_stats_of(live_def(a.kind), a.prefix).value,
                crate::prefix::prefixed_stats_of(live_def(b.kind), b.prefix).value,
            );
            db.rare
                .cmp(&da.rare)
                .then(vb.cmp(&va))
                .then(b.count.cmp(&a.count))
        },
    },
    // 48 — Last - Tiles (Frame Important) (`:1058-1077`)
    Layer {
        name: "Last - Tiles (Frame Important)",
        filter: |s| {
            def(s.kind)
                .tile
                .is_some_and(|t| TILE_FRAME_IMPORTANT.get(t))
        },
        compare: |a, b| cmp_name(a, b).then(b.count.cmp(&a.count)),
    },
    // 49 — Last - Tiles (Common), Walls (`:1078-1097`)
    Layer {
        name: "Last - Tiles (Common), Walls",
        filter: |s| {
            let d = def(s.kind);
            d.wall.is_some_and(|w| w > 0) || d.tile.is_some()
        },
        compare: |a, b| cmp_name(a, b).then(b.count.cmp(&a.count)),
    },
    // 50 — Last - Not Trash (`:1098-1121`)
    Layer {
        name: "Last - Not Trash",
        filter: |s| def(s.kind).rare >= 0,
        compare: |a, b| {
            def(b.kind)
                .rare
                .cmp(&def(a.kind).rare)
                .then(cmp_name(a, b))
                .then(b.count.cmp(&a.count))
        },
    },
    // 51 — Last - Trash (`:1122-1141`)
    Layer {
        name: "Last - Trash",
        filter: |_s| true,
        compare: |a, b| {
            // `inv[y].value` is the live prefix-scaled instance value
            // (`ItemSorting.cs:1132`) off the variant row (A10-0017).
            let va = crate::prefix::prefixed_stats_of(live_def(a.kind), a.prefix).value;
            let vb = crate::prefix::prefixed_stats_of(live_def(b.kind), b.prefix).value;
            vb.cmp(&va).then(b.count.cmp(&a.count))
        },
    },
];

/// `ItemSorting.GetSortingLayerIndex` (`ItemSorting.cs:1555-1558`): the
/// setup-layer index of an item type — the quick-stack `GetCategory`
/// (`QuickStacking.cs:227-230`) reads it for the smart-stack category scores.
/// In-range types the whitelist sweep never claimed answer 0, the
/// `_layerIndexForItemType = new int[ItemID.Count]` default (`:1339`).
pub fn sorting_layer_index(kind: u16) -> usize {
    match layer_of_table().get(kind as usize) {
        Some(&li) if li != u8::MAX => li as usize,
        Some(_) => 0,
        None => u8::MAX as usize,
    }
}

/// `ItemSortingLayer.Validate` (`ItemSorting.cs:23-29`) precomputed: the index
/// (in [`SETUP_LAYERS`] order) of the first layer whose filter claims each item
/// type in the synthetic full-inventory sweep (`SetupWhiteLists`, `:1330-1352`).
/// Because each type is claimed by exactly one layer, `list.Contains(type)` is
/// exactly `layer_of[type] == this_layer_index`; `u8::MAX` marks a type the
/// C# sweep never stores in `_layerIndexForItemType` (the default 0).
fn layer_of_table() -> &'static [u8; ITEM_COUNT] {
    static TABLE: OnceLock<[u8; ITEM_COUNT]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut layer_of = [u8::MAX; ITEM_COUNT];
        let mut claimed = [false; ITEM_COUNT];
        for (li, layer) in SETUP_LAYERS.iter().enumerate() {
            for t in 0..ITEM_COUNT {
                if claimed[t] {
                    continue;
                }
                // `item.netDefaults(i)` rewrites the type before the sweep
                // classifies it (`Item.Sort`, `Item.cs:41107-41115`): the
                // 1803-1807 key moulds become 1533-1537 and the
                // `ItemID.Sets.Deprecated` ids (`ItemID.cs:1098`) are turned
                // to air (type 0). 226 is `SetDefaults`' 226 -> 227 redirect
                // (`Item.cs:3747-3749`): C# records the claim under 227 and
                // leaves `_layerIndexForItemType[226]` at its default 0.
                // C# therefore indexes `_layerIndexForItemType[1803..1807]` /
                // `[deprecated]` / `[226]` at its default 0, never under a
                // filter hit of the raw id.
                if matches!(t, 226 | 1803..=1807) || DEPRECATED_ITEMS.contains(&(t as u16)) {
                    continue;
                }
                let s = ItemSlot {
                    kind: t as u16,
                    name: "",
                    count: 1,
                    prefix: 0,
                };
                if (layer.filter)(&s) {
                    layer_of[t] = li as u8;
                    claimed[t] = true;
                }
            }
        }
        layer_of
    })
}

/// `ItemID.Sets.Deprecated` (`ItemID.cs:1098`): `Item.SetDefaults` ends with
/// `TurnToAir()` for these ids (`Item.cs:41112-41115`), so the whitelist
/// sweep sees type 0 instead of the row.
pub(crate) const DEPRECATED_ITEMS: &[u16] = &[
    2772, 2773, 2775, 2777, 2778, 2780, 2782, 2783, 2785, 2881, 3462, 3463, 3465, 3847, 3848, 3849,
    3850, 3851, 3861, 3862, 3978, 4010, 4058, 4722, 6143, 6160, 6170, 6171,
];

/// `ItemSorting.SortIndicesStable` (`ItemSorting.cs:1142-1153`): a stable sort
/// with the `x.CompareTo(y)` index tie-break — a total order, so the stability
/// is not load-bearing, but the tie-break is.
fn sort_indices_stable(
    idxs: &mut [usize],
    inv: &[ItemSlot],
    compare: fn(&ItemSlot, &ItemSlot) -> Ordering,
) {
    idxs.sort_by(|&x, &y| compare(&inv[x], &inv[y]).then(x.cmp(&y)));
}

/// `ItemSorting.SetupSortingPriorities` (`ItemSorting.cs:1381-1434`): the
/// damage-ranked weapon order (`AddSortingPrioritiesBasedOnPlayerDamage`,
/// `:1356-1369`) followed by the remaining [`SETUP_LAYERS`] (from index 4).
/// Returns `(layer, setup_index)` pairs.
fn sort_order(melee: f32, ranged: f32, magic: f32, minion: f32) -> Vec<(&'static Layer, usize)> {
    let mut weapons: [(f32, usize); 4] = [(melee, 0), (ranged, 1), (magic, 2), (minion, 3)];
    // `Descending` (`:1371-1379`): multiplier desc, then index asc.
    weapons.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    let mut out: Vec<(&'static Layer, usize)> = weapons
        .iter()
        .map(|&(_, li)| (&SETUP_LAYERS[li], li))
        .collect();
    for li in 4..SETUP_LAYERS.len() {
        out.push((&SETUP_LAYERS[li], li));
    }
    out
}

/// One layer pass (`SortingMethod`, `ItemSorting.cs:41` etc.): filter
/// `items_to_sort`, `Validate` against the whitelist, remove the claim from
/// `items_to_sort`, stable-sort, and return the claimed indexes.
fn run_layer(
    layer: &Layer,
    setup_index: usize,
    inv: &[ItemSlot],
    items_to_sort: &mut Vec<usize>,
) -> Vec<usize> {
    let layer_of = layer_of_table();
    let mut idxs: Vec<usize> = items_to_sort
        .iter()
        .copied()
        .filter(|&i| (layer.filter)(&inv[i]))
        .filter(|&i| layer_of[inv[i].kind as usize] == setup_index as u8)
        .collect();
    items_to_sort.retain(|i| !idxs.contains(i));
    sort_indices_stable(&mut idxs, inv, layer.compare);
    idxs
}

/// `ItemSorting.Sort` (`ItemSorting.cs:1436-1541`): the whole engine — stack
/// merge, then every layer in `SetupSortingPriorities` order, then the items are
/// written back into the lowest free slots in layer order. `ignore` slots are
/// skipped (`params int[] ignoreSlots`, `:1446`/`:1498`). W4-g56: `with_feedback`
/// now drives the `ItemSlot.SetGlow` ramp (`:1528-1531`) — the returned
/// `(slot, hue)` pairs are the per-written-back-slot glow the caller applies to
/// `App.slot_glow` (the chest flag is the caller's open-container state,
/// `Main.player[myPlayer].chest != -1`). With `with_feedback` false the vec is
/// empty and the resulting order is identical (the module doc's pre-glow pin).
pub fn sort(inv: &mut [ItemSlot], ignore: &[usize], with_feedback: bool, mult: [f32; 4]) -> Vec<(usize, f32)> {
    sort_fav(inv, ignore, with_feedback, mult, &|_| false)
}

/// [`sort`] with a per-slot favorite predicate — the player-inventory sort
/// (`ItemSorting.SortInventory`, `:1560-1571`) skips favorited stacks
/// (`:1449`'s `!item.favorited`); the void vault (bank4, ctx 32) passes its
/// `Player.vault_favorites` (`app/clicks.rs`'s bank Sort arm), while world
/// chests pass `|_| false` (their slots can never be favorited). `fav(i)`
/// reads the slot's flag.
pub fn sort_fav(
    inv: &mut [ItemSlot],
    ignore: &[usize],
    with_feedback: bool,
    mult: [f32; 4],
    fav: &dyn Fn(usize) -> bool,
) -> Vec<(usize, f32)> {
    let layers = sort_order(mult[0], mult[1], mult[2], mult[3]);

    // `_sort_itemsToSort`: non-ignored slots holding a real, non-favorited item
    // (`:1444-1454`). World chest slots are never favorited.
    let mut items_to_sort: Vec<usize> = (0..inv.len())
        .filter(|&i| !ignore.contains(&i))
        .filter(|&i| !is_empty(&inv[i]) && !fav(i))
        .collect();

    // The stack-merge pass (`:1455-1494`): pull from later stacks into earlier
    // ones up to `maxStack`; an emptied source slot becomes air and leaves the
    // list (the C# `j--/k--` restarts the same target slot).
    let mut j = 0usize;
    while j < items_to_sort.len() {
        let slot_j = items_to_sort[j];
        let max_j = def(inv[slot_j].kind).max_stack;
        if inv[slot_j].count >= max_j {
            j += 1;
            continue;
        }
        let mut room = max_j - inv[slot_j].count;
        let mut k = j;
        let mut restart = false;
        while k < items_to_sort.len() {
            if k == j {
                k += 1;
                continue;
            }
            let slot_k = items_to_sort[k];
            let max_k = def(inv[slot_k].kind).max_stack;
            if can_stack(&inv[slot_j], &inv[slot_k]) && inv[slot_k].count != max_k {
                let mut take = inv[slot_k].count.min(room);
                if room < take {
                    take = room;
                }
                inv[slot_j].count += take;
                inv[slot_k].count -= take;
                room -= take;
                if inv[slot_k].count == 0 {
                    inv[slot_k] = EMPTY_SLOT;
                    items_to_sort.remove(k);
                    // C# `j--; k--; break;` then the outer `j++` re-reads the
                    // same target slot (now possibly grown).
                    restart = true;
                    break;
                }
                if room == 0 {
                    break;
                }
            }
            k += 1;
        }
        if !restart {
            j += 1;
        }
    }

    // `_sort_availableSortingSlots` (`:1495-1507`): the sorted item slots plus
    // the empty non-ignored ones, ascending.
    let mut available: Vec<usize> = items_to_sort.clone();
    for l in 0..inv.len() {
        if !ignore.contains(&l) && !available.contains(&l) && is_empty(&inv[l]) {
            available.push(l);
        }
    }
    available.sort_unstable();

    // Run every layer; each returns the indexes it sorted (`:1508-1516`).
    // `_sort_counts` (`:1511-1514`): one entry per non-empty layer, in order —
    // the write-back's hue ramp walks it (`:1523-1537`).
    let mut sorted_indexes: Vec<usize> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    for (layer, li) in &layers {
        let claimed = run_layer(layer, *li, inv, &mut items_to_sort);
        if !claimed.is_empty() {
            counts.push(claimed.len());
        }
        sorted_indexes.extend(claimed);
    }
    // Anything left (the C# appends it after the layers, `:1517`); with
    // `Last - Trash` matching everything this is empty.
    sorted_indexes.extend(items_to_sort.iter().copied());

    // Snapshot the sorted items, clear their slots (`:1518-1522`), then write
    // them back into the lowest available slots in layer order (`:1525-1540`).
    let cache: Vec<ItemSlot> = sorted_indexes.iter().map(|&i| inv[i]).collect();
    for &i in &sorted_indexes {
        inv[i] = EMPTY_SLOT;
    }
    // W4-g56 — the Sort-feedback glow (`ItemSorting.cs:1523-1537`): `num3 =
    // 1/_sort_counts.Count`, `num4 = num3/2`; per written-back slot
    // `SetGlow(num5, num4, chest != -1)` (`:1530`), then `_sort_counts[0]--`
    // and, at 0, remove the head and `num4 += num3` (the next layer band's
    // hue). The port collects `(slot, hue)` pairs; the caller applies them to
    // the glow state with the open-container flag (`with_feedback` gates the
    // SetGlow only — `:1528`; the counts walk itself runs ungated). The
    // leftover tail (`:1517`) has no count entry,
    // so it keeps the last band's hue (the C# `_sort_counts[0]` would throw on
    // an empty list; with `Last - Trash` matching everything the tail is empty
    // in practice — the port guards the index).
    let mut feedback: Vec<(usize, f32)> = Vec::new();
    let num3 = if counts.is_empty() { 0.0 } else { 1.0 / counts.len() as f32 };
    let mut num4 = num3 / 2.0;
    for (m, item) in cache.iter().enumerate() {
        if m >= available.len() {
            break;
        }
        let slot = available[m];
        inv[slot] = *item;
        if with_feedback {
            feedback.push((slot, num4));
        }
        // `:1532-1537` — the counts walk runs OUTSIDE the withFeedback gate
        // in the C# (only the SetGlow is gated); keeping it ungated is
        // order-identical and matches the source structure.
        if !counts.is_empty() {
            counts[0] -= 1;
            if counts[0] == 0 {
                counts.remove(0);
                num4 += num3;
            }
        }
    }
    feedback
}

/// `ItemSorting.SortChest` (`ItemSorting.cs:1573-1597`) — the chest Sort button.
/// Sorts `slots` (`chest.item`, `chest.maxItems` long) with no ignored slots and
/// feedback on; the net-sync half is a no-op outside multiplayer
/// (`Main.netMode != 1`, `:1613`). W4-g56: returns the Sort-feedback glow pairs
/// (`(slot, hue)`) the caller applies to `App.slot_glow`'s chest pair (the
/// open-container flag is always true here — `SortChest` only runs with a
/// container open, `:1576`).
pub fn sort_chest(slots: &mut [ItemSlot], mult: [f32; 4]) -> Vec<(usize, f32)> {
    sort(slots, &[], true, mult)
}

// ---------------------------------------------------------------------------
// W4-g21 batch 3 — the player-inventory Sort button (`Main.cs:41869-41897`,
// site `:41887`). The C# operates on the single 59-slot `Player.inventory`;
// the port splits it (grid `App.inventory[50]`, `equip.coins[4]`,
// `equip.ammo[4]`), so these helpers take the three arrays and address them
// through the vanilla index space (grid 0..50, coins 50..54, ammo 54..58).
// ---------------------------------------------------------------------------

/// The port's split inventory as one mutable 58-slot view: index `i < 50` is
/// the grid, `50..54` the coin rows, `54..58` the ammo rows. The trash slot 58
/// is outside the sort (`SortInventory` ignores it, `:1569`).
struct InvView<'a> {
    grid: &'a mut [ItemSlot; crate::item::INV],
    coins: &'a mut [ItemSlot; crate::inv::COINS],
    ammo: &'a mut [ItemSlot; crate::inv::AMMO],
}

impl<'a> InvView<'a> {
    fn get(&self, i: usize) -> &ItemSlot {
        match i {
            0..=49 => &self.grid[i],
            50..=53 => &self.coins[i - 50],
            _ => &self.ammo[i - 54],
        }
    }
    fn set(&mut self, i: usize, v: ItemSlot) {
        match i {
            0..=49 => self.grid[i] = v,
            50..=53 => self.coins[i - 50] = v,
            _ => self.ammo[i - 54] = v,
        }
    }
    fn swap(&mut self, a: usize, b: usize) {
        let va = *self.get(a);
        let vb = *self.get(b);
        self.set(a, vb);
        self.set(b, va);
    }
}

/// `Utils.CoinsCount` (`Utils.cs:1019-1046`) over the 58-slot carry: the
/// 71/72/73/74 stacks fold to copper at 1/100/10000/1000000. `overFlowing`
/// is always false in 1.4.5.8 (`:1044`).
fn coins_count(inv: &InvView<'_>) -> i64 {
    let mut n = 0i64;
    for i in 0..58 {
        let s = inv.get(i);
        let mult = match s.kind {
            71 => 1,
            72 => 100,
            73 => 10000,
            74 => 1000000,
            _ => 0,
        };
        n += s.count as i64 * mult;
    }
    n
}

/// `Utils.CoinsSplit` (`Utils.cs:1048-1060`): the copper total split into
/// [copper, silver, gold, platinum] counts, largest tier first.
fn coins_split(count: i64) -> [i64; 4] {
    let mut out = [0i64; 4];
    let mut acc = 0i64;
    let mut denom = 1000000i64;
    for k in (0..4).rev() {
        out[k] = (count - acc) / denom;
        acc += out[k] * denom;
        denom /= 100;
    }
    out
}

/// `ItemSorting.SortCoins` (`ItemSorting.cs:1715-1820`): consolidate every
/// coin stack into the fewest stacks, coin rows first then the grid; the
/// 100-iteration guard's overflow tail `QuickSpawnItem`s the remainder
/// (`:1811-1817`). Returns the overflow spawns as `(kind, count)` pairs for
/// the caller to drop at the player's centre (`Player.QuickSpawnItem` →
/// `GetOrDropItem`, `Player.cs:7180-7187`). The Coin Gun 905 gate is the
/// caller's (`SortInventory`, `:1564`).
///
/// The clear pass (`:1749-1755`) is `TurnToAir`, which also clears the item's
/// `favorited` bit (`SetDefaults(0)` → `ResetStats`, `Item.cs:42080`, `:41237`);
/// the port's `EMPTY_SLOT` cannot reach `App.favorite_slots`, so the caller owns
/// that half — the indices actually cleared here are returned alongside the
/// overflow (`app/clicks.rs::sort_inventory_click` prunes only those,
/// a09-IS04-1; the occupied<needed bail below clears nothing and returns an
/// empty list, `:1745-1748`).
fn sort_coins(inv: &mut InvView<'_>) -> (Vec<(u16, u32)>, Vec<usize>) {
    let count = coins_count(inv);
    let common_max = crate::item::COMMON_MAX_STACK as i64; // 9999
    let mut split = coins_split(count);
    // The stack-count probe (`:1722-1736`): copper/silver/gold cap at 99,
    // platinum at CommonMaxStack.
    let mut needed = 0usize;
    for i in 0..3 {
        let mut n = split[i];
        while n > 0 {
            n -= 99;
            needed += 1;
        }
    }
    let mut plat = split[3];
    while plat > common_max {
        plat -= common_max;
        needed += 1;
    }
    // The occupied-coin-slot count (`:1737-1744`): fewer slots than needed
    // stacks means the consolidation cannot fit — bail (the C# returns).
    let mut occupied = 0usize;
    for i in 0..58 {
        let s = inv.get(i);
        if (71..=74).contains(&s.kind) && s.count > 0 {
            occupied += 1;
        }
    }
    if occupied < needed {
        return (Vec::new(), Vec::new());
    }
    // Clear every coin stack (`:1749-1755`); these are the slots whose
    // `favorited` bit `TurnToAir` resets.
    let mut cleared = Vec::new();
    for i in 0..58 {
        let s = *inv.get(i);
        if (71..=74).contains(&s.kind) && s.count > 0 {
            inv.set(i, EMPTY_SLOT);
            cleared.push(i);
        }
    }
    // Refill largest tier first, coin rows 50..54 then grid 0..50 (`:1756-1805`).
    let mut overflow = Vec::new();
    let mut guard = 100;
    loop {
        let mut tier = None;
        for k in (0..4).rev() {
            if split[k] > 0 {
                tier = Some(k);
                break;
            }
        }
        let Some(k) = tier else { break };
        let mut amount = split[k];
        if k == 3 && amount > common_max {
            amount = common_max;
        }
        let mut placed = false;
        for i in 50..54 {
            if is_empty(inv.get(i)) {
                inv.set(i, ItemSlot { kind: 71 + k as u16, name: crate::registry::name(71 + k as u16), count: amount as u32, prefix: 0 });
                split[k] -= amount;
                placed = true;
                break;
            }
        }
        if !placed {
            for i in 0..50 {
                if is_empty(inv.get(i)) {
                    inv.set(i, ItemSlot { kind: 71 + k as u16, name: crate::registry::name(71 + k as u16), count: amount as u32, prefix: 0 });
                    split[k] -= amount;
                    placed = true;
                    break;
                }
            }
        }
        guard -= 1;
        if guard > 0 {
            continue;
        }
        // The overflow tail (`:1811-1817`): QuickSpawnItem the remainder.
        for k in (0..4).rev() {
            if split[k] > 0 {
                overflow.push((71 + k as u16, split[k] as u32));
            }
        }
        break;
    }
    (overflow, cleared)
}

/// `Player.DoCoins` (`Player.cs:39635-39651`): a copper/silver/gold stack that
/// has just reached exactly 100 upgrades to ONE of the next tier and that unit
/// merges into the first other slot of the new tier below 54 with room. The
/// C# loop has no `break`: after `inventory[i].TurnToAir()` (type 0, stack 0,
/// maxStack 9999) every later slot with `type == 0` and `stack < maxStack`
/// matches, so C# bumps `stack` to 1 on those trailing air slots and recurses
/// (a no-op). `Item.IsAir` (`type <= 0`) still reads them air, so the quirk is
/// invisible; the port deliberately stops at the first match, the same
/// decision as `crate::item::do_coins` (`item.rs:1087-1094`).
fn do_coins(inv: &mut InvView<'_>, i: usize, mut favorites: Option<&mut Vec<usize>>) {
    let s = *inv.get(i);
    if s.count != 100 || !(71..=73).contains(&s.kind) {
        return;
    }
    let kind = s.kind + 1;
    inv.set(i, ItemSlot { kind, name: crate::registry::name(kind), count: 1, prefix: 0 });
    // `SetDefaults(type + 1)` runs `ResetStats`, clearing `favorited`
    // (`Item.cs:41237`); prune the positional set (A5 C0755).
    if let Some(fav) = favorites.as_mut() {
        fav.retain(|&f| f != i);
    }
    for j in 0..54 {
        let jk = inv.get(j).kind;
        if jk == kind && j != i && inv.get(j).count < def(jk).max_stack {
            let n = inv.get(j).count + 1;
            inv.set(j, ItemSlot { kind: jk, name: crate::registry::name(jk), count: n, prefix: 0 });
            inv.set(i, EMPTY_SLOT);
            // `TurnToAir` -> `SetDefaults(0)` -> `ResetStats` `favorited = false`.
            if let Some(fav) = favorites.as_mut() {
                fav.retain(|&f| f != i);
            }
            do_coins(inv, j, favorites.as_deref_mut());
            break;
        }
    }
}

/// `Player.GetItem`'s coin arm for the `SortCoins` overflow tail
/// (`Player.cs:39719-39789`): `num = 54`, `num2 = -4`, so the occupied merge
/// walks the coin rows 50..54 first and then the grid 0..50
/// (`GetItem_FillIntoOccupiedSlot`, `:39875-39914`, with `DoCoins(i)` after
/// every fill, `:39893`/`:39909`), and the empty-slot fill scans 53 down to 0
/// (`:39776-39782`, `GetItem_FillEmptyInventorySlot`, with `DoCoins(i)` at
/// `:39957-39960`). Every accepted fill chimes `IsACoin ? 38 : 7`
/// (`:39881`/`:39949`) and reports the moved count through `on_fill`;
/// `GetItem`'s tail (`Player.cs:39784-39787`) then offers the remainder to
/// the void vault (`GetItem_VoidVault`, `:39791-39812`): when
/// `settings.CanGoIntoVault` (`PickupItemFromWorld`, `GetItemSettings.cs:13`),
/// `IsVoidVaultEnabled` (`vault_enabled`) and `CanVoidVaultAccept` hold,
/// `bank::void_vault_take` fills `bank4` (`Player.banks[3]`) and its fills
/// chime inside that helper. Returns only the true remainder `GetOrDropItem`
/// would world-drop (`:39800-39806`).
fn deposit_coin_overflow(
    inv: &mut InvView<'_>,
    kind: u16,
    count: u32,
    vault: Option<&mut crate::bank::BankStore>,
    vault_enabled: bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    mut favorites: Option<&mut Vec<usize>>,
    on_fill: &mut dyn FnMut(u16, u32, bool),
) -> u32 {
    let max = def(kind).max_stack;
    let is_coin = crate::registry::is_coin(kind);
    let mut left = count;
    // The occupied merge (`num2 = -4 .. 50` → slots 50..54 then 0..50).
    for i in (50..54).chain(0..50) {
        if left == 0 {
            return 0;
        }
        let s = *inv.get(i);
        if s.kind == kind && s.prefix == 0 && s.count < max {
            let moved = left.min(max - s.count);
            // `GetItem_FillIntoOccupiedSlot` (`Player.cs:39879-39882`):
            // `SoundEngine.PlaySound(newItem.IsACoin ? 38 : 7)` before the fill.
            audio.play_pickup_sound(is_coin, rng);
            inv.set(i, ItemSlot { kind, name: crate::registry::name(kind), count: s.count + moved, prefix: 0 });
            left -= moved;
            on_fill(kind, moved, false); // `:39889` PopupText RegularItemPickup
            do_coins(inv, i, favorites.as_deref_mut());
        }
    }
    if left == 0 {
        return 0;
    }
    // The empty fill, descending 53..0 (`:39776-39782`); the gate is
    // `inventory[i].type != 0` (`GetItem_FillEmptyInventorySlot`, `:39943`).
    for i in (0..54).rev() {
        if inv.get(i).kind == 0 {
            // `:39947-39950`: the pickup sound before the fill.
            audio.play_pickup_sound(is_coin, rng);
            inv.set(i, ItemSlot { kind, name: crate::registry::name(kind), count: left, prefix: 0 });
            on_fill(kind, left, false); // `:39955` PopupText RegularItemPickup
            // `GetItem_FillEmptyInventorySlot` writes the whole item and then
            // calls `DoCoins(i)` when `!settings.NoCoinMerge`
            // (`Player.cs:39957-39960`); `PickupItemFromWorld` leaves
            // `NoCoinMerge` false (`GetItemSettings.cs:13`).
            do_coins(inv, i, favorites.as_deref_mut());
            return 0;
        }
    }
    // `GetItem`'s vault tail (`Player.cs:39784-39787` → `GetItem_VoidVault`,
    // `:39791-39812`): occupied stackable slots then one empty slot; the
    // fills chime inside `void_vault_take_each` and `DoCoins` reads the
    // player's slot at the vault index (`carry`). Each accepted vault slot
    // raises its own `ItemPickupToVoidContainer` popup with its portion
    // (`Player.cs:39842`/`:39854`/`:39930`; A08-0243).
    if left > 0 && vault_enabled && crate::bank::can_void_vault_accept(kind) {
        if let Some(vault) = vault {
            let InvView { grid, coins, ammo } = &mut *inv;
            let grid_slots: &mut [ItemSlot] = &mut **grid;
            let coin_slots: &mut [ItemSlot] = &mut **coins;
            let ammo_slots: &mut [ItemSlot] = &mut **ammo;
            let mut carry = crate::item::carry_slots_mut(grid_slots, coin_slots, Some(ammo_slots));
            let mut vault_fill = |moved: u32| on_fill(kind, moved, true);
            let taken = crate::bank::void_vault_take_each(
                vault,
                kind,
                0,
                left,
                max,
                is_coin,
                Some(&mut carry),
                audio,
                rng,
                favorites.as_deref_mut(),
                &mut vault_fill,
            );
            if taken > 0 {
                left -= taken;
            }
        }
    }
    left
}

/// `ItemSorting.RefillItemStack` (`ItemSorting.cs:1822-1852`): pull same-type
/// non-favorited stacks from `[start, end)` into `target` up to its maxStack.
/// The C# passes `itemToRefill` by reference, so when the loop reaches the
/// target slot itself the `+= num2` / `-= num2` pair is a net no-op that only
/// spends `num` (`:1839-1841`) — mirrored here instead of losing the count.
fn refill_item_stack(inv: &mut InvView<'_>, target: usize, start: usize, end: usize, fav: &dyn Fn(usize) -> bool) {
    let kind = inv.get(target).kind;
    let max = def(kind).max_stack;
    let mut room = max.saturating_sub(inv.get(target).count);
    if room == 0 {
        return;
    }
    for i in start..end {
        let s = *inv.get(i);
        if i == target {
            // The C# self-reference (`itemToRefill` == `inv[i]`): same writes
            // cancel, only `num` shrinks. The `!favorited` term gates it too.
            if !fav(i) {
                room = room.saturating_sub(s.count.min(room));
                if room == 0 {
                    break;
                }
            }
            continue;
        }
        if s.count >= 1 && s.kind == kind && !fav(i) {
            let take = s.count.min(room);
            room -= take;
            let mut t = *inv.get(target);
            t.count += take;
            inv.set(target, t);
            let mut src = s;
            src.count -= take;
            if src.count == 0 {
                src = EMPTY_SLOT;
            }
            inv.set(i, src);
            if room == 0 {
                break;
            }
        }
    }
}

/// `ItemSorting.TrySlidingUp` (`ItemSorting.cs:1854-1864`): swap the slot into
/// the first air slot at or above `minimum`.
fn try_sliding_up(inv: &mut InvView<'_>, slot: usize, minimum: usize) {
    for i in minimum..slot {
        if is_empty(inv.get(i)) {
            inv.swap(i, slot);
            break;
        }
    }
}

/// `ItemSorting.ClearAmmoSlotSpaces` (`ItemSorting.cs:1694-1713`): top up each
/// partial ammo stack from the rows below it (a favorited stack only from the
/// other ammo rows), then slide every non-favorited ammo stack up.
fn clear_ammo_slot_spaces(inv: &mut InvView<'_>, fav: &dyn Fn(usize) -> bool) {
    for i in 54..58 {
        let s = *inv.get(i);
        let ammo = def(s.kind).ammo;
        if !is_empty(&s) && ammo != 0 && s.count < def(s.kind).max_stack {
            let start = if fav(i) { 54 } else { i + 1 };
            refill_item_stack(inv, i, start, 58, fav);
        }
    }
    for j in 54..58 {
        if inv.get(j).kind > 0 && !fav(j) {
            try_sliding_up(inv, j, 54);
        }
    }
}

/// `ItemSorting.FillAmmoFromInventory` (`ItemSorting.cs:1632-1692`): refill the
/// occupied ammo stacks from the grid, then fill the empty ammo rows — first
/// with grid stacks of an already-accepted ammo type, then with any
/// `FitsAmmoSlot` kind. The C# arms `ItemSlot.SetGlow(i, 0.31f, chest: false)`
/// on the four ammo rows (`:1639`); the pairs ride the returned vector so the
/// caller's `slot_glow` can arm them with `chest = false`.
fn fill_ammo_from_inventory(inv: &mut InvView<'_>, fav: &dyn Fn(usize) -> bool) -> Vec<(usize, f32)> {
    let mut accepted: Vec<u16> = Vec::new();
    let mut empty: Vec<usize> = Vec::new();
    let mut glow: Vec<(usize, f32)> = Vec::with_capacity(4);
    for i in 54..58 {
        // `:1639` — the glow is the first statement of the ammo-row loop.
        glow.push((i, 0.31));
        let s = *inv.get(i);
        if is_empty(&s) {
            empty.push(i);
        } else if def(s.kind).ammo != 0 {
            if !accepted.contains(&s.kind) {
                accepted.push(s.kind);
            }
            refill_item_stack(inv, i, 0, 50, fav);
        }
    }
    if empty.is_empty() {
        return glow;
    }
    // Pass 1 (`:1661-1671`): grid stacks of an accepted type.
    for j in 0..50 {
        let s = *inv.get(j);
        if s.count >= 1
            && crate::item::can_fill_empty_ammo_slot(s.kind)
            && accepted.contains(&s.kind)
            && !fav(j)
        {
            let num = empty.remove(0);
            inv.swap(j, num);
            refill_item_stack(inv, num, 0, 50, fav);
            if empty.is_empty() {
                return glow;
            }
        }
    }
    if empty.is_empty() {
        return glow;
    }
    // Pass 2 (`:1677-1691`): any FitsAmmoSlot kind.
    for k in 0..50 {
        let s = *inv.get(k);
        if s.count >= 1
            && crate::item::can_fill_empty_ammo_slot(s.kind)
            && crate::item::fits_ammo_slot(s.kind)
            && !fav(k)
        {
            let num = empty.remove(0);
            inv.swap(k, num);
            refill_item_stack(inv, num, 0, 50, fav);
            if empty.is_empty() {
                return glow;
            }
        }
    }
    glow
}

/// `ItemSorting.SortAmmo` (`ItemSorting.cs:1626-1630`): the clear pass then the
/// fill pass; the fill's four-row glow vector passes through.
fn sort_ammo(inv: &mut InvView<'_>, fav: &dyn Fn(usize) -> bool) -> Vec<(usize, f32)> {
    clear_ammo_slot_spaces(inv, fav);
    fill_ammo_from_inventory(inv, fav)
}

/// `ItemSorting.SortInventory` (`ItemSorting.cs:1560-1571`) — the player Sort
/// button (`Main.cs:41886`). The `HasLockedInventory` gate is the caller's;
/// `HasItem(905)` (the Coin Gun) suppresses the coin consolidation. The grid
/// sort ignores the hotbar 0..9 and the coin/ammo rows 50..57 (`:1569`), so
/// only the storage rows 10..49 reorder. Returns the coin-overflow spawns that
/// did not fit even the void vault (the caller's `GetOrDropItem` world drop)
/// and the glow pairs — the ammo-row `0.31` arm calls (`:1639`) first, then
/// the `withFeedback` Sort pairs (`:1584-1586`) — for the caller to arm on
/// `slot_glow` with `chest = false` (F6).
///
/// The overflow is what `Player.GetItem` leaves after its coin rows/grid fill
/// (`deposit_coin_overflow`), then its void-vault tail
/// (`Player.cs:39784-39787`: `CanGoIntoVault && IsVoidVaultEnabled &&
/// CanVoidVaultAccept` → `bank::void_vault_take` into `bank4`). Each accepted
/// fill chimes 38 and calls `on_fill(kind, moved, into_vault)` so the caller
/// raises the `PopupText` (`RegularItemPickup` / `ItemPickupToVoidContainer`).
/// `favorites`/`rng`/`audio` are the caller's live inventory state. The third
/// element is the coin slots whose `TurnToAir` clear actually ran (`SortCoins`,
/// `:1749-1755`; empty when the occupied<needed bail returned first or
/// `has_coin_gun`), so the caller prunes `favorite_slots` only for those.
#[allow(clippy::too_many_arguments)]
pub fn sort_inventory(
    grid: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    fav: &dyn Fn(usize) -> bool,
    has_coin_gun: bool,
    mult: [f32; 4],
    mut vault: Option<&mut crate::bank::BankStore>,
    vault_enabled: bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    mut favorites: Option<&mut Vec<usize>>,
    on_fill: &mut dyn FnMut(u16, u32, bool),
) -> (Vec<(u16, u32)>, Vec<(usize, f32)>, Vec<usize>) {
    let mut inv = InvView { grid, coins, ammo };
    let mut overflow = Vec::new();
    let mut cleared = Vec::new();
    if !has_coin_gun {
        // The `QuickSpawnItem` overflow tail (`ItemSorting.cs:1811-1817`) runs
        // inside `SortCoins`, i.e. BEFORE `SortAmmo`/`Sort` (`:1566-1569`), and
        // its `GetItem` (`Player.cs:39719-39789`) deposits the coins straight
        // back into the coin rows/grid (then the void vault) — so whatever
        // fits is sorted with the rest. Only the true remainder goes back to
        // the caller (a world drop).
        let (spawns, coin_cleared) = sort_coins(&mut inv);
        cleared = coin_cleared;
        for (kind, count) in spawns {
            let left = deposit_coin_overflow(
                &mut inv,
                kind,
                count,
                vault.as_deref_mut(),
                vault_enabled,
                audio,
                rng,
                favorites.as_deref_mut(),
                on_fill,
            );
            if left > 0 {
                overflow.push((kind, left));
            }
        }
    }
    // A cleared coin slot was `TurnToAir`'d (`SetDefaults(0)` resets
    // `favorited`, `Item.cs:42080`), so the live item reads non-favorited in
    // the C# `Sort` pass even though `App.favorite_slots` still holds the
    // pre-sort snapshot until the caller prunes it.
    let fav_live = |i: usize| !cleared.contains(&i) && fav(i);
    let mut glow = sort_ammo(&mut inv, &fav_live);
    // The grid sort over the storage rows only: build a 50-slot view with the
    // hotbar/coin/ammo rows ignored. The C# passes the whole 59-slot array with
    // ignoreSlots {0..9, 50..58}; the port sorts the grid slice with {0..9}.
    let ignore: Vec<usize> = (0..10).collect();
    glow.extend(sort_fav(inv.grid, &ignore, true, mult, &|i| fav_live(i)));
    (overflow, glow, cleared)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: "",
            count,
            prefix: 0,
        }
    }

    /// `deposit_coin_overflow` without a void vault/audio sink (no coin row or
    /// grid fills are silent in the C# — this is a test-only shorthand).
    fn call_overflow(inv: &mut InvView<'_>, kind: u16, count: u32) -> u32 {
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut no_fill = |_: u16, _: u32, _: bool| {};
        deposit_coin_overflow(inv, kind, count, None, false, &mut audio, &mut rng, None, &mut no_fill)
    }

    /// W4-g21 batch 3 host 64 — `SortCoins` (`ItemSorting.cs:1715-1820`): the
    /// coin stacks consolidate into the fewest stacks, coin rows first.
    #[test]
    fn w4_g21_sort_coins_consolidates_into_the_coin_rows() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        // 150 copper spread across two grid stacks → 1 silver + 50 copper.
        grid[10] = slot(71, 100);
        grid[11] = slot(71, 50);
        let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
        let (overflow, cleared) = sort_coins(&mut inv);
        assert!(overflow.is_empty());
        assert_eq!(cleared, vec![10, 11], "the two cleared grid coin slots");
        assert!(is_empty(inv.get(10)), "the grid coin stacks cleared");
        assert!(is_empty(inv.get(11)));
        // 150 copper = 1 silver (100) + 50 copper, largest tier first in the
        // coin rows: coin row 0 = silver 1, coin row 1 = copper 50.
        assert_eq!(inv.get(50).kind, 72);
        assert_eq!(inv.get(50).count, 1);
        assert_eq!(inv.get(51).kind, 71);
        assert_eq!(inv.get(51).count, 50);
    }

    /// The `FillAmmoFromInventory` glow (`ItemSorting.cs:1639`): every ammo row
    /// arms `ItemSlot.SetGlow(i, 0.31f, chest: false)` at the head of the loop,
    /// ahead of the Sort feedback pairs.
    #[test]
    fn w4_drain_sort_inventory_arms_the_ammo_row_glow() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[10] = slot(2, 30);
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut no_fill = |_: u16, _: u32, _: bool| {};
        let (_overflow, glow, _cleared) = sort_inventory(
            &mut grid,
            &mut coins,
            &mut ammo,
            &|_| false,
            false,
            [1.0; 4],
            None,
            false,
            &mut audio,
            &mut rng,
            None,
            &mut no_fill,
        );
        for i in 54..58 {
            assert!(glow.contains(&(i, 0.31)), "ammo row {i} must arm the 0.31 glow");
        }
    }

    /// `RefillItemStack` passes the target by reference (`ItemSorting.cs:1822-1852`):
    /// reaching its own slot is a net no-op that only spends `num`, not a stack
    /// loss (the `+= num2` / `-= num2` pair cancels on the same Item).
    #[test]
    fn w4_drain_refill_item_stack_self_target_is_a_no_op() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        ammo[0] = slot(2, 10);
        let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
        refill_item_stack(&mut inv, 54, 54, 58, &|_| false);
        assert_eq!(inv.get(54).kind, 2);
        assert_eq!(inv.get(54).count, 10, "the self slot kept its stack");
    }

    /// The overflow tail's `GetItem` coin arm (`Player.cs:39719-39789`,
    /// `num2 = -4` / `num = 54`): the occupied merge walks the coin rows 50..54
    /// before the grid, and the empty fill scans 53 down to 0 (never the ammo
    /// rows).
    #[test]
    fn w4_drain_coin_overflow_merges_then_fills_coin_rows_first() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[3] = slot(71, 90);
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            assert_eq!(call_overflow(&mut inv, 71, 5), 0, "all five merged");
            assert_eq!(inv.get(3).count, 95);
            // No silver stack anywhere: the empty fill takes the top coin row
            // (index 53 = the fourth coin slot).
            assert_eq!(call_overflow(&mut inv, 72, 7), 0);
            // `Item.Name` is `Lang.GetItemNameValue(type)` (`Item.cs:331`;
            // `_nameOverride` is null for coins — `ResetStats` clears it,
            // `:41214`), so a live coin slot's name is the lang entry, not "".
            // The empty fill assigns the whole item (`inventory[i] = returnItem`,
            // `Player.cs:39951`), so the slot is a normal silver-coin item.
            assert_eq!(
                *inv.get(53),
                ItemSlot {
                    kind: 72,
                    name: crate::registry::name(72),
                    count: 7,
                    prefix: 0,
                },
                "the empty fill put a silver stack in coin row 53, named per Item.Name"
            );
        }
        // Every grid/coin slot full at max: the ammo rows are outside
        // `GetItem`'s `num = 54` scan, so the remainder is a world drop.
        let mut grid = [slot(71, 100); crate::item::INV];
        let mut coins = [slot(71, 100); crate::inv::COINS];
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            assert_eq!(call_overflow(&mut inv, 71, 5), 5);
        }
    }

    /// The empty-slot fill runs `DoCoins(i)` after writing the whole item
    /// (`GetItem_FillEmptyInventorySlot`, `Player.cs:39951-39960`): a 100-coin
    /// copper stack landing in an empty coin row upgrades to one silver and
    /// merges into the existing silver stack.
    #[test]
    fn coin_overflow_empty_fill_runs_do_coins() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        coins[0] = slot(72, 5); // existing silver, below maxStack 100
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            assert_eq!(call_overflow(&mut inv, 71, 100), 0);
            // The empty fill picks the top coin row (index 53), then DoCoins
            // upgrades copper 100 -> silver 1, merges it into slot 50 and
            // clears 53.
            assert_eq!(inv.get(50).kind, 72);
            assert_eq!(inv.get(50).count, 6, "the upgraded silver merged into the existing stack");
            assert!(is_empty(inv.get(53)), "the filled slot was consumed by the roll-over");
        }
    }

    /// A5 C0755 - coin tier conversion during the `SortCoins` overflow tail
    /// runs `DoCoins` -> `SetDefaults(type + 1)` / `TurnToAir`, whose
    /// `ResetStats` clears `favorited` (`Item.cs:41237`): the converted slot
    /// must be pruned from the positional `favorites` set.
    #[test]
    fn a5_c0755_deposit_coin_overflow_prunes_converted_slot_favorite() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        coins[0] = slot(71, 99); // coin row 0 = wire slot 50
        let mut favorites = vec![50usize];
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut on_fill = |_: u16, _: u32, _: bool| {};
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            let left = deposit_coin_overflow(
                &mut inv, 71, 1, None, false, &mut audio, &mut rng,
                Some(&mut favorites), &mut on_fill,
            );
            assert_eq!(left, 0, "the copper unit merged into the 99 stack");
            assert_eq!(inv.get(50).kind, 72, "the 100 stack rolled over to silver");
            assert_eq!(inv.get(50).count, 1);
        }
        assert!(favorites.is_empty(), "converted slot lost its favorite bit");
    }

    /// c5904/c5905/c5899 — the empty-slot fill mirrors
    /// `GetItem_FillEmptyInventorySlot`'s `inventory[i].type != 0` gate
    /// (`Player.cs:39943`): a phantom slot (kind > 0, count == 0) is NOT
    /// overwritten. The `GetItem` vault tail (`Player.cs:39784-39787`) then
    /// stores the remainder in `bank4` (`void_vault_take`) when enabled.
    #[test]
    fn coin_overflow_skips_phantoms_and_uses_the_void_vault_tail() {
        let mut grid = [slot(2, 999); crate::item::INV];
        let mut coins = [slot(2, 999); crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[20] = slot(3, 0); // phantom: occupied for C# (`type != 0`)
        let mut vault = [EMPTY_SLOT; crate::bank::BANK_SLOTS];
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut fills: Vec<(u16, u32, bool)> = Vec::new();
        let mut on_fill = |kind: u16, moved: u32, to_vault: bool| fills.push((kind, moved, to_vault));
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            let left = deposit_coin_overflow(
                &mut inv, 71, 5, Some(&mut vault), true, &mut audio, &mut rng, None, &mut on_fill,
            );
            assert_eq!(left, 0, "the vault swallowed the remainder");
            assert_eq!(*inv.get(20), slot(3, 0), "the phantom slot stayed occupied");
        }
        assert_eq!(vault[0].kind, 71);
        assert_eq!(vault[0].count, 5, "bank4 took the coin remainder");
        assert_eq!(fills, vec![(71, 5, true)], "one vault fill reported");
    }

    /// A08-0243 — the vault tail raises one `ItemPickupToVoidContainer` popup
    /// per accepted vault slot with that slot's portion
    /// (`Player.cs:39842`/`:39854`/`:39930`): a partial occupied merge plus
    /// the empty-slot remainder report `(40, 30)`, not one summed `70`.
    #[test]
    fn a08_0243_vault_tail_popup_per_accepted_slot() {
        let mut grid = [slot(2, 999); crate::item::INV];
        let mut coins = [slot(2, 999); crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        let mut vault = [EMPTY_SLOT; crate::bank::BANK_SLOTS];
        vault[0] = slot(71, 60); // partial copper stack (max 100)
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut fills: Vec<(u16, u32, bool)> = Vec::new();
        let mut on_fill = |kind: u16, moved: u32, to_vault: bool| fills.push((kind, moved, to_vault));
        {
            let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
            let left = deposit_coin_overflow(
                &mut inv, 71, 70, Some(&mut vault), true, &mut audio, &mut rng, None, &mut on_fill,
            );
            assert_eq!(left, 0, "partial vault slot + empty vault slot swallowed the remainder");
        }
        assert_eq!(vault[0].count, 100, "occupied vault slot topped up to maxStack");
        assert_eq!(vault[1].kind, 71);
        assert_eq!(vault[1].count, 30, "empty vault slot took the rest");
        assert_eq!(
            fills,
            vec![(71, 40, true), (71, 30, true)],
            "one popup per accepted vault slot with its portion"
        );
    }

    /// `cmp_name`'s `OrdinalIgnoreCase` fold (`ItemSorting.cs:1068`): UTF-16
    /// code-unit ordinal compare over invariant simple upper-casing, not
    /// ASCII-only. Cyrillic `ё` (U+0451) folds to `Ё` (U+0401), so it sorts
    /// before `я` (U+044F → `Я` U+042F), as C# does; ASCII-only lowercasing
    /// left `ё` (0x451) after `я` (0x44F).
    #[test]
    fn ordinal_ignore_case_units_folds_non_ascii() {
        assert_eq!(ordinal_ignore_case_units("Ё"), ordinal_ignore_case_units("ё"));
        assert_eq!(ordinal_ignore_case_units("Я"), ordinal_ignore_case_units("я"));
        assert!(
            ordinal_ignore_case_units("ё") < ordinal_ignore_case_units("я"),
            "C# U+0401 < U+042F"
        );
        assert_eq!(
            ordinal_ignore_case_units("Band of Regeneration"),
            ordinal_ignore_case_units("band of regeneration")
        );
        // A multi-char full uppercase expansion (`ß` -> `SS`) is not an
        // ordinal one-code-unit fold.
        assert_eq!(ordinal_ignore_case_units("ß"), ordinal_ignore_case_units("ß"));
        assert_ne!(ordinal_ignore_case_units("ß"), ordinal_ignore_case_units("ss"));
        // .NET's invariant table folds 1:1 what `char::to_uppercase` expands:
        // U+1F80 -> U+1F88 (so the pair compares equal, as
        // `[string]::Compare(.., OrdinalIgnoreCase)` does), while a non-BMP
        // pair (Deseret U+10428 / U+10400) is surrogate code units and is not
        // folded.
        assert_eq!(
            ordinal_ignore_case_units("\u{1F80}"),
            ordinal_ignore_case_units("\u{1F88}")
        );
        assert_ne!(
            ordinal_ignore_case_units("\u{10428}"),
            ordinal_ignore_case_units("\u{10400}")
        );
        // Windows invariant leaves dotless i and final sigma unfolded.
        assert_ne!(ordinal_ignore_case_units("ı"), ordinal_ignore_case_units("I"));
        assert_ne!(ordinal_ignore_case_units("ς"), ordinal_ignore_case_units("σ"));
    }

    /// `SortCoins` bails when the occupied coin slots are fewer than the
    /// needed stacks (`:1745-1748`).
    #[test]
    fn w4_g21_sort_coins_bails_when_too_few_slots() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        // 99999999 copper needs many stacks but only one coin slot is occupied.
        grid[10] = slot(71, 9999);
        let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
        let before = *inv.get(10);
        let (overflow, cleared) = sort_coins(&mut inv);
        assert!(overflow.is_empty());
        assert!(cleared.is_empty(), "the bail cleared no slot and reset no favorite");
        assert_eq!(*inv.get(10), before, "the consolidation bailed, nothing moved");
    }

    /// `SortCoins`' bail (`:1745-1748`) returns before `TurnToAir`, so no coin
    /// slot favorite is cleared (`sort_inventory`'s cleared list stays empty).
    #[test]
    fn w4_g21_sort_inventory_bail_clears_no_coin_favorite() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[10] = slot(71, 9999);
        let before = grid[10];
        // The favorite predicate reports grid[10] (a starred coin stack).
        let awkward_fav = |i: usize| i == 10;
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut no_fill = |_: u16, _: u32, _: bool| {};
        let (_overflow, _glow, cleared) = sort_inventory(
            &mut grid,
            &mut coins,
            &mut ammo,
            &awkward_fav,
            false,
            [1.0; 4],
            None,
            false,
            &mut audio,
            &mut rng,
            None,
            &mut no_fill,
        );
        assert!(cleared.is_empty(), "occupied < needed bailed before TurnToAir");
        assert_eq!(grid[10], before, "the favorite coin stack survived the bail");
    }

    /// `SortInventory` ignores the hotbar 0..9 (`:1625`): a hotbar stack stays
    /// put while the storage rows reorder.
    #[test]
    fn w4_g21_sort_inventory_leaves_the_hotbar_alone() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[0] = slot(9, 50); // hotbar wood
        grid[10] = slot(2, 30); // storage stone
        grid[11] = slot(9, 20); // storage wood
        let mut audio = crate::audio::Audio::default();
        let mut rng = tr_core::UnifiedRandom::default();
        let mut no_fill = |_: u16, _: u32, _: bool| {};
        sort_inventory(
            &mut grid,
            &mut coins,
            &mut ammo,
            &|_| false,
            false,
            [1.0; 4],
            None,
            false,
            &mut audio,
            &mut rng,
            None,
            &mut no_fill,
        );
        assert_eq!(grid[0], slot(9, 50), "the hotbar wood stayed");
        // The storage rows sorted: wood (9) and stone (2) reorder by layer.
        assert!(!is_empty(&grid[10]) && !is_empty(&grid[11]));
    }

    /// The C# `SetupWhiteLists` assert (`ItemSorting.cs:1409`): no item type is
    /// claimed by `Last - Not Trash` — every non-trash type has an earlier home.
    #[test]
    fn setup_whitelists_covers_every_item() {
        let layer_of = layer_of_table();
        let last_not_trash = SETUP_LAYERS.len() - 2; // 50
        for (t, &li) in layer_of.iter().enumerate() {
            assert_ne!(
                li as usize,
                last_not_trash,
                "type {t} ({}) fell through to Last - Not Trash",
                crate::itemdata::ITEMS[t].name
            );
        }
    }

    #[test]
    fn compare_with_priority_set_orders_listed_before_unlisted() {
        let set = &SORTING_PRIORITY_MISC_GEMS; // default -1, ids 999/182/...
        assert_eq!(compare_with_priority_set(set, 999, 3), Ordering::Less);
        assert_eq!(compare_with_priority_set(set, 3, 999), Ordering::Greater);
        assert_eq!(compare_with_priority_set(set, 3, 4), Ordering::Equal);
        assert_eq!(compare_with_priority_set(set, 182, 999), Ordering::Greater);
    }

    #[test]
    fn merges_partial_stacks_of_the_same_item() {
        // Two Dirt Blocks (id 2, max stack 9999) merge into one.
        let mut inv = [EMPTY_SLOT; 4];
        inv[0] = slot(2, 100);
        inv[1] = slot(2, 50);
        sort(&mut inv, &[], false, [1.0; 4]);
        assert_eq!(inv[0].kind, 2);
        assert_eq!(inv[0].count, 150);
        assert!(is_empty(&inv[1]), "the drained stack became air");
    }

    #[test]
    fn orders_layers_then_compacts_into_low_slots() {
        // A sword (id 24, melee damage) and a dirt block (id 2). The weapon layer
        // claims the sword first, so it lands in slot 0 and the block in slot 1.
        let mut inv = [EMPTY_SLOT; 4];
        inv[0] = slot(2, 10); // Dirt Block — Last - Tiles (Common)
        inv[1] = slot(24, 1); // Wood Sword? (a melee weapon) — Weapons - Melee
        sort(&mut inv, &[], false, [1.0; 4]);
        assert_eq!(inv[0].kind, 24, "the weapon sorts before the block");
        assert_eq!(inv[1].kind, 2);
        assert!(is_empty(&inv[2]));
    }

    /// W4-g56 — the Sort-feedback glow (`ItemSorting.cs:1523-1540`): with
    /// `with_feedback` true the write-back emits one `(slot, hue)` pair per
    /// written slot, the hue ramping by layer band (`num3 = 1/counts.Count`,
    /// `num4 = num3/2`, `+num3` per exhausted band). Two layers (melee weapon +
    /// tiles) → `num3 = 0.5`, the first band's hue 0.25, the second 0.75. With
    /// `with_feedback` false the vec is empty (the order is unchanged).
    #[test]
    fn w4_g56_the_sort_feedback_emits_the_layer_band_hues() {
        let mut inv = [EMPTY_SLOT; 4];
        inv[0] = slot(2, 10); // dirt — the tiles band
        inv[1] = slot(24, 1); // the melee weapon band
        let glow = sort(&mut inv, &[], true, [1.0; 4]);
        assert_eq!(glow.len(), 2, "one pair per written slot");
        // The weapon sorts to slot 0 (first band, hue 0.25), dirt to slot 1
        // (second band, hue 0.75).
        assert_eq!(glow[0].0, 0);
        assert!((glow[0].1 - 0.25).abs() < 1e-6, "the first band hue num3/2");
        assert_eq!(glow[1].0, 1);
        assert!((glow[1].1 - 0.75).abs() < 1e-6, "the second band hue +num3");
        // The no-feedback run emits nothing.
        let mut inv2 = [EMPTY_SLOT; 4];
        inv2[0] = slot(2, 10);
        inv2[1] = slot(24, 1);
        assert!(sort(&mut inv2, &[], false, [1.0; 4]).is_empty());
    }

    /// `SetupWhiteLists` keys `_layerIndexForItemType` on the post-`netDefaults`
    /// type (`ItemSorting.cs:1332-1349`): the 1803-1807 key moulds rewrite to
    /// 1533-1537 (`Item.cs:41107-41110`) and the `Deprecated` set goes to air
    /// (`:41112-41115`), so `GetSortingLayerIndex` answers the `int[]` default
    /// 0 for them while the canonical 1533 still lands in Tools - Keys (15).
    #[test]
    fn sorting_layer_index_skips_redirected_and_deprecated_ids() {
        assert_eq!(sorting_layer_index(1533), 15);
        assert_eq!(sorting_layer_index(1803), 0);
        assert_eq!(sorting_layer_index(1807), 0);
        assert_eq!(sorting_layer_index(2773), 0); // Deprecated (ItemID.cs:1098)
        assert_eq!(sorting_layer_index(6160), 0);
    }

    /// A5 C0753 - `Item.netDefaults(226)` redirects to type 227
    /// (`Item.cs:3747-3749`), so `SetupWhiteLists` never stores 226 in
    /// `_layerIndexForItemType` (its default 0) while 227 keeps its layer.
    #[test]
    fn a5_c0753_sorting_layer_226_redirect_keeps_default_zero() {
        assert_eq!(sorting_layer_index(226), 0, "226 redirected to 227; default 0");
        assert_eq!(sorting_layer_index(227), 29, "the canonical 227 is Potions - Life");
    }

    /// `Player.DoCoins` (`Player.cs:39635-39651`): a 100-coin slot upgrades to
    /// one of the next tier and merges into the first roomy slot of that tier
    /// below 54 (recursing when that slot hits 100), and the source turns air.
    /// The C# no-break tail (stack++ on later type-0 slots) stays unmirrored,
    /// as in `item::do_coins`.
    #[test]
    fn do_coins_upgrades_and_chains_the_merge_into_the_next_tier() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        grid[3] = slot(71, 100); // 100 copper -> 1 silver
        grid[5] = slot(72, 99); // fills to 100 silver -> 1 gold
        grid[7] = slot(73, 10); // 11 gold
        let mut inv = InvView { grid: &mut grid, coins: &mut coins, ammo: &mut ammo };
        do_coins(&mut inv, 3, None);
        assert!(is_empty(inv.get(3)), "the upgraded source turned air");
        assert!(is_empty(inv.get(5)), "the filled silver slot rolled over to air");
        assert_eq!(inv.get(7).kind, 73);
        assert_eq!(inv.get(7).count, 11, "the rolled-over gold merged into the gold stack");
        assert!(is_empty(inv.get(4)) && is_empty(inv.get(6)), "untouched air stays air");
    }

    /// A10-0017 — `ItemSorting.cs:1036/1047/1132`: the live `rare` filter and
    /// `value` compares read the variant-layered row (`registry::item`),
    /// while the `OriginalRarity` compares stay on the content sample (`def`).
    #[test]
    fn a10_0017_last_materials_and_trash_use_variant_value_and_rare() {
        let _variants = crate::registry::TestVariantGuard::new();
        let layer = |name: &str| {
            SETUP_LAYERS.iter().find(|l| l.name == name).expect(name)
        };
        let materials = layer("Last - Materials");
        let trash = layer("Last - Trash");
        // Base rows: 112 (Flower of Fire) value 125000 rare 3, 725 (Ice Bow)
        // value 250000 rare 5, 219 (Phoenix Blaster) value 175000 rare 3.
        assert_eq!((def(112).value, def(112).rare), (125000, 3));
        assert_eq!((materials.compare)(&slot(112, 1), &slot(219, 1)), Ordering::Greater);
        assert_eq!((materials.compare)(&slot(725, 1), &slot(112, 1)), Ordering::Less);
        assert_eq!((trash.compare)(&slot(112, 1), &slot(725, 1)), Ordering::Greater);

        // Remix: 112 Stronger (rare 6, value 500000; `Item.cs:2495-2502`) and
        // 725 Weaker (rare 1, value 100000, `Item.cs:35406`).
        crate::registry::install_variant_flags(crate::variants::SeedFlags {
            remix_world: true,
            ..crate::variants::SeedFlags::none()
        });
        assert_eq!((materials.compare)(&slot(112, 1), &slot(219, 1)), Ordering::Less);
        // `OriginalRarity` stays the content sample: 725 (base rare 5) still
        // leads 219 (base rare 3) although the variant's live rare is 1.
        assert_eq!((materials.compare)(&slot(725, 1), &slot(219, 1)), Ordering::Less);
        assert_eq!((trash.compare)(&slot(112, 1), &slot(725, 1)), Ordering::Less);
        assert_eq!((trash.compare)(&slot(725, 1), &slot(112, 1)), Ordering::Greater);
        // The live row itself carries the variant rarity (1) the `rare != -1`
        // Last - Materials filter reads.
        assert_eq!(crate::prefix::prefixed_stats_of(live_def(725), 0).rare, 1);
        assert!((materials.filter)(&slot(725, 1)));
    }
}
