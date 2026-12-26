//! S1-E-7 wave D — the `Player.UpdateBuffs` MOUNT/PET/MISC block
//! (`Player.cs:11782-12119`, plus the pet family's head `:11080-11781` and
//! the mount arm `:9956-9988` the block's pets/mounts belong to).
//!
//! Disjoint-wave design (waves A/B/C own `player.rs` + `buff_effects.rs`):
//! this module is a PURE effect table — `apply_misc_effect_arm` matches one
//! `buffType[j]` id and folds its writes into a `MiscEffects` accumulator,
//! exactly like the C# arm writes into the `Player` fields.
//!
//! LIVE SURFACE (read before trusting any field below): the ONLY caller is
//! `buff_frame_wiring.rs:427`, and it runs solely for the eleven ids of its
//! `MISC_DISPATCH` (`70, 397, 20, 24, 137, 67, 68, 39, 323, 44, 324`,
//! `buff_frame_wiring.rs:100-102`); `apply_misc_slot` (`:624-646`) folds
//! ONLY `buff_time_set`, those DoT flags and `delete_buff` onto the live
//! `Player`. Everything else written here — `PET_ARMS`/`pet_flags`/
//! `pet_spawns`/`crystal_leaf_kills`, `mount_type` + the six mount flags,
//! `buff_grants` (Rabid), `shimmering`/`frozen`/`fall_start_set`, `webbed*`/
//! `no_knockback`/`remove_grappling_hooks`, `well_fed`/`hungry`/`starving`,
//! `tipsy`, `melee_enchant`, `potion_delay`, `blind`/`blackout`/`no_items`/
//! `cursed`, the `stat_*`/crit deltas and `immune_*` — is a witness-only
//! record of the C# arm that NO production code reads. The live twins are
//! the `player.rs` inline match (`:12936-12948` mount re-affirm,
//! `:14479-14532` WellFed/Webbed), `buff_effects_status.rs` (the live
//! Shimmering/Werewolf/feed/hunger chain) and `buff_effects_accessory.rs`
//! (the pet spawns, the 152 lantern, the Rabid roll and the flasks). Do NOT
//! add a fold for those here — it would double-grant a second time.
//!
//! Nothing here touches `BuffSlots` — the timer engine (`buffs.rs`) is
//! untouched.
//!
//! RNG: the only draw in the block is Rabid (148)'s `Main.rand` triple
//! (`Player.cs:11396-11402`); it rides the caller's `UnifiedRandom` in the
//! exact C# order — `Next(1200)`, then (on 0) `Next(6)`, then `Next(60,100)`.
//! 148 is not dispatched, so that stream is consumed only by the witness
//! test; the live Rabid roll is `buff_effects_accessory.rs`.
//!

use tr_core::unified_random::UnifiedRandom;

/// The per-tick context the arms read besides `buffType`/`buffTime`.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port,
/// matching every other ported `UpdateBuffs` arm.
pub struct MiscEffectContext<'a> {
    /// `ownedProjectileCounts` (`Player.cs:12260-12291`, reset `:12293-12301`)
    /// — the pet spawn gates read it (`:12313`).
    pub owned_projectile_counts: &'a [i32],
    /// `Main.projectile[0..1000]` snapshot of `(active, owner, kind)` in slot
    /// order — the Crystal Leaf (60) arm's pool walk reads it (`:11738-11748`).
    pub projectiles: &'a [(bool, u8, u16)],
    /// `Main.dayTime` — the Werewolf arm's gate (`:11970`).
    pub day_time: bool,
    /// `wolfAcc` / `merman` (`:11970`) — the Moon Charm / Neptune's Shell
    /// accessory flags (`UpdateEquips` writes them, `:15237-15238`, `:15285`).
    pub wolf_acc: bool,
    pub merman: bool,
    /// `HeldItem.type` — Tipsy's Ale-throwing branch (`:12000`).
    pub held_item_type: i32,
    /// `head`/`body`/`legs` — the fairy colour override (`:11357`).
    pub armor_head: i32,
    pub armor_body: i32,
    pub armor_legs: i32,
    /// `lavaWet` (`:11817`) / `shimmerWet` (`:11876`).
    pub lava_wet: bool,
    pub shimmer_wet: bool,
    /// The entity box + facing — the pet spawn centre (`base.Center`,
    /// `:12317`) and Shimmering's tile scan / fallStart (`:11863-11891`).
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    pub direction: i32,
    /// `velocity.Y` — Webbed's epsilon-fall choice (`:11941-11948`).
    pub vy: f32,
    /// `Main.UnderworldLayer` (`:11868`).
    pub underworld_layer: f32,
    /// `WorldGen.SolidTile3(x, y)` (`:11886`) — supplied by the caller so
    /// this table stays world-free; the scan loop itself is ported here.
    pub solid3: &'a dyn Fn(i32, i32) -> bool,
}

/// The `Player` pet/light-pet flag fields the block's arms set. One variant
/// per C# field name (the `ref bool` argument of
/// `BuffHandle_SpawnPetIfNeededAndSetTime`, `Player.cs:12303`). WITNESS-ONLY:
/// nothing folds these onto a live field — the live pets ride
/// `Player::pet_flags` (indexed by pet projectile id) in
/// `buff_effects_accessory.rs`, and 152 owns the dedicated
/// `Player.magic_lantern` bool there (`Player.cs:11447`), not a pet flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetFlag {
    LightOrb,                   // 19, `Player.cs:11083`
    CrimsonHeart,               // 155, `:11097`
    CompanionCube,              // 191, `:11110`
    PetFlagDd2Dragon,           // 202, `:11114`
    PetFlagUpbeatStar,          // 217, `:11118`
    PetFlagBabyShark,           // 219, `:11122`
    PetFlagLilHarpy,            // 258, `:11126`
    PetFlagFennecFox,           // 259, `:11130`
    PetFlagGlitteryButterfly,   // 260, `:11134`
    PetFlagBabyImp,             // 261, `:11138`
    PetFlagBabyRedPanda,        // 262, `:11142`
    PetFlagPlantero,            // 264, `:11146`
    PetFlagDynamiteKitten,      // 266, `:11150`
    PetFlagBabyWerewolf,        // 267, `:11154`
    PetFlagShadowMimic,         // 268, `:11158`
    PetFlagVoltBunny,           // 274, `:11162`
    PetFlagKingSlimePet,        // 284/341, `:11166`/`:11274`
    PetFlagEyeOfCthulhuPet,     // 285, `:11170`
    PetFlagEaterOfWorldsPet,    // 286, `:11174`
    PetFlagBrainOfCthulhuPet,   // 287, `:11178`
    PetFlagSkeletronPet,        // 288, `:11182`
    PetFlagQueenBeePet,         // 289, `:11186`
    PetFlagDestroyerPet,        // 290, `:11190`
    PetFlagTwinsPet,            // 291, `:11194`
    PetFlagSkeletronPrimePet,   // 292, `:11198`
    PetFlagPlanteraPet,         // 293, `:11202`
    PetFlagGolemPet,            // 294, `:11206`
    PetFlagDukeFishronPet,      // 295, `:11210`
    PetFlagLunaticCultistPet,   // 296, `:11214`
    PetFlagMoonLordPet,         // 297, `:11218`
    PetFlagFairyQueenPet,       // 298, `:11222`
    PetFlagPumpkingPet,         // 299, `:11226`
    PetFlagEverscreamPet,       // 300, `:11230`
    PetFlagIceQueenPet,         // 301, `:11234`
    PetFlagMartianPet,          // 302, `:11238`
    PetFlagDd2OgrePet,          // 303, `:11242`
    PetFlagDd2BetsyPet,         // 304, `:11246`
    PetFlagQueenSlimePet,       // 317/341, `:11250`/`:11275`
    PetFlagBerniePet,           // 327, `:11254`
    PetFlagGlommerPet,          // 328, `:11258`
    PetFlagDeerclopsPet,        // 329, `:11262`
    PetFlagPigPet,              // 330, `:11266`
    PetFlagChesterPet,          // 331, `:11270`
    PetFlagJunimoPet,           // 345, `:11279`
    PetFlagBlueChickenPet,      // 349, `:11283`
    PetFlagSpiffo,              // 351, `:11287`
    PetFlagCaveling,            // 352, `:11291`
    PetFlagDirtiestBlock,       // 354, `:11295`
    PetFlagBoulderPet,          // 373, `:11299`
    PetFlagRainbowBoulderPet,   // 382, `:11303`
    PetFlagDeadCellsSwarmBiter, // 356, `:11307`
    PetFlagPufferfish,          // 371, `:11311`
    PetFlagAxeFairyPet,         // 372, `:11315`
    PetFlagDd2Gato,             // 200, `:11319`
    PetFlagDd2Ghost,            // 201, `:11323`
    PetFlagSugarGlider,         // 218, `:11327`
    SuspiciouslookingTentacle,  // 190, `:11332`
    BlueFairy,                  // 27/101/102, `:11364`
    RedFairy,                   // `:11367`
    GreenFairy,                 // `:11370`
    Bunny,                      // 40, `:11385`
    Penguin,                    // 41, `:11433`
    Puppy,                      // 91, `:11456`
    Grinch,                     // 92, `:11470`
    BlackCat,                   // 84, `:11484`
    Dino,                       // 61, `:11498`
    BabyFaceMonster,            // 154, `:11512`
    EyeSpring,                  // 65, `:11526`
    Snowman,                    // 66, `:11540`
    Turtle,                     // 42, `:11554`
    Eater,                      // 45, `:11568`
    Skeletron,                  // 50, `:11582`
    Hornet,                     // 51, `:11596`
    Tiki,                       // 52, `:11610`
    Lizard,                     // 53, `:11624`
    Parrot,                     // 54, `:11638`
    Truffle,                    // 55, `:11652`
    Sapling,                    // 56, `:11666`
    CSapling,                   // 85, `:11680`
    Spider,                     // 81, `:11694`
    Squashling,                 // 82, `:11708`
    Wisp,                       // 57, `:11722`
    CrystalLeaf,                // 60, `:11736`
    Zephyrfish,                 // 127, `:11757`
    MiniMinotaur,               // 136, `:11771`
}

/// The simple pet rows: `(buffType, pet projectile, flag)` — every arm whose
/// body is exactly `BuffHandle_SpawnPetIfNeededAndSetTime(j, ref flag, proj)`
/// (`Player.cs:11080-11328`, `:11430-11781`) or the inline copy of that
/// helper (`buffTime[j] = 18000; flag = true; spawn if count == 0`). The
/// helper's default `buffTimeToGive` is 18000 (`:12303`).
///
/// WITNESS-ONLY / not dispatched: every row here is a faithful trace of the
/// C# arm, but `MISC_DISPATCH` never contains a pet id, so no production
/// code reads `pet_flags`/`pet_spawns`. The live spawns are
/// `buff_effects_accessory.rs` (`PET_BUFF_ARMS`, same ids).
/// 152 (Magic Lantern) is NOT a row: the C# arm sets the dedicated
/// `magicLantern` bool (`Player.cs:11447`) and owns no pet flag, so it lives
/// in `buff_effects_accessory.rs:356-` with `Player.magic_lantern`.
pub const PET_ARMS: &[(i32, u16, PetFlag)] = &[
    (19, 18, PetFlag::LightOrb),                    // `Player.cs:11080-11093`
    (155, 500, PetFlag::CrimsonHeart),              // `:11094-11107`
    (191, 653, PetFlag::CompanionCube),             // `:11108-11111`
    (202, 701, PetFlag::PetFlagDd2Dragon),          // `:11112-11115`
    (217, 764, PetFlag::PetFlagUpbeatStar),         // `:11116-11119`
    (219, 774, PetFlag::PetFlagBabyShark),          // `:11120-11123`
    (258, 815, PetFlag::PetFlagLilHarpy),           // `:11124-11127`
    (259, 816, PetFlag::PetFlagFennecFox),          // `:11128-11131`
    (260, 817, PetFlag::PetFlagGlitteryButterfly),  // `:11132-11135`
    (261, 821, PetFlag::PetFlagBabyImp),            // `:11136-11139`
    (262, 825, PetFlag::PetFlagBabyRedPanda),       // `:11140-11143`
    (264, 854, PetFlag::PetFlagPlantero),           // `:11144-11147`
    (266, 858, PetFlag::PetFlagDynamiteKitten),     // `:11148-11151`
    (267, 859, PetFlag::PetFlagBabyWerewolf),       // `:11152-11155`
    (268, 860, PetFlag::PetFlagShadowMimic),        // `:11156-11159`
    (274, 875, PetFlag::PetFlagVoltBunny),          // `:11160-11163`
    (284, 881, PetFlag::PetFlagKingSlimePet),       // `:11164-11167`
    (285, 882, PetFlag::PetFlagEyeOfCthulhuPet),    // `:11168-11171`
    (286, 883, PetFlag::PetFlagEaterOfWorldsPet),   // `:11172-11175`
    (287, 884, PetFlag::PetFlagBrainOfCthulhuPet),  // `:11176-11179`
    (288, 885, PetFlag::PetFlagSkeletronPet),       // `:11180-11183`
    (289, 886, PetFlag::PetFlagQueenBeePet),        // `:11184-11187`
    (290, 887, PetFlag::PetFlagDestroyerPet),       // `:11188-11191`
    (291, 888, PetFlag::PetFlagTwinsPet),           // `:11192-11195`
    (292, 889, PetFlag::PetFlagSkeletronPrimePet),  // `:11196-11199`
    (293, 890, PetFlag::PetFlagPlanteraPet),        // `:11200-11203`
    (294, 891, PetFlag::PetFlagGolemPet),           // `:11204-11207`
    (295, 892, PetFlag::PetFlagDukeFishronPet),     // `:11208-11211`
    (296, 893, PetFlag::PetFlagLunaticCultistPet),  // `:11212-11215`
    (297, 894, PetFlag::PetFlagMoonLordPet),        // `:11216-11219`
    (298, 895, PetFlag::PetFlagFairyQueenPet),      // `:11220-11223`
    (299, 896, PetFlag::PetFlagPumpkingPet),        // `:11224-11227`
    (300, 897, PetFlag::PetFlagEverscreamPet),      // `:11228-11231`
    (301, 898, PetFlag::PetFlagIceQueenPet),        // `:11232-11235`
    (302, 899, PetFlag::PetFlagMartianPet),         // `:11236-11239`
    (303, 900, PetFlag::PetFlagDd2OgrePet),         // `:11240-11243`
    (304, 901, PetFlag::PetFlagDd2BetsyPet),        // `:11244-11247`
    (317, 934, PetFlag::PetFlagQueenSlimePet),      // `:11248-11251`
    (327, 956, PetFlag::PetFlagBerniePet),          // `:11252-11255`
    (328, 957, PetFlag::PetFlagGlommerPet),         // `:11256-11259`
    (329, 958, PetFlag::PetFlagDeerclopsPet),       // `:11260-11263`
    (330, 959, PetFlag::PetFlagPigPet),             // `:11264-11267`
    (331, 960, PetFlag::PetFlagChesterPet),         // `:11268-11271`
    (345, 994, PetFlag::PetFlagJunimoPet),          // `:11277-11280`
    (349, 998, PetFlag::PetFlagBlueChickenPet),     // `:11281-11284`
    (351, 1003, PetFlag::PetFlagSpiffo),            // `:11285-11288`
    (352, 1004, PetFlag::PetFlagCaveling),          // `:11289-11292`
    (354, 1018, PetFlag::PetFlagDirtiestBlock),     // `:11293-11296`
    (373, 1056, PetFlag::PetFlagBoulderPet),        // `:11297-11300`
    (382, 1090, PetFlag::PetFlagRainbowBoulderPet), // `:11301-11304`
    (356, 1027, PetFlag::PetFlagDeadCellsSwarmBiter), // `:11305-11308`
    (371, 1046, PetFlag::PetFlagPufferfish),        // `:11309-11312`
    (372, 1050, PetFlag::PetFlagAxeFairyPet),       // `:11313-11316`
    (200, 703, PetFlag::PetFlagDd2Gato),            // `:11317-11320`
    (201, 702, PetFlag::PetFlagDd2Ghost),           // `:11321-11324`
    (218, 765, PetFlag::PetFlagSugarGlider),        // `:11325-11328`
    (190, 650, PetFlag::SuspiciouslookingTentacle), // `:11329-11342`
    (40, 111, PetFlag::Bunny),                      // `:11382-11395`
    (41, 112, PetFlag::Penguin),                    // `:11430-11443`
    (91, 334, PetFlag::Puppy),                      // `:11453-11466`
    (92, 353, PetFlag::Grinch),                     // `:11467-11480`
    (84, 319, PetFlag::BlackCat),                   // `:11481-11494`
    (61, 236, PetFlag::Dino),                       // `:11495-11508`
    (154, 499, PetFlag::BabyFaceMonster),           // `:11509-11522`
    (65, 268, PetFlag::EyeSpring),                  // `:11523-11536`
    (66, 269, PetFlag::Snowman),                    // `:11537-11550`
    (42, 127, PetFlag::Turtle),                     // `:11551-11564`
    (45, 175, PetFlag::Eater),                      // `:11565-11578`
    (50, 197, PetFlag::Skeletron),                  // `:11579-11592`
    (51, 198, PetFlag::Hornet),                     // `:11593-11606`
    (52, 199, PetFlag::Tiki),                       // `:11607-11620`
    (53, 200, PetFlag::Lizard),                     // `:11621-11634`
    (54, 208, PetFlag::Parrot),                     // `:11635-11648`
    (55, 209, PetFlag::Truffle),                    // `:11649-11662`
    (56, 210, PetFlag::Sapling),                    // `:11663-11676`
    (85, 324, PetFlag::CSapling),                   // `:11677-11690`
    (81, 313, PetFlag::Spider),                     // `:11691-11704`
    (82, 314, PetFlag::Squashling),                 // `:11705-11718`
    (57, 211, PetFlag::Wisp),                       // `:11719-11732`
    (127, 380, PetFlag::Zephyrfish),                // `:11754-11767`
    (136, 398, PetFlag::MiniMinotaur),              // `:11768-11781`
];

/// One tick's accumulated writes of the mount/pet/misc block. Flags OR,
/// stats ADD per slot exactly like the C# chain; the `Option` setters are
/// assignments (`buffTime[j] = …`, `meleeEnchant = …`).
///
/// Only `buff_time_set`, the DoT flags (`:11782-11858`) and `delete_buff`
/// have a live reader (`apply_misc_slot`); every other field below is a
/// witness-only record of the C# arm (module header, "LIVE SURFACE").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MiscEffects {
    /// `DelBuff(j)` (`:11819`, `:11872`, `:11898`, `:11982`).
    pub delete_buff: bool,
    /// The `j--` rescan after the delete — only Werewolf does it (`:11983`).
    pub rescan_slot: bool,
    /// `buffTime[j] = …` — 18000 (pets), 10 (mounts), 60/6 (Shimmering).
    pub buff_time_set: Option<i32>,
    /// `AddBuff` requests (Rabid's random debuff, `:11406-11421`).
    pub buff_grants: Vec<(i32, i32)>,
    /// The pet flags the arms set (`petBool = true`, `:12311`).
    pub pet_flags: Vec<PetFlag>,
    /// `Projectile.NewProjectile(source, center.X + dx, center.Y, 0, 0,
    /// kind, 0, 0f, whoAmI)` requests (`:12332`) — only when the owned
    /// count is 0. `dx` is the buff-341 ±10·direction offset (`:12318-12328`).
    pub pet_spawns: Vec<(u16, f32)>,
    /// Crystal Leaf (60): the pool slots of every extra owned 226 the C# walk
    /// kills (`:11738-11748`), in slot order.
    pub crystal_leaf_kills: Vec<usize>,
    /// `mount.SetMount(type, this)` (`:9958`) — the mount type to re-affirm.
    pub mount_type: Option<i32>,
    // Mount sub-arm flags (`:9960-9987`).
    pub ignore_water: bool,
    pub acc_flipper: bool,
    pub can_float_in_water: bool,
    pub lava_immune: bool,
    pub lava_vision: bool,
    pub fire_walk: bool,
    // DoT / status flags (`:11782-11960`).
    pub venom: bool,                  // 70, `:11784`
    pub chlorophyte_spore: bool,      // 397, `:11788`
    pub poisoned: bool,               // 20, `:11792`
    pub potion_delay: Option<i32>,    // 21, `:11796` `potionDelay = buffTime[j]`
    pub blind: bool,                  // 22, `:11800`
    pub blackout: bool,               // 80, `:11804`
    pub no_items: bool,               // 23, `:11808`
    pub cursed: bool,                 // 23, `:11809`
    pub on_fire: bool,                // 24, `:11813`
    pub dripping: bool,               // 103, `:11822`
    pub dripping_slime: bool,         // 137, `:11829`
    pub dripping_sparkle_slime: bool, // 320, `:11833`
    pub burned: bool,                 // 67, `:11837`
    pub suffocating: bool,            // 68, `:11841`
    pub on_fire2: bool,               // 39, `:11845`
    pub on_fire3: bool,               // 323, `:11849`
    pub on_frost_burn: bool,          // 44, `:11853`
    pub on_frost_burn2: bool,         // 324, `:11857`
    pub shimmering: bool,             // 353, `:11861`
    pub frozen: bool,                 // 353, `:11862`
    pub headcovered: bool,            // 163, `:11903`
    pub bleed: bool,                  // 163, `:11904`
    pub vortex_debuff: bool,          // 164, `:11908`
    pub wind_pushed: bool,            // 194, `:11912`
    pub withered_armor: bool,         // 195, `:11916`
    pub ballista_panic: bool,         // 205, `:11920`
    pub withered_weapon: bool,        // 196, `:11924`
    pub slow_ogre_spit: bool,         // 197, `:11928`
    pub parry_damage_buff: bool,      // 198, `:11932`
    pub moon_leech: bool,             // 145, `:11936`
    pub webbed: bool,                 // 149, `:11940`
    pub defended_by_paladin: bool,    // 43, `:11959`
    pub were_wolf: bool,              // 28, `:11973`
    pub tipsy: bool,                  // 25, `:11995`
    pub well_fed: bool,               // 26/206/207, `:12008`/`:12024`/`:12040`
    pub hungry: bool,                 // 333, `:12056`
    pub starving: bool,               // 334, `:12071`
    pub hearty_meal: bool,            // 336, `:12086`
    pub rabid: bool,                  // 148, `:11398`
    pub melee_enchant: Option<i32>,   // 71/73-79, `:12088-12119`
    /// Wet's per-frame immunities (`buffImmune[24/323/67] = true`,
    /// `:11823-11825`).
    pub immune_on_fire: bool,
    pub immune_hellfire: bool,
    pub immune_burned: bool,
    /// Shimmering's `fallStart = (int)(position.Y / 16f)` (`:11863`).
    pub fall_start_set: Option<i32>,
    /// Webbed's movement lockdown (`:11941-11955`): velocity zero (the
    /// airborne epsilon rides `webbed_vy`), `Player.jumpHeight = 0`,
    /// `gravity = 0`, `moveSpeed = 0`, `dash = 0`, `dashType = 0`,
    /// `noKnockback = true`, `RemoveAllGrapplingHooks()`.
    pub webbed_lockdown: bool,
    pub webbed_vy: f32,
    pub no_knockback: bool,
    pub remove_grappling_hooks: bool,
    // Stat adds (per-slot, summed like the C# chain).
    pub stat_defense: i32,
    pub melee_crit: i32,
    pub ranged_crit: i32,
    pub magic_crit: i32,
    pub melee_damage: f32,
    pub ranged_damage: f32,
    pub magic_damage: f32,
    pub minion_damage: f32,
    pub minion_kb: f32,
    pub melee_speed: f32,
    pub move_speed: f32,
    pub pick_speed: f32,
    pub mana_cost: f32,
    pub stat_mana_max2: i32,
    pub life_regen: i32,
}

/// `Player.BuffHandle_SpawnPetIfNeededAndSetTime` + `…SpawnPetIfNeeded`
/// (`Player.cs:12303-12334`): pin the time, set the flag, spawn at the
/// entity centre when the owned count is 0. The buff-341 centre offset
/// (`:12318-12329`): the Queen Slime pet (934) rides +10·direction, the
/// King Slime pet −10·direction.
fn spawn_pet_if_needed_and_set_time(
    e: &mut MiscEffects,
    ctx: &MiscEffectContext,
    buff_type: i32,
    flag: PetFlag,
    pet_proj_id: u16,
    buff_time_to_give: i32,
) {
    e.buff_time_set = Some(buff_time_to_give); // `:12305`
    e.pet_flags.push(flag); // `:12311`
    let mut dx = 0.0;
    if buff_type == 341 {
        // `:12318-12328`
        let num = 10.0;
        if pet_proj_id == 934 {
            dx = num * ctx.direction as f32;
        } else {
            dx = -(num * ctx.direction as f32);
        }
    }
    // `:12313-12316` + `:12330` — `whoAmI == Main.myPlayer` folds to true.
    if ctx
        .owned_projectile_counts
        .get(usize::from(pet_proj_id))
        .copied()
        .unwrap_or(0)
        == 0
    {
        e.pet_spawns.push((pet_proj_id, dx)); // `:12332`
    }
}

/// The mount arm (`Player.cs:9956-9988`): `BuffID.Sets.MountType[b] != -1`
/// re-affirms the mount and pins `buffTime[j] = 10`; the five water-mount
/// sub-arms add their swim/lava flags. Membership rides the ported
/// `mount_type_of_buff` table (`mount.rs`, the `BuffID.Sets.MountType` port).
fn apply_mount_arm(e: &mut MiscEffects, buff_type: i32) -> bool {
    let Some(m) = crate::mount::mount_type_of_buff(buff_type) else {
        return false;
    };
    e.mount_type = Some(m); // `:9958`
    e.buff_time_set = Some(10); // `:9959`
    match buff_type {
        // 131 (Cute Fishron) `:9960-9964`, 168 `:9965-9969` and 279
        // `:9975-9979` share the ignoreWater + accFlipper pair.
        131 | 168 | 279 => {
            e.ignore_water = true;
            e.acc_flipper = true;
        }
        265 => {
            // `:9970-9974`
            e.can_float_in_water = true;
            e.acc_flipper = true;
        }
        305 => {
            // `:9980-9987` — the Lava Shark mount's full lava suite.
            e.ignore_water = true;
            e.acc_flipper = true;
            e.lava_immune = true;
            e.lava_vision = true;
            e.fire_walk = true;
        }
        _ => {}
    }
    true
}

/// The fairy arm (`Player.cs:11343-11381`): 27/101/102 pick the colour
/// (72 blue / 86 red / 87 green); the `head == 45 && body == 26 && legs == 25`
/// set override forces blue (`:11357-11360`).
fn apply_fairy_arm(e: &mut MiscEffects, ctx: &MiscEffectContext, buff_type: i32) {
    e.buff_time_set = Some(18000); // `:11345`
    let mut num16: u16 = 72; // `:11347`
    match buff_type {
        101 => num16 = 86, // `:11350-11352`
        102 => num16 = 87, // `:11353-11355`
        _ => {}
    }
    if ctx.armor_head == 45 && ctx.armor_body == 26 && ctx.armor_legs == 25 {
        num16 = 72; // `:11357-11360`
    }
    let flag = match num16 {
        86 => PetFlag::RedFairy,   // `:11366-11368`
        87 => PetFlag::GreenFairy, // `:11369-11371`
        _ => PetFlag::BlueFairy,   // `:11363-11365`
    };
    e.pet_flags.push(flag);
    if ctx
        .owned_projectile_counts
        .get(usize::from(num16))
        .copied()
        .unwrap_or(0)
        == 0
    {
        e.pet_spawns.push((num16, 0.0)); // `:11373-11380`
    }
}

/// The Crystal Leaf arm (`Player.cs:11733-11753`): pin the time, set the
/// flag, then walk `Main.projectile[0..1000]` in slot order — the first
/// active owned 226 is kept (`flag29 = false`, `:11746`) and every later one
/// is killed (`:11742-11745`); it spawns at the centre only when no owned 226
/// was found (`:11749-11752`). `whoAmI == Main.myPlayer` folds to `owner == 0`.
fn apply_crystal_leaf_arm(e: &mut MiscEffects, ctx: &MiscEffectContext) {
    e.buff_time_set = Some(18000); // `:11735`
    e.pet_flags.push(PetFlag::CrystalLeaf); // `:11736`
    let mut flag29 = true; // `:11737`
    for (i, &(active, owner, kind)) in ctx.projectiles.iter().take(1000).enumerate() {
        if active && owner == 0 && kind == 226 {
            if !flag29 {
                e.crystal_leaf_kills.push(i); // `:11744`
            }
            flag29 = false; // `:11746`
        }
    }
    if flag29 {
        e.pet_spawns.push((226, 0.0)); // `:11749-11752`
    }
}

/// The Rabid arm (`Player.cs:11396-11429`): the 1/1200 random-debuff roll —
/// `Next(1200) == 0` then `Next(6)` picks the debuff and `Next(60,100)*0.01`
/// the seconds scale; the four damage adds always run. RNG order is the C#
/// order verbatim (the two inner draws happen ONLY on the 1/1200 hit).
fn apply_rabid_arm(e: &mut MiscEffects, rng: &mut UnifiedRandom) {
    e.rabid = true; // `:11398`
    if rng.next_max(1200) == 0 {
        // `:11399`
        let num17 = rng.next_max(6); // `:11401`
        let num18 = rng.next_range(60, 100) as f32 * 0.01; // `:11402`
        let (id, mult) = match num17 {
            0 => (22, 3.0),  // `:11405-11407` Darkness
            1 => (23, 0.75), // `:11408-11410` Cursed
            2 => (31, 1.5),  // `:11411-11413` Confused
            3 => (32, 3.5),  // `:11414-11416` Slow
            4 => (33, 5.0),  // `:11417-11419` Weak
            _ => (35, 1.0),  // `:11420-11422` Silenced (BuffID 35, not Bleeding 30)
        };
        e.buff_grants.push((id, (60.0 * num18 * mult) as i32));
    }
    e.melee_damage += 0.2; // `:11425`
    e.magic_damage += 0.2; // `:11426`
    e.ranged_damage += 0.2; // `:11427`
    e.minion_damage += 0.2; // `:11428`
}

/// The Shimmering arm (`Player.cs:11859-11900`): the absorbed state —
/// `shimmering + frozen`, `fallStart` reset; below the underworld layer the
/// buff dies, in shimmer it holds 60 ticks, overlapping a solid tile holds
/// 6, otherwise it dies. The `SolidTile3` box scan (`:11882-11891`) is
/// ported verbatim against the caller's tile predicate.
fn apply_shimmering_arm(e: &mut MiscEffects, ctx: &MiscEffectContext) {
    e.shimmering = true; // `:11861`
    e.frozen = true; // `:11862`
    e.fall_start_set = Some((ctx.y / 16.0) as i32); // `:11863`
    if ctx.y / 16.0 > ctx.underworld_layer {
        // `:11868-11875`
        e.delete_buff = true;
        return;
    }
    if ctx.shimmer_wet {
        // `:11876-11880`
        e.buff_time_set = Some(60);
        return;
    }
    let mut flag32 = false; // `:11881`
    let mut num20 = (ctx.x / 16.0) as i32;
    while num20 as f32 <= (ctx.x + ctx.width as f32) / 16.0 {
        let mut num21 = (ctx.y / 16.0) as i32;
        while num21 as f32 <= (ctx.y + ctx.height as f32) / 16.0 {
            if (ctx.solid3)(num20, num21) {
                flag32 = true; // `:11886-11890`
            }
            num21 += 1;
        }
        num20 += 1;
    }
    if flag32 {
        e.buff_time_set = Some(6); // `:11892-11895`
    } else {
        e.delete_buff = true; // `:11896-11900`
    }
}

/// The WellFed tiers (`Player.cs:12006-12053`) — one row per tier, the full
/// stat block including the minion halves and the negative `pickSpeed`
/// (a LOWER pickSpeed mines faster; the delta is kept signed like the C#).
fn apply_well_fed_arm(e: &mut MiscEffects, tier: i32) {
    e.well_fed = true;
    let (def, crit, dmg, kb, speed, pick) = match tier {
        // 26 `:12006-12021`
        26 => (2, 2, 0.05, 0.5, 0.2, -0.05),
        // 206 `:12022-12037`
        206 => (3, 3, 0.075, 0.75, 0.3, -0.1),
        // 207 `:12038-12053`
        _ => (4, 4, 0.1, 1.0, 0.4, -0.15),
    };
    e.stat_defense += def;
    e.melee_crit += crit;
    e.melee_damage += dmg;
    e.melee_speed += dmg;
    e.magic_crit += crit;
    e.magic_damage += dmg;
    e.ranged_crit += crit;
    e.ranged_damage += dmg;
    e.minion_damage += dmg;
    e.minion_kb += kb;
    e.move_speed += speed;
    e.pick_speed += pick;
}

/// The hunger tiers (`Player.cs:12054-12083`): Hungry (333) and Starving
/// (334) — the WellFed block negated (no `moveSpeed` line in the C#).
fn apply_hunger_arm(e: &mut MiscEffects, starving: bool) {
    let (def, crit, dmg, kb, pick) = if starving {
        e.starving = true; // `:12071`
        (4, 4, 0.1, 1.0, 0.15) // `:12072-12082`
    } else {
        e.hungry = true; // `:12056`
        (2, 2, 0.05, 0.5, 0.05) // `:12057-12067`
    };
    e.stat_defense -= def;
    e.melee_crit -= crit;
    e.melee_damage -= dmg;
    e.melee_speed -= dmg;
    e.magic_crit -= crit;
    e.magic_damage -= dmg;
    e.ranged_crit -= crit;
    e.ranged_damage -= dmg;
    e.minion_damage -= dmg;
    e.minion_kb -= kb;
    e.pick_speed += pick;
}

/// One arm of the `UpdateBuffs` mount/pet/misc block. Returns `true` when
/// the id is handled (the caller's `else if` chain stops), `false` for ids
/// outside this wave's range. Its ONLY caller is `buff_frame_wiring.rs:427`
/// and it runs for the `MISC_DISPATCH` ids only — so in production the arms
/// below the DoT tail (mount/pet/fairy/341/Rabid/Shimmering/Webbed/Werewolf/
/// fed/flask) never fire; they are kept as C#-faithful witnesses and their
/// live twins are named in the module header. `buff_time` is the slot's
/// CURRENT time (after the timer head's decrement, `:9946-9949`); the
/// Werewolf delete sets `rescan_slot` for the C# `j--` (`:11983`).
pub fn apply_misc_effect_arm(
    e: &mut MiscEffects,
    ctx: &MiscEffectContext,
    rng: &mut UnifiedRandom,
    buff_type: i32,
    buff_time: i32,
) -> bool {
    // The mount arm sits FIRST in the C# chain after buff 1 (`:9956`).
    if apply_mount_arm(e, buff_type) {
        return true;
    }
    if let Some(&(_, proj, flag)) = PET_ARMS.iter().find(|&&(b, _, _)| b == buff_type) {
        spawn_pet_if_needed_and_set_time(e, ctx, buff_type, flag, proj, 18000);
        return true;
    }
    match buff_type {
        // The fairy trio (`:11343-11381`).
        27 | 101 | 102 => apply_fairy_arm(e, ctx, buff_type),
        // Crystal Leaf (`:11733-11753`).
        60 => apply_crystal_leaf_arm(e, ctx),
        // The Royal Gel pair pet buff (`:11272-11276`): BOTH pets, the
        // helper runs twice — the second call re-pins 18000.
        341 => {
            spawn_pet_if_needed_and_set_time(e, ctx, 341, PetFlag::PetFlagKingSlimePet, 881, 18000);
            spawn_pet_if_needed_and_set_time(
                e,
                ctx,
                341,
                PetFlag::PetFlagQueenSlimePet,
                934,
                18000,
            );
        }
        // Rabid (`:11396-11429`).
        148 => apply_rabid_arm(e, rng),
        // The DoT/status flag arms (`:11782-12119`).
        70 => e.venom = true,                   // `:11782-11785`
        397 => e.chlorophyte_spore = true,      // `:11786-11789`
        20 => e.poisoned = true,                // `:11790-11793`
        21 => e.potion_delay = Some(buff_time), // `:11794-11797`
        22 => e.blind = true,                   // `:11798-11801`
        80 => e.blackout = true,                // `:11802-11805`
        23 => {
            // `:11806-11810`
            e.no_items = true;
            e.cursed = true;
        }
        24 => e.on_fire = true, // `:11811-11814`
        103 => {
            // Wet (`:11815-11826`): lava deletes it (the C# `continue`
            // skips the flag writes), else dripping + the fire immunities.
            if ctx.lava_wet {
                e.delete_buff = true;
            } else {
                e.dripping = true;
                e.immune_on_fire = true;
                e.immune_hellfire = true;
                e.immune_burned = true;
            }
        }
        137 => e.dripping_slime = true,         // `:11827-11830`
        320 => e.dripping_sparkle_slime = true, // `:11831-11834`
        67 => e.burned = true,                  // `:11835-11838`
        68 => e.suffocating = true,             // `:11839-11842`
        39 => e.on_fire2 = true,                // `:11843-11846`
        323 => e.on_fire3 = true,               // `:11847-11850`
        44 => e.on_frost_burn = true,           // `:11851-11854`
        324 => e.on_frost_burn2 = true,         // `:11855-11858`
        353 => apply_shimmering_arm(e, ctx),    // `:11859-11900`
        163 => {
            // Obstructed (`:11901-11905`) — the C# sets BOTH fields.
            e.headcovered = true;
            e.bleed = true;
        }
        164 => e.vortex_debuff = true,     // `:11906-11909`
        194 => e.wind_pushed = true,       // `:11910-11913`
        195 => e.withered_armor = true,    // `:11914-11917`
        205 => e.ballista_panic = true,    // `:11918-11921`
        196 => e.withered_weapon = true,   // `:11922-11925`
        197 => e.slow_ogre_spit = true,    // `:11926-11929`
        198 => e.parry_damage_buff = true, // `:11930-11933`
        145 => e.moon_leech = true,        // `:11934-11937`
        149 => {
            // Webbed (`:11938-11956`): the full movement lockdown.
            e.webbed = true;
            e.webbed_lockdown = true;
            e.webbed_vy = if ctx.vy != 0.0 { 1e-6 } else { 0.0 }; // `:11941-11948`
            e.no_knockback = true; // `:11954`
            e.remove_grappling_hooks = true; // `:11955`
        }
        43 => e.defended_by_paladin = true, // `:11957-11960`
        29 => {
            // Magic Power (`:11961-11967`).
            e.magic_crit += 2;
            e.magic_damage += 0.05;
            e.stat_mana_max2 += 20;
            e.mana_cost -= 0.02;
        }
        28 => {
            // Werewolf (`:11968-11985`): night + Moon Charm + not merman,
            // else the buff dies AND the slot rescans (`j--`, `:11983`).
            if !ctx.day_time && ctx.wolf_acc && !ctx.merman {
                e.life_regen += 1;
                e.were_wolf = true;
                e.melee_crit += 2;
                e.melee_damage += 0.051;
                e.melee_speed += 0.051;
                e.stat_defense += 3;
                e.move_speed += 0.05;
            } else {
                e.delete_buff = true;
                e.rescan_slot = true;
            }
        }
        33 => {
            // Weak (`:11986-11992`).
            e.melee_damage -= 0.051;
            e.melee_speed -= 0.051;
            e.stat_defense -= 4;
            e.move_speed -= 0.1;
        }
        25 => {
            // Tipsy (`:11993-12005`): the Ale (3821) held adds the ranged
            // pair on top of the melee block.
            e.tipsy = true;
            e.stat_defense -= 4;
            e.melee_crit += 2;
            e.melee_damage += 0.1;
            e.melee_speed += 0.1;
            if ctx.held_item_type == 3821 {
                e.ranged_damage += 0.1;
                e.ranged_crit += 5;
            }
        }
        26 | 206 | 207 => apply_well_fed_arm(e, buff_type), // `:12006-12053`
        333 => apply_hunger_arm(e, false),                  // `:12054-12068`
        334 => apply_hunger_arm(e, true),                   // `:12069-12083`
        336 => e.hearty_meal = true,                        // `:12084-12087`
        // The flasks (`:12088-12119`): meleeEnchant 1..8. NOTE: 72 (Midas)
        // has NO arm here — it is an NPC-side debuff (the flask set's
        // odd member, `BuffID.cs:26`).
        71 => e.melee_enchant = Some(1), // `:12088-12091`
        73 => e.melee_enchant = Some(2), // `:12092-12095`
        74 => e.melee_enchant = Some(3), // `:12096-12099`
        75 => e.melee_enchant = Some(4), // `:12100-12103`
        76 => e.melee_enchant = Some(5), // `:12104-12107`
        77 => e.melee_enchant = Some(6), // `:12108-12111`
        78 => e.melee_enchant = Some(7), // `:12112-12115`
        79 => e.melee_enchant = Some(8), // `:12116-12119`
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn misc_ctx<'a>(counts: &'a [i32]) -> MiscEffectContext<'a> {
        static SOLID: fn(i32, i32) -> bool = |_, _| false;
        MiscEffectContext {
            owned_projectile_counts: counts,
            projectiles: &[],
            day_time: true,
            wolf_acc: false,
            merman: false,
            held_item_type: 0,
            armor_head: 0,
            armor_body: 0,
            armor_legs: 0,
            lava_wet: false,
            shimmer_wet: false,
            x: 160.0,
            y: 320.0,
            width: 20,
            height: 42,
            direction: 1,
            vy: 0.0,
            underworld_layer: 1000.0,
            solid3: &SOLID,
        }
    }

    fn counts() -> Vec<i32> {
        vec![0; crate::projectile::PROJ_COUNT]
    }

    fn run(buff: i32, time: i32, c: &MiscEffectContext) -> MiscEffects {
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(1);
        assert!(apply_misc_effect_arm(&mut e, c, &mut rng, buff, time));
        e
    }

    #[test]
    fn every_pet_row_pins_18000_sets_its_flag_and_spawns_once() {
        // `Player.cs:12303-12334` via each row's arm — the flag is set even
        // when the pet already lives; the spawn only when the count is 0.
        let mut c0 = counts();
        for &(buff, proj, flag) in PET_ARMS {
            let e = run(buff, 5, &misc_ctx(&c0));
            assert_eq!(e.buff_time_set, Some(18000), "buff {buff} time pin");
            assert_eq!(e.pet_flags, vec![flag], "buff {buff} flag");
            assert_eq!(e.pet_spawns, vec![(proj, 0.0)], "buff {buff} spawn");
            // Owned already: flag stays, no second spawn (`:12311-12316`).
            c0[usize::from(proj)] = 1;
            let e = run(buff, 5, &misc_ctx(&c0));
            assert_eq!(e.pet_flags, vec![flag]);
            assert!(e.pet_spawns.is_empty(), "buff {buff} no dup spawn");
            c0[usize::from(proj)] = 0;
        }
    }

    #[test]
    fn the_fairy_trio_picks_its_colour_and_the_set_override_forces_blue() {
        // `Player.cs:11343-11381`.
        let c = counts();
        let e = run(27, 5, &misc_ctx(&c));
        assert_eq!(e.pet_flags, vec![PetFlag::BlueFairy]);
        assert_eq!(e.pet_spawns, vec![(72, 0.0)]);
        let e = run(101, 5, &misc_ctx(&c));
        assert_eq!(e.pet_flags, vec![PetFlag::RedFairy]);
        assert_eq!(e.pet_spawns, vec![(86, 0.0)]);
        let e = run(102, 5, &misc_ctx(&c));
        assert_eq!(e.pet_flags, vec![PetFlag::GreenFairy]);
        assert_eq!(e.pet_spawns, vec![(87, 0.0)]);
        // The head 45 / body 26 / legs 25 override (`:11357-11360`).
        let mut cc = misc_ctx(&c);
        cc.armor_head = 45;
        cc.armor_body = 26;
        cc.armor_legs = 25;
        let e = run(102, 5, &cc);
        assert_eq!(e.pet_flags, vec![PetFlag::BlueFairy]);
        assert_eq!(e.pet_spawns, vec![(72, 0.0)]);
    }

    #[test]
    fn the_royal_gel_buff_spawns_both_slime_pets_with_the_341_offsets() {
        // `Player.cs:11272-11276` + the centre offset `:12318-12329`.
        let c = counts();
        let mut cc = misc_ctx(&c);
        cc.direction = -1;
        let e = run(341, 5, &cc);
        assert_eq!(
            e.pet_flags,
            vec![PetFlag::PetFlagKingSlimePet, PetFlag::PetFlagQueenSlimePet]
        );
        // King Slime (881): −10·direction = +10; Queen (934): +10·dir = −10.
        assert_eq!(e.pet_spawns, vec![(881, 10.0), (934, -10.0)]);
        assert_eq!(e.buff_time_set, Some(18000));
    }

    #[test]
    fn crystal_leaf_walks_the_pool_kills_extra_leaves_and_spawns_only_at_zero() {
        // `Player.cs:11733-11753`: the 1000-slot walk keeps the FIRST active
        // owned 226 (`flag29`) and kills every later one; spawn only if none.
        let c = counts();
        let e = run(60, 5, &misc_ctx(&c));
        assert_eq!(e.pet_spawns, vec![(226, 0.0)]);
        assert!(e.crystal_leaf_kills.is_empty());
        assert_eq!(e.pet_flags, vec![PetFlag::CrystalLeaf]);
        // One owned 226 (slot 1) plus foreign / inactive 226s → kept, no spawn.
        let pool = [
            (true, 1, 226),
            (false, 0, 226),
            (true, 0, 226),
            (true, 0, 225),
            (true, 0, 226),
        ];
        let mut cc = misc_ctx(&c);
        cc.projectiles = &pool;
        let e = run(60, 5, &cc);
        assert!(e.pet_spawns.is_empty());
        assert_eq!(e.crystal_leaf_kills, vec![4]); // only the extra owned 226
        // Three owned 226s (slots 0, 2, 3) → keep 0, kill 2 and 3 in order.
        let pool = [
            (true, 0, 226),
            (true, 0, 7),
            (true, 0, 226),
            (true, 0, 226),
        ];
        let mut cc = misc_ctx(&c);
        cc.projectiles = &pool;
        let e = run(60, 5, &cc);
        assert!(e.pet_spawns.is_empty());
        assert_eq!(e.crystal_leaf_kills, vec![2, 3]);
    }

    #[test]
    fn rabid_adds_the_four_damage_rows_and_follows_the_csharp_rng_order() {
        // `Player.cs:11396-11429`: the adds always run; the debuff roll is
        // Next(1200) → (on 0) Next(6) → Next(60,100), in that order.
        let c = counts();
        // Seed 42 misses the 1/1200 roll: exactly one draw is consumed (the
        // next raw sample is `GOLDEN_42[1]` = 302596119), no grant.
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(42);
        apply_misc_effect_arm(&mut e, &misc_ctx(&c), &mut rng, 148, 5);
        assert!(e.rabid);
        assert_eq!(e.melee_damage, 0.2);
        assert_eq!(e.magic_damage, 0.2);
        assert_eq!(e.ranged_damage, 0.2);
        assert_eq!(e.minion_damage, 0.2);
        assert!(e.buff_grants.is_empty());
        assert_eq!(rng.next(), 302596119, "miss consumes only Next(1200)");

        // Seed 2554 hits: Next(1200)=0, Next(6)=1 → Cursed 23,
        // Next(60,100)=99 → `(int)(60f * 0.99f * 0.75f)` = 44; the fourth
        // sample (after the three draws) is 1484782878.
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(2554);
        apply_misc_effect_arm(&mut e, &misc_ctx(&c), &mut rng, 148, 5);
        assert!(e.rabid);
        assert_eq!(e.buff_grants, vec![(23, 44)]);
        assert_eq!(rng.next(), 1484782878, "hit consumes exactly three draws");
    }

    #[test]
    fn rabid_grant_durations_use_the_truncating_cast() {
        // `(int)(60f * num18 * mult)` (`Player.cs:11406-11421`): fixed seeds
        // whose first `Next(1200)` is 0, with the raw `Next(6)` /
        // `Next(60,100)` draws and the hand-computed grant from the C#
        // literals 3f / 0.75f / 1.5f / 3.5f / 5f / 1f. The last column is
        // the sample that follows the three draws.
        let rows: [(i32, i32, i32, (i32, i32), i32); 6] = [
            (6166, 0, 89, (22, 160), 1390004277), // 60 * 0.89 * 3 = 160.2 → 160
            (2554, 1, 99, (23, 44), 1484782878),  // 60 * 0.99 * 0.75 = 44.55 → 44
            (3758, 2, 82, (31, 73), 1453190011),  // 60 * 0.82 * 1.5 = 73.8 → 73
            (146, 3, 92, (32, 193), 1547968612),  // 60 * 0.92 * 3.5 = 193.2 → 193
            (4962, 4, 65, (33, 195), 1421597144), // 60 * 0.65 * 5 = 195
            (1350, 5, 76, (35, 45), 1516375745),  // 60 * 0.76 * 1 = 45.6 → 45
        ];
        let c = counts();
        for (seed, which, raw, grant, next_sample) in rows {
            let mut probe = UnifiedRandom::new(seed);
            assert_eq!(probe.next_max(1200), 0, "seed {seed} roll");
            assert_eq!(probe.next_max(6), which, "seed {seed} pick");
            assert_eq!(probe.next_range(60, 100), raw, "seed {seed} scale");
            let mut e = MiscEffects::default();
            let mut rng = UnifiedRandom::new(seed);
            apply_misc_effect_arm(&mut e, &misc_ctx(&c), &mut rng, 148, 5);
            assert_eq!(e.buff_grants, vec![grant], "seed {seed}");
            assert_eq!(rng.next(), next_sample, "seed {seed} stream");
        }
    }

    #[test]
    fn wet_drips_and_arms_the_fire_immunities_but_lava_deletes_it() {
        // `Player.cs:11815-11826`.
        let c = counts();
        let e = run(103, 5, &misc_ctx(&c));
        assert!(e.dripping);
        assert!(e.immune_on_fire && e.immune_hellfire && e.immune_burned);
        assert!(!e.delete_buff);
        let mut cc = misc_ctx(&c);
        cc.lava_wet = true;
        let e = run(103, 5, &cc);
        assert!(e.delete_buff);
        assert!(!e.dripping);
        assert!(!e.immune_on_fire);
    }

    #[test]
    fn shimmering_holds_60_in_shimmer_6_on_solid_and_dies_otherwise() {
        // `Player.cs:11859-11900`.
        let c = counts();
        let mut cc = misc_ctx(&c);
        cc.shimmer_wet = true;
        let e = run(353, 5, &cc);
        assert!(e.shimmering && e.frozen);
        assert_eq!(e.fall_start_set, Some(20)); // 320/16
        assert_eq!(e.buff_time_set, Some(60));
        assert!(!e.delete_buff);
        // Out of shimmer, no solid under the box → DelBuff (`:11898`).
        let e = run(353, 5, &misc_ctx(&c));
        assert!(e.delete_buff);
        assert_eq!(e.buff_time_set, None);
        // A solid tile in the box → 6 ticks (`:11892-11895`).
        let solid = |_: i32, _: i32| true;
        let mut cc = misc_ctx(&c);
        cc.solid3 = &solid;
        let e = run(353, 5, &cc);
        assert_eq!(e.buff_time_set, Some(6));
        assert!(!e.delete_buff);
        // Below the underworld layer → dies before any time pin (`:11868`).
        let mut cc = misc_ctx(&c);
        cc.underworld_layer = 10.0;
        let e = run(353, 5, &cc);
        assert!(e.delete_buff);
        assert_eq!(e.buff_time_set, None);
    }

    #[test]
    fn webbed_locks_the_movement_down_with_the_airborne_epsilon() {
        // `Player.cs:11938-11956`.
        let c = counts();
        let e = run(149, 5, &misc_ctx(&c));
        assert!(e.webbed && e.webbed_lockdown);
        assert_eq!(e.webbed_vy, 0.0);
        assert!(e.no_knockback && e.remove_grappling_hooks);
        let mut cc = misc_ctx(&c);
        cc.vy = 3.0;
        let e = run(149, 5, &cc);
        assert_eq!(e.webbed_vy, 1e-6);
    }

    #[test]
    fn werewolf_grants_at_night_with_the_charm_and_dies_otherwise() {
        // `Player.cs:11968-11985`.
        let c = counts();
        let mut cc = misc_ctx(&c);
        cc.day_time = false;
        cc.wolf_acc = true;
        let e = run(28, 5, &cc);
        assert!(e.were_wolf);
        assert_eq!(e.life_regen, 1);
        assert_eq!(e.melee_crit, 2);
        assert_eq!(e.melee_damage, 0.051);
        assert_eq!(e.melee_speed, 0.051);
        assert_eq!(e.stat_defense, 3);
        assert_eq!(e.move_speed, 0.05);
        assert!(!e.delete_buff);
        // Daytime → DelBuff + the j-- rescan (`:11982-11983`).
        let e = run(28, 5, &misc_ctx(&c));
        assert!(e.delete_buff && e.rescan_slot);
        assert!(!e.were_wolf);
        // Merman suppresses it too (`:11970`).
        let mut cc = misc_ctx(&c);
        cc.day_time = false;
        cc.wolf_acc = true;
        cc.merman = true;
        let e = run(28, 5, &cc);
        assert!(e.delete_buff && e.rescan_slot);
    }

    #[test]
    fn magic_power_adds_the_crit_damage_mana_and_cost_rows() {
        // `Player.cs:11961-11967`.
        let c = counts();
        let e = run(29, 5, &misc_ctx(&c));
        assert_eq!(e.magic_crit, 2);
        assert_eq!(e.magic_damage, 0.05);
        assert_eq!(e.stat_mana_max2, 20);
        assert_eq!(e.mana_cost, -0.02);
    }

    #[test]
    fn weak_subtracts_per_slot() {
        // `Player.cs:11986-11992` — two slots stack like the C# chain.
        let c = counts();
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(1);
        let cc = misc_ctx(&c);
        apply_misc_effect_arm(&mut e, &cc, &mut rng, 33, 5);
        apply_misc_effect_arm(&mut e, &cc, &mut rng, 33, 5);
        assert_eq!(e.melee_damage, -0.102);
        assert_eq!(e.melee_speed, -0.102);
        assert_eq!(e.stat_defense, -8);
        assert_eq!(e.move_speed, -0.2);
    }

    #[test]
    fn tipsy_adds_the_ranged_pair_only_with_the_ale_held() {
        // `Player.cs:11993-12005` — item 3821.
        let c = counts();
        let e = run(25, 5, &misc_ctx(&c));
        assert!(e.tipsy);
        assert_eq!(e.stat_defense, -4);
        assert_eq!(e.melee_crit, 2);
        assert_eq!(e.melee_damage, 0.1);
        assert_eq!(e.melee_speed, 0.1);
        assert_eq!(e.ranged_damage, 0.0);
        assert_eq!(e.ranged_crit, 0);
        let mut cc = misc_ctx(&c);
        cc.held_item_type = 3821;
        let e = run(25, 5, &cc);
        assert_eq!(e.ranged_damage, 0.1);
        assert_eq!(e.ranged_crit, 5);
    }

    #[test]
    fn the_well_fed_tiers_carry_the_full_stat_block() {
        // `Player.cs:12006-12053`.
        let c = counts();
        let e = run(26, 5, &misc_ctx(&c));
        assert!(e.well_fed);
        assert_eq!(e.stat_defense, 2);
        assert_eq!(e.melee_crit, 2);
        assert_eq!(e.magic_crit, 2);
        assert_eq!(e.ranged_crit, 2);
        assert_eq!(e.melee_damage, 0.05);
        assert_eq!(e.minion_damage, 0.05);
        assert_eq!(e.minion_kb, 0.5);
        assert_eq!(e.move_speed, 0.2);
        assert_eq!(e.pick_speed, -0.05);
        let e = run(206, 5, &misc_ctx(&c));
        assert_eq!(e.stat_defense, 3);
        assert_eq!(e.melee_damage, 0.075);
        assert_eq!(e.minion_kb, 0.75);
        assert_eq!(e.move_speed, 0.3);
        assert_eq!(e.pick_speed, -0.1);
        let e = run(207, 5, &misc_ctx(&c));
        assert_eq!(e.stat_defense, 4);
        assert_eq!(e.melee_damage, 0.1);
        assert_eq!(e.minion_kb, 1.0);
        assert_eq!(e.move_speed, 0.4);
        assert_eq!(e.pick_speed, -0.15);
    }

    #[test]
    fn hungry_and_starving_negate_the_fed_block_without_move_speed() {
        // `Player.cs:12054-12083` — no moveSpeed line in either arm.
        let c = counts();
        let e = run(333, 5, &misc_ctx(&c));
        assert!(e.hungry && !e.starving);
        assert_eq!(e.stat_defense, -2);
        assert_eq!(e.melee_crit, -2);
        assert_eq!(e.melee_damage, -0.05);
        assert_eq!(e.minion_kb, -0.5);
        assert_eq!(e.move_speed, 0.0);
        assert_eq!(e.pick_speed, 0.05);
        let e = run(334, 5, &misc_ctx(&c));
        assert!(e.starving && !e.hungry);
        assert_eq!(e.stat_defense, -4);
        assert_eq!(e.melee_damage, -0.1);
        assert_eq!(e.minion_kb, -1.0);
        assert_eq!(e.pick_speed, 0.15);
        // Hearty Meal is a bare flag (`:12084-12087`).
        let e = run(336, 5, &misc_ctx(&c));
        assert!(e.hearty_meal);
    }

    #[test]
    fn the_flasks_map_to_melee_enchant_1_through_8() {
        // `Player.cs:12088-12119` — 72 (Midas) has no arm.
        let c = counts();
        for (buff, enchant) in [
            (71, 1),
            (73, 2),
            (74, 3),
            (75, 4),
            (76, 5),
            (77, 6),
            (78, 7),
            (79, 8),
        ] {
            let e = run(buff, 5, &misc_ctx(&c));
            assert_eq!(e.melee_enchant, Some(enchant), "buff {buff}");
        }
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(1);
        assert!(!apply_misc_effect_arm(&mut e, &misc_ctx(&c), &mut rng, 72, 5));
    }

    #[test]
    fn the_dot_and_event_flag_arms_set_their_flags() {
        // `Player.cs:11782-11960` — one assertion per bare-flag arm.
        let c = counts();
        let rows: &[(i32, fn(&MiscEffects) -> bool)] = &[
            (70, |e| e.venom),
            (397, |e| e.chlorophyte_spore),
            (20, |e| e.poisoned),
            (22, |e| e.blind),
            (80, |e| e.blackout),
            (23, |e| e.no_items && e.cursed),
            (24, |e| e.on_fire),
            (137, |e| e.dripping_slime),
            (320, |e| e.dripping_sparkle_slime),
            (67, |e| e.burned),
            (68, |e| e.suffocating),
            (39, |e| e.on_fire2),
            (323, |e| e.on_fire3),
            (44, |e| e.on_frost_burn),
            (324, |e| e.on_frost_burn2),
            (163, |e| e.headcovered && e.bleed),
            (164, |e| e.vortex_debuff),
            (194, |e| e.wind_pushed),
            (195, |e| e.withered_armor),
            (205, |e| e.ballista_panic),
            (196, |e| e.withered_weapon),
            (197, |e| e.slow_ogre_spit),
            (198, |e| e.parry_damage_buff),
            (145, |e| e.moon_leech),
            (43, |e| e.defended_by_paladin),
        ];
        for &(buff, check) in rows {
            let e = run(buff, 5, &misc_ctx(&c));
            assert!(check(&e), "buff {buff} flag");
        }
        // Potion Sickness copies the slot's remaining time (`:11796`).
        let e = run(21, 1234, &misc_ctx(&c));
        assert_eq!(e.potion_delay, Some(1234));
    }

    #[test]
    fn the_mount_arm_pins_10_and_the_water_mounts_add_their_flags() {
        // `Player.cs:9956-9988`.
        let c = counts();
        // A plain land mount (Rudolph, buff 90) — pin only.
        let e = run(90, 5, &misc_ctx(&c));
        assert_eq!(e.buff_time_set, Some(10));
        assert!(e.mount_type.is_some());
        assert!(!e.acc_flipper);
        // The water sub-arms.
        for buff in [131, 168, 279] {
            let e = run(buff, 5, &misc_ctx(&c));
            assert!(e.ignore_water && e.acc_flipper, "buff {buff}");
            assert!(!e.can_float_in_water);
        }
        let e = run(265, 5, &misc_ctx(&c));
        assert!(e.can_float_in_water && e.acc_flipper);
        assert!(!e.ignore_water);
        let e = run(305, 5, &misc_ctx(&c));
        assert!(
            e.ignore_water && e.acc_flipper && e.lava_immune && e.lava_vision && e.fire_walk,
            "the Lava Shark suite"
        );
    }

    #[test]
    fn ids_outside_the_block_are_not_handled() {
        let c = counts();
        let mut e = MiscEffects::default();
        let mut rng = UnifiedRandom::new(1);
        // 152 (Magic Lantern) is owned by `buff_effects_accessory.rs:516-`
        // (`magicLantern` bool + proj 492, `Player.cs:11447`), so this table
        // must fall through for it.
        for buff in [0, 1, 2, 14, 46, 59, 110, 152, 156, 216, 999] {
            assert!(
                !apply_misc_effect_arm(&mut e, &misc_ctx(&c), &mut rng, buff, 5),
                "buff {buff} must fall through"
            );
        }
        assert_eq!(e, MiscEffects::default());
    }
}
