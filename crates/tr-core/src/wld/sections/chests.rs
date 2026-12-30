//! Section 4 (pointer 3): chests — `WorldFile.SaveChests:1632` (write) /
//! `WorldFile.LoadChests:2754` (read).
//!
//! Wire shape: `i16 count` of survivors, then per chest `(i32 x, i32 y,
//! string name, i32 maxItems)` (the `maxItems` field from version 294; older
//! files carry one shared slot-count `i16` before the loop), then per slot a
//! bare `i16 0` for air or a banned item, else `i16 stack` followed — only
//! when the stack is positive — by `(i32 type, u8 prefix)`.
//!
//! **Save-side contract:** `write` reads [`SectionData`], so the caller
//! materializes the bag from the app store with the tr-app `chest` module
//! (`crates/tr-app/src/chest.rs`: `chest::to_wld`) before invoking
//! `wld::to_bytes`/`wld::save`, and runs the anchor pre-pass
//! (`chest::destroy_invalid_anchors`) first — a world whose chests were loaded
//! from a `.wld` must not save an empty section.
//!
//! The file is untrusted input: nothing here pre-allocates from a hostile
//! count, a record count above [`MAX_CHESTS`] or a negative `maxItems` is
//! refused rather than trusted (a negative chest count reads as zero chests,
//! as the C# loop does), and every arm mirrors a C# branch so a crafted
//! stream cannot desynchronise the cursor.

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};

/// `Chest.DefaultMaxItems` (`Chest.cs:58`): the per-chest slot count a chest
/// carries until the file says otherwise.
pub const DEFAULT_MAX_ITEMS: i32 = 40;
/// `Chest.AbsoluteMaxItemsWeCanEverReachInAChestForNow` (`Chest.cs:60`): the
/// vanilla ceiling on a `Resize` (`Chest.cs:114-126`). The reader accepts any
/// non-negative `maxItems` (the C# `Array.Resize` only refuses a negative
/// size); this is simply the size vanilla itself never exceeds.
pub const ABSOLUTE_MAX_ITEMS: i32 = 200;
/// `ItemID.Count` (`ItemID.cs:13936`): `Item.SetDefaults` folds any id at or
/// past this bound to type 0 (`Item.cs:40861-40864`).
pub const ITEM_COUNT: i32 = 6196;
/// `Main.maxChests` (`Main.cs:1116`) — the array `SaveChests`/`LoadChests`
/// index; a file claiming more chests than slots is not a vanilla file
/// (the C# would throw `IndexOutOfRangeException`).
pub const MAX_CHESTS: i16 = 8000;

/// `ItemID.FromLegacyName` (`ID/ItemID.cs:14654-14718`): the legacy pre-v38
/// item-name remaps, then the generated `GenerateLegacyItemDictionary`
/// (`ID/ItemID.cs:13940-14596`). An unknown name returns 0 (air), as C#.
pub fn legacy_item_kind(name: &str, release: i32) -> i32 {
    let mut name = name;
    if release <= 4 {
        name = match name {
            "Cobalt Helmet" => "Jungle Hat",
            "Cobalt Breastplate" => "Jungle Shirt",
            "Cobalt Greaves" => "Jungle Pants",
            other => other,
        };
    }
    if release <= 13 && name == "Jungle Rose" {
        name = "Jungle Spores";
    }
    if release <= 20 {
        name = match name {
            "Gills potion" => "Gills Potion",
            "Thorn Chakrum" => "Thorn Chakram",
            "Ball 'O Hurt" => "Ball O' Hurt",
            other => other,
        };
    }
    if release <= 41 && name == "Iron Chain" {
        name = "Chain";
    }
    if release <= 44 && name == "Orb of Light" {
        name = "Shadow Orb";
    }
    if release <= 46 {
        if name == "Black Dye" {
            name = "Black Thread";
        }
        if name == "Green Dye" {
            name = "Green Thread";
        }
    }
    LEGACY_ITEM_NAMES
        .iter()
        .find(|&&(n, _)| n == name)
        .map_or(0, |&(_, id)| id)
}

/// `ItemID.GenerateLegacyItemDictionary` (`ID/ItemID.cs:13940-14596`).
const LEGACY_ITEM_NAMES: &[(&str, i32)] = &[
    ("Iron Pickaxe", 1), ("Dirt Block", 2), ("Stone Block", 3), ("Iron Broadsword", 4),
    ("Mushroom", 5), ("Iron Shortsword", 6), ("Iron Hammer", 7), ("Torch", 8),
    ("Wood", 9), ("Iron Axe", 10), ("Iron Ore", 11), ("Copper Ore", 12),
    ("Gold Ore", 13), ("Silver Ore", 14), ("Copper Watch", 15), ("Silver Watch", 16),
    ("Gold Watch", 17), ("Depth Meter", 18), ("Gold Bar", 19), ("Copper Bar", 20),
    ("Silver Bar", 21), ("Iron Bar", 22), ("Gel", 23), ("Wooden Sword", 24),
    ("Wooden Door", 25), ("Stone Wall", 26), ("Acorn", 27), ("Lesser Healing Potion", 28),
    ("Life Crystal", 29), ("Dirt Wall", 30), ("Bottle", 31), ("Wooden Table", 32),
    ("Furnace", 33), ("Wooden Chair", 34), ("Iron Anvil", 35), ("Work Bench", 36),
    ("Goggles", 37), ("Lens", 38), ("Wooden Bow", 39), ("Wooden Arrow", 40),
    ("Flaming Arrow", 41), ("Shuriken", 42), ("Suspicious Looking Eye", 43), ("Demon Bow", 44),
    ("War Axe of the Night", 45), ("Light's Bane", 46), ("Unholy Arrow", 47), ("Chest", 48),
    ("Band of Regeneration", 49), ("Magic Mirror", 50), ("Jester's Arrow", 51), ("Angel Statue", 52),
    ("Cloud in a Bottle", 53), ("Hermes Boots", 54), ("Enchanted Boomerang", 55), ("Demonite Ore", 56),
    ("Demonite Bar", 57), ("Heart", 58), ("Corrupt Seeds", 59), ("Vile Mushroom", 60),
    ("Ebonstone Block", 61), ("Grass Seeds", 62), ("Sunflower", 63), ("Vilethorn", 64),
    ("Starfury", 65), ("Purification Powder", 66), ("Vile Powder", 67), ("Rotten Chunk", 68),
    ("Worm Tooth", 69), ("Worm Food", 70), ("Copper Coin", 71), ("Silver Coin", 72),
    ("Gold Coin", 73), ("Platinum Coin", 74), ("Fallen Star", 75), ("Copper Greaves", 76),
    ("Iron Greaves", 77), ("Silver Greaves", 78), ("Gold Greaves", 79), ("Copper Chainmail", 80),
    ("Iron Chainmail", 81), ("Silver Chainmail", 82), ("Gold Chainmail", 83), ("Grappling Hook", 84),
    ("Chain", 85), ("Shadow Scale", 86), ("Piggy Bank", 87), ("Mining Helmet", 88),
    ("Copper Helmet", 89), ("Iron Helmet", 90), ("Silver Helmet", 91), ("Gold Helmet", 92),
    ("Wood Wall", 93), ("Wood Platform", 94), ("Flintlock Pistol", 95), ("Musket", 96),
    ("Musket Ball", 97), ("Minishark", 98), ("Iron Bow", 99), ("Shadow Greaves", 100),
    ("Shadow Scalemail", 101), ("Shadow Helmet", 102), ("Nightmare Pickaxe", 103), ("The Breaker", 104),
    ("Candle", 105), ("Copper Chandelier", 106), ("Silver Chandelier", 107), ("Gold Chandelier", 108),
    ("Mana Crystal", 109), ("Lesser Mana Potion", 110), ("Band of Starpower", 111), ("Flower of Fire", 112),
    ("Magic Missile", 113), ("Dirt Rod", 114), ("Shadow Orb", 115), ("Meteorite", 116),
    ("Meteorite Bar", 117), ("Hook", 118), ("Flamarang", 119), ("Molten Fury", 120),
    ("Fiery Greatsword", 121), ("Molten Pickaxe", 122), ("Meteor Helmet", 123), ("Meteor Suit", 124),
    ("Meteor Leggings", 125), ("Bottled Water", 126), ("Space Gun", 127), ("Rocket Boots", 128),
    ("Gray Brick", 129), ("Gray Brick Wall", 130), ("Red Brick", 131), ("Red Brick Wall", 132),
    ("Clay Block", 133), ("Blue Brick", 134), ("Blue Brick Wall", 135), ("Chain Lantern", 136),
    ("Green Brick", 137), ("Green Brick Wall", 138), ("Pink Brick", 139), ("Pink Brick Wall", 140),
    ("Gold Brick", 141), ("Gold Brick Wall", 142), ("Silver Brick", 143), ("Silver Brick Wall", 144),
    ("Copper Brick", 145), ("Copper Brick Wall", 146), ("Spike", 147), ("Water Candle", 148),
    ("Book", 149), ("Cobweb", 150), ("Necro Helmet", 151), ("Necro Breastplate", 152),
    ("Necro Greaves", 153), ("Bone", 154), ("Muramasa", 155), ("Cobalt Shield", 156),
    ("Aqua Scepter", 157), ("Lucky Horseshoe", 158), ("Shiny Red Balloon", 159), ("Harpoon", 160),
    ("Spiky Ball", 161), ("Ball O' Hurt", 162), ("Blue Moon", 163), ("Handgun", 164),
    ("Water Bolt", 165), ("Bomb", 166), ("Dynamite", 167), ("Grenade", 168),
    ("Sand Block", 169), ("Glass", 170), ("Sign", 171), ("Ash Block", 172),
    ("Obsidian", 173), ("Hellstone", 174), ("Hellstone Bar", 175), ("Mud Block", 176),
    ("Sapphire", 177), ("Ruby", 178), ("Emerald", 179), ("Topaz", 180),
    ("Amethyst", 181), ("Diamond", 182), ("Glowing Mushroom", 183), ("Star", 184),
    ("Ivy Whip", 185), ("Breathing Reed", 186), ("Flipper", 187), ("Healing Potion", 188),
    ("Mana Potion", 189), ("Blade of Grass", 190), ("Thorn Chakram", 191), ("Obsidian Brick", 192),
    ("Obsidian Skull", 193), ("Mushroom Grass Seeds", 194), ("Jungle Grass Seeds", 195), ("Wooden Hammer", 196),
    ("Star Cannon", 197), ("Blue Phaseblade", 198), ("Red Phaseblade", 199), ("Green Phaseblade", 200),
    ("Purple Phaseblade", 201), ("White Phaseblade", 202), ("Yellow Phaseblade", 203), ("Meteor Hamaxe", 204),
    ("Empty Bucket", 205), ("Water Bucket", 206), ("Lava Bucket", 207), ("Jungle Rose", 208),
    ("Stinger", 209), ("Vine", 210), ("Feral Claws", 211), ("Anklet of the Wind", 212),
    ("Staff of Regrowth", 213), ("Hellstone Brick", 214), ("Whoopie Cushion", 215), ("Shackle", 216),
    ("Molten Hamaxe", 217), ("Flamelash", 218), ("Phoenix Blaster", 219), ("Sunfury", 220),
    ("Hellforge", 221), ("Clay Pot", 222), ("Nature's Gift", 223), ("Bed", 224),
    ("Silk", 225), ("Lesser Restoration Potion", 226), ("Restoration Potion", 227), ("Jungle Hat", 228),
    ("Jungle Shirt", 229), ("Jungle Pants", 230), ("Molten Helmet", 231), ("Molten Breastplate", 232),
    ("Molten Greaves", 233), ("Meteor Shot", 234), ("Sticky Bomb", 235), ("Black Lens", 236),
    ("Sunglasses", 237), ("Wizard Hat", 238), ("Top Hat", 239), ("Tuxedo Shirt", 240),
    ("Tuxedo Pants", 241), ("Summer Hat", 242), ("Bunny Hood", 243), ("Plumber's Hat", 244),
    ("Plumber's Shirt", 245), ("Plumber's Pants", 246), ("Hero's Hat", 247), ("Hero's Shirt", 248),
    ("Hero's Pants", 249), ("Fish Bowl", 250), ("Archaeologist's Hat", 251), ("Archaeologist's Jacket", 252),
    ("Archaeologist's Pants", 253), ("Black Thread", 254), ("Green Thread", 255), ("Ninja Hood", 256),
    ("Ninja Shirt", 257), ("Ninja Pants", 258), ("Leather", 259), ("Red Hat", 260),
    ("Goldfish", 261), ("Robe", 262), ("Robot Hat", 263), ("Gold Crown", 264),
    ("Hellfire Arrow", 265), ("Sandgun", 266), ("Guide Voodoo Doll", 267), ("Diving Helmet", 268),
    ("Familiar Shirt", 269), ("Familiar Pants", 270), ("Familiar Wig", 271), ("Demon Scythe", 272),
    ("Night's Edge", 273), ("Dark Lance", 274), ("Coral", 275), ("Cactus", 276),
    ("Trident", 277), ("Silver Bullet", 278), ("Throwing Knife", 279), ("Spear", 280),
    ("Blowpipe", 281), ("Glowstick", 282), ("Seed", 283), ("Wooden Boomerang", 284),
    ("Aglet", 285), ("Sticky Glowstick", 286), ("Poisoned Knife", 287), ("Obsidian Skin Potion", 288),
    ("Regeneration Potion", 289), ("Swiftness Potion", 290), ("Gills Potion", 291), ("Ironskin Potion", 292),
    ("Mana Regeneration Potion", 293), ("Magic Power Potion", 294), ("Featherfall Potion", 295), ("Spelunker Potion", 296),
    ("Invisibility Potion", 297), ("Shine Potion", 298), ("Night Owl Potion", 299), ("Battle Potion", 300),
    ("Thorns Potion", 301), ("Water Walking Potion", 302), ("Archery Potion", 303), ("Hunter Potion", 304),
    ("Gravitation Potion", 305), ("Gold Chest", 306), ("Daybloom Seeds", 307), ("Moonglow Seeds", 308),
    ("Blinkroot Seeds", 309), ("Deathweed Seeds", 310), ("Waterleaf Seeds", 311), ("Fireblossom Seeds", 312),
    ("Daybloom", 313), ("Moonglow", 314), ("Blinkroot", 315), ("Deathweed", 316),
    ("Waterleaf", 317), ("Fireblossom", 318), ("Shark Fin", 319), ("Feather", 320),
    ("Tombstone", 321), ("Mime Mask", 322), ("Antlion Mandible", 323), ("Illegal Gun Parts", 324),
    ("The Doctor's Shirt", 325), ("The Doctor's Pants", 326), ("Golden Key", 327), ("Shadow Chest", 328),
    ("Shadow Key", 329), ("Obsidian Brick Wall", 330), ("Jungle Spores", 331), ("Loom", 332),
    ("Piano", 333), ("Dresser", 334), ("Bench", 335), ("Bathtub", 336),
    ("Red Banner", 337), ("Green Banner", 338), ("Blue Banner", 339), ("Yellow Banner", 340),
    ("Lamp Post", 341), ("Tiki Torch", 342), ("Barrel", 343), ("Chinese Lantern", 344),
    ("Cooking Pot", 345), ("Safe", 346), ("Skull Lantern", 347), ("Trash Can", 348),
    ("Candelabra", 349), ("Pink Vase", 350), ("Mug", 351), ("Keg", 352),
    ("Ale", 353), ("Bookcase", 354), ("Throne", 355), ("Bowl", 356),
    ("Bowl of Soup", 357), ("Toilet", 358), ("Grandfather Clock", 359), ("Armor Statue", 360),
    ("Goblin Battle Standard", 361), ("Tattered Cloth", 362), ("Sawmill", 363), ("Cobalt Ore", 364),
    ("Mythril Ore", 365), ("Adamantite Ore", 366), ("Pwnhammer", 367), ("Excalibur", 368),
    ("Hallowed Seeds", 369), ("Ebonsand Block", 370), ("Cobalt Hat", 371), ("Cobalt Helmet", 372),
    ("Cobalt Mask", 373), ("Cobalt Breastplate", 374), ("Cobalt Leggings", 375), ("Mythril Hood", 376),
    ("Mythril Helmet", 377), ("Mythril Hat", 378), ("Mythril Chainmail", 379), ("Mythril Greaves", 380),
    ("Cobalt Bar", 381), ("Mythril Bar", 382), ("Cobalt Chainsaw", 383), ("Mythril Chainsaw", 384),
    ("Cobalt Drill", 385), ("Mythril Drill", 386), ("Adamantite Chainsaw", 387), ("Adamantite Drill", 388),
    ("Dao of Pow", 389), ("Mythril Halberd", 390), ("Adamantite Bar", 391), ("Glass Wall", 392),
    ("Compass", 393), ("Diving Gear", 394), ("GPS", 395), ("Obsidian Horseshoe", 396),
    ("Obsidian Shield", 397), ("Tinkerer's Workshop", 398), ("Cloud in a Balloon", 399), ("Adamantite Headgear", 400),
    ("Adamantite Helmet", 401), ("Adamantite Mask", 402), ("Adamantite Breastplate", 403), ("Adamantite Leggings", 404),
    ("Spectre Boots", 405), ("Adamantite Glaive", 406), ("Toolbelt", 407), ("Pearlsand Block", 408),
    ("Pearlstone Block", 409), ("Mining Shirt", 410), ("Mining Pants", 411), ("Pearlstone Brick", 412),
    ("Iridescent Brick", 413), ("Mudstone Brick", 414), ("Cobalt Brick", 415), ("Mythril Brick", 416),
    ("Pearlstone Brick Wall", 417), ("Iridescent Brick Wall", 418), ("Mudstone Brick Wall", 419), ("Cobalt Brick Wall", 420),
    ("Mythril Brick Wall", 421), ("Holy Water", 422), ("Unholy Water", 423), ("Silt Block", 424),
    ("Fairy Bell", 425), ("Breaker Blade", 426), ("Blue Torch", 427), ("Red Torch", 428),
    ("Green Torch", 429), ("Purple Torch", 430), ("White Torch", 431), ("Yellow Torch", 432),
    ("Demon Torch", 433), ("Clockwork Assault Rifle", 434), ("Cobalt Repeater", 435), ("Mythril Repeater", 436),
    ("Dual Hook", 437), ("Star Statue", 438), ("Sword Statue", 439), ("Slime Statue", 440),
    ("Goblin Statue", 441), ("Shield Statue", 442), ("Bat Statue", 443), ("Fish Statue", 444),
    ("Bunny Statue", 445), ("Skeleton Statue", 446), ("Reaper Statue", 447), ("Woman Statue", 448),
    ("Imp Statue", 449), ("Gargoyle Statue", 450), ("Gloom Statue", 451), ("Hornet Statue", 452),
    ("Bomb Statue", 453), ("Crab Statue", 454), ("Hammer Statue", 455), ("Potion Statue", 456),
    ("Spear Statue", 457), ("Cross Statue", 458), ("Jellyfish Statue", 459), ("Bow Statue", 460),
    ("Boomerang Statue", 461), ("Boot Statue", 462), ("Chest Statue", 463), ("Bird Statue", 464),
    ("Axe Statue", 465), ("Corrupt Statue", 466), ("Tree Statue", 467), ("Anvil Statue", 468),
    ("Pickaxe Statue", 469), ("Mushroom Statue", 470), ("Eyeball Statue", 471), ("Pillar Statue", 472),
    ("Heart Statue", 473), ("Pot Statue", 474), ("Sunflower Statue", 475), ("King Statue", 476),
    ("Queen Statue", 477), ("Piranha Statue", 478), ("Planked Wall", 479), ("Wooden Beam", 480),
    ("Adamantite Repeater", 481), ("Adamantite Sword", 482), ("Cobalt Sword", 483), ("Mythril Sword", 484),
    ("Moon Charm", 485), ("Ruler", 486), ("Crystal Ball", 487), ("Disco Ball", 488),
    ("Sorcerer Emblem", 489), ("Warrior Emblem", 490), ("Ranger Emblem", 491), ("Demon Wings", 492),
    ("Angel Wings", 493), ("Magical Harp", 494), ("Rainbow Rod", 495), ("Ice Rod", 496),
    ("Neptune's Shell", 497), ("Mannequin", 498), ("Greater Healing Potion", 499), ("Greater Mana Potion", 500),
    ("Pixie Dust", 501), ("Crystal Shard", 502), ("Clown Hat", 503), ("Clown Shirt", 504),
    ("Clown Pants", 505), ("Flamethrower", 506), ("Bell", 507), ("Harp", 508),
    ("Red Wrench", 509), ("Wire Cutter", 510), ("Active Stone Block", 511), ("Inactive Stone Block", 512),
    ("Lever", 513), ("Laser Rifle", 514), ("Crystal Bullet", 515), ("Holy Arrow", 516),
    ("Magic Dagger", 517), ("Crystal Storm", 518), ("Cursed Flames", 519), ("Soul of Light", 520),
    ("Soul of Night", 521), ("Cursed Flame", 522), ("Cursed Torch", 523), ("Adamantite Forge", 524),
    ("Mythril Anvil", 525), ("Unicorn Horn", 526), ("Dark Shard", 527), ("Light Shard", 528),
    ("Red Pressure Plate", 529), ("Wire", 530), ("Spell Tome", 531), ("Star Cloak", 532),
    ("Megashark", 533), ("Shotgun", 534), ("Philosopher's Stone", 535), ("Titan Glove", 536),
    ("Cobalt Naginata", 537), ("Switch", 538), ("Dart Trap", 539), ("Boulder", 540),
    ("Green Pressure Plate", 541), ("Gray Pressure Plate", 542), ("Brown Pressure Plate", 543), ("Mechanical Eye", 544),
    ("Cursed Arrow", 545), ("Cursed Bullet", 546), ("Soul of Fright", 547), ("Soul of Might", 548),
    ("Soul of Sight", 549), ("Gungnir", 550), ("Hallowed Plate Mail", 551), ("Hallowed Greaves", 552),
    ("Hallowed Helmet", 553), ("Cross Necklace", 554), ("Mana Flower", 555), ("Mechanical Worm", 556),
    ("Mechanical Skull", 557), ("Hallowed Headgear", 558), ("Hallowed Mask", 559), ("Slime Crown", 560),
    ("Light Disc", 561), ("Music Box (Overworld Day)", 562), ("Music Box (Eerie)", 563), ("Music Box (Night)", 564),
    ("Music Box (Title)", 565), ("Music Box (Underground)", 566), ("Music Box (Boss 1)", 567), ("Music Box (Jungle)", 568),
    ("Music Box (Corruption)", 569), ("Music Box (Underground Corruption)", 570), ("Music Box (The Hallow)", 571), ("Music Box (Boss 2)", 572),
    ("Music Box (Underground Hallow)", 573), ("Music Box (Boss 3)", 574), ("Soul of Flight", 575), ("Music Box", 576),
    ("Demonite Brick", 577), ("Hallowed Repeater", 578), ("Drax", 579), ("Explosives", 580),
    ("Inlet Pump", 581), ("Outlet Pump", 582), ("1 Second Timer", 583), ("3 Second Timer", 584),
    ("5 Second Timer", 585), ("Candy Cane Block", 586), ("Candy Cane Wall", 587), ("Santa Hat", 588),
    ("Santa Shirt", 589), ("Santa Pants", 590), ("Green Candy Cane Block", 591), ("Green Candy Cane Wall", 592),
    ("Snow Block", 593), ("Snow Brick", 594), ("Snow Brick Wall", 595), ("Blue Light", 596),
    ("Red Light", 597), ("Green Light", 598), ("Blue Present", 599), ("Green Present", 600),
    ("Yellow Present", 601), ("Snow Globe", 602), ("Carrot", 603), ("Yellow Phasesaber", 3769),
    ("White Phasesaber", 3768), ("Purple Phasesaber", 3767), ("Green Phasesaber", 3766), ("Red Phasesaber", 3765),
    ("Blue Phasesaber", 3764), ("Platinum Bow", 3480), ("Platinum Hammer", 3481), ("Platinum Axe", 3482),
    ("Platinum Shortsword", 3483), ("Platinum Broadsword", 3484), ("Platinum Pickaxe", 3485), ("Tungsten Bow", 3486),
    ("Tungsten Hammer", 3487), ("Tungsten Axe", 3488), ("Tungsten Shortsword", 3489), ("Tungsten Broadsword", 3490),
    ("Tungsten Pickaxe", 3491), ("Lead Bow", 3492), ("Lead Hammer", 3493), ("Lead Axe", 3494),
    ("Lead Shortsword", 3495), ("Lead Broadsword", 3496), ("Lead Pickaxe", 3497), ("Tin Bow", 3498),
    ("Tin Hammer", 3499), ("Tin Axe", 3500), ("Tin Shortsword", 3501), ("Tin Broadsword", 3502),
    ("Tin Pickaxe", 3503), ("Copper Bow", 3504), ("Copper Hammer", 3505), ("Copper Axe", 3506),
    ("Copper Shortsword", 3507), ("Copper Broadsword", 3508), ("Copper Pickaxe", 3509), ("Silver Bow", 3510),
    ("Silver Hammer", 3511), ("Silver Axe", 3512), ("Silver Shortsword", 3513), ("Silver Broadsword", 3514),
    ("Silver Pickaxe", 3515), ("Gold Bow", 3516), ("Gold Hammer", 3517), ("Gold Axe", 3518),
    ("Gold Shortsword", 3519), ("Gold Broadsword", 3520), ("Gold Pickaxe", 3521),
];

/// One slot's wire form (`SaveChests:1681-1699`): an air or banned slot is the
/// bare `i16 0`; a stored item writes `stack` then, only when it is positive,
/// `(type, prefix)`. A negative stack is the legacy read path's shape
/// (`LoadChests:2797-2802`) and is clamped to 1 on write, exactly as the C#
/// mutates its `item.stack` (`SaveChests:1689-1692`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldChestSlot {
    pub stack: i16,
    pub kind: i32,
    pub prefix: u8,
}

/// One chest record: the `(x, y, name, maxItems)` head plus its slots
/// (`SaveChests:1669-1699`). `max_items` is [`DEFAULT_MAX_ITEMS`] for the
/// pre-294 shape, which carries no per-chest field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldChest {
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub max_items: i32,
    pub slots: Vec<WldChestSlot>,
}

pub fn implemented() -> bool {
    true
}

pub fn payload(value: Vec<WldChest>) -> SectionPayload {
    SectionPayload::Chests(value)
}

/// `LoadChests:2754-2814`. Every value the C# reads lands in the wire struct;
/// the static item-type materialisation (`item.netDefaults` — the negative-id
/// switch and the `>= ItemID.Count` fold) runs in [`read_slot`]; the remaining
/// item-level fix-ups (`Chest.FixLoadedData`, `Item.FixAgainstExploit`, the
/// `Prefix(byte)` RNG re-roll) and the duplicate/tail/dresser passes need the
/// app's registry and tiles and live in the tr-app `chest` module
/// (`crates/tr-app/src/chest.rs`) — see `chest::from_wld` /
/// `fix_dresser_chests`.
pub fn read(r: &mut Reader, version: i32) -> Option<Vec<WldChest>> {
    let count = r.i16()?;
    // `Main.chest[i]` has 8000 slots (`LoadChests:2767`), so a larger count
    // indexes out of the array. A negative count is *not* refused: the C#
    // `for (i = 0; i < num; i++)` (`:2763`) runs zero iterations and the tail
    // removal (`:2831-2834`) leaves the chest table empty.
    if count > MAX_CHESTS {
        return None;
    }
    // Pre-294 files carry the shared slot count before the loop
    // (`LoadChests:2757-2760`); every later file's per-chest count replaces it
    // (`num2 = num3`, `:2773`). A negative shared count is *not* refused
    // either: C# reads it unchecked and `if (num2 < chest.maxItems)` (`:2777`)
    // makes both loops run zero times, so every chest loads with its 40
    // default empty slots (`Chest.Resize` never runs).
    let mut shared = DEFAULT_MAX_ITEMS;
    if version < 294 {
        shared = r.i16()?.into();
    }
    let mut chests: Vec<WldChest> = Vec::new();
    for _ in 0..count {
        chests.push(read_chest(r, version, &mut shared)?);
    }
    Some(chests)
}

/// One record (`LoadChests:2762-2813`): the head, the `Resize` and the slot
/// records. `shared` is the file's slot count — per-chest from 294 on, the
/// loop-wide one below it — and the read/skip split below follows it.
fn read_chest(r: &mut Reader, version: i32, shared: &mut i32) -> Option<WldChest> {
    let x = r.i32()?;
    let y = r.i32()?;
    let name = r.cs_string_lossy()?;
    // `chest.Resize(num3)` (`LoadChests:2770-2772`). The pre-294 shape carries
    // no per-chest field, so the chest keeps `CreateWorldChest`'s default
    // (`Chest.cs:187-196`) and the shared count alone drives the read below.
    let max_items = if version >= 294 {
        let n = r.i32()?;
        // `Chest.Resize(n)` (`Chest.cs:114-126`) accepts any non-negative size
        // (`Array.Resize`); only a negative size is impossible.
        if n < 0 {
            return None;
        }
        // `num2 = num3` (`LoadChests:2773`): the split below then works off the
        // per-chest count, so a modern file always reads exactly `maxItems`
        // records.
        *shared = n;
        n
    } else {
        DEFAULT_MAX_ITEMS
    };
    // `LoadChests:2777-2786`: the file's slot count may be below the chest's
    // size (`num4` records read) or above it (`num5` skipped).
    let (read_n, skip_n) = if *shared < max_items {
        (*shared, 0)
    } else {
        (max_items, *shared - max_items)
    };
    // A foreign `maxItems` may exceed the vanilla ceiling, so cap the
    // pre-allocation at the default and let the loop grow only for records
    // the stream actually carries.
    let mut slots: Vec<WldChestSlot> =
        Vec::with_capacity(read_n.clamp(0, DEFAULT_MAX_ITEMS) as usize);
    for _ in 0..read_n {
        slots.push(read_slot(r)?);
    }
    // `LoadChests:2805-2813`: the surplus is consumed without storing.
    for _ in 0..skip_n {
        let stack = r.i16()?;
        if stack > 0 {
            r.i32()?;
            r.u8()?;
        }
    }
    Some(WldChest {
        x,
        y,
        name,
        max_items,
        slots,
    })
}

/// `Item.netDefaults(reader.ReadInt32())` (`WorldFile.cs:2793`/`:2799`,
/// `Item.cs:1206-1362`): the negative legacy-id switch is non-linear —
/// `-1..=-18` map 3521..3504, `-19..=-24` map 3764..3769, `-25..=-48` map
/// 3503..3480 (the same table `tile_entities::net_defaults_kind` carries).
/// Any other negative matches no case and leaves the fresh `new Item()` (type
/// 0, `maxStack == 0`), so `FixAgainstExploit` clamps the loaded stack to 0:
/// air. The codec keeps the raw negative marker (`kind < 0`) for that case so
/// the app's `slot_from_wld` (`crates/tr-app/src/chest.rs`) folds the slot to
/// `EMPTY_SLOT` instead of keeping a phantom type-0 stack (C1106). A
/// non-negative id at or past `ItemID.Count` is folded to 0 by `SetDefaults`
/// (`Item.cs:40861-40864`).
fn net_defaults_kind(kind: i32) -> i32 {
    const NEGATIVE: [i32; 48] = [
        // -1 .. -18
        3521, 3520, 3519, 3518, 3517, 3516, 3515, 3514, 3513, 3512, 3511, 3510, 3509, 3508, 3507,
        3506, 3505, 3504, // -19 .. -24
        3764, 3765, 3766, 3767, 3768, 3769, // -25 .. -48
        3503, 3502, 3501, 3500, 3499, 3498, 3497, 3496, 3495, 3494, 3493, 3492, 3491, 3490, 3489,
        3488, 3487, 3486, 3485, 3484, 3483, 3482, 3481, 3480,
    ];
    if kind < 0 {
        let idx = -(kind as i64);
        if (1..=48).contains(&idx) {
            NEGATIVE[(idx - 1) as usize]
        } else {
            // Unmatched negative: keep the marker (`< 0`) so `slot_from_wld`
            // treats it like the fresh `new Item()` (maxStack 0 → air).
            kind
        }
    } else if kind >= ITEM_COUNT {
        0
    } else {
        kind
    }
}

/// `LoadChests:2787-2804`: a positive stack reads `(type, prefix)`; a negative
/// one is the legacy shape — the type and prefix are still there and the stack
/// becomes 1 (`item.stack = 1`). The type goes through `item.netDefaults`
/// (`:2793`/`:2799`) and the prefix through `item.Prefix(byte)` (`:2795`/
/// `:2800`): `SetDefaults` zeroes the prefix and a type-0 item cannot carry
/// one (`Item.cs:505-512`, `GetRollablePrefixes` is null for 0), so a type-0
/// slot stores `(stack, 0, 0)`. The stack/prefix exploit fix-ups and the
/// ineffective-prefix re-roll stay in the app `chest` module.
fn read_slot(r: &mut Reader) -> Option<WldChestSlot> {
    let stack = r.i16()?;
    if stack > 0 {
        let kind = net_defaults_kind(r.i32()?);
        let stored_prefix = r.u8()?;
        return Some(WldChestSlot {
            stack,
            kind,
            // A negative marker is the unmatched-negative fresh type-0 item
            // (`maxStack == 0`): `Item.Prefix` leaves 0.
            prefix: if kind <= 0 { 0 } else { stored_prefix },
        });
    }
    if stack < 0 {
        let kind = net_defaults_kind(r.i32()?);
        let stored_prefix = r.u8()?;
        return Some(WldChestSlot {
            stack: 1,
            kind,
            prefix: if kind <= 0 { 0 } else { stored_prefix },
        });
    }
    Some(WldChestSlot::default()) // bare `i16 0` — air (or a banned item)
}

/// `SaveChests:1669-1699` — the write half only. The pre-pass that destroys
/// chests with dead anchors (`SaveChests:1634-1667`) mutates the app store and
/// lives in the tr-app `chest` module (`crates/tr-app/src/chest.rs`:
/// `chest::destroy_invalid_anchors`); the caller runs it before
/// building [`SectionData`].
pub fn write(w: &mut Writer, data: &SectionData, _version: i32) {
    // The writer emits the current (`v329`) shape, as every other section's
    // write half does: the pre-294 shared-count form is a read-side concern.
    // `writer.Write(num)` (`SaveChests:1669`) — the survivors the pre-pass left.
    // Tombstones never reach here: `chest::to_wld` builds this list.
    w.i16(data.chests.len() as i16);
    for chest in &data.chests {
        w.i32(chest.x);
        w.i32(chest.y);
        w.cs_string(&chest.name);
        w.i32(chest.max_items);
        // `for (int l = 0; l < chest.maxItems; l++)` (`:1681`): the C# array is
        // `maxItems` long, so the section always carries exactly that many
        // records — a short wire list pads with air, or the reader could not
        // read the section back.
        for i in 0..chest.max_items.max(0) {
            let air = WldChestSlot::default();
            write_slot(w, chest.slots.get(i as usize).unwrap_or(&air));
        }
    }
}

/// `SaveChests:1681-1699`: an air slot (no stack and no stored item) writes the
/// bare `i16 0`; a negative stack is clamped to 1 first, and any positive
/// stack is followed by `(type, prefix)`.
fn write_slot(w: &mut Writer, slot: &WldChestSlot) {
    // `SaveChests:1684`: only a missing item OR any
    // `ItemsThatShouldNotBeInInventory[type]` writes the bare `i16 0` — there is
    // no `type == 0` term, so a stored slot keeps `stack` + `(type, prefix)`.
    if crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&(slot.kind as u16)) {
        w.i16(0);
        return;
    }
    let stack = if slot.stack < 0 { 1 } else { slot.stack };
    w.i16(stack);
    if stack > 0 {
        w.i32(slot.kind);
        w.u8(slot.prefix);
    }
}

pub fn empty(data: &SectionData) -> bool {
    data.chests.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Format version the current C# writes (`SaveFileFormatHeader:1187-1191`).
    const VER: i32 = crate::wld::FORMAT_VERSION;

    /// A `.NET`-style string: 7-bit length prefix + UTF-8 payload (the
    /// production encoder, `binio::Writer::cs_string`).
    fn cs_string(s: &str) -> Vec<u8> {
        let mut w = Writer::new();
        w.cs_string(s);
        w.into_inner()
    }

    #[test]
    fn c29652_legacy_item_names_resolve_for_pre_38_chests() {
        assert_eq!(legacy_item_kind("Iron Pickaxe", 37), 1);
        assert_eq!(legacy_item_kind("Torch", 37), 8);
        assert_eq!(legacy_item_kind("Cobalt Helmet", 5), 372);
        assert_eq!(legacy_item_kind("Cobalt Helmet", 4), 228); // -> Jungle Hat
        assert_eq!(legacy_item_kind("Gills potion", 20), 291);
        assert_eq!(legacy_item_kind("Ball 'O Hurt", 20), 162);
        assert_eq!(legacy_item_kind("No Such Item", 37), 0);
    }

    fn slot(kind: i32, stack: i16, prefix: u8) -> WldChestSlot {
        WldChestSlot {
            stack,
            kind,
            prefix,
        }
    }

    fn chest(x: i32, y: i32, name: &str, max: i32, slots: Vec<WldChestSlot>) -> WldChest {
        WldChest {
            x,
            y,
            name: name.into(),
            max_items: max,
            slots,
        }
    }

    fn section(data: &SectionData) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, data, VER);
        w.into_inner()
    }

    fn data(chests: Vec<WldChest>) -> SectionData {
        SectionData {
            chests,
            ..Default::default()
        }
    }

    /// The empty encoding: the current form is `i16 0`; a pre-294 reader also
    /// consumes the shared slot count (`LoadChests:2757-2760`), which is the
    /// shape the P1 fixture's legacy files carry.
    #[test]
    fn the_empty_section_is_the_count_only() {
        assert_eq!(section(&data(Vec::new())), vec![0, 0]);
        assert_eq!(
            read(&mut Reader::new(&[0, 0, 0, 0]), 293),
            Some(Vec::new()),
            "the 4-byte legacy empty section reads"
        );
    }

    // --- DW-3.1 -----------------------------------------------------------

    #[test]
    fn test_DW_3_1_a_multi_chest_store_round_trips_byte_equal() {
        // Two chests: a full 40-slot one with an empty name, airs and a
        // prefixed item, and a non-40 chest with a named slot layout.
        let mut full = Vec::new();
        full.push(slot(9, 6, 0)); // wood
        full.push(EMPTYish());
        full.push(slot(619, 4, 1)); // prefixed
        full.push(slot(619, 4, 0)); // same kind, no prefix — a distinct slot
        full.resize(40, EMPTYish());
        let small = vec![slot(71, 99, 0), slot(72, 1, 0)];
        let store = data(vec![
            chest(10, 18, "", 40, full.clone()),
            chest(30, 40, "Loot", 2, small.clone()),
        ]);
        let bytes = section(&store);
        let mut r = Reader::new(&bytes);
        let back = read(&mut r, VER).expect("reads back");
        assert_eq!(r.pos(), bytes.len(), "the section is fully consumed");
        assert_eq!(
            back,
            vec![
                chest(10, 18, "", 40, full.clone()),
                chest(30, 40, "Loot", 2, small.clone())
            ],
            "every field of every record survives"
        );
        // The writer is a pure function of the decoded store: re-encoding the
        // read-back value reproduces the identical bytes (byte-equal both ways).
        let mut w = Writer::new();
        write(&mut w, &data(back), VER);
        assert_eq!(w.into_inner(), bytes, "re-encode is byte-equal");
    }

    #[test]
    fn test_DW_3_1_the_wire_bytes_are_hand_computed() {
        // Hand-computed from `SaveChests:1669-1699`: one chest at (10, 18)
        // named "" with 40 slots — slot 0 a prefixed 619×4, the rest air.
        let mut slots = vec![slot(619, 4, 1)];
        slots.resize(40, EMPTYish());
        let bytes = section(&data(vec![chest(10, 18, "", 40, slots)]));
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes()); // count
        want.extend_from_slice(&10i32.to_le_bytes()); // x
        want.extend_from_slice(&18i32.to_le_bytes()); // y
        want.extend(cs_string("")); // name (the empty string: one 0 byte)
        want.extend_from_slice(&40i32.to_le_bytes()); // maxItems
        want.extend_from_slice(&4i16.to_le_bytes()); // slot 0: stack
        want.extend_from_slice(&619i32.to_le_bytes()); // type
        want.push(1); // prefix
        want.extend_from_slice(&[0u8; 2 * 39]); // 39 air slots
        assert_eq!(bytes, want);
    }

    // --- DW-3.2: the hostile read paths ------------------------------------

    #[test]
    fn test_DW_3_2_the_legacy_shared_count_skips_the_surplus_byte_exact() {
        // A pre-294 file: one shared slot count of 50 for one chest of 40.
        // `LoadChests:2777-2813` reads 40 records and skips 10.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&50i16.to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string("Old"));
        // 40 stored slots + 10 air records to skip.
        for i in 0..50 {
            if i % 5 == 0 {
                b.extend_from_slice(&7i16.to_le_bytes());
                b.extend_from_slice(&9i32.to_le_bytes());
                b.push(0);
            } else {
                b.extend_from_slice(&0i16.to_le_bytes());
            }
        }
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("a legacy file reads");
        assert_eq!(r.pos(), b.len(), "the surplus is consumed byte-exact");
        assert_eq!(
            back[0].max_items, 40,
            "the C# default carries the pre-294 shape"
        );
        assert_eq!(back[0].slots.len(), 40, "only the chest's size is stored");
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(back[0].slots[1].stack, 0, "the air slot is the bare 0");
    }

    #[test]
    fn test_DW_3_2_a_legacy_negative_stack_reads_as_one() {
        // `LoadChests:2797-2802`: the type and prefix are still written for a
        // negative stack, and the loaded stack is 1. (A pre-294 file, where
        // the shape is the legacy one: the shared count drives the loop.)
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&2i16.to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string("Old"));
        b.extend_from_slice(&(-5i16).to_le_bytes()); // the legacy negative stack
        b.extend_from_slice(&9i32.to_le_bytes()); // the type is still there
        b.push(0); // and the prefix
        b.extend_from_slice(&0i16.to_le_bytes()); // one air slot
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("reads");
        assert_eq!(
            back[0].max_items, 40,
            "the C# default carries the pre-294 shape"
        );
        assert_eq!(back[0].slots[0].stack, 1, "`item.stack = 1`");
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(r.pos(), b.len());
    }

    #[test]
    fn a_legacy_negative_shared_count_loads_default_chests() {
        // `LoadChests:2757-2760` reads the shared count unchecked; a negative
        // one makes both loops (`num4`/`num5`, `:2774-2812`) run zero times, so
        // the chest keeps its default size and LoadChests returns normally.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&(-3i16).to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("a negative shared count is not refused");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].max_items, DEFAULT_MAX_ITEMS);
        assert!(back[0].slots.is_empty());
        assert_eq!(r.pos(), b.len(), "nothing else is consumed");
    }

    #[test]
    fn test_DW_3_2_a_short_or_implausible_record_refuses() {
        // No pre-allocation from a hostile count: every malformed shape is a
        // clean `None`, never a panic (the section's untrusted entry).
        //
        // A maxItems above `ABSOLUTE_MAX_ITEMS` is NOT refused — `Chest.Resize`
        // (`Chest.cs:114-126`) is a plain `Array.Resize` with no ceiling — so a
        // fully backed 201-slot record loads intact.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes());
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&(ABSOLUTE_MAX_ITEMS + 1).to_le_bytes()); // a maxItems past the vanilla default
        for _ in 0..=ABSOLUTE_MAX_ITEMS {
            b.extend_from_slice(&0i16.to_le_bytes()); // 201 air slots
        }
        let back = read(&mut Reader::new(&b), VER).expect("no ceiling: the record loads");
        assert_eq!(back[0].max_items, ABSOLUTE_MAX_ITEMS + 1);
        assert_eq!(back[0].slots.len() as i32, ABSOLUTE_MAX_ITEMS + 1);
        // The same maxItems the stream cannot back is a clean `None`.
        let short = &b[..b.len() - 1];
        assert!(
            read(&mut Reader::new(short), VER).is_none(),
            "a truncated maxItems record"
        );
        // A negative maxItems is impossible (`Array.Resize`), refused.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes());
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&(-1i32).to_le_bytes()); // a negative maxItems
        assert!(read(&mut Reader::new(&b), VER).is_none());
        let mut b = Vec::new();
        b.extend_from_slice(&(MAX_CHESTS + 1).to_le_bytes()); // more chests than slots
        assert!(read(&mut Reader::new(&b), VER).is_none());
        assert!(
            read(&mut Reader::new(&[1, 0]), VER).is_none(),
            "a truncated record"
        );
    }

    // --- DW-3.3 -----------------------------------------------------------

    #[test]
    fn test_DW_3_3_a_negative_stack_writes_as_one() {
        // `SaveChests:1689-1692`: the mutation fires before the write, so the
        // file carries stack 1 *and* the type/prefix pair (1 > 0).
        let bytes = section(&data(vec![chest(10, 18, "", 40, vec![slot(9, -5, 3)])]));
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes());
        want.extend_from_slice(&10i32.to_le_bytes());
        want.extend_from_slice(&18i32.to_le_bytes());
        want.extend(cs_string(""));
        want.extend_from_slice(&40i32.to_le_bytes());
        want.extend_from_slice(&1i16.to_le_bytes()); // the clamped stack
        want.extend_from_slice(&9i32.to_le_bytes());
        want.push(3);
        want.extend_from_slice(&[0u8; 2 * 39]); // the 39 remaining air records
        assert_eq!(bytes, want);
    }

    #[test]
    fn a_stack_over_a_zero_type_survives_the_round_trip() {
        // `SaveChests:1684` gates only on `item == null` / the banned set, so a
        // stored slot whose type is 0 keeps `stack` + `(type, prefix)` instead
        // of collapsing to the bare `i16 0`.
        let store = data(vec![chest(1, 2, "", 1, vec![slot(0, 5, 0)])]);
        let bytes = section(&store);
        let back = read(&mut Reader::new(&bytes), VER).expect("reads back");
        assert_eq!(back[0].slots[0], slot(0, 5, 0));
    }

    /// c3201 (a20-106) — `SaveChests` (`WorldFile.cs:1684-1687`): `item ==
    /// null || ItemID.Sets.ItemsThatShouldNotBeInInventory[item.type]` writes
    /// the bare `(short)0` and `continue`s — the stack/type/prefix pair is
    /// never emitted for a banned slot (`ItemID.Sets.ItemsThatShouldNotBeInInventory`,
    /// the port's `crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`). The
    /// write-side arm had no witness driving `write` with a banned kind.
    #[test]
    fn c3201_save_chests_writes_the_bare_zero_for_banned_items() {
        // Banned: 58 (Heart) and 6136; control: 9 (Wood) with a prefix.
        assert!(
            crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&58),
            "58 is a C# ItemsThatShouldNotBeInInventory member"
        );
        assert!(
            crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&6136),
            "6136 is a C# ItemsThatShouldNotBeInInventory member"
        );
        let store = data(vec![chest(
            10,
            18,
            "",
            4,
            vec![
                slot(58, 99, 0),
                slot(9, 6, 2),
                slot(6136, 5, 1),
                EMPTYish(),
            ],
        )]);
        let bytes = section(&store);
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes()); // count
        want.extend_from_slice(&10i32.to_le_bytes()); // x
        want.extend_from_slice(&18i32.to_le_bytes()); // y
        want.extend(cs_string("")); // name
        want.extend_from_slice(&4i32.to_le_bytes()); // maxItems
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 0: banned 58 -> bare 0
        want.extend_from_slice(&6i16.to_le_bytes()); // slot 1: control stack
        want.extend_from_slice(&9i32.to_le_bytes()); // control type
        want.push(2); // control prefix
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 2: banned 6136 -> bare 0
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 3: air
        assert_eq!(bytes, want, "banned slots are the bare i16 0, not stack+item");
        let mut r = Reader::new(&bytes);
        let back = read(&mut r, VER).expect("reads back");
        assert_eq!(r.pos(), bytes.len(), "the section is fully consumed");
        assert_eq!(
            back[0].slots[0],
            WldChestSlot::default(),
            "banned 58 decodes as an air slot (never clamped to stack 1)"
        );
        assert_eq!(back[0].slots[1], slot(9, 6, 2), "the control slot survives");
        assert_eq!(
            back[0].slots[2],
            WldChestSlot::default(),
            "banned 6136 decodes as an air slot"
        );
    }

    /// c3200 (a20-103/a20-104, `WorldFile.cs:2791-2801`, `Item.cs:1206-1362`,
    /// `Item.cs:40861-40864`): the read materialises the item type like
    /// `item.netDefaults` — legacy negative ids -1..-48 map to their real
    /// items, a type at/past `ItemID.Count` folds to type 0 with the loaded
    /// stack kept, an unmatched negative keeps its `< 0` marker for the app's
    /// air fold (C1106), and a type-0 slot cannot carry a prefix
    /// (`Item.Prefix(byte)` returns false on `CanHavePrefixes`).
    #[test]
    fn c3200_chest_slot_types_materialize_like_net_defaults() {
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&5i32.to_le_bytes()); // maxItems
        // slot 0: stack 5, type -1 -> 3521 (Gold Pickaxe)
        b.extend_from_slice(&5i16.to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.push(0);
        // slot 1: stack 2, type -48 -> 3480 (Platinum Bow)
        b.extend_from_slice(&2i16.to_le_bytes());
        b.extend_from_slice(&(-48i32).to_le_bytes());
        b.push(0);
        // slot 2: stack 3, type ItemID.Count -> type 0, stored prefix 9 dropped
        b.extend_from_slice(&3i16.to_le_bytes());
        b.extend_from_slice(&ITEM_COUNT.to_le_bytes());
        b.push(9);
        // slot 3: stack 4, type -49 (no netDefaults case) keeps the negative
        // marker; the app's `slot_from_wld` folds it to air (C1106).
        b.extend_from_slice(&4i16.to_le_bytes());
        b.extend_from_slice(&(-49i32).to_le_bytes());
        b.push(7);
        // slot 4: bare air
        b.extend_from_slice(&0i16.to_le_bytes());
        let mut r = Reader::new(&b);
        let back = read(&mut r, VER).expect("reads");
        assert_eq!(r.pos(), b.len());
        let s = &back[0].slots;
        assert_eq!(s[0], slot(3521, 5, 0), "-1 maps to 3521");
        assert_eq!(s[1], slot(3480, 2, 0), "-48 maps to 3480");
        assert_eq!(
            s[2],
            slot(0, 3, 0),
            "ItemID.Count folds to type 0, stack kept, prefix dropped"
        );
        assert_eq!(
            s[3],
            slot(-49, 4, 0),
            "an unmatched negative keeps its marker and drops the prefix"
        );
        assert_eq!(s[4], WldChestSlot::default(), "the bare air slot");
    }

    /// C1106 — `Item.netDefaults` (`Item.cs:1206-1362`) has no default arm for
    /// an unknown negative id, so a fresh `new Item()` keeps `maxStack == 0`
    /// and `FixAgainstExploit` (`:41687-41690`) clamps the stack to 0 (air).
    /// The codec must keep the negative marker (`kind < 0`) for `slot_from_wld`
    /// to fold it to `EMPTY_SLOT`, not normalize it to type 0 with a stack.
    #[test]
    fn a5_c1106_unmatched_negative_item_keeps_marker_for_air() {
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes());
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&4i32.to_le_bytes()); // maxItems
        // slot 0: positive stack, unknown negative -49, prefix 7 dropped.
        b.extend_from_slice(&4i16.to_le_bytes());
        b.extend_from_slice(&(-49i32).to_le_bytes());
        b.push(7);
        // slot 1: legacy negative stack, i32::MIN (outside the i16 switch).
        b.extend_from_slice(&(-5i16).to_le_bytes());
        b.extend_from_slice(&i32::MIN.to_le_bytes());
        b.push(3);
        // slot 2: mapped legacy id -1 still resolves to 3521.
        b.extend_from_slice(&2i16.to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.push(0);
        // slot 3: bare air.
        b.extend_from_slice(&0i16.to_le_bytes());
        let mut r = Reader::new(&b);
        let back = read(&mut r, VER).expect("reads");
        assert_eq!(r.pos(), b.len(), "every record is consumed");
        let s = &back[0].slots;
        assert_eq!(s[0], slot(-49, 4, 0), "unknown negative keeps marker, prefix 0");
        assert_eq!(s[1], slot(i32::MIN, 1, 0), "legacy negative stack keeps marker");
        assert_eq!(s[2], slot(3521, 2, 0), "known legacy id still maps");
        assert!(
            s[0].kind < 0 && s[1].kind < 0,
            "slot_from_wld's `rec.kind < 0` arm must see the marker"
        );
    }

    #[test]
    fn a_short_wire_list_pads_to_max_items() {
        // The C# `for l < maxItems` loop writes `maxItems` records whatever the
        // list carries, so a chest that claims 3 slots but stores 1 still emits
        // a section the reader can consume (`LoadChests:2787`'s `num4` loop).
        let bytes = section(&data(vec![chest(1, 2, "", 3, vec![slot(9, 6, 0)])]));
        let back = read(&mut Reader::new(&bytes), VER).expect("the padded section reads");
        assert_eq!(back[0].slots.len(), 3);
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(back[0].slots[1], EMPTYish());
    }

    // --- the framing both directions -----------------------------------------

    #[test]
    fn test_DW_3_4_a_framed_file_carries_the_chests_section() {
        // The whole-file cycle (`SaveWorld_Version2:1167` /
        // `LoadWorld_Version2:1786`): the section's end offset is written
        // into pointer 3 and the loader verifies it after reading every record.
        let world = crate::world::World::new("C".into(), 8, 6);
        // The C# array shape the writer emits: exactly `maxItems` records per
        // chest (the app-side `chest::to_wld` builds this same shape).
        let mut full = vec![slot(9, 6, 0)];
        full.resize(40, EMPTYish());
        let small = vec![EMPTYish(), slot(619, 4, 1), EMPTYish()];
        let store = data(vec![
            chest(10, 18, "", 40, full.clone()),
            chest(30, 40, "Vault", 3, small.clone()),
        ]);
        let buf = crate::wld::to_bytes(&world, &store, 1).expect("writes");
        let table = crate::wld::SectionTable::open(&buf).expect("opens");
        let back = crate::wld::load_sections(&table).expect("the framed file walks");
        assert_eq!(back.chests, store.chests);
        // Pointer 3 records the section's end, and the tiles' pointer already
        // bounds its start: the section is exactly the bytes between them.
        let start = table_pointers(&buf, 2);
        let end = table_pointers(&buf, 3);
        let mut r = Reader::new(&buf[start..end]);
        assert_eq!(read(&mut r, VER), Some(store.chests.clone()));
        assert_eq!(r.pos(), end - start);
    }

    /// Pointer `i` of an assembled file (the prologue's table).
    fn table_pointers(buf: &[u8], i: usize) -> usize {
        let at = 26 + 4 * i;
        i32::from_le_bytes(buf[at..at + 4].try_into().unwrap()) as usize
    }

    /// An air slot's wire form (the C#'s `item == null` / zero-stack slot).
    fn EMPTYish() -> WldChestSlot {
        WldChestSlot::default()
    }
}
