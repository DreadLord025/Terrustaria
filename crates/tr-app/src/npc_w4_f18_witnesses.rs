//! W4-f18 first-20 port — the stat witnesses for the twenty kinds 355-380
//! + 430 (the census doc `docs/research/381-npc-kinds-351-697-census.md`'s
//! "first 20 missing" list). WRITTEN, NOT RUN (code-only mode — no compiler
//! or test runner was invoked on this branch; the convention the prior
//! waves used).
//!
//! Each test pins one kind's `SetDefaults` row against the C# citation,
//! through the port's tables (`Npc::new` + the `Npc` accessors /
//! `entry_stats`): the vanilla type (`cs_id`), the aiStyle, the hitbox,
//! damage, defense, lifeMax, knockBackResist, value, the hit/death sounds,
//! catchItem, rarity, the friendly/lavaImmune/noTileCollide/
//! dontTakeDamageFromHostiles flags, the protocol-id round-trip and the
//! bestiary resolution. (`netAlways` lives in `app::netglue`'s table.) The folded
//! kinds (the Duck2 363 / DuckWhite2 365 / TruffleWormDigger 375 /
//! CultistArcherWhite 380 — Hide=true) have no bestiary `ENTRIES` row in
//! 1.4.6.2 (`GetExclusions` skips every Hide row; `ModifyNPCIds` never
//! remaps them), and `cs_id` keeps the variant's own vanilla type; the
//! draw sheet keeps the true vanilla type (`render_key` / `texture_net_id`).
//!
//! The stat values are the `f18_stats.json` census (the exact `SetDefaults`
//! fields, read arm-by-arm from `NPC.cs`); the citations below name each
//! kind's arm.

#![cfg(test)]

use crate::npc::{Npc, NpcKind, SlimeVariant};

/// One kind's full-row pin. `(kind, vanilla_type, ai_style, w, h, dmg, def,
/// life, kb, value, hit_sound, death_sound)` — the sounds are the port's
/// `hit_sound`/`death_sound` string façades (`NPC_Hit_N` / `NPC_Killed_N`).
fn pin(
    kind: NpcKind,
    ty: u16,
    ai: u8,
    w: f32,
    h: f32,
    dmg: i32,
    def: i32,
    life: i32,
    kb: f32,
    value: f32,
    hit: &str,
    death: &str,
) {
    assert_eq!(kind.cs_id(), ty, "{kind:?} cs_id");
    let shell = Npc::new(kind, 0.0, 0.0, 1, 0.0);
    // The rest of the `SetDefaults` row (`NPC.cs:13557-13895`, `:8652`):
    // `(friendly, catchItem, rarity, lavaImmune, noTileCollide,
    // dontTakeDamageFromHostiles)`. The butterfly 356 catchItem takes the
    // live `ai[2]` style (`:45660`); pin the valid minimum 1.
    let (friendly, catch_item, rarity, lava_immune, no_tile_collide, dont_hostiles) = match kind {
        NpcKind::Firefly => (false, 1992, 0, false, false, false),
        NpcKind::Butterfly => (false, 1994, 0, false, false, false),
        NpcKind::Worm => (true, 2002, 0, false, false, false),
        NpcKind::LightningBug => (false, 2004, 0, false, false, false),
        NpcKind::Snail => (false, 2006, 0, false, false, false),
        NpcKind::GlowingSnail => (false, 2007, 0, false, false, false),
        NpcKind::Frog => (false, 2121, 0, false, false, false),
        NpcKind::Duck => (false, 2122, 0, false, false, false),
        NpcKind::Duck2 => (false, 2122, 0, false, false, false),
        NpcKind::DuckWhite => (false, 2123, 0, false, false, false),
        NpcKind::DuckWhite2 => (false, 2123, 0, false, false, false),
        NpcKind::ScorpionBlack => (false, 2156, 0, false, false, false),
        NpcKind::Scorpion => (false, 2157, 0, false, false, false),
        NpcKind::TruffleWorm => (false, 2673, 4, false, false, true),
        NpcKind::TruffleWormDigger => (false, 2673, 4, false, true, true),
        NpcKind::Grasshopper => (true, 2740, 0, false, false, false),
        NpcKind::ChatteringTeethBomb => (false, 0, 0, false, false, false),
        NpcKind::CultistArcherBlue | NpcKind::CultistArcherWhite => (false, 0, 0, true, false, false),
        NpcKind::ArmedZombie => (false, 0, 0, false, false, false),
        _ => panic!("no SetDefaults pin for {kind:?}"),
    };
    assert_eq!(kind.is_friendly(), friendly, "{kind:?} SetDefaults friendly");
    assert_eq!(
        crate::bug_net::catch_item(kind.cs_id() as i32, 1.0),
        catch_item,
        "{kind:?} catchItem"
    );
    assert_eq!(crate::bestiary_data::rarity(kind.cs_id() as i32), rarity, "{kind:?} rarity");
    assert_eq!(kind.lava_immune(), lava_immune, "{kind:?} lavaImmune");
    assert_eq!(shell.live_lava_immune, lava_immune, "{kind:?} spawn lavaImmune");
    assert_eq!(kind.no_tile_collide(), no_tile_collide, "{kind:?} noTileCollide");
    assert_eq!(
        shell.dont_take_damage_from_hostiles, dont_hostiles,
        "{kind:?} dontTakeDamageFromHostiles"
    );
    assert_eq!(kind.ai_style(), ai, "{kind:?} aiStyle");
    assert_eq!(kind.size(), (w, h), "{kind:?} size");
    assert_eq!(shell.size(), (w, h), "{kind:?} npc size");
    assert_eq!(kind.contact_damage(), dmg, "{kind:?} damage");
    assert_eq!(shell.defense(), def, "{kind:?} defense");
    assert_eq!(kind.max_hp(), life, "{kind:?} lifeMax");
    assert_eq!(shell.hp, life, "{kind:?} spawn hp");
    assert_eq!(shell.knock_back_resist(), kb, "{kind:?} kb");
    assert_eq!(shell.value(), value, "{kind:?} value");
    assert_eq!(kind.hit_sound(), Some(hit), "{kind:?} hit sound");
    assert_eq!(kind.death_sound(), Some(death), "{kind:?} death sound");
    // The protocol id round-trips (the S1-F-1 bijection).
    assert_eq!(NpcKind::from_u16(kind.to_u16()), Some(kind), "{kind:?} round-trip");
    // The bestiary resolution: the four Hide=true variants (Duck2 363,
    // DuckWhite2 365, TruffleWormDigger 375, CultistArcherWhite 380) have
    // no `ENTRIES` row in 1.4.6.2 (`GetExclusions` skips every Hide row,
    // `BestiaryDatabaseNPCsPopulator.cs:784-800`, and `ContentSamples.
    // ModifyNPCIds` never remaps their credit ids, `ContentSamples.cs:949-
    // 1067`), so `try_entry_for_npc` returns None; every other pinned kind
    // resolves its entry (the `entry_for_npc` expect never panics).
    match crate::bestiary::try_entry_for_npc(kind, SlimeVariant::Blue) {
        Some(entry) => {
            // The s1_f_3 invariant: cs_id == the entry's net_id only when the
            // kind OWNS its entry. The Hide=true folded kinds (ArmedZombie
            // 430, Seagull2/Grebe2 etc.) keep their TRUE vanilla `NPC.type`
            // in `cs_id` (the AI/type gates read it) while the credit folds
            // onto the twin — the documented exemption the s1_f_3 walk applies.
            if entry.kind == kind {
                assert_eq!(kind.cs_id() as i32, entry.net_id, "{kind:?} cs_id == entry net");
            }
        }
        None => {
            assert!(
                matches!(
                    kind,
                    NpcKind::Duck2
                        | NpcKind::DuckWhite2
                        | NpcKind::TruffleWormDigger
                        | NpcKind::CultistArcherWhite
                ),
                "{kind:?} must resolve a bestiary entry"
            );
            assert!(
                !crate::bestiary::has_entry(kind, SlimeVariant::Blue),
                "{kind:?} is Hide=true and has no ENTRIES row"
            );
        }
    }
}

// ---- batch 1: the five critters 355-359 (`NPC.cs:13557-13626`) ----

#[test]
fn w4_f18_firefly_355_full_row() {
    // `NPC.cs:13557-13570` — 10x10, aiStyle 64, dmg 0, def 0, lifeMax 5,
    // noGravity, kb 1 (the class default), value 0, NPCHit1/NPCDeath1.
    pin(NpcKind::Firefly, 355, 64, 10.0, 10.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Firefly.cs_id(), 355);
    assert!(NpcKind::Firefly.no_gravity(), "the strike-time noGravity (kb 1)");
}

#[test]
fn w4_f18_butterfly_356_full_row() {
    // `NPC.cs:13571-13584` — 10x10, aiStyle 65, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 1994 + the colour style.
    pin(NpcKind::Butterfly, 356, 65, 10.0, 10.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Butterfly.cs_id(), 356);
    assert!(NpcKind::Butterfly.no_gravity());
}

#[test]
fn w4_f18_worm_357_full_row() {
    // `NPC.cs:13585-13598` — 10x4, aiStyle 66, the zero-stat row, friendly,
    // kb 1, value 0, NPCHit1/NPCDeath1, catchItem 2002. NO noGravity.
    pin(NpcKind::Worm, 357, 66, 10.0, 4.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Worm.cs_id(), 357);
    assert!(!NpcKind::Worm.no_gravity(), "the grounded crawler");
}

#[test]
fn w4_f18_lightning_bug_358_full_row() {
    // `NPC.cs:13599-13612` — 12x12, aiStyle 64, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2004, the teal glow.
    pin(NpcKind::LightningBug, 358, 64, 12.0, 12.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::LightningBug.cs_id(), 358);
    assert!(NpcKind::LightningBug.no_gravity());
}

#[test]
fn w4_f18_snail_359_full_row() {
    // `NPC.cs:13613-13626` — 12x12, aiStyle 67, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2006, noGravity.
    pin(NpcKind::Snail, 359, 67, 12.0, 12.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Snail.cs_id(), 359);
    assert!(NpcKind::Snail.no_gravity());
}

// ---- batch 2: the five critters 360-364 (`NPC.cs:13627-13688`) ----

#[test]
fn w4_f18_glowing_snail_360_full_row() {
    // `NPC.cs:13627-13640` — 14x14, aiStyle 67, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2007, the blue glow.
    pin(NpcKind::GlowingSnail, 360, 67, 14.0, 14.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::GlowingSnail.cs_id(), 360);
    assert!(NpcKind::GlowingSnail.no_gravity());
}

#[test]
fn w4_f18_frog_361_full_row() {
    // `NPC.cs:13641-13652` — 12x10, aiStyle 7 (the town-critter path), the
    // zero-stat row, kb 1, value 0, NPCHit1/NPCDeath1, catchItem 2121.
    pin(NpcKind::Frog, 361, 7, 12.0, 10.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Frog.cs_id(), 361);
    assert!(!NpcKind::Frog.no_gravity(), "the grounded town critter");
}

#[test]
fn w4_f18_duck_362_full_row() {
    // `NPC.cs:13653-13664` — 22x26, aiStyle 7, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2122.
    pin(NpcKind::Duck, 362, 7, 22.0, 26.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Duck.cs_id(), 362);
}

#[test]
fn w4_f18_duck2_363_full_row() {
    // `NPC.cs:13665-13676` — 28x22, aiStyle 68, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2122. Hide=true: no bestiary
    // entry of its own (`ModifyNPCIds` never remaps 363), while `cs_id`
    // keeps the true NPC.type 363; the draw sheet keeps 363.
    pin(NpcKind::Duck2, 363, 68, 28.0, 22.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Duck2.cs_id(), 363, "the true NPC.type (the credit folds)");
    assert_eq!(crate::render::entities::texture_net_id(NpcKind::Duck2), 363, "the own draw sheet");
}

#[test]
fn w4_f18_duck_white_364_full_row() {
    // `NPC.cs:13677-13688` — 22x26, aiStyle 7, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2123.
    pin(NpcKind::DuckWhite, 364, 7, 22.0, 26.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::DuckWhite.cs_id(), 364);
}

// ---- batch 3: the five critters 365-375 (`NPC.cs:13689-13835`) ----

#[test]
fn w4_f18_duck_white2_365_full_row() {
    // `NPC.cs:13689-13700` — 28x22, aiStyle 68, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2123. Hide=true: no bestiary
    // entry of its own (`ModifyNPCIds` never remaps 365), while `cs_id`
    // keeps 365; the draw sheet keeps 365.
    pin(NpcKind::DuckWhite2, 365, 68, 28.0, 22.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::DuckWhite2.cs_id(), 365, "the true NPC.type (the credit folds)");
    assert_eq!(crate::render::entities::texture_net_id(NpcKind::DuckWhite2), 365);
}

#[test]
fn w4_f18_scorpion_black_366_full_row() {
    // `NPC.cs:13701-13712` (the shared 366/367 arm) — 26x18, aiStyle 7, the
    // zero-stat row, kb 1, value 0, NPCHit1/NPCDeath1, catchItem 2156.
    pin(NpcKind::ScorpionBlack, 366, 7, 26.0, 18.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::ScorpionBlack.cs_id(), 366);
}

#[test]
fn w4_f18_scorpion_367_full_row() {
    // `NPC.cs:13701-13712` — 26x18, aiStyle 7, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2157 (2156 + type - 366).
    pin(NpcKind::Scorpion, 367, 7, 26.0, 18.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Scorpion.cs_id(), 367);
}

#[test]
fn w4_f18_truffle_worm_374_full_row() {
    // `NPC.cs:13802-13816` — 20x10, aiStyle 66, the zero-stat row, kb 1,
    // value 0, NPCHit1/NPCDeath1, catchItem 2673, rarity 4,
    // dontTakeDamageFromHostiles. NOT friendly (the head default).
    pin(NpcKind::TruffleWorm, 374, 66, 20.0, 10.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::TruffleWorm.cs_id(), 374);
    assert!(!NpcKind::TruffleWorm.no_gravity(), "the grounded crawler");
}

#[test]
fn w4_f18_truffle_worm_digger_375_full_row() {
    // `NPC.cs:13817-13835` — 10x10, aiStyle 6 (the lone worm head), the
    // zero-stat row, kb 0, value 0, NPCHit1/NPCDeath1, catchItem 2673,
    // rarity 4, noGravity/noTileCollide/behindTiles. Hide=true: no bestiary
    // entry of its own (`ModifyNPCIds` never remaps 375), while `cs_id`
    // keeps 375; the draw sheet keeps 375. The
    // strike-time `no_gravity` carries the true `:13827` row (the kb-0
    // strike never reaches the Y-pop, so the flag is inert either way).
    pin(NpcKind::TruffleWormDigger, 375, 6, 10.0, 10.0, 0, 0, 5, 0.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::TruffleWormDigger.cs_id(), 375, "the true NPC.type (the credit folds)");
    assert_eq!(crate::render::entities::texture_net_id(NpcKind::TruffleWormDigger), 375);
    assert!(NpcKind::TruffleWormDigger.no_gravity(), "the :13827 noGravity row");
    assert!(NpcKind::TruffleWormDigger.behind_tiles(), "the behindTiles row");
    assert!(NpcKind::TruffleWormDigger.is_worm(), "the AI_006 lone head");
    assert!(!NpcKind::TruffleWormDigger.is_worm_head(), "no chain (the StardustWormHead precedent)");
    assert_eq!(NpcKind::TruffleWormDigger.worm_tunables(), (6.0, 0.15), "the :51730 tunables");
}

// ---- batch 4: the five kinds 377-430 (`NPC.cs:13851-13895` / `:8652`) ----

#[test]
fn w4_f18_grasshopper_377_full_row() {
    // `NPC.cs:13851-13864` — 14x10, aiStyle 1 (the slime hop machine), the
    // zero-stat row, friendly, kb 1, value 0, NPCHit1/NPCDeath1, catchItem
    // 2740.
    pin(NpcKind::Grasshopper, 377, 1, 14.0, 10.0, 0, 0, 5, 1.0, 0.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::Grasshopper.cs_id(), 377);
    assert!(!NpcKind::Grasshopper.no_gravity(), "the grounded hopper");
}

#[test]
fn w4_f18_chattering_teeth_bomb_378_full_row() {
    // `NPC.cs:13865-13878` — 20x26, aiStyle 41, dmg 120, def 30, lifeMax
    // 200, kb 0.5, value 450, NPCHit1/NPCDeath1.
    pin(NpcKind::ChatteringTeethBomb, 378, 41, 20.0, 26.0, 120, 30, 200, 0.5, 450.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::ChatteringTeethBomb.cs_id(), 378);
}

#[test]
fn w4_f18_cultist_archer_blue_379_full_row() {
    // `NPC.cs:13879-13895` — 18x40, aiStyle 3, dmg 45, def 14, lifeMax 210,
    // kb 0.55, value 1000, NPCHit1/NPCDeath1, lavaImmune, chaseable false,
    // netAlways.
    pin(NpcKind::CultistArcherBlue, 379, 3, 18.0, 40.0, 45, 14, 210, 0.55, 1000.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::CultistArcherBlue.cs_id(), 379);
    let shell = Npc::new(NpcKind::CultistArcherBlue, 0.0, 0.0, 1, 0.0);
    assert!(!shell.chaseable, "the chaseable = false row");
    assert!(crate::app::App::npc_net_always(379), "the :13893 netAlways = true row");
    // `NPC.cs:59759` puts 379/380 in the AI_003 shooter block, whose
    // movement tail defaults `num181 = 1f`, `num182 = 0.07f`,
    // `num183 = 0.8f` (`:60409-60411`; no 379/380 override in the
    // `:60412-60448` ladder): `velocity.X += 0.07` toward the facing up
    // to `±1f` (`:60467-60482`), and a grounded over-cap tick brakes
    // `velocity *= 0.8` (`:60460-60466`). `update_cultist_archer` carries
    // the tail directly — drive live walk ticks to pin the ramp, the cap
    // and the brake.
    let w = tr_core::World::new("w".into(), 100, 100);
    let mut player = crate::player::Player::spawn(&w);
    player.x = 400.0;
    player.y = 300.0;
    player.stealth = 0.0;
    player.item_animation_active = false;
    let mut archer = Npc::new(NpcKind::CultistArcherBlue, 100.0, 100.0, 1, 0.0);
    archer.hp = archer.max_hp;
    let mut rng = tr_core::UnifiedRandom::new(0);
    archer.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
    // `NPC.cs:60467-60474` — the first walk tick from rest accelerates by
    // num182 = 0.07 toward ±num181 = 1f (not an instant snap to 1.0).
    assert!((archer.vx - 0.07).abs() < 1e-6, "the first walk tick accelerates by 0.07: {}", archer.vx);
    // The ramp keeps adding num182 and clamps at ±1f (tick 15: 14 x 0.07
    // = 0.98 -> +0.07 = 1.05 -> clamped to 1.0).
    for tick in 2..=15 {
        archer.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        let want = (0.07 * tick as f32).min(1.0);
        assert!(
            (archer.vx - want).abs() < 1e-5,
            "walk tick {tick}: vx {} != {want}",
            archer.vx
        );
    }
    assert_eq!(archer.vx, 1.0, "the ±1f cap holds at tick 15");
    // `NPC.cs:60460-60465` — an over-cap grounded tick brakes velocity by
    // num183 = 0.8 (both components).
    archer.vx = 2.0;
    archer.vy = 0.0;
    archer.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
    assert!((archer.vx - 1.6).abs() < 1e-5, "the over-cap brake is x0.8: {}", archer.vx);
}

#[test]
fn w4_f18_cultist_archer_white_380_full_row() {
    // `NPC.cs:13879-13895` (the shared 379/380 arm) — 18x40, aiStyle 3,
    // dmg 45, def 14, lifeMax 210, kb 0.55, value 1000, NPCHit1/NPCDeath1,
    // lavaImmune, chaseable false, netAlways. Hide=true: no bestiary entry
    // of its own (`ModifyNPCIds` never remaps 380), while `cs_id` keeps
    // 380; the draw sheet keeps 380.
    pin(NpcKind::CultistArcherWhite, 380, 3, 18.0, 40.0, 45, 14, 210, 0.55, 1000.0, "NPC_Hit_1", "NPC_Killed_1");
    assert_eq!(NpcKind::CultistArcherWhite.cs_id(), 380, "the true NPC.type (the credit folds)");
    assert_eq!(crate::render::entities::texture_net_id(NpcKind::CultistArcherWhite), 380);
    let shell = Npc::new(NpcKind::CultistArcherWhite, 0.0, 0.0, 1, 0.0);
    assert!(!shell.chaseable);
    assert!(crate::app::App::npc_net_always(380), "the :13893 netAlways = true row");
}

#[test]
fn w4_f18_armed_zombie_430_full_row() {
    // `NPC.cs:8652-8664` — 18x40, aiStyle 3 (the charge family), dmg 14,
    // def 6, lifeMax 45, kb 0.5, value 60, NPCHit1/NPCDeath2.
    pin(NpcKind::ArmedZombie, 430, 3, 18.0, 40.0, 14, 6, 45, 0.5, 60.0, "NPC_Hit_1", "NPC_Killed_2");
    assert_eq!(NpcKind::ArmedZombie.cs_id(), 430);
    assert_eq!(NpcKind::ArmedZombie.ai3_walk_speed(), Some(1.0), "the charge cap");
    // The 430 has NO DebuffImmunitySets row (the null-row else-branch) —
    // not immune to the Confused debuff 31 (the critters above are).
    let buffs = crate::npc_buffs::NpcBuffs::for_kind(NpcKind::ArmedZombie);
    assert!(!buffs.buff_immune[31], "no Confused immunity");
}

// ---- the roster-level invariants the twenty kinds feed ----

#[test]
fn w4_f18_the_twenty_kinds_round_trip_and_resolve() {
    // Every one of the twenty kinds round-trips its protocol id, resolves
    // its bestiary entry (the four Hide=true variants resolve none — see
    // below), and keeps its FindFrame inside its vanilla strip
    // (the M4-NPC-3t invariant, the per-kind frame counts).
    let kinds = [
        NpcKind::Firefly, NpcKind::Butterfly, NpcKind::Worm, NpcKind::LightningBug, NpcKind::Snail,
        NpcKind::GlowingSnail, NpcKind::Frog, NpcKind::Duck, NpcKind::Duck2, NpcKind::DuckWhite,
        NpcKind::DuckWhite2, NpcKind::ScorpionBlack, NpcKind::Scorpion, NpcKind::TruffleWorm, NpcKind::TruffleWormDigger,
        NpcKind::Grasshopper, NpcKind::ChatteringTeethBomb, NpcKind::CultistArcherBlue, NpcKind::CultistArcherWhite, NpcKind::ArmedZombie,
    ];
    for kind in kinds {
        assert_eq!(NpcKind::from_u16(kind.to_u16()), Some(kind), "{kind:?} round-trip");
        // 1.4.6.2: the four Hide=true variants (Duck2 363, DuckWhite2 365,
        // TruffleWormDigger 375, CultistArcherWhite 380) are excluded from
        // `ENTRIES` (`GetExclusions`) and `ContentSamples.ModifyNPCIds`
        // never remaps their credit ids (`ContentSamples.cs:949-1067`), so
        // they resolve no entry; the other sixteen do.
        let no_entry = matches!(
            kind,
            NpcKind::Duck2
                | NpcKind::DuckWhite2
                | NpcKind::TruffleWormDigger
                | NpcKind::CultistArcherWhite
        );
        assert_eq!(
            crate::bestiary::try_entry_for_npc(kind, SlimeVariant::Blue).is_some(),
            !no_entry,
            "{kind:?} resolves an entry"
        );
        if no_entry {
            assert!(
                !crate::bestiary::has_entry(kind, SlimeVariant::Blue),
                "{kind:?} has no own ENTRIES row"
            );
        }
        let rows = crate::render::entities::npc_rows(crate::render::entities::texture_net_id(kind));
        let mut n = Npc::new(kind, 0.0, 0.0, 1, 0.0);
        // The butterfly's colour-bank input is `ai[2]` (1..8 in vanilla,
        // `NPC.cs:72739-72750`); a fresh Npc leaves it 0, which is outside
        // vanilla and would index below the sheet. Pin the valid minimum.
        n.ai[2] = 1.0;
        // A few velocity/state samples — the frame must stay in-strip.
        for (vx, vy) in [(0.0, 0.0), (2.5, 0.0), (-2.5, 0.0), (0.0, 3.0), (0.0, -3.0)] {
            n.vx = vx;
            n.vy = vy;
            n.frame = 0;
            n.frame_counter = 0.0;
            for _ in 0..24 {
                n.find_frame();
                assert!(n.frame < rows, "{kind:?} row {} of {rows}", n.frame);
            }
        }
    }
}
