//! The chat-portrait provider half (W4-g58 retire) — the
//! `NPCID.Sets.NPCPortraits` rows (`NPCID.cs:216-391`) for the ported
//! roster + the selector resolution (`NPCPortraitSelector.
//! GetFirstValidatedEntry`, `NPCID.cs:130-140`) + the shimmer condition
//! (`NPC.ShimmeredPortraitCondition`, `NPCID.cs:4951-4959`, via
//! `NPC.IsShimmerVariant`, `NPC.cs:6744-6754`). The DRAW rides
//! [`super::chat_portrait`]; the hop STATE is `ui::npc_chat`'s
//! (`portrait_hop_lift`, research/240 §4).

use crate::npc::{Npc, NpcKind};

/// The `NPCPortraits` rows for the ported roster: `(NPCID, base sheet
/// stem, has a _shimmer variant)`. All three of the table's town humans are
/// ported and carry rows here: Steampunker (178) and Cyborg (209)
/// (`NpcKind::Steampunker`/`Cyborg`, `npc/data.rs:8521-8522`) and the
/// Tavernkeep (550) (`NpcKind::DD2Bartender`, `npc/data.rs:11701`, the same
/// kind `bestiary_roster.rs:452` lists at net id 550). The bound/sleeping
/// forms ride their roster lanes; the 8 town slimes and the 3 town pets
/// (Dog 638, Cat 637, Bunny 656) carry rows too, the pets selected through
/// `VariantPortraitCondition` (see [`VARIANT_ROWS`]). The
/// Zoologist's four-way lycanthrope selector (`:330-334`) resolves in
/// [`portrait_sheet_name`].
pub(crate) const PORTRAIT_ROWS: &[(u16, &str, bool)] = &[
    (17, "Portrait_Merchant", true),
    (18, "Portrait_Nurse", true),
    (19, "Portrait_ArmsDealer", true),
    (20, "Portrait_Dryad", true),
    (22, "Portrait_Guide", true),
    (37, "Portrait_OldMan", true),
    (38, "Portrait_Demolitionist", true),
    (54, "Portrait_Clothier", true),
    (107, "Portrait_GoblinTinkerer", true),
    (108, "Portrait_Wizard", true),
    (124, "Portrait_Mechanic", true),
    (142, "Portrait_Santa", true),
    (160, "Portrait_Truffle", true),
    (178, "Portrait_Steampunker", true),
    (207, "Portrait_DyeTrader", true),
    (208, "Portrait_PartyGirl", true),
    (209, "Portrait_Cyborg", true),
    (227, "Portrait_Painter", true),
    (228, "Portrait_WitchDoctor", true),
    (229, "Portrait_Pirate", true),
    (353, "Portrait_Stylist", true),
    (368, "Portrait_TravellingMerchant", true),
    (369, "Portrait_Angler", true),
    (441, "Portrait_TaxCollector", true),
    (453, "Portrait_SkeletonMerchant", true),
    (550, "Portrait_Tavernkeep", true),
    (588, "Portrait_Golfer", true),
    (633, "Portrait_Zoologista", true),
    (663, "Portrait_Princess", true),
    // Town slimes (`NPCID.cs:335-366`) — plain rows, no shimmer twin.
    (680, "Portrait_SlimeClumsy", false),
    (678, "Portrait_SlimeCool", false),
    (681, "Portrait_SlimeDiva", false),
    (679, "Portrait_SlimeElder", false),
    (683, "Portrait_SlimeMystic", false),
    (670, "Portrait_SlimeNerdy", false),
    (684, "Portrait_SlimeSquire", false),
    (682, "Portrait_SlimeSurly", false),
    // Town pets (`NPCID.cs:368-390`) — the stem is the `.Default` sheet; the
    // `VariantPortraitCondition` arms live in [`VARIANT_ROWS`].
    (638, "Portrait_Dog_Labrador", false),
    (637, "Portrait_Cat_Black", false),
    (656, "Portrait_Bunny_Angora", false),
];

/// The `VariantPortraitCondition(0..5)` arms for the three town pets
/// (`NPCID.cs:368-390`; the condition is `NPCID.cs:143-161`, `:4946-4949`):
/// `(NPCID, sheet stems by townNpcVariationIndex 0..5, .Default stem)`.
const VARIANT_ROWS: &[(u16, &[&str], &str)] = &[
    (
        638,
        &[
            "Portrait_Dog_Labrador",
            "Portrait_Dog_PitBull",
            "Portrait_Dog_Beagle",
            "Portrait_Dog_Corgi",
            "Portrait_Dog_Dalmatian",
            "Portrait_Dog_Husky",
        ],
        "Portrait_Dog_Labrador",
    ),
    (
        637,
        &[
            "Portrait_Cat_Siamese",
            "Portrait_Cat_Black",
            "Portrait_Cat_Orangetabby",
            "Portrait_Cat_RussianBlue",
            "Portrait_Cat_Silver",
            "Portrait_Cat_White",
        ],
        "Portrait_Cat_Black",
    ),
    (
        656,
        &[
            "Portrait_Bunny_White",
            "Portrait_Bunny_Angora",
            "Portrait_Bunny_Dutch",
            "Portrait_Bunny_Flemish",
            "Portrait_Bunny_Lop",
            "Portrait_Bunny_Silver",
        ],
        "Portrait_Bunny_Angora",
    ),
];

/// The provider's resolved sheet name — the FIRST entry whose condition
/// holds, else the default (`NPCID.cs:130-140`). `shimmered` is the
/// `ShimmeredPortraitCondition` (`NPCID.cs:4951-4959`); `lycanthrope` is
/// the Zoologist's `ShouldBestiaryGirlBeLycantrope` arm (`:330-334` —
/// shimmer first, then the plain `Portrait_Zoologistb`, then defaults);
/// `variation_index` is `townNpcVariationIndex` for the town pets'
/// `VariantPortraitCondition` arms (`:368-390`).
/// `None` = no row (the C#'s `npcChatPortrait == null` early return,
/// `Main.cs:41395-41399`).
pub(crate) fn portrait_sheet_name(
    kind: NpcKind,
    shimmered: bool,
    lycanthrope: bool,
    variation_index: i32,
) -> Option<String> {
    let id = kind.cs_id();
    let (_, stem, has_shimmer) = PORTRAIT_ROWS.iter().find(|(row, _, _)| *row == id)?;
    if id == 633 {
        // The four-way selector's entry order (`NPCID.cs:330-334`).
        return Some(match (shimmered, lycanthrope) {
            (true, false) => "Portrait_Zoologista_shimmer".to_string(),
            (true, true) => "Portrait_Zoologistb_shimmer".to_string(),
            (false, true) => "Portrait_Zoologistb".to_string(),
            (false, false) => "Portrait_Zoologista".to_string(),
        });
    }
    if let Some((_, variants, default)) = VARIANT_ROWS.iter().find(|(row, _, _)| *row == id) {
        // `VariantPortraitCondition(i)` checks `townNpcVariationIndex == i`
        // (`NPCID.cs:152-160`); any other value falls to `.Default`.
        let picked = usize::try_from(variation_index)
            .ok()
            .and_then(|i| variants.get(i).copied())
            .unwrap_or(*default);
        return Some(picked.to_string());
    }
    Some(if shimmered && *has_shimmer {
        format!("{stem}_shimmer")
    } else {
        stem.to_string()
    })
}

/// `IsShimmerVariant` for a live NPC (`NPC.cs:6744-6754`): variation 1
/// AND the `ShimmerTownTransform` set (`npc_ai_town`'s port). The
/// persisted `App.shimmered_npcs` bitmap is the save-side mirror.
pub(crate) fn is_shimmer_variant(npc: &Npc) -> bool {
    npc.variation_index == 1
        && crate::npc_ai_town::shimmer_town_transform(npc.kind.cs_id() as i32)
}

/// Every sheet name the loader must pack for [`PORTRAIT_ROWS`] — the
/// base stems + their `_shimmer` twins + the Zoologist `b` pair + the town
/// pets' six `VariantPortraitCondition` sheets each (the assets loader and
/// the Lookups builder share this expansion).
pub(crate) fn packed_sheet_names() -> Vec<String> {
    PORTRAIT_ROWS
        .iter()
        .flat_map(|(id, stem, has_shimmer)| {
            if let Some((_, variants, _)) = VARIANT_ROWS.iter().find(|(row, _, _)| row == id) {
                return variants.iter().map(|s| (*s).to_string()).collect();
            }
            let mut names = vec![stem.to_string()];
            if *has_shimmer {
                names.push(format!("{stem}_shimmer"));
            }
            if *stem == "Portrait_Zoologista" {
                names.push("Portrait_Zoologistb".to_string());
                names.push("Portrait_Zoologistb_shimmer".to_string());
            }
            names
        })
        .collect()
}
