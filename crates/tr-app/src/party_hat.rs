//! The birthday-party town-NPC hats (`NPC.UsesPartyHat` / `GetPartyHatColor`,
//! `NPC.cs:66611-66659`) and their draw (`Main.DrawNPCExtras`'s
//! `!beforeDraw && n.UsesPartyHat()` block, `Main.cs:26914-27188`).
//!
//! While `BirthdayParty.PartyIsUp` every town NPC (bar the bound forms, the
//! Tax Collector and the Zoologist) wears a coloured party hat; the colour
//! is a deterministic hash of the NPC's name, slot and the moon phase, so it
//! is stable for a given world-day.
//!
//! W4-c39 exec (research/114 §1g): the death-gore half DROPPED — d55's
//! `npc_hit_effect_a.rs::party_hat_block` is the canonical survivor (the
//! full normal/shimmer table, caller-gated, the strike-stream contract).
//! `UsesPartyHat` here is life-agnostic (the C# property has no life gate;
//! the DRAW caller adds `hp > 0`, the HitEffect caller gates `hp <= 0`).
//!
//! The shimmer-variant per-type offsets (`Main.cs:27716-27747`) ARE carried
//! (`hat_type_offsets`'s `shimmer` arm); the `IsABestiaryIconDummy` /
//! `IsAPortraitDummy` gates fold to false (the port draws no bestiary/portrait
//! dummies through this pass). The town-pet / town-slime special cases
//! (`:26945-27028`, types 637/638/656 and 670/678-684) ARE ported: those
//! kinds ship (`npc/data.rs` `WIRE_IDS`) and hold the `townNPC` flag.

use crate::npc::Npc;
#[cfg(test)]
use crate::npc::NpcKind;

/// `PartyHatColor` (`PartyHatColor.cs:3-12`): None 0, Blue 1, Pink 2, Cyan 3,
/// Purple 4, White 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartyHatColor {
    None = 0,
    Blue = 1,
    Pink = 2,
    Cyan = 3,
    Purple = 4,
    White = 5,
}

/// `NPC.UsesPartyHat` (`NPC.cs:66611-66634`): the bound old man (37), the
/// skeleton merchant (453) and the Zoologist (633) never wear one; the
/// Dryad's (20) variation 1 (the shimmer form) skips it; `ForcePartyHatOn`
/// forces it (unported — no writer); otherwise a town NPC with a non-empty
/// frame wears one iff `BirthdayParty.PartyIsUp`.
///
/// W4-c39 exec (research/114 §0.3): the C# property has NO life gate — the
/// `life <= 0` term lives in the CALLERS (`HitEffect` `:81660` gates
/// `townNPC && life <= 0 && UsesPartyHat()`; the `UpdateNPC`-drawn roster
/// supplies the living half implicitly). The earlier `hp > 0` baked in
/// here made the predicate always false on a corpse, so the death-gore
/// seam could never fire. The predicate is life-agnostic now; the DRAW
/// caller adds `n.hp > 0` (the living roster), the HitEffect caller gates
/// `hp <= 0` itself (d55's `npc_hit_effect_a.rs` shape).
///
/// The port's [`NpcKind::is_town_npc_flag`] is the C# `townNPC` boolean: the
/// `is_town_npc_like` set MINUS the Skeleton Merchant (453), whose
/// `isLikeATownNPC` row never sets `townNPC` (`NPC.cs:6856-6864`). The
/// explicit exclusions above are the Tax Collector (441), the bound old man
/// (37) — both hold `townNPC = true` — and the Zoologist (633). Town pets
/// keep the flag, so they wear the hat (the C# has no `IsTownPet` gate
/// here). The frame gate (`frame.Height > 0`) is always true for a drawn NPC.
pub(crate) fn uses_party_hat(n: &Npc, party_is_up: bool) -> bool {
    let ty = n.kind.net_id();
    if ty == 441 || ty == 37 || ty == 633 {
        return false;
    }
    if ty == 20 && n.variation_index == 1 {
        return false;
    }
    // `ForcePartyHatOn` (no ported writer) and the bestiary/portrait-dummy
    // gates fold to false; the `frame.Height > 0 && townNPC` half is the
    // C#-flag set. NO life term (the C# property has none — see above).
    n.kind.is_town_npc_flag() && party_is_up
}

/// `NPC.GetPartyHatColor` (`NPC.cs:66636-66659`): the name-hash colour.
/// `num = name.Length + name[0]`, `num2 = moonPhase` (−1 in the day), then
/// `num += whoAmI + num2 * (whoAmI % 2 == 0 ? 1 : -1)`; the `< 0 → +5`,
/// `% 5`, `== 0 → ++` chain lands in 1..=5. `name` is `GivenOrTypeName`
/// (the given name, else the type name); an empty name answers None.
pub(crate) fn party_hat_color(
    name: &str,
    who_am_i: i32,
    moon_phase: u8,
    day_time: bool,
) -> PartyHatColor {
    if name.is_empty() {
        return PartyHatColor::None;
    }
    // `NPC.cs:67505` — `GivenOrTypeName.Length + GivenOrTypeName[0]`: the
    // C# `string.Length` counts UTF-16 code units and `name[0]` is the
    // first UTF-16 code unit widened to int (mirrors the sibling
    // `npc_hit_effect_a::party_hat_color`).
    let mut units = name.encode_utf16();
    let first_unit = units.next().unwrap_or(0) as i32;
    let unit_len = units.count() as i32;
    let mut num = unit_len + first_unit;
    let mut num2 = moon_phase as i32;
    if day_time {
        num2 -= 1;
    }
    // `(whoAmI % 2 == 0).ToDirectionInt()` — true → 1, false → −1.
    let dir = if who_am_i % 2 == 0 { 1 } else { -1 };
    num += who_am_i + num2 * dir;
    if num < 0 {
        num += 5;
    }
    num %= 5;
    if num == 0 {
        num += 1;
    }
    match num {
        1 => PartyHatColor::Blue,
        2 => PartyHatColor::Pink,
        3 => PartyHatColor::Cyan,
        4 => PartyHatColor::Purple,
        _ => PartyHatColor::White,
    }
}

/// The hat strip's frame column (`Main.cs:26923-26939`): Blue 0 (the default
/// `num2 = 0`), Pink 16, Cyan 17, Purple 18, White 19; `Frame(20, 1, num2 % 20)`.
pub(crate) fn hat_frame_column(color: PartyHatColor) -> u32 {
    match color {
        PartyHatColor::Pink => 16,
        PartyHatColor::Cyan => 17,
        PartyHatColor::Purple => 18,
        PartyHatColor::White => 19,
        _ => 0,
    }
}

/// `NPCID.Sets.IsTownSlime` (`NPCID.cs:10119`): the eight town slimes. The
/// per-hat block flips the sprite direction and picks the slime `num3`/`num4`
/// rows (`Main.cs:27001-27028`).
fn is_town_slime(ty: i32) -> bool {
    matches!(ty, 670 | 678 | 679 | 680 | 681 | 682 | 683 | 684)
}

/// `NPCID.Sets.HatOffsetY` (`NPCID.cs:10462`) for the ported town roster —
/// the per-type Y nudge added to the hat anchor (`Main.cs:27066`). Types
/// absent from the set answer the factory default 0.
fn hat_offset_y(ty: i32) -> i32 {
    match ty {
        227 => 4,
        107 | 108 | 208 | 124 | 588 | 663 => 2,
        // `NPCID.cs:10462`: Santa 142→2, Truffle 160→-10, Cyborg 209→4.
        142 => 2,
        160 => -10,
        209 => 4,
        17 => 2,
        38 => 8,
        54 => 4,
        369 => 6,
        353 => -2,
        // `NPCID.cs:10462`: the Pirate 229→4, the Tavernkeep 550→-2, the town
        // bunny 656→4 (the cat 637/dog 638/slimes 670/678-684 are 0 = the
        // default). 37/441/453/633 are 4/6/2/-2 there but never wear a hat
        // (`uses_party_hat` excludes 37/441/633; 453 is not `townNPC`).
        229 => 4,
        550 => -2,
        656 => 4,
        _ => 0,
    }
}

/// `NPCID.Sets.NPCFramingGroup` (`NPCID.cs:10486`) → the
/// `TownNPCsFramingGroups` row (`:10488-10537`). The ported kinds land in
/// groups 0-7; the per-frame Y offset is `array[frame]` (clamped to 0 when
/// the frame index runs past the row, `Main.cs:26918-26921`).
fn framing_group_offset(ty: i32, frame: u32) -> i32 {
    const GROUP0: [i32; 26] = [
        0, 0, 0, -2, -2, -2, 0, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    const GROUP1: [i32; 25] = [
        0, 0, 0, -2, -2, -2, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    const GROUP2: [i32; 25] = [
        0, 0, 0, -2, -2, -2, 0, 0, -2, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    // `NPCID.cs:10486`/`:10508-10513`: Truffle 160 rides group 3.
    const GROUP3: [i32; 22] = [
        0, 0, -2, 0, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, -2, -2, 0, 0, 0, 0, 0, 0,
    ];
    // `NPCID.cs:10488-10537` groups 4-7: the town cat 637, dog 638, bunny 656
    // and the eight town slimes 670/678-684.
    const GROUP4: [i32; 28] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 4, 6, 4, 2, 2, -2, -4, -6, -4, -2, -4, -4, -6, -6,
        -6, -4,
    ];
    const GROUP5: [i32; 28] = [
        0, 0, 0, 0, 0, 0, 0, 0, -2, -2, -2, 0, 0, -2, -2, 0, 0, 4, 6, 6, 6, 6, 4, 4, 4, 4, 4,
        4,
    ];
    const GROUP6: [i32; 26] = [
        0, 0, -2, -4, -4, -2, 0, -2, 0, 0, 2, 4, 6, 4, 2, 0, -2, -4, -6, -6, -6, -6, -6, -6,
        -4, -2,
    ];
    const GROUP7: [i32; 14] = [0, -2, 0, -2, -4, -6, -4, -2, 0, 0, 2, 2, 4, 2];
    let group = match ty {
        // `NPCID.cs:10486`: Steampunker 178 → group 1, Truffle 160 → group 3.
        18 | 20 | 208 | 178 | 124 | 353 | 633 => 1,
        369 => 2,
        160 => 3,
        // `NPCID.cs:10486`: the town pets ride groups 4-7.
        637 => 4,
        638 => 5,
        656 => 6,
        670 | 678 | 679 | 680 | 681 | 682 | 683 | 684 => 7,
        _ => 0,
    };
    let row: &[i32] = match group {
        1 => &GROUP1,
        2 => &GROUP2,
        3 => &GROUP3,
        4 => &GROUP4,
        5 => &GROUP5,
        6 => &GROUP6,
        7 => &GROUP7,
        _ => &GROUP0,
    };
    let idx = frame as usize;
    if idx >= row.len() {
        0
    } else {
        row[idx]
    }
}

/// The hat anchor's per-type X/Y nudges and the `ai[0] == 5` (attack-pose)
/// lift (`Main.cs:26942-27163`). Returns `(num3, num4, num6, num7)`:
/// * `num3` — the base X offset (`Main.cs:26945-27028`): Princess 663 → 1,
///   the town cat 637 → 6, dog 638 → 12, bunny 656 → 6, and the town slimes'
///   per-type rows (the 637/656 per-frame tweaks ride `hat_draw`, which has
///   the frame index);
/// * `num4` — the base Y offset (`Main.cs:27016-27022`: town slime 682 → 2,
///   683 → -2, else 0);
/// * the shimmer-variant `num3`/`num4` overrides (`Main.cs:27716-27747`, the
///   `NPC.IsShimmerVariant` arm) ride the `shimmer` flag;
/// * `num6` — the `ai[0] == 5` Y lift (`Main.cs:27067-27099`, per-type, else 0
///   when not attacking);
/// * `num7` — the closing X offset (`Main.cs:27110-27162`).
fn hat_type_offsets(ty: i32, attacking: bool, shimmer: bool) -> (i32, i32, i32, i32) {
    let mut num3 = match ty {
        // `Main.cs:26945-27000`: the Princess / town cat / dog / bunny base.
        663 => 1,
        637 => 6,
        638 => 12,
        656 => 6,
        // `Main.cs:27001-27028`: the town slimes' switch (default → 1).
        678 | 680 => 1,
        670 | 679 => -1,
        681 => -2,
        682 => -1,
        683 => -1,
        684 => -4,
        _ => 0,
    };
    let mut num4 = match ty {
        682 => 2,
        683 => -2,
        _ => 0,
    };
    // `Main.cs:27716-27747`: the `NPC.IsShimmerVariant` per-type `num3`/`num4`
    // overrides. No town-slime or 637/656 row overlaps, so this placement
    // (before `hat_draw`'s per-frame 637/656 tweaks) is order-equivalent to
    // the C# after the town-slime switch.
    if shimmer {
        match ty {
            38 => {
                num3 += 2;
                num4 = -2;
            }
            178 | 228 => {
                num3 = -4;
                num4 = -4;
            }
            107 => {
                num3 = 2;
                num4 = -6;
            }
            54 => num4 = -6,
            160 => num4 = -2,
            108 | 124 | 208 | 209 | 227 => num4 = -4,
            _ => {}
        }
    }
    let num6 = if attacking {
        match ty {
            38 => -8,
            124 => -2,
            588 => -4,
            // `Main.cs:27087-27089`: the Mechanic and the Steampunker (178).
            108 | 178 => -6,
            // `Main.cs:27091-27097`: the town cat 637 and the Princess 663.
            637 => -12,
            663 => -8,
            _ => -4,
        }
    } else {
        0
    };
    let num7 = match ty {
        588 => 0,
        227 => -4,
        // `Main.cs:27122-27126`: 228 and the slimes 678/681/682 are −2.
        228 | 678 | 681 | 682 => -2,
        // `Main.cs:27128-27145`: 229/637/638/656/670/679/680/683/684 join −1.
        17 | 18 | 19 | 20 | 22 | 124 | 229 | 353 | 633 | 637 | 638 | 656 | 670 | 679 | 680
        | 683 | 684 => -1,
        // `Main.cs:27147-27156`: Truffle 160 and Cyborg 209 are −3.
        38 | 54 | 107 | 108 | 160 | 207 | 209 => -3,
        // `Main.cs:27157-27161`: Steampunker 178 is +1 with 208/369.
        178 | 208 | 369 => 1,
        // `Main.cs:27113-27115`: the Tavernkeep 550.
        550 => -4,
        _ => 0,
    };
    (num3, num4, num6, num7)
}

/// The hat's world-space draw anchor + scale (`Main.cs:27061-27188`), for a
/// drawn town NPC. `frame_h` is the NPC sheet's per-frame height (the
/// `n.frame.Y / n.frame.Height` row index is `n.frame()`); `sheet_w`/`sheet_h`
/// the hat strip's native size. Returns the anchor (the C# `bottom` after the
/// offset fold, world pixels), the source-frame size (the 2-px-trimmed hat
/// cell) and the origin, all in the NPC's `scale` units — the caller applies
/// the screen transform and the `npcColor * Opacity` tint.
///
/// The C# draws with `rotation = 0`, `origin = rectangle.Size() -
/// (rectangle.Width/2, 12)`, `scale = n.scale` and the NPC's sprite flip.
pub(crate) struct HatDraw {
    /// The anchor in world pixels (the C# `bottom`, pre-`screenPosition`).
    pub anchor: [f32; 2],
    /// The trimmed source cell size (native px).
    pub cell: [f32; 2],
    /// The rotation origin (native px).
    pub origin: [f32; 2],
    /// `n.scale`.
    pub scale: f32,
    /// The horizontal flip (`spriteDirection == 1` flips, the NPC draw rule;
    /// a town slime inverts it, `Main.cs:27167-27170`).
    pub flip: bool,
    /// The strip column.
    pub column: u32,
}

/// Build the hat draw for `n` (assumes [`uses_party_hat`] is true). `frame_h`
/// is the NPC's per-frame sheet height; `cell_w`/`cell_h` the Extra_72 strip's
/// FULL per-column cell size (the 2-px trim is applied here, the C#
/// `Width -= 2; Height -= 2`).
pub(crate) fn hat_draw(
    n: &Npc,
    color: PartyHatColor,
    frame_h: f32,
    cell_w: f32,
    cell_h: f32,
) -> HatDraw {
    let ty = n.kind.net_id();
    let (_, h) = n.size();
    // The port's `frame` is the row index already (the C# `n.frame.Y /
    // n.frame.Height`); a zero-height frame answers row 0.
    let frame_row = if frame_h > 0.0 { n.frame() } else { 0 };
    // `Main.cs:27001-27003`: a town slime flips `num5` for the anchor, and the
    // draw XORs `FlipHorizontally` (`:27167-27170`) — the port's `flip` is
    // `num5 == 1`, so negating here reproduces both at once.
    let mut num5 = n.sprite_dir; // `n.spriteDirection`
    if is_town_slime(ty) {
        num5 = -num5;
    }
    let (mut num3, num4, num6, num7) = hat_type_offsets(
        ty,
        n.ai[0] == 5.0,
        crate::npc_hit_effect_a::is_shimmer_variant(ty, n.variation_index),
    );
    // `Main.cs:26949-26999`: the town-cat 637 / bunny 656 `num3` per-frame
    // tweaks. C# clamps the frame index to 0 past the group row first, but
    // every case below sits under the 28/26-long group rows, so it cannot
    // differ.
    match ty {
        637 => match frame_row {
            19 | 22..=27 => num3 -= 2,
            11..=15 => num3 += 2,
            _ => {}
        },
        656 => match frame_row {
            1..=3 | 8 => num3 -= 2,
            18..=25 => num3 -= 4,
            _ => {}
        },
        _ => {}
    }
    // `vector = -new Vector2(0, n.height) + new Vector2(-2*num5, n.gfxOffY)`.
    let mut vx = -2.0 * num5 as f32;
    let mut vy = -h + n.gfx_off_y;
    vx += num3 as f32 * num5 as f32;
    vy += framing_group_offset(ty, frame_row) as f32;
    vy += num4 as f32;
    vy += hat_offset_y(ty) as f32;
    vy += num6 as f32;
    // `Main.cs:27101-27108`: the Pirate/Bartender attack-pose X nudges.
    if ty == 229 && n.ai[0] == 12.0 {
        vx -= num5 as f32 * 4.0;
    }
    if ty == 550 && n.ai[0] == 5.0 {
        vx += num5 as f32 * 7.0;
    }
    // The closing X fold (`:27163-27164`): `num7 * num5 + 4 * num5`.
    vx += num7 as f32 * num5 as f32;
    vx += 4.0 * num5 as f32;
    // `bottom = n.Bottom; bottom += vector * n.scale`.
    let bottom_x = n.x + n.size().0 * 0.5;
    let bottom_y = n.y + h;
    let anchor = [bottom_x + vx * n.scale, bottom_y + vy * n.scale];
    // `rectangle = value.Frame(20, 1, num2 % 20); Width -= 2; Height -= 2`.
    let cell_w = cell_w - 2.0;
    let cell_h = cell_h - 2.0;
    // `origin = rectangle.Size() - new Vector2(rectangle.Width / 2, 12)` —
    // `rectangle.Width` is an int, so `/ 2` truncates (`Main.cs:27109`).
    let origin = [cell_w - ((cell_w as i32) / 2) as f32, cell_h - 12.0];
    HatDraw {
        anchor,
        cell: [cell_w, cell_h],
        origin,
        scale: n.scale,
        flip: num5 == 1,
        column: hat_frame_column(color),
    }
}

// W4-c39 exec (research/114 §1g): the death-gore table DROPPED — d55's
// `npc_hit_effect_a.rs::party_hat_block` is the canonical survivor (the
// full normal/shimmer pairs incl. 229's spawn-NOTHING shimmer arm, the
// strike-stream RNG contract, caller-gated `town_npc && hp <= 0 &&
// uses_party_hat`). c39's base-rows-only `party_death_gores` + its
// `update_npcs` death-site block were the wrong shape (the baked hp>0
// gate made them never fire, and the stream was UpdateNpcs not the
// strike's). Wiring d55's `hit_effect` into the strike path is its lane's
// declared follow-up — the merge must NOT keep c39's block as a
// "temporary" wire.

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-c39 — `GetPartyHatColor`'s name-hash chain (`NPC.cs:66642-66658`):
    /// the `< 0 → +5`, `% 5`, `== 0 → ++` fold lands every input in 1..=5,
    /// and the day-time moon-phase decrement shifts the colour.
    #[test]
    fn w4_c39_the_hat_colour_hash_lands_in_one_to_five() {
        // A spread of names/slots/phases — every result is a real colour.
        for (name, slot, phase, day) in [
            ("Andrew", 0, 0u8, true),
            ("Merchant", 1, 3, false),
            ("Zoologist", 2, 7, true),
            ("A", 255, 4, false),
            ("LongGivenName", 12, 0, true),
            ("", 3, 2, false),
        ] {
            let c = party_hat_color(name, slot, phase, day);
            if name.is_empty() {
                assert_eq!(c, PartyHatColor::None, "an empty name answers None");
            } else {
                assert!(
                    matches!(
                        c,
                        PartyHatColor::Blue
                            | PartyHatColor::Pink
                            | PartyHatColor::Cyan
                            | PartyHatColor::Purple
                            | PartyHatColor::White
                    ),
                    "{name}/{slot}/{phase}/{day} -> {c:?}"
                );
            }
        }
        // The day-time decrement changes the phase term: same name/slot,
        // phase 0 day vs night differ by the `num2` step. whoAmI = 1 is ODD
        // (dir -1), so the step is +1 — "Andrew" (base 71) lands on residue
        // 3 by day and 2 by night (mod 5); slot 0's -1 step collides through
        // the 0 -> 1 fold.
        let day = party_hat_color("Andrew", 1, 0, true);
        let night = party_hat_color("Andrew", 1, 0, false);
        assert_ne!(day, night, "the day-time phase decrement shifts the colour");
    }

    /// `NPC.cs:67505` — the hash is `GivenOrTypeName.Length` +
    /// `GivenOrTypeName[0]` over UTF-16 code units, not scalar values: the
    /// non-BMP name U+10000 is a surrogate pair (length 2, first unit
    /// 0xD800 = 55296), so `num = 2 + 55296 = 55298` -> `% 5 = 3` -> Cyan
    /// (a scalar reading gave `1 + 65536` -> 2 -> Pink).
    #[test]
    fn w4_c39_the_hat_colour_hash_counts_utf16_units() {
        assert_eq!(party_hat_color("\u{10000}", 0, 0, false), PartyHatColor::Cyan);
        // BMP text agrees with the scalar reading: U+0414 = 1044,
        // num = 1 + 1044 = 1045 -> % 5 = 0 -> ++ -> 1 -> Blue.
        assert_eq!(party_hat_color("\u{0414}", 0, 0, false), PartyHatColor::Blue);
    }

    /// W4-c39 — the hat strip columns (`Main.cs:26923-26939`): Blue 0,
    /// Pink 16, Cyan 17, Purple 18, White 19.
    #[test]
    fn w4_c39_the_hat_columns_match_the_strip() {
        assert_eq!(hat_frame_column(PartyHatColor::Blue), 0);
        assert_eq!(hat_frame_column(PartyHatColor::Pink), 16);
        assert_eq!(hat_frame_column(PartyHatColor::Cyan), 17);
        assert_eq!(hat_frame_column(PartyHatColor::Purple), 18);
        assert_eq!(hat_frame_column(PartyHatColor::White), 19);
    }

    // W4-c39 exec (research/114 §1g): the death-gore-rows witness DROPPED
    // with `party_death_gores` — d55's 7 gore witnesses cover the table
    // (incl. the shimmer variants) in the surviving `npc_hit_effect_a.rs`.

    /// W4-c39 exec (research/114 §0.3) — `UsesPartyHat` has NO life gate:
    /// the predicate answers the same on a corpse as on a living NPC (the
    /// `life <= 0` term is the CALLER's, `HitEffect` `:81660`). The earlier
    /// baked `hp > 0` made it always false on a corpse.
    #[test]
    fn w4_c39_uses_party_hat_is_life_agnostic() {
        let mut n = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        n.hp = n.max_hp;
        assert!(uses_party_hat(&n, true), "a living town NPC hats up");
        n.hp = 0;
        assert!(
            uses_party_hat(&n, true),
            "the predicate has no life gate — the corpse still answers true"
        );
        assert!(!uses_party_hat(&n, false), "no party, no hat");
        // The exclusions still hold on a corpse.
        let mut tax = Npc::new(NpcKind::TaxCollector, 0.0, 0.0, 1, 0.0);
        tax.hp = 0;
        assert!(!uses_party_hat(&tax, true), "the Tax Collector never hats");
    }

    /// I9-26 — `NPC.UsesPartyHat`'s body is `frame.Height > 0 && townNPC`
    /// (`NPC.cs:66629`). The Skeleton Merchant (453) is `isLikeATownNPC`, NOT
    /// `townNPC` (`:6856-6864`), so it must not hat; the pre-fix
    /// `is_town_npc_like` arm dressed it. A town pet DOES hold `townNPC =
    /// true` and keeps its hat.
    #[test]
    fn i9_26_uses_party_hat_reads_the_townnpc_flag() {
        let mut skeleton = Npc::new(NpcKind::SkeletonMerchant, 0.0, 0.0, 1, 0.0);
        skeleton.hp = skeleton.max_hp;
        assert!(
            !uses_party_hat(&skeleton, true),
            "453 is isLikeATownNPC, not townNPC — no hat"
        );
        let mut pet = Npc::new(NpcKind::TownCat, 0.0, 0.0, 1, 0.0);
        pet.hp = pet.max_hp;
        assert!(
            uses_party_hat(&pet, true),
            "town pets carry townNPC = true, so they hat up"
        );
        assert!(!uses_party_hat(&pet, false), "no party, no hat");
    }
}


#[cfg(test)]
mod w5_npc_stats_tests {
    use super::*;

    /// F-11..F-13 — the party-hat offsets for the ported town kinds:
    /// Santa 142, Truffle 160, Steampunker 178, Cyborg 209.
    /// `NPCID.cs:10462/10486`, `Main.cs:27066-27162`. WRITTEN NOT RUN
    /// (code-only).
    #[test]
    fn w5_npc_stats_party_hat_offsets_match_csharp() {
        assert_eq!(hat_offset_y(142), 2);
        assert_eq!(hat_offset_y(160), -10);
        assert_eq!(hat_offset_y(209), 4);

        // Steampunker rides framing group 1, Truffle group 3.
        assert_eq!(framing_group_offset(178, 3), -2); // GROUP1[3]
        assert_eq!(framing_group_offset(160, 2), -2); // GROUP3[2]
        assert_eq!(framing_group_offset(160, 12), 0); // GROUP3[12]

        // The attack-pose Y lift and the closing X offset.
        assert_eq!(hat_type_offsets(178, true, false).2, -6);
        assert_eq!(hat_type_offsets(160, false, false).3, -3);
        assert_eq!(hat_type_offsets(209, false, false).3, -3);
        assert_eq!(hat_type_offsets(178, false, false).3, 1);
    }

    /// The `NPC.IsShimmerVariant` `num3`/`num4` overrides (`Main.cs:27716-27747`).
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w5_npc_stats_party_hat_shimmer_offsets_match_csharp() {
        assert_eq!(hat_type_offsets(38, false, true).0, 2); // num3 += 2
        assert_eq!(hat_type_offsets(38, false, true).1, -2);
        assert_eq!(hat_type_offsets(178, false, true).0, -4);
        assert_eq!(hat_type_offsets(178, false, true).1, -4);
        assert_eq!(hat_type_offsets(228, false, true).0, -4);
        assert_eq!(hat_type_offsets(228, false, true).1, -4);
        assert_eq!(hat_type_offsets(107, false, true).0, 2);
        assert_eq!(hat_type_offsets(107, false, true).1, -6);
        assert_eq!(hat_type_offsets(54, false, true).1, -6);
        assert_eq!(hat_type_offsets(160, false, true).1, -2);
        for ty in [108, 124, 208, 209, 227] {
            assert_eq!(hat_type_offsets(ty, false, true).1, -4, "type {ty}");
        }
        // Without the shimmer flag the arm is skipped.
        assert_eq!(hat_type_offsets(38, false, false).0, 0);
        assert_eq!(hat_type_offsets(38, false, false).1, 0);
    }
}
