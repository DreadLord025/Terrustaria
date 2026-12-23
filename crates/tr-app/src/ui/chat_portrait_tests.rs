//! The chat-portrait witnesses (W4-g58 retire, WRITTEN NOT RUN): the
//! provider resolution + the shimmer gate + the hop-lift anchor (the
//! draw needs the atlas — the retail-content tests' lane).

use super::chat_portrait::{portrait_anchor, portrait_arms};
use super::chat_portrait_data::{is_shimmer_variant, packed_sheet_names, portrait_sheet_name};
use crate::npc::{Npc, NpcKind};
use glam::Vec2;

/// The provider table resolves every ported talkable kind, the shimmer
/// condition swaps the stem, and the Zoologist's four-way selector
/// follows the C#'s entry order (`NPCID.cs:330-334`).
#[test]
fn the_provider_resolves_the_roster_and_the_conditions() {
    assert_eq!(
        portrait_sheet_name(NpcKind::Merchant, false, false, 0).as_deref(),
        Some("Portrait_Merchant")
    );
    assert_eq!(
        portrait_sheet_name(NpcKind::Merchant, true, false, 0).as_deref(),
        Some("Portrait_Merchant_shimmer")
    );
    // No row: the bound forms + the wild kinds return None.
    assert_eq!(portrait_sheet_name(NpcKind::BoundWizard, false, false, 0), None);
    assert_eq!(portrait_sheet_name(NpcKind::Slime, false, false, 0), None);
    // The Zoologist selector: shimmer-first, then plain lycanthrope.
    for (sh, ly, want) in [
        (false, false, "Portrait_Zoologista"),
        (false, true, "Portrait_Zoologistb"),
        (true, false, "Portrait_Zoologista_shimmer"),
        (true, true, "Portrait_Zoologistb_shimmer"),
    ] {
        assert_eq!(
            portrait_sheet_name(NpcKind::Zoologist, sh, ly, 0).as_deref(),
            Some(want)
        );
    }
    // Town slimes (`NPCID.cs:335-366`): one plain sheet each.
    for (kind, want) in [
        (NpcKind::TownSlimePurple, "Portrait_SlimeClumsy"),
        (NpcKind::TownSlimeGreen, "Portrait_SlimeCool"),
        (NpcKind::TownSlimeRainbow, "Portrait_SlimeDiva"),
        (NpcKind::TownSlimeOld, "Portrait_SlimeElder"),
        (NpcKind::TownSlimeYellow, "Portrait_SlimeMystic"),
        (NpcKind::TownSlimeBlue, "Portrait_SlimeNerdy"),
        (NpcKind::TownSlimeCopper, "Portrait_SlimeSquire"),
        (NpcKind::TownSlimeRed, "Portrait_SlimeSurly"),
    ] {
        assert!(!is_shimmer_variant(&Npc::new(kind, 0.0, 0.0, 1, 0.0)));
        assert_eq!(
            portrait_sheet_name(kind, false, false, 0).as_deref(),
            Some(want),
            "{kind:?} slime portrait"
        );
    }
    // Town pets (`NPCID.cs:368-390`): VariantPortraitCondition(0..5) +
    // the .Default arm for out-of-range variation.
    for (kind, variants, default) in [
        (
            NpcKind::TownDog,
            [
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
            NpcKind::TownCat,
            [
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
            NpcKind::TownBunny,
            [
                "Portrait_Bunny_White",
                "Portrait_Bunny_Angora",
                "Portrait_Bunny_Dutch",
                "Portrait_Bunny_Flemish",
                "Portrait_Bunny_Lop",
                "Portrait_Bunny_Silver",
            ],
            "Portrait_Bunny_Angora",
        ),
    ] {
        for (i, want) in variants.iter().enumerate() {
            assert_eq!(
                portrait_sheet_name(kind, false, false, i as i32).as_deref(),
                Some(*want)
            );
        }
        assert_eq!(
            portrait_sheet_name(kind, false, false, 6).as_deref(),
            Some(default)
        );
        assert_eq!(
            portrait_sheet_name(kind, false, false, -1).as_deref(),
            Some(default)
        );
    }
    // Every ported talkable kind has a row (the always-true TryGetValue
    // gate the hop port relies on, research/240 §4).
    for kind in [
        NpcKind::Guide, NpcKind::Merchant, NpcKind::Nurse, NpcKind::ArmsDealer,
        NpcKind::Dryad, NpcKind::Demolitionist, NpcKind::Clothier,
        NpcKind::GoblinTinkerer, NpcKind::Painter, NpcKind::WitchDoctor,
        NpcKind::TravellingMerchant, NpcKind::Angler, NpcKind::Stylist,
        NpcKind::TaxCollector, NpcKind::Golfer, NpcKind::Zoologist,
        NpcKind::Princess, NpcKind::DyeTrader, NpcKind::PartyGirl,
        NpcKind::Wizard, NpcKind::Mechanic,
        NpcKind::TownCat, NpcKind::TownDog, NpcKind::TownBunny,
        NpcKind::TownSlimeBlue, NpcKind::TownSlimeGreen, NpcKind::TownSlimeOld,
        NpcKind::TownSlimePurple, NpcKind::TownSlimeRainbow,
        NpcKind::TownSlimeRed, NpcKind::TownSlimeYellow, NpcKind::TownSlimeCopper,
    ] {
        assert!(
            portrait_sheet_name(kind, false, false, 0).is_some(),
            "{kind:?} must carry an NPCPortraits row"
        );
    }
    // The packing expansion covers every resolvable name exactly once
    // (29 human rows + 29 shimmer twins + the Zoologist b pair = 60,
    // + 8 town slimes + 3 pets × 6 variant sheets = 86;
    // `NPCID.cs:216-391`).
    let packed = packed_sheet_names();
    assert_eq!(packed.len(), 86);
    let mut sorted = packed.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), packed.len(), "no duplicate sheet names");
    for kind in [NpcKind::Merchant, NpcKind::Zoologist, NpcKind::Guide, NpcKind::TownDog] {
        for (sh, ly, vi) in [
            (false, false, 0),
            (true, false, 0),
            (false, true, 0),
            (true, true, 0),
            (false, false, 1),
            (false, false, 5),
        ] {
            let name = portrait_sheet_name(kind, sh, ly, vi).unwrap();
            assert!(packed.contains(&name), "{name} must be packed");
        }
    }
}

/// `IsShimmerVariant` (`NPC.cs:6744-6754`): variation 1 AND the
/// transform set — variation 0/2 never shimmer, a non-transform kind
/// fails the set arm.
#[test]
fn the_shimmer_gate_needs_variation_one_and_the_transform_set() {
    let mut n = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
    n.variation_index = 1;
    assert!(is_shimmer_variant(&n), "17 is in ShimmerTownTransform");
    n.variation_index = 0;
    assert!(!is_shimmer_variant(&n));
    n.variation_index = 2;
    assert!(!is_shimmer_variant(&n));
    let mut s = Npc::new(NpcKind::Slime, 0.0, 0.0, 1, 0.0);
    s.variation_index = 1;
    assert!(!is_shimmer_variant(&s), "the Slime has no transform row");
}

/// The anchor is the panel top-left + (-62, 62) with the hop lift on y
/// (`Main.cs:41406-41407`; hop lift `:41425-41431`, num4 gate `:41411-41415`); frame 0 rests at the anchor (ease 1 →
/// lift 0 - the -14 is only the amplitude, e.g. -10.71875 at frame 10);
/// frame 80+ clamps to 0 and the num4 gate (120+) rests at 0.
#[test]
fn the_anchor_rides_the_hop_lift() {
    let tl = Vec2::new(710.0, 100.0);
    assert_eq!(portrait_anchor(tl, 80), Vec2::new(648.0, 162.0));
    // Frame 0: `BounceEaseOut(0)` = 1 (`Utils.cs:360-363`), so the lift is
    // `-14 * (1 - 1)` = 0 - the resting anchor.
    assert_eq!(portrait_anchor(tl, 0), Vec2::new(648.0, 162.0));
    let f10 = portrait_anchor(tl, 10);
    assert!((f10.y - (162.0 - 10.71875)).abs() < 1e-4);
    assert_eq!(portrait_anchor(tl, 120), Vec2::new(648.0, 162.0));
    assert_eq!(portrait_anchor(tl, 1000), Vec2::new(648.0, 162.0));
}

/// `Main.DrawNPCPortrait` (`Main.cs:41388-41527`): Disabled draws neither;
/// Detailed draws the window + sprite; CloseUp/FullBodyRetro still draw the
/// window/backdrop and the name label — only the Detailed sprite sheet is
/// mode-gated (K8-20).
#[test]
fn the_mode_arms_keep_the_window_for_closeup_and_fullbody() {
    assert_eq!(portrait_arms(3), (false, false)); // Disabled
    assert_eq!(portrait_arms(0), (true, true)); // Detailed
    assert_eq!(portrait_arms(1), (true, false)); // CloseUp: window only
    assert_eq!(portrait_arms(2), (true, false)); // FullBodyRetro
}
