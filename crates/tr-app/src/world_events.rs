//! The missing world-event schedulers (S1-F-14): `LanternNight`
//! (`GameContent/Events/LanternNight.cs`), `BirthdayParty`
//! (`GameContent/Events/BirthdayParty.cs`) and `CultistRitual`'s delay
//! machine (`GameContent/Events/CultistRitual.cs`). The Sandstorm event
//! already rides `tr_core::scene::Sandstorm` (the R-11-5 walk). The state
//! lives on the App's [`WorldEvents`]; the walks wire at the C#'s sites —
//! `UpdateTime` (`Main.cs:66800-66802`), `CheckNight` (`Main.cs:67066-67067`),
//! `CheckMorning` (`Main.cs:67215-67216`) — with the draws on the UpdateTime stream (S1-A-10's
//! contract entry: the stream = `UpdateWorld_Time`'s `Main.rand`).
//!
//! Deviations: the party's `BroadcastText` rides the port's death-text
//! broadcast with the C# colour (`new Color(255, 0, 160)`), and the
//! celebrating roster stores the port's stable `Npc.uid` identity (the
//! `NPC.whoAmI` stand-in, `npc.rs`) instead of a compacted-vec index, so the
//! saved `party_celebrants` ids follow the NPC across roster compaction and
//! round-trip verbatim (c3629/c3630). `NPC.freeCake` (the party girl's cake
//! latch, `BirthdayParty.cs:106`) rides `WorldEvents.free_cake`; its
//! consumer is the talk's FreeCakeDialogue arm (`world_sim/npcs.rs`).
//! W4-f38: the `BroadcastText` rows are keyed now — the start
//! `Game.BirthdayParty_{n}` over `GetGivenOrTypeNetName`
//! (`BirthdayParty.cs:127-139`) and the dusk `Lang.misc[99]` farewell
//! (`:56`).

use crate::chat::{self, ChatMonitor};
use crate::npc::{Npc, NpcKind};

/// The three schedulers' state, zeroed per world (`BirthdayParty.WorldClear` /
/// `LanternNight.WorldClear`, `Main.cs:53646-53647`).
#[derive(Debug)]
pub(crate) struct WorldEvents {
    // --- LanternNight (`LanternNight.cs`) ---
    /// `LanternNight.ManualLanterns`.
    pub manual_lanterns: bool,
    /// `LanternNight.GenuineLanterns`.
    pub genuine_lanterns: bool,
    /// `LanternNight.NextNightIsLanternNight`.
    pub next_night_is_lantern_night: bool,
    /// `LanternNight.LanternNightsOnCooldown`.
    pub lantern_nights_on_cooldown: i32,
    /// `LanternNight._wasLanternNight`.
    was_lantern_night: bool,
    // --- BirthdayParty (`BirthdayParty.cs`) ---
    /// `BirthdayParty.ManualParty`.
    pub manual_party: bool,
    /// `BirthdayParty.GenuineParty`.
    pub genuine_party: bool,
    /// `NPC.freeCake` (`BirthdayParty.cs:106`) — the Party Girl's cake
    /// gift latch: a natural party sets it, the FreeCakeDialogue's
    /// `GetChatAndClearCondition` consumes it (`talk_to_npc`), and EVERY
    /// dusk clears it (`Main.cs:67063`, `world_sim/clock.rs`).
    pub free_cake: bool,
    /// `BirthdayParty.PartyDaysOnCooldown`.
    pub party_days_on_cooldown: i32,
    /// `BirthdayParty.CelebratingNPCs` — the celebrants' stable NPC ids
    /// (`Npc.uid`, the `NPC.whoAmI` stand-in; `BirthdayParty.cs:125` stores
    /// `whoAmI`). The port's `App::npcs` vec compacts, so the ids — not the
    /// vec indices — carry the identity across compactions and saves.
    pub celebrating_npcs: Vec<usize>,
    /// `BirthdayParty._wasCelebrating`.
    was_celebrating: bool,
    // --- CultistRitual (`CultistRitual.cs`) ---
    /// `CultistRitual.delay` (`CultistRitual.delayStart` = 86400).
    pub cultist_delay: i32,
    /// `CultistRitual.recheck`.
    pub cultist_recheck: i32,
    // --- MysticLogFairiesEvent (`MysticLogFairiesEvent.cs`) ---
    /// `MysticLogFairiesEvent._canSpawnFairies`.
    pub mystic_can_spawn_fairies: bool,
    /// `MysticLogFairiesEvent._delayUntilNextAttempt` (60 between attempts).
    pub mystic_delay_until_next_attempt: i32,
    /// `MysticLogFairiesEvent._stumpCoords` — the 488 logs' top-left tile
    /// coords (`ScanWholeOverworldForLogs`, `:135-166`).
    pub mystic_stump_coords: Vec<(i32, i32)>,
    /// `NPC.Spawner.fairyLog` (`NPC.cs:150`): at least one active 488 log with
    /// no liquid exists — the spawner's `CheckToSpawnUndergroundFairy` gate
    /// (`NPC.cs:5829`) reads this through `SpawnFlags.fairy_log`.
    pub mystic_fairy_log: bool,
}

impl Default for WorldEvents {
    /// `WorldFile.ResetTempsToDayTime` (`WorldFile.cs:1029`) — a fresh
    /// world's cultist delay is `CultistRitual.delayStart` (86400), NOT 0:
    /// the 0 would let the ritual window open on the world's first tick
    /// (I9-27). `World::new`/`reset_event_schedulers` carry the same value;
    /// a save with no scheduler block re-derives it on load.
    fn default() -> Self {
        Self {
            manual_lanterns: false,
            genuine_lanterns: false,
            next_night_is_lantern_night: false,
            lantern_nights_on_cooldown: 0,
            was_lantern_night: false,
            manual_party: false,
            genuine_party: false,
            free_cake: false,
            party_days_on_cooldown: 0,
            celebrating_npcs: Vec::new(),
            was_celebrating: false,
            cultist_delay: 86400,
            cultist_recheck: 0,
            mystic_can_spawn_fairies: false,
            mystic_delay_until_next_attempt: 0,
            mystic_stump_coords: Vec::new(),
            mystic_fairy_log: false,
        }
    }
}

/// `LanternNight.LanternsUp` (`LanternNight.cs:17-27`).
pub(crate) fn lanterns_up(ev: &WorldEvents) -> bool {
    ev.genuine_lanterns || ev.manual_lanterns
}

/// `BirthdayParty.PartyIsUp` (`BirthdayParty.cs:23-33`).
pub(crate) fn party_is_up(ev: &WorldEvents) -> bool {
    ev.genuine_party || ev.manual_party
}

/// The gate snapshot `LanternNight.LanternsCanStart`'s C# body reads
/// (`LanternNight.cs:58-65`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LanternGates {
    /// `WorldGen.spawnMeteor`.
    pub spawn_meteor: bool,
    /// `Main.bloodMoon`.
    pub blood_moon: bool,
    /// `Main.pumpkinMoon`.
    pub pumpkin_moon: bool,
    /// `Main.snowMoon`.
    pub snow_moon: bool,
    /// `Main.invasionType`.
    pub invasion_type: i32,
    /// `NPC.MoonLordCountdown`.
    pub moon_lord_countdown: i32,
    /// `LanternNight.BossIsActive`'s scan (`:67-78`): any active
    /// `npc.boss`-flagged NPC or the Eater's worm segments 13..15.
    pub boss_active: bool,
}

impl LanternGates {
    /// The gates from the port's world + NPC walk (`BossIsActive`'s scan —
    /// the live `Npc::boss` flag, seeded by `NpcKind::is_boss_kind`).
    pub fn from_world(app_world: &tr_core::World, npcs: &[Npc]) -> Self {
        Self {
            spawn_meteor: app_world.spawn_meteor,
            blood_moon: app_world.blood_moon,
            pumpkin_moon: app_world.pumpkin_moon,
            snow_moon: app_world.snow_moon,
            invasion_type: app_world.invasion_type,
            moon_lord_countdown: app_world.moon_lord_countdown,
            // `BossIsActive` (`LanternNight.cs:67-78`, `:72`): `nPC.boss || (12 < nPC.type &&
            // nPC.type < 16)` — the live `Npc::boss` flag (seeded from the
            // SetDefaults rows) covers all 21 boss kinds, plus the Eater's
            // worm segments 13..15 that vanilla special-cases.
            boss_active: npcs.iter().any(|n| {
                n.hp > 0
                    && (n.boss
                        || matches!(
                            n.kind,
                            NpcKind::EaterOfWorldsHead
                                | NpcKind::EaterOfWorldsBody
                                | NpcKind::EaterOfWorldsTail
                        ))
            }),
        }
    }
}

/// `LanternNight.LanternsCanStart` (`LanternNight.cs:58-65`).
pub(crate) fn lanterns_can_start(g: &LanternGates) -> bool {
    !g.spawn_meteor
        && !g.blood_moon
        && !g.pumpkin_moon
        && !g.snow_moon
        && g.invasion_type == 0
        && g.moon_lord_countdown == 0
        && !g.boss_active
}

/// `LanternNight.CheckNight` → `NaturalAttempt` (`LanternNight.cs:80-104`):
/// the cooldown's decrement, the post-Moon-Lord `Next(14) == 0` roll, the
/// `NextNightIsLanternNight` override, and the `Next(5, 11)` cooldown on a
/// hit. `rng` mirrors `Main.rand`'s `Next(min, max)` on the UpdateTime
/// stream.
pub(crate) fn check_night_lanterns(
    ev: &mut WorldEvents,
    gates: &LanternGates,
    downed_moon_lord: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) {
    if !lanterns_can_start(gates) {
        return;
    }
    let mut hit = false;
    if ev.lantern_nights_on_cooldown > 0 {
        ev.lantern_nights_on_cooldown -= 1;
    }
    if ev.lantern_nights_on_cooldown == 0 && downed_moon_lord && rng(0, 14) == 0 {
        hit = true;
    }
    if !hit && ev.next_night_is_lantern_night {
        ev.next_night_is_lantern_night = false;
        hit = true;
    }
    if hit {
        ev.genuine_lanterns = true;
        ev.lantern_nights_on_cooldown = rng(5, 11);
    }
}

/// `LanternNight.CheckMorning` (`LanternNight.cs:29-42`): the genuine and
/// manual lanterns clear at dawn.
pub(crate) fn check_morning_lanterns(ev: &mut WorldEvents) {
    if ev.genuine_lanterns {
        ev.genuine_lanterns = false;
    }
    if ev.manual_lanterns {
        ev.manual_lanterns = false;
    }
}

/// `NPC.OnGameEventClearedForTheFirstTime`'s lantern half (`NPC.cs:79723-
/// 79747`): a boss/event's FIRST clear arms the next night as a lantern
/// night. The C# `SetEventFlagCleared(ref flag, id)` (`NPC.cs:79713-79721`) calls
/// this only on the flag's false→true edge, so the caller passes `first` =
/// "the downed flag was false before this kill". The switch sets
/// `NextNightIsLanternNight = true` for the default arm and cases 10
/// (Moon Lord) / 16/17/18 (the mech trio); ONLY cases 4 (Mourning Wood), 21
/// (Everscream) and 22 (SantaNK1) skip it (`NPC.cs:79743-79746`). NOTE (c39 research/114 §0.1,
/// re-read `NPC.cs:79723-79747`): case 4 is Mourning Wood (type 325,
/// `downedHalloweenTree`), NOT Pumpking — Pumpking (type 327) is case 5
/// (`downedHalloweenKing`), the DEFAULT arm, so it ARMS the night; Ice
/// Queen (345) is case 20 (default, arms). The id table is the C#'s; only
/// the earlier "Pumpking" label was wrong. The case-10 credits roll
/// (`CreditsRollEvent.TryStartingCreditsRoll`, `NPC.cs:79730-79733`) and
/// the case-16/17/18 Plantera-bulb pass (`NPC.cs:79734-79742`) are separate
/// systems: the bulb pass is ported (`world_sim/npcs.rs:103-121`
/// `try_plantera_bulb_on_mech_clear` → `tr_core::growth::
/// generate_plantera_bulb_on_all_mechs_defeated`, wired at the three mech-boss
/// death arms). The port's `game_event_id` is the C#
/// `gameEventId` the death arms already cite.
/// `CreditsRollComposer.FillSegments(inGame: true)`'s `_endTime`
/// (`CreditsRollComposer.cs:61-165`, `:163` `_endTime = num + 10`): the
/// lead `num5` 630 (`num3*3`; `inGame: false` uses 180 + `num6` 450 = the same
/// 630), the 18 `PlaySegment_TextRoll` segments (`lines*55 - 55` each, `:339`
/// → 155 rows across the `CreditsRollCategory_*` tables = 7535), the 33
/// `num3` 210 transitions (31 × 210 + the `SpecialThanksto` double 420 =
/// 6930), the 15 animated scenes (11200 + the Princess 785 = 11985) and the
/// 10-frame tail: 630 + 7535 + 6930 + 11985 + 10 = 27090. `CreditsRollSky` is always
/// registered (`ScreenEffectInitializer.cs:64`), so `TryStartingCreditsRoll`
/// writes this, not the 28800 fallback (`CreditsRollEvent.cs:16-20`, `:28`).
/// A05-0118: the composer's per-category row counts come from the active
/// culture's localization tables (`Language.FindAll(Lang.CreateDialogFilter(
/// sourceCategory + "."))`, `CreditsRollComposer.cs:328-340`); the port has no
/// line-count tables, so this en-US value is a deliberate deviation (other
/// cultures' `_endTime` differs). Upgrade: sum the localized
/// `CreditsRollCategory_*` rows once those tables are ported.
pub(crate) const CREDITS_ROLL_FULL_PLAY_TIME: i32 = 27090;

/// What [`on_game_event_cleared`] changed, so the App wrapper can emit the C#
/// net follow-ups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameEventCleared {
    /// `CreditsRollEvent.TryStartingCreditsRoll` ran
    /// (`CreditsRollEvent.cs:14-25`): a host broadcasts `140 MiscEventValue`
    /// kind 0 (`:21-24`).
    pub credits_roll_started: bool,
    /// `ClearUnbreakableWallsWithPaintUpTo` transformed walls
    /// (`WorldGen.cs:32054-32081`): a host calls `Netplay.ResetSections()`
    /// (`:32076-32079`).
    pub dual_walls_cleared: bool,
}

/// `is_client` is the C# `Main.netMode == 1`: the dual-dungeons wall transform
/// returns early on a client (`ClearUnbreakableWallsWithPaintUpTo`,
/// `WorldGen.cs:32056-32059`).
pub(crate) fn on_game_event_cleared(
    world: &mut tr_core::World,
    ev: &mut WorldEvents,
    game_event_id: i32,
    first: bool,
    is_client: bool,
) -> GameEventCleared {
    let mut effects = GameEventCleared::default();
    if !first {
        return effects;
    }
    // `NPC.cs:79743-79746`: the three skip ids never arm the night — 4
    // Mourning Wood / 21 Everscream / 22 SantaNK1 (NOT Pumpking, which is
    // id 5, the default arm; c39 research/114 §0.1). The dual-dungeons
    // block below still runs for them (`:79748-79781` is outside the
    // switch).
    if !matches!(game_event_id, 4 | 21 | 22) {
        // The default arm + cases 10/16/17/18 all set the flag.
        ev.next_night_is_lantern_night = true;
    }
    // `NPC.cs:79730-79733`: case 10 (first Moon Lord) also starts the
    // credits roll (`CreditsRollEvent.TryStartingCreditsRoll`,
    // `CreditsRollEvent.cs:14-25`): the 28800 fallback is overridden by
    // `CreditsRollSky.AmountOfTimeNeededForFullPlay` (`:28`, the composer's
    // `_endTime` = [`CREDITS_ROLL_FULL_PLAY_TIME`]). I9-29.
    if game_event_id == 10 {
        world.set_credits_roll_remaining_time(CREDITS_ROLL_FULL_PLAY_TIME);
        effects.credits_roll_started = true;
    }
    // `NPC.cs:79748-79781`: under `Main.dualDungeonsSeed`, the first clear
    // of an event repaints the corresponding tier's unbreakable dungeon
    // walls. I9-28. `ClearUnbreakableWallsWithPaintUpTo` returns on a client
    // (`WorldGen.cs:32056-32059`).
    if !is_client
        && world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
    {
        // `DualDungeonUnbreakableWallTiers`: EarlyGame 0, EvilBoss 1,
        // JungleBoss 2, Dungeon 3, Hallow 4.
        let tier = match game_event_id {
            11 | 13 => Some(0u8),
            14 => Some(1),
            8 => Some(2),
            15 | 19 => Some(3),
            16 | 17 | 18 | 24 => Some(4),
            9 | 10 | 12 | 20 | 21 | 22 | 23 => None,
            _ => None,
        };
        if let Some(tier) = tier {
            clear_unbreakable_walls_with_paint_up_to(world, tier);
            effects.dual_walls_cleared = true;
        }
    }
    effects
}

/// App-layer wrapper for [`on_game_event_cleared`] adding the C# host net
/// follow-ups: `CreditsRollEvent.cs:21-24` (`netMode == 2`:
/// `NetMessage.SendData(140, -1, -1, null, 0, _creditsRollRemainingTime)`)
/// and `WorldGen.cs:32074-32080` (`netMode == 2`: `Netplay.ResetSections()`
/// after the dual-dungeons transform). A05-0027 / A05-0028.
pub(crate) fn on_game_event_cleared_app(
    app: &mut crate::app::App,
    game_event_id: i32,
    first: bool,
) {
    let is_client = app.is_client();
    let effects = on_game_event_cleared(
        &mut app.world,
        &mut app.world_events,
        game_event_id,
        first,
        is_client,
    );
    if let crate::app::NetRole::Host(server) = &app.net {
        if effects.credits_roll_started {
            server.broadcast(&crate::net::S2c::MiscEventValue(crate::net::MiscEventValue {
                kind: 0,
                value: app.world.credits_roll_remaining_time,
            }));
        }
        if effects.dual_walls_cleared {
            server.reset_sections();
        }
    }
}

/// `WorldGen.ClearUnbreakableWallsWithPaintUpTo` (`WorldGen.cs:32054-32081`):
/// every wall 350 whose paint (low nibble) is at or below `tier` becomes its
/// tile's `TileID.Sets.MatchingUnsafeWall` row, with the wall paint cleared
/// (`tile.wallColor(0)`). The C# background-thread transform is unmodelled
/// (synchronous); the net-mode gate and the host reset live in
/// [`on_game_event_cleared`] / [`on_game_event_cleared_app`].
fn clear_unbreakable_walls_with_paint_up_to(world: &mut tr_core::World, tier: u8) {
    for i in 0..world.tiles.len() {
        if world.tiles[i].wall != 350 {
            continue;
        }
        if (world.extras_at(i) & 0xF) > tier {
            continue;
        }
        let replacement =
            tr_core::tiledata::SET_MATCHING_UNSAFE_WALL[world.tiles[i].kind as usize] as u16;
        world.tiles[i].wall = replacement;
        // `tile.wallColor(0)` — keep the coating bits above 0x1f.
        let extras = world.extras_at(i);
        world.set_extras_at(i, extras & !0x1f);
    }
}

/// `BirthdayParty.CheckNight` (`BirthdayParty.cs:40-58`): the genuine party
/// clears at dusk (its celebrating roster with it) and the manual one
/// expires, with the keyed farewell broadcast — `Lang.misc[99]` =
/// "Party time's over!" (`Legacy.json`'s `"99"` row; the stale base
/// literal "Everyone has gone home!" was a bug — research/70 §1i,
/// research/114 §0.4), `new Color(255, 0, 160)`.
/// `server` is the host's server (`NetRole::Host`) — `None` in SP/client;
/// `is_client` is `Main.netMode == 1` (C# `BroadcastChatMessageAs` is a no-op
/// on a client, `ChatHelper.cs:53`). A05-0029.
pub(crate) fn check_night_party(
    ev: &mut WorldEvents,
    chat: &mut ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
) {
    let mut cleared = false;
    if ev.genuine_party {
        cleared = true;
        ev.genuine_party = false;
        ev.celebrating_npcs.clear();
    }
    if ev.manual_party {
        cleared = true;
        ev.manual_party = false;
    }
    if cleared {
        // `Lang.misc[99]` — the keyed row, not the stale base literal.
        // `:56`: `NetworkText.FromKey(Lang.misc[99].Key)` — the keyed row,
        // not a literal (the pre-1.4.5 "Everyone has gone home!" text was
        // replaced by "Party time's over!").
        chat::broadcast_world_text(
            chat,
            server,
            is_client,
            &crate::lang::misc(99),
            [255, 0, 160],
        );
    }
}

/// `BirthdayParty.CanNPCParty` (`BirthdayParty.cs:60-71`): an active town
/// NPC with a non-zero aiStyle, excluding the bound old man (37), the
/// skeleton merchant (453), the tax collector (441) and every town pet.
///
/// The port's [`NpcKind::is_town_npc_flag`] is the C# `townNPC` boolean
/// (it already folds out the Skeleton Merchant 453, whose
/// `isLikeATownNPC` row never sets `townNPC` — `NPC.cs:6856-6864`); the
/// earlier `is_town_npc_like` predicate wrongly admitted the pets and the
/// skeleton merchant (I9-1). The 37/441 literals stay explicit because both
/// hold `townNPC = true`; `IsTownPet` (`:66-69`) is the separate pet gate.
pub(crate) fn can_npc_party(n: &Npc) -> bool {
    n.hp > 0
        && n.kind.is_town_npc_flag()
        && n.kind.ai_style() != 0
        && n.kind.net_id() != 37
        && n.kind.net_id() != 441
        && !n.kind.is_town_pet()
}

/// The two `Main.rand` draw shapes `BirthdayParty.NaturalAttempt` makes: the
/// ranged `Next(min, max)` rolls (`UnifiedRandom.cs:121-133`) and the
/// no-argument `Next()` that keys the celebrant `OrderBy`
/// (`BirthdayParty.cs:118`, `UnifiedRandom.cs:106-109` = `InternalSample()`
/// directly). `next_range(0, i32::MAX)` is NOT equivalent: its
/// `Sample() * 2147483647.0` can round one ulp below the integer, so the
/// keys diverge on a small fraction of draws (c23759).
pub(crate) trait PartyRng {
    fn range(&mut self, min: i32, max: i32) -> i32;
    fn next(&mut self) -> i32;
}

impl PartyRng for tr_core::UnifiedRandom {
    fn range(&mut self, min: i32, max: i32) -> i32 {
        tr_core::UnifiedRandom::next_range(self, min, max)
    }
    fn next(&mut self) -> i32 {
        tr_core::UnifiedRandom::next(self)
    }
}

/// `BirthdayParty.CheckMorning` → `NaturalAttempt` (`BirthdayParty.cs:73-143`):
/// the party girl must be present (`AnyNPCs(208)`), the cooldown's
/// decrement, the `Next(10) == 0` roll (`Next(7)` on the tenth-anniversary
/// world, `:84-88`), the >= 5 partyable NPCs gather, and the `Next(5, 11)`
/// cooldown + the 1/2/3-celebrating roll on a hit. `partyable` is the list of
/// partyable NPCs' stable ids (`Npc.uid`, the `NPC.whoAmI` stand-in) in roster
/// order — the C# `list` of `Main.npc` slots; the `OrderBy(Main.rand.Next())`
/// pick pushes the chosen ids (the C# pushes `whoAmI`, `:125`), not the
/// compacted vec positions. A fresh party raises `NPC.freeCake` (`:106`).
///
/// Returns the `CheckForAchievement()` call the C# makes at `:141` — the
/// party just came up, so THROW_A_PARTY (25) credits (S1-E-18f). The
/// `Game.BirthdayParty_1/2/3` broadcast (`:127-139`) rides the caller (it
/// needs the celebrants' names off the live roster).
pub(crate) fn check_morning_party(
    ev: &mut WorldEvents,
    party_girl_present: bool,
    partyable: &[usize],
    tenth_anniversary: bool,
    rng: &mut dyn PartyRng,
) -> bool {
    if !party_girl_present {
        return false;
    }
    if ev.party_days_on_cooldown > 0 {
        ev.party_days_on_cooldown -= 1;
        return false;
    }
    // `:84-89` — the roll's maxValue is 10, or 7 on the anniversary world.
    let max_value = if tenth_anniversary { 7 } else { 10 };
    if rng.range(0, max_value) != 0 {
        return false;
    }
    let candidates: Vec<usize> = partyable.to_vec();
    if candidates.len() < 5 {
        return false;
    }
    ev.genuine_party = true;
    ev.party_days_on_cooldown = rng.range(5, 11);
    // `BirthdayParty.cs:106` — `NPC.freeCake = true` arms the Party Girl's
    // free-cake dialogue (`ConditionalDialogue.FreeCakeDialogue`).
    ev.free_cake = true;
    ev.celebrating_npcs.clear();
    // `Main.rand.Next(5) == 0 && list.Count > 12` → 3 celebrants, else the
    // `Next(3) == 0` → 2 arm — both draws consumed in the C#'s order.
    let mut num = 1;
    if rng.range(0, 5) == 0 && candidates.len() > 12 {
        num = 3;
    } else if rng.range(0, 3) == 0 {
        num = 2;
    }
    // The `OrderBy(Main.rand.Next())` pick (`BirthdayParty.cs:118`): one
    // no-arg `Next()` (= `InternalSample()`) per candidate, the stable sort
    // taking the first `num` (the port mirrors it as a shuffle-by-key over
    // the candidates' stable ids).
    let mut order: Vec<(usize, i32)> =
        candidates.iter().map(|&i| (i, rng.next())).collect();
    order.sort_by_key(|&(_, k)| k);
    for &(i, _) in order.iter().take(num) {
        ev.celebrating_npcs.push(i);
    }
    // `BirthdayParty.cs:141` — `CheckForAchievement` on the fresh party.
    true
}

/// `LanternNight.UpdateTime` (`LanternNight.cs:127-152`): the genuine
/// lanterns clear when they cannot persist (the `LanternsCanPersist` gate
/// — `!dayTime && LanternsCanStart()`), and the lanterns-up edge flips
/// (`SkyManager`'s activate/deactivate — the port's sky layer owns it).
pub(crate) fn update_time_lanterns(
    ev: &mut WorldEvents,
    can_persist: bool,
) -> Option<bool> {
    if ev.genuine_lanterns && !can_persist {
        ev.genuine_lanterns = false;
    }
    if ev.was_lantern_night != lanterns_up(ev) {
        ev.was_lantern_night = lanterns_up(ev);
        Some(ev.was_lantern_night)
    } else {
        None
    }
}

/// `BirthdayParty.UpdateTime` (`BirthdayParty.cs:183-219`): on the
/// `_wasCelebrating` edge, the sky activates/deactivates (the returned
/// `Option<bool>` — the port's party-sky layer owns it) and the celebrating
/// roster prunes: every celebrant that no longer passes `CanNPCParty` is
/// removed, and an emptied roster drops the genuine party with the keyed
/// `Lang.misc[99]` farewell (unless a manual party holds it up).
///
/// The C#'s prune loop (`:200-206`) calls `RemoveAt(i)` WITHOUT decrementing
/// `i` — the element after a removal is skipped that pass. The port keeps
/// the quirk 1:1 (the index walk over the shifting vec). `partyable` is the
/// list of stable ids (`Npc.uid`) of the NPCs that currently pass
/// [`can_npc_party`] — the `CanNPCParty(Main.npc[CelebratingNPCs[i]])` lookup
/// (`BirthdayParty.cs:202`) resolved by identity, not vec position.
pub(crate) fn update_time_party(
    ev: &mut WorldEvents,
    partyable: &[usize],
    chat: &mut ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
) -> Option<bool> {
    let mut edge = None;
    if ev.was_celebrating != party_is_up(ev) {
        edge = Some(party_is_up(ev));
        if !ev.celebrating_npcs.is_empty() {
            // The C# `for (i = 0; i < Count; i++)` increments even after a
            // `RemoveAt(i)` — the element that slides into `i` is SKIPPED
            // this pass. The port's walk keeps the same stride.
            let mut i = 0;
            while i < ev.celebrating_npcs.len() {
                let slot = ev.celebrating_npcs[i];
                if !partyable.contains(&slot) {
                    ev.celebrating_npcs.remove(i);
                }
                i += 1;
            }
            if ev.celebrating_npcs.is_empty() {
                ev.genuine_party = false;
                if !ev.manual_party {
                    // `:212` — `Lang.misc[99]`, `new Color(255, 0, 160)`.
                    chat::broadcast_world_text(
                        chat,
                        server,
                        is_client,
                        &crate::lang::misc(99),
                        [255, 0, 160],
                    );
                }
            }
        }
    }
    ev.was_celebrating = party_is_up(ev);
    edge
}

/// The gate snapshot `CultistRitual.TrySpawning`/`CheckRitual`
/// (`CultistRitual.cs:61-100`) reads: `CultistRitual.delay`,
/// `Main.hardMode`, `NPC.downedGolemBoss` and `NPC.downedBoss3`
/// (Skeletron).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CultistGates {
    pub delay: i32,
    pub hard_mode: bool,
    pub downed_golem: bool,
    pub downed_skeletron: bool,
}

/// `WorldGen.SolidTile` — the `(int, int)` overload (`WorldGen.cs:70872`,
/// the floor scan's call at `CultistRitual.cs:117`) and the `Tile` overload
/// (`WorldGen.cs:70717`, the head-room probe's
/// `WorldGen.SolidTile(Main.tile[x, y - 7])` at `CultistRitual.cs:85`) test
/// the same set: `nactive() && tileSolid[type] && !tileSolidTop[type] &&
/// !halfBrick && slope() == 0`, where `nactive()` is `active() && !inActive()`
/// (`Tile.cs:240-247`). Deviation: C# answers `true` for a null tile;
/// `is_some_and` yields `false` out of bounds.
fn cultist_solid_tile(world: &tr_core::World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && tr_core::tiledata::TILE_SOLID.has(t.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
            && !t.inactive()
    })
}

/// `CultistRitual.CheckFloor` (`CultistRitual.cs:102-131`): the 4-point
/// ritual-floor scan. The C# walks `i = -5,-3,3,5` (skipping ±1) and inside
/// each column the `j = -5..11` rows; a solid/platform cell with the
/// head-room carve passes and the column advances. All four columns must
/// find a row. The `out spawnPoints` array is unused by `TrySpawning`
/// (only the success boolean matters), so the points are not returned.
fn cultist_check_floor(world: &tr_core::World, center_x: f32, center_y: f32) -> bool {
    let point_x = (center_x / 16.0) as i32;
    let point_y = (center_y / 16.0) as i32;
    let mut found = 0;
    for i in [-5i32, -3, 3, 5] {
        for j in -5..12 {
            let x = point_x + i * 2;
            let y = point_y + j;
            // The platform arm reads only the type: C# is
            // `TileID.Sets.Platforms[Framing.GetTileSafely(x, y).type]`, with
            // no `active()` term (CultistRitual.cs:117).
            let floor = cultist_solid_tile(world, x, y)
                || world
                    .tile(x, y)
                    .is_some_and(|t| tr_core::tiledata::SET_PLATFORMS.has(t.kind));
            if !floor {
                continue;
            }
            // `!Collision.SolidTiles(x-1,x+1,y-3,y-1) || (!SolidTiles(x,x,
            // y-3,y-1) && !SolidTiles(x+1,x+1,y-3,y-2) &&
            // !SolidTiles(x-1,x-1,y-3,y-2))`.
            let wide = !tr_core::tree::solid_tiles(world, x - 1, x + 1, y - 3, y - 1);
            let carve = !tr_core::tree::solid_tiles(world, x, x, y - 3, y - 1)
                && !tr_core::tree::solid_tiles(world, x + 1, x + 1, y - 3, y - 2)
                && !tr_core::tree::solid_tiles(world, x - 1, x - 1, y - 3, y - 2);
            if wide || carve {
                found += 1;
                break;
            }
        }
    }
    found == 4
}

/// `CultistRitual.CheckRitual` (`CultistRitual.cs:79-100`), the `force =
/// false` arm: the delay/hardmode/Golem/Skeletron gates, the `y < 7` and
/// the tile-above-head solid test, the existing-tablet (`AnyNPCs(437)`)
/// test, then the floor scan.
fn cultist_check_ritual(
    world: &tr_core::World,
    npcs: &[Npc],
    gates: CultistGates,
    x: i32,
    y: i32,
) -> bool {
    if gates.delay != 0
        || !gates.hard_mode
        || !gates.downed_golem
        || !gates.downed_skeletron
    {
        return false;
    }
    if y < 7 || cultist_solid_tile(world, x, y - 7) {
        return false;
    }
    if npcs
        .iter()
        .any(|n| n.hp > 0 && n.kind == NpcKind::CultistTablet)
    {
        return false;
    }
    // `Vector2 center = new Vector2(x * 16 + 8, y * 16 - 64 - 8 - 27)`.
    let center_x = x as f32 * 16.0 + 8.0;
    let center_y = y as f32 * 16.0 - 64.0 - 8.0 - 27.0;
    cultist_check_floor(world, center_x, center_y)
}

/// `CultistRitual.TrySpawning` (`CultistRitual.cs:61-77`): the bounds guard,
/// the `PlayerLOS(x ± 6, y)` refusal, `CheckRitual`, then the type-437
/// Cultist Tablet spawn at `(x * 16 + 8, (y - 4) * 16 - 8)` (NewNPC's
/// bottom-centre anchor). `players` is the `PlayerLOS` roster snapshot
/// `(active, x, y, width, height)` ([`tr_core::tree::player_los`]). `rng` is
/// the `UpdateTime` stream; A05-0047 — `NPC.NewNPC`'s For-the-Worthy `Next(3)`
/// draw rides it before the tablet is built.
pub(crate) fn try_spawning_cultist(
    world: &tr_core::World,
    npcs: &[Npc],
    players: &[(bool, f32, f32, f32, f32)],
    gates: CultistGates,
    rng: &mut tr_core::UnifiedRandom,
) -> Option<Npc> {
    let x = world.dungeon_x;
    let y = world.dungeon_y;
    if x < 0 || y < 0 || x >= world.width as i32 || y >= world.height as i32 {
        return None;
    }
    if tr_core::tree::player_los(x - 6, y, players)
        || tr_core::tree::player_los(x + 6, y, players)
    {
        return None;
    }
    if !cultist_check_ritual(world, npcs, gates, x, y) {
        return None;
    }
    // A05-0047 / `NPC.cs:81731` — `if (Main.getGoodWorld && Main.rand.Next(3))`.
    if world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = rng.next_max(3);
    }
    let (w, h) = NpcKind::CultistTablet.size();
    let anchor_x = x as f32 * 16.0 + 8.0;
    let anchor_y = (y - 4) as f32 * 16.0 - 8.0;
    let mut tablet = Npc::new(
        NpcKind::CultistTablet,
        anchor_x - w * 0.5,
        anchor_y - h,
        1,
        0.0,
    );
    tablet.hp = tablet.max_hp;
    Some(tablet)
}

/// `CultistRitual.UpdateTime` (`CultistRitual.cs:21-49`): the delay/recheck
/// decay and the `delay == 0 && recheck == 0` window — the window opens the
/// ritual attempt (`recheck = 600 * 6` under `AnyDanger`, else 600). The
/// caller runs `TrySpawning` only in the non-danger arm (see
/// [`try_spawning_cultist`]).
pub(crate) fn update_time_cultist(
    ev: &mut WorldEvents,
    day_rate: i32,
    any_danger: bool,
) -> bool {
    ev.cultist_delay -= day_rate;
    if ev.cultist_delay < 0 {
        ev.cultist_delay = 0;
    }
    ev.cultist_recheck -= day_rate;
    if ev.cultist_recheck < 0 {
        ev.cultist_recheck = 0;
    }
    if ev.cultist_delay == 0 && ev.cultist_recheck == 0 {
        ev.cultist_recheck = 600 * if any_danger { 6 } else { 1 };
        return true;
    }
    false
}

/// `CultistRitual.CultistSlain` (`CultistRitual.cs:48-51`): `- 3600`.
pub(crate) fn cultist_slain(ev: &mut WorldEvents) {
    ev.cultist_delay -= 3600;
}

/// `CultistRitual.TabletDestroyed` (`CultistRitual.cs:54-57`):
/// `delay = respawnDelay` (43200).
pub(crate) fn tablet_destroyed(ev: &mut WorldEvents) {
    ev.cultist_delay = 43200;
}

/// The `Main.*` gate snapshot `MysticLogFairiesEvent.TrySpawningFairies`
/// (`MysticLogFairiesEvent.cs:79`) reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MysticFairiesGates {
    /// `Main.maxRaining`.
    pub max_raining: f32,
    /// `Main.bloodMoon`.
    pub blood_moon: bool,
    /// `NPC.MoonLordCountdown`.
    pub moon_lord_countdown: i32,
    /// `Main.snowMoon`.
    pub snow_moon: bool,
    /// `Main.pumpkinMoon`.
    pub pumpkin_moon: bool,
    /// `Main.invasionType`.
    pub invasion_type: i32,
}

/// `MysticLogFairiesEvent.ScanWholeOverworldForLogs`
/// (`MysticLogFairiesEvent.cs:135-166`): every 3rd column from 100 to
/// `maxTilesX - 100`, every 2nd row from `worldSurface - 10` down to 100
/// (remix: `maxTilesY - 350` down to `rockLayer`), active type-488 logs with
/// `liquid == 0` are collected, `NPC.Spawner.fairyLog` is set, and each
/// stump's top-left (`frameX/18`, `frameY/18` back from the hit cell) is
/// stored in `_stumpCoords`.
fn mystic_scan_overworld(world: &tr_core::World, ev: &mut WorldEvents) {
    ev.mystic_stump_coords.clear();
    ev.mystic_fairy_log = false;
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let (top, bottom) = if remix {
        (world.height - 350, world.rock_layer as i32)
    } else {
        (world.world_surface as i32 - 10, 100)
    };
    let right = world.width - 100;
    let mut found = Vec::new();
    let mut i = 100;
    while i < right {
        let mut y = top;
        while y >= bottom {
            if let Some(t) = world.tile(i, y) {
                if t.active() && t.kind == 488 && t.liquid == 0 {
                    found.push((i, y));
                    ev.mystic_fairy_log = true;
                }
            }
            y -= 2;
        }
        i += 3;
    }
    for (x, y) in found {
        if let Some(t) = world.tile(x, y) {
            ev.mystic_stump_coords.push((
                x - i32::from(t.frame_x) / 18,
                y - i32::from(t.frame_y) / 18,
            ));
        }
    }
}

/// `MysticLogFairiesEvent.StartWorld` (`:26-32`, `WorldGen.cs:3259`'s
/// `OnWorldLoad` hook): the load-time overworld scan. C# gates it on
/// `Main.netMode != 1` (`:28`), so callers must skip it on a client
/// (C1006: caller-side `is_client` gate pending in `app/mod.rs`).
pub(crate) fn start_world_mystic_log(world: &tr_core::World, ev: &mut WorldEvents) {
    mystic_scan_overworld(world, ev);
}

/// `MysticLogFairiesEvent.StartNight` (`:34-42`, `Main.cs:67068`): arm the
/// night's fairy spawns, reset the delay and rescan the logs.
pub(crate) fn start_night_mystic_log(world: &tr_core::World, ev: &mut WorldEvents) {
    ev.mystic_can_spawn_fairies = true;
    ev.mystic_delay_until_next_attempt = 0;
    mystic_scan_overworld(world, ev);
}

/// `MysticLogFairiesEvent.FallenLogDestroyed` (`:127-133`,
/// `WorldGen.cs:50370-50373`): a broken 488 triggers the overworld rescan.
/// C# gates it on `Main.netMode != 1` (`:129`), so callers must skip it on a
/// client (C1006: caller-side `is_client` gate pending in
/// `world_sim/editing.rs`).
pub(crate) fn fallen_log_destroyed(world: &tr_core::World, ev: &mut WorldEvents) {
    mystic_scan_overworld(world, ev);
}

/// `MysticLogFairiesEvent.IsAGoodTime` (`:57-75`). `time` is the post-add
/// clock: C# runs `time += dayRate` (`Main.cs:66799`) before
/// `mysticLogsEvent.UpdateTime()` (`:66806`) — A05-0119.
fn mystic_is_a_good_time(world: &tr_core::World, time: f64) -> bool {
    if world.day_time {
        return false;
    }
    if !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        if time < 6480.0000965595245 {
            return false;
        }
        if time > 25920.000386238098 {
            return false;
        }
    }
    true
}

/// `MysticLogFairiesEvent.UpdateTime` → `TrySpawningFairies`
/// (`MysticLogFairiesEvent.cs:44-125`, `Main.cs:66806`): the 60-tick attempt
/// delay decays by `dayRate`; on zero, `TrySpawningFairies` consumes the
/// `Main.rand` draws in C# order (the success rolls, 1/7 extra fairy, the
/// initial `SelectRandom`, then per-fairy `SelectRandom` + the
/// tenth-anniversary `Next(4)`) and returns the spawned 583/584/585 fairies.
/// One successful attempt disarms the night (`_canSpawnFairies = false`).
/// `time` is the post-add clock (`Main.cs:66799` adds `dayRate` before the
/// `:66806` event call) — A05-0119.
pub(crate) fn update_time_mystic_log(
    world: &tr_core::World,
    time: f64,
    ev: &mut WorldEvents,
    gates: &MysticFairiesGates,
    players: &[(bool, f32, f32, f32, f32)],
    day_rate: i32,
    rng: &mut tr_core::UnifiedRandom,
) -> Vec<Npc> {
    let mut spawned = Vec::new();
    if !ev.mystic_can_spawn_fairies || !mystic_is_a_good_time(world, time) {
        return spawned;
    }
    ev.mystic_delay_until_next_attempt = (ev.mystic_delay_until_next_attempt - day_rate).max(0);
    if ev.mystic_delay_until_next_attempt != 0 {
        return spawned;
    }
    ev.mystic_delay_until_next_attempt = 60;
    if gates.max_raining > 0.0
        || gates.blood_moon
        || gates.moon_lord_countdown > 0
        || gates.snow_moon
        || gates.pumpkin_moon
        || gates.invasion_type > 0
        || ev.mystic_stump_coords.is_empty()
    {
        return spawned;
    }
    // `GetOneOverSpawnChance` (`:177-183`): Full (0) / Empty (4) → 3600/60,
    // otherwise 10800/60.
    let one_over = match world.moon_phase {
        0 | 4 => 60,
        _ => 180,
    };
    let mut flag = false;
    for _ in 0..day_rate {
        if rng.next_max(one_over) == 0 {
            flag = true;
            break;
        }
    }
    if !flag {
        return spawned;
    }
    let index = rng.next_max(ev.mystic_stump_coords.len() as i32);
    let (px, py) = ev.mystic_stump_coords[index as usize];
    // `p.ToWorldCoordinates(24f)` (`autoAddX = 24`, `autoAddY = 8` default —
    // `Utils.cs:1844-1847`) then `vector.Y -= 50f` (`:99-100`). A05-0030.
    let vector_x = px as f32 * 16.0 + 24.0;
    let vector_y = py as f32 * 16.0 + 8.0 - 50.0;
    if tr_core::tree::player_los(px, py, players) {
        return spawned;
    }
    let mut count = rng.next_range(1, 4);
    if rng.next_max(7) == 0 {
        count += 1;
    }
    // `Utils.SelectRandom(Main.rand, new short[3] { 585, 584, 583 })`: the
    // first draw precedes the loop (`:110`), one per fairy inside (`:113`).
    let select = |r: &mut tr_core::UnifiedRandom| match r.next_max(3) {
        0 => 585u16,
        1 => 584,
        _ => 583,
    };
    let tenth = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let _ = select(&mut *rng);
    for _ in 0..count {
        let mut net_id = select(&mut *rng);
        if tenth && rng.next_max(4) != 0 {
            net_id = 583;
        }
        let kind = match net_id {
            583 => NpcKind::FairyCritterPink,
            584 => NpcKind::FairyCritterGreen,
            _ => NpcKind::FairyCritterBlue,
        };
        // `NPC.NewNPC(source, (int)vector.X, (int)vector.Y, net_id)`: the
        // X/Y pair is the bottom-centre anchor (`NPC.cs:81749`).
        let (w, h) = kind.size();
        let x = (vector_x as i32) as f32 - w * 0.5;
        let y = (vector_y as i32) as f32 - h;
        // A05-0047 / `NPC.cs:81731` — each `NPC.NewNPC(..., net_id)`
        // (`MysticLogFairiesEvent.cs:118`) draws the For-the-Worthy `Next(3)`
        // before the fairy is built (583/584/585 are not 46/62 — no remap).
        if world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        {
            let _ = rng.next_max(3);
        }
        spawned.push(Npc::new(kind, x, y, 0, 0.0));
    }
    ev.mystic_can_spawn_fairies = false;
    spawned
}

/// `WorldClear`'s family (`Main.cs:53646-53649`'s per-event clears —
/// `LanternNight.WorldClear`/`BirthdayParty.WorldClear`; the ritual's
/// `delay`/`recheck` ride the world's load reset, `WorldFile.cs:164`).
/// W4-f40 RETIRE receipt (research/105 §9.3, c39 114 §11 item 2): this
/// body leaves `next_night_is_lantern_night` alone — matches
/// `LanternNight.WorldClear` (`LanternNight.cs:119-125`) and c39's
/// `world_clear`; the clear-then-restore call sites are canonical here
/// (`swap_world`/`client_install_world`, NOT `enter_loaded_world`).
pub(crate) fn world_clear(ev: &mut WorldEvents) {
    ev.manual_lanterns = false;
    ev.genuine_lanterns = false;
    ev.lantern_nights_on_cooldown = 0;
    ev.was_lantern_night = false;
    ev.manual_party = false;
    ev.genuine_party = false;
    ev.party_days_on_cooldown = 0;
    ev.celebrating_npcs.clear();
    ev.was_celebrating = false;
    // `WorldGen.clearWorld:6893` — `NPC.freeCake = false` (beside
    // `Main.cs:53646-53649`'s event clears).
    ev.free_cake = false;
    // `WorldGen.cs:6945` — `mysticLogsEvent.WorldClear()` (`clearWorld`'s
    // event-clear block, beside `NPC.freeCake = false` at `:6893`).
    ev.mystic_can_spawn_fairies = false;
    ev.mystic_delay_until_next_attempt = 0;
    ev.mystic_stump_coords.clear();
    ev.mystic_fairy_log = false;
    // The ritual's `delay`/`recheck` are NOT in the WorldClear family — they
    // ride the world-file load (`WorldFile.cs:164`'s `_tempCultistDelay`
    // restore), so this fn leaves them alone (the C#'s own scope).
} 

/// `BirthdayParty.WorldClear` + `LanternNight.WorldClear` alone
/// (`BirthdayParty.cs:174-181`, `LanternNight.cs:119-125`) — the two clears
/// `Main.ClearVisualPostProcessEffects` runs (`Main.cs:53646-53647`).
/// Unlike [`world_clear`] this leaves `free_cake` alone (the
/// ClearVisualPostProcessEffects body does not touch `NPC.freeCake`).
pub(crate) fn clear_visual_world_events(ev: &mut WorldEvents) {
    ev.manual_lanterns = false;
    ev.genuine_lanterns = false;
    ev.lantern_nights_on_cooldown = 0;
    ev.was_lantern_night = false;
    ev.manual_party = false;
    ev.genuine_party = false;
    ev.party_days_on_cooldown = 0;
    ev.celebrating_npcs.clear();
    ev.was_celebrating = false;
}


#[cfg(test)]
mod tests {
    use super::*;

    /// `World`-less wrapper for the lantern/dual/credits dispatcher.
    fn clear_event(ev: &mut WorldEvents, id: i32, first: bool) {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        let _ = on_game_event_cleared(&mut w, ev, id, first, false);
    }

    /// Scripted [`PartyRng`]: `range` records each `(min, max)` roll and
    /// consumes the next scripted value (`min` when exhausted); `next` is
    /// the no-arg `OrderBy` key draw (`BirthdayParty.cs:118`) and consumes
    /// the next scripted value (`0` when exhausted), counting its calls.
    #[derive(Default)]
    struct ScriptPartyRng {
        seq: std::vec::IntoIter<i32>,
        ranges: Vec<(i32, i32)>,
        next_calls: usize,
    }
    impl ScriptPartyRng {
        fn new(seq: impl IntoIterator<Item = i32>) -> Self {
            Self {
                seq: seq.into_iter().collect::<Vec<_>>().into_iter(),
                ranges: Vec::new(),
                next_calls: 0,
            }
        }
    }
    impl PartyRng for ScriptPartyRng {
        fn range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            self.seq.next().unwrap_or(min)
        }
        fn next(&mut self) -> i32 {
            self.next_calls += 1;
            self.seq.next().unwrap_or(0)
        }
    }

    /// S1-F-14 - the machine walks: the lantern night's gated roll order,
    /// the party's NaturalAttempt sequence and the cultist delay's decay.
    #[test]
    fn s1_f_14_the_lantern_night_machine_walks_the_csharp_order() {
        let mut ev = WorldEvents::default();
        let gates = LanternGates {
            spawn_meteor: false,
            blood_moon: false,
            pumpkin_moon: false,
            snow_moon: false,
            invasion_type: 0,
            moon_lord_countdown: 0,
            boss_active: false,
        };
        // The Moon Lord unbeaten: the roll never runs.
        let mut draws = 0;
        let mut rng = |_lo: i32, _hi: i32| { draws += 1; 0 };
        check_night_lanterns(&mut ev, &gates, false, &mut rng);
        assert_eq!(draws, 0);
        // The Moon Lord beaten, a 1/14 hit: GenuineLanterns + the cooldown.
        let mut seq = [0i32, 7i32].into_iter();
        check_night_lanterns(&mut ev, &gates, true, &mut |lo, hi| seq.next().unwrap_or(lo));
        assert!(ev.genuine_lanterns);
        assert_eq!(ev.lantern_nights_on_cooldown, 7);
        // The boss gate blocks the whole attempt (no cooldown decrement).
        let mut ev2 = WorldEvents::default();
        ev2.lantern_nights_on_cooldown = 2;
        let gated = LanternGates { boss_active: true, ..gates };
        let mut called = 0;
        let mut rng2 = |_lo: i32, _hi: i32| { called += 1; 0 };
        check_night_lanterns(&mut ev2, &gated, true, &mut rng2);
        assert_eq!(ev2.lantern_nights_on_cooldown, 2);
        // The override fires without a draw.
        let mut ev3 = WorldEvents::default();
        ev3.next_night_is_lantern_night = true;
        let mut consumed = 0;
        check_night_lanterns(&mut ev3, &gates, false, &mut |_lo, _hi| { consumed += 1; 1 });
        assert!(ev3.genuine_lanterns);
        assert_eq!(consumed, 1, "the hit's Next(5, 11) still draws (`:130-133`)");
        check_morning_lanterns(&mut ev3);
        assert!(!ev3.genuine_lanterns);
        ev3.manual_lanterns = true;
        check_morning_lanterns(&mut ev3);
        assert!(!ev3.manual_lanterns);
    }

    /// W4-f40 — `NPC.OnGameEventClearedForTheFirstTime`'s lantern half
    /// (`NPC.cs:79723-79747`): the first clear of a boss/event arms the next
    /// lantern night, EXCEPT the three skip ids (4 Mourning Wood / 21
    /// Everscream / 22 SantaNK1 — c39 research/114 §0.1: Pumpking is id 5,
    /// the default arm, so it ARMS), and only on the flag's false→true edge
    /// (`SetEventFlagCleared`).
    #[test]
    fn w4_f40_the_first_event_clear_arms_the_next_lantern_night() {
        // The default arm + the mech/Moon-Lord cases all set the flag.
        // Id 5 (Pumpking) and id 20 (Ice Queen) are default-arm — they arm.
        for id in [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 23, 24, 25] {
            let mut ev = WorldEvents::default();
            clear_event(&mut ev, id, true);
            assert!(ev.next_night_is_lantern_night, "event {id} arms the night");
        }
        // The skip ids (Mourning Wood 4 / Everscream 21 / SantaNK1 22)
        // never arm it (`NPC.cs:79743-79746`).
        for id in [4, 21, 22] {
            let mut ev = WorldEvents::default();
            clear_event(&mut ev, id, true);
            assert!(!ev.next_night_is_lantern_night, "event {id} skips the night");
        }
        // The repeat clear (the flag already true) is a no-op — the C#
        // `SetEventFlagCleared` only calls on the false→true edge.
        let mut ev = WorldEvents::default();
        clear_event(&mut ev, 13, false);
        assert!(!ev.next_night_is_lantern_night, "no re-arm on a repeat clear");
        // The armed flag survives a later moon-event boss death (the C#
        // never clears it here — only `CheckNight`'s override consumes it).
        let mut ev = WorldEvents::default();
        clear_event(&mut ev, 13, true);
        clear_event(&mut ev, 4, true);
        assert!(ev.next_night_is_lantern_night, "the armed flag persists");
    }

    /// I9-29 — the first Moon Lord clear (case 10) starts the credits roll
    /// with `CreditsRollSky.AmountOfTimeNeededForFullPlay` (`NPC.cs:79730-79733`
    /// → `CreditsRollEvent.cs:14-25`, `CreditsRollComposer.cs:163`): 27090
    /// (en-US: 630 + 7535 + 6930 + 11985 + 10), not the 28800 fallback.
    #[test]
    fn i9_29_the_first_moon_lord_clear_starts_the_credits_roll() {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        let mut ev = WorldEvents::default();
        let effects = on_game_event_cleared(&mut w, &mut ev, 10, true, false);
        assert!(effects.credits_roll_started, "A05-0027: host follows up with 140 kind 0");
        assert_eq!(
            w.credits_roll_remaining_time, 27090,
            "TryStartingCreditsRoll writes CreditsRollSky._endTime (27090), not the 28800 fallback"
        );
        assert_eq!(CREDITS_ROLL_FULL_PLAY_TIME, 27090);
        // 28800 stays only as the `SetRemainingTimeDirect` / `UpdateTime` clamp.
        let mut clamp = tr_core::World::new("t".into(), 8, 8);
        clamp.set_credits_roll_remaining_time(tr_core::World::CREDITS_ROLL_MAX_TIME);
        assert_eq!(clamp.credits_roll_remaining_time, 28800, "the 28800 clamp stays");
        // A repeat clear is inert (the C# `SetEventFlagCleared` edge).
        let mut w2 = tr_core::World::new("t".into(), 8, 8);
        let repeat = on_game_event_cleared(&mut w2, &mut ev, 10, false, false);
        assert!(!repeat.credits_roll_started, "no repeat broadcast");
        assert_eq!(w2.credits_roll_remaining_time, 0);
    }

    /// I9-28 — under `dualDungeonsSeed`, the first clear repaints the
    /// unbreakable wall 350 to the tile's matching unsafe wall, tier-gated
    /// by the wall paint's low nibble (`NPC.cs:79748-79781`,
    /// `WorldGen.cs:32054-32081`).
    #[test]
    fn i9_28_the_dual_dungeons_clear_converts_the_wall_tier() {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        // Kind 25 maps to wall 3 (`TileID.Sets.MatchingUnsafeWall`).
        let at = w.index(1, 1);
        w.tiles[at].kind = 25;
        w.tiles[at].wall = 350;
        w.set_wall_paint(1, 1, 1);
        let keep = w.index(2, 1);
        w.tiles[keep].kind = 25;
        w.tiles[keep].wall = 350;
        w.set_wall_paint(2, 1, 3);
        // High-bit paints (16..31): `(tile.wallColor() & 0xF) <= tierColor`
        // (`WorldGen.cs:32067`) reads only the low nibble — 16's is 0, so it
        // converts at tier 1; 24 (8) and 31 (15) stay (and keep the whole
        // 5-bit value).
        let p16 = w.index(3, 1);
        w.tiles[p16].kind = 25;
        w.tiles[p16].wall = 350;
        w.set_wall_paint(3, 1, 16);
        let p24 = w.index(4, 1);
        w.tiles[p24].kind = 25;
        w.tiles[p24].wall = 350;
        w.set_wall_paint(4, 1, 24);
        let p31 = w.index(5, 1);
        w.tiles[p31].kind = 25;
        w.tiles[p31].wall = 350;
        w.set_wall_paint(5, 1, 31);
        // Id 14 = EvilBoss (tier 1).
        let mut ev = WorldEvents::default();
        let effects = on_game_event_cleared(&mut w, &mut ev, 14, true, false);
        assert!(effects.dual_walls_cleared, "A05-0028: the host follows up with ResetSections");
        assert_eq!(w.tiles[at].wall, 3, "paint 1 <= tier 1 converts");
        assert_eq!(w.wall_paint(1, 1), 0, "wallColor(0)");
        assert_eq!(w.tiles[keep].wall, 350, "paint 3 > tier 1 stays");
        assert_eq!(w.wall_paint(2, 1), 3);
        assert_eq!(w.tiles[p16].wall, 3, "paint 16's low nibble 0 <= tier 1 converts");
        assert_eq!(w.wall_paint(3, 1), 0, "the whole 5-bit wallColor cleared");
        assert_eq!(w.tiles[p24].wall, 350, "paint 24's low nibble 8 > tier 1 stays");
        assert_eq!(w.wall_paint(4, 1), 24);
        assert_eq!(w.tiles[p31].wall, 350, "paint 31's low nibble 15 > tier 1 stays");
        assert_eq!(w.wall_paint(5, 1), 31);
        // Tier 0 (id 13, EarlyGame): 16's low nibble 0 still converts; 24/31 stay.
        let mut w0 = tr_core::World::new("t".into(), 8, 8);
        w0.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        for (x, paint) in [(1, 16u8), (2, 24), (3, 31)] {
            let idx = w0.index(x, 1);
            w0.tiles[idx].kind = 25;
            w0.tiles[idx].wall = 350;
            w0.set_wall_paint(x, 1, paint);
        }
        let mut ev0 = WorldEvents::default();
        on_game_event_cleared(&mut w0, &mut ev0, 13, true, false);
        assert_eq!(w0.tiles[w0.index(1, 1)].wall, 3, "tier 0: paint 16 converts");
        assert_eq!(w0.wall_paint(1, 1), 0);
        assert_eq!(w0.tiles[w0.index(2, 1)].wall, 350, "tier 0: paint 24 stays");
        assert_eq!(w0.wall_paint(2, 1), 24);
        assert_eq!(w0.tiles[w0.index(3, 1)].wall, 350, "tier 0: paint 31 stays");
        assert_eq!(w0.wall_paint(3, 1), 31);
        // Without the seed the wall is untouched.
        let mut plain = tr_core::World::new("t".into(), 8, 8);
        let i = plain.index(1, 1);
        plain.tiles[i].kind = 25;
        plain.tiles[i].wall = 350;
        plain.set_wall_paint(1, 1, 0);
        let mut ev2 = WorldEvents::default();
        let plain_fx = on_game_event_cleared(&mut plain, &mut ev2, 14, true, false);
        assert!(!plain_fx.dual_walls_cleared);
        assert_eq!(plain.tiles[i].wall, 350, "no dual seed: no clear");
    }

    #[test]
    fn w4_c39_the_persistence_gate_drops_genuine_lanterns_on_a_midnight_boss() {
        // `LanternNight.cs:127-152` + `:44-47`: `UpdateTime` clears the
        // GENUINE lanterns when `LanternsCanPersist` fails — night AND
        // `LanternsCanStart`. A boss coming up mid-night drops them; the
        // MANUAL lanterns persist regardless (the clear is genuine-only).
        let mut ev = WorldEvents::default();
        ev.genuine_lanterns = true;
        let calm = LanternGates {
            spawn_meteor: false,
            blood_moon: false,
            pumpkin_moon: false,
            snow_moon: false,
            invasion_type: 0,
            moon_lord_countdown: 0,
            boss_active: false,
        };
        // Night (`!dayTime` = true) + calm: persists; was_lantern_night
        // starts false, so the first call reports the up-edge.
        let night = true;
        assert_eq!(
            update_time_lanterns(&mut ev, night && lanterns_can_start(&calm)),
            Some(true),
            "the up-edge fires once"
        );
        assert_eq!(update_time_lanterns(&mut ev, true), None, "no re-edge");
        // The boss gate fails mid-night: the genuine lanterns drop.
        let boss = LanternGates { boss_active: true, ..calm };
        assert_eq!(
            update_time_lanterns(&mut ev, night && lanterns_can_start(&boss)),
            Some(false),
            "the down-edge fires"
        );
        assert!(!ev.genuine_lanterns);
        // The manual lanterns ride through the same failed gate.
        let mut manual = WorldEvents::default();
        manual.manual_lanterns = true;
        assert_eq!(update_time_lanterns(&mut manual, false), Some(true));
        assert_eq!(update_time_lanterns(&mut manual, false), None);
        assert!(manual.manual_lanterns, "the clear is genuine-only");
        // Daytime fails the persist gate on its own (`!dayTime` half).
        let mut day = WorldEvents::default();
        day.genuine_lanterns = true;
        day.was_lantern_night = true; // the genuine set was up last tick
        assert_eq!(update_time_lanterns(&mut day, false), Some(false));
        assert!(!day.genuine_lanterns);
    }

    #[test]
    fn s1_f_14_the_party_machine_follows_natural_attempt() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut ev = WorldEvents::default();
        let mut chat = ChatMonitor::default();
        let partyable = [1usize, 2, 3, 4, 5];
        let mut rng = ScriptPartyRng::new(std::iter::empty::<i32>());
        check_morning_party(&mut ev, false, &partyable, false, &mut rng);
        assert!(rng.ranges.is_empty() && rng.next_calls == 0, "no party girl: no draws");
        let mut rng = ScriptPartyRng::new([0, 6, 1, 1]);
        // S1-E-18f — the return is `:141`'s `CheckForAchievement` call.
        assert!(
            check_morning_party(&mut ev, true, &partyable, false, &mut rng),
            "a fresh party credits THROW_A_PARTY"
        );
        assert_eq!(rng.next_calls, 5, "OrderBy: one no-arg Next() per candidate (`:118`)");
        assert!(
            !rng.ranges.contains(&(0, i32::MAX)),
            "the OrderBy key is Next(), not next_range(0, i32::MAX)"
        );
        assert!(ev.genuine_party);
        assert!(ev.free_cake, "`:106` — NPC.freeCake = true on a fresh party");
        assert_eq!(ev.party_days_on_cooldown, 6);
        assert_eq!(ev.celebrating_npcs.len(), 1);
        check_night_party(&mut ev, &mut chat, None, false);
        assert!(!ev.genuine_party);
        assert!(ev.celebrating_npcs.is_empty());
        // W4-f38: `:56` — `Lang.misc[99]` = "Party time's over!"
        // (`LegacyMisc.99`), in `new Color(255, 0, 160)`.
        assert!(
            chat.messages
                .iter()
                .any(|m| m.text == "Party time's over!" && m.color == [255, 0, 160]),
            "the keyed farewell broadcast, not a literal"
        );
        let mut ev2 = WorldEvents::default();
        let partyable12: Vec<usize> = (1..=13).collect();
        let mut rng2 = ScriptPartyRng::new([0, 6, 0]);
        check_morning_party(&mut ev2, true, &partyable12, false, &mut rng2);
        assert_eq!(rng2.next_calls, 13, "OrderBy: one no-arg Next() per candidate");
        assert_eq!(ev2.celebrating_npcs.len(), 3);
    }

    #[test]
    fn s1_f_14_the_cultist_delay_machine_walks_the_csharp_shape() {
        let mut ev = WorldEvents::default();
        tablet_destroyed(&mut ev);
        assert_eq!(ev.cultist_delay, 43200);
        update_time_cultist(&mut ev, 43200, false);
        assert_eq!(ev.cultist_delay, 0);
        assert_eq!(ev.cultist_recheck, 600);
        ev.cultist_delay = 86400;
        cultist_slain(&mut ev);
        assert_eq!(ev.cultist_delay, 82800);
        ev.cultist_delay = 0;
        ev.cultist_recheck = 0;
        update_time_cultist(&mut ev, 1, true);
        assert_eq!(ev.cultist_recheck, 3600);
    }

    /// I9-27 — a fresh world's scheduler starts at `CultistRitual.delayStart`
    /// (86400), not 0 (`WorldFile.cs:1022-1029`, `ResetTempsToDayTime` at
    /// `:1029`): otherwise the ritual window opens on the first tick.
    #[test]
    fn i9_27_the_default_cultist_delay_is_the_csharp_delay_start() {
        assert_eq!(WorldEvents::default().cultist_delay, 86400);
        assert_eq!(tr_core::World::new("t".into(), 8, 8).cultist_delay, 86400);
    }

    /// I9-3/I9-4 — `CultistRitual.TrySpawning`'s gates: the bounds/hardmode/
    /// Golem/Skeletron/delay ladder, the `PlayerLOS(x ± 6, y)` refusal, the
    /// 4-column floor scan, and the 437 Cultist Tablet spawn.
    #[test]
    fn i9_3_the_ritual_tablet_respawns_on_a_clear_floor() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut w = tr_core::World::new("t".into(), 40, 120);
        w.dungeon_x = 12;
        w.dungeon_y = 18;
        w.hard_mode = true;
        // The ritual floor: one solid row at y = 10 spanning every scanned
        // column (12 ± 10 → 2..22).
        for x in 0..40 {
            let t = w.tile_mut(x, 10).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        let gates = CultistGates {
            delay: 0,
            hard_mode: true,
            downed_golem: true,
            downed_skeletron: true,
        };
        assert!(cultist_solid_tile(&w, 2, 10), "the floor row is solid");
        assert!(
            cultist_check_floor(&w, 12.0 * 16.0 + 8.0, 18.0 * 16.0 - 64.0 - 8.0 - 27.0),
            "the 4-column floor scan"
        );
        let mut rng = tr_core::UnifiedRandom::new(0x0437);
        let tablet = try_spawning_cultist(&w, &[], &[], gates, &mut rng)
            .expect("the clear floor spawns the tablet");
        assert_eq!(tablet.kind, NpcKind::CultistTablet);
        // A05-0047 — a classic world draws nothing on the cultist stream.
        assert_eq!(rng, tr_core::UnifiedRandom::new(0x0437));
        // A05-0047 — a FOR_THE_WORTHY world consumes one `NPC.NewNPC` `Next(3)`
        // (`NPC.cs:81731`, `CultistRitual.cs:75`) on the caller's stream.
        let mut w_ftw = tr_core::World::new("t".into(), 40, 120);
        w_ftw.dungeon_x = 12;
        w_ftw.dungeon_y = 18;
        w_ftw.hard_mode = true;
        w_ftw.seeds |= tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        for x in 0..40 {
            let t = w_ftw.tile_mut(x, 10).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        let mut rng_ftw = tr_core::UnifiedRandom::new(0x0437);
        let mut expect = rng_ftw.clone();
        let _ = expect.next_max(3);
        assert!(try_spawning_cultist(&w_ftw, &[], &[], gates, &mut rng_ftw).is_some());
        assert_eq!(rng_ftw, expect, "FTW NewNPC Next(3) rides the UpdateTime stream");
        // The delay gate: a live delay refuses (`CheckRitual`).
        let delayed = CultistGates {
            delay: 86400,
            ..gates
        };
        assert!(try_spawning_cultist(&w, &[], &[], delayed, &mut rng).is_none());
        // The PlayerLOS(x ± 6, y) refusal (`CultistRitual.cs:67-70`).
        let players = [(true, 5.0 * 16.0, 18.0 * 16.0, 20.0, 42.0)];
        assert!(try_spawning_cultist(&w, &[], &players, gates, &mut rng).is_none());
        // The existing-tablet (`AnyNPCs(437)`) refusal.
        let mut live = Npc::new(NpcKind::CultistTablet, 120.0, 120.0, 1, 0.0);
        live.hp = live.max_hp;
        assert!(try_spawning_cultist(&w, &[live], &[], gates, &mut rng).is_none());
    }

    #[test]
    fn s1_f_14_world_clear_zeroes_the_state() {
        let mut ev = WorldEvents {
            manual_lanterns: true,
            genuine_lanterns: true,
            next_night_is_lantern_night: true,
            lantern_nights_on_cooldown: 5,
            was_lantern_night: true,
            manual_party: true,
            genuine_party: true,
            free_cake: true,
            party_days_on_cooldown: 5,
            celebrating_npcs: vec![1, 2, 3],
            was_celebrating: true,
            cultist_delay: 86400,
            cultist_recheck: 600,
            mystic_can_spawn_fairies: true,
            mystic_delay_until_next_attempt: 30,
            mystic_stump_coords: vec![(10, 20)],
            mystic_fairy_log: true,
        };
        world_clear(&mut ev);
        assert!(!ev.mystic_can_spawn_fairies);
        assert_eq!(ev.mystic_delay_until_next_attempt, 0);
        assert!(ev.mystic_stump_coords.is_empty());
        assert!(!ev.mystic_fairy_log, "`WorldGen.cs:6945`");
        assert!(!ev.manual_lanterns && !ev.genuine_lanterns);
        assert_eq!(ev.lantern_nights_on_cooldown, 0);
        assert!(!ev.manual_party && !ev.genuine_party);
        assert!(ev.celebrating_npcs.is_empty());
        // `WorldGen.clearWorld:6893` — `NPC.freeCake = false`.
        assert!(!ev.free_cake);
        // The ritual's delay survives the clear (the world-file restore owns
        // it — `WorldFile.cs:164`).
        assert_eq!(ev.cultist_delay, 86400);
        assert_eq!(ev.cultist_recheck, 600);
    }

    /// W4-c39 — the tenth-anniversary world rolls `Next(7)` instead of
    /// `Next(10)` (`BirthdayParty.cs:84-89`): a roll of 7..9 that would miss
    /// the classic party hits the anniversary one.
    #[test]
    fn w4_c39_the_anniversary_party_roll_uses_seven() {
        let partyable = [1usize, 2, 3, 4, 5];
        // A first draw of 7 misses the classic Next(10) != 0 gate... no: 7
        // is non-zero so BOTH miss. Use a draw of 0 for the hit and check
        // the maxValue the roll consumes via a recording rng.
        let mut ev = WorldEvents::default();
        let mut rng = ScriptPartyRng::new([0, 6, 1, 1]);
        check_morning_party(&mut ev, true, &partyable, true, &mut rng);
        assert!(ev.genuine_party);
        assert_eq!(rng.ranges[0], (0, 7), "the anniversary roll is Next(7)");
        // The classic world rolls Next(10).
        let mut ev2 = WorldEvents::default();
        let mut rng2 = ScriptPartyRng::new([0, 6, 1, 1]);
        check_morning_party(&mut ev2, true, &partyable, false, &mut rng2);
        assert_eq!(rng2.ranges[0], (0, 10), "the classic roll is Next(10)");
    }

    /// W4-c39 — `BirthdayParty.UpdateTime`'s roster prune
    /// (`BirthdayParty.cs:198-216`): on the celebrating edge, celebrants that
    /// no longer pass `CanNPCParty` are removed; an emptied roster drops the
    /// genuine party and broadcasts (unless a manual party holds it up). The
    /// C#'s `RemoveAt(i)` loop increments `i` even after a removal, so the
    /// element that slides into `i` is skipped that pass.
    #[test]
    fn w4_c39_the_party_roster_prune_drops_the_genuine_party_when_empty() {
        let mut ev = WorldEvents::default();
        let mut chat = ChatMonitor::default();
        ev.genuine_party = true;
        // One celebrant: the C# `RemoveAt(i)` quirk (increment after a
        // removal) would leave the second of a two-item roster behind, so
        // the single-item fixture is the one that empties.
        ev.celebrating_npcs = vec![0];
        // The edge: was_celebrating false -> PartyIsUp true.
        // The celebrant is gone (no partyable NPC id matches): the roster empties.
        let partyable = [];
        let edge = update_time_party(&mut ev, &partyable, &mut chat, None, false);
        assert_eq!(edge, Some(true), "the up-edge fires");
        assert!(ev.celebrating_npcs.is_empty());
        assert!(!ev.genuine_party, "an emptied roster drops the genuine party");
        // The keyed farewell: `Lang.misc[99]` = "Party time's over!" when
        // the locale loads; the manager answers the key itself otherwise
        // (`get_text_value`'s None arm) — either way it is the misc[99] row.
        let farewell = crate::lang::misc(99);
        assert!(
            farewell == "Party time's over!" || farewell == "LegacyMisc.99",
            "the misc[99] row: {farewell}"
        );
        assert!(
            chat.messages.iter().any(|m| m.text == farewell),
            "the keyed broadcast fires (no manual party)"
        );
        // The manual-party arm: no broadcast when ManualParty holds it up.
        let mut ev2 = WorldEvents::default();
        let mut chat2 = ChatMonitor::default();
        ev2.genuine_party = true;
        ev2.manual_party = true;
        ev2.celebrating_npcs = vec![0];
        let _ = update_time_party(&mut ev2, &[], &mut chat2, None, false);
        assert!(!ev2.genuine_party);
        assert!(
            !chat2.messages.iter().any(|m| m.text == crate::lang::misc(99)),
            "the manual party suppresses the broadcast (`:210-214`)"
        );
    }

    /// W4-c39 — the `RemoveAt(i)` skip quirk (`BirthdayParty.cs:200-206`):
    /// with celebrants [0,1,2] all invalid, the loop removes index 0 (slot 0),
    /// then i=1 removes the element now at index 1 (slot 2), skipping slot 1
    /// — so slot 1 survives the pass.
    #[test]
    fn w4_c39_the_roster_prune_skips_the_slide_in_element() {
        let mut ev = WorldEvents::default();
        let mut chat = ChatMonitor::default();
        ev.genuine_party = true;
        ev.celebrating_npcs = vec![0, 1, 2];
        let _ = update_time_party(&mut ev, &[], &mut chat, None, false);
        // i=0: remove slot 0 -> [1,2]; i=1: remove index 1 (slot 2) -> [1];
        // i=2: past len, stop. Slot 1 survives.
        assert_eq!(ev.celebrating_npcs, vec![1], "the C# RemoveAt stride skips slot 1");
        assert!(ev.genuine_party, "the roster is non-empty, the party stands");
    }

    /// W4-c39 exec (research/114 §1a, f40's table witness RE-DERIVED) —
    /// `OnGameEventClearedForTheFirstTime`'s id table (`NPC.cs:79723-79782`):
    /// ONLY 4 (Mourning Wood 325), 21 (Everscream 344), 22 (SantaNK1 346)
    /// skip; Pumpking 327 is id **5**, the default arm — it ARMS. A repeat
    /// clear (`first == false`) never arms, whatever the id.
    #[test]
    fn w4_c39_the_event_clear_id_table_skips_only_the_three_moon_bosses() {
        for id in [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 23, 24, 25] {
            let mut ev = WorldEvents::default();
            clear_event(&mut ev, id, true);
            assert!(
                ev.next_night_is_lantern_night,
                "id {id} arms the lantern night (default + 10/16/17/18)"
            );
            // The edge gate: a repeat clear never re-arms.
            let mut ev2 = WorldEvents::default();
            clear_event(&mut ev2, id, false);
            assert!(!ev2.next_night_is_lantern_night, "id {id}: no edge, no arm");
        }
        for id in [4, 21, 22] {
            let mut ev = WorldEvents::default();
            clear_event(&mut ev, id, true);
            assert!(
                !ev.next_night_is_lantern_night,
                "id {id} is a skip row (`NPC.cs:79743-79746`)"
            );
        }
    }

    /// I9-1 — `BirthdayParty.CanNPCParty` (`BirthdayParty.cs:60-71`) is
    /// `townNPC && aiStyle != 0 && type != 37/453/441 && !IsTownPet`. The old
    /// `is_town_npc_like` arm let the Skeleton Merchant (453) and every town
    /// pet throw parties; the old man (37) slipped through as well.
    #[test]
    fn i9_1_can_npc_party_matches_the_csharp_townnpc_gate() {
        let parties = |kind| {
            let mut n = Npc::new(kind, 0.0, 0.0, 1, 0.0);
            n.hp = n.max_hp;
            can_npc_party(&n)
        };
        // The ordinary towns party.
        assert!(parties(NpcKind::Merchant));
        assert!(parties(NpcKind::Guide));
        assert!(parties(NpcKind::PartyGirl));
        // 37 Old Man and 441 Tax Collector are townNPC but excluded by type
        // (`BirthdayParty.cs:62`).
        assert!(!parties(NpcKind::OldMan), "37 is excluded by type");
        assert!(!parties(NpcKind::TaxCollector), "441 is excluded by type");
        // 453 Skeleton Merchant is isLikeATownNPC, NOT townNPC.
        assert!(!parties(NpcKind::SkeletonMerchant), "453 is not townNPC");
        // Every town pet is excluded by `IsTownPet` (`:66-69`).
        for pet in [
            NpcKind::TownCat,
            NpcKind::TownDog,
            NpcKind::TownBunny,
            NpcKind::TownSlimeBlue,
            NpcKind::TownSlimeGreen,
            NpcKind::TownSlimeOld,
            NpcKind::TownSlimePurple,
            NpcKind::TownSlimeRainbow,
            NpcKind::TownSlimeRed,
            NpcKind::TownSlimeYellow,
            NpcKind::TownSlimeCopper,
        ] {
            assert!(!parties(pet), "{pet:?} is a town pet");
        }
        // A dead NPC never parties (`!active`).
        let mut dead = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        dead.hp = 0;
        assert!(!can_npc_party(&dead));
    }

    /// c27673 - `MysticLogFairiesEvent`: the overworld scan collects active
    /// 488 logs with `liquid == 0`, sets `fairy_log` and stores each stump's
    /// top-left coord; `StartNight` arms the spawn state and a good-time
    /// `UpdateTime` attempt spawns 583/584/585.
    #[test]
    fn c27673_mystic_log_fairies_scan_and_spawn() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut w = tr_core::World::new("t".into(), 400, 300);
        w.world_surface = 200.0;
        w.rock_layer = 250.0;
        let mut put = |x: i32, y: i32, liquid: u8| {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = 488;
            t.flags |= FLAG_ACTIVE;
            t.frame_y = 18; // second row → stump top-left is y - 1
            t.liquid = liquid;
        };
        put(103, 180, 0);
        put(106, 182, 0);
        put(109, 184, 0);
        put(112, 186, 128); // liquid: ignored
        let mut ev = WorldEvents::default();
        start_night_mystic_log(&w, &mut ev);
        assert!(ev.mystic_fairy_log);
        assert!(ev.mystic_can_spawn_fairies);
        assert_eq!(ev.mystic_delay_until_next_attempt, 0);
        assert_eq!(
            ev.mystic_stump_coords,
            vec![(103, 179), (106, 181), (109, 183)]
        );
        // A broken log's FallenLogDestroyed rescan drops it from the list.
        w.tile_mut(106, 182).unwrap().flags &= !FLAG_ACTIVE;
        fallen_log_destroyed(&w, &mut ev);
        assert_eq!(ev.mystic_stump_coords, vec![(103, 179), (109, 183)]);
        let gates = MysticFairiesGates {
            max_raining: 0.0,
            blood_moon: false,
            moon_lord_countdown: 0,
            snow_moon: false,
            pumpkin_moon: false,
            invasion_type: 0,
        };
        // Daytime: no timer decay / no draws.
        w.day_time = true;
        let mut rng = tr_core::UnifiedRandom::new(1);
        let spawned = update_time_mystic_log(&w, w.time, &mut ev, &gates, &[], 60, &mut rng);
        assert!(spawned.is_empty());
        assert_eq!(ev.mystic_delay_until_next_attempt, 0, "day: no decay");
        // Night in the good window: the attempt delay decays from 60 and a
        // dayRate of 60 triggers TrySpawningFairies.
        w.day_time = false;
        w.time = 10000.0;
        ev.mystic_delay_until_next_attempt = 60;
        let seed = (1..2000)
            .find(|&s| tr_core::UnifiedRandom::new(s).next_max(60) == 0)
            .expect("a seed with Next(60) == 0");
        let mut rng = tr_core::UnifiedRandom::new(seed);
        let spawned = update_time_mystic_log(&w, w.time, &mut ev, &gates, &[], 60, &mut rng);
        assert!(!spawned.is_empty(), "a hit spawns fairies");
        assert!(
            spawned.iter().all(|n| matches!(
                n.kind,
                NpcKind::FairyCritterPink
                    | NpcKind::FairyCritterGreen
                    | NpcKind::FairyCritterBlue
            )),
            "only 583/584/585 fairies"
        );
        assert!(!ev.mystic_can_spawn_fairies, "one attempt disarms the night");
    }

    /// A05-0027 — `CreditsRollEvent.cs:14-25`: the first Moon Lord clear
    /// reports `credits_roll_started` so the App wrapper fans `140
    /// MiscEventValue` kind 0 to clients on `netMode == 2` (`:21-24`); every
    /// boss-death arm goes through `on_game_event_cleared_app`.
    #[test]
    fn a05_0027_credits_roll_host_broadcast_wiring() {
        let src = include_str!("world_events.rs").replace("\r\n", "\n");
        let prod = src
            .split_once("#[cfg(test)]")
            .map_or(src.as_str(), |(production, _)| production);
        let app_fn = prod
            .split("pub(crate) fn on_game_event_cleared_app(")
            .nth(1)
            .expect("on_game_event_cleared_app present");
        let body = &app_fn[..app_fn.find("\n}\n").expect("fn body end")];
        assert!(body.contains("S2c::MiscEventValue"), "140 packet on host");
        assert!(body.contains("kind: 0"), "kind 0 = credits roll remaining time");
        assert!(body.contains("credits_roll_remaining_time"), "the written remaining time");
        assert!(body.contains("if let crate::app::NetRole::Host(server)"), "netMode == 2 gate");
        let npcs = include_str!("world_sim/npcs.rs").replace("\r\n", "\n");
        assert!(
            npcs.contains("on_game_event_cleared_app(app, 10, !was_down)"),
            "case 398 (Moon Lord core) uses the App wrapper"
        );
        assert!(
            !npcs.contains("on_game_event_cleared("),
            "no death arm bypasses the App wrapper"
        );
    }

    /// A05-0028 — `WorldGen.cs:32056-32059`: `ClearUnbreakableWallsWithPaintUpTo`
    /// returns on `netMode == 1`, so a client leaves the wall 350 untouched
    /// and reports no reset; the host arm transforms and reports the
    /// `Netplay.ResetSections()` follow-up (`:32074-32080`).
    #[test]
    fn a05_0028_dual_dungeons_wall_transform_skips_the_client() {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let at = w.index(1, 1);
        w.tiles[at].kind = 25;
        w.tiles[at].wall = 350;
        w.set_wall_paint(1, 1, 1);
        let mut ev = WorldEvents::default();
        let client = on_game_event_cleared(&mut w, &mut ev, 14, true, true);
        assert!(!client.dual_walls_cleared, "client skips the transform");
        assert_eq!(w.tiles[at].wall, 350, "netMode == 1 early return keeps wall 350");
        assert!(ev.next_night_is_lantern_night, "the lantern flag still sets locally");
        let host = on_game_event_cleared(&mut w, &mut ev, 14, true, false);
        assert!(host.dual_walls_cleared, "host signals Netplay.ResetSections");
        assert_eq!(w.tiles[at].wall, 3, "host transforms the wall");
        let src = include_str!("world_events.rs").replace("\r\n", "\n");
        let prod = src
            .split_once("#[cfg(test)]")
            .map_or(src.as_str(), |(production, _)| production);
        let app_fn = prod
            .split("pub(crate) fn on_game_event_cleared_app(")
            .nth(1)
            .expect("on_game_event_cleared_app present");
        let body = &app_fn[..app_fn.find("\n}\n").expect("fn body end")];
        assert!(body.contains("server.reset_sections()"), "host reset_sections call");
    }

    /// A05-0029 — `ChatHelper.cs:46-65` / `WorldGen.cs:88419-88422`: the
    /// party/lunar system lines display locally off a client, no-op on a
    /// `netMode == 1` client, and fan `NetModule{TEXT}` out on a host.
    #[test]
    fn a05_0029_system_lines_broadcast_to_clients_from_host() {
        let mut sp = ChatMonitor::default();
        crate::chat::broadcast_world_text(&mut sp, None, false, "party", [255, 0, 160]);
        assert_eq!(sp.messages.len(), 1, "SP keeps the local row");
        assert_eq!(sp.messages[0].color, [255, 0, 160]);
        let mut client = ChatMonitor::default();
        crate::chat::broadcast_world_text(&mut client, None, true, "party", [255, 0, 160]);
        assert!(
            client.messages.is_empty(),
            "a netMode == 1 client displays nothing (`ChatHelper.cs:53`)"
        );
        let chat_src = include_str!("chat.rs").replace("\r\n", "\n");
        let chat_prod = chat_src
            .split_once("#[cfg(test)]")
            .map_or(chat_src.as_str(), |(production, _)| production);
        let helper = chat_prod
            .split("pub fn broadcast_world_text(")
            .nth(1)
            .expect("broadcast_world_text present");
        let helper_body = &helper[..helper.find("\n}\n").expect("fn body end")];
        assert!(helper_body.contains("NetModule"), "host NetModule+TEXT fan-out");
        assert!(helper_body.contains("module_id::TEXT"));
        assert!(helper_body.contains("author: 255"));
        assert!(helper_body.contains("server.broadcast("));
        let ev_src = include_str!("world_events.rs").replace("\r\n", "\n");
        let ev_prod = ev_src
            .split_once("#[cfg(test)]")
            .map_or(ev_src.as_str(), |(production, _)| production);
        assert_eq!(
            ev_prod.matches("chat::broadcast_world_text(").count(),
            2,
            "both party farewells (CheckNight :56 + UpdateTime :212) ride the helper"
        );
        let lunar_src = include_str!("world_sim/lunar.rs").replace("\r\n", "\n");
        let lunar_prod = lunar_src
            .split_once("#[cfg(test)]")
            .map_or(lunar_src.as_str(), |(production, _)| production);
        assert_eq!(
            lunar_prod.matches("crate::chat::broadcast_world_text(").count(),
            2,
            "MessageLunarApocalypse (:88395) and StartImpendingDoom (:88352) ride the helper"
        );
    }

    /// A05-0030 — `MysticLogFairiesEvent.cs:99-101`: `p.ToWorldCoordinates(24f)`
    /// is `p.ToVector2()*16 + (24, 8)` (`Utils.cs:1844-1847`: autoAddX = 24,
    /// autoAddY = 8 default), then `vector.Y -= 50f` → the spawn anchor Y is
    /// `py*16 + 8 - 50`, not `py*16 + 24 - 50`.
    #[test]
    fn a05_0030_mystic_fairy_y_uses_the_default_auto_add_y() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut w = tr_core::World::new("t".into(), 400, 300);
        w.world_surface = 200.0;
        w.rock_layer = 250.0;
        let t = w.tile_mut(103, 180).unwrap();
        t.kind = 488;
        t.flags |= FLAG_ACTIVE;
        t.frame_y = 18; // second row -> stump top-left is y - 1 = 179
        let mut ev = WorldEvents::default();
        start_night_mystic_log(&w, &mut ev);
        assert_eq!(ev.mystic_stump_coords, vec![(103, 179)]);
        let gates = MysticFairiesGates {
            max_raining: 0.0,
            blood_moon: false,
            moon_lord_countdown: 0,
            snow_moon: false,
            pumpkin_moon: false,
            invasion_type: 0,
        };
        w.day_time = false;
        w.time = 10000.0;
        let seed = (1..2000)
            .find(|&s| tr_core::UnifiedRandom::new(s).next_max(60) == 0)
            .expect("a seed with Next(60) == 0");
        let mut rng = tr_core::UnifiedRandom::new(seed);
        let spawned = update_time_mystic_log(&w, w.time, &mut ev, &gates, &[], 60, &mut rng);
        assert!(!spawned.is_empty(), "a hit spawns fairies");
        let anchor_y = 179.0f32 * 16.0 + 8.0 - 50.0;
        assert_eq!(anchor_y, 2822.0);
        for n in &spawned {
            let (_, h) = n.kind.size();
            assert!(
                (n.y + h - anchor_y).abs() < 0.001,
                "NPC.NewNPC bottom anchor Y = (int)(py*16 + 8 - 50) (`:99-100`), got {}",
                n.y + h
            );
        }
    }

    /// A05-0119 — `MysticLogFairiesEvent.IsAGoodTime` (`:57-75`) reads the
    /// post-add `Main.time`: C# runs `time += dayRate` (`Main.cs:66799`)
    /// before `mysticLogsEvent.UpdateTime()` (`:66806`). The 6480..25920
    /// gate must use the passed post-add clock, not the pre-add world clock.
    #[test]
    fn a05_0119_mystic_window_uses_post_add_time() {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        w.day_time = false;
        let gates = MysticFairiesGates {
            max_raining: 0.0,
            blood_moon: false,
            moon_lord_countdown: 0,
            snow_moon: false,
            pumpkin_moon: false,
            invasion_type: 0,
        };
        let mut ev = WorldEvents::default();
        ev.mystic_can_spawn_fairies = true;
        // Opening edge: pre-add time is still below 6480.0000965595245,
        // post-add has entered the window → decay runs and the delay
        // re-arms to 60 (the empty stump list returns before any RNG draw).
        w.time = 6479.9;
        ev.mystic_delay_until_next_attempt = 10;
        let mut rng = tr_core::UnifiedRandom::new(1);
        let spawned = update_time_mystic_log(&w, 6480.9, &mut ev, &gates, &[], 60, &mut rng);
        assert!(spawned.is_empty());
        assert_eq!(
            ev.mystic_delay_until_next_attempt, 60,
            "post-add time opens the window"
        );
        // Closing edge: pre-add time is still inside the window, post-add
        // has passed 25920.000386238098 → no decay, delay untouched.
        w.time = 25919.9;
        ev.mystic_delay_until_next_attempt = 10;
        let mut rng = tr_core::UnifiedRandom::new(1);
        let spawned = update_time_mystic_log(&w, 25921.0, &mut ev, &gates, &[], 60, &mut rng);
        assert!(spawned.is_empty());
        assert_eq!(
            ev.mystic_delay_until_next_attempt, 10,
            "post-add time closes the window"
        );
    }

    /// A05-0047 / `NPC.cs:81731`: `MysticLogFairiesEvent`'s per-fairy
    /// `NPC.NewNPC(..., 583/584/585)` (`MysticLogFairiesEvent.cs:118`) draws
    /// one For-the-Worthy `Next(3)` per spawned fairy on the caller's stream.
    #[test]
    fn a05_0047_mystic_fairies_pay_the_ftw_new_npc_draw_per_fairy() {
        let gates = MysticFairiesGates {
            max_raining: 0.0,
            blood_moon: false,
            moon_lord_countdown: 0,
            snow_moon: false,
            pumpkin_moon: false,
            invasion_type: 0,
        };
        let seed = (1..2000)
            .find(|&s| tr_core::UnifiedRandom::new(s).next_max(60) == 0)
            .expect("a seed with Next(60) == 0");
        let mut classic_world = tr_core::World::new("mystic-classic".into(), 200, 200);
        classic_world.day_time = false;
        classic_world.time = 10000.0;
        classic_world.moon_phase = 0;
        let mut ftw_world = classic_world.clone();
        ftw_world.seeds |= tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        let fresh_ev = || {
            let mut ev = WorldEvents::default();
            ev.mystic_can_spawn_fairies = true;
            ev.mystic_delay_until_next_attempt = 60;
            ev.mystic_stump_coords = vec![(10, 20)];
            ev
        };
        let mut ev_classic = fresh_ev();
        let mut rng_classic = tr_core::UnifiedRandom::new(seed);
        let spawned_classic = update_time_mystic_log(
            &classic_world,
            10000.0,
            &mut ev_classic,
            &gates,
            &[],
            60,
            &mut rng_classic,
        );
        let n = spawned_classic.len();
        assert!(n >= 1, "the seed hits the spawn chance");
        let mut ev_ftw = fresh_ev();
        let mut rng_ftw = tr_core::UnifiedRandom::new(seed);
        let spawned_ftw = update_time_mystic_log(
            &ftw_world,
            10000.0,
            &mut ev_ftw,
            &gates,
            &[],
            60,
            &mut rng_ftw,
        );
        assert_eq!(spawned_ftw.len(), n, "the same fairies spawn");
        // Replay the FTW stream: Next(60) hit, stump index, count, Next(7),
        // the pre-loop select, then per fairy select + the NewNPC Next(3).
        let mut expect = tr_core::UnifiedRandom::new(seed);
        let _ = expect.next_max(60);
        let _ = expect.next_max(1);
        let _ = expect.next_range(1, 4);
        let _ = expect.next_max(7);
        let _ = expect.next_max(3);
        for _ in 0..n {
            let _ = expect.next_max(3); // select
            let _ = expect.next_max(3); // NPC.NewNPC getGoodWorld draw
        }
        assert_eq!(rng_ftw, expect, "one FTW Next(3) per fairy, in the loop");
    }
}
