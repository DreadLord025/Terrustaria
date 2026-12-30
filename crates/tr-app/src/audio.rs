//! Audio: original PCM SFX via `SoundEffectReader`, MS-ADPCM music from XACT banks.
//!
//! The music engine mirrors `Main.UpdateAudio` + `LegacyAudioSystem.UpdateCommonTrack`
//! (`Main.cs:11320`, `LegacyAudioSystem.cs:292`): a per-track `musicFade` ramp of
//! ±0.005 per frame, one rodio [`Sink`] per track standing in for the XACT
//! `AudioTrack`, and `Main.newMusic`/`Main.curMusic` selection. Positional SFX use
//! [`crate::sound`] for the `LegacySoundPlayer.PlaySound` attenuation.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rodio::Source;

use crate::sound::{self, Listener};

/// `MusicID.Count` (`MusicID.cs:222`); `musicFade` is `Main.maxMusic` long.
pub const MAX_MUSIC: usize = 105;

/// `TrackIndex` → `LegacySoundPlayer.PlaySound` `type`. The cue assets the game
/// currently triggers by name.
const SFX_CUES: &[(&str, u32)] = &[
    ("Dig_0", 0),
    ("Dig_1", 0),
    ("Dig_2", 0),
    // `WorldGen.KillTile_PlaySounds` families (`WorldGen.cs:67064-67212`):
    // sound id 6 (`SoundGrass`, `LegacySoundPlayer.cs:706`), 13 (`Shatter`,
    // `:783`), 21 (`Tink_0..2`, `:924`), 18 (`Coins`, `:865`), and the
    // `SoundID.Item*` / `NPCHit25` styles of the item/NPC cases.
    ("Grass", 6),
    ("Shatter", 13),
    ("Tink_0", 21),
    ("Tink_1", 21),
    ("Tink_2", 21),
    ("Coins", 18),
    ("Item_27", 2),
    // W4-f47 — `WorldItem.ShimmerEffect`'s cue (`SoundID.Item176`,
    // `WorldItem.cs:1700`): the case-2 style-176 ×0.9 volume tweak.
    ("Item_176", 2),
    // S1-E-21 wave D — the Moon Lord legs' fast-run footstep
    // (`Player.cs:36297-36302` swaps `hermesStepSound` to Item style 24).
    ("Item_24", 2),
    ("Item_30", 2),
    ("Item_48", 2),
    ("Item_49", 2),
    ("Item_50", 2),
    ("Item_52", 2),
    ("Item_127", 2),
    ("Item_173", 2),
    ("Item_177", 2),
    // W4-e19 — the NPC hit family's style 25 (`SoundID.NPCHit25`, case 3):
    // the jellies' `NPC.cs:9591`/`:9605` hit cue. The shimmer transmute cue
    // is `Item_176` above (`SoundID.Item176 = (2, 176)`, `SoundID.cs:768`).
    ("NPC_Hit_25", 3),
    ("Item_1", 2),
    // S1-E-21f — the coin-pickup chime family (`SoundCoin[5]`,
    // `LegacySoundPlayer.cs:42`/:211-213): case 38 (`:1348-1361`) picks
    // `Coin_<Next(5)>` — the pickup sites `Player.cs:39834`/`:39881`/
    // `:39924`/`:39949` (`IsACoin ? 38 : 7`) and the revenge `moneyPing`
    // (`NPC.cs:91317`). NOTE: legacy id 18 plays the DIFFERENT `Coins`
    // asset (`Sounds/Coins.xnb`, the tile-place coin-pile cue) — the
    // pre-wave stand-in row that aliased `Coin_0` to id 18 is retired;
    // `sound_type` must answer 38 for the case-38 pitch/attenuation path.
    ("Coin_0", 38),
    ("Coin_1", 38),
    ("Coin_2", 38),
    ("Coin_3", 38),
    ("Coin_4", 38),
    // S1-E-21f — the hurt family's slots 1/2 (`SoundPlayerHit[3]`,
    // `LegacySoundPlayer.cs:195-197`): case 1 (`:503-515`) picks
    // `Player_Hit_<Next(3)>`.
    ("Player_Hit_0", 1),
    ("Player_Hit_1", 1),
    ("Player_Hit_2", 1),
    // W4-g22 — the female hurt family (`SoundFemaleHit[3]`,
    // `LegacySoundPlayer.cs:198-200`): case 20 (`:911-923`) picks
    // `Female_Hit_<Next(3)>`. The menuMode 2 gender toggle's male->female
    // preview plays it (`Main.cs:50391`); the voice-variant-2 hurt arm
    // (`Player.cs:38587`) is the same case.
    ("Female_Hit_0", 20),
    ("Female_Hit_1", 20),
    ("Female_Hit_2", 20),
    // The legacy "Player Killed" id 5 (`Player.PlayDeathSound`,
    // `Player.cs:39094`; `PlaySound(5)` at `:39100`) — the `Sounds/Player_Killed.xnb` asset.
    ("Player_Killed", 5),
    // W4-e10 — the female hurt family (`SoundFemaleHit[3]`,
    // `LegacySoundPlayer.cs:50`/:198-200): case 20 (`:911-923`) picks
    // `Female_Hit_<Next(3)>` — the `voiceOverride 2` / `voiceVariant 2`
    // arms (`Player.cs:38587`/:38707).
    // W4-e10 — the hurt voice's mount/armor int arms (`Player.cs:38655-
    // :38691`): `PlaySound(3, vector, 6/47/5/2)` (the Unicorn 52, the
    // Velociraptor 54, the Basilisk 61, the werewolf, the Necro set) and
    // `PlaySound(4, vector, 4)` (the Goat 55 / Wall Slime 56).
    ("NPC_Hit_5", 3),
    ("NPC_Hit_47", 3),
    // W4-e10 — `SoundID.BellHurt` (`SoundID.cs`, id 2 style 35): the
    // cowbell voice's hurt/death cue (`Player.cs:38599`/:38730) — the
    // case-2 style-35 music-pitch arm (`LegacySoundPlayer.cs:635-639`).
    ("Item_35", 2),
    // S1-E-21f — the drowning gasp (`Player.CheckDrowning`,
    // `Player.cs:23362`, `PlaySound(23)` at `:23428`): `SoundID.Drown = 23` (`SoundID.cs:68`),
    // case 23 (`LegacySoundPlayer.cs:947-956`) — Volume/Pan only, no draws.
    ("Drown", 23),
    // W4-e10 — the full-mana chime (`SoundID.MaxMana = 25`,
    // `Sounds/MaxMana.xnb`, `LegacySoundPlayer.cs:239`): case 25
    // (`:963-968`) — Volume/Pan only, no draws. The full-bar regen trigger
    // (`Player.cs:19664`) and `EmitMaxManaEffect` (`Player.cs:50417-50419`).
    ("MaxMana", 25),
    ("NPC_Hit_1", 3),
    // The NPC hit family (the C#'s sound id 3, `LegacySoundPlayer.cs:646`):
    // the per-kind hit cues (`NPC.HitSound`, `NPC.cs:6475`) — the Skeletron's
    // "NPC_Hit_2", the skeleton's, the bosses' rows.
    ("NPC_Hit_2", 3),
    ("NPC_Hit_3", 3),
    ("NPC_Hit_4", 3),
    ("NPC_Hit_6", 3),
    ("NPC_Hit_7", 3),
    ("NPC_Hit_8", 3),
    ("NPC_Hit_9", 3),
    ("NPC_Hit_11", 3),
    // S1-E-21g — the case-15/36 roar bank (`Sounds/Roar_0..2`,
    // `LegacySoundPlayer.cs:227-230`): the boss spawn/phase roars
    // (`NPC.cs:20375`/`:21946`/`:22169`/`:32418`), the EoC dash roars
    // (`:20500`/`:20694` — case 36) and the Sand Shark's quiet style-4
    // remap (`:40581`, case 15's ×0.25 arm).
    ("Roar_1", 15),
    ("Roar_2", 15),
    // S1-E-21g — the case-36 dash roars share the `SoundRoar` slots but
    // ride the legacy id 36 (`LegacySoundPlayer.cs:1320-1336`); the bank
    // resolves the asset by name, the play methods pass the case id.
    // S1-E-21g — the Pixie wing hum (`Sounds/Pixie`,
    // `LegacySoundPlayer.cs:178`, case 27 `:979-996`).
    ("Pixie", 27),
    // S1-E-21g — the wave-G death cues the AI-side plays name: the
    // leech head's tunnel-entry burst (`NPCDeath13`, `NPC.cs:50968`),
    // the tower dissolve (`NPCDeath22`, `:39059`) and the Moon Lord
    // crash cry (`NPCDeath61`, `:41432`); `NPC_Killed_6` (the parts'
    // laser wind-up, `:41838`/`:42338`/`:42611`) has its own row further
    // down in the bank.
    ("NPC_Killed_13", 4),
    ("NPC_Killed_61", 4),
    // S1-E-21h d77 — the Sharknado bolt's death cry (`Projectile.cs:73763`,
    // `PlaySound(4, Center, 19)` — the int overload, case 4 style 19; the
    // `Sounds/NPC_Killed_19.xnb` asset verified on disk).
    ("NPC_Killed_19", 4),
    // W4-c2 — the pillar shield-flash pair (`NPC.cs:39089`'s NPCDeath58
    // on the state flip, `:39093`'s NPCDeath3 on the first flash tick);
    // `Sounds/NPC_Killed_58.xnb` ships with the content, `NPC_Killed_3`
    // is already above — the bank-gap close for the 58 slot.
    ("NPC_Killed_58", 4),
    // S1-E-21g — the attack/shot cues the caster teleport plays
    // (`SoundID.Item8`, `NPC.cs:20862`/`:20931`) and the EoC servant
    // launch (`SoundID.Item14`, the goblin-fist arm `:19415`) — Item_8
    // is already in the wave-A bank; Item_14/17 join here.
    ("Item_14", 2),
    ("Item_17", 2),
    // The Headless Horseman's hit cue (`NPC.cs:12978`'s `NPCHit12`,
    // S1-F-13b's row) — S1-E-21 wave C closes the bank gap.
    ("NPC_Hit_12", 3),
    // S1-D-3 W-9 fishron wiring — Duke Fishron's hit cue
    // (`NPC.cs:13713`'s `NPCHit14`) — the S1-E-21 bank-gap closure.
    ("NPC_Hit_14", 3),
    // S1-D-3z — the Blood Zombie's hit cue (`NPC.cs:14613`'s NPCHit18).
    ("NPC_Hit_18", 3),
    // W4-d42 - the roster's hit cue (`SoundID.NPCHit32`).
    ("NPC_Hit_32", 3),
    ("NPC_Hit_19", 3),
    ("NPC_Hit_21", 3),
    // W4-d34 kinds 1-70: the Vulture's NPCHit28 (`NPC.cs:9563`), the Antlion's
    // NPCHit31 (`:9674`) — the `Sounds/NPC_Hit_*.xnb` assets ship; the bank close.
    ("NPC_Hit_28", 3),
    ("NPC_Hit_31", 3),
    // W4-d23 — the Flying Snake's hit cue (`NPC.cs:11920`'s NPCHit23):
    // the S1-E-21 wave-C bank-gap close.
    ("NPC_Hit_23", 3),
    // The small-kinds wiring wave (S1-D-3-wire-smallkinds): the Angry
    // Nimbus' NPCHit30 (`NPC.cs:12229`), the Dungeon Spirit's NPCHit36
    // (`:12747`) and the Force Bubble's NPCHit43 (`:13889`) — the
    // `Sounds/NPC_Hit_*.xnb` assets exist; S1-E-21 wave C's bank-gap close.
    ("NPC_Hit_30", 3),
    ("NPC_Hit_36", 3),
    ("NPC_Hit_43", 3),
    // W4-c4 merge dedupe: the antlion pair's NPCHit32 is the d42 row
    // above; the BloodFeeder's NPCHit13 is the d37 row below (one bank
    // row per cue - the spine-end precedent).
    ("NPC_Hit_39", 3),
    ("NPC_Hit_40", 3),
    ("NPC_Hit_42", 3),
    // S1-E-21h d75 part 4 — the 1054 SpiderBoulder's death cue
    // (`Projectile.cs:74865`, `SoundID.NPCHit29` = (3, 29),
    // `SoundID.cs:218`; `Sounds/NPC_Hit_29.xnb` verified on disk). The
    // row rides d3's pushed tip 2d01693ca — the bank closes the gap
    // ahead of the merge.
    ("NPC_Hit_29", 3),
    // The Force Bubble's hit cue (`NPC.cs:13889`'s `NPCHit43`) and the
    // Tesla Turret's (`NPC.cs:13930`'s `NPCHit53`, S1-F-13d).
    ("NPC_Hit_53", 3),
    ("NPC_Hit_51", 3),
    ("NPC_Hit_55", 3),
    ("NPC_Hit_57", 3),
    // W4-d37 — the NPCID 211-280 band's hit cues (the `SetDefaults` HitSound
    // rows): NPCHit5 (ice golem), NPCHit13 (blood feeder/jelly, ichor
    // sticker), NPCHit20 (blood crawlers), NPCHit23 (flying snake), NPCHit29
    // (black recluse wall), NPCHit45 (mushi ladybug), NPCHit46 (parrot),
    // NPCHit49 (reaper). The `Sounds/NPC_Hit_*.xnb` assets ship with the
    // content; S1-E-21 wave C's bank-gap close.
    ("NPC_Hit_13", 3),
    ("NPC_Hit_20", 3),
    ("NPC_Hit_45", 3),
    ("NPC_Hit_46", 3),
    ("NPC_Hit_49", 3),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_56", 3),
    ("NPC_Killed_60", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Killed_17", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_48", 3),
    ("NPC_Killed_50", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_34", 3),
    ("NPC_Hit_35", 3),
    ("NPC_Hit_52", 3),
    ("NPC_Killed_37", 4),
    ("NPC_Killed_38", 4),
    ("NPC_Killed_49", 4),
    ("NPC_Killed_55", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_44", 3),
    ("NPC_Killed_46", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_41", 3),
    ("NPC_Killed_43", 4),
    // W4-d40: the roster wave's NPC hit/death cues (the `Sounds/NPC_*.xnb`
    // assets ship with the content; the S1-E-21 bank-gap close).
    ("NPC_Hit_15", 3),
    // AUDIT-3 c0440 — `LoadAll` loads every `Sounds/NPC_Hit_<n>` and
    // `Sounds/NPC_Killed_<n>` asset (`LegacySoundPlayer.cs:245-252`; the
    // loop runs over the full `SoundNpcHit`/`SoundNpcKilled` arrays), and
    // the Target Dummy's aiStyle-92 hit-sound shuffle re-assigns HitSound
    // 15/16/17 (`NPC.cs:39237-39248`; `SoundID.NPCHit16`/`17`,
    // `SoundID.cs:192-194`). `NPC_Hit_10` (`SoundID.cs:180`) and
    // `NPC_Killed_68` (`SoundID.cs:412`) close the remaining bank gaps.
    ("NPC_Hit_10", 3),
    ("NPC_Hit_16", 3),
    ("NPC_Hit_17", 3),
    ("NPC_Killed_68", 4),
    // W4-g8 lane 1 batch 1 — the d22-d33 kinds' hit cues: the Vulture's
    // NPCHit28 (`NPC.cs:9563`), the Antlion's NPCHit31 (`:9674`), the
    // Pixie's NPCHit5 (`:9781`), the Wraith's NPCHit54 (`:9862`). The
    // jellies' NPCHit25 (`:9591`/`:9605`) is already above; the weapons'/
    // Mimic's NPCHit4 (`:9887`/`:9900`/`:9913`) and the Spike Ball's
    // NPCHit1 (`:9689`) are in the wave-A bank.
    ("NPC_Hit_54", 3),
    // W4-g8 lane 1 batch 2 — the WallCreeper's NPCHit29 (`NPC.cs:11067`/
    // `:11082`) and the Derpling's NPCHit22 (`:11247`).
    ("NPC_Hit_22", 3),
    // W4-g8 lane 1 batch 3 — the FlyingSnake's NPCHit23 (`NPC.cs:11920`).
    // W4-f42 — the sandstorm debris + desert family's cues (the S1-E-21
    // wave C bank-gap close): the Vulture's NPCHit28 (`NPC.cs:9563`), the
    // Antlion/WalkingAntlion's NPCHit31 (`:9674`/`:14862`), the
    // FlyingAntlion's NPCHit32 (`:14877`); the deaths NPCDeath31/34/35
    // (`:9564`/`:9675`+`:14863`/`:14878`). The Tumbleweed's Hit11/Death15
    // and the mummies' Hit1/Death6 are already above.
    ("NPC_Killed_31", 4),
    ("NPC_Killed_34", 4),
    ("NPC_Killed_35", 4),
    // W4-d9 wiring (d40 rows): the Phantasm Dragon's NPCHit56/NPCDeath60
    // (`NPC.cs:14425-14426`) — the `Sounds/NPC_*.xnb` assets ship with the
    // content; the S1-E-21 bank-gap close.
    // W4-d41 — the cavern crawdads' NPCHit33 (`NPC.cs:14674`) and the
    // shellies' NPCHit38 (`:14686`) — the bank-gap close.
    ("NPC_Hit_33", 3),
    ("NPC_Hit_38", 3),
    // W4-d41 — the salamanders' NPCHit50 (`NPC.cs:14699`).
    ("NPC_Hit_50", 3),
    // W4-d41 — the antlion charger's NPCHit31 (`NPC.cs:14836`) and the
    // swarmer's NPCHit32 (`:14850`).
    // W4-d41 — the desert ghouls' NPCHit37 (`NPC.cs:14890`).
    ("NPC_Hit_37", 3),
    // W4-d41 — the sand poachers' NPCHit13 (`NPC.cs:14941`).
    // W4-d36 census batch 0 - the tortoises' NPCHit24 (`NPC.cs:10939`/
    // `:10954`); the `Sounds/NPC_Hit_24.xnb` asset ships with the content.
    ("NPC_Hit_24", 3),
    // W4-d36 E4 batch 2 — the Black Recluse's NPCHit29 (`NPC.cs:11038`,
    // the spider cue); the `Sounds/NPC_Hit_29.xnb` asset ships with the
    // content.
    // W4-d36 E4 batch 3 — the pigron trio's NPCHit27 (`NPC.cs:11136`/
    // `:11149`/`:11287`, the pig cue); the `Sounds/NPC_Hit_27.xnb` asset
    // ships with the content.
    ("NPC_Hit_27", 3),
    // W4-d36 E4 batch 4 — the Lihzahrd pair's NPCHit26 (`NPC.cs:11541`/
    // `:11554`, the lizard cue); the `Sounds/NPC_Hit_26.xnb` asset ships
    // with the content.
    ("NPC_Hit_26", 3),
    ("NPC_Killed_1", 4),
    ("NPC_Killed_2", 4),
    ("NPC_Killed_3", 4),
    ("NPC_Killed_4", 4),
    ("NPC_Killed_5", 4),
    ("NPC_Killed_6", 4),
    // S1-E-21h d77 — the Stardust Jellyfish's death cry
    // (`Projectile.cs:73887`'s `PlaySound(4, x, y, 7)`) — the
    // `Sounds/NPC_Killed_7.xnb` asset verified on disk.
    // S1-E-21h f1 owed-arm phase — the Stardust jellyfish 539's death cry
    // (`Projectile.cs:73887`, `SoundID.NPCDeath7`; the `Sounds/
    // NPC_Killed_7.xnb` asset verified on disk).
    // W4-d123 — the wave-break skip cue (`DD2Event.cs:1783`'s `NPCDeath7`,
    // `SoundID.cs:290` = LegacySoundStyle(4, 7)).
    ("NPC_Killed_7", 4),
    // The Wyvern's death cue (`NPC.cs:9951`'s `NPCDeath8`, S1-D-3 wyvern)
    // — the `Sounds/NPC_Killed_8.xnb` asset ships with the content.
    ("NPC_Killed_8", 4),
    // W4-f2 reconcile (e9 union, research/94 §3) — the Vile Spit's
    // `ai[0] == 2` tick cry (`SoundID`-less `PlaySound(4, pos, 9)`,
    // `NPC.cs:21575`; `Sounds/NPC_Killed_9.xnb`).
    ("NPC_Killed_9", 4),
    ("NPC_Killed_10", 4),
    ("NPC_Killed_11", 4),
    ("NPC_Killed_12", 4),
    ("NPC_Killed_14", 4),
    ("NPC_Killed_15", 4),
    // The Headless Horseman's death cue (`NPC.cs:12987`'s `NPCDeath18`,
    // S1-F-13b's row) — S1-E-21 wave C closes the bank gap.
    ("NPC_Killed_18", 4),
    // W4-c4 merge dedupe: the BloodFeeder's NPCDeath19 is the d37 row
    // below (one bank row per cue).
    // S1-D-3 W-9 fishron wiring — Duke Fishron's death cue
    // (`NPC.cs:13714`'s `NPCDeath20`) — the S1-E-21 bank-gap closure.
    ("NPC_Killed_20", 4),
    // S1-D-3z — the Blood Zombie's death cue (`NPC.cs:14614`'s NPCDeath21).
    ("NPC_Killed_21", 4),
    // W4-d42 - the roster's death cue (`SoundID.NPCDeath22`, `SoundID.cs:320`).
    ("NPC_Killed_22", 4),
    ("NPC_Killed_24", 4),
    // W4-d34 kinds 1-70: the jellyfish pair's NPCDeath28 (`NPC.cs:9592`/`:9606`),
    // the Vulture's NPCDeath31 (`:9564`), the Antlion's NPCDeath34 (`:9675`).
    ("NPC_Killed_28", 4),
    // W4-d23 — the Flying Snake's death cue (`NPC.cs:11922`'s NPCDeath26).
    ("NPC_Killed_26", 4),
    // W4-d36 census batch 0 - the tortoises' NPCDeath27 (`NPC.cs:10941`/
    // `:10956`); the `Sounds/NPC_Killed_27.xnb` asset ships with the content.
    ("NPC_Killed_27", 4),
    // W4-d36 E4 batch 2 — the Black Recluse's NPCDeath32 (`NPC.cs:11039`,
    // the spider death cue); the `Sounds/NPC_Killed_32.xnb` asset ships
    // with the content.
    ("NPC_Killed_32", 4),
    // W4-d36 E4 batch 3 — the pigron trio's NPCDeath30 (`NPC.cs:11137`/
    // `:11150`/`:11288`, the pig death cue); the `Sounds/NPC_Killed_30.xnb`
    // asset ships with the content.
    ("NPC_Killed_30", 4),
    // W4-d36 E4 batch 4 — the Lihzahrd pair's NPCDeath29 (`NPC.cs:11542`/
    // `:11555`, the lizard death cue); the `Sounds/NPC_Killed_29.xnb`
    // asset ships with the content.
    ("NPC_Killed_29", 4),
    // The small-kinds wiring wave (S1-D-3-wire-smallkinds): the Angry
    // Nimbus' NPCDeath33 (`NPC.cs:12230`), the Dungeon Spirit's NPCDeath39
    // (`:12748`) and the Force Bubble's NPCDeath45 (`:13890`) — the
    // `Sounds/NPC_Killed_*.xnb` assets exist; the bank-gap close.
    // W4-d35 (A): the 73/74/75/77/78 cues - NPCHit5/NPCDeath7 already
    // landed with W4-d37 (the ice golem/beetles rows); dedupe keeps those.
    // W4-d35 (B): the 79/80/82/83/84 hit/death cues (the Sounds/NPC_*.xnb
    // assets ship; the S1-E-21 wave-C bank-gap close).
    ("NPC_Killed_52", 4),
    // W4-d35 (E): the 103 GreenJellyfish NPCDeath28 already landed with
    // W4-d34 (the BlueJellyfish row); dedupe keeps that row.
    // W4-d35 (F): the 110/112/116/120/121 hit/death cues (the Sounds/NPC_*.xnb
    // assets ship; the S1-E-21 wave-C bank-gap close).
    ("NPC_Killed_33", 4),
    ("NPC_Killed_39", 4),
    ("NPC_Killed_45", 4),
    // W4-c3 merge dedupe: the Water Bolt Mimic's NPCDeath52
    // (`NPC.cs:17746`) is already registered by the d35 (B) row above
    // (the spine-end precedent - one bank row per cue).
    // W4-c4 merge dedupe: the antlion swarmer's NPCDeath35 is the
    // `NPC_Killed_35` row above (one bank row per cue).
    ("NPC_Killed_42", 4),
    ("NPC_Killed_44", 4),
    // W4-f2 closeout (e9b tail union, research/94 §10) — Medusa's
    // stone-gaze cry (`NPC.cs:57049`, `PlaySound(4, pos, 17)` int
    // overload) and the balloon pops' `NPCDeath63` (`NPC.cs:43726`/
    // `:47951`/`:48062`; the Windy Balloon type 594's `DeathSound` at
    // `:16756`, the style façade; `SoundID.cs:402`).
    ("NPC_Killed_63", 4),
    // The Force Bubble's death cue (`NPC.cs:13890`'s `NPCDeath45`) and the
    // Tesla Turret's (`NPC.cs:13931`'s `NPCDeath56`, S1-F-13d).
    ("NPC_Killed_56", 4),
    // W4-f2 reconcile (e9 union, research/94 §3) — the Ghost's flee cry
    // (`NPC.cs:24845`'s `SoundID.NPCDeath55`, the aiStyle-22 type-316
    // `localAI[3]` 0→1 latch; the style façade).
    ("NPC_Killed_54", 4),
    ("NPC_Killed_57", 4),
    ("NPC_Killed_59", 4),
    ("NPC_Killed_62", 4),
    // W4-d33 — `SoundID.NPCDeath66` (`SoundID.cs:408`, the `DeathSound`
    // row at `NPC.cs:11904`). d42 batch-3's bank row,
    // constants-copy (keep-one d37c-E3).
    ("NPC_Killed_66", 4),
    // W4-d37 — the NPCID 211-280 band's death cues (the `SetDefaults`
    // DeathSound rows): NPCDeath7 (ice golem), NPCDeath16 (beetles),
    // NPCDeath19 (blood feeder/jelly, ichor sticker), NPCDeath23 (blood
    // crawlers), NPCDeath26 (flying snake), NPCDeath32 (black recluse wall),
    // NPCDeath47 (mushi ladybug), NPCDeath48 (parrot), NPCDeath51 (reaper).
    ("NPC_Killed_16", 4),
    ("NPC_Killed_23", 4),
    ("NPC_Killed_47", 4),
    ("NPC_Killed_48", 4),
    ("NPC_Killed_51", 4),
    // W4-d125 RETIRE dedupe fold (research/319 §2): the Empress 636's
    // death cue (`NPC.cs:17197` `SoundID.NPCDeath65`) — d43's batch-1
    // row kept verbatim; the d125 roster's `death_sound` arm reads it.
    ("NPC_Killed_65", 4),
    // W4-g8 lane 1 batch 1 — the d22-d33 kinds' death cues: the Pixie's
    // NPCDeath7 (`NPC.cs:9783`), the jellies' NPCDeath28 (`:9592`/`:9606`),
    // the Vulture's NPCDeath31 (`:9564`), the Antlion's NPCDeath34
    // (`:9675`), the Wraith's NPCDeath52 (`:9863`). The weapons'/Mimic's
    // NPCDeath6 (`:9888`/`:9901`/`:9914`) and the Spike Ball's NPCDeath1
    // (`:9690`) are in the wave-A bank.
    // W4-g8 lane 1 batch 2 — the WallCreeper's NPCDeath32 (`NPC.cs:11068`/
    // `:11083`) and the Derpling's NPCDeath25 (`:11248`).
    ("NPC_Killed_25", 4),
    // W4-g8 lane 1 batch 3 — the FlyingSnake's NPCDeath26 (`NPC.cs:11922`).
    // W4-d41 — the cavern crawdads' NPCDeath36 (`NPC.cs:14675`) and the
    // shellies' NPCDeath41 (`:14687`) — the bank-gap close.
    ("NPC_Killed_36", 4),
    ("NPC_Killed_41", 4),
    // W4-d41 — the salamanders' NPCDeath53 (`NPC.cs:14700`).
    ("NPC_Killed_53", 4),
    // W4-d41 — the antlion charger's NPCDeath34 (`NPC.cs:14837`) and the
    // swarmer's NPCDeath35 (`:14851`).
    // W4-d41 — the desert ghouls' NPCDeath40 (`NPC.cs:14891`).
    ("NPC_Killed_40", 4),
    // W4-d41 — the sand poachers' NPCDeath19 (`NPC.cs:14942`).
    ("NPC_Hit_58", 3),
    ("NPC_Killed_67", 4),
    ("NPC_Killed_64", 4),
    // The NPC death family (the sound id 4, `LegacySoundPlayer.cs:676`): the
    // per-kind death cues (`NPC.DeathSound`, `NPC.cs:6477`).
    ("Double_Jump", 16),
    // S1-E-21 wave D — the fast-run footstep (`SoundID.Run = 17`,
    // `SoundID.cs:56`; `Player.SpawnFastRunParticles`, `Player.cs:20214`;
    // `SoundRun` loads `Sounds/Run`, `LegacySoundPlayer.cs:236`).
    ("Run", 17),
    // `SoundEngine.PlaySound(8/:9)` — `WorldGen.OpenDoor` (`WorldGen.cs:37732`)
    // and `CloseDoor` (`:31906`).
    ("Door_Opened", 8),
    ("Door_Closed", 9),
    // S1-E-21i — the wiring switch click (`Wiring.HitSwitch`'s seven
    // `PlaySound(28, ...)` sites, `Wiring.cs:267`/`:272`/`:285`/`:310`/
    // `:323`/`:339`/`:375`); `SoundMech[0]` loads `Sounds/Mech_0`
    // (`LegacySoundPlayer.cs:22`/:176, the one-entry array).
    ("Mech_0", 28),
    // `SoundID.Item4 = new LegacySoundStyle(2, 4)` (`SoundID.cs:422`) — the
    // dial arm (`Player.cs:32642`/:32652, `SoundEngine.PlaySound(SoundID.Item4,
    // ...)`); the legacy Item track, like `Item_1` above.
    ("Item_4", 2),
    // `SoundEngine.PlaySound(7)` — the craft grant (`CraftingEffects.cs:51`,
    // `SpawnEffects_BeforeGrantingItem` ← `OnCraft`); `SoundID.Grab = 7`
    // (`SoundID.cs`), the `Grab.xnb` cue.
    ("Grab", 7),
    // The chest-open click's menu cues (`Player.cs:33231/:33226/:33236` —
    // open 10 / close 11 / re-open 12; the per-tick range close plays 11 at
    // `:33207`): `SoundID.MenuOpen/MenuClose/MenuTick = 10/11/12`
    // (`SoundID.cs:42/44/46`).
    ("Menu_Open", 10),
    ("Menu_Close", 11),
    ("Menu_Tick", 12),
    // W4-c24 — the Journey research cues (`SoundID.Research = 63` /
    // `ResearchComplete = 64`, `SoundID.cs:148/:150`): the sacrifice thunk
    // picks `SoundResearch[Next(1, 4)]` (`LegacySoundPlayer.cs:480-492`), the
    // completion chime is `SoundResearch[0]` (`:493-502`); the bank loads
    // `Sounds/Research_0..3` (`:188-191`).
    ("Research_0", 64),
    ("Research_1", 63),
    ("Research_2", 63),
    ("Research_3", 63),
    // `SoundEngine.PlaySound(24)` — the town-NPC talk open
    // (`Main.cs:44222`); `SoundID.Chat = 24` (`SoundID.cs:70`), the
    // `Sounds/Chat` cue (`LegacySoundPlayer.cs:202`, case 24 `:957-962`).
    ("Chat", 24),
    // W4-f48 parry wave — `SoundEngine.PlaySound(25, base.Center)` on the
    // shield-parry cooldown's zero tick (`Player.cs:32019`); legacy id 25
    // is the MaxMana cue (`SoundID.MaxMana = 25`, `LegacySoundPlayer.cs`
    // case 25 — `SoundInstanceMaxMana`, Volume/Pan only, no draws).
    // W4-d79 — `SoundEngine.PlaySound(25)` — the full-mana refill chime
    // (`Player.UpdateManaRegen`, `Player.cs:19664`); `SoundID.MaxMana = 25`
    // (`SoundID.cs:72`), the `Sounds/MaxMana` cue
    // (`LegacySoundPlayer.cs:239`, case 25 `:963-968`).
    // W4-d79 — the Moon Lord crash cry's single-instance slot
    // (`SoundInstanceMoonlordCry`, `LegacySoundPlayer.cs:82`/:301, case 41
    // `:1380-1386`): `SoundID.MoonLord = 41` (`SoundID.cs:104`). The case
    // re-creates from `SoundNpcKilled[10]` — the SAME `Sounds/NPC_Killed_10`
    // asset the case-4 death family loads (`:251`), so the bank resolves the
    // cry through that name; the dedicated `Moonlord_Cry` row pins the case
    // id 41 for the attenuation gate (the custom player-distance volume rides
    // `play_moonlord_cry`, NOT the draw-free `play_single_voice` pool — the
    // case draws one `Next(-10, 11)` pitch). Orphaned: no `PlaySound(41)`
    // caller exists in the decompile (the E21 class — the seam is
    // table-complete for the future Moon Lord death wiring).
    ("Moonlord_Cry", 41),
    // `SoundEngine.PlaySound(40)` — the capture camera's shutter
    // (`CaptureInterface.cs:1592`); `SoundID.Camera = 40` (`SoundID.cs:102`),
    // the `Sounds/Camera` cue (`LegacySoundPlayer.cs:210`, case 40 `:1370`).
    ("Camera", 40),
    // `SoundEngine.PlaySound(22, X*16, Y*16)` — `Chest.Unlock`/`Chest.Lock`
    // (`Chest.cs:404`/:478); `SoundID.Unlock = 22` (`SoundID.cs:66`), the
    // positional `Unlock.xnb` cue.
    ("Unlock", 22),
    // `SoundID.Item53/55/56` — the minecart cues: the landing thud
    // (`DelegateMethods.cs:248-251`), the rolling rattle
    // (`Player.cs:19983`) and the bouncy bumper
    // (`DelegateMethods.cs:253-256`); the legacy Item track like `Item_1`.
    ("Item_53", 2),
    ("Item_55", 2),
    ("Item_56", 2),
    // W4-c14 - the Pogo Stick's hop cue (`SoundID.Item168`,
    // `Player.cs:19784`/`:20764`; `Sounds/Item_168.xnb`).
    ("Item_168", 2),
    // W4-c14 - the Meowcart's case-37 slot pair (`LegacySoundPlayer.cs:1339`
    // `Next(57, 59)`; `Mount.cs:661`/`:666` play legacy id 37).
    ("Item_57", 37),
    ("Item_58", 37),
    // W4-d79 PITCH SEAL — case 39 Drip (`SoundID.Drip = 39`,
    // `SoundID.cs:100`; `Sounds/Drip_0..2.xnb`, the 3-slot
    // `SoundInstanceDrip` array `LegacySoundPlayer.cs:14`/`:215-217`).
    // The gore pool's drip collision plays them (`Gore.cs:1026` style
    // Next(2), `:1038` fixed style 2) — `Audio::play_drip`.
    ("Drip_0", 39),
    ("Drip_1", 39),
    ("Drip_2", 39),
    // S1-E-21 wave A — the item-use family: every `Sounds/Item_<style>.xnb`
    // an `Item.UseSound` row names (`itemdata.rs::use_sound` →
    // `soundid.rs::SOUND_STYLES`, `SoundID.cs:416-836`'s
    // `new LegacySoundStyle(2, style)` rows), plus 18/19 — the style-1
    // variation remap's targets (`LegacySoundPlayer.cs:539-550`).
    ("Item_2", 2),
    ("Item_3", 2),
    ("Item_5", 2),
    ("Item_6", 2),
    ("Item_7", 2),
    ("Item_8", 2),
    ("Item_9", 2),
    ("Item_10", 2),
    ("Item_11", 2),
    ("Item_12", 2),
    ("Item_13", 2),
    // S1-E-21h — the projectile-wave bank gaps: the bomb blast's Item14
    // (`Projectile.cs:78331`/:78386), the dart/petal latch's Item17
    // (`:55314`/:55324`/:55358`), the laser latch's Item33 (`:55232`/
    // `:55242`/:55309`) and the Inferno Fork's Item74 (`:28363`).
    ("Item_33", 2),
    ("Item_74", 2),
    // S1-E-21h d77 — the Kill()-tail bank gaps: the Flairon bubble's Item54
    // (`Projectile.cs:72851`), the snowball's Item51 (`:74762`), the
    // Houndius fireball's Item45 (`:75278`), the electrosphere's Item94
    // (`:73530`), the Xenopopper's Item96 (`:73400`), the barnacle's
    // Item167 (`:75288`) and the rocket families' Item62
    // (`Kill_Bombs_DoUsualKillCode` `:77737`-`:78146`). All seven `.xnb`
    // assets verified on disk.
    ("Item_45", 2),
    ("Item_51", 2),
    ("Item_54", 2),
    ("Item_62", 2),
    ("Item_94", 2),
    ("Item_96", 2),
    // S1-E-21h f1 — the fourth projectile-sound batch's bank gaps: the
    // Houndius Kill's Item45 (`Projectile.cs:75278`), the Flairon bubble's
    // Item54 (`:72851`), the Crystal Pulse's Item110 (`:73294`), the
    // Xenopopper's Item96 (`:73400`), the Electrosphere's Item94 (`:73530`),
    // the snowball's Item51 (`:74762`) and the barnacle's Item167 (`:75288`).
    ("Item_110", 2),
    ("Item_167", 2),
    ("Item_15", 2),
    ("Item_16", 2),
    ("Item_18", 2),
    ("Item_19", 2),
    ("Item_20", 2),
    ("Item_21", 2),
    ("Item_23", 2),
    ("Item_25", 2),
    ("Item_28", 2),
    ("Item_29", 2),
    ("Item_31", 2),
    ("Item_32", 2),
    ("Item_34", 2),
    // W4-c13 — `SoundID.Item36` (legacy id-2 style 36, `SoundID.cs:486`;
    // `Sounds/Item_36.xnb`). The Bell voice arm's `SoundID.BellHurt` is the
    // legacy id-2 style 35 = `Item_35` (`SoundID.cs:1140`, row above),
    // played at `NPC.cs:82503`.
    ("Item_36", 2),
    // S1-P-i45: the reforge's non-top-tier cue (`SoundID.Item37`,
    // `Main.cs:43029`; `Sounds/Item_37.xnb`).
    ("Item_37", 2),
    // W4-e28 - the Ammo Box's use cue (`SoundID.Item149 = new
    // LegacySoundStyle(2, 149)`, `SoundID.cs:714`; `Player.cs:32935`'s
    // `PlaySound(SoundID.Item149, position)`; `Sounds/Item_149.xnb`).
    ("Item_149", 2),
    // W4-f34 — the Dead Cells Potion Station's use cue (`SoundID.Item179 =
    // new LegacySoundStyle(2, 179).WithVolume(0.6f)`, `SoundID.cs:774`;
    // `Player.cs:32917`'s `PlaySound(SoundID.Item179, position)`;
    // `Sounds/Item_179.xnb`). The 0.6 style volume rides the doors arm's
    // volume_scale (the unpitched e28 seam).
    ("Item_179", 2),
    // a19-audio-cues-6 — the bank-gap sweep: every remaining
    // `Sounds/Item_<n>.xnb` the wave bank ships gets its id-2 row (the
    // legacy `SoundID.Item<n> = CreateTrackable(..., 2)` space). The 26
    // with real C# call sites (Item26/46/47/91/107/116/118/119/120/121/
    // 123/154/155/160/161/162/163/164/165/166/169/171/182/197/198/…) were
    // unreachable before; the rest are latent rows for the same assets.
    ("Item_22", 2),
    ("Item_26", 2),
    ("Item_46", 2),
    ("Item_47", 2),
    ("Item_65", 2),
    ("Item_68", 2),
    ("Item_70", 2),
    ("Item_86", 2),
    ("Item_87", 2),
    ("Item_91", 2),
    ("Item_93", 2),
    ("Item_101", 2),
    ("Item_104", 2),
    ("Item_107", 2),
    ("Item_112", 2),
    ("Item_116", 2),
    ("Item_118", 2),
    ("Item_119", 2),
    ("Item_120", 2),
    ("Item_121", 2),
    ("Item_122", 2),
    ("Item_123", 2),
    ("Item_129", 2),
    ("Item_131", 2),
    ("Item_154", 2),
    ("Item_155", 2),
    ("Item_160", 2),
    ("Item_161", 2),
    ("Item_162", 2),
    ("Item_163", 2),
    ("Item_164", 2),
    ("Item_165", 2),
    ("Item_166", 2),
    ("Item_169", 2),
    ("Item_171", 2),
    ("Item_175", 2),
    ("Item_178", 2),
    ("Item_180", 2),
    ("Item_182", 2),
    ("Item_191", 2),
    ("Item_194", 2),
    ("Item_195", 2),
    ("Item_197", 2),
    ("Item_198", 2),
    ("Item_199", 2),
    ("Item_200", 2),
    ("Item_201", 2),
    ("Item_202", 2),
    ("Item_203", 2),
    ("Item_204", 2),
    ("Item_205", 2),
    ("Item_206", 2),
    ("Item_207", 2),
    ("Item_208", 2),
    ("Item_209", 2),
    ("Item_38", 2),
    ("Item_39", 2),
    ("Item_40", 2),
    ("Item_41", 2),
    ("Item_43", 2),
    ("Item_44", 2),
    // S1-E-21h d75 part 4 — the Meowmere star's case-37 variation pair
    // (`LegacySoundPlayer.cs:1337-1347`: `Next(57, 59)` picks the
    // SoundItem slot; `Sounds/Item_57.xnb`/`Item_58.xnb` verified on
    // disk). The 502 row landed with d75 part 5 (`:5732-5742`) — the
    // owed bounce gate is live through `spawn_with_data`. AUDIT-19
    // `a19-audio-cues-1`: the bank (`SFX_CUES`) is keyed by ASSET name, so
    // the pair is registered ONCE, under the legacy play id 37 (`:514-515`).
    // C# `SoundID.Item57/58 = new LegacySoundStyle(2, 57/58)`
    // (`SoundID.cs:528`/`:530`) are the item-use style rows (kept in
    // `soundid::SOUND_STYLES`), NOT a second asset row; the case-37 body
    // loads the SAME `SoundItem[57/58]` assets (`:1339-1345`). A second
    // `(..., 2)` bank row was dead data under the first-match lookup
    // (`kill_npc_cue`, `sound_type`) and decoded the two files twice. Both
    // ids share the same audibility class (unscaled, non-ambient).
    // W4-g23 - the star-game hit pair's case-37 slots (`LegacySoundPlayer.cs:1337-1347`):
    // `Main.rand.Next(57, 59)` picks `SoundItem[57..58]` - the
    // `Sounds/Item_57/58.xnb` assets. Registered under the legacy id 37 (the
    // case that plays them, `Main.cs:64885`), the `Coin_N`→38 precedent; the
    // id-2 item-use family gates explicitly at its own call sites, so a
    // future style-57/58 use sound is unaffected (2 and 37 share the same
    // audibility class — both outside 30..=35, neither ambient-scaled).
    ("Item_59", 2),
    ("Item_60", 2),
    ("Item_61", 2),
    // S1-E-21h d76 DOC-SWEEP — the Kill()-tail blast cue (the Jim's Drone /
    // RC Car's `SoundID.Item62`, `Projectile.cs:70865`; the asset is on disk).
    // S1-E-21h f1 fifth batch — the rocket families' Item62
    // (`Kill_Bombs_DoUsualKillCode` `Projectile.cs:77737`/`:77781`/`:77820`/
    // `:77859`/`:77897`/`:77983`/`:78025`/`:78146`, the II-kind / shrapnel /
    // cluster / Rocket-III cues; the `.xnb` asset verified on disk).
    ("Item_63", 2),
    ("Item_64", 2),
    ("Item_66", 2),
    ("Item_67", 2),
    ("Item_69", 2),
    ("Item_71", 2),
    ("Item_72", 2),
    ("Item_73", 2),
    ("Item_75", 2),
    ("Item_76", 2),
    ("Item_77", 2),
    ("Item_78", 2),
    ("Item_79", 2),
    ("Item_80", 2),
    ("Item_81", 2),
    ("Item_82", 2),
    ("Item_83", 2),
    ("Item_84", 2),
    ("Item_85", 2),
    // S1-E-21h f1 final phase — the 1037/1049 Kill arm's Item89
    // (`Projectile.cs:73868`, cue-first before the 192×scale recentre;
    // the rows ride e3's pushed tip `1d26efa9`, the arm is inert until
    // the merge; the `.xnb` asset verified on disk).
    ("Item_89", 2),
    // S1-E-21h f1 final phase — the 1054 SpiderBoulder's NPCHit29
    // (`Projectile.cs:74867`, `SoundID.NPCHit29 = (3, 29)`,
    // `SoundID.cs:218` — case 3's 20..54 ×0.5 arm + one pitch draw;
    // the row rides d3's pushed tip `2d01693c`, the arm is inert until
    // the merge; the `.xnb` asset verified on disk).
    ("Item_88", 2),
    // W4-c14 M2-MOUNT-4 — the Santank gift-box drop cue
    // (`Mount.cs:3300`, `SoundID.Item89` — `Sounds/Item_89.xnb`).
    ("Item_90", 2),
    ("Item_92", 2),
    ("Item_95", 2),
    ("Item_97", 2),
    ("Item_98", 2),
    ("Item_99", 2),
    ("Item_100", 2),
    ("Item_102", 2),
    ("Item_103", 2),
    ("Item_105", 2),
    ("Item_106", 2),
    ("Item_108", 2),
    ("Item_109", 2),
    ("Item_111", 2),
    // S1-E-21h d77 — the Crystal Pulse's death cue (`Projectile.cs:73294`,
    // `SoundID.Item110`; the `.xnb` verified on disk).
    ("Item_113", 2),
    // S1-E-21h d76 — the second projectile-sound wave's bank gaps: the
    // Cannon Explosive's portal pair (`Projectile.cs:54089`/`:54093`), the
    // Phantasmal Bolt's `Next(2)` cue pick (`:55274`/`:55278`), the golf
    // strike's Item126 (`:52467`), the Laser Drill's hum (`:66248`), the
    // whip tip's Item153/193 (`:47732`/`:47728`) and the Sun Dance's
    // Item159 (`:44988`). All `.xnb` assets verified on disk.
    ("Item_114", 2),
    ("Item_115", 2),
    ("Item_124", 2),
    ("Item_125", 2),
    ("Item_126", 2),
    ("Item_132", 2),
    ("Item_153", 2),
    ("Item_159", 2),
    ("Item_193", 2),
    // Item42 IS a legacy id-2 style (`SoundID.cs:498`) — the SantaNK1
    // missile's latch (`Projectile.cs:55161`, S1-E-21h d76). The landed
    // wave's "trackable" deferral was a misclassification; the Flaming
    // Wood 325's twin (`:55194`) stays as landed (slice A, keep-one).
    ("Item_42", 2),
    ("Item_117", 2),
    ("Item_128", 2),
    ("Item_130", 2),
    // W4-e10 — the buff-station family's cues (`Player.cs:32917`/:32935):
    // the Dead Cells Potion Station 699 plays `SoundID.Item179`, the Ammo
    // Box 287 plays `SoundID.Item149` (`Sounds/Item_179.xnb`/:`Item_149.xnb`).
    // W4-g49 `58 InstrumentSound` — the guitar chords and drum hits: the
    // int-overload `PlaySound(47..52)` remaps to `SoundItem[133..138]`
    // (`LegacySoundPlayer.cs:1219-1239`, `num = 133 + type - 47`) and
    // `PlaySound(53..62)` to `SoundItem[139..148]` (`:1241-1253`,
    // `num = 139 + type - 53`). `Player.PlayGuitarChord` (`Player.cs:46671`)
    // and `PlayDrums` (`:46705`) name the int types.
    ("Item_133", 2),
    ("Item_134", 2),
    ("Item_135", 2),
    ("Item_136", 2),
    ("Item_137", 2),
    ("Item_138", 2),
    ("Item_139", 2),
    ("Item_140", 2),
    ("Item_141", 2),
    ("Item_142", 2),
    ("Item_143", 2),
    ("Item_144", 2),
    ("Item_145", 2),
    ("Item_146", 2),
    ("Item_147", 2),
    ("Item_148", 2),
    // W4-d80 — the Laser Drill 445's loop cue (`SoundID.Item132`,
    // `Projectile.cs:66248`; `Sounds/Item_132.xnb`).
    ("Item_151", 2),
    ("Item_152", 2),
    ("Item_156", 2),
    ("Item_157", 2),
    ("Item_158", 2),
    ("Item_174", 2),
    // W4-e10 — the Dead Cells Potion Station 699's cue (`Player.cs:32917`,
    // `SoundID.Item179`; `Sounds/Item_179.xnb`, volume 0.6).
    ("Item_181", 2),
    ("Item_183", 2),
    ("Item_184", 2),
    ("Item_185", 2),
    ("Item_186", 2),
    ("Item_187", 2),
    ("Item_188", 2),
    // W4-d16 — the kite reel cue (`SoundID.Item192`, `Projectile.cs:48508`;
    // `Sounds/Item_192.xnb`). The case-2 192 arm draws nothing and reads
    // `Projectile.kiteSoundPitch` (the port's pitchOffset seam, sound.rs).
    ("Item_192", 2),
    // W4-d80 — the drill/chainsaw held-tool loop cues (`SoundID.Item189`/
    // `Item190`, `Projectile.cs:25514`/`:25519`; the aiStyle-20 machine's
    // 20/15-tick `soundDelay` cadence).
    ("Item_189", 2),
    ("Item_190", 2),
    ("Item_196", 2),
    ("Item_210", 2),
    // W4-f2 closeout (e9b tail union, research/94 §10) — the NPC AI sites'
    // Item cues (`SoundID.Item167/170/172` = `LegacySoundStyle(2, N)`,
    // `SoundID.cs:750-760`; `Item150` `:716`): the Queen Slime's landing
    // thud (`NPC.cs:45558`), the Blood Nautilus' volley/scream
    // (`:47263`/`:47268`/`:47293`) and the Big Mimic's projectile-reflect
    // tink (`:66429`).
    ("Item_170", 2),
    ("Item_172", 2),
    ("Item_150", 2),
    // `SoundID.Roar` = 15 (`SoundID.cs`) — the boss-summon roar
    // (`Player.cs:43765`'s `SoundEngine.PlaySound(15, ...)`; the `Roar_0`
    // cue family).
    ("Roar_0", 15),
    // `LegacySoundPlayer` case 43 (`LegacySoundPlayer.cs:454-476`) — the
    // thunder strike: `SoundThunder[Next(6)]` from `Sounds/Thunder_0..5`,
    // played by `UpdateWeather` when the thunder delay hits 0
    // (`Main.cs:60395`). Ambient type: the ambient-volume slider.
    ("Thunder_0", 43),
    ("Thunder_1", 43),
    ("Thunder_2", 43),
    ("Thunder_3", 43),
    ("Thunder_4", 43),
    ("Thunder_5", 43),
    // `LegacySoundPlayer` case 19 (`:871-911`) — the splash family; the
    // liquid-merge shimmer arm plays `SoundSplash[4]` (`WorldGen.cs:4644`).
    // S1-E-21f — the player entry/exit splashes (`Player.cs:27806`/`:27819`/
    // `:27832`/`:27846` + the `:27900-27940` exit twins): styles 0 (water),
    // 1 (honey/lava, the default Style 1), 2/3 (shimmer, ×0.75).
    ("Splash_0", 19),
    ("Splash_1", 19),
    ("Splash_2", 19),
    ("Splash_3", 19),
    ("Splash_4", 19),
    // S1-E-21f — slot 5 completes the `SoundSplash[6]` bank
    // (`LegacySoundPlayer.cs:120` declared, `:231-234` loaded); case 19's 4/5 cross-suppression
    // (`:892-909`) gates the returned instance only — the port spawns a
    // fresh source (the standing D4 deviation), so both slots play.
    ("Splash_5", 19),
    // The zombie bank's critter slots (`LegacySoundPlayer.cs:214-222`'s
    // `Sounds/Zombie_ + k`, the 131-entry bank `:112`) behind the critter
    // table's legacy ids (S1-E-25: `NPC.UpdateNPC_CritterSounds`): the sound
    // type is the legacy id the case resolves through (30/31/32/33/44/46/
    // 67/68/69 — the ambient-scaling list `:1451-1473`).
    // AUDIT-4 p00130 c3873 — the wired FighterMoan slots (`PlaySound(29,
    // ..., 9/20/105/124/125)`, case 29's Style-is-the-slot row,
    // `LegacySoundPlayer.cs:1045`): the 131-entry `SoundZombie` bank
    // (`:219-222`) has all of them. `zombie_asset` in ambient_sound.rs must
    // also name them (no `Zombie_0` fallback).
    ("Zombie_9", 29),
    ("Zombie_20", 29),
    ("Zombie_105", 29),
    ("Zombie_124", 29),
    ("Zombie_125", 29),
    ("Zombie_10", 30),
    ("Zombie_11", 30),
    ("Zombie_12", 30),
    ("Zombie_13", 31),
    ("Zombie_14", 32),
    ("Zombie_15", 33),
    ("Zombie_16", 32),
    ("Zombie_17", 32),
    ("Zombie_18", 32),
    ("Zombie_19", 32),
    ("Zombie_106", 44),
    ("Zombie_107", 44),
    ("Zombie_108", 44),
    ("Zombie_110", 46),
    ("Zombie_111", 46),
    ("Zombie_112", 46),
    ("Zombie_113", 46),
    ("Zombie_114", 46),
    ("Zombie_118", 67),
    ("Zombie_119", 67),
    ("Zombie_120", 67),
    // R-L9-1 — the case-66 three-slot moan bank (`LegacySoundPlayer.cs:
    // 1180-1199`): `Main.rand.Next(121, 124)` picks one, volume ×0.45. The
    // `Sounds/Zombie_121..123.xnb` assets are a dedicated case (independent
    // of the critter slots 118-120 above).
    ("Zombie_121", 66),
    ("Zombie_122", 66),
    ("Zombie_123", 66),
    ("Zombie_126", 68),
    ("Zombie_127", 68),
    ("Zombie_128", 68),
    ("Zombie_129", 69),
    ("Zombie_130", 69),
    // S1-E-21e — the fighter-moan slots (`AI_003_Fighters`,
    // `NPC.cs:57340-57367`): case 14's default `Next(3)` (`:817`), the
    // style-542 slot 7 (`:796`) and the 489/586 `Next(21, 24)` (`:808`);
    // case 26's `Next(3, 5)` (`:971`); case 29's Style-is-the-slot rows
    // 6/7/8 (`:1045`) and the full per-style switch's named slots (the
    // later waves' callers); case 45's pinned slot 109 (the duck quack,
    // `NPC.cs:23678-23681`, `:1060`). Cases 14/26/29 are NOT on the
    // ambient-scaling list (`LegacySoundPlayer.cs:1451-1473`) — they ride
    // `Main.soundVolume`; case 45 does scale.
    ("Zombie_0", 14),
    ("Zombie_1", 14),
    ("Zombie_2", 14),
    ("Zombie_3", 26),
    ("Zombie_4", 26),
    ("Zombie_5", 29),
    ("Zombie_6", 29),
    ("Zombie_7", 29),
    ("Zombie_8", 29),
    // S1-E-21h d75 part 3 — the Phantasmal Deathray's first-tick cue
    // (`Projectile.cs:31504`, `PlaySound(29, x, y, 104)`): case 29's
    // Style-is-the-slot row 104 (the ×0.55 volume arm,
    // `LegacySoundPlayer.cs:1029-1032`), the `Sounds/Zombie_104.xnb` asset
    // verified on disk.
    ("Zombie_104", 29),
    ("Zombie_21", 14),
    ("Zombie_22", 14),
    ("Zombie_23", 14),
    // W4-f2 - the IdleSounds case-29 slots (NPC.cs:91339, the
    // Style-is-the-slot rows 24-87, LegacySoundPlayer.cs:1009-1011's
    // x0.5 band): the full switch S1-E-21e ported 'for the later waves'
    // callers' - this wave wires them. Case 29 is NOT ambient-scaling.
    ("Zombie_24", 29),
    ("Zombie_25", 29),
    ("Zombie_26", 29),
    ("Zombie_27", 29),
    ("Zombie_28", 29),
    ("Zombie_29", 29),
    ("Zombie_30", 29),
    ("Zombie_31", 29),
    ("Zombie_32", 29),
    ("Zombie_33", 29),
    ("Zombie_34", 29),
    ("Zombie_35", 29),
    ("Zombie_36", 29),
    ("Zombie_37", 29),
    ("Zombie_38", 29),
    ("Zombie_39", 29),
    ("Zombie_40", 29),
    ("Zombie_41", 29),
    ("Zombie_42", 29),
    ("Zombie_43", 29),
    ("Zombie_44", 29),
    ("Zombie_45", 29),
    ("Zombie_46", 29),
    ("Zombie_47", 29),
    ("Zombie_48", 29),
    ("Zombie_49", 29),
    ("Zombie_50", 29),
    ("Zombie_51", 29),
    ("Zombie_52", 29),
    ("Zombie_53", 29),
    ("Zombie_54", 29),
    ("Zombie_55", 29),
    ("Zombie_56", 29),
    ("Zombie_57", 29),
    ("Zombie_58", 29),
    ("Zombie_59", 29),
    ("Zombie_60", 29),
    ("Zombie_61", 29),
    ("Zombie_62", 29),
    ("Zombie_63", 29),
    ("Zombie_64", 29),
    ("Zombie_65", 29),
    ("Zombie_66", 29),
    ("Zombie_67", 29),
    ("Zombie_68", 29),
    ("Zombie_69", 29),
    ("Zombie_70", 29),
    ("Zombie_71", 29),
    ("Zombie_72", 29),
    ("Zombie_73", 29),
    ("Zombie_74", 29),
    ("Zombie_75", 29),
    ("Zombie_76", 29),
    ("Zombie_77", 29),
    ("Zombie_78", 29),
    ("Zombie_79", 29),
    ("Zombie_80", 29),
    ("Zombie_81", 29),
    ("Zombie_82", 29),
    ("Zombie_83", 29),
    ("Zombie_84", 29),
    ("Zombie_85", 29),
    ("Zombie_86", 29),
    ("Zombie_87", 29),
    // AUDIT-19 `a19-xref-cues-2`: case 29's Style-is-the-slot rows 88..102
    // carry their own volume arms (`LegacySoundPlayer.cs:1009-1040`: 88-91
    // ×0.7, 92 ×0.5, 93-99 ×0.4, 100/101 ×0.25, 102 ×0.4), so the bank must
    // own them — `ambient_sound::zombie_asset` already resolves those slot
    // names and the play was silently `None` without a row.
    ("Zombie_88", 29),
    ("Zombie_89", 29),
    ("Zombie_90", 29),
    ("Zombie_91", 29),
    ("Zombie_92", 29),
    ("Zombie_93", 29),
    ("Zombie_94", 29),
    ("Zombie_95", 29),
    ("Zombie_96", 29),
    ("Zombie_97", 29),
    ("Zombie_98", 29),
    ("Zombie_99", 29),
    ("Zombie_100", 29),
    ("Zombie_101", 29),
    ("Zombie_102", 29),
    // W4-f2 closeout (e9b tail union, research/94 §10) — the Queen Slime's
    // idle moan bank (case 65, `LegacySoundPlayer.cs:1393-1413`:
    // `Next(115, 118)` behind the 115/116/117 playing guards, ×0.5, NO
    // pitch draw — the `NPC.cs:45759` site).
    ("Zombie_115", 65),
    ("Zombie_116", 65),
    ("Zombie_117", 65),
    ("Zombie_109", 45),
    // S1-E-21h d77 deferred-arm wave — the Phantasmal Eye's death moan
    // (`Projectile.cs:72989`, `PlaySound(29, x, y, 103)`): case 29's
    // Style-is-the-slot row 103, the ×0.4 arm (`LegacySoundPlayer.cs:1025-
    // 1028`); the asset is on disk (`Sounds/Zombie_103.xnb`).
    ("Zombie_103", 29),
];

/// The `Sounds/Custom/` NPC cues — the DD2 families' hit/death sounds and
/// the Deerclops' (`SoundID.CreateTrackable`, `SoundID.cs:854-1022, :1030-1040`).
///
/// The list names each family by its pinned `_0` cue (the bank keys stay
/// stable, and `npc_sound_style` maps them back through the `trackable`
/// base); the play itself resolves the asset through `LegacySoundStyle.Style`
/// (`LegacySoundStyle.cs:20-30`), which draws
/// `Random.Next(_style, _style + Variations)` on the audio-only stream, so
/// every `base_<i>` variant must be loaded ([`all_trackable_cues`]). AUDIT-3
/// c0441.
pub(crate) const NPC_CUSTOM_CUES: &[&str] = &[
    "dd2_betsy_death_0",
    "dd2_betsy_hurt_0",
    // W4-c3 (the style-10 family): the Water Bolt Mimic's HitSound —
    // `SoundID.DD2_BookStaffCast = CreateTrackable("dd2_book_staff_cast",
    // 3)` (`SoundID.cs:1000`, `NPC.cs:17745`); the `_0` pin, the DD2
    // families' convention.
    "dd2_book_staff_cast_0",
    "dd2_crystal_cart_impact_0",
    "dd2_dark_mage_death_0",
    "dd2_dark_mage_hurt_0",
    "dd2_drakin_death_0",
    "dd2_drakin_hurt_0",
    "dd2_goblin_bomber_death_0",
    "dd2_goblin_bomber_hurt_0",
    "dd2_goblin_death_0",
    "dd2_goblin_hurt_0",
    "dd2_javelin_throwers_death_0",
    "dd2_javelin_throwers_hurt_0",
    "dd2_kobold_death_0",
    "dd2_kobold_flyer_death_0",
    "dd2_kobold_flyer_hurt_0",
    "dd2_kobold_hurt_0",
    // W4-d42 - the lightning bug's trackables (`SoundID.cs:942-946`).
    "dd2_lightning_bug_hurt_0",
    // W4-d42 - the lightning bug's trackables (`SoundID.cs:942-946`).
    "dd2_lightning_bug_death_0",
    "dd2_ogre_death_0",
    "dd2_ogre_hurt_0",
    "dd2_skeleton_death_0",
    "dd2_skeleton_hurt_0",
    "dd2_wither_beast_crystal_impact_0",
    "dd2_wither_beast_death_0",
    "dd2_wither_beast_hurt_0",
    "dd2_wyvern_death_0",
    "dd2_wyvern_hurt_0",
    "deerclops_death",
    "deerclops_hit_0",
    // S1-E-21g — the EoW head's dig rumble (`SoundID.EOWDiggin`,
    // `SoundID.cs:1176`'s `CreateTrackable("eow_dig")`, one variation).
    "eow_dig",
    "pal_cattiva_pain",
    "pal_foxparks_pain",
    // W4-f2 closeout (e9b tail union, research/94 §10) — the Pals'
    // pain/joy cries (`AI_127_Pal`, `NPC.cs:42983`/`:42987`/`:42997`/
    // `:43001`; `SoundID.cs:1072-1096`'s `CreateTrackable(...)
    // .WithVolume(0.35f)`, one variation each) and the Statue Mimic's
    // scare/jump/laugh (`AI_126_StatueMimic`, `NPC.cs:43562`/`:43569`/
    // `:43580`/`:43608`; `SoundID.cs:1130-1134`, the laugh three
    // variations — the `_0` pin like wave A).
    "pal_cattiva_joy",
    "pal_foxparks_joy",
    "statuemimic_scare",
    "statuemimic_jump",
    "statuemimic_laugh_0",
    // S1-E-21h f1 final phase — the 1047 RainbowBoulder's Kill cue
    // (`Projectile.cs:71194`, `SoundID.RainbowBoulder =
    // CreateTrackable("rainbow_boulder")`, `SoundID.cs:1066`, one
    // variation; the row rides d3's pushed tip `2d01693c`, the cue is
    // inert until the merge; `Sounds/Custom/rainbow_boulder.xnb`
    // verified on disk).
    "rainbow_boulder",
    // W4-c13 — the type-1 slime voice-override hit cues
    // (`NPC.StrikeNPC`'s switch, `NPC.cs:81490-81549`): the
    // `SoundID.*Hurt` trackables (`SoundID.cs:1142-1172`, one variation
    // each, variance 0.4). The Bell arm is NOT here — `BellHurt` is the
    // legacy id-2 style 35 (`SoundID.cs:1140`), `Item_35` in SFX_CUES.
    // Commit 1 landed the first five switch arms; commit 2 the next five;
    // commit 3 completes the switch (the 5-sites-per-commit cadence).
    "player_hit_balloon",
    "player_hit_cat",
    "player_hit_chicken",
    "player_hit_chicken_rare",
    "player_hit_crow",
    "player_hit_dog",
    "player_hit_fairy",
    "player_hit_frog",
    "player_hit_goat",
    "player_hit_goblin",
    "player_hit_retro",
    "player_hit_turkey",
    "player_hit_undead",
    "player_hit_vampire",
];

/// The `Sounds/Custom/` trackable cues the liquid-merge events play
/// (`SoundID.cs:848-852`'s `CreateTrackable(name, 3, SoundType.Ambient)` —
/// three variations each, S1-E-25's `WorldGen.PlayLiquidChangeSound`).
const LIQUID_CHANGE_CUES: &[&str] = &[
    "liquids_water_lava_0",
    "liquids_water_lava_1",
    "liquids_water_lava_2",
    "liquids_honey_water_0",
    "liquids_honey_water_1",
    "liquids_honey_water_2",
    "liquids_honey_lava_0",
    "liquids_honey_lava_1",
    "liquids_honey_lava_2",
];

/// The trackable cues the tracked-sound layer plays by name
/// (`Sounds/Custom/<cue>.xnb`, `LegacySoundPlayer.cs:257`; S1-E-23): the
/// SceneState blizzard loops (`SoundID.cs:844-846`) — the styles carry
/// their own volume (`ambient_sound::blizzard_strong_loop_style`).
const TRACKED_CUES: &[&str] = &[
    "blizzard_strong_loop",
    "blizzard_inside_building_loop",
    // `SoundID.AchievementComplete` (`SoundID.cs:842`) — the unlock toast's
    // cue (`AchievementInitializer.cs:731-734`, S1-E-26 wave A).
    "achievement_complete",
    // `SoundID.MenuAccept` (`SoundID.cs:1068`, `CreateTrackable("menu_accept")`)
    // — the secret-seed unlock cue (`WorldGen.SecretSeed.Enable`,
    // `WorldGen.cs:539`, W4-g24).
    "menu_accept",
    // W4-d80 — the DD2 tracked-sound entity loops (research/64): Betsy's
    // wind attack (`SoundID.cs:880`, 3 variations) + flame breath
    // (`:870`), the lane portal's open/idle (`:984-986`), the kobold's
    // explode (`:926`, 3) / ignite / ignite-loop / scream-charge-loop
    // (`:930-934`) and the wither beast's aura pulse (`:966`, 2). The
    // variation assets ride the tracked plays' `random_sound` pick.
    "dd2_betsy_wind_attack_0",
    "dd2_betsy_wind_attack_1",
    "dd2_betsy_wind_attack_2",
    "dd2_betsy_flame_breath",
    "dd2_etherian_portal_open",
    "dd2_etherian_portal_idle_loop",
    "dd2_kobold_explosion_0",
    "dd2_kobold_explosion_1",
    "dd2_kobold_explosion_2",
    "dd2_kobold_ignite",
    "dd2_kobold_ignite_loop",
    "dd2_kobold_scream_charge_loop",
    "dd2_wither_beast_aura_pulse_0",
    "dd2_wither_beast_aura_pulse_1",
    // W4-d80 — the bomb fuse (`SoundID.cs:1178`, vol 0.2; the aiStyle-16
    // loop, `Projectile.cs:46917-46921`).
    "fuse",
    // W4-d80 — the vampire sun-scorch sizzle (`SoundID.cs:1064`, vol 1;
    // `Player.cs:28590-28603`).
    "sizzle",
    // W4-d80 — the RC-car / Jim's-drone engine loops (`SoundID.cs` style
    // 272 `RCCar` vol 0.015 / style 271 `JimsDrone` vol 0.1, one variation
    // each): the aiStyle-205 (`Projectile.cs:38253-38267`/`:38285-38299`)
    // and aiStyle-195 (`:40983-40997`) volume/pitch trackers.
    "rccar",
    "Drone",
    // W4-d80 — the DD2 projectile one-shots (research/64 deferred): the
    // tower shots (`SoundID.cs:854`/`:858`/`:860`), the trap explode
    // (`:856`), the summon marker (`:964`), the ghastly glaive ghost
    // (`:1004`), Betsy's fireball shot/impact (`:866`/`:868`), the
    // Phantom Phoenix shot (`:1014`), the Sky Dragon's Fury shot (`:1020`)
    // and the Dark Mage attack (`:882`). The variation assets ride the
    // tracked plays' `random_sound` pick.
    "dd2_flameburst_tower_shot_0",
    "dd2_flameburst_tower_shot_1",
    "dd2_flameburst_tower_shot_2",
    "dd2_ballista_tower_shot_0",
    "dd2_ballista_tower_shot_1",
    "dd2_ballista_tower_shot_2",
    "dd2_lightning_aura_zap_0",
    "dd2_lightning_aura_zap_1",
    "dd2_lightning_aura_zap_2",
    "dd2_lightning_aura_zap_3",
    "dd2_explosive_trap_explode_0",
    "dd2_explosive_trap_explode_1",
    "dd2_explosive_trap_explode_2",
    "dd2_skeleton_summoned",
    "dd2_ghastly_glaive_impact_ghost_0",
    "dd2_ghastly_glaive_impact_ghost_1",
    "dd2_ghastly_glaive_impact_ghost_2",
    "dd2_betsy_fireball_shot_1",
    "dd2_betsy_fireball_shot_2",
    "dd2_betsy_fireball_impact_0",
    "dd2_betsy_fireball_impact_1",
    "dd2_betsy_fireball_impact_2",
    "dd2_phantom_phoenix_shot_0",
    "dd2_phantom_phoenix_shot_1",
    "dd2_phantom_phoenix_shot_2",
    "dd2_sky_dragons_fury_shot_0",
    "dd2_sky_dragons_fury_shot_1",
    "dd2_sky_dragons_fury_shot_2",
    "dd2_dark_mage_attack_0",
    "dd2_dark_mage_attack_1",
    "dd2_dark_mage_attack_2",
    // W4-d80 final — the DD2 riders census round (research/64 final):
    // Betsy's circle-attack / dash-scream one-shots (`NPC.cs:62109`/
    // `:62136`), the ogre's attack/pound/spit (`:63082`/`:63100`/`:63114`),
    // the drakin's shot/breath-in (`:63183`/`:63187`), the javelin
    // thrower's attack (`:63441`), the goblin bomber's throw (`:63535`),
    // the portal materialize cue (`:63765` and the `AI_108`/`AI_109`
    // peers), the wyvern's dive-down + the 1-in-5 scream
    // (`:65610`/`:65613`), the kobold glider's charge scream
    // (`:65618`), the Dark Mage's summon/heal-cast windows
    // (`:65842`/`:65860`) and the crystal's win scene (`:40764`).
    "dd2_betsy_flying_circle_attack",
    "dd2_betsy_scream",
    "dd2_ogre_attack_0",
    "dd2_ogre_attack_1",
    "dd2_ogre_attack_2",
    "dd2_ogre_ground_pound",
    "dd2_ogre_spit",
    "dd2_drakin_shot_0",
    "dd2_drakin_shot_1",
    "dd2_drakin_shot_2",
    "dd2_drakin_breath_in_0",
    "dd2_drakin_breath_in_1",
    "dd2_drakin_breath_in_2",
    "dd2_javelin_throwers_attack_0",
    "dd2_javelin_throwers_attack_1",
    "dd2_javelin_throwers_attack_2",
    "dd2_goblin_bomber_throw_0",
    "dd2_goblin_bomber_throw_1",
    "dd2_goblin_bomber_throw_2",
    "dd2_etherian_portal_spawn_enemy_0",
    "dd2_etherian_portal_spawn_enemy_1",
    "dd2_etherian_portal_spawn_enemy_2",
    "dd2_wyvern_dive_down_0",
    "dd2_wyvern_dive_down_1",
    "dd2_wyvern_dive_down_2",
    "dd2_wyvern_scream_0",
    "dd2_wyvern_scream_1",
    "dd2_wyvern_scream_2",
    "dd2_kobold_flyer_charge_scream_0",
    "dd2_kobold_flyer_charge_scream_1",
    "dd2_kobold_flyer_charge_scream_2",
    "dd2_dark_mage_summon_skeleton_0",
    "dd2_dark_mage_summon_skeleton_1",
    "dd2_dark_mage_summon_skeleton_2",
    "dd2_dark_mage_cast_heal_0",
    "dd2_dark_mage_cast_heal_1",
    "dd2_dark_mage_cast_heal_2",
    "dd2_win_scene",
    // W4-d80 final — the 711 Betsy's Wrath impact (`Projectile.cs:71641`,
    // `SoundID.DD2_BetsysWrathImpact = DD2_BetsyFireballImpact.WithVolume
    // (0.4f)`, `SoundID.cs:998`): the SAME three assets as the 686 impact,
    // already banked above — only the style row differs (vol 0.4).
    // W4-d80 final — the ParticleOrchestrator tracked plays
    // (`ParticleOrchestrator.cs:1888`/`:2123`/`:2427`, research/64 final):
    // the Monk Staff ground impact (3 variations) rides BOTH the flint
    // spike burst and the down-dash explosion; the mushroom-boi explosion
    // is a one-variation 0.15-volume cue behind the `Next(2)` coin gate.
    "dd2_monk_staff_ground_impact_0",
    "dd2_monk_staff_ground_impact_1",
    "dd2_monk_staff_ground_impact_2",
    "deadcells_mushroom_explode",
    // W4-f12 — `SoundID.Hungry` (`SoundID.cs:1070`,
    // `CreateTrackable("hungry")`): the 333-expiry cue the `UpdateBuffs`
    // frame's hunger ladder plays (`Player.cs:12138`).
    "hungry",
];

/// The `Sounds/Custom/` trackables the item-use wave names
/// (`Item.UseSound` → `SoundID.CreateTrackable`, `SoundID.cs:842-1178`;
/// S1-E-21 wave A). Like [`NPC_CUSTOM_CUES`] the curated `_0` names are the
/// family keys; the play resolves the variant through `LegacySoundStyle.Style`
/// (`LegacySoundStyle.cs:20-30` — `Random.Next(_style, _style + Variations)`
/// on the audio-only stream) and the full `base_<i>` bank. AUDIT-3 c0441.
pub(crate) const ITEM_CUSTOM_CUES: &[&str] = &[
    // W4-d79 — the trash cue (`SoundID.TrashItem`, `SoundID.cs:1124`'s
    // `CreateTrackable("trash_item", 2)`): the family's `_0` bank key; the
    // play picks `trash_item_<Random.Next(306, 308) - 306>` (`ItemSlot.cs:764`/
    // `:1008`, research/32 D7 closure; AUDIT-3 c0441).
    "trash_item_0",
    // S1-P-i45: the reforge's top-tier cue (`SoundID.BestReforge`,
    // `Main.cs:43007`; `Sounds/Custom/best_reforge.xnb`, one variation).
    "best_reforge",
    "dd2_defense_tower_spawn",
    "dd2_betsy_fireball_shot_0",
    "dd2_book_staff_cast_0",
    "dd2_ghastly_glaive_pierce_0",
    "dd2_monk_staff_swing_0",
    "dd2_sonic_boom_blade_slash_0",
    "dd2_sky_dragons_fury_swing_0",
    "abigail_summon",
    "pal_summon",
    "deadcells_barrel_launcher_fire",
    "deadcells_mushroom_summon",
    // S1-E-21h d75 part 2 — the bobber's sonar bite cue
    // (`SoundID.SonarPotion = CreateTrackable("sonar_potion")
    // .WithVolume(0.65f).WithPitchVariance(0.03f)`, `SoundID.cs:1128`;
    // `Projectile.cs:20751`/:20765 — `Sounds/Custom/sonar_potion.xnb`,
    // one variation).
    "sonar_potion",
    // S1-E-21h d75 part 4 — the 1047 RainbowBoulder's hard-bounce cue
    // (`SoundID.RainbowBoulder = CreateTrackable("rainbow_boulder")`,
    // `SoundID.cs:1066`; `Projectile.cs:20124` —
    // `Sounds/Custom/rainbow_boulder.xnb`, one variation). The bounce
    // arm rides d3's `rainbow_check_bounce` (`wants_sound` (42, 274));
    // this bank row makes the intent audible after the merge.
    // W4-g15 lane 5 — `SoundID.RainbowBoulder = CreateTrackable("rainbow_boulder")`
    // (`SoundID.cs:1066`, one variation): the Heroicis-set spawn cue
    // (`ParticleOrchestrator.Spawn_HeroicisSetSpawnSound`,
    // `ParticleOrchestrator.cs:897-900`, the `TryGrantingMakeAWishSet` grant).
    "rainbow_boulder",
];

/// `SoundID.MenuAccept` (`SoundID.cs:1068`,
/// `CreateTrackable("menu_accept")` — one variation, volume 1, no pitch
/// variance, `SoundType.Sound`, uncapped): the tracked style
/// `WorldGen.SecretSeed.Enable` plays (`WorldGen.cs:537-540`, W4-g24) when
/// a secret seed unlocks with `playSound: true`.
pub fn menu_accept_style() -> crate::tracked_sound::TrackedStyle {
    crate::tracked_sound::TrackedStyle {
        cue: "menu_accept",
        variations: 1,
        volume: 1.0,
        pitch_variance: 0.0,
        sound_type: crate::tracked_sound::SoundType::Sound,
        max_tracked_instances: 0,
    }
}

/// S1-P-i41 — the `Sounds/Custom/` trackables the mount system plays:
/// `SoundID.PalChillet = CreateTrackable("pal_chillet").WithVolume(0.35f)`
/// (`SoundID.cs:1080`), the Chillemt mounts' equip cue (`Mount.cs:6285`).
/// One variation, pinned like the item-use trackables. W4-g10 FINAL adds
/// `PalChilletJoy` (`SoundID.cs:1082`, the petting joy cue
/// `Player.cs:33354`) — same 0.35 volume, one variation.
pub(crate) const MOUNT_CUSTOM_CUES: &[&str] = &["pal_chillet", "pal_chillet_joy"];

/// W4-d21 fold 2 — the `Sounds/Custom/` trackables the projectile AI arms
/// play: `SoundID.PalDigtoiseJoy = CreateTrackable("pal_digtoise_joy")
/// .WithVolume(0.35f)` (`SoundID.cs:1096`), the digtoise's state-5 petted
/// joy (`Projectile.cs:38517`). One variation, pinned. The other Pal cues
/// (`pal_digtoise` `:1094`, `pal_summon`, the foxsparks/cattiva joys) ride
/// their machines' follow-ups — the 204's idle cues are the documented
/// sound-body skip, the 1093/1094/1112/1113/1118 AI machines are unported.
pub(crate) const PROJ_CUSTOM_CUES: &[&str] =
    &["pal_digtoise_joy", "glommer_bounce_0", "dd2_explosive_trap_explode_0"];

/// W4-d85 FINAL — the `Sounds/Custom/` trackables the UI layer plays:
/// `SoundID.DD2_ExplosiveTrapExplode` (`SoundID.cs:856`'s
/// `CreateTrackable("dd2_explosive_trap_explode", 3)`), the issue-report
/// indicator's notify cue (`IssueReportsIndicator.AttemptLettingPlayerKnow`,
/// `IssueReportsIndicator.cs:24`). The legacy id-42 play picks a variation
/// (`LegacySoundStyle.Style`, `LegacySoundStyle.cs:24-27` — the audio-only
/// `Random` stream), so all three assets register (the liquid-change
/// precedent, not the item-use first-variation pin).
pub(crate) const UI_CUSTOM_CUES: &[&str] = &[
    "dd2_explosive_trap_explode_0",
    "dd2_explosive_trap_explode_1",
    "dd2_explosive_trap_explode_2",
];

/// W4-e10 — the `Sounds/Custom/` trackables the player-voice system plays
/// (`Player.PlayHurtSound` `Player.cs:38569-38712` / `PlayDeathSound`
/// `:38715-38746`): the DST hurt pair, the default hurt, the animal/retro
/// hurt family and the retro/balloon death cues (`SoundID.cs`'s
/// `CreateTrackable` rows, the generated `soundid.rs` `trackable` field).
/// Like [`NPC_CUSTOM_CUES`] the `_0` entries are the multi-variation family
/// keys; the play draws the variant through `LegacySoundStyle.Style`
/// (`LegacySoundStyle.cs:20-30`), and the single-variation cues play bare.
pub(crate) const PLAYER_VOICE_CUES: &[&str] = &[
    "dst_male_hit_0",
    "dst_female_hit_0",
    "player_hit_default",
    "player_hit_chicken",
    "player_hit_chicken_rare",
    "player_hit_frog",
    "player_hit_goat",
    "player_hit_retro",
    "player_hit_cat",
    "player_hit_dog",
    "player_hit_turkey",
    "player_hit_goblin",
    "player_hit_crow",
    "player_hit_balloon",
    "player_hit_undead",
    "player_hit_vampire",
    "player_hit_fairy",
    "player_death_retro",
    // W4-e10 — the hunger transition's cue (`SoundID.Hungry`,
    // `SoundID.cs`'s `CreateTrackable("hungry")`, one variation):
    // `UpdateHungerBuffs`' 333-expiry arm (`Player.cs:12138`).
    "hungry",
];

/// Whether the cue name is in the SFX bank (the item-use coverage test's
/// seam, S1-E-21 wave A).
pub(crate) fn sfx_cue_registered(cue: &str) -> bool {
    SFX_CUES.iter().any(|(n, _)| *n == cue)
}

/// `SoundID.SoundByIndex` (`SoundID.cs:1232-1252`): the `LegacySoundStyle`
/// fields sorted by **field name** (`list.Sort(string.Compare(a.Name,
/// b.Name))`, `:1241`) and indexed 0..N-1 — the key space the `132
/// PlayLegacySound` body carries (`MessageBuffer.cs:4240-4247`). Built once from
/// the generated [`crate::soundid::SOUND_STYLES`] (the ctor-order table). The
/// C# compare is culture-aware, not ordinal, so the sort uses
/// [`net_name_cmp`]'s char-folded primary order — an order-equivalent
/// approximation to the reference's `string.Compare` for this 506-name table
/// (`'_'` is NOT ignorable to .NET; see the comparison's own doc).
/// R-L7-4.
pub fn sound_by_index(index: u16) -> Option<&'static crate::soundid::SoundStyleDef> {
    use std::sync::OnceLock;
    static BY_INDEX: OnceLock<Vec<&'static crate::soundid::SoundStyleDef>> = OnceLock::new();
    let table = BY_INDEX.get_or_init(|| {
        let mut v: Vec<&'static crate::soundid::SoundStyleDef> =
            crate::soundid::SOUND_STYLES.iter().collect();
        v.sort_by(|a, b| net_name_cmp(a.name, b.name));
        v
    });
    table.get(index as usize).copied()
}

/// The order `SoundID.FillAccessMap`'s `list.Sort((a, b) =>
/// string.Compare(a.Name, b.Name))` (`SoundID.cs:1241`) applies. The fold
/// below is a fast approximation: it case-folds and drops `'_'`, which is
/// NOT an ignorable character to .NET `string.Compare` (`Item_1` vs `Item1`
/// compares -1, not 0); the empirical check is that this char-fold yields
/// the same order as .NET `string.Compare` for the 506 unique `soundid.rs`
/// names (506/506 positions equal, no compare-equal pairs). The remaining
/// ties break on the ordinal byte compare. Compared as char streams, so no
/// allocation is needed per comparison.
fn net_name_cmp(a: &str, b: &str) -> Ordering {
    fn primary(s: &str) -> impl Iterator<Item = char> + '_ {
        s.chars()
            .filter(|c| *c != '_')
            .map(|c| c.to_ascii_lowercase())
    }
    primary(a).cmp(primary(b)).then_with(|| a.cmp(b))
}

/// Every `SoundID.CreateTrackable` asset name (`SoundID.cs:1210-1230`):
/// single-variation rows keep the bare base, multi-variation rows expand to
/// `base_0 .. base_{variations-1}` (the C#
/// `_trackableLegacySoundPathList`). Built once from the generated
/// [`crate::soundid::SOUND_STYLES`]; every variant ships under
/// `Sounds/Custom/` and `LoadAll` loads them all
/// (`LegacySoundPlayer.cs:253-258`). AUDIT-3 c0442.
fn all_trackable_cues() -> &'static [String] {
    use std::sync::OnceLock;
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut names = Vec::new();
        for def in crate::soundid::SOUND_STYLES.iter() {
            if def.sound_id != 42 {
                continue;
            }
            let Some(base) = def.trackable else { continue };
            if def.variations <= 1 {
                names.push(base.to_string());
            } else {
                for i in 0..def.variations {
                    names.push(format!("{base}_{i}"));
                }
            }
        }
        names
    })
}

/// The `'static` asset name of a `CreateTrackable` row when `name` is one
/// of its loaded variants (`<base>` for one variation, `<base>_<i>`
/// otherwise).
fn all_trackable_cue(name: &str) -> Option<&'static str> {
    all_trackable_cues()
        .iter()
        .find(|n| n.as_str() == name)
        .map(|n| n.as_str())
}

/// `LegacySoundStyle.Style`'s variation pick (`LegacySoundStyle.cs:20-30`):
/// a multi-variation row draws `Random.Next(_style, _style + Variations)`
/// from the audio-only `LegacySoundStyle.Random` stream (`Audio::style_random`
/// here); a single-variation row keeps `_style` and draws nothing. Returns
/// the variation index `num - _style`. AUDIT-3 c0441.
fn draw_style_variation(
    style: &crate::soundid::SoundStyleDef,
    rng: &mut tr_core::unified_random::UnifiedRandom,
) -> i32 {
    if style.variations == 1 {
        0
    } else {
        rng.next_range(style.style, style.style + i32::from(style.variations)) - style.style
    }
}

/// The loaded `'static` asset name of a `CreateTrackable` row for `variation`
/// (`SoundID.cs:1210-1230`'s `_trackableLegacySoundPathList` / `LoadAll`,
/// `LegacySoundPlayer.cs:253-258`): the bare base for a one-variation row,
/// `{base}_{variation}` otherwise. `None` = a bank gap. AUDIT-3 c0441.
fn trackable_asset(base: &str, variations: u8, variation: i32) -> Option<&'static str> {
    if variations <= 1 {
        all_trackable_cue(base)
    } else {
        all_trackable_cue(&format!("{base}_{variation}"))
    }
}

/// Resolve a `LegacySoundStyle` to a loaded SFX bank asset name (R-L7-4's
/// `132` play path). `Style` is the effective style after an override; the
/// `sound_id` switch maps the four families the bank names structurally
/// (`Item_<n>`, `NPC_Hit_<n>`, `NPC_Killed_<n>`, the `42` trackable) and
/// otherwise picks the first cue registered under that legacy id. `None` is a
/// bank gap (the sound simply does not play, as in C#).
fn net_sound_cue(
    def: &crate::soundid::SoundStyleDef,
    style: i32,
) -> Option<&'static str> {
    let named = |s: String| SFX_CUES.iter().map(|(n, _)| *n).find(|n| *n == s.as_str());
    match def.sound_id {
        2 => named(format!("Item_{style}")),
        3 => named(format!("NPC_Hit_{style}")),
        4 => named(format!("NPC_Killed_{style}")),
        42 => {
            // `LegacySoundPlayer.cs:1387-1392` — `TrackableSounds[num]`,
            // where `num` is the effective `Style`: an ABSOLUTE index into
            // the flat `_trackableLegacySoundPathList` (`SoundID.cs:1210-
            // 1230`, every `CreateTrackable` row's `style .. style +
            // variations`). Both a wire override and the getter's own roll
            // (`LegacySoundStyle.cs:20-30`) land in that index space.
            // AUDIT-4 c3881.
            let row = crate::soundid::SOUND_STYLES.iter().find(|d| {
                d.sound_id == 42
                    && d.trackable.is_some()
                    && style >= d.style
                    && style < d.style + i32::from(d.variations)
            })?;
            let base = row.trackable?;
            let name = if row.variations <= 1 {
                base.to_string()
            } else {
                format!("{base}_{}", style - row.style)
            };
            // The trackable assets load from `Sounds/Custom/` (the `LoadAll`
            // union `TRACKED_CUES`/`LIQUID_CHANGE_CUES`/`NPC_CUSTOM_CUES`/…),
            // never from `SFX_CUES`; resolve against every loaded custom list
            // so a peer's net trackable is not silently dropped.
            let trackable = |name: &str| {
                SFX_CUES
                    .iter()
                    .map(|(n, _)| *n)
                    .chain(TRACKED_CUES.iter().copied())
                    .chain(LIQUID_CHANGE_CUES.iter().copied())
                    .chain(NPC_CUSTOM_CUES.iter().copied())
                    .chain(ITEM_CUSTOM_CUES.iter().copied())
                    .chain(MOUNT_CUSTOM_CUES.iter().copied())
                    .chain(PROJ_CUSTOM_CUES.iter().copied())
                    .chain(UI_CUSTOM_CUES.iter().copied())
                    .chain(PLAYER_VOICE_CUES.iter().copied())
                    .find(|n| *n == name)
                    // AUDIT-3 c0442 — the full `CreateTrackable` variant
                    // table (`SoundID.cs:1218-1228`): every `base_<i>` is
                    // loaded from `Sounds/Custom/` (`LoadAll`,
                    // `LegacySoundPlayer.cs:253-258`), not only the `_0`
                    // rows the curated lists pin.
                    .or_else(|| all_trackable_cue(name))
            };
            // `LegacySoundStyle.cs:20-30` — a single-variation row keeps the
            // bare asset; a multi-variation row names `{base}_{variation}`
            // (`_trackableLegacySoundPathList`: `base_0 .. base_{n-1}`; no
            // bare base exists for a multi-variation row).
            trackable(&name)
        }
        id => {
            // `LegacySoundPlayer` cases that index their bank by
            // `num = Style` (`LegacySoundPlayer.cs:826-842` case 15,
            // `:871-876` case 19, `:1320-1336` case 36, `:1362-1369` case
            // 39, `:1008-1050` case 29) resolve the style's own slot
            // instead of the first row of the family. AUDIT-4 c3885.
            let bank = match id {
                15 => {
                    let s = if style == 4 { 1 } else { style };
                    (0..3).contains(&s).then(|| format!("Roar_{s}"))
                }
                36 => {
                    let s = if style == -1 { 0 } else { style };
                    (0..3).contains(&s).then(|| format!("Roar_{s}"))
                }
                19 => (0..6).contains(&style).then(|| format!("Splash_{style}")),
                39 => (0..3).contains(&style).then(|| format!("Drip_{style}")),
                29 => (0..131).contains(&style).then(|| format!("Zombie_{style}")),
                _ => {
                    return SFX_CUES
                        .iter()
                        .find(|(_, t)| *t == u32::from(id))
                        .map(|(n, _)| *n)
                }
            };
            bank.and_then(named)
        }
    }
}


/// S1-E-21 wave C — resolve an NPC hit/death cue name to its
/// `LegacySoundStyle` row (`crate::soundid::SOUND_STYLES`): the legacy
/// `NPC_Hit_N`/`NPC_Killed_N` asset maps to `NPCHitN`/`NPCDeathN`
/// (`SoundID.cs`), the `Sounds/Custom/` trackable pins (`dd2_*_0`,
/// `deerclops_hit_0`) map back to their style through the `trackable`
/// field. `None` = an unregistered name (a bank gap).
pub(crate) fn npc_sound_style(
    cue: &str,
    prefix: &str,
    sound_id: u8,
) -> Option<&'static crate::soundid::SoundStyleDef> {
    if let Some(n) = cue.strip_prefix(prefix) {
        let style: i32 = n.parse().ok()?;
        return crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.sound_id == sound_id && s.style == style);
    }
    let base = cue.strip_suffix("_0").unwrap_or(cue);
    crate::soundid::SOUND_STYLES
        .iter()
        .find(|s| s.sound_id == 42 && s.trackable == Some(base))
}

/// research/32 — resolve a kill-table NPC style to its bank asset name
/// (`NPC_Hit_<n>`/`NPC_Killed_<n>`): only the styles the break table names
/// resolve; anything else is a bank gap (`None`).
fn kill_npc_cue(prefix: &str, style: u16) -> Option<&'static str> {
    let wanted = format!("{prefix}{style}");
    SFX_CUES.iter().map(|(n, _)| *n).find(|n| *n == wanted)
}

/// The `PlaySound(4, x, y, Style)` int-overload style -> cue table
/// (`LegacySoundPlayer.cs:360`, case 4 `:673-695`): any `Style` in
/// `1..SoundID.NPCDeathCount-1` resolves its `NPC_Killed_<Style>` bank row
/// (`LoadAll` `:245-252`); a missing row stays a bank gap. AUDIT-4 c3888.
fn npc_death_int_cue(style_num: i32) -> Option<&'static str> {
    let style = u16::try_from(style_num).ok()?;
    if style == 0 {
        return None;
    }
    kill_npc_cue("NPC_Killed_", style)
}

/// The `PlaySound(3, x, y, Style)` int-overload style -> cue table
/// (`LegacySoundPlayer.cs:360`, case 3 `:646-672`): any `Style` in
/// `1..SoundID.NPCHitCount-1` resolves its `NPC_Hit_<Style>` bank row
/// (`LoadAll` `:242-246`); a missing row stays a bank gap. A5 C0717.
fn npc_hit_int_cue(style_num: i32) -> Option<&'static str> {
    let style = u16::try_from(style_num).ok()?;
    if style == 0 {
        return None;
    }
    kill_npc_cue("NPC_Hit_", style)
}

fn sound_type(cue: &str) -> u32 {
    SFX_CUES
        .iter()
        .find(|(n, _)| *n == cue)
        .map(|(_, t)| *t)
        // The liquid-change trackables ride the legacy path through the
        // trackable case (`SoundEngine.PlaySound(style)` →
        // `LegacySoundPlayer.PlaySound(style.SoundId = 42, …)`), whose
        // ambient-scaling switch treats 42 like any unlisted id.
        .or_else(|| {
        (LIQUID_CHANGE_CUES.contains(&cue) || NPC_CUSTOM_CUES.contains(&cue) || ITEM_CUSTOM_CUES.contains(&cue) || MOUNT_CUSTOM_CUES.contains(&cue) || PROJ_CUSTOM_CUES.contains(&cue) || PLAYER_VOICE_CUES.contains(&cue) || TRACKED_CUES.contains(&cue) || UI_CUSTOM_CUES.contains(&cue) || all_trackable_cue(cue).is_some()).then_some(42)
    })
        .unwrap_or(0)
}

/// One prepared cue play — the shared tail of the slot-tracked paths
/// ([`Audio::play_thunder`], [`Audio::play_critter`], the case-19 splash):
/// the attenuation's final volume/pan plus the shared decoded PCM and the
/// instance playback-speed factor.
struct Prepared {
    channels: u16,
    rate: u32,
    /// The cue's decoded PCM, shared with the cue bank (refcount clone only —
    /// A09-0334; the C# `SoundEffect` instances share one decoded buffer).
    samples: std::sync::Arc<[i16]>,
    /// `2^pitch`: the XNA `SoundEffectInstance.Pitch` (octaves) as a rodio
    /// source-level playback-rate factor, applied via [`rodio::Source::speed`]
    /// instead of a per-play resample.
    speed: f32,
    volume: f32,
    pan: f32,
}

/// Decoded PCM shared between plays — the port's stand-in for the XNA
/// `SoundEffect` buffer (`ActiveSound.cs:82`/`:93`,
/// `LegacySoundPlayer.cs:1423`): the cue bank holds one `Arc<[i16]>` and every
/// play clones the refcount. The pitch rides a source-level `speed` factor
/// (the output mixer resamples by the reported sample rate, like
/// `Sink::set_speed`), so a play neither copies nor re-steps the whole buffer
/// (A09-0334).
struct SharedPcm {
    data: std::sync::Arc<[i16]>,
    pos: usize,
    channels: u16,
    sample_rate: u32,
    duration: Duration,
}

impl SharedPcm {
    fn new(channels: u16, sample_rate: u32, data: std::sync::Arc<[i16]>) -> Self {
        assert!(channels != 0 && sample_rate != 0);
        let duration_ns = 1_000_000_000u64
            .saturating_mul(data.len() as u64)
            / sample_rate as u64
            / channels as u64;
        Self {
            data,
            pos: 0,
            channels,
            sample_rate,
            duration: Duration::new(
                duration_ns / 1_000_000_000,
                (duration_ns % 1_000_000_000) as u32,
            ),
        }
    }
}

impl Iterator for SharedPcm {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = *self.data.get(self.pos)?;
        self.pos += 1;
        // The same i16 → f32 scale `SamplesBuffer<i16>.convert_samples::<f32>()`
        // applied (`rodio::sample`: `self as f32 / 32768.0`).
        Some(sample as f32 / 32768.0)
    }
}

impl Source for SharedPcm {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.duration)
    }
}

impl Default for Audio {
    /// The cheap content-less pair used by `mem::take` on a world swap and by
    /// headless tests — no PCM decode, no output stream.
    fn default() -> Self {
        Self::new(None)
    }
}

pub struct Audio {
    _stream: Option<rodio::OutputStream>,
    handle: Option<rodio::OutputStreamHandle>,
    cues: HashMap<&'static str, (u16, u32, std::sync::Arc<[i16]>)>,
    /// The two `SoundInstanceLiquid[n]` stand-ins (`LegacySoundPlayer.cs:20`):
    /// 0 = the waterfall, 1 = the lavafall. `Some` while the loop plays.
    liquid_loops: [Option<rodio::Sink>; 2],
    /// The live pan gains the playing liquid-loop sources read (the XNA
    /// `Pan` write reaches the instance mid-play, `:1276`/`:1308`).
    liquid_pans: [Option<LiquidPanGains>; 2],
    /// The `StopWaterfallAmbienceAudio` call count (a test seam — the
    /// headless Apps have no liquid sink, so the quit flows assert the
    /// sentinel-stop pair through this; the W4-g24/g73 quit-stop keep-one).
    /// sentinel-stop pair through this, W4-g24 doc-sweep).
    liquid_ambience_stops: u64,
    /// The decoded SceneState ambient loops (`blizzard_strong_loop` /
    /// `blizzard_inside_building_loop`, from `Sounds/Custom/<name>.xnb` —
    /// the trackable path, `LegacySoundPlayer.cs:257`). The blizzard loops
    /// play through the tracked layer (S1-E-23) — the styles are
    /// `ambient_sound::blizzard_*_style` and the slots live on the port's
    /// `SceneState`.
    tracked: crate::tracked_sound::SoundPlayer,
    /// `SoundStyle._random` (`SoundStyle.cs:8-9`): the static stream
    /// `GetRandomPitch` draws from (`:40-43`) — distinct from
    /// [`Audio::style_random`] (`LegacySoundStyle.Random`). The C# seeds
    /// both with `Environment.TickCount` (unobservable); the port seeds a
    /// fixed 1 (ANALYSIS, S1-E-23).
    sound_style_random: tr_core::unified_random::UnifiedRandom,
    /// The decoded `Sounds/Liquid_{0,1}` loops (channels, rate, samples).
    liquid_cues: [Option<(u16, u32, Vec<i16>)>; 2],
    /// Per-frame `Main.Camera.Center` + the volume sliders (see [`crate::sound`]).
    listener: Listener,
    /// `Main.starGame` (`WorldGen.cs:11238-11241`): the Everything seed's
    /// `SeedFlags::ZENITH`, mirrored per frame from the loaded world
    /// ([`Audio::set_star_game`]). The case-37/38 volume arms read it
    /// (`LegacySoundPlayer.cs:1340`/`:1350-1353`). AUDIT-4 c3938-c3940.
    star_game: bool,
    /// The played-cue counter (a test seam — the headless Apps have no output
    /// device, so the bug/UI flows assert the click sounds through this
    /// instead of a real playback).
    played: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The played cue names (`played`'s companion test seam): the public play
    /// entries record the cue they played so tests can pin the exact
    /// `SoundEngine.PlaySound(id)` cue, not only a counter delta.
    played_cues: std::sync::Mutex<Vec<String>>,
    /// `Main.musicPitch` (`Main.cs:778`): the case-2 music styles' pitch
    /// (`LegacySoundPlayer.cs:638`). The App mirrors its own field here per
    /// frame (the `58` client store writes it); the default 0f is the
    /// pre-W4-g49 stand-in value.
    music_pitch: f32,
    /// `Main.musicVolume` (the live music slider): the tracked
    /// `SoundType.Music` arm of `ActiveSound.DetermineIntendedVolume`
    /// multiplies by it (`ActiveSound.cs:160-162`), and `Main.musicVolume ==
    /// 0` gates the music stream itself (`Main.cs:11330-11333`). The App
    /// mirrors its own setting here per frame ([`Audio::set_music_volume`]),
    /// the same way it mirrors `Main.musicPitch`.
    music_volume: f32,
    /// `LegacySoundStyle.Random` (`LegacySoundStyle.cs:10`): the static
    /// `UnifiedRandom` the trackable styles' `Style` getter draws its
    /// variation pick from (`:20-30`, `Next(_style, _style + Variations)`).
    /// The C# seeds it with `Environment.TickCount` (an unobservable stream);
    /// the port seeds a fixed 1 (ANALYSIS, S1-E-25).
    style_random: tr_core::unified_random::UnifiedRandom,
    /// The `SoundInstanceNpcHit[59]` slots (`LegacySoundPlayer.cs:76`): the
    /// live instance per family entry — case 3's playing guard reads 57
    /// (`:651`) and the play replaces the picked slot's instance (`:663-667`'s
    /// Stop + CreateInstance), S1-E-21 wave C.
    npc_hit_slots: [Option<rodio::Sink>; 59],
    /// The `SoundInstanceNpcKilled[]` slots (`LegacySoundPlayer.cs:80`,
    /// `SoundID.NPCDeathCount` long) — case 4's playing guard reads 10
    /// (`:686`); the play overwrites the slot WITHOUT a Stop (`:690`).
    npc_killed_slots: HashMap<usize, rodio::Sink>,
    /// The `SoundInstanceThunder[6]` slots (`LegacySoundPlayer.cs:32`): the
    /// live instance per family entry — case 43's re-roll loop reads them
    /// (`:456-468`) and the play replaces the picked slot's instance
    /// (`:469-476`'s Stop + CreateInstance).
    thunder_slots: [Option<rodio::Sink>; 6],
    /// The `SoundInstanceSplash[6]` slots (`LegacySoundPlayer.cs:122`) —
    /// case 19's playing guard (`:872-874`).
    splash_slots: [Option<rodio::Sink>; 6],
    /// The `SoundInstanceZombie[131]` slots (`LegacySoundPlayer.cs:114`) the
    /// critter family guards and overwrites — a map over the slots the
    /// critter table can name (`:10-19`, `:106-108`, `:110-114`, `:118-120`,
    /// `:126-130`). An overwritten sink is detached, not stopped: case 44
    /// replaces the array entry while the old instance keeps playing
    /// (`:1051-1058`).
    zombie_slots: HashMap<usize, rodio::Sink>,
    /// The `SoundInstanceMech[1]` slot (`LegacySoundPlayer.cs:24`): case
    /// 28's playing guard reads it (`:998-1001`) and the play overwrites
    /// the entry WITHOUT a Stop (`:1002`) — the wiring switch click,
    /// S1-E-21i.
    mech_slots: [Option<rodio::Sink>; 1],
    /// The `SoundInstanceRoar[3]` slots (`LegacySoundPlayer.cs:118`/`:326-329`,
    /// `Sounds/Roar_0..2` `:227-230`): case 15's null-or-Stopped guard reads
    /// them (`:834`) and replaces the picked slot on a fresh play (`:836`);
    /// case 36 overwrites WITHOUT any guard (`:1320-1336`, create `:1327`). S1-E-21g.
    roar_slots: [Option<rodio::Sink>; 3],
    /// The `SoundInstancePixie` slot (`LegacySoundPlayer.cs:129`/`:178`):
    /// case 27's playing branch RE-DRAWS the pitch on the live instance
    /// and returns null (`:980-986`) — the draw is consumed either way;
    /// a fresh play stops the old instance (`:987-990`). The wing-hum
    /// loop stand-in, S1-E-21g (the Pixie 75's `Next(40)` ambience arm,
    /// `NPC.cs:24853-24856`); no ported Pixie kind yet — the seam is
    /// table-complete for the future kind.
    pixie_slot: Option<rodio::Sink>,
    /// The live pan gains of the playing `SoundInstancePixie` (AUDIT-3 c0451,
    /// `LegacySoundPlayer.cs:983`: the live branch writes `Pan = num3` next to
    /// Volume/Pitch). The sink's source reads the atomics per sample (the
    /// liquid-loop shape); cleared when the fresh-create path has no sink.
    pixie_pans: Option<LiquidPanGains>,
    /// W4-c14 doc-sweep — the `SoundInstanceItem[SoundID.ItemSoundCount]`
    /// slots (`LegacySoundPlayer.cs:72`, 211 entries `SoundID.cs:838`):
    /// case 2's 53/55/159 playing guards read them (`:559`/`:583`) and every
    /// play stores the fresh instance at `:607` (`:590-593` Stops the old
    /// occupant, the stack-allowed list `:595-605` replaces it without a
    /// Stop — the old voice plays out; AUDIT a01-017). A map over the styles
    /// the port plays (the `npc_killed_slots` precedent).
    item_slots: HashMap<usize, rodio::Sink>,
    /// W4-d79 — the `SoundInstanceMoonlordCry` slot
    /// (`LegacySoundPlayer.cs:82`/:301): case 41 (`:1380-1386`) overwrites
    /// WITHOUT a Stop (the Coins/Chat/MaxMana no-Stop family), re-creating
    /// from `SoundNpcKilled[10]`. The custom player-distance volume
    /// (`1/(1+dist)`) + the one `Next(-10, 11)` pitch ride
    /// [`Audio::play_moonlord_cry`], NOT the draw-free single-voice pool.
    /// Orphaned (no `PlaySound(41)` caller in the decompile) — the seam is
    /// table-complete for the future Moon Lord death wiring (the E21 class).
    moonlord_cry_slot: Option<rodio::Sink>,
    /// `SoundInstanceDig[3]` (`LegacySoundPlayer.cs:28`): case 0 stops the
    /// picked variation's old instance then re-creates it (`:443-447`) —
    /// one voice per Dig slot, research/32 D4 closure.
    dig_slots: [Option<rodio::Sink>; 3],
    /// W4-d79 PITCH SEAL — `SoundInstanceDrip[3]`
    /// (`LegacySoundPlayer.cs:16`/`:1364`): case 39 OVERWRITES the style's
    /// slot WITHOUT a Stop (the Coins/Chat/MaxMana no-Stop family — the
    /// old drip plays out, detach), at `num2 * 0.5` volume (`:1365`) and
    /// ONE `Next(-30, 31) * 0.01` pitch (`:1367`). The gore pool's drip
    /// collision is the caller (`Gore.cs:1026`/`:1038`).
    drip_slots: [Option<rodio::Sink>; 3],
    /// `SoundInstanceTink[3]` (`LegacySoundPlayer.cs:927-931`): case 21
    /// picks `Next(3)`, stops the slot's old instance, re-creates.
    tink_slots: [Option<rodio::Sink>; 3],
    /// `SoundInstancePlayerHit[3]` (`:506-510`): case 1's slot pool.
    player_hit_slots: [Option<rodio::Sink>; 3],
    /// `SoundInstanceFemaleHit[3]` (`LegacySoundPlayer.cs:52`): case 20
    /// (`:911-923`) picks `Next(3)`, Stop()s the picked slot's old instance,
    /// re-creates and stores the fresh one. AUDIT-3 c0443.
    female_hit_slots: [Option<rodio::Sink>; 3],
    /// `SoundInstanceResearch[4]` (`LegacySoundPlayer.cs:36`): case 63
    /// (`:480-492`) picks `Next(1, 4)` and case 64 (`:493-502`) uses slot 0;
    /// both Stop the old occupant, re-create and store
    /// ([`Audio::play_research_sound`]). AUDIT-3 c0443.
    research_slots: [Option<rodio::Sink>; 4],
    /// `SoundInstanceCoin[5]` (`:44`): case 38 (`:1348-1361`) overwrites the
    /// picked slot WITHOUT a Stop — the old chime plays out (detach).
    coin_slots: [Option<rodio::Sink>; 5],
    /// The single-instance legacy slots (`LegacySoundPlayer.cs:56-150`),
    /// in [`SINGLE_SLOT_CUES`] order: cases 5/6/7/8/9/10/11/12/13/16/17/
    /// 18/22/23/24/25/40 — every one but Coins (18), Chat (24) and MaxMana
    /// (25) stops the old instance before the re-create (the per-case
    /// citations ride the table).
    ///
    /// W4-d79 SINGLE_SLOT_CUES audit: the C# declares 19 single-instance
    /// `SoundEffectInstance` fields (`:56-150`). These 17 rows + the dedicated
    /// `pixie_slot` (case 27, the live-instance re-draw branch) + the dedicated
    /// `moonlord_cry_slot` (case 41, the player-distance volume + pitch draw)
    /// cover all 19. The two dedicated slots stay OUT of this draw-free pool
    /// because their cases draw `Main.rand` (the pool's `play_single_voice`
    /// is stream-neutral by contract).
    single_slots: [Option<rodio::Sink>; 17],
}

/// The single-instance cues and their legacy case ids, in `single_slots`
/// order (`LegacySoundPlayer.cs`'s `SoundInstance*` fields). The bool is
/// the Stop-before-recreate flag: cases 18 (`:866`), 24 (`:958`) and 25
/// (`:964`) overwrite WITHOUT a Stop; every other listed case stops first.
const SINGLE_SLOT_CUES: &[(&str, bool)] = &[
    ("Player_Killed", true), // case 5 (`:697-701`)
    ("Grass", true),         // case 6 (`:707-711`)
    ("Grab", true),          // case 7 (`:718-722`)
    ("Door_Opened", true),   // case 8 (`:729-733`)
    ("Door_Closed", true),   // case 9 (`:740-744`)
    ("Menu_Open", true),     // case 10 (`:751-755`)
    ("Menu_Close", true),    // case 11 (`:761-765`)
    ("Menu_Tick", true),     // case 12 (`:773-777`)
    ("Shatter", true),       // case 13 (`:784-788`)
    ("Double_Jump", true),   // case 16 (`:844-848`)
    ("Run", true),           // case 17 (`:855-859`)
    ("Coins", false),        // case 18 (`:866` — no Stop)
    ("Unlock", true),        // case 22 (`:938-942`)
    ("Drown", true),         // case 23 (`:948-952`)
    ("Chat", false),         // case 24 (`:958` — no Stop)
    ("MaxMana", false),      // case 25 (`:964` — no Stop)
    ("Camera", true),        // case 40 (`:1370-1378`)
];

/// The disposition of a fresh item/trackable sink after `emit`
/// (`LegacySoundPlayer.cs:580-609`, `:1387-1391`, `:1423-1424`): case 2
/// always stores the new instance in `SoundInstanceItem[num]` (`:607`) and
/// only the old slot occupant differs (the default arm Stops it, `:590-593`;
/// the stack-allowed list `:595-605` replaces it WITHOUT a Stop — the old
/// instance was GC-tracked at `:1424` and plays out). Case 42 stores
/// `TrackableSoundInstances[num] = soundEffectInstance` plus the GC track
/// (`:1387-1391`), so the voice must never be dropped: a dropped rodio
/// `Sink` stops (`rodio-0.20.1/src/sink.rs:356-364`), hence detach.
/// AUDIT a01-017 (c0446).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemSinkDisposition {
    /// Case 2, default arm: Stop the old slot occupant, store the fresh sink.
    StopOldAndStore(usize),
    /// Case 2, stack-allowed list (`:595-605`): detach the old occupant (it
    /// plays out), store the fresh sink.
    DetachOldAndStore(usize),
    /// Case 42: the instance plays out (no slot is read back).
    Detach,
}

/// The case-2/case-42 sink bookkeeping decision for `sound_id` at `slot_idx`
/// (`LegacySoundPlayer.cs:580-609`, `:1387-1391`). `slot_idx` is the case-2
/// POST-remap `num` (style 1 → 18/19, `:541-550`) or case 42's `Style`.
fn item_sink_disposition(sound_id: u8, slot_idx: usize) -> Option<ItemSinkDisposition> {
    match sound_id {
        2 if sound::item_case2_pool(slot_idx as i32) => {
            Some(ItemSinkDisposition::StopOldAndStore(slot_idx))
        }
        2 => Some(ItemSinkDisposition::DetachOldAndStore(slot_idx)),
        42 => Some(ItemSinkDisposition::Detach),
        _ => None,
    }
}

impl Audio {
    pub fn new(content: Option<&Path>) -> Self {
        let mut cues = HashMap::new();
        let mut stream = None;
        let mut handle = None;
        if let Some(dir) = content.map(|c| c.join("Sounds")) {
            match rodio::OutputStream::try_default() {
                Ok((s, h)) => {
                    stream = Some(s);
                    handle = Some(h.clone());
                    // The music system shares this output stream.
                    MusicSystem::set_handle_from_system(h);
                }
                Err(e) => log::warn!("audio: no output device ({e})"),
            }
            for (name, _) in SFX_CUES {
                // W4-d79 — the Moon Lord cry re-creates from `SoundNpcKilled[10]`
                // (`LegacySoundPlayer.cs:1381`), the `NPC_Killed_10` asset —
                // the `Moonlord_Cry` bank row aliases that file (no separate
                // `Moonlord_Cry.xnb` ships).
                let asset = if *name == "Moonlord_Cry" { "NPC_Killed_10" } else { name };
                let path = dir.join(format!("{asset}.xnb"));
                match load_sound(&path) {
                    Ok(s) => {
                        let samples: Vec<i16> = s
                            .data
                            .chunks_exact(2)
                            .map(|b| i16::from_le_bytes([b[0], b[1]]))
                            .collect();
                        cues.insert(*name, (s.channels, s.sample_rate, samples.into()));
                    }
                    Err(e) => log::debug!("sound {name}: {e:#}"),
                }
            }
            // The liquid-change trackables + the tracked layer's cues:
            // `Sounds/Custom/<name>[_<n>].xnb` (`LegacySoundPlayer.cs:257`'s
            // trackable path, S1-E-25/S1-E-23).
            if let Some(custom) = content.map(|c| c.join("Sounds").join("Custom")) {
                // AUDIT-3 c0442 — `LoadAll` loads every
                // `CreateTrackable` variant (`SoundID.cs:1218-1228`,
                // `LegacySoundPlayer.cs:253-258`), so the multi-variation
                // `base_<i>` assets join the curated lists here.
                let variant_cues: Vec<&'static str> = all_trackable_cues()
                    .iter()
                    .map(String::as_str)
                    .collect();
                for name in LIQUID_CHANGE_CUES
                    .iter()
                    .chain(TRACKED_CUES.iter())
                    .chain(NPC_CUSTOM_CUES.iter())
                    .chain(ITEM_CUSTOM_CUES.iter())
                    .chain(MOUNT_CUSTOM_CUES.iter())
                    .chain(PROJ_CUSTOM_CUES.iter())
                    .chain(UI_CUSTOM_CUES.iter())
                    .chain(PLAYER_VOICE_CUES.iter())
                    .chain(variant_cues.iter())
                {
                    // AUDIT-19 `a19-audio-cues-3`: 20 names are registered in
                    // two custom lists at once (player_hit_*, the dd2 pairs,
                    // rainbow_boulder, hungry). Decode each asset once — the
                    // first list wins, exactly like the `HashMap` insert did,
                    // but without the second `load_sound`.
                    if cues.contains_key(*name) {
                        continue;
                    }
                    let path = custom.join(format!("{name}.xnb"));
                    match load_sound(&path) {
                        Ok(s) => {
                            let samples: Vec<i16> = s
                                .data
                                .chunks_exact(2)
                                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                                .collect();
                            cues.insert(*name, (s.channels, s.sample_rate, samples.into()));
                        }
                        Err(e) => log::debug!("trackable cue {name}: {e:#}"),
                    }
                }
            }
        }
        // `LegacySoundPlayer.cs:223-225`: `Load("Sounds/Liquid_" + l)` — the
        // waterfall and lavafall loop assets, content-relative to
        // `Content/Sounds/Liquid_{0,1}`. `sounds_dir` already IS the `Sounds`
        // directory, so join only the leaf name.
        let mut liquid_cues: [Option<(u16, u32, Vec<i16>)>; 2] = [None, None];
        let sounds_dir = content.map(|c| c.join("Sounds"));
        for (n, slot) in liquid_cues.iter_mut().enumerate() {
            let Some(sounds_dir) = &sounds_dir else { break };
            let path = sounds_dir.join(format!("Liquid_{n}.xnb"));
            match load_sound(&path) {
                Ok(snd) => {
                    let samples = snd
                        .data
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]]))
                        .collect();
                    *slot = Some((snd.channels, snd.sample_rate, samples));
                }
                Err(e) => log::debug!("liquid loop {n}: {e:#}"),
            }
        }
        log::info!("audio: {} PCM cues loaded", cues.len());
        Self {
            _stream: stream,
            handle,
            cues,
            played: Default::default(),
            played_cues: Default::default(),
            music_pitch: 0.0,
            music_volume: 1.0,
            liquid_loops: [None, None],
            liquid_pans: [None, None],
            liquid_ambience_stops: 0,
            tracked: crate::tracked_sound::SoundPlayer::default(),
            sound_style_random: tr_core::unified_random::UnifiedRandom::new(1),
            liquid_cues,
            listener: Listener {
                camera_center: (0.0, 0.0),
                sound_volume: 1.0,
                ambient_volume: 1.0,
                quiet_ambient_sounds: false,
                game_menu: false,
                generating_or_loading: false,
                server: false,
            },
            star_game: false,
            style_random: tr_core::unified_random::UnifiedRandom::new(1),
            npc_hit_slots: std::array::from_fn(|_| None),
            npc_killed_slots: HashMap::new(),
            thunder_slots: [None, None, None, None, None, None],
            splash_slots: [None, None, None, None, None, None],
            zombie_slots: HashMap::new(),
            mech_slots: [None],
            roar_slots: [None, None, None],
            pixie_slot: None,
            pixie_pans: None,
            item_slots: HashMap::new(),
            moonlord_cry_slot: None,
            dig_slots: [None, None, None],
            drip_slots: [None, None, None],
            tink_slots: [None, None, None],
            player_hit_slots: [None, None, None],
            female_hit_slots: [None, None, None],
            research_slots: [None, None, None, None],
            coin_slots: [None, None, None, None, None],
            single_slots: std::array::from_fn(|_| None),
        }
    }

    /// Update the listener state the attenuation reads (`Main.Camera.Center`,
    /// `Main.soundVolume`/`Main.ambientVolume`, `Main.gameMenu`).
    pub fn set_listener(&mut self, listener: Listener) {
        self.listener = listener;
    }

    /// The current listener probe (`Main.Camera.Center` + the volume
    /// sliders) the attenuation walk reads — the in-step style75
    /// Item12/Item39 pitch gate (`npc_ai_style75.rs::item_pitch_draw`,
    /// audit 4 p00372 c11333/c11334) reads the same state its drain
    /// (`play_npc_item_cue_prepitched` → `play_item_style`) gates on.
    pub fn listener(&self) -> Listener {
        self.listener
    }

    /// `Main.starGame` (`WorldGen.cs:11238-11241`): the Everything seed's
    /// `SeedFlags::ZENITH` (the same derivation as `world_sim/weather.rs`).
    /// AUDIT-4 c3938-c3940 — the case-37/38 volume arms read it.
    pub fn set_star_game(&mut self, star_game: bool) {
        self.star_game = star_game;
    }

    /// `Main.musicPitch` (`Main.cs:778`) — the case-2 music styles' pitch
    /// (`LegacySoundPlayer.cs:638`). The App mirrors its field here (the
    /// `58 InstrumentSound` client store writes it, W4-g49).
    pub fn set_music_pitch(&mut self, pitch: f32) {
        self.music_pitch = pitch;
    }

    /// `Main.musicVolume` mirror for the tracked `SoundType.Music` slider
    /// (`ActiveSound.cs:160-162`): the App writes its `music_volume` setting
    /// here once per frame, next to [`Audio::set_listener`].
    pub fn set_music_volume(&mut self, volume: f32) {
        self.music_volume = volume;
    }

    /// A 2D sound (`PlaySound(type)`, no position → no attenuation).
    pub fn play(&self, cue: &str) {
        self.play_at(cue, -1.0, -1.0, 1.0);
    }

    /// A positioned sound (`PlaySound(type, x, y, volumeScale)`), attenuated by
    /// [`crate::sound::play_sound`] against the current listener.
    /// The played-cue count (the test seam — the headless Apps have no output
    /// device, so the UI flows assert their cues through this).
    pub fn played_count(&self) -> u64 {
        self.played.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The played cue names recorded so far (the `played` test seam's exact-cue
    /// witness; the legacy sound id of `"Grab"` is 7 — `LegacySoundPlayer.cs`
    /// case 7).
    pub fn played_cues(&self) -> Vec<String> {
        self.played_cues.lock().unwrap().clone()
    }

    fn record_cue(&self, cue: &str) {
        // A09-0331 / A09-0332 — the cue-name history is a test-only witness:
        // release builds retain NO per-play String and take no mutex (only the
        // cheap atomic `played` counter ticks).
        #[cfg(test)]
        self.played_cues.lock().unwrap().push(cue.to_string());
        #[cfg(not(test))]
        let _ = cue;
    }

    pub fn play_at(&self, cue: &str, x: f32, y: f32, volume_scale: f32) {
        // AUDIT-4 c3894 — the `SoundEngine.PlaySound(..., Vector2, ...)`
        // overloads cast the position to int (`SoundEngine.cs:83-91`), so the
        // attenuation/pan walk reads truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        // A09-0333 — the attenuation gate (`LegacySoundPlayer.cs:369-436`)
        // runs BEFORE the witness counters, so a muted / out-of-range cue is
        // not falsely counted (same shape as every other play_* façade). A
        // loaded bank's missing cue is a silent gap; the headless test seam
        // (`Audio::new(None)` decodes no bank at all) still witnesses audible
        // plays.
        let Some(playback) = sound::play_sound(sound_type(cue), x, y, self.listener, volume_scale)
        else {
            return;
        };
        let Some((channels, rate, samples)) = self.cues.get(cue) else {
            if self.cues.is_empty() {
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.record_cue(cue);
            }
            return;
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.record_cue(cue);
        let Some(handle) = &self.handle else { return };
        let (left, right) = sound::pan_gains(playback.pan);
        // A09-0334 — share the decoded cue PCM instead of cloning it per play.
        let source = Panned {
            inner: SharedPcm::new(*channels, *rate, std::sync::Arc::clone(samples)),
            channels: *channels,
            left: playback.volume * left,
            right: playback.volume * right,
            channel: 0,
            pending: None,
        };
        let _ = handle.play_raw(source);
    }

    /// The slot-tracked play paths' shared head: resolve the cue, attenuate
    /// it, and carry the pitch factor (`2^pitch` XNA octaves; 1.0 = unpitched)
    /// with a refcount clone of the shared PCM.
    fn prepare(&self, cue: &str, x: f32, y: f32, volume_scale: f32, pitch: f32) -> Option<Prepared> {
        self.prepare_typed(cue, sound_type(cue), x, y, volume_scale, pitch)
    }

    /// [`Self::prepare`] with an explicit `LegacySoundPlayer` sound type: the
    /// critter voices scale by their CASE id (`LegacySoundPlayer.cs:417-422`),
    /// not by the asset row's `SFX_CUES` legacy id (AUDIT-4 c3898: case 29's
    /// `Zombie_13` maps to legacy id 31 in the bank, but 29 is not on the
    /// ambient-scaling list and scales `Main.soundVolume`).
    fn prepare_typed(
        &self,
        cue: &str,
        legacy_type: u32,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch: f32,
    ) -> Option<Prepared> {
        let (channels, rate, samples) = self.cues.get(cue)?;
        let playback = sound::play_sound(legacy_type, x, y, self.listener, volume_scale)?;
        let speed = 2.0f32.powf(pitch.clamp(-1.0, 1.0));
        Some(Prepared {
            channels: *channels,
            rate: *rate,
            samples: std::sync::Arc::clone(samples),
            speed,
            volume: playback.volume,
            pan: playback.pan,
        })
    }

    /// `SoundInstanceThunder[slot].State == Playing` (`LegacySoundPlayer.cs:459`
    /// /`:461`) — case 43's re-roll loop reads it live. A finished sink is the
    /// C#'s `SoundState.Stopped`; headless (no output device) nothing ever
    /// plays, so the loop breaks on its first pass like the engine's fresh
    /// instance table.
    pub fn thunder_playing(&self, slot: u32) -> bool {
        self.thunder_slots
            .get(slot as usize)
            .and_then(|s| s.as_ref())
            .is_some_and(|sink| !sink.empty())
    }

    /// Case 43's play (`LegacySoundPlayer.cs:469-476`): the picked slot's
    /// live instance is stopped outright and the strike's cue plays at the
    /// attenuated volume with the pitch jitter — the slot tracking is what
    /// [`Audio::thunder_playing`] reads.
    pub fn play_thunder(&mut self, slot: u32, cue: &str, x: f32, y: f32, pitch: f32) {
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(prepared) = self.prepare(cue, x, y, 1.0, pitch) else {
            return;
        };
        let Some(handle) = &self.handle else { return };
        let Ok(sink) = rodio::Sink::try_new(handle) else { return };
        let (left, right) = sound::pan_gains(prepared.pan);
        let buf = SharedPcm::new(
            prepared.channels,
            prepared.rate,
            prepared.samples,
        )
        .speed(prepared.speed);
        sink.append(Panned {
            inner: buf,
            channels: prepared.channels,
            left: prepared.volume * left,
            right: prepared.volume * right,
            channel: 0,
            pending: None,
        });
        let idx = slot as usize % 6;
        if let Some(old) = self.thunder_slots[idx].take() {
            old.stop();
        }
        self.thunder_slots[idx] = Some(sink);
    }

    /// `SoundInstanceZombie[slot].State == Playing` — the critter family's
    /// guard half (`LegacySoundPlayer.cs:1064-1069` and friends).
    pub fn zombie_playing(&self, slot: usize) -> bool {
        self.zombie_slots
            .get(&slot)
            .is_some_and(|sink| !sink.empty())
    }

    /// One critter-family voice (`LegacySoundPlayer.cs`'s zombie cases): the
    /// resolved [`crate::ambient_sound::CritterVoice`] plays at the
    /// attenuated volume × the case multiplier, tracked on its slot. The
    /// `x`/`y` are the NPC's world pixels — the C#'s
    /// `(int)base.position.X/(int)base.position.Y` casts truncate here.
    /// An overwritten slot detaches the old sink, not stops it: case 44
    /// replaces the array entry while the old instance plays out
    /// (`:1051-1058`).
    pub fn play_critter(&mut self, voice: crate::ambient_sound::CritterVoice, x: f32, y: f32) {
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let x = x.trunc();
        let y = y.trunc();
        let Some(prepared) = self.prepare_typed(
            voice.asset,
            voice.legacy_type,
            x,
            y,
            voice.volume_mult,
            voice.pitch,
        ) else {
            return;
        };
        let Some(handle) = &self.handle else { return };
        let Ok(sink) = rodio::Sink::try_new(handle) else { return };
        let (left, right) = sound::pan_gains(prepared.pan);
        let buf = SharedPcm::new(
            prepared.channels,
            prepared.rate,
            prepared.samples,
        )
        .speed(prepared.speed);
        sink.append(Panned {
            inner: buf,
            channels: prepared.channels,
            left: prepared.volume * left,
            right: prepared.volume * right,
            channel: 0,
            pending: None,
        });
        if let Some(old) = self.zombie_slots.insert(voice.slot, sink) {
            old.detach();
        }
    }

    /// S1-E-21e — one fighter-moan play (`AI_003_Fighters`' ambient arms,
    /// `NPC.cs:57340-57367`: `PlaySound(14/26/29, (int)position.X,
    /// (int)position.Y[, Style])` — the int overload, `SoundEngine.cs:102-108`,
    /// draws NO `GetRandomPitch` NextFloat). The attenuation gate
    /// (`LegacySoundPlayer.cs:369-436`) runs FIRST — a muted or out-of-range
    /// play consumes nothing — then the case's slot/pitch draws ride the
    /// caller's stream (the moan rolls run under the `UpdateNPCs` swap,
    /// `Main.cs:18047`) through [`crate::ambient_sound::critter_legacy_voice`]:
    ///
    /// * case 14 (`:793-824`): the style-542 slot 7 (no draw), the 489/586
    ///   `Next(21, 24)` or the default `Next(3)` — ONE slot draw, NO pitch
    ///   draw, ×0.4, the array entry overwritten without a Stop.
    /// * case 26 (`:969-978`): `Next(3, 5)` + one `Next(-10, 11)` pitch,
    ///   ×0.9, overwrite without a Stop.
    /// * case 29 (`:1008-1050`): the Style IS the slot, the per-style volume
    ///   arms, the playing guard returns BEFORE the pitch draw, ×mult, one
    ///   `Next(-10, 11)` pitch.
    ///
    /// Cases 14/26/29 are not on the ambient-scaling list
    /// (`LegacySoundPlayer.cs:1451-1473`) — the gate scales `Main.soundVolume`.
    /// Returns the asset played; `None` when the gate refused, the id is not
    /// a moan case, or a case-29 playing guard blocked the slot.
    pub fn play_fighter_moan(
        &mut self,
        legacy_id: u32,
        style: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // The moan arms' three cases only — anything else is a caller bug.
        if !matches!(legacy_id, 14 | 26 | 29) {
            return None;
        }
        // AUDIT-19 `a19-xref-ambient-3`: every C# moan site casts the position
        // to ints at the call (`NPC.cs:58020`/`:58028`/`:58032`/`:58044`), so
        // the distance/pan walk must read the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first — the int overload draws nothing
        // before the switch (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(legacy_id, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        // AUDIT-3 c0444 — `LegacySoundPlayer.cs:1041` indexes the 131-entry
        // `SoundInstanceZombie[num]` (`:114`); `num < 0 || num >= 131` throws
        // into the outer `try/catch` (`:363`/`:1429-1432`) and returns null
        // BEFORE the `:1048` pitch draw, so an out-of-range Style must not
        // fall through to the `Zombie_0` asset or burn the caller's RNG.
        if legacy_id == 29 && !(0..131).contains(&style) {
            return None;
        }
        let voice = crate::ambient_sound::critter_legacy_voice(
            legacy_id,
            style as u32,
            &mut |lo, hi| rng.next_range(lo, hi),
            &|slot| self.zombie_playing(slot),
        )?;
        // The slot handling is the critter family's: detach-not-stop on the
        // overwrite (case 14/26 replace the entry without a Stop, case 29's
        // guard already refused a busy slot).
        self.play_critter(voice, x, y);
        Some(voice.asset)
    }

    /// AUDIT-19 `a04-s013-2` — the DRAW-FREE reachability probe for the
    /// case-14/26/29 moan family, the gate the C# applies BEFORE the pitch
    /// roll. `SoundEngine.PlaySound(int type, int x, int y)` runs the
    /// `LegacySoundPlayer` prologue first (`:369-372` the `soundVolume == 0`
    /// refusal, `:376-397` the positioned walk — `SoundAttenuationDistance`
    /// 2500 px, `:382-388` the worldgen/`netMode == 2` guards), and case 29
    /// then refuses a busy slot (`SoundInstanceZombie[num].State ==
    /// SoundState.Playing`, `:1038-1041`) before `:1045` draws
    /// `Main.rand.Next(-10, 11)`. Only a play that passes all of those
    /// reaches the pitch draw, so a caller that rolls the draw itself must ask
    /// this first (the ported `npc_ai_cultist.rs` case-29 arm pays it
    /// unconditionally today).
    ///
    /// Draws NOTHING: the case-29 slot IS the style (`:1008-1010`), so the
    /// guard needs no roll. Cases 14/26 have no per-style guard — only the
    /// prologue gates them, exactly as `play_fighter_moan` runs them.
    ///
    /// Returns `true` when the play would be attempted (the caller then makes
    /// its ONE `Next(-10, 11)` draw and calls [`Self::play_fighter_moan`]).
    pub fn critter_moan_reachable(&self, legacy_id: u32, style: i32, x: f32, y: f32) -> bool {
        if !matches!(legacy_id, 14 | 26 | 29) {
            return false;
        }
        // The C# sites pass `(int)position.X/(int)position.Y`.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(legacy_id, x, y, self.listener, 1.0).is_none() {
            return false;
        }
        if legacy_id == 29 {
            // A style outside the 131-entry `SoundInstanceZombie` array
            // (`LegacySoundPlayer.cs:114`) throws on the `:1041` index; the
            // `:363` `try/catch` (`:1429-1432`) swallows it into a silent
            // null BEFORE the `:1048` pitch draw. AUDIT-3 c0444.
            if !(0..131).contains(&style) {
                return false;
            }
            return !self.zombie_playing(style as usize);
        }
        true
    }

    /// Draw-free prologue half of [`Self::critter_moan_reachable`]: the
    /// `LegacySoundPlayer` gates shared by every case (audio support,
    /// `soundVolume`, worldgen/loading, `netMode == 2`, the 2500-px
    /// attenuation; `LegacySoundPlayer.cs:369-436`). A caller that must
    /// evaluate the style-dependent part later (the random style pick)
    /// asks this first; draws nothing.
    pub fn critter_moan_prologue_reachable(&self, legacy_id: u32, x: f32, y: f32) -> bool {
        if !matches!(legacy_id, 14 | 26 | 29) {
            return false;
        }
        let x = x.trunc();
        let y = y.trunc();
        sound::play_sound(legacy_id, x, y, self.listener, 1.0).is_some()
    }

    /// AUDIT-4 c0148 — draw-free `LegacySoundPlayer.PlaySound` prologue probe
    /// for the critter table's legacy ids (30/31/32/33/44/46/67/68/69,
    /// `NPC.UpdateNPC_CritterSounds`: `NPC.cs:93505-93608`). The C# runs the
    /// `:369-436` gates (soundVolume/ambientVolume, the 2500-px attenuation,
    /// worldgen/loading, `netMode == 2`, gameMenu) BEFORE the case switch and
    /// its `Main.rand` slot/pitch/swap draws, so an inaudible critter voice
    /// consumes no RNG. The critter caller asks this before
    /// [`crate::ambient_sound::critter_legacy_voice`] draws on the NPC
    /// stream; `x`/`y` truncate like the C# `(int)position.X/Y` call sites.
    pub fn critter_audible(&self, legacy_id: u32, x: f32, y: f32) -> bool {
        sound::play_sound(legacy_id, x.trunc(), y.trunc(), self.listener, 1.0).is_some()
    }

    /// The case-29 moan with a PRE-DRAWN pitch: the cultist AI drew
    /// `Main.rand.Next(-10, 11)` inline at the C# `PlaySound` site
    /// (`LegacySoundPlayer.cs:1041-1048`) after checking reachability, so
    /// this plays the style's `SoundInstanceZombie` voice at that pitch
    /// without drawing again.
    pub fn play_cultist_moan(&mut self, style: i32, x: f32, y: f32, pitch: i32) {
        if !(0..131).contains(&style) {
            return;
        }
        if self.zombie_playing(style as usize) {
            return;
        }
        let voice = crate::ambient_sound::critter_case29_voice(style as u32, pitch);
        self.play_critter(voice, x, y);
    }

    /// `WorldGen.PlayLiquidChangeSound` (`WorldGen.cs:4535-4545`, S1-E-25):
    /// the merge event's cue, played at `x * 16 + 8, y * 16 + 8` (the C#'s
    /// `count = 1` offset). The `Liquids*` rows ride the trackable style
    /// path — the `Style` getter picks the variation per play
    /// (`LegacySoundStyle.cs:20-30`, the engine's own static stream); the
    /// shimmer arm rides case 19 with its playing guard and pitch roll drawn
    /// from the caller's gameplay stream (`Main.rand`: the UpdateLiquid swap
    /// for `Liquid.cs:1368`, the bare stream for the net hook) AFTER the
    /// `LegacySoundPlayer` gate (AUDIT-4 c3901-c3904).
    pub fn play_liquid_change(
        &mut self,
        kind: tr_core::liquid::TileChangeType,
        x: i32,
        y: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) {
        // The port's only caller is the count-1 merge arm
        // (`world_sim/liquids.rs:37`, `Liquid.cs:1368`).
        self.play_liquid_change_count(kind, x, y, 1, rng);
    }

    /// `WorldGen.PlayLiquidChangeSound(TileChangeType eventType, int x, int y,
    /// int count = 1)` (`WorldGen.cs:4535-4545`) — the batch-count peer: the
    /// cue sits at `x * 16 + count * 8, y * 16 + count * 8` (`:4540`), so the
    /// netted tile-change hook (`Main.cs:68026-68029`, subscribed at
    /// `:10900`) offsets the position by its batch count. AUDIT-19
    /// `a19-audio-core-13`: the old signature hardcoded the `count = 1`
    /// offset. BLOCKED-CROSSFILE: that net hook is not ported yet — when it
    /// lands it must call this peer with the batch count.
    pub fn play_liquid_change_count(
        &mut self,
        kind: tr_core::liquid::TileChangeType,
        x: i32,
        y: i32,
        count: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) {
        let Some(cue) = crate::ambient_sound::liquid_change_cue(kind) else {
            return;
        };
        let x = x as f32 * 16.0 + count as f32 * 8.0;
        let y = y as f32 * 16.0 + count as f32 * 8.0;
        if cue.sound_type != 19 {
            // `SoundEngine.cs:93-99` — the style façade evaluates
            // `type.Style` (the variation draw on `LegacySoundStyle.Random`)
            // then `pitchOffset + type.GetRandomPitch()` (the audio-only
            // `SoundStyle._random` NextFloat, consumed at variance 0 too);
            // case 42 then draws nothing on the gameplay stream
            // (`LegacySoundPlayer.cs:1387-1392`).
            let variation = self
                .style_random
                .next_range(0, cue.variations as i32)
                .max(0) as u32;
            let _ = self.sound_style_random.next_float();
            let asset = format!("{}_{}", cue.cue, variation);
            self.play_at(&asset, x, y, 1.0);
            return;
        }
        // AUDIT-4 c3901/c3902/c3904 — the `LegacySoundPlayer` gate
        // (`LegacySoundPlayer.cs:369-436`) runs BEFORE the case switch, and
        // case 19's pitch draw (`:884`) reads `Main.rand` (the caller's
        // UpdateLiquid / bare stream): an inaudible play consumes no draw.
        if sound::play_sound(19, x, y, self.listener, 1.0).is_none() {
            return;
        }
        // Case 19 (`LegacySoundPlayer.cs:871-884`): the playing guard
        // returns silent before any draw; variant 4 cuts the volume ×0.75
        // and jitters `Next(-20, 1) * 0.01`.
        if self.splash_slots[4].as_ref().is_some_and(|s| !s.empty()) {
            return;
        }
        let (lo, hi) = cue.pitch_roll.unwrap_or((-20, 1));
        let pitch = rng.next_range(lo, hi) as f32 * 0.01;
        // `:896-909` — the 4<->5 cross-guard: the variant-4 instance is only
        // PLAYED while its variant-5 sibling is null/stopped. The pitch draw
        // above already ran, matching the C#'s draw-before-guard order. The
        // port models the suppression as this early return, i.e. the slot is
        // NOT re-created either (the C# still stores the fresh instance and
        // simply never calls Play on it); the difference is invisible — the
        // stored-but-unplayed instance is `Stopped` and the next play's
        // `:872-874` guard treats it as free (AUDIT-19
        // `a19-audio-core-12`, the standing D4 fresh-source deviation).
        if self.splash_slots[5].as_ref().is_some_and(|s| !s.empty()) {
            return;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(prepared) = self.prepare(cue.cue, x, y, cue.volume_scale, pitch) else {
            return;
        };
        let Some(handle) = &self.handle else { return };
        let Ok(sink) = rodio::Sink::try_new(handle) else { return };
        let (left, right) = sound::pan_gains(prepared.pan);
        let buf = SharedPcm::new(
            prepared.channels,
            prepared.rate,
            prepared.samples,
        )
        .speed(prepared.speed);
        sink.append(Panned {
            inner: buf,
            channels: prepared.channels,
            left: prepared.volume * left,
            right: prepared.volume * right,
            channel: 0,
            pending: None,
        });
        if let Some(old) = self.splash_slots[4].take() {
            old.detach();
        }
        self.splash_slots[4] = Some(sink);
    }

    /// S1-E-21 wave A — `Player.ItemCheck_StartActualUse`'s sound arm
    /// (`Player.cs:51681-51698`): `SoundEngine.PlaySound(sItem.UseSound,
    /// base.Center, sItem.useSoundPitch)` for the style at
    /// [`crate::soundid::SOUND_STYLES`] index `style_index`. W4-d21 fold 2:
    /// the projectile trackables ([`Audio::play_proj_sound`]'s id-42 arm)
    /// share the case-42 tail.
    ///
    /// The façade (`SoundEngine.cs:93-99`) passes `type.Style`,
    /// `type.Volume * volumeScale` (volumeScale 1 here) and
    /// `pitchOffset + type.GetRandomPitch()`; the `GetRandomPitch` draw rides
    /// the audio-only `SoundStyle._random` stream (`sound_style_random`),
    /// never a gameplay stream. The legacy case-2 volume/pitch maths
    /// (`LegacySoundPlayer.cs:516-644`) draws `Main.rand` — the caller passes
    /// the `UpdatePlayers` stream (`Player.ItemCheck` runs under the
    /// `Main.cs:18034` swap), and the draws run only AFTER the attenuation
    /// gate passed, exactly the C#'s order (`:390-436` precedes the switch).
    ///
    /// Trackable styles (`SoundId == 42`, case 42 `:1387-1392`) draw the
    /// variation through `LegacySoundStyle.Style` (`LegacySoundStyle.cs:20-30`,
    /// `style_random`) like [`NPC_CUSTOM_CUES`] (no pitch roll).
    /// Returns the cue asset played (the test seam); `None` when the
    /// attenuation gate or a 53/55/159 playing guard refused. The case-2
    /// instance pool (`:580-607`) is live: the default styles stop the old
    /// voice, the `:595-605` list detaches it (research/32 D4 closure).
    pub fn play_use_sound(
        &mut self,
        style_index: u16,
        x: f32,
        y: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.play_use_sound_scaled(style_index, x, y, pitch_offset, 1.0, rng)
    }

    /// S1-E-21h d76 DOC-SWEEP — the volumeScale-carrying peer of
    /// [`Audio::play_use_sound`]. `volume_scale` is the C# call's fourth
    /// argument (`SoundEngine.cs:99` folds it into `type.Volume * volumeScale`,
    /// which the legacy player applies as the POST-gate `instance.Volume *=
    /// volumeScale`, `LegacySoundPlayer.cs:1422`). The Corrupt Whip's ×0.6 tip
    /// cue (`Projectile.cs:47720`) and the Lights Bane slash's `0.15 * ai[0]`
    /// (`:42237`) ride it. The scale never changes the gate's refusal (the
    /// attenuation walk `:369-436` precedes the `:1422` multiply), and it
    /// multiplies the case-2 volume AFTER the tweak — exactly the C# order. `1.0` is the
    /// no-scale default every other caller passes.
    /// W4-e7 lane 23 — [`Self::play_use_sound`] with the C# call's
    /// `volumeScale` argument (`SoundEngine.cs:88-99` passes
    /// `type.Volume * volumeScale` into the engine; the legacy player's
    /// `soundEffectInstance.Volume *= volumeScale`, `LegacySoundPlayer.cs:1422`,
    /// multiplies AFTER the attenuation walk). The Snapping Stone strike
    /// family's 0.08/0.5 scales ride it (`snapping_stone.rs`); every other
    /// caller keeps the 1.0 wrapper above. The draw order is unchanged:
    /// the `GetRandomPitch` NextFloat, the attenuation gate, then case 2's
    /// `Main.rand` roll — the scale only touches the final gain.
    /// S1-E-21h d77 — the `volumeScale`-carrying peer of
    /// [`Audio::play_use_sound`]: the style façade's fourth argument
    /// (`SoundEngine.cs:93-99` — `type.Volume * volumeScale` rides the
    /// legacy player's `volumeScale` parameter, applied at
    /// `LegacySoundPlayer.cs:1422` AFTER the attenuation gate and the
    /// case-2 volume tweaks, so a quiet scale never changes the gate's
    /// refusal nor the RNG census). The DD2 Goblin Bomb's death cue
    /// (`SoundID.DD2_GoblinBomb = new LegacySoundStyle(2, 14).WithVolume(0.5f)`,
    /// `SoundID.cs:840`, played at `Projectile.cs:71906`) is the first
    /// caller; every other style play keeps the 1.0 default through
    /// [`Audio::play_use_sound`].
    /// [`Audio::play_use_sound`]. f1 adopts the seam VERBATIM from d77's
    /// pushed tip (`9d35874a`, `task/W4-d77-proj-sounds-3`) so the merge's
    /// queue shape is the 6-tuple on both sides.
    pub fn play_use_sound_scaled(
        &mut self,
        style_index: u16,
        x: f32,
        y: f32,
        pitch_offset: f32,
        call_volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-19 `a19-audio-core-1`: the caller-supplied `u16` index is
        // unchecked against the 506-row table (a panic on a stray style). A
        // miss is a bank gap like every other, per `sound_by_index`'s shape.
        let style = crate::soundid::SOUND_STYLES.get(style_index as usize)?;
        // `SoundEngine.cs:99` — `pitchOffset + type.GetRandomPitch()`; the
        // NextFloat draw is consumed even at variance 0 (`SoundStyle.cs:42`).
        let draw = self.sound_style_random.next_float();
        let pitch_offset =
            pitch_offset + sound::get_random_pitch(style.pitch_variance, draw);
        // `SoundEngine.cs:99` — the style façade passes the product
        // `type.Volume * volumeScale` into the legacy player, which applies it
        // once at `LegacySoundPlayer.cs:1422` (the attenuation walk before it
        // reads the caller scale, `:369-436`).
        self.play_item_style(
            style_index,
            x,
            y,
            pitch_offset,
            style.volume * call_volume_scale,
            None,
            rng,
        )
    }

    /// M2-MOUNT-4 (W4-c14) — the Santank ability cues (`Mount.cs:3313`
    /// Item89 / `:3327` Item11): `SoundEngine.PlaySound(SoundID.ItemN.SoundId,
    /// (int)x, (int)y, SoundID.ItemN.Style, 0.2f)` — the INT overload
    /// (`SoundEngine.cs:102-108`), so NO `GetRandomPitch` NextFloat (the
    /// style façade `:93-99` is NOT the caller here), pitchOffset 0, and
    /// volumeScale 0.2 rides `LegacySoundPlayer.cs:1422` AFTER the case-2
    /// tweak. The case-2 body is the shared [`Self::play_item_style`]: the
    /// 11/89 default arm draws ONE `Next(-6, 7) * 0.01` (`:632`) on the
    /// caller's stream (the fire runs inside `Player.Update` under the
    /// `Main.cs:18034` `UpdatePlayers` swap), only after the attenuation
    /// gate; the default instance arm stops + re-creates the style slot
    /// (`:589-594` — neither style is on the stack-allowed list `:595-605`).
    /// The positions are the C#'s truncated ints (the caller truncates).
    pub fn play_mount_ability_sound(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.sound_id == 2 && s.style == style_num)?;
        self.play_item_style(idx as u16, x, y, 0.0, 0.2, None, rng)
    }

    /// The shared `LegacySoundPlayer.PlaySound` case-2/case-42 body
    /// (`LegacySoundPlayer.cs:360-1415`): the attenuation gate, the case
    /// tweak + pitch draw, the bank resolve, the emit and the instance-slot
    /// bookkeeping. `volume_scale` is the LegacySoundPlayer argument — the
    /// style façade passes the `SoundEngine.cs:99` product
    /// `type.Volume * volumeScale`, the int overload passes the caller's raw
    /// scale (the mount cues' 0.2).
    fn play_item_style(
        &mut self,
        style_index: u16,
        x: f32,
        y: f32,
        pitch_offset: f32,
        volume_scale: f32,
        prepitched: Option<i32>,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates the
        // position to ints before the legacy call; every caller passes
        // `player.position`/`Center` floats. Truncate here so the gate's
        // distance/pan use the C#'s integer coordinates.
        let x = x.trunc();
        let y = y.trunc();
        // AUDIT-19 `a19-audio-core-1`: the caller-supplied `u16` index is
        // unchecked against the 506-row table (a panic on a stray style). A
        // miss is a bank gap like every other, per `sound_by_index`'s shape.
        let style = crate::soundid::SOUND_STYLES.get(style_index as usize)?;
        // `LegacySoundPlayer.cs:580-607` — the case-2 instance pool is keyed
        // by the POST-remap `num` (style 1 → 18/19, `:541-550`), so the slot
        // index starts at the passed style and is overwritten by the remap.
        let mut slot_idx = style.style as usize;
        // AUDIT-3 c0441 — `SoundEngine.cs:99` evaluates `type.Style`
        // (`LegacySoundStyle.cs:20-30`: `Random.Next(_style, _style +
        // Variations)` on `style_random`) BEFORE `LegacySoundPlayer.PlaySound`
        // runs its gate (`:369-372`), so the variation is drawn here ahead of
        // the gate and names `{base}_{variation}` (`TrackableSounds[num]`,
        // `:1387-1392`). A generated 42-row without a `trackable` is a silent
        // bank gap (AUDIT-19 `a19-audio-core-4`), not a panic.
        let trackable_cue = if style.sound_id == 42 {
            let base = style.trackable?;
            let variation = draw_style_variation(style, &mut self.style_random);
            Some(if style.variations == 1 {
                base.to_string()
            } else {
                format!("{base}_{variation}")
            })
        } else {
            None
        };
        // The attenuation gate first — the C# walks the position/volume
        // checks (`:369-436`) before the type switch draws anything, and the
        // refusal order gates the RNG draws. The probe's return value is the
        // C# `num2` (attenuation × soundVolume); the actual playback
        // attenuation is applied EXACTLY ONCE downstream by `emit` →
        // `prepare` → `play_sound`, so the gain built here must NOT include
        // it (folding `num2` into the gain squares the attenuation). Only the
        // caller's `volumeScale` multiplies the case gain, once, at `:1422`.
        if sound::play_sound(u32::from(style.sound_id), x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (cue, mut gain, pitch) = if let Some(cue) = trackable_cue {
            // Case 42 (`:1376-1381`): no volume tweak, no pitch switch —
            // only the caller's offset, clamped at `:1421`.
            // No case tweak (`:1376-1381`): the gain is the attenuation
            // applied once downstream × the caller scale at `:1422`.
            (cue, 1.0, pitch_offset.clamp(-1.0, 1.0))
        } else {
            debug_assert_eq!(style.sound_id, 2, "item-use styles are the id-2 family");
            // W4-c14 doc-sweep — the 53/55/159 playing guards
            // (`LegacySoundPlayer.cs:559-562`/`:583-586`): while the slot's
            // instance is Playing the play returns null BEFORE the pitch
            // draw (the `npc_hit_case3` 57-guard precedent). Headless no
            // slot ever plays, so the guard never trips (the case-28
            // witness precedent).
            let playing = self
                .item_slots
                .get(&(style.style as usize))
                .is_some_and(|s| !s.empty());
            if sound::item_case2_playing_guard(style.style, playing) {
                return None;
            }
            let mut roll = |lo: i32, hi: i32| rng.next_range(lo, hi);
            let (num, tweak, pitch) = if style.style == 192 {
                // `LegacySoundPlayer.cs:628-630` — the 192 (kite reel) arm
                // reads `Projectile.kiteSoundPitch` (the queue's
                // `pitch_offset` here) and draws NOTHING; the `Next(-6, 7)`
                // roll is the `_` arm (`:631-633`).
                (192, 1.0, 0.0)
            } else if let Some(pre) = prepitched {
                // A09-0166 / `LegacySoundPlayer.cs:516-644` — the default
                // arm's `Next(-6, 7) * 0.01` pitch roll was already consumed
                // at the call site (aiStyle-86's `PlaySound(SoundID.Item8)`,
                // the golf cup's Item129): replay the rolled value WITHOUT a
                // second draw, but still run the whole case-2 tweak/switch
                // (Item129 ×0.6, 169 −0.8, 26/35/47 musicPitch ×0.75, the
                // style-1 remap, …) instead of bypassing it.
                sound::item_use_case2_prepitched(style.style, self.music_pitch, pre, &mut roll)
            } else {
                sound::item_use_case2(style.style, self.music_pitch, &mut roll)
            };
            // `:607` — the pool slot is keyed by the post-remap `num` (style
            // 1 → 18/19), not the style passed in.
            slot_idx = num as usize;
            let cue = format!("Item_{num}");
            (
                cue,
                // `:606-608` — only the case tweak rides the instance; the
                // attenuation is applied once downstream and the caller's
                // `volumeScale` multiplies AFTER, once (`:1422`).
                tweak,
                (pitch + pitch_offset).clamp(-1.0, 1.0),
            )
        };
        // Resolve against the loaded bank's static names (the cue is always
        // in SFX_CUES or one of the `Sounds/Custom/` trackable lists — an
        // unregistered name is a bank gap). The C# case-42 arm indexes
        // `TrackableSounds[num]` (`LegacySoundPlayer.cs:1387`), which is
        // loaded from the `LoadAll` union of every custom list
        // (`:257`); mirror that union here exactly like `sound_type`/
        // `net_sound_cue`, so a case-42 cue from TRACKED_CUES (the secret-seed
        // `menu_accept`), PLAYER_VOICE_CUES (`player_hit_default` — the
        // creation screen's voice preview) or any sibling list resolves
        // instead of becoming a silent bank gap.
        let name = SFX_CUES
            .iter()
            .map(|(n, _)| *n)
            .chain(TRACKED_CUES.iter().copied())
            .chain(LIQUID_CHANGE_CUES.iter().copied())
            .chain(NPC_CUSTOM_CUES.iter().copied())
            .chain(ITEM_CUSTOM_CUES.iter().copied())
            .chain(MOUNT_CUSTOM_CUES.iter().copied())
            .chain(PROJ_CUSTOM_CUES.iter().copied())
            .chain(UI_CUSTOM_CUES.iter().copied())
            .chain(PLAYER_VOICE_CUES.iter().copied())
            .find(|n| *n == cue)
            // AUDIT-3 c0441 — the full `CreateTrackable` variant table
            // (`SoundID.cs:1218-1228`, `LoadAll` `:253-258`) so a drawn
            // variation i>0 resolves like the pinned `_0` rows.
            .or_else(|| all_trackable_cue(&cue));
        // AUDIT-19 `a19-audio-cues-4`: the played counter is also the bank-gap
        // witness (the headless test seam), so it increments only after the
        // cue actually resolved — an unregistered name is a silent null
        // (`LegacySoundPlayer.cs:1422` is the play).
        let Some(name) = name else { return None };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `soundEffectInstance.Volume *= volumeScale` (`LegacySoundPlayer.cs:1422`,
        // W4-e7) — the caller's scale multiplies the case gain ONCE (the
        // style façade passes `type.Volume * volumeScale`, the mount int
        // overload passes 0.2 directly).
        gain *= volume_scale;
        // AUDIT-4 c3907 — the C# default case-2 arm stops the old slot
        // instance (`LegacySoundPlayer.cs:590-593`) BEFORE `CreateInstance`
        // (`:607`) and Play (`:1423`), so the stop must happen before emit
        // starts the new voice.
        let disposition = item_sink_disposition(style.sound_id, slot_idx);
        if let Some(ItemSinkDisposition::StopOldAndStore(idx)) = disposition {
            if let Some(old) = self.item_slots.remove(&idx) {
                old.stop(); // `:590-593`
            }
        }
        let sink = self.emit(name, x, y, gain, pitch);
        // The case-2 instance pool (`:580-607`) and the case-42 trackable
        // slot (`:1387-1391`): the fresh instance is ALWAYS kept alive — the
        // old code only stored the pool styles and dropped every other sink
        // (rodio's Drop stops it, `sink.rs:356-364`), cutting case-42
        // trackables and the stack-allowed case-2 styles right after start
        // (AUDIT a01-017).
        if let Some(disposition) = disposition {
            match disposition {
                ItemSinkDisposition::StopOldAndStore(idx) => {
                    if let Some(sink) = sink {
                        self.item_slots.insert(idx, sink); // `:607`
                    }
                }
                ItemSinkDisposition::DetachOldAndStore(idx) => {
                    if let Some(old) = self.item_slots.remove(&idx) {
                        old.detach(); // `:595-605` — no Stop, the old voice plays out
                    }
                    if let Some(sink) = sink {
                        self.item_slots.insert(idx, sink); // `:607`
                    }
                }
                ItemSinkDisposition::Detach => {
                    if let Some(sink) = sink {
                        sink.detach(); // `:1387-1391` + `:1424`
                    }
                }
            }
        }
        Some(name)
    }

    /// S1-P-i41 — the Chillemt mounts' equip cue (`Mount.SetMount`
    /// `Mount.cs:6357-6360`: `SoundEngine.PlaySound(SoundID.PalChillet,
    /// mountedPlayer.Center)`). The style façade (`SoundEngine.cs:93-99`)
    /// consumes the `GetRandomPitch` NextFloat on the audio-only stream
    /// (variance 0 — the draw still happens), then case 42
    /// (`LegacySoundPlayer.cs:1376-1381`): no volume tweak, no pitch switch,
    /// the style's own 0.35 volume, the one-variation trackable asset.
    pub fn play_chillet_sound(&mut self, x: f32, y: f32) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let x = x.trunc();
        let y = y.trunc();
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "PalChillet")?;
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        if sound::play_sound(u32::from(style.sound_id), x, y, self.listener, style.volume)
            .is_none()
        {
            return None;
        }
        let cue = "pal_chillet";
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(cue, x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some(cue)
    }

    /// W4-g10 FINAL — the Chillemt mounts' PETTING joy cue
    /// (`Player.PetMount` `Player.cs:33673`:
    /// `SoundEngine.PlaySound(SoundID.PalChilletJoy, base.Center)` for the
    /// `(uint)(type - 62) <= 3` gate). The same case-42 trackable façade as
    /// [`Self::play_chillet_sound`] — the style's own 0.35 volume, the
    /// variance-0 NextFloat still consumed on the audio-only stream, the
    /// one-variation `pal_chillet_joy` asset (`SoundID.cs:1082`).
    pub fn play_petting_joy_sound(&mut self, x: f32, y: f32) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let x = x.trunc();
        let y = y.trunc();
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "PalChilletJoy")?;
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        if sound::play_sound(u32::from(style.sound_id), x, y, self.listener, style.volume)
            .is_none()
        {
            return None;
        }
        let cue = "pal_chillet_joy";
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(cue, x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some(cue)
    }

    /// S1-P-i41 — the QuickMount no-space tink (`Player.cs:6042`:
    /// `SoundEngine.PlaySound(0, (int)position.X, (int)position.Y)`). The int
    /// overload (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat;
    /// case 0 (`LegacySoundPlayer.cs:440-452`) draws `Main.rand.Next(3)` for
    /// the Dig variation and `Next(-10, 11) * 0.01` for the pitch — both ride
    /// the caller's stream (the player tick runs under the `Main.cs:18034`
    /// `UpdatePlayers` swap) and only AFTER the attenuation gate passed.
    pub fn play_no_space_sound(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0447 — `Player.cs:25405` passes
        // `(int)position.X, (int)position.Y` (`SoundEngine.cs:83-86` casts
        // the Vector2), so the gate reads the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(0, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        Some(self.dig_play(x, y, 1.0, 0.0, rng))
    }

    /// The shared output tail of the pitched play paths: prepare (attenuate +
    /// resample for the pitch) and append one panned source to a fresh sink.
    /// Headless (no output device) this is a no-op past `prepare`. Returns
    /// the sink so the slot-tracked families can model the C# instance
    /// arrays (`SoundInstanceNpcHit`/`SoundInstanceNpcKilled`).
    fn emit(&self, name: &str, x: f32, y: f32, volume_scale: f32, pitch: f32) -> Option<rodio::Sink> {
        // AUDIT-19 `a19-audio-tests-4-7` — the test-only emitted-volume seam
        // (see `record_last_emit`); compiled out of the shipped build.
        #[cfg(test)]
        Self::record_last_emit(name, volume_scale, pitch);
        let prepared = self.prepare(name, x, y, volume_scale, pitch)?;
        let handle = self.handle.as_ref()?;
        let sink = rodio::Sink::try_new(handle).ok()?;
        let (left, right) = sound::pan_gains(prepared.pan);
        let buf = SharedPcm::new(
            prepared.channels,
            prepared.rate,
            prepared.samples,
        )
        .speed(prepared.speed);
        sink.append(Panned {
            inner: buf,
            channels: prepared.channels,
            left: prepared.volume * left,
            right: prepared.volume * right,
            channel: 0,
            pending: None,
        });
        Some(sink)
    }

    /// The fire-and-forget tail: emit and [`rodio::Sink::detach`] so dropping
    /// the handle does not stop the sound (rodio 0.20's `Drop` stops a
    /// non-detached sink, `sink.rs:356-364`). The C#'s instance arrays keep
    /// every one-shot alive; this is their port for the untracked cues.
    fn emit_once(&self, name: &str, x: f32, y: f32, volume_scale: f32, pitch: f32) {
        if let Some(sink) = self.emit(name, x, y, volume_scale, pitch) {
            sink.detach();
        }
    }

    /// AUDIT-19 `a19-audio-tests-4-7` — record the value `emit` receives.
    /// Test-only seam: `Audio::new(None)` never decodes a cue, so the
    /// case maths' final gain is otherwise unobservable from a test. Only
    /// compiled under `cfg(test)`.
    #[cfg(test)]
    fn record_last_emit(name: &str, volume: f32, pitch: f32) {
        LAST_EMIT.with(|last| *last.borrow_mut() = Some((name.to_string(), volume, pitch)));
    }
    /// W4-d85 FINAL — the issue-report indicator's notify cue
    /// (`IssueReportsIndicator.AttemptLettingPlayerKnow`,
    /// `IssueReportsIndicator.cs:24`: `SoundEngine.PlaySound(
    /// SoundID.DD2_ExplosiveTrapExplode)` — the unpositioned legacy play).
    /// The façade (`SoundEngine.cs:93-99`) evaluates the variation pick
    /// (`LegacySoundStyle.Style`, `LegacySoundStyle.cs:20-30`, the audio-only
    /// `Random` — the tracked layer's `style_random` precedent) AND the
    /// `GetRandomPitch` NextFloat on the audio-only stream (variance 0 — the
    /// draw still happens) BEFORE `LegacySoundPlayer.PlaySound` runs its
    /// gate; then case 42
    /// (`LegacySoundPlayer.cs:1376-1381`): no volume tweak, no pitch switch,
    /// the style's own volume 1, the picked `<cue>_<n>` asset. Unpositioned
    /// (`x == -1`) — no attenuation, no pan (`:376-379`).
    pub fn play_issue_report_notify(&mut self) -> Option<&'static str> {
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "DD2_ExplosiveTrapExplode")?;
        // AUDIT-3 c0448 — `SoundEngine.cs:99` evaluates the façade arguments
        // before `LegacySoundPlayer.PlaySound` runs: `type.Style` (the
        // `LegacySoundStyle.cs:20-30` `Random.Next` variation draw on
        // `style_random`) first, then `type.GetRandomPitch()` (the
        // `sound_style_random` NextFloat). Both are consumed even when the
        // legacy player's `soundVolume == 0` gate (`:369-372`) refuses.
        let n = self.style_random.next_range(0, style.variations as i32);
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        let cue = match n {
            0 => "dd2_explosive_trap_explode_0",
            1 => "dd2_explosive_trap_explode_1",
            _ => "dd2_explosive_trap_explode_2",
        };
        if sound::play_sound(u32::from(style.sound_id), -1.0, -1.0, self.listener, style.volume)
            .is_none()
        {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(cue, -1.0, -1.0, style.volume, pitch.clamp(-1.0, 1.0));
        Some(cue)
    }
    /// The single-instance pool's replace (`SINGLE_SLOT_CUES`): stop or
    /// detach the slot's old voice per the case's flag, then store the
    /// fresh sink. An unlisted cue keeps the fire-and-forget shape (the
    /// bank-gap names never reach a slot).
    fn replace_single(&mut self, cue: &str, sink: Option<rodio::Sink>) {
        let Some(idx) = SINGLE_SLOT_CUES.iter().position(|(n, _)| *n == cue) else {
            return;
        };
        if let Some(old) = self.single_slots[idx].take() {
            if SINGLE_SLOT_CUES[idx].1 {
                old.stop();
            } else {
                old.detach();
            }
        }
        self.single_slots[idx] = sink;
    }

    /// The case-0 Dig play (`LegacySoundPlayer.cs:440-452`): the caller
    /// passed the attenuation gate; `Next(3)` picks the variation slot,
    /// the slot's old instance is Stop()ed (`:443-446`), the fresh one
    /// plays at the ±0.10 pitch (`:450`) plus the caller's `pitchOffset`
    /// clamped at `:1421`, and its gain carries the caller's `volumeScale`
    /// (`:1422`). Both draws ride the caller's stream, variation first.
    /// Returns the cue played.
    fn dig_play(
        &mut self,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> &'static str {
        let variation = rng.next_range(0, 3);
        let pitch =
            sound::legacy_family_pitch(sound::Family::Dig, &mut |lo, hi| rng.next_range(lo, hi));
        let cue = match variation {
            0 => "Dig_0",
            1 => "Dig_1",
            _ => "Dig_2",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(
            cue,
            x,
            y,
            volume_scale,
            (pitch + pitch_offset).clamp(-1.0, 1.0),
        );
        let idx = variation as usize % 3;
        if let Some(old) = self.dig_slots[idx].take() {
            old.stop();
        }
        self.dig_slots[idx] = sink;
        cue
    }

    /// S1-E-21 wave C — `NPC.StrikeNPC`'s hit-sound arm
    /// (`NPC.cs:82538-82545`: `SoundEngine.PlaySound(this.HitSound,
    /// base.position)`). `cue` is the kind's
    /// [`crate::npc::NpcKind::hit_sound`] asset name.
    ///
    /// The façade (`SoundEngine.cs:93-99`) consumes the `GetRandomPitch`
    /// NextFloat on the audio-only `sound_style_random` (every `NPCHitN`
    /// style has variance 0 — the draw still happens), then the attenuation
    /// gate (`LegacySoundPlayer.cs:369-436`), then case 3 (`:646-672`): the
    /// 20..54/55/56 ×0.5 and 57 ×0.6 volume arms, the 57 playing guard
    /// (`SoundInstanceNpcHit[57]`, `:651-654`) and the ONE
    /// `Main.rand.Next(-10, 11) * 0.01` pitch draw (`:670`). The caller
    /// passes the striking stage's named stream — `UpdatePlayers` for the
    /// melee strike (`Main.cs:18034`), `UpdateProjectiles` for
    /// `Projectile.Damage` (`:18055`), the bare-`Main.rand` stand-in for the
    /// net-message strikes (the net-message handler runs outside every `Main.cs` update `SwapRandom` block). The
    /// play stops and re-creates the family slot's instance (`:663-667`).
    ///
    /// The DD2/Deerclops trackables ride case 42 (`:1376-1381`): no volume
    /// tweak, no pitch draw, the style's own `Volume` (DeerclopsHit 0.3); the
    /// variation comes from `LegacySoundStyle.Style` (`LegacySoundStyle.cs:20-30`,
    /// `style_random`), so `dd2_goblin_hurt_0` resolves to
    /// `dd2_goblin_hurt_<i>` (AUDIT-3 c0441).
    /// Returns the cue played; `None` when the gate or the 57 guard refused.
    pub fn play_npc_hit_sound(
        &mut self,
        cue: &'static str,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let x = x.trunc();
        let y = y.trunc();
        // Resolve against the loaded bank's static names — an unregistered
        // name is a bank gap (the wave-A convention).
        if !sfx_cue_registered(cue) && !NPC_CUSTOM_CUES.contains(&cue) {
            return None;
        }
        let style = npc_sound_style(cue, "NPC_Hit_", 3)?;
        // `SoundEngine.cs:99` — the NextFloat draw is consumed even at
        // variance 0 (`SoundStyle.cs:42`), before the legacy gate.
        let draw = self.sound_style_random.next_float();
        let pitch_offset = sound::get_random_pitch(style.pitch_variance, draw);
        self.npc_hit_play(cue, style, pitch_offset, 1.0, x, y, None, rng)
    }

    /// c17769 — the `volumeScale`-carrying peer of
    /// [`Audio::play_npc_hit_sound`]: the aiStyle-203 windup `NPCHit34` cue
    /// (`Projectile.cs:40455`, `PlaySound(SoundID.NPCHit34, Center, 0f,
    /// volumeScale)`) passes the call-site scale that folds into the case-3
    /// tail (`LegacySoundPlayer.cs:1422`).
    pub fn play_npc_hit_sound_scaled(
        &mut self,
        cue: &'static str,
        x: f32,
        y: f32,
        volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let x = x.trunc();
        let y = y.trunc();
        if !sfx_cue_registered(cue) && !NPC_CUSTOM_CUES.contains(&cue) {
            return None;
        }
        let style = npc_sound_style(cue, "NPC_Hit_", 3)?;
        // `SoundEngine.cs:99` — the NextFloat draw is consumed even at
        // variance 0 (`SoundStyle.cs:42`), before the legacy gate.
        let draw = self.sound_style_random.next_float();
        let pitch_offset = sound::get_random_pitch(style.pitch_variance, draw);
        self.npc_hit_play(cue, style, pitch_offset, volume_scale, x, y, None, rng)
    }

    /// W4-g49 `58 InstrumentSound` — the int-overload instrument play
    /// (`SoundEngine.cs:83-86` → `:102-108`: `PlaySound(type, Centre, 1,
    /// pitchOffset)` calls the legacy player DIRECTLY — no `GetRandomPitch`
    /// NextFloat). The guitar chords (`Player.PlayGuitarChord`,
    /// `Player.cs:47162-47195`: types 47-52) and drum hits (`PlayDrums`,
    /// `:47197-47241`: types 53-62) route through the case-2 default arm's
    /// 47..52 / 53..62 remaps (`LegacySoundPlayer.cs:1219-1253`):
    /// `num = 133 + type - 47` (×0.45 volume) / `num = 139 + type - 53`
    /// (×0.7 volume), NO pitch draw — the final `Clamp(0 + pitchOffset)`
    /// (`:1421`) is the caller's offset alone. The chord-bank Stop sweep
    /// (`:1227-1233`) and the drum slot Stop (`:1244-1247`) are ported as of
    /// AUDIT-19 `a19-xref-legacy-npc-2` (the fresh instance lands in the
    /// `item_slots` pool, the case-2 item shape).
    /// Returns the cue played; `None` when the attenuation gate refused.
    pub fn play_instrument_int(
        &mut self,
        sound_type: i32,
        x: f32,
        y: f32,
        pitch_offset: f32,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:85` — the Vector2 overload truncates.
        let (x, y) = (x.trunc(), y.trunc());
        // The attenuation gate first — the int overload draws nothing
        // before the switch (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(2, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (num, tweak): (i32, f32) = match sound_type {
            // `:1212-1232` — the guitar chords, ×0.45, no pitch draw.
            47..=52 => (133 + sound_type - 47, 0.45),
            // `:1241-1253` — the drum hits, ×0.7, no pitch draw.
            53..=62 => (139 + sound_type - 53, 0.7),
            _ => return None,
        };
        let cue: &'static str = match num {
            133 => "Item_133",
            134 => "Item_134",
            135 => "Item_135",
            136 => "Item_136",
            137 => "Item_137",
            138 => "Item_138",
            139 => "Item_139",
            140 => "Item_140",
            141 => "Item_141",
            142 => "Item_142",
            143 => "Item_143",
            144 => "Item_144",
            145 => "Item_145",
            146 => "Item_146",
            147 => "Item_147",
            148 => "Item_148",
            _ => return None,
        };
        // AUDIT-19 `a19-xref-legacy-npc-2` — the case-2 instrument arms cut the
        // previous note before re-creating the slot
        // (`LegacySoundPlayer.cs:1219-1239`): 47..52 stop the WHOLE chord bank
        // (`for (i = 133; i <= 138; i++) … Stop()`, `:1227-1233`), 53..62 stop
        // the target drum slot (`:1244-1247`); the fresh instance is then
        // stored at `SoundInstanceItem[num]`.
        if (47..=52).contains(&sound_type) {
            for slot in 133..=138usize {
                if let Some(old) = self.item_slots.remove(&slot) {
                    old.stop();
                }
            }
        } else if let Some(old) = self.item_slots.remove(&(num as usize)) {
            old.stop();
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:1421-1422` — Clamp(pitch + pitchOffset), Volume *= volumeScale(1).
        if let Some(sink) = self.emit(cue, x, y, tweak, pitch_offset.clamp(-1.0, 1.0)) {
            self.item_slots.insert(num as usize, sink);
        }
        Some(cue)
    }
    /// W4-c13 — one type-1 slime voice-override hit play
    /// (`NPC.StrikeNPC`'s `switch ((int)this.ai[1])`, `NPC.cs:82482-82546`):
    /// the `SoundID.*Hurt` style façade (`SoundEngine.cs:93-99`) — the
    /// `GetRandomPitch` NextFloat rides the audio-only stream (every
    /// voice style carries variance 0.4, `SoundID.cs:1138-1172`), then
    /// the attenuation gate, then case 42 (`LegacySoundPlayer.cs:1376-
    /// 1381`): the style's own volume, NO gameplay draw, the trackable
    /// variation drawn through `LegacySoundStyle.Style` (`:20-30`). The Bell
    /// arm is the exception —
    /// `BellHurt` is the legacy id-2 style 35 (`SoundID.cs:1140`), so it
    /// rides wave A's case-2 path: ONE `Main.rand.Next(-6, 7) * 0.01`
    /// draw on the strike's stream, then the `:635-638` overwrite —
    /// ×0.75 volume, `Main.musicPitch` (the port's 0 stand-in, the
    /// item-use wave convention). The chicken rare/common roll
    /// (`Main.rand.Next(5)`, `:82493`) is the CALLER's — it precedes the
    /// play and draws even when the gate refuses.
    /// Returns the cue played; `None` when the gate refused or the name
    /// is not a voice row.
    pub fn play_npc_voice_hit(
        &mut self,
        style_name: &str,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 façade truncates.
        let (x, y) = (x.trunc(), y.trunc());
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == style_name)?;
        if style.sound_id == 2 {
            // The Bell arm (`BellHurt`, style 35) — wave A's façade.
            let idx = crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.name == style_name)?;
            return self.play_use_sound(idx as u16, x, y, 0.0, rng);
        }
        if style.sound_id != 42 {
            return None;
        }
        // AUDIT-3 c0441 — `SoundEngine.cs:99` evaluates `type.Style`
        // (`LegacySoundStyle.cs:20-30`) before `type.GetRandomPitch()`, both
        // ahead of the legacy gate.
        let base = style.trackable?;
        let variation = draw_style_variation(style, &mut self.style_random);
        let cue = trackable_asset(base, style.variations, variation)?;
        // `SoundEngine.cs:99` — the NextFloat is consumed even at
        // variance 0 (`SoundStyle.cs:42`), before the legacy gate.
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        if sound::play_sound(42, x, y, self.listener, style.volume).is_none() {
            return None;
        }
        if !NPC_CUSTOM_CUES.contains(&base)
            && !NPC_CUSTOM_CUES
                .iter()
                .any(|n| n.strip_suffix("_0") == Some(base))
        {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Case 42 (`:1376-1381`): no volume tweak, no pitch draw — the
        // caller's offset only, clamped at `:1421`.
        self.emit_once(cue, x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some(cue)
    }

    /// S1-E-21g — the int-overload peer of [`Audio::play_npc_hit_sound`]
    /// (`SoundEngine.cs:102-108`: `PlaySound(int type, int x, int y,
    /// int Style)` calls the legacy player DIRECTLY — NO `GetRandomPitch`
    /// NextFloat). The wave-G call sites: the EoC's phase hand-off
    /// `PlaySound(3, pos)` (`NPC.cs:20431`, the default Style 1), the
    /// Tumbleweed's hop (`NPC.cs:63317`, Style 11), the pillar dissolve
    /// (`NPC.cs:39472`, Style 1..18) and the SpiderBoulder (`:76395`,
    /// Style 29). A5 C0717: any `Style` with a loaded `NPC_Hit_<Style>`
    /// bank row resolves, as in C#'s `SoundNpcHit[num]`; a missing row is
    /// `None` (draw-free).
    pub fn play_npc_hit_int(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // The C# sites pass `(int)base.position.X/Y` — truncate here.
        let (x, y) = (x.trunc(), y.trunc());
        let cue = npc_hit_int_cue(style_num)?;
        let style = npc_sound_style(cue, "NPC_Hit_", 3)?;
        self.npc_hit_play(cue, style, 0.0, 1.0, x, y, None, rng)
    }

    /// `SoundEngine.PlaySound(3, pos)` whose case-3 pitch roll
    /// `Main.rand.Next(-10, 11)` (`LegacySoundPlayer.cs:670`) was already
    /// consumed at the call site (the EoC's `:20253`/`:20431` int-play sites:
    /// the roll lands BEFORE the burst's dust/gore draws): plays with that
    /// pre-rolled pitch — no second `Main.rand` draw (the
    /// `play_npc_death_int_prepitched` convention).
    pub fn play_npc_hit_int_prepitched(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        pitch_roll: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let (x, y) = (x.trunc(), y.trunc());
        let cue = npc_hit_int_cue(style_num)?;
        let style = npc_sound_style(cue, "NPC_Hit_", 3)?;
        self.npc_hit_play(cue, style, 0.0, 1.0, x, y, Some(pitch_roll), rng)
    }

    /// The shared case-3 tail of both hit overloads: the attenuation gate
    /// (`LegacySoundPlayer.cs:369-436`), the case-3 maths (`:646-672`),
    /// the slot Stop+re-create (`:663-667`) and the emit. `pre_pitched`
    /// carries a pitch roll already drawn at the call site (`Some(roll)` =
    /// no second draw).
    fn npc_hit_play(
        &mut self,
        cue: &'static str,
        style: &crate::soundid::SoundStyleDef,
        pitch_offset: f32,
        call_volume_scale: f32,
        x: f32,
        y: f32,
        pre_pitched: Option<i32>,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0441 — a case-42 hit is a style-façade play
        // (`SoundEngine.cs:99`), so `LegacySoundStyle.Style`
        // (`LegacySoundStyle.cs:20-30`) draws the variation on `style_random`
        // ahead of the gate and selects `{base}_{variation}`
        // (`TrackableSounds[num]`, `:1387-1392`).
        let cue = if style.sound_id == 42 {
            let base = style.trackable?;
            let variation = draw_style_variation(style, &mut self.style_random);
            trackable_asset(base, style.variations, variation)?
        } else {
            cue
        };
        if sound::play_sound(u32::from(style.sound_id), x, y, self.listener, style.volume)
            .is_none()
        {
            return None;
        }
        let (volume_scale, pitch) = if style.sound_id == 42 {
            // Case 42 (`:1376-1381`): the caller's offset only (`:1421`).
            (style.volume, pitch_offset.clamp(-1.0, 1.0))
        } else {
            let playing_57 = self.npc_hit_slots[57].as_ref().is_some_and(|s| !s.empty());
            let (tweak, pitch) = if let Some(pre) = pre_pitched {
                sound::npc_hit_case3(style.style, playing_57, &mut |_, _| pre)?
            } else {
                sound::npc_hit_case3(style.style, playing_57, &mut |lo, hi| {
                    rng.next_range(lo, hi)
                })?
            };
            (
                style.volume * tweak,
                (pitch + pitch_offset).clamp(-1.0, 1.0),
            )
        };
        // `LegacySoundPlayer.cs:1422` — the call's volumeScale, post-tweak.
        let volume_scale = volume_scale * call_volume_scale;
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if style.sound_id == 3 {
            // `:663-667` — Stop the slot's old instance, then re-create.
            let idx = style.style as usize;
            if let Some(old) = self.npc_hit_slots[idx].take() {
                old.stop();
            }
            self.npc_hit_slots[idx] = self.emit(cue, x, y, volume_scale, pitch);
        } else {
            self.emit_once(cue, x, y, volume_scale, pitch);
        }
        Some(cue)
    }

    /// S1-E-21 wave C — `NPC.checkDead`'s death-sound arm
    /// (`NPC.cs:79142-79150`: `SoundEngine.PlaySound(legacySoundStyle,
    /// base.position)` — the kind's `DeathSound`; the 229 shimmer-variant
    /// override to `NPCDeath6` has no ported kind, the invasion pirate 229
    /// is unported). `cue` is [`crate::npc::NpcKind::death_sound`].
    ///
    /// Same façade as [`Audio::play_npc_hit_sound`], then case 4
    /// (`LegacySoundPlayer.cs:673-695`): the 23..57 ×0.5 and 61/62 ×0.6
    /// volume arms, the 10 playing guard (`SoundInstanceNpcKilled[10]`,
    /// `:686-689`) and the ONE `Main.rand.Next(-10, 11) * 0.01` pitch draw
    /// (`:693`). The port's death seam runs in the NPC pass, so the caller
    /// passes the `UpdateNPCs` stream (`Main.cs:18047`). Unlike case 3 the
    /// slot is overwritten WITHOUT a Stop (`:690`) — the old voice plays
    /// out (the sink is detached).
    pub fn play_npc_death_sound(
        &mut self,
        cue: &'static str,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let x = x.trunc();
        let y = y.trunc();
        if !sfx_cue_registered(cue) && !NPC_CUSTOM_CUES.contains(&cue) {
            return None;
        }
        let style = npc_sound_style(cue, "NPC_Killed_", 4)?;
        let draw = self.sound_style_random.next_float();
        let pitch_offset = sound::get_random_pitch(style.pitch_variance, draw);
        self.npc_death_play(cue, style, pitch_offset, 1.0, x, y, rng, None)
    }

    /// S1-E-21g — one case-4 play resolved from a `SoundID.NPCDeathN`
    /// STYLE façade (`SoundEngine.cs:93-99` — the `GetRandomPitch`
    /// NextFloat IS consumed, on the audio-only stream). The wave-G
    /// sites: the Moon Lord core's crash cry (`NPCDeath61`,
    /// `NPC.cs:41900`), the leech head's tunnel-entry burst
    /// (`NPCDeath13`, `:51574`). The int-overload sites (styles 22/6 — the
    /// Moon parts' `PlaySound(4, pos, 6)`) use
    /// [`Audio::play_npc_death_int`] instead — no NextFloat; style 6 reaches
    /// THIS façade only through the style-overload call below.
    pub fn play_npc_death_style(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.play_npc_death_style_scaled(style_num, x, y, 1.0, rng)
    }

    /// `SoundEngine.PlaySound(LegacySoundStyle, int, int, pitchOffset, volumeScale)`
    /// (`SoundEngine.cs:88-100`) — the style façade WITH the call-site volume
    /// scale: truncates the position, consumes the audio-only `GetRandomPitch`
    /// NextFloat before the gate, then runs case 4 with `Volume *= volumeScale`
    /// (`LegacySoundPlayer.cs:1422`). The Corrupt Whip's tip cue
    /// (`Projectile.cs:48572`: `NPCDeath1` at 0.6) is the queued id-4 site.
    pub fn play_npc_death_style_scaled(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 façade truncates.
        let (x, y) = (x.trunc(), y.trunc());
        let cue = match style_num {
            // A09-0024 — the Corrupt Whip's tip cue (`Projectile.cs:48572`:
            // `PlaySound(SoundID.NPCDeath1, vector2, 0f, 0.6f)`) is the
            // `LegacySoundStyle` + `Vector2` overload `(4, 1)`, queued at
            // `projectile.rs:11659` and drained here (`projectiles.rs:1992`).
            1 => "NPC_Killed_1",
            // W4-d123 — the wave-break skip cue (`DD2Event.cs:1783`:
            // `PlaySound(SoundID.NPCDeath7, x*16+8, y*16+8)` — the style
            // façade, the GetRandomPitch NextFloat rides the audio stream).
            7 => "NPC_Killed_7",
            // AUDIT-19 `a19-xref-legacy-npc-1` — the 1055 Ghoulder's
            // `PlaySound(SoundID.NPCDeath6, x, y)` (`Projectile.cs:76399`
            // per the drain's `-6` named-route sentinel) is a
            // `LegacySoundStyle` call, so it binds this style overload and
            // consumes ONE GetRandomPitch NextFloat before case 4's pitch
            // draw. The `(4, 6)` INT sites (`NPC.cs:42305`/`:42811`/
            // `:42918`/`:43088`) keep `play_npc_death_int`.
            6 => "NPC_Killed_6",
            3 => "NPC_Killed_3",
            13 => "NPC_Killed_13",
            // W4-f2 reconcile (e9 union) — the Ghost's flee cry
            // (`NPC.cs:24845`, `PlaySound(SoundID.NPCDeath55,
            // (int)Center.X, (int)Center.Y)` — the façade consumes the
            // NextFloat on the audio-only stream; the 316 machine's
            // wiring consumes the row).
            55 => "NPC_Killed_55",
            58 => "NPC_Killed_58",
            61 => "NPC_Killed_61",
            // W4-f2 closeout (e9b tail union, research/94 §10) — the
            // balloon pops' `this.DeathSound` = `NPCDeath63`
            // (`SetDefaults` 686/594, `NPC.cs:17677`/`:16756`; the
            // ClumsySlimeBalloon `:44220` + the WindyBalloon
            // `:48531`/`:48642` sites, the style façade).
            63 => "NPC_Killed_63",
            _ => return None,
        };
        let style = npc_sound_style(cue, "NPC_Killed_", 4)?;
        let draw = self.sound_style_random.next_float();
        let pitch_offset = sound::get_random_pitch(style.pitch_variance, draw);
        self.npc_death_play(cue, style, pitch_offset, volume_scale, x, y, rng, None)
    }

    /// S1-E-21g — the int-overload peer of [`Audio::play_npc_death_sound`]
    /// (`SoundEngine.cs:102-108` — NO `GetRandomPitch` NextFloat). The
    /// wave-G call sites: the tower dissolve's `PlaySound(4, Center, 22)`
    /// (`NPC.cs:39484`) and the Moon parts' laser wind-up
    /// `PlaySound(4, pos, 6)` (`NPC.cs:42305`/`:42811`/`:42918`/`:43088`).
    /// S1-E-21h d77 adds style 19 — the Sharknado bolt's `Kill()` cry
    /// (`Projectile.cs:75188`), drained on the `UpdateProjectiles` stream —
    /// and style 7, the Stardust Jellyfish's `Kill()` cry (`:73887`, the
    /// re-probe wave: the row lives on d11, the cue's position is the
    /// derived centre − 40 post-recentre read).
    /// `PlaySound(4, pos, 6)` (`NPC.cs:42305`/`:42811`/`:42918`/`:43088`). W4-c13
    /// adds style 3 — the Detonating Bubble's EVERY-strike `HitEffect`
    /// cue (`NPC.cs:85342`, the 371 arm plays live or dead, ahead of the
    /// strike's own NPCHit3).
    pub fn play_npc_death_int(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0449 — the 1.0-scale call of the shared int-overload
        // body; the style -> cue mapping lives in `npc_death_int_cue`.
        self.play_npc_death_int_scaled(style_num, x, y, 1.0, rng)
    }

    /// `SoundEngine.PlaySound(4, x, y, style, volumeScale)` — the int
    /// overload WITH the call's volume scale (`SoundEngine.cs:102-108`,
    /// `LegacySoundPlayer.cs:1422` multiplies `Volume *= volumeScale` after
    /// the case-4 maths for every Style, not only style 1). Draw-free: no
    /// `GetRandomPitch` NextFloat. The Corrupt Whip's tip cue
    /// (`Projectile.cs:48572`: `NPCDeath1` at 0.6) is a `LegacySoundStyle` +
    /// `Vector2` call, so it rides [`Audio::play_npc_death_style_scaled`];
    /// AUDIT-3 c0449 / AUDIT-4 c3910.
    pub fn play_npc_death_int_scaled(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // The C# sites pass `(int)base.position.X/Y` (or the truncated
        // Center via `:83-85`) — truncate here.
        let (x, y) = (x.trunc(), y.trunc());
        let cue = npc_death_int_cue(style_num)?;
        let style = npc_sound_style(cue, "NPC_Killed_", 4)?;
        self.npc_death_play(cue, style, 0.0, volume_scale, x, y, rng, None)
    }

    /// `SoundInstanceNpcKilled[slot] != null && State == Playing` — the case-4
    /// playing guard (`LegacySoundPlayer.cs:686-689`, style 10 = the Wall of
    /// Flesh's roar). Read by the aiStyle-27 call site so the pre-rolled pitch
    /// skips its `Main.rand.Next(-10, 11)` when the C# guard returns null
    /// (audit-02 A02-0012).
    pub fn npc_killed_playing(&self, slot: usize) -> bool {
        self.npc_killed_slots.get(&slot).is_some_and(|s| !s.empty())
    }

    /// `SoundEngine.PlaySound(4, x, y, 10)` — the aiStyle-27 Wall of Flesh
    /// roar (`NPC.cs:25890`) whose style-10 case-4 pitch roll
    /// `Main.rand.Next(-10, 11)` (`LegacySoundPlayer.cs:693`) was already
    /// consumed at the call site (`npc_ai_style27.rs::style27_step`, before
    /// the expert cadence roll `:26172`): runs the attenuation gate, the
    /// case-4 volume tweaks and the style-10 playing guard (`:686-689`), then
    /// plays with the pre-rolled pitch — no second `Main.rand` draw (the
    /// `play_npc_item_cue_prepitched` convention). `rng` is kept for the
    /// shared tail's non-prepitched arms only.
    pub fn play_npc_death_int_prepitched(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        pitch_roll: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let (x, y) = (x.trunc(), y.trunc());
        let cue = npc_death_int_cue(style_num)?;
        let style = npc_sound_style(cue, "NPC_Killed_", 4)?;
        self.npc_death_play(cue, style, 0.0, 1.0, x, y, rng, Some(pitch_roll))
    }

    /// The shared case-4 tail of the death overloads (incl. the pre-pitched
    /// aiStyle-27 roar): the attenuation gate, the case-4 maths
    /// (`LegacySoundPlayer.cs:673-695`), the no-Stop slot overwrite (`:690`)
    /// and the emit. `pre_pitched` carries a pitch roll already drawn at the
    /// call site (`Some(roll)` = no second draw; the style-10 playing guard
    /// still applies).
    fn npc_death_play(
        &mut self,
        cue: &'static str,
        style: &crate::soundid::SoundStyleDef,
        pitch_offset: f32,
        call_volume_scale: f32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
        pre_pitched: Option<i32>,
    ) -> Option<&'static str> {
        // AUDIT-3 c0441 — a case-42 death is a style-façade play
        // (`SoundEngine.cs:99`), so `LegacySoundStyle.Style`
        // (`LegacySoundStyle.cs:20-30`) draws the variation on `style_random`
        // ahead of the gate and selects `{base}_{variation}`
        // (`TrackableSounds[num]`, `:1387-1392`).
        let cue = if style.sound_id == 42 {
            let base = style.trackable?;
            let variation = draw_style_variation(style, &mut self.style_random);
            trackable_asset(base, style.variations, variation)?
        } else {
            cue
        };
        if sound::play_sound(u32::from(style.sound_id), x, y, self.listener, style.volume)
            .is_none()
        {
            return None;
        }
        let (volume_scale, pitch) = if style.sound_id == 42 {
            (style.volume, pitch_offset.clamp(-1.0, 1.0))
        } else {
            let playing_10 = self.npc_killed_playing(10);
            let (tweak, pitch) = if let Some(pre) = pre_pitched {
                // The call site already drew `Main.rand.Next(-10, 11)`
                // (`LegacySoundPlayer.cs:693`, aiStyle-27's roar at
                // `NPC.cs:25890`): replay the roll, no second draw; the
                // style-10 playing guard (`:686-689`) still applies.
                sound::npc_killed_case4(style.style, playing_10, &mut |_, _| pre)?
            } else {
                sound::npc_killed_case4(style.style, playing_10, &mut |lo, hi| {
                    rng.next_range(lo, hi)
                })?
            };
            (
                style.volume * tweak,
                (pitch + pitch_offset).clamp(-1.0, 1.0),
            )
        };
        // `LegacySoundPlayer.cs:1422` — the call's volumeScale multiplies the
        // instance volume AFTER the case-4 tweak (the Corrupt Whip's ×0.6 tip
        // cue, `Projectile.cs:48572`); the gate above read the unscaled volume.
        let volume_scale = volume_scale * call_volume_scale;
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.record_cue(cue);
        if style.sound_id == 4 {
            // `:690` — the array entry is replaced with no Stop.
            if let Some(sink) = self.emit(cue, x, y, volume_scale, pitch) {
                if let Some(old) = self.npc_killed_slots.insert(style.style as usize, sink) {
                    old.detach();
                }
            }
        } else {
            self.emit_once(cue, x, y, volume_scale, pitch);
        }
        Some(cue)
    }

    /// S1-E-21g — one case-15 boss-roar play (`NPC.cs:20375`/`:22169`/
    /// `:32418`/`:87297`, `PlaySound(15, pos, style)` — the int overload,
    /// NO `GetRandomPitch`). The attenuation gate runs FIRST
    /// (`LegacySoundPlayer.cs:369-436`); case 15 (`:826-842`) draws
    /// NOTHING — the style-4 remap + the `SoundInstanceRoar[num]`
    /// null-or-Stopped guard are the whole decision
    /// ([`crate::sound::roar_case15`]), `:837` sets `Volume = num2 * num18`,
    /// then the shared tail applies `Volume *= volumeScale` and
    /// `Pitch = Clamp(Pitch + pitchOffset, -1, 1)` (`:1421-1422`). The
    /// previous signature hardcoded 1.0 / 0.0 and dropped the yoyo-shot
    /// call's `0.3f` / jitter (`Projectile.cs:37429-37438`). AUDIT-3 c0450.
    pub fn play_roar_scaled(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        // `:369-436` — the attenuation gate reads no `volumeScale`.
        if sound::play_sound(15, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let probe = sound::roar_case15(style, false)?;
        // `:834` — `SoundInstanceRoar[style]`; the surrounding C# `try/catch`
        // (`:363-1420`) swallows an out-of-range index, so an unknown style is
        // a silent null, not a panic.
        if probe.0 >= self.roar_slots.len() {
            return None;
        }
        let playing = self.roar_slots[probe.0]
            .as_ref()
            .is_some_and(|s| !s.empty());
        let (slot, tweak) = sound::roar_case15(style, playing)?;
        let cue = match slot {
            0 => "Roar_0",
            1 => "Roar_1",
            _ => "Roar_2",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:836` — a fresh CreateInstance replaces the (Stopped) slot.
        if let Some(old) = self.roar_slots[slot].take() {
            old.stop();
        }
        // `:837` sets `Volume = num2 * num18` (the style-4 ×0.25 tweak); the
        // shared tail multiplies by `volumeScale` (`:1422`) and clamps
        // `Pitch + pitchOffset` (`:1421`).
        self.roar_slots[slot] = self.emit(
            cue,
            x,
            y,
            tweak * volume_scale,
            pitch_offset.clamp(-1.0, 1.0),
        );
        Some(cue)
    }

    /// S1-E-21g — one case-15 boss-roar play (`NPC.cs:20375`/`:22169`/
    /// `:32418`/`:87297`, `PlaySound(15, pos, style)` — the int overload,
    /// NO `GetRandomPitch`, default volumeScale 1 / pitchOffset 0).
    pub fn play_roar(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
    ) -> Option<&'static str> {
        self.play_roar_scaled(style, x, y, 1.0, 0.0)
    }

    /// S1-E-21g — one case-36 dash-roar play (`LegacySoundPlayer.cs:1320-1336`
    /// + `:1421-1422`; the EoC's `NPC.cs:20500`/`:20694`, `PlaySound(36, pos,
    /// style)` — the int overload): the gate first, case 36 has NO guard and
    /// NO draws — the Style is the slot, `-1` → slot 0 at `Pitch += 0.6`
    /// ([`crate::sound::roar_case36`]), the slot is overwritten outright
    /// (`:1316`), `Volume = num2` (no tweak), then the shared tail applies
    /// `Pitch = Clamp(Pitch + pitchOffset, -1, 1)` and `Volume *= volumeScale`.
    /// AUDIT-3 c0450.
    pub fn play_dash_roar_scaled(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(36, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (slot, pitch) = sound::roar_case36(style);
        // `:1327` — `SoundInstanceRoar[num8]`; the C# `try/catch`
        // (`:363-1420`) turns an out-of-range `Style` into a silent null.
        if slot >= self.roar_slots.len() {
            return None;
        }
        let cue = match slot {
            0 => "Roar_0",
            1 => "Roar_1",
            _ => "Roar_2",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // AUDIT-19 `a19-audio-npc-hit-death-5`: case 36 replaces the array
        // entry WITHOUT a Stop (`LegacySoundPlayer.cs:1327` — the old
        // instance stays in the garbage collector and plays out; the sibling
        // case-4 tail does the same). `stop()` cut the previous dash roar.
        let sink = self.emit(
            cue,
            x,
            y,
            volume_scale,
            (pitch + pitch_offset).clamp(-1.0, 1.0),
        );
        if let Some(old) = std::mem::replace(&mut self.roar_slots[slot], sink) {
            old.detach();
        }
        Some(cue)
    }

    /// S1-E-21g — one case-36 dash-roar play (the EoC's `NPC.cs:20500`/
    /// `:20694`, `PlaySound(36, pos, style)` — the int overload, default
    /// volumeScale 1 / pitchOffset 0).
    pub fn play_dash_roar(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
    ) -> Option<&'static str> {
        self.play_dash_roar_scaled(style, x, y, 1.0, 0.0)
    }

    /// S1-E-21g — one case-27 Pixie wing-hum play (`NPC.cs:24853-24856`,
    /// the type-75 `Next(40) == 0` ambience arm; no ported Pixie kind yet
    /// — the seam is table-complete for the future kind, the E21e duck
    /// precedent). The int overload draws no NextFloat. The gate first;
    /// case 27 (`LegacySoundPlayer.cs:979-996`): a LIVE instance re-applies
    /// `Volume`/`Pan`/`Pitch` in place and returns null — the ONE
    /// `Main.rand.Next(-10, 11) * 0.01` draw is consumed EITHER WAY; a
    /// fresh play stops the old instance (`:987-990`) and draws the same
    /// roll (`:994`). Returns the asset on a fresh play; `None` when the
    /// gate refused or the live-instance branch consumed the draw.
    pub fn play_pixie(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        // `:369-436` — the attenuation gate first; the live branch's
        // `Volume`/`Pan`/`Pitch` write (`:982-984`) needs the gate's `num2`/
        // `num3`, so keep the playback instead of only testing it.
        let playback = sound::play_sound(27, x, y, self.listener, 1.0)?;
        // The pitch draw rides the caller's stream in BOTH branches.
        let pitch = (rng.next_range(-10, 11) as f32 * 0.01).clamp(-1.0, 1.0);
        if let Some(sink) = self.pixie_slot.as_ref().filter(|s| !s.empty()) {
            // `:980-985` — the live instance is re-volumed/re-panned/
            // re-pitched in place and `PlaySound` returns null (no new
            // source). AUDIT-3 c0451: the live `Pan = num3` write
            // (`:983`) reaches the playing source through the shared gains
            // (the liquid-loop shape); volume and pitch live on the sink.
            sink.set_volume(playback.volume);
            if let Some(gains) = &self.pixie_pans {
                let (left, right) = sound::pan_gains(playback.pan);
                gains.store_left(left);
                gains.store_right(right);
            }
            sink.set_speed(2.0f32.powf(pitch));
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Some(old) = self.pixie_slot.take() {
            old.stop();
        }
        // A fresh instance (`:991-995`): raw PCM (no pitch resample), pan
        // baked into the shared live-gain source, volume + pitch on the sink —
        // the same shape the live branch updates above. The helper gets
        // volume 1.0 because the gain lives on the sink so the live branch
        // can replace it without squaring the creation-time attenuation.
        let emitted = self.emit_custom_volume("Pixie", 1.0, playback.pan, 0.0);
        if let Some((sink, gains)) = &emitted {
            sink.set_volume(playback.volume);
            sink.set_speed(2.0f32.powf(pitch));
            self.pixie_pans = Some(gains.clone());
        } else {
            self.pixie_pans = None;
        }
        self.pixie_slot = emitted.map(|(sink, _)| sink);
        Some("Pixie")
    }

    /// W4-d79 — one case-41 Moon Lord crash-cry play
    /// (`LegacySoundPlayer.cs:1380-1386`, `SoundID.MoonLord = 41`
    /// `SoundID.cs:104`). The int overload draws no `GetRandomPitch`
    /// NextFloat. The attenuation gate (`:369-436`) runs FIRST — a muted or
    /// out-of-range play consumes nothing — then ONE `Main.rand.Next(-10, 11)
    /// * 0.01` pitch draw (`:1384`) rides the caller's stream. The case
    /// OVERRIDES the attenuated volume with the player-distance falloff
    /// `1/(1 + |(x,y) - player.position|)` (`:1382` — the cry's own loudness
    /// curve, NOT the camera attenuation), keeps the gate's pan, and
    /// overwrites the `SoundInstanceMoonlordCry` slot WITHOUT a Stop (the
    /// Coins/Chat/MaxMana no-Stop family — the old cry plays out, detach).
    /// The asset is `SoundNpcKilled[10]` (`NPC_Killed_10`, the bank alias).
    /// Orphaned: no `PlaySound(41)` caller exists in the decompile — the seam
    /// is table-complete for the future Moon Lord death wiring (the E21
    /// class, the Pixie precedent). `player_pos` is the local player's
    /// `position` (the C# `Main.player[Main.myPlayer].position`). Returns the
    /// cue; `None` when the gate refused (no draw spent).
    pub fn play_moonlord_cry(
        &mut self,
        x: f32,
        y: f32,
        player_pos: (f32, f32),
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:83-86` — the Vector2 overload truncates to int.
        let (x, y) = (x.trunc(), y.trunc());
        // The attenuation gate first (`LegacySoundPlayer.cs:369-436`) — the
        // positioned walk; the cry's custom volume replaces `num2` AFTER the
        // gate decides audibility.
        let playback = sound::play_sound(41, x, y, self.listener, 1.0)?;
        // `:1384` — the one pitch draw, only past the gate.
        let pitch = (rng.next_range(-10, 11) as f32 * 0.01).clamp(-1.0, 1.0);
        // `:1382` — the player-distance volume override.
        let dx = x - player_pos.0;
        let dy = y - player_pos.1;
        let volume = 1.0 / (1.0 + (dx * dx + dy * dy).sqrt());
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // The custom-volume emit: resample for the pitch, pan from the gate,
        // the cry's own falloff (NOT `prepared.volume`).
        let sink = self.emit_custom_volume("Moonlord_Cry", volume, playback.pan, pitch);
        // `:1381` — the slot overwrites WITHOUT a Stop (detach the old cry).
        if let Some(old) = self.moonlord_cry_slot.take() {
            old.detach();
        }
        self.moonlord_cry_slot = sink.map(|(sink, _gains)| sink);
        Some("Moonlord_Cry")
    }

    /// W4-d79 PITCH SEAL — one case-39 Drip play
    /// (`LegacySoundPlayer.cs:1362-1369`, `SoundID.Drip = 39`
    /// `SoundID.cs:100`). The int overload draws no `GetRandomPitch`
    /// NextFloat. The caller (the gore pool's drip collision,
    /// `Gore.cs:1026`/`:1038`) has ALREADY drawn the style pick — the tile
    /// arm's `Next(2)` is the C# call argument, spent before this gate;
    /// the wet arm passes 2 draw-free. The attenuation gate
    /// (`:369-436`) runs first — case 39 is ambient-scaled
    /// (`DoesSoundScaleWithAmbientVolume`, `:1516`) and EXEMPT from the
    /// POST-SCALE zero-volume refusal (`:433`'s `type != 39` arm — a
    /// quiet-ambient/menu-muted drip still draws its pitch at volume 0;
    /// the TOP `soundVolume == 0` gate `:369` still refuses it draw-free).
    /// Past the gate ONE `Main.rand.Next(-30, 31) * 0.01` pitch draw
    /// (`:1367`) rides the caller's `UpdateGores` stream; the slot
    /// overwrites WITHOUT a Stop (`:1364-1368` — the no-Stop family) at
    /// `num2 * 0.5` volume (`:1365`, the gate's `volume_scale`).
    /// Returns the cue; `None` when the gate refused (no pitch draw).
    pub fn play_drip(
        &mut self,
        x: f32,
        y: f32,
        style: i32,
        rng: &mut dyn FnMut(i32, i32) -> i32,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:83-86` — the Vector2 overload truncates to int.
        let (x, y) = (x.trunc(), y.trunc());
        let cue = match style {
            0 => "Drip_0",
            1 => "Drip_1",
            _ => "Drip_2",
        };
        let playback = sound::play_sound(39, x, y, self.listener, 0.5)?;
        // AUDIT-19 `a19-xref-legacy-npc-4`: case 39 indexes the 3-entry
        // `SoundInstanceDrip` array with the raw `Style`
        // (`LegacySoundPlayer.cs:1362-1368` against the `[3]` at `:14`) — an
        // out-of-range style throws into the surrounding `try/catch`
        // (`:363`/`:1429-1430`) and plays NOTHING, before the pitch draw.
        if !(0..3).contains(&style) {
            return None;
        }
        // `:1367` — the one pitch draw, only past the gate.
        let pitch = (rng(-30, 31) as f32 * 0.01).clamp(-1.0, 1.0);
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:1365` — the 0.5 factor rode the gate's `volume_scale` (the
        // C# `num2 * 0.5f` on the post-gate volume); emit at it directly.
        let sink = self
            .emit_custom_volume(cue, playback.volume, playback.pan, pitch)
            .map(|(sink, _gains)| sink);
        // `:1364-1368` — the slot overwrites WITHOUT a Stop (detach the old).
        let slot = style as usize;
        if let Some(old) = self.drip_slots[slot].take() {
            old.detach();
        }
        self.drip_slots[slot] = sink;
        Some(cue)
    }

    /// The custom-volume emit tail (the case-41 cry's player-distance
    /// falloff, the case-27 pixie live-pan shape): share the cue's decoded PCM
    /// with the pitch as a source-level playback-rate factor, then append one
    /// panned source at the CALLER's volume (bypassing [`Audio::prepare`]'s
    /// attenuation volume). The pan rides a
    /// [`LiquidPanGains`] pair returned next to the sink so a live branch can
    /// re-pan the playing source (`LegacySoundPlayer.cs:983`, AUDIT-3 c0451).
    /// Headless this is a no-op past the cue lookup.
    fn emit_custom_volume(
        &self,
        name: &str,
        volume: f32,
        pan: f32,
        pitch: f32,
    ) -> Option<(rodio::Sink, LiquidPanGains)> {
        let (channels, rate, samples) = self.cues.get(name)?;
        let handle = self.handle.as_ref()?;
        let sink = rodio::Sink::try_new(handle).ok()?;
        let ratio = 2.0f32.powf(pitch.clamp(-1.0, 1.0));
        let (left, right) = sound::pan_gains(pan);
        let gains = LiquidPanGains::new(volume * left, volume * right);
        // A09-0334 — shared PCM refcount clone + source-level playback rate.
        let buf = SharedPcm::new(*channels, *rate, std::sync::Arc::clone(samples)).speed(ratio);
        sink.append(PannedShared {
            inner: buf,
            channels: *channels,
            gains: gains.clone(),
            channel: 0,
            pending: None,
        });
        Some((sink, gains))
    }

    /// S1-E-21g — one `SoundID.ItemN` style play from an NPC AI site
    /// (the caster teleport's Item8 `NPC.cs:20862`/`:20931`/`:21232`,
    /// the Brain's blinks `:32505`/`:32622`, the Spazmatism flamethrower's
    /// Item34 `:27493`): the same façade as wave A
    /// ([`Audio::play_use_sound`]) — the `GetRandomPitch` NextFloat on the
    /// audio-only stream, the attenuation gate, then case 2's one
    /// `Main.rand` pitch draw on the caller's `UpdateNPCs` stream.
    pub fn play_npc_item_cue(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 façade truncates.
        let (x, y) = (x.trunc(), y.trunc());
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.sound_id == 2 && s.style == style_num)?;
        self.play_use_sound(idx as u16, x, y, 0.0, rng)
    }

    /// The aiStyle-86 Item8 cue (`NPC.cs:37671` 472 / `:37731` 521): the
    /// machine already consumed the style-8 pitch roll `Main.rand.Next(-6, 7)`
    /// (`LegacySoundPlayer.cs:632`) at the `SoundEngine.PlaySound` site
    /// (`npc_ai_style86.rs::style86_step`). This façade runs the style's
    /// audio-only `GetRandomPitch` NextFloat and the attenuation gate exactly
    /// like [`Audio::play_npc_item_cue`], then plays the item style with the
    /// pre-rolled pitch — no second `Next(-6, 7)` on the caller's stream.
    pub fn play_npc_item_cue_prepitched(
        &mut self,
        style_num: i32,
        x: f32,
        y: f32,
        pitch_roll: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 façade truncates.
        let (x, y) = (x.trunc(), y.trunc());
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.sound_id == 2 && s.style == style_num)?;
        let style = crate::soundid::SOUND_STYLES.get(idx)?;
        // `SoundEngine.cs:99` — the audio-only GetRandomPitch NextFloat.
        let draw = self.sound_style_random.next_float();
        let pitch_offset = sound::get_random_pitch(style.pitch_variance, draw);
        self.play_item_style(
            idx as u16,
            x,
            y,
            pitch_offset,
            style.volume,
            Some(pitch_roll),
            rng,
        )
    }

    /// W4-g61 wiring — one `Main.TeleportEffect` cue play. The C# sites pass
    /// `SoundID.ItemN` (a `LegacySoundStyle`, `SoundID.cs:426`/`:430`), so
    /// `SoundEngine.PlaySound` resolves the façade (`SoundEngine.cs:93-99`):
    /// the audio-only `GetRandomPitch` NextFloat, the attenuation gate, then
    /// case 2's one `Main.rand` pitch draw on the caller's stream — exactly
    /// [`Audio::play_npc_item_cue`]. The style-5 water column's
    /// `PlaySound(19, .., 0)` (`Main.cs:13621`) is the INT overload
    /// (`SoundEngine.cs:102-108`, no NextFloat) → [`Audio::play_splash_sound`].
    /// `sound_id` 2 → the item-use façade, 19 → the splash. Returns the cue
    /// played; `None` when the gate refused or the style has no row.
    /// KEEP-ONE (g11 research/116 §5 audio note): the g11 dispatcher closure
    /// carries the SAME resolution inline — the merger may hoist it into
    /// this named helper (this shape) with zero behaviour change; one call
    /// path either way, no dup risk. This helper SURVIVES the merge.
    pub fn play_teleport_cue(
        &mut self,
        sound_id: i32,
        style: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        match sound_id {
            2 => self.play_npc_item_cue(style, x, y, rng),
            19 => self.play_splash_sound(style, x, y, rng),
            _ => None,
        }
    }

    /// S1-E-21g — the EoW head's dig rumble (`NPC.cs:52601`,
    /// `SoundID.EOWDiggin` — the `CreateTrackable("eow_dig")` style,
    /// `SoundID.cs:1176`, case 42 `LegacySoundPlayer.cs:1387-1392`): the
    /// façade's NextFloat rides the audio-only stream (variance 0.02),
    /// the gate, then NO gameplay draw — the pinned single variation.
    pub fn play_eow_dig(
        &mut self,
        x: f32,
        y: f32,
    ) -> Option<&'static str> {
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.trackable == Some("eow_dig"))?;
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(42, x, y, self.listener, style.volume).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once("eow_dig", x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some("eow_dig")
    }

    /// W4-f2 closeout (e9b tail union, research/94 §10) — one case-65
    /// Queen Slime idle-moan play (`NPC.cs:46320`, `PlaySound(65,
    /// base.position)` — the int overload, NO `GetRandomPitch` NextFloat).
    /// The attenuation gate first (`LegacySoundPlayer.cs:369-436`), then
    /// case 65 (`:1393-1413`): the 115/116/117 playing guards refuse
    /// BEFORE any draw, `Next(115, 118)` picks the slot, ×0.5 volume, NO
    /// pitch draw. The slot is overwritten (detached, the case creates a
    /// fresh instance `:1408`). Returns the asset played; `None` when the
    /// gate or a playing guard refused.
    pub fn play_queen_slime_moan(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(65, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let voice = crate::ambient_sound::critter_legacy_voice(
            65,
            0,
            &mut |lo, hi| rng.next_range(lo, hi),
            &|slot| self.zombie_playing(slot),
        )?;
        self.play_critter(voice, x, y);
        Some(voice.asset)
    }

    /// Audit 4 p02613 c10648 — the Dolphin (615) surface splash:
    /// `SoundEngine.PlaySound(45, (int)position.X, (int)position.Y)`
    /// (`NPC.cs:23822-23825`, the aiStyle-16 `ai[3] == 60 &&
    /// Main.rand.Next(2) == 0` gate). The int overload, NO
    /// `GetRandomPitch` NextFloat. The attenuation gate first
    /// (`LegacySoundPlayer.cs:369-436`; case 45 is on the ambient-scaling
    /// list, `:1464`), then case 45 (`:1059-1070`): the pinned slot 109
    /// playing guard refuses BEFORE the pitch draw, volume x0.3, ONE
    /// `Main.rand.Next(-10, 11) * 0.01` pitch roll on the caller's stream.
    pub fn play_dolphin_splash(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(45, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let voice = crate::ambient_sound::critter_legacy_voice(
            45,
            0,
            &mut |lo, hi| rng.next_range(lo, hi),
            &|slot| self.zombie_playing(slot),
        )?;
        self.play_critter(voice, x, y);
        Some(voice.asset)
    }

    /// W4-f2 closeout (e9b tail union, research/94 §10) — one
    /// `Sounds/Custom/` NPC trackable play by asset name (the Pal pain/joy
    /// cries `NPC.cs:43471-43489` and the Statue Mimic's scare/jump/laugh
    /// `:44056-44102`; `SoundID.CreateTrackable`, `SoundID.cs:1072-1096 Pals, :1130-1134 Statue Mimic`).
    /// The style façade (`SoundEngine.cs:93-99`) consumes the
    /// `GetRandomPitch` NextFloat on the audio-only stream (the Pal rows
    /// variance 0, the Statue Mimic rows 0.1 — the draw still happens),
    /// then the attenuation gate, then case 42
    /// (`LegacySoundPlayer.cs:1387-1392`): no volume tweak, no gameplay
    /// draw, the style's own volume; the variation is drawn through
    /// `LegacySoundStyle.Style` (`LegacySoundStyle.cs:20-30`, `style_random`,
    /// AUDIT-3 c0441), so the multi-variation laugh plays `{base}_{0..2}`.
    /// `cue` may be the pinned `_0` cue or the bare `CreateTrackable` base
    /// (`AUDIT-3 c0452`).
    /// Returns the asset played; `None` when the name does not resolve to a
    /// loaded trackable or the gate refused.
    pub fn play_npc_trackable(
        &mut self,
        cue: &'static str,
        x: f32,
        y: f32,
    ) -> Option<&'static str> {
        // AUDIT-3 c0452 — producers hand either the pinned `_0` cue
        // (`statuemimic_laugh_0`) or the bare `CreateTrackable` base
        // (`statuemimic_laugh`, `npc_ai_style126.rs:419` =
        // `SoundID.StatueMimicLaugh`, `SoundID.cs:1134`/`NPC.cs:44102`;
        // `dd2_etherian_portal_spawn_enemy`, `npc_ai_style111.rs:530` =
        // `SoundID.DD2_EtherianPortalSpawnEnemy`, `SoundID.cs:988`).
        // Normalize the base, resolve the style row, then the loaded asset
        // name `CreateTrackable` gives it (`SoundID.cs:1218-1228`): the bare
        // base for a single-variation row, `<base>_<variation>` for a
        // multi-variation row (the variation is drawn below).
        let base = cue.strip_suffix("_0").unwrap_or(cue);
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.sound_id == 42 && s.trackable == Some(base))?;
        // AUDIT-3 c0441 — `SoundEngine.cs:99` evaluates `type.Style`
        // (`LegacySoundStyle.cs:20-30`: `Random.Next(_style, _style +
        // Variations)` on `style_random`) before `type.GetRandomPitch()`;
        // the multi-variation row plays `{base}_{variation}`
        // (`TrackableSounds[num]`, `LegacySoundPlayer.cs:1387-1392`).
        let variation = draw_style_variation(style, &mut self.style_random);
        let asset = trackable_asset(base, style.variations, variation)?;
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(42, x, y, self.listener, style.volume).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(asset, x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some(asset)
    }
    /// W4-g15 lane 5 — the Heroicis-set spawn cue
    /// (`ParticleOrchestrator.Spawn_HeroicisSetSpawnSound`,
    /// `ParticleOrchestrator.cs:897-900`: `SoundEngine.PlaySound(SoundID.
    /// RainbowBoulder, (int)PositionInWorld.X, (int)PositionInWorld.Y)`).
    /// `SoundID.RainbowBoulder = CreateTrackable("rainbow_boulder")`
    /// (`SoundID.cs:1066`, one variation, volume 1, variance 0) — case 42
    /// (`LegacySoundPlayer.cs:1387-1392`): the façade's NextFloat rides the
    /// audio-only stream, the gate, then NO gameplay draw. The int overload
    /// truncates the position (`SoundEngine.cs:88-91`).
    pub fn play_rainbow_boulder(&mut self, x: f32, y: f32) -> Option<&'static str> {
        let style = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.trackable == Some("rainbow_boulder"))?;
        let draw = self.sound_style_random.next_float();
        let pitch = sound::get_random_pitch(style.pitch_variance, draw);
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(42, x, y, self.listener, style.volume).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once("rainbow_boulder", x, y, style.volume, pitch.clamp(-1.0, 1.0));
        Some("rainbow_boulder")
    }

    /// S1-E-21 wave B — one tile/wall-placement cue
    /// (`tr_core::edit::place_tile_sound`, the `WorldGen.PlaceTile` tail
    /// switch `WorldGen.cs:60263-60282`; `PlaceObject` `:51441`,
    /// `PlaceThing_Tiles_PlaceIt` `Player.cs:40124` and `PlaceWall` `:75141`
    /// play the plain 0).
    ///
    /// The `SoundID.Item30`/`Item52` arms are style plays — the same façade
    /// as wave A (`SoundEngine.cs:93-99`: the `GetRandomPitch` NextFloat on
    /// the audio-only `sound_style_random`, then case 2's `Main.rand` pitch
    /// roll after the attenuation gate; style 52's ×0.35 volume,
    /// `LegacySoundPlayer.cs:567-569`). The 18/0 arms are the int overload
    /// (`SoundEngine.cs:102-108` — NO `GetRandomPitch` draw): case 18
    /// (`:865-869`) plays `Coins` with no draws and no pitch; case 0
    /// (`:440-452`) draws `Main.rand.Next(3)` for the Dig variation and
    /// `Next(-10, 11) * 0.01` for the pitch — both ride the caller's stream
    /// (placement runs from `Player.ItemCheck`/`PlaceThing` under the
    /// `Main.cs:18034` `UpdatePlayers` swap, the `break_tile` precedent) and
    /// only AFTER the attenuation gate passed (`:369-436` precedes the
    /// switch). Returns the cue played; `None` when the gate refused. The
    /// `SoundInstanceDig` stop/re-create pool is the standing D4 deviation.
    pub fn play_place_sound(
        &mut self,
        (id, style): tr_core::edit::SoundCue,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:83-91` — both overloads truncate the Vector2 before
        // the legacy call (the int overload at `:85`).
        let x = x.trunc();
        let y = y.trunc();
        if id == 2 {
            let idx = crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.sound_id == 2 && s.style == i32::from(style))?;
            return self.play_use_sound(idx as u16, x, y, 0.0, rng);
        }
        if id != 0 && id != 18 {
            return None;
        }
        // The attenuation gate first — the int overload draws nothing before
        // the switch (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(u32::from(id), x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (cue, pitch) = if id == 0 {
            // Case 0 (`:442`/:450): the variation pick + the pitch roll +
            // the Dig slot's Stop/re-create (`:443-447`).
            return Some(self.dig_play(x, y, 1.0, 0.0, rng));
        } else {
            // Case 18 (`:865-869`): Volume/Pan only — no pitch, no draws;
            // the slot is overwritten WITHOUT a Stop (`:866`).
            ("Coins", 0.0f32)
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(cue, x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single(cue, sink);
        Some(cue)
    }

    /// S1-E-21h — the pre-pitched `PlaceTile`/`SlopeTile` int-overload play:
    /// the caller already drew the case-0 `Next(3)` variation and
    /// `Next(-10, 11)` pitch inline on the `UpdateProjectiles` stream
    /// (`LegacySoundPlayer.cs:440-452`). Runs the attenuation gate first and
    /// replays the rolls without a second gameplay draw; id 18 (Coins,
    /// `:865-869`) and id 2 style plays are draw-free here.
    pub fn play_place_sound_prepitched(
        &mut self,
        (id, _style): tr_core::edit::SoundCue,
        x: f32,
        y: f32,
        variation_roll: i32,
        pitch_roll: i32,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(u32::from(id), x, y, self.listener, 1.0).is_none() {
            return None;
        }
        if id == 0 {
            let cue = match variation_roll {
                0 => "Dig_0",
                1 => "Dig_1",
                _ => "Dig_2",
            };
            let pitch = pitch_roll as f32 * 0.01;
            self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let sink = self.emit(cue, x, y, 1.0, pitch.clamp(-1.0, 1.0));
            let idx = variation_roll as usize % 3;
            if let Some(old) = self.dig_slots[idx].take() {
                old.stop();
            }
            self.dig_slots[idx] = sink;
            return Some(cue);
        }
        if id == 18 {
            self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let sink = self.emit("Coins", x, y, 1.0, 0.0);
            self.replace_single("Coins", sink);
            return Some("Coins");
        }
        None
    }

    /// S1-E-21 wave D — one fast-run footstep play
    /// (`Player.SpawnFastRunParticles`, `Player.cs:20214`:
    /// `PlaySound(hermesStepSound.SoundType, (int)position.X,
    /// (int)position.Y, hermesStepSound.SoundStyle)`). The int overload
    /// (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat.
    ///
    /// Type 17 (`SoundID.Run`, the default cue — `Player.cs:36285-36287`):
    /// case 17 (`LegacySoundPlayer.cs:854-864`) stops the previous instance
    /// (the standing D4 deviation), plays `Sounds/Run` and rolls the pitch
    /// `Main.rand.Next(-10, 11) * 0.01` (`:862`) — the draw rides the
    /// caller's stream (`Player.Update` runs under the `Main.cs:18034`
    /// `UpdatePlayers` swap) and only AFTER the attenuation gate passed
    /// (`:369-436` precedes the switch). The style is unused (`-1`).
    ///
    /// Type 2 style 24 (the Moon Lord legs' override, `Player.cs:36297-36301`):
    /// the INT overload's case-2 body — no `GetRandomPitch` NextFloat
    /// (`SoundEngine.cs:99` is the style overload only), just case 2's
    /// `Main.rand` pitch roll after the gate (AUDIT-19
    /// `a19-audio-player-world-1`). Returns the cue played; `None` when the
    /// gate refused or the type is not a footstep family.
    pub fn play_step_sound(
        &mut self,
        (sound_type, style): (u16, i16),
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0447 — `Player.cs:20345` passes `(int)position.X,
        // (int)position.Y` (`SoundEngine.cs:83-91` casts the Vector2), so
        // every arm's gate reads the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound_type == 2 {
            // The Moon Lord legs' Item-24 step — `Player.SpawnFastRunParticles`
            // (`Player.cs:20345`) passes `hermesStepSound.SoundType` (an `int`)
            // plus its `SoundStyle`, so overload resolution picks
            // `SoundEngine.PlaySound(int type, int x, int y, int Style = 1,
            // float volumeScale = 1f, float pitchOffset = 0f)`
            // (`SoundEngine.cs:102-108`) — the int path performs NO
            // `type.GetRandomPitch()` (`:99` is the style overload only).
            // AUDIT-19 `a19-audio-player-world-1`: the case-2 body runs
            // through `play_item_style` with the caller's volumeScale 1, so
            // the façade's extra `sound_style_random` NextFloat is gone.
            let idx = crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.sound_id == 2 && s.style == i32::from(style))?;
            return self.play_item_style(idx as u16, x, y, 0.0, 1.0, None, rng);
        }
        if sound_type != 17 {
            return None;
        }
        // The attenuation gate first — the int overload draws nothing before
        // the switch (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(17, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        // Case 17 (`:862`): the run-step pitch roll.
        let pitch =
            sound::legacy_family_pitch(sound::Family::Run, &mut |lo, hi| rng.next_range(lo, hi));
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:855-859` — the old step is Stop()ed, one voice per Run slot.
        let sink = self.emit("Run", x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single("Run", sink);
        Some("Run")
    }

    /// S1-E-21f — one player-hurt play (`Player.PlayHurtSound`,
    /// `Player.cs:38948-39102`): the legacy id-1 family (voice variant 1,
    /// the default `Player.cs:39089` arm `SoundID.DefaultPlayerHurt`). The local player's cue
    /// is unpositioned (`Player.cs:38951-38954`: `vector = (-1, -1)`), so the C#'s
    /// attenuation walk takes the `x == -1` flag arm — no distance gate,
    /// only the volume-slider checks.
    ///
    /// Case 1 (`LegacySoundPlayer.cs:503-515`): ONE `Main.rand.Next(3)`
    /// variation pick (`:505`) — `Player_Hit_<n>`, NO pitch draw; the
    /// caller's `pitchOffset` (`Utils.Remap(voicePitchOffset, -1, 1, -0.7,
    /// 0.7)`, `Player.cs:39079`) clamps at `:1421`. The int overload
    /// (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat. The
    /// pick rides the `UpdatePlayers` stream (`Player.Hurt` runs under the
    /// `Main.cs:18034` swap) and only AFTER the gate passed. The instance
    /// Stop + re-create (`:506-510`) is the standing D4 deviation.
    /// Returns the cue played; `None` when the gate refused.
    pub fn play_hurt_sound(
        &mut self,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.play_hurt_sound_at(pitch_offset, -1.0, -1.0, rng)
    }

    /// A09-0114 — the positioned case-1 male-hurt play: a peer's
    /// `PlayHurtSound` passes the peer's `Center` (`Player.cs:38904` /
    /// `:38951-38954` swaps to `(-1,-1)` only for `whoAmI == Main.myPlayer`).
    /// Same case-1 body as the local unpositioned play: ONE `Next(3)`
    /// variation pick, NO `GetRandomPitch` draw.
    pub fn play_hurt_sound_at(
        &mut self,
        pitch_offset: f32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(1, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let slot = sound::player_hit_case1(&mut |lo, hi| rng.next_range(lo, hi));
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let cue = match slot {
            0 => "Player_Hit_0",
            1 => "Player_Hit_1",
            _ => "Player_Hit_2",
        };
        let sink = self.emit(cue, x, y, 1.0, pitch_offset.clamp(-1.0, 1.0));
        let idx = slot as usize % 3;
        if let Some(old) = self.player_hit_slots[idx].take() {
            old.stop();
        }
        self.player_hit_slots[idx] = sink;
        Some(cue)
    }

    /// The shared case-20 (female hurt) tail: the attenuation gate
    /// (`LegacySoundPlayer.cs:369-436`), the ONE `Main.rand.Next(3)` slot
    /// pick (`:913` — `Female_Hit_<n>`, Volume/Pan only, NO pitch draw),
    /// the picked `SoundInstanceFemaleHit[slot]` Stop + re-create (`:914-918`),
    /// the caller's `pitchOffset` clamp (`:1421`) and the emit. AUDIT-3 c0443.
    fn female_hit_play(
        &mut self,
        x: f32,
        y: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:85` — the int overload truncates the Vector2.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(20, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let slot = rng.next_range(0, 3);
        let cue = match slot {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(cue, x, y, 1.0, pitch_offset.clamp(-1.0, 1.0));
        // `:914-918` — Stop the picked slot's old instance, then store the
        // fresh one (`SoundInstanceFemaleHit[3]`, `:52`).
        let idx = slot as usize % 3;
        if let Some(old) = self.female_hit_slots[idx].take() {
            old.stop();
        }
        self.female_hit_slots[idx] = sink;
        Some(cue)
    }

    /// `SoundEngine.PlaySound(63 | 64)` — the Journey research cues
    /// (`LegacySoundPlayer.cs:480-502`; `SoundID.Research = 63` /
    /// `ResearchComplete = 64`, `SoundID.cs:148/:150`). The int overload
    /// (`SoundEngine.cs:102-108`) draws no `GetRandomPitch` NextFloat. The
    /// attenuation gate runs first (`:369-436`); case 63 then draws
    /// `Main.rand.Next(1, 4)` (`:482`) and plays `Research_<1..3>`, case 64
    /// plays `Research_0`; both Stop the picked `SoundInstanceResearch[slot]`
    /// old instance, re-create it, and store it (`SoundInstanceResearch[4]`,
    /// `:36`, `:483-501`) with Volume/Pan only (NO pitch draw). AUDIT-3 c0443.
    /// Returns the asset played; `None` when the gate refused or the type is
    /// not 63/64.
    #[allow(dead_code)] // test-only until the cross-file `journey_clicks.rs` caller switches to it
    pub fn play_research_sound(
        &mut self,
        sound_id: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        if !matches!(sound_id, 63 | 64) {
            return None;
        }
        // The C# call sites pass ints (`SoundEngine.cs:102-108`); truncate
        // any fractional position for the attenuation walk.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(sound_id as u32, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let slot = if sound_id == 63 {
            rng.next_range(1, 4) as usize
        } else {
            0
        };
        let cue: &'static str = match slot {
            0 => "Research_0",
            1 => "Research_1",
            2 => "Research_2",
            _ => "Research_3",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(cue, x, y, 1.0, 0.0);
        // `:483-501` — Stop the picked slot's old instance, then store the
        // fresh one (`SoundInstanceResearch[4]`, `:36`).
        if let Some(old) = self.research_slots[slot].take() {
            old.stop();
        }
        self.research_slots[slot] = sink;
        Some(cue)
    }

    /// c3891 — the pre-picked variant of [`Audio::play_research_sound`]: the
    /// Journey research `tick_animation` (`ui/journey.rs:622-675`) already drew
    /// case 63's `Next(1, 4)` pick and carries the cue name `Research_<slot>`;
    /// this runs the case's attenuation gate and the `SoundInstanceResearch
    /// [slot]` Stop + re-create (`LegacySoundPlayer.cs:480-502`, no pitch
    /// draw). `sound_id` 63 (thrum) / 64 (complete) selects the gate's row.
    pub fn play_research_slot(
        &mut self,
        sound_id: i32,
        slot: usize,
        x: f32,
        y: f32,
    ) -> Option<&'static str> {
        if !matches!(sound_id, 63 | 64) {
            return None;
        }
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(sound_id as u32, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let slot = slot % 4;
        let cue: &'static str = match slot {
            0 => "Research_0",
            1 => "Research_1",
            2 => "Research_2",
            _ => "Research_3",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(cue, x, y, 1.0, 0.0);
        // `:483-501` — Stop the picked slot's old instance, then store the
        // fresh one (`SoundInstanceResearch[4]`, `:36`).
        if let Some(old) = self.research_slots[slot].take() {
            old.stop();
        }
        self.research_slots[slot] = sink;
        Some(cue)
    }

    /// W4-g22 — one female-hurt play (the menuMode 2 gender toggle's
    /// male->female preview, `Main.cs:50387-50393` `PlaySound(20)`; the
    /// voice-variant-2 hurt arm `Player.cs:38587` is the same case). The
    /// preview is unpositioned (`PlayVoicePreview` parks the player at
    /// `(-1, -1)`, `UICharacterCreation.cs:1522-1524`), so the attenuation
    /// walk takes the `x == -1` flag arm — no distance gate, only the
    /// volume-slider checks. The merge compose: delegates to W4-e10's
    /// shared case-20 tail (the same one `Next(3)` pick, pitchOffset 0 —
    /// the int overload draws NO `GetRandomPitch` NextFloat).
    pub fn play_female_hit_sound(
        &mut self,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.female_hit_play(-1.0, -1.0, 0.0, rng)
    }

    /// W4-e10 — the female-voice hurt play (`Player.PlayHurtSound`'s
    /// `voiceOverride 2` arm `Player.cs:38587` / the `voiceVariant 2`
    /// default arm `:38707`): case 20, unpositioned for the local player
    /// (`:38572-38575`), the one `Next(3)` draw rides the `UpdatePlayers`
    /// stream after the gate. The int overload draws no `GetRandomPitch`.
    pub fn play_female_hurt_sound(
        &mut self,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.female_hit_play(-1.0, -1.0, pitch_offset, rng)
    }

    /// A09-0114 — the positioned female-voice hurt play (a peer's
    /// `PlayHurtSound`: case 20 at the peer's `Center`).
    pub fn play_female_hurt_sound_at(
        &mut self,
        pitch_offset: f32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.female_hit_play(x, y, pitch_offset, rng)
    }

    /// W4-e10 — one player-voice STYLE play (`Player.PlayHurtSound`'s
    /// `SoundID.*` arms `Player.cs:38590-38648`/`:38686`/`:38696` and
    /// `PlayDeathSound`'s `:38724-38736`): the wave-A façade
    /// (`SoundEngine.cs:93-99` — the `GetRandomPitch` NextFloat on the
    /// audio-only stream, the gate, then case 2 for the id-2 rows
    /// (BellHurt) or case 42 for the trackables — the pinned first
    /// variation, no gameplay draw). `pitch_offset` is the C# call's
    /// offset (the DST world arm and the default-voice arm pass the
    /// remapped `voicePitchOffset`; the override arms pass 0).
    pub fn play_voice_style(
        &mut self,
        style_name: &str,
        x: f32,
        y: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == style_name)?;
        self.play_use_sound(idx as u16, x, y, pitch_offset, rng)
    }

    /// W4-e10 — one player-hurt NPC-family play (`Player.PlayHurtSound`'s
    /// mount/armor arms, `Player.cs:39034`/`:39039`/`:39044`/`:39054`/
    /// `:39060`/`:39070`: `PlaySound(3|4, vector, style)` — the
    /// int overload, NO `GetRandomPitch`). Case 3 (`LegacySoundPlayer.cs:
    /// 646-672`): the 20..54/55/56 ×0.5 volume arms (the Basilisk's 47 and
    /// the Goat/Slime's 4), the ONE `Next(-10, 11) * 0.01` pitch draw
    /// (`:670`) on the `UpdatePlayers` stream after the gate, the slot
    /// Stop + re-create (`:663-667`).
    pub fn play_hurt_npc_int(
        &mut self,
        sound_id: u16,
        style_num: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:83-86` — the Vector2 overload truncates to int.
        let (x, y) = (x.trunc(), y.trunc());
        let cue = match (sound_id, style_num) {
            (3, 2) => "NPC_Hit_2",
            (3, 5) => "NPC_Hit_5",
            (3, 6) => "NPC_Hit_6",
            (3, 47) => "NPC_Hit_47",
            (4, 4) => "NPC_Killed_4",
            _ => return None,
        };
        let style = npc_sound_style(cue, if sound_id == 3 { "NPC_Hit_" } else { "NPC_Killed_" }, sound_id as u8)?;
        if sound_id == 3 {
            self.npc_hit_play(cue, style, 0.0, 1.0, x, y, None, rng)
        } else {
            self.npc_death_play(cue, style, 0.0, 1.0, x, y, rng, None)
        }
    }

    /// S1-E-21f — the player-death play (`Player.PlayDeathSound`,
    /// `Player.cs:38715-38746`: the default arm `PlaySound(5,
    /// base.position)` `:38745` — the TOP-LEFT position, not the centre).
    /// Case 5 (`LegacySoundPlayer.cs:696-705`): Volume/Pan only — NO
    /// draws, no pitch. The int overload draws no `GetRandomPitch`. The
    /// `SoundInstancePlayerKilled` Stop + re-create (`:697-701`) is the
    /// standing D4 deviation. Returns the cue; `None` when the gate
    /// refused.
    pub fn play_death_sound(&mut self, x: f32, y: f32) -> Option<&'static str> {
        // AUDIT-3 c0447 — `Player.cs:39100`/`:39124` passes `position`
        // (the Vector2 overload casts `(int)position.X/Y`,
        // `SoundEngine.cs:83-86`), so the gate reads the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(5, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:697-701` — the old death voice is Stop()ed, then re-created.
        let sink = self.emit("Player_Killed", x, y, 1.0, 0.0);
        self.replace_single("Player_Killed", sink);
        Some("Player_Killed")
    }

    /// S1-E-21f — one extra-jump play (the `Player.cs:20793-21004` chain's
    /// eight `PlaySound(16, (int)position.X, (int)position.Y)` sites:
    /// Sandstorm `:20793`, Blizzard `:20803`, Sail `:20815`, Unicorn
    /// `:20871`, WallOfFleshGoat `:20899`, Basilisk `:20927`, Santank
    /// `:20957`, Cloud `:21004`). The int overload (`SoundEngine.cs:102-108`)
    /// draws NO `GetRandomPitch` NextFloat.
    ///
    /// Case 16 (`LegacySoundPlayer.cs:843-853`): ONE
    /// `Main.rand.Next(-10, 11) * 0.01` pitch draw (`:851`) on the
    /// `UpdatePlayers` stream (`Player.Update`'s `Main.cs:18034` swap),
    /// only AFTER the attenuation gate passed. The
    /// `SoundInstanceDoubleJump` Stop + re-create is the standing D4
    /// deviation. Returns the cue; `None` when the gate refused.
    pub fn play_double_jump_sound(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-19 `a19-audio-player-world-2`: the C# site passes
        // `(int)position.X/(int)position.Y` (`Player.cs:20953`), so the gate
        // must read the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(16, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let pitch = sound::legacy_family_pitch(sound::Family::DoubleJump, &mut |lo, hi| {
            rng.next_range(lo, hi)
        });
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:844-848` — the old jump voice is Stop()ed, then re-created.
        let sink = self.emit("Double_Jump", x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single("Double_Jump", sink);
        Some("Double_Jump")
    }

    /// S1-E-21f — one splash play (the player entry/exit sites,
    /// `Player.cs:27806`/`:27819`/`:27832`/`:27846` + the `:27900-27940`
    /// exit twins: `PlaySound(19, (int)position.X, (int)position.Y[, Style])`
    /// — water style 0, honey/lava the default style 1, shimmer styles
    /// 2 (entry) / 3 (exit)). The int overload draws NO `GetRandomPitch`.
    ///
    /// Case 19 (`LegacySoundPlayer.cs:871-910`): the
    /// `SoundInstanceSplash[style]` playing guard (`:872-874`) refuses
    /// BEFORE any draw. Three volume/pitch arms (`:877-889`): styles 2/3 cut
    /// x0.75 and roll ONE `Next(-10, 11) * 0.01` pitch; styles 4/5 cut x0.75
    /// AGAIN and roll `Next(-20, 1) * 0.01`; every other style rolls
    /// `Next(-10, 11) * 0.01` on the `UpdatePlayers` stream, after the
    /// attenuation gate. (AUDIT-19 `a19-xref-legacy-world-4` — the old doc
    /// claimed one `Next(-10, 11)` for every style; `sound::splash_case19` was
    /// already correct.) The slot is overwritten
    /// (detached, the case creates a fresh instance `:876`). Returns the
    /// cue played; `None` when the gate or the playing guard refused.
    pub fn play_splash_sound(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        if !(0..6).contains(&style) {
            return None;
        }
        // AUDIT-19 `a19-audio-player-world-2`: the C# call sites cast the
        // position to ints before the walk (`Player.cs:28026`/`:28094`/
        // `:28120`), so the distance/pan must read the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(19, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let playing = self.splash_slots[style as usize]
            .as_ref()
            .is_some_and(|s| !s.empty());
        let (tweak, pitch) =
            sound::splash_case19(style, playing, &mut |lo, hi| rng.next_range(lo, hi))?;
        // AUDIT-19 `a19-xref-engine-2` / AUDIT-4 c3935-c3937: the 4/5
        // cross-slot suppression (`LegacySoundPlayer.cs:892-909`) gates the
        // RETURNED instance on the partner slot (`9 - style`: style 4 checks
        // slot 5, style 5 checks slot 4); the pitch draw above already ran,
        // but nothing plays and no slot is re-created (the same early-return
        // model as the liquid-change shimmer arm).
        if (style == 4 || style == 5)
            && self.splash_slots[(9 - style) as usize]
                .as_ref()
                .is_some_and(|s| !s.empty())
        {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let cue = match style {
            0 => "Splash_0",
            1 => "Splash_1",
            2 => "Splash_2",
            3 => "Splash_3",
            4 => "Splash_4",
            _ => "Splash_5",
        };
        // `:876` — the array entry is replaced; the old instance was
        // refused by the guard, so nothing to detach in practice.
        let sink = self.emit(cue, x, y, tweak, pitch.clamp(-1.0, 1.0));
        if let Some(old) = self.splash_slots[style as usize].take() {
            old.detach();
        }
        self.splash_slots[style as usize] = sink;
        Some(cue)
    }

    /// S1-E-21f — one pickup chime (`Player.GetItem`'s four fill sites,
    /// `Player.cs:39444`/`:39491`/`:39534`/`:39559`:
    /// `PlaySound(newItem.IsACoin ? 38 : 7)` — UNPOSITIONED, the flag arm).
    /// The int overload draws NO `GetRandomPitch` NextFloat.
    ///
    /// Case 7 (`LegacySoundPlayer.cs:717-727`): ONE `Next(-10, 11) * 0.01`
    /// pitch (`:725`). Case 38 (`:1337-1350`): `Main.starGame` cuts ×0.15,
    /// then TWO draws — `Next(5)` slot, `Next(-40, 41) * 0.002` pitch. The
    /// draws ride the caller's stream: the world-drop pickup runs inside
    /// `Player.GrabItems` → `Player.PickupItem` under the `Main.cs:18034`
    /// `UpdatePlayers` swap; the chest/inventory transfers run from the
    /// click handlers OUTSIDE every swap (the bare-`Main.rand` stand-in,
    /// the wave-C net-strike precedent). Both run only AFTER the gate
    /// passed. The Grab/Coin instance overwrites are the standing D4
    /// deviation. Returns the cue played; `None` when the gate refused.
    pub fn play_pickup_sound(
        &mut self,
        is_coin: bool,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let id = if is_coin { 38 } else { 7 };
        // The unpositioned gate first (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(id, -1.0, -1.0, self.listener, 1.0).is_none() {
            return None;
        }
        let (cue, tweak, pitch, coin_slot) = if is_coin {
            // Case 38 — `Main.starGame` (the Everything seed,
            // `SeedFlags::ZENITH`) cuts the volume ×0.15; read from the
            // per-frame Audio mirror (AUDIT-4 c3938-c3940).
            let (slot, tweak, pitch) =
                sound::coin_pickup_case38(self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
            let cue = match slot {
                0 => "Coin_0",
                1 => "Coin_1",
                2 => "Coin_2",
                3 => "Coin_3",
                _ => "Coin_4",
            };
            (cue, tweak, pitch, Some(slot as usize % 5))
        } else {
            let pitch =
                sound::legacy_family_pitch(sound::Family::Grab, &mut |lo, hi| rng.next_range(lo, hi));
            ("Grab", 1.0, pitch, None)
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(cue, -1.0, -1.0, tweak, pitch.clamp(-1.0, 1.0));
        if let Some(idx) = coin_slot {
            // `:1344` — the coin slot is overwritten WITHOUT a Stop.
            if let Some(old) = self.coin_slots[idx].take() {
                old.detach();
            }
            self.coin_slots[idx] = sink;
        } else {
            // `:718-722` — the Grab voice is Stop()ed, then re-created.
            self.replace_single(cue, sink);
        }
        Some(cue)
    }

    /// S1-P-i43 — the chest eat-animation chime (`Chest.UpdateChestFrames`,
    /// `Chest.cs:3664`: `PlaySound(7, new Vector2(chest.x * 16 + 16,
    /// chest.y * 16 + 16))` at `eatingAnimationTime == 9 && frame == 1`) —
    /// POSITIONED case 7: the attenuation gate first, then the same
    /// `Next(-10, 11) * 0.01` pitch draw as [`Audio::play_pickup_sound`].
    /// The `Main.cs:18090` call site sits outside every SwapRandom block, so
    /// the caller passes the bare-`Main.rand` stand-in (`rngs.global()`, the
    /// Lead's faithful-cue decision). Dormant until the eat timer's producer
    /// (`AskForChestToEatItem`) lands. Returns the cue played; `None` when
    /// the gate refused (no draw spent).
    pub fn play_chest_eat_sound(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.play_grab_sound(x, y, rng)
    }

    // W4-f49's `play_grab_sound_at` twin RETIRED at the batch-L merge (the
    // S1/RT2 row-3 keep-one): d79's `play_grab_sound` (below) is the ONE
    // positioned/unpositioned case-7 façade — the faithful `:718-722`
    // Stop-then-recreate on the SoundInstanceGrab slot. Both former `_at`
    // call sites (this chest-eat delegate + the nebula pickup arm in
    // `world_sim/items.rs`) re-point onto it; the bodies were identical
    // (gate → ONE Next(-10,11) pitch → replace_single), so the rewire is
    // behaviour-neutral.

    /// S1-E-21f — the revenge pickup's coin ping (`NPC.moneyPing`,
    /// `NPC.cs:91316-91318`: `PlaySound(38, pos)` at the DROP's top-left
    /// position — positioned, unlike the inventory chime). Same case-38
    /// draws as [`Audio::play_pickup_sound`]; the caller passes the
    /// `UpdateItems` stream (`WorldItem.UpdateItem` runs under the
    /// `Main.cs:18059` swap). The dust burst (`:90068-90072`) is a visual
    /// seam. Returns the cue played; `None` when the gate refused.
    pub fn play_coin_ping(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0447 — `NPC.cs:91318` (`moneyPing(Vector2 pos)`) routes
        // through the Vector2 overload, which casts `(int)position.X/Y`
        // (`SoundEngine.cs:83-86`); truncate before the gate.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(38, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (slot, tweak, pitch) =
            sound::coin_pickup_case38(self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
        let cue = match slot {
            0 => "Coin_0",
            1 => "Coin_1",
            2 => "Coin_2",
            3 => "Coin_3",
            _ => "Coin_4",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:1344` — the coin slot is overwritten WITHOUT a Stop.
        let sink = self.emit(cue, x, y, tweak, pitch.clamp(-1.0, 1.0));
        let idx = slot as usize % 5;
        if let Some(old) = self.coin_slots[idx].take() {
            old.detach();
        }
        self.coin_slots[idx] = sink;
        Some(cue)
    }

    /// W4-g23 — the star-game hit's sound pair (`Main.cs:64884-64885`, the
    /// `DrawStar` falling-star arm): `SoundEngine.PlaySound(38)` THEN
    /// `SoundEngine.PlaySound(37)`, both UNPOSITIONED, both on the bare
    /// `Main.rand` (the sky draw pass runs outside every `SwapRandom`
    /// block). Case 38 (`LegacySoundPlayer.cs:1348-1361`): `Main.starGame`
    /// cuts ×0.15, `Next(5)` slot then `Next(-40,41)*0.002` pitch. Case 37
    /// (`:1337-1347`): `Next(57,59)` slot (`SoundItem[57..58]`), ×0.15 while
    /// starGame, `Next(-40,41)*0.01` pitch — its OWN arm, NOT the case-2
    /// family. Both gate on audibility BEFORE drawing (`:369` —
    /// `soundVolume == 0` returns null for type > 35), so a silent hit
    /// draws NOTHING; the shared gate is exact for the unpositioned pair
    /// (both ids sit outside 30..=35 and neither is ambient-scaled).
    ///
    /// **Wired** from `render::sky::draw_stars_in_background`'s falling-star
    /// hit arm (`Main.cs:64874-64886`): the hit reflects the star, bumps
    /// `StarField::stars_hit`, then calls this on the `Main.rand` stream
    /// (`frame/draw.rs` threads the global RNG). The exact four-draw order is
    /// pinned by [`crate::main_sounds_batch3::star_hit_sound_pair`] and the
    /// witnesses. Returns the two cue names in play order; `None` when
    /// silent (no draw spent).
    pub fn play_star_hit_pair(
        &mut self,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<(&'static str, &'static str)> {
        let (c38, c37) = crate::main_sounds_batch3::star_hit_sound_pair(
            self.listener.sound_volume,
            &mut |lo, hi| rng.next_range(lo, hi),
        )?;
        let (slot38, tweak38, pitch38) = c38;
        let coin = match slot38 {
            0 => "Coin_0",
            1 => "Coin_1",
            2 => "Coin_2",
            3 => "Coin_3",
            _ => "Coin_4",
        };
        // `:64884` — case 38 first, the ×0.15 starGame cut and the ±0.08
        // pitch window (`Next(-40,41)*0.002`).
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(coin, -1.0, -1.0, tweak38, pitch38.clamp(-1.0, 1.0));
        let (slot37, tweak37, pitch37) = c37;
        let item = if slot37 == 57 { "Item_57" } else { "Item_58" };
        // `:63169` — case 37 second, the wider ±0.40 window (`*0.01`).
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(item, -1.0, -1.0, tweak37, pitch37.clamp(-1.0, 1.0));
        Some((coin, item))
    }

    /// S1-E-21f — the drowning gasp (`Player.CheckDrowning`'s breath-zero
    /// arm, `Player.cs:23255-23258`: `PlaySound(23)` — UNPOSITIONED).
    /// Case 23 (`LegacySoundPlayer.cs:947-956`): Volume/Pan only — NO
    /// draws, no pitch; the int overload draws no `GetRandomPitch`. The
    /// `SoundInstanceDrown` Stop + re-create is the standing D4
    /// deviation. Returns the cue; `None` when the gate refused.
    pub fn play_drown_sound(&mut self) -> Option<&'static str> {
        if sound::play_sound(23, -1.0, -1.0, self.listener, 1.0).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:948-952` — the old gasp is Stop()ed, then re-created.
        let sink = self.emit("Drown", -1.0, -1.0, 1.0, 0.0);
        self.replace_single("Drown", sink);
        Some("Drown")
    }

    /// W4-e10 — the full-mana chime (`Player.cs:19552`'s full-bar regen
    /// trigger and `EmitMaxManaEffect` `:49800`: `PlaySound(25)` —
    /// UNPOSITIONED). Case 25 (`LegacySoundPlayer.cs:963-968`):
    /// Volume/Pan only — NO draws, no pitch; the int overload draws no
    /// `GetRandomPitch`. The `SoundInstanceMaxMana` overwrite (no Stop) is
    /// modelled through the single-slot pool's `false` Stop flag. Returns
    /// the cue; `None` when the gate refused.
    pub fn play_max_mana_sound(&mut self) -> Option<&'static str> {
        if sound::play_sound(25, -1.0, -1.0, self.listener, 1.0).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `LegacySoundPlayer.cs:963-968` — case 25 assigns
        // `SoundInstanceMaxMana` WITHOUT a Stop (the old chime plays out);
        // the single-slot pool models that as the `false` Stop flag.
        let sink = self.emit("MaxMana", -1.0, -1.0, 1.0, 0.0);
        self.replace_single("MaxMana", sink);
        Some("MaxMana")
    }

    /// S1-E-21h — one projectile-family cue play: the AI arms' first-tick
    /// latches (`AI_001`'s `:55209-55365` chain, the aiStyle-8/27/28/50
    /// gates), the boomerang whoosh (`AI_003` `:38868-38891`), the Magic
    /// Missile hum (`AI_009` `:43361-43367`), the Light's Bane slash
    /// (`AI_188` `:42231-42239`) and the bomb blast
    /// (`Kill_Bombs_DoUsualKillCode` `:78331`/:78386). The id-2 sites are
    /// `SoundID.ItemN` style plays — the same façade as wave A
    /// (`SoundEngine.cs:93-99`: the `GetRandomPitch` NextFloat on the
    /// audio-only `sound_style_random`, then the attenuation gate
    /// `LegacySoundPlayer.cs:369-436`, then case 2's `Main.rand` pitch
    /// roll). The gameplay draw rides the caller's stream — the pool pass
    /// drains the queue under the `Main.cs:18055` `UpdateProjectiles`
    /// swap. `pitch_offset` is the C# call's third argument (the ported
    /// sites all pass none; the 301 Stacked Discs' −0.33 arm is deferred).
    /// Returns the cue played; `None` when the gate refused or the style
    /// is not a legacy id-2 row or a landed id-42 trackable (the unported
    /// trackable families ride their own façades — deferred, ANALYSIS
    /// S1-E-21h). W4-d21 fold 2: the id-42 arm routes the landed
    /// projectile trackables ([`PROJ_CUSTOM_CUES`]) through the case-42
    /// path (`play_use_sound`, the digtoise joy `Projectile.cs:38517`).
    /// roll). S1-E-21h d76 adds the whip tip's id-3/4 NPC-family cues
    /// (`AI_165_Whip` `:47720`/`:47724`) — the case-3/4 façades. The
    /// gameplay draw rides the caller's stream — the pool pass drains the
    /// queue under the `Main.cs:18055` `UpdateProjectiles` swap.
    /// `pitch_offset` is the C# call's third argument (the ported sites all
    /// pass none; the 301 Stacked Discs' −0.33 arm is deferred).
    /// `volume_scale` is the C# call's fourth argument (`SoundEngine.cs:99`
    /// `volumeScale`): `1.0` for every default-volume site; the Corrupt Whip's
    /// ×0.6 tip cue (`:47720`) and the Lights Bane slash's `0.15 * ai[0]`
    /// (`:42237`) carry their scale here (S1-E-21h d76 DOC-SWEEP — the
    /// post-gate `instance.Volume *= volumeScale`, `LegacySoundPlayer.cs:1422`).
    /// Returns the cue played; `None` when the gate refused or the family is
    /// unported (the case-42 trackables ride their own façades — deferred,
    /// ANALYSIS).
    pub fn play_proj_sound(
        &mut self,
        (id, style): (u16, i32),
        x: f32,
        y: f32,
        pitch_offset: f32,
        volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0447 — the C# sites pass `position`/`Center` through the
        // Vector2 overloads, which cast `(int)position.X/Y`
        // (`SoundEngine.cs:83-91`; `Projectile.cs:48572`/`:47783`), so the
        // gate and every routed tail read the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if id == 42 {
            // The trackable case (`LegacySoundPlayer.cs:1376-1381`): the
            // style resolves through the generated rows, but only the
            // landed projectile cues play — the rest stay the documented
            // skip (their machines are unported).
            let idx = crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.sound_id == 42 && s.style == style)?;
            let s = &crate::soundid::SOUND_STYLES[idx];
            let base = s.trackable?;
            // The curated `_0` name is the landed-family key; the variation
            // itself is drawn in `play_use_sound` -> `play_item_style`
            // (`LegacySoundStyle.cs:20-30`, AUDIT-3 c0441).
            let cue = if s.variations == 1 {
                base.to_string()
            } else {
                format!("{base}_0")
            };
            // Only the landed trackable bank plays (the rest stay the
            // documented skip — their machines are unported). The drain's
            // id-42 styles span the projectile-only rows (`pal_digtoise_joy`)
            // and the item-use bank rows the same styles resolve
            // (`sonar_potion` 311, `rainbow_boulder` 274), so the gate is
            // the union — the same set `sound_type` reports as id 42.
            if !(PROJ_CUSTOM_CUES.contains(&cue.as_str())
                || ITEM_CUSTOM_CUES.contains(&cue.as_str())
                || all_trackable_cue(&cue).is_some())
            {
                return None;
            }
            // AUDIT-3 c0453 — `SoundEngine.cs:99` folds the caller's
            // `volumeScale` into `type.Volume * volumeScale` for every style,
            // case 42 included: the trackable has no case tweak, but the
            // scale still multiplies at the shared tail
            // (`LegacySoundPlayer.cs:1422`). The old `play_use_sound` call
            // pinned the scale to 1.0.
            return self.play_use_sound_scaled(idx as u16, x, y, pitch_offset, volume_scale, rng);
        }
        // S1-E-21h d76 - the whip tip's NPC-family cues (`AI_165_Whip`
        // `Projectile.cs:47720`/`:47724`): the Crimson Whip's NPCHit9 (id 3)
        // and the Corrupt Whip's NPCDeath1 (id 4) ride their own case-3/4
        // façades, resolved through the same `npc_sound_style` helper the
        // wave-C/G plays use. The Corrupt Whip's ×0.6 volumeScale rides
        // `volume_scale` (the DOC-SWEEP port — the case-4 tail applies it
        // post-tweak, `LegacySoundPlayer.cs:1422`).
        if id == 3 || id == 4 {
            let (prefix, sid) = if id == 3 { ("NPC_Hit_", 3) } else { ("NPC_Killed_", 4) };
            let cue = format!("{prefix}{style}");
            let style_def = npc_sound_style(&cue, prefix, sid)?;
            // `SoundEngine.cs:99` — the GetRandomPitch NextFloat rides the
            // audio-only stream (variance 0 on every NPCHitN/NPCDeathN row,
            // the draw still happens), then the case gate + pitch roll.
            let draw = self.sound_style_random.next_float();
            let offset = pitch_offset + sound::get_random_pitch(style_def.pitch_variance, draw);
            let name = SFX_CUES.iter().map(|(n, _)| *n).find(|n| *n == cue)?;
            return if id == 3 {
                self.npc_hit_play(name, style_def, offset, volume_scale, x, y, None, rng)
            } else {
                self.npc_death_play(name, style_def, offset, volume_scale, x, y, rng, None)
            };

        }
        self.play_proj_sound_scaled((id, style), x, y, pitch_offset, volume_scale, rng)
    }

    /// R-L9-1 — `LegacySoundPlayer` case 66 (`LegacySoundPlayer.cs:1187-1206`):
    /// `num = Main.rand.Next(121, 124)` picks one of the three `Zombie_121..123`
    /// moan slots; a playing instance in ANY of the three slots cancels the
    /// play (the guard reads all three, then plays the picked one); the
    /// instance volume is the attenuated `num2 * 0.45`, and the pitch is
    /// `Main.rand.Next(-15, 16) * 0.01`. The int overload draws no
    /// `GetRandomPitch`; the attenuation walk gates everything first.
    pub fn play_zombie_case66(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-3 c0447 — `Projectile.cs:47783` passes
        // `(int)position.X, (int)position.Y` (`SoundEngine.cs:83-86`), so
        // the gate reads the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate (`LegacySoundPlayer.cs:369-436`) runs before the
        // case's draws; a muted/out-of-range play consumes nothing.
        if sound::play_sound(66, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let slot = rng.next_range(121, 124) as usize;
        if self.zombie_playing(121)
            || self.zombie_playing(122)
            || self.zombie_playing(123)
        {
            return None;
        }
        let cue = match slot {
            121 => "Zombie_121",
            122 => "Zombie_122",
            _ => "Zombie_123",
        };
        let pitch = rng.next_range(-15, 16) as f32 * 0.01;
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // c4059/c4060 — `emit` is the side-channel sink (headless returns
        // `None` without an output device): an accepted play still resolves
        // its cue (`LegacySoundPlayer.cs:1426` returns the fresh instance),
        // and the slot is stored only when the device produced a sink.
        if let Some(sink) = self.emit(cue, x, y, 0.45, pitch) {
            if let Some(old) = self.zombie_slots.insert(slot, sink) {
                old.detach();
            }
        }
        Some(cue)
    }

    /// `MessageBuffer.cs:4240-4252` — the `132 PlayLegacySound` client play.
    /// `def` is `SoundID.SoundByIndex[key]`; `style`/`volume`/`pitch` are the
    /// optional overrides (`None` = the style's own field). C# clamps a wire
    /// volume to 0..1 and a wire pitch to -1..1 and otherwise uses
    /// `legacySoundStyle.Volume` / `GetRandomPitch()`; this mirrors that and
    /// then plays the resolved bank asset at the attenuated volume. R-L7-4.
    pub fn play_net_legacy_sound(
        &mut self,
        def: &crate::soundid::SoundStyleDef,
        x: f32,
        y: f32,
        style: Option<i32>,
        volume: Option<f32>,
        pitch: Option<f32>,
    ) -> Option<&'static str> {
        // `MessageBuffer.cs:4250` — a wire style overrides the getter; without
        // one the C# reads `legacySoundStyle.Style`, whose `Variations != 1`
        // arm draws `Random.Next(_style, _style + Variations)` on the style's
        // own static stream (`LegacySoundStyle.cs:20-30`). AUDIT-19
        // `a19-audio-core-10`: the port used the raw `def.style`, pinning the
        // first variant. The getter precedes the `GetRandomPitch` read in the
        // C#'s argument order, so the variation draw comes first here.
        let style = match style {
            Some(s) => s,
            None if def.variations != 1 => self
                .style_random
                .next_range(def.style, def.style + def.variations as i32),
            None => def.style,
        };
        let volume = volume.unwrap_or(def.volume).clamp(0.0, 1.0);
        let pitch = match pitch {
            Some(p) => p.clamp(-1.0, 1.0),
            None => {
                let draw = self.sound_style_random.next_float();
                sound::get_random_pitch(def.pitch_variance, draw)
            }
        };
        let x = x.trunc();
        let y = y.trunc();
        let cue = net_sound_cue(def, style)?;
        // The attenuation gate first (it is pure, so `emit` re-running it is
        // idempotent); a refused play must not look successful.
        if sound::play_sound(u32::from(def.sound_id), x, y, self.listener, volume)
            .is_none()
        {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(cue, x, y, volume, pitch);
        Some(cue)
    }

    /// AUDIT-19 `a19-audio-core-2` / `a19-audio-proj-tracked-3` — the
    /// `LegacySoundPlayer.PlaySound(type, x, y, Style, volumeScale,
    /// pitchOffset)`-faithful peer of [`Self::play_net_legacy_sound`].
    /// `MessageBuffer.cs:4250` feeds the wire style/volume/pitch straight into
    /// the legacy player, so the whole `switch (type)` runs: case 2's style-1
    /// 18/19 remap, the per-style volume tweaks (`LegacySoundPlayer.cs:517-536`
    /// /`:552-579`/`:624-627`) and its ONE `Main.rand` pitch draw
    /// (`:631-633`); case 3's 20..54 x0.5 arm + `Next(-10, 11)`
    /// (`:647-661`); case 4's `:673-695` (`:693`). Those draws ride the
    /// caller's stream — the reader runs outside every `SwapRandom` block, so
    /// the bare-`Main.rand` stand-in is the peer's `rng`.
    ///
    /// The overrides follow the `132` reader (`MessageBuffer.cs:4246-4250`): a
    /// supplied `pitch` is the wire value (no `GetRandomPitch`), a missing one
    /// is the style's own roll on the audio-only stream; the volume is either
    /// the wire clamp or the style's `Volume`, i.e. the `volumeScale` the C#
    /// hands the legacy player (applied at `:1422`, after the case tweaks).
    ///
    /// WIRED (AUDIT-19 `a19-audio-core-2`): the `132` reader in
    /// `crates/tr-app/src/app/netglue.rs` (`S2c::PlayLegacySound`) calls this
    /// peer with `self.rngs.global()` (the bare `Main.rand` stand-in), so the
    /// case-2/3/4 remap, tweaks and pitch draws run exactly as in
    /// `LegacySoundPlayer`. The draw-free [`Self::play_net_legacy_sound`] is
    /// kept for the tools/tests that must not consume gameplay RNG.
    pub fn play_net_legacy_sound_with_rng(
        &mut self,
        def: &crate::soundid::SoundStyleDef,
        x: f32,
        y: f32,
        style: Option<i32>,
        volume: Option<f32>,
        pitch: Option<f32>,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let style = match style {
            Some(s) => s,
            None if def.variations != 1 => self
                .style_random
                .next_range(def.style, def.style + def.variations as i32),
            None => def.style,
        };
        let volume = volume.unwrap_or(def.volume).clamp(0.0, 1.0);
        let pitch = match pitch {
            Some(p) => p.clamp(-1.0, 1.0),
            None => {
                let draw = self.sound_style_random.next_float();
                sound::get_random_pitch(def.pitch_variance, draw)
            }
        };
        // `SoundEngine.cs:88-91` — the position is truncated before the walk.
        let x = x.trunc();
        let y = y.trunc();
        match def.sound_id {
            // Case 2 — the shared item-use body (`:517-644`): the remap, the
            // tweaks, the one pitch draw and the instance pool.
            2 => {
                if let Some(idx) = crate::soundid::SOUND_STYLES
                    .iter()
                    .position(|s| s.sound_id == 2 && s.style == style)
                {
                    return self.play_item_style(idx as u16, x, y, pitch, volume, None, rng);
                }
            }
            // Case 3 — the shared hit tail (`:646-672`). `npc_hit_play` bakes
            // the style's own `Volume` into the case gain (the style facade's
            // shape); the net path hands the raw `volumeScale` instead, so the
            // factor is divided back out and `volume` stays the only one.
            3 => {
                // `SoundInstanceNpcHit` is the 59-slot pool (`:14`/`:42`); a
                // wire style beyond it would be an out-of-range index in the
                // C# `try/catch` — fall through to the structural resolve.
                if (0..self.npc_hit_slots.len() as i32).contains(&style) {
                    if let Some(sdef) = crate::soundid::SOUND_STYLES
                        .iter()
                        .find(|s| s.sound_id == 3 && s.style == style)
                    {
                        let cue = net_sound_cue(def, style)?;
                        let scale = if sdef.volume > 0.0 {
                            volume / sdef.volume
                        } else {
                            0.0
                        };
                        return self.npc_hit_play(cue, sdef, pitch, scale, x, y, None, rng);
                    }
                }
            }
            // Case 4 — the shared death tail (`:673-695`), same factor remark.
            4 => {
                if let Some(sdef) = crate::soundid::SOUND_STYLES
                    .iter()
                    .find(|s| s.sound_id == 4 && s.style == style)
                {
                    let cue = net_sound_cue(def, style)?;
                    let scale = if sdef.volume > 0.0 {
                        volume / sdef.volume
                    } else {
                        0.0
                    };
                    return self.npc_death_play(cue, sdef, pitch, scale, x, y, rng, None);
                }
            }
            // AUDIT-3 c0442 — case 1 (`:503-515`): the `Main.rand.Next(3)`
            // pick of `Player_Hit_0..2` and the `SoundInstancePlayerHit`
            // Stop + re-create, drawn on the passed stream AFTER the gate
            // (the same body as [`Audio::play_hurt_sound`]). A wire style
            // is unused by the case.
            1 => {
                if sound::play_sound(1, x, y, self.listener, volume).is_none() {
                    return None;
                }
                let slot = rng.next_range(0, 3);
                let cue = match slot {
                    0 => "Player_Hit_0",
                    1 => "Player_Hit_1",
                    _ => "Player_Hit_2",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit(cue, x, y, volume, pitch);
                let idx = slot as usize % 3;
                if let Some(old) = self.player_hit_slots[idx].take() {
                    old.stop();
                }
                self.player_hit_slots[idx] = sink;
                return Some(cue);
            }
            // AUDIT-3 c0442/c0443 — case 20 (`:911-923`): the `Main.rand.Next(3)`
            // pick of `Female_Hit_0..2` after the gate, Stop-old + store in the
            // `SoundInstanceFemaleHit[3]` slot pool (`:52`, `:914-918`).
            20 => {
                if sound::play_sound(20, x, y, self.listener, volume).is_none() {
                    return None;
                }
                let slot = rng.next_range(0, 3);
                let cue = match slot {
                    0 => "Female_Hit_0",
                    1 => "Female_Hit_1",
                    _ => "Female_Hit_2",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit(cue, x, y, volume, pitch);
                let idx = slot as usize % 3;
                if let Some(old) = self.female_hit_slots[idx].take() {
                    old.stop();
                }
                self.female_hit_slots[idx] = sink;
                return Some(cue);
            }
            // AUDIT-3 c0454 — the remaining `LegacySoundPlayer` switch
            // families (`LegacySoundPlayer.cs:438` full switch): route the
            // 132 plays through their per-case bodies instead of the
            // structural single-row fallback, with the shared tail's
            // `volumeScale` (`:1422`) and `pitchOffset` (`:1421`).
            // Case 0 (`:440-452`): gate first, then `Next(3)` + slot Stop +
            // `Next(-10, 11)` pitch.
            0 => {
                if sound::play_sound(0, x, y, self.listener, volume).is_none() {
                    return None;
                }
                return Some(self.dig_play(x, y, volume, pitch, rng));
            }
            // Case 6 (`:706-716`): gate, one `Next(-30, 31)` pitch, Grass slot.
            6 => return self.grass_play(x, y, volume, pitch, rng),
            // Case 13 (`:783-792`): no draws, Shatter slot Stop + re-create.
            13 => return self.shatter_play(x, y, volume, pitch),
            // Case 21 (`:924-936`): gate, one `Next(3)` Tink slot pick.
            21 => return self.tink_play(x, y, volume, pitch, rng),
            // Case 37 (`:1337-1347`): gate, `Next(57, 59)` slot,
            // `Style * 0.05` and `Next(-40, 41)` pitch.
            37 => return self.case37_play(style, x, y, volume, pitch, rng),
            // AUDIT-4 c3952/c3953 — the rest of the `LegacySoundPlayer`
            // switch routed through the landed per-case bodies. Each arm
            // gates with the attenuation walk first (`:369-436`), then runs
            // the case's draws/guards and applies the shared tail's
            // `pitchOffset` (`:1421`) and `volumeScale` (`:1422`).
            // Case 5 (`:696-705`): Player_Killed, no draws, Stop + re-create.
            5 => {
                if sound::play_sound(5, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit("Player_Killed", x, y, volume, pitch.clamp(-1.0, 1.0));
                self.replace_single("Player_Killed", sink);
                return Some("Player_Killed");
            }
            // Case 7 (`:717-727`): Next(-10,11) pitch, Grab Stop + re-create.
            7 => {
                if sound::play_sound(7, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let cp = rng.next_range(-10, 11) as f32 * 0.01;
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit("Grab", x, y, volume, (cp + pitch).clamp(-1.0, 1.0));
                self.replace_single("Grab", sink);
                return Some("Grab");
            }
            // Cases 8/9 (`:728-749`): Next(-20,21) pitch, door slot.
            8 | 9 => {
                if sound::play_sound(u32::from(def.sound_id), x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let cp = rng.next_range(-20, 21) as f32 * 0.01;
                let cue = if def.sound_id == 8 { "Door_Opened" } else { "Door_Closed" };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit(cue, x, y, volume, (cp + pitch).clamp(-1.0, 1.0));
                self.replace_single(cue, sink);
                return Some(cue);
            }
            // Cases 10/11/12/18/22/23/24/25/40 (`:750-782`, `:865-870`,
            // `:937-968`, `:1370-1379`): draw-free single-voice slots; case 12
            // keeps its focus gate (`:771`).
            id @ (10 | 11 | 12 | 18 | 22 | 23 | 24 | 25 | 40) => {
                let cue = match id {
                    10 => "Menu_Open",
                    11 => "Menu_Close",
                    12 => "Menu_Tick",
                    18 => "Coins",
                    22 => "Unlock",
                    23 => "Drown",
                    24 => "Chat",
                    25 => "MaxMana",
                    _ => "Camera",
                };
                if id == 12 && self.listener.quiet_ambient_sounds {
                    return None;
                }
                if sound::play_sound(u32::from(id), x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit(cue, x, y, volume, pitch.clamp(-1.0, 1.0));
                self.replace_single(cue, sink);
                return Some(cue);
            }
            // Case 15 (`:826-842`): the shared roar façade (no draws).
            15 => return self.play_roar_scaled(style, x, y, volume, pitch),
            // Case 16 (`:843-853`): Next(-10,11) pitch, Double_Jump slot.
            16 => {
                if sound::play_sound(16, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let cp = rng.next_range(-10, 11) as f32 * 0.01;
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink =
                    self.emit("Double_Jump", x, y, volume, (cp + pitch).clamp(-1.0, 1.0));
                self.replace_single("Double_Jump", sink);
                return Some("Double_Jump");
            }
            // Case 17 (`:854-864`): Next(-10,11) pitch, Run slot.
            17 => {
                if sound::play_sound(17, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let cp = rng.next_range(-10, 11) as f32 * 0.01;
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit("Run", x, y, volume, (cp + pitch).clamp(-1.0, 1.0));
                self.replace_single("Run", sink);
                return Some("Run");
            }
            // Case 19 (`:871-910`): the style-keyed Splash pool.
            19 => {
                if !(0..6).contains(&style) {
                    return None;
                }
                if sound::play_sound(19, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let playing = self.splash_slots[style as usize]
                    .as_ref()
                    .is_some_and(|s| !s.empty());
                let (tweak, cp) =
                    sound::splash_case19(style, playing, &mut |lo, hi| rng.next_range(lo, hi))?;
                if (style == 4 || style == 5)
                    && self.splash_slots[(9 - style) as usize]
                        .as_ref()
                        .is_some_and(|s| !s.empty())
                {
                    return None;
                }
                let cue = match style {
                    0 => "Splash_0",
                    1 => "Splash_1",
                    2 => "Splash_2",
                    3 => "Splash_3",
                    4 => "Splash_4",
                    _ => "Splash_5",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink =
                    self.emit(cue, x, y, tweak * volume, (cp + pitch).clamp(-1.0, 1.0));
                if let Some(old) = self.splash_slots[style as usize].take() {
                    old.detach();
                }
                self.splash_slots[style as usize] = sink;
                return Some(cue);
            }
            // Case 27 (`:979-996`): Pixie live-instance redraw vs fresh slot.
            27 => {
                let playback = sound::play_sound(27, x, y, self.listener, 1.0)?;
                let cp = (rng.next_range(-10, 11) as f32 * 0.01).clamp(-1.0, 1.0);
                if let Some(sink) = self.pixie_slot.as_ref().filter(|s| !s.empty()) {
                    sink.set_volume(playback.volume);
                    if let Some(gains) = &self.pixie_pans {
                        let (left, right) = sound::pan_gains(playback.pan);
                        gains.store_left(left);
                        gains.store_right(right);
                    }
                    sink.set_speed(2.0f32.powf(cp));
                    return None;
                }
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if let Some(old) = self.pixie_slot.take() {
                    old.stop();
                }
                let final_pitch = (cp + pitch).clamp(-1.0, 1.0);
                let emitted = self.emit_custom_volume("Pixie", 1.0, playback.pan, 0.0);
                if let Some((sink, gains)) = &emitted {
                    sink.set_volume((playback.volume * volume).clamp(0.0, 1.0));
                    sink.set_speed(2.0f32.powf(final_pitch));
                    self.pixie_pans = Some(gains.clone());
                } else {
                    self.pixie_pans = None;
                }
                self.pixie_slot = emitted.map(|(sink, _)| sink);
                return Some("Pixie");
            }
            // Case 28 (`:997-1007`): SoundMech[style] (Style 0 is the only
            // entry in the 1-slot bank), live guard, Next(-10,11) pitch.
            28 => {
                if style != 0 {
                    return None;
                }
                if sound::play_sound(28, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let playing_0 = self.mech_slots[0].as_ref().is_some_and(|s| !s.empty());
                let cp = sound::mech_case28(playing_0, &mut |lo, hi| rng.next_range(lo, hi))?;
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let old = self.mech_slots[0].take();
                self.mech_slots[0] =
                    self.emit("Mech_0", x, y, volume, (cp + pitch).clamp(-1.0, 1.0));
                if let Some(old) = old {
                    old.detach();
                }
                return Some("Mech_0");
            }
            // Cases 14/26/29/30/31/32/33/44/45/46/65/67/68/69
            // (`:793-824`, `:969-978`, `:1008-1229`, `:1393-1413`): the
            // zombie-bank critter voices.
            id @ (14 | 26 | 29 | 30 | 31 | 32 | 33 | 44 | 45 | 46 | 65 | 67 | 68 | 69) => {
                if sound::play_sound(u32::from(id), x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let voice = crate::ambient_sound::critter_legacy_voice(
                    u32::from(id),
                    style as u32,
                    &mut |lo, hi| rng.next_range(lo, hi),
                    &|slot| self.zombie_playing(slot),
                )?;
                return self.net_critter_voice(voice, x, y, volume, pitch);
            }
            // Case 36 (`:1320-1335`): the dash roar (Style is the slot).
            36 => return self.play_dash_roar_scaled(style, x, y, volume, pitch),
            // Case 38 (`:1348-1361`): slot Next(5), pitch Next(-40,41)*0.002,
            // starGame x0.15, overwrite without a Stop.
            38 => {
                if sound::play_sound(38, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let (slot, tweak, cp) =
                    sound::coin_pickup_case38(self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
                let cue = match slot {
                    0 => "Coin_0",
                    1 => "Coin_1",
                    2 => "Coin_2",
                    3 => "Coin_3",
                    _ => "Coin_4",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink =
                    self.emit(cue, x, y, tweak * volume, (cp + pitch).clamp(-1.0, 1.0));
                let idx = slot as usize % 5;
                if let Some(old) = self.coin_slots[idx].take() {
                    old.detach();
                }
                self.coin_slots[idx] = sink;
                return Some(cue);
            }
            // Case 39 (`:1362-1369`): Drip[style], x0.5, Next(-30,31) pitch.
            39 => {
                if sound::play_sound(39, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                if !(0..3).contains(&style) {
                    return None;
                }
                let cp = rng.next_range(-30, 31) as f32 * 0.01;
                let cue = match style {
                    0 => "Drip_0",
                    1 => "Drip_1",
                    _ => "Drip_2",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink =
                    self.emit(cue, x, y, 0.5 * volume, (cp + pitch).clamp(-1.0, 1.0));
                let idx = style as usize;
                if let Some(old) = self.drip_slots[idx].take() {
                    old.detach();
                }
                self.drip_slots[idx] = sink;
                return Some(cue);
            }
            // Cases 63/64 (`:480-502`): Research[Next(1,4)] / Research_0.
            63 | 64 => {
                if sound::play_sound(u32::from(def.sound_id), x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let slot = if def.sound_id == 63 {
                    rng.next_range(1, 4) as usize
                } else {
                    0
                };
                let cue = match slot {
                    0 => "Research_0",
                    1 => "Research_1",
                    2 => "Research_2",
                    _ => "Research_3",
                };
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let sink = self.emit(cue, x, y, volume, pitch.clamp(-1.0, 1.0));
                if let Some(old) = self.research_slots[slot].take() {
                    old.stop();
                }
                self.research_slots[slot] = sink;
                return Some(cue);
            }
            // Case 66 (`:1187-1206`): the three-slot zombie moan pool.
            66 => {
                if sound::play_sound(66, x, y, self.listener, 1.0).is_none() {
                    return None;
                }
                let slot = rng.next_range(121, 124) as usize;
                if self.zombie_playing(121)
                    || self.zombie_playing(122)
                    || self.zombie_playing(123)
                {
                    return None;
                }
                let cue = match slot {
                    121 => "Zombie_121",
                    122 => "Zombie_122",
                    _ => "Zombie_123",
                };
                let cp = rng.next_range(-15, 16) as f32 * 0.01;
                self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if let Some(sink) = self.emit(cue, x, y, 0.45 * volume, (cp + pitch).clamp(-1.0, 1.0))
                {
                    if let Some(old) = self.zombie_slots.insert(slot, sink) {
                        old.detach();
                    }
                }
                return Some(cue);
            }
            _ => {}
        }
        // The remaining families (43, 34/35, 41, 42's trackable resolve and
        // the unported item-bank ids): the structural resolve, unchanged from
        // the draw-free peer. Case 42 itself has no case draws/tweak, so the
        // style-resolved trackable cue is exact.
        let cue = net_sound_cue(def, style)?;
        if sound::play_sound(u32::from(def.sound_id), x, y, self.listener, volume).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.emit_once(cue, x, y, volume, pitch);
        Some(cue)
    }

    /// AUDIT-4 c3952/c3953 — the scaled/pitched peer of [`Audio::play_critter`]
    /// for the 132 `PlayLegacySound` path: the case multiplier rides
    /// `volume_scale` and the case pitch rides `pitch_offset`
    /// (`LegacySoundPlayer.cs:1421-1422`).
    fn net_critter_voice(
        &mut self,
        voice: crate::ambient_sound::CritterVoice,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
    ) -> Option<&'static str> {
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(prepared) = self.prepare_typed(
            voice.asset,
            voice.legacy_type,
            x,
            y,
            voice.volume_mult * volume_scale,
            (voice.pitch + pitch_offset).clamp(-1.0, 1.0),
        ) else {
            return Some(voice.asset);
        };
        let Some(handle) = &self.handle else {
            return Some(voice.asset);
        };
        let Ok(sink) = rodio::Sink::try_new(handle) else {
            return Some(voice.asset);
        };
        let (left, right) = sound::pan_gains(prepared.pan);
        let buf = SharedPcm::new(
            prepared.channels,
            prepared.rate,
            prepared.samples,
        )
        .speed(prepared.speed);
        sink.append(Panned {
            inner: buf,
            channels: prepared.channels,
            left: prepared.volume * left,
            right: prepared.volume * right,
            channel: 0,
            pending: None,
        });
        if let Some(old) = self.zombie_slots.insert(voice.slot, sink) {
            old.detach();
        }
        Some(voice.asset)
    }

    /// S1-E-21h d77 — the `volumeScale`-carrying peer of
    /// [`Audio::play_proj_sound`]: the queue's sixth term. The DD2 Goblin
    /// Bomb's `Kill()` cue (`Projectile.cs:71906`) plays
    /// `SoundID.DD2_GoblinBomb = new LegacySoundStyle(2, 14).WithVolume(0.5f)`
    /// (`SoundID.cs:840`) — the SAME case-2 style-14 asset as `Item14`,
    /// with `volume_scale = 0.5`. The int ids 0/13/4/29 and (3,29)/(42,274)
    /// route before the case-2 fallthrough.
    pub fn play_proj_sound_scaled(
        &mut self,
        (id, style): (u16, i32),
        x: f32,
        y: f32,
        pitch_offset: f32,
        volume_scale: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // DEPRECATED-BY-UNION (S1-E-21h f1 RETIRE): the id-0/13/4 match
        // below — d77's drain routes 0/13/6/4/29 BEFORE this call
        // (`world_sim/projectiles.rs:468-485`, unchanged at the moved tip
        // `5f10560b2`), so at merge this match DROPS (at scale 1.0 both
        // shapes play identically). The `(3, 29)` / `(42, 274)` routes
        // BELOW the match are f1-UNIQUE (d77's drain has no id-3/id-42
        // arm — re-grepped at `5f10560b2`) — FOLD them into d77c (either
        // drain-side or here, the part-7 fold companions).
        // S1-E-21h f1 — the `Kill()` tail's int-overload families ride the
        // same queue: id 0 (the Dig thud, `PlaySound(0, pos)` — the int
        // overload's default Style 1 is unused by case 0), id 13 (the
        // Shatter, `PlaySound(13, pos)`) and id 4 (the NPCDeath style plays,
        // `PlaySound(4, pos, style)`). Each delegates to its landed façade —
        // attenuation BEFORE the case draws, the gameplay draws on the
        // caller's (`UpdateProjectiles`) stream. The int overload draws NO
        // `GetRandomPitch` NextFloat (`SoundEngine.cs:102-108`) and every
        // f1 int site passes the stock scale 1 — `volume_scale` is unused
        // on these arms.
        match id {
            0 => return self.play_place_sound((0, 0), x, y, rng),
            13 => return self.play_wall_break_sound((13, 0), x, y, rng),
            4 => return self.play_npc_death_int(style, x, y, rng),
            _ => {}
        }
        // S1-E-21h f1 final phase — the queue's extended int/trackable
        // routes (the second owed wave): id 3 style 29 (the 1054
        // SpiderBoulder's `PlaySound(SoundID.NPCHit29, x, y)`,
        // `Projectile.cs:74867` — the STYLE overload, so the
        // `GetRandomPitch` NextFloat is consumed on the audio-only stream;
        // case 3's ×0.5 arm + one pitch draw) and id 42 style 274 (the 1047
        // RainbowBoulder's `PlaySound(SoundID.RainbowBoulder, base.Center)`,
        // `:71194` — the one-variation trackable, case 42, NO gameplay
        // draw). Both rows ride d3's pushed tip; the cues are inert until
        // the merge.
        if id == 3 && style == 29 {
            // AUDIT-19 `a19-audio-npc-hit-death-4` / `a19-xref-legacy-npc-1`:
            // `SoundID.NPCHit29` is a `LegacySoundStyle` field
            // (`SoundID.cs:218`), so the call binds
            // `PlaySound(LegacySoundStyle, int, int)` (`SoundEngine.cs:93-99`)
            // — one `SoundStyle._random.NextFloat()` per call
            // (`SoundStyle.cs:40-43`, drawn even at variance 0). The `_int`
            // helper draws nothing, so this row rides the style façade (the
            // drain's own `play_npc_hit_sound("NPC_Hit_29", ..)` peer).
            return self.play_npc_hit_sound("NPC_Hit_29", x, y, rng);
        }
        if id == 42 && style == 274 {
            return self.play_npc_hit_sound("rainbow_boulder", x, y, rng);
        }
        // R-L9-1 — case 66 (the three-slot zombie moan pool); the int overload
        // carries no style, the case picks the slot itself.
        if id == 66 {
            return self.play_zombie_case66(x, y, rng);
        }
        if id != 2 {
            return None;
        }
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.sound_id == 2 && s.style == style)?;
        self.play_use_sound_scaled(idx as u16, x, y, pitch_offset, volume_scale, rng)
    }

    /// c17529 — the pre-pitched projectile cue: an id-2 `SoundID.ItemN` style
    /// whose case-2 default pitch roll `Main.rand.Next(-6, 7)`
    /// (`LegacySoundPlayer.cs:632`) was ALREADY drawn inline at the queue
    /// site on the `UpdateProjectiles` stream (the C# sound-before-dust
    /// order, `Projectile.cs:57598-57606` / `:57041-57050`, and the
    /// `latch_ai1` plays). Runs the same style façade as
    /// [`Self::play_proj_sound_scaled`] — the audio-only `GetRandomPitch`
    /// NextFloat and the attenuation gate run here, the item style takes the
    /// pre-rolled pitch — and consumes NOTHING on `rng`.
    pub fn play_proj_sound_prepitched(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        pitch_offset: f32,
        volume_scale: f32,
        pitch_roll: i32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // `SoundEngine.cs:88-91` — the Vector2 style façade truncates.
        let (x, y) = (x.trunc(), y.trunc());
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.sound_id == 2 && s.style == style)?;
        let style_def = crate::soundid::SOUND_STYLES.get(idx)?;
        // `SoundEngine.cs:99` — the audio-only GetRandomPitch NextFloat; the
        // attenuation gate and the playing guard run inside `play_item_style`.
        let draw = self.sound_style_random.next_float();
        let offset = pitch_offset + sound::get_random_pitch(style_def.pitch_variance, draw);
        self.play_item_style(
            idx as u16,
            x,
            y,
            offset,
            style_def.volume * volume_scale,
            Some(pitch_roll),
            rng,
        )
    }

    /// The case-37 play (`LegacySoundPlayer.cs:1337-1347`): the caller passed
    /// the attenuation gate; `Next(57, 59)` picks `Item_57`/`Item_58`
    /// (`:1339`), the `Style * 0.05` volume tweak (`:1340`, non-starGame arm)
    /// and the `Next(-40, 41) * 0.01` pitch (`:1344`) ride the caller's
    /// stream; the fresh instance lands in `SoundInstanceItem[slot]` WITHOUT
    /// a Stop (`:1341`), the tail applies `Pitch = Clamp(pitch + pitchOffset,
    /// -1, 1)` and `Volume *= volumeScale` (`:1421-1422`). AUDIT-3 c0454 (the
    /// net-132 case-37 route through this scaled peer; the mount/star arms
    /// pass scale 1 / offset 0).
    fn case37_play(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        if sound::play_sound(37, x, y, self.listener, volume_scale).is_none() {
            return None;
        }
        let (slot, tweak, pitch) =
            sound::meowcart_case37(style, self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
        let cue = if slot == 57 { "Item_57" } else { "Item_58" };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(
            cue,
            x,
            y,
            tweak * volume_scale,
            (pitch + pitch_offset).clamp(-1.0, 1.0),
        );
        // `:1341` — `SoundInstanceItem[num6] = ...CreateInstance()` without a
        // Stop: the old occupant plays out (GC-tracked at `:1424`, detach).
        if let Some(old) = self.item_slots.remove(&(slot as usize)) {
            old.detach();
        }
        if let Some(sink) = sink {
            self.item_slots.insert(slot as usize, sink);
        }
        Some(cue)
    }

    /// S1-E-21h d75 part 4 — one star-chime play (the 502 Meowmere's
    /// bounce cue, `Projectile.cs:18209`: `PlaySound(37, (int)X, (int)Y,
    /// 5 + (int)ai[0])` — the INT overload, NO GetRandomPitch draw).
    /// Case 37 (`LegacySoundPlayer.cs:1337-1347`): the `Next(57, 59)`
    /// slot pick FIRST, the `Style * 0.05` volume scale (or the ×0.15
    /// `Main.starGame` arm when `self.star_game` is set — AUDIT-4
    /// c3940), then the ONE `Next(-40, 41) * 0.01` pitch — both on
    /// the caller's `UpdateProjectiles` stream, attenuation gate first.
    /// Returns the cue; `None` when the gate refused.
    pub fn play_star_chime(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3959-c3965 — `Projectile.cs:18225` casts `(int)X, (int)Y`
        // before the int overload, so the gate and emit read truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(37, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (slot, tweak, pitch) =
            sound::star_chime_case37(style, self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
        let cue = if slot == 57 { "Item_57" } else { "Item_58" };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // AUDIT-4 c3966 — `LegacySoundPlayer.cs:1341` stores the fresh instance
        // in the shared `SoundInstanceItem[57/58]` slot without a Stop.
        let sink = self.emit(cue, x, y, tweak, pitch.clamp(-1.0, 1.0));
        if let Some(old) = self.item_slots.remove(&(slot as usize)) {
            old.detach();
        }
        if let Some(sink) = sink {
            self.item_slots.insert(slot as usize, sink);
        }
        Some(cue)
    }

    /// S1-E-21h d75 part 4 — one FoxparksFlame play (the 1106's per-life
    /// flame cue, `Projectile.cs:42058`:
    /// `SoundEngine.PlaySound(SoundID.FoxparksFlame, base.Center)`). The
    /// NAMED style (`SoundID.cs:1098`: `new LegacySoundStyle(2, 34)
    /// .WithVolume(0.15f)`) — NOT the plain `Item34` row the `(2, 34)`
    /// tuple resolves to (volume 1.0), so the façade pins the row BY NAME
    /// (the `play_chillet_sound` precedent). The style overload's
    /// `GetRandomPitch` NextFloat rides the audio-only stream (variance 0 —
    /// the draw still happens), the attenuation gate precedes case 2's
    /// one gameplay pitch draw on the caller's `UpdateProjectiles` stream.
    /// Returns the cue; `None` when the gate refused.
    pub fn play_foxparks_flame(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "FoxparksFlame")?;
        self.play_use_sound(idx as u16, x, y, 0.0, rng)
    }

    /// S1-E-21h d75 part 2 — one Shatter play with a volume scale (the
    /// Crystal Shard's first-tick cue, `Projectile.cs:26219`:
    /// `PlaySound(13, x, y, 0, 0.35f)` — the int overload, NO `GetRandomPitch`
    /// draw). Case 13 (`LegacySoundPlayer.cs:783-792`): the previous
    /// instance's Stop (through the single-slot pool), a fresh instance at
    /// `num2 * volumeScale` — NO pitch, NO draws. The attenuation gate runs
    /// first (`:369-436`); the play runs on the `UpdateProjectiles` stream's
    /// drain but draws nothing from it. Returns the cue; `None` when the
    /// gate refused.
    pub fn play_shatter_sound(
        &mut self,
        x: f32,
        y: f32,
        volume_scale: f32,
    ) -> Option<&'static str> {
        self.shatter_play(x, y, volume_scale, 0.0)
    }

    /// The case-13 Shatter play (`LegacySoundPlayer.cs:783-792`): the caller
    /// passed the attenuation gate; NO draws and NO case pitch — the shared
    /// tail's `Pitch = Clamp(0 + pitchOffset, -1, 1)` (`:1421`) and
    /// `Volume *= volumeScale` (`:1422`) ride the emit. AUDIT-3 c0454 (the
    /// net-132 case-13 route reuses this scaled peer).
    fn shatter_play(
        &mut self,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
    ) -> Option<&'static str> {
        // AUDIT-4 c3960/c3962 — `Projectile.cs:26219` casts `(int)position.X/Y`
        // before the int overload; truncate before the gate.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(13, x, y, self.listener, volume_scale).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `LegacySoundPlayer.cs:784-791` — case 13 Stop()s the previous
        // shatter instance, then re-creates it: route through the single-slot
        // pool instead of a fire-and-forget source (the D4 closure).
        let sink = self.emit(
            "Shatter",
            x,
            y,
            volume_scale,
            pitch_offset.clamp(-1.0, 1.0),
        );
        self.replace_single("Shatter", sink);
        Some("Shatter")
    }

    /// The case-6 Grass play (`LegacySoundPlayer.cs:706-716`): the caller
    /// passed the attenuation gate; one `Next(-30, 31) * 0.01` pitch (`:714`)
    /// plus the caller's `pitchOffset` (`:1421`), the `SoundInstanceGrass`
    /// Stop + re-create (`:707-711`) and the `volumeScale` gain (`:1422`).
    /// AUDIT-3 c0454 (the net-132 case-6 route reuses this scaled peer).
    fn grass_play(
        &mut self,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3960 — C# truncates the Vector2 at the call sites; the
        // gate reads the truncated pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(6, x, y, self.listener, volume_scale).is_none() {
            return None;
        }
        // Case 6 (`:714`): the grass pitch roll.
        let pitch = sound::legacy_family_pitch(sound::Family::Grass, &mut |lo, hi| {
            rng.next_range(lo, hi)
        });
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:707-711` — the old grass voice is Stop()ed, re-created.
        let sink = self.emit(
            "Grass",
            x,
            y,
            volume_scale,
            (pitch + pitch_offset).clamp(-1.0, 1.0),
        );
        self.replace_single("Grass", sink);
        Some("Grass")
    }

    /// c18583 — the aiStyle-43/227 Grass play with case 6's pitch roll
    /// (`LegacySoundPlayer.cs:714`, `Main.rand.Next(-30, 31) * 0.01f`)
    /// already consumed inline at the `PlaySound` site (`Projectile.cs:28197`
    /// precedes the 8× dust burst): the attenuation gate first, then the
    /// pre-rolled pitch, drawing nothing more on the stream.
    pub fn play_grass_prepitched(
        &mut self,
        x: f32,
        y: f32,
        pitch_roll: i32,
    ) -> Option<&'static str> {
        // AUDIT-4 c3968 — the int overload receives `(int)position.X/Y`.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(6, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let pitch = pitch_roll as f32 * 0.01;
        let sink = self.emit("Grass", x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single("Grass", sink);
        Some("Grass")
    }

    /// S1-E-21i — one wall-break cue (`tr_core::edit::kill_wall_sound`, the
    /// `WorldGen.KillWall_PlaySounds` table `WorldGen.cs:61024-61036`,
    /// played from `KillWall` `:60385` BEFORE the dust and the drop).
    ///
    /// All four arms are the int overload (`SoundEngine.cs:102-108` — NO
    /// `GetRandomPitch` draw) except the NPCHit25 style arm:
    /// - 13 (Shatter, `LegacySoundPlayer.cs:783-792`): no draws, no pitch.
    /// - 6 (Grass, `:706-716`): one `Main.rand.Next(-30, 31) * 0.01` (`:714`).
    /// - 3 style 25 (`SoundID.NPCHit25`, `SoundID.cs:210`): wave C's style
    ///   façade — the audio-only `GetRandomPitch` NextFloat, the ×0.5 volume
    ///   arm and the one `Next(-10, 11)` pitch draw (`:670`).
    /// - 0 (Dig, `:440-452`): wave B's case-0 path — the `Next(3)` variation
    ///   pick + the `Next(-10, 11) * 0.01` pitch.
    ///
    /// The gameplay draws ride the caller's stream (the hammer break runs
    /// in `Player.PickWall` `Player.cs:45949` under the `Main.cs:18034`
    /// `UpdatePlayers` swap; the explosion walk `Projectile.cs:78745` under
    /// `:18055` `UpdateProjectiles`; the net replay `MessageBuffer.cs:1177`
    /// on the bare stream) and only AFTER the attenuation gate passed
    /// (`:369-436` precedes the switch). Returns the cue played; `None`
    /// when the gate refused. The instance stop/re-create pools are the
    /// standing D4 deviation.
    pub fn play_wall_break_sound(
        &mut self,
        (id, style): tr_core::edit::SoundCue,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3960 — the C# overloads cast `(int)position.X/Y`; truncate
        // before the routed case gates.
        let x = x.trunc();
        let y = y.trunc();
        match id {
            // Case 13 (`:783-792`): gate first, no draws, the scaled peer.
            13 => self.shatter_play(x, y, 1.0, 0.0),
            // Case 6 (`:706-716`): gate first, the grass pitch roll.
            6 => self.grass_play(x, y, 1.0, 0.0, rng),
            // The NPCHit25 style arm — wave C's case-3 façade.
            3 if style == 25 => self.play_npc_hit_sound("NPC_Hit_25", x, y, rng),
            // The default Dig arm — wave B's case-0 path.
            0 => self.play_place_sound((0, 1), x, y, rng),
            _ => None,
        }
    }

    /// W4-c14 - one Meowcart play (`Mount.MeowcartLandingSound`
    /// `Mount.cs:664-667`: `PlaySound(37, x, y, 5)`; `MeowcartBumperSound`
    /// `:669-672`: `PlaySound(37, x, y, 3)`). The int overload
    /// (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat.
    ///
    /// Case 37 (`LegacySoundPlayer.cs:1337-1347`): the `Next(57, 59)` slot
    /// pick (`Item_57`/`Item_58`), the `Style * 0.05` volume scale (or the
    /// ×0.15 `Main.starGame` arm when `self.star_game` is set) and the
    /// `Next(-40, 41) * 0.01` pitch - TWO draws
    /// on the caller's `UpdatePlayers` stream (the cart ride runs in
    /// `Player.Update`, `Main.cs:18034`), only AFTER the attenuation gate
    /// passed. Returns the cue played; `None` when the gate refused.
    pub fn play_meowcart_sound(
        &mut self,
        style: i32,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3960 — the mount C# sites pass ints; truncate anyway so the
        // gate reads integer pixels.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(37, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let (slot, volume, pitch) =
            sound::meowcart_case37(style, self.star_game, &mut |lo, hi| rng.next_range(lo, hi));
        let cue = if slot == 57 { "Item_57" } else { "Item_58" };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // AUDIT-4 c3966 — the shared `SoundInstanceItem[57/58]` slot write
        // (`LegacySoundPlayer.cs:1341`, no Stop: the old occupant plays out).
        let sink = self.emit(cue, x, y, volume, pitch.clamp(-1.0, 1.0));
        if let Some(old) = self.item_slots.remove(&(slot as usize)) {
            old.detach();
        }
        if let Some(sink) = sink {
            self.item_slots.insert(slot as usize, sink);
        }
        Some(cue)
    }

    /// S1-E-21i - one door open/close play (`WorldGen.OpenDoor`
    /// `WorldGen.cs:37727`: `PlaySound(8, i * 16, j * 16)`; `CloseDoor`
    /// `:31908`: `PlaySound(9, ...)` — both success-only). The int overload
    /// (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat.
    ///
    /// Cases 8/9 (`LegacySoundPlayer.cs:728-749`): one
    /// `Main.rand.Next(-20, 21) * 0.01` pitch draw (`:736`/`:747`) on the
    /// caller's stream — the door interaction runs in `Player.ItemCheck`
    /// (`Player.cs:32841`/`:32848`/`:32859`'s tile-use path) under the
    /// `Main.cs:18034` `UpdatePlayers` swap — only AFTER the attenuation
    /// gate passed. The
    /// previous instance's Stop (`:729-732`/`:740-743`) is the standing D4
    /// deviation (no guard — a fresh source per play). Returns the cue
    /// played; `None` when the gate refused.
    pub fn play_door_sound(
        &mut self,
        open: bool,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        let id = if open { 8 } else { 9 };
        // AUDIT-4 c3960 — truncate before the attenuation gate.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first — the int overload draws nothing
        // before the switch (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(id, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        // Cases 8/9 (`:736`/`:747`): the shared door pitch window.
        let pitch =
            sound::legacy_family_pitch(sound::Family::Door, &mut |lo, hi| rng.next_range(lo, hi));
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let cue = if open { "Door_Opened" } else { "Door_Closed" };
        // `:729-733`/`:740-744` — the old door voice is Stop()ed, then
        // re-created (one voice per open/close slot).
        let sink = self.emit(cue, x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single(cue, sink);
        Some(cue)
    }

    /// S1-E-21i — one wiring switch click (`Wiring.HitSwitch`'s seven
    /// `SoundEngine.PlaySound(28, x, y, 0)` sites, `Wiring.cs:267`/`:272`/
    /// `:285`/`:310`/`:323`/`:339`/`:375`). The int overload
    /// (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` NextFloat; the
    /// explicit Style 0 indexes the one-entry `SoundMech` array
    /// (`LegacySoundPlayer.cs:22`/:176).
    ///
    /// Case 28 (`LegacySoundPlayer.cs:997-1007`): the
    /// `SoundInstanceMech[0].State == Playing` guard (`:998-1001`) returns
    /// BEFORE the one `Main.rand.Next(-10, 11) * 0.01` pitch draw (`:1005`)
    /// — [`crate::sound::mech_case28`]. The draw rides the caller's stream:
    /// the stage swap wrapping the `HitSwitch` call (`UpdatePlayers` for
    /// the player/minecart trips and the tile-use click,
    /// `UpdatePressurePlates` for the weighted plates, `UpdateNPCs` for the
    /// NPC trips, `UpdateWorldGen` for the wiring tick and the logic
    /// sensors, the bare stream for the net replays) — never the wiring
    /// stand-in stream. The play overwrites the slot WITHOUT a Stop
    /// (`:1002`). Returns the cue played; `None` when the gate or the
    /// playing guard refused (both draw-free past the gate).
    pub fn play_switch_click(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3968 — `PlaySound(28, x, y, 0)` takes ints; truncate.
        let x = x.trunc();
        let y = y.trunc();
        // The attenuation gate first (`LegacySoundPlayer.cs:369-436`).
        if sound::play_sound(28, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let playing_0 = self.mech_slots[0].as_ref().is_some_and(|s| !s.empty());
        let pitch = sound::mech_case28(playing_0, &mut |lo, hi| rng.next_range(lo, hi))?;
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // `:1002` — the array entry is replaced with no Stop.
        let old = self.mech_slots[0].take();
        self.mech_slots[0] = self.emit("Mech_0", x, y, 1.0, pitch.clamp(-1.0, 1.0));
        if let Some(old) = old {
            old.detach();
        }
        Some("Mech_0")
    }

    /// research/32 D1/D4 — the draw-free single-voice cues: the menu clicks
    /// (cases 10/11/12, `LegacySoundPlayer.cs:750-782`), the unlock (case
    /// 22, `:937-946`), the coin-pile Coins (case 18, `:865-870`), the chat
    /// open (case 24, `:957-962`), the full-mana chime (case 25,
    /// `:963-968` — W4-d79) and the camera shutter (case 40,
    /// `:1370-1379`). The int overload (`SoundEngine.cs:102-108`) draws NO
    /// `GetRandomPitch` and the cases draw NO `Main.rand` — the play is
    /// stream-neutral; the only decision is the attenuation gate and the
    /// slot's Stop-then-recreate (Coins/Chat/MaxMana overwrite without a
    /// Stop).
    /// Case 12's `FocusHelper.AllowInputProcessing` gate (`:771`) is applied
    /// below from the listener's `quiet_ambient_sounds` (`!IsSelectedApplication`
    /// = `!window_focused`, AUDIT-3 c0455).
    /// Returns the cue played; `None` when the gate refused or the name is
    /// not a single-voice cue.
    pub fn play_single_voice(&mut self, cue: &str, x: f32, y: f32) -> Option<&'static str> {
        let name = SINGLE_SLOT_CUES
            .iter()
            .map(|(n, _)| *n)
            .find(|n| *n == cue)?;
        // `LegacySoundPlayer.cs:770-782` case 12 (`Sound_Tick`): the whole
        // Stop/re-create arm is inside `if (FocusHelper.AllowInputProcessing)`
        // (`FocusHelper.cs:111` `=> IsSelectedApplication`), so an unfocused
        // window neither Stops the old tick nor creates one. The listener's
        // `quiet_ambient_sounds` is `FocusHelper.QuietAmbientSounds =>
        // !IsSelectedApplication` (`FocusHelper.cs:109`), mirrored per frame
        // from `!App::window_focused` (`app/frame.rs:595`). AUDIT-3 c0455.
        if name == "Menu_Tick" && self.listener.quiet_ambient_sounds {
            return None;
        }
        // The table pins ALL 17 single-instance rows (the Stop flags), but
        // this façade is only the DRAW-FREE subset. Cases 6/7/8/9/16/17 each
        // roll `Main.rand` after the gate (`LegacySoundPlayer.cs:714/725/736/
        // 747/851/862`), so they must not be routed here (the caller passes
        // its stream to the owning façade instead). No live caller passes
        // them today; refusing keeps the seam's contract truthful.
        if matches!(
            name,
            "Grass" | "Grab" | "Door_Opened" | "Door_Closed" | "Double_Jump" | "Run"
        ) {
            return None;
        }
        // The attenuation gate (`LegacySoundPlayer.cs:369-436`) — the
        // positioned Unlock rides the distance walk, the rest are 2D.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(sound_type(name), x, y, self.listener, 1.0).is_none() {
            return None;
        }
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.record_cue(name);
        let sink = self.emit(name, x, y, 1.0, 0.0);
        self.replace_single(name, sink);
        Some(name)
    }

    /// W4-d79 — the unpositioned menu cues (`SoundID.MenuOpen/MenuClose/
    /// MenuTick = 10/11/12`, `SoundID.cs:42/44/46`): cases 10/11/12
    /// (`LegacySoundPlayer.cs:750-782`) are the draw-free single-voice pool —
    /// each Stop()s the old instance + re-creates (`:751-777`); the int
    /// overload (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch` and the
    /// cases draw NO `Main.rand`. The UI/click sites play them unpositioned
    /// (the `x == -1` flag arm). Routes [`Audio::play_single_voice`]; returns
    /// the cue played, `None` when the gate refused or the name is not a menu
    /// cue. Case 12's `FocusHelper.AllowInputProcessing` gate (`:771`) rides
    /// the listener's `quiet_ambient_sounds` inside
    /// [`Audio::play_single_voice`] (`!window_focused`, AUDIT-3 c0455).
    pub fn play_menu(&mut self, cue: &str) -> Option<&'static str> {
        if !matches!(cue, "Menu_Open" | "Menu_Close" | "Menu_Tick") {
            return None;
        }
        self.play_single_voice(cue, -1.0, -1.0)
    }

    /// research/32 D1 — one case-7 Grab play (`LegacySoundPlayer.cs:717-
    /// 727`): the int overload draws no `GetRandomPitch`; after the
    /// attenuation gate ONE `Main.rand.Next(-10, 11) * 0.01` pitch draw
    /// (`:725`) rides the caller's stream, then the single Grab voice is
    /// Stop()ed and re-created (`:718-722`). The click-handler sites pass
    /// the bare-`Main.rand` stand-in (`rngs.global()` — the handlers run
    /// outside every SwapRandom block, the S1-P-i43 convention); the
    /// world-pass sites pass their stage stream. `x`/`y` `-1` = the 2D
    /// flag arm. Returns the cue; `None` when the gate refused (no draw).
    pub fn play_grab_sound(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3968 — the int overload receives ints; truncate.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(7, x, y, self.listener, 1.0).is_none() {
            return None;
        }
        let pitch =
            sound::legacy_family_pitch(sound::Family::Grab, &mut |lo, hi| rng.next_range(lo, hi));
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.record_cue("Grab");
        let sink = self.emit("Grab", x, y, 1.0, pitch.clamp(-1.0, 1.0));
        self.replace_single("Grab", sink);
        Some("Grab")
    }

    /// research/32 D1/D4 — one case-21 Tink play (`LegacySoundPlayer.cs:
    /// 924-936`, the `WorldGen.KillTile_PlaySounds` stone/dirt/metal arm
    /// `WorldGen.cs:66502`): the int overload draws no `GetRandomPitch`;
    /// after the gate ONE `Main.rand.Next(3)` variation pick (`:926`)
    /// selects `Tink_<n>`, the slot's old instance is Stop()ed (`:927-930`)
    /// and the fresh one plays at pitch 0 (the case sets NO pitch). The
    /// draw rides the breaking stage's stream. Returns the cue played.
    pub fn play_tink_sound(
        &mut self,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        self.tink_play(x, y, 1.0, 0.0, rng)
    }

    /// The case-21 Tink play (`LegacySoundPlayer.cs:924-936`): the caller
    /// passed the attenuation gate; ONE `Next(3)` (`:926`) picks the
    /// `SoundInstanceTink[slot]` Stop + re-create, NO case pitch — the tail
    /// applies `Pitch = Clamp(0 + pitchOffset, -1, 1)` and
    /// `Volume *= volumeScale` (`:1421-1422`). AUDIT-3 c0454 (the net-132
    /// case-21 route reuses this scaled peer).
    fn tink_play(
        &mut self,
        x: f32,
        y: f32,
        volume_scale: f32,
        pitch_offset: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        // AUDIT-4 c3968 — the int overload receives ints; truncate.
        let x = x.trunc();
        let y = y.trunc();
        if sound::play_sound(21, x, y, self.listener, volume_scale).is_none() {
            return None;
        }
        let variation = rng.next_range(0, 3);
        let cue = match variation {
            0 => "Tink_0",
            1 => "Tink_1",
            _ => "Tink_2",
        };
        self.played.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sink = self.emit(
            cue,
            x,
            y,
            volume_scale,
            pitch_offset.clamp(-1.0, 1.0),
        );
        let idx = variation as usize % 3;
        if let Some(old) = self.tink_slots[idx].take() {
            old.stop();
        }
        self.tink_slots[idx] = sink;
        Some(cue)
    }

    /// research/32 D1/D4 — one `KillTile_PlaySounds`/`CheckPot` cue on the
    /// faithful per-case paths (`WorldGen.cs:67064-67212`/`:57352-57423`):
    /// the `tr_core::edit` `(sound id, style)` pair resolves to the case's
    /// slot pool + draws. The `SoundID.ItemN` arms are STYLE plays (the
    /// `SoundEngine.cs:93-99` façade — the `GetRandomPitch` NextFloat on
    /// the audio-only stream, then case 2); 0/6/13/18/21 are the int
    /// overload; 3/4 are wave C's façades. `volume_scale` carries the
    /// caller's C# `volumeScale` argument (the ported kill-table sites all
    /// pass 1). Returns the cue played; `None` for an unlisted family or a
    /// refused gate/guard.
    pub fn play_kill_cue(
        &mut self,
        (id, style): tr_core::edit::SoundCue,
        x: f32,
        y: f32,
        rng: &mut tr_core::unified_random::UnifiedRandom,
    ) -> Option<&'static str> {
        match id {
            0 => self.play_place_sound((0, 1), x, y, rng),
            2 => {
                // The Vector2 façade truncates (`SoundEngine.cs:88-91`) —
                // the kill-table sites pass `i * 16, j * 16` ints already.
                let idx = crate::soundid::SOUND_STYLES
                    .iter()
                    .position(|s| s.sound_id == 2 && s.style == i32::from(style))?;
                self.play_use_sound(idx as u16, x, y, 0.0, rng)
            }
            3 => {
                let cue = kill_npc_cue("NPC_Hit_", style)?;
                self.play_npc_hit_sound(cue, x, y, rng)
            }
            4 => {
                // The int overload (`WorldGen.cs:66486`/:66517/:66526/:56861
                // — `PlaySound(4, i * 16, j * 16[, 11])`): NO GetRandomPitch
                // NextFloat — the case-4 pitch draw only.
                kill_npc_cue("NPC_Killed_", style)?;
                self.play_npc_death_int(i32::from(style), x, y, rng)
            }
            6 => self.play_wall_break_sound((6, 1), x, y, rng),
            13 => self.play_wall_break_sound((13, 1), x, y, rng),
            18 => self.play_single_voice("Coins", x, y),
            21 => self.play_tink_sound(x, y, rng),
            _ => None,
        }
    }

    /// `LegacySoundPlayer`'s case 34/35 (`LegacySoundPlayer.cs:1256-1319`): the
    /// two persistent liquid loops whose Volume/Pan update in place every ¼ s
    /// tick (`Main.Ambience`, `Main.cs:13739-13782`). `volume <= 0` stops the
    /// channel outright (the vanilla stops the instance; no fade). The pan
    /// rides shared per-loop gains (`liquid_pans`) so the live instance
    /// re-pans exactly like XNA's `SoundInstanceLiquid[n].Pan = num3`
    /// (`:1276`/`:1308`); `pitch` is the re-volume arm's
    /// `Pitch = -0.2f` (case 34, `:1277`) / `-0f` (case 35, `:1309`) — XNA
    /// octaves, so the sink's speed is `2^pitch` (the fresh-create arms pass
    /// `None` and keep the default rate, `:1279-1285`/`:1311-1317`).
    pub fn set_liquid_loop(&mut self, channel: usize, volume: f32, pan: f32, pitch: Option<f32>) {
        // AUDIT-4 c3971 — borrow the cue; only the fresh-create arm needs the
        // decoded PCM clone (`LegacySoundPlayer.cs:1273-1285`), the stop and
        // live re-volume arms just touch the live sink.
        let Some((channels, rate, samples)) = self.liquid_cues.get(channel).and_then(Option::as_ref)
        else {
            return;
        };
        let Some(handle) = &self.handle else { return };
        let (left, right) = crate::sound::pan_gains(pan);
        if volume <= 0.0 {
            if let Some(Some(sink)) = self.liquid_loops.get_mut(channel) {
                sink.stop();
                self.liquid_loops[channel] = None;
            }
            return;
        }
        if let Some(Some(sink)) = self.liquid_loops.get_mut(channel) {
            sink.set_volume(volume);
            // The live re-pan (`:1276`/`:1308`): the shared gains the
            // playing source reads per sample.
            if let Some(gains) = &self.liquid_pans[channel] {
                gains.store_left(left);
                gains.store_right(right);
            }
            if let Some(p) = pitch {
                sink.set_speed(2.0f32.powf(p.clamp(-1.0, 1.0)));
            }
            return;
        }
        // A fresh looped sink: the decoded PCM wrapped in an infinite repeat.
        let gains = LiquidPanGains::new(left, right);
        let buf = rodio::buffer::SamplesBuffer::new(*channels, *rate, samples.clone())
            .convert_samples::<f32>();
        let source = PannedShared {
            inner: buf.repeat_infinite(),
            channels: *channels,
            gains: gains.clone(),
            channel: 0,
            pending: None,
        };
        if let Ok(sink) = rodio::Sink::try_new(handle) {
            sink.append(source);
            sink.set_volume(volume);
            self.liquid_loops[channel] = Some(sink);
            self.liquid_pans[channel] = Some(gains);
        }
    }

    /// `SoundInstanceLiquid[n] != null && State == Playing`
    /// (`LegacySoundPlayer.cs:1273`/`:1305`): the re-volume arm's guard —
    /// headless (no output device) nothing ever plays, the fresh-create
    /// convention. A stopped-but-not-reaped sink reads as finished.
    pub fn liquid_loop_playing(&self, channel: usize) -> bool {
        self.liquid_loops
            .get(channel)
            .and_then(|s| s.as_ref())
            .is_some_and(|sink| !sink.empty())
    }

    /// `WorldGen.StopWaterfallAmbienceAudio` (`WorldGen.cs:6635-6645`): the
    /// `PlaySound(34, -1, -1, 0)` + `PlaySound(35, -1, -1, 0)` pair — the
    /// sentinel stop arm of both liquid-loop cases (`LegacySoundPlayer.cs:
    /// 1257-1262`/:1287-1292: `x == -1 || y == -1` ORs into the stop
    /// condition BEFORE the volume walk matters and `Stop()`s the live
    /// `SoundInstanceLiquid[n]` outright — no attenuation, no fade, no RNG:
    /// the case bodies never reach a pitch draw). Called by `SaveAndQuit`
    /// (`:6704`) and inlined by `JustQuit` (`:6631-6632`) BEFORE
    /// `StopTrackedSounds`, so the loops die at the quit moment rather than
    /// at the next ¼ s `Main.Ambience` re-volume tick. The port kills the
    /// sinks DIRECTLY (the g24 shape — `set_liquid_loop(ch, 0.0)`'s stop arm
    /// gates on the decoded cue + output handle first, so the headless
    /// no-device path would never reach it); stopping a dead slot is a
    /// no-op, the C# null/Playing guard's equivalent.
    /// Keep-one (W4-g73 retire): the g24 doc-sweep `c3eccb77` and this
    /// branch's closeout `4e7e3f58` both wired `:6704` — ONE seam survives
    /// (this fn + the one `save_and_quit` call), g24's counter seam kept,
    /// the closeout's route-through-`set_liquid_loop` body retired.
    /// 1257-1262`/:1287-1292: `x == -1 || y == -1` stops the instance
    /// outright, no attenuation, no fade). Called by `SaveAndQuit`
    /// at the next ¼ s `Main.Ambience` re-volume tick (the frame's
    /// menu-mode quiet arm covers the same effect a quarter-second later;
    /// this seam is the immediate one). No RNG: the sentinel plays draw
    /// NOTHING (the case bodies never reach a pitch draw).
    pub fn stop_waterfall_ambience(&mut self) {
        self.liquid_ambience_stops += 1;
        for channel in 0..2 {
            if let Some(Some(sink)) = self.liquid_loops.get_mut(channel) {
                sink.stop();
                self.liquid_loops[channel] = None;
            }
        }
    }

    /// The `StopWaterfallAmbienceAudio` call count (the headless test seam,
    /// the `played_count` convention).
    #[allow(dead_code)] // test-only reader on this branch (the quit witnesses)
    pub fn liquid_ambience_stop_count(&self) -> u64 {
        self.liquid_ambience_stops
    }

    /// `SoundEngine.StopTrackedSounds` (`SoundEngine.cs:159-165` →
    /// `SoundPlayer.StopAll`, `SoundPlayer.cs:91-99`): every tracked
    /// instance stops and the pool clears. The `!Main.dedServ &&
    /// IsAudioSupported` gate is the port's always-true stand-in (the
    /// headless pool still tracks entries). Called by `SaveAndQuit`
    /// (`WorldGen.cs:6661`) and `JustQuit` (`:6592`).
    pub fn stop_tracked_sounds(&mut self) {
        self.tracked.stop_all();
    }

    /// `SoundEngine.PlayTrackedSound(SoundStyle)`'s global arm
    /// (`SoundEngine.cs:148-157` + `SoundPlayer.cs:44-52`): a global
    /// tracked play — no position, so `ActiveSound` skips the attenuation
    /// and the pan (`ActiveSound.cs:63-66`). S1-E-23.
    pub fn play_tracked_global(&mut self, style: crate::tracked_sound::TrackedStyle) -> tr_core::slot::SlotId {
        // `SoundEngine.cs:148-157` — the global arm does NOT consult the cap.
        self.play_tracked_inner(style, None, Default::default(), false, None, false)
    }

    /// `SoundEngine.PlayTrackedSound(SoundStyle, Vector2, overrides)`
    /// (`SoundEngine.cs:121-135` + `SoundPlayer.cs:11-23`): the positioned
    /// tracked play — the 10 000-px screen-centre guard
    /// (`SoundPlayer.cs:17-20`'s `DistanceSquared > 100000000`) and the
    /// `MaxTrackedInstances` cap (`SoundEngine.cs:130-133`) run before the
    /// pool add. S1-E-23.
    pub fn play_tracked(
        &mut self,
        style: crate::tracked_sound::TrackedStyle,
        x: f32,
        y: f32,
        overrides: crate::tracked_sound::SoundPlayOverrides,
    ) -> tr_core::slot::SlotId {
        // `SoundPlayer.cs:17-20`: the distance guard against the screen
        // centre (`Main.screenPosition + screenWidth/2, screenHeight/2` —
        // the port's camera centre).
        let dx = x - self.listener.camera_center.0;
        let dy = y - self.listener.camera_center.1;
        if dx * dx + dy * dy > 100000000.0 {
            return tr_core::slot::SlotId::INVALID;
        }
        // `SoundEngine.cs:130-133` — only the positioned play checks the cap.
        self.play_tracked_inner(style, Some((x, y)), overrides, false, None, true)
    }

    /// `SoundEngine.PlayTrackedLoopedSound` (`SoundEngine.cs:137-146` +
    /// `SoundPlayer.cs:25-37`): the looped tracked play with its
    /// `LoopedPlayCondition` (`ActiveSound.cs:91-101`). S1-E-23.
    pub fn play_tracked_looped(
        &mut self,
        style: crate::tracked_sound::TrackedStyle,
        x: f32,
        y: f32,
        condition: crate::tracked_sound::LoopedPlayCondition,
        overrides: crate::tracked_sound::SoundPlayOverrides,
    ) -> tr_core::slot::SlotId {
        let dx = x - self.listener.camera_center.0;
        let dy = y - self.listener.camera_center.1;
        if dx * dx + dy * dy > 100000000.0 {
            return tr_core::slot::SlotId::INVALID;
        }
        // `SoundEngine.cs:137-146` — the looped arm does NOT consult the cap.
        self.play_tracked_inner(style, Some((x, y)), overrides, true, Some(condition), false)
    }

    /// The tracked plays' shared tail (`ActiveSound.cs:45-101`): the
    /// variation pick (`LegacySoundStyle.cs:20-30`, the engine's
    /// [`Audio::style_random`]), the pitch roll (`SoundStyle.cs:40-43`, the
    /// engine's [`Audio::sound_style_random`]), the sink at the intended
    /// initial gain (`:85`), the trailing `Update()` (`:87-88`), then the
    /// pool add.
    fn play_tracked_inner(
        &mut self,
        style: crate::tracked_sound::TrackedStyle,
        position: Option<(f32, f32)>,
        overrides: crate::tracked_sound::SoundPlayOverrides,
        looped: bool,
        condition: Option<crate::tracked_sound::LoopedPlayCondition>,
        check_cap: bool,
    ) -> tr_core::slot::SlotId {
        // `SoundEngine.cs:130-133`: the cap is consulted ONLY by the
        // positioned `PlayTrackedSound(style, position, overrides)`. The
        // global (`:148-157`) and looped (`:137-146`) entry points never
        // refuse on it, so the flag comes from the caller.
        if check_cap && self.tracked.style_is_at_cap(&style) {
            return tr_core::slot::SlotId::INVALID;
        }
        let asset = style.random_sound(&mut self.style_random);
        let pitch = style.get_random_pitch(&mut self.sound_style_random);
        let Some((channels, rate, samples)) = self.cues.get(asset.as_str()) else {
            return tr_core::slot::SlotId::INVALID;
        };
        // `ActiveSound.cs:83-84` — `soundEffectInstance.Pitch +=
        // this.Style.GetRandomPitch(); this.Pitch = …`. A09-0334 — the cue PCM
        // is shared by refcount clone and the pitch rides the source-level
        // playback-rate factor `2^pitch` (the `prepare` shape), so every
        // tracked sound carries its pitch instead of playing at 0.
        let ratio = 2.0f32.powf(pitch.clamp(-1.0, 1.0));
        let is_global = position.is_none();
        let pos = position.unwrap_or((0.0, 0.0));
        // `ActiveSound.cs:148`'s pan — baked at creation (the engine
        // deviation: the vanilla re-pans the live instance every update).
        let pan = if is_global {
            0.0
        } else {
            let dx = pos.0 - self.listener.camera_center.0;
            (dx / (crate::sound::MAX_WORLD_VIEW_WIDTH * 0.5)).clamp(-1.0, 1.0)
        };
        let mut active = crate::tracked_sound::ActiveSound::new(
            style,
            pos,
            is_global,
            overrides,
            condition,
            None,
            pan,
            pitch,
        );
        // `:85`'s `Volume = DetermineIntendedVolume()` — the initial gain
        // the sink starts at (the per-frame update keeps it live).
        let initial_gain = active.determine_intended_volume(&self.listener, self.music_volume);
        if let Some(handle) = &self.handle {
            if let Ok(s) = rodio::Sink::try_new(handle) {
                let buf = SharedPcm::new(*channels, *rate, std::sync::Arc::clone(samples))
                    .speed(ratio);
                let (left, right) = sound::pan_gains(pan);
                // `ActiveSound.cs:148`'s pan is re-written every `Update`
                // (`:136-138`); the shared atomic pair keeps the live source
                // addressable, the liquid-loop `PannedShared` shape.
                let gains = LiquidPanGains::new(left, right);
                // The source carries the PAN gains only; the gain lives on the
                // sink (`ActiveSound.cs:85`/`:151` applies it once, and the
                // per-frame `update` keeps it live). Baking `initial_gain`
                // into the source AND `set_volume(initial_gain)` squared it.
                if looped {
                    // `ActiveSound.cs:96`'s `IsLooped = true`.
                    s.append(PannedShared {
                        inner: buf.repeat_infinite(),
                        channels: *channels,
                        gains: gains.clone(),
                        channel: 0,
                        pending: None,
                    });
                } else {
                    s.append(PannedShared {
                        inner: buf,
                        channels: *channels,
                        gains: gains.clone(),
                        channel: 0,
                        pending: None,
                    });
                }
                s.set_volume(initial_gain.clamp(0.0, 1.0));
                active.attach_sink(s);
                active.attach_pan_gains(gains);
            }
        }
        // `ActiveSound.cs:87-88` — `SoundInstanceGarbageCollector.Track(...)`
        // then `Update()`: the trailing update runs the loop condition
        // (`:131-135`) and re-applies the intended volume before the pool add.
        active.update(&self.listener, self.music_volume);
        self.tracked.add(active)
    }

    /// `SoundEngine.Update` (`SoundEngine.cs:45-66`): the pause edge
    /// (`FocusHelper.PauseSounds` — `!GameplayActive && netMode == 0`, the
    /// caller's seam) then the pool's per-frame update
    /// (`SoundPlayer.cs:88-105`, which re-computes every `ActiveSound`'s
    /// volume against the live listener and reaps the dead).
    pub fn update_tracked(&mut self, pause_sounds: bool) {
        self.tracked.update_pause_state(pause_sounds);
        self.tracked.update(&self.listener, self.music_volume);
    }

    /// `SoundPlayer.GetActiveSound` (`SoundPlayer.cs:54-61`) — the callers
    /// hold the `SlotId` and mutate the sound through it
    /// (`SceneState.cs:233`'s `activeSound3.Volume = ...`).
    pub fn get_active_sound(
        &self,
        id: tr_core::slot::SlotId,
    ) -> Option<&crate::tracked_sound::ActiveSound> {
        self.tracked.get_active_sound(id)
    }

    pub fn get_active_sound_mut(
        &mut self,
        id: tr_core::slot::SlotId,
    ) -> Option<&mut crate::tracked_sound::ActiveSound> {
        self.tracked.get_active_sound_mut(id)
    }

    /// `SoundEngine.FindActiveSound(style)` (`SoundEngine.cs` →
    /// `SoundPlayer.FindActiveSound`): the first live instance of the style,
    /// or `None` — the achievement-completion subscriber's "already playing"
    /// guard (`AchievementInitializer.cs:731`).
    pub fn find_active_tracked(
        &self,
        style: &crate::tracked_sound::TrackedStyle,
    ) -> Option<&crate::tracked_sound::ActiveSound> {
        self.tracked.find_active_sound(style)
    }

    /// The test seam: seed a silent decoded cue so the headless tracked
    /// plays (`Audio::new(None)` loads no assets) resolve their asset and
    /// add a slot — the W4-d80 ensure/follow witnesses exercise the pool
    /// dance without an output device.
    #[cfg(test)]
    pub(crate) fn test_seed_tracked_cue(&mut self, cue: &'static str) {
        self.cues
            .insert(cue, (1, 22050, vec![0i16; 2205].into()));
    }

    /// The test seam: keep the headless tracked slot addressable across
    /// `update_tracked` (no sink — the pool would reap it otherwise).
    #[cfg(test)]
    pub(crate) fn test_keep_tracked_alive(&mut self, id: tr_core::slot::SlotId) {
        if let Some(sound) = self.tracked.get_active_sound_mut(id) {
            sound.set_test_keep_alive(true);
        }
    }

    /// The test seam: the two audio-only static streams' state (the
    /// W4-d80 RNG-contract witnesses assert the gameplay stream stays
    /// pristine while these move).
    #[cfg(test)]
    pub(crate) fn test_audio_streams(
        &self,
    ) -> (
        tr_core::unified_random::UnifiedRandom,
        tr_core::unified_random::UnifiedRandom,
    ) {
        (self.style_random.clone(), self.sound_style_random.clone())
    }

    /// The pool-entry count of one tracked style (no `IsPlaying` filter —
    /// the `find_active_sound` semantics) — the headless test seam: no
    /// output device drains an entry, so the count is the number of plays
    /// landed (the W4-g24 quit-path witnesses, kept by the keep-one).
    #[allow(dead_code)] // test-only reader on this branch (the quit witnesses)
    /// The pool-entry count of one tracked style (no `IsPlaying` filter) —
    /// the headless test seam: no output device drains an entry, so the
    /// count is the number of plays landed (W4-g24's seed-submit witness).
    pub fn tracked_count_for(&self, style: &crate::tracked_sound::TrackedStyle) -> usize {
        self.tracked.count_style_entries(style)
    }

    /// The test seam: register a silent one-sample cue under `name` so the
    /// tracked/slot paths can run headless (the real decode needs the
    /// retail Content junction; `Audio::new(None)` loads nothing). The
    /// vanilla `SoundEngine.IsAudioSupported` gate is the port's
    /// always-true headless stand-in — a registered cue plays.
    #[cfg(test)]
    pub(crate) fn insert_test_cue(&mut self, name: &'static str) {
        self.cues.insert(name, (1, 22050, vec![0].into()));
    }
}

fn load_sound(path: &Path) -> anyhow::Result<tr_content::Sound> {
    tr_content::load_sound(path)
}

/// `SoundEffectInstance.Pan` + `Volume`: scale each channel by its gain.
///
/// XNA applies `Pan` in XAudio2, which the decompilation does not contain, so the
/// reference pan law from [`crate::sound::pan_gains`] is used.
///
/// AUDIT-3 c0456 — a MONO buffer is expanded to STEREO with the left/right
/// gains (`pending` holds the right half of the current mono frame): rodio
/// duplicates a one-channel source to both outputs, so the old
/// `left.max(right)` gain was always 1.0 and dropped `Pan` completely
/// (`ActiveSound.cs:147-148` / `LegacySoundPlayer.cs:395`/`:409`).
struct Panned<S> {
    inner: S,
    channels: u16,
    left: f32,
    right: f32,
    channel: u16,
    pending: Option<f32>,
}

/// The liquid loops' + tracked sounds' live pan gains — the XNA
/// `SoundEffectInstance.Pan` write (`LegacySoundPlayer.cs:1276`/`:1308`,
/// `ActiveSound.cs:148`) reaches the PLAYING source: the audio thread reads
/// the atomics per sample while the ambience tick / `ActiveSound.Update`
/// stores the new `pan_gains` pair. `Arc` clones share one cell.
#[derive(Clone)]
pub(crate) struct LiquidPanGains {
    left: std::sync::Arc<std::sync::atomic::AtomicU32>,
    right: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

impl LiquidPanGains {
    pub(crate) fn new(left: f32, right: f32) -> Self {
        use std::sync::atomic::AtomicU32;
        Self {
            left: std::sync::Arc::new(AtomicU32::new(left.to_bits())),
            right: std::sync::Arc::new(AtomicU32::new(right.to_bits())),
        }
    }

    pub(crate) fn store_left(&self, v: f32) {
        self.left.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn store_right(&self, v: f32) {
        self.right.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }

    fn load(&self) -> (f32, f32) {
        use std::sync::atomic::Ordering;
        (
            f32::from_bits(self.left.load(Ordering::Relaxed)),
            f32::from_bits(self.right.load(Ordering::Relaxed)),
        )
    }
}

/// [`Panned`] with shared live gains — the liquid-loop / tracked / live-pixie
/// source shape.
struct PannedShared<S> {
    inner: S,
    channels: u16,
    gains: LiquidPanGains,
    channel: u16,
    pending: Option<f32>,
}

impl<S: Iterator<Item = f32>> Iterator for PannedShared<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        // AUDIT-3 c0456 — a MONO buffer is expanded to stereo so the
        // left/right gains apply (the old `left.max(right)` was always 1.0).
        if self.channels == 1 {
            if let Some(right) = self.pending.take() {
                return Some(right);
            }
            let sample = self.inner.next()?;
            let (left, right) = self.gains.load();
            self.pending = Some(sample * right);
            return Some(sample * left);
        }
        let sample = self.inner.next()?;
        let (left, right) = self.gains.load();
        let gain = match self.channel {
            0 => left,
            1 => right,
            _ => 1.0,
        };
        self.channel = if self.channels == 0 {
            0
        } else {
            (self.channel + 1) % self.channels
        };
        Some(sample * gain)
    }
}

impl<S: Source<Item = f32>> Source for PannedShared<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        // A mono buffer is emitted as the stereo expansion above (one mono
        // frame = one stereo frame, so `current_frame_len` is unchanged).
        if self.channels == 1 {
            2
        } else {
            self.inner.channels()
        }
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

impl<S: Iterator<Item = f32>> Iterator for Panned<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        // AUDIT-3 c0456 — same mono rule as [`PannedShared`]: the mono frame
        // is yielded as `(sample * left, sample * right)` so XNA's `Pan` on a
        // mono instance survives.
        if self.channels == 1 {
            if let Some(right) = self.pending.take() {
                return Some(right);
            }
            let sample = self.inner.next()?;
            self.pending = Some(sample * self.right);
            return Some(sample * self.left);
        }
        let sample = self.inner.next()?;
        let gain = match self.channel {
            0 => self.left,
            1 => self.right,
            _ => 1.0,
        };
        self.channel = if self.channels == 0 {
            0
        } else {
            (self.channel + 1) % self.channels
        };
        Some(sample * gain)
    }
}

impl<S: Source<Item = f32>> Source for Panned<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        // The mono expansion above changes the channel count to 2 (the frame
        // count is unchanged: one mono sample per stereo frame).
        if self.channels == 1 {
            2
        } else {
            self.inner.channels()
        }
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// Global output handle shared with [`Audio`] (the XACT `audioSystem` singleton).
static MUSIC_HANDLE: std::sync::Mutex<Option<rodio::OutputStreamHandle>> =
    std::sync::Mutex::new(None);

/// `Main.TitleMusicStyle` (`Main.cs:153-159`): the `"TitleMusic"` option
/// (`Current`/`Old`/`Console`/`Random`) the menu tail reads
/// (`Main.cs:12758-12784`). AUDIT-4 c3988/c3989.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleMusicStyle {
    #[default]
    Current,
    Old,
    Console,
    Random,
}

impl TitleMusicStyle {
    /// `Enum.TryParse<TitleMusicStyle>` (`Main.cs:4767`): .NET trims
    /// surrounding whitespace and accepts either the exact enum names or a
    /// numeric value (`"0".."3"`); any other string leaves the previous style
    /// untouched. Out-of-range numerics (which .NET accepts as an undefined
    /// enum value) are rejected here and fall back to the current style.
    pub fn parse(name: &str) -> Option<Self> {
        let trimmed = name.trim();
        match trimmed {
            "Current" => Some(Self::Current),
            "Old" => Some(Self::Old),
            "Console" => Some(Self::Console),
            "Random" => Some(Self::Random),
            _ => match trimmed.parse::<i32>() {
                Ok(0) => Some(Self::Current),
                Ok(1) => Some(Self::Old),
                Ok(2) => Some(Self::Console),
                Ok(3) => Some(Self::Random),
                _ => None,
            },
        }
    }

    /// `titleMusicStyle.ToString()` for the `"TitleMusic"` config value
    /// (`Main.cs:4421`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "Current",
            Self::Old => "Old",
            Self::Console => "Console",
            Self::Random => "Random",
        }
    }
}

/// The per-frame world state `Main.UpdateAudio_DecideOnNewMusic` reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct MusicEnv {
    /// `Main.musicVolume`.
    pub music_volume: f32,
    /// `Main.dayTime`.
    pub day: bool,
    /// Scene centre below the world surface (`SceneMetrics.Center.Y >= worldSurface*16
    /// + screenHeight/2`), i.e. the `Main.cs:13080` branch.
    pub underground: bool,
    /// The STRICT variant: `SceneMetrics.Center.Y > worldSurface*16 +
    /// screenHeight/2` (`Main.cs:12971`/`:12980`/`:12991` corrupt/crimson,
    /// `:13060` snow, the TOW twins `:12266`/`:12275`/`:12334`) — the arms
    /// that gate on `>` rather than the town/underground-gate `>=`.
    pub underground_strict: bool,
    /// `Main.cloudAlpha` — RAW, unclamped (the rain cue's `num11` at
    /// `Main.cs:11847` reads the static itself, not the sky-tint clamp).
    pub cloud_alpha: f32,
    /// `Main.cloudAlpha > 0` (raining/storming) — the music ladder's gate.
    pub rain: bool,
    // — the M1.4-BG-20 ambience-track inputs (`Main.cs:11830-11903`) —
    /// `SceneMetrics.ZoneRain`.
    pub zone_rain: bool,
    /// `SceneMetrics.ZoneSnow`.
    pub zone_snow: bool,
    /// `SceneMetrics.SurfaceAtmospherics`.
    pub surface_atmospherics: bool,
    /// `Main.windSpeedCurrent`.
    pub wind_speed: f32,
    /// `Main.shimmerAlpha` (the shimmer mutes both ambience tracks).
    pub shimmer_alpha: f32,
    /// `Main.atmo` (the depth factor, `Main.cs:64905-64916`).
    pub atmo: f32,
    /// `Main.ambientVolume` (the user slider).
    pub ambient_volume: f32,
    /// Music id of the nearest active boss (`NPCID → newMusic`), if any.
    pub boss_music: Option<u32>,
    /// The TOW boss-scan pick (`Main.cs:11967-12068`, `:12150-12217`),
    /// keyed by the NPC type / `num2` slot — not the normal-ladder track
    /// (AUDIT-4 c3993: limbs 128-131 / 135-136 must not become 80).
    pub tow_boss_music: Option<u32>,
    /// `Main.time` (0..54000).
    pub clock: f64,
    // — the M6-MUSIC-1 chain inputs (`UpdateAudio_DecideOnNewMusic`,
    // `Main.cs:12458-13255`), in ladder order —
    /// `Main.eclipse` — RAW (AUDIT-19 `a19-audio-music-env-10`): the two
    /// depth arms (`!remixWorld` surface / remix below rock, `:12911`/
    /// `:12915`) gate inside `decide_world_music`, not the producer.
    pub eclipse: bool,
    /// `SceneMetrics.InTorchGodMinigame` (`Main.cs:12807`, W4-f33): the Torch
    /// God event runs → track 101, ABOVE the boss-flag ladder (the C# order:
    /// the credits-roll 89 arm, then this, then the bosses).
    pub in_torch_god_minigame: bool,
    /// `Main.slimeRain` (`flag24`, `:12200`) — the Slime Rain track 48 arm
    /// (`:12919-12921`): `flag24 && !ZoneGraveyard && (!bloodMoon || dayTime)
    /// && Center.Y < worldSurface*16 + screenHeight/2`. Sits between the
    /// eclipse arms and the remix-blood-moon arms (both port-absent), ahead
    /// of the shimmer zone. (W4-f39 co-lane compose, d130 retire phase.)
    pub slime_rain: bool,
    /// `SceneMetrics.ZoneShimmer` (`:12931`).
    pub shimmer: bool,
    /// `SceneMetrics.TownNPCCount` (`:12482`) — 0 until M4-TOWN lands.
    pub town_npcs: i32,
    /// `SceneMetrics.ZoneShadowCandle` — the town-music cut (`:12482`).
    pub shadow_candle: bool,
    /// `SceneMetrics.ZoneSandstorm` (`:12943`).
    pub sandstorm: bool,
    /// The scene centre below `Main.UnderworldLayer` (`:12947`).
    pub underworld: bool,
    /// `Main.bloodMoon` - the night tail (`:13234`).
    pub blood_moon: bool,
    /// `Main._shouldUseWindyDayMusic` (`:13149`).
    pub windy_music: bool,
    // — the W4-f39 closeout inputs (the event tracks the census found
    // missing from the ladder) —
    /// `Main.pumpkinMoon` — the surface-gated tail override (`:13247`,
    /// track 30). NOT an else-if arm: it runs AFTER the whole ladder,
    /// even over the boss pick.
    pub pumpkin_moon: bool,
    /// `Main.snowMoon` — the tail's second override (`:13251`, track
    /// 32), after the pumpkin one (snow wins if both are up).
    pub snow_moon: bool,
    /// `Main.remixWorld` — the moon tail's gate bypass (`:13247`/
    /// `:13251`: the override applies at ANY depth on a remix world).
    pub remix_world: bool,
    /// `WorldGen.drunkWorldGen` (`Main.drunkWorld`) — the first term of the
    /// Otherworld swap gate (`Main.cs:11358`: `drunkWorld && !remixWorld &&
    /// !getGoodWorld` → `UpdateAudio_DecideOnTOWMusic`).
    pub drunk: bool,
    /// `Main.getGoodWorld` (`WorldGen.getGoodWorldGen`, the For the Worthy
    /// seed) — the swap gate's third term (`Main.cs:11358`).
    pub get_good: bool,
    /// The moon tail's depth gate (`:13247`): `screenPosition.Y / 16 <
    /// worldSurface + 10`. The port's camera is the view CENTRE
    /// (`camera.rs:114-117`), so the caller feeds
    /// `(camera.y - screen.y/2) / 16 < worldSurface + 10`.
    pub moon_tail_band: bool,
    // — the M6-AUDIO-2 inputs (`Main.cs:11379-11781`) —
    /// `SceneMetrics.ActiveMusicBox`: the box id playing, -1 = none.
    pub music_box: i32,
    /// `SceneMetrics.MusicBoxSilence` — the silent box cuts the music.
    pub music_box_silence: bool,
    // — the M6-MUSIC-biome-tracks inputs (`:12951-13139`), ladder order —
    /// The space band: `num5 < 1f` with
    /// `num5 = (centerTileY - (65 + 10*(maxTilesX/4200)^2)) / (worldSurface/5)`
    /// (`:12799`).
    pub space_band: bool,
    /// The Lihzahd temple wall behind the scene centre (`:12955`, wall 87).
    pub temple_wall: bool,
    /// `SceneMetrics.ZoneDungeon` (`:12959`).
    pub dungeon: bool,
    /// The mushroom background: `(bgStyle == 9 && Center.Y <
    /// worldSurface*16 + screenHeight/2) || undergroundBackground == 2`
    /// (`Main.cs:12963`, the identical expression in both ladders at
    /// `:12258`/`:12963`). The producer feeds the live `App::ug_back.style`
    /// for the second term.
    pub mushroom_bg: bool,
    /// `SceneMetrics.ZoneCorrupt` (`:12967`).
    pub corrupt: bool,
    /// `SceneMetrics.ZoneCrimson` (`:12989`).
    pub crimson: bool,
    /// The corrupt/crimson split's blood count lead (`:12969`).
    pub blood_leads_evil: bool,
    /// `SceneMetrics.ZoneMeteor` (`:13000`).
    pub meteor: bool,
    /// `SceneMetrics.ZoneGraveyard` (`:13004`).
    pub graveyard: bool,
    /// `SceneMetrics.ZoneUndergroundDesert` (`Main.cs:13008`, the track arm
    /// `:13008`) — the underground-desert track (61), between the
    /// graveyard and the surface desert arms. The scene flag rides the
    /// S1-L-1 wall zone (the desert zone + below surface + a
    /// sandstone/hardened-sand/223 wall + no house wall,
    /// `SceneMetrics.cs:699`); W4-c33: the arm was constants-off until
    /// `scene.rs::calculate_wall_zones` carried the wall sets.
    pub underground_desert: bool,
    /// `SceneMetrics.ZoneDesert` (`:13012`).
    pub desert: bool,
    /// `SceneMetrics.ZoneJungle` (`:13016`).
    pub jungle: bool,
    /// `SceneMetrics.ZoneSnow` (`:13058`).
    pub snow: bool,
    /// `SceneMetrics.ZoneHallow` (`:13082`/`:13139`).
    pub hallow: bool,
    /// `Main._shouldUseStormMusic` (`:13158`).
    pub storm: bool,
    /// `WorldGen.oceanDepths` at the screen centre (`:13169`).
    pub ocean: bool,
    /// The depth bands in pixels: `rockLayer*16 + screenHeight/2`,
    /// `(rockLayer-50)*16 + screenHeight/2` (the jungle's hysteresis),
    /// `worldSurface*16 + screenHeight/2` — plus the scene centre Y.
    pub center_y: f32,
    /// `SceneMetrics.Center.X` (px) — the remix blood-moon `Center.X/16`
    /// 37 %..63 % mid-world band (`Main.cs:12230`, `:12927`).
    pub center_x: f32,
    pub surface_band_px: f32,
    pub rock_band_px: f32,
    /// The RAW `rockLayer * 16` (no `+ screenHeight/2`): the remix eclipse
    /// (`Main.cs:12915`), remix blood-moon (`:12923`) and remix underground
    /// mood (`:13122`) arms compare `Center.Y` against this unshifted line.
    pub rock_layer_px: f32,
    pub jungle_deep_band_px: f32,
    /// `Main.maxTilesY` in tiles — the remix underground mood override's
    /// depth cap (`Main.cs:13122`: `Center.Y / 16 < maxTilesY - 350`).
    pub max_tiles_y: f32,
    /// `Main.maxTilesX` in tiles — the remix blood-moon centre-X band
    /// (`Main.cs:12927`/`:12230`: `Center.X/16` inside
    /// `maxTilesX*0.37+50 .. maxTilesX*0.63`).
    pub max_tiles_x: f32,
    /// `Main.cloudAlpha == 0 && !windy` — the town arm's quiet-sky gate.
    pub quiet_sky: bool,
    /// `Main.gameMenu` (`Main.cs:12719`) - the front-end screens, where the
    /// title-track ladder runs instead of every world branch (BUG-01).
    pub menu: bool,
    /// The worldgen seed flags the menu ladder reads (`WorldGen.drunkWorldGen`
    /// and friends, `Main.cs:12723-12753`) — on the front end they come from
    /// the world-creation screen's seed text.
    pub menu_flags: tr_core::seeds::SeedFlags,
    // — the W4-g22 MENU-FINAL menu-track arms (`Main.cs:12729-12753`) —
    /// The micro-seed flags beside the classic ones: `Main.vampireSeed` is
    /// `SecretSeed.vampirism.Enabled` (`WorldGen.cs:537-540`), read by the
    /// drunk arm's vampire title track (`:12733-12736`).
    pub menu_micro_flags: tr_core::seeds::MicroSeedFlags,
    /// `Main.menuMode == 3000` (`:12750-12753`): the credits page plays
    /// JourneysEnd (89) over every title track except the world-seed ones.
    pub menu_credits: bool,
    /// `Main.titleMusicStyle` (`Main.cs:12758-12773`): the Title Music
    /// option (config key `"TitleMusic"`, default `Current`); the menu tail
    /// picks 51/6/60 from it. AUDIT-4 c3988/c3989.
    pub title_music_style: TitleMusicStyle,
    /// `Main.titleMusicStyleRandom` (`Main.cs:2373`): the once-per-load
    /// resolved style when `title_music_style` is `Random` (`:12769-12772`).
    pub title_music_style_random: TitleMusicStyle,
    /// `Main.playOldTile` (`Main.cs:12758`): the sun/moon-grab old title 6
    /// (only when `title_music_style == Current`).
    pub play_old_tile: bool,
    /// `Main._isAsyncLoadComplete` (`Main.cs:12762`): false during the
    /// initial async asset load → the intro 50 arm.
    pub async_load_complete: bool,
    /// `CreditsRollEvent.IsEventOngoing` (`GameContent/Events/CreditsRollEvent.cs:12`:
    /// `_creditsRollRemainingTime > 0`) — the world ladder's FIRST arm
    /// (`Main.cs:12803-12806`; TOW `:12142-12145`): JourneysEnd (89), ABOVE
    /// the Torch God 101/87 and every boss/event arm. AUDIT-19
    /// `a19-audio-music-ladder-10`.
    pub credits_roll: bool,
    /// `Main.ShouldPlayRainbowBoulderMusic` (`Main.cs:3229`:
    /// `_rainbowBoulderMusicFramesCounter > 0`) — the 102/103 arm
    /// (`:12895-12898`) between the boss flags and the eclipse arms.
    pub rainbow_boulder_music: bool,
    /// `Main._finishedRainbowBoulderStart` (`Main.cs:2717`, set by the 102
    /// play callback `:63313-63323`): true selects 103 over 102.
    pub rainbow_boulder_finished: bool,
    /// The NPC scan's invasion-group outcome (`Main.cs:12601-12618`): the
    /// normal-ladder track 35 (pirate, group 3) / 37 (martian, group 4) /
    /// 39 (goblin, group 1) / 41 (Old One's Army, group -3) / 13 (frost
    /// legion, group 2), `None` = no invasion NPC in the scan hit. The TOW
    /// ladder's re-slot (`:12039-12056`) maps every group to 82.
    pub invasion_music: Option<u32>,
}

/// The generic boss fallback: `num3 == 0 && npc[j].boss` selects slot 1, which
/// the flag chain turns into `newMusic = 5` (`Main.cs:12619-12622`,
/// `:12863-12866`).
pub const GENERIC_BOSS_MUSIC: u32 = 5;

/// The C# boss scan reduced to a pure NPC-type map (`Main.cs:12506-12600`'s
/// `switch (npc[j].type)` slot pick, then `:12811-12910`'s `flag* -> newMusic`
/// chain — the slot number is only an intermediate). AUDIT-19
/// `a19-audio-music-ladder-11`: the port's `MusicEnv::boss_music` used to carry
/// a two-entry stub (King Slime 93, everything else 5) while every ported boss
/// kind is in this table.
///
/// `None` means the type is not a mapped boss — the caller applies
/// [`GENERIC_BOSS_MUSIC`] when the NPC has `boss == true` (the C# slot-1 arm),
/// and skips the NPC otherwise. Three arms need state the type does not carry
/// and are therefore the caller's (handled in `frame/world.rs::music_phase`):
/// 438 (`ai[1] == 1`), 379 (`ai[3] >= 0`) — both slot 20 → 94 with a 1600-px
/// box — and the remix/For-the-Worthy override
/// (`remixWorld && getGoodWorld` re-slots 127/134/125/126 to slot 17 → 25,
/// `Main.cs:12623-12626`, `:12815-12818`).
pub fn boss_music_track(npc_kind: i32) -> Option<u32> {
    let track = match npc_kind {
        // slot 23 -> flag25 -> 99 (Eater of Worlds: 13/14/15).
        13 | 14 | 15 => 99,
        // slot 24 -> flag26 -> 104 (Skeletron head/hand: 35/36).
        35 | 36 => 104,
        // slot 2 -> flag3 -> 12 (Wall of Flesh: 113/114).
        113 | 114 => 12,
        // slot 21 -> flag21 -> 97 (Retinazer/Spazmatism: 125/126).
        125 | 126 => 97,
        // slot 18 -> flag18 -> 92 (the Destroyer: 134/135/136).
        134..=136 => 92,
        // slot 22 -> flag22 -> 98 (Skeletron Prime: 127..131).
        127..=131 => 98,
        // slot 3 -> flag4 -> 13 (Brain of Cthulhu: 266).
        266 => 13,
        // slot 4 -> flag5 -> 17 (Golem: 245).
        245 => 17,
        // slot 5 -> flag6 -> 96 (Queen Bee: 222).
        222 => 96,
        // slot 6 -> flag7 -> 24 (Plantera: 262..264).
        262..=264 => 24,
        // slot 7 -> flag8 -> 38 (Moon Lord head: 398).
        398 => 38,
        // slot 10 -> flag11 -> 34 (the DD2 event bosses).
        422 | 493 | 507 | 517 => 34,
        // slot 13 -> flag14 -> 56 (Queen Slime: 657).
        657 => 56,
        // slot 14 -> flag15 -> 57 (Empress of Light: 636).
        636 => 57,
        // slot 15 -> flag16 -> 58 (Duke Fishron: 370).
        370 => 58,
        // slot 16 -> flag2 -> 90 (Deerclops: 668).
        668 => 90,
        // slot 19 -> flag19 -> 93 (King Slime: 50).
        50 => 93,
        // slot 20 -> flag20 -> 94 (Ancient Cultist: 439).
        439 => 94,
        _ => return None,
    };
    Some(track)
}

/// `Main.cs:11967-12068` — the TOW boss scan's `switch (npc[i].type)` →
/// `num2` slot, after the remix/getGood override (`:12057-12060`) and the
/// generic-boss arm (`:12061-12064`). `None` = `continue` (`:12065-12068`):
/// the Skeletron Prime arms 128-131 and Destroyer segments 135-136 have no
/// TOW case and are not `boss`, so they never contribute the TOW pick (the
/// old normal-track inversion turned them into 80, AUDIT-4 c3993).
/// `state_slot20` is the 438 (`ai[1] == 1`) / 379 (`ai[3] >= 0`) arm
/// (`:12012-12025`) and `remix_good` is `remixWorld && getGoodWorld`.
pub fn tow_boss_slot(
    npc_kind: i32,
    boss: bool,
    state_slot20: bool,
    remix_good: bool,
) -> Option<i32> {
    let mut slot = match npc_kind {
        // 13/14/15, 266, 222 -> num2 1.
        13 | 14 | 15 | 266 | 222 => 1,
        // 125/126, 127/134 (the heads only), 245, 439 -> num2 2.
        125 | 126 | 127 | 134 | 245 | 439 => 2,
        // 113/114 -> num2 3.
        113 | 114 => 3,
        // 262..264 -> num2 6.
        262..=264 => 6,
        // 398 -> num2 7.
        398 => 7,
        // 422/493/507/517 -> num2 10.
        422 | 493 | 507 | 517 => 10,
        // 657/636/370/668 -> num2 13/14/15/16.
        657 => 13,
        636 => 14,
        370 => 15,
        668 => 16,
        _ => 0,
    };
    if state_slot20 {
        slot = 2; // `:12012-12025`
    }
    if remix_good && matches!(npc_kind, 125 | 126 | 127 | 134) {
        slot = 17; // `:12057-12060`
    }
    if slot == 0 && boss {
        slot = 1; // `:12061-12064`
    }
    (slot != 0).then_some(slot)
}

/// `Main.cs:12072-12125` (`num2` → `flag*`) and `:12150-12217` (`flag*` →
/// `newMusic`) — the TOW boss track for one `num2` slot. The scan breaks on
/// the first intersecting NPC, so exactly one flag is ever set.
pub fn tow_boss_track(slot: i32) -> u32 {
    match slot {
        // slot 2 -> flag3, 13 -> flag14, 14 -> flag15, 15 -> flag16,
        // 16 -> flag2: all 80 (`:12170-12181`, `:12198-12205`).
        2 | 13 | 14 | 15 | 16 => 80,
        // slot 3 -> flag4 -> 87 (`:12186-12189`).
        3 => 87,
        // slot 6 -> flag7 -> 85 (`:12166-12169`).
        6 => 85,
        // slot 7 -> flag8 -> 84 (`:12150-12153`).
        7 => 84,
        // slot 10 -> flag11 -> 83 (`:12162-12165`).
        10 => 83,
        // slot 8/9/11/12 -> flag9/flag10/flag12/flag13 -> 82
        // (`:12158-12161`, `:12206-12217`); the invasion groups re-slot
        // here (`:12039-12056`).
        8 | 9 | 11 | 12 => 82,
        // slot 1 -> flag -> 81 (`:12182-12185`), 17 -> flag17 -> 81
        // (`:12154-12157`), 4/5 -> flag5/flag6 -> 81 (`:12190-12197`).
        _ => 81,
    }
}

/// `Main.onlyShimmerOceanWorldsGeneration` (`Main.cs:2885-2895`): the
/// property is `drunkWorldGen && tenthAnniversaryWorldGen &&
/// !remixWorldGen && !everythingWorldGen && !notTheBees` — pure flag
/// tests over the same `WorldGen.*` statics the menu ladder reads, so
/// the front-end's seed flags decide it (W4-g22 MENU-FINAL, the 72 arm).
/// `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`) is the same test over
/// the runtime statics, so the cloud deck's drunk-menu arm reuses this.
pub(crate) fn shimmer_ocean_generation(flags: tr_core::seeds::SeedFlags) -> bool {
    use tr_core::seeds::SeedFlags;
    flags.contains(SeedFlags::DRUNK)
        && flags.contains(SeedFlags::TENTH_ANNIVERSARY)
        && !flags.contains(SeedFlags::REMIX)
        && !flags.contains(SeedFlags::ZENITH)
        && !flags.contains(SeedFlags::NOT_THE_BEES)
}

/// `Main.cs:12963` / `:12258` — the mushroom-background music gate, shared by
/// both ladders: `(bgStyle == 9 && Center.Y < worldSurface*16 +
/// screenHeight/2) || undergroundBackground == 2`. The second term is the
/// live `App::ug_back.style` latch (`Main.cs:55575-55578`, glowshroom → 2).
pub(crate) fn mushroom_background(
    bg_style: i32,
    center_y: f32,
    surface_band_px: f32,
    underground_background: i32,
) -> bool {
    (bg_style == 9 && center_y < surface_band_px) || underground_background == 2
}

/// `Main.cs:11793-11811` — the `NPC.MoonLordCountdown` music attenuation:
/// `num = (countdown/max)^2`, then `MathHelper.Lerp(0f, 1f, num)` above
/// `max * 0.2f` (the mul-add is the identity for the 0..1 square), else
/// `num = 0f` with `curMusic = 0`. Returns `(num, silence_cur_music)`.
/// AUDIT-3 c0458.
fn moon_lord_countdown_factor(countdown: i32, max: i32) -> (f32, bool) {
    let num = countdown as f32 / max as f32;
    let num = num * num;
    if countdown as f32 > max as f32 * 0.2 {
        // `MathHelper.Lerp(0f, 1f, num)` = `0 + (1 - 0) * num`.
        (num, false)
    } else {
        (0.0, true)
    }
}

/// MS-ADPCM music player using the XACT wave bank.
///
/// This ports the XACT track lifecycle: `AudioTracks[i]` are the rodio [`Sink`]s,
/// `musicFade[i]` is `Main.musicFade`, and `newMusic`/`curMusic` follow
/// `Main.UpdateAudio` (`Main.cs:11320-11934`).
impl Default for MusicSystem {
    /// The content-less default (`|Audio::new(None)|` pair): no bank decode.
    fn default() -> Self {
        Self::new(None)
    }
}

pub struct MusicSystem {
    wavebank_path: Option<PathBuf>,
    /// `Music_{id}` → wave bank entry index, from `Sound Bank.xsb`.
    wave_indices: HashMap<u32, usize>,
    /// `Main.curMusic` / `Main.newMusic`. Public for the front-end tick's
    /// observability (BUG-01): the decision half runs without an audio
    /// device, so `cur_music` is the track the menus play.
    pub cur_music: u32,
    new_music: u32,
    /// `Main.musicFade[0..MAX_MUSIC]`.
    music_fade: Vec<f32>,
    /// `Main.musicNoCrossFade[0..MAX_MUSIC]` (`Main.cs:1452`): the persistent
    /// no-cross-fade flags. The fade scan only sets `[51]` when
    /// `lastMusicPlayed == 50` (`:12498-12501`); the menu tail turns it into
    /// `music_fade[newMusic] = 1f` only when that track is selected
    /// (`:12785-12788`). AUDIT-4 c3980-c3986.
    music_no_cross_fade: Vec<bool>,
    /// `AudioTracks[0..MAX_MUSIC]`; `Some` while a track is loaded/playing.
    tracks: Vec<Option<rodio::Sink>>,
    handle: Option<rodio::OutputStreamHandle>,
    /// `Main.dayMusic` / `Main.ugMusic`.
    day_music: u32,
    ug_music: u32,
    /// `Main._musicSilencerCounter` (`Main.cs:11812-11824`): 0 → no silence,
    /// ramps to 240 while a silence music box is active; every common-track
    /// volume is scaled by `1 - (counter/240)^2` and `curMusic` only drops to
    /// 0 at the top of the ramp.
    music_silencer_counter: i32,
    /// `Main.lastMusicPlayed`.
    last_music_played: u32,
    /// `Main._rainbowBoulderMusicFramesCounter` (`Main.cs:2715`): set to 6
    /// while the 1047 RainbowBoulder is drawn (`:33516`), decremented once
    /// per draw frame (`:63530-63534`).
    rainbow_boulder_music_frames: i32,
    /// `Main._finishedRainbowBoulderStart` (`Main.cs:2717`).
    finished_rainbow_boulder_start: bool,
    /// `LegacyAudioSystem.TrackLoopCounts` (`LegacyAudioSystem.cs:29`):
    /// incremented on each `Play`, reset on the stop arm (`:341`).
    track_loop_counts: Vec<u32>,
    /// `Main.swapMusic` (`Main.cs:1210`): toggled by the Party Girl's
    /// [`Self::toggle_swap_music`] (`Main.cs:41113-41120`), reset at the
    /// front end (`Main.cs:11354-11357`). Flips the ladder gate
    /// (`Main.cs:11359-11377`). AUDIT-3 c0457.
    swap_music: bool,
    /// `NPC.MoonLordCountdown` / `NPC.MaxMoonLordCountdown` — the statics
    /// the `UpdateAudio` attenuation block reads (`Main.cs:11793-11811`).
    /// Fed through [`Self::set_moon_lord_countdown`]; the 0/0 default keeps
    /// the block skipped (the C# `> 0` guard). AUDIT-3 c0458.
    moon_lord_countdown: i32,
    max_moon_lord_countdown: i32,
}

impl MusicSystem {
    pub fn new(content_dir: Option<&Path>) -> Self {
        let mut wave_indices = HashMap::new();
        let wavebank_path = content_dir.map(|c| c.join("Wave Bank.xwb"));
        if let Some(dir) = content_dir {
            match tr_content::XactSoundBank::load(&dir.join("Sound Bank.xsb")) {
                Ok(bank) => {
                    for (name, wave_bank, track) in &bank.cues {
                        if let Some(id) = name
                            .strip_prefix("Music_")
                            .and_then(|n| n.parse::<u32>().ok())
                        {
                            // `Wave Bank.xwb` is the only bank the port opens;
                            // a cue that names another bank would resolve to
                            // the wrong entry here, so refuse it explicitly
                            // (a19-content-audio-codec-5) instead of silently
                            // dropping the parsed index.
                            if *wave_bank != 0 {
                                log::warn!(
                                    "music: cue {name} names wave bank {wave_bank} \
                                     (only bank 0 is opened)"
                                );
                                continue;
                            }
                            wave_indices.insert(id, *track as usize);
                        }
                    }
                    log::info!("music: {} cue indices loaded", wave_indices.len());
                }
                Err(e) => log::warn!("music: cannot read the sound bank ({e:#})"),
            }
        }
        let mut music_fade = vec![0.0; MAX_MUSIC];
        // AUDIT-4 c3977 — `Main.cs:6733` (`Main.Initialize`): `musicFade[50] = 1f;`.
        // The first `UpdateAudio` scan then sets `lastMusicPlayed = 50` and arms
        // `musicNoCrossFade[51]`, so title 51 starts at fade 1.0.
        music_fade[50] = 1.0;
        Self {
            wavebank_path,
            wave_indices,
            cur_music: 0,
            new_music: 0,
            music_fade,
            music_no_cross_fade: vec![false; MAX_MUSIC],
            tracks: (0..MAX_MUSIC).map(|_| None).collect(),
            handle: None,
            day_music: 0,
            ug_music: 0,
            music_silencer_counter: 0,
            last_music_played: 0,
            rainbow_boulder_music_frames: 0,
            finished_rainbow_boulder_start: false,
            track_loop_counts: vec![0; MAX_MUSIC],
            swap_music: false,
            moon_lord_countdown: 0,
            max_moon_lord_countdown: 0,
        }
    }

    /// Set the global audio handle after initialization.
    pub fn set_handle_from_system(handle: rodio::OutputStreamHandle) {
        *MUSIC_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
    }

    /// `Main.swapMusic = !Main.swapMusic` (`NPCChatText_PartyGirlSwapMusic`,
    /// `Main.cs:41113-41120`; the chat interaction is `PartyGirlMusicSwap`,
    /// `NPCInteractions.cs:372-388`). Flips the ladder gate
    /// (`Main.cs:11359-11377`); [`Self::decide_ladder`] resets it at the
    /// front end (`Main.cs:11354-11357`). AUDIT-3 c0457.
    pub fn toggle_swap_music(&mut self) {
        self.swap_music = !self.swap_music;
    }

    /// The current `Main.swapMusic` relay (UI/test observability).
    pub fn swap_music(&self) -> bool {
        self.swap_music
    }

    /// `Main.ShouldPlayRainbowBoulderMusic` (`Main.cs:3229`).
    pub fn should_play_rainbow_boulder_music(&self) -> bool {
        self.rainbow_boulder_music_frames > 0
    }

    /// `Main._finishedRainbowBoulderStart` (`Main.cs:2717`).
    pub fn rainbow_boulder_started(&self) -> bool {
        self.finished_rainbow_boulder_start
    }

    /// One draw frame's `_rainbowBoulderMusicFramesCounter` tick: the
    /// decrement at `Main.cs:63530-63534` (head of `DoDraw`), then the
    /// `= 6` of the 1047 draw arm (`:33516`, later in the same draw).
    pub fn count_rainbow_boulder_draw(&mut self, drawn: bool) {
        if self.rainbow_boulder_music_frames > 0 {
            self.rainbow_boulder_music_frames -= 1;
        }
        if drawn {
            self.rainbow_boulder_music_frames = 6;
        }
    }

    /// `Main.RainbowBoulderMusicPlayCallback` (`Main.cs:63313-63323`): the
    /// 102 play callback (`SetPlayCallback(102, ...)`, `:11087`). On the
    /// second start (`sequentialTimesPlayed >= 1`) the intro hands over to
    /// the loop 103 (`_finishedRainbowBoulderStart = true`).
    fn rainbow_boulder_music_play_callback(&mut self) {
        const TRACK_INDEX: usize = 102;
        let sequential_times_played = self.track_loop_counts[TRACK_INDEX];
        self.music_fade[TRACK_INDEX] = 1.0;
        self.finished_rainbow_boulder_start = sequential_times_played >= 1;
        if self.finished_rainbow_boulder_start {
            self.music_fade[TRACK_INDEX] = 0.0;
            self.cur_music = 103;
            self.music_fade[self.cur_music as usize] = 1.0;
        }
    }

    /// Wire the `NPC.MoonLordCountdown` / `NPC.MaxMoonLordCountdown` statics
    /// into the `UpdateAudio` attenuation block (`Main.cs:11793-11811`).
    /// The producer (`app/frame/world.rs`'s `music_phase`) passes
    /// `world.moon_lord_countdown` / `world.max_moon_lord_countdown` each
    /// frame; the 0/0 default keeps the block skipped like the C# `> 0`
    /// guard. AUDIT-3 c0458.
    pub fn set_moon_lord_countdown(&mut self, countdown: i32, max: i32) {
        self.moon_lord_countdown = countdown;
        self.max_moon_lord_countdown = max;
    }

    /// `Main.cs:11354-11377`: the two-ladder swap gate.
    /// `bool flag = drunkWorld && !remixWorld && !getGoodWorld;`
    /// `if (swapMusic) { flag ? DecideOnNewMusic : DecideOnTOWMusic }`
    /// `else if (!gameMenu & flag) DecideOnTOWMusic else DecideOnNewMusic;`
    /// and the front end clears `swapMusic` first (`:11354-11357`).
    fn decide_ladder(&mut self, env: MusicEnv, rand: &mut tr_core::UnifiedRandom) {
        // `Main.cs:11354-11357` — `if (gameMenu) swapMusic = false;`.
        if env.menu {
            self.swap_music = false;
        }
        // `Main.cs:11358` — `flag = drunkWorld && !remixWorld && !getGoodWorld`.
        let flag = env.drunk && !env.remix_world && !env.get_good;
        // `Main.cs:11359-11377`.
        let tow = if self.swap_music {
            !flag
        } else {
            !env.menu && flag
        };
        if tow {
            self.decide_tow_music(env);
            // `Main.cs:12448-12455`: both moon-event overrides stand OUTSIDE
            // the TOW else-if chain, so they overrun whichever arm returned
            // (both pick OtherworldInvasion 82). Applying them here mirrors
            // the normal ladder's wrapper tail (`:13247-13254`).
            if (env.moon_tail_band || env.remix_world) && env.pumpkin_moon {
                self.new_music = 82;
            }
            if (env.moon_tail_band || env.remix_world) && env.snow_moon {
                self.new_music = 82;
            }
        } else {
            self.decide_new_music_rng(env, rand);
        }
    }

    /// `LegacyAudioSystem.IsTrackPlaying` — the sink is still playing (music
    /// loops; the one-shot intro tracks `Music_50` / `Music_102` stop it once
    /// their buffer drains).
    fn is_track_playing(&self, i: usize) -> bool {
        self.tracks
            .get(i)
            .and_then(Option::as_ref)
            .is_some_and(|sink| !sink.empty())
    }

    /// `Main.UpdateAudio`, minus the focus-pause special (research/32 D12).
    /// Call once per frame. `rand` is the shared `Main.rand` stand-in
    /// (`rngs.global()`): the 1/18 and 4/31 alternates draw
    /// `Main.rand.Next(2)` (`Main.cs:13109`/`:13216`) and therefore advance
    /// the live stream; the `NPC.MoonLordCountdown` attenuation
    /// (`Main.cs:11793-11811`) reads [`Self::set_moon_lord_countdown`].
    ///
    /// AUDIT-19 `a19-audio-music-env-16` — the ONE declared deviation of this
    /// method: the C# computes `allowMusic = FocusHelper.AllowMusic`
    /// (`Main.cs:11340-11349`) and (a) calls `audioSystem.PauseAll()` /
    /// `SoundEngine.StopAmbientSounds()` and skips `ResumeAll` while
    /// unfocused, (b) threads `allowMusic` into `UpdateCommonTrack` and both
    /// ambient calls (`:11861`/`:11889`/`:11901`), and (c) resumes a paused
    /// ambient cue on `IsPaused & gameIsActive` (`LegacyAudioSystem.cs:237-241`).
    /// This port pins it true at all three sites (the `update_common_track`
    /// call below, the two ambient state calls) and never pauses a sink:
    /// an unfocused window keeps playing music where vanilla pauses. That is
    /// the research/32 D12 focus-pause deviation, recorded as accepted
    /// (`docs/ANALYSIS.md:28017`, "the audio focus gates ... are deferred") — it
    /// is NOT a defect. Wiring it up needs the app's
    /// `WindowEvent::Focused` flag threaded into `MusicEnv` (`app/mod.rs`
    /// `self.music.update(..)` + `app/frame/world.rs`) together with a
    /// `PauseAll`/`ResumeAll` sink pass, so all three sites change at once.
    pub fn update(&mut self, env: MusicEnv, rand: &mut tr_core::UnifiedRandom) {
        // The decision half runs wherever an audio device is absent (the
        // headless/screenshot builds decide the track and fall through), so
        // `cur_music` is observable without rodio — only the fade/volume
        // loop below needs the device.
        self.decide_ladder(env, rand);
        // `Main.cs:11379-11781`: the box chain sits in `UpdateAudio` AFTER
        // the decision half — the box wins over every world branch including
        // the bosses. `MusicBoxSilence` does NOT zero `newMusic` here: C#
        // only sets `flag2` (:11782-11785) and lets the 240-frame
        // `_musicSilencerCounter` fade the track out below.
        self.apply_music_box_override(&env);
        // `Main.cs:11786-11789`: the user's zero music volume is forced AFTER
        // the box chain, so a playing box cannot re-enable music at zero
        // volume (the old order inverted this).
        if env.music_volume == 0.0 {
            self.new_music = 0;
        }
        self.cur_music = self.new_music;

        // `Main.cs:11793-11811` — the `NPC.MoonLordCountdown` attenuation:
        // `num = (countdown/max)^2`, `Lerp(0, 1, num)` above 20 % (the
        // identity for the 0..1 square), zero + `curMusic = 0` at or below
        // 20 %, and the `countdown == 1` fade reset. `num` is the shared
        // common-track multiplier the silencer ramp below also scales
        // (`:11812-11828`).
        let mut common_attenuation = 1.0f32;
        if self.moon_lord_countdown > 0 {
            let (num, silence) = moon_lord_countdown_factor(
                self.moon_lord_countdown,
                self.max_moon_lord_countdown,
            );
            common_attenuation = num;
            if silence {
                self.cur_music = 0;
            }
            if self.moon_lord_countdown == 1
                && self.cur_music >= 1
                && (self.cur_music as usize) < MAX_MUSIC
            {
                self.music_fade[self.cur_music as usize] = 0.0;
            }
        }

        // `Main.cs:11812-11824`: the silence-box ramp.
        const SILENCER_FRAMES: i32 = 240;
        self.music_silencer_counter += if env.music_box_silence { 1 } else { -1 };
        self.music_silencer_counter = self.music_silencer_counter.clamp(0, SILENCER_FRAMES);
        if self.music_silencer_counter > 0 {
            let ramp = self.music_silencer_counter as f32 / SILENCER_FRAMES as f32;
            let ramp2 = ramp * ramp;
            common_attenuation *= 1.0 - ramp2;
            if ramp2 == 1.0 {
                self.cur_music = 0;
            }
        }

        if self.handle.is_none() {
            self.handle = MUSIC_HANDLE.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if self.handle.is_none() {
                return;
            }
        }

        let is_main_track_audible = self
            .music_fade
            .get(self.cur_music as usize)
            .is_some_and(|f| *f > 0.25);

        for i in 1..MAX_MUSIC {
            // Only loaded cues have an `AudioTrack`.
            if !self.wave_indices.contains_key(&(i as u32)) {
                continue;
            }
            // `Main.cs:11842-11908`: the switch's `case 28`/`case 45` arms
            // are the AMBIENT cues below — the default `UpdateCommonTrack`
            // path never touches them (the earlier port ran both, doubling
            // the fade step; W4-d130 final).
            if i == 28 || i == 45 {
                continue;
            }
            let mut volume = self.music_fade[i] * env.music_volume * common_attenuation;
            if (62..=88).contains(&i) {
                volume *= 0.9;
            } else if i == 52 {
                volume *= 1.15;
                if volume > 1.0 {
                    volume = 1.0;
                }
            }
            if i == self.cur_music as usize {
                self.update_common_track(true, i, volume);
            } else {
                self.update_common_track_toward_stopping(i, volume, is_main_track_audible);
            }
        }

        // `Main.cs:11842-11897`: the two AMBIENT cues — the rain loop (28)
        // while ZoneRain and not ZoneSnow, the wind loop (45) while
        // |windSpeed| >= 20/50 and SurfaceAtmospherics. They ride
        // `UpdateAmbientCueState`/`UpdateAmbientCueTowardStopping`
        // (`LegacyAudioSystem.cs:216-277`), NOT the common-track pair: the
        // system volume is `Main.ambientVolume * <weather factor>` and the
        // fade is `Main.musicFade[i]` — the two multiply only at the sink
        // (`SetVariable("Volume", trackVolume * systemVolume)`).
        let rain_system = env.ambient_volume * ambience_rain_factor(&env);
        if env.zone_rain && !env.zone_snow {
            // `:11859-11861`: `UpdateAmbientCueState(i, allowMusic, ...)`.
            self.update_ambient_cue_state(28, true, rain_system);
        } else {
            // `:11560-11562`: the 0.005 stopping speed.
            self.update_ambient_cue_toward_stopping(28, 0.005, rain_system);
        }
        let wind_system = env.ambient_volume * ambience_wind_factor(&env);
        if ambience_wind_plays(&env) {
            self.update_ambient_cue_state(45, true, wind_system);
        } else {
            self.update_ambient_cue_toward_stopping(45, 0.005, wind_system);
        }
    }

    /// `Main.UpdateAudio_DecideOnNewMusic`, reduced to the states this port models:
    /// boss, underground (`Main.ugMusic`), rain, surface day (`Main.dayMusic`) and
    /// night. The biome branches (`Main.cs:12955-13160`) need `SceneMetrics` and are
    /// left for when those zones exist.
    ///
    /// W4-f40 FINAL census — the LANTERN NIGHT has NO music track: `MusicID.cs`
    /// (105 tracks, whole read) carries no Lantern entry; the whole
    /// `UpdateAudio_DecideOnNewMusic` ladder (`Main.cs:12458-13255`) has zero
    /// `LanternNight`/`LanternsUp` branches (the town arm `flag23` `:12482` is
    /// `TownNPCCount >= 3 && !ZoneShadowCandle`, NOT the lanterns); the
    /// `LanternNightActive` field (`Main.cs:219`) is fed only into
    /// `SetBackColor` (`:58323`/`:63684`), which never reads it — write-only,
    /// dead. A lantern night plays the ordinary night track 3 (or town 47
    /// with 3+ town NPCs) — AMBIENT-ONLY, nothing to port.
    fn decide_new_music_rng(
        &mut self,
        env: MusicEnv,
        rand: &mut tr_core::UnifiedRandom,
    ) {
        // `float num = 0; for (i…) if (musicFade[i] > num) { num = musicFade[i];
        // if (num == 1f) lastMusicPlayed = i; }` (`Main.cs:12486-12497`). The
        // `>`-only assignment keeps the FIRST index that reaches 1.0, and the
        // field only ever moves forward within a frame — `max_by` returned the
        // LAST equal maximum instead (AUDIT-19 `a19-audio-music-env-11`).
        // AUDIT-3 c0459: the scan runs BEFORE the `musicVolume == 0` return
        // (`Main.cs:12486-12501` precedes `:12714-12718`), so a muted frame
        // still updates `lastMusicPlayed` and the 50 -> 51 no-cross-fade flag.
        {
            let mut num = 0.0f32;
            let mut last = self.last_music_played;
            for (i, fade) in self.music_fade.iter().enumerate() {
                if *fade > num {
                    num = *fade;
                    if num == 1.0 {
                        last = i as u32;
                    }
                }
            }
            self.last_music_played = last;
        }
        // `if (lastMusicPlayed == 50) musicNoCrossFade[51] = true;`
        // (`Main.cs:12498-12501`): a PERSISTENT bool flag, not a fade write.
        // The fade jump happens only in the menu tail when the selected
        // `newMusic` carries the flag (`:12785-12788`). It runs ahead of the
        // volume gate, like the C# (AUDIT-3 c0459, AUDIT-4 c3980-c3986).
        if self.last_music_played == 50 {
            self.music_no_cross_fade[51] = true;
        }
        // `if (Main.musicVolume == 0f) Main.newMusic = 0;` (`Main.cs:12714-12718`)
        if env.music_volume == 0.0 {
            self.new_music = 0;
            return;
        }

        // `if (Main.gameMenu)` (`Main.cs:12714-12796`) — the front-end
        // ladder, an exclusive arm that returns BEFORE the moon tail
        // (the C# `return` at `:12531` skips it too). The vanilla's
        // `netMode == 2` (`newMusic = 0`) tail is unreachable: the port
        // is single-player.
        if env.menu {
            let flags = env.menu_flags;
            self.new_music = if flags.contains(tr_core::seeds::SeedFlags::DRUNK) {
                if flags.contains(tr_core::seeds::SeedFlags::REMIX) {
                    70 // `remixWorldGen` (`:12725`)
                } else if shimmer_ocean_generation(flags) {
                    // W4-g22 MENU-FINAL — `Main.onlyShimmerOceanWorldsGeneration`
                    // (`:12729-12732`): drunk + anniversary WITHOUT remix/
                    // everything/bees (the property, `Main.cs:2885-2895`)
                    // plays OtherworldSnow (72). The property's gates are
                    // pure flag tests — ported as `shimmer_ocean_generation`.
                    72
                } else if env
                    .menu_micro_flags
                    .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM)
                {
                    // W4-g22 MENU-FINAL — `Main.vampireSeed` (`:12733-12736`):
                    // the vampirism micro seed (`WorldGen.cs:537-540`) plays
                    // OtherworldCrimson (75).
                    75
                } else if flags.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES) {
                    86 // `notTheBeesWorld` (`:12737-12740`)
                } else {
                    60 // the plain drunk title (`:12741-12744`)
                }
            } else if flags.contains(tr_core::seeds::SeedFlags::REMIX) {
                8 // `remixWorldGen` outside drunk (`:12746-12749`)
            } else if env.menu_credits {
                // W4-g22 MENU-FINAL — `Main.menuMode == 3000` (`:12750-12753`):
                // the credits page plays JourneysEnd (89); the port's
                // `Page::Credits` feeds `menu_credits`.
                89
            } else if flags.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY) {
                11 // `tenthAnniversaryWorldGen` (`:12754-12757`)
            } else {
                // `Main.cs:12758-12789`: the title tail — playOldTile 6, the
                // async-load intro 50, then the TitleMusicStyle switch (Old 6,
                // Console 60, default 51) behind the `!IsTrackPlaying(50)` gate,
                // with the `musicNoCrossFade[newMusic]` fade jump inside the
                // selected arm (AUDIT-4 c3988/c3989).
                let style = env.title_music_style;
                if env.play_old_tile && style == TitleMusicStyle::Current {
                    self.new_music = 6;
                } else if !env.async_load_complete
                    && (style == TitleMusicStyle::Current
                        || (style == TitleMusicStyle::Random
                            && env.title_music_style_random == TitleMusicStyle::Current))
                {
                    self.new_music = 50;
                } else if !self.is_track_playing(50) {
                    let resolved = if style == TitleMusicStyle::Random {
                        env.title_music_style_random
                    } else {
                        style
                    };
                    self.new_music = match resolved {
                        TitleMusicStyle::Console => 60,
                        TitleMusicStyle::Old => 6,
                        _ => 51,
                    };
                    if self
                        .music_no_cross_fade
                        .get(self.new_music as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        self.music_fade[self.new_music as usize] = 1.0;
                    }
                }
                // else: `IsTrackPlaying(50)` true leaves `newMusic` untouched
                // (the C# static keeps its previous value).
                self.new_music
            };
            return;
        }
        // `:12803-12809` (W4-f33, AUDIT-4 c3991/c3992): CreditsRoll 89 and the
        // Torch God minigame 101 are arms of the SAME else-if chain as the
        // world ladder — not early returns — so the moon-event tail
        // (`:13247-13254`) still overrides them to 30/32 when it applies.
        if env.credits_roll {
            self.new_music = 89;
        } else if env.in_torch_god_minigame {
            self.new_music = 101;
        } else {
            self.decide_world_music(env, rand);
        }
        // `:13247-13254` — the moon-event tail: two plain `if`s AFTER the
        // whole else-if chain, so the event tracks override EVERY world
        // pick including the bosses (the pumpking/ice-queen fight music
        // 97/98 only plays once the view drops below the surface band).
        // Gate: `screenPosition.Y/16 < worldSurface + 10 || remixWorld`.
        // W4-f39 closeout: the port's early-return ladder kept these out
        // of reach; the wrapper runs them verbatim.
        if (env.moon_tail_band || env.remix_world) && env.pumpkin_moon {
            self.new_music = 30;
        }
        if (env.moon_tail_band || env.remix_world) && env.snow_moon {
            self.new_music = 32;
        }
    }

    /// Test-only entry with a fixed seed-1 `Main.rand` stand-in, so the
    /// pre-existing code-only tests that call `decide_new_music` keep their
    /// signature. Production always draws the live stream via
    /// [`Self::decide_new_music_rng`].
    #[cfg(test)]
    fn decide_new_music(&mut self, env: MusicEnv) {
        let mut rand = tr_core::UnifiedRandom::new(1);
        self.decide_new_music_rng(env, &mut rand);
    }

    /// `Main.UpdateAudio_DecideOnTOWMusic` (`Main.cs:11936-12456`): the
    /// Otherworld ("TOW") ladder. It normally runs on a drunk, non-remix,
    /// non-For-the-Worthy world (`Main.cs:11358-11377`); the Party Girl's
    /// `swapMusic` toggle can also run it on any other world, so the
    /// `Main.remixWorld` arms are live (and ported below). The boss scan's per-type table is keyed through
    /// [`tow_boss_music`] from the TOW scan ([`tow_boss_slot`] /
    /// [`tow_boss_track`]); the normal-ladder `boss_music` is not consulted
    /// (A09-0336). The credits-roll
    /// arm (89) heads the TOW chain too (`:12142-12145`), and the front end
    /// never runs this ladder (`Main.gameMenu` resets `swapMusic`,
    /// `:11354-11377`).
    fn decide_tow_music(&mut self, env: MusicEnv) {
        // `:12131-12134`.
        if env.music_volume == 0.0 {
            self.new_music = 0;
            return;
        }
        // `:12142-12145` — the credits roll outranks the Torch God arm (87).
        if env.credits_roll {
            self.new_music = 89;
            return;
        }
        // `:12146-12149`.
        if env.in_torch_god_minigame {
            self.new_music = 87;
            return;
        }
        // `:11967-12068`, `:12150-12217` — the TOW boss scan's own type table
        // (`num2` slot → track, AUDIT-4 c3993): the normal-ladder
        // `boss_music` track is NOT invertible (Destroyer segments 135/136
        // and Skeletron Prime arms 128-131 share their head's normal track
        // but have no TOW case → generic 81 if `boss` else skipped).
        if let Some(tow) = env.tow_boss_music {
            self.new_music = tow;
            return;
        }
        // A09-0336 — no legacy `boss_music` fallback: the normal-ladder track
        // is not invertible (Destroyer segments 135/136, Skeletron Prime arms
        // 128-131 and Skeletron hands 36 share their head's track but have no
        // TOW slot). Production feeds `tow_boss_music` from the real TOW scan
        // (`tow_boss_slot`, including the generic-boss slot-1 arm), so when it
        // is None the scan skipped those NPCs and the zone ladder continues.
        // `Main.cs:12039-12056`, `:12158-12217`: every invasion group
        // (1/2/3/4/-3) re-slots into the flag10/flag9/flag12/flag13 arms,
        // all of which select OtherworldInvasion (82).
        if env.invasion_music.is_some() {
            self.new_music = 82;
            return;
        }
        // `:12218-12221` — the eclipse surface arm.
        if env.eclipse && env.center_y < env.surface_band_px {
            self.new_music = 79;
            return;
        }
        // `:12222-12225` — the eclipse remix arm (live under `swapMusic`).
        if env.eclipse && env.remix_world {
            self.new_music = 79;
            return;
        }
        // `:12226-12229` — the remix blood-moon depth arm: RAW
        // `rockLayer*16` (`rock_layer_px`), `<= UnderworldLayer*16` is
        // `!env.underworld`.
        if env.remix_world
            && env.blood_moon
            && !env.crimson
            && !env.corrupt
            && env.center_y > env.rock_layer_px
            && !env.underworld
        {
            self.new_music = 79;
            return;
        }
        // `:12230-12233` — the remix blood-moon centre-X band arm (below the
        // underworld line, `Center.X/16` inside `maxTilesX*0.37+50 ..
        // maxTilesX*0.63`).
        if env.remix_world
            && env.blood_moon
            && env.underworld
            && env.center_x / 16.0 > env.max_tiles_x * 0.37 + 50.0
            && env.center_x / 16.0 < env.max_tiles_x * 0.63
        {
            self.new_music = 79;
            return;
        }
        // `:12234-12237`.
        if env.shimmer {
            self.new_music = 72;
            return;
        }
        // `:12238-12241`.
        if env.sandstorm {
            self.new_music = 66;
            return;
        }
        // `:12242-12245`.
        if env.underworld {
            self.new_music = 71;
            return;
        }
        // `:12246-12249`.
        if env.space_band {
            self.new_music = 70;
            return;
        }
        // `:12250-12253`.
        if env.temple_wall {
            self.new_music = 69;
            return;
        }
        // `:12254-12257`.
        if env.dungeon {
            self.new_music = 69;
            return;
        }
        // `:12258-12261` — the identical mushroom expression to `:12963`.
        if env.mushroom_bg {
            self.new_music = 68;
            return;
        }
        // `:12262-12294` — the evil biomes (Otherworld Corrupt/Crimson).
        if env.corrupt {
            if env.crimson && env.blood_leads_evil {
                self.new_music = if env.underground_strict { 76 } else { 75 };
            } else if env.underground_strict {
                self.new_music = 74;
            } else {
                self.new_music = 73;
            }
            return;
        }
        if env.crimson {
            self.new_music = if env.underground_strict { 76 } else { 75 };
            return;
        }
        // `:12295-12302`.
        if env.meteor {
            self.new_music = 79;
            return;
        }
        if env.graveyard {
            self.new_music = 79;
            return;
        }
        // `:12303-12313` — the jungle, with the remix surface arm (live
        // under `swapMusic`).
        if env.jungle {
            self.new_music = if env.remix_world && env.center_y < env.surface_band_px {
                70
            } else {
                86
            };
            return;
        }
        // `:12314-12342` — the snow, with the remix bands (`rockLayer*16 +
        // screenHeight/2` = `rock_band_px`, `worldSurface*16 + screenHeight/2`
        // = `surface_band_px`).
        if env.snow {
            if env.remix_world {
                self.new_music = if env.center_y < env.rock_band_px {
                    if env.center_y <= env.surface_band_px {
                        70
                    } else {
                        77
                    }
                } else {
                    72
                };
            } else {
                self.new_music = if env.underground_strict { 77 } else { 72 };
            }
            return;
        }
        // `:12343-12380` — below the surface and NOT ocean: the remix deep
        // band (`Center.Y >= rockLayer*16 + screenHeight/2` = `rock_band_px`)
        // picks underground desert 66 / rain 62 / hallow 88 / desert 66 /
        // else 62; otherwise hallow 78, underground desert 66, else the
        // Otherworld underground 65.
        if env.underground && !env.ocean {
            if env.remix_world && env.center_y >= env.rock_band_px {
                if env.underground_desert {
                    self.new_music = 66;
                } else if env.rain {
                    self.new_music = 62;
                } else if env.hallow {
                    self.new_music = 88;
                } else if env.desert {
                    self.new_music = 66;
                } else {
                    self.new_music = 62;
                }
            } else if env.hallow {
                self.new_music = 78;
            } else if env.underground_desert {
                self.new_music = 66;
            } else {
                self.new_music = 65;
            }
            return;
        }
        // `:12381-12391`.
        if env.day && env.hallow {
            self.new_music = if env.rain { 62 } else { 88 };
            return;
        }
        // `:12392-12402`.
        if env.storm {
            self.new_music = if env.blood_moon { 79 } else { 62 };
            return;
        }
        // `:12403-12413`.
        if env.ocean {
            self.new_music = if env.blood_moon { 79 } else { 67 };
            return;
        }
        // `:12414-12417`.
        if env.desert {
            self.new_music = 66;
            return;
        }
        // `:12418-12421` — the remix surface tail (live under `swapMusic`).
        if env.remix_world {
            self.new_music = 70;
            return;
        }
        // `:12422-12432` — day: rain 62, clear 63.
        if env.day {
            self.new_music = if env.rain { 62 } else { 63 };
            return;
        }
        // `:12433-12447` — night: blood 79, rain/clear 64. The moon tail
        // (`:12448-12455`, both 82) is applied by the `decide_ladder` wrapper
        // so it stays reachable over every early return.
        self.new_music = if env.blood_moon { 79 } else { 64 };
    }

    /// The world half of the ladder (`:12458-13255`) — every arm returns,
    /// so the caller's moon tail (`:13247-13254`) runs over the pick.
    fn decide_world_music(&mut self, env: MusicEnv, rand: &mut tr_core::UnifiedRandom) {
        if let Some(boss) = env.boss_music {
            // The boss-flag ladder: the event tracks (the mech bosses 34/24/
            // 57/58, Deerclops 38, Queen Slime 56, the twins/pillars…) sit
            // between King Slime's 93 (flag19, `Main.cs:12851-12854`) and the
            // generic `boss` 5 (flag, `:12863-12866`). The port has 22 boss
            // kinds, so the field is fed from [`boss_music_track`] (the C#
            // `switch (npc[j].type)` at `:12514-12600` — AUDIT-19
            // `a19-audio-music-ladder-11`); the old "none of those NPCs exist"
            // note was stale.
            self.new_music = boss;
            return;
        }
        // `:12819-12822` / `:12867-12870`: the martian (group 4 → slot 9 →
        // flag10 → 37) and frost-legion (group 2 → slot 3 → flag4 → 13)
        // invasion arms sit ABOVE the Rainbow Boulder arm (`:12895`); the
        // pirate/goblin/Old One's Army arms (`:12899-12909`) sit BELOW it.
        if let Some(track) = env.invasion_music {
            if matches!(track, 37 | 13) {
                self.new_music = track;
                return;
            }
        }
        // `Main.cs:12895-12898`: `else if (ShouldPlayRainbowBoulderMusic)
        // { newMusic = (_finishedRainbowBoulderStart ? 103 : 102); }`.
        if env.rainbow_boulder_music {
            self.new_music = if env.rainbow_boulder_finished { 103 } else { 102 };
            return;
        }
        // `:12899-12909` — `flag9` pirate 35, `flag12` goblin 39,
        // `flag13` Old One's Army 41.
        if let Some(track) = env.invasion_music {
            self.new_music = track;
            return;
        }
        // `:12911`/`:12915`: the TWO eclipse arms — the surface one
        // (`!remixWorld` && centre above `worldSurface*16 + screenHeight/2`)
        // and the remix one (centre below the RAW `rockLayer*16`, no
        // `+ screenHeight/2` — `rock_layer_px`).
        if env.eclipse {
            if !env.remix_world && env.center_y < env.surface_band_px {
                self.new_music = 27;
                return;
            }
            if env.remix_world && env.center_y > env.rock_layer_px {
                self.new_music = 27;
                return;
            }
        }
        // `:12919-12921`: the Slime Rain event track 48 (`flag24`,
        // `Main.slimeRain` at `:12200`) — `!ZoneGraveyard && (!bloodMoon ||
        // dayTime)` and the surface gate.
        // (W4-f39 co-lane compose, d130 retire phase.)
        if env.slime_rain
            && !env.graveyard
            && (!env.blood_moon || env.day)
            && env.center_y < env.surface_band_px
        {
            self.new_music = 48;
            return;
        }
        // `Main.cs:12923-12930` — the remix-world blood-moon arms, sited
        // between the slime-rain 48 arm above and the shimmer arm below.
        // The depth compare is the RAW `rockLayer*16` (`rock_layer_px`).
        // `!env.underworld` is the C# `Center.Y <= UnderworldLayer*16`.
        if env.remix_world
            && env.blood_moon
            && !env.corrupt
            && !env.crimson
            && env.center_y > env.rock_layer_px
            && !env.underworld
        {
            self.new_music = 2;
            return;
        }
        // `Main.cs:12927-12930` — the second arm: below the underworld line
        // and `Center.X/16` inside `maxTilesX*0.37+50 .. maxTilesX*0.63`
        // (no corrupt/crimson guard in C#).
        if env.remix_world
            && env.blood_moon
            && env.underworld
            && env.center_x / 16.0 > env.max_tiles_x * 0.37 + 50.0
            && env.center_x / 16.0 < env.max_tiles_x * 0.63
        {
            self.new_music = 2;
            return;
        }
        // `:12931`: the shimmer zone.
        if env.shimmer {
            self.new_music = 91;
            return;
        }
        // `flag23` (`:12482`): `TownNPCCount >= 3 && !ZoneShadowCandle` —
        // the town day 46 / night 47 tracks (`:12935`/`:12939`) and the
        // graveyard cut. The two arms are NOT the same gate: the night arm
        // has no windy term and its underground view is not blood-moon-gated.
        let town = env.town_npcs >= 3 && !env.shadow_candle && !env.graveyard;
        // Day: `cloudAlpha == 0 && !_shouldUseWindyDayMusic` (`quiet_sky`
        // folds exactly those two) or the underground view.
        if town && env.day && (env.quiet_sky || env.underground) {
            self.new_music = 46;
            return;
        }
        if town && !env.day && ((!env.blood_moon && env.cloud_alpha == 0.0) || env.underground) {
            self.new_music = 47;
            return;
        }
        // `:12943`: the sandstorm.
        if env.sandstorm {
            self.new_music = 40;
            return;
        }
        // `:12947`: the underworld — `Center.Y > UnderworldLayer * 16`.
        if env.underworld {
            self.new_music = 36;
            return;
        }
        // `:12951`: the space band (`num5 < 1f`).
        if env.space_band {
            self.new_music = if env.day { 42 } else { 15 };
            return;
        }
        // `:12955`: the Lihzahd temple wall (87).
        if env.temple_wall {
            self.new_music = 26;
            return;
        }
        // `:12959`: the dungeon zone.
        if env.dungeon {
            self.new_music = 23;
            return;
        }
        // `:12963`: the mushroom background — `(bgStyle == 9 && surface) ||
        // undergroundBackground == 2`; the producer folds both terms.
        if env.mushroom_bg {
            self.new_music = 29;
            return;
        }
        // `:12967-12999`: the evil biomes — the corrupt arm splits on the
        // crimson lead, the underground/surface halves pick 33/10/8/16.
        if env.corrupt {
            if env.crimson && env.blood_leads_evil {
                self.new_music = if env.underground_strict { 33 } else { 16 };
            } else if env.underground_strict {
                self.new_music = 10;
            } else {
                self.new_music = 8;
            }
            return;
        }
        if env.crimson {
            self.new_music = if env.underground_strict { 33 } else { 16 };
            return;
        }
        // `:13000-13007`: the meteor and the graveyard.
        if env.meteor {
            self.new_music = 2;
            return;
        }
        if env.graveyard {
            self.new_music = 53;
            return;
        }
        // `Main.cs:13008`: the underground desert — `ZoneUndergroundDesert`
        // → track 61, between the graveyard and the surface desert arms.
        // The scene flag is the desert zone below the surface on a
        // sandstone/hardened-sand/223 wall with no house wall
        // (`SceneMetrics.cs:699`); W4-c33: the zone is live since S1-L-1
        // (`scene.rs::calculate_wall_zones`), so the 61 arm joins.
        if env.underground_desert {
            self.new_music = 61;
            return;
        }
        // `:13012`: the surface desert (the underground-desert arm
        // above owns the below-surface band).
        if env.desert {
            self.new_music = 21;
            return;
        }
        // `:13016-13057`: the jungle — the remix overrides (`:13018-13035`)
        // and the non-remix arm with the 54 band's 50-tile hysteresis above
        // the rock layer.
        if env.jungle {
            if env.remix_world {
                if env.center_y > env.rock_band_px {
                    self.new_music = 7;
                } else if self.new_music == 7 && env.center_y > env.jungle_deep_band_px {
                    self.new_music = 7;
                } else if env.center_y < env.surface_band_px {
                    self.new_music = if env.day { 42 } else { 15 };
                } else {
                    self.new_music = 54;
                }
            } else if env.center_y > env.rock_band_px {
                self.new_music = 54;
            } else if self.new_music == 54 && env.center_y > env.jungle_deep_band_px {
                self.new_music = 54;
            } else if env.storm && env.center_y < env.surface_band_px {
                self.new_music = 52;
            } else if env.day {
                self.new_music = 7;
            } else {
                self.new_music = 55;
            }
            return;
        }
        // `:13058-13079`: the snow — remix deep 14 / surface 42|15, else
        // underground 20 / surface 14.
        if env.snow {
            if env.underground_strict {
                self.new_music = if env.remix_world && env.center_y > env.rock_band_px {
                    14
                } else {
                    20
                };
            } else if env.remix_world {
                self.new_music = if env.day { 42 } else { 15 };
            } else {
                self.new_music = 14;
            }
            return;
        }
        if env.underground && (env.remix_world || !env.ocean) {
            // `:13082-13094`: the hallow's underground track — remix 9 at or
            // below the rock layer, else 11.
            if env.hallow {
                self.new_music = if env.remix_world && env.center_y >= env.rock_band_px {
                    9
                } else {
                    11
                };
                return;
            }
            // `Main.cs:13095`: alternate Underground (4) / UndergroundAlt (31).
            if self.ug_music == 0 {
                self.ug_music = 4;
            }
            if !self.is_track_playing(4) && !self.is_track_playing(31) {
                if self.music_fade[4] == 1.0 {
                    self.music_fade[31] = 1.0;
                }
                if self.music_fade[31] == 1.0 {
                    self.music_fade[4] = 1.0;
                }
                if rand.next_max(2) == 0 {
                    self.ug_music = 4;
                    self.music_fade[31] = 0.0;
                } else {
                    self.ug_music = 31;
                    self.music_fade[4] = 0.0;
                }
            }
            self.new_music = self.ug_music;
            // `:13122`: the remix-world underground MOOD override — inside
            // `remixWorld && rockLayer < Center.Y/16 < maxTilesY-350` (RAW
            // `rockLayer*16` = `rock_layer_px`) the plain Underground pair is
            // replaced by the rain 19 / desert 21 / windy 44 mood.
            if env.remix_world
                && env.center_y > env.rock_layer_px
                && env.center_y / 16.0 < env.max_tiles_y - 350.0
            {
                if env.rain {
                    self.new_music = 19;
                } else if env.desert {
                    self.new_music = 21;
                } else if env.windy_music {
                    self.new_music = 44;
                }
            }
            return;
        }
        // `:13139-13160`: the surface fallthrough — the daytime hallow, then
        // the storm pair (blood 2, else the storm track 52).
        if env.day && env.hallow {
            if env.storm {
                self.new_music = 52;
            } else if env.rain {
                self.new_music = 19;
            } else if env.windy_music && !env.remix_world {
                // AUDIT-19 `a19-xref-music-6`: the C# arm is
                // `_shouldUseWindyDayMusic && !remixWorld` (`Main.cs:13139-13156`).
                self.new_music = 44;
            } else {
                self.new_music = 9;
            }
            return;
        }
        if env.storm {
            self.new_music = if env.blood_moon { 2 } else { 52 };
            return;
        }
        // `:13169-13189`: the ocean bands — blood 2, the town pair, else the
        // ocean day 22 / night 43.
        if env.ocean {
            if env.blood_moon {
                self.new_music = 2;
            } else if env.town_npcs >= 3 && !env.shadow_candle {
                self.new_music = if env.day { 46 } else { 47 };
            } else {
                self.new_music = if env.day { 22 } else { 43 };
            }
            return;
        }
        // `:13191`: the remix surface pick, ahead of the day/night tail.
        if env.remix_world {
            self.new_music = if env.day { 42 } else { 15 };
            return;
        }
        // The surface tail (`:13189-13251`): night — blood moon 2, rain 19,
        // else OverworldNight 3.
        if !env.day {
            self.new_music = if env.blood_moon {
                2
            } else if env.rain {
                19
            } else {
                3 // OverworldNight
            };
            return;
        }
        // Day (`:13195-13240`): the rain morning split, then the 1/18
        // alternates with the windy-day override after the pick.
        if env.rain {
            self.new_music = if env.clock < 10800.0 { 59 } else { 19 };
            return;
        }
        if self.day_music == 0 {
            self.day_music = 1;
        }
        if !self.is_track_playing(1) && !self.is_track_playing(18) {
            self.day_music = if rand.next_max(2) == 0 { 1 } else { 18 };
        }
        self.new_music = self.day_music;
        // `:13149` — the windy-day override is gated `!_remixWorld`.
        if env.windy_music && !env.remix_world {
            self.new_music = 44;
        }
    }

    /// The `UpdateAudio` box chain (`Main.cs:11379-11781`) — the override
    /// pass that runs after the decision half; the box wins over every world
    /// branch including the bosses. `MusicBoxSilence` is NOT handled here:
    /// the C# only sets `flag2` (`:11782-11785`) and the 240-frame
    /// `_musicSilencerCounter` in [`Self::update`] fades the track out.
    fn apply_music_box_override(&mut self, env: &MusicEnv) {
        if env.music_box >= 0 {
            if let Some(track) = music_box_track(env.music_box) {
                self.new_music = track;
            }
        }
    }

    /// `LegacyAudioSystem.UpdateCommonTrack` (`LegacyAudioSystem.cs:292`).
    fn update_common_track(&mut self, active: bool, i: usize, total_volume: f32) {
        self.music_fade[i] += 0.005;
        if self.music_fade[i] > 1.0 {
            self.music_fade[i] = 1.0;
        }
        if !self.is_track_playing(i) && active {
            self.start_track(i, total_volume);
            // `LegacyAudioSystem.cs:308-312`: the play callback fires right
            // after `Play()`, with the pre-increment `TrackLoopCounts[i]`.
            if i == 102 {
                self.rainbow_boulder_music_play_callback();
            }
            self.track_loop_counts[i] += 1;
        } else if let Some(Some(sink)) = self.tracks.get(i) {
            sink.set_volume(total_volume);
        }
    }

    /// `LegacyAudioSystem.UpdateCommonTrackTowardStopping` (`LegacyAudioSystem.cs:320`).
    fn update_common_track_toward_stopping(
        &mut self,
        i: usize,
        total_volume: f32,
        is_main_track_audible: bool,
    ) {
        if !self.is_track_playing(i) {
            self.music_fade[i] = 0.0;
            return;
        }
        if is_main_track_audible {
            self.music_fade[i] -= 0.005;
        } else if self.cur_music == 0 {
            self.music_fade[i] = 0.0;
        }
        if self.music_fade[i] <= 0.0 {
            self.music_fade[i] = 0.0;
            self.stop_track(i);
            // `LegacyAudioSystem.cs:341`: `TrackLoopCounts[i] = 0`.
            self.track_loop_counts[i] = 0;
        } else if let Some(Some(sink)) = self.tracks.get(i) {
            sink.set_volume(total_volume);
        }
    }

    /// `LegacyAudioSystem.UpdateAmbientCueState` (`LegacyAudioSystem.cs:216-248`)
    /// — the rain/wind ambient cues' play half (`Main.cs:11861`/`:11889`).
    /// `system_volume` = `Main.ambientVolume * <weather factor>`; the fade is
    /// `Main.musicFade[i]`, the two multiply only at the sink. The zero-volume
    /// arm stops the cue WITHOUT touching the fade (`:222-229`); a fresh start
    /// plays at the CURRENT fade with no increment (`:230-236`); only the
    /// already-playing arm steps +0.005 (`:242-247`). The `IsPaused &
    /// gameIsActive → Resume` arm (`:237-241`) folds — the port never pauses
    /// music sinks (the focus-pause deviation, research/32 D12); `gameIsActive`
    /// is `FocusHelper.AllowMusic`, pinned true like the common-track callers.
    fn update_ambient_cue_state(&mut self, i: usize, game_is_active: bool, system_volume: f32) {
        let _ = game_is_active; // the Resume arm's only reader (folded)
        // `:218-221`: `!WaveBank.IsPrepared || AudioTracks[i] == null` — the
        // port's stand-in is the loaded cue index (no sink without it).
        let has_track = self.wave_indices.contains_key(&(i as u32));
        let (fade, action) =
            ambient_cue_state_step(has_track, self.is_track_playing(i), self.music_fade[i], system_volume);
        self.music_fade[i] = fade;
        match action {
            AmbientCueAction::NoTrack => {}
            // `:222-229`: the zero system volume stops the live cue at once
            // and leaves the fade where it was.
            AmbientCueAction::StopKeepFade => {
                if self.is_track_playing(i) {
                    self.stop_track(i);
                }
            }
            // `:230-236`: Reuse + Play at `trackVolume * system` — NO fade
            // increment on the start frame.
            AmbientCueAction::Start => self.start_track(i, fade * system_volume),
            // `:242-247`: the +0.005 step already landed on the fade.
            AmbientCueAction::SetVolume => {
                if let Some(Some(sink)) = self.tracks.get(i) {
                    sink.set_volume(fade * system_volume);
                }
            }
            AmbientCueAction::ZeroFade | AmbientCueAction::StopZeroFade => unreachable!(),
        }
    }

    /// `LegacyAudioSystem.UpdateAmbientCueTowardStopping`
    /// (`LegacyAudioSystem.cs:250-277`) — the ambient cues' stop half
    /// (`Main.cs:11865`/`:11893`, `stoppingSpeed` 0.005). NOT the common-track
    /// stop: the fade decays UNCONDITIONALLY while playing (no
    /// `isMainTrackAudible`/`curMusic == 0` gate), and a stopped cue zeroes
    /// the fade (`:256-260`).
    fn update_ambient_cue_toward_stopping(
        &mut self,
        i: usize,
        stopping_speed: f32,
        system_volume: f32,
    ) {
        let has_track = self.wave_indices.contains_key(&(i as u32));
        let (fade, action) = ambient_cue_stop_step(
            has_track,
            self.is_track_playing(i),
            self.music_fade[i],
            stopping_speed,
        );
        self.music_fade[i] = fade;
        match action {
            AmbientCueAction::NoTrack | AmbientCueAction::ZeroFade => {}
            AmbientCueAction::StopZeroFade => self.stop_track(i),
            AmbientCueAction::SetVolume => {
                if let Some(Some(sink)) = self.tracks.get(i) {
                    sink.set_volume(fade * system_volume);
                }
            }
            AmbientCueAction::StopKeepFade | AmbientCueAction::Start => unreachable!(),
        }
    }

    /// Tracks whose XACT cue plays once instead of looping: the title intro
    /// `Music_50` (the title tail only stays on 50 while `!IsTrackPlaying(50)`
    /// is false, `Main.cs:12762-12788`, so the cue must finish for 51/6/60 to
    /// take over) and the Rainbow Boulder intro `Music_102` (`UpdateCommonTrack`
    /// replays it and the play callback `:63313-63323` hands over to 103).
    fn track_is_one_shot(i: usize) -> bool {
        matches!(i, 50 | 102)
    }

    /// `AudioTracks[i].Reuse(); SetVariable("Volume"); Play()`.
    fn start_track(&mut self, i: usize, volume: f32) {
        let Some(handle) = self.handle.as_ref() else {
            return;
        };
        let Some(&entry_index) = self.wave_indices.get(&(i as u32)) else {
            return;
        };
        let Some(wb_path) = self.wavebank_path.as_ref() else {
            return;
        };
        let Ok(bank) = tr_content::XactWaveBank::open(wb_path) else {
            return;
        };
        let Some(entry) = bank.entries.get(entry_index) else {
            return;
        };
        let format = entry.format;
        let block_align = format.block_align();
        if format.codec() != tr_content::Codec::Adpcm || block_align == 0 {
            log::debug!("music {i}: unsupported codec {:?}", format.codec());
            return;
        }
        let Ok(data) = bank.read_data(wb_path, entry_index) else {
            return;
        };
        let Ok(samples) = tr_content::decode_msadpcm(
            &data,
            format.sample_rate,
            format.channels,
            block_align as u16,
        ) else {
            return;
        };
        let Ok(sink) = rodio::Sink::try_new(handle) else {
            return;
        };
        let buffer =
            rodio::buffer::SamplesBuffer::new(format.channels, format.sample_rate, samples);
        // `LegacyAudioSystem.cs:305-307`: `Reuse(); SetVariable("Volume",
        // totalVolume); Play();` - open at the target volume so playback
        // never starts at the pre-fade gain (AUDIT-3 c0462).
        sink.set_volume(volume);
        // A09-0337 — the one-shot intros (`track_is_one_shot`: Music_50 title
        // intro, Music_102 Rainbow Boulder intro) do not loop; their sink
        // drains so `IsTrackPlaying` turns false and the next arm takes over.
        // Every other track loops forever.
        if Self::track_is_one_shot(i) {
            sink.append(buffer);
        } else {
            sink.append(buffer.repeat_infinite());
        }
        self.tracks[i] = Some(sink);
        log::info!("music: track {i} started (entry {entry_index})");
    }

    /// `AudioTracks[i].SetVariable("Volume", 0); Stop()`.
    fn stop_track(&mut self, i: usize) {
        if let Some(Some(sink)) = self.tracks.get(i) {
            sink.stop();
        }
        self.tracks[i] = None;
    }
}

/// `UpdateAudio`'s box→track mapping (`Main.cs:11379-11781`) — the 100
/// `ActiveMusicBox == N → newMusic = M` pairs extracted verbatim; `None`
/// for the boxes the source does not map (its chain is exhaustive 0..99,
/// so only out-of-range ids land here).
pub fn music_box_track(box_id: i32) -> Option<u32> {
    const PAIRS: [(i32, u32); 100] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 6),
        (4, 4),
        (5, 5),
        (6, 7),
        (7, 8),
        (8, 10),
        (9, 9),
        (10, 12),
        (11, 11),
        (12, 13),
        (13, 14),
        (14, 15),
        (15, 16),
        (16, 17),
        (17, 18),
        (18, 19),
        (19, 20),
        (20, 21),
        (21, 22),
        (22, 23),
        (23, 24),
        (24, 25),
        (25, 26),
        (26, 27),
        (27, 29),
        (28, 30),
        (29, 31),
        (30, 32),
        (31, 33),
        (32, 38),
        (33, 37),
        (34, 35),
        (35, 36),
        (36, 34),
        (37, 39),
        (38, 40),
        (39, 41),
        (40, 44),
        (41, 48),
        (42, 42),
        (43, 43),
        (44, 46),
        (45, 47),
        (46, 49),
        (47, 51),
        (48, 52),
        (49, 53),
        (50, 54),
        (51, 55),
        (52, 56),
        (53, 57),
        (54, 58),
        (55, 59),
        (56, 60),
        (57, 61),
        (58, 62),
        (59, 63),
        (60, 64),
        (61, 65),
        (62, 66),
        (63, 67),
        (64, 68),
        (65, 69),
        (66, 70),
        (67, 71),
        (68, 72),
        (69, 73),
        (70, 74),
        (71, 75),
        (72, 76),
        (73, 77),
        (74, 78),
        (75, 79),
        (76, 80),
        (77, 81),
        (78, 82),
        (79, 83),
        (80, 84),
        (81, 85),
        (82, 86),
        (83, 87),
        (84, 88),
        (85, 89),
        (86, 90),
        (87, 91),
        (88, 93),
        (89, 96),
        (90, 95),
        (91, 94),
        (92, 97),
        (93, 98),
        (94, 92),
        (95, 99),
        (96, 101),
        (97, 100),
        (98, 104),
        (99, 103),
    ];
    PAIRS
        .iter()
        .find(|(id, _)| *id == box_id)
        .map(|(_, track)| *track)
}

/// `MusicID.Sets.CanBeRecorded` (`MusicID.cs:9`): the tracks a Music Box can
/// record — every track except the silent/placeholder ids 0, 28, 45 and 102.
pub fn can_be_recorded(track: u32) -> bool {
    !matches!(track, 0 | 28 | 45 | 102)
}

/// The RECORDING half (`Player.cs:15711-16070`): the current track → the
/// recorded-box item id the Music Box (item 576) turns into. Tracks 1..13 use
/// the C# `num7` box order (`562 + num7`), 14..27 are `1596 + track - 14`,
/// and 28+ the explicit item ids. `None` for 45/50 (the C# chain skips them)
/// and any track past 104. AUDIT-3 c0463: 101 → 5638, 104 → 6144 and
/// 102/103 → 6145 (`Player.cs:16059-16070`).
pub fn music_box_item(track: u32) -> Option<i32> {
    match track {
        // `:15714-15770` — the num7 remap (`SetDefaults(562 + num7)`).
        1 => Some(562),
        2 => Some(563),
        3 => Some(564),
        4 => Some(566),
        5 => Some(567),
        6 => Some(565),
        7 => Some(568),
        8 => Some(569),
        9 => Some(571),
        10 => Some(570),
        11 => Some(573),
        12 => Some(572),
        13 => Some(574),
        // `:15771-15774` — 14..27 (`1596 + curMusic - 14`).
        14..=27 => Some(1596 + track as i32 - 14),
        // `:15775-16058` — the explicit rows (45/50 are absent in the C#).
        28 => Some(1963),
        29 => Some(1610),
        30 => Some(1963),
        31 => Some(1964),
        32 => Some(1965),
        33 => Some(2742),
        34 => Some(3370),
        35 => Some(3236),
        36 => Some(3237),
        37 => Some(3235),
        38 => Some(3044),
        39 => Some(3371),
        40 => Some(3796),
        41 => Some(3869),
        42 => Some(4079),
        43 => Some(4077),
        44 => Some(4082),
        46 => Some(4080),
        47 => Some(4081),
        48 => Some(4078),
        49 => Some(4237),
        51 => Some(4356),
        52 => Some(4357),
        53 => Some(4358),
        54 => Some(4421),
        55 => Some(4606),
        56 => Some(4979),
        57 => Some(4985),
        58 => Some(4990),
        59 => Some(4991),
        60 => Some(4992),
        61 => Some(5006),
        62 => Some(5014),
        63 => Some(5015),
        64 => Some(5016),
        65 => Some(5017),
        66 => Some(5018),
        67 => Some(5019),
        68 => Some(5020),
        69 => Some(5021),
        70 => Some(5022),
        71 => Some(5023),
        72 => Some(5024),
        73 => Some(5025),
        74 => Some(5026),
        75 => Some(5027),
        76 => Some(5028),
        77 => Some(5029),
        78 => Some(5030),
        79 => Some(5031),
        80 => Some(5032),
        81 => Some(5033),
        82 => Some(5034),
        83 => Some(5035),
        84 => Some(5036),
        85 => Some(5037),
        86 => Some(5038),
        87 => Some(5039),
        88 => Some(5040),
        89 => Some(5044),
        90 => Some(5112),
        91 => Some(5362),
        92 => Some(5582),
        93 => Some(5578),
        94 => Some(5580),
        95 => Some(5579),
        96 => Some(5538),
        97 => Some(5539),
        98 => Some(5581),
        99 => Some(5637),
        100 => Some(5639),
        // `Player.cs:16059-16070` — `101 → 5638`, `104 → 6144`,
        // `102 || 103 → 6145` (the C# `if/else if` order: 101, then 104,
        // then the 102||103 pair).
        101 => Some(5638),
        104 => Some(6144),
        102 | 103 => Some(6145),
        _ => None,
    }
}

/// A headless system (no sinks) - `decide_new_music` only touches the
/// fade table and the picked ids.
#[allow(dead_code)]
fn system() -> MusicSystem {
    MusicSystem::new(None)
}

#[allow(dead_code)]
fn env(day: bool) -> MusicEnv {
    MusicEnv {
        music_volume: 1.0,
        day,
        cloud_alpha: 0.0,
        zone_rain: false,
        zone_snow: false,
        surface_atmospherics: false,
        wind_speed: 0.0,
        shimmer_alpha: 0.0,
        atmo: 1.0,
        ambient_volume: 1.0,
        underground: false,
        underground_strict: false,
        rain: false,
        boss_music: None,
        tow_boss_music: None,
        clock: 27000.0,
        eclipse: false,
        in_torch_god_minigame: false,
        credits_roll: false,
        rainbow_boulder_music: false,
        rainbow_boulder_finished: false,
        invasion_music: None,
        slime_rain: false,
        shimmer: false,
        town_npcs: 0,
        shadow_candle: false,
        sandstorm: false,
        underworld: false,
        blood_moon: false,
        windy_music: false,
        pumpkin_moon: false,
        snow_moon: false,
        remix_world: false,
        drunk: false,
        get_good: false,
        moon_tail_band: false,
        music_box: -1,
        music_box_silence: false,
        space_band: false,
        temple_wall: false,
        dungeon: false,
        mushroom_bg: false,
        corrupt: false,
        crimson: false,
        blood_leads_evil: false,
        meteor: false,
        graveyard: false,
        underground_desert: false,
        desert: false,
        jungle: false,
        snow: false,
        hallow: false,
        storm: false,
        ocean: false,
        center_y: 0.0,
        surface_band_px: 1000.0,
        rock_band_px: 2000.0,
        rock_layer_px: 2000.0,
        center_x: 0.0,
        max_tiles_x: 0.0,
        jungle_deep_band_px: 1500.0,
        max_tiles_y: 1200.0,
        quiet_sky: true,
        menu: false,
        menu_flags: Default::default(),
        menu_micro_flags: Default::default(),
        menu_credits: false,
        title_music_style: TitleMusicStyle::Current,
        title_music_style_random: TitleMusicStyle::Current,
        play_old_tile: false,
        // The port loads its assets before the menu loop starts, so the
        // steady-state is `_isAsyncLoadComplete == true` (`Main.cs:53980`).
        async_load_complete: true,
    }
}

/// AUDIT-19 `a19-audio-tests-4-7` — the last value `Audio::emit` received:
/// `(cue, volume_scale, pitch)`. A `cfg(test)`-only seam so a test can assert
/// the PRODUCTION play path's emitted volume instead of re-running the pure
/// `sound::meowcart_case37` helper against its own formula. Thread-local, so
/// parallel tests never see each other's emits; the shipped build has none of
/// this.
#[cfg(test)]
thread_local! {
    static LAST_EMIT: std::cell::RefCell<Option<(String, f32, f32)>> =
        std::cell::RefCell::new(None);
}

/// The test seam's reader (see [`LAST_EMIT`]).
#[cfg(test)]
fn last_emit() -> Option<(String, f32, f32)> {
    LAST_EMIT.with(|last| last.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AUDIT-4 c4000-c4002 — the Rainbow Boulder 102/103 arm and the
    /// invasion-group tracks (`Main.cs:12819-12909`; TOW re-slot
    /// `:12039-12056` → 82), plus the 102 play callback (`:63313-63323`).
    #[test]
    fn audit4_rainbow_boulder_and_invasion_music_arms() {
        let mut m = system();
        let mut e = env(true);
        for (track, expect) in [(35u32, 35u32), (39, 39), (41, 41), (37, 37), (13, 13)] {
            e.invasion_music = Some(track);
            m.decide_new_music(e);
            assert_eq!(m.new_music, expect, "invasion group track {track}");
        }
        // Rainbow Boulder 102 beats pirate/goblin/Old One's Army (arms below
        // `:12895`) but loses to martian 37 and frost legion 13 (above it).
        e.rainbow_boulder_music = true;
        e.rainbow_boulder_finished = false;
        for track in [35u32, 39, 41] {
            e.invasion_music = Some(track);
            m.decide_new_music(e);
            assert_eq!(m.new_music, 102);
        }
        for track in [37u32, 13] {
            e.invasion_music = Some(track);
            m.decide_new_music(e);
            assert_eq!(m.new_music, track);
        }
        e.invasion_music = None;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 102);
        e.rainbow_boulder_finished = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 103);
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93);
        // TOW: any invasion group → 82; a boss keeps its TOW track.
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut e = env(true);
        e.drunk = true;
        e.invasion_music = Some(35);
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 82);
        e.invasion_music = None;
        // A09-0336 — the TOW scan feeds `tow_boss_music` (King Slime is a
        // boss with no TOW type case → generic slot 1 → 81).
        e.boss_music = Some(93);
        e.tow_boss_music = Some(81);
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 81);
        // Counter: 6 during the 1047 draw, decremented once per draw frame.
        let mut m = system();
        assert!(!m.should_play_rainbow_boulder_music());
        m.count_rainbow_boulder_draw(true);
        assert_eq!(m.rainbow_boulder_music_frames, 6);
        assert!(m.should_play_rainbow_boulder_music());
        for _ in 0..6 {
            m.count_rainbow_boulder_draw(false);
        }
        assert!(!m.should_play_rainbow_boulder_music());
        // Callback: the first 102 start only sets the fade; the second
        // (sequentialTimesPlayed >= 1) flips to 103.
        let mut m = system();
        m.rainbow_boulder_music_play_callback();
        assert!(!m.rainbow_boulder_started());
        assert_eq!(m.music_fade[102], 1.0);
        m.track_loop_counts[102] = 1;
        m.rainbow_boulder_music_play_callback();
        assert!(m.rainbow_boulder_started());
        assert_eq!(m.cur_music, 103);
        assert_eq!(m.music_fade[102], 0.0);
        assert_eq!(m.music_fade[103], 1.0);
    }

    /// S1-E-21g — the roar plays are stream-NEUTRAL: case 15
    /// (`LegacySoundPlayer.cs:826-842`) and case 36 (`:1320-1336`) draw
    /// nothing from `Main.rand` and no NextFloat — the attenuation gate
    /// is the only refusal, and the style-4 remap picks `Roar_1`.
    #[test]
    fn s1_e_21g_the_roar_plays_draw_nothing() {
        let mut audio = Audio::new(None);
        assert_eq!(audio.play_roar(0, 0.0, 0.0), Some("Roar_0"));
        assert_eq!(audio.play_roar(4, 0.0, 0.0), Some("Roar_1"));
        assert_eq!(audio.play_dash_roar(-1, 0.0, 0.0), Some("Roar_0"));
        assert_eq!(audio.play_dash_roar(2, 0.0, 0.0), Some("Roar_2"));
        // AUDIT-19 `a19-audio-tests-1-2`: the old `rng.peek()` witnesses were
        // vacuous — neither `play_roar` nor `play_dash_roar` takes a stream,
        // so draw-freeness is structural (no `&mut UnifiedRandom` parameter)
        // and cannot be observed. The cue/gate assertions below are the real
        // contract.
        // The gate refuses the out-of-range play.
        assert_eq!(audio.play_roar(0, 5000.0, 0.0), None);
        assert_eq!(audio.play_dash_roar(0, 5000.0, 0.0), None);
        // Headless the slots never play, so the case-15 guard's
        // null-or-Stopped test passes every time (the fresh-slot table,
        // the wave-C convention).
        assert_eq!(audio.play_roar(0, 0.0, 0.0), Some("Roar_0"));
    }

    /// W4-g73 falls-adjacent — the liquid loops' live pan: the shared gains
    /// the playing source reads update in place (the XNA
    /// `SoundInstanceLiquid[n].Pan = num3` write,
    /// `LegacySoundPlayer.cs:1276`/`:1308`), and the headless slot guard
    /// reads not-playing (the fresh-create convention).
    #[test]
    fn the_liquid_loop_pan_gains_update_the_live_source() {
        let gains = LiquidPanGains::new(1.0, 0.5);
        let reader = gains.clone();
        assert_eq!(reader.load(), (1.0, 0.5));
        // The ¼ s re-pan stores reach the same cell the source reads.
        let (left, right) = sound::pan_gains(-0.75);
        gains.store_left(left);
        gains.store_right(right);
        assert_eq!(reader.load(), (left, right));
        assert_eq!(reader.load(), (1.0, 0.25));
        // The source shape applies the gains per channel.
        let mut src = PannedShared {
            inner: [1.0f32, 1.0, 1.0, 1.0].into_iter(),
            channels: 2,
            gains: reader,
            channel: 0,
            pending: None,
        };
        assert_eq!(src.next(), Some(1.0));
        assert_eq!(src.next(), Some(0.25));
        // Headless: no output device, so the slot never plays.
        let audio = Audio::new(None);
        assert!(!audio.liquid_loop_playing(0));
        assert!(!audio.liquid_loop_playing(1));
    }

    /// `WorldGen.StopWaterfallAmbienceAudio` (`WorldGen.cs:6635-6645`) +
    /// `StopTrackedSounds` (`:6592`/`:6661` → `SoundPlayer.StopAll`,
    /// `SoundPlayer.cs:91-99`): the sentinel pair stops BOTH liquid
    /// channels draw-free and the tracked pool empties. Headless there is
    /// no sink, so the stop count is the witness seam; a tracked entry
    /// registered through the test cue proves the pool drain. (The
    /// W4-g24/g73 quit-stop keep-one: this supersedes the closeout's
    /// `the_quit_stop_kills_both_liquid_loop_channels` — same stop, the
    /// counter + RNG-neutral + drain assertions are the superset.)
    #[test]
    fn w4_g24_the_ambience_stop_pair_and_the_tracked_pool_drain() {
        let mut audio = Audio::new(None);
        // AUDIT-4 c4017: `stop_waterfall_ambience` / `play_tracked_global` take
        // no RNG stream, so draw-freeness is structural (the old `rng.peek()`
        // witness was vacuous); the stop-count / drain assertions are the real
        // contract.
        assert_eq!(audio.liquid_ambience_stop_count(), 0);
        audio.stop_waterfall_ambience();
        audio.stop_waterfall_ambience();
        assert_eq!(audio.liquid_ambience_stop_count(), 2, "each call counts");
        assert!(!audio.liquid_loop_playing(0), "dead slots stay dead");
        assert!(!audio.liquid_loop_playing(1));
        // The tracked pool: one entry lands, StopAll clears it.
        audio.insert_test_cue("menu_accept");
        let style = menu_accept_style();
        let _ = audio.play_tracked_global(style.clone());
        assert_eq!(audio.tracked_count_for(&style), 1, "the entry landed");
        audio.stop_tracked_sounds();
        assert_eq!(audio.tracked_count_for(&style), 0, "StopAll cleared the pool");

    }

    /// W4-g21 d79-receipt fix — the Destroyer burrow roar's drain
    /// (`world_sim/npcs.rs`'s `ev.roar` arm, `AI_037_Destroyer` at `NPC.cs:50688`) rides
    /// `play_roar(1, …)`: the C# `PlaySound(15, x, y)` takes the int
    /// overload's DEFAULT Style = 1 (`SoundEngine.cs:102`), so the faithful
    /// asset is `Roar_1` — NOT the old bare `play_at("Roar_0")` (wrong slot,
    /// no guard; d79 §F4's keep-d79 ruling applied on the landed S1-E-21g
    /// seam). Style 1 maps straight to slot 1 at ×1.0 (`roar_case15`'s
    /// non-4 arm) and draws nothing. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g21_the_destroyer_roar_default_style_is_one() {
        let mut audio = Audio::new(None);
        assert_eq!(audio.play_roar(1, 0.0, 0.0), Some("Roar_1"));
        assert_eq!(crate::sound::roar_case15(1, false), Some((1, 1.0)));
        // AUDIT-4 c4017: neither `play_roar` nor `roar_case15` takes an RNG
        // stream, so draw-freeness is structural (no `rng.peek()` witness).
    }

    /// AUDIT-19 `a04-s013-2` — the case-29 reachability gate the NPC layer must
    /// consult BEFORE its `Main.rand.Next(-10, 11)` pitch draw: the attenuation
    /// prologue (`LegacySoundPlayer.cs:369-372`, the 2500 px walk, the
    /// `netMode == 2` guard) and the per-style `SoundInstanceZombie[num].State
    /// == Playing` guard (`:1038-1041`). The probe draws nothing.
    #[test]
    fn a04_s013_2_the_case29_reachability_gate_precedes_the_pitch_draw() {
        let mut audio = Audio::new(None);
        // In range with a live listener: the play is reachable.
        assert!(audio.critter_moan_reachable(29, 6, 0.0, 0.0));
        assert!(audio.critter_moan_reachable(29, 103, 0.0, 0.0));
        // Muted (`Main.soundVolume == 0`, `:369-372`): never reachable.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        assert!(!audio.critter_moan_reachable(29, 6, 0.0, 0.0));
        // The `Main.netMode == 2` guard (`:386`).
        let mut l = audio.listener;
        l.sound_volume = 1.0;
        l.server = true;
        audio.set_listener(l);
        assert!(!audio.critter_moan_reachable(29, 6, 0.0, 0.0));
        // The 2500 px attenuation walk (`:392-397`).
        let mut l = audio.listener;
        l.server = false;
        audio.set_listener(l);
        assert!(!audio.critter_moan_reachable(29, 6, 5000.0, 0.0));
        // Case 26 has no per-style guard — only the prologue gates it.
        assert!(audio.critter_moan_reachable(26, 3, 0.0, 0.0));
        // Any other legacy id is not a moan case.
        assert!(!audio.critter_moan_reachable(30, 6, 0.0, 0.0));
    }

    /// AUDIT-3 c0444 — `LegacySoundPlayer.cs:1041` indexes the 131-entry
    /// `SoundInstanceZombie[num]` array (`:114`); an out-of-range Style
    /// (`< 0` or `>= 131`) throws into the outer `try/catch` (`:363`,
    /// `:1429-1432`) and returns null BEFORE the `:1048` pitch draw — the
    /// probe must refuse `>= 131` like `< 0` and the play must not fall
    /// through to `Zombie_0` or burn RNG.
    #[test]
    fn c0444_case29_style_range_is_bounded_by_the_131_slot_array() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        assert!(audio.critter_moan_reachable(29, 0, 0.0, 0.0));
        assert!(audio.critter_moan_reachable(29, 130, 0.0, 0.0));
        assert!(!audio.critter_moan_reachable(29, -1, 0.0, 0.0));
        assert!(!audio.critter_moan_reachable(29, 131, 0.0, 0.0));
        assert!(!audio.critter_moan_reachable(29, 1031, 0.0, 0.0));
        // `play_fighter_moan` refuses the same range draw-free.
        for style in [-1, 131, 200] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(
                audio.play_fighter_moan(29, style, 0.0, 0.0, &mut rng),
                None,
                "style {style} is outside SoundInstanceZombie[131]"
            );
            assert_eq!(rng.peek(), peek, "style {style}: no pitch draw");
        }
        // The top in-range style still plays its own asset.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_fighter_moan(29, 130, 0.0, 0.0, &mut rng),
            Some("Zombie_130")
        );
        assert_eq!(rng.peek(), witness.peek(), "style 130: one pitch draw");
    }

    /// AUDIT-4 c0148 — the critter table's `SoundEngine.PlaySound(type, x, y)`
    /// sites (`NPC.cs:93513`..`:93606`) run the `LegacySoundPlayer` prologue
    /// (`:369-436`) BEFORE the case switch and its draws: `critter_audible`
    /// is that draw-free probe, per legacy id.
    #[test]
    fn c0148_critter_audible_gates_the_legacy_id_prologue() {
        let mut audio = Audio::new(None);
        assert!(audio.critter_audible(46, 0.0, 0.0));
        assert!(audio.critter_audible(30, 0.0, 0.0));
        assert!(!audio.critter_audible(46, 5000.0, 0.0), "2500 px attenuation");
        let mut l = audio.listener;
        l.ambient_volume = 0.0;
        audio.set_listener(l);
        assert!(!audio.critter_audible(46, 0.0, 0.0), "ambient mute blocks 46");
        assert!(
            audio.critter_audible(30, 0.0, 0.0),
            "types 30-35 bypass the ambientVolume-zero refusal"
        );
    }

    /// AUDIT-4 c3898 — the critter voice carries its CASE id as the gate /
    /// volume-scaling type: case 29's `Zombie_13` asset row maps to legacy
    /// id 31 in `SFX_CUES`, but the C# case-29 play scales `Main.soundVolume`
    /// (`LegacySoundPlayer.cs:417-422`, type 29 is not ambient-scaled).
    #[test]
    fn c3898_critter_voice_carries_the_case_type_not_the_asset_row() {
        let mut roll = |lo: i32, _hi: i32| lo;
        let voice = crate::ambient_sound::critter_legacy_voice(
            29,
            13,
            &mut roll,
            &|_: usize| false,
        )
        .unwrap();
        assert_eq!(voice.asset, "Zombie_13");
        assert_eq!(sound_type(voice.asset), 31);
        assert_eq!(voice.legacy_type, 29);
        assert!(!crate::sound::does_sound_scale_with_ambient_volume(voice.legacy_type));
    }

    /// AUDIT-4 c3901/c3904 — the shimmer liquid-change (case 19) draws its
    /// pitch from the caller's gameplay stream AFTER the audible gate: a
    /// muted play consumes nothing, an audible play consumes ONE draw from
    /// the passed stream (never `style_random`).
    #[test]
    fn c3901_shimmer_liquid_change_draws_pitch_after_the_gate_on_the_gameplay_stream() {
        use tr_core::liquid::TileChangeType;
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let style_before = audio.style_random.clone();
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        audio.play_liquid_change(TileChangeType::ShimmerWater, 1, 1, &mut rng);
        assert_ne!(rng.peek(), peek, "audible shimmer merge draws one pitch");
        assert_eq!(
            audio.style_random, style_before,
            "the audio-only style stream is untouched"
        );
        // Muted: the gate refuses before the draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        audio.play_liquid_change(TileChangeType::ShimmerLava, 1, 1, &mut rng);
        assert_eq!(rng.peek(), peek, "muted shimmer merge is draw-free");
    }

    /// S1-E-21g — the int-overload peers draw exactly ONE case pitch on
    /// the passed stream and NO NextFloat; the style façades
    /// (`NPCDeath61`/`NPCDeath13`) add the audio-only NextFloat but the
    /// same one gameplay draw.
    #[test]
    fn s1_e_21g_the_int_and_style_death_peers_follow_the_overload_split() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // The int overload: one Next(-10, 11), no style-stream movement.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_death_int(22, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_22")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_eq!(
            audio.sound_style_random, style_before,
            "the int overload draws no NextFloat"
        );
        // The style façade: the same one gameplay draw + the NextFloat.
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            audio.play_npc_death_style(61, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_61")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_ne!(
            audio.sound_style_random, style_before,
            "the façade consumed the NextFloat"
        );
        // The hit int peer (the EoC/Brain hand-off): one draw, no NextFloat.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_hit_int(1, 0.0, 0.0, &mut rng),
            Some("NPC_Hit_1")
        );
        assert_eq!(rng.peek(), witness.peek());
        assert_eq!(audio.sound_style_random, style_before);
        // Muted: draw-free on every peer.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_hit_int(1, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_death_int(6, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_death_style(13, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted plays are draw-free");
    }

    /// A5 C0717 (`LegacySoundPlayer.cs:646-672`): the int-overload
    /// `PlaySound(3, x, y, Style)` resolves every `NPC_Hit_<Style>` bank row,
    /// not just the 1/11/18/29 the first wired sites named; each play keeps
    /// case 3's one `Next(-10, 11)` pitch draw and no `NextFloat`. Unrowed
    /// styles (0, 59+, out of range) stay draw-free `None`.
    #[test]
    fn a5_c0717_npc_hit_int_resolves_any_banked_style() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        for (style, cue) in [
            (1i32, "NPC_Hit_1"),
            (2, "NPC_Hit_2"),
            (25, "NPC_Hit_25"),
            (34, "NPC_Hit_34"),
            (58, "NPC_Hit_58"),
        ] {
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _ = witness.next_range(-10, 11);
            let style_before = audio.sound_style_random.clone();
            assert_eq!(
                audio.play_npc_hit_int(style, 0.0, 0.0, &mut rng),
                Some(cue),
                "style {style} resolves its bank row"
            );
            assert_eq!(rng.peek(), witness.peek(), "style {style}: one case-3 pitch draw");
            assert_eq!(
                audio.sound_style_random, style_before,
                "style {style}: no NextFloat"
            );
        }
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        for bad in [0i32, -1, 59, 999] {
            assert_eq!(audio.play_npc_hit_int(bad, 0.0, 0.0, &mut rng), None);
        }
        assert_eq!(rng.peek(), peek, "unrowed styles are draw-free");
        assert_eq!(npc_hit_int_cue(0), None);
        assert_eq!(npc_hit_int_cue(59), None);
        assert_eq!(npc_hit_int_cue(25), Some("NPC_Hit_25"));
    }

    /// S1-D-3 W-1d — the WoF roar's style-10 int play (`NPC.cs:25890`/
    /// `:26114`, `PlaySound(4, pos, 10)`): one case-4 pitch draw on the
    /// passed stream, no NextFloat; the style-10 playing guard
    /// (`LegacySoundPlayer.cs:686-689`) refuses a live-slot second play
    /// BEFORE the draw (headless the slots never play, so both pass —
    /// the fresh-slot convention).
    #[test]
    fn s1_d_3_w_1d_the_wof_roar_style_10_draws_one_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_death_int(10, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_10")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_eq!(
            audio.sound_style_random, style_before,
            "the int overload draws no NextFloat"
        );
        // An unrowed style still resolves to nothing, draw-free.
        let peek = rng.peek();
        assert_eq!(audio.play_npc_death_int(99, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// S1-E-21g — the caster Item8 puff rides wave A's case-2 path: the
    /// NextFloat on the audio-only stream, then ONE default
    /// `Next(-6, 7) * 0.01` gameplay draw after the gate.
    #[test]
    fn s1_e_21g_the_item_cue_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_npc_item_cue(8, 0.0, 0.0, &mut rng),
            Some("Item_8")
        );
        assert_eq!(rng.peek(), witness.peek(), "case 2's one pitch draw");
        // Out of range: the gate refuses BEFORE the case draw.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_item_cue(8, 5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
        // The EoW dig trackable: no gameplay draw at all (case 42); the play
        // takes no rng, so assert the cue name only.
        assert_eq!(audio.play_eow_dig(0.0, 0.0), Some("eow_dig"));
    }

    /// S1-E-21g — case 27's live-instance branch consumes the pitch draw
    /// and returns null; headless the slot never plays so the fresh
    /// branch draws the same ONE roll (`LegacySoundPlayer.cs:984`/`:994`).
    #[test]
    fn s1_e_21g_the_pixie_draws_one_pitch_per_call() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(audio.play_pixie(0.0, 0.0, &mut rng), Some("Pixie"));
        assert_eq!(rng.peek(), witness.peek(), "one pitch draw");
        // The gate refuses before the draw.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_pixie(5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the inaudible play is draw-free");
    }

    /// W4-d79 — the Moon Lord crash cry (case 41, `LegacySoundPlayer.cs:1380-
    /// 1386`): the SINGLE_SLOT_CUES audit's one missing single-instance field
    /// (`SoundInstanceMoonlordCry`, `:82`). ONE `Next(-10, 11)` pitch draw
    /// past the attenuation gate, the player-distance volume override, the
    /// no-Stop slot overwrite. The bank row resolves to id 41 and aliases the
    /// `NPC_Killed_10` asset. Orphaned (no caller) — the seam is table-complete.
    #[test]
    fn w4_d79_the_moonlord_cry_draws_one_pitch_and_overwrites_without_stop() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // The bank row pins the case id 41.
        assert_eq!(sound_type("Moonlord_Cry"), 41);
        assert!(SFX_CUES.iter().any(|(c, _)| *c == "Moonlord_Cry"));
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11); // `:1384`
        assert_eq!(
            audio.play_moonlord_cry(0.0, 0.0, (0.0, 0.0), &mut rng),
            Some("Moonlord_Cry")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one pitch draw");
        // A second play overwrites the slot (no Stop — the old cry detaches).
        let mut rng = UnifiedRandom::new(9);
        let mut witness = UnifiedRandom::new(9);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_moonlord_cry(10.0, 0.0, (0.0, 0.0), &mut rng),
            Some("Moonlord_Cry")
        );
        assert_eq!(rng.peek(), witness.peek());
        // The gate refuses before the draw (out of attenuation range).
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_moonlord_cry(5000.0, 0.0, (0.0, 0.0), &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the inaudible cry is draw-free");
        // Muted: the gate refuses draw-free too.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_moonlord_cry(0.0, 0.0, (0.0, 0.0), &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the muted cry is draw-free");
    }

    /// W4-d79 PITCH SEAL — the gore drip (case 39,
    /// `LegacySoundPlayer.cs:1362-1369`): the caller supplies the style
    /// (the pool's `Next(2)` argument draw, `Gore.cs:1026` — NOT this
    /// façade's), ONE `Next(-30, 31)` pitch draw past the gate, the
    /// no-Stop `SoundInstanceDrip[style]` overwrite. The `:433` `type != 39`
    /// exemption: a menu-muted (gameMenu, volume forced 0) drip STILL
    /// draws its pitch; the TOP `soundVolume == 0` gate (`:369`) refuses
    /// draw-free.
    #[test]
    fn w4_d79_the_drip_draws_one_pitch_past_the_gate_and_overwrites_without_stop() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // The three bank rows pin the case id 39.
        assert_eq!(sound_type("Drip_0"), 39);
        assert_eq!(sound_type("Drip_1"), 39);
        assert_eq!(sound_type("Drip_2"), 39);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-30, 31); // `:1367`
        assert_eq!(
            audio.play_drip(0.0, 0.0, 1, &mut |lo, hi| rng.next_range(lo, hi)),
            Some("Drip_1")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one pitch draw");
        // A second play overwrites the style slot (no Stop — detach).
        let mut rng = UnifiedRandom::new(9);
        let mut witness = UnifiedRandom::new(9);
        let _ = witness.next_range(-30, 31);
        assert_eq!(
            audio.play_drip(0.0, 0.0, 1, &mut |lo, hi| rng.next_range(lo, hi)),
            Some("Drip_1")
        );
        assert_eq!(rng.peek(), witness.peek());
        // Out of attenuation range: refused BEFORE the pitch draw.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_drip(5000.0, 0.0, 0, &mut |lo, hi| rng.next_range(lo, hi)),
            None
        );
        assert_eq!(rng.peek(), peek, "the inaudible drip is draw-free");
        // The `:433` exemption — gameMenu forces the ambient volume to 0,
        // but case 39 passes the post-scale refusal and DRAWS its pitch.
        let mut l = audio.listener;
        l.game_menu = true;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-30, 31);
        assert_eq!(
            audio.play_drip(0.0, 0.0, 2, &mut |lo, hi| rng.next_range(lo, hi)),
            Some("Drip_2"),
            "the :433 type != 39 exemption keeps the muted drip alive"
        );
        assert_eq!(rng.peek(), witness.peek(), "the pitch is drawn at volume 0");
        // The TOP gate (`:369` soundVolume == 0) refuses draw-free.
        let mut l = audio.listener;
        l.game_menu = false;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_drip(0.0, 0.0, 0, &mut |lo, hi| rng.next_range(lo, hi)),
            None
        );
        assert_eq!(rng.peek(), peek, "the soundVolume-0 drip is draw-free");
    }

    /// S1-P-i41 — the QuickMount no-space tink (`Player.cs:6042`): the int
    /// overload (`SoundEngine.cs:102-108`) draws NO `GetRandomPitch`
    /// NextFloat; case 0 (`LegacySoundPlayer.cs:440-452`) draws `Next(3)`
    /// then `Next(-10, 11)` on the caller's stream, only past the gate.
    #[test]
    fn s1_p_i41_the_no_space_tink_draws_variation_then_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let variation = witness.next_range(0, 3);
        let _pitch = witness.next_range(-10, 11);
        let cue = audio.play_no_space_sound(0.0, 0.0, &mut rng);
        let want = match variation {
            0 => "Dig_0",
            1 => "Dig_1",
            _ => "Dig_2",
        };
        assert_eq!(cue, Some(want), "the Next(3) pick rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // Muted / inaudible: the gate precedes the switch — no draws.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_no_space_sound(50000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the inaudible play is draw-free");
    }

    /// S1-P-i41 — the Chillemt equip cue (`Mount.cs:6359`): the style
    /// façade's `GetRandomPitch` NextFloat rides the audio-only stream
    /// (variance 0 — the draw still happens); the gameplay stream stays
    /// untouched, and the cue resolves against the trackable bank.
    #[test]
    fn s1_p_i41_the_chillet_cue_draws_on_the_audio_only_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let style_peek = audio.sound_style_random.peek();
        assert_eq!(audio.play_chillet_sound(0.0, 0.0), Some("pal_chillet"));
        assert_eq!(rng.peek(), peek, "no gameplay draw");
        assert_ne!(
            audio.sound_style_random.peek(),
            style_peek,
            "the GetRandomPitch NextFloat consumed"
        );
        // Inaudible: the façade's NextFloat fires BEFORE the gate
        // (`SoundEngine.cs:93-99` computes the pitch, then the legacy player
        // refuses) — the audio stream still advances, the cue is None.
        let style_peek = audio.sound_style_random.peek();
        assert_eq!(audio.play_chillet_sound(50000.0, 0.0), None);
        assert_ne!(audio.sound_style_random.peek(), style_peek);
    }

    #[test]
    fn the_ladder_order_beats_the_surface_tail() {
        // The boss scan outranks everything the port models; the eclipse and
        // the sandstorm cut in front of the underworld and the underground.
        let mut m = system();
        let mut e = env(true);
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93);
        let mut m = system();
        let mut e = env(true);
        e.eclipse = true;
        e.sandstorm = true;
        e.underworld = true;
        e.underground = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 27);
        let mut m = system();
        let mut e = env(true);
        e.sandstorm = true;
        e.underworld = true;
        e.underground = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 40);
        let mut m = system();
        let mut e = env(true);
        e.underworld = true;
        e.underground = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 36);
        let mut m = system();
        let mut e = env(true);
        e.underground = true;
        m.decide_new_music(e);
        // The underground pair alternates 4/31 (`Main.cs:13109`'s coin flip).
        assert!(matches!(m.new_music, 4 | 31));
    }

    /// W4-e19 aether census — the ZoneShimmer music gate (`Main.cs:12931-12934`,
    /// `MusicID.Aether = 91`, `MusicID.cs:194`): the shimmer zone beats the
    /// town/sandstorm/underworld/biome tail but loses to the eclipse and the
    /// boss scan. The TOW ladder's 72 (`Main.cs:12234-12237`) runs through
    /// `decide_tow_music` on a drunk world (`Main.cs:11358-11377`, ported)
    /// and via the `swap_music` toggle (AUDIT-3 c0464).
    #[test]
    fn w4_e19_the_aether_zone_picks_track_91_in_ladder_order() {
        let mut m = system();
        let mut e = env(true);
        e.shimmer = true;
        e.sandstorm = true;
        e.underworld = true;
        e.underground = true;
        e.jungle = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 91, "the aether beats the tail");
        // The eclipse outranks it (`:12911` before `:12931`).
        let mut m = system();
        let mut e = env(true);
        e.shimmer = true;
        e.eclipse = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 27);
        // The boss scan outranks everything (`:12560`).
        let mut m = system();
        let mut e = env(true);
        e.shimmer = true;
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93);
    }

    #[test]
    fn w4_f33_the_torch_god_minigame_track_beats_the_boss_ladder() {
        // `Main.cs:12807-12809` — InTorchGodMinigame → track 101, ABOVE the
        // boss-flag ladder (the C# order: credits-roll 89, then this, then
        // the bosses). The event outranks even a live boss.
        let mut m = system();
        let mut e = env(true);
        e.in_torch_god_minigame = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 101);
        // A boss nearby does not shadow the event track.
        let mut m = system();
        let mut e = env(true);
        e.in_torch_god_minigame = true;
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 101, "the event outranks the boss");
        // The event over, the boss ladder resumes.
        let mut m = system();
        let mut e = env(true);
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93);
        // The menu ladder still wins (the gameMenu arm returns first).
        let mut m = system();
        let mut e = env(true);
        e.in_torch_god_minigame = true;
        e.menu = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "the title track on the front end");
    }

    /// The closeout music-priority census (research/93 addendum §4):
    /// every below-ladder world input armed AT ONCE behind the minigame
    /// flag — track 101 still holds (the arm returns before the boss
    /// ladder and every biome branch, `Main.cs:12807-12809`). The ONE
    /// override above it is the C#-faithful music-box chain
    /// (`Main.cs:11379-11781` runs AFTER DecideOnNewMusic); the volume
    /// mute is the user's slider, not a track. WRITTEN NOT RUN.
    #[test]
    fn w4_f33_the_minigame_track_holds_against_every_world_branch() {
        let mut m = system();
        let mut e = env(false);
        e.in_torch_god_minigame = true;
        // Every input the ladder reads below the minigame arm, armed.
        e.boss_music = Some(93);
        e.eclipse = true;
        e.shimmer = true;
        e.town_npcs = 5;
        e.sandstorm = true;
        e.underworld = true;
        e.underground = true;
        e.space_band = true;
        e.temple_wall = true;
        e.dungeon = true;
        e.mushroom_bg = true;
        e.corrupt = true;
        e.crimson = true;
        e.blood_leads_evil = true;
        e.meteor = true;
        e.graveyard = true;
        e.desert = true;
        e.jungle = true;
        e.snow = true;
        e.hallow = true;
        e.storm = true;
        e.ocean = true;
        e.blood_moon = true;
        e.rain = true;
        e.windy_music = true;
        e.quiet_sky = false;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 101, "no world branch overrides the event");
        // The music box DOES override (the C# box chain sits behind
        // DecideOnNewMusic — the faithful exception, not a deviation).
        e.music_box = 42;
        m.decide_new_music(e);
        m.apply_music_box_override(&e);
        assert_eq!(m.new_music, 42, "the box beats the minigame (C# order)");
        // The silence box does NOT cut the track on its own: C# only sets
        // `flag2` (`:11782-11785`), and `_musicSilencerCounter` fades the
        // track over 240 frames inside `Main.UpdateAudio` (L9-1).
        e.music_box = -1;
        e.music_box_silence = true;
        m.decide_new_music(e);
        m.apply_music_box_override(&e);
        assert_eq!(
            m.new_music, 101,
            "the silence box leaves the ladder pick in place"
        );
        // The flag cleared, the same armed env falls to the boss ladder.
        e.music_box_silence = false;
        e.in_torch_god_minigame = false;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93, "the event over, the ladder resumes");
    }

    /// AUDIT-4 c3991/c3992: credits-roll 89 and Torch God 101 are else-if arms,
    /// so the moon-event tail (`Main.cs:13247-13254`) still overrides them.
    #[test]
    fn c3991_moon_tail_overrides_credits_and_torch_god() {
        for credits in [false, true] {
            let mut m = system();
            let mut e = env(false);
            e.credits_roll = credits;
            e.in_torch_god_minigame = !credits;
            e.moon_tail_band = true;
            e.pumpkin_moon = true;
            m.decide_new_music(e.clone());
            assert_eq!(m.new_music, 30, "pumpkin moon overrides 89/101");
            e.snow_moon = true;
            m.decide_new_music(e);
            assert_eq!(m.new_music, 32, "snow moon wins last");
        }
        let mut m = system();
        let mut e = env(false);
        e.credits_roll = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 89, "no moon event keeps 89");
    }

    #[test]
    fn the_surface_tail_blood_rain_and_wind() {
        // The rain arms read `cloudAlpha > 0f` (`Main.cs:13197`/`:13238`);
        // `env.rain` is the producer's `IsItRaining` = `cloud_alpha > 0.0`
        // (`rain.rs`), so a rain fixture carries cloud_alpha = 1.0.
        // Night: blood moon 2 over rain 19 over night 3 (`:13232-13244`).
        let mut m = system();
        let mut e = env(false);
        e.cloud_alpha = 1.0;
        e.blood_moon = true;
        e.rain = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 2);
        let mut m = system();
        let mut e = env(false);
        e.cloud_alpha = 1.0;
        e.rain = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 19);
        // Dry night (cloud_alpha == 0.0): the plain night track 3 (`:13244`).
        let mut m = system();
        m.decide_new_music(env(false));
        assert_eq!(m.new_music, 3);
        // Day rain: the morning split on the clock (`:13197-13206`).
        let mut m = system();
        let mut e = env(true);
        e.cloud_alpha = 1.0;
        e.rain = true;
        e.clock = 5000.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 59);
        e.clock = 20000.0;
        let mut m = system();
        m.decide_new_music(e);
        assert_eq!(m.new_music, 19);
        // Dry day (cloud_alpha == 0.0): the 1/18 alternates, no rain track.
        let mut m = system();
        m.decide_new_music(env(true));
        assert!(matches!(m.new_music, 1 | 18));
        // The windy-day override rides AFTER the 1/18 pick (`:13226-13229`).
        let mut m = system();
        let mut e = env(true);
        e.windy_music = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 44);
    }

    #[test]
    fn c4009_c4010_the_remix_blood_moon_arms_in_both_ladders() {
        // `Main.cs:12927-12930` (world ladder -> 2): below the underworld
        // line and `Center.X/16` inside `maxTilesX*0.37+50 .. maxTilesX*0.63`.
        let mut m = system();
        let mut e = env(false);
        e.remix_world = true;
        e.blood_moon = true;
        e.underworld = true;
        e.max_tiles_x = 4200.0;
        e.center_x = 2000.0 * 16.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 2);
        // Outside the band the underworld track 36 wins.
        let mut m = system();
        e.center_x = 100.0 * 16.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 36);
        // `Main.cs:12923-12926`: the depth arm (raw `rockLayer*16`) -> 2.
        let mut m = system();
        let mut e = env(false);
        e.remix_world = true;
        e.blood_moon = true;
        e.center_y = 2100.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 2);
        // The TOW ladder (`Main.cs:12226-12233`): depth -> 79, X band -> 79.
        let mut m = system();
        let mut e = env(false);
        e.remix_world = true;
        e.blood_moon = true;
        e.center_y = 2100.0;
        m.decide_tow_music(e);
        assert_eq!(m.new_music, 79);
        let mut m = system();
        let mut e = env(false);
        e.remix_world = true;
        e.blood_moon = true;
        e.underworld = true;
        e.max_tiles_x = 4200.0;
        e.center_x = 2000.0 * 16.0;
        m.decide_tow_music(e);
        assert_eq!(m.new_music, 79);
    }

    #[test]
    fn the_music_box_overrides_the_whole_ladder() {
        // `Main.cs:11379+`: the box chain sits behind `DecideOnNewMusic`,
        // so a playing box beats the boss/eclipse/biome arms. A silent box
        // does NOT zero the pick here — it only starts the 240-frame
        // `_musicSilencerCounter` ramp in `update` (L9-1). The box id 85 →
        // the credits track 89 (`SceneMetrics.cs:350`'s CanPlayCreditsRoll
        // trigger).
        let mut m = system();
        let mut e = env(true);
        e.boss_music = Some(93);
        e.music_box = 0;
        m.decide_new_music(e.clone());
        m.apply_music_box_override(&e);
        assert_eq!(m.new_music, 1);
        let mut m = system();
        let mut e = env(true);
        e.eclipse = true;
        e.sandstorm = true;
        e.music_box = 85;
        m.decide_new_music(e.clone());
        m.apply_music_box_override(&e);
        assert_eq!(m.new_music, 89);
        let mut m = system();
        let mut e = env(true);
        e.music_box = 42;
        m.decide_new_music(e.clone());
        m.apply_music_box_override(&e);
        assert_eq!(m.new_music, 42);
        let mut m = system();
        let mut e = env(true);
        e.music_box_silence = true;
        m.decide_new_music(e.clone());
        m.apply_music_box_override(&e);
        // L9-1: the silence box does not zero the pick; the update ramp does.
        assert!(matches!(m.new_music, 1 | 18));
        // The no-box case leaves the ladder untouched (the day pair
        // alternates 1/18 — `Main.cs:13216`'s coin flip).
        let mut m = system();
        m.decide_new_music(env(true));
        assert!(matches!(m.new_music, 1 | 18));
    }

    /// L9-1 — `Main.cs:11812-11824`: a silent music box sets
    /// `flag2` and ramps `_musicSilencerCounter` 0→240 (one step per frame).
    /// Every common-track volume is scaled by `1 - (counter/240)^2`, and
    /// `curMusic` only drops to 0 at the top of the ramp (~4 s), never on the
    /// first frame the box activates.
    #[test]
    fn l9_1_the_silence_box_fades_over_240_frames() {
        let mut m = system();
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut e = env(true);
        e.music_box_silence = true;
        for _ in 0..239 {
            m.update(e, &mut rng);
        }
        assert_eq!(m.music_silencer_counter, 239);
        assert!(
            matches!(m.cur_music, 1 | 18),
            "the live track still plays at counter 239: {}",
            m.cur_music
        );
        m.update(e, &mut rng);
        assert_eq!(m.music_silencer_counter, 240);
        assert_eq!(m.cur_music, 0, "the top of the ramp silences the track");
        // Clearing the box ramps one step back per frame (clamped at 0).
        e.music_box_silence = false;
        m.update(e, &mut rng);
        assert_eq!(m.music_silencer_counter, 239);
    }

    /// L9-2 — `Main.cs:11786-11789`: the user's zero music volume is applied
    /// AFTER the music-box chain, so a playing box cannot re-enable music at
    /// zero volume (the old order ran the mute first and the box after it).
    #[test]
    fn l9_2_zero_music_volume_wins_over_a_playing_box() {
        let mut m = system();
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut e = env(true);
        e.music_box = 42;
        e.music_volume = 0.0;
        m.update(e, &mut rng);
        assert_eq!(
            m.cur_music, 0,
            "musicVolume == 0 forces newMusic = 0 after the box chain"
        );
        assert_eq!(m.new_music, 0);
    }

    /// L9-3 — `Main.cs:11358-11377`: a drunk, non-remix, non-For-the-Worthy
    /// world runs `UpdateAudio_DecideOnTOWMusic`. The gate's three terms are
    /// checked, plus one arm per track family (day 63, shimmer 72, sandstorm
    /// 66, underground 65, jungle 86).
    #[test]
    fn l9_3_the_drunk_world_runs_the_otherworld_ladder() {
        // Plain surface day → Otherworld Day (63, `:12418-12432`).
        let mut m = system();
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut e = env(true);
        e.drunk = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 63, "TOW day (`Main.cs:12430`)");
        // The shimmer zone → Otherworld Aether (72, `:12234-12237`).
        let mut e = env(true);
        e.drunk = true;
        e.shimmer = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 72);
        // The sandstorm zone → Otherworld Desert (66, `Main.cs:12238-12241`).
        let mut e = env(true);
        e.drunk = true;
        e.sandstorm = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 66);
        // Underground (not ocean) → Otherworld Underground (65, `Main.cs:12343-12379`, 65 at `:12378`).
        let mut e = env(true);
        e.drunk = true;
        e.underground = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 65);
        // Jungle → Otherworld Jungle (86, `Main.cs:12303-12313`, 86 at `:12311`).
        let mut e = env(true);
        e.drunk = true;
        e.jungle = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 86);
        // A boss still outranks the biome arms → Otherworld Boss (81); the
        // TOW scan's slot-1 fallback arrives as `tow_boss_music` (A09-0336).
        let mut e = env(true);
        e.drunk = true;
        e.boss_music = Some(5);
        e.tow_boss_music = Some(81);
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 81);
        // The gate: remixWorld or getGoodWorld keeps the normal ladder.
        let mut e = env(true);
        e.drunk = true;
        e.remix_world = true;
        m.decide_ladder(e, &mut rng);
        // `Main.cs:13191-13194`: on the normal ladder a remix surface day
        // picks 42 (MusicID.SpaceDay), not the 1/18 overworld alternates.
        assert_eq!(m.new_music, 42, "remixWorld = the normal ladder's 42");
        let mut e = env(true);
        e.drunk = true;
        e.get_good = true;
        m.decide_ladder(e, &mut rng);
        assert!(matches!(m.new_music, 1 | 18), "getGoodWorld = normal ladder");
    }

    /// Review P2 — `Main.cs:12448-12455`: in the TOW ladder both moon-event
    /// overrides stand OUTSIDE the else-if chain, so a Pumpkin/Frost Moon
    /// overruns every arm (ocean/snow/jungle/underground/dungeon…). The
    /// pre-review code left the tail after a chain of early `return`s, so it
    /// was unreachable.
    #[test]
    fn review_p2_the_tow_moon_tail_overruns_every_arm() {
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut m = system();
        // Control: a drunk night in the ocean plays Otherworld Ocean (67).
        let mut e = env(false);
        e.drunk = true;
        e.ocean = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 67);
        // Pumpkin Moon overrides it to OtherworldInvasion (82).
        let mut e = env(false);
        e.drunk = true;
        e.ocean = true;
        e.moon_tail_band = true;
        e.pumpkin_moon = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 82, "pumpkin moon overruns the TOW ocean arm");
        // Frost Moon too, over an underground pick (65).
        let mut e = env(false);
        e.drunk = true;
        e.underground = true;
        e.moon_tail_band = true;
        e.snow_moon = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 82, "frost moon overruns the TOW underground arm");
        // The band gate still applies: no moon-tail band → no override.
        let mut e = env(false);
        e.drunk = true;
        e.ocean = true;
        e.pumpkin_moon = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 67, "the tail needs moon_tail_band");
    }

    /// L9-4 — `Main.cs:13080`: the underground arm requires
    /// `remixWorld || !oceanDepths(...)`. An ocean view below the surface line
    /// falls through to the ocean/hallow/storm arms instead of playing 4/31.
    #[test]
    fn l9_4_the_underground_arm_excludes_ocean_depths() {
        let mut m = system();
        let mut e = env(true);
        e.underground = true;
        e.ocean = true;
        m.decide_new_music(e);
        assert_eq!(
            m.new_music, 22,
            "ocean day falls through the underground arm (`Main.cs:13080`/`:13188`)"
        );
        // The same position outside the ocean still plays the underground pair.
        let mut m = system();
        let mut e = env(true);
        e.underground = true;
        m.decide_new_music(e);
        assert!(matches!(m.new_music, 4 | 31));
    }

    /// L9-6 — `Main.cs:12963`: the underground glowing-mushroom background
    /// (`undergroundBackground == 2`) picks Mushroom (29) even below the
    /// surface; the producer folds that into `mushroom_bg`.
    #[test]
    fn l9_6_the_mushroom_arm_picks_29() {
        let mut m = system();
        let mut e = env(false);
        e.mushroom_bg = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 29);
    }

    /// L9-6 producer — `mushroom_background` is the exact
    /// `Main.cs:12963` expression the `world.rs` wiring reads:
    /// `(bgStyle == 9 && surface band) || undergroundBackground == 2`.
    #[test]
    fn l9_6_producer_reads_the_underground_background_style() {
        // bgStyle 9 on the surface band (`center_y < surface_band_px`).
        assert!(mushroom_background(9, 900.0, 1000.0, 0));
        // bgStyle 9 below the band does NOT use the surface term.
        assert!(!mushroom_background(9, 1000.0, 1000.0, 0));
        assert!(!mushroom_background(9, 2000.0, 1000.0, 0));
        // `undergroundBackground == 2` (glowing mushroom) works at any depth.
        assert!(mushroom_background(0, 2000.0, 1000.0, 2));
        assert!(mushroom_background(9, 2000.0, 1000.0, 2));
        assert!(!mushroom_background(0, 2000.0, 1000.0, 1));
    }

    /// L9-11 — `Main.cs:13109` / `:13216`: the 4/31 and 1/18 alternates draw
    /// `Main.rand.Next(2)`, i.e. they consume the shared `rngs.global()`
    /// stream (the old private xorshift never advanced it).
    #[test]
    fn l9_11_the_alternates_draw_the_shared_main_rand_stream() {
        // The pick is exactly `Main.rand.Next(2)`.
        let mut probe = tr_core::UnifiedRandom::new(1);
        let want = probe.next_max(2);
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut m = system();
        let mut e = env(true);
        e.underground = true;
        m.decide_new_music_rng(e, &mut rng);
        assert_eq!(m.ug_music, if want == 0 { 4 } else { 31 });
        // Both alternates advance the stream.
        let mut rng = tr_core::UnifiedRandom::new(1);
        let before = rng.peek();
        let mut e = env(true);
        e.underground = true;
        m.decide_new_music_rng(e, &mut rng);
        assert_ne!(rng.peek(), before, "the 4/31 pick advances Main.rand");
        let mut rng = tr_core::UnifiedRandom::new(1);
        let before = rng.peek();
        m.decide_new_music_rng(env(true), &mut rng);
        assert_ne!(rng.peek(), before, "the 1/18 pick advances Main.rand");
    }

    /// W4-d130 final — the rain ambience cue's weather factor
    /// (`Main.cs:11847-11856`): `cloudAlpha/9*10*0.5 + 0.5`, the shimmer
    /// mute, the 1-cap THEN `atmo^4`. The raw cloudAlpha matters: at 1.5
    /// the unclamped factor caps at 1 where the old `visual_alpha` feed
    /// capped the input at 1 first (0.5 + 1/9*5 = 1.055… → also 1 here,
    /// but at alpha 0.81 the raw value is 0.95 and the clamp is identity —
    /// the OBSERVABLE split is the shimmer arm below).
    #[test]
    fn the_rain_ambience_factor_matches_the_csharp_maths() {
        let mut e = env(true);
        e.atmo = 1.0;
        // Dry sky: the 0.5 floor (`num10`).
        assert!((ambience_rain_factor(&e) - 0.5).abs() < 1e-6);
        // cloudAlpha 0.9: 0.9/9*10*0.5 + 0.5 = 1.0 exactly (the cap edge).
        e.cloud_alpha = 0.9;
        assert!((ambience_rain_factor(&e) - 1.0).abs() < 1e-6);
        // RAW alpha 1.5 (a TR_RAIN pin): 1.5/9*5 + 0.5 = 1.333… → cap 1.
        // The clamped feed would read 1.0 → 1.055… → cap 1: same HERE,
        // but the shimmer arm below splits them.
        e.cloud_alpha = 1.5;
        assert!((ambience_rain_factor(&e) - 1.0).abs() < 1e-6);
        // Shimmer 0.5 on RAW alpha 1.5: 1.333…*0.5 = 0.666… (UNDER the
        // cap — the raw value survives); the old clamped feed gave
        // 1.055…*0.5 = 0.527… — the observable deviation this fold fixes.
        e.shimmer_alpha = 0.5;
        let want = (1.5f32 / 9.0 * 10.0 * 0.5 + 0.5) * 0.5;
        assert!((ambience_rain_factor(&e) - want).abs() < 1e-6);
        assert!(want > 0.6, "the raw-alpha shimmer arm: {want}");
        // The atmo^4 depth factor applies AFTER the cap (`:11856`).
        e.shimmer_alpha = 0.0;
        e.cloud_alpha = 0.9;
        e.atmo = 0.5;
        assert!((ambience_rain_factor(&e) - 0.0625).abs() < 1e-6);
        // The zone gate picks State vs TowardStopping — it does NOT zero
        // the factor (the C# computes num11 unconditionally, `:11847`).
        e.zone_rain = false;
        assert!(ambience_rain_factor(&e) > 0.0);
    }

    /// W4-d130 final — `UpdateAmbientCueState`
    /// (`LegacyAudioSystem.cs:216-248`): the start frame plays at the
    /// CURRENT fade with NO increment; only the already-playing arm steps
    /// +0.005 (cap 1); the zero system volume stops WITHOUT touching the
    /// fade; a missing track moves nothing.
    #[test]
    fn the_ambient_cue_state_start_does_not_increment_the_fade() {
        use AmbientCueAction::*;
        // No track: nothing moves, fade included (`:218-221`).
        assert_eq!(ambient_cue_state_step(false, false, 0.4, 1.0), (0.4, NoTrack));
        // The start frame (`:230-236`): fade 0 stays 0 — the cue plays at
        // volume 0 and ramps from the NEXT frame (the common-track pair
        // incremented BEFORE the start: the retired deviation).
        assert_eq!(ambient_cue_state_step(true, false, 0.0, 1.0), (0.0, Start));
        assert_eq!(ambient_cue_state_step(true, false, 0.4, 1.0), (0.4, Start));
        // Playing: +0.005 per frame, capped at 1 (`:242-247`).
        let (f, a) = ambient_cue_state_step(true, true, 0.4, 1.0);
        assert_eq!(a, SetVolume);
        assert!((f - 0.405).abs() < 1e-6);
        assert_eq!(ambient_cue_state_step(true, true, 0.999, 1.0), (1.0, SetVolume));
        assert_eq!(ambient_cue_state_step(true, true, 1.0, 1.0), (1.0, SetVolume));
        // Zero system volume (`:222-229`): stop, KEEP the fade — a muted
        // ambient slider does not reset the ramp (it resumes at the same
        // fade when the slider returns).
        assert_eq!(
            ambient_cue_state_step(true, true, 0.4, 0.0),
            (0.4, StopKeepFade)
        );
        assert_eq!(
            ambient_cue_state_step(true, false, 0.4, 0.0),
            (0.4, StopKeepFade)
        );
    }

    /// W4-d130 final — `UpdateAmbientCueTowardStopping`
    /// (`LegacyAudioSystem.cs:250-277`): the fade decays UNCONDITIONALLY
    /// while playing (the common-track stop's `isMainTrackAudible` gate is
    /// NOT this arm's), a stopped cue zeroes the fade, and the fade-out
    /// takes exactly 200 frames from 1 at the 0.005 speed.
    #[test]
    fn the_ambient_cue_stop_fades_without_the_main_track_gate() {
        use AmbientCueAction::*;
        // Not playing → the fade zeroes, no sink touch (`:256-260`).
        assert_eq!(ambient_cue_stop_step(true, false, 0.4, 0.005), (0.0, ZeroFade));
        // Playing: -0.005 per frame regardless of the main track's state.
        let (f, a) = ambient_cue_stop_step(true, true, 0.4, 0.005);
        assert_eq!(a, SetVolume);
        assert!((f - 0.395).abs() < 1e-6);
        // The floor: the last step lands exactly 0 and STOPS (`:269-272`).
        assert_eq!(
            ambient_cue_stop_step(true, true, 0.005, 0.005),
            (0.0, StopZeroFade)
        );
        assert_eq!(
            ambient_cue_stop_step(true, true, 0.002, 0.005),
            (0.0, StopZeroFade)
        );
        // The full fade-out: 1 → 0 in ~200 frames at the 0.005 speed (the
        // rain stops, the loop keeps sounding for ~3⅓ s while the zone gate
        // is down). The f32 subtraction residual can add one frame — the
        // C# runs the SAME f32 arithmetic, so the count is the source's own.
        let mut fade = 1.0f32;
        let mut frames = 0;
        loop {
            let (f, a) = ambient_cue_stop_step(true, true, fade, 0.005);
            fade = f;
            frames += 1;
            if a == StopZeroFade {
                break;
            }
            assert!(frames < 400, "the fade must terminate");
        }
        assert!((199..=201).contains(&frames), "the ~200-frame fade: {frames}");
        assert_eq!(fade, 0.0);
        // No track: nothing moves (`:252-255`).
        assert_eq!(ambient_cue_stop_step(false, true, 0.4, 0.005), (0.4, NoTrack));
    }

    /// W4-d130 final — the wind cue's gate + factor (`Main.cs:11873-11885`):
    /// `|wind| >= 20/50 && SurfaceAtmospherics`, `|wind|*0.7 + 0.3` with the
    /// shimmer mute, the 1-cap, the ×0.9 and `atmo^4`.
    #[test]
    fn the_wind_ambience_gate_and_factor() {
        let mut e = env(true);
        e.atmo = 1.0;
        e.surface_atmospherics = true;
        e.wind_speed = 0.4; // the 20/50 boundary — inclusive (`>=`).
        assert!(ambience_wind_plays(&e));
        e.wind_speed = 0.39;
        assert!(!ambience_wind_plays(&e));
        e.wind_speed = -0.4; // the abs() gate.
        assert!(ambience_wind_plays(&e));
        e.surface_atmospherics = false;
        assert!(!ambience_wind_plays(&e));
        // The factor at |wind| 0.4: 0.4*0.7 + 0.3 = 0.58, ×0.9 = 0.522.
        e.wind_speed = 0.4;
        assert!((ambience_wind_factor(&e) - 0.522).abs() < 1e-6);
        // |wind| 1.0: 1.0 → cap 1 → ×0.9.
        e.wind_speed = 1.0;
        assert!((ambience_wind_factor(&e) - 0.9).abs() < 1e-6);
        // Shimmer halves BEFORE the cap (`:11874-11881`).
        e.shimmer_alpha = 0.5;
        assert!((ambience_wind_factor(&e) - 0.45).abs() < 1e-6);
    }

    // — W4-f39 closeout witnesses (written-not-run, code-only lane): the
    // event tracks the census found missing — flag24's SlimeRain 48
    // (`Main.cs:12919-12921`) and the surface-gated moon tail 30/32
    // (`:13247-13254`). —

    #[test]
    fn w4_f39_slime_rain_plays_48_on_the_surface_band() {
        // `:12919`: flag24 && !graveyard && (!bloodMoon || dayTime) &&
        // centre above the surface band → 48.
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 48, "the SlimeRain track");
        // Night + blood moon closes the gate (the blood-moon tail wins).
        let mut m = system();
        let mut e = env(false);
        e.slime_rain = true;
        e.blood_moon = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 2, "blood moon outranks the rain at night");
        // Night WITHOUT the blood moon keeps 48.
        let mut m = system();
        let mut e = env(false);
        e.slime_rain = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 48);
        // The graveyard cut.
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.graveyard = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 53);
        // Below the surface band the arm misses (the underground pair).
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.center_y = 1500.0; // > surface_band_px (1000)
        e.underground = true;
        m.decide_new_music(e);
        assert!(matches!(m.new_music, 4 | 31));
        // The day blood moon passes (`!bloodMoon || dayTime`).
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.blood_moon = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 48, "day blood moon still passes");
        // The surface edge is strict `<`.
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.center_y = e.surface_band_px;
        m.decide_new_music(e);
        assert_ne!(m.new_music, 48, "the surface band is strict <");
        // The slime rain outranks the shimmer zone.
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.shimmer = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 48, "slime rain outranks shimmer");
        // The eclipse still outranks the rain (`:12911` precedes `:12919`).
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.eclipse = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 27);
        // The boss scan outranks both (King Slime's 93).
        let mut m = system();
        let mut e = env(true);
        e.slime_rain = true;
        e.boss_music = Some(93);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 93);
    }

    #[test]
    fn w4_f39_the_moon_tail_overrides_the_whole_ladder_on_the_surface() {
        // `:13247-13254`: two plain ifs AFTER the chain — the event
        // tracks beat even the boss pick while the view is above
        // `worldSurface + 10` tiles (the pumpking/ice-queen fight music
        // only plays once the view drops below the band).
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = true;
        e.pumpkin_moon = true;
        e.boss_music = Some(97); // the pumpking's own track
        m.decide_new_music(e);
        assert_eq!(m.new_music, 30, "the surface tail beats the boss");
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = true;
        e.snow_moon = true;
        e.boss_music = Some(98);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 32);
        // Snow runs after pumpkin — both up, snow wins (`:13251` last).
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = true;
        e.pumpkin_moon = true;
        e.snow_moon = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 32);
        // Below the band the boss track keeps its slot.
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = false;
        e.pumpkin_moon = true;
        e.boss_music = Some(97);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 97);
        // The remix world bypasses the band gate at ANY depth.
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = false;
        e.remix_world = true;
        e.snow_moon = true;
        e.boss_music = Some(98);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 32);
        // The menu ladder returns BEFORE the tail (`Main.cs:12795`).
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.moon_tail_band = true;
        e.pumpkin_moon = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "the title track, not the event");
        // The music box still wins over the tail (the override pass runs
        // after `decide_new_music` returns — `Main.cs:11379-11781`).
        let mut m = system();
        let mut e = env(false);
        e.moon_tail_band = true;
        e.pumpkin_moon = true;
        e.music_box = 42;
        m.decide_new_music(e.clone());
        m.apply_music_box_override(&e);
        assert_eq!(m.new_music, 42);
    }

    #[test]
    fn the_biome_ladder_matches_the_source_order() {
        // The dungeon/mushroom/corrupt/meteor/graveyard/desert run in front
        // of the jungle/snow arms (`:13016-13079`), and the underground gate
        // keeps its hallow arm.
        let mut m = system();
        let mut e = env(true);
        e.dungeon = true;
        e.corrupt = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 23);
        let mut m = system();
        let mut e = env(true);
        e.mushroom_bg = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 29);
        let mut m = system();
        let mut e = env(true);
        e.corrupt = true;
        e.underground_strict = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 10);
        let mut m = system();
        let mut e = env(true);
        e.corrupt = true;
        e.crimson = true;
        e.blood_leads_evil = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 16);
        let mut m = system();
        let mut e = env(true);
        e.meteor = true;
        e.graveyard = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 2);
        let mut m = system();
        let mut e = env(true);
        e.graveyard = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 53);
        // W4-g40: the underground-desert arm (`Main.cs:13008`) sits
        // between the graveyard and the surface desert — track 61. It
        // outranks the surface desert (21) and the jungle/snow arms.
        let mut m = system();
        let mut e = env(true);
        e.underground_desert = true;
        e.desert = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 61, "UG desert beats surface desert");
        let mut m = system();
        let mut e = env(true);
        e.graveyard = true;
        e.underground_desert = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 53, "graveyard beats UG desert");
        let mut m = system();
        let mut e = env(true);
        e.underground_desert = true;
        e.jungle = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 61, "UG desert beats jungle");
        let mut m = system();
        let mut e = env(true);
        e.desert = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 21);
        // The jungle surface day is 7, the deep band 54; the snow splits
        // 14 surface / 20 underground.
        let mut m = system();
        let mut e = env(true);
        e.jungle = true;
        e.center_y = 500.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 7);
        let mut m = system();
        let mut e = env(true);
        e.jungle = true;
        e.center_y = 2500.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 54);
        let mut m = system();
        let mut e = env(true);
        e.snow = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 14);
        let mut m = system();
        let mut e = env(true);
        e.snow = true;
        e.underground_strict = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 20);
        // The hallow keeps the underground gate; the storm pair and the
        // ocean sit behind it (`:13082`/`:13139-13189`).
        let mut m = system();
        let mut e = env(true);
        e.underground = true;
        e.hallow = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 11);
        let mut m = system();
        let mut e = env(true);
        e.storm = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 52);
        let mut m = system();
        let mut e = env(true);
        e.ocean = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 22);
        let mut m = system();
        let mut e = env(false);
        e.ocean = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 43);
    }

    #[test]
    fn the_town_gate_needs_three_npcs_and_no_shadow_candle() {
        // `flag23` (`:12482`): TownNPCCount >= 3 && !ZoneShadowCandle; the
        // blood-moon night keeps the regular tail (`Main.cs:12939-12941`'s gates).
        let mut m = system();
        let mut e = env(true);
        e.town_npcs = 3;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 46);
        let mut m = system();
        let mut e = env(false);
        e.town_npcs = 3;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 47);
        // AUDIT-19 `a19-audio-tests-2-5`: the boundary is `>= 3` — two NPCs
        // must refuse both town tracks (they used to jump straight to 3).
        let mut m = system();
        let mut e = env(true);
        e.town_npcs = 2;
        m.decide_new_music(e);
        assert_ne!(m.new_music, 46);
        let mut m = system();
        let mut e = env(false);
        e.town_npcs = 2;
        m.decide_new_music(e);
        assert_ne!(m.new_music, 47);
        // AUDIT-19 `a19-audio-tests-2-5`: the shadow-candle veto falls
        // through the whole ladder to the day tail. `decide_new_music`
        // seeds its stream with `UnifiedRandom::new(1)`, so the day pair's
        // `Next(2)` coin flip is deterministic: the seed-1 first draw is
        // 534011718 (`unified_random.rs` GOLDEN_1) → sample 0.2487 → `Next(2)`
        // = 0, i.e. the `== 0 { 1 }` arm, track 1.
        let mut m = system();
        let mut e = env(true);
        e.town_npcs = 3;
        e.shadow_candle = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 1, "the veto falls through to the day tail");
    }

    /// W4-f40 FINAL — the lantern-night MUSIC census (`MusicID.cs` whole,
    /// `Main.UpdateAudio_DecideOnNewMusic` `:12458-13255` whole): the lantern
    /// night carries NO track — there is no Lantern MusicID, no lantern
    /// branch in the ladder, and `LanternNightActive` (`Main.cs:219`) is
    /// write-only (fed at `:58323`/`:63684`, never read). The night plays
    /// the ordinary tail: track 3 alone, town 47 with 3+ town NPCs — the
    /// `MusicEnv` carries no lantern field BY DESIGN (nothing to feed).
    #[test]
    fn w4_f40_the_lantern_night_is_ambient_only_no_music_track() {
        // The plain night: track 3 (`:12979`), no event override exists.
        let mut m = system();
        let e = env(false);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 3, "a lantern night plays the ordinary night track");
        // The town night: 47 (`flag23` `Main.cs:12939-12941`) — the ONLY lantern-adjacent
        // change a lantern night can ride is the town-NPC count, and that is
        // the town gate, not a lantern gate.
        let mut m = system();
        let mut e = env(false);
        e.town_npcs = 3;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 47, "the town arm, not a lantern arm");
        // The track table itself: 105 ids (`MusicID.Count`), no Lantern
        // entry — the negative census pin (a future MusicID addition would
        // need a C# re-read, not a guess).
        assert_eq!(MAX_MUSIC, 105);
    }

    #[test]
    fn dw_2_1_item4_cue_maps_to_the_item_legacy_track() {
        // `SoundID.Item4 = new LegacySoundStyle(2, 4)` (`SoundID.cs:422`) —
        // the dial arm's cue (`Player.cs:32943`/:32952), the same legacy
        // Item track as `Item_1`.
        assert_eq!(sound_type("Item_4"), 2);
    }

    #[test]
    fn w4_e28_item149_cue_maps_to_the_item_legacy_track() {
        // W4-e28 — the Ammo Box's use cue: `SoundID.Item149 = new
        // LegacySoundStyle(2, 149)` (`SoundID.cs:714`), played by
        // `Player.cs:32935` at `base.position`; `Sounds/Item_149.xnb`.
        assert_eq!(sound_type("Item_149"), 2);
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Item_149"));
    }

    #[test]
    fn w4_f34_item179_cue_maps_to_the_item_legacy_track() {
        // W4-f34 — the Dead Cells Potion Station's use cue:
        // `SoundID.Item179 = new LegacySoundStyle(2, 179).WithVolume(0.6f)`
        // (`SoundID.cs:774`), played by `Player.cs:32917` at
        // `base.position`; `Sounds/Item_179.xnb`. The 0.6 style volume rides
        // the doors arm's volume_scale, not this type mapping.
        assert_eq!(sound_type("Item_179"), 2);
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Item_179"));
    }

    #[test]
    fn the_cue_table_carries_the_legacy_ids() {
        // `CraftingEffects.cs:52` — `SoundEngine.PlaySound(7)`, `SoundID.Grab`
        // (`SoundID.cs`); the grant sound rides the legacy type 7.
        assert_eq!(sound_type("Grab"), 7);
        // Every cue's asset name is its table name (`Sounds/{name}.xnb`).
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Grab"));
    }

    #[test]
    fn the_chest_cue_table_carries_the_legacy_menu_and_unlock_ids() {
        // The chest open path's menu cues — open 10 (`Player.cs:33231`),
        // close 11 (`:33226`, the tick close `:33207`), re-open 12
        // (`:33236`) — and `Chest.Unlock`/`Chest.Lock`'s positional unlock
        // (`Chest.cs:404`/:478): `SoundID.MenuOpen/MenuClose/MenuTick = 10/
        // 11/12` and `SoundID.Unlock = 22` (`SoundID.cs:42/:44/:46/:66`).
        assert_eq!(sound_type("Menu_Open"), 10);
        assert_eq!(sound_type("Menu_Close"), 11);
        assert_eq!(sound_type("Menu_Tick"), 12);
        assert_eq!(sound_type("Unlock"), 22);
        for name in ["Menu_Open", "Menu_Close", "Menu_Tick", "Unlock"] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
    }

    /// S1-E-21 wave A — the item-use play's RNG contract: the case-2 draws
    /// ride the caller's `Main.rand` stream (the `UpdatePlayers` swap) and
    /// run only when the attenuation gate passed; the `GetRandomPitch`
    /// NextFloat rides the audio-only `SoundStyle._random` stream.
    #[test]
    fn s1_e_21a_the_use_sound_draws_ride_the_passed_stream_only_when_audible() {
        use tr_core::unified_random::UnifiedRandom;
        let idx = |name: &str| {
            crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.name == name)
                .unwrap() as u16
        };
        // An inaudible play (soundVolume 0) draws NOTHING from the gameplay
        // stream — the C# returns at `:369-372` before the switch.
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_use_sound(idx("Item1"), 0.0, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play consumes no gameplay draw");
        // An audible style-2 play draws exactly one Next(-6, 7)
        // (`LegacySoundPlayer.cs:632`) — the same value a bare stream draw
        // produces.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let want_pitch = witness.next_range(-6, 7) as f32 * 0.01;
        let cue = audio.play_use_sound(idx("Item2"), 0.0, 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("Item_2"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!(want_pitch.abs() <= 0.06, "the default window ±0.06");
        // Style 1 draws twice: Next(3) remap (`:541`) + the pitch roll.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let remap = witness.next_range(0, 3);
        let _ = witness.next_range(-6, 7);
        let cue = audio.play_use_sound(idx("Item1"), 0.0, 0.0, 0.0, &mut rng);
        let want = match remap {
            1 => "Item_18",
            2 => "Item_19",
            _ => "Item_1",
        };
        assert_eq!(cue, Some(want), "the style-1 remap rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // A trackable (case 42) draws nothing from the gameplay stream —
        // no pitch switch, the pinned variation (the port's D3 pin).
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let cue = audio.play_use_sound(idx("AbigailSummon"), 0.0, 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("abigail_summon"));
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
    }

    /// W4-d85 FINAL — the issue-report notify cue
    /// (`IssueReportsIndicator.cs:24`): the three variations register on the
    /// legacy id-42 path, the play picks one on the audio-only `style_random`
    /// (no gameplay stream exists for the unpositioned UI play), and the
    /// played-count seam ticks even headless.
    #[test]
    fn the_issue_report_notify_cue_registers_and_plays() {
        for n in ["dd2_explosive_trap_explode_0", "dd2_explosive_trap_explode_1", "dd2_explosive_trap_explode_2"] {
            assert!(UI_CUSTOM_CUES.contains(&n), "{n} in the UI list");
            assert_eq!(sound_type(n), 42, "{n} rides the trackable path");
        }
        let mut audio = Audio::new(None);
        let before = audio.played_count();
        let cue = audio.play_issue_report_notify();
        assert!(
            cue.is_some_and(|c| UI_CUSTOM_CUES.contains(&c)),
            "a variation of the family played ({cue:?})"
        );
        assert_eq!(audio.played_count(), before + 1, "the count ticks headless");
        // The variation pick rides `LegacySoundStyle.Random` (`style_random`,
        // `LegacySoundStyle.cs:20-30`) and the pitch roll rides
        // `SoundStyle._random` (`sound_style_random`, `SoundStyle.cs:40-43`);
        // a second play advances BOTH (the C# seeds are unobservable).
        let style_before = audio.style_random.clone();
        let sound_style_before = audio.sound_style_random.clone();
        let second = audio.play_issue_report_notify();
        assert!(second.is_some());
        assert_ne!(
            audio.style_random, style_before,
            "the variation draw (LegacySoundStyle.Random) advanced style_random"
        );
        assert_ne!(
            audio.sound_style_random, sound_style_before,
            "the GetRandomPitch NextFloat advanced sound_style_random"
        );
        // Muted: the façade `type.Style` draw still runs before the legacy
        // player's `soundVolume == 0` refusal (`SoundEngine.cs:99` evaluates
        // `type.Style` and `type.GetRandomPitch()` before calling
        // `LegacySoundPlayer.PlaySound`; `LegacySoundPlayer.cs:369-372` gates
        // inside). AUDIT-3 c0448.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let style_before = audio.style_random.clone();
        let sound_style_before = audio.sound_style_random.clone();
        assert_eq!(audio.play_issue_report_notify(), None);
        assert_ne!(
            audio.style_random, style_before,
            "the Style draw precedes the gate"
        );
        assert_ne!(
            audio.sound_style_random, sound_style_before,
            "the NextFloat precedes the gate"
        );
    }

    /// M2-MOUNT-4 (W4-c14) - the Santank ability cues' RNG/volume contract
    /// (`Mount.cs:3313` Item89 / `:3327` Item11): the INT overload
    /// (`SoundEngine.cs:102`) consumes NO `GetRandomPitch` NextFloat (the
    /// audio-only stream stays untouched), the attenuation gate precedes
    /// the ONE case-2 `Next(-6, 7)` pitch draw (`LegacySoundPlayer.cs:632`),
    /// and the 0.2 volumeScale rides `:1422` after the tweak (both styles
    /// have tweak 1.0 and volume 1.0, so the final gain is 0.2× the gate's).
    #[test]
    fn m4_the_santank_cues_draw_one_pitch_roll_and_no_style_random() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // The bank join: Item_89 was the gap (88/90 present, 89 absent).
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Item_89"));
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Item_11"));
        // A muted play draws NOTHING (`:369-372` precedes the switch) and
        // never touches the audio-only style stream.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(11);
        let peek = rng.peek();
        assert_eq!(audio.play_mount_ability_sound(89, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play consumes no gameplay draw");
        // The live `Main.soundVolume` gate restored (`:369-372`); the probes
        // above/below must not leak the muted listener into the audible arm.
        l.sound_volume = 1.0;
        audio.set_listener(l);
        // An audible play: exactly ONE Next(-6, 7) on the passed stream —
        // the same value a bare draw produces (the default case-2 window).
        let mut witness = UnifiedRandom::new(11);
        let want_pitch = witness.next_range(-6, 7) as f32 * 0.01;
        let cue = audio.play_mount_ability_sound(89, 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("Item_89"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!(want_pitch.abs() <= 0.06, "the default window ±0.06");
        // The missile cue rides the same shape.
        let _ = witness.next_range(-6, 7);
        let cue = audio.play_mount_ability_sound(11, 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("Item_11"));
        // The int overload consumes NO GetRandomPitch draw: two plays from
        // a fresh Audio leave the audio-only stream at its seed (the style
        // façade would advance it once per play).
        let mut rng = UnifiedRandom::new(3);
        let _ = audio.play_mount_ability_sound(89, 0.0, 0.0, &mut rng);
        let _ = audio.play_mount_ability_sound(11, 0.0, 0.0, &mut rng);
        let mut fresh = tr_core::unified_random::UnifiedRandom::new(1);
        assert_eq!(
            audio.sound_style_random.peek(),
            fresh.peek(),
            "the int overload never draws the style stream"
        );
    }

    /// S1-E-21a — the NPC hit/death cue families: the sound id 3 (the hits)
    /// and the sound id 4 (the deaths) carry the per-kind cues, and the
    /// `Sounds/Custom/` trackables ride the legacy id 42.
    #[test]
    fn the_npc_hit_and_death_cues_are_registered() {
        // The two families (`LegacySoundPlayer.cs:646`/`:673`).
        assert_eq!(sound_type("NPC_Hit_1"), 3);
        assert_eq!(sound_type("NPC_Hit_2"), 3);
        assert_eq!(sound_type("NPC_Killed_1"), 4);
        assert_eq!(sound_type("NPC_Killed_2"), 4);
        for name in ["NPC_Hit_1", "NPC_Hit_2", "NPC_Killed_1", "NPC_Killed_2"] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
        // The player's death cue (the legacy id 5, `Player.PlayDeathSound`,
        // `Player.cs:39100`).
        assert_eq!(sound_type("Player_Killed"), 5);
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Player_Killed"));
        // The custom trackables (`SoundID.CreateTrackable`, `SoundID.cs:842-1178`)
        // ride the legacy trackable path (the sound id 42).
        assert_eq!(sound_type("dd2_goblin_hurt_0"), 42);
        assert_eq!(sound_type("deerclops_hit_0"), 42);
        for name in ["dd2_goblin_hurt_0", "deerclops_hit_0", "deerclops_death"] {
            assert!(NPC_CUSTOM_CUES.contains(&name), "{name} in the custom list");
        }
    }

    /// S1-E-21 wave C — the NPC hit play's RNG contract
    /// (`LegacySoundPlayer.cs:646-672`): exactly one
    /// `Main.rand.Next(-10, 11) * 0.01` pitch draw (`:670`) on the caller's
    /// stream, only after the attenuation gate passed; the GetRandomPitch
    /// NextFloat rides the audio-only stream; the trackables (case 42)
    /// draw nothing from the gameplay stream.
    #[test]
    fn s1_e_21c_the_npc_hit_draws_ride_the_passed_stream_only_when_audible() {
        use tr_core::unified_random::UnifiedRandom;
        // An audible play draws exactly one Next(-10, 11).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let cue = audio.play_npc_hit_sound("NPC_Hit_1", 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("NPC_Hit_1"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // AUDIT-19 `a19-audio-tests-3-5`: the old `(-0.1..=0.1)` assert only
        // re-checked the witness's own draw; the pure helper pins the window.
        // `Family::Grab` must ask for exactly `Next(-10, 11)`.
        let mut probe = UnifiedRandom::new(7);
        let mut w = UnifiedRandom::new(7);
        let pitch =
            sound::legacy_family_pitch(sound::Family::Grab, &mut |lo, hi| probe.next_range(lo, hi));
        assert_eq!(pitch, w.next_range(-10, 11) as f32 * 0.01, "the grab window");
        // Muted (soundVolume 0): the gate refuses before the switch —
        // no gameplay draw (`:369-372` precedes `:646`).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_hit_sound("NPC_Hit_1", 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play is draw-free");
        // Out of attenuation range: also draw-free (`:390-397`).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_hit_sound("NPC_Hit_1", 5000.0, 0.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the inaudible play is draw-free");
        // A trackable hit (case 42, `LegacySoundPlayer.cs:1387-1392`): no gameplay draw; the
        // `LegacySoundStyle.Style` getter (`LegacySoundStyle.cs:20-30`) picks
        // `Random.Next(80, 86)` on the audio-only `style_random` stream
        // (`DD2_GoblinHurt`, 6 variations, `SoundID.cs:904`), AUDIT-3 c0441.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let mut style_witness = UnifiedRandom::new(1);
        let want = format!(
            "dd2_goblin_hurt_{}",
            style_witness.next_range(80, 86) - 80
        );
        assert_eq!(
            audio.play_npc_hit_sound("dd2_goblin_hurt_0", 0.0, 0.0, &mut rng),
            Some(want.as_str())
        );
        assert_eq!(audio.style_random, style_witness, "one Style draw");
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
    }

    /// W4-c13 — the voice-override hit play's RNG contract
    /// (`NPC.cs:82482-82516` — CatHurt `:82490`, BellHurt `:82503`,
    /// FrogHurt `:82515` → `SoundEngine.cs:93-99` → case 42
    /// `LegacySoundPlayer.cs:1387-1392`): the `GetRandomPitch` NextFloat
    /// rides the audio-only stream (variance 0.4), NO gameplay draw; the
    /// Bell arm (`BellHurt`, the legacy id-2 style 35, `SoundID.cs:1140`)
    /// instead spends ONE `Next(-6, 7)` on the strike's stream (case 2's
    /// default pitch arm `:632`, then the `:635-638` music overwrite).
    /// A muted/out-of-range play is gameplay-draw-free (the gate precedes
    /// the switch); an unknown row is the no-row refusal.
    #[test]
    fn w4_c13_the_voice_hit_plays_split_the_trackable_and_bell_paths() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 42 (the CatHurt arm): no gameplay draw, the audio-only
        // NextFloat moves (variance 0.4 ≠ 0).
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_voice_hit("CatHurt", 0.0, 0.0, &mut rng),
            Some("player_hit_cat")
        );
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
        assert_ne!(audio.sound_style_random, style_before, "the façade NextFloat");
        // The Bell arm: ONE Next(-6, 7) on the strike's stream + the
        // NextFloat; the cue is the style-35 asset.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_npc_voice_hit("BellHurt", 0.0, 0.0, &mut rng),
            Some("Item_35")
        );
        assert_eq!(rng, witness, "the Bell arm's one case-2 draw");
        // Muted: both paths refuse before any gameplay draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_voice_hit("CatHurt", 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_voice_hit("BellHurt", 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted plays are gameplay-draw-free");
        // Out of attenuation range: also draw-free.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_voice_hit("BellHurt", 5000.0, 0.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the inaudible Bell play is draw-free");
        // Commit 2's frog arm resolves; an unknown row draws nothing.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_voice_hit("FrogHurt", 0.0, 0.0, &mut rng),
            Some("player_hit_frog"),
            "commit 2 registered the frog arm"
        );
        assert_eq!(rng.peek(), peek);
        assert_eq!(audio.play_npc_voice_hit("NotAVoice", 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "an unknown row draws nothing");
    }

    /// S1-E-21h — the projectile cue play's RNG contract: every ported
    /// site is a legacy id-2 style play, so the case-2 pitch arm
    /// (`LegacySoundPlayer.cs:611-632`) rides the caller's stream ONLY
    /// after the attenuation gate passed — the default `Next(-6, 7)` on the
    /// unrowed styles, the dedicated `Next(-20, 21) * 0.001` (132) and
    /// `Next(-50, 51) * 0.003` (153) windows on those (`:618-623`, witnessed
    /// in `s1_e_21h_d76_the_proj_bank_gaps_and_the_whip_npc_families`) — the E21e/E21c
    /// attenuation-BEFORE-draws precedent, on the `UpdateProjectiles`
    /// stream the pool drain passes.
    #[test]
    fn s1_e_21h_the_proj_sound_draws_ride_the_passed_stream_only_when_audible() {
        use tr_core::unified_random::UnifiedRandom;
        // An audible bomb-blast play draws exactly one Next(-6, 7).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let roll = witness.next_range(-6, 7);
        let cue = audio.play_proj_sound((2, 14), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some("Item_14"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!((-0.06..=0.06).contains(&(roll as f32 * 0.01)));
        // Muted (soundVolume 0): the gate refuses before the switch —
        // no gameplay draw (`:369-372` precedes `:516`).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((2, 7), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play is draw-free");
        // Out of attenuation range: also draw-free (`:390-397`).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((2, 60), 5000.0, 0.0, 0.0, 1.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the inaudible play is draw-free");
        // The wave's whole style set resolves through the generated rows
        // to registered cues (the bank gaps closed: 14/17/33/74).
        for style in [5, 7, 8, 9, 11, 12, 14, 17, 20, 28, 33, 60, 74] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(3);
            let cue = audio
                .play_proj_sound((2, style), 0.0, 0.0, 0.0, 1.0, &mut rng)
                .unwrap_or_else(|| panic!("style {style} resolves"));
            // AUDIT-19 `a19-audio-tests-1-6`/`-3-1`: the old assert compared the
            // cue with the table lookup of itself (true by construction). Pin
            // the literal asset name and its legacy id instead.
            assert_eq!(cue, format!("Item_{style}").as_str());
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == cue && *t == 2),
                "cue {cue} tracks the id-2 family"
            );
        }
        // AUDIT-4 c3941: case 42 (`LegacySoundPlayer.cs:1376-1381`) plays every
        // `TrackableSounds[num]`, so the landed achievement row `(42, 0)` resolves
        // through the widened trackable gate and stays draw-free (no gameplay
        // pitch roll on the trackable path).
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((42, 0), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("achievement_complete")
        );
        assert_eq!(rng.peek(), peek, "the trackable draws no gameplay roll");
    }

    /// W4-d21 fold 2 — the digtoise joy cue (`SoundID.PalDigtoiseJoy`,
    /// `Projectile.cs:39171`, style 289 / id 42): the trackable case-42
    /// path plays the pinned single variation, NO gameplay draw (the
    /// GetRandomPitch NextFloat rides the audio-only stream). The landed
    /// `achievement_complete` row `(42, 0)` now plays through the widened
    /// trackable gate (AUDIT-4 c3941; C# case 42 plays every TrackableSounds
    /// row, `LegacySoundPlayer.cs:1376-1381`).
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_d21_the_digtoise_joy_cue_plays_the_trackable() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let cue = audio.play_proj_sound((42, 289), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some("pal_digtoise_joy"));
        assert_eq!(rng.peek(), peek, "the trackable draws no gameplay roll");
        assert!(PROJ_CUSTOM_CUES.contains(&"pal_digtoise_joy"));
        assert_eq!(sound_type("pal_digtoise_joy"), 42);
        // The landed `(42, 0)` row is witnessed once, in
        // `s1_e_21h_the_proj_sound_draws_ride_the_passed_stream_only_when_audible`.
    }

    /// AUDIT-4 c3941 — the live id-42 trackable cues (`SoundID.AbigailUpgrade`
    /// style 260, `SoundID.PalDigtoise` style 288, both `CreateTrackable` rows
    /// in `soundid.rs:476/497`) pass the id-42 gate instead of falling into
    /// the unlanded-cue refusal; C# case 42 plays every `TrackableSounds[num]`
    /// (`LegacySoundPlayer.cs:1387-1392`).
    #[test]
    fn a4_id42_gate_accepts_abigail_upgrade_and_pal_digtoise() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let cue = audio.play_proj_sound((42, 260), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert!(
            cue.is_some_and(|c| c.starts_with("abigail_upgrade_")),
            "AbigailUpgrade (42, 260) plays: {cue:?}"
        );
        let cue = audio.play_proj_sound((42, 288), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some("pal_digtoise"), "PalDigtoise (42, 288) plays");
    }

    /// S1-E-21h d76 — the second wave's bank gaps resolve (the cannon portal
    /// pair 114/115, the phantasmal pick 124/125, the golf strike 126, the
    /// drill hum 132, the whip tip 153/193, the sun dance 159, the missile
    /// latch 42) and the whip tip's id-3/4 NPC families ride the case-3/4
    /// façades (one gameplay pitch draw each, after the gate).
    #[test]
    fn s1_e_21h_d76_the_proj_bank_gaps_and_the_whip_npc_families() {
        use tr_core::unified_random::UnifiedRandom;
        for style in [42, 114, 115, 124, 125, 126, 132, 153, 159, 193] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(3);
            let cue = audio
                .play_proj_sound((2, style), 0.0, 0.0, 0.0, 1.0, &mut rng)
                .unwrap_or_else(|| panic!("style {style} resolves"));
            // AUDIT-19 `a19-audio-tests-1-6`/`-3-1`: the old assert compared the
            // cue with the table lookup of itself (true by construction). Pin
            // the literal asset name and its legacy id instead.
            assert_eq!(cue, format!("Item_{style}").as_str());
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == cue && *t == 2),
                "cue {cue} tracks the id-2 family"
            );
        }
        // The dedicated case-2 pitch arms (`LegacySoundPlayer.cs:618-623`):
        // 132 = Next(-20, 21) * 0.001, 153 = Next(-50, 51) * 0.003; 159
        // takes the default Next(-6, 7) arm on a fresh slot (with the ×0.75
        // volume tweak, `:580-588`). Each spends exactly one draw in its own
        // window, not the default `Next(-6, 7)`.
        for (style, lo, hi) in [(132, -20, 21), (153, -50, 51), (159, -6, 7)] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(3);
            let mut witness = UnifiedRandom::new(3);
            let _ = witness.next_range(lo, hi);
            let cue = audio
                .play_proj_sound((2, style), 0.0, 0.0, 0.0, 1.0, &mut rng)
                .unwrap_or_else(|| panic!("style {style} resolves"));
            assert_eq!(cue, format!("Item_{style}").as_str());
            assert_eq!(
                rng.peek(),
                witness.peek(),
                "style {style}: exactly one Next({lo}, {hi}) pitch draw"
            );
        }
        // The Crimson Whip's NPCHit9 (id 3): one Next(-10, 11) pitch draw.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_proj_sound((3, 9), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("NPC_Hit_9")
        );
        assert_eq!(rng.peek(), witness.peek(), "the case-3 pitch draw");
        // The Corrupt Whip's NPCDeath1 (id 4): one Next(-10, 11) pitch draw.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_proj_sound((4, 1), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("NPC_Killed_1")
        );
        assert_eq!(rng.peek(), witness.peek(), "the case-4 pitch draw");
        // The muted whip play draws nothing.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((4, 1), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play is draw-free");
    }

    /// S1-E-21h d75 part 2 - the Shatter play (`Projectile.cs:26219`,
    /// `PlaySound(13, x, y, 0, 0.35f)`): case 13 draws NOTHING
    /// (`LegacySoundPlayer.cs:783-792`), the gate precedes the play, the
    /// muted/inaudible plays refuse draw-free.
    #[test]
    fn s1_e_21h_d75_p2_the_shatter_play_is_draw_free() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_shatter_sound(0.0, 0.0, 0.35), Some("Shatter"));
        assert_eq!(rng.peek(), peek, "case 13 consumes no gameplay draw");
        // Muted: the gate refuses.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        assert_eq!(audio.play_shatter_sound(0.0, 0.0, 0.35), None);
        // Out of attenuation range: refuses (restore the listener first — a
        // muted listener would trip the `:369` volume gate instead).
        l.sound_volume = 1.0;
        audio.set_listener(l);
        assert_eq!(audio.play_shatter_sound(5000.0, 0.0, 0.35), None);
    }

    /// S1-E-21h d75 part 2 - the sonar trackable joins the drain's families:
    /// `(42, 311)` resolves to the pinned `sonar_potion` asset through wave
    /// A's facade - the `GetRandomPitch` NextFloat is audio-only, case 42
    /// draws nothing from the gameplay stream; the muted play refuses.
    #[test]
    fn s1_e_21h_d75_p2_the_sonar_trackable_rides_the_proj_drain() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((42, 311), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("sonar_potion")
        );
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
        assert!(ITEM_CUSTOM_CUES.contains(&"sonar_potion"), "the bank carries it");
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((42, 311), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
        // The portal pair's bank gaps closed.
        for style in [114, 115] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(3);
            let cue = audio
                .play_proj_sound((2, style), 0.0, 0.0, 0.0, 1.0, &mut rng)
                .unwrap_or_else(|| panic!("style {style} resolves"));
            // AUDIT-19 `a19-audio-tests-1-6`/`-3-1`: the old assert compared the
            // cue with the table lookup of itself (true by construction). Pin
            // the literal asset name and its legacy id instead.
            assert_eq!(cue, format!("Item_{style}").as_str());
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == cue && *t == 2),
                "cue {cue} tracks the id-2 family"
            );
        }
    }

    /// S1-E-21h f1 - the fourth batch's bank gaps (45/51/54/94/96/110/167)
    /// resolve to their literal `Item_<style>` assets on the id-2 family. The
    /// int-id routes (id-0 Dig, id-13 Shatter, id-4 NPCDeath style 6) are
    /// witnessed in `s1_e_21h_d75_p4_the_named_foxparks_row_and_the_int_routes`
    /// above — they are not re-run here (AUDIT-19 `a19-audio-tests-3-1`).
    /// Written, NOT run - code-only mode.
    #[test]
    fn s1_e_21h_f1_the_bank_gaps_and_int_id_routes_resolve() {
        use tr_core::unified_random::UnifiedRandom;
        for style in [45, 51, 54, 94, 96, 110, 167] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(3);
            let cue = audio
                .play_proj_sound((2, style), 0.0, 0.0, 0.0, 1.0, &mut rng)
                .unwrap_or_else(|| panic!("style {style} resolves"));
            // AUDIT-19 `a19-audio-tests-1-6`/`-3-1`: the old assert compared the
            // cue with the table lookup of itself (true by construction). Pin
            // the literal asset name and its legacy id instead.
            assert_eq!(cue, format!("Item_{style}").as_str());
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == cue && *t == 2),
                "cue {cue} tracks the id-2 family"
            );
        }
    }

    /// S1-E-21h d75 part 4 — the RainbowBoulder trackable joins the bank:
    /// d3's `rainbow_check_bounce` (`Projectile.cs:20124`) queues
    /// `(42, 274)`; the drain's id-42 façade resolves the pinned
    /// `rainbow_boulder` asset (`SoundID.cs:1066`, one variation, volume
    /// 1.0, variance 0). Case 42 draws NOTHING from the gameplay stream;
    /// the muted play refuses draw-free.
    #[test]
    fn s1_e_21h_d75_p4_the_rainbow_boulder_trackable_rides_the_proj_drain() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((42, 274), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("rainbow_boulder")
        );
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
        assert!(
            ITEM_CUSTOM_CUES.contains(&"rainbow_boulder"),
            "the bank carries it"
        );
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((42, 274), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// S1-E-21h d75 part 4 — the star chime's case-37 contract
    /// (`LegacySoundPlayer.cs:1337-1347`): TWO gameplay draws — the
    /// `Next(57, 59)` slot pick FIRST, then the `Next(-40, 41)` pitch;
    /// the Style×0.05 volume rides the façade (style 6 → ×0.30); the
    /// int overload draws no GetRandomPitch. Muted refuses draw-free.
    #[test]
    fn s1_e_21h_d75_p4_the_star_chime_draws_slot_then_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(57, 59);
        let _ = witness.next_range(-40, 41);
        let want = if slot == 57 { "Item_57" } else { "Item_58" };
        assert_eq!(audio.play_star_chime(6, 0.0, 0.0, &mut rng), Some(want));
        assert_eq!(rng.peek(), witness.peek(), "exactly two draws, slot first");
        // The bank keeps ONE canonical asset→play row under the case-37 id
        // (`a19-audio-cues-1`): C# `SoundID.Item57/58 =
        // new LegacySoundStyle(2, 57/58)` (`SoundID.cs:528`/`:530`) are the
        // separate style-facade rows in `SOUND_STYLES` (sound_id 2, style
        // 57/58) while the case-37 body loads the same `Item_57/58` assets
        // (`LegacySoundPlayer.cs:1337-1347`); ids 2 and 37 share the same
        // audibility class (`sound::play_sound`), so the duplicate `(..., 2)`
        // bank row is omitted (first-match `sound_type`).
        assert!(SFX_CUES.contains(&("Item_57", 37)) && SFX_CUES.contains(&("Item_58", 37)));
        assert!(!SFX_CUES.contains(&("Item_57", 2)), "canonical row is id 37");
        let s57 = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "Item57")
            .expect("C# SoundID.Item57 row");
        assert_eq!((s57.sound_id, s57.style), (2, 57), "SoundID.cs:528");
        let s58 = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "Item58")
            .expect("C# SoundID.Item58 row");
        assert_eq!((s58.sound_id, s58.style), (2, 58), "SoundID.cs:530");
        // Muted: the gate refuses before any draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_star_chime(10, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// S1-E-21h d75 part 4 — the FoxparksFlame façade pins the NAMED
    /// (2, 34) row at volume 0.15 (`SoundID.cs:1098`), not the plain
    /// Item34 (volume 1.0) the generic tuple lookup finds first. The
    /// style play draws one audio-only GetRandomPitch + one case-2
    /// gameplay pitch (`Next(-6, 7)`) after the gate; muted refuses
    /// draw-free.
    #[test]
    fn s1_e_21h_d75_p4_the_named_foxparks_row_and_the_int_routes() {
        use tr_core::unified_random::UnifiedRandom;
        let row = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "FoxparksFlame")
            .expect("the named row");
        assert_eq!((row.sound_id, row.style), (2, 34));
        assert_eq!(row.volume, 0.15, "the WithVolume(0.15f) arm");
        // AUDIT-19 `a19-audio-tests-2-9`: the cue play belongs to the test
        // named for it (it used to live in the rocket Item62 test). The
        // style play draws one audio-only GetRandomPitch plus one case-2
        // gameplay `Next(-6, 7)` after the gate.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(audio.play_foxparks_flame(0.0, 0.0, &mut rng), Some("Item_34"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // id 0 — the Dig thud: case 0 draws the variation pick THEN the
        // pitch (`LegacySoundPlayer.cs:442`/`:450`), two gameplay draws.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let variation = witness.next_range(0, 3);
        let _ = witness.next_range(-10, 11);
        let cue = audio.play_proj_sound((0, 0), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some(match variation { 0 => "Dig_0", 1 => "Dig_1", _ => "Dig_2" }));
        assert_eq!(rng.peek(), witness.peek(), "the Dig thud's two case-0 draws");
        // id 13 — the Shatter: case 13 draws NOTHING (`:783-792`). AUDIT-19
        // `a19-audio-tests-2-7`: this arm keeps only the ROUTE assertion; the
        // draw-free census lives once per route — the direct
        // `play_shatter_sound` test and the wall-break drain's case-13 arm.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(audio.play_proj_sound((13, 0), 0.0, 0.0, 0.0, 1.0, &mut rng), Some("Shatter"));
        // id 4 style 6 — the NPCDeath play: case 4's one pitch draw
        // (`:693`), no GetRandomPitch (the int overload).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(audio.play_proj_sound((4, 6), 0.0, 0.0, 0.0, 1.0, &mut rng), Some("NPC_Killed_6"));
        assert_eq!(rng.peek(), witness.peek(), "the NPCDeath style-6 pitch draw");
        // Muted: every int-id route refuses before its case draws.
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for (id, style) in [(0u16, 0i32), (13, 0), (4, 6)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_proj_sound((id, style), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "the muted id-{id} play is draw-free");
        }
    }

    /// S1-E-21h f1 fifth batch — the rocket families' Item62 bank gap
    /// resolves (`Kill_Bombs_DoUsualKillCode` `Projectile.cs:72019`/`:79478`),
    /// and the style plays its one case-2 `Next(-6, 7)` pitch draw on the
    /// caller's stream only when audible. Written, NOT run — code-only mode.
    #[test]
    fn s1_e_21h_f1_b5_the_rocket_item62_bank_gap_resolves() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        // The Item62 play is audible: one case-2 `Next(-6, 7)` pitch draw
        // (`:632`). AUDIT-19 `a19-audio-tests-2-9`: the FoxparksFlame play
        // that used to lead this test moved to the test named for it.
        let _ = witness.next_range(-6, 7);
        let cue = audio.play_proj_sound((2, 62), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some("Item_62"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one case-2 pitch draw");
        assert!(SFX_CUES.iter().any(|(n, _)| *n == cue.unwrap()));
        // Muted: the gate refuses before the case-2 switch — no draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((2, 62), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted Item62 play is draw-free");
    }

    /// S1-E-21h d77 deferred-arm wave — the queue's `volumeScale` term
    /// (`SoundEngine.cs:93`'s fourth argument): the DD2 Goblin Bomb's
    /// `Kill()` cue (`Projectile.cs:73165`) plays the case-2 style-14 asset
    /// at `type.Volume = 0.5` (`SoundID.cs:840`'s `.WithVolume(0.5f)`).
    /// The scale rides `LegacySoundPlayer.cs:1422` AFTER the gate and the
    /// case-2 tweaks — the RNG census and the refusal shape stay the
    /// stock-scale play's. WRITTEN NOT RUN (code-only).
    #[test]
    fn s1_e_21h_d77_the_goblin_bomb_scale_rides_after_the_gate_draw_free_census() {
        use tr_core::unified_random::UnifiedRandom;
        // AUDIT-19 `a19-audio-tests-2-1`/`-3-3`: the test never touched the
        // goblin bomb (it played the muted Item62 rocket). Play the DD2
        // Goblin Bomb's own case-2 style-14 asset at the call's 0.5 scale:
        // the SAME one `Next(-6, 7)` as the stock play (the scale is a
        // volume-only term, `LegacySoundPlayer.cs:1422`).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_proj_sound_scaled((2, 14), 0.0, 0.0, 0.0, 0.5, &mut rng),
            Some("Item_14"),
            "the DD2 Goblin Bomb's Item14 asset (`Projectile.cs:73165`)"
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // The row carries the C#'s own `.WithVolume(0.5f)` (`SoundID.cs:840`).
        let row = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "DD2_GoblinBomb")
            .expect("the style row");
        assert_eq!((row.sound_id, row.style, row.volume), (2, 14, 0.5));
        // A muted case-2 play refuses before the switch.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound_scaled((2, 14), 0.0, 0.0, 0.0, 0.5, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the muted Goblin Bomb play is draw-free");
    }

    /// S1-E-21h f1 owed-arm phase — the Stardust jellyfish 539's NPCDeath
    /// style-7 play (`Projectile.cs:73887`, `PlaySound(4, pos, 7)` — the
    /// int overload, NO `GetRandomPitch` draw) routes to the new
    /// `NPC_Killed_7` bank row and plays case 4's ONE `Next(-10, 11)` pitch
    /// draw after the gate (`sound.rs` `npc_killed_case4`, the style-6
    /// precedent). Written, NOT run — code-only mode.
    #[test]
    fn s1_e_21h_f1_owed_the_jellyfish_npcdeath7_routes_and_draws() {
        use tr_core::unified_random::UnifiedRandom;
        // The bank row exists: name → id 4 (the NPC_Killed family).
        assert!(
            SFX_CUES.contains(&("NPC_Killed_7", 4)),
            "the NPC_Killed_7 bank row (the Sounds/NPC_Killed_7.xnb asset ships)"
        );
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let cue = audio.play_proj_sound((4, 7), 0.0, 0.0, 0.0, 1.0, &mut rng);
        assert_eq!(cue, Some("NPC_Killed_7"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one case-4 pitch draw, no NextFloat");
        // Muted: the gate refuses before the case-4 draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_proj_sound((4, 7), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted NPCDeath7 play is draw-free");
    }

    /// S1-E-21h f1 final phase — the queue's sixth term (`volumeScale`,
    /// `SoundEngine.cs:93`'s fourth argument) adopted from d77's pushed
    /// seam (`9d35874a`). The DD2 Goblin Bomb's `Kill()` cue
    /// (`Projectile.cs:73165`) plays the case-2 style-14 asset at
    /// `type.Volume = 0.5` (`SoundID.cs:840`'s `.WithVolume(0.5f)`); the
    /// scale rides `LegacySoundPlayer.cs:1422` AFTER the gate and the
    /// case-2 tweaks — the RNG census and the refusal shape stay the
    /// stock-scale play's. f1's int-overload arms (0/13/4) keep their
    /// routes at any scale (every f1 int site passes 1.0). Written, NOT
    /// run — code-only mode.
    #[test]
    fn s1_e_21h_f1_final_the_volume_scale_rides_after_the_gate_draw_free_census() {
        use tr_core::unified_random::UnifiedRandom;
        // The 0.5-scale play draws the SAME one Next(-6, 7) as the stock
        // play (the scale is not an RNG input) and resolves Item_14.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        let cue = audio.play_proj_sound_scaled((2, 14), 0.0, 0.0, 0.0, 0.5, &mut rng);
        assert_eq!(cue, Some("Item_14"), "the goblin bomb is the Item14 asset");
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Muted: the gate refuses BEFORE the switch regardless of scale.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound_scaled((2, 14), 0.0, 0.0, 0.0, 0.5, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the muted scaled play is draw-free");
        // The style row itself keeps the C#'s 0.5 (`WithVolume`) — the
        // queue's term reproduces the call-site scale, not the row's.
        let row = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "DD2_GoblinBomb")
            .expect("the style row exists");
        assert_eq!((row.sound_id, row.style), (2, 14));
        assert_eq!(row.volume, 0.5, "SoundID.cs:840 WithVolume(0.5f)");
        // AUDIT-19 `a19-audio-tests-3-6`: the duplicate peek assertion that
        // stood here is gone. The Phantasmal Eye's case-29 slot-103 moan's
        // ×0.4 arm (`LegacySoundPlayer.cs:1025-1028`) is observable on the
        // pure helper's volume multiplier.
        let voice = crate::ambient_sound::critter_legacy_voice(
            29,
            103,
            &mut |_lo, _hi| 0,
            &|_| false,
        )
        .expect("style 103 is a case-29 row");
        assert_eq!((voice.slot, voice.volume_mult), (103, 0.4), "the eye's ×0.4 arm");
        // The int arms keep their façades under the scaled peer (f1's
        // drain shape): the id-4 cry still draws its ONE case-4 pitch.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let cue = audio.play_fighter_moan(29, 103, 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("Zombie_103"), "the eye's death moan slot");
        assert_eq!(rng.peek(), witness.peek(), "exactly one pitch draw");
        assert!(SFX_CUES.iter().any(|(n, t)| *n == "Zombie_103" && *t == 29));
    }

    // AUDIT-19 `a19-audio-tests-3-9`: the `(4, 7)` jellyfish claim is fully
    // covered by `s1_e_21h_f1_owed_the_jellyfish_npcdeath7_routes_and_draws`
    // (and its `f1_final` NPCHit29 neighbour); this strict-subset duplicate
    // was removed.

    /// S1-E-21h f1 FINAL phase — the second owed wave's façade routes:
    /// the 1054 SpiderBoulder's NPCHit29 (`Projectile.cs:76395`, the STYLE
    /// overload per AUDIT-19 `a19-audio-npc-hit-death-4` — one audio-only
    /// GetRandomPitch NextFloat, case 3's 20..54 ×0.5 arm + ONE
    /// `Next(-10, 11)` pitch after the gate, `LegacySoundPlayer.cs:646-
    /// 672`), the 1047 RainbowBoulder's case-42 trackable (`:72382`,
    /// `SoundID.cs:1066` — one variation, NO gameplay draw) and the 655
    /// BeeHive's default-Style NPCDeath1 (`:76627`, case 4's one pitch).
    /// Written, NOT run — code-only mode.
    #[test]
    fn s1_e_21h_f1_final_the_second_owed_wave_routes_resolve() {
        use tr_core::unified_random::UnifiedRandom;
        // The bank rows exist.
        assert!(SFX_CUES.contains(&("NPC_Hit_29", 3)));
        assert!(SFX_CUES.contains(&("Item_89", 2)));
        assert!(NPC_CUSTOM_CUES.contains(&"rainbow_boulder"));
        // AUDIT-19 `a19-audio-tests-3-4`: the jellyfish NPCDeath-7 block that
        // stood here was the third copy of the same `(4, 7)` claim (see
        // `s1_e_21h_f1_owed_the_jellyfish_npcdeath7_routes_and_draws`); this
        // test keeps only its named NPCHit29 route.
        let mut audio = Audio::new(None);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        // Muted: the gate refuses BEFORE the draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_death_int(7, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted cry is draw-free");
        // Restore the live volume: the `(3, 29)` route below is the AUDIBLE
        // arm (the gate reads `Main.soundVolume`, `:369-372`).
        l.sound_volume = 1.0;
        audio.set_listener(l);
        assert_eq!(
            audio.play_proj_sound((3, 29), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("NPC_Hit_29")
        );
        assert_eq!(rng.peek(), witness.peek(), "one case-3 pitch, no gameplay NextFloat");
        // RainbowBoulder: the case-42 trackable draws NOTHING.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((42, 274), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("rainbow_boulder")
        );
        assert_eq!(rng.peek(), peek, "the trackable play is draw-free");
        // NPCDeath1 (the BeeHive's default Style): one case-4 pitch.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_proj_sound((4, 1), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("NPC_Killed_1")
        );
        assert_eq!(rng.peek(), witness.peek(), "one case-4 pitch");
        // Item89 (the 1037/1049 cue): the case-2 one-draw contract.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_proj_sound((2, 89), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("Item_89")
        );
        assert_eq!(rng.peek(), witness.peek(), "one case-2 pitch");
        // Muted: every route refuses before its draws.
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for (id, style) in [(3u16, 29i32), (42, 274), (4, 1), (2, 89)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_proj_sound((id, style), 0.0, 0.0, 0.0, 1.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "({id},{style}) muted is draw-free");
        }
    }

    /// S1-E-21 wave C — the NPC death play's RNG contract
    /// (`LegacySoundPlayer.cs:673-695`): one `Next(-10, 11)` pitch draw
    /// (`:693`) after the gate; the muted play draws nothing.
    #[test]
    fn s1_e_21c_the_npc_death_draws_ride_the_passed_stream_only_when_audible() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_npc_death_sound("NPC_Killed_2", 0.0, 0.0, &mut rng),
            Some("NPC_Killed_2")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_death_sound("NPC_Killed_2", 0.0, 0.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek);
        // The Deerclops' death trackable: no gameplay draw.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_death_sound("deerclops_death", 0.0, 0.0, &mut rng),
            Some("deerclops_death")
        );
        assert_eq!(rng.peek(), peek);
    }

    /// S1-E-21 wave C — the per-type cue selection rides the generated
    /// style table: the legacy asset name maps to `NPCHitN`/`NPCDeathN`
    /// (`SoundID.cs`), the trackable pins map back through the `trackable`
    /// field, and the case-3/4 volume arms reach the played style.
    #[test]
    fn s1_e_21c_the_hit_and_death_cues_resolve_their_style_rows() {
        let hit1 = npc_sound_style("NPC_Hit_1", "NPC_Hit_", 3).unwrap();
        assert_eq!((hit1.sound_id, hit1.style), (3, 1));
        let hit57 = npc_sound_style("NPC_Hit_57", "NPC_Hit_", 3).unwrap();
        assert_eq!((hit57.sound_id, hit57.style), (3, 57));
        let death10 = npc_sound_style("NPC_Killed_10", "NPC_Killed_", 4).unwrap();
        assert_eq!((death10.sound_id, death10.style), (4, 10));
        // The trackables: the `_0` pin maps back to its style; the
        // Deerclops' hit carries the 0.3 style volume (`SoundID.cs`'s
        // `WithVolume(0.3f)`).
        let gob = npc_sound_style("dd2_goblin_hurt_0", "NPC_Hit_", 3).unwrap();
        assert_eq!((gob.sound_id, gob.variations), (42, 6));
        let deer = npc_sound_style("deerclops_hit_0", "NPC_Hit_", 3).unwrap();
        assert_eq!(deer.sound_id, 42);
        assert!((deer.volume - 0.3).abs() < 1e-6);
        let deer_death = npc_sound_style("deerclops_death", "NPC_Killed_", 4).unwrap();
        assert_eq!((deer_death.sound_id, deer_death.variations), (42, 1));
        // The two bank-gap closures: the Headless Horseman's rows.
        assert!(sfx_cue_registered("NPC_Hit_12"));
        assert!(sfx_cue_registered("NPC_Killed_18"));
        // An unknown name resolves to nothing (a bank gap, never a guess).
        assert!(npc_sound_style("NPC_Hit_999", "NPC_Hit_", 3).is_none());
        // AUDIT-19 `a19-audio-tests-4-5`: a prefix-matched but non-numeric
        // suffix is a parse failure (`None`), not the `_0` trackable fallback.
        assert!(npc_sound_style("NPC_Hit_abc", "NPC_Hit_", 3).is_none());
    }

    /// S1-E-21 wave B — the tile-place play's RNG contract: the case-0
    /// `Main.rand.Next(3)` variation pick + `Next(-10, 11) * 0.01` pitch
    /// (`LegacySoundPlayer.cs:442-450`) ride the caller's stream (the
    /// `UpdatePlayers` swap at the placement sites) in that order; the
    /// Coins case (`:865-869`) draws NOTHING; a muted play draws nothing
    /// (the C# returns at `:433-436` before the switch).
    #[test]
    fn s1_e_21b_the_dig_variation_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let variation = witness.next_range(0, 3);
        let _pitch = witness.next_range(-10, 11) as f32 * 0.01;
        let cue = audio.play_place_sound((0, 1), 0.0, 0.0, &mut rng);
        let want = match variation {
            0 => "Dig_0",
            1 => "Dig_1",
            _ => "Dig_2",
        };
        assert_eq!(cue, Some(want), "the Next(3) pick rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // Coins (case 18) draws nothing — no pitch, no variation.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let cue = audio.play_place_sound((18, 1), 0.0, 0.0, &mut rng);
        assert_eq!(cue, Some("Coins"));
        assert_eq!(rng.peek(), peek, "the Coins play consumes no draw");
        // The style arms (127 → Item30, 314 → Item52) ride wave A's case-2
        // path: one Next(-6, 7) pitch draw after the gate, plus the
        // GetRandomPitch NextFloat on the audio-only stream.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_place_sound((2, 30), 0.0, 0.0, &mut rng),
            Some("Item_30")
        );
        assert_eq!(rng.peek(), witness.peek(), "one case-2 gameplay draw");
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_place_sound((2, 52), 0.0, 0.0, &mut rng),
            Some("Item_52")
        );
        assert_eq!(rng.peek(), witness.peek());
        // Muted (soundVolume 0): every arm draws NOTHING from the gameplay
        // stream — the gate precedes the switch (`:433-436`).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for cue_id in [(0u16, 1u16), (18, 1), (2, 30), (2, 52)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_place_sound(cue_id, 0.0, 0.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "{cue_id:?}: the muted play is draw-free");
        }
        // Every placement cue resolves to a registered bank asset.
        for name in ["Dig_0", "Dig_1", "Dig_2", "Coins", "Item_30", "Item_52"] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
    }

    /// S1-E-21 wave D — the fast-run footstep's RNG contract: case 17's
    /// `Main.rand.Next(-10, 11) * 0.01` pitch (`LegacySoundPlayer.cs:862`)
    /// rides the caller's stream (the `UpdatePlayers` swap) and runs only
    /// after the attenuation gate passed; the int overload draws no
    /// `GetRandomPitch` NextFloat (`SoundEngine.cs:102-108`). The Moon Lord
    /// legs' Item-24 arm is the int overload's case-2 body too — AUDIT-19
    /// `a19-audio-player-world-1`: no façade NextFloat is consumed there.
    #[test]
    fn s1_e_21d_the_footstep_pitch_draw_rides_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        // Audible: exactly one Next(-10, 11) gameplay draw, nothing else.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let roll = witness.next_range(-10, 11);
        assert_eq!(audio.play_step_sound((17, -1), 0.0, 0.0, &mut rng), Some("Run"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!(roll.abs() <= 10, "the window is -10..=10");
        // Muted (soundVolume 0): the gate precedes the switch — no draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_step_sound((17, -1), 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted play is draw-free");
        // The Moon Lord legs' arm (type 2 style 24): the INT overload's case-2
        // body — one Next(-6, 7) pitch draw on the gameplay stream after the
        // gate, no façade NextFloat (`Item_24` has no volume/pitch special
        // arm). AUDIT-19 `a19-audio-player-world-1`.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            audio.play_step_sound((2, 24), 0.0, 0.0, &mut rng),
            Some("Item_24")
        );
        assert_eq!(rng.peek(), witness.peek(), "one case-2 gameplay draw");
        // Both footstep cues resolve to registered bank assets.
        assert_eq!(sound_type("Run"), 17);
        for name in ["Run", "Item_24"] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
    }

    /// S1-E-21e — the fighter moans' RNG contract: the moan arms' rolls ride
    /// the caller's stream (`UpdateNPCs`, `Main.cs:18047`), and each legacy
    /// case's slot/pitch draws run AFTER the attenuation gate on the SAME
    /// stream (`LegacySoundPlayer.cs:369-436`'s prologue precedes the
    /// switch). Case 14 draws one slot and no pitch (`:793-824`), case 26 a
    /// slot + a pitch (`:969-978`), case 29 one pitch behind the playing
    /// guard (`:1008-1050`); a muted or out-of-range play consumes nothing.
    #[test]
    fn s1_e_21e_the_moan_draws_ride_the_passed_stream_after_the_gate() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 14 default (`:817`): exactly one Next(3) slot draw, NO pitch.
        // Seed 7 draws 1 → Zombie_1.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _slot = witness.next_range(0, 3);
        assert_eq!(
            audio.play_fighter_moan(14, 1, 0.0, 0.0, &mut rng),
            Some("Zombie_1")
        );
        assert_eq!(rng.peek(), witness.peek(), "one slot draw, no pitch draw");
        // Case 14 style 542 (`:796-803`): slot 7 pinned, ZERO draws.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_fighter_moan(14, 542, 0.0, 0.0, &mut rng),
            Some("Zombie_7")
        );
        assert_eq!(rng.peek(), peek, "the pinned slot draws nothing");
        // Case 14 styles 489/586 (`:805-813`): the Next(21, 24) slot arm,
        // still no pitch. Seed 7 draws 22 → Zombie_22.
        for style in [489, 586] {
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _slot = witness.next_range(21, 24);
            assert_eq!(
                audio.play_fighter_moan(14, style, 0.0, 0.0, &mut rng),
                Some("Zombie_22")
            );
            assert_eq!(rng.peek(), witness.peek(), "one slot draw, no pitch draw");
        }
        // Case 26 (`:969-978`): Next(3, 5) + one Next(-10, 11) pitch. Seed 7
        // draws 3 then 8 → Zombie_3.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _slot = witness.next_range(3, 5);
        let _pitch = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_fighter_moan(26, 1, 0.0, 0.0, &mut rng),
            Some("Zombie_3")
        );
        assert_eq!(rng.peek(), witness.peek(), "slot + pitch");
        // Case 29 (`:1008-1050`): the Style IS the slot, one pitch draw.
        // Seed 7 draws -2; the moan styles 6/7/8 keep mult 1.0.
        for style in [6, 7, 8] {
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _pitch = witness.next_range(-10, 11);
            assert_eq!(
                audio.play_fighter_moan(29, style, 0.0, 0.0, &mut rng),
                Some(match style {
                    6 => "Zombie_6",
                    7 => "Zombie_7",
                    _ => "Zombie_8",
                })
            );
            assert_eq!(rng.peek(), witness.peek(), "one pitch draw");
        }
        // Muted (soundVolume 0): cases 14/26/29 are NOT ambient-scaling
        // (`LegacySoundPlayer.cs:1451-1473`) — the gate precedes the switch
        // and the play is draw-free.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for (case, style) in [(14u32, 1i32), (14, 542), (14, 489), (26, 1), (29, 7)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_fighter_moan(case, style, 0.0, 0.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "case {case}: the muted play is draw-free");
        }
        // Out of range (distance >= SOUND_ATTENUATION_DISTANCE): the gate
        // refuses before any draw, volume back at 1.
        let mut l = audio.listener;
        l.sound_volume = 1.0;
        audio.set_listener(l);
        for (case, style) in [(14u32, 1i32), (26, 1), (29, 7)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(
                audio.play_fighter_moan(case, style, 3000.0, 0.0, &mut rng),
                None
            );
            assert_eq!(rng.peek(), peek, "case {case}: the far play is draw-free");
        }
        // Every moan asset resolves to a registered bank row.
        for name in [
            "Zombie_0",
            "Zombie_1",
            "Zombie_2",
            "Zombie_3",
            "Zombie_4",
            "Zombie_5",
            "Zombie_6",
            "Zombie_7",
            "Zombie_8",
            "Zombie_21",
            "Zombie_22",
            "Zombie_23",
            "Zombie_109",
        ] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
    }

    /// W4-f2 — the IdleSounds case-29 bank rows (styles 24-87,
    /// `NPC.cs:91339`): every slot registers at legacy id 29, the
    /// play resolves the slot's own asset with ONE pitch draw on the
    /// passed stream (the case-29 contract), and the ×0.5 band rides the
    /// volume (the headless play returns the asset name).
    #[test]
    fn w4_f2_the_idle_case29_bank_rows_play_with_one_pitch_draw() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        for style in 24i32..=87 {
            let name = format!("Zombie_{style}");
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == name && *t == 29),
                "{name} registers at legacy id 29"
            );
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _pitch = witness.next_range(-10, 11);
            let played = audio.play_fighter_moan(29, style, 0.0, 0.0, &mut rng);
            assert_eq!(played.map(|s| s.to_string()), Some(name.clone()));
            assert_eq!(rng.peek(), witness.peek(), "style {style}: one pitch draw");
        }
    }

    /// W4-f2 reconcile (e9 union, research/94 §3/§5) — the Vile Spit's
    /// int style-9 cry (`NPC.cs:21575`) and the Ghost's NPCDeath55 façade
    /// (`:24845`): both resolve to registered bank rows, the int peer
    /// draws ONE case-4 pitch with no NextFloat, the façade adds the
    /// audio-only NextFloat; muted plays draw nothing.
    #[test]
    fn w4_e9_the_spit_and_ghost_death_rows_follow_the_overload_split() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        assert!(sfx_cue_registered("NPC_Killed_9"));
        assert!(sfx_cue_registered("NPC_Killed_55"));
        // The int overload (style 9): one Next(-10, 11), no NextFloat.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_death_int(9, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_9")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_eq!(audio.sound_style_random, style_before, "no NextFloat");
        // The style façade (NPCDeath55): the same draw + the NextFloat.
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            audio.play_npc_death_style(55, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_55")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_ne!(audio.sound_style_random, style_before, "the NextFloat");
        // Muted: both peers draw nothing (the gate precedes the switch).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_death_int(9, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_death_style(55, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// W4-f2 closeout (e9b tail union, research/94 §10) — the tail bank
    /// rows: Medusa's int style-17 gaze (`NPC.cs:57049`), the balloon
    /// pops' NPCDeath63 façade (`NPC.cs:44220`/`:48531`/`:48642`; the
    /// `DeathSound = SoundID.NPCDeath63` rows at `:16756`/`:17677`), the Queen
    /// Slime's case-65 moan bank (`NPC.cs:46320` → `LegacySoundPlayer.cs:1393-
    /// 1413`, ONE `Next(115, 118)` slot draw, no pitch), the four Item
    /// cues (`Item167/170/172/150` — case 2's one `Next(-6, 7)` each) and
    /// the Pal/StatueMimic trackables (case 42 — the façade NextFloat on
    /// the audio-only stream, NO gameplay draw, the laugh's `_0` pin).
    #[test]
    fn w4_f2_the_tail_bank_rows_follow_the_overload_split() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        for name in [
            "NPC_Killed_17",
            "NPC_Killed_63",
            "Zombie_115",
            "Zombie_116",
            "Zombie_117",
            "Item_167",
            "Item_170",
            "Item_172",
            "Item_150",
        ] {
            assert!(sfx_cue_registered(name), "{name} in the bank");
        }
        for name in [
            "pal_cattiva_pain",
            "pal_foxparks_pain",
            "pal_cattiva_joy",
            "pal_foxparks_joy",
            "statuemimic_scare",
            "statuemimic_jump",
            "statuemimic_laugh_0",
        ] {
            assert!(NPC_CUSTOM_CUES.contains(&name), "{name} in the custom list");
        }
        // Medusa's gaze: the int overload, one case-4 pitch, no NextFloat.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_death_int(17, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_17")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_eq!(audio.sound_style_random, style_before, "no NextFloat");
        // The balloon pop: the façade adds the audio-only NextFloat.
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            audio.play_npc_death_style(63, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_63")
        );
        assert_eq!(rng.peek(), witness.peek(), "one gameplay draw");
        assert_ne!(audio.sound_style_random, style_before, "the NextFloat");
        // The Queen Slime moan: ONE slot draw Next(115, 118), no pitch.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(115, 118);
        let style_before = audio.sound_style_random.clone();
        let expected: &'static str = match slot {
            115 => "Zombie_115",
            116 => "Zombie_116",
            _ => "Zombie_117",
        };
        let played = audio
            .play_queen_slime_moan(0.0, 0.0, &mut rng)
            .expect("the gate passes");
        assert_eq!(played, expected);
        assert_eq!(rng.peek(), witness.peek(), "the slot pick is the only draw");
        assert_eq!(audio.sound_style_random, style_before, "no NextFloat");
        // The four Item cues: the façade + case 2's one Next(-6, 7).
        let mut witness2 = UnifiedRandom::new(7);
        let _ = witness2.next_range(-6, 7);
        for style in [167, 170, 172, 150] {
            let mut rng = UnifiedRandom::new(7);
            let expected: &'static str = match style {
                167 => "Item_167",
                170 => "Item_170",
                172 => "Item_172",
                _ => "Item_150",
            };
            let played = audio
                .play_npc_item_cue(style, 0.0, 0.0, &mut rng)
                .expect("the bank row resolves");
            assert_eq!(played, expected);
            assert_eq!(rng.peek(), witness2.peek(), "style {style}: one pitch");
        }
        // The trackables: NO gameplay draw; the façade NextFloat rides
        // the audio-only stream; the single-variation cues keep their bare
        // names and the laugh draws its variation through `Style`
        // (`LegacySoundStyle.cs:20-30`, 3 variations, `SoundID.cs:1134`).
        for cue in ["pal_cattiva_pain", "pal_foxparks_joy", "statuemimic_scare"] {
            let style_before = audio.sound_style_random.clone();
            assert_eq!(audio.play_npc_trackable(cue, 0.0, 0.0), Some(cue));
            assert_ne!(audio.sound_style_random, style_before, "{cue}: the NextFloat");
        }
        let mut style_witness = UnifiedRandom::new(1);
        let want_laugh = format!(
            "statuemimic_laugh_{}",
            style_witness.next_range(314, 317) - 314
        );
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_trackable("statuemimic_laugh_0", 0.0, 0.0),
            Some(want_laugh.as_str())
        );
        assert_ne!(audio.sound_style_random, style_before, "laugh: the NextFloat");
        assert_eq!(audio.style_random, style_witness, "laugh: one Style draw");
        // Unregistered names refuse (the bank-gap guard); eow_dig is a
        // registered NPC custom cue but has its own play (play_eow_dig).
        assert_eq!(audio.play_npc_trackable("eow_dig", 0.0, 0.0), Some("eow_dig"));
        assert_eq!(audio.play_npc_trackable("not_a_cue", 0.0, 0.0), None);
        // Muted: every tail play draws nothing on either stream.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let style_before = audio.sound_style_random.clone();
        assert_eq!(audio.play_npc_death_int(17, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_death_style(63, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_queen_slime_moan(0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_item_cue(167, 0.0, 0.0, &mut rng), None);
        assert_eq!(audio.play_npc_trackable("pal_cattiva_pain", 0.0, 0.0), None);
        assert_eq!(rng.peek(), peek, "no gameplay draws while muted");
        // The façade NextFloats are consumed BEFORE the gate
        // (`SoundEngine.cs:99`) — the audio-only stream still advances on
        // the façade peers; the int peers (17/65) never draw it.
        assert_ne!(audio.sound_style_random, style_before);
    }

    /// S1-E-21i — the wall-break play's RNG contract
    /// (`WorldGen.cs:61024-61036`'s four arms): Shatter (13) draws NOTHING,
    /// Grass (6) draws one `Next(-30, 31)`, NPCHit25 draws one
    /// `Next(-10, 11)` (wave C's façade), Dig (0) draws the `Next(3)`
    /// variation + one `Next(-10, 11)` (wave B's case 0) — each on the
    /// caller's stream, only after the attenuation gate passed.
    #[test]
    fn s1_e_21i_the_wall_break_draws_ride_the_passed_stream_only_when_audible() {
        use tr_core::unified_random::UnifiedRandom;
        // Shatter: no gameplay draw, no pitch (`LegacySoundPlayer.cs:783-792`).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_wall_break_sound((13, 1), 0.0, 0.0, &mut rng),
            Some("Shatter")
        );
        assert_eq!(rng.peek(), peek, "case 13 consumes no gameplay draw");
        // Grass: exactly one Next(-30, 31) (`:714`).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let roll = witness.next_range(-30, 31);
        assert_eq!(
            audio.play_wall_break_sound((6, 1), 0.0, 0.0, &mut rng),
            Some("Grass")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!(roll.abs() <= 30, "the window is -30..=30");
        // AUDIT-19 `a19-audio-tests-3-5`: the `peek()` witness above pins the
        // DRAW COUNT only (any window consumes one sample). Pin the window
        // itself through the pure family helper: it must ask for exactly
        // `Next(-30, 31)` or the same seed yields a different pitch.
        let mut probe = UnifiedRandom::new(7);
        let mut w = UnifiedRandom::new(7);
        let pitch =
            sound::legacy_family_pitch(sound::Family::Grass, &mut |lo, hi| probe.next_range(lo, hi));
        assert_eq!(pitch, w.next_range(-30, 31) as f32 * 0.01, "the grass window");
        // NPCHit25: wave C's case-3 façade — one Next(-10, 11) (`:670`).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_wall_break_sound((3, 25), 0.0, 0.0, &mut rng),
            Some("NPC_Hit_25")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Dig: wave B's case-0 path — Next(3) + Next(-10, 11) (`:442`/:450).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let variation = witness.next_range(0, 3);
        let _ = witness.next_range(-10, 11);
        let cue = audio.play_wall_break_sound((0, 1), 0.0, 0.0, &mut rng);
        let want = match variation {
            0 => "Dig_0",
            1 => "Dig_1",
            _ => "Dig_2",
        };
        assert_eq!(cue, Some(want), "the variation pick rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // Muted (soundVolume 0): every arm is draw-free — the gate
        // (`:369-436`) precedes the switch.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for cue_id in [(13u16, 1u16), (6, 1), (3, 25), (0, 1)] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_wall_break_sound(cue_id, 0.0, 0.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "{cue_id:?}: the muted play is draw-free");
        }
        // Out of attenuation range: also draw-free (`:390-397`).
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_wall_break_sound((6, 1), 5000.0, 0.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek);
        // The wall cues resolve to registered bank assets.
        assert_eq!(sound_type("Mech_0"), 28);
        for name in ["Shatter", "Grass", "NPC_Hit_25", "Dig_0", "Mech_0"] {
            assert!(SFX_CUES.iter().any(|(n, _)| *n == name), "{name} in the table");
        }
    }

    /// S1-E-21i — the door play's RNG contract: cases 8/9
    /// (`LegacySoundPlayer.cs:736`/`:747`) draw exactly one
    /// `Next(-20, 21) * 0.01` on the caller's stream after the gate; the
    /// int overload draws no `GetRandomPitch` NextFloat; a muted or
    /// out-of-range play draws nothing.
    #[test]
    fn s1_e_21i_the_door_pitch_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        for open in [true, false] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let roll = witness.next_range(-20, 21);
            let want = if open { "Door_Opened" } else { "Door_Closed" };
            assert_eq!(audio.play_door_sound(open, 0.0, 0.0, &mut rng), Some(want));
            assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
            assert!(roll.abs() <= 20, "the window is -20..=20");
            // AUDIT-19 `a19-audio-tests-3-5`: pin the window itself, not just
            // the draw count — `Family::Door` must ask for `Next(-20, 21)`.
            let mut probe = UnifiedRandom::new(7);
            let mut w = UnifiedRandom::new(7);
            let pitch = sound::legacy_family_pitch(sound::Family::Door, &mut |lo, hi| {
                probe.next_range(lo, hi)
            });
            assert_eq!(pitch, w.next_range(-20, 21) as f32 * 0.01, "the door window");
        }
        // Muted: both arms draw-free.
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for open in [true, false] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_door_sound(open, 0.0, 0.0, &mut rng), None);
            assert_eq!(rng.peek(), peek, "the muted door play is draw-free");
        }
        // Out of range: draw-free too.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_door_sound(true, 5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// S1-E-21i — the switch-click play's RNG contract: case 28
    /// (`LegacySoundPlayer.cs:997-1007`) draws exactly one
    /// `Next(-10, 11) * 0.01` (`:1005`) on the caller's stream after the
    /// gate; the playing guard (`:998-1001`) refuses BEFORE the draw; a
    /// muted or out-of-range play draws nothing. Headless (no output
    /// device) the slot never plays, so the guard never trips — the
    /// engine's fresh-instance behaviour.
    #[test]
    fn s1_e_21i_the_switch_click_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let roll = witness.next_range(-10, 11);
        assert_eq!(audio.play_switch_click(0.0, 0.0, &mut rng), Some("Mech_0"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        assert!(roll.abs() <= 10, "the window is -10..=10");
        // A second click still plays headless — the sink is empty (the
        // C#'s guard reads a Playing instance; none exists without a
        // device), so another draw rides the stream. The two-draw result is
        // a HEADLESS-ONLY deviation: with a Playing slot C#
        // (`LegacySoundPlayer.cs:998-1001`) refuses BEFORE the pitch draw.
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(-10, 11);
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(audio.play_switch_click(0.0, 0.0, &mut rng), Some("Mech_0"));
        assert_eq!(audio.play_switch_click(0.0, 0.0, &mut rng), Some("Mech_0"));
        assert_eq!(rng.peek(), witness.peek(), "headless: two clicks, two draws");
        // The live-slot path: a Playing instance refuses draw-free through
        // the shared case-28 guard (`sound::mech_case28(true, ..) == None`).
        let mut probe = UnifiedRandom::new(7);
        let probe_peek = probe.peek();
        let refused = crate::sound::mech_case28(true, &mut |lo, hi| probe.next_range(lo, hi));
        assert_eq!(refused, None, "the Playing guard refuses the click");
        assert_eq!(probe.peek(), probe_peek, "the refused click draws nothing");
        // Muted: draw-free.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_switch_click(0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted click is draw-free");
        // Out of range: draw-free.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_switch_click(5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// The front-end ladder (`Main.cs:12714-12796`'s `if (Main.gameMenu)`
    /// arm): the title tracks are picked without any world state, and the
    /// menu arm returns before every world branch — a boss nearby or a
    /// rain storm cannot bleed into it (BUG-01).
    #[test]
    fn the_menu_ladder_picks_the_title_track() {
        use tr_core::seeds::SeedFlags;
        // No seed flags: the tail's `default:` → the title track 51.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "the plain title track");
        // The vanilla order: the world-dev flags first, then the specials.
        for (bit, want) in [
            (SeedFlags::DRUNK, 60),
            (SeedFlags::REMIX, 8),
            (SeedFlags::TENTH_ANNIVERSARY, 11),
        ] {
            let mut m = system();
            let mut e = env(false);
            e.menu = true;
            e.menu_flags = SeedFlags::from(bit);
            m.decide_new_music(e);
            assert_eq!(m.new_music, want, "flag {bit}");
        }
        // Drunk + remix outranks the drunk default (`Main.cs:12725-12727`), and
        // the not-the-bees 86 is nested *inside* the drunk arm
        // (`Main.cs:12737-12740`) — it never fires on its own.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK) | SeedFlags::from(SeedFlags::REMIX);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 70, "drunk + remix");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK) | SeedFlags::from(SeedFlags::NOT_THE_BEES);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 86, "drunk + not the bees");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::NOT_THE_BEES);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "not the bees alone is not drunk");
        // The menu arm returns: the world state it is fed is irrelevant.
        let mut m = system();
        let mut e = env(true);
        e.menu = true;
        e.boss_music = Some(93);
        e.rain = true;
        e.blood_moon = true;
        e.underground = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "the menu arm is exclusive");
    }

    /// W4-g22 MENU-FINAL witness — the three ported menu-track arms: the
    /// shimmer-ocean drunk title 72 (`Main.cs:12729-12732`, the property
    /// `:2885-2895`), the vampire drunk title 75 (`:12733-12736`,
    /// `WorldGen.cs:537-540`), the credits JourneysEnd 89 (`:12750-12753`)
    /// — plus the ladder order between them and the title track's
    /// no-cross-fade jump (`:12498-12501` + `:12785-12788`).
    #[test]
    fn menu_final_the_missing_title_arms_land() {
        use tr_core::seeds::{MicroSeedFlags, SeedFlags};
        // Drunk + anniversary without remix/everything/bees = the property
        // holds -> 72, ahead of the plain drunk 60.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 72, "the shimmer-ocean title");
        // Every property gate cuts it back: remix wins with 70 first,
        // everything/bees drop to the plain drunk 60, no anniversary too.
        for (extra, want) in [
            (SeedFlags::REMIX, 70),
            (SeedFlags::ZENITH, 60),
            (SeedFlags::NOT_THE_BEES, 86),
        ] {
            let mut m = system();
            let mut e = env(false);
            e.menu = true;
            e.menu_flags =
                SeedFlags::from(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY | extra);
            m.decide_new_music(e);
            assert_eq!(m.new_music, want, "gate {extra}");
        }
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 60, "drunk alone is not shimmer-ocean");
        // The vampirism micro seed plays 75 inside the drunk arm only.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK);
        e.menu_micro_flags = MicroSeedFlags::from(MicroSeedFlags::VAMPIRISM);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 75, "the vampire title");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_micro_flags = MicroSeedFlags::from(MicroSeedFlags::VAMPIRISM);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51, "vampirism alone is not drunk");
        // The shimmer-ocean arm outranks the vampire arm (C# else-if order).
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY);
        e.menu_micro_flags = MicroSeedFlags::from(MicroSeedFlags::VAMPIRISM);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 72, "shimmer-ocean before vampire");
        // Credits: 89 outside the seed arms, AFTER remix's 8, BEFORE the
        // anniversary's 11 (the `:12750` else-if position).
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_credits = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 89, "the credits track");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_credits = true;
        e.menu_flags = SeedFlags::from(SeedFlags::REMIX);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 8, "remix outranks the credits");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_credits = true;
        e.menu_flags = SeedFlags::from(SeedFlags::TENTH_ANNIVERSARY);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 89, "the credits outrank the anniversary");
        // The title's no-cross-fade jump arms ONLY after a real 50→51
        // handoff (`Main.cs:12498-12501` sets `musicNoCrossFade[51]` when
        // `lastMusicPlayed == 50`).
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        assert_eq!(m.music_fade[50], 1.0, "Main.Initialize seeds musicFade[50] = 1");
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51);
        assert_eq!(m.music_fade[51], 1.0, "the 50->51 handoff jumps from the start");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51);
        assert_eq!(m.music_fade[51], 1.0, "the 50→51 handoff jumps");
        // The other picks do NOT jump (only 51 is in the no-fade set).
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = SeedFlags::from(SeedFlags::DRUNK);
        m.decide_new_music(e);
        assert_eq!(m.music_fade[60], 0.0, "the drunk title ramps normally");
    }

    /// AUDIT-4 c3980-c3989 — the `Main.cs:12758-12789` title tail:
    /// playOldTile 6, the async-load intro 50, the TitleMusicStyle switch
    /// (Old 6 / Console 60 / default 51, Random resolved) and the
    /// `musicNoCrossFade` flag that only writes `music_fade[newMusic]` when
    /// that track is selected.
    #[test]
    fn audit4_menu_title_styles_and_no_cross_fade_flag() {
        // The styles with the async load complete.
        for (style, random, want) in [
            (TitleMusicStyle::Current, TitleMusicStyle::Current, 51u32),
            (TitleMusicStyle::Old, TitleMusicStyle::Current, 6),
            (TitleMusicStyle::Console, TitleMusicStyle::Current, 60),
            (TitleMusicStyle::Random, TitleMusicStyle::Current, 51),
            (TitleMusicStyle::Random, TitleMusicStyle::Old, 6),
            (TitleMusicStyle::Random, TitleMusicStyle::Console, 60),
        ] {
            let mut m = system();
            let mut e = env(false);
            e.menu = true;
            e.title_music_style = style;
            e.title_music_style_random = random;
            m.decide_new_music(e);
            assert_eq!(m.new_music, want, "{style:?}/{random:?}");
        }
        // `playOldTile && Current` -> 6 (`:12758-12761`), ahead of the tail.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.play_old_tile = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 6, "the old-tile title");
        // `!_isAsyncLoadComplete && Current` -> intro 50 (`:12762-12765`);
        // Random resolves through titleMusicStyleRandom for the intro gate.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.async_load_complete = false;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 50, "the intro track while loading");
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.async_load_complete = false;
        e.title_music_style = TitleMusicStyle::Random;
        e.title_music_style_random = TitleMusicStyle::Current;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 50, "Random -> Current takes the intro arm");
        // The persistent flag: a muted frame latches it without touching
        // music_fade; a frame that picks another track keeps it for later.
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.music_volume = 0.0;
        m.music_fade[50] = 1.0;
        m.decide_new_music(e);
        assert!(m.music_no_cross_fade[51]);
        assert_eq!(m.music_fade[51], 0.0, "muted frame leaves the fade at 0");
        let mut e = env(false);
        e.menu = true;
        e.menu_flags = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::DRUNK);
        m.decide_new_music(e);
        assert_eq!(m.new_music, 60);
        assert_eq!(m.music_fade[60], 0.0, "the drunk title does not jump");
        assert_eq!(m.music_fade[51], 0.0, "and 51 is not selected");
        assert!(m.music_no_cross_fade[51], "the flag is sticky");
        let mut e = env(false);
        e.menu = true;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 51);
        assert_eq!(m.music_fade[51], 1.0, "the selected 51 jumps once");
    }

    /// The front-end tick keeps the volume gate: `musicVolume == 0` silences
    /// the menu track the same way as the world ones (`Main.cs:12714`).
    #[test]
    fn the_menu_track_honours_the_zero_volume_gate() {
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.music_volume = 0.0;
        m.decide_new_music(e);
        assert_eq!(m.new_music, 0);
    }

    /// S1-E-21f — the player hurt/death/drown plays' RNG contract: case 1
    /// draws exactly ONE `Next(3)` slot pick on the passed stream
    /// (`LegacySoundPlayer.cs:505`), cases 5/23 draw NOTHING; a muted gate
    /// refuses before any draw. The int overload draws no GetRandomPitch.
    #[test]
    fn s1_e_21f_the_hurt_death_drown_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 1: one Next(0, 3) — the Player_Hit_<n> slot pick.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 3);
        let cue = audio.play_hurt_sound(0.0, &mut rng);
        let want = match slot {
            0 => "Player_Hit_0",
            1 => "Player_Hit_1",
            _ => "Player_Hit_2",
        };
        assert_eq!(cue, Some(want), "the slot pick rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Case 5 (death) and case 23 (drown): Volume/Pan only — no draws.
        // Both take no rng, so there is no stream to observe; assert the cues.
        assert_eq!(audio.play_death_sound(0.0, 0.0), Some("Player_Killed"));
        assert_eq!(audio.play_drown_sound(), Some("Drown"));
        // Muted: the gate precedes the switch — every play is draw-free.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_hurt_sound(0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted hurt is draw-free");
        assert_eq!(audio.play_death_sound(0.0, 0.0), None);
        assert_eq!(audio.play_drown_sound(), None);
        // The bank rows resolve (the case-38 coin family included).
        assert_eq!(sound_type("Player_Hit_1"), 1);
        assert_eq!(sound_type("Player_Hit_2"), 1);
        assert_eq!(sound_type("Drown"), 23);
        assert_eq!(sound_type("Coin_0"), 38, "the id-18 alias is retired");
        for n in 0..5 {
            let name = format!("Coin_{n}");
            assert!(SFX_CUES.iter().any(|(c, _)| *c == name), "{name} in the table");
        }
    }

    /// W4-e10 — the player-voice plays' RNG contract: case 20 (female hurt)
    /// draws exactly ONE `Next(3)` slot pick (`LegacySoundPlayer.cs:913`),
    /// the chicken-rare pick draws ONE `Next(5)` (`Player.cs:38979-38987`) then the
    /// style façade draws NO gameplay roll (the trackable case 42), the
    /// mount/armor NPC int arms draw ONE `Next(-10, 11)` pitch (case 3/4);
    /// a muted gate refuses before any draw. The style façade's
    /// `GetRandomPitch` NextFloat rides the audio-only stream, never the
    /// passed gameplay stream.
    #[test]
    fn w4_e10_the_voice_plays_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 20: one Next(0, 3) — the Female_Hit_<n> slot pick.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 3);
        let cue = audio.play_female_hurt_sound(0.0, &mut rng);
        let want = match slot {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        assert_eq!(cue, Some(want), "the slot pick rides the stream");
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // AUDIT-19 `a19-audio-tests-3-12`: the `play_female_hit_sound`
        // wrapper repeated this exact case-20 census in a second test (g22,
        // now folded in here): same one `Next(3)`, no pitch draw.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 3);
        let want = match slot {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        assert_eq!(audio.play_female_hit_sound(&mut rng), Some(want));
        assert_eq!(rng.peek(), witness.peek(), "the hit wrapper: one Next(3)");
        for n in 0..3 {
            let name = format!("Female_Hit_{n}");
            assert_eq!(sound_type(&name), 20);
            assert!(SFX_CUES.iter().any(|(c, _)| *c == name), "{name} in the table");
        }
        // The chicken-rare pick (`Main.rand.Next(5)`, `NPC.cs:82493`, the
        // player peer `Player.cs:38981`) is the
        // CALLER's draw (npc.rs); this seam only resolves the two style rows
        // the pick chooses. AUDIT-19 `a19-audio-tests-3-2`: the old block
        // compared two identically seeded streams (true by construction) and
        // discarded the façade's result — the rows are pinned instead.
        for (name, volume, cue) in [
            ("ChickenHurt", 0.8f32, "player_hit_chicken"),
            ("ChickenHurtRare", 0.5, "player_hit_chicken_rare"),
        ] {
            let row = crate::soundid::SOUND_STYLES
                .iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("{name} row"));
            assert_eq!(row.sound_id, 42, "{name}: the case-42 trackable family");
            assert_eq!(row.trackable, Some(cue), "{name}: the trackable asset");
            assert_eq!(row.volume, volume, "{name}: the row volume");
            assert!(
                PLAYER_VOICE_CUES.contains(&cue) || NPC_CUSTOM_CUES.contains(&cue),
                "{name}: the cue is registered"
            );
        }
        // The mount/armor NPC int arms: one Next(-10, 11) pitch (case 3).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        witness.next_range(-10, 11);
        audio.play_hurt_npc_int(3, 6, -1.0, -1.0, &mut rng);
        assert_eq!(rng.peek(), witness.peek(), "case 3 draws one pitch");
        // Muted: the gate precedes every draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_female_hurt_sound(0.0, &mut rng), None);
        assert_eq!(audio.play_hurt_npc_int(3, 6, -1.0, -1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted voice plays are draw-free");
        // The bank rows resolve.
        assert_eq!(sound_type("Female_Hit_1"), 20);
        assert_eq!(sound_type("NPC_Hit_47"), 3);
        assert_eq!(sound_type("Item_35"), 2);
        assert_eq!(sound_type("player_hit_chicken"), 42);
        assert_eq!(sound_type("dst_male_hit_0"), 42);
    }

    // AUDIT-19 `a19-audio-tests-3-12`: the `g22_the_female_hit_draws_one_next3_and_no_pitch`
    // test was a near-identical copy of the case-20 census now folded into
    // `w4_e10_the_voice_plays_draws_ride_the_passed_stream` (which also
    // covers the Female_Hit_0..2 id-20 bank rows). Removed.

    /// S1-E-21f — the double-jump and splash plays: case 16 draws one
    /// `Next(-10, 11)` pitch after the gate; case 19's playing guard is
    /// modelled by the splash slots (headless: always fresh), one pitch per
    /// play; an out-of-range play draws nothing.
    #[test]
    fn s1_e_21f_the_jump_and_splash_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 16: one Next(-10, 11) (`:851`).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            audio.play_double_jump_sound(0.0, 0.0, &mut rng),
            Some("Double_Jump")
        );
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Case 19: one pitch per style; the shimmer styles play their slot.
        for (style, cue, window) in [
            (0, "Splash_0", (-10, 11)),
            (1, "Splash_1", (-10, 11)),
            (2, "Splash_2", (-10, 11)),
            (3, "Splash_3", (-10, 11)),
            (4, "Splash_4", (-20, 1)),
            (5, "Splash_5", (-20, 1)),
        ] {
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _ = witness.next_range(window.0, window.1);
            assert_eq!(
                audio.play_splash_sound(style, 0.0, 0.0, &mut rng),
                Some(cue),
                "style {style}"
            );
            assert_eq!(rng.peek(), witness.peek(), "style {style}: one draw");
        }
        // An unknown style plays nothing and draws nothing.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_splash_sound(6, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
        // Out of attenuation range: draw-free (`:390-397`).
        let fns: [fn(&mut Audio, &mut UnifiedRandom) -> bool; 2] = [
            |a, r| a.play_double_jump_sound(5000.0, 0.0, r).is_none(),
            |a, r| a.play_splash_sound(0, 5000.0, 0.0, r).is_none(),
        ];
        for f in fns {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert!(f(&mut audio, &mut rng));
            assert_eq!(rng.peek(), peek, "the out-of-range play is draw-free");
        }
        assert!(SFX_CUES.iter().any(|(n, _)| *n == "Splash_5"));
    }

    /// S1-E-21f — the pickup chimes: case 7 draws ONE ±0.10 pitch; case 38
    /// draws TWO — `Next(5)` slot then `Next(-40, 41) * 0.002` pitch. The
    /// unpositioned chime ignores distance; the positioned coin ping does
    /// not. Muted plays draw nothing.
    #[test]
    fn s1_e_21f_the_pickup_chime_draws_ride_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Case 7 (Grab): one Next(-10, 11) (`:725`).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(audio.play_pickup_sound(false, &mut rng), Some("Grab"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Case 38 (coin): Next(5) then Next(-40, 41)
        // (`LegacySoundPlayer.cs:1354`/`:1358`).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        let cue = audio.play_pickup_sound(true, &mut rng);
        assert_eq!(cue, Some(match slot {
            0 => "Coin_0",
            1 => "Coin_1",
            2 => "Coin_2",
            3 => "Coin_3",
            _ => "Coin_4",
        }));
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // The positioned revenge ping: same two draws, distance-gated.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        assert!(audio.play_coin_ping(0.0, 0.0, &mut rng).is_some());
        assert_eq!(rng.peek(), witness.peek());
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_coin_ping(5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the out-of-range ping is draw-free");
        // Muted: both chimes draw-free (the unpositioned flag arm still
        // checks the volume slider, `:369-371`).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        for coin in [false, true] {
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(audio.play_pickup_sound(coin, &mut rng), None);
            assert_eq!(rng.peek(), peek);
        }
    }

    /// AUDIT-4 c3938-c3940 — `Main.starGame` (the Everything seed's
    /// `SeedFlags::ZENITH`, mirrored through [`Audio::set_star_game`]) cuts
    /// the case-38 coin volume ×0.15 (`LegacySoundPlayer.cs:1350-1353`) and
    /// flips the case-37 arm from `Style * 0.05` to ×0.15 (`:1340`).
    #[test]
    fn a4_star_game_cuts_case38_coins_and_case37_meowcart_to_0_15() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        audio.set_star_game(true);
        let mut rng = UnifiedRandom::new(7);
        assert!(audio.play_coin_ping(0.0, 0.0, &mut rng).is_some());
        let (name, volume, _) = last_emit().expect("the coin emits");
        assert!(name.starts_with("Coin_"), "{name}");
        assert!((volume - 0.15).abs() < 1e-6, "starGame coin x0.15");
        let mut rng = UnifiedRandom::new(7);
        assert!(audio.play_pickup_sound(true, &mut rng).is_some());
        let (_, volume, _) = last_emit().expect("the pickup emits");
        assert!((volume - 0.15).abs() < 1e-6, "starGame pickup x0.15");
        // Case 37 style 5: 0.25 normally, 0.15 while starGame.
        let mut rng = UnifiedRandom::new(7);
        assert!(audio.play_meowcart_sound(5, 0.0, 0.0, &mut rng).is_some());
        let (_, volume, _) = last_emit().expect("the cart emits");
        assert!((volume - 0.15).abs() < 1e-6, "starGame case-37 x0.15");
        audio.set_star_game(false);
        let mut rng = UnifiedRandom::new(7);
        assert!(audio.play_meowcart_sound(5, 0.0, 0.0, &mut rng).is_some());
        let (_, volume, _) = last_emit().expect("the cart emits");
        assert!((volume - 0.25).abs() < 1e-6, "non-star case-37 style*0.05");
    }

    /// S1-P-i43 — the chest eat-animation chime (`Chest.cs:3664`,
    /// `PlaySound(7, chest centre)`): POSITIONED case 7 — one
    /// `Next(-10, 11)` pitch draw on the caller's bare stream when the
    /// attenuation passes, none when it refuses (the Lead's faithful-cue
    /// decision applied to the lid animator's dormant chime).
    #[test]
    fn s1_p_i43_the_chest_eat_chime_draws_one_case7_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // In range (the listener sits at the origin): one draw.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(audio.play_chest_eat_sound(16.0, 16.0, &mut rng), Some("Grab"));
        // AUDIT-19 `a19-audio-tests-3-5` pinned the case-7 window itself at
        // `Family::Grab`; AUDIT-19 `a19-audio-tests-3-12`: that pure-helper
        // pin (and its witness) is asserted ONCE, in
        // `w4_d79_the_grab_play_draws_one_pitch_and_gates_first` — this
        // positioned seam keeps only its own draw count and gates.
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // Out of range: the gate refuses, no draw.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_chest_eat_sound(5000.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the out-of-range chime is draw-free");
        // Muted: draw-free too.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_chest_eat_sound(16.0, 16.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// A09-0334 — the cue cache stores one `Arc<[i16]>` per decoded cue
    /// (`play_at` / `prepare_typed` / `emit_custom_volume` / tracked plays
    /// clone the refcount) and `SharedPcm` reproduces rodio's
    /// `SamplesBuffer<i16>.convert_samples::<f32>()` scale; the pitch is the
    /// source-level `speed` factor rather than a resampled buffer copy.
    #[test]
    fn a09_0334_shared_pcm_shares_cue_buffer_and_speed_scales_rate() {
        use std::sync::Arc;
        let data: Arc<[i16]> = vec![0i16, 16384, -32768].into();
        assert_eq!(Arc::strong_count(&data), 1);
        let pcm = SharedPcm::new(1, 44_100, Arc::clone(&data));
        assert_eq!(Arc::strong_count(&data), 2, "the source shares the cue PCM");
        assert_eq!(rodio::Source::channels(&pcm), 1);
        assert_eq!(rodio::Source::sample_rate(&pcm), 44_100);
        assert_eq!(
            rodio::Source::total_duration(&pcm),
            Some(std::time::Duration::from_nanos(68_027))
        );
        assert_eq!(pcm.collect::<Vec<f32>>(), vec![0.0, 0.5, -1.0]);
        assert_eq!(Arc::strong_count(&data), 1, "dropping the source leaves the cue");
        // `2^pitch` rides the source-level speed factor (rodio reports the
        // scaled sample rate); the buffer itself is not copied or re-stepped.
        let fast = rodio::Source::speed(SharedPcm::new(1, 44_100, Arc::clone(&data)), 2.0);
        assert_eq!(Arc::strong_count(&data), 2);
        assert_eq!(rodio::Source::sample_rate(&fast), 88_200);
        let fast_samples: Vec<f32> = fast.take(3).collect();
        assert_eq!(fast_samples, vec![0.0, 0.5, -1.0]);
        assert_eq!(Arc::strong_count(&data), 1);
        let mut audio = Audio::new(None);
        audio
            .cues
            .insert("a09_shared", (1, 44_100, Arc::clone(&data)));
        let (_, _, stored) = audio.cues.get("a09_shared").unwrap();
        assert!(Arc::ptr_eq(stored, &data), "cue table holds the shared Arc");
    }

    /// A09-0335 — `Enum.TryParse<TitleMusicStyle>` (`Main.cs:4767`) accepts
    /// trimmed exact names and numeric values `"0".."3"`; unknown strings and
    /// out-of-range numerics leave the previous style (`Current`).
    #[test]
    fn a09_0335_title_music_style_parse_accepts_numeric_and_trimmed() {
        assert_eq!(TitleMusicStyle::parse("Current"), Some(TitleMusicStyle::Current));
        assert_eq!(TitleMusicStyle::parse("Old"), Some(TitleMusicStyle::Old));
        assert_eq!(TitleMusicStyle::parse("Console"), Some(TitleMusicStyle::Console));
        assert_eq!(TitleMusicStyle::parse("Random"), Some(TitleMusicStyle::Random));
        assert_eq!(TitleMusicStyle::parse("0"), Some(TitleMusicStyle::Current));
        assert_eq!(TitleMusicStyle::parse(" 1 "), Some(TitleMusicStyle::Old));
        assert_eq!(TitleMusicStyle::parse("2"), Some(TitleMusicStyle::Console));
        assert_eq!(TitleMusicStyle::parse(" 3"), Some(TitleMusicStyle::Random));
        assert_eq!(TitleMusicStyle::parse("Old "), Some(TitleMusicStyle::Old));
        assert_eq!(TitleMusicStyle::parse("4"), None);
        assert_eq!(TitleMusicStyle::parse("-1"), None);
        assert_eq!(
            TitleMusicStyle::parse("old"),
            None,
            "Enum.TryParse is case-sensitive without ignoreCase"
        );
        assert_eq!(TitleMusicStyle::parse("Bogus"), None);
        assert_eq!(TitleMusicStyle::parse(""), None);
    }

    /// A09-0336 — a `boss_music` without a TOW slot (Skeletron Prime arms
    /// 128-131 / Destroyer segments 135-136 report the normal head track
    /// 98/92) does NOT force Otherworld Boss 81; with `tow_boss_music` None
    /// the TOW ladder continues into the zone arms (`Main.cs:12061-12068`,
    /// `:12242-12249`). The real TOW scan feeds `tow_boss_music` (81 for the
    /// generic-boss slot-1 arm, 80 for the Twins/Destroyer head).
    #[test]
    fn a09_0336_tow_ladder_does_not_fallback_on_normal_boss_track() {
        let mut m = system();
        let mut e = env(true);
        e.boss_music = Some(98); // Skeletron Prime limbs, no TOW slot
        m.decide_tow_music(e);
        assert_eq!(m.new_music, 63, "surface day: the TOW zone arm, not 81");
        let mut m = system();
        let mut e = env(true);
        e.boss_music = Some(92); // Destroyer segments, no TOW slot
        e.underworld = true;
        m.decide_tow_music(e);
        assert_eq!(m.new_music, 71, "underworld: the TOW zone arm, not 81");
        // The actual TOW scan result still wins (slot 1 -> 81, slot 2 -> 80).
        for (tow, want) in [(81u32, 81u32), (80, 80)] {
            let mut m = system();
            let mut e = env(true);
            e.boss_music = Some(98);
            e.tow_boss_music = Some(tow);
            m.decide_tow_music(e);
            assert_eq!(m.new_music, want);
        }
    }

    /// A09-0337 — the title intro `Music_50` and Rainbow Boulder `Music_102`
    /// are one-shot cues: their sink drains so `IsTrackPlaying` turns false
    /// and the title tail hands over to 51/6/60 (`Main.cs:12762-12788`).
    #[test]
    fn a09_0337_music_50_and_102_are_one_shot_loops_rest_loop() {
        assert!(MusicSystem::track_is_one_shot(50));
        assert!(MusicSystem::track_is_one_shot(102));
        for i in [0usize, 1, 6, 51, 60, 103, 104] {
            assert!(!MusicSystem::track_is_one_shot(i), "track {i} loops");
        }
    }
}

/// AUDIT-19 `a19-audio-tests-3-11`: these 12 tests used to sit at module scope
/// (a second parallel test set fed by the module-level `system()`/`env()`
/// helpers above). Wrapped so they are `#[cfg(test)]`-only like
/// `mod tests`; `use super::*` keeps the helper pair and every crate-root item
/// reachable. The 28 byte-identical twins (`a19-audio-tests-1-4`/`-4-1`) were
/// deleted — their originals all live inside `mod tests`; only the tests that
/// exist in this module alone stay here.
#[cfg(test)]
mod tests_module_scope {
    use super::*;


    /// W4-d79 — the minecart cues' case-2 contract: the landing/bumper/rolling
    /// plays (`DelegateMethods.cs:248-256`, `Player.cs:19983`) are
    /// `SoundID.Item53/55/56` STYLE façades — the GetRandomPitch NextFloat on
    /// the audio-only stream, then ONE gameplay pitch draw per play in the
    /// per-cue window (`LegacySoundPlayer.cs:612-616`: 53 `Next(-20,-11)*0.02`,
    /// 55 the mirrored negation; 56 falls to the default `:631-633`
    /// `Next(-6,7)*0.01`), only after
    /// the attenuation gate passed. The drain passes the `UpdatePlayers`
    /// stream (`Player.HorizontalMovement` under the `Main.cs:18034` swap).
    #[test]
    fn w4_d79_the_minecart_cues_draw_the_case2_windows_on_the_passed_stream() {
        use tr_core::unified_random::UnifiedRandom;
        for (style, window) in [(53, (-20, -11)), (55, (-20, -11)), (56, (-6, 7))] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _ = witness.next_range(window.0, window.1);
            let style_before = audio.sound_style_random.clone();
            let cue = audio
                .play_npc_item_cue(style, 100.0, 200.0, &mut rng)
                .unwrap_or_else(|| panic!("Item{style} resolves"));
            assert_eq!(cue, format!("Item_{style}"));
            assert_eq!(rng.peek(), witness.peek(), "style {style}: one gameplay draw");
            // AUDIT-19 `a19-audio-tests-3-5`: pin the per-style WINDOW through
            // the pure case-2 helper (the peek witness pins the draw count
            // only — any window consumes one sample).
            let mut probe = UnifiedRandom::new(7);
            let mut w = UnifiedRandom::new(7);
            let (_, _, pitch) =
                sound::item_use_case2(style, 0.0, &mut |lo, hi| probe.next_range(lo, hi));
            let expected = match style {
                53 => w.next_range(-20, -11) as f32 * 0.02,
                55 => -(w.next_range(-20, -11) as f32) * 0.02,
                _ => w.next_range(-6, 7) as f32 * 0.01,
            };
            assert_eq!(pitch, expected, "style {style}: the case-2 window");
            assert_ne!(
                audio.sound_style_random, style_before,
                "style {style}: the façade's NextFloat rides the audio stream"
            );
        }
        // The 53/55 playing guards (`:559-562`) refuse a LIVE slot before the
        // pitch draw; headless the slots never play, so the guard passes (the
        // fresh-instance table convention — the refusal itself is pinned in
        // sound.rs::w4_d79_item_case2_guards_the_live_slots_and_picks_the_pool_arm).
        // Muted: the gate refuses before any draw (`:369-372`).
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let style_before = audio.sound_style_random.clone();
        assert_eq!(audio.play_npc_item_cue(53, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted cart play is draw-free");
        assert_ne!(
            audio.sound_style_random, style_before,
            "the façade's NextFloat is consumed before the gate (SoundEngine.cs:99)"
        );
    }


    /// W4-d79 — the case-7 Grab play (`LegacySoundPlayer.cs:717-727`): ONE
    /// `Next(-10, 11) * 0.01` pitch draw (`:725`) on the caller's stream after
    /// the gate, the Grab single-voice Stop/re-create (`:718-722`). The
    /// unpositioned flag arm (`x == -1`) still checks the volume slider.
    #[test]
    fn w4_d79_the_grab_play_draws_one_pitch_and_gates_first() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        assert_eq!(audio.play_grab_sound(-1.0, -1.0, &mut rng), Some("Grab"));
        assert_eq!(rng.peek(), witness.peek(), "exactly one gameplay draw");
        // AUDIT-19 `a19-audio-tests-3-8`: the old `(-0.1..=0.1)` assert only
        // re-checked the witness's own draw; the pure helper pins the window.
        // `Family::Grab` must ask for exactly `Next(-10, 11)`.
        let mut probe = UnifiedRandom::new(7);
        let mut w = UnifiedRandom::new(7);
        let pitch =
            sound::legacy_family_pitch(sound::Family::Grab, &mut |lo, hi| probe.next_range(lo, hi));
        assert_eq!(pitch, w.next_range(-10, 11) as f32 * 0.01, "the grab window");
        // Muted: draw-free (`:369-372` precedes the switch).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_grab_sound(-1.0, -1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted Grab is draw-free");
    }


    /// S1-E-21h d76 DOC-SWEEP — the volumeScale term rides the queue→drain
    /// path without touching the RNG contract: the Corrupt Whip's ×0.6 tip
    /// cue (`Projectile.cs:48572`, the case-4 post-tweak multiply
    /// `LegacySoundPlayer.cs:1422`) and the Lights Bane slash's `0.15*ai[0]`
    /// (`Projectile.cs:42953-42956`, the case-2 peer) draw EXACTLY the same gameplay draws as
    /// their volume-1 twins — the scale is a volume-only term. WRITTEN NOT
    /// RUN (code-only mode).
    #[test]
    fn s1_e_21h_d76_sweep_the_volume_scale_is_draw_free() {
        use tr_core::unified_random::UnifiedRandom;
        // The case-4 pair: ×0.6 vs 1.0 — one Next(-10, 11) pitch draw each.
        for vol in [0.6f32, 1.0] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let _ = witness.next_range(-10, 11);
            assert_eq!(
                audio.play_proj_sound((4, 1), 0.0, 0.0, 0.0, vol, &mut rng),
                Some("NPC_Killed_1"),
                "vol {vol}: the cue still plays"
            );
            assert_eq!(rng.peek(), witness.peek(), "vol {vol}: the same one pitch draw");
        }
        // The case-2 pair (the Lights Bane Item60): ×0.15 vs 1.0 — the same
        // case-2 draw count either way.
        for vol in [0.15f32, 1.0] {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let cue1 = audio.play_proj_sound((2, 60), 0.0, 0.0, 0.0, vol, &mut rng);
            let mut audio2 = Audio::new(None);
            let cue2 = audio2.play_proj_sound((2, 60), 0.0, 0.0, 0.0, 1.0, &mut witness);
            assert_eq!(cue1, cue2, "vol {vol}: the same cue as the volume-1 twin");
            assert_eq!(rng.peek(), witness.peek(), "vol {vol}: the same case-2 draws");
        }
        // The scaled play still gates on attenuation BEFORE any draw: an
        // out-of-range ×0.6 play is draw-free.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_proj_sound((4, 1), 5000.0, 0.0, 0.0, 0.6, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the scaled inaudible play is draw-free");
    }









    /// W4-d79 — the draw-free single-voice cues (cases 10/11/12/18/22,
    /// `LegacySoundPlayer.cs:750-782`/:865-870/:937-946): the attenuation gate
    /// is the only refusal; no `Main.rand` draw and no NextFloat (the int
    /// overload). The pool Stop/detach flags ride [`SINGLE_SLOT_CUES`].
    #[test]
    fn w4_d79_the_single_voice_cues_are_stream_neutral() {
        let mut audio = Audio::new(None);
        let style_before = audio.sound_style_random.clone();
        for cue in ["Menu_Open", "Menu_Close", "Menu_Tick", "Coins", "Unlock", "Chat", "MaxMana"] {
            assert_eq!(audio.play_single_voice(cue, -1.0, -1.0), Some(cue));
        }
        assert_eq!(audio.sound_style_random, style_before, "no NextFloat either");
        // An unlisted name refuses draw-free (the bank-gap guard).
        assert_eq!(audio.play_single_voice("Dig_0", -1.0, -1.0), None);
        // AUDIT-19 `a19-audio-tests-3-10`: the six drawing cases are refused
        // by the draw-guard (they would roll `Main.rand` downstream).
        for cue in ["Grass", "Grab", "Door_Opened", "Door_Closed", "Double_Jump", "Run"] {
            assert_eq!(
                audio.play_single_voice(cue, -1.0, -1.0),
                None,
                "{cue} is draw-guarded"
            );
        }
        // The play_menu façade routes the three menu cues to the same pool
        // and refuses a non-menu name (the Camera shutter rides
        // play_single_voice directly).
        for cue in ["Menu_Open", "Menu_Close", "Menu_Tick"] {
            assert_eq!(audio.play_menu(cue), Some(cue));
        }
        assert_eq!(audio.play_menu("Camera"), None, "play_menu is menu-only");
        assert_eq!(audio.play_menu("Grab"), None);
    }

    /// W4-d79 PITCH FINAL — the ALL-CASE bank-pin census
    /// (`docs/research/W4-d79-pitch-final.md` §F2): every SFX_CUES-pinned
    /// case resolves a bank row under its legacy id (the script-diff
    /// of `LegacySoundPlayer.cs`'s switch surface vs the port façades).
    /// Cases 20/37 are the e10/g23 sibling lanes' (NOT on this tree);
    /// case 39 landed at the PITCH SEAL (the GoreSound seam). The 17-row
    /// SINGLE_SLOT_CUES table keeps its Stop flags (18/24/25 no-Stop) and
    /// the two drawing cases (27/41) stay OUT of the draw-free pool.
    #[test]
    fn w4_d79_final_the_case_bank_pins_cover_the_in_band_surface() {
        // (representative cue, legacy case) — one pin per ported case.
        let pins: &[(&str, u32)] = &[
            ("Dig_0", 0),
            ("Player_Hit_0", 1),
            ("Item_1", 2),
            ("NPC_Hit_1", 3),
            ("NPC_Killed_1", 4),
            ("Player_Killed", 5),
            ("Grass", 6),
            ("Grab", 7),
            ("Door_Opened", 8),
            ("Door_Closed", 9),
            ("Menu_Open", 10),
            ("Menu_Close", 11),
            ("Menu_Tick", 12),
            ("Shatter", 13),
            ("Zombie_0", 14), // the moan/critter family: one row per case
            ("Roar_0", 15),
            ("Double_Jump", 16),
            ("Run", 17),
            ("Coins", 18),
            ("Splash_0", 19),
            ("Tink_0", 21),
            ("Unlock", 22),
            ("Drown", 23),
            ("Chat", 24),
            ("MaxMana", 25),
            ("Pixie", 27),
            ("Mech_0", 28),
            ("Zombie_5", 29),
            ("Zombie_10", 30),
            ("Zombie_13", 31),
            ("Zombie_14", 32),
            ("Zombie_15", 33),
            ("Zombie_106", 44),
            ("Zombie_109", 45),
            ("Zombie_110", 46),
            ("Zombie_118", 67),
            ("Zombie_126", 68),
            ("Zombie_129", 69),
            ("Coin_0", 38),
            ("Drip_0", 39), // W4-d79 PITCH SEAL — the gore-pool drip ported
            ("Camera", 40),
            ("Moonlord_Cry", 41),
            ("trash_item_0", 42), // the trackable family resolves via the
            // custom-cue lists (`sound_type`'s or_else arm)
        ];
        for (cue, id) in pins {
            assert_eq!(sound_type(cue), *id, "the {cue} bank row pins case {id}");
        }
        // Cases 34/35 are the persistent liquid-loop channels (no SFX
        // row — `set_liquid_loop`'s `liquid_cues` table, the
        // `Sounds/Custom/Liquids*` assets); case 26's `Zombie_3/4` rows
        // pin it alongside the moan family. Case 36 (the dash roar) has no
        // SFX row either: `Roar_2` maps to legacy id 15, and the roar family
        // rides [`Audio::play_dash_roar`]'s slots (witnessed separately),
        // not this bank census. The moan façade's id gate
        // refuses a non-moan id draw-free.
        assert_eq!(sound_type("Zombie_3"), 26);
        let mut audio = Audio::new(None);
        let mut rng = tr_core::unified_random::UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_fighter_moan(25, 0, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "a non-moan id refuses draw-free");
        // The 17-row single-slot table: the exact cue order + Stop flags.
        assert_eq!(SINGLE_SLOT_CUES.len(), 17);
        let no_stop: Vec<&str> = SINGLE_SLOT_CUES
            .iter()
            .filter(|(_, stop)| !stop)
            .map(|(n, _)| *n)
            .collect();
        assert_eq!(no_stop, ["Coins", "Chat", "MaxMana"], "the :866/:958/:964 trio");
        // The two drawing cases stay OUT of the draw-free pool (their
        // dedicated slots carry the pitch re-draw / distance volume).
        assert!(SINGLE_SLOT_CUES.iter().all(|(n, _)| *n != "Pixie"));
        assert!(SINGLE_SLOT_CUES.iter().all(|(n, _)| *n != "Moonlord_Cry"));
        assert_eq!(audio.play_single_voice("Pixie", -1.0, -1.0), None);
        assert_eq!(audio.play_single_voice("Moonlord_Cry", -1.0, -1.0), None);
        // The sibling-lane cases now ride the merged bank: e10's
        // Female_Hit_0 (20) and g23's Item_57 (37); the gore drip (39) is
        // PORTED at the PITCH SEAL (the GoreSound seam).
        assert_eq!(sound_type("Female_Hit_0"), 20, "case 20 is e10's lane");
        assert_eq!(sound_type("Item_57"), 37, "case 37 is g23's lane");
        assert_eq!(sound_type("Drip_0"), 39, "case 39 landed at the seal");
        assert_eq!(sound_type("Drip_1"), 39);
        assert_eq!(sound_type("Drip_2"), 39);
    }

    /// W4-d79 + AUDIT-3 c0441 — the TrashItem trackable (`SoundID.cs:1124`,
    /// `CreateTrackable("trash_item", 2).WithVolume(0.55).WithPitchVariance(0.25)`):
    /// case 42 (`LegacySoundPlayer.cs:1387-1392`) — the façade's NextFloat on
    /// the audio-only stream (variance 0.25), NO gameplay draw, the variation
    /// drawn by `LegacySoundStyle.Style` (`LegacySoundStyle.cs:20-30`,
    /// `Random.Next(306, 308)`), the style's own 0.55 volume. Closes research/32 D7.
    #[test]
    fn w4_d79_the_trash_item_trackable_resolves_and_draws_no_gameplay_rng() {
        use tr_core::unified_random::UnifiedRandom;
        let idx = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "TrashItem")
            .expect("the TrashItem row") as u16;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let style_before = audio.sound_style_random.clone();
        let style_random_before = audio.style_random.clone();
        let mut style_witness = UnifiedRandom::new(1);
        let want = format!("trash_item_{}", style_witness.next_range(306, 308) - 306);
        assert_eq!(
            audio.play_use_sound(idx, -1.0, -1.0, 0.0, &mut rng),
            Some(want.as_str()),
            "the Style variation of the two-variation family"
        );
        assert_eq!(rng.peek(), peek, "case 42 consumes no gameplay draw");
        assert_ne!(audio.sound_style_random, style_before, "the NextFloat is consumed");
        assert_ne!(audio.style_random, style_random_before, "the Style draw is consumed");
        assert_eq!(audio.style_random, style_witness, "one Random.Next(306, 308)");
        // The bank carries the asset name (the load loop reads ITEM_CUSTOM_CUES).
        assert!(ITEM_CUSTOM_CUES.contains(&"trash_item_0"));
    }

    /// W4-c14 - the Meowcart case-37 contract (`Mount.cs:664-672`,
    /// `LegacySoundPlayer.cs:1337-1347`): TWO draws per play - the
    /// `Next(57, 59)` slot pick then the `Next(-40, 41)` pitch - on the
    /// caller's stream after the gate; the style scales the volume
    /// (5 × 0.05 landing / 3 × 0.05 bumper); a muted play draws nothing.
    #[test]
    fn w4_c14_the_meowcart_case37_draws_the_slot_then_the_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(57, 59);
        let pitch_roll = witness.next_range(-40, 41);
        let cue = audio
            .play_meowcart_sound(5, 0.0, 0.0, &mut rng)
            .expect("audible");
        assert_eq!(cue, if slot == 57 { "Item_57" } else { "Item_58" });
        assert_eq!(rng.peek(), witness.peek(), "exactly two gameplay draws");
        // AUDIT-19 `a19-audio-tests-4-7`: the volume is asserted on the
        // PRODUCTION play's emit (the test-only `record_emit` seam), not on
        // `meowcart_case37`'s own `style * 0.05` expression. The expected
        // literals are the C# case-37 formula's values
        // (`LegacySoundPlayer.cs:1337-1347`; `:1340`: `num2 = ((!Main.starGame)
        // ? (num2 * ((float)Style * 0.05f)) : (num2 * 0.15f))`,
        // `Pitch = (float)Main.rand.Next(-40, 41) * 0.01f` at `:1344`).
        let (_, volume, pitch) = last_emit().expect("the landing play emitted");
        assert!((volume - 0.25).abs() < 1e-6, "style 5 → 0.25");
        assert_eq!(pitch, pitch_roll as f32 * 0.01, "the Next(-40, 41) window");
        // The bumper style's scale, on the same production seam.
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            audio.play_meowcart_sound(3, 0.0, 0.0, &mut rng),
            Some(if slot == 57 { "Item_57" } else { "Item_58" })
        );
        let (_, volume, _) = last_emit().expect("the bumper play emitted");
        assert!((volume - 0.15).abs() < 1e-6, "style 3 → 0.15");
        // Muted: draw-free.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_meowcart_sound(5, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
        // Both slot assets resolve to the legacy id 37.
        for name in ["Item_57", "Item_58"] {
            assert_eq!(sound_type(name), 37, "{name}");
        }
    }

    /// W4-c14 doc-sweep — the 53/55/159 playing guards
    /// (`LegacySoundPlayer.cs:559-562`/`:583-586`) refuse a fresh play while
    /// the slot's instance is live, BEFORE the case-2 pitch draw. Headless
    /// (no output device) no slot ever plays, so a second cart-rattle play
    /// still draws — the engine's fresh-instance behaviour (the case-28
    /// witness precedent). The guard's refusal path is pinned by feeding a
    /// live slot directly.
    #[test]
    fn w4_c14_the_cart_rattle_guard_refuses_while_the_slot_is_live() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Headless: the 55 rattle plays twice, one case-2 draw each (the
        // slot never fills without a device, so the guard never trips).
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-20, -11);
        let _ = witness.next_range(-20, -11);
        assert_eq!(audio.play_npc_item_cue(55, 0.0, 0.0, &mut rng), Some("Item_55"));
        assert_eq!(audio.play_npc_item_cue(55, 0.0, 0.0, &mut rng), Some("Item_55"));
        assert_eq!(rng.peek(), witness.peek(), "two rattles, two pitch draws");
        // The refusal path, pinned through the pure guard decision (the
        // `mech_case28`/`npc_hit_case3` precedent): a LIVE 53/55/159 slot
        // refuses; every other style plays regardless of its slot.
        for style in [53, 55, 159] {
            assert!(sound::item_case2_playing_guard(style, true), "{style} refuses live");
            assert!(!sound::item_case2_playing_guard(style, false), "{style} plays idle");
        }
        for style in [1, 24, 37, 56, 168] {
            assert!(!sound::item_case2_playing_guard(style, true), "{style} never guards");
        }
        // A live slot's read is the `!sink.empty()` predicate the facade uses.
        assert!(
            !audio.item_slots.get(&55).is_some_and(|s| !s.empty()),
            "headless the slot stays empty/absent, the guard reads not-playing"
        );
        // A muted rattle is draw-free (the gate precedes the guard + draw).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_npc_item_cue(55, 0.0, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek);
    }

    /// W4-g23 — the star-game hit pair's Audio seam
    /// (`Main.cs:64884-64885`): case 38 THEN case 37, four draws on the
    /// passed (bare-`Main.rand`) stream in `[Next(5), Next(-40,41),
    /// Next(57,59), Next(-40,41)]` order, and NOTHING while silent
    /// (`LegacySoundPlayer.cs:369`). The cue slots resolve through the
    /// registered bank (`Coin_N` → 38, `Item_57/58` → 37).
    #[test]
    fn w4_g23_the_star_pair_draws_38_then_37_and_is_draw_free_when_silent() {
        use tr_core::unified_random::UnifiedRandom;
        // The bank rows the pair resolves through.
        assert_eq!(sound_type("Item_57"), 37);
        assert_eq!(sound_type("Item_58"), 37);
        for n in ["Item_57", "Item_58"] {
            assert!(SFX_CUES.iter().any(|(name, _)| *name == n), "{n} registered");
        }
        // Audible: exactly four draws, in the C# statement order — the
        // witness stream reproduces them independently. AUDIT-19
        // `a19-audio-tests-4-8`: the case-38 coin id is pinned ONCE, in
        // `s1_e_21f_the_pickup_chime_draws_ride_the_passed_stream`; this
        // pair test keeps the ORDER/COUNT (two coin draws consumed first)
        // and the case-37 half instead of re-deriving the coin slot.
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        let slot37 = witness.next_range(57, 59);
        let _ = witness.next_range(-40, 41);
        let pair = audio.play_star_hit_pair(&mut rng);
        assert!(pair.is_some());
        let (coin, item) = pair.unwrap();
        assert!(coin.starts_with("Coin_"), "the case-38 coin cue plays first");
        assert_eq!(item, format!("Item_{slot37}").as_str());
        assert_eq!(rng.peek(), witness.peek(), "exactly four gameplay draws");
        // Silent: the :369 gate refuses BEFORE any draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_star_hit_pair(&mut rng), None);
        assert_eq!(rng.peek(), peek, "the silent pair is draw-free");
    }

    /// AUDIT-3 c0440 — the Target Dummy's aiStyle-92 hit-sound shuffle emits
    /// `NPC_Hit_16`/`NPC_Hit_17` (`NPC.cs:39237-39248`; `SoundID.NPCHit16/17`,
    /// `SoundID.cs:192-194`), and `LoadAll` loads every `NPC_Hit_<n>` /
    /// `NPC_Killed_<n>` asset (`LegacySoundPlayer.cs:245-252`). The four
    /// omitted rows (`NPC_Hit_10` `SoundID.cs:180`, `NPC_Killed_68`
    /// `SoundID.cs:412`) now resolve through the bank.
    #[test]
    fn c0440_sfx_bank_loads_dummy_hit_and_missing_npc_rows() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        for cue in ["NPC_Hit_10", "NPC_Hit_16", "NPC_Hit_17"] {
            assert_eq!(sound_type(cue), 3, "{cue} bank row");
            assert!(sfx_cue_registered(cue), "{cue} registered");
            assert_eq!(
                audio.play_npc_hit_sound(cue, 0.0, 0.0, &mut rng),
                Some(cue),
                "{cue} plays (was a silent bank gap)"
            );
        }
        assert_eq!(sound_type("NPC_Killed_68"), 4);
        assert!(sfx_cue_registered("NPC_Killed_68"));
        assert_eq!(
            audio.play_npc_death_sound("NPC_Killed_68", 0.0, 0.0, &mut rng),
            Some("NPC_Killed_68")
        );
    }

    /// AUDIT-3 c0442 — `net_sound_cue` resolves EVERY `CreateTrackable`
    /// variant (`SoundID.cs:1218-1228`, `LegacySoundPlayer.cs:253-258`,
    /// `:1387-1392`) and the SoundId 1/20 net plays draw the `Main.rand.Next(3)`
    /// hurt slot (`:505`, `:913`) after the gate.
    #[test]
    fn c0442_net_sound_cue_variants_and_hurt_slots() {
        use tr_core::unified_random::UnifiedRandom;
        // Multi-variation trackables resolve every `base_<i>` asset, not
        // only the pinned `_0`.
        let bets = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "DD2_BetsyDeath")
            .expect("DD2_BetsyDeath row");
        assert_eq!(bets.variations, 3);
        assert_eq!(net_sound_cue(bets, bets.style), Some("dd2_betsy_death_0"));
        assert_eq!(net_sound_cue(bets, bets.style + 1), Some("dd2_betsy_death_1"));
        assert_eq!(net_sound_cue(bets, bets.style + 2), Some("dd2_betsy_death_2"));
        // Whole bases that were absent from every custom list.
        for (name, base) in [
            ("DD2_BetsySummon", "dd2_betsy_summon"),
            ("DeerclopsScream", "deerclops_scream"),
            ("DD2_EtherianPortalSpawnEnemy", "dd2_etherian_portal_spawn_enemy"),
        ] {
            let def = crate::soundid::SOUND_STYLES
                .iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("{name} row"));
            for i in 0..def.variations as i32 {
                let want = format!("{base}_{i}");
                assert_eq!(
                    net_sound_cue(def, def.style + i),
                    Some(want.as_str()),
                    "{name} variation {i}"
                );
            }
        }
        // Single-variation rows keep the bare asset.
        let eow = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "EOWDiggin")
            .expect("EOWDiggin row");
        assert_eq!(net_sound_cue(eow, eow.style), Some("eow_dig"));

        // SoundId 1 (`:503-515`): `Next(3)` picks Player_Hit_0..2.
        let mut audio = Audio::new(None);
        let def1 = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.sound_id == 1)
            .expect("PlayerHurt1 row");
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let expected = match witness.next_range(0, 3) {
            0 => "Player_Hit_0",
            1 => "Player_Hit_1",
            _ => "Player_Hit_2",
        };
        assert_eq!(
            audio.play_net_legacy_sound_with_rng(def1, -1.0, -1.0, None, None, Some(0.0), &mut rng),
            Some(expected)
        );
        assert_eq!(rng.peek(), witness.peek(), "one Next(3) draw");
        // SoundId 20 (`:911-923`): `Next(3)` picks Female_Hit_0..2.
        let def20 = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.sound_id == 20)
            .expect("PlayerHurt2 row");
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let expected = match witness.next_range(0, 3) {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        assert_eq!(
            audio.play_net_legacy_sound_with_rng(def20, -1.0, -1.0, None, None, Some(0.0), &mut rng),
            Some(expected)
        );
        assert_eq!(rng.peek(), witness.peek(), "one Next(3) draw");
        // Muted: the gate refuses before the case draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_net_legacy_sound_with_rng(def1, -1.0, -1.0, None, None, Some(0.0), &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek);
    }

    /// AUDIT-4 c3881/c3885/c3888 — `net_sound_cue` resolves the absolute
    /// `TrackableSounds[Style]` slot and the style-indexed banks, and
    /// `npc_death_int_cue` resolves every banked `NPC_Killed_<n>` row.
    #[test]
    fn audit4_net_sound_cue_wire_style_and_banks() {
        use crate::soundid::SoundStyleDef;
        let def = |sound_id: u8, style: i32| SoundStyleDef {
            name: "test",
            sound_id,
            style,
            variations: 1,
            volume: 1.0,
            pitch_variance: 0.0,
            sound_type: 0,
            trackable: None,
            max_instances: 0,
        };
        // c3881 — a wire override is the ABSOLUTE `TrackableSounds` index:
        // MenuAccept (style 275, one variation) with wire style 0 ->
        // TrackableSounds[0] = achievement_complete; DD2_BetsyDeath (26..28)
        // with 29 -> dd2_betsy_fireball_shot_0.
        let accept = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "MenuAccept")
            .expect("MenuAccept row");
        assert_eq!(net_sound_cue(accept, 0), Some("achievement_complete"));
        let bets = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == "DD2_BetsyDeath")
            .expect("DD2_BetsyDeath row");
        assert_eq!(net_sound_cue(bets, 29), Some("dd2_betsy_fireball_shot_0"));
        // c3885 — the style-indexed banks (15/19/29/39) resolve the style's
        // own slot; case 15 remaps 4 -> 1.
        assert_eq!(net_sound_cue(&def(15, 1), 0), Some("Roar_0"));
        assert_eq!(net_sound_cue(&def(15, 1), 2), Some("Roar_2"));
        assert_eq!(net_sound_cue(&def(15, 1), 4), Some("Roar_1"));
        assert_eq!(net_sound_cue(&def(15, 1), 7), None);
        assert_eq!(net_sound_cue(&def(19, 1), 4), Some("Splash_4"));
        assert_eq!(net_sound_cue(&def(39, 0), 2), Some("Drip_2"));
        assert_eq!(net_sound_cue(&def(29, 0), 124), Some("Zombie_124"));
        // c3888 — any banked `NPC_Killed_<n>` style resolves, not a whitelist.
        assert_eq!(npc_death_int_cue(2), Some("NPC_Killed_2"));
        assert_eq!(npc_death_int_cue(34), Some("NPC_Killed_34"));
        assert_eq!(npc_death_int_cue(0), None);
        assert_eq!(npc_death_int_cue(99), None);
    }

    /// AUDIT-3 c0450 — `play_roar_scaled` / `play_dash_roar_scaled` apply the
    /// call's `volumeScale` and `pitchOffset` at the C# shared tail
    /// (`LegacySoundPlayer.cs:1421-1422: Pitch = MathHelper.Clamp(Pitch +
    /// pitchOffset, -1f, 1f); Volume *= volumeScale`), with case 15's ×0.25
    /// style-4 tweak (`:837`) and case 36's `-1` `Pitch += 0.6` (`:1332`).
    /// The yoyo shot passes `0.3f` and `0.1f - rand.NextFloat() * 0.2f`
    /// (`Projectile.cs:37429-37438`).
    #[test]
    fn c0450_roar_scaled_applies_volume_scale_and_pitch_offset() {
        let mut audio = Audio::new(None);
        assert_eq!(
            audio.play_roar_scaled(4, 0.0, 0.0, 0.3, -0.05),
            Some("Roar_1")
        );
        let (cue, volume, pitch) = last_emit().expect("the scaled roar emits");
        assert_eq!(cue, "Roar_1");
        assert!((volume - 0.25 * 0.3).abs() < 1e-6, "style-4 tweak × volumeScale");
        assert!((pitch - (-0.05)).abs() < 1e-6, "pitchOffset");
        assert_eq!(
            audio.play_roar_scaled(0, 0.0, 0.0, 0.3, 0.1),
            Some("Roar_0")
        );
        let (_, volume, pitch) = last_emit().unwrap();
        assert!((volume - 0.3).abs() < 1e-6);
        assert!((pitch - 0.1).abs() < 1e-6);
        assert_eq!(
            audio.play_dash_roar_scaled(-1, 0.0, 0.0, 0.3, -0.05),
            Some("Roar_0")
        );
        let (cue, volume, pitch) = last_emit().unwrap();
        assert_eq!(cue, "Roar_0");
        assert!((volume - 0.3).abs() < 1e-6);
        assert!((pitch - 0.55).abs() < 1e-6, "Pitch += 0.6 then + offset");
        // The 1.0 / 0.0 wrappers keep the pre-fix result.
        assert_eq!(audio.play_roar(0, 0.0, 0.0), Some("Roar_0"));
        let (_, volume, pitch) = last_emit().unwrap();
        assert!((volume - 1.0).abs() < 1e-6 && pitch == 0.0);
    }

    /// AUDIT-3 c0452 + c0441 — `play_npc_trackable` accepts the bare
    /// multi-variation base names the NPC machines emit (`statuemimic_laugh`,
    /// `npc_ai_style126.rs:419`; `dd2_etherian_portal_spawn_enemy`,
    /// `npc_ai_style111.rs:603`) and resolves the variant through
    /// `LegacySoundStyle.Style` (`LegacySoundStyle.cs:20-30`:
    /// `Random.Next(_style, _style + Variations)` on the audio-only
    /// `style_random`, `SoundID.cs:988`, `:1134`, `:1218-1228`).
    #[test]
    fn c0452_npc_trackable_accepts_bare_multi_variation_bases() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut style_witness = UnifiedRandom::new(1);
        // StatueMimicLaugh: style 314, 3 variations. First call bare base.
        let want0 = format!(
            "statuemimic_laugh_{}",
            style_witness.next_range(314, 317) - 314
        );
        assert_eq!(
            audio.play_npc_trackable("statuemimic_laugh", 0.0, 0.0),
            Some(want0.as_str())
        );
        // Second call with the pinned `_0` key draws the next variation.
        let want1 = format!(
            "statuemimic_laugh_{}",
            style_witness.next_range(314, 317) - 314
        );
        assert_eq!(
            audio.play_npc_trackable("statuemimic_laugh_0", 0.0, 0.0),
            Some(want1.as_str())
        );
        // DD2_EtherianPortalSpawnEnemy: style 190, 3 variations.
        let want2 = format!(
            "dd2_etherian_portal_spawn_enemy_{}",
            style_witness.next_range(190, 193) - 190
        );
        assert_eq!(
            audio.play_npc_trackable("dd2_etherian_portal_spawn_enemy", 0.0, 0.0),
            Some(want2.as_str())
        );
        assert_eq!(audio.style_random, style_witness, "one Style draw per play");
        // The single-variation rows keep the bare asset and draw nothing.
        assert_eq!(
            audio.play_npc_trackable("pal_cattiva_pain", 0.0, 0.0),
            Some("pal_cattiva_pain")
        );
        assert_eq!(audio.play_npc_trackable("eow_dig", 0.0, 0.0), Some("eow_dig"));
        assert_eq!(
            audio.style_random, style_witness,
            "no Style draw for 1 variation"
        );
        assert_eq!(audio.play_npc_trackable("not_a_cue", 0.0, 0.0), None);
    }

    /// AUDIT-3 c0447 — the int overloads cast `(int)position.X/Y`
    /// (`SoundEngine.cs:83-91`; `Player.cs:25405`/`:39100`/`:20345`,
    /// `NPC.cs:91318`, `Projectile.cs:47783`/`:48572`), so the attenuation
    /// gate reads the truncated pixels. At camera centre `(-4000, 0)` the
    /// point `(-1500.4, 0)` sits 2499.6 px away (audible as a float) but its
    /// truncated `(-1500, 0)` sits exactly 2500 px away (`:392` is strict
    /// `<`), so every entry point must refuse it without consuming RNG.
    #[test]
    fn c0447_entry_points_truncate_fractional_coordinates() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.camera_center = (-4000.0, 0.0);
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_no_space_sound(-1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_no_space_sound truncates");
        assert_eq!(audio.play_death_sound(-1500.4, 0.0), None);
        assert_eq!(
            audio.play_step_sound((17, -1), -1500.4, 0.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "play_step_sound truncates");
        assert_eq!(audio.play_coin_ping(-1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_coin_ping truncates");
        assert_eq!(
            audio.play_proj_sound((3, 1), -1500.4, 0.0, 0.0, 1.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "play_proj_sound (id 3) truncates");
        assert_eq!(
            audio.play_proj_sound((4, 1), -1500.4, 0.0, 0.0, 1.0, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "play_proj_sound (id 4) truncates");
        assert_eq!(audio.play_zombie_case66(-1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_zombie_case66 truncates");
        // AUDIT-4 c3959-c3965 — the star chime / shatter / mount / door
        // façades truncate their f32 coordinates before the gate.
        assert_eq!(audio.play_star_chime(6, -1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_star_chime truncates");
        assert_eq!(audio.play_shatter_sound(-1500.4, 0.0, 35.0), None);
        assert_eq!(audio.play_meowcart_sound(3, -1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_meowcart_sound truncates");
        assert_eq!(audio.play_door_sound(true, -1500.4, 0.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "play_door_sound truncates");
        // AUDIT-4 c3912-c3920 — the case-41 cry and case-39 drip truncate too.
        assert_eq!(
            audio.play_moonlord_cry(-1500.4, 0.0, (0.0, 0.0), &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "play_moonlord_cry truncates");
        assert_eq!(
            audio.play_drip(-1500.4, 0.0, 0, &mut |lo, hi| rng.next_range(lo, hi)),
            None
        );
        assert_eq!(rng.peek(), peek, "play_drip truncates");
        // The truncated point at distance 2499 (camera -4000, x = -1501.0)
        // stays audible: the refusal above is the truncation, not range.
        assert!(audio.play_coin_ping(-1501.0, 0.0, &mut rng).is_some());
    }

    /// AUDIT-3 c0449 — `play_npc_death_int_scaled` threads the call's
    /// `volume_scale` through the case-4 tail for ANY supported style
    /// (`LegacySoundPlayer.cs:1422`: `soundEffectInstance.Volume *=
    /// volumeScale`, applied after the case-4 maths for every Style). The
    /// Corrupt Whip's NPCDeath1 at 0.6 (`Projectile.cs:48572`) is the site.
    #[test]
    fn c0449_npc_death_int_scaled_threads_volume_scale_for_any_style() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        for (style, cue) in [
            (1, "NPC_Killed_1"),
            (6, "NPC_Killed_6"),
            (17, "NPC_Killed_17"),
        ] {
            let mut rng = UnifiedRandom::new(7);
            assert_eq!(
                audio.play_npc_death_int_scaled(style, 0.0, 0.0, 0.6, &mut rng),
                Some(cue),
                "style {style}"
            );
            let (name, volume, _) = last_emit().expect("the scaled death emits");
            assert_eq!(name, cue);
            assert!(
                (volume - 0.6).abs() < 1e-6,
                "style {style}: Volume *= 0.6 (`LegacySoundPlayer.cs:1422`)"
            );
        }
        // The unscaled wrapper keeps 1.0.
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            audio.play_npc_death_int(17, 0.0, 0.0, &mut rng),
            Some("NPC_Killed_17")
        );
        let (_, volume, _) = last_emit().unwrap();
        assert!((volume - 1.0).abs() < 1e-6);
    }

    /// A09-0024 — the Corrupt Whip's tip cue (`Projectile.cs:48572`:
    /// `PlaySound(SoundID.NPCDeath1, vector2, 0f, 0.6f)`) is the
    /// `LegacySoundStyle` + `Vector2` overload: the drain's
    /// `play_npc_death_style_scaled(1, …, 0.6)` must resolve `NPC_Killed_1`
    /// (not fall through the old style whitelist), emit at the ×0.6 scaled
    /// volume and consume the audio-only `GetRandomPitch` NextFloat plus ONE
    /// case-4 `Next(-10, 11)` pitch draw on the passed stream after the gate.
    #[test]
    fn a09_0024_corrupt_whip_tip_cue_plays_npc_killed_1_on_the_style_facade() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let style_before = audio.sound_style_random.clone();
        assert_eq!(
            audio.play_npc_death_style_scaled(1, 0.0, 0.0, 0.6, &mut rng),
            Some("NPC_Killed_1")
        );
        assert_eq!(
            rng.peek(),
            witness.peek(),
            "case 4: exactly one Next(-10, 11) gameplay pitch draw"
        );
        assert_ne!(
            audio.sound_style_random, style_before,
            "the style façade consumes the audio-only GetRandomPitch NextFloat"
        );
        let (name, volume, _) = last_emit().expect("the whip tip cue emits");
        assert_eq!(name, "NPC_Killed_1");
        assert!(
            (volume - 0.6).abs() < 1e-6,
            "Volume *= 0.6 (`Projectile.cs:48572`, `LegacySoundPlayer.cs:1422`), got {volume}"
        );
        // Muted: the gate refuses BEFORE the case-4 pitch draw (the
        // audio-only NextFloat was already taken, as in C#).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_npc_death_style_scaled(1, 0.0, 0.0, 0.6, &mut rng),
            None
        );
        assert_eq!(rng.peek(), peek, "the muted play is draw-free");
    }

    /// AUDIT-3 c0443 — the `SoundInstanceFemaleHit[3]`
    /// (`LegacySoundPlayer.cs:52`) and `SoundInstanceResearch[4]` (`:36`)
    /// slot pools exist. Case 20 (`:911-923`) stops the picked slot's old
    /// instance and stores the fresh one; case 63 (`:480-492`) draws
    /// `Next(1, 4)` and plays `Research_<1..3>`, case 64 (`:493-502`) plays
    /// `Research_0` in slot 0; both stop-old + store and draw no pitch.
    #[test]
    fn c0443_female_hit_and_research_slot_pools() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        assert!(audio.female_hit_slots.iter().all(|s| s.is_none()));
        assert!(audio.research_slots.iter().all(|s| s.is_none()));
        // Case 20 (`:911-923`): the ONE `Next(0, 3)` slot pick after the gate
        // (no pitch draw), the `Female_Hit_<slot>` cue and the slot Stop +
        // re-store through `SoundInstanceFemaleHit[3]`.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 3);
        let want = match slot {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        assert_eq!(
            audio.play_female_hurt_sound(0.0, &mut rng),
            Some(want),
            "case 20: the slot pick rides the stream"
        );
        assert_eq!(rng, witness, "case 20: exactly one Next(3) draw");
        assert_eq!(audio.played_count(), 1, "the female-hit cue is emitted");
        // A second play through the wrapper repeats the single draw and emit.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(0, 3);
        let want = match slot {
            0 => "Female_Hit_0",
            1 => "Female_Hit_1",
            _ => "Female_Hit_2",
        };
        assert_eq!(audio.play_female_hit_sound(&mut rng), Some(want));
        assert_eq!(rng, witness, "the hit wrapper: exactly one Next(3) draw");
        assert_eq!(audio.played_count(), 2, "the second female-hit emits");
        // Headless (no output device): the slot store is the `None` sink, so
        // the pool stays all-None even after the Stop + re-store.
        assert!(audio.female_hit_slots.iter().all(|s| s.is_none()));
        // Case 63: one Next(1, 4) after the gate, no pitch draw; the asset is
        // the picked slot's `Research_<slot>`.
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let slot = witness.next_range(1, 4);
        assert_eq!(
            audio.play_research_sound(63, -1.0, -1.0, &mut rng),
            Some(match slot {
                1 => "Research_1",
                2 => "Research_2",
                _ => "Research_3",
            })
        );
        assert_eq!(rng, witness, "case 63: exactly one slot draw");
        // Case 64: slot 0, no draw.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_research_sound(64, -1.0, -1.0, &mut rng),
            Some("Research_0")
        );
        assert_eq!(rng.peek(), peek, "case 64: no draw");
        // Muted: the gate refuses before the case-63 draw.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_research_sound(63, -1.0, -1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "muted research is draw-free");
        // Sound ids outside 63/64 are refused.
        assert_eq!(audio.play_research_sound(65, -1.0, -1.0, &mut rng), None);
    }

    /// AUDIT-3 c0457 — `Main.swapMusic` (`Main.cs:1210`): the Party Girl
    /// toggle (`Main.cs:41113-41120`) flips the ladder gate
    /// (`Main.cs:11359-11377`), the front end resets it (`:11354-11357`),
    /// and the TOW remix branches the swap gate makes reachable are ported
    /// (`:12222-12225`, `:12303-12342`, `:12343-12380`, `:12418-12421`).
    #[test]
    fn c0457_swap_music_toggle_gate_reset_and_tow_remix_arms() {
        use tr_core::unified_random::UnifiedRandom;
        let mut rng = UnifiedRandom::new(1);
        // swapMusic on a non-drunk world forces the TOW ladder.
        let mut m = system();
        m.toggle_swap_music();
        assert!(m.swap_music());
        m.decide_ladder(env(true), &mut rng);
        assert_eq!(m.new_music, 63, "swapMusic forces TOW day");
        // swapMusic on a drunk world forces the normal ladder.
        let mut m = system();
        m.toggle_swap_music();
        let mut e = env(true);
        e.drunk = true;
        m.decide_ladder(e, &mut rng);
        assert!(matches!(m.new_music, 1 | 18), "swapMusic flips a drunk world back");
        // The front end resets swapMusic and keeps the title ladder.
        let mut e = env(true);
        e.menu = true;
        m.decide_ladder(e, &mut rng);
        assert!(!m.swap_music(), "gameMenu clears swapMusic");
        assert_eq!(m.new_music, 51);
        // TOW remix surface tail → 70 (`:12418-12421`).
        let mut m = system();
        m.toggle_swap_music();
        let mut e = env(true);
        e.remix_world = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 70);
        // TOW remix jungle: surface 70, deep 86 (`:12305-12312`).
        let mut e = env(true);
        e.remix_world = true;
        e.jungle = true;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 70);
        e.center_y = 1500.0;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 86);
        // TOW remix snow bands (`:12316-12332`): surface 70, mid 77, deep 72.
        for (cy, want) in [(0.0, 70), (1500.0, 77), (2500.0, 72)] {
            let mut e = env(true);
            e.remix_world = true;
            e.snow = true;
            e.center_y = cy;
            m.decide_ladder(e, &mut rng);
            assert_eq!(m.new_music, want, "remix snow at {cy}");
        }
        // TOW remix deep underground (`:12345-12366`): underground desert 66,
        // rain 62, hallow 88, desert 66, else 62.
        for (ug_desert, rain, hallow, desert, want) in [
            (true, false, false, false, 66),
            (false, true, false, false, 62),
            (false, false, true, false, 88),
            (false, false, false, true, 66),
            (false, false, false, false, 62),
        ] {
            let mut e = env(true);
            e.remix_world = true;
            e.underground = true;
            e.center_y = 2500.0;
            e.underground_desert = ug_desert;
            e.rain = rain;
            e.hallow = hallow;
            e.desert = desert;
            m.decide_ladder(e, &mut rng);
            assert_eq!(m.new_music, want, "remix underground mood");
        }
        // TOW eclipse remix arm → 79 (`:12222-12225`).
        let mut e = env(true);
        e.remix_world = true;
        e.eclipse = true;
        e.center_y = 1200.0;
        m.decide_ladder(e, &mut rng);
        assert_eq!(m.new_music, 79);
    }

    /// AUDIT-3 c0458 — `Main.cs:11793-11811`: the `NPC.MoonLordCountdown`
    /// attenuation `(countdown/max)^2` with the 20 % silence arm and the
    /// `countdown == 1` fade reset, applied before the silencer ramp.
    #[test]
    fn c0458_moon_lord_countdown_music_attenuation_and_silence() {
        use tr_core::unified_random::UnifiedRandom;
        assert_eq!(moon_lord_countdown_factor(500, 1000), (0.25, false));
        assert_eq!(moon_lord_countdown_factor(10, 100), (0.0, true));
        assert!((moon_lord_countdown_factor(1, 4).0 - 0.0625).abs() < 1e-7);
        let mut rng = UnifiedRandom::new(1);
        // Above 20 %: the track holds (`:11798-11801`).
        let mut m = system();
        let mut e = env(true);
        e.music_box = 0; // box 0 → track 1, deterministic pick
        m.set_moon_lord_countdown(50, 100);
        m.update(e, &mut rng);
        assert_eq!(m.cur_music, 1, "above 20% keeps the pick");
        // At or below 20 %: num = 0 and curMusic = 0 (`:11802-11805`).
        let mut m = system();
        m.set_moon_lord_countdown(10, 100);
        m.update(e, &mut rng);
        assert_eq!(m.cur_music, 0, "at/below 20% silences");
        // countdown == 1 keeps the Lerp arm when max is small, and the fade
        // reset fires (`:11807-11810`).
        let mut m = system();
        m.music_fade[1] = 1.0;
        m.set_moon_lord_countdown(1, 4);
        m.update(e, &mut rng);
        assert_eq!(m.cur_music, 1);
        assert_eq!(m.music_fade[1], 0.0, "countdown==1 zeroes the fade");
        // Cleared countdown restores the pre-countdown behaviour.
        m.set_moon_lord_countdown(0, 0);
        m.music_fade[1] = 0.5;
        m.update(e, &mut rng);
        assert_eq!(m.cur_music, 1);
        assert_eq!(m.music_fade[1], 0.5);
    }

    /// AUDIT-3 c0460 — the TOW boss per-type table (`Main.cs:11967-12068`,
    /// `:12072-12125`, `:12150-12217`). AUDIT-4 c3993: keyed by the NPC type
    /// (`num2` slot), not the normal-ladder track — the Skeletron Prime arms
    /// 128-131 and Destroyer segments 135-136 have no TOW case and are not
    /// `boss`, so they are skipped, never 80.
    #[test]
    fn c0460_tow_boss_music_follows_the_type_table() {
        use tr_core::unified_random::UnifiedRandom;
        let cases = [
            (13, true, 81u32),  // EoW 13/14/15 -> num2 1
            (266, true, 81),    // Brain 266 -> 1
            (222, true, 81),    // Queen Bee 222 -> 1
            (35, true, 81),     // Skeletron 35: no TOW case -> generic boss
            (36, false, 0),     // Skeletron hand 36: no case, not boss -> skip
            (50, true, 81),     // King Slime 50 -> generic boss
            (113, true, 87),    // WoF 113/114 -> num2 3
            (125, true, 80),    // Twins 125/126 -> 2
            (134, true, 80),    // Destroyer head 134 -> 2
            (127, true, 80),    // Skeletron Prime head 127 -> 2
            (128, false, 0),    // Skeletron Prime arm 128 -> skipped
            (131, false, 0),    // Skeletron Prime arm 131 -> skipped
            (135, false, 0),    // Destroyer segment 135 -> skipped
            (136, false, 0),    // Destroyer segment 136 -> skipped
            (245, true, 80),    // Golem 245 -> 2
            (439, true, 80),    // Cultist 439 -> 2
            (657, true, 80),    // Queen Slime 657 -> 13
            (636, true, 80),    // Empress 636 -> 14
            (370, true, 80),    // Fishron 370 -> 15
            (668, true, 80),    // Deerclops 668 -> 16
            (262, true, 85),    // Plantera 262..264 -> 6
            (398, true, 84),    // Moon Lord 398 -> 7
            (422, true, 83),    // DD2 422/493/507/517 -> 10
        ];
        for (kind, boss, tow) in cases {
            let got = tow_boss_slot(kind, boss, false, false)
                .map(tow_boss_track)
                .unwrap_or(0);
            assert_eq!(got, tow, "TOW type {kind} boss {boss}");
        }
        // The remix+getGood override re-slots the heads to 17 -> 81.
        assert_eq!(
            tow_boss_slot(127, true, false, true).map(tow_boss_track),
            Some(81)
        );
        // Through the drunk-world TOW ladder.
        let mut rng = UnifiedRandom::new(1);
        for (tow, want) in [(84u32, 84u32), (85, 85), (87, 87), (83, 83), (80, 80), (81, 81)] {
            let mut m = system();
            let mut e = env(true);
            e.drunk = true;
            e.tow_boss_music = Some(tow);
            e.boss_music = Some(93);
            m.decide_ladder(e, &mut rng);
            assert_eq!(m.new_music, want, "TOW ladder boss {tow}");
        }
    }

    /// AUDIT-3 c0463 — `Player.cs:16059-16070`: tracks 101 → 5638,
    /// 104 → 6144, 102/103 → 6145.
    #[test]
    fn c0463_music_box_item_covers_tracks_101_to_104() {
        assert_eq!(music_box_item(101), Some(5638));
        assert_eq!(music_box_item(102), Some(6145));
        assert_eq!(music_box_item(103), Some(6145));
        assert_eq!(music_box_item(104), Some(6144));
        assert_eq!(music_box_item(100), Some(5639));
        assert_eq!(music_box_item(105), None);
        assert_eq!(music_box_item(45), None);
        assert_eq!(music_box_item(50), None);
        assert!(can_be_recorded(101) && can_be_recorded(103) && can_be_recorded(104));
        assert!(!can_be_recorded(102), "102 is the silent placeholder");
    }

    /// AUDIT-3 c0445 (already satisfied in base via c0446/a01-017) — the C#
    /// case-2 159 arm (`LegacySoundPlayer.cs:582-588`): live-slot guard,
    /// ×0.75 volume, no Stop of the old occupant, fresh instance stored at
    /// `SoundInstanceItem[159]` (`:595-605`, `:607`).
    #[test]
    fn c0445_style_159_guard_tweak_and_store_match_case2() {
        use tr_core::unified_random::UnifiedRandom;
        assert!(sound::item_case2_playing_guard(159, true));
        assert!(!sound::item_case2_playing_guard(159, false));
        let mut rng = UnifiedRandom::new(7);
        let (_num, tweak, _pitch) =
            sound::item_use_case2(159, 0.0, &mut |lo, hi| rng.next_range(lo, hi));
        assert!((tweak - 0.75).abs() < 1e-6, "159 ×0.75");
        assert_eq!(
            item_sink_disposition(2, 159),
            Some(ItemSinkDisposition::DetachOldAndStore(159)),
            "no Stop, fresh sink stored at item_slots[159]"
        );
    }

    /// AUDIT-3 c0453 — the id-42 trackable branch of [`Audio::play_proj_sound`]
    /// keeps the caller's `volume_scale`: `SoundEngine.cs:99` folds
    /// `volumeScale` into `type.Volume * volumeScale` for every style, and
    /// case 42 has no case tweak of its own (the scale still multiplies at
    /// `LegacySoundPlayer.cs:1422`).
    #[test]
    fn c0453_proj_sound_trackable_applies_volume_scale() {
        use tr_core::unified_random::UnifiedRandom;
        let mut full = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(
            full.play_proj_sound((42, 289), 0.0, 0.0, 0.0, 1.0, &mut rng),
            Some("pal_digtoise_joy")
        );
        let (_, full_volume, _) = last_emit().expect("full-scale emit");
        let mut half = Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            half.play_proj_sound((42, 289), 0.0, 0.0, 0.0, 0.5, &mut rng),
            Some("pal_digtoise_joy")
        );
        let (_, half_volume, _) = last_emit().expect("half-scale emit");
        assert!(
            (half_volume - full_volume * 0.5).abs() < 1e-6,
            "volumeScale 0.5 baselines style.volume: {half_volume} vs {full_volume}"
        );
        assert_eq!(rng.peek(), peek, "the trackable path draws no gameplay RNG");
    }

    /// AUDIT-3 c0454 — the 132 `PlayLegacySound` path routes the remaining
    /// `LegacySoundPlayer` switch families (`LegacySoundPlayer.cs:438` full
    /// switch) through their per-case bodies instead of the structural
    /// single-row fallback: case 0 (`:440-452`) Next(3) + Next(-10,11), case
    /// 6 (`:714`) Next(-30,31), case 13 (`:783-792`) draw-free, case 21
    /// (`:926`) Next(3), case 37 (`:1337-1347`) Next(57,59) + Style*0.05 +
    /// Next(-40,41), every one with the shared tail's `volumeScale` (`:1422`)
    /// and `pitchOffset` (`:1421`).
    #[test]
    fn c0454_net_legacy_sound_routes_remaining_case_families() {
        use tr_core::unified_random::UnifiedRandom;
        let def = |sound_id: u8, style: i32| crate::soundid::SoundStyleDef {
            name: "net132_test",
            sound_id,
            style,
            variations: 1,
            volume: 1.0,
            pitch_variance: 0.0,
            sound_type: 0,
            trackable: None,
            max_instances: 0,
        };
        // Case 0 (`:440-452`): Next(3) variation then Next(-10,11) pitch.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let var = witness.next_range(0, 3);
            let p = witness.next_range(-10, 11) as f32 * 0.01;
            let want = match var {
                0 => "Dig_0",
                1 => "Dig_1",
                _ => "Dig_2",
            };
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(0, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.5),
                    Some(0.1),
                    &mut rng
                ),
                Some(want)
            );
            assert_eq!(rng.peek(), witness.peek(), "case 0: Next(3) then Next(-10,11)");
            let (name, volume, pitch) = last_emit().expect("case 0 emits");
            assert_eq!(name, want);
            assert!((volume - 0.5).abs() < 1e-6, "volumeScale 0.5");
            assert!(
                (pitch - (p + 0.1).clamp(-1.0, 1.0)).abs() < 1e-6,
                "pitchOffset 0.1"
            );
        }
        // Case 6 (`:706-716`): Next(-30,31) pitch, Grass slot.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(11);
            let mut witness = UnifiedRandom::new(11);
            let p = witness.next_range(-30, 31) as f32 * 0.01;
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(6, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.25),
                    Some(0.5),
                    &mut rng
                ),
                Some("Grass")
            );
            assert_eq!(rng.peek(), witness.peek(), "case 6: one Next(-30,31)");
            let (name, volume, pitch) = last_emit().expect("case 6 emits");
            assert_eq!(name, "Grass");
            assert!((volume - 0.25).abs() < 1e-6, "volumeScale 0.25");
            assert!(
                (pitch - (p + 0.5).clamp(-1.0, 1.0)).abs() < 1e-6,
                "pitchOffset 0.5"
            );
        }
        // Case 13 (`:783-792`): no draws; Shatter at volumeScale + pitchOffset.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(13, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.35),
                    Some(-0.2),
                    &mut rng
                ),
                Some("Shatter")
            );
            assert_eq!(rng.peek(), peek, "case 13 draws nothing");
            let (name, volume, pitch) = last_emit().expect("case 13 emits");
            assert_eq!(name, "Shatter");
            assert!((volume - 0.35).abs() < 1e-6, "volumeScale 0.35");
            assert!((pitch - (-0.2)).abs() < 1e-6, "pitchOffset -0.2");
        }
        // Case 21 (`:924-936`): Next(3) slot pick, no pitch draw.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let var = witness.next_range(0, 3);
            let want = match var {
                0 => "Tink_0",
                1 => "Tink_1",
                _ => "Tink_2",
            };
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(21, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.4),
                    Some(0.0),
                    &mut rng
                ),
                Some(want)
            );
            assert_eq!(rng.peek(), witness.peek(), "case 21: one Next(3)");
            let (name, volume, pitch) = last_emit().expect("case 21 emits");
            assert_eq!(name, want);
            assert!((volume - 0.4).abs() < 1e-6, "volumeScale 0.4");
            assert!(pitch.abs() < 1e-6, "no case pitch");
        }
        // Case 37 (`:1337-1347`): Next(57,59) slot, Style*0.05, Next(-40,41).
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let slot = witness.next_range(57, 59);
            let p = witness.next_range(-40, 41) as f32 * 0.01;
            let want = if slot == 57 { "Item_57" } else { "Item_58" };
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(37, 4),
                    0.0,
                    0.0,
                    Some(4),
                    Some(0.5),
                    Some(0.1),
                    &mut rng
                ),
                Some(want)
            );
            assert_eq!(rng.peek(), witness.peek(), "case 37: slot then pitch");
            let (name, volume, pitch) = last_emit().expect("case 37 emits");
            assert_eq!(name, want);
            assert!(
                (volume - (4.0 * 0.05 * 0.5)).abs() < 1e-6,
                "Style*0.05 then volumeScale"
            );
            assert!(
                (pitch - (p + 0.1).clamp(-1.0, 1.0)).abs() < 1e-6,
                "pitchOffset 0.1"
            );
        }
        // Muted: the gate refuses before any case draw.
        let mut audio = Audio::new(None);
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(
            audio.play_net_legacy_sound_with_rng(
                &def(37, 4),
                0.0,
                0.0,
                Some(4),
                Some(0.5),
                Some(0.1),
                &mut rng
            ),
            None
        );
        assert_eq!(rng.peek(), peek, "the muted case-37 play is draw-free");
    }

    /// AUDIT-4 c3952/c3953 — the 132 `PlayLegacySound` path routes the rest of
    /// the `LegacySoundPlayer` switch through the per-case bodies: case 7
    /// (`:717-727`) Next(-10,11), case 14 (`:793-824`) Next(3), case 38
    /// (`:1348-1361`) Next(5) + Next(-40,41) with the grade volume/pitch.
    #[test]
    fn a4_net_legacy_sound_routes_remaining_zombie_grab_coin_cases() {
        use tr_core::unified_random::UnifiedRandom;
        let def = |sound_id: u8, style: i32| crate::soundid::SoundStyleDef {
            name: "net132_test",
            sound_id,
            style,
            variations: 1,
            volume: 1.0,
            pitch_variance: 0.0,
            sound_type: 0,
            trackable: None,
            max_instances: 0,
        };
        // Case 7: one Next(-10,11) pitch, Grab at volumeScale + pitchOffset.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let p = witness.next_range(-10, 11) as f32 * 0.01;
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(7, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.5),
                    Some(0.1),
                    &mut rng
                ),
                Some("Grab")
            );
            assert_eq!(rng.peek(), witness.peek(), "case 7: one Next(-10,11)");
            let (name, volume, pitch) = last_emit().expect("case 7 emits");
            assert_eq!(name, "Grab");
            assert!((volume - 0.5).abs() < 1e-6, "volumeScale 0.5");
            assert!((pitch - (p + 0.1).clamp(-1.0, 1.0)).abs() < 1e-6);
        }
        // Case 14: default arm Next(3) slot draw, no pitch draw, x0.4.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let slot = witness.next_range(0, 3) as usize;
            let want = crate::ambient_sound::CritterVoice {
                slot,
                asset: match slot {
                    0 => "Zombie_0",
                    1 => "Zombie_1",
                    _ => "Zombie_2",
                },
                volume_mult: 0.4,
                pitch: 0.0,
                legacy_type: 14,
            };
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(14, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.5),
                    Some(0.1),
                    &mut rng
                ),
                Some(want.asset)
            );
            assert_eq!(rng.peek(), witness.peek(), "case 14: one Next(3) slot draw");
        }
        // Case 38: Next(5) slot then Next(-40,41) pitch, no starGame cut.
        {
            let mut audio = Audio::new(None);
            let mut rng = UnifiedRandom::new(7);
            let mut witness = UnifiedRandom::new(7);
            let slot = witness.next_range(0, 5);
            let p = witness.next_range(-40, 41) as f32 * 0.002;
            let want = format!("Coin_{slot}");
            assert_eq!(
                audio.play_net_legacy_sound_with_rng(
                    &def(38, 1),
                    0.0,
                    0.0,
                    Some(1),
                    Some(0.5),
                    Some(0.1),
                    &mut rng
                ),
                Some(want.as_str())
            );
            assert_eq!(rng.peek(), witness.peek(), "case 38: slot then pitch");
            let (name, volume, pitch) = last_emit().expect("case 38 emits");
            assert_eq!(name, want);
            assert!((volume - 0.5).abs() < 1e-6, "volumeScale 0.5");
            assert!((pitch - (p + 0.1).clamp(-1.0, 1.0)).abs() < 1e-6);
        }
    }

    /// AUDIT-3 c0455 — case 12 (`Menu_Tick`, `LegacySoundPlayer.cs:770-782`)
    /// gates on `FocusHelper.AllowInputProcessing` (`IsSelectedApplication`);
    /// the listener's `quiet_ambient_sounds` is its complement
    /// (`FocusHelper.cs:109`/`:111`), mirrored from `!window_focused`.
    #[test]
    fn c0455_menu_tick_is_gated_on_focus() {
        let mut audio = Audio::new(None);
        assert_eq!(audio.play_menu("Menu_Tick"), Some("Menu_Tick"));
        let mut l = audio.listener;
        l.quiet_ambient_sounds = true;
        audio.set_listener(l);
        assert_eq!(audio.play_menu("Menu_Tick"), None, "unfocused tick refused");
        assert_eq!(
            audio.play_single_voice("Menu_Tick", -1.0, -1.0),
            None,
            "the case-12 gate lives in the single-voice case body"
        );
        assert_eq!(audio.play_menu("Menu_Open"), Some("Menu_Open"));
        assert_eq!(audio.play_menu("Menu_Close"), Some("Menu_Close"));
    }

    /// AUDIT-3 c0456 — a MONO source is expanded to STEREO with the left/right
    /// pan gains instead of `left.max(right)` (always 1.0, which dropped
    /// `Pan` for mono effects; `ActiveSound.cs:147-148`,
    /// `LegacySoundPlayer.cs:395`/`:409`).
    #[test]
    fn c0456_mono_sources_render_stereo_with_pan_gains() {
        use rodio::Source as _;
        // Fixed gains: a mono frame yields `(sample * left, sample * right)`.
        let mut src = Panned {
            inner: rodio::buffer::SamplesBuffer::new(1, 44_100, vec![1.0f32, 0.5])
                .convert_samples::<f32>(),
            channels: 1,
            left: 0.25,
            right: 0.75,
            channel: 0,
            pending: None,
        };
        assert_eq!(src.channels(), 2, "mono expands to stereo");
        assert_eq!(src.next(), Some(0.25));
        assert_eq!(src.next(), Some(0.75));
        assert_eq!(src.next(), Some(0.125));
        assert_eq!(src.next(), Some(0.375));
        assert_eq!(src.next(), None);
        // Shared (live) gains: a mono source reads both gains per frame, and
        // the stored re-pan reaches the very next frame.
        let gains = LiquidPanGains::new(0.0, 1.0);
        let reader = gains.clone();
        let mut src = PannedShared {
            inner: rodio::buffer::SamplesBuffer::new(1, 44_100, vec![1.0f32, 1.0])
                .convert_samples::<f32>(),
            channels: 1,
            gains: reader,
            channel: 0,
            pending: None,
        };
        assert_eq!(src.channels(), 2);
        assert_eq!(src.next(), Some(0.0));
        assert_eq!(src.next(), Some(1.0));
        let (left, right) = sound::pan_gains(-1.0);
        gains.store_left(left);
        gains.store_right(right);
        assert_eq!(src.next(), Some(1.0));
        assert_eq!(src.next(), Some(0.0));
        assert_eq!(src.next(), None);
        // Stereo sources keep their interleaved per-channel gains.
        let mut stereo = Panned {
            inner: rodio::buffer::SamplesBuffer::new(2, 44_100, vec![1.0f32, 1.0])
                .convert_samples::<f32>(),
            channels: 2,
            left: 0.25,
            right: 0.75,
            channel: 0,
            pending: None,
        };
        assert_eq!(stereo.channels(), 2);
        assert_eq!(stereo.next(), Some(0.25));
        assert_eq!(stereo.next(), Some(0.75));
    }

    /// AUDIT-3 c0459 — `Main.cs:12486-12501` (the `musicFade` scan updating
    /// `lastMusicPlayed` and `musicNoCrossFade[51]`) runs BEFORE the
    /// `musicVolume == 0` early return (`:12714-12718`).
    #[test]
    fn c0459_muted_frame_still_scans_music_fades() {
        let mut m = system();
        let mut e = env(false);
        e.menu = true;
        e.music_volume = 0.0;
        m.music_fade[50] = 1.0;
        m.decide_new_music_rng(e, &mut tr_core::UnifiedRandom::new(1));
        assert_eq!(m.new_music, 0, "muted: newMusic = 0");
        assert_eq!(m.last_music_played, 50, "the fade scan still ran");
        assert!(m.music_no_cross_fade[51], "the 50 -> 51 no-cross-fade flag latches");
        assert_eq!(
            m.music_fade[51], 0.0,
            "the fade jump waits for the menu to select 51 (Main.cs:12785-12788)"
        );
        // A world (non-menu) muted frame updates lastMusicPlayed too.
        let mut m = system();
        let mut e = env(true);
        e.music_volume = 0.0;
        m.music_fade[3] = 1.0;
        m.decide_new_music_rng(e, &mut tr_core::UnifiedRandom::new(1));
        assert_eq!(m.new_music, 0);
        assert_eq!(m.last_music_played, 3);
    }
}

/// `Main.cs:11847-11856`: the rain cue's weather factor `num11` —
/// `cloudAlpha / 9 * 10 * 0.5 + 0.5`, the shimmer mute, the 1-cap, then
/// `atmo^4`. Computed UNCONDITIONALLY in the C# (the stopping arm passes it
/// too, `:11865`); the zone gate only picks State vs TowardStopping.
/// `env.cloud_alpha` is the RAW `Main.cloudAlpha` — the sky-tint clamp is
/// NOT this reader's (the `visual_alpha` feed was a deviation, W4-d130
/// final: observable above 1 under a TR_RAIN pin / heavy storm).
fn ambience_rain_factor(env: &MusicEnv) -> f32 {
    let num10 = 0.5;
    let mut num11 = env.cloud_alpha / 9.0 * 10.0 * num10 + (1.0 - num10);
    if env.shimmer_alpha > 0.0 {
        num11 *= 1.0 - env.shimmer_alpha;
    }
    (num11.min(1.0)) * env.atmo.powi(4)
}

/// `Main.cs:11885`: the wind cue's zone gate —
/// `|windSpeedCurrent| >= 20/50 && SurfaceAtmospherics`.
fn ambience_wind_plays(env: &MusicEnv) -> bool {
    let num8 = 20.0f32;
    env.wind_speed.abs() >= num8 / 50.0 && env.surface_atmospherics
}

/// `Main.cs:11873-11885`: the wind cue's weather factor `num7` -
/// `|wind| * 0.7 + 0.3`, the shimmer mute, the 1-cap, `* 0.9`, then
/// `atmo^4`. Computed unconditionally, like the rain factor.
fn ambience_wind_factor(env: &MusicEnv) -> f32 {
    let num6 = 0.7;
    let mut num7 = env.wind_speed.abs() * num6 + (1.0 - num6);
    if env.shimmer_alpha > 0.0 {
        num7 *= 1.0 - env.shimmer_alpha;
    }
    (num7.min(1.0)) * 0.9 * env.atmo.powi(4)
}

/// One `UpdateAmbientCueState`/`TowardStopping` outcome — the pure fade
/// state machine (`LegacyAudioSystem.cs:216-277`) the `MusicSystem` methods
/// apply to the sink. `(fade, action)`: the new `Main.musicFade[i]` and what
/// the engine does with the cue.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AmbientCueAction {
    /// `:218-221`: no track — nothing moves (the fade included).
    NoTrack,
    /// `:222-229`: zero system volume — stop the live cue, keep the fade.
    StopKeepFade,
    /// `:230-236`: start at `fade * system` — NO fade increment.
    Start,
    /// `:242-247` / `:273-276`: set the sink to `fade * system`.
    SetVolume,
    /// `:256-260`: not playing — the fade zeroes, no sink touch.
    ZeroFade,
    /// `:269-272`: the fade ran out — stop.
    StopZeroFade,
}

/// `LegacyAudioSystem.UpdateAmbientCueState`'s decision half
/// (`LegacyAudioSystem.cs:216-248`), pure: `has_track` =
/// `WaveBank.IsPrepared && AudioTracks[i] != null`, `playing` =
/// `AudioTracks[i].IsPlaying`. The `IsPaused & gameIsActive → Resume` arm
/// (`:237-241`) folds (the port never pauses music sinks — research/32 D12).
fn ambient_cue_state_step(
    has_track: bool,
    playing: bool,
    fade: f32,
    system_volume: f32,
) -> (f32, AmbientCueAction) {
    if !has_track {
        return (fade, AmbientCueAction::NoTrack);
    }
    if system_volume == 0.0 {
        return (fade, AmbientCueAction::StopKeepFade);
    }
    if !playing {
        return (fade, AmbientCueAction::Start);
    }
    ((fade + 0.005).min(1.0), AmbientCueAction::SetVolume)
}

/// `LegacyAudioSystem.UpdateAmbientCueTowardStopping`'s decision half
/// (`LegacyAudioSystem.cs:250-277`), pure. The fade decays UNCONDITIONALLY
/// while playing — no `isMainTrackAudible`/`curMusic == 0` gate (that is the
/// COMMON-track stop's shape, `:320-352`, not this one).
fn ambient_cue_stop_step(
    has_track: bool,
    playing: bool,
    fade: f32,
    stopping_speed: f32,
) -> (f32, AmbientCueAction) {
    if !has_track {
        return (fade, AmbientCueAction::NoTrack);
    }
    if !playing {
        return (0.0, AmbientCueAction::ZeroFade);
    }
    let fade = if fade > 0.0 { (fade - stopping_speed).max(0.0) } else { fade };
    if fade <= 0.0 {
        (0.0, AmbientCueAction::StopZeroFade)
    } else {
        (fade, AmbientCueAction::SetVolume)
    }
}

#[cfg(test)]
mod r_l9_case66_tests {
    //! R-L9-1: the case-66 zombie moan pool and the `SoundID.SoundByIndex`
    //! map.

    use super::*;

    #[test]
    fn r_l9_1_sound_by_index_is_the_alphabetical_field_table() {
        let count = crate::soundid::SOUND_STYLES.len();
        let names: Vec<&str> = (0..count as u16)
            .filter_map(sound_by_index)
            .map(|s| s.name)
            .collect();
        assert_eq!(names.len(), count, "every style is indexed");
        // AUDIT-19 `a19-audio-core-8`: the old check re-sorted `names` with the
        // implementation's own comparator, so a wrong key space could never
        // fail. Pin the C# `FillAccessMap` order instead — `SoundID.cs:1241`'s
        // `list.Sort(string.Compare(a.Name, b.Name))` over these 506 fields,
        // derived independently from the field list (the head and the tail are
        // the cheapest unambiguous anchors).
        assert_eq!(
            names[..8],
            [
                "AbigailAttack",
                "AbigailCry",
                "AbigailSummon",
                "AbigailUpgrade",
                "AchievementComplete",
                "ArcSurge",
                "ArmletOfRuin",
                "BalloonDeath",
            ],
            "the head of the alphabetical field table"
        );
        assert_eq!(
            names.last().copied(),
            Some("VampireSizzle"),
            "the tail of the table"
        );
        assert!(sound_by_index(count as u16).is_none());
    }

    #[test]
    fn r_l9_1_zombie_121_123_are_the_case_66_bank() {
        for cue in ["Zombie_121", "Zombie_122", "Zombie_123"] {
            assert!(
                SFX_CUES.iter().any(|(n, t)| *n == cue && *t == 66),
                "{cue} must map to legacy case 66"
            );
        }
    }

    #[test]
    fn r_l9_1_case66_draws_the_slot_and_pitch() {
        let mut audio = Audio::new(None);
        // Unpositioned (`x == -1`) passes the attenuation gate, so the case's
        // `Next(121, 124)` slot pick + `Next(-15, 16)` pitch both run, slot
        // first (`LegacySoundPlayer.cs:1187-1206`).
        let mut rng = tr_core::unified_random::UnifiedRandom::new(7);
        let mut witness = tr_core::unified_random::UnifiedRandom::new(7);
        let slot = witness.next_range(121, 124);
        let _ = witness.next_range(-15, 16);
        let expected = match slot {
            121 => "Zombie_121",
            122 => "Zombie_122",
            _ => "Zombie_123",
        };
        let cue = audio.play_zombie_case66(-1.0, -1.0, &mut rng);
        // AUDIT-19 `a19-audio-tests-4-2`: pin the exact draw count (the old
        // `assert_ne!` passed for one, two or three draws) and the slot band.
        // c4059/c4060: an accepted play returns the resolved cue (emit is the
        // optional side-channel sink headless), not `None` like a refusal.
        assert_eq!(
            cue,
            Some(expected),
            "the accepted play returns the witness slot's cue"
        );
        assert_eq!(rng, witness, "exactly the slot then pitch draws");
        assert!((121..=123).contains(&slot), "the Next(121, 124) slot band");
        // Muted: the gate refuses draw-free.
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        let mut rng = tr_core::unified_random::UnifiedRandom::new(7);
        let peek = rng.peek();
        assert_eq!(audio.play_zombie_case66(-1.0, -1.0, &mut rng), None);
        assert_eq!(rng.peek(), peek, "the muted case-66 play is draw-free");
    }

    /// c0446 (AUDIT a01-017) — the case-2/case-42 sink disposition
    /// (`LegacySoundPlayer.cs:580-609`, `:1387-1391`, `:1423-1424`): the
    /// stack-allowed case-2 styles replace the slot without a Stop and the
    /// case-42 trackables keep their instance; neither may be dropped. The
    /// pure decision is pinned here (headless `emit` returns `None`), plus
    /// the two play paths that used to fall through.
    #[test]
    fn item_sink_disposition_covers_pool_no_stop_and_trackable() {
        use ItemSinkDisposition::*;
        assert_eq!(item_sink_disposition(2, 3), Some(StopOldAndStore(3)));
        assert_eq!(item_sink_disposition(2, 18), Some(StopOldAndStore(18)));
        for num in [9usize, 10, 24, 26, 34, 43, 103, 156, 159, 162, 205] {
            assert_eq!(
                item_sink_disposition(2, num),
                Some(DetachOldAndStore(num)),
                "no-stop case-2 style {num} still stores the fresh instance"
            );
        }
        assert_eq!(item_sink_disposition(42, 311), Some(Detach));
        assert_eq!(item_sink_disposition(3, 7), None);
        // Both formerly-cut play paths resolve their bank cues.
        let mut audio = Audio::new(None);
        let mut rng = tr_core::unified_random::UnifiedRandom::new(7);
        let item24 = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "Item24")
            .expect("Item24 row") as u16;
        assert_eq!(
            audio.play_use_sound(item24, 0.0, 0.0, 0.0, &mut rng),
            Some("Item_24")
        );
        let sonar = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "SonarPotion")
            .expect("SonarPotion row") as u16;
        assert_eq!(
            audio.play_use_sound(sonar, 0.0, 0.0, 0.0, &mut rng),
            Some("sonar_potion")
        );
    }

    /// A09-0166 — the prepitched branch of `play_item_style`
    /// (`LegacySoundPlayer.cs:516-644`): the golf cup's Item129 still gets
    /// case 2's ×0.6 volume tweak and the pre-rolled pitch, without a second
    /// gameplay draw; Item169 still drops 0.8 from the pitch.
    #[test]
    fn a09_0166_prepitched_item_style_keeps_case2_tweaks() {
        use tr_core::unified_random::UnifiedRandom;
        let mut audio = Audio::new(None);
        // Item129 (GolfHelper.cs:168): roll 3 was drawn at the call site.
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let cue = audio.play_proj_sound_prepitched(129, 0.0, 0.0, 0.0, 1.0, 3, &mut rng);
        assert_eq!(cue, Some("Item_129"));
        assert_eq!(rng.peek(), peek, "prepitched play consumes no gameplay draw");
        let (name, volume, pitch) = last_emit().expect("Item_129 emits");
        assert_eq!(name, "Item_129");
        assert!(
            (volume - 0.6).abs() < 1e-6,
            "C# :521-524 num2 *= 0.6f, got {volume}"
        );
        assert!(
            (pitch - 0.03).abs() < 1e-6,
            "pre-rolled pitch 3 * 0.01 = 0.03, got {pitch}"
        );
        // Item169 drops 0.8 from the pitch (`:640-643`).
        let mut rng = UnifiedRandom::new(7);
        let cue = audio.play_proj_sound_prepitched(169, 0.0, 0.0, 0.0, 1.0, 2, &mut rng);
        assert_eq!(cue, Some("Item_169"));
        let (_, volume, pitch) = last_emit().expect("Item_169 emits");
        assert!(
            (volume - 1.0).abs() < 1e-6,
            "Item169 has no volume tweak, got {volume}"
        );
        assert!(
            (pitch - (0.02 - 0.8)).abs() < 1e-6,
            "C# :642 Pitch -= 0.8f, got {pitch}"
        );
    }

    /// A09-0331 / A09-0332 — the cue-name history (`played_cues`) is a
    /// test-only witness: `record_cue` pushes only under `#[cfg(test)]`, so
    /// release builds allocate nothing and take no mutex per played cue.
    #[test]
    fn a09_0331_record_cue_history_is_test_only() {
        let src = include_str!("audio.rs");
        let start = src
            .find("fn record_cue(&self, cue: &str) {")
            .expect("record_cue exists");
        let body = &src[start..start + 500];
        let gate = body.find("#[cfg(test)]").expect("the cfg(test) gate exists");
        let push = body
            .find("self.played_cues.lock()")
            .expect("the push exists");
        assert!(gate < push, "the cue-history push sits under #[cfg(test)]");
        assert!(
            body.contains("#[cfg(not(test))]"),
            "release builds drop the cue name without allocating"
        );
    }

    /// A09-0333 — `play_at` counts only after the attenuation gate
    /// (`LegacySoundPlayer.cs:369-436`) and after a loaded bank resolves the
    /// cue: muted / out-of-range / bank-gap plays leave `played` untouched.
    #[test]
    fn a09_0333_play_at_counts_only_audible_resolved_cues() {
        let mut audio = Audio::new(None);
        // Headless seam: no bank decoded, an audible play still counts.
        let before = audio.played_count();
        audio.play_at("Menu_Close", -1.0, -1.0, 1.0);
        assert_eq!(
            audio.played_count(),
            before + 1,
            "audible headless play counts"
        );
        // Muted: the gate refuses before the counter (`:369-372`).
        let mut l = audio.listener;
        l.sound_volume = 0.0;
        audio.set_listener(l);
        audio.play_at("Menu_Close", -1.0, -1.0, 1.0);
        assert_eq!(
            audio.played_count(),
            before + 1,
            "muted play is not counted"
        );
        // Out of range: distance >= 2500 px -> the gate refuses.
        l.sound_volume = 1.0;
        audio.set_listener(l);
        audio.play_at("Menu_Close", 5000.0, 0.0, 1.0);
        assert_eq!(
            audio.played_count(),
            before + 1,
            "out-of-range play is not counted"
        );
        // Loaded bank: a missing cue is a silent bank gap, a present cue counts.
        audio.insert_test_cue("Menu_Close");
        audio.play_at("Missing_Cue", -1.0, -1.0, 1.0);
        assert_eq!(
            audio.played_count(),
            before + 1,
            "bank gap is not counted"
        );
        audio.play_at("Menu_Close", -1.0, -1.0, 1.0);
        assert_eq!(
            audio.played_count(),
            before + 2,
            "resolved cue counts"
        );
    }
}
