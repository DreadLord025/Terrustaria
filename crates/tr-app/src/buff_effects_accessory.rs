//! S1-E-7 wave C — the accessory/set-bonus buff-effect block of
//! `Player.UpdateBuffs` (`Player.cs:11052-11480`) plus the weapon-imbuement
//! arms (`Player.cs:12088-12119`).
//!
//! Disjoint from waves A (`:9875-10048`) and B (`:10049-10300`), which edit
//! the `player.rs` `UpdateBuffs` match: this module owns the arms whose C#
//! `else if` heads start in `11052..11480` and are NOT the summon keep-alive
//! arms already ported by `player.rs::SUMMON_BUFF_ARMS` (`:10483-10972`),
//! plus the flask/imbue arms. The dispatch hook runs at the existing
//! post-tick `UpdateBuffs` seam in `world_sim/player.rs` (right after
//! `update_summon_buff_arms`), so no line of the `player.rs` effect region
//! is touched.
//!
//! Boundary notes (recorded in ANALYSIS):
//! - Titan (108, `:10239`), Panic (63, `:10205`) and Flipper (109, `:10243`)
//!   are accessory-granted but their arms sit in wave B's line range; they
//!   are left to wave B so the effects are not applied twice.
//! - The summon keep-alives inside the block (`:10875-11051`) already landed
//!   with the summon-arms table; this loop leaves those slots alone.
//! - Sunflower (146, `:11074-11079`): the movement half lives in the
//!   `buff_frame_wiring.rs` slot loop (so the multiply sees a lower-slot 192
//!   moveSpeed add); this module adds only the `sunflower = true` flag half so
//!   the two halves together are 1:1.
//! - Torch God's Favor (376, `Player.cs:11070-11073` → `TorchGodsFlavor`
//!   `:40582-40631`): ported — the `Next(10)` gate, the owned-1084 early-out,
//!   the 1000-iteration `Next(minValue, num+1)`/`Next(minValue2, num2+1)` scan
//!   over the `NPC.sWidth`/`sHeight` box (biome-torch + dungeon-wall gate) and
//!   the two `Next(400, 401)` draws before the 1084 spawn (`torch_gods_flavor`).
//! - A01-0031 — Torch God's Favor (376) and Rabid / Feral Bite (148) run in
//!   `update_accessory_buff_arms_pre` BEFORE the frame wiring: the rabid roll's
//!   fresh debuff must be in the bar when the wiring's slot walk reaches its
//!   slot, and the `+0.2` adds run at the 148 slot of that walk.
//! - The C# `petFlag*`/light-pet bools map onto `Player::pet_flags`, indexed
//!   by the PET PROJECTILE id (the C# flags are per-pet, and buff 341 sets
//!   two of them — the King Slime and Queen Slime pet flags shared with
//!   buffs 284/317). `ResetEffects` clears them (`Player.cs:18586-18588`,
//!   `:18636-18691`);
//!   the port clears in `ResetEffects` (`world_sim/player.rs`) so it
//!   precedes the wiring pass's late-pet grants — that is why this pass
//!   must not clear them.

use glam::Vec2;
use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use crate::projectile::ProjectilePool;
use tr_core::loot::DropRng;

/// The `BuffHandle_SpawnPetIfNeededAndSetTime` rows
/// (`Player.cs:11108-11328`, `:11272-11276`): `(buff id, pet projectile)`.
/// Verbatim order of the C# chain; buff 341 is special-cased (two pets).
pub(crate) const PET_BUFF_ARMS: &[(i32, u16)] = &[
    (191, 653), // :11110 companionCube
    (202, 701), // :11114 petFlagDD2Dragon
    (217, 764), // :11118 petFlagUpbeatStar
    (219, 774), // :11122 petFlagBabyShark
    (258, 815), // :11126 petFlagLilHarpy
    (259, 816), // :11130 petFlagFennecFox
    (260, 817), // :11134 petFlagGlitteryButterfly
    (261, 821), // :11138 petFlagBabyImp
    (262, 825), // :11142 petFlagBabyRedPanda
    (264, 854), // :11146 petFlagPlantero
    (266, 858), // :11150 petFlagDynamiteKitten
    (267, 859), // :11154 petFlagBabyWerewolf
    (268, 860), // :11158 petFlagShadowMimic
    (274, 875), // :11162 petFlagVoltBunny
    (284, 881), // :11166 petFlagKingSlimePet
    (285, 882), // :11170 petFlagEyeOfCthulhuPet
    (286, 883), // :11174 petFlagEaterOfWorldsPet
    (287, 884), // :11178 petFlagBrainOfCthulhuPet
    (288, 885), // :11182 petFlagSkeletronPet
    (289, 886), // :11186 petFlagQueenBeePet
    (290, 887), // :11190 petFlagDestroyerPet
    (291, 888), // :11194 petFlagTwinsPet
    (292, 889), // :11198 petFlagSkeletronPrimePet
    (293, 890), // :11202 petFlagPlanteraPet
    (294, 891), // :11206 petFlagGolemPet
    (295, 892), // :11210 petFlagDukeFishronPet
    (296, 893), // :11214 petFlagLunaticCultistPet
    (297, 894), // :11218 petFlagMoonLordPet
    (298, 895), // :11222 petFlagFairyQueenPet
    (299, 896), // :11226 petFlagPumpkingPet
    (300, 897), // :11230 petFlagEverscreamPet
    (301, 898), // :11234 petFlagIceQueenPet
    (302, 899), // :11238 petFlagMartianPet
    (303, 900), // :11242 petFlagDD2OgrePet
    (304, 901), // :11246 petFlagDD2BetsyPet
    (317, 934), // :11250 petFlagQueenSlimePet
    (327, 956), // :11254 petFlagBerniePet
    (328, 957), // :11258 petFlagGlommerPet
    (329, 958), // :11262 petFlagDeerclopsPet
    (330, 959), // :11266 petFlagPigPet
    (331, 960), // :11270 petFlagChesterPet
    // 341 (:11272) — the dual King+Queen Slime pet arm, special-cased below.
    (345, 994),  // :11279 petFlagJunimoPet
    (349, 998),  // :11283 petFlagBlueChickenPet
    (351, 1003), // :11287 petFlagSpiffo
    (352, 1004), // :11291 petFlagCaveling
    (354, 1018), // :11295 petFlagDirtiestBlock
    (373, 1056), // :11299 petFlagBoulderPet
    (382, 1090), // :11303 petFlagRainbowBoulderPet
    (356, 1027), // :11307 petFlagDeadCellsSwarmBiter
    (371, 1046), // :11311 petFlagPufferfish
    (372, 1050), // :11315 petFlagAxeFairyPet
    (200, 703),  // :11319 petFlagDD2Gato
    (201, 702),  // :11323 petFlagDD2Ghost
    (218, 765),  // :11327 petFlagSugarGlider
];

/// The weapon-imbuement (flask) arms (`Player.cs:12088-12119`):
/// `(buff id, meleeEnchant value)`. The on-hit consumers ARE ported:
/// `Player.StatusToNPC` (`:6493-6523`) → `melee_on_hit::status_to_npc_flags`
/// (wired at `world_sim/editing.rs:14438`), and the use-lane ladder
/// (`:45394-45480`) → `player_dust_use`/`player_gore_d`. The remaining gap
/// is the 289 confetti spawn (`:44918-44921`).
const IMBUE_ARMS: &[(i32, u8)] = &[
    (71, 1), // :12088 WeaponImbueVenom
    (73, 2), // :12092 WeaponImbueCursedFlames
    (74, 3), // :12096 WeaponImbueFire
    (75, 4), // :12100 WeaponImbueGold
    (76, 5), // :12104 WeaponImbueIchor
    (77, 6), // :12108 WeaponImbueNanites
    (78, 7), // :12112 WeaponImbueConfetti
    (79, 8), // :12116 WeaponImbuePoison
];

/// The pet kinds' `Projectile.SetDefaults` slice (c0493): `(kind, width,
/// height)`. Every arm is the same shape — aiStyle 26, netImportant,
/// friendly, `penetrate = -1`, `timeLeft *= 5` (3600 to 18000) and the
/// stock `tileCollide = true` (`Projectile.cs:790`). A04-0027: all 26 now
/// have `proj_data` rows with aiStyle 26 (`data.rs:8489-8598`), so the
/// spawn path takes the rowed `proj_data` branch; this table is the
/// fallback slice.
pub(crate) const PET_ROW_DEFAULTS: &[(u16, f32, f32)] = &[
    (111, 18.0, 18.0),  // `Projectile.cs:2023-2032` Bunny
    (112, 18.0, 18.0),  // `:2033-2042` Penguin
    (334, 28.0, 28.0),  // `:4302-4311` Puppy
    (353, 18.0, 28.0),  // `:4464-4473` Baby Grinch
    (765, 18.0, 18.0),  // `:7923-7932` Sugar Glider (buff 218)
    (816, 26.0, 32.0),  // `:8023-8032` Fennec Fox
    (821, 20.0, 36.0),  // `:8080-8089` Baby Imp
    (825, 26.0, 32.0),  // `:8095-8104` Baby Red Panda
    (854, 26.0, 32.0),  // `:8237-8246` Plantero
    (858, 26.0, 20.0),  // `:8287-8296` Dynamite Kitten
    (859, 20.0, 32.0),  // `:8297-8306` Baby Werewolf
    (860, 20.0, 20.0),  // `:8307-8316` Shadow Mimic
    (875, 20.0, 20.0),  // `:8444-8453` Volt Bunny
    (884, 20.0, 20.0),  // `:8537-8546` Brain of Cthulhu pet (884-886)
    (890, 20.0, 20.0),  // `:8572-8581` Plantera pet (889-892)
    (891, 20.0, 20.0),  // same range block, Golem pet
    (897, 20.0, 20.0),  // `:8617-8626` Everscream pet
    (899, 20.0, 20.0),  // `:8640-8649` Martian pet (899-901)
    (900, 20.0, 20.0),  // same range block, DD2 Ogre pet
    (958, 20.0, 20.0),  // `:9101-9110` Deerclops pet
    (959, 20.0, 20.0),  // `:9111-9120` Pig pet
    (960, 20.0, 20.0),  // `:9121-9130` Chester
    (998, 20.0, 20.0),  // `:9555-9564` Blue Chicken
    (1003, 26.0, 26.0), // `:9592-9601` Spiffo
    (1004, 26.0, 26.0), // `:9602-9611` Caveling
    (1027, 26.0, 26.0), // `:9779-9788` Dead Cells Swarm Biter
];

/// `Player.BuffHandle_SpawnPetIfNeededAndSetTime` +
/// `BuffHandle_SpawnPetIfNeeded` (`Player.cs:12303-12334`): pin the slot at
/// `buffTimeToGive` (18000 for every caller in this block), set the pet flag,
/// and spawn the pet at the player's center when none is owned. The buff-341
/// center offset (`:12318-12329`) shifts ±10 px along `direction`: the Queen
/// Slime pet (934) to the facing side, the King Slime pet (881) against it.
fn spawn_pet_if_needed(p: &mut Player, pool: &mut ProjectilePool, j: usize, proj: u16) {
    p.buffs.buff_time[j] = 18000;
    p.pet_flags[usize::from(proj)] = true;
    if p.owned_projectile_counts[usize::from(proj)] > 0 {
        return;
    }
    // `base.whoAmI == Main.myPlayer` always holds in the single-player port.
    // The anchor is the LIVE hitbox centre (`Player.cs:11091` →
    // `Entity.cs:50-55`, `position + width/2, + height/2`): mounts resize
    // `WIDTH`/`HEIGHT`, so the constants are wrong here.
    let (mut cx, cy) = p.center();
    if p.buffs.buff_type[j] == 341 {
        let off = 10.0 * p.facing as f32;
        if proj == 934 {
            cx += off;
        } else {
            cx -= off;
        }
    }
    // `Projectile.NewProjectile(source, center.X, center.Y, 0f, 0f, proj,
    // 0, 0f, whoAmI)` — damage 0, knockback 0, no ai payload. Every rowed
    // kind (the aiStyle-11 light pets and the aiStyle-124 pets 895/898/957
    // among them) spawns through the SetDefaults-carrying seam, which
    // centres the box on the spawn point (`Projectile.cs:10943-10944`).
    if let Some(d) = crate::projectile::proj_data(proj) {
        pool.spawn_with_data_ai_owned(
            proj,
            0,
            cx - d.w * 0.5,
            cy - d.h * 0.5,
            0.0,
            0.0,
            0,
            0.0,
            0.0,
            0.0,
        );
        return;
    }
    // The 26 rowless pet kinds: apply the SetDefaults slice locally so the
    // NewProjectile-equivalent slot carries the C# box, lifetime, penetrate
    // and flags and is centred on the spawn point (`Projectile.cs:10942-
    // 10944`) instead of the bare 6x6 default (`c0493`).
    if let Some(slot) = pool.spawn(
        proj,
        0,
        Vec2::new(cx, cy),
        Vec2::ZERO,
        0,
        0.0,
        false,
    ) {
        if let Some(&(_, w, h)) = PET_ROW_DEFAULTS.iter().find(|&&(k, _, _)| k == proj) {
            let s = &mut pool.slots_mut()[slot];
            s.w = w;
            s.h = h;
            s.pos = Vec2::new(cx - w * 0.5, cy - h * 0.5);
            s.time_left = crate::projectile::TIME_LEFT_DEFAULT * 5;
            s.max_penetrate = -1;
            s.penetrate = -1;
            s.net_important = true;
            s.friendly = true;
            s.tile_collide = true;
        }
    }
}

/// The six Feral Bite debuff arms (`Player.cs:11798-11810` Darkness/Cursed,
/// `:10108-10119` Confused/Slow/Silenced, `:11986-11992` Weak), mirroring the
/// inline `UpdateBuffs` match. A01-0031 — applied by the frame wiring's slot
/// walk when it reaches the fresh slot the rabid arm's `AddBuff` placed AFTER
/// the rabid slot, so the arm lands AT that slot in the C# `for j` order
/// (`Player.cs:9940-9949`). Weak's `moveSpeed -= 0.1` (`:11991`) rides the
/// wiring's own slot match (`buff_frame_wiring.rs`), so it is not repeated.
pub(crate) fn feral_bite_debuff_stats(p: &mut Player, id: i32) {
    match id {
        22 => p.blind = true, // `:11798-11801` Darkness
        23 => {
            // `:11806-11810` Cursed
            p.no_items = true;
            p.cursed = true;
        }
        31 => p.confused = true, // `:10108-10111` Confused
        32 => p.slow = true,     // `:10112-10115` Slow
        33 => {
            // `:11986-11992` Weak (4 flat subtractions, no C# counter; the
            // `moveSpeed -= 0.1f` half runs at this slot in the wiring).
            p.melee_damage -= 0.051;
            p.melee_speed_bonus -= 0.051;
            p.stat_defense -= 4;
        }
        35 => p.silence = true, // `:10116-10119` Silenced
        _ => {}
    }
}

/// A01-0031 — the Rabid / Feral Bite (148) arm of `UpdateBuffs`
/// (`Player.cs:11396-11429`): the `rabid` flag, the 1/1200 random-debuff roll
/// and the `AddBuff` it makes. Runs in the pre-wiring pass AT the rabid slot
/// `j`; the four `+0.2` class damage adds (`:11425-11428`) run in the frame
/// wiring's slot loop at the same slot, which then reaches the fresh debuff's
/// slot `k > j` in the same pass (`:9940-9949`). A debuff placed in an earlier
/// hole (`k < j`) was already passed by the C# loop: no tick, no arm.
fn feral_bite_rabid_arm(p: &mut Player, j: usize, rng: &mut dyn DropRng) {
    p.rabid = true;
    // RNG order mirrored exactly: `Main.rand.Next(1200)`, then
    // ONLY on a hit `Next(6)` and `Next(60, 100)`
    // (`Player.cs:11399-11402`). The stream is the caller's
    // `UpdatePlayers` stage stream (S1-A-10).
    if rng.next_range(0, 1200) != 0 {
        return;
    }
    let which = rng.next_range(0, 6);
    let num18 = rng.next_range(60, 100) as f32 * 0.01;
    let (id, mult) = match which {
        0 => (22, 3.0f32), // :11406 Darkness
        1 => (23, 0.75),   // :11409 Cursed
        2 => (31, 1.5),    // :11412 Confused
        3 => (32, 3.5),    // :11415 Slow
        4 => (33, 5.0),    // :11418 Weak
        _ => (35, 1.0),    // :11421 Silenced
    };
    // `(int)(60f * num18 * mult)` — f32 product, truncating;
    // the decimal literals are f32 like the C# (`0.75f` etc).
    let time = (60.0f32 * num18 * mult) as i32;
    // c0495 — the C# rabid arm runs INSIDE the `for j` slot loop
    // (`Player.cs:9940-9949`). `AddBuff` (`:11396-11424`) places the debuff
    // in a later slot (`k > j`), and the same loop reaches it this tick:
    // `buffTime[j]--` (`:9946-9949`) and its effect arm (`:10108-10119` /
    // `:11798-11810` / `:11986-11992`) both run. The port's timer head
    // (`buffs.rs::update_buffs_tick`) already ran, so replay the owed tick
    // here and mark the fresh slot for the wiring's slot walk (its arm runs
    // there). A debuff placed in an earlier hole (`k < j`) was already passed
    // by the C# loop and stays untouched.
    // c4342 — an EXISTING Weak slot at k > j already had its arm applied by
    // the port's inline pass (before the wiring), while the C# forward
    // `for j` loop adds the rabid `+0.2f` at slot j FIRST and only then
    // reaches slot k's Weak arm (`:11425-11428` then `:11986-11992`).
    // Restore the inline `-0.051` now so the wiring's 148 slot re-applies it
    // after the four `+0.2` adds (C#'s `(x + 0.2) - 0.051`).
    let previous = p
        .buffs
        .buff_type
        .iter()
        .position(|&t| t == id)
        .map(|k| (k, p.buffs.buff_time[k]));
    p.buffs.add_buff(id, time);
    if let Some(k) = p.buffs.buff_type.iter().position(|&t| t == id) {
        if k > j {
            match previous {
                Some((pk, before)) if pk == k => {
                    // Existing slot: the early timer head already applied
                    // the loop's one tick. `AddBuff_TryUpdatingExistingBuffTime`
                    // (`Player.cs:5414`) only writes when the timer is
                    // below the granted time; the raise still owes the
                    // `:9948` decrement.
                    if p.buffs.buff_time[k] > before {
                        p.buffs.buff_time[k] -= 1; // `:9948`
                    }
                    // Its arm already ran in the inline pass; restore the
                    // melee_damage delta for the wiring's 148 slot (c4342).
                    // A01-0032 — `update_buff_frame` resets the inline-owned
                    // float fields to base and replays this Weak at its own
                    // slot k, so this restore is wiped there and the marker
                    // is only cleared.
                    if id == 33 {
                        p.melee_damage += 0.051;
                        p.feral_reapply_weak = true;
                    }
                }
                None => {
                    // Fresh slot: the loop decrements it and runs its arm on
                    // the grant tick — at slot k (the wiring's marker).
                    p.buffs.buff_time[k] -= 1; // `:9948`
                    p.feral_fresh_debuff = Some(id);
                }
                _ => {}
            }
        } else if previous.is_none() {
            // A01-0032 — a FRESH debuff dropped into an earlier hole (`k < j`):
            // the C# `for j` loop has already passed that slot, so it takes no
            // tick and no arm. The negative marker tells the wiring's slot
            // walk to leave the slot alone (Weak's inline float replay must
            // not treat it as an existing inline-applied buff).
            p.feral_fresh_debuff = Some(-id);
        }
    }
}

/// A01-0031 — the RNG-bearing accessory arms of the `UpdateBuffs` chain, run
/// BEFORE the frame wiring so their bar writes are visible to the wiring's
/// slot walk (C# runs one `for j` loop, `Player.cs:9940-12143`):
/// - Torch God's Favor (376, `Player.cs:11070-11073` → `TorchGodsFlavor`
///   `:40582-40631`): the `Next(10)` gate, the owned-1084 early-out, the
///   1000-iteration `Next(minValue, num+1)`/`Next(minValue2, num2+1)` scan
///   over the `NPC.sWidth`/`sHeight` box (biome-torch + dungeon-wall gate) and
///   the two `Next(400, 401)` draws before the 1084 spawn (`torch_gods_flavor`).
/// - Rabid / Feral Bite (148, `:11396-11429`): the flag, the 1/1200 roll and
///   its `AddBuff` (`feral_bite_rabid_arm`); the four `+0.2` damage adds run
///   at the 148 slot of the frame wiring (`:11425-11428`), which also reaches
///   the fresh debuff's slot `k > j` in the same pass.
/// Both draw from the caller's stream in slot order (376 before 148 when it
/// sits at a lower slot), matching the C# single loop.
pub fn update_accessory_buff_arms_pre(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &tr_core::World,
    rng: &mut dyn DropRng,
) {
    // `ResetEffects`' `rabid = false` (`Player.cs:18587`); the 148 arm below
    // re-sets it. (gross/tongued/sunflower/meleeEnchant/magicLantern clear in
    // the post-wiring pass beside their setters.)
    p.rabid = false;
    for j in 0..crate::buffs::MAX_BUFFS {
        let buff = p.buffs.buff_type[j];
        // A01-0030 — the entry `DelBuff` compacted into the deleted Wet (103)
        // slot is skipped by the C# `DelBuff(j); continue;` + `j++` walk.
        if p.wet_del_skips(j, buff) {
            continue;
        }
        // Same guard as the other arm passes: a slot dead at entry was marked
        // -1 by `update_buffs_tick`; the 1 -> 0 expiry tick still runs.
        if buff <= 0 || p.buffs.buff_time[j] < 0 {
            continue;
        }
        match buff {
            // `Player.cs:11070-11073` — Torch God's Favor (376):
            // `TorchGodsFlavor` (`:40582-40631`). The `Next(10)` gate is the
            // arm's first draw; a 0 (1/10) opens the 1000-iteration torch scan.
            376 => {
                if rng.next_max(10) == 0 {
                    torch_gods_flavor(p, pool, world, rng);
                }
            }
            // `Player.cs:11396-11429` — Rabid / Feral Bite (148).
            148 => feral_bite_rabid_arm(p, j, rng),
            _ => {}
        }
    }
}

/// The wave-C dispatch: one slot-ordered pass over the buff bar with the C#
/// `DelBuff(j); j--` rescan (`Player.cs:11061-11062`), covering the arms whose
/// C# heads start in `11052..11480` (minus the already-ported summon
/// keep-alives, and minus Torch God's Favor 376 and Rabid 148 which run in
/// [`update_accessory_buff_arms_pre`] BEFORE the frame wiring — A01-0031)
/// plus the imbue arms. Runs at the `world_sim/player.rs` post-tick seam
/// after `update_buff_frame`; the per-tick flag clears stand in for the
/// `ResetEffects` lines cited per flag.
pub fn update_accessory_buff_arms(
    p: &mut Player,
    pool: &mut ProjectilePool,
    npcs: &[Npc],
    _world: &tr_core::World,
    _rng: &mut dyn DropRng,
) {
    // `ResetEffects` clears (`Player.cs:18808` gross, `:18809` tongued,
    // `:18859` meleeEnchant, `:18588` sunflower beside them; `:18587` rabid is
    // cleared in the pre-wiring pass, where the 148 arm re-sets it).
    // The seam runs after `ResetEffects` and before any consumer, so clearing
    // here is equivalent. `pet_flags` is NOT cleared here: its `ResetEffects`
    // clear (`world_sim/player.rs`) must precede the wiring pass's late-pet
    // grants (`buff_frame_wiring.rs`, `:11481-12119`); clearing after them
    // would wipe every status pet (`Player.cs:11481-12119`).
    p.gross = false;
    p.tongued = false;
    p.sunflower = false;
    p.melee_enchant = 0;
    // W4-d9 wiring — `ResetEffects`' `magicLantern = false` (`Player.cs:
    // 18586`): the dedicated lantern bool clears per tick, the 152 arm
    // below re-sets it while the buff stands (the aiStyle-90 keep-alive
    // reads it, `Projectile.cs:32393-32396`).
    p.magic_lantern = false;

    // `Main.wofNPCIndex >= 0 && npc.active && type == 113`
    // (`Player.cs:11054`): the port's live-WoF scan (hp > 0 is the port's
    // `active` stand-in, `world_sim/npcs.rs:193`).
    let wof_alive = npcs
        .iter()
        .any(|n| n.hp > 0 && n.kind == NpcKind::WallOfFlesh);

    let mut j = 0usize;
    while j < crate::buffs::MAX_BUFFS {
        let buff = p.buffs.buff_type[j];
        // A01-0030 — the entry `DelBuff` compacted into the deleted Wet (103)
        // slot is skipped by the C# `DelBuff(j); continue;` + `j++` walk
        // (`Player.cs:11819-11820`); the whole effect chain is one loop there,
        // so the accessory arms skip it too (match slot AND buff type).
        if p.wet_del_skips(j, buff) {
            j += 1;
            continue;
        }
        // The C# chain guard (`Player.cs:9942`) tests `buffTime[j] <= 0` BEFORE
        // the `buffTime[j]--` (`:9948`); the port decrements in
        // `buffs::update_buffs_tick` first, so a slot that reached 0 THIS tick
        // must still run its arm (it may re-pin, e.g. 38/152). Only a genuinely
        // negative slot is expired here — mirroring
        // `buff_frame_wiring.rs:287`.
        if buff <= 0 || p.buffs.buff_time[j] < 0 {
            j += 1;
            continue;
        }
        let mut deleted = false;
        match buff {
            // `Player.cs:11052-11064` — Horrified (37): lives only while the
            // Wall of Flesh is alive; pinned at 10 ticks, else deleted.
            37 => {
                if wof_alive {
                    p.gross = true;
                    p.buffs.buff_time[j] = 10;
                } else {
                    p.buffs.del_buff(j);
                    deleted = true;
                }
            }
            // `Player.cs:11065-11069` — Tongued (38): pinned at 10 ticks.
            38 => {
                p.buffs.buff_time[j] = 10;
                p.tongued = true;
            }
            // `Player.cs:11074-11079` — Sunflower (146): the flag half only;
            // the `moveSpeed += 0.1; *= 1.1` half runs in the
            // `buff_frame_wiring.rs` slot loop — do NOT re-apply it here.
            146 => p.sunflower = true,
            // `Player.cs:11080-11093` — Shadow Orb light pet (19 → proj 18).
            19 => spawn_pet_if_needed(p, pool, j, 18),
            // `Player.cs:11094-11107` — Crimson Heart (155 → proj 500).
            155 => spawn_pet_if_needed(p, pool, j, 500),
            // `Player.cs:11329-11342` — Suspicious Looking Tentacle
            // (190 → proj 650).
            190 => spawn_pet_if_needed(p, pool, j, 650),
            // `Player.cs:11343-11381` — the fairies (27/101/102): the pet is
            // 72/86/87 by buff, but the full Red's armor set
            // (`head == 45 && body == 26 && legs == 25`, the texture ids)
            // forces the blue fairy. The C# reads the DISPLAYED trio set by
            // `PlayerFrame` (`Player.cs:36103-36105`): the effective social
            // slot (10..12) when its `head/body/legSlot >= 0`, else the
            // functional slot (0..2) — not the functional column directly.
            27 | 101 | 102 => {
                p.buffs.buff_time[j] = 18000;
                let mut proj: u16 = match buff {
                    101 => 86,
                    102 => 87,
                    _ => 72,
                };
                let slot_id = |kind: u16, f: fn(&crate::itemdata::ItemDef) -> i16| {
                    crate::registry::get(kind).map_or(-1, f)
                };
                let shown = |social: usize, functional: usize, f: fn(&crate::itemdata::ItemDef) -> i16| {
                    let s = slot_id(p.equipped[social], f);
                    if s >= 0 {
                        s
                    } else {
                        slot_id(p.equipped[functional], f)
                    }
                };
                let mut head = shown(10, 0, |d| d.head_slot);
                let mut body = shown(11, 1, |d| d.body_slot);
                let mut legs = shown(12, 2, |d| d.leg_slot);
                // c4347 — `PlayerFrame` (`Player.cs:36233-36270`) overwrites
                // the displayed trio AFTER the `:36103-36105` pick and the
                // `SetMatch` pass: werewolf (38/21/20) then merman (39/22/21,
                // the later block wins). `UpdateBuffs` (`:11357`) reads the
                // rewritten fields, so the Red's set check fails in either
                // form.
                if (p.were_wolf || p.force_werewolf) && !p.hide_wolf {
                    head = 38;
                    body = 21;
                    legs = 20;
                }
                if (p.merman || p.force_merman) && !p.hide_merman {
                    head = 39;
                    body = 22;
                    legs = 21;
                }
                // `Player.cs:36310-36316` — an `OverrideHelmet` face item drops
                // the head (`head = -1`) after those look overrides.
                if head > 0
                    && p.face > 0
                    && (head != 287 || p.face != 23)
                    && crate::id_tables::FACE_OVERRIDE_HELMET.contains(&(p.face as i32))
                {
                    head = -1;
                }
                if head == 45 && body == 26 && legs == 25 {
                    proj = 72;
                }
                // The fairy bools (`blueFairy`/`redFairy`/`greenFairy`,
                // `:11286-11297`) key on the pet projectile like the rest.
                p.pet_flags[usize::from(proj)] = true;
                if p.owned_projectile_counts[usize::from(proj)] == 0 {
                    // The live hitbox centre (`Player.cs:11091`).
                    let (cx, cy) = p.center();
                    // W4-d2 — the fairies carry aiStyle-11 rows now: the
                    // data-carrying spawn applies SetDefaults and centres
                    // the box (`Projectile.cs:10943-10944`).
                    let d = crate::projectile::proj_data(proj).expect("the fairy row");
                    pool.spawn_with_data_ai_owned(
                        proj,
                        0,
                        cx - d.w * 0.5,
                        cy - d.h * 0.5,
                        0.0,
                        0.0,
                        0,
                        0.0,
                        0.0,
                        0.0,
                    );
                }
            }
            // `Player.cs:11307-11320` — Bunny pet (40 → proj 111).
            40 => spawn_pet_if_needed(p, pool, j, 111),
            // A01-0031 — Rabid / Feral Bite (148) moved to the pre-wiring pass
            // (`feral_bite_rabid_arm`): its +0.2 adds and the fresh debuff's
            // arm run in the frame wiring's slot loop at their C# slots.
            // `Player.cs:11430-11443` — Penguin pet (41 → proj 112).
            41 => spawn_pet_if_needed(p, pool, j, 112),
            // `Player.cs:11444-11452` — Magic Lantern (152 → proj 492).
            // W4-d9 wiring: the arm sets the DEDICATED `magicLantern` bool
            // (`:11447`), NOT the generic pet flag — the aiStyle-90 arm's
            // keep-alive reads it (`Projectile.cs:32393-32396`). The spawn
            // rides the data-carrying seam (the 492 row landed with W4-d9,
            // so the pool's `proj_data` dispatch runs the lantern AI — the
            // rowless `pool.spawn` the shared handler uses would leave the
            // slot inert). `NewProjectile` centres the box on the player's
            // centre (`:11450`, `Projectile.cs:10943-10944`); the port's
            // spawn seam takes the top-left, so the half-box subtracts.
            152 => {
                p.buffs.buff_time[j] = 18000;
                p.magic_lantern = true;
                if p.owned_projectile_counts[492] == 0 {
                    let (cx, cy) = p.center();
                    let _ = pool.spawn_with_data_ai_owned(
                        492,
                        0,
                        cx - 9.0,
                        cy - 16.0,
                        0.0,
                        0.0,
                        0,
                        0.0,
                        0.0,
                        0.0,
                    );
                }
            }
            // `Player.cs:11453-11466` — Puppy (91 → proj 334).
            91 => spawn_pet_if_needed(p, pool, j, 334),
            // `Player.cs:11467-11480` — Baby Grinch (92 → proj 353).
            92 => spawn_pet_if_needed(p, pool, j, 353),
            // `Player.cs:11272-11276` — the Slime Crown pet duo (341): the
            // King Slime pet (881) then the Queen Slime pet (934), each via
            // the shared handler (both flags set, both times pinned).
            341 => {
                spawn_pet_if_needed(p, pool, j, 881);
                spawn_pet_if_needed(p, pool, j, 934);
            }
            _ => {
                if let Some(&(b, proj)) = PET_BUFF_ARMS.iter().find(|&&(b, _)| b == buff) {
                    let _ = b;
                    spawn_pet_if_needed(p, pool, j, proj);
                } else if let Some(&(_, enchant)) = IMBUE_ARMS.iter().find(|&&(b, _)| b == buff) {
                    // `Player.cs:12088-12119`: `meleeEnchant = N` — the last
                    // matching slot wins, like the C# chain's slot order.
                    p.melee_enchant = enchant;
                }
                // Not a wave-C arm — the chain leaves the slot alone (the
                // summon keep-alives and waves A/B own their ids).
            }
        }
        if !deleted {
            j += 1;
        } else {
            // A01-0030 — `DelBuff(j)` compacted every later slot left by one;
            // the Wet-deleted compacted entry moves with them.
            p.shift_wet_del_skipped(j);
        }
        // else: `DelBuff(j); j--` — rescan the slot the compaction filled.
    }
}

/// `Player.TorchGodsFlavor` (`Player.cs:40582-40631`) — the Torch God's Favor
/// (buff 376) tick. Runs only after the `Next(10)` gate hit (`:40584`).
fn torch_gods_flavor(
    p: &Player,
    pool: &mut ProjectilePool,
    world: &tr_core::World,
    rng: &mut dyn DropRng,
) {
    // `:40588-40594` — an owned 1084 already in flight cancels the scan (and
    // every later draw).
    let owned_in_flight = pool.slots().iter().any(|pr| {
        pr.active && pr.kind == crate::projectile::TORCH_GOD_HELPER && pr.owner == 0
    });
    if owned_in_flight {
        return;
    }
    // `:40595-40597` — the target tile type is the plain torch (4), the style
    // the player's live biome torch (`useWithoutTorchGodsFavor: true`).
    let style = crate::world_sim::editing::biome_torch_place_style(p, world);
    let (cx, cy) = p.center();
    // `:40598-40601` — `NPC.sWidth`/`sHeight` (`NPC.cs:6798`/`:6800` =
    // 1920/1200) as a tile box around `Center` (int-truncated, then /16).
    let min_x = ((cx - 1920.0 / 2.0) as i32) / 16;
    let max_x = ((cx + 1920.0 / 2.0) as i32) / 16;
    let min_y = ((cy - 1200.0 / 2.0) as i32) / 16;
    let max_y = ((cy + 1200.0 / 2.0) as i32) / 16;
    // `:40603-40630` — the 1000-draw scan (two draws per iteration).
    for _ in 0..1000 {
        let tx = rng.next_range(min_x, max_x + 1); // `:40605`
        let ty = rng.next_range(min_y, max_y + 1); // `:40606`
        if !world.in_bounds(tx, ty) {
            continue; // `:40607-40610`
        }
        let Some(t) = world.tile(tx, ty) else { continue };
        if !(t.active() && t.kind == 4) {
            continue; // `:40612`
        }
        // `!(ZoneDungeon ^ Main.wallDungeon[tile.wall])` (`:40612`).
        if p.zones.dungeon ^ tr_core::scene::is_dungeon_wall(t.wall) {
            continue;
        }
        // `:40614-40615` — the torch's style, a DIFFERENT biome torch.
        let torch_style = i32::from(t.frame_y) / 22;
        if !crate::projectile_ai_guns::is_a_biome_torch(torch_style) || torch_style == style {
            continue;
        }
        // `:40617-40625` — launch 1500 px out along the tile direction from
        // `Center`, plus the two `Next(400, 401)` draws (always 400).
        let mut dir = Vec2::new(tx as f32 - cx / 16.0, ty as f32 - cy / 16.0);
        let inv = 1.0 / dir.length();
        dir *= inv;
        dir *= 1500.0;
        let mut spawn = Vec2::new(cx - dir.x, cy - dir.y);
        spawn.x += rng.next_range(400, 401) as f32; // `:40621`
        spawn.y += rng.next_range(400, 401) as f32; // `:40622`
        let mut aim = Vec2::new(
            (tx * 16 + 8) as f32 - spawn.x,
            (ty * 16 + 8) as f32 - spawn.y,
        );
        let inv = 1.0 / aim.length();
        aim *= inv;
        aim *= 16.0; // `:40623-40625`
        // `:40626` — `NewProjectile(..., 1084, 0, 0f, whoAmI, style, num4, num5)`:
        // ai0 = style, ai1 = tile X, ai2 = tile Y. `NewProjectile` stores the
        // top-left `position = (X - width/2, Y - height/2)`
        // (`Projectile.cs:10943-10944`); the aiStyle-202 helper row is 4x4
        // (`Projectile.cs:10169-10178`), so the centre `spawn` shifts by `-2`
        // on both axes (`c0496`).
        let half_w = crate::projectile::proj_data(crate::projectile::TORCH_GOD_HELPER)
            .map_or(2.0, |d| d.w * 0.5);
        let half_h = crate::projectile::proj_data(crate::projectile::TORCH_GOD_HELPER)
            .map_or(2.0, |d| d.h * 0.5);
        if let Some(slot) = pool.spawn_with_data_ai_owned(
            crate::projectile::TORCH_GOD_HELPER,
            0,
            spawn.x - half_w,
            spawn.y - half_h,
            aim.x,
            aim.y,
            0,
            0.0,
            style as f32,
            tx as f32,
        ) {
            pool.slots_mut()[slot].ai[2] = ty as f32;
        }
        break; // `:40627`
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::player::{HEIGHT, WIDTH};
    use tr_core::world::World;

    fn player() -> Player {
        Player::spawn(&World::new("t".into(), 64, 800))
    }

    /// A scripted `DropRng` — the rabid roll mirror test feeds exact values.
    struct ScriptRng(Vec<i32>);
    impl DropRng for ScriptRng {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            self.0.remove(0)
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    /// A rng that never triggers the 1/1200 roll.
    struct NoTrigger;
    impl DropRng for NoTrigger {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            1
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn run(p: &mut Player, pool: &mut ProjectilePool, npcs: &[Npc], rng: &mut dyn DropRng) {
        let world = World::new("t".into(), 64, 800);
        update_accessory_buff_arms(p, pool, npcs, &world, rng);
    }

    /// A01-0031 — the production order of `update_with_grapple`'s buff seam:
    /// the pre-wiring accessory arms (376/148), the frame wiring's slot walk
    /// (148 `+0.2` at its slot, the fresh Feral Bite debuff arm at its slot
    /// `k`), then the post-wiring accessory pass.
    fn run_tick(p: &mut Player, pool: &mut ProjectilePool, rng: &mut dyn DropRng) {
        let world = World::new("t".into(), 64, 800);
        update_accessory_buff_arms_pre(p, pool, &world, rng);
        let no_solid = |_: i32, _: i32| false;
        let inputs = crate::buff_frame_wiring::BuffFrameInputs {
            day_time: false,
            dont_starve: false,
            remix: false,
            solid3: &no_solid,
            held_item_type: 0,
        };
        crate::buff_frame_wiring::update_buff_frame(p, pool, &world, &inputs);
        update_accessory_buff_arms(p, pool, &[], &world, rng);
    }

    fn wof() -> Npc {
        let mut n = Npc::new(NpcKind::WallOfFlesh, 0.0, 0.0, 0, 0.0);
        n.hp = n.max_hp;
        n
    }

    #[test]
    fn s1_e_7c_horrified_lives_only_while_the_wof_is_alive() {
        // `Player.cs:11052-11064`.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(37, 60);
        run(&mut p, &mut pool, &[wof()], &mut NoTrigger);
        assert!(p.gross);
        let i = p.buffs.find_buff_index(37).unwrap();
        assert_eq!(p.buffs.buff_time[i], 10, "pinned at 10 while the WoF lives");
        // No WoF → the buff is deleted.
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(!p.gross);
        assert!(p.buffs.find_buff_index(37).is_none());
    }

    #[test]
    fn s1_e_7c_horrified_del_rescans_the_compacted_slot() {
        // Two adjacent Horrified slots (seeded directly — `add_buff` would
        // only raise the existing timer) followed by a live Tongued slot, no
        // WoF: the `DelBuff(j); j--;` rescan (`Player.cs:11061-11062`) deletes
        // both 37 slots and then processes the slot compaction moved in.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 37;
        p.buffs.buff_time[0] = 60;
        p.buffs.buff_type[1] = 37;
        p.buffs.buff_time[1] = 60;
        p.buffs.buff_type[2] = 38;
        p.buffs.buff_time[2] = 60;
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.buffs.find_buff_index(37).is_none());
        assert!(p.tongued, "the compacted slot is rescanned in the same pass");
        assert_eq!(p.buffs.buff_type[0], 38);
        assert_eq!(p.buffs.buff_time[0], 10);
    }

    #[test]
    fn s1_e_7c_tongued_pins_ten_and_sets_the_flag() {
        // `Player.cs:11065-11069`.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(38, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.tongued);
        let i = p.buffs.find_buff_index(38).unwrap();
        assert_eq!(p.buffs.buff_time[i], 10);
        // Real expiry tick: 1 → 0 in the timer head (`:9942-9949` checks
        // `buffTime <= 0` BEFORE the decrement); the arm still runs on the 0
        // tick and re-pins the slot at 10.
        p.buffs.buff_time[i] = 1;
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_time[i], 0);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.tongued, "the arm runs on the expiry tick");
        assert_eq!(p.buffs.buff_time[i], 10, "re-pinned at 10");
        // Once the slot is gone (`DelBuff`/purge, `Player.cs:25791-25797`) the
        // next pass clears the flag (ResetEffects stand-in).
        p.buffs.del_buff(i);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(!p.tongued);
    }

    #[test]
    fn s1_e_7c_sunflower_sets_the_flag_without_double_moving() {
        // `Player.cs:11074-11079`: the movement half lives in the
        // buff_frame_wiring.rs slot loop; this pass must only set the flag.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let before = p.move_speed;
        p.buffs.add_buff(146, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.sunflower);
        assert_eq!(p.move_speed, before, "no second moveSpeed application");
    }

    #[test]
    fn s1_e_7c_light_pets_spawn_once_and_pin_18000() {
        // `Player.cs:11080-11107`, `:11329-11342`. W4-d9 wiring: the 152
        // MagicLantern arm left this loop — it sets the DEDICATED
        // `magicLantern` bool (`:11447`), not the generic pet flag; its own
        // witness (`w4_d9_the_magic_lantern_arm_*`) pins it.
        for (buff, proj) in [(19, 18u16), (155, 500), (190, 650)] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(p.pet_flags[usize::from(proj)], "buff {buff} flag");
            let i = p.buffs.find_buff_index(buff).unwrap();
            assert_eq!(p.buffs.buff_time[i], 18000);
            let spawned = pool
                .slots()
                .iter()
                .filter(|s| s.active && s.kind == proj)
                .count();
            assert_eq!(spawned, 1, "buff {buff} spawns one pet");
            // Recount + second pass: no duplicate while one is owned.
            p.update_projectile_caches(&pool);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            let spawned = pool
                .slots()
                .iter()
                .filter(|s| s.active && s.kind == proj)
                .count();
            assert_eq!(spawned, 1, "buff {buff} does not double-spawn");
        }
    }

    /// W4-d9 wiring — the buff-152 MagicLantern arm (`Player.cs:11444-
    /// 11452`): the dedicated `magicLantern` bool (`:11447`), the 18000
    /// pin, the data-carrying 492 spawn at the player's centre (the
    /// aiStyle-90 keep-alive reads the bool, `Projectile.cs:32393-32396`).
    /// a08-bea01-6: the code-only marker is retired — the witness runs with
    /// the suite against the `152 =>` arm below.
    #[test]
    fn w4_d9_the_magic_lantern_arm_sets_the_bool_and_spawns_the_row() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(152, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.magic_lantern, "the dedicated bool, not the pet flag");
        assert!(!p.pet_flags[492], "the C# writes magicLantern, not petFlag");
        let i = p.buffs.find_buff_index(152).unwrap();
        assert_eq!(p.buffs.buff_time[i], 18000);
        let slot = pool.slots().iter().find(|s| s.active && s.kind == 492)
            .expect("the lantern spawned");
        // The data-carrying spawn: the 492 row's box + lifetime ride the
        // slot (the rowless pool.spawn would leave them at the defaults).
        assert_eq!((slot.w, slot.h), (18.0, 32.0), "the 492 row's box");
        assert_eq!(slot.time_left, 18000, "the row's 5x timeLeft");
        // NewProjectile centres the box on the player's centre.
        let (cx, cy) = p.center();
        assert_eq!((slot.pos.x, slot.pos.y), (cx - 9.0, cy - 16.0));
        // Recount + second pass: no duplicate while one is owned.
        p.update_projectile_caches(&pool);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert_eq!(pool.slots().iter().filter(|s| s.active && s.kind == 492).count(), 1);
        assert!(p.magic_lantern, "the bool re-sets each pass");
        // Real expiry tick: 1 → 0 in the timer head (`Player.cs:9942-9949`);
        // the arm still runs on the 0 tick and re-pins the slot at 18000.
        p.buffs.buff_time[i] = 1;
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_time[i], 0);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.magic_lantern, "the arm runs on the expiry tick");
        assert_eq!(p.buffs.buff_time[i], 18000, "re-pinned at 18000");
        // Once the slot is gone (`DelBuff`/purge, `Player.cs:25791-25797`) the
        // next pass clears the bool (the ResetEffects stand-in).
        p.buffs.del_buff(i);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(!p.magic_lantern);
    }

    #[test]
    fn s1_e_7c_fairies_pick_the_colour_and_reds_armor_forces_blue() {
        // `Player.cs:11343-11381`.
        for (buff, proj) in [(27, 72u16), (101, 86), (102, 87)] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(p.pet_flags[usize::from(proj)]);
            assert!(pool.slots().iter().any(|s| s.active && s.kind == proj));
        }
        // The full Red's set (666/667/668 → texture ids 45/26/25) forces 72
        // even for the red/green fairy buffs.
        for buff in [101, 102] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.equipped[0] = 666;
            p.equipped[1] = 667;
            p.equipped[2] = 668;
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(p.pet_flags[72], "Red's armor forces the blue fairy");
            assert!(pool.slots().iter().any(|s| s.active && s.kind == 72));
            assert!(!pool.slots().iter().any(|s| s.active && s.kind == 86));
            assert!(!pool.slots().iter().any(|s| s.active && s.kind == 87));
        }
        // c4347 — `PlayerFrame` overwrites the displayed trio in werewolf
        // (38/21/20, `Player.cs:36233-36247`) and merman (39/22/21,
        // `:36249-36270`) form, and an OverrideHelmet face item drops the
        // head (`:36310-36316`); the `:11357` check then fails and buff 102
        // keeps its green fairy 87.
        for (wolf, merman, face) in [(true, false, 0i16), (false, true, 0), (false, false, 2)] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.equipped[0] = 666;
            p.equipped[1] = 667;
            p.equipped[2] = 668;
            p.were_wolf = wolf;
            p.merman = merman;
            p.face = face;
            p.buffs.add_buff(102, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(
                p.pet_flags[87],
                "wolf={wolf} merman={merman} face={face}: no Red-set override"
            );
            assert!(!p.pet_flags[72]);
        }
    }

    #[test]
    fn s1_e_7c_rabid_adds_damage_and_rolls_the_debuff_in_c_sharp_order() {
        // `Player.cs:11396-11429`: Next(1200)==0 → Next(6)=3 (Slow) →
        // Next(60,100)=80 → num18=(f32)80*0.01f≈0.80000001 → the f32 product
        // 60f*num18*3.5f lands just UNDER 168 → (int) truncates to 167.
        // c0495: the rabid arm runs inside the `for j` loop (`:9940-9949`),
        // so the same tick reaches the new Slow slot, decrements it
        // (`:9946-9949`, 167 → 166) and runs its arm (`:10112-10115`,
        // `slow = true`).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(148, 60);
        let (m0, g0, r0, s0) = (
            p.melee_damage,
            p.magic_damage,
            p.ranged_damage,
            p.minion_damage,
        );
        let mut rng = ScriptRng(vec![0, 3, 80]);
        run_tick(&mut p, &mut pool, &mut rng);
        assert!(p.rabid);
        assert!((p.melee_damage - (m0 + 0.2)).abs() < 1e-6);
        assert!((p.magic_damage - (g0 + 0.2)).abs() < 1e-6);
        assert!((p.ranged_damage - (r0 + 0.2)).abs() < 1e-6);
        assert!((p.minion_damage - (s0 + 0.2)).abs() < 1e-6);
        let i = p.buffs.find_buff_index(32).expect("the Slow debuff");
        assert_eq!(p.buffs.buff_time[i], 166, "167 grant decremented same tick (:9948)");
        assert!(p.slow, "Slow arm ran in the same loop pass (:10112-10115)");
        assert!(rng.0.is_empty(), "exactly three draws, in order");
    }

    #[test]
    fn s1_e_7c_rabid_non_trigger_draws_once_and_adds_no_debuff() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(148, 60);
        // Next(1200) != 0 → no further draws (the C# short-circuit).
        let mut rng = ScriptRng(vec![7]);
        run_tick(&mut p, &mut pool, &mut rng);
        assert!(p.rabid);
        assert!(p.buffs.find_buff_index(32).is_none());
        assert!(rng.0.is_empty());
    }

    #[test]
    fn s1_e_7c_rabid_all_six_debuff_cases() {
        // The six switch arms (`Player.cs:11403-11423`), num18 = 0.70, each
        // granted with `(60f * num18 * mult)` and then reached by the same
        // `for j` loop: one `:9948` decrement and its arm on the grant tick
        // (c0495; arms `:11798-11810`, `:10108-10119`, `:11986-11992`).
        for (case, id, mult) in [
            (0, 22, 3.0f32),
            (1, 23, 0.75),
            (2, 31, 1.5),
            (3, 32, 3.5),
            (4, 33, 5.0),
            (5, 35, 1.0),
        ] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(148, 60);
            let (m0, d0) = (p.melee_damage, p.stat_defense);
            let mut rng = ScriptRng(vec![0, case, 70]);
            run_tick(&mut p, &mut pool, &mut rng);
            let i = p
                .buffs
                .find_buff_index(id)
                .unwrap_or_else(|| panic!("case {case}"));
            assert_eq!(
                p.buffs.buff_time[i],
                (60.0 * 0.70f32 * mult) as i32 - 1,
                "case {case}: granted time minus the same-tick :9948 tick"
            );
            match id {
                22 => assert!(p.blind, "Darkness arm :11798-11801"),
                23 => assert!(p.no_items && p.cursed, "Cursed arm :11806-11810"),
                31 => assert!(p.confused, "Confused arm :10108-10111"),
                32 => assert!(p.slow, "Slow arm :10112-10115"),
                33 => {
                    // Weak arm `:11986-11992`: -0.051 meleeDamage after the
                    // rabid +0.2 add, statDefense -4 (the C# Weak arm is a
                    // flat penalty with no counter).
                    assert!((p.melee_damage - (m0 + 0.2 - 0.051)).abs() < 1e-4);
                    assert_eq!(p.stat_defense, d0 - 4);
                }
                35 => assert!(p.silence, "Silenced arm :10116-10119"),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn c0495_feral_bite_raised_existing_debuff_decrements_once_and_keeps_its_arm() {
        // A pre-existing Slow at slot 1 is decremented by the early timer
        // head (100 → 99); the rabid arm's AddBuff raises it to the grant 167
        // (`Player.cs:5414`, `:11415`) and the C# loop reaches slot 1 in the
        // SAME pass, decrementing the raised timer once (`:9948`) → 166. The
        // arm already ran in the inline pass, so the port only replays the
        // owed decrement (no second arm).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(148, 60);
        p.buffs.add_buff(32, 100);
        p.buffs.update_buffs_tick(); // live timer head: 148→59, 32→99
        let mut rng = ScriptRng(vec![0, 3, 80]);
        run_tick(&mut p, &mut pool, &mut rng);
        let i = p.buffs.find_buff_index(32).expect("the Slow debuff");
        assert_eq!(p.buffs.buff_time[i], 166, "raised to 167, then :9948 → 166");
        assert!(!p.slow, "existing slot's arm is not replayed here");
    }

    /// c4342 + A01-0032 — a pre-existing Weak (33) at slot 4 (k > j = 3) with
    /// the rabid 148 at slot 3: the C# forward `for j` loop adds the rabid
    /// `+0.2f` at slot 3 (`:11425-11428`) BEFORE the Weak slot 4 subtracts
    /// `-0.051f` (`:11986-11992`), so the f32 order is `(x + 0.2) - 0.051`,
    /// not `(x - 0.051) + 0.2` (the two differ by 1 ULP at x = 1.801). The
    /// prefix 100 (beetle might 3: +0.3) + 181 (nebula damage 3: +0.45) + 28
    /// (werewolf: +0.051) builds x = 1.801 in slot order inside the wiring
    /// (A01-0032 resets the inline-owned float fields to their `ResetEffects`
    /// base and replays every add at its own slot).
    #[test]
    fn c4342_feral_bite_existing_weak_orders_the_rabid_add_before_weak() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(100, 60); // beetle might tier 3 → meleeDamage +0.3
        p.buffs.add_buff(181, 60); // nebula damage tier 3 → +0.45 all classes
        p.buffs.add_buff(28, 60); // werewolf (night + wolfAcc) → meleeDamage +0.051
        p.buffs.add_buff(148, 60);
        p.buffs.add_buff(33, 100);
        p.beetle_offense = true; // keeps the beetle might tier (`:10508`)
        p.wolf_acc = true; // werewolf gate (`:11970`)
        p.buffs.update_buffs_tick(); // live timer head: 148→59, 33→99
        // which = 4 → Weak, num18 = 0.70 → grant (int)(60 * 0.7 * 5) = 210.
        let mut rng = ScriptRng(vec![0, 4, 70]);
        run_tick(&mut p, &mut pool, &mut rng);
        let expected = (1.801f32 + 0.2) - 0.051;
        let old_order = (1.801f32 - 0.051) + 0.2;
        assert_ne!(expected.to_bits(), old_order.to_bits(), "fixture is order-sensitive");
        assert_eq!(
            p.melee_damage.to_bits(),
            expected.to_bits(),
            "C# f32 order: rabid +0.2 first, then Weak -0.051"
        );
        let i = p.buffs.find_buff_index(33).expect("the Weak debuff");
        assert_eq!(p.buffs.buff_time[i], 209, "raised to 210, then :9948 → 209");
    }

    #[test]
    fn c0495_feral_bite_debuff_in_an_earlier_hole_is_not_ticked_or_armed() {
        // The C# `for j` loop has already passed slot 0 when it reaches the
        // 148 arm at slot 1; `AddBuff` drops Slow into the empty slot 0
        // (`Player.cs:5320-5354`) and the loop does not revisit it — no
        // `:9948` decrement and no `:10112-10115` arm this tick.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[1] = 148;
        p.buffs.buff_time[1] = 60;
        let mut rng = ScriptRng(vec![0, 3, 80]);
        run_tick(&mut p, &mut pool, &mut rng);
        assert_eq!(p.buffs.buff_type[0], 32, "Slow lands in the earlier hole");
        assert_eq!(p.buffs.buff_time[0], 167, "full grant time, no :9948 tick");
        assert!(!p.slow, "the loop never revisits slot 0");
    }

    /// c0496 — `Player.TorchGodsFlavor` (`Player.cs:40626`): `NewProjectile`
    /// stores the 1084 helper at `spawn - size/2` (`Projectile.cs:10943-10944`);
    /// the helper row is 4x4 (`Projectile.cs:10169-10178`), so its top-left is
    /// `spawn - (2, 2)`.
    #[test]
    fn c0496_torch_god_helper_spawns_at_half_box_offset() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let mut world = World::new("t".into(), 64, 800);
        let (cx, cy) = p.center();
        let tx = (cx / 16.0) as i32;
        let ty = (cy / 16.0) as i32;
        {
            let t = world.tile_mut(tx, ty).expect("inside the test world");
            t.kind = 4; // `int type = 4` (`Player.cs:40596`)
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            // `frameY / 22 == 7` — a biome torch (`TorchID.cs:17`) different
            // from the player's style 0 (`Player.cs:40614-40615`).
            t.frame_y = 7 * 22;
        }
        p.buffs.add_buff(376, 60);
        // Next(10) == 0 opens the scan; the first tile draw hits `(tx, ty)`;
        // the two Next(400, 401) draws both return 400 (`:40621-40622`).
        let mut rng = ScriptRng(vec![0, tx, ty, 400, 400]);
        update_accessory_buff_arms_pre(&mut p, &mut pool, &world, &mut rng);
        assert!(rng.0.is_empty(), "exactly the five draws");
        let slot = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == crate::projectile::TORCH_GOD_HELPER)
            .expect("the 1084 helper spawned");
        let mut dir = Vec2::new(tx as f32 - cx / 16.0, ty as f32 - cy / 16.0);
        dir /= dir.length();
        dir *= 1500.0;
        let sx = cx - dir.x + 400.0;
        let sy = cy - dir.y + 400.0;
        assert!((slot.pos.x - (sx - 2.0)).abs() < 1e-3, "X - width/2 (:10943)");
        assert!((slot.pos.y - (sy - 2.0)).abs() < 1e-3, "Y - height/2 (:10944)");
        assert_eq!((slot.w, slot.h), (4.0, 4.0));
        assert_eq!(slot.ai[0], 0.0, "style 0");
        assert_eq!(slot.ai[1], tx as f32);
        assert_eq!(slot.ai[2], ty as f32);
    }

    #[test]
    fn s1_e_7c_pet_table_rows_spawn_their_projectiles() {
        // Every `PET_BUFF_ARMS` row plus the four separate pet arms
        // (40/41/91/92): flag, 18000 pin and the spawned kind
        // (`Player.cs:11108-11328`, `:11382-11480`).
        let rows = super::PET_BUFF_ARMS
            .iter()
            .copied()
            .chain([(40, 111u16), (41, 112), (91, 334), (92, 353)]);
        for (buff, proj) in rows {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(p.pet_flags[usize::from(proj)], "buff {buff}");
            let i = p.buffs.find_buff_index(buff).unwrap();
            assert_eq!(p.buffs.buff_time[i], 18000, "buff {buff}");
            assert!(
                pool.slots().iter().any(|s| s.active && s.kind == proj),
                "buff {buff} spawns {proj}"
            );
        }
    }

    #[test]
    fn s1_e_7c_slime_crown_duo_spawns_both_pets_with_the_offset() {
        // `Player.cs:11272-11276` + `:12318-12329`: 881 against the facing,
        // 934 along it, ±10 px; both flags set.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.facing = 1;
        p.buffs.add_buff(341, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.pet_flags[881] && p.pet_flags[934]);
        let cx = p.x + WIDTH * 0.5;
        let king = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == 881)
            .unwrap();
        let queen = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == 934)
            .unwrap();
        // `Projectile.NewProjectile` (`Projectile.cs:10943-10944`) sets
        // `position = spawn - size * 0.5`, so the 20x20 pets' stored position
        // is the requested centre minus 10 px; assert the CENTRE the C# asks
        // for (cx ∓ 10), not the raw top-left.
        let half = crate::projectile::proj_data(881).unwrap().w * 0.5;
        assert!((king.pos.x + half - (cx - 10.0)).abs() < 1e-4);
        let half = crate::projectile::proj_data(934).unwrap().w * 0.5;
        assert!((queen.pos.x + half - (cx + 10.0)).abs() < 1e-4);
        // Facing left mirrors the pair.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.facing = -1;
        p.buffs.add_buff(341, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        let cx = p.x + WIDTH * 0.5;
        let king = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == 881)
            .unwrap();
        let queen = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == 934)
            .unwrap();
        let half = crate::projectile::proj_data(881).unwrap().w * 0.5;
        assert!((king.pos.x + half - (cx + 10.0)).abs() < 1e-4);
        let half = crate::projectile::proj_data(934).unwrap().w * 0.5;
        assert!((queen.pos.x + half - (cx - 10.0)).abs() < 1e-4);
    }

    #[test]
    fn s1_e_7c_weapon_imbues_set_melee_enchant_and_clear_on_expiry() {
        // `Player.cs:12088-12119` + the `ResetEffects` clear `:18859`.
        for &(buff, enchant) in super::IMBUE_ARMS {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert_eq!(p.melee_enchant, enchant, "buff {buff}");
        }
        // Real expiry tick: 1 → 0 in the timer head (`:9942-9949`); the arm
        // still runs on the 0 tick and sets the enchant.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(71, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert_eq!(p.melee_enchant, 1);
        let i = p.buffs.find_buff_index(71).unwrap();
        p.buffs.buff_time[i] = 1;
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_time[i], 0);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert_eq!(p.melee_enchant, 1, "the arm runs on the expiry tick");
        // The <= 0 slot is purged after the chain (`Player.cs:25791-25797`):
        // the next pass clears the enchant (ResetEffects stand-in, `:18859`).
        p.buffs.del_buff(i);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert_eq!(p.melee_enchant, 0);
    }

    #[test]
    fn s1_e_7c_the_pass_leaves_other_waves_arms_alone() {
        // A summon keep-alive (161, `Player.cs:11036-11051`) and a wave-B id
        // (108) must pass through untouched: no time pin, no deletion.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(161, 60);
        p.buffs.add_buff(108, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        let i = p.buffs.find_buff_index(161).unwrap();
        assert_eq!(p.buffs.buff_time[i], 60, "the summon arm owns 161");
        let i = p.buffs.find_buff_index(108).unwrap();
        assert_eq!(p.buffs.buff_time[i], 60, "wave B owns 108");
    }

    /// c0493 — `Projectile.cs:4302-4311` (334 Puppy): the rowless pet kinds
    /// get their SetDefaults box, lifetime, penetrate and flags and the
    /// `NewProjectile` centred position instead of the 6x6 default. Loops
    /// every `PET_ROW_DEFAULTS` row (the four non-table arms 40/41/91/92
    /// carry the first rows).
    #[test]
    fn c0493_rowless_pets_get_their_set_defaults_box_and_centre() {
        for &(kind, w, h) in super::PET_ROW_DEFAULTS {
            let buff = match kind {
                111 => 40,
                112 => 41,
                334 => 91,
                353 => 92,
                _ => super::PET_BUFF_ARMS
                    .iter()
                    .find(|&&(_, proj)| proj == kind)
                    .unwrap_or_else(|| panic!("no pet arm for {kind}"))
                    .0,
            };
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.buffs.add_buff(buff, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            let (cx, cy) = p.center();
            let s = pool
                .slots()
                .iter()
                .find(|s| s.active && s.kind == kind)
                .unwrap_or_else(|| panic!("pet {kind} (buff {buff}) spawned"));
            assert_eq!((s.w, s.h), (w, h), "pet {kind} box");
            assert_eq!(s.time_left, 18000, "pet {kind} timeLeft *= 5");
            assert_eq!(
                (s.max_penetrate, s.penetrate),
                (-1, -1),
                "pet {kind} penetrate -1"
            );
            assert!(s.net_important, "pet {kind} netImportant");
            assert!(s.friendly && s.tile_collide, "pet {kind} friendly / tileCollide");
            assert_eq!(
                (s.pos.x, s.pos.y),
                (cx - w * 0.5, cy - h * 0.5),
                "pet {kind} NewProjectile centres the box on the spawn point"
            );
        }
    }

    /// c0494 — `Player.cs:36103-36105` + `:11357`: the Red's-armor check
    /// reads the DISPLAYED head/body/legs trio (effective social slot when
    /// worn, else the functional slot), not the functional column alone.
    /// c4361 — the displayed trio is the one `PlayerFrame` rewrites before
    /// `UpdateBuffs` reads it: the werewolf (38/21/20, `:36233-36247`),
    /// merman (39/22/21, `:36249-36270`) looks and an `OverrideHelmet` face
    /// (`head = -1`, `:36310-36316`) break the Red's set, so the buff keeps
    /// its own fairy (the port applies those look overrides inline instead of
    /// a one-tick-stale cache; `SetMatch` has no port table).
    #[test]
    fn c0494_fairy_check_reads_the_displayed_armor_trio() {
        // Social Red's set (10..12 → texture ids 45/26/25) over a non-Red
        // functional set (89/80/76 → 1/1/1) forces the blue fairy 72.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.equipped[0] = 89;
        p.equipped[1] = 80;
        p.equipped[2] = 76;
        p.equipped[10] = 666;
        p.equipped[11] = 667;
        p.equipped[12] = 668;
        p.buffs.add_buff(102, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.pet_flags[72], "displayed Red set forces the blue fairy");
        assert!(pool.slots().iter().any(|s| s.active && s.kind == 72));
        assert!(!p.pet_flags[87]);
        // Functional Red's hidden under a non-Red social set: the displayed
        // trio is 1/1/1, so buff 102 keeps the green fairy 87.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.equipped[0] = 666;
        p.equipped[1] = 667;
        p.equipped[2] = 668;
        p.equipped[10] = 89;
        p.equipped[11] = 80;
        p.equipped[12] = 76;
        p.buffs.add_buff(102, 60);
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.pet_flags[87], "hidden functional Red set is not displayed");
        assert!(pool.slots().iter().any(|s| s.active && s.kind == 87));
        assert!(!p.pet_flags[72]);
        // c4361 — the displayed trio is what `PlayerFrame` leaves behind
        // (`:36233-36270`, `:36310-36316`): werewolf 38/21/20, merman
        // 39/22/21 and a face 2 (`OverrideHelmet`) head = -1 all miss the
        // 45/26/25 Red's set, so buff 102 spawns its own green fairy 87.
        for (wolf, merman, face) in [(true, false, 0i16), (false, true, 0), (false, false, 2)] {
            let mut p = player();
            let mut pool = ProjectilePool::default();
            p.equipped[0] = 666;
            p.equipped[1] = 667;
            p.equipped[2] = 668;
            p.were_wolf = wolf;
            p.merman = merman;
            p.face = face;
            p.buffs.add_buff(102, 60);
            run(&mut p, &mut pool, &[], &mut NoTrigger);
            assert!(p.pet_flags[87], "wolf={wolf} merman={merman} face={face}");
            assert!(!p.pet_flags[72]);
            assert!(pool.slots().iter().any(|s| s.active && s.kind == 87));
        }
    }

    /// A01-0030 — `Player.cs:11819-11820`: the entry compacted into the deleted
    /// Wet (103) slot is skipped by the `DelBuff(j); continue;` + `j++` walk
    /// for the WHOLE effect chain. The pre-wiring pass, the accessory pass and
    /// the summon pass must honour the same `(slot, buff type)` skip (c13190
    /// only covered the inline/wiring loops), and the record must follow its
    /// entry when a later pass `DelBuff`s a slot before it.
    #[test]
    fn a01_0030_wet_del_skip_is_honored_by_accessory_pre_and_summon_passes() {
        // Accessory pass: 38 (Tongued) at the skipped slot → no flag, no pin.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(38, 60);
        p.wet_del_skipped = Some((0, 38));
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(!p.tongued, "the compacted entry's arm is skipped this tick");
        assert_eq!(p.buffs.buff_time[0], 60, "no 10-tick pin for the skipped slot");
        // Type mismatch: the record names 146 but slot 0 holds 38 → arm runs.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(38, 60);
        p.wet_del_skipped = Some((0, 146));
        run(&mut p, &mut pool, &[], &mut NoTrigger);
        assert!(p.tongued, "slot matches but the buff type does not → not skipped");
        assert_eq!(p.buffs.buff_time[0], 10);
        // Pre-wiring pass: a skipped 148 neither sets the flag nor rolls.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let world = World::new("t".into(), 64, 800);
        p.buffs.add_buff(148, 60);
        p.wet_del_skipped = Some((0, 148));
        let mut rng = ScriptRng(vec![7]);
        update_accessory_buff_arms_pre(&mut p, &mut pool, &world, &mut rng);
        assert!(!p.rabid, "the skipped 148 slot runs no arm");
        assert_eq!(rng.0.len(), 1, "no Next(1200) draw for the skipped slot");
        // Type mismatch → the 148 arm runs and consumes its one draw.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(148, 60);
        p.wet_del_skipped = Some((0, 146));
        let mut rng = ScriptRng(vec![7]);
        update_accessory_buff_arms_pre(&mut p, &mut pool, &world, &mut rng);
        assert!(p.rabid, "type mismatch does not skip");
        assert!(rng.0.is_empty());
        // Summon pass: a skipped 110 (cap row) adds no minion slot.
        let inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(110, 60);
        let before = p.max_minions;
        p.wet_del_skipped = Some((0, 110));
        p.update_summon_buff_arms(&mut pool, &inv);
        assert_eq!(p.max_minions, before, "the skipped slot's cap row is not applied");
        // Shift: slot 0 is an orphan summon keep-alive (161, no 533 owned) →
        // `DelBuff(0)` compacts the skipped 110 from slot 1 into slot 0; the
        // record follows it and the shifted slot stays unarmed.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 161;
        p.buffs.buff_time[0] = 60;
        p.buffs.buff_type[1] = 110;
        p.buffs.buff_time[1] = 60;
        let before = p.max_minions;
        p.wet_del_skipped = Some((1, 110));
        p.update_summon_buff_arms(&mut pool, &inv);
        assert_eq!(p.buffs.buff_type[0], 110, "110 compacted into slot 0");
        assert_eq!(p.wet_del_skipped, Some((0, 110)), "the record followed its entry");
        assert_eq!(p.max_minions, before, "the shifted skipped slot stays unarmed");
    }

    /// A01-0031 — the fresh Weak (33) the Rabid (148) arm's `AddBuff` places in
    /// a later slot `k > j` must run its arm AT slot k inside the C# `for j`
    /// order (`Player.cs:11425-11428` at j, `:11986-11992` at k, `:11076-11077`
    /// at the slots after it), not after the whole slot loop. Fixture: slots
    /// 0..2 = 100 (beetle might 3, +0.3) / 181 (nebula damage 3, +0.45) / 28
    /// (werewolf, +0.051) build the base x = 1.801 in slot order; slot 3 = 148
    /// Rabid; slot 4 = empty hole (the fresh Weak lands here); slot 5 = 146
    /// Sunflower. C#: +0.2 at slot 3 → Weak at hole 4 (`moveSpeed
    /// 1 + 0.05 - 0.1`, `meleeDamage -0.051`) → 146 `(m + 0.1) * 1.1`. The old
    /// order (146's wiring slot before the accessory pass's fresh Weak arm)
    /// gave `(1 + 0.05 + 0.1) * 1.1 - 0.1 = 1.165` instead of `1.155`.
    #[test]
    fn a01_0031_feral_bite_fresh_weak_runs_at_its_slot_in_slot_order() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 100;
        p.buffs.buff_time[0] = 60;
        p.buffs.buff_type[1] = 181;
        p.buffs.buff_time[1] = 60;
        p.buffs.buff_type[2] = 28;
        p.buffs.buff_time[2] = 60;
        p.buffs.buff_type[3] = 148;
        p.buffs.buff_time[3] = 60;
        // slot 4 stays empty: the hole the fresh Weak lands in.
        p.buffs.buff_type[5] = 146;
        p.buffs.buff_time[5] = 60;
        p.beetle_offense = true; // keeps the beetle might tier (`:10508`)
        p.wolf_acc = true; // werewolf gate (`:11970`)
        let d0 = p.stat_defense;
        // Next(1200) = 0, which = 4 (Weak), num18 = 0.70.
        let mut rng = ScriptRng(vec![0, 4, 70]);
        run_tick(&mut p, &mut pool, &mut rng);
        assert!(rng.0.is_empty(), "exactly the three rabid draws");
        assert_eq!(p.buffs.buff_type[4], 33, "fresh Weak lands in the earlier hole");
        assert_eq!(p.buffs.buff_time[4], 209, "210 grant minus the same-tick :9948 tick");
        // moveSpeed: C# (1 + 0.05 - 0.1 + 0.1) * 1.1 ≈ 1.155 (werewolf +0.05
        // at slot 2, `:11978`; Weak -0.1 at slot 4; Sunflower +0.1 ×1.1 at
        // slot 5); the old order gave (1 + 0.05 + 0.1) * 1.1 - 0.1 ≈ 1.165.
        let expected_ms = (1.0f32 + 0.05 - 0.1 + 0.1) * 1.1;
        let old_ms = (1.0f32 + 0.05 + 0.1) * 1.1 - 0.1;
        assert_ne!(expected_ms.to_bits(), old_ms.to_bits(), "fixture is order-sensitive");
        assert_eq!(
            p.move_speed.to_bits(),
            expected_ms.to_bits(),
            "Weak's moveSpeed -= 0.1 at slot 4, before slot 5's Sunflower multiply"
        );
        // meleeDamage: C# (x + 0.2) - 0.051 with x = 1.801 (slots 3, 4); the
        // reversed order (x - 0.051) + 0.2 differs by 1 ULP.
        let expected = (1.801f32 + 0.2) - 0.051;
        let old = (1.801f32 - 0.051) + 0.2;
        assert_ne!(expected.to_bits(), old.to_bits(), "fixture is order-sensitive");
        assert_eq!(
            p.melee_damage.to_bits(),
            expected.to_bits(),
            "rabid +0.2 at slot 3, fresh Weak -0.051 at slot 4"
        );
        assert_eq!(
            p.stat_defense,
            d0 + 3 - 4,
            "werewolf +3 at slot 2 (`:11974`), Weak's -4 at slot 4 (`:11990`)"
        );
    }
}
