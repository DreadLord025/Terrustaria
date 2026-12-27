//! The gen-time town-NPC ledger — the `Guide` pass (`GenPassNameID.
//! SpawnStarterNPCs`, `WorldGen.cs:19847-20059`).
//!
//! Vanilla spawns the world's starter town NPCs with `NPC.NewNPC` inside the
//! pass; the port's `World` is tiles + save state, so the spawns land in a
//! ledger (`World.gen_npcs`) the App materialises at `enter_loaded_world` —
//! the same seam the `.trwld` town roster rides. The records store the
//! VANILLA netID (`NPC.NewNPC`'s `Type` argument); the App decodes through
//! `kind_from_net_id` (the bestiary's `net_id` rows).
//!
//! RNG model: `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt`
//! (`NPC.cs:81818-81835`) → `getNewNPCName` (`:7310-7359`) draws
//! `Language.RandomFromCategory(<Kind>Names, WorldGen.genRand)`. A legacy
//! profile then discards that name and re-draws; the one variant profile in
//! the starter set (the white bunny 656) instead rolls `Next(6)` and draws
//! from the rolled `BunnyNames_<variant>` category (`Profiles.cs:214-222`) —
//! three words in all. On a For-the-Worthy world every `NPC.NewNPC` first
//! spends one `Main.rand.Next(3)` word (`NPC.cs:81731-81741`), so each spawn
//! costs that word ahead of its profile words. The pass draws from its own
//! `pass_rng("Guide")` stream (the per-pass contract), so the insertion
//! shifts no other step's ledger. The bunny 656 is the one `VariantNPCProfile`
//! in the starter set: its rolled variation index (0..5) rides
//! `StarterNpc::name_variation` so the App resolves the kept name from the
//! rolled `BunnyNames_<variant>` category; the post-spawn `variation` stays
//! the pinned 1. The `TownNPCProfiles` shimmered-town overrides are not
//! ported. The
//! anniversary arms set their fixed names/variation indices verbatim.
//!
//! Deviations (ANALYSIS "Starter NPCs (W4-d105)"):
//! - The `BirthdayParty.CelebratingNPCs` list (`:19890+`) is runtime party
//!   state, not world state — the anniversary spawns land, the party does
//!   not start at generation. (C# clears `TempPartyCelebratingNPCs` in
//!   `ResetTempsToDayTime`, `WorldFile.cs:1043`, after `SetTempToOngoing`
//!   copied it, so the saved file and the reloaded `CelebratingNPCs` are
//!   empty too.)
//! - Every spawn-owned arrival flag lands: `unlockedMerchantSpawn` (the
//!   anniversary Merchant 17 `:19923` and the standalone bees Merchant 17
//!   `:20031`), `unlockedDemolitionistSpawn` (`:20040`), `boughtBunny`
//!   (`:19976`) and `unlockedSlimePurpleSpawn` (`:19971`), alongside
//!   `savedTaxCollector`, `savedMech`, `unlockedPrincessSpawn`,
//!   `unlockedPartyGirlSpawn` and `unlockedSlimeRainbowSpawn`.
//! - The tenth-anniversary first spawn's home is `Main.spawnTileX/Y`
//!   (`:19871-19872`) while every later spawn homes at its own adjusted
//!   floor position — kept verbatim.
//! - The App materialisation decodes the netID through `kind_from_net_id`
//!   (the bestiary rows); the kinds the bestiary does not carry yet (the
//!   Steampunker 178, the white bunny 656, the purple/rainbow slimes
//!   680/681) skip gracefully — the ledger still records them, and they
//!   land when the bestiary gains the rows. The classic Guide 22 and the
//!   seven main seed-arm kinds (17/20/38/124/208/441/663) all decode.

use super::GenOptions;
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::world::World;

/// One ledger entry — the `NPC.NewNPC` call's product. `kind` is the vanilla
/// netID; `x`/`y` the pixel position (`NewNPC`'s `Bottom` = the tile anchor
/// × 16); `home_x`/`home_y` the `homeTileX/Y` writes; `direction` the
/// `NPC.direction` write; `given_name_key` non-empty = a fixed name key
/// (the anniversary arms), empty = the kind's rolled name; `variation` the
/// `townNpcVariationIndex` write (−1 = untouched).
///
/// Starter spawns are homeless (`NPC.homeless = true` on each write,
/// `WorldGen.cs:19874/19898/19909/…/20057`; the frozen-finish and error-world
/// rewrites keep it true, `:2204`/`:1541`); `home_x`/`home_y` are the
/// independent `homeTileX/Y` fallback, NOT a housed anchor. Only the default
/// dungeon's Old Man (`DungeonUtils.cs:1677`) carries `homeless = false`. The
/// App materialises a homeless record with `home = None` (W5-NPC-ACTIVE) so
/// the port's `home == None` homeless model matches.
#[derive(Clone, Debug)]
pub struct StarterNpc {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub home_x: i32,
    pub home_y: i32,
    /// `NPC.homeless`: `true` for every `SpawnStarterNPCs`/frozen-finish/error-world
    /// spawn (`WorldGen.cs:19874/19898/…/20057`, `:1541`, `:2204`), `false` only for
    /// the default dungeon's Old Man (`DungeonUtils.cs:1677`, A08-0171).
    pub homeless: bool,
    pub direction: i32,
    pub given_name_key: &'static str,
    pub variation: i32,
    /// The raw `RandomFromCategory` draw word (`LanguageManager.cs:419`:
    /// `value[random.Next(value.Count)]`) — the App resolves it at
    /// materialisation through `starter_npc_name` (tr-core has no
    /// localization singleton). `Next(count)` is
    /// `floor(roll / 2147483647 * size)`, NOT `roll % size`
    /// (`UnifiedRandom.cs:134-141`, A7-18). Ignored when `given_name_key` is
    /// non-empty (the fixed anniversary names).
    pub name_roll: u32,
    /// The rolled `VariantNPCProfile` name-variant index (`RollVariation`,
    /// `Next(6)`, `Profiles.cs:214-222`; the bunny 656's 0..5 `BunnyNames_*`
    /// category) — distinct from [`Self::variation`], the post-spawn
    /// `townNpcVariationIndex` the pass pins to 1. `-1` = no variant profile.
    pub name_variation: i32,
}

/// `WorldGen.GetAdjustedFloorPosition` (`WorldGen.cs:24440-24463`) +
/// `Scan3By3` (`:24465-24498`): the 3×3 clear box with a solid floor row,
/// scanned up from `(x-1, y-2)` while blocked (down to `spawnTileY - 10`),
/// then down while floorless (up to `spawnTileY + 10`). Returns the box's
/// bottom-centre `(num + 1, num2 + 2)`.
fn adjusted_floor_position(world: &World, x: i32, y: i32, spawn_y: i32) -> (i32, i32) {
    let mut tx = x - 1;
    let mut ty = y - 2;
    let scan = |world: &World, tlx: i32, tly: i32| -> (bool, bool) {
        // `Scan3By3`: `isEmpty` = no solid cell in the 3×3; `hasFloor` = any
        // solid cell in the row below it. `SolidTile` reads OOB as false.
        let mut is_empty = true;
        for i in 0..3 {
            for j in 0..3 {
                if crate::edit::solid_tile(world, tlx + i, tly + j) {
                    is_empty = false;
                    break;
                }
            }
            if !is_empty {
                break;
            }
        }
        let mut has_floor = false;
        for j in 0..3 {
            if crate::edit::solid_tile(world, tlx + j, tly + 3) {
                has_floor = true;
                break;
            }
        }
        (is_empty, has_floor)
    };
    // The C# loops scan at the CURRENT row, then step only when the scan
    // still fails (`:24446-24461`) — the boundary checks ride the stepped
    // row, so the last scanned row can sit exactly on the ±10 limit.
    let mut is_empty = false;
    let mut has_floor = false;
    while !is_empty && ty > spawn_y - 10 {
        (is_empty, has_floor) = scan(world, tx, ty);
        if !is_empty {
            ty -= 1;
        }
    }
    while !has_floor && ty < spawn_y + 10 {
        (is_empty, has_floor) = scan(world, tx, ty);
        if !has_floor {
            ty += 1;
        }
    }
    tx += 1;
    (tx, ty + 2)
}

/// The `Guide` pass body (`WorldGen.cs:19847-20059`). `spawn_x`/`spawn_y`
/// are the pass-time `Main.spawnTileX/Y` — the port's Spawn Point product
/// (`step_world_tail`'s formula, published early by the adapter).
pub(crate) fn pass_starter_npcs(
    world: &mut World,
    opts: &GenOptions,
    spawn_x: i32,
    spawn_y: i32,
    rng: &mut super::Rng,
) {
    let flags = opts.flags;
    let micro = opts.micro_flags;
    let infected = micro.contains(MicroSeedFlags::WORLD_IS_INFECTED);
    let vampire = micro.contains(MicroSeedFlags::VAMPIRISM);
    let remix = flags.contains(SeedFlags::REMIX);
    let bees = flags.contains(SeedFlags::NOT_THE_BEES);
    let starve = flags.contains(SeedFlags::DONT_STARVE);
    let drunk = flags.contains(SeedFlags::DRUNK);
    let good = flags.contains(SeedFlags::FOR_THE_WORTHY);
    let skyblock = flags.contains(SeedFlags::SKYBLOCK);
    let anniversary = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    // `NPC.cs:81823-81828`: `getNewNPCName` draws once, then the
    // `TownNPCProfiles` branch calls `profile.RollVariation()` and
    // `profile.GetNameForVariant`. Every starter kind here has a profile; the
    // stacked/legacy/transformable profiles (`Profiles.cs:19-22`, `:83-86`,
    // `:139-142`) roll variation 0 without a draw, so their kept name is the
    // second word. The lone `VariantNPCProfile` starter is the white bunny
    // (656, `TownNPCProfiles.cs:146-148`): `RollVariation` burns `Next(6)`
    // (`Profiles.cs:214-217`) and `GetNameForVariant` draws the name from the
    // rolled category (`:219-222`), so it spends three words and the third is
    // the kept name.
    // `NPC.NewNPC`'s For-the-Worthy pre-draw (`NPC.cs:81731-81741`): every
    // spawn on a `Main.getGoodWorld` pass burns one `Main.rand.Next(3)` word
    // before `GiveTownUniqueDataToNPCsThatNeedIt` runs — so it rides the head
    // of the same per-spawn profile draw.
    let mut name_draw = |rng: &mut super::Rng| -> u32 {
        if good {
            let _ = rng.next_u32();
        }
        let _ = rng.next_u32();
        rng.next_u32()
    };
    let mut push = |world: &mut World, n: StarterNpc| world.gen_npcs.push(n);
    if anniversary {
        // `:19850-19887` — the first spawn at the adjusted floor, the kind
        // by the seed trio, the fixed name + the spawn-point home.
        let (ax, ay) = adjusted_floor_position(world, spawn_x, spawn_y, spawn_y);
        let (kind, name_key, variation) = if infected {
            (20u16, "Lilith", 1)
        } else if !remix {
            if !bees {
                (22, "GuideNames.Andrew", -1)
            } else {
                (228, "SkeletonMerchantNames.Victor", -1)
            }
        } else {
            (441, "GuideNames.Andrew", -1)
        };
        let name_roll = name_draw(rng);
        // `:19857-19860` / `:19869` — the saved flag rides the remix arms
        // only (the infected non-remix Dryad and the classic Guide do not
        // set it).
        if remix {
            world.saved_tax_collector = true;
        }
        push(
            world,
            StarterNpc {
                kind,
                x: (ax * 16) as f32,
                y: (ay * 16) as f32,
                // `:19871-19872` — the FIRST anniversary spawn homes at the
                // spawn point itself, not its adjusted position.
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: name_key,
                variation,
                name_roll,
                name_variation: -1,
            },
        );
        if !skyblock {
            // `:19891-19912` — the +2 companion: the Mechanic (Don't Starve,
            // non-remix) or the Steampunker.
            let (ax, ay) = adjusted_floor_position(world, spawn_x + 2, spawn_y, spawn_y);
            let (kind, name_key) = if starve && !remix {
                (124u16, "MechanicNames.Korrie")
            } else {
                (178, "SteampunkerNames.Whitney")
            };
            let name_roll = name_draw(rng);
            push(
                world,
                StarterNpc {
                    kind,
                    x: (ax * 16) as f32,
                    y: (ay * 16) as f32,
                    home_x: ax,
                    home_y: ay,
                    homeless: true,
                    direction: -1,
                    given_name_key: name_key,
                    variation: -1,
                    name_roll,
                    name_variation: -1,
                },
            );
            // `:19913-19936` — the −2 companion: the Merchant (17, Not the
            // Bees, non-remix; C# borrows the fixed GivenName key
            // `AnglerNames.Charles` for NPC 17) or the Princess.
            let (ax, ay) = adjusted_floor_position(world, spawn_x - 2, spawn_y, spawn_y);
            let (kind, name_key) = if bees && !remix {
                (17u16, "AnglerNames.Charles")
            } else {
                (663, "PrincessNames.Yorai")
            };
            let name_roll = name_draw(rng);
            if bees && !remix {
                // `NPC.unlockedMerchantSpawn = true` (`:19923`).
                world.unlocked_merchant_spawn = true;
            } else {
                world.unlocked_princess = true;
            }
            push(
                world,
                StarterNpc {
                    kind,
                    x: (ax * 16) as f32,
                    y: (ay * 16) as f32,
                    home_x: ax,
                    home_y: ay,
                    homeless: true,
                    direction: 1,
                    given_name_key: name_key,
                    variation: -1,
                    name_roll,
                    name_variation: -1,
                },
            );
            // `:19937-19959` — the +4 companion: the Painter (drunk) or the
            // Party Girl.
            let (ax, ay) = adjusted_floor_position(world, spawn_x + 4, spawn_y, spawn_y);
            let (kind, name_key) = if drunk {
                (227u16, "PainterNames.Jim")
            } else {
                (208, "PartyGirlNames.Amanda")
            };
            let name_roll = name_draw(rng);
            if !drunk {
                world.unlocked_party_girl = true;
            }
            push(
                world,
                StarterNpc {
                    kind,
                    x: (ax * 16) as f32,
                    y: (ay * 16) as f32,
                    home_x: ax,
                    home_y: ay,
                    homeless: true,
                    direction: -1,
                    given_name_key: name_key,
                    variation: -1,
                    name_roll,
                    name_variation: -1,
                },
            );
            // `:19960-19982` — the −4 pet: the rainbow slime (remix), the
            // purple slime (drunk) or the white bunny.
            let (ax, ay) = adjusted_floor_position(world, spawn_x - 4, spawn_y, spawn_y);
            let (kind, name_key, variation) = if remix {
                world.unlocked_slime_rainbow_spawn = true;
                (681u16, "SlimeNames_Rainbow.Slimestar", -1)
            } else if drunk {
                // `NPC.unlockedSlimePurpleSpawn` (`:19971`).
                world.unlocked_slime_purple_spawn = true;
                (680, "SlimeNames_Purple.Slimefors", -1)
            } else {
                // `NPC.boughtBunny = true` (`:19976`); the white bunny still
                // lands, and the pass pins `townNpcVariationIndex = 1` after
                // the spawn (`:19977`).
                world.bought_bunny = true;
                (656, "", 1)
            };
            // The bunny's `VariantNPCProfile` is the only starter profile
            // that draws its variation: the pair's second word is that
            // `Next(6)` (`Profiles.cs:214-217`), and the NEXT word is the
            // kept name from the rolled `BunnyNames_<variant>` category
            // (`:219-222`). The rolled variant index rides `name_variation`
            // so the App resolves the name from the right category; the
            // post-spawn `variation` stays the pinned 1.
            // The remix/drunk slimes use plain `LegacyNPCProfile`s and keep
            // the two-word pair.
            let (name_roll, name_variation) = if kind == 656 {
                let variation_roll = name_draw(rng);
                // `Next(6) = (int)(Sample() * 6)` (`UnifiedRandom.cs:63-66`,
                // `:135-142`): `Sample() = InternalSample * 4.656612875245797e-10`.
                let variant = (variation_roll as f64 * 4.656612875245797e-10 * 6.0) as i32;
                (rng.next_u32(), variant)
            } else {
                (name_draw(rng), -1)
            };
            push(
                world,
                StarterNpc {
                    kind,
                    x: (ax * 16) as f32,
                    y: (ay * 16) as f32,
                    home_x: ax,
                    home_y: ay,
                    homeless: true,
                    direction: 1,
                    given_name_key: name_key,
                    variation,
                    name_roll,
                    name_variation,
                },
            );
        }
    } else if infected {
        // `:19985-19997` — the Dryad, variation 1, at the spawn point.
        let name_roll = name_draw(rng);
        if remix {
            world.saved_tax_collector = true;
        }
        push(
            world,
            StarterNpc {
                kind: 20,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: 1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if vampire {
        // `:19998-20005` — the Beastiary Girl (633) at the spawn point.
        let name_roll = name_draw(rng);
        push(
            world,
            StarterNpc {
                kind: 633,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if remix {
        // `:20006-20014` — the Tax Collector, already saved.
        let name_roll = name_draw(rng);
        world.saved_tax_collector = true;
        push(
            world,
            StarterNpc {
                kind: 441,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if drunk && starve {
        // `:20015-20023` — the Mechanic, already saved.
        let name_roll = name_draw(rng);
        world.saved_mech = true;
        push(
            world,
            StarterNpc {
                kind: 124,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if bees && !starve {
        // `:20024-20032` — the Merchant (17); `NPC.unlockedMerchantSpawn =
        // true` (`:20031`).
        let name_roll = name_draw(rng);
        world.unlocked_merchant_spawn = true;
        push(
            world,
            StarterNpc {
                kind: 17,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if good {
        // `:20033-20041` — the Demolitionist; `NPC.unlockedDemolitionistSpawn`
        // (`:20040`).
        let name_roll = name_draw(rng);
        world.unlocked_demolitionist_spawn = true;
        push(
            world,
            StarterNpc {
                kind: 38,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else if drunk {
        // `:20042-20050` — the Party Girl, arrival unlocked.
        let name_roll = name_draw(rng);
        world.unlocked_party_girl = true;
        push(
            world,
            StarterNpc {
                kind: 208,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    } else {
        // `:20051-20058` — the classic Guide.
        let name_roll = name_draw(rng);
        push(
            world,
            StarterNpc {
                kind: 22,
                x: (spawn_x * 16) as f32,
                y: (spawn_y * 16) as f32,
                home_x: spawn_x,
                home_y: spawn_y,
                homeless: true,
                direction: 1,
                given_name_key: "",
                variation: -1,
                name_roll,
                name_variation: -1,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;
    use crate::worldgen::noise::Rng;

    /// A flat grass world: solid dirt from row `surface` down, air above.
    fn flat_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("sn".into(), width, height);
        for x in 0..width {
            for y in surface..height {
                let i = w.index(x, y);
                w.tiles[i].kind = if y == surface { 2 } else { 0 };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    fn opts(bits: u16) -> GenOptions {
        GenOptions {
            flags: SeedFlags::from(bits),
            ..Default::default()
        }
    }

    /// The classic arm (`WorldGen.cs:20051-20058`): one homeless Guide (22)
    /// at the spawn point, direction 1, home = the spawn tile, one name draw.
    #[test]
    fn the_classic_world_spawns_one_homeless_guide() {
        let mut w = flat_world(200, 200, 100);
        let mut rng = Rng::from_seed(7);
        pass_starter_npcs(&mut w, &opts(0), 100, 94, &mut rng);
        assert_eq!(w.gen_npcs.len(), 1);
        let n = &w.gen_npcs[0];
        assert_eq!(n.kind, 22);
        assert_eq!((n.x, n.y), (1600.0, 1504.0));
        assert_eq!((n.home_x, n.home_y), (100, 94));
        assert!(n.homeless, "starter spawns are homeless (A08-0171)");
        assert_eq!(n.direction, 1);
        // Exactly two name draws per NPC (the profile round-trip,
        // `NPC.cs:81823-81828`).
        let mut replay = Rng::from_seed(7);
        let _ = replay.next_u32();
        let _ = replay.next_u32();
        assert_eq!(rng.next_u32(), replay.next_u32());
    }

    /// The infected arm (`:19985-19997`): the Dryad (20), variation 1.
    #[test]
    fn the_infected_world_spawns_the_dryad() {
        let mut w = flat_world(200, 200, 100);
        let mut o = opts(0);
        o.micro_flags = MicroSeedFlags::from_sum(MicroSeedFlags::WORLD_IS_INFECTED);
        pass_starter_npcs(&mut w, &o, 100, 94, &mut Rng::from_seed(7));
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 20);
        assert_eq!(w.gen_npcs[0].variation, 1);
    }

    /// The remix arm (`:20006-20014`): the Tax Collector (441), saved flag.
    #[test]
    fn the_remix_world_spawns_the_saved_tax_collector() {
        let mut w = flat_world(200, 200, 100);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::REMIX),
            100,
            94,
            &mut Rng::from_seed(7),
        );
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 441);
        assert!(w.saved_tax_collector);
    }

    /// The drunk arm (`:20042-20050`): the Party Girl (208), arrival unlocked.
    #[test]
    fn the_drunk_world_spawns_the_party_girl() {
        let mut w = flat_world(200, 200, 100);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::DRUNK),
            100,
            94,
            &mut Rng::from_seed(7),
        );
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 208);
        assert!(w.unlocked_party_girl);
    }

    /// The anniversary arm (`:19850-19982`): five spawns on a classic
    /// anniversary world — Guide Andrew (home = the spawn point itself),
    /// Steampunker Whitney (+2), Princess Yorai (−2), Party Girl Amanda (+4),
    /// the variation-1 white bunny (−4). Eleven name-draw words.
    #[test]
    fn the_anniversary_world_spawns_the_party_of_five() {
        let mut w = flat_world(400, 200, 100);
        let mut rng = Rng::from_seed(7);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::TENTH_ANNIVERSARY),
            200,
            94,
            &mut rng,
        );
        let kinds: Vec<u16> = w.gen_npcs.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, vec![22, 178, 663, 208, 656]);
        assert_eq!(w.gen_npcs[0].given_name_key, "GuideNames.Andrew");
        // The FIRST spawn homes at the spawn point (`:19871-19872`), the
        // companions at their adjusted floor positions.
        assert_eq!((w.gen_npcs[0].home_x, w.gen_npcs[0].home_y), (200, 94));
        assert_eq!(w.gen_npcs[1].given_name_key, "SteampunkerNames.Whitney");
        assert_eq!(w.gen_npcs[1].direction, -1);
        assert_eq!(w.gen_npcs[2].given_name_key, "PrincessNames.Yorai");
        assert!(w.unlocked_princess);
        assert_eq!(w.gen_npcs[3].given_name_key, "PartyGirlNames.Amanda");
        assert!(w.unlocked_party_girl);
        assert_eq!(w.gen_npcs[4].variation, 1);
        // The adjusted floor: the flat world's grass row 100 is the floor;
        // the scan's 3x3 box sits at rows 97..99 and the bottom-centre
        // anchor (`num2 + 2`) lands on row 99 — the last air row.
        for n in &w.gen_npcs[1..] {
            assert_eq!(n.home_y, 99, "the floor anchor sits above the grass row");
        }
        // Eleven name draws consumed: the four legacy/variant-0 profiles
        // spend the pair (first + kept, 8 words), and the white bunny 656 is
        // a `VariantNPCProfile` — its second word is `Next(6)` for the
        // variation and the third is the kept name (`Profiles.cs:214-222`).
        let mut replay = Rng::from_seed(7);
        for _ in 0..11 {
            let _ = replay.next_u32();
        }
        assert_eq!(rng.next_u32(), replay.next_u32());
    }

    /// The anniversary skyblock arm (`:19888`): only the first spawn lands.
    #[test]
    fn the_anniversary_skyblock_spawns_only_the_first() {
        let mut w = flat_world(400, 200, 100);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::TENTH_ANNIVERSARY | SeedFlags::SKYBLOCK),
            200,
            94,
            &mut Rng::from_seed(7),
        );
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 22);
    }

    /// The drunk+starve arm (`:20015-20023`): the saved Mechanic (124).
    #[test]
    fn the_drunk_starve_world_spawns_the_saved_mechanic() {
        let mut w = flat_world(200, 200, 100);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::DRUNK | SeedFlags::DONT_STARVE),
            100,
            94,
            &mut Rng::from_seed(7),
        );
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 124);
        assert!(w.saved_mech);
    }

    /// The not-the-bees arm (`:20024-20032`): the Merchant (17),
    /// `NPC.unlockedMerchantSpawn = true`.
    #[test]
    fn the_bees_world_spawns_the_merchant() {
        let mut w = flat_world(200, 200, 100);
        pass_starter_npcs(
            &mut w,
            &opts(SeedFlags::NOT_THE_BEES),
            100,
            94,
            &mut Rng::from_seed(7),
        );
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 17);
        assert!(w.unlocked_merchant_spawn);
    }

    /// The for-the-worthy arm (`:20033-20041`): the Demolitionist (38).
    #[test]
    fn the_good_world_spawns_the_demolitionist() {
        let mut w = flat_world(200, 200, 100);
        let mut rng = Rng::from_seed(7);
        pass_starter_npcs(&mut w, &opts(SeedFlags::FOR_THE_WORTHY), 100, 94, &mut rng);
        assert_eq!(w.gen_npcs.len(), 1);
        assert_eq!(w.gen_npcs[0].kind, 38);
        // Three words: `NPC.NewNPC`'s FTW `Main.rand.Next(3)` pre-draw
        // (`NPC.cs:81731-81741`) ahead of the profile pair.
        let mut replay = Rng::from_seed(7);
        for _ in 0..3 {
            let _ = replay.next_u32();
        }
        assert_eq!(rng.next_u32(), replay.next_u32());
    }
}
