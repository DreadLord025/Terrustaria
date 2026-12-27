//! W4-g78 DOC-SWEEP lane 4 — `NPC.GetNPCColorTintedByBuffs`
//! (`NPC.cs:92282-92401`) + `NPC.buffColor` (`:92244-92251`): the per-NPC
//! draw-colour buff chain, whose LAST arm is the Hunter-potion highlight
//! (`:92370-92399`). `Main.DrawNPC` calls it once per NPC
//! (`Main.cs:23379`, `npcColor = rCurrentNPC.GetNPCColorTintedByBuffs(npcColor)`),
//! AFTER the behind-tiles black-out scan (`:23362-23377`) — so a hunter-lit
//! NPC stays visible inside solid tiles (the `DoDraw_WallsTilesNPCs`
//! draw-order swap `Main.cs:65008-65017` moves the behind-tiles NPC pass
//! AFTER the solid tiles while `detectCreature` is armed).
//!
//! **W4-g78 wiring.** The consumer (`render/entities.rs::draw_npcs`, the
//! `style.shade` colour) applies the chain on the live draw. The chain is a
//! PURE colour function — every NPC input rides [`NpcTintFlags`], the caller
//! folds the last-tick `UpdateNPC_BuffSetFlags` snapshot (`Npc::last_buff_flags`,
//! `npc_buffs.rs`) onto it.
//!
//! Keep-one: the friendly predicate `NPC.AppearsFriendlyToHunterPotion`
//! (`NPC.cs:92266-92275`, the 689 override
//! `ID/NPCID.Sets.HunterPotionFriendlyOverride` `ID/NPCID.cs:4462-4466`) is
//! f47's lane (`tr_core::shimmer::appears_friendly_to_hunter_potion`) — this
//! module takes its RESULT as `hunter_friendly` through the thin
//! [`appears_friendly_to_hunter_potion`] adapter and never re-ports the
//! predicates themselves (keep-one). `CanApplyHunterPotionEffects`
//! (`:92277-92280`) is just `Main.SceneMetrics.PerspectivePlayer.detectCreature`
//! — the caller passes `hunter_active`.
//!
//! RNG census: ZERO draws — the whole chain is byte/f32 colour maths.
//! `buffColor` truncates each channel toward zero (`(byte)((float)(int)c * m)`,
//! the XNA byte-multiply convention); the multipliers ACCUMULATE across arms
//! (`num *= …`) and each arm re-applies the running product, exactly like
//! the C# (a later arm's multiply compounds the earlier ones).
//!
//! **WIRING (W4-g78 wiring phase).** The 14 debuff arms are LIVE at the
//! uncontested NPC colour site (`render/entities.rs::draw_npcs`, the
//! `style.shade` result — `Main.DrawNPC`'s `npcColor` before the per-kind
//! draw, `Main.cs:23379`): [`tint_flags_from_buffs_with`] folds the last-tick
//! `UpdateNPC_BuffSetFlags` snapshot (`Npc::last_buff_flags`, latched by
//! `Npc::update_preamble_with` in the C# reset→set order, `NPC.cs:91607-91608`)
//! onto [`NpcTintFlags`] and the chain runs per NPC. The
//! Hunter floor's `hunter_active` input (`CanApplyHunterPotionEffects` =
//! `Main.SceneMetrics.PerspectivePlayer.detectCreature`) rides
//! `EmpressDrawCtx::hunter_active` from the world-draw constructors
//! (`render/tiles.rs`), and `hunter_friendly` is
//! [`appears_friendly_to_hunter_potion`] over the drawn NPC; the non-identity
//! gate also runs the byte round-trip when only the Hunter floor applies
//! (`hunter_active && life_max_gt_1`). The behind-tiles black-out scan
//! (`Main.cs:23362-23377`)
//! that PRECEDES the chain in C# is WIRED at the same site (the ±8 px box
//! vs zero-brightness cells, the 113/114 WoF exemption). The G6 `npc_key`
//! hashes the tint-relevant buff state (`npc.rs::render_key` →
//! [`tint_key`]) and, while the potion is armed, each eligible NPC's
//! [`hunter_key`] (the `hunter_active` flag is threaded into
//! `npc::render_key` from `app/frame/draw.rs`), so a buff gain/loss, a
//! potion gain/loss or a friendly flip invalidates the cached world range.

use crate::npc::Npc;

/// Fold the last-tick `UpdateNPC_BuffSetFlags` snapshot (`Npc::last_buff_flags`,
/// `NPC.cs:93227-93411`) onto the tint flags — the persistent `NPC.*` fields the
/// chain reads, latched by `Npc::update_preamble_with` in the C# order (reset
/// `:93413-93454` then set), so a slot drained `1 -> 0` still sets its flag for
/// that frame and clears it on the next tick.
/// `can_display_buffs` is false for the Golem body/head/fists (the C#
/// `canDisplayBuffs = false` arms `NPC.cs:18052-18066`, types 245-248)
/// only under `Main.getGoodWorld`; the stock default is true. The free
/// head 249 keeps it true (`:18067-18070`).
///
/// `hunter_active`/`hunter_friendly` are the two perspective-player inputs
/// of the chain's LAST arm (`NPC.cs:92370-92399`, the `CanApplyHunterPotion
/// Effects() && lifeMax > 1` floor): `CanApplyHunterPotionEffects`
/// (`:92277-92280`) is `Main.SceneMetrics.PerspectivePlayer.detectCreature`,
/// and the friendly half is `NPC.AppearsFriendlyToHunterPotion` (`:92375`,
/// ported as `tr_core::shimmer::appears_friendly_to_hunter_potion` and
/// adapted to `Npc` by [`appears_friendly_to_hunter_potion`]). This form
/// keeps both `false`; the live draw site (`render/entities.rs::draw_npcs`)
/// calls [`tint_flags_from_buffs_with`].
pub fn tint_flags_from_buffs(n: &Npc) -> NpcTintFlags {
    tint_flags_from_buffs_with(n, false, false, false)
}

/// `NPC.canDisplayBuffs` (`NPC.cs:6213`, cleared for the Golem 245-248
/// parts only under `Main.getGoodWorld`, `:18052-18066`). The shared
/// `Npc::can_display_buffs` helper gates the same way here and in the
/// light/BuffApplyVFX folds (audit 4 c12652). The draw-side caller threads
/// the world's `SeedFlags::FOR_THE_WORTHY` (`EmpressDrawCtx::good_world`,
/// A02-0135); the sim-side folds pass their own world flag.
fn can_display_buffs(n: &Npc, get_good_world: bool) -> bool {
    n.can_display_buffs(get_good_world)
}

/// `NPC.AppearsFriendlyToHunterPotion` (`NPC.cs:92266-92275`) over the port's
/// `Npc`: `friendly || catchItem > 0 || (damage == 0 && lifeMax == 5)` then
/// the `HunterPotionFriendlyOverride` row (`ID/NPCID.cs:4462-4466`). The
/// predicate itself is `tr_core::shimmer::appears_friendly_to_hunter_potion`
/// (keep-one); this is only the field adapter (`NPC.catchItem` is the
/// `SetDefaults` table `bug_net::catch_item`, the butterfly reading `ai[2]`;
/// `NPC.damage` is the `damage_override`/contact pair).
pub fn appears_friendly_to_hunter_potion(n: &Npc) -> bool {
    let cs_id = n.kind.cs_id();
    let catch_item = crate::bug_net::catch_item(cs_id as i32, n.ai[2]);
    let damage = n.damage_override.unwrap_or_else(|| n.kind.contact_damage());
    tr_core::shimmer::appears_friendly_to_hunter_potion(
        cs_id, n.friendly, catch_item, damage, n.max_hp,
    )
}

/// [`tint_flags_from_buffs`] with the Hunter-potion inputs supplied — the
/// exact seams the C# reads off `Main.SceneMetrics.PerspectivePlayer`
/// (`CanApplyHunterPotionEffects`, `NPC.cs:92277-92280`) and the drawn NPC
/// (`NPC.cs:92370-92399`): `hunter_active` = `detectCreature` (the caller's
/// `player.detect_creature`) and `hunter_friendly` =
/// `AppearsFriendlyToHunterPotion` (`:92375`). Zero RNG either way. The debuff
/// booleans come from the last-tick snapshot (`NPC.cs:93227-93411`; the slot
/// test `buffType <= 0 || buffTime <= 0` at `:93231` runs BEFORE `buffTime--`
/// `:93239-93242`, so a `1 -> 0` tick still sets its flag `:93243-93246` until
/// the next tick's reset `:93413-93454`). `get_good_world` is
/// `Main.getGoodWorld` (`SeedFlags::FOR_THE_WORTHY`, the draw site's
/// `EmpressDrawCtx::good_world`): under FTW the Golem 245-248 parts clear
/// `canDisplayBuffs` (`NPC.cs:18052-18066`, A02-0135).
pub fn tint_flags_from_buffs_with(
    n: &Npc,
    hunter_active: bool,
    hunter_friendly: bool,
    get_good_world: bool,
) -> NpcTintFlags {
    let b = &n.last_buff_flags;
    NpcTintFlags {
        // A02-0135 / `NPC.cs:92284` + `:18052-18066` — 245/246/247/248 clear
        // canDisplayBuffs only under Main.getGoodWorld (`FOR_THE_WORTHY`).
        can_display_buffs: can_display_buffs(n, get_good_world),
        broken_armor: b.broken_armor,          // `:93287-93290`
        poisoned: b.poisoned,                  // `:93243-93246`
        venom: b.venom,                        // `:93259-93262`
        chlorophyte_spore: b.chlorophyte_spore, // `:93263-93266`
        potent_acid: b.potent_acid,            // `:93267-93270`
        bleeding: b.bleeding,                  // `:93251-93254`
        hemorrhage: b.hemorrhage,              // `:93255-93258`
        midas: b.midas,                        // `:93279-93282`
        betsys_curse: b.betsys_curse,          // `:93363-93366`
        oiled: b.oiled,                        // `:93367-93370`
        stinky: b.stinky,                      // `:93323-93326`
        dripping_slime: b.dripping_slime,      // `:93311-93314`
        dripping_sparkle_slime: b.dripping_sparkle_slime, // `:93315-93318`
        ichor: b.ichor,                        // `:93283-93286`
        // The Hunter-potion inputs (`NPC.cs:92370-92399`): the perspective
        // player's `detectCreature` and the friendly predicate's result.
        hunter_active,
        life_max_gt_1: n.max_hp > 1,
        hunter_friendly,
    }
}

/// A stable hash of the tint-relevant buff state for the G6 `npc_key`
/// (`npc.rs::render_key`): two frames that differ only in an NPC's active
/// tint-buffs must not share a cached world range. Bit `i` = the i-th
/// last-tick snapshot flag in [`tint_flags_from_buffs`] order. The Golem
/// `canDisplayBuffs` refusal does NOT ride here — it is a static property
/// of the kind, and the kind already rides the key (the `<< 5` arm), so
/// buff-free worlds (Golem included) keep the pre-wiring key bit-for-bit.
/// The Hunter-potion inputs are NOT part of this bit set: they are the
/// player's `detectCreature` plus the per-NPC friendly choice, hashed by
/// [`hunter_key`] only while the potion is armed. ZERO RNG.
pub fn tint_key(n: &Npc) -> u32 {
    let f = tint_flags_from_buffs(n);
    let bits = [
        f.broken_armor,
        f.poisoned,
        f.venom,
        f.chlorophyte_spore,
        f.potent_acid,
        f.bleeding,
        f.hemorrhage,
        f.midas,
        f.betsys_curse,
        f.oiled,
        f.stinky,
        f.dripping_slime,
        f.dripping_sparkle_slime,
        f.ichor,
    ];
    let mut h = 0u32;
    for (i, b) in bits.iter().enumerate() {
        if *b {
            h |= 1 << i;
        }
    }
    h
}

/// G6 `npc_key` contribution of the Hunter-potion floor (`NPC.cs:92370-92399`)
/// while the perspective player's `detectCreature` is armed: non-zero exactly
/// when the floor can fire (`canDisplayBuffs` and `lifeMax > 1`), with the
/// friendly/hostile choice (`AppearsFriendlyToHunterPotion`, `:92375`) as
/// bit 0. `npc::render_key` XORs this per NPC only while the potion is in
/// force, so a potion gain/loss or a friendly flip invalidates the cached
/// world range while a potion-free frame keeps its pre-wiring key bit-for-bit.
/// ZERO RNG.
pub fn hunter_key(n: &Npc) -> u32 {
    if !can_display_buffs(n, false) || n.max_hp <= 1 {
        return 0;
    }
    0x4800_0000 | (appears_friendly_to_hunter_potion(n) as u32)
}

/// `NPC.buffColor` (`NPC.cs:92244-92251`): per-channel
/// `(byte)((float)(int)channel * mult)` — the int widen then f32 multiply
/// then byte truncate (toward zero; the product of a 0..255 byte and a
/// 0..1 multiplier never exceeds 255 here, so no wrap). Alpha rides too.
pub fn buff_color(color: [u8; 4], r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    [
        (color[0] as f32 * r) as u8,
        (color[1] as f32 * g) as u8,
        (color[2] as f32 * b) as u8,
        (color[3] as f32 * a) as u8,
    ]
}

/// The NPC flags `GetNPCColorTintedByBuffs` reads, in the C# arm order.
/// Every field mirrors the `UpdateNPC_BuffSetFlags` flag (`NPC.cs:93227-
/// 93411`) the caller folds from the live buff bar; `can_display_buffs` is
/// the `NPC.canDisplayBuffs` field (`:6213`, default true; the 245/246/247/
/// 248 mini-bosses clear it `:18052-18066`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcTintFlags {
    /// `canDisplayBuffs` (`:92284`) — false returns the colour untouched.
    pub can_display_buffs: bool,
    pub broken_armor: bool,        // `:92292`
    pub poisoned: bool,            // `:92299`
    pub venom: bool,               // `:92305`
    pub chlorophyte_spore: bool,   // `:92311`
    pub potent_acid: bool,         // `:92317`
    pub bleeding: bool,            // `:92323` (bleeding || hemorrhage)
    pub hemorrhage: bool,          // `:92323`
    pub midas: bool,               // `:92329`
    pub betsys_curse: bool,        // `:92335`
    pub oiled: bool,               // `:92341`
    pub stinky: bool,              // `:92348`
    pub dripping_slime: bool,      // `:92354`
    pub dripping_sparkle_slime: bool, // `:92360`
    pub ichor: bool,               // `:92366`
    /// `CanApplyHunterPotionEffects()` (`:92370`) — the perspective
    /// player's `detectCreature` (buff 17, `Player.cs:10096-10099`).
    pub hunter_active: bool,
    /// `lifeMax > 1` (`:92370`) — the hunter arm's second gate.
    pub life_max_gt_1: bool,
    /// `AppearsFriendlyToHunterPotion()` (`:92375`) — f47's predicate
    /// result (keep-one: `shimmer::appears_friendly_to_hunter_potion`).
    pub hunter_friendly: bool,
}

/// `NPC.GetNPCColorTintedByBuffs` (`NPC.cs:92282-92401`), verbatim arm
/// order. The running multipliers `num/num2/num3/a` start at 1 and each
/// debuff arm multiplies then re-applies `buffColor`; ichor REPLACES the
/// colour with (255,255,0,255); the hunter arm then floors each channel to
/// the friendly (50,255,50) or hostile (255,50,50) tint.
pub fn npc_color_tinted_by_buffs(color: [u8; 4], f: &NpcTintFlags) -> [u8; 4] {
    if !f.can_display_buffs {
        return color; // `:92284-92287`
    }
    let mut num = 1.0f32;
    let mut num2 = 1.0f32;
    let mut num3 = 1.0f32;
    let a = 1.0f32;
    let mut c = color;
    if f.broken_armor {
        num *= 0.75;
        num2 *= 0.75;
        num3 *= 0.75;
        c = buff_color(c, num, num2, num3, a); // `:92292-92298`
    }
    if f.poisoned {
        num *= 0.65;
        num3 *= 0.75;
        c = buff_color(c, num, num2, num3, a); // `:92299-92304`
    }
    if f.venom {
        num2 *= 0.45;
        num *= 0.75;
        c = buff_color(c, num, num2, num3, a); // `:92305-92310`
    }
    if f.chlorophyte_spore {
        num *= 0.65;
        num3 *= 0.75;
        c = buff_color(c, num, num2, num3, a); // `:92311-92316`
    }
    if f.potent_acid {
        num2 *= 0.45;
        num *= 0.75;
        c = buff_color(c, num, num2, num3, a); // `:92317-92322`
    }
    if f.bleeding || f.hemorrhage {
        num2 *= 0.85;
        num3 *= 0.85;
        c = buff_color(c, num, num2, num3, a); // `:92323-92328`
    }
    if f.midas {
        num3 *= 0.3;
        num *= 0.85;
        c = buff_color(c, num, num2, num3, a); // `:92329-92334`
    }
    if f.betsys_curse {
        num *= 0.8;
        num2 *= 0.6;
        c = buff_color(c, num, num2, num3, a); // `:92335-92340`
    }
    if f.oiled {
        num *= 0.4;
        num2 *= 0.4;
        num3 *= 0.4;
        c = buff_color(c, num, num2, num3, a); // `:92341-92347`
    }
    if f.stinky {
        num *= 0.7;
        num3 *= 0.55;
        c = buff_color(c, num, num2, num3, a); // `:92348-92353`
    }
    if f.dripping_slime {
        num *= 0.8;
        num2 *= 0.8;
        c = buff_color(c, num, num2, num3, a); // `:92354-92359`
    }
    if f.dripping_sparkle_slime {
        // `NPC.cs:92360-92365`: `num3 *= 0.85f; num2 *= 0.75f;` mutate the
        // running accumulators BEFORE the `buffColor` call, exactly like
        // the C# (the products stay in the accumulators for later arms).
        num3 *= 0.85;
        num2 *= 0.75;
        c = buff_color(c, num, num2, num3, a);
    }
    if f.ichor {
        c = [255, 255, 0, 255]; // `:92366-92369`
    }
    if f.hunter_active && f.life_max_gt_1 {
        // `:92370-92399` — the Hunter-potion floor: friendly green
        // (50,255,50), hostile red (255,50,50); each channel is a `max`.
        let (b, b2, b3) = if f.hunter_friendly {
            (50u8, 255u8, 50u8)
        } else {
            (255u8, 50u8, 50u8)
        };
        c[0] = c[0].max(b);
        c[1] = c[1].max(b2);
        c[2] = c[2].max(b3);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run one NPC buff tick and latch its `UpdateNPC_BuffSetFlags` snapshot
    /// onto `Npc::last_buff_flags`, exactly as `Npc::update_preamble_with`
    /// does in the live sim (`NPC.cs:91607-91608`).
    fn latch_buff_tick(n: &mut Npc) {
        let mut hp = n.hp;
        let max_hp = n.max_hp;
        let flags = n.buffs.update_buffs_tick(&mut hp, max_hp);
        n.hp = hp;
        n.last_buff_flags = flags;
    }

    /// `buffColor` (`:92244-92251`): the byte truncate toward zero —
    /// 200 * 0.65f32: the exact product 129.99999523… rounds to 130.0f
    /// (within half an f32 ulp of 130), so the truncate gives 130;
    /// 100 * 0.75 = 75 exact; 255 * 0.45f32 = 114.74999… → 114.
    #[test]
    fn w4_g78_buff_color_truncates_toward_zero() {
        assert_eq!(buff_color([200, 100, 255, 255], 0.65, 0.75, 0.45, 1.0), [130, 75, 114, 255]);
        // Identity multipliers keep the colour.
        assert_eq!(buff_color([10, 20, 30, 40], 1.0, 1.0, 1.0, 1.0), [10, 20, 30, 40]);
    }

    /// `:92284-92287`: `canDisplayBuffs == false` returns the colour
    /// untouched — even with every debuff + the hunter arm armed.
    #[test]
    fn w4_g78_no_display_returns_untouched() {
        let f = NpcTintFlags {
            can_display_buffs: false,
            hunter_active: true,
            life_max_gt_1: true,
            hunter_friendly: false,
            ichor: true,
            ..Default::default()
        };
        assert_eq!(npc_color_tinted_by_buffs([10, 20, 30, 255], &f), [10, 20, 30, 255]);
    }

    /// `:92370-92399`: the hunter floor — a dark hostile NPC lifts to
    /// (255,50,50), a friendly one to (50,255,50); a channel already above
    /// the floor is kept (the `max`).
    #[test]
    fn w4_g78_the_hunter_floor_lifts_each_channel() {
        let hostile = NpcTintFlags {
            can_display_buffs: true,
            hunter_active: true,
            life_max_gt_1: true,
            hunter_friendly: false,
            ..Default::default()
        };
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &hostile), [255, 50, 50, 255]);
        // A bright green channel (200) stays above the hostile G floor 50.
        assert_eq!(npc_color_tinted_by_buffs([0, 200, 0, 255], &hostile), [255, 200, 50, 255]);
        let friendly = NpcTintFlags { hunter_friendly: true, ..hostile };
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &friendly), [50, 255, 50, 255]);
    }

    /// `:92370`: the hunter arm needs BOTH `detectCreature` AND
    /// `lifeMax > 1` — a 1-life critter (the gold critters' lifeMax 5 pass,
    /// but a 1-life dummy does not) or an inactive potion floors nothing.
    #[test]
    fn w4_g78_the_hunter_arm_gates() {
        let base = NpcTintFlags { can_display_buffs: true, hunter_friendly: false, ..Default::default() };
        // lifeMax 1: no floor even with the potion active.
        let f = NpcTintFlags { hunter_active: true, life_max_gt_1: false, ..base };
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &f), [0, 0, 0, 255]);
        // Potion inactive: no floor.
        let f = NpcTintFlags { hunter_active: false, life_max_gt_1: true, ..base };
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &f), [0, 0, 0, 255]);
    }

    /// `:92366-92369`: ichor REPLACES the colour with (255,255,0,255)
    /// BEFORE the hunter floor — a hostile hunter-lit ichored NPC keeps
    /// G 255 (above the 50 floor) and lifts B to 50.
    #[test]
    fn w4_g78_ichor_replaces_then_hunter_floors() {
        let f = NpcTintFlags {
            can_display_buffs: true,
            ichor: true,
            hunter_active: true,
            life_max_gt_1: true,
            hunter_friendly: false,
            ..Default::default()
        };
        assert_eq!(npc_color_tinted_by_buffs([10, 20, 30, 255], &f), [255, 255, 50, 255]);
    }

    /// The accumulator compounding: brokenArmor (×0.75 all) THEN poisoned
    /// (num ×0.65, num3 ×0.75) re-applies the RUNNING product to the
    /// ALREADY-TRUNCATED colour — first arm [200,200,200] → [150,150,150];
    /// second arm R 150·(0.75f32·0.65f32) = 73.12499… → 73, G 150·0.75 =
    /// 112.5 → 112, B 150·0.5625 = 84.375 → 84 (the per-arm truncation
    /// compounds, exactly like the C#'s repeated buffColor calls).
    #[test]
    fn w4_g78_the_multipliers_compound_in_arm_order() {
        let f = NpcTintFlags {
            can_display_buffs: true,
            broken_armor: true,
            poisoned: true,
            ..Default::default()
        };
        assert_eq!(npc_color_tinted_by_buffs([200, 200, 200, 255], &f), [73, 112, 84, 255]);
    }

    // ---- the WIRING witnesses (the buff fold + the G6 tint key) ----

    /// `UpdateNPC_BuffSetFlags`' ids (`NPC.cs:93243-93370`): the fold maps
    /// each buff id to its flag; the `FindBuffIndex` immune gate hides an
    /// immune buff (the slime's Poisoned-20 row, `ID/NPCID.cs:398-404`).
    #[test]
    fn w4_g78_the_buff_fold_maps_the_csharp_ids() {
        let mut n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        let f = tint_flags_from_buffs(&n);
        assert!(f.can_display_buffs);
        assert!(!f.poisoned && !f.ichor && !f.midas);
        n.buffs.add_buff(20, 600); // Poisoned
        n.buffs.add_buff(69, 600); // Ichor
        n.buffs.add_buff(72, 600); // Midas
        n.buffs.add_buff(320, 600); // drippingSparkleSlime
        assert!(
            !tint_flags_from_buffs(&n).poisoned,
            "a fresh gain tints only from the next UpdateNPC (flag latch)"
        );
        latch_buff_tick(&mut n);
        let f = tint_flags_from_buffs(&n);
        assert!(f.poisoned && f.ichor && f.midas && f.dripping_sparkle_slime);
        assert!(!f.venom && !f.oiled, "unadded ids stay false");
        // The immune gate: a blue slime is immune to Poisoned 20 — the
        // AddBuff refuses, so the fold sees nothing.
        let mut s = Npc::new(crate::npc::NpcKind::Slime, 0.0, 0.0, 1, 0.0);
        s.buffs.add_buff(20, 600);
        latch_buff_tick(&mut s);
        assert!(!tint_flags_from_buffs(&s).poisoned);
    }

    /// `NPC.cs:18052-18066`: under `Main.getGoodWorld` the Golem
    /// body/head/fists (245-248) clear `canDisplayBuffs`; in a stock world
    /// (the draw-side default) it stays true, and the FREE head (249,
    /// `:18067-18070`) keeps it true either way.
    #[test]
    fn w4_g78_the_golem_parts_refuse_the_display() {
        use crate::npc::NpcKind::*;
        for k in [Golem, GolemHead, GolemFistLeft, GolemFistRight] {
            let n = Npc::new(k, 0.0, 0.0, 1, 0.0);
            assert!(tint_flags_from_buffs(&n).can_display_buffs, "{k:?} stock");
            assert!(!can_display_buffs(&n, true), "{k:?} FTW clears it");
            // The FTW refusal returns the colour untouched even with ichor.
            let mut n = n;
            n.buffs.add_buff(69, 600);
            latch_buff_tick(&mut n);
            let f = NpcTintFlags {
                can_display_buffs: can_display_buffs(&n, true),
                ..tint_flags_from_buffs(&n)
            };
            assert!(!f.can_display_buffs, "{k:?} FTW gate");
            assert_eq!(npc_color_tinted_by_buffs([10, 20, 30, 255], &f), [10, 20, 30, 255]);
        }
        let n = Npc::new(GolemHeadFree, 0.0, 0.0, 1, 0.0);
        assert!(tint_flags_from_buffs(&n).can_display_buffs, "249 keeps true");
        assert!(can_display_buffs(&n, true), "249 keeps true under FTW");
    }

    /// A02-0135 — `NPC.cs:92284` + `:18052-18066`: the draw-side fold takes
    /// `Main.getGoodWorld`; under `SeedFlags::FOR_THE_WORTHY` the Golem
    /// 245-248 parts' `canDisplayBuffs` is cleared, so the colour returns
    /// untouched even with a debuff (the stock world still tints).
    #[test]
    fn a02_0135_good_world_golem_parts_skip_the_draw_tint() {
        use crate::npc::NpcKind::*;
        for k in [Golem, GolemHead, GolemFistLeft, GolemFistRight] {
            let mut n = Npc::new(k, 0.0, 0.0, 1, 0.0);
            n.buffs.add_buff(69, 600); // Ichor
            latch_buff_tick(&mut n);
            let ftw = tint_flags_from_buffs_with(&n, false, false, true);
            assert!(!ftw.can_display_buffs, "{k:?} FTW clears canDisplayBuffs");
            assert_eq!(
                npc_color_tinted_by_buffs([10, 20, 30, 255], &ftw),
                [10, 20, 30, 255],
                "{k:?}: `if (!canDisplayBuffs) return npcColor;`"
            );
            let stock = tint_flags_from_buffs_with(&n, false, false, false);
            assert!(stock.can_display_buffs, "{k:?} stock keeps canDisplayBuffs");
            assert_eq!(
                npc_color_tinted_by_buffs([10, 20, 30, 255], &stock),
                [255, 255, 0, 255],
                "{k:?}: stock ichor still replaces the colour"
            );
        }
        let free = Npc::new(GolemHeadFree, 0.0, 0.0, 1, 0.0);
        assert!(
            tint_flags_from_buffs_with(&free, false, false, true).can_display_buffs,
            "249 keeps canDisplayBuffs under FTW"
        );
    }

    /// The G6 `npc_key` widening: an ichor gain changes the tint key, an
    /// expiry (time 0) restores it — two frames differing only in the buff
    /// bar must not share the cached world range (the d70-tint precedent).
    #[test]
    fn w4_g78_the_tint_key_tracks_the_buff_bar() {
        let mut n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        let k0 = tint_key(&n);
        assert_eq!(k0, 0, "a clean bar hashes to zero");
        n.buffs.add_buff(69, 600);
        latch_buff_tick(&mut n);
        let k1 = tint_key(&n);
        assert_ne!(k0, k1, "the ichor gain must change the key");
        assert_eq!(k1, 1 << 13, "ichor is bit 13 of the fold order");
        n.buffs.buff_time[n.buffs.find_buff_index(69).unwrap()] = 0;
        // The drained slot's flag outlives it for the frame (C# reset is on the
        // next UpdateNPC, `NPC.cs:93231-93246`/`:93413-93454`).
        assert_eq!(tint_key(&n), k1, "the flag holds until the next tick");
        latch_buff_tick(&mut n);
        assert_eq!(tint_key(&n), k0, "the expiry tick restores the key");
        // The Golem refusal does NOT ride the key (the kind already does):
        // a clean Golem hashes to zero like a clean DemonEye — buff-free
        // worlds keep the pre-wiring key bit-for-bit.
        let g = Npc::new(crate::npc::NpcKind::Golem, 0.0, 0.0, 1, 0.0);
        assert_eq!(tint_key(&g), 0);
    }

    /// a04-S05-086-3 — the Hunter-potion inputs ride the parameterised
    /// fold: `detectCreature` (`hunter_active`) + the friendly predicate
    /// (`hunter_friendly`) reach the chain (`NPC.cs:92370-92399`), the
    /// plain `tint_flags_from_buffs` keeps both false (the live draw site
    /// calls [`tint_flags_from_buffs_with`]).
    #[test]
    fn a04_s05_086_3_the_hunter_inputs_reach_the_fold() {
        let n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        let plain = tint_flags_from_buffs(&n);
        assert!(!plain.hunter_active && !plain.hunter_friendly);
        let hostile = tint_flags_from_buffs_with(&n, true, false, false);
        assert!(hostile.hunter_active && !hostile.hunter_friendly);
        assert_eq!(
            npc_color_tinted_by_buffs([0, 0, 0, 255], &hostile),
            [255, 50, 50, 255],
            "the hostile floor is reachable through the fold"
        );
        let friendly = tint_flags_from_buffs_with(&n, true, true, false);
        assert!(friendly.hunter_friendly);
        assert_eq!(
            npc_color_tinted_by_buffs([0, 0, 0, 255], &friendly),
            [50, 255, 50, 255]
        );
    }

    /// c1204 — `NPC.cs:92360-92365`: the drippingSparkleSlime arm mutates
    /// the running accumulators (`num3 *= 0.85f; num2 *= 0.75f;`) before
    /// `buffColor(npcColor, num, num2, num3, a)`:
    /// `if (drippingSparkleSlime) { num3 *= 0.85f; num2 *= 0.75f;
    /// npcColor = buffColor(npcColor, num, num2, num3, a); }`.
    /// `buffColor` truncates each channel: 200*0.75f32 = 150 exact,
    /// 200*0.85f32 = 170.000005 -> 170; 255*0.85f32 = 216.75 -> 216.
    /// A later arm (the hunter floor) applies after the truncated colour.
    #[test]
    fn c1204_dripping_sparkle_slime_accumulates_before_later_arms() {
        let sparkle_only = NpcTintFlags {
            can_display_buffs: true,
            dripping_sparkle_slime: true,
            ..Default::default()
        };
        assert_eq!(
            npc_color_tinted_by_buffs([200, 200, 200, 255], &sparkle_only),
            [200, 150, 170, 255]
        );
        assert_eq!(
            npc_color_tinted_by_buffs([100, 100, 255, 255], &sparkle_only),
            [100, 75, 216, 255]
        );
        // Combined with a later arm: the hostile hunter floor
        // (`:92370-92399`) takes `max` with (255,50,50) AFTER the sparkle
        // arm's truncation.
        let hostile = NpcTintFlags {
            hunter_active: true,
            life_max_gt_1: true,
            ..sparkle_only
        };
        assert_eq!(
            npc_color_tinted_by_buffs([200, 200, 200, 255], &hostile),
            [255, 150, 170, 255]
        );
        // And ichor (`:92366-92369`) still REPLACES the sparkle colour.
        let ichor = NpcTintFlags { ichor: true, ..sparkle_only };
        assert_eq!(
            npc_color_tinted_by_buffs([200, 200, 200, 255], &ichor),
            [255, 255, 0, 255]
        );
    }

    /// The LIVE chain end-to-end: a poisoned DemonEye's light colour
    /// [200,200,200] rides the fold + the chain → R 200·0.65f32 = 130 (the
    /// 129.99999523 product rounds to 130.0f), G untouched 200, B
    /// 200·0.75 = 150. The plain fold keeps the hunter inputs `false` (the
    /// live draw site calls [`tint_flags_from_buffs_with`]).
    #[test]
    fn w4_g78_the_wired_chain_tints_a_poisoned_npc() {
        let mut n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        n.buffs.add_buff(20, 600);
        latch_buff_tick(&mut n);
        let f = tint_flags_from_buffs(&n);
        assert!(!f.hunter_active, "the plain fold keeps the hunter input false");
        assert_eq!(npc_color_tinted_by_buffs([200, 200, 200, 255], &f), [130, 200, 150, 255]);
    }

    /// W4-g78 wiring — the Hunter floor reaches the LIVE draw inputs: the
    /// perspective player's `detectCreature` + the NPC's friendly predicate
    /// (`NPC.cs:92266-92275`) feed `tint_flags_from_buffs_with`; a
    /// debuff-free hostile DemonEye lifts to (255,50,50), a town NPC to
    /// (50,255,50) (`NPC.cs:92370-92399`).
    #[test]
    fn w4_g78_the_live_hunter_inputs_tint_a_clean_npc() {
        let mut hostile = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        hostile.max_hp = 100; // lifeMax > 1
        assert!(!appears_friendly_to_hunter_potion(&hostile));
        let f = tint_flags_from_buffs_with(
            &hostile,
            true,
            appears_friendly_to_hunter_potion(&hostile),
            false,
        );
        assert_eq!(
            npc_color_tinted_by_buffs([0, 0, 0, 255], &f),
            [255, 50, 50, 255],
            "hostile hunter floor"
        );
        let mut town = Npc::new(crate::npc::NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        town.max_hp = 100;
        town.friendly = true; // `NPC.friendly` (`NPC.cs:6577`)
        assert!(appears_friendly_to_hunter_potion(&town));
        let f = tint_flags_from_buffs_with(
            &town,
            true,
            appears_friendly_to_hunter_potion(&town),
            false,
        );
        assert_eq!(
            npc_color_tinted_by_buffs([0, 0, 0, 255], &f),
            [50, 255, 50, 255],
            "friendly hunter floor"
        );
        // Potion off: no floor even for an eligible NPC.
        let f = tint_flags_from_buffs_with(&hostile, false, false, false);
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &f), [0, 0, 0, 255]);
        // lifeMax == 1: the hunter arm's `lifeMax > 1` gate refuses the floor.
        let mut one_life = hostile;
        one_life.max_hp = 1;
        let f = tint_flags_from_buffs_with(
            &one_life,
            true,
            appears_friendly_to_hunter_potion(&one_life),
            false,
        );
        assert_eq!(npc_color_tinted_by_buffs([0, 0, 0, 255], &f), [0, 0, 0, 255]);
    }

    /// The G6 key: while the potion is armed an eligible NPC's [`hunter_key`]
    /// is non-zero and `npc::render_key` changes with it; a potion-free
    /// frame, a Golem (canDisplayBuffs false) and a 1-life NPC contribute 0.
    #[test]
    fn w4_g78_the_hunter_key_tracks_the_potion() {
        let mut n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        n.max_hp = 100;
        assert_ne!(hunter_key(&n), 0);
        let off = crate::npc::render_key(std::slice::from_ref(&n), false);
        let on = crate::npc::render_key(std::slice::from_ref(&n), true);
        assert_ne!(on, off, "a potion gain must rebuild the cached range");
        // Stock world: canDisplayBuffs is true for the Golem too (it clears
        // only under Main.getGoodWorld, `NPC.cs:17887`/`:18052-18066`).
        let mut g = Npc::new(crate::npc::NpcKind::Golem, 0.0, 0.0, 1, 0.0);
        g.max_hp = 100;
        assert_ne!(hunter_key(&g), 0, "stock Golem keeps canDisplayBuffs");
        let mut dummy = n;
        dummy.max_hp = 1;
        assert_eq!(hunter_key(&dummy), 0, "lifeMax > 1 gate");
    }

    /// c1203 (flipped after the last-tick snapshot fix): C#
    /// `UpdateNPC_BuffSetFlags` skips a slot only when `buffType <= 0 ||
    /// buffTime <= 0` BEFORE the decrement (`NPC.cs:93231-93242`), so the
    /// tick that drains the last point (`1 -> 0`) still sets `poisoned =
    /// true` (`:93243-93246`) and the frame's `GetNPCColorTintedByBuffs`
    /// (`:92282`) keeps the tint until the next tick's reset (`:93413-93454`).
    /// The fold now reads `Npc::last_buff_flags`, the same persistent fields.
    #[test]
    fn c1203_last_tick_keeps_the_tint_for_the_draining_frame() {
        let mut n = Npc::new(crate::npc::NpcKind::DemonEye, 0.0, 0.0, 1, 0.0);
        n.buffs.add_buff(20, 1);
        assert!(
            !tint_flags_from_buffs(&n).poisoned,
            "not tinted before the UpdateNPC that latches the flag"
        );
        latch_buff_tick(&mut n);
        // C# still colours this frame (the flag outlives the drained slot).
        assert!(
            tint_flags_from_buffs(&n).poisoned,
            "the 1 -> 0 tick still sets poisoned = true for this frame"
        );
        // The next UpdateNPC resets then sets from the (now empty) bar.
        latch_buff_tick(&mut n);
        assert!(
            !tint_flags_from_buffs(&n).poisoned,
            "the flag clears on the next tick's reset"
        );
    }
}
