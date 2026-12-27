#![recursion_limit = "512"]
// The retail game is a Windows-subsystem `WinExe` (`Terraria.csproj:5`), so a
// release Windows build hides its console; `--features debug` keeps it for logs.
#![cfg_attr(all(windows, not(feature = "debug")), windows_subsystem = "windows")]

//! Terraria-Rust: Vulkan renderer prototype for a native reimplementation.

/// The original game version this port tracks. Cargo's SemVer form is
/// `1.4.6+2` (four numeric components are not valid SemVer); user-visible
/// strings and the exe's VERSIONINFO carry the full `1.4.6.2`.
pub const GAME_VERSION: &str = "1.4.6.2";


mod accessory_defense;
mod ammo;
mod bow_launch;
mod gun_launch;
mod angler;
mod armor_sets;
mod app;
mod assets;
mod achievements;
mod achievements_data;
mod accessory_combat;
mod audio;
mod bank;
mod void_lens;
mod banners;
mod bestiary;
mod bestiary_data;
mod bestiary_filter;
mod bestiary_roster;
mod bestiary_sorting_ids;
mod bestiary_tags;
mod biome;
mod boss_bags;
mod fishing_crates;
mod misc_bags;
mod npc_death_heals;
mod presents;
mod buff_effects;
mod buff_effects_frame;
mod buff_effects_misc;
// `buff_effects_summons` (S1-E-7 wave D / W4-c18): its pure `SummonEffects`
// table stays unwired and the live `player.rs::update_summon_buff_arms` /
// `SUMMON_BUFF_ARMS` path (`Player.cs:10537-11050` — 62 at :10537, the
// 49..161 keep-alives from :10561, 216 at :10772) stays authoritative, but
// the companion decision cores (`abigail_status_decision` /
// `storm_tiger_status_decision`, `Player.cs:12274-12354`) are now consumed by
// the live `player.rs::update_abigail_status` / `update_storm_tiger_status`
// (incl. `STORM_TIGER_IDS` at the `player.rs` call), so the module must
// stay compiled.
mod buff_effects_summons;
mod buff_effects_orbs;
// `buff_effects_potions_sets` (S1-E-7 wave C second block, c17) is a
// test-only census: its potion/armor-set tier arms are the duplicate
// `buff_effects_orbs.rs` / `buff_effects_boosters.rs` implementations
// already routed live from `buff_frame_wiring.rs:39-47`
// (`Player.cs:10318-10461`), so it is gated to `cfg(test)` like
// `buff_effects_tail` (its witnesses run, the dead table stays out of the
// production build) and the file stays on disk so the `anchors.txt:1105/1766`
// rows keep resolving.
#[cfg(test)]
mod buff_effects_potions_sets;
mod buff_effects_status;
mod buffs;
mod buff_effects_accessory;
mod buff_effects_boosters;
// `buff_effects_tail` (S1-E-7 wave H) is census-only: the dead accumulator and
// duplicate 396/62 arms were removed (audit 4), and the live 396/62 owners are
// `buff_effects_boosters.rs::apply_booster_effect_arm` (routed from
// `buff_frame_wiring.rs`'s `matches!(buff, 192 | 321 | 396 | 62)` arm). Gated
// to `cfg(test)` so the 40-id `TAIL_CENSUS` ownership witness still runs while
// the file stays on disk for the `anchors.txt` rows (`pub const TAIL_CENSUS`).
#[cfg(test)]
mod buff_effects_tail;
mod buff_frame_wiring;
mod buff_inferno_aura;
mod bug_net;
mod chat;
mod chest;
mod cloud;
mod collision;
mod combat_text;
#[cfg(feature = "debug")]
mod debug_panel;
mod death;
mod drawdata_cases_a;
mod drawdata_cases_b;
mod dust_draw;
mod dust_lights;
mod dust_lights_b;
mod dye;
mod emotes;
mod env;
mod entity_lights;
mod gore_lights;
mod item_lights;
mod npc_lights;
mod npc_lights_c;
mod npc_lights_a;
mod npc_lights_b;
mod player_lights;
mod player_lights_b;
mod proj_ai_lights;
mod proj_lights;
mod proj_lights_a;
mod tile_lights;
mod eoc_fight;
mod input_map;
mod input_profiles;
mod inv;
mod house_banners;
mod golf_ui;
mod loadout;
mod luck;
mod torch_god;
mod projectile_ai_torch_god;
// W4-f33 — the Torch God's Favor (5043) permanent-upgrade use path
// (ItemCheck_UseTorchGodsFavor, Player.cs:45698-45715), wired at the
// ItemCheck_OwnerOnlyCode permanent-item seam (Player.cs:43864).
mod torch_god_favor_use;
mod wiring_stub;
mod yoyo_string;
// W4-d16 — the kite string + tail geometry (`Main.DrawKite`,
// `Main.cs:38135`): the pure-math half of the aiStyle-160 draw.
mod kite_string;
mod item;
mod item_dust;
mod itemdata;
mod item_sorting;
mod quick_stack;
mod sortdata;
mod lang;
mod lang_tables;
mod loot_db;
mod loot_db_gen;
mod map;
mod map_layers;
mod map_npc_icons;
mod map_player_icons;
mod map_sections;
// W4-g11: the Main.cs `Dust.NewDust*` sites, batch 1 of 3 — `snowing()`
// (Main.cs:13297) + the `TeleportEffect` App-level dispatcher/seams,
// per the claim doc (docs/research/64-dust-main-sites-claims.md) and the
// union-exec (docs/research/116-teleport-reconcile.md).
mod main_dust;
// W4-g11 union-exec (research/116 keep-one): the surviving
// `Main.TeleportEffect` body — g61's widest-11 arms adapted per-hunk +
// the wired `NPC.UpdateNPC_TeleportVisuals` decay.
mod teleport_dust;
// W4-g23: the Main.cs PlaySound census batch 3 (sites 181-271 of 271,
// :49734-:66248) — the DrawMenu inline-cue census (the rows are landed, the
// per-site cue seam is g22's in-flight Menu::pending_cue) + the tail sites'
// pure cue-decision halves (colour/volume hover ticks, star-game hit pair,
// click-pan toggle, unity-map hover, fullscreen-map close, NewText tail,
// SelectPlayer/password/IP arms). Code-only — witnesses written not run.
mod main_sounds_batch3;
mod melee_swing;
mod menu;
mod minecart;
mod main_dust_b;
mod mount;
mod mount_dust;
mod net;
mod npc;
mod npc_scaling;
mod npc_glow;
mod npc_chat;
mod npc_dust;
mod npc_pet_exchange;
mod player_petting;
mod party_hat;
mod event_skies;
mod npc_death_dust;
mod npc_names;
mod npc_spatial;
mod revenge;
mod npc_ai;
mod npc_ai_prime_limbs;
mod npc_ai_style64;
mod npc_ai_style65;
// W4-f18 first-20 port: the Butterfly 356's AI_065 machine (NPC.cs:
// 44896-45119) — the style-axis 65 arm claims it (npc.rs).
// W4-f18 batch 2: the town-CRITTER path of AI_007 (`AI_007_TownEntities`,
// NPC.cs:53578, the TownCritter subset) — the Frog 361 / Duck 362 / DuckWhite 364 ride
// the style-axis 7 arm (npc.rs); the full town machine stays unwired.
mod npc_ai_town_critter;
// W4-f18 first-20 port: the stat witnesses for the twenty kinds 355-380
// + 430 (the census doc's first-20 list). WRITTEN NOT RUN (code-only).
mod npc_w4_f18_witnesses;
mod npc_ai_style70;
mod npc_ai_frost_boss_b;
mod npc_ai_frost_boss;
mod npc_ai_frost_mob_b;
mod npc_ai_frost_mob;
mod npc_ai_caster;
mod npc_ai_town;
mod npc_ai3_speeds;
// S1-D-3z (zombie fighter audit): the AI_003 obstacle scan tail
// (NPC.cs:59831-60284) + the Drippler's aiStyle-22 machine.
mod npc_ai_fighter_scan;
// W4-d22 (NPC aiStyle 3): the shared AI_003_Fighters core — the
// walk/jump/fall/knockback/door-bash phases for the plain-walker family.
mod npc_ai_style3;
mod npc_ai_drippler;
mod npc_ai_dungeon_shooter;
// W4-c9: the gold town-critters' AI_007 wander/hop subset (GoldBunny 443 /
// GoldFrog 445 / GoldMouse 447) - the TownCritter walk core, the housing/
// danger states deferred (see the module doc).
mod npc_ai_critter;
mod npc_ai_ghost;
mod npc_ai_blood_squid;
mod npc_ai_poltergeist;
mod npc_ai_pumpkin_boss;
mod npc_ai_unicorn;
// W4-c40 — the Sand Elemental's aiStyle-102 machine (UNWIRED, the d41
// roster wave owns the kind row; the style73 precedent).
mod npc_ai_sand_elemental;
mod npc_ai_style10;
mod npc_ai_style14;
mod npc_ai_style16;
mod npc_ai_style17;
mod npc_ai_style18;
mod npc_ai_style19;
mod npc_ai_style20;
mod npc_ai_style24;
mod npc_ai_style28;
mod npc_ai_style29;
mod npc_ai_style33;
mod npc_ai_style37;
mod npc_ai_style39;
mod npc_ai_style68;
// W4-e26: the aiStyle-115 ladybug flight (AI_115_LadyBugs, kinds 604/605).
mod npc_ai_style115;
mod npc_ai_unicorn_b;
mod npc_ai_style27;
mod npc_ai_fishron;
// S1-D-3 empress: the Empress of Light machine (aiStyle 120, kind 636).
// WIRED by W4-d125: the NpcKind row + the aiStyle-120 axis arm +
// the request drains (see the module doc + docs/ANALYSIS.md "Empress of
// Light's machine" / "The empress wiring (W4-d125)").
mod npc_ai_empress;
// W4-d125: the Prismatic Lacewing (661) — AI_065's 661 branch, the
// release gate + the death-spawn chain (docs/ANALYSIS.md, same entry).
mod npc_ai_lacewing;
mod npc_ai_plantera;
// S1-D-3-plantera-minions (rescoped): the hook-centroid anchor seam
// (NPC.cs:31743-31762), UNWIRED - the merge union feeds it into
// npc_ai_plantera.rs's hook_anchor parameter (docs/ANALYSIS.md "The
// Plantera hook-centroid anchor"). The 263/264/265 machines themselves
// ride the sibling npc_ai_style52/53/50 branches.
mod npc_ai_plantera_anchor;
mod npc_ai_style41;
// S1-D-3 (aiStyle-42): UNWIRED Lost Girl machine - the kind-table rows +
// dispatch arm are the family's merge step (see the module doc).
mod npc_ai_style42;
mod npc_ai_style43;
// S1-D-3 (aiStyle-44): UNWIRED flying-fish / flying-antlion swimmer
// family - the four kind rows + dispatch claim are the wiring round
// (see the module doc).
mod npc_ai_style44;
// S1-D-3 (aiStyle-46): UNWIRED Golem-head machine - the kind-arm swap +
// style-axis claim are the golem family's merge step (see the module doc).
mod npc_ai_style46;
mod npc_ai_style49;
mod npc_ai_style50;
mod npc_ai_style52;
mod npc_ai_style53;
mod npc_ai_style55;
mod npc_ai_style56;
mod npc_ai_style59;
// S1-D-3 (aiStyle-67): UNWIRED snail wall-crawler machine (359/360/655) -
// no NpcKind yet; the kind-wave wiring is the S1-D-3 merge step.
mod npc_ai_style67;
// S1-D-3 (aiStyle-66): UNWIRED crawling-critter family (Worm 357 /
// TruffleWorm 374 / GoldWorm 448 / 484-487 / Maggot 606) - the kind rows
// + style-axis arm are the family's merge step (see the module doc).
mod npc_ai_style66;
// W4-c10 roster tail — the d30 butterfly module (aiStyle 65, the
// GoldButterfly 444 wiring) + the d38 TownCritter wander/hop subset
// (the GoldBunny/GoldFrog/GoldMouse 443/445/447).
mod npc_ai_style72;
mod npc_ai_style73;
mod npc_ai_style74;
mod npc_ai_style75;
// W4-d31 (research/25 row 83): UNWIRED cultist-ritual family (the
// CultistTablet 437 / CultistDevote 438, NPC.cs:36757-36925) - the kind
// rows + the style-axis arm are the roster wave's merge step (the
// npc_ai_style73 precedent; see the module doc).
// W4-d31 (research/25 row 83): the cultist-ritual family (the
// CultistTablet 437 / CultistDevote 438, NPC.cs:36757-36925) - WIRED on
// the style axis (the d10 activation contract: npc.rs's 83 arm + the
// world_sim pooled branch + the ritual link/spawn/526-owner-re-pin
// passes); the 437/438 kinds ride the roster wave (W4-d40 7fec14aa), so
// the dispatch is dormant until they merge (see the module doc).
mod npc_ai_style83;
mod npc_ai_style86;
// W4-d32 style 87: WIRED Big Mimic machine (NPC.cs:37471-37826) -
// the BigMimicCorruption/Crimson/Hallow/Jungle kinds (473-476) and the
// 87 axis arm (npc.rs::axis_style87) are live (see the module doc).
mod npc_ai_style87;
// W4-d32 style 88: UNWIRED Mothron machine (NPC.cs:38238-38768) -
// the 477 kind + the axis arm wait on the roster wave (the style86
// precedent; see the module doc).
mod npc_ai_style88;
// W4-d32 style 89: WIRED Mothron Egg machine (NPC.cs:38352-38393) -
// the 478 kind (NpcKind::MothronEgg) + the 89 axis arm
// (npc.rs::axis_style89) are live; the Transform(479) drain resolves
// NpcKind::MothronSpawn (see the module doc).
mod npc_ai_style89;
// W4-d32 style 90: UNWIRED Mothron Spawn machine (NPC.cs:38394-38628) -
// the 479 kind + the axis arm wait on the roster wave (the style86
// precedent; see the module doc).
mod npc_ai_style90;
// W4-d32 style 91: UNWIRED Granite Flyer machine (NPC.cs:38629-38809) -
// the 483 kind + the axis arm wait on the roster wave (the style86
// precedent; see the module doc).
mod npc_ai_style91;
// W4-d32 style 92: UNWIRED Target Dummy machine (NPC.cs:38810-38857) -
// the 488 kind + the axis arm wait on the roster wave (the style86
// precedent; see the module doc).
mod npc_ai_style92;
// W4-d33 (research/25 rows 99-127): the MISSING aiStyle band's unwired
// pure machines, one module per style (the npc_ai_style73 precedent).
mod npc_ai_style99;
mod npc_ai_style100;
mod npc_ai_style101;
mod npc_ai_style102;
mod npc_ai_style103;
mod npc_ai_style104;
mod npc_ai_style111;
mod npc_ai_style112;
mod npc_ai_style113;
mod npc_ai_style114;
mod npc_ai_style116;
mod npc_ai_style117;
mod npc_ai_style118;
mod npc_ai_style119;
mod npc_ai_style121;
mod npc_ai_style122;
mod npc_ai_style125;
mod npc_ai_style126;
mod npc_ai_style127;
mod npc_ai_wyvern;
mod npc_ai_style9;
// W4-d23 (aiStyle-13): UNWIRED man-eater family (43/56/101/175/259/260,
// NPC.cs:22741-22979) - the six kinds + the axis claim are the wiring
// step (the npc_ai_style17/20 precedent).
mod npc_ai_style13;
// W4-d36 E4 item 4: UNWIRED aiStyle-5 tail arms (the Moth wet buoyancy
// NPC.cs:50726-50738 + the Hornet family's stinger volley :50739-50812) -
// the wiring point (ai_005_hover_family's rng thread) is the follow-up
// edit; the projectile-side infrastructure (STINGER 55 row + rider +
// timed-shot list) IS live (see the module doc + docs/research/110).
mod npc_ai_style5;
// W4-f2 closeout (research/94 §10) — the tail census's two UNCLAIMED
// sites' pure staged decisions (the Medusa gaze + the BigMimic reflect).
// The merge fold (research/94 §4/§15): e9's npc_water_collision module
// DROPPED — f2's water_collision_sounds pass is the superset keeper.
mod npc_sounds_tail;
mod npc_ai_style30;
mod npc_ai_style31;
mod npc_ai_style32;
mod npc_ai_style40;
mod npc_ai_bat;
mod npc_ai_eye;
mod npc_ai_golem;
mod npc_ai_slime;
// I1-2 — the `UpdateNPC` post-AI friendly block: NPC-vs-NPC hostile damage
// (`GetHurtByOtherNPCs`/`BeHurtByOtherNPC` + the Dryad ward/bee reflect),
// `CheckLifeRegen` and `CheckDrowning`.
mod npc_ai_other;
// S1-D-3 cultist / W4-c1: WIRED Lunatic Cultist machine (AI_084, 439) -
// the aiStyle-84 axis arm (npc.rs::ai_084_cultist) claims the dispatch;
// the old update_lunatic_cultist stub is retired. The 440 clone has no
// port kind (solo path); states 4/7/8 deferred, see the module doc.
mod npc_ai_cultist;
// S1-D-3 (B-6a): UNWIRED pillar machine (aiStyle 94) - the dispatch swap
// + the checkDead intercept are the wiring wave; R72 wires the 629
// shield-chip seams (see the module doc).
mod npc_ai_pillar;
mod npc_ai_style71;
mod npc_target;
// W4-c10 sweep — NPC.TransformVisuals (NPC.cs:80963-81033): the
// transform-visuals draw census + the Item8 cue intent; the eight
// waterfowl pairs are VISUALLY SILENT (the census verdict, witnessed).
mod npc_transform_visuals;
// W4-d55 (gore table wave A): UNWIRED NPC.HitEffect per-NPC gore table —
// the first 30 death sites (NPC.cs:81660-81941); the StrikeNPC_Inner
// dispatch claim is the wiring wave (the npc_ai_style39 precedent).
mod npc_hit_effect_a;
// W4-g62 — the NPC HIT dust lane: NPC.HitEffect's LIVE per-kind dust
// arms (NPC.cs:81654-89834) reached from StrikeNPC_Inner's :81488 tail;
// the strike captures a HitDustSnapshot, update_npcs drains it on the
// UpdateNPCs stream through the verbatim DustPool::new_dust (the death
// halves are g59/g60's, the spawn dust g61's, the sounds c13's).
mod npc_hit_dust;
mod npc_ai_style21;
mod npc_ai_style22;
mod npc_ai_style23;
mod npc_ai_style25;
mod npc_ai_style26;
mod npc_buffs;
// Audit 4 c25349/c25350 — NPCDamageTracker / InvasionDamageTracker /
// BossDamageTracker (GameContent/NPCDamageTracker.cs): the invasion/moon
// trackers started by StartInvasion/startPumpkinMoon/startSnowMoon, the
// per-tick Update, BossKilled and the StrikeNPC AddDamage hooks feeding
// `/bossdamage`.
mod npc_damage_tracker;
// W4-g78 DOC-SWEEP lane 4: NPC.GetNPCColorTintedByBuffs (NPC.cs:92282-92401)
// + buffColor (:92244-92251) - the debuff tint chain whose last arm is the
// Hunter-potion floor. Wired at the render/entities.rs draw_npcs colour site;
// the friendly predicate stays f47's
// shimmer::appears_friendly_to_hunter_potion (keep-one, research/76).
mod npc_hunter_tint;
mod npc_findframe_a;
mod npc_findframe_b;
mod npc_findframe_mid2;
mod npc_findframe_c;
mod npc_findframe_high2;
// W4-g10 lane 3: the town pets' FindFrame arm (the humanoid-group body
// with the pet overrides, NPC.cs:68622-69655).
mod npc_findframe_pet;
mod npc_findframe_extra2;
mod npc_findframe_extra3;
mod npc_findframe_extra5;
mod npc_findframe_extra6;
mod npc_findframe_extra7;
mod npc_findframe_extra7b;
mod npc_findframe_extra7c;
mod npc_findframe_extra8;
mod npc_findframe_low1;
mod npc_findframe_low2;
mod npc_findframe_mid1;
mod npc_findframe_extra1;
mod npc_findframe_extra4;
mod npc_findframe_extra9;
mod npc_findframe_extra10;
mod npc_findframe_extra11;
mod npc_findframe_extra12;
mod npc_findframe_extra13;
mod npc_findframe_extra7d;
mod npc_findframe_extra7e;
mod npc_findframe_extra7f;
mod npc_findframe_extra7g;
mod npc_findframe_extra7h;
mod npc_findframe_extra7i;
mod npc_findframe_extra7j;
mod npc_findframe_extra7k;
// W4-f4 wave E: the 17 unclaimed out-of-HitEffect gore sites (research/211)
// — UNWIRED standalone machines, the hosts' wiring is the follow-up round.
mod npc_hit_effect_e;
// W4-g10 lane 3: the town pets' FindFrame arm (the humanoid-group body
// with the pet overrides, NPC.cs:68622-69655).
// W4-g6 wiring lane 1 — the FIRST-half unwired findframe waves'
// modules (the C#-slot order: extra2 84-181, mid2 166-180, extra3
// 182-219; the SECOND half 233+ rides W4-g7).
mod persist;
mod grapple;
mod gore_seam;
mod creative;
mod creative_sacrifices;
mod hair_window;
// W4-d122 shop currency: the Defender Medal wallet (CustomCurrencyManager/
// CustomCurrencySingleCoin) — the Tavernkeep's medal rows buy through it.
mod custom_currency;
mod happiness;
mod hotbar;
mod hurt_modifiers;
// S1-P-i10: the melee on-hit debuff infliction (Player.StatusToNPC,
// Player.cs:6502-6617) — wired at world_sim/editing.rs's pre-strike site.
mod melee_on_hit;
mod player;
// W4-d115 lane 19: the dodge family's DRAW maths (LegacyPlayerRenderer
// :433-467 afterimages + PlayerDrawLayers :2954-3024 shield pulses) —
// UNWIRED pure functions; the entities.rs draw claims are the follow-up
// round (the W4-g17 player_gore_c precedent; dust side g17-owned).
mod player_dodge_draw;
// W4-e1: the Player.cs `Dust.NewDust` sites' SECOND batch (the first 26 are
// W4-d51's `player_dust.rs`). The tick queues the box/velocity snapshot at the
// C# read moment; this module replays each site on the `UpdatePlayers` stream.
// Ledger: docs/research/64-dust-sites-player-2.md.
mod player_dust2;
mod player_file;
mod popup_text;
mod potions;
// W4-a6: the permanent power-up consumables — ItemCheck_UseLifeCrystal /
// UseManaCrystal (Player.cs:45274-45320) + the sibling Use* arms
// (:45192-45423). Wired into update_editing beside the boss-spawner block.
mod powerups;
// W4-g88: the Life Fruit permanent upgrade (Player.cs:45290-45304) — wired
// at world_sim/editing.rs's permanent-item seam (the :43596 slot).
mod life_fruit;
// W4-g88: the Life/Mana Crystal permanent upgrades (Player.cs:45306-45320
// / :45274-45288) — the :43595 / :43597 slots around the fruit.
mod crystals;
mod prefix;
pub(crate) mod prefix_id;
pub(crate) mod projectile_id;
pub(crate) mod id_tables;
pub(crate) mod world_events;
mod proj_trail_dust;
mod projectile;
mod debug_options;
// W4-d53: the projectile-tick `Dust.NewDust` drain lanes — the per-tick arrow
// trail (Projectile.cs:17036-17077), the stationary Vortex-bolt trail
// (:17117-17125) and the enchantment-visuals lane (:17290-17467). The tick
// snapshots the box/velocity/owner flags, this module replays on the
// UpdateProjectiles stream (the player_dust / pending_proj_sounds convention).
mod projectile_dust;
mod projectile_ai001_b;
mod projectile_ai_dd2_shots;
mod projectile_ai_rc_drone;
mod projectile_ai_guns;
mod projectile_gun_splash;
mod projectile_ai_moonlord;
// W4-d9 — the five missing aiStyle 81-90 projectile arms (census: 82/83/84/
// 85/88 were armed on main). One module per style; the rows land in
// projectile/data.rs, the dispatch arms + on-hit/damage seams in
// projectile.rs. Code-only mode — witness tests written not run.
mod projectile_ai_style81;
mod projectile_ai_style86;
mod projectile_ai_style87;
mod projectile_ai_style89;
mod projectile_ai_style90;
// W4-e7 lane 23: the Snapping Stone trio's strike machine
// (Projectile.TryMakingSnappingStoneStrike, Projectile.cs:14283-14395) +
// the ParticleOrchestrator draw census — wired at the melee hit
// (world_sim/editing.rs), the PVE walk (projectile.rs::damage_pve) and the
// Update_SnappingStone zero-crossing (world_sim/player.rs).
mod snapping_stone;


mod projectile_ai001_a;
mod special_arrows;
mod projectile_frost_shots;
mod projectile_ai001_c;
// W4-f20 slice D — the AI_001 per-type arms for the 7 rowed aiStyle-1
// kinds the S1-D-5 slices never covered (323/357/485/661/710/719/819,
// Projectile.cs:54002-57798); census research/167 F6/F7. Code-only mode —
// witness tests written not run.
mod projectile_ai001_d;
// W4-f20 slice E — the AI_001 per-type arms for the aiStyle-1 kinds the
// round-b row branches rowed but left on the generic ai_arrow (435/576/
// 709, Projectile.cs:54002-57794); census research/26f. ROW-GATED INERT
// until c11/d11/d15 merge (the d7 unwired precedent). Code-only mode —
// witness tests written not run.
mod projectile_ai001_e;
// W4-f20 F7 — the Harpy-charm chain: the ai[2]-bits producer
// (Player.Update_HarpyCharm, Player.cs:28436-28490) + ApplyHarpyCharm
// (Projectile.cs:57796-57824) + the AI_001 charm tail (:57769-57793);
// census research/26f F7. Code-only mode — witness tests written not run.
mod projectile_harpy_charm;
mod projectile_ai067_b;
// W4-d13 — the aiStyle-124 pet family (650/882/888/895/896/898/957): the
// keep-alive pins, the home-spot ladder, the flight/idle frame machines,
// the 957 ground bounce and the 650 ore scan + steering tail
// (`Projectile.cs:35560-36290`). Code-only — witnesses written not run.
mod projectile_ai_pets124;
// W4-d13 — the aiStyle-125 Wire Kite (651): the channel mouse-follow, the
// three kill gates and the owner tail (`Projectile.cs:35697-35833`).
// Code-only — witnesses written not run.
mod projectile_ai_wire_kite;
// W4-d13 — the aiStyle-126 column family (654 geyser / 670 ogre stomp): the
// anchor scan, the column-height growth, the stomp's tick-12 child split and
// the dust RNG census (`Projectile.cs:35834-35997`). Code-only — witnesses
// written not run.
mod projectile_ai_geyser;
// W4-d13 — the aiStyle-127 sandnado column (656 friendly / 657 hostile): the
// life cap, the 656 fade + owner sight test, the vertical-expand box and the
// tail dust census (`Projectile.cs:35998-36085`). Code-only — witnesses
// written not run.
mod projectile_ai_sandnado;
// W4-d13 — the aiStyle-128 sandnado mark (658): the spin/fade/scale machine,
// the tick-60 hostile-sandnado spawn and the dust census + Kill burst
// (`Projectile.cs:36691-36802`, `:7113-7124`, `:73678-73698`). Code-only — witnesses
// written not run.
mod projectile_ai_sandnado_mark;
mod projectile_ai026_a;
mod projectile_ai026_b;
mod projectile_ai026_c;
mod projectile_ai_misc;
// W4-d76/s1-e-21h: the kill-hook batch the merged projectile body calls
// (`crystal_pulse*`, `charged_blaster_orb*`, `ice_block_kill_draws`).
mod projectile_kill_hooks_a;
// W4-d5: UNWIRED projectile aiStyle machines (research/156, was 26d) — the rows +
// dispatch arms are the wiring round (the npc_ai_style25 precedent).
mod projectile_ai_style41;
mod projectile_ai_style42;
mod projectile_ai_style43;
mod projectile_ai_style46;
mod projectile_ai_style49;
// W4-d7: UNWIRED projectile aiStyle machines (research/26e) — the rows +
// dispatch arms are the wiring round (the d5 / npc_ai_style25 precedent).
mod projectile_ai_style63;
mod projectile_ai_style69;
// W4-d11 — the aiStyle 101-110 census slice (the tower orbs, the spore
// sac/gas, the nebula sphere / djinn curse, the ritual markers' 813 arm,
// the mechanic wrench and the nurse syringe). Code-only round — the
// witness tests are WRITTEN NOT RUN.
mod projectile_ai_101_110;
// W4-d12: the aiStyle-117 explosion family (612/624/953/1044 + the 608
// Solar Counter's Kill-path burst). The shared arm's scale/age/frame
// machine + the tick-1 resized-box Damage + the three dust censuses; the
// dispatch claim + the 608 death-hook drain are wired in projectile.rs.
// Code-only mode — witness tests written not run.
mod projectile_ai_explosions;
mod projectile_ai_dd2;
// W4-d19 — the aiStyles 182-186/190 census slice: the Zenith illusions
// (182), the Zoologist strikes (183), the Torch God's fireball (184), the
// Soul Drain's mana latch (185), the Resonance Scepter's blast (186) and
// the seven big-sword slashes (190). The rows land in projectile/data.rs;
// the dispatch arms are wired in projectile.rs::update. Code-only mode —
// witness tests written not run.
mod projectile_ai_sword_styles;
// W4-d19 follow-up — the aiStyle-92 cloud family (the 511-513 toxic
// clouds, the 1007 gas trap, the 1128 Chlorophyte Claymore spore child)
// + the 1126 spore machine's 1128/1129 child drain. The rows land in
// projectile/data.rs; the dispatch arm + the drain are wired in
// projectile.rs::update. The 1129 row/arm are W4-d21's claim (the
// documented cross-branch contract). Code-only — witnesses written not run.
mod projectile_ai_clouds;
// W4-d21 — the projectile aiStyles 201-210 missing machines (201/202/203/
// 204/205/208/209; 206 landed a9 8c4fded8 verify-only, 207 empty/no kinds,
// 210 already ai_yoyo_shot). The rows land in projectile/data.rs; the
// dispatch arms are wired in projectile.rs::update. Code-only mode —
// witness tests written not run.
mod projectile_ai_201_210;
// W4-d21 folds 3+4 — the MultiPointHitbox + LightningGenerator port (the
// 203 storm-lightning bolt paths: tile truncation + the multi-segment
// damage hitbox; the census proved the generator is NOT render-only).
mod lightning_generator;
// W4-d7: UNWIRED projectile aiStyle machines (research/167) — the rows +
// W4-d10 — the aiStyles 91-100 census port: the nine missing styles +
// the aiStyle-99 counterweight sub-arm (f19 F1). The rows land in
// projectile/data.rs; the dispatch arms are wired in projectile.rs::update.
// Code-only mode — witness tests written not run.
mod projectile_ai_91_100;
// S1-W4-g81 residuals - the Wire Kite's live aiStyle-125 placement machine
// is `projectile_ai_wire_kite` (`Projectile.cs:36291-36427` + Kill's 651
// arm `:72051-72067`); the dead `mod projectile_ai_kite;` was retired by
// audit 4 p02756 (its file stays only for the anchors.txt row-1634 marker).
// W4-c39 exec (research/114 §1c): the duplicate `projectile_ai166` module
// RETIRED — d17's in-file `ai_dove`/`dove_movement`/`dove_bounce` in
// projectile.rs is canonical (the pool's module convention). c39's live
// entity-light feed stays grafted in app/frame/draw.rs.
// S1-P-i42 — the torch/glowstick/flare light-item projectile family: the
// aiStyle-14 glowsticks (50/53/473/515/870/1089) + the aiStyle-33 flares
// (163/310/1008-1011) + the fairy's aiStyle-170 hover. The rows land in
// projectile/data.rs; the dispatch arms (14-gate + 33) are wired in
// projectile.rs::update. Code-only mode — witness tests written not run.
mod projectile_ai_light_items;
// W4-d2 — the aiStyle-11 light pets (the Shadow Orb 18 + the fairies
// 72/86/87): the fairy head, the affirmative keep-alive pin and the
// owner-center seek (`Projectile.cs:24371-24500`). The rows land in
// projectile/data.rs; the dispatch arm (11) is wired in
// projectile.rs::update. Code-only mode — witnesses written not run.
mod projectile_ai_light_pets;
// W4-d2 — the aiStyle-13 chain weapons (the Harpoon 23, Golem Fist 262,
// Boxing Glove 271, Chain Knife 273, Chain Guillotine 481): the outbound
// flight + per-type distance flips, the return seek + catch, the 262
// hitbox burst, the itemRotation tail and the shared blocked-move return
// (`Projectile.cs:24636-24829` + `:19512-19571`). The on-hit return +
// StatusNPC debuffs ride projectile.rs::damage_pve. Code-only mode.
mod projectile_ai_chain;
// W4-d2 — the aiStyle-17 tombstones (43/201-205/527-531): the grounded
// friction/spin/gravity, the FTW dead-roll disarm, the local-owner
// tile-85 placement (CanPlace/Place + the Sign epitaph + Kill) and the
// ×−0.75/×−0.7 bounce (`Projectile.cs:25575-25625` + `:19329-19339`).
// The death spawn (DropTombstone's launch draws) is wired in death.rs.
// Code-only mode.
mod projectile_ai_tombstone;
// W4-g78: the SpelunkerProjectileHelper ore-spot dust helper
// (SpelunkerProjectileHelper.cs:6-67) - WIRED: the ProjectilePool owns the
// shared helper, update_dust runs the PreUpdateAllProjectiles cadence and
// passes SpelunkerSpot to the 473/1008 arms, and the ItemCheck held-3002
// path (world_sim/editing.rs) calls held_spelunker_tick.
mod spelunker_helper;
// S1-P-i55 golf: the two golf projectile AIs (721/739-752 aiStyle 149,
// 722 aiStyle 150) + the club strike / tee placement / cup scoring,
// reusing tr-core's golf.rs + golf_state.rs (code-only round — the
// witness tests are WRITTEN NOT RUN).
mod projectile_ai_golf;
// W4-f42 sandstorm second half: the Desert Djinn's curse (596, aiStyle
// 107) — the orbit/homing AI + the Kill burst census. The row lands in
// projectile/data.rs; the dispatch arm (107) + the kill hook are wired
// in projectile.rs::update. Code-only mode — witnesses written not run.
mod projectile_ai_djinn;
// W4-f42 sandstorm second half: the desert debris + family AI (the
// Vulture 61 aiStyle 17, the Antlion 69 aiStyle 19, the FlyingAntlion 581
// aiStyle 44; the mummies + WalkingAntlion ride update_zombie, the
// Tumbleweed 546 rides unicorn_step). Code-only — witnesses written not run.
mod npc_ai_desert;
// S1-P-i16: the dart guns' projectile AIs (267/477/478/479/442 aiStyle 1,
// 443 aiStyle 77, 167-170 aiStyle 34, the 480 flame drop's dust census).
mod projectile_ai_darts;
// W4-c10 BirdDroppings aiStyle-200: the dead duplicate module
// projectile_bird_droppings.rs is retired (audit 4 q00115) — the live arm
// (projectile.rs) dispatches to projectile_ai_misc::ai_bird_droppings.
// W4-d1: the aiStyle-6 powder/fertilizer cloud (10/11/463/1019/1051 —
// Projectile.cs:24304-24436): the 0.95 decay + 180-tick kill, the one-shot
// dust burst (the 1051's 50 Next(3) draws stay), the owner-gated Convert
// tile scan (types 11/1/4) + the fertilizer sapling growth (genRand defers
// to the pass). The rows + the dispatch arm are wired in projectile.rs.
mod projectile_ai_powder;
// W4-d1 wave 3: the aiStyle-10 falling-block family (AI_010,
// Projectile.cs:57826-58100 — the sandfall kinds 31/39/40/56/67/71/179/241/
// 812/411-414 + the DirtBall 17 + the player Mud Ball 1081 + the sandgun
// balls 42/65/68/354, closing the S1-D-5 "42-row gap"). The dust-gate
// draws stay, the channel aim-steer + gravity ladder + tile walk + the
// HandleMovement blocked arms + the Kill_ExplodeTiles death placement
// (item drops ride pending_block_drops → UpdateItems). W4-d1 retire: the
// natural-fall spawner rides the data path (the frozen-tail carve-out is
// retired — every served kind runs the arm + the death hook).
mod projectile_ai_falling;
// S1-P-i18 special bullets: the 11 aiStyle-1 bullet specials' per-type AI_001
// arms + HandleMovement bounces + Kill() death effects (36/89/104/207/242/
// 279/283/284/285/286/287), pure per-kind fns behind the `covers` gate.
mod projectile_special_bullets;
// S1-P-i28: the thrown-consumable projectile family's missing flight arms
// (aiStyle 68 molotov / 113 bone javelin / 36 bees / the 507 javelin AI_001
// arm) + the death hooks (water splash, beenade bee burst, molotov fires) and
// the on-hit debuffs. The dispatch claim + the death-hook drain are wired in
// projectile.rs (module doc + docs/ANALYSIS.md "The thrown consumables").
mod projectile_ai_thrown;
// W4-g64 (the d13 machine port, dust-wired) — the aiStyle-124 pet machine
// (`Projectile.cs:35560-36290`): the home-spot ladder, the frame machines,
// the 957 ground-bounce column scan and the 650 ore scan + steering tail;
// the 895/898 flight sparkles + the 650's 204 pair ride proj_trail_dust.
// S1-D-4 empress proj: the Empress of Light's five projectile AIs
// (872/873/874/919/923 — AI_173/171/none/179/180), pure per-kind fns behind
// a kind gate, UNWIRED spawner (code-only mode). R7's npc_ai_empress.rs
// remainder; the dispatch claim + the R7 request drain are the wiring
// follow-up (module doc + docs/ANALYSIS.md "S1-D-4 empress proj").
mod projectile_ai_empress;
// S1-P-i35: the fishing bobber's AI_061 flight/bite machine + the FishingCheck
// orchestration (the pure roll engine is tr_core::fishing).
mod projectile_bobber;
// W4-d3: the aiStyle-25 boulder family (`AI()`'s inline block
// Projectile.cs:26015-26415 + HandleMovement's bounce ladder :18941-19277 +
// the RainbowBoulder machine :20024-20315 + the Shimmer arm :22504-22515 +
// the Kill hooks). The 13 kinds' rows land in projectile/data.rs; the
// dispatch claim, the death-hook drain and the statue wiring are wired in
// projectile.rs / world_sim (module doc + docs/ANALYSIS.md "The boulder
// family (W4-d3)").
mod projectile_ai_boulder;
// W4-d4 × W4-g82 union (research/26e): the rope-coil lane's EXTRAS — the
// W4-d4 × W4-g82 union (research/169): the rope-coil lane's EXTRAS — the
// Kill() refund ladder (:77572-77615, WIRED at the pool's death hook + the
// world-sim drain) and the trailing-chain placement preview
// (Main.cs:28499-28669, the UNWIRED draw half — the g82b lane's contract).
// d4's ai_rope_coil stays the single aiStyle-35 machine.
mod projectile_rope_coil;
// W4-d53 batch 4 — the generic Update wet machine (Projectile.cs:16786-17007):
// the wetCount cooldown, the liquid-flag latching, the entry/exit splash edges
// (the 8 census sites :16851-16987 ride projectile_dust's WetSplash drain).
mod projectile_wet;
// S1-P-i06 — the spear family (aiStyle 19, `AI_019_Spears`): the held-spear
// thrust arm + its extension/retract curve and reach-ahead hitbox, plus the
// small sub-shot arms (the spore/cloud/bolt/snowflake/flake the spears spawn).
mod projectile_ai_spear;
// W4-g63 — the projectile TRAIL dust lane 1 (kinds 1-400): the per-kind
// trailing/ambient dust arms inside Projectile.AI(), re-armed onto the live
// DustPool on the UpdateProjectiles stream (research/66; g64 owns 401+, g65
// the Kill death dust).
mod projectile_trail_dust;
// W4-d16 — the kite family (aiStyle 160, `AI_160_Kites` + `KiteLogic`):
// the 24 DefaultToKite kinds' wind hover + anchor reel + frame machine.
mod projectile_ai_kites;
mod rain;
// W4-g70 lane 8: the live star field (Star.cs) — spawn/update/NightSetup/
// StarFall, replacing the static BG-11/16 stand-in.
mod star_field;
// W4-g82 — the rope-coil lane: the four coils' aiStyle-35 machine
// (171/475/505/506, Projectile.cs:27189-27291), the DrawProjDirect chain
// placement preview (Main.cs:28499-28669), the Kill refund ladder
// (:77572-77615) + CheckRopeUsability (Player.cs:41506-41545). WIRED:
// the 35 dispatch arm + rows (projectile.rs / projectile/data.rs), the
// death-hook refund + ai1==0 cue (the d77 kill_tail_cue pattern), the
// chain draw in draw_with_hand, the usability gate in use_tile_item.
// W4-c40c — the storm-bolt lane (research/78 item 4): the LightningGenerator
// bolt geometry (`LightningGenerator.cs:9-326`, the private-LCG random walk +
// the CanHitTarget tile/liquid gate) and the damaging SpawnStormLightning
// spawn chain (`WorldGen.cs:71864-72018`, the strike roll + attractor scan +
// safe-spot/rain-shelter/nearby-bolt gates). UNWIRED modules — the 1091
// aiStyle-203 AI + the UpdateWorldGen tick drain are the wiring follow-up
// (the npc_ai_sand_elemental precedent). Witnesses WRITTEN NOT RUN.
mod storm_lightning;
mod resource_pack;
// S1-P-i38: the recall / magic-mirror / ice-mirror / potion-of-return use
// path — ItemCheck's spawn-recall arms (Player.cs:42976-42999 / :43107-43140 /
// :43141-43172) + Spawn(RecallFromItem) (:37534-37710) + the spawn-position
// helpers (:37718-37991). Wired into update_editing (the boss-spawner seam).
mod recall_teleport;
// W4-d51: the player-tick `Dust.NewDust` drain lanes — the extra-jump chain
// (`Player.JumpMovement`, Player.cs:20818-21012) first; the tick queues the
// box/velocity snapshot, this module replays on the `UpdatePlayers` stream.
mod player_dust;
// W4-g66: the movement-trail drain lanes — the boot flames/walk effects
// (`player_boot_dust`) and the WingAir/WingFrame/Rudolph drains
// (`player_wing_dust`). Same snapshot-then-replay convention as
// `player_dust`; the DoubleJumpVisuals/floor chains live in `player_dust`
// (F8-2 removed the dead `player_trail_dust` duplicate module).
mod player_boot_dust;
mod player_wing_dust;
// W4-g89f: the Rod of Discord 1326 / Rod of Harmony 5335 use path —
// ItemCheck_UseTeleportRod (Player.cs:45476-45534) + the chaos-state tax.
// Wired into update_editing (the recall/boss-spawner seam).
mod rod_teleport;
// A09-0027: the Portal Gun portal helper (PortalHelper.UpdatePortalPoints /
// TryGoingThroughPortals / SyncPortalsOnPlayerJoin).
mod portal_helper;
mod regen;
mod research;
mod sand;
// W4-e4: the world dust sites' SECOND batch — ParticleOrchestrator sites
// 41-61 + Mount sites 1-19 (research/66's claim; d54's first-40 orch lane
// reserved, WorldGen/Main stay g14/g11-g13). UNWIRED code-only emitters.
mod orchestrator_dust;
// W4-d130: the ambient snowfall (`Main.snowing()`, Main.cs:13032-13116) —
// the type-76 dust spawn/AI/draw, the rain rig's flake approximation retired.
mod snow;
mod ambience;
mod ambient_sound;
mod capture;
mod chest_gen;
mod craft;
mod craft_filter;
mod registry;
mod variants;
mod render;
// W4-d60: UNWIRED tile-draw particle layer (TileDrawing.DrawTiles_EmitParticles,
// TileDrawing.cs:6688-7547) - grass-sway leaf shed / petals / lava bubbles /
// herb sparkles / ore shine; the DrawSingleTile call-site gate + the inline
// 192-leaf reconciliation are the wiring wave (see the module doc +
// docs/ANALYSIS.md "The tile-draw particle layer (W4-d60)").
mod tile_draw_particles;
// W4-g13: Main.cs dust-site batch 3 (sites 17-23 of the 23-site census,
// docs/research/64-dust-main-sites-claims.md) - the Moon Lord core's dead
// tentacle-tip puff, the Tavernkeep ale sparkle pair, the world-item coin
// sparkle and the retro oldDrawWater surface/lava pair. WIRED: the feeds
// run in app/frame/draw.rs::draw_region outside the G6 cache on
// rngs.global() (see the module doc + docs/ANALYSIS.md "The Main.cs dust
// sites, batch 3 (W4-g13)").
mod spawner;
mod tag_effects;
mod settings;
mod shop;
mod shimmer;
mod slime_sky;
mod signs;
mod sound;
mod soundid;
// W4-g22: the Main.cs PlaySound census batch 2 (sites 91-180 of 271,
// :44118-:49727) — the hair-window scroll machine, the clothes-window
// open/cancel/save cue arms, the builder-accessory toggle cycles and the
// case-20 female-hit slot pick. The menu-half cues ride Menu::pending_cue
// (code-only mode — witnesses written not run).
mod main_sounds;
mod sun_scorch;
mod dryad_stardew;
mod test_world_helpers;
mod orch_dust;
mod orch_dust_boulder;
mod orch_dust_lightning;
mod orch_dust_town;
mod orch_dispatch;
mod town;
mod town_arrival;
mod town_rehome;
mod town_spawn;
mod town_arrival_pets;
mod tracked_sound;
mod touch_damage;
mod ui;
mod world_dust;
// A05-0117: the dead duplicate `mod world_dust_main;` (d54's latent snowing +
// ten-style TeleportEffect, superseded by `main_dust.rs::snowing` and
// `teleport_dust.rs::teleport_effect`) is retired; the file stays on disk only
// for the `anchors.txt` row-2642 marker (`pub(crate) fn teleport_effect`).
mod world_dust_tile;
mod world_dust_wall;

mod npc_hit_effect_d;

// W4-g61: UNWIRED NPC spawn/teleport-in dust (PoofOfSmoke, the
// BigMimicSpawnSmoke, TransformVisuals, Main.TeleportEffect +
// UpdateNPC_TeleportVisuals) - the wiring round drains them at the
// bug-net/statue/transform/teleport seams (see the module doc).
mod npc_spawn_visuals;

// W4-e5 (gore table wave B): UNWIRED NPC.HitEffect tail — the next 40
// death sites (NPC.cs:81942-82240); appended to wave A's dispatch.
mod npc_hit_effect_b;

// W4-f10 (gore table wave C): UNWIRED NPC.HitEffect per-NPC gore table,
// the third batch of death sites (NPC.cs:82206 onward); the StrikeNPC_Inner
// dispatch claim is the wiring wave (the wave-A npc_hit_effect_a precedent).
mod npc_hit_effect_c;

// W4-g60: the NPC death dust lane 2 (HitEffect death halves, types
// 231-697) — the death retain's feed (see the module doc).

mod projectile_dust3;

// W4-g65: the per-kind DEATH dust bursts inside Projectile.Kill() (the trail
// dust is g63/g64; the i17/i18 special-arrow/bullet deaths stay with their
// modules). The death hook queues resolved bodies; the world-sim pass drains
// them onto the DustPool on the UpdateProjectiles stream (gallop-dust shape).
mod projectile_death_dust;

mod projectile_gore_a;

mod projectile_gore_b;

mod projectile_gore_c;

mod projectile_gore_d;

mod projectile_gore_e;

mod projectile_gore_f;

mod projectile_gore_g;

mod projectile_gore_h;

mod projectile_gore_i;

mod projectile_gore_j;

mod projectile_gore_k;

mod projectile_gore_l;

mod projectile_gore_m;

mod projectile_gore_n;

mod projectile_gore_o;

// W4-g17 player wave A (code-only): the extra-jump gore bursts —
// Fart/Santank/Cloud (Player.cs:20838-21022); the extra-jump chain
// dispatch is the wiring wave.
mod player_gore_a;

// W4-g17 player wave B (code-only): the dash launch + sandstorm hold
// + team-hair-dye gore (Player.cs:21419-24293); the dash/sandstorm/
// hair-dye dispatch claims are the wiring wave.
mod player_gore_b;

// W4-g17 player wave C (code-only): the dodge bursts — Mystic Sash +
// Ninja (Player.cs:38057-38165); the dodge dispatch claims are the
// wiring wave.
mod player_gore_c;

// W4-g17 player wave D (code-only): the death confetti + item-use
// visuals (Player.cs:38869-45027); the KillMe/ItemCheck dispatch
// claims are the wiring wave.
mod player_gore_d;

// W4-g17 player wave E (code-only, FINAL): the melee-hitbox sparkle
// ladder + use-style-5 lantern mote (Player.cs:45048-51125); completes
// the Player.cs census (32 sites). ItemCheck dispatch deferred.
mod player_gore_e;

// W4-g17 wiring wave 2 (code-only): the ItemCheck_EmitUseVisuals dust-only
// item arms (Player.cs:44756-45023) — the 989/2880/44-46/273/723/190/213/
// 121/122/155/676/3063/3823/724/795-802/367 arms + the frostBurn/magmaStone/
// meleeEnchant-1-6/8 tails; the co-lane census confirmed them unclaimed.
mod player_dust_use;

// W4-g17 (code-only): the world-side Gore.NewGore sites, wave A — the
// TreeGrowFX trunk/leaf column + ash shake (WorldGen.cs:29600-29672)
// and the Check3x3 larva burst (:53230-53257); the TreeGrowFXCheck /
// axe-hit / Check3x3 dispatch claims are the wiring wave.
mod world_gore_a;

// W4-g17 wave B (code-only): the CheckPot gore switch, styles 0-2
// (WorldGen.cs:56878-56894); the PotEvent dispatch is the wiring wave.
mod world_gore_b;

mod world_sim;
mod world_stepper;

use std::path::PathBuf;

use anyhow::{Context, Result};
use winit::event_loop::{ControlFlow, EventLoop};

/// The height in physical pixels of the monitor `Screen.FromPoint(form.Location)`
/// returns for the borderless boot UI-scale pick (`Main.cs:53722-53725`): the
/// borderless boot style sets `form.Location = (0, 0)` (`SetBorderlessFormStyle`,
/// `Main.cs:53742-53746`), so the point is the boot form origin. winit 0.30
/// exposes monitors only on `ActiveEventLoop` / `Window`, not on `EventLoop`,
/// so the Win32 `MonitorFromPoint`/`GetMonitorInfoW` lookup is used (the event
/// loop is already created, so winit's Windows `become_dpi_aware()` has run and
/// the value is in physical pixels). The C# call site is Windows-only
/// (`Platform.IsWindows`, `Main.cs:68149-68159`).
#[cfg(windows)]
fn boot_monitor_height() -> Option<u32> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromPoint(pt: Point, flags: u32) -> *mut core::ffi::c_void;
        fn GetMonitorInfoW(hmonitor: *mut core::ffi::c_void, info: *mut MonitorInfo) -> i32;
    }
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    // SAFETY: `MonitorFromPoint` takes a POINT by value and a flag and returns
    // the monitor handle containing the point (never null with
    // MONITOR_DEFAULTTONEAREST); `GetMonitorInfoW` fills the caller-owned
    // MONITORINFO whose `cbSize` header is set first.
    let hmonitor = unsafe { MonitorFromPoint(Point { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST) };
    if hmonitor.is_null() {
        return None;
    }
    let mut info = MonitorInfo {
        cb_size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        work: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        flags: 0,
    };
    let ok = unsafe { GetMonitorInfoW(hmonitor, &mut info) };
    let height = info.monitor.bottom - info.monitor.top;
    (ok != 0 && height > 0).then_some(height as u32)
}

#[cfg(not(windows))]
fn boot_monitor_height() -> Option<u32> {
    None
}

/// The height the boot UI-scale pick reads (`Main.TryPickingDefaultUIScale`,
/// `Main.cs:4509-4518`). For a borderless boot `SetDisplayMode`'s
/// `SetDisplayModeAsBorderless` arm (`Main.cs:53717-53726`) consumes
/// `Main.shouldSetDefaultUIScale` with the monitor bounds height
/// (`Screen.FromPoint(form.Location).Bounds.Height`) before the saved
/// `DisplayHeight` call at `:4584`; a windowed boot reads the saved height.
fn ui_scale_pick_height(settings: &settings::Settings, monitor_height: Option<u32>) -> f32 {
    if settings.window_borderless {
        monitor_height
            .map(|h| h as f32)
            .unwrap_or(settings.display_height as f32)
    } else {
        settings.display_height as f32
    }
}

/// The startup culture from the saved `Language` key (`Main.cs:4592-4604`).
/// The client has no argv language override (see `main`).
fn boot_culture(settings: &settings::Settings) -> tr_core::localization::GameCulture {
    tr_core::localization::GameCulture::from_name(&settings.language)
}

/// `Program.DisplayException`'s world-generation context line
/// (`Program.cs:253-262`): while `WorldGen.isGeneratingOrLoadingWorld` is
/// set, the report prepends `Creating world - Seed: {SeedText} Width:
/// {maxTilesX}, Height: {maxTilesY}, Evil: {WorldGenParam_Evil}, IsExpert:
/// {expertMode}`. The port generates on the `WorldGenJob` worker
/// (`app/worldgen_job.rs`); the job owner publishes the active options here
/// when generation starts (`WorldGen.cs:6558`/`:11100`) and clears them when
/// it ends (`:11121`).
#[derive(Clone, Debug)]
pub(crate) struct WorldGenCrashContext {
    pub seed_text: String,
    pub width: i32,
    pub height: i32,
    pub evil: i32,
    pub expert: bool,
}

/// The active generation context — `None` when `isGeneratingOrLoadingWorld`
/// is false (`WorldGen.cs:11100`/`:11121`).
static WORLD_GEN_CRASH_CONTEXT: std::sync::Mutex<Option<WorldGenCrashContext>> =
    std::sync::Mutex::new(None);

/// Publishes or clears the world-generation context for the crash report
/// (`Program.cs:253-262`). The producer is the worldgen job owner
/// (`app/worldgen_job.rs`); the setter lives here so the panic hook sees it.
#[allow(dead_code)] // producer seam: app/worldgen_job.rs wiring (cross-file)
pub(crate) fn set_world_gen_crash_context(ctx: Option<WorldGenCrashContext>) {
    *WORLD_GEN_CRASH_CONTEXT
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = ctx;
}

/// Clears the active world-generation / world-load crash context when it goes
/// out of scope (`WorldGen.isGeneratingOrLoadingWorld = false`,
/// `WorldFile.cs:780`), on success, error or unwind.
pub(crate) struct WorldGenCrashContextGuard;

impl Drop for WorldGenCrashContextGuard {
    fn drop(&mut self) {
        set_world_gen_crash_context(None);
    }
}

/// `Program.cs:253-262` around one report text: prepend the
/// world-generation context line only when the flag is set. The C# `bool`
/// interpolation of `Main.expertMode` prints `True`/`False`.
fn crash_report_with_context(msg: &str, ctx: Option<&WorldGenCrashContext>) -> String {
    match ctx {
        Some(c) => {
            let expert = if c.expert { "True" } else { "False" };
            format!(
                "Creating world - Seed: {} Width: {}, Height: {}, Evil: {}, IsExpert: {expert}\n{msg}",
                c.seed_text, c.width, c.height, c.evil
            )
        }
        None => msg.to_string(),
    }
}

/// One crash report text with the current `isGeneratingOrLoadingWorld`
/// context (`Program.cs:252-262`).
fn crash_report(msg: &str) -> String {
    let guard = WORLD_GEN_CRASH_CONTEXT
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crash_report_with_context(msg, guard.as_ref())
}

// The `App` lives in `app` (the struct, the event loop, the frame and the
// startup assembly); `main` only orchestrates the bootstrap steps.
fn main() {
    env_logger::Builder::from_env(
        // The Vulkan loader logs a benign registry warning on every start when no
        // Vulkan SDK layer manifests are installed; keep it out of the console.
        env_logger::Env::default().default_filter_or("info,wgpu_hal::vulkan::instance=error"),
    )
    .init();
    // `Program.SetupLogging` (`Program.cs:138-154`, always called from
    // `LaunchGame` `:191`) has no port seam (A09-0353): `-logfile <dir>`
    // (`ConsoleOutputMirror.ToFile` of `Log_<timestamp>.log`) and the
    // `CrashWatcher` dump flags (`-minidump`, `-logerrors`, `-fulldump`) are
    // ignored; recorded in docs/ANALYSIS.md ("Audit 9 launch diagnostics").
    // The release build has no console; leave evidence for any panic instead of
    // losing the message when the window closes. `Program.DisplayException`
    // (`Program.cs:248-278`) writes `client-crashlog.txt` and then calls
    // `MessageBox.Show(text, "Terraria: Error", ...)` (`Program.cs:263/273`)
    // inside one try with an empty catch, so a failed write skips the dialog.
    // Deliberate deviation (c6263): the port appends best-effort to the CWD,
    // the exe dir and the temp dir (`write_crash_log`) and always shows the
    // native dialog, so the report is never lost on a read-only CWD.
    std::panic::set_hook(Box::new(|info| {
        // A panic the worldgen job recovers (`run_worker_guarded` in
        // `app/worldgen_job.rs`; per-pass catches inside tr-core's `apply_step`
        // mirror `WorldGenerator.cs:501-508`) is not a fatal crash: C# only
        // reaches `DisplayException` for exceptions escaping `main.Run()`
        // (`Program.cs:225-241`). Skip the crash log and dialog while unwinding
        // through a guarded region.
        if panic_is_recovering() {
            return;
        }
        let backtrace = std::backtrace::Backtrace::force_capture();
        // `Program.cs:252`: `string text = e.ToString();` — no trailing newline;
        // `DisplayException` prepends the world-generation context line when the
        // flag is set (`:253-262`) and appends the line breaks (`:265-267`).
        let msg = crash_report(&format!("panic: {info}\n{backtrace}"));
        write_crash_log(&msg);
        // Dialog before the stderr echo, and the echo is fallible: the
        // console-less Windows release build has no valid stderr handle and
        // `eprintln!` panics on a write error (a second panic inside the hook
        // aborts before the dialog).
        show_crash_dialog(&msg);
        write_crash_stderr(&msg);
    }));
    if let Err(e) = run() {
        // `Program.cs:225-241`: the startup + `main.Run()` body sits in a
        // try/catch whose `catch (Exception e)` calls `DisplayException(e)`
        // (the crash log + MessageBox path); every `?` in `run` lands here.
        // `DisplayException` swallows everything (`:275-277`), so RunGame
        // returns and vanilla exits with code 0; the port returns from `main`
        // the same way (A09-0354) instead of `exit(1)`.
        let msg = crash_report(&format!("{e:?}"));
        write_crash_log(&msg);
        show_crash_dialog(&msg);
        write_crash_stderr(&msg);
    }
}

thread_local! {
    /// True while the current thread is inside a guarded recovery region
    /// (`scope_panic_recovery` around the worldgen worker's `catch_unwind`).
    static PANIC_RECOVERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the current thread is unwinding through a recovered region; the
/// global panic hook skips the crash log + dialog when this is set.
pub(crate) fn panic_is_recovering() -> bool {
    PANIC_RECOVERING.with(|c| c.get())
}

struct PanicRecoveringGuard;

impl Drop for PanicRecoveringGuard {
    fn drop(&mut self) {
        PANIC_RECOVERING.with(|c| c.set(false));
    }
}

/// Marks the current thread as recovering while `f` runs, so the global panic
/// hook does not report a caught panic as a fatal crash (`Program.cs:238-241`
/// reaches `DisplayException` only for exceptions escaping `main.Run()`).
pub(crate) fn scope_panic_recovery<T>(f: impl FnOnce() -> T) -> T {
    PANIC_RECOVERING.with(|c| c.set(true));
    let _guard = PanicRecoveringGuard;
    f()
}

/// `Program.RunGame`'s try block (`Program.cs:225-236`): the bootstrap and
/// the event loop. Split out of [`main`] so an `anyhow::Error` takes the
/// crash-log/dialog route instead of Rust's `Termination` stderr print.
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `Utils.ParseArguements` (`Utils.cs:178-214`) + the shared/client arms of
    // `LaunchInitializer.LoadParameters` (`LaunchInitializer.cs:12-57`,
    // `Program.cs:230`): `-p`/`-port` (`Netplay.ListenPort`, default 7777),
    // `-j`/`-join` + `-pass`/`-password` (URL-unescaped) auto-join, `-host`
    // arms the menu host intent (`HostAndPlay` pins 7777). `-loadlib` and
    // `-nogns` have no port seam (no plugin loader, no GNS sockets) and are
    // accepted as no-ops.
    let launch = client_launch_params(&args);
    crate::env::set_launch_params(crate::env::LaunchParams {
        join: launch.join.clone(),
        password: launch.password.clone(),
        password_present: launch.password_present,
        host: launch.host,
    });
    // `TR_WORLD=<path>` is the explicit debug/test path, and a leading
    // positional argument still loads a `.wld` from the original game or a saved `.trwld`.
    // The production path always boots the LOBBY: the player's worlds are
    // listed from disk and chosen in the UI, never pre-loaded at launch
    // (vanilla `Main.ActiveWorldFileData` is non-null from static init,
    // `Main.cs:1991`; no world loads until `UIWorldListItem.PlayGame`). The
    // no-world sentinel makes `load_world("")` build the in-memory backdrop
    // the front end draws over; a saved world is entered only by the player.
    let world_path = if let Some(p) = crate::env::world_path() {
        p
    } else {
        match launch.positional.clone() {
            Some(p) => PathBuf::from(p),
            None => app::terrstaria_world()?,
        }
    };

    // The empty sentinel is the front-end lobby backdrop (`load_world("")`),
    // not a file — don't log it as a real world path (B17).
    if !world_path.as_os_str().is_empty() {
        log::info!("world: {}", world_path.display());
    }
    // The world plus its side sections — the `.wld`'s section payloads
    // (M6-SAVE-1) or the native `.trwld`'s v7-v10 records (M6-SAVE-1b/c/d) —
    // the loaded stores the `App` merges ahead of the load-time loot roll.
    let (mut world, sections) = app::load_world(&world_path)?;

    let content_dir = app::find_content_dir().context(
        "assets/Content not found: copy the retail Content directory next to the executable",
    )?;
    assets::set_content_dir(content_dir.clone());
    log::info!("content: {}", content_dir.display());
    let assets_dir = content_dir.join("Images");

    // `LoadSettings`'s `LanguageManager.SetLanguage(text)` (`Main.cs:4592-4604`):
    // register the shipped resources and apply the saved `Language` key before
    // the first menu draws. `TR_LANG` is not consulted: the client has no
    // `-lang`/`-language` argv arm — `LaunchInitializer.LoadParameters` runs
    // after `new Main()` (`Program.cs:224,230`) and those arms live only in
    // `LoadServerParameters` (`LaunchInitializer.cs:122-129`).
    let mut settings = settings::Settings::load();
    // `Main.Setting_UseReducedMaxLiquids` (`Main.cs:1766`, default false) is
    // raised only by `slowliquids=1` in the dedicated-server config file
    // (`Main.LoadDedConfig`, `Main.cs:5345-5349`, reached from
    // `LaunchInitializer.cs:201-205` under `Main.dedServ`). The client argv
    // never sets it; the port has no DedServ bootstrap, so `args` is not
    // parsed for it here.
    //
    // `if (!startFullscreen) { ...; TryPickingDefaultUIScale(currentValue3); }`
    // (`Main.cs:4577-4585`), with the pick landing on the wanted scale
    // (`:4746-4750`): a fresh install — or a config carrying
    // `"ResetDefaultUIScale": true` — replaces the stored `UIScale` with
    // `displayHeight / 1080f * 1.1f`; the `UIScaleMax` clamp stays in
    // `Settings::applied_ui_scale` (`Main.cs:2755-2772` UIScale setter,
    // `2774-2782` UIScaleMax). For a borderless boot the
    // `SetDisplayMode` arm (`SetDisplayModeAsBorderless`, `Main.cs:53717-53726`)
    // consumes the flag with the monitor bounds height first, so the saved
    // `DisplayHeight` pick at `:4584` is a no-op. The event loop is created
    // here so winit's Windows DPI awareness precedes the monitor metric read.
    let event_loop = EventLoop::new()?;
    if !settings.fullscreen {
        let monitor_height = if settings.window_borderless {
            boot_monitor_height()
        } else {
            None
        };
        let display_height = ui_scale_pick_height(&settings, monitor_height);
        let picked = settings.reset_default_ui_scale;
        settings.try_picking_default_ui_scale(display_height);
        if picked {
            // `TryPickingDefaultUIScale` persists the pick:
            // `Configuration.Put("UIScale", newDefaultUIScale);
            // Configuration.Save();` (`Main.cs:4515-4516`) — a `_data` save, not
            // `SaveSettings`: it must keep a stored `"ResetDefaultUIScale": true`
            // (A09-0379).
            let _ = settings.save_ui_scale_pick();
        }
    }
    let culture = boot_culture(&settings);
    lang::init(culture);

    app::log_world_diagnostics(&world);

    // The decoded static atlas half and the retail font tables are carried onto
    // the App so the first world swap (`App::swap_world`) repacks them instead of
    // re-reading ~7 000 sheets and re-decoding ~38 636 glyphs (BUG-21: the
    // select-world Play froze for seconds on that work).
    let mut boot_static: Option<Vec<tr_render::atlas::AtlasImage>> = None;
    let mut boot_fonts: Option<assets::FontTables> = None;
    let (atlas, font_atlas, lookups, atlas_stats) =
        app::build_atlas_reusing_static(&mut world, &assets_dir, &mut boot_static, &mut boot_fonts)?;

    app::log_atlas_diagnostics(&atlas, &lookups);

    // The present cadence is the 60 Hz `Main.EndDraw` gate
    // (`Main.cs:63362-63379`), re-armed every turn by `about_to_wait`
    // (`App`'s `ApplicationHandler` impl, `app/loop.rs`); the initial flow only
    // covers the pre-window turns (a13-main-01-1).
    event_loop.set_control_flow(ControlFlow::Wait);
    // The one `Settings::load()` of the process: the value read for the culture
    // above is the master copy `App` keeps and the menu clones, so every
    // consumer sees the same config (the owner's read-once rule).
    // The empty sentinel is the lobby boot (`load_world("")` builds the
    // in-memory backdrop); a real path is `TR_WORLD`/the positional arg and
    // enters that world immediately. Capture the split before the path moves
    // into `App::new`.
    let boot_world = !world_path.as_os_str().is_empty();
    // The one PCM/wave-bank decode of the process: `swap_world` carries this
    // live pair through `mem::take` instead of rebuilding it per world (B17).
    let audio = crate::audio::Audio::new(Some(content_dir.as_path()));
    let music = crate::audio::MusicSystem::new(Some(content_dir.as_path()));
    let mut app = app::App::new(
        settings,
        world,
        sections,
        world_path,
        atlas,
        font_atlas,
        lookups,
        atlas_stats,
        // The boot has no played card yet — the front end parks one on
        // `CharPlay` (the W4-f44 hydration seam).
        None,
        audio,
        music,
    );
    // L1-11 — `playWorldCallBack`'s "world is live" tail (`WorldGen.cs:
    // 6761-6791`, called from `Player.Spawn`/`Hooks.EnterWorld`): the boot
    // with a real path skipped it, leaving the lobby menu over the loaded
    // world and no season/NPC/achievement re-derivation. `swap_world` and the
    // net install already run it; this is the third world-install route.
    if boot_world {
        app.enter_loaded_world();
    }
    // A09-0012 / `LaunchInitializer.cs:53-56` + `Main.cs:5429-5435`: `-host`
    // only runs `Main.AutoHost()` — `menuMultiplayer = true`, `menuServer =
    // true`, `menuMode = 1` (character select). It never boots the listen
    // server here (`Main.HostAndPlay`, `Main.cs:53359-53417`, starts it from
    // the world select + password page via `App::start_hosting`) and it does
    // not skip the menu. Applied once on the boot App only, so `swap_world`'s
    // `App::new` rebuild keeps the hosted world live.
    if app.menu.is_some() && crate::env::auto_host().is_some() {
        app.apply_auto_host();
    }
    // `MapHelper.LoadMap`: restore the explored map from the `.map` sidecar.
    app.static_sheets = boot_static;
    app.fonts_cache = boot_fonts;
    // `AchievementManager`'s constructor binds its save file
    // (`AchievementManager.cs:41-55`): the production bootstrap is the port's
    // equivalent, so the achievements save has a destination.
    app.bind_achievements_save_path();
    app.load_map();
    // The bind table the `config.json` we just read carries (`Main.cs:4616+`
    // key reads; `PlayerInput.CurrentProfile`'s `KeyStatus` re-seed at
    // `Main.cs:4860-4879`, profile at `PlayerInput.cs:368/722`).
    app.apply_settings();
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// The client launch parameters resolved from argv (`main::run`).
#[derive(Debug, Default, PartialEq)]
struct ClientLaunchParams {
    join: Option<String>,
    password: String,
    /// A09-0351 — `-pass`/`-password` appeared on argv (even with an empty
    /// value: `TryParameter` returns `""`, `LaunchInitializer.cs:225-238`).
    password_present: bool,
    host: Option<u16>,
    positional: Option<String>,
}

/// `Utils.ParseArguements` (`Utils.cs:178-214`): a token starting with `-`/`+`
/// opens a lower-cased key; every following non-empty non-key token is
/// appended to that key's value joined by single spaces. Empty tokens are
/// skipped (`:185-188`). The C# `Dictionary.Add` throws on a duplicate key;
/// the port keeps the first occurrence.
fn parse_arguments(args: &[String]) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let mut key: Option<String> = None;
    let mut value = String::new();
    for a in args {
        if a.is_empty() {
            continue;
        }
        if a.starts_with('-') || a.starts_with('+') {
            if let Some(prev) = key.take() {
                map.entry(prev).or_insert_with(|| value.clone());
            }
            // `Utils.cs:197`: `text2 = ""` on EVERY flag token — the first
            // flag also discards the leading non-flag tokens collected while
            // `text` was still null (`Utils.cs:180-205`).
            value.clear();
            key = Some(a.to_lowercase());
        } else {
            if !value.is_empty() {
                value.push(' ');
            }
            value.push_str(a);
        }
    }
    if let Some(prev) = key {
        map.entry(prev).or_insert(value);
    }
    map
}

/// `Uri.UnescapeDataString` (`Main.ConvertFromSafeArgument`,
/// `Main.cs:5174-5177`): percent-decode each maximal run of `%XX` bytes as
/// UTF-8. An invalid escape, or a byte run that is not well-formed UTF-8,
/// stays literal as upper-case `%XX` (A09-0357: .NET 4.x leaves `%FF` as
/// `%FF`, `%C3%28` as `%C3(`, `%E2%82` as `%E2%82`; overlong, surrogate and
/// > U+10FFFF runs too).
fn unescape_uri(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            let ch = s[i..].chars().next().expect("index is a char boundary");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        let mut run = Vec::new();
        while i + 2 < bytes.len() && bytes[i] == b'%' {
            match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(h), Some(l)) => {
                    run.push((h << 4) | l);
                    i += 3;
                }
                _ => break,
            }
        }
        if run.is_empty() {
            // `%` without two hex digits: literal, continue after it.
            out.push('%');
            i = start + 1;
            continue;
        }
        let mut k = 0;
        while k < run.len() {
            match std::str::from_utf8(&run[k..]) {
                Ok(valid) => {
                    out.push_str(valid);
                    break;
                }
                Err(e) => {
                    let good = e.valid_up_to();
                    if good > 0 {
                        let valid = std::str::from_utf8(&run[k..k + good])
                            .expect("valid_up_to prefix is valid UTF-8");
                        out.push_str(valid);
                        k += good;
                    }
                    let bad = e.error_len().unwrap_or(run.len() - k);
                    for &b in &run[k..k + bad] {
                        out.push('%');
                        out.push(HEX[(b >> 4) as usize] as char);
                        out.push(HEX[(b & 0x0f) as usize] as char);
                    }
                    k += bad;
                }
            }
        }
    }
    out
}

/// `LaunchInitializer.LoadSharedParameters` + `LoadClientParameters`
/// (`LaunchInitializer.cs:22-57`) for the client. `-p`/`-port` sets
/// `Netplay.ListenPort` (default 7777, `Netplay.cs:93`; parsed as an `int`,
/// A09-0358); `-j`/`-join` (bare host/IP — `Netplay.SetRemoteIP` rejects
/// `host:port`, A09-0359) becomes the `ip:port` auto-join target
/// (`Main.AutoJoin`, `Main.cs:5419-5427`); `-pass`/`-password` is URL-unescaped
/// (`Main.ConvertFromSafeArgument`, `:5174-5177`); `-host` is `Main.AutoHost`
/// (`:5429-5435`) — the menu host intent, not an immediate server boot
/// (A09-0012), and its listen port is always 7777 (`Main.HostAndPlay`,
/// `Main.cs:53411`, A09-0360).
fn client_launch_params(args: &[String]) -> ClientLaunchParams {
    let launch = parse_arguments(args);
    // A09-0358 / `LaunchInitializer.cs:30-33`: `int.TryParse(s, out var result)`
    // assigns the int `Netplay.ListenPort` (`Netplay.cs:93`); out-of-range
    // values are kept and fail at the socket/listen boundary as in C#.
    let port = launch
        .get("-p")
        .or_else(|| launch.get("-port"))
        .and_then(|v| v.trim().parse::<i32>().ok())
        .unwrap_or(7777);
    // A09-0359 / `Main.cs:5419-5427` + `Netplay.cs:944-969`: `AutoJoin` hands
    // the raw `-j` value to `SetRemoteIP`, which accepts an IP literal or a DNS
    // name only — `host:port` fails `IPAddress.TryParse` and `Dns.GetHostEntry`
    // and the client never joins; the port always comes from `ListenPort`.
    let join = launch
        .get("-j")
        .or_else(|| launch.get("-join"))
        .and_then(|ip| {
            if ip.is_empty() {
                None
            } else if ip.parse::<std::net::Ipv6Addr>().is_ok() {
                Some(format!("[{ip}]:{port}"))
            } else if ip.contains(':') {
                None
            } else {
                Some(format!("{ip}:{port}"))
            }
        });
    let password = launch
        .get("-pass")
        .or_else(|| launch.get("-password"))
        .map(|v| unescape_uri(v))
        .unwrap_or_default();
    // A09-0351 / `LaunchInitializer.cs:48-52,225-238`: a present `-pass`
    // (even with no value) is non-null to `TryParameter` and calls `AutoPass`.
    let password_present = launch.contains_key("-pass") || launch.contains_key("-password");
    // A09-0360 / `Main.cs:53411`: `HostAndPlay` always resets
    // `Netplay.ListenPort = 7777`; `-p` never selects the host port.
    let host = launch.contains_key("-host").then_some(7777);
    // Only tokens before the first flag are the port's positional debug world
    // path: `Utils.ParseArguements` ignores them (`text` is still null,
    // `Utils.cs:180-212`), and every non-flag token after a flag belongs to
    // that flag's space-joined value (`:199-206`).
    let positional = {
        let mut leading: Vec<&str> = Vec::new();
        for a in args {
            if a.is_empty() {
                continue;
            }
            if a.starts_with('-') || a.starts_with('+') {
                break;
            }
            leading.push(a);
        }
        (!leading.is_empty()).then(|| leading.join(" "))
    };
    ClientLaunchParams {
        join,
        password,
        password_present,
        host,
        positional,
    }
}

/// The disk half of `Program.DisplayException` (`Program.cs:263-268`): the
/// crash text must survive even when the process has no console, so append one
/// entry — the `DateTime.Now` line, the text and a blank line — to the vanilla
/// `client-crashlog.txt` in the CWD first, then the game's own folder (a
/// `Program Files` install may not be writable, a user copy usually is) and
/// finally the temp dir, which always is. Failures are reported instead of
/// discarded.
#[allow(dead_code)]
fn write_crash_log(msg: &str) {
    let entry = crash_log_entry(crash_log_now_unix_secs(), msg);
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("client-crashlog.txt"));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
    {
        candidates.push(dir.join("client-crashlog.txt"));
    }
    candidates.push(std::env::temp_dir().join("client-crashlog.txt"));
    for path in &candidates {
        match append_crash_log(path, &entry) {
            Ok(()) => return,
            Err(e) => write_crash_stderr(&format!(
                "client-crashlog.txt: {}: {e}",
                path.display()
            )),
        }
    }
    write_crash_stderr(&format!(
        "client-crashlog.txt: no writable location (tried {} paths)",
        candidates.len()
    ));
}

/// Best-effort stderr echo of the crash report: `eprintln!` panics when the
/// console-less Windows release build's stderr write fails, which would abort
/// the panic hook or the `run()` error arm before `show_crash_dialog`.
fn write_crash_stderr(msg: &str) {
    use std::io::Write;
    let mut err = std::io::stderr().lock();
    let _ = writeln!(err, "{msg}");
}

/// `new StreamWriter("client-crashlog.txt", append: true)` (`Program.cs:263`):
/// create the file when missing and append the UTF-8 bytes without a BOM (the
/// .NET `StreamWriter` default), never truncate the previous crash records.
fn append_crash_log(path: &std::path::Path, entry: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(entry.as_bytes())
}

fn crash_log_now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `StreamWriter.WriteLine` terminates each line with `Environment.NewLine`
/// (`Program.cs:265-267`): CRLF on Windows, LF elsewhere.
const CRASH_LOG_NEWLINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// `streamWriter.WriteLine(DateTime.Now); WriteLine(text); WriteLine("");`
/// (`Program.cs:265-267`): the timestamp line, the message, then a blank line,
/// each terminated by `CRASH_LOG_NEWLINE`. Documented deviation (c6273-c6279):
/// the stamp is the host's UTC now in the fixed `YYYY-MM-DD HH:MM:SS UTC`
/// form, not local `DateTime.Now` in the active culture's general pattern —
/// the port owns no culture date formatter or time-zone database
/// (`tr_core::clock`'s module doc; docs/ANALYSIS.md "Crash-log write failure").
fn crash_log_entry(unix_secs: u64, msg: &str) -> String {
    let nl = CRASH_LOG_NEWLINE;
    format!("{}{nl}{msg}{nl}{nl}", crash_log_timestamp(unix_secs))
}

/// `DateTime.Now` rendered `YYYY-MM-DD HH:MM:SS UTC` (Hinnant's
/// `civil_from_days`, the `capture.rs`/`death.rs` twin).
fn crash_log_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let (hour, minute, second) = (rem / 3_600, (rem / 60) % 60, rem % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// `MessageBox.Show(text, "Terraria: Error", MessageBoxButtons.OK,
/// MessageBoxIcon.Error)` (`Program.cs:273`) via a raw `user32` link — no new
/// crate. Only the console-less release build needs it; dev builds keep their
/// console (line 4) and must not block on a modal dialog. Documented deviation
/// (c6275): Windows `--features debug` and non-Windows builds skip the modal box
/// where C# always shows it (docs/ANALYSIS.md "Crash-log write failure").
#[cfg(all(windows, not(feature = "debug")))]
#[allow(dead_code)]
fn show_crash_dialog(msg: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let text = wide(msg);
    let caption = wide("Terraria: Error");
    // MB_OK | MB_ICONERROR | MB_SETFOREGROUND — `MessageBoxButtons.OK` +
    // `MessageBoxIcon.Error` with the dialog raised over the dead window.
    const MB_OK_ICONERROR_FOREGROUND: u32 = 0x0001_0010;
    // SAFETY: both pointers are NUL-terminated UTF-16 buffers that outlive the
    // call, and a null owner is a valid `HWND` for a top-level box.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK_ICONERROR_FOREGROUND,
        );
    }
}

/// Non-Windows and `--features debug` builds keep the console message only.
#[cfg(not(all(windows, not(feature = "debug"))))]
#[allow(dead_code)]
fn show_crash_dialog(_msg: &str) {}

#[cfg(test)]
mod boot_tests {
    use super::*;

    #[test]
    fn game_version_matches_the_1_4_6_2_reference() {
        // Main.cs:222/226/322-324: `versionNumber = "v1.4.6.2"`,
        // `assemblyVersionNumber = "1.4.6.2"`.
        assert_eq!(GAME_VERSION, "1.4.6.2");
    }

    #[test]
    fn boot_ui_scale_pick_uses_the_monitor_height_when_borderless() {
        let mut s = settings::Settings::default();
        s.display_height = 900;
        s.window_borderless = true;
        assert_eq!(
            ui_scale_pick_height(&s, Some(1440)),
            1440.0,
            "SetDisplayModeAsBorderless picks the monitor bounds height (Main.cs:53725)"
        );
        assert_eq!(
            ui_scale_pick_height(&s, None),
            900.0,
            "no monitor query: the saved DisplayHeight stands"
        );
        let h = ui_scale_pick_height(&s, Some(1440));
        s.try_picking_default_ui_scale(h);
        assert!(!s.reset_default_ui_scale, "the pick clears the flag");
        assert!((s.ui_scale - 1440.0 / 1080.0 * 1.1).abs() < 1e-5);
    }

    #[test]
    fn boot_ui_scale_pick_uses_saved_display_height_when_windowed() {
        let mut s = settings::Settings::default();
        s.display_height = 900;
        s.window_borderless = false;
        assert_eq!(ui_scale_pick_height(&s, Some(1440)), 900.0);
    }

    #[test]
    fn boot_culture_comes_from_the_saved_config_language() {
        let mut s = settings::Settings::default();
        assert_eq!(boot_culture(&s), tr_core::localization::GameCulture::English);
        s.language = "ru-RU".into();
        assert_eq!(
            boot_culture(&s),
            tr_core::localization::GameCulture::Russian,
            "LoadSettings applies configuration.Get(\"Language\", ...) (Main.cs:4593)"
        );
    }
}

#[cfg(test)]
mod crash_log_tests {
    use super::*;

    #[test]
    fn c0718_the_crash_timestamp_is_the_utc_civil_stamp() {
        // 2026-11-18T00:00:00Z = Unix 1_794_960_000 (clock.rs fixture).
        // Documented deviation (c6274/c6279): UTC civil stamp instead of local
        // culture DateTime.Now (see crash_log_entry / docs/ANALYSIS.md).
        assert_eq!(crash_log_timestamp(1_794_960_000), "2026-11-18 00:00:00 UTC");
        assert_eq!(crash_log_timestamp(0), "1970-01-01 00:00:00 UTC");
    }

    #[test]
    fn c0718_the_crash_entry_is_timestamp_text_and_a_blank_line() {
        // Program.cs:265-267: WriteLine(DateTime.Now); WriteLine(text); WriteLine("");
        // WriteLine's terminator is Environment.NewLine (CRLF on Windows).
        let nl = CRASH_LOG_NEWLINE;
        let entry = crash_log_entry(1_794_960_000, "panic: boom\nbacktrace");
        assert_eq!(
            entry,
            format!("2026-11-18 00:00:00 UTC{nl}panic: boom\nbacktrace{nl}{nl}")
        );
    }

    #[test]
    fn c0718_the_crash_log_appends_instead_of_truncating() {
        // Program.cs:263: new StreamWriter("client-crashlog.txt", append: true)
        let path = std::env::temp_dir().join(format!(
            "tr_c0718_client-crashlog-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        append_crash_log(&path, &crash_log_entry(1, "first")).unwrap();
        append_crash_log(&path, &crash_log_entry(2, "second")).unwrap();
        let got = std::fs::read_to_string(&path).unwrap();
        let nl = CRASH_LOG_NEWLINE;
        assert!(got.starts_with(&format!("1970-01-01 00:00:01 UTC{nl}first{nl}{nl}")));
        assert!(got.ends_with(&format!("1970-01-01 00:00:02 UTC{nl}second{nl}{nl}")));
        assert_eq!(got.matches("first").count(), 1, "the first entry survives");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn c0715_the_crash_report_prepends_the_worldgen_context_line() {
        // Program.cs:253-262: while `WorldGen.isGeneratingOrLoadingWorld` is
        // set, `text = $"Creating world - Seed: {SeedText} Width: {maxTilesX},
        // Height: {maxTilesY}, Evil: {WorldGenParam_Evil}, IsExpert: {expertMode}\n{text}"`.
        // `Main.expertMode` is a C# bool -> "True"/"False".
        let ctx = WorldGenCrashContext {
            seed_text: "12345".into(),
            width: 8400,
            height: 2400,
            evil: 1,
            expert: true,
        };
        assert_eq!(
            crash_report_with_context("panic: boom", Some(&ctx)),
            "Creating world - Seed: 12345 Width: 8400, Height: 2400, Evil: 1, IsExpert: True\npanic: boom"
        );
        let classic = WorldGenCrashContext {
            expert: false,
            ..ctx
        };
        assert_eq!(
            crash_report_with_context("e", Some(&classic)),
            "Creating world - Seed: 12345 Width: 8400, Height: 2400, Evil: 1, IsExpert: False\ne"
        );
        // Flag off: the text is unchanged.
        assert_eq!(crash_report_with_context("plain", None), "plain");
    }

    #[test]
    fn c0715_the_crash_context_setter_round_trips() {
        set_world_gen_crash_context(None);
        assert_eq!(crash_report("panic: boom"), "panic: boom");
        set_world_gen_crash_context(Some(WorldGenCrashContext {
            seed_text: "abc".into(),
            width: 4200,
            height: 1200,
            evil: -1,
            expert: false,
        }));
        assert_eq!(
            crash_report("panic: boom"),
            "Creating world - Seed: abc Width: 4200, Height: 1200, Evil: -1, IsExpert: False\npanic: boom"
        );
        set_world_gen_crash_context(None);
        assert_eq!(crash_report("panic: boom"), "panic: boom");
    }
}

#[cfg(test)]
mod launch_args_tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn c6266_multi_token_flag_values_are_joined_and_not_positional() {
        let args = argv(&["-flag", "a", "b"]);
        let p = client_launch_params(&args);
        assert_eq!(p.positional, None, "`b` belongs to `-flag`'s value");
        assert_eq!(
            parse_arguments(&args).get("-flag").map(String::as_str),
            Some("a b")
        );
    }

    #[test]
    fn c6268_empty_tokens_are_skipped_and_only_leading_tokens_are_positional() {
        let args = argv(&["", "world.wld", "-j", "1.2.3.4", "extra"]);
        let p = client_launch_params(&args);
        assert_eq!(p.positional.as_deref(), Some("world.wld"));
        // `Utils.ParseArguements` resets the value on the first flag
        // (`Utils.cs:197`) and then joins every following non-flag token onto
        // that flag (`:199-206`): `-j` = "1.2.3.4 extra" (the leading
        // "world.wld" does not leak into the value).
        assert_eq!(
            parse_arguments(&args).get("-j").map(String::as_str),
            Some("1.2.3.4 extra")
        );
        assert_eq!(p.join.as_deref(), Some("1.2.3.4 extra:7777"));
        let only_flags = argv(&["-world", "My", "World.wld"]);
        assert_eq!(client_launch_params(&only_flags).positional, None);
        let empty = argv(&["", ""]);
        assert_eq!(client_launch_params(&empty).positional, None);
    }

    #[test]
    fn c6267_client_launch_parameters_map_to_the_join_and_host_seams() {
        let args = argv(&["-j", "10.0.0.5", "-pass", "a%20b", "-p", "7778"]);
        let p = client_launch_params(&args);
        assert_eq!(p.join.as_deref(), Some("10.0.0.5:7778"));
        assert_eq!(p.password, "a b");
        assert_eq!(p.host, None);
        let via_long = argv(&["-join", "10.0.0.5:7779", "-password", "pw"]);
        let p = client_launch_params(&via_long);
        // A09-0359: `host:port` is rejected by `Netplay.SetRemoteIP`.
        assert_eq!(p.join, None);
        assert_eq!(p.password, "pw");
        // A09-0360: `-host` ignores `-p`/`-port` (`HostAndPlay` pins 7777).
        assert_eq!(client_launch_params(&argv(&["-host", "-port", "7779"])).host, Some(7777));
        assert_eq!(client_launch_params(&argv(&["-host"])).host, Some(7777));
    }

    #[test]
    fn a09_0358_port_parses_as_c_int_not_u16() {
        // LaunchInitializer.cs:30-33: int.TryParse -> Netplay.ListenPort (int).
        let join_of = |args: &[&str]| client_launch_params(&argv(args)).join;
        assert_eq!(
            join_of(&["-p", "70000", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:70000")
        );
        assert_eq!(
            join_of(&["-port", "65536", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:65536")
        );
        // int.TryParse failures keep the 7777 default (`Netplay.cs:93`).
        assert_eq!(
            join_of(&["-p", "99999999999", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:7777")
        );
        assert_eq!(
            join_of(&["-p", "abc", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:7777")
        );
        // `-p -1`: "-1" starts with '-' so ParseArguements makes it its own key
        // and `-p` gets "", which int.TryParse rejects (7777) in C# too.
        assert_eq!(
            join_of(&["-p", "-1", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:7777")
        );
        // int.TryParse allows surrounding whitespace (NumberStyles.Integer).
        assert_eq!(
            join_of(&["-p", " 7779 ", "-j", "10.0.0.5"]).as_deref(),
            Some("10.0.0.5:7779")
        );
    }

    #[test]
    fn a09_0359_join_is_host_only_and_rejects_embedded_port() {
        // Main.cs:5419-5427 -> Netplay.SetRemoteIP (Netplay.cs:944-969): a
        // `host:port` value fails IPAddress.TryParse and Dns.GetHostEntry, so
        // vanilla never joins; the port comes only from `ListenPort`.
        assert_eq!(
            client_launch_params(&argv(&["-j", "example.com:9999"])).join,
            None
        );
        assert_eq!(
            client_launch_params(&argv(&["-join", "1.2.3.4:7777"])).join,
            None
        );
        // An empty `-j` value fails SetRemoteIP("") as well.
        assert_eq!(client_launch_params(&argv(&["-j"])).join, None);
        // A bare host still joins on the `-p`/`-port` listen port.
        assert_eq!(
            client_launch_params(&argv(&["-j", "example.com", "-p", "7778"]))
                .join
                .as_deref(),
            Some("example.com:7778")
        );
        // A bare IPv6 literal is a valid IPAddress in C#; the port keeps it as
        // the host on the listen port (bracketed for `to_socket_addrs`).
        assert_eq!(
            client_launch_params(&argv(&["-j", "::1", "-p", "7778"]))
                .join
                .as_deref(),
            Some("[::1]:7778")
        );
    }

    #[test]
    fn a09_0360_host_ignores_the_p_port() {
        // Main.cs:53362/53411: HostAndPlay always resets ListenPort = 7777 and
        // spawns the server without -port; `-p` only feeds `-j`.
        assert_eq!(
            client_launch_params(&argv(&["-host", "-p", "7778"])).host,
            Some(7777)
        );
        assert_eq!(client_launch_params(&argv(&["-host"])).host, Some(7777));
        assert_eq!(client_launch_params(&argv(&["-p", "7778"])).host, None);
    }

    /// A09-0351 — `-pass` with no value is still a present parameter
    /// (`TryParameter` returns "", `LaunchInitializer.cs:225-238`), so
    /// `-j host -pass` arms `Main.autoPass` with an empty password.
    #[test]
    fn a09_0351_bare_pass_flag_is_present_with_empty_password() {
        let bare = client_launch_params(&argv(&["-j", "10.0.0.5", "-pass"]));
        assert_eq!(bare.password, "");
        assert!(bare.password_present, "`-pass` alone still calls AutoPass");
        assert_eq!(bare.join.as_deref(), Some("10.0.0.5:7777"));
        let long_empty = client_launch_params(&argv(&["-j", "10.0.0.5", "-password", ""]));
        assert!(long_empty.password_present, "`-password \"\"` is present too");
        let unset = client_launch_params(&argv(&["-j", "10.0.0.5"]));
        assert!(!unset.password_present, "no `-pass` -> the password page");
        assert!(!client_launch_params(&argv(&["-host"])).password_present);
    }

    #[test]
    fn c6261_recovered_panic_scope_sets_and_resets_the_hook_flag() {
        assert!(!panic_is_recovering());
        let r = scope_panic_recovery(|| {
            std::panic::catch_unwind(|| {
                assert!(panic_is_recovering(), "the guard is visible to the hook");
                panic!("recovered");
            })
        });
        assert!(r.is_err());
        assert!(!panic_is_recovering(), "the flag resets after the guarded region");
    }

    #[test]
    fn a09_0357_unescape_uri_leaves_invalid_utf8_percent_runs_literal() {
        // `Uri.UnescapeDataString` (`Main.cs:5174-5177`): well-formed UTF-8
        // `%XX` runs decode; invalid escapes / byte runs stay literal in
        // upper-case hex (empirical .NET 4.x reference values).
        assert_eq!(unescape_uri("a%20b"), "a b");
        assert_eq!(unescape_uri("%C3%A9"), "é");
        assert_eq!(unescape_uri("%E2%82%AC"), "€");
        assert_eq!(unescape_uri("%F0%9F%98%80"), "😀");
        assert_eq!(unescape_uri("%ED%9F%BF"), "\u{D7FF}");
        assert_eq!(unescape_uri("%FF"), "%FF");
        assert_eq!(unescape_uri("%ff"), "%FF");
        assert_eq!(unescape_uri("%C3%28"), "%C3(");
        assert_eq!(unescape_uri("%c3%28"), "%C3(");
        assert_eq!(unescape_uri("%C3%28%41"), "%C3(A");
        assert_eq!(unescape_uri("%E2%82"), "%E2%82");
        assert_eq!(unescape_uri("%E2%82%28"), "%E2%82(");
        assert_eq!(unescape_uri("%C0%AF"), "%C0%AF");
        assert_eq!(unescape_uri("%ED%A0%80"), "%ED%A0%80");
        assert_eq!(unescape_uri("%F4%90%80%80"), "%F4%90%80%80");
        assert_eq!(unescape_uri("%C3%FF"), "%C3%FF");
        assert_eq!(unescape_uri("%%41"), "%A");
        assert_eq!(unescape_uri("%GG"), "%GG");
        assert_eq!(unescape_uri("%2"), "%2");
        assert_eq!(unescape_uri("%25FF"), "%FF");
        assert_eq!(unescape_uri("%C3©"), "%C3©");
        assert_eq!(unescape_uri("%E2%82€"), "%E2%82€");
        // `-pass` goes through it (`LaunchInitializer.cs:48-51`).
        let args = argv(&["-pass", "p%FFss"]);
        assert_eq!(client_launch_params(&args).password, "p%FFss");
    }
}
