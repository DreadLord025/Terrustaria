//! The NPC `Lighting.AddLight` sources (`S1-E-5`).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:157-163`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-54`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:208-235`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the item family
//! (`entity_lights.rs::item_light`); the tile-anchor vocabulary is shared
//! from there too.
//!
//! Ported here: the aiStyle-8 light tail at the end of `NPC.AI`
//! (`NPC.cs:21371-21469`) — the type chain after `base.position +=
//! netOffset`. Of the ported aiStyle-8 kinds:
//!
//! * 29/45 (Goblin Sorcerer/Tim) and 32 (Dark Caster) take **dust-only**
//!   arms (`:21372-21392`) — no `AddLight`, so they stay dark here;
//! * 533 (Desert Djinn) lights `base.Top` with (0.6, 0.6, 0.3)
//!   (`:21453-21456`);
//! * the `else` arm (`:21457-21469`) lights `base.Center` with
//!   `(0.6, 0.6*0.65, 0.6*0.4)` — the Fire Imp (24) is the port's only
//!   remaining aiStyle-8 kind.
//!
//! Arms that draw `Main.rand` are **not** ported — the 29/45/32 dust arms
//! and the `else` arm's `Next(6)` dust half belong to the NPC-visual dust
//! pass, which needs the dust system (S1-E-2/S1-E-3, other branches).
//! Skipping an arm wholesale leaves the `Main.rand` stream untouched, so
//! the fixed-step order stays exact. The aiStyle-23 arms
//! (`NPC.cs:25407-25418`, types 83 = CursedHammer / 179 = CrimsonAxe / the
//! else 84 = EnchantedSword) are **rostered** and fed from the SIM:
//! `npc_ai_style23::ai_style23` returns the per-type triple and
//! `axis_style23` pushes it onto `Npc::wants_ai_light` (one C# `AddLight`
//! per type, so this table stays silent). The remaining vanilla aiStyle-23
//! members (PrimeVice 130 rides aiStyle 34, DD2KoboldFlyerT3 575 aiStyle
//! 108) never reach that chain.
//!
//! The WoF Hungry's aiStyle-29 tail (`NPC.cs:26582`, the (0.3, 0.2, 0.1)
//! centre light) is **not** fed here: `npc_lights_a.rs` owns it (site 15,
//! `hungry_light`), and the C# has exactly ONE `AddLight` in that block —
//! a second arm in this table would double the emitted entry.

use glam::Vec2;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::npc::NpcKind;

/// The aiStyle-8 light tail (`NPC.cs:21371-21469`): the `AddLight` source
/// this NPC contributes this frame, or `None`.
///
/// `pos` is the NPC's **raw top-left** (no `netOffset`): aiStyle 8 is in
/// `NPCID.Sets.NoMultiplayerSmoothingByAI` (`ID/NPCID.cs:4821` = {6,8,37}),
/// where the C# zeroes `netOffset` (`NPC.cs:91545-91548`), so the
/// `:21371`/`:21469` brackets are no-ops. The arms with no bracket at all
/// (25409/26582/34746/35455/49225/61832) read the same raw pair;
/// `width`/`height` are the hitbox sides. No arm draws RNG, so the feed's
/// placement cannot move any stream.
pub(crate) fn npc_light(
    kind: NpcKind,
    pos: Vec2,
    width: f32,
    height: f32,
    ai0: f32,
) -> Option<(i32, i32, [f32; 3])> {
    // The aiStyle-23 possessed weapons (83/84/179) are fed from the SIM:
    // `npc_ai_style23::ai_style23` returns the per-type triple and
    // `axis_style23` pushes it onto `Npc::wants_ai_light`, which the
    // UpdateNPCs pass drains at the C# call position. C# has exactly ONE
    // `AddLight` for them (`NPC.cs:25407-25417`); a draw-side arm here would
    // double-feed the same light every tick, so these kinds fall through to
    // the anchor table (which returns `None`).
    npc_light_anchor(kind, pos, width, height, ai0)
}

/// The anchor-table light tail (the aiStyle-8 casters' `NPC.cs:21371-21469`
/// chain).
fn npc_light_anchor(
    kind: NpcKind,
    pos: Vec2,
    width: f32,
    height: f32,
    ai0: f32,
) -> Option<(i32, i32, [f32; 3])> {
    let (anchor, rgb) = match kind {
        // `:21372-21392` — the sorcerer/Tim (29/45) and Dark Caster (32)
        // arms spawn dust only; no light. The Rune Wizard (172) is the
        // same (its alpha dust `:21310-21325` carries no AddLight).
        NpcKind::GoblinSorcerer | NpcKind::Tim | NpcKind::DarkCaster | NpcKind::RuneWizard => {
            return None
        }
        // `:21393-21401` — the Librarian Skeleton (693, W4-g5):
        // `num111 = Remap(ai[0], 0, 60, 0, 1)`, squared, then
        // `AddLight(base.Top, num111*0.91, num111*0.82, num111*0.57)`
        // while positive. The ai[0] cycle counter scales the light.
        // The C# gate is `if (num111 > 0f)`, so a NaN `ai[0]` (NaN fails
        // every comparison) emits nothing — write the positive test, not
        // its `<= 0` negation, to keep that NaN parity.
        NpcKind::LibrarianSkeleton => {
            let mut t = crate::projectile::get_lerp_value(0.0, 60.0, ai0);
            t *= t;
            if !(t > 0.0) {
                return None;
            }
            (XAnchor::Top, [t * 0.91, t * 0.82, t * 0.57])
        }
        // `:21453-21456` — `Lighting.AddLight(base.Top, 0.6f, 0.6f, 0.3f)`.
        // `base.Top` is `(position.X + width/2f, position.Y)`
        // (`Entity.cs:86-91`) and the Vector2 overload truncates the
        // quotient per axis (`Lighting.cs:140-143`).
        NpcKind::DesertDjinn => (XAnchor::Top, [0.6, 0.6, 0.3]),
        // `:21457-21469` — the else arm: `num118 = 0.6f`,
        // `AddLight(base.Center, num118, num118 * 0.65f, num118 * 0.4f)`.
        // The `Main.rand.Next(6)` dust half is skipped (module docs). The
        // Fire Imp is the port's only other aiStyle-8 kind; the remaining
        // vanilla members (281-286) are the d38 branch's claim.
        NpcKind::FireImp => (XAnchor::Center, [0.6, 0.6 * 0.65, 0.6 * 0.4]),
        // `NPC.cs:35455` — the ForceBubble 384's constant blue
        // `AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.1, 0.5, 0.7)`.
        // The cast-BEFORE-divide anchor (`XAnchor::CenterTruncated`). The
        // C# emits it only while the bubble is attached to its officer; a
        // live bubble is always attached (the pop zeroes `hp` the same
        // tick), so the draw loop's `hp > 0` filter is that gate. RNG-free.
        NpcKind::ForceBubble => (XAnchor::CenterTruncated, [0.1, 0.5, 0.7]),
        // The WoF Hungry's aiStyle-29 tail is NOT here: `NPC.cs:26582`
        // (`AddLight((int)(position.X + (float)(width / 2)) / 16,
        // (int)(position.Y + (float)(height / 2)) / 16, 0.3f, 0.2f, 0.1f)`,
        // the single light of the `aiStyle == 29` block opened at
        // `:26386`) is fed by `npc_lights_a.rs` site 15 (`hungry_light`,
        // integer halves + cast-before-divide). Both modules run over every
        // live NPC in the same draw loop, so an arm here would double-feed
        // the one C# emission — this table stays silent for `Hungry`.
        // W4-d33 wiring — the fairy critters' glow light
        // (`NPC.cs:49225`: `AddLight(Center, value3.ToVector3() * 0.7)`
        // — the per-type PRIMARY colour, `:49202-49214`: HotPink /
        // LimeGreen / RoyalBlue, ToVector3 = /255). RNG-free (the Lerp
        // NextFloat belongs to the dust half, which the sim's AI arm
        // rolls on the UpdateNPCs stream — the light feed reads only
        // the constant primary).
        NpcKind::FairyCritterPink => (
            XAnchor::Center,
            [255.0 / 255.0 * 0.7, 105.0 / 255.0 * 0.7, 180.0 / 255.0 * 0.7],
        ),
        NpcKind::FairyCritterGreen => (
            XAnchor::Center,
            [50.0 / 255.0 * 0.7, 205.0 / 255.0 * 0.7, 50.0 / 255.0 * 0.7],
        ),
        NpcKind::FairyCritterBlue => (
            XAnchor::Center,
            [65.0 / 255.0 * 0.7, 105.0 / 255.0 * 0.7, 225.0 / 255.0 * 0.7],
        ),
        _ => return None,
    };
    Some((
        tile_x(pos, width, anchor),
        tile_y(pos, height, anchor),
        rgb,
    ))
}

/// The snail family's aiStyle-67 lights (W4-c9, `NPC.cs:34744-34751`):
/// the GlowingSnail 360's blue (0.1, 0.2, 0.7) (`:34746`) and the
/// MagmaSnail 655's orange (0.6, 0.3, 0.1) (`:34750`), both at
/// `(int)Center.X / 16` — the cast BEFORE the int divide
/// (`XAnchor::CenterTruncated`, NOT the quotient truncation). The plain
/// Snail 359 and the Shimmerfly 677 emit nothing. RNG-free. The feed
/// passes the AI-entry position snapshot (`pre_ai_x`/`pre_ai_y`,
/// stamped before `AI()`): the C# adds the light inside `AI()` before
/// `UpdateCollision`, so the post-step `n.x`/`n.y` would be one tick
/// late (audit 4 c12610/c12611); the sim's `n.snail_light` request is
/// still preferred when present.
pub(crate) fn snail_light(
    kind: NpcKind,
    pos: Vec2,
    width: f32,
    height: f32,
) -> Option<(i32, i32, [f32; 3])> {
    let rgb = match kind {
        NpcKind::GlowingSnail => [0.1, 0.2, 0.7],
        NpcKind::MagmaSnail => [0.6, 0.3, 0.1],
        _ => return None,
    };
    Some((
        tile_x(pos, width, XAnchor::CenterTruncated),
        tile_y(pos, height, XAnchor::CenterTruncated),
        rgb,
    ))
}

/// The ShimmerSlime 676's per-tick centre light (`NPC.cs:61832`, W4-f47
/// keep-one 144): `Lighting.AddLight(base.Center, 23)` — the
/// `(Vector2, torchID)` overload (`Lighting.cs:151-155`) truncates the
/// centre coordinate BEFORE the /16 (`XAnchor::CenterTruncated`) and
/// reads `TorchID.TorchColor(23)` — the SHIMMER torch
/// (`TorchID.cs:131`/`:161`, `ShimmerTorchLight`: the animated
/// mouseTextColor pulse, `tile_light::torch_color`'s id-23 arm). RNG-free
/// — the draw-side feed convention (`npc_light` above), fed the AI-entry
/// position snapshot (`pre_ai_x`/`pre_ai_y`): the C# runs it inside
/// `AI_001_Slimes` per tick before the move, the feed collects it after
/// the step in slot order (audit 4 c12610/c12611).
pub(crate) fn shimmer_slime_light(
    kind: NpcKind,
    pos: Vec2,
    width: f32,
    height: f32,
    p: &tr_core::lighting::LightParams,
) -> Option<(i32, i32, [f32; 3])> {
    if kind != NpcKind::ShimmerSlime {
        return None;
    }
    Some((
        tile_x(pos, width, XAnchor::CenterTruncated),
        tile_y(pos, height, XAnchor::CenterTruncated),
        tr_core::tile_light::torch_color(23, p),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desert_djinn_emits_light_at_top_tile() {
        // `base.Top` = (position.X + width/2, position.Y): the Djinn's 28x62
        // box (`NPC.cs:15016-15017`) at (160, 176) has Top = (174, 176);
        // (int)(174/16) = 10, (int)(176/16) = 11. Colour (0.6, 0.6, 0.3).
        let (x, y, rgb) = npc_light(NpcKind::DesertDjinn, Vec2::new(160.0, 176.0), 28.0, 62.0, 0.0)
            .expect("DesertDjinn emits light");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, [0.6, 0.6, 0.3]);
    }

    #[test]
    fn desert_djinn_top_uses_the_center_x_not_the_left_edge() {
        // The left-edge form would give tile 9 for x = 158 (158/16 = 9.875)
        // while Top's centre x = 158 + 14 = 172 lands on tile 10.
        let (x, _, _) = npc_light(NpcKind::DesertDjinn, Vec2::new(158.0, 176.0), 28.0, 62.0, 0.0)
            .expect("DesertDjinn emits light");
        assert_eq!(x, 10);
    }

    #[test]
    fn desert_djinn_negative_position_truncates_the_quotient() {
        // `(int)(v / 16f)` truncates toward zero: Top = (-20 + 14, -20) =
        // (-6, -20); -6/16 = -0.375 -> 0, -20/16 = -1.25 -> -1.
        let (x, y, _) = npc_light(NpcKind::DesertDjinn, Vec2::new(-20.0, -20.0), 28.0, 62.0, 0.0)
            .expect("DesertDjinn emits light");
        assert_eq!((x, y), (0, -1));
    }

    #[test]
    fn fire_imp_emits_the_else_arm_center_light() {
        // `:21459-21460` — the else arm's (0.6, 0.39, 0.24) at
        // `base.Center`. The imp's 18x40 box at (160, 176) has center
        // (169, 196) -> tile (10, 12).
        let (x, y, rgb) = npc_light(NpcKind::FireImp, Vec2::new(160.0, 176.0), 18.0, 40.0, 0.0)
            .expect("FireImp emits the else arm's light");
        assert_eq!((x, y), (10, 12));
        assert_eq!(rgb, [0.6, 0.6 * 0.65, 0.6 * 0.4]);
    }

    /// S1-D-3 W-1d — the WoF Hungry's aiStyle-29 tail (`NPC.cs:26582`) is fed
    /// by `npc_lights_a.rs` site 15 (`hungry_light`), the module whose kind set
    /// is disjoint from this one. This table must stay silent for the Hungry:
    /// a second arm here would add a duplicate light entry for the one C#
    /// `AddLight` inside the `aiStyle == 29` block (`:26386-26583`).
    #[test]
    fn the_hungry_is_not_double_fed_by_this_table() {
        assert!(
            npc_light(NpcKind::Hungry, Vec2::new(160.0, 176.0), 30.0, 30.0, 0.0).is_none(),
            "the aiStyle-29 tail lives in npc_lights_a.rs (site 15)"
        );
    }

    #[test]
    fn the_dust_only_casters_stay_dark() {
        // `:21372-21392` — 29/45/32 spawn dust, never light. The Rune
        // Wizard (172) is the same (its alpha dust carries no AddLight).
        for kind in [NpcKind::GoblinSorcerer, NpcKind::Tim, NpcKind::DarkCaster, NpcKind::RuneWizard] {
            assert!(npc_light(kind, Vec2::ZERO, 18.0, 40.0, 0.0).is_none());
        }
    }

    /// W4-g5 — the 693's ai[0]-scaled light (`NPC.cs:21393-21401`):
    /// `Remap(ai[0], 0, 60, 0, 1)` squared, × (0.91, 0.82, 0.57) at Top.
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_g5_the_librarian_skeleton_light_scales_with_the_cycle() {
        // ai0 = 0 -> t = 0 -> no light.
        assert!(npc_light(NpcKind::LibrarianSkeleton, Vec2::new(160.0, 176.0), 18.0, 40.0, 0.0).is_none());
        // ai0 = 30 -> t = 0.5, t² = 0.25 -> (0.2275, 0.205, 0.1425).
        // Top = (160 + 9, 176) = (169, 176) -> tile (10, 11).
        let (x, y, rgb) = npc_light(NpcKind::LibrarianSkeleton, Vec2::new(160.0, 176.0), 18.0, 40.0, 30.0)
            .expect("the 693 lights at ai0=30");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, [0.25 * 0.91, 0.25 * 0.82, 0.25 * 0.57]);
        // ai0 = 60 -> t = 1 -> (0.91, 0.82, 0.57).
        let (_, _, rgb) = npc_light(NpcKind::LibrarianSkeleton, Vec2::new(160.0, 176.0), 18.0, 40.0, 60.0)
            .expect("the 693 lights at ai0=60");
        assert_eq!(rgb, [0.91, 0.82, 0.57]);
        // ai0 = 120 -> t clamps to 1 (the Remap clamp).
        let (_, _, rgb) = npc_light(NpcKind::LibrarianSkeleton, Vec2::new(160.0, 176.0), 18.0, 40.0, 120.0)
            .expect("the 693 lights at ai0=120");
        assert_eq!(rgb, [0.91, 0.82, 0.57]);
    }

    #[test]
    fn other_npcs_return_none() {
        assert!(npc_light(NpcKind::Slime, Vec2::ZERO, 24.0, 18.0, 0.0).is_none());
        assert!(npc_light(NpcKind::Zombie, Vec2::ZERO, 18.0, 40.0, 0.0).is_none());
        assert!(npc_light(NpcKind::Guide, Vec2::ZERO, 18.0, 40.0, 0.0).is_none());
        // The aiStyle-23 chain's kinds (83 CursedHammer / 179 CrimsonAxe /
        // 84 EnchantedSword) ARE in the roster; their light is fed from the
        // SIM (`npc_ai_style23` -> `Npc::wants_ai_light`), so this table
        // stays silent for them. PrimeVice/DD2KoboldFlyerT3 ride other AI
        // styles and never reach that chain.
        assert!(npc_light(NpcKind::PrimeVice, Vec2::ZERO, 52.0, 52.0, 0.0).is_none());
        assert!(npc_light(NpcKind::DD2KoboldFlyerT3, Vec2::ZERO, 38.0, 38.0, 0.0).is_none());
    }

    /// W4-f47 keep-one 144 — `NPC.cs:61832`: `AddLight(base.Center, 23)`.
    /// The 24x18 ShimmerSlime box at (160, 176) has Center (172, 185);
    /// the `(Vector2, torchID)` overload truncates BEFORE dividing
    /// (`Lighting.cs:154`): (int)172/16 = 10, (int)185/16 = 11. The colour
    /// is `torch_color(23)` — the shimmer torch's mouseTextColor pulse
    /// (`ShimmerTorchLight`, `TorchID.cs:161`), NOT a constant.
    #[test]
    fn w4_f47_the_shimmer_slime_lights_torch_23_at_the_truncated_center() {
        let mut p = tr_core::lighting::LightParams::default();
        p.mouse_text_color = 225;
        let (x, y, rgb) =
            shimmer_slime_light(NpcKind::ShimmerSlime, Vec2::new(160.0, 176.0), 24.0, 18.0, &p)
                .expect("the 676 lights every tick");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, tr_core::tile_light::torch_color(23, &p));
        // The pulse moves the colour: a different mouseTextColor changes
        // the shimmer-torch terms (the id-23 arm reads it).
        p.mouse_text_color = 190;
        let (_, _, rgb2) =
            shimmer_slime_light(NpcKind::ShimmerSlime, Vec2::new(160.0, 176.0), 24.0, 18.0, &p)
                .unwrap();
        assert_ne!(rgb, rgb2, "the shimmer torch pulses");
        // Every other kind stays dark on this feed.
        assert!(shimmer_slime_light(NpcKind::Slime, Vec2::ZERO, 24.0, 18.0, &p).is_none());
        assert!(shimmer_slime_light(NpcKind::IlluminantSlime, Vec2::ZERO, 24.0, 18.0, &p).is_none());
    }
}
