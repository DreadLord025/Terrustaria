//! The chat-portrait witnesses (W4-g58 retire, WRITTEN NOT RUN): the
//! provider resolution + the shimmer gate + the hop-lift anchor (the
//! draw needs the atlas — the retail-content tests' lane).

use super::chat_portrait::{
    diva_body_tint, portrait_anchor, portrait_arms, portrait_party_hat_color, PortraitEnv,
};
use super::chat_portrait_data::{is_shimmer_variant, packed_sheet_names, portrait_sheet_name};
use crate::npc::{Npc, NpcKind};
use crate::party_hat::party_hat_color;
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

/// A08-0118 — `DrawNPCDirect` calls `DrawNPCExtras` for `aiStyle == 7`
/// (`Main.cs:26897-26900`) and `UsesPartyHat` admits a portrait dummy
/// (`!IsAPortraitDummy && IsABestiaryIconDummy` only rejects plain bestiary
/// dummies, `NPC.cs:67488-67494`): a town NPC/pet/slime wears its
/// birthday-party hat on the CloseUp/FullBodyRetro dummy, hashed from
/// `whoAmI` + `GivenOrTypeName` + `moonPhase`/`dayTime`.
#[test]
fn a08_0118_portrait_dummy_wears_the_party_hat() {
    let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
    crate::lang::init(tr_core::localization::GameCulture::English);
    let party = PortraitEnv {
        party_is_up: true,
        moon_phase: 2,
        day_time: true,
        global_time: 0.0,
    };
    let off = PortraitEnv {
        party_is_up: false,
        ..party
    };
    let mut merchant = Npc::new(NpcKind::Merchant, 0.0, 0.0, 0, 0.0);
    merchant.slot = 5;
    assert_eq!(
        portrait_party_hat_color(&merchant, party),
        Some(party_hat_color("Merchant", 5, 2, true))
    );
    assert_eq!(portrait_party_hat_color(&merchant, off), None, "no party, no hat");
    // `GivenOrTypeName`: a given name replaces the type name (`NPC.cs:67501-67505`).
    merchant.given_name = "Bob".into();
    assert_eq!(
        portrait_party_hat_color(&merchant, party),
        Some(party_hat_color("Bob", 5, 2, true))
    );
    // Tax Collector (441) / Zoologist (633) never hat; the Dryad's shimmer
    // variation 1 skips it (`NPC.cs:67476-67483`); a town pet wears one.
    for kind in [NpcKind::TaxCollector, NpcKind::Zoologist] {
        let n = Npc::new(kind, 0.0, 0.0, 0, 0.0);
        assert_eq!(portrait_party_hat_color(&n, party), None, "{kind:?}");
    }
    let mut dryad = Npc::new(NpcKind::Dryad, 0.0, 0.0, 0, 0.0);
    dryad.variation_index = 1;
    assert_eq!(portrait_party_hat_color(&dryad, party), None);
    dryad.variation_index = 0;
    assert!(portrait_party_hat_color(&dryad, party).is_some());
    let pet = Npc::new(NpcKind::TownCat, 0.0, 0.0, 0, 0.0);
    assert!(portrait_party_hat_color(&pet, party).is_some());
    // The draw pass threads whoAmI and calls the hat pass after the body.
    let src = include_str!("chat_portrait.rs");
    assert!(src.contains("dummy.slot = npc.slot;"));
    assert!(src.contains("draw_party_hat(r, lookups, &dummy, env, fh);"));
}

/// A08-0306 — Diva Slime (681) on the portrait dummy: the Extra[250] overlay
/// is packed and drawn at the body rect (`Main.cs:27878-27880`), and the
/// RainbowTownSlime shader's documented HSL stand-in (0.4 white lift from
/// `NPC.GetAlpha`, `NPC.cs:94756-94759`) tints the body (`docs/ANALYSIS.md`,
/// audit 4 c19939-c19941).
#[test]
fn a08_0306_diva_slime_overlay_and_hue_tint() {
    assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_250"));
    let src = include_str!("chat_portrait.rs");
    assert!(src.contains("lookups.extra_250.as_ref()"));
    assert!(src.contains("if net_id == 681 {"));
    // h = 0 is pure red, lifted 40 % toward white.
    let red = diva_body_tint(681, 0.0);
    assert!((red[0] - 1.0).abs() < 1e-6, "{red:?}");
    assert!((red[1] - 0.4).abs() < 1e-6, "{red:?}");
    assert!((red[2] - 0.4).abs() < 1e-6, "{red:?}");
    assert_eq!(red[3], 1.0);
    // Every other portrait kind stays plain White (683 included: its
    // GetAlpha blue clamp returns White for the bestiary/portrait dummy).
    assert_eq!(diva_body_tint(124, 0.0), [1.0; 4]);
    assert_eq!(diva_body_tint(683, 0.0), [1.0; 4]);
}

/// A08-0307 — the shimmer Mechanic (`townNpcVariationIndex == 1`,
/// `Main.cs:23586-23589`) swaps the Projectile[582] headgear sheet for
/// `TextureAssets.Extra[263]`; the sheet is packed and the portrait picks it
/// on `variation_index == 1`.
#[test]
fn a08_0307_shimmer_mechanic_headgear_uses_extra_263() {
    assert!(crate::assets::STATIC_SHEET_NAMES.contains(&"Extra_263"));
    let src = include_str!("chat_portrait.rs");
    let pick = src
        .find("let headgear_sheet = if dummy.variation_index == 1 {")
        .expect("the variation-1 headgear pick");
    let tail = &src[pick..];
    let extra = tail
        .find("lookups.extra_263.as_ref()")
        .expect("the Extra[263] arm");
    let proj = tail
        .find("lookups.proj_sheets.get(&582u16)")
        .expect("the Projectile[582] arm");
    assert!(extra < proj, "variation 1 selects Extra[263] over Projectile[582]");
}
