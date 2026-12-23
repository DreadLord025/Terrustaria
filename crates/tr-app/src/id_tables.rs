//! The remaining id tables (S1-F-6): `DustID`, `SoundID`'s style walk,
//! `ArmorIDs`'s sixteen per-class walks and `PlayerItemSlotID`'s
//! `AllocateSlots` sequence (`PlayerItemSlotID.cs:175-192`). Generated from
//! the C# sources; the coverage test pins each walk's length and the C#
//! `Count` constants.
/// `DustID`'s constants verbatim — `(id, const name)`; the C# leaves ids
/// like 7/19..22/24..25, 28 unnamed (the vanilla file's own gaps), so the walk
/// carries the named ones with the `t_*` alias spellings
/// (`DustID.cs` — 184 primary named constants + the 23 `t_*`/Gem aliases,
/// 207 rows; `DustID.Count = 332` `:373`; the vanilla file's ids 7, 19..22, 24..25, 28,
/// 33, 37..39, 41..42, 44..46, 48..56, 67, 71..74, 76..77, 79, 85, 92,
/// 98..106, 108..109, 116..124, 126, 128..134, 136..137, 140..142,
/// 144..146, 149..151, 153..155, 159, 161, 163..165, 172, 175..183, 186,
/// 188..196, 198..213, 215..218, 220..225, 230..233, 235, 252..253 stay
/// unnamed).
pub const DUST_ID: &[(i32, &str)] = &[
    (0, "Dirt"),
    (1, "Stone"),
    (2, "Grass"),
    (3, "GrassBlades"),
    (4, "TintableDust"),
    (5, "Blood"),
    (6, "Torch"),
    (8, "Iron"),
    (9, "Copper"),
    (10, "Gold"),
    (11, "Silver"),
    (12, "LifeCrystal"),
    (13, "Glass"),
    (14, "Corruption"),
    (15, "JesterSparkleBlue"),
    (16, "Cloud"),
    (17, "CorruptPlants"),
    (18, "CorruptGibs"),
    (26, "Bone"),
    (27, "Shadowflame"),
    (29, "WaterCandle"),
    (30, "Web"),
    (31, "Smoke"),
    (32, "Sand"),
    (34, "UnderwaterBubble"),
    (35, "Lava"),
    (36, "Ash"),
    (40, "JunglePlants"),
    (43, "TintableDustLighted"),
    (47, "HallowedPlants"),
    (57, "JesterSparkleYellow"),
    (58, "PinkStarfury"),
    (59, "BlueTorch"),
    (60, "RedTorch"),
    (61, "GreenTorch"),
    (62, "PurpleTorch"),
    (63, "WhiteTorch"),
    (64, "YellowTorch"),
    (65, "DemonTorch"),
    (66, "RainbowTorch"),
    (68, "BlueCrystalShard"),
    (69, "PinkCrystalShard"),
    (70, "PurpleCrystalShard"),
    (75, "CursedTorch"),
    (80, "Ice"),
    (81, "Tin"),
    (82, "Lead"),
    (83, "Tungsten"),
    (84, "Platinum"),
    (93, "GreenMoss"),
    (94, "BrownMoss"),
    (95, "RedMoss"),
    (96, "BlueMoss"),
    (97, "PurpleMoss"),
    (107, "Terra"),
    (110, "PureSpray"),
    (111, "HallowSpray"),
    (112, "CorruptSpray"),
    (113, "MushroomSpray"),
    (114, "CrimsonSpray"),
    (115, "Crimson"),
    (125, "CrimsonPlants"),
    (127, "Flare"),
    (135, "IceTorch"),
    (139, "Confetti"),
    (143, "TintablePaint"),
    (152, "Honey"),
    (156, "UltraBrightTorch"),
    (157, "Chlorophyte"),
    (158, "OrangeTorch"),
    (160, "BlueGreenElectricity"),
    (162, "HeatRay"),
    (166, "PlanteraPetal"),
    (167, "PlanteraGrass"),
    (168, "PlanteraBulb"),
    (169, "IchorTorch"),
    (170, "IchorSplash"),
    (171, "Spider"),
    (173, "Shadowbeam"),
    (174, "InfernoFlame"),
    (184, "Eater"),
    (185, "FrostHydra"),
    (187, "BlueFlare"),
    (197, "SnowflakeIce"),
    (219, "Fireworks"),
    (226, "Electric"),
    (227, "MartianBlood"),
    (228, "GoldFlame"),
    (229, "Vortex"),
    (234, "BoneTorch"),
    (236, "Marble"),
    (237, "Mothron"),
    (238, "MothronEgg"),
    (239, "Silk"),
    (240, "Granite"),
    (241, "MarblePot"),
    (242, "PinkTorch"),
    (243, "PinkSlime"),
    (244, "CopperCoin"),
    (245, "SilverCoin"),
    (246, "GoldCoin"),
    (247, "PlatinumCoin"),
    (248, "EnchantedNightcrawler"),
    (249, "Grubby"),
    (250, "Sluggy"),
    (251, "Buggy"),
    (254, "CrystalPulse"),
    (255, "CrystalPulse2"),
    (256, "ToxicBubble"),
    (257, "BubbleBlock"),
    (258, "LavaMoss"),
    (259, "SolarFlare"),
    (260, "SparksMech"),
    (261, "AncientLight"),
    (262, "AmberBolt"),
    (263, "PortalBolt"),
    (264, "PortalBoltTrail"),
    (265, "LunarOre"),
    (266, "SomethingRed"),
    (267, "RainbowMk2"),
    (268, "Sandstorm"),
    (269, "Sandnado"),
    (270, "FlameBurst"),
    (271, "HealingPlus"),
    (272, "WitherLightning"),
    (273, "GreenBlood"),
    (274, "ApprenticeStorm"),
    (275, "DungeonBlue"),
    (276, "DungeonGreen"),
    (277, "DungeonPink"),
    (278, "FireworksRGB"),
    (279, "SilverFlame"),
    (280, "BeachShell"),
    (281, "RedStarfish"),
    (282, "PinkStarfish"),
    (283, "YellowStarfish"),
    (284, "FoodPiece"),
    (285, "GolfPaticle"),
    (286, "OrangeStainedGlass"),
    (287, "DesertPot"),
    (288, "DesertWater2"),
    (289, "SeaOatsOasis"),
    (290, "SeaOatsBeach"),
    (291, "OasisCactus"),
    (292, "YellowStarDust"),
    (293, "DesertTorch"),
    (294, "CoralTorch"),
    (295, "CorruptTorch"),
    (296, "CrimsonTorch"),
    (297, "HallowedTorch"),
    (298, "JungleTorch"),
    (299, "KryptonMoss"),
    (300, "XenonMoss"),
    (301, "ArgonMoss"),
    (302, "Terragrim"),
    (303, "SteampunkSteam"),
    (304, "Firefly"),
    (305, "VioletMoss"),
    (306, "SparkForLightDisc"),
    (307, "MushroomTorch"),
    (308, "ShimmerSplash"),
    (309, "ShimmerSpark"),
    (310, "ShimmerTorch"),
    (311, "SandSpray"),
    (312, "SnowSpray"),
    (313, "DirtSpray"),
    (314, "LunarRust"),
    (315, "DarkCelestial"),
    (316, "Astra"),
    (317, "CosmicEmber"),
    (318, "Cryocore"),
    (319, "Mercury"),
    (320, "StarRoyale"),
    (321, "Heavenforge"),
    (322, "Poop"),
    (323, "MoonBoulder"),
    (324, "ShimmerStream"),
    (325, "PinkPhaseblade"),
    (326, "LavaCloud"),
    (327, "StarCloud"),
    (328, "RainbowCloud"),
    (329, "BirdDroppings"),
    (330, "PrettyMirror"),
    (331, "TintableElectric"),
    (214, "t_BorealWood"),
    (4, "t_Slime"),
    (8, "t_SteampunkMetal"),
    (78, "t_LivingWood"),
    (147, "t_Honey"),
    (40, "t_Cactus"),
    (226, "t_Martian"),
    (23, "t_Meteor"),
    (240, "t_Granite"),
    (236, "t_Marble"),
    (68, "t_Crystal"),
    (10, "t_Golden"),
    (78, "t_PearlWood"),
    (148, "t_Lihzahrd"),
    (5, "t_Flesh"),
    (80, "t_Frozen"),
    (86, "GemAmethyst"),
    (87, "GemTopaz"),
    (88, "GemSapphire"),
    (89, "GemEmerald"),
    (90, "GemRuby"),
    (91, "GemDiamond"),
    (138, "GemAmber"),
];

/// `DustID.Count` (`DustID.cs:373`): 332 — the dust array bounds.
pub const DUST_COUNT: i32 = 332;

/// `SoundID`'s two-arg styles — `(const name, soundId, style)`;
/// 343 entries (`SoundID.cs`'s static readonly LegacySoundStyle field
/// initializers; the `WithVolume*` modifiers
/// ride the S1-E-24 power where present). Production code resolves cues
/// through the generated `crate::soundid::SOUND_STYLES`; this table is a
/// witness only — the `s1_f_6` test cross-checks every row against it.
pub const SOUND_STYLE: &[(&str, i32, i32)] = &[
    ("NPCHit1", 3, 1),
    ("NPCHit2", 3, 2),
    ("NPCHit3", 3, 3),
    ("NPCHit4", 3, 4),
    ("NPCHit5", 3, 5),
    ("NPCHit6", 3, 6),
    ("NPCHit7", 3, 7),
    ("NPCHit8", 3, 8),
    ("NPCHit9", 3, 9),
    ("NPCHit10", 3, 10),
    ("NPCHit11", 3, 11),
    ("NPCHit12", 3, 12),
    ("NPCHit13", 3, 13),
    ("NPCHit14", 3, 14),
    ("NPCHit15", 3, 15),
    ("NPCHit16", 3, 16),
    ("NPCHit17", 3, 17),
    ("NPCHit18", 3, 18),
    ("NPCHit19", 3, 19),
    ("NPCHit20", 3, 20),
    ("NPCHit21", 3, 21),
    ("NPCHit22", 3, 22),
    ("NPCHit23", 3, 23),
    ("NPCHit24", 3, 24),
    ("NPCHit25", 3, 25),
    ("NPCHit26", 3, 26),
    ("NPCHit27", 3, 27),
    ("NPCHit28", 3, 28),
    ("NPCHit29", 3, 29),
    ("NPCHit30", 3, 30),
    ("NPCHit31", 3, 31),
    ("NPCHit32", 3, 32),
    ("NPCHit33", 3, 33),
    ("NPCHit34", 3, 34),
    ("NPCHit35", 3, 35),
    ("NPCHit36", 3, 36),
    ("NPCHit37", 3, 37),
    ("NPCHit38", 3, 38),
    ("NPCHit39", 3, 39),
    ("NPCHit40", 3, 40),
    ("NPCHit41", 3, 41),
    ("NPCHit42", 3, 42),
    ("NPCHit43", 3, 43),
    ("NPCHit44", 3, 44),
    ("NPCHit45", 3, 45),
    ("NPCHit46", 3, 46),
    ("NPCHit47", 3, 47),
    ("NPCHit48", 3, 48),
    ("NPCHit49", 3, 49),
    ("NPCHit50", 3, 50),
    ("NPCHit51", 3, 51),
    ("NPCHit52", 3, 52),
    ("NPCHit53", 3, 53),
    ("NPCHit54", 3, 54),
    ("NPCHit55", 3, 55),
    ("NPCHit56", 3, 56),
    ("NPCHit57", 3, 57),
    ("NPCHit58", 3, 58),
    ("NPCDeath1", 4, 1),
    ("NPCDeath2", 4, 2),
    ("NPCDeath3", 4, 3),
    ("NPCDeath4", 4, 4),
    ("NPCDeath5", 4, 5),
    ("NPCDeath6", 4, 6),
    ("NPCDeath7", 4, 7),
    ("NPCDeath8", 4, 8),
    ("NPCDeath9", 4, 9),
    ("NPCDeath10", 4, 10),
    ("NPCDeath11", 4, 11),
    ("NPCDeath12", 4, 12),
    ("NPCDeath13", 4, 13),
    ("NPCDeath14", 4, 14),
    ("NPCDeath15", 4, 15),
    ("NPCDeath16", 4, 16),
    ("NPCDeath17", 4, 17),
    ("NPCDeath18", 4, 18),
    ("NPCDeath19", 4, 19),
    ("NPCDeath20", 4, 20),
    ("NPCDeath21", 4, 21),
    ("NPCDeath22", 4, 22),
    ("NPCDeath23", 4, 23),
    ("NPCDeath24", 4, 24),
    ("NPCDeath25", 4, 25),
    ("NPCDeath26", 4, 26),
    ("NPCDeath27", 4, 27),
    ("NPCDeath28", 4, 28),
    ("NPCDeath29", 4, 29),
    ("NPCDeath30", 4, 30),
    ("NPCDeath31", 4, 31),
    ("NPCDeath32", 4, 32),
    ("NPCDeath33", 4, 33),
    ("NPCDeath34", 4, 34),
    ("NPCDeath35", 4, 35),
    ("NPCDeath36", 4, 36),
    ("NPCDeath37", 4, 37),
    ("NPCDeath38", 4, 38),
    ("NPCDeath39", 4, 39),
    ("NPCDeath40", 4, 40),
    ("NPCDeath41", 4, 41),
    ("NPCDeath42", 4, 42),
    ("NPCDeath43", 4, 43),
    ("NPCDeath44", 4, 44),
    ("NPCDeath45", 4, 45),
    ("NPCDeath46", 4, 46),
    ("NPCDeath47", 4, 47),
    ("NPCDeath48", 4, 48),
    ("NPCDeath49", 4, 49),
    ("NPCDeath50", 4, 50),
    ("NPCDeath51", 4, 51),
    ("NPCDeath52", 4, 52),
    ("NPCDeath53", 4, 53),
    ("NPCDeath54", 4, 54),
    ("NPCDeath55", 4, 55),
    ("NPCDeath56", 4, 56),
    ("NPCDeath57", 4, 57),
    ("NPCDeath58", 4, 58),
    ("NPCDeath59", 4, 59),
    ("NPCDeath60", 4, 60),
    ("NPCDeath61", 4, 61),
    ("NPCDeath62", 4, 62),
    ("NPCDeath63", 4, 63),
    ("NPCDeath64", 4, 64),
    ("NPCDeath65", 4, 65),
    ("NPCDeath66", 4, 66),
    ("NPCDeath67", 4, 67),
    ("NPCDeath68", 4, 68),
    ("Item1", 2, 1),
    ("Item2", 2, 2),
    ("Item3", 2, 3),
    ("Item4", 2, 4),
    ("Item5", 2, 5),
    ("Item6", 2, 6),
    ("Item7", 2, 7),
    ("Item8", 2, 8),
    ("Item9", 2, 9),
    ("Item10", 2, 10),
    ("Item11", 2, 11),
    ("Item12", 2, 12),
    ("Item13", 2, 13),
    ("Item14", 2, 14),
    ("Item15", 2, 15),
    ("Item16", 2, 16),
    ("Item17", 2, 17),
    ("Item18", 2, 18),
    ("Item19", 2, 19),
    ("Item20", 2, 20),
    ("Item21", 2, 21),
    ("Item22", 2, 22),
    ("Item23", 2, 23),
    ("Item24", 2, 24),
    ("Item25", 2, 25),
    ("Item26", 2, 26),
    ("Item27", 2, 27),
    ("Item28", 2, 28),
    ("Item29", 2, 29),
    ("Item30", 2, 30),
    ("Item31", 2, 31),
    ("Item32", 2, 32),
    ("Item33", 2, 33),
    ("Item34", 2, 34),
    ("Item35", 2, 35),
    ("Item36", 2, 36),
    ("Item37", 2, 37),
    ("Item38", 2, 38),
    ("Item39", 2, 39),
    ("Item40", 2, 40),
    ("Item41", 2, 41),
    ("Item42", 2, 42),
    ("Item43", 2, 43),
    ("Item44", 2, 44),
    ("Item45", 2, 45),
    ("Item46", 2, 46),
    ("Item47", 2, 47),
    ("Item48", 2, 48),
    ("Item49", 2, 49),
    ("Item50", 2, 50),
    ("Item51", 2, 51),
    ("Item52", 2, 52),
    ("Item53", 2, 53),
    ("Item54", 2, 54),
    ("Item55", 2, 55),
    ("Item56", 2, 56),
    ("Item57", 2, 57),
    ("Item58", 2, 58),
    ("Item59", 2, 59),
    ("Item60", 2, 60),
    ("Item61", 2, 61),
    ("Item62", 2, 62),
    ("Item63", 2, 63),
    ("Item64", 2, 64),
    ("Item65", 2, 65),
    ("Item66", 2, 66),
    ("Item67", 2, 67),
    ("Item68", 2, 68),
    ("Item69", 2, 69),
    ("Item70", 2, 70),
    ("Item71", 2, 71),
    ("Item72", 2, 72),
    ("Item73", 2, 73),
    ("Item74", 2, 74),
    ("Item75", 2, 75),
    ("Item76", 2, 76),
    ("Item77", 2, 77),
    ("Item78", 2, 78),
    ("Item79", 2, 79),
    ("Item80", 2, 80),
    ("Item81", 2, 81),
    ("Item82", 2, 82),
    ("Item83", 2, 83),
    ("Item84", 2, 84),
    ("Item85", 2, 85),
    ("Item86", 2, 86),
    ("Item87", 2, 87),
    ("Item88", 2, 88),
    ("Item89", 2, 89),
    ("Item90", 2, 90),
    ("Item91", 2, 91),
    ("Item92", 2, 92),
    ("Item93", 2, 93),
    ("Item94", 2, 94),
    ("Item95", 2, 95),
    ("Item96", 2, 96),
    ("Item97", 2, 97),
    ("Item98", 2, 98),
    ("Item99", 2, 99),
    ("Item100", 2, 100),
    ("Item101", 2, 101),
    ("Item102", 2, 102),
    ("Item103", 2, 103),
    ("Item104", 2, 104),
    ("Item105", 2, 105),
    ("Item106", 2, 106),
    ("Item107", 2, 107),
    ("Item108", 2, 108),
    ("Item109", 2, 109),
    ("Item110", 2, 110),
    ("Item111", 2, 111),
    ("Item112", 2, 112),
    ("Item113", 2, 113),
    ("Item113_Quiet", 2, 113),
    ("Item114", 2, 114),
    ("Item115", 2, 115),
    ("Item116", 2, 116),
    ("Item117", 2, 117),
    ("Item118", 2, 118),
    ("Item119", 2, 119),
    ("Item120", 2, 120),
    ("Item121", 2, 121),
    ("Item122", 2, 122),
    ("Item123", 2, 123),
    ("Item124", 2, 124),
    ("Item125", 2, 125),
    ("Item126", 2, 126),
    ("Item127", 2, 127),
    ("Item128", 2, 128),
    ("Item129", 2, 129),
    ("Item130", 2, 130),
    ("Item131", 2, 131),
    ("Item132", 2, 132),
    ("Item133", 2, 133),
    ("Item134", 2, 134),
    ("Item135", 2, 135),
    ("Item136", 2, 136),
    ("Item137", 2, 137),
    ("Item138", 2, 138),
    ("Item139", 2, 139),
    ("Item140", 2, 140),
    ("Item141", 2, 141),
    ("Item142", 2, 142),
    ("Item143", 2, 143),
    ("Item144", 2, 144),
    ("Item145", 2, 145),
    ("Item146", 2, 146),
    ("Item147", 2, 147),
    ("Item148", 2, 148),
    ("Item149", 2, 149),
    ("Item150", 2, 150),
    ("Item151", 2, 151),
    ("Item152", 2, 152),
    ("Item153", 2, 153),
    ("Item154", 2, 154),
    ("Item155", 2, 155),
    ("Item156", 2, 156),
    ("Item157", 2, 157),
    ("Item158", 2, 158),
    ("Item159", 2, 159),
    ("Item160", 2, 160),
    ("Item161", 2, 161),
    ("Item162", 2, 162),
    ("Item163", 2, 163),
    ("Item164", 2, 164),
    ("Item165", 2, 165),
    ("Item166", 2, 166),
    ("Item167", 2, 167),
    ("Item168", 2, 168),
    ("Item169", 2, 169),
    ("Item170", 2, 170),
    ("Item171", 2, 171),
    ("Item172", 2, 172),
    ("Item173", 2, 173),
    ("Item174", 2, 174),
    ("Item175", 2, 175),
    ("Item176", 2, 176),
    ("Item177", 2, 177),
    ("Item178", 2, 178),
    ("Item179", 2, 179),
    ("Item180", 2, 180),
    ("Item181", 2, 181),
    ("Item182", 2, 182),
    ("Item183", 2, 183),
    ("Item184", 2, 184),
    ("Item185", 2, 185),
    ("Item186", 2, 186),
    ("Item187", 2, 187),
    ("Item188", 2, 188),
    ("Item189", 2, 189),
    ("Item190", 2, 190),
    ("Item191", 2, 191),
    ("Item192", 2, 192),
    ("Item193", 2, 193),
    ("Item194", 2, 194),
    ("Item195", 2, 195),
    ("Item196", 2, 196),
    ("Item197", 2, 197),
    ("Item198", 2, 198),
    ("Item199", 2, 199),
    ("MysticBloom", 2, 60),
    ("GlacierFang_Muzzle", 2, 201),
    ("Unused", 2, 202),
    ("ArcSurge", 2, 203),
    ("LightningStrikeHit", 2, 204),
    ("StackableItem8ForRubyStaff", 2, 205),
    ("PyroclasticStone", 2, 206),
    ("ArmletOfRuin", 2, 207),
    ("Unused2", 2, 208),
    ("Unused3", 2, 209),
    ("GlacierFang_Charging", 2, 210),
    ("DD2_GoblinBomb", 2, 14),
    ("PlayerHurt1", 1, 1),
    ("PlayerHurt2", 20, 1),
    ("FoxparksFlame", 2, 34),
    ("LeafBlower", 2, 34),
    ("BellHurt", 2, 35),
];

/// `SoundID.NPCDeathCount` (`SoundID.cs:414`): 69 - the NPC-death style
/// count the case-4 player sizes its playing-guard arrays with
/// (`LegacySoundPlayer`'s `SoundInstanceNpcKilled` slots, `LegacySoundPlayer.cs:80`).
pub const NPC_DEATH_COUNT: i32 = 69;

/// `SoundID.ItemSoundCount` (`SoundID.cs:838`): 211 - the item-sound style
/// count (the case-2 player's `SoundInstanceItem` array bound,
/// `LegacySoundPlayer.cs:72`).
pub const ITEM_SOUND_COUNT: i32 = 211;

/// `ArmorIDs.Head` — `(head_id, const name)` verbatim.
pub const ARMOR_HEAD: &[(i32, &str)] = &[
    (0, "FamiliarWig"),
    (1, "CopperHelmet"),
    (2, "IronHelmet"),
    (3, "SilverHelmet"),
    (4, "GoldHelmet"),
    (5, "ShadowHelmet"),
    (6, "MeteorHelmet"),
    (7, "NecroHelmet"),
    (8, "JungleHat"),
    (9, "MoltenHelmet"),
    (10, "Goggles"),
    (11, "MiningHelmet"),
    (12, "Sunglasses"),
    (13, "EmptyBucket"),
    (14, "WizardHat"),
    (15, "TopHat"),
    (16, "SummerHat"),
    (17, "BunnyHood"),
    (18, "PlumbersHat"),
    (19, "HerosHat"),
    (20, "FishBowl"),
    (21, "ArchaeologistsHat"),
    (22, "NinjaHood"),
    (23, "Unused"),
    (24, "RedHat"),
    (25, "RobotHat"),
    (26, "GoldCrown"),
    (27, "DivingHelmet"),
    (28, "MimeMask"),
    (29, "CobaltHat"),
    (30, "CobaltHelmet"),
    (31, "CobaltMask"),
    (32, "MythrilHood"),
    (33, "MythrilHelmet"),
    (34, "MythrilHat"),
    (35, "AdamantiteHeadgear"),
    (36, "AdamantiteHelmet"),
    (37, "AdamantiteMask"),
    (38, "Werewolf"),
    (39, "Merman"),
    (40, "ClownHat"),
    (41, "HallowedHelmet"),
    (42, "HallowedHeadgear"),
    (43, "HallowedMask"),
    (44, "SantaHat"),
    (45, "RedsHelmet"),
    (46, "FrostHelmet"),
    (47, "TinHelmet"),
    (48, "LeadHelmet"),
    (49, "TungstenHelmet"),
    (50, "PlatinumHelmet"),
    (51, "PlatinumCrown"),
    (52, "WoodHelmet"),
    (53, "EbonwoodHelmet"),
    (54, "RichMahoganyHelmet"),
    (55, "PearlwoodHelmet"),
    (56, "RuneHat"),
    (57, "CrimsonHelmet"),
    (58, "EskimoHood"),
    (59, "SteampunkHat"),
    (60, "BeeHat"),
    (61, "PharaohsMask"),
    (62, "Tiara"),
    (63, "GreenCap"),
    (64, "MushroomCap"),
    (65, "TamOShanter"),
    (66, "MummyMask"),
    (67, "CowboyHat"),
    (68, "PirateHat"),
    (69, "VikingHelmet"),
    (70, "CactusHelmet"),
    (71, "ShadewoodHelmet"),
    (72, "AncientIronHelmet"),
    (73, "AncientGoldHelmet"),
    (74, "AncientShadowHelmet"),
    (75, "AncientNecroHelmet"),
    (76, "AncientCobaltHelmet"),
    (77, "PinkEskimoHood"),
    (78, "ChlorophyteMask"),
    (79, "ChlorophyteHelmet"),
    (80, "ChlorophyteHeadgear"),
    (81, "RainHat"),
    (82, "TikiMask"),
    (83, "PalladiumMask"),
    (84, "PalladiumHelmet"),
    (85, "PalladiumHeadgear"),
    (86, "OrichalcumMask"),
    (87, "OrichalcumHelmet"),
    (88, "OrichalcumHeadgear"),
    (89, "TitaniumMask"),
    (90, "TitaniumHelmet"),
    (91, "TitaniumHeadgear"),
    (92, "UmbrellaHat"),
    (93, "Skull"),
    (94, "BallaHat"),
    (95, "GangstaHat"),
    (96, "SailorHat"),
    (97, "EyePatch"),
    (98, "SkeletronMask"),
    (99, "TurtleHelmet"),
    (100, "Beanie"),
    (101, "SpectreHood"),
    (102, "SWATHelmet"),
    (103, "ShroomiteHeadgear"),
    (104, "ShroomiteMask"),
    (105, "ShroomiteHelmet"),
    (106, "CenxsTiara"),
    (107, "CrownosMask"),
    (108, "WillsHelmet"),
    (109, "JimsHelmet"),
    (110, "AaronsHelmet"),
    (111, "DTownsHelmet"),
    (112, "PumpkinHelmet"),
    (113, "NurseHat"),
    (114, "WizardsHat"),
    (115, "GuyFawkesMask"),
    (116, "SteampunkGoggles"),
    (117, "CyborgHelmet"),
    (118, "CreeperMask"),
    (119, "CatMask"),
    (120, "GhostMask"),
    (121, "PumpkinMask"),
    (122, "RobotMask"),
    (123, "UnicornMask"),
    (124, "VampireMask"),
    (125, "WitchHat"),
    (126, "LeprechaunHat"),
    (127, "PrincessHat"),
    (128, "BrideofFrankensteinMask"),
    (129, "KarateTortoiseMask"),
    (130, "ScarecrowHat"),
    (131, "ReaperHood"),
    (132, "FoxMask"),
    (133, "CatEars"),
    (134, "SpookyHelmet"),
    (135, "SpaceCreatureMask"),
    (136, "WolfMask"),
    (137, "JackOLanternMask"),
    (138, "GiantBow"),
    (139, "ReindeerAntlers"),
    (140, "MrsClausHat"),
    (141, "TreeMask"),
    (142, "ParkaHood"),
    (143, "SnowHat"),
    (144, "ElfHat"),
    (145, "Fez"),
    (146, "BrainofCthulhuMask"),
    (147, "WallofFleshMask"),
    (148, "TwinMask"),
    (149, "SkeletronPrimeMask"),
    (150, "QueenBeeMask"),
    (151, "PlanteraMask"),
    (152, "GolemMask"),
    (153, "EaterofWorldsMask"),
    (154, "EyeofCthulhuMask"),
    (155, "DestroyerMask"),
    (156, "SpectreMask"),
    (157, "BeetleHelmet"),
    (158, "PeddlersHat"),
    (159, "MagicHat"),
    (160, "BeeHeadgear"),
    (161, "AnglerHat"),
    (162, "SpiderMask"),
    (163, "SeashellHairpin"),
    (164, "KingSlimeMask"),
    (165, "FishCostumeMask"),
    (166, "BorealWoodHelmet"),
    (167, "PalmWoodHelmet"),
    (168, "DukeFishronMask"),
    (169, "VortexHelmet"),
    (170, "NebulaHelmet"),
    (171, "SolarFlareHelmet"),
    (172, "MoonMask"),
    (173, "SunMask"),
    (174, "MartianCostumeMask"),
    (175, "MartianUniformHelmet"),
    (176, "SolarCultistHood"),
    (177, "LunarCultistHood"),
    (178, "HiTekSunglasses"),
    (179, "NightVisionHelmet"),
    (180, "GladiatorHelmet"),
    (181, "LazuresValkyrieCirclet"),
    (182, "TaxCollectorsHat"),
    (183, "DyeTradersTurban"),
    (184, "BuccaneerBandana"),
    (185, "ObsidianOutlawHat"),
    (186, "AncientCultistMask"),
    (187, "MoonLordMask"),
    (188, "FossilHelmet"),
    (189, "StardustHelmet"),
    (190, "WeddingVeil"),
    (191, "Yoraiz0rsRecoloredGoggles"),
    (192, "SkiphssMask"),
    (193, "LokisHelmet"),
    (194, "EngineeringHelmet"),
    (195, "PartyHat"),
    (196, "SillySunflowerPetals"),
    (197, "PedguinsHood"),
    (198, "_0x33sAviators"),
    (199, "AncientArmor"),
    (200, "AncientBattleArmor"),
    (201, "LamiaMale"),
    (202, "LamiaFemale"),
    (203, "ApprenticeHat"),
    (204, "SquireGreatHelm"),
    (205, "HuntressWig"),
    (206, "MonkBrows"),
    (207, "MaskBetsy"),
    (208, "MaskDarkMage"),
    (209, "MaskOgre"),
    (210, "ValhallaKnight"),
    (211, "ApprenticeDark"),
    (212, "RedRidingHuntress"),
    (213, "ShinobiInfiltrator"),
    (214, "ArkhalisHat"),
    (215, "LeinforsHat"),
    (216, "UltraBrightHelmet"),
    (217, "Maid"),
    (218, "MaidAlt"),
    (219, "GolfHat"),
    (220, "GolfVisor"),
    (221, "GoldGoldfishBowl"),
    (222, "StarPrincessCrown"),
    (223, "DemonHorns"),
    (224, "BunnyEars"),
    (225, "DevilHorns"),
    (226, "Fedora"),
    (227, "ChefHat"),
    (228, "StarHairpin"),
    (229, "HeartHairpin"),
    (230, "SuperHeroMask"),
    (231, "UndertakerHat"),
    (232, "PrettyPinkRibbon"),
    (233, "FuneralHat"),
    (234, "VictorianGothHat"),
    (235, "GhostarSkullPin"),
    (236, "DrManFlyMask"),
    (237, "ButcherMask"),
    (238, "SafemanSunHair"),
    (239, "FoodBarbarianHelm"),
    (240, "GroxTheGreatHelm"),
    (241, "RockGolemHead"),
    (242, "DogEars"),
    (243, "FoxEars"),
    (244, "LizardEars"),
    (245, "PandaEars"),
    (246, "DogEarsBack"),
    (247, "FoxEarsBack"),
    (248, "LizardEarsBack"),
    (249, "PandaEarsBack"),
    (250, "MushroomHat"),
    (251, "FairyQueenMask"),
    (252, "CatEarsBack"),
    (253, "BunnyEarsBack"),
    (254, "HallowedHood"),
    (255, "AncientHallowedMask"),
    (256, "AncientHallowedHelmet"),
    (257, "AncientHallowedHeadgear"),
    (258, "AncientHallowedHood"),
    (259, "RabbitOrder"),
    (260, "QueenSlimeMask"),
    (261, "CrystalNinjaHelmet"),
    (262, "GraduationCapBlue"),
    (263, "GraduationCapMaroon"),
    (264, "GraduationCapBlack"),
    (265, "BadgersHat"),
    (266, "PlaguebringerHelmet"),
    (267, "RoninHat"),
    (268, "TimelessTravelerHood"),
    (269, "FloretProtectorHelmet"),
    (270, "CapricornMask"),
    (271, "TVHeadMask"),
    (272, "RoyalTiara"),
    (273, "GarlandHat"),
    (274, "VulkelfEars"),
    (275, "Eyebrella"),
    (276, "DeerclopsMask"),
    (277, "GoblorcEars"),
    (278, "AshWoodHelmet"),
    (279, "JimsCap"),
    (280, "DizzyHat"),
    (281, "LincolnsHood"),
    (282, "DeadCellsBeheadedHead"),
    (283, "ChlorophyteVisor"),
    (284, "ChickenBonesHead"),
    (285, "UpgradedMiningHead"),
    (286, "UpgradedFishingHead"),
    (287, "ChippysHead"),
    (288, "HeroicisHead"),
    (289, "HallowedCrown"),
    (290, "LilacDuskHead"),
    (291, "KazzymodusHood"),
    (292, "LunasHead"),
];

/// `ArmorIDs.Head.Count` (`ArmorIDs.cs`): 293.
pub const ARMOR_HEAD_COUNT: i32 = 293;

/// `ArmorIDs.Body` — `(body_id, const name)` verbatim.
pub const ARMOR_BODY: &[(i32, &str)] = &[
    (0, "FamiliarShirt"),
    (1, "CopperChainmail"),
    (2, "IronChainmail"),
    (3, "SilverChainmail"),
    (4, "GoldChainmail"),
    (5, "ShadowScalemail"),
    (6, "MeteorSuit"),
    (7, "NecroBreastplate"),
    (8, "JungleShirt"),
    (9, "MoltenBreastplate"),
    (10, "TuxedoShirt"),
    (11, "PlumbersShirt"),
    (12, "HerosShirt"),
    (13, "ArchaeologistsJacket"),
    (14, "NinjaShirt"),
    (15, "Robe"),
    (16, "TheDoctorsShirt"),
    (17, "CobaltBreastplate"),
    (18, "MythrilChainmail"),
    (19, "AdamantiteBreastplate"),
    (20, "MiningShirt"),
    (21, "Werewolf"),
    (22, "Merman"),
    (23, "ClownShirt"),
    (24, "HallowedPlateMail"),
    (25, "SantaShirt"),
    (26, "RedsBreastplate"),
    (27, "FrostBreastplate"),
    (28, "TinChainmail"),
    (29, "LeadChainmail"),
    (30, "TungstenChainmail"),
    (31, "PlatinumChainmail"),
    (32, "WoodBreastplate"),
    (33, "EbonwoodBreastplate"),
    (34, "RichMahoganyBreastplate"),
    (35, "PearlwoodBreastplate"),
    (36, "RuneRobe"),
    (37, "CrimsonScalemail"),
    (38, "EskimoCoat"),
    (39, "SteampunkShirt"),
    (40, "BeeShirt"),
    (41, "PrincessCostume"),
    (42, "PharaohsRobe"),
    (43, "MummyShirt"),
    (44, "CowboyJacket"),
    (45, "PirateShirt"),
    (46, "CactusBreastplate"),
    (47, "ShadewoodBreastplate"),
    (48, "AncientShadowScalemail"),
    (49, "AncientCobaltBreastplate"),
    (50, "PinkEskimoCoat"),
    (51, "ChlorophytePlateMail"),
    (52, "RainCoat"),
    (53, "TikiShirt"),
    (54, "PalladiumBreastplate"),
    (55, "OrichalcumBreastplate"),
    (56, "TitaniumBreastplate"),
    (57, "SailorShirt"),
    (58, "AmethystRobe"),
    (59, "TopazRobe"),
    (60, "SapphireRobe"),
    (61, "EmeraldRobe"),
    (62, "RubyRobe"),
    (63, "DiamondRobe"),
    (64, "WhiteTuxedoShirt"),
    (65, "TurtleScaleMail"),
    (66, "SpectreRobe"),
    (67, "ShroomiteBreastplate"),
    (68, "CenxsBreastplate"),
    (69, "CrownosBreastplate"),
    (70, "WillsBreastplate"),
    (71, "JimsBreastplate"),
    (72, "AaronsBreastplate"),
    (73, "DTownsBreastplate"),
    (74, "CenxsDress"),
    (75, "PumpkinBreastplate"),
    (76, "NurseShirt"),
    (77, "DyeTraderRobe"),
    (78, "CyborgShirt"),
    (79, "CreeperShirt"),
    (80, "CatShirt"),
    (81, "GhostShirt"),
    (82, "PumpkinShirt"),
    (83, "RobotShirt"),
    (84, "UnicornShirt"),
    (85, "VampireShirt"),
    (86, "LeprechaunShirt"),
    (87, "PixieShirt"),
    (88, "PrincessDress"),
    (89, "WitchDress"),
    (90, "BrideofFrankensteinDress"),
    (91, "KarateTortoiseShirt"),
    (92, "ScarecrowShirt"),
    (93, "ReaperRobe"),
    (94, "FoxShirt"),
    (95, "SpookyBreastplate"),
    (96, "SpaceCreatureShirt"),
    (97, "WolfShirt"),
    (98, "TreasureHunterShirt"),
    (99, "DryadCoverings"),
    (100, "MrsClausShirt"),
    (101, "TreeShirt"),
    (102, "ParkaCoat"),
    (103, "UglySweater"),
    (104, "ElfShirt"),
    (105, "BeetleScaleMail"),
    (106, "BeetleShell"),
    (165, "Gi"),
    (166, "Kimono"),
    (167, "GypsyRobe"),
    (168, "BeeBreastplate"),
    (169, "AnglerVest"),
    (170, "SpiderBreastplate"),
    (171, "MermaidAdornment"),
    (172, "FishCostumeShirt"),
    (173, "BorealWoodBreastplate"),
    (174, "PalmWoodBreastplate"),
    (175, "VortexBreastplate"),
    (176, "NebulaBreastplate"),
    (177, "SolarFlareBreastplate"),
    (178, "MartianCostumeShirt"),
    (179, "MartianUniformTorso"),
    (180, "SolarCultistRobe"),
    (181, "LunarCultistRobe"),
    (182, "GladiatorBreastplate"),
    (183, "LazuresValkyrieCloak"),
    (184, "TaxCollectorsSuit"),
    (185, "ClothiersJacket"),
    (186, "BuccaneerTunic"),
    (187, "ObsidianLongcoat"),
    (188, "FallenTuxedoShirt"),
    (189, "FossilPlate"),
    (190, "StardustPlate"),
    (191, "WeddingDress"),
    (192, "Yoraiz0rsUniform"),
    (193, "SkiphssSkin"),
    (194, "LokisBreastplate"),
    (195, "SillySunflowerTops"),
    (196, "PedguinsJacket"),
    (197, "AncientArmor"),
    (198, "AncientBattleArmor"),
    (199, "Lamia"),
    (200, "ApprenticeRobe"),
    (201, "SquirePlating"),
    (202, "HuntressJerkin"),
    (203, "MonkShirt"),
    (204, "ValhallaKnight"),
    (205, "ApprenticeDark"),
    (206, "RedRidingHuntress"),
    (207, "ShinobiInfiltrator"),
    (208, "ArkhalisShirt"),
    (209, "LeinforsShirt"),
    (210, "Maid"),
    (211, "MaidAlt"),
    (212, "Golf"),
    (213, "AmberRobe"),
    (214, "GameMasterShirt"),
    (215, "StarPrincessDress"),
    (216, "ChefOutfit"),
    (217, "SuperHeroCostume"),
    (218, "PrettyPinkDress"),
    (219, "UndertakerCoat"),
    (220, "FuneralCoat"),
    (221, "VictorianGothDress"),
    (222, "GhostarShirt"),
    (223, "DrManFlyLabCoat"),
    (224, "ButcherApron"),
    (225, "SafemanSunDress"),
    (226, "FoodBarbarianArmor"),
    (227, "GroxTheGreatArmor"),
    (228, "MushroomVest"),
    (229, "AncientHallowedPlateMail"),
    (230, "CrystalNinjaChestplate"),
    (231, "GraduationGownBlue"),
    (232, "GraduationGownMaroon"),
    (233, "GraduationGownBlack"),
    (234, "DeadMansSweater"),
    (235, "PlaguebringerChestplate"),
    (236, "RoninShirt"),
    (237, "TimelessTravelerRobe"),
    (238, "FloretProtectorChestplate"),
    (239, "CapricornChestplate"),
    (240, "TVHeadSuit"),
    (241, "FlinxFurCoat"),
    (242, "RoyalDressTop"),
    (243, "PrinceUniform"),
    (244, "WilsonShirt"),
    (245, "WillowShirt"),
    (246, "AshWoodBreastplate"),
    (247, "LincolnsHoodie"),
    (248, "DeadCellsBeheadedBody"),
    (249, "MoonLordBody"),
    (250, "ChickenBonesBody"),
    (251, "ChickenBonesRobe"),
    (252, "UpgradedMiningBody"),
    (253, "UpgradedFishingBody"),
    (254, "ChippysBody"),
    (255, "BlueBikiniBody"),
    (256, "RedSwimsuitBody"),
    (257, "HeroicisBody"),
    (258, "LilacDuskBody"),
    (259, "KazzymodusChestpiece"),
    (260, "PalworldPalMetalArmorBody"),
    (261, "LunasBody"),
];

/// `ArmorIDs.Body.Count` (`ArmorIDs.cs`): 262.
pub const ARMOR_BODY_COUNT: i32 = 262;

/// `ArmorIDs.Legs` — `(legs_id, const name)` verbatim.
pub const ARMOR_LEGS: &[(i32, &str)] = &[
    (0, "FamiliarPants"),
    (1, "CopperGreaves"),
    (2, "IronGreaves"),
    (3, "SilverGreaves"),
    (4, "GoldGreaves"),
    (5, "ShadowGreaves"),
    (6, "MeteorLeggings"),
    (7, "NecroGreaves"),
    (8, "JunglePants"),
    (9, "MoltenGreaves"),
    (10, "TuxedoPants"),
    (11, "PlumbersPants"),
    (12, "HerosPants"),
    (13, "ArchaeologistsPants"),
    (14, "NinjaPants"),
    (15, "TheDoctorsPants"),
    (16, "CobaltLeggings"),
    (17, "MythrilGreaves"),
    (18, "AdamantiteLeggings"),
    (19, "MiningPants"),
    (20, "Werewolf"),
    (21, "Merman"),
    (22, "ClownPants"),
    (23, "HallowedGreaves"),
    (24, "SantaPants"),
    (25, "RedsLeggings"),
    (26, "FrostLeggings"),
    (27, "TinGreaves"),
    (28, "LeadGreaves"),
    (29, "TungstenGreaves"),
    (30, "PlatinumGreaves"),
    (31, "WoodGreaves"),
    (32, "EbonwoodGreaves"),
    (33, "RichMahoganyGreaves"),
    (34, "PearlwoodGreaves"),
    (35, "CrimsonGreaves"),
    (36, "EskimoPants"),
    (37, "SteampunkPants"),
    (38, "BeePants"),
    (39, "MummyPants"),
    (40, "CowboyPants"),
    (41, "PiratePants"),
    (42, "CactusLeggings"),
    (43, "ShadewoodGreaves"),
    (44, "AncientShadowGreaves"),
    (45, "AncientCobaltLeggings"),
    (46, "PinkEskimoPants"),
    (47, "ChlorophyteGreaves"),
    (48, "TikiPants"),
    (49, "PalladiumLeggings"),
    (50, "OrichalcumLeggings"),
    (51, "TitaniumLeggings"),
    (52, "SailorPants"),
    (53, "WhiteTuxedoPants"),
    (54, "TurtleLeggings"),
    (55, "SpectrePants"),
    (56, "ShroomiteLeggings"),
    (57, "CenxsLeggings"),
    (58, "CrownosLeggings"),
    (59, "WillsLeggings"),
    (60, "JimsLeggings"),
    (61, "AaronsLeggings"),
    (62, "DTownsLeggings"),
    (63, "CenxsDressPants"),
    (64, "PumpkinLeggings"),
    (65, "NursePants"),
    (66, "CyborgPants"),
    (67, "CreeperPants"),
    (68, "CatPants"),
    (69, "PumpkinPants"),
    (70, "RobotPants"),
    (71, "UnicornPants"),
    (72, "VampirePants"),
    (73, "LeprechaunPants"),
    (74, "PixiePants"),
    (75, "WitchBoots"),
    (76, "KarateTortoisePants"),
    (77, "ScarecrowPants"),
    (78, "FoxPants"),
    (79, "SpookyLeggings"),
    (80, "SpaceCreaturePants"),
    (81, "WolfPants"),
    (82, "TreasureHunterPants"),
    (83, "DryadLoincloth"),
    (84, "MrsClausHeels"),
    (85, "TreeTrunks"),
    (86, "ParkaPants"),
    (87, "ElfPants"),
    (98, "BeetleLeggings"),
    (99, "GiFemaleExtension"),
    (101, "GypsyRobeMaleExtension"),
    (102, "GypsyRobeFemaleExtension"),
    (103, "BeeGreaves"),
    (104, "AnglerPants"),
    (105, "SpiderGreaves"),
    (106, "MermaidTail"),
    (107, "FishCostumeFinskirt"),
    (108, "BorealWoodGreaves"),
    (109, "PalmWoodGreaves"),
    (110, "VortexLeggings"),
    (111, "NebulaLeggings"),
    (112, "SolarFlareLeggings"),
    (113, "MartianCostumePants"),
    (114, "MartianUniformPants"),
    (118, "GiMaleExtension"),
    (122, "GladiatorLeggings"),
    (124, "TaxCollectorsPants"),
    (125, "ClothiersPants"),
    (126, "BuccaneerPantaloons"),
    (127, "ObsidianPants"),
    (128, "FallenTuxedoPants"),
    (129, "FossilGreaves"),
    (130, "StardustLeggings"),
    (132, "Yoraiz0rsSkirt"),
    (133, "SkiphssBearButt"),
    (134, "LokisGreaves"),
    (138, "SillySunflowerBottoms"),
    (139, "PedguinsTrousers"),
    (140, "DjinnsCurse"),
    (141, "AncientArmor"),
    (142, "AncientBattleArmor"),
    (143, "Lamia"),
    (144, "ApprenticeTrousers"),
    (145, "SquireGreaves"),
    (146, "HuntressPantsMale"),
    (147, "HuntressPantsFemale"),
    (148, "MonkPants"),
    (149, "ApprenticeRobeExtension"),
    (150, "SquirePlatingExtension"),
    (151, "HuntressJerkinExtension"),
    (152, "ValhallaKnight"),
    (153, "ApprenticeDark"),
    (154, "RedRidingHuntress"),
    (155, "RedRidingHuntress_Male"),
    (156, "ShinobiInfiltrator"),
    (157, "ArkhalisPants_Male"),
    (158, "ArkhalisPants_Female"),
    (159, "LeinforsPants"),
    (160, "LeinforsPantsCoat"),
    (161, "ShinobiInfiltratorBodyExtension"),
    (162, "ForbiddenArmorBodyExtension"),
    (163, "GladiatorBreastplateBodyExtension"),
    (164, "BeeBreastplateBodyExtension"),
    (165, "ReaperRobe"),
    (166, "BrideOfFrankensteinDress"),
    (167, "WitchDress"),
    (168, "PrincessDress"),
    (169, "GhostShirt"),
    (170, "DTownBreastplateBodyExtension"),
    (171, "RaincoatMaleBodyExtension"),
    (172, "RaincoatFemaleBodyExtension"),
    (173, "ObsidianLongcoatBodyExtension"),
    (174, "ApprenticeDarkBodyExtension"),
    (175, "TikiShirtBodyExtensionMale"),
    (176, "TikiShirtBodyExtensionFemale"),
    (177, "MaidBodyExtensionFemale"),
    (178, "MaidBodyExtensionMale"),
    (179, "MaidFemale"),
    (180, "MaidMale"),
    (181, "MaidAltBodyExtensionFemale"),
    (182, "MaidAltBodyExtensionMale"),
    (183, "MaidAltFemale"),
    (184, "MaidAltMale"),
    (185, "Golf"),
    (186, "WitchDressBodyExtension"),
    (187, "AmberRobe"),
    (188, "GameMasterPants"),
    (189, "StarPrincessDress"),
    (190, "ChefPants"),
    (191, "SuperHeroTightsMale"),
    (192, "SuperHeroTightsFemale"),
    (193, "PrettyPinkDressPantsMale"),
    (194, "PrettyPinkDressPantsFemale"),
    (195, "PrettyPinkDressSkirt"),
    (196, "UndertakerCoat"),
    (197, "FuneralPantsMale"),
    (198, "FuneralPantsFemale"),
    (199, "VictorianGothDressExtension"),
    (200, "GhostarShirtExtensionFemale"),
    (201, "GhostarShirtExtensionMale"),
    (202, "GhostarLegsFemale"),
    (203, "GhostarLegsMale"),
    (204, "DrManFlyLabCoatLegs"),
    (205, "ButcherPants"),
    (206, "SafemanSunDressExtension"),
    (207, "SafemanDressLeggingsFemale"),
    (208, "SafemanDressLeggingsMale"),
    (209, "FoodBarbarianGreaves"),
    (210, "GroxTheGreatGreaves"),
    (211, "MushroomPants"),
    (212, "AncientHallowedGreaves"),
    (213, "CrystalNinjaLeggings"),
    (214, "GraduationGownBlueExtension"),
    (215, "GraduationGownMaroonExtension"),
    (216, "GraduationGownBlackExtension"),
    (217, "MoonLordLegs"),
    (218, "PlaguebringerGreaves"),
    (219, "RoninPantsMale"),
    (220, "RoninPantsFemale"),
    (221, "RoninShirtExtension"),
    (222, "TimelessTravelerBottom"),
    (223, "TimelessTravelerRobeExtension"),
    (224, "FloretProtectorLegs"),
    (225, "CapricornLegs"),
    (226, "CapricornTail"),
    (227, "TVHeadPants"),
    (228, "RoyalDressBottom"),
    (229, "FlinxFurCoatExtension"),
    (230, "PrincePants"),
    (231, "WilsonPants"),
    (232, "WillowSkirtMale"),
    (233, "WillowSkirtFemale"),
    (234, "AshWoodGreaves"),
    (235, "LincolnsPants"),
    (236, "DeadCellsBeheadedLegsMale"),
    (237, "ChickenBonesLegs"),
    (238, "ChickenBonesRobeExtension"),
    (239, "ChickenBonesRobeExtensionBack"),
    (240, "UpgradedMiningLegs"),
    (241, "UpgradedFishingLegs"),
    (242, "ChippysLegs"),
    (243, "BlueBikiniLegs"),
    (244, "RedSwimsuitExtension"),
    (245, "GreenSwimshorts"),
    (246, "GraySwimshorts"),
    (247, "HeroicisLegs"),
    (248, "DeadCellsBeheadedLegsFemale"),
    (249, "LilacDuskLegsMale"),
    (250, "LilacDuskLegsFemale"),
    (251, "KazzymodusLeggings"),
    (252, "PalworldPalMetalArmorLegs"),
    (253, "LunasLegs"),
];

/// `ArmorIDs.Legs.Count` (`ArmorIDs.cs`): 254.
pub const ARMOR_LEGS_COUNT: i32 = 254;

/// `ArmorIDs.HandOn` — `(handon_id, const name)` verbatim.
pub const ARMOR_HANDON: &[(i32, &str)] = &[
    (1, "ManaRegenerationBand"),
    (2, "BandofRegeneration"),
    (3, "BandofStarpower"),
    (4, "CharmofMyths"),
    (5, "FeralClaws"),
    (6, "FireGauntlet"),
    (7, "HandWarmer"),
    (8, "MagicCuffs"),
    (9, "MechanicalGlove"),
    (10, "PowerGlove"),
    (11, "MasterNinjaGear"),
    (11, "TigerClimbingGear"),
    (11, "ClimbingClaws"),
    (12, "Shackle"),
    (13, "SunStone"),
    (14, "MoonStone"),
    (15, "TitanGlove"),
    (16, "DiamondRing"),
    (17, "CelestialCuffs"),
    (18, "YoyoGlove"),
    (19, "HuntressBuckler"),
    (20, "BersekerGlove"),
    (21, "FrogWebbing"),
    (22, "BoneGlove"),
    (23, "HandOfCreation"),
    (24, "LavaCharm"),
    (25, "WickedClaws"),
    (26, "CatalystBand"),
    (27, "SilverBracer"),
    (28, "SnakeBand"),
    (29, "WickedArmlet"),
    (30, "OuroborosRing"),
    (31, "TwilightGrasp"),
    (32, "ArmletOfRuin"),
];

/// `ArmorIDs.HandOn.Count` (`ArmorIDs.cs`): 33.
pub const ARMOR_HANDON_COUNT: i32 = 33;

/// `ArmorIDs.HandOff` — `(handoff_id, const name)` verbatim.
pub const ARMOR_HANDOFF: &[(i32, &str)] = &[
    (1, "FireGauntlet"),
    (2, "HandWarmer"),
    (3, "MagicCuffs"),
    (4, "MechanicalGlove"),
    (5, "PowerGlove"),
    (6, "MasterNinjaGear"),
    (6, "TigerClimbingGear"),
    (6, "ClimbingClaws"),
    (7, "Shackle"),
    (8, "TitanGlove"),
    (9, "FeralClaws"),
    (10, "CelestialCuffs"),
    (11, "YoyoGlove"),
    (12, "BersekerGlove"),
    (13, "FrogWebbing"),
    (14, "BoneGlove"),
    (15, "HandOfCreation"),
    (16, "WickedClaws"),
    (17, "SilverBracer"),
    (18, "TwilightGrasp"),
];

/// `ArmorIDs.HandOff.Count` (`ArmorIDs.cs`): 19.
pub const ARMOR_HANDOFF_COUNT: i32 = 19;

/// `ArmorIDs.Back` — `(back_id, const name)` verbatim.
pub const ARMOR_BACK: &[(i32, &str)] = &[
    (1, "BeeCloak"),
    (2, "StarCloak"),
    (3, "CrimsonCloak"),
    (4, "MysteriousCape"),
    (5, "RedCape"),
    (6, "WinterCape"),
    (7, "MagicQuiver"),
    (8, "ArchitectGizmoPack"),
    (9, "HivePack"),
    (10, "AnglerTackleBag"),
    (11, "ApprenticeDark"),
    (12, "RedRidingHuntress"),
    (13, "ShinobiInfiltrator"),
    (14, "ManaCloak"),
    (15, "MoltenQuiver"),
    (16, "StalkersQuiver"),
    (17, "ClothiersJacket"),
    (18, "SpaceCreatureShirt"),
    (19, "FoxShirt"),
    (20, "VampireShirt"),
    (21, "CatShirt"),
    (22, "SuperHeroCostumeMale"),
    (23, "SuperHeroCostumeFemale"),
    (24, "HunterCloak"),
    (25, "DogTail"),
    (26, "FoxTail"),
    (27, "LizardTail"),
    (28, "BunnyTail"),
    (29, "HallowedCape"),
    (30, "PlaguebringerCloak"),
    (31, "RoninCloak"),
    (32, "FloretProtecterChestplate"),
    (33, "LavaproofTackleBag"),
    (34, "PrinceCape"),
    (35, "HandOfCreation"),
    (36, "ShimmerCloak"),
    (37, "ChickenBonesRobe"),
    (38, "ChippysWings"),
    (39, "LunasCloak"),
    (40, "PhoenixQuiver"),
    (41, "DruidicSerpentCloak"),
];

/// `ArmorIDs.Back.Count` (`ArmorIDs.cs`): 42.
pub const ARMOR_BACK_COUNT: i32 = 42;

/// `ArmorIDs.Front` — `(front_id, const name)` verbatim.
pub const ARMOR_FRONT: &[(i32, &str)] = &[
    (1, "CrimsonCloak"),
    (2, "MysteriousCape"),
    (3, "RedCape"),
    (4, "WinterCape"),
    (5, "ManaCloak"),
    (6, "TaxCollectorsSuit"),
    (7, "VampireShirt"),
    (8, "HunterCloak"),
    (9, "PlaguebringerCloak"),
    (10, "RoninCloak"),
    (11, "PrinceCape"),
    (12, "ShimmerCloak"),
    (13, "DeadCellsBeheadedBody"),
    (14, "ChickenBonesRobe"),
    (15, "ChippysWings"),
    (16, "LunasCloak"),
    (17, "DruidicSerpentCloak"),
];

/// `ArmorIDs.Front.Count` (`ArmorIDs.cs`): 18.
pub const ARMOR_FRONT_COUNT: i32 = 18;

/// `ArmorIDs.Shoe` — `(shoe_id, const name)` verbatim.
pub const ARMOR_SHOE: &[(i32, &str)] = &[
    (1, "Flipper"),
    (2, "WaterWalkingBoots"),
    (3, "Tabi"),
    (4, "TigerClimbingGear"),
    (4, "ShoeSpikes"),
    (5, "FlurryBoots"),
    (6, "HermesBoots"),
    (7, "IceSkates"),
    (8, "LavaWaders"),
    (9, "FrostsparkBoots"),
    (10, "LightningBoots"),
    (11, "ObsidianWaterWalkingBoots"),
    (12, "RocketBoots"),
    (13, "SpectreBoots"),
    (14, "MasterNinjaGear"),
    (15, "FrogLeg"),
    (16, "FlowerBoots"),
    (17, "SailfishBoots"),
    (18, "AmphibianBoots"),
    (19, "FairyBoots"),
    (20, "FrogFlipper"),
    (21, "SandBoots"),
    (22, "FlameWakerBoots"),
    (23, "HellfireTreads"),
    (24, "TerrasparkBoots"),
    (25, "GlassSlipperMale"),
    (26, "GlassSlipperFemale"),
    (27, "RollerSkates"),
    (28, "RollerSkatesGreen"),
    (29, "RollerSkatesWhite"),
    (30, "RollerSkatesPink"),
];

/// `ArmorIDs.Shoe.Count` (`ArmorIDs.cs`): 31.
pub const ARMOR_SHOE_COUNT: i32 = 31;

/// `ArmorIDs.Waist` — `(waist_id, const name)` verbatim.
pub const ARMOR_WAIST: &[(i32, &str)] = &[
    (1, "CloudinaBottle"),
    (2, "CopperWatch"),
    (3, "GoldWatch"),
    (4, "PlatinumWatch"),
    (5, "Toolbelt"),
    (6, "ManaFlower"),
    (7, "SilverWatch"),
    (8, "TinWatch"),
    (9, "TungstenWatch"),
    (10, "MasterNinjaGear"),
    (10, "BlackBelt"),
    (11, "TsunamiinaBottle"),
    (12, "MonkBelt"),
    (13, "BlizzardinaBottle"),
    (14, "FartinaJar"),
    (15, "SandstorminaBottle"),
    (16, "TreasureMagnet"),
    (17, "MysticArtsSash"),
];

/// `ArmorIDs.Waist.Count` (`ArmorIDs.cs`): 18.
pub const ARMOR_WAIST_COUNT: i32 = 18;

/// `ArmorIDs.Wing` — `(wing_id, const name)` verbatim.
pub const ARMOR_WING: &[(i32, &str)] = &[
    (1, "DemonWings"),
    (2, "AngelWings"),
    (3, "RedsWings"),
    (4, "Jetpack"),
    (5, "ButterflyWings"),
    (6, "FairyWings"),
    (7, "HarpyWings"),
    (8, "BoneWings"),
    (9, "FlameWings"),
    (10, "FrozenWings"),
    (11, "SpectreWings"),
    (12, "SteampunkWings"),
    (13, "LeafWings"),
    (14, "BatWings"),
    (15, "BeeWings"),
    (16, "DTownsWings"),
    (17, "WillsWings"),
    (18, "CrownosWings"),
    (19, "CenxsWings"),
    (20, "TatteredFairyWings"),
    (21, "SpookyWings"),
    (22, "Hoverboard"),
    (23, "FestiveWings"),
    (24, "BeetleWings"),
    (25, "FinWings"),
    (26, "FishronWings"),
    (27, "MothronWings"),
    (28, "LazuresBarrierPlatform"),
    (29, "SolarWings"),
    (30, "VortexBooster"),
    (31, "NebulaMantle"),
    (32, "StardustWings"),
    (33, "Yoraiz0rsSpell"),
    (34, "JimsWings"),
    (35, "SkiphssPaws"),
    (36, "LokisWings"),
    (37, "BetsyWings"),
    (38, "ArkhalisWings"),
    (39, "LeinforsWings"),
    (40, "GhostarsWings"),
    (41, "SafemanWings"),
    (42, "FoodBarbarianWings"),
    (43, "GroxTheGreatWings"),
    (44, "RainbowWings"),
    (45, "LongTrailRainbowWings"),
    (46, "CreativeWings"),
    (47, "ChickenBonesWings"),
    (48, "ChippysWings"),
    (49, "HeroicisWings"),
    (50, "KazzymodusWings"),
    (51, "LunasWings"),
];

/// `ArmorIDs.Wing.Count` (`ArmorIDs.cs`): 52.
pub const ARMOR_WING_COUNT: i32 = 52;

/// `ArmorIDs.Shield` — `(shield_id, const name)` verbatim.
pub const ARMOR_SHIELD: &[(i32, &str)] = &[
    (1, "CobaltShield"),
    (2, "PaladinsShield"),
    (3, "ObsidianShield"),
    (4, "AnkhShield"),
    (5, "ShieldofCthulhu"),
    (6, "SquireShield"),
    (7, "Frozen"),
    (8, "Hero"),
    (9, "BouncingShield"),
    (10, "SilverShield"),
    (11, "RoyalGuardHarness"),
    (12, "RestorationShield"),
];

/// `ArmorIDs.Shield.Count` (`ArmorIDs.cs`): 13.
pub const ARMOR_SHIELD_COUNT: i32 = 13;

/// `ImmunityCooldownID` (`ID/ImmunityCooldownID.cs:48-62`) — the seven
/// per-source hurt-cooldown ids verbatim. `Player.hurtCooldowns` is a
/// `Count`-sized array (`Player.cs:3144`); `General = -1` rides the
/// `immune`/`immuneTime` pair instead (`Hurt` `:38754-38758`).
///
/// W4-d115 wiring round usage census (C# → port, M4-HAZARD-1 closed —
/// `Player.hurt_cooldowns` is the ported per-source array):
/// * `General` −1 — `Hurt`'s default counter; the contact lane
///   (`:31626-31717`), the hostile-shot lane (`Projectile.cs:14781-14799`) and the
///   PVP sends (`:10332`/`:44529`, `Projectile.cs:14685`). Port: the
///   `immune`/`immune_time` pair (+ the `hurt_cd` seconds mirror the
///   collapsed-lane witnesses keep) — `hurt`/`hurt_with_source` default.
/// * `TileContactDamage` 0 — spike/block hurt (`:29223`) and the
///   cactus hurt (`:46197`). Port: `touch_damage.rs` + the Don't Starve
///   cactus chop (`world_sim/editing.rs`) pass the id; slot 0 gates and
///   re-arms (not a Retaliate member).
/// * `BossNoCheese` 1 — the no-cheese contact kinds 396/397/398/400/401
///   (Moon Lord) + 636 (Empress, `:31627-31642`) and the hostile shots
///   452/454/455/462 + 871-874/919/923/924 (`Projectile.cs:14782-14796`).
///   Port: `npc.rs`'s contact + `projectile.rs`'s `damage_player` pick
///   the id per kind; the hits land THROUGH the General i-frames
///   (`:38560`'s per-counter flag). The Empress (636) kind + its
///   `ai[0] 0/10` skip arrive with d125 — the `hurt_cooldown` entry is
///   the split-contract API it passes `IMMUNITY_BOSS_NO_CHEESE` through.
/// * `LegacyUnused2` 2 — the DD2-ogre slam lane, not dead: on the frame rows
///   15..18 of types 576/577 `NPC.GetMeleeCollisionData` writes
///   `specialHitSetter = 2` (`NPC.cs:96641-96674`), the caller passes it out
///   (`Player.cs:31651`) and reads `hurtCooldowns[2]` (`:31687-31689`), so the
///   slam lands through the General lane's i-frames via slot 2. Port:
///   `npc_ai_other.rs` passes this constant at the same four rows.
/// * `WrongBugNet` 3 — the lava-bait bug-net burn (`:45186`). Port:
///   `bug_net.rs`'s `LavaHurt` arm passes the id (not a Retaliate member).
/// * `Lava` 4 — the lava hurt (`:27902`, gated `:27873`). Port: the
///   `update_survival` lava lane passes the id; the `:27873` gate covers
///   the budget drain AND the hit (not a Retaliate member).
/// * `PaladinsShield` 5 — the team-share redirect (`:38716`,
///   `dodgeable: false`). Port: the redirect itself is MP-only and
///   unported, but the lane's SEMANTICS are table-side: the sole
///   `ImmuneTimerOnlyLimitsEffects` member — a cooldown-active hit skips
///   `Hurt`'s `:38562` early-return (damage still lands `:38739`), only
///   the re-arm (`:38759`'s `== 0`) and the retaliate (`:38769`'s
///   `& flag`) are limited. `hurt_inner` implements the exemption for
///   any caller passing the id.
pub const IMMUNITY_COOLDOWN_ID: &[(i32, &str)] = &[
    (-1, "General"),
    (0, "TileContactDamage"),
    (1, "BossNoCheese"),
    (2, "LegacyUnused2"),
    (3, "WrongBugNet"),
    (4, "Lava"),
    (5, "PaladinsShield"),
];

/// `ImmunityCooldownID.Count` (`:62`): 6 — the `hurtCooldowns` array
/// size (`Player.cs:3144`); General's −1 lives outside it.
pub const IMMUNITY_COOLDOWN_COUNT: i32 = 6;

/// W4-d115 wiring round — the named ids (`ID/ImmunityCooldownID.cs:48-62`),
/// the table-side constants the per-counter lanes key on. The
/// `IMMUNITY_COOLDOWN_ID` table above is the `(id, name)` census; these
/// are the values the sim passes to `hurt_cooldown` / `Hurt`'s
/// `cooldownCounter`. `General` (−1) rides the `immune`/`immuneTime`
/// pair, NOT the array (`Hurt` `:38560`); the other six index
/// `Player.hurt_cooldowns` directly.
pub const IMMUNITY_GENERAL: i32 = -1;
pub const IMMUNITY_TILE_CONTACT_DAMAGE: i32 = 0;
pub const IMMUNITY_BOSS_NO_CHEESE: i32 = 1;
pub const IMMUNITY_LEGACY_UNUSED2: i32 = 2;
pub const IMMUNITY_WRONG_BUG_NET: i32 = 3;
pub const IMMUNITY_LAVA: i32 = 4;
pub const IMMUNITY_PALADINS_SHIELD: i32 = 5;

/// `ImmunityCooldownID.Sets.Retaliate` (`:29`) — {General, BossNoCheese,
/// PaladinsShield}. Consumed at `Hurt`'s retaliate gate (`:38769`); the
/// port reads the membership from the counter directly in `hurt_inner`
/// (M4-HAZARD-1 — the S1-C-7 wave B `retaliate_lane` bool is retired,
/// the counter carries both the gate and the membership).
pub fn immunity_retaliate(id: i32) -> bool {
    matches!(
        id,
        IMMUNITY_GENERAL | IMMUNITY_BOSS_NO_CHEESE | IMMUNITY_PALADINS_SHIELD
    )
}

/// `ImmunityCooldownID.Sets.Counter` (`:31`) - {General, BossNoCheese}.
/// Consumed at the Solar Flare consume gate (`:38658`): only these two
/// counters spend a shield charge / take the ×0.8 cut / queue the 150-blast
/// (F2-1; lava 4, tile-contact 0 and bug-net 3 are NOT members).
pub fn immunity_counter(id: i32) -> bool {
    matches!(id, IMMUNITY_GENERAL | IMMUNITY_BOSS_NO_CHEESE)
}

/// `NPCID.Sets.CanHitPastShimmer` (`NPCID.cs:4883`) — the verbatim id list
/// (`Sets.Factory.CreateBoolSet(...)`). Consumed by
/// `Player.AllowShimmerDodge` (`Player.cs:39128-39143`): these NPCs hit through the
/// shimmer dodge.
pub const NPC_CAN_HIT_PAST_SHIMMER: &[i32] = &[
    535, 5, 13, 14, 15, 666, 267, 36, 210, 211, 115, 116, 117, 118, 119, 658, 659, 660, 134,
    135, 136, 139, 128, 131, 129, 130, 263, 264, 246, 249, 247, 248, 371, 372, 373, 566, 567,
    440, 522, 523, 521, 454, 455, 456, 457, 458, 459, 397, 396, 400,
];

/// `NPCID.Sets.CanHitPastShimmer[id]` (`NPCID.cs:4883`).
pub fn npc_can_hit_past_shimmer(id: i32) -> bool {
    NPC_CAN_HIT_PAST_SHIMMER.contains(&id)
}

/// `ProjectileID.Sets.CanHitPastShimmer` (`ProjectileID.cs:433`) — the verbatim
/// id list (`Sets.Factory.CreateBoolSet(...)`). Consumed by
/// `Player.AllowShimmerDodge` (`Player.cs:39128-39147`).
pub const PROJECTILE_CAN_HIT_PAST_SHIMMER: &[i32] = &[
    605, 270, 719, 961, 962, 926, 922, 100, 84, 83, 96, 101, 102, 275, 276, 277, 258, 259,
    384, 385, 386, 874, 872, 873, 871, 683, 676, 670, 675, 686, 687, 467, 468, 464, 465, 466,
    526, 456, 462, 455, 452, 454, 949, 1041, 1125,
];

/// `ProjectileID.Sets.CanHitPastShimmer[id]` (`ProjectileID.cs:433`).
pub fn projectile_can_hit_past_shimmer(id: i32) -> bool {
    PROJECTILE_CAN_HIT_PAST_SHIMMER.contains(&id)
}

/// `ImmunityCooldownID.Sets.TeamDamageShare` (`:33`) — {General,
/// BossNoCheese}. Consumed at the Paladin's Shield team-share gate
/// (`:38693`, `defendedByPaladin && num2 >= 4 && Damage < 9999` —
/// MP-only, unported).
pub fn immunity_team_damage_share(id: i32) -> bool {
    matches!(id, IMMUNITY_GENERAL | IMMUNITY_BOSS_NO_CHEESE)
}

/// `ImmunityCooldownID.Sets.ImmuneTimerOnlyLimitsEffects` (`:35`) —
/// {PaladinsShield}. Consumed at `Hurt`'s early-return (`:38562`): a
/// cooldown-active PaladinsShield hit still runs the WHOLE body — the
/// damage lands (`:38739`) — while only the cooldown re-arm (`:38759`'s
/// `== 0` gate) and the retaliate (`:38769`'s `& flag`) are limited. The
/// C# `BoolSet` indexer shifts by +1 (`:11-20`) so General's −1 maps to
/// slot 0 — the port's membership fns need no array.
pub fn immunity_timer_only_limits_effects(id: i32) -> bool {
    id == IMMUNITY_PALADINS_SHIELD
}

/// `ArmorIDs.Neck` — `(neck_id, const name)` verbatim.
pub const ARMOR_NECK: &[(i32, &str)] = &[
    (1, "JellyfishNecklace"),
    (2, "CrossNecklace"),
    (3, "PanicNecklace"),
    (4, "PygmyNecklace"),
    (5, "StarVeil"),
    (6, "SweetheartNecklace"),
    (7, "SharkToothNecklace"),
    (8, "WormScarf"),
    (9, "ApprenticeScarf"),
    (10, "Stinger"),
    (11, "Magiluminescence"),
    (12, "MoltenCharm"),
    (13, "CrossedHeartNecklace"),
    (14, "SeraphNecklace"),
];

/// `ArmorIDs.Neck.Count` (`ArmorIDs.cs`): 15.
pub const ARMOR_NECK_COUNT: i32 = 15;

/// W4-d115 wiring round — the `Item.neckSlot` census: EVERY `neckSlot =`
/// assignment in `Item.cs`. The generated `ItemDef` carries the same field
/// (`itemdata.rs`, e.g. 3224 → `neck_slot: 8`), so this table is a duplicate
/// kept as a witness: the two must agree until `player.rs` reads the generated
/// field instead of `item_neck_slot` — the `ARMOR_NECK` convention.
/// `(item_id, neckSlot, Item.cs line)`:
/// * 554 Cross Necklace → 2 (`:6891`) — the dodge family's parry item;
/// * 862 Star Veil → 5 (`:9795`);
/// * 1158 Pygmy Necklace → 4 (`:11985`);
/// * 1290 Panic Necklace → 3 (`:13420`);
/// * 1303 Jellyfish Necklace → 1 (`:13550`);
/// * 1578 Sweetheart Necklace → 6 (`:15913`);
/// * 3212 Shark Tooth Necklace → 7 (`:24429`);
/// * 3224 Worm Scarf → 8 (`:25129`, expert);
/// * 3809 Apprentice Scarf → 9 (`:28553`);
/// * 4007 Stinger Necklace → 10 (`:30139`);
/// * 4038 Molten Charm → 12 (`:30150`);
/// * 5107 Magiluminescence → 11 (`:34625`);
/// * 6180 Seraph Necklace → 14 (`:39845`);
/// * 6187 Crossed Heart Necklace → 13 (`:39882`).
/// The default is −1 (`Item.cs:224`); the `SetDefaults` epilogue reset
/// (`:41231-41232`) only re-defaults air items. `ArmorIDs.Neck.Sets.IsAScarf`
/// = {8, 9} (`ArmorIDs.cs:2140`) — the two scarves, no draw consumer
/// beyond the shared layer.
pub const ITEM_NECK_SLOT: &[(u16, i32)] = &[
    (554, 2),
    (862, 5),
    (1158, 4),
    (1290, 3),
    (1303, 1),
    (1578, 6),
    (3212, 7),
    (3224, 8),
    (3809, 9),
    (4007, 10),
    (4038, 12),
    (5107, 11),
    (6180, 14),
    (6187, 13),
];

/// `Item.neckSlot` for an item kind — −1 when the item has no neck
/// visual (the `Item.cs:224` default). The `UpdateVisibleAccessory`
/// arm (`Player.cs:37267-37270`) reads it.
pub fn item_neck_slot(kind: u16) -> i32 {
    ITEM_NECK_SLOT
        .iter()
        .find(|&&(k, _)| k == kind)
        .map_or(-1, |&(_, s)| s)
}

/// `ItemID.Sets.TrapSigned` (`ID/ItemID.cs:1096`, `Factory.CreateBoolSet`):
/// the wire-verified trap family — `DrawItemIcon` draws the 8x8 `Wires`
/// badge `(4,58)` at the icon's top-right for every member
/// (`UI/ItemSlot.cs:2941-2946`). Kept in the C# order.
pub const ITEM_TRAP_SIGNED: &[u16] = &[
    3665, 3666, 3667, 3668, 3669, 3670, 3671, 3672, 3673, 3674, 3675, 3676, 3677, 3678, 3679,
    3680, 3681, 3682, 3683, 3684, 3685, 3686, 3687, 3688, 3689, 3690, 3691, 3692, 3693, 3694,
    3695, 3696, 3697, 3698, 3699, 3700, 3701, 3703, 3702, 3704, 3705, 3706, 3886, 3887, 3950,
    3976, 4164, 4185, 4206, 4227, 4266, 4268, 4585, 4713, 5167, 5188, 5209, 5567, 5620, 5708,
    5731, 5754, 5776, 5797, 5818, 5839, 5857, 5878, 5897, 5918, 5952, 5974, 5995, 6018, 6041,
    6064, 6087, 6131,
];

/// `ItemID.Sets.DrawUnsafeIndicator` (`ID/ItemID.cs:72`): the 19 kinds whose
/// icon carries the `Extra[258]` "unsafe" badge (`UI/ItemSlot.cs:2947-2954`).
pub const ITEM_DRAW_UNSAFE_INDICATOR: &[u16] = &[
    5363, 5365, 5366, 5367, 5368, 5369, 5370, 5371, 5372, 5373, 5376, 5375, 5374, 3988, 5384,
    5532, 5533, 5545, 5546,
];

/// `ItemID.Sets.TrapSigned[item.type]` (`UI/ItemSlot.cs:2941`).
pub fn item_trap_signed(kind: u16) -> bool {
    ITEM_TRAP_SIGNED.contains(&kind)
}

/// `ItemID.Sets.DrawUnsafeIndicator[item.type]` (`UI/ItemSlot.cs:2947`).
pub fn item_draw_unsafe_indicator(kind: u16) -> bool {
    ITEM_DRAW_UNSAFE_INDICATOR.contains(&kind)
}

/// `Item.faceSlot` assignments (`Item.cs:3382..37378`) — the eighteen
/// accessory face slots the port derives `Player.face`/`Player.faceHead`
/// from. The C# default is −1 (`Item.cs:226`).
///
/// * 223 NaturesGift → 1, 208 JungleRose → 8, 193 ObsidianSkull → 12,
/// * 394 DivingGear → 4, 888 Blindfold → 5, 1323 ObsidianRose → 6,
/// * 1860 JellyfishDivingGear → 3, 1861 ArcticDivingGear → 2,
/// * 3991 ArcaneFlower → 9, 3999 LavaSkull → 10, 4003 MoltenSkullRose → 11,
/// * 4004 ObsidianSkullRose → 13, 4409 SpectreGoggles → 14,
/// * 5100 BoneHelm → 19, 5354 ReflectiveShades → 20,
/// * 5452 JimsDroneVisor → 21, 5596 WeldingMask → 22, 5628 ChippysHeadband → 23.
pub const ITEM_FACE_SLOT: &[(u16, i32)] = &[
    (193, 12),
    (208, 8),
    (223, 1),
    (394, 4),
    (888, 5),
    (1323, 6),
    (1860, 3),
    (1861, 2),
    (3991, 9),
    (3999, 10),
    (4003, 11),
    (4004, 13),
    (4409, 14),
    (5100, 19),
    (5354, 20),
    (5452, 21),
    (5596, 22),
    (5628, 23),
];

/// `Item.faceSlot` for an item kind — −1 when the item has no face visual.
pub fn item_face_slot(kind: u16) -> i32 {
    ITEM_FACE_SLOT
        .iter()
        .find(|&&(k, _)| k == kind)
        .map_or(-1, |&(_, s)| s)
}

/// `ArmorIDs.Face.Sets.PreventHairDraw` (`ArmorIDs.cs:2180`):
/// `CreateBoolSet(false, 2, 3, 4, 19)`. A worn face item in one of these
/// slots hides the hair (`GetHairSettings` `Player.cs:17007-17009`).
pub const FACE_PREVENT_HAIR_DRAW: [i32; 4] = [2, 3, 4, 19];

/// `ArmorIDs.Face.Sets.OverrideHelmet` (`ArmorIDs.cs:2182`):
/// `CreateBoolSet(false, 2, 3, 4, 19)`. `PlayerFrame`'s face block
/// (`Player.cs:36310-36321`) drops the head armor (`head = -1`) and the
/// face-head slot when the worn face slot is one of these.
pub const FACE_OVERRIDE_HELMET: [i32; 4] = [2, 3, 4, 19];

/// `ArmorIDs.Face.Sets.DrawInFaceUnderHairLayer` (`ArmorIDs.cs:2184`):
/// `CreateBoolSet(false, 5)`. The face slot survives the face block; every
/// other non-override slot clears `face` (`Player.cs:36317-36320`).
pub const FACE_DRAW_IN_UNDER_HAIR: [i32; 1] = [5];

/// `ArmorIDs.Face.Sets.DrawInFaceHeadLayer` (`ArmorIDs.cs:2190`):
/// `CreateBoolSet(false, 12, 10, 13, 11)`. These face slots fill
/// `Player.faceHead` instead of `Player.face` (`Player.cs:37273-37276`);
/// a non-zero `faceHead` hides the hair under any head armor
/// (`GetHairSettings` `:17011-17013`).
pub const FACE_DRAW_IN_FACE_HEAD_LAYER: [i32; 4] = [10, 11, 12, 13];

/// `ArmorIDs.Face.Sets.DrawInFaceMaskLayer` (`ArmorIDs.cs:2186`).
const FACE_DRAW_IN_FACE_MASK_LAYER: [i32; 1] = [22];

/// `ArmorIDs.Face.Sets.DrawInFaceFlowerLayer` (`ArmorIDs.cs:2188`).
const FACE_DRAW_IN_FACE_FLOWER_LAYER: [i32; 4] = [1, 6, 8, 9];

/// The `face`/`faceHead` split of `Player.UpdateVisibleAccessory`
/// (`Player.cs:37271-37288`): a face slot in the face-head layer fills
/// `faceHead`; the mask and flower layers fill their own fields (not
/// modelled); every other slot fills `face`.
pub fn face_slot_layer(slot: i32) -> FaceSlotLayer {
    if FACE_DRAW_IN_FACE_HEAD_LAYER.contains(&slot) {
        FaceSlotLayer::FaceHead
    } else if FACE_DRAW_IN_FACE_MASK_LAYER.contains(&slot) {
        FaceSlotLayer::FaceMask
    } else if FACE_DRAW_IN_FACE_FLOWER_LAYER.contains(&slot) {
        FaceSlotLayer::FaceFlower
    } else {
        FaceSlotLayer::Face
    }
}

/// Which `Player.*face*` field an `ArmorIDs.Face` slot fills
/// (`Player.cs:37271-37288`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceSlotLayer {
    Face,
    FaceHead,
    FaceMask,
    FaceFlower,
}

/// `ArmorIDs.Head.Sets.HidesHead` (`ArmorIDs.cs:18`):
/// `CreateBoolSet(false, 38, 135, 269, 282, 288)`. Under one of these the
/// face block (`DataStructures/PlayerDrawLayers.cs:2578`, `:2615`) is skipped entirely.
pub const HIDES_HEAD: [i16; 5] = [38, 135, 269, 282, 288];

/// `ArmorIDs.Head.Sets.HidesHead[head]` (`DataStructures/PlayerDrawLayers.cs:2578`).
pub fn hides_head(slot: i16) -> bool {
    HIDES_HEAD.contains(&slot)
}

/// `ArmorIDs.Head.Sets.UseSkinColor` (`ArmorIDs.cs:16`):
/// `CreateBoolSet(false, 274, 277)`. These helmets tint with `colorHead`
/// (the skin light/dye) instead of `colorArmorHead`
/// (`DataStructures/PlayerDrawLayers.cs:2147-2151`, `:2225-2229`, `:2332-2336`).
pub fn head_uses_skin_color(slot: i16) -> bool {
    matches!(slot, 274 | 277)
}

/// `ArmorIDs.Head.Sets.CanDrawOnVelociraptorMount` (`ArmorIDs.cs:30`).
/// Mount 54 hides every other helmet (`DataStructures/PlayerDrawLayers.cs:2106-2111`).
pub const CAN_DRAW_ON_VELOCIRAPTOR_MOUNT: [i16; 136] = [
    212, 241, 274, 277, 5, 278, 34, 205, 41, 42, 30, 8, 84, 79, 33, 91, 90, 99, 35, 4, 256, 257, 36,
    85, 80, 1, 112, 2, 215, 201, 202, 199, 194, 206, 262, 259, 234, 226, 238, 250, 280, 232, 225,
    223, 224, 219, 220, 216, 263, 273, 264, 267, 18, 19, 24, 21, 26, 25, 16, 14, 12, 275, 65, 51,
    56, 40, 29, 81, 94, 95, 62, 67, 44, 68, 121, 114, 116, 113, 92, 106, 100, 96, 97, 141, 143,
    145, 139, 140, 144, 126, 130, 133, 159, 158, 161, 166, 183, 181, 178, 184, 182, 13, 64, 60, 59,
    73, 63, 117, 138, 160, 10, 235, 197, 195, 203, 191, 228, 233, 227, 217, 218, 245, 243, 244,
    242, 231, 229, 222, 265, 272, 279, 15, 163, 288, 289, 290,
];

/// `ArmorIDs.Head.Sets.CanDrawOnVelociraptorMount[head]`.
pub fn can_draw_head_on_velociraptor(slot: i16) -> bool {
    CAN_DRAW_ON_VELOCIRAPTOR_MOUNT.contains(&slot)
}

/// `ArmorIDs.Face.Sets.CanDrawOnVelociraptorMount` (`ArmorIDs.cs:2194`).
pub fn can_draw_face_on_velociraptor(slot: i16) -> bool {
    matches!(slot, 1 | 6 | 9 | 8 | 19 | 7 | 20 | 21 | 23)
}

/// `ArmorIDs.Body.Sets.shouldersAreAlwaysInTheBack` (`ArmorIDs.cs:679`):
/// body 190 clears `compShoulderOverFrontArm` (`DataStructures/PlayerDrawSet.cs:2034-2037`).
pub fn shoulders_always_in_the_back(body: i16) -> bool {
    body == 190
}

/// `ShouldOverrideLegs_CheckPants` (`DataStructures/PlayerDrawLayers.cs:1218-1241`):
/// the armor-leg slots whose pants layer is the armor set's own art, so the
/// skin bottom and the `Player_0_11/12` pair are skipped. The `CheckShoes`
/// guard (`:1220-1223`) makes the function false while shoe 15 (Frog Leg) is
/// equipped.
pub fn legs_override_pants(legs: i16, shoe: i16) -> bool {
    if shoe == 15 {
        return false;
    }
    matches!(legs, 55 | 63 | 67 | 106 | 138 | 140 | 143 | 217 | 222 | 226 | 228)
}

/// `ShouldOverrideLegs_CheckShoes` (`DataStructures/PlayerDrawLayers.cs:1243-1251`): shoe 15
/// (the frog-leg shoe) suppresses the skin/pants/shoes stack and draws the
/// `Acc_Shoes` layer instead.
pub fn shoe_overrides_legs(shoe: i16) -> bool {
    shoe == 15
}

/// `PlayerDrawSet.hidesBottomSkin` (`DataStructures/PlayerDrawSet.cs:1796`): legs 20/21/214/
/// 215/216 or body 93.
pub fn hides_bottom_skin(body: i16, legs: i16) -> bool {
    matches!(legs, 20 | 21 | 214 | 215 | 216) || body == 93
}

/// `PlayerDrawSet.hidesTopSkin` (`DataStructures/PlayerDrawSet.cs:1795`): body 82/83/93/21/22.
pub fn hides_top_skin(body: i16) -> bool {
    matches!(body, 82 | 83 | 93 | 21 | 22)
}

/// `ArmorIDs.Body.Sets.UsesNewFramingCode` (`ArmorIDs.cs:673`): the composite
/// `Armor/Armor_{n}` bodies (1..=106 and 165..=261). The 107..=164 slots keep
/// the legacy framing and draw `Images/Armor_Body_{n}` / `Female_Body_{n}`
/// (`DataStructures/PlayerDrawSet.cs:1920`, `DataStructures/PlayerDrawLayers.cs:1928-1949`).
pub fn body_uses_new_framing(body: i16) -> bool {
    (1..=106).contains(&body) || (165..=261).contains(&body)
}

/// `ArmorIDs.Shoe.Sets.MaleToFemaleID` (`ArmorIDs.cs:1869`): shoe 25 draws as
/// 26 on a female player (`Player.cs:37254-37256`).
pub fn male_to_female_shoe(shoe: i16) -> i16 {
    if shoe == 25 { 26 } else { -1 }
}

/// `ArmorIDs.Back.Sets.DrawInBackpackLayer` (`ArmorIDs.cs:1717`).
pub fn back_draw_in_backpack(slot: i16) -> bool {
    matches!(slot, 7 | 8 | 9 | 10 | 15 | 16 | 32 | 33)
}

/// `ArmorIDs.Back.Sets.DrawInTailLayer` (`ArmorIDs.cs:1719`).
pub fn back_draw_in_tail(slot: i16) -> bool {
    matches!(slot, 18 | 19 | 21 | 25 | 26 | 27 | 28)
}

/// `ArmorIDs.Back.Sets.IsACape` (`ArmorIDs.cs:1721`).
pub fn back_is_cape(slot: i16) -> bool {
    matches!(slot, 1 | 2 | 3 | 4 | 5 | 6 | 14 | 24 | 34 | 36 | 39 | 41)
}

/// `ArmorIDs.Neck.Sets.IsAScarf` (`ArmorIDs.cs:2140`).
pub fn neck_is_scarf(slot: i16) -> bool {
    matches!(slot, 8 | 9)
}

/// `ArmorIDs.Waist.Sets.UsesTorsoFraming` (`ArmorIDs.cs:1945`):
/// `CreateBoolSet(false, 5, 10, 10, 12, 17)`.
pub fn waist_uses_torso_framing(slot: i16) -> bool {
    matches!(slot, 5 | 10 | 12 | 17)
}

/// `ArmorIDs.Balloon.Sets.UsesTorsoFraming` (`ArmorIDs.cs:2254`): slot 18.
pub fn balloon_uses_torso_framing(slot: i16) -> bool {
    slot == 18
}

/// `ArmorIDs.Balloon.Sets.DrawInFrontOfBackArmLayer` (`ArmorIDs.cs:2252`):
/// slot 18.
pub fn balloon_draws_in_front(slot: i16) -> bool {
    slot == 18
}

/// `ArmorIDs.Body.Sets.IncludedCapeBack` / `IncludedCapeBackFemale`
/// (`ArmorIDs.cs:649-651`): the body armor's built-in back cape slot, −1 = none.
pub fn body_included_cape_back(body: i16, female: bool) -> i16 {
    match (body, female) {
        (207, _) => 13,
        (206, _) => 12,
        (205, _) => 11,
        (185, _) => 17,
        (96, _) => 18,
        (94, _) => 19,
        (80, _) => 21,
        (217, false) => 22,
        (217, true) => 23,
        (24, _) => 29,
        (238, _) => 32,
        _ => -1,
    }
}

/// `ArmorIDs.Body.Sets.IncludedCapeFront` (`ArmorIDs.cs:653`): −1 = none.
pub fn body_included_cape_front(body: i16) -> i16 {
    match body {
        184 => 6,
        248 => 13,
        _ => -1,
    }
}

/// `ArmorIDs.Body.Sets.IncludeCapeFrontAndBack` (`ArmorIDs.cs:655-671`):
/// `(frontCape, backCape)` for 85/235/236, `None` for every other body.
pub fn body_include_cape_front_and_back(body: i16) -> Option<(i16, i16)> {
    match body {
        85 => Some((7, 20)),
        235 => Some((9, 30)),
        236 => Some((10, 31)),
        _ => None,
    }
}

/// `ArmorIDs.Front.Sets.DontDrawIfWearingAScarfOrCape` (`ArmorIDs.cs:1819`):
/// slot 13.
pub fn front_dont_draw_if_scarf_or_cape(slot: i16) -> bool {
    slot == 13
}

/// `ArmorIDs.Front.Sets.DrawsInNeckLayerRegardlessOfPlayerFrame`
/// (`ArmorIDs.cs:1817`): front slot 13 (`DataStructures/PlayerDrawSet.cs:1801-1810`).
pub fn front_draws_in_neck_layer_always(slot: i16) -> bool {
    slot == 13
}

/// `ArmorIDs.Front.Sets.DrawsInNeckLayer` (`ArmorIDs.cs:1815`) at body row 5
/// (`DataStructures/PlayerDrawSet.cs:1807-1809`): front slot 6.
pub fn front_draws_in_neck_layer_row5(slot: i16) -> bool {
    slot == 6
}

/// `ArmorIDs.Head.Sets.FrontToBackID` (`ArmorIDs.cs:14`):
/// `CreateIntSet(-1, 242,246, 243,247, 244,248, 245,249, 133,252, 224,253)`.
/// Returns the back-head armour slot for the six two-layer helmets, or −1.
pub fn head_front_to_back(slot: i16) -> i16 {
    match slot {
        242 => 246,
        243 => 247,
        244 => 248,
        245 => 249,
        133 => 252,
        224 => 253,
        _ => -1,
    }
}

/// `PlayerDrawLayers.GetMatchingBodyExtension` (`DataStructures/PlayerDrawLayers.cs:1850-1926`):
/// the `ArmorLegs` slot whose long-coat extension matches the body armour
/// (`DrawPlayer_16_ArmorLongCoat`). `male` selects the gendered pairs.
pub fn matching_body_extension(body: i16, male: bool) -> i16 {
    match body {
        200 => 149,
        202 => 151,
        201 => 150,
        209 => 160,
        207 => 161,
        198 => 162,
        182 => 163,
        168 => 164,
        73 => 170,
        52 => {
            if male {
                171
            } else {
                172
            }
        }
        187 => 173,
        205 => 174,
        53 => {
            if male {
                175
            } else {
                176
            }
        }
        210 => {
            if male {
                178
            } else {
                177
            }
        }
        211 => {
            if male {
                182
            } else {
                181
            }
        }
        218 => 195,
        222 => {
            if male {
                201
            } else {
                200
            }
        }
        225 => 206,
        236 => 221,
        237 => 223,
        89 => 186,
        81 => 169,
        251 => 238,
        _ => -1,
    }
}

/// `PlayerDrawLayers.GetMatchingBodyExtensionBack` (`DataStructures/PlayerDrawLayers.cs:1840-1848`): the
/// carried coat 251 draws the `ArmorLegs[239]` back coat.
pub fn matching_body_extension_back(coat: i16) -> i16 {
    if coat == 251 {
        239
    } else {
        -1
    }
}

/// `ArmorIDs.Legs.Sets.DoesNotSupportSittingDraw` (`ArmorIDs.cs:1107`): slot 195.
pub fn does_not_support_sitting_draw(legs: i16) -> bool {
    legs == 195
}

/// `ArmorIDs.Head.Sets.DrawFaceMaskUnderHeadLayer` (`ArmorIDs.cs:20`).
const DRAW_FACE_MASK_UNDER_HEAD: [i16; 22] = [
    26, 51, 289, 81, 92, 106, 291, 10, 12, 178, 198, 267, 279, 160, 52, 53, 71, 55, 166, 167, 278, 203,
];

/// `ArmorIDs.Head.Sets.DrawFaceMaskUnderHeadLayer[head]`.
pub fn draw_face_mask_under_head(head: i16) -> bool {
    DRAW_FACE_MASK_UNDER_HEAD.contains(&head)
}

/// `ArmorIDs.Head.Sets.PreventFaceMaskDraw` (`ArmorIDs.cs:24`).
const PREVENT_FACE_MASK_DRAW: [i16; 48] = [
    27, 20, 107, 108, 127, 162, 168, 118, 123, 164, 155, 150, 137, 186, 125, 136, 153, 154, 169, 148,
    165, 151, 173, 146, 147, 175, 193, 271, 268, 260, 221, 236, 208, 209, 207, 187, 192, 188, 276,
    270, 58, 77, 142, 152, 241, 210, 22, 196,
];

/// `ArmorIDs.Head.Sets.PreventFaceMaskDraw[head]`.
pub fn prevent_face_mask_draw(head: i16) -> bool {
    PREVENT_FACE_MASK_DRAW.contains(&head)
}

/// `ArmorIDs.Head.Sets.PreventFaceFlowerDraw` (`ArmorIDs.cs:22`): the heads
/// that hide the visible face-flower accessory (`DataStructures/PlayerDrawLayers.cs:2841`).
const PREVENT_FACE_FLOWER_DRAW: [i16; 2] = [92, 275];

/// `ArmorIDs.Head.Sets.PreventFaceFlowerDraw[head]`.
pub fn prevent_face_flower_draw(head: i16) -> bool {
    PREVENT_FACE_FLOWER_DRAW.contains(&head)
}

/// `ArmorIDs.Head.Sets.PreventBeardDraw` (`ArmorIDs.cs:26`): the helmets that
/// hide the beard layer (`DataStructures/PlayerDrawLayers.cs:2428-2432`).
const PREVENT_BEARD_DRAW: [i16; 47] = [
    118, 119, 107, 129, 127, 125, 136, 162, 168, 210, 213, 28, 135, 31, 17, 261, 169, 186, 47,
    22, 105, 102, 120, 137, 199, 207, 260, 132, 155, 179, 108, 153, 164, 172, 208, 241, 271,
    48, 154, 188, 187, 209, 46, 123, 269, 185, 276,
];

/// `ArmorIDs.Head.Sets.PreventBeardDraw[head]`.
pub fn prevent_beard_draw(head: i16) -> bool {
    PREVENT_BEARD_DRAW.contains(&head)
}

/// `ArmorIDs.Beard.Sets.UseHairColor` (`ArmorIDs.cs:2321`): beards 2-4 tint
/// with the hair colour instead of `colorArmorHead`
/// (`DataStructures/PlayerDrawLayers.cs:2437-2440`).
pub fn beard_uses_hair_color(beard: i16) -> bool {
    matches!(beard, 2 | 3 | 4)
}

/// `ItemID.Sets.ItemIconPulse` (`ID/ItemID.cs:1104`): the held-item glow's
/// `Main.essScale` pulse in `ItemSlot.GetItemLight` (`UI/ItemSlot.cs:3807-3815`).
pub const ITEM_ICON_PULSE: [u16; 12] = [
    520, 521, 575, 549, 548, 547, 3456, 3457, 3458, 3459, 3580, 3581,
];

/// `ItemID.Sets.ItemIconPulse[type]`.
pub fn item_icon_pulse(kind: u16) -> bool {
    ITEM_ICON_PULSE.contains(&kind)
}

/// `ArmorIDs.Face` — `(face_id, const name)` verbatim.
pub const ARMOR_FACE: &[(i32, &str)] = &[
    (1, "NaturesGift"),
    (2, "ArcticDivingGear"),
    (3, "JellyfishDivingGear"),
    (4, "DivingGear"),
    (5, "Blindfold"),
    (6, "ObsidianRose"),
    (7, "AngelHalo"),
    (8, "JungleRose"),
    (9, "ArcaneFlower"),
    (10, "LavaSkull"),
    (11, "MoltenSkullRose"),
    (12, "ObsidianSkull"),
    (13, "ObsidianSkullRose"),
    (14, "SpectreGoggles"),
    (15, "LavaSkullAlt"),
    (16, "MoltenSkullRoseAlt"),
    (17, "ObsidianSkullAlt"),
    (18, "ObsidianSkullRoseAlt"),
    (19, "BoneHelm"),
    (20, "ReflectiveShades"),
    (21, "JimsDroneVisor"),
    (22, "WeldingMask"),
    (23, "ChippysHeadband"),
];

/// `ArmorIDs.Face.Count` (`ArmorIDs.cs`): 24.
pub const ARMOR_FACE_COUNT: i32 = 24;

/// `ArmorIDs.Balloon` — `(balloon_id, const name)` verbatim.
pub const ARMOR_BALLOON: &[(i32, &str)] = &[
    (1, "BlizzardinaBalloon"),
    (2, "BlueHorseshoeBalloon"),
    (3, "BundleofBalloons"),
    (4, "CloudinaBalloon"),
    (5, "FartinaBalloon"),
    (6, "SandstorminaBalloon"),
    (7, "HoneyBalloon"),
    (8, "ShinyRedBalloon"),
    (9, "WhiteHorseshoeBalloon"),
    (10, "YellowHorseshoeBalloon"),
    (11, "BalloonPufferfish"),
    (12, "SharkronBalloon"),
    (13, "GreenHorseshoeBalloon"),
    (14, "AmberHorseshoeBalloon"),
    (15, "PinkHorseshoeBalloon"),
    (16, "BundledPartyBalloons"),
    (17, "BalloonAnimal"),
    (18, "RoyalScepter"),
    (19, "HorseshoeBundle"),
];

/// `ArmorIDs.Balloon.Count` (`ArmorIDs.cs`): 20.
pub const ARMOR_BALLOON_COUNT: i32 = 20;

/// `ArmorIDs.RocketBoots` — `(rocketboots_id, const name)` verbatim.
pub const ARMOR_ROCKETBOOTS: &[(i32, &str)] = &[
    (0, "None"),
    (1, "SimpleRocketBoots"),
    (2, "SpectreBoots"),
    (3, "FrostsparkBoots"),
    (4, "TerrasparkBoots"),
    (5, "HellfireTreads"),
    (6, "RedsLeggings"),
];

/// `ArmorIDs.Beard` — `(beard_id, const name)` verbatim.
pub const ARMOR_BEARD: &[(i32, &str)] = &[
    (1, "GingerBeard"),
    (2, "WilsonBeardShort"),
    (3, "WilsonBeardLong"),
    (4, "WilsonBeardMagnificent"),
];

/// `ArmorIDs.Beard.Count` (`ArmorIDs.cs`): 5.
pub const ARMOR_BEARD_COUNT: i32 = 5;

/// `PlayerItemSlotID`'s `AllocateSlots` sequence verbatim
/// (`PlayerItemSlotID.cs:175-192`): `(const name, slot count, canNetRelay)`
/// in the C#'s walk order — the ids derive by the same accumulation
/// (`AllocateSlots` returns `_nextSlotId` before the increment), so
/// `Inventory0 = 0`, `InventoryMouseItem = 58`, `Armor0 = 59`, ...
pub const PLAYER_ITEM_SLOT_WALK: &[(&str, i32, bool)] = &[
    ("Inventory0", 58, true),
    ("InventoryMouseItem", 1, true),
    ("Armor0", 20, true),
    ("Dye0", 10, true),
    ("Misc0", 5, true),
    ("MiscDye0", 5, true),
    ("Bank1_0", 200, false),
    ("Bank2_0", 200, false),
    ("TrashItem", 1, false),
    ("Bank3_0", 200, false),
    ("Bank4_0", 200, true),
    ("Loadout1_Armor_0", 20, true),
    ("Loadout1_Dye_0", 10, true),
    ("Loadout2_Armor_0", 20, true),
    ("Loadout2_Dye_0", 10, true),
    ("Loadout3_Armor_0", 20, true),
    ("Loadout3_Dye_0", 10, true),
];

/// The accumulated `PlayerItemSlotID` values — the walk's `_nextSlotId`
/// ledger, `(const name, first slot id)`.
pub fn player_item_slot_ids() -> Vec<(&'static str, i32)> {
    let mut out = Vec::new();
    let mut next = 0;
    for &(name, count, _relay) in PLAYER_ITEM_SLOT_WALK {
        out.push((name, next as i32));
        next += count;
    }
    out
}

/// `PlayerItemSlotID.Count` (`PlayerItemSlotID.cs:192`): the ledger's total.
pub fn player_item_slot_count() -> i32 {
    PLAYER_ITEM_SLOT_WALK.iter().map(|&(_, c, _)| c).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// f6-mounts-p2 — the `Item.faceSlot` census (`Item.cs:3382..37378`):
    /// all eighteen assignments, the `PreventHairDraw` membership
    /// (`ArmorIDs.cs:2180`) and the face-head split driving
    /// `GetHairSettings` (`Player.cs:17007-17013`).
    #[test]
    fn f6m_the_face_slot_table_and_hair_sets_match_the_csharp() {
        assert_eq!(ITEM_FACE_SLOT.len(), 18, "the eighteen faceSlot assignments");
        let mut slots: Vec<i32> = ITEM_FACE_SLOT.iter().map(|&(_, s)| s).collect();
        slots.sort_unstable();
        let mut expect: Vec<i32> = (1..24).collect();
        expect.retain(|s| !matches!(s, 7 | 15 | 16 | 17 | 18 | 24));
        // The named slots 1..23 minus the five with no faceSlot assignment
        // (AngelHalo 7 / the alt skulls 15..18 were never assigned).
        assert_eq!(slots, expect, "the assigned ArmorIDs.Face slots");
        assert_eq!(item_face_slot(394), 4, "DivingGear");
        assert_eq!(item_face_slot(5100), 19, "BoneHelm");
        assert_eq!(item_face_slot(3999), 10, "LavaSkull -> faceHead");
        assert_eq!(item_face_slot(5628), 23, "ChippysHeadband");
        assert_eq!(item_face_slot(0), -1);
        // `PreventHairDraw = {2,3,4,19}` (`ArmorIDs.cs:2180`).
        assert_eq!(FACE_PREVENT_HAIR_DRAW, [2, 3, 4, 19]);
        // The face-head layer = {10,11,12,13} (`:2190`); the mask/flower
        // slots leave `face` unset (they fill their own fields).
        assert_eq!(FACE_DRAW_IN_FACE_HEAD_LAYER, [10, 11, 12, 13]);
        assert_eq!(face_slot_layer(12), FaceSlotLayer::FaceHead);
        assert_eq!(face_slot_layer(22), FaceSlotLayer::FaceMask);
        assert_eq!(face_slot_layer(9), FaceSlotLayer::FaceFlower);
        assert_eq!(face_slot_layer(4), FaceSlotLayer::Face);
        for &(kind, _) in ITEM_FACE_SLOT {
            let d = crate::registry::get(kind).unwrap_or_else(|| panic!("item {kind}"));
            assert!(d.accessory, "item {kind} is an accessory");
        }
    }

    /// S1-F-6 — the walks' coverage: dust carries the C#'s 184 primary named
    /// constants plus the 23 `t_*`/Gem aliases (207 rows; the file's own gaps
    /// — 7, the 19..22 band, 24..25 and 28 — stay unnamed; `DustID.Count = 332`
    /// bounds the array); 343 sound styles; the sixteen armor tables' 1020
    /// constants with their `Count` bounds; the slot ledger reproducing
    /// `Inventory0 = 0` (`PlayerItemSlotID.cs:175`: the first
    /// `AllocateSlots(58)` returns `_nextSlotId` = 0).
    #[test]
    fn s1_f_6_the_id_walks_match_the_csharp_tables() {
        assert_eq!(DUST_ID.len(), 207, "every named dust constant (the t_* aliases ride)");
        assert_eq!(DUST_COUNT, 332);
        // The C#'s own gaps stay gaps (7 and the 19..22 band are unnamed).
        let dust_ids: Vec<i32> = DUST_ID.iter().map(|&(i, _)| i).collect();
        assert!(!dust_ids.contains(&7), "id 7 is unnamed in the C#");
        assert!(!dust_ids.contains(&19), "id 19 is unnamed in the C#");
        assert!(DUST_ID.iter().any(|&(_, n)| n == "t_Slime"), "the alias spelling rides");
        assert_eq!(
            DUST_ID.iter().filter(|&(_, n)| *n == "TintableDust").count(),
            1,
            "the primary spelling stays"
        );
        assert_eq!(SOUND_STYLE.len(), 343, "the sound style walk");
        // The table is a witness only: production resolves cues through the
        // generated `soundid::SOUND_STYLES`, so every row must equal its
        // counterpart there or a drift between the two tables goes unnoticed.
        for &(name, sound_id, style) in SOUND_STYLE {
            let row = crate::soundid::SOUND_STYLES
                .iter()
                .find(|r| r.name == name)
                .unwrap_or_else(|| panic!("{name} missing from SOUND_STYLES"));
            assert_eq!(
                (i32::from(row.sound_id), row.style),
                (sound_id, style),
                "{name}"
            );
        }
        assert_eq!(ARMOR_HEAD.len(), 293);
        assert_eq!(ARMOR_HEAD_COUNT, 293);
        assert_eq!(ARMOR_BODY_COUNT, 262);
        assert_eq!(ARMOR_LEGS_COUNT, 254);
        assert_eq!(ARMOR_HANDON_COUNT, 33);
        assert_eq!(ARMOR_HANDOFF_COUNT, 19);
        assert_eq!(ARMOR_BACK_COUNT, 42);
        assert_eq!(ARMOR_FRONT_COUNT, 18);
        assert_eq!(ARMOR_BODY.len(), 204, "the named Body constants (Count 262 bounds the array)");
        assert_eq!(ARMOR_LEGS.len(), 232);
        assert_eq!(ARMOR_HANDON.len(), 34, "the ClimbingClaws trio aliases ride");
        assert_eq!(ARMOR_HANDOFF.len(), 20);
        assert_eq!(ARMOR_BACK.len(), 41);
        assert_eq!(ARMOR_FRONT.len(), 17);
        assert_eq!(ARMOR_SHOE.len(), 31);
        assert_eq!(ARMOR_SHOE_COUNT, 31);
        assert_eq!(ARMOR_WAIST.len(), 18);
        assert_eq!(ARMOR_WAIST_COUNT, 18);
        assert_eq!(ARMOR_WING.len(), 51);
        assert_eq!(ARMOR_WING_COUNT, 52);
        assert_eq!(ARMOR_SHIELD.len(), 12);
        assert_eq!(ARMOR_SHIELD_COUNT, 13);
        assert_eq!(ARMOR_NECK.len(), 14);
        assert_eq!(ARMOR_NECK_COUNT, 15);
        assert_eq!(ARMOR_FACE.len(), 23);
        assert_eq!(ARMOR_FACE_COUNT, 24);
        assert_eq!(ARMOR_BALLOON.len(), 19);
        assert_eq!(ARMOR_BALLOON_COUNT, 20);
        assert_eq!(ARMOR_ROCKETBOOTS.len(), 7, "no Count constant in the C# class");
        assert_eq!(ARMOR_BEARD.len(), 4);
        assert_eq!(ARMOR_BEARD_COUNT, 5);
        assert_eq!(NPC_DEATH_COUNT, 69, "`SoundID.cs:414`");
        assert_eq!(ITEM_SOUND_COUNT, 211, "`SoundID.cs:838`");
        let slots = player_item_slot_ids();
        // `AllocateSlots` returns `_nextSlotId` BEFORE the increment
        // (`PlayerItemSlotID.cs:195-206`), so `Inventory0 = 0` and the rest
        // accumulate.
        assert_eq!(slots[0], ("Inventory0", 0), "`Inventory0 = AllocateSlots(58, ...)`'s returned base");
        assert_eq!(slots[1], ("InventoryMouseItem", 58));
        assert_eq!(slots[2], ("Armor0", 59), "Armor0 follows the mouse slot");
        assert_eq!(slots[8], ("TrashItem", 499));
        assert_eq!(player_item_slot_count(), 990, "the ledger's total");
    }

    /// W4-c45 -- the full-coverage census over the sixteen ArmorIDs
    /// walks: EVERY `(id, name)` pair pinned against the decompiled
    /// `ArmorIDs.cs` constants (parsed 2026-11-20). The earlier
    /// `s1_f_6` test only pinned the Head length + the `Count` bounds;
    /// this one fails on any renamed/mis-numbered/dropped row in any
    /// slot. The walks keep the C#'s declaration order, and the C#'s
    /// own alias spellings ride (HandOn/HandOff's ClimbingClaws trio
    /// all = 11/6, Shoe's ShoeSpikes/TigerClimbingGear both = 4).
    /// WRITTEN NOT RUN (code-only wave).
    #[test]
    fn w4_c45_the_armor_walks_pin_every_csharp_constant() {
        // ArmorIDs.Head (`ArmorIDs.cs`, 293 named constants, Count = 293).
        let head: &[(i32, &str)] = &[
            (0, "FamiliarWig"), (1, "CopperHelmet"), (2, "IronHelmet"), (3, "SilverHelmet"),
            (4, "GoldHelmet"), (5, "ShadowHelmet"), (6, "MeteorHelmet"), (7, "NecroHelmet"),
            (8, "JungleHat"), (9, "MoltenHelmet"), (10, "Goggles"), (11, "MiningHelmet"),
            (12, "Sunglasses"), (13, "EmptyBucket"), (14, "WizardHat"), (15, "TopHat"),
            (16, "SummerHat"), (17, "BunnyHood"), (18, "PlumbersHat"), (19, "HerosHat"),
            (20, "FishBowl"), (21, "ArchaeologistsHat"), (22, "NinjaHood"), (23, "Unused"),
            (24, "RedHat"), (25, "RobotHat"), (26, "GoldCrown"), (27, "DivingHelmet"),
            (28, "MimeMask"), (29, "CobaltHat"), (30, "CobaltHelmet"), (31, "CobaltMask"),
            (32, "MythrilHood"), (33, "MythrilHelmet"), (34, "MythrilHat"), (35, "AdamantiteHeadgear"),
            (36, "AdamantiteHelmet"), (37, "AdamantiteMask"), (38, "Werewolf"), (39, "Merman"),
            (40, "ClownHat"), (41, "HallowedHelmet"), (42, "HallowedHeadgear"), (43, "HallowedMask"),
            (44, "SantaHat"), (45, "RedsHelmet"), (46, "FrostHelmet"), (47, "TinHelmet"),
            (48, "LeadHelmet"), (49, "TungstenHelmet"), (50, "PlatinumHelmet"), (51, "PlatinumCrown"),
            (52, "WoodHelmet"), (53, "EbonwoodHelmet"), (54, "RichMahoganyHelmet"), (55, "PearlwoodHelmet"),
            (56, "RuneHat"), (57, "CrimsonHelmet"), (58, "EskimoHood"), (59, "SteampunkHat"),
            (60, "BeeHat"), (61, "PharaohsMask"), (62, "Tiara"), (63, "GreenCap"),
            (64, "MushroomCap"), (65, "TamOShanter"), (66, "MummyMask"), (67, "CowboyHat"),
            (68, "PirateHat"), (69, "VikingHelmet"), (70, "CactusHelmet"), (71, "ShadewoodHelmet"),
            (72, "AncientIronHelmet"), (73, "AncientGoldHelmet"), (74, "AncientShadowHelmet"), (75, "AncientNecroHelmet"),
            (76, "AncientCobaltHelmet"), (77, "PinkEskimoHood"), (78, "ChlorophyteMask"), (79, "ChlorophyteHelmet"),
            (80, "ChlorophyteHeadgear"), (81, "RainHat"), (82, "TikiMask"), (83, "PalladiumMask"),
            (84, "PalladiumHelmet"), (85, "PalladiumHeadgear"), (86, "OrichalcumMask"), (87, "OrichalcumHelmet"),
            (88, "OrichalcumHeadgear"), (89, "TitaniumMask"), (90, "TitaniumHelmet"), (91, "TitaniumHeadgear"),
            (92, "UmbrellaHat"), (93, "Skull"), (94, "BallaHat"), (95, "GangstaHat"),
            (96, "SailorHat"), (97, "EyePatch"), (98, "SkeletronMask"), (99, "TurtleHelmet"),
            (100, "Beanie"), (101, "SpectreHood"), (102, "SWATHelmet"), (103, "ShroomiteHeadgear"),
            (104, "ShroomiteMask"), (105, "ShroomiteHelmet"), (106, "CenxsTiara"), (107, "CrownosMask"),
            (108, "WillsHelmet"), (109, "JimsHelmet"), (110, "AaronsHelmet"), (111, "DTownsHelmet"),
            (112, "PumpkinHelmet"), (113, "NurseHat"), (114, "WizardsHat"), (115, "GuyFawkesMask"),
            (116, "SteampunkGoggles"), (117, "CyborgHelmet"), (118, "CreeperMask"), (119, "CatMask"),
            (120, "GhostMask"), (121, "PumpkinMask"), (122, "RobotMask"), (123, "UnicornMask"),
            (124, "VampireMask"), (125, "WitchHat"), (126, "LeprechaunHat"), (127, "PrincessHat"),
            (128, "BrideofFrankensteinMask"), (129, "KarateTortoiseMask"), (130, "ScarecrowHat"), (131, "ReaperHood"),
            (132, "FoxMask"), (133, "CatEars"), (134, "SpookyHelmet"), (135, "SpaceCreatureMask"),
            (136, "WolfMask"), (137, "JackOLanternMask"), (138, "GiantBow"), (139, "ReindeerAntlers"),
            (140, "MrsClausHat"), (141, "TreeMask"), (142, "ParkaHood"), (143, "SnowHat"),
            (144, "ElfHat"), (145, "Fez"), (146, "BrainofCthulhuMask"), (147, "WallofFleshMask"),
            (148, "TwinMask"), (149, "SkeletronPrimeMask"), (150, "QueenBeeMask"), (151, "PlanteraMask"),
            (152, "GolemMask"), (153, "EaterofWorldsMask"), (154, "EyeofCthulhuMask"), (155, "DestroyerMask"),
            (156, "SpectreMask"), (157, "BeetleHelmet"), (158, "PeddlersHat"), (159, "MagicHat"),
            (160, "BeeHeadgear"), (161, "AnglerHat"), (162, "SpiderMask"), (163, "SeashellHairpin"),
            (164, "KingSlimeMask"), (165, "FishCostumeMask"), (166, "BorealWoodHelmet"), (167, "PalmWoodHelmet"),
            (168, "DukeFishronMask"), (169, "VortexHelmet"), (170, "NebulaHelmet"), (171, "SolarFlareHelmet"),
            (172, "MoonMask"), (173, "SunMask"), (174, "MartianCostumeMask"), (175, "MartianUniformHelmet"),
            (176, "SolarCultistHood"), (177, "LunarCultistHood"), (178, "HiTekSunglasses"), (179, "NightVisionHelmet"),
            (180, "GladiatorHelmet"), (181, "LazuresValkyrieCirclet"), (182, "TaxCollectorsHat"), (183, "DyeTradersTurban"),
            (184, "BuccaneerBandana"), (185, "ObsidianOutlawHat"), (186, "AncientCultistMask"), (187, "MoonLordMask"),
            (188, "FossilHelmet"), (189, "StardustHelmet"), (190, "WeddingVeil"), (191, "Yoraiz0rsRecoloredGoggles"),
            (192, "SkiphssMask"), (193, "LokisHelmet"), (194, "EngineeringHelmet"), (195, "PartyHat"),
            (196, "SillySunflowerPetals"), (197, "PedguinsHood"), (198, "_0x33sAviators"), (199, "AncientArmor"),
            (200, "AncientBattleArmor"), (201, "LamiaMale"), (202, "LamiaFemale"), (203, "ApprenticeHat"),
            (204, "SquireGreatHelm"), (205, "HuntressWig"), (206, "MonkBrows"), (207, "MaskBetsy"),
            (208, "MaskDarkMage"), (209, "MaskOgre"), (210, "ValhallaKnight"), (211, "ApprenticeDark"),
            (212, "RedRidingHuntress"), (213, "ShinobiInfiltrator"), (214, "ArkhalisHat"), (215, "LeinforsHat"),
            (216, "UltraBrightHelmet"), (217, "Maid"), (218, "MaidAlt"), (219, "GolfHat"),
            (220, "GolfVisor"), (221, "GoldGoldfishBowl"), (222, "StarPrincessCrown"), (223, "DemonHorns"),
            (224, "BunnyEars"), (225, "DevilHorns"), (226, "Fedora"), (227, "ChefHat"),
            (228, "StarHairpin"), (229, "HeartHairpin"), (230, "SuperHeroMask"), (231, "UndertakerHat"),
            (232, "PrettyPinkRibbon"), (233, "FuneralHat"), (234, "VictorianGothHat"), (235, "GhostarSkullPin"),
            (236, "DrManFlyMask"), (237, "ButcherMask"), (238, "SafemanSunHair"), (239, "FoodBarbarianHelm"),
            (240, "GroxTheGreatHelm"), (241, "RockGolemHead"), (242, "DogEars"), (243, "FoxEars"),
            (244, "LizardEars"), (245, "PandaEars"), (246, "DogEarsBack"), (247, "FoxEarsBack"),
            (248, "LizardEarsBack"), (249, "PandaEarsBack"), (250, "MushroomHat"), (251, "FairyQueenMask"),
            (252, "CatEarsBack"), (253, "BunnyEarsBack"), (254, "HallowedHood"), (255, "AncientHallowedMask"),
            (256, "AncientHallowedHelmet"), (257, "AncientHallowedHeadgear"), (258, "AncientHallowedHood"), (259, "RabbitOrder"),
            (260, "QueenSlimeMask"), (261, "CrystalNinjaHelmet"), (262, "GraduationCapBlue"), (263, "GraduationCapMaroon"),
            (264, "GraduationCapBlack"), (265, "BadgersHat"), (266, "PlaguebringerHelmet"), (267, "RoninHat"),
            (268, "TimelessTravelerHood"), (269, "FloretProtectorHelmet"), (270, "CapricornMask"), (271, "TVHeadMask"),
            (272, "RoyalTiara"), (273, "GarlandHat"), (274, "VulkelfEars"), (275, "Eyebrella"),
            (276, "DeerclopsMask"), (277, "GoblorcEars"), (278, "AshWoodHelmet"), (279, "JimsCap"),
            (280, "DizzyHat"), (281, "LincolnsHood"), (282, "DeadCellsBeheadedHead"), (283, "ChlorophyteVisor"),
            (284, "ChickenBonesHead"), (285, "UpgradedMiningHead"), (286, "UpgradedFishingHead"), (287, "ChippysHead"),
            (288, "HeroicisHead"), (289, "HallowedCrown"), (290, "LilacDuskHead"), (291, "KazzymodusHood"),
            (292, "LunasHead"),
        ];
        assert_eq!(ARMOR_HEAD, head, "ArmorIDs.Head walk");
        assert_eq!(ARMOR_HEAD_COUNT, 293);
        // ArmorIDs.Body (`ArmorIDs.cs`, 204 named constants, Count = 262).
        let body: &[(i32, &str)] = &[
            (0, "FamiliarShirt"), (1, "CopperChainmail"), (2, "IronChainmail"), (3, "SilverChainmail"),
            (4, "GoldChainmail"), (5, "ShadowScalemail"), (6, "MeteorSuit"), (7, "NecroBreastplate"),
            (8, "JungleShirt"), (9, "MoltenBreastplate"), (10, "TuxedoShirt"), (11, "PlumbersShirt"),
            (12, "HerosShirt"), (13, "ArchaeologistsJacket"), (14, "NinjaShirt"), (15, "Robe"),
            (16, "TheDoctorsShirt"), (17, "CobaltBreastplate"), (18, "MythrilChainmail"), (19, "AdamantiteBreastplate"),
            (20, "MiningShirt"), (21, "Werewolf"), (22, "Merman"), (23, "ClownShirt"),
            (24, "HallowedPlateMail"), (25, "SantaShirt"), (26, "RedsBreastplate"), (27, "FrostBreastplate"),
            (28, "TinChainmail"), (29, "LeadChainmail"), (30, "TungstenChainmail"), (31, "PlatinumChainmail"),
            (32, "WoodBreastplate"), (33, "EbonwoodBreastplate"), (34, "RichMahoganyBreastplate"), (35, "PearlwoodBreastplate"),
            (36, "RuneRobe"), (37, "CrimsonScalemail"), (38, "EskimoCoat"), (39, "SteampunkShirt"),
            (40, "BeeShirt"), (41, "PrincessCostume"), (42, "PharaohsRobe"), (43, "MummyShirt"),
            (44, "CowboyJacket"), (45, "PirateShirt"), (46, "CactusBreastplate"), (47, "ShadewoodBreastplate"),
            (48, "AncientShadowScalemail"), (49, "AncientCobaltBreastplate"), (50, "PinkEskimoCoat"), (51, "ChlorophytePlateMail"),
            (52, "RainCoat"), (53, "TikiShirt"), (54, "PalladiumBreastplate"), (55, "OrichalcumBreastplate"),
            (56, "TitaniumBreastplate"), (57, "SailorShirt"), (58, "AmethystRobe"), (59, "TopazRobe"),
            (60, "SapphireRobe"), (61, "EmeraldRobe"), (62, "RubyRobe"), (63, "DiamondRobe"),
            (64, "WhiteTuxedoShirt"), (65, "TurtleScaleMail"), (66, "SpectreRobe"), (67, "ShroomiteBreastplate"),
            (68, "CenxsBreastplate"), (69, "CrownosBreastplate"), (70, "WillsBreastplate"), (71, "JimsBreastplate"),
            (72, "AaronsBreastplate"), (73, "DTownsBreastplate"), (74, "CenxsDress"), (75, "PumpkinBreastplate"),
            (76, "NurseShirt"), (77, "DyeTraderRobe"), (78, "CyborgShirt"), (79, "CreeperShirt"),
            (80, "CatShirt"), (81, "GhostShirt"), (82, "PumpkinShirt"), (83, "RobotShirt"),
            (84, "UnicornShirt"), (85, "VampireShirt"), (86, "LeprechaunShirt"), (87, "PixieShirt"),
            (88, "PrincessDress"), (89, "WitchDress"), (90, "BrideofFrankensteinDress"), (91, "KarateTortoiseShirt"),
            (92, "ScarecrowShirt"), (93, "ReaperRobe"), (94, "FoxShirt"), (95, "SpookyBreastplate"),
            (96, "SpaceCreatureShirt"), (97, "WolfShirt"), (98, "TreasureHunterShirt"), (99, "DryadCoverings"),
            (100, "MrsClausShirt"), (101, "TreeShirt"), (102, "ParkaCoat"), (103, "UglySweater"),
            (104, "ElfShirt"), (105, "BeetleScaleMail"), (106, "BeetleShell"), (165, "Gi"),
            (166, "Kimono"), (167, "GypsyRobe"), (168, "BeeBreastplate"), (169, "AnglerVest"),
            (170, "SpiderBreastplate"), (171, "MermaidAdornment"), (172, "FishCostumeShirt"), (173, "BorealWoodBreastplate"),
            (174, "PalmWoodBreastplate"), (175, "VortexBreastplate"), (176, "NebulaBreastplate"), (177, "SolarFlareBreastplate"),
            (178, "MartianCostumeShirt"), (179, "MartianUniformTorso"), (180, "SolarCultistRobe"), (181, "LunarCultistRobe"),
            (182, "GladiatorBreastplate"), (183, "LazuresValkyrieCloak"), (184, "TaxCollectorsSuit"), (185, "ClothiersJacket"),
            (186, "BuccaneerTunic"), (187, "ObsidianLongcoat"), (188, "FallenTuxedoShirt"), (189, "FossilPlate"),
            (190, "StardustPlate"), (191, "WeddingDress"), (192, "Yoraiz0rsUniform"), (193, "SkiphssSkin"),
            (194, "LokisBreastplate"), (195, "SillySunflowerTops"), (196, "PedguinsJacket"), (197, "AncientArmor"),
            (198, "AncientBattleArmor"), (199, "Lamia"), (200, "ApprenticeRobe"), (201, "SquirePlating"),
            (202, "HuntressJerkin"), (203, "MonkShirt"), (204, "ValhallaKnight"), (205, "ApprenticeDark"),
            (206, "RedRidingHuntress"), (207, "ShinobiInfiltrator"), (208, "ArkhalisShirt"), (209, "LeinforsShirt"),
            (210, "Maid"), (211, "MaidAlt"), (212, "Golf"), (213, "AmberRobe"),
            (214, "GameMasterShirt"), (215, "StarPrincessDress"), (216, "ChefOutfit"), (217, "SuperHeroCostume"),
            (218, "PrettyPinkDress"), (219, "UndertakerCoat"), (220, "FuneralCoat"), (221, "VictorianGothDress"),
            (222, "GhostarShirt"), (223, "DrManFlyLabCoat"), (224, "ButcherApron"), (225, "SafemanSunDress"),
            (226, "FoodBarbarianArmor"), (227, "GroxTheGreatArmor"), (228, "MushroomVest"), (229, "AncientHallowedPlateMail"),
            (230, "CrystalNinjaChestplate"), (231, "GraduationGownBlue"), (232, "GraduationGownMaroon"), (233, "GraduationGownBlack"),
            (234, "DeadMansSweater"), (235, "PlaguebringerChestplate"), (236, "RoninShirt"), (237, "TimelessTravelerRobe"),
            (238, "FloretProtectorChestplate"), (239, "CapricornChestplate"), (240, "TVHeadSuit"), (241, "FlinxFurCoat"),
            (242, "RoyalDressTop"), (243, "PrinceUniform"), (244, "WilsonShirt"), (245, "WillowShirt"),
            (246, "AshWoodBreastplate"), (247, "LincolnsHoodie"), (248, "DeadCellsBeheadedBody"), (249, "MoonLordBody"),
            (250, "ChickenBonesBody"), (251, "ChickenBonesRobe"), (252, "UpgradedMiningBody"), (253, "UpgradedFishingBody"),
            (254, "ChippysBody"), (255, "BlueBikiniBody"), (256, "RedSwimsuitBody"), (257, "HeroicisBody"),
            (258, "LilacDuskBody"), (259, "KazzymodusChestpiece"), (260, "PalworldPalMetalArmorBody"), (261, "LunasBody"),
        ];
        assert_eq!(ARMOR_BODY, body, "ArmorIDs.Body walk");
        assert_eq!(ARMOR_BODY_COUNT, 262);
        // ArmorIDs.Legs (`ArmorIDs.cs`, 232 named constants, Count = 254).
        let legs: &[(i32, &str)] = &[
            (0, "FamiliarPants"), (1, "CopperGreaves"), (2, "IronGreaves"), (3, "SilverGreaves"),
            (4, "GoldGreaves"), (5, "ShadowGreaves"), (6, "MeteorLeggings"), (7, "NecroGreaves"),
            (8, "JunglePants"), (9, "MoltenGreaves"), (10, "TuxedoPants"), (11, "PlumbersPants"),
            (12, "HerosPants"), (13, "ArchaeologistsPants"), (14, "NinjaPants"), (15, "TheDoctorsPants"),
            (16, "CobaltLeggings"), (17, "MythrilGreaves"), (18, "AdamantiteLeggings"), (19, "MiningPants"),
            (20, "Werewolf"), (21, "Merman"), (22, "ClownPants"), (23, "HallowedGreaves"),
            (24, "SantaPants"), (25, "RedsLeggings"), (26, "FrostLeggings"), (27, "TinGreaves"),
            (28, "LeadGreaves"), (29, "TungstenGreaves"), (30, "PlatinumGreaves"), (31, "WoodGreaves"),
            (32, "EbonwoodGreaves"), (33, "RichMahoganyGreaves"), (34, "PearlwoodGreaves"), (35, "CrimsonGreaves"),
            (36, "EskimoPants"), (37, "SteampunkPants"), (38, "BeePants"), (39, "MummyPants"),
            (40, "CowboyPants"), (41, "PiratePants"), (42, "CactusLeggings"), (43, "ShadewoodGreaves"),
            (44, "AncientShadowGreaves"), (45, "AncientCobaltLeggings"), (46, "PinkEskimoPants"), (47, "ChlorophyteGreaves"),
            (48, "TikiPants"), (49, "PalladiumLeggings"), (50, "OrichalcumLeggings"), (51, "TitaniumLeggings"),
            (52, "SailorPants"), (53, "WhiteTuxedoPants"), (54, "TurtleLeggings"), (55, "SpectrePants"),
            (56, "ShroomiteLeggings"), (57, "CenxsLeggings"), (58, "CrownosLeggings"), (59, "WillsLeggings"),
            (60, "JimsLeggings"), (61, "AaronsLeggings"), (62, "DTownsLeggings"), (63, "CenxsDressPants"),
            (64, "PumpkinLeggings"), (65, "NursePants"), (66, "CyborgPants"), (67, "CreeperPants"),
            (68, "CatPants"), (69, "PumpkinPants"), (70, "RobotPants"), (71, "UnicornPants"),
            (72, "VampirePants"), (73, "LeprechaunPants"), (74, "PixiePants"), (75, "WitchBoots"),
            (76, "KarateTortoisePants"), (77, "ScarecrowPants"), (78, "FoxPants"), (79, "SpookyLeggings"),
            (80, "SpaceCreaturePants"), (81, "WolfPants"), (82, "TreasureHunterPants"), (83, "DryadLoincloth"),
            (84, "MrsClausHeels"), (85, "TreeTrunks"), (86, "ParkaPants"), (87, "ElfPants"),
            (98, "BeetleLeggings"), (99, "GiFemaleExtension"), (101, "GypsyRobeMaleExtension"), (102, "GypsyRobeFemaleExtension"),
            (103, "BeeGreaves"), (104, "AnglerPants"), (105, "SpiderGreaves"), (106, "MermaidTail"),
            (107, "FishCostumeFinskirt"), (108, "BorealWoodGreaves"), (109, "PalmWoodGreaves"), (110, "VortexLeggings"),
            (111, "NebulaLeggings"), (112, "SolarFlareLeggings"), (113, "MartianCostumePants"), (114, "MartianUniformPants"),
            (118, "GiMaleExtension"), (122, "GladiatorLeggings"), (124, "TaxCollectorsPants"), (125, "ClothiersPants"),
            (126, "BuccaneerPantaloons"), (127, "ObsidianPants"), (128, "FallenTuxedoPants"), (129, "FossilGreaves"),
            (130, "StardustLeggings"), (132, "Yoraiz0rsSkirt"), (133, "SkiphssBearButt"), (134, "LokisGreaves"),
            (138, "SillySunflowerBottoms"), (139, "PedguinsTrousers"), (140, "DjinnsCurse"), (141, "AncientArmor"),
            (142, "AncientBattleArmor"), (143, "Lamia"), (144, "ApprenticeTrousers"), (145, "SquireGreaves"),
            (146, "HuntressPantsMale"), (147, "HuntressPantsFemale"), (148, "MonkPants"), (149, "ApprenticeRobeExtension"),
            (150, "SquirePlatingExtension"), (151, "HuntressJerkinExtension"), (152, "ValhallaKnight"), (153, "ApprenticeDark"),
            (154, "RedRidingHuntress"), (155, "RedRidingHuntress_Male"), (156, "ShinobiInfiltrator"), (157, "ArkhalisPants_Male"),
            (158, "ArkhalisPants_Female"), (159, "LeinforsPants"), (160, "LeinforsPantsCoat"), (161, "ShinobiInfiltratorBodyExtension"),
            (162, "ForbiddenArmorBodyExtension"), (163, "GladiatorBreastplateBodyExtension"), (164, "BeeBreastplateBodyExtension"), (165, "ReaperRobe"),
            (166, "BrideOfFrankensteinDress"), (167, "WitchDress"), (168, "PrincessDress"), (169, "GhostShirt"),
            (170, "DTownBreastplateBodyExtension"), (171, "RaincoatMaleBodyExtension"), (172, "RaincoatFemaleBodyExtension"), (173, "ObsidianLongcoatBodyExtension"),
            (174, "ApprenticeDarkBodyExtension"), (175, "TikiShirtBodyExtensionMale"), (176, "TikiShirtBodyExtensionFemale"), (177, "MaidBodyExtensionFemale"),
            (178, "MaidBodyExtensionMale"), (179, "MaidFemale"), (180, "MaidMale"), (181, "MaidAltBodyExtensionFemale"),
            (182, "MaidAltBodyExtensionMale"), (183, "MaidAltFemale"), (184, "MaidAltMale"), (185, "Golf"),
            (186, "WitchDressBodyExtension"), (187, "AmberRobe"), (188, "GameMasterPants"), (189, "StarPrincessDress"),
            (190, "ChefPants"), (191, "SuperHeroTightsMale"), (192, "SuperHeroTightsFemale"), (193, "PrettyPinkDressPantsMale"),
            (194, "PrettyPinkDressPantsFemale"), (195, "PrettyPinkDressSkirt"), (196, "UndertakerCoat"), (197, "FuneralPantsMale"),
            (198, "FuneralPantsFemale"), (199, "VictorianGothDressExtension"), (200, "GhostarShirtExtensionFemale"), (201, "GhostarShirtExtensionMale"),
            (202, "GhostarLegsFemale"), (203, "GhostarLegsMale"), (204, "DrManFlyLabCoatLegs"), (205, "ButcherPants"),
            (206, "SafemanSunDressExtension"), (207, "SafemanDressLeggingsFemale"), (208, "SafemanDressLeggingsMale"), (209, "FoodBarbarianGreaves"),
            (210, "GroxTheGreatGreaves"), (211, "MushroomPants"), (212, "AncientHallowedGreaves"), (213, "CrystalNinjaLeggings"),
            (214, "GraduationGownBlueExtension"), (215, "GraduationGownMaroonExtension"), (216, "GraduationGownBlackExtension"), (217, "MoonLordLegs"),
            (218, "PlaguebringerGreaves"), (219, "RoninPantsMale"), (220, "RoninPantsFemale"), (221, "RoninShirtExtension"),
            (222, "TimelessTravelerBottom"), (223, "TimelessTravelerRobeExtension"), (224, "FloretProtectorLegs"), (225, "CapricornLegs"),
            (226, "CapricornTail"), (227, "TVHeadPants"), (228, "RoyalDressBottom"), (229, "FlinxFurCoatExtension"),
            (230, "PrincePants"), (231, "WilsonPants"), (232, "WillowSkirtMale"), (233, "WillowSkirtFemale"),
            (234, "AshWoodGreaves"), (235, "LincolnsPants"), (236, "DeadCellsBeheadedLegsMale"), (237, "ChickenBonesLegs"),
            (238, "ChickenBonesRobeExtension"), (239, "ChickenBonesRobeExtensionBack"), (240, "UpgradedMiningLegs"), (241, "UpgradedFishingLegs"),
            (242, "ChippysLegs"), (243, "BlueBikiniLegs"), (244, "RedSwimsuitExtension"), (245, "GreenSwimshorts"),
            (246, "GraySwimshorts"), (247, "HeroicisLegs"), (248, "DeadCellsBeheadedLegsFemale"), (249, "LilacDuskLegsMale"),
            (250, "LilacDuskLegsFemale"), (251, "KazzymodusLeggings"), (252, "PalworldPalMetalArmorLegs"), (253, "LunasLegs"),
        ];
        assert_eq!(ARMOR_LEGS, legs, "ArmorIDs.Legs walk");
        assert_eq!(ARMOR_LEGS_COUNT, 254);
        // ArmorIDs.HandOn (`ArmorIDs.cs`, 34 named constants, Count = 33).
        let handon: &[(i32, &str)] = &[
            (1, "ManaRegenerationBand"), (2, "BandofRegeneration"), (3, "BandofStarpower"), (4, "CharmofMyths"),
            (5, "FeralClaws"), (6, "FireGauntlet"), (7, "HandWarmer"), (8, "MagicCuffs"),
            (9, "MechanicalGlove"), (10, "PowerGlove"), (11, "MasterNinjaGear"), (11, "TigerClimbingGear"),
            (11, "ClimbingClaws"), (12, "Shackle"), (13, "SunStone"), (14, "MoonStone"),
            (15, "TitanGlove"), (16, "DiamondRing"), (17, "CelestialCuffs"), (18, "YoyoGlove"),
            (19, "HuntressBuckler"), (20, "BersekerGlove"), (21, "FrogWebbing"), (22, "BoneGlove"),
            (23, "HandOfCreation"), (24, "LavaCharm"), (25, "WickedClaws"), (26, "CatalystBand"),
            (27, "SilverBracer"), (28, "SnakeBand"), (29, "WickedArmlet"), (30, "OuroborosRing"),
            (31, "TwilightGrasp"), (32, "ArmletOfRuin"),
        ];
        assert_eq!(ARMOR_HANDON, handon, "ArmorIDs.HandOn walk");
        assert_eq!(ARMOR_HANDON_COUNT, 33);
        // ArmorIDs.HandOff (`ArmorIDs.cs`, 20 named constants, Count = 19).
        let handoff: &[(i32, &str)] = &[
            (1, "FireGauntlet"), (2, "HandWarmer"), (3, "MagicCuffs"), (4, "MechanicalGlove"),
            (5, "PowerGlove"), (6, "MasterNinjaGear"), (6, "TigerClimbingGear"), (6, "ClimbingClaws"),
            (7, "Shackle"), (8, "TitanGlove"), (9, "FeralClaws"), (10, "CelestialCuffs"),
            (11, "YoyoGlove"), (12, "BersekerGlove"), (13, "FrogWebbing"), (14, "BoneGlove"),
            (15, "HandOfCreation"), (16, "WickedClaws"), (17, "SilverBracer"), (18, "TwilightGrasp"),
        ];
        assert_eq!(ARMOR_HANDOFF, handoff, "ArmorIDs.HandOff walk");
        assert_eq!(ARMOR_HANDOFF_COUNT, 19);
        // ArmorIDs.Back (`ArmorIDs.cs`, 41 named constants, Count = 42).
        let back: &[(i32, &str)] = &[
            (1, "BeeCloak"), (2, "StarCloak"), (3, "CrimsonCloak"), (4, "MysteriousCape"),
            (5, "RedCape"), (6, "WinterCape"), (7, "MagicQuiver"), (8, "ArchitectGizmoPack"),
            (9, "HivePack"), (10, "AnglerTackleBag"), (11, "ApprenticeDark"), (12, "RedRidingHuntress"),
            (13, "ShinobiInfiltrator"), (14, "ManaCloak"), (15, "MoltenQuiver"), (16, "StalkersQuiver"),
            (17, "ClothiersJacket"), (18, "SpaceCreatureShirt"), (19, "FoxShirt"), (20, "VampireShirt"),
            (21, "CatShirt"), (22, "SuperHeroCostumeMale"), (23, "SuperHeroCostumeFemale"), (24, "HunterCloak"),
            (25, "DogTail"), (26, "FoxTail"), (27, "LizardTail"), (28, "BunnyTail"),
            (29, "HallowedCape"), (30, "PlaguebringerCloak"), (31, "RoninCloak"), (32, "FloretProtecterChestplate"),
            (33, "LavaproofTackleBag"), (34, "PrinceCape"), (35, "HandOfCreation"), (36, "ShimmerCloak"),
            (37, "ChickenBonesRobe"), (38, "ChippysWings"), (39, "LunasCloak"), (40, "PhoenixQuiver"),
            (41, "DruidicSerpentCloak"),
        ];
        assert_eq!(ARMOR_BACK, back, "ArmorIDs.Back walk");
        assert_eq!(ARMOR_BACK_COUNT, 42);
        // ArmorIDs.Front (`ArmorIDs.cs`, 17 named constants, Count = 18).
        let front: &[(i32, &str)] = &[
            (1, "CrimsonCloak"), (2, "MysteriousCape"), (3, "RedCape"), (4, "WinterCape"),
            (5, "ManaCloak"), (6, "TaxCollectorsSuit"), (7, "VampireShirt"), (8, "HunterCloak"),
            (9, "PlaguebringerCloak"), (10, "RoninCloak"), (11, "PrinceCape"), (12, "ShimmerCloak"),
            (13, "DeadCellsBeheadedBody"), (14, "ChickenBonesRobe"), (15, "ChippysWings"), (16, "LunasCloak"),
            (17, "DruidicSerpentCloak"),
        ];
        assert_eq!(ARMOR_FRONT, front, "ArmorIDs.Front walk");
        assert_eq!(ARMOR_FRONT_COUNT, 18);
        // ArmorIDs.Shoe (`ArmorIDs.cs`, 31 named constants, Count = 31).
        let shoe: &[(i32, &str)] = &[
            (1, "Flipper"), (2, "WaterWalkingBoots"), (3, "Tabi"), (4, "TigerClimbingGear"),
            (4, "ShoeSpikes"), (5, "FlurryBoots"), (6, "HermesBoots"), (7, "IceSkates"),
            (8, "LavaWaders"), (9, "FrostsparkBoots"), (10, "LightningBoots"), (11, "ObsidianWaterWalkingBoots"),
            (12, "RocketBoots"), (13, "SpectreBoots"), (14, "MasterNinjaGear"), (15, "FrogLeg"),
            (16, "FlowerBoots"), (17, "SailfishBoots"), (18, "AmphibianBoots"), (19, "FairyBoots"),
            (20, "FrogFlipper"), (21, "SandBoots"), (22, "FlameWakerBoots"), (23, "HellfireTreads"),
            (24, "TerrasparkBoots"), (25, "GlassSlipperMale"), (26, "GlassSlipperFemale"), (27, "RollerSkates"),
            (28, "RollerSkatesGreen"), (29, "RollerSkatesWhite"), (30, "RollerSkatesPink"),
        ];
        assert_eq!(ARMOR_SHOE, shoe, "ArmorIDs.Shoe walk");
        assert_eq!(ARMOR_SHOE_COUNT, 31);
        // ArmorIDs.Waist (`ArmorIDs.cs`, 18 named constants, Count = 18).
        let waist: &[(i32, &str)] = &[
            (1, "CloudinaBottle"), (2, "CopperWatch"), (3, "GoldWatch"), (4, "PlatinumWatch"),
            (5, "Toolbelt"), (6, "ManaFlower"), (7, "SilverWatch"), (8, "TinWatch"),
            (9, "TungstenWatch"), (10, "MasterNinjaGear"), (10, "BlackBelt"), (11, "TsunamiinaBottle"),
            (12, "MonkBelt"), (13, "BlizzardinaBottle"), (14, "FartinaJar"), (15, "SandstorminaBottle"),
            (16, "TreasureMagnet"), (17, "MysticArtsSash"),
        ];
        assert_eq!(ARMOR_WAIST, waist, "ArmorIDs.Waist walk");
        assert_eq!(ARMOR_WAIST_COUNT, 18);
        // ArmorIDs.Wing (`ArmorIDs.cs`, 51 named constants, Count = 52).
        let wing: &[(i32, &str)] = &[
            (1, "DemonWings"), (2, "AngelWings"), (3, "RedsWings"), (4, "Jetpack"),
            (5, "ButterflyWings"), (6, "FairyWings"), (7, "HarpyWings"), (8, "BoneWings"),
            (9, "FlameWings"), (10, "FrozenWings"), (11, "SpectreWings"), (12, "SteampunkWings"),
            (13, "LeafWings"), (14, "BatWings"), (15, "BeeWings"), (16, "DTownsWings"),
            (17, "WillsWings"), (18, "CrownosWings"), (19, "CenxsWings"), (20, "TatteredFairyWings"),
            (21, "SpookyWings"), (22, "Hoverboard"), (23, "FestiveWings"), (24, "BeetleWings"),
            (25, "FinWings"), (26, "FishronWings"), (27, "MothronWings"), (28, "LazuresBarrierPlatform"),
            (29, "SolarWings"), (30, "VortexBooster"), (31, "NebulaMantle"), (32, "StardustWings"),
            (33, "Yoraiz0rsSpell"), (34, "JimsWings"), (35, "SkiphssPaws"), (36, "LokisWings"),
            (37, "BetsyWings"), (38, "ArkhalisWings"), (39, "LeinforsWings"), (40, "GhostarsWings"),
            (41, "SafemanWings"), (42, "FoodBarbarianWings"), (43, "GroxTheGreatWings"), (44, "RainbowWings"),
            (45, "LongTrailRainbowWings"), (46, "CreativeWings"), (47, "ChickenBonesWings"), (48, "ChippysWings"),
            (49, "HeroicisWings"), (50, "KazzymodusWings"), (51, "LunasWings"),
        ];
        assert_eq!(ARMOR_WING, wing, "ArmorIDs.Wing walk");
        assert_eq!(ARMOR_WING_COUNT, 52);
        // ArmorIDs.Shield (`ArmorIDs.cs`, 12 named constants, Count = 13).
        let shield: &[(i32, &str)] = &[
            (1, "CobaltShield"), (2, "PaladinsShield"), (3, "ObsidianShield"), (4, "AnkhShield"),
            (5, "ShieldofCthulhu"), (6, "SquireShield"), (7, "Frozen"), (8, "Hero"),
            (9, "BouncingShield"), (10, "SilverShield"), (11, "RoyalGuardHarness"), (12, "RestorationShield"),
        ];
        assert_eq!(ARMOR_SHIELD, shield, "ArmorIDs.Shield walk");
        assert_eq!(ARMOR_SHIELD_COUNT, 13);
        // ArmorIDs.Neck (`ArmorIDs.cs`, 14 named constants, Count = 15).
        let neck: &[(i32, &str)] = &[
            (1, "JellyfishNecklace"), (2, "CrossNecklace"), (3, "PanicNecklace"), (4, "PygmyNecklace"),
            (5, "StarVeil"), (6, "SweetheartNecklace"), (7, "SharkToothNecklace"), (8, "WormScarf"),
            (9, "ApprenticeScarf"), (10, "Stinger"), (11, "Magiluminescence"), (12, "MoltenCharm"),
            (13, "CrossedHeartNecklace"), (14, "SeraphNecklace"),
        ];
        assert_eq!(ARMOR_NECK, neck, "ArmorIDs.Neck walk");
        assert_eq!(ARMOR_NECK_COUNT, 15);
        // ArmorIDs.Face (`ArmorIDs.cs`, 23 named constants, Count = 24).
        let face: &[(i32, &str)] = &[
            (1, "NaturesGift"), (2, "ArcticDivingGear"), (3, "JellyfishDivingGear"), (4, "DivingGear"),
            (5, "Blindfold"), (6, "ObsidianRose"), (7, "AngelHalo"), (8, "JungleRose"),
            (9, "ArcaneFlower"), (10, "LavaSkull"), (11, "MoltenSkullRose"), (12, "ObsidianSkull"),
            (13, "ObsidianSkullRose"), (14, "SpectreGoggles"), (15, "LavaSkullAlt"), (16, "MoltenSkullRoseAlt"),
            (17, "ObsidianSkullAlt"), (18, "ObsidianSkullRoseAlt"), (19, "BoneHelm"), (20, "ReflectiveShades"),
            (21, "JimsDroneVisor"), (22, "WeldingMask"), (23, "ChippysHeadband"),
        ];
        assert_eq!(ARMOR_FACE, face, "ArmorIDs.Face walk");
        assert_eq!(ARMOR_FACE_COUNT, 24);
        // ArmorIDs.Balloon (`ArmorIDs.cs`, 19 named constants, Count = 20).
        let balloon: &[(i32, &str)] = &[
            (1, "BlizzardinaBalloon"), (2, "BlueHorseshoeBalloon"), (3, "BundleofBalloons"), (4, "CloudinaBalloon"),
            (5, "FartinaBalloon"), (6, "SandstorminaBalloon"), (7, "HoneyBalloon"), (8, "ShinyRedBalloon"),
            (9, "WhiteHorseshoeBalloon"), (10, "YellowHorseshoeBalloon"), (11, "BalloonPufferfish"), (12, "SharkronBalloon"),
            (13, "GreenHorseshoeBalloon"), (14, "AmberHorseshoeBalloon"), (15, "PinkHorseshoeBalloon"), (16, "BundledPartyBalloons"),
            (17, "BalloonAnimal"), (18, "RoyalScepter"), (19, "HorseshoeBundle"),
        ];
        assert_eq!(ARMOR_BALLOON, balloon, "ArmorIDs.Balloon walk");
        assert_eq!(ARMOR_BALLOON_COUNT, 20);
        // ArmorIDs.RocketBoots (`ArmorIDs.cs`, 7 named constants, no Count constant).
        let rocketboots: &[(i32, &str)] = &[
            (0, "None"), (1, "SimpleRocketBoots"), (2, "SpectreBoots"), (3, "FrostsparkBoots"),
            (4, "TerrasparkBoots"), (5, "HellfireTreads"), (6, "RedsLeggings"),
        ];
        assert_eq!(ARMOR_ROCKETBOOTS, rocketboots, "ArmorIDs.RocketBoots walk");
        // ArmorIDs.Beard (`ArmorIDs.cs`, 4 named constants, Count = 5).
        let beard: &[(i32, &str)] = &[
            (1, "GingerBeard"), (2, "WilsonBeardShort"), (3, "WilsonBeardLong"), (4, "WilsonBeardMagnificent"),
        ];
        assert_eq!(ARMOR_BEARD, beard, "ArmorIDs.Beard walk");
        assert_eq!(ARMOR_BEARD_COUNT, 5);
    }

    /// W4-c45 -- the DustID walk's full coverage: every one of the 207
    /// named constants (`DustID.cs`, 184 primary + the t_*/Gem aliases;
    /// the C#'s own unnamed gap bands stay gaps) pinned verbatim.
    /// WRITTEN NOT RUN (code-only wave).
    #[test]
    fn w4_c45_the_dust_walk_pins_every_csharp_constant() {
        let cs: &[(i32, &str)] = &[
            (0, "Dirt"), (1, "Stone"), (2, "Grass"), (3, "GrassBlades"),
            (4, "TintableDust"), (5, "Blood"), (6, "Torch"), (8, "Iron"),
            (9, "Copper"), (10, "Gold"), (11, "Silver"), (12, "LifeCrystal"),
            (13, "Glass"), (14, "Corruption"), (15, "JesterSparkleBlue"), (16, "Cloud"),
            (17, "CorruptPlants"), (18, "CorruptGibs"), (26, "Bone"), (27, "Shadowflame"),
            (29, "WaterCandle"), (30, "Web"), (31, "Smoke"), (32, "Sand"),
            (34, "UnderwaterBubble"), (35, "Lava"), (36, "Ash"), (40, "JunglePlants"),
            (43, "TintableDustLighted"), (47, "HallowedPlants"), (57, "JesterSparkleYellow"), (58, "PinkStarfury"),
            (59, "BlueTorch"), (60, "RedTorch"), (61, "GreenTorch"), (62, "PurpleTorch"),
            (63, "WhiteTorch"), (64, "YellowTorch"), (65, "DemonTorch"), (66, "RainbowTorch"),
            (68, "BlueCrystalShard"), (69, "PinkCrystalShard"), (70, "PurpleCrystalShard"), (75, "CursedTorch"),
            (80, "Ice"), (81, "Tin"), (82, "Lead"), (83, "Tungsten"),
            (84, "Platinum"), (93, "GreenMoss"), (94, "BrownMoss"), (95, "RedMoss"),
            (96, "BlueMoss"), (97, "PurpleMoss"), (107, "Terra"), (110, "PureSpray"),
            (111, "HallowSpray"), (112, "CorruptSpray"), (113, "MushroomSpray"), (114, "CrimsonSpray"),
            (115, "Crimson"), (125, "CrimsonPlants"), (127, "Flare"), (135, "IceTorch"),
            (139, "Confetti"), (143, "TintablePaint"), (152, "Honey"), (156, "UltraBrightTorch"),
            (157, "Chlorophyte"), (158, "OrangeTorch"), (160, "BlueGreenElectricity"), (162, "HeatRay"),
            (166, "PlanteraPetal"), (167, "PlanteraGrass"), (168, "PlanteraBulb"), (169, "IchorTorch"),
            (170, "IchorSplash"), (171, "Spider"), (173, "Shadowbeam"), (174, "InfernoFlame"),
            (184, "Eater"), (185, "FrostHydra"), (187, "BlueFlare"), (197, "SnowflakeIce"),
            (219, "Fireworks"), (226, "Electric"), (227, "MartianBlood"), (228, "GoldFlame"),
            (229, "Vortex"), (234, "BoneTorch"), (236, "Marble"), (237, "Mothron"),
            (238, "MothronEgg"), (239, "Silk"), (240, "Granite"), (241, "MarblePot"),
            (242, "PinkTorch"), (243, "PinkSlime"), (244, "CopperCoin"), (245, "SilverCoin"),
            (246, "GoldCoin"), (247, "PlatinumCoin"), (248, "EnchantedNightcrawler"), (249, "Grubby"),
            (250, "Sluggy"), (251, "Buggy"), (254, "CrystalPulse"), (255, "CrystalPulse2"),
            (256, "ToxicBubble"), (257, "BubbleBlock"), (258, "LavaMoss"), (259, "SolarFlare"),
            (260, "SparksMech"), (261, "AncientLight"), (262, "AmberBolt"), (263, "PortalBolt"),
            (264, "PortalBoltTrail"), (265, "LunarOre"), (266, "SomethingRed"), (267, "RainbowMk2"),
            (268, "Sandstorm"), (269, "Sandnado"), (270, "FlameBurst"), (271, "HealingPlus"),
            (272, "WitherLightning"), (273, "GreenBlood"), (274, "ApprenticeStorm"), (275, "DungeonBlue"),
            (276, "DungeonGreen"), (277, "DungeonPink"), (278, "FireworksRGB"), (279, "SilverFlame"),
            (280, "BeachShell"), (281, "RedStarfish"), (282, "PinkStarfish"), (283, "YellowStarfish"),
            (284, "FoodPiece"), (285, "GolfPaticle"), (286, "OrangeStainedGlass"), (287, "DesertPot"),
            (288, "DesertWater2"), (289, "SeaOatsOasis"), (290, "SeaOatsBeach"), (291, "OasisCactus"),
            (292, "YellowStarDust"), (293, "DesertTorch"), (294, "CoralTorch"), (295, "CorruptTorch"),
            (296, "CrimsonTorch"), (297, "HallowedTorch"), (298, "JungleTorch"), (299, "KryptonMoss"),
            (300, "XenonMoss"), (301, "ArgonMoss"), (302, "Terragrim"), (303, "SteampunkSteam"),
            (304, "Firefly"), (305, "VioletMoss"), (306, "SparkForLightDisc"), (307, "MushroomTorch"),
            (308, "ShimmerSplash"), (309, "ShimmerSpark"), (310, "ShimmerTorch"), (311, "SandSpray"),
            (312, "SnowSpray"), (313, "DirtSpray"), (314, "LunarRust"), (315, "DarkCelestial"),
            (316, "Astra"), (317, "CosmicEmber"), (318, "Cryocore"), (319, "Mercury"),
            (320, "StarRoyale"), (321, "Heavenforge"), (322, "Poop"), (323, "MoonBoulder"),
            (324, "ShimmerStream"), (325, "PinkPhaseblade"), (326, "LavaCloud"), (327, "StarCloud"),
            (328, "RainbowCloud"), (329, "BirdDroppings"), (330, "PrettyMirror"), (331, "TintableElectric"),
            (214, "t_BorealWood"), (4, "t_Slime"), (8, "t_SteampunkMetal"), (78, "t_LivingWood"),
            (147, "t_Honey"), (40, "t_Cactus"), (226, "t_Martian"), (23, "t_Meteor"),
            (240, "t_Granite"), (236, "t_Marble"), (68, "t_Crystal"), (10, "t_Golden"),
            (78, "t_PearlWood"), (148, "t_Lihzahrd"), (5, "t_Flesh"), (80, "t_Frozen"),
            (86, "GemAmethyst"), (87, "GemTopaz"), (88, "GemSapphire"), (89, "GemEmerald"),
            (90, "GemRuby"), (91, "GemDiamond"), (138, "GemAmber"),
        ];
        assert_eq!(DUST_ID, cs, "the DustID walk");
        assert_eq!(DUST_COUNT, 332, "`DustID.Count = 332` (`DustID.cs:373`)");
    }

    /// W4-c45 -- `SoundID`'s two size counters (`SoundID.cs:414`/`:838`
    /// -- the audit's SoundID row had no Rust carrier for them) and the
    /// generated 506-style table's coverage of every C# field name.
    /// WRITTEN NOT RUN (code-only wave).
    #[test]
    fn w4_c45_the_sound_counters_and_field_coverage() {
        // `SoundID.NPCDeathCount = 69` (`SoundID.cs:414`) -- the case-4
        // playing guard's bound (`audio.rs` reads 10 instances).
        assert_eq!(NPC_DEATH_COUNT, 69);
        // `SoundID.ItemSoundCount = 211` (`SoundID.cs:838`).
        assert_eq!(ITEM_SOUND_COUNT, 211);
        // Every one of the C#'s 506 `LegacySoundStyle` fields
        // has a row in the generated table (the S1-E-21 wave-A walk).
        assert_eq!(crate::soundid::SOUND_STYLES.len(), 506);
        let names: Vec<&str> = crate::soundid::SOUND_STYLES.iter().map(|s| s.name).collect();
        let cs_fields: &[&str] = &[
            "NPCHit1", "NPCHit2", "NPCHit3", "NPCHit4", "NPCHit5", "NPCHit6",
            "NPCHit7", "NPCHit8", "NPCHit9", "NPCHit10", "NPCHit11", "NPCHit12",
            "NPCHit13", "NPCHit14", "NPCHit15", "NPCHit16", "NPCHit17", "NPCHit18",
            "NPCHit19", "NPCHit20", "NPCHit21", "NPCHit22", "NPCHit23", "NPCHit24",
            "NPCHit25", "NPCHit26", "NPCHit27", "NPCHit28", "NPCHit29", "NPCHit30",
            "NPCHit31", "NPCHit32", "NPCHit33", "NPCHit34", "NPCHit35", "NPCHit36",
            "NPCHit37", "NPCHit38", "NPCHit39", "NPCHit40", "NPCHit41", "NPCHit42",
            "NPCHit43", "NPCHit44", "NPCHit45", "NPCHit46", "NPCHit47", "NPCHit48",
            "NPCHit49", "NPCHit50", "NPCHit51", "NPCHit52", "NPCHit53", "NPCHit54",
            "NPCHit55", "NPCHit56", "NPCHit57", "NPCHit58", "NPCDeath1", "NPCDeath2",
            "NPCDeath3", "NPCDeath4", "NPCDeath5", "NPCDeath6", "NPCDeath7", "NPCDeath8",
            "NPCDeath9", "NPCDeath10", "NPCDeath11", "NPCDeath12", "NPCDeath13", "NPCDeath14",
            "NPCDeath15", "NPCDeath16", "NPCDeath17", "NPCDeath18", "NPCDeath19", "NPCDeath20",
            "NPCDeath21", "NPCDeath22", "NPCDeath23", "NPCDeath24", "NPCDeath25", "NPCDeath26",
            "NPCDeath27", "NPCDeath28", "NPCDeath29", "NPCDeath30", "NPCDeath31", "NPCDeath32",
            "NPCDeath33", "NPCDeath34", "NPCDeath35", "NPCDeath36", "NPCDeath37", "NPCDeath38",
            "NPCDeath39", "NPCDeath40", "NPCDeath41", "NPCDeath42", "NPCDeath43", "NPCDeath44",
            "NPCDeath45", "NPCDeath46", "NPCDeath47", "NPCDeath48", "NPCDeath49", "NPCDeath50",
            "NPCDeath51", "NPCDeath52", "NPCDeath53", "NPCDeath54", "NPCDeath55", "NPCDeath56",
            "NPCDeath57", "NPCDeath58", "NPCDeath59", "NPCDeath60", "NPCDeath61", "NPCDeath62",
            "NPCDeath63", "NPCDeath64", "NPCDeath65", "NPCDeath66", "NPCDeath67", "NPCDeath68",
            "Item1", "Item2", "Item3", "Item4", "Item5", "Item6",
            "Item7", "Item8", "Item9", "Item10", "Item11", "Item12",
            "Item13", "Item14", "Item15", "Item16", "Item17", "Item18",
            "Item19", "Item20", "Item21", "Item22", "Item23", "Item24",
            "Item25", "Item26", "Item27", "Item28", "Item29", "Item30",
            "Item31", "Item32", "Item33", "Item34", "Item35", "Item36",
            "Item37", "Item38", "Item39", "Item40", "Item41", "Item42",
            "Item43", "Item44", "Item45", "Item46", "Item47", "Item48",
            "Item49", "Item50", "Item51", "Item52", "Item53", "Item54",
            "Item55", "Item56", "Item57", "Item58", "Item59", "Item60",
            "Item61", "Item62", "Item63", "Item64", "Item65", "Item66",
            "Item67", "Item68", "Item69", "Item70", "Item71", "Item72",
            "Item73", "Item74", "Item75", "Item76", "Item77", "Item78",
            "Item79", "Item80", "Item81", "Item82", "Item83", "Item84",
            "Item85", "Item86", "Item87", "Item88", "Item89", "Item90",
            "Item91", "Item92", "Item93", "Item94", "Item95", "Item96",
            "Item97", "Item98", "Item99", "Item100", "Item101", "Item102",
            "Item103", "Item104", "Item105", "Item106", "Item107", "Item108",
            "Item109", "Item110", "Item111", "Item112", "Item113", "Item113_Quiet",
            "Item114", "Item115", "Item116", "Item117", "Item118", "Item119",
            "Item120", "Item121", "Item122", "Item123", "Item124", "Item125",
            "Item126", "Item127", "Item128", "Item129", "Item130", "Item131",
            "Item132", "Item133", "Item134", "Item135", "Item136", "Item137",
            "Item138", "Item139", "Item140", "Item141", "Item142", "Item143",
            "Item144", "Item145", "Item146", "Item147", "Item148", "Item149",
            "Item150", "Item151", "Item152", "Item153", "Item154", "Item155",
            "Item156", "Item157", "Item158", "Item159", "Item160", "Item161",
            "Item162", "Item163", "Item164", "Item165", "Item166", "Item167",
            "Item168", "Item169", "Item170", "Item171", "Item172", "Item173",
            "Item174", "Item175", "Item176", "Item177", "Item178", "Item179",
            "Item180", "Item181", "Item182", "Item183", "Item184", "Item185",
            "Item186", "Item187", "Item188", "Item189", "Item190", "Item191",
            "Item192", "Item193", "Item194", "Item195", "Item196", "Item197",
            "Item198", "Item199", "MysticBloom", "GlacierFang_Muzzle", "Unused", "ArcSurge",
            "LightningStrikeHit", "StackableItem8ForRubyStaff", "PyroclasticStone", "ArmletOfRuin", "Unused2", "Unused3",
            "GlacierFang_Charging", "DD2_GoblinBomb", "AchievementComplete", "BlizzardInsideBuildingLoop", "BlizzardStrongLoop", "LiquidsHoneyWater",
            "LiquidsHoneyLava", "LiquidsWaterLava", "DD2_BallistaTowerShot", "DD2_ExplosiveTrapExplode", "DD2_FlameburstTowerShot", "DD2_LightningAuraZap",
            "DD2_DefenseTowerSpawn", "DD2_BetsyDeath", "DD2_BetsyFireballShot", "DD2_BetsyFireballImpact", "DD2_BetsyFlameBreath", "DD2_BetsyFlyingCircleAttack",
            "DD2_BetsyHurt", "DD2_BetsyScream", "DD2_BetsySummon", "DD2_BetsyWindAttack", "DD2_DarkMageAttack", "DD2_DarkMageCastHeal",
            "DD2_DarkMageDeath", "DD2_DarkMageHealImpact", "DD2_DarkMageHurt", "DD2_DarkMageSummonSkeleton", "DD2_DrakinBreathIn", "DD2_DrakinDeath",
            "DD2_DrakinHurt", "DD2_DrakinShot", "DD2_GoblinDeath", "DD2_GoblinHurt", "DD2_GoblinScream", "DD2_GoblinBomberDeath",
            "DD2_GoblinBomberHurt", "DD2_GoblinBomberScream", "DD2_GoblinBomberThrow", "DD2_JavelinThrowersAttack", "DD2_JavelinThrowersDeath", "DD2_JavelinThrowersHurt",
            "DD2_JavelinThrowersTaunt", "DD2_KoboldDeath", "DD2_KoboldExplosion", "DD2_KoboldHurt", "DD2_KoboldIgnite", "DD2_KoboldIgniteLoop",
            "DD2_KoboldScreamChargeLoop", "DD2_KoboldFlyerChargeScream", "DD2_KoboldFlyerDeath", "DD2_KoboldFlyerHurt", "DD2_LightningBugDeath", "DD2_LightningBugHurt",
            "DD2_LightningBugZap", "DD2_OgreAttack", "DD2_OgreDeath", "DD2_OgreGroundPound", "DD2_OgreHurt", "DD2_OgreRoar",
            "DD2_OgreSpit", "DD2_SkeletonDeath", "DD2_SkeletonHurt", "DD2_SkeletonSummoned", "DD2_WitherBeastAuraPulse", "DD2_WitherBeastCrystalImpact",
            "DD2_WitherBeastDeath", "DD2_WitherBeastHurt", "DD2_WyvernDeath", "DD2_WyvernHurt", "DD2_WyvernScream", "DD2_WyvernDiveDown",
            "DD2_EtherianPortalDryadTouch", "DD2_EtherianPortalIdleLoop", "DD2_EtherianPortalOpen", "DD2_EtherianPortalSpawnEnemy", "DD2_CrystalCartImpact", "DD2_DefeatScene",
            "DD2_WinScene", "DD2_BetsysWrathShot", "DD2_BetsysWrathImpact", "DD2_BookStaffCast", "DD2_BookStaffTwisterLoop", "DD2_GhastlyGlaiveImpactGhost",
            "DD2_GhastlyGlaivePierce", "DD2_MonkStaffGroundImpact", "DD2_MonkStaffGroundMiss", "DD2_MonkStaffSwing", "DD2_PhantomPhoenixShot", "DD2_SonicBoomBladeSlash",
            "DD2_SkyDragonsFuryCircle", "DD2_SkyDragonsFuryShot", "DD2_SkyDragonsFurySwing", "PlayerHurt1", "PlayerHurt2", "LucyTheAxeTalk",
            "DeerclopsHit", "DeerclopsDeath", "DeerclopsScream", "DeerclopsIceAttack", "DeerclopsRubbleAttack", "DeerclopsStep",
            "ChesterOpen", "ChesterClose", "AbigailSummon", "AbigailCry", "AbigailAttack", "AbigailUpgrade",
            "GlommerBounce", "DSTMaleHurt", "DSTFemaleHurt", "JimsDrone", "RCCar", "VampireSizzle",
            "RainbowBoulder", "MenuAccept", "Hungry", "PalSummon", "PalCattiva", "PalCattivaPain",
            "PalCattivaJoy", "PalChillet", "PalChilletJoy", "PalChilletAttack", "PalFoxparks", "PalFoxparksPain",
            "PalFoxparksJoy", "PalFoxparksAttack", "PalDigtoise", "PalDigtoiseJoy", "FoxparksFlame", "LeafBlower",
            "DeadCellsBarrelLauncherFire", "DeadCellsBarrelLauncherExplode", "DeadCellsMushroomSummon", "DeadCellsMushroomLand", "DeadCellsMushroomJump", "DeadCellsMushroomExplode",
            "DeadCellsFlintCharge", "DeadCellsFlintRelease", "DeadCellsFlintWave", "MeteorShower", "BestReforge", "TrashItem",
            "InstantThunder", "SonarPotion", "StatueMimicScare", "StatueMimicJump", "StatueMimicLaugh", "DefaultPlayerHurt",
            "BellHurt", "ChickenHurt", "ChickenHurtRare", "FrogHurt", "GoatHurt", "RetroHurt",
            "RetroDeath", "CatHurt", "DogHurt", "TurkeyHurt", "GoblinHurt", "CrowHurt",
            "BalloonHurt", "BalloonDeath", "UndeadHurt", "VampireHurt", "FairyHurt", "FishSplash",
            "EOWDiggin", "BombFuse",
        ];
        assert_eq!(names, cs_fields, "the SoundID field walk, ctor order");

    }

    /// W4-d115 lane 19 — the ImmunityCooldownID table + the four sets
    /// verbatim (`ID/ImmunityCooldownID.cs:29-35`, ids `:48-62`).
    #[test]
    fn w4_d115_lane19_the_immunity_cooldown_table_matches_the_csharp() {
        assert_eq!(IMMUNITY_COOLDOWN_ID.len(), 7, "the seven ids");
        assert_eq!(IMMUNITY_COOLDOWN_COUNT, 6, "Count excludes General's -1");
        assert_eq!(IMMUNITY_COOLDOWN_ID[0], (-1, "General"));
        assert_eq!(IMMUNITY_COOLDOWN_ID[6], (5, "PaladinsShield"));
        // The array-backed ids are 0..Count (the BoolSet's +1 shift).
        for &(id, _) in &IMMUNITY_COOLDOWN_ID[1..] {
            assert!((0..IMMUNITY_COOLDOWN_COUNT).contains(&id));
        }
        // Retaliate = {General, BossNoCheese, PaladinsShield} (`:29`).
        for &(id, _) in IMMUNITY_COOLDOWN_ID {
            assert_eq!(immunity_retaliate(id), matches!(id, -1 | 1 | 5), "id {id}");
        // Counter = TeamDamageShare = {General, BossNoCheese} (`:31-33`).
            assert_eq!(immunity_counter(id), matches!(id, -1 | 1), "id {id}");
            assert_eq!(immunity_team_damage_share(id), matches!(id, -1 | 1), "id {id}");
        // ImmuneTimerOnlyLimitsEffects = {PaladinsShield} (`:35`).
            assert_eq!(immunity_timer_only_limits_effects(id), id == 5, "id {id}");
        }
        // The port's lane membership census: lava/tile/bug-net are NOT
        // Retaliate members (their counters never queue a retaliate).
        assert!(!immunity_retaliate(0), "TileContactDamage");
        assert!(!immunity_retaliate(3), "WrongBugNet");
        assert!(!immunity_retaliate(4), "Lava");
        assert!(!immunity_retaliate(2), "LegacyUnused2 (the DD2-ogre slam lane, not Retaliate)");
    }

    /// W4-d115 wiring round — the `Item.neckSlot` census: all fourteen
    /// assignments (`Item.cs:6891..39882`), each slot in 1..15, every
    /// `ArmorIDs.Neck` slot 1..14 covered exactly once, and the lookup
    /// defaults −1 for a non-neck item.
    #[test]
    fn w4_d115_wiring_the_neck_slot_census_covers_every_assignment() {
        assert_eq!(ITEM_NECK_SLOT.len(), 14, "the fourteen neckSlot assignments");
        let mut slots: Vec<i32> = ITEM_NECK_SLOT.iter().map(|&(_, s)| s).collect();
        slots.sort_unstable();
        assert_eq!(slots, (1..15).collect::<Vec<_>>(), "slots 1..14 exactly once");
        // The Cross Necklace rides slot 2 (the dodge family's item).
        assert_eq!(item_neck_slot(554), 2);
        assert_eq!(item_neck_slot(3224), 8, "the Worm Scarf");
        assert_eq!(item_neck_slot(6180), 14, "the Seraph Necklace");
        // Non-neck items default −1 (Item.cs:224: neckSlot).
        assert_eq!(item_neck_slot(963), -1, "the Black Belt has no neckSlot");
        assert_eq!(item_neck_slot(0), -1);
        // Every row's item exists in the registry and is an accessory.
        for &(kind, slot) in ITEM_NECK_SLOT {
            let d = crate::registry::get(kind).unwrap_or_else(|| panic!("item {kind}"));
            assert!(d.accessory, "item {kind} is an accessory");
            // The generated `ItemDef` carries the same field (`itemdata.rs`);
            // the table is a witness, so the two must not drift.
            assert_eq!(d.neck_slot, slot as i16, "item {kind} neck_slot");
        }
    }
}

// balance-close (union shared delimiter)
