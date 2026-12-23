//! S1-C-12 wave D — the LOW-tier armor sets' FLAG halves
//! (`ArmorSetBonuses.Benefits`, `DataStructures/ArmorSetBonuses.cs:10-386`,
//! the registration rows `:394-483`), kept in a module disjoint from the
//! stat halves (`tr-core/src/armor_sets.rs`) and the accessory families
//! (waves A/B/C).
//!
//! What lands here (the rows the port did not carry yet):
//! * Ash Wood 5279/5280/5281 (`:402`, `Benefits.AshWood` `:382-385`):
//!   `ashWoodBonus` — the lava hit's halves (`Player.cs:27881-27896`);
//! * Gladiator 3187/3188/3189 (`:412`, `:329-332`): `noKnockback` (the
//!   Hurt gate already reads it, `player.rs::hurt_inner`,
//!   `Player.cs:38898-38903`);
//! * Fossil 3374/3375/3376 (`:414`, `:339-342`): `ammoCost80`;
//! * Shadow Scale (`:432`, `:314-317`): `shadowArmor` — the 2×2×2 piece
//!   Cartesian product ({102,956}×{101,957}×{100,958},
//!   `ArmorSetBonus.cs:98-126`) and the movement boost
//!   (`Player.cs:26695-26701`);
//! * Crimson 792/793/794 (`:433`, `:250-253`): `crimsonRegen` — the
//!   `RegenInputs` `extra_time`/`extra_ramp_scale` arms
//!   (`Player.cs:19218-19221`, `:19346-19349`);
//! * Meteor 123/124/125 (`:436`, `:266-269`): `spaceGun` — the mana-pay
//!   skip (`Player.cs:53356-53359`) and the regen-delay skip
//!   (`:51292-51295`);
//! * Frost 684/685/686 (`:437`, `:271-276`): `frostBurn` (the +10%
//!   melee/ranged damage half already rides `tr-core`'s `SET_STATS`);
//! * Molten 231/232/233 (`:439`, `:283-291`): `fireWalk` + the GATED
//!   `buffImmune[24]` (`!vampireBurningInSunlight`, `:287-290` — the
//!   ungated `tr-core` row moved here);
//! * the ranged-head ammo sets: Cobalt 373/374/375 (`:450`, `:176-179`),
//!   Mythril 378/379/380 (`:453`, `:191-194`), Adamantite 402/403/404
//!   (`:456`, `:207-210`);
//! * the mixed-piece completions' table rows for Jungle (`:438`), Snow
//!   (`:440`) and Mining (`:441`) — their STAT/immunity halves ride the
//!   extended `tr-core` tables; the rows here carry the Lang keys and
//!   the tooltip counts.
//!
//! Boundary (docs/ANALYSIS.md "S1-C-12 wave D"): the stat halves
//! (`set_stats`/`set_bonus_defense`/`set_buff_immunity`'s Snow rows) stay
//! in `tr-core/src/armor_sets.rs` (E-7c / M3-EQUIP territory) and are NOT
//! re-applied here; E-7c's `buff_effects_accessory.rs` owns the buff-slot
//! arms (pets/imbues/tongued/…), not these set flags. The ammo-cost flags
//! are granted in `world_sim/player.rs::grant_ammo_mastery` instead of
//! the main seam: that pass clears and re-derives the ammo flags AFTER
//! `update_with_grapple` runs (the call site, `world_sim/player.rs:796`),
//! so a grant here would be wiped the same tick.
//!
//! Deliberately deferred (cited, ANALYSIS): the `frostBurn` PROJECTILE
//! on-hit consumers (`Projectile.cs:11456-11459`/`:11791-11794`/`:17334-17340`
//! — the melee StatusToNPC half landed with S1-P-i10,
//! `melee_on_hit.rs`; `magmaStone`'s melee half likewise), the
//! `lavaRose` halves of the Ash Wood row (`Player.cs:27869`,
//! `:27897-27901` — no `lavaRose` field), the remix-world lava variants
//! (`:27883-27887`, `:27890-27893`), the crimson heal-chunk dust
//! (`:19398-19412`, visual), the empressBrooch/Magiluminescence movement
//! arms (`:26684-26694`, no fields) and the `BuildLookup` group-by
//! overwrite quirk (`ArmorSetBonuses.cs:486-510` — the wave-D rows'
//! piece ids are disjoint, so the Head-then-Body scan of
//! `GetCompleteSet` `:512-531` collapses to a plain complete-row scan).

use crate::inv::ARMOR;
use crate::item::ItemSlot;
use crate::player::Player;
use tr_core::localization::Substitution;

/// `ArmorSetBonus.PartType` (`ArmorSetBonus.cs:10-16`): the piece that
/// decides the set's variant (the head-variant ore sets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimaryPart {
    None,
    Head,
    Body,
    Legs,
}

/// The flag halves of `ArmorSetBonuses.Benefits` this wave ports. The
/// stat halves (`meleeDamage`, `manaCost`, `pickSpeed`, the Snow
/// immunities) are `tr-core`'s and do not appear here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetFlag {
    /// `Benefits.ShadowScale` (`ArmorSetBonuses.cs:314-317`).
    ShadowArmor,
    /// `Benefits.Crimson` (`:250-253`).
    CrimsonRegen,
    /// `Benefits.SpectreHealing`'s `ghostHeal` flag (`:255-259`, W4-d6
    /// residual) — the `magicDamage -= 0.4f` half rides tr-core SET_STATS.
    SpectreHeal,
    /// `Benefits.SpectreDamage` (`:261-264`) — `ghostHurt = true`; the 356
    /// spawn consumer stays the documented M3-EQUIP skip.
    SpectreHurt,
    /// `Benefits.Meteor` (`:266-269`).
    SpaceGun,
    /// `Benefits.Gladiator` (`:329-332`).
    NoKnockback,
    /// `Benefits.Molten`'s `fireWalk` (`:286`).
    FireWalk,
    /// `Benefits.Molten`'s gated `buffImmune[24]` (`:287-290`).
    MoltenFireImmune,
    /// `Benefits.AshWood` (`:382-385`).
    AshWoodBonus,
    /// `Benefits.Frost`'s `frostBurn` (`:273`).
    FrostBurn,
    /// `Benefits.Fossil`/`CobaltRanged`/`MythrilRanged` (`:339-342`,
    /// `:176-179`, `:191-194`) — granted in the ammo-mastery seam.
    AmmoCost80,
    /// `Benefits.AdamantiteRanged` (`:207-210`) — ammo-mastery seam.
    AmmoCost75,
    /// `Benefits.Hallowed` (`ArmorSetBonuses.cs:233-236`) and
    /// `HallowedSummoner`'s second half (`:227-231`): `onHitDodge = true` —
    /// the "Holy Protection" strike-grant (`Player.OnHit` `:6928-6931`).
    /// W4-d115.
    OnHitDodge,
    /// H6-5 — `Benefits.Orichalcum` (`ArmorSetBonuses.cs:217-220`):
    /// `onHitPetal = true`, the strike-grant flag `Player.OnHit`'s petal arm
    /// (`:6954-6976`) consumes to spawn the 221 FlowerPetal.
    OnHitPetal,
    /// F4-S1 — `Benefits.Palladium` (`ArmorSetBonuses.cs:212-215`):
    /// `onHitRegen = true`; `Player.OnHit` (`:6932-6935`) re-grants Rapid
    /// Healing (58) for 300 ticks.
    OnHitRegen,
    /// F4-S1 — `Benefits.Titanium` (`ArmorSetBonuses.cs:222-225`):
    /// `onHitTitaniumStorm = true`; `Player.OnHit` (`:6918-6927`) sets the
    /// 10-tick cooldown, re-grants Titanium Storm (306) and spawns a 908.
    OnHitTitaniumStorm,
    /// W4-e1 — `Benefits.Solar` (`ArmorSetBonuses.cs:37-40`): the Solar Flare
    /// set's shield-charge machine (`ApplySetBonus_Solar`,
    /// `Player.cs:16467-16540`, dust site 16490). The machine runs in
    /// `player.rs::apply_set_bonus_solar` (it queues dust); the flag here is
    /// `setSolar`.
    Solar,
    /// W4-e1 — `Benefits.Vortex` (`ArmorSetBonuses.cs:42-45`): `setVortex`
    /// (the stealth ring dust sites 26059/26069, `Player.cs:26008-26077`).
    Vortex,
    /// F4-16 — the three Chlorophyte sets (`ArmorSetBonuses.cs:129-147`):
    /// `AddBuff(60, 5)` + `setChlorophyte = true` each tick. The melee
    /// `endurance += 0.05` and summon `maxMinions += 2` stat halves ride the
    /// tr-core `SET_STATS` rows.
    Chlorophyte,
    /// `Benefits.Angler` (`ArmorSetBonuses.cs:149-152`):
    /// `player.anglerSetSpawnReduction = true` — the `NPC.GetSpawnRate`
    /// rate ×1.3 / `maxSpawns` ×0.7 arm (`NPC.cs:718-722`). The registration
    /// rows land here; the write itself is BLOCKED-CROSSFILE: the port has
    /// no `Player` field (its declaration + `ResetEffects` clear, `:18830`,
    /// live in `player.rs`) and the `SpawnFlags.angler_set` feed is
    /// `world_sim/npcs.rs:14019`.
    Angler,
}

/// One `ArmorSetBonuses.All` entry (`ArmorSetBonus.cs:128-142`): the
/// registration triple, the Lang `textKey` (`Description =
/// Language.GetText(TextKey)`, `:135`), the primary part and the flag
/// halves. The array registrations are expanded into their Cartesian
/// products (`Builder.Set(int[], int[], int[])`, `:98-126`).
pub struct ArmorSetRow {
    pub name: &'static str,
    pub text_key: &'static str,
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub primary: PrimaryPart,
    pub flags: &'static [SetFlag],
}

/// The `ArmorSetBonuses.Initialize` registration rows (`:392-484`): the
/// wave-D families first (in source order, with their flag halves), then
/// the remaining tooltip-only families appended at the end — their benefit
/// halves are `tr-core`'s `SET_STATS` rows or separate machine seams, so
/// they carry no flags here. Jungle/Snow/Mining carry no flags either —
/// their halves are `tr-core`'s stat/immunity tables (extended with the
/// same mixed triples).
pub const SETS: &[ArmorSetRow] = &[
    // `:402` — Benefits.AshWood.
    ArmorSetRow {
        name: "AshWood",
        text_key: "ArmorSetBonus.AshWood",
        head: 5279,
        body: 5280,
        legs: 5281,
        primary: PrimaryPart::None,
        flags: &[SetFlag::AshWoodBonus],
    },
    // `:412` — Benefits.Gladiator.
    ArmorSetRow {
        name: "Gladiator",
        text_key: "ArmorSetBonus.Gladiator",
        head: 3187,
        body: 3188,
        legs: 3189,
        primary: PrimaryPart::None,
        flags: &[SetFlag::NoKnockback],
    },
    // `:459-460` — Benefits.Orichalcum: the three head variants expand to the
    // three set triples (`Create(...).Set(1210,1213,1214).Set(1211,...)
    // .Set(1212,...)`). The set grants `onHitPetal` (the 221 FlowerPetal
    // producer). H6-5.
    ArmorSetRow {
        name: "Orichalcum",
        text_key: "ArmorSetBonus.Orichalcum",
        head: 1210,
        body: 1213,
        legs: 1214,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitPetal],
    },
    ArmorSetRow {
        name: "Orichalcum",
        text_key: "ArmorSetBonus.Orichalcum",
        head: 1211,
        body: 1213,
        legs: 1214,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitPetal],
    },
    ArmorSetRow {
        name: "Orichalcum",
        text_key: "ArmorSetBonus.Orichalcum",
        head: 1212,
        body: 1213,
        legs: 1214,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitPetal],
    },
    // F4-S1 — `:457-458` Benefits.Palladium: the three head variants
    // (1205/1206/1207) over the shared body 1208 + legs 1209 →
    // `onHitRegen`.
    ArmorSetRow {
        name: "Palladium",
        text_key: "ArmorSetBonus.Palladium",
        head: 1205,
        body: 1208,
        legs: 1209,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitRegen],
    },
    ArmorSetRow {
        name: "Palladium",
        text_key: "ArmorSetBonus.Palladium",
        head: 1206,
        body: 1208,
        legs: 1209,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitRegen],
    },
    ArmorSetRow {
        name: "Palladium",
        text_key: "ArmorSetBonus.Palladium",
        head: 1207,
        body: 1208,
        legs: 1209,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitRegen],
    },
    // F4-S1 — `:461-462` Benefits.Titanium: the three head variants
    // (1215/1216/1217) over the shared body 1218 + legs 1219 →
    // `onHitTitaniumStorm`.
    ArmorSetRow {
        name: "Titanium",
        text_key: "ArmorSetBonus.Titanium",
        head: 1215,
        body: 1218,
        legs: 1219,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitTitaniumStorm],
    },
    ArmorSetRow {
        name: "Titanium",
        text_key: "ArmorSetBonus.Titanium",
        head: 1216,
        body: 1218,
        legs: 1219,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitTitaniumStorm],
    },
    ArmorSetRow {
        name: "Titanium",
        text_key: "ArmorSetBonus.Titanium",
        head: 1217,
        body: 1218,
        legs: 1219,
        primary: PrimaryPart::None,
        flags: &[SetFlag::OnHitTitaniumStorm],
    },
    // `:414` — Benefits.Fossil.
    ArmorSetRow {
        name: "Fossil",
        text_key: "ArmorSetBonus.Fossil",
        head: 3374,
        body: 3375,
        legs: 3376,
        primary: PrimaryPart::None,
        flags: &[SetFlag::AmmoCost80],
    },
    // `:432` — Benefits.ShadowScale: {102,956}×{101,957}×{100,958},
    // head-outer/body-middle/legs-inner (`ArmorSetBonus.cs:112-124`).
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 102, body: 101, legs: 100, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 102, body: 101, legs: 958, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 102, body: 957, legs: 100, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 102, body: 957, legs: 958, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 956, body: 101, legs: 100, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 956, body: 101, legs: 958, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 956, body: 957, legs: 100, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    ArmorSetRow { name: "ShadowScale", text_key: "ArmorSetBonus.ShadowScale", head: 956, body: 957, legs: 958, primary: PrimaryPart::None, flags: &[SetFlag::ShadowArmor] },
    // `:433` — Benefits.Crimson.
    ArmorSetRow {
        name: "Crimson",
        text_key: "ArmorSetBonus.Crimson",
        head: 792,
        body: 793,
        legs: 794,
        primary: PrimaryPart::None,
        flags: &[SetFlag::CrimsonRegen],
    },
    // `:434` — Benefits.SpectreHealing (PartType.Head; the −40% magic
    // damage half rides tr-core SET_STATS, W4-d6 residual).
    ArmorSetRow {
        name: "SpectreHealing",
        text_key: "ArmorSetBonus.SpectreHealing",
        head: 1503,
        body: 1504,
        legs: 1505,
        primary: PrimaryPart::Head,
        flags: &[SetFlag::SpectreHeal],
    },
    // `:435` — Benefits.SpectreDamage (PartType.Head).
    ArmorSetRow {
        name: "SpectreDamage",
        text_key: "ArmorSetBonus.SpectreDamage",
        head: 2189,
        body: 1504,
        legs: 1505,
        primary: PrimaryPart::Head,
        flags: &[SetFlag::SpectreHurt],
    },
    // `:436` — Benefits.Meteor.
    ArmorSetRow {
        name: "Meteor",
        text_key: "ArmorSetBonus.Meteor",
        head: 123,
        body: 124,
        legs: 125,
        primary: PrimaryPart::None,
        flags: &[SetFlag::SpaceGun],
    },
    // `:437` — Benefits.Frost (the damage half rides tr-core SET_STATS).
    ArmorSetRow {
        name: "Frost",
        text_key: "ArmorSetBonus.Frost",
        head: 684,
        body: 685,
        legs: 686,
        primary: PrimaryPart::None,
        flags: &[SetFlag::FrostBurn],
    },
    // `:438` — Benefits.Jungle: {228,960}×{229,961}×{230,962}. The
    // `manaCost -= 0.16f` half rides tr-core SET_STATS (all 8 triples).
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 228, body: 229, legs: 230, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 228, body: 229, legs: 962, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 228, body: 961, legs: 230, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 228, body: 961, legs: 962, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 960, body: 229, legs: 230, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 960, body: 229, legs: 962, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 960, body: 961, legs: 230, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Jungle", text_key: "ArmorSetBonus.Jungle", head: 960, body: 961, legs: 962, primary: PrimaryPart::None, flags: &[] },
    // `:439` — Benefits.Molten (the meleeDamage half rides tr-core).
    ArmorSetRow {
        name: "Molten",
        text_key: "ArmorSetBonus.Molten",
        head: 231,
        body: 232,
        legs: 233,
        primary: PrimaryPart::None,
        flags: &[SetFlag::FireWalk, SetFlag::MoltenFireImmune],
    },
    // `:440` — Benefits.Snow: {803,978}×{804,979}×{805,980}. The
    // buffImmune[46]/[47] halves ride tr-core set_buff_immunity (all 8).
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 803, body: 804, legs: 805, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 803, body: 804, legs: 980, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 803, body: 979, legs: 805, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 803, body: 979, legs: 980, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 978, body: 804, legs: 805, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 978, body: 804, legs: 980, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 978, body: 979, legs: 805, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Snow", text_key: "ArmorSetBonus.Snow", head: 978, body: 979, legs: 980, primary: PrimaryPart::None, flags: &[] },
    // `:441` — Benefits.Mining: {88,5588,4008}×{410,5589}×{411,5590}.
    // The pickSpeed half rides tr-core SET_STATS (all 12 triples).
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 88, body: 410, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 88, body: 410, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 88, body: 5589, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 88, body: 5589, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 5588, body: 410, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 5588, body: 410, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 5588, body: 5589, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 5588, body: 5589, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 4008, body: 410, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 4008, body: 410, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 4008, body: 5589, legs: 411, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Mining", text_key: "ArmorSetBonus.Mining", head: 4008, body: 5589, legs: 5590, primary: PrimaryPart::None, flags: &[] },
    // F4-16 — `:442-444` the three Chlorophyte sets: `AddBuff(60, 5)` +
    // `setChlorophyte = true` each tick (`ArmorSetBonuses.cs:129-147`). The
    // melee `endurance += 0.05f` / summon `maxMinions += 2` stat halves are
    // tr-core SET_STATS rows; this seam only grants the leaf-crystal buff +
    // flag (the `UpdateArmorSets_Always_Chlorophyte` clear keeps it honest).
    ArmorSetRow { name: "ChlorophyteMelee", text_key: "ArmorSetBonus.ChlorophyteMelee", head: 1001, body: 1004, legs: 1005, primary: PrimaryPart::Head, flags: &[SetFlag::Chlorophyte] },
    ArmorSetRow { name: "ChlorophyteSummon", text_key: "ArmorSetBonus.ChlorophyteSummon", head: 5524, body: 1004, legs: 1005, primary: PrimaryPart::Head, flags: &[SetFlag::Chlorophyte] },
    ArmorSetRow { name: "Chlorophyte", text_key: "ArmorSetBonus.Chlorophyte", head: 1003, body: 1004, legs: 1005, primary: PrimaryPart::Head, flags: &[SetFlag::Chlorophyte] },
    ArmorSetRow { name: "Chlorophyte", text_key: "ArmorSetBonus.Chlorophyte", head: 1002, body: 1004, legs: 1005, primary: PrimaryPart::Head, flags: &[SetFlag::Chlorophyte] },
    // `:445` — Benefits.Angler: {2367,5591}×{2368,5592}×{2369,5593}
    // (`Create(...).Set(new int[2]{2367,5591}, ...)`, `ArmorSetBonuses.cs:445`).
    // The benefit is `player.anglerSetSpawnReduction = true` (`:149-152`),
    // which `NPC.GetSpawnRate` reads as rate ×1.3 / cap ×0.7 (`NPC.cs:718-722`);
    // the spawner consumer already exists (`spawner.rs:1270-1272`).
    // BLOCKED-CROSSFILE: arming it needs a `Player` field + its `ResetEffects`
    // clear (`Player.cs:18830`, `crates/tr-app/src/player.rs`) and the
    // `SpawnFlags.angler_set` feed (`world_sim/npcs.rs:14019`) — the rows below
    // complete the registration/tooltip tables only.
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 2367, body: 2368, legs: 2369, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 2367, body: 2368, legs: 5593, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 2367, body: 5592, legs: 2369, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 2367, body: 5592, legs: 5593, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 5591, body: 2368, legs: 2369, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 5591, body: 2368, legs: 5593, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 5591, body: 5592, legs: 2369, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    ArmorSetRow { name: "Angler", text_key: "ArmorSetBonus.Angler", head: 5591, body: 5592, legs: 5593, primary: PrimaryPart::None, flags: &[SetFlag::Angler] },
    // `:448` — Benefits.CobaltCaster (PartType.Head): `manaCost -= 0.14f` is a
    // tr-core `SET_STATS` row, so this tooltip registration carries no flag.
    ArmorSetRow { name: "CobaltCaster", text_key: "ArmorSetBonus.CobaltCaster", head: 371, body: 374, legs: 375, primary: PrimaryPart::Head, flags: &[] },
    // `:449` — Benefits.CobaltMelee (PartType.Head): `meleeSpeed += 0.15f`
    // (tr-core `SET_STATS`), no flag half.
    ArmorSetRow { name: "CobaltMelee", text_key: "ArmorSetBonus.CobaltMelee", head: 372, body: 374, legs: 375, primary: PrimaryPart::Head, flags: &[] },
    // `:450` — Benefits.CobaltRanged (PartType.Head).
    ArmorSetRow {
        name: "CobaltRanged",
        text_key: "ArmorSetBonus.CobaltRanged",
        head: 373,
        body: 374,
        legs: 375,
        primary: PrimaryPart::Head,
        flags: &[SetFlag::AmmoCost80],
    },
    // `:451` — Benefits.MythrilCaster (PartType.Head): `manaCost -= 0.17f`
    // (tr-core `SET_STATS`), no flag half.
    ArmorSetRow { name: "MythrilCaster", text_key: "ArmorSetBonus.MythrilCaster", head: 376, body: 379, legs: 380, primary: PrimaryPart::Head, flags: &[] },
    // `:452` — Benefits.MythrilMelee (PartType.Head): `meleeCrit += 10` (tr-core
    // `SET_STATS`), no flag half.
    ArmorSetRow { name: "MythrilMelee", text_key: "ArmorSetBonus.MythrilMelee", head: 377, body: 379, legs: 380, primary: PrimaryPart::Head, flags: &[] },
    // `:453` — Benefits.MythrilRanged (PartType.Head).
    ArmorSetRow {
        name: "MythrilRanged",
        text_key: "ArmorSetBonus.MythrilRanged",
        head: 378,
        body: 379,
        legs: 380,
        primary: PrimaryPart::Head,
        flags: &[SetFlag::AmmoCost80],
    },
    // `:454` — Benefits.AdamantiteCaster (PartType.Head): `manaCost -= 0.19f`
    // (tr-core `SET_STATS`), no flag half.
    ArmorSetRow { name: "AdamantiteCaster", text_key: "ArmorSetBonus.AdamantiteCaster", head: 400, body: 403, legs: 404, primary: PrimaryPart::Head, flags: &[] },
    // `:455` — Benefits.AdamantiteMelee (PartType.Head): `meleeSpeed += 0.2f;
    // moveSpeed += 0.2f` (tr-core `SET_STATS`), no flag half.
    ArmorSetRow { name: "AdamantiteMelee", text_key: "ArmorSetBonus.AdamantiteMelee", head: 401, body: 403, legs: 404, primary: PrimaryPart::Head, flags: &[] },
    // `:456` — Benefits.AdamantiteRanged (PartType.Head).
    ArmorSetRow {
        name: "AdamantiteRanged",
        text_key: "ArmorSetBonus.AdamantiteRanged",
        head: 402,
        body: 403,
        legs: 404,
        primary: PrimaryPart::Head,
        flags: &[SetFlag::AmmoCost75],
    },
    // W4-d115 — `:463` Benefits.HallowedSummoner (`:227-231`): the
    // `onHitDodge` half (the `maxMinions += 2` stat half is tr-core's
    // HallowedSummoner rows, S1-P-i25 — no double-apply). The registration
    // is `Set(new int[2]{4873,4899}, new int[2]{551,4900}, new int[2]{552,
    // 4901})` — the ancient pieces mix freely, 8 triples. The heads are
    // disjoint from the plain Hallowed set below, so the plain
    // `complete_set` scan stays correct despite the shared body/leg ids
    // (a completion needs the head match too).
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4873, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4873, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4873, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4873, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4899, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4899, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4899, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "HallowedSummoner", text_key: "ArmorSetBonus.HallowedSummoner", head: 4899, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    // W4-d115 — `:464` Benefits.Hallowed (`:233-236`): `onHitDodge` alone.
    // `Set(new int[6]{558,553,559,4898,4897,4896}, new int[2]{551,4900},
    // new int[2]{552,4901})` — 24 triples, head order verbatim.
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 558, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 558, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 558, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 558, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 553, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 553, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 553, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 553, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 559, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 559, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 559, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 559, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4898, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4898, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4898, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4898, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4897, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4897, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4897, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4897, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4896, body: 551, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4896, body: 551, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4896, body: 4900, legs: 552, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    ArmorSetRow { name: "Hallowed", text_key: "ArmorSetBonus.Hallowed", head: 4896, body: 4900, legs: 4901, primary: PrimaryPart::Head, flags: &[SetFlag::OnHitDodge] },
    // W4-e1 — `:470` Benefits.Solar (the shield-charge machine, dust 16490).
    ArmorSetRow {
        name: "Solar",
        text_key: "ArmorSetBonus.Solar",
        head: 2763,
        body: 2764,
        legs: 2765,
        primary: PrimaryPart::None,
        flags: &[SetFlag::Solar],
    },
    // W4-e1 — `:471` Benefits.Vortex (the stealth rings, dust 26059/26069).
    ArmorSetRow {
        name: "Vortex",
        text_key: "ArmorSetBonus.Vortex",
        head: 2757,
        body: 2758,
        legs: 2759,
        primary: PrimaryPart::None,
        flags: &[SetFlag::Vortex],
    },
    // ------------------------------------------------------------------
    // Tooltip-only registrations for the rest of `Initialize` (`:394-483`),
    // so `best_worn_set` and the single-piece scan cover every
    // `SetsContaining` row (`Main.cs:21701-21722`). Their benefit halves
    // are `tr-core`'s `SET_STATS`/`set_bonus_defense` rows or the separate
    // machine seams — no flags are granted here (a08-as02-2).
    // ------------------------------------------------------------------
    // `:394` Benefits.Shroomite: the ranged-crit/ammo halves ride the
    // tr-core piece rows (F4-12).
    ArmorSetRow { name: "Shroomite", text_key: "ArmorSetBonus.Shroomite", head: 1548, body: 1549, legs: 1550, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Shroomite", text_key: "ArmorSetBonus.Shroomite", head: 1546, body: 1549, legs: 1550, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Shroomite", text_key: "ArmorSetBonus.Shroomite", head: 1547, body: 1549, legs: 1550, primary: PrimaryPart::None, flags: &[] },
    // `:396-401` Benefits.Wood: `statDefense++` is the tr-core WOOD row.
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 727, body: 728, legs: 729, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 733, body: 734, legs: 735, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 730, body: 731, legs: 732, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 736, body: 737, legs: 738, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 924, body: 925, legs: 926, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 2509, body: 2510, legs: 2511, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Wood", text_key: "ArmorSetBonus.Wood", head: 2512, body: 2513, legs: 2514, primary: PrimaryPart::None, flags: &[] },
    // `:403-405` Benefits.MetalTier1 (`+2` defense) / `:406-409`
    // MetalTier2 (`+3`): the `set_bonus_defense` rows.
    ArmorSetRow { name: "MetalTier1", text_key: "ArmorSetBonus.MetalTier1", head: 89, body: 80, legs: 76, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier1", text_key: "ArmorSetBonus.MetalTier1", head: 687, body: 688, legs: 689, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier1", text_key: "ArmorSetBonus.MetalTier1", head: 90, body: 81, legs: 77, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier1", text_key: "ArmorSetBonus.MetalTier1", head: 954, body: 81, legs: 77, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier2", text_key: "ArmorSetBonus.MetalTier2", head: 91, body: 82, legs: 78, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier2", text_key: "ArmorSetBonus.MetalTier2", head: 92, body: 83, legs: 79, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier2", text_key: "ArmorSetBonus.MetalTier2", head: 955, body: 83, legs: 79, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier2", text_key: "ArmorSetBonus.MetalTier2", head: 690, body: 691, legs: 692, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MetalTier2", text_key: "ArmorSetBonus.MetalTier2", head: 693, body: 694, legs: 695, primary: PrimaryPart::None, flags: &[] },
    // `:410` Benefits.Platinum — `statDefense += 4` (tr-core PLATINUM).
    ArmorSetRow { name: "Platinum", text_key: "ArmorSetBonus.Platinum", head: 696, body: 697, legs: 698, primary: PrimaryPart::None, flags: &[] },
    // `:411` Benefits.Pumpkin — every class `+= 0.1f` (tr-core SET_STATS).
    ArmorSetRow { name: "Pumpkin", text_key: "ArmorSetBonus.Pumpkin", head: 1731, body: 1732, legs: 1733, primary: PrimaryPart::None, flags: &[] },
    // `:413` Benefits.Ninja — `moveSpeed += 0.2f` (tr-core SET_STATS).
    ArmorSetRow { name: "Ninja", text_key: "ArmorSetBonus.Ninja", head: 256, body: 257, legs: 258, primary: PrimaryPart::None, flags: &[] },
    // `:415` Benefits.Necro — `rangedCrit += 10`, Lang key `Bone`.
    ArmorSetRow { name: "Necro", text_key: "ArmorSetBonus.Bone", head: 151, body: 152, legs: 153, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Necro", text_key: "ArmorSetBonus.Bone", head: 959, body: 152, legs: 153, primary: PrimaryPart::None, flags: &[] },
    // `:416`/`:417` Benefits.BeetleDamage/BeetleDefense: Body-decided, the
    // `ApplySetBonus_Beetle*` machines own the behaviour.
    ArmorSetRow { name: "BeetleDamage", text_key: "ArmorSetBonus.BeetleDamage", head: 2199, body: 2200, legs: 2202, primary: PrimaryPart::Body, flags: &[] },
    ArmorSetRow { name: "BeetleDefense", text_key: "ArmorSetBonus.BeetleDefense", head: 2199, body: 2201, legs: 2202, primary: PrimaryPart::Body, flags: &[] },
    // `:418-424` Benefits.Wizard (PartType.Head; the legs slot is the `0`
    // wildcard, any greaves complete the hat+robe pair).
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1282, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1283, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1284, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1285, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1286, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 1287, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 2279, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "Wizard", text_key: "ArmorSetBonus.Wizard", head: 238, body: 4256, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    // `:425-431` Benefits.MagicHat (PartType.Head; same `0` legs wildcard).
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1282, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1283, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1284, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1285, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1286, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 1287, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 2279, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    ArmorSetRow { name: "MagicHat", text_key: "ArmorSetBonus.MagicHat", head: 2275, body: 4256, legs: 0, primary: PrimaryPart::Head, flags: &[] },
    // `:446` Benefits.Cactus (`cactusThorns`) and `:447` Benefits.Turtle
    // (`endurance/thorns/turtleThorns`) are tr-core SET_STATS rows.
    ArmorSetRow { name: "Cactus", text_key: "ArmorSetBonus.Cactus", head: 894, body: 895, legs: 896, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Turtle", text_key: "ArmorSetBonus.Turtle", head: 1316, body: 1317, legs: 1318, primary: PrimaryPart::None, flags: &[] },
    // `:465` Benefits.CrystalAssassin (Lang key `CrystalNinja`).
    ArmorSetRow { name: "CrystalAssassin", text_key: "ArmorSetBonus.CrystalNinja", head: 4982, body: 4983, legs: 4984, primary: PrimaryPart::None, flags: &[] },
    // `:466-469` the minion sets (Tiki/Spooky/Bee/Spider) — tr-core rows.
    ArmorSetRow { name: "Tiki", text_key: "ArmorSetBonus.Tiki", head: 1159, body: 1160, legs: 1161, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Spooky", text_key: "ArmorSetBonus.Spooky", head: 1832, body: 1833, legs: 1834, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Bee", text_key: "ArmorSetBonus.Bee", head: 2361, body: 2362, legs: 2363, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Spider", text_key: "ArmorSetBonus.Spider", head: 2370, body: 2371, legs: 2372, primary: PrimaryPart::None, flags: &[] },
    // `:472-474` the pillar sets: Nebula/Stardust/Forbidden own their
    // machines (`setNebula`, `ApplySetBonus_Stardust`, `setForbidden`).
    ArmorSetRow { name: "Nebula", text_key: "ArmorSetBonus.Nebula", head: 2760, body: 2761, legs: 2762, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Stardust", text_key: "ArmorSetBonus.Stardust", head: 3381, body: 3382, legs: 3383, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "Forbidden", text_key: "ArmorSetBonus.Forbidden", head: 3776, body: 3777, legs: 3778, primary: PrimaryPart::None, flags: &[] },
    // `:475-482` the DD2 sentry tiers (the `set*T2/T3` + `maxTurrets`
    // machine halves).
    ArmorSetRow { name: "SquireTier2", text_key: "ArmorSetBonus.SquireTier2", head: 3800, body: 3801, legs: 3802, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "ApprenticeTier2", text_key: "ArmorSetBonus.ApprenticeTier2", head: 3797, body: 3798, legs: 3799, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "HuntressTier2", text_key: "ArmorSetBonus.HuntressTier2", head: 3803, body: 3804, legs: 3805, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MonkTier2", text_key: "ArmorSetBonus.MonkTier2", head: 3806, body: 3807, legs: 3808, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "SquireTier3", text_key: "ArmorSetBonus.SquireTier3", head: 3871, body: 3872, legs: 3873, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "ApprenticeTier3", text_key: "ArmorSetBonus.ApprenticeTier3", head: 3874, body: 3875, legs: 3876, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "HuntressTier3", text_key: "ArmorSetBonus.HuntressTier3", head: 3877, body: 3878, legs: 3879, primary: PrimaryPart::None, flags: &[] },
    ArmorSetRow { name: "MonkTier3", text_key: "ArmorSetBonus.MonkTier3", head: 3880, body: 3881, legs: 3882, primary: PrimaryPart::None, flags: &[] },
    // `:483` Benefits.ObsidianOutlaw — tr-core SET_STATS row.
    ArmorSetRow { name: "ObsidianOutlaw", text_key: "ArmorSetBonus.ObsidianOutlaw", head: 3266, body: 3267, legs: 3268, primary: PrimaryPart::None, flags: &[] },
];

/// `ArmorSetBonus.QueryResult` (`ArmorSetBonus.cs:43-50`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryResult {
    pub items_needed: i32,
    pub items_found: i32,
}

impl QueryResult {
    /// `QueryResult.Complete` (`:49`).
    pub fn complete(&self) -> bool {
        self.items_needed == self.items_found
    }
}

/// `ArmorSetBonus.QueryCount` + `TryCounting` (`ArmorSetBonus.cs:180-199`):
/// a `neededItem == 0` piece is a wildcard — it neither counts towards
/// `ItemsNeeded` nor can match (the Wizard/Magic Hat head-only rows).
pub fn query_count(row: &ArmorSetRow, head: i32, body: i32, legs: i32) -> QueryResult {
    let mut result = QueryResult::default();
    let mut try_counting = |tested: i32, needed: i32| {
        // `:189-199`.
        if needed != 0 {
            result.items_needed += 1;
            if tested == needed {
                result.items_found += 1;
            }
        }
    };
    try_counting(head, row.head);
    try_counting(body, row.body);
    try_counting(legs, row.legs);
    result
}

/// `ArmorSetBonuses.GetCompleteSet` (`ArmorSetBonuses.cs:512-531`) over
/// the [`SETS`] table, which mirrors all 64 `Initialize` families
/// (`:392-484`): the first row whose `QueryCount` is complete. The C#
/// walks `SetsContaining[HeadItem]`; every family has a distinct head id
/// except the Beetle pair (2199), and no triple completes two families
/// (Wizard/MagicHat share only body ids), so the plain scan returns the
/// same row — the `BuildLookup` group-by overwrite (`:486-510`) cannot
/// change the pick.
pub fn complete_set(head: i32, body: i32, legs: i32) -> Option<&'static ArmorSetRow> {
    SETS.iter()
        .find(|row| query_count(row, head, body, legs).complete())
}

/// `Player.GetEffectiveArmor`'s id for one of the three armor slots
/// (`ArmorSetBonus.cs:20-24` → `Player.cs:5687-5707`): the live `equipped`
/// id when present, otherwise the favorited shared loadout piece.
fn effective_armor_kind(p: &Player, slot: usize) -> i32 {
    let live = p.equipped[slot] as i32;
    if live != 0 {
        return live;
    }
    p.get_effective_armor(slot).0.kind as i32
}

/// The wave-D hook: `Player.UpdateArmorSets` (`Player.cs:16405-16414` →
/// `ArmorSetBonuses.GetCompleteSet(...)?.Effect(this)`, called at
/// `:25866` after `UpdateEquips` `:25814`). Grants the completed set's
/// flag halves — everything except the ammo-cost flags, which ride
/// [`grant_set_ammo_flags`] in the ammo-mastery seam (its per-tick clear
/// runs after this update). Called from `player.rs` right after
/// `accessory_defense::apply_defense_accessories`, i.e. AFTER the
/// equipment-flag clears (the C#'s `ResetEffects` `:25672` precedes
/// `UpdateArmorSets`).
pub fn apply_armor_set_bonuses(p: &mut Player) {
    // `ArmorSetBonus.QueryContext` (`ArmorSetBonus.cs:20-24`) derives Head/Body/
    // LegItem from `player.GetEffectiveArmor(0/1/2)`, i.e. an AIR live slot is
    // filled by a favorited shared loadout piece (`Player.cs:5687-5707`), not by
    // the raw `armor[]`. `effective_armor_kind` keeps the live id when it is
    // non-air and falls through to the shared-loadout lookup otherwise (both
    // agree when the live slot is filled, so the tests' `equipped` path stays
    // valid).
    let (head, body, legs) = (
        effective_armor_kind(p, 0),
        effective_armor_kind(p, 1),
        effective_armor_kind(p, 2),
    );
    // F4-7 — the completed set's SCALAR rows (`set_stats`) and its
    // `statDefense` bonus (`set_bonus_defense`) belong to `UpdateArmorSets`
    // (`Player.cs:25866` = `ArmorSetBonuses.GetCompleteSet(...).Effect`),
    // i.e. AFTER `UpdateBuffs` (`:25747`) and `UpdateEquips` (`:25814`).
    // They were applied in the `ResetEffects` block before, so the Sunflower
    // (146) `moveSpeed *= 1.1` arm multiplied the armor/set moveSpeed adds
    // (Ninja+Sunflower 1.32 instead of the C# 1.30). Applied here they land
    // on the base `1.0`, like the source.
    p.stat_defense += tr_core::armor_sets::set_bonus_defense(head, body, legs);
    if let Some((_set, set)) = tr_core::armor_sets::set_stats(head, body, legs) {
        p.melee_damage += set.melee_damage;
        p.ranged_damage += set.ranged_damage;
        p.magic_damage += set.magic_damage;
        p.minion_damage += set.minion_damage;
        p.melee_crit += set.melee_crit;
        p.ranged_crit += set.ranged_crit;
        p.magic_crit += set.magic_crit;
        p.move_speed += set.move_speed;
        p.melee_speed_bonus += set.melee_speed;
        p.pick_speed_bonus += set.pick_speed;
        p.mana_max += set.mana_max;
        p.max_minions += set.max_minions;
        p.mana_cost += set.mana_cost;
        // S1-P-i27 — the Tiki set's `whipRangeMultiplier += 0.2f`
        // (`ArmorSetBonuses.cs:15`); the whip sweep reads the field.
        p.whip_range_multiplier += set.whip_range;
        p.endurance += set.endurance;
        // `ArmorSetBonuses.cs:162` — Turtle `player.thorns = 1f;` ASSIGNS:
        // it overwrites the `UpdateBuffs` value (`Player.cs:25747`, e.g.
        // Dryad's Ward's +0.5, `:10383-10386`) rather than adding to it.
        // The other rows carry `thorns == 0.0` and leave the field alone.
        if set.thorns != 0.0 {
            p.thorns = set.thorns;
        }
        p.cactus_thorns |= set.cactus_thorns;
        p.turtle_thorns |= set.turtle_thorns;
        p.whip_use_time_multiplier *= set.whip_use_time_mult;
        if set.dash_type != 0 {
            p.dash_type = set.dash_type;
        }
    }
    let Some(row) = complete_set(head, body, legs) else {
        return;
    };
    for flag in row.flags {
        match flag {
            // `ArmorSetBonuses.cs:314-317` — Benefits.ShadowScale.
            SetFlag::ShadowArmor => p.shadow_armor = true,
            // `:250-253` — Benefits.Crimson.
            SetFlag::CrimsonRegen => p.crimson_regen = true,
            // `:255-259` — Benefits.SpectreHealing's ghostHeal (the
            // magicDamage −0.4 half rides tr-core SET_STATS).
            SetFlag::SpectreHeal => p.ghost_heal = true,
            // `:261-264` — Benefits.SpectreDamage's ghostHurt.
            SetFlag::SpectreHurt => p.ghost_hurt = true,
            // `:266-269` — Benefits.Meteor.
            SetFlag::SpaceGun => p.space_gun = true,
            // `:329-332` — Benefits.Gladiator.
            SetFlag::NoKnockback => p.no_knockback = true,
            // `:286` — Benefits.Molten's fireWalk.
            SetFlag::FireWalk => p.fire_walk = true,
            // `:287-290` — Benefits.Molten's gated buffImmune[24]. The
            // vampire sun-scorch granter landed with W4-f30
            // (`sun_scorch.rs::update_sun_scorch`, `Player.cs:28941`): the
            // burn's `Array.Clear` (`:28884`) strips this immunity on the
            // burning ticks, so the gate holds while the flag stands.
            SetFlag::MoltenFireImmune => {
                if !p.vampire_burning_in_sunlight {
                    if let Some(slot) = p.buffs.buff_immune.get_mut(24) {
                        *slot = true;
                    }
                }
            }
            // `:382-385` — Benefits.AshWood.
            SetFlag::AshWoodBonus => p.ash_wood_bonus = true,
            // `:273` — Benefits.Frost's frostBurn.
            SetFlag::FrostBurn => p.frost_burn = true,
            // The ammo-cost flags belong to the ammo-mastery seam
            // (`world_sim/player.rs::grant_ammo_mastery` clears them
            // after this update) — granted in `grant_set_ammo_flags`.
            SetFlag::AmmoCost80 | SetFlag::AmmoCost75 => {}
            // `ArmorSetBonuses.cs:233-236` — Benefits.Hallowed (and
            // HallowedSummoner's `:230`): the Holy Protection strike-grant
            // flag; `Player.OnHit` (`Player.cs:6928-6931`) consumes it.
            // W4-d115.
            SetFlag::OnHitDodge => p.on_hit_dodge = true,
            // H6-5 — `ArmorSetBonuses.cs:217-220` Benefits.Orichalcum:
            // `onHitPetal = true`. `Player.OnHit` (`:6954-6976`) spawns the
            // 221 FlowerPetal on the next melee/projectile strike.
            SetFlag::OnHitPetal => p.on_hit_petal = true,
            // F4-S1 — `ArmorSetBonuses.cs:212-215` Benefits.Palladium:
            // `onHitRegen = true` (the OnHit buff-58 re-grant).
            SetFlag::OnHitRegen => p.on_hit_regen = true,
            // F4-S1 — `ArmorSetBonuses.cs:222-225` Benefits.Titanium:
            // `onHitTitaniumStorm = true` (the OnHit buff-306 + 908 spawn).
            SetFlag::OnHitTitaniumStorm => p.on_hit_titanium_storm = true,
            // W4-e1 — `:37-40` Benefits.Solar: the shield-charge machine
            // (`ApplySetBonus_Solar` `Player.cs:16467-16540`, dust 16490).
            // The machine queues the gain burst; the drain replays it.
            SetFlag::Solar => p.apply_set_bonus_solar(),
            // W4-e1 — `:42-45` Benefits.Vortex: `setVortex` (the stealth
            // rings, dust 26059/26069).
            SetFlag::Vortex => p.set_vortex = true,
            // F4-16 — `ArmorSetBonuses.cs:129-147`: every Chlorophyte triple
            // grants the Crystal Leaf (buff 60) for 5 ticks and arms
            // `setChlorophyte`; the Always pass clears buff 60 when the flag
            // falls (`Player.cs:16424-16430`).
            SetFlag::Chlorophyte => {
                p.buffs.add_buff(60, 5);
                p.set_chlorophyte = true;
            }
            // `ArmorSetBonuses.cs:149-152` — Benefits.Angler's
            // `anglerSetSpawnReduction = true` (`:151`); `ResetEffects` clears
            // it (`Player.cs:18830`) and the `SpawnFlags.angler_set` feed is
            // `world_sim/npcs.rs`'s GetSpawnRate snapshot.
            SetFlag::Angler => p.angler_set_spawn_reduction = true,
        }
    }
}

/// The ammo-set half of the wave-D hook, called at the tail of
/// `world_sim/player.rs::grant_ammo_mastery` (after its clear, before
/// the shoot path reads the flags): `Benefits.Fossil`
/// (`ArmorSetBonuses.cs:339-342`), `CobaltRanged` (`:176-179`),
/// `MythrilRanged` (`:191-194`) → `ammoCost80`; `AdamantiteRanged`
/// (`:207-210`) → `ammoCost75`. The C# grants these inside
/// `UpdateArmorSets` (`Player.cs:25866`); the port's ammo flags are
/// cleared/re-derived later in the tick, so the grant lives with them.
pub fn grant_set_ammo_flags(p: &mut Player, armor: &[ItemSlot; ARMOR]) {
    // The C# `GrantArmorBenefits` walk reads `GetEffectiveArmor` (`Player.cs:
    // 13002-13013`), so a loadout-shared piece fills an air live slot. `armor`
    // is the tick's live `App.equip.armor` snapshot (same data `armor_items`
    // holds); a non-air entry is returned verbatim, an air one asks the
    // shared-loadout lookup.
    let armor_kind = |slot: usize| -> i32 {
        if armor[slot].count != 0 {
            armor[slot].kind as i32
        } else {
            p.get_effective_armor(slot).0.kind as i32
        }
    };
    let (head, body, legs) = (armor_kind(0), armor_kind(1), armor_kind(2));
    let Some(row) = complete_set(head, body, legs) else {
        return;
    };
    for flag in row.flags {
        match flag {
            SetFlag::AmmoCost80 => p.ammo_cost80 = true,
            SetFlag::AmmoCost75 => p.ammo_cost75 = true,
            _ => {}
        }
    }
}

/// `Player.ItemCheck_PayMana_ShouldSkipManaUse` (`Player.cs:53350-53369`):
/// the Medusa Head (3269) returns `true` unconditionally (`:53352-53355`);
/// the Meteor set makes the Space Gun (127), the Gray/Orange Zapinators
/// (4347/4348) and the Laser Rifle (514) cost no mana (`:53356-53359`); the
/// alt-fire arms (`:53360-53367`) skip when `altFunctionUse == 2` and the
/// item's `shoot` is in `ProjectileID.Sets.TurretFeature` (empty in 1.4.6.2,
/// `ProjectileID.cs:397`) or `ProjectileID.Sets.MinionTargetingFeature`
/// ([`crate::projectile::MINION_TARGETING_FEATURE`]). The mana-REGEN delay
/// skip is narrower: [`space_gun_skips_mana_regen_delay`]
/// (`ItemCheck_ApplyManaRegenDelay`, `:51290-51296` is spaceGun-only — 3269
/// still pays the delay).
pub fn space_gun_skips_mana(
    space_gun: bool,
    item_kind: u16,
    shoot: u16,
    alt_fire: bool,
) -> bool {
    // `:53352-53355` — the 3269 arm precedes the spaceGun test.
    if item_kind == 3269 {
        return true;
    }
    if space_gun_skips_mana_regen_delay(space_gun, item_kind) {
        return true;
    }
    // `:53360-53367` — `(sItem.shoot > 0 && Set[sItem.shoot]) & altFire`;
    // TurretFeature is empty in 1.4.6.2, so only the MinionTargetingFeature
    // arm is live.
    alt_fire
        && shoot > 0
        && (crate::projectile::TURRET_FEATURE.contains(&shoot)
            || crate::projectile::MINION_TARGETING_FEATURE.contains(&shoot))
}

/// `Player.ItemCheck_ApplyManaRegenDelay` (`Player.cs:51290-51296`):
/// `if (!spaceGun || (type != 127 && type != 4347 && type != 4348 && type !=
/// 514)) ApplyManaRegenerationDelay();` — only the four Meteor-set weapons
/// skip the regen delay; the Medusa Head (3269) has no arm here.
pub fn space_gun_skips_mana_regen_delay(space_gun: bool, item_kind: u16) -> bool {
    space_gun && matches!(item_kind, 127 | 4347 | 4348 | 514)
}

// ---------------------------------------------------------------------------
// The set-bonus tooltip text
// ---------------------------------------------------------------------------

/// The `UI.ItemSetBonusDecidedBy*` row for a primary part
/// (`ArmorSetBonus.cs:161-167`).
fn decided_by_key(part: PrimaryPart) -> &'static str {
    match part {
        PrimaryPart::Head => "UI.ItemSetBonusDecidedByHead",
        PrimaryPart::Body => "UI.ItemSetBonusDecidedByBody",
        PrimaryPart::Legs => "UI.ItemSetBonusDecidedByLegs",
        PrimaryPart::None => "",
    }
}

/// `ArmorSetBonus.GetPart` (`ArmorSetBonus.cs:169-178`).
fn row_part(row: &ArmorSetRow, part: PrimaryPart) -> i32 {
    match part {
        PrimaryPart::Head => row.head,
        PrimaryPart::Body => row.body,
        PrimaryPart::Legs => row.legs,
        PrimaryPart::None => 0,
    }
}

/// `ArmorSetBonus.GetTooltipForSinglePiece` (`ArmorSetBonus.cs:201-212`):
/// the unworn piece's grey "Set Bonus: …" row. When the set has a
/// primary part and this piece is not it, the description collapses to
/// the "Changes with … piece" row (`:204-207`).
pub fn tooltip_for_single_piece(row: &ArmorSetRow, item_type: i32) -> String {
    let description = if row.primary != PrimaryPart::None && row_part(row, row.primary) != item_type
    {
        crate::lang::text(decided_by_key(row.primary))
    } else {
        crate::lang::text(row.text_key)
    };
    // `ItemSetBonusGeneral.FormatWith({ Description })` (`:208-211`,
    // the template `UI.ItemSetBonusGeneral`, `:159`).
    crate::lang::text_format_with(
        "UI.ItemSetBonusGeneral",
        &[("Description", Substitution::Text(description))],
    )
}

/// `ArmorSetBonus.GetTooltipForWornArmor` (`ArmorSetBonus.cs:214-227`):
/// the worn piece's "Set Bonus (found/needed)" row; the primary-part
/// mismatch compares the CONTEXT's piece against the row's (`:217`).
pub fn tooltip_for_worn_armor(
    row: &ArmorSetRow,
    head: i32,
    body: i32,
    legs: i32,
    result: QueryResult,
) -> String {
    let context_part = match row.primary {
        PrimaryPart::Head => head,
        PrimaryPart::Body => body,
        PrimaryPart::Legs => legs,
        PrimaryPart::None => 0,
    };
    let description =
        if row.primary != PrimaryPart::None && context_part != row_part(row, row.primary) {
            crate::lang::text(decided_by_key(row.primary))
        } else {
            crate::lang::text(row.text_key)
        };
    // `ItemSetBonusEquipped.FormatWith({ Description, Numerator,
    // Denominator })` (`:221-226`, the template `:157`).
    crate::lang::text_format_with(
        "UI.ItemSetBonusEquipped",
        &[
            ("Description", Substitution::Text(description)),
            ("Numerator", Substitution::Int(result.items_found as i64)),
            ("Denominator", Substitution::Int(result.items_needed as i64)),
        ],
    )
}

/// The worn-arm tooltip's set pick (`Main.cs:21685-21729`): among the
/// rows containing the hovered piece, keep the first, then prefer the
/// row with MORE pieces needed, breaking ties by MORE pieces found
/// (`:21710-21722`). Returns the picked row and its count.
///
/// The scan iterates [`SETS`], which now registers all 64
/// `ArmorSetBonuses.Initialize` families (`ArmorSetBonuses.cs:392-484`) —
/// the same universe `SetsContaining[item.type]` covers (`:486-510`).
/// The only shared piece ids are the Wizard/MagicHat bodies and the
/// Beetle head pair; those never tie (the head differs / the body
/// differs), so the pick is order-independent.
pub fn best_worn_set(
    item_type: i32,
    head: i32,
    body: i32,
    legs: i32,
) -> Option<(&'static ArmorSetRow, QueryResult)> {
    // `ArmorSetBonuses.cs:509` — `BuildLookup` resets `SetsContaining[0]` to
    // the empty array after the group-by passes, so the `legs == 0` wildcard
    // rows (Wizard/MagicHat) never select for item type 0.
    if item_type == 0 {
        return None;
    }
    let mut best: Option<&'static ArmorSetRow> = None;
    let mut result = QueryResult::default();
    for row in SETS
        .iter()
        .filter(|r| r.head == item_type || r.body == item_type || r.legs == item_type)
    {
        if best.is_none() {
            best = Some(row);
        }
        let query = query_count(row, head, body, legs);
        let better = result.items_needed < query.items_needed
            || (result.items_needed == query.items_needed
                && result.items_found < query.items_found);
        if better {
            result = query;
            best = Some(row);
        }
    }
    best.map(|row| (row, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::PlayerInput;
    use tr_core::world::World;

    fn rig() -> (World, Player) {
        let w = World::new("t".into(), 64, 800);
        let p = Player::spawn(&w);
        (w, p)
    }

    fn wear(w: &World, p: &mut Player, head: u16, body: u16, legs: u16) {
        p.equipped[0] = head;
        p.equipped[1] = body;
        p.equipped[2] = legs;
        p.update(w, PlayerInput::default());
    }

    /// `ArmorSetBonuses.cs:432` + `ArmorSetBonus.cs:98-126` — the Shadow
    /// Scale registration expands to all 8 ancient/pure combinations.
    #[test]
    fn the_shadow_scale_table_expands_the_eight_piece_combinations() {
        let rows: Vec<_> = SETS.iter().filter(|r| r.name == "ShadowScale").collect();
        assert_eq!(rows.len(), 8);
        for (h, b, l) in [
            (102, 101, 100),
            (102, 101, 958),
            (102, 957, 100),
            (102, 957, 958),
            (956, 101, 100),
            (956, 101, 958),
            (956, 957, 100),
            (956, 957, 958),
        ] {
            let row = complete_set(h, b, l).expect("the combination completes");
            assert_eq!(row.name, "ShadowScale");
        }
        // A repeated piece is not a set.
        assert!(complete_set(102, 101, 101).is_none());
        assert!(complete_set(0, 0, 0).is_none());
    }

    /// `ArmorSetBonuses.cs:445` — the Angler registration
    /// (`Set(new int[2]{2367,5591}, new int[2]{2368,5592}, new int[2]{2369,5593})`)
    /// expands to all eight pure/ancient combinations. The
    /// `anglerSetSpawnReduction` write is wired (`SetFlag::Angler` arm above,
    /// cleared by `ResetEffects`, fed to `SpawnFlags.angler_set` in
    /// `world_sim/npcs.rs`).
    #[test]
    fn the_angler_table_expands_the_eight_piece_combinations() {
        let rows: Vec<_> = SETS.iter().filter(|r| r.name == "Angler").collect();
        assert_eq!(rows.len(), 8);
        for (h, b, l) in [
            (2367, 2368, 2369),
            (2367, 2368, 5593),
            (2367, 5592, 2369),
            (2367, 5592, 5593),
            (5591, 2368, 2369),
            (5591, 2368, 5593),
            (5591, 5592, 2369),
            (5591, 5592, 5593),
        ] {
            let row = complete_set(h, b, l).expect("the combination completes");
            assert_eq!(row.name, "Angler");
            assert!(row.flags.contains(&SetFlag::Angler));
        }
        // `Benefits.Angler` (`ArmorSetBonuses.cs:149-152`): the completed set
        // writes `anglerSetSpawnReduction`; `ResetEffects` (`Player.cs:18830`)
        // clears it when a piece comes off.
        let (w, mut p) = rig();
        wear(&w, &mut p, 2367, 2368, 2369);
        assert!(p.angler_set_spawn_reduction);
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.angler_set_spawn_reduction);
    }

    /// `:438`/`:440`/`:441` — the Jungle/Snow/Mining Cartesian products.
    #[test]
    fn the_mixed_set_tables_match_the_builder_cartesian_products() {
        assert_eq!(SETS.iter().filter(|r| r.name == "Jungle").count(), 8);
        assert_eq!(SETS.iter().filter(|r| r.name == "Snow").count(), 8);
        assert_eq!(SETS.iter().filter(|r| r.name == "Mining").count(), 12);
        // The mixed completions resolve (the stat halves ride tr-core).
        assert_eq!(complete_set(228, 961, 962).unwrap().name, "Jungle");
        assert_eq!(complete_set(978, 979, 805).unwrap().name, "Snow");
        assert_eq!(complete_set(5588, 410, 5590).unwrap().name, "Mining");
        // Their flag lists are empty — no double-apply with tr-core.
        assert!(complete_set(228, 961, 962).unwrap().flags.is_empty());
        assert!(complete_set(978, 979, 805).unwrap().flags.is_empty());
        assert!(complete_set(5588, 410, 5590).unwrap().flags.is_empty());
    }

    /// `:412` + `:329-332` — the Gladiator set's knockback immunity;
    /// the Hurt gate reads the flag (`Player.cs:38898-38903`).
    #[test]
    fn the_gladiator_set_grants_knockback_immunity() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 3187, 3188, 3189);
        assert!(p.no_knockback);
        // Taking the helm off clears it (ResetEffects, `:18457`).
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.no_knockback);
    }

    /// `:436` + `:266-269` — the Meteor set's spaceGun flag.
    #[test]
    fn the_meteor_set_grants_the_space_gun_flag() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 123, 124, 125);
        assert!(p.space_gun);
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.space_gun, "ResetEffects clears spaceGun (`:18465`)");
    }

    /// `Player.cs:53350-53369` — the 3269 arm plus the four exempt weapons
    /// plus the alt-fire TurretFeature/MinionTargetingFeature arms;
    /// `Player.cs:51290-51296` — the regen-delay skip is spaceGun-only (the
    /// Medusa Head skips the PAY, never the delay).
    #[test]
    fn the_space_gun_skip_covers_the_four_laser_weapons() {
        // The Medusa Head skips the mana PAY unconditionally (`:53352-53355`).
        assert!(space_gun_skips_mana(false, 3269, 0, false));
        assert!(space_gun_skips_mana(true, 3269, 0, false));
        // 3269 never skips the regen delay (`:51290-51296`).
        assert!(!space_gun_skips_mana_regen_delay(false, 3269));
        assert!(!space_gun_skips_mana_regen_delay(true, 3269));
        for kind in [127u16, 4347, 4348, 514] {
            assert!(space_gun_skips_mana(true, kind, 0, false), "kind {kind}");
            assert!(!space_gun_skips_mana(false, kind, 0, false));
            assert!(space_gun_skips_mana_regen_delay(true, kind), "kind {kind}");
            assert!(!space_gun_skips_mana_regen_delay(false, kind));
        }
        assert!(!space_gun_skips_mana(true, 123, 0, false));
        assert!(!space_gun_skips_mana(true, 0, 0, false));
        assert!(!space_gun_skips_mana_regen_delay(true, 123));
        assert!(!space_gun_skips_mana_regen_delay(true, 0));
        // `:53360-53367` — alt-fire: TurretFeature is empty (`:397`), so only
        // a `MinionTargetingFeature` shoot (373 is in the set) skips, and
        // only with altFire (`altFunctionUse == 2`).
        assert!(crate::projectile::MINION_TARGETING_FEATURE.contains(&373));
        assert!(space_gun_skips_mana(false, 0, 373, true));
        assert!(!space_gun_skips_mana(false, 0, 373, false));
        assert!(!space_gun_skips_mana(true, 123, 999, true));
        assert!(!space_gun_skips_mana(false, 0, 0, true));
    }

    /// `:439` + `:283-291` — Molten: fireWalk + the gated fire immunity;
    /// the +10% melee damage stays tr-core's (no double-apply).
    #[test]
    fn the_molten_set_grants_fire_walk_and_the_gated_fire_immunity() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 231, 232, 233);
        assert!(p.fire_walk);
        assert!(p.buffs.buff_immune[24]);
        // The piece 232's +7% (ARMOR_STATS) + the set's +10% — once each.
        assert!((p.melee_damage - 1.17).abs() < 1e-4);
        // The gate (`ArmorSetBonuses.cs:287-290`): while the vampire
        // sun-scorch flag stands, the immunity is withheld.
        p.buffs.buff_immune[24] = false;
        p.vampire_burning_in_sunlight = true;
        apply_armor_set_bonuses(&mut p);
        assert!(!p.buffs.buff_immune[24]);
        assert!(p.fire_walk, "fireWalk is not gated");
        p.vampire_burning_in_sunlight = false;
        apply_armor_set_bonuses(&mut p);
        assert!(p.buffs.buff_immune[24]);
    }

    /// `ArmorSetBonuses.cs:162` — Turtle `player.thorns = 1f;` ASSIGNS:
    /// it overwrites the `UpdateBuffs` value (`Player.cs:25747`, e.g.
    /// Dryad's Ward's +0.5 at `:10383-10386`) instead of adding to it, so
    /// the tally stays 1.0 (not 1.5) and the ward alone keeps 0.5.
    #[test]
    fn the_turtle_set_assigns_thorns_over_the_wards_half() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 1316, 1317, 1318);
        assert_eq!(p.thorns, 1.0);
        // Dryad's Ward (buff 165): `thorns += 0.5f` while under 1.
        p.buffs.add_buff(165, 600);
        p.update(&w, PlayerInput::default());
        assert_eq!(p.thorns, 1.0, "Turtle assigns 1f, overwriting the ward's 0.5");
        // Without the Turtle set the ward's +0.5 is the live value.
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert_eq!(p.thorns, 0.5, "the ward alone grants 0.5");
    }

    /// W4-d6 residual — `:434` + `:255-259`: the Spectre Hood set grants
    /// `ghostHeal` and the −40% magic damage (tr-core SET_STATS). The Mask
    /// set (`:435` + `:261-264`) grants `ghostHurt` instead — the two heads
    /// never co-grant.
    #[test]
    fn w4_d6_the_spectre_sets_grant_their_ghost_flags_and_the_hood_damage_cut() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 1503, 1504, 1505);
        assert!(p.ghost_heal, "the hood set's ghostHeal (:257)");
        assert!(!p.ghost_hurt, "the hood never grants ghostHurt");
        // The pieces: robe +7% (:13773-13777), pants +8% (:13778-13782);
        // the set: −40% (:258). 1 + 0.07 + 0.08 − 0.4 = 0.75.
        assert!(
            (p.magic_damage - 0.75).abs() < 1e-4,
            "the −40% set cut lands once ({})",
            p.magic_damage
        );
        // The mask set: ghostHurt, no heal, no cut (the mask piece's own
        // +10% magic damage stands, ARMOR_STATS 2189).
        let (w2, mut p2) = rig();
        wear(&w2, &mut p2, 2189, 1504, 1505);
        assert!(p2.ghost_hurt, "the mask set's ghostHurt (:263)");
        assert!(!p2.ghost_heal);
        assert!((p2.magic_damage - 1.25).abs() < 1e-4, "1 + 0.1 + 0.07 + 0.08");
        // ResetEffects clears both (`Player.cs:18824-18825`); the seam
        // re-grants per tick — a bare apply after a manual clear re-arms.
        p.ghost_heal = false;
        apply_armor_set_bonuses(&mut p);
        assert!(p.ghost_heal);
    }

    /// `:433` + `:250-253` — Crimson: the flag and the regen-time add
    /// (`Player.cs:19218-19221` → `RegenInputs.extra_time`).
    #[test]
    fn the_crimson_set_grants_the_regen_flag_and_time_add() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 792, 793, 794);
        assert!(p.crimson_regen);
        // One survival tick: the base +1 (`:19213`) plus the crimson +1.
        p.regen.life_regen_time = 0.0;
        p.update_survival(&w, &mut tr_core::UnifiedRandom::default());
        assert!((p.regen.life_regen_time - 2.0).abs() < 1e-4);
        // Without the set the same tick adds only the base 1.
        p.crimson_regen = false;
        p.regen.life_regen_time = 0.0;
        p.update_survival(&w, &mut tr_core::UnifiedRandom::default());
        assert!((p.regen.life_regen_time - 1.0).abs() < 1e-4);
    }

    /// `Player.cs:19346-19349` — the crimson ramp ×1.5 rides
    /// `RegenInputs.extra_ramp_scale` in the engine's own slot (after
    /// the movement multiply, before the campfire).
    #[test]
    fn the_crimson_ramp_scale_multiplies_the_natural_regen() {
        let mut state = crate::regen::RegenState::default();
        state.life_regen_time = 300.0; // one ramp step armed
        let mut life = 50;
        let base = crate::regen::RegenInputs {
            max_life: 100,
            standing_still: true,
            ..crate::regen::RegenInputs::default()
        };
        crate::regen::update_life_regen(&mut state, &base, &mut life);
        let plain = state.life_regen;
        state.life_regen_time = 300.0;
        let crimson = crate::regen::RegenInputs {
            extra_ramp_scale: 1.5,
            ..base
        };
        crate::regen::update_life_regen(&mut state, &crimson, &mut life);
        // 1 step × 1.25 (still) × 0.3625 (100 max life) rounds to 0;
        // × 1.5 lifts it to 1 (`:19368`'s banker's round).
        assert_eq!(plain, 0);
        assert_eq!(state.life_regen, 1);
    }

    /// `:437` + `:271-276` — Frost: the flag; the damage halves stay
    /// tr-core's (piece 684's +16% + the set's +10%, once each).
    #[test]
    fn the_frost_set_grants_the_frost_burn_flag_and_keeps_the_stat_row() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 684, 685, 686);
        assert!(p.frost_burn);
        assert!((p.melee_damage - 1.26).abs() < 1e-4);
        assert!((p.ranged_damage - 1.26).abs() < 1e-4);
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.frost_burn, "ResetEffects clears frostBurn (`:18787`)");
    }

    /// W4-d115 — `:464` + `:233-236`: the Hallowed set's `onHitDodge` flag
    /// (all 24 head/body/leg mixes), the `OnHit` buff-59 grant gated on
    /// `shadowDodgeTimer == 0` (`Player.cs:6928-6931`), and the
    /// `ResetEffects` clear (`:18544`).
    #[test]
    fn w4_d115_the_hallowed_set_arms_on_hit_dodge_and_grants_holy_protection() {
        assert_eq!(SETS.iter().filter(|r| r.name == "Hallowed").count(), 24);
        assert_eq!(SETS.iter().filter(|r| r.name == "HallowedSummoner").count(), 8);
        let (w, mut p) = rig();
        // Every head × ancient-mix completion arms the flag.
        for head in [558u16, 553, 559, 4898, 4897, 4896] {
            for (body, legs) in [(551u16, 552u16), (551, 4901), (4900, 552), (4900, 4901)] {
                wear(&w, &mut p, head, body, legs);
                assert!(p.on_hit_dodge, "({head}, {body}, {legs}) arms onHitDodge");
            }
        }
        // The summoner head's set arms the same flag (the +2 minions stay
        // tr-core's — no double-apply here).
        wear(&w, &mut p, 4873, 551, 552);
        assert!(p.on_hit_dodge);
        // The grant: timer 0 → buff 59 for 1800; the buff scan arms
        // shadow_dodge on the next tick.
        wear(&w, &mut p, 558, 551, 552);
        assert!(p.buffs.find_buff_index(59).is_none(), "no grant before a strike");
        p.on_hit_dodge_grant();
        let i = p.buffs.find_buff_index(59).expect("the strike grants Holy Protection");
        assert_eq!(p.buffs.buff_time[i], 1800, "AddBuff(59, 1800) (:6930)");
        p.update(&w, PlayerInput::default());
        assert!(p.shadow_dodge, "buff 59 arms shadowDodge (:10151)");
        // The cooldown gate: a live shadowDodgeTimer refuses the grant.
        p.buffs.clear_buff(59);
        p.shadow_dodge_timer = 100;
        p.on_hit_dodge_grant();
        assert!(p.buffs.find_buff_index(59).is_none(), "the timer gates (:6928)");
        p.shadow_dodge_timer = 0;
        // Taking the set off clears the flag (ResetEffects :18544) AND the
        // orphan buff (the :25886-25889 clear).
        p.on_hit_dodge_grant();
        assert!(p.buffs.find_buff_index(59).is_some());
        p.equipped[0] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.on_hit_dodge, "ResetEffects clears onHitDodge (:18544)");
        assert!(
            p.buffs.find_buff_index(59).is_none(),
            "shadowDodge && !onHitDodge clears buff 59 (:25886-25889)"
        );
    }

    /// W4-d115 — the grant is RNG-free and the dodge cycle holds: strike →
    /// buff 59 → deterministic shadow dodge → buff stripped + timer 1800 →
    /// no re-grant until the timer decays.
    #[test]
    fn w4_d115_the_holy_protection_dodge_cycle_holds_the_cooldown() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 558, 551, 552);
        p.on_hit_dodge_grant();
        p.update(&w, PlayerInput::default());
        assert!(p.shadow_dodge);
        let hp = p.hp;
        // The shadow dodge draws nothing (the S1-C-1 contract).
        let mut rng = tr_core::UnifiedRandom::new(42);
        let mirror = rng.clone();
        assert!(!p.hurt(20, p.x + 100.0, &mut rng, true), "the shadow dodge");
        assert_eq!(p.hp, hp);
        assert_eq!(rng, mirror, "the shadow dodge consumes no draw");
        assert!(p.buffs.find_buff_index(59).is_none(), "ShadowDodge strips 59");
        assert_eq!(p.shadow_dodge_timer, 1800);
        // A fresh strike during the cooldown grants nothing.
        p.on_hit_dodge_grant();
        assert!(p.buffs.find_buff_index(59).is_none());
        // The timer decays one per tick at the update head (:25642-25645).
        p.update(&w, PlayerInput::default());
        assert_eq!(p.shadow_dodge_timer, 1799);
    }

    /// `:402` + `:382-385` — Ash Wood: the flag and the lava halves
    /// (`Player.cs:27881-27896`: 80/2 = 40 damage, 420−210 = 210 burn).
    /// The set's own 7 defense (2+3+2) floors the reduction at 3
    /// (`reduce_damage`: floor(40 − 7×0.5) = 36), so hp lands at 64.
    #[test]
    fn the_ash_wood_set_halves_the_lava_hit() {
        let (w, mut p) = rig();
        wear(&w, &mut p, 5279, 5280, 5281);
        assert!(p.ash_wood_bonus);
        // The lava hit itself (the `update_survival` sub-step, the
        // existing lava test's pattern): budget empty, cooldown clear.
        p.lava_time = 0;
        p.hp = 100;
        p.hurt_cd = 0.0;
        p.in_lava = true;
        p.update_survival(&w, &mut tr_core::UnifiedRandom::default());
        assert_eq!(p.hp, 64, "the halved 40-damage lava hit, floor(40−3.5)=36");
        let idx = p.buffs.find_buff_index(24).expect("On Fire");
        assert_eq!(p.buffs.buff_time[idx], 210, "the 420-210 burn");
        // Without the set the same hit is the full 80 (floor(80−3.5)=76).
        // The first hit armed the LAVA lane's own counter — clear it
        // (M4-HAZARD-1: `hurt_inner` gates the lava hit on
        // `hurt_cooldowns[IMMUNITY_LAVA]`, `:27873`/`:38560`; the General
        // window is irrelevant to the lane now).
        p.ash_wood_bonus = false;
        p.hp = 100;
        p.immune = false;
        p.hurt_cd = 0.0;
        p.hurt_cooldowns = [0; crate::id_tables::IMMUNITY_COOLDOWN_COUNT as usize];
        p.buffs.clear_buff(24);
        p.in_lava = true;
        p.update_survival(&w, &mut tr_core::UnifiedRandom::default());
        assert_eq!(p.hp, 24, "the unhalved 80-damage lava hit");
    }

    /// `:414`/`:450`/`:453`/`:456` — the ammo sets grant their cost
    /// flags in the ammo-mastery seam, NOT in the main flag pass.
    #[test]
    fn the_ammo_sets_grant_their_cost_flags_in_the_ammo_seam() {
        let (_, mut p) = rig();
        let mut armor = [crate::item::EMPTY_SLOT; ARMOR];
        let misc = [crate::item::EMPTY_SLOT; crate::inv::MISC];
        for (head, body, legs, cost80, cost75) in [
            (3374u16, 3375u16, 3376u16, true, false), // Fossil
            (373, 374, 375, true, false),             // CobaltRanged
            (378, 379, 380, true, false),             // MythrilRanged
            (402, 403, 404, false, true),             // AdamantiteRanged
        ] {
            // A real equipped piece is a NON-AIR `Item`: `Item.IsAir`
            // (`Item.cs:379-389`) is `type <= 0 || stack <= 0`, so a kind
            // with a zero stack is air and `GetEffectiveArmor`
            // (`Player.cs:5689-5704`) would take the loadout fallback
            // instead of the live row.
            armor[0].kind = head;
            armor[0].count = 1;
            armor[1].kind = body;
            armor[1].count = 1;
            armor[2].kind = legs;
            armor[2].count = 1;
            p.ammo_cost80 = false;
            p.ammo_cost75 = false;
            crate::world_sim::player::grant_ammo_mastery(&mut p, &armor, &misc);
            assert_eq!(p.ammo_cost80, cost80, "head {head}");
            assert_eq!(p.ammo_cost75, cost75, "head {head}");
            // The main seam must NOT grant them (the ammo pass clears
            // after the update — a grant there would be wiped).
            p.ammo_cost80 = false;
            p.ammo_cost75 = false;
            p.equipped[0] = head;
            p.equipped[1] = body;
            p.equipped[2] = legs;
            apply_armor_set_bonuses(&mut p);
            assert!(!p.ammo_cost80 && !p.ammo_cost75);
        }
    }

    /// `Player.cs:26695-26701` — the Shadow Scale movement boost:
    /// acceleration ×1.75, max/acc run speed ×1.15, slowdown ×1.75.
    #[test]
    fn the_shadow_set_boosts_the_run_stats() {
        let (w, mut p) = rig();
        p.update(&w, PlayerInput::default());
        let base = (
            p.max_run_speed_value(),
            p.acc_run_speed_value(),
            p.run_acceleration_value(),
            p.run_slowdown_value(),
        );
        wear(&w, &mut p, 956, 957, 958);
        assert!(p.shadow_armor);
        let boosted = (
            p.max_run_speed_value(),
            p.acc_run_speed_value(),
            p.run_acceleration_value(),
            p.run_slowdown_value(),
        );
        assert!((boosted.0 - base.0 * 1.15).abs() < 1e-4);
        assert!((boosted.1 - base.1 * 1.15).abs() < 1e-4);
        assert!((boosted.2 - base.2 * 1.75).abs() < 1e-4);
        assert!((boosted.3 - base.3 * 1.75).abs() < 1e-4);
        // The `!tongued` half of the `:26678` gate: the flag (E-7c's arm,
        // granted by the world-sim buff pass, not `Player::update`) pins
        // the boost out. Set it directly — the seam only reads it.
        p.tongued = true;
        p.update(&w, PlayerInput::default());
        assert!((p.max_run_speed_value() - base.0).abs() < 1e-4);
        assert!((p.run_acceleration_value() - base.2).abs() < 1e-4);
        p.tongued = false;
    }

    /// `ArmorSetBonus.cs:180-199` — the wildcard count: a 0-needed piece
    /// neither counts nor matches (the head-only Wizard rows' shape).
    #[test]
    fn the_query_count_wildcard_skips_zero_pieces() {
        let row = ArmorSetRow {
            name: "Wizard",
            text_key: "ArmorSetBonus.Wizard",
            head: 238,
            body: 1282,
            legs: 0,
            primary: PrimaryPart::Head,
            flags: &[],
        };
        let q = query_count(&row, 238, 1282, 999);
        assert_eq!(q.items_needed, 2);
        assert_eq!(q.items_found, 2);
        assert!(q.complete(), "the legs wildcard cannot fail the set");
        let q = query_count(&row, 238, 0, 0);
        assert_eq!((q.items_needed, q.items_found), (2, 1));
        assert!(!q.complete());
    }

    /// `Main.cs:21685-21729` — the worn tooltip picks the row with the
    /// most pieces needed, then the most found.
    #[test]
    fn the_worn_set_pick_prefers_the_deeper_count() {
        // Hovering the Cobalt breastplate while wearing the caster head:
        // CobaltCaster (371,374,375) completes 3/3 and beats CobaltRanged's
        // 2/3 on the equal-needed (3) more-found tiebreak — the C# scans
        // every `SetsContaining[374]` row, not just the ranged one.
        let (row, result) = best_worn_set(374, 371, 374, 375).expect("a row");
        assert_eq!(row.name, "CobaltCaster");
        assert_eq!((result.items_found, result.items_needed), (3, 3));
        // The ranged triple picks CobaltRanged and counts 3/3.
        let (row, result) = best_worn_set(374, 373, 374, 375).unwrap();
        assert_eq!(row.name, "CobaltRanged");
        assert_eq!((result.items_found, result.items_needed), (3, 3));
        assert!(result.complete());
        // An unrelated piece has no row (727 is the Wood head; 5000 is in
        // no registered family).
        assert!(best_worn_set(5000, 0, 0, 0).is_none());
    }

    /// `ArmorSetBonuses.cs:486-510` — `BuildLookup` resets
    /// `SetsContaining[0]` to the empty array after the group-by passes
    /// (`:509`), so item type 0 never selects a `legs == 0` wildcard row.
    #[test]
    fn the_worn_set_pick_refuses_the_air_item_type_zero() {
        assert!(best_worn_set(0, 0, 0, 0).is_none());
        // Even a completed Wizard hat+robe pair does not match item type 0.
        assert!(best_worn_set(0, 238, 1282, 0).is_none());
        // The Wizard body id still resolves the row when hovered itself.
        assert_eq!(best_worn_set(1282, 238, 1282, 0).unwrap().0.name, "Wizard");
    }

    /// `ArmorSetBonuses.cs:392-484` — the tooltip scan covers every
    /// `Initialize` family (the `SetsContaining` universe): all 170
    /// registration rows / 64 families resolve through `complete_set`
    /// (a08-as02-2).
    #[test]
    fn the_tooltip_table_covers_every_initialize_family() {
        for row in SETS {
            let found = complete_set(row.head, row.body, row.legs).unwrap_or_else(|| {
                panic!("{} ({},{},{}) resolves", row.name, row.head, row.body, row.legs)
            });
            assert_eq!(found.name, row.name, "row ({},{},{})", row.head, row.body, row.legs);
        }
        // The `Initialize` families (`ArmorSetBonuses.cs:392-484`).
        let mut families: Vec<&str> = SETS.iter().map(|r| r.name).collect();
        families.sort_unstable();
        families.dedup();
        assert_eq!(families.len(), 64, "the 64 Initialize families");
        // The worn scan reads the same table: the Turtle greave while worn.
        let (row, result) = best_worn_set(1318, 1316, 1317, 1318).expect("a row");
        assert_eq!(row.name, "Turtle");
        assert_eq!((result.items_found, result.items_needed), (3, 3));
        // The Wizard legs wildcard completes the hat+robe pair (2/2).
        let (row, result) = best_worn_set(1282, 238, 1282, 0).expect("a row");
        assert_eq!(row.name, "Wizard");
        assert_eq!((result.items_found, result.items_needed), (2, 2));
    }

    /// `ArmorSetBonus.cs:201-227` + the `UI.ItemSetBonus*` templates
    /// (`en-US.json:368-372`) — the tooltip text, English culture.
    #[test]
    fn the_set_bonus_tooltips_format_the_lang_rows() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let shadow = complete_set(102, 101, 100).unwrap();
        // The unworn piece: the general template.
        assert_eq!(
            tooltip_for_single_piece(shadow, 102),
            "Set Bonus: Increased movement speed and acceleration"
        );
        // Worn, partial: the equipped template with the count.
        let q = query_count(shadow, 102, 101, 0);
        assert_eq!(
            tooltip_for_worn_armor(shadow, 102, 101, 0, q),
            "Set Bonus (2/3)\nIncreased movement speed and acceleration"
        );
        // Worn, complete.
        let q = query_count(shadow, 102, 101, 100);
        assert_eq!(
            tooltip_for_worn_armor(shadow, 102, 101, 100, q),
            "Set Bonus (3/3)\nIncreased movement speed and acceleration"
        );
        // A head-variant set's non-head piece collapses to the
        // "Changes with head piece" row (`:204-207`).
        let cobalt = complete_set(373, 374, 375).unwrap();
        assert_eq!(
            tooltip_for_single_piece(cobalt, 374),
            "Set Bonus: Changes with head piece"
        );
        assert_eq!(
            tooltip_for_single_piece(cobalt, 373),
            "Set Bonus: 20% chance to save ammo"
        );
        // Worn with the wrong head: the context mismatch (`:217`).
        let q = query_count(cobalt, 371, 374, 375);
        assert_eq!(
            tooltip_for_worn_armor(cobalt, 371, 374, 375, q),
            "Set Bonus (2/3)\nChanges with head piece"
        );
    }
}
